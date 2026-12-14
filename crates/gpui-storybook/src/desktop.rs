use crate::Assets;
use gpui_kit::App;

/// Launch the standard desktop application with Storybook assets.
///
/// Linux MCP stdio and startup PNG jobs use an offscreen gallery when no
/// Wayland display or socket is provided. This branch supports native Wayland
/// readback, so a connected Wayland session defaults to a real window. Set
/// `GPUI_STORYBOOK_HEADLESS=1` for offscreen rendering or `0` for native
/// automation on any desktop. Interactive launches always use the native app.
pub fn run_storybook(launch: impl FnOnce(&mut App) + 'static) {
    #[cfg(feature = "mcp")]
    if (gpui_storybook_mcp::stdio_requested() || gpui_storybook_mcp::startup_png_requested())
        && std::env::var("GPUI_STORYBOOK_HEADLESS")
            .map_or_else(|_| default_to_offscreen(), |mode| mode == "1")
    {
        run_offscreen(launch);
        return;
    }
    gpui_kit::application().with_assets(Assets).run(launch);
}

#[cfg(feature = "mcp")]
fn default_to_offscreen() -> bool {
    cfg!(target_os = "linux")
        && !["WAYLAND_DISPLAY", "WAYLAND_SOCKET"]
            .into_iter()
            .any(|name| std::env::var_os(name).is_some_and(|value| !value.is_empty()))
}

#[cfg(feature = "mcp")]
fn run_offscreen(launch: impl FnOnce(&mut App)) {
    use gpui_kit::test::TestWindowExt as _;
    use std::time::{Duration, Instant};

    let mut context = gpui_storybook_test::RunnerConfig::default()
        .asset_source(std::sync::Arc::new(Assets))
        .headless_context();
    context.update(launch);
    let start = Instant::now();
    let mut previous = start;
    let mut opened = false;
    // The offscreen platform has neither a compositor nor a display link.
    // Drive the same gallery, frame callbacks and controller for the entire
    // session. Transport EOF and one-shot capture completion own process exit.
    loop {
        let now = Instant::now();
        context.advance_clock(now - previous);
        previous = now;
        context.run_until_parked();
        let windows = context.update(|cx| cx.windows());
        if windows.is_empty() {
            if opened {
                return;
            }
            if start.elapsed() >= Duration::from_secs(30) {
                eprintln!("Storybook did not open an offscreen window within 30 seconds");
                std::process::exit(1);
            }
        }
        for handle in windows {
            opened = true;
            let resize = context.update_window(handle, |_, window, cx| {
                if window.simulate_next_frame(cx) != 0 {
                    window.render_frame(cx);
                }
                (window.bounds().size != window.viewport_size()).then(|| window.scale_factor())
            });
            if let Ok(Some(scale)) = resize {
                // TestWindow::resize updates bounds but waits for the host to
                // deliver the configure callback outside the App borrow.
                context.simulate_window_scale_factor_change(handle, scale);
            }
        }
        std::thread::sleep(Duration::from_secs_f64(1.0 / 60.0).saturating_sub(now.elapsed()));
    }
}
