use iso_types::iso_locale;

es_fluent_manager_embedded::define_i18n_module!();

// Preserve the native language names used by the Storybook language picker.
#[iso_locale(custom)]
pub enum Languages {}

/// Applies Storybook's resolved locale to this example's GPUI Fluent manager.
pub fn apply_locale(
    language: Languages,
    cx: &mut gpui_kit::App,
) -> Result<(), es_fluent_manager_embedded::EmbeddedInitError> {
    let _linked_module = &GPUI_STORYBOOK_EXAMPLE_STORY_I18N_MODULE;
    gpui_storybook::install_embedded_locale(language, cx)
}

#[cfg(test)]
mod tests {
    use super::*;
    use es_fluent::FluentLocalizerExt as _;
    use es_fluent_manager_embedded::EmbeddedI18n;
    use iso_types::VariantArray as _;

    #[test]
    fn embedded_language_picker_preserves_autonyms() {
        assert_eq!(Languages::default(), Languages::En);
        assert_eq!(Languages::VARIANTS.len(), 3);
        for (current, title) in [
            (Languages::En, "Title"),
            (Languages::Fr, "Titre"),
            (Languages::Zh, "标题"),
        ] {
            // Use the same selection policy as apply_locale: the independent
            // shell catalog need not contain every locale the example supports.
            let i18n = EmbeddedI18n::try_new_with_language(current)
                .expect("example ships resources for all three languages");
            assert_eq!(
                i18n.try_localize_message(&crate::stories::hello::StoryItems::Title)
                    .as_deref(),
                Some(title)
            );
            assert_eq!(i18n.localize_message(&Languages::En), "English");
            assert_eq!(i18n.localize_message(&Languages::Fr), "français");
            assert_eq!(i18n.localize_message(&Languages::Zh), "中文");
        }
    }
}
