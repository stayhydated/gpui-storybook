//! Gallery policy over the reusable owning-thread executor.
use gpui_kit::App;
pub use gpui_storybook_automation::*;
pub use gpui_storybook_automation_gpui::interaction::{
    PreparedInteractionStep, PreparedStoryInteraction, interaction_target_size,
    schedule_interaction_target_listing, schedule_story_interaction,
};

pub(crate) fn list_registered_actions(cx: &App) -> Vec<StoryActionSnapshot> {
    gpui_storybook_automation_gpui::interaction::list_registered_actions(cx)
        .into_iter()
        .filter(|action| !action.name.starts_with("storybook_workbench::"))
        .collect()
}

pub(crate) fn prepare_interaction_steps(
    steps: &[StoryInteractionStep],
    cx: &App,
) -> Result<Vec<PreparedInteractionStep>, StorybookAutomationError> {
    let action_scope = list_registered_actions(cx)
        .into_iter()
        .map(|action| action.name)
        .collect();
    gpui_storybook_automation_gpui::interaction::prepare_interaction_steps(steps, &action_scope, cx)
}

/// Completion of a frame-driven portable scenario replay.
#[cfg(feature = "capture")]
pub type ReplayResult =
    tokio::sync::oneshot::Receiver<Result<StoryInteractionSnapshot, StorybookAutomationError>>;

/// Schedule input and assertions for an isolated story with its controls applied.
/// The caller owns the window, advances its frame clock and captures frames
/// instead of a final PNG. Use the same action scope as the live gallery.
#[cfg(feature = "capture")]
pub fn schedule_portable_replay(
    entity: &gpui_kit::Entity<crate::story::StoryContainer>,
    story: StorySnapshot,
    scenario: StoryScenario,
    window: &mut gpui_kit::Window,
    cx: &mut App,
) -> Result<ReplayResult, StorybookAutomationError> {
    use gpui_kit::Focusable as _;
    use gpui_storybook_automation_gpui::interaction::NoCaptureProvider;
    let request = scenario.interaction_request(&story.key);
    validate_interaction_request(&request)?;
    let steps = prepare_interaction_steps(&request.steps, cx)?;
    entity.update(cx, |container, cx| {
        container.set_presentation(scenario.presentation);
        container.set_automation_size(Some(window.viewport_size()));
        cx.notify();
    });
    entity.focus_handle(cx).focus(window, cx);
    let (response, result) = tokio::sync::oneshot::channel();
    schedule_story_interaction(
        PreparedStoryInteraction::builder()
            .story(story)
            .request_id(1)
            .provider(std::rc::Rc::new(NoCaptureProvider))
            .steps(steps)
            .postconditions(scenario.postconditions)
            .response(response)
            .progress(Default::default())
            .operation(())
            .build(),
        window,
    );
    Ok(result)
}
