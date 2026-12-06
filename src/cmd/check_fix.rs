//! `govctl check --fix`: rewrite bare artifact IDs into inline references.
//! [[RFC-0002:C-CHECK-POLICY]]
//!
//! The rewrites come from the W0112 findings of `check`, so only IDs that name
//! an existing artifact where the reference hierarchy allows them are touched.
//! They are applied as one `govctl apply` batch: all or nothing, with the same
//! validation and `--dry-run` behavior.

use crate::config::Config;
use crate::diagnostic::{Diagnostic, DiagnosticCode, DiagnosticResult};
use crate::write::WriteOp;
use std::collections::BTreeMap;
use std::process::{Command, Stdio};

/// One field to rewrite: the artifact ID and edit path, and the IDs to wrap.
type Fixes = BTreeMap<(String, String), Vec<String>>;

pub fn fix(config: &Config, op: WriteOp) -> DiagnosticResult<()> {
    // Hold the lock from reading the fields until the rewrites are written, so
    // no other writer can change a field in between. [[RFC-0004]]
    let _lock = crate::lock::acquire_gov_lock(config)?;
    let (diagnostics, _) = crate::cmd::check::collect_diagnostics(config)?;
    let mut fixes: Fixes = BTreeMap::new();
    for diagnostic in diagnostics
        .iter()
        .filter(|d| d.code == DiagnosticCode::W0112BareArtifactReference)
    {
        match finding(&diagnostic.message) {
            Some((id, path, target)) => {
                let targets = fixes.entry((id, path)).or_default();
                if !targets.contains(&target) {
                    targets.push(target);
                }
            }
            None => eprintln!("cannot fix automatically: {}", diagnostic.message),
        }
    }

    let mut ops = Vec::new();
    let mut report = Vec::new();
    for ((id, path), targets) in &fixes {
        let kind = crate::model::ArtifactKind::from_id(id)
            .map(|k| k.as_str())
            .unwrap_or("work");
        let current = get_field(config, kind, id, path)?;
        let rewritten = wrap_bare_ids(&current, targets);
        if rewritten != current {
            report.push(format!("{id} {path}: {}", targets.join(", ")));
            ops.push(serde_json::json!({
                "command": format!("{kind} edit"),
                "id": id,
                "path": path,
                "set": rewritten,
            }));
        }
    }
    if ops.is_empty() {
        println!("No bare artifact references to fix");
        return Ok(());
    }
    let batch = serde_json::json!({ "format_version": 1, "ops": ops });
    let file = tempfile::Builder::new()
        .suffix(".json")
        .tempfile()
        .map_err(|err| Diagnostic::io_error("create fix batch", err, "check --fix"))?;
    std::fs::write(file.path(), batch.to_string())
        .map_err(|err| Diagnostic::io_error("write fix batch", err, "check --fix"))?;
    // Run the batch in this process, which already holds the lock.
    crate::cmd::apply::apply_with_lock(config, file.path(), false, op, true).map_err(
        |diagnostic| {
            Diagnostic::new(
                DiagnosticCode::E1502ApplyOperationFailed,
                format!(
                    "check --fix could not apply its rewrites; nothing was written: {}",
                    diagnostic.message
                ),
                "check --fix",
            )
        },
    )?;
    // Report only once the rewrites are written (or previewed).
    let verb = if op.is_preview() {
        "Would fix"
    } else {
        "Fixed"
    };
    for line in &report {
        println!("{verb} {line}");
    }
    Ok(())
}

/// `(artifact ID, edit path, target ID)` from a W0112 message, or `None` for
/// fields `--fix` does not rewrite (such as released changelog entries).
fn finding(message: &str) -> Option<(String, String, String)> {
    let rest = message.strip_prefix("Artifact '")?;
    let (owner, rest) = rest.split_once("' ")?;
    let (field, rest) = rest.split_once(" line ")?;
    let target = rest
        .split_once("mentions known artifact ID ")?
        .1
        .split_whitespace()
        .next()?;
    let (id, path) = match field.split_once(" content.") {
        Some((clause, path)) => (format!("{owner}:{clause}"), path.to_string()),
        None => (
            owner.to_string(),
            field.strip_prefix("content.")?.to_string(),
        ),
    };
    Some((id, path, target.to_string()))
}

/// Wrap each bare occurrence of `targets` in `[[...]]`. An occurrence already
/// inside `[[...]]`, or part of a longer identifier, is left alone.
pub(crate) fn wrap_bare_ids(text: &str, targets: &[String]) -> String {
    let mut result = text.to_string();
    for target in targets {
        let mut out = String::with_capacity(result.len());
        let mut rest = result.as_str();
        let mut consumed = 0usize;
        while let Some(found) = rest.find(target.as_str()) {
            let start = consumed + found;
            let end = start + target.len();
            let before = &result[..start];
            let after = &result[end..];
            let id_char = |c: char| c.is_ascii_alphanumeric() || c == '-' || c == '_';
            let clause_suffix = after
                .strip_prefix(':')
                .is_some_and(|rest| rest.starts_with("C-"));
            let clause_prefix = before.ends_with(':')
                && before
                    .strip_suffix(':')
                    .and_then(|rest| rest.chars().last())
                    .is_some_and(id_char);
            let bracketed = before.ends_with("[[")
                || before.chars().last().is_some_and(id_char)
                || after.chars().next().is_some_and(id_char)
                || clause_suffix
                || clause_prefix;
            out.push_str(&rest[..found]);
            if bracketed {
                out.push_str(target);
            } else {
                out.push_str(&format!("[[{target}]]"));
            }
            consumed = end;
            rest = &result[end..];
        }
        out.push_str(rest);
        result = out;
    }
    result
}

fn govctl(config: &Config, args: &[String]) -> DiagnosticResult<std::process::Output> {
    let exe = std::env::current_exe()
        .map_err(|err| Diagnostic::io_error("locate govctl", err, "govctl"))?;
    let config_path =
        std::path::absolute(config.config_path()).unwrap_or_else(|_| config.config_path());
    Command::new(exe)
        .arg("--config")
        .arg(config_path)
        .args(args)
        .stdin(Stdio::null())
        .env("NO_COLOR", "1")
        .output()
        .map_err(|err| Diagnostic::io_error("run govctl", err, args.join(" ")))
}

fn get_field(config: &Config, kind: &str, id: &str, path: &str) -> DiagnosticResult<String> {
    let args = vec![
        kind.to_string(),
        "get".to_string(),
        id.to_string(),
        path.to_string(),
        "-o".to_string(),
        "json".to_string(),
    ];
    let output = govctl(config, &args)?;
    if !output.status.success() {
        return Err(Diagnostic::new(
            DiagnosticCode::E0903UnexpectedError,
            format!(
                "cannot read {id} {path}: {}",
                String::from_utf8_lossy(&output.stderr).trim()
            ),
            id,
        ));
    }
    let text = String::from_utf8_lossy(&output.stdout);
    Ok(serde_json::from_str::<String>(text.trim())
        .unwrap_or_else(|_| text.trim_end_matches('\n').to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bare_ids_are_wrapped_and_existing_references_kept() {
        // Built at runtime so the source scan sees no inline reference here.
        let adr = format!("ADR-{}", 9001);
        let rfc = format!("RFC-{}", 9002);
        let wrapped = |id: &str| format!("[{}{id}{}]", "[", "]");
        let text = format!(
            "See {adr} and {}, {rfc}: summary, {rfc}:C-X, {rfc}1.",
            wrapped(&adr)
        );
        let expected = format!(
            "See {} and {}, {}: summary, {rfc}:C-X, {rfc}1.",
            wrapped(&adr),
            wrapped(&adr),
            wrapped(&rfc)
        );
        assert_eq!(wrap_bare_ids(&text, &[adr.clone(), rfc.clone()]), expected);
        assert_eq!(
            wrap_bare_ids(&format!("See {rfc}:C-X"), &["C-X".to_string()]),
            format!("See {rfc}:C-X")
        );
    }

    #[test]
    fn findings_map_to_edit_paths() {
        let work = "Artifact 'WI-2026-01-01-001' content.notes[2] line 1 mentions known artifact ID ADR-9001 without [[...]]";
        assert_eq!(
            finding(work),
            Some((
                "WI-2026-01-01-001".into(),
                "notes[2]".into(),
                "ADR-9001".into()
            ))
        );
        let clause = "Artifact 'RFC-0001' C-X content.text line 3 mentions known artifact ID RFC-0002 without";
        assert_eq!(
            finding(clause),
            Some(("RFC-0001:C-X".into(), "text".into(), "RFC-0002".into()))
        );
        assert_eq!(
            finding(
                "Artifact 'RFC-0001' changelog[0].notes line 1 mentions known artifact ID RFC-0002"
            ),
            None
        );
    }
}
