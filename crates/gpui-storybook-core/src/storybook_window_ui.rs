use gpui_kit::{AnyElement, App, Entity, IntoElement, MenuItem, Window};

use crate::story::StoryContainer;
use crate::workbench::WorkbenchState;
use std::rc::Rc;

type Decorator = Rc<dyn Fn(&str, AnyElement, &mut Window, &mut App) -> AnyElement>;
type Fixture = Rc<dyn Fn(&str, &mut Window, &mut App) -> Box<dyn std::any::Any>>;

#[derive(Default)]
struct StoryHooks {
    decorators: Vec<Decorator>,
    fixtures: Vec<Fixture>,
}
impl gpui_kit::Global for StoryHooks {}

/// Wrap every story inside its canvas. Register in `#[story_init]` so portable
/// and interactive hosts use the same wrappers. The first wrapper is innermost.
pub fn register_story_decorator<E: IntoElement>(
    cx: &mut App,
    decorate: impl Fn(&str, AnyElement, &mut Window, &mut App) -> E + 'static,
) {
    cx.default_global::<StoryHooks>()
        .decorators
        .push(Rc::new(move |key, view, w, cx| {
            decorate(key, view, w, cx).into_any_element()
        }));
}

/// Run setup before each concrete view constructor. The returned guard is
/// dropped on remount or container release. Use its `Drop` for teardown.
pub fn register_story_fixture<T: 'static>(
    cx: &mut App,
    setup: impl Fn(&str, &mut Window, &mut App) -> T + 'static,
) {
    cx.default_global::<StoryHooks>()
        .fixtures
        .push(Rc::new(move |class, w, cx| Box::new(setup(class, w, cx))));
}

pub(crate) fn fixtures(
    class: &str,
    window: &mut Window,
    cx: &mut App,
) -> Vec<Box<dyn std::any::Any>> {
    let Some(hooks) = cx.try_global::<StoryHooks>() else {
        return Vec::new();
    };
    hooks
        .fixtures
        .clone()
        .into_iter()
        .map(|setup| setup(class, window, cx))
        .collect()
}

pub(crate) fn decorate(
    key: &str,
    view: AnyElement,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let Some(hooks) = cx.try_global::<StoryHooks>() else {
        return view;
    };
    hooks
        .decorators
        .clone()
        .into_iter()
        .fold(view, |view, wrap| wrap(key, view, window, cx))
}

pub type AppMenuItemsBuilder = Rc<dyn Fn(&App) -> Vec<MenuItem>>;
pub type TitleBarItemsBuilder = Rc<dyn Fn(&mut Window, &mut App) -> AnyElement>;
pub(crate) type WorkshopBuilder =
    Rc<dyn Fn(&Entity<WorkbenchState>, &mut Window, &mut App) -> AnyElement>;

#[derive(Clone, Default)]
pub struct StorybookWindowUi {
    pub(crate) app_menu_items: Option<AppMenuItemsBuilder>,
    pub(crate) title_bar_items: Option<TitleBarItemsBuilder>,
    pub(crate) tools: Vec<WorkshopBuilder>,
    pub(crate) panels: Vec<(gpui_kit::SharedString, WorkshopBuilder)>,
}

impl StorybookWindowUi {
    /// Append a native tool to the Canvas toolbar. Read window-local selection
    /// from the supplied state; keep custom globals in an application entity.
    pub fn with_canvas_tool<E: IntoElement>(
        mut self,
        render: impl Fn(&Entity<WorkbenchState>, &mut Window, &mut App) -> E + 'static,
    ) -> Self {
        self.tools.push(Rc::new(move |state, window, cx| {
            render(state, window, cx).into_any_element()
        }));
        self
    }

    /// Append a named native tab after the built-in workbench tabs.
    pub fn with_panel<E: IntoElement>(
        mut self,
        title: impl Into<gpui_kit::SharedString>,
        render: impl Fn(&Entity<WorkbenchState>, &mut Window, &mut App) -> E + 'static,
    ) -> Self {
        self.panels.push((
            title.into(),
            Rc::new(move |state, window, cx| render(state, window, cx).into_any_element()),
        ));
        self
    }

    pub fn new() -> Self {
        Self::default()
    }

    pub fn with_app_menu_items<F>(mut self, build: F) -> Self
    where
        F: Fn(&App) -> Vec<MenuItem> + 'static,
    {
        self.app_menu_items = Some(Rc::new(build));
        self
    }

    pub fn with_title_bar_items<F, E>(mut self, render: F) -> Self
    where
        E: IntoElement,
        F: Fn(&mut Window, &mut App) -> E + 'static,
    {
        self.title_bar_items = Some(Rc::new(move |window, cx| {
            render(window, cx).into_any_element()
        }));
        self
    }
}

/// Stories and window-level presentation used by [`create_storybook_window`].
///
/// Construct this in the window callback after generating stories.
///
/// [`create_storybook_window`]: crate::story::create_storybook_window
pub struct StorybookWindow {
    pub(crate) stories: Vec<Entity<StoryContainer>>,
    pub(crate) ui: StorybookWindowUi,
}

impl StorybookWindow {
    /// Creates a standard Storybook window from generated stories.
    pub fn new(stories: Vec<Entity<StoryContainer>>) -> Self {
        Self {
            stories,
            ui: StorybookWindowUi::default(),
        }
    }

    /// Adds application-owned menu and title-bar content.
    pub fn with_ui(mut self, ui: StorybookWindowUi) -> Self {
        self.ui = ui;
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui_kit::{ParentElement as _, div};

    #[gpui_kit::test]
    fn window_ui_and_wrapper_preserve_custom_builders(cx: &mut App) {
        let default_ui = StorybookWindowUi::new();
        assert!(default_ui.app_menu_items.is_none());
        assert!(default_ui.title_bar_items.is_none());

        let ui = default_ui
            .with_app_menu_items(|_| Vec::new())
            .with_title_bar_items(|_, _| div().child("Custom"));
        assert!(
            ui.app_menu_items
                .as_ref()
                .expect("menu builder should exist")(cx)
            .is_empty()
        );
        assert!(ui.title_bar_items.is_some());

        let wrapper = StorybookWindow::new(Vec::new()).with_ui(ui);
        assert!(wrapper.stories.is_empty());
        assert!(wrapper.ui.app_menu_items.is_some());
        assert!(wrapper.ui.title_bar_items.is_some());
    }
}
