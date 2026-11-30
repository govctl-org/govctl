//! Field merge for governed TOML and regeneration of rendered docs.
//!
//! Implements [[RFC-0002:C-MERGE-DRIVER]].

use crate::config::Config;
use crate::diagnostic::{Diagnostic, DiagnosticCode, DiagnosticResult, Diagnostics};
use crate::render::expand_inline_refs;
use crate::ui;
use std::path::{Path, PathBuf};
use std::process::Command;

const GOVERNED_TOML_ATTRIBUTE: &str = "gov/**/*.toml merge=govctl";
const OBSOLETE_ATTRIBUTES: &[&str] = &["docs/**/*.md merge=govctl"];

pub fn install(config: &Config, op: crate::write::WriteOp) -> DiagnosticResult<Diagnostics> {
    let root = git_root(config)?;
    let attributes = root.join(".gitattributes");
    let text = match std::fs::read_to_string(&attributes) {
        Ok(text) => text,
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => String::new(),
        Err(err) => {
            return Err(Diagnostic::io_error(
                "read .gitattributes",
                err,
                attributes.display().to_string(),
            ));
        }
    };
    let required = attribute_lines(config);
    let samples = attribute_samples(config);
    let (mut text, changed) = normalize_attributes(&text, &required);
    let exe = std::env::current_exe()
        .map_err(|err| Diagnostic::io_error("locate govctl", err, "merge-driver install"))?;
    let driver = format!("{} merge-driver merge %O %A %B %P", quote_exe(&exe));
    // [[RFC-0002:C-MERGE-DRIVER]]: a second install leaves an existing driver command in place.
    let driver_registered = git_stdout(
        &root,
        &["config", "--local", "--get", "merge.govctl.driver"],
    )
    .is_some();
    if op.is_preview() {
        ui::info("Dry run: would register the govctl merge driver");
        return Ok(vec![]);
    }
    // Publish the driver command before .gitattributes selects it. A name-only
    // entry makes Git abort when it tries to run the driver.
    if !driver_registered {
        git_config(&root, "merge.govctl.driver", &driver)?;
        git_config(&root, "merge.govctl.name", "govctl field merge")?;
    }
    if changed {
        write_attributes(&attributes, &text)?;
    }
    if !attributes_are_effective(&root, &samples) {
        // A later `merge=` rule overrides an earlier one. Putting the govctl
        // lines last makes the registration take effect.
        text = promote_attributes(&text, &required);
        write_attributes(&attributes, &text)?;
    }
    if let Some(sample) = ineffective_sample(&root, &samples) {
        return Err(Diagnostic::new(
            DiagnosticCode::E0822UnsupportedOperation,
            format!(
                ".gitattributes still overrides the govctl merge driver for {sample}. Remove the later merge rule that matches it."
            ),
            attributes.display().to_string(),
        ));
    }
    ui::info("Registered the govctl merge driver");
    Ok(vec![])
}

fn docs_output_rel(config: &Config) -> String {
    let output = &config.paths.docs_output;
    let relative = output
        .strip_prefix(config.project_root())
        .unwrap_or(output.as_path());
    let mut text = relative.to_string_lossy().replace('\\', "/");
    while text.ends_with('/') {
        text.pop();
    }
    if text.is_empty() {
        "docs".to_string()
    } else {
        text
    }
}

fn attribute_lines(config: &Config) -> Vec<String> {
    let docs = docs_output_rel(config);
    vec![
        GOVERNED_TOML_ATTRIBUTE.to_string(),
        format!("{docs}/rfc/**/*.md merge=govctl"),
        format!("{docs}/adr/**/*.md merge=govctl"),
        format!("{docs}/work/**/*.md merge=govctl"),
    ]
}

fn attribute_samples(config: &Config) -> Vec<String> {
    let docs = docs_output_rel(config);
    vec![
        "gov/adr/ADR-0001.toml".to_string(),
        format!("{docs}/rfc/RFC-0001.md"),
        format!("{docs}/adr/ADR-0001.md"),
        format!("{docs}/work/WI-2026-01-01-001.md"),
    ]
}

fn normalize_attributes(text: &str, required: &[String]) -> (String, bool) {
    let mut lines: Vec<String> = Vec::new();
    let mut changed = false;
    for line in text.lines() {
        let trimmed = line.trim();
        if OBSOLETE_ATTRIBUTES.contains(&trimmed) || is_stale_projection_rule(trimmed, required) {
            changed = true;
            continue;
        }
        lines.push(line.to_string());
    }
    for rule in required {
        if !lines.iter().any(|line| line.trim() == rule) {
            lines.push(rule.clone());
            changed = true;
        }
    }
    (join_attribute_lines(&lines), changed)
}

fn is_stale_projection_rule(line: &str, required: &[String]) -> bool {
    line.ends_with(" merge=govctl")
        && line.contains(".md")
        && !required.iter().any(|rule| rule == line)
}

fn promote_attributes(text: &str, required: &[String]) -> String {
    let mut lines: Vec<String> = text
        .lines()
        .filter(|line| {
            let trimmed = line.trim();
            !required.iter().any(|rule| rule == trimmed)
                && !OBSOLETE_ATTRIBUTES.contains(&trimmed)
                && !is_stale_projection_rule(trimmed, required)
        })
        .map(str::to_string)
        .collect();
    lines.extend(required.iter().cloned());
    join_attribute_lines(&lines)
}

fn join_attribute_lines(lines: &[String]) -> String {
    if lines.is_empty() {
        return String::new();
    }
    let mut text = lines.join("\n");
    text.push('\n');
    text
}

fn write_attributes(path: &Path, text: &str) -> DiagnosticResult<()> {
    std::fs::write(path, text).map_err(|err| {
        Diagnostic::io_error("write .gitattributes", err, path.display().to_string())
    })
}

fn attributes_are_effective(root: &Path, samples: &[String]) -> bool {
    ineffective_sample(root, samples).is_none()
}

fn ineffective_sample(root: &Path, samples: &[String]) -> Option<String> {
    samples.iter().find_map(|sample| {
        let value = merge_attribute(root, sample)?;
        (value != "govctl").then(|| sample.clone())
    })
}

fn merge_attribute(root: &Path, path: &str) -> Option<String> {
    let output = git_stdout(root, &["check-attr", "merge", "--", path])?;
    let value = output.lines().next()?.rsplit(':').next()?.trim();
    Some(value.to_string())
}

pub fn merge(
    config: &Config,
    ancestor: &Path,
    current: &Path,
    other: &Path,
    path: &str,
    op: crate::write::WriteOp,
) -> DiagnosticResult<Diagnostics> {
    if is_docs_markdown(config, path) {
        let rendered = render_docs_projection(config, path)?;
        return write_merge_result(current, &rendered, op);
    }
    if is_gov_toml(path) {
        return merge_gov_toml(ancestor, current, other, path, op);
    }
    Err(Diagnostic::new(
        DiagnosticCode::E0822UnsupportedOperation,
        format!("merge-driver does not handle {path}"),
        path,
    ))
}

fn merge_gov_toml(
    ancestor: &Path,
    current: &Path,
    other: &Path,
    path: &str,
    op: crate::write::WriteOp,
) -> DiagnosticResult<Diagnostics> {
    let ancestor_text = read_side(ancestor, path)?;
    let current_text = read_side(current, path)?;
    let other_text = read_side(other, path)?;
    let merged =
        merge_toml_text(&ancestor_text, &current_text, &other_text).map_err(|message| {
            Diagnostic::new(
                DiagnosticCode::E0604FieldMergeConflict,
                message,
                path.to_string(),
            )
        })?;
    if merged.conflicts {
        if !op.is_preview() {
            std::fs::write(current, &merged.text).map_err(|err| {
                Diagnostic::io_error("write merged file", err, current.display().to_string())
            })?;
        }
        return Err(Diagnostic::new(
            DiagnosticCode::E0604FieldMergeConflict,
            format!("Field merge conflict in {path}"),
            path,
        ));
    }
    write_merge_result(current, &merged.text, op)
}

fn write_merge_result(
    path: &Path,
    text: &str,
    op: crate::write::WriteOp,
) -> DiagnosticResult<Diagnostics> {
    if op.is_preview() {
        ui::info(format!(
            "Dry run: would write the merge result to {}",
            path.display()
        ));
        return Ok(vec![]);
    }
    std::fs::write(path, text).map_err(|err| {
        Diagnostic::io_error("write merged file", err, path.display().to_string())
    })?;
    Ok(vec![])
}

fn render_docs_projection(config: &Config, path: &str) -> DiagnosticResult<String> {
    let file_name = Path::new(path)
        .file_stem()
        .and_then(|stem| stem.to_str())
        .ok_or_else(|| {
            Diagnostic::new(
                DiagnosticCode::E0604FieldMergeConflict,
                format!("Cannot identify the source artifact for {path}"),
                path,
            )
        })?;
    let root = config.project_root();
    let docs = docs_output_rel(config);
    let raw = if path_has(path, &format!("{docs}/rfc/")) {
        render_staged_rfc(config, root, &format!("gov/rfc/{file_name}"))?
    } else if path_has(path, &format!("{docs}/adr/")) {
        let rel = merged_artifact_path(root, "gov/adr", file_name, path)?;
        render_staged_file(root, &rel, |staged| {
            let adr = crate::parse::load_adr(config, staged)?;
            crate::render::render_adr_with_projection(
                &adr,
                crate::render::RenderProjection::Archive,
            )
        })?
    } else if path_has(path, &format!("{docs}/work/")) {
        let rel = merged_artifact_path(root, "gov/work", file_name, path)?;
        render_staged_file(root, &rel, |staged| {
            let item = crate::parse::load_work_item(config, staged)?;
            crate::render::render_work_item(&item)
        })?
    } else {
        return Err(missing_source(path));
    };
    let expanded = expand_inline_refs(&raw, &config.source_scan.pattern);
    Ok(format!("{}\n", expanded.trim_end()))
}

fn path_has(path: &str, needle: &str) -> bool {
    path.replace('\\', "/").contains(needle)
}

/// Render from a copy under the RFC directory. Clause loading requires that
/// path, and the copy keeps the merge from writing over the checkout.
fn render_staged_rfc(config: &Config, root: &Path, prefix: &str) -> DiagnosticResult<String> {
    let rfc_dir = config.rfc_dir();
    if !rfc_dir.is_dir() {
        return Err(missing_source(prefix));
    }
    let stage = tempfile::Builder::new()
        .prefix(".govctl-merge-")
        .tempdir_in(&rfc_dir)
        .map_err(|err| Diagnostic::io_error("create merge stage", err, prefix.to_string()))?;
    stage_tree(root, stage.path(), prefix)?;
    let rfc =
        crate::load::load_rfc(config, &stage.path().join("rfc.toml")).map_err(Diagnostic::from)?;
    crate::render::render_rfc_with_projection(&rfc, crate::render::RenderProjection::Archive, None)
}

fn render_staged_file(
    root: &Path,
    rel: &str,
    render: impl FnOnce(&Path) -> DiagnosticResult<String>,
) -> DiagnosticResult<String> {
    let text = merged_file_text(root, rel)?;
    let staged = tempfile::Builder::new()
        .prefix(".govctl-merge-")
        .suffix(".toml")
        .tempfile()
        .map_err(|err| Diagnostic::io_error("create merge stage", err, rel.to_string()))?;
    std::fs::write(staged.path(), text)
        .map_err(|err| Diagnostic::io_error("write merge stage", err, rel.to_string()))?;
    render(staged.path())
}

fn stage_tree(root: &Path, stage: &Path, prefix: &str) -> DiagnosticResult<()> {
    let paths = source_paths(root, prefix);
    if paths.is_empty() {
        return Err(missing_source(prefix));
    }
    let mut wrote = false;
    for rel in paths {
        let Some(relative) = rel.strip_prefix(prefix) else {
            continue;
        };
        let relative = relative.trim_start_matches('/');
        if relative.is_empty() {
            continue;
        }
        let text = merged_file_text(root, &rel)?;
        if text.trim().is_empty() {
            continue;
        }
        let dest = stage.join(relative);
        if let Some(parent) = dest.parent() {
            std::fs::create_dir_all(parent)
                .map_err(|err| Diagnostic::io_error("create merge stage", err, rel.clone()))?;
        }
        std::fs::write(&dest, text)
            .map_err(|err| Diagnostic::io_error("write merge stage", err, rel))?;
        wrote = true;
    }
    if wrote {
        Ok(())
    } else {
        Err(missing_source(prefix))
    }
}

fn collect_worktree_files(root: &Path, dir: &Path, paths: &mut Vec<String>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            collect_worktree_files(root, &path, paths);
        } else if let Ok(rel) = path.strip_prefix(root) {
            paths.push(rel.to_string_lossy().replace('\\', "/"));
        }
    }
}

fn merged_artifact_path(
    root: &Path,
    directory: &str,
    id: &str,
    label: &str,
) -> DiagnosticResult<String> {
    let mut fallback = None;
    for rel in source_paths(root, directory) {
        match stored_ids(root, &rel) {
            Some(ids) if ids.iter().any(|found| found == id) => return Ok(rel),
            Some(_) => {}
            None if rel.ends_with(&format!("/{id}.toml")) => fallback = Some(rel),
            None => {}
        }
    }
    fallback.ok_or_else(|| missing_source(label))
}

fn stored_ids(root: &Path, rel: &str) -> Option<Vec<String>> {
    let ids: Vec<String> = side_blobs(root, rel)
        .iter()
        .filter_map(|text| artifact_id(text))
        .collect();
    if ids.is_empty() { None } else { Some(ids) }
}

fn side_blobs(root: &Path, rel: &str) -> Vec<String> {
    let commits = tip_commits(root);
    if !commits.is_empty() {
        let texts: Vec<String> = commits
            .iter()
            .filter_map(|commit| git_stdout(root, &["show", &format!("{commit}:{rel}")]))
            .filter(|text| !text.trim().is_empty())
            .collect();
        if !texts.is_empty() {
            return texts;
        }
    }
    if let Some(text) = stage_text(root, rel, 2).or_else(|| stage_text(root, rel, 3)) {
        return vec![text];
    }
    if let Some(text) = stage_text(root, rel, 0) {
        return vec![text];
    }
    std::fs::read_to_string(root.join(rel))
        .ok()
        .into_iter()
        .collect()
}

fn artifact_id(text: &str) -> Option<String> {
    let value: toml::Value = toml::from_str(text).ok()?;
    value.get("govctl")?.get("id")?.as_str().map(str::to_string)
}

fn source_paths(root: &Path, prefix: &str) -> Vec<String> {
    let mut paths = Vec::new();
    if let Some(listed) = git_stdout(root, &["ls-files", "-z", "--full-name", "--", prefix]) {
        push_nul_paths(&mut paths, &listed);
    }
    if let Some(unmerged) = git_stdout(root, &["ls-files", "-u", "-z", "--full-name", "--", prefix])
    {
        push_unmerged_paths(&mut paths, &unmerged);
    }
    // A resolved deletion is absent from the index. During a retry, do not add
    // that path back from HEAD. The in-progress driver still needs both commits
    // so a file that exists only on the other side is included.
    if !retry_after_merge_driver(root) {
        for commit in tip_commits(root) {
            if let Some(listed) = git_stdout(
                root,
                &["ls-tree", "-r", "-z", "--name-only", &commit, prefix],
            ) {
                push_nul_paths(&mut paths, &listed);
            }
        }
    }
    if paths.is_empty() {
        let dir = root.join(prefix);
        if dir.is_dir() {
            collect_worktree_files(root, &dir, &mut paths);
        }
    }
    paths
}

fn push_nul_paths(paths: &mut Vec<String>, listed: &str) {
    for path in listed.split('\0') {
        if path.is_empty() || paths.iter().any(|existing| existing == path) {
            continue;
        }
        paths.push(path.to_string());
    }
}

fn push_unmerged_paths(paths: &mut Vec<String>, listed: &str) {
    for record in listed.split('\0') {
        let Some(path) = record.split('\t').nth(1) else {
            continue;
        };
        if path.is_empty() || paths.iter().any(|existing| existing == path) {
            continue;
        }
        paths.push(path.to_string());
    }
}

fn retry_after_merge_driver(root: &Path) -> bool {
    commits_being_merged().is_empty() && pick_head(root).is_none() && merge_head(root).is_some()
}

/// Cherry-pick and rebase apply a commit without exporting `GITHEAD_<oid>`.
/// Some Git versions also call the merge driver before writing `CHERRY_PICK_HEAD`.
fn pick_head(root: &Path) -> Option<String> {
    for name in ["CHERRY_PICK_HEAD", "REBASE_HEAD"] {
        if let Some(oid) = verified_commit(root, name) {
            return Some(oid);
        }
    }
    #[cfg(unix)]
    {
        if let Some(oid) = cherry_pick_from_parent(root) {
            return Some(oid);
        }
    }
    None
}

fn verified_commit(root: &Path, name: &str) -> Option<String> {
    let oid = git_stdout(root, &["rev-parse", "-q", "--verify", name])?;
    let oid = oid.trim();
    if oid.is_empty() {
        None
    } else {
        Some(oid.to_string())
    }
}

#[cfg(unix)]
fn cherry_pick_from_parent(root: &Path) -> Option<String> {
    // Git runs the driver through a shell, so the `cherry-pick` command can be
    // a grandparent rather than the direct parent. Linux CI does that.
    let mut pid = std::os::unix::process::parent_id();
    for _ in 0..6 {
        let args = process_args(pid)?;
        if args.split_whitespace().any(|token| token == "cherry-pick") {
            return commit_from_cherry_pick_args(root, &args);
        }
        pid = parent_pid(pid)?;
        if pid <= 1 {
            break;
        }
    }
    None
}

#[cfg(unix)]
fn commit_from_cherry_pick_args(root: &Path, args: &str) -> Option<String> {
    let mut picked = None;
    for token in args.split_whitespace() {
        if token == "git"
            || token.ends_with("/git")
            || token == "cherry-pick"
            || token.starts_with('-')
        {
            continue;
        }
        if let Some(oid) = verified_commit(root, &format!("{token}^{{commit}}")) {
            picked = Some(oid);
        }
    }
    picked
}

#[cfg(unix)]
fn process_args(pid: u32) -> Option<String> {
    #[cfg(target_os = "linux")]
    {
        let raw = std::fs::read(format!("/proc/{pid}/cmdline")).ok()?;
        let text = String::from_utf8_lossy(&raw).replace('\0', " ");
        if !text.trim().is_empty() {
            return Some(text);
        }
    }
    let output = Command::new("ps")
        .args(["-o", "args=", "-p", &pid.to_string()])
        .output()
        .ok()?;
    let text = String::from_utf8_lossy(&output.stdout).trim().to_string();
    if text.is_empty() { None } else { Some(text) }
}

#[cfg(unix)]
fn parent_pid(pid: u32) -> Option<u32> {
    #[cfg(target_os = "linux")]
    {
        let stat = std::fs::read_to_string(format!("/proc/{pid}/stat")).ok()?;
        let rest = stat.rsplit_once(')')?.1;
        let ppid = rest.split_whitespace().nth(1)?;
        return ppid.parse().ok();
    }
    #[cfg(not(target_os = "linux"))]
    {
        let output = Command::new("ps")
            .args(["-o", "ppid=", "-p", &pid.to_string()])
            .output()
            .ok()?;
        let text = String::from_utf8_lossy(&output.stdout);
        text.trim().parse().ok()
    }
}

fn merge_head(root: &Path) -> Option<String> {
    let oid = git_stdout(root, &["rev-parse", "-q", "--verify", "MERGE_HEAD"])?;
    let oid = oid.trim();
    if oid.is_empty() {
        None
    } else {
        Some(oid.to_string())
    }
}

fn tip_commits(root: &Path) -> Vec<String> {
    let mut commits = Vec::new();
    if let Some(head) = git_stdout(root, &["rev-parse", "-q", "--verify", "HEAD"]) {
        let head = head.trim().to_string();
        if !head.is_empty() {
            commits.push(head);
        }
    }
    for other in other_commits(root) {
        if !commits.contains(&other) {
            commits.push(other);
        }
    }
    commits
}

fn other_commits(root: &Path) -> Vec<String> {
    let mut others = commits_being_merged();
    if others.is_empty()
        && let Some(oid) = pick_head(root)
    {
        others.push(oid);
    }
    if others.is_empty()
        && let Some(oid) = merge_head(root)
    {
        others.push(oid);
    }
    others
}

fn merged_file_text(root: &Path, rel: &str) -> DiagnosticResult<String> {
    // Git's ort strategy runs a merge driver before it writes MERGE_HEAD, and
    // the index stages for the other side are still empty. GITHEAD_<oid> is
    // set only while that driver runs. A later retry still has MERGE_HEAD, and
    // the resolved stage-0 blob is the source to render.
    if !commits_being_merged().is_empty() {
        if let Some(merged) = merged_file_from_heads(root, rel) {
            return merged;
        }
    } else if pick_head(root).is_some() {
        let current = stage_text(root, rel, 2);
        let other = stage_text(root, rel, 3);
        if current.is_some() || other.is_some() {
            return merged_file_from_index(root, rel);
        }
        // The sequencer has not written the merge result yet, so stage 0 is
        // still the pre-pick blob. A staged resolution differs from that blob.
        if let Some(staged) = stage_text(root, rel, 0) {
            let head = blob_text(root, "HEAD", rel);
            if !head.trim().is_empty() && staged != head {
                return Ok(staged);
            }
        }
        if let Some(merged) = merged_file_from_heads(root, rel) {
            return merged;
        }
    } else if merge_head(root).is_some() {
        return merged_file_from_index(root, rel);
    }
    merged_file_from_index(root, rel)
}

fn merged_file_from_index(root: &Path, rel: &str) -> DiagnosticResult<String> {
    let current = stage_text(root, rel, 2);
    let other = stage_text(root, rel, 3);
    if current.is_some() || other.is_some() {
        return resolve_three_way(
            rel,
            stage_text(root, rel, 1).as_deref().unwrap_or(""),
            current.as_deref().unwrap_or(""),
            other.as_deref().unwrap_or(""),
        );
    }
    if let Some(text) = stage_text(root, rel, 0) {
        return Ok(text);
    }
    std::fs::read_to_string(root.join(rel))
        .map_err(|err| Diagnostic::io_error("read source artifact", err, rel.to_string()))
}

fn merged_file_from_heads(root: &Path, rel: &str) -> Option<DiagnosticResult<String>> {
    let others = other_commits(root);
    if others.is_empty() {
        return None;
    }
    let mut current = blob_text(root, "HEAD", rel);
    let mut saw = !current.trim().is_empty();
    for other_commit in others {
        // `merge-base` fails when the histories are unrelated. That ancestor is
        // empty, and the field merge still unions both tips.
        let base = git_stdout(root, &["merge-base", "HEAD", &other_commit]);
        let mut ancestor = match base.as_deref().map(str::trim) {
            Some(base) if !base.is_empty() => blob_text(root, base, rel),
            _ => String::new(),
        };
        let mut other = blob_text(root, &other_commit, rel);
        let id = artifact_id(&current)
            .or_else(|| artifact_id(&other))
            .or_else(|| artifact_id(&ancestor));
        if let Some(id) = id {
            if ancestor.trim().is_empty()
                && let Some(base) = base
                    .as_deref()
                    .map(str::trim)
                    .filter(|base| !base.is_empty())
            {
                ancestor = blob_with_id(root, base, rel, &id).unwrap_or(ancestor);
            }
            if current.trim().is_empty() {
                current = blob_with_id(root, "HEAD", rel, &id).unwrap_or(current);
            }
            if other.trim().is_empty() {
                other = blob_with_id(root, &other_commit, rel, &id).unwrap_or(other);
            }
        }
        if ancestor.trim().is_empty() && current.trim().is_empty() && other.trim().is_empty() {
            continue;
        }
        saw = true;
        match resolve_three_way(rel, &ancestor, &current, &other) {
            Ok(text) => current = text,
            Err(err) => return Some(Err(err)),
        }
    }
    if saw { Some(Ok(current)) } else { None }
}

/// Git applies a one-sided file change itself. Field merge runs only when both
/// sides differ from the ancestor, which is when the TOML driver is invoked.
fn resolve_three_way(
    rel: &str,
    ancestor: &str,
    current: &str,
    other: &str,
) -> DiagnosticResult<String> {
    if current == ancestor {
        return Ok(other.to_string());
    }
    if other == ancestor {
        return Ok(current.to_string());
    }
    // Identical blobs are the result Git keeps without calling the TOML driver.
    if current == other {
        return Ok(current.to_string());
    }
    finish_merged_text(rel, ancestor, current, other)
}

fn blob_text(root: &Path, commit: &str, rel: &str) -> String {
    git_stdout(root, &["show", &format!("{commit}:{rel}")]).unwrap_or_default()
}

fn blob_with_id(root: &Path, commit: &str, rel: &str, id: &str) -> Option<String> {
    let prefix = search_prefix(rel)?;
    let listed = git_stdout(
        root,
        &["ls-tree", "-r", "-z", "--name-only", commit, &prefix],
    )?;
    for path in listed.split('\0') {
        if path.is_empty() {
            continue;
        }
        let text = blob_text(root, commit, path);
        if artifact_id(&text).as_deref() == Some(id) {
            return Some(text);
        }
    }
    None
}

fn search_prefix(rel: &str) -> Option<String> {
    let mut parts = rel.split('/');
    let gov = parts.next()?;
    let kind = parts.next()?;
    if gov != "gov" {
        return None;
    }
    if kind == "rfc" {
        let rfc = parts.next()?;
        return Some(format!("gov/rfc/{rfc}"));
    }
    Some(format!("gov/{kind}"))
}

/// Commits named by `GITHEAD_<oid>`, which Git exports while a merge driver runs.
fn commits_being_merged() -> Vec<String> {
    let mut commits: Vec<String> = std::env::vars()
        .filter_map(|(key, _)| {
            let oid = key.strip_prefix("GITHEAD_")?;
            if (oid.len() == 40 || oid.len() == 64) && oid.chars().all(|ch| ch.is_ascii_hexdigit())
            {
                Some(oid.to_string())
            } else {
                None
            }
        })
        .collect();
    commits.sort();
    commits.dedup();
    commits
}

fn finish_merged_text(
    rel: &str,
    ancestor: &str,
    current: &str,
    other: &str,
) -> DiagnosticResult<String> {
    let merged = merge_toml_text(ancestor, current, other).map_err(|message| {
        Diagnostic::new(
            DiagnosticCode::E0604FieldMergeConflict,
            message,
            rel.to_string(),
        )
    })?;
    if merged.conflicts {
        return Err(Diagnostic::new(
            DiagnosticCode::E0604FieldMergeConflict,
            format!("Merged source {rel} still has a field conflict"),
            rel,
        ));
    }
    Ok(merged.text)
}

fn stage_text(root: &Path, rel: &str, stage: u8) -> Option<String> {
    git_stdout(root, &["show", &format!(":{stage}:{rel}")])
}

fn git_stdout(root: &Path, args: &[&str]) -> Option<String> {
    let output = Command::new("git")
        .args(args)
        .current_dir(root)
        // The parent `git merge` holds index.lock. Skip optional index refresh
        // so `show` and `merge-base` can read the object store.
        .env("GIT_OPTIONAL_LOCKS", "0")
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    Some(String::from_utf8_lossy(&output.stdout).into_owned())
}

fn missing_source(path: &str) -> Diagnostic {
    Diagnostic::new(
        DiagnosticCode::E0604FieldMergeConflict,
        format!("Cannot render {path} because its source artifact cannot be loaded"),
        path,
    )
}

struct MergedToml {
    text: String,
    conflicts: bool,
}

fn merge_toml_text(ancestor: &str, current: &str, other: &str) -> Result<MergedToml, String> {
    let ancestor = parse_toml("ancestor", ancestor)?;
    let current = parse_toml("current", current)?;
    let other = parse_toml("other", other)?;
    let (value, conflicts) = merge_value(None, Some(&ancestor), Some(&current), Some(&other));
    let Some(value) = value else {
        return Err("merged TOML document is empty".to_string());
    };
    let text = toml::to_string_pretty(&value).map_err(|err| err.to_string())?;
    let text = if text.ends_with('\n') {
        text
    } else {
        format!("{text}\n")
    };
    Ok(MergedToml { text, conflicts })
}

fn parse_toml(side: &str, text: &str) -> Result<toml::Value, String> {
    if text.trim().is_empty() {
        return Ok(toml::Value::Table(toml::map::Map::new()));
    }
    toml::from_str(text).map_err(|err| format!("cannot parse the {side} file: {err}"))
}

fn merge_value(
    key: Option<&str>,
    ancestor: Option<&toml::Value>,
    current: Option<&toml::Value>,
    other: Option<&toml::Value>,
) -> (Option<toml::Value>, bool) {
    // An omitted notes or refs key is an empty list. An explicit empty list and
    // a missing key then follow the same ordered union.
    if is_string_list_key(key) && (current.is_some() || other.is_some()) {
        let empty = toml::Value::Array(Vec::new());
        let current_list = current.unwrap_or(&empty);
        let other_list = other.unwrap_or(&empty);
        if let Some(merged) = union_string_lists(ancestor, current_list, other_list) {
            return (Some(merged), false);
        }
    }
    if key == Some("acceptance_criteria") && (current.is_some() || other.is_some()) {
        let empty = toml::Value::Array(Vec::new());
        let current_list = current.unwrap_or(&empty);
        let other_list = other.unwrap_or(&empty);
        if current_list.as_array().is_some() && other_list.as_array().is_some() {
            let (value, conflicts) = merge_criteria(ancestor, current_list, other_list);
            return (Some(value), conflicts);
        }
    }
    match (current, other) {
        (None, None) => (None, false),
        (Some(current), None) => deleted_or_kept(ancestor, current, DeletionSide::Other),
        (None, Some(other)) => deleted_or_kept(ancestor, other, DeletionSide::Current),
        (Some(current), Some(other)) => {
            let (value, conflicts) = merge_present(key, ancestor, current, other);
            (Some(value), conflicts)
        }
    }
}

fn deleted_or_kept(
    ancestor: Option<&toml::Value>,
    kept: &toml::Value,
    deleted_on: DeletionSide,
) -> (Option<toml::Value>, bool) {
    match ancestor {
        Some(ancestor) if ancestor == kept => (None, false),
        Some(_) => (Some(conflict_with_deletion(kept, deleted_on)), true),
        None => (Some(kept.clone()), false),
    }
}

fn merge_present(
    key: Option<&str>,
    ancestor: Option<&toml::Value>,
    current: &toml::Value,
    other: &toml::Value,
) -> (toml::Value, bool) {
    if key == Some("acceptance_criteria") {
        return merge_criteria(ancestor, current, other);
    }
    if is_string_list_key(key)
        && let Some(merged) = union_string_lists(ancestor, current, other)
    {
        return (merged, false);
    }
    if let (toml::Value::Table(current_table), toml::Value::Table(other_table)) = (current, other) {
        let ancestor_table = ancestor.and_then(toml::Value::as_table);
        let mut merged = toml::map::Map::new();
        let mut conflicts = false;
        let mut keys: Vec<&String> = ancestor_table
            .map(|table| table.keys().collect())
            .unwrap_or_default();
        for key in current_table.keys().chain(other_table.keys()) {
            if !keys.contains(&key) {
                keys.push(key);
            }
        }
        for key in keys {
            let (value, child_conflicts) = merge_value(
                Some(key),
                ancestor_table.and_then(|table| table.get(key)),
                current_table.get(key),
                other_table.get(key),
            );
            conflicts |= child_conflicts;
            if let Some(value) = value {
                merged.insert(key.clone(), value);
            }
        }
        return (toml::Value::Table(merged), conflicts);
    }
    if current == other {
        return (current.clone(), false);
    }
    if ancestor == Some(current) {
        return (other.clone(), false);
    }
    if ancestor == Some(other) {
        return (current.clone(), false);
    }
    (conflict_value(current, other), true)
}

fn is_string_list_key(key: Option<&str>) -> bool {
    matches!(key, Some("notes" | "refs"))
}

fn union_string_lists(
    ancestor: Option<&toml::Value>,
    current: &toml::Value,
    other: &toml::Value,
) -> Option<toml::Value> {
    let ancestor = match ancestor {
        Some(value) => string_list(value)?,
        None => Vec::new(),
    };
    let current = string_list(current)?;
    let other = string_list(other)?;
    let mut merged = Vec::new();
    for value in &ancestor {
        if (current.contains(value) || other.contains(value)) && !merged.contains(value) {
            merged.push(value.clone());
        }
    }
    for value in current.into_iter().chain(other) {
        if !ancestor.contains(&value) && !merged.contains(&value) {
            merged.push(value);
        }
    }
    Some(toml::Value::Array(
        merged.into_iter().map(toml::Value::String).collect(),
    ))
}

fn string_list(value: &toml::Value) -> Option<Vec<String>> {
    value
        .as_array()?
        .iter()
        .map(|item| item.as_str().map(str::to_string))
        .collect()
}

fn merge_criteria(
    ancestor: Option<&toml::Value>,
    current: &toml::Value,
    other: &toml::Value,
) -> (toml::Value, bool) {
    let Some(current_items) = criteria_items(current) else {
        return (conflict_value(current, other), true);
    };
    let Some(other_items) = criteria_items(other) else {
        return (conflict_value(current, other), true);
    };
    let ancestor_items = ancestor.and_then(criteria_items).unwrap_or_default();
    let mut conflicts = false;
    let mut merged = Vec::new();
    let mut texts = Vec::new();
    for item in ancestor_items
        .iter()
        .chain(current_items.iter())
        .chain(other_items.iter())
    {
        if !texts.iter().any(|text| text == &item.text) {
            texts.push(item.text.clone());
        }
    }
    for text in texts {
        let ancestor_item = find_criterion(&ancestor_items, &text);
        let current_item = find_criterion(&current_items, &text);
        let other_item = find_criterion(&other_items, &text);
        match (ancestor_item, current_item, other_item) {
            (_, None, None) => {}
            (None, Some(item), None) | (None, None, Some(item)) => merged.push(item.clone()),
            (None, Some(current_item), Some(other_item)) => {
                let base = Criterion {
                    text: text.clone(),
                    status: "pending".to_string(),
                    category: None,
                };
                let (item, item_conflicts) = merge_one_criterion(&base, current_item, other_item);
                conflicts |= item_conflicts;
                merged.push(item);
            }
            (Some(ancestor_item), Some(current_item), None) => {
                if current_item == ancestor_item {
                    continue;
                }
                conflicts = true;
                merged.push(conflicted_criterion(current_item, DeletionSide::Other));
            }
            (Some(ancestor_item), None, Some(other_item)) => {
                if other_item == ancestor_item {
                    continue;
                }
                conflicts = true;
                merged.push(conflicted_criterion(other_item, DeletionSide::Current));
            }
            (Some(ancestor_item), Some(current_item), Some(other_item)) => {
                let (item, item_conflicts) =
                    merge_one_criterion(ancestor_item, current_item, other_item);
                conflicts |= item_conflicts;
                merged.push(item);
            }
        }
    }

    (
        toml::Value::Array(merged.into_iter().map(Criterion::into_value).collect()),
        conflicts,
    )
}

#[derive(Clone, PartialEq, Eq)]
struct Criterion {
    text: String,
    status: String,
    category: Option<String>,
}

impl Criterion {
    fn into_value(self) -> toml::Value {
        let mut table = toml::map::Map::new();
        table.insert("text".to_string(), toml::Value::String(self.text));
        table.insert("status".to_string(), toml::Value::String(self.status));
        if let Some(category) = self.category {
            table.insert("category".to_string(), toml::Value::String(category));
        }
        toml::Value::Table(table)
    }
}

fn criteria_items(value: &toml::Value) -> Option<Vec<Criterion>> {
    value
        .as_array()?
        .iter()
        .map(|item| {
            let table = item.as_table()?;
            Some(Criterion {
                text: table.get("text")?.as_str()?.to_string(),
                status: table
                    .get("status")
                    .and_then(toml::Value::as_str)
                    .unwrap_or("pending")
                    .to_string(),
                category: table
                    .get("category")
                    .and_then(toml::Value::as_str)
                    .map(str::to_string),
            })
        })
        .collect()
}

fn find_criterion<'a>(items: &'a [Criterion], text: &str) -> Option<&'a Criterion> {
    items.iter().find(|item| item.text == text)
}

fn merge_one_criterion(
    ancestor: &Criterion,
    current: &Criterion,
    other: &Criterion,
) -> (Criterion, bool) {
    let (status, status_conflict) = merge_status(&ancestor.status, &current.status, &other.status);
    let (category, category_conflict) =
        merge_optional(&ancestor.category, &current.category, &other.category);
    (
        Criterion {
            text: ancestor.text.clone(),
            status,
            category,
        },
        status_conflict || category_conflict,
    )
}

fn merge_status(_ancestor: &str, current: &str, other: &str) -> (String, bool) {
    if current == other {
        return (current.to_string(), false);
    }
    // [[RFC-0002:C-MERGE-DRIVER]]: done wins over pending. Every other status
    // disagreement is a conflict, even when one side still matches the ancestor.
    if (current == "done" && other == "pending") || (current == "pending" && other == "done") {
        return ("done".to_string(), false);
    }
    (
        format!("<<<<<<< current\n{current}\n=======\n{other}\n>>>>>>> other"),
        true,
    )
}

fn merge_optional(
    ancestor: &Option<String>,
    current: &Option<String>,
    other: &Option<String>,
) -> (Option<String>, bool) {
    if current == other {
        return (current.clone(), false);
    }
    if current == ancestor {
        return (other.clone(), false);
    }
    if other == ancestor {
        return (current.clone(), false);
    }
    (
        Some(format!(
            "<<<<<<< current\n{}\n=======\n{}\n>>>>>>> other",
            current.as_deref().unwrap_or(""),
            other.as_deref().unwrap_or("")
        )),
        true,
    )
}

enum DeletionSide {
    Current,
    Other,
}

fn conflicted_criterion(survivor: &Criterion, deleted_on: DeletionSide) -> Criterion {
    let (current, other) = match deleted_on {
        DeletionSide::Current => ("<deleted>", survivor.status.as_str()),
        DeletionSide::Other => (survivor.status.as_str(), "<deleted>"),
    };
    Criterion {
        text: survivor.text.clone(),
        status: format!("<<<<<<< current\n{current}\n=======\n{other}\n>>>>>>> other"),
        category: survivor.category.clone(),
    }
}

fn conflict_with_deletion(kept: &toml::Value, deleted_on: DeletionSide) -> toml::Value {
    let kept = display_value(kept);
    let (current, other) = match deleted_on {
        DeletionSide::Current => ("<deleted>".to_string(), kept),
        DeletionSide::Other => (kept, "<deleted>".to_string()),
    };
    toml::Value::String(format!(
        "<<<<<<< current\n{current}\n=======\n{other}\n>>>>>>> other"
    ))
}

fn conflict_value(current: &toml::Value, other: &toml::Value) -> toml::Value {
    toml::Value::String(format!(
        "<<<<<<< current\n{}\n=======\n{}\n>>>>>>> other",
        display_value(current),
        display_value(other)
    ))
}

fn display_value(value: &toml::Value) -> String {
    match value {
        toml::Value::String(text) => text.clone(),
        _ => toml::to_string(value)
            .unwrap_or_else(|_| value.to_string())
            .trim()
            .to_string(),
    }
}

fn read_side(path: &Path, label: &str) -> DiagnosticResult<String> {
    std::fs::read_to_string(path).map_err(|err| {
        Diagnostic::io_error(
            "read merge input",
            err,
            format!("{label}: {}", path.display()),
        )
    })
}

fn is_docs_markdown(config: &Config, path: &str) -> bool {
    let normalized = path.replace('\\', "/");
    let docs = docs_output_rel(config);
    normalized.ends_with(".md")
        && (normalized.starts_with(&format!("{docs}/"))
            || normalized.contains(&format!("/{docs}/")))
}

fn is_gov_toml(path: &str) -> bool {
    let normalized = path.replace('\\', "/");
    (normalized.starts_with("gov/") || normalized.contains("/gov/"))
        && normalized.ends_with(".toml")
}

fn git_root(config: &Config) -> DiagnosticResult<PathBuf> {
    let output = Command::new("git")
        .args(["rev-parse", "--show-toplevel"])
        .current_dir(config.project_root())
        .output()
        .map_err(|err| Diagnostic::io_error("run git", err, "merge-driver install"))?;
    if !output.status.success() {
        return Err(Diagnostic::new(
            DiagnosticCode::E0822UnsupportedOperation,
            "merge-driver install requires a git repository",
            config.project_root().display().to_string(),
        ));
    }
    let text = String::from_utf8_lossy(&output.stdout);
    Ok(PathBuf::from(text.trim()))
}

fn git_config(root: &Path, key: &str, value: &str) -> DiagnosticResult<()> {
    let status = Command::new("git")
        .args(["config", "--local", key, value])
        .current_dir(root)
        .status()
        .map_err(|err| Diagnostic::io_error("configure git merge driver", err, key))?;
    if status.success() {
        Ok(())
    } else {
        Err(Diagnostic::new(
            DiagnosticCode::E0901IoError,
            format!("Failed to set git config {key}"),
            key,
        ))
    }
}

fn quote_exe(path: &Path) -> String {
    let mut quoted = String::from("'");
    for ch in path.display().to_string().chars() {
        if ch == '\'' {
            quoted.push_str("'\\''");
        } else if ch == '%' {
            // Git expands %O %A %B %P before the shell runs. %% is a literal %.
            quoted.push_str("%%");
        } else {
            quoted.push(ch);
        }
    }
    quoted.push('\'');
    quoted
}

#[cfg(test)]
mod tests {
    use super::{merge_toml_text, quote_exe};

    #[test]
    fn unions_notes_and_lets_done_win_over_pending() {
        let ancestor = r#"
[content]
notes = ["base"]
acceptance_criteria = [
    { text = "Ship", status = "pending", category = "added" },
]
"#;
        let current = r#"
[content]
notes = ["base", "current"]
acceptance_criteria = [
    { text = "Ship", status = "done", category = "added" },
]
"#;
        let other = r#"
[content]
notes = ["base", "other"]
acceptance_criteria = [
    { text = "Ship", status = "pending", category = "added" },
]
"#;
        let merged = merge_toml_text(ancestor, current, other).unwrap();
        assert!(!merged.conflicts);
        assert!(merged.text.contains("current"));
        assert!(merged.text.contains("other"));
        assert!(merged.text.contains("status = \"done\""));
        assert!(!merged.text.contains("<<<<<<<"));
    }

    #[test]
    fn done_wins_over_pending_when_the_ancestor_is_done() {
        let ancestor = r#"
[content]
acceptance_criteria = [
    { text = "Ship", status = "done", category = "added" },
]
"#;
        let current = ancestor;
        let other = r#"
[content]
acceptance_criteria = [
    { text = "Ship", status = "pending", category = "added" },
]
"#;
        let merged = merge_toml_text(ancestor, current, other).unwrap();
        assert!(!merged.conflicts, "{}", merged.text);
        assert!(merged.text.contains("status = \"done\""), "{}", merged.text);
    }

    #[test]
    fn a_new_criterion_with_two_categories_conflicts() {
        let ancestor = "[content]\nacceptance_criteria = []\n";
        let current = r#"
[content]
acceptance_criteria = [
    { text = "Ship", status = "pending", category = "added" },
]
"#;
        let other = r#"
[content]
acceptance_criteria = [
    { text = "Ship", status = "pending", category = "fixed" },
]
"#;
        let merged = merge_toml_text(ancestor, current, other).unwrap();
        assert!(merged.conflicts, "{}", merged.text);
        assert!(merged.text.contains("added"));
        assert!(merged.text.contains("fixed"));
    }

    #[test]
    fn a_deleted_criterion_keeps_the_surviving_category() {
        let ancestor = r#"
[content]
acceptance_criteria = [
    { text = "Ship", status = "pending", category = "added" },
]
"#;
        let current = r#"
[content]
acceptance_criteria = [
    { text = "Ship", status = "pending", category = "fixed" },
]
"#;
        let other = "[content]\nacceptance_criteria = []\n";
        let merged = merge_toml_text(ancestor, current, other).unwrap();
        assert!(merged.conflicts, "{}", merged.text);
        assert!(merged.text.contains("fixed"));
        let marker = merged.text.find("<<<<<<< current").unwrap();
        let deleted = merged.text.find("<deleted>").unwrap();
        assert!(marker < deleted, "{}", merged.text);
    }

    #[test]
    fn a_deleted_scalar_is_marked_on_the_side_that_removed_it() {
        let ancestor = "context = \"keep\"\n";
        let current = "title = \"only\"\n";
        let other = "context = \"changed\"\n";
        let merged = merge_toml_text(ancestor, current, other).unwrap();
        assert!(merged.conflicts, "{}", merged.text);
        let deleted = merged.text.find("<deleted>").unwrap();
        let changed = merged.text.find("changed").unwrap();
        assert!(deleted < changed, "{}", merged.text);
    }

    #[test]
    fn a_status_other_than_done_or_pending_conflicts_against_the_ancestor() {
        let ancestor = r#"
acceptance_criteria = [
    { text = "Ship", status = "pending", category = "added" },
]
"#;
        let current = r#"
acceptance_criteria = [
    { text = "Ship", status = "cancelled", category = "added" },
]
"#;
        let merged = merge_toml_text(ancestor, current, ancestor).unwrap();
        assert!(merged.conflicts, "{}", merged.text);
        assert!(merged.text.contains("cancelled"), "{}", merged.text);
        assert!(merged.text.contains("pending"), "{}", merged.text);
    }

    #[test]
    fn equal_reorders_keep_the_ancestor_order() {
        let ancestor = "notes = [\"A\", \"B\"]\n";
        let reordered = "notes = [\"B\", \"A\"]\n";
        let merged = merge_toml_text(ancestor, reordered, reordered).unwrap();
        assert!(!merged.conflicts, "{}", merged.text);
        let a = merged.text.find("\"A\"").unwrap();
        let b = merged.text.find("\"B\"").unwrap();
        assert!(a < b, "{}", merged.text);
    }

    #[test]
    fn identical_tips_keep_their_bytes() {
        let ancestor = "refs = [\"A\", \"B\"]\n";
        let tip = "refs = [\"B\", \"A\"]\n";
        let merged = super::resolve_three_way("gov/adr/ADR-0001.toml", ancestor, tip, tip).unwrap();
        assert_eq!(merged, tip);
    }

    #[test]
    fn an_omitted_criteria_list_merges_item_by_item() {
        let ancestor = r#"
acceptance_criteria = [
    { text = "Ship", status = "pending" },
    { text = "Test", status = "pending" },
]
"#;
        let current = "title = \"current\"\n";
        let other = r#"
acceptance_criteria = [
    { text = "Ship", status = "pending" },
]
"#;
        let merged = merge_toml_text(ancestor, current, other).unwrap();
        assert!(!merged.conflicts, "{}", merged.text);
        assert!(!merged.text.contains("<<<<<<<"), "{}", merged.text);
    }

    #[test]
    fn an_omitted_criteria_list_conflicts_when_the_other_side_edits_one() {
        let ancestor = r#"
acceptance_criteria = [
    { text = "Ship", status = "pending" },
]
"#;
        let current = "title = \"current\"\n";
        let other = r#"
acceptance_criteria = [
    { text = "Ship", status = "done" },
]
"#;
        let merged = merge_toml_text(ancestor, current, other).unwrap();
        assert!(merged.conflicts, "{}", merged.text);
        assert!(merged.text.contains("done"), "{}", merged.text);
    }

    #[test]
    fn an_omitted_notes_list_uses_the_union() {
        let ancestor = "notes = [\"A\"]\n";
        let current = "title = \"current\"\n";
        let other = "notes = [\"A\"]\n";
        let merged = merge_toml_text(ancestor, current, other).unwrap();
        assert!(!merged.conflicts, "{}", merged.text);
        assert!(merged.text.contains("\"A\""), "{}", merged.text);
    }

    #[test]
    fn adds_a_one_sided_field_and_a_one_sided_criterion() {
        let ancestor = "title = \"base\"\nnotes = [\"base\"]\n";
        let current = r#"
title = "base"
context = "added"
notes = ["base", "current"]
"#;
        let other = r#"
title = "base"
notes = ["base"]
acceptance_criteria = [
    { text = "Ship", status = "pending" },
]
"#;
        let merged = merge_toml_text(ancestor, current, other).unwrap();
        assert!(!merged.conflicts, "{}", merged.text);
        assert!(merged.text.contains("added"), "{}", merged.text);
        assert!(merged.text.contains("current"), "{}", merged.text);
        assert!(merged.text.contains("Ship"), "{}", merged.text);
    }

    #[test]
    fn drops_a_criterion_removed_on_both_sides() {
        let ancestor = r#"
acceptance_criteria = [
    { text = "Ship", status = "pending", category = "added" },
    { text = "Drop", status = "pending", category = "added" },
]
"#;
        let current = r#"
acceptance_criteria = [
    { text = "Ship", status = "done", category = "fixed" },
]
"#;
        let other = r#"
acceptance_criteria = [
    { text = "Ship", status = "pending", category = "added" },
]
"#;
        let merged = merge_toml_text(ancestor, current, other).unwrap();
        assert!(!merged.conflicts, "{}", merged.text);
        assert!(merged.text.contains("status = \"done\""), "{}", merged.text);
        assert!(merged.text.contains("fixed"), "{}", merged.text);
        assert!(!merged.text.contains("Drop"), "{}", merged.text);
    }

    #[test]
    fn an_unrelated_criterion_status_conflicts() {
        let ancestor = r#"
acceptance_criteria = [
    { text = "Ship", status = "pending", category = "added" },
]
"#;
        let current = r#"
acceptance_criteria = [
    { text = "Ship", status = "skipped", category = "added" },
]
"#;
        let other = r#"
acceptance_criteria = [
    { text = "Ship", status = "blocked", category = "added" },
]
"#;
        let merged = merge_toml_text(ancestor, current, other).unwrap();
        assert!(merged.conflicts, "{}", merged.text);
        assert!(merged.text.contains("skipped"), "{}", merged.text);
        assert!(merged.text.contains("blocked"), "{}", merged.text);
    }

    #[test]
    fn a_missing_value_on_both_sides_drops_the_field() {
        let (value, conflicts) = super::merge_value(None, None, None, None);
        assert!(value.is_none());
        assert!(!conflicts);
    }

    #[test]
    fn quotes_an_executable_path_as_a_shell_literal() {
        let quoted = quote_exe(std::path::Path::new("/opt/team's/bin/govctl"));
        assert_eq!(quoted, "'/opt/team'\\''s/bin/govctl'");
        assert_eq!(
            quote_exe(std::path::Path::new("/opt/build%B/govctl")),
            "'/opt/build%%B/govctl'"
        );
    }

    #[test]
    fn merges_index_stages_when_git_does_not_export_a_merge_head() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        git(root, &["init"]);
        git(root, &["config", "user.email", "dev@example.com"]);
        git(root, &["config", "user.name", "Dev"]);
        let rel = "gov/adr/ADR-0001.toml";
        std::fs::create_dir_all(root.join("gov/adr")).unwrap();
        std::fs::write(root.join(rel), "title = \"base\"\n").unwrap();
        git(root, &["add", rel]);
        git(root, &["commit", "-m", "base"]);

        let ancestor = hash_object(root, "title = \"base\"\nnotes = [\"base\"]\n");
        let current = hash_object(root, "title = \"base\"\nnotes = [\"base\", \"current\"]\n");
        let other = hash_object(root, "title = \"base\"\nnotes = [\"base\", \"other\"]\n");
        let info = format!(
            "100644 {ancestor} 1\t{rel}\n100644 {current} 2\t{rel}\n100644 {other} 3\t{rel}\n"
        );
        let mut child = std::process::Command::new("git")
            .args(["update-index", "--index-info"])
            .current_dir(root)
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::piped())
            .spawn()
            .unwrap();
        use std::io::Write;
        child
            .stdin
            .take()
            .unwrap()
            .write_all(info.as_bytes())
            .unwrap();
        let output = child.wait_with_output().unwrap();
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );

        let merged = super::merged_file_text(root, rel).unwrap();
        assert!(merged.contains("current"), "{merged}");
        assert!(merged.contains("other"), "{merged}");
        assert!(!merged.contains("<<<<<<<"), "{merged}");
    }

    #[test]
    fn one_side_keeps_its_scalar_and_an_unchanged_deletion_drops_the_field() {
        let ancestor = "title = \"base\"\ncontext = \"keep\"\n";
        let current = "title = \"ours\"\n";
        let other = ancestor;
        let merged = merge_toml_text(ancestor, current, other).unwrap();
        assert!(!merged.conflicts, "{}", merged.text);
        assert!(merged.text.contains("ours"), "{}", merged.text);
        assert!(!merged.text.contains("keep"), "{}", merged.text);
    }

    #[test]
    fn deleting_a_changed_field_conflicts() {
        let ancestor = "title = \"base\"\ncontext = \"keep\"\n";
        let current = "title = \"base\"\ncontext = \"changed\"\n";
        let other = "title = \"base\"\n";
        let merged = merge_toml_text(ancestor, current, other).unwrap();
        assert!(merged.conflicts, "{}", merged.text);
        assert!(merged.text.contains("<deleted>"), "{}", merged.text);
        assert!(merged.text.contains("changed"), "{}", merged.text);
    }

    #[test]
    fn a_resolved_stage_wins_when_merge_head_is_still_present() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        git(root, &["init", "-b", "main"]);
        git(root, &["config", "user.email", "dev@example.com"]);
        git(root, &["config", "user.name", "Dev"]);
        let rel = "gov/adr/ADR-0001.toml";
        std::fs::create_dir_all(root.join("gov/adr")).unwrap();
        std::fs::write(root.join(rel), "decision = \"Base\"\n").unwrap();
        git(root, &["add", rel]);
        git(root, &["commit", "-m", "base"]);
        git(root, &["checkout", "-b", "other"]);
        std::fs::write(root.join(rel), "decision = \"Other\"\n").unwrap();
        git(root, &["add", rel]);
        git(root, &["commit", "-m", "other"]);
        git(root, &["checkout", "main"]);
        std::fs::write(root.join(rel), "decision = \"Current\"\n").unwrap();
        git(root, &["add", rel]);
        git(root, &["commit", "-m", "current"]);
        std::fs::write(root.join(rel), "decision = \"Resolved\"\n").unwrap();
        git(root, &["add", rel]);
        let other = git_text(root, &["rev-parse", "other"]);
        std::fs::write(root.join(".git/MERGE_HEAD"), format!("{other}\n")).unwrap();
        let merged = super::merged_file_text(root, rel).unwrap();
        assert!(merged.contains("Resolved"), "{merged}");
        assert!(!merged.contains("<<<<<<<"), "{merged}");
    }

    #[test]
    fn a_retry_does_not_reload_a_clause_deleted_from_the_index() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        git(root, &["init", "-b", "main"]);
        git(root, &["config", "user.email", "dev@example.com"]);
        git(root, &["config", "user.name", "Dev"]);
        let keep = "gov/rfc/RFC-0001/clauses/C-KEEP.toml";
        let old = "gov/rfc/RFC-0001/clauses/C-OLD.toml";
        std::fs::create_dir_all(root.join("gov/rfc/RFC-0001/clauses")).unwrap();
        std::fs::write(root.join(keep), "id = \"C-KEEP\"\n").unwrap();
        std::fs::write(root.join(old), "id = \"C-OLD\"\n").unwrap();
        git(root, &["add", "gov/rfc"]);
        git(root, &["commit", "-m", "base"]);
        git(root, &["rm", "--cached", old]);
        let other = git_text(root, &["rev-parse", "HEAD"]);
        std::fs::write(root.join(".git/MERGE_HEAD"), format!("{other}\n")).unwrap();
        let paths = super::source_paths(root, "gov/rfc/RFC-0001");
        assert!(
            paths.iter().any(|path| path.ends_with("C-KEEP.toml")),
            "{paths:?}"
        );
        assert!(
            !paths.iter().any(|path| path.ends_with("C-OLD.toml")),
            "{paths:?}"
        );
    }

    #[test]
    fn reads_stage_zero_outside_a_merge() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        git(root, &["init", "-b", "main"]);
        git(root, &["config", "user.email", "dev@example.com"]);
        git(root, &["config", "user.name", "Dev"]);
        let rel = "gov/adr/ADR-0001.toml";
        std::fs::create_dir_all(root.join("gov/adr")).unwrap();
        std::fs::write(root.join(rel), "title = \"kept\"\n").unwrap();
        git(root, &["add", rel]);
        git(root, &["commit", "-m", "base"]);
        let merged = super::merged_file_text(root, rel).unwrap();
        assert!(merged.contains("kept"), "{merged}");
    }

    #[test]
    fn merges_through_merge_head_without_githead() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        git(root, &["init", "-b", "main"]);
        git(root, &["config", "user.email", "dev@example.com"]);
        git(root, &["config", "user.name", "Dev"]);
        let rel = "gov/adr/ADR-0001.toml";
        std::fs::create_dir_all(root.join("gov/adr")).unwrap();
        std::fs::write(root.join(rel), "title = \"base\"\nnotes = [\"base\"]\n").unwrap();
        git(root, &["add", rel]);
        git(root, &["commit", "-m", "base"]);
        git(root, &["checkout", "-b", "other"]);
        std::fs::write(
            root.join(rel),
            "title = \"base\"\nnotes = [\"base\", \"other\"]\n",
        )
        .unwrap();
        git(root, &["add", rel]);
        git(root, &["commit", "-m", "other"]);
        git(root, &["checkout", "main"]);
        std::fs::write(
            root.join(rel),
            "title = \"base\"\nnotes = [\"base\", \"current\"]\n",
        )
        .unwrap();
        git(root, &["add", rel]);
        git(root, &["commit", "-m", "current"]);
        let oid = git_text(root, &["rev-parse", "other"]);
        std::fs::write(root.join(".git/MERGE_HEAD"), format!("{oid}\n")).unwrap();
        let ancestor = hash_object(root, "title = \"base\"\nnotes = [\"base\"]\n");
        let current = hash_object(root, "title = \"base\"\nnotes = [\"base\", \"current\"]\n");
        let other = hash_object(root, "title = \"base\"\nnotes = [\"base\", \"other\"]\n");
        let info = format!(
            "100644 {ancestor} 1\t{rel}\n100644 {current} 2\t{rel}\n100644 {other} 3\t{rel}\n"
        );
        let mut child = std::process::Command::new("git")
            .args(["update-index", "--index-info"])
            .current_dir(root)
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::piped())
            .spawn()
            .unwrap();
        use std::io::Write;
        child
            .stdin
            .take()
            .unwrap()
            .write_all(info.as_bytes())
            .unwrap();
        let output = child.wait_with_output().unwrap();
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        let merged = super::merged_file_text(root, rel).unwrap();
        assert!(merged.contains("current"), "{merged}");
        assert!(merged.contains("other"), "{merged}");
        assert!(!merged.contains("<<<<<<<"), "{merged}");
    }

    #[test]
    fn marks_a_scalar_changed_on_both_sides() {
        let ancestor = "title = \"base\"\n";
        let current = "title = \"ours\"\n";
        let other = "title = \"theirs\"\n";
        let merged = merge_toml_text(ancestor, current, other).unwrap();
        assert!(merged.conflicts);
        assert!(merged.text.contains("<<<<<<< current"));
        assert!(merged.text.contains("ours"));
        assert!(merged.text.contains("theirs"));
    }

    fn git(root: &std::path::Path, args: &[&str]) {
        let _ = git_text(root, args);
    }

    fn git_text(root: &std::path::Path, args: &[&str]) -> String {
        let output = std::process::Command::new("git")
            .args(args)
            .current_dir(root)
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{args:?}\n{}",
            String::from_utf8_lossy(&output.stderr)
        );
        String::from_utf8(output.stdout).unwrap().trim().to_string()
    }

    fn hash_object(root: &std::path::Path, text: &str) -> String {
        let mut child = std::process::Command::new("git")
            .args(["hash-object", "-w", "--stdin"])
            .current_dir(root)
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::piped())
            .spawn()
            .unwrap();
        use std::io::Write;
        child
            .stdin
            .take()
            .unwrap()
            .write_all(text.as_bytes())
            .unwrap();
        let output = child.wait_with_output().unwrap();
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        String::from_utf8(output.stdout).unwrap().trim().to_string()
    }
}
