//! `govctl external apply`: the adapter write path for tracker-owned values.
//! [[RFC-0011:C-EXTERNAL-APPLY]] [[ADR-0080]]

use crate::cmd::edit::adapter::{
    AdrTomlAdapter, ClauseTomlAdapter, ConformanceTomlAdapter, DocAdapter, GuardTomlAdapter,
    RfcTomlAdapter, TomlAdapter, WorkTomlAdapter,
};
use crate::cmd::tag::facets::{TagRef, parse};
use crate::config::Config;
use crate::diagnostic::{Diagnostic, DiagnosticCode, DiagnosticResult, Diagnostics};
use crate::model::{ArtifactKind, Link};
use crate::write::WriteOp;
use serde::Deserialize;
use std::collections::{BTreeMap, HashMap};
use std::path::Path;

/// Change-file versions this binary applies.
pub const SUPPORTED_FORMAT_VERSION: u32 = 1;

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct ChangeFile {
    format_version: u32,
    changes: Vec<Change>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Change {
    id: String,
    #[serde(default)]
    facets: BTreeMap<String, Option<FacetValue>>,
    #[serde(default)]
    add_links: Vec<Link>,
    #[serde(default)]
    remove_links: Vec<String>,
}

#[derive(Debug, Deserialize)]
#[serde(untagged)]
enum FacetValue {
    One(String),
    Many(Vec<String>),
}

impl FacetValue {
    fn values(&self) -> Vec<String> {
        match self {
            Self::One(value) => vec![value.clone()],
            Self::Many(values) => values.clone(),
        }
    }
}

/// An artifact's tags and links as loaded, and where they live.
struct Current {
    kind: ArtifactKind,
    path: std::path::PathBuf,
    tags: Vec<String>,
    links: Vec<Link>,
}

pub fn apply(config: &Config, file: &Path, op: WriteOp) -> DiagnosticResult<Diagnostics> {
    let location = file.display().to_string();
    let invalid = |message: String| {
        Diagnostic::new(
            DiagnosticCode::E1110ExternalChangeInvalid,
            message,
            &location,
        )
    };
    let text = std::fs::read_to_string(file)
        .map_err(|err| Diagnostic::io_error("read change file", err, &location))?;
    let change_file: ChangeFile = serde_json::from_str(&text)
        .map_err(|err| invalid(format!("Invalid change file: {err}")))?;
    if change_file.format_version != SUPPORTED_FORMAT_VERSION {
        return Err(invalid(format!(
            "Unsupported change file format_version {} (supported: {SUPPORTED_FORMAT_VERSION})",
            change_file.format_version
        )));
    }

    let mut current = match load_current(config)? {
        Ok(current) => current,
        Err(unloadable) => return Ok(unloadable),
    };

    let mut errors = Vec::new();
    let mut changed: Vec<String> = Vec::new();
    for change in &change_file.changes {
        let Some(entry) = current.get_mut(&change.id) else {
            errors.push(invalid(format!("Unknown artifact: {}", change.id)));
            continue;
        };
        if (!change.add_links.is_empty() || !change.remove_links.is_empty())
            && config.schema.version < crate::cmd::migrate::FACET_TAG_SCHEMA_VERSION
        {
            errors.push(Diagnostic::new(
                DiagnosticCode::E0505MigrationRequired,
                format!(
                    "{}: links need schema version {}. Run `govctl migrate` to enable them.",
                    change.id,
                    crate::cmd::migrate::FACET_TAG_SCHEMA_VERSION
                ),
                &location,
            ));
            continue;
        }
        let before = (entry.tags.clone(), entry.links.clone());
        apply_facets(config, change, entry, &mut errors, &invalid);
        apply_links(change, entry, &mut errors, &invalid);
        validate_result(config, &change.id, entry, &mut errors, &invalid);
        if (entry.tags.clone(), entry.links.clone()) != before && !changed.contains(&change.id) {
            changed.push(change.id.clone());
        }
    }
    if !errors.is_empty() {
        return Ok(errors);
    }

    if op.is_preview() {
        for id in &changed {
            println!("Would update {id}");
        }
    } else {
        // All or nothing: restore every file already written if a later write
        // fails. [[RFC-0011:C-EXTERNAL-APPLY]]
        let mut originals = Vec::new();
        for id in &changed {
            let path = &current[id].path;
            let original = std::fs::read(path).map_err(|err| {
                Diagnostic::io_error("read artifact", err, path.display().to_string())
            })?;
            originals.push((path.clone(), original));
        }
        for (written, id) in changed.iter().enumerate() {
            if let Err(err) = write(config, id, &current[id], op) {
                for (path, original) in originals.iter().take(written + 1) {
                    let _ = std::fs::write(path, original);
                }
                return Err(err);
            }
        }
        for id in &changed {
            println!("Updated {id}");
        }
    }
    if changed.is_empty() {
        println!("No changes");
    }
    Ok(vec![])
}

fn apply_facets(
    config: &Config,
    change: &Change,
    entry: &mut Current,
    errors: &mut Vec<Diagnostic>,
    invalid: &impl Fn(String) -> Diagnostic,
) {
    for (facet, value) in &change.facets {
        let Some(declaration) = config.tags.facets.get(facet) else {
            errors.push(invalid(format!(
                "{}: facet '{facet}' is not declared",
                change.id
            )));
            continue;
        };
        if !declaration.is_external() {
            errors.push(invalid(format!(
                "{}: facet '{facet}' is not managed_by = \"external\"",
                change.id
            )));
            continue;
        }
        let values = value.as_ref().map(FacetValue::values).unwrap_or_default();
        if declaration.single && values.len() > 1 {
            errors.push(invalid(format!(
                "{}: single-value facet '{facet}' was given {} values",
                change.id,
                values.len()
            )));
            continue;
        }
        entry.tags.retain(
            |tag| !matches!(parse(tag), TagRef::Facet { facet: name, .. } if name == facet),
        );
        for value in values {
            let tag = format!("{facet}:{value}");
            if !entry.tags.contains(&tag) {
                entry.tags.push(tag);
            }
        }
    }
}

fn apply_links(
    change: &Change,
    entry: &mut Current,
    errors: &mut Vec<Diagnostic>,
    invalid: &impl Fn(String) -> Diagnostic,
) {
    entry
        .links
        .retain(|link| !change.remove_links.contains(&link.url));
    for link in &change.add_links {
        if !is_absolute_url(&link.url) {
            errors.push(invalid(format!(
                "{}: link URL '{}' is not absolute",
                change.id, link.url
            )));
        }
        if !LINK_KINDS.contains(&link.kind.as_str()) {
            errors.push(invalid(format!(
                "{}: link kind '{}' is not one of {}",
                change.id,
                link.kind,
                LINK_KINDS.join(", ")
            )));
        }
        if link.label.as_deref() == Some("") {
            errors.push(invalid(format!(
                "{}: link label must not be empty",
                change.id
            )));
        }
        if entry.links.iter().any(|existing| existing.url == link.url) {
            errors.push(invalid(format!(
                "{}: already links to {}",
                change.id, link.url
            )));
        } else {
            entry.links.push(link.clone());
        }
    }
}

fn validate_result(
    config: &Config,
    id: &str,
    entry: &Current,
    errors: &mut Vec<Diagnostic>,
    invalid: &impl Fn(String) -> Diagnostic,
) {
    for tag in &entry.tags {
        if let Err(diagnostic) = crate::cmd::tag::validate_artifact_tag(config, id, tag, id) {
            errors.push(invalid(diagnostic.message));
        }
    }
    for (facet, values) in crate::cmd::tag::facets::single_facet_conflicts(config, &entry.tags) {
        errors.push(invalid(format!(
            "{id}: single-value facet '{facet}' would have {}",
            values.join(", ")
        )));
    }
}

const LINK_KINDS: &[&str] = &["issue", "merge-request", "milestone", "discussion", "other"];

/// `scheme://rest` with no whitespace, as the bundled schemas require.
fn is_absolute_url(url: &str) -> bool {
    let Some((scheme, rest)) = url.split_once("://") else {
        return false;
    };
    let mut chars = scheme.chars();
    chars.next().is_some_and(|c| c.is_ascii_alphabetic())
        && chars.all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '.' | '-'))
        && !rest.is_empty()
        && !rest.chars().any(char::is_whitespace)
}

/// Every artifact's tags and links, or the diagnostics naming unloadable files.
fn load_current(
    config: &Config,
) -> DiagnosticResult<Result<HashMap<String, Current>, Diagnostics>> {
    let project = crate::load::load_project(config);
    let guards = crate::parse::load_guards(config);
    let (index, guards) = match (project, guards) {
        (Ok(index), Ok(guards)) => (index, guards),
        (project, guards) => {
            let mut diagnostics = project.err().unwrap_or_default();
            diagnostics.extend(guards.err());
            return Ok(Err(diagnostics));
        }
    };
    let mut current = HashMap::new();
    let mut put = |id: String, kind, path: &Path, tags: &[String], links: &[Link]| {
        current.insert(
            id,
            Current {
                kind,
                path: path.to_path_buf(),
                tags: tags.to_vec(),
                links: links.to_vec(),
            },
        );
    };
    for rfc in &index.rfcs {
        put(
            rfc.rfc.rfc_id.clone(),
            ArtifactKind::Rfc,
            &rfc.path,
            &rfc.rfc.tags,
            &rfc.rfc.links,
        );
    }
    for (rfc, clause) in index.iter_clauses() {
        let id = format!("{}:{}", rfc.rfc.rfc_id, clause.spec.clause_id);
        put(
            id,
            ArtifactKind::Clause,
            &clause.path,
            &clause.spec.tags,
            &clause.spec.links,
        );
    }
    for adr in &index.adrs {
        let meta = adr.meta();
        put(
            meta.id.clone(),
            ArtifactKind::Adr,
            &adr.path,
            &meta.tags,
            &meta.links,
        );
    }
    for item in &index.work_items {
        let meta = item.meta();
        put(
            meta.id.clone(),
            ArtifactKind::Work,
            &item.path,
            &meta.tags,
            &meta.links,
        );
    }
    for guard in &guards {
        let meta = guard.meta();
        put(
            meta.id.clone(),
            ArtifactKind::Guard,
            &guard.path,
            &meta.tags,
            &meta.links,
        );
    }
    for case in &index.conformance_cases {
        let meta = case.meta();
        put(
            meta.id.clone(),
            ArtifactKind::Conformance,
            &case.path,
            &meta.tags,
            &meta.links,
        );
    }
    Ok(Ok(current))
}

fn write(config: &Config, id: &str, entry: &Current, op: WriteOp) -> DiagnosticResult<()> {
    let (tags, links) = (entry.tags.clone(), entry.links.clone());
    match entry.kind {
        ArtifactKind::Rfc => {
            let mut doc = RfcTomlAdapter::load(config, id)?;
            doc.data.tags = tags;
            doc.data.links = links;
            RfcTomlAdapter::write(config, &doc, op)
        }
        ArtifactKind::Clause => {
            let mut doc = ClauseTomlAdapter::load(config, id)?;
            doc.data.tags = tags;
            doc.data.links = links;
            ClauseTomlAdapter::write(config, &doc, op)
        }
        ArtifactKind::Adr => {
            let mut item = AdrTomlAdapter::load(config, id)?;
            item.spec.govctl.tags = tags;
            item.spec.govctl.links = links;
            AdrTomlAdapter::write(config, &item, op)
        }
        ArtifactKind::Work => {
            let mut item = WorkTomlAdapter::load(config, id)?;
            item.spec.govctl.tags = tags;
            item.spec.govctl.links = links;
            WorkTomlAdapter::write(config, &item, op)
        }
        ArtifactKind::Guard => {
            let mut item = GuardTomlAdapter::load(config, id)?;
            item.spec.govctl.tags = tags;
            item.spec.govctl.links = links;
            GuardTomlAdapter::write(config, &item, op)
        }
        ArtifactKind::Conformance => {
            let mut item = ConformanceTomlAdapter::load(config, id)?;
            item.spec.govctl.tags = tags;
            item.spec.govctl.links = links;
            ConformanceTomlAdapter::write(config, &item, op)
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn absolute_urls_need_a_scheme_and_no_whitespace() {
        assert!(super::is_absolute_url("https://t.example/1"));
        assert!(super::is_absolute_url("git+ssh://host/repo"));
        for url in [
            "t.example",
            "://x",
            "1http://x",
            "https://",
            "https://a b",
            "ht_tp://x",
        ] {
            assert!(!super::is_absolute_url(url), "{url}");
        }
    }
}
