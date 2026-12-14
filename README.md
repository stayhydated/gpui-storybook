# Wayland snapshot support for GPUI 0.3.0

This patch branch is for the Storybook Wayland application, not for publication.
The upstream Linux Wayland window inherits the platform's unavailable
`render_to_image` default. Rendering a live window with a second headless
renderer would assign its scene's texture IDs to a different atlas. Instead,
the patched window renders into a readable texture on its own renderer. The
native and headless paths use the same checked buffer sizing, padded-row
copy, timeout and BGRA conversion. Only `test-support` enables window snapshots.

## Provenance

The base is the two published crates from Zed Industries'
[GPUI v0.3.0](https://github.com/zed-industries/gpui/tree/531fd5df2f7fb9c6f8406f885c5254dfa5755ba9)
under Apache-2.0; see each package's `LICENSE-APACHE`. Both archives identify that
commit in `.cargo_vcs_info.json`. The initial import retains the normalized
manifests, source, renderer benchmark and license files. It omits the crates'
standalone lockfiles and pre-normalization manifests. The follow-up changes
the two manifests and the Wayland window and Wgpu renderer source files.

| Crate archive | SHA-256 |
| --- | --- |
| gpui_platform_linux-0.3.0.crate | `661f1ddbc3dd778f083f4bdffc931dfc13ad02c6d4c1b6b434c4b85dbcf12f51` |
| gpui_renderer_wgpu-0.3.0.crate | `4e18c61ed6fc8c58788a14d847138a601f80e35298c7a51c03e5063624ab1a60` |

Apply both patches at the same revision in the application's workspace root.
Enable `gpui_platform_linux/test-support` for Linux capture builds; GPUI
platform 0.3.0 does not forward that feature. Leave `gpui` and `gpui_platform`
on registry 0.3.0 to preserve type identity with GPUI Kit 1.0. Keep both
packages on this exact GPUI version. Rebase to the matching published sources
on an API migration and run the Storybook Wayland four-size capture test.
Retire these patches once the published Wayland implementation supports the
same window readback contract.
