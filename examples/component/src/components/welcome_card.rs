use gpui_kit::component::ActiveTheme as _;
use gpui_kit::{
    App, IntoElement, ParentElement as _, RenderOnce, SharedString, Styled as _, Window, div, px,
};

#[derive(gpui_storybook::ComponentStory, IntoElement)]
#[storybook(
    title = gpui_storybook::try_localize_message(cx, &crate::StoryItems::Title)
        .unwrap_or_else(|| "Title".into()),
    description = String::from("A quiet editorial card registered without a custom story view"),
    section = crate::StorySection::Intro,
    example = WelcomeCard::example(),
    scenarios = WelcomeCard::scenarios(),
)]
pub struct WelcomeCard {
    #[storybook(control(category = "Content"))]
    eyebrow: SharedString,
    #[storybook(control(category = "Content"))]
    title: SharedString,
    #[storybook(control(category = "Content"))]
    message: SharedString,
}

impl WelcomeCard {
    pub fn new(
        eyebrow: impl Into<SharedString>,
        title: impl Into<SharedString>,
        message: impl Into<SharedString>,
    ) -> Self {
        Self {
            eyebrow: eyebrow.into(),
            title: title.into(),
            message: message.into(),
        }
    }

    pub fn example() -> Self {
        Self::new(
            "Residency",
            "Component registration should feel invisible.",
            "Storybook owns the wrapper view; the component only owns its own markup and data.",
        )
    }

    pub fn scenarios() -> Vec<gpui_storybook::StoryScenario> {
        vec![
            gpui_storybook::StoryScenario::new("editorial-copy", "Editorial copy")
                .viewport(gpui_storybook::StoryViewportPreset::Tablet)
                .description(
                    "Applies a named control case to a freshly recreated component wrapper.",
                )
                .control(
                    "eyebrow",
                    gpui_storybook::ControlValue::Text("Scenario".to_owned()),
                )
                .step(gpui_storybook::StoryScenarioStep::new(
                    "Settle the edited component",
                    gpui_storybook::StoryInteractionStep::WaitFrames { count: 1 },
                )),
        ]
    }
}

impl RenderOnce for WelcomeCard {
    fn render(self, _: &mut Window, cx: &mut App) -> impl gpui_kit::IntoElement {
        div()
            .p_6()
            .max_w(px(520.))
            .border_1()
            .border_color(cx.theme().border)
            .rounded(cx.theme().radius_lg)
            .bg(cx.theme().secondary)
            .text_color(cx.theme().foreground)
            .child(div().text_sm().child(self.eyebrow))
            .child(
                div()
                    .mt_3()
                    .text_xl()
                    .font_weight(gpui_kit::FontWeight::BOLD)
                    .child(self.title),
            )
            .child(
                div()
                    .mt_2()
                    .text_sm()
                    .text_color(cx.theme().muted_foreground)
                    .child(self.message),
            )
    }
}
