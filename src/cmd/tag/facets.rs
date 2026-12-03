//! Facet tags: `facet:value` classification. [[RFC-0002:C-FACET-TAGS]]

use crate::config::Config;
use crate::diagnostic::{Diagnostic, DiagnosticCode, DiagnosticResult};
use crate::model::ArtifactKind;
use std::collections::BTreeMap;

/// A tag as written in an artifact's `tags` array.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum TagRef<'a> {
    Plain(&'a str),
    Facet { facet: &'a str, value: &'a str },
}

pub(crate) fn parse(tag: &str) -> TagRef<'_> {
    match tag.split_once(':') {
        Some((facet, value)) => TagRef::Facet { facet, value },
        None => TagRef::Plain(tag),
    }
}

/// `[a-z][a-z0-9-]*`, the grammar of plain tags, facet names, and values.
pub(crate) fn is_tag_name(text: &str) -> bool {
    let mut chars = text.chars();
    chars.next().is_some_and(|first| first.is_ascii_lowercase())
        && chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
}

fn migrate_hint(file: &str) -> Diagnostic {
    Diagnostic::new(
        DiagnosticCode::E0505MigrationRequired,
        format!(
            "Facet tags need schema version {}. Run `govctl migrate` to enable them.",
            crate::cmd::migrate::FACET_TAG_SCHEMA_VERSION
        ),
        file,
    )
}

fn facets_enabled(config: &Config) -> bool {
    config.schema.version >= crate::cmd::migrate::FACET_TAG_SCHEMA_VERSION
}

/// Validate one facet tag for an artifact of `kind` (when known).
pub(crate) fn validate_facet_tag(
    config: &Config,
    facet: &str,
    value: &str,
    kind: Option<ArtifactKind>,
    subject: &str,
    file: &str,
) -> DiagnosticResult<()> {
    if !facets_enabled(config) {
        return Err(migrate_hint(file));
    }
    if !is_tag_name(facet) || !is_tag_name(value) {
        return Err(Diagnostic::new(
            DiagnosticCode::E1101TagInvalidFormat,
            format!(
                "{subject}: invalid facet tag '{facet}:{value}': facet and value must each match ^[a-z][a-z0-9-]*$"
            ),
            file,
        ));
    }
    let Some(declaration) = config.tags.facets.get(facet) else {
        return Err(Diagnostic::new(
            DiagnosticCode::E1105TagUnknown,
            format!(
                "{subject}: facet '{facet}' is not declared. Declare it with: govctl tag new {facet}:{value}"
            ),
            file,
        ));
    };
    if !declaration.values.iter().any(|known| known == value) {
        return Err(Diagnostic::new(
            DiagnosticCode::E1105TagUnknown,
            format!(
                "{subject}: '{value}' is not a value of facet '{facet}' (values: {}). Add it with: govctl tag new {facet}:{value}",
                declaration.values.join(", ")
            ),
            file,
        ));
    }
    if let (Some(kind), Some(kinds)) = (kind, &declaration.kinds)
        && !kinds.iter().any(|allowed| allowed == kind.as_str())
    {
        return Err(Diagnostic::new(
            DiagnosticCode::E1107TagFacetKind,
            format!(
                "{subject}: facet '{facet}' is not allowed on {} artifacts (kinds: {})",
                kind.as_str(),
                kinds.join(", ")
            ),
            file,
        ));
    }
    Ok(())
}

/// Fail when `tag` is a value of a facet the tracker owns: ordinary edits may
/// not change it. [[RFC-0011:C-EXTERNAL-FACETS]]
pub(crate) fn ensure_locally_managed(
    config: &Config,
    tag: &str,
    file: &str,
) -> DiagnosticResult<()> {
    let facet = match parse(tag) {
        TagRef::Facet { facet, .. } => facet,
        TagRef::Plain(name) => name,
    };
    if config
        .tags
        .facets
        .get(facet)
        .is_some_and(crate::config::FacetConfig::is_external)
    {
        return Err(Diagnostic::new(
            DiagnosticCode::E1109TagFacetExternal,
            format!(
                "Facet '{facet}' is managed by the tracker; its values change only through `govctl external apply`"
            ),
            file,
        ));
    }
    Ok(())
}

/// Single-value facets that `tags` carries more than once, each with its values.
pub(crate) fn single_facet_conflicts(
    config: &Config,
    tags: &[String],
) -> Vec<(String, Vec<String>)> {
    let mut by_facet: BTreeMap<&str, Vec<String>> = BTreeMap::new();
    for tag in tags {
        if let TagRef::Facet { facet, value } = parse(tag) {
            by_facet.entry(facet).or_default().push(value.to_string());
        }
    }
    by_facet
        .into_iter()
        .filter(|(facet, values)| {
            values.len() > 1
                && config
                    .tags
                    .facets
                    .get(*facet)
                    .is_some_and(|declaration| declaration.single)
        })
        .map(|(facet, values)| (facet.to_string(), values))
        .collect()
}

/// Problems with the facet declarations in `gov/config.toml`.
pub(crate) fn validate_declarations(config: &Config) -> Vec<Diagnostic> {
    let file = config.config_location();
    let mut diagnostics = Vec::new();
    if config.tags.facets.is_empty() {
        return diagnostics;
    }
    if !facets_enabled(config) {
        diagnostics.push(migrate_hint(&file));
        return diagnostics;
    }
    let invalid = |message: String| {
        Diagnostic::new(
            DiagnosticCode::E1108TagFacetDeclarationInvalid,
            message,
            &file,
        )
    };
    for (name, declaration) in &config.tags.facets {
        if !is_tag_name(name) {
            diagnostics.push(invalid(format!(
                "Facet name '{name}' must match ^[a-z][a-z0-9-]*$"
            )));
        }
        if declaration.values.is_empty() {
            diagnostics.push(invalid(format!("Facet '{name}' declares no values")));
        }
        let mut seen = std::collections::HashSet::new();
        for value in &declaration.values {
            if !is_tag_name(value) {
                diagnostics.push(invalid(format!(
                    "Facet '{name}' value '{value}' must match ^[a-z][a-z0-9-]*$"
                )));
            }
            if !seen.insert(value) {
                diagnostics.push(invalid(format!("Facet '{name}' repeats value '{value}'")));
            }
        }
        for kind in declaration.kinds.iter().flatten() {
            if ArtifactKind::parse(kind).is_none() {
                diagnostics.push(invalid(format!(
                    "Facet '{name}' names unknown kind '{kind}' (kinds: rfc, clause, adr, work, guard, conformance)"
                )));
            }
        }
        if let Some(owner) = declaration.managed_by.as_deref()
            && owner != "local"
            && owner != "external"
        {
            diagnostics.push(invalid(format!(
                "Facet '{name}' managed_by must be \"local\" or \"external\", not \"{owner}\""
            )));
        }
        if name == "owner" {
            diagnostics.push(invalid(
                "Facet name 'owner' is reserved for --group-by owner".to_string(),
            ));
        }
        if config.tags.allowed.iter().any(|plain| plain == name) {
            diagnostics.push(invalid(format!(
                "Plain tag '{name}' has the same name as a facet; rename or remove one of them"
            )));
        }
    }
    diagnostics
}

/// Whether `tags` satisfies a tag filter: every plain tag and every facet named
/// by the filter must match, and values of the same facet are alternatives.
pub(crate) fn tags_match<S: AsRef<str>>(filters: &[S], tags: &[String]) -> bool {
    let mut facet_values: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
    for filter in filters {
        match parse(filter.as_ref()) {
            TagRef::Plain(plain) => {
                if !tags.iter().any(|tag| tag == plain) {
                    return false;
                }
            }
            TagRef::Facet { facet, value } => facet_values.entry(facet).or_default().push(value),
        }
    }
    facet_values.into_iter().all(|(facet, values)| {
        values.iter().any(|value| {
            tags.iter()
                .any(|tag| parse(tag) == TagRef::Facet { facet, value })
        })
    })
}

/// The value order of `facet` for `tag`, when the tag carries that facet.
pub(crate) fn value_rank(config: &Config, facet: &str, tags: &[String]) -> Option<(usize, String)> {
    let declaration = config.tags.facets.get(facet)?;
    tags.iter().find_map(|tag| match parse(tag) {
        TagRef::Facet { facet: name, value } if name == facet => declaration
            .values
            .iter()
            .position(|known| known == value)
            .map(|rank| (rank, value.to_string())),
        _ => None,
    })
}

#[cfg(test)]
#[path = "facets_tests.rs"]
mod tests;
