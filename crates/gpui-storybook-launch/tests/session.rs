//! Exercises launcher argument validation and private Wayland sessions.

use std::{
    fs,
    io::Write as _,
    path::Path,
    process::{Command, Stdio},
};

#[test]
fn missing_or_empty_child_is_rejected_before_starting_fakeland() {
    for args in [&["--"][..], &["--", "", "--help"]] {
        let output = Command::new(env!("CARGO_BIN_EXE_gpui-storybook-launch"))
            .args(["--fakeland", "/does/not/exist"])
            .args(args)
            .output()
            .expect("start launcher");
        assert_eq!(output.status.code(), Some(1));
        assert_eq!(
            output.stderr,
            b"gpui-storybook-launch: missing child command after `--`\n"
        );
    }
}

#[test]
#[ignore = "requires fakeland and wayland-info"]
fn child_uses_private_display_and_retains_stdio_and_exit_status() {
    let fixture = tempfile::tempdir().expect("create fixture directory");
    let runtime_record = fixture.path().join("runtime");
    let mut child = Command::new(env!("CARGO_BIN_EXE_gpui-storybook-launch"))
        .args([
            "--",
            "sh",
            "-ec",
            r#"
            test "$1" = --help
            test -z "${DISPLAY+x}${WAYLAND_SOCKET+x}${ZED_HEADLESS+x}"
            test -S "$XDG_RUNTIME_DIR/$WAYLAND_DISPLAY"
            test -S "$FAKELAND_SOCKET"
            wayland-info > /dev/null
            printf '%s' "$XDG_RUNTIME_DIR" > "$2"
            cat
            exit 23
        "#,
            "probe",
            "--help",
        ])
        .arg(&runtime_record)
        .env("DISPLAY", ":999")
        .env("WAYLAND_DISPLAY", "invalid")
        .env("FAKELAND_SOCKET", "/invalid/fakeland.sock")
        .env("WAYLAND_SOCKET", "999")
        .env("ZED_HEADLESS", "1")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .expect("start launcher");
    child
        .stdin
        .take()
        .expect("child stdin")
        .write_all(b"stdio probe\n")
        .expect("write probe");
    let output = child.wait_with_output().expect("wait for launcher");
    assert_eq!(output.status.code(), Some(23));
    assert_eq!(output.stdout, b"stdio probe\n");
    let runtime = fs::read_to_string(runtime_record).expect("child recorded private directory");
    assert!(
        !Path::new(&runtime).exists(),
        "private runtime still exists"
    );
}
