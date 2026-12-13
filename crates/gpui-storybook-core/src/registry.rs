use crate::catalog::StaticControlSpec;
use crate::story::{Story, StoryContainer, StoryScenario};
use gpui_kit::{App, Entity, Window};
use serde::Serialize;
use std::borrow::Borrow;

/// Documentation and control metadata captured at story registration time.
///
/// This is deliberately static: a story's localized title, description, and
/// control defaults can depend on a live [`gpui_kit::App`] and therefore belong to
/// a live story instance. The static catalog uses this value for source
/// documentation and control shape metadata that macros can obtain without
/// constructing a story.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct StoryAutodoc {
    docs: &'static str,
    controls: &'static [StaticControlSpec],
}

impl StoryAutodoc {
    /// Creates static documentation metadata for one registered story.
    pub const fn new(docs: &'static str, controls: &'static [StaticControlSpec]) -> Self {
        Self { docs, controls }
    }

    /// Returns the Rust documentation captured from the story declaration.
    pub const fn docs(self) -> &'static str {
        self.docs
    }

    /// Returns control shape metadata captured from marked story fields.
    pub const fn controls(self) -> &'static [StaticControlSpec] {
        self.controls
    }
}

/// Stable runtime key for a registered story.
///
/// Keys are globally scoped to the registering crate and story type using the
/// format `{crate-name}-{story-name}`. Unlike story titles, keys are not
/// localized and are suitable for automation and capture routes.
#[derive(
    Clone,
    Copy,
    Debug,
    Eq,
    Hash,
    Ord,
    PartialEq,
    PartialOrd,
    derive_more::AsRef,
    derive_more::Display,
    derive_more::From,
)]
#[as_ref(forward)]
#[display("{_0}")]
pub struct StoryKey(&'static str);

impl StoryKey {
    /// Creates a story key from a static registration label.
    pub const fn new(value: &'static str) -> Self {
        Self(value)
    }

    /// Returns the stable story key.
    pub const fn as_str(self) -> &'static str {
        self.0
    }
}

impl Borrow<str> for StoryKey {
    fn borrow(&self) -> &str {
        self.0
    }
}

/// Story-local identity for a registered story.
///
/// This is the struct name used for sorting and `disable_story` matching. Use
/// [`StoryKey`] when an automation or capture workflow needs a stable global
/// identity.
#[derive(
    Clone,
    Copy,
    Debug,
    Eq,
    Hash,
    Ord,
    PartialEq,
    PartialOrd,
    derive_more::AsRef,
    derive_more::Display,
    derive_more::From,
)]
#[as_ref(forward)]
#[display("{_0}")]
pub struct StoryName(&'static str);

impl StoryName {
    /// Creates a story name from a static registration label.
    pub const fn new(value: &'static str) -> Self {
        Self(value)
    }

    /// Returns the registered story name.
    pub const fn as_str(self) -> &'static str {
        self.0
    }
}

impl Borrow<str> for StoryName {
    fn borrow(&self) -> &str {
        self.0
    }
}

/// Stable identity for a declared story section.
#[derive(
    Clone,
    Copy,
    Debug,
    Eq,
    Hash,
    Ord,
    PartialEq,
    PartialOrd,
    derive_more::AsRef,
    derive_more::Display,
    derive_more::From,
)]
#[as_ref(forward)]
#[display("{_0}")]
pub struct StorySectionName(&'static str);

impl StorySectionName {
    /// Creates a section name from a static registration label.
    pub const fn new(value: &'static str) -> Self {
        Self(value)
    }

    /// Returns the declared section name.
    pub const fn as_str(self) -> &'static str {
        self.0
    }
}

impl Borrow<str> for StorySectionName {
    fn borrow(&self) -> &str {
        self.0
    }
}

/// Typed registration metadata copied from the inventory registry into runtime
/// story containers.
///
/// This keeps story identity, declared section, and source location together so
/// automation, capture, and integrations do not need to coordinate separate
/// string fields by hand.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct RegisteredStoryMetadata {
    key: StoryKey,
    name: StoryName,
    section: Option<StorySectionName>,
    crate_name: &'static str,
    crate_dir: &'static str,
    source_file: &'static str,
    source_line: u32,
}

impl RegisteredStoryMetadata {
    /// Creates registration metadata from typed registry values.
    pub const fn new(
        key: StoryKey,
        name: StoryName,
        section: Option<StorySectionName>,
        crate_name: &'static str,
        crate_dir: &'static str,
        source_file: &'static str,
        source_line: u32,
    ) -> Self {
        Self {
            key,
            name,
            section,
            crate_name,
            crate_dir,
            source_file,
            source_line,
        }
    }

    /// Returns this story's stable machine key.
    pub const fn key(self) -> StoryKey {
        self.key
    }

    /// Returns the registered story type name.
    pub const fn name(self) -> StoryName {
        self.name
    }

    /// Returns the declared registration section, if any.
    pub const fn section(self) -> Option<StorySectionName> {
        self.section
    }

    /// Returns the crate package name that registered the story.
    pub const fn crate_name(self) -> &'static str {
        self.crate_name
    }

    /// Returns the manifest directory of the crate that registered the story.
    pub const fn crate_dir(self) -> &'static str {
        self.crate_dir
    }

    /// Returns the source file recorded by the registration macro.
    pub const fn source_file(self) -> &'static str {
        self.source_file
    }

    /// Returns the source line recorded by the registration macro.
    pub const fn source_line(self) -> u32 {
        self.source_line
    }
}

/// One evaluation of a story's scenarios, paired with its concrete constructor.
/// Preparing does not create a view, open a window, or run application hooks.
pub struct PreparedStory {
    scenarios: Vec<StoryScenario>,
    build: fn(&mut Window, &mut App, Vec<StoryScenario>) -> Entity<StoryContainer>,
}

impl PreparedStory {
    pub fn for_story<S: Story>() -> Self {
        Self {
            scenarios: S::scenarios(),
            build: StoryContainer::panel_with_scenarios::<S>,
        }
    }

    /// Inspect initial controls and presentation before choosing the window size.
    pub fn scenarios(&self) -> &[StoryScenario] {
        &self.scenarios
    }

    /// Construct a single view with the same scenarios used for planning.
    pub fn create(self, window: &mut Window, cx: &mut App) -> Entity<StoryContainer> {
        (self.build)(window, cx, self.scenarios)
    }
}

/// Entry type for story registration.
pub struct StoryEntry {
    pub key: StoryKey,
    pub name: StoryName,
    pub section: Option<StorySectionName>,
    pub section_order: Option<usize>,
    prepare: fn() -> PreparedStory,
    pub crate_name: &'static str,
    pub crate_dir: &'static str,
    pub file: &'static str,
    pub line: u32,
    autodoc: StoryAutodoc,
    source_preview: Option<&'static str>,
}

/// Compile-time source provenance for a registered story.
///
/// Registration macros use this value to keep package and source-location
/// fields together when constructing a [`StoryEntry`].
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct StoryRegistrationSource {
    crate_name: &'static str,
    crate_dir: &'static str,
    file: &'static str,
    line: u32,
}

impl StoryRegistrationSource {
    /// Creates source provenance from compile-time Cargo and Rust macros.
    pub const fn new(
        crate_name: &'static str,
        crate_dir: &'static str,
        file: &'static str,
        line: u32,
    ) -> Self {
        Self {
            crate_name,
            crate_dir,
            file,
            line,
        }
    }
}

impl StoryEntry {
    /// Creates a registry entry while keeping macro call sites string-oriented.
    pub const fn new(
        key: &'static str,
        name: &'static str,
        section: Option<&'static str>,
        section_order: Option<usize>,
        prepare: fn() -> PreparedStory,
        source: StoryRegistrationSource,
    ) -> Self {
        let section = match section {
            Some(section) => Some(StorySectionName::new(section)),
            None => None,
        };

        Self {
            key: StoryKey::new(key),
            name: StoryName::new(name),
            section,
            section_order,
            prepare,
            crate_name: source.crate_name,
            crate_dir: source.crate_dir,
            file: source.file,
            line: source.line,
            autodoc: StoryAutodoc::new("", &[]),
            source_preview: None,
        }
    }

    /// Resolve the scenario declarations for one instance without creating it.
    pub fn prepare(&self) -> PreparedStory {
        (self.prepare)()
    }

    /// Adds static documentation and control metadata to a registry entry.
    pub const fn with_autodoc(self, autodoc: StoryAutodoc) -> Self {
        Self { autodoc, ..self }
    }

    /// Embed the registration declaration for Docs without runtime source access.
    pub const fn with_source_preview(self, source: &'static str) -> Self {
        Self {
            source_preview: Some(source),
            ..self
        }
    }

    pub const fn source_preview(&self) -> Option<&'static str> {
        self.source_preview
    }

    /// Returns this story's stable machine key.
    pub const fn key(&self) -> StoryKey {
        self.key
    }

    /// Returns the typed identity and source metadata that should be copied
    /// into runtime [`StoryContainer`] values. Static autodocs are available
    /// separately through [`StoryEntry::autodoc`].
    pub const fn metadata(&self) -> RegisteredStoryMetadata {
        RegisteredStoryMetadata::new(
            self.key,
            self.name,
            self.section,
            self.crate_name,
            self.crate_dir,
            self.file,
            self.line,
        )
    }

    /// Returns the static documentation and control metadata captured for this
    /// entry.
    pub const fn autodoc(&self) -> StoryAutodoc {
        self.autodoc
    }
}

impl From<&StoryEntry> for RegisteredStoryMetadata {
    fn from(entry: &StoryEntry) -> Self {
        entry.metadata()
    }
}

inventory::collect!(StoryEntry);

/// Expose the same inventory to Frame Capture without registering a second
/// constructor. Static routes use the Rust name; localized titles, filtering
/// and substory discovery require a live gallery.
#[cfg(feature = "capture")]
impl frame_capture_routes::CaptureRouteRegistration for StoryEntry {
    fn spec(&self) -> frame_capture::RouteSpec {
        frame_capture::RouteSpec::new(
            self.key.as_str(),
            self.name.as_str(),
            frame_capture::PixelSize::new(
                crate::automation::DEFAULT_STORY_CAPTURE_WIDTH,
                crate::automation::DEFAULT_STORY_CAPTURE_HEIGHT,
            ),
        )
    }
}

/// Export sorted, unfiltered root routes for offline Frame Capture clients.
/// Rejects duplicate registered keys before producing a catalog.
#[cfg(feature = "capture")]
pub fn static_capture_catalog()
-> Result<frame_capture::CaptureRouteCatalog, frame_capture_routes::RegisteredRouteError> {
    use frame_capture_routes::CaptureRouteRegistration as _;
    frame_capture_routes::validate_registered_routes_for::<StoryEntry>()?;
    let routes = frame_capture_routes::registered_routes_for::<StoryEntry>();
    Ok(frame_capture::CaptureRouteCatalog::from_specs(
        routes.into_iter().map(|entry| entry.spec()),
    ))
}

/// Entry type for init function registration
pub struct InitEntry {
    pub init_fn: fn(&mut ::gpui_kit::App),
    pub fn_name: &'static str,
    pub file: &'static str,
    pub line: u32,
}

inventory::collect!(InitEntry);

#[cfg(test)]
mod tests {
    use super::{
        PreparedStory, RegisteredStoryMetadata, StoryEntry, StoryKey, StoryName,
        StoryRegistrationSource, StorySectionName,
    };

    fn unused_create_fn() -> PreparedStory {
        unreachable!("story creation is not used in this test");
    }

    #[test]
    fn story_key_exposes_registered_label() {
        let key = StoryKey::new("gpui-storybook-example-story-ButtonStory");
        let key_ref: &str = key.as_ref();
        let borrowed: &str = std::borrow::Borrow::borrow(&key);

        assert_eq!(key.as_str(), "gpui-storybook-example-story-ButtonStory");
        assert_eq!(key.to_string(), "gpui-storybook-example-story-ButtonStory");
        assert_eq!(key_ref, "gpui-storybook-example-story-ButtonStory");
        assert_eq!(borrowed, "gpui-storybook-example-story-ButtonStory");
    }

    #[test]
    fn story_name_exposes_registered_label() {
        let name = StoryName::new("ButtonStory");
        let name_ref: &str = name.as_ref();
        let borrowed: &str = std::borrow::Borrow::borrow(&name);

        assert_eq!(name.as_str(), "ButtonStory");
        assert_eq!(name.to_string(), "ButtonStory");
        assert_eq!(name_ref, "ButtonStory");
        assert_eq!(borrowed, "ButtonStory");
    }

    #[test]
    fn section_name_exposes_registered_label() {
        let section = StorySectionName::new("Components");
        let section_ref: &str = section.as_ref();
        let borrowed: &str = std::borrow::Borrow::borrow(&section);

        assert_eq!(section.as_str(), "Components");
        assert_eq!(section.to_string(), "Components");
        assert_eq!(section_ref, "Components");
        assert_eq!(borrowed, "Components");
    }

    #[test]
    fn story_entry_new_wraps_names_at_registry_boundary() {
        let entry = StoryEntry::new(
            "storybook-ButtonStory",
            "ButtonStory",
            Some("Components"),
            Some(1),
            unused_create_fn,
            StoryRegistrationSource::new("storybook", "/tmp/storybook", "src/lib.rs", 42),
        );

        assert_eq!(entry.key().as_str(), "storybook-ButtonStory");
        assert_eq!(entry.name.as_str(), "ButtonStory");
        assert_eq!(
            entry.section.map(StorySectionName::as_str),
            Some("Components")
        );
        assert_eq!(entry.section_order, Some(1));
    }

    #[test]
    fn story_entry_metadata_keeps_registration_fields_together() {
        let entry = StoryEntry::new(
            "storybook-ButtonStory",
            "ButtonStory",
            Some("Components"),
            Some(1),
            unused_create_fn,
            StoryRegistrationSource::new("storybook", "/tmp/storybook", "src/lib.rs", 42),
        );

        let metadata = RegisteredStoryMetadata::from(&entry);

        assert_eq!(metadata.key(), StoryKey::new("storybook-ButtonStory"));
        assert_eq!(metadata.name(), StoryName::new("ButtonStory"));
        assert_eq!(
            metadata.section(),
            Some(StorySectionName::new("Components"))
        );
        assert_eq!(metadata.crate_name(), "storybook");
        assert_eq!(metadata.crate_dir(), "/tmp/storybook");
        assert_eq!(metadata.source_file(), "src/lib.rs");
        assert_eq!(metadata.source_line(), 42);
        assert_eq!(entry.autodoc().docs(), "");
        assert!(entry.autodoc().controls().is_empty());
    }

    #[test]
    fn story_entry_supports_unsectioned_registration() {
        let entry = StoryEntry::new(
            "storybook-ButtonStory",
            "ButtonStory",
            None,
            None,
            unused_create_fn,
            StoryRegistrationSource::new("storybook", "/tmp/storybook", "src/lib.rs", 42),
        );

        assert_eq!(entry.section, None);
        assert_eq!(entry.metadata().section(), None);
        assert_eq!(entry.crate_dir, "/tmp/storybook");
    }
}
