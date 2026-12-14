# Automation and capture

On Linux, macOS or Windows, enable `mcp` to inspect, interact with and
capture stories from another process. For isolated baseline checks use the
[portable test runner](portable_testing.md#keep-baseline-updates-intentional).
The standard gallery
view attaches the automation controller installed by `gpui_storybook::init`.

## Drive a debug window

Forward `driver = ["gpui-storybook/driver"]` from your application. With
debug assertions enabled, Kit starts the driver when the gallery opens its
first window and `GPUI_KIT_DRIVER` selects a transport. For example:

```sh
printf 'windows\nfind role:button\n' | GPUI_KIT_DRIVER=stdin cargo run --features driver
```

Each command receives one JSON line. EOF closes the application. Windows
supports stdin; Linux and macOS also support `socket:/path/to/app.sock`.
Choose one owner for stdin: initialization rejects simultaneous MCP stdio
and driver stdin. Kit controls the entire window independently of the MCP
interaction setting. Release builds without debug assertions ignore the driver.

Use `find id:pointer-target within=interaction-automation-fixture` after
opening the Interaction automation story. Standard controls report themselves.
For custom elements import `gpui_kit::TestSupportExt as _` and call
`.id("pointer-target").test_support()` before attaching focus handlers.
Add `.storybook_target()` to expose the control to Storybook too. When the
ID and bounds uniquely match, target listings include `observed` state such as
role, label, visibility, focus and disabled status. Hidden or disabled matches
reject clicks. Only explicitly registered targets are available through MCP.

Kit's `screenshot` and `record` commands use whole-window image readback
where available. For story-only video use [portable recording](portable_testing.md#record-a-scenario).

## Choose a renderer

Launch with `gpui_storybook::run_storybook`. In this checkout, Linux MCP
stdio and startup PNGs use the native Wayland window when a Wayland display
or socket is present, otherwise they run in a live offscreen WGPU gallery.
macOS (Metal) and Windows (DirectX) default to native windows.
Set `GPUI_STORYBOOK_HEADLESS=1` to use an offscreen gallery on any of
those platforms or `0` to require a native window. Interactive launches
always use the native desktop.

The same window, controls and story entities persist between MCP calls.
Offscreen GPUI uses a test platform with a simulated clock and a 404 HTTP
client. Supply local assets for reproducible captures.

### Enable native Wayland readback

The [Wayland workspace manifest][wayland-manifest] pins
`gpui_platform_linux` and `gpui_renderer_wgpu` to one GPUI 0.3.0 revision.
Copy **both** `[patch.crates-io]` entries into the application workspace
root and commit its resolved lockfile. Cargo does not inherit patches from
dependencies. Keep `gpui` and `gpui_platform` on crates.io 0.3.0 so
the application and GPUI Kit 1.0 share one set of types.

The Storybook capture feature enables the Linux backend's readback hook.
It renders into a texture on the live window's device, retaining that
window's glyph and image atlas. A new headless renderer cannot read a
live window's scene using a different atlas.

For native automation without a physical display, install Fakeland and
[the launcher](https://github.com/stayhydated/gpui-storybook/tree/wayland-render-image/crates/gpui-storybook-launch), then run:

```bash
GPUI_STORYBOOK_HEADLESS=0 GPUI_STORYBOOK_MCP_STDIO=1 \
  gpui-storybook-launch -- cargo run -p my-app-storybook --features mcp
```

Run `just wayland-capture-test` to verify startup capture at desktop, tablet,
mobile, and custom sizes. It requires native Wayland and a working WGPU
adapter. The Workshop CI smoke covers its offscreen path separately.

[wayland-manifest]: https://github.com/stayhydated/gpui-storybook/blob/wayland-render-image/Cargo.toml

## Enable MCP support

Forward the facade feature from the Storybook package:

```toml
[features]
mcp = ["gpui-storybook/mcp"]
```

Run an MCP server over standard input and output:

```bash
GPUI_STORYBOOK_MCP_STDIO=1 \
cargo run -p my-app-storybook --features mcp
```

On Windows, use PowerShell:

```powershell
$env:GPUI_STORYBOOK_MCP_STDIO = "1"
cargo run -p my-app-storybook --features mcp
```

Linux and Windows offscreen rendering require a working Vulkan or GL adapter.
On Linux without a GPU, Mesa's software Vulkan driver works too.

This launch exposes route, control, and capture tools. Generic input can invoke
arbitrary application behavior, so enable it separately and only against a
safe Storybook backend:

```bash
GPUI_STORYBOOK_MCP_STDIO=1 \
GPUI_STORYBOOK_MCP_ALLOW_INTERACTION=1 \
cargo run -p my-app-storybook --features mcp
```

The interaction variable must equal `1`. When it is absent or has another
value, the action-discovery and interaction tools are omitted from MCP tool
discovery.

Send application logs to standard error so they do not corrupt the MCP
protocol stream.

A stdio launch uses temporary preference storage and a deterministic light
presentation with the `Default Light` theme and the application's fallback
language. It does not overwrite interactive preferences.

### Verify raw stdio with the example

Inside this repository, use the explicit story example as a safe end-to-end
target:

```bash
GPUI_STORYBOOK_MCP_STDIO=1 \
GPUI_STORYBOOK_MCP_ALLOW_INTERACTION=1 \
cargo run -p gpui-storybook-example-story --features mcp
```

The stable route
`gpui-storybook-example-story-InteractionStory` is an inert fixture with a
typed `prefix` control and the schema-backed
`interaction_story::SetAutomationStatus` action.

An MCP client performs the initialization sequence automatically. For a raw
JSON Lines smoke test, keep the process's standard input open and exchange one
JSON object per line in this order:

1. Send `initialize`:

   ```json
   {"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2026-07-28","capabilities":{},"clientInfo":{"name":"storybook-smoke","version":"1.0"}}}
   ```

2. Read the response with `id: 1`, then send the initialized notification:

   ```json
   {"jsonrpc":"2.0","method":"notifications/initialized"}
   ```

3. Discover the live tool schemas:

   ```json
   {"jsonrpc":"2.0","id":2,"method":"tools/list"}
   ```

4. Invoke a tool with `tools/call`:

   ```json
   {"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"storybook_list_stories","arguments":{}}}
   ```

Read the matching response ID before closing standard input. Use each entry's
advertised `inputSchema` when constructing later calls. Closing standard input
terminates the GPUI application.
The first tool call waits up to 30 seconds for the standard gallery to
publish its story catalog and attach the live automation host, so clients do
not need a startup polling loop.

## Use the MCP tools

| Tool | Purpose |
|---|---|
| `storybook_list_stories` | List registered stories and stable route metadata |
| `storybook_read_docs` | Search enabled registrations, Rustdocs, examples, tags and control definitions |
| `storybook_affected` | Map `changed_files` to packages and transitive dependents via Cargo; interaction gate required |
| `storybook_watch` | Read selection and test progress after a cursor; interaction gate required |
| `storybook_workshop` | Record, replay, trace Tab order or step through scenarios; interaction gate required |
| `storybook_compare` | Compare local PNGs and optionally write a new diff file; interaction gate required |
| `storybook_inspect_story` | Show Canvas and report rendered sections, callback history and Kit findings; interaction gate required |
| `storybook_run_suite` | Run every declared scenario, optionally restricted to `story_keys`; interaction gate required |
| `storybook_get_story` | Inspect one story or substory route |
| `storybook_current_story` | Inspect the story displayed by the live window |
| `storybook_open_story` | Navigate the live window to a route |
| `storybook_list_scenarios` | List named scenarios owned by the current or requested story |
| `storybook_read_controls` | Read control metadata and current values from the active variant |
| `storybook_read_semantic_values` | Read route-local JSON values refreshed from rendered application state |
| `storybook_read_value` | Read one route-local JSON value by `value_key` |
| `storybook_wait_for_value` | Refresh up to a bounded frame count until a value or JSON Pointer equals the expected JSON |
| `storybook_set_control` | Set one control on the active story instance |
| `storybook_reset_control` | Reset one control, or all controls when `control_key` is omitted |
| `storybook_capture_current_story` | Capture the active story region |
| `storybook_capture_launch_env` | Build environment variables and a platform launch command |
| `storybook_list_actions` | List runtime GPUI actions, documentation, and argument schemas; interaction gate required |
| `storybook_list_interaction_targets` | List stable semantic targets and live route-relative bounds; interaction gate required |
| `storybook_click_target` | Click one semantic target exactly once; interaction gate required |
| `storybook_run_scenario` | Recreate a story and run one declared scenario; interaction gate required |
| `storybook_record_scenario` | Export a root scenario as MP4; requires `video`, interaction permission and a recording host |
| `storybook_run_steps` | Run one ordered in-process interaction batch with optional capture; interaction gate required |

Tool inputs and outputs use closed typed schemas. Route, target, value, and
control inputs use `story_key`, `target_key`, `value_key`, and `control_key`
respectively. Unknown, missing, or invalid fields return structured errors.

## Discover and test affected stories

`storybook_read_docs` accepts any combination of `story_key`, `query`, `tag`
and `changed_files`. The query matches text in titles, registered names, keys,
descriptions and Rustdocs. Use workspace-relative paths from your change list:

```json
{
  "tag": "input",
  "changed_files": ["examples/story/src/stories/button_story/variants.rs"]
}
```

Paths match the registration file or an explicit `set_dependencies` entry.
No Rust dependency graph is inferred. Look up concrete keys in
`stories[].story.key`. Pass those keys as `story_keys` to `storybook_run_suite`.
An empty suite returns an error; omitting the field runs the enabled catalog.
The suite validates requests before dispatch, runs cases in catalog order
under a single lease, and reports `passed`, `failed` and `results`. Inspect
each failure and its `steps_dispatched` before deciding what to do next.

`storybook_inspect_story` requests a fresh canvas frame for the selected root.
It returns `sections`, explicit `events`, `observation_enabled`, a count of
visible widgets and `findings`. Use the `driver` feature for Kit observations.
The report checks names and small hit targets on observed widgets; it cannot
establish full accessibility compliance. Theme contrast ratios compare
foreground/background token pairs at a 4.5:1 normal-text threshold, not sampled
glyphs. Run `{"request":{"action":"check_keyboard"}}` through
`storybook_workshop` for a bounded pass over native tab stops. Inspect again
after `keyboard_checked` becomes true. Names in `focus_order` cover observed
story widgets only. The probe restores the previous focus.

### Interactive tools

`storybook_affected` accepts `{"changed_files":["crates/widgets/src/lib.rs"]}`.
Run from the workspace root with Cargo and the locked dependency graph
available offline. It includes entire changed packages and their transitive
dependents. Root manifest and lock changes select all stories. Use
`storybook_read_docs` instead for exact source and declared dependencies.

`storybook_workshop` takes a `request` object. Choose `action` from:

- `start_recording` with `name`, `stop_recording`, `read_recording` or
  `replay_recording`. The response includes a JSON `recording` and `rust`
  expression. Use human input or the independent Kit socket while recording.
- `debug` with `scenario_key` on the selected root. Wait for `status` to be
  `paused`, then use `step`, `resume` or `stop`. Read `status` again to inspect
  `paused_at` (zero-based) and errors. A command acknowledgement does not mean
  the scenario passed.
- `check_keyboard` with the driver feature.

Subscribe with `storybook_watch` by passing `after` equal to the last returned
`cursor` and `timeout_ms` up to 30000. Omit both for immediate recent history.
The last 256 events are retained. When `missed` is true, rediscover selection
and debugger status. Never replay input just because an event was missed.

`storybook_compare` takes `expected_path`, `actual_path`, optional new
`diff_path`, `tolerance` (absolute channel delta) and `max_different_pixels`.
Check `passed` in the reply. Different dimensions always fail. Inputs are local
PNGs up to 16 megapixels each. A diff is only created for equal dimensions.

### Standalone CLI and CI

```sh
cargo build --locked --all-features -p gpui-storybook-cli -p gpui-storybook-example-story
host=target/debug/gpui-storybook-example-story
target/debug/gpui-storybook --host "$host" list
target/debug/gpui-storybook --host "$host" --artifacts target/results test
target/debug/gpui-storybook --host "$host" review target/review --baselines baselines/linux
```

The CLI starts an interaction-enabled application per command. `record-inputs`
uses a native window and writes JSON and a Rust expression. `record` exports
MP4. `review` writes PNGs plus Markdown and JSON into an empty directory;
`--strict` exits unsuccessfully on changed or missing references. The Linux CI
job publishes the report and test artifacts. On pull requests it can render a
compatible base revision when there are no stored references.

`--artifacts DIR` sets `GPUI_STORYBOOK_ARTIFACTS` for the child process.
Executor failures save `failure.json` with the original request, control
snapshot, presentation, dimensions, callback events and failure progress.
`failure.png` is included when readback is supported and the route is still
rendered. Inspect `screenshot_error` otherwise. Treat bundles as application
data. Reproduction requires an explicit new run.

## Run a declared scenario

Call `storybook_list_scenarios` with an optional `story_key` to discover stable
scenario keys, initial controls and presentation, named steps, exact semantic
postconditions, and optional capture. The list tool is read-only. With the
interaction gate enabled, run one declaration from constructor defaults:

```json
{
  "story_key": "gpui-storybook-example-story-InteractionStory",
  "scenario_key": "type-click-and-dispatch"
}
```

`storybook_run_scenario` recreates the concrete story entity, rebinds its
control target and focus handle, then delegates the generated request to the
same exclusive executor as `storybook_run_steps`. Its result returns the
scenario descriptor and structured interaction observations, postconditions,
and capture. Scenario execution is destructive and non-idempotent; a partial
run is reported and never resumed or retried.

With `mcp,video`, `GPUI_STORYBOOK_MCP_ALLOW_INTERACTION=1` and ffmpeg on
`PATH`, pass the following to `storybook_record_scenario`:

```json
{
  "story_key": "gpui-storybook-example-story-InteractionStory",
  "scenario_key": "type-click-and-dispatch",
  "frames": 120,
  "fps": 30,
  "output_path": "target/interaction.mp4"
}
```

The exporter holds the automation lease and replays the declared scenario in
a fresh headless context. It uses the portable defaults and registered setup
hooks, independently of the selected live window's state.
Try `mobile-click` on the same story to record a 390×844 logical viewport.
Use the returned `pixel_width` and `pixel_height` for the encoded dimensions;
the renderer's scale factor can change the physical pixel count.

## Run an in-process interaction batch

`storybook_run_steps` also accepts a `presentation` object such as
`{"viewport":"mobile","background":"dark"}` and a `postconditions` array
such as `[{"value_key":"fixture-state","json_pointer":"/clicks","expected":1}]`.
Final assertions run after the steps and before the optional capture.

Use typed controls first when a story exposes them. Use registered actions for
semantic application commands, semantic interaction targets for visible
controls, keystrokes for keyboard behavior, and story-relative pointer
coordinates as the fallback.

Import the Storybook element extension trait and give the visible child a
stable GPUI ID:

```rust
use gpui_kit::InteractiveElement as _;
use gpui_storybook::StorybookElementExt as _;

Button::new("execute-request")
    .label("Execute")
    .storybook_target()
```

Storybook uses the displayed element ID as the route-local key and humanizes it
for the label (`execute-request` becomes `Execute request`). Call
`.storybook_target_as(key, label)` for an opaque element or when stable identity
and display copy need separate values.

After opening the route, call `storybook_list_interaction_targets`, then use
the returned key in a batch:

```json
{ "type": "click_target", "target_key": "execute-request" }
```

Target keys must be unique within each story or substory route. Storybook
resolves the target's live bounds after route preparation and clicks its center.

Expose a machine-readable postcondition by wrapping the element that presents
it:

```rust
div()
    .id("response")
    .child(response_panel)
    .storybook_value(serde_json::json!({
        "status": "success",
        "position": 12.5,
    }))
```

After input dispatch, use `storybook_read_value` for one known key or
`storybook_read_semantic_values` for the complete route. For asynchronous work,
`storybook_wait_for_value` refreshes a bounded number of frames and compares
either the complete value or an RFC 6901 JSON Pointer inside it. This readback
is independent from capture: semantic values prove state, while PNG capture
proves visual presentation.
Value keys, like target keys, must be unique within a story or substory route.
Call `.storybook_value_as(key, label, value)` when the element does not expose
an ID or when the label needs explicit wording.

For a click-and-wait flow, call `storybook_click_target` first:

```json
{
  "story_key": "gpui-storybook-example-story-InteractionStory",
  "target_key": "pointer-target"
}
```

Then call `storybook_wait_for_value`. It reads fresh state without retrying the
click:

```json
{
  "value_key": "fixture-state",
  "json_pointer": "/clicks",
  "expected": 1,
  "max_frames": 120
}
```

Within one scenario or batch, use a `wait_for_value` step before input that
depends on an asynchronous result. For example, wait for a rejected request to
become submittable before clicking Retry:

```json
{
  "type": "wait_for_value",
  "value_key": "request-state",
  "json_pointer": "/can_submit",
  "expected": true,
  "max_frames": 120
}
```

A typed `StoryScenarioStep` uses `StoryInteractionStep::WaitForValue` with the
same fields. Each check reads newly rendered state while retaining the batch's
exclusive operation lease. A missing or nonmatching value is checked again up
to the bound. Timeout stops the batch before later input; it does not retry
prior input. The successful step observation includes `value_match` with the
actual value and frames waited, and an empty `dispatches` array. Keep final
postconditions to verify the entire flow. Fixed `wait_frames` steps express a
rendering delay; use semantic waits for state readiness.

`storybook_run_steps` can open a route, apply a `controls` map, size the story
region for paired rendered-pixel `width` and `height` values or a named
`viewport`, execute a non-empty `steps` array, and capture the resulting route.
For example, the explicit example application's inert fixture supports text,
select navigation, and a typed action:

```json
{
  "story_key": "gpui-storybook-example-story-InteractionStory",
  "viewport": "mobile",
  "controls": {
    "prefix": { "type": "text", "value": "mcp" }
  },
  "steps": [
    { "type": "text", "value": "héllo 世界" },
    { "type": "focus_next" },
    { "type": "keystrokes", "keys": ["enter", "down", "enter"] },
    { "type": "wait_frames", "count": 1 },
    {
      "type": "dispatch_action",
      "name": "interaction_story::SetAutomationStatus",
      "args": { "value": "action-dispatched" }
    },
    { "type": "wait_frames", "count": 1 }
  ],
  "capture": {
    "output_path": "target/storybook-captures/interaction.png"
  }
}
```

When `story_key` is supplied, Storybook focuses that story's focus handle before
the first step. The fixture maps its focus handle to the text input, so the
first `focus_next` moves from that input to the select.

The closed step variants are:

| Step | Fields and behavior |
|---|---|
| `focus_next`, `focus_previous`, `blur` | Move or clear GPUI focus |
| `keystrokes` | Parse and dispatch each GPUI binding string in `keys` using the runtime host OS; `secondary-` means Command on macOS and Control elsewhere |
| `text` | Insert the UTF-8 `value` into the focused basic text input; this is not IME, clipboard, paste, or dead-key simulation |
| `dispatch_action` | Build a registered action by `name` and optional JSON `args`, dispatch it, and resume the batch after GPUI delivers that deferred dispatch |
| `pointer_move` | Dispatch a move at the story-relative `point` |
| `pointer_drag` | With `driver`, drag the primary button between route-relative `from` and `to` points |
| `pointer_click` | Dispatch move, down, and up at `point`; optional `button`, `click_count`, and `modifiers` default to a single left click with no modifiers |
| `click_target` | Dispatch move, down, and up at the center of semantic `target_key`; accepts the same optional button, count, and modifiers |
| `scroll` | Dispatch pixel `delta_x` and `delta_y` at `point` |
| `wait_for_value` | Gate later input on exact rendered `value_key`/optional `json_pointer` matching JSON `expected`; optional `max_frames` is 1–120, default 120 |
| `wait_frames` | Refresh and continue after the positive rendered-frame `count` |

Pointer points default to normalized coordinates:

```json
{ "space": "normalized", "x": 0.5, "y": 0.5 }
```

Both normalized coordinates must be finite and in `0.0..=1.0`. Use
`"space": "logical_pixels"` for non-negative GPUI logical pixels measured
from the current route origin. The executor resolves fresh bounds after route
opening and story-region sizing, rejects points beyond those bounds, and
translates them to window coordinates. Semantic targets provide the stable
selector path; neither interaction mode can target the gallery sidebar, the
workbench, the title bar, or the global screen.

A batch allows at most 64 steps, up to 64 binding strings in each `keystrokes`
step, 4 KiB across UTF-8 `text` values and keystroke syntax, 120 fixed-wait
frames, up to 120 frames per semantic wait, and one final capture. The fixed-wait
budget counts `wait_frames` steps only; each semantic wait and final
postcondition has its own frame bound. Zero-frame waits and non-finite point or
scroll values are rejected. Every keystroke and action payload is constructed
before route, control, or input dispatch begins. The result reports a request
ID, active story, dispatched-step count, available GPUI dispatch observations,
whether any focus handle remains, and the optional capture. Dispatch means the
event was delivered; it does not prove the story's business operation
succeeded.

## Discover and dispatch actions

Call `storybook_list_actions` after each application launch. It omits GPUI
keymap sentinels and Storybook-private workbench actions, then returns each
automation-visible action's name, documentation, and JSON argument schema.
Validate the desired action against that runtime result before placing its name
and arguments in a `dispatch_action` step.

Action dispatch is deferred by GPUI and has no generic handler result. Its
observation is therefore `dispatched`, not `handled` or `succeeded`. The
interaction tool is marked destructive, non-idempotent, and open-world because
an application can bind a click or action to filesystem, network, process,
hardware, or other external effects.

Direct MCP embedders can enable the same capability without modifying process
environment:

```rust
let options = gpui_storybook::mcp::StorybookMcpServerOptions::default()
    .with_interaction(true);
let server = gpui_storybook::mcp::server_with_options(automation, options)?;
```

Use `tool_registry_with_options` when one host assembles the shared
Storybook MCP definitions and handlers independently from the server. MCP
retains the automation handle across calls and remains active until stdin
closes, the client cancels, or application policy requests shutdown.

## Reproduce a controlled story

Open the route before reading or changing its controls:

```json
{
  "story_key": "my-app-storybook-ButtonStory"
}
```

`storybook_read_controls` returns each `ControlSpec` with its current value.
Pass a tagged value to `storybook_set_control`:

```json
{
  "control_key": "disabled",
  "value": { "type": "boolean", "value": true }
}
```

Other value tags are `integer`, `float`, `text`, `color`, `choice`, and `json`.
A color value contains `h`, `s`, `l`, and `a` numbers. The setter enforces the
advertised bounds and select options before updating the concrete story entity.

Call `storybook_reset_control` with a `control_key` to reset one value, or with
an empty object to reset all active-story controls.

For live captures and interaction steps, Storybook checks the whole control
map against the declared keys, types, bounds, and options before applying
edits. A field conversion or custom setter can still reject a value after
earlier edits have taken effect.

## Address stories by stable route

A macro-generated base route has this form:

```text
{cargo-package-name}-{registered-type-name}
```

For example:

```text
my-app-storybook-ButtonStory
```

A captured section appends its substory key:

```text
my-app-storybook-ButtonStory/with-progress
```

Use `storybook_list_stories` for active base keys. After opening a root, use
`storybook_inspect_story` to list its rendered section routes, or inspect the
`Substory` enum or `StorySectionBase` in source. Opening a section validates
the rendered route before returning. The full route remains selected across
focus and presentation changes. A search with no results clears the current
story; remote navigation clears a filter that would hide the requested entry.

## Capture during startup

Set a route and output path before launching an MCP-enabled binary:

```bash
FRAME_CAPTURE_ROUTE=my-app-storybook-ButtonStory \
FRAME_CAPTURE_PATH=target/storybook-captures/button.png \
cargo run -p my-app-storybook --features mcp
```

Storybook opens the route, creates missing parent directories, writes the PNG,
and exits after capture. Capture startup disables preference persistence and
uses the deterministic light presentation. A one-shot PNG job takes priority
over MCP stdio, so closed input cannot interrupt the file write.

| Environment variable | Meaning |
|---|---|
| `FRAME_CAPTURE_ROUTE` | Story key or `story-key/substory-key` route |
| `FRAME_CAPTURE_PATH` | PNG destination; required to write a capture |
| `FRAME_CAPTURE_WIDTH` | Requested captured story-region width in pixels |
| `FRAME_CAPTURE_HEIGHT` | Requested captured story-region height in pixels |
| `FRAME_CAPTURE_FRAME` | Optional one-based frame gate |

Existing hosts can still use the equivalent `WGPU_CAPTURE_*` variables.
If both groups specify a route or output, `FRAME_CAPTURE_*` wins. The groups
are not mixed.

Set width and height together, and make both values greater than zero.
`FRAME_CAPTURE_FRAME`, when present, must also be greater than zero.
The gallery counts ready frames after layout and scrolling. This supports the
`frame-capture-video` CLI's one-process-per-frame launches on a backend
with live readback. For offline discovery, `static_capture_catalog()` with
`capture` lists unfiltered root keys and Rust names without opening a window.
`storybook_capture_launch_env` returns an `env` map and a `command` array.
Merge every `env` entry into the child process environment before executing
`command`. Each platform invokes Cargo directly. The command does
not inline the capture or MCP variables.

## Capture a live session

Call `storybook_open_story` with a stable `story_key`, then call
`storybook_capture_current_story`. The capture tool accepts an optional
`output_path`, optional paired `width` and `height`, a named `viewport`, and a
`controls` object. The control map is applied immediately before capture:

```json
{
  "output_path": "target/storybook-captures/button.png",
  "viewport": "mobile",
  "controls": {
    "disabled": { "type": "boolean", "value": true },
    "padding": { "type": "float", "value": 16.0 }
  }
}
```

Named viewports are `responsive`, `mobile` (390×844), `tablet` (768×1024),
and `desktop` (1440×900). Explicit paired dimensions take precedence over a
named viewport.

Only one Storybook automation mutation can be active at a time. Route opening,
control setters and resets, live or startup capture, and interaction batches
share the same operation guard and return `automation_busy` instead of queuing.
Catalog, current-story, control, and action reads remain available during a
batch and can observe intermediate rendered state. A successful capture result
contains the request ID, actual path, rendered pixel dimensions, and story
metadata.

`storybook_capture_launch_env` can construct the environment and platform
launch command for an external host. It accepts a `story_key` plus optional
output path, frame, paired dimensions, package, binary, feature list, and stdio
selection. It also accepts a named viewport when paired dimensions are omitted.

## Understand capture bounds and size

Captures contain the story canvas, excluding gallery navigation, the header,
and the workbench. Substory routes crop to the registered section region.

Width and height target the story canvas in physical pixels, overriding its
current preview size. Storybook adjusts the host window around the existing
gallery chrome so sidebars, headers, and the workbench remain mounted.
Live and startup captures wait up to five seconds for
the requested canvas dimensions to fit the visible story pane before cropping
the PNG. A layout that cannot fit returns `capture_unavailable`.
Changing the Canvas viewport or background restores its preview sizing.

The returned `pixel_width` and `pixel_height` describe the cropped PNG;
substory images use their section dimensions. Viewport text rendered by a
story can describe its logical live-window bounds instead of the PNG size.

An interaction capture is part of the same exclusive UI-thread operation. It
captures the first requested rendered frame after the final step; explicit
`wait_frames` steps delay that frame. If a semantic postcondition or capture
fails after input was dispatched, the structured error includes the request ID
and partial dispatched-step count. Do not retry an interaction batch
automatically.

## Troubleshoot automation

| Symptom | Action |
|---|---|
| Route not found | Discover the base key with `storybook_list_stories`, inspect the substory definition, and check filtering |
| Automation startup times out | Ensure the initialized application constructs a standard `Gallery` within 30 seconds |
| No live host is attached | Await initialization and construct a standard `Gallery` view |
| Width or height is rejected | Set both dimensions to positive integers |
| A control is rejected | Read the current control specs and use the advertised type, bounds, and options |
| Automation is busy | Wait for the active capture or mutation to complete; requests are not queued |
| Interaction tools are missing | Set `GPUI_STORYBOOK_MCP_ALLOW_INTERACTION=1` before server construction and rediscover tools |
| Action is unknown or arguments are invalid | Call `storybook_list_actions` for this launch and follow its argument schema |
| Semantic target is missing or duplicated | Open the intended route, call `storybook_list_interaction_targets`, and give every `.storybook_target()` element a unique route-local GPUI ID |
| Semantic value is missing or duplicated | Render the value in the active route and give every `.storybook_value(...)` element a unique route-local GPUI ID |
| Pointer point is rejected | Use finite normalized coordinates in `0.0..=1.0` or route-relative logical pixels inside the rendered bounds |
| Interaction reports partial execution | Inspect `steps_dispatched`; establish postconditions with `storybook_read_value` or `storybook_wait_for_value` and do not retry automatically |
| Stdio messages cannot be decoded | Route tracing and diagnostics to standard error |
| Startup capture times out | Confirm registrations are linked and test the same route interactively |
