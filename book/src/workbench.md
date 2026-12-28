# Use the workbench

The workbench edits the selected story instance, previews the active
theme, shows its key and source location, and inspects selected-story GPUI
actions without rebuilding the application.
Grouped stories expose a **Variant** select so edits target one concrete
variant.

Press `/` to find a story by title, group, section, registration key, or variant
label. When a search or tag matches only some variants, the sidebar opens a
matching member and shows its label. Clearing search keeps that member selected.
Choosing another member explicitly clears an incompatible filter.

Switch between **Canvas**
for the live preview and **Docs** for the story description, registered controls,
scenarios, and source location when available. Use the copy button in either
view to copy the story key.

Use `F6` and `Shift+F6` to cycle between visible panes. Choose the tag button
beside search or type `#controls`, `#scenarios`, `#variants`, or a custom tag
prefix. Before returning the window, call `set_tags`, `set_dependencies` or
`set_example_code` on a concrete `StoryContainer` to add tags, workspace
source paths for affected-story queries, or a copyable Docs example.
Both macros automatically embed the formatted Rust declaration. Docs highlights
it when no override is supplied.

Press `Ctrl+K` (`Cmd+K` on macOS) for fuzzy story and command search. Star the
current member to prioritize it. Recent stories follow favorites. Use the arrow
keys and Enter to choose a result and Escape to close. Paste a copied story
key to put that exact registration first. Type `Open` to switch between Docs
and Canvas or find workbench tabs, including enabled Visual, Performance,
and application panels. `Alt+Left` and
`Alt+Right` move through navigation history outside text inputs. Restoring a
workspace skips registrations that are no longer available.

The workbench opens below the canvas. Drag the divider to resize it. The title
bar buttons toggle navigation and the workbench, and switch the dock to the
right when space allows. **Enter focus mode** hides both panes until you exit
focus mode. Wide control tables show defaults alongside editors. A blue dot
marks an edited value; use its reset button to restore the default.
When a story has multiple categories, use the **Name** or **Properties**
menu to filter controls by category. **Reset all** includes hidden categories.
Use slash-separated categories such as `Layout/Spacing` for nested filters.
Choosing `Layout` includes its descendants. To conditionally hide a control
without changing the automation contract, call
`item.show_control_when("density", "compact", ControlValue::Boolean(false))`
on the concrete container.

Enable and forward the opt-in Inspector feature to add the **Open GPUI
Inspector** button and story-root metadata:

```toml
[features]
inspector = ["gpui-storybook/inspector"]
```

Launch the Storybook package with `--features inspector` when using that button.
The Inspect tab remains available without the feature.

Forward the opt-in performance feature to add GPUI window histograms and its
debug frame overlay:

```toml
[features]
performance = ["gpui-storybook/performance"]
```

## Add controls to an explicit story

Derive `StoryControls` on the story struct and mark only fields that should be
editable:

```rust
#[derive(gpui_storybook::StoryControls)]
pub struct ButtonStory {
    focus_handle: gpui_kit::FocusHandle,

    #[storybook(control(
        label = "Disabled",
        description = "Disable every button in the preview",
        category = "State"
    ))]
    disabled: bool,

    #[storybook(control(
        min = 0.0,
        max = 32.0,
        step = 1.0,
        category = "Layout"
    ))]
    padding: f32,
}
```

Keep implementing `Story`, `Render`, and `Focusable` as described in
[Write stories](stories.md). `Story::new_view` returns `Entity<Self>`, which
lets the generated control adapter update that exact GPUI entity.

Fields without `#[storybook(control...)]` remain private to the story. Control
registration is explicit, so only marked fields appear in the workbench.

## Add controls to a component story

Place the same field attributes on a `ComponentStory`:

```rust
#[derive(gpui_kit::IntoElement, gpui_storybook::ComponentStory)]
#[storybook(example = WelcomeCard::example())]
pub struct WelcomeCard {
    #[storybook(control(category = "Content"))]
    title: gpui_kit::SharedString,

    #[storybook(control(category = "State"))]
    highlighted: bool,
}
```

The generated wrapper evaluates `example = ...` for defaults, stores the
controlled fields, reconstructs the component during rendering, and overlays
the current values. **Reset** and **Reset all** therefore restore values from
the configured example rather than type defaults.

## Choose control types

The derive infers an editor from each marked field:

| Rust field | Default editor |
|---|---|
| `bool` | Checkbox |
| `i8` through `i64`, `isize`, `u8` through `u32`, `usize` | Number or range |
| `f32`, `f64` | Number or range |
| `String`, `SharedString` | Text |
| `Hsla` | Color picker |
| Enum-like type with `options` | Select |

Adding `min` or `max` selects a range editor. `step` controls its increment.
Bounds apply before the value reaches the story entity, so an out-of-range
automation request fails without changing the preview.
Keep initial values within the declared bounds and select options.
**Reset all** checks every default against its control specification before
applying any of them.

An enum-like control supplies the visible serialized choices and implements
`Display` and `FromStr`:

```rust
#[storybook(control(options = ["Primary", "Danger"]))]
intent: ButtonIntent,
```

Leave collections and application-specific types unmarked. Marking an
unsupported type as a control produces a compile diagnostic instead of silently
omitting it.

## Work with the preview

Use the **Canvas** toolbar to remount the story, choose a background, or
switch viewport presets. **Fit canvas to pane** clears the custom size and
returns to **Responsive**.

Every viewport is centered inside a bordered frame. **Mobile**, **Tablet**, and
**Desktop** lock the frame to their preset dimensions. **Responsive** provides
width, height, and corner resize handles; when selected after a fixed preset, it
starts at that preset's size. The initial Responsive view uses the available
preview area. Resizing or hiding navigation and the workbench keeps the canvas
centered within the visible main pane. Responsive reserves a small, symmetric
resize gutter that keeps every
handle reachable, even when the frame is larger than the visible pane.

Each Storybook window owns its own selection, preview settings, and controls.

Choose **Rotate viewport** to swap width and height in Responsive mode.
**Canvas guides** provides an 8 px grid, outlines and hover measurements.
Guides use registered sections and, with `driver`, observed Kit widgets. Live
automation turns guides off before captures and input batches.

The bookmark button saves named presets in workspace preferences. Use the
same name to replace a preset. **Copy preview link** encodes
the concrete registration, typed control values, viewport, background and
custom size. Use **Open copied preview** in another gallery with the same
registration or set `GPUI_STORYBOOK_PREVIEW` to the link at desktop launch.
These links are data for the gallery, not operating-system URL handlers.

## Compare rendered images

With `capture` enabled, open **Visual**. Use **Set reference**, edit the story,
then **Capture current** to compare the visible canvas. When the window lacks
image readback, including native Wayland, use **Load expected PNG** and
**Load actual PNG**. Review the pixel count and highlighted differences,
or use **2×** to magnify them. A size mismatch is reported separately.
Use **Pin reference** to retain the first image while switching variants,
themes or viewports. Side by side displays both frames and the diff. Overlay
blends matching dimensions; Wipe moves the boundary between images. Adjust
the slider and channel tolerance to inspect differences.

**Accept actual** replaces only the session reference. **Approve baseline**
atomically writes the current actual PNG to `GPUI_STORYBOOK_BASELINES` or
`.gpui-storybook/baselines` using the URL-safe unpadded Base64 story key.
**Load baseline** restores it. Use separate directories per environment
and viewport. The CLI review expects 1200 × 850 physical pixels; load a
candidate from its report to approve that size. The [portable matrix
store](portable_testing.md) uses independent case IDs and acceptance policy.

## Run story scenarios

Open **Scenarios** to see workflows declared by the selected story. Each row
shows the stable scenario key, description, and ordered named steps. **Run
fresh** recreates the concrete story entity, rebinds the workbench control
target and focus handle, applies initial controls and presentation, executes the
steps, evaluates exact semantic postconditions, and optionally captures a PNG.
The standard `gpui_storybook::init` path installs this live in-process runner,
so **Run fresh** works in an ordinary application launch. On desktop,
the `mcp` feature connects remote tools and capture support to the same
controller. The sticky toolbar keeps **Reset** available while scenario rows
scroll. It recreates the selected story at its constructor defaults, rebinds the
same runtime adapters, and clears the displayed run result without executing a
scenario.

During a run, the panel marks steps as running or queued. A completed run shows
passed, failed, and unexecuted steps plus its postcondition count and capture
path. Runtime input is never retried after a partial failure. Switching back to
Controls after completion edits the recreated story instance.

**Run all tests** runs the enabled catalog in order, with a fresh fixture for
each scenario. **Debug** pauses before the first step. Use **Step** to release
one operation, **Resume** to finish, or **Stop** to abandon the remaining
steps. The paused runner retains the automation lease. Moving the story frame
can invalidate pointer coordinates and stop a debug session. The replay icon
beside a step starts a new fixture and repeats the prefix through that step.
Partial replays omit final assertions and capture.

In a browser, a fixed-size scenario keeps the gallery inside its host page.
Scroll the preview to inspect parts of the story that extend beyond the pane.
For a semantic click, keep the center of the target visible when the
workbench is docked below the story.

### Record manual inputs

Open Scenarios, choose **Record inputs**, exercise the story, and choose
**Stop recording**. Replay starts from a fresh fixture. **Copy Rust** gives a
a typed `StoryScenario` expression for your declarations. The recorder uses
explicit semantic targets where available, otherwise relative coordinates.
It records clicks, drags, navigation keys and delivered scroll events. Enable
`driver` for Kit text-input value changes and drag replay. Text recording
uses exposed values rather than raw printable keystrokes. Begin from a clean
fixture and review the text and controls before sharing. The recorder does
not infer business assertions or reproduce IME composition.

The panel shows recent fresh fixture outcomes and durations. Failed desktop
interactions can write reproduction bundles as described in [automation](automation.md).

## Inspect actions and key bindings

From a callback, call `gpui_storybook::record_story_event("submit", payload, window, cx)`
with a `serde_json::Value`. Actions shows the latest 100 entries for that
concrete fixture, newest first. Clear the log or remount to reset it.
Workbench dispatches also create history entries. This is separate from the
list of dispatchable commands.

Select a story, then open **Actions**. The tab uses the story's opt-in
`Story::action_scope_focus_handle` instead of its primary `Focusable` handle or
the window's current focus. Track the action-scope handle on the root element
that installs the page or component action handlers:

```rust
fn action_scope_focus_handle(&self, _: &gpui_kit::App) -> Option<gpui_kit::FocusHandle> {
    Some(self.action_scope_focus_handle.clone())
}

// In Render::render:
div()
    .track_focus(&self.action_scope_focus_handle)
    .on_action(cx.listener(Self::handle_page_action))
    .child(Input::new(&self.input))
```

Use a separate handle when the primary story focus belongs to a nested input.
The tab keeps only default-buildable actions available at the explicit root
scope after excluding actions also exposed through Storybook's workbench/root
path. Nested input actions, actions from other components, and Storybook shell
commands stay out of the list. A story without an action scope shows no inferred
actions.

Each row includes action documentation, its registered JSON argument schema,
and every effective key binding resolved for the action scope. Binding labels
follow the runtime host OS, including when Storybook runs in a browser. **Dispatch**
sends the action directly to the same scope through GPUI's normal action
dispatcher. The sticky toolbar keeps **Reset** available while action rows
scroll; Reset recreates the selected story and rebinds its action scope before
the next dispatch.

Parameterized actions whose type cannot be constructed from an empty object do
not appear in GPUI's available-action list. Use typed story scenarios or the
automation action step when a specific argument payload is part of the example.

See
[`ActionsAndScenariosStory`](https://github.com/stayhydated/gpui-storybook/blob/master/examples/story/src/stories/actions_scenarios_story.rs)
for a complete example where Buttons, contextual shortcuts, Actions-tab
dispatch, and two reusable scenarios share the same three GPUI actions and
rendered semantic state.

## Inspect window performance

Launch with `--features performance` and open **Perf**. The tab reads GPUI's
native histograms for draw duration, dirty-to-present latency, intervals between
animated presentations, and input-to-frame latency. Each metric reports sample
count plus p50, p95, p99, and maximum duration. **Refresh** takes a new snapshot;
**Overlay** cycles GPUI's hidden, minimal, and full frame overlay modes.

These cumulative window metrics help explain an interactive preview. Enforce
story-isolated budgets with the portable test runner so shell rendering and
earlier stories do not contaminate a regression result.

## Edit the active theme

Open the **Theme** tab to search every serialized `ThemeColor` field and edit it
with a color picker. Each edit replaces the active color set, rebuilds derived
theme tokens, and refreshes open windows. Use the row-level reset or **Reset
all** to return to the selected base theme.

**Copy export** copies the current color set as deterministic JSON. Put
compatible `ThemeColor` JSON on the clipboard and choose **Import clipboard**
to apply it as a session draft. Selecting a different base theme clears the
draft. Reloading the same base theme from disk rebases and reapplies current
session overrides.

For native debug builds, set `STORYBOOK_THEME_DIR` before launch to use a
consumer-owned directory as the custom-theme source:

```bash
STORYBOOK_THEME_DIR=./themes cargo run -p my-app-storybook
```

The directory is watched for create, modify, and remove events. The environment
override is the complete custom-theme directory for that process; when it is
unset, Storybook watches its bundled theme directory.

Wasm supports in-app control and theme edits. Use a native debug build to watch
a theme directory.

## Inspect a story root

The **Inspect** tab shows the active story key with a copy button. Select the
source location to open the story file with the system's configured application.

Build with `inspector`, then choose **Open GPUI Inspector** to inspect the
rendered element tree. The story root exposes its key, title, source location,
and control keys. The Inspector strip and Storybook workbench can remain open
together.

## Verify the result

Open a controlled story and change one value. Only that story instance should
rerender, **Reset** should restore its example value, and switching the
**Variant** select should replace the preview and displayed controls, with each
variant remaining available in the sidebar.

Live edits change serialized values and theme data. Changed Rust types or
component source still require recompilation.

## Troubleshoot

| Symptom | Likely cause | Action |
|---|---|---|
| The Controls tab is empty | No fields on the active variant are marked | Add `#[storybook(control)]` to supported fields and rebuild |
| A control derive fails | The marked field type is unsupported or attributes conflict | Use a supported type, enum `options`, or leave the field unmarked |
| Reset uses an unexpected value | The configured story constructor produced that default | Check `Story::new_view` or `ComponentStory`'s `example = ...` expression |
| External themes do not reload | The process is not a native debug build or the directory is wrong | Set `STORYBOOK_THEME_DIR` before launch and confirm the directory exists |
| The Open GPUI Inspector button is unavailable | The Storybook package was launched without Inspector support | Forward `gpui-storybook/inspector` and launch with `--features inspector` |
| Inspector opens without Storybook metadata | A nested element is selected | Select the `storybook-inspectable-*` story root |
| A scenario is missing | The active story did not declare it, or a component derive omitted `scenarios = ...` | Implement `Story::scenarios()` or pass the component scenario expression and rebuild |
| A scenario fails after some steps | A runtime handler, semantic postcondition, or capture failed | Inspect the named step result and error; fix the story or scenario and start a new fresh run |
| An expected action is absent | The story did not expose and track an action-scope handle, or the action needs arguments to build | Implement `Story::action_scope_focus_handle`, track it on the handler-owning root, or use a typed scenario for parameterized actions |
| The Perf tab is absent | The Storybook package was launched without GPUI profiler instrumentation | Forward `gpui-storybook/performance` and launch with `--features performance` |
