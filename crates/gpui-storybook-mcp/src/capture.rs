//! Startup capture sessions and capture launch metadata.

use std::{collections::BTreeMap, time::Duration};

pub use frame_capture::{
    CaptureConfig, CaptureEnv, CaptureFrame, CaptureRouteId, CaptureSession, PixelSize,
};
use frame_capture::{CaptureEnvReader, CaptureLaunchEnvVar};
use gpui_storybook_automation::{
    DEFAULT_STORY_CAPTURE_HEIGHT, DEFAULT_STORY_CAPTURE_WIDTH, SharedAutomationBackend,
    StoryScreenshotRequest, StorySnapshot,
};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::StorybookMcpError;

const CAPTURE_SESSION_TIMEOUT_SECS: u64 = 30;

#[derive(Clone, Debug, Deserialize, Eq, JsonSchema, PartialEq, Serialize)]
#[schemars(deny_unknown_fields)]
pub struct CaptureLaunchEnv {
    /// Environment variables to merge into the launched process.
    pub env: BTreeMap<String, String>,
    /// Cargo arguments appended to the platform launch command.
    pub cargo_args: Vec<String>,
    /// Direct Cargo invocation for an application using `gpui_storybook::run_storybook`.
    pub command: Vec<String>,
}

/// Returns whether frame-capture route or output configuration is present.
pub fn capture_requested() -> bool {
    let env = CaptureEnv::frame_capture();
    std::env::var_os(env.route_var()).is_some() || env.is_capture_requested()
}

fn capture_inputs(env: &CaptureEnv) -> Vec<CaptureLaunchEnvVar> {
    [
        env.route_var(),
        env.path_var(),
        env.width_var(),
        env.height_var(),
        env.frame_var(),
    ]
    .into_iter()
    .filter_map(|name| std::env::var_os(name).map(|value| CaptureLaunchEnvVar::new(name, value)))
    .collect()
}

/// Snapshot startup inputs before waiting for the live host. The returned job
/// runs on the application's existing Tokio runtime.
pub fn capture_job_from_env(
    automation: SharedAutomationBackend,
) -> Option<impl Future<Output = Result<(), StorybookMcpError>> + Send + 'static> {
    if !capture_requested() {
        return None;
    }
    let env = CaptureEnv::frame_capture();
    let vars = capture_inputs(&env);
    Some(async move {
        let session =
            tokio::time::timeout(Duration::from_secs(CAPTURE_SESSION_TIMEOUT_SECS), async {
                automation.wait_until_ready().await?;
                let stories = automation.stories().await?;
                let default = stories
                    .first()
                    .ok_or(StorybookMcpError::NoStoriesRegistered)?;
                read_session(&default.key, env.reader(&vars))
            })
            .await
            .map_err(|_| StorybookMcpError::CaptureSessionTimedOut {
                seconds: CAPTURE_SESSION_TIMEOUT_SECS,
            })??;
        run_capture_session(automation, session, true).await
    })
}

/// Open the route and optionally capture a numbered frame of the same session.
pub async fn run_capture_session(
    automation: SharedAutomationBackend,
    session: CaptureSession<CaptureRouteId>,
    exit_after_capture: bool,
) -> Result<(), StorybookMcpError> {
    tokio::time::timeout(
        Duration::from_secs(CAPTURE_SESSION_TIMEOUT_SECS),
        async move {
            automation
                .open_story(session.route().as_str().to_owned())
                .await?;

            if let Some(capture) = session.into_capture() {
                let frame = capture.frame().into_nonzero();
                let size = capture.size();
                automation
                    .capture_current_story_at_frame(
                        StoryScreenshotRequest {
                            output_path: Some(capture.into_path_buf()),
                            width: Some(size.width()),
                            height: Some(size.height()),
                            quit_after_capture: exit_after_capture,
                            ..Default::default()
                        },
                        frame,
                    )
                    .await?;
            }

            Ok(())
        },
    )
    .await
    .map_err(|_| StorybookMcpError::CaptureSessionTimedOut {
        seconds: CAPTURE_SESSION_TIMEOUT_SECS,
    })?
}

pub fn read_capture_session(
    default_story_key: impl AsRef<str>,
) -> Result<CaptureSession<CaptureRouteId>, StorybookMcpError> {
    let env = CaptureEnv::frame_capture();
    read_session(
        default_story_key.as_ref(),
        env.reader(&capture_inputs(&env)),
    )
}

fn read_session(
    default_story_key: &str,
    reader: CaptureEnvReader<'_>,
) -> Result<CaptureSession<CaptureRouteId>, StorybookMcpError> {
    let default_route = CaptureRouteId::new(default_story_key).map_err(|error| {
        StorybookMcpError::InvalidDefaultStoryKey {
            key: default_story_key.to_string(),
            message: error.to_string(),
        }
    })?;
    let (story_key, _) = reader.read_route_id_or(&default_route)?;
    let capture = reader.read_capture(default_capture_size())?;

    Ok(CaptureSession::new(story_key, capture))
}

pub fn capture_catalog(stories: &[StorySnapshot]) -> Value {
    json!({
        "routes": stories.iter().map(|story| {
            json!({
                "id": story.capture_route_id,
                "title": story.title,
                "default_size": story.default_size,
            })
        }).collect::<Vec<_>>()
    })
}

fn default_capture_size() -> PixelSize {
    PixelSize::new(DEFAULT_STORY_CAPTURE_WIDTH, DEFAULT_STORY_CAPTURE_HEIGHT)
}
