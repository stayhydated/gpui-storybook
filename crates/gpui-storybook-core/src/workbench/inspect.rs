use super::*;

impl StoryWorkbench {
    pub(super) fn navigate_to(
        &mut self,
        host: SharedStorybookAutomation,
        key: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        cx.spawn_in(window, async move |this, cx| {
            let error = host.open_story(key).await.err();
            _ = this.update_in(cx, |panel, _, cx| {
                panel.last_error = error.map(|e| e.to_string().into());
                cx.notify();
            });
        })
        .detach();
    }

    pub(super) fn render_inspect(&self, window: &Window, cx: &mut Context<Self>) -> AnyElement {
        let Some(story) = self.active_story(cx) else {
            return v_flex()
                .p_4()
                .text_color(cx.theme().muted_foreground)
                .child("Select a story")
                .into_any_element();
        };
        #[cfg(feature = "driver")]
        let trace = story.clone();
        let story = story.read(cx);
        let inspection = crate::gallery::inspection::inspect(story, window, cx);
        let key = story.story_key_label().unwrap_or("unregistered").to_owned();
        let source_file = story.source_file_label().unwrap_or("unknown source");
        let source = format!(
            "{}:{}",
            source_file,
            story.source_line().unwrap_or_default()
        );
        let source_url = story
            .registration_metadata()
            .and_then(|metadata| story_source_url(metadata.crate_dir(), source_file));

        let source = source_url
            .map(|url| {
                Link::new("open-story-source")
                    .href(url)
                    .child(source.clone())
                    .into_any_element()
            })
            .unwrap_or_else(|| div().child(source).into_any_element());

        let content = v_flex()
            .p_4()
            .gap_3()
            .text_sm()
            .child(
                h_flex()
                    .gap_2()
                    .child(div().font_semibold().child("Accessibility"))
                    .map(|bar| {
                        #[cfg(feature = "driver")]
                        let bar = bar.child(
                            Button::new("check-keyboard")
                                .xsmall()
                                .label("Check Tab order")
                                .on_click(move |_, window, cx| {
                                    let _ = crate::gallery::inspection::check_keyboard(
                                        trace.clone(),
                                        window,
                                        cx,
                                    );
                                }),
                        );
                        bar
                    })
                    .child(
                        Button::new("refresh-inspection")
                            .ghost()
                            .xsmall()
                            .label("Refresh")
                            .on_click(cx.listener(|_, _, _, cx| cx.notify())),
                    ),
            )
            .child(
                div()
                    .text_xs()
                    .text_color(cx.theme().muted_foreground)
                    .child(if inspection.observation_enabled {
                        format!(
                            "{} visible widgets · {} items to review",
                            inspection.observed_elements,
                            inspection.findings.len()
                        )
                    } else {
                        "Enable the driver feature to inspect Kit widgets.".into()
                    }),
            )
            .child(
                div().text_xs().child(
                    inspection
                        .contrast_ratios
                        .iter()
                        .map(|(key, ratio)| format!("{key} {ratio:.2}:1"))
                        .collect::<Vec<_>>()
                        .join(" · "),
                ),
            )
            .when(inspection.keyboard_checked, |this| {
                this.child(
                    div()
                        .text_xs()
                        .child(format!("Tab order: {}", inspection.focus_order.join(" → "))),
                )
            })
            .children(inspection.findings.iter().map(|finding| {
                div().text_xs().child(format!(
                    "{} · {} · {}",
                    finding.element, finding.role, finding.rule
                ))
            }));
        #[cfg(feature = "inspector")]
        let content = content.child(
            Button::new("open-gpui-inspector")
                .label("Open GPUI Inspector")
                .on_click(|_, window, cx| window.toggle_inspector(cx)),
        );

        content
            .child(
                v_flex()
                    .gap_1()
                    .child(
                        h_flex().justify_between().gap_2().child("Story key").child(
                            Clipboard::new("copy-story-key")
                                .value(key.clone())
                                .tooltip("Copy story key"),
                        ),
                    )
                    .child(key),
            )
            .child(v_flex().gap_1().child("Source").child(source))
            .when(!inspection.sections.is_empty(), |this| {
                this.child(div().font_semibold().child("Sections"))
                    .children(inspection.sections.into_iter().map(|route| {
                        let host = self.state.read(cx).automation();
                        let title = route.split_once('/').unwrap().1.to_owned();
                        h_flex()
                            .gap_2()
                            .child(
                                Button::new(format!("open-{route}"))
                                    .small()
                                    .ghost()
                                    .label(title)
                                    .disabled(host.is_none())
                                    .on_click({
                                        let key = route.clone();
                                        cx.listener(move |this, _, window, cx| {
                                            if let Some(host) = host.clone() {
                                                this.navigate_to(host, key.clone(), window, cx);
                                            }
                                        })
                                    }),
                            )
                            .child(
                                Clipboard::new(format!("copy-{route}"))
                                    .value(route)
                                    .tooltip("Copy section key"),
                            )
                    }))
            })
            .into_any_element()
    }
}
