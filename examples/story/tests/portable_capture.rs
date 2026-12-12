//! End-to-end headless capture smoke test for the portable runner.
//!
//! The runner renders through `gpui_platform::current_headless_renderer`, which
//! needs no display server or compositor: Linux uses the Wgpu platform renderer
//! (hardware or Mesa software adapter) and macOS uses the Metal headless
//! renderer. Windows has no headless renderer in the pinned `gpui-pre` stack,
//! so this test only runs on the supported capture platforms.

#![cfg(any(target_os = "linux", target_os = "macos"))]

use std::{path::PathBuf, rc::Rc, sync::Arc};

use gpui_storybook_test::{
    BaselineError, BaselinePolicy, BaselineStatus, BaselineStore, BaselineTolerance, CaptureMatrix,
    CaptureRequest, CaseStatus, HeadlessStoryRunner, PresentationCase, RouteCase, RunnerConfig,
    StorybookTestError, ThemeCase, ViewportCase,
};

// Keep the story-bearing library linked so inventory discovery sees its
// registrations.
use gpui_storybook_example_story as _;

const STORY_KEY: &str = "gpui-storybook-example-story-ButtonStory";

#[test]
fn portable_runner_captures_a_registered_story() {
    let runner = HeadlessStoryRunner::new(
        RunnerConfig::default().asset_source(Arc::new(gpui_storybook::Assets)),
    );
    let output = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join("portable-captures")
        .join("button.png");
    let mut request = CaptureRequest::new(STORY_KEY);
    request.output_path = Some(output.clone());

    let report = runner
        .capture(request)
        .expect("the portable runner should capture a registered story");

    assert_eq!(report.story.key, STORY_KEY);
    assert!(
        report.width > 0 && report.height > 0,
        "capture should have rendered dimensions"
    );
    let bytes =
        std::fs::read(&output).expect("the capture should write a PNG at the requested path");
    assert!(
        bytes.starts_with(b"\x89PNG\r\n\x1a\n"),
        "the capture output should be a PNG"
    );
}

#[test]
fn checking_a_capture_cannot_replace_its_own_baseline() {
    let directory = tempfile::tempdir().unwrap();
    let store = BaselineStore::new(directory.path());
    let runner = HeadlessStoryRunner::new(
        RunnerConfig::default().asset_source(Arc::new(gpui_storybook::Assets)),
    );
    let mut request = CaptureRequest::new(STORY_KEY);
    request.case_id = Some("button".into());
    let path = store.path_for("button");
    request.output_path = Some(path.clone());
    let updated = runner
        .capture_with_baseline(request.clone(), Some(&store), BaselinePolicy::Update)
        .unwrap();
    assert_eq!(updated.baseline.unwrap().status, BaselineStatus::Updated);
    let accepted = std::fs::read(&path).unwrap();

    // Keep the same case ID but force a different image size.
    request.viewport = ViewportCase::mobile();
    let check = BaselinePolicy::check(BaselineTolerance::exact());
    let result = runner.capture_with_baseline(request.clone(), Some(&store), check.clone());
    assert!(
        std::fs::read(&path).unwrap() == accepted,
        "check overwrote the accepted PNG"
    );
    assert!(
        matches!(result, Err(StorybookTestError::InvalidCase { field, .. }) if field == "output_path")
    );

    request.output_path = Some(directory.path().join("actual.png"));
    let report = runner
        .capture_with_baseline(request, Some(&store), check)
        .unwrap();
    assert_eq!(report.baseline.unwrap().status, BaselineStatus::Mismatch);
    assert!(report.output_path.unwrap().is_file());
}

#[test]
fn failed_update_preserves_the_accepted_png_when_it_is_also_the_output() {
    let directory = tempfile::tempdir().unwrap();
    let store = BaselineStore::new(directory.path());
    let runner = HeadlessStoryRunner::new(
        RunnerConfig::default()
            .asset_source(Arc::new(gpui_storybook::Assets))
            .route_capture(Rc::new(|_, _, _| Ok(Default::default()))),
    );
    let mut request = CaptureRequest::new(STORY_KEY);
    request.case_id = Some("button".into());
    let path = store.path_for("button");
    request.output_path = Some(path.clone());
    runner
        .capture_with_baseline(request.clone(), Some(&store), BaselinePolicy::Update)
        .unwrap();
    let accepted = std::fs::read(&path).unwrap();

    // The application-owned crop callback returns an empty image that PNG cannot encode.
    request.route = RouteCase::substory("empty");
    let alias = directory.path().join("actual.png");
    std::fs::hard_link(&path, &alias).unwrap();
    for output in [&path, &alias] {
        request.output_path = Some(output.clone());
        let result =
            runner.capture_with_baseline(request.clone(), Some(&store), BaselinePolicy::Update);
        assert!(
            std::fs::read(&path).unwrap() == accepted,
            "failed update damaged the accepted PNG"
        );
        assert!(matches!(
            result,
            Err(StorybookTestError::Baseline(BaselineError::Encode { .. }))
        ));
    }

    // A successful replacement detaches the hard link. Both paths must show the new capture.
    request.route = RouteCase::Root;
    request.viewport = ViewportCase::mobile();
    request.output_path = Some(alias.clone());
    runner
        .capture_with_baseline(request, Some(&store), BaselinePolicy::Update)
        .unwrap();
    let updated = std::fs::read(&path).unwrap();
    assert!(updated != accepted);
    assert!(std::fs::read(alias).unwrap() == updated);
}

#[test]
fn update_without_a_store_does_not_write_output() {
    let directory = tempfile::tempdir().unwrap();
    let output = directory.path().join("actual.png");
    let runner = HeadlessStoryRunner::new(
        RunnerConfig::default().asset_source(Arc::new(gpui_storybook::Assets)),
    );
    let mut request = CaptureRequest::new(STORY_KEY);
    request.output_path = Some(output.clone());

    let result = runner.capture_with_baseline(request, None, BaselinePolicy::Update);
    assert!(matches!(
        result,
        Err(StorybookTestError::BaselineStoreRequired)
    ));
    assert!(!output.exists());
}

#[test]
fn missing_store_is_reported_per_case_by_run_matrix() {
    let runner = HeadlessStoryRunner::default();
    let matrix = CaptureMatrix::new()
        .story(STORY_KEY)
        .viewport(ViewportCase::mobile())
        .viewport(ViewportCase::desktop())
        .presentation(PresentationCase::light())
        .presentation(PresentationCase::dark());

    let check = BaselinePolicy::check(BaselineTolerance::exact());
    for policy in [check, BaselinePolicy::Update] {
        let report = runner.run_matrix(&matrix, None, policy).unwrap();
        assert!(!report.passed);
        assert_eq!(report.len(), 4);
        for case in report.cases {
            assert_eq!(case.status, CaseStatus::Failed);
            assert_eq!(case.error.unwrap().kind, "baseline_store_required");
            assert!(case.capture.is_none());
        }
    }
}

#[test]
fn baseline_run_checks_a_matrix_and_an_individual_case() {
    let directory = tempfile::tempdir().unwrap();
    let store = BaselineStore::new(directory.path());
    let runner = HeadlessStoryRunner::new(
        RunnerConfig::default().asset_source(Arc::new(gpui_storybook::Assets)),
    );
    let matrix = CaptureMatrix::new()
        .story(STORY_KEY)
        .theme(ThemeCase::named("brand"))
        .theme(ThemeCase::current());

    // The first theme requires a configurator. The next case must still render.
    let updated = runner.update_baselines(&store).run_matrix(&matrix).unwrap();
    assert!(!updated.passed);
    let [failed, accepted] = updated.cases.as_slice() else {
        panic!("expected two cases");
    };
    assert_eq!(failed.status, CaseStatus::Failed);
    assert_eq!(
        failed.error.as_ref().unwrap().kind,
        "case_configuration_required"
    );
    assert!(!store.path_for(&failed.id).exists());
    assert_eq!(accepted.status, CaseStatus::BaselineUpdated);
    let path = store.path_for(&accepted.id);
    let png = std::fs::read(&path).unwrap();

    let checks = runner.check_baselines(&store, BaselineTolerance::exact());
    let checked = checks.run_matrix(&matrix).unwrap();
    assert!(!checked.passed);
    assert_eq!(checked.cases[0].error, failed.error);
    assert_eq!(checked.cases[1].status, CaseStatus::Passed);
    let capture = checked.cases[1].capture.as_ref().unwrap();
    assert_eq!(
        capture.baseline.as_ref().unwrap().status,
        BaselineStatus::Match
    );

    let mut request = accepted.request.clone();
    request.viewport = ViewportCase::mobile();
    let capture = checks.capture(request).unwrap();
    assert_eq!(capture.baseline.unwrap().status, BaselineStatus::Mismatch);
    assert!(std::fs::read(path).unwrap() == png);
}

#[test]
fn batch_preflight_preserves_live_controls_on_invalid_padding() {
    use gpui_storybook::{ControlError, ControlValue};
    use std::collections::BTreeMap;

    let runner = HeadlessStoryRunner::new(
        RunnerConfig::default().asset_source(Arc::new(gpui_storybook::Assets)),
    );
    let mut story = runner.open(CaptureRequest::new(STORY_KEY)).unwrap();
    let initial = story.control_snapshots().unwrap();
    let mut controls = BTreeMap::from([
        ("disabled".to_owned(), ControlValue::Boolean(true)),
        ("padding".to_owned(), ControlValue::Float(33.0)),
    ]);
    assert!(matches!(
        story.apply_controls(&controls),
        Err(StorybookTestError::Control(ControlError::RangeViolation { key, .. })) if key == "padding"
    ));
    assert_eq!(story.control_snapshots().unwrap(), initial);

    controls.insert("padding".to_owned(), ControlValue::Float(16.0));
    story.apply_controls(&controls).unwrap();
    let updated = story.control_snapshots().unwrap();
    for (key, value) in controls {
        let control = updated
            .iter()
            .find(|control| control.spec.key == key)
            .unwrap();
        assert_eq!(control.value, value);
    }
}
