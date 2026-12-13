//! Window-local review. Importing a PNG never writes to a portable baseline store.
use super::*;
use gpui_kit::{
    Image, ImageFormat, ObjectFit, StatefulInteractiveElement as _, StyledImage as _, img,
};
use image::RgbaImage;
use std::sync::Arc;

struct Frame {
    pixels: Arc<RgbaImage>,
    preview: Arc<Image>,
}

impl Frame {
    fn new(pixels: RgbaImage) -> anyhow::Result<Self> {
        let mut bytes = std::io::Cursor::new(Vec::new());
        pixels.write_to(&mut bytes, image::ImageFormat::Png)?;
        Ok(Self {
            pixels: Arc::new(pixels),
            preview: Arc::new(Image::from_bytes(ImageFormat::Png, bytes.into_inner())),
        })
    }
}

#[derive(Default)]
pub(super) struct Review {
    story: Option<EntityId>,
    expected: Option<Frame>,
    actual: Option<Frame>,
    diff: Option<Frame>,
    status: String,
    zoom: bool,
    busy: bool,
}

fn compare(expected: &RgbaImage, actual: &RgbaImage) -> anyhow::Result<(Option<Frame>, String)> {
    if expected.dimensions() != actual.dimensions() {
        return Ok((
            None,
            format!(
                "Size changed: {} × {} → {} × {}",
                expected.width(),
                expected.height(),
                actual.width(),
                actual.height()
            ),
        ));
    }
    let mut changed = 0usize;
    let diff = RgbaImage::from_fn(expected.width(), expected.height(), |x, y| {
        if expected.get_pixel(x, y) != actual.get_pixel(x, y) {
            changed += 1;
            image::Rgba([255, 48, 120, 255])
        } else {
            image::Rgba([96, 110, 130, 40])
        }
    });
    Ok((
        Some(Frame::new(diff)?),
        format!("{changed} of {} pixels changed", actual.len() / 4),
    ))
}

impl StoryWorkbench {
    fn review_frame(
        &mut self,
        expected: bool,
        file: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(owner) = self.active_story(cx) else {
            return;
        };
        let key = owner.entity_id();
        let source = if file {
            Some(cx.prompt_for_paths(gpui_kit::PathPromptOptions {
                files: true,
                directories: false,
                multiple: false,
                prompt: Some("Select PNG".into()),
            }))
        } else {
            None
        };
        let snapshot = crate::automation::story_snapshot_from_container(owner.read(cx), cx);
        self.review.busy = true;
        self.last_error = None;
        cx.notify();
        cx.spawn_in(window, async move |this, cx| {
            let result: anyhow::Result<Option<Frame>> = async {
                let pixels = if let Some(source) = source {
                    let Some(paths) = source.await?? else {
                        return Ok(None);
                    };
                    let Some(path) = paths.into_iter().next() else {
                        return Ok(None);
                    };
                    cx.background_executor()
                        .spawn(async move {
                            let dimensions = image::image_dimensions(&path)?;
                            anyhow::ensure!(
                                u64::from(dimensions.0) * u64::from(dimensions.1) <= 16_777_216,
                                "PNG too large for review"
                            );
                            let image = image::ImageReader::with_format(
                                std::io::BufReader::new(std::fs::File::open(path)?),
                                image::ImageFormat::Png,
                            )
                            .decode()?;
                            Ok::<_, anyhow::Error>(image.into_rgba8())
                        })
                        .await?
                } else {
                    let snapshot =
                        snapshot.ok_or_else(|| anyhow::anyhow!("Select a registered story"))?;
                    this.update_in(cx, |panel, window, cx| {
                        anyhow::ensure!(
                            panel.active_story(cx).is_some_and(|s| s.entity_id() == key),
                            "Story changed"
                        );
                        let frame = window.render_to_image().map_err(|_| {
                            anyhow::anyhow!(
                                "Window readback unavailable. Load a captured PNG instead."
                            )
                        })?;
                        let region =
                            crate::capture_region::capture_region_bounds(&snapshot.key, window, cx)
                                .ok_or_else(|| anyhow::anyhow!("Canvas not rendered"))?;
                        let bounds = owner
                            .read(cx)
                            .canvas_bounds()
                            .ok_or_else(|| anyhow::anyhow!("Canvas not ready"))?
                            .intersect(&region.viewport_bounds);
                        let (x, y, w, h) = crate::automation::capture::image_crop_rect(
                            bounds,
                            window.viewport_size(),
                            &frame,
                        )
                        .ok_or_else(|| anyhow::anyhow!("Canvas is outside the viewport"))?;
                        Ok::<_, anyhow::Error>(
                            image::imageops::crop_imm(&frame, x, y, w, h).to_image(),
                        )
                    })??
                };
                cx.background_executor()
                    .spawn(async move { Frame::new(pixels).map(Some) })
                    .await
            }
            .await;
            _ = this.update_in(cx, |this, _, cx| {
                if this.review.story != Some(key) {
                    return;
                }
                this.review.busy = false;
                match result {
                    Ok(Some(frame)) => {
                        if expected {
                            this.review.expected = Some(frame);
                        } else {
                            this.review.actual = Some(frame);
                        }
                        this.compare_frames(cx);
                    },
                    Err(err) => this.last_error = Some(err.to_string().into()),
                    Ok(None) => {},
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn compare_frames(&mut self, cx: &mut Context<Self>) {
        self.review.diff = None;
        self.review.status.clear();
        let (Some(expected), Some(actual)) = (&self.review.expected, &self.review.actual) else {
            return;
        };
        let key = self.review.story;
        let expected = expected.pixels.clone();
        let actual = actual.pixels.clone();
        self.review.busy = true;
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_executor()
                .spawn(async move { compare(&expected, &actual) })
                .await;
            _ = this.update(cx, |this, cx| {
                if key != this.review.story {
                    return;
                }
                this.review.busy = false;
                match result {
                    Ok((diff, status)) => {
                        this.review.diff = diff;
                        this.review.status = status;
                    },
                    Err(error) => this.last_error = Some(error.to_string().into()),
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(super) fn render_visual(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let story = self.active_story(cx).map(|s| s.entity_id());
        if self.review.story != story {
            self.review = Review {
                story,
                ..Default::default()
            };
        }
        let review = &self.review;
        let button = |id: &'static str, title: &'static str, expected, file| {
            Button::new(id)
                .small()
                .outline()
                .label(title)
                .disabled(review.busy || story.is_none())
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.review_frame(expected, file, window, cx)
                }))
        };
        let images = [
            ("Expected", &review.expected),
            ("Actual", &review.actual),
            ("Diff", &review.diff),
        ];
        let toolbar = h_flex()
            .flex_wrap()
            .gap_2()
            .child(button("review-baseline", "Set reference", true, false))
            .child(button("review-capture", "Capture current", false, false))
            .child(button(
                "review-expected-file",
                "Load expected PNG",
                true,
                true,
            ))
            .child(button("review-actual-file", "Load actual PNG", false, true))
            .child(
                Button::new("review-accept")
                    .small()
                    .ghost()
                    .label("Accept actual")
                    .disabled(review.actual.is_none() || review.busy)
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.review.expected = this.review.actual.take();
                        this.review.diff = None;
                        this.review.status = "Reference updated in this window".into();
                        cx.notify();
                    })),
            )
            .child(
                Button::new("review-zoom")
                    .small()
                    .ghost()
                    .label(if review.zoom { "Fit" } else { "2×" })
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.review.zoom = !this.review.zoom;
                        cx.notify();
                    })),
            );
        let message = if review.busy {
            "Processing…"
        } else if review.status.is_empty() {
            "Compare the visible canvas or load two PNGs. Acceptance applies to this session only."
        } else {
            &review.status
        };
        let stacked = self.layout != WorkbenchLayout::Wide || review.zoom;
        let previews = images.into_iter().filter_map(|(label, frame)| {
            let frame = frame.as_ref()?;
            let (width, height) = frame.pixels.dimensions();
            let preview = img(frame.preview.clone()).object_fit(ObjectFit::Contain);
            let preview = if review.zoom {
                preview.w(px(width as f32 * 2.)).h(px(height as f32 * 2.))
            } else {
                preview.w_full().h(px(144.))
            };
            Some(
                v_flex()
                    .gap_1()
                    .min_w_0()
                    .map(|column| {
                        if stacked {
                            column.w_full()
                        } else {
                            column.flex_1()
                        }
                    })
                    .child(
                        div()
                            .text_xs()
                            .child(format!("{label} · {width} × {height}")),
                    )
                    .child(
                        div()
                            .id(label)
                            .w_full()
                            .overflow_x_scroll()
                            .bg(cx.theme().muted)
                            .child(preview),
                    ),
            )
        });
        v_flex()
            .p_3()
            .gap_2()
            .text_sm()
            .child(toolbar)
            .child(
                div()
                    .text_xs()
                    .text_color(cx.theme().muted_foreground)
                    .child(message.to_owned()),
            )
            .child(
                h_flex()
                    .items_start()
                    .gap_3()
                    .when(stacked, |this| this.flex_col())
                    .children(previews),
            )
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn highlights_only_changed_pixels_including_alpha() {
        let a = RgbaImage::new(2, 1);
        let mut b = a.clone();
        b.get_pixel_mut(1, 0)[3] = 1;
        let (diff, status) = compare(&a, &b).unwrap();
        let diff = diff.unwrap();
        assert_eq!(status, "1 of 2 pixels changed");
        assert_ne!(diff.pixels.get_pixel(0, 0), diff.pixels.get_pixel(1, 0));
        assert!(compare(&a, &RgbaImage::new(1, 2)).unwrap().0.is_none());
    }
}
