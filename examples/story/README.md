# Explicit story example

`gpui-storybook-example-story` demonstrates `#[story]` registrations for
previews that own GPUI state, focus, actions, lifecycle, or custom wrapper UI.

Requires Rust 1.100 or newer, GPUI Kit 0.12.0, and a native GPUI display for the
interactive gallery. This example package is not published.

## Overview

The example covers typed `StoryControls`, stable `Substory` routes, grouped
variants, scoped workbench actions, declared
scenarios, static catalog export, and semantic automation targets and values.
`InteractionStory` is the inert fixture for MCP input and structured-state
checks, while `ActionsAndScenariosStory` demonstrates one command model shared
by buttons, key bindings, workbench actions, and fresh scenario runs.

## Features

No optional workbench features are enabled by default. The facade's normal
`macros` feature remains enabled.

| Feature | Default | Purpose |
| --- | --- | --- |
| `inspector` | No | Forwards `gpui-storybook/inspector`. |
| `mcp` | No | Forwards `gpui-storybook/mcp`; supported on Linux and macOS. |
| `performance` | No | Forwards `gpui-storybook/performance`. |

## Commands

From the workspace root, with the native GPUI prerequisites available:

```sh
cargo run -p gpui-storybook-example-story
```

This opens the gallery with [`HelloWorld`][example] and this package's other
linked registrations.
For MCP sessions, Linux uses `gpui-storybook-launch` and a private Fakeland compositor.

[example]: https://github.com/stayhydated/gpui-storybook/blob/master/examples/story/src/stories/hello.rs

## Wayland startup capture

On Linux with Fakeland and Vulkan software rendering available, run
`just wayland-capture-test`. The isolated compositor test captures the story at
four window sizes and checks that the PNG contains story content rather than
workbench controls. This branch pins the matching GPUI Pre Wayland backends.
