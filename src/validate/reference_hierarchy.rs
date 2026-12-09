use crate::diagnostic::{Diagnostic, DiagnosticCode};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ReferenceSurface {
    StructuredRef,
    BracketLink,
    BareText,
}

/// Enforce [[RFC-0000:C-REFERENCE-HIERARCHY]] across refs and inline links.
pub(super) fn check_ref_hierarchy(
    owner_id: &str,
    target_id: &str,
    diagnostic_path: &str,
    surface: ReferenceSurface,
) -> Result<(), Diagnostic> {
    check_ref_hierarchy_qualified(owner_id, target_id, target_id, diagnostic_path, surface)
}

/// Enforce [[RFC-0000:C-REFERENCE-HIERARCHY]] where `target_id` is the unqualified artifact ID
/// and `display_target` is how it appears in diagnostics (e.g. `alias::ADR-0001`).
pub(crate) fn check_ref_hierarchy_qualified(
    owner_id: &str,
    target_id: &str,
    display_target: &str,
    diagnostic_path: &str,
    surface: ReferenceSurface,
) -> Result<(), Diagnostic> {
    use crate::model::ArtifactKind;
    let owner = ArtifactKind::from_id(owner_id);
    let target = ArtifactKind::from_id(target_id);
    let owner_is_rfc = matches!(owner, Some(ArtifactKind::Rfc | ArtifactKind::Clause));
    let owner_is_adr = owner == Some(ArtifactKind::Adr);
    let owner_is_wi = owner == Some(ArtifactKind::Work);

    if target == Some(ArtifactKind::Conformance) && (owner_is_rfc || owner_is_adr || owner_is_wi) {
        let (kind, code) = if owner_is_rfc {
            ("RFC", DiagnosticCode::E0112RfcReferenceHierarchy)
        } else if owner_is_adr {
            ("ADR", DiagnosticCode::E0306AdrReferenceHierarchy)
        } else {
            ("Work Item", DiagnosticCode::E0404WorkRefNotFound)
        };
        return Err(Diagnostic::new(
            code,
            format!(
                "{kind} '{owner_id}' cannot reference current-only Conformance Case '{display_target}'"
            ),
            diagnostic_path,
        ));
    }

    if owner_is_wi {
        return Ok(());
    }
    if owner_is_rfc && matches!(target, Some(ArtifactKind::Adr | ArtifactKind::Work)) {
        return Err(Diagnostic::new(
            DiagnosticCode::E0112RfcReferenceHierarchy,
            hierarchy_message("RFC", owner_id, display_target, surface),
            diagnostic_path,
        ));
    }
    if owner_is_adr && target == Some(ArtifactKind::Work) {
        return Err(Diagnostic::new(
            DiagnosticCode::E0306AdrReferenceHierarchy,
            hierarchy_message("ADR", owner_id, display_target, surface),
            diagnostic_path,
        ));
    }
    Ok(())
}

fn hierarchy_message(
    owner_kind: &str,
    owner_id: &str,
    target_id: &str,
    surface: ReferenceSurface,
) -> String {
    match (owner_kind, surface) {
        ("RFC", ReferenceSurface::StructuredRef) => format!(
            "RFC '{owner_id}' references {target_id}, but RFCs are higher authority than ADRs and Work Items — remove this reference (the ADR or Work Item should reference the RFC, not the other way around)"
        ),
        ("RFC", ReferenceSurface::BracketLink) => format!(
            "RFC '{owner_id}' links to [[{target_id}]], but RFCs are higher authority than ADRs and Work Items — remove this link (the ADR or Work Item should reference the RFC, not the other way around)"
        ),
        ("RFC", ReferenceSurface::BareText) => format!(
            "RFC '{owner_id}' mentions {target_id}, but RFCs are higher authority than ADRs and Work Items — remove or rephrase this mention (the ADR or Work Item should reference the RFC, not the other way around)"
        ),
        ("ADR", ReferenceSurface::StructuredRef) => format!(
            "ADR '{owner_id}' references {target_id}, but ADRs are higher authority than Work Items — remove this reference (the Work Item should reference the ADR, not the other way around)"
        ),
        ("ADR", ReferenceSurface::BracketLink) => format!(
            "ADR '{owner_id}' links to [[{target_id}]], but ADRs are higher authority than Work Items — remove this link (the Work Item should reference the ADR, not the other way around)"
        ),
        ("ADR", ReferenceSurface::BareText) => format!(
            "ADR '{owner_id}' mentions {target_id}, but ADRs are higher authority than Work Items — remove or rephrase this mention (the Work Item should reference the ADR, not the other way around)"
        ),
        _ => unreachable!("only RFC and ADR hierarchy violations are diagnosable"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rfc_rejects_adr_and_wi() {
        assert!(
            check_ref_hierarchy("RFC-0001", "ADR-0001", "f", ReferenceSurface::StructuredRef,)
                .is_err()
        );
        assert!(
            check_ref_hierarchy(
                "RFC-0001",
                "WI-2026-01-17-001",
                "f",
                ReferenceSurface::StructuredRef,
            )
            .is_err()
        );
    }

    #[test]
    fn rfc_allows_rfc_and_clause() {
        assert!(
            check_ref_hierarchy("RFC-0001", "RFC-0002", "f", ReferenceSurface::StructuredRef,)
                .is_ok()
        );
        assert!(
            check_ref_hierarchy(
                "RFC-0001",
                "RFC-0002:C-FOO",
                "f",
                ReferenceSurface::StructuredRef,
            )
            .is_ok()
        );
    }

    #[test]
    fn adr_rejects_wi() {
        assert!(
            check_ref_hierarchy(
                "ADR-0001",
                "WI-2026-01-17-001",
                "f",
                ReferenceSurface::StructuredRef,
            )
            .is_err()
        );
    }

    #[test]
    fn adr_allows_rfc_adr() {
        assert!(
            check_ref_hierarchy(
                "ADR-0001",
                "RFC-0000:C-RFC-DEF",
                "f",
                ReferenceSurface::StructuredRef,
            )
            .is_ok()
        );
        assert!(
            check_ref_hierarchy("ADR-0001", "ADR-0002", "f", ReferenceSurface::StructuredRef,)
                .is_ok()
        );
    }

    #[test]
    fn work_allows_any() {
        assert!(
            check_ref_hierarchy(
                "WI-2026-01-17-001",
                "WI-2026-01-17-002",
                "f",
                ReferenceSurface::StructuredRef,
            )
            .is_ok()
        );
        assert!(
            check_ref_hierarchy(
                "WI-2026-01-17-001",
                "ADR-0001",
                "f",
                ReferenceSurface::StructuredRef,
            )
            .is_ok()
        );
    }

    #[test]
    fn preserves_structured_ref_diagnostic_wording() {
        let result =
            check_ref_hierarchy("RFC-0001", "ADR-0001", "f", ReferenceSurface::StructuredRef);

        assert!(result.is_err(), "RFC to ADR structured ref should fail");
        if let Err(err) = result {
            assert_eq!(
                err.message,
                "RFC 'RFC-0001' references ADR-0001, but RFCs are higher authority than ADRs and Work Items — remove this reference (the ADR or Work Item should reference the RFC, not the other way around)"
            );
        }
    }

    #[test]
    fn preserves_bracket_link_diagnostic_wording() {
        let target_id = "WI-2026-01-17-001";
        let result = check_ref_hierarchy("ADR-0001", target_id, "f", ReferenceSurface::BracketLink);
        assert!(result.is_err(), "ADR to WI bracket link should fail");
        if let Err(err) = result {
            assert_eq!(
                err.message,
                format!(
                    "ADR 'ADR-0001' links to [[{target_id}]], but ADRs are higher authority than Work Items — remove this link (the Work Item should reference the ADR, not the other way around)"
                )
            );
        }
    }

    #[test]
    fn bare_text_diagnostic_names_the_plain_identifier() {
        let result = check_ref_hierarchy("RFC-0001", "ADR-0001", "f", ReferenceSurface::BareText);

        assert!(result.is_err(), "RFC to ADR bare mention should fail");
        if let Err(err) = result {
            assert_eq!(
                err.message,
                "RFC 'RFC-0001' mentions ADR-0001, but RFCs are higher authority than ADRs and Work Items — remove or rephrase this mention (the ADR or Work Item should reference the RFC, not the other way around)"
            );
        }
    }
}
