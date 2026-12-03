//! Tag management commands: new, delete, list.
//!
//! Implements controlled-vocabulary tag operations per [[RFC-0002:C-RESOURCES]].
//! Tags are stored in `gov/config.toml` under `[tags] allowed`.

pub(crate) mod facets;
mod registry;

use crate::OutputFormat;
use crate::cmd::output::{print_json_array, table_with_bold_headers};
use crate::config::Config;
use crate::diagnostic::{Diagnostic, DiagnosticCode, DiagnosticResult, Diagnostics};
use crate::load::load_rfcs;
use crate::parse::{load_adrs, load_work_items};
use comfy_table::Cell;
use registry::{
    get_allowed_tags, has_allowed_tag, read_config_table, set_allowed_tags, validate_tag_format,
    write_config_table,
};
pub(crate) use registry::{validate_artifact_tag, validate_registered_tag};
use serde::Serialize;
use std::collections::HashMap;

#[derive(Serialize)]
struct TagEntry {
    tag: String,
    usage: usize,
}

/// Add a new allowed tag to `config.toml` `[tags] allowed`.
pub fn tag_new(
    config: &Config,
    tag: &str,
    single: bool,
    kinds: &[String],
    op: crate::write::WriteOp,
) -> DiagnosticResult<Diagnostics> {
    if let facets::TagRef::Facet { facet, value } = facets::parse(tag) {
        return facet_value_new(config, facet, value, single, kinds, op);
    }
    if single || !kinds.is_empty() {
        return Err(Diagnostic::new(
            DiagnosticCode::E0801MissingRequiredArg,
            "--single and --kinds apply only to a facet tag (facet:value)",
            tag,
        ));
    }
    if config.tags.facets.contains_key(tag) {
        return Err(Diagnostic::new(
            DiagnosticCode::E1102TagAlreadyExists,
            format!("'{tag}' is a facet; a plain tag cannot share its name"),
            tag,
        ));
    }
    validate_tag_format(tag)?;

    let mut table = read_config_table(config)?;
    let mut allowed = get_allowed_tags(&table, &config.config_location())?;

    if has_allowed_tag(&allowed, tag) {
        return Err(Diagnostic::new(
            DiagnosticCode::E1102TagAlreadyExists,
            format!("Tag '{tag}' already exists in [tags] allowed"),
            tag,
        ));
    }

    allowed.push(tag.to_string());
    set_allowed_tags(&mut table, allowed, &config.config_location())?;

    if !op.is_preview() {
        write_config_table(config, &table)?;
        println!("Added tag: {tag}");
    } else {
        println!("Would add tag: {tag}");
    }
    Ok(vec![])
}

/// Remove an allowed tag from `config.toml` `[tags] allowed`.
/// Fails if any artifact still references the tag.
pub fn tag_delete(
    config: &Config,
    tag: &str,
    op: crate::write::WriteOp,
) -> DiagnosticResult<Diagnostics> {
    if let facets::TagRef::Facet { facet, value } = facets::parse(tag) {
        return facet_value_delete(config, facet, value, op);
    }
    let mut table = read_config_table(config)?;
    let allowed = get_allowed_tags(&table, &config.config_location())?;

    if !has_allowed_tag(&allowed, tag) {
        return Err(Diagnostic::new(
            DiagnosticCode::E1103TagNotFound,
            format!("Tag '{tag}' not found in [tags] allowed"),
            tag,
        ));
    }

    // Check for usage across all artifact types — [[RFC-0002:C-RESOURCES]]
    let usage_map = build_tag_usage_map(config)?;
    let usage = usage_map.get(tag).copied().unwrap_or(0);
    if usage > 0 {
        return Err(Diagnostic::new(
            DiagnosticCode::E1104TagStillReferenced,
            format!(
                "Cannot delete tag '{tag}': still used by {usage} artifact(s). Remove the tag from all artifacts first."
            ),
            tag,
        ));
    }

    let new_allowed: Vec<String> = allowed.into_iter().filter(|t| t != tag).collect();
    set_allowed_tags(&mut table, new_allowed, &config.config_location())?;

    if !op.is_preview() {
        write_config_table(config, &table)?;
        println!("Deleted tag: {tag}");
    } else {
        println!("Would delete tag: {tag}");
    }
    Ok(vec![])
}

/// List all allowed tags, then each facet's values in value order, with usage
/// counts across all artifacts. [[RFC-0002:C-FACET-TAGS]]
pub fn tag_list(config: &Config, output: OutputFormat) -> DiagnosticResult<Diagnostics> {
    let table = read_config_table(config)?;
    let allowed = get_allowed_tags(&table, &config.config_location())?;

    let usage_map = build_tag_usage_map(config)?;
    let facet_tags = config.tags.facets.iter().flat_map(|(facet, declaration)| {
        declaration
            .values
            .iter()
            .map(move |value| format!("{facet}:{value}"))
    });
    let entries: Vec<TagEntry> = allowed
        .iter()
        .cloned()
        .chain(facet_tags)
        .map(|tag| {
            let usage = usage_map.get(&tag).copied().unwrap_or(0);
            TagEntry { tag, usage }
        })
        .collect();

    print_tag_entries(&entries, output);
    Ok(vec![])
}

fn print_tag_entries(entries: &[TagEntry], output: OutputFormat) {
    match output {
        OutputFormat::Json => {
            print_json_array(entries);
        }
        OutputFormat::Plain => {
            for entry in entries {
                println!("{}\t{}", entry.tag, entry.usage);
            }
        }
        OutputFormat::Table => {
            let mut table = table_with_bold_headers(&["Tag", "Usage"]);
            for entry in entries {
                table.add_row(vec![
                    Cell::new(&entry.tag),
                    Cell::new(entry.usage.to_string()),
                ]);
            }
            println!("{table}");
        }
    }
}

fn build_tag_usage_map(config: &Config) -> DiagnosticResult<HashMap<String, usize>> {
    let mut usage: HashMap<String, usize> = HashMap::new();

    let rfcs = load_rfcs(config).map_err(Diagnostic::from)?;
    for rfc_index in &rfcs {
        increment_tag_usage(&mut usage, &rfc_index.rfc.tags);
        for clause in &rfc_index.clauses {
            increment_tag_usage(&mut usage, &clause.spec.tags);
        }
    }

    let adrs = load_adrs(config)?;
    for adr in &adrs {
        increment_tag_usage(&mut usage, &adr.spec.govctl.tags);
    }

    let items = load_work_items(config)?;
    for item in &items {
        increment_tag_usage(&mut usage, &item.spec.govctl.tags);
    }

    for guard in &crate::parse::load_guards(config)? {
        increment_tag_usage(&mut usage, &guard.spec.govctl.tags);
    }
    for case in crate::parse::load_conformance_cases(config)? {
        increment_tag_usage(&mut usage, &case.meta().tags);
    }

    Ok(usage)
}

fn increment_tag_usage(map: &mut HashMap<String, usize>, tags: &[String]) {
    for tag in tags {
        *map.entry(tag.clone()).or_insert(0) += 1;
    }
}

/// `tag new facet:value`: append a value, declaring the facet when needed.
/// [[RFC-0002:C-FACET-TAGS]]
fn facet_value_new(
    config: &Config,
    facet: &str,
    value: &str,
    single: bool,
    kinds: &[String],
    op: crate::write::WriteOp,
) -> DiagnosticResult<Diagnostics> {
    let tag = format!("{facet}:{value}");
    if config.schema.version < crate::cmd::migrate::FACET_TAG_SCHEMA_VERSION {
        return Err(Diagnostic::new(
            DiagnosticCode::E0505MigrationRequired,
            format!(
                "Facet tags need schema version {}. Run `govctl migrate` to enable them.",
                crate::cmd::migrate::FACET_TAG_SCHEMA_VERSION
            ),
            config.config_location(),
        ));
    }
    if !facets::is_tag_name(facet) || !facets::is_tag_name(value) {
        return Err(Diagnostic::new(
            DiagnosticCode::E1101TagInvalidFormat,
            format!("Invalid facet tag '{tag}': facet and value must each match ^[a-z][a-z0-9-]*$"),
            &tag,
        ));
    }
    if facet == "owner" {
        return Err(Diagnostic::new(
            DiagnosticCode::E1108TagFacetDeclarationInvalid,
            "Facet name 'owner' is reserved for --group-by owner",
            &tag,
        ));
    }
    for kind in kinds {
        if crate::model::ArtifactKind::parse(kind).is_none() {
            return Err(Diagnostic::new(
                DiagnosticCode::E1108TagFacetDeclarationInvalid,
                format!(
                    "Unknown kind '{kind}' (kinds: rfc, clause, adr, work, guard, conformance)"
                ),
                &tag,
            ));
        }
    }
    if config.tags.allowed.iter().any(|plain| plain == facet) {
        return Err(Diagnostic::new(
            DiagnosticCode::E1108TagFacetDeclarationInvalid,
            format!("Plain tag '{facet}' already exists; a facet cannot share its name"),
            &tag,
        ));
    }
    // The config passed in was loaded before the write lock; check against
    // the file as it is now. [[RFC-0004]]
    let current = crate::config::Config::load(Some(&config.config_path()))
        .map(|fresh| fresh.tags.facets)
        .unwrap_or_else(|_| config.tags.facets.clone());
    let existing = current.get(facet);
    if existing.is_some() && (single || !kinds.is_empty()) {
        return Err(Diagnostic::new(
            DiagnosticCode::E0801MissingRequiredArg,
            format!(
                "Facet '{facet}' already exists; change its single or kinds settings in {}",
                config.config_location()
            ),
            &tag,
        ));
    }
    if existing.is_some_and(|declaration| declaration.values.iter().any(|known| known == value)) {
        return Err(Diagnostic::new(
            DiagnosticCode::E1102TagAlreadyExists,
            format!("Tag '{tag}' already exists"),
            &tag,
        ));
    }

    let mut table = read_config_table(config)?;
    let declaration = facet_table(&mut table, facet, &config.config_location())?;
    let values = declaration
        .entry("values")
        .or_insert_with(|| toml::Value::Array(Vec::new()));
    if let toml::Value::Array(values) = values {
        values.push(toml::Value::String(value.to_string()));
    }
    if existing.is_none() {
        if single {
            declaration.insert("single".into(), toml::Value::Boolean(true));
        }
        if !kinds.is_empty() {
            declaration.insert(
                "kinds".into(),
                toml::Value::Array(kinds.iter().cloned().map(toml::Value::String).collect()),
            );
        }
    }

    if op.is_preview() {
        println!("Would add tag: {tag}");
    } else {
        write_config_table(config, &table)?;
        if existing.is_none() {
            println!("Declared facet: {facet}");
        }
        println!("Added tag: {tag}");
    }
    Ok(vec![])
}

/// `tag delete facet:value`: remove a value; the last value removes the facet.
fn facet_value_delete(
    config: &Config,
    facet: &str,
    value: &str,
    op: crate::write::WriteOp,
) -> DiagnosticResult<Diagnostics> {
    let tag = format!("{facet}:{value}");
    let known = config
        .tags
        .facets
        .get(facet)
        .is_some_and(|declaration| declaration.values.iter().any(|known| known == value));
    if !known {
        return Err(Diagnostic::new(
            DiagnosticCode::E1103TagNotFound,
            format!("Tag '{tag}' not found"),
            &tag,
        ));
    }
    let usage = build_tag_usage_map(config)?.get(&tag).copied().unwrap_or(0);
    if usage > 0 {
        return Err(Diagnostic::new(
            DiagnosticCode::E1104TagStillReferenced,
            format!(
                "Cannot delete tag '{tag}': still used by {usage} artifact(s). Remove the tag from all artifacts first."
            ),
            &tag,
        ));
    }

    let mut table = read_config_table(config)?;
    let declaration = facet_table(&mut table, facet, &config.config_location())?;
    let mut emptied = false;
    if let Some(toml::Value::Array(values)) = declaration.get_mut("values") {
        values.retain(|item| item.as_str() != Some(value));
        emptied = values.is_empty();
    }
    if emptied
        && let Some(toml::Value::Table(facets)) = table
            .get_mut("tags")
            .and_then(|tags| tags.as_table_mut())
            .and_then(|tags| tags.get_mut("facets"))
    {
        facets.remove(facet);
    }

    if op.is_preview() {
        println!("Would delete tag: {tag}");
    } else {
        write_config_table(config, &table)?;
        println!("Deleted tag: {tag}");
        if emptied {
            println!("Removed facet: {facet}");
        }
    }
    Ok(vec![])
}

/// The `[tags.facets.<facet>]` table, created when missing.
fn facet_table<'t>(
    table: &'t mut toml::Table,
    facet: &str,
    config_location: &str,
) -> DiagnosticResult<&'t mut toml::Table> {
    let not_a_table = |path: &str| {
        Diagnostic::new(
            DiagnosticCode::E0501ConfigInvalid,
            format!("'{path}' in config.toml must be a table"),
            config_location,
        )
    };
    table
        .entry("tags")
        .or_insert_with(|| toml::Value::Table(toml::Table::new()))
        .as_table_mut()
        .ok_or_else(|| not_a_table("tags"))?
        .entry("facets")
        .or_insert_with(|| toml::Value::Table(toml::Table::new()))
        .as_table_mut()
        .ok_or_else(|| not_a_table("tags.facets"))?
        .entry(facet)
        .or_insert_with(|| toml::Value::Table(toml::Table::new()))
        .as_table_mut()
        .ok_or_else(|| not_a_table(&format!("tags.facets.{facet}")))
}

/// Validate `--tag` values for a new artifact of `kind` before anything is
/// written. [[RFC-0002:C-CRUD-VERBS]]
pub(crate) fn validate_new_tags(
    config: &Config,
    kind: crate::model::ArtifactKind,
    tags: &[String],
) -> DiagnosticResult<()> {
    for tag in tags {
        match facets::parse(tag) {
            facets::TagRef::Facet { facet, value } => {
                facets::validate_facet_tag(config, facet, value, Some(kind), "Tag", tag)?;
            }
            facets::TagRef::Plain(plain) => validate_registered_tag(config, plain, tag)?,
        }
    }
    if let Some((facet, values)) = facets::single_facet_conflicts(config, tags)
        .into_iter()
        .next()
    {
        return Err(Diagnostic::new(
            DiagnosticCode::E1106TagFacetSingle,
            format!(
                "Single-value facet '{facet}' was given more than once: {}",
                values.join(", ")
            ),
            facet,
        ));
    }
    Ok(())
}
