use super::*;
use crate::automation::StoryInteractionRequest;

/// Snapshot the failed fixture before a suite can replace it. Never redispatch.
pub(super) fn save(
    id: u64,
    story: &StorySnapshot,
    request: &StoryInteractionRequest,
    error: &StorybookAutomationError,
    owner: &StoryContainer,
    window: &mut Window,
    cx: &App,
) {
    #[cfg(not(target_family = "wasm"))]
    if let Some(root) = std::env::var_os("GPUI_STORYBOOK_ARTIFACTS") {
        let write = || -> anyhow::Result<()> {
            let dir =
                std::path::PathBuf::from(root).join(format!("failure-{}-{id}", std::process::id()));
            std::fs::create_dir_all(dir.parent().unwrap())?;
            std::fs::create_dir(&dir)?;
            let controls = owner
                .control_target()
                .map(|t| t.snapshots(cx))
                .transpose()
                .ok()
                .flatten();
            let bounds = owner
                .canvas_size()
                .map(|s| [s.width.as_f32(), s.height.as_f32()]);
            #[cfg(feature = "capture")]
            let screenshot = window
                .render_to_image()
                .and_then(|image| {
                    let frame = crate::automation::capture::crop_story_capture_image(
                        image, story, window, cx,
                    )?;
                    frame.save(dir.join("failure.png"))?;
                    Ok(())
                })
                .err()
                .map(|err| err.to_string());
            #[cfg(not(feature = "capture"))]
            let screenshot = Some("capture feature disabled");
            let snapshot = serde_json::json!({"story":story,"request":request,"error":error,"controls":controls,
                "presentation":owner.presentation(),"canvas":bounds,"inspection":super::inspection::inspect(owner,window,cx),
                "screenshot_error":screenshot});
            std::fs::write(
                dir.join("failure.json"),
                serde_json::to_vec_pretty(&snapshot)?,
            )?;
            Ok(())
        };
        if let Err(err) = write() {
            tracing::warn!(%err,"Could not write failure bundle");
        }
    }
    #[cfg(target_family = "wasm")]
    let _ = (id, story, request, error, owner, window, cx);
}
