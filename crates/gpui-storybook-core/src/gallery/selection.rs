use super::*;
use std::borrow::Borrow;

impl Gallery {
    /// Validate the destination's controls before changing selection or running
    /// activation hooks. The root may be a grouped concrete variant.
    pub(super) fn preflight(
        &self,
        request: &crate::automation::StoryInteractionRequest,
        cx: &App,
    ) -> Result<(), StorybookAutomationError> {
        let destination = match request.story_key.as_deref() {
            Some(route) => {
                let key = capture_route_story_key(route);
                self.stories
                    .iter()
                    .flat_map(|s| std::iter::once(s).chain(s.read(cx).variants.iter()))
                    .find(|item| item.read(cx).story_key_label() == Some(key))
                    .cloned()
                    .ok_or_else(|| StorybookAutomationError::StoryNotFound { key: route.into() })?
            },
            None => self
                .workbench_state
                .read(cx)
                .active_story()
                .ok_or(StorybookAutomationError::NoActiveStory)?,
        };
        if !request.controls.is_empty() {
            let story = destination.read(cx);
            let target = story.control_target().ok_or_else(|| {
                StorybookAutomationError::ControlsUnavailable {
                    key: story.story_key_label().unwrap_or_default().into(),
                }
            })?;
            crate::controls::validate_control_values(target.specs(), &request.controls).map_err(
                |e| StorybookAutomationError::ControlOperationFailed {
                    message: e.to_string(),
                },
            )?;
        }
        Ok(())
    }

    pub(super) fn sync_story_activation(&mut self, window: &mut Window, cx: &mut App) {
        use gpui_kit::component::dock::BasePanel as _;

        let selected = self.workbench_state.read(cx).active_story();
        if self.activated_story == selected {
            return;
        }
        if let Some(previous) = self.activated_story.take() {
            previous.update(cx, |story, cx| story.set_active(false, window, cx));
        }
        if let Some(selected) = selected {
            selected.update(cx, |story, cx| story.set_active(true, window, cx));
            self.activated_story = Some(selected);
        }
        super::inspection::bind_events(window, self.activated_story.as_ref(), cx);
    }

    pub(super) fn set_active_story(&mut self, name: &str, app_cx: &mut App) {
        let lowercase_name = name.to_lowercase().replace("story", "");
        let story_index = self.stories.iter().position(|story_entity| {
            let story_data = story_entity.read(app_cx);
            let title = story_data.display_title(app_cx);
            title.to_lowercase().replace("story", "") == lowercase_name
        });

        if let Some(index) = story_index {
            self.active_index = Some(index);
            self.sync_workbench_active(app_cx);
        }
    }

    pub(super) fn sync_workbench_active(&self, cx: &mut App) {
        let story = self
            .active_index
            .and_then(|index| self.matching_story(index, &self.search_query(cx), cx))
            .cloned();
        self.workbench_state.update(cx, |state, cx| {
            state.set_active_story(story, cx);
        });
    }

    pub(crate) fn active_story_snapshot(&self, cx: &impl Borrow<App>) -> Option<StorySnapshot> {
        let story = self.workbench_state.read(cx.borrow()).active_story()?;
        crate::automation::story_snapshot_from_container(story.read(cx.borrow()), cx)
    }

    pub(super) fn sync_automation_stories(&self, cx: &impl Borrow<App>) {
        if let Some(automation) = &self.automation {
            automation.set_stories(story_snapshots_from_containers(&self.stories, cx));
        }
    }

    pub(super) fn confirm_active_story(&self, cx: &impl Borrow<App>) {
        let Some(automation) = &self.automation else {
            return;
        };
        let Some(snapshot) = self.active_story_snapshot(cx) else {
            automation.clear_selection();
            return;
        };

        let _ = automation.confirm_current_story(&snapshot.key);
    }

    pub(super) fn reveal_selection(&self, window: &mut Window, cx: &mut App) {
        if self.active_index.is_some()
            && !self.search_input.read(cx).value().is_empty()
            && !self.selection_matches_filter(cx)
        {
            self.search_input
                .update(cx, |input, cx| input.set_value("", window, cx));
        }
    }

    fn story_contains_key(
        story: &Entity<StoryContainer>,
        key: &str,
        cx: &impl Borrow<App>,
    ) -> bool {
        let (matches, members) = {
            let story = story.read(cx.borrow());
            (
                story
                    .story_key_label()
                    .is_some_and(|story_key| story_key == key),
                story.variants.clone(),
            )
        };

        matches
            || members
                .iter()
                .any(|member| Self::story_contains_key(member, key, cx))
    }

    pub(crate) fn set_active_story_by_key(
        &mut self,
        key: &str,
        cx: &mut App,
    ) -> Result<StoryCurrentSnapshot, StorybookAutomationError> {
        let story_key = capture_route_story_key(key);
        let Some(index) = self
            .stories
            .iter()
            .position(|story| Self::story_contains_key(story, story_key, cx))
        else {
            return Err(StorybookAutomationError::StoryNotFound {
                key: key.to_string(),
            });
        };

        self.active_index = Some(index);
        let group = self.stories[index].clone();
        self.workbench_state.update(cx, |state, cx| {
            state.set_active_story_by_key(group, story_key, cx);
        });
        self.automation
            .as_ref()
            .expect("automation command requires automation")
            .confirm_current_story(key)
    }
}
