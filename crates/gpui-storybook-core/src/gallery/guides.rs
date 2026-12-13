use super::*;
use gpui_kit::{BorderStyle, Bounds, canvas, fill, outline, point, size};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Guide {
    Off,
    Grid,
    Outline,
    Measure,
}

impl Guide {
    pub(super) const ALL: [(Self, &'static str); 4] = [
        (Self::Off, "Off"),
        (Self::Grid, "8 px grid"),
        (Self::Outline, "Outline elements"),
        (Self::Measure, "Measure on hover"),
    ];
}

// Paint last, without adding a hitbox. The driver provides widget-level
// geometry; registered section bounds are available even without observation.
pub(super) fn overlay(story: Entity<StoryContainer>, guide: Guide) -> impl IntoElement {
    canvas(
        |_, _, _| (),
        move |pane, _, window, cx| {
            let Some(key) = story.read(cx).story_key_label() else {
                return;
            };
            let Some(root) = crate::capture_region::capture_region_bounds(key, window, cx) else {
                return;
            };
            let canvas_bounds = story.read(cx).canvas_bounds().unwrap_or(root.bounds);
            let area = pane.intersect(&canvas_bounds);
            let blue = super::accent(cx);
            if guide == Guide::Grid {
                let mut x = area.left();
                while x < area.right() {
                    window.paint_quad(fill(
                        Bounds::new(point(x, area.top()), size(px(1.), area.size.height)),
                        blue.opacity(0.17),
                    ));
                    x += px(8.);
                }
                let mut y = area.top();
                while y < area.bottom() {
                    window.paint_quad(fill(
                        Bounds::new(point(area.left(), y), size(area.size.width, px(1.))),
                        blue.opacity(0.17),
                    ));
                    y += px(8.);
                }
                return;
            }
            let mut regions = vec![canvas_bounds];
            regions.extend(
                crate::capture_region::rendered_sections(key, window, cx)
                    .iter()
                    .filter_map(|route| {
                        crate::capture_region::capture_region_bounds(route, window, cx)
                            .map(|region| region.bounds)
                    }),
            );
            #[cfg(feature = "driver")]
            regions.extend(
                gpui_kit::base::test_support::snapshots(window)
                    .iter()
                    .filter(|item| {
                        item.visible()
                            && item
                                .path()
                                .iter()
                                .any(|id| id.to_string() == "story-content-scroll-region")
                    })
                    .map(|item| item.bounds()),
            );
            if guide == Guide::Outline {
                for bounds in regions {
                    if bounds.intersects(&area) {
                        window.paint_quad(outline(
                            bounds.intersect(&area),
                            blue.opacity(0.75),
                            BorderStyle::Solid,
                        ));
                    }
                }
                return;
            }
            let mouse = window.mouse_position();
            if !area.contains(&mouse) {
                return;
            }
            let Some(bounds) = regions
                .into_iter()
                .filter(|b| b.contains(&mouse))
                .min_by_key(|b| (b.size.width.as_f32() * b.size.height.as_f32()) as u64)
            else {
                return;
            };
            window.paint_quad(fill(bounds.intersect(&area), blue.opacity(0.13)));
            window.paint_quad(outline(bounds.intersect(&area), blue, BorderStyle::Solid));
            let offset = bounds.origin - canvas_bounds.origin;
            let label: SharedString = format!(
                "{:.0} × {:.0} px   ·   x {:.0}  y {:.0}",
                bounds.size.width.as_f32(),
                bounds.size.height.as_f32(),
                offset.x.as_f32(),
                offset.y.as_f32()
            )
            .into();
            let mut run = window.text_style().to_run(label.len());
            run.color = gpui_kit::white();
            let line = window
                .text_system()
                .shape_line(label, px(12.), &[run], None);
            let origin = point(
                bounds
                    .left()
                    .min(area.right() - line.width - px(14.))
                    .max(area.left()),
                (bounds.top() - px(26.)).max(area.top()),
            );
            window.paint_quad(fill(
                Bounds::new(origin, size(line.width + px(14.), px(24.))),
                rgb(0x075eaa),
            ));
            _ = line.paint(
                origin + point(px(7.), px(0.)),
                px(24.),
                gpui_kit::TextAlign::Left,
                None,
                window,
                cx,
            );
        },
    )
    .absolute()
    .inset_0()
}
