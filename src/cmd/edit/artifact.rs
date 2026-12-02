use crate::diagnostic::{Diagnostic, DiagnosticCode};
use crate::model::ArtifactKind;

/// The artifact kind an edit command targets.
///
/// Beyond [`ArtifactKind::from_id`], edits accept any ID containing `:` as a
/// Clause and any other hyphenated name as a partial Work Item file name.
pub fn edit_target_kind(id: &str) -> Option<ArtifactKind> {
    if id.contains(':') {
        return Some(ArtifactKind::Clause);
    }
    ArtifactKind::from_id(id).or_else(|| id.contains('-').then_some(ArtifactKind::Work))
}

pub fn unknown_artifact_error(id: &str) -> Diagnostic {
    Diagnostic::new(
        DiagnosticCode::E0819UnknownArtifactType,
        format!("Unknown artifact type: {id}"),
        id,
    )
}

#[cfg(test)]
#[path = "artifact_tests.rs"]
mod tests;
