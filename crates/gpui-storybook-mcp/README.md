# gpui-storybook-mcp

[![Codecov: gpui-storybook-mcp][codecov-badge]][codecov]
[![crates.io: gpui-storybook-mcp][crate-badge]][crate]

`gpui-storybook-mcp` provides typed MCP automation and story-region PNG capture
over `SharedAutomationBackend` on Linux, macOS and Windows. Applications normally enable
it through the [facade's `mcp` feature][facade].

Requires Rust 1.100 or newer and a live GPUI Storybook host.
Depend on this crate directly when owning the MCP server or capture lifecycle.

## Overview

Servers register tools from the backend's advertised capabilities and the explicit
interaction opt-in. Shared request types and validation come from
`gpui-storybook-automation`; the gallery implementation remains in core.

The tools discover stable story routes, read and set typed controls, run
declared scenarios, inspect rendered semantic values, and capture named
viewports or explicit dimensions. Interaction batches support `wait_for_value`
steps that gate subsequent input on bounded semantic readiness. Generic actions
and input are exposed only
when `GPUI_STORYBOOK_MCP_ALLOW_INTERACTION=1`; those operations can trigger
application effects.

`storybook_read_docs` searches enabled registrations, controls, tags and Rustdocs
without switching stories. `changed_files` matches registration source and
declared dependency paths. With interaction enabled, `storybook_inspect_story`
lists rendered sections, callback events and Kit findings, and
`storybook_run_suite` runs fresh scenarios and reports individual failures.
An empty selection returns an error. Interaction-enabled galleries also offer
`storybook_workshop` for recording and debugger commands, `storybook_watch` for
cursor-based updates, `storybook_affected` for reverse Cargo dependencies and
`storybook_compare` for local PNGs. Set `GPUI_STORYBOOK_ARTIFACTS` to save
failure snapshots and reproduction data.

Gallery captures wait for the requested story canvas dimensions and exclude gallery
chrome from the PNG. Explicit paired dimensions override named viewports.
Startup uses `FRAME_CAPTURE_*` and counts actual ready
frames. With interaction enabled, capable hosts expose `pointer_drag` and
`storybook_record_scenario` for isolated, fixed-rate MP4 export.
The recording uses the scenario's initial viewport and controls and leaves
the current live story instance intact.

Launch through Cargo on every platform. In this Wayland checkout,
`gpui_storybook::run_storybook` uses an offscreen gallery for Linux stdio
and startup PNGs when no Wayland display or socket is provided. Set
`GPUI_STORYBOOK_HEADLESS=1` to force offscreen automation on any desktop
or `0` to require native windows.
Logs belong on standard error so the
JSON Lines transport on standard input and output remains valid.

## Example

In an active session, select a story with `storybook_open_story`, then read its control
keys with `storybook_read_controls`. For a story exposing a `disabled` control,
pass this arguments payload to `storybook_set_control` (it is not a complete
JSON-RPC message):

```json
{
  "control_key": "disabled",
  "value": { "type": "boolean", "value": true }
}
```

The tool applies the boolean to the active concrete story and returns its updated
control snapshot. See the [tool API reference][api] for the advertised schemas and
automation failures.

[codecov-badge]: https://codecov.io/gh/stayhydated/gpui-storybook/branch/master/graph/badge.svg?component=gpui-storybook-mcp
[codecov]: https://codecov.io/gh/stayhydated/gpui-storybook
[crate-badge]: https://img.shields.io/crates/v/gpui-storybook-mcp.svg?label=gpui-storybook-mcp
[crate]: https://crates.io/crates/gpui-storybook-mcp
[facade]: https://crates.io/crates/gpui-storybook
[api]: https://docs.rs/gpui-storybook-mcp
