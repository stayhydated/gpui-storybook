//! Fixed-rate replay through the same frame-aware executor as the gallery.
use super::*;
use frame_capture_video::{Mp4Encoder, PixelSize};
use gpui_kit::test::TestWindowExt as _;
use gpui_storybook_core::automation::{
    find_declared_scenario, schedule_portable_replay, validate_interaction_request,
};
use std::{num::NonZeroU32, time::Duration};
use tokio::sync::oneshot;

/// An MP4 export plan. Defaults to 120 frames at 30 fps.
#[must_use = "call run to record the scenario"]
pub struct Recording<'a> {
    runner: &'a HeadlessStoryRunner,
    request: StoryRecordingRequest,
}

impl Recording<'_> {
    pub fn scenario(mut self, key: impl Into<String>) -> Self {
        self.request.scenario_key = key.into();
        self
    }

    pub fn output(mut self, path: impl Into<PathBuf>) -> Self {
        self.request.output_path = path.into();
        self
    }

    pub fn frames(mut self, frames: u32) -> Self {
        self.request.frames = frames;
        self
    }

    pub fn fps(mut self, fps: u32) -> Self {
        self.request.fps = fps;
        self
    }

    pub fn run(self) -> Result<StoryRecordingSnapshot, StorybookTestError> {
        self.runner.record_scenario(self.request)
    }
}

fn recording_error(error: impl fmt::Display) -> StorybookTestError {
    StorybookTestError::Recording {
        message: error.to_string(),
    }
}

impl HeadlessStoryRunner {
    /// Select a registered root story. Set `scenario` and `output` before `run`.
    pub fn record(&self, story_key: impl Into<String>) -> Recording<'_> {
        Recording {
            runner: self,
            request: StoryRecordingRequest {
                story_key: story_key.into(),
                scenario_key: String::new(),
                output_path: PathBuf::new(),
                frames: 120,
                fps: 30,
            },
        }
    }

    /// Render at fixed simulated-clock intervals and stream the story crop to
    /// ffmpeg. The movie replaces the scenario's optional PNG. A short frame
    /// budget or failed assertion discards the staged export.
    /// The declared controls and viewport apply before activation in one
    /// fresh context, even when the scenario selects a fixed viewport.
    pub fn record_scenario(
        &self,
        request: StoryRecordingRequest,
    ) -> Result<StoryRecordingSnapshot, StorybookTestError> {
        request.validate().map_err(recording_error)?;
        let plan = self.plan_story(&request.story_key)?;
        let scenario = find_declared_scenario(
            &request.story_key,
            plan.prepared.scenarios(),
            &request.scenario_key,
        )
        .map_err(recording_error)?;
        validate_interaction_request(&scenario.interaction_request(&request.story_key))
            .map_err(recording_error)?;
        let mut capture = CaptureRequest::new(&request.story_key);
        capture.viewport = match scenario.presentation.viewport {
            StoryViewportPreset::Responsive => ViewportCase::responsive(),
            StoryViewportPreset::Desktop => ViewportCase::desktop(),
            StoryViewportPreset::Tablet => ViewportCase::tablet(),
            StoryViewportPreset::Mobile => ViewportCase::mobile(),
        };
        let background = scenario.presentation.background;
        capture.presentation = PresentationCase::new(background.label().to_lowercase(), background);
        capture.controls.clone_from(&scenario.controls);
        let mut story = self.open_planned(self.request_case(capture)?, plan)?;
        let snapshot = story.story_snapshot()?;
        let handle = story.window.into();
        let mut result = story
            .context
            .update_window(handle, |_, window, cx| {
                let result =
                    schedule_portable_replay(&story.story, snapshot, scenario, window, cx)?;
                window.render_frame(cx);
                Ok::<_, gpui_storybook_core::automation::StorybookAutomationError>(result)
            })
            .map_err(headless_error)?
            .map_err(recording_error)?;

        let first = story.capture_image()?;
        let (pixel_width, pixel_height) = first.dimensions();
        let fps = NonZeroU32::new(request.fps).expect("validated fps");
        let mut encoder = Mp4Encoder::new(
            &request.output_path,
            PixelSize::new(pixel_width, pixel_height),
            fps,
        )
        .map_err(recording_error)?;
        encoder
            .write_rgba(first.as_raw())
            .map_err(recording_error)?;
        let mut completed = false;
        let mut elapsed = Duration::ZERO;
        for index in 1..request.frames {
            let time = Duration::from_secs_f64(f64::from(index) / f64::from(request.fps));
            story.advance_clock(time - elapsed);
            elapsed = time;
            story
                .context
                .update_window(handle, |_, window, cx| {
                    window.simulate_next_frame(cx);
                    window.render_frame(cx);
                })
                .map_err(headless_error)?;
            story.run_until_parked();
            if !completed {
                match result.try_recv() {
                    Ok(outcome) => {
                        outcome.map_err(recording_error)?;
                        completed = true;
                    },
                    Err(oneshot::error::TryRecvError::Empty) => {},
                    Err(error) => return Err(recording_error(error)),
                }
            }
            let frame = story.capture_image()?;
            if frame.dimensions() != first.dimensions() {
                return Err(recording_error("the story crop changed dimensions"));
            }
            encoder
                .write_rgba(frame.as_raw())
                .map_err(recording_error)?;
        }
        if !completed {
            return Err(recording_error(
                "scenario exceeded the recording frame budget",
            ));
        }
        encoder.finish().map_err(recording_error)?;
        Ok(StoryRecordingSnapshot {
            request,
            pixel_width,
            pixel_height,
        })
    }
}
