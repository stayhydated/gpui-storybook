//! Story-owned, repeatable interaction scenarios.
//!
//! A scenario is a named [`StoryInteractionRequest`](crate::StoryInteractionRequest)
//! template. Story authors keep the initial control values, presentation, ordered
//! named steps, semantic postconditions, and optional final capture together so
//! the same workflow can be listed by the Storybook UI, driven by MCP, or used
//! by another automation host.

use crate::*;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// One named operation in a story-owned scenario.
///
/// Names are intended for UI rows and diagnostics; the contained interaction
/// is executed by the same [`StoryInteractionRequest`] executor used by MCP.
#[derive(Clone, Debug, Deserialize, JsonSchema, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct StoryScenarioStep {
    /// Stable, human-readable step name.
    pub name: String,
    /// Interaction operation dispatched for this step.
    pub step: StoryInteractionStep,
}

impl StoryScenarioStep {
    /// Creates one named scenario step.
    pub fn new(name: impl Into<String>, step: StoryInteractionStep) -> Self {
        Self {
            name: name.into(),
            step,
        }
    }
}

impl From<(String, StoryInteractionStep)> for StoryScenarioStep {
    fn from((name, step): (String, StoryInteractionStep)) -> Self {
        Self::new(name, step)
    }
}

/// A reusable story-owned interaction workflow.
///
/// Scenario keys are stable within a story and are used by automation clients;
/// titles and descriptions are presentation text. Controls and presentation
/// are applied before the first interaction step. Postconditions compare the
/// selected route's semantic values using exact JSON equality after the steps
/// complete. Hosts recreate the fixture when running a scenario. Constructing
/// a request template leaves fixture ownership with the host. Callers must not
/// resume or retry a partially
/// dispatched destructive batch.
#[derive(Clone, Debug, Default, Deserialize, JsonSchema, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct StoryScenario {
    /// Stable key used to select this scenario.
    pub key: String,
    /// Human-readable scenario title.
    pub title: String,
    /// Optional human-readable scenario description.
    #[serde(default)]
    pub description: String,
    /// Control values applied before interaction begins.
    #[serde(default)]
    pub controls: BTreeMap<String, ControlValue>,
    /// Presentation applied before interaction begins.
    #[serde(default)]
    pub presentation: StoryPresentation,
    /// Ordered, named interaction steps.
    #[serde(default)]
    pub steps: Vec<StoryScenarioStep>,
    /// Exact semantic-value checks evaluated after all steps complete.
    #[serde(default)]
    pub postconditions: Vec<StoryInteractionPostcondition>,
    /// Optional PNG capture after successful postconditions.
    #[serde(default)]
    pub capture: Option<StoryInteractionCaptureRequest>,
}

/// A portable scenario definition returned by a Storybook snapshot.
pub type StoryScenarioSnapshot = StoryScenario;

impl StoryScenario {
    /// Load the typed, data-only descriptor emitted by the input recorder.
    pub fn from_json(json: &str) -> Result<Self, serde_json::Error> {
        serde_json::from_str(json)
    }

    /// A pasteable Rust expression, with user strings escaped as Rust literals.
    pub fn rust_expression(&self) -> Result<String, serde_json::Error> {
        if let Some(expression) = self.builder_expression() {
            return Ok(expression);
        }
        // Preserve arbitrary JSON-valued application data and captures exactly.
        let json = serde_json::to_string_pretty(self)?;
        let mut hashes = String::from("#");
        while json.contains(&format!("\"{hashes}")) {
            hashes.push('#');
        }
        let literal = if hashes.len() < 256 {
            format!("r{hashes}\"{json}\"{hashes}")
        } else {
            format!("{json:?}")
        };
        Ok(format!(
            "gpui_storybook::StoryScenario::from_json({literal}).expect(\"recorded scenario\")"
        ))
    }

    fn builder_expression(&self) -> Option<String> {
        if self.capture.is_some() || !self.postconditions.is_empty() {
            return None;
        }
        let mut code = format!(
            "gpui_storybook::StoryScenario::new({:?}, {:?})",
            self.key, self.title
        );
        if !self.description.is_empty() {
            code += &format!("\n    .description({:?})", self.description);
        }
        code += &format!(
            "\n    .presentation(gpui_storybook::StoryPresentation {{ viewport: gpui_storybook::StoryViewportPreset::{:?}, background: gpui_storybook::StoryCanvasBackground::{:?} }})",
            self.presentation.viewport, self.presentation.background
        );
        for (key, value) in &self.controls {
            let expr = match value {
                ControlValue::Boolean(b) => format!("Boolean({b})"),
                ControlValue::Integer(i) => format!("Integer({i})"),
                ControlValue::Float(f) if f.is_finite() => format!("Float({f:?})"),
                ControlValue::Text(text) => format!("Text({text:?}.into())"),
                ControlValue::Choice(text) => format!("Choice({text:?}.into())"),
                ControlValue::Color(c) => format!(
                    "Color(gpui_storybook::ControlColor {{ h: {:?}, s: {:?}, l: {:?}, a: {:?} }})",
                    c.h, c.s, c.l, c.a
                ),
                _ => return None,
            };
            code += &format!("\n    .control({key:?}, gpui_storybook::ControlValue::{expr})");
        }
        let point = |p: &StoryPoint| {
            format!(
                "gpui_storybook::StoryPoint {{ space: gpui_storybook::StoryPointSpace::{:?}, x: {:?}, y: {:?} }}",
                p.space, p.x, p.y
            )
        };
        let click = |button: &StoryMouseButton, count: u8, modifiers: &StoryModifiers| {
            let keys = modifiers
                .0
                .iter()
                .map(|key| format!("gpui_storybook::StoryModifier::{key:?}"))
                .collect::<Vec<_>>()
                .join(", ");
            format!(
                "button: gpui_storybook::StoryMouseButton::{button:?}, click_count: {count}, modifiers: gpui_storybook::StoryModifiers(vec![{keys}])"
            )
        };
        for step in &self.steps {
            use StoryInteractionStep as S;
            let expr = match &step.step {
                S::ClickTarget {
                    target_key,
                    button,
                    click_count,
                    modifiers,
                } => format!(
                    "ClickTarget {{ target_key: {target_key:?}.into(), {} }}",
                    click(button, *click_count, modifiers)
                ),
                S::PointerClick {
                    point: p,
                    button,
                    click_count,
                    modifiers,
                } => format!(
                    "PointerClick {{ point: {}, {} }}",
                    point(p),
                    click(button, *click_count, modifiers)
                ),
                S::PointerDrag { from, to } => {
                    format!("PointerDrag {{ from: {}, to: {} }}", point(from), point(to))
                },
                S::PointerMove { point: p } => format!("PointerMove {{ point: {} }}", point(p)),
                S::Scroll {
                    point: p,
                    delta_x,
                    delta_y,
                } => format!(
                    "Scroll {{ point: {}, delta_x: {delta_x:?}, delta_y: {delta_y:?} }}",
                    point(p)
                ),
                S::Text { value } => format!("Text {{ value: {value:?}.into() }}"),
                S::Keystrokes { keys } => format!(
                    "Keystrokes {{ keys: vec![{}] }}",
                    keys.iter()
                        .map(|key| format!("{key:?}.into()"))
                        .collect::<Vec<_>>()
                        .join(", ")
                ),
                S::WaitFrames { count } => format!("WaitFrames {{ count: {count} }}"),
                _ => return None,
            };
            code += &format!(
                "\n    .step(gpui_storybook::StoryScenarioStep::new({:?}, gpui_storybook::StoryInteractionStep::{expr}))",
                step.name
            );
        }
        Some(code)
    }

    /// Creates an empty scenario. Add steps with [`Self::step`] or construct
    /// the public fields directly.
    pub fn new(key: impl Into<String>, title: impl Into<String>) -> Self {
        Self {
            key: key.into(),
            title: title.into(),
            ..Self::default()
        }
    }

    /// Sets the scenario description.
    pub fn description(mut self, description: impl Into<String>) -> Self {
        self.description = description.into();
        self
    }

    /// Replaces the initial controls.
    pub fn controls(mut self, controls: impl IntoIterator<Item = (String, ControlValue)>) -> Self {
        self.controls = controls.into_iter().collect();
        self
    }

    /// Sets one initial control value.
    pub fn control(mut self, key: impl Into<String>, value: ControlValue) -> Self {
        self.controls.insert(key.into(), value);
        self
    }

    /// Sets the initial presentation.
    pub fn presentation(mut self, presentation: StoryPresentation) -> Self {
        self.presentation = presentation;
        self
    }

    /// Sets the initial viewport while retaining the configured background.
    pub fn viewport(mut self, viewport: StoryViewportPreset) -> Self {
        self.presentation.viewport = viewport;
        self
    }

    /// Appends one named interaction step.
    pub fn step(mut self, step: impl Into<StoryScenarioStep>) -> Self {
        self.steps.push(step.into());
        self
    }

    /// Replaces the ordered interaction steps.
    pub fn steps(mut self, steps: impl IntoIterator<Item = StoryScenarioStep>) -> Self {
        self.steps = steps.into_iter().collect();
        self
    }

    /// Appends one exact semantic-value postcondition.
    pub fn postcondition(mut self, postcondition: StoryInteractionPostcondition) -> Self {
        self.postconditions.push(postcondition);
        self
    }

    /// Replaces the semantic-value postconditions.
    pub fn postconditions(
        mut self,
        postconditions: impl IntoIterator<Item = StoryInteractionPostcondition>,
    ) -> Self {
        self.postconditions = postconditions.into_iter().collect();
        self
    }

    /// Sets an optional final capture request.
    pub fn capture(mut self, capture: Option<StoryInteractionCaptureRequest>) -> Self {
        self.capture = capture;
        self
    }

    /// Converts this scenario into the shared interaction request contract.
    ///
    /// A fixed scenario viewport is copied into the request's viewport field so
    /// the existing capture-size and frame preparation logic applies it. A
    /// responsive viewport remains a `None` target size while still carrying
    /// the full presentation for the host to apply.
    pub fn interaction_request(&self, story_key: impl Into<String>) -> StoryInteractionRequest {
        let viewport = self.presentation.viewport;
        StoryInteractionRequest {
            story_key: Some(story_key.into()),
            controls: self.controls.clone(),
            width: None,
            height: None,
            viewport: Some(viewport),
            presentation: Some(self.presentation),
            steps: self.steps.iter().map(|step| step.step.clone()).collect(),
            postconditions: self.postconditions.clone(),
            capture: self.capture.clone(),
        }
    }
}

/// Resolves a unique named scenario from a registered story.
pub fn find_scenario(
    story: &StorySnapshot,
    scenario_key: &str,
) -> Result<StoryScenario, StorybookAutomationError> {
    find_declared_scenario(&story.key, &story.scenarios, scenario_key)
}

/// Resolve a scenario before a window or live story snapshot exists.
pub fn find_declared_scenario(
    story_key: &str,
    scenarios: &[StoryScenario],
    scenario_key: &str,
) -> Result<StoryScenario, StorybookAutomationError> {
    let mut matches = scenarios
        .iter()
        .filter(|scenario| scenario.key == scenario_key);
    let Some(scenario) = matches.next() else {
        return Err(StorybookAutomationError::ScenarioNotFound {
            story_key: story_key.to_owned(),
            scenario_key: scenario_key.to_owned(),
        });
    };
    if matches.next().is_some() {
        return Err(StorybookAutomationError::DuplicateScenarioKey {
            story_key: story_key.to_owned(),
            scenario_key: scenario_key.to_owned(),
        });
    }
    Ok(scenario.clone())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{StoryInteractionPostcondition, StoryMouseButton};
    use serde_json::json;

    #[test]
    fn scenario_builder_preserves_named_ordered_steps_and_initial_state() {
        let scenario = StoryScenario::new("submit", "Submit form")
            .description("Enter a valid value and submit it.")
            .control("enabled", ControlValue::Boolean(true))
            .viewport(StoryViewportPreset::Mobile)
            .step(StoryScenarioStep::new(
                "focus submit",
                StoryInteractionStep::FocusNext {},
            ))
            .step((
                "click submit".to_string(),
                StoryInteractionStep::ClickTarget {
                    target_key: "submit".to_string(),
                    button: StoryMouseButton::Left,
                    click_count: 1,
                    modifiers: Default::default(),
                },
            ))
            .postcondition(StoryInteractionPostcondition::new(
                "status",
                json!({ "state": "submitted" }),
            ));

        assert_eq!(scenario.key, "submit");
        assert_eq!(scenario.title, "Submit form");
        assert_eq!(scenario.description, "Enter a valid value and submit it.");
        assert_eq!(scenario.controls["enabled"], ControlValue::Boolean(true));
        assert_eq!(scenario.presentation.viewport, StoryViewportPreset::Mobile);
        assert_eq!(
            scenario
                .steps
                .iter()
                .map(|step| step.name.as_str())
                .collect::<Vec<_>>(),
            ["focus submit", "click submit"]
        );

        let request = scenario.interaction_request("crate-FormStory");
        assert_eq!(request.story_key.as_deref(), Some("crate-FormStory"));
        assert_eq!(request.controls, scenario.controls);
        assert_eq!(request.viewport, Some(StoryViewportPreset::Mobile));
        assert_eq!(request.presentation, Some(scenario.presentation));
        assert_eq!(request.steps.len(), 2);
        assert_eq!(request.postconditions, scenario.postconditions);
    }
}
