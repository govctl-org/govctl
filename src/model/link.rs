//! Links from artifacts to tracker items. [[RFC-0011:C-LINKS]]

use serde::{Deserialize, Serialize};

/// One link in an artifact's `[govctl] links` list.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Link {
    pub url: String,
    pub kind: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
}

/// The link kinds RFC-0011 allows.
pub const LINK_KINDS: &[&str] = &["issue", "merge-request", "milestone", "discussion", "other"];
