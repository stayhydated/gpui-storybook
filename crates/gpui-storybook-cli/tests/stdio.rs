#![cfg(unix)]

use serde_json::{Value, json};
use std::process::Command;

fn cli() -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_gpui-storybook"));
    command.args([
        "--host",
        concat!(env!("CARGO_MANIFEST_DIR"), "/tests/echo-host.sh"),
    ]);
    command
}

fn report(command: &mut Command) -> Value {
    let output = command.output().expect("launch CLI");
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    serde_json::from_slice(&output.stdout).expect("CLI report")
}

#[test]
fn host_does_not_inherit_startup_capture_requests() {
    let result = report(
        cli()
            .env("FRAME_CAPTURE_ROUTE", "Button")
            .env("FRAME_CAPTURE_PATH", "one.png")
            .env("WGPU_CAPTURE_ROUTE", "Table")
            .env("WGPU_CAPTURE_PATH", "two.png")
            .arg("list"),
    );
    assert_eq!(result["capture_selectors"], "");
}

#[test]
fn raw_calls_preserve_explicit_nulls_and_typed_calls_omit_absent_options() {
    let arguments = json!({"value_key":"state", "expected":null});
    let raw = report(cli().args(["call", "wait_for_value", &arguments.to_string()]));
    assert_eq!(raw["request"]["params"]["arguments"], arguments);

    let typed = report(cli().args(["docs", "Button"]));
    assert_eq!(
        typed["request"]["params"]["arguments"],
        json!({"query":"Button"})
    );
}

#[test]
fn test_command_requires_a_nonempty_successful_suite_and_prints_the_report() {
    let case = json!({
        "story_key": "Button", "scenario_key": "focus", "duration_ms": 1,
        "steps_dispatched": 1, "error": null
    });
    let mut failed = case.clone();
    failed["error"] = json!("postcondition failed");
    for (suite, success) in [
        (json!({"passed": 1, "failed": 0, "results": [case]}), true),
        (
            json!({"passed": 0, "failed": 1, "results": [failed]}),
            false,
        ),
        (json!({"passed": 0, "failed": 0, "results": []}), false),
        // Inconsistent counters must not mask a failed or missing case.
        (
            json!({"passed": 1, "failed": 0, "results": [failed]}),
            false,
        ),
        (json!({"passed": 2, "failed": 0, "results": [case]}), false),
        (json!({"passed": 1, "failed": 0, "results": [null]}), false),
        (json!({"passed": 1, "failed": 0}), false),
    ] {
        let output = cli()
            .env("STORYBOOK_FIXTURE_RESULT", suite.to_string())
            .arg("test")
            .output()
            .expect("launch CLI");
        let report: Value = serde_json::from_slice(&output.stdout).expect("CLI report");
        assert_eq!(report, suite);
        assert_eq!(output.status.success(), success, "{suite}");
    }
}
