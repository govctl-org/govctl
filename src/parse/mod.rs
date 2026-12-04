//! TOML parsing for ADR, Work Item, Guard, Conformance Case, and Release files.

mod toml_io;
mod work_write;

use crate::config::Config;
use crate::diagnostic::{Diagnostic, DiagnosticCode};
use crate::model::{
    AdrEntry, AdrSpec, ConformanceEntry, ConformanceSpec, GuardEntry, GuardSpec, ReleasesFile,
    WorkItemEntry, WorkItemSpec,
};
use crate::schema::ArtifactSchema;
use crate::write::WriteOp;
use std::path::Path;

/// Result of loading items: successfully loaded items plus a diagnostic for
/// each file that could not be loaded.
pub struct LoadResult<T> {
    pub items: Vec<T>,
    pub warnings: Vec<Diagnostic>,
}

impl<T> LoadResult<T> {
    /// The items, or an error naming every file that could not be loaded.
    /// [[RFC-0002:C-ARTIFACT-LOADING]]
    pub fn into_complete(self) -> Result<Vec<T>, Diagnostic> {
        match combine_load_failures(self.warnings) {
            Some(failure) => Err(failure),
            None => Ok(self.items),
        }
    }
}

/// One diagnostic that names every unloadable file, or `None` when all loaded.
/// [[RFC-0002:C-ARTIFACT-LOADING]]
pub fn combine_load_failures(mut failures: Vec<Diagnostic>) -> Option<Diagnostic> {
    if failures.len() <= 1 {
        return failures.pop();
    }
    let first = &failures[0];
    let listed: Vec<String> = failures
        .iter()
        .map(|failure| format!("{}: {}", failure.file, failure.message))
        .collect();
    Some(Diagnostic::new(
        first.code,
        format!(
            "{} artifact files cannot be loaded:\n  {}",
            failures.len(),
            listed.join("\n  ")
        ),
        first.file.clone(),
    ))
}

/// Load all ADRs from the adr directory
pub fn load_adrs(config: &Config) -> Result<Vec<AdrEntry>, Diagnostic> {
    load_adrs_with_warnings(config)?.into_complete()
}

/// Load all ADRs, returning both items and parse warnings
pub fn load_adrs_with_warnings(config: &Config) -> Result<LoadResult<AdrEntry>, Diagnostic> {
    let adr_dir = config.adr_dir();
    toml_io::load_toml_dir(
        &adr_dir,
        |path| load_adr(config, path),
        |adrs| adrs.sort_by(|a, b| a.spec.govctl.id.cmp(&b.spec.govctl.id)),
    )
}

/// Load a single ADR from TOML file
pub fn load_adr(config: &Config, path: &Path) -> Result<AdrEntry, Diagnostic> {
    let spec = toml_io::load_toml_spec(
        config,
        path,
        ArtifactSchema::Adr,
        DiagnosticCode::E0301AdrSchemaInvalid,
        "Invalid TOML",
        "Invalid ADR structure",
    )?;

    Ok(AdrEntry {
        spec,
        path: path.to_path_buf(),
    })
}

/// Write an ADR to TOML file
pub fn write_adr(
    path: &Path,
    spec: &AdrSpec,
    op: WriteOp,
    display_path: Option<&Path>,
) -> Result<(), Diagnostic> {
    toml_io::write_toml_spec(
        path,
        ArtifactSchema::Adr,
        spec,
        op,
        display_path,
        "Failed to serialize TOML",
    )
}

/// Load all work items from the work directory
pub fn load_work_items(config: &Config) -> Result<Vec<WorkItemEntry>, Diagnostic> {
    load_work_items_with_warnings(config)?.into_complete()
}

/// Load all work items, returning both items and parse warnings
pub fn load_work_items_with_warnings(
    config: &Config,
) -> Result<LoadResult<WorkItemEntry>, Diagnostic> {
    let work_dir = config.work_dir();
    toml_io::load_toml_dir(
        &work_dir,
        |path| load_work_item(config, path),
        |items| items.sort_by(|a, b| a.spec.govctl.id.cmp(&b.spec.govctl.id)),
    )
}

/// Load all verification guards from the guard directory.
pub fn load_guards(config: &Config) -> Result<Vec<GuardEntry>, Diagnostic> {
    load_guards_with_warnings(config)?.into_complete()
}

/// Load all verification guards, returning both items and parse warnings.
pub fn load_guards_with_warnings(config: &Config) -> Result<LoadResult<GuardEntry>, Diagnostic> {
    let guard_dir = config.guard_dir();
    toml_io::load_toml_dir(
        &guard_dir,
        |path| load_guard(config, path),
        |items| items.sort_by(|a, b| a.spec.govctl.id.cmp(&b.spec.govctl.id)),
    )
}

/// Load a single verification guard from TOML file.
pub fn load_guard(config: &Config, path: &Path) -> Result<GuardEntry, Diagnostic> {
    let spec = toml_io::load_toml_spec(
        config,
        path,
        ArtifactSchema::Guard,
        DiagnosticCode::E1001GuardSchemaInvalid,
        "Invalid TOML",
        "Invalid verification guard structure",
    )?;

    Ok(GuardEntry {
        spec,
        path: path.to_path_buf(),
    })
}

/// Load a single work item from TOML file
pub fn load_work_item(config: &Config, path: &Path) -> Result<WorkItemEntry, Diagnostic> {
    let spec = toml_io::load_toml_spec(
        config,
        path,
        ArtifactSchema::WorkItem,
        DiagnosticCode::E0401WorkSchemaInvalid,
        "Invalid TOML",
        "Invalid work item structure",
    )?;

    Ok(WorkItemEntry {
        spec,
        path: path.to_path_buf(),
    })
}

/// Write a work item to TOML file.
///
/// New files are pretty-printed. Updates of an existing file preserve unchanged
/// text — [[RFC-0002:C-WORK-FILE-STABILITY]].
pub fn write_work_item(
    path: &Path,
    spec: &WorkItemSpec,
    op: WriteOp,
    display_path: Option<&Path>,
) -> Result<(), Diagnostic> {
    work_write::write_work_item(path, spec, op, display_path)
}

/// Write a verification guard to TOML file.
pub fn write_guard(
    path: &Path,
    spec: &GuardSpec,
    op: WriteOp,
    display_path: Option<&Path>,
) -> Result<(), Diagnostic> {
    toml_io::write_toml_spec(
        path,
        ArtifactSchema::Guard,
        spec,
        op,
        display_path,
        "Failed to serialize TOML",
    )
}

/// Load all Conformance Cases from the conformance directory.
///
/// Fails when any Case file cannot be loaded, so no command acts on a trace
/// graph that silently lacks a Case. [[RFC-0008:C-VALIDATION]]
/// [[RFC-0002:C-ARTIFACT-LOADING]]
pub fn load_conformance_cases(config: &Config) -> Result<Vec<ConformanceEntry>, Diagnostic> {
    load_conformance_cases_with_warnings(config)?.into_complete()
}

/// Load all Conformance Cases, returning both items and a diagnostic for
/// each Case file that cannot be loaded.
pub fn load_conformance_cases_with_warnings(
    config: &Config,
) -> Result<LoadResult<ConformanceEntry>, Diagnostic> {
    toml_io::load_toml_dir(
        &config.conformance_dir(),
        |path| load_conformance_case(config, path),
        |items| items.sort_by(|left, right| left.meta().id.cmp(&right.meta().id)),
    )
}

/// Load one Conformance Case from TOML.
pub fn load_conformance_case(config: &Config, path: &Path) -> Result<ConformanceEntry, Diagnostic> {
    let spec = toml_io::load_toml_spec(
        config,
        path,
        ArtifactSchema::Conformance,
        DiagnosticCode::E1301ConformanceSchemaInvalid,
        "Invalid TOML",
        "Invalid Conformance Case structure",
    )?;
    Ok(ConformanceEntry {
        spec,
        path: path.to_path_buf(),
    })
}

/// Write one Conformance Case to TOML.
pub fn write_conformance_case(
    path: &Path,
    spec: &ConformanceSpec,
    op: WriteOp,
    display_path: Option<&Path>,
) -> Result<(), Diagnostic> {
    toml_io::write_toml_spec(
        path,
        ArtifactSchema::Conformance,
        spec,
        op,
        display_path,
        "Failed to serialize Conformance Case TOML",
    )
}

/// Load releases from gov/releases.toml
/// Returns empty ReleasesFile if file doesn't exist.
/// Validates that all versions are valid semver.
pub fn load_releases(config: &Config) -> Result<ReleasesFile, Diagnostic> {
    let path = config.releases_path();
    if !crate::staging::exists(&path) {
        return Ok(ReleasesFile::default());
    }

    let releases: ReleasesFile = toml_io::load_toml_spec(
        config,
        &path,
        ArtifactSchema::Release,
        DiagnosticCode::E0704ReleaseSchemaInvalid,
        "Invalid releases.toml",
        "Invalid release structure",
    )?;

    // Validate all versions are valid semver
    for release in &releases.releases {
        semver::Version::parse(&release.version).map_err(|_| {
            Diagnostic::new(
                DiagnosticCode::E0701ReleaseInvalidSemver,
                format!("Invalid semver version: {}", release.version),
                path.display().to_string(),
            )
        })?;
    }

    Ok(releases)
}

/// Validate a version string as semver
pub fn validate_version(version: &str) -> Result<semver::Version, String> {
    semver::Version::parse(version).map_err(|_| format!("Invalid semver: {version}"))
}

/// Write releases to gov/releases.toml
pub fn write_releases(
    config: &Config,
    releases: &ReleasesFile,
    op: WriteOp,
) -> Result<(), Diagnostic> {
    let path = config.releases_path();
    let path_display = config.display_path(&path);
    toml_io::write_toml_spec(
        &path,
        ArtifactSchema::Release,
        releases,
        op,
        Some(&path_display),
        "Failed to serialize releases",
    )
}
