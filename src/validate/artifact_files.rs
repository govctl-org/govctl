//! ADR and Work Item file-name validation per [[RFC-0002:C-ARTIFACT-FILE]].

use super::ValidationResult;
use crate::config::Config;
use crate::diagnostic::{Diagnostic, DiagnosticCode};
use crate::model::ProjectIndex;
use std::path::Path;

/// From schema version 6, each ADR and Work Item file is named `{id}.toml`.
pub(super) fn validate_artifact_file_names(
    index: &ProjectIndex,
    config: &Config,
    result: &mut ValidationResult,
) {
    if config.schema.version < 6 {
        return;
    }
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
    for (code, kind, id, path) in adrs.chain(work) {
        if path.file_stem().and_then(|stem| stem.to_str()) == Some(id) {
            continue;
        }
        result.diagnostics.push(Diagnostic::new(
            code,
            format!(
                "{kind} {id} must be stored in {}",
                config.display_path(&expected_path(path, id)).display()
            ),
            config.display_path(path).display().to_string(),
        ));
    }
}

fn expected_path(path: &Path, id: &str) -> std::path::PathBuf {
    path.with_file_name(format!("{id}.toml"))
}
