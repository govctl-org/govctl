use crate::reference_pattern;
use regex::Regex;
use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};

/// Generate a markdown link for an artifact reference.
///
/// Supports:
/// - RFC refs: `RFC-0000` -> `[RFC-0000](../rfc/RFC-0000.md)`
/// - Clause refs: `RFC-0000:C-NAME` -> `[RFC-0000:C-NAME](../rfc/RFC-0000.md#rfc-0000c-name)`
/// - ADR refs: `ADR-0031` -> `[ADR-0031](../adr/ADR-0031.md)`
/// - Work Item refs: `WI-2026-01-17-001` -> `[WI-2026-01-17-001](../work/WI-2026-01-17-001.md)`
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

/// Render a list of refs as markdown links.
pub(super) fn render_refs(refs: &[String]) -> String {
    refs.iter()
        .map(|r| ref_link(r))
        .collect::<Vec<_>>()
        .join(", ")
}

/// Expand inline `[[artifact-id]]` references to markdown links.
///
/// Uses the pattern from source_scan config. The pattern must have a capture group for the
/// artifact ID.
pub fn expand_inline_refs(text: &str, pattern: &str) -> String {
    expand_inline_refs_with_linker(text, pattern, ref_link)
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
