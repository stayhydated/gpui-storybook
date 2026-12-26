# GPUI Storybook automation for GPUI

Attach automation to an application's existing GPUI root and window through
`GpuiHostAttachment`. Implement `EmbeddedRoot` for route selection, public
revision, readiness, controls, actions, presentation, and fresh fixtures.
Register compact `EmbeddedRoute` metadata and advertise supported capabilities.

Requires Rust 1.101 or newer and GPUI 0.3.0.

Rendered regions, semantic targets, and public values use the application's
live state. Each window owns its registry; a new root frame clears stale route
metadata. Invalidate window regions before replacing a surface.
`rendered_sections` lists section keys from the last root prepaint. Interactive
hosts can install a `StepHook` on a prepared interaction. Each pause transfers
one continuation holding the operation lease; step, continue or stop it once.
`on_step` reports each step just before dispatch, independently of pauses.
With `driver`, matching Kit IDs and bounds enrich explicit targets with
observed state. Hidden or disabled matches reject clicks. The `PointerDrag`
capability enables Kit's primary-button drag between validated route points.

`AttachedInteraction` validates the entire batch before dispatch. Keystrokes
send both press and release events so native controls finish their activation.
`WaitForValue` steps refresh frames until their exact semantic condition matches,
retain the host lease, and revalidate the host on each frame. Their observations
include the matching value and frames waited. Timeout stops subsequent input.
Application authentication, fixtures, permissions, and action argument validation
remain with the application.

Enable `capture` for image capture through the host renderer. Capture providers
and the region registry support custom hosts using the same instrumentation.
