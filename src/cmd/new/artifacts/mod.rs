//! Artifact creation helpers for the `new` command.

pub(crate) mod adr;
mod clause;
pub(crate) mod rfc;
pub(crate) mod work;

use crate::NewTarget;
use crate::config::Config;
use crate::diagnostic::{Diagnostic, DiagnosticCode, DiagnosticResult, Diagnostics};
use crate::schema::{ArtifactSchema, validate_toml_value, with_schema_header};
use crate::write::{WriteOp, write_file};
use serde::Serialize;
use std::path::Path;

pub(super) fn write_new_artifact_toml<T: Serialize>(
    config: &Config,
    path: &Path,
    value: &T,
    schema: ArtifactSchema,
    schema_error: DiagnosticCode,
    label: &str,
    op: WriteOp,
) -> DiagnosticResult<()> {
    let content = render_new_artifact_toml(config, path, value, schema, schema_error, label)?;
    write_file(path, &content, op, Some(&config.display_path(path)))
}

/// Like [`write_new_artifact_toml`], but fails when any entry already occupies
/// `path`, including a dangling symlink. [[RFC-0002:C-ARTIFACT-FILE]]
pub(crate) fn write_new_artifact_toml_exclusive<T: Serialize>(
    config: &Config,
    path: &Path,
    value: &T,
    schema: ArtifactSchema,
    schema_error: DiagnosticCode,
    label: &str,
    op: WriteOp,
) -> DiagnosticResult<()> {
    if path.symlink_metadata().is_ok() {
        let mut kind = label.to_string();
        if let Some(first) = kind.get_mut(..1) {
            first.make_ascii_uppercase();
        }
        return Err(Diagnostic::new(
            schema_error,
            format!("{kind} file already exists: {}", path.display()),
            config.display_string(path),
        ));
    }
    let content = render_new_artifact_toml(config, path, value, schema, schema_error, label)?;
    crate::write::write_file_create_new(path, &content, op, Some(&config.display_path(path)))
}

fn render_new_artifact_toml<T: Serialize>(
    config: &Config,
    path: &Path,
    value: &T,
    schema: ArtifactSchema,
    schema_error: DiagnosticCode,
    label: &str,
) -> DiagnosticResult<String> {
    let display_path = config.display_path(path);
    let body = toml::to_string_pretty(value).map_err(|err| {
        Diagnostic::new(
            schema_error,
            format!("Failed to serialize {label} TOML: {err}"),
            display_path.display().to_string(),
        )
    })?;
    let raw = toml::from_str(&body).map_err(|err| {
        Diagnostic::new(
            schema_error,
            format!("Failed to normalize {label} TOML: {err}"),
            display_path.display().to_string(),
        )
    })?;
    validate_toml_value(schema, config, path, &raw)?;
    Ok(with_schema_header(schema, &body))
}

/// Create a new artifact.
pub fn create(config: &Config, target: &NewTarget, op: WriteOp) -> DiagnosticResult<Diagnostics> {
    match target {
        NewTarget::Rfc { title, id, tags } => rfc::create(config, title, id.as_deref(), tags, op),
        NewTarget::Clause {
            clause_id,
            title,
            section,
            kind,
            tags,
        } => clause::create(config, clause_id, title, section, *kind, tags, op),
        NewTarget::Adr { title, tags } => adr::create(config, title, tags, op),
        NewTarget::Work {
            title,
            active,
            tags,
        } => work::create(config, title, *active, tags, op),
    }
}
