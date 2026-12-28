use super::*;

impl Gallery {
    pub(super) fn attach_automation_host(
        &self,
        mut receiver: StorybookAutomationCommandReceiver,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        cx.spawn_in(window, async move |this, cx| {
            while let Some(command) = receiver.recv().await {
                let _ = this.update_in(cx, |gallery, window, cx| {
                    gallery.handle_automation_command(command, window, cx);
                });
            }
        })
        .detach();
    }

    pub(crate) fn handle_automation_command(
        &mut self,
        command: StorybookAutomationCommand,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // The automation host must be able to prepaint the actual story route.
        if matches!(
            &command,
            StorybookAutomationCommand::CaptureCurrentStory { .. }
        ) {
            self.guides = super::guides::Guide::Off;
        }
        if self.docs
            && matches!(
                &command,
                StorybookAutomationCommand::OpenStory { .. }
                    | StorybookAutomationCommand::Inspect { .. }
                    | StorybookAutomationCommand::CaptureCurrentStory { .. }
                    | StorybookAutomationCommand::ListInteractionTargets { .. }
                    | StorybookAutomationCommand::ReadSemanticValues { .. }
            )
        {
            self.docs = false;
            cx.notify();
        }
        match command {
            StorybookAutomationCommand::Workshop { request, response } => {
                use crate::automation::WorkshopRequest;
                if matches!(
                    request,
                    WorkshopRequest::Debug { .. }
                        | WorkshopRequest::StartRecording { .. }
                        | WorkshopRequest::ReplayRecording
                ) {
                    self.docs = false;
                    self.focus_mode = false;
                    self.workbench_visible = true;
                    cx.notify();
                }
                let result = self
                    .workbench
                    .update(cx, |panel, cx| panel.workshop(request, window, cx));
                let _ = response.send(result);
            },
            StorybookAutomationCommand::Documentation { response } => {
                let _ = response.send(Ok(self.documentation(cx)));
            },
            StorybookAutomationCommand::Inspect { response } => {
                let state = self.workbench_state.clone();
                after_gallery_draw(window, move |window| {
                    window.on_next_frame(move |window, cx| {
                        let result = state
                            .read(cx)
                            .active_story()
                            .map(|entity| super::inspection::inspect(entity.read(cx), window, cx))
                            .ok_or(StorybookAutomationError::NoActiveStory);
                        let _ = response.send(result);
                    })
                });
            },
            StorybookAutomationCommand::OpenStory {
                key,
                response,
                _operation: operation,
            } => {
                let result = self.set_active_story_by_key(&key, cx);
                if result.is_ok() {
                    self.reveal_selection(window, cx);
                    self.sync_story_activation(window, cx);
                    if !key.contains('/')
                        && let Some(story) = &self.activated_story
                    {
                        story.read(cx).scroll_to_origin();
                    }
                }
                cx.notify();
                if result.is_ok() && key.contains('/') {
                    let automation = self.automation.clone().unwrap();
                    after_gallery_draw(window, move |window| {
                        window.on_next_frame(move |window, cx| {
                            let result =
                                if crate::capture_region::capture_region_bounds(&key, window, cx)
                                    .is_some()
                                {
                                    crate::capture_region::scroll_capture_region_into_view(
                                        &key, window, cx,
                                    );
                                    window.refresh();
                                    result
                                } else {
                                    if automation
                                        .current_story()
                                        .story
                                        .is_some_and(|s| s.capture_route_id == key)
                                    {
                                        let _ = automation
                                            .confirm_current_story(capture_route_story_key(&key));
                                    }
                                    Err(StorybookAutomationError::StoryNotFound { key })
                                };
                            operation.respond(response, result);
                        });
                    });
                    return;
                }
                operation.respond(response, result);
            },
            StorybookAutomationCommand::CaptureCurrentStory {
                request_id,
                frame,
                request,
                response,
                operation,
            } => {
                let quit_after_capture = request.quit_after_capture;
                match self.prepare_capture_current_story(&request, window, cx) {
                    Ok(story) => {
                        schedule_story_capture(
                            request_id, request, story, response, operation, frame, window,
                        );
                    },
                    Err(error) => {
                        eprintln!("gpui-storybook capture session failed: {error}");
                        operation.respond(response, Err(error));
                        if quit_after_capture {
                            std::process::exit(1);
                        }
                    },
                }
            },
            StorybookAutomationCommand::ReadControls { response } => {
                let result = self.workbench_state.read(cx).controls_snapshot(cx);
                let _ = response.send(result);
            },
            StorybookAutomationCommand::SetControl {
                key,
                value,
                response,
                _operation: operation,
            } => {
                let result = self
                    .workbench_state
                    .update(cx, |state, cx| state.set_control(&key, value, cx));
                cx.notify();
                operation.respond(response, result);
            },
            StorybookAutomationCommand::ResetControl {
                key,
                response,
                _operation: operation,
            } => {
                let result = self
                    .workbench_state
                    .update(cx, |state, cx| state.reset_control(key.as_deref(), cx));
                cx.notify();
                operation.respond(response, result);
            },
            StorybookAutomationCommand::ListActions { response } => {
                let _ = response.send(Ok(crate::automation::interaction::list_registered_actions(
                    cx,
                )));
            },
            StorybookAutomationCommand::ListInteractionTargets { response } => {
                let result = self
                    .automation
                    .as_ref()
                    .and_then(|automation| automation.current_story().story)
                    .or_else(|| self.active_story_snapshot(cx))
                    .ok_or(StorybookAutomationError::NoActiveStory);
                match result {
                    Ok(story) => {
                        after_gallery_draw(window, move |window| {
                            crate::automation::interaction::schedule_interaction_target_listing(
                                story,
                                response,
                                std::rc::Rc::new(
                                    crate::automation::capture::DesktopCaptureProvider,
                                ),
                                window,
                            )
                        });
                    },
                    Err(error) => {
                        let _ = response.send(Err(error));
                    },
                }
            },
            StorybookAutomationCommand::ReadSemanticValues { response } => {
                let result = self
                    .automation
                    .as_ref()
                    .and_then(|automation| automation.current_story().story)
                    .or_else(|| self.active_story_snapshot(cx))
                    .ok_or(StorybookAutomationError::NoActiveStory);
                match result {
                    Ok(story) => after_gallery_draw(window, move |window| {
                        crate::automation::schedule_semantic_value_read(story, response, window)
                    }),
                    Err(error) => {
                        let _ = response.send(Err(error));
                    },
                }
            },
            StorybookAutomationCommand::RunSteps {
                request_id,
                debug,
                request,
                fresh_story,
                response,
                progress,
                operation,
            } => {
                if response.is_closed() {
                    return;
                }
                let descriptor = request.clone();
                let prepared = (|| {
                    crate::automation::interaction::validate_interaction_request(&request)?;
                    let steps = crate::automation::interaction::prepare_interaction_steps(
                        &request.steps,
                        cx,
                    )?;
                    let target_size =
                        crate::automation::interaction::interaction_target_size(&request)?;
                    self.preflight(&request, cx)?;
                    self.docs = false;
                    self.guides = super::guides::Guide::Off;
                    if let Some(route) = &request.story_key {
                        // A section is only a candidate until it appears in the
                        // new frame. Never publish a nonexistent current route.
                        self.set_active_story_by_key(capture_route_story_key(route), cx)?;
                        self.reveal_selection(window, cx);
                    }
                    self.sync_story_activation(window, cx);
                    if fresh_story {
                        let story_entity = self
                            .workbench_state
                            .read(cx)
                            .active_story()
                            .ok_or(StorybookAutomationError::NoActiveStory)?;
                        story_entity.update(cx, |story, cx| {
                            story.recreate_for_scenario(window, cx);
                        });
                    }
                    if let Some(presentation) = request.presentation {
                        self.workbench_state.update(cx, |state, cx| {
                            state.set_viewport(presentation.viewport, cx);
                            state.set_background(presentation.background, cx);
                        });
                    }
                    self.workbench_state
                        .update(cx, |state, cx| state.apply_controls(&request.controls, cx))?;
                    let story = match (&self.automation, &request.story_key) {
                        (Some(host), Some(route)) => host.get_story(route)?,
                        _ => self
                            .automation
                            .as_ref()
                            .and_then(|a| a.current_story().story)
                            .or_else(|| self.active_story_snapshot(cx))
                            .ok_or(StorybookAutomationError::NoActiveStory)?,
                    };
                    let story_entity = self
                        .workbench_state
                        .read(cx)
                        .active_story()
                        .ok_or(StorybookAutomationError::NoActiveStory)?;
                    set_capture_target_size(&story_entity, window, target_size, cx);
                    if request.story_key.is_some() {
                        gpui_kit::Focusable::focus_handle(&story_entity, cx).focus(window, cx);
                    }
                    cx.notify();
                    window.refresh();
                    Ok((story, steps, request.postconditions, request.capture))
                })();

                match prepared {
                    Ok((story, steps, postconditions, capture)) => {
                        if response.is_closed() {
                            return;
                        }
                        let hook = debug
                            .then(|| StoryWorkbench::step_hook(&self.workbench, story.key.clone()));
                        let section = story
                            .capture_route_id
                            .contains('/')
                            .then(|| story.capture_route_id.clone());
                        let host = self.automation.clone();
                        let events = host.clone();
                        let event_key = story.key.clone();
                        let (tx, rx) = tokio::sync::oneshot::channel::<
                            Result<
                                crate::automation::StoryInteractionSnapshot,
                                StorybookAutomationError,
                            >,
                        >();
                        let retain = operation.clone();
                        let root = story.clone();
                        let started = web_time::Instant::now();
                        let owner = self.activated_story.clone();
                        cx.spawn_in(window, async move |this, cx| {
                            let Ok(result) = rx.await else { return };
                            let elapsed = started.elapsed().as_millis();
                            _ = this.update_in(cx, |gallery, window, cx| {
                                if let Some(host) = &gallery.automation {
                                    host.publish(
                                        if result.is_ok() {
                                            "completed"
                                        } else {
                                            "failed"
                                        },
                                        Some(root.capture_route_id.clone()),
                                        format!("{request_id} · {elapsed} ms"),
                                    );
                                }
                                if fresh_story {
                                    gallery.workspace.runs.insert(
                                        0,
                                        format!(
                                            "{} · {} · {} ms",
                                            root.title,
                                            if result.is_ok() { "Passed" } else { "Failed" },
                                            elapsed
                                        ),
                                    );
                                    gallery.workspace.runs.truncate(50);
                                    gallery.workbench.update(cx, |panel, cx| {
                                        panel.history.clone_from(&gallery.workspace.runs);
                                        cx.notify();
                                    });
                                    gallery.persist(cx);
                                }
                                if let Err(err) = &result
                                    && let Some(owner) = owner
                                    && gallery.activated_story.as_ref() == Some(&owner)
                                {
                                    super::failures::save(
                                        request_id,
                                        &root,
                                        &descriptor,
                                        err,
                                        owner.read(cx),
                                        window,
                                        cx,
                                    );
                                }
                            });
                            retain.respond(response, result);
                        })
                        .detach();
                        after_gallery_draw(window, move |window| {
                            if let (Some(route), Some(host)) = (section, host) {
                                window.on_next_frame(move |window, cx| {
                                    if host
                                        .current_story()
                                        .story
                                        .is_some_and(|s| s.key == capture_route_story_key(&route))
                                    {
                                        let key = if crate::capture_region::capture_region_bounds(
                                            &route, window, cx,
                                        )
                                        .is_some()
                                        {
                                            &route
                                        } else {
                                            capture_route_story_key(&route)
                                        };
                                        let _ = host.confirm_current_story(key);
                                    }
                                });
                            }
                            crate::automation::interaction::schedule_story_interaction(
                                crate::automation::interaction::PreparedStoryInteraction::builder()
                                    .maybe_step_hook(hook)
                                    .on_step(std::rc::Rc::new(move |i| {
                                        if let Some(host) = &events {
                                            host.publish(
                                                "step",
                                                Some(event_key.clone()),
                                                i.to_string(),
                                            );
                                        }
                                    }))
                                    .provider(std::rc::Rc::new(
                                        crate::automation::capture::DesktopCaptureProvider,
                                    ))
                                    .request_id(request_id)
                                    .story(story)
                                    .steps(steps)
                                    .postconditions(postconditions)
                                    .maybe_capture(capture)
                                    .response(tx)
                                    .progress(progress)
                                    .operation(operation)
                                    .build(),
                                window,
                            )
                        });
                    },
                    Err(error) => {
                        operation.respond(response, Err(error));
                    },
                }
            },
        }
    }
}

// GPUI invokes next-frame callbacks *before* drawing. Arm the executor's
// first callback from the next frame so it sees the newly selected route,
// even when the client sends a query immediately after navigation.
fn after_gallery_draw(window: &mut Window, schedule: impl FnOnce(&mut Window) + 'static) {
    window.refresh();
    window.on_next_frame(move |window, _| {
        schedule(window);
        window.refresh();
    });
}
