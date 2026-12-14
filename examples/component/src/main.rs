use gpui_kit::component::{
    Sizable as _,
    button::{Button, ButtonVariants as _},
};
use gpui_kit::{ParentElement as _, Styled as _, div, px, size};
use gpui_storybook::{ConsumerId, StorybookOptions, StorybookWindow};
use gpui_storybook_example_component::i18n::{self, Languages};

#[allow(unused_imports)]
use gpui_storybook_example_component::*;

const CONSUMER_ID: &str = "gpui-storybook-example-component";

fn main() {
    tracing_subscriber::fmt()
        .with_writer(std::io::stderr)
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info")),
        )
        .init();

    gpui_storybook::run_storybook(move |app_cx| {
        let consumer_id = match ConsumerId::new(CONSUMER_ID) {
            Ok(consumer_id) => consumer_id,
            Err(error) => {
                tracing::error!(error = %error, "invalid component example consumer id");
                app_cx.quit();
                return;
            },
        };
        let options = StorybookOptions::new(consumer_id, Languages::default(), i18n::apply_locale);
        let readiness = match gpui_storybook::init(app_cx, options) {
            Ok(readiness) => readiness,
            Err(error) => {
                tracing::error!(
                    error = %error,
                    "failed to initialize component example Storybook"
                );
                app_cx.quit();
                return;
            },
        };

        app_cx
            .spawn(async move |cx| {
                let ready = readiness.await;
                tracing::info!(
                    persistence_status = ?ready.persistence_status,
                    diagnostics = ?ready.diagnostics,
                    "component example preferences are ready"
                );
                if !ready.diagnostics.is_empty() {
                    tracing::warn!(
                        persistence_status = ?ready.persistence_status,
                        diagnostics = ?ready.diagnostics,
                        "component example initialized with preference diagnostics"
                    );
                }

                cx.update(|app_cx| {
                    if let Some(state) = gpui_storybook::try_preference_state(app_cx) {
                        tracing::info!(
                            color_scheme_source = ?state.resolved.color_scheme.source,
                            theme_source = ?state.resolved.theme.source,
                            language_source = ?state.resolved.language.source,
                            resolution_diagnostic_count = state.resolution_diagnostics.len(),
                            "component example preference state applied"
                        );
                    }
                    app_cx.activate(true);

                    gpui_storybook::create_storybook_window(
                        env!("CARGO_PKG_NAME"),
                        move |window, cx| {
                            let all_stories = gpui_storybook::generate_stories(window, cx);
                            for story in &all_stories {
                                if story.read(cx).story_name_label() == Some("WelcomeCard") {
                                    story.update(cx, |story, _| {
                                        story.set_tags(["card", "intro"]);
                                        story.set_example_code("WelcomeCard::example()");
                                    });
                                }
                            }
                            let ui = gpui_storybook::StorybookWindowUi::new()
                                .with_canvas_tool(|state, _, _| {
                                    let state = state.clone();
                                    Button::new("card-preview-size")
                                        .ghost()
                                        .small()
                                        .label("Card")
                                        .tooltip("Preview at 420 × 320")
                                        .on_click(move |_, _, cx| {
                                            state.update(cx, |state, cx| {
                                                state.resize_canvas(size(px(420.), px(320.)), cx)
                                            })
                                        })
                                })
                                .with_panel("Usage", |state, _, cx| {
                                    let code = state.read(cx).active_story().and_then(|item| {
                                        item.read(cx)
                                            .story_name_label()
                                            .map(|name| format!("{name}::example()"))
                                    });
                                    div()
                                        .p_4()
                                        .text_sm()
                                        .child(code.unwrap_or_else(|| "Select a component".into()))
                                });
                            StorybookWindow::new(all_stories).with_ui(ui)
                        },
                        app_cx,
                    );
                });
            })
            .detach();
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn component_scenario_is_available_before_startup() {
        let entry = gpui_storybook::__inventory::iter::<gpui_storybook::__registry::StoryEntry>()
            .find(|entry| entry.name.as_str() == "WelcomeCard")
            .unwrap();
        let prepared = entry.prepare();
        let [scenario] = prepared.scenarios() else {
            panic!("expected one WelcomeCard scenario")
        };
        assert_eq!(scenario.key, "editorial-copy");
        assert_eq!(
            scenario.presentation.viewport,
            gpui_storybook::StoryViewportPreset::Tablet
        );
    }

    #[test]
    fn startup_contract_uses_a_stable_consumer_and_typed_adapter() {
        let consumer = ConsumerId::new(CONSUMER_ID).expect("checked consumer id");
        let options =
            StorybookOptions::new(consumer.clone(), Languages::default(), i18n::apply_locale);
        assert_eq!(options.consumer_id, consumer);
        assert_eq!(options.fallback_language, Languages::default());
    }

    #[gpui_kit::test]
    async fn facade_startup_localizes_the_linked_consumer_module(
        cx: &mut gpui_kit::TestAppContext,
    ) {
        cx.executor().allow_parking();
        let readiness = cx.update(|cx| {
            let consumer = ConsumerId::new("gpui-storybook-component-i18n-test")
                .expect("checked test consumer id");
            gpui_storybook::init(
                cx,
                StorybookOptions::new(consumer, Languages::default(), i18n::apply_locale)
                    .with_persistence(gpui_storybook::PersistenceMode::Disabled)
                    .with_overrides(gpui_storybook::PreferenceOverrides {
                        language: Some(Languages::Fr),
                        ..Default::default()
                    }),
            )
            .expect("facade startup should initialize")
        });
        let ready = readiness.await;
        assert!(ready.diagnostics.is_empty());

        let title = cx.update(|cx| {
            gpui_storybook::try_localize_message(
                cx,
                &gpui_storybook_example_component::StoryItems::Title,
            )
        });
        assert_eq!(title.as_deref(), Some("Titre"));
    }
}
