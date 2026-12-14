//! Opt-in: needs an adapter and ffmpeg with libx264 on PATH.
#![cfg(all(feature = "video", not(target_family = "wasm")))]

use gpui_storybook_example_story as _;
use gpui_storybook_test::{HeadlessStoryRunner, RunnerConfig, StorybookTestError, ViewportCase};
use std::{cell::Cell, rc::Rc, sync::Arc};

const FIXTURE: &str = "gpui-storybook-example-story-InteractionStory";

#[test]
fn recording_resolves_the_scenario_before_setting_up_the_first_window() {
    let setups = Rc::new(Cell::new(0));
    let counter = setups.clone();
    let runner = HeadlessStoryRunner::new(
        RunnerConfig::default()
            .asset_source(Arc::new(gpui_storybook::Assets))
            .app_initializer(Rc::new(move |_| counter.set(counter.get() + 1)))
            .case_configurator(Rc::new(|case, story, window, cx| {
                assert_eq!(case.viewport, ViewportCase::mobile());
                assert_eq!(
                    window.viewport_size(),
                    gpui_kit::size(gpui_kit::px(390.), gpui_kit::px(844.))
                );
                let controls = story.read(cx).control_target().unwrap();
                assert_eq!(
                    controls.value("prefix", cx).unwrap(),
                    gpui_storybook::ControlValue::Text("mobile".into())
                );
                // Stop before launching ffmpeg; configuration must only run once.
                Err("stop before encoding".into())
            })),
    );
    let record = || runner.record(FIXTURE).output("unused.mp4");
    assert!(record().scenario("unknown").run().is_err());
    assert_eq!(setups.get(), 0);
    assert!(matches!(
        record().scenario("mobile-click").run(),
        Err(StorybookTestError::CaseConfiguration { message, .. }) if message == "stop before encoding"
    ));
    assert_eq!(setups.get(), 1);
}

#[test]
#[ignore = "requires ffmpeg and a working headless renderer"]
fn record_interaction_and_preserve_the_last_movie_on_timeout() {
    let runner = HeadlessStoryRunner::new(
        RunnerConfig::default().asset_source(Arc::new(gpui_storybook::Assets)),
    );
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("interaction.mp4");
    let record = || {
        runner
            .record(FIXTURE)
            .scenario("type-click-and-dispatch")
            .fps(30)
            .output(&path)
    };
    let report = record().frames(20).run().expect("scenario should finish");
    let bytes = std::fs::read(&path).unwrap();
    assert_eq!(&bytes[4..8], b"ftyp");
    assert!(report.pixel_width > 0 && report.pixel_height > 0);
    let decoded = std::process::Command::new("ffmpeg")
        .args(["-v", "error", "-i"])
        .arg(&path)
        .args(["-f", "framemd5", "-"])
        .output()
        .unwrap();
    assert!(decoded.status.success());
    let hashes = String::from_utf8(decoded.stdout).unwrap();
    let frames = hashes
        .lines()
        .filter(|line| !line.starts_with('#'))
        .collect::<Vec<_>>();
    assert_eq!(frames.len(), 20);
    assert_ne!(frames[0].rsplit(',').next(), frames[19].rsplit(',').next());
    let error = record().frames(2).run().unwrap_err();
    assert!(error.to_string().contains("frame budget"), "{error}");
    assert_eq!(std::fs::read(&path).unwrap(), bytes);
}
