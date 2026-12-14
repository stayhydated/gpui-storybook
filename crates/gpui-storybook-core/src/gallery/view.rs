use super::*;

impl Gallery {
    pub fn view(
        initial_stories: Vec<Entity<StoryContainer>>,
        init_story_name: Option<&str>,
        window: &mut Window,
        cx: &mut App,
    ) -> Entity<Self> {
        let automation = default_storybook_automation(cx);
        cx.new(|cx| Self::new(initial_stories, init_story_name, automation, window, cx))
    }

    pub fn view_with_automation(
        initial_stories: Vec<Entity<StoryContainer>>,
        init_story_name: Option<&str>,
        automation: SharedStorybookAutomation,
        window: &mut Window,
        cx: &mut App,
    ) -> Entity<Self> {
        cx.new(|cx| {
            Self::new(
                initial_stories,
                init_story_name,
                Some(automation),
                window,
                cx,
            )
        })
    }

    fn preview(&self, width: Pixels, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let active = self.workbench_state.read(cx).active_story();
        let Some(story) = active else {
            let searching = !self.stories.is_empty();
            return v_flex()
                .track_focus(&self.preview_focus)
                .size_full()
                .items_center()
                .justify_center()
                .gap_3()
                .debug_selector(|| "gallery-main-content".to_owned())
                .child(
                    Icon::new(IconName::SearchX)
                        .size_8()
                        .text_color(cx.theme().muted_foreground),
                )
                .child(div().font_semibold().child(if searching {
                    "No matching stories"
                } else {
                    "No registered stories"
                }))
                .when(searching, |this| {
                    this.child(
                        Button::new("clear-story-filter")
                            .outline()
                            .small()
                            .label("Clear search")
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.search_input
                                    .update(cx, |input, cx| input.replace_all("", window, cx));
                            })),
                    )
                })
                .into_any_element();
        };
        let header = self.render_toolbar(&story, width, window, cx);
        let content = if self.docs {
            Self::render_docs(story.read(cx), cx)
        } else {
            div()
                .id("story")
                .size_full()
                .relative()
                .overflow_hidden()
                .bg(super::surface(cx))
                .when(self.workbench.read(cx).recording(), |this| {
                    let down = self.workbench.clone();
                    let up = down.clone();
                    let keys = down.clone();
                    let scroll = down.clone();
                    this.capture_any_mouse_down(move |e, w, cx| {
                        down.update(cx, |p, cx| p.record_down(e, w, cx))
                    })
                    .capture_any_mouse_up(move |e, w, cx| {
                        up.update(cx, |p, cx| p.record_up(e, w, cx))
                    })
                    .capture_key_down(move |e, w, cx| {
                        keys.update(cx, |p, cx| p.record_key(e, w, cx))
                    })
                    .on_scroll(move |e, w, cx| scroll.update(cx, |p, cx| p.record_scroll(e, w, cx)))
                })
                .child(story.clone())
                .when(self.guides != super::guides::Guide::Off, |this| {
                    this.on_mouse_move(cx.listener(|_, _, _, cx| cx.notify()))
                        .child(super::guides::overlay(story, self.guides))
                })
                .into_any_element()
        };
        v_flex()
            .size_full()
            .min_w_0()
            .min_h_0()
            .overflow_hidden()
            .track_focus(&self.preview_focus)
            .key_context("StoryPreview")
            .debug_selector(|| "gallery-main-content".to_owned())
            .child(header)
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .min_h_0()
                    .overflow_hidden()
                    .child(content),
            )
            .into_any_element()
    }
}

impl Render for Gallery {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let viewport = window.viewport_size();
        let left = self.left_sidebar_visible && !self.focus_mode;
        let tools = self.workbench_visible && !self.focus_mode && !self.docs;
        let nav_width = if left {
            self.left_sidebar_width
        } else {
            px(0.)
        };
        let bottom = !self.dock_right || !self.can_dock_right(window);
        let right = tools && !bottom;
        let preview_width = viewport.width
            - nav_width
            - if right {
                self.right_sidebar_width
            } else {
                px(0.)
            };
        let preview = self.preview(preview_width, window, cx);
        let main = if tools && bottom {
            let gallery = cx.entity();
            let max_height = (viewport.height * 0.55)
                .min(viewport.height - px(300.))
                .max(px(150.));
            v_resizable("gallery-stacked")
                .child(resizable_panel().child(preview))
                .child(
                    resizable_panel()
                        .size(self.bottom_height.min(max_height))
                        .size_range(px(150.)..max_height)
                        .flex_none()
                        .child(
                            div()
                                .size_full()
                                .debug_selector(|| "gallery-bottom-workbench".to_owned())
                                .on_prepaint(move |bounds, _, cx| {
                                    gallery.update(cx, |this, cx| {
                                        this.bottom_height = bounds.size.height;
                                        this.save_layout(cx);
                                    })
                                })
                                .child(self.workbench.clone()),
                        ),
                )
                .into_any_element()
        } else {
            preview
        };
        let panes = h_resizable(format!("gallery-container-{left}-{right}"))
            .when(left, |this| {
                let gallery = cx.entity();
                let filtered = self.filtered_indices(cx);
                this.child(
                    resizable_panel()
                        .size(self.left_sidebar_width)
                        .size_range(px(200.)..px(320.))
                        .flex_none()
                        .child(
                            div()
                                .size_full()
                                .debug_selector(|| "gallery-left-sidebar".to_owned())
                                .on_prepaint(move |bounds, _, cx| {
                                    gallery.update(cx, |this, cx| {
                                        this.left_sidebar_width = bounds.size.width;
                                        this.save_layout(cx);
                                    })
                                })
                                .child(self.render_story_sidebar(&filtered, cx)),
                        ),
                )
            })
            .child(resizable_panel().child(main))
            .when(right, |this| {
                let gallery = cx.entity();
                this.child(
                    resizable_panel()
                        .size(self.right_sidebar_width)
                        .size_range(px(280.)..px(520.))
                        .flex_none()
                        .child(
                            div()
                                .size_full()
                                .debug_selector(|| "gallery-right-sidebar".to_owned())
                                .on_prepaint(move |bounds, _, cx| {
                                    gallery.update(cx, |this, cx| {
                                        this.right_sidebar_width = bounds.size.width;
                                        this.save_layout(cx);
                                    })
                                })
                                .child(self.workbench.clone()),
                        ),
                )
            });
        div()
            .relative()
            .size_full()
            .child(panes)
            .when(self.palette.open || self.save_dialog, |this| {
                this.child(self.render_palette(cx))
            })
    }
}
