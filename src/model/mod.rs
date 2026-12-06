//! Data models for all governed artifacts.
//!
//! Implements data structures per [[RFC-0000]] governance framework:
//! - RFCs with clauses ([[RFC-0000:C-RFC-DEF]])
//! - ADRs ([[RFC-0000:C-ADR-DEF]])
//! - Work Items ([[RFC-0000:C-WORK-DEF]])
//! - Guards ([[RFC-0000:C-GUARD-DEF]])
//! - Releases ([[RFC-0000:C-RELEASE-DEF]])
//! - Conformance Cases ([[RFC-0008:C-CONFORMANCE-CASE]])
//!
//! Lifecycle state machines per [[RFC-0001]].

mod adr;
pub mod artifact_kind;
mod changelog;
mod clause;
mod conformance;
mod guard;
mod index;
mod link;
mod release;
mod rfc;
#[cfg(test)]
mod tests;
mod work;

pub use adr::{AdrContent, AdrMeta, AdrSpec, AdrStatus, Alternative, AlternativeStatus};
pub use artifact_kind::ArtifactKind;
pub use changelog::{ChangelogCategory, ChangelogEntry};
pub use clause::{ClauseKind, ClauseSpec, ClauseStatus, ClauseWire};
#[cfg(feature = "tui")]
pub use conformance::ConformanceApplicability;
pub use conformance::{
    ConformanceContent, ConformanceMeta, ConformanceSpec, ConformanceTraceCase, RequirementBinding,
    derive_conformance_trace,
};
pub use guard::{GuardCheck, GuardMeta, GuardSpec};
pub use index::{
    AdrEntry, ClauseEntry, ConformanceEntry, GuardEntry, ProjectIndex, RfcIndex, WorkItemEntry,
};
pub use link::Link;
pub use release::{Release, ReleasesFile};
pub use rfc::{RfcPhase, RfcSpec, RfcStatus, RfcWire, SectionSpec};
pub use work::{
    ChecklistItem, ChecklistStatus, GuardWaiver, WorkItemContent, WorkItemMeta, WorkItemSpec,
    WorkItemStatus, WorkItemVerification,
};
