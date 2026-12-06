//! Pending changes for `govctl apply`. [[RFC-0002:C-APPLY-COMMAND]] [[ADR-0081]]
//!
//! While a batch runs, each operation is a child govctl process started with
//! `GOVCTL_APPLY_STAGING` (a staging directory) and `GOVCTL_APPLY_ROOT` (the
//! project root). Artifact reads, listings, and writes then go through the
//! functions here: a file written by an earlier operation lives in the staging
//! directory under its project-relative path and shadows the project file, and
//! every write lands in the staging directory instead of the project. Only the
//! files the batch touches are ever copied.

use std::io;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

pub const STAGING_ENV: &str = "GOVCTL_APPLY_STAGING";
pub const ROOT_ENV: &str = "GOVCTL_APPLY_ROOT";
/// Set for the operations of `govctl apply --dry-run`.
pub const PREVIEW_ENV: &str = "GOVCTL_APPLY_PREVIEW";

struct Staging {
    dir: PathBuf,
    roots: Vec<PathBuf>,
}

fn active() -> Option<&'static Staging> {
    static STAGING: OnceLock<Option<Staging>> = OnceLock::new();
    STAGING
        .get_or_init(|| {
            let dir = PathBuf::from(std::env::var_os(STAGING_ENV)?);
            let root = PathBuf::from(std::env::var_os(ROOT_ENV)?);
            let mut roots = vec![std::path::absolute(&root).unwrap_or_else(|_| root.clone())];
            if let Ok(canonical) = std::fs::canonicalize(&root)
                && !roots.contains(&canonical)
            {
                roots.push(canonical);
            }
            Some(Staging { dir, roots })
        })
        .as_ref()
}

/// Whether this process runs inside a batch.
pub fn is_active() -> bool {
    active().is_some()
}

/// Whether this batch is a dry run, which must not change shared state.
pub fn is_preview() -> bool {
    is_active() && std::env::var_os(PREVIEW_ENV).is_some()
}

/// `path` with `.` and `..` resolved lexically, so `root/../x` cannot pass
/// for a path inside `root`.
fn normalize(path: &Path) -> PathBuf {
    let mut normalized = PathBuf::new();
    for component in path.components() {
        match component {
            std::path::Component::CurDir => {}
            std::path::Component::ParentDir => {
                normalized.pop();
            }
            other => normalized.push(other),
        }
    }
    normalized
}

/// The staging location shadowing `path`, when a batch is running and `path`
/// lies inside the project.
fn staged(path: &Path) -> Option<PathBuf> {
    let staging = active()?;
    let absolute = normalize(&std::path::absolute(path).ok()?);
    staging
        .roots
        .iter()
        .find_map(|root| absolute.strip_prefix(root).ok())
        .map(|relative| staging.dir.join(relative))
}

/// Where a write to `path` goes: its staging location inside a batch. A batch
/// may not write outside the project, because its rollback could not undo it.
pub fn write_target(path: &Path) -> io::Result<PathBuf> {
    if !is_active() {
        return Ok(path.to_path_buf());
    }
    staged(path).ok_or_else(|| {
        io::Error::new(
            io::ErrorKind::PermissionDenied,
            format!(
                "govctl apply cannot write outside the project: {}",
                path.display()
            ),
        )
    })
}

fn readable(path: &Path) -> PathBuf {
    match staged(path) {
        Some(shadow) if shadow.exists() => shadow,
        _ => path.to_path_buf(),
    }
}

pub fn read_to_string(path: &Path) -> io::Result<String> {
    std::fs::read_to_string(readable(path))
}

pub fn metadata(path: &Path) -> io::Result<std::fs::Metadata> {
    std::fs::metadata(readable(path))
}

pub fn exists(path: &Path) -> bool {
    staged(path).is_some_and(|shadow| shadow.exists()) || path.exists()
}

pub fn is_file(path: &Path) -> bool {
    staged(path).is_some_and(|shadow| shadow.is_file()) || path.is_file()
}

pub fn is_dir(path: &Path) -> bool {
    staged(path).is_some_and(|shadow| shadow.is_dir()) || path.is_dir()
}

/// The entries of `dir`, including those only an earlier operation created,
/// as paths inside the project, sorted. Fails like `read_dir` when the
/// directory exists in neither place.
pub fn read_dir_paths(dir: &Path) -> io::Result<Vec<PathBuf>> {
    let mut paths = Vec::new();
    let mut found = false;
    match std::fs::read_dir(dir) {
        Ok(entries) => {
            found = true;
            for entry in entries {
                paths.push(entry?.path());
            }
        }
        Err(err) if err.kind() == io::ErrorKind::NotFound && staged(dir).is_some() => {}
        Err(err) => return Err(err),
    }
    if let Some(shadow) = staged(dir) {
        match std::fs::read_dir(&shadow) {
            Ok(entries) => {
                found = true;
                for entry in entries {
                    let path = dir.join(entry?.file_name());
                    if !paths.contains(&path) {
                        paths.push(path);
                    }
                }
            }
            Err(err) if err.kind() == io::ErrorKind::NotFound => {}
            Err(err) => return Err(err),
        }
    }
    if !found {
        return Err(io::Error::new(
            io::ErrorKind::NotFound,
            "directory not found",
        ));
    }
    paths.sort();
    Ok(paths)
}

/// `fs::canonicalize`, also resolving a path that only an earlier operation
/// created, as the path it will have in the project.
pub fn canonicalize(path: &Path) -> io::Result<PathBuf> {
    match std::fs::canonicalize(path) {
        Err(err) if err.kind() == io::ErrorKind::NotFound => {
            let (Some(staging), Some(shadow)) = (active(), staged(path)) else {
                return Err(err);
            };
            let resolved = std::fs::canonicalize(&shadow)?;
            let dir = std::fs::canonicalize(&staging.dir)?;
            let relative = resolved.strip_prefix(&dir).map_err(|_| err)?;
            let root = std::fs::canonicalize(&staging.roots[0])?;
            Ok(root.join(relative))
        }
        result => result,
    }
}

/// Like [`read_dir_paths`], but keeps every readable entry when some entries
/// cannot be read, for scans that only need a best-effort maximum (ID
/// allocation). A missing directory yields no entries.
pub fn read_dir_paths_lossy(dir: &Path) -> Vec<PathBuf> {
    let mut paths: Vec<PathBuf> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.path())
        .collect();
    if let Some(shadow) = staged(dir) {
        for entry in std::fs::read_dir(shadow).into_iter().flatten().flatten() {
            let path = dir.join(entry.file_name());
            if !paths.contains(&path) {
                paths.push(path);
            }
        }
    }
    paths.sort();
    paths
}
