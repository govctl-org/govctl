use super::edit_target_kind;
use crate::model::ArtifactKind;

#[test]
fn test_artifact_type_clause() {
    assert_eq!(
        edit_target_kind("RFC-0001:C-NAME"),
        Some(ArtifactKind::Clause)
    );
    assert_eq!(
        edit_target_kind("RFC-0000:C-SUMMARY"),
        Some(ArtifactKind::Clause)
    );
}

#[test]
fn test_artifact_type_rfc() {
    assert_eq!(edit_target_kind("RFC-0001"), Some(ArtifactKind::Rfc));
    assert_eq!(edit_target_kind("RFC-9999"), Some(ArtifactKind::Rfc));
}

#[test]
fn test_artifact_type_adr() {
    assert_eq!(edit_target_kind("ADR-0001"), Some(ArtifactKind::Adr));
    assert_eq!(edit_target_kind("ADR-0007"), Some(ArtifactKind::Adr));
}

#[test]
fn test_artifact_type_work_item_by_prefix() {
    assert_eq!(
        edit_target_kind("WI-2026-01-17-001"),
        Some(ArtifactKind::Work)
    );
}

#[test]
fn test_artifact_type_conformance() {
    assert_eq!(
        edit_target_kind("CONF-TRACE-CASE"),
        Some(ArtifactKind::Conformance)
    );
}

#[test]
fn test_hyphenated_names_are_not_work_items() {
    // [[RFC-0002:C-ARTIFACT-ARGUMENTS]]: only exact IDs resolve.
    assert_eq!(edit_target_kind("2026-01-17-add-tests"), None);
    assert_eq!(edit_target_kind("ADR-1:x"), Some(ArtifactKind::Adr));
}

#[test]
fn test_artifact_type_unknown() {
    assert_eq!(edit_target_kind("UNKNOWN"), None);
    assert_eq!(edit_target_kind("foo"), None);
}
