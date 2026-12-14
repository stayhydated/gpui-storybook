//! Real stdio transport, live story state, resizing and renderer readback.
#![cfg(feature = "mcp")]

use serde_json::{Value, json};
use std::{
    io::{BufRead as _, BufReader, Write as _},
    process::{Child, Command, Stdio},
    sync::mpsc,
    time::Duration,
};

struct Session(Child);

impl Session {
    fn output(&mut self) -> mpsc::Receiver<String> {
        let stdout = self.0.stdout.take().unwrap();
        let (tx, rx) = mpsc::channel();
        std::thread::spawn(move || {
            for line in BufReader::new(stdout).lines() {
                if tx.send(line.unwrap()).is_err() {
                    break;
                }
            }
        });
        rx
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn example() -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_gpui-storybook-example-story"));
    for key in [
        "GPUI_KIT_DRIVER",
        "FRAME_CAPTURE_ROUTE",
        "FRAME_CAPTURE_PATH",
        "FRAME_CAPTURE_FRAME",
        "FRAME_CAPTURE_WIDTH",
        "FRAME_CAPTURE_HEIGHT",
        "WGPU_CAPTURE_ROUTE",
        "WGPU_CAPTURE_PATH",
        "WGPU_CAPTURE_FRAME",
        "WGPU_CAPTURE_WIDTH",
        "WGPU_CAPTURE_HEIGHT",
    ] {
        command.env_remove(key);
    }
    command
        .env("GPUI_STORYBOOK_MCP_STDIO", "1")
        .env("GPUI_STORYBOOK_MCP_ALLOW_INTERACTION", "1")
        .env("GPUI_STORYBOOK_HEADLESS", "1")
        .env("RUST_LOG", "error");
    command
}

#[test]
fn startup_png_owns_the_process_even_when_stdio_is_closed() {
    verify_startup_png("FRAME_CAPTURE", 1440, 900);
}

#[test]
fn legacy_startup_png_still_runs_in_the_live_gallery() {
    verify_startup_png("WGPU_CAPTURE", 801, 601);
}

fn verify_startup_png(prefix: &str, width: u32, height: u32) {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("desktop.png");
    let mut command = example();
    #[cfg(target_os = "linux")]
    command
        .env_remove("GPUI_STORYBOOK_HEADLESS")
        .env_remove("DISPLAY")
        .env_remove("WAYLAND_DISPLAY")
        .env_remove("WAYLAND_SOCKET");
    let mut session = Session(
        command
            .env(
                format!("{prefix}_ROUTE"),
                "gpui-storybook-example-story-ButtonStory",
            )
            .env(format!("{prefix}_PATH"), &path)
            .env(format!("{prefix}_WIDTH"), width.to_string())
            .env(format!("{prefix}_HEIGHT"), height.to_string())
            .env(format!("{prefix}_FRAME"), "3")
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap(),
    );
    assert!(matches!(
        session.output().recv_timeout(Duration::from_secs(45)),
        Err(mpsc::RecvTimeoutError::Disconnected)
    ));
    assert!(session.0.wait().unwrap().success());
    let image = image::open(path).unwrap().into_rgba8();
    assert_eq!(image.dimensions(), (width, height));
    assert!(image.pixels().any(|pixel| pixel != image.get_pixel(0, 0)));
}

fn exercise_session(headless: bool, record: bool) {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("live.png");
    let mut session = Session(
        example()
            .env("GPUI_STORYBOOK_HEADLESS", if headless { "1" } else { "0" })
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap(),
    );
    let mut stdin = session.0.stdin.take().unwrap();
    let rx = session.output();
    let mut id = 0;
    let mut send = |method: &str, params: Value| {
        let mut message = json!({"jsonrpc":"2.0", "method":method, "params":params});
        let notification = method.starts_with("notifications/");
        if !notification {
            id += 1;
            message["id"] = json!(id);
        }
        writeln!(stdin, "{message}").unwrap();
        if notification {
            return Value::Null;
        }
        loop {
            let line = rx
                .recv_timeout(Duration::from_secs(45))
                .expect("MCP response");
            let reply: Value = serde_json::from_str(&line).expect("stdout must contain JSON Lines");
            if reply.get("id").is_none() {
                continue;
            }
            assert_eq!(reply["id"], id);
            assert!(reply.get("error").is_none(), "{reply}");
            assert_ne!(reply["result"]["isError"], true, "{reply}");
            return reply["result"].clone();
        }
    };
    send(
        "initialize",
        json!({
            "protocolVersion":"2026-07-28", "capabilities":{},
            "clientInfo":{"name":"storybook-test","version":"1"}
        }),
    );
    send("notifications/initialized", json!({}));
    let mut call = |name: &str, arguments: Value| {
        send("tools/call", json!({"name":name,"arguments":arguments}))["structuredContent"].clone()
    };
    let button = "gpui-storybook-example-story-ButtonStory";
    let section = format!("{button}/normal-button");
    let docs = call(
        "storybook_read_docs",
        json!({
            "tag":"input","query":"Button",
            "changed_files":["examples/story/src/stories/button_story/variants.rs"]
        }),
    );
    assert_eq!(docs["stories"].as_array().unwrap().len(), 1);
    let doc = &docs["stories"][0];
    assert_eq!(doc["story"]["key"], button);
    assert!(
        doc["rustdoc"]
            .as_str()
            .unwrap()
            .contains("Compare button styles")
    );
    assert_eq!(doc["controls"].as_array().unwrap().len(), 6);
    let inspection = call("storybook_inspect_story", json!({}));
    assert!(
        inspection["sections"]
            .as_array()
            .unwrap()
            .contains(&json!(section))
    );
    #[cfg(feature = "driver")]
    assert!(inspection["observed_elements"].as_u64().unwrap() > 0);
    let sized = call(
        "storybook_run_steps",
        json!({
            "story_key":button, "width":1200, "height":850,
            "steps":[{"type":"wait_frames","count":3}], "capture":{"output_path":path}
        }),
    );
    assert_eq!(sized["capture"]["pixel_width"], 1200);
    assert_eq!(image::image_dimensions(&path).unwrap(), (1200, 850));
    let opened = call("storybook_open_story", json!({"story_key":section}));
    let current = call("storybook_current_story", json!({}));
    assert_eq!(current, opened);
    let cropped = call(
        "storybook_capture_current_story",
        json!({"width":1200,"height":850,"output_path":path}),
    );
    assert_eq!(cropped["story"]["capture_route_id"], section);
    let (w, h) = image::image_dimensions(&path).unwrap();
    assert!(w > 0 && w < 1200 && h > 0 && h < 850);
    let key = "gpui-storybook-example-story-InteractionStory";
    call("storybook_open_story", json!({"story_key":key}));
    let targets = call("storybook_list_interaction_targets", json!({}));
    assert_eq!(targets["targets"][0]["key"], "pointer-target");
    #[cfg(feature = "driver")]
    assert_eq!(targets["targets"][0]["observed"]["visible"], true);
    call(
        "storybook_click_target",
        json!({"target_key":"pointer-target"}),
    );
    let capture = call(
        "storybook_capture_current_story",
        json!({
            "output_path":path,"width":801,"height":601
        }),
    );
    assert_eq!(capture["story"]["key"], key);
    let image = image::open(path).unwrap().into_rgba8();
    assert_eq!(image.dimensions(), (801, 601));
    assert!(image.pixels().any(|pixel| pixel != image.get_pixel(0, 0)));
    if record {
        // The recorded fixture starts from zero, distinct from the live two-click state.
        call(
            "storybook_click_target",
            json!({"target_key":"pointer-target"}),
        );
        let movie = directory.path().join("mobile.mp4");
        let report = call(
            "storybook_record_scenario",
            json!({
                "story_key": key, "scenario_key": "mobile-click", "fps": 30,
                "frames": 12, "output_path": movie,
            }),
        );
        let width = report["pixel_width"].as_u64().unwrap();
        let height = report["pixel_height"].as_u64().unwrap();
        assert_eq!(width * 844, height * 390);
        let bytes = std::fs::read(movie).unwrap();
        assert_eq!(&bytes[4..8], b"ftyp");
    }
    let state = call("storybook_read_value", json!({"value_key":"fixture-state"}));
    let expected = if record { 2 } else { 1 };
    assert_eq!(state["semantic_value"]["value"]["clicks"], expected);
    let audit = call("storybook_inspect_story", json!({}));
    assert_eq!(
        audit["events"][expected - 1]["arguments"]["clicks"],
        expected
    );
    assert_eq!(state["semantic_value"]["value"]["input"], "");
    if !record {
        let suite = call("storybook_run_suite", json!({}));
        assert_eq!(suite["failed"], 0, "{suite}");
        assert_eq!(suite["passed"], 4);
    }
    drop(stdin);
    assert!(matches!(
        rx.recv_timeout(Duration::from_secs(10)),
        Err(mpsc::RecvTimeoutError::Disconnected)
    ));
    assert!(session.0.wait().unwrap().success());
}

#[test]
fn offscreen_gallery() {
    exercise_session(true, false);
}

#[cfg(feature = "video")]
#[test]
#[ignore = "requires ffmpeg with libx264"]
fn record_scenario_preserves_live_gallery_state() {
    exercise_session(true, true);
}

#[cfg(any(windows, target_os = "macos"))]
#[test]
#[ignore = "requires an interactive desktop with native window readback"]
fn native_gallery() {
    exercise_session(false, false);
}
