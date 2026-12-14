//! Resolve reverse dependencies from Cargo package IDs, not path substrings.
use super::*;
use crate::StoryDocumentation;
use std::{collections::BTreeSet, path::Path, process::Command};

#[derive(Clone, Debug, component_shape_mcp::McpToolInput)]
pub(super) struct AffectedInput {
    /// File paths relative to the Cargo workspace, for example `git diff --name-only`.
    pub changed_files: Vec<String>,
}

pub(super) fn affected(
    docs: Vec<StoryDocumentation>,
    files: Vec<String>,
) -> Result<DocsOutput, String> {
    let mut cmd = Command::new("cargo");
    cmd.args([
        "metadata",
        "--locked",
        "--offline",
        "--format-version",
        "1",
        "--all-features",
    ]);
    if let Ok(version) = Command::new("rustc").arg("-vV").output()
        && let Some(host) = String::from_utf8_lossy(&version.stdout)
            .lines()
            .find_map(|line| line.strip_prefix("host: "))
    {
        cmd.args(["--filter-platform", host]);
    }
    let result = cmd.output().map_err(|e| e.to_string())?;
    if !result.status.success() {
        return Err(String::from_utf8_lossy(&result.stderr).into_owned());
    }
    let metadata: Value = serde_json::from_slice(&result.stdout).map_err(|e| e.to_string())?;
    resolve(docs, files, &metadata)
}

fn resolve(
    mut docs: Vec<StoryDocumentation>,
    files: Vec<String>,
    metadata: &Value,
) -> Result<DocsOutput, String> {
    let root = Path::new(
        metadata["workspace_root"]
            .as_str()
            .ok_or("Missing workspace root")?,
    );
    let mut packages = Vec::new();
    for p in metadata["packages"]
        .as_array()
        .ok_or("Missing Cargo packages")?
    {
        if !p["source"].is_null() {
            continue;
        }
        let manifest = Path::new(p["manifest_path"].as_str().ok_or("Missing manifest")?);
        if let Some(dir) = manifest.parent() {
            packages.push((
                dir,
                p["id"].as_str().ok_or("Missing ID")?,
                p["name"].as_str().ok_or("Missing name")?,
            ));
        }
    }
    packages.sort_by_key(|(dir, _, _)| std::cmp::Reverse(dir.components().count()));
    let normalize = |s: &str| s.replace('\\', "/").trim_start_matches("./").to_owned();
    let files = files.iter().map(|s| normalize(s)).collect::<BTreeSet<_>>();
    if files.iter().any(|path| {
        matches!(
            path.as_str(),
            "Cargo.toml" | "Cargo.lock" | ".cargo/config.toml"
        )
    }) {
        return Ok(DocsOutput { stories: docs });
    }
    let mut affected = BTreeSet::new();
    for file in &files {
        let path = root.join(file);
        if let Some((_, id, _)) = packages.iter().find(|(dir, _, _)| path.starts_with(dir)) {
            affected.insert(*id);
        }
    }
    let nodes = metadata["resolve"]["nodes"]
        .as_array()
        .ok_or("Missing dependency graph")?;
    loop {
        let before = affected.len();
        for node in nodes {
            if node["dependencies"].as_array().is_some_and(|deps| {
                deps.iter()
                    .filter_map(Value::as_str)
                    .any(|id| affected.contains(id))
            }) {
                affected.insert(node["id"].as_str().ok_or("Missing graph ID")?);
            }
        }
        if before == affected.len() {
            break;
        }
    }
    docs.retain(|doc| {
        packages
            .iter()
            .any(|(_, id, name)| *name == doc.story.crate_name && affected.contains(id))
            || std::iter::once(&doc.story.source_file)
                .chain(&doc.dependencies)
                .any(|p| files.contains(&normalize(p)))
    });
    Ok(DocsOutput { stories: docs })
}
