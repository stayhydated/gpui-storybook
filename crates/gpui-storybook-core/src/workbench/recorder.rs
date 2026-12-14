use super::scenarios::RunMode;
use super::*;
use crate::automation::{
    StoryInteractionStep as Step, StoryModifier, StoryModifiers, StoryMouseButton, StoryPoint,
    WorkshopRequest as Command, WorkshopSnapshot,
};
use gpui_kit::{Bounds, MouseButton, MouseDownEvent, MouseUpEvent, Point};
use gpui_storybook_automation_gpui::interaction::StepDecision;

#[derive(Default)]
pub(super) struct Recorder {
    pub(super) active: bool,
    pub(super) key: String,
    pub(super) scenario: StoryScenario,
    down: Option<(Point<Pixels>, Step)>,
    error: Option<String>,
    #[cfg(feature = "driver")]
    inputs: BTreeMap<String, String>,
}

fn invalid(message: impl Into<String>) -> StorybookAutomationError {
    StorybookAutomationError::InvalidInteractionRequest {
        message: message.into(),
    }
}

fn relative(position: Point<Pixels>, bounds: Bounds<Pixels>) -> StoryPoint {
    StoryPoint {
        space: Default::default(),
        x: ((position.x - bounds.left()) / bounds.size.width).clamp(0., 1.),
        y: ((position.y - bounds.top()) / bounds.size.height).clamp(0., 1.),
    }
}

impl Recorder {
    fn append(&mut self, label: &str, step: Step) {
        if !self.active {
            return;
        }
        self.scenario.steps.push((label.to_owned(), step).into());
        let request = self.scenario.interaction_request(&self.key);
        if let Err(error) = crate::automation::validate_interaction_request(&request) {
            self.scenario.steps.pop();
            self.error = Some(error.to_string());
            self.active = false;
        }
    }

    #[cfg(feature = "driver")]
    fn text(&mut self, window: &Window, initial: bool) {
        for input in gpui_kit::base::test_support::snapshots(window) {
            if input.role() != Some(gpui_kit::Role::TextInput)
                || !input
                    .path()
                    .iter()
                    .any(|id| id.to_string() == "story-content-scroll-region")
            {
                continue;
            }
            // Kit excludes sensitive values. Never record arbitrary printable
            // key events or text entered in the gallery's own fields.
            let Some(value) = input.value() else { continue };
            let key = format!("{:?}", input.path());
            let previous = self
                .inputs
                .insert(key, value.to_owned())
                .unwrap_or_default();
            if initial || previous == value || input.try_focused().ok().flatten() != Some(true) {
                continue;
            }
            if let Some(suffix) = value.strip_prefix(&previous) {
                self.append(
                    "Type text",
                    Step::Text {
                        value: suffix.into(),
                    },
                );
            } else {
                self.append(
                    "Select input",
                    Step::Keystrokes {
                        keys: vec!["secondary-a".into()],
                    },
                );
                if value.is_empty() {
                    self.append(
                        "Clear input",
                        Step::Keystrokes {
                            keys: vec!["backspace".into()],
                        },
                    );
                } else {
                    self.append(
                        "Replace text",
                        Step::Text {
                            value: value.into(),
                        },
                    );
                }
            }
        }
    }
    #[cfg(not(feature = "driver"))]
    fn text(&mut self, _: &Window, _: bool) {}
}

impl StoryWorkbench {
    pub(crate) fn recording(&self) -> bool {
        self.recorder.active
    }

    pub(crate) fn record_down(&mut self, event: &MouseDownEvent, window: &Window, cx: &App) {
        if !self.recorder.active {
            return;
        }
        self.recorder.text(window, false);
        let key = &self.recorder.key;
        let Some(region) = crate::capture_region::capture_region_bounds(key, window, cx) else {
            return;
        };
        if !region.bounds.contains(&event.position) {
            return;
        }
        let button = match event.button {
            MouseButton::Left => StoryMouseButton::Left,
            MouseButton::Right => StoryMouseButton::Right,
            MouseButton::Middle => StoryMouseButton::Middle,
            _ => return,
        };
        let m = event.modifiers;
        let modifiers = StoryModifiers(
            [
                (m.shift, StoryModifier::Shift),
                (m.alt, StoryModifier::Alt),
                (m.control, StoryModifier::Control),
                (m.platform, StoryModifier::Platform),
            ]
            .into_iter()
            .filter_map(|(down, key)| down.then_some(key))
            .collect(),
        );
        let click_count = event.click_count.clamp(1, 3) as u8;
        let pos = event.position - region.bounds.origin;
        let target = crate::capture_region::interaction_targets(key, window, cx)
            .unwrap_or_default()
            .into_iter()
            .filter(|t| {
                let b = &t.bounds;
                pos.x >= px(b.x)
                    && pos.x < px(b.x + b.width)
                    && pos.y >= px(b.y)
                    && pos.y < px(b.y + b.height)
            })
            .min_by_key(|t| (t.bounds.width * t.bounds.height) as u64);
        let step = if let Some(t) = target {
            Step::ClickTarget {
                target_key: t.key,
                button,
                click_count,
                modifiers,
            }
        } else {
            Step::PointerClick {
                point: relative(event.position, region.bounds),
                button,
                click_count,
                modifiers,
            }
        };
        self.recorder.down = Some((event.position, step));
    }

    pub(crate) fn record_up(
        &mut self,
        event: &MouseUpEvent,
        window: &Window,
        cx: &mut Context<Self>,
    ) {
        let Some((start, step)) = self.recorder.down.take() else {
            return;
        };
        let Some(region) =
            crate::capture_region::capture_region_bounds(&self.recorder.key, window, cx)
        else {
            return;
        };
        if event.button == MouseButton::Left && (event.position - start).magnitude() > 4. {
            self.recorder.append(
                "Drag",
                Step::PointerDrag {
                    from: relative(start, region.bounds),
                    to: relative(event.position, region.bounds),
                },
            );
        } else {
            self.recorder.append("Click", step);
        }
        cx.notify();
    }

    pub(crate) fn record_key(
        &mut self,
        event: &gpui_kit::KeyDownEvent,
        window: &Window,
        cx: &mut Context<Self>,
    ) {
        if !self.recorder.active {
            return;
        }
        let key = &event.keystroke;
        #[cfg(feature = "driver")]
        if key.key == "space"
            && gpui_kit::base::test_support::snapshots(window)
                .iter()
                .any(|item| {
                    item.role() == Some(gpui_kit::Role::TextInput)
                        && item.try_focused().ok().flatten() == Some(true)
                })
        {
            return;
        }
        if matches!(
            key.key.as_str(),
            "tab"
                | "enter"
                | "escape"
                | "up"
                | "down"
                | "left"
                | "right"
                | "space"
                | "home"
                | "end"
        ) {
            self.recorder.text(window, false);
            self.recorder.append(
                "Keyboard",
                Step::Keystrokes {
                    keys: vec![key.unparse(cx.platform_info().os)],
                },
            );
            cx.notify();
        }
    }

    pub(crate) fn record_scroll(
        &mut self,
        event: &gpui_kit::ScrollEvent,
        window: &Window,
        cx: &mut Context<Self>,
    ) {
        let Some(region) =
            crate::capture_region::capture_region_bounds(&self.recorder.key, window, cx)
        else {
            return;
        };
        let delta = event.delta.pixel_delta(window.line_height());
        self.recorder.append(
            "Scroll",
            Step::Scroll {
                point: relative(event.position, region.bounds),
                delta_x: delta.x.as_f32(),
                delta_y: delta.y.as_f32(),
            },
        );
        cx.notify();
    }

    pub(crate) fn workshop(
        &mut self,
        command: Command,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Result<WorkshopSnapshot, StorybookAutomationError> {
        let owner = self
            .active_story(cx)
            .ok_or(StorybookAutomationError::NoActiveStory)?;
        let story = owner.read(cx);
        let key = story
            .story_key_label()
            .ok_or(StorybookAutomationError::NoActiveStory)?
            .to_owned();
        match command {
            Command::CheckKeyboard => {
                #[cfg(feature = "driver")]
                crate::gallery::inspection::check_keyboard(owner.clone(), window, cx)?;
                #[cfg(not(feature = "driver"))]
                return Err(invalid("Keyboard checks require the driver feature"));
            },
            Command::StartRecording { name } => {
                if self.is_running() || self.recorder.active {
                    return Err(StorybookAutomationError::AutomationBusy);
                }
                if name.trim().is_empty() || story.scenarios().iter().any(|s| s.key == name) {
                    return Err(invalid("Choose a unique recording name"));
                }
                let controls = story
                    .control_target()
                    .map(|t| t.snapshots(cx))
                    .transpose()
                    .map_err(|e| invalid(e.to_string()))?
                    .unwrap_or_default();
                let scenario = StoryScenario::new(&name, &name)
                    .presentation(self.state.read(cx).presentation())
                    .controls(controls.into_iter().map(|s| (s.spec.key, s.value)));
                self.recorder = Recorder {
                    key: key.clone(),
                    scenario,
                    active: true,
                    ..Default::default()
                };
                self.recorder.text(window, true);
                self.selected_tab = WorkbenchTab::Scenarios;
                self.scenario_run = None;
                self.suite = None;
                self.last_error = None;
                window.focus(&owner.focus_handle(cx), cx);
            },
            Command::StopRecording => {
                if !self.recorder.active {
                    return Err(invalid("Recorder is not running"));
                }
                self.recorder.text(window, false);
                self.recorder.active = false;
                self.recorder.down = None;
            },
            Command::ReplayRecording => {
                if self.is_running() || self.recorder.active {
                    return Err(StorybookAutomationError::AutomationBusy);
                }
                if key != self.recorder.key || self.recorder.scenario.steps.is_empty() {
                    return Err(invalid("No recording for this story"));
                }
                self.run_through(
                    key.clone(),
                    self.recorder.scenario.clone(),
                    RunMode::Recording,
                    window,
                    cx,
                );
            },
            Command::Debug { scenario_key } => {
                if self.is_running() || self.recorder.active {
                    return Err(StorybookAutomationError::AutomationBusy);
                }
                let scenario = crate::automation::find_declared_scenario(
                    &key,
                    story.scenarios(),
                    &scenario_key,
                )?;
                self.selected_tab = WorkbenchTab::Scenarios;
                self.run_through(key.clone(), scenario, RunMode::Debug, window, cx);
            },
            Command::Step | Command::Resume | Command::Stop => {
                if self.paused.is_none() {
                    return Err(invalid("Debugger is not paused"));
                }
                self.resume_debug(
                    match command {
                        Command::Step => StepDecision::Step,
                        Command::Resume => StepDecision::Continue,
                        _ => StepDecision::Stop,
                    },
                    window,
                    cx,
                );
            },
            Command::Status | Command::ReadRecording => {},
        }
        let recording = (self.recorder.key == key).then(|| self.recorder.scenario.clone());
        let rust = recording.as_ref().and_then(|s| s.rust_expression().ok());
        let mut error = self.recorder.error.clone();
        let status = if self.recorder.active {
            "recording"
        } else if self.paused.is_some() {
            "paused"
        } else if self.is_running() {
            "running"
        } else if let Some(ScenarioRunState::Finished {
            result, story_key, ..
        }) = &self.scenario_run
            && story_key == &key
        {
            if let Err(err) = result.as_ref() {
                error = Some(err.to_string());
                "failed"
            } else {
                "passed"
            }
        } else {
            "idle"
        };
        window.refresh();
        cx.notify();
        Ok(WorkshopSnapshot {
            story_key: key,
            status: status.into(),
            paused_at: self.paused.as_ref().map(|(i, _)| *i),
            recording,
            rust,
            error,
        })
    }

    pub(super) fn recording_tools(&self, key: &str, cx: &Context<Self>) -> AnyElement {
        let current = self.recorder.key == key;
        let active = self.recorder.active;
        let count = if current {
            self.recorder.scenario.steps.len()
        } else {
            0
        };
        h_flex()
            .px_4()
            .gap_2()
            .py_1()
            .flex_wrap()
            .child(
                Button::new("record-inputs")
                    .xsmall()
                    .outline()
                    .label(if active {
                        "Stop recording"
                    } else {
                        "Record inputs"
                    })
                    .disabled(self.is_running())
                    .on_click(cx.listener(|this, _, window, cx| {
                        let command = if this.recorder.active {
                            Command::StopRecording
                        } else {
                            Command::StartRecording {
                                name: "recorded".into(),
                            }
                        };
                        this.last_error = this
                            .workshop(command, window, cx)
                            .err()
                            .map(|e| e.to_string().into());
                    })),
            )
            .when(current, |bar| {
                bar.child(div().text_xs().child(format!("{count} steps")))
            })
            .when(!active && count > 0, |bar| {
                bar.child(
                    Button::new("replay-inputs")
                        .xsmall()
                        .label("Replay")
                        .disabled(self.is_running())
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.last_error = this
                                .workshop(Command::ReplayRecording, window, cx)
                                .err()
                                .map(|e| e.to_string().into());
                        })),
                )
                .child(
                    Button::new("copy-recorded-rust")
                        .xsmall()
                        .label("Copy Rust")
                        .on_click(cx.listener(|this, _, _, cx| {
                            if let Ok(code) = this.recorder.scenario.rust_expression() {
                                cx.write_to_clipboard(ClipboardItem::new_string(code));
                            }
                        })),
                )
            })
            .when_some(self.recorder.error.clone(), |bar, error| {
                bar.child(div().text_xs().text_color(cx.theme().danger).child(error))
            })
            .into_any_element()
    }
}
