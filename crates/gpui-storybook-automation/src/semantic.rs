use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// Logical bounds of a semantic interaction target relative to its story route.
#[derive(Clone, Copy, Debug, Deserialize, JsonSchema, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct StoryInteractionTargetBounds {
    /// Horizontal offset from the route origin in logical pixels.
    pub x: f32,
    /// Vertical offset from the route origin in logical pixels.
    pub y: f32,
    /// Target width in logical pixels.
    pub width: f32,
    /// Target height in logical pixels.
    pub height: f32,
}

/// One stable semantic interaction target rendered by a story route.
#[derive(Clone, Debug, Deserialize, JsonSchema, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct StoryInteractionTargetSnapshot {
    /// Stable target key supplied by the story author.
    pub key: String,
    /// Human-readable target label supplied by the story author.
    pub label: String,
    /// Target bounds in logical pixels relative to the active route.
    pub bounds: StoryInteractionTargetBounds,
    /// Kit metadata when a single observed control matches the target's ID and bounds.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub observed: Option<StoryTargetObservation>,
}

/// Non-text control state from the driver's current rendered frame. Unknown
/// properties remain absent rather than being interpreted as false.
#[derive(Clone, Debug, Deserialize, Eq, JsonSchema, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct StoryTargetObservation {
    pub role: Option<String>,
    pub label: Option<String>,
    pub visible: bool,
    pub disabled: Option<bool>,
    pub focused: Option<bool>,
    pub checked: Option<bool>,
    pub selected: Option<bool>,
    pub expanded: Option<bool>,
}

/// One stable machine-readable value rendered by a story route.
#[derive(Clone, Debug, Deserialize, Eq, JsonSchema, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct StorySemanticValueSnapshot {
    /// Stable value key supplied by the story author.
    pub key: String,
    /// Human-readable value label supplied by the story author.
    pub label: String,
    /// Current JSON value captured from application state during rendering.
    pub value: Value,
}
