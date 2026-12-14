//! Gallery discovery, inspection and test reports shared with remote clients.
use crate::{ControlSpec, StorySnapshot};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// Documentation for one enabled concrete registration, independent of selection.
#[derive(Clone, Debug, Deserialize, JsonSchema, Serialize)]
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
#[derive(Clone, Debug, Deserialize, JsonSchema, Serialize)]
pub struct ScenarioResult {
    pub duration_ms: u64,
    pub story_key: String,
    pub scenario_key: String,
    pub steps_dispatched: usize,
    pub error: Option<String>,
}

/// Ordered results; a successful transport response can contain failed tests.
#[derive(Clone, Debug, Default, Deserialize, JsonSchema, Serialize)]
pub struct StorySuiteReport {
    pub results: Vec<ScenarioResult>,
    pub passed: usize,
    pub failed: usize,
}

/// A review finding on a visible Kit widget, not a full accessibility audit.
#[derive(Clone, Debug, Deserialize, JsonSchema, Serialize)]
pub struct StoryFinding {
    pub element: String,
    pub role: String,
    pub rule: String,
}

/// One completed canvas frame. Unobserved widgets are not counted.
#[derive(Clone, Debug, Default, Deserialize, JsonSchema, Serialize)]
pub struct StoryInspection {
    pub keyboard_checked: bool,
    pub focus_order: Vec<String>,
    pub keyboard_focus: Option<String>,
    pub contrast_ratios: std::collections::BTreeMap<String, f32>,
    pub story_key: String,
    pub sections: Vec<String>,
    pub observation_enabled: bool,
    pub observed_elements: usize,
    pub findings: Vec<StoryFinding>,
    pub events: Vec<StoryEvent>,
}

/// Interactive workshop operations, available only to clients with input enabled.
#[derive(Clone, Debug, Deserialize, JsonSchema, Serialize)]
#[serde(tag = "action", rename_all = "snake_case", deny_unknown_fields)]
pub enum WorkshopRequest {
    CheckKeyboard,
    StartRecording { name: String },
    StopRecording,
    ReadRecording,
    ReplayRecording,
    Debug { scenario_key: String },
    Step,
    Resume,
    Stop,
    Status,
}

#[derive(Clone, Debug, Deserialize, JsonSchema, Serialize)]
pub struct WorkshopSnapshot {
    pub story_key: String,
    pub status: String,
    /// Zero-based index of the next paused step.
    pub paused_at: Option<usize>,
    pub recording: Option<crate::StoryScenario>,
    pub rust: Option<String>,
    pub error: Option<String>,
}

/// Monotonic cursor for bounded, cancellation-safe long polling.
#[derive(Clone, Debug, Deserialize, JsonSchema, Serialize)]
pub struct WorkshopEvent {
    pub sequence: u64,
    pub kind: String,
    pub story_key: Option<String>,
    pub detail: String,
}

#[derive(Clone, Debug, Deserialize, JsonSchema, Serialize)]
pub struct WorkshopUpdates {
    pub cursor: u64,
    pub missed: bool,
    pub events: Vec<WorkshopEvent>,
}

/// A pixel changes when any RGBA channel exceeds the tolerance.
#[derive(Clone, Debug, Deserialize, JsonSchema, Serialize)]
pub struct PixelReport {
    pub expected_size: [u32; 2],
    pub actual_size: [u32; 2],
    pub different_pixels: u64,
    pub max_channel_delta: u8,
    pub passed: bool,
}

/// Return metrics and a highlighted difference map. Unequal dimensions
/// always fail and produce no map.
pub fn compare_pixels(
    expected: (&[u8], [u32; 2]),
    actual: (&[u8], [u32; 2]),
    tolerance: u8,
    allowed: u64,
) -> Option<(PixelReport, Vec<u8>)> {
    for (data, [w, h]) in [expected, actual] {
        if u64::from(w).checked_mul(u64::from(h))?.checked_mul(4)? != data.len() as u64 {
            return None;
        }
    }
    let mut report = PixelReport {
        expected_size: expected.1,
        actual_size: actual.1,
        different_pixels: 0,
        max_channel_delta: 0,
        passed: false,
    };
    if expected.1 != actual.1 {
        report.different_pixels = (expected.0.len().max(actual.0.len()) / 4) as u64;
        return Some((report, Vec::new()));
    }
    let mut diff = Vec::with_capacity(actual.0.len());
    for (a, b) in expected
        .0
        .as_chunks::<4>()
        .0
        .iter()
        .zip(actual.0.as_chunks::<4>().0)
    {
        let delta = a
            .iter()
            .zip(b)
            .map(|(a, b)| a.abs_diff(*b))
            .max()
            .unwrap_or_default();
        report.max_channel_delta = report.max_channel_delta.max(delta);
        if delta > tolerance {
            report.different_pixels += 1;
            diff.extend([255, 48, 120, 255]);
        } else {
            diff.extend([96, 110, 130, 40]);
        }
    }
    report.passed = report.different_pixels <= allowed;
    Some((report, diff))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pixel_budget_counts_per_pixel_and_never_accepts_reshaping() {
        let a = ([0u8; 8], [2, 1]);
        let b = [1, 2, 3, 4, 1, 2, 3, 5];
        let (report, diff) = compare_pixels((&a.0, a.1), (&b, a.1), 4, 1).unwrap();
        assert_eq!(report.max_channel_delta, 5);
        assert_eq!(report.different_pixels, 1);
        assert!(report.passed);
        assert_ne!(diff[..4], diff[4..]);
        assert!(
            !compare_pixels((&a.0, a.1), (&b, [1, 2]), 255, u64::MAX)
                .unwrap()
                .0
                .passed
        );
        assert!(compare_pixels((&a.0, a.1), (&b, [u32::MAX, u32::MAX]), 0, 0).is_none());
    }
}

/// Story-local callback history, oldest first. Payloads are supplied by the story.
#[derive(Clone, Debug, Deserialize, JsonSchema, Serialize)]
pub struct StoryEvent {
    pub sequence: u64,
    pub name: String,
    pub arguments: serde_json::Value,
}
