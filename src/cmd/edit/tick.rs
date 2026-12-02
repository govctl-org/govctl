use super::adapter::{AdrTomlAdapter, WorkTomlAdapter};
use super::matching::MatchOptions;
use super::rules as edit_rules;
use super::toml_target::tick_toml_field;
use super::{ArtifactKind, plan_mutation_target, reject_match_flags_for_indexed_target};
use crate::config::Config;
use crate::diagnostic::{Diagnostic, DiagnosticCode, DiagnosticResult};
use crate::write::WriteOp;

const TICK_UNSUPPORTED_ARTIFACT_ERROR: &str = "Tick only works for work items and ADRs: {id}";
const ADR_TICK_STATUS_ERROR: &str =
    "ADR tick status must be one of: accepted, considered, rejected";
const WORK_TICK_STATUS_ERROR: &str =
    "Work item tick status must be one of: done, pending, cancelled";

pub fn tick_item(
    config: &Config,
    id: &str,
    field: &str,
    opts: &MatchOptions,
    status: crate::TickStatus,
    op: WriteOp,
) -> DiagnosticResult<Vec<Diagnostic>> {
    let plan = plan_mutation_target(id, field, edit_rules::Verb::Tick)?;
    let artifact = plan.artifact;
    let target = &plan.target;
    target.ensure_supports(edit_rules::Verb::Tick, id)?;
    reject_match_flags_for_indexed_target(id, target, opts)?;
    if !matches!(target, super::engine::ResolvedTarget::IndexedItem { .. }) {
        return Err(Diagnostic::new(
            DiagnosticCode::E0801MissingRequiredArg,
            "Tick requires an indexed checklist path such as acceptance_criteria[0]",
            id,
        ));
    }

    let status_str = match (artifact, status) {
        (ArtifactKind::Adr, crate::TickStatus::Accepted) => "accepted",
        (ArtifactKind::Adr, crate::TickStatus::Considered) => "considered",
        (ArtifactKind::Adr, crate::TickStatus::Rejected) => "rejected",
        (ArtifactKind::Adr, _) => {
            return Err(Diagnostic::new(
                DiagnosticCode::E0820InvalidFieldValue,
                ADR_TICK_STATUS_ERROR,
                id,
            ));
        }
        (ArtifactKind::Work, crate::TickStatus::Done) => "done",
        (ArtifactKind::Work, crate::TickStatus::Pending) => "pending",
        (ArtifactKind::Work, crate::TickStatus::Cancelled) => "cancelled",
        (ArtifactKind::Work, _) => {
            return Err(Diagnostic::new(
                DiagnosticCode::E0820InvalidFieldValue,
                WORK_TICK_STATUS_ERROR,
                id,
            ));
        }
        (
            ArtifactKind::Rfc
            | ArtifactKind::Clause
            | ArtifactKind::Guard
            | ArtifactKind::Conformance,
            _,
        ) => {
            return Err(Diagnostic::new(
                DiagnosticCode::E0813SupersedeNotSupported,
                TICK_UNSUPPORTED_ARTIFACT_ERROR.replace("{id}", id),
                id,
            ));
        }
    };
    let ticked_text = match artifact {
        ArtifactKind::Adr => tick_toml_field::<AdrTomlAdapter>(
            config,
            id,
            target,
            opts,
            op,
            ArtifactKind::Adr,
            status_str,
        )?,
        ArtifactKind::Work => tick_toml_field::<WorkTomlAdapter>(
            config,
            id,
            target,
            opts,
            op,
            ArtifactKind::Work,
            status_str,
        )?,
        ArtifactKind::Rfc
        | ArtifactKind::Clause
        | ArtifactKind::Guard
        | ArtifactKind::Conformance => {
            unreachable!("handled above")
        }
    };

    if !op.is_preview() {
        crate::ui::ticked(&ticked_text, status_str);
    }

    Ok(vec![])
}
