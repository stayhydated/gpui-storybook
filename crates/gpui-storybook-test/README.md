# gpui-storybook-test

[![crates.io: gpui-storybook-test][crate-badge]][crate]

`gpui-storybook-test` provides portable headless execution for GPUI Storybook
registrations, aimed at integration tests and CI jobs that need isolated
captures, visual baselines, capture matrices, or frame budgets.

Requires Rust 1.100 or newer and the workspace Git pin of GPUI Kit. Headless
image capture uses a WGPU adapter on Linux and Windows or Metal on macOS.

## Overview

Each request creates a fresh `HeadlessAppContext`, initializes the core runtime
and linked `#[story_init]` hooks, constructs one registered story, and applies
typed controls and presentation before capture. Applications can provide assets,
initialization, theme and language adapters, and custom substory crop policy
through `RunnerConfig`.

Rendered regions and semantic registrations belong to each app/window context.
Fresh contexts and frames isolate identical route keys across matrix cases.
Scenario recordings resolve the selected key before initialization. Fixed and
responsive scenarios each initialize one app, and the case configurator sees
the declared viewport, background and controls before activation.

Use `runner.check_baselines(&store, tolerance)` for verification and
`runner.update_baselines(&store)` for explicit acceptance. Both return a
`BaselineRun` that requires a `BaselineStore` at compile time. Call
`capture(request)` or `run_matrix(&matrix)` on the run. Checks keep actual
and accepted PNGs separate. Updates stage the replacement even when the
output path names the accepted PNG.

The optional `performance` feature records GPUI profiler samples for draw and
dirty-to-present budgets.

Capture output depends on the current platform renderer, fonts, assets, and CI
hardware; keep accepted baselines scoped when those inputs differ. The
[runner API reference][api] describes baseline comparison and execution semantics.

## Features

The default feature set enables `capture`.

| Feature | Default | Purpose |
| --- | --- | --- |
| `capture` | Yes | Enables the core image-capture backend used by portable captures. |
| `performance` | No | Enables `gpui/profiler` for frame samples and performance budgets. |
| `video` | No | Streams `runner.record(key).scenario(name).output(path).run()` to ffmpeg with libx264. |

## Example

Plan mobile and desktop cases for every linked story without rendering a frame.
The test binary must retain the application library's inventory registrations;
an empty registry produces zero cases.

```rust
use gpui_storybook_test::{
    CaptureMatrix, StorybookTestError, ViewportCase, discover_stories_checked,
};

fn main() -> Result<(), StorybookTestError> {
    let stories = discover_stories_checked()?;
    let matrix = CaptureMatrix::new()
        .viewport(ViewportCase::mobile())
        .viewport(ViewportCase::desktop());
    let cases = matrix.expand(&stories)?;
    assert_eq!(cases.len(), stories.len() * 2);
    Ok(())
}
```

Give each control set a unique name. Matrix expansion rejects duplicate case
IDs before rendering. Check `MatrixReport::passed` after each run because
case failures are part of the report. The [maintained capture
test][example] supplies Storybook assets and a registered story to produce
and verify a PNG.

[crate-badge]: https://img.shields.io/crates/v/gpui-storybook-test.svg?label=gpui-storybook-test
[crate]: https://crates.io/crates/gpui-storybook-test
[api]: https://docs.rs/gpui-storybook-test
[example]: https://github.com/stayhydated/gpui-storybook/blob/master/examples/story/tests/portable_capture.rs
