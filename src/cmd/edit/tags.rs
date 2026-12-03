use super::engine as edit_engine;
use crate::config::Config;
use crate::diagnostic::DiagnosticResult;

pub(super) fn validate_tag_edit(
    config: &Config,
    target: &edit_engine::ResolvedTarget,
    value: &str,
    id: &str,
) -> DiagnosticResult<()> {
    let path = match target {
        edit_engine::ResolvedTarget::Node { path, .. } => path,
        edit_engine::ResolvedTarget::IndexedItem { container_path, .. } => container_path,
    };
    if path.as_simple() == Some("tags") {
        crate::cmd::tag::facets::ensure_locally_managed(config, value, id)?;
        crate::cmd::tag::validate_registered_tag(config, value, id)?;
        // [[RFC-0011:C-EXTERNAL-FACETS]]: an indexed set must not overwrite a
        // tracker-owned value either.
        if let edit_engine::ResolvedTarget::IndexedItem { index, .. } = target
            && let Some(old) = usize::try_from(*index)
                .ok()
                .and_then(|index| current_tags(config, id).ok()?.into_iter().nth(index))
        {
            crate::cmd::tag::facets::ensure_locally_managed(config, &old, id)?;
        }
    }
    Ok(())
}

/// [[RFC-0011:C-EXTERNAL-FACETS]]: fail when a `tags` removal would select a
/// value of a tracker-owned facet, whatever selector chose it.
pub(super) fn ensure_removal_keeps_external_values(
    config: &Config,
    id: &str,
    field: &str,
    opts: &super::matching::MatchOptions<'_>,
) -> DiagnosticResult<()> {
    let current = current_tags(config, id)?;
    let selected: Vec<String> = if let Some(index) = field
        .strip_prefix("tags[")
        .and_then(|rest| rest.strip_suffix(']'))
    {
        index
            .parse::<usize>()
            .ok()
            .and_then(|index| current.get(index).cloned())
            .into_iter()
            .collect()
    } else if field == "tags" {
        let items: Vec<&str> = current.iter().map(String::as_str).collect();
        super::matching::resolve_match_indices(
            id,
            field,
            &items,
            opts,
            super::matching::MatchUse::Remove,
        )
        .map(|indices| indices.into_iter().map(|i| current[i].clone()).collect())
        .unwrap_or_default()
    } else {
        Vec::new()
    };
    for tag in &selected {
        crate::cmd::tag::facets::ensure_locally_managed(config, tag, id)?;
    }
    Ok(())
}

/// The current tags of artifact `id`.
fn current_tags(config: &Config, id: &str) -> DiagnosticResult<Vec<String>> {
    use crate::diagnostic::{Diagnostic, DiagnosticCode};
    use crate::model::ArtifactKind;
    let missing = || {
        Diagnostic::new(
            DiagnosticCode::E0819UnknownArtifactType,
            format!("Artifact not found: {id}"),
            id,
        )
    };
    Ok(match ArtifactKind::from_id(id) {
        Some(ArtifactKind::Rfc) => {
            let path = crate::load::find_rfc_toml(config, id).ok_or_else(missing)?;
            crate::load::load_rfc(config, &path)
                .map_err(Diagnostic::from)?
                .rfc
                .tags
        }
        Some(ArtifactKind::Clause) => {
            let path = crate::load::find_clause_toml(config, id).ok_or_else(missing)?;
            crate::load::load_clause(config, &path)
                .map_err(Diagnostic::from)?
                .spec
                .tags
        }
        Some(ArtifactKind::Adr) => {
            crate::artifact_catalog::load_adr_by_id(config, id)?
                .spec
                .govctl
                .tags
        }
        Some(ArtifactKind::Work) => {
            crate::artifact_catalog::load_work_item_by_id(config, id)?
                .spec
                .govctl
                .tags
        }
        Some(ArtifactKind::Guard) => {
            crate::artifact_catalog::load_guard_by_id(config, id)?
                .spec
                .govctl
                .tags
        }
        Some(ArtifactKind::Conformance) => {
            crate::artifact_catalog::load_conformance_by_id(config, id)?
                .meta()
                .tags
                .clone()
        }
        None => Vec::new(),
    })
}

/// The values of `facet` that artifact `id` carries, as full `facet:value` tags.
pub(super) fn facet_tags_on(
    config: &Config,
    id: &str,
    facet: &str,
) -> DiagnosticResult<Vec<String>> {
    use crate::cmd::tag::facets::{TagRef, parse};
    Ok(current_tags(config, id)?
        .into_iter()
        .filter(|tag| matches!(parse(tag), TagRef::Facet { facet: name, .. } if name == facet))
        .collect())
}

/// For `tags --add` of a single-value facet, the facet's other values on the
/// artifact, which the add replaces. [[RFC-0002:C-FACET-TAGS]]
pub(super) fn values_replaced_by_add(
    config: &Config,
    field: &str,
    value: &str,
    id: &str,
) -> DiagnosticResult<Vec<String>> {
    use crate::cmd::tag::facets::{TagRef, parse};
    let TagRef::Facet { facet, .. } = parse(value) else {
        return Ok(Vec::new());
    };
    if field != "tags"
        || !config
            .tags
            .facets
            .get(facet)
            .is_some_and(|declaration| declaration.single)
    {
        return Ok(Vec::new());
    }
    Ok(facet_tags_on(config, id, facet)?
        .into_iter()
        .filter(|tag| tag != value)
        .collect())
}

/// For `tags --remove <facet>`, every value of that facet on the artifact.
/// Returns `None` when the pattern is not a bare declared facet name.
pub(super) fn facet_values_removed_by_name(
    config: &Config,
    field: &str,
    pattern: &str,
    id: &str,
) -> DiagnosticResult<Option<Vec<String>>> {
    if field != "tags" || pattern.contains(':') || !config.tags.facets.contains_key(pattern) {
        return Ok(None);
    }
    facet_tags_on(config, id, pattern).map(Some)
}

/// The current links of artifact `id`. [[RFC-0011:C-LINKS]]
pub(super) fn links_on(config: &Config, id: &str) -> DiagnosticResult<Vec<crate::model::Link>> {
    use crate::diagnostic::{Diagnostic, DiagnosticCode};
    use crate::model::ArtifactKind;
    let missing = || {
        Diagnostic::new(
            DiagnosticCode::E0819UnknownArtifactType,
            format!("Artifact not found: {id}"),
            id,
        )
    };
    Ok(match ArtifactKind::from_id(id) {
        Some(ArtifactKind::Rfc) => {
            let path = crate::load::find_rfc_toml(config, id).ok_or_else(missing)?;
            crate::load::load_rfc(config, &path)
                .map_err(Diagnostic::from)?
                .rfc
                .links
        }
        Some(ArtifactKind::Clause) => {
            let path = crate::load::find_clause_toml(config, id).ok_or_else(missing)?;
            crate::load::load_clause(config, &path)
                .map_err(Diagnostic::from)?
                .spec
                .links
        }
        Some(ArtifactKind::Adr) => {
            crate::artifact_catalog::load_adr_by_id(config, id)?
                .spec
                .govctl
                .links
        }
        Some(ArtifactKind::Work) => {
            crate::artifact_catalog::load_work_item_by_id(config, id)?
                .spec
                .govctl
                .links
        }
        Some(ArtifactKind::Guard) => {
            crate::artifact_catalog::load_guard_by_id(config, id)?
                .spec
                .govctl
                .links
        }
        Some(ArtifactKind::Conformance) => {
            crate::artifact_catalog::load_conformance_by_id(config, id)?
                .meta()
                .links
                .clone()
        }
        None => Vec::new(),
    })
}
