# Component story example

`gpui-storybook-example-component` demonstrates
`#[derive(ComponentStory)]` for components that render from example data while
Storybook supplies the focusable wrapper.

Requires Rust 1.100 or newer, GPUI Kit 1.0.0, and a native GPUI display for the
interactive gallery. This example package is not published.

## Overview

The custom Card tool and Usage panel share the window's workbench state.
Docs displays a highlighted declaration or the supplied WelcomeCard snippet.

The example covers literal, computed, and localized metadata; typed controls
whose reset values come from `example = ...`; grouped variants; and
component-owned scenarios. `WelcomeCard` declares a tablet viewport for
`editorial-copy` before the component wrapper is constructed. It also shows how
components expose stable semantic targets and serialized values to automation.

## Features

No optional workbench features are enabled by default. The facade's normal
`macros` feature remains enabled.

| Feature | Default | Purpose |
| --- | --- | --- |
| `driver` | No | Enables Kit debug commands for the gallery window. |
| `video` | No | Enables isolated scenario MP4 recording through the facade. |
| `inspector` | No | Forwards `gpui-storybook/inspector`. |
| `mcp` | No | Forwards `gpui-storybook/mcp` on Linux, macOS and Windows. |
| `performance` | No | Forwards `gpui-storybook/performance`. |

## Commands

From the workspace root, with the native GPUI prerequisites available:

```sh
cargo run -p gpui-storybook-example-component
```

This opens the gallery with [`WelcomeCard`][example] and this package's other
linked registrations.
Linux MCP sessions run offscreen when no Wayland display or socket is set.
Use `GPUI_STORYBOOK_HEADLESS=1` to force offscreen automation.

[example]: https://github.com/stayhydated/gpui-storybook/blob/master/examples/component/src/components/welcome_card.rs
