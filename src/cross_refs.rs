//! Cross-project governance reference parsing, peer catalog loading, and validation.
//!
//! Implements [[RFC-0012]] (`C-SYNTAX`, `C-DECLARATION`, `C-VALIDATION`, `C-RENDER`).

use crate::config::{Config, PeerProjectConfig};
use crate::diagnostic::{Diagnostic, DiagnosticCode};
use crate::model::ArtifactKind;
use serde::Deserialize;
use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};

/// Parsed `<alias>::<artifact-id>` cross-project reference.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CrossRef<'a> {
    pub alias: &'a str,
    pub artifact_id: &'a str,
}

/// Resolution policy when neither a usable local `path` nor a valid `snapshot` is available.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum MissingPolicy {
    #[default]
    Warn,
    Error,
    Ignore,
}

/// Read-only metadata for one artifact in a peer project catalog.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PeerArtifactInfo {
    pub kind: ArtifactKind,
    pub status: String,
    pub superseded_by: Option<String>,
}

/// Read-only index of artifacts belonging to a peer govctl project.
#[derive(Debug, Clone, Default)]
pub struct PeerCatalog {
    pub entries: HashMap<String, PeerArtifactInfo>,
}

#[cfg(test)]
/// Where a resolved peer catalog came from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PeerSource {
    LocalPath(PathBuf),
    Snapshot(PathBuf),
    Unresolved,
}

/// Resolution outcome for one declared `[projects.<alias>]` entry.
#[derive(Debug, Clone)]
pub struct ResolvedPeer {
    #[cfg(test)]
    pub source: PeerSource,
    pub primary: Option<PeerCatalog>,
    pub snapshot: Option<PeerCatalog>,
    pub missing_policy: MissingPolicy,
    pub config_diagnostics: Vec<Diagnostic>,
}

/// Local per-workspace `.govctl/local.toml` overrides (gitignored).
#[derive(Debug, Default, Deserialize)]
struct LocalOverrideConfig {
    #[serde(default)]
    projects: BTreeMap<String, LocalPeerOverride>,
}

#[derive(Debug, Default, Deserialize)]
struct LocalPeerOverride {
    #[serde(default)]
    path: Option<PathBuf>,
}

/// Return true if `alias` matches `^[a-z][a-z0-9_-]*$` per [[RFC-0012:C-SYNTAX]].
pub fn is_valid_alias(alias: &str) -> bool {
    let mut chars = alias.chars();
    let Some(first) = chars.next() else {
        return false;
    };
    first.is_ascii_lowercase()
        && chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, '_' | '-'))
}

/// Parse `<alias>::<artifact-id>` if the input contains `::`.
pub fn parse_cross_ref(raw: &str) -> Option<CrossRef<'_>> {
    let (alias, artifact_id) = raw.split_once("::")?;
    Some(CrossRef { alias, artifact_id })
}

/// Environment variable override name for a peer alias (`GOVCTL_PROJECT_<ALIAS>`).
pub fn env_var_name(alias: &str) -> String {
    let normalized: String = alias
        .chars()
        .map(|c| {
            if c == '-' {
                '_'
            } else {
                c.to_ascii_uppercase()
            }
        })
        .collect();
    format!("GOVCTL_PROJECT_{normalized}")
}

/// Return true if `url` is a valid absolute `http://` or `https://` base URL with a non-empty valid host.
pub fn is_valid_docs_url(url: &str) -> bool {
    let rest = url
        .strip_prefix("https://")
        .or_else(|| url.strip_prefix("http://"));
    let Some(rest) = rest else {
        return false;
    };
    if rest.is_empty()
        || rest.chars().any(char::is_whitespace)
        || rest.contains('?')
        || rest.contains('#')
    {
        return false;
    }
    let authority = rest.split('/').next().unwrap_or("");
    if authority.is_empty() || authority.contains('@') {
        return false;
    }
    if let Some(ipv6_rest) = authority.strip_prefix('[') {
        let Some((host, after)) = ipv6_rest.split_once(']') else {
            return false;
        };
        if host.parse::<std::net::Ipv6Addr>().is_err() {
            return false;
        }
        return after.is_empty()
            || after
                .strip_prefix(':')
                .is_some_and(|port| port.parse::<u16>().is_ok());
    }
    let host = match authority.rsplit_once(':') {
        Some((host, port)) => {
            if port.parse::<u16>().is_err() {
                return false;
            }
            host
        }
        None => authority,
    };
    !host.is_empty()
        && !host.starts_with('.')
        && !host.ends_with('.')
        && !host.starts_with('-')
        && !host.ends_with('-')
        && host
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-'))
}

/// Return true if `id` matches a complete, valid cross-project target artifact ID
/// (using shared artifact_kind grammar including `GUARD_ID` per [[RFC-0012:C-SYNTAX]]).
pub fn is_valid_target_id(id: &str) -> bool {
    use regex::Regex;
    use std::sync::OnceLock;

    static RE: OnceLock<Option<Regex>> = OnceLock::new();
    let re = RE.get_or_init(|| {
        let pattern = format!(
            "^(?:{}|{})$",
            crate::model::artifact_kind::referenceable_id_alternation(),
            crate::model::artifact_kind::GUARD_ID,
        );
        Regex::new(&pattern).ok()
    });
    re.as_ref().is_some_and(|r| r.is_match(id))
}

/// Resolve all `[projects.<alias>]` declarations using environment variables and `.govctl/local.toml`.
pub fn load_peer_catalogs(config: &Config) -> HashMap<String, ResolvedPeer> {
    load_peer_catalogs_with_env(config, |name| std::env::var_os(name))
}

/// Testable entry point allowing callers to inject environment variable lookups without mutating process env.
pub(crate) fn load_peer_catalogs_with_env(
    config: &Config,
    env_lookup: impl Fn(&str) -> Option<std::ffi::OsString>,
) -> HashMap<String, ResolvedPeer> {
    let project_root = config.project_root();
    let (local_overrides, local_override_diag) = load_local_overrides(project_root);
    let mut out = HashMap::new();

    if let Some(diag) = local_override_diag {
        // Attach parse error to a synthetic sentinel so `govctl check` and `refs` edits
        // always surface a malformed `.govctl/local.toml`.
        out.insert(
            String::new(),
            ResolvedPeer {
                #[cfg(test)]
                source: PeerSource::Unresolved,
                primary: None,
                snapshot: None,
                missing_policy: MissingPolicy::Ignore,
                config_diagnostics: vec![diag],
            },
        );
    }

    // Group aliases by their normalized GOVCTL_PROJECT_<ALIAS> env var to detect ambiguity
    // (e.g. both `foo-bar` and `foo_bar` map to `GOVCTL_PROJECT_FOO_BAR`).
    let mut aliases_by_env: HashMap<String, Vec<&String>> = HashMap::new();
    for alias in config.projects.keys() {
        aliases_by_env
            .entry(env_var_name(alias))
            .or_default()
            .push(alias);
    }

    let config_loc = config.config_location();
    for (alias, decl) in &config.projects {
        let var_name = env_var_name(alias);
        // Preserve exact path bytes (including intentional trailing spaces); only treat empty as unset.
        let raw_env = env_lookup(&var_name).filter(|v| !v.is_empty());
        let matching_aliases = aliases_by_env
            .get(&var_name)
            .map(Vec::as_slice)
            .unwrap_or(&[]);
        let (env_val, ambiguous_env_diag) = if raw_env.is_some() && matching_aliases.len() > 1 {
            let names = matching_aliases
                .iter()
                .map(|a| a.as_str())
                .collect::<Vec<_>>()
                .join(", ");
            (
                None,
                Some(Diagnostic::new(
                    DiagnosticCode::E0501ConfigInvalid,
                    format!(
                        "Ambiguous environment override {var_name}: matches multiple declared peer aliases ({names}); use .govctl/local.toml instead"
                    ),
                    &config_loc,
                )),
            )
        } else {
            (raw_env.map(PathBuf::from), None)
        };
        let local_path = local_overrides
            .projects
            .get(alias)
            .and_then(|entry| entry.path.clone());
        let mut resolved = resolve_one_peer(config, project_root, alias, decl, env_val, local_path);
        if let Some(diag) = ambiguous_env_diag {
            resolved.config_diagnostics.push(diag);
        }
        out.insert(alias.clone(), resolved);
    }
    out
}

fn load_local_overrides(project_root: &Path) -> (LocalOverrideConfig, Option<Diagnostic>) {
    let path = project_root.join(".govctl").join("local.toml");
    if !path.exists() {
        return (LocalOverrideConfig::default(), None);
    }
    match std::fs::read_to_string(&path) {
        Ok(content) => match toml::from_str::<LocalOverrideConfig>(&content) {
            Ok(parsed) => (parsed, None),
            Err(err) => (
                LocalOverrideConfig::default(),
                Some(Diagnostic::new(
                    DiagnosticCode::E0501ConfigInvalid,
                    format!("Invalid .govctl/local.toml: {err}"),
                    path.display().to_string(),
                )),
            ),
        },
        Err(err) => (
            LocalOverrideConfig::default(),
            Some(Diagnostic::io_error(
                "read .govctl/local.toml",
                err,
                path.display().to_string(),
            )),
        ),
    }
}

fn resolve_path(project_root: &Path, path: &Path) -> PathBuf {
    if path.is_absolute() {
        path.to_path_buf()
    } else {
        project_root.join(path)
    }
}

fn resolve_one_peer(
    config: &Config,
    project_root: &Path,
    alias: &str,
    decl: &PeerProjectConfig,
    env_override: Option<PathBuf>,
    local_override: Option<PathBuf>,
) -> ResolvedPeer {
    let config_loc = config.config_location();
    let mut config_diagnostics = Vec::new();

    if !is_valid_alias(alias) {
        config_diagnostics.push(Diagnostic::new(
            DiagnosticCode::E0501ConfigInvalid,
            format!("Invalid peer project alias '{alias}': must match ^[a-z][a-z0-9_-]*$"),
            &config_loc,
        ));
    }

    let missing_policy = match decl.missing.as_deref() {
        None | Some("warn") => MissingPolicy::Warn,
        Some("error") => MissingPolicy::Error,
        Some("ignore") => MissingPolicy::Ignore,
        Some(other) => {
            config_diagnostics.push(Diagnostic::new(
                DiagnosticCode::E0501ConfigInvalid,
                format!(
                    "Invalid projects.{alias}.missing value '{other}': expected warn, error, or ignore"
                ),
                &config_loc,
            ));
            MissingPolicy::Warn
        }
    };

    if let Some(url) = decl.docs_url.as_deref()
        && !is_valid_docs_url(url)
    {
        config_diagnostics.push(Diagnostic::new(
            DiagnosticCode::E0501ConfigInvalid,
            format!(
                "Invalid projects.{alias}.docs_url '{url}': must be an absolute http:// or https:// URL"
            ),
            &config_loc,
        ));
    }

    // Load configured snapshot if present (used as fallback or for drift checks).
    let snapshot_loaded: Option<(PathBuf, PeerCatalog)> = decl.snapshot.as_ref().and_then(|snap| {
        let resolved_snap = resolve_path(project_root, snap);
        match load_catalog_from_snapshot(&resolved_snap) {
            Ok(catalog) => Some((resolved_snap, catalog)),
            Err(diag) => {
                config_diagnostics.push(diag);
                None
            }
        }
    });

    // Resolution precedence per [[RFC-0012:C-DECLARATION]]:
    // 1. GOVCTL_PROJECT_<ALIAS> env override
    // 2. .govctl/local.toml path override
    // 3. gov/config.toml path (only if existing gov root)
    // 4. gov/config.toml snapshot
    let candidate_local = env_override
        .map(|p| (resolve_path(project_root, &p), true))
        .or_else(|| local_override.map(|p| (resolve_path(project_root, &p), true)))
        .or_else(|| {
            decl.path.as_ref().and_then(|p| {
                let resolved = resolve_path(project_root, p);
                peer_gov_root(&resolved).map(|_| (resolved, false))
            })
        });

    if let Some((peer_path, explicit_override)) = candidate_local {
        if let Some(gov_root) = peer_gov_root(&peer_path) {
            match load_catalog_from_local_gov_root(&gov_root) {
                Ok(catalog) => {
                    return ResolvedPeer {
                        #[cfg(test)]
                        source: PeerSource::LocalPath(peer_path),
                        primary: Some(catalog),
                        snapshot: snapshot_loaded.map(|(_, cat)| cat),
                        missing_policy,
                        config_diagnostics,
                    };
                }
                Err(diags) => {
                    // Preserve all local load diagnostics and do not install an incomplete
                    // local catalog as authoritative; fall through to any valid snapshot so
                    // `missing` policy only fires when neither local nor snapshot is usable.
                    config_diagnostics.extend(diags);
                }
            }
        } else if explicit_override {
            config_diagnostics.push(Diagnostic::new(
                DiagnosticCode::E0501ConfigInvalid,
                format!(
                    "Peer project '{alias}' override path does not contain a gov/ directory: {}",
                    peer_path.display()
                ),
                &config_loc,
            ));
        }
    }

    if let Some((_snap_path, snap_catalog)) = snapshot_loaded {
        return ResolvedPeer {
            #[cfg(test)]
            source: PeerSource::Snapshot(_snap_path),
            primary: Some(snap_catalog),
            snapshot: None,
            missing_policy,
            config_diagnostics,
        };
    }

    ResolvedPeer {
        #[cfg(test)]
        source: PeerSource::Unresolved,
        primary: None,
        snapshot: None,
        missing_policy,
        config_diagnostics,
    }
}

/// Accept either a peer project root containing `gov/` or a direct `gov/` directory containing `config.toml`.
fn peer_gov_root(path: &Path) -> Option<PathBuf> {
    let nested = path.join(crate::config::GOV_DIR);
    if nested.is_dir() {
        return Some(nested);
    }
    if path.join(crate::config::CONFIG_FILE).is_file() {
        return Some(path.to_path_buf());
    }
    None
}

/// Read-only load of a peer project's `gov/` root (never takes a write lock or mutates peer state).
///
/// Fails with all unloadable-file diagnostics rather than returning a partial catalog.
fn load_catalog_from_local_gov_root(gov_root: &Path) -> Result<PeerCatalog, Vec<Diagnostic>> {
    let config_file = gov_root.join(crate::config::CONFIG_FILE);
    let peer_config = if config_file.is_file() {
        Config::load(Some(&config_file)).map_err(|diag| vec![diag])?
    } else {
        return Err(vec![Diagnostic::new(
            DiagnosticCode::E0501ConfigInvalid,
            format!("Peer project config not found: {}", config_file.display()),
            config_file.display().to_string(),
        )]);
    };

    let (index, guards) = crate::cmd::export::load_project_and_guards(&peer_config)?;

    let mut entries = HashMap::new();
    for rfc in &index.rfcs {
        entries.insert(
            rfc.rfc.rfc_id.clone(),
            PeerArtifactInfo {
                kind: ArtifactKind::Rfc,
                status: rfc.rfc.status.as_ref().to_string(),
                superseded_by: None,
            },
        );
        for clause in &rfc.clauses {
            entries.insert(
                format!("{}:{}", rfc.rfc.rfc_id, clause.spec.clause_id),
                PeerArtifactInfo {
                    kind: ArtifactKind::Clause,
                    status: clause.spec.status.as_ref().to_string(),
                    superseded_by: clause.spec.superseded_by.clone(),
                },
            );
        }
    }
    for adr in &index.adrs {
        entries.insert(
            adr.meta().id.clone(),
            PeerArtifactInfo {
                kind: ArtifactKind::Adr,
                status: adr.meta().status.as_ref().to_string(),
                superseded_by: adr.meta().superseded_by.clone(),
            },
        );
    }
    for item in &index.work_items {
        entries.insert(
            item.meta().id.clone(),
            PeerArtifactInfo {
                kind: ArtifactKind::Work,
                status: item.meta().status.as_ref().to_string(),
                superseded_by: None,
            },
        );
    }
    for case in &index.conformance_cases {
        entries.insert(
            case.meta().id.clone(),
            PeerArtifactInfo {
                kind: ArtifactKind::Conformance,
                status: "active".to_string(),
                superseded_by: None,
            },
        );
    }
    for guard in guards {
        entries.insert(
            guard.meta().id.clone(),
            PeerArtifactInfo {
                kind: ArtifactKind::Guard,
                status: "active".to_string(),
                superseded_by: None,
            },
        );
    }

    Ok(PeerCatalog { entries })
}

#[derive(Debug, Deserialize)]
struct ExportSnapshot {
    format_version: u32,
    artifacts: Vec<ExportSnapshotArtifact>,
}

#[derive(Debug, Deserialize)]
struct ExportSnapshotArtifact {
    id: String,
    kind: String,
    #[serde(default)]
    status: Option<String>,
    #[serde(default)]
    superseded_by: Option<String>,
}

/// Load a read-only peer catalog from an [[RFC-0011:C-EXPORT]] JSON document (`format_version == 1`).
pub(crate) fn load_catalog_from_snapshot(path: &Path) -> Result<PeerCatalog, Diagnostic> {
    let path_str = path.display().to_string();
    let content = std::fs::read_to_string(path)
        .map_err(|err| Diagnostic::io_error("read peer snapshot", err, path_str.clone()))?;
    let snapshot: ExportSnapshot = serde_json::from_str(&content).map_err(|err| {
        Diagnostic::new(
            DiagnosticCode::E0501ConfigInvalid,
            format!("Invalid peer export snapshot JSON: {err}"),
            path_str.clone(),
        )
    })?;
    if snapshot.format_version != crate::cmd::export::EXPORT_FORMAT_VERSION {
        return Err(Diagnostic::new(
            DiagnosticCode::E0501ConfigInvalid,
            format!(
                "Unsupported peer snapshot format_version {}: expected {}",
                snapshot.format_version,
                crate::cmd::export::EXPORT_FORMAT_VERSION
            ),
            path_str,
        ));
    }

    let mut entries = HashMap::new();
    for artifact in snapshot.artifacts {
        let declared_kind = match artifact.kind.as_str() {
            "rfc" => Some(ArtifactKind::Rfc),
            "clause" => Some(ArtifactKind::Clause),
            "adr" => Some(ArtifactKind::Adr),
            "work" => Some(ArtifactKind::Work),
            "guard" => Some(ArtifactKind::Guard),
            "conformance" => Some(ArtifactKind::Conformance),
            other => {
                return Err(Diagnostic::new(
                    DiagnosticCode::E0501ConfigInvalid,
                    format!(
                        "Invalid peer export snapshot: artifact '{}' has unknown kind '{}'",
                        artifact.id, other
                    ),
                    path_str,
                ));
            }
        };
        let Some(kind) = declared_kind else {
            continue;
        };
        let id_kind = if is_valid_target_id(&artifact.id) {
            ArtifactKind::from_id(&artifact.id)
        } else {
            None
        };
        if id_kind != Some(kind) {
            return Err(Diagnostic::new(
                DiagnosticCode::E0501ConfigInvalid,
                format!(
                    "Invalid peer export snapshot: artifact '{}' does not match declared kind '{}'",
                    artifact.id,
                    kind.as_str()
                ),
                path_str,
            ));
        }
        let status =
            validate_snapshot_status(kind, &artifact.id, artifact.status.as_deref(), &path_str)?;
        entries.insert(
            artifact.id,
            PeerArtifactInfo {
                kind,
                status,
                superseded_by: artifact.superseded_by,
            },
        );
    }
    Ok(PeerCatalog { entries })
}

fn validate_snapshot_status(
    kind: ArtifactKind,
    id: &str,
    status: Option<&str>,
    snapshot_path: &str,
) -> Result<String, Diagnostic> {
    let allowed: Option<&[&str]> = match kind {
        ArtifactKind::Rfc => Some(&["draft", "normative", "deprecated"]),
        ArtifactKind::Clause => Some(&["active", "deprecated", "superseded"]),
        ArtifactKind::Adr => Some(&["proposed", "accepted", "rejected", "superseded"]),
        ArtifactKind::Work => Some(&["queue", "active", "done", "cancelled"]),
        ArtifactKind::Guard | ArtifactKind::Conformance => None,
    };
    let Some(allowed) = allowed else {
        return Ok(status.unwrap_or("active").to_string());
    };
    let Some(value) = status else {
        return Err(Diagnostic::new(
            DiagnosticCode::E0501ConfigInvalid,
            format!(
                "Invalid peer export snapshot: {} '{}' is missing required lifecycle status",
                kind.as_str(),
                id
            ),
            snapshot_path,
        ));
    };
    if !allowed.contains(&value) {
        return Err(Diagnostic::new(
            DiagnosticCode::E0501ConfigInvalid,
            format!(
                "Invalid peer export snapshot: {} '{}' has invalid status '{}' (expected one of: {})",
                kind.as_str(),
                id,
                value,
                allowed.join(", ")
            ),
            snapshot_path,
        ));
    }
    Ok(value.to_string())
}

/// Collect configuration diagnostics from all resolved peers.
pub fn collect_peer_config_diagnostics(peers: &HashMap<String, ResolvedPeer>) -> Vec<Diagnostic> {
    let mut keys: Vec<&String> = peers.keys().collect();
    keys.sort();
    let mut diagnostics = Vec::new();
    for key in keys {
        if let Some(peer) = peers.get(key) {
            diagnostics.extend(peer.config_diagnostics.iter().cloned());
        }
    }
    diagnostics
}

/// Parameters for validating one cross-project reference.
pub(crate) struct CrossRefCheck<'a> {
    pub peers: &'a HashMap<String, ResolvedPeer>,
    pub owner_id: Option<&'a str>,
    pub owner_is_normative_rfc: bool,
    pub raw_ref: &'a str,
    pub diagnostic_path: &'a str,
    pub surface: crate::validate::ReferenceSurface,
    pub check_outdated: bool,
}

/// Validate a `<alias>::<artifact-id>` cross-project reference per [[RFC-0012:C-VALIDATION]].
pub(crate) fn validate_cross_ref(check: &CrossRefCheck<'_>) -> Vec<Diagnostic> {
    let Some(cross) = parse_cross_ref(check.raw_ref) else {
        return Vec::new();
    };
    let mut diagnostics = Vec::new();

    if !is_valid_alias(cross.alias) || !check.peers.contains_key(cross.alias) {
        diagnostics.push(Diagnostic::new(
            DiagnosticCode::E1701CrossProjectUndeclared,
            format!(
                "Cross-project reference '{}' names undeclared peer alias '{}' (declare [projects.{}] in gov/config.toml)",
                check.raw_ref, cross.alias, cross.alias
            ),
            check.diagnostic_path,
        ));
        return diagnostics;
    }

    let target_kind = if is_valid_target_id(cross.artifact_id) {
        ArtifactKind::from_id(cross.artifact_id)
    } else {
        None
    };
    let Some(target_kind) = target_kind else {
        diagnostics.push(Diagnostic::new(
            DiagnosticCode::E1702CrossProjectTargetInvalid,
            format!(
                "Cross-project reference '{}' has invalid artifact ID '{}'",
                check.raw_ref, cross.artifact_id
            ),
            check.diagnostic_path,
        ));
        return diagnostics;
    };

    // Enforce [[RFC-0000:C-REFERENCE-HIERARCHY]] statically even when peer is unresolved.
    if let Some(owner_id) = check.owner_id
        && let Err(diag) = crate::validate::check_ref_hierarchy_qualified(
            owner_id,
            cross.artifact_id,
            check.raw_ref,
            check.diagnostic_path,
            check.surface,
        )
    {
        diagnostics.push(diag);
        return diagnostics;
    }

    let Some(peer) = check.peers.get(cross.alias) else {
        return diagnostics;
    };

    let Some(primary) = peer.primary.as_ref() else {
        match peer.missing_policy {
            MissingPolicy::Warn => diagnostics.push(Diagnostic::new(
                DiagnosticCode::W0118CrossProjectUnresolved,
                format!(
                    "Peer project '{}' is unavailable; cannot verify '{}'",
                    cross.alias, check.raw_ref
                ),
                check.diagnostic_path,
            )),
            MissingPolicy::Error => diagnostics.push(Diagnostic::new(
                DiagnosticCode::E1704CrossProjectUnresolved,
                format!(
                    "Peer project '{}' is unavailable (missing = \"error\"); cannot verify '{}'",
                    cross.alias, check.raw_ref
                ),
                check.diagnostic_path,
            )),
            MissingPolicy::Ignore => {}
        }
        return diagnostics;
    };

    let Some(info) = primary.entries.get(cross.artifact_id) else {
        diagnostics.push(Diagnostic::new(
            DiagnosticCode::E1703CrossProjectTargetNotFound,
            format!(
                "Cross-project target '{}' not found in peer project '{}'",
                check.raw_ref, cross.alias
            ),
            check.diagnostic_path,
        ));
        if peer
            .snapshot
            .as_ref()
            .is_some_and(|snapshot| snapshot.entries.contains_key(cross.artifact_id))
        {
            diagnostics.push(Diagnostic::new(
                DiagnosticCode::W0119CrossProjectSnapshotDrift,
                format!(
                    "Cross-project reference '{}' is absent from local peer '{}' but still present in its snapshot (refresh the export snapshot)",
                    check.raw_ref, cross.alias
                ),
                check.diagnostic_path,
            ));
        }
        return diagnostics;
    };

    // Local normative RFCs must not depend on a peer draft RFC.
    if check.owner_is_normative_rfc && target_kind == ArtifactKind::Rfc && info.status == "draft" {
        diagnostics.push(Diagnostic::new(
            DiagnosticCode::E1705CrossProjectDraftDependency,
            format!(
                "Normative RFC '{}' cannot reference draft peer RFC '{}'",
                check.owner_id.unwrap_or("RFC"),
                check.raw_ref
            ),
            check.diagnostic_path,
        ));
    }

    if check.check_outdated && matches!(info.status.as_str(), "deprecated" | "superseded") {
        let msg = if let Some(ref replacement) = info.superseded_by {
            let qualified_replacement =
                if info.kind == ArtifactKind::Clause && !replacement.contains(':') {
                    let rfc_id = cross
                        .artifact_id
                        .split_once(':')
                        .map_or(cross.artifact_id, |(rfc, _)| rfc);
                    format!("{}::{rfc_id}:{replacement}", cross.alias)
                } else {
                    format!("{}::{replacement}", cross.alias)
                };
            format!(
                "Outdated cross-project reference: {} ({}, superseded by {})",
                check.raw_ref, info.status, qualified_replacement
            )
        } else {
            format!(
                "Outdated cross-project reference: {} ({})",
                check.raw_ref, info.status
            )
        };
        diagnostics.push(Diagnostic::new(
            DiagnosticCode::W0107SourceRefOutdated,
            msg,
            check.diagnostic_path,
        ));
    }

    // Local-vs-snapshot drift warning per [[RFC-0012:C-VALIDATION]].
    if let Some(snapshot) = peer.snapshot.as_ref() {
        match snapshot.entries.get(cross.artifact_id) {
            None => diagnostics.push(Diagnostic::new(
                DiagnosticCode::W0119CrossProjectSnapshotDrift,
                format!(
                    "Cross-project reference '{}' exists in local peer '{}' but is missing from its snapshot (refresh the export snapshot before CI)",
                    check.raw_ref, cross.alias
                ),
                check.diagnostic_path,
            )),
            Some(snap_info) if snap_info.status != info.status => diagnostics.push(Diagnostic::new(
                DiagnosticCode::W0119CrossProjectSnapshotDrift,
                format!(
                    "Cross-project reference '{}' has status '{}' in local peer '{}' but '{}' in snapshot (refresh the export snapshot)",
                    check.raw_ref, info.status, cross.alias, snap_info.status
                ),
                check.diagnostic_path,
            )),
            _ => {}
        }
    }

    diagnostics
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::validate::ReferenceSurface;

    #[test]
    fn syntax_and_helpers_follow_rfc_0012() {
        assert!(is_valid_alias("govctl"));
        assert!(is_valid_alias("core-api_2"));
        assert!(!is_valid_alias(""));
        assert!(!is_valid_alias("Govctl"));
        assert!(!is_valid_alias("1core"));
        assert!(!is_valid_alias("a:b"));

        assert_eq!(
            parse_cross_ref("govctl::RFC-0011:C-EXPORT"),
            Some(CrossRef {
                alias: "govctl",
                artifact_id: "RFC-0011:C-EXPORT",
            })
        );
        assert_eq!(parse_cross_ref("RFC-0011:C-EXPORT"), None);
        assert_eq!(env_var_name("govctl-core"), "GOVCTL_PROJECT_GOVCTL_CORE");
        assert!(is_valid_docs_url("https://govctl-org.github.io/govctl"));
        assert!(is_valid_docs_url("http://localhost:8000"));
        assert!(!is_valid_docs_url("ftp://example.com"));
        assert!(!is_valid_docs_url("https://"));
        assert!(!is_valid_docs_url("https://#docs"));
        assert!(!is_valid_docs_url("https://[not-ipv6]"));
        assert!(is_valid_docs_url("https://[::1]:8000/docs"));
        assert!(!is_valid_docs_url("https://example.com/has space"));
        assert!(is_valid_target_id("RFC-0001"));
        assert!(is_valid_target_id("RFC-0001:C-TEST"));
        assert!(is_valid_target_id("GUARD-CARGO-TEST"));
        assert!(!is_valid_target_id("GUARD-1"));
        assert!(!is_valid_target_id("RFC-12"));

        // Default scan pattern skips Rust nested arrays like [[u8::MAX]] while capturing
        // qualified candidates including malformed IDs and uppercase invalid aliases.
        let pat = crate::config::SourceScanConfig::default().pattern;
        let re = regex::Regex::new(&pat).ok();
        assert!(
            re.as_ref()
                .is_some_and(|r| !r.is_match("let g = [[u8::MAX]];"))
        );
        assert!(
            re.as_ref()
                .is_some_and(|r| r.is_match(&format!("[[{}::{}]]", "Peer", "RFC-0042")))
        );
        assert!(
            re.as_ref()
                .is_some_and(|r| r.is_match(&format!("[[{}::{}]]", "peer.name", "RFC-0042")))
        );
        assert!(
            re.as_ref()
                .is_some_and(|r| r.is_match(&format!("[[{}::{}]]", "peer", "RFC-12")))
        );
    }

    #[test]
    fn precedence_resolves_env_then_local_toml_then_config_path_then_snapshot()
    -> Result<(), Box<dyn std::error::Error>> {
        let tmp = tempfile::tempdir()?;
        let root = tmp.path().join("downstream");
        std::fs::create_dir_all(root.join("gov"))?;

        // Create two peer roots (env_peer has RFC-0001, local_peer has RFC-0002, cfg_peer has RFC-0003).
        for (dir, rfc_id) in [
            ("env-peer", "RFC-0001"),
            ("local-peer", "RFC-0002"),
            ("cfg-peer", "RFC-0003"),
        ] {
            let rfc_dir = tmp.path().join(dir).join("gov/rfc").join(rfc_id);
            std::fs::create_dir_all(rfc_dir.join("clauses"))?;
            std::fs::write(
                tmp.path().join(dir).join("gov/config.toml"),
                "[project]\nname = \"peer\"\n[schema]\nversion = 7\n",
            )?;
            std::fs::write(
                rfc_dir.join("rfc.toml"),
                format!(
                    "[govctl]\nid = \"{rfc_id}\"\ntitle = \"Peer\"\nversion = \"1.0.0\"\nstatus = \"normative\"\nphase = \"impl\"\nowners = [\"@test\"]\ncreated = \"2026-01-01\"\n\n[[sections]]\ntitle = \"Summary\"\nclauses = []\n\n[[changelog]]\nversion = \"1.0.0\"\ndate = \"2026-01-01\"\nnotes = \"Initial\"\n"
                ),
            )?;
        }

        // Snapshot contains RFC-0004 only.
        let snap_path = root.join("gov/external/peer.json");
        std::fs::create_dir_all(snap_path.parent().ok_or("no parent")?)?;
        std::fs::write(
            &snap_path,
            r#"{"format_version":1,"artifacts":[{"id":"RFC-0004","kind":"rfc","status":"normative"}]}"#,
        )?;

        let mut cfg = Config {
            gov_root: root.join("gov"),
            governed: true,
            ..Config::default()
        };
        cfg.projects.insert(
            "peer".to_string(),
            PeerProjectConfig {
                path: Some(tmp.path().join("cfg-peer")),
                snapshot: Some(PathBuf::from("gov/external/peer.json")),
                docs_url: Some("https://example.org/peer".to_string()),
                missing: None,
            },
        );

        // Write .govctl/local.toml pointing to local-peer.
        std::fs::create_dir_all(root.join(".govctl"))?;
        std::fs::write(
            root.join(".govctl/local.toml"),
            format!(
                "[projects.peer]\npath = \"{}\"\n",
                tmp.path()
                    .join("local-peer")
                    .display()
                    .to_string()
                    .replace('\\', "\\\\")
            ),
        )?;

        // 1. Env override wins over .govctl/local.toml, config path, and snapshot.
        let env_dir = tmp.path().join("env-peer").into_os_string();
        let peers = load_peer_catalogs_with_env(&cfg, |name| {
            (name == "GOVCTL_PROJECT_PEER").then(|| env_dir.clone())
        });
        let p = peers.get("peer").ok_or("missing peer")?;
        assert!(
            p.primary
                .as_ref()
                .ok_or("no primary")?
                .entries
                .contains_key("RFC-0001")
        );
        assert!(
            p.snapshot
                .as_ref()
                .ok_or("no snapshot")?
                .entries
                .contains_key("RFC-0004")
        );

        // 2. Without env override, .govctl/local.toml wins over config path.
        let peers = load_peer_catalogs_with_env(&cfg, |_| None);
        let p = peers.get("peer").ok_or("missing peer")?;
        assert!(
            p.primary
                .as_ref()
                .ok_or("no primary")?
                .entries
                .contains_key("RFC-0002")
        );

        // 3. Remove .govctl/local.toml -> config path wins over snapshot.
        std::fs::remove_file(root.join(".govctl/local.toml"))?;
        let peers = load_peer_catalogs_with_env(&cfg, |_| None);
        let p = peers.get("peer").ok_or("missing peer")?;
        assert!(
            p.primary
                .as_ref()
                .ok_or("no primary")?
                .entries
                .contains_key("RFC-0003")
        );

        // 4. Point config path to nonexistent dir -> falls back cleanly to snapshot.
        cfg.projects.get_mut("peer").ok_or("missing")?.path = Some(PathBuf::from("../missing-dir"));
        let peers = load_peer_catalogs_with_env(&cfg, |_| None);
        let p = peers.get("peer").ok_or("missing peer")?;
        assert!(matches!(p.source, PeerSource::Snapshot(_)));
        assert!(
            p.primary
                .as_ref()
                .ok_or("no primary")?
                .entries
                .contains_key("RFC-0004")
        );
        Ok(())
    }

    #[test]
    fn validation_enforces_declarations_hierarchy_status_missing_and_drift() {
        let mut primary = PeerCatalog::default();
        primary.entries.insert(
            "RFC-0001".to_string(),
            PeerArtifactInfo {
                kind: ArtifactKind::Rfc,
                status: "normative".to_string(),
                superseded_by: None,
            },
        );
        primary.entries.insert(
            "RFC-0002".to_string(),
            PeerArtifactInfo {
                kind: ArtifactKind::Rfc,
                status: "draft".to_string(),
                superseded_by: None,
            },
        );
        primary.entries.insert(
            "ADR-0001".to_string(),
            PeerArtifactInfo {
                kind: ArtifactKind::Adr,
                status: "superseded".to_string(),
                superseded_by: Some("ADR-0002".to_string()),
            },
        );

        let mut snapshot = PeerCatalog::default();
        snapshot.entries.insert(
            "RFC-0001".to_string(),
            PeerArtifactInfo {
                kind: ArtifactKind::Rfc,
                status: "draft".to_string(),
                superseded_by: None,
            },
        );

        let mut peers = HashMap::new();
        peers.insert(
            "core".to_string(),
            ResolvedPeer {
                source: PeerSource::LocalPath(PathBuf::from("../core")),
                primary: Some(primary),
                snapshot: Some(snapshot),
                missing_policy: MissingPolicy::Warn,
                config_diagnostics: vec![],
            },
        );
        peers.insert(
            "offline_warn".to_string(),
            ResolvedPeer {
                source: PeerSource::Unresolved,
                primary: None,
                snapshot: None,
                missing_policy: MissingPolicy::Warn,
                config_diagnostics: vec![],
            },
        );
        peers.insert(
            "offline_err".to_string(),
            ResolvedPeer {
                source: PeerSource::Unresolved,
                primary: None,
                snapshot: None,
                missing_policy: MissingPolicy::Error,
                config_diagnostics: vec![],
            },
        );
        peers.insert(
            "offline_ign".to_string(),
            ResolvedPeer {
                source: PeerSource::Unresolved,
                primary: None,
                snapshot: None,
                missing_policy: MissingPolicy::Ignore,
                config_diagnostics: vec![],
            },
        );

        let check = |owner: Option<&str>, norm_rfc: bool, raw: &str, outdated: bool| {
            validate_cross_ref(&CrossRefCheck {
                peers: &peers,
                owner_id: owner,
                owner_is_normative_rfc: norm_rfc,
                raw_ref: raw,
                diagnostic_path: "gov/test.toml",
                surface: ReferenceSurface::StructuredRef,
                check_outdated: outdated,
            })
        };

        // Undeclared alias -> E1701
        assert_eq!(
            check(Some("ADR-0001"), false, "ghost::RFC-0001", false)[0].code,
            DiagnosticCode::E1701CrossProjectUndeclared
        );
        // Invalid target ID -> E1702
        assert_eq!(
            check(Some("ADR-0001"), false, "core::NOPE-1", false)[0].code,
            DiagnosticCode::E1702CrossProjectTargetInvalid
        );
        // Hierarchy enforced even when peer is unresolved (offline_ign): RFC -> ADR fails E0112
        assert_eq!(
            check(Some("RFC-0001"), true, "offline_ign::ADR-0001", false)[0].code,
            DiagnosticCode::E0112RfcReferenceHierarchy
        );
        // Missing policy: warn -> W0118, error -> E1704, ignore -> empty
        assert_eq!(
            check(Some("ADR-0001"), false, "offline_warn::RFC-0001", false)[0].code,
            DiagnosticCode::W0118CrossProjectUnresolved
        );
        assert_eq!(
            check(Some("ADR-0001"), false, "offline_err::RFC-0001", false)[0].code,
            DiagnosticCode::E1704CrossProjectUnresolved
        );
        assert!(check(Some("ADR-0001"), false, "offline_ign::RFC-0001", false).is_empty());

        // Missing target in resolved catalog -> E1703
        assert_eq!(
            check(Some("ADR-0001"), false, "core::RFC-9999", false)[0].code,
            DiagnosticCode::E1703CrossProjectTargetNotFound
        );
        // Normative RFC referencing peer draft RFC -> E1705 (+ drift W0119 because missing from snapshot)
        let diags = check(Some("RFC-0010"), true, "core::RFC-0002", false);
        assert!(
            diags
                .iter()
                .any(|d| d.code == DiagnosticCode::E1705CrossProjectDraftDependency)
        );
        assert!(
            diags
                .iter()
                .any(|d| d.code == DiagnosticCode::W0119CrossProjectSnapshotDrift)
        );

        // Status mismatch between local path (normative) and snapshot (draft) -> W0119
        let diags = check(Some("ADR-0001"), false, "core::RFC-0001", false);
        assert_eq!(diags.len(), 1);
        assert_eq!(
            diags[0].code,
            DiagnosticCode::W0119CrossProjectSnapshotDrift
        );

        // Superseded target in reviewable artifact -> W0107 mentioning replacement
        let diags = check(Some("ADR-0001"), false, "core::ADR-0001", true);
        assert!(diags.iter().any(|d| {
            d.code == DiagnosticCode::W0107SourceRefOutdated && d.message.contains("core::ADR-0002")
        }));
    }

    #[test]
    fn config_diagnostics_flag_invalid_alias_missing_docs_url_snapshot_and_local_override()
    -> Result<(), Box<dyn std::error::Error>> {
        let tmp = tempfile::tempdir()?;
        let root = tmp.path().join("proj");
        std::fs::create_dir_all(root.join("gov/external"))?;
        std::fs::create_dir_all(root.join(".govctl"))?;
        std::fs::write(root.join(".govctl/local.toml"), "not = [valid toml")?;
        std::fs::write(
            root.join("gov/external/bad-ver.json"),
            r#"{"format_version":99,"artifacts":[]}"#,
        )?;
        std::fs::write(root.join("gov/external/bad-json.json"), "{nope")?;

        let mut cfg = Config {
            gov_root: root.join("gov"),
            governed: true,
            ..Config::default()
        };
        cfg.projects.insert(
            "BadAlias".to_string(),
            PeerProjectConfig {
                path: None,
                snapshot: Some(PathBuf::from("gov/external/bad-ver.json")),
                docs_url: Some("ftp://invalid".to_string()),
                missing: Some("explode".to_string()),
            },
        );
        cfg.projects.insert(
            "good".to_string(),
            PeerProjectConfig {
                path: None,
                snapshot: Some(PathBuf::from("gov/external/bad-json.json")),
                docs_url: None,
                missing: Some("warn".to_string()),
            },
        );

        let peers = load_peer_catalogs_with_env(&cfg, |name| {
            (name == "GOVCTL_PROJECT_GOOD").then(|| root.join("missing-peer").into_os_string())
        });
        let diags = collect_peer_config_diagnostics(&peers);
        assert!(diags.iter().any(|d| d.message.contains("local.toml")));
        assert!(
            diags
                .iter()
                .any(|d| d.message.contains("Invalid peer project alias"))
        );
        assert!(diags.iter().any(|d| d.message.contains("missing value")));
        assert!(diags.iter().any(|d| d.message.contains("docs_url")));
        assert!(
            diags
                .iter()
                .any(|d| d.message.contains("format_version 99"))
        );
        assert!(
            diags
                .iter()
                .any(|d| d.message.contains("Invalid peer export snapshot JSON"))
        );
        assert!(
            diags
                .iter()
                .any(|d| d.message.contains("does not contain a gov/ directory"))
        );

        // Missing lifecycle status on RFC in snapshot is rejected (Guard without status is allowed).
        std::fs::write(
            root.join("gov/external/missing-status.json"),
            r#"{"format_version":1,"artifacts":[{"id":"RFC-0001","kind":"rfc"}]}"#,
        )?;
        assert!(
            load_catalog_from_snapshot(&root.join("gov/external/missing-status.json")).is_err()
        );
        // Mismatched kind/id in snapshot (RFC ID declared as work) is rejected.
        std::fs::write(
            root.join("gov/external/mismatch-kind.json"),
            r#"{"format_version":1,"artifacts":[{"id":"RFC-0042","kind":"work","status":"active"}]}"#,
        )?;
        assert!(load_catalog_from_snapshot(&root.join("gov/external/mismatch-kind.json")).is_err());
        std::fs::write(
            root.join("gov/external/guard-ok.json"),
            r#"{"format_version":1,"artifacts":[{"id":"GUARD-TEST","kind":"guard"}]}"#,
        )?;
        assert!(load_catalog_from_snapshot(&root.join("gov/external/guard-ok.json")).is_ok());

        // Same-RFC clause supersession shorthand ("C-NEW") expands to "core::RFC-0042:C-NEW".
        let mut clause_cat = PeerCatalog::default();
        clause_cat.entries.insert(
            "RFC-0042:C-OLD".to_string(),
            PeerArtifactInfo {
                kind: ArtifactKind::Clause,
                status: "superseded".to_string(),
                superseded_by: Some("C-NEW".to_string()),
            },
        );
        let mut clause_peers = HashMap::new();
        clause_peers.insert(
            "core".to_string(),
            ResolvedPeer {
                source: PeerSource::LocalPath(PathBuf::from("../core")),
                primary: Some(clause_cat),
                snapshot: None,
                missing_policy: MissingPolicy::Warn,
                config_diagnostics: vec![],
            },
        );
        let clause_diags = validate_cross_ref(&CrossRefCheck {
            peers: &clause_peers,
            owner_id: Some("ADR-0001"),
            owner_is_normative_rfc: false,
            raw_ref: "core::RFC-0042:C-OLD",
            diagnostic_path: "gov/test.toml",
            surface: ReferenceSurface::StructuredRef,
            check_outdated: true,
        });
        assert!(clause_diags.iter().any(|d| {
            d.code == DiagnosticCode::W0107SourceRefOutdated
                && d.message.contains("core::RFC-0042:C-NEW")
        }));

        // Ambiguous env override matching both `foo-bar` and `foo_bar` reports E0501 and does not
        // apply even when the env var points at a genuinely loadable peer checkout.
        let valid_peer = tmp.path().join("valid-amb-peer");
        let valid_rfc_dir = valid_peer.join("gov/rfc/RFC-0077");
        std::fs::create_dir_all(valid_rfc_dir.join("clauses"))?;
        std::fs::write(
            valid_peer.join("gov/config.toml"),
            "[project]\nname = \"amb\"\n[schema]\nversion = 7\n",
        )?;
        std::fs::write(
            valid_rfc_dir.join("rfc.toml"),
            "[govctl]\nid = \"RFC-0077\"\ntitle = \"Amb\"\nversion = \"1.0.0\"\nstatus = \"normative\"\nphase = \"impl\"\nowners = [\"@test\"]\ncreated = \"2026-01-01\"\n\n[[sections]]\ntitle = \"Summary\"\nclauses = []\n\n[[changelog]]\nversion = \"1.0.0\"\ndate = \"2026-01-01\"\nnotes = \"Init\"\n",
        )?;
        let mut amb_cfg = Config {
            gov_root: root.join("gov"),
            governed: true,
            ..Config::default()
        };
        amb_cfg
            .projects
            .insert("foo-bar".to_string(), PeerProjectConfig::default());
        amb_cfg
            .projects
            .insert("foo_bar".to_string(), PeerProjectConfig::default());
        let amb_peers = load_peer_catalogs_with_env(&amb_cfg, |name| {
            (name == "GOVCTL_PROJECT_FOO_BAR").then(|| valid_peer.clone().into_os_string())
        });
        let amb_diags = collect_peer_config_diagnostics(&amb_peers);
        assert!(
            amb_diags
                .iter()
                .any(|d| d.message.contains("Ambiguous environment override"))
        );
        assert!(amb_peers["foo-bar"].primary.is_none());
        assert!(amb_peers["foo_bar"].primary.is_none());

        // Broken local checkout with valid snapshot keeps load error AND resolves from snapshot.
        let broken_peer = tmp.path().join("broken-local-peer");
        std::fs::create_dir_all(broken_peer.join("gov"))?;
        std::fs::write(broken_peer.join("gov/config.toml"), "not valid = [toml")?;
        std::fs::write(
            root.join("gov/external/fallback.json"),
            r#"{"format_version":1,"artifacts":[{"id":"RFC-0088","kind":"rfc","status":"normative"}]}"#,
        )?;
        let mut fb_cfg = Config {
            gov_root: root.join("gov"),
            governed: true,
            ..Config::default()
        };
        fb_cfg.projects.insert(
            "fb".to_string(),
            PeerProjectConfig {
                path: Some(broken_peer),
                snapshot: Some(PathBuf::from("gov/external/fallback.json")),
                docs_url: None,
                missing: Some("error".to_string()),
            },
        );
        let fb_peers = load_peer_catalogs_with_env(&fb_cfg, |_| None);
        assert!(!fb_peers["fb"].config_diagnostics.is_empty());
        assert!(
            fb_peers["fb"]
                .primary
                .as_ref()
                .is_some_and(|cat| cat.entries.contains_key("RFC-0088"))
        );

        // Malformed ID like `RFC-12` fails with E1702 even when peer is unresolved + missing = ignore.
        let mut ign_peers = HashMap::new();
        ign_peers.insert(
            "peer".to_string(),
            ResolvedPeer {
                source: PeerSource::Unresolved,
                primary: None,
                snapshot: None,
                missing_policy: MissingPolicy::Ignore,
                config_diagnostics: vec![],
            },
        );
        let malformed = validate_cross_ref(&CrossRefCheck {
            peers: &ign_peers,
            owner_id: Some("ADR-0001"),
            owner_is_normative_rfc: false,
            raw_ref: "peer::RFC-12",
            diagnostic_path: "gov/test.toml",
            surface: ReferenceSurface::BracketLink,
            check_outdated: false,
        });
        assert_eq!(
            malformed[0].code,
            DiagnosticCode::E1702CrossProjectTargetInvalid
        );

        // Reverse drift: target removed from local peer but still present in snapshot -> E1703 + W0119.
        let mut snap_only = PeerCatalog::default();
        snap_only.entries.insert(
            "RFC-0099".to_string(),
            PeerArtifactInfo {
                kind: ArtifactKind::Rfc,
                status: "normative".to_string(),
                superseded_by: None,
            },
        );
        let mut rev_peers = HashMap::new();
        rev_peers.insert(
            "peer".to_string(),
            ResolvedPeer {
                source: PeerSource::LocalPath(PathBuf::from("../peer")),
                primary: Some(PeerCatalog::default()),
                snapshot: Some(snap_only),
                missing_policy: MissingPolicy::Warn,
                config_diagnostics: vec![],
            },
        );
        let rev_diags = validate_cross_ref(&CrossRefCheck {
            peers: &rev_peers,
            owner_id: Some("ADR-0001"),
            owner_is_normative_rfc: false,
            raw_ref: "peer::RFC-0099",
            diagnostic_path: "gov/test.toml",
            surface: ReferenceSurface::StructuredRef,
            check_outdated: false,
        });
        assert!(
            rev_diags
                .iter()
                .any(|d| d.code == DiagnosticCode::E1703CrossProjectTargetNotFound)
        );
        assert!(
            rev_diags
                .iter()
                .any(|d| d.code == DiagnosticCode::W0119CrossProjectSnapshotDrift)
        );
        Ok(())
    }
}
