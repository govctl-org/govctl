//! `govctl apply`: a batch of existing commands applied as one unit.
//! [[RFC-0002:C-APPLY-COMMAND]] [[ADR-0081]]
//!
//! Each operation runs as a child govctl process whose artifact reads and
//! writes go through a staging directory (see `crate::staging`), so later
//! operations see earlier changes while the project stays untouched. Children
//! only read the shared coordination registry. The resulting state is
//! validated with `govctl check` in the same staging view; only then are the
//! staged files written to the project, all or nothing, after which the batch's
//! ID reservations, claims, and Work Item presence are recorded.

use crate::config::Config;
use crate::diagnostic::{Diagnostic, DiagnosticCode, DiagnosticResult, Diagnostics};
use crate::write::WriteOp;
use clap::{ArgAction, CommandFactory};
use serde_json::{Map, Value};
use std::collections::{BTreeMap, BTreeSet};
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

/// Batch file versions this binary applies.
pub const SUPPORTED_FORMAT_VERSION: u64 = 1;

/// Input syntax of a batch file.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BatchFormat {
    Toml,
    Json,
}

const NEW_RESOURCES: &[&str] = &["rfc", "clause", "adr", "work", "guard", "conformance"];
const LIFECYCLE: &[&str] = &[
    "rfc finalize",
    "rfc advance",
    "rfc bump",
    "rfc deprecate",
    "rfc supersede",
    "clause deprecate",
    "clause supersede",
    "adr accept",
    "adr reject",
    "adr supersede",
    "work move",
];
/// RFC lifecycle commands that hold an artifact claim. [[RFC-0010:C-ARTIFACT-CLAIM]]
const CLAIMING: &[&str] = &[
    "rfc finalize",
    "rfc advance",
    "rfc bump",
    "rfc deprecate",
    "rfc supersede",
];
const FORBIDDEN_KEYS: &[&str] = &["config", "dry-run", "dry_run", "stdin", "help"];
/// Arguments whose value is an artifact ID, where `@label` is resolved.
const ID_ARGUMENTS: &[&str] = &["id", "file_or_id", "by"];
/// Edit paths whose values are artifact IDs, where `@label` is resolved.
const ID_PATHS: &[&str] = &[
    "refs",
    "depends_on",
    "superseded_by",
    "supersedes",
    "verification.required_guards",
    "guards",
];

fn failed(message: impl Into<String>, location: &str) -> Diagnostic {
    Diagnostic::new(DiagnosticCode::E1502ApplyOperationFailed, message, location)
}

fn invalid(message: impl Into<String>, location: &str) -> Diagnostic {
    Diagnostic::new(DiagnosticCode::E1501ApplyBatchInvalid, message, location)
}

pub fn apply(
    config: &Config,
    file: &Path,
    output_json: bool,
    op: WriteOp,
) -> DiagnosticResult<Diagnostics> {
    apply_with_lock(config, file, output_json, op, false)
}

/// [`apply`] for a caller that already holds the gov-root lock.
pub(crate) fn apply_with_lock(
    config: &Config,
    file: &Path,
    output_json: bool,
    op: WriteOp,
    lock_held: bool,
) -> DiagnosticResult<Diagnostics> {
    let location = file.display().to_string();
    let batch = read_batch(file, &location)?;
    let ops = validate_batch(&batch, &location)?;
    let project_root = absolute(&project_root(config));
    let config_path = absolute(&config.config_path());

    // A dry run holds the lock for the whole run like a real one, so the
    // project cannot change between its operations. [[RFC-0002:C-APPLY-COMMAND]]
    let _preview_lock = if op.is_preview() && !lock_held {
        Some(crate::lock::acquire_gov_lock(config)?)
    } else {
        None
    };
    // A dry run stages outside the project, so it leaves nothing behind.
    let staging = if op.is_preview() {
        tempfile::Builder::new().prefix("govctl-apply-").tempdir()
    } else {
        tempfile::Builder::new()
            .prefix("apply-")
            .tempdir_in(staging_parent(&project_root)?)
    }
    .map_err(|err| Diagnostic::io_error("create staging directory", err, &location))?;
    let staging_dir = absolute(staging.path());
    let child = Child {
        preview: op.is_preview(),
        config_path: &config_path,
        staging: &staging_dir,
        root: &project_root,
    };

    let mut messages: Vec<u8> = Vec::new();
    let mut notes: Vec<String> = Vec::new();
    let mut labels: BTreeMap<String, String> = BTreeMap::new();
    let mut claimed: BTreeSet<String> = BTreeSet::new();
    for (index, operation) in ops.iter().enumerate() {
        let position = index + 1;
        let command = operation["command"]
            .as_str()
            .unwrap_or_default()
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ");
        let command = command.as_str();
        let before = staged_files(&staging_dir, &location)?;
        // A pass record describes a clean checkout; it cannot vouch for a Work
        // Item the batch has already changed.
        // A pass record describes a clean checkout, so the close must be the
        // batch's first operation. [[RFC-0002:C-APPLY-COMMAND]]
        if command == "work move" && operation.contains_key("evidence") && position != 1 {
            return Err(invalid(
                format!(
                    "Operation {position}: work move with evidence must be the first operation of the batch"
                ),
                &location,
            ));
        }
        let argv = operation_argv(operation, &labels, position, &location)?;
        let result = child.run(&argv)?;
        if !result.status.success() {
            return Err(failed(
                format!(
                    "Operation {position} ({}) failed; nothing was written:\n{}",
                    argv.join(" "),
                    String::from_utf8_lossy(&result.stderr).trim()
                ),
                &location,
            ));
        }
        // Child messages describe staged changes; show them only once they
        // are real. Warnings go to stderr at once.
        for line in String::from_utf8_lossy(&result.stderr).lines() {
            if line.starts_with("warning[") {
                eprintln!("{line}");
            } else {
                notes.push(line.to_string());
            }
        }
        messages.extend_from_slice(&result.stdout);
        if let Some(label) = operation.get("label").and_then(Value::as_str) {
            let created =
                created_id(&staging_dir, &before, &argv, &location)?.ok_or_else(|| {
                    invalid(
                        format!("Operation {position} created no artifact for label '{label}'"),
                        &location,
                    )
                })?;
            labels.insert(label.to_string(), created);
        }
        if CLAIMING.contains(&command) {
            for key in ["id", "by"] {
                if let Some(id) = operation.get(key).and_then(Value::as_str) {
                    claimed.insert(resolve_label(id, &labels, position, &location)?);
                }
            }
        }
    }

    // [[RFC-0002:C-APPLY-COMMAND]]: validate the resulting project before writing.
    let check = child.run(&["check".to_string()])?;
    if !check.status.success() {
        return Err(failed(
            format!(
                "The batch would leave the project invalid; nothing was written:\n{}",
                String::from_utf8_lossy(&check.stderr).trim()
            ),
            &location,
        ));
    }

    let files = staged_files(&staging_dir, &location)?;
    let changed: Vec<String> = files
        .iter()
        .filter_map(|relative| artifact_id(relative))
        .collect();
    if !op.is_preview() {
        let statuses = work_statuses(&project_root, &files);
        let dirs = staged_dirs(&staging_dir, &location)?;
        // Take the batch's claims before writing, so a claim another
        // workspace took meanwhile stops the batch. [[RFC-0010:C-ARTIFACT-CLAIM]]
        let mut claims = crate::registry::ClaimSession::begin(config, false);
        let claim_ids: Vec<&str> = claimed.iter().map(String::as_str).collect();
        claims.acquire(&claim_ids).map_err(|diagnostic| {
            failed(
                format!("{}; nothing was written", diagnostic.message),
                &location,
            )
        })?;
        if let Err(err) = commit(&staging_dir, &project_root, &files, &dirs) {
            claims.release_acquired();
            return Err(err);
        }
        for warning in claims.into_warnings() {
            eprintln!("{warning}");
        }
        record_presence(config, &project_root, &statuses);
        if !output_json {
            let _ = std::io::stdout().write_all(&messages);
        }
        for note in &notes {
            eprintln!("{note}");
        }
    }

    if output_json {
        let document = serde_json::json!({ "created": labels, "changed": changed });
        println!(
            "{}",
            serde_json::to_string_pretty(&document).unwrap_or_default()
        );
    } else {
        let verb = if op.is_preview() {
            "Would change"
        } else {
            "Changed"
        };
        println!(
            "{verb} {} artifact(s): {}",
            changed.len(),
            changed.join(", ")
        );
    }
    Ok(vec![])
}

fn absolute(path: &Path) -> PathBuf {
    std::path::absolute(path).unwrap_or_else(|_| path.to_path_buf())
}

fn project_root(config: &Config) -> PathBuf {
    config
        .gov_root
        .parent()
        .map(Path::to_path_buf)
        .unwrap_or_else(|| config.gov_root.clone())
}

/// Real runs stage under the project's ignored `.govctl/` directory.
fn staging_parent(root: &Path) -> DiagnosticResult<PathBuf> {
    let dir = root.join(".govctl").join("apply");
    std::fs::create_dir_all(&dir).map_err(|err| {
        Diagnostic::io_error("create staging directory", err, dir.display().to_string())
    })?;
    Ok(dir)
}

/// [[RFC-0002:C-APPLY-COMMAND]]: the syntax comes from the extension, or on
/// standard input from the content (a TOML document cannot begin with `{`).
fn read_batch(file: &Path, location: &str) -> DiagnosticResult<Value> {
    let from_stdin = file.as_os_str() == "-";
    let text = if from_stdin {
        let mut text = String::new();
        std::io::Read::read_to_string(&mut std::io::stdin(), &mut text)
            .map_err(|err| Diagnostic::io_error("read batch from standard input", err, location))?;
        text
    } else {
        String::new()
    };
    let format = if from_stdin {
        detect_format(&text)
    } else {
        match file.extension().and_then(|ext| ext.to_str()) {
            Some("toml") => BatchFormat::Toml,
            Some("json") => BatchFormat::Json,
            _ => {
                return Err(invalid(
                    "Cannot tell the batch file's syntax; name it .toml or .json",
                    location,
                ));
            }
        }
    };
    let text = if from_stdin {
        text
    } else {
        std::fs::read_to_string(file)
            .map_err(|err| Diagnostic::io_error("read batch file", err, location))?
    };
    match format {
        BatchFormat::Toml => toml::from_str::<Value>(&text)
            .map_err(|err| invalid(format!("Invalid TOML batch: {err}"), location)),
        BatchFormat::Json => serde_json::from_str::<Value>(&text)
            .map_err(|err| invalid(format!("Invalid JSON batch: {err}"), location)),
    }
}

/// JSON when the first non-whitespace character is `{`, otherwise TOML.
fn detect_format(text: &str) -> BatchFormat {
    if text.trim_start().starts_with('{') {
        BatchFormat::Json
    } else {
        BatchFormat::Toml
    }
}

fn validate_batch<'a>(
    batch: &'a Value,
    location: &str,
) -> DiagnosticResult<Vec<&'a Map<String, Value>>> {
    let schema: Value = serde_json::from_str(include_str!("../../gov/schema/apply.schema.json"))
        .map_err(|err| invalid(format!("Bundled batch schema is invalid: {err}"), location))?;
    let validator = jsonschema::validator_for(&schema).map_err(|err| {
        invalid(
            format!("Bundled batch schema does not compile: {err}"),
            location,
        )
    })?;
    if batch.get("format_version").and_then(Value::as_u64) != Some(SUPPORTED_FORMAT_VERSION) {
        return Err(invalid(
            format!("Unsupported batch format_version (supported: {SUPPORTED_FORMAT_VERSION})"),
            location,
        ));
    }
    let mut violations: Vec<String> = validator
        .iter_errors(batch)
        .map(|err| err.to_string())
        .collect();
    if !violations.is_empty() {
        violations.sort();
        violations.dedup();
        return Err(invalid(
            format!("Invalid batch: {}", violations.join("; ")),
            location,
        ));
    }
    let ops: Vec<&Map<String, Value>> = batch["ops"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_object)
        .collect();
    let mut labels = Vec::new();
    for (index, operation) in ops.iter().enumerate() {
        let position = index + 1;
        let command = operation["command"].as_str().unwrap_or_default();
        let words: Vec<&str> = command.split_whitespace().collect();
        let is_new =
            matches!(words.as_slice(), [resource, "new"] if NEW_RESOURCES.contains(resource));
        let is_edit =
            matches!(words.as_slice(), [resource, "edit"] if NEW_RESOURCES.contains(resource));
        if !(is_new || is_edit || LIFECYCLE.contains(&words.join(" ").as_str())) {
            return Err(invalid(
                format!(
                    "Operation {position}: '{command}' is not a new, edit, or lifecycle command"
                ),
                location,
            ));
        }
        for key in operation.keys() {
            if FORBIDDEN_KEYS.contains(&key.as_str()) {
                return Err(invalid(
                    format!("Operation {position}: '{key}' cannot appear in a batch"),
                    location,
                ));
            }
        }
        if let Some(label) = operation.get("label").and_then(Value::as_str) {
            if !is_new {
                return Err(invalid(
                    format!("Operation {position}: only new operations take a label"),
                    location,
                ));
            }
            if labels.contains(&label) {
                return Err(invalid(
                    format!("Operation {position}: label '{label}' is defined twice"),
                    location,
                ));
            }
            labels.push(label);
        }
        // No guard runs inside a batch: closing a Work Item needs a pass record.
        if words.join(" ") == "work move"
            && operation.get("status").and_then(Value::as_str) == Some("done")
            && !operation.contains_key("evidence")
        {
            return Err(invalid(
                format!(
                    "Operation {position}: work move to done needs evidence, because no guard runs inside a batch"
                ),
                location,
            ));
        }
    }
    Ok(ops)
}

fn resolve_label(
    value: &str,
    labels: &BTreeMap<String, String>,
    position: usize,
    location: &str,
) -> DiagnosticResult<String> {
    match value.strip_prefix('@') {
        Some(label) if !label.is_empty() => labels.get(label).cloned().ok_or_else(|| {
            invalid(
                format!("Operation {position}: '@{label}' does not name an earlier label"),
                location,
            )
        }),
        _ => Ok(value.to_string()),
    }
}

/// Find the clap argument a batch key names: an option by its long name, a
/// positional argument by the name `--help` shows (or its internal name).
fn find_argument<'c>(command: &'c clap::Command, key: &str) -> Option<&'c clap::Arg> {
    command
        .get_arguments()
        .find(|arg| match (arg.get_index(), arg.get_long()) {
            (Some(_), _) => {
                let normalized = key.replace('-', "_");
                arg.get_id().as_str() == normalized
                    || arg
                        .get_value_names()
                        .into_iter()
                        .flatten()
                        .any(|name| name.as_str().to_lowercase().replace('-', "_") == normalized)
            }
            (None, Some(long)) => long == key,
            (None, None) => false,
        })
}

/// The child process arguments for one operation: options first (as
/// `--name=value`, so values that start with `-` stay values), then `--` and
/// the positional arguments in their declared order.
fn operation_argv(
    operation: &Map<String, Value>,
    labels: &BTreeMap<String, String>,
    position: usize,
    location: &str,
) -> DiagnosticResult<Vec<String>> {
    let words: Vec<String> = operation["command"]
        .as_str()
        .unwrap_or_default()
        .split_whitespace()
        .map(str::to_string)
        .collect();
    let mut command = crate::cli::Cli::command();
    for word in &words {
        command = command.find_subcommand(word).cloned().ok_or_else(|| {
            invalid(
                format!(
                    "Operation {position}: unknown command '{}'",
                    words.join(" ")
                ),
                location,
            )
        })?;
    }
    // Positional indices are assigned when the command is built.
    command.build();
    let label_values = |key: &str| {
        ID_ARGUMENTS.contains(&key)
            || (["set", "add", "remove"].contains(&key)
                && operation
                    .get("path")
                    .and_then(Value::as_str)
                    .is_some_and(|path| ID_PATHS.contains(&path.split('[').next().unwrap_or(path))))
    };

    let mut options = Vec::new();
    let mut positionals: BTreeMap<usize, Vec<String>> = BTreeMap::new();
    let mut bound: BTreeSet<String> = BTreeSet::new();
    for (key, value) in operation {
        if key == "command" || key == "label" {
            continue;
        }
        let name = words.join(" ");
        let reject = |why: &str| invalid(format!("Operation {position}: {why}"), location);
        let arg = find_argument(&command, key)
            .ok_or_else(|| reject(&format!("'{name}' does not accept '{key}'")))?;
        if arg.is_global_set() {
            return Err(reject(&format!("'{key}' cannot appear in a batch")));
        }
        if !bound.insert(arg.get_id().to_string()) {
            return Err(reject(&format!(
                "'{key}' names an argument another key already gives"
            )));
        }
        let is_flag = matches!(arg.get_action(), ArgAction::SetTrue | ArgAction::SetFalse);
        let takes_many = matches!(arg.get_action(), ArgAction::Append)
            || arg
                .get_num_args()
                .is_some_and(|range| range.max_values() > 1);
        let scalar = |item: &Value| -> DiagnosticResult<String> {
            let text = match item {
                Value::String(text) => text.clone(),
                Value::Number(number) => number.to_string(),
                other => return Err(reject(&format!("'{key}' takes text, not {other}"))),
            };
            if label_values(key) {
                resolve_label(&text, labels, position, location)
            } else {
                Ok(text)
            }
        };
        let values: Vec<String> = match (value, is_flag) {
            (Value::Bool(_), true) => Vec::new(),
            (_, true) => {
                return Err(reject(&format!(
                    "'{key}' is a flag and takes true or false"
                )));
            }
            (Value::Bool(_), false) => {
                return Err(reject(&format!("'{key}' takes a value, not true or false")));
            }
            (Value::Array(items), false) if takes_many => {
                items.iter().map(&scalar).collect::<DiagnosticResult<_>>()?
            }
            (Value::Array(_), false) => {
                return Err(reject(&format!("'{key}' takes one value, not a list")));
            }
            (_, false) if matches!(arg.get_action(), ArgAction::Append) => {
                return Err(reject(&format!("'{key}' is repeatable and takes a list")));
            }
            (other, false) => vec![scalar(other)?],
        };
        match (arg.get_index(), arg.get_long()) {
            (Some(index), _) => positionals.entry(index).or_default().extend(values),
            (None, Some(long)) if is_flag => {
                if value.as_bool() == Some(true) {
                    options.push(format!("--{long}"));
                }
            }
            (None, Some(long)) => {
                options.extend(values.into_iter().map(|value| format!("--{long}={value}")))
            }
            (None, None) => return Err(reject(&format!("'{key}' cannot be given by name"))),
        }
    }
    let mut argv = words;
    argv.extend(options);
    argv.push("--".to_string());
    argv.extend(positionals.into_values().flatten());
    Ok(argv)
}

/// How batch operations run: from the caller's working directory, with
/// absolute paths, no standard input, and the staging environment.
struct Child<'a> {
    preview: bool,
    config_path: &'a Path,
    staging: &'a Path,
    root: &'a Path,
}

impl Child<'_> {
    fn run(&self, argv: &[String]) -> DiagnosticResult<std::process::Output> {
        let exe = std::env::current_exe()
            .map_err(|err| Diagnostic::io_error("locate govctl", err, "govctl"))?;
        let mut command = Command::new(exe);
        if self.preview {
            command.env(crate::staging::PREVIEW_ENV, "1");
        }
        command
            .arg("--config")
            .arg(self.config_path)
            .args(argv)
            .stdin(Stdio::null())
            .env(crate::staging::STAGING_ENV, self.staging)
            .env(crate::staging::ROOT_ENV, self.root)
            .env("NO_COLOR", "1")
            .output()
            .map_err(|err| Diagnostic::io_error("run batch operation", err, argv.join(" ")))
    }
}

fn walk(
    dir: &Path,
    base: &Path,
    files: &mut Vec<PathBuf>,
    dirs: &mut Vec<PathBuf>,
    location: &str,
) -> DiagnosticResult<()> {
    let entries = std::fs::read_dir(dir)
        .map_err(|err| Diagnostic::io_error("read staging directory", err, location))?;
    for entry in entries {
        let entry =
            entry.map_err(|err| Diagnostic::io_error("read staging directory", err, location))?;
        let path = entry.path();
        let relative = path
            .strip_prefix(base)
            .map(Path::to_path_buf)
            .unwrap_or_default();
        if path.is_dir() {
            dirs.push(relative);
            walk(&path, base, files, dirs, location)?;
        } else {
            files.push(relative);
        }
    }
    Ok(())
}

/// Project-relative paths of every file in the staging directory. Any read
/// error aborts the batch rather than committing part of it.
fn staged_files(staging: &Path, location: &str) -> DiagnosticResult<Vec<PathBuf>> {
    let (mut files, mut dirs) = (Vec::new(), Vec::new());
    walk(staging, staging, &mut files, &mut dirs, location)?;
    files.sort();
    Ok(files)
}

/// Project-relative paths of every directory in the staging directory, so
/// empty ones (such as a new RFC's `clauses/`) are committed too.
fn staged_dirs(staging: &Path, location: &str) -> DiagnosticResult<Vec<PathBuf>> {
    let (mut files, mut dirs) = (Vec::new(), Vec::new());
    walk(staging, staging, &mut files, &mut dirs, location)?;
    dirs.sort();
    Ok(dirs)
}

/// The ID of the artifact a `new` operation created: the new artifact file of
/// the operation's resource kind.
fn created_id(
    staging: &Path,
    before: &[PathBuf],
    argv: &[String],
    location: &str,
) -> DiagnosticResult<Option<String>> {
    let resource = argv.first().map(String::as_str).unwrap_or_default();
    Ok(staged_files(staging, location)?
        .into_iter()
        .filter(|path| !before.contains(path))
        .filter_map(|path| artifact_id(&path).map(|id| (path, id)))
        .find(|(path, id)| match resource {
            "rfc" => path.ends_with("rfc.toml"),
            "clause" => id.contains(':'),
            "adr" => id.starts_with("ADR-"),
            "work" => id.starts_with("WI-"),
            "guard" => id.starts_with("GUARD-"),
            "conformance" => path
                .parent()
                .and_then(Path::file_name)
                .is_some_and(|name| name == "conformance"),
            _ => false,
        })
        .map(|(_, id)| id))
}

/// The artifact ID a governed file holds, from its ID-based path.
fn artifact_id(relative: &Path) -> Option<String> {
    let name = relative.file_stem()?.to_str()?;
    if relative.extension()? != "toml" {
        return None;
    }
    let parent = relative.parent()?;
    let parent_name = parent.file_name()?.to_str()?;
    if name == "rfc" {
        return crate::load::valid_rfc_id(parent_name).then(|| parent_name.to_string());
    }
    if parent_name == "clauses" {
        let rfc = parent.parent()?.file_name()?.to_str()?;
        return Some(format!("{rfc}:{name}"));
    }
    if ["adr", "work", "guard", "conformance"].contains(&parent_name) {
        return Some(name.to_string());
    }
    None
}

/// Write every staged file and directory to the project, restoring all of
/// them if any write fails.
fn commit(
    staging: &Path,
    root: &Path,
    files: &[PathBuf],
    dirs: &[PathBuf],
) -> DiagnosticResult<()> {
    let targets: Vec<PathBuf> = files.iter().map(|relative| root.join(relative)).collect();
    let target_refs: Vec<&Path> = targets.iter().map(PathBuf::as_path).collect();
    let mut created_dirs: Vec<PathBuf> = Vec::new();
    let result = crate::write::with_file_transaction(&target_refs, WriteOp::Execute, || {
        for relative in dirs {
            let dir = root.join(relative);
            if !dir.exists() {
                std::fs::create_dir_all(&dir).map_err(|err| {
                    Diagnostic::io_error("create directory", err, dir.display().to_string())
                })?;
                created_dirs.push(dir);
            }
        }
        for (relative, target) in files.iter().zip(&targets) {
            let staged = staging.join(relative);
            let content = std::fs::read_to_string(&staged).map_err(|err| {
                Diagnostic::io_error("read staged file", err, staged.display().to_string())
            })?;
            crate::write::write_file(target, &content, WriteOp::Execute, None)?;
        }
        Ok(())
    });
    if result.is_err() {
        // Files are restored by the transaction; remove directories it created.
        for dir in created_dirs.iter().rev() {
            let _ = std::fs::remove_dir(dir);
        }
    }
    result
}

/// Work Item status and title in the project before the commit and in staging
/// after it, for every staged Work Item: `(id, before, after, title)`.
fn work_statuses(
    root: &Path,
    files: &[PathBuf],
) -> Vec<(String, Option<String>, Option<String>, String)> {
    let read = |path: &Path| -> Option<(String, String)> {
        let value: toml::Value = toml::from_str(&std::fs::read_to_string(path).ok()?).ok()?;
        let govctl = value.get("govctl")?;
        Some((
            govctl.get("status")?.as_str()?.to_string(),
            govctl
                .get("title")
                .and_then(toml::Value::as_str)
                .unwrap_or_default()
                .to_string(),
        ))
    };
    files
        .iter()
        .filter(|relative| artifact_id(relative).is_some_and(|id| id.starts_with("WI-")))
        .filter_map(|relative| {
            let id = artifact_id(relative)?;
            let before = read(&root.join(relative)).map(|(status, _)| status);
            Some((id, before, None, relative.display().to_string()))
        })
        .collect()
}

/// Publish presence for Work Items that entered or left `active`, once the
/// batch's files are written. Reservations are written by the operations and
/// claims are taken before the commit. [[RFC-0010:C-PRESENCE]]
fn record_presence(
    config: &Config,
    root: &Path,
    statuses: &[(String, Option<String>, Option<String>, String)],
) {
    let mut warnings = Vec::new();
    let mut presence = crate::registry::PresenceSession::begin(config, false);
    for (id, before, _, relative) in statuses {
        let Ok(text) = std::fs::read_to_string(root.join(relative)) else {
            continue;
        };
        let Ok(value) = toml::from_str::<toml::Value>(&text) else {
            continue;
        };
        let govctl = value.get("govctl");
        let after = govctl
            .and_then(|g| g.get("status"))
            .and_then(toml::Value::as_str);
        let title = govctl
            .and_then(|g| g.get("title"))
            .and_then(toml::Value::as_str)
            .unwrap_or_default();
        match (before.as_deref() == Some("active"), after == Some("active")) {
            (false, true) => presence.register(id, title),
            (true, false) => presence.remove(id),
            _ => {}
        }
    }
    warnings.extend(presence.into_warnings());
    for warning in warnings {
        eprintln!("{warning}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn artifact_ids_follow_id_based_paths() {
        let cases = [
            ("gov/rfc/RFC-0001/rfc.toml", Some("RFC-0001")),
            (
                "gov/rfc/RFC-0001/clauses/C-LOGIN.toml",
                Some("RFC-0001:C-LOGIN"),
            ),
            ("gov/adr/ADR-0002.toml", Some("ADR-0002")),
            ("gov/work/WI-2026-01-01-001.toml", Some("WI-2026-01-01-001")),
            ("gov/guard/GUARD-X.toml", Some("GUARD-X")),
            ("gov/conformance/CASE-A.toml", Some("CASE-A")),
            ("gov/rfc/notes/rfc.toml", None),
            ("gov/work/README.md", None),
            ("gov/config.toml", None),
        ];
        for (path, expected) in cases {
            assert_eq!(artifact_id(Path::new(path)).as_deref(), expected, "{path}");
        }
    }

    #[test]
    fn created_ids_are_the_new_files_of_the_operations_kind()
    -> Result<(), Box<dyn std::error::Error>> {
        let staging = tempfile::tempdir()?;
        let write = |relative: &str| -> std::io::Result<()> {
            let path = staging.path().join(relative);
            std::fs::create_dir_all(path.parent().unwrap_or(staging.path()))?;
            std::fs::write(path, "x")
        };
        write("gov/rfc/RFC-0001/rfc.toml")?;
        let before = staged_files(staging.path(), "t")?;
        write("gov/rfc/RFC-0001/clauses/C-A.toml")?;
        write("gov/adr/ADR-0001.toml")?;
        let argv = |words: &[&str]| words.iter().map(|w| w.to_string()).collect::<Vec<_>>();
        assert_eq!(
            created_id(staging.path(), &before, &argv(&["clause", "new"]), "t")?.as_deref(),
            Some("RFC-0001:C-A")
        );
        assert_eq!(
            created_id(staging.path(), &before, &argv(&["adr", "new"]), "t")?.as_deref(),
            Some("ADR-0001")
        );
        assert_eq!(
            created_id(staging.path(), &before, &argv(&["rfc", "new"]), "t")?,
            None
        );
        assert_eq!(
            created_id(staging.path(), &before, &argv(&["work", "new"]), "t")?,
            None
        );
        Ok(())
    }

    #[test]
    fn batch_syntax_comes_from_the_extension_or_the_content()
    -> Result<(), Box<dyn std::error::Error>> {
        let dir = tempfile::tempdir()?;
        let toml_file = dir.path().join("b.toml");
        std::fs::write(&toml_file, "format_version = 1\nops = []\n")?;
        assert_eq!(read_batch(&toml_file, "b")?["format_version"], 1);
        let plain = dir.path().join("batch");
        std::fs::write(&plain, r#"{"format_version": 1, "ops": []}"#)?;
        assert!(read_batch(&plain, "b").is_err());
        assert_eq!(detect_format("  \n{\"a\": 1}"), BatchFormat::Json);
        assert_eq!(
            detect_format("# comment\nformat_version = 1"),
            BatchFormat::Toml
        );
        assert!(read_batch(&dir.path().join("missing.toml"), "m").is_err());
        let bad = dir.path().join("bad.toml");
        std::fs::write(&bad, "not = = toml")?;
        assert!(read_batch(&bad, "bad").is_err());
        Ok(())
    }

    #[test]
    fn batches_with_invalid_structure_are_rejected() {
        let batches = [
            serde_json::json!({"format_version": 1}),
            serde_json::json!({"format_version": 1, "ops": [{"title": "no command"}]}),
            serde_json::json!({"format_version": 1, "ops": [{"command": "work new", "nested": {"a": 1}}]}),
            serde_json::json!({"format_version": 1, "ops": [], "extra": true}),
        ];
        for batch in &batches {
            assert!(validate_batch(batch, "b").is_err(), "{batch}");
        }
    }
}
