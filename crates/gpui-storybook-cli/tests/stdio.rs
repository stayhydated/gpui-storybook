#![cfg(unix)]

use serde_json::Value;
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
