//! Gallery backend preserves the live controller's owner-thread execution.

use super::*;

impl AutomationBackend for StorybookAutomation {
    fn capabilities(&self) -> AutomationCapabilities {
        use AutomationCapability::*;
        let mut capabilities = vec![
            Navigation,
            Controls,
            ControlMutation,
            SemanticValues,
            Focus,
            Keystrokes,
            TextInsertion,
            Actions,
            Pointer,
            Scroll,
            FrameWaits,
            SemanticTargets,
            FreshScenarios,
            StorySizing,
            Presentation,
            DesktopLaunch,
            Documentation,
            AutomationCapability::StoryInspection,
            ScenarioSuite,
            Workshop,
        ];
        if self.recorder.is_some() {
            capabilities.push(ScenarioRecording);
        }
        if cfg!(feature = "driver") {
            capabilities.push(PointerDrag);
        }
        if cfg!(feature = "capture") {
            capabilities.push(StoryCapture);
            capabilities.push(CaptureControls);
            capabilities.push(InteractionCapture);
        }
        AutomationCapabilities::new(capabilities)
    }
    fn updates(&self, after: u64, timeout_ms: u32) -> BackendFuture<'_, WorkshopUpdates> {
        Box::pin(async move { Ok(self.changes(after, timeout_ms).await) })
    }
    fn workshop(&self, request: WorkshopRequest) -> BackendFuture<'_, WorkshopSnapshot> {
        Box::pin(async move {
            let (response, receiver) = self.live_command_channel()?;
            self.command_tx
                .send(StorybookAutomationCommand::Workshop { request, response })
                .map_err(|_| StorybookAutomationError::NoLiveHost)?;
            receive_host_response(receiver).await
        })
    }
    fn documentation(&self) -> BackendFuture<'_, Vec<StoryDocumentation>> {
        Box::pin(async move {
            let (response, receiver) = self.live_command_channel()?;
            self.command_tx
                .send(StorybookAutomationCommand::Documentation { response })
                .map_err(|_| StorybookAutomationError::NoLiveHost)?;
            receive_host_response(receiver).await
        })
    }
    fn inspect_story(&self) -> BackendFuture<'_, StoryInspection> {
        Box::pin(async move {
            let (response, receiver) = self.live_command_channel()?;
            self.command_tx
                .send(StorybookAutomationCommand::Inspect { response })
                .map_err(|_| StorybookAutomationError::NoLiveHost)?;
            receive_host_response(receiver).await
        })
    }
    fn run_suite(&self, keys: Option<Vec<String>>) -> BackendFuture<'_, StorySuiteReport> {
        Box::pin(StorybookAutomation::run_suite(self, keys))
    }
    fn wait_until_ready(&self) -> BackendFuture<'_, ()> {
        Box::pin(async move {
            StorybookAutomation::wait_until_ready(self).await;
            Ok(())
        })
    }
    fn stories(&self) -> BackendFuture<'_, Vec<StorySnapshot>> {
        Box::pin(async move { Ok(StorybookAutomation::stories(self)) })
    }
    fn get_story(&self, key: String) -> BackendFuture<'_, StorySnapshot> {
        Box::pin(async move { StorybookAutomation::get_story(self, &key) })
    }
    fn current_story(&self) -> BackendFuture<'_, StoryCurrentSnapshot> {
        Box::pin(async move { Ok(StorybookAutomation::current_story(self)) })
    }
    fn list_scenarios(
        &self,
        story_key: Option<String>,
    ) -> BackendFuture<'_, StoryScenariosSnapshot> {
        Box::pin(async move {
            match story_key {
                Some(key) => StorybookAutomation::list_scenarios_for(self, &key),
                None => StorybookAutomation::list_scenarios(self),
            }
        })
    }
    fn open_story(&self, key: String) -> BackendFuture<'_, StoryCurrentSnapshot> {
        Box::pin(async move { StorybookAutomation::open_story(self, key).await })
    }
    fn read_controls(&self) -> BackendFuture<'_, StoryControlsSnapshot> {
        Box::pin(async move { StorybookAutomation::read_controls(self).await })
    }
    fn set_control(
        &self,
        key: String,
        value: ControlValue,
    ) -> BackendFuture<'_, StoryControlsSnapshot> {
        Box::pin(async move { StorybookAutomation::set_control(self, key, value).await })
    }
    fn reset_control(&self, key: Option<String>) -> BackendFuture<'_, StoryControlsSnapshot> {
        Box::pin(async move { StorybookAutomation::reset_control(self, key).await })
    }
    fn list_actions(&self) -> BackendFuture<'_, Vec<StoryActionSnapshot>> {
        Box::pin(async move { StorybookAutomation::list_actions(self).await })
    }
    fn list_interaction_targets(&self) -> BackendFuture<'_, StoryInteractionTargetsSnapshot> {
        Box::pin(async move { StorybookAutomation::list_interaction_targets(self).await })
    }
    fn read_semantic_values(&self) -> BackendFuture<'_, StorySemanticValuesSnapshot> {
        Box::pin(async move { StorybookAutomation::read_semantic_values(self).await })
    }
    fn run_steps(
        &self,
        request: StoryInteractionRequest,
    ) -> BackendFuture<'_, StoryInteractionSnapshot> {
        Box::pin(async move {
            self.capabilities().validate_interaction(&request)?;
            StorybookAutomation::run_steps(self, request).await
        })
    }
    fn run_scenario(
        &self,
        story_key: Option<String>,
        scenario_key: String,
    ) -> BackendFuture<'_, StoryScenarioRunSnapshot> {
        Box::pin(async move {
            self.capabilities()
                .require(AutomationCapability::FreshScenarios)?;
            let story = match story_key.as_deref() {
                Some(key) => StorybookAutomation::get_story(self, key)?,
                None => StorybookAutomation::current_story(self)
                    .story
                    .ok_or(StorybookAutomationError::NoActiveStory)?,
            };
            let scenario = find_scenario(&story, &scenario_key)?;
            self.capabilities()
                .validate_interaction(&scenario.interaction_request(story.capture_route_id))?;
            StorybookAutomation::run_scenario(self, story_key, scenario_key).await
        })
    }
    fn record_scenario(
        &self,
        request: StoryRecordingRequest,
    ) -> BackendFuture<'_, StoryRecordingSnapshot> {
        Box::pin(async move {
            let recorder =
                self.recorder
                    .ok_or(StorybookAutomationError::UnsupportedCapability {
                        capability: AutomationCapability::ScenarioRecording,
                    })?;
            request.validate()?;
            let operation = self.begin_operation()?;
            let story = StorybookAutomation::get_story(self, &request.story_key)?;
            let scenario = find_scenario(&story, &request.scenario_key)?;
            self.capabilities()
                .validate_interaction(&scenario.interaction_request(story.key))?;
            let (tx, rx) = oneshot::channel();
            std::thread::Builder::new()
                .name("storybook-record".into())
                .spawn(move || {
                    // Keep the lease even if the client disconnects while ffmpeg is running.
                    let result = recorder(request);
                    drop(operation);
                    let _ = tx.send(result);
                })
                .map_err(|error| StorybookAutomationError::CaptureUnavailable {
                    message: error.to_string(),
                })?;
            receive_host_response(rx).await
        })
    }
    fn capture_current_story(
        &self,
        request: StoryScreenshotRequest,
    ) -> BackendFuture<'_, StoryCaptureSnapshot> {
        self.capture_current_story_at_frame(request, std::num::NonZeroU32::MIN)
    }
    fn capture_current_story_at_frame(
        &self,
        request: StoryScreenshotRequest,
        frame: std::num::NonZeroU32,
    ) -> BackendFuture<'_, StoryCaptureSnapshot> {
        Box::pin(async move {
            self.capabilities().validate_capture(&request)?;
            self.capture_at_frame(request, frame.into()).await
        })
    }
}
