//! Registration and handlers for the Storybook MCP tool catalog.

use super::*;

/// Build the Storybook MCP tool registry.
pub fn tool_registry(automation: SharedAutomationBackend) -> Result<McpToolRegistry, McpToolError> {
    tool_registry_with_options(automation, StorybookMcpServerOptions::from_env())
}

/// Build the Storybook tool registry with explicit runtime capabilities.
pub fn tool_registry_with_options(
    automation: SharedAutomationBackend,
    options: StorybookMcpServerOptions,
) -> Result<McpToolRegistry, McpToolError> {
    let mut tools = McpToolRegistry::new();
    register_tools_with_options(&mut tools, automation, options)?;
    Ok(tools)
}

pub fn register_tools(
    tools: &mut McpToolRegistry,
    automation: SharedAutomationBackend,
) -> Result<(), McpToolError> {
    register_tools_with_options(tools, automation, StorybookMcpServerOptions::from_env())
}

/// Register Storybook tools with explicit runtime capabilities.
pub fn register_tools_with_options(
    tools: &mut McpToolRegistry,
    automation: SharedAutomationBackend,
    options: StorybookMcpServerOptions,
) -> Result<(), McpToolError> {
    let capabilities = automation.capabilities();
    if capabilities.contains(AutomationCapability::Documentation) {
        let host = automation.clone();
        let docs = tool::<DocsInput>(
            TOOL_READ_DOCS,
            "Read Story Docs",
            "Find enabled stories, Rustdocs, examples, typed controls and tags without navigation. File matching uses registration paths and explicitly declared dependencies.",
            serialize_schema::<DocsOutput>(),
            ToolHints::read_only(),
        )?;
        tools.add_typed_tool_async(docs, move |input| {
            let host = host.clone();
            async move {
                if let Err(error) = await_automation_startup(host.as_ref()).await {
                    return automation_tool_error(error);
                }
                match host.documentation().await {
                    Ok(stories) => tool_structured_result(json!(input.filter(stories))),
                    Err(error) => automation_tool_error(error),
                }
            }
        })?;
    }
    tools.add_typed_tool_async(
        tool::<EmptyInput>(
            TOOL_LIST_STORIES,
            "List Stories",
            "List the registered stories and their stable capture route metadata.",
            list_stories_output_schema(),
            ToolHints::read_only(),
        )?,
        {
            let automation = automation.clone();
            move |_input| {
                let automation = automation.clone();
                async move {
                    if let Err(error) = await_automation_startup(automation.as_ref()).await {
                        return automation_tool_error(error);
                    }
                    tool_structured_result(json!(ListStoriesOutput {
                        stories: match automation.stories().await {
                            Ok(stories) => stories,
                            Err(error) => return automation_tool_error(error),
                        },
                    }))
                }
            }
        },
    )?;

    if capabilities.contains(AutomationCapability::FreshScenarios) {
        tools.add_typed_tool_async(
        tool::<ListScenariosInput>(
            TOOL_LIST_SCENARIOS,
            "List Scenarios",
            "List the stable, story-owned interaction scenarios declared by the current story or a supplied story route.",
            list_scenarios_output_schema(),
            ToolHints::read_only(),
        )?,
        {
            let automation = automation.clone();
            move |input| {
                let automation = automation.clone();
                async move {
                    if let Err(error) = await_automation_startup(automation.as_ref()).await {
                        return automation_tool_error(error);
                    }
                    let result = automation.list_scenarios(input.story_key).await;
                    match result {
                        Ok(snapshot) => tool_structured_result(json!(ListScenariosOutput {
                            story: snapshot.story,
                            scenarios: snapshot.scenarios,
                        })),
                        Err(error) => automation_tool_error(error),
                    }
                }
            }
        },
    )?;
    }

    tools.add_typed_tool_async(
        tool::<StoryKeyInput>(
            TOOL_GET_STORY,
            "Get Story",
            "Inspect one registered story or sub-story route by its stable key.",
            get_story_output_schema(),
            ToolHints::read_only(),
        )?,
        {
            let automation = automation.clone();
            move |input| {
                let automation = automation.clone();
                async move {
                    if let Err(error) = await_automation_startup(automation.as_ref()).await {
                        return automation_tool_error(error);
                    }
                    match automation.get_story(input.story_key).await {
                        Ok(story) => tool_structured_result(json!(StoryOutput { story })),
                        Err(error) => automation_tool_error(error),
                    }
                }
            }
        },
    )?;

    tools.add_typed_tool_async(
        tool::<EmptyInput>(
            TOOL_CURRENT_STORY,
            "Current Story",
            "Inspect the story currently displayed by the live storybook window.",
            current_story_output_schema(),
            ToolHints::read_only(),
        )?,
        {
            let automation = automation.clone();
            move |_input| {
                let automation = automation.clone();
                async move {
                    if let Err(error) = await_automation_startup(automation.as_ref()).await {
                        return automation_tool_error(error);
                    }
                    match automation.current_story().await {
                        Ok(snapshot) => tool_structured_result(json!(snapshot)),
                        Err(error) => automation_tool_error(error),
                    }
                }
            }
        },
    )?;

    if capabilities.contains(AutomationCapability::Navigation) {
        tools.add_typed_tool_async(
            tool::<StoryKeyInput>(
                TOOL_OPEN_STORY,
                "Open Story",
                "Open one registered story or sub-story route in the live storybook window.",
                current_story_output_schema(),
                ToolHints::mutation(true, false),
            )?,
            {
                let automation = automation.clone();
                move |input| {
                    let automation = automation.clone();
                    async move {
                        if let Err(error) = await_automation_startup(automation.as_ref()).await {
                            return automation_tool_error(error);
                        }
                        match automation.open_story(input.story_key).await {
                            Ok(snapshot) => tool_structured_result(json!(snapshot)),
                            Err(error) => automation_tool_error(error),
                        }
                    }
                }
            },
        )?;
    }

    if capabilities.contains(AutomationCapability::SemanticValues) {
        tools.add_typed_tool_async(
        tool::<EmptyInput>(
            TOOL_READ_SEMANTIC_VALUES,
            "Read Semantic Values",
            "Read stable machine-readable values rendered from application state by the selected story or substory route.",
            semantic_values_output_schema(),
            ToolHints::read_only(),
        )?,
        {
            let automation = automation.clone();
            move |_input| {
                let automation = automation.clone();
                async move {
                    if let Err(error) = await_automation_startup(automation.as_ref()).await {
                        return automation_tool_error(error);
                    }
                    match automation.read_semantic_values().await {
                        Ok(snapshot) => tool_structured_result(json!(snapshot)),
                        Err(error) => automation_tool_error(error),
                    }
                }
            }
        },
    )?;
    }

    if capabilities.contains(AutomationCapability::SemanticValues) {
        tools.add_typed_tool_async(
        tool::<ReadValueInput>(
            TOOL_READ_VALUE,
            "Read Value",
            "Read one stable machine-readable value rendered by the selected story or substory route.",
            semantic_value_output_schema(),
            ToolHints::read_only(),
        )?,
        {
            let automation = automation.clone();
            move |input| {
                let automation = automation.clone();
                async move {
                    if let Err(error) = await_automation_startup(automation.as_ref()).await {
                        return automation_tool_error(error);
                    }
                    match read_semantic_value(automation.as_ref(), &input.value_key).await {
                        Ok(output) => tool_structured_result(json!(output)),
                        Err(error) => automation_tool_error(error),
                    }
                }
            }
        },
    )?;
    }

    if capabilities.contains(AutomationCapability::SemanticValues) {
        tools.add_typed_tool_async(wait_for_value_tool()?, {
            let automation = automation.clone();
            move |input| {
                let automation = automation.clone();
                async move {
                    if let Err(error) = validate_wait_for_value_input(&input) {
                        return tool_error_result_for(error);
                    }
                    if let Err(error) = await_automation_startup(automation.as_ref()).await {
                        return automation_tool_error(error);
                    }
                    match wait_for_semantic_value(automation.as_ref(), input).await {
                        Ok(output) => tool_structured_result(json!(output)),
                        Err(error) => automation_tool_error(error),
                    }
                }
            }
        })?;
    }

    if options.interaction_enabled() {
        if capabilities.contains(AutomationCapability::Documentation) {
            let host = automation.clone();
            let tool_def = tool::<affected::AffectedInput>(
                TOOL_AFFECTED,
                "Affected stories",
                "Conservatively find affected stories via the host workspace's locked offline Cargo graph and declared file associations.",
                serialize_schema::<DocsOutput>(),
                ToolHints::read_only(),
            )?;
            tools.add_typed_tool_async(tool_def, move |input| {
                let host = host.clone();
                async move {
                    if let Err(error) = await_automation_startup(host.as_ref()).await {
                        return automation_tool_error(error);
                    }
                    let docs = match host.documentation().await {
                        Ok(docs) => docs,
                        Err(e) => return automation_tool_error(e),
                    };
                    match tokio::task::spawn_blocking(move || {
                        affected::affected(docs, input.changed_files)
                    })
                    .await
                    .map_err(|e| e.to_string())
                    .and_then(|value| value)
                    {
                        Ok(result) => tool_structured_result(json!(result)),
                        Err(message) => {
                            automation_tool_error(StorybookAutomationError::HostNotReady {
                                message,
                            })
                        },
                    }
                }
            })?;
        }
        if capabilities.contains(AutomationCapability::StoryCapture) {
            let compare = tool::<CompareInput>(
                TOOL_COMPARE,
                "Compare PNGs",
                "Compare two local PNGs. Check passed; different sizes always fail. Optional diff_path must be new.",
                serialize_schema::<crate::PixelReport>(),
                ToolHints::mutation(false, false),
            )?;
            tools.add_typed_tool_async(compare, move |input| async move {
                match tokio::task::spawn_blocking(move || input.compare())
                    .await
                    .map_err(|e| e.to_string())
                    .and_then(|r| r)
                {
                    Ok(report) => tool_structured_result(json!(report)),
                    Err(message) => {
                        automation_tool_error(StorybookAutomationError::InvalidCaptureRequest {
                            message,
                        })
                    },
                }
            })?;
        }
        if capabilities.contains(AutomationCapability::Workshop) {
            let host = automation.clone();
            let tool_def = tool::<WorkshopInput>(
                TOOL_WORKSHOP,
                "Workshop",
                "Control scenario debugging or record and export story interactions.",
                serialize_schema::<crate::WorkshopSnapshot>(),
                ToolHints::interaction(),
            )?;
            tools.add_typed_tool_async(tool_def, move |input| {
                let host = host.clone();
                async move {
                    if let Err(err) = await_automation_startup(host.as_ref()).await {
                        return automation_tool_error(err);
                    }
                    match host.workshop(input.request.into_inner()).await {
                        Ok(snapshot) => tool_structured_result(json!(snapshot)),
                        Err(error) => interaction_automation_tool_error(error),
                    }
                }
            })?;
            let host = automation.clone();
            let watch = tool::<WatchInput>(
                TOOL_WATCH,
                "Watch changes",
                "Read selection and scenario events after a cursor with a bounded wait.",
                serialize_schema::<crate::WorkshopUpdates>(),
                ToolHints::read_only(),
            )?;
            tools.add_typed_tool_async(watch, move |input| {
                let host = host.clone();
                async move {
                    if let Err(err) = await_automation_startup(host.as_ref()).await {
                        return automation_tool_error(err);
                    }
                    match host
                        .updates(
                            input.after.unwrap_or_default(),
                            input.timeout_ms.unwrap_or_default(),
                        )
                        .await
                    {
                        Ok(events) => tool_structured_result(json!(events)),
                        Err(error) => automation_tool_error(error),
                    }
                }
            })?;
        }
        if capabilities.contains(AutomationCapability::StoryInspection) {
            let host = automation.clone();
            let inspect = tool::<EmptyInput>(
                TOOL_INSPECT_STORY,
                "Inspect Story",
                "Return to Canvas and inspect rendered sections, recent callback events and Kit accessibility findings for the active root.",
                serialize_schema::<crate::StoryInspection>(),
                ToolHints::mutation(true, false),
            )?;
            tools.add_typed_tool_async(inspect, move |_| {
                let host = host.clone();
                async move {
                    if let Err(error) = await_automation_startup(host.as_ref()).await {
                        return automation_tool_error(error);
                    }
                    match host.inspect_story().await {
                        Ok(report) => tool_structured_result(json!(report)),
                        Err(error) => automation_tool_error(error),
                    }
                }
            })?;
        }
        if capabilities.contains(AutomationCapability::ScenarioSuite)
            && capabilities.contains(AutomationCapability::FreshScenarios)
        {
            let host = automation.clone();
            let suite = tool::<SuiteInput>(
                TOOL_RUN_SUITE,
                "Run Story Tests",
                "Run declared scenarios with fresh fixtures under one exclusive lease. Check failed and results even on success. Do not automatically retry.",
                serialize_schema::<crate::StorySuiteReport>(),
                ToolHints::interaction(),
            )?;
            tools.add_typed_tool_async(suite, move |input| {
                let host = host.clone();
                async move {
                    if let Err(error) = await_automation_startup(host.as_ref()).await {
                        return automation_tool_error(error);
                    }
                    match host.run_suite(input.story_keys).await {
                        Ok(report) => tool_structured_result(json!(report)),
                        Err(error) => interaction_automation_tool_error(error),
                    }
                }
            })?;
        }
        if capabilities.contains(AutomationCapability::Actions) {
            tools.add_typed_tool_async(
            tool::<EmptyInput>(
                TOOL_LIST_ACTIONS,
                "List Actions",
                "List non-internal GPUI actions registered by this launched application. Rediscover actions after every launch because action names are runtime registrations.",
                list_actions_output_schema(),
                ToolHints::read_only(),
            )?,
            {
                let automation = automation.clone();
                move |_input| {
                    let automation = automation.clone();
                    async move {
                        if let Err(error) = await_automation_startup(automation.as_ref()).await {
                            return automation_tool_error(error);
                        }
                        match automation.list_actions().await {
                            Ok(actions) => {
                                tool_structured_result(json!(ListActionsOutput { actions }))
                            },
                            Err(error) => automation_tool_error(error),
                        }
                    }
                }
            },
        )?;
        }

        if capabilities.contains(AutomationCapability::SemanticTargets) {
            tools.add_typed_tool_async(
            tool::<EmptyInput>(
                TOOL_LIST_INTERACTION_TARGETS,
                "List Interaction Targets",
                "List stable semantic targets and live route-relative bounds rendered by the selected story or substory route.",
                interaction_targets_output_schema(),
                ToolHints::read_only(),
            )?,
            {
                let automation = automation.clone();
                move |_input| {
                    let automation = automation.clone();
                    async move {
                        if let Err(error) = await_automation_startup(automation.as_ref()).await {
                            return automation_tool_error(error);
                        }
                        match automation.list_interaction_targets().await {
                            Ok(snapshot) => tool_structured_result(json!(snapshot)),
                            Err(error) => interaction_automation_tool_error(error),
                        }
                    }
                }
            },
        )?;
        }

        if capabilities.contains(AutomationCapability::SemanticTargets)
            && capabilities.contains(AutomationCapability::Pointer)
        {
            tools.add_typed_tool_async(
            tool::<ClickTargetInput>(
                TOOL_CLICK_TARGET,
                "Click Target",
                "Click one stable semantic target once, optionally opening its story route first. This operation is destructive, non-idempotent, and is never retried automatically.",
                interaction_output_schema(),
                ToolHints::interaction(),
            )?,
            {
                let automation = automation.clone();
                move |input| {
                    let automation = automation.clone();
                    async move {
                        if let Err(error) = await_automation_startup(automation.as_ref()).await {
                            return automation_tool_error(error);
                        }
                        let request = click_target_request(input);
                        match run_backend_steps(automation.as_ref(), request).await {
                            Ok(snapshot) => tool_structured_result(json!(snapshot)),
                            Err(error) => interaction_automation_tool_error(error),
                        }
                    }
                }
            },
        )?;
        }

        if capabilities.contains(AutomationCapability::FreshScenarios) {
            tools.add_typed_tool_async(
            tool::<RunScenarioInput>(
                TOOL_RUN_SCENARIO,
                "Run Scenario",
                "Run one declared story-owned interaction scenario from a freshly recreated story instance. The ordered batch is exclusive, destructive, and is never resumed or retried after a partial dispatch.",
                scenario_run_output_schema(),
                ToolHints::interaction(),
            )?,
            {
                let automation = automation.clone();
                move |input| {
                    let automation = automation.clone();
                    async move {
                        if let Err(error) = await_automation_startup(automation.as_ref()).await {
                            return automation_tool_error(error);
                        }
                        match run_backend_scenario(automation.as_ref(), input.story_key, input.scenario_key).await
                        {
                            Ok(snapshot) => tool_structured_result(json!(snapshot)),
                            Err(error) => interaction_automation_tool_error(error),
                        }
                    }
                }
            },
        )?;
        }

        if capabilities.contains(AutomationCapability::ScenarioRecording)
            && capabilities.contains(AutomationCapability::FreshScenarios)
        {
            tools.add_typed_tool_async(
                tool::<RecordScenarioInput>(
                    TOOL_RECORD_SCENARIO,
                    "Record Scenario",
                    "Render a registered root story scenario in an isolated context and publish a silent MP4 after assertions pass. Do not retry a failed run automatically.",
                    serialize_schema::<crate::StoryRecordingSnapshot>(),
                    ToolHints::interaction(),
                )?,
                {
                    let automation = automation.clone();
                    move |input| {
                        let automation = automation.clone();
                        async move {
                            let request = crate::StoryRecordingRequest {
                                story_key: input.story_key,
                                scenario_key: input.scenario_key,
                                output_path: input.output_path,
                                frames: input.frames,
                                fps: input.fps,
                            };
                            if let Err(error) = request.validate() {
                                return interaction_automation_tool_error(error);
                            }
                            if let Err(error) = await_automation_startup(automation.as_ref()).await {
                                return automation_tool_error(error);
                            }
                            match automation.record_scenario(request).await {
                                Ok(snapshot) => tool_structured_result(json!(snapshot)),
                                Err(error) => interaction_automation_tool_error(error),
                            }
                        }
                    }
                },
            )?;
        }

        if [
            AutomationCapability::Focus,
            AutomationCapability::Keystrokes,
            AutomationCapability::TextInsertion,
            AutomationCapability::Actions,
            AutomationCapability::Pointer,
            AutomationCapability::Scroll,
            AutomationCapability::FrameWaits,
        ]
        .into_iter()
        .any(|capability| capabilities.contains(capability))
        {
            let drag = capabilities.contains(AutomationCapability::PointerDrag)
                && capabilities.contains(AutomationCapability::Pointer);
            tools.add_typed_tool_async(interaction_tool(drag)?, {
                let automation = automation.clone();
                move |input| {
                    let automation = automation.clone();
                    async move {
                        if let Err(error) = await_automation_startup(automation.as_ref()).await {
                            return automation_tool_error(error);
                        }
                        let request = decode_interaction_request(input);
                        match run_backend_steps(automation.as_ref(), request).await {
                            Ok(snapshot) => tool_structured_result(json!(snapshot)),
                            Err(error) => interaction_automation_tool_error(error),
                        }
                    }
                }
            })?;
        }
    }

    if capabilities.contains(AutomationCapability::Controls) {
        tools.add_typed_tool_async(
            tool::<EmptyInput>(
                TOOL_READ_CONTROLS,
                "Read Controls",
                "Read control metadata and values from the active concrete story instance.",
                story_controls_output_schema(),
                ToolHints::read_only(),
            )?,
            {
                let automation = automation.clone();
                move |_input| {
                    let automation = automation.clone();
                    async move {
                        if let Err(error) = await_automation_startup(automation.as_ref()).await {
                            return automation_tool_error(error);
                        }
                        match automation.read_controls().await {
                            Ok(snapshot) => tool_structured_result(json!(snapshot)),
                            Err(error) => automation_tool_error(error),
                        }
                    }
                }
            },
        )?;
    }

    if capabilities.contains(AutomationCapability::ControlMutation) {
        tools.add_typed_tool_async(
        tool::<SetControlInput>(
            TOOL_SET_CONTROL,
            "Set Control",
            "Set one control on the active concrete story instance and return all current values.",
            story_controls_output_schema(),
            ToolHints::mutation(true, false),
        )?,
        {
            let automation = automation.clone();
            move |input| {
                let automation = automation.clone();
                async move {
                    if let Err(error) = await_automation_startup(automation.as_ref()).await {
                        return automation_tool_error(error);
                    }
                    match automation
                        .set_control(input.control_key, input.value.into_inner())
                        .await
                    {
                        Ok(snapshot) => tool_structured_result(json!(snapshot)),
                        Err(error) => automation_tool_error(error),
                    }
                }
            }
        },
    )?;
    }

    if capabilities.contains(AutomationCapability::ControlMutation) {
        tools.add_typed_tool_async(
            tool::<ResetControlInput>(
                TOOL_RESET_CONTROL,
                "Reset Control",
                "Reset one active-story control, or every control when no control_key is supplied.",
                story_controls_output_schema(),
                ToolHints::mutation(true, false),
            )?,
            {
                let automation = automation.clone();
                move |input| {
                    let automation = automation.clone();
                    async move {
                        if let Err(error) = await_automation_startup(automation.as_ref()).await {
                            return automation_tool_error(error);
                        }
                        match automation.reset_control(input.control_key).await {
                            Ok(snapshot) => tool_structured_result(json!(snapshot)),
                            Err(error) => automation_tool_error(error),
                        }
                    }
                }
            },
        )?;
    }

    if capabilities.contains(AutomationCapability::StoryCapture) {
        tools.add_typed_tool_async(
            capture_tool::<CaptureCurrentStoryInput>(
                TOOL_CAPTURE_CURRENT_STORY,
                "Capture Current Story",
                "Capture the current story view to a PNG, excluding storybook chrome.",
                capture_story_output_schema(),
                ToolHints::mutation(false, true),
                false,
            )?,
            move |input| {
                let automation = automation.clone();
                async move {
                    if let Err(error) = await_automation_startup(automation.as_ref()).await {
                        return automation_tool_error(error);
                    }
                    let request = StoryScreenshotRequest {
                        output_path: input.output_path,
                        width: input.width,
                        height: input.height,
                        viewport: input.viewport.map(SchemarsValue::into_inner),
                        controls: decode_control_map(input.controls),
                        quit_after_capture: false,
                    };

                    if let Err(error) = automation.capabilities().validate_capture(&request) {
                        return automation_tool_error(error);
                    }
                    match automation.capture_current_story(request).await {
                        Ok(snapshot) => tool_structured_result(json!(snapshot)),
                        Err(error) => automation_tool_error(error),
                    }
                }
            },
        )?;
    }

    if capabilities.contains(AutomationCapability::DesktopLaunch) {
        tools.add_typed_tool(
        capture_tool::<CaptureLaunchEnvInput>(
            TOOL_CAPTURE_LAUNCH_ENV,
            "Capture Launch Env",
            "Build frame-capture environment variables and a platform launch command for a story route.",
            capture_launch_env_output_schema(),
            ToolHints::read_only(),
            true,
        )?,
        move |input| match build_capture_launch_env(input) {
            Ok(env) => tool_structured_result(json!(env)),
            Err(error) => tool_error_result_for(McpToolError::invalid_field_value(
                "capture",
                error.to_string(),
            )),
        },
    )?;
    }

    Ok(())
}
