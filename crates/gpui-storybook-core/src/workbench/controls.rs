use super::*;

impl StoryWorkbench {
    fn render_control(
        &self,
        spec: &ControlSpec,
        target: Rc<dyn ControlTarget>,
        table: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let value = target
            .value(&spec.key, cx)
            .unwrap_or_else(|_| spec.default.clone());
        let key = spec.key.clone();
        let editor = match spec.kind {
            ControlKind::Checkbox => {
                let checked = matches!(value, ControlValue::Boolean(true));
                let target = target.clone();
                let control_key = key.clone();
                Checkbox::new(format!("workbench-control-{key}"))
                    .accessibility_label(spec.label.clone())
                    .checked(checked)
                    .on_click(cx.listener(move |this, checked: &bool, _, cx| {
                        let result = target.set(&control_key, ControlValue::Boolean(*checked), cx);
                        this.last_error = result.err().map(|error| error.to_string().into());
                        cx.notify();
                    }))
                    .into_any_element()
            },
            ControlKind::Select => {
                let current = Self::editor_value(&value);
                let options = spec.options.clone();
                let key_for_menu = key.clone();
                Button::new(format!("workbench-select-{key}"))
                    .label(current.clone())
                    .small()
                    .dropdown_menu(move |menu, _, _| {
                        options.iter().fold(menu, |menu, option| {
                            menu.menu_with_check(
                                option.clone(),
                                option == &current,
                                Box::new(SelectControlOption {
                                    key: key_for_menu.clone(),
                                    value: option.clone(),
                                }),
                            )
                        })
                    })
                    .into_any_element()
            },
            ControlKind::Text | ControlKind::Custom(_) => self
                .editors
                .get(&key)
                .and_then(|editor| match editor {
                    ControlEditor::Text(state) => {
                        Some(Input::new(state).small().into_any_element())
                    },
                    _ => None,
                })
                .unwrap_or_else(|| div().child(Self::editor_value(&value)).into_any_element()),
            ControlKind::Number => self
                .editors
                .get(&key)
                .and_then(|editor| match editor {
                    ControlEditor::Number { state, integer } => Some(
                        NumberInput::new(state)
                            .placeholder(if *integer { "0" } else { "0.0" })
                            .small()
                            .into_any_element(),
                    ),
                    _ => None,
                })
                .unwrap_or_else(|| div().child(Self::editor_value(&value)).into_any_element()),
            ControlKind::Range => self
                .editors
                .get(&key)
                .and_then(|editor| match editor {
                    ControlEditor::Range { state, integer } => Some(
                        h_flex()
                            .gap_2()
                            .child(Slider::new(state).flex_1())
                            .child(if *integer {
                                format!("{:.0}", state.read(cx).value().start())
                            } else {
                                format!("{:.2}", state.read(cx).value().start())
                            })
                            .into_any_element(),
                    ),
                    _ => None,
                })
                .unwrap_or_else(|| div().child(Self::editor_value(&value)).into_any_element()),
            ControlKind::ColorPicker => self
                .editors
                .get(&key)
                .and_then(|editor| match editor {
                    ControlEditor::Color(state) => {
                        Some(ColorPicker::new(state).small().into_any_element())
                    },
                    _ => None,
                })
                .unwrap_or_else(|| div().child(Self::editor_value(&value)).into_any_element()),
        };

        let changed = value != spec.default;
        let reset_key = key.clone();
        let reset = Button::new(format!("reset-control-{key}"))
            .accessibility_label(format!("Reset {}", spec.label))
            .tooltip(format!("Reset {}", spec.label))
            .icon(Icon::new(IconName::RotateCcw).size(px(14.)))
            .small()
            .ghost()
            .on_click(cx.listener(move |this, _, _, cx| {
                this.last_error = target
                    .reset(&reset_key, cx)
                    .err()
                    .map(|error| error.to_string().into());
                cx.notify();
            }));
        let label = h_flex()
            .min_w_0()
            .gap_2()
            .child(div().truncate().font_medium().child(spec.label.clone()))
            .when(changed, |this| {
                this.child(
                    div()
                        .rounded_full()
                        .size(px(6.))
                        .bg(crate::gallery::accent(cx)),
                )
            });
        let description = div()
            .text_xs()
            .text_color(cx.theme().muted_foreground)
            .child(spec.description.clone());
        if table {
            return h_flex()
                .id(format!("workbench-control-row-{key}"))
                .debug_selector(|| format!("workbench-control-row-{key}"))
                .text_sm()
                .min_h(px(46.))
                .py_2()
                .px_5()
                .gap_4()
                .border_b_1()
                .border_color(cx.theme().border)
                .child(div().w(gpui_kit::relative(0.19)).min_w_0().child(label))
                .child(div().flex_1().min_w_0().child(description))
                .child(
                    div().w(gpui_kit::relative(0.16)).min_w_0().child(
                        div()
                            .truncate()
                            .text_xs()
                            .text_color(cx.theme().muted_foreground)
                            .child(Self::editor_value(&spec.default)),
                    ),
                )
                .child(div().w(gpui_kit::relative(0.26)).min_w_0().child(editor))
                .child(
                    h_flex()
                        .w_8()
                        .justify_end()
                        .when(changed, |this| this.child(reset)),
                )
                .into_any_element();
        }
        v_flex()
            .id(format!("workbench-control-row-{key}"))
            .debug_selector(|| format!("workbench-control-row-{key}"))
            .gap_2()
            .text_sm()
            .py_3()
            .border_b_1()
            .border_color(cx.theme().border)
            .child(
                h_flex()
                    .justify_between()
                    .gap_2()
                    .child(label)
                    .when(changed, |this| this.child(reset)),
            )
            .when(!spec.description.is_empty(), |this| this.child(description))
            .child(editor)
            .into_any_element()
    }

    pub(super) fn render_controls(
        &self,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let Some(target) = self
            .active_target(cx)
            .filter(|target| !target.specs().is_empty())
        else {
            let active = self.active_story(cx);
            let scenarios = active
                .as_ref()
                .is_some_and(|story| !story.read(cx).scenarios().is_empty());
            return v_flex()
                .p_6()
                .items_center()
                .justify_center()
                .gap_2()
                .child(
                    Icon::new(IconName::SlidersHorizontal)
                        .size_5()
                        .text_color(cx.theme().muted_foreground),
                )
                .child(div().font_semibold().text_sm().child(if active.is_some() {
                    "No controls for this story"
                } else {
                    "Select a story"
                }))
                .when(scenarios, |this| {
                    this.child(
                        Button::new("show-story-scenarios")
                            .small()
                            .outline()
                            .icon(Icon::new(IconName::CirclePlay))
                            .label("View scenarios")
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.selected_tab = WorkbenchTab::Scenarios;
                                cx.emit(PanelEvent::LayoutChanged);
                                cx.notify();
                            })),
                    )
                })
                .into_any_element();
        };
        let specs = target.specs();
        let target_for_reset = target.clone();
        let table = self.layout == WorkbenchLayout::Wide;
        let mut categories = std::collections::BTreeSet::new();
        for spec in specs {
            categories.insert(spec.category.clone());
            for (end, _) in spec.category.match_indices('/') {
                categories.insert(spec.category[..end].into());
            }
        }
        let story = self.active_story(cx).unwrap();
        let owner = cx.entity();
        let label = self.category.clone().unwrap_or_else(|| {
            if table {
                "Name".into()
            } else {
                "Properties".into()
            }
        });
        let filter = if categories.len() > 1 {
            Button::new("workbench-filter-controls")
                .xsmall()
                .ghost()
                .label(label)
                .tooltip("Filter controls by category")
                .accessibility_label("Filter controls by category")
                .dropdown_caret(true)
                .dropdown_menu(move |menu, _, cx| {
                    std::iter::once(None)
                        .chain(categories.iter().cloned().map(Some))
                        .fold(menu, |menu, category| {
                            let owner = owner.clone();
                            let label = match category.as_deref() {
                                None => "All controls",
                                Some("") => "Other",
                                Some(label) => label,
                            };
                            menu.item(
                                gpui_kit::component::menu::PopupMenuItem::new(
                                    label.replace('/', " › "),
                                )
                                .checked(owner.read(cx).category == category)
                                .on_click(move |_, _, cx| {
                                    owner.update(cx, |this, cx| {
                                        this.category = category.clone();
                                        cx.notify();
                                    })
                                }),
                            )
                        })
                })
                .into_any_element()
        } else {
            div().child(label).into_any_element()
        };
        let reset = Button::new("reset-all-controls")
            .tooltip("Reset all controls")
            .accessibility_label("Reset all controls")
            .icon(Icon::new(IconName::RotateCcw).size(px(14.)))
            .when(!table, |button| button.label("Reset all"))
            .small()
            .ghost()
            .on_click(cx.listener(move |this, _, _, cx| {
                this.last_error = target_for_reset
                    .reset_all(cx)
                    .err()
                    .map(|error| error.to_string().into());
                cx.notify();
            }));

        v_flex()
            .id("workbench-controls")
            .when(!table, |this| this.px_4())
            .child(
                h_flex()
                    .h_9()
                    .gap_4()
                    .text_xs()
                    .font_semibold()
                    .text_color(cx.theme().muted_foreground)
                    .child(
                        div()
                            .map(|this| {
                                if table {
                                    this.w(gpui_kit::relative(0.19))
                                } else {
                                    this.flex_1()
                                }
                            })
                            .child(filter),
                    )
                    .when(table, |this| {
                        this.px_5()
                            .bg(cx.theme().muted.opacity(0.65))
                            .border_b_1()
                            .border_color(cx.theme().border)
                            .child(div().flex_1().child("Description"))
                            .child(div().w(gpui_kit::relative(0.16)).child("Default"))
                            .child(div().w(gpui_kit::relative(0.26)).child("Control"))
                    })
                    .child(
                        h_flex()
                            .when(table, |this| this.w_8())
                            .justify_end()
                            .child(reset),
                    ),
            )
            .children(specs.iter().filter_map(|spec| {
                if let Some(category) = &self.category
                    && spec.category != *category
                    && !spec
                        .category
                        .strip_prefix(category)
                        .is_some_and(|s| s.starts_with('/'))
                {
                    return None;
                }
                if let Some((other, required)) = story.read(cx).visibility.get(&spec.key)
                    && target.value(other, cx).as_ref().ok() != Some(required)
                {
                    return None;
                }
                Some(self.render_control(spec, target.clone(), table, cx))
            }))
            .into_any_element()
    }
}
