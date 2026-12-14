use super::*;

#[test]
fn capture_output_schema_accepts_runtime_snapshot_shape() {
    let snapshot = StoryCaptureSnapshot {
        request_id: 7,
        path: PathBuf::from("target/storybook-captures/button.png"),
        pixel_width: 900,
        pixel_height: 700,
        story: sample_story(),
    };
    let definition = component_shape_mcp::tool_definition(
        "capture_schema_test",
        None,
        None,
        McpSchema::object().with_additional_properties(false),
        Some(capture_story_output_schema()),
    )
    .expect("capture schema should define a valid tool");
    let mut server = McpServer::new("capture-schema-test", "0.0.0");
    server
        .add_tool(definition, move |_| tool_structured_result(json!(snapshot)))
        .expect("schema test tool should register");

    let result = serde_json::to_value(server.call_tool("capture_schema_test", Some(json!({}))))
        .expect("result should serialize");
    assert_eq!(result["isError"], false);
    assert_eq!(result["structuredContent"]["pixel_width"], 900);
}

#[test]
fn capture_launch_env_returns_frame_capture_env_and_command() {
    let automation = StorybookAutomation::with_stories(Vec::new());
    let server = server(automation).expect("server should build");

    let result = server.call_tool(
        TOOL_CAPTURE_LAUNCH_ENV,
        Some(json!({
            "story_key": "gpui-storybook-example-story-ButtonStory",
            "output_path": "target/storybook-captures/button.png",
            "width": 900,
            "height": 700,
            "package": "gpui-storybook-example-story",
            "bin": "story",
            "features": ["mcp"],
        })),
    );
    let result = serde_json::to_value(result).unwrap();
    let structured =
        tool_call_structured_content(&result).expect("tool should return structured content");

    assert_eq!(
        structured["env"]["FRAME_CAPTURE_ROUTE"],
        "gpui-storybook-example-story-ButtonStory"
    );
    assert_eq!(
        structured["env"]["FRAME_CAPTURE_PATH"],
        "target/storybook-captures/button.png"
    );
    assert_eq!(structured["env"]["FRAME_CAPTURE_WIDTH"], "900");
    assert_eq!(structured["env"]["FRAME_CAPTURE_HEIGHT"], "700");
    assert_eq!(structured["env"][STDIO_ENV_VAR], "1");
    assert_eq!(
        structured["command"],
        json!([
            "cargo",
            "run",
            "-p",
            "gpui-storybook-example-story",
            "--features",
            "mcp",
            "--bin",
            "story"
        ])
    );
}

#[test]
fn read_capture_session_reads_frame_capture_env() {
    let _lock = ENV_LOCK.lock().expect("env lock should not be poisoned");
    let _env = EnvGuard::set(&[
        (
            "FRAME_CAPTURE_ROUTE",
            "gpui-storybook-example-story-ButtonStory",
        ),
        ("FRAME_CAPTURE_PATH", "target/storybook-captures/button.png"),
        ("FRAME_CAPTURE_WIDTH", "900"),
        ("FRAME_CAPTURE_HEIGHT", "700"),
        ("FRAME_CAPTURE_FRAME", "17"),
    ]);

    let session = read_frame_capture_session("fallback-story").unwrap();
    let capture = session.capture().expect("capture config should be read");

    assert_eq!(
        session.route().as_str(),
        "gpui-storybook-example-story-ButtonStory"
    );
    assert_eq!(
        capture.path(),
        PathBuf::from("target/storybook-captures/button.png")
    );
    assert_eq!(capture.size().width(), 900);
    assert_eq!(capture.size().height(), 700);
    assert_eq!(capture.frame().get(), 17);
}

#[test]
fn capture_launch_env_rejects_invalid_frame_capture_values() {
    let error = build_capture_launch_env(CaptureLaunchEnvInput {
        story_key: "gpui-storybook-example-story-ButtonStory".to_string(),
        output_path: Some(PathBuf::from("target/storybook-captures/button.png")),
        frame: Some(0),
        width: None,
        height: None,
        viewport: None,
        package: None,
        bin: None,
        features: None,
        stdio: None,
    })
    .unwrap_err();
    assert!(
        error
            .to_string()
            .contains("capture frame must be greater than zero")
    );

    let error = build_capture_launch_env(CaptureLaunchEnvInput {
        story_key: "gpui-storybook-example-story-ButtonStory".to_string(),
        output_path: None,
        frame: None,
        width: Some(900),
        height: None,
        viewport: None,
        package: None,
        bin: None,
        features: None,
        stdio: None,
    })
    .unwrap_err();
    assert!(
        error
            .to_string()
            .contains("set both capture width and height")
    );
}

#[test]
fn stdio_flag_requires_the_explicit_enabled_value() {
    let _lock = ENV_LOCK.lock().expect("env lock should not be poisoned");
    let _unset = EnvGuard::remove(&[STDIO_ENV_VAR]);
    assert!(!stdio_requested());

    {
        let _disabled = EnvGuard::set(&[(STDIO_ENV_VAR, "0")]);
        assert!(!stdio_requested());
    }
    {
        let _enabled = EnvGuard::set(&[(STDIO_ENV_VAR, "1")]);
        assert!(stdio_requested());
    }
}

#[test]
fn capture_request_uses_the_frame_capture_route_and_path_contract() {
    let _lock = ENV_LOCK.lock().expect("env lock should not be poisoned");
    let capture_env = frame_capture::CaptureEnv::frame_capture();
    let route_var = capture_env.route_var().to_owned();
    let path_var = capture_env.path_var().to_owned();
    let _unset = EnvGuard::remove(&[&route_var, &path_var]);

    assert!(!capture_requested());

    {
        let _route = EnvGuard::set(&[(&route_var, "example-ButtonStory")]);
        assert!(capture_requested());
    }
    {
        let _path = EnvGuard::set(&[(&path_var, "target/storybook-captures/button.png")]);
        assert!(capture_requested());
    }
}

#[test]
fn capture_catalog_exposes_route_metadata_only() {
    let story = sample_story();
    assert_eq!(
        capture_catalog(std::slice::from_ref(&story)),
        json!({
            "routes": [{
                "id": story.capture_route_id,
                "title": story.title,
                "default_size": story.default_size,
            }]
        })
    );
    assert_eq!(capture_catalog(&[]), json!({ "routes": [] }));
}

#[test]
fn capture_session_defaults_without_capture_environment() {
    let _lock = ENV_LOCK.lock().expect("env lock should not be poisoned");
    let _env = EnvGuard::remove(&[
        "FRAME_CAPTURE_ROUTE",
        "FRAME_CAPTURE_PATH",
        "FRAME_CAPTURE_FRAME",
        "FRAME_CAPTURE_WIDTH",
        "FRAME_CAPTURE_HEIGHT",
    ]);

    let session = read_frame_capture_session("fallback-story").expect("fallback should be valid");
    assert_eq!(session.route().as_str(), "fallback-story");
    assert!(!session.is_capture());

    let error = read_frame_capture_session("").expect_err("blank fallback route should fail");
    assert!(matches!(
        error,
        StorybookMcpError::InvalidDefaultStoryKey { key, .. } if key.is_empty()
    ));
}

#[test]
fn capture_launch_env_supports_minimal_non_stdio_commands() {
    let launch = build_capture_launch_env(CaptureLaunchEnvInput {
        story_key: "example-ButtonStory".to_string(),
        output_path: None,
        frame: None,
        width: None,
        height: None,
        viewport: None,
        package: None,
        bin: None,
        features: Some(Vec::new()),
        stdio: Some(false),
    })
    .expect("minimal launch environment should build");

    assert_eq!(launch.cargo_args, vec!["run"]);
    assert_eq!(launch.command, vec!["cargo", "run"]);
    assert!(!launch.env.contains_key(STDIO_ENV_VAR));
    assert_eq!(launch.env["FRAME_CAPTURE_ROUTE"], "example-ButtonStory");

    let mobile = build_capture_launch_env(CaptureLaunchEnvInput {
        story_key: "example-ButtonStory".to_string(),
        output_path: Some(PathBuf::from("mobile.png")),
        frame: None,
        width: None,
        height: None,
        viewport: Some(SchemarsValue(StoryViewportPreset::Mobile)),
        package: None,
        bin: None,
        features: None,
        stdio: Some(false),
    })
    .expect("mobile viewport should build");
    assert_eq!(mobile.env["FRAME_CAPTURE_WIDTH"], "390");
    assert_eq!(mobile.env["FRAME_CAPTURE_HEIGHT"], "844");
}

#[test]
fn capture_session_reports_missing_live_host() {
    let automation = StorybookAutomation::with_stories(vec![sample_story()]);
    let job = run_capture_session(
        automation,
        CaptureSession::new(CaptureRouteId::new("example-ButtonStory").unwrap(), None),
        false,
    );
    let error = tokio::runtime::Runtime::new()
        .unwrap()
        .block_on(job)
        .expect_err("a detached automation host should fail");
    assert!(matches!(
        error,
        StorybookMcpError::Automation(StorybookAutomationError::NoLiveHost)
    ));
}

#[test]
fn capture_session_from_env_handles_absent_and_late_story_registration() {
    let _lock = ENV_LOCK.lock().expect("env lock should not be poisoned");
    let _clean = EnvGuard::remove(&["FRAME_CAPTURE_ROUTE", "FRAME_CAPTURE_PATH"]);
    assert!(capture_job_from_env(StorybookAutomation::new()).is_none());

    let _route = EnvGuard::set(&[("FRAME_CAPTURE_ROUTE", "example-ButtonStory")]);
    let automation = StorybookAutomation::with_stories(Vec::new());
    let job =
        capture_job_from_env(automation.clone()).expect("capture route should request a session");
    drop(_route);
    automation.set_stories(vec![sample_story()]);

    let error = tokio::runtime::Runtime::new()
        .unwrap()
        .block_on(job)
        .expect_err("a detached automation host should fail");
    assert!(matches!(
        error,
        StorybookMcpError::Automation(StorybookAutomationError::NoLiveHost)
    ));
}

#[test]
fn legacy_startup_environment_remains_compatible_with_frame_capture() {
    let _lock = ENV_LOCK.lock().expect("env lock should not be poisoned");
    let _unset = EnvGuard::remove(&[
        "FRAME_CAPTURE_ROUTE",
        "FRAME_CAPTURE_PATH",
        "FRAME_CAPTURE_FRAME",
        "FRAME_CAPTURE_WIDTH",
        "FRAME_CAPTURE_HEIGHT",
    ]);
    let _legacy = EnvGuard::set(&[
        ("WGPU_CAPTURE_ROUTE", "legacy-story"),
        ("WGPU_CAPTURE_PATH", "target/legacy.png"),
        ("WGPU_CAPTURE_WIDTH", "900"),
        ("WGPU_CAPTURE_HEIGHT", "700"),
        ("WGPU_CAPTURE_FRAME", "5"),
    ]);
    assert!(startup_png_requested());
    let session = read_capture_session("fallback").unwrap();
    assert_eq!(session.story_key, "legacy-story");
    let capture = session.capture.unwrap();
    assert_eq!(capture.path, PathBuf::from("target/legacy.png"));
    assert_eq!(capture.frame, 5);
    assert_eq!(
        capture.size,
        StoryDefaultSize {
            width: 900,
            height: 700
        }
    );

    let _modern = EnvGuard::set(&[("FRAME_CAPTURE_ROUTE", "modern-story")]);
    let session = read_frame_capture_session("fallback").unwrap();
    assert_eq!(session.route().as_str(), "modern-story");
    assert!(
        !startup_png_requested(),
        "do not mix legacy and modern capture variables"
    );
}
