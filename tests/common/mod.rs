//! Common helpers shared across integration test binaries.

#![allow(dead_code)] // Functions used across different test binaries

mod commands;
mod fixtures;
pub mod loop_helpers;
mod snapshots;

// Each integration test binary imports a different subset of this facade.
#[allow(unused_imports)]
pub use commands::{
    command, format_command_output, run_commands, run_commands_with_env, run_dynamic_commands,
    run_normalized_commands, work_add_acceptance, work_add_dependency, work_add_field,
    work_delete_force, work_get_field, work_list_all, work_move_done, work_new, work_new_active,
    work_remove_acceptance, work_remove_dependency, work_set_field, work_show,
    work_tick_acceptance, work_tick_acceptance_done,
};
#[allow(unused_imports)]
pub use fixtures::{
    append_verification_config, first_work_id, git_ceiling_above, git_init_isolated, init_project,
    init_project_at, init_project_v1, init_project_with_date, temp_dir_with_date, today, work_id,
    write_canonical_guarded_work_item, write_guard, write_guard_with_timeout,
    write_guarded_work_item, write_minimal_rfc,
};
#[allow(unused_imports)]
pub use snapshots::{
    current_test_snapshot_name, named_snapshot_name, normalize_output, snapshot_path,
};

pub type TestResult = Result<(), Box<dyn std::error::Error>>;

#[macro_export]
macro_rules! with_test_snapshot_settings {
    ($body:block) => {{
        insta::with_settings!({
            snapshot_path => $crate::common::snapshot_path(),
            prepend_module_to_snapshot => false
        }, $body);
    }};
}

#[macro_export]
macro_rules! assert_current_test_snapshot {
    ($prefix:expr, $value:expr $(,)?) => {{
        let snapshot_name =
            $crate::common::current_test_snapshot_name($prefix, insta::_function_name!());
        $crate::with_test_snapshot_settings!({
            insta::assert_snapshot!(snapshot_name, $value);
        });
    }};
}

#[macro_export]
macro_rules! assert_normalized_command_snapshot {
    ($prefix:expr, $dir:expr, $date:expr, $commands:expr $(,)?) => {{
        let value = $crate::common::run_normalized_commands($dir, $date, $commands)?;
        $crate::assert_current_test_snapshot!($prefix, value);
    }};
}

/// `std::fs::canonicalize` as govctl reports it: without the Windows
/// extended-length `\\?\` prefix on ordinary drive paths.
pub fn canonical(path: impl AsRef<std::path::Path>) -> std::io::Result<std::path::PathBuf> {
    let path = std::fs::canonicalize(path)?;
    Ok(
        match path.to_str().and_then(|text| text.strip_prefix(r"\\?\")) {
            Some(rest) if rest.as_bytes().get(1) == Some(&b':') && rest.len() < 260 => rest.into(),
            _ => path,
        },
    )
}

/// `path` as it appears inside a TOML basic string, where `\\` is escaped.
pub fn toml_escaped(path: &std::path::Path) -> String {
    path.display().to_string().replace('\\', "\\\\")
}

/// `path` as govctl displays it: `/` as the separator on every platform.
pub fn portable(path: &std::path::Path) -> String {
    path.display().to_string().replace('\\', "/")
}

/// Whether TOML `text` records `path`, written either as a literal string
/// (backslashes kept) or as a basic string (backslashes escaped).
pub fn toml_mentions(text: &str, path: &std::path::Path) -> bool {
    text.contains(&path.display().to_string()) || text.contains(&toml_escaped(path))
}
