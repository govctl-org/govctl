use super::*;

#[test]
fn test_expand_inline_refs_rfc() {
    let text = "See [[RFC-0000]] for details.";
    let result = expand_inline_refs(text, &default_pattern());
    assert_eq!(result, "See [RFC-0000](../rfc/RFC-0000.md) for details.");
}

#[test]
fn test_expand_inline_refs_clause() {
    let text = "Per [[RFC-0000:C-WORK-DEF]], work items must...";
    let result = expand_inline_refs(text, &default_pattern());
    assert_eq!(
        result,
        "Per [RFC-0000:C-WORK-DEF](../rfc/RFC-0000.md#rfc-0000c-work-def), work items must..."
    );
}

#[test]
fn test_expand_inline_refs_adr() {
    let text = "This follows [[ADR-0005]] guidelines.";
    let result = expand_inline_refs(text, &default_pattern());
    assert_eq!(
        result,
        "This follows [ADR-0005](../adr/ADR-0005.md) guidelines."
    );
}

#[test]
fn test_expand_inline_refs_multiple() {
    let text = "See [[RFC-0000]] and [[ADR-0063]] for context.";
    let result = expand_inline_refs(text, &default_pattern());
    assert_eq!(
        result,
        "See [RFC-0000](../rfc/RFC-0000.md) and [ADR-0063](../adr/ADR-0063.md) for context."
    );
}

#[test]
fn test_expand_inline_refs_no_match() {
    let text = "No references here.";
    let result = expand_inline_refs(text, &default_pattern());
    assert_eq!(result, "No references here.");
}

#[test]
fn test_expand_inline_refs_invalid_pattern() {
    let text = "[[RFC-0000]] test";
    let result = expand_inline_refs(text, "[invalid(regex");
    assert_eq!(result, "[[RFC-0000]] test");
}

#[test]
fn test_ref_link_from_root_rfc() {
    let result = ref_link_from_root("RFC-0000", "docs");
    assert_eq!(result, "[RFC-0000](docs/rfc/RFC-0000.md)");
}

#[test]
fn test_ref_link_from_root_clause() {
    let result = ref_link_from_root("RFC-0000:C-WORK-DEF", "docs");
    assert_eq!(
        result,
        "[RFC-0000:C-WORK-DEF](docs/rfc/RFC-0000.md#rfc-0000c-work-def)"
    );
}

#[test]
fn test_ref_link_from_root_adr() {
    let result = ref_link_from_root("ADR-0005", "docs");
    assert_eq!(result, "[ADR-0005](docs/adr/ADR-0005.md)");
}

#[test]
fn test_ref_link_from_root_custom_path() {
    let result = ref_link_from_root("RFC-0001", "documentation");
    assert_eq!(result, "[RFC-0001](documentation/rfc/RFC-0001.md)");
}

#[test]
fn test_expand_inline_refs_from_root() {
    let text = "Per [[RFC-0002:C-RESOURCE-MODEL]], resources use verb pattern.";
    let result = expand_inline_refs_from_root(text, &default_pattern(), "docs");
    assert_eq!(
        result,
        "Per [RFC-0002:C-RESOURCE-MODEL](docs/rfc/RFC-0002.md#rfc-0002c-resource-model), resources use verb pattern."
    );
}

#[test]
fn test_expand_inline_refs_from_root_multiple() {
    let text = "See [[RFC-0000]] and [[ADR-0018]] for details.";
    let result = expand_inline_refs_from_root(text, &default_pattern(), "docs");
    assert_eq!(
        result,
        "See [RFC-0000](docs/rfc/RFC-0000.md) and [ADR-0018](docs/adr/ADR-0018.md) for details."
    );
}

#[test]
fn test_expand_inline_refs_work_item_sequential() {
    let id = "WI-9999-01-26-001";
    let text = format!("See {} for task details.", wi_ref(id));
    let result = expand_inline_refs(&text, &default_pattern());
    assert_eq!(
        result,
        format!("See [{}](../work/{}.md) for task details.", id, id)
    );
}

#[test]
fn test_expand_inline_refs_work_item_author_hash() {
    let id = "WI-9999-01-26-a7f3-001";
    let text = format!("See {} for task details.", wi_ref(id));
    let result = expand_inline_refs(&text, &default_pattern());
    assert_eq!(
        result,
        format!("See [{}](../work/{}.md) for task details.", id, id)
    );
}

#[test]
fn test_expand_inline_refs_work_item_random() {
    let id = "WI-9999-01-26-b2c9";
    let text = format!("See {} for task details.", wi_ref(id));
    let result = expand_inline_refs(&text, &default_pattern());
    assert_eq!(
        result,
        format!("See [{}](../work/{}.md) for task details.", id, id)
    );
}

#[test]
fn test_expand_inline_refs_work_item_mixed() {
    let wi_id = "WI-9999-01-26-001";
    let text = format!("Per [[RFC-0000]], see {} and [[ADR-0020]].", wi_ref(wi_id));
    let result = expand_inline_refs(&text, &default_pattern());
    assert_eq!(
        result,
        format!(
            "Per [RFC-0000](../rfc/RFC-0000.md), see [{}](../work/{}.md) and [ADR-0020](../adr/ADR-0020.md).",
            wi_id, wi_id
        )
    );
}

#[test]
fn test_expand_inline_refs_caches_pattern_and_preserves_text_on_invalid_pattern() {
    let pattern = default_pattern();
    assert_eq!(
        expand_inline_refs("See [[RFC-0000]].", &pattern),
        "See [RFC-0000](../rfc/RFC-0000.md)."
    );
    assert_eq!(
        expand_inline_refs("Again [[ADR-0001]].", &pattern),
        "Again [ADR-0001](../adr/ADR-0001.md)."
    );
    assert_eq!(
        expand_inline_refs("Keep [[RFC-0000]] untouched.", "[unclosed"),
        "Keep [[RFC-0000]] untouched."
    );
}

#[test]
fn test_cross_project_inline_and_ref_links() {
    use crate::config::PeerProjectConfig;
    use crate::render::expand_inline_refs_with_projects;
    use std::collections::BTreeMap;

    let mut projects = BTreeMap::new();
    projects.insert(
        "govctl".to_string(),
        PeerProjectConfig {
            docs_url: Some("https://govctl-org.github.io/govctl/".to_string()),
            ..PeerProjectConfig::default()
        },
    );
    projects.insert("plain".to_string(), PeerProjectConfig::default());

    let pattern = default_pattern();
    let xref = |alias: &str, id: &str| format!("[[{alias}::{id}]]");
    let input = format!(
        "See {}, {}, {}, {}, {}, and local [[RFC-0000]].",
        xref("govctl", "RFC-0011"),
        xref("govctl", "RFC-0011:C-EXPORT"),
        xref("govctl", "ADR-0079"),
        xref("govctl", "WI-2026-01-01-001"),
        xref("plain", "RFC-0001"),
    );
    let rendered = expand_inline_refs_with_projects(&input, &pattern, &projects);

    assert!(
        rendered
            .contains("[govctl::RFC-0011](https://govctl-org.github.io/govctl/rfc/RFC-0011.html)")
    );
    assert!(rendered.contains("[govctl::RFC-0011:C-EXPORT](https://govctl-org.github.io/govctl/rfc/RFC-0011.html#rfc-0011c-export)"));
    assert!(
        rendered
            .contains("[govctl::ADR-0079](https://govctl-org.github.io/govctl/adr/ADR-0079.html)")
    );
    assert!(rendered.contains("[govctl::WI-2026-01-01-001](https://govctl-org.github.io/govctl/work/WI-2026-01-01-001.html)"));
    assert!(rendered.contains(", plain::RFC-0001,"));
    assert!(rendered.contains("[RFC-0000](../rfc/RFC-0000.md)"));

    // URLs containing parentheses use CommonMark angle-bracket destinations; Guard stays plain.
    projects.insert(
        "paren".to_string(),
        PeerProjectConfig {
            docs_url: Some("https://docs.example/team)".to_string()),
            ..PeerProjectConfig::default()
        },
    );
    // Invalid docs_url (e.g. with query string) stays unlinked as plain text.
    projects.insert(
        "badurl".to_string(),
        PeerProjectConfig {
            docs_url: Some("https://docs.example/base?mode=public".to_string()),
            ..PeerProjectConfig::default()
        },
    );
    let edge = format!(
        "See {}, {}, {}, and {}.",
        xref("paren", "RFC-0001"),
        xref("govctl", "GUARD-CARGO-TEST"),
        xref("govctl", "RFC-12"),
        xref("badurl", "RFC-0001")
    );
    let edge_rendered = expand_inline_refs_with_projects(&edge, &pattern, &projects);
    assert!(
        edge_rendered.contains("[paren::RFC-0001](<https://docs.example/team)/rfc/RFC-0001.html>)")
    );
    assert!(edge_rendered.contains(", govctl::GUARD-CARGO-TEST,"));
    assert!(edge_rendered.contains(", govctl::RFC-12,"));
    assert!(edge_rendered.contains("and badurl::RFC-0001."));
}
