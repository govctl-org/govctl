use super::super::Scope;
use crate::ArtifactKind;
use crate::cmd;
use crate::diagnostic::{Diagnostic, DiagnosticCode, DiagnosticResult};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum ShowKind {
    Rfc,
    Clause,
    Adr,
    Work,
    Guard,
    Conformance,
}

impl ShowKind {
    pub(super) fn from_artifact(artifact: cmd::edit::ArtifactKind) -> Self {
        match artifact {
            cmd::edit::ArtifactKind::Rfc => Self::Rfc,
            cmd::edit::ArtifactKind::Clause => Self::Clause,
            cmd::edit::ArtifactKind::Adr => Self::Adr,
            cmd::edit::ArtifactKind::Work => Self::Work,
            cmd::edit::ArtifactKind::Guard => Self::Guard,
            cmd::edit::ArtifactKind::Conformance => Self::Conformance,
        }
    }
}

pub(super) fn extract_artifact_scope(
    scope: &Scope,
) -> DiagnosticResult<(cmd::edit::ArtifactKind, &str)> {
    match scope {
        Scope::Artifact { artifact, id } => Ok((*artifact, id.as_str())),
        Scope::Target { artifact, id, .. } => Ok((*artifact, id.as_str())),
        Scope::Global | Scope::Collection { .. } => Err(Diagnostic::new(
            DiagnosticCode::E0821InvalidCommandScope,
            "Expected artifact scope",
            "command router",
        )),
    }
}

pub(super) fn extract_target_scope(
    scope: &Scope,
) -> DiagnosticResult<(
    cmd::edit::ArtifactKind,
    &str,
    &cmd::edit::engine::ResolvedTarget,
)> {
    match scope {
        Scope::Target {
            artifact,
            id,
            target,
        } => Ok((*artifact, id.as_str(), target)),
        Scope::Global | Scope::Collection { .. } | Scope::Artifact { .. } => Err(Diagnostic::new(
            DiagnosticCode::E0821InvalidCommandScope,
            "Expected target scope",
            "command router",
        )),
    }
}

pub(super) fn extract_collection_scope(scope: &Scope) -> DiagnosticResult<ArtifactKind> {
    match scope {
        Scope::Collection { target } => Ok(*target),
        Scope::Global | Scope::Artifact { .. } | Scope::Target { .. } => Err(Diagnostic::new(
            DiagnosticCode::E0821InvalidCommandScope,
            "Expected collection scope",
            "command router",
        )),
    }
}
