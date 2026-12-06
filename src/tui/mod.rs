//! TUI module for interactive dashboard.
//!
//! This module provides a read-only terminal UI for browsing governed
//! artifacts, search results, loops, and diagnostics.

mod app;
mod dag;
mod data;
mod event;
mod ui;

use crate::config::Config;
use crate::diagnostic::{Diagnostic, DiagnosticCode, DiagnosticLevel, DiagnosticResult};
use crate::load::load_project_with_warnings;
use crossterm::{
    event::{DisableMouseCapture, EnableMouseCapture},
    execute,
    terminal::{EnterAlternateScreen, LeaveAlternateScreen, disable_raw_mode, enable_raw_mode},
};
use ratatui::prelude::*;

pub use app::App;

fn terminal_error(action: &str, err: impl std::fmt::Display) -> Diagnostic {
    Diagnostic::io_error(action, err, "tui")
}

fn project_load_error(diags: Vec<Diagnostic>, gov_root: &std::path::Path) -> Diagnostic {
    let first = diags.first().cloned();
    diags
        .into_iter()
        .find(|d| d.level == DiagnosticLevel::Error)
        .or(first)
        .unwrap_or_else(|| {
            Diagnostic::new(
                DiagnosticCode::E0501ConfigInvalid,
                "Failed to load project",
                gov_root.display().to_string(),
            )
        })
}

/// Run the TUI application
pub fn run(config: &Config) -> DiagnosticResult<()> {
    // Load project data
    let index =
        // [[RFC-0002:C-ARTIFACT-LOADING]]: the TUI opens on the files that load;
        // its diagnostics view names every unloadable file.
        load_project_with_warnings(config)
            .map_err(|diags| project_load_error(diags, &config.gov_root))?
            .index;

    // Setup terminal
    enable_raw_mode().map_err(|err| terminal_error("enable raw mode", err))?;
    let mut stdout = std::io::stdout();
    if let Err(err) = execute!(stdout, EnterAlternateScreen, EnableMouseCapture) {
        let _ = execute!(stdout, LeaveAlternateScreen, DisableMouseCapture);
        let _ = disable_raw_mode();
        return Err(terminal_error("enter alternate screen", err));
    }
    let backend = CrosstermBackend::new(stdout);
    let mut terminal = match Terminal::new(backend) {
        Ok(terminal) => terminal,
        Err(err) => {
            let _ = disable_raw_mode();
            let _ = execute!(std::io::stdout(), LeaveAlternateScreen, DisableMouseCapture);
            return Err(terminal_error("initialize terminal", err));
        }
    };

    // Create app state immediately with fast supplement; run full check
    // diagnostics asynchronously so startup does not block.
    let mut app = App::with_project_fast(config.clone(), index);
    let diagnostics_rx = data::spawn_diagnostics_loader(config.clone());

    // Run event loop
    let result = event::run_event_loop(&mut terminal, &mut app, Some(diagnostics_rx));

    // Restore terminal regardless of event loop outcome; retain first cleanup error.
    let mut restore_error: Option<Diagnostic> = None;
    if let Err(err) = disable_raw_mode() {
        restore_error.get_or_insert_with(|| terminal_error("disable raw mode", err));
    }
    if let Err(err) = execute!(
        terminal.backend_mut(),
        LeaveAlternateScreen,
        DisableMouseCapture
    ) {
        restore_error.get_or_insert_with(|| terminal_error("leave alternate screen", err));
    }
    if let Err(err) = terminal.show_cursor() {
        restore_error.get_or_insert_with(|| terminal_error("show cursor", err));
    }

    match (result, restore_error) {
        (Err(loop_err), _) => Err(loop_err),
        (Ok(()), Some(err)) => Err(err),
        (Ok(()), None) => Ok(()),
    }
}

#[cfg(test)]
mod tests;
