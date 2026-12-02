//! ADR, Work Item, and Guard file-name validation per [[RFC-0002:C-ARTIFACT-FILE]].

use super::ValidationResult;
use crate::config::Config;
use crate::diagnostic::{Diagnostic, DiagnosticCode};
use crate::model::{GuardEntry, ProjectIndex};
use std::path::Path;

/// From schema version 6, each ADR and Work Item file is named `{id}.toml`.
pub(super) fn validate_artifact_file_names(
    index: &ProjectIndex,
    config: &Config,
    result: &mut ValidationResult,
) {
    let adrs = index.adrs.iter().map(|adr| {
        (
            DiagnosticCode::E0301AdrSchemaInvalid,
            "ADR",
            adr.meta().id.as_str(),
            adr.path.as_path(),
        )
    });
    let work = index.work_items.iter().map(|item| {
        (
            DiagnosticCode::E0401WorkSchemaInvalid,
            "Work Item",
            item.meta().id.as_str(),
            item.path.as_path(),
        )
    });
    result
        .diagnostics
        .extend(file_name_diagnostics(config, adrs.chain(work)));
}

/// From schema version 6, each Guard file is named `{id}.toml`. Guards are
/// loaded outside the project index, so `govctl check` calls this directly.
pub(crate) fn validate_guard_file_names(config: &Config, guards: &[GuardEntry]) -> Vec<Diagnostic> {
    file_name_diagnostics(
        config,
        guards.iter().map(|guard| {
            (
                DiagnosticCode::E1001GuardSchemaInvalid,
                "Guard",
                guard.meta().id.as_str(),
                guard.path.as_path(),
            )
        }),
    )
}

fn file_name_diagnostics<'a>(
    config: &Config,
    artifacts: impl Iterator<Item = (DiagnosticCode, &'static str, &'a str, &'a Path)>,
) -> Vec<Diagnostic> {
    if config.schema.version < crate::cmd::migrate::ARTIFACT_FILE_NAME_SCHEMA_VERSION {
        return vec![];
    }
    artifacts
        .filter(|(_, _, id, path)| path.file_stem().and_then(|stem| stem.to_str()) != Some(id))
        .map(|(code, kind, id, path)| {
            Diagnostic::new(
                code,
                format!(
                    "{kind} {id} must be stored in {}",
                    config.display_string(&path.with_file_name(format!("{id}.toml")))
                ),
                config.display_string(path),
            )
        })
        .collect()
}
