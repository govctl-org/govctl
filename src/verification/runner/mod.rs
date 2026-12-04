use crate::config::Config;
use crate::diagnostic::{Diagnostic, DiagnosticCode};
use crate::model::GuardEntry;
use regex::RegexBuilder;
use std::process::{Command, ExitStatus};
use std::time::{Duration, Instant};

mod capture;
mod process_group;

use capture::GuardOutputCapture;
use process_group::{
    configure_guard_process_group, guard_process_group, terminate_guard_process,
    terminate_guard_process_group,
};

/// The interpreter for guard commands. [[RFC-0000:C-GUARD-DEF]]
#[cfg(not(windows))]
fn guard_shell() -> Option<std::path::PathBuf> {
    Some(std::path::PathBuf::from("/bin/bash"))
}

/// The first `bash.exe` on `PATH` outside the Windows system directory.
/// Windows resolves a bare `bash` to `System32\bash.exe`, the WSL launcher,
/// before searching `PATH`, so the search is done here.
/// [[RFC-0000:C-GUARD-DEF]]
#[cfg(windows)]
fn guard_shell() -> Option<std::path::PathBuf> {
    let system_root =
        std::env::var_os("SystemRoot").and_then(|root| std::fs::canonicalize(root).ok());
    let path = std::env::var_os("PATH")?;
    std::env::split_paths(&path)
        .filter_map(|dir| absolute_path_entry(&dir))
        .map(|dir| dir.join("bash.exe"))
        .filter(|candidate| candidate.is_file())
        .find(|candidate| {
            let resolved = std::fs::canonicalize(candidate).unwrap_or_else(|_| candidate.clone());
            // Component-wise, so `C:\WindowsTools` is not inside `C:\Windows`.
            system_root
                .as_deref()
                .is_none_or(|root| !resolved.starts_with(root))
        })
}

/// A `PATH` entry as an absolute directory, so the interpreter path handed
/// to the spawn is absolute and Windows does not search its system directory
/// first. Relative entries, including drive-relative ones such as `D:tools`,
/// resolve against the current directory; an empty entry means that
/// directory.
#[cfg(windows)]
fn absolute_path_entry(dir: &std::path::Path) -> Option<std::path::PathBuf> {
    if dir.as_os_str().is_empty() {
        std::env::current_dir().ok()
    } else {
        std::path::absolute(dir).ok()
    }
}

#[cfg(all(test, windows))]
mod absolute_path_entry_tests {
    use super::absolute_path_entry;
    use std::path::Path;

    #[test]
    fn relative_and_drive_relative_entries_become_absolute() {
        for entry in [r"tools", r".\tools", r"D:tools", ""] {
            let resolved = absolute_path_entry(Path::new(entry));
            assert!(
                resolved.as_deref().is_some_and(Path::is_absolute),
                "{entry:?} -> {resolved:?}"
            );
        }
    }
}

const NEEDS_BASH: &str = "Guard commands run with `bash -c`; on Windows install Git for Windows (Git Bash) or put another bash.exe on PATH.";

/// The diagnostic for a guard whose interpreter could not be started; it
/// always says that guards need `bash`. [[RFC-0000:C-GUARD-DEF]]
fn spawn_error(id: &str, path: &std::path::Path, err: &std::io::Error) -> Diagnostic {
    Diagnostic::new(
        DiagnosticCode::E1004GuardCheckFailed,
        format!("Failed to start verification guard '{id}': {err}. {NEEDS_BASH}"),
        path.display().to_string(),
    )
}

#[cfg(test)]
mod spawn_error_tests {
    use super::spawn_error;
    use std::io;
    use std::path::Path;

    #[test]
    fn every_spawn_failure_says_guards_need_bash() {
        let missing = spawn_error(
            "GUARD-X",
            Path::new("gov/guard/GUARD-X.toml"),
            &io::Error::from(io::ErrorKind::NotFound),
        );
        assert!(
            missing
                .message
                .contains("Guard commands run with `bash -c`"),
            "{}",
            missing.message
        );
        let denied = spawn_error(
            "GUARD-X",
            Path::new("gov/guard/GUARD-X.toml"),
            &io::Error::from(io::ErrorKind::PermissionDenied),
        );
        assert!(denied.message.contains("bash -c"), "{}", denied.message);
        assert!(
            denied.message.contains("permission denied"),
            "{}",
            denied.message
        );
    }
}

pub const DEFAULT_GUARD_TIMEOUT_SECS: u64 = 300;

#[derive(Debug, Clone)]
pub struct GuardRunResult {
    pub id: String,
    pub passed: bool,
    pub timed_out: bool,
    pub primary_shell_running_at_timeout: Option<bool>,
    pub output: String,
}

pub fn run_guard(config: &Config, guard: &GuardEntry) -> Result<GuardRunResult, Diagnostic> {
    // [[RFC-0002:C-APPLY-COMMAND]]: no operation in a batch runs a guard.
    if crate::staging::is_active() {
        return Err(Diagnostic::new(
            DiagnosticCode::E1004GuardCheckFailed,
            format!(
                "Verification guard '{}' cannot run inside govctl apply; close the Work Item with a pass record (evidence) or outside the batch",
                guard.meta().id
            ),
            guard.path.display().to_string(),
        ));
    }
    let project_root = config
        .gov_root
        .parent()
        .map(std::path::Path::to_path_buf)
        .unwrap_or_else(|| config.gov_root.clone());
    let timeout = if guard.spec.check.timeout_secs == 0 {
        DEFAULT_GUARD_TIMEOUT_SECS
    } else {
        guard.spec.check.timeout_secs
    };

    let mut stdout_capture = GuardOutputCapture::new(guard, "stdout")?;
    let mut stderr_capture = GuardOutputCapture::new(guard, "stderr")?;

    // Non-login shell: inherit the caller's environment unchanged instead of
    // re-sourcing profile files [[RFC-0000:C-GUARD-DEF]], [[ADR-0064]].
    // [[RFC-0000:C-GUARD-DEF]]: bash on every platform; on Windows the one on PATH.
    let Some(shell) = guard_shell() else {
        return Err(Diagnostic::new(
            DiagnosticCode::E1004GuardCheckFailed,
            format!(
                "Failed to start verification guard '{}': no bash found. {NEEDS_BASH}",
                guard.meta().id
            ),
            config.display_string(&guard.path),
        ));
    };
    let mut command = Command::new(&shell);
    command
        .args(["-c", &guard.spec.check.command])
        .current_dir(project_root)
        .stdout(stdout_capture.stdio(guard, "stdout")?)
        .stderr(stderr_capture.stdio(guard, "stderr")?);
    configure_guard_process_group(&mut command);

    let mut child = command
        .spawn()
        .map_err(|err| spawn_error(&guard.meta().id, &guard.path, &err))?;
    let child_id = child.id();
    let process_group = guard_process_group(child_id);

    let deadline = Duration::from_secs(timeout);
    let started = Instant::now();
    let mut timed_out = false;
    let mut primary_shell_running_at_timeout = None;
    let status: ExitStatus;

    loop {
        match child.try_wait() {
            Ok(Some(exit_status)) => {
                status = exit_status;
                terminate_guard_process_group(process_group);
                break;
            }
            Ok(None) if started.elapsed() < deadline => {
                std::thread::sleep(Duration::from_millis(50))
            }
            Ok(None) => {
                timed_out = true;
                primary_shell_running_at_timeout = Some(true);
                terminate_guard_process(&mut child, process_group);
                status = child.wait().map_err(|err| {
                    Diagnostic::new(
                        DiagnosticCode::E1004GuardCheckFailed,
                        format!(
                            "Failed while waiting on timed-out verification guard '{}': {}",
                            guard.meta().id,
                            err
                        ),
                        guard.path.display().to_string(),
                    )
                })?;
                break;
            }
            Err(err) => {
                return Err(Diagnostic::new(
                    DiagnosticCode::E1004GuardCheckFailed,
                    format!(
                        "Failed while waiting on verification guard '{}': {}",
                        guard.meta().id,
                        err
                    ),
                    guard.path.display().to_string(),
                ));
            }
        }
    }

    let stdout = stdout_capture.read(guard, "stdout")?;
    let stderr = stderr_capture.read(guard, "stderr")?;
    let combined_output = format!(
        "{}{}",
        String::from_utf8_lossy(&stdout),
        String::from_utf8_lossy(&stderr)
    );

    let pattern_matched = match &guard.spec.check.pattern {
        Some(pattern) => RegexBuilder::new(pattern)
            .case_insensitive(true)
            .build()
            .map_err(|err| {
                Diagnostic::new(
                    DiagnosticCode::E1001GuardSchemaInvalid,
                    format!(
                        "Invalid regex pattern for guard '{}': {}",
                        guard.meta().id,
                        err
                    ),
                    guard.path.display().to_string(),
                )
            })?
            .is_match(&combined_output),
        None => true,
    };

    Ok(GuardRunResult {
        id: guard.meta().id.clone(),
        passed: !timed_out && status.success() && pattern_matched,
        timed_out,
        primary_shell_running_at_timeout,
        output: combined_output,
    })
}
