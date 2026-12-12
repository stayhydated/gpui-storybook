# Portable testing and visual baselines

`gpui-storybook-test` runs registered stories in fresh
`gpui_kit::HeadlessAppContext` instances. Use it for story-isolated integration
tests, PNG capture, visual baselines, capture matrices, and optional GPUI frame
budgets without opening the gallery shell.

For the Storybook 0.10 / Kit 0.12 line, add it as a development
dependency. Enable `performance` only when tests need
GPUI profiler samples and budgets:

```toml
[dev-dependencies]
gpui-storybook-test = { version = "0.10", features = ["performance"] }
```

Keep the crate that contains the story registrations linked from the test
binary. Inventory discovery can only see registrations that the linker retains.

## Capture one fresh story

The runner constructs the real registered story, applies typed controls and
presentation, settles the requested frames, and captures the story route:

```rust,no_run
use gpui_storybook_test::{CaptureRequest, HeadlessStoryRunner};

let runner = HeadlessStoryRunner::default();
let mut request = CaptureRequest::new("my-stories-ButtonStory");
request.output_path = Some("target/storybook/button.png".into());

let report = runner.capture(request)?;
assert_eq!(report.story.key, "my-stories-ButtonStory");
# Ok::<(), gpui_storybook_test::StorybookTestError>(())
```

Every request gets a new app, window, story entity, and set of GPUI globals.
On native targets, the fresh app installs its Tokio bridge before the core
runtime and linked `#[story_init]` hooks. Those hooks can use
`gpui_storybook_test::tokio_bridge::Tokio::handle` to spawn async work.
Use `runner.open(request)` when a test needs to update the live app, set a
control, advance the test clock, or inspect a runtime story snapshot before
capturing. A story without a typed control target reports an empty control
snapshot; applying a non-empty control map still fails with
`ControlsUnavailable`.

`PortableStory::apply_controls` checks the whole map against the declared
controls before editing the story. For example, an out-of-range padding
value leaves a preceding checkbox unchanged. A field conversion or custom
setter can still fail during application, leaving earlier edits in place.

Pass the application's normal `AssetSource` through `RunnerConfig` when stories
load embedded fonts, icons, or images. Use the application initializer for
consumer-owned GPUI globals. The built-in `light`, `dark`, `Default Light`, and
`Default Dark` theme names apply GPUI Component's matching mode directly.
Other named themes and all named languages require a case configurator; the
runner fails the case instead of attaching an unapplied label to a capture.

## Run a capture matrix

`CaptureMatrix` expands the Cartesian product of stories, root or substory
routes, viewports, canvas backgrounds, themes, languages, and named typed-control
sets. Stable case IDs identify each combination in output paths, baselines,
and structured reports. Give each control set a unique name. Two sets with
the same name produce the same matrix ID even if their values differ, so
expansion rejects duplicate IDs before rendering. `ControlCase::default()`
selects the empty set named `default`. Individual request IDs use bounded
digests for control maps, and reports retain the full typed values.

This matrix captures one story at two viewports in light and dark presentation:

```rust,no_run
use gpui_storybook_test::{
    BaselineStore, BaselineTolerance, CaptureMatrix,
    HeadlessStoryRunner, PresentationCase, ViewportCase,
};

let runner = HeadlessStoryRunner::default();
let matrix = CaptureMatrix::new()
    .story("my-stories-ButtonStory")
    .viewport(ViewportCase::mobile())
    .viewport(ViewportCase::desktop())
    .presentation(PresentationCase::light())
    .presentation(PresentationCase::dark())
    .output_dir("target/storybook/actual");
let baselines = BaselineStore::new("tests/storybook-baselines");

let checks = runner.check_baselines(&baselines, BaselineTolerance::exact());
let report = checks.run_matrix(&matrix)?;
assert!(report.passed, "{report:#?}");
# Ok::<(), gpui_storybook_test::StorybookTestError>(())
```

Root and substory captures use Storybook's rendered capture-region registry, so
the saved image excludes any surrounding Storybook shell. A requested substory
must have rendered through `capture_substory` or `capture_substory_with_key`;
missing routes are explicit failures. For an application-owned route surface,
install `RunnerConfig::route_capture`; that callback owns route verification and
cropping without requiring a matching core capture-region entry.

## Keep baseline updates intentional

`check_baselines` and `update_baselines` return a `BaselineRun` that borrows
the runner and a required `BaselineStore`. Rust rejects a missing store at
compile time. Reuse the run for `capture(request)` and `run_matrix(&matrix)`.

- `runner.check_baselines(&store, tolerance)` prepares a run that compares
  dimensions and pixel metrics. Keep actual output separate from the accepted
  PNG. Missing and mismatched images remain report outcomes.
- `runner.update_baselines(&store)` prepares an explicit acceptance run.
  Never use it as a CI fallback. The store stages each replacement so an
  encoding failure leaves the accepted PNG intact, even when both paths name
  the same file.

If you load a `BaselinePolicy` from configuration, you can still pass it to
`runner.capture_with_baseline` or `runner.run_matrix` with an optional store.
`Ignore` skips baseline reads and writes. Passing `None` for `Check` or
`Update` fails before rendering each case.

A matrix keeps running after a case failure and records typed failure data for
every case. Fail the enclosing test or command when `MatrixReport::passed` is
false.

## Enforce frame budgets

With the `performance` feature, add `PerformanceOptions` to a request or matrix.
The runner collects GPUI's native draw and dirty-to-present histograms inside
the fresh story window, then can enforce minimum sample counts and p95 or
maximum-duration budgets. These measurements are better suited to regression
checks than the cumulative gallery Perf tab because each case starts with an
isolated window and its own histograms.

`PerformanceBudget` duration setters preserve nanoseconds up to `u64::MAX`.
Larger durations saturate at that limit, so increasing a budget cannot wrap it
into a stricter threshold.

Treat timing thresholds as platform-specific test policy. Pin the renderer,
fonts, assets, viewport, theme, language, controls, and CI hardware class before
comparing either pixels or frame timing.

## Platform expectations

The runner asks `gpui_platform` for the current headless renderer. In the
pinned `gpui-pre` 0.3.15 stack, `current_headless_renderer` returns a Metal
renderer on macOS and a Wgpu renderer on Linux, so an explicit headless runner
capture runs on both. Windows gets `Ok(None)`, and its DirectX renderer reaches
`render_to_image` only through a real window, which the runner's headless
context does not create.

Headless capture therefore follows one path per platform:

| Platform | Portable runner capture | Application capture |
|---|---|---|
| macOS | Metal headless renderer | Metal window renderer |
| Linux | Wgpu headless renderer (gpui-pre 0.3.15) | Wayland branch with its pinned GPUI Pre 0.3.15 patches |
| Windows | Not available (`Ok(None)`) | DirectX window readback on an unshown window |

The runner owns its offscreen window and renderer inside a fresh
`HeadlessAppContext`, so captures need no display server, compositor, launcher,
or session runtime; a plain `cargo test` works with `DISPLAY` and
`WAYLAND_DISPLAY` unset. Linux needs a working wgpu adapter: a hardware driver
or a Mesa software Vulkan/GL driver such as `mesa-vulkan-drivers` and
`libgl1-mesa-dri`. Fakeland and `gpui-storybook-launch` belong to the live
application and MCP path, which is separate from the runner.

For Wayland application capture, apply the GPUI patches described in
[Automation and capture](automation.md#pin-the-wayland-capture-backends).
The `mcp` feature supports Linux and macOS. The `wayland-render-image` branch
also verifies application capture on a private Wayland display at desktop, tablet,
mobile, and custom sizes. Visual baselines are renderer- and font-sensitive, so
keep separate accepted images when CI spans platforms with materially different
output.
