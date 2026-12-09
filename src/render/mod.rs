//! SSOT to Markdown rendering.
//!
//! Implements [[ADR-0003]] signatures and [[ADR-0011]] inline reference expansion.
//!
//! Rendered markdown files are read-only projections. Each includes:
//! - A "GENERATED" comment warning not to edit
//! - A SHA-256 signature for tampering detection
//! - Inline `[[artifact-id]]` references expanded to markdown links

mod adr;
mod links;
mod output;
mod rfc;
#[cfg(test)]
mod tests;
mod work;

#[cfg(test)]
pub use adr::render_adr;
#[cfg(any(test, feature = "tui"))]
pub use adr::render_adr_with_projection;
pub use adr::{render_adr_with_projects, write_adr_md};
#[cfg(test)]
pub use links::expand_inline_refs;
pub use links::expand_inline_refs_with_projects;
use links::render_refs_with_projects;
pub(crate) use output::check_rendered_file;
use output::write_expanded_rendered_md;
#[cfg(test)]
pub use rfc::{render_clause, render_rfc_with_projection};
pub use rfc::{render_clause_with_projection, render_rfc_with_projects, write_rfc};
#[cfg(any(test, feature = "tui"))]
pub use work::render_work_item;
pub use work::{render_work_item_with_projects, write_work_item_md};

/// Selects whether lifecycle-obsolete body content is included in human-readable output.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RenderProjection {
    Current,
    Archive,
}

pub fn ref_link_from_root(ref_id: &str, docs_output: &str) -> String {
    links::ref_link_from_root(ref_id, docs_output)
}

pub fn expand_inline_refs_from_root(text: &str, pattern: &str, docs_output: &str) -> String {
    links::expand_inline_refs_with_linker(text, pattern, |ref_id| {
        ref_link_from_root(ref_id, docs_output)
    })
}

/// `> **Links:** …` for an artifact's links. [[RFC-0011:C-LINKS]]
pub(crate) fn links_line(links: &[crate::model::Link]) -> Option<String> {
    if links.is_empty() {
        return None;
    }
    let rendered: Vec<String> = links
        .iter()
        .map(|link| {
            let text = escape_link_text(link.label.as_deref().unwrap_or(&link.url));
            // An angle-bracket destination keeps `(`, `)`, and spaces literal.
            let destination = link.url.replace('<', "%3C").replace('>', "%3E");
            format!("[{text}](<{destination}>) ({})", link.kind)
        })
        .collect();
    Some(format!("> **Links:** {}", rendered.join(", ")))
}

/// Escape characters that would end or nest Markdown link text.
fn escape_link_text(text: &str) -> String {
    let mut escaped = String::with_capacity(text.len());
    for c in text.chars() {
        if matches!(c, '\\' | '[' | ']') {
            escaped.push('\\');
        }
        escaped.push(c);
    }
    escaped
}

#[cfg(test)]
mod links_line_tests {
    use crate::model::Link;

    #[test]
    fn links_render_with_label_or_url() {
        assert_eq!(super::links_line(&[]), None);
        let odd = [Link {
            url: "https://t.example/a)b<c>".into(),
            kind: "issue".into(),
            label: Some("[x]".into()),
        }];
        assert_eq!(
            super::links_line(&odd).as_deref(),
            Some("> **Links:** [\\[x\\]](<https://t.example/a)b%3Cc%3E>) (issue)")
        );
        let links = [
            Link {
                url: "https://t.example/1".into(),
                kind: "issue".into(),
                label: Some("Bug".into()),
            },
            Link {
                url: "https://t.example/2".into(),
                kind: "other".into(),
                label: None,
            },
        ];
        assert_eq!(
            super::links_line(&links).as_deref(),
            Some(
                "> **Links:** [Bug](<https://t.example/1>) (issue), [https://t.example/2](<https://t.example/2>) (other)"
            )
        );
    }
}
