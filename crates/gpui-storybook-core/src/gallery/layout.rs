use super::*;

impl Gallery {
    pub(crate) fn cycle_pane(&self, reverse: bool, window: &mut Window, cx: &mut App) {
        let mut panes = Vec::new();
        if self.left_sidebar_visible && !self.focus_mode {
            panes.push(self.search_input.focus_handle(cx));
        }
        if let Some(story) = self.workbench_state.read(cx).active_story() {
            panes.push(self.toolbar_focus.clone());
            panes.push(if self.docs {
                self.preview_focus.clone()
            } else {
                story.focus_handle(cx)
            });
        }
        if self.workbench_visible && !self.focus_mode && !self.docs {
            panes.push(self.workbench.focus_handle(cx));
        }
        if reverse {
            panes.reverse();
        }
        if let Some(next) = panes
            .iter()
            .position(|pane| pane.contains_focused(window, cx))
            .and_then(|i| panes.get(i + 1))
            .or_else(|| panes.first())
        {
            window.focus(next, cx);
        }
    }

    pub(super) fn search_query(&self, cx: &App) -> String {
        self.search_input.read(cx).value().trim().to_lowercase()
    }

    // The sidebar has one row per group. A match on the group allows any
    // member; a match on a member must actually open that member's canvas.
    pub(super) fn matching_story<'a>(
        &'a self,
        index: usize,
        query: &str,
        cx: &'a App,
    ) -> Option<&'a Entity<StoryContainer>> {
        let root = self.stories.get(index)?;
        if query.is_empty() {
            return Some(root);
        }
        let matches = |item: &StoryContainer| {
            if let Some(tag) = query.strip_prefix('#') {
                return item
                    .gallery_tags()
                    .iter()
                    .any(|t| t.to_lowercase().starts_with(tag));
            }
            item.display_title(cx).to_lowercase().contains(query)
                || [
                    item.group.as_deref(),
                    item.section.as_deref(),
                    item.story_key_label(),
                    item.story_name_label(),
                ]
                .into_iter()
                .flatten()
                .any(|label| label.to_lowercase().contains(query))
                || (item.variant_group.is_some()
                    && item.variant_label(cx).to_lowercase().contains(query))
        };
        let group = root.read(cx);
        if matches(group) {
            return Some(root);
        }
        let active = self.workbench_state.read(cx).active_story();
        let mut first = None;
        for member in &group.variants {
            if matches(member.read(cx)) {
                if active.as_ref() == Some(member) {
                    return Some(member);
                }
                first.get_or_insert(member);
            }
        }
        first
    }

    pub(super) fn filtered_indices(&self, cx: &App) -> Vec<usize> {
        let query = self.search_query(cx);
        (0..self.stories.len())
            .filter(|&index| self.matching_story(index, &query, cx).is_some())
            .collect()
    }

    pub(super) fn selection_matches_filter(&self, cx: &App) -> bool {
        let Some(index) = self.active_index else {
            return false;
        };
        let selected = self.workbench_state.read(cx);
        self.matching_story(index, &self.search_query(cx), cx)
            .is_some_and(|item| {
                selected.active_group().as_ref() == Some(item)
                    || selected.active_story().as_ref() == Some(item)
            })
    }

    pub(crate) fn focus_search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.left_sidebar_visible = true;
        self.focus_mode = false;
        self.search_input.focus_handle(cx).focus(window, cx);
        cx.notify();
        window.refresh();
    }

    pub(super) fn can_dock_right(&self, window: &Window) -> bool {
        let nav = if self.left_sidebar_visible {
            self.left_sidebar_width
        } else {
            px(0.)
        };
        window.viewport_size().width >= nav + self.right_sidebar_width + px(320.)
    }

    pub(crate) fn title_bar_sidebar_controls(
        gallery: Entity<Self>,
        window: &Window,
        cx: &App,
    ) -> AnyElement {
        let view = gallery.read(cx);
        let nav = view.left_sidebar_visible && !view.focus_mode;
        let tools = view.workbench_visible && !view.focus_mode && !view.docs;
        let can_dock = view.can_dock_right(window);
        let bottom = !view.dock_right || !can_dock;
        let toggle = |id, icon, label| {
            Button::new(id)
                .small()
                .ghost()
                .icon(Icon::new(icon).size_4())
                .accessibility_label(label)
                .tooltip(label)
        };
        let nav_gallery = gallery.clone();
        let dock_gallery = gallery.clone();

        h_flex()
            .gap_1()
            .child(
                div()
                    .debug_selector(|| "gallery-toggle-left-sidebar".to_owned())
                    .child(
                        toggle(
                            "gallery-toggle-left-sidebar-button",
                            if nav {
                                IconName::PanelLeftClose
                            } else {
                                IconName::PanelLeftOpen
                            },
                            if nav {
                                "Hide story navigation"
                            } else {
                                "Show story navigation"
                            },
                        )
                        .on_click(move |_, window, cx| {
                            nav_gallery.update(cx, |this, cx| {
                                this.focus_mode = false;
                                this.left_sidebar_visible = !nav;
                                this.save_layout(cx);
                                if nav {
                                    window.focus(&this.preview_focus, cx);
                                }
                                cx.notify();
                            });
                            window.refresh();
                        }),
                    ),
            )
            .child(
                div()
                    .debug_selector(|| "gallery-toggle-right-sidebar".to_owned())
                    .child(
                        toggle(
                            "gallery-toggle-right-sidebar-button",
                            match (bottom, tools) {
                                (true, true) => IconName::PanelBottomClose,
                                (true, false) => IconName::PanelBottomOpen,
                                (false, true) => IconName::PanelRightClose,
                                (false, false) => IconName::PanelRightOpen,
                            },
                            if tools {
                                "Hide story workbench"
                            } else {
                                "Show story workbench"
                            },
                        )
                        .on_click(move |_, window, cx| {
                            gallery.update(cx, |this, cx| {
                                this.focus_mode = false;
                                this.docs = false;
                                this.workbench_visible = !tools;
                                this.save_layout(cx);
                                if tools {
                                    window.focus(&this.preview_focus, cx);
                                }
                                cx.notify();
                            });
                            window.refresh();
                        }),
                    ),
            )
            .when(can_dock, |this| {
                this.child(
                    toggle(
                        "gallery-dock-workbench",
                        if bottom {
                            IconName::PanelRight
                        } else {
                            IconName::PanelBottom
                        },
                        if bottom {
                            "Dock workbench right"
                        } else {
                            "Dock workbench below"
                        },
                    )
                    .debug_selector(|| "gallery-dock-workbench".to_owned())
                    .on_click(move |_, window, cx| {
                        dock_gallery.update(cx, |this, cx| {
                            this.focus_mode = false;
                            this.docs = false;
                            this.workbench_visible = true;
                            this.dock_right = bottom;
                            this.save_layout(cx);
                            cx.notify();
                        });
                        window.refresh();
                    }),
                )
            })
            .into_any_element()
    }

    pub(super) fn render_story_sidebar(
        &self,
        filtered: &[usize],
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let mut groups: BTreeMap<Option<SharedString>, BTreeMap<Option<SharedString>, Vec<usize>>> =
            BTreeMap::new();
        for &index in filtered {
            let story = self.stories[index].read(cx);
            groups
                .entry(story.sidebar_group())
                .or_default()
                .entry(story.sidebar_section())
                .or_default()
                .push(index);
        }
        let multiple_groups = self
            .stories
            .iter()
            .map(|story| story.read(cx).sidebar_group())
            .collect::<BTreeSet<_>>()
            .len()
            > 1;
        let query = self.search_query(cx);
        let searching = !query.is_empty();
        let blue = super::accent(cx);
        let bookmark = if cx.theme().mode.is_dark() {
            rgb(0x58d2c6)
        } else {
            rgb(0x059d92)
        };
        let muted = cx.theme().muted_foreground;
        let search = self.search_input.clone();
        let owner = cx.entity();
        let groups = groups.into_iter().map(|(group, sections)| {
            let count: usize = sections.values().map(Vec::len).sum();
            // Discovery already applied the application's section ordering.
            let mut sections = sections.into_iter().collect::<Vec<_>>();
            sections.sort_by_key(|(_, indices)| indices[0]);
            let menu_items = sections.into_iter().flat_map(|(section, stories)| {
                let items = stories
                    .into_iter()
                    .map(|index| {
                        let data = self.stories[index].read(cx);
                        let active = self.active_index == Some(index);
                        let icon = if data.variants.is_empty() {
                            IconName::Bookmark
                        } else {
                            IconName::Layers
                        };
                        let mut title = data.display_title(cx);
                        if searching
                            && !data.variants.is_empty()
                            && let Some(member) = self.matching_story(index, &query, cx)
                            && *member != self.stories[index]
                        {
                            title.push_str(" / ");
                            title.push_str(&member.read(cx).variant_label(cx));
                        }
                        SidebarMenuItem::new(title)
                            .id(("story", index))
                            .icon(Icon::new(icon).size(px(15.)).text_color(if active {
                                blue
                            } else {
                                bookmark.into()
                            }))
                            .when(active, |item| {
                                item.label_style(StyleRefinement::default().text_color(blue))
                            })
                            .active(active)
                            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                                this.active_index = Some(index);
                                this.docs = false;
                                this.sync_workbench_active(cx);
                                if let Some(story) = this.workbench_state.read(cx).active_story() {
                                    story.read(cx).scroll_to_origin();
                                }
                                this.confirm_active_story(cx);
                                cx.notify();
                            }))
                    })
                    .collect::<Vec<_>>();
                match section {
                    Some(name) => vec![
                        SidebarMenuItem::new(name.clone())
                            .id(format!("section-{name}-{searching}"))
                            .icon(Icon::new(IconName::Grid2x2).size(px(15.)).text_color(blue))
                            .font_medium()
                            .default_open(true)
                            .children(items),
                    ],
                    None => items,
                }
            });
            SidebarGroup::new(
                group
                    .filter(|_| multiple_groups)
                    .unwrap_or_else(|| "STORIES".into()),
            )
            .suffix(move |_, _| div().text_xs().text_color(muted).child(count.to_string()))
            .child(SidebarMenu::new().children(menu_items))
        });
        Sidebar::new("sidebar-gallery")
            .w(relative(1.))
            .border_0()
            .bg(super::surface(cx))
            .when(self.automation.is_some(), |sidebar| {
                sidebar.footer(
                    Button::new("gallery-run-tests")
                        .small()
                        .outline()
                        .w_full()
                        .icon(Icon::new(IconName::CirclePlay).size_4().text_color(blue))
                        .label("Run all tests")
                        .tooltip("Run each declared scenario from a fresh fixture")
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.focus_mode = false;
                            this.docs = false;
                            this.workbench_visible = true;
                            this.workbench
                                .update(cx, |panel, cx| panel.run_all(window, cx));
                            cx.notify();
                            window.refresh();
                        })),
                )
            })
            .header(
                v_flex()
                    .w_full()
                    .pb_1()
                    .gap_2()
                    .child(self.navigation_tools(cx))
                    .child(
                        h_flex()
                            .gap_1()
                            .child(
                                div().flex_1().min_w_0().child(
                                    Input::new(&self.search_input)
                                        .id("gallery-search")
                                        .prefix(
                                            Icon::new(IconName::Search).size_4().text_color(muted),
                                        )
                                        .cleanable(true)
                                        .when(!searching, |input| {
                                            input.suffix(
                                                div()
                                                    .text_xs()
                                                    .text_color(muted)
                                                    .rounded_sm()
                                                    .border_1()
                                                    .border_color(cx.theme().border)
                                                    .px_1()
                                                    .child("/"),
                                            )
                                        }),
                                ),
                            )
                            .child(
                                Button::new("gallery-filter-tags")
                                    .small()
                                    .ghost()
                                    .icon(Icon::new(IconName::Tags).size_4())
                                    .accessibility_label("Filter by tag")
                                    .tooltip("Filter by tag")
                                    .dropdown_menu(move |menu, _, cx| {
                                        let mut tags = BTreeSet::new();
                                        for root in &owner.read(cx).stories {
                                            let story = root.read(cx);
                                            tags.extend(story.gallery_tags());
                                            for member in &story.variants {
                                                tags.extend(member.read(cx).gallery_tags());
                                            }
                                        }
                                        let options = std::iter::once(String::new())
                                            .chain(tags.into_iter().map(|tag| format!("#{tag}")));
                                        options.fold(menu, |menu, tag| {
                                            let search = search.clone();
                                            menu.item(
                                                PopupMenuItem::new(if tag.is_empty() {
                                                    "All stories".to_owned()
                                                } else {
                                                    tag.clone()
                                                })
                                                .checked(search.read(cx).value().as_ref() == tag)
                                                .on_click(move |_, window, cx| {
                                                    search.update(cx, |input, cx| {
                                                        input.replace_all(tag.clone(), window, cx)
                                                    })
                                                }),
                                            )
                                        })
                                    }),
                            ),
                    )
                    .when(filtered.is_empty(), |this| {
                        this.child(
                            div()
                                .text_sm()
                                .p_2()
                                .text_color(muted)
                                .child("No matching stories"),
                        )
                    }),
            )
            .children(groups)
    }
}
