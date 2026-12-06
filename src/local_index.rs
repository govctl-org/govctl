use crate::config::Config;
use crate::diagnostic::{Diagnostic, DiagnosticCode, DiagnosticResult};
use rusqlite::Connection;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

const BUSY_TIMEOUT: Duration = Duration::from_secs(5);

pub(crate) fn database_path(config: &Config) -> PathBuf {
    config.project_root().join(".govctl").join("index.db")
}

pub(crate) fn open_database(
    config: &Config,
    action: &'static str,
) -> DiagnosticResult<(Connection, PathBuf)> {
    let path = database_path(config);
    if !config.governed {
        return Err(Diagnostic::new(
            DiagnosticCode::E0502PathNotFound,
            format!(
                "No govctl project found in the current directory or its parents; refusing to create local state at {}. Run 'govctl init' to initialize one.",
                path.display()
            ),
            path.display().to_string(),
        ));
    }
    let parent = path.parent().ok_or_else(|| {
        Diagnostic::new(
            DiagnosticCode::E0901IoError,
            "Local index database path has no parent directory",
            path.display().to_string(),
        )
    })?;
    fs::create_dir_all(parent).map_err(|error| {
        Diagnostic::io_error(
            "create local index directory",
            error,
            parent.display().to_string(),
        )
    })?;
    let connection =
        Connection::open(&path).map_err(|error| sqlite_diagnostic(action, error, &path))?;
    connection
        .busy_timeout(BUSY_TIMEOUT)
        .map_err(|error| sqlite_diagnostic("configure local index lock wait", error, &path))?;
    connection
        .execute_batch("PRAGMA journal_mode = WAL;")
        .map_err(|error| sqlite_diagnostic("configure local index database", error, &path))?;
    Ok((connection, path))
}

pub(crate) fn sqlite_diagnostic(
    action: &'static str,
    error: rusqlite::Error,
    path: &Path,
) -> Diagnostic {
    Diagnostic::new(
        DiagnosticCode::E0903UnexpectedError,
        format!("{action}: {error}"),
        path.display().to_string(),
    )
}
