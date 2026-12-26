use super::*;
#[cfg(not(target_family = "wasm"))]
use std::sync::atomic::{AtomicBool, Ordering};

#[cfg(not(target_family = "wasm"))]
static TOKIO_STORY_INIT_RAN: AtomicBool = AtomicBool::new(false);

#[cfg(not(target_family = "wasm"))]
fn tokio_story_init(app: &mut App) {
    let _handle = tokio_bridge::Tokio::handle(app);
    TOKIO_STORY_INIT_RAN.store(true, Ordering::SeqCst);
}

#[cfg(not(target_family = "wasm"))]
inventory::submit! {
    InitEntry {
        init_fn: tokio_story_init,
        fn_name: "tokio_story_init",
        file: file!(),
        line: line!(),
    }
}

#[cfg(not(target_family = "wasm"))]
#[gpui_kit::test]
fn portable_runtime_installs_tokio_before_story_init_hooks(cx: &mut App) {
    TOKIO_STORY_INIT_RAN.store(false, Ordering::SeqCst);

    initialize_portable_story_app(cx).expect("portable runtime should initialize");

    assert!(TOKIO_STORY_INIT_RAN.load(Ordering::SeqCst));
}

#[gpui_kit::test]
fn story_without_control_target_has_an_empty_snapshot(cx: &mut App) {
    let snapshots = read_control_snapshots(None, cx).expect("missing controls should be empty");

    assert!(snapshots.is_empty());
}

#[test]
fn custom_substory_capture_owns_route_verification() {
    let route = RouteCase::Substory {
        key: "application-surface".to_owned(),
    };

    assert!(!uses_core_route_registry(&route, true));
    assert!(uses_core_route_registry(&route, false));
    assert!(!uses_core_route_registry(&RouteCase::Root, false));
}

#[test]
fn baseline_policy_keeps_its_serialized_actions() {
    use serde_json::json;

    let check = json!({
        "action": "check",
        "tolerance": {
            "per_channel_tolerance": 0,
            "max_different_pixels": 0,
            "max_mean_absolute_error": 0.0
        }
    });
    for (policy, value) in [
        (BaselinePolicy::Ignore, json!({"action": "ignore"})),
        (BaselinePolicy::check(BaselineTolerance::exact()), check),
        (BaselinePolicy::Update, json!({"action": "update"})),
    ] {
        assert_eq!(serde_json::to_value(&policy).unwrap(), value);
        assert_eq!(
            serde_json::from_value::<BaselinePolicy>(value).unwrap(),
            policy
        );
    }
}

#[test]
fn invalid_baseline_configuration_fails_before_opening_the_story() {
    let runner = HeadlessStoryRunner::default();
    let request = CaptureRequest::new("unregistered");
    let check = BaselinePolicy::check(BaselineTolerance::exact());
    for policy in [check, BaselinePolicy::Update] {
        assert!(matches!(
            runner.capture_with_baseline(request.clone(), None, policy),
            Err(StorybookTestError::BaselineStoreRequired)
        ));
    }

    let invalid = BaselineTolerance {
        max_mean_absolute_error: f64::NAN,
        ..BaselineTolerance::exact()
    };
    let directory = tempfile::tempdir().unwrap();
    let store = BaselineStore::new(directory.path());
    for result in [
        runner.capture_with_baseline(
            request.clone(),
            Some(&store),
            BaselinePolicy::check(invalid),
        ),
        runner.check_baselines(&store, invalid).capture(request),
    ] {
        assert!(matches!(
            result,
            Err(StorybookTestError::Baseline(
                BaselineError::InvalidTolerance { .. }
            ))
        ));
    }
}

#[test]
fn check_rejects_missing_and_hard_linked_baseline_outputs() {
    let directory = tempfile::tempdir().unwrap();
    let store = BaselineStore::new(directory.path());
    let baseline = store.path_for("button");
    let mut request = CaptureRequest::new("button");
    let runner = HeadlessStoryRunner::default();
    let check = |request| {
        let result = runner.capture_with_baseline(
            request,
            Some(&store),
            BaselinePolicy::check(BaselineTolerance::exact()),
        );
        assert!(
            matches!(result, Err(StorybookTestError::InvalidCase { field, .. }) if field == "output_path")
        );
    };
    request.case_id = Some("button".into());
    request.output_path = Some(baseline.clone());
    check(request.clone());
    assert!(!baseline.exists());

    std::fs::create_dir(directory.path().join("scratch")).unwrap();
    for alias in ["scratch/../button.png", "new/../button.png"] {
        request.output_path = Some(directory.path().join(alias));
        check(request.clone());
        assert!(!baseline.exists());
    }
    assert!(!directory.path().join("new").exists());
    assert!(
        !output_aliases_baseline(&directory.path().join("scratch/button.png"), &baseline).unwrap()
    );

    store.update("button", &RgbaImage::new(1, 1)).unwrap();
    let alias = directory.path().join("actual.png");
    std::fs::hard_link(&baseline, &alias).unwrap();
    request.output_path = Some(alias);
    check(request);
}

#[test]
fn case_file_name_is_stable_and_safe() {
    assert_eq!(
        case_file_name("crate/Button root"),
        "id-crate%2F%42utton%20root"
    );
    assert_eq!(case_file_name(""), "id-");
    assert_ne!(case_file_name("a b"), case_file_name("a?b"));
    assert_ne!(
        case_file_name("A").to_ascii_lowercase(),
        case_file_name("a").to_ascii_lowercase()
    );
}

#[test]
fn explicit_settle_frames_override_the_runner_default() {
    let runner = HeadlessStoryRunner::new(RunnerConfig::default().settle_frames(5));
    let mut request = CaptureRequest::new("crate-Button");
    request.settle_frames = 2;
    let case = runner.request_case(request).unwrap();

    assert_eq!(effective_settle_frames(case.settle_frames, 5, None), 2);
    assert_eq!(effective_settle_frames(0, 5, None), 5);
}

#[test]
fn performance_frames_remain_a_minimum_after_settle_resolution() {
    let performance = PerformanceOptions::new().measured_frames(4);

    assert_eq!(effective_settle_frames(2, 5, Some(&performance)), 4);
    assert_eq!(effective_settle_frames(6, 5, Some(&performance)), 6);
}

#[test]
fn named_theme_and_language_require_a_configurator() {
    let request = CaptureRequest::new("crate-Button");
    let mut case = HeadlessStoryRunner::default()
        .request_case(request)
        .unwrap();
    case.theme = ThemeCase::named("Consumer Theme");
    let error = validate_case_configuration(&case, &RunnerConfig::default()).unwrap_err();
    assert!(matches!(
        error,
        StorybookTestError::CaseConfigurationRequired { axis } if axis == "theme"
    ));
}

#[test]
fn default_matrix_axes_do_not_require_callbacks() {
    let case = HeadlessStoryRunner::default()
        .request_case(CaptureRequest::new("crate-Button"))
        .unwrap();
    validate_case_configuration(&case, &RunnerConfig::default()).unwrap();
}

#[test]
fn built_in_theme_modes_do_not_require_callbacks() {
    let mut case = HeadlessStoryRunner::default()
        .request_case(CaptureRequest::new("crate-Button"))
        .unwrap();
    for theme in ["light", "Default Dark"] {
        case.theme = ThemeCase::named(theme);
        validate_case_configuration(&case, &RunnerConfig::default()).unwrap();
    }
}
