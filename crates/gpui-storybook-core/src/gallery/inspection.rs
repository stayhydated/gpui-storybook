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
                    example_code: item.source_preview().map(|code| code.to_string()),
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
        keyboard_checked: story.focus_trace.is_some(),
        focus_order: story.focus_trace.clone().unwrap_or_default(),
        story_key: key.into(),
        sections: crate::capture_region::rendered_sections(key, window, cx),
        events: story.events.iter().cloned().collect(),
        observation_enabled: cfg!(feature = "driver"),
        ..Default::default()
    };
    collect_findings(&mut report, window);
    for (label, fg, bg) in [
        ("Body", cx.theme().foreground, cx.theme().background),
        ("Muted", cx.theme().muted_foreground, cx.theme().muted),
        ("Primary", cx.theme().primary_foreground, cx.theme().primary),
        ("Sidebar", cx.theme().sidebar_foreground, cx.theme().sidebar),
    ] {
        let ratio = contrast(bg.blend(fg), bg);
        report.contrast_ratios.insert(label.into(), ratio);
        if ratio < 4.5 {
            report.findings.push(crate::automation::StoryFinding {
                element: label.into(),
                role: "Theme".into(),
                rule: format!("Normal text contrast {ratio:.2}:1 below 4.5:1"),
            });
        }
    }
    if report.keyboard_checked && report.focus_order.is_empty() {
        report.findings.push(crate::automation::StoryFinding {
            element: key.into(),
            role: "Keyboard".into(),
            rule: "No observed tab stops in the preview".into(),
        });
    }
    report
}

fn contrast(a: Hsla, b: Hsla) -> f32 {
    fn channel(x: f32) -> f32 {
        if x <= 0.04045 {
            x / 12.92
        } else {
            ((x + 0.055) / 1.055).powf(2.4)
        }
    }
    let luminance = |color: Hsla| {
        let c = color.to_rgb();
        0.2126 * channel(c.r) + 0.7152 * channel(c.g) + 0.0722 * channel(c.b)
    };
    let (a, b) = (luminance(a), luminance(b));
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}

#[cfg(not(feature = "driver"))]
fn collect_findings(_: &mut StoryInspection, _: &Window) {}

#[cfg(feature = "driver")]
pub(crate) fn check_keyboard(
    entity: Entity<StoryContainer>,
    window: &mut Window,
    cx: &mut App,
) -> Result<(), StorybookAutomationError> {
    struct Probe {
        story: Entity<StoryContainer>,
        previous: Option<gpui_kit::FocusHandle>,
        seen: Vec<gpui_kit::FocusHandle>,
        names: Vec<String>,
        generation: u64,
        _lease: Option<crate::automation::AutomationOperationGuard>,
    }
    impl Probe {
        fn advance(mut self, window: &mut Window, cx: &mut App) {
            if self.story.read(cx).recreation_generation() != self.generation {
                return;
            }
            let focus = window.focused(cx);
            if self.seen.len() >= 128
                || focus.as_ref().is_none_or(|focus| self.seen.contains(focus))
            {
                if let Some(handle) = self.previous {
                    window.focus(&handle, cx);
                } else {
                    window.blur(cx);
                }
                self.story.update(cx, |s, cx| {
                    s.focus_trace = Some(self.names);
                    cx.notify();
                });
                window.refresh();
                return;
            }
            self.seen.push(focus.unwrap());
            let report = inspect(self.story.read(cx), window, cx);
            if let Some(name) = report.keyboard_focus {
                self.names.push(name);
            }
            self.next(window, cx);
        }
        fn next(self, window: &mut Window, cx: &mut App) {
            window.focus_next(cx);
            window.refresh();
            window.on_next_frame(move |window, _| {
                window.refresh();
                window.on_next_frame(move |window, cx| self.advance(window, cx));
            });
        }
    }
    let host = crate::automation::default_storybook_automation(cx);
    let lease = host
        .as_ref()
        .map(|host| host.begin_operation())
        .transpose()?;
    entity.update(cx, |story, _| story.focus_trace = None);
    let probe = Probe {
        generation: entity.read(cx).recreation_generation(),
        story: entity,
        previous: window.focused(cx),
        seen: Vec::new(),
        names: Vec::new(),
        _lease: lease,
    };
    window.blur(cx);
    probe.next(window, cx);
    Ok(())
}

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
        if item.try_focused().ok().flatten() == Some(true) {
            report.keyboard_focus = Some(item.label().map(str::to_owned).unwrap_or_else(|| {
                item.path()
                    .last()
                    .map(ToString::to_string)
                    .unwrap_or_default()
            }));
        }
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
        if item.disabled() != Some(true) && item.try_focused().is_err() {
            finding("Keyboard focus is not observable");
        }
        let bounds = item.bounds();
        if bounds.size.width < px(24.) || bounds.size.height < px(24.) {
            finding("Review target smaller than 24 px");
        }
    }
}
