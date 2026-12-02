use super::*;
use crate::model::{
    AdrContent, AdrEntry, AdrMeta, AdrSpec, AdrStatus, Alternative, AlternativeStatus,
    ChangelogCategory, ChecklistItem, ChecklistStatus, WorkItemContent, WorkItemEntry,
    WorkItemMeta, WorkItemSpec, WorkItemStatus,
};

/// The default reference pattern projects get from `gov/config.toml`.
fn default_pattern() -> String {
    crate::config::SourceScanConfig::default().pattern
}

// Work item inline reference tests (per ADR-0020 ID formats)
// Constructs strings at runtime to avoid source_scan matching test fixtures

fn wi_ref(id: &str) -> String {
    format!("[[{}]]", id)
}

mod adr;
mod links;
mod rfc;
mod work;
