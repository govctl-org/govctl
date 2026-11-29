//! Loop command surface for local execution state.

mod execution;
mod output;
mod scope;
mod state;

pub use execution::run;
pub use scope::{add_work_item, remove_work_item, replan};

use crate::OutputFormat;
use crate::config::Config;
use crate::diagnostic::{DiagnosticResult, Diagnostics};
use crate::loop_planner::build_loop_plan_from_config;
use crate::loop_state::{
    LoopLifecycleState, LoopState, load_loop_state, validate_loop_id, write_loop_state_with_op,
};
use crate::model::WorkItemStatus;
use crate::write::WriteOp;
use output::{LoopListEntry, print_loop, print_loop_list, print_loop_with_plan};
use state::{
    canonical_loop_ids, ensure_loop_not_terminal, ensure_work_values, find_reusable_loop,
    generated_loop_id, loop_plan_status, loop_plan_status_from_work_items,
};

pub fn start(
    config: &Config,
    loop_id: Option<&str>,
    work: &[String],
    op: WriteOp,
) -> DiagnosticResult<Diagnostics> {
    ensure_work_values(work)?;

    if let Some(existing) = find_reusable_loop(config, loop_id, work)? {
        print_loop("Reused", &existing)?;
        return Ok(vec![]);
    }

    let loop_id = match loop_id {
        Some(loop_id) => loop_id.to_string(),
        None => generated_loop_id(config)?,
    };
    validate_loop_id(&loop_id)?;

    let plan = build_loop_plan_from_config(config, &loop_id, work)?;
    write_loop_state_with_op(config, &plan.state, op)?;
    let verb = if op.is_preview() {
        "Would start"
    } else {
        "Started"
    };
    print_loop(verb, &plan.state)?;
    Ok(vec![])
}

pub fn show(config: &Config, loop_id: &str) -> DiagnosticResult<Diagnostics> {
    let state = load_loop_state(config, loop_id)?;
    let plan_status = loop_plan_status(config, &state);
    print_loop_with_plan("Loop", &state, plan_status.as_str())?;
    Ok(vec![])
}

pub fn list(
    config: &Config,
    filter: Option<&str>,
    limit: Option<usize>,
    output: OutputFormat,
) -> DiagnosticResult<Diagnostics> {
    let mut states = load_loop_states(config)?;
    if let Some(filter) = filter {
        states.retain(|state| loop_list_filter_matches(state, filter));
    }
    if let Some(limit) = limit {
        states.truncate(limit);
    }
    let all_work_items = crate::parse::load_work_items(config).ok();
    let entries = states
        .iter()
        .map(|state| {
            let plan_status = all_work_items
                .as_deref()
                .map_or(state::LoopPlanStatus::Stale, |work_items| {
                    loop_plan_status_from_work_items(state, work_items)
                });
            LoopListEntry::from_state(state, plan_status.as_str())
        })
        .collect::<Vec<_>>();
    print_loop_list(&entries, output);
    Ok(vec![])
}

pub(crate) fn load_loop_states(config: &Config) -> DiagnosticResult<Vec<LoopState>> {
    canonical_loop_ids(config)?
        .into_iter()
        .map(|loop_id| load_loop_state(config, &loop_id))
        .collect()
}

/// Load every readable loop. A bad file is reported and does not hide the others.
pub(crate) fn load_loop_states_reporting(
    config: &Config,
) -> (Vec<LoopState>, Vec<crate::diagnostic::Diagnostic>) {
    let mut failures = Vec::new();
    let ids = match canonical_loop_ids(config) {
        Ok(ids) => ids,
        Err(diagnostic) => return (Vec::new(), vec![diagnostic]),
    };
    let mut states = Vec::new();
    for loop_id in ids {
        match load_loop_state(config, &loop_id) {
            Ok(state) => states.push(state),
            Err(diagnostic) => failures.push(diagnostic),
        }
    }
    (states, failures)
}

fn loop_list_filter_matches(state: &LoopState, filter: &str) -> bool {
    let normalized = filter.trim().to_ascii_lowercase();
    match normalized.as_str() {
        "" | "all" => true,
        "open" | "resumable" | "non-terminal" | "nonterminal" => matches!(
            state.loop_meta.state,
            LoopLifecycleState::Pending | LoopLifecycleState::Active | LoopLifecycleState::Paused
        ),
        "pending" | "active" | "paused" | "completed" | "failed" => {
            state.loop_meta.state.as_str() == normalized
        }
        _ => {
            state.loop_meta.id.contains(filter)
                || state
                    .loop_meta
                    .work
                    .iter()
                    .any(|work_id| work_id.contains(filter))
        }
    }
}

pub fn prune(config: &Config, op: crate::write::WriteOp) -> DiagnosticResult<Diagnostics> {
    let work = crate::parse::load_work_items(config)?;
    let status_by_id = work
        .iter()
        .map(|item| (item.meta().id.clone(), item.meta().status))
        .collect::<std::collections::HashMap<_, _>>();
    let mut completed = Vec::new();
    let mut failures = Vec::new();
    for mut state in load_loop_states(config)? {
        if !matches!(
            state.loop_meta.state,
            LoopLifecycleState::Pending | LoopLifecycleState::Active | LoopLifecycleState::Paused
        ) {
            continue;
        }
        if !closed_work_set(&state.loop_meta.work, &status_by_id) {
            continue;
        }
        if op.is_preview() {
            completed.push(state.loop_meta.id.clone());
            continue;
        }
        state.loop_meta.state = LoopLifecycleState::Completed;
        state.loop_meta.next_action = crate::loop_state::LoopNextAction::Complete;
        if let Err(diagnostic) = write_loop_state_with_op(config, &state, op) {
            failures.push(diagnostic);
            continue;
        }
        completed.push(state.loop_meta.id.clone());
    }
    if completed.is_empty() && failures.is_empty() {
        crate::ui::info("No loops to complete");
    } else if op.is_preview() {
        for loop_id in &completed {
            crate::ui::info(format!("Dry run: would complete loop {loop_id}"));
        }
    } else {
        for loop_id in &completed {
            crate::ui::success(format!("Completed loop {loop_id}"));
        }
    }
    Ok(failures)
}

pub(crate) fn closed_work_set(
    work: &[String],
    status_by_id: &std::collections::HashMap<String, WorkItemStatus>,
) -> bool {
    !work.is_empty()
        && work.iter().all(|id| {
            status_by_id.get(id).is_some_and(|status| {
                matches!(status, WorkItemStatus::Done | WorkItemStatus::Cancelled)
            })
        })
}

pub fn resume(config: &Config, loop_id: &str) -> DiagnosticResult<Diagnostics> {
    let state = load_loop_state(config, loop_id)?;
    ensure_loop_not_terminal(&state, "resume")?;
    print_loop("Resumed", &state)?;
    Ok(vec![])
}
