//! Startup capture sessions and capture launch metadata.

use std::{collections::BTreeMap, path::PathBuf, thread, time::Duration};

pub use frame_capture::{
    CaptureConfig, CaptureEnv, CaptureFrame, CaptureRouteId, CaptureSession, PixelSize,
};
use frame_capture::{CaptureEnvReader, CaptureLaunchEnvVar};
use gpui_storybook_automation::{
    DEFAULT_STORY_CAPTURE_HEIGHT, DEFAULT_STORY_CAPTURE_WIDTH, SharedAutomationBackend,
    StoryDefaultSize, StoryScreenshotRequest, StorySnapshot,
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

/// Returns whether startup capture was configured, including route-only requests.
///
/// Standard `FRAME_CAPTURE_*` variables win over the legacy `WGPU_CAPTURE_*`
/// group when both configure a route or output. The groups never mix.
pub fn capture_requested() -> bool {
    startup_capture_env().is_some()
}

/// Returns whether the selected startup configuration writes a PNG.
pub fn startup_png_requested() -> bool {
    startup_capture_env().is_some_and(|env| env.is_capture_requested())
}

fn startup_capture_env() -> Option<CaptureEnv> {
    [CaptureEnv::frame_capture(), CaptureEnv::with_prefix("WGPU")]
        .into_iter()
        .find(|env| std::env::var_os(env.route_var()).is_some() || env.is_capture_requested())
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
    let env = startup_capture_env()?;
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

/// Read startup parameters as validated Frame Capture types.
pub fn read_frame_capture_session(
    default_story_key: impl AsRef<str>,
) -> Result<CaptureSession<CaptureRouteId>, StorybookMcpError> {
    let env = startup_capture_env().unwrap_or_else(CaptureEnv::frame_capture);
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

/// Startup PNG parameters for callers using the Storybook capture API.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct StorybookCaptureConfig {
    pub path: PathBuf,
    pub frame: u32,
    pub size: StoryDefaultSize,
}

/// A route selection with an optional startup PNG.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct StorybookCaptureSession {
    pub story_key: String,
    pub capture: Option<StorybookCaptureConfig>,
}

/// Read startup parameters using Storybook's capture session type.
pub fn read_capture_session(
    default_story_key: impl AsRef<str>,
) -> Result<StorybookCaptureSession, StorybookMcpError> {
    let session = read_frame_capture_session(default_story_key)?;
    Ok(StorybookCaptureSession {
        story_key: session.route().as_str().to_owned(),
        capture: session.into_capture().map(StorybookCaptureConfig::from),
    })
}

impl From<CaptureConfig> for StorybookCaptureConfig {
    fn from(config: CaptureConfig) -> Self {
        let size = config.size();
        Self {
            frame: config.frame().get(),
            size: StoryDefaultSize {
                width: size.width(),
                height: size.height(),
            },
            path: config.into_path_buf(),
        }
    }
}

/// Start a capture on a dedicated thread. Applications with their own Tokio
/// runtime can instead await [`run_capture_session`].
pub fn start_capture_session(
    automation: SharedAutomationBackend,
    session: StorybookCaptureSession,
    exit_after_capture: bool,
) -> Result<thread::JoinHandle<Result<(), StorybookMcpError>>, StorybookMcpError> {
    let route = CaptureRouteId::new(&session.story_key).map_err(|error| {
        StorybookMcpError::InvalidDefaultStoryKey {
            key: session.story_key,
            message: error.to_string(),
        }
    })?;
    let capture = session
        .capture
        .map(|config| {
            let size =
                PixelSize::try_new(config.size.width, config.size.height).ok_or_else(|| {
                    frame_capture::CaptureEnvError::ZeroDimension {
                        var: if config.size.width == 0 {
                            "capture width"
                        } else {
                            "capture height"
                        }
                        .into(),
                    }
                })?;
            CaptureConfig::try_new(config.path, CaptureFrame::new(config.frame.max(1)), size)
                .map_err(|source| frame_capture::CaptureEnvError::InvalidOutputPath {
                    var: "capture path".into(),
                    source,
                })
        })
        .transpose()?;
    start_capture_thread(run_capture_session(
        automation,
        CaptureSession::new(route, capture),
        exit_after_capture,
    ))
}

/// Start the configured startup capture on a dedicated thread, if requested.
pub fn start_capture_session_from_env(
    automation: SharedAutomationBackend,
) -> Result<Option<thread::JoinHandle<Result<(), StorybookMcpError>>>, StorybookMcpError> {
    capture_job_from_env(automation)
        .map(start_capture_thread)
        .transpose()
}

fn start_capture_thread(
    job: impl Future<Output = Result<(), StorybookMcpError>> + Send + 'static,
) -> Result<thread::JoinHandle<Result<(), StorybookMcpError>>, StorybookMcpError> {
    thread::Builder::new()
        .name("gpui-storybook-capture-session".into())
        .spawn(move || {
            tokio::runtime::Builder::new_multi_thread()
                .enable_all()
                .build()?
                .block_on(job)
        })
        .map_err(StorybookMcpError::Io)
}
