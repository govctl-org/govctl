use super::{RenderProjection, render_refs_with_projects, write_expanded_rendered_md};
use crate::config::{Config, PeerProjectConfig};
use crate::diagnostic::DiagnosticResult;
use crate::model::{AdrEntry, AdrStatus, AlternativeStatus};
use crate::signature::{compute_adr_signature, format_signature_header};
use std::collections::BTreeMap;
use std::fmt::Write as FmtWrite;

/// Render an ADR to Markdown
///
/// # Errors
/// Returns an error if signature computation fails.
#[cfg(test)]
pub fn render_adr(adr: &AdrEntry) -> DiagnosticResult<String> {
    render_adr_with_projection(adr, RenderProjection::Archive)
}

/// Render an ADR using the selected lifecycle projection.
///
/// # Errors
/// Returns an error if signature computation fails.
#[cfg(any(test, feature = "tui"))]
pub fn render_adr_with_projection(
    adr: &AdrEntry,
    projection: RenderProjection,
) -> DiagnosticResult<String> {
    render_adr_with_projects(adr, projection, &BTreeMap::new())
}

/// Render an ADR using the selected lifecycle projection and peer project config
/// for cross-project `refs` links per [[RFC-0012:C-RENDER]].
///
/// # Errors
/// Returns an error if signature computation fails.
pub fn render_adr_with_projects(
    adr: &AdrEntry,
    projection: RenderProjection,
    projects: &BTreeMap<String, PeerProjectConfig>,
) -> DiagnosticResult<String> {
    let meta = adr.meta();
    let content = &adr.spec.content;
    let mut out = String::new();

    // Compute signature (per ADR-0003)
    let signature = compute_adr_signature(adr)?;

    // Signature header
    out.push_str(&format_signature_header(&meta.id, &signature));
    let _ = writeln!(out);

    // Title
    let _ = writeln!(out, "# {}: {}", meta.id, meta.title);
    let _ = writeln!(out);

    // Status and date
    let _ = writeln!(
        out,
        "> **Status:** {} | **Date:** {}",
        meta.status.as_ref(),
        meta.date
    );
    if let Some(ref by) = meta.superseded_by {
        let _ = writeln!(out, "> **Superseded by:** {by}");
    }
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

    // References (expanded to markdown links)
    if !meta.refs.is_empty() {
        let _ = writeln!(
            out,
            "**References:** {}",
            render_refs_with_projects(&meta.refs, projects)
        );
        let _ = writeln!(out);
    }

    // [[RFC-0002:C-SHOW-PROJECTION]] keeps superseded ADR metadata visible
    // while omitting obsolete decision content from the current projection.
    if projection == RenderProjection::Current && meta.status == AdrStatus::Superseded {
        return Ok(out);
    }

    // Context
    let _ = writeln!(out, "## Context");
    let _ = writeln!(out);
    let _ = writeln!(out, "{}", content.context);
    let _ = writeln!(out);

    // Decision
    let _ = writeln!(out, "## Decision");
    let _ = writeln!(out);
    let _ = writeln!(out, "{}", content.decision);
    let _ = writeln!(out);

    // Consequences
    let _ = writeln!(out, "## Consequences");
    let _ = writeln!(out);
    let _ = writeln!(out, "{}", content.consequences);
    let _ = writeln!(out);

    // Alternatives Considered (extended per ADR-0027)
    if !content.alternatives.is_empty() {
        let _ = writeln!(out, "## Alternatives Considered");
        let _ = writeln!(out);
        for alt in &content.alternatives {
            // Render as subheading with status
            let status_suffix = match alt.status {
                AlternativeStatus::Considered => "",
                AlternativeStatus::Accepted => " (accepted)",
                AlternativeStatus::Rejected => " (rejected)",
            };
            let _ = writeln!(out, "### {}{}", alt.text, status_suffix);
            let _ = writeln!(out);

            // Pros
            if !alt.pros.is_empty() {
                let _ = writeln!(out, "- **Pros:** {}", alt.pros.join(", "));
            }

            // Cons
            if !alt.cons.is_empty() {
                let _ = writeln!(out, "- **Cons:** {}", alt.cons.join(", "));
            }

            // Rejection reason
            if let Some(ref reason) = alt.rejection_reason {
                let _ = writeln!(out, "- **Rejected because:** {}", reason);
            }

            let _ = writeln!(out);
        }
    }

    Ok(out)
}

/// Write rendered ADR to file
pub fn write_adr_md(
    config: &Config,
    adr: &AdrEntry,
    dry_run: bool,
    check: bool,
) -> DiagnosticResult<()> {
    let meta = adr.meta();
    let output_path = config.adr_output().join(format!("{}.md", meta.id));

    let raw = render_adr_with_projects(adr, RenderProjection::Archive, &config.projects)?;
    write_expanded_rendered_md(config, &output_path, &raw, dry_run, check, 15)
}
