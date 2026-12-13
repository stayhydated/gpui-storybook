use super::*;
use gpui_storybook_automation_gpui::interaction::{StepDecision, StepHook};

pub(super) enum RunMode {
    Full,
    Through(usize),
    Debug,
    Recording,
}

impl StoryWorkbench {
    pub(crate) fn step_hook(panel: &Entity<Self>, key: String) -> StepHook {
        let owner = panel.downgrade();
        Rc::new(move |index, next, window, cx| {
            if let Some(panel) = owner.upgrade() {
                panel.update(cx, |this, cx| {
                    if this
                        .active_story(cx)
                        .is_some_and(|item| item.read(cx).story_key_label() == Some(&key))
                    {
                        this.paused = Some((index, next));
                        if let Some(host) = this.state.read(cx).automation() {
                            host.publish("paused", Some(key.clone()), index.to_string());
                        }
                        cx.notify();
                    } else {
                        next(StepDecision::Stop, window, cx);
                    }
                });
            }
        })
    }

    pub(super) fn resume_debug(
        &mut self,
        decision: StepDecision,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some((_, resume)) = self.paused.take() {
            // The next step can immediately pause and update this panel again.
            window.defer(cx, move |window, cx| resume(decision, window, cx));
            cx.notify();
        }
    }
    pub(crate) fn run_all(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.is_running() {
            return;
        }
        let Some(host) = self.state.read(cx).automation() else {
            return;
        };
        self.selected_tab = WorkbenchTab::Scenarios;
        self.suite_running = true;
        self.suite = None;
        self.scenario_run = None;
        self.last_error = None;
        cx.notify();
        cx.spawn_in(window, async move |this, cx| {
            let report = host.run_suite(None).await;
            _ = this.update_in(cx, |this, window, cx| {
                this.suite_running = false;
                if report.as_ref().is_ok_and(|r| !r.results.is_empty()) {
                    this.restore_preview(cx);
                }
                this.rebuild_control_editors(window, cx);
                match report {
                    Ok(report) => this.suite = Some(report),
                    Err(error) => this.last_error = Some(error.to_string().into()),
                }
                window.refresh();
                cx.notify();
            });
        })
        .detach();
    }

    pub(super) fn run_scenario(
        &mut self,
        story_key: String,
        scenario: StoryScenario,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.run_through(story_key, scenario, RunMode::Full, window, cx);
    }

    pub(super) fn run_through(
        &mut self,
        story_key: String,
        scenario: StoryScenario,
        through: RunMode,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.is_running() {
            return;
        }
        self.suite = None;
        let automation = self.state.read(cx).automation();
        let Some(automation) = automation else {
            self.scenario_run = Some(ScenarioRunState::Finished {
                story_key,
                scenario,
                result: Box::new(Err(StorybookAutomationError::NoLiveHost)),
            });
            cx.notify();
            return;
        };

        let scenario_key = scenario.key.clone();
        let recorded = scenario.clone();
        automation.publish("scenario_started", Some(story_key.clone()), &scenario_key);
        self.scenario_run = Some(ScenarioRunState::Running {
            story_key: story_key.clone(),
            scenario,
        });
        cx.notify();

        cx.spawn_in(window, async move |this, cx| {
            let result = match through {
                RunMode::Through(count) => {
                    automation
                        .replay_through(&story_key, &scenario_key, count)
                        .await
                },
                RunMode::Full => {
                    automation
                        .run_scenario(Some(story_key.clone()), scenario_key)
                        .await
                },
                RunMode::Debug => automation.debug_scenario(&story_key, &scenario_key).await,
                RunMode::Recording => automation
                    .replay_recording(recorded.interaction_request(&story_key))
                    .await
                    .map(|interaction| StoryScenarioRunSnapshot {
                        scenario: recorded,
                        interaction,
                    }),
            };
            automation.publish(
                if result.is_ok() {
                    "scenario_passed"
                } else {
                    "scenario_failed"
                },
                Some(story_key.clone()),
                result
                    .as_ref()
                    .map(|ok| ok.scenario.key.clone())
                    .unwrap_or_else(|e| e.to_string()),
            );
            _ = this.update_in(cx, |this, window, cx| {
                let scenario = match &this.scenario_run {
                    Some(ScenarioRunState::Running { scenario, .. }) => scenario.clone(),
                    Some(ScenarioRunState::Finished { scenario, .. }) => scenario.clone(),
                    None => return,
                };
                if !matches!(result, Err(StorybookAutomationError::AutomationBusy)) {
                    this.restore_preview(cx);
                }
                this.scenario_run = Some(ScenarioRunState::Finished {
                    story_key,
                    scenario,
                    result: Box::new(result),
                });
                this.rebuild_control_editors(window, cx);
                window.refresh();
                cx.notify();
            });
        })
        .detach();
    }

    pub(crate) fn reset_active_story(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.is_running() {
            return;
        }
        let Some(story) = self.active_story(cx) else {
            return;
        };
        story.update(cx, |story, cx| {
            story.recreate_for_scenario(window, cx);
        });
        self.scenario_run = None;
        self.suite = None;
        self.rebuild_control_editors(window, cx);
        cx.notify();
    }

    // A live batch sizes captures in physical pixels. Return UI-initiated
    // runs to the selected logical viewport once the executor has finished.
    fn restore_preview(&self, cx: &mut App) {
        self.state
            .update(cx, |state, cx| state.apply_presentation(cx));
    }

    pub(super) fn render_story_reset_toolbar(
        &self,
        button_id: &'static str,
        header_selector: &'static str,
        reset_selector: &'static str,
        disabled: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        h_flex()
            .debug_selector(move || header_selector.to_owned())
            .flex_shrink_0()
            .justify_end()
            .px_4()
            .py_2()
            .border_b_1()
            .border_color(cx.theme().border)
            .bg(cx.theme().background)
            .gap_2()
            .when_some(self.paused.as_ref(), |bar, (i, _)| {
                bar.child(div().text_xs().child(format!("Step {}", i + 1)))
                    .child(
                        Button::new("debug-step")
                            .xsmall()
                            .label("Step")
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.resume_debug(StepDecision::Step, window, cx)
                            })),
                    )
                    .child(
                        Button::new("debug-continue")
                            .xsmall()
                            .label("Resume")
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.resume_debug(StepDecision::Continue, window, cx)
                            })),
                    )
                    .child(
                        Button::new("debug-stop")
                            .xsmall()
                            .label("Stop")
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.resume_debug(StepDecision::Stop, window, cx)
                            })),
                    )
            })
            .when(
                self.paused.is_none()
                    && self.selected_tab == WorkbenchTab::Scenarios
                    && self.state.read(cx).automation().is_some(),
                |bar| {
                    bar.child(
                        Button::new("workbench-run-all")
                            .small()
                            .outline()
                            .label(if self.suite_running {
                                "Running…"
                            } else {
                                "Run all tests"
                            })
                            .icon(IconName::CirclePlay)
                            .disabled(disabled)
                            .on_click(cx.listener(|this, _, window, cx| this.run_all(window, cx))),
                    )
                },
            )
            .when(self.paused.is_none(), |bar| {
                bar.child(
                    Button::new(button_id)
                        .debug_selector(move || reset_selector.to_owned())
                        .label("Reset")
                        .xsmall()
                        .ghost()
                        .disabled(disabled)
                        .on_click(cx.listener(move |this, _, window, cx| {
                            this.reset_active_story(window, cx);
                        })),
                )
            })
            .into_any_element()
    }

    pub(super) fn scenario_progress(error: &StorybookAutomationError) -> usize {
        match error {
            StorybookAutomationError::HostDisconnected {
                steps_dispatched, ..
            }
            | StorybookAutomationError::InteractionFailed {
                steps_dispatched, ..
            } => *steps_dispatched,
            _ => 0,
        }
    }

    pub(super) fn render_scenarios(
        &self,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let Some(story) = self.active_story(cx) else {
            return v_flex()
                .p_4()
                .text_color(cx.theme().muted_foreground)
                .child("Select a story")
                .into_any_element();
        };
        let story = story.read(cx);
        let story_key = story.story_key_label().unwrap_or_default().to_owned();
        let scenarios = story.scenarios().to_vec();

        let empty = scenarios.is_empty();
        let any_scenario_running = self.is_running();
        let toolbar = self.render_story_reset_toolbar(
            "reset-scenario-story",
            "workbench-scenarios-sticky-header",
            "workbench-scenarios-reset",
            any_scenario_running,
            cx,
        );

        let scenario_rows = scenarios.into_iter().map(|scenario| {
            let run = self.scenario_run.as_ref().filter(|run| match run {
                ScenarioRunState::Running {
                    story_key: run_story_key,
                    scenario: run_scenario,
                }
                | ScenarioRunState::Finished {
                    story_key: run_story_key,
                    scenario: run_scenario,
                    ..
                } => run_story_key == &story_key && run_scenario.key == scenario.key,
            });
            let running = matches!(run, Some(ScenarioRunState::Running { .. }));
            let scenario_for_run = scenario.clone();
            let story_key_for_run = story_key.clone();

            let step_rows = scenario.steps.iter().enumerate().map(|(index, step)| {
                let status = match run {
                    Some(ScenarioRunState::Running { .. }) => {
                        match self.paused.as_ref().map(|(i, _)| *i) {
                            Some(i) if index < i => "Passed",
                            Some(i) if index == i => "Paused",
                            None if index == 0 => "Running",
                            _ => "Queued",
                        }
                    },
                    Some(ScenarioRunState::Finished { result, .. }) => match result.as_ref() {
                        Ok(result) if index < result.interaction.steps_dispatched => "Passed",
                        Ok(_) => "Not run",
                        Err(error) => {
                            let completed = Self::scenario_progress(error);
                            if index < completed {
                                "Passed"
                            } else if index == completed {
                                "Failed"
                            } else {
                                "Not run"
                            }
                        },
                    },
                    None => "Ready",
                };

                let replay = scenario.clone();
                let key = story_key.clone();
                h_flex()
                    .justify_between()
                    .gap_2()
                    .child(
                        div()
                            .text_xs()
                            .child(format!("{}. {}", index + 1, step.name)),
                    )
                    .child(div().flex_1())
                    .child(
                        div()
                            .text_xs()
                            .text_color(cx.theme().muted_foreground)
                            .child(status),
                    )
                    .child(
                        Button::new(format!("replay-{}-{index}", scenario.key))
                            .xsmall()
                            .ghost()
                            .icon(IconName::CirclePlay)
                            .accessibility_label(format!("Replay through {}", step.name))
                            .tooltip("Recreate and replay through this step")
                            .disabled(any_scenario_running)
                            .on_click(cx.listener(move |this, _, window, cx| {
                                this.run_through(
                                    key.clone(),
                                    replay.clone(),
                                    RunMode::Through(index + 1),
                                    window,
                                    cx,
                                )
                            })),
                    )
            });

            v_flex()
                .id(format!("workbench-scenario-{}", scenario.key))
                .gap_2()
                .py_3()
                .border_b_1()
                .border_color(cx.theme().border)
                .child(
                    h_flex()
                        .justify_between()
                        .gap_2()
                        .child(
                            v_flex()
                                .flex_1()
                                .min_w_0()
                                .gap_0p5()
                                .child(div().text_sm().child(scenario.title.clone()))
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(cx.theme().muted_foreground)
                                        .child(scenario.key.clone()),
                                ),
                        )
                        .child(
                            Button::new(format!("debug-{}", scenario.key))
                                .xsmall()
                                .label("Debug")
                                .disabled(any_scenario_running)
                                .on_click({
                                    let key = story_key.clone();
                                    let debug = scenario.clone();
                                    cx.listener(move |this, _, window, cx| {
                                        this.run_through(
                                            key.clone(),
                                            debug.clone(),
                                            RunMode::Debug,
                                            window,
                                            cx,
                                        )
                                    })
                                }),
                        )
                        .child(
                            Button::new(format!("run-scenario-{}", scenario.key))
                                .debug_selector({
                                    let scenario_key = scenario.key.clone();
                                    move || format!("run-scenario-{scenario_key}")
                                })
                                .label(if running { "Running…" } else { "Run fresh" })
                                .xsmall()
                                .disabled(any_scenario_running)
                                .on_click(cx.listener(move |this, _, window, cx| {
                                    this.run_scenario(
                                        story_key_for_run.clone(),
                                        scenario_for_run.clone(),
                                        window,
                                        cx,
                                    );
                                })),
                        ),
                )
                .when(!scenario.description.is_empty(), |this| {
                    this.child(
                        div()
                            .text_xs()
                            .text_color(cx.theme().muted_foreground)
                            .child(scenario.description.clone()),
                    )
                })
                .child(v_flex().gap_1().children(step_rows))
                .when_some(run, |this, run| match run {
                    ScenarioRunState::Running { .. } => this,
                    ScenarioRunState::Finished { result, .. } => match result.as_ref() {
                        Ok(result) if result.scenario.steps.len() < scenario.steps.len() => this
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(crate::gallery::accent(cx))
                                    .child(format!(
                                        "Stopped after {} of {} steps · assertions pending",
                                        result.scenario.steps.len(),
                                        scenario.steps.len()
                                    )),
                            ),
                        Ok(result) => this.child(div().text_xs().child(format!(
                            "Passed · {} postconditions · {}",
                            result.interaction.postconditions.len(),
                            result
                                .interaction
                                .capture
                                .as_ref()
                                .map(|capture| capture.path.display().to_string())
                                .unwrap_or_else(|| "no capture".to_owned())
                        ))),
                        Err(error) => this.child(
                            div()
                                .text_xs()
                                .text_color(cx.theme().danger)
                                .child(error.to_string()),
                        ),
                    },
                })
        });

        v_flex()
            .id("workbench-scenarios")
            .size_full()
            .min_h_0()
            .overflow_hidden()
            .child(toolbar)
            .child(self.recording_tools(&story_key, cx))
            .child(
                div()
                    .debug_selector(|| "workbench-scenarios-items".to_owned())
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
                            .when_some(self.suite.as_ref(), |this, report| {
                                this.child(div().mt_2().font_semibold().text_sm().child(format!(
                                    "{} passed · {} failed",
                                    report.passed, report.failed
                                )))
                                .children(
                                    report.results.iter().map(|result| {
                                        let color = if result.error.is_some() {
                                            cx.theme().danger
                                        } else {
                                            cx.theme().foreground
                                        };
                                        let label =
                                            result.story_key.rsplit('-').next().unwrap_or_default();
                                        let key = result.story_key.clone();
                                        let host = self.state.read(cx).automation();
                                        h_flex()
                                            .gap_2()
                                            .text_xs()
                                            .flex_wrap()
                                            .child(
                                                Button::new(format!(
                                                    "open-result-{key}-{}",
                                                    result.scenario_key
                                                ))
                                                .xsmall()
                                                .ghost()
                                                .label(format!("{label} / {}", result.scenario_key))
                                                .on_click(cx.listener(
                                                    move |this, _, window, cx| {
                                                        if let Some(host) = host.clone() {
                                                            this.navigate_to(
                                                                host,
                                                                key.clone(),
                                                                window,
                                                                cx,
                                                            );
                                                        }
                                                    },
                                                )),
                                            )
                                            .child(div().text_color(color).child(
                                                result.error.clone().unwrap_or_else(|| {
                                                    format!(
                                                        "Passed · {} steps · {} ms",
                                                        result.steps_dispatched, result.duration_ms
                                                    )
                                                }),
                                            ))
                                    }),
                                )
                            })
                            .when(empty, |this| {
                                this.child(
                                    div()
                                        .py_3()
                                        .text_sm()
                                        .text_color(cx.theme().muted_foreground)
                                        .child("No scenarios for this story"),
                                )
                            })
                            .children(scenario_rows)
                            .when(!self.history.is_empty(), |this| {
                                this.child(div().text_sm().font_semibold().child("Recent runs"))
                                    .children(self.history.iter().map(|row| {
                                        div()
                                            .text_xs()
                                            .text_color(cx.theme().muted_foreground)
                                            .child(row.clone())
                                    }))
                            }),
                    ),
            )
            .into_any_element()
    }
}
