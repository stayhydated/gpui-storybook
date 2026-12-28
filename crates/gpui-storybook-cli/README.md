# gpui-storybook-cli

`gpui-storybook` launches an MCP-enabled desktop executable and prints JSON.
It uses an isolated headless session unless you pass `--native`. The host owns
its stories, renderer and assets. Each invocation launches one process.

Requires Rust 1.101 or newer to build.

Install from this checkout with `cargo install --locked --path crates/gpui-storybook-cli`.
Run a matching Storybook host built with its `mcp` feature.

```sh
host=target/debug/gpui-storybook-example-story
gpui-storybook --host "$host" list
gpui-storybook --host "$host" docs Button --tag controls
gpui-storybook --host "$host" affected crates/gpui-storybook/src/lib.rs
gpui-storybook --host "$host" --artifacts target/results test
gpui-storybook --host "$host" review target/review --baselines baselines/linux
```

Use `test [KEY...]` for fresh scenarios, `run KEY SCENARIO` for one test,
`inspect KEY --keyboard` to trace focus, and `capture KEY FILE.png` for a
story image. `record KEY SCENARIO FILE.mp4` requires video support and ffmpeg.
`record-inputs KEY FILE.json` opens a native window and writes a JSON scenario
and Rust expression when you press Enter in the terminal. `replay KEY FILE.json`
runs those inputs. `call TOOL JSON` accepts one raw tool request.

Use `test [KEY...]` in CI. It exits unsuccessfully for an empty suite, a
failed scenario, or an inconsistent report. Each result must identify a
unique story and scenario pair, include unsigned `duration_ms` and
`steps_dispatched`, and set `error` to `null` for success. When you specify
root keys, every returned story must be in that selection.

The raw `call run_suite` command fails on tool errors or a positive integer
`failed` count. It skips the suite, selection, and individual result checks.

`compare EXPECTED ACTUAL --diff NEW.png` exits unsuccessfully on differences
outside `--tolerance` and `--max-pixels`. `review` requires an empty output
directory. Missing and different images are reported; `--strict` makes them
fail the command. `inspect --strict` fails on reported findings or missing Kit
observation.
