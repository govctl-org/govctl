//! `govctl apply`: a batch of existing commands applied as one unit.
//! [[RFC-0002:C-APPLY-COMMAND]] [[ADR-0081]]
//!
//! Each operation runs as a child govctl process whose artifact reads and
//! writes go through a staging directory (see `crate::staging`), so later
//! operations see earlier changes while the project stays untouched. The
//! resulting state is validated with `govctl check` in the same staging view,
//! and only then are the staged files written to the project, all or nothing.

use crate::config::Config;
use crate::diagnostic::{Diagnostic, DiagnosticCode, DiagnosticResult, Diagnostics};
use crate::write::WriteOp;
use clap::CommandFactory;
use serde_json::{Map, Value};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Command;

/// Batch file versions this binary applies.
pub const SUPPORTED_FORMAT_VERSION: u64 = 1;

/// Input syntax of a batch file.
#[derive(clap::ValueEnum, Clone, Copy, Debug, PartialEq, Eq)]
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
const FORBIDDEN_KEYS: &[&str] = &["config", "dry-run", "dry_run", "stdin", "help"];

fn invalid(message: impl Into<String>, location: &str) -> Diagnostic {
    Diagnostic::new(DiagnosticCode::E1111ApplyBatchInvalid, message, location)
}

pub fn apply(
    config: &Config,
    file: &Path,
    format: Option<BatchFormat>,
    output_json: bool,
    op: WriteOp,
) -> DiagnosticResult<Diagnostics> {
    let location = file.display().to_string();
    let batch = read_batch(file, format, &location)?;
    let ops = validate_batch(&batch, &location)?;
    let project_root = project_root(config);

    let staging = tempfile::Builder::new()
        .prefix("apply-")
        .tempdir_in(staging_parent(config)?)
        .map_err(|err| Diagnostic::io_error("create staging directory", err, &location))?;

    let mut labels: BTreeMap<String, String> = BTreeMap::new();
    for (index, operation) in ops.iter().enumerate() {
        let position = index + 1;
        let argv = operation_argv(operation, &labels, position, &location)?;
        let before = staged_files(staging.path());
        let result = run_child(config, staging.path(), &project_root, &argv, op)?;
        if !result.status.success() {
            return Err(invalid(
                format!(
                    "Operation {position} ({}) failed; nothing was written:\n{}",
                    argv.join(" "),
                    String::from_utf8_lossy(&result.stderr).trim()
                ),
                &location,
            ));
        }
        if !output_json {
            print!("{}", String::from_utf8_lossy(&result.stdout));
        }
        if let Some(label) = operation.get("label").and_then(Value::as_str) {
            let created = created_id(staging.path(), &before, &argv).ok_or_else(|| {
                invalid(
                    format!("Operation {position} created no artifact for label '{label}'"),
                    &location,
                )
            })?;
            labels.insert(label.to_string(), created);
        }
    }

    // [[RFC-0002:C-APPLY-COMMAND]]: validate the resulting project before writing.
    let check = run_child(
        config,
        staging.path(),
        &project_root,
        &["check".to_string()],
        op,
    )?;
    if !check.status.success() {
        return Err(invalid(
            format!(
                "The batch would leave the project invalid; nothing was written:\n{}",
                String::from_utf8_lossy(&check.stderr).trim()
            ),
            &location,
        ));
    }

    let files = staged_files(staging.path());
    let changed: Vec<String> = files
        .iter()
        .filter_map(|relative| artifact_id(relative))
        .collect();
    if !op.is_preview() {
        commit(staging.path(), &project_root, &files)?;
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

fn project_root(config: &Config) -> PathBuf {
    config
        .gov_root
        .parent()
        .map(Path::to_path_buf)
        .unwrap_or_else(|| config.gov_root.clone())
}

/// Staging lives under the project's ignored `.govctl/` directory.
fn staging_parent(config: &Config) -> DiagnosticResult<PathBuf> {
    let dir = project_root(config).join(".govctl").join("apply");
    std::fs::create_dir_all(&dir).map_err(|err| {
        Diagnostic::io_error("create staging directory", err, dir.display().to_string())
    })?;
    Ok(dir)
}

fn read_batch(file: &Path, format: Option<BatchFormat>, location: &str) -> DiagnosticResult<Value> {
    let from_stdin = file.as_os_str() == "-";
    let format = match (format, from_stdin) {
        (Some(format), _) => format,
        (None, true) => {
            return Err(invalid(
                "Reading a batch from standard input requires --format",
                location,
            ));
        }
        (None, false) => match file.extension().and_then(|ext| ext.to_str()) {
            Some("toml") => BatchFormat::Toml,
            Some("json") => BatchFormat::Json,
            _ => {
                return Err(invalid(
                    "Cannot tell the batch file's syntax; name it .toml or .json, or give --format",
                    location,
                ));
            }
        },
    };
    let text = if from_stdin {
        let mut text = String::new();
        std::io::Read::read_to_string(&mut std::io::stdin(), &mut text)
            .map_err(|err| Diagnostic::io_error("read batch from standard input", err, location))?;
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
    } // Positional indices are assigned when the command is built.
    command.build();

    let resolve = |value: &str| -> DiagnosticResult<String> {
        match value.strip_prefix('@') {
            Some(label) if !label.is_empty() && !label.starts_with('@') => {
                labels.get(label).cloned().ok_or_else(|| {
                    invalid(
                        format!("Operation {position}: '@{label}' does not name an earlier label"),
                        location,
                    )
                })
            }
            _ => Ok(value.to_string()),
        }
    };
    let scalar = |value: &Value| -> DiagnosticResult<String> {
        match value {
            Value::String(text) => resolve(text),
            Value::Number(number) => Ok(number.to_string()),
            _ => Err(invalid(
                format!("Operation {position}: unsupported argument value {value}"),
                location,
            )),
        }
    };

    let mut options = Vec::new();
    let mut positionals: BTreeMap<usize, Vec<String>> = BTreeMap::new();
    for (key, value) in operation {
        if key == "command" || key == "label" {
            continue;
        }
        let arg = command
            .get_arguments()
            .find(|arg| {
                // A positional argument's documented name is the one --help shows.
                let key = key.replace('-', "_");
                arg.get_id().as_str() == key
                    || arg.get_long() == Some(key.replace('_', "-").as_str())
                    || arg.get_value_names().into_iter().flatten().any(|name| {
                        arg.get_index().is_some()
                            && name.as_str().to_lowercase().replace('-', "_") == key
                    })
            })
            .ok_or_else(|| {
                invalid(
                    format!(
                        "Operation {position}: '{}' does not accept '{key}'",
                        words.join(" ")
                    ),
                    location,
                )
            })?;
        if arg.is_global_set() {
            return Err(invalid(
                format!("Operation {position}: '{key}' cannot appear in a batch"),
                location,
            ));
        }
        let values: Vec<String> = match value {
            Value::Array(items) => items.iter().map(&scalar).collect::<DiagnosticResult<_>>()?,
            Value::Bool(_) => Vec::new(),
            other => vec![scalar(other)?],
        };
        match (arg.get_index(), arg.get_long()) {
            (Some(index), _) => positionals.entry(index).or_default().extend(values),
            (None, Some(long)) => match value {
                Value::Bool(true) => options.push(format!("--{long}")),
                Value::Bool(false) => {}
                _ => options.extend(values.into_iter().map(|value| format!("--{long}={value}"))),
            },
            (None, None) => {
                return Err(invalid(
                    format!("Operation {position}: '{key}' cannot be given by name"),
                    location,
                ));
            }
        }
    }
    let mut argv = words;
    argv.extend(options);
    argv.push("--".to_string());
    argv.extend(positionals.into_values().flatten());
    Ok(argv)
}

fn run_child(
    config: &Config,
    staging: &Path,
    root: &Path,
    argv: &[String],
    op: WriteOp,
) -> DiagnosticResult<std::process::Output> {
    let exe = std::env::current_exe()
        .map_err(|err| Diagnostic::io_error("locate govctl", err, "govctl"))?;
    let mut command = Command::new(exe);
    if op.is_preview() {
        command.env(crate::staging::PREVIEW_ENV, "1");
    }
    command
        .arg("--config")
        .arg(config.config_path())
        .args(argv)
        .current_dir(root)
        .env(crate::staging::STAGING_ENV, staging)
        .env(crate::staging::ROOT_ENV, root)
        .env("NO_COLOR", "1")
        .output()
        .map_err(|err| Diagnostic::io_error("run batch operation", err, argv.join(" ")))
}

/// Project-relative paths of every file in the staging directory.
fn staged_files(staging: &Path) -> Vec<PathBuf> {
    fn walk(dir: &Path, base: &Path, out: &mut Vec<PathBuf>) {
        for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
            let path = entry.path();
            if path.is_dir() {
                walk(&path, base, out);
            } else if let Ok(relative) = path.strip_prefix(base) {
                out.push(relative.to_path_buf());
            }
        }
    }
    let mut files = Vec::new();
    walk(staging, staging, &mut files);
    files.sort();
    files
}

/// The ID of the artifact a `new` operation created: the new artifact file of
/// the operation's resource kind.
fn created_id(staging: &Path, before: &[PathBuf], argv: &[String]) -> Option<String> {
    let resource = argv.first()?.as_str();
    staged_files(staging)
        .into_iter()
        .filter(|path| !before.contains(path))
        .filter_map(|path| artifact_id(&path).map(|id| (path, id)))
        .find(|(path, id)| match resource {
            "rfc" => path.ends_with("rfc.toml"),
            "clause" => id.contains(':'),
            "adr" => id.starts_with("ADR-"),
            "work" => id.starts_with("WI-"),
            "guard" => id.starts_with("GUARD-"),
            "conformance" => {
                path.starts_with("gov/conformance")
                    || path.components().any(|c| c.as_os_str() == "conformance")
            }
            _ => false,
        })
        .map(|(_, id)| id)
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

/// Write every staged file to the project, restoring all of them if any write
/// fails.
fn commit(staging: &Path, root: &Path, files: &[PathBuf]) -> DiagnosticResult<()> {
    let targets: Vec<PathBuf> = files.iter().map(|relative| root.join(relative)).collect();
    let target_refs: Vec<&Path> = targets.iter().map(PathBuf::as_path).collect();
    crate::write::with_file_transaction(&target_refs, WriteOp::Execute, || {
        for (relative, target) in files.iter().zip(&targets) {
            let staged = staging.join(relative);
            let content = std::fs::read_to_string(&staged).map_err(|err| {
                Diagnostic::io_error("read staged file", err, staged.display().to_string())
            })?;
            if let Some(parent) = target.parent() {
                std::fs::create_dir_all(parent).map_err(|err| {
                    Diagnostic::io_error("create directory", err, parent.display().to_string())
                })?;
            }
            crate::write::write_file(target, &content, WriteOp::Execute, None)?;
        }
        Ok(())
    })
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
        let before = staged_files(staging.path());
        write("gov/rfc/RFC-0001/clauses/C-A.toml")?;
        write("gov/adr/ADR-0001.toml")?;
        let argv = |words: &[&str]| words.iter().map(|w| w.to_string()).collect::<Vec<_>>();
        assert_eq!(
            created_id(staging.path(), &before, &argv(&["clause", "new"])).as_deref(),
            Some("RFC-0001:C-A")
        );
        assert_eq!(
            created_id(staging.path(), &before, &argv(&["adr", "new"])).as_deref(),
            Some("ADR-0001")
        );
        assert_eq!(
            created_id(staging.path(), &before, &argv(&["rfc", "new"])),
            None
        );
        assert_eq!(
            created_id(staging.path(), &before, &argv(&["work", "new"])),
            None
        );
        Ok(())
    }

    #[test]
    fn batch_syntax_comes_from_the_flag_or_the_extension() -> Result<(), Box<dyn std::error::Error>>
    {
        let dir = tempfile::tempdir()?;
        let toml_file = dir.path().join("b.toml");
        std::fs::write(&toml_file, "format_version = 1\nops = []\n")?;
        assert_eq!(read_batch(&toml_file, None, "b")?["format_version"], 1);
        let plain = dir.path().join("batch");
        std::fs::write(&plain, r#"{"format_version": 1, "ops": []}"#)?;
        assert!(read_batch(&plain, None, "b").is_err());
        assert_eq!(
            read_batch(&plain, Some(BatchFormat::Json), "b")?["format_version"],
            1
        );
        assert!(read_batch(Path::new("-"), None, "-").is_err());
        assert!(read_batch(&dir.path().join("missing.toml"), None, "m").is_err());
        let bad = dir.path().join("bad.toml");
        std::fs::write(&bad, "not = = toml")?;
        assert!(read_batch(&bad, None, "bad").is_err());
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
