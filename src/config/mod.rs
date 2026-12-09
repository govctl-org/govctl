//! Configuration loading and management.
//!
//! Implements [[RFC-0009]] source scan selection and ignore semantics.

use serde::{Deserialize, Serialize};
use std::path::PathBuf;

mod id_strategy;
mod runtime;
mod template;

pub use id_strategy::IdStrategy;

/// Governance root directory name, relative to the project root.
pub const GOV_DIR: &str = "gov";
/// Project configuration file name inside the governance root.
pub const CONFIG_FILE: &str = "config.toml";

/// Project configuration (gov/config.toml)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Config {
    /// Absolute path to `gov/` — not configurable, derived from config file location.
    #[serde(skip)]
    pub gov_root: PathBuf,
    /// Whether a governed project was discovered during load. False when the
    /// config fell back to implicit defaults outside any govctl project.
    #[serde(skip)]
    pub governed: bool,
    /// Whether `paths.agent_dir` was present in the loaded config.
    #[serde(skip)]
    pub agent_dir_explicit: bool,
    #[serde(default)]
    pub project: ProjectConfig,
    #[serde(default)]
    pub paths: PathsConfig,
    #[serde(default)]
    pub schema: SchemaConfig,
    #[serde(default)]
    pub source_scan: SourceScanConfig,
    #[serde(default)]
    pub work_item: WorkItemConfig,
    #[serde(default)]
    pub verification: VerificationConfig,
    #[serde(default)]
    pub concurrency: ConcurrencyConfig,
    #[serde(default)]
    pub tags: TagsConfig,
    /// [[RFC-0002:C-CHECK-POLICY]]
    #[serde(default)]
    pub check: CheckPolicyConfig,
    #[serde(default)]
    pub workspace: WorkspaceConfig,
    /// Peer govctl projects for cross-project references. [[RFC-0012:C-DECLARATION]]
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub projects: std::collections::BTreeMap<String, PeerProjectConfig>,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            gov_root: PathBuf::from(GOV_DIR),
            governed: false,
            agent_dir_explicit: false,
            project: ProjectConfig::default(),
            paths: PathsConfig::default(),
            schema: SchemaConfig::default(),
            source_scan: SourceScanConfig::default(),
            work_item: WorkItemConfig::default(),
            verification: VerificationConfig::default(),
            concurrency: ConcurrencyConfig::default(),
            tags: TagsConfig::default(),
            check: CheckPolicyConfig::default(),
            workspace: WorkspaceConfig::default(),
            projects: std::collections::BTreeMap::new(),
        }
    }
}

/// One peer project declaration under `[projects.<alias>]`. [[RFC-0012:C-DECLARATION]]
#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq, Eq)]
pub struct PeerProjectConfig {
    /// Relative or absolute path to the peer project root (typically for monorepos/submodules).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub path: Option<PathBuf>,
    /// Path to a `govctl export -o json` snapshot file for offline CI validation.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub snapshot: Option<PathBuf>,
    /// Absolute `http://` or `https://` base URL for rendered cross-project links.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub docs_url: Option<String>,
    /// Policy when neither a usable `path` nor `snapshot` is available: `warn` (default), `error`, or `ignore`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub missing: Option<String>,
}

/// Workspace coordination configuration.
///
/// Implements [[RFC-0010:C-COMMAND-SCOPE]] primary-workspace naming for VCS
/// tools (such as jj) whose workspaces are peers with no inherent primary,
/// and the configurable claim inactivity period of
/// [[RFC-0010:C-ARTIFACT-CLAIM]].
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WorkspaceConfig {
    /// Name of the primary jj workspace. A name (not a path) keeps the
    /// versioned config machine-independent; when unset, jj's initial
    /// `default` workspace is the primary. Ignored for git, whose main
    /// working tree is the primary by definition.
    #[serde(default)]
    pub primary: Option<String>,
    /// Days of inactivity after which a workspace's artifact claims expire
    /// and no longer block other workspaces (default: 7).
    #[serde(default = "default_claim_ttl_days")]
    pub claim_ttl_days: u64,
}

fn default_claim_ttl_days() -> u64 {
    7
}

impl Default for WorkspaceConfig {
    fn default() -> Self {
        Self {
            primary: None,
            claim_ttl_days: default_claim_ttl_days(),
        }
    }
}

/// Controlled-vocabulary tag configuration.
///
/// Defines the allowed tag set for the project. Artifacts may only use tags
/// listed here. Implements [[RFC-0002:C-RESOURCES]] controlled-vocabulary tags.
/// An empty `allowed` list means no tags are permitted (deny-all).
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct TagsConfig {
    /// Allowed tag values (each must match `^[a-z][a-z0-9-]*$`).
    /// Empty = deny all.
    #[serde(default)]
    pub allowed: Vec<String>,
    /// Declared facets, keyed by facet name. [[RFC-0002:C-FACET-TAGS]]
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub facets: std::collections::BTreeMap<String, FacetConfig>,
}

/// One facet declaration under `[tags.facets.<name>]`. [[RFC-0002:C-FACET-TAGS]]
#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq, Eq)]
pub struct FacetConfig {
    /// Allowed values; their order is the facet's value order.
    #[serde(default)]
    pub values: Vec<String>,
    /// At most one value per artifact.
    #[serde(default)]
    pub single: bool,
    /// Artifact kinds that may carry the facet; all kinds when absent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kinds: Option<Vec<String>>,
    /// `local` (default) or `external`: who owns the facet's values.
    /// [[RFC-0011:C-EXTERNAL-FACETS]]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub managed_by: Option<String>,
}

impl FacetConfig {
    /// Whether a tracker owns this facet's values. [[RFC-0011:C-EXTERNAL-FACETS]]
    pub fn is_external(&self) -> bool {
        self.managed_by.as_deref() == Some("external")
    }
}

/// Project-level verification guard policy.
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct VerificationConfig {
    #[serde(default)]
    pub enabled: bool,
    #[serde(default)]
    pub default_guards: Vec<String>,
}

/// Concurrency and write-safety configuration.
///
/// Implements [[RFC-0004]] concurrent write safety (configurable lock timeout).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConcurrencyConfig {
    /// Maximum seconds to wait for exclusive access before failing (default: 30).
    #[serde(default = "default_lock_timeout_secs")]
    pub lock_timeout_secs: u64,
}

fn default_lock_timeout_secs() -> u64 {
    30
}

impl Default for ConcurrencyConfig {
    fn default() -> Self {
        Self {
            lock_timeout_secs: default_lock_timeout_secs(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ProjectConfig {
    #[serde(default = "default_project_name")]
    pub name: String,
    /// Default owner for new RFCs (e.g., "@your-handle" or "@org-name")
    #[serde(default = "default_owner")]
    pub default_owner: String,
}

fn default_project_name() -> String {
    "govctl-project".to_string()
}

fn default_owner() -> String {
    // Check environment variable first (useful for testing)
    if let Ok(owner) = std::env::var("GOVCTL_DEFAULT_OWNER") {
        return owner;
    }

    // Try to get git user.name, fall back to placeholder.
    // The value becomes an owner handle, so "@" alone is not useful.
    git_config_value("user.name")
        .map(|name| format!("@{name}"))
        .filter(|owner| owner.len() > 1)
        .unwrap_or_else(|| "@your-handle".to_string())
}

fn git_config_value(key: &str) -> Option<String> {
    let output = std::process::Command::new("git")
        .args(["config", key])
        .output()
        .ok()?;

    if !output.status.success() {
        return None;
    }

    let value = String::from_utf8(output.stdout).ok()?;
    let value = value.trim();
    if value.is_empty() {
        return None;
    }

    Some(value.to_string())
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PathsConfig {
    /// Output directory for rendered docs (docs/)
    #[serde(default = "default_docs_output")]
    pub docs_output: PathBuf,
    /// AI agent directory (Claude, Cursor, Windsurf, etc.)
    /// Contains skills/ and agents/ subdirs, written by `init-skills`
    #[serde(default = "default_agent_dir")]
    pub agent_dir: PathBuf,
}

fn default_docs_output() -> PathBuf {
    PathBuf::from("docs")
}

pub fn default_agent_dir() -> PathBuf {
    PathBuf::from(".claude")
}

impl Default for PathsConfig {
    fn default() -> Self {
        Self {
            docs_output: default_docs_output(),
            agent_dir: default_agent_dir(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SchemaConfig {
    #[serde(default = "default_schema_version")]
    pub version: u32,
}

fn default_schema_version() -> u32 {
    crate::cmd::migrate::CURRENT_SCHEMA_VERSION
}

impl Default for SchemaConfig {
    fn default() -> Self {
        Self {
            version: default_schema_version(),
        }
    }
}

/// Source code scanning configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SourceScanConfig {
    /// Enable source code scanning (default: false)
    #[serde(default)]
    pub enabled: bool,
    /// Positive gitignore-style patterns for files to include.
    #[serde(default = "default_scan_include")]
    pub include: Vec<String>,
    /// Schema-v4 exclusion patterns retained only for migration.
    #[serde(default, rename = "exclude", skip_serializing)]
    pub(crate) legacy_exclude: Option<Vec<String>>,
    /// Regex pattern with capture group 1 for artifact ID
    #[serde(default = "default_scan_pattern")]
    pub pattern: String,
}

fn default_scan_include() -> Vec<String> {
    vec![
        "src/**/*.rs".to_string(),
        "crates/**/*.rs".to_string(),
        "**/*.md".to_string(),
    ]
}

fn default_scan_pattern() -> String {
    // Matches double-bracket references (with optional peer alias prefix per [[RFC-0012:C-SYNTAX]]):
    // - [[RFC-NNNN]] or [[RFC-NNNN:C-CLAUSE]]
    // - [[ADR-NNNN]]
    // - [[WI-YYYY-MM-DD-NNN]] (sequential)
    // - [[WI-YYYY-MM-DD-HHHH-NNN]] (author-hash)
    // - [[WI-YYYY-MM-DD-HHHH]] (random)
    // - [[CONF-<NAME>]] (conformance case)
    // - [[<alias>::<artifact-id>]] (cross-project reference)
    format!(
        r"\[\[([^\]\s:<>]+::(?:RFC|ADR|WI|GUARD|CONF)-[^\]\s]*|{})\]\]",
        crate::model::artifact_kind::referenceable_id_alternation()
    )
}

impl Default for SourceScanConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            include: default_scan_include(),
            legacy_exclude: None,
            pattern: default_scan_pattern(),
        }
    }
}

/// Work item configuration
///
/// Implements [[ADR-0020]] configurable work item ID strategies.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WorkItemConfig {
    /// ID generation strategy (default: sequential)
    #[serde(default)]
    pub id_strategy: IdStrategy,
}

impl Default for WorkItemConfig {
    fn default() -> Self {
        Self {
            id_strategy: IdStrategy::Sequential,
        }
    }
}

/// `[check]` policy: warnings a project raises to errors.
/// [[RFC-0002:C-CHECK-POLICY]]
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct CheckPolicyConfig {
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub severity: std::collections::BTreeMap<String, String>,
}
