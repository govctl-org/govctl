use super::super::adapter::{DocAdapter, RfcTomlAdapter};
use super::super::engine as edit_engine;
use super::super::matching::MatchOptions;
use super::super::runtime as edit_runtime;
use super::super::target_doc::add_to_target_doc;
use super::super::target_doc_remove::{notify_removed, remove_target_from_doc};
use super::{ArtifactKind, deserialize_edit_doc, serialize_edit_doc};
use crate::config::Config;
use crate::diagnostic::{Diagnostic, DiagnosticCode, DiagnosticResult};
use crate::model::ChangelogEntry;
use crate::write::{WriteOp, current_changelog_entry, current_changelog_entry_mut};
use serde::{Deserialize, Serialize};

#[derive(Debug, Serialize, Deserialize)]
struct CurrentChangelogDoc {
    changelog: CurrentChangelogView,
}

#[derive(Debug, Serialize, Deserialize)]
struct CurrentChangelogView {
    version: String,
    date: String,
    summary: Option<String>,
    added: Vec<String>,
    changed: Vec<String>,
    deprecated: Vec<String>,
    removed: Vec<String>,
    fixed: Vec<String>,
    security: Vec<String>,
}

impl From<&ChangelogEntry> for CurrentChangelogView {
    fn from(entry: &ChangelogEntry) -> Self {
        Self {
            version: entry.version.clone(),
            date: entry.date.clone(),
            summary: entry.notes.clone(),
            added: entry.added.clone(),
            changed: entry.changed.clone(),
            deprecated: entry.deprecated.clone(),
            removed: entry.removed.clone(),
            fixed: entry.fixed.clone(),
            security: entry.security.clone(),
        }
    }
}

pub(in crate::cmd::edit) fn is_target(target: &edit_engine::ResolvedTarget) -> bool {
    target
        .path()
        .segments
        .first()
        .is_some_and(|segment| segment.name == "changelog")
}

pub(in crate::cmd::edit) fn get(
    config: &Config,
    id: &str,
    target: &edit_engine::ResolvedTarget,
) -> DiagnosticResult<serde_json::Value> {
    let loaded = RfcTomlAdapter::load(config, id)?;

    // Reads may address stored entries by index: entries enumerate in
    // storage order (newest-first), so `changelog[0]` is the current entry
    // that the bare `changelog` root returns. Writes stay restricted to the
    // current entry.
    let indexed = target.path().segments[0].index.is_some();
    let doc = if indexed {
        changelog_entries_doc(&loaded.data, id)?
    } else {
        current_changelog_doc(&loaded.data, id)?
    };
    value_at_segments(&doc, target, id)
}

fn value_at_segments(
    doc: &serde_json::Value,
    target: &edit_engine::ResolvedTarget,
    id: &str,
) -> DiagnosticResult<serde_json::Value> {
    let mut value = doc.clone();
    for segment in &target.path().segments {
        value = value.get(&segment.name).cloned().ok_or_else(|| {
            Diagnostic::new(
                DiagnosticCode::E0804FieldNotEditable,
                format!("Unknown changelog field '{}'", segment.name),
                id,
            )
        })?;
        if let Some(index) = segment.index {
            value = value.get(index as usize).cloned().ok_or_else(|| {
                Diagnostic::new(
                    DiagnosticCode::E0804FieldNotEditable,
                    format!("Changelog index {index} out of range at '{}'", segment.name),
                    id,
                )
            })?;
        }
    }
    Ok(value)
}

pub(in crate::cmd::edit) fn set(
    config: &Config,
    id: &str,
    target: &edit_engine::ResolvedTarget,
    value: &str,
    op: WriteOp,
) -> DiagnosticResult<()> {
    let mut loaded = RfcTomlAdapter::load(config, id)?;
    let mut doc = current_changelog_doc(&loaded.data, id)?;
    edit_runtime::set_nested_field(ArtifactKind::Rfc, &mut doc, target.path(), value, id)?;
    apply_current_changelog_doc(&mut loaded.data, doc, id)?;
    RfcTomlAdapter::write(config, &loaded, op)
}

pub(in crate::cmd::edit) fn add(
    config: &Config,
    id: &str,
    target: &edit_engine::ResolvedTarget,
    value: &str,
    op: WriteOp,
) -> DiagnosticResult<()> {
    let mut loaded = RfcTomlAdapter::load(config, id)?;
    let mut doc = current_changelog_doc(&loaded.data, id)?;
    add_to_target_doc(ArtifactKind::Rfc, &mut doc, target, value, id)?;
    apply_current_changelog_doc(&mut loaded.data, doc, id)?;
    RfcTomlAdapter::write(config, &loaded, op)
}

pub(in crate::cmd::edit) fn remove(
    config: &Config,
    id: &str,
    target: &edit_engine::ResolvedTarget,
    opts: &MatchOptions,
    op: WriteOp,
) -> DiagnosticResult<()> {
    let mut loaded = RfcTomlAdapter::load(config, id)?;
    let mut doc = current_changelog_doc(&loaded.data, id)?;
    let (display_field, removed) =
        remove_target_from_doc(ArtifactKind::Rfc, &mut doc, id, target, opts)?;
    apply_current_changelog_doc(&mut loaded.data, doc, id)?;
    RfcTomlAdapter::write(config, &loaded, op)?;
    notify_removed(id, &display_field, &removed, op);
    Ok(())
}

fn changelog_entries_doc(
    rfc: &crate::model::RfcSpec,
    id: &str,
) -> DiagnosticResult<serde_json::Value> {
    serialize_edit_doc(
        &serde_json::json!({
            "changelog": rfc
                .changelog
                .iter()
                .map(CurrentChangelogView::from)
                .collect::<Vec<_>>()
        }),
        id,
    )
}

fn current_changelog_doc(
    rfc: &crate::model::RfcSpec,
    id: &str,
) -> DiagnosticResult<serde_json::Value> {
    let entry = current_changelog_entry(rfc)?;
    serialize_edit_doc(
        &CurrentChangelogDoc {
            changelog: CurrentChangelogView::from(entry),
        },
        id,
    )
}

fn apply_current_changelog_doc(
    rfc: &mut crate::model::RfcSpec,
    doc: serde_json::Value,
    id: &str,
) -> DiagnosticResult<()> {
    let view: CurrentChangelogDoc = deserialize_edit_doc(doc, id)?;
    let entry = current_changelog_entry_mut(rfc)?;
    entry.notes = view.changelog.summary;
    entry.added = view.changelog.added;
    entry.changed = view.changelog.changed;
    entry.deprecated = view.changelog.deprecated;
    entry.removed = view.changelog.removed;
    entry.fixed = view.changelog.fixed;
    entry.security = view.changelog.security;
    Ok(())
}
