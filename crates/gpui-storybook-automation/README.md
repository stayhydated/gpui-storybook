# gpui-storybook-automation

`gpui-storybook-automation` supplies target-neutral controls, presentation,
scenarios, interaction requests, snapshots, validation, and the asynchronous
`AutomationBackend` interface for automation hosts.

Requires Rust 1.101 or newer.

Hosts own their existing application runtime, thread dispatch, frame readiness,
and exclusive operation lifetime. Capability discovery controls MCP tool
exposure and rejects unsupported batches before dispatch. Clients preserve
partial-progress errors and never replay submitted mutations. `WaitForValue`
steps gate later input on an exact rendered semantic value or JSON Pointer,
using a bounded frame limit. Final postconditions verify the completed flow.
Hosts can advertise `PointerDrag` with `Pointer` and `ScenarioRecording` with
`FreshScenarios`. Numbered capture counts ready frames from one.
`Documentation`, `StoryInspection` and `ScenarioSuite` expose independent
catalog, rendered-widget and batch-test contracts. Check the suite's `failed`
count even when the backend completed successfully.
`Workshop` supports input recording, debugging and cursor-based updates.
`compare_pixels` returns RGBA difference metrics and a highlight map.

The gallery backend lives in `gpui-storybook-core`; desktop clients serve
it through `gpui-storybook-mcp`.
