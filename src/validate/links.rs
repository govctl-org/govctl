//! Link validation beyond the JSON Schema. [[RFC-0011:C-LINKS]]

use super::ValidationResult;
use crate::config::Config;
use crate::diagnostic::{Diagnostic, DiagnosticCode};
use crate::model::{Link, ProjectIndex};

pub(super) fn validate_artifact_links(
    index: &ProjectIndex,
    config: &Config,
    result: &mut ValidationResult,
) {
    let enabled = config.schema.version >= crate::cmd::migrate::FACET_TAG_SCHEMA_VERSION;
    let mut check = |links: &[Link], id: &str, path: &str| {
        if links.is_empty() {
            return;
        }
        if !enabled {
            result.diagnostics.push(Diagnostic::new(
                DiagnosticCode::E0505MigrationRequired,
                format!(
                    "Artifact '{id}' has links, which need schema version {}. Run `govctl migrate` to enable them.",
                    crate::cmd::migrate::FACET_TAG_SCHEMA_VERSION
                ),
                path,
            ));
            return;
        }
        let mut seen = std::collections::HashSet::new();
        for link in links {
            if !seen.insert(link.url.as_str()) {
                result.diagnostics.push(Diagnostic::new(
                    DiagnosticCode::E0806InvalidPattern,
                    format!("Artifact '{id}' links to {} more than once", link.url),
                    path,
                ));
            }
        }
    };
    for rfc in &index.rfcs {
        check(
            &rfc.rfc.links,
            &rfc.rfc.rfc_id,
            &config.display_string(&rfc.path),
        );
    }
    for (rfc, clause) in index.iter_clauses() {
        let id = format!("{}:{}", rfc.rfc.rfc_id, clause.spec.clause_id);
        check(
            &clause.spec.links,
            &id,
            &config.display_string(&clause.path),
        );
    }
    for adr in &index.adrs {
        check(
            &adr.spec.govctl.links,
            &adr.meta().id,
            &config.display_string(&adr.path),
        );
    }
    for work in &index.work_items {
        check(
            &work.spec.govctl.links,
            &work.meta().id,
            &config.display_string(&work.path),
        );
    }
    for case in &index.conformance_cases {
        check(
            &case.meta().links,
            &case.meta().id,
            &config.display_string(&case.path),
        );
    }
    if let Ok(guards) = crate::parse::load_guards_with_warnings(config) {
        for guard in &guards.items {
            check(
                &guard.spec.govctl.links,
                &guard.meta().id,
                &config.display_string(&guard.path),
            );
        }
    }
}
