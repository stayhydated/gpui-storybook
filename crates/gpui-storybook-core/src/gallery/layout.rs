use super::*;
use gpui_kit::{
    ElementId, StatefulInteractiveElement as _, WeakEntity,
    base::{AccordionTrigger, LogicalStyledExt as _},
    component::{Collapsible, Icon, IconName, Sizable as _, sidebar::SidebarItem},
};

#[derive(Clone)]
struct GalleryMenu {
    gallery: WeakEntity<Gallery>,
    section: Option<(Option<SharedString>, SharedString)>,
    menu: SidebarMenu,
}

impl Collapsible for GalleryMenu {
    fn is_collapsed(&self) -> bool {
        self.menu.is_collapsed()
    }

    fn collapsed(mut self, collapsed: bool) -> Self {
        self.menu = self.menu.collapsed(collapsed);
        self
    }
}

impl SidebarItem for GalleryMenu {
    fn render(
        self,
        id: impl Into<ElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> impl IntoElement {
        let id = id.into();
        let Some(key) = self.section else {
            return self.menu.render(id, window, cx).into_any_element();
        };
        let gallery = self.gallery;
        let open = gallery
            .upgrade()
            .is_some_and(|gallery| !gallery.read(cx).collapsed_sections.contains(&key));
        let label = key.1.clone();
        let icon = if open {
            IconName::ChevronDown
        } else if gpui_kit::base::LayoutDirection::global(cx).is_rtl() {
            IconName::ChevronLeft
        } else {
            IconName::ChevronRight
        };
        let trigger = AccordionTrigger::new(format!("gallery-section-{key:?}"))
            .open(open)
            .aria_label(label.clone())
            .tab_index(0)
            .flex()
            .flex_row_dir(cx)
            .items_center()
            .justify_between()
            .px_2()
            .py_1p5()
            .gap_2()
            .rounded(cx.theme().radius)
            .text_sm()
            .hover(|this| this.bg(cx.theme().sidebar_accent))
            .child(label)
            .child(Icon::new(icon).xsmall())
            .on_change(move |open, _, _, cx| {
                if let Some(gallery) = gallery.upgrade() {
                    gallery.update(cx, |gallery, cx| {
                        if open {
                            gallery.collapsed_sections.remove(&key);
                        } else {
                            gallery.collapsed_sections.insert(key.clone());
                        }
                        cx.notify();
                    });
                }
            });
        v_flex()
            .child(trigger)
            .when(open, |this| {
                this.child(
                    div()
                        .ms(gpui_kit::rems(0.875), cx)
                        .ps(gpui_kit::rems(0.625), cx)
                        .border_s(px(1.), cx)
                        .border_color(cx.theme().sidebar_border)
                        .child(self.menu.render(id, window, cx)),
                )
            })
            .into_any_element()
    }
}

impl Gallery {
    pub(super) fn set_left_sidebar_width(&mut self, width: Pixels) {
        if self.left_sidebar_width == width {
            return;
        }
        self.left_sidebar_width = width;
    }

    pub(super) fn set_right_sidebar_width(&mut self, width: Pixels) {
        if self.right_sidebar_width == width {
            return;
        }
        self.right_sidebar_width = width;
    }

    fn toggle_left_sidebar(&mut self, cx: &mut Context<Self>) {
        self.left_sidebar_visible = !self.left_sidebar_visible;
        cx.notify();
    }

    fn toggle_right_sidebar(&mut self, cx: &mut Context<Self>) {
        self.right_sidebar_visible = !self.right_sidebar_visible;
        cx.notify();
    }

    pub(crate) fn title_bar_sidebar_controls(gallery: Entity<Self>, cx: &App) -> AnyElement {
        let (left_collapsed, right_collapsed) = {
            let gallery = gallery.read(cx);
            (
                !gallery.left_sidebar_visible,
                !gallery.right_sidebar_visible,
            )
        };
        let gallery_for_left = gallery.clone();
        let gallery_for_right = gallery;

        h_flex()
            .gap_1()
            .child(
                div()
                    .debug_selector(|| "gallery-toggle-left-sidebar".to_owned())
                    .child(
                        sidebar_toggle_button(
                            "gallery-toggle-left-sidebar-button",
                            Side::Left,
                            left_collapsed,
                        )
                        .tooltip(if left_collapsed {
                            "Show story navigation"
                        } else {
                            "Hide story navigation"
                        })
                        .on_click(move |_, window, cx| {
                            gallery_for_left.update(cx, |gallery, cx| {
                                gallery.toggle_left_sidebar(cx);
                            });
                            window.refresh();
                        }),
                    ),
            )
            .child(
                div()
                    .debug_selector(|| "gallery-toggle-right-sidebar".to_owned())
                    .child(
                        sidebar_toggle_button(
                            "gallery-toggle-right-sidebar-button",
                            Side::Right,
                            right_collapsed,
                        )
                        .tooltip(if right_collapsed {
                            "Show story workbench"
                        } else {
                            "Hide story workbench"
                        })
                        .on_click(move |_, window, cx| {
                            gallery_for_right.update(cx, |gallery, cx| {
                                gallery.toggle_right_sidebar(cx);
                            });
                            window.refresh();
                        }),
                    ),
            )
            .into_any_element()
    }

    pub(super) fn render_story_sidebar(
        &self,
        filtered_stories: &[Entity<StoryContainer>],
        active_filtered_index: Option<usize>,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let mut groups: BTreeMap<
            Option<SharedString>,
            BTreeMap<Option<SharedString>, Vec<(usize, Entity<StoryContainer>)>>,
        > = BTreeMap::new();
        for (filtered_index, story) in filtered_stories.iter().enumerate() {
            let story_data = story.read(cx);
            groups
                .entry(story_data.sidebar_group())
                .or_default()
                .entry(story_data.sidebar_section())
                .or_default()
                .push((filtered_index, story.clone()));
        }
        let show_group_labels = self
            .stories
            .iter()
            .map(|story| story.read(cx).sidebar_group())
            .collect::<BTreeSet<_>>()
            .len()
            > 1;

        let groups = groups.into_iter().map(|(group, sections)| {
            let menus = sections
                .into_iter()
                .map(|(section, stories)| {
                    let story_items = stories
                        .into_iter()
                        .map(|(filtered_index, story)| {
                            let story_data = story.read(cx);
                            let name: SharedString = story_data.display_title(cx).into();
                            let is_active = active_filtered_index == Some(filtered_index);

                            SidebarMenuItem::new(name)
                                .active(is_active)
                                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                                    if let Some(original_index) = this
                                        .stories
                                        .iter()
                                        .position(|candidate| candidate == &story)
                                    {
                                        this.active_index = Some(original_index);
                                    }
                                    this.sync_workbench_active(cx);
                                    cx.notify();
                                }))
                        })
                        .collect::<Vec<_>>();

                    GalleryMenu {
                        gallery: cx.entity().downgrade(),
                        section: section.map(|section| (group.clone(), section)),
                        menu: SidebarMenu::new().children(story_items),
                    }
                })
                .collect::<Vec<_>>();

            SidebarGroup::new(group.filter(|_| show_group_labels).unwrap_or_default())
                .children(menus)
        });

        Sidebar::new("sidebar-gallery")
            .side(gpui_kit::component::Side::Left)
            .w(relative(1.))
            .border_0()
            .header(
                v_flex().w_full().child(
                    div()
                        .bg(cx.theme().sidebar_border)
                        .px_1()
                        .rounded_full()
                        .flex_1()
                        .mx_1()
                        .gap_4()
                        .child(
                            Input::new(&self.search_input)
                                .appearance(false)
                                .cleanable(true),
                        ),
                ),
            )
            .children(groups)
    }
}
