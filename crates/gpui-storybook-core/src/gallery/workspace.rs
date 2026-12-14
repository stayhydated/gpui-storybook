use super::*;
use gpui_kit::component::Disableable as _;
use gpui_kit::{MouseButton, StatefulInteractiveElement as _};
use gpui_storybook_preferences::WorkspaceLayout;

pub(super) struct Palette {
    pub(super) input: Entity<InputState>,
    pub(super) open: bool,
    pub(super) index: usize,
}

impl Palette {
    pub(super) fn new(window: &mut Window, cx: &mut Context<Gallery>) -> Self {
        let input =
            cx.new(|cx| InputState::new(window, cx).placeholder("Find a story or command…"));
        Self {
            input,
            open: false,
            index: 0,
        }
    }
}

#[derive(Clone)]
enum Choice {
    Story(String),
    Tab(WorkbenchTab),
    SwitchView,
    Favorite,
    Focus,
    Tests,
}

// Reward contiguous runs and starts of words over scattered subsequences.
fn score(text: &str, query: &str) -> Option<i32> {
    let mut rest = text;
    let mut score = 0;
    for c in query.chars().filter(|c| !c.is_whitespace()) {
        let index = rest.find(c)?;
        score += if index == 0 {
            12
        } else if rest[..index].ends_with([' ', '-', '/']) {
            7
        } else {
            0
        };
        score -= index.min(20) as i32;
        rest = &rest[index + c.len_utf8()..];
    }
    Some(score)
}

impl Gallery {
    pub(super) fn persist(&self, cx: &mut Context<Self>) {
        let workspace = self.workspace.clone();
        cx.defer(move |cx| crate::preferences::save_workspace(workspace, cx));
    }

    pub(super) fn save_layout(&mut self, cx: &mut Context<Self>) {
        let layout = WorkspaceLayout {
            navigation: self.left_sidebar_visible,
            workbench: self.workbench_visible,
            dock_right: self.dock_right,
            left: self.left_sidebar_width.as_f32().round() as u32,
            right: self.right_sidebar_width.as_f32().round() as u32,
            bottom: self.bottom_height.as_f32().round() as u32,
            tab: serde_json::to_string(&self.workbench.read(cx).selected_tab).unwrap_or_default(),
        };
        if self.workspace.layout.as_ref() != Some(&layout) {
            self.workspace.layout = Some(layout);
            self.persist(cx);
        }
    }

    pub(super) fn restore_workspace(&mut self, cx: &mut Context<Self>) {
        if let Some(layout) = &self.workspace.layout {
            self.left_sidebar_visible = layout.navigation;
            self.workbench_visible = layout.workbench;
            self.dock_right = layout.dock_right;
            self.left_sidebar_width = px(layout.left.clamp(200, 320) as f32);
            self.right_sidebar_width = px(layout.right.clamp(280, 520) as f32);
            self.bottom_height = px(layout.bottom.clamp(150, 4096) as f32);
            if let Ok(tab) = serde_json::from_str::<WorkbenchTab>(&layout.tab)
                && !matches!(tab, WorkbenchTab::Extension(_))
            {
                self.workbench
                    .update(cx, |panel, _| panel.selected_tab = tab);
            }
        }
        let keys = self.keys(cx);
        // Rebase the cursor along with the history when a story was removed
        // or disabled. A raw index would jump into the forward history.
        let cursor = self.workspace.cursor;
        self.workspace.cursor = 0;
        for (index, key) in std::mem::take(&mut self.workspace.history)
            .into_iter()
            .enumerate()
        {
            if !keys.contains_key(&key) {
                continue;
            }
            if self.workspace.history.last() != Some(&key) {
                self.workspace.history.push(key);
            }
            if index <= cursor {
                self.workspace.cursor = self.workspace.history.len() - 1;
            }
        }
        if let Some(key) = self.workspace.history.get(self.workspace.cursor).cloned() {
            self.select_key(&key, cx);
        }
    }

    fn keys(&self, cx: &App) -> BTreeMap<String, (usize, String)> {
        let mut keys = BTreeMap::new();
        for (i, root) in self.stories.iter().enumerate() {
            let group = root.read(cx);
            for story in std::iter::once(root).chain(&group.variants) {
                let item = story.read(cx);
                if let Some(key) = item.story_key_label() {
                    let mut name = item.display_title(cx);
                    if !group.variants.is_empty() {
                        name.push_str(&format!(" / {}", item.variant_label(cx)));
                    }
                    keys.insert(key.to_owned(), (i, name));
                }
            }
        }
        keys
    }

    fn select_key(&mut self, key: &str, cx: &mut Context<Self>) {
        if let Some((index, _)) = self.keys(cx).get(key) {
            self.active_index = Some(*index);
            let group = self.stories[*index].clone();
            self.workbench_state.update(cx, |state, cx| {
                state.set_active_story_by_key(group, key, cx)
            });
            self.confirm_active_story(cx);
        }
    }

    fn current_key(&self, cx: &App) -> Option<String> {
        self.workbench_state
            .read(cx)
            .active_story()?
            .read(cx)
            .story_key_label()
            .map(str::to_owned)
    }

    pub(super) fn remember_selection(&mut self, cx: &mut Context<Self>) {
        let Some(key) = self.current_key(cx) else {
            return;
        };
        let state = &mut self.workspace;
        if state.history.get(state.cursor) == Some(&key) {
            return;
        }
        state.history.truncate(state.cursor + 1);
        state.history.push(key);
        if state.history.len() > 64 {
            state.history.remove(0);
        }
        state.cursor = state.history.len() - 1;
        self.persist(cx);
    }

    fn favorite(&mut self, cx: &mut Context<Self>) {
        if let Some(key) = self.current_key(cx) {
            if !self.workspace.favorites.remove(&key) {
                self.workspace.favorites.insert(key);
            }
            self.persist(cx);
            cx.notify();
        }
    }

    pub(crate) fn command(&mut self, dir: i8, window: &mut Window, cx: &mut Context<Self>) {
        if dir == 0 {
            self.save_dialog = false;
            self.palette.open = !self.palette.open;
            self.palette.index = 0;
            self.palette
                .input
                .update(cx, |input, cx| input.set_value("", window, cx));
            if self.palette.open {
                window.focus(&self.palette.input.focus_handle(cx), cx);
            } else {
                window.focus(&self.preview_focus, cx);
            }
        } else if let Some(index) = self.workspace.cursor.checked_add_signed(dir as isize)
            && let Some(key) = self.workspace.history.get(index).cloned()
        {
            self.workspace.cursor = index;
            self.select_key(&key, cx);
            self.reveal_selection(window, cx);
            self.persist(cx);
        }
        cx.notify();
    }

    pub(super) fn navigation_tools(&self, cx: &Context<Self>) -> AnyElement {
        let nav = |id: &'static str, label: &'static str, icon, dir, disabled| {
            Button::new(id)
                .ghost()
                .small()
                .icon(Icon::new(icon).size_4())
                .tooltip(label)
                .accessibility_label(label)
                .disabled(disabled)
                .on_click(cx.listener(move |this, _, window, cx| this.command(dir, window, cx)))
        };
        let current = self.current_key(cx);
        let starred = current
            .as_ref()
            .is_some_and(|key| self.workspace.favorites.contains(key));
        let label = if starred {
            "Remove favorite"
        } else {
            "Add favorite"
        };
        h_flex()
            .gap_1()
            .child(nav(
                "history-back",
                "Back · Alt+Left",
                IconName::ArrowLeft,
                -1,
                self.workspace.cursor == 0,
            ))
            .child(nav(
                "history-forward",
                "Forward · Alt+Right",
                IconName::ArrowRight,
                1,
                self.workspace.cursor + 1 >= self.workspace.history.len(),
            ))
            .child(
                Button::new("favorite-story")
                    .small()
                    .ghost()
                    .icon(
                        Icon::new(IconName::Star)
                            .size_4()
                            .when(starred, |i| i.text_color(cx.theme().warning)),
                    )
                    .disabled(current.is_none())
                    .tooltip(label)
                    .accessibility_label(label)
                    .on_click(cx.listener(|this, _, _, cx| this.favorite(cx))),
            )
            .child(div().flex_1())
            .child(nav(
                "command-palette",
                "Commands & recent stories",
                IconName::Command,
                0,
                false,
            ))
            .into_any_element()
    }

    fn choices(&self, cx: &App) -> Vec<(String, Choice)> {
        let keys = self.keys(cx);
        let q = self.palette.input.read(cx).value().trim().to_lowercase();
        let mut seen = BTreeSet::new();
        let mut choices = Vec::new();
        for key in self
            .workspace
            .favorites
            .iter()
            .chain(self.workspace.history.iter().rev())
            .chain(keys.keys())
        {
            if !seen.insert(key) {
                continue;
            }
            if let Some((_, name)) = keys.get(key) {
                let label = if self.workspace.favorites.contains(key) {
                    format!("Favorite · {name}")
                } else if self.workspace.history.contains(key) {
                    format!("Recent · {name}")
                } else {
                    name.clone()
                };
                choices.push((label, Choice::Story(key.clone())));
            }
        }
        if self.current_key(cx).is_some() {
            choices.push(("Toggle favorite".into(), Choice::Favorite));
        }
        choices.push(("Toggle focus mode".into(), Choice::Focus));
        if self.workbench_state.read(cx).active_story().is_some() {
            let label = if self.docs {
                "Open canvas"
            } else {
                "Open docs"
            };
            choices.push((label.into(), Choice::SwitchView));
        }
        let panel = self.workbench.read(cx);
        if self.automation.is_some() && !panel.is_running() {
            choices.push(("Run all tests".into(), Choice::Tests));
        }
        for tab in [
            WorkbenchTab::Controls,
            WorkbenchTab::Scenarios,
            WorkbenchTab::Theme,
            WorkbenchTab::Actions,
            WorkbenchTab::Inspect,
            #[cfg(feature = "capture")]
            WorkbenchTab::Visual,
            #[cfg(feature = "performance")]
            WorkbenchTab::Performance,
        ] {
            choices.push((format!("Open {tab:?}"), Choice::Tab(tab)));
        }
        for (index, (name, _)) in panel.panels.iter().enumerate() {
            choices.push((
                format!("Open {name}"),
                Choice::Tab(WorkbenchTab::Extension(index)),
            ));
        }
        if !q.is_empty() {
            let rank = |(label, choice): &(String, Choice)| {
                let label_score = score(&label.to_lowercase(), &q);
                if let Choice::Story(key) = choice {
                    let key = key.to_lowercase();
                    if key == q {
                        return Some(i32::MAX);
                    }
                    label_score.max(score(&key, &q))
                } else {
                    label_score
                }
            };
            choices.sort_by_cached_key(|entry| std::cmp::Reverse(rank(entry)));
            choices.truncate(choices.partition_point(|entry| rank(entry).is_some()));
        }
        choices
    }

    fn choose(&mut self, choice: &Choice, window: &mut Window, cx: &mut Context<Self>) {
        self.palette.open = false;
        match choice {
            Choice::Story(key) => {
                self.select_key(key, cx);
                self.docs = false;
                self.reveal_selection(window, cx);
            },
            Choice::Favorite => self.favorite(cx),
            Choice::SwitchView => self.docs = !self.docs,
            Choice::Focus => self.focus_mode = !self.focus_mode,
            Choice::Tests | Choice::Tab(_) => {
                self.docs = false;
                self.workbench_visible = true;
                self.focus_mode = false;
                self.workbench.update(cx, |panel, cx| {
                    if let Choice::Tab(tab) = choice {
                        panel.selected_tab = *tab;
                        cx.emit(gpui_kit::component::dock::PanelEvent::LayoutChanged);
                        cx.notify();
                    } else {
                        panel.run_all(window, cx);
                    }
                });
            },
        }
        window.focus(&self.preview_focus, cx);
        window.refresh();
        cx.notify();
    }

    pub(super) fn render_palette(&self, cx: &Context<Self>) -> AnyElement {
        let choices = self.choices(cx);
        let selected = self.palette.index;
        let start = selected.saturating_sub(5);
        let naming = self.save_dialog;
        div()
            .absolute()
            .inset_0()
            .occlude()
            .bg(gpui_kit::black().opacity(0.25))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, window, cx| {
                    this.palette.open = false;
                    this.save_dialog = false;
                    window.focus(&this.preview_focus, cx);
                    cx.notify();
                }),
            )
            .child(
                v_flex()
                    .mx_auto()
                    .mt_12()
                    .w(px(500.))
                    .max_w_full()
                    .p_3()
                    .gap_1()
                    .rounded_lg()
                    .shadow_lg()
                    .bg(cx.theme().background)
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .capture_key_down(cx.listener(
                        move |this, event: &gpui_kit::KeyDownEvent, window, cx| {
                            match event.keystroke.key.as_str() {
                                "escape" => {
                                    this.palette.open = false;
                                    this.save_dialog = false;
                                    window.focus(&this.preview_focus, cx);
                                },
                                "up" if !naming => {
                                    this.palette.index = this.palette.index.saturating_sub(1)
                                },
                                "down" if !naming => {
                                    this.palette.index = (this.palette.index + 1)
                                        .min(this.choices(cx).len().saturating_sub(1))
                                },
                                "enter" if !naming => {
                                    if let Some((_, choice)) =
                                        this.choices(cx).get(this.palette.index)
                                    {
                                        this.choose(choice, window, cx);
                                    }
                                },
                                _ => return,
                            }
                            cx.stop_propagation();
                            cx.notify();
                        },
                    ))
                    .child(Input::new(if naming {
                        &self.naming
                    } else {
                        &self.palette.input
                    }))
                    .when(naming, |this| {
                        this.child(
                            Button::new("save-named-preset")
                                .label("Save preset")
                                .on_click(
                                    cx.listener(|this, _, window, cx| this.save_preset(window, cx)),
                                ),
                        )
                    })
                    .when(!naming && choices.is_empty(), |this| {
                        this.child(
                            div()
                                .px_2()
                                .py_3()
                                .text_sm()
                                .debug_selector(|| "command-palette-empty".to_owned())
                                .text_color(cx.theme().muted_foreground)
                                .child("No matching stories or commands"),
                        )
                    })
                    .when(!naming, |this| {
                        this.children(choices.into_iter().enumerate().skip(start).take(9).map(
                            |(i, (label, choice))| {
                                div()
                                    .id(("command", i))
                                    .debug_selector(move || format!("command-palette-item-{i}"))
                                    .truncate()
                                    .px_2()
                                    .py_1()
                                    .rounded_md()
                                    .text_sm()
                                    .cursor_pointer()
                                    .when(i == selected, |row| row.bg(cx.theme().accent))
                                    .hover(|row| row.bg(cx.theme().muted))
                                    .child(label)
                                    .on_click(cx.listener(move |this, _, window, cx| {
                                        this.choose(&choice, window, cx)
                                    }))
                            },
                        ))
                    }),
            )
            .into_any_element()
    }
}
