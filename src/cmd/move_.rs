//! Move command implementation for work items.

use crate::cmd::verify;
use crate::config::Config;
use crate::diagnostic::{Diagnostic, DiagnosticCode, DiagnosticResult, Diagnostics};
use crate::model::{ChecklistStatus, WorkItemStatus};
use crate::parse::{load_releases, load_work_item, write_work_item};
use crate::ui;
use crate::validate::is_valid_work_transition;
use crate::write::{WriteOp, today};
use std::path::Path;

/// Move work item to new status
pub fn move_item(
    config: &Config,
    file: &Path,
    status: WorkItemStatus,
    evidence: &[std::path::PathBuf],
    op: WriteOp,
) -> DiagnosticResult<Diagnostics> {
    // Find the work item file
    let work_path = if file.is_absolute() || file.exists() {
        file.to_path_buf()
    } else {
        // Try in work directory
        let in_work_dir = config.work_dir().join(file);
        if in_work_dir.exists() {
            in_work_dir
        } else {
            // Otherwise the argument must be an exact Work Item ID.
            find_work_item_by_name(config, &file.to_string_lossy())?
        }
    };

    let mut entry = load_work_item(config, &work_path)?;

    let work_id = &entry.spec.govctl.id;
    let previous_status = entry.spec.govctl.status;
    if !is_valid_work_transition(previous_status, status) {
        return Err(Diagnostic::new(
            DiagnosticCode::E0403WorkInvalidTransition,
            format!(
                "Invalid transition: {} -> {}. Valid transitions from {}: {}",
                entry.spec.govctl.status.as_ref(),
                status.as_ref(),
                entry.spec.govctl.status.as_ref(),
                valid_work_targets(previous_status)
            ),
            work_id,
        ));
    }

    if previous_status == WorkItemStatus::Done && status == WorkItemStatus::Active {
        let releases = load_releases(config)?;
        if releases
            .releases
            .iter()
            .any(|release| release.refs.iter().any(|id| id == work_id))
        {
            return Err(Diagnostic::new(
                DiagnosticCode::E0403WorkInvalidTransition,
                "Cannot reopen a Work Item referenced by a release. Released Work Items have no valid transition away from done.",
                work_id,
            ));
        }
    }

    // [[RFC-0002:C-PASS-RECORD-COMMAND]]: evidence is only valid for done,
    // and a rejected record leaves the work item unchanged.
    if !evidence.is_empty() && status != WorkItemStatus::Done {
        return Err(Diagnostic::new(
            DiagnosticCode::E0822UnsupportedOperation,
            "Pass record evidence applies only when the target status is done",
            work_id,
        ));
    }

    // Validate acceptance criteria before marking done
    if status == WorkItemStatus::Done {
        // Must have at least one acceptance criterion
        if entry.spec.content.acceptance_criteria.is_empty() {
            return Err(Diagnostic::new(
                DiagnosticCode::E0407WorkMissingCriteria,
                format!(
                    "Cannot mark as done: no acceptance criteria defined.\n\
                     Add criteria with: govctl work edit {} acceptance_criteria --add \"fixed: <criterion>\"",
                    work_id
                ),
                work_id,
            ));
        }

        // All criteria must be done or cancelled (no pending)
        let pending: Vec<_> = entry
            .spec
            .content
            .acceptance_criteria
            .iter()
            .filter(|c| c.status == ChecklistStatus::Pending)
            .map(|c| c.text.as_str())
            .collect();

        if !pending.is_empty() {
            let list = pending
                .iter()
                .map(|t| format!("  - {t}"))
                .collect::<Vec<_>>()
                .join("\n");
            return Err(Diagnostic::new(
                DiagnosticCode::E0407WorkMissingCriteria,
                format!(
                    "Cannot mark as done: {} pending acceptance criteria:\n{}",
                    pending.len(),
                    list
                ),
                work_id,
            ));
        }

        if !evidence.is_empty() {
            // [[RFC-0001:C-GATE-CONDITIONS]]: a pass record does not make an
            // unusable guard reference acceptable.
            verify::reject_unusable_guard_reference(config, &entry)?;
            let records: Vec<&Path> = evidence.iter().map(std::path::PathBuf::as_path).collect();
            super::pass_record::require_evidence(config, &entry, &records)?;
        } else if op.is_preview() {
            // [[RFC-0002:C-LIFECYCLE-VERBS]]: a dry-run reports the guard set
            // and does not execute it.
            verify::preview_work_item_guards(config, &entry)?;
        } else {
            verify::enforce_work_item_guards(config, &entry)?;
        }
    }

    entry.spec.govctl.status = status;

    // Update dates
    match (previous_status, status) {
        (WorkItemStatus::Queue, WorkItemStatus::Active) => {
            if entry.spec.govctl.started.is_none() {
                entry.spec.govctl.started = Some(today());
            }
        }
        (WorkItemStatus::Done, WorkItemStatus::Active) => {
            entry.spec.govctl.completed = None;
        }
        (_, WorkItemStatus::Done | WorkItemStatus::Cancelled) => {
            entry.spec.govctl.completed = Some(today());
        }
        _ => {}
    }

    write_work_item(
        &work_path,
        &entry.spec,
        op,
        Some(&config.display_path(&work_path)),
    )?;

    // [[RFC-0010:C-PRESENCE]]: entering active status registers this
    // workspace's presence record; leaving it removes the record. Advisory
    // coordination state only — the work item's TOML is already written and
    // the move never fails because of the registry.
    let mut warnings = vec![];
    if status == WorkItemStatus::Active {
        let mut presence = crate::registry::PresenceSession::begin(config, op.is_preview());
        presence.register(&entry.spec.govctl.id, &entry.spec.govctl.title);
        warnings.extend(presence.into_warnings());
    } else if previous_status == WorkItemStatus::Active {
        let mut presence = crate::registry::PresenceSession::begin(config, op.is_preview());
        presence.remove(&entry.spec.govctl.id);
        warnings.extend(presence.into_warnings());
    }

    if !op.is_preview() {
        let filename = work_path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| work_path.display().to_string());
        ui::moved(&filename, status.as_ref());
    }

    Ok(warnings)
}

fn valid_work_targets(status: WorkItemStatus) -> &'static str {
    match status {
        WorkItemStatus::Queue => "active, cancelled",
        WorkItemStatus::Active => "done, cancelled",
        WorkItemStatus::Done => "active when no release references the Work Item",
        WorkItemStatus::Cancelled => "none (cancelled is terminal)",
    }
}

/// Find work item by partial name or ID
/// Find a Work Item by its exact ID. [[RFC-0002:C-ARTIFACT-ARGUMENTS]]
fn find_work_item_by_name(config: &Config, name: &str) -> DiagnosticResult<std::path::PathBuf> {
    crate::artifact_catalog::load_work_item_by_id(config, name).map(|item| item.path)
}
