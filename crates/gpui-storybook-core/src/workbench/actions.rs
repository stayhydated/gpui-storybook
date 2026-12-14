use super::*;

pub(super) fn format_key_binding(binding: &KeyBinding, os: OperatingSystem) -> String {
    binding
        .keystrokes()
        .iter()
        .map(|keystroke| keystroke.display(os).to_string())
        .collect::<Vec<_>>()
        .join(" ")
}

pub(super) fn is_story_scoped_action(
    action: &dyn Action,
    action_scope_focus: &FocusHandle,
    storybook_focus: &FocusHandle,
    window: &Window,
    cx: &App,
) -> bool {
    // Both handles share the Storybook shell path. The story scope handle is an
    // explicit root scope rather than the story's primary (possibly nested)
    // interaction focus, so child-control actions never enter this set.
    window.is_action_available_in(action, action_scope_focus, cx)
        && !window.is_action_available_in(action, storybook_focus, cx)
}

pub(super) fn story_scoped_actions(
    action_scope_focus: &FocusHandle,
    storybook_focus: &FocusHandle,
    window: &Window,
    cx: &App,
) -> Vec<Box<dyn Action>> {
    let mut actions = cx
        .all_action_names()
        .iter()
        .filter_map(|name| cx.build_action(name, None).ok())
        .filter(|action| {
            is_story_scoped_action(
                action.as_ref(),
                action_scope_focus,
                storybook_focus,
                window,
                cx,
            )
        })
        .collect::<Vec<_>>();
    actions.sort_by_key(|action| action.name());
    actions
}

impl StoryWorkbench {
    pub(super) fn render_actions(&self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let Some(story) = self.state.read(cx).active_story() else {
            return v_flex()
                .id("workbench-actions")
                .p_4()
                .text_color(cx.theme().muted_foreground)
                .child("Select a story")
                .into_any_element();
        };
        let action_scope_focus = story.read(cx).action_scope_focus_handle();
        let actions = action_scope_focus
            .as_ref()
            .map(|focus| story_scoped_actions(focus, &self.focus_handle, window, cx))
            .unwrap_or_default();
        let actions_empty = actions.is_empty();
        let any_scenario_running = self.is_running();
        let toolbar = self.render_story_reset_toolbar(
            "reset-action-story",
            "workbench-actions-sticky-header",
            "workbench-actions-reset",
            any_scenario_running,
            cx,
        );
        let documentation = cx.action_documentation();
        let mut schema_generator = schemars::generate::SchemaSettings::draft2020_12()
            .with(|settings| settings.inline_subschemas = true)
            .into_generator();

        let os = cx.platform_info().os;
        let action_rows = actions.into_iter().map(|action| {
            let name = action.name();
            let documentation = documentation.get(name).copied();
            let argument_schema = cx
                .action_schema_by_name(name, &mut schema_generator)
                .flatten()
                .and_then(|schema| serde_json::to_string(&schema).ok());
            let focus = action_scope_focus
                .as_ref()
                .expect("scoped actions have a focus handle");
            let bindings = window
                .bindings_for_action_in(action.as_ref(), focus)
                .into_iter()
                .map(|binding| format_key_binding(&binding, os))
                .collect::<Vec<_>>();
            let dispatch_focus = focus.clone();

            v_flex()
                .id(format!("workbench-action-{name}"))
                .gap_1()
                .py_3()
                .border_b_1()
                .border_color(cx.theme().border)
                .child(
                    h_flex()
                        .justify_between()
                        .gap_2()
                        .child(div().text_sm().child(name))
                        .child(
                            Button::new(format!("dispatch-action-{name}"))
                                .debug_selector(move || format!("dispatch-action-{name}"))
                                .label("Dispatch")
                                .xsmall()
                                .on_click(move |_, window, cx| {
                                    crate::gallery::record_story_event(
                                        name,
                                        serde_json::Value::Null,
                                        window,
                                        cx,
                                    );
                                    dispatch_focus.dispatch_action(action.as_ref(), window, cx);
                                }),
                        ),
                )
                .when_some(documentation, |this, documentation| {
                    this.child(
                        div()
                            .text_xs()
                            .text_color(cx.theme().muted_foreground)
                            .child(documentation),
                    )
                })
                .when_some(argument_schema, |this, schema| {
                    this.child(
                        div()
                            .text_xs()
                            .text_color(cx.theme().muted_foreground)
                            .child(format!("Arguments: {schema}")),
                    )
                })
                .when(!bindings.is_empty(), |this| {
                    this.child(
                        div()
                            .text_xs()
                            .text_color(cx.theme().muted_foreground)
                            .child(format!("Bindings: {}", bindings.join(", "))),
                    )
                })
        });

        let entries = &story.read(cx).events;
        let clear = story.clone();
        v_flex()
            .id("workbench-actions")
            .size_full()
            .min_h_0()
            .overflow_hidden()
            .child(toolbar)
            .child(
                div()
                    .debug_selector(|| "workbench-actions-items".to_owned())
                    .flex_1()
                    .min_h_0()
                    .overflow_hidden()
                    .child(
                        v_flex()
                            .size_full()
                            .overflow_y_scrollbar()
                            .px_4()
                            .pb_4()
                            .gap_2()
                            .child(
                                h_flex()
                                    .pt_2()
                                    .gap_2()
                                    .child(
                                        div()
                                            .text_sm()
                                            .font_semibold()
                                            .child(format!("Events ({})", entries.len())),
                                    )
                                    .child(
                                        Button::new("clear-story-events")
                                            .xsmall()
                                            .ghost()
                                            .label("Clear")
                                            .disabled(entries.is_empty())
                                            .on_click(move |_, window, cx| {
                                                clear.update(cx, |story, cx| {
                                                    story.events.clear();
                                                    cx.notify();
                                                });
                                                window.refresh();
                                            }),
                                    ),
                            )
                            .children(entries.iter().rev().map(|event| {
                                h_flex()
                                    .gap_2()
                                    .text_xs()
                                    .child(
                                        div()
                                            .text_color(cx.theme().muted_foreground)
                                            .child(format!("#{}", event.sequence)),
                                    )
                                    .child(
                                        div()
                                            .text_color(crate::gallery::accent(cx))
                                            .child(event.name.clone()),
                                    )
                                    .child(div().flex_1().child(event.arguments.to_string()))
                            }))
                            .when(actions_empty, |this| {
                                this.child(
                                    div()
                                        .py_3()
                                        .text_color(cx.theme().muted_foreground)
                                        .child("No actions"),
                                )
                            })
                            .children(action_rows),
                    ),
            )
            .into_any_element()
    }
}
