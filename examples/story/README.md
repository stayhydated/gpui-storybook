# Explicit story example

`gpui-storybook-example-story` demonstrates `#[story]` registrations for
previews that own GPUI state, focus, actions, lifecycle, or custom wrapper UI.

Requires Rust 1.100 or newer, GPUI Kit 1.0.0, and a native GPUI display for the
interactive gallery. This example package is not published.

## Overview

Button demonstrates nested categories and conditional visibility. Interaction
automation exposes a semantic target, a text field and callback history for
recording and replay. `scripts/workshop-smoke.py` drives the built executable
through the Kit socket and MCP stdio together on Linux.

The example covers typed `StoryControls`, stable `Substory` routes, grouped
variants, scoped workbench actions, declared
scenarios, static catalog export, and semantic automation targets and values.
`InteractionStory` is the inert fixture for MCP input and structured-state
checks, while `ActionsAndScenariosStory` demonstrates one command model shared
by buttons, key bindings, workbench actions, and fresh scenario runs.
The `mobile-click` scenario starts at 390×844 logical pixels with a custom
prefix and asserts that the pointer target receives one click.

## Features

No optional workbench features are enabled by default. The facade's normal
`macros` feature remains enabled.

| Feature | Default | Purpose |
| --- | --- | --- |
| `driver` | No | Enables Kit debug commands such as `find id:pointer-target` in InteractionStory. |
| `video` | No | Enables scenario MP4 recording and the portable video integration test. |
| `inspector` | No | Forwards `gpui-storybook/inspector`. |
| `mcp` | No | Forwards `gpui-storybook/mcp` on Linux, macOS and Windows. |
| `performance` | No | Forwards `gpui-storybook/performance`. |

## Commands

From the workspace root, with the native GPUI prerequisites available:

```sh
cargo run -p gpui-storybook-example-story
```

This opens the gallery with [`HelloWorld`][example] and this package's other
linked registrations.
Without a Wayland display or socket, Linux MCP sessions run offscreen.
To exercise the stdio interaction and capture path, run `cargo test -p gpui-storybook-example-story --features mcp,driver --test mcp_session`.

[example]: https://github.com/stayhydated/gpui-storybook/blob/master/examples/story/src/stories/hello.rs
