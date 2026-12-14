# gpui-storybook-preferences

`gpui-storybook-preferences` is the internal typed persistence and resolution
engine for GPUI Storybook preferences. It owns consumer-scoped documents, explicit
persistence modes, system detection, saved intent, effective presentation, and
diagnostics. Applications configure preferences through `StorybookOptions`
from the [`gpui-storybook` facade][facade].

Requires Rust 1.100 or newer.

`WorkspacePreferences` stores favorites, history, pane dimensions, the active
tab, named preview links and recent run summaries in the same serialized
preference record. Older documents default to an empty workspace.

See the [preference API source][api] for persistence modes, cancellation,
recovery, and saved-versus-resolved preference semantics.

[facade]: https://crates.io/crates/gpui-storybook
[api]: https://github.com/stayhydated/gpui-storybook/blob/master/crates/gpui-storybook-preferences/src/lib.rs
