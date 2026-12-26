use super::*;

impl EventEmitter<PanelEvent> for StoryWorkbench {}

impl Focusable for StoryWorkbench {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl BasePanel for StoryWorkbench {
    fn panel_name(&self) -> &'static str {
        "StoryWorkbench"
    }

    fn closable(&self, _: &App) -> bool {
        false
    }

    fn zoomable(&self, _: &App) -> bool {
        false
    }

    fn dump(&self, _: &App) -> PanelState {
        PanelState {
            panel_name: self.panel_name().to_owned(),
            children: Vec::new(),
            info: PanelInfo::panel(
                serde_json::to_value(StoryWorkbenchPanelState {
                    selected_tab: self.selected_tab,
                })
                .expect("workbench panel state serializes"),
            ),
        }
    }
}

impl Panel for StoryWorkbench {
    fn title(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        "Workbench"
    }

    fn zoom_control(&self, _: &App) -> Option<PanelControl> {
        None
    }

    fn inner_padding(&self, _: &App) -> bool {
        false
    }
}

impl Render for StoryWorkbench {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.sync_editor_values(window, cx);
        self.sync_theme_editors(window, cx);

        let presentation = self.state.read(cx).presentation();
        let standalone = self.layout == WorkbenchLayout::Standalone;
        let wide = self.layout == WorkbenchLayout::Wide;
        let compact = self.layout == WorkbenchLayout::Compact;
        let panel = cx.entity();
        let blue = crate::gallery::accent(cx);
        let tab = |which, label: &'static str, icon| {
            let selected = self.selected_tab == which;
            let icon = Icon::new(icon).size(px(15.)).text_color(if selected {
                blue
            } else {
                cx.theme().muted_foreground
            });
            Tab::new()
                .label(label)
                .map(|tab| match self.layout {
                    WorkbenchLayout::Wide => tab.prefix(icon),
                    WorkbenchLayout::Compact if !selected => tab.icon(icon),
                    _ => tab,
                })
                .when(selected, |this| this.text_color(blue).font_semibold())
        };
        let control_count = self
            .active_target(cx)
            .map_or(0, |target| target.specs().len());
        let scenario_count = self
            .active_story(cx)
            .map_or(0, |story| story.read(cx).scenarios().len());
        let count = |n: usize| {
            div()
                .rounded_full()
                .px_1p5()
                .text_xs()
                .bg(cx.theme().muted)
                .text_color(cx.theme().muted_foreground)
                .child(n.to_string())
        };

        v_flex()
            .id("story-workbench")
            .track_focus(&self.focus_handle)
            .on_action(cx.listener(Self::select_option))
            .on_action(cx.listener(Self::select_viewport))
            .size_full()
            .when(!standalone, |this| {
                this.on_prepaint(move |bounds, window, cx| {
                    let layout = if bounds.size.width >= window.rem_size() * 46. {
                        WorkbenchLayout::Wide
                    } else if bounds.size.width >= window.rem_size() * 34. {
                        WorkbenchLayout::Regular
                    } else {
                        WorkbenchLayout::Compact
                    };
                    if panel.read(cx).layout != layout {
                        panel.update(cx, |panel, cx| {
                            panel.layout = layout;
                            cx.notify();
                        });
                    }
                })
            })
            .bg(cx.theme().background)
            .overflow_hidden()
            .when(standalone, |this| {
                this.child(
                    v_flex()
                        .p_3()
                        .gap_2()
                        .border_b_1()
                        .border_color(cx.theme().border)
                        .when_some(self.variant_selector(), |this, selector| {
                            this.child(
                                v_flex()
                                    .gap_1()
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(cx.theme().muted_foreground)
                                            .child("Variant"),
                                    )
                                    .child(selector),
                            )
                        })
                        .child(
                            h_flex().gap_1().flex_wrap().child(
                                Button::new("workbench-viewport")
                                    .debug_selector(|| "workbench-viewport".to_owned())
                                    .label(presentation.viewport.label())
                                    .xsmall()
                                    .dropdown_menu(move |menu, _, _| {
                                        StoryViewportPreset::ALL.into_iter().fold(
                                            menu,
                                            |menu, viewport| {
                                                menu.menu_with_check(
                                                    viewport.label(),
                                                    viewport == presentation.viewport,
                                                    Box::new(SelectViewport { viewport }),
                                                )
                                            },
                                        )
                                    }),
                            ),
                        ),
                )
            })
            .child(
                div()
                    .relative()
                    .w_full()
                    .min_w_0()
                    .flex_shrink_0()
                    // Keep the scrollbar's bottom hit area below the tab buttons.
                    .when(standalone, |this| {
                        this.pb(gpui_kit::component::scroll::Scrollbar::width())
                    })
                    .debug_selector(|| "workbench-tabs-scroll".to_owned())
                    .on_scroll(cx.listener(Self::scroll_tabs))
                    .child(
                        TabBar::new("workbench-tabs")
                            .underline()
                            .menu(compact || !self.panels.is_empty())
                            .when(compact, |bar| bar.small())
                            .pl_2()
                            .track_scroll(&self.tab_scroll_handle)
                            .selected_index(self.selected_tab.index())
                            .on_click(cx.listener(|this, index, _, cx| {
                                this.selected_tab = WorkbenchTab::from_index(*index);
                                cx.emit(PanelEvent::LayoutChanged);
                                cx.notify();
                            }))
                            .child(
                                tab(
                                    WorkbenchTab::Controls,
                                    "Controls",
                                    IconName::SlidersHorizontal,
                                )
                                .debug_selector(|| "workbench-tab-controls".to_owned())
                                .when(wide && control_count > 0, |this| {
                                    this.suffix(count(control_count))
                                }),
                            )
                            .child(
                                tab(WorkbenchTab::Theme, "Theme", IconName::Palette)
                                    .debug_selector(|| "workbench-tab-theme".to_owned()),
                            )
                            .child(
                                tab(
                                    WorkbenchTab::Inspect,
                                    "Inspect",
                                    IconName::SquareMousePointer,
                                )
                                .debug_selector(|| "workbench-tab-inspect".to_owned()),
                            )
                            .child(
                                tab(
                                    WorkbenchTab::Actions,
                                    "Actions",
                                    IconName::MousePointerClick,
                                )
                                .debug_selector(|| "workbench-tab-actions".to_owned()),
                            )
                            .child(
                                tab(WorkbenchTab::Scenarios, "Scenarios", IconName::CirclePlay)
                                    .debug_selector(|| "workbench-tab-scenarios".to_owned())
                                    .when(wide && scenario_count > 0, |this| {
                                        this.suffix(count(scenario_count))
                                    }),
                            )
                            .when(cfg!(feature = "performance"), |this| {
                                #[cfg(feature = "performance")]
                                let this = this.child(
                                    tab(WorkbenchTab::Performance, "Perf", IconName::Activity)
                                        .debug_selector(|| "workbench-tab-performance".to_owned()),
                                );
                                this
                            })
                            .map(|bar| {
                                #[cfg(feature = "capture")]
                                let bar = bar.child(
                                    tab(WorkbenchTab::Visual, "Visual", IconName::Image)
                                        .debug_selector(|| "workbench-tab-visual".to_owned()),
                                );
                                bar
                            })
                            .children(self.panels.iter().enumerate().map(|(index, (name, _))| {
                                Tab::new()
                                    .label(name.clone())
                                    .debug_selector(move || format!("workbench-addon-{index}"))
                            })),
                    )
                    .when(standalone, |this| {
                        this.horizontal_scrollbar(&self.tab_scroll_handle)
                    }),
            )
            .when_some(self.last_error.clone(), |this, error| {
                this.child(
                    div()
                        .px_4()
                        .py_2()
                        .text_xs()
                        .text_color(cx.theme().danger)
                        .child(error),
                )
            })
            .child(match self.selected_tab {
                #[cfg(feature = "capture")]
                WorkbenchTab::Visual => div()
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scrollbar()
                    .child(self.render_visual(cx))
                    .into_any_element(),
                WorkbenchTab::Extension(index) => div()
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scrollbar()
                    .when_some(self.panels.get(index), |this, (_, panel)| {
                        this.child(panel(&self.state, window, cx))
                    })
                    .into_any_element(),
                WorkbenchTab::Controls => div()
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scrollbar()
                    .child(self.render_controls(window, cx))
                    .into_any_element(),
                WorkbenchTab::Theme => div()
                    .flex_1()
                    .min_h_0()
                    .overflow_hidden()
                    .child(self.render_theme(cx))
                    .into_any_element(),
                WorkbenchTab::Inspect => div()
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scrollbar()
                    .child(self.render_inspect(window, cx))
                    .into_any_element(),
                WorkbenchTab::Actions => div()
                    .flex_1()
                    .min_h_0()
                    .overflow_hidden()
                    .child(self.render_actions(window, cx))
                    .into_any_element(),
                WorkbenchTab::Scenarios => div()
                    .flex_1()
                    .min_h_0()
                    .overflow_hidden()
                    .child(self.render_scenarios(window, cx))
                    .into_any_element(),
                #[cfg(feature = "performance")]
                WorkbenchTab::Performance => div()
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scrollbar()
                    .child(self.render_performance(window, cx))
                    .into_any_element(),
            })
    }
}
