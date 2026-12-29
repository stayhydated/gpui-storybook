# Setup and configuration

## Startup sequence

Use Rust 1.101 or newer and the workspace's registry `gpui-kit` 1.0.0
throughout the application.
It includes the optional driver and uses standalone GPUI 0.3.0.

Use the facade's startup order:

1. Launch with `gpui_storybook::run_storybook`.
2. Construct a stable `ConsumerId` unique to the Storybook binary.
3. Construct typed `StorybookOptions` with the fallback language and locale
   adapter.
4. Call `gpui_storybook::init` and handle `StorybookInitError`.
5. Await the returned `Task<StorybookReady>`.
6. Inspect readiness diagnostics.
7. Generate stories and construct the first runtime-selectable window.

Opening the window before step 5 can render a first frame with default
preferences.

The `mcp` feature supports Linux, macOS and Windows. Linux MCP stdio and
startup PNG jobs run offscreen. Select `GPUI_STORYBOOK_HEADLESS=1` to use
the same host on macOS or Windows.

## Locale contract

Use GPUI ES Fluent 0.9.1 with `es-fluent-manager-embedded` 0.24.1 and
`es-fluent` 0.24.1. Check that your app and Storybook resolve one version of
each. Different adapter versions define distinct types for the GPUI `I18n`
global.

Keep these pieces aligned:

- call `es_fluent_build::track_i18n_assets()` from `build.rs`;
- enable the `locales` and `fluent` features on `iso-types`;
- define the embedded module and `#[iso_locale]` enum in library-reachable code;
- use `#[iso_locale(custom)]` with locale-tag messages for application-owned
  picker labels;
- reference the private embedded-module static inside the locale adapter;
- call `gpui_es_fluent::replace_with_language(cx, language)`;
- pass the enum's fallback and adapter to `StorybookOptions::new`.

The private static name is the Cargo package name in upper snake case followed
by `_I18N_MODULE`.

## Window selection

Use `create_storybook_window` and return `StorybookWindow::new(stories)` from
its callback. Press `/` to search the gallery. Use **Canvas** for live previews
and **Docs** for registered documentation. The resizable workbench opens below
the canvas and can dock on the right in wide windows. The Canvas toolbar
provides viewport and background selectors, remount, fit, and focus mode.
Use `#tag` search, `F6` pane navigation, and the bookmark menu to save or
restore typed preview state. Desktop launches accept a copied preview link
through `GPUI_STORYBOOK_PREVIEW`. Register native extensions with
`StorybookWindowUi::with_canvas_tool` and `with_panel`. The `capture` feature
adds local PNG review without modifying the portable baseline store.
Persistent mode also saves favorites, layout, history and named presets.
`Ctrl+K` or `Cmd+K` opens the command palette. Paste a story key to open its
exact variant or type `Open` to browse built-in tabs and application panels.
Sidebar searches by variant label, key, or tag select a matching member.
Explicit gallery baseline approval writes to `GPUI_STORYBOOK_BASELINES` or
`.gpui-storybook/baselines`.

The Actions tab reads the selected story's opt-in
`Story::action_scope_focus_handle`, excludes nested-control and Storybook
shell/root actions, and resolves effective bindings for that explicit scope. A
story without an action scope exposes no inferred actions. Its sticky toolbar's
**Reset** action recreates the active story and rebinds that scope before the
next dispatch. Forward the performance feature when the binary should add
native window timing histograms and GPUI's debug frame overlay:

```toml
[features]
performance = ["gpui-storybook/performance"]
```

Forward the Inspector feature when the Storybook package should expose the GPUI
Inspector button and story-root metadata:

```toml
[features]
inspector = ["gpui-storybook/inspector"]
```

The workbench edits controls on the active concrete variant. Its **Variant**
select switches duplicate-title members. Viewport, selection, and
action/performance inspection state belong to that Storybook window.
Theme edits are session overrides on the process-global GPUI Component
theme: they rebuild derived tokens and refresh open windows without changing
saved preference intent. **Copy export** and **Import clipboard** exchange a
complete `ThemeColor` JSON object. Selecting a different base theme clears the
draft, while reloading the same named theme reapplies its session overrides.

The **Inspect** tab always shows the story key and source location. With
`inspector` enabled, its button dispatches GPUI Component's Inspector toggle and
the inspectable story root publishes its key, title, source location, and
control keys. Live control and theme edits change serialized runtime values;
changed Rust types or component source require recompilation.

For consumer theme development in a native debug build, set
`STORYBOOK_THEME_DIR` before launch. The path becomes the process's complete
custom-theme directory and is watched for external changes. Wasm keeps in-app
theme edits; use a native debug build for filesystem watching.

Fixed Mobile, Tablet, and Desktop presets lock the centered preview to their
named dimensions. Responsive mode alone exposes resize handles and starts from
the immediately previous fixed preset. Keep a symmetric resize gutter so handles
remain reachable as the preview exceeds the visible pane. The top-bar panel
icons toggle story navigation and the workbench without changing that centering.

## Configuration rules

Put `storybook.toml` beside the story crate's `Cargo.toml`:

```toml
group = "UI Kit"
allow = ["UI Kit", "Shared"]
disable_story = ["ExperimentalCardStory"]

[overrides]
color_scheme = "dark"
theme = "Default Dark"
language = "en"
```

Apply these semantics:

- `group` is required when the file exists.
- Omitted `allow` includes only the file's own normalized group.
- `allow = ["*"]` includes every group.
- `allow = []` includes no groups.
- `disable_story` matches the registered type name exactly.
- Component registrations use the component type, not the generated wrapper.
- The active runtime config belongs to the registered story package whose name
  matches the running binary.
- Programmatic overrides win field by field over TOML.
- MCP deterministic overrides win over programmatic and TOML values.
- Overrides change resolved presentation without rewriting saved intent.

Invalid static configuration makes `init` return `StorybookInitError`.
Unavailable registered theme names fall back with a diagnostic.

## Preference contract

Persistent mode stores `.gpui-storybook/{consumer-id}.json` at the workspace
or standalone package root. `Temporary` uses isolated temporary files.
`Disabled` keeps state in memory. Use `with_json_path` only with persistent
mode.

Treat `PreferenceState::saved` as user intent and `resolved` as effective
presentation. Selecting a named light or dark theme saves it in the matching
slot and activates that appearance immediately; selecting `System` afterward
resumes device appearance changes with both saved theme slots. Launch-only
appearance overrides remain higher priority. Use `try_preference_state` for a
read-only snapshot.
