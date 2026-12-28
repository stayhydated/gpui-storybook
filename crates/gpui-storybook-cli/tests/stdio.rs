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

fn scenario_result(story: &str, scenario: &str) -> Value {
    json!({
        "story_key": story, "scenario_key": scenario, "duration_ms": 0,
        "steps_dispatched": 0, "error": null
    })
}

fn assert_suite_exit(args: &[&str], suite: Value, success: bool) {
    let output = cli()
        .env("STORYBOOK_FIXTURE_RESULT", suite.to_string())
        .args(args)
        .output()
        .expect("launch CLI");
    let report: Value = serde_json::from_slice(&output.stdout).expect("CLI report");
    assert_eq!(report, suite);
    assert_eq!(output.status.success(), success, "{args:?} {suite}");
}

#[test]
fn test_command_requires_a_nonempty_successful_suite_and_prints_the_report() {
    let case = scenario_result("Button", "focus");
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
        assert_suite_exit(&["test"], suite, success);
    }
}

#[test]
fn test_command_requires_explicit_success_and_unsigned_metrics() {
    let reject = |case: Value| {
        assert_suite_exit(
            &["test"],
            json!({"passed": 1, "failed": 0, "results": [case]}),
            false,
        );
    };
    for field in [
        "story_key",
        "scenario_key",
        "error",
        "duration_ms",
        "steps_dispatched",
    ] {
        let mut case = scenario_result("Button", "focus");
        case.as_object_mut().unwrap().remove(field);
        reject(case);
    }
    for field in ["duration_ms", "steps_dispatched"] {
        for invalid in [json!(-1), json!(1.5), json!("0"), Value::Null] {
            let mut case = scenario_result("Button", "focus");
            case[field] = invalid;
            reject(case);
        }
    }
}

#[test]
fn test_command_requires_unique_scenarios_within_selected_stories() {
    let button = scenario_result("Button", "focus");
    let click = scenario_result("Button", "click");
    let table = scenario_result("Table", "focus");
    let mut repeated = button.clone();
    repeated["duration_ms"] = json!(2);
    let selected: &[&str] = &["test", "Button"];
    for (args, results, success) in [
        (selected, vec![&table], false),
        (selected, vec![&button, &table], false),
        (selected, vec![&button, &repeated], false),
        (selected, vec![&button, &click], true),
        (&["test"], vec![&button, &button], false),
        (&["test"], vec![&button, &table], true),
        (&["test", "Button", "Table"], vec![&button, &table], true),
        // A selected root can have no declared scenarios.
        (&["test", "Button", "Table"], vec![&button], true),
    ] {
        assert_suite_exit(
            args,
            json!({"passed": results.len(), "failed": 0, "results": results}),
            success,
        );
    }
}

#[test]
fn raw_suite_calls_keep_generic_exit_checks() {
    let args = &["call", "run_suite"];
    assert_suite_exit(args, json!({"passed": 0, "failed": 0, "results": []}), true);
    assert_suite_exit(args, json!({"failed": 1}), false);
}
