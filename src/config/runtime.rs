use super::{CONFIG_FILE, Config, GOV_DIR};
use crate::diagnostic::{Diagnostic, DiagnosticCode, DiagnosticResult};
use crate::model::ArtifactKind;
use std::path::{Path, PathBuf};

impl Config {
    /// Load config from file or use defaults
    ///
    /// All relative paths in the config are resolved relative to the project root
    /// (the parent of gov/config.toml), not the current working directory.
    pub fn load(path: Option<&Path>) -> DiagnosticResult<Self> {
        Self::load_inner(path, false)
    }

    pub fn load_for_migration(path: Option<&Path>) -> DiagnosticResult<Self> {
        Self::load_inner(path, true)
    }

    /// Discover and load the governed project containing `start`.
    ///
    /// Unlike `load(None)`, this returns `None` when no project exists. Hook
    /// adapters use this to stay silent in unmanaged working directories.
    pub(crate) fn discover_from(start: &Path) -> DiagnosticResult<Option<Self>> {
        let Some(config_path) = Self::find_config_from(start.to_path_buf())? else {
            return Ok(None);
        };
        Self::load(Some(&config_path)).map(Some)
    }

    /// Find the nearest governed project root without loading its config.
    ///
    /// Existing governance state still identifies the project when its config
    /// is missing or invalid, which keeps recovery hooks scoped correctly.
    pub(crate) fn governed_root_from(start: &Path) -> DiagnosticResult<Option<PathBuf>> {
        let mut current = if start.is_absolute() {
            start.to_path_buf()
        } else {
            std::env::current_dir()
                .map_err(|err| Diagnostic::io_error("resolve current directory", err, "."))?
                .join(start)
        };
        loop {
            let gov_root = current.join(GOV_DIR);
            if path_entry_exists(&gov_root.join(CONFIG_FILE))?
                || contains_governance_state(&gov_root)?
            {
                return Ok(Some(current));
            }
            if !current.pop() {
                return Ok(None);
            }
        }
    }

    fn load_inner(path: Option<&Path>, allow_outdated_schema: bool) -> DiagnosticResult<Self> {
        let config_path = if let Some(path) = path {
            let path = PathBuf::from(path);
            if !path_entry_exists(&path)? {
                return Err(explicit_config_not_found_diagnostic(&path));
            }
            path
        } else {
            Self::find_config()?.unwrap_or_else(|| project_config_path(Path::new("")))
        };

        if path_entry_exists(&config_path)? {
            let content = std::fs::read_to_string(&config_path).map_err(|err| {
                Diagnostic::io_error("read config", err, config_path.display().to_string())
            })?;
            let raw: toml::Value = toml::from_str(&content).map_err(|err| {
                Diagnostic::new(
                    DiagnosticCode::E0501ConfigInvalid,
                    format!("Failed to parse config: {err}"),
                    config_path.display().to_string(),
                )
            })?;
            let schema_version = raw
                .get("schema")
                .and_then(toml::Value::as_table)
                .and_then(|schema| schema.get("version"))
                .and_then(toml::Value::as_integer)
                .and_then(|version| u32::try_from(version).ok())
                .ok_or_else(|| {
                    Diagnostic::new(
                        DiagnosticCode::E0501ConfigInvalid,
                        "Missing or invalid required config field: schema.version",
                        config_path.display().to_string(),
                    )
                })?;
            crate::cmd::migrate::validate_supported_schema_version(
                schema_version,
                config_path.display().to_string(),
            )?;
            // [[RFC-0002:C-COMPATIBILITY-BOUNDARY]]: from version 4, an outdated
            // project must migrate before normal commands load it.
            if (crate::cmd::migrate::CONFORMANCE_SCHEMA_VERSION
                ..crate::cmd::migrate::REQUIRED_SCHEMA_VERSION)
                .contains(&schema_version)
                && !allow_outdated_schema
            {
                return Err(Diagnostic::new(
                    DiagnosticCode::E0505MigrationRequired,
                    format!(
                        "Schema version {schema_version} is outdated. Run `govctl migrate` to upgrade to schema version {}.",
                        crate::cmd::migrate::CURRENT_SCHEMA_VERSION
                    ),
                    config_path.display().to_string(),
                ));
            }
            let agent_dir_explicit = raw
                .get("paths")
                .and_then(toml::Value::as_table)
                .is_some_and(|paths| paths.contains_key("agent_dir"));
            let mut config: Config = raw.try_into().map_err(|err| {
                Diagnostic::new(
                    DiagnosticCode::E0501ConfigInvalid,
                    format!("Failed to parse config: {err}"),
                    config_path.display().to_string(),
                )
            })?;
            config.agent_dir_explicit = agent_dir_explicit;
            config.governed = true;
            if schema_version >= 5 && config.source_scan.legacy_exclude.is_some() {
                return Err(Diagnostic::new(
                    DiagnosticCode::E0501ConfigInvalid,
                    format!(
                        "Unsupported config field for schema version {schema_version}: source_scan.exclude"
                    ),
                    config_path.display().to_string(),
                ));
            }

            resolve_project_paths(&mut config, &config_path);

            Ok(config)
        } else {
            let mut config = Config::default();
            resolve_project_paths(&mut config, &config_path);
            Ok(config)
        }
    }

    pub fn for_init(force: bool) -> DiagnosticResult<Self> {
        let project_root = std::env::current_dir()
            .map_err(|err| Diagnostic::io_error("resolve current directory", err, "."))?;
        let config_path = project_config_path(&project_root);
        if path_entry_exists(&config_path)? {
            return Self::load(Some(&config_path));
        }
        if !force && contains_governance_state(&project_root.join(GOV_DIR))? {
            return Err(missing_config_diagnostic(&config_path));
        }
        let mut config = Self::default();
        resolve_project_paths(&mut config, &config_path);
        Ok(config)
    }

    /// Find a config file by walking up the directory tree.
    fn find_config() -> DiagnosticResult<Option<PathBuf>> {
        let current = std::env::current_dir()
            .map_err(|err| Diagnostic::io_error("resolve current directory", err, "."))?;
        Self::find_config_from(current)
    }

    fn find_config_from(current: PathBuf) -> DiagnosticResult<Option<PathBuf>> {
        let Some(project_root) = Self::governed_root_from(&current)? else {
            return Ok(None);
        };
        let config_path = project_config_path(&project_root);
        if path_entry_exists(&config_path)? {
            Ok(Some(config_path))
        } else {
            Err(missing_config_diagnostic(&config_path))
        }
    }

    /// Project root directory, derived as the parent of `gov/`.
    pub fn project_root(&self) -> &Path {
        self.gov_root
            .parent()
            .filter(|path| !path.as_os_str().is_empty())
            .unwrap_or_else(|| Path::new("."))
    }

    /// The directory that stores artifacts of `kind`.
    pub fn artifact_dir(&self, kind: ArtifactKind) -> PathBuf {
        self.gov_root.join(kind.dir_name())
    }

    pub fn rfc_dir(&self) -> PathBuf {
        self.artifact_dir(ArtifactKind::Rfc)
    }

    pub fn rfc_artifact_dir(&self, rfc_id: &str) -> PathBuf {
        self.rfc_dir().join(rfc_id)
    }

    pub fn rfc_source_path(&self, rfc_id: &str, extension: &str) -> PathBuf {
        self.rfc_artifact_dir(rfc_id)
            .join(format!("rfc.{extension}"))
    }

    pub fn clause_dir(&self, rfc_id: &str) -> PathBuf {
        self.rfc_artifact_dir(rfc_id).join("clauses")
    }

    pub fn clause_source_path(&self, rfc_id: &str, clause_name: &str, extension: &str) -> PathBuf {
        self.clause_dir(rfc_id)
            .join(format!("{clause_name}.{extension}"))
    }

    pub fn adr_dir(&self) -> PathBuf {
        self.artifact_dir(ArtifactKind::Adr)
    }

    pub fn work_dir(&self) -> PathBuf {
        self.artifact_dir(ArtifactKind::Work)
    }

    pub fn schema_dir(&self) -> PathBuf {
        self.gov_root.join("schema")
    }

    pub fn guard_dir(&self) -> PathBuf {
        self.artifact_dir(ArtifactKind::Guard)
    }

    pub fn conformance_dir(&self) -> PathBuf {
        self.artifact_dir(ArtifactKind::Conformance)
    }

    pub fn templates_dir(&self) -> PathBuf {
        self.gov_root.join("templates")
    }

    pub fn rfc_output(&self) -> PathBuf {
        self.paths.docs_output.join("rfc")
    }

    pub fn adr_output(&self) -> PathBuf {
        self.paths.docs_output.join("adr")
    }

    pub fn work_output(&self) -> PathBuf {
        self.paths.docs_output.join("work")
    }

    pub fn releases_path(&self) -> PathBuf {
        self.gov_root.join("releases.toml")
    }

    /// The project configuration file, `gov/config.toml`.
    pub fn config_path(&self) -> PathBuf {
        self.gov_root.join(CONFIG_FILE)
    }

    /// [`Self::config_path`] as shown in diagnostics.
    pub fn config_location(&self) -> String {
        self.display_string(&self.config_path())
    }

    /// [`Self::display_path`] as text, for diagnostic locations and messages.
    pub fn display_string(&self, path: &Path) -> String {
        self.display_path(path).display().to_string()
    }

    /// Path for user-facing display: relative to project root when under it.
    /// Uses `/` as the separator on every platform.
    pub fn display_path(&self, path: &Path) -> PathBuf {
        let shown = path
            .strip_prefix(self.project_root())
            .map(PathBuf::from)
            .unwrap_or_else(|_| path.to_path_buf());
        crate::fs_path::portable(&shown)
    }
}

/// `gov/config.toml` under `project_root`.
fn project_config_path(project_root: &Path) -> PathBuf {
    project_root.join(GOV_DIR).join(CONFIG_FILE)
}

fn missing_config_diagnostic(config_path: &Path) -> Diagnostic {
    Diagnostic::new(
        DiagnosticCode::E0505MigrationRequired,
        format!(
            "{} is missing for an existing governance project. Restore the project configuration before using govctl.",
            crate::fs_path::portable(&project_config_path(Path::new(""))).display()
        ),
        config_path.display().to_string(),
    )
}

fn explicit_config_not_found_diagnostic(config_path: &Path) -> Diagnostic {
    Diagnostic::new(
        DiagnosticCode::E0502PathNotFound,
        format!("Configuration file not found: {}", config_path.display()),
        config_path.display().to_string(),
    )
}

fn contains_governance_state(gov_root: &Path) -> DiagnosticResult<bool> {
    if path_entry_exists(&gov_root.join("releases.toml"))? {
        return Ok(true);
    }

    let mut pending = Vec::new();
    for name in [
        "rfc",
        "adr",
        "work",
        "guard",
        "conformance",
        "schema",
        "templates",
    ] {
        let path = gov_root.join(name);
        match std::fs::symlink_metadata(&path) {
            Ok(metadata) if metadata.file_type().is_symlink() => return Ok(true),
            Ok(metadata) if metadata.is_dir() => pending.push(path),
            Ok(_) => return Ok(true),
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => {}
            Err(err) => {
                return Err(Diagnostic::io_error(
                    "inspect governance path",
                    err,
                    path.display().to_string(),
                ));
            }
        }
    }
    while let Some(dir) = pending.pop() {
        let entries = std::fs::read_dir(&dir).map_err(|err| {
            Diagnostic::io_error(
                "inspect governance artifact directory",
                err,
                dir.display().to_string(),
            )
        })?;
        for entry in entries {
            let entry = entry.map_err(|err| {
                Diagnostic::io_error(
                    "inspect governance artifact directory entry",
                    err,
                    dir.display().to_string(),
                )
            })?;
            let file_type = entry.file_type().map_err(|err| {
                Diagnostic::io_error(
                    "inspect governance artifact type",
                    err,
                    entry.path().display().to_string(),
                )
            })?;
            if file_type.is_symlink() {
                return Ok(true);
            } else if file_type.is_dir() {
                pending.push(entry.path());
            } else if entry
                .path()
                .extension()
                .is_some_and(|extension| extension == "toml" || extension == "json")
            {
                return Ok(true);
            }
        }
    }
    Ok(false)
}

fn path_entry_exists(path: &Path) -> DiagnosticResult<bool> {
    match std::fs::symlink_metadata(path) {
        Ok(_) => Ok(true),
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => Ok(false),
        Err(err) => Err(Diagnostic::io_error(
            "inspect path",
            err,
            path.display().to_string(),
        )),
    }
}

fn resolve_project_paths(config: &mut Config, config_path: &Path) {
    let Some(project_root) = config_path.parent().and_then(|path| path.parent()) else {
        return;
    };
    config.gov_root = project_root.join(GOV_DIR);
    if config.paths.docs_output.is_relative() {
        config.paths.docs_output = project_root.join(&config.paths.docs_output);
    }
    if config.paths.agent_dir.is_relative() {
        config.paths.agent_dir = project_root.join(&config.paths.agent_dir);
    }
}
