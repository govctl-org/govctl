use crate::diagnostic::{Diagnostic, DiagnosticCode};
use crate::model::ArtifactKind;

/// The artifact kind an edit command targets, judged from the exact ID.
/// [[RFC-0002:C-ARTIFACT-ARGUMENTS]]
pub fn edit_target_kind(id: &str) -> Option<ArtifactKind> {
    ArtifactKind::from_id(id)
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
