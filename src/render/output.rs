use crate::config::Config;
use crate::diagnostic::{Diagnostic, DiagnosticCode, DiagnosticResult};
use crate::ui;
use std::io::{self, Write};
use std::path::Path;

use super::expand_inline_refs_with_projects;

/// Write rendered markdown to file with common formatting.
///
/// Handles dry-run preview, directory creation, and consistent formatting.
/// `preview_lines` controls how many lines to show in dry-run mode.
pub(super) fn write_rendered_md(
    config: &Config,
    output_path: &std::path::Path,
    content: &str,
    dry_run: bool,
    check: bool,
    preview_lines: usize,
) -> DiagnosticResult<()> {
    let content = format!("{}\n", content.trim_end());
    let display_path = config.display_path(output_path);

    if check {
        return check_rendered_file(output_path, &content, &display_path);
    }

    if dry_run {
        ui::dry_run_preview(&display_path);
        for line in content.lines().take(preview_lines) {
            ui::preview_line(line);
        }
        ui::preview_truncated();
    } else {
        if let Some(parent) = output_path.parent() {
            std::fs::create_dir_all(parent).map_err(|err| {
                Diagnostic::io_error(
                    "create render output directory",
                    err,
                    config.display_string(parent),
                )
            })?;
        }
        let mut file = std::fs::File::create(output_path).map_err(|err| {
            Diagnostic::io_error(
                "create render output file",
                err,
                display_path.display().to_string(),
            )
        })?;
        file.write_all(content.as_bytes()).map_err(|err| {
            Diagnostic::io_error(
                "write render output file",
                err,
                display_path.display().to_string(),
            )
        })?;
        ui::rendered(&display_path);
    }

    Ok(())
}

pub(super) fn write_expanded_rendered_md(
    config: &Config,
    output_path: &Path,
    raw_markdown: &str,
    dry_run: bool,
    check: bool,
    preview_lines: usize,
) -> DiagnosticResult<()> {
    let expanded = expand_inline_refs_with_projects(
        raw_markdown,
        &config.source_scan.pattern,
        &config.projects,
    );
    write_rendered_md(
        config,
        output_path,
        &expanded,
        dry_run,
        check,
        preview_lines,
    )
}

pub(crate) fn check_rendered_file(
    output_path: &Path,
    content: &str,
    display_path: &Path,
) -> DiagnosticResult<()> {
    let location = display_path.display().to_string();
    match std::fs::read_to_string(output_path) {
        Ok(existing) if existing == content => Ok(()),
        Ok(_) => Err(Diagnostic::new(
            DiagnosticCode::E0603RenderedProjectionStale,
            format!("Rendered projection is stale: {location}"),
            location,
        )),
        Err(err) if err.kind() == io::ErrorKind::NotFound => Err(Diagnostic::new(
            DiagnosticCode::E0603RenderedProjectionStale,
            format!("Rendered projection is missing: {location}"),
            location,
        )),
        Err(err) => Err(Diagnostic::io_error(
            "read rendered projection",
            err,
            location,
        )),
    }
}
