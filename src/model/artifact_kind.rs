//! Artifact kinds and the artifact ID grammar.
//!
//! This module is the single source for which governed artifact kinds exist
//! and what their IDs look like. ID formats follow [[RFC-0002:C-RESOURCES]].
//! Digits are ASCII `[0-9]`, as in the bundled JSON Schemas; the regex crate's
//! `\d` would also accept non-ASCII digits.

use regex::Regex;
use std::sync::LazyLock;

/// `RFC-NNNN`.
pub const RFC_ID: &str = r"RFC-[0-9]{4}";
/// The `:C-NAME` suffix that turns an RFC ID into a Clause ID.
pub const CLAUSE_SUFFIX: &str = r":C-[A-Z][A-Z0-9-]*";
/// `ADR-NNNN`.
pub const ADR_ID: &str = r"ADR-[0-9]{4}";
/// `WI-YYYY-MM-DD-NNN`, `WI-YYYY-MM-DD-hhhh`, or `WI-YYYY-MM-DD-hhhh-NNN`.
pub const WORK_ID: &str = r"WI-[0-9]{4}-[0-9]{2}-[0-9]{2}-(?:[a-f0-9]{4}(?:-[0-9]{3})?|[0-9]{3})";
/// `GUARD-NAME`. Guard IDs are only validated by the bundled JSON Schema;
/// this keeps the grammar complete and the schema test checks it.
#[cfg_attr(not(test), allow(dead_code))]
pub const GUARD_ID: &str = r"GUARD-[A-Z][A-Z0-9-]*";
/// `CONF-NAME`.
pub const CONFORMANCE_ID: &str = r"CONF-[A-Z][A-Z0-9-]*";

/// Alternation of every ID that governed prose may reference inline: RFCs
/// with an optional Clause suffix, ADRs, Work Items, and Conformance Cases.
pub fn referenceable_id_alternation() -> String {
    format!("{RFC_ID}(?:{CLAUSE_SUFFIX})?|{ADR_ID}|{WORK_ID}|{CONFORMANCE_ID}")
}

static WORK_ID_RE: LazyLock<Result<Regex, regex::Error>> =
    LazyLock::new(|| Regex::new(&format!("^{WORK_ID}$")));

/// Whether `value` is a well-formed Work Item ID.
pub fn is_work_item_id(value: &str) -> bool {
    WORK_ID_RE.as_ref().is_ok_and(|re| re.is_match(value))
}

static ALLOCATED_ID_RE: LazyLock<Result<Regex, regex::Error>> =
    LazyLock::new(|| Regex::new(&format!("^(?:{RFC_ID}|{ADR_ID}|{WORK_ID})$")));

/// Whether `value` is an ID that govctl allocates by sequence: an RFC, ADR,
/// or Work Item ID.
pub fn is_allocated_id(value: &str) -> bool {
    ALLOCATED_ID_RE.as_ref().is_ok_and(|re| re.is_match(value))
}

/// Whether `path`, found in a directory that stores artifacts, is an artifact
/// file: a `.toml` file whose name does not begin with `.`. Hidden files such
/// as macOS AppleDouble `._ADR-0001.toml` are not artifacts.
/// [[RFC-0002:C-ARTIFACT-LOADING]]
pub fn is_artifact_file(path: &std::path::Path) -> bool {
    path.extension().is_some_and(|ext| ext == "toml") && !is_hidden(path)
}

/// Whether the file name of `path` begins with `.`. Compares raw bytes, so a
/// visible name that is not valid UTF-8 is not mistaken for a hidden one.
pub fn is_hidden(path: &std::path::Path) -> bool {
    path.file_name()
        .is_some_and(|name| name.as_encoded_bytes().starts_with(b"."))
}

/// A governed artifact kind.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, clap::ValueEnum)]
pub enum ArtifactKind {
    Rfc,
    Clause,
    Adr,
    Work,
    Guard,
    Conformance,
}

impl ArtifactKind {
    pub const ALL: [Self; 6] = [
        Self::Rfc,
        Self::Clause,
        Self::Adr,
        Self::Work,
        Self::Guard,
        Self::Conformance,
    ];

    /// The resource name used by the CLI, edit rules, and the catalog.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Rfc => "rfc",
            Self::Clause => "clause",
            Self::Adr => "adr",
            Self::Work => "work",
            Self::Guard => "guard",
            Self::Conformance => "conformance",
        }
    }

    /// The directory under the governance root that stores this kind.
    /// Clauses live inside their RFC's directory.
    pub fn dir_name(self) -> &'static str {
        match self {
            Self::Rfc | Self::Clause => "rfc",
            Self::Adr => "adr",
            Self::Work => "work",
            Self::Guard => "guard",
            Self::Conformance => "conformance",
        }
    }

    /// The kind whose resource name is `value`.
    pub fn parse(value: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|kind| kind.as_str() == value)
    }

    /// The kind an artifact ID belongs to, judged by its prefix. A Clause ID
    /// is an RFC ID with a `:` suffix. Returns `None` for any other prefix.
    pub fn from_id(id: &str) -> Option<Self> {
        if id.starts_with("RFC-") {
            Some(if id.contains(':') {
                Self::Clause
            } else {
                Self::Rfc
            })
        } else if id.starts_with("ADR-") {
            Some(Self::Adr)
        } else if id.starts_with("WI-") {
            Some(Self::Work)
        } else if id.starts_with("GUARD-") {
            Some(Self::Guard)
        } else if id.starts_with("CONF-") {
            Some(Self::Conformance)
        } else {
            None
        }
    }
}

#[cfg(test)]
#[path = "artifact_kind_tests.rs"]
mod tests;
