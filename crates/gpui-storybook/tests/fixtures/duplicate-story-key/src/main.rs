use gpui_kit::{
    App, AppContext as _, Context, FocusHandle, Focusable, IntoElement, Render, Window,
};

mod first {
    use super::*;

    #[derive(gpui_storybook::StoryControls)]
    #[gpui_storybook::story]
    pub struct DuplicateStory {
        focus_handle: FocusHandle,
    }

    impl Focusable for DuplicateStory {
        fn focus_handle(&self, _: &App) -> FocusHandle {
            self.focus_handle.clone()
        }
    }

    impl Render for DuplicateStory {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            gpui_kit::div()
        }
    }

    impl gpui_storybook::Story for DuplicateStory {
        fn title(_: &App) -> String {
            "Duplicate".to_string()
        }

        fn new_view(window: &mut Window, cx: &mut App) -> gpui_kit::Entity<Self> {
            let _ = window;
            cx.new(|cx| Self {
                focus_handle: cx.focus_handle(),
            })
        }
    }
}

mod second {
    use super::*;

    #[derive(gpui_storybook::StoryControls)]
    #[gpui_storybook::story]
    pub struct DuplicateStory {
        focus_handle: FocusHandle,
    }

    impl Focusable for DuplicateStory {
        fn focus_handle(&self, _: &App) -> FocusHandle {
            self.focus_handle.clone()
        }
    }

    impl Render for DuplicateStory {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            gpui_kit::div()
        }
    }

    impl gpui_storybook::Story for DuplicateStory {
        fn title(_: &App) -> String {
            "Duplicate".to_string()
        }

        fn new_view(window: &mut Window, cx: &mut App) -> gpui_kit::Entity<Self> {
            let _ = window;
            cx.new(|cx| Self {
                focus_handle: cx.focus_handle(),
            })
        }
    }
}

fn main() {}
