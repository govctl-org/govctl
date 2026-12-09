use super::{RenderProjection, render_refs_with_projects, write_expanded_rendered_md};
use crate::config::{Config, PeerProjectConfig};
use crate::diagnostic::DiagnosticResult;
use crate::model::{ChecklistStatus, WorkItemEntry};
use crate::signature::{compute_work_item_signature, format_signature_header};
use std::collections::BTreeMap;
use std::fmt::Write as FmtWrite;

/// Indent continuation lines in multi-line text to preserve markdown list structure.
/// The first line is returned as-is; subsequent lines are prefixed with the indent.
fn indent_continuation(text: &str) -> String {
    let mut lines = text.lines();
    let Some(first) = lines.next() else {
        return String::new();
    };
    let mut result = first.to_string();
    for line in lines {
        result.push('\n');
        result.push_str("  ");
        result.push_str(line);
    }
    result
}

/// Render a Work Item to Markdown
///
/// # Errors
/// Returns an error if signature computation fails.
#[cfg(any(test, feature = "tui"))]
pub fn render_work_item(item: &WorkItemEntry) -> DiagnosticResult<String> {
    render_work_item_with_projection(item, RenderProjection::Archive)
}

/// Render a Work Item using an explicit projection.
///
/// Work Item current and archival projections are content-equivalent per
/// [[RFC-0002:C-SHOW-PROJECTION]].
///
/// # Errors
/// Returns an error if signature computation fails.
#[cfg(any(test, feature = "tui"))]
pub fn render_work_item_with_projection(
    item: &WorkItemEntry,
    projection: RenderProjection,
) -> DiagnosticResult<String> {
    render_work_item_with_projects(item, projection, &BTreeMap::new())
}

/// Render a Work Item with peer project config for cross-project `refs` links per [[RFC-0012:C-RENDER]].
///
/// # Errors
/// Returns an error if signature computation fails.
pub fn render_work_item_with_projects(
    item: &WorkItemEntry,
    _projection: RenderProjection,
    projects: &BTreeMap<String, PeerProjectConfig>,
) -> DiagnosticResult<String> {
    let meta = item.meta();
    let content = &item.spec.content;
    let mut out = String::new();

    // Compute signature (per ADR-0003)
    let signature = compute_work_item_signature(item)?;

    // Signature header
    out.push_str(&format_signature_header(&meta.id, &signature));
    let _ = writeln!(out);

    // Title
    let _ = writeln!(out, "# {}", meta.title);
    let _ = writeln!(out);

    // Status
    let mut status_line = format!(
        "> **ID:** {} | **Status:** {}",
        meta.id,
        meta.status.as_ref()
    );
    if let Some(ref start) = meta.started {
        status_line.push_str(&format!(" | **Started:** {start}"));
    }
    if let Some(ref done) = meta.completed {
        status_line.push_str(&format!(" | **Completed:** {done}"));
    }
    let _ = writeln!(out, "{status_line}");
    let _ = writeln!(out);

    // Tags
    if !meta.tags.is_empty() {
        let _ = writeln!(out, "> **Tags:** `{}`", meta.tags.join("`, `"));
        let _ = writeln!(out);
    }
    if let Some(line) = super::links_line(&meta.links) {
        let _ = writeln!(out, "{line}");
        let _ = writeln!(out);
    }

    if !meta.owners.is_empty() {
        let _ = writeln!(out, "> **Owners:** {}", meta.owners.join(", "));
        let _ = writeln!(out);
    }

    // References (expanded to markdown links)
    if !meta.refs.is_empty() {
        let _ = writeln!(
            out,
            "**References:** {}",
            render_refs_with_projects(&meta.refs, projects)
        );
        let _ = writeln!(out);
    }

    // Work item dependencies (expanded to markdown links)
    if !meta.depends_on.is_empty() {
        let _ = writeln!(
            out,
            "**Depends On:** {}",
            render_refs_with_projects(&meta.depends_on, projects)
        );
        let _ = writeln!(out);
    }

    // Description
    let _ = writeln!(out, "## Description");
    let _ = writeln!(out);
    let _ = writeln!(out, "{}", content.description);
    let _ = writeln!(out);

    // Acceptance Criteria
    if !content.acceptance_criteria.is_empty() {
        let _ = writeln!(out, "## Acceptance Criteria");
        let _ = writeln!(out);
        for ac_item in &content.acceptance_criteria {
            // Indent continuation lines to keep them within the list item
            let categorized_text = format!("{}: {}", ac_item.category.as_ref(), ac_item.text);
            let indented_text = indent_continuation(&categorized_text);
            let line = match ac_item.status {
                ChecklistStatus::Pending => format!("- [ ] {}", indented_text),
                ChecklistStatus::Done => format!("- [x] {}", indented_text),
                ChecklistStatus::Cancelled => format!("- ~~{}~~", indented_text),
            };
            let _ = writeln!(out, "{line}");
        }
        let _ = writeln!(out);
    }

    // Notes
    if !content.notes.is_empty() {
        let _ = writeln!(out, "## Notes");
        let _ = writeln!(out);
        for note in &content.notes {
            let _ = writeln!(out, "- {}", note);
        }
        let _ = writeln!(out);
    }

    Ok(out)
}

/// Write rendered Work Item to file
pub fn write_work_item_md(
    config: &Config,
    item: &WorkItemEntry,
    dry_run: bool,
    check: bool,
) -> DiagnosticResult<()> {
    let meta = item.meta();
    let output_path = config.work_output().join(format!("{}.md", meta.id));

    let raw = render_work_item_with_projects(item, RenderProjection::Archive, &config.projects)?;
    write_expanded_rendered_md(config, &output_path, &raw, dry_run, check, 15)
}
