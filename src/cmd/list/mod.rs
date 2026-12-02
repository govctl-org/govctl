//! List command implementation.

pub(crate) mod output;
mod resources;
mod summaries;

use crate::ArtifactKind;
use crate::ListOutputFormat;
use crate::config::Config;
use crate::diagnostic::{DiagnosticResult, Diagnostics};
use crate::load::load_project;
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

    let index = match load_project(config) {
        Ok(idx) => idx,
        Err(diags) => return Ok(diags),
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
