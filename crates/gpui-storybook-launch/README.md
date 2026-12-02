# gpui-storybook-launch

[![crates.io: gpui-storybook-launch][crate-badge]][crate]

`gpui-storybook-launch` runs a child command inside a private [Fakeland] Wayland
session on Linux, supplying the compositor-driven frame callbacks required by
GPUI Storybook MCP and startup capture without using the physical display.

Requires Rust 1.100 or newer, Linux, `fakeland` on `PATH`, and a working Wgpu
adapter for the child GPUI application.

For live Wayland window capture on GPUI Kit 0.12, apply the GPUI Pre 0.3.15
backend patches from the [`wayland-render-image` branch][wayland-patches].
Use `gpui-storybook-test` for portable headless captures on Linux.

## Commands

From the GPUI Storybook workspace, with Fakeland and the native rendering
prerequisites available, run the story example as the child command after `--`:

```sh
GPUI_STORYBOOK_MCP_STDIO=1 \
gpui-storybook-launch -- cargo run -p gpui-storybook-example-story --features mcp
```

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
[wayland-patches]: https://github.com/stayhydated/gpui-storybook/blob/wayland-render-image/Cargo.toml
