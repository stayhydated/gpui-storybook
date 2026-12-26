# Story authoring

## Choose a registration

Use `#[gpui_storybook::story(...)]` when the preview owns GPUI state, a focus
handle, actions, lifecycle, or wrapper UI. Implement `Story`, `Render`, and
`Focusable`, and derive or implement `StoryControls`.

Use `#[derive(gpui_storybook::ComponentStory)]` when the component implements
`IntoElement` and Storybook can generate its wrapper. The derive supports
`title`, `description`, `section`, and `example`.

Before constructing the window, customize concrete containers with `set_tags`,
`set_dependencies` and `set_example_code`. Call `record_story_event` with a
JSON payload from callbacks to publish explicit history in Actions. Use Debug
to step without replay, or the replay button to start from constructor defaults.
Both registration macros embed the Rust declaration. Use slash-separated
categories for nested groups and `show_control_when` for visibility rules.
Register shared wrappers via `register_story_decorator` and setup guards via
`register_story_fixture` in `#[story_init]`. Review recorded inputs and add
semantic assertions before adopting the exported `StoryScenario` expression.

```rust
#[derive(gpui_kit::IntoElement, gpui_storybook::ComponentStory)]
#[storybook(
    title = "Welcome Card",
    section = crate::StorySection::Intro,
    example = WelcomeCard::example(),
)]
pub struct WelcomeCard {
    // component fields
}
```

The derive accepts non-generic structs. Without `example`, the wrapper uses
`Default::default()`. Title and description expressions have
`cx: &gpui_kit::App` in scope and may call
`gpui_storybook::try_localize_message(cx, &message)`. It returns `Option<String>`;
handle missing output in the expression, as the executable examples do.

## Expose story-root actions

An explicit story opts into the Actions workbench with
`Story::action_scope_focus_handle`. Track the returned handle on the root
element that installs the story's action handlers:

```rust
fn action_scope_focus_handle(&self, _: &gpui_kit::App) -> Option<gpui_kit::FocusHandle> {
    Some(self.action_scope_focus_handle.clone())
}

// In Render::render:
gpui_kit::div()
    .track_focus(&self.action_scope_focus_handle)
    .on_action(cx.listener(Self::handle_page_action))
```

Keep this handle separate from `Focusable::focus_handle` when the primary
interaction focus belongs to a nested input or another child component. The
workbench queries and dispatches only through the explicit root scope; a story
without one exposes no inferred actions.

The upstream
[`ActionsAndScenariosStory`](https://github.com/stayhydated/gpui-storybook/blob/master/examples/story/src/stories/actions_scenarios_story.rs)
shows Buttons, contextual key bindings, Actions-tab dispatch, and scenarios
sharing one GPUI command model.

## Add live controls

Derive `StoryControls` on an explicit story and keep `Story::new_view` typed as
`Entity<Self>`:

```rust
#[derive(gpui_storybook::StoryControls)]
struct ButtonStory {
    #[storybook(control(category = "State"))]
    disabled: bool,
    #[storybook(control(min = 0.0, max = 32.0, step = 1.0))]
    padding: f32,
    focus_handle: gpui_kit::FocusHandle,
}
```

On a `ComponentStory`, place the same attributes on component fields. The
generated wrapper obtains reset defaults from `example = ...`, reconstructs the
example during rendering, and overlays current values. Keep defaults within
the declared bounds and options. Resetting all controls validates every
default against its specification before applying changes.

Supported inferred types are `bool`, `i8` through `i64`, `isize`, `u8` through
`u32`, `usize`, `f32`, `f64`, `String`, `SharedString`, and `Hsla`. Enum-like
types use string `options` and implement `Display` plus `FromStr`. Leave
collections and application-specific types unmarked; only fields with
`#[storybook(control...)]` are registered. An explicitly controlled unsupported
field is a compile error.

## Organize stories

Both registration styles accept string sections or enum variants. Use a
`#[repr(usize)]` enum when stable section ordering matters; string sections
sort alphabetically.

Registrations with the same visible title, group, and section become concrete
variants behind one navigation entry. Give each a concise description so the
workbench **Variant** select has distinct option labels. The gallery renders
the selected member.

Use `#[gpui_storybook::story_init]` for application setup that runs once after
the core runtime is installed and before preference readiness begins.

## Declare story-owned scenarios

Implement `Story::scenarios()` on an explicit story when one repeatable flow
belongs with that story. Compose `StoryScenario` from initial typed controls and
presentation, ordered `StoryScenarioStep` values, exact semantic
postconditions, and an optional capture. Every run recreates the concrete story
entity and rebinds its control target and focus before dispatch.

For a component story, return the same `Vec<StoryScenario>` from an associated
function and pass it to the derive:

```rust
#[derive(gpui_kit::IntoElement, gpui_storybook::ComponentStory)]
#[storybook(
    example = WelcomeCard::example(),
    scenarios = WelcomeCard::scenarios(),
)]
struct WelcomeCard {
    // ...
}
```

Keep scenario keys unique within a story and step names diagnostic. Prefer
semantic targets and exact `storybook_value` postconditions to coordinate
assertions. Treat runs as destructive and non-idempotent: report partial
progress, then start a new fresh run after fixing the cause; never resume or
automatically retry input. The standard `gpui_storybook::init` path installs
the live in-process runner used by the Scenarios tab. Enable `mcp` when remote
tools or capture need to share that controller. In the workbench, **Run fresh**
executes from a recreated story; the Scenarios toolbar keeps **Reset** visible
while rows scroll so users can recreate constructor defaults and clear the last
result without executing a scenario.

## Export static registration documentation

Use `static_story_catalog()` or `static_story_catalog_json_pretty()` in a
tooling binary that links the story-bearing crate. Registration macros capture
story Rustdocs, stable identity and source provenance, and static marked-control
shape without constructing a story or opening a window. Output ordering is
deterministic. Use the live runtime catalog and control reads for localized copy
or constructor-derived default values.

## Preserve route identity

Macro-generated base keys have this form:

```text
{cargo-package-name}-{registered-type-name}
```

Explicit stories use the story struct name. Component stories use the component
type name. Display title and description changes do not change the key.

Use `#[derive(gpui_storybook::Substory)]` for stable sections within a story:

```rust
#[derive(gpui_storybook::Substory)]
enum ButtonSubstory {
    NormalButton,
    #[substory(title = "Button with Icon")]
    ButtonWithIcon,
    #[substory(key = "progress", title = "With Progress")]
    WithProgress,
}
```

Variant names produce kebab-case keys. `title` changes display text only;
`key` changes the route segment. Pass the variant to `section(...)` or
`StorySectionBase::new(...)`.

## Diagnose missing stories

Check that:

- the binary links the story-bearing library and module;
- the active `allow` includes the crate group or section;
- `disable_story` does not contain the registered type name;
- generated and manual registrations do not reuse a key;
- the route came from `storybook_list_stories` or registration logs rather
  than a display label.
