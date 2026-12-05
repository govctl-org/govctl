use crate::model::{AdrStatus, RfcPhase, RfcStatus, WorkItemStatus};

/// Check if RFC status transition is valid.
pub fn is_valid_status_transition(from: RfcStatus, to: RfcStatus) -> bool {
    matches!(
        (from, to),
        (RfcStatus::Draft, RfcStatus::Normative) | (RfcStatus::Normative, RfcStatus::Deprecated)
    )
}

/// Check if RFC phase transition is valid.
pub fn is_valid_phase_transition(from: RfcPhase, to: RfcPhase) -> bool {
    matches!(
        (from, to),
        (RfcPhase::Spec, RfcPhase::Impl)
            | (RfcPhase::Impl, RfcPhase::Test)
            | (RfcPhase::Test, RfcPhase::Stable)
    )
}

/// Check if ADR status transition is valid.
///
/// ADR lifecycle:
/// - proposed -> accepted -> superseded
/// - proposed -> rejected
pub fn is_valid_adr_transition(from: AdrStatus, to: AdrStatus) -> bool {
    matches!(
        (from, to),
        (AdrStatus::Proposed, AdrStatus::Accepted)
            | (AdrStatus::Proposed, AdrStatus::Rejected)
            | (AdrStatus::Accepted, AdrStatus::Superseded)
    )
}

/// Check if Work Item status transition is valid.
pub fn is_valid_work_transition(from: WorkItemStatus, to: WorkItemStatus) -> bool {
    matches!(
        (from, to),
        (WorkItemStatus::Queue, WorkItemStatus::Active)
            | (WorkItemStatus::Active, WorkItemStatus::Done)
            | (WorkItemStatus::Done, WorkItemStatus::Active)
            | (WorkItemStatus::Queue, WorkItemStatus::Cancelled)
            | (WorkItemStatus::Active, WorkItemStatus::Cancelled)
    )
}

/// Valid RFC status transition targets, for diagnostics. [[RFC-0000:C-STATUS-LIFECYCLE]]
pub fn valid_rfc_status_targets(status: RfcStatus) -> &'static str {
    match status {
        RfcStatus::Draft => "normative",
        RfcStatus::Normative => "deprecated",
        RfcStatus::Deprecated => "none (deprecated is terminal)",
    }
}

/// Valid RFC phase transition targets, for diagnostics. [[RFC-0000:C-PHASE-LIFECYCLE]]
pub fn valid_rfc_phase_targets(phase: RfcPhase) -> &'static str {
    match phase {
        RfcPhase::Spec => "impl",
        RfcPhase::Impl => "test",
        RfcPhase::Test => "stable",
        RfcPhase::Stable => "none (stable is terminal for the current version)",
    }
}

/// Valid ADR status transition targets, for diagnostics. [[RFC-0000:C-STATUS-LIFECYCLE]]
pub fn valid_adr_targets(status: AdrStatus) -> &'static str {
    match status {
        AdrStatus::Proposed => "accepted, rejected",
        AdrStatus::Accepted => "superseded",
        AdrStatus::Rejected => "none (rejected is terminal)",
        AdrStatus::Superseded => "none (superseded is terminal)",
    }
}

/// Valid Work Item status transition targets, for diagnostics. [[RFC-0002:C-LIFECYCLE-VERBS]]
pub fn valid_work_targets(status: WorkItemStatus) -> &'static str {
    match status {
        WorkItemStatus::Queue => "active, cancelled",
        WorkItemStatus::Active => "done, cancelled",
        WorkItemStatus::Done => "active when no release references the Work Item",
        WorkItemStatus::Cancelled => "none (cancelled is terminal)",
    }
}

#[cfg(test)]
mod tests;
