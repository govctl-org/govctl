use crate::config::PeerProjectConfig;
use crate::cross_refs::parse_cross_ref;
use crate::reference_pattern;
use regex::Regex;
use std::collections::{BTreeMap, HashMap};
use std::sync::{Mutex, OnceLock};

/// Generate a markdown link for an artifact reference.
///
/// Supports:
/// - RFC refs: `RFC-0000` -> `[RFC-0000](../rfc/RFC-0000.md)`
/// - Clause refs: `RFC-0000:C-NAME` -> `[RFC-0000:C-NAME](../rfc/RFC-0000.md#rfc-0000c-name)`
/// - ADR refs: `ADR-0031` -> `[ADR-0031](../adr/ADR-0031.md)`
/// - Work Item refs: `WI-2026-01-17-001` -> `[WI-2026-01-17-001](../work/WI-2026-01-17-001.md)`
#[cfg(test)]
fn ref_link(ref_id: &str) -> String {
    ref_link_with_base(ref_id, "..")
}

/// Generate a markdown link for an artifact reference from the repository root.
///
/// Used for files like CHANGELOG.md that live at the root level.
/// The `docs_output` path comes from config, for example "docs".
pub fn ref_link_from_root(ref_id: &str, docs_output: &str) -> String {
    ref_link_with_base(ref_id, docs_output)
}

/// Generate a markdown link for a local or cross-project reference per [[RFC-0012:C-RENDER]].
pub(crate) fn ref_link_with_projects(
    ref_id: &str,
    base: &str,
    projects: &BTreeMap<String, PeerProjectConfig>,
) -> String {
    if let Some(cross) = parse_cross_ref(ref_id) {
        if !crate::cross_refs::is_valid_target_id(cross.artifact_id) {
            return ref_id.to_string();
        }
        let Some(docs_url) = projects
            .get(cross.alias)
            .and_then(|peer| peer.docs_url.as_deref())
            .filter(|url| crate::cross_refs::is_valid_docs_url(url))
            .map(|url| url.trim_end_matches('/'))
            .filter(|url| !url.is_empty())
        else {
            return ref_id.to_string();
        };
        use crate::model::ArtifactKind;
        let dest = match ArtifactKind::from_id(cross.artifact_id) {
            Some(ArtifactKind::Clause) => {
                let rfc_id = cross
                    .artifact_id
                    .split(':')
                    .next()
                    .unwrap_or(cross.artifact_id);
                let anchor = cross.artifact_id.to_lowercase().replace(':', "");
                format!("{docs_url}/rfc/{rfc_id}.html#{anchor}")
            }
            Some(ArtifactKind::Rfc) => {
                format!("{docs_url}/rfc/{}.html", cross.artifact_id)
            }
            Some(ArtifactKind::Adr) => {
                format!("{docs_url}/adr/{}.html", cross.artifact_id)
            }
            Some(ArtifactKind::Work) => {
                format!("{docs_url}/work/{}.html", cross.artifact_id)
            }
            Some(ArtifactKind::Guard | ArtifactKind::Conformance) | None => {
                return ref_id.to_string();
            }
        };
        return format!("[{ref_id}]({})", format_markdown_destination(&dest));
    }
    ref_link_with_base(ref_id, base)
}

/// Format a CommonMark link destination safely when it contains characters such as `)` or `<`/`>`.
fn format_markdown_destination(dest: &str) -> String {
    if dest.contains(['(', ')', '<', '>']) || dest.chars().any(char::is_whitespace) {
        let escaped = dest.replace('<', "%3C").replace('>', "%3E");
        format!("<{escaped}>")
    } else {
        dest.to_string()
    }
}

/// Generate a markdown link with a configurable base path.
///
/// `base` is the path prefix before `/rfc/`, `/adr/`, `/work/`, for example ".." or "docs".
fn ref_link_with_base(ref_id: &str, base: &str) -> String {
    use crate::model::ArtifactKind;
    match ArtifactKind::from_id(ref_id) {
        Some(ArtifactKind::Clause) => {
            let rfc_id = ref_id.split(':').next().unwrap_or(ref_id);
            let anchor = ref_id.to_lowercase().replace(':', "");
            format!("[{}]({}/rfc/{}.md#{})", ref_id, base, rfc_id, anchor)
        }
        Some(ArtifactKind::Rfc) => format!("[{}]({}/rfc/{}.md)", ref_id, base, ref_id),
        Some(ArtifactKind::Adr) => format!("[{}]({}/adr/{}.md)", ref_id, base, ref_id),
        Some(ArtifactKind::Work) => format!("[{}]({}/work/{}.md)", ref_id, base, ref_id),
        Some(ArtifactKind::Guard | ArtifactKind::Conformance) | None => ref_id.to_string(),
    }
}

/// Render a list of refs as markdown links (with optional cross-project `docs_url` links).
pub(super) fn render_refs_with_projects(
    refs: &[String],
    projects: &BTreeMap<String, PeerProjectConfig>,
) -> String {
    refs.iter()
        .map(|r| ref_link_with_projects(r, "..", projects))
        .collect::<Vec<_>>()
        .join(", ")
}

/// Expand inline `[[artifact-id]]` references to markdown links.
///
/// Uses the pattern from source_scan config. The pattern must have a capture group for the
/// artifact ID.
#[cfg(test)]
pub fn expand_inline_refs(text: &str, pattern: &str) -> String {
    expand_inline_refs_with_linker(text, pattern, ref_link)
}

/// Expand inline `[[artifact-id]]` and `[[<alias>::<artifact-id>]]` references per [[RFC-0012:C-RENDER]].
pub fn expand_inline_refs_with_projects(
    text: &str,
    pattern: &str,
    projects: &BTreeMap<String, PeerProjectConfig>,
) -> String {
    expand_inline_refs_with_linker(text, pattern, |ref_id| {
        ref_link_with_projects(ref_id, "..", projects)
    })
}

pub(super) fn expand_inline_refs_with_linker<F>(text: &str, pattern: &str, linker: F) -> String
where
    F: Fn(&str) -> String,
{
    let Some(re) = cached_reference_regex(pattern) else {
        return text.to_string();
    };

    re.replace_all(text, |caps: &regex::Captures| {
        if let Ok(artifact_id) = reference_pattern::target_capture(caps) {
            linker(artifact_id.as_str())
        } else {
            caps.get(0).map_or("", |m| m.as_str()).to_string()
        }
    })
    .to_string()
}

fn cached_reference_regex(pattern: &str) -> Option<Regex> {
    static CACHE: OnceLock<Mutex<HashMap<String, Option<Regex>>>> = OnceLock::new();
    let cache = CACHE.get_or_init(|| Mutex::new(HashMap::new()));
    if let Ok(guard) = cache.lock()
        && let Some(cached) = guard.get(pattern)
    {
        return cached.clone();
    }
    let compiled = reference_pattern::compile(pattern, crate::config::CONFIG_FILE).ok();
    if let Ok(mut guard) = cache.lock() {
        guard.insert(pattern.to_string(), compiled.clone());
    }
    compiled
}
