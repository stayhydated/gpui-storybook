//! A synchronous client for application-owned Storybook hosts. Never retry a
//! dispatched operation, even when stdout closes before the response arrives.
use anyhow::{Context as _, Result, bail, ensure};
use base64::{Engine as _, engine::general_purpose::URL_SAFE_NO_PAD};
use clap::{Parser, Subcommand};
use serde_json::{Map, Value, json};
use std::{
    collections::HashSet,
    fs,
    io::{BufRead as _, BufReader, Write as _},
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    sync::mpsc,
    time::Duration,
};

#[derive(Parser)]
#[command(version, about = "Drive an MCP-enabled GPUI Storybook executable")]
struct Options {
    #[arg(long)]
    host: PathBuf,
    /// Use a native display instead of the portable headless renderer.
    #[arg(long)]
    native: bool,
    /// Write failure bundles and suite reports to this directory.
    #[arg(long)]
    artifacts: Option<PathBuf>,
    #[command(subcommand)]
    command: Operation,
}

#[derive(Subcommand)]
enum Operation {
    List,
    Docs {
        query: Option<String>,
        #[arg(long)]
        tag: Option<String>,
    },
    /// Resolve changed files through the current Cargo workspace graph.
    Affected {
        #[arg(required = true)]
        files: Vec<String>,
    },
    /// Run all tests or restrict to exact root keys.
    Test {
        keys: Vec<String>,
    },
    Run {
        story: String,
        scenario: String,
    },
    Inspect {
        story: String,
        #[arg(long)]
        keyboard: bool,
        #[arg(long)]
        strict: bool,
    },
    /// Record native inputs until Enter, writing JSON and a Rust expression.
    RecordInputs {
        story: String,
        output: PathBuf,
        #[arg(long, default_value = "recorded")]
        name: String,
    },
    Capture {
        story: String,
        path: PathBuf,
        #[arg(long, requires = "height")]
        width: Option<u32>,
        #[arg(long, requires = "width")]
        height: Option<u32>,
    },
    Record {
        story: String,
        scenario: String,
        path: PathBuf,
        #[arg(long, default_value_t = 120)]
        frames: u32,
        #[arg(long, default_value_t = 30)]
        fps: u32,
    },
    /// Replay a data-only JSON scenario from the input recorder.
    Replay {
        story: String,
        file: PathBuf,
    },
    Compare {
        expected: PathBuf,
        actual: PathBuf,
        #[arg(long)]
        diff: Option<PathBuf>,
        #[arg(long, default_value_t = 0)]
        tolerance: u8,
        #[arg(long, default_value_t = 0)]
        max_pixels: u64,
    },
    /// Capture each root and publish a Markdown/JSON visual review.
    Review {
        directory: PathBuf,
        #[arg(long)]
        baselines: Option<PathBuf>,
        #[arg(long, default_value_t = 0)]
        tolerance: u8,
        #[arg(long, default_value_t = 0)]
        max_pixels: u64,
        #[arg(long)]
        strict: bool,
    },
    /// Send a single tool request. The argument must be a JSON object.
    Call {
        tool: String,
        #[arg(default_value = "{}")]
        arguments: String,
    },
}

struct Session {
    process: Child,
    replies: mpsc::Receiver<String>,
    id: u64,
}

impl Drop for Session {
    fn drop(&mut self) {
        self.process.stdin.take();
        if !matches!(
            self.replies.recv_timeout(Duration::from_secs(3)),
            Err(mpsc::RecvTimeoutError::Disconnected)
        ) {
            let _ = self.process.kill();
        }
        let _ = self.process.wait();
    }
}

impl Session {
    fn open(options: &Options) -> Result<Self> {
        let mut process = Command::new(&options.host);
        if std::env::var_os("RUST_LOG").is_none() {
            process.env("RUST_LOG", "error");
        }
        for name in [
            "FRAME_CAPTURE_ROUTE",
            "FRAME_CAPTURE_PATH",
            "WGPU_CAPTURE_ROUTE",
            "WGPU_CAPTURE_PATH",
            "GPUI_KIT_DRIVER",
            "GPUI_STORYBOOK_PREVIEW",
            "GPUI_STORYBOOK_ARTIFACTS",
        ] {
            process.env_remove(name);
        }
        if let Some(path) = &options.artifacts {
            fs::create_dir_all(path)?;
            process.env("GPUI_STORYBOOK_ARTIFACTS", path);
        }
        let mut process = process
            .env("GPUI_STORYBOOK_MCP_STDIO", "1")
            .env("GPUI_STORYBOOK_MCP_ALLOW_INTERACTION", "1")
            .env(
                "GPUI_STORYBOOK_HEADLESS",
                if options.native || matches!(options.command, Operation::RecordInputs { .. }) {
                    "0"
                } else {
                    "1"
                },
            )
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .context("launch --host executable")?;
        let (tx, replies) = mpsc::channel();
        let output = process.stdout.take().unwrap();
        std::thread::spawn(move || {
            for line in BufReader::new(output).lines().map_while(Result::ok) {
                if tx.send(line).is_err() {
                    break;
                }
            }
        });
        let mut session = Session {
            process,
            replies,
            id: 0,
        };
        session.rpc("initialize",json!({"protocolVersion":"2026-07-28","capabilities":{},"clientInfo":{"name":"gpui-storybook-cli","version":env!("CARGO_PKG_VERSION")}}))?;
        writeln!(
            session.process.stdin.as_mut().unwrap(),
            "{}",
            json!({"jsonrpc":"2.0","method":"notifications/initialized","params":{}})
        )?;
        Ok(session)
    }
    fn rpc(&mut self, method: &str, params: Value) -> Result<Value> {
        self.id += 1;
        let input = self.process.stdin.as_mut().unwrap();
        writeln!(
            input,
            "{}",
            json!({"jsonrpc":"2.0","id":self.id,"method":method,"params":params})
        )?;
        input.flush()?;
        loop {
            let line = self
                .replies
                .recv_timeout(Duration::from_secs(if method == "initialize" {
                    35
                } else {
                    300
                }))
                .context("host disconnected or timed out; outcome unknown")?;
            let reply: Value = serde_json::from_str(&line).context("non-JSON host stdout")?;
            if reply["id"] != self.id {
                continue;
            }
            if let Some(error) = reply.get("error") {
                bail!("{error}");
            }
            let result = &reply["result"];
            if result["isError"] == true {
                bail!("{}", result["content"]);
            }
            return Ok(result.clone());
        }
    }
    fn call(&mut self, name: &str, args: Value) -> Result<Value> {
        let Value::Object(mut fields) = args else {
            bail!("expected object");
        };
        // Only typed commands use null to represent absent CLI options.
        fields.retain(|_, v| !v.is_null());
        self.call_raw(name, fields)
    }
    fn call_raw(&mut self, name: &str, args: Map<String, Value>) -> Result<Value> {
        let name = format!("storybook_{}", name.trim_start_matches("storybook_"));
        let result = self.rpc("tools/call", json!({"name":name,"arguments":args}))?;
        result
            .get("structuredContent")
            .cloned()
            .context("missing structured result")
    }
    fn select(&mut self, key: &str) -> Result<()> {
        self.call("open_story", json!({"story_key":key}))?;
        Ok(())
    }
    fn record_inputs(&mut self, story: &str, output: &Path, name: &str) -> Result<Value> {
        ensure!(
            output.extension().is_some_and(|s| s == "json"),
            "Specify a new .json recording file"
        );
        let rust = output.with_extension("rs");
        ensure!(
            !output.exists() && !rust.exists(),
            "Recording already exists"
        );
        self.select(story)?;
        self.call("inspect_story", json!({}))?;
        self.call(
            "workshop",
            json!({"request":{"action":"start_recording","name":name}}),
        )?;
        eprintln!("Interact with the canvas. Press Enter here to finish.");
        let mut line = String::new();
        ensure!(
            std::io::stdin().read_line(&mut line)? > 0,
            "Recorder stdin closed"
        );
        let result = self.call("workshop", json!({"request":{"action":"stop_recording"}}))?;
        let recording = &result["recording"];
        ensure!(
            recording["steps"].as_array().is_some_and(|v| !v.is_empty()),
            "No replayable actions recorded"
        );
        let code = result["rust"].as_str().context("No Rust export")?;
        fs::File::create_new(output)?.write_all(&serde_json::to_vec_pretty(recording)?)?;
        fs::File::create_new(&rust)?.write_all(code.as_bytes())?;
        Ok(result)
    }
    fn inspect(&mut self, story: &str, keyboard: bool, strict: bool) -> Result<Value> {
        self.select(story)?;
        let mut report = self.call("inspect_story", json!({}))?;
        if keyboard {
            self.call("workshop", json!({"request":{"action":"check_keyboard"}}))?;
            for _ in 0..150 {
                report = self.call("inspect_story", json!({}))?;
                if report["keyboard_checked"] == true {
                    break;
                }
            }
            ensure!(
                report["keyboard_checked"] == true,
                "Focus traversal did not complete"
            );
        }
        if strict {
            report["passed"] = json!(
                report["observation_enabled"] == true
                    && report["findings"].as_array().is_some_and(Vec::is_empty)
            );
        }
        Ok(report)
    }
    fn capture(
        &mut self,
        story: &str,
        path: &Path,
        width: Option<u32>,
        height: Option<u32>,
    ) -> Result<Value> {
        self.select(story)?;
        self.call(
            "capture_current_story",
            json!({"output_path":path,"width":width,"height":height}),
        )
    }
    fn review(
        &mut self,
        dir: &Path,
        baselines: Option<&Path>,
        tolerance: u8,
        max_pixels: u64,
    ) -> Result<Value> {
        fs::create_dir_all(dir)?;
        ensure!(
            dir.read_dir()?.next().is_none(),
            "Choose an empty report directory"
        );
        if let Some(baselines) = baselines
            && baselines.exists()
        {
            ensure!(
                baselines.canonicalize()? != dir.canonicalize()?,
                "Output overlaps reference"
            );
        }
        let stories = self.call("list_stories", json!({}))?;
        let mut rows = Vec::new();
        let mut markdown = String::from(
            "# GPUI visual review\n\n| Story | Result | Image | Diff |\n|---|---|---|---|\n",
        );
        for story in stories["stories"].as_array().context("missing stories")? {
            let key = story["key"].as_str().context("missing story key")?;
            let name = URL_SAFE_NO_PAD.encode(key);
            let actual = dir.join(format!("{name}.png"));
            let diff = dir.join(format!("{name}-diff.png"));
            let expected = baselines.map(|path| path.join(format!("{name}.png")));
            self.capture(key, &actual, Some(1200), Some(850))?;
            let mut status = "Captured";
            let mut metrics = Value::Null;
            let mut link = String::new();
            if let Some(path) = expected {
                if path.exists() {
                    ensure!(
                        !diff.exists(),
                        "choose a new output directory for diff images"
                    );
                    metrics=self.call("compare",json!({"actual_path":actual,"expected_path":path,"diff_path":diff,"tolerance":tolerance,"max_different_pixels":max_pixels}))?;
                    status = if metrics["passed"] == true {
                        "Match"
                    } else {
                        "Changed"
                    };
                    if diff.exists() {
                        link = format!("[diff]({name}-diff.png)");
                    }
                    fs::copy(&path, dir.join(format!("{name}-expected.png")))?;
                } else {
                    status = "Missing";
                }
            }
            let title = key.replace(['|', '\n', '\r', '`'], " ");
            markdown += &format!("| `{title}` | {status} | [image]({name}.png) | {link} |\n");
            rows.push(json!({"story_key":key,"status":status,"metrics":metrics}));
        }
        ensure!(!rows.is_empty(), "No enabled stories");
        fs::write(dir.join("review.md"), markdown)?;
        let report = json!({"passed":rows.iter().all(|row|row["status"]=="Match"),"stories":rows});
        fs::write(dir.join("review.json"), serde_json::to_vec_pretty(&report)?)?;
        Ok(report)
    }
}

fn check_suite_report(report: &Value, keys: &[String]) -> Result<()> {
    let results = report["results"]
        .as_array()
        .context("Missing suite results")?;
    ensure!(!results.is_empty(), "No scenarios ran");
    ensure!(
        report["failed"] == 0 && report["passed"] == results.len(),
        "Scenario suite failed or counts are inconsistent. See the test report"
    );

    let selected: HashSet<_> = keys.iter().map(String::as_str).collect();
    let mut seen = HashSet::new();
    for case in results {
        let story = case["story_key"]
            .as_str()
            .context("Missing or invalid story_key")?;
        let scenario = case["scenario_key"]
            .as_str()
            .context("Missing or invalid scenario_key")?;
        ensure!(
            selected.is_empty() || selected.contains(story),
            "Suite returned unselected story {story}"
        );
        ensure!(
            seen.insert((story, scenario)),
            "Duplicate result for {story}/{scenario}"
        );
        ensure!(
            case["duration_ms"].is_u64() && case["steps_dispatched"].is_u64(),
            "Expected unsigned duration_ms and steps_dispatched for {story}/{scenario}"
        );
        ensure!(
            case.get("error") == Some(&Value::Null),
            "Expected an explicit null error for {story}/{scenario}"
        );
    }
    Ok(())
}

impl Operation {
    fn check_report(&self, report: &Value) -> Result<()> {
        if let Self::Test { keys } = self {
            return check_suite_report(report, keys);
        }

        let strict = matches!(
            self,
            Self::Review { strict: true, .. }
                | Self::Compare { .. }
                | Self::Inspect { strict: true, .. }
        );
        ensure!(
            report["failed"].as_u64().unwrap_or(0) == 0 && (!strict || report["passed"] == true),
            "Check failed. See the report"
        );
        Ok(())
    }
}

fn main() -> Result<()> {
    let options = Options::parse();
    let mut session = Session::open(&options)?;
    let result = match &options.command {
        Operation::List => session.call("list_stories", json!({})),
        Operation::Docs { query, tag } => {
            session.call("read_docs", json!({"query": query, "tag": tag}))
        },
        Operation::Affected { files } => session.call("affected", json!({"changed_files": files})),
        Operation::Test { keys } => {
            let args = if keys.is_empty() {
                json!({})
            } else {
                json!({"story_keys": keys})
            };
            session.call("run_suite", args)
        },
        Operation::Run { story, scenario } => session.call(
            "run_scenario",
            json!({"story_key": story, "scenario_key": scenario}),
        ),
        Operation::Inspect {
            story,
            keyboard,
            strict,
        } => session.inspect(story, *keyboard, *strict),
        Operation::RecordInputs {
            story,
            output,
            name,
        } => session.record_inputs(story, output, name),
        Operation::Capture {
            story,
            path,
            width,
            height,
        } => session.capture(story, path, *width, *height),
        Operation::Record {
            story,
            scenario,
            path,
            frames,
            fps,
        } => session.call(
            "record_scenario",
            json!({
                "story_key": story, "scenario_key": scenario, "output_path": path,
                "frames": frames, "fps": fps,
            }),
        ),
        Operation::Compare {
            expected,
            actual,
            diff,
            tolerance,
            max_pixels,
        } => session.call(
            "compare",
            json!({
                "actual_path": actual, "expected_path": expected, "diff_path": diff,
                "tolerance": tolerance, "max_different_pixels": max_pixels,
            }),
        ),
        Operation::Review {
            directory,
            baselines,
            tolerance,
            max_pixels,
            ..
        } => session.review(directory, baselines.as_deref(), *tolerance, *max_pixels),
        Operation::Call { tool, arguments } => {
            session.call_raw(tool, serde_json::from_str(arguments)?)
        },
        Operation::Replay { story, file } => {
            let descriptor: Value = serde_json::from_slice(&fs::read(file)?)?;
            let steps = descriptor["steps"]
                .as_array()
                .context("missing scenario steps")?
                .iter()
                .map(|step| &step["step"])
                .collect::<Vec<_>>();
            session.call(
                "run_steps",
                json!({
                    "story_key": story, "steps": steps, "controls": descriptor["controls"],
                    "presentation": descriptor["presentation"], "postconditions": descriptor["postconditions"],
                }),
            )
        },
    }?;
    let bytes = serde_json::to_vec_pretty(&result)?;
    if let Some(dir) = options.artifacts {
        fs::write(dir.join("report.json"), &bytes)?;
    }
    println!("{}", String::from_utf8(bytes)?);
    options.command.check_report(&result)
}
