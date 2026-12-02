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

/// Whether the generated edit rules allow `set` on `fp`. Paths deeper than
/// one nested field are left to the edit engine.
fn rules_allow_set(artifact: ArtifactKind, fp: &FieldPath) -> bool {
    let kind = artifact.as_str();
    match fp.segments.as_slice() {
        [field] => edit_rules::simple_field_supports_verb(kind, &field.name, edit_rules::Verb::Set),
        [root, field] => edit_rules::nested_field_supports_verb(
            kind,
            &root.name,
            &field.name,
            edit_rules::Verb::Set,
        ),
        _ => true,
    }
}

/// Reject `set` on a field the edit rules reserve for a lifecycle or tick
/// verb, naming the verb to use. The rules decide which fields are reserved;
/// [`verb_owned_hint`] only supplies the guidance text.
fn reject_verb_owned_set(artifact: ArtifactKind, fp: &FieldPath, id: &str) -> DiagnosticResult<()> {
    if rules_allow_set(artifact, fp) {
        return Ok(());
    }
    if let Some(message) = verb_owned_hint(artifact, fp) {
        return Err(Diagnostic::new(
            DiagnosticCode::E0804FieldNotEditable,
            format!("{message} (field: `{fp}`)"),
            id,
        ));
    }
    Ok(())
}

/// Guidance for a field whose value a lifecycle or tick verb owns.
fn verb_owned_hint(artifact: ArtifactKind, fp: &FieldPath) -> Option<&'static str> {
    match artifact {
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
        ArtifactKind::Guard | ArtifactKind::Conformance => None,
    }
}

#[cfg(test)]
mod tests {
    use super::{ArtifactKind, rules_allow_set, verb_owned_hint};
    use crate::cmd::edit::path::parse_field_path;

    /// Every field that has verb-owned guidance must be reserved by the edit
    /// rules; otherwise the guidance would silently stop applying.
    #[test]
    fn every_hinted_field_is_reserved_by_the_edit_rules() -> crate::diagnostic::DiagnosticResult<()>
    {
        let hinted = [
            (ArtifactKind::Rfc, "status"),
            (ArtifactKind::Rfc, "phase"),
            (ArtifactKind::Rfc, "version"),
            (ArtifactKind::Clause, "status"),
            (ArtifactKind::Clause, "superseded_by"),
            (ArtifactKind::Clause, "since"),
            (ArtifactKind::Adr, "status"),
            (ArtifactKind::Adr, "superseded_by"),
            (ArtifactKind::Adr, "alternatives[0].status"),
            (ArtifactKind::Work, "status"),
            (ArtifactKind::Work, "acceptance_criteria[0].status"),
        ];
        for (kind, path) in hinted {
            let fp = parse_field_path(path)?;
            assert!(
                verb_owned_hint(kind, &fp).is_some(),
                "{kind:?} {path} has no hint"
            );
            assert!(
                !rules_allow_set(kind, &fp),
                "{kind:?} {path} is settable by the rules"
            );
        }
        assert!(rules_allow_set(
            ArtifactKind::Work,
            &parse_field_path("title")?
        ));
        Ok(())
    }
}
