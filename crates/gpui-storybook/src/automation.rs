use super::*;

pub(super) fn install_live_automation(cx: &mut ::gpui_kit::App) {
    if gpui_storybook_core::automation::default_storybook_automation(cx).is_none() {
        #[cfg(all(
            feature = "video",
            any(target_os = "linux", target_os = "macos", windows)
        ))]
        let automation = StorybookAutomation::with_recorder(|request| {
            let config = gpui_storybook_test::RunnerConfig::default()
                .asset_source(std::sync::Arc::new(Assets));
            gpui_storybook_test::HeadlessStoryRunner::new(config)
                .record_scenario(request)
                .map_err(|error| StorybookAutomationError::CaptureUnavailable {
                    message: error.to_string(),
                })
        });
        #[cfg(not(all(
            feature = "video",
            any(target_os = "linux", target_os = "macos", windows)
        )))]
        let automation = StorybookAutomation::new();
        gpui_storybook_core::automation::set_default_storybook_automation(cx, automation);
    }
}

/// Returns the read-only saved and resolved preference snapshot after
/// initialization has begun.
///
/// The snapshot reports `Loading` until the readiness task completes. It stays
/// available in `Error` state when storage fails and fallback presentation is
/// active.
pub fn try_preference_state(cx: &::gpui_kit::App) -> Option<&PreferenceState> {
    gpui_storybook_core::preferences::try_state(cx)
}

#[cfg(feature = "mcp")]
pub(super) fn start_mcp_automation(cx: &mut ::gpui_kit::App) {
    let automation = gpui_storybook_core::automation::default_storybook_automation(cx)
        .expect("gpui-storybook init should install live automation before MCP startup");

    // A one-shot launch owns the process until its file is written. In
    // particular, closed stdin must not race startup capture in CI.
    let one_shot = gpui_storybook_mcp::capture::CaptureEnv::frame_capture().is_capture_requested();
    if !one_shot && gpui_storybook_mcp::stdio_requested() {
        match gpui_storybook_mcp::start_stdio(automation.clone()) {
            Ok(completion) => {
                cx.spawn(async move |cx| {
                    let exit_code = match completion.await {
                        Ok(()) => 0,
                        Err(error) => {
                            eprintln!("gpui-storybook MCP stdio server failed: {error}");
                            1
                        },
                    };
                    cx.update(move |_cx| {
                        // A stdio session owns this process. Exit directly after
                        // transport completion so native window and renderer
                        // teardown cannot race the headless compositor cleanup.
                        exit_after_automation(exit_code);
                    });
                })
                .detach();
            },
            Err(error) => {
                eprintln!("failed to start gpui-storybook MCP stdio server: {error}");
                exit_after_automation(1);
            },
        }
    }

    if let Some(job) = gpui_storybook_mcp::capture_job_from_env(automation) {
        let task = Tokio::spawn(cx, job);
        cx.spawn(async move |_| {
            match task.await {
                Ok(Ok(())) => return,
                Ok(Err(error)) => eprintln!("storybook startup failed: {error}"),
                Err(error) => eprintln!("storybook startup task failed: {error}"),
            }
            if one_shot {
                exit_after_automation(1);
            }
        })
        .detach();
    }
}

#[cfg(all(feature = "mcp", unix))]
fn exit_after_automation(exit_code: i32) -> ! {
    // SAFETY: the transport or startup job has completed and the automation session owns
    // this process. `_exit` avoids native platform and thread-local teardown.
    unsafe { libc::_exit(exit_code) }
}

#[cfg(all(feature = "mcp", windows))]
fn exit_after_automation(exit_code: i32) -> ! {
    std::process::exit(exit_code)
}
