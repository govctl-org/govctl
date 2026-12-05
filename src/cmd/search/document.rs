use crate::artifact_catalog::CatalogRecord;
use crate::config::Config;
use crate::diagnostic::{Diagnostic, DiagnosticResult};
use crate::load::{load_clause, load_rfc};
use crate::model::ArtifactKind;
use crate::model::{AdrEntry, ClauseEntry, ConformanceEntry, GuardEntry, RfcIndex, WorkItemEntry};
use crate::parse::{load_adr, load_conformance_case, load_guard, load_work_item};

#[derive(Debug, Clone)]
pub(super) struct SearchDocument {
    pub(super) kind: ArtifactKind,
    pub(super) id: String,
    pub(super) title: String,
    pub(super) path: String,
    pub(super) tags: Vec<String>,
    pub(super) status: Option<String>,
    pub(super) units: Vec<SearchUnit>,
}

/// One matchable unit of an artifact: the text of one field, or of one
/// element of a list field. The field is the artifact's edit path.
/// [[RFC-0002:C-SEARCH-COMMAND]]
#[derive(Debug, Clone)]
pub(super) struct SearchUnit {
    pub(super) field: String,
    pub(super) index: Option<usize>,
    pub(super) text: String,
}

/// The title unit carries the artifact ID in its indexed text: the title
/// row is the artifact's identity row, and artifact ID lookup must match
/// exactly one row per artifact. [[RFC-0002:C-SEARCH-COMMAND]]
fn title_unit(id: &str, title: &str) -> Option<SearchUnit> {
    unit("title", &format!("{id} {title}"))
}

fn unit(field: &str, text: &str) -> Option<SearchUnit> {
    (!text.trim().is_empty()).then(|| SearchUnit {
        field: field.to_string(),
        index: None,
        text: text.to_string(),
    })
}

fn indexed_units(field: &str, texts: impl Iterator<Item = String>) -> Vec<SearchUnit> {
    texts
        .enumerate()
        .filter(|(_, text)| !text.trim().is_empty())
        .map(|(index, text)| SearchUnit {
            field: field.to_string(),
            index: Some(index),
            text,
        })
        .collect()
}

fn collect(parts: Vec<Option<SearchUnit>>, lists: Vec<Vec<SearchUnit>>) -> Vec<SearchUnit> {
    parts
        .into_iter()
        .flatten()
        .chain(lists.into_iter().flatten())
        .collect()
}

pub(super) fn build(config: &Config, record: &CatalogRecord) -> DiagnosticResult<SearchDocument> {
    let path = record.absolute_path(config);
    match record.kind {
        ArtifactKind::Rfc => {
            let entry = load_rfc(config, &path).map_err(Diagnostic::from)?;
            Ok(rfc_document(config, &entry))
        }
        ArtifactKind::Clause => {
            let entry = load_clause(config, &path).map_err(Diagnostic::from)?;
            Ok(clause_document(config, record, &entry))
        }
        ArtifactKind::Adr => {
            let entry = load_adr(config, &path)?;
            Ok(adr_document(config, &entry))
        }
        ArtifactKind::Work => {
            let entry = load_work_item(config, &path)?;
            Ok(work_document(config, &entry))
        }
        ArtifactKind::Guard => {
            let entry = load_guard(config, &path)?;
            Ok(guard_document(config, &entry))
        }
        ArtifactKind::Conformance => {
            let entry = load_conformance_case(config, &path)?;
            Ok(conformance_document(config, &entry))
        }
    }
}

fn rfc_document(config: &Config, entry: &RfcIndex) -> SearchDocument {
    let rfc = &entry.rfc;
    // [[RFC-0002:C-SEARCH-COMMAND]]: changelog entries are indexed per
    // member under their nested paths. Entries enumerate in storage order,
    // which is newest-first, so changelog[0] is the current entry.
    let mut changelog_units = Vec::new();
    for (index, entry) in rfc.changelog.iter().enumerate() {
        if let Some(unit) = unit(&format!("changelog[{index}].version"), &entry.version) {
            changelog_units.push(unit);
        }
        // The edit view exposes the stored notes as `summary`.
        if let Some(notes) = &entry.notes
            && let Some(unit) = unit(&format!("changelog[{index}].summary"), notes)
        {
            changelog_units.push(unit);
        }
        for (member, texts) in [
            ("added", &entry.added),
            ("changed", &entry.changed),
            ("deprecated", &entry.deprecated),
            ("removed", &entry.removed),
            ("fixed", &entry.fixed),
            ("security", &entry.security),
        ] {
            changelog_units.extend(indexed_units(
                &format!("changelog[{index}].{member}"),
                texts.iter().cloned(),
            ));
        }
    }
    let units = collect(
        vec![title_unit(&rfc.rfc_id, &rfc.title)],
        vec![
            indexed_units("owners", rfc.owners.iter().cloned()),
            indexed_units("refs", rfc.refs.iter().cloned()),
            indexed_units("tags", rfc.tags.iter().cloned()),
            changelog_units,
        ],
    );
    SearchDocument {
        kind: ArtifactKind::Rfc,
        id: rfc.rfc_id.clone(),
        title: rfc.title.clone(),
        path: config.display_string(&entry.path),
        tags: rfc.tags.clone(),
        status: Some(format!("{}/{}", rfc.status.as_ref(), rfc.phase.as_ref())),
        units,
    }
}

fn clause_document(config: &Config, record: &CatalogRecord, entry: &ClauseEntry) -> SearchDocument {
    let clause = &entry.spec;
    let units = collect(
        vec![
            title_unit(&record.id, &clause.title),
            unit("text", &clause.text),
        ],
        vec![
            indexed_units("anchors", clause.anchors.iter().cloned()),
            indexed_units("tags", clause.tags.iter().cloned()),
        ],
    );
    SearchDocument {
        kind: ArtifactKind::Clause,
        id: record.id.clone(),
        title: clause.title.clone(),
        path: config.display_string(&entry.path),
        tags: clause.tags.clone(),
        status: Some(clause.status.as_ref().to_string()),
        units,
    }
}

fn adr_document(config: &Config, entry: &AdrEntry) -> SearchDocument {
    let meta = &entry.spec.govctl;
    let content = &entry.spec.content;
    // [[RFC-0002:C-SEARCH-COMMAND]]: nested content is indexed under its
    // edit path, so a row locates exactly the member that matched.
    let mut alternative_units = Vec::new();
    for (index, alternative) in content.alternatives.iter().enumerate() {
        if let Some(unit) = unit(&format!("alternatives[{index}].text"), &alternative.text) {
            alternative_units.push(unit);
        }
        alternative_units.extend(indexed_units(
            &format!("alternatives[{index}].pros"),
            alternative.pros.iter().cloned(),
        ));
        alternative_units.extend(indexed_units(
            &format!("alternatives[{index}].cons"),
            alternative.cons.iter().cloned(),
        ));
        if let Some(reason) = &alternative.rejection_reason
            && let Some(unit) = unit(&format!("alternatives[{index}].rejection_reason"), reason)
        {
            alternative_units.push(unit);
        }
    }
    let units = collect(
        vec![
            title_unit(&meta.id, &meta.title),
            unit("context", &content.context),
            unit("decision", &content.decision),
            unit("consequences", &content.consequences),
        ],
        vec![
            indexed_units("refs", meta.refs.iter().cloned()),
            indexed_units("tags", meta.tags.iter().cloned()),
            alternative_units,
        ],
    );
    SearchDocument {
        kind: ArtifactKind::Adr,
        id: meta.id.clone(),
        title: meta.title.clone(),
        path: config.display_string(&entry.path),
        tags: meta.tags.clone(),
        status: Some(meta.status.as_ref().to_string()),
        units,
    }
}

fn work_document(config: &Config, entry: &WorkItemEntry) -> SearchDocument {
    let meta = &entry.spec.govctl;
    let content = &entry.spec.content;
    let units = collect(
        vec![
            title_unit(&meta.id, &meta.title),
            unit("description", &content.description),
        ],
        vec![
            indexed_units("refs", meta.refs.iter().cloned()),
            indexed_units("depends_on", meta.depends_on.iter().cloned()),
            indexed_units("tags", meta.tags.iter().cloned()),
            indexed_units("owners", meta.owners.iter().cloned()),
            indexed_units(
                "acceptance_criteria",
                content
                    .acceptance_criteria
                    .iter()
                    .map(|item| item.text.clone()),
            ),
            indexed_units("notes", content.notes.iter().cloned()),
        ],
    );
    SearchDocument {
        kind: ArtifactKind::Work,
        id: meta.id.clone(),
        title: meta.title.clone(),
        path: config.display_string(&entry.path),
        tags: meta.tags.clone(),
        status: Some(meta.status.as_ref().to_string()),
        units,
    }
}

fn guard_document(config: &Config, entry: &GuardEntry) -> SearchDocument {
    let meta = &entry.spec.govctl;
    let pattern = entry.spec.check.pattern.clone().unwrap_or_default();
    let units = collect(
        vec![
            title_unit(&meta.id, &meta.title),
            unit("command", &entry.spec.check.command),
            unit("pattern", &pattern),
        ],
        vec![
            indexed_units("refs", meta.refs.iter().cloned()),
            indexed_units("tags", meta.tags.iter().cloned()),
        ],
    );
    SearchDocument {
        kind: ArtifactKind::Guard,
        id: meta.id.clone(),
        title: meta.title.clone(),
        path: config.display_string(&entry.path),
        tags: meta.tags.clone(),
        status: None,
        units,
    }
}

fn conformance_document(config: &Config, entry: &ConformanceEntry) -> SearchDocument {
    let meta = entry.meta();
    let requirements = entry
        .spec
        .case
        .requirements
        .iter()
        .map(|requirement| format!("{}@{}", requirement.clause_ref, requirement.version));
    let units = collect(
        vec![
            title_unit(&meta.id, &meta.title),
            unit("path", &entry.spec.case.path),
            unit("selector", &entry.spec.case.selector),
        ],
        vec![
            indexed_units("tags", meta.tags.iter().cloned()),
            indexed_units("guards", entry.spec.case.guards.iter().cloned()),
            indexed_units("requirements", requirements),
        ],
    );
    SearchDocument {
        kind: ArtifactKind::Conformance,
        id: meta.id.clone(),
        title: meta.title.clone(),
        path: config.display_string(&entry.path),
        tags: meta.tags.clone(),
        status: None,
        units,
    }
}
