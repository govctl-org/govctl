use super::ValidationResult;
use super::reference_hierarchy::{ReferenceSurface, check_ref_hierarchy};
use crate::artifact_index::artifact_ref_ids;
use crate::config::Config;
use crate::cross_refs::{self, CrossRefCheck, ResolvedPeer};
use crate::diagnostic::{Diagnostic, DiagnosticCode, DiagnosticLevel, DiagnosticResult};
use crate::model::{AdrStatus, ProjectIndex, RfcStatus, WorkItemStatus};
use std::collections::{HashMap, HashSet};

/// Validate refs fields in RFCs, ADRs and Work Items
pub(super) fn validate_artifact_refs(
    index: &ProjectIndex,
    config: &Config,
    peers: &HashMap<String, ResolvedPeer>,
    result: &mut ValidationResult,
) {
    let known_ids = artifact_ref_ids(index);

    // Validate RFC refs and supersedes
    for rfc in &index.rfcs {
        let rfc_path_display = config.display_string(&rfc.path);
        let rfc_ref_check = RefCheck {
            known_ids: &known_ids,
            peers,
            owner_id: &rfc.rfc.rfc_id,
            owner_is_normative_rfc: rfc.rfc.status == RfcStatus::Normative,
            check_outdated: rfc.rfc.status == RfcStatus::Draft,
            path_display: &rfc_path_display,
            unknown_code: DiagnosticCode::E0105RfcRefNotFound,
            check_hierarchy: true,
        };
        validate_refs(result, rfc_ref_check, &rfc.rfc.refs, |ref_id| {
            format!(
                "RFC '{}' references unknown artifact: {}",
                rfc.rfc.rfc_id, ref_id
            )
        });

        // Validate supersedes field (always local to the repository)
        if let Some(ref supersedes) = rfc.rfc.supersedes {
            let supersedes_check = RefCheck {
                known_ids: &known_ids,
                peers,
                owner_id: &rfc.rfc.rfc_id,
                owner_is_normative_rfc: rfc.rfc.status == RfcStatus::Normative,
                check_outdated: false,
                path_display: &rfc_path_display,
                unknown_code: DiagnosticCode::E0106RfcSupersedesNotFound,
                check_hierarchy: true,
            };
            validate_refs(
                result,
                supersedes_check,
                std::slice::from_ref(supersedes),
                |ref_id| {
                    format!(
                        "RFC '{}' supersedes unknown RFC: {}",
                        rfc.rfc.rfc_id, ref_id
                    )
                },
            );
        }
    }

    // Validate ADR refs
    for adr in &index.adrs {
        let adr_path_display = config.display_string(&adr.path);
        let adr_ref_check = RefCheck {
            known_ids: &known_ids,
            peers,
            owner_id: &adr.meta().id,
            owner_is_normative_rfc: false,
            check_outdated: adr.meta().status == AdrStatus::Proposed,
            path_display: &adr_path_display,
            unknown_code: DiagnosticCode::E0304AdrRefNotFound,
            check_hierarchy: true,
        };
        validate_refs(result, adr_ref_check, &adr.meta().refs, |ref_id| {
            format!(
                "ADR '{}' references unknown artifact: {}",
                adr.meta().id,
                ref_id
            )
        });
    }

    // Validate Work Item refs
    for work in &index.work_items {
        let work_path_display = config.display_string(&work.path);
        let work_ref_check = RefCheck {
            known_ids: &known_ids,
            peers,
            owner_id: &work.meta().id,
            owner_is_normative_rfc: false,
            check_outdated: work.meta().status != WorkItemStatus::Done,
            path_display: &work_path_display,
            unknown_code: DiagnosticCode::E0404WorkRefNotFound,
            check_hierarchy: true,
        };
        validate_refs(result, work_ref_check, &work.meta().refs, |ref_id| {
            format!(
                "Work item '{}' references unknown artifact: {}",
                work.meta().id,
                ref_id
            )
        });
    }
}

pub fn validate_artifact_ref_edit(
    config: &Config,
    owner_id: &str,
    ref_id: &str,
    diagnostic_path: &str,
) -> DiagnosticResult<()> {
    let index = crate::load::load_project(config).map_err(|mut diagnostics| {
        if diagnostics.is_empty() {
            Diagnostic::new(
                DiagnosticCode::E0903UnexpectedError,
                "Failed to load project for refs validation",
                diagnostic_path,
            )
        } else {
            diagnostics.remove(0)
        }
    })?;

    if let Some(cross) = cross_refs::parse_cross_ref(ref_id) {
        let peers = cross_refs::load_peer_catalogs(config);
        // Surface any peer/local-override configuration error before accepting the edit.
        for key in ["", cross.alias] {
            if let Some(peer) = peers.get(key)
                && let Some(err) = peer
                    .config_diagnostics
                    .iter()
                    .find(|diag| diag.level == DiagnosticLevel::Error)
            {
                return Err(err.clone());
            }
        }
        let owner_is_normative_rfc = index
            .rfcs
            .iter()
            .any(|rfc| rfc.rfc.rfc_id == owner_id && rfc.rfc.status == RfcStatus::Normative);
        let owner_is_reviewable = index
            .rfcs
            .iter()
            .find(|rfc| rfc.rfc.rfc_id == owner_id)
            .map(|rfc| rfc.rfc.status == RfcStatus::Draft)
            .or_else(|| {
                index
                    .adrs
                    .iter()
                    .find(|adr| adr.meta().id == owner_id)
                    .map(|adr| adr.meta().status == AdrStatus::Proposed)
            })
            .or_else(|| {
                index
                    .work_items
                    .iter()
                    .find(|work| work.meta().id == owner_id)
                    .map(|work| work.meta().status != WorkItemStatus::Done)
            })
            .unwrap_or(false);
        let diagnostics = cross_refs::validate_cross_ref(&CrossRefCheck {
            peers: &peers,
            owner_id: Some(owner_id),
            owner_is_normative_rfc,
            raw_ref: ref_id,
            diagnostic_path,
            surface: ReferenceSurface::StructuredRef,
            check_outdated: owner_is_reviewable,
        });
        let mut warnings = Vec::new();
        for diag in diagnostics {
            if diag.level == DiagnosticLevel::Error {
                return Err(diag);
            }
            warnings.push(diag);
        }
        for warn in warnings {
            eprintln!("{warn}");
        }
        return Ok(());
    }

    let known_ids = artifact_ref_ids(&index);
    if !known_ids.contains(ref_id) {
        return Err(Diagnostic::new(
            unknown_ref_code(owner_id),
            unknown_ref_message(owner_id, ref_id),
            diagnostic_path,
        ));
    }
    check_ref_hierarchy(
        owner_id,
        ref_id,
        diagnostic_path,
        ReferenceSurface::StructuredRef,
    )
}

#[derive(Clone, Copy)]
struct RefCheck<'a> {
    known_ids: &'a HashSet<String>,
    peers: &'a HashMap<String, ResolvedPeer>,
    owner_id: &'a str,
    owner_is_normative_rfc: bool,
    check_outdated: bool,
    path_display: &'a str,
    unknown_code: DiagnosticCode,
    check_hierarchy: bool,
}

fn validate_refs<'a, I, F>(
    result: &mut ValidationResult,
    check: RefCheck<'_>,
    refs: I,
    unknown_message: F,
) where
    I: IntoIterator<Item = &'a String>,
    F: Fn(&str) -> String,
{
    for ref_id in refs {
        if cross_refs::parse_cross_ref(ref_id).is_some() {
            result
                .diagnostics
                .extend(cross_refs::validate_cross_ref(&CrossRefCheck {
                    peers: check.peers,
                    owner_id: Some(check.owner_id),
                    owner_is_normative_rfc: check.owner_is_normative_rfc,
                    raw_ref: ref_id,
                    diagnostic_path: check.path_display,
                    surface: ReferenceSurface::StructuredRef,
                    check_outdated: check.check_outdated,
                }));
            continue;
        }
        if !check.known_ids.contains(ref_id) {
            result.diagnostics.push(Diagnostic::new(
                check.unknown_code,
                unknown_message(ref_id),
                check.path_display.to_string(),
            ));
        } else if check.check_hierarchy
            && let Err(diagnostic) = check_ref_hierarchy(
                check.owner_id,
                ref_id,
                check.path_display,
                ReferenceSurface::StructuredRef,
            )
        {
            result.diagnostics.push(diagnostic);
        }
    }
}

/// Diagnostic code and owner label for an unknown reference. Clause owners
/// report as their RFC; any non-RFC, non-ADR owner reports as a Work Item.
fn unknown_ref_owner(owner_id: &str) -> (DiagnosticCode, &'static str) {
    use crate::model::ArtifactKind;
    match ArtifactKind::from_id(owner_id) {
        Some(ArtifactKind::Rfc | ArtifactKind::Clause) => {
            (DiagnosticCode::E0105RfcRefNotFound, "RFC")
        }
        Some(ArtifactKind::Adr) => (DiagnosticCode::E0304AdrRefNotFound, "ADR"),
        _ => (DiagnosticCode::E0404WorkRefNotFound, "Work item"),
    }
}

fn unknown_ref_code(owner_id: &str) -> DiagnosticCode {
    unknown_ref_owner(owner_id).0
}

fn unknown_ref_message(owner_id: &str, ref_id: &str) -> String {
    let label = unknown_ref_owner(owner_id).1;
    format!("{label} '{owner_id}' references unknown artifact: {ref_id}")
}
