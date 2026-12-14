use crate::{
    automation::{
        SharedStorybookAutomation, StoryCurrentSnapshot, StoryScreenshotRequest, StorySnapshot,
        StorybookAutomationCommand, StorybookAutomationCommandReceiver, StorybookAutomationError,
        default_storybook_automation, schedule_story_capture, set_capture_target_size,
        story_snapshots_from_containers, validate_capture_target_size,
    },
    capture_region::capture_route_story_key,
    presentation::{StoryCanvasBackground, StoryViewportPreset},
    story::StoryContainer,
    workbench::{StoryWorkbench, WorkbenchState, WorkbenchTab},
};
use gpui_kit::assets::IconName;
use gpui_kit::component::{
    ActiveTheme as _, ElementExt as _, Icon, Sizable as _, StyledExt as _,
    button::{Button, ButtonVariants as _},
    h_flex,
    input::{Input, InputEvent, InputState},
    menu::{DropdownMenu as _, PopupMenuItem},
    resizable::{h_resizable, resizable_panel, v_resizable},
    scroll::ScrollableElement as _,
    sidebar::{Sidebar, SidebarGroup, SidebarMenu, SidebarMenuItem},
    v_flex,
};
use gpui_kit::prelude::{
    Context, FluentBuilder as _, InteractiveElement as _, IntoElement, ParentElement as _, Render,
    Styled as _,
};
use gpui_kit::{
    AnyElement, App, AppContext as _, ClickEvent, Entity, Focusable as _, Hsla, Pixels,
    SharedString, StyleRefinement, Subscription, Window, div, px, relative, rgb,
};
use std::collections::{BTreeMap, BTreeSet};

/// Searchable gallery with a centered story canvas and a resizable workbench
/// docked below the preview or on its right.
/// Search by title, group, section, variant label, registration key or tag.
/// Selection activates the matching story member, including fresh scenario
/// instances. Explicit navigation clears a filter that hides the new selection.
pub struct Gallery {
    stories: Vec<Entity<StoryContainer>>,
    active_index: Option<usize>,
    activated_story: Option<Entity<StoryContainer>>,
    left_sidebar_visible: bool,
    workbench_visible: bool,
    dock_right: bool,
    left_sidebar_width: Pixels,
    right_sidebar_width: Pixels,
    bottom_height: Pixels,
    focus_mode: bool,
    preview_focus: gpui_kit::FocusHandle,
    toolbar_focus: gpui_kit::FocusHandle,
    workspace: gpui_storybook_preferences::WorkspacePreferences,
    palette: workspace::Palette,
    naming: Entity<InputState>,
    save_dialog: bool,
    preview_error: Option<SharedString>,
    docs: bool,
    guides: guides::Guide,
    tools: Vec<crate::storybook_window_ui::WorkshopBuilder>,
    search_input: Entity<InputState>,
    automation: Option<SharedStorybookAutomation>,
    workbench_state: Entity<WorkbenchState>,
    workbench: Entity<StoryWorkbench>,

    _subscriptions: Vec<Subscription>,
}

const DEFAULT_LEFT_SIDEBAR_WIDTH: Pixels = px(248.);
const DEFAULT_RIGHT_SIDEBAR_WIDTH: Pixels = px(360.);

pub(crate) fn accent(cx: &App) -> Hsla {
    rgb(if cx.theme().mode.is_dark() {
        0x63baff
    } else {
        0x0776cb
    })
    .into()
}

fn surface(cx: &App) -> Hsla {
    cx.theme()
        .background
        .blend(accent(cx).opacity(if cx.theme().mode.is_dark() {
            0.06
        } else {
            0.035
        }))
}

impl Gallery {
    pub(crate) fn install_extensions(
        &mut self,
        ui: &crate::storybook_window_ui::StorybookWindowUi,
        cx: &mut App,
    ) {
        self.tools.clone_from(&ui.tools);
        self.workbench
            .update(cx, |panel, _| panel.panels.clone_from(&ui.panels));
    }
    pub fn new(
        initial_stories: Vec<Entity<StoryContainer>>,
        init_story_name: Option<&str>,
        automation: Option<SharedStorybookAutomation>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        Self::new_with_host(
            initial_stories,
            init_story_name,
            automation,
            true,
            window,
            cx,
        )
    }

    pub(crate) fn new_without_automation_host(
        initial_stories: Vec<Entity<StoryContainer>>,
        init_story_name: Option<&str>,
        automation: Option<SharedStorybookAutomation>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        Self::new_with_host(
            initial_stories,
            init_story_name,
            automation,
            false,
            window,
            cx,
        )
    }

    fn new_with_host(
        initial_stories: Vec<Entity<StoryContainer>>,
        init_story_name: Option<&str>,
        automation: Option<SharedStorybookAutomation>,
        attach_automation_host: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let command_receiver = if attach_automation_host {
            automation
                .as_ref()
                .and_then(|automation| automation.take_command_receiver())
        } else {
            None
        };
        let automation = if attach_automation_host && command_receiver.is_none() {
            None
        } else {
            automation
        };
        let search_input =
            cx.new(|cx_input| InputState::new(window, cx_input).placeholder("Find stories…"));
        let workbench_state =
            cx.new(|cx| WorkbenchState::new_with_automation(None, automation.clone(), cx));
        let workbench = cx.new(|cx| {
            StoryWorkbench::new(workbench_state.clone(), WorkbenchTab::Controls, window, cx)
                .in_gallery()
        });
        let palette = workspace::Palette::new(window, cx);
        let naming = cx.new(|cx| InputState::new(window, cx).placeholder("Preset name"));
        let subscriptions = vec![
            cx.subscribe(&palette.input, |this, _, event: &InputEvent, cx| {
                if matches!(event, InputEvent::Change) {
                    this.palette.index = 0;
                    cx.notify();
                }
            }),
            cx.subscribe_in(
                &naming,
                window,
                |this, _, event: &InputEvent, window, cx| {
                    if matches!(event, InputEvent::PressEnter { .. }) {
                        this.save_preset(window, cx);
                    }
                },
            ),
            cx.subscribe(
                &workbench,
                |this, _, _: &gpui_kit::component::dock::PanelEvent, cx| {
                    #[cfg(feature = "capture")]
                    if this.workbench.read(cx).visual_selected() {
                        this.guides = guides::Guide::Off;
                    }
                    this.save_layout(cx);
                    cx.notify();
                },
            ),
            cx.subscribe(&search_input, |this, _, event, cx| {
                if !matches!(event, InputEvent::Change) {
                    return;
                }
                if !this.selection_matches_filter(cx) {
                    let matches = this.filtered_indices(cx);
                    if !this.active_index.is_some_and(|i| matches.contains(&i)) {
                        this.active_index = matches.first().copied();
                    }
                    this.sync_workbench_active(cx);
                    this.confirm_active_story(cx);
                }
                cx.notify();
            }),
            cx.observe_in(&workbench_state, window, |this, state, window, cx| {
                if this.activated_story != state.read(cx).active_story() {
                    // A manual change in the Variant selector can also leave the filter.
                    this.reveal_selection(window, cx);
                }
                this.sync_story_activation(window, cx);
                this.remember_selection(cx);
                if let Some(automation) = &this.automation {
                    let selected = state.read(cx).active_story();
                    let key = selected
                        .as_ref()
                        .and_then(|story| story.read(cx).story_key_label());
                    // A viewport or focus notification isn't navigation. Keep
                    // the full section route until the concrete member changes.
                    if automation
                        .current_story()
                        .story
                        .as_ref()
                        .map(|s| s.key.as_str())
                        != key
                    {
                        this.confirm_active_story(cx);
                    }
                }
                cx.notify();
            }),
        ];

        let mut this = Self {
            search_input,
            stories: initial_stories.clone(),
            activated_story: None,
            active_index: if initial_stories.is_empty() {
                None
            } else {
                Some(0)
            },
            left_sidebar_visible: true,
            workbench_visible: true,
            dock_right: false,
            left_sidebar_width: DEFAULT_LEFT_SIDEBAR_WIDTH,
            right_sidebar_width: DEFAULT_RIGHT_SIDEBAR_WIDTH,
            bottom_height: (window.viewport_size().height * 0.30).clamp(px(154.), px(272.)),
            focus_mode: false,
            preview_focus: cx.focus_handle(),
            toolbar_focus: cx.focus_handle(),
            workspace: crate::preferences::try_state(cx)
                .map(|state| state.saved.workspace.as_ref().clone())
                .unwrap_or_default(),
            palette,
            naming,
            save_dialog: false,
            preview_error: None,
            docs: false,
            guides: guides::Guide::Off,
            tools: Vec::new(),
            automation,
            workbench_state,
            workbench,
            _subscriptions: subscriptions,
        };

        this.sync_automation_stories(cx);
        this.sync_workbench_active(cx);
        this.restore_workspace(cx);
        if let Some(name) = init_story_name {
            this.set_active_story(name, cx);
        }
        this.sync_story_activation(window, cx);
        this.confirm_active_story(cx);
        #[cfg(not(target_family = "wasm"))]
        if let Ok(link) = std::env::var("GPUI_STORYBOOK_PREVIEW") {
            this.load_preview(&link, window, cx);
        }
        if let Some(command_receiver) = command_receiver {
            this.attach_automation_host(command_receiver, window, cx);
        }

        this
    }
}

mod automation;
mod capture;
mod failures;
mod guides;
pub(crate) mod inspection;
pub use inspection::record_story_event;
mod layout;
mod preview;
mod selection;
mod source;
mod toolbar;
mod view;
mod workspace;

#[cfg(test)]
mod tests;
