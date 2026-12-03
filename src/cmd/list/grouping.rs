//! `--sort-by` and `--group-by` for listings. [[RFC-0002:C-LIST-GROUPING]]

use crate::config::Config;
use crate::diagnostic::{Diagnostic, DiagnosticCode, DiagnosticResult};
use crate::model::ArtifactKind;

/// How a listing is ordered and grouped.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ListOrder {
    pub sort_by: Option<String>,
    pub group_by: Option<String>,
}

/// Reject a facet that is not declared for `kind`, and `owner` outside Work
/// Items, before any output.
pub(crate) fn validate(
    config: &Config,
    kind: ArtifactKind,
    order: &ListOrder,
) -> DiagnosticResult<()> {
    if let Some(facet) = &order.sort_by {
        validate_facet(config, kind, facet, "--sort-by")?;
    }
    match order.group_by.as_deref() {
        Some("owner") if kind == ArtifactKind::Work => Ok(()),
        Some("owner") => Err(Diagnostic::new(
            DiagnosticCode::E0801MissingRequiredArg,
            "--group-by owner applies only to Work Items",
            "owner",
        )),
        Some(facet) => validate_facet(config, kind, facet, "--group-by"),
        None => Ok(()),
    }
}

fn validate_facet(
    config: &Config,
    kind: ArtifactKind,
    facet: &str,
    flag: &str,
) -> DiagnosticResult<()> {
    let declared = config.tags.facets.get(facet).is_some_and(|declaration| {
        declaration
            .kinds
            .as_ref()
            .is_none_or(|kinds| kinds.iter().any(|allowed| allowed == kind.as_str()))
    });
    if declared {
        Ok(())
    } else {
        Err(Diagnostic::new(
            DiagnosticCode::E1105TagUnknown,
            format!(
                "{flag} {facet}: facet '{facet}' is not declared for {} artifacts",
                kind.as_str()
            ),
            facet,
        ))
    }
}

/// Stable sort by the facet's value order; artifacts without a value last.
/// Ties keep the incoming (ID) order.
pub(crate) fn sort_by_facet<T>(
    config: &Config,
    facet: &str,
    items: &mut [T],
    tags_of: impl Fn(&T) -> &[String],
) {
    items.sort_by_key(|item| {
        crate::cmd::tag::facets::value_rank(config, facet, tags_of(item))
            .map_or(usize::MAX, |(rank, _)| rank)
    });
}

/// Groups in order: one per facet value (or owner, by name), then the group
/// without one. Empty groups are omitted; items keep their order.
pub(crate) fn group<'a, T>(
    config: &Config,
    key: &str,
    items: &'a [T],
    tags_of: impl Fn(&T) -> &[String],
    owners_of: impl Fn(&T) -> &[String],
) -> Vec<(Option<String>, Vec<&'a T>)> {
    let names: Vec<String> = if key == "owner" {
        let mut owners: Vec<String> = items
            .iter()
            .flat_map(|item| owners_of(item).iter().cloned())
            .collect();
        owners.sort();
        owners.dedup();
        owners
    } else {
        config
            .tags
            .facets
            .get(key)
            .map(|declaration| declaration.values.clone())
            .unwrap_or_default()
    };
    let in_group = |item: &T, name: &str| {
        if key == "owner" {
            owners_of(item).iter().any(|owner| owner == name)
        } else {
            tags_of(item)
                .iter()
                .any(|tag| *tag == format!("{key}:{name}"))
        }
    };
    let mut groups: Vec<(Option<String>, Vec<&T>)> = names
        .iter()
        .map(|name| {
            let members = items.iter().filter(|item| in_group(item, name)).collect();
            (Some(name.clone()), members)
        })
        .collect();
    let ungrouped = items
        .iter()
        .filter(|item| !names.iter().any(|name| in_group(item, name)))
        .collect();
    groups.push((None, ungrouped));
    groups.retain(|(_, members)| !members.is_empty());
    groups
}
