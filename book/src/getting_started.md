# Getting started

This guide adds a gallery-style Storybook binary to an existing GPUI workspace.
When setup is complete, running the package opens a window containing every
linked and enabled story plus the resizable workbench.

## Prerequisites

You need:

- an existing GPUI application or workspace;
- a desktop application entry point using `gpui_storybook::run_storybook`;
- embedded Fluent resources and a typed language enum;
- compatible versions of GPUI Kit and the Fluent integration crates.

For the Git checkout and native driver, use Rust 1.100, standalone GPUI 0.3.0,
iso-types 0.3, and the es-fluent 0.23 family. Match the Git revision below
in every dependency that exchanges GPUI types. The published Kit 0.13.0
predates the driver and uses a different GPUI backend.

```toml
[workspace.dependencies]
gpui-kit = { git = "https://github.com/longbridge/gpui-kit", rev = "5b27044858b2c29dfc3dfaccd119e474b8625738" }

```

## Add the Storybook package dependencies

Add `gpui-storybook` and the locale integration used by your application. In a
workspace that centralizes dependency versions, the relevant package entries
look like this:

```toml
[dependencies]
es-fluent.workspace = true
es-fluent-manager-embedded.workspace = true
gpui-kit.workspace = true
gpui-storybook.workspace = true
iso-types.workspace = true
rust-embed.workspace = true
tracing.workspace = true

[build-dependencies]
es-fluent-build.workspace = true
```

Use explicit versions or Git revisions instead when the application does not
inherit workspace dependencies. Keep all GPUI-related crates on compatible
versions.

Forward the opt-in Inspector feature from the Storybook binary when that
development surface is useful:

```toml
[features]
inspector = ["gpui-storybook/inspector"]
```

Launch that package with `--features inspector` to add the GPUI Inspector button
and Storybook story-root metadata to GPUI Component's Inspector. The Inspect
workbench tab remains available without this feature.

Forward GPUI profiler instrumentation when the Storybook binary should expose
the Perf workbench tab:

```toml
[features]
performance = ["gpui-storybook/performance"]
```

Launch with `--features performance` to inspect frame and input-latency
percentiles and control GPUI's debug frame overlay.

## Wire the locale adapter

Track locale assets from the Storybook package's `build.rs`:

```rust
fn main() {
    es_fluent_build::track_i18n_assets();
}
```

Define the embedded module and language enum in library-reachable code. For a
package named `my-app-storybook`, `src/i18n.rs` can contain:

```rust
use iso_types::iso_locale;

es_fluent_manager_embedded::define_i18n_module!();

#[iso_locale]
pub enum Languages {}

pub fn apply_locale(
    language: Languages,
    cx: &mut gpui_kit::App,
) -> Result<(), es_fluent_manager_embedded::EmbeddedInitError> {
    let _linked_module = &MY_APP_STORYBOOK_I18N_MODULE;
    gpui_storybook::install_embedded_locale(language, cx)
}
```

Enable the `locales` and `fluent` features on `iso-types`. The macro reads the
locale folders and fallback from the package configuration. For a picker with
application-owned labels, use `#[iso_locale(custom)]` and define each canonical
locale tag as a message in the package's Fluent resources. The examples use
this mode to keep the names in their native languages.

The generated private static uses the Cargo package name converted to upper
snake case, followed by `_I18N_MODULE`. Reference it in the same module before
calling `install_embedded_locale` so the consumer's resources remain linked.

Expose the locale module and the modules containing story registrations from
the package library:

```rust
pub mod i18n;
pub mod stories;
```

## Initialize before opening a window

Create one stable `ConsumerId` for the Storybook binary. Call `init`, await
the returned readiness task, and then construct the Storybook window:

```rust
use gpui_storybook::{ConsumerId, StorybookOptions, StorybookWindow};
use my_app_storybook::i18n::{self, Languages};

fn main() {
    gpui_storybook::run_storybook(|cx| {
        let options = StorybookOptions::new(
            ConsumerId::new("my-app-storybook").expect("valid consumer id"),
            Languages::default(),
            i18n::apply_locale,
        );
        let readiness =
            gpui_storybook::init(cx, options).expect("valid Storybook configuration");

        cx.spawn(async move |cx| {
            let ready = readiness.await;
            if !ready.diagnostics.is_empty() {
                tracing::warn!(
                    diagnostics = ?ready.diagnostics,
                    "Storybook initialized with preference diagnostics"
                );
            }

            cx.update(|cx| {
                gpui_storybook::create_storybook_window(
                    env!("CARGO_PKG_NAME"),
                    |window, cx| {
                        let stories = gpui_storybook::generate_stories(window, cx);
                        StorybookWindow::new(stories)
                    },
                    cx,
                );
            });
        })
        .detach();
    });
}
```

Awaiting readiness prevents the first frame from briefly using default
appearance or language values before saved preferences load. Handle
`StorybookInitError` instead of using `expect` in an application that needs
graceful startup recovery.

## Run the binary

Run the package that owns the entry point:

```bash
cargo run -p my-app-storybook
```

The `mcp` feature supports Linux, macOS and Windows. Linux stdio and startup
PNG sessions use an offscreen gallery. Windows and macOS use native windows
unless you select `GPUI_STORYBOOK_HEADLESS=1`. The
[automation guide](automation.md) covers the platform launch commands.

The window should list every linked story allowed by the active
`storybook.toml`. Continue with [Write stories](stories.md) if the gallery is
empty, then [Use the workbench](workbench.md) to add live controls.

## Troubleshooting startup

| Symptom | Action |
|---|---|
| The first frame uses the wrong theme or language | Create the first window only after the readiness task completes |
| No stories appear | Ensure the binary references the library containing the registrations, then check `allow` and `disable_story` |
| `init` returns a configuration error | Fix the active `storybook.toml`, language set, consumer ID, or persistence/path combination named by the error |
| Consumer text is not localized | Confirm `build.rs` tracks i18n assets and the generated embedded-module static is referenced in the locale adapter |
