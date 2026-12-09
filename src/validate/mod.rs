//! Schema validation and state machine rules.
//!
//! Implements validation per [[RFC-0000]] and [[RFC-0001]]:
//! - [[ADR-0003]] signature verification for rendered projections
//! - [[ADR-0010]] placeholder description detection
//! - [[RFC-0000:C-REFERENCE-HIERARCHY]] structured refs, [[...]] link targets, and bare known IDs

use crate::config::Config;
use crate::diagnostic::{Diagnostic, DiagnosticCode};
use crate::model::{AdrStatus, ProjectIndex};

mod adr_projection;
pub(crate) mod artifact_files;
mod artifact_refs;
mod bracket_refs;
pub(crate) mod conformance;
mod fields;
mod lifecycle;
mod links;
mod reference_hierarchy;
mod releases;
mod rfc;
mod signatures;
mod tags;
mod work_dependencies;
mod work_items;

use adr_projection::validate_adr_projection_ownership;
use artifact_refs::validate_artifact_refs;
use bracket_refs::validate_bracket_reference_hierarchy;
use rfc::{validate_clause_references, validate_rfc};
use signatures::validate_rfc_signatures;
use tags::validate_artifact_tags;
use work_items::validate_work_item_descriptions;

pub(crate) use adr_projection::validate_adr_projection_ownership as validate_adr_projection;
pub use artifact_refs::validate_artifact_ref_edit;
pub(crate) use fields::normalize_clause_supersession_target;
pub use fields::validate_field;
pub use lifecycle::{
    is_valid_adr_transition, is_valid_phase_transition, is_valid_status_transition,
    is_valid_work_transition, valid_adr_targets, valid_rfc_phase_targets, valid_rfc_status_targets,
    valid_work_targets,
};
pub(crate) use reference_hierarchy::{ReferenceSurface, check_ref_hierarchy_qualified};
pub use releases::validate_releases;
pub use work_dependencies::{is_work_item_id, validate_work_dependencies};

/// Validation result with diagnostics
#[derive(Debug, Default)]
pub struct ValidationResult {
    pub diagnostics: Vec<Diagnostic>,
    pub rfc_count: usize,
    pub clause_count: usize,
    pub adr_count: usize,
    pub work_count: usize,
    pub conformance_count: usize,
}

/// Validate the entire project
pub fn validate_project(index: &ProjectIndex, config: &Config) -> ValidationResult {
    let mut result = ValidationResult {
        rfc_count: index.rfcs.len(),
        clause_count: index.iter_clauses().count(),
        adr_count: index.adrs.len(),
        work_count: index.work_items.len(),
        conformance_count: index.conformance_cases.len(),
        ..Default::default()
    };

    // Validate RFCs
    for rfc in &index.rfcs {
        validate_rfc(rfc, config, &mut result);
    }

    // Validate RFC signatures (per ADR-0003)
    validate_rfc_signatures(index, config, &mut result);

    // Validate cross-references
    validate_clause_references(index, config, &mut result);

    // Validate ADRs
    for adr in &index.adrs {
        let adr_path_display = config.display_string(&adr.path);
        if adr.meta().refs.is_empty() {
            result.diagnostics.push(Diagnostic::new(
                DiagnosticCode::W0103AdrNoRefs,
                format!(
                    "ADR has no artifact references (hint: `govctl adr edit {} refs --add RFC-XXXX`)",
                    adr.meta().id
                ),
                adr_path_display.clone(),
            ));
        }

        // Validate content is not placeholder
        if adr.spec.content.context.contains("Describe the context") {
            result.diagnostics.push(Diagnostic::new(
                DiagnosticCode::W0113AdrPlaceholderContext,
                format!(
                    "ADR has placeholder context (hint: `govctl adr edit {} context --set \"...\"`)",
                    adr.meta().id
                ),
                adr_path_display.clone(),
            ));
        }

        if adr.meta().status == AdrStatus::Proposed {
            result
                .diagnostics
                .extend(validate_adr_projection_ownership(adr, adr_path_display));
        }
    }

    artifact_files::validate_artifact_file_names(index, config, &mut result);

    // Load declared peer catalogs once for cross-project reference checks ([[RFC-0012]]).
    let peers = crate::cross_refs::load_peer_catalogs(config);
    result
        .diagnostics
        .extend(crate::cross_refs::collect_peer_config_diagnostics(&peers));

    // Validate artifact references (refs fields)
    validate_artifact_refs(index, config, &peers, &mut result);

    // Validate work item dependency declarations per [[RFC-0006:C-DEPENDENCY-SEMANTICS]]
    result
        .diagnostics
        .extend(validate_work_dependencies(index, config));

    // Inline reference syntax in governed prose — [[RFC-0000:C-REFERENCE-HIERARCHY]]
    validate_bracket_reference_hierarchy(index, config, &peers, &mut result);

    // Validate work item descriptions
    validate_work_item_descriptions(index, config, &mut result);

    // Validate tags against allowed set — [[RFC-0002:C-RESOURCES]]
    validate_artifact_tags(index, config, &mut result);
    links::validate_artifact_links(index, config, &mut result);
    result
        .diagnostics
        .extend(conformance::validate_cases_with_index(
            config,
            &index.conformance_cases,
            index,
        ));

    result
}
