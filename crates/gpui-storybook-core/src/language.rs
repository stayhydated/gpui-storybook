//! Application language and embedded translations, independent of the shell catalog.
use es_fluent::{FluentLocalizerExt as _, FluentMessage};
use es_fluent_manager_embedded::{EmbeddedI18n, EmbeddedInitError};
use gpui_kit::{App, Global};
use std::borrow::Borrow;
use strum::IntoEnumIterator;
use unic_langid::LanguageIdentifier;

/// A selectable application language with a localized display name.
pub trait Language:
    Copy
    + Default
    + std::fmt::Debug
    + Send
    + Sync
    + 'static
    + IntoEnumIterator
    + TryInto<LanguageIdentifier>
    + TryFrom<LanguageIdentifier>
    + FluentMessage
{
}

impl<L> Language for L where
    L: Copy
        + Default
        + std::fmt::Debug
        + Send
        + Sync
        + 'static
        + IntoEnumIterator
        + TryInto<LanguageIdentifier>
        + TryFrom<LanguageIdentifier>
        + FluentMessage
{
}

/// The resolved language passed to the consumer locale adapter.
#[derive(Clone, Copy)]
pub struct CurrentLanguage<L: Language>(pub L);
impl<L: Language> Global for CurrentLanguage<L> {}

struct ConsumerTranslations(EmbeddedI18n);
impl Global for ConsumerTranslations {}

/// Install the application's embedded Fluent catalog for the selected locale.
/// A failed selection leaves the existing translations available.
pub fn install_embedded_locale(
    language: impl Into<LanguageIdentifier>,
    cx: &mut App,
) -> Result<(), EmbeddedInitError> {
    let manager = EmbeddedI18n::try_new_with_language(language)?;
    cx.set_global(ConsumerTranslations(manager));
    Ok(())
}

/// Look up a consumer message. Returns `None` before installation or for a missing key.
pub fn try_localize_message(
    cx: &impl Borrow<App>,
    message: &(impl FluentMessage + ?Sized),
) -> Option<String> {
    cx.borrow()
        .try_global::<ConsumerTranslations>()?
        .0
        .try_localize_message(message)
}
