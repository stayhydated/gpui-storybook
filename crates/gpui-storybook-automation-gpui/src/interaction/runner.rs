use super::*;

/// The debugger stops only between steps. A continuation is consumed once,
/// never replaying a dispatched step, and retains the operation lease.
pub enum StepDecision {
    Step,
    Continue,
    Stop,
}
pub type StepContinuation = Box<dyn FnOnce(StepDecision, &mut Window, &mut App)>;
pub type StepHook = Rc<dyn Fn(usize, StepContinuation, &mut Window, &mut App)>;

/// A completely prepared batch and the host-owned exclusive operation lease.
/// The executor retains `Lease` until all submitted work settles, even when
/// the client drops its response receiver.
#[derive(bon::Builder)]
pub struct PreparedStoryInteraction<Lease: 'static> {
    /// Observes the zero-based index just before dispatch, including waits.
    pub(crate) on_step: Option<Rc<dyn Fn(usize)>>,
    pub(crate) step_hook: Option<StepHook>,
    pub(crate) provider: Rc<dyn InteractionCaptureProvider>,
    pub(crate) request_id: u64,
    pub(crate) story: StorySnapshot,
    pub(crate) steps: Vec<PreparedInteractionStep>,
    pub(crate) postconditions: Vec<StoryInteractionPostcondition>,
    pub(crate) capture: Option<StoryInteractionCaptureRequest>,
    pub(crate) response:
        oneshot::Sender<Result<StoryInteractionSnapshot, StorybookAutomationError>>,
    pub(crate) progress: Arc<AtomicUsize>,
    pub(crate) operation: Lease,
}

pub fn interaction_target_size(
    request: &StoryInteractionRequest,
) -> Result<Option<(u32, u32)>, StorybookAutomationError> {
    let size_request = StoryScreenshotRequest {
        width: request.width,
        height: request.height,
        viewport: request.viewport,
        ..StoryScreenshotRequest::default()
    };
    validate_capture_target_size(&size_request)
}

pub fn schedule_story_interaction<Lease: 'static>(
    interaction: PreparedStoryInteraction<Lease>,
    window: &mut Window,
) {
    window.on_next_frame(move |window, cx| {
        let resized = match interaction.provider.ensure_visible(
            &interaction.story.capture_route_id,
            window,
            cx,
        ) {
            Ok(resized) => resized,
            Err(error) => {
                let _ = interaction.response.send(Err(error));
                return;
            },
        };
        if resized {
            window.refresh();
            window.on_next_frame(move |window, cx| {
                prepare_interaction_route(interaction, window, cx)
            });
        } else {
            prepare_interaction_route(interaction, window, cx);
        }
    });
}

pub fn schedule_interaction_target_listing(
    story: StorySnapshot,
    response: oneshot::Sender<Result<StoryInteractionTargetsSnapshot, StorybookAutomationError>>,
    provider: Rc<dyn InteractionCaptureProvider>,
    window: &mut Window,
) {
    window.refresh();
    window.on_next_frame(move |window, cx| {
        let resized = match provider.ensure_visible(&story.capture_route_id, window, cx) {
            Ok(resized) => resized,
            Err(error) => {
                let _ = response.send(Err(error));
                return;
            },
        };
        if resized {
            window.refresh();
            window.on_next_frame(move |window, cx| {
                prepare_interaction_target_listing(story, response, provider, window, cx);
            });
        } else {
            prepare_interaction_target_listing(story, response, provider, window, cx);
        }
    });
}

fn prepare_interaction_target_listing(
    story: StorySnapshot,
    response: oneshot::Sender<Result<StoryInteractionTargetsSnapshot, StorybookAutomationError>>,
    provider: Rc<dyn InteractionCaptureProvider>,
    window: &mut Window,
    cx: &App,
) {
    if !scroll_capture_region_into_view(&story.capture_route_id, window, cx) {
        let _ = response.send(Err(
            StorybookAutomationError::InteractionTargetsUnavailable {
                route: story.capture_route_id,
            },
        ));
        return;
    }
    window.refresh();
    window.on_next_frame(move |window, cx| {
        let result = provider
            .validate_host(&story.capture_route_id, window, cx)
            .and_then(|()| rendered_interaction_targets(story, window, cx));
        let _ = response.send(result);
    });
}

fn prepare_interaction_route<Lease: 'static>(
    interaction: PreparedStoryInteraction<Lease>,
    window: &mut Window,
    cx: &App,
) {
    if let Err(error) =
        interaction
            .provider
            .validate_host(&interaction.story.capture_route_id, window, cx)
    {
        let _ = interaction.response.send(Err(error));
        return;
    }

    if !scroll_capture_region_into_view(&interaction.story.capture_route_id, window, cx) {
        let _ = interaction
            .response
            .send(Err(StorybookAutomationError::CaptureUnavailable {
                message: format!(
                    "capture route `{}` was not rendered by the current story view",
                    interaction.story.capture_route_id
                ),
            }));
        return;
    }

    window.refresh();
    window.on_next_frame(move |window, cx| start_interaction_runner(interaction, window, cx));
}

pub(super) struct InteractionRunner<Lease: 'static> {
    pub(super) on_step: Option<Rc<dyn Fn(usize)>>,
    pub(super) step_hook: Option<StepHook>,
    pub(super) provider: Rc<dyn InteractionCaptureProvider>,
    pub(super) request_id: u64,
    pub(super) story: StorySnapshot,
    pub(super) steps: VecDeque<(usize, PreparedInteractionStep)>,
    pub(super) postconditions: Vec<StoryInteractionPostcondition>,
    pub(super) postcondition_index: usize,
    pub(super) postcondition_results: Vec<StoryInteractionPostconditionSnapshot>,
    pub(super) capture: Option<StoryInteractionCaptureRequest>,
    pub(super) response:
        oneshot::Sender<Result<StoryInteractionSnapshot, StorybookAutomationError>>,
    pub(super) progress: Arc<AtomicUsize>,
    pub(super) observations: Vec<StoryInteractionObservation>,
    pub(super) _operation: Lease,
}

fn start_interaction_runner<Lease: 'static>(
    interaction: PreparedStoryInteraction<Lease>,
    window: &mut Window,
    cx: &mut App,
) {
    if let Err(error) =
        interaction
            .provider
            .validate_host(&interaction.story.capture_route_id, window, cx)
    {
        let _ = interaction.response.send(Err(error));
        return;
    }

    let Some(region) = capture_region_bounds(&interaction.story.capture_route_id, window, cx)
    else {
        let _ = interaction
            .response
            .send(Err(StorybookAutomationError::CaptureUnavailable {
                message: format!(
                    "capture route `{}` was not rendered by the current story view",
                    interaction.story.capture_route_id
                ),
            }));
        return;
    };

    let mut steps = VecDeque::with_capacity(interaction.steps.len());
    for (step_index, step) in interaction.steps.into_iter().enumerate() {
        match resolve_step_point(step, step_index, &region.bounds) {
            Ok(step) => steps.push_back((step_index, step)),
            Err(error) => {
                let _ = interaction.response.send(Err(error));
                return;
            },
        }
    }

    run_interaction(
        InteractionRunner {
            on_step: interaction.on_step,
            step_hook: interaction.step_hook,
            provider: interaction.provider,
            request_id: interaction.request_id,
            story: interaction.story,
            steps,
            postconditions: interaction.postconditions,
            postcondition_index: 0,
            postcondition_results: Vec::new(),
            capture: interaction.capture,
            response: interaction.response,
            progress: interaction.progress,
            observations: Vec::new(),
            _operation: interaction.operation,
        },
        window,
        cx,
    );
}

fn resolve_step_point(
    step: PreparedInteractionStep,
    step_index: usize,
    bounds: &gpui::Bounds<gpui::Pixels>,
) -> Result<PreparedInteractionStep, StorybookAutomationError> {
    let resolve = |point: StoryPoint| {
        resolve_story_point(point, bounds).map_err(|message| {
            StorybookAutomationError::InvalidInteractionStep {
                step_index,
                message,
            }
        })
    };
    match step {
        PreparedInteractionStep::PointerMove(point) => {
            resolve(point).map(PreparedInteractionStep::PointerMove)
        },
        #[cfg(feature = "driver")]
        PreparedInteractionStep::PointerDrag(from, to) => Ok(PreparedInteractionStep::PointerDrag(
            resolve(from)?,
            resolve(to)?,
        )),
        PreparedInteractionStep::PointerClick {
            point,
            button,
            click_count,
            modifiers,
        } => resolve(point).map(|point| PreparedInteractionStep::PointerClick {
            point,
            button,
            click_count,
            modifiers,
        }),
        PreparedInteractionStep::Scroll {
            point,
            delta_x,
            delta_y,
        } => resolve(point).map(|point| PreparedInteractionStep::Scroll {
            point,
            delta_x,
            delta_y,
        }),
        step => Ok(step),
    }
}

fn resolve_target_click(
    step: PreparedInteractionStep,
    step_index: usize,
    story: &StorySnapshot,
    window: &Window,
    cx: &App,
) -> Result<PreparedInteractionStep, StorybookAutomationError> {
    let PreparedInteractionStep::ClickTarget {
        key,
        button,
        click_count,
        modifiers,
    } = step
    else {
        return Ok(step);
    };

    let targets = rendered_interaction_targets(story.clone(), window, cx)?.targets;
    let target = targets
        .iter()
        .find(|target| target.key == key)
        .ok_or_else(|| StorybookAutomationError::InteractionTargetNotFound {
            route: story.capture_route_id.clone(),
            key: key.clone(),
        })?;
    if let Some(state) = &target.observed
        && (!state.visible || state.disabled == Some(true))
    {
        return Err(StorybookAutomationError::InvalidInteractionStep {
            step_index,
            message: format!("interaction target `{key}` is hidden or disabled"),
        });
    }
    let target_bounds = target.bounds;
    if !target_bounds.x.is_finite()
        || !target_bounds.y.is_finite()
        || !target_bounds.width.is_finite()
        || !target_bounds.height.is_finite()
        || target_bounds.width <= 0.0
        || target_bounds.height <= 0.0
    {
        return Err(StorybookAutomationError::InvalidInteractionStep {
            step_index,
            message: format!("interaction target `{key}` has no usable area"),
        });
    }

    let region = capture_region_bounds(&story.capture_route_id, window, cx).ok_or_else(|| {
        StorybookAutomationError::CaptureUnavailable {
            message: format!(
                "capture route `{}` was not rendered by the current story view",
                story.capture_route_id
            ),
        }
    })?;
    let point = resolve_story_point(
        StoryPoint {
            space: StoryPointSpace::LogicalPixels,
            x: target_bounds.x + target_bounds.width / 2.0,
            y: target_bounds.y + target_bounds.height / 2.0,
        },
        &region.bounds,
    )
    .map_err(|message| StorybookAutomationError::InvalidInteractionStep {
        step_index,
        message,
    })?;

    Ok(PreparedInteractionStep::PointerClick {
        point,
        button,
        click_count,
        modifiers,
    })
}

pub(super) fn resolve_story_point(
    point: StoryPoint,
    bounds: &gpui::Bounds<gpui::Pixels>,
) -> Result<StoryPoint, String> {
    let origin_x = f32::from(bounds.origin.x);
    let origin_y = f32::from(bounds.origin.y);
    let width = f32::from(bounds.size.width);
    let height = f32::from(bounds.size.height);
    if !origin_x.is_finite()
        || !origin_y.is_finite()
        || !width.is_finite()
        || !height.is_finite()
        || width <= 0.0
        || height <= 0.0
    {
        return Err("the rendered capture region has no usable area".to_owned());
    }

    let (x, y) = match point.space {
        StoryPointSpace::Normalized => (point.x * width, point.y * height),
        StoryPointSpace::LogicalPixels => {
            if point.x < 0.0 || point.y < 0.0 || point.x > width || point.y > height {
                return Err(format!(
                    "logical point ({}, {}) is outside the rendered route size ({width}, {height})",
                    point.x, point.y
                ));
            }
            (point.x, point.y)
        },
    };

    // Capture bounds are half-open hit-testing regions. Preserve the public
    // inclusive endpoint contract while keeping `1.0`/`extent` on the story
    // side of the boundary instead of targeting adjacent Storybook chrome.
    let right = origin_x + width;
    let bottom = origin_y + height;
    let max_x = right.next_down();
    let max_y = bottom.next_down();
    if max_x < origin_x || max_y < origin_y {
        return Err("the rendered capture region has no usable area".to_owned());
    }

    Ok(StoryPoint {
        space: StoryPointSpace::LogicalPixels,
        x: (origin_x + x).clamp(origin_x, max_x),
        y: (origin_y + y).clamp(origin_y, max_y),
    })
}

fn run_interaction<Lease: 'static>(
    runner: InteractionRunner<Lease>,
    window: &mut Window,
    cx: &mut App,
) {
    run_until_break(runner, false, window, cx);
}

fn run_until_break<Lease: 'static>(
    mut runner: InteractionRunner<Lease>,
    mut released: bool,
    window: &mut Window,
    cx: &mut App,
) {
    if let Err(error) = runner
        .provider
        .validate_host(&runner.story.capture_route_id, window, cx)
    {
        send_interaction_failure(runner, error);
        return;
    }

    while let Some((step_index, _)) = runner.steps.front() {
        if !released && let Some(pause) = runner.step_hook.clone() {
            let index = *step_index;
            let bounds =
                capture_region_bounds(&runner.story.capture_route_id, window, cx).map(|r| r.bounds);
            let focus = window.focused(cx);
            let resume: StepContinuation = Box::new(move |decision, window, cx| {
                let current = capture_region_bounds(&runner.story.capture_route_id, window, cx)
                    .map(|r| r.bounds);
                if matches!(decision, StepDecision::Stop) || current.is_none() || current != bounds
                {
                    send_interaction_failure(
                        runner,
                        StorybookAutomationError::InvalidInteractionStep {
                            step_index: index,
                            message: "Debug session stopped or story moved".into(),
                        },
                    );
                    return;
                }
                if matches!(decision, StepDecision::Continue) {
                    runner.step_hook = None;
                }
                if let Some(focus) = focus {
                    window.focus(&focus, cx);
                }
                run_until_break(runner, true, window, cx);
            });
            pause(index, resume, window, cx);
            return;
        }
        released = false;
        let (step_index, step) = runner.steps.pop_front().unwrap();
        if let Some(notify) = &runner.on_step {
            notify(step_index);
        }
        let step = match step {
            PreparedInteractionStep::WaitFrames(count) => {
                schedule_wait_frames(runner, step_index, count, window);
                return;
            },
            PreparedInteractionStep::WaitForValue(condition) => {
                schedule_semantic_check(
                    runner,
                    condition,
                    0,
                    SemanticContinuation::Step(step_index),
                    window,
                );
                return;
            },
            step => step,
        };

        let step = match resolve_target_click(step, step_index, &runner.story, window, cx) {
            Ok(step) => step,
            Err(error) => {
                send_interaction_failure(runner, error);
                return;
            },
        };

        let defer_continuation = matches!(&step, PreparedInteractionStep::DispatchAction(_));
        let dispatches = dispatch_step(step, window, cx);
        runner.observations.push(StoryInteractionObservation {
            step_index,
            dispatches,
            value_match: None,
        });
        runner.progress.fetch_add(1, Ordering::SeqCst);
        if defer_continuation {
            // GPUI queues action dispatch at the end of the current effect cycle.
            // Queue continuation after it so the next request step cannot overtake
            // the action handler.
            window.defer(cx, move |window, cx| run_interaction(runner, window, cx));
            return;
        }
    }

    finish_interaction(runner, window, cx);
}

fn schedule_wait_frames<Lease: 'static>(
    runner: InteractionRunner<Lease>,
    step_index: usize,
    remaining: u16,
    window: &mut Window,
) {
    window.refresh();
    window.on_next_frame(move |window, cx| {
        if let Err(error) =
            runner
                .provider
                .validate_host(&runner.story.capture_route_id, window, cx)
        {
            send_interaction_failure(runner, error);
            return;
        }

        if remaining > 1 {
            schedule_wait_frames(runner, step_index, remaining - 1, window);
        } else {
            let mut runner = runner;
            runner.observations.push(StoryInteractionObservation {
                step_index,
                dispatches: vec![StoryInteractionDispatch::Dispatched],
                value_match: None,
            });
            runner.progress.fetch_add(1, Ordering::SeqCst);
            run_interaction(runner, window, cx);
        }
    });
}

pub(super) fn dispatch_step(
    step: PreparedInteractionStep,
    window: &mut Window,
    cx: &mut App,
) -> Vec<StoryInteractionDispatch> {
    match step {
        PreparedInteractionStep::FocusNext => {
            window.focus_next(cx);
            vec![StoryInteractionDispatch::Dispatched]
        },
        PreparedInteractionStep::FocusPrevious => {
            window.focus_prev(cx);
            vec![StoryInteractionDispatch::Dispatched]
        },
        PreparedInteractionStep::Blur => {
            window.blur(cx);
            vec![StoryInteractionDispatch::Dispatched]
        },
        PreparedInteractionStep::Keystrokes(keys) => keys
            .into_iter()
            .map(|key| {
                let release = gpui::KeyUpEvent {
                    keystroke: key.clone(),
                };
                let handled = window.dispatch_keystroke(key, cx);
                let released = window.dispatch_event(PlatformInput::KeyUp(release), cx);
                StoryInteractionDispatch::Input {
                    handled: handled || !released.propagate,
                }
            })
            .collect(),
        PreparedInteractionStep::Text(text) => vec![StoryInteractionDispatch::Input {
            handled: window.dispatch_keystroke(text, cx),
        }],
        PreparedInteractionStep::DispatchAction(action) => {
            window.dispatch_action(action, cx);
            vec![StoryInteractionDispatch::Dispatched]
        },
        #[cfg(feature = "driver")]
        PreparedInteractionStep::PointerDrag(from, to) => {
            use gpui_kit::test::TestWindowExt as _;
            window.drag(window_point(from), window_point(to), cx);
            vec![StoryInteractionDispatch::Dispatched]
        },
        PreparedInteractionStep::PointerMove(point) => vec![dispatch_platform_event(
            PlatformInput::MouseMove(MouseMoveEvent {
                position: window_point(point),
                ..MouseMoveEvent::default()
            }),
            window,
            cx,
        )],
        PreparedInteractionStep::PointerClick {
            point,
            button,
            click_count,
            modifiers,
        } => {
            let position = window_point(point);
            let button = mouse_button(button);
            let modifiers = gpui_modifiers(&modifiers);
            vec![
                dispatch_platform_event(
                    PlatformInput::MouseMove(MouseMoveEvent {
                        position,
                        modifiers,
                        ..MouseMoveEvent::default()
                    }),
                    window,
                    cx,
                ),
                dispatch_platform_event(
                    PlatformInput::MouseDown(MouseDownEvent {
                        button,
                        position,
                        modifiers,
                        click_count: usize::from(click_count),
                        first_mouse: false,
                    }),
                    window,
                    cx,
                ),
                dispatch_platform_event(
                    PlatformInput::MouseUp(MouseUpEvent {
                        button,
                        position,
                        modifiers,
                        click_count: usize::from(click_count),
                    }),
                    window,
                    cx,
                ),
            ]
        },
        PreparedInteractionStep::Scroll {
            point: story_point,
            delta_x,
            delta_y,
        } => vec![dispatch_platform_event(
            PlatformInput::Scroll(ScrollEvent {
                position: window_point(story_point),
                delta: ScrollDelta::Pixels(point(px(delta_x), px(delta_y))),
                modifiers: Modifiers::none(),
                touch_phase: TouchPhase::Moved,
                source: ScrollSource::Pointer,
            }),
            window,
            cx,
        )],
        PreparedInteractionStep::ClickTarget { .. } => {
            unreachable!("semantic target clicks are resolved at dispatch")
        },
        PreparedInteractionStep::WaitFrames(_) | PreparedInteractionStep::WaitForValue(_) => {
            unreachable!("wait steps are scheduled")
        },
    }
}

fn dispatch_platform_event(
    event: PlatformInput,
    window: &mut Window,
    cx: &mut App,
) -> StoryInteractionDispatch {
    let result = window.dispatch_event(event, cx);
    StoryInteractionDispatch::PlatformEvent {
        propagated: result.propagate,
        default_prevented: result.default_prevented,
    }
}

fn window_point(story_point: StoryPoint) -> gpui::Point<gpui::Pixels> {
    debug_assert_eq!(story_point.space, StoryPointSpace::LogicalPixels);
    point(px(story_point.x), px(story_point.y))
}

fn mouse_button(button: StoryMouseButton) -> gpui::MouseButton {
    match button {
        StoryMouseButton::Left => gpui::MouseButton::Left,
        StoryMouseButton::Right => gpui::MouseButton::Right,
        StoryMouseButton::Middle => gpui::MouseButton::Middle,
    }
}

fn gpui_modifiers(modifiers: &StoryModifiers) -> Modifiers {
    let mut result = Modifiers::none();
    for modifier in &modifiers.0 {
        match modifier {
            StoryModifier::Control => result.control = true,
            StoryModifier::Alt => result.alt = true,
            StoryModifier::Shift => result.shift = true,
            StoryModifier::Platform => result.platform = true,
            StoryModifier::Function => result.function = true,
        }
    }
    result
}

fn finish_interaction<Lease: 'static>(
    runner: InteractionRunner<Lease>,
    window: &mut Window,
    cx: &mut App,
) {
    if !runner.postconditions.is_empty() {
        schedule_postcondition_check(runner, window);
        return;
    }

    finish_interaction_capture(runner, window, cx);
}

enum SemanticContinuation {
    Step(usize),
    Postcondition,
}

pub(super) fn schedule_postcondition_check<Lease: 'static>(
    runner: InteractionRunner<Lease>,
    window: &mut Window,
) {
    let condition = runner.postconditions[runner.postcondition_index].clone();
    schedule_semantic_check(
        runner,
        condition,
        0,
        SemanticContinuation::Postcondition,
        window,
    );
}

fn schedule_semantic_check<Lease: 'static>(
    mut runner: InteractionRunner<Lease>,
    condition: StoryInteractionPostcondition,
    frames_waited: u16,
    continuation: SemanticContinuation,
    window: &mut Window,
) {
    let frames_waited = frames_waited.saturating_add(1);
    window.refresh();
    window.on_next_frame(move |window, cx| {
        if let Err(error) =
            runner
                .provider
                .validate_host(&runner.story.capture_route_id, window, cx)
        {
            send_interaction_failure(runner, error);
            return;
        }

        let values = match rendered_semantic_values(runner.story.clone(), window, cx) {
            Ok(snapshot) => snapshot.values,
            Err(error) => {
                send_interaction_failure(runner, error);
                return;
            },
        };
        if let Some(actual) = values
            .into_iter()
            .find(|value| value.key == condition.value_key)
        {
            let actual_value = condition
                .json_pointer
                .as_deref()
                .map_or(Some(&actual.value), |pointer| actual.value.pointer(pointer));
            if actual_value == Some(&condition.expected) {
                let result = StoryInteractionPostconditionSnapshot {
                    value_key: condition.value_key,
                    json_pointer: condition.json_pointer,
                    expected: condition.expected,
                    actual,
                    frames_waited,
                };
                match continuation {
                    SemanticContinuation::Step(step_index) => {
                        runner.observations.push(StoryInteractionObservation {
                            step_index,
                            dispatches: Vec::new(),
                            value_match: Some(result),
                        });
                        runner.progress.fetch_add(1, Ordering::SeqCst);
                        run_interaction(runner, window, cx);
                    },
                    SemanticContinuation::Postcondition => {
                        runner.postcondition_results.push(result);
                        runner.postcondition_index += 1;
                        if runner.postcondition_index == runner.postconditions.len() {
                            finish_interaction_capture(runner, window, cx);
                        } else {
                            schedule_postcondition_check(runner, window);
                        }
                    },
                }
                return;
            }
        }

        if frames_waited >= condition.frame_limit() {
            let max_frames = condition.frame_limit();
            let error = StorybookAutomationError::SemanticValueWaitTimedOut {
                route: runner.story.capture_route_id.clone(),
                key: condition.value_key,
                max_frames,
            };
            send_interaction_failure(runner, error);
            return;
        }
        schedule_semantic_check(runner, condition, frames_waited, continuation, window);
    });
}

fn finish_interaction_capture<Lease: 'static>(
    runner: InteractionRunner<Lease>,
    window: &mut Window,
    cx: &mut App,
) {
    if let Err(error) = runner
        .provider
        .validate_host(&runner.story.capture_route_id, window, cx)
    {
        send_interaction_failure(runner, error);
        return;
    }

    if let Some(capture) = runner.capture.clone() {
        window.refresh();
        window.on_next_frame(move |window, cx| {
            let capture_result = runner.provider.capture(
                runner.request_id,
                StoryScreenshotRequest {
                    output_path: capture.output_path,
                    ..StoryScreenshotRequest::default()
                },
                runner.story.clone(),
                window,
                cx,
            );
            match capture_result {
                Ok(capture) => send_interaction_snapshot(runner, Some(capture), window, cx),
                Err(error) => send_interaction_failure(runner, error),
            }
        });
    } else {
        window.refresh();
        window.on_next_frame(move |window, cx| send_interaction_snapshot(runner, None, window, cx));
    }
}

fn send_interaction_failure<Lease: 'static>(
    runner: InteractionRunner<Lease>,
    error: StorybookAutomationError,
) {
    let steps_dispatched = runner.progress.load(Ordering::SeqCst);
    let _ = runner
        .response
        .send(Err(StorybookAutomationError::InteractionFailed {
            request_id: runner.request_id,
            steps_dispatched,
            message: error.to_string(),
        }));
}

fn send_interaction_snapshot<Lease: 'static>(
    runner: InteractionRunner<Lease>,
    capture: Option<StoryCaptureSnapshot>,
    window: &Window,
    cx: &App,
) {
    if let Err(error) = runner
        .provider
        .validate_host(&runner.story.capture_route_id, window, cx)
    {
        send_interaction_failure(runner, error);
        return;
    }

    let steps_dispatched = runner.progress.load(Ordering::SeqCst);
    let _ = runner.response.send(Ok(StoryInteractionSnapshot {
        request_id: runner.request_id,
        story: runner.story,
        steps_dispatched,
        observations: runner.observations,
        focused: window.focused(cx).is_some(),
        postconditions: runner.postcondition_results,
        capture,
    }));
}
