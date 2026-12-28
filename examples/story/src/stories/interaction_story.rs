use gpui_kit::component::{
    ActiveTheme as _, IndexPath, h_flex,
    input::{Input, InputState},
    select::{Select, SelectEvent, SelectState},
    v_flex,
};
use gpui_kit::{
    Action, App, AppContext as _, Context, Entity, Focusable, InteractiveElement as _, IntoElement,
    ParentElement as _, Render, StatefulInteractiveElement as _, Styled as _, Subscription,
    TestSupportExt as _, Window, div, px,
};
use gpui_storybook::{
    ControlValue, StoryInteractionPostcondition, StoryInteractionStep, StoryModifiers,
    StoryMouseButton, StoryScenario, StoryScenarioStep, StorybookElementExt as _,
};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// Sets the inert status text displayed by the interaction automation fixture.
#[derive(Action, Clone, Debug, Deserialize, Eq, JsonSchema, PartialEq)]
#[action(namespace = interaction_story)]
pub struct SetAutomationStatus {
    /// New local fixture status.
    pub value: String,
}

#[derive(Serialize)]
struct AutomationFixtureState<'a> {
    clicks: usize,
    hovered: bool,
    input: &'a str,
    selected: &'a str,
    status: &'a str,
}

/// Deterministic controls for exercising in-process MCP interaction steps.
#[derive(gpui_storybook::StoryControls)]
#[gpui_storybook::story(crate::StorySection::Automation)]
pub struct InteractionStory {
    action_scope_focus_handle: gpui_kit::FocusHandle,
    input: Entity<InputState>,
    select: Entity<SelectState<Vec<&'static str>>>,
    #[storybook(control(category = "Fixture"))]
    prefix: String,
    status: String,
    hovered: bool,
    clicks: usize,
    _subscriptions: Vec<Subscription>,
}

impl gpui_storybook::Story for InteractionStory {
    fn title(_: &App) -> String {
        "Interaction automation".to_owned()
    }

    fn description(_: &App) -> String {
        "Inert focus, text, select, pointer, action, viewport, and next-frame capture targets."
            .to_owned()
    }

    fn scenarios() -> Vec<StoryScenario> {
        vec![
            StoryScenario::new("type-click-and-dispatch", "Type, click, and dispatch")
                .description(
                    "Recreates the fixture, types into its focused input, clicks a semantic target, and dispatches a typed action.",
                )
                .control("prefix", ControlValue::Text("scenario".to_owned()))
                .step(StoryScenarioStep::new(
                    "Type into the focused input",
                    StoryInteractionStep::Text {
                        value: "portable".to_owned(),
                    },
                ))
                .step(StoryScenarioStep::new(
                    "Click the semantic pointer target",
                    StoryInteractionStep::ClickTarget {
                        target_key: "pointer-target".to_owned(),
                        button: StoryMouseButton::Left,
                        click_count: 1,
                        modifiers: StoryModifiers::default(),
                    },
                ))
                .step(StoryScenarioStep::new(
                    "Wait for the click to be reflected in rendered state",
                    StoryInteractionStep::WaitForValue {
                        value_key: "fixture-state".to_owned(),
                        json_pointer: Some("/clicks".to_owned()),
                        expected: serde_json::json!(1),
                        max_frames: None,
                    },
                ))
                .step(StoryScenarioStep::new(
                    "Set the final status action",
                    StoryInteractionStep::DispatchAction {
                        name: "interaction_story::SetAutomationStatus".to_owned(),
                        args: Some(serde_json::json!({
                            "value": "scenario-complete"
                        })),
                    },
                ))
                .postcondition(
                    StoryInteractionPostcondition::new("fixture-state", serde_json::json!(1))
                        .json_pointer("/clicks"),
                )
                .postcondition(
                    StoryInteractionPostcondition::new(
                        "fixture-state",
                        serde_json::json!("portable"),
                    )
                    .json_pointer("/input"),
                )
                .postcondition(
                    StoryInteractionPostcondition::new(
                        "fixture-state",
                        serde_json::json!("scenario-complete"),
                    )
                        .json_pointer("/status"),
                ),
            StoryScenario::new("mobile-click", "Click on mobile")
                .viewport(gpui_storybook::StoryViewportPreset::Mobile)
                .control("prefix", ControlValue::Text("mobile".into()))
                .step(StoryScenarioStep::new(
                    "Click the compact target",
                    StoryInteractionStep::ClickTarget {
                        target_key: "pointer-target".into(),
                        button: StoryMouseButton::Left,
                        click_count: 1,
                        modifiers: StoryModifiers::default(),
                    },
                ))
                .postcondition(
                    StoryInteractionPostcondition::new("fixture-state", serde_json::json!(1))
                        .json_pointer("/clicks"),
                ),
        ]
    }

    fn new_view(window: &mut Window, cx: &mut App) -> Entity<Self> {
        let input = cx.new(|cx| InputState::new(window, cx).placeholder("Type Unicode text"));
        let select = cx.new(|cx| {
            SelectState::new(
                vec!["Alpha", "Beta", "Gamma"],
                Some(IndexPath::default()),
                window,
                cx,
            )
        });

        cx.new(|cx| {
            let selection_subscription = cx.subscribe(
                &select,
                |this: &mut Self, _, event: &SelectEvent<Vec<&'static str>>, cx| {
                    if let SelectEvent::Confirm(Some(value)) = event {
                        this.status = format!("selected:{value}");
                        cx.notify();
                    }
                },
            );
            Self {
                action_scope_focus_handle: cx.focus_handle(),
                input,
                select,
                prefix: "fixture".to_owned(),
                status: "idle".to_owned(),
                hovered: false,
                clicks: 0,
                _subscriptions: vec![selection_subscription],
            }
        })
    }

    fn action_scope_focus_handle(&self, _: &App) -> Option<gpui_kit::FocusHandle> {
        Some(self.action_scope_focus_handle.clone())
    }
}

impl Focusable for InteractionStory {
    fn focus_handle(&self, cx: &App) -> gpui_kit::FocusHandle {
        self.input.focus_handle(cx)
    }
}

impl Render for InteractionStory {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let selected = self
            .select
            .read(cx)
            .selected_value()
            .copied()
            .unwrap_or("none");
        let input_value = self.input.read(cx).value();
        let viewport = window.viewport_size();

        v_flex()
            .id("interaction-automation-fixture")
            .test_support()
            .track_focus(&self.action_scope_focus_handle)
            .w_full()
            .max_w(px(720.0))
            .gap_4()
            .on_action(cx.listener(|this, action: &SetAutomationStatus, _, cx| {
                this.status = action.value.clone();
                cx.notify();
            }))
            .child("Deterministic in-process interaction target")
            // Keep the semantic click point inside short, docked previews.
            .child(
                div()
                    .id("pointer-target")
                    .test_support()
                    .role(gpui_kit::Role::Button)
                    .aria_label("Pointer target")
                    .w_full()
                    .h(px(72.0))
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded(cx.theme().radius)
                    .border_1()
                    .border_color(cx.theme().border)
                    .bg(if self.hovered {
                        cx.theme().accent
                    } else {
                        cx.theme().muted
                    })
                    .on_hover(cx.listener(|this, hovered, _, cx| {
                        this.hovered = *hovered;
                        cx.notify();
                    }))
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.clicks += 1;
                        gpui_storybook::record_story_event(
                            "pointer-target",
                            serde_json::json!({"clicks":this.clicks}),
                            window,
                            cx,
                        );
                        this.status = "pressed".to_owned();
                        let this = cx.entity().downgrade();
                        window.on_next_frame(move |_, cx| {
                            let _ = this.update(cx, |this, cx| {
                                this.status = "idle".to_owned();
                                cx.notify();
                            });
                        });
                        cx.notify();
                    }))
                    .child("Pointer target")
                    .storybook_target(),
            )
            .child(Input::new(&self.input).id("fixture-input"))
            .child(
                Select::new(&self.select)
                    .id("fixture-select")
                    .placeholder("Choose a fixture value"),
            )
            .child(
                h_flex()
                    .id("fixture-state")
                    .gap_4()
                    .child(format!("{} status:{}", self.prefix, self.status))
                    .child(format!("hovered:{}", self.hovered))
                    .child(format!("clicks:{}", self.clicks))
                    .storybook_value(&AutomationFixtureState {
                        clicks: self.clicks,
                        hovered: self.hovered,
                        input: input_value.as_ref(),
                        selected,
                        status: &self.status,
                    }),
            )
            .child(format!("input:{input_value}"))
            .child(format!("selected:{selected}"))
            .child(format!(
                "viewport:{}x{}",
                f32::from(viewport.width),
                f32::from(viewport.height)
            ))
    }
}

#[cfg(all(test, not(target_family = "wasm")))]
mod tests {
    use super::*;
    use gpui_kit::{TestAppContext, base::Root, size, test::TestWindowExt as _};
    use gpui_storybook::{Story as _, StoryContainer};

    #[gpui_kit::test]
    fn semantic_click_reaches_the_fixture_in_a_short_preview(cx: &mut TestAppContext) {
        cx.update(gpui_kit::init);
        let mut fixture = None;
        let handle = cx.open_window(size(px(909.), px(178.)), |window, cx| {
            let story = InteractionStory::new_view(window, cx);
            fixture = Some(story.clone());
            let pane = cx
                .new(|cx| StoryContainer::new(window, cx).story(story.into(), "InteractionStory"));
            Root::new(pane, window, cx)
        });
        let fixture = fixture.expect("interaction story should be mounted");
        cx.update_window(handle.into(), |_, window, cx| {
            window.render_frame(cx);
            let center = window.find("pointer-target").bounds().center();
            assert!(center.y < window.viewport_size().height);
            window.click("pointer-target", cx);
            assert_eq!(fixture.read(cx).clicks, 1);
        })
        .expect("the short preview should stay open");
    }
}
