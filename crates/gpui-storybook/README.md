# gpui-storybook

[![Codecov: gpui-storybook][codecov-badge]][codecov]
[![crates.io: gpui-storybook][crate-badge]][crate]

`gpui-storybook` is the application-facing facade for building a searchable
GPUI component gallery with typed controls, scoped actions,
themes, viewports, and repeatable scenarios with bounded semantic readiness.

Requires Rust 1.100 or newer and GPUI Kit 1.0.0. The optional `mcp` feature
supports Linux, macOS and Windows.

## Overview

- Register stateful previews with `#[story]`, derive component previews with
  `ComponentStory`, and organize stable substory routes with `Substory`.
- Initialize preferences and localization once, await readiness, and construct
  a `StorybookWindow`.
- Browse **Canvas** and **Docs** views and edit the active story in a resizable
  workbench below or to the right of the preview.
- Find variants by label, key, or tag. Paste a story key into the command
  palette to open the exact member, or search for a workbench panel.
- Share preview presets, debug tests, and register native tools and panels
  with `StorybookWindowUi`. Use `record_story_event` to show callback arguments
  in Actions.
- Register shared canvas decorators and fixture guards during `story_init`.
  Favorites, recent routes, named presets and layout use the consumer's
  preference repository. The Scenarios recorder exports Rust and replays
  against a fresh instance.
- Enable `mcp` for desktop automation and capture, `inspector` for GPUI
  Inspector integration, or `performance` for frame telemetry.

The facade also exposes static registration catalogs for documentation and
tooling without constructing stories or opening a window. Localized consumer
metadata uses `try_localize_message(cx, &message)` and handles `Option<String>`
through the application's locale context.

Live captures size the story canvas to a named viewport or explicit pixel
dimensions and crop gallery chrome from the PNG. Recordings run independently
of the live gallery and use the scenario's viewport and controls from startup.

In this Wayland checkout, `run_storybook` uses an offscreen live gallery for
Linux MCP stdio and startup PNGs when no Wayland display or socket is provided.
Set `GPUI_STORYBOOK_HEADLESS=0` to require a native window with the pinned
Wayland backends, or `1` to explicitly run offscreen. macOS and Windows
default to native windows.
Use GPUI ES Fluent 0.8 in the locale adapter to install consumer translations
independently of the Storybook shell.

## Features

The default feature set enables `macros`.

| Feature | Default | Purpose |
| --- | --- | --- |
| `driver` | No | Debug Kit input and observation via `GPUI_KIT_DRIVER=stdin` or a Unix socket. |
| `capture` | No | Canvas readback, PNG comparisons and explicit baseline approval. |
| `video` | No | Isolated scenario recordings on Linux, macOS and Windows with ffmpeg. |
| `inspector` | No | Forwards the core Inspector feature and re-exports `StoryInspectorState`. |
| `macros` | Yes | Re-exports registration, control, substory, and initialization macros. |
| `mcp` | No | Enables live MCP serving and re-exports `mcp::capture` helpers on desktop. |
| `performance` | No | Forwards core GPUI profiler histograms and the Perf-tab debug frame overlay. |

## Example

A tooling binary can export the static registrations without opening a GPUI
window. Keep its story-bearing application library linked so the inventory
contains those stories; an unregistered binary exports an empty `stories` array.

```rust
use gpui_storybook::{StoryCatalogExportError, static_story_catalog_json_pretty};

fn main() -> Result<(), StoryCatalogExportError> {
    let catalog = static_story_catalog_json_pretty()?;
    println!("{catalog}");
    Ok(())
}
```

The JSON contains stable story keys, source locations, Rustdocs, and control
shape metadata. Runtime titles and control defaults are resolved by live stories.
See the [catalog API][catalog-api] and the [maintained story library][example].

[codecov-badge]: https://codecov.io/gh/stayhydated/gpui-storybook/branch/master/graph/badge.svg?component=gpui-storybook
[codecov]: https://codecov.io/gh/stayhydated/gpui-storybook
[crate-badge]: https://img.shields.io/crates/v/gpui-storybook.svg?label=gpui-storybook
[crate]: https://crates.io/crates/gpui-storybook
[catalog-api]: https://docs.rs/gpui-storybook/latest/gpui_storybook/fn.static_story_catalog_json_pretty.html
[example]: https://github.com/stayhydated/gpui-storybook/blob/master/examples/story/src/lib.rs
