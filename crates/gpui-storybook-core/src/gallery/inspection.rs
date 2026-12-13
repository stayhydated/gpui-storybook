use super::*;
use crate::automation::{StoryDocumentation, StoryEvent, StoryInspection};
use gpui_kit::{Global, WeakEntity, WindowId};
use std::collections::HashMap;

#[derive(Default)]
struct EventOwners(HashMap<WindowId, WeakEntity<StoryContainer>>);
impl Global for EventOwners {}

pub(super) fn bind_events(window: &Window, story: Option<&Entity<StoryContainer>>, cx: &mut App) {
    let owners = &mut cx.default_global::<EventOwners>().0;
    owners.retain(|_, story| story.upgrade().is_some());
    let id = window.window_handle().window_id();
    owners.remove(&id);
    if let Some(story) = story {
        owners.insert(id, story.downgrade());
    }
}

/// Record an explicit callback in the active window's Actions history. Only
/// the last 100 entries of the current fixture are retained. Use from event
/// handlers, not during rendering. Outside a gallery this is a no-op.
pub fn record_story_event(
    name: impl Into<String>,
    arguments: serde_json::Value,
    window: &mut Window,
    cx: &mut App,
) {
    let Some(owner) = cx
        .try_global::<EventOwners>()
        .and_then(|owners| owners.0.get(&window.window_handle().window_id()))
        .and_then(WeakEntity::upgrade)
    else {
        return;
    };
    owner.update(cx, |story, cx| {
        let sequence = story
            .events
            .back()
            .map_or(1, |event| event.sequence.saturating_add(1));
        if story.events.len() >= 100 {
            story.events.pop_front();
        }
        story.events.push_back(StoryEvent {
            sequence,
            name: name.into(),
            arguments,
        });
        cx.notify();
    });
    window.refresh();
}

impl Gallery {
    pub(super) fn documentation(&self, cx: &App) -> Vec<StoryDocumentation> {
        fn visit(entity: &Entity<StoryContainer>, cx: &App, out: &mut Vec<StoryDocumentation>) {
            let item = entity.read(cx);
            if let Some(story) = crate::automation::story_snapshot_from_container(item, &cx) {
                out.push(StoryDocumentation {
                    story,
                    rustdoc: item.rustdoc().into(),
                    example_code: item.example_code.as_ref().map(ToString::to_string),
                    controls: item
                        .control_target()
                        .map(|t| t.specs().to_vec())
                        .unwrap_or_default(),
                    tags: item.gallery_tags(),
                    dependencies: item.dependencies.clone(),
                });
            }
            for member in &item.variants {
                visit(member, cx, out);
            }
        }
        let mut out = Vec::new();
        for item in &self.stories {
            visit(item, cx, &mut out);
        }
        out
    }
}

pub(crate) fn inspect(story: &StoryContainer, window: &Window, cx: &App) -> StoryInspection {
    let key = story.story_key_label().unwrap_or_default();
    let mut report = StoryInspection {
        story_key: key.into(),
        sections: crate::capture_region::rendered_sections(key, window, cx),
        events: story.events.iter().cloned().collect(),
        observation_enabled: cfg!(feature = "driver"),
        ..Default::default()
    };
    collect_findings(&mut report, window);
    report
}

#[cfg(not(feature = "driver"))]
fn collect_findings(_: &mut StoryInspection, _: &Window) {}

#[cfg(feature = "driver")]
fn collect_findings(report: &mut StoryInspection, window: &Window) {
    use crate::automation::StoryFinding;
    for item in gpui_kit::base::test_support::snapshots(window) {
        if !item.visible()
            || !item
                .path()
                .iter()
                .any(|id| id.to_string() == "story-content-scroll-region")
        {
            continue;
        }
        report.observed_elements += 1;
        let Some(role) = item.role() else {
            continue;
        };
        let role = format!("{role:?}");
        if !matches!(
            role.as_str(),
            "Button"
                | "CheckBox"
                | "RadioButton"
                | "Switch"
                | "Slider"
                | "TextInput"
                | "ComboBox"
                | "Link"
                | "Tab"
        ) {
            continue;
        }
        let mut finding = |rule: &str| {
            report.findings.push(StoryFinding {
                element: item
                    .path()
                    .last()
                    .map(ToString::to_string)
                    .unwrap_or_default(),
                role: role.clone(),
                rule: rule.to_owned(),
            })
        };
        if item.label().is_none_or(|label| label.trim().is_empty()) {
            finding("Missing accessible name");
        }
        let bounds = item.bounds();
        if bounds.size.width < px(24.) || bounds.size.height < px(24.) {
            finding("Review target smaller than 24 px");
        }
    }
}
