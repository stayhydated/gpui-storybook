# gpui-storybook-launch

[![crates.io: gpui-storybook-launch][crate-badge]][crate]

`gpui-storybook-launch` runs a child command inside a private headless Sway
session on Linux, supplying the compositor-driven frame callbacks required by
GPUI Storybook MCP and startup capture without using the physical display.

Requires Rust 1.100 or newer, Linux, Sway on `PATH`, and a working Wgpu adapter
for the child GPUI application.

For live Wayland window capture on GPUI Kit 0.12, apply the GPUI Pre 0.3.15
backend patches from the [`wayland-render-image` branch][wayland-patches].
Use `gpui-storybook-test` for portable headless captures on Linux.

## Commands

From the GPUI Storybook workspace, with Sway and the native rendering
prerequisites available, run the story example as the child command after `--`:

```sh
GPUI_STORYBOOK_MCP_STDIO=1 \
gpui-storybook-launch -- cargo run -p gpui-storybook-example-story --features mcp
```

The launcher uses `sway` from `PATH` by default. `GPUI_STORYBOOK_SWAY` and the
`--sway` option select a different executable. It inherits the child's standard
streams, returns its exit status, and stops the private compositor when the
child exits. Startup errors include available Sway diagnostics.

[crate-badge]: https://img.shields.io/crates/v/gpui-storybook-launch.svg?label=gpui-storybook-launch
[crate]: https://crates.io/crates/gpui-storybook-launch
[wayland-patches]: https://github.com/stayhydated/gpui-storybook/blob/wayland-render-image/Cargo.toml
