//! List command implementation.

pub(crate) mod output;
mod resources;
mod summaries;

use crate::ArtifactKind;
use crate::ListOutputFormat;
use crate::config::Config;
use crate::diagnostic::Diagnostic;
use crate::diagnostic::{DiagnosticResult, Diagnostics};
use crate::model::ProjectIndex;
use resources::{list_adrs, list_clauses, list_guards, list_rfcs, list_work_items};

/// List artifacts
pub fn list(
    config: &Config,
    target: ArtifactKind,
    filter: Option<&str>,
    limit: Option<usize>,
    output: Option<ListOutputFormat>,
    tags: &[String],
    owners: &[String],
) -> DiagnosticResult<Diagnostics> {
    let output = output::resolve_list_output(output);
    if target == ArtifactKind::Guard {
        let guards = crate::parse::load_guards(config)?;
        list_guards(&guards, filter, limit, output, tags)?;
        return Ok(vec![]);
    }

    // [[RFC-0002:C-ARTIFACT-LOADING]]: load only the kind being listed, so an
    // unloadable file of another kind does not block this list.
    let index = match load_listed_kind(config, target) {
        Ok(idx) => idx,
        Err(diagnostic) => return Ok(vec![diagnostic]),
    };

    match target {
        ArtifactKind::Rfc => list_rfcs(&index, filter, limit, output, tags)?,
        ArtifactKind::Clause => list_clauses(&index, filter, limit, output, tags)?,
        ArtifactKind::Adr => list_adrs(&index, filter, limit, output, tags)?,
        ArtifactKind::Work => list_work_items(&index, filter, limit, output, tags, owners)?,
        ArtifactKind::Guard => unreachable!("handled above"),
        ArtifactKind::Conformance => {
            return crate::cmd::conformance::list(config, filter, limit, Some(output), tags);
        }
    }

    Ok(vec![])
}

/// A project index holding only the artifacts that listing `target` reads.
fn load_listed_kind(config: &Config, target: ArtifactKind) -> Result<ProjectIndex, Diagnostic> {
    crate::load::reject_unmigrated_conformance(config)?;
    let mut index = ProjectIndex::default();
    match target {
        ArtifactKind::Rfc | ArtifactKind::Clause => {
            index.rfcs = crate::load::load_rfcs(config).map_err(Diagnostic::from)?;
        }
        ArtifactKind::Adr => index.adrs = crate::parse::load_adrs(config)?,
        ArtifactKind::Work => index.work_items = crate::parse::load_work_items(config)?,
        ArtifactKind::Guard | ArtifactKind::Conformance => {}
    }
    Ok(index)
}
