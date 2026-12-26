# gpui-storybook-launch

[![crates.io: gpui-storybook-launch][crate-badge]][crate]

`gpui-storybook-launch` runs a child command inside a private [Fakeland] Wayland
session on Linux to exercise the native Wayland platform without a physical
display. The default offscreen Storybook MCP host runs without a compositor.

Requires Rust 1.101 or newer, Linux, `fakeland` on `PATH`, and a working Wgpu
adapter for the child GPUI application.

Fakeland supplies frame callbacks. Use the offscreen gallery for PNG capture;
the standalone GPUI Wayland renderer lacks window image readback.

For live Wayland window capture, build the [separate Wayland branch][wayland-patches]
with its documented backend configuration.

[wayland-patches]: https://github.com/stayhydated/gpui-storybook/tree/wayland-render-image

## Commands

From the GPUI Storybook workspace, with Fakeland and the native rendering
prerequisites available, run the story example as the child command after `--`:

```sh
GPUI_STORYBOOK_MCP_STDIO=1 \
GPUI_STORYBOOK_HEADLESS=0 \
gpui-storybook-launch -- cargo run -p gpui-storybook-example-story --features mcp
```

The launcher requires a nonempty command after the first `--`. It passes
subsequent arguments, including `--help` and additional `--` separators, to
the child unchanged.

The launcher looks up `fakeland` on `PATH`. Set `GPUI_STORYBOOK_FAKELAND`
or pass `--fakeland PATH` to select an executable. The child inherits standard
input, output, and error. When the child exits, the launcher stops Fakeland
and returns the child's exit status. Startup errors include available Fakeland
diagnostics.

Inside the child, `WAYLAND_DISPLAY` selects the private display and
`FAKELAND_SOCKET` directs `fakeland ctl` to that session.

[Fakeland]: https://github.com/zortax/fakeland
[crate-badge]: https://img.shields.io/crates/v/gpui-storybook-launch.svg?label=gpui-storybook-launch
[crate]: https://crates.io/crates/gpui-storybook-launch
