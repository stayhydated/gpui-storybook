use super::*;
use crate::controls::{
    ControlBounds, ControlError, ControlKind, ControlSpec, ControlValue, StoryControls,
};
use crate::registry::{RegisteredStoryMetadata, StoryKey, StoryName};
use crate::story::Story;
use crate::storybook_window_ui::StorybookWindowUi;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{Focusable, Modifiers, TestAppContext, VisualTestContext, point};
use tokio::sync::oneshot;

// Wake synchronously, as a client on another executor can submit its next
// mutation before the gallery returns from sending a response.
fn check_lease_on_reply<T>(
    automation: &SharedStorybookAutomation,
    receiver: &mut oneshot::Receiver<T>,
) {
    use std::sync::Arc;
    use std::task::{Wake, Waker};

    struct NextCommand(SharedStorybookAutomation);
    impl Wake for NextCommand {
        fn wake(self: Arc<Self>) {
            self.0
                .begin_operation()
                .expect("the completed command must release its lease before waking the client");
        }
    }

    let waker = Waker::from(Arc::new(NextCommand(automation.clone())));
    let mut cx = std::task::Context::from_waker(&waker);
    assert!(std::pin::Pin::new(receiver).poll(&mut cx).is_pending());
}

struct ControlledStory {
    focus_handle: gpui_kit::FocusHandle,
    enabled: bool,
}

#[derive(Default)]
struct StoryActivations(Vec<bool>);
impl gpui_kit::Global for StoryActivations {}

impl StoryControls for ControlledStory {
    fn control_specs(&self) -> Vec<ControlSpec> {
        vec![ControlSpec {
            key: "enabled".to_owned(),
            label: "Enabled".to_owned(),
            description: String::new(),
            category: "Properties".to_owned(),
            kind: ControlKind::Checkbox,
            default: ControlValue::Boolean(false),
            bounds: ControlBounds::default(),
            options: Vec::new(),
        }]
    }

    fn control_value(&self, key: &str) -> Result<ControlValue, ControlError> {
        match key {
            "enabled" => Ok(ControlValue::Boolean(self.enabled)),
            _ => Err(ControlError::UnknownControl {
                key: key.to_owned(),
            }),
        }
    }

    fn set_control_value(&mut self, key: &str, value: ControlValue) -> Result<(), ControlError> {
        match (key, value) {
            ("enabled", ControlValue::Boolean(value)) => {
                self.enabled = value;
                Ok(())
            },
            _ => Err(ControlError::UnknownControl {
                key: key.to_owned(),
            }),
        }
    }
}

impl Focusable for ControlledStory {
    fn focus_handle(&self, _: &App) -> gpui_kit::FocusHandle {
        self.focus_handle.clone()
    }
}

impl Render for ControlledStory {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().child(self.enabled.to_string())
    }
}

impl Story for ControlledStory {
    fn title(_: &App) -> String {
        "Controlled".to_owned()
    }

    fn new_view(_: &mut Window, cx: &mut App) -> Entity<Self> {
        cx.new(|cx| Self {
            focus_handle: cx.focus_handle(),
            enabled: false,
        })
    }

    fn on_active(&mut self, active: bool, _: &mut Window, cx: &mut App) {
        if cx.has_global::<StoryActivations>() {
            cx.global_mut::<StoryActivations>().0.push(active);
        }
    }
}

#[gpui_kit::test]
async fn gallery_activates_selected_stories_and_their_fresh_scenario_instances(
    cx: &mut TestAppContext,
) {
    cx.update(gpui_kit::init);
    cx.update(|cx| cx.set_global(StoryActivations::default()));
    let automation = crate::automation::StorybookAutomation::new();
    let automation_for_view = automation.clone();
    let window = cx
        .update(|cx| {
            cx.open_window(Default::default(), move |window, cx| {
                let stories = [("crate-One", "One"), ("crate-Two", "Two")]
                    .into_iter()
                    .map(|(key, name)| {
                        let story = StoryContainer::panel::<ControlledStory>(window, cx);
                        story.update(cx, |story, _| {
                            story.set_registration_metadata(RegisteredStoryMetadata::new(
                                StoryKey::new(key),
                                StoryName::new(name),
                                None,
                                "crate",
                                "/tmp/crate",
                                "src/stories.rs",
                                1,
                            ));
                        });
                        story
                    })
                    .collect();
                Gallery::view_with_automation(stories, None, automation_for_view, window, cx)
            })
        })
        .await
        .expect("gallery opens");
    window
        .update(cx, |gallery, window, cx| {
            assert_eq!(cx.global::<StoryActivations>().0, [true]);
            for key in ["crate-One", "crate-Two"] {
                let (response, mut result) = oneshot::channel();
                gallery.handle_automation_command(
                    StorybookAutomationCommand::OpenStory {
                        key: key.into(),
                        response,
                        _operation: automation.begin_operation().expect("operation starts"),
                    },
                    window,
                    cx,
                );
                result
                    .try_recv()
                    .expect("selection responds")
                    .expect("story opens");
            }
            assert_eq!(cx.global::<StoryActivations>().0, [true, false, true]);
            let selected = gallery
                .workbench_state
                .read(cx)
                .active_story()
                .expect("story selected");
            selected.update(cx, |story, cx| {
                assert!(story.recreate_for_scenario(window, cx));
            });
            assert_eq!(
                cx.global::<StoryActivations>().0,
                [true, false, true, false, true]
            );
        })
        .expect("gallery remains open");
}

fn story(
    key: &'static str,
    name: &'static str,
    title: &'static str,
    window: &mut Window,
    cx: &mut App,
) -> Entity<StoryContainer> {
    cx.new(|cx| {
        let mut story = StoryContainer::new(window, cx);
        story.name = title.into();
        story.set_registration_metadata(RegisteredStoryMetadata::new(
            StoryKey::new(key),
            StoryName::new(name),
            None,
            "crate",
            "/tmp/crate",
            "src/stories.rs",
            1,
        ));
        story
    })
}

#[gpui_kit::test]
async fn gallery_selects_by_title_key_and_automation_command(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let automation = crate::automation::StorybookAutomation::new();
    let automation_for_view = automation.clone();
    let window = cx
        .update(|cx| {
            cx.open_window(Default::default(), move |window, cx| {
                let button = story("crate-ButtonStory", "ButtonStory", "Button", window, cx);
                let table = story("crate-TableStory", "TableStory", "Table", window, cx);
                Gallery::view_with_automation(
                    vec![button, table],
                    Some("TableStory"),
                    automation_for_view,
                    window,
                    cx,
                )
            })
        })
        .await
        .expect("gallery window should open");

    window
        .update(cx, |gallery, window, cx| {
            assert_eq!(gallery.active_index, Some(1));
            assert!(gallery.left_sidebar_visible);
            assert!(gallery.workbench_visible);
            assert!(gallery.workbench_state.read(cx).automation().is_some());
            assert_eq!(
                gallery
                    .active_story_snapshot(cx)
                    .expect("table should be active")
                    .key,
                "crate-TableStory"
            );

            gallery.set_active_story("ButtonStory", cx);
            assert_eq!(gallery.active_index, Some(0));
            gallery.set_active_story("MissingStory", cx);
            assert_eq!(gallery.active_index, Some(0));

            let selected = gallery
                .set_active_story_by_key("crate-ButtonStory/with-icon", cx)
                .expect("substory key should select its parent story");
            assert_eq!(
                selected
                    .story
                    .expect("selected story should be returned")
                    .capture_route_id,
                "crate-ButtonStory/with-icon"
            );
            assert!(matches!(
                gallery.set_active_story_by_key("missing", cx),
                Err(StorybookAutomationError::StoryNotFound { key }) if key == "missing"
            ));

            gallery.docs = true;
            let (response, mut result) = oneshot::channel();
            gallery.handle_automation_command(
                StorybookAutomationCommand::OpenStory {
                    key: "crate-TableStory".to_string(),
                    response,
                    _operation: automation
                        .begin_operation()
                        .expect("open operation should start"),
                },
                window,
                cx,
            );
            assert!(
                !gallery.docs,
                "opening a route should restore the live canvas"
            );
            assert_eq!(
                result
                    .try_recv()
                    .expect("open response should be sent")
                    .expect("table should open")
                    .story
                    .expect("table snapshot should exist")
                    .key,
                "crate-TableStory"
            );

            let (response, mut result) = oneshot::channel();
            gallery.handle_automation_command(
                StorybookAutomationCommand::RunSteps {
                    debug: false,
                    request_id: 8,
                    request: crate::automation::StoryInteractionRequest {
                        story_key: Some("crate-ButtonStory".to_owned()),
                        controls: BTreeMap::new(),
                        width: None,
                        height: None,
                        viewport: None,
                        presentation: None,
                        steps: vec![crate::automation::StoryInteractionStep::DispatchAction {
                            name: "storybook_test::MissingAction".to_owned(),
                            args: None,
                        }],
                        postconditions: Vec::new(),
                        capture: None,
                    },
                    fresh_story: false,
                    response,
                    progress: std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0)),
                    operation: automation
                        .begin_operation()
                        .expect("interaction operation should start"),
                },
                window,
                cx,
            );
            assert!(matches!(
                result.try_recv().expect("interaction error should be sent"),
                Err(StorybookAutomationError::InvalidInteractionStep { step_index: 0, .. })
            ));
            assert_eq!(
                gallery
                    .active_story_snapshot(cx)
                    .expect("invalid batch must not change routes")
                    .key,
                "crate-TableStory"
            );

            let (response, cancelled) = oneshot::channel();
            drop(cancelled);
            gallery.handle_automation_command(
                StorybookAutomationCommand::RunSteps {
                    debug: false,
                    request_id: 9,
                    request: crate::automation::StoryInteractionRequest {
                        story_key: Some("crate-ButtonStory".to_owned()),
                        controls: BTreeMap::new(),
                        width: None,
                        height: None,
                        viewport: None,
                        presentation: None,
                        steps: vec![crate::automation::StoryInteractionStep::FocusNext {}],
                        postconditions: Vec::new(),
                        capture: None,
                    },
                    fresh_story: false,
                    response,
                    progress: std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0)),
                    operation: automation
                        .begin_operation()
                        .expect("cancelled interaction operation should start"),
                },
                window,
                cx,
            );
            assert_eq!(
                gallery
                    .active_story_snapshot(cx)
                    .expect("cancelled batch must not change routes")
                    .key,
                "crate-TableStory"
            );
            assert!(
                automation.begin_operation().is_ok(),
                "cancelled batch should release its guard"
            );

            gallery.stories.clear();
            gallery.active_index = None;
            gallery.workbench_state.update(cx, |state, cx| {
                state.set_active_story(None, cx);
            });
            automation.set_stories(Vec::new());
            let error = gallery
                .prepare_capture_current_story(&StoryScreenshotRequest::default(), window, cx)
                .expect_err("capture requires a selected story");
            assert!(matches!(
                error,
                StorybookAutomationError::CaptureUnavailable { message }
                    if message.contains("no current story")
            ));

            let (response, mut result) = oneshot::channel();
            check_lease_on_reply(&automation, &mut result);
            gallery.handle_automation_command(
                StorybookAutomationCommand::CaptureCurrentStory {
                    request_id: 7,
                    frame: frame_capture::CaptureFrame::new(1),
                    request: StoryScreenshotRequest::default(),
                    response,
                    operation: automation
                        .begin_operation()
                        .expect("capture operation should start"),
                },
                window,
                cx,
            );
            assert!(matches!(
                result.try_recv().expect("capture error should be sent"),
                Err(StorybookAutomationError::CaptureUnavailable { .. })
            ));
        })
        .expect("gallery should update");
}

#[gpui_kit::test]
fn capture_dimensions_override_preview_and_keep_chrome_outside_the_story(app: &mut TestAppContext) {
    let mut gallery = None;
    app.update(gpui_kit::init);
    let window = app.open_window(gpui_kit::size(px(2600.), px(1600.)), |window, cx| {
        let view = cx.new(|cx| {
            let story = StoryContainer::panel::<ControlledStory>(window, cx);
            story.update(cx, |story, _| {
                story.set_registration_metadata(RegisteredStoryMetadata::new(
                    StoryKey::new("crate-ControlledStory"),
                    StoryName::new("ControlledStory"),
                    None,
                    "crate",
                    "/tmp/crate",
                    "src/controlled.rs",
                    1,
                ));
            });
            Gallery::new(vec![story], None, None, window, cx)
        });
        gallery = Some(view.clone());
        crate::story::StoryRoot::new("Storybook", view, StorybookWindowUi::default(), window, cx)
    });
    let gallery = gallery.expect("gallery should be constructed");
    let mut cx = VisualTestContext::from_window(window.into(), app);
    gallery.update(&mut cx, |gallery, cx| {
        gallery.workbench_state.update(cx, |state, cx| {
            state.set_viewport(crate::presentation::StoryViewportPreset::Desktop, cx);
        });
    });

    let draw = |cx: &mut VisualTestContext| {
        cx.run_until_parked();
        cx.update(|window, cx| {
            _ = window.draw(cx);
        });
        cx.run_until_parked();
        cx.update(|window, cx| {
            _ = window.draw(cx);
        });
    };

    for (viewport, dimensions) in [
        (crate::presentation::StoryViewportPreset::Desktop, None),
        (crate::presentation::StoryViewportPreset::Tablet, None),
        (crate::presentation::StoryViewportPreset::Mobile, None),
        (
            crate::presentation::StoryViewportPreset::Mobile,
            Some((801, 601)),
        ),
    ] {
        let (width, height) = dimensions.or_else(|| viewport.dimensions()).unwrap();
        cx.update(|window, cx| {
            gallery.update(cx, |gallery, cx| {
                gallery
                    .prepare_capture_current_story(
                        &StoryScreenshotRequest {
                            viewport: Some(viewport),
                            width: dimensions.map(|size| size.0),
                            height: dimensions.map(|size| size.1),
                            ..Default::default()
                        },
                        window,
                        cx,
                    )
                    .expect("capture request should prepare");
            });
        });
        draw(&mut cx);

        let canvas = cx
            .debug_bounds("story-canvas")
            .expect("canvas should render");
        let region = cx
            .update(|window, cx| {
                crate::capture_region::capture_region_bounds("crate-ControlledStory", window, cx)
            })
            .expect("story should register capture bounds");
        assert_eq!(
            canvas.size,
            cx.update(|window, _| {
                let scale = window.scale_factor();
                gpui_kit::size(px(width as f32 / scale), px(height as f32 / scale))
            })
        );
        assert_eq!(region.bounds, canvas);
        assert_eq!(region.viewport_bounds, canvas);
        let workbench = cx
            .debug_bounds("gallery-bottom-workbench")
            .expect("workbench should remain mounted");
        assert!(canvas.bottom() <= workbench.top());
        assert!(cx.debug_bounds("gallery-left-sidebar").is_some());
        assert_eq!(cx.debug_bounds("story-canvas-resize-corner"), None);
    }

    // A numbered capture keeps its lease through the scroll callback and N
    // ready frames, even when no wall-clock time passes between draws.
    let automation = crate::automation::StorybookAutomation::new();
    let (response, mut result) = oneshot::channel();
    let directory = tempfile::tempdir().unwrap();
    cx.update(|window, cx| {
        let app: &App = cx;
        let story = gallery.read(app).active_story_snapshot(&app).unwrap();
        schedule_story_capture(
            1,
            StoryScreenshotRequest {
                output_path: Some(directory.path().join("third.png")),
                ..Default::default()
            },
            story,
            response,
            automation.begin_operation().unwrap(),
            frame_capture::CaptureFrame::new(3),
            window,
        );
    });
    for _ in 0..3 {
        cx.update(|window, cx| {
            window.render_frame(cx);
            window.simulate_next_frame(cx);
        });
        assert!(matches!(
            result.try_recv(),
            Err(oneshot::error::TryRecvError::Empty)
        ));
        assert!(matches!(
            automation.begin_operation(),
            Err(StorybookAutomationError::AutomationBusy)
        ));
    }
    check_lease_on_reply(&automation, &mut result);
    cx.update(|window, cx| {
        window.render_frame(cx);
        window.simulate_next_frame(cx);
    });
    // A test window without an image backend reports CaptureUnavailable here.
    assert!(result.try_recv().is_ok());
    assert!(automation.begin_operation().is_ok());

    // Workbench edits restore preview dimensions and responsive resize handles.
    for viewport in [
        crate::presentation::StoryViewportPreset::Mobile,
        crate::presentation::StoryViewportPreset::Responsive,
    ] {
        gallery.update(&mut cx, |gallery, cx| {
            gallery.workbench_state.update(cx, |state, cx| {
                state.set_viewport(viewport, cx);
            });
        });
        draw(&mut cx);
        assert_eq!(
            cx.debug_bounds("story-canvas").unwrap().size,
            gpui_kit::size(px(390.), px(844.))
        );
        assert_eq!(
            cx.debug_bounds("story-canvas-resize-corner").is_some(),
            viewport == crate::presentation::StoryViewportPreset::Responsive
        );
    }
    // Release retained text layouts while their cleanup task can still run.
    cx.update(|window, _| window.remove_window());
    drop(gallery);
    cx.run_until_parked();
}

#[test]
fn sidebar_toggles_keep_responsive_canvas_centered_with_its_resize_gutter() {
    let mut app = TestAppContext::single();
    app.update(gpui_kit::init);
    let (_, cx) = app.add_window_view(move |window, cx| {
        let gallery = cx.new(|gallery_cx| {
            let story = story(
                "crate-ButtonStory",
                "ButtonStory",
                "Button",
                window,
                gallery_cx,
            );
            Gallery::new(vec![story], None, None, window, gallery_cx)
        });
        crate::story::StoryRoot::new(
            "Storybook",
            gallery,
            StorybookWindowUi::default(),
            window,
            cx,
        )
    });
    let draw = |cx: &mut VisualTestContext| {
        cx.run_until_parked();
        cx.update(|window, cx| {
            _ = window.draw(cx);
        });
        cx.run_until_parked();
        cx.update(|window, cx| {
            _ = window.draw(cx);
        });
    };
    let assert_canvas_centered_with_resize_gutter = |cx: &mut VisualTestContext| {
        let canvas = cx
            .debug_bounds("story-canvas")
            .expect("story canvas should render");
        let stage = cx
            .debug_bounds("story-canvas-stage")
            .expect("story canvas stage should render");
        let main_content = cx
            .debug_bounds("gallery-main-content")
            .expect("main content pane should render");
        assert_eq!(
            stage.left(),
            main_content.left(),
            "responsive stage {stage:?} must not have a left inset in {main_content:?}"
        );
        assert_eq!(
            stage.right(),
            main_content.right(),
            "responsive stage {stage:?} must not have a right inset in {main_content:?}"
        );
        assert_eq!(
            canvas.left() - stage.left(),
            stage.right() - canvas.right(),
            "responsive canvas {canvas:?} must have a symmetric gutter in {stage:?}"
        );
        assert!(
            canvas.left() > stage.left(),
            "responsive canvas {canvas:?} must keep its resize gutter in {stage:?}"
        );
        assert_eq!(
            canvas.center().x,
            main_content.center().x,
            "responsive canvas {canvas:?} must be centered in {main_content:?}"
        );
        if let Some(left_sidebar) = cx.debug_bounds("gallery-left-sidebar") {
            assert!(
                canvas.left() >= left_sidebar.right(),
                "canvas {canvas:?} must stay to the right of {left_sidebar:?}"
            );
        }
        if let Some(right_sidebar) = cx.debug_bounds("gallery-right-sidebar") {
            assert!(
                canvas.right() <= right_sidebar.left(),
                "canvas {canvas:?} must stay to the left of {right_sidebar:?}"
            );
        }
    };
    let click_toggle = |selector, cx: &mut VisualTestContext| {
        let bounds = cx
            .debug_bounds(selector)
            .expect("sidebar toggle should render");
        cx.simulate_click(bounds.center(), Modifiers::none());
        draw(cx);
    };

    draw(cx);
    assert!(
        cx.debug_bounds("workbench-viewport").is_some(),
        "viewport selector should render in the preview toolbar"
    );
    assert!(cx.debug_bounds("gallery-background").is_some());
    let left_toggle_bounds = cx
        .debug_bounds("gallery-toggle-left-sidebar")
        .expect("left sidebar toggle should render in the title bar");
    let right_toggle_bounds = cx
        .debug_bounds("gallery-toggle-right-sidebar")
        .expect("right sidebar toggle should render in the title bar");
    let settings_bounds = cx
        .debug_bounds("storybook-settings")
        .expect("settings should render in the title bar");
    assert!(left_toggle_bounds.right() <= right_toggle_bounds.left());
    assert!(right_toggle_bounds.right() <= settings_bounds.left());

    let left_width = cx
        .debug_bounds("gallery-left-sidebar")
        .expect("left sidebar should render")
        .size
        .width;
    let bottom = cx
        .debug_bounds("gallery-bottom-workbench")
        .expect("default bottom dock");
    assert!(bottom.top() >= cx.debug_bounds("story-canvas-stage").unwrap().bottom());
    let handle = point(bottom.center().x, bottom.top());
    cx.update(|window, cx| window.drag(handle, handle - point(px(0.), px(30.)), cx));
    draw(cx);
    let resized = cx.debug_bounds("gallery-bottom-workbench").unwrap();
    assert!(resized.size.height > bottom.size.height);
    click_toggle("gallery-docs", cx);
    assert!(cx.debug_bounds("story-canvas").is_none());
    assert!(cx.debug_bounds("gallery-bottom-workbench").is_none());
    click_toggle("gallery-canvas", cx);
    click_toggle("gallery-focus", cx);
    assert!(cx.debug_bounds("gallery-left-sidebar").is_none());
    assert!(cx.debug_bounds("gallery-bottom-workbench").is_none());
    assert_canvas_centered_with_resize_gutter(cx);
    click_toggle("gallery-focus", cx);
    assert_eq!(
        cx.debug_bounds("gallery-bottom-workbench")
            .unwrap()
            .size
            .height,
        resized.size.height
    );
    click_toggle("gallery-dock-workbench", cx);
    assert!(cx.debug_bounds("gallery-bottom-workbench").is_none());
    let right_width = cx
        .debug_bounds("gallery-right-sidebar")
        .expect("right sidebar should render")
        .size
        .width;
    assert_canvas_centered_with_resize_gutter(cx);

    click_toggle("gallery-toggle-left-sidebar", cx);
    assert_eq!(cx.debug_bounds("gallery-left-sidebar"), None);
    assert!(cx.debug_bounds("gallery-right-sidebar").is_some());
    assert_canvas_centered_with_resize_gutter(cx);

    click_toggle("gallery-toggle-right-sidebar", cx);
    assert_eq!(cx.debug_bounds("gallery-left-sidebar"), None);
    assert_eq!(cx.debug_bounds("gallery-right-sidebar"), None);
    assert_canvas_centered_with_resize_gutter(cx);

    click_toggle("gallery-toggle-left-sidebar", cx);
    assert!(cx.debug_bounds("gallery-left-sidebar").is_some());
    assert_eq!(cx.debug_bounds("gallery-right-sidebar"), None);
    assert_canvas_centered_with_resize_gutter(cx);

    click_toggle("gallery-toggle-right-sidebar", cx);
    assert!(cx.debug_bounds("gallery-left-sidebar").is_some());
    assert!(cx.debug_bounds("gallery-right-sidebar").is_some());
    assert_canvas_centered_with_resize_gutter(cx);

    let left_bounds = cx
        .debug_bounds("gallery-left-sidebar")
        .expect("left sidebar should render before resizing");
    let resize_start = point(left_bounds.right(), left_bounds.center().y);
    cx.update(|window, cx| window.drag(resize_start, resize_start + point(px(30.), px(0.)), cx));
    draw(cx);
    let resized_left_width = cx
        .debug_bounds("gallery-left-sidebar")
        .expect("left sidebar should render after resizing")
        .size
        .width;
    assert!(resized_left_width > left_width);
    assert_canvas_centered_with_resize_gutter(cx);

    let right_bounds = cx
        .debug_bounds("gallery-right-sidebar")
        .expect("right sidebar should render before resizing");
    let resize_start = point(right_bounds.left(), right_bounds.center().y);
    cx.update(|window, cx| window.drag(resize_start, resize_start - point(px(30.), px(0.)), cx));
    draw(cx);
    let resized_right_width = cx
        .debug_bounds("gallery-right-sidebar")
        .expect("right sidebar should render after resizing")
        .size
        .width;
    assert!(resized_right_width > right_width);
    assert_canvas_centered_with_resize_gutter(cx);
}

#[gpui_kit::test]
fn remote_navigation_reveals_a_story_after_an_empty_search(app: &mut TestAppContext) {
    app.update(gpui_kit::init);
    let automation = crate::automation::StorybookAutomation::new();
    let (gallery, cx) = app.add_window_view(|window, cx| {
        let item = story("crate-ButtonStory", "ButtonStory", "Button", window, cx);
        Gallery::new(vec![item], None, Some(automation.clone()), window, cx)
    });
    cx.update(|window, cx| {
        let search = gallery.read(cx).search_input.clone();
        search.update(cx, |input, cx| input.replace_all("no match", window, cx));
    });
    cx.run_until_parked();
    assert!(automation.current_story().story.is_none());
    cx.update(|window, cx| {
        gallery.update(cx, |gallery, cx| {
            let (response, mut result) = oneshot::channel();
            gallery.handle_automation_command(
                StorybookAutomationCommand::OpenStory {
                    key: "crate-ButtonStory".into(),
                    response,
                    _operation: automation.begin_operation().unwrap(),
                },
                window,
                cx,
            );
            assert_eq!(
                result.try_recv().unwrap().unwrap().story.unwrap().title,
                "Button"
            );
            assert_eq!(gallery.filtered_indices(cx), vec![0]);
        })
    });
}

#[gpui_kit::test]
fn fixture_guard_is_replaced_before_a_new_setup(app: &mut TestAppContext) {
    use std::{cell::Cell, rc::Rc};
    struct Guard(Rc<Cell<usize>>);
    impl Drop for Guard {
        fn drop(&mut self) {
            self.0.set(self.0.get() - 1);
        }
    }
    let live = Rc::new(Cell::new(0));
    let setups = Rc::new(Cell::new(0));
    app.update(|cx| {
        gpui_kit::init(cx);
        let live = live.clone();
        let setups = setups.clone();
        crate::storybook_window_ui::register_story_fixture(cx, move |_, _, _| {
            assert_eq!(live.replace(1), 0);
            setups.set(setups.get() + 1);
            Guard(live.clone())
        });
    });
    let window = app.add_window(|window, cx| {
        let story = StoryContainer::panel::<ControlledStory>(window, cx);
        Gallery::new(vec![story], None, None, window, cx)
    });
    window
        .update(app, |gallery, window, cx| {
            gallery.stories[0].update(cx, |story, cx| {
                assert!(story.recreate_for_scenario(window, cx))
            });
        })
        .unwrap();
    assert_eq!(setups.get(), 2);
    assert_eq!(live.get(), 1);
}

#[gpui_kit::test]
async fn empty_gallery_has_no_active_story(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let window = cx
        .update(|cx| {
            cx.open_window(Default::default(), |window, cx| {
                Gallery::view(Vec::new(), Some("Missing"), window, cx)
            })
        })
        .await
        .expect("empty gallery window should open");

    window
        .update(cx, |gallery, _, cx| {
            assert_eq!(gallery.active_index, None);
            assert_eq!(gallery.active_story_snapshot(cx), None);
            gallery.sync_automation_stories(cx);
            gallery.confirm_active_story(cx);
        })
        .expect("empty gallery should update");
}

#[gpui_kit::test]
async fn automation_controls_read_set_and_reset_the_live_entity(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let automation = crate::automation::StorybookAutomation::new();
    let automation_for_view = automation.clone();
    let window = cx
        .update(|cx| {
            cx.open_window(Default::default(), move |window, cx| {
                let story = StoryContainer::panel::<ControlledStory>(window, cx);
                story.update(cx, |story, _| {
                    story.set_registration_metadata(RegisteredStoryMetadata::new(
                        StoryKey::new("crate-ControlledStory"),
                        StoryName::new("ControlledStory"),
                        None,
                        "crate",
                        "/tmp/crate",
                        "src/controlled.rs",
                        1,
                    ));
                });
                Gallery::view_with_automation(vec![story], None, automation_for_view, window, cx)
            })
        })
        .await
        .expect("gallery window should open");

    window
        .update(cx, |gallery, window, cx| {
            let (response, mut result) = oneshot::channel();
            gallery.handle_automation_command(
                StorybookAutomationCommand::ReadControls { response },
                window,
                cx,
            );
            let snapshot = result
                .try_recv()
                .expect("read response is sent")
                .expect("controls are available");
            assert_eq!(snapshot.controls[0].value, ControlValue::Boolean(false));

            let (response, mut result) = oneshot::channel();
            check_lease_on_reply(&automation, &mut result);
            gallery.handle_automation_command(
                StorybookAutomationCommand::SetControl {
                    key: "enabled".to_owned(),
                    value: ControlValue::Boolean(true),
                    response,
                    _operation: automation
                        .begin_operation()
                        .expect("control operation should start"),
                },
                window,
                cx,
            );
            let snapshot = result
                .try_recv()
                .expect("set response is sent")
                .expect("control update succeeds");
            assert_eq!(snapshot.controls[0].value, ControlValue::Boolean(true));

            let (response, mut result) = oneshot::channel();
            check_lease_on_reply(&automation, &mut result);
            gallery.handle_automation_command(
                StorybookAutomationCommand::ResetControl {
                    key: None,
                    response,
                    _operation: automation
                        .begin_operation()
                        .expect("reset operation should start"),
                },
                window,
                cx,
            );
            let snapshot = result
                .try_recv()
                .expect("reset response is sent")
                .expect("control reset succeeds");
            assert_eq!(snapshot.controls[0].value, ControlValue::Boolean(false));

            let controls = BTreeMap::from([
                ("enabled".to_owned(), ControlValue::Boolean(true)),
                ("missing".to_owned(), ControlValue::Boolean(true)),
            ]);
            gallery.workbench_state.update(cx, |state, cx| {
                assert!(matches!(
                    state.apply_controls(&controls, cx),
                    Err(StorybookAutomationError::ControlOperationFailed { .. })
                ));
                assert_eq!(
                    state.controls_snapshot(cx).unwrap().controls,
                    snapshot.controls
                );
            });
        })
        .expect("gallery should update");
}

#[gpui_kit::test]
async fn grouped_route_selects_the_exact_workbench_variant(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let automation = crate::automation::StorybookAutomation::new();
    let window = cx
        .update(|cx| {
            cx.open_window(Default::default(), move |window, cx| {
                let primary = story(
                    "crate-PrimaryButtonStory",
                    "PrimaryButtonStory",
                    "Button",
                    window,
                    cx,
                );
                let danger = story(
                    "crate-DangerButtonStory",
                    "DangerButtonStory",
                    "Button",
                    window,
                    cx,
                );
                let grouped =
                    StoryContainer::variant_group("Button", vec![primary, danger], window, cx);
                Gallery::view_with_automation(vec![grouped], None, automation, window, cx)
            })
        })
        .await
        .expect("grouped gallery window should open");

    window
        .update(cx, |gallery, _, cx| {
            gallery
                .set_active_story_by_key("crate-DangerButtonStory", cx)
                .expect("member route should select its group");
            let active = gallery
                .workbench_state
                .read(cx)
                .active_story()
                .expect("active member exists");
            assert_eq!(
                active.read(cx).story_key_label(),
                Some("crate-DangerButtonStory")
            );
        })
        .expect("grouped gallery should update");
}

#[gpui_kit::test]
async fn separate_windows_keep_control_entities_independent(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let open = |cx: &mut App| {
        cx.open_window(Default::default(), |window, cx| {
            let story = StoryContainer::panel::<ControlledStory>(window, cx);
            Gallery::view(vec![story], None, window, cx)
        })
    };
    let first = cx.update(open).await.unwrap();
    let second = cx.update(open).await.unwrap();

    first
        .update(cx, |gallery, _, cx| {
            let story = gallery
                .workbench_state
                .read(cx)
                .active_story()
                .expect("first story is active");
            story
                .read(cx)
                .control_target()
                .expect("first story has controls")
                .set("enabled", ControlValue::Boolean(true), cx)
                .expect("first control update succeeds");
        })
        .expect("first gallery should update");

    second
        .update(cx, |gallery, _, cx| {
            let story = gallery
                .workbench_state
                .read(cx)
                .active_story()
                .expect("second story is active");
            assert_eq!(
                story
                    .read(cx)
                    .control_target()
                    .expect("second story has controls")
                    .value("enabled", cx),
                Ok(ControlValue::Boolean(false))
            );
        })
        .expect("second gallery should update");
}

#[gpui_kit::test]
async fn only_the_window_that_claims_the_default_controller_can_run_scenarios(
    cx: &mut TestAppContext,
) {
    cx.update(gpui_kit::init);
    let automation = crate::automation::StorybookAutomation::new();
    cx.update(|cx| crate::automation::set_default_storybook_automation(cx, automation));
    let open = |cx: &mut App| {
        cx.open_window(Default::default(), |window, cx| {
            Gallery::view(Vec::new(), None, window, cx)
        })
    };
    let first = cx.update(open).await.unwrap();
    let second = cx.update(open).await.unwrap();

    first
        .update(cx, |gallery, _, cx| {
            assert!(gallery.automation.is_some());
            assert!(gallery.workbench_state.read(cx).automation().is_some());
        })
        .expect("first gallery should own the controller host");
    second
        .update(cx, |gallery, _, cx| {
            assert!(gallery.automation.is_none());
            assert!(gallery.workbench_state.read(cx).automation().is_none());
        })
        .expect("second gallery should reject the claimed controller");
}

#[gpui_kit::test]
async fn navigates_and_mutates_the_gallery_owned_story(cx: &mut TestAppContext) {
    use crate::automation::{SharedAutomationBackend, StorybookAutomation};
    let automation = StorybookAutomation::new();
    let automation_for_view = automation.clone();
    let window: gpui_kit::WindowHandle<Gallery> = cx
        .update(|cx| {
            gpui_kit::init(cx);
            cx.open_window(Default::default(), move |window, cx| {
                let story = StoryContainer::panel::<ControlledStory>(window, cx);
                story.update(cx, |story, _| {
                    story.set_registration_metadata(RegisteredStoryMetadata::new(
                        StoryKey::new("crate-ControlledStory"),
                        StoryName::new("ControlledStory"),
                        None,
                        "crate",
                        "/tmp/crate",
                        "src/controlled.rs",
                        1,
                    ))
                });
                Gallery::view_with_automation(vec![story], None, automation_for_view, window, cx)
            })
        })
        .await
        .expect("gallery window should open");
    let backend: SharedAutomationBackend = automation.clone();
    backend.wait_until_ready().await.unwrap();
    assert_eq!(
        backend.stories().await.unwrap()[0].key,
        "crate-ControlledStory"
    );
    let current = backend
        .open_story("crate-ControlledStory".into())
        .await
        .unwrap();
    assert_eq!(current.story.unwrap().key, "crate-ControlledStory");
    // The concrete controller must reject invalid requests before applying
    // controls, just like the trait object used by MCP.
    let invalid = StoryScreenshotRequest {
        width: Some(800),
        controls: BTreeMap::from([("enabled".into(), ControlValue::Boolean(true))]),
        ..Default::default()
    };
    let expected_error = backend
        .capture_current_story(invalid.clone())
        .await
        .unwrap_err();
    #[cfg(feature = "capture")]
    assert!(matches!(
        expected_error,
        StorybookAutomationError::InvalidCaptureRequest { .. }
    ));
    #[cfg(not(feature = "capture"))]
    assert!(matches!(
        expected_error,
        StorybookAutomationError::UnsupportedCapability {
            capability: crate::automation::AutomationCapability::StoryCapture,
        }
    ));
    // Direct gallery preparation bypasses the controller's validation.
    let prepared = window
        .update(cx, |gallery, window, cx| {
            gallery.prepare_capture_current_story(&invalid, window, cx)
        })
        .unwrap();
    assert!(matches!(
        prepared,
        Err(StorybookAutomationError::InvalidCaptureRequest { .. })
    ));
    assert_eq!(
        automation.capture_current_story(invalid).await.unwrap_err(),
        expected_error,
    );
    assert_eq!(
        backend.read_controls().await.unwrap().controls[0].value,
        ControlValue::Boolean(false)
    );
    assert_eq!(
        backend
            .set_control("enabled".into(), ControlValue::Boolean(true))
            .await
            .unwrap()
            .controls[0]
            .value,
        ControlValue::Boolean(true)
    );
    cx.update(|cx| {
        window
            .update(cx, |gallery, _, cx| {
                let state = gallery.workbench_state.read(cx);
                assert_eq!(
                    state.controls_snapshot(cx).unwrap().controls[0].value,
                    ControlValue::Boolean(true)
                );
            })
            .unwrap();
    });
    assert_eq!(
        backend.reset_control(None).await.unwrap().controls[0].value,
        ControlValue::Boolean(false)
    );
    assert!(matches!(
        backend
            .set_control("missing".into(), ControlValue::Boolean(true))
            .await,
        Err(StorybookAutomationError::ControlOperationFailed { .. })
    ));
}

#[gpui_kit::test]
fn sidebar_search_opens_the_matching_variant_and_reveals_explicit_navigation(
    app: &mut TestAppContext,
) {
    app.update(gpui_kit::init);
    let automation = crate::automation::StorybookAutomation::new();
    let (gallery, cx) = app.add_window_view(|window, cx| {
        let primary = story("crate-Primary", "Primary", "Button", window, cx);
        let danger = story("crate-Danger", "Danger", "Button", window, cx);
        danger.update(cx, |item, _| {
            item.description = "Delete permanently".into();
            item.set_tags(["Destructive"]);
        });
        let buttons = StoryContainer::variant_group("Button", vec![primary, danger], window, cx);
        let other = story("crate-List", "List", "List", window, cx);
        Gallery::new(
            vec![buttons, other],
            None,
            Some(automation.clone()),
            window,
            cx,
        )
    });
    let filter = |text: &str, cx: &mut VisualTestContext| {
        cx.update(|window, cx| {
            let input = gallery.read(cx).search_input.clone();
            input.update(cx, |input, cx| {
                input.replace_all(text.to_owned(), window, cx)
            });
        });
        cx.run_until_parked();
        gallery.read_with(cx, |gallery, cx| gallery.filtered_indices(cx))
    };
    let selected = || automation.current_story().story.unwrap().key;
    assert_eq!(selected(), "crate-Primary");
    assert_eq!(filter("#destr", cx), [0]);
    assert_eq!(selected(), "crate-Danger");
    assert_eq!(filter("Button", cx), [0]);
    assert_eq!(selected(), "crate-Danger");
    assert_eq!(filter("crate-PRIMARY", cx), [0]);
    assert_eq!(selected(), "crate-Primary");
    assert_eq!(filter("permanently", cx), [0]);
    assert_eq!(selected(), "crate-Danger");
    assert_eq!(filter("", cx), [0, 1]);
    assert_eq!(selected(), "crate-Danger");

    // Back selects the other member of the *same* row, not another group.
    assert_eq!(filter("#destr", cx), [0]);
    cx.update(|window, cx| {
        gallery.update(cx, |gallery, cx| gallery.command(-1, window, cx));
    });
    cx.run_until_parked();
    assert_eq!(selected(), "crate-Primary");
    gallery.read_with(cx, |gallery, cx| {
        assert!(gallery.search_query(cx).is_empty());
        assert_eq!(gallery.filtered_indices(cx), [0, 1]);
    });
    assert!(filter("not a story", cx).is_empty());
    assert!(automation.current_story().story.is_none());
    assert_eq!(filter("#destr", cx), [0]);
    assert_eq!(selected(), "crate-Danger");
}

#[gpui_kit::test]
fn workspace_restores_the_same_story_when_earlier_entries_disappear(app: &mut TestAppContext) {
    app.update(gpui_kit::init);
    let automation = crate::automation::StorybookAutomation::new();
    let (gallery, cx) = app.add_window_view(|window, cx| {
        let one = story("one", "One", "First", window, cx);
        let two = story("two", "Two", "Second", window, cx);
        Gallery::new(vec![one, two], None, Some(automation.clone()), window, cx)
    });
    cx.run_until_parked();
    gallery.update(cx, |gallery, cx| {
        gallery.workspace.history = ["removed", "one", "gone", "one", "two"]
            .map(String::from)
            .to_vec();
        gallery.workspace.cursor = 3;
        gallery.restore_workspace(cx);
        assert_eq!(gallery.workspace.history, ["one", "two"]);
        assert_eq!(gallery.workspace.cursor, 0);
    });
    cx.run_until_parked();
    assert_eq!(automation.current_story().story.unwrap().key, "one");
    cx.update(|window, cx| gallery.update(cx, |gallery, cx| gallery.command(1, window, cx)));
    assert_eq!(automation.current_story().story.unwrap().key, "two");
}

#[gpui_kit::test]
fn command_palette_handles_no_matches_and_enter_opens_the_stable_key(app: &mut TestAppContext) {
    app.update(gpui_kit::init);
    let automation = crate::automation::StorybookAutomation::new();
    let (gallery, cx) = app.add_window_view(|window, cx| {
        let first = story("crate-Alpha", "Alpha", "Foo", window, cx);
        let second = story("crate-Beta", "Beta", "Bar", window, cx);
        Gallery::new(
            vec![first, second],
            None,
            Some(automation.clone()),
            window,
            cx,
        )
    });
    let query = |text: &str, cx: &mut VisualTestContext| {
        cx.update(|window, cx| {
            let input = gallery.read(cx).palette.input.clone();
            input.update(cx, |input, cx| {
                input.replace_all(text.to_owned(), window, cx)
            });
        });
        cx.run_until_parked();
        cx.update(|window, cx| {
            _ = window.draw(cx);
        });
    };
    cx.update(|window, cx| gallery.update(cx, |gallery, cx| gallery.command(0, window, cx)));
    query("unmatched-query", cx);
    assert!(cx.debug_bounds("command-palette-empty").is_some());
    cx.simulate_keystrokes("enter");
    assert_eq!(automation.current_story().story.unwrap().key, "crate-Alpha");
    query("crate-Beta", cx);
    assert!(cx.debug_bounds("command-palette-item-0").is_some());
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    assert!(!gallery.read_with(cx, |gallery, _| gallery.palette.open));
    assert_eq!(automation.current_story().story.unwrap().key, "crate-Beta");
    let run = |text: &str, cx: &mut VisualTestContext| {
        cx.update(|window, cx| gallery.update(cx, |gallery, cx| gallery.command(0, window, cx)));
        query(text, cx);
        cx.simulate_keystrokes("enter");
        cx.run_until_parked();
    };
    run("open docs", cx);
    assert!(gallery.read_with(cx, |gallery, _| gallery.docs));
    run("open canvas", cx);
    assert!(!gallery.read_with(cx, |gallery, _| gallery.docs));
    run("open inspect", cx);
    gallery.read_with(cx, |gallery, cx| {
        assert_eq!(
            gallery.workbench.read(cx).selected_tab,
            WorkbenchTab::Inspect
        );
        assert_eq!(
            gallery.workspace.layout.as_ref().unwrap().tab,
            r#""inspect""#
        );
    });
    gallery.update(cx, |gallery, cx| {
        let ui = crate::storybook_window_ui::StorybookWindowUi::new()
            .with_panel("Diagnostics", |_, _, _| {
                div().debug_selector(|| "diagnostics-panel".to_owned())
            });
        gallery.install_extensions(&ui, cx);
    });
    run("open diagnostics", cx);
    cx.update(|window, cx| {
        _ = window.draw(cx);
    });
    assert!(cx.debug_bounds("diagnostics-panel").is_some());
}
