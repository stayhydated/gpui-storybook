//! Gallery discovery, inspection and test reports shared with remote clients.
use crate::{ControlSpec, StorySnapshot};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// Documentation for one enabled concrete registration, independent of selection.
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema)]
pub struct StoryDocumentation {
    pub story: StorySnapshot,
    pub rustdoc: String,
    pub example_code: Option<String>,
    pub controls: Vec<ControlSpec>,
    pub tags: Vec<String>,
    /// Additional source paths explicitly associated with this story by its host.
    pub dependencies: Vec<String>,
}

/// Result of a fresh scenario, including failures after partial dispatch.
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema)]
pub struct ScenarioResult {
    pub story_key: String,
    pub scenario_key: String,
    pub steps_dispatched: usize,
    pub error: Option<String>,
}

/// Ordered results; a successful transport response can contain failed tests.
#[derive(Clone, Debug, Default, Serialize, Deserialize, JsonSchema)]
pub struct StorySuiteReport {
    pub results: Vec<ScenarioResult>,
    pub passed: usize,
    pub failed: usize,
}

/// A review finding on a visible Kit widget, not a full accessibility audit.
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema)]
pub struct StoryFinding {
    pub element: String,
    pub role: String,
    pub rule: String,
}

/// One completed canvas frame. Unobserved widgets are not counted.
#[derive(Clone, Debug, Default, Serialize, Deserialize, JsonSchema)]
pub struct StoryInspection {
    pub story_key: String,
    pub sections: Vec<String>,
    pub observation_enabled: bool,
    pub observed_elements: usize,
    pub findings: Vec<StoryFinding>,
    pub events: Vec<StoryEvent>,
}

/// Story-local callback history, oldest first. Payloads are supplied by the story.
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema)]
pub struct StoryEvent {
    pub sequence: u64,
    pub name: String,
    pub arguments: serde_json::Value,
}
