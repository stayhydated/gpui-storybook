//! Window-scoped Storybook workbench state and UI.

use crate::{
    automation::{
        SharedStorybookAutomation, StoryControlsSnapshot, StoryScenarioRunSnapshot,
        StorybookAutomationError,
    },
    controls::{ControlKind, ControlSpec, ControlTarget, ControlValue},
    presentation::{StoryCanvasBackground, StoryPresentation, StoryViewportPreset},
    story::{ContainerEvent, StoryContainer, StoryScenario},
    theme_workbench::ThemeDraft,
};
use gpui_kit::assets::IconName;
use gpui_kit::component::{
    ActiveTheme as _, Disableable as _, ElementExt as _, Icon, Sizable as _, StyledExt as _,
    button::{Button, ButtonVariants as _},
    checkbox::Checkbox,
    clipboard::Clipboard,
    color_picker::{ColorPicker, ColorPickerEvent, ColorPickerState},
    dock::{BasePanel, Panel, PanelControl, PanelEvent, PanelInfo, PanelState},
    h_flex,
    input::{Input, InputEvent, InputState, NumberInput},
    link::Link,
    menu::DropdownMenu as _,
    scroll::ScrollableElement as _,
    searchable_list::SearchableListItem,
    select::{Select, SelectEvent, SelectState},
    slider::{Slider, SliderEvent, SliderState},
    tab::{Tab, TabBar},
    v_flex,
};
use gpui_kit::{
    Action, AnyElement, App, AppContext as _, ClipboardItem, Context, Entity, EntityId,
    EventEmitter, FocusHandle, Focusable, InteractiveElement as _, IntoElement, KeyBinding,
    OperatingSystem, ParentElement as _, Pixels, Render, ScrollEvent, ScrollHandle, SharedString,
    Size, Styled as _, Subscription, Window, div, point, prelude::FluentBuilder as _, px, size,
};
use serde::{Deserialize, Serialize};
#[cfg(not(target_family = "wasm"))]
use std::path::Path;
use std::{collections::BTreeMap, rc::Rc};

mod actions;
mod controls;
mod inspect;
mod panel;
mod performance;
mod recorder;
mod render;
mod scenarios;
mod state;
mod theme;
#[cfg(feature = "capture")]
mod visual;

#[cfg(test)]
use actions::{format_key_binding, is_story_scoped_action, story_scoped_actions};
use panel::{
    ControlEditor, ScenarioRunState, SelectControlOption, SelectViewport, StoryVariantOption,
    StoryWorkbenchPanelState, story_source_url,
};
pub use state::{WorkbenchState, WorkbenchTab};

/// Developer workbench for controls, themes, inspection, actions,
/// fresh story scenarios, and opt-in performance telemetry.
pub struct StoryWorkbench {
    layout: WorkbenchLayout,
    pub(crate) panels: Vec<(SharedString, crate::storybook_window_ui::WorkshopBuilder)>,
    focus_handle: FocusHandle,
    state: Entity<WorkbenchState>,
    variant_select: Entity<SelectState<Vec<StoryVariantOption>>>,
    variant_options: Vec<StoryVariantOption>,
    pub(crate) selected_tab: WorkbenchTab,
    category: Option<String>,
    tab_scroll_handle: ScrollHandle,
    editor_story: Option<(EntityId, u64)>,
    editors: BTreeMap<String, ControlEditor>,
    editor_subscriptions: Vec<Subscription>,
    story_subscription: Option<Subscription>,
    _variant_subscription: Subscription,
    _state_subscription: Subscription,
    theme_draft: ThemeDraft,
    theme_search: Entity<InputState>,
    theme_editors: BTreeMap<String, Entity<ColorPickerState>>,
    theme_subscriptions: Vec<Subscription>,
    scenario_run: Option<ScenarioRunState>,
    suite_running: bool,
    pub(crate) history: Vec<String>,
    recorder: recorder::Recorder,
    paused: Option<(
        usize,
        gpui_storybook_automation_gpui::interaction::StepContinuation,
    )>,
    suite: Option<crate::automation::StorySuiteReport>,
    #[cfg(feature = "capture")]
    review: visual::Review,
    #[cfg(feature = "capture")]
    wipe: Entity<SliderState>,
    last_error: Option<SharedString>,
}

#[derive(Clone, Copy, Eq, PartialEq)]
enum WorkbenchLayout {
    Standalone,
    Compact,
    Regular,
    Wide,
}

impl StoryWorkbench {
    #[cfg(feature = "capture")]
    pub(crate) fn visual_selected(&self) -> bool {
        self.selected_tab == WorkbenchTab::Visual
    }
    pub(crate) fn in_gallery(mut self) -> Self {
        self.layout = WorkbenchLayout::Regular;
        self
    }

    pub(crate) fn variant_selector(&self) -> Option<AnyElement> {
        (!self.variant_options.is_empty()).then(|| {
            div()
                .debug_selector(|| "workbench-variant-select".to_owned())
                .child(Select::new(&self.variant_select).xsmall().w_full())
                .into_any_element()
        })
    }

    pub(crate) fn is_running(&self) -> bool {
        self.suite_running || matches!(self.scenario_run, Some(ScenarioRunState::Running { .. }))
    }
}

#[cfg(test)]
mod tests;
