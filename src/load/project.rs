use super::ProjectLoadResult;
use super::rfc::load_rfcs_with_warnings;
use crate::config::Config;
use crate::diagnostic::Diagnostic;
use crate::model::ProjectIndex;

/// Load the full project index. Fails, naming every unloadable artifact file,
/// when any file cannot be loaded. [[RFC-0002:C-ARTIFACT-LOADING]]
pub fn load_project(config: &Config) -> Result<ProjectIndex, Vec<Diagnostic>> {
    let result = load_project_with_warnings(config)?;
    if result.warnings.is_empty() {
        Ok(result.index)
    } else {
        Err(result.warnings)
    }
}

/// Load the project index from every file that loads, plus a diagnostic for
/// each artifact file that cannot. Only callers that report those diagnostics,
/// such as `govctl check`, may use the partial index.
pub fn load_project_with_warnings(config: &Config) -> Result<ProjectLoadResult, Vec<Diagnostic>> {
    reject_unmigrated_conformance(config).map_err(|error| vec![error])?;
    let mut index = ProjectIndex::default();
    let mut errors = Vec::new();
    let mut warnings = Vec::new();

    match load_rfcs_with_warnings(config) {
        Ok((rfcs, failures)) => {
            index.rfcs = rfcs;
            warnings.extend(failures);
        }
        Err(e) => errors.push(e.into()),
    }

    match crate::parse::load_adrs_with_warnings(config) {
        Ok(result) => {
            index.adrs = result.items;
            warnings.extend(result.warnings);
        }
        Err(e) => errors.push(e),
    }

    match crate::parse::load_work_items_with_warnings(config) {
        Ok(result) => {
            index.work_items = result.items;
            warnings.extend(result.warnings);
        }
        Err(e) => errors.push(e),
    }

    match crate::parse::load_conformance_cases_with_warnings(config) {
        Ok(result) => {
            index.conformance_cases = result.items;
            warnings.extend(result.warnings);
        }
        Err(e) => errors.push(e),
    }

    if errors.is_empty() {
        Ok(ProjectLoadResult { index, warnings })
    } else {
        // Keep every per-file failure alongside the fatal ones.
        errors.extend(warnings);
        Err(errors)
    }
}

pub(crate) fn reject_unmigrated_conformance(
    config: &Config,
) -> crate::diagnostic::DiagnosticResult<()> {
    if config.schema.version < crate::cmd::migrate::CONFORMANCE_SCHEMA_VERSION
        && conformance_files_present(config)?
    {
        return Err(Diagnostic::new(
            crate::diagnostic::DiagnosticCode::E0505MigrationRequired,
            "Schema version 3 cannot load Conformance Cases. Run `govctl migrate`.",
            config
                .display_path(&config.conformance_dir())
                .display()
                .to_string(),
        ));
    }
    Ok(())
}

fn conformance_files_present(config: &Config) -> Result<bool, Diagnostic> {
    let dir = config.conformance_dir();
    let entries = match std::fs::read_dir(&dir) {
        Ok(entries) => entries,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(false),
        Err(error) => {
            return Err(Diagnostic::io_error(
                "read Conformance Case directory",
                error,
                config.display_path(&dir).display().to_string(),
            ));
        }
    };
    for entry in entries {
        let entry = entry.map_err(|error| {
            Diagnostic::io_error(
                "read Conformance Case directory entry",
                error,
                config.display_path(&dir).display().to_string(),
            )
        })?;
        if entry
            .path()
            .extension()
            .is_some_and(|extension| extension == "toml")
        {
            return Ok(true);
        }
    }
    Ok(false)
}
