//! `govctl export`: a versioned, read-only document of governed state.
//! [[RFC-0011:C-EXPORT]]

use crate::config::Config;
use crate::diagnostic::{Diagnostic, DiagnosticCode, DiagnosticResult, Diagnostics};
use serde_json::{Map, Value, json};

/// Increase only when a field is removed, renamed, or changes meaning.
pub const EXPORT_FORMAT_VERSION: u32 = 1;

/// Load the full project index and verification guards, returning all
/// unloadable-file diagnostics together per [[RFC-0002:C-ARTIFACT-LOADING]].
pub(crate) fn load_project_and_guards(
    config: &Config,
) -> Result<(crate::model::ProjectIndex, Vec<crate::model::GuardEntry>), Diagnostics> {
    let project = crate::load::load_project(config);
    let guards = crate::parse::load_guards(config);
    match (project, guards) {
        (Ok(index), Ok(guards)) => Ok((index, guards)),
        (project, guards) => {
            let mut diagnostics = project.err().unwrap_or_default();
            diagnostics.extend(guards.err());
            Err(diagnostics)
        }
    }
}

pub fn export(config: &Config) -> DiagnosticResult<Diagnostics> {
    // [[RFC-0002:C-ARTIFACT-LOADING]]: every unloadable file is named and no
    // document is written.
    let (index, guards) = match load_project_and_guards(config) {
        Ok(loaded) => loaded,
        Err(diagnostics) => return Ok(diagnostics),
    };

    let mut artifacts = Vec::new();
    let mut rfcs: Vec<_> = index.rfcs.iter().collect();
    rfcs.sort_by(|a, b| a.rfc.rfc_id.cmp(&b.rfc.rfc_id));
    for rfc in &rfcs {
        let meta = &rfc.rfc;
        let mut entry = base(
            &meta.rfc_id,
            "rfc",
            &meta.title,
            &meta.tags,
            &meta.refs,
            &meta.links,
        );
        entry.insert("status".into(), json!(meta.status.as_ref()));
        entry.insert("phase".into(), json!(meta.phase.as_ref()));
        entry.insert("version".into(), json!(meta.version));
        entry.insert("owners".into(), json!(meta.owners));
        artifacts.push(Value::Object(entry));
    }
    let mut clauses: Vec<_> = index
        .iter_clauses()
        .map(|(rfc, clause)| {
            (
                format!("{}:{}", rfc.rfc.rfc_id, clause.spec.clause_id),
                clause,
            )
        })
        .collect();
    clauses.sort_by(|a, b| a.0.cmp(&b.0));
    for (id, clause) in &clauses {
        let spec = &clause.spec;
        let mut entry = base(id, "clause", &spec.title, &spec.tags, &[], &spec.links);
        entry.insert("status".into(), json!(spec.status.as_ref()));
        entry.insert("clause_kind".into(), json!(spec.kind.as_ref()));
        insert_some(&mut entry, "since", spec.since.as_deref());
        insert_some(&mut entry, "superseded_by", spec.superseded_by.as_deref());
        artifacts.push(Value::Object(entry));
    }
    let mut adrs: Vec<_> = index.adrs.iter().collect();
    adrs.sort_by(|a, b| a.meta().id.cmp(&b.meta().id));
    for adr in &adrs {
        let meta = adr.meta();
        let mut entry = base(
            &meta.id,
            "adr",
            &meta.title,
            &meta.tags,
            &meta.refs,
            &meta.links,
        );
        entry.insert("status".into(), json!(meta.status.as_ref()));
        entry.insert("date".into(), json!(meta.date));
        insert_some(&mut entry, "superseded_by", meta.superseded_by.as_deref());
        artifacts.push(Value::Object(entry));
    }
    let mut work: Vec<_> = index.work_items.iter().collect();
    work.sort_by(|a, b| a.meta().id.cmp(&b.meta().id));
    for item in &work {
        let meta = item.meta();
        let mut entry = base(
            &meta.id,
            "work",
            &meta.title,
            &meta.tags,
            &meta.refs,
            &meta.links,
        );
        entry.insert("status".into(), json!(meta.status.as_ref()));
        entry.insert("owners".into(), json!(meta.owners));
        entry.insert("depends_on".into(), json!(meta.depends_on));
        insert_some(&mut entry, "created", meta.created.as_deref());
        insert_some(&mut entry, "started", meta.started.as_deref());
        insert_some(&mut entry, "completed", meta.completed.as_deref());
        artifacts.push(Value::Object(entry));
    }
    let mut guards: Vec<_> = guards.iter().collect();
    guards.sort_by(|a, b| a.meta().id.cmp(&b.meta().id));
    for guard in &guards {
        let meta = guard.meta();
        artifacts.push(Value::Object(base(
            &meta.id,
            "guard",
            &meta.title,
            &meta.tags,
            &meta.refs,
            &meta.links,
        )));
    }
    let mut cases: Vec<_> = index.conformance_cases.iter().collect();
    cases.sort_by(|a, b| a.meta().id.cmp(&b.meta().id));
    for case in &cases {
        let meta = case.meta();
        let mut entry = base(
            &meta.id,
            "conformance",
            &meta.title,
            &meta.tags,
            &[],
            &meta.links,
        );
        let requirements: Vec<String> = case
            .spec
            .case
            .requirements
            .iter()
            .map(|binding| format!("{}@{}", binding.clause_ref, binding.version))
            .collect();
        entry.insert("requirements".into(), json!(requirements));
        entry.insert("guards".into(), json!(case.spec.case.guards));
        artifacts.push(Value::Object(entry));
    }

    let document = json!({
        "format_version": EXPORT_FORMAT_VERSION,
        "artifacts": artifacts,
    });
    let text = serde_json::to_string_pretty(&document).map_err(|err| {
        Diagnostic::new(
            DiagnosticCode::E0903UnexpectedError,
            format!("Failed to serialize export: {err}"),
            "export",
        )
    })?;
    println!("{text}");
    Ok(vec![])
}

fn base(
    id: &str,
    kind: &str,
    title: &str,
    tags: &[String],
    refs: &[String],
    links: &[crate::model::Link],
) -> Map<String, Value> {
    let mut facets: Map<String, Value> = Map::new();
    for tag in tags {
        if let crate::cmd::tag::facets::TagRef::Facet { facet, value } =
            crate::cmd::tag::facets::parse(tag)
        {
            let values = facets.entry(facet.to_string()).or_insert_with(|| json!([]));
            if let Value::Array(values) = values {
                values.push(json!(value));
            }
        }
    }
    let mut entry = Map::new();
    entry.insert("id".into(), json!(id));
    entry.insert("kind".into(), json!(kind));
    entry.insert("title".into(), json!(title));
    entry.insert("tags".into(), json!(tags));
    entry.insert("facets".into(), Value::Object(facets));
    entry.insert("refs".into(), json!(refs));
    entry.insert("links".into(), json!(links));
    entry
}

fn insert_some(entry: &mut Map<String, Value>, key: &str, value: Option<&str>) {
    if let Some(value) = value {
        entry.insert(key.into(), json!(value));
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn base_groups_facet_values_and_keeps_plain_tags() {
        let tags = vec![
            "cli".to_string(),
            "area:a".to_string(),
            "area:b".to_string(),
        ];
        let entry = super::base("X", "work", "T", &tags, &[], &[]);
        assert_eq!(entry["facets"], serde_json::json!({ "area": ["a", "b"] }));
        assert_eq!(entry["tags"], serde_json::json!(tags));
        let mut entry = entry;
        super::insert_some(&mut entry, "since", None);
        assert!(!entry.contains_key("since"));
    }
}
