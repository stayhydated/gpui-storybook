# Working in gpui-storybook

Start with `crates/gpui-storybook` for application-facing changes and
`just --list` for workspace commands. The executable examples show the two
registration styles: `examples/story` uses `#[story]` with `Story`, while
`examples/component` uses `#[derive(ComponentStory)]`. Use the pinned toolchain
in `rust-toolchain.toml` for local validation. The standalone duplicate-key
fixture tests the current facade and follows the workspace Rust minimum.
Only the WebAssembly gallery demo uses nightly, selected by
`cargo xtask build gpui-demo`.

## Where changes belong

| Surface | Audience and responsibility |
|---|---|
| `crates/gpui-storybook` | Application facade: initialization, discovery, filtering, and public re-exports |
| `crates/gpui-storybook-automation` | Target-neutral automation contracts, validation, and backend interface |
| `crates/gpui-storybook-automation-gpui` | Application-owned window attachment, interaction dispatch, and rendered regions |
| `crates/gpui-storybook-core` | Runtime integration: gallery, workbench, story containers, preferences UI, and automation |
| `crates/gpui-storybook-macros` | Public macro syntax and generated registrations, controls, and substory keys |
| `crates/gpui-storybook-toml` | Public configuration schema, loading, and filters |
| `crates/gpui-storybook-mcp` | Linux/macOS/Windows MCP tools, stdio serving, and capture launch helpers |
| `crates/gpui-storybook-cli` | Standalone desktop MCP client, visual reports and CI exit status |
| `crates/gpui-storybook-launch` | Standalone Linux command that owns the headless Fakeland lifecycle |
| `crates/gpui-storybook-test` | Public test integration: fresh story contexts, captures, matrices, baselines, and frame budgets |
| `crates/gpui-storybook-preferences` | Internal typed persistence, system detection, and preference resolution |
| `examples/story`, `examples/component` | Executable application examples and registration fixtures |
| `book/src` | Application user guide; navigate through `SUMMARY.md` |
| `skills/use-gpui-storybook` | Application integration guidance for coding agents |
| `web/src/lib.rs` | Public catalog and site routes |
| `xtask` | Book, LLM text, demo, and site build orchestration |

Keep API contracts in Rustdocs and implementation details beside the source,
tests, snapshots, or fixtures that establish them. The book and integration
skill serve application developers.

## Keep related surfaces aligned

Update the public descriptions that cover changed behavior: root and facade
READMEs, the affected crate README, matching book sections, examples, and the
integration skill's relevant reference. Update `web/src/lib.rs` when its catalog
copy describes that behavior.

Keep READMEs focused on purpose, usage, and relevant constraints. Use CI,
Codecov, book, and crates.io badges for their destinations; leave installation
instructions and book or API navigation to those linked surfaces.

- **Registration and controls:** keep macro Rustdocs,
  `crates/gpui-storybook-macros/src/tests.rs`, and its `src/snapshots/` aligned.
  Update both example styles when a shared registration concept changes.
- **Duplicate keys:** keep
  `crates/gpui-storybook/tests/duplicate_story_key.rs` aligned with
  `crates/gpui-storybook/tests/fixtures/duplicate-story-key`.
- **Configuration:** synchronize TOML field semantics and runtime selection with
  both example `storybook.toml` files. `disable_story` matches registered type
  names; display titles and route keys are separate identities.
- **Runtime behavior:** update the owning core Rustdocs and runtime tests.
- **Preference storage:** preserve serialization of admitted disk mutations and
  cache updates across caller cancellation. Keep repository Rustdocs and
  `crates/gpui-storybook-preferences/src/tests/cancellation.rs` aligned with this
  contract.
- **Automation and capture:** keep MCP schemas, core automation/capture
  contracts, examples, and the automation skill reference aligned.
- **Portable tests:** keep the test crate README, portable-testing and automation
  book sections, examples, and automation skill reference aligned when capture
  matrices, baseline policy, context setup, or frame budgets change.
  Pure property tests live in the test crate's `src/properties.rs` and
  `src/baseline/properties.rs`. Keep buffers and matrix products small, preserve
  valid unique axis labels while shrinking, and use independent decoding and
  known-delta metric oracles. Matrix cases sort by encoded ID; arbitrary
  baseline IDs and control digests do not promise universal injectivity.
- **Localization:** keep Rust locale code, core and example `i18n.toml` files,
  affected FTL catalogs, and locale setup instructions aligned when message keys
  or locale wiring change.

Set `MDBOOK_BUILD__CREATE_MISSING=false` when validating book changes so a
missing navigation target fails validation instead of creating a chapter.

Build publication artifacts through `cargo xtask`: the sources are `book/src`,
`web/src`, and `examples/story`. The generated book, LLM text, demo, and site
outputs are not independent editing surfaces.

## Validate capture backends

The `master` branch uses published GPUI packages. Keep the Zed fork patches
and Wayland startup-capture regression on `wayland-render-image`. On that
branch, `just wayland-capture-test` captures the button story at desktop,
tablet, mobile, and custom sizes on a private Wayland display. It decodes the
PNGs and verifies dimensions, rendered content, and exclusion of workbench
controls. It requires the branch's compositor and a working Wgpu adapter.

The `wayland-render-image` branch's root `[patch.crates-io]` pins
`gpui-pre-linux`, `gpui-pre-wgpu`, and `gpui-pre-platform` to one Zed fork
revision, compatible with the GPUI version pinned on that branch. Keep those revisions and the patch
example in `book/src/automation.md` aligned, and commit the updated `Cargo.lock`
when changing a pin. Consumer applications apply these patches in their own
workspace root for Wayland window capture; Cargo patches are not inherited from
dependencies. Portable runner capture uses the published headless renderers.

## Validate the changed surface

Choose the narrowest relevant check and report its result, including any
unexecuted or failed checks.

| Change | Validation |
|---|---|
| Markdown | `rumdl check` with the edited paths |
| Repository quality | `just quality` with the versioned CI tools installed and Docker available |
| Facade features | `bash scripts/check-features.sh <selection>` with `default`, `no-default`, `macros`, `inspector`, `performance`, `driver`, `capture`, `video`, or `mcp` |
| Publishable packages | `cargo publish --workspace --dry-run --locked` |
| Dependency policy | `cargo deny --workspace --locked --all-features check advisories sources` |
| Book or LLM text | `cargo xtask build book` and `cargo xtask build llms-txt` |
| Macro expansion | `cargo test -p gpui-storybook-macros --locked` |
| Preference storage or resolution | `cargo test -p gpui-storybook-preferences --locked` |
| Portable runner | `cargo test -p gpui-storybook-test --all-features --locked` |
| Public Rust API docs | `cargo doc --workspace --all-features --no-deps --locked` on Linux |
| GPUI demo | `cargo xtask build gpui-demo` |
| Catalog | `cargo xtask build web` |

`just fmt` formats Rust, TOML, and Markdown. `just check` excludes the two
example packages; `just clippy` and `just test` include them. `just web-build`
assembles all publication artifacts.

CI tests all features on Linux, macOS, and Windows. The macOS and Windows
jobs exclude the Linux-only launcher.
Use the matching platform scope when reproducing those jobs.

The dependency policy checks unmaintained advisories for immediate normal,
development, and build dependencies of workspace members. Vulnerability,
yanked-package, and source checks still cover the full dependency graph.

Workflow Actions use verified version tags. The local quality recipe and CI
both use `rhysd/actionlint:1.7.12`, including ShellCheck and pyflakes.
