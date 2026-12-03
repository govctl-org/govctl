//! Workspace detection for multi-workspace coordination.
//!
//! Implements the primary-workspace determination of
//! [[RFC-0010:C-COMMAND-SCOPE]] and the detection degradation rules of
//! [[RFC-0010:C-REGISTRY]]: no version control is silently single-checkout,
//! while present-but-unreadable metadata, an unidentifiable current
//! workspace, or an unresolvable primary name degrades toward caution with a
//! warning.

use crate::config::Config;
use std::path::{Path, PathBuf};

/// Version-control workspace context of a directory.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WorkspaceContext {
    /// No version control: multiple workspaces cannot exist, so coordination
    /// is inapplicable and callers proceed silently.
    NoVcs,
    /// The directory belongs to the clone's primary workspace.
    Primary,
    /// The directory belongs to a secondary workspace; `primary` identifies
    /// the primary workspace.
    Secondary { primary: PrimaryWorkspace },
    /// Version control is present but the primary workspace cannot be
    /// determined; callers warn and proceed.
    Undeterminable(Undeterminable),
}

/// How a refusal identifies the primary workspace.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PrimaryWorkspace {
    /// The primary workspace root.
    Root(PathBuf),
    /// A jj primary workspace whose root jj has not recorded; its name
    /// still identifies it — [[RFC-0010:C-COMMAND-SCOPE]].
    JjName(String),
}

impl std::fmt::Display for PrimaryWorkspace {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Root(root) => write!(f, "{}", root.display()),
            Self::JjName(name) => write!(f, "jj workspace `{name}` (root path not recorded)"),
        }
    }
}

/// Why the primary workspace cannot be determined.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Undeterminable {
    /// VCS metadata is present but the tool is missing, fails, or reports
    /// an unusable layout.
    VcsUnavailable { tool: &'static str },
    /// A bare repository or separate git directory has no main working tree.
    NoGitMainWorktree,
    /// jj reports no usable root for the current workspace and its
    /// working-copy commit does not single it out.
    JjCurrentWorkspaceUnidentified,
    /// No jj workspace has the primary name.
    JjPrimaryNameUnknown { name: String, configured: bool },
}

impl Undeterminable {
    /// The condition that prevented determining the primary workspace.
    pub fn reason(&self) -> String {
        match self {
            Self::VcsUnavailable { tool } => {
                format!("{tool} metadata is present but `{tool}` could not report the workspace layout")
            }
            Self::NoGitMainWorktree => {
                "the git repository is bare or uses a separate git directory, so it has no main working tree".to_string()
            }
            Self::JjCurrentWorkspaceUnidentified => {
                "jj reports no usable root path for the current workspace, and its working-copy commit does not single it out".to_string()
            }
            Self::JjPrimaryNameUnknown { name, configured: true } => {
                format!("the configured primary workspace `{name}` is not a jj workspace of this repository")
            }
            Self::JjPrimaryNameUnknown { name, configured: false } => {
                format!("no jj workspace is named `{name}`, the default primary")
            }
        }
    }

    /// An action that addresses the condition.
    pub fn hint(&self) -> String {
        match self {
            Self::VcsUnavailable { tool } => {
                format!("make sure `{tool}` is installed and works in this directory")
            }
            Self::NoGitMainWorktree => {
                "run trunk-scoped commands from a clone with a main working tree".to_string()
            }
            Self::JjCurrentWorkspaceUnidentified => {
                "if another workspace has the same working-copy commit, give this one its own, for example with `jj new`".to_string()
            }
            Self::JjPrimaryNameUnknown { .. } => {
                "set workspace.primary in gov/config.toml to a name listed by `jj workspace list`".to_string()
            }
        }
    }
}

/// Determine the workspace context of `dir`.
///
/// When both VCS markers are present, the innermost (owning) marker wins:
/// a `.jj` directory in the current tree means jj governs this checkout, and
/// colocated jj+git repos share one store, so jj-first is safe there. Plain
/// git trees keep git detection, which defines the main working tree as the
/// primary workspace. jj workspaces are peers, so the primary is the
/// workspace named by `[workspace] primary` in `gov/config.toml`, or jj's
/// initial `default` workspace when no primary is configured.
pub fn detect(dir: &Path, config: &Config) -> WorkspaceContext {
    if owning_vcs(dir) == Some(VcsKind::Jj) {
        return jj_context(dir, config);
    }
    if let Some(context) = git_context(dir) {
        return context;
    }
    jj_context(dir, config)
}

/// Version-control family hosting a clone's shared storage.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VcsKind {
    Git,
    Jj,
}

/// Shared VCS storage of the clone containing `dir`.
///
/// Implements [[RFC-0010:C-REGISTRY]]: `storage` is the rendezvous point
/// every workspace of the clone observes (the git common dir or the jj repo
/// dir), and `repo_root` is the current workspace root, used to derive the
/// registry namespace from the repo-relative governed root so every
/// workspace of one governed project shares one registry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SharedStorage {
    pub kind: VcsKind,
    /// Directory shared by every workspace of the clone.
    pub storage: PathBuf,
    /// Canonical root of the workspace `dir` belongs to.
    pub repo_root: PathBuf,
}

/// Outcome of locating the clone's shared VCS storage.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StorageLookup {
    /// No version control: coordination is inapplicable, callers stay silent.
    NoVcs,
    /// Shared storage located.
    Found(SharedStorage),
    /// Version control is present but shared storage cannot be determined;
    /// callers degrade toward caution with a warning.
    Unavailable,
}

/// Locate the VCS shared storage of the clone containing `dir`.
pub fn shared_storage(dir: &Path) -> StorageLookup {
    // The owning (innermost) VCS marker wins, so a jj workspace nested in an
    // enclosing git tree is not misdetected as git — [[RFC-0010:C-REGISTRY]].
    if owning_vcs(dir) == Some(VcsKind::Jj) {
        return jj_shared_storage(dir);
    }
    if let Some(lookup) = git_shared_storage(dir) {
        return lookup;
    }
    jj_shared_storage(dir)
}

/// The VCS owning `dir`: the nearest ancestor marker wins, with jj preferred
/// when `.jj` and `.git` share a directory (a colocated repo shares one
/// store). Unreadable markers count as present, failing toward caution.
fn owning_vcs(dir: &Path) -> Option<VcsKind> {
    let mut current = Some(dir);
    while let Some(path) = current {
        if entry_present(&path.join(".jj")) {
            return Some(VcsKind::Jj);
        }
        if entry_present(&path.join(".git")) {
            return Some(VcsKind::Git);
        }
        current = path.parent();
    }
    None
}

fn git_shared_storage(dir: &Path) -> Option<StorageLookup> {
    let output = std::process::Command::new("git")
        .args(["rev-parse", "--git-common-dir", "--show-toplevel"])
        .current_dir(dir)
        .output();
    let output = match output {
        Ok(output) if output.status.success() => output,
        // git missing, failed, or unconvinced while `.git` metadata exists:
        // fail toward caution rather than taking the silent no-VCS path.
        _ if has_ancestor_entry(dir, ".git") => return Some(StorageLookup::Unavailable),
        _ => return None,
    };
    let stdout = String::from_utf8_lossy(&output.stdout);
    let mut lines = stdout.lines();
    let (Some(common_dir), Some(repo_root)) = (lines.next(), lines.next()) else {
        return Some(StorageLookup::Unavailable);
    };
    let (Some(common_dir), Some(repo_root)) = (
        resolve_reported(dir, common_dir),
        resolve_reported(dir, repo_root),
    ) else {
        return Some(StorageLookup::Unavailable);
    };
    Some(StorageLookup::Found(SharedStorage {
        kind: VcsKind::Git,
        storage: common_dir,
        repo_root,
    }))
}

fn jj_shared_storage(dir: &Path) -> StorageLookup {
    let output = std::process::Command::new("jj")
        .args(["--ignore-working-copy", "root"])
        .current_dir(dir)
        .output();
    let root = match output {
        Ok(output) if output.status.success() => {
            let reported = String::from_utf8_lossy(&output.stdout);
            let Some(root) = resolve_reported(dir, reported.trim()) else {
                return StorageLookup::Unavailable;
            };
            root
        }
        // jj unavailable or unconvinced while `.jj` metadata exists: degrade.
        _ if has_ancestor_entry(dir, ".jj") => return StorageLookup::Unavailable,
        _ => return StorageLookup::NoVcs,
    };
    let store = root.join(".jj").join("repo");
    if store.is_dir() {
        return StorageLookup::Found(SharedStorage {
            kind: VcsKind::Jj,
            storage: store,
            repo_root: root,
        });
    }
    // A secondary jj workspace records `.jj/repo` as a text file pointing at
    // the shared repo store; the path is relative to the workspace's `.jj`
    // directory. Follow it so every workspace of the clone shares storage.
    if store.is_file()
        && let Ok(pointer) = std::fs::read_to_string(&store)
    {
        let pointer = Path::new(pointer.trim());
        let target = if pointer.is_absolute() {
            pointer.to_path_buf()
        } else {
            root.join(".jj").join(pointer)
        };
        if let Ok(store) = crate::fs_path::canonicalize(&target)
            && store.is_dir()
        {
            return StorageLookup::Found(SharedStorage {
                kind: VcsKind::Jj,
                storage: store,
                repo_root: root,
            });
        }
    }
    StorageLookup::Unavailable
}

fn git_context(dir: &Path) -> Option<WorkspaceContext> {
    let output = std::process::Command::new("git")
        .args([
            "rev-parse",
            "--git-dir",
            "--git-common-dir",
            "--is-bare-repository",
        ])
        .current_dir(dir)
        .output();
    let output = match output {
        Ok(output) if output.status.success() => output,
        // git missing, failed, or unconvinced while `.git` metadata exists:
        // fail toward caution rather than taking the silent no-VCS path.
        _ if has_ancestor_entry(dir, ".git") => return Some(git_unavailable()),
        _ => return None,
    };
    let stdout = String::from_utf8_lossy(&output.stdout);
    let mut lines = stdout.lines();
    let (Some(git_dir), Some(common_dir), Some(is_bare)) =
        (lines.next(), lines.next(), lines.next())
    else {
        return Some(git_unavailable());
    };
    if is_bare.trim() == "true" {
        // A bare repository has no working tree, so no main working tree can
        // be named; resolve toward caution — [[RFC-0010:C-COMMAND-SCOPE]].
        return Some(WorkspaceContext::Undeterminable(
            Undeterminable::NoGitMainWorktree,
        ));
    }
    let (Some(git_dir), Some(common_dir)) = (
        resolve_reported(dir, git_dir),
        resolve_reported(dir, common_dir),
    ) else {
        return Some(git_unavailable());
    };
    if git_dir == common_dir {
        // Main working tree: the repository metadata lives in this tree.
        Some(WorkspaceContext::Primary)
    } else {
        // Linked worktree: the common dir is the main tree's `.git`. Bare
        // and separate-git-dir layouts fail this verification, resolving
        // toward caution instead of naming a bogus primary workspace.
        match common_dir.parent() {
            Some(primary)
                if crate::fs_path::canonicalize(primary.join(".git")).ok()
                    == Some(common_dir.clone()) =>
            {
                Some(WorkspaceContext::Secondary {
                    primary: PrimaryWorkspace::Root(primary.to_path_buf()),
                })
            }
            _ => Some(WorkspaceContext::Undeterminable(
                Undeterminable::NoGitMainWorktree,
            )),
        }
    }
}

fn jj_context(dir: &Path, config: &Config) -> WorkspaceContext {
    let output = std::process::Command::new("jj")
        .args(["--ignore-working-copy", "root"])
        .current_dir(dir)
        .output();
    let root = match output {
        Ok(output) if output.status.success() => {
            let reported = String::from_utf8_lossy(&output.stdout);
            let Some(root) = resolve_reported(dir, reported.trim()) else {
                return jj_unavailable();
            };
            root
        }
        // jj unavailable or unconvinced while `.jj` metadata exists: degrade.
        _ if has_ancestor_entry(dir, ".jj") => return jj_unavailable(),
        _ => return WorkspaceContext::NoVcs,
    };
    match jj_workspaces(dir) {
        Some(workspaces) => classify_jj(config, &root, &workspaces),
        // The repo answered `jj root` but not `jj workspace list`: detection
        // is degraded, so resolve toward caution.
        None => jj_unavailable(),
    }
}

fn git_unavailable() -> WorkspaceContext {
    WorkspaceContext::Undeterminable(Undeterminable::VcsUnavailable { tool: "git" })
}

fn jj_unavailable() -> WorkspaceContext {
    WorkspaceContext::Undeterminable(Undeterminable::VcsUnavailable { tool: "jj" })
}

/// One entry of `jj workspace list`.
#[derive(Debug, Clone, PartialEq, Eq)]
struct JjWorkspace {
    name: String,
    /// Canonical root, or `None` when jj has no usable root for it:
    /// workspaces created before jj 0.38 never recorded one, and a recorded
    /// root goes stale when its checkout is moved or deleted.
    root: Option<PathBuf>,
    /// Whether this workspace's working-copy commit is the invoking
    /// workspace's working-copy commit. More than one workspace can match
    /// when several have the same commit checked out.
    at_current_commit: bool,
}

/// Workspaces reported by `jj workspace list`. A template with tab
/// separators keeps parsing exact even for names or roots containing spaces.
fn jj_workspaces(dir: &Path) -> Option<Vec<JjWorkspace>> {
    let output = std::process::Command::new("jj")
        .args([
            "--ignore-working-copy",
            "workspace",
            "list",
            "-T",
            r#"name ++ "\t" ++ if(target.current_working_copy(), "1", "0") ++ "\t" ++ root ++ "\n""#,
        ])
        .current_dir(dir)
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let stdout = String::from_utf8_lossy(&output.stdout);
    stdout.lines().map(parse_jj_workspace).collect()
}

fn parse_jj_workspace(line: &str) -> Option<JjWorkspace> {
    let (name, rest) = line.split_once('\t')?;
    let (current, root) = rest.split_once('\t')?;
    Some(JjWorkspace {
        name: name.to_string(),
        root: crate::fs_path::canonicalize(root).ok(),
        at_current_commit: current == "1",
    })
}

/// Classify the jj workspace rooted at `current_root`: the primary is the
/// configured workspace name, or jj's initial `default` workspace when
/// unconfigured — [[RFC-0010:C-COMMAND-SCOPE]].
///
/// The current workspace is found by its root among the workspaces at the
/// invoking working-copy commit. When no root matches, a single workspace at
/// that commit identifies it instead; anything more ambiguous resolves
/// toward caution.
fn classify_jj(
    config: &Config,
    current_root: &Path,
    workspaces: &[JjWorkspace],
) -> WorkspaceContext {
    let Some(current) = current_jj_workspace(current_root, workspaces) else {
        return WorkspaceContext::Undeterminable(Undeterminable::JjCurrentWorkspaceUnidentified);
    };
    let configured = config.workspace.primary.is_some();
    let primary_name = config.workspace.primary.as_deref().unwrap_or("default");
    if current.name == primary_name {
        return WorkspaceContext::Primary;
    }
    match workspaces.iter().find(|ws| ws.name == primary_name) {
        // The primary is determined by name; a refusal names it when jj has
        // no usable root for it.
        Some(primary) => WorkspaceContext::Secondary {
            primary: match &primary.root {
                Some(root) => PrimaryWorkspace::Root(root.clone()),
                None => PrimaryWorkspace::JjName(primary.name.clone()),
            },
        },
        None => WorkspaceContext::Undeterminable(Undeterminable::JjPrimaryNameUnknown {
            name: primary_name.to_string(),
            configured,
        }),
    }
}

fn current_jj_workspace<'a>(
    current_root: &Path,
    workspaces: &'a [JjWorkspace],
) -> Option<&'a JjWorkspace> {
    // The invoking workspace is always at the invoking commit, so a root
    // match elsewhere is a stale root that another checkout now occupies.
    if let Some(ws) = workspaces
        .iter()
        .find(|ws| ws.at_current_commit && ws.root.as_deref() == Some(current_root))
    {
        return Some(ws);
    }
    let mut candidates = workspaces.iter().filter(|ws| ws.at_current_commit);
    match (candidates.next(), candidates.next()) {
        (Some(ws), None) => Some(ws),
        _ => None,
    }
}

/// Canonicalize a VCS-reported path, resolving it against `dir` when relative.
fn resolve_reported(dir: &Path, reported: &str) -> Option<PathBuf> {
    let path = Path::new(reported);
    let path = if path.is_absolute() {
        path.to_path_buf()
    } else {
        dir.join(path)
    };
    crate::fs_path::canonicalize(path).ok()
}

/// Whether `dir` or any ancestor contains an entry named `name`. Unreadable
/// entries count as present: undeterminable presence resolves toward caution.
fn has_ancestor_entry(dir: &Path, name: &str) -> bool {
    let mut current = Some(dir);
    while let Some(path) = current {
        if entry_present(&path.join(name)) {
            return true;
        }
        current = path.parent();
    }
    false
}

/// Whether `path` exists in any form. Unreadable entries count as present:
/// undeterminable presence resolves toward caution.
fn entry_present(path: &Path) -> bool {
    match std::fs::symlink_metadata(path) {
        Ok(_) => true,
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => false,
        Err(_) => true,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    type TestResult = Result<(), Box<dyn std::error::Error>>;

    fn tool_available(tool: &str) -> bool {
        std::process::Command::new(tool)
            .arg("--version")
            .output()
            .is_ok_and(|output| output.status.success())
    }

    fn run(dir: &Path, tool: &str, args: &[&str]) -> TestResult {
        let output = std::process::Command::new(tool)
            .args(args)
            .current_dir(dir)
            .output()?;
        assert!(
            output.status.success(),
            "{tool} {args:?} failed: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        Ok(())
    }

    #[test]
    fn no_vcs_directory_is_silent_single_checkout() -> TestResult {
        let temp = tempfile::TempDir::new()?;
        assert_eq!(
            detect(temp.path(), &Config::default()),
            WorkspaceContext::NoVcs
        );
        assert_eq!(shared_storage(temp.path()), StorageLookup::NoVcs);
        Ok(())
    }

    #[test]
    fn git_main_worktree_is_primary() -> TestResult {
        if !tool_available("git") {
            return Ok(());
        }
        let temp = tempfile::TempDir::new()?;
        run(temp.path(), "git", &["init"])?;
        assert_eq!(
            detect(temp.path(), &Config::default()),
            WorkspaceContext::Primary
        );
        assert_eq!(
            shared_storage(temp.path()),
            StorageLookup::Found(SharedStorage {
                kind: VcsKind::Git,
                storage: crate::fs_path::canonicalize(temp.path().join(".git"))?,
                repo_root: crate::fs_path::canonicalize(temp.path())?,
            })
        );
        Ok(())
    }

    #[test]
    fn git_linked_worktree_is_secondary() -> TestResult {
        if !tool_available("git") {
            return Ok(());
        }
        let temp = tempfile::TempDir::new()?;
        let main = temp.path().join("main");
        std::fs::create_dir(&main)?;
        run(&main, "git", &["init"])?;
        run(&main, "git", &["config", "user.email", "test@example.com"])?;
        run(&main, "git", &["config", "user.name", "Test"])?;
        run(&main, "git", &["commit", "--allow-empty", "-m", "init"])?;
        let secondary = temp.path().join("secondary");
        run(
            &main,
            "git",
            &[
                "worktree",
                "add",
                secondary.to_str().ok_or("non-UTF-8 path")?,
                "-b",
                "secondary",
            ],
        )?;
        let expected_primary = crate::fs_path::canonicalize(&main)?;
        assert_eq!(
            detect(&secondary, &Config::default()),
            WorkspaceContext::Secondary {
                primary: PrimaryWorkspace::Root(expected_primary)
            }
        );

        // Both workspaces resolve to the same shared storage, each with its
        // own workspace root.
        let common = crate::fs_path::canonicalize(main.join(".git"))?;
        assert_eq!(
            shared_storage(&secondary),
            StorageLookup::Found(SharedStorage {
                kind: VcsKind::Git,
                storage: common.clone(),
                repo_root: crate::fs_path::canonicalize(&secondary)?,
            })
        );
        assert_eq!(
            shared_storage(&main),
            StorageLookup::Found(SharedStorage {
                kind: VcsKind::Git,
                storage: common,
                repo_root: crate::fs_path::canonicalize(&main)?,
            })
        );
        Ok(())
    }

    #[test]
    fn jj_default_workspace_is_primary_without_configuration() -> TestResult {
        if !tool_available("jj") {
            return Ok(());
        }
        let temp = tempfile::TempDir::new()?;
        run(
            temp.path(),
            "jj",
            &["--config", "git.colocate=false", "git", "init"],
        )?;
        // Unconfigured jj repos fall back to the initial `default` workspace —
        // [[RFC-0010:C-COMMAND-SCOPE]].
        assert_eq!(
            detect(temp.path(), &Config::default()),
            WorkspaceContext::Primary
        );
        Ok(())
    }

    #[test]
    fn jj_added_workspace_is_secondary_to_default_without_configuration() -> TestResult {
        if !tool_available("jj") {
            return Ok(());
        }
        let temp = tempfile::TempDir::new()?;
        let main = temp.path().join("main");
        std::fs::create_dir(&main)?;
        init_jj_repo(&main)?;
        let secondary = temp.path().join("secondary");
        run(
            &main,
            "jj",
            &[
                "workspace",
                "add",
                secondary.to_str().ok_or("non-UTF-8 path")?,
            ],
        )?;
        assert_eq!(
            detect(&secondary, &Config::default()),
            WorkspaceContext::Secondary {
                primary: PrimaryWorkspace::Root(crate::fs_path::canonicalize(&main)?)
            }
        );
        assert_eq!(detect(&main, &Config::default()), WorkspaceContext::Primary);
        Ok(())
    }

    #[test]
    fn jj_configured_primary_name_classifies_workspaces() -> TestResult {
        if !tool_available("jj") {
            return Ok(());
        }
        let temp = tempfile::TempDir::new()?;
        let main = temp.path().join("main");
        std::fs::create_dir(&main)?;
        init_jj_repo(&main)?;
        let other = temp.path().join("other");
        run(
            &main,
            "jj",
            &[
                "workspace",
                "add",
                "--name",
                "other",
                other.to_str().ok_or("non-UTF-8 path")?,
            ],
        )?;

        let mut config = Config::default();
        config.workspace.primary = Some("other".to_string());
        assert_eq!(detect(&other, &config), WorkspaceContext::Primary);
        assert_eq!(
            detect(&main, &config),
            WorkspaceContext::Secondary {
                primary: PrimaryWorkspace::Root(crate::fs_path::canonicalize(&other)?)
            }
        );

        // A configured name unknown to the repo cannot be determined.
        config.workspace.primary = Some("nonexistent".to_string());
        assert_eq!(
            detect(&main, &config),
            WorkspaceContext::Undeterminable(Undeterminable::JjPrimaryNameUnknown {
                name: "nonexistent".to_string(),
                configured: true,
            })
        );
        Ok(())
    }

    fn jj_ws(name: &str, root: Option<&str>, at_current_commit: bool) -> JjWorkspace {
        JjWorkspace {
            name: name.to_string(),
            root: root.map(PathBuf::from),
            at_current_commit,
        }
    }

    #[test]
    fn jj_unrecorded_root_is_identified_by_current_commit() -> TestResult {
        let config = Config::default();
        let here = Path::new("/repo/main");
        // Workspaces created before jj 0.38 have no recorded root.
        let only_default = [jj_ws("default", None, true)];
        assert_eq!(
            classify_jj(&config, here, &only_default),
            WorkspaceContext::Primary
        );

        let secondary_unrecorded = [
            jj_ws("default", Some("/repo/main"), false),
            jj_ws("second", None, true),
        ];
        assert_eq!(
            classify_jj(&config, Path::new("/repo/second"), &secondary_unrecorded),
            WorkspaceContext::Secondary {
                primary: PrimaryWorkspace::Root(PathBuf::from("/repo/main"))
            }
        );
        Ok(())
    }

    #[test]
    fn undeterminable_hint_suggests_configuration_only_for_an_unknown_primary_name() -> TestResult {
        let causes = [
            Undeterminable::VcsUnavailable { tool: "git" },
            Undeterminable::VcsUnavailable { tool: "jj" },
            Undeterminable::NoGitMainWorktree,
            Undeterminable::JjCurrentWorkspaceUnidentified,
            Undeterminable::JjPrimaryNameUnknown {
                name: "main".to_string(),
                configured: true,
            },
            Undeterminable::JjPrimaryNameUnknown {
                name: "default".to_string(),
                configured: false,
            },
        ];
        for cause in &causes {
            let suggests_config = cause.hint().contains("workspace.primary");
            let name_unknown = matches!(cause, Undeterminable::JjPrimaryNameUnknown { .. });
            assert_eq!(suggests_config, name_unknown, "{cause:?}: {}", cause.hint());
        }
        Ok(())
    }

    #[test]
    fn jj_stale_root_of_another_workspace_does_not_identify_the_current_one() -> TestResult {
        let config = Config::default();
        // `default` recorded /repo/here before moving away; the invoking
        // checkout at /repo/here is `second`.
        let workspaces = [
            jj_ws("default", Some("/repo/here"), false),
            jj_ws("second", None, true),
        ];
        assert!(matches!(
            classify_jj(&config, Path::new("/repo/here"), &workspaces),
            WorkspaceContext::Secondary { .. }
        ));
        Ok(())
    }

    #[test]
    fn jj_primary_is_determined_by_name_not_by_recorded_root() -> TestResult {
        let config = Config::default();
        let here = Path::new("/repo/second");
        // Two workspaces at the invoking commit cannot be told apart.
        let ambiguous = [jj_ws("default", None, true), jj_ws("second", None, true)];
        assert_eq!(
            classify_jj(&config, here, &ambiguous),
            WorkspaceContext::Undeterminable(Undeterminable::JjCurrentWorkspaceUnidentified)
        );
        // A secondary is refused even when the primary's root is unrecorded:
        // the name still determines the primary — [[RFC-0010:C-COMMAND-SCOPE]].
        let primary_unrecorded = [jj_ws("default", None, false), jj_ws("second", None, true)];
        assert_eq!(
            classify_jj(&config, here, &primary_unrecorded),
            WorkspaceContext::Secondary {
                primary: PrimaryWorkspace::JjName("default".to_string())
            }
        );
        // Without configuration, a repo lacking `default` has no primary.
        let no_default = [jj_ws("second", Some("/repo/second"), true)];
        assert_eq!(
            classify_jj(&config, here, &no_default),
            WorkspaceContext::Undeterminable(Undeterminable::JjPrimaryNameUnknown {
                name: "default".to_string(),
                configured: false,
            })
        );
        Ok(())
    }

    #[test]
    fn jj_workspaces_without_recorded_roots_classify_by_name() -> TestResult {
        if !tool_available("jj") {
            return Ok(());
        }
        let temp = tempfile::TempDir::new()?;
        let main = temp.path().join("main");
        std::fs::create_dir(&main)?;
        init_jj_repo(&main)?;
        let secondary = temp.path().join("secondary");
        run(
            &main,
            "jj",
            &[
                "workspace",
                "add",
                secondary.to_str().ok_or("non-UTF-8 path")?,
            ],
        )?;
        // Emulate workspaces created before jj 0.38, which recorded no roots.
        let index = main.join(".jj/repo/workspace_store/index");
        if !index.exists() {
            return Ok(());
        }
        std::fs::write(&index, b"")?;

        assert_eq!(detect(&main, &Config::default()), WorkspaceContext::Primary);
        assert_eq!(
            detect(&secondary, &Config::default()),
            WorkspaceContext::Secondary {
                primary: PrimaryWorkspace::JjName("default".to_string())
            }
        );
        Ok(())
    }

    /// Initialize a non-colocated jj repo with a described initial change.
    fn init_jj_repo(dir: &Path) -> TestResult {
        run(
            dir,
            "jj",
            &["--config", "git.colocate=false", "git", "init"],
        )?;
        run(dir, "jj", &["describe", "-m", "init"])?;
        Ok(())
    }

    #[test]
    fn jj_secondary_workspace_shares_storage_through_repo_pointer() -> TestResult {
        if !tool_available("jj") {
            return Ok(());
        }
        let temp = tempfile::TempDir::new()?;
        let main = temp.path().join("main");
        std::fs::create_dir(&main)?;
        init_jj_repo(&main)?;
        let secondary = temp.path().join("secondary");
        run(
            &main,
            "jj",
            &[
                "workspace",
                "add",
                secondary.to_str().ok_or("non-UTF-8 path")?,
            ],
        )?;
        // The secondary records `.jj/repo` as a pointer file, not a directory.
        assert!(secondary.join(".jj/repo").is_file());

        let store = crate::fs_path::canonicalize(main.join(".jj/repo"))?;
        assert_eq!(
            shared_storage(&secondary),
            StorageLookup::Found(SharedStorage {
                kind: VcsKind::Jj,
                storage: store.clone(),
                repo_root: crate::fs_path::canonicalize(&secondary)?,
            })
        );
        assert_eq!(
            shared_storage(&main),
            StorageLookup::Found(SharedStorage {
                kind: VcsKind::Jj,
                storage: store,
                repo_root: crate::fs_path::canonicalize(&main)?,
            })
        );
        Ok(())
    }

    #[test]
    fn jj_workspace_nested_in_git_tree_is_not_git_primary() -> TestResult {
        if !tool_available("git") || !tool_available("jj") {
            return Ok(());
        }
        let temp = tempfile::TempDir::new()?;
        run(temp.path(), "git", &["init"])?;
        let inner = temp.path().join("inner");
        std::fs::create_dir(&inner)?;
        init_jj_repo(&inner)?;

        // The innermost `.jj` marker owns the checkout; the enclosing git
        // tree must not mask it as a git primary workspace. The inner repo's
        // initial `default` workspace is its primary.
        assert_eq!(
            detect(&inner, &Config::default()),
            WorkspaceContext::Primary
        );
        assert_eq!(
            shared_storage(&inner),
            StorageLookup::Found(SharedStorage {
                kind: VcsKind::Jj,
                storage: crate::fs_path::canonicalize(inner.join(".jj/repo"))?,
                repo_root: crate::fs_path::canonicalize(&inner)?,
            })
        );
        Ok(())
    }

    #[test]
    fn colocated_jj_git_repo_is_jj_governed() -> TestResult {
        if !tool_available("jj") {
            return Ok(());
        }
        let temp = tempfile::TempDir::new()?;
        run(temp.path(), "jj", &["git", "init"])?;
        assert!(temp.path().join(".jj").exists() && temp.path().join(".git").exists());
        // Colocated repos share one store, so jj-first detection applies;
        // the unconfigured repo's initial `default` workspace is primary.
        assert_eq!(
            detect(temp.path(), &Config::default()),
            WorkspaceContext::Primary
        );
        match shared_storage(temp.path()) {
            StorageLookup::Found(storage) => assert_eq!(storage.kind, VcsKind::Jj),
            other => return Err(format!("expected jj shared storage, got {other:?}").into()),
        }
        Ok(())
    }

    #[test]
    fn bare_repo_and_its_worktree_are_undeterminable() -> TestResult {
        if !tool_available("git") {
            return Ok(());
        }
        let temp = tempfile::TempDir::new()?;
        let main = temp.path().join("main");
        std::fs::create_dir(&main)?;
        run(&main, "git", &["init"])?;
        run(&main, "git", &["config", "user.email", "test@example.com"])?;
        run(&main, "git", &["config", "user.name", "Test"])?;
        run(&main, "git", &["commit", "--allow-empty", "-m", "init"])?;
        let bare = temp.path().join("bare.git");
        run(
            temp.path(),
            "git",
            &[
                "clone",
                "--bare",
                "main",
                bare.to_str().ok_or("non-UTF-8 path")?,
            ],
        )?;
        let worktree = temp.path().join("wt");
        run(
            &bare,
            "git",
            &[
                "worktree",
                "add",
                worktree.to_str().ok_or("non-UTF-8 path")?,
            ],
        )?;

        // The bare repo has no working tree, and its worktree's primary
        // cannot be named: both resolve toward caution instead of naming a
        // bogus primary path — [[RFC-0010:C-COMMAND-SCOPE]].
        assert_eq!(
            detect(&bare, &Config::default()),
            WorkspaceContext::Undeterminable(Undeterminable::NoGitMainWorktree)
        );
        assert_eq!(
            detect(&worktree, &Config::default()),
            WorkspaceContext::Undeterminable(Undeterminable::NoGitMainWorktree)
        );
        Ok(())
    }
}
