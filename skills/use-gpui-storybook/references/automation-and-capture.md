# Automation and capture

## Enable automation

On Linux, macOS or Windows, forward the facade feature:

```toml
[features]
mcp = ["gpui-storybook/mcp"]
```

Set `GPUI_STORYBOOK_MCP_STDIO=1` to serve MCP over stdio. Route tracing
and diagnostic logs to standard error.

Align the workspace Kit revision with Storybook. Enable `driver` for Kit debug commands. Use
`GPUI_KIT_DRIVER=stdin` separately from MCP stdio, or `socket:<path>` on
Unix. `windows`, `find role:button`, and `click id:save` operate on the whole
window. On custom elements use `.id("save").test_support()` before focus
handlers and `.storybook_target()` for route-local MCP interaction. Unique
ID and bounds matches include `observed` metadata.

For native Wayland window readback, use the [separate Wayland branch](https://github.com/stayhydated/gpui-storybook/tree/wayland-render-image)
and its documented backend setup.

```bash
GPUI_STORYBOOK_MCP_STDIO=1 \
cargo run -p my-app-storybook --features mcp
```

Use `gpui_storybook::run_storybook` so Linux stdio and startup PNG sessions
use the offscreen WGPU gallery. Set `GPUI_STORYBOOK_HEADLESS=1` to use an
offscreen gallery on any desktop, or `0` for native windows. Native Wayland
does not provide window readback. Native Windows uses DirectX and macOS uses Metal.

### Verify raw stdio with the upstream example

From a checkout of `stayhydated/gpui-storybook`, use the explicit story example
for an end-to-end check:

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
advertised `inputSchema` when constructing later calls.
The first tool call waits up to 30 seconds for the gallery to publish
its story catalog and attach the live automation host.

Set `GPUI_STORYBOOK_MCP_ALLOW_INTERACTION=1` only when the client should receive
generic in-process interaction tools. The value must be exactly `1`; otherwise
the tools are omitted. This capability can trigger any effect reachable from a
story action or input handler, so use an inert fixture or a safe backend.

The standard `Gallery::view` constructor attaches
the controller installed by `gpui_storybook::init`.
Its `view_with_automation` variant carries the supplied controller into the
Scenarios workbench even when it is not installed as the default global.
Retain the MCP automation state across calls until the transport or
application host is explicitly stopped.

## MCP tools

- `storybook_list_stories`
- `storybook_affected` (interaction capability; `changed_files` plus reverse
  dependencies from the offline locked Cargo graph)
- `storybook_compare` (interaction capability; `expected_path`, `actual_path`,
  optional new `diff_path`, `tolerance`, `max_different_pixels`; check `passed`)
- `storybook_workshop` (interaction capability; `request.action` is `debug`,
  `step`, `resume`, `stop`, `status`, `check_keyboard`, `start_recording`,
  `stop_recording`, `read_recording` or `replay_recording`)
- `storybook_watch` (interaction capability; pass `after` and `timeout_ms`
  for bounded subscriptions; rediscover state on `missed`)
- `storybook_read_docs` (optional `story_key`, `tag`, `query`, `changed_files`;
  matches source and declared dependencies, without navigation)
- `storybook_inspect_story` (interaction capability; rendered `sections`,
  fixture `events` and observed Kit accessibility findings)
- `storybook_run_suite` (interaction capability; optional `story_keys`, one
  lease; check `failed` and `results` even when transport succeeds)
- `storybook_get_story`
- `storybook_current_story`
- `storybook_open_story`
- `storybook_list_scenarios`
- `storybook_read_controls`
- `storybook_read_semantic_values`
- `storybook_read_value`
- `storybook_wait_for_value`
- `storybook_set_control`
- `storybook_reset_control`
- `storybook_capture_current_story`
- `storybook_capture_launch_env`
- `storybook_list_actions` (interaction capability)
- `storybook_list_interaction_targets` (interaction capability)
- `storybook_click_target` (interaction capability)
- `storybook_run_scenario` (interaction capability)
- `storybook_record_scenario` (interaction and `video`): supply root `story_key`,
  `scenario_key`, `.mp4` `output_path`, `frames` (1–3600) and `fps` (1–120).
  The portable exporter needs ffmpeg with libx264 and a headless renderer.
- `storybook_run_steps` (interaction capability; optional `presentation` and
  exact semantic `postconditions` before capture)

Use advertised typed fields. Width and height are optional only as a pair.
Empty suites return an error. The `gpui-storybook-cli` binary takes
`--host PATH`, with `list`, `docs`, `affected`, `inspect`, `test`, `run`,
`capture`, `compare`, `review`, `record`, `record-inputs` and `replay`.
`--artifacts DIR` enables failure bundles. The standard Linux automation host
defaults to offscreen WGPU. Use the separate Wayland branch for native
window readback.
Control operations use tagged `ControlValue` objects shared with the UI:

```json
{
  "control_key": "disabled",
  "value": { "type": "boolean", "value": true }
}
```

Read controls after opening the intended route. Reset with a `control_key` for
one value or omit it for all values. A capture request can include a `controls` map
so it applies serialized values immediately before rendering.

Import `gpui_storybook::StorybookElementExt as _`, wrap Serde-serializable
application state with `.storybook_value(&state)`, then use
`storybook_read_value` for one `value_key` or `storybook_wait_for_value` for a
bounded exact match on the complete value or an RFC 6901 JSON Pointer. The wait
performs fresh reads and never retries the preceding interaction. Use capture
when pixels and layout are the evidence. The implicit method uses the GPUI
element ID as its key and derives the label; use
`.storybook_value_as(key, label, &state)` for explicit metadata.

Capture requests also accept `responsive`, `mobile`, `tablet`, or `desktop` as
a `viewport`. Explicit paired width and height take precedence. The live
gallery chrome remains mounted for layout, while the returned PNG is
cropped to the story canvas and excludes that chrome. Live and startup captures
wait up to five seconds for the requested canvas dimensions to fit the visible
story pane; a layout that cannot fit returns `capture_unavailable`.
Changing the Canvas viewport or background restores its preview sizing.
The launch-env tool accepts the same named presets when dimensions are omitted.
Treat the returned `pixel_width` and `pixel_height` as authoritative; viewport
text rendered by a
story can describe its logical live-window bounds instead of the PNG size.

## Interaction batches

Prefer controls, then registered actions, semantic targets, keystrokes, and
finally story-relative pointer coordinates. Discover non-internal runtime
actions and their JSON argument schemas with `storybook_list_actions` after
every launch.

In web galleries the host page sets the window size. Exercise fixed-size
scenarios with the workbench docked below the preview and keep the center
of semantic click targets visible in a short pane.

Use `storybook_list_scenarios` to discover stable scenario keys on the current
or requested story. `storybook_run_scenario` recreates that story from
constructor defaults, rebinds controls and focus, and runs the declaration's
initial controls and presentation, named steps, exact semantic postconditions,
and optional capture. It shares the interaction operation guard and reports the
declaration with its structured result. Never resume or retry a partial run.

Wrap visible controls with `.storybook_target()`. After opening a route,
call `storybook_list_interaction_targets` to discover live route-relative
bounds, then call `storybook_click_target` with `target_key`, or use
`{ "type": "click_target", "target_key": "..." }` in a batch. Keys must be
unique within one story or substory route. The implicit method uses the GPUI
element ID and derives a readable label; use
`.storybook_target_as(key, label)` when those values need to differ.

`storybook_run_steps` accepts an optional `story_key`, controls, paired rendered-pixel
dimensions or viewport, a required non-empty step list, and an optional final
capture. Step types are `focus_next`, `focus_previous`, `blur`, `keystrokes`,
`text`, `dispatch_action`, `click_target`, `pointer_move`, `pointer_click`,
`pointer_drag` (driver hosts; `from` and `to` points), `scroll`,
`wait_for_value`, and `wait_frames`. Supplying a `story_key` focuses the
selected story's focus handle before the first step.

Keystroke strings follow the runtime host OS, including browser hosts:
`secondary-` means Command on macOS and Control elsewhere.

GPUI defers registered-action dispatch; the executor resumes with the next step
after that dispatch is delivered. Before input that depends on asynchronous
completion, insert `wait_for_value` with `value_key`, optional `json_pointer`,
exact JSON `expected`, and optional `max_frames` (1–120, default 120).
`StoryInteractionStep::WaitForValue` uses the same fields in a typed scenario.
The batch retains its exclusive lease while checking fresh rendered state; a
timeout prevents later steps. The step observation's `value_match` records the
matching value and frames waited. Keep final postconditions to verify the full
flow. Use `wait_frames` for a fixed rendering delay.

Pointer points default to normalized `x`/`y` values in `0.0..=1.0`. The
`logical_pixels` space is relative to fresh active-route bounds. Points cannot
reach Storybook chrome or the global screen. A click dispatches move, down, and
up.

Limits are 64 steps, 64 binding strings per `keystrokes` step, 4 KiB across
UTF-8 text values and keystroke syntax, 120 fixed-wait frames, up to 120 frames
per semantic wait, and one final capture. The fixed-wait budget counts only
`wait_frames`; semantic waits and final postconditions each have their own
bound. Complete validation happens before input dispatch. The capture is the
first requested frame after the final step or explicit waits. Runtime failures
report `steps_dispatched`; do not retry automatically.

Capture, navigation, control mutations, and interaction share one exclusive
operation. Reads remain available while it runs and may observe intermediate
state. The interaction tool is destructive, non-idempotent, and open-world;
dispatch does not authorize or prove semantic success.

Direct integrations enable the capability with
`StorybookMcpServerOptions::default().with_interaction(true)` and
`server_with_options` or `register_tools_with_options`.

## Routes

Base routes use `{cargo-package-name}-{registered-type-name}`. Substory routes
append `/substory-key`.

Discover active base routes with `storybook_list_stories`. Discover a
substory suffix from its `Substory` enum, string section title, or custom
`StorySectionBase`.

## Startup capture

Launch an MCP-enabled binary with:

```bash
FRAME_CAPTURE_ROUTE=my-app-storybook-ButtonStory \
FRAME_CAPTURE_PATH=target/storybook-captures/button.png \
cargo run -p my-app-storybook --features mcp
```

Optional variables:

- `FRAME_CAPTURE_WIDTH` and `FRAME_CAPTURE_HEIGHT`: positive paired values;
- `FRAME_CAPTURE_FRAME`: positive one-based count of rendered, layout-ready frames.

Capture startup disables persistence and forces light appearance, the
`Default Light` theme, and the typed fallback language. Stdio-only startup
uses the same presentation with temporary storage.
`storybook_capture_launch_env` returns an `env` map and a `command` array. Merge
every `env` entry into the child process environment before executing
`command`. All platforms launch Cargo directly. A startup PNG takes priority
over MCP stdio and exits once the image is written.

Captures exclude gallery chrome. A substory route crops to its section.
Paired dimensions target the story region rather than collapsing the complete
window. Use returned pixel dimensions as the rendered source of truth.

## Portable headless tests

Use `gpui-storybook-test` when a test or CI job should run a story without the
gallery shell, MCP process, or external compositor lifecycle. Keep the
story-bearing crate linked so inventory discovery retains its registrations.
Each request creates a fresh `HeadlessAppContext`, initializes the core runtime
and linked `story_init` hooks, constructs one registered story, applies typed
controls and presentation, and captures the rendered root or substory region.
On native targets, Storybook's Tokio bridge is installed before the core runtime
and hooks. Hooks can use `gpui_storybook_test::tokio_bridge::Tokio::spawn` or
`gpui_storybook_test::tokio_bridge::Tokio::handle`.
Matrix IDs encode each axis independently. Give each control set a unique
name because matrix expansion rejects duplicate case IDs before rendering.
Generated request IDs use a bounded digest for serialized controls while
structured reports retain the complete typed values. The `output_dir`
filenames preserve distinct case labels.

Stories without typed controls report an empty control snapshot. A non-empty
control map still fails. Portable and live control batches validate all
entries against their specs before editing. If a field conversion or custom
setter fails, re-read the controls because earlier edits may have succeeded.
For an application-owned substory surface, install
`RunnerConfig::route_capture` and let the callback own route verification and
cropping without registering that route with the core capture helpers.

Pass consumer assets through `RunnerConfig::asset_source` and install any
application-owned globals with its initializer. Built-in light and dark theme
names apply GPUI Component's modes directly; any other named theme and every
named language matrix axis must have a case configurator. Allow the typed
configuration error to fail the case instead of recording a misleading label.

Build deterministic matrices from route, viewport, canvas background, theme,
language, and named control axes. Use `runner.check_baselines(&store, tolerance)`
for verification and reserve `runner.update_baselines(&store)` for deliberate
acceptance. Reuse the resulting `BaselineRun` for `capture` and `run_matrix`.
Check `MatrixReport::passed` even if the call succeeds. Keep check outputs
separate from accepted PNGs. With the `performance` feature, require enough
native GPUI profiler samples before enforcing draw or dirty-to-present p95
and maximum budgets.
`PerformanceBudget` duration setters saturate at `u64::MAX` nanoseconds.

Portable capture uses Metal on macOS and WGPU on Linux and Windows.
With `video`, call `runner.record(key).scenario(name).output(path).run()`
to encode a root scenario in one fresh context. Keep scenario declarations
independent of app initialization: the recorder resolves the viewport and
initial controls before opening the window. Include setup and assertions in
the frame budget.
Treat renderer, fonts, assets, and CI hardware as part of the baseline or timing
environment; keep platform-specific accepted output where rasterization differs.

## Failure checks

- Route missing: inspect active filters and discover the base key again.
- No live host: await initialization and construct a standard view.
- For sequential mutations, wait for the gallery’s reply before submitting
  the next command. A suite holds the operation guard until all its scenarios
  finish. Overlapping mutations return `automation_busy`.
- Interaction tools missing: set the explicit capability before server
  construction and rediscover tools.
- Invalid action: rediscover actions for this launch and use its JSON schema.
- Invalid semantic target: list targets after opening the route and remove duplicate route-local keys.
- Invalid semantic value: render the wrapper in the active route and remove duplicate route-local keys.
- Partial interaction failure: inspect the dispatched count and do not retry.
- Invalid dimensions: provide positive width and height together.
- Corrupt stdio: move application logs to standard error.
- Startup timeout: confirm story registration linkage and open the route
  interactively.
