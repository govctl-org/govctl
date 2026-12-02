use super::adapter::{
    AdrTomlAdapter, ClauseTomlAdapter, ConformanceTomlAdapter, GuardTomlAdapter, RfcTomlAdapter,
    TomlAdapter,
};
use super::doc_target::{set_clause_field, set_rfc_field};
use super::engine as edit_engine;
use super::path::FieldPath;
use super::rules as edit_rules;
use super::tags::validate_tag_edit;
use super::toml_target::{set_toml_field, set_work_toml_field};
use super::{ArtifactKind, plan_mutation_target};
use crate::config::Config;
use crate::diagnostic::{Diagnostic, DiagnosticCode, DiagnosticResult};
use crate::write::WriteOp;

pub(crate) fn set_field_direct(
    config: &Config,
    id: &str,
    field: &str,
    value: &str,
    op: WriteOp,
) -> DiagnosticResult<()> {
    let plan = plan_mutation_target(id, field, edit_rules::Verb::Set)?;
    apply_set_field(config, id, &plan.target, plan.artifact, value, op, false)
}

pub(super) fn apply_set_field(
    config: &Config,
    id: &str,
    target: &edit_engine::ResolvedTarget,
    artifact: ArtifactKind,
    value: &str,
    op: WriteOp,
    enforce_verb_ownership: bool,
) -> DiagnosticResult<()> {
    let fp = target.path();
    if enforce_verb_ownership {
        reject_verb_owned_set(artifact, fp, id)?;
        target.ensure_supports(edit_rules::Verb::Set, id)?;
    }
    validate_tag_edit(config, target, value, id)?;
    // Implements [[ADR-0063]]: block setting `decision` without any alternatives
    if artifact == ArtifactKind::Adr && fp.as_simple() == Some("decision") {
        crate::cmd::lifecycle::validate_adr_has_alternatives(config, id)?;
    }
    match artifact {
        ArtifactKind::Adr => set_toml_field::<AdrTomlAdapter>(
            config,
            id,
            target,
            value,
            op,
            ArtifactKind::Adr,
            !enforce_verb_ownership,
        )?,
        ArtifactKind::Work => {
            if fp.as_simple() == Some("notes") {
                return Err(Diagnostic::new(
                    DiagnosticCode::E0804FieldNotEditable,
                    "Use 'add' to append notes and 'remove' to delete them",
                    id,
                ));
            }
            let entry = super::toml_adapter::WorkTomlAdapter::load(config, id)?;
            let prepared = super::owners::prepare_owner_value(&entry, target, value, id)?;
            let value = prepared.as_deref().unwrap_or(value);
            set_work_toml_field(config, id, target, value, op, !enforce_verb_ownership)?
        }
        ArtifactKind::Rfc => {
            set_rfc_field::<RfcTomlAdapter>(config, id, target, value, op, !enforce_verb_ownership)?
        }
        ArtifactKind::Clause => set_clause_field::<ClauseTomlAdapter>(
            config,
            id,
            target,
            value,
            op,
            !enforce_verb_ownership,
        )?,
        ArtifactKind::Guard => set_toml_field::<GuardTomlAdapter>(
            config,
            id,
            target,
            value,
            op,
            ArtifactKind::Guard,
            !enforce_verb_ownership,
        )?,
        ArtifactKind::Conformance => set_toml_field::<ConformanceTomlAdapter>(
            config,
            id,
            target,
            value,
            op,
            ArtifactKind::Conformance,
            !enforce_verb_ownership,
        )?,
    }
    Ok(())
}

fn reject_verb_owned_set(artifact: ArtifactKind, fp: &FieldPath, id: &str) -> DiagnosticResult<()> {
    let path = fp.to_string();
    let msg = match artifact {
        ArtifactKind::Rfc => match fp.as_simple() {
            Some("status") => Some(
                "RFC status is lifecycle-owned. Use `govctl rfc finalize`, `govctl rfc deprecate`, or `govctl rfc supersede`.",
            ),
            Some("phase") => Some("RFC phase is lifecycle-owned. Use `govctl rfc advance`."),
            Some("version") => Some("RFC version is lifecycle-owned. Use `govctl rfc bump`."),
            _ => None,
        },
        ArtifactKind::Clause => match fp.as_simple() {
            Some("status") => Some(
                "Clause status is lifecycle-owned. Use `govctl clause deprecate` or `govctl clause supersede`.",
            ),
            Some("superseded_by") => {
                Some("Clause supersession is lifecycle-owned. Use `govctl clause supersede`.")
            }
            Some("since") => Some(
                "Clause 'since' is derived from RFC versioning. Use `govctl rfc bump` or `govctl rfc finalize`.",
            ),
            _ => None,
        },
        ArtifactKind::Adr => {
            if fp.as_simple() == Some("status") || fp.as_simple() == Some("superseded_by") {
                Some(
                    "ADR lifecycle fields are verb-owned. Use `govctl adr accept`, `govctl adr reject`, or `govctl adr supersede`.",
                )
            } else if fp.segments.len() == 2
                && fp.segments[0].name == "alternatives"
                && fp.segments[1].name == "status"
            {
                Some(
                    "ADR alternative status is tick-owned. Use `govctl adr edit <ID> alternatives[N] --tick <status>`.",
                )
            } else {
                None
            }
        }
        ArtifactKind::Work => {
            if fp.as_simple() == Some("status") {
                Some("Work item status is lifecycle-owned. Use `govctl work move`.")
            } else if fp.segments.len() == 2
                && fp.segments[0].name == "acceptance_criteria"
                && fp.segments[1].name == "status"
            {
                Some(
                    "Acceptance criteria status is tick-owned. Use `govctl work edit <ID> acceptance_criteria[N] --tick <status>`.",
                )
            } else {
                None
            }
        }
        ArtifactKind::Guard => None,
        ArtifactKind::Conformance => None,
    };

    if let Some(message) = msg {
        return Err(Diagnostic::new(
            DiagnosticCode::E0804FieldNotEditable,
            format!("{message} (field: `{path}`)"),
            id,
        ));
    }

    Ok(())
}
