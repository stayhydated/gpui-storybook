use super::*;
use crate::controls::ControlKind;
use gpui_kit::component::{Disableable as _, clipboard::Clipboard};

fn tool(id: &'static str, icon: IconName, title: &'static str) -> Button {
    Button::new(id)
        .ghost()
        .small()
        .icon(Icon::new(icon).size_4())
        .accessibility_label(title)
        .tooltip(title)
}

fn divider(cx: &App) -> impl IntoElement {
    div().w_px().h_5().mx_1().bg(cx.theme().border)
}

impl Gallery {
    pub(super) fn render_toolbar(
        &self,
        story: &Entity<StoryContainer>,
        width: Pixels,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let tools = if self.docs {
            Vec::new()
        } else {
            self.tools
                .iter()
                .map(|tool| tool(&self.workbench_state, window, cx))
                .collect::<Vec<_>>()
        };
        let story = story.read(cx);
        let state = self.workbench_state.read(cx);
        let presentation = state.presentation();
        let viewport = presentation.viewport;
        let compact = width < px(570.);
        let blue = super::accent(cx);
        let muted = cx.theme().muted_foreground;
        let mode = |docs: bool, name: &'static str, icon| {
            let id = if docs {
                "gallery-docs"
            } else {
                "gallery-canvas"
            };
            let active = self.docs == docs;
            let color = if active { blue } else { muted };
            div()
                .h_full()
                .flex()
                .items_center()
                .border_b_2()
                .border_color(color.opacity(if active { 1. } else { 0. }))
                .child(
                    Button::new(id)
                        .debug_selector(move || id.to_owned())
                        .small()
                        .ghost()
                        .icon(Icon::new(icon).size_4().text_color(color))
                        .accessibility_label(name)
                        .tooltip(name)
                        .when(!compact, |btn| btn.label(name))
                        .text_color(color)
                        .on_click(cx.listener(move |this, _, window, cx| {
                            this.docs = docs;
                            window.focus(&this.preview_focus, cx);
                            cx.notify();
                            window.refresh();
                        })),
                )
        };
        let viewport_state = self.workbench_state.clone();
        let background_state = self.workbench_state.clone();
        let workbench = self.workbench.clone();
        let guide = self.guides;
        let owner = cx.entity();
        let rotate = self.workbench_state.clone();
        let viewport_button = tool(
            "workbench-viewport",
            match viewport {
                StoryViewportPreset::Responsive => IconName::MonitorSmartphone,
                StoryViewportPreset::Mobile => IconName::Smartphone,
                StoryViewportPreset::Tablet => IconName::Tablet,
                StoryViewportPreset::Desktop => IconName::Monitor,
            },
            "Change viewport",
        )
        .debug_selector(|| "workbench-viewport".to_owned())
        .when(!compact, |btn| btn.label(viewport.label()))
        .dropdown_menu(move |menu, _, _| {
            let menu = StoryViewportPreset::ALL
                .into_iter()
                .fold(menu, |menu, preset| {
                    let state = viewport_state.clone();
                    let label = match preset.dimensions() {
                        Some((w, h)) => format!("{}  ·  {w} × {h}", preset.label()),
                        None => preset.label().to_owned(),
                    };
                    menu.item(
                        PopupMenuItem::new(label)
                            .checked(preset == viewport)
                            .on_click(move |_, _, cx| {
                                state.update(cx, |state, cx| state.set_viewport(preset, cx))
                            }),
                    )
                });
            let rotate = rotate.clone();
            menu.separator()
                .item(
                    PopupMenuItem::new("Rotate viewport").on_click(move |_, _, cx| {
                        let Some(story) = rotate.read(cx).active_story() else {
                            return;
                        };
                        if let Some(size) = story.read(cx).canvas_size() {
                            rotate.update(cx, |state, cx| {
                                state.resize_canvas(gpui_kit::size(size.height, size.width), cx)
                            });
                        }
                    }),
                )
        });

        let bar = h_flex()
            .track_focus(&self.toolbar_focus)
            .h(px(46.))
            .px_3()
            .gap_1()
            .flex_shrink_0()
            .border_b_1()
            .border_color(cx.theme().border)
            .overflow_hidden()
            .child(mode(false, "Canvas", IconName::AppWindow))
            .child(mode(true, "Docs", IconName::BookOpen))
            .when(!self.docs, |bar| {
                bar.child(divider(cx))
                    .child(
                        tool("gallery-remount", IconName::RotateCcw, "Remount story")
                            .disabled(!story.can_remount() || workbench.read(cx).is_running())
                            .on_click(move |_, window, cx| {
                                workbench
                                    .update(cx, |panel, cx| panel.reset_active_story(window, cx))
                            }),
                    )
                    .child(
                        tool(
                            "gallery-background",
                            IconName::PaintBucket,
                            "Canvas background",
                        )
                        .debug_selector(|| "gallery-background".to_owned())
                        .dropdown_menu(move |menu, _, _| {
                            StoryCanvasBackground::ALL
                                .into_iter()
                                .fold(menu, |menu, background| {
                                    let state = background_state.clone();
                                    menu.item(
                                        PopupMenuItem::new(background.label())
                                            .checked(background == presentation.background)
                                            .on_click(move |_, _, cx| {
                                                state.update(cx, |state, cx| {
                                                    state.set_background(background, cx)
                                                })
                                            }),
                                    )
                                })
                        }),
                    )
                    .child(divider(cx))
                    .child(viewport_button)
                    .child(
                        tool("gallery-fit", IconName::Scan, "Fit canvas to pane").on_click(
                            cx.listener(|this, _, _, cx| {
                                this.workbench_state
                                    .update(cx, |state, cx| state.fit_canvas(cx));
                            }),
                        ),
                    )
                    .child(
                        tool("gallery-guides", IconName::Grid3x3, "Canvas guides").dropdown_menu(
                            move |menu, _, _| {
                                super::guides::Guide::ALL.into_iter().fold(
                                    menu,
                                    |menu, (item, label)| {
                                        let owner = owner.clone();
                                        menu.item(
                                            PopupMenuItem::new(label)
                                                .checked(item == guide)
                                                .on_click(move |_, _, cx| {
                                                    owner.update(cx, |this, cx| {
                                                        this.guides = item;
                                                        cx.notify();
                                                    });
                                                }),
                                        )
                                    },
                                )
                            },
                        ),
                    )
                    .child(self.presets_button(cx))
                    .children(tools)
            })
            .child(div().flex_1())
            .when_some(story.story_key_label(), |bar, key| {
                bar.child(
                    Clipboard::new("gallery-copy-key")
                        .value(key.to_owned())
                        .tooltip("Copy story key"),
                )
            })
            .child(
                tool(
                    "gallery-focus",
                    if self.focus_mode {
                        IconName::Minimize
                    } else {
                        IconName::Maximize
                    },
                    if self.focus_mode {
                        "Exit focus mode"
                    } else {
                        "Enter focus mode"
                    },
                )
                .debug_selector(|| "gallery-focus".to_owned())
                .on_click(cx.listener(|this, _, window, cx| {
                    this.focus_mode = !this.focus_mode;
                    window.focus(&this.preview_focus, cx);
                    cx.notify();
                    window.refresh();
                })),
            );
        let dimensions = viewport.dimensions().or_else(|| {
            state.responsive_size().map(|s| {
                (
                    s.width.as_f32().round() as u32,
                    s.height.as_f32().round() as u32,
                )
            })
        });
        let variant = self.workbench.read(cx).variant_selector();
        v_flex()
            .flex_shrink_0()
            .bg(cx.theme().background)
            .child(bar)
            .when_some(self.preview_error.clone(), |this, message| {
                this.child(
                    h_flex()
                        .px_3()
                        .gap_2()
                        .child(
                            div()
                                .flex_1()
                                .text_xs()
                                .text_color(cx.theme().danger)
                                .child(message),
                        )
                        .child(
                            Button::new("dismiss-preview-error")
                                .ghost()
                                .small()
                                .label("Dismiss")
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.preview_error = None;
                                    cx.notify();
                                })),
                        ),
                )
            })
            .when(!self.docs || variant.is_some(), |this| {
                this.child(
                    h_flex()
                        .id("header")
                        .gap_2()
                        .h(px(42.))
                        .px_5()
                        .text_sm()
                        .border_b_1()
                        .border_color(cx.theme().border)
                        .when_some(
                            story.section.clone().filter(|_| !compact),
                            |this, section| {
                                this.child(
                                    Icon::new(IconName::Grid2x2).size(px(15.)).text_color(blue),
                                )
                                .child(div().truncate().text_color(muted).child(section))
                                .child(Icon::new(IconName::ChevronRight).size_3().text_color(muted))
                            },
                        )
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .truncate()
                                .font_semibold()
                                .child(story.display_title(cx)),
                        )
                        .when_some(variant, |this, selector| {
                            this.when(!compact, |this| {
                                this.child(div().text_xs().text_color(muted).child("Variant"))
                            })
                            .child(div().w(px(150.)).child(selector))
                        })
                        .when_some(dimensions.filter(|_| !self.docs), |this, (w, h)| {
                            this.child(
                                div()
                                    .text_xs()
                                    .text_color(muted)
                                    .child(format!("{w} × {h}")),
                            )
                        }),
                )
            })
            .into_any_element()
    }

    pub(super) fn render_docs(story: &StoryContainer, cx: &App) -> AnyElement {
        let muted = cx.theme().muted_foreground;
        let docs = story.rustdoc();
        let description = story.display_description(cx);
        let target = story.control_target();
        let controls = target.as_ref().map(|t| t.specs()).unwrap_or_default();
        let heading = |text: &'static str| div().mt_4().font_semibold().text_lg().child(text);
        let row = |title: String, detail: String| {
            v_flex()
                .gap_1()
                .py_3()
                .border_t_1()
                .border_color(cx.theme().border)
                .child(div().font_medium().child(title))
                .when(!detail.is_empty(), |this| {
                    this.child(div().text_color(muted).child(detail))
                })
        };
        div()
            .size_full()
            .overflow_y_scrollbar()
            .child(
                v_flex()
                    .mx_auto()
                    .w_full()
                    .max_w(px(840.))
                    .p_8()
                    .gap_3()
                    .text_sm()
                    .when_some(story.section.clone(), |this, section| {
                        this.child(
                            div()
                                .text_color(super::accent(cx))
                                .font_medium()
                                .child(section),
                        )
                    })
                    .child(div().text_3xl().font_bold().child(story.display_title(cx)))
                    .child(h_flex().gap_2().flex_wrap().children(
                        story.gallery_tags().into_iter().map(|tag| {
                            div()
                                .text_xs()
                                .rounded_md()
                                .px_2()
                                .py_1()
                                .bg(cx.theme().muted)
                                .child(format!("#{tag}"))
                        }),
                    ))
                    .when(!description.is_empty(), |this| {
                        this.child(
                            div()
                                .text_base()
                                .text_color(muted)
                                .child(description.clone()),
                        )
                    })
                    .when(!docs.is_empty() && docs != description, |this| {
                        this.child(docs.to_owned())
                    })
                    .when_some(story.source_preview(), |this, code| {
                        this.child(heading("Example")).child(
                            h_flex()
                                .p_3()
                                .rounded_md()
                                .bg(cx.theme().muted)
                                .gap_2()
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .font_family(cx.theme().mono_font_family.clone())
                                        .child(super::source::highlight(code.clone(), cx)),
                                )
                                .child(
                                    Clipboard::new("copy-example")
                                        .value(code)
                                        .tooltip("Copy example"),
                                ),
                        )
                    })
                    .when(!controls.is_empty(), |this| {
                        this.child(heading("Controls")).child(v_flex().children(
                            controls.iter().map(|spec| {
                                let editor = match &spec.kind {
                                    ControlKind::Checkbox => "Checkbox",
                                    ControlKind::Number => "Number",
                                    ControlKind::Range => "Range",
                                    ControlKind::Text => "Text",
                                    ControlKind::ColorPicker => "Color picker",
                                    ControlKind::Select => "Select",
                                    ControlKind::Custom(name) => name,
                                };
                                row(
                                    format!("{}  ·  {editor}", spec.label),
                                    spec.description.clone(),
                                )
                            }),
                        ))
                    })
                    .when(!story.scenarios().is_empty(), |this| {
                        this.child(heading("Scenarios")).child(v_flex().children(
                            story.scenarios().iter().map(|scenario| {
                                row(scenario.title.clone(), scenario.description.clone())
                            }),
                        ))
                    })
                    .when_some(story.source_file_label(), |this, path| {
                        this.child(heading("Source"))
                            .child(div().text_color(muted).child(format!(
                                "{}:{}",
                                path,
                                story.source_line().unwrap_or_default()
                            )))
                    }),
            )
            .into_any_element()
    }
}
