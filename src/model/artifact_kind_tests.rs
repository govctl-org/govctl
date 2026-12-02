use super::*;

#[test]
fn from_id_classifies_each_prefix() {
    assert_eq!(ArtifactKind::from_id("RFC-0001"), Some(ArtifactKind::Rfc));
    assert_eq!(
        ArtifactKind::from_id("RFC-0000:C-SUMMARY"),
        Some(ArtifactKind::Clause)
    );
    assert_eq!(ArtifactKind::from_id("ADR-0007"), Some(ArtifactKind::Adr));
    assert_eq!(
        ArtifactKind::from_id("WI-2026-01-17-001"),
        Some(ArtifactKind::Work)
    );
    assert_eq!(
        ArtifactKind::from_id("GUARD-CARGO-TEST"),
        Some(ArtifactKind::Guard)
    );
    assert_eq!(
        ArtifactKind::from_id("CONF-TRACE-CASE"),
        Some(ArtifactKind::Conformance)
    );
    assert_eq!(ArtifactKind::from_id("JIRA-123"), None);
    assert_eq!(ArtifactKind::from_id("foo"), None);
}

#[test]
fn as_str_and_parse_round_trip() {
    for kind in ArtifactKind::ALL {
        assert_eq!(ArtifactKind::parse(kind.as_str()), Some(kind));
    }
    assert_eq!(ArtifactKind::parse("release"), None);
}

#[test]
fn work_item_and_allocated_id_checks_follow_the_grammar() {
    for id in [
        "WI-2026-01-17-001",
        "WI-2026-01-17-ab12",
        "WI-2026-01-17-ab12-003",
    ] {
        assert!(is_work_item_id(id), "{id}");
        assert!(is_allocated_id(id), "{id}");
    }
    for id in [
        "WI-2026-01-17-01",
        "WI-2026-01-17-AB12",
        "WI-26-01-17-001",
        "WI-2026-01-17-001-x",
    ] {
        assert!(!is_work_item_id(id), "{id}");
    }
    assert!(is_allocated_id("RFC-0001"));
    assert!(is_allocated_id("ADR-0042"));
    for id in [
        "RFC-001",
        "RFC-0001:C-X",
        "RFC-\u{0660}\u{0661}\u{0662}\u{0663}",
        "GUARD-X",
        "CONF-X",
        "{{ID}}",
    ] {
        assert!(!is_allocated_id(id), "{id}");
    }
}

/// The bundled JSON Schemas are an external contract and spell ID patterns
/// out in JSON. Every artifact ID pattern in them must be one of the shared
/// patterns above, so the two cannot drift apart.
#[test]
fn bundled_schema_id_patterns_match_the_shared_grammar() -> Result<(), Box<dyn std::error::Error>> {
    let allowed: Vec<String> = [
        RFC_ID.to_string(),
        format!("{RFC_ID}{CLAUSE_SUFFIX}"),
        ADR_ID.to_string(),
        WORK_ID.to_string(),
        GUARD_ID.to_string(),
        CONFORMANCE_ID.to_string(),
    ]
    .into_iter()
    .map(|pattern| format!("^{pattern}$"))
    .collect();

    fn collect(value: &serde_json::Value, found: &mut Vec<String>) {
        match value {
            serde_json::Value::Object(map) => {
                for (key, child) in map {
                    match (key.as_str(), child) {
                        ("pattern", serde_json::Value::String(pattern)) => {
                            found.push(pattern.clone())
                        }
                        _ => collect(child, found),
                    }
                }
            }
            serde_json::Value::Array(items) => items.iter().for_each(|item| collect(item, found)),
            _ => {}
        }
    }

    let mut checked = 0;
    for template in crate::schema::ARTIFACT_SCHEMA_TEMPLATES {
        let schema: serde_json::Value = serde_json::from_str(template.content)?;
        let mut patterns = Vec::new();
        collect(&schema, &mut patterns);
        for pattern in patterns {
            let is_id_pattern = ["^RFC-", "^ADR-", "^WI-", "^GUARD-", "^CONF-"]
                .iter()
                .any(|prefix| pattern.starts_with(prefix));
            if !is_id_pattern {
                continue;
            }
            // JSON Schema writes `\d` in some places and `[0-9]` in others;
            // both mean an ASCII digit there.
            let normalized = pattern.replace(r"\d", "[0-9]");
            assert!(
                allowed.contains(&normalized),
                "{}: ID pattern {pattern} is not one of the shared patterns",
                template.filename
            );
            checked += 1;
        }
    }
    assert!(
        checked > 10,
        "expected to check the schema ID patterns, found {checked}"
    );
    Ok(())
}

#[test]
fn hidden_files_are_not_artifact_files() {
    use std::path::Path;
    assert!(is_artifact_file(Path::new("gov/adr/ADR-0001.toml")));
    assert!(!is_artifact_file(Path::new("gov/adr/._ADR-0001.toml")));
    assert!(!is_artifact_file(Path::new("gov/adr/.ADR-0001.toml")));
    assert!(!is_artifact_file(Path::new("gov/adr/ADR-0001.toml.bak")));
}

/// A visible name that is not valid UTF-8 is still an artifact file, so its
/// load failure is reported instead of the file being skipped.
#[cfg(unix)]
#[test]
fn non_utf8_visible_names_are_artifact_files() {
    use std::ffi::OsStr;
    use std::os::unix::ffi::OsStrExt;
    use std::path::Path;
    let visible = Path::new("gov/adr").join(OsStr::from_bytes(b"ADR-\xff.toml"));
    let hidden = Path::new("gov/adr").join(OsStr::from_bytes(b"._ADR-\xff.toml"));
    assert!(is_artifact_file(&visible));
    assert!(!is_artifact_file(&hidden));
}
