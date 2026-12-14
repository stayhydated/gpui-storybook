//! MCP tools over a host-owned [`AutomationBackend`] on Linux, macOS and Windows.
//!
//! Generated commands launch Cargo directly on all supported platforms.
//!
//! Tools can navigate stable routes, read/set/reset the selected story's typed
//! controls, read or wait for route-local structured application values, apply
//! a serialized control map before capture, and use named or explicit viewport
//! dimensions. Facade-created controllers wait for the standard gallery
//! to publish and attach before handling the first tool call.
//! Shared types and validation come from `gpui-storybook-automation`. Core
//! implements the gallery backend; MCP serving depends on the target-neutral
//! interface. Tool registration intersects negotiated host capabilities with
//! the explicit interaction opt-in. Unsupported operations fail before dispatch.
//! Generic actions, focused semantic target clicks, keyboard, pointer, frame
//! waits, and atomic post-interaction capture are registered only when
//! interaction automation is explicitly enabled with
//! [`StorybookMcpServerOptions`] or [`ALLOW_INTERACTION_ENV_VAR`]. The
//! environment value must equal `1`.
//! Interaction is destructive, non-idempotent, and open-world: the capability
//! authorizes event dispatch but does not constrain downstream story behavior.
//!
//! The facade recognizes the same frame-capture route/path variables emitted by
//! this crate. Capture launches use disabled storage plus deterministic light,
//! `Default Light`, and fallback-language overrides. Stdio-only launches use
//! the same presentation with temporary storage, preventing automation from
//! overwriting persistent interactive choices. The facade's `run_storybook`
//! uses an offscreen gallery for Linux stdio and startup PNG jobs.
//! MCP servers retain the shared automation backend for the complete live-host
//! lifetime; completing an automation call never requests application
//! shutdown.

#[cfg(not(any(target_os = "linux", target_os = "macos", windows)))]
compile_error!("gpui-storybook-mcp supports Linux, macOS and Windows");

pub use gpui_storybook_automation as automation;
pub use gpui_storybook_automation::*;

mod error;
mod server;
mod tools;

pub mod capture;

pub use capture::{
    CaptureLaunchEnv, CaptureRouteId, CaptureSession, StorybookCaptureConfig,
    StorybookCaptureSession, capture_catalog, capture_job_from_env, capture_requested,
    read_capture_session, read_frame_capture_session, run_capture_session, start_capture_session,
    start_capture_session_from_env, startup_png_requested,
};
pub use error::StorybookMcpError;
pub use server::{
    StorybookMcpServerOptions, StorybookStdioCompletion, server, server_with_options, start_stdio,
    stdio_requested,
};
pub use tools::{
    TOOL_AFFECTED, TOOL_CAPTURE_CURRENT_STORY, TOOL_CAPTURE_LAUNCH_ENV, TOOL_CLICK_TARGET,
    TOOL_COMPARE, TOOL_CURRENT_STORY, TOOL_GET_STORY, TOOL_INSPECT_STORY, TOOL_LIST_ACTIONS,
    TOOL_LIST_INTERACTION_TARGETS, TOOL_LIST_SCENARIOS, TOOL_LIST_STORIES, TOOL_OPEN_STORY,
    TOOL_READ_CONTROLS, TOOL_READ_DOCS, TOOL_READ_SEMANTIC_VALUES, TOOL_READ_VALUE,
    TOOL_RECORD_SCENARIO, TOOL_RESET_CONTROL, TOOL_RUN_SCENARIO, TOOL_RUN_STEPS, TOOL_RUN_SUITE,
    TOOL_SET_CONTROL, TOOL_WAIT_FOR_VALUE, TOOL_WATCH, TOOL_WORKSHOP, register_tools,
    register_tools_with_options, tool_registry, tool_registry_with_options,
};

pub const STDIO_ENV_VAR: &str = "GPUI_STORYBOOK_MCP_STDIO";
pub const ALLOW_INTERACTION_ENV_VAR: &str = "GPUI_STORYBOOK_MCP_ALLOW_INTERACTION";

pub mod prelude {
    pub use super::{
        ALLOW_INTERACTION_ENV_VAR, AutomationBackend, AutomationCapabilities, AutomationCapability,
        CaptureLaunchEnv, CaptureRouteId, CaptureSession, DEFAULT_INTERACTION_POSTCONDITION_FRAMES,
        MAX_INTERACTION_POSTCONDITIONS, MAX_INTERACTION_STEPS, MAX_INTERACTION_TEXT_BYTES,
        MAX_INTERACTION_WAITED_FRAMES, SharedAutomationBackend, StoryActionSnapshot,
        StoryCaptureSnapshot, StoryCurrentSnapshot, StoryDefaultSize,
        StoryInteractionCaptureRequest, StoryInteractionDispatch, StoryInteractionObservation,
        StoryInteractionPostcondition, StoryInteractionPostconditionSnapshot,
        StoryInteractionRequest, StoryInteractionSnapshot, StoryInteractionStep,
        StoryInteractionTargetBounds, StoryInteractionTargetSnapshot,
        StoryInteractionTargetsSnapshot, StoryModifier, StoryModifiers, StoryMouseButton,
        StoryPoint, StoryPointSpace, StoryScenario, StoryScenarioRunSnapshot,
        StoryScenarioSnapshot, StoryScenarioStep, StoryScenariosSnapshot, StoryScreenshotRequest,
        StorySemanticValueSnapshot, StorySemanticValuesSnapshot, StorySnapshot,
        StorybookAutomationError, StorybookCaptureConfig, StorybookCaptureSession,
        StorybookMcpServerOptions, StorybookStdioCompletion, capture_catalog, capture_job_from_env,
        read_capture_session, read_frame_capture_session, run_capture_session, server,
        server_with_options, start_capture_session, start_capture_session_from_env, start_stdio,
        stdio_requested,
    };
}

#[cfg(test)]
mod tests;
