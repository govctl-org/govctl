use super::adapter::{
    AdrTomlAdapter, ClauseTomlAdapter, ConformanceTomlAdapter, GuardTomlAdapter, RfcTomlAdapter,
    WorkTomlAdapter,
};
use super::doc_target::{remove_doc_simple_list_field, rfc_changelog};
use super::matching::MatchOptions;
use super::rules as edit_rules;
use super::toml_target::remove_toml_field;
use super::{ArtifactKind, plan_mutation_target, reject_match_flags_for_indexed_target};
use crate::config::Config;
use crate::diagnostic::{Diagnostic, DiagnosticResult};
use crate::write::WriteOp;

pub fn remove_from_field(
    config: &Config,
    id: &str,
    field: &str,
    opts: &MatchOptions,
    op: WriteOp,
) -> DiagnosticResult<Vec<Diagnostic>> {
    // [[RFC-0011:C-EXTERNAL-FACETS]]: tracker-owned facets are not edited here.
    if field == "tags"
        && let Some(pattern) = opts.pattern
    {
        crate::cmd::tag::facets::ensure_locally_managed(config, pattern, id)?;
    }
    super::tags::ensure_removal_keeps_external_values(config, id, field, opts)?;
    // [[RFC-0002:C-FACET-TAGS]]: `tags --remove <facet>` removes every value.
    if let Some(pattern) = opts
        .pattern
        .filter(|_| !opts.regex && !opts.all && opts.at.is_none())
        && let Some(values) = super::tags::facet_values_removed_by_name(config, field, pattern, id)?
    {
        if values.is_empty() {
            return Err(Diagnostic::new(
                crate::diagnostic::DiagnosticCode::E0806InvalidPattern,
                format!("{id} has no value of facet '{pattern}'"),
                id,
            ));
        }
        let mut diagnostics = Vec::new();
        for value in values {
            let exact = MatchOptions {
                pattern: Some(&value),
                exact: true,
                ..Default::default()
            };
            diagnostics.extend(remove_from_field(config, id, field, &exact, op)?);
        }
        return Ok(diagnostics);
    }
    let plan = plan_mutation_target(id, field, edit_rules::Verb::Remove)?;
    let artifact = plan.artifact;
    let target = &plan.target;
    target.ensure_supports(edit_rules::Verb::Remove, id)?;
    reject_match_flags_for_indexed_target(id, target, opts)?;

    match artifact {
        ArtifactKind::Adr => {
            remove_toml_field::<AdrTomlAdapter>(config, id, target, opts, op, ArtifactKind::Adr)?
        }
        ArtifactKind::Work => {
            remove_toml_field::<WorkTomlAdapter>(config, id, target, opts, op, ArtifactKind::Work)?
        }
        ArtifactKind::Rfc => {
            if rfc_changelog::is_target(target) {
                rfc_changelog::remove(config, id, target, opts, op)?;
            } else {
                remove_doc_simple_list_field::<RfcTomlAdapter>(
                    config,
                    id,
                    target,
                    opts,
                    op,
                    ArtifactKind::Rfc,
                    "RFC fields do not support nested paths for remove",
                )?;
            }
        }
        ArtifactKind::Clause => remove_doc_simple_list_field::<ClauseTomlAdapter>(
            config,
            id,
            target,
            opts,
            op,
            ArtifactKind::Clause,
            "Clause fields do not support nested paths for remove",
        )?,
        ArtifactKind::Guard => remove_toml_field::<GuardTomlAdapter>(
            config,
            id,
            target,
            opts,
            op,
            ArtifactKind::Guard,
        )?,
        ArtifactKind::Conformance => remove_toml_field::<ConformanceTomlAdapter>(
            config,
            id,
            target,
            opts,
            op,
            ArtifactKind::Conformance,
        )?,
    }

    Ok(vec![])
}
