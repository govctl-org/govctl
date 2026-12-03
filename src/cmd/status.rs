//! Status command implementation.

use crate::config::Config;
use crate::diagnostic::{Diagnostic, DiagnosticResult, Diagnostics};
use crate::load::load_project_with_warnings;
use crate::model::{AdrStatus, ClauseStatus, RfcPhase, RfcStatus, WorkItemEntry, WorkItemStatus};
use crate::parse::{load_guards_with_warnings, load_releases};
use crate::registry::RegistryLocation;
use crate::status_counts::{StatusCounts, count_by, count_for, total_count};
use crate::theme::status_semantic;
use crate::ui::stdout_supports_color;
use owo_colors::OwoColorize;
use std::hash::Hash;
use std::path::Path;

struct StatusPrinter {
    colors: bool,
}

struct StatusRow<K> {
    label: &'static str,
    key: K,
}

impl<K> StatusRow<K> {
    fn new(label: &'static str, key: K) -> Self {
        Self { label, key }
    }
}

struct StatusSection<'a, K> {
    title: &'static str,
    counts: &'a StatusCounts<K>,
    rows: &'a [StatusRow<K>],
    total: usize,
}

impl StatusPrinter {
    fn new() -> Self {
        Self {
            colors: stdout_supports_color(),
        }
    }

    fn title(&self) {
        if self.colors {
            println!("{}", "govctl status".bold());
        } else {
            println!("govctl status");
        }
    }

    /// [[RFC-0002:C-ARTIFACT-LOADING]]: name every unloadable file before the
    /// summary and say that the summary excludes them.
    fn unloadable_files(&self, config: &Config, failures: &[Diagnostic]) {
        if failures.is_empty() {
            return;
        }
        let heading = format!(
            "{} artifact file(s) could not be loaded; the summary below excludes them:",
            failures.len()
        );
        if self.colors {
            println!("\n{}", heading.red().bold());
        } else {
            println!("\n{heading}");
        }
        for failure in failures {
            println!("  {}", config.display_string(Path::new(&failure.file)));
        }
    }

    fn section_header(&self, title: &str) {
        if self.colors {
            println!("\n{}", title.bold().underline());
        } else {
            println!("\n{}", title);
        }
    }

    fn status_line(&self, label: &str, count: usize, status: &str) {
        if count == 0 {
            return;
        }

        if self.colors {
            let color = status_semantic(status).to_owo();
            let count_str = count.to_string();
            println!(
                "  {:12} {}",
                label.color(color),
                count_str.color(color).bold()
            );
        } else {
            println!("  {:12} {}", label, count);
        }
    }

    fn total_line(&self, count: usize) {
        if self.colors {
            println!("  {:12} {}", "Total".dimmed(), count.to_string().bold());
        } else {
            println!("  {:12} {}", "Total", count);
        }
    }

    fn status_section<K>(&self, section: StatusSection<'_, K>)
    where
        K: Copy + Eq + Hash,
    {
        self.status_section_with_extra(section, |_| {});
    }

    fn status_section_with_extra<K, Extra>(&self, section: StatusSection<'_, K>, extra: Extra)
    where
        K: Copy + Eq + Hash,
        Extra: FnOnce(&Self),
    {
        self.section_header(section.title);
        self.status_breakdown(section.counts, section.rows);
        extra(self);
        self.total_line(section.total);
    }

    fn status_breakdown<K>(&self, counts: &StatusCounts<K>, rows: &[StatusRow<K>])
    where
        K: Copy + Eq + Hash,
    {
        for row in rows {
            self.status_line(row.label, count_for(counts, row.key), row.label);
        }
    }

    fn phase_breakdown(&self, spec: usize, impl_phase: usize, test: usize, stable: usize) {
        if spec == 0 && impl_phase == 0 && test == 0 {
            return;
        }

        println!();
        if self.colors {
            print!("  {} ", "phases".dimmed());
            self.pending_phase_count("spec", spec);
            self.pending_phase_count("impl", impl_phase);
            self.pending_phase_count("test", test);
            print!("stable:");
            println!("{}", stable.to_string().green());
        } else {
            println!(
                "  phases spec:{} impl:{} test:{} stable:{}",
                spec, impl_phase, test, stable
            );
        }
    }

    fn active_work(
        &self,
        config: &Config,
        active_items: &[&WorkItemEntry],
        group_by: Option<&str>,
    ) {
        if active_items.is_empty() {
            return;
        }

        self.section_header("Active Work");
        if let Some(key) = group_by {
            let groups = crate::cmd::list::grouping::group(
                config,
                key,
                active_items,
                |item| item.meta().tags.as_slice(),
                |item| item.meta().owners.as_slice(),
            );
            for (group, members) in groups {
                println!("  {}", group.as_deref().unwrap_or("(none)"));
                for item in members {
                    println!("    {} {}", item.meta().id, item.meta().title);
                }
            }
            return;
        }
        for item in active_items {
            if self.colors {
                println!("  {} {}", item.meta().id.cyan().bold(), item.meta().title);
            } else {
                println!("  {} {}", item.meta().id, item.meta().title);
            }
        }
    }

    /// Work items with a live presence record owned by another workspace of
    /// this clone — the [[RFC-0010:C-PRESENCE]] overlay. Absent entirely when
    /// no foreign presence exists, keeping single-checkout output unchanged.
    fn foreign_work(&self, foreign: &[crate::registry::Presence]) {
        if foreign.is_empty() {
            return;
        }

        self.section_header("Active in Other Workspaces");
        for presence in foreign {
            if self.colors {
                println!(
                    "  {} {} ({})",
                    presence.id.cyan().bold(),
                    presence.title,
                    presence.workspace.display()
                );
            } else {
                println!(
                    "  {} {} ({})",
                    presence.id,
                    presence.title,
                    presence.workspace.display()
                );
            }
        }
    }

    /// Where govctl keeps local state: workspace-local locations and the
    /// clone-shared coordination registry — [[RFC-0002:C-GLOBAL-COMMANDS]],
    /// [[RFC-0010:C-REGISTRY]].
    fn local_state(&self, workspace_dir: &Path, lock: &Path, registry: &RegistryLocation) {
        self.section_header("Local State");
        self.location_line(
            "workspace",
            &format!("{}/", crate::fs_path::portable(workspace_dir).display()),
        );
        self.location_line(
            "lock",
            &crate::fs_path::portable(lock).display().to_string(),
        );
        let registry = match registry {
            RegistryLocation::At(path) => format!("{}/", crate::fs_path::portable(path).display()),
            RegistryLocation::NotApplicable => "not applicable (no version control)".to_string(),
            RegistryLocation::Unavailable(reason) => format!("unavailable ({reason})"),
        };
        self.location_line("registry", &registry);
    }

    fn location_line(&self, label: &str, value: &str) {
        if self.colors {
            println!("  {:12} {}", label.dimmed(), value);
        } else {
            println!("  {:12} {}", label, value);
        }
    }

    fn pending_phase_count(&self, label: &str, count: usize) {
        print!("{label}:");
        if count > 0 {
            print!("{} ", count.to_string().yellow());
        } else {
            print!("{} ", "0".dimmed());
        }
    }
}

/// Show summary status
pub fn show_status(config: &Config, group_by: Option<&str>) -> DiagnosticResult<Diagnostics> {
    if !config.governed {
        return Err(crate::diagnostic::Diagnostic::new(
            crate::diagnostic::DiagnosticCode::E0502PathNotFound,
            "No govctl project found in the current directory or its parents. Run 'govctl init' to initialize one.",
            config.gov_root.display().to_string(),
        ));
    }
    // [[RFC-0002:C-LIST-GROUPING]]: reject an undeclared facet before any output.
    let order = crate::cmd::list::ListOrder {
        sort_by: None,
        group_by: group_by.map(str::to_string),
    };
    crate::cmd::list::grouping::validate(config, crate::model::ArtifactKind::Work, &order)?;
    // [[RFC-0002:C-ARTIFACT-LOADING]]: show what loads, name what does not,
    // and return those failures so the command still exits non-zero.
    let loaded = match load_project_with_warnings(config) {
        Ok(loaded) => loaded,
        Err(diags) => return Ok(diags),
    };
    let mut unloadable = loaded.warnings;
    // A later fatal load failure is reported together with the per-file
    // failures already collected, never instead of them.
    let guards = match load_guards_with_warnings(config) {
        Ok(result) => {
            unloadable.extend(result.warnings);
            result.items
        }
        Err(fatal) => {
            unloadable.push(fatal);
            return Ok(unloadable);
        }
    };
    let releases = match load_releases(config) {
        Ok(releases) => releases,
        Err(fatal) => {
            unloadable.push(fatal);
            return Ok(unloadable);
        }
    };
    unloadable.sort_by(|left, right| left.file.cmp(&right.file));
    let index = loaded.index;
    let printer = StatusPrinter::new();

    printer.title();
    printer.unloadable_files(config, &unloadable);

    let by_status = count_by(&index.rfcs, |rfc| rfc.rfc.status);
    let by_phase = count_by(&index.rfcs, |rfc| rfc.rfc.phase);
    let spec = count_for(&by_phase, RfcPhase::Spec);
    let impl_phase = count_for(&by_phase, RfcPhase::Impl);
    let test = count_for(&by_phase, RfcPhase::Test);
    let stable = count_for(&by_phase, RfcPhase::Stable);

    printer.status_section_with_extra(
        StatusSection {
            title: "RFCs",
            counts: &by_status,
            rows: &[
                StatusRow::new("draft", RfcStatus::Draft),
                StatusRow::new("normative", RfcStatus::Normative),
                StatusRow::new("deprecated", RfcStatus::Deprecated),
            ],
            total: index.rfcs.len(),
        },
        |printer| printer.phase_breakdown(spec, impl_phase, test, stable),
    );

    let clause_by_status = count_by(index.iter_clauses(), |(_, clause)| clause.spec.status);
    printer.status_section(StatusSection {
        title: "Clauses",
        counts: &clause_by_status,
        rows: &[
            StatusRow::new("active", ClauseStatus::Active),
            StatusRow::new("deprecated", ClauseStatus::Deprecated),
            StatusRow::new("superseded", ClauseStatus::Superseded),
        ],
        total: total_count(&clause_by_status),
    });

    let adr_by_status = count_by(&index.adrs, |adr| adr.meta().status);
    printer.status_section(StatusSection {
        title: "ADRs",
        counts: &adr_by_status,
        rows: &[
            StatusRow::new("proposed", AdrStatus::Proposed),
            StatusRow::new("accepted", AdrStatus::Accepted),
            StatusRow::new("rejected", AdrStatus::Rejected),
            StatusRow::new("superseded", AdrStatus::Superseded),
        ],
        total: index.adrs.len(),
    });

    let work_by_status = count_by(&index.work_items, |item| item.meta().status);
    printer.status_section(StatusSection {
        title: "Work Items",
        counts: &work_by_status,
        rows: &[
            StatusRow::new("queue", WorkItemStatus::Queue),
            StatusRow::new("active", WorkItemStatus::Active),
            StatusRow::new("done", WorkItemStatus::Done),
            StatusRow::new("cancelled", WorkItemStatus::Cancelled),
        ],
        total: index.work_items.len(),
    });

    let active_items: Vec<_> = index
        .work_items
        .iter()
        .filter(|w| w.meta().status == WorkItemStatus::Active)
        .collect();

    printer.active_work(config, &active_items, group_by);

    // [[RFC-0010:C-PRESENCE]]: surface work items actively worked on in other
    // workspaces of this clone. Advisory visibility only; the read session is
    // lock-free per [[RFC-0010:C-REGISTRY]], and registry failures degrade to
    // warnings and never fail status.
    let mut presence = crate::registry::PresenceSession::begin_readonly(config);
    let foreign = presence.foreign();
    printer.foreign_work(&foreign);

    printer.section_header("Verification Guards");
    printer.total_line(guards.len());

    printer.section_header("Conformance Cases");
    printer.total_line(index.conformance_cases.len());

    printer.section_header("Releases");
    printer.total_line(releases.releases.len());

    let project_root = crate::local_index::project_root(config);
    let project_root =
        std::fs::canonicalize(project_root).unwrap_or_else(|_| project_root.to_path_buf());
    let state_dir = project_root.join(".govctl");
    printer.local_state(
        &state_dir,
        &state_dir.join(crate::lock::LOCK_FILE_NAME),
        presence.location(),
    );

    let mut diagnostics = unloadable;
    diagnostics.extend(presence.into_warnings());
    diagnostics.extend(stale_state_warnings(config, &index.work_items));

    println!();
    Ok(diagnostics)
}

fn stale_state_warnings(
    config: &Config,
    work_items: &[crate::model::WorkItemEntry],
) -> Vec<crate::diagnostic::Diagnostic> {
    use crate::diagnostic::{Diagnostic, DiagnosticCode};

    let mut warnings = Vec::new();
    let mut claims = crate::registry::ClaimSession::begin_readonly(config);
    match claims.expired_missing_claims() {
        Ok(found) => {
            for claim in found {
                warnings.push(Diagnostic::new(
                    DiagnosticCode::W0117StaleLocalState,
                    format!(
                        "Expired claim on {} is held by missing workspace {}",
                        claim.id,
                        claim.workspace.display()
                    ),
                    claim.id,
                ));
            }
        }
        Err(diagnostic) => warnings.push(Diagnostic::new(
            DiagnosticCode::W0117StaleLocalState,
            format!("Could not inspect claims: {}", diagnostic.message),
            diagnostic.file,
        )),
    }
    warnings.extend(claims.into_warnings());

    let status_by_id = work_items
        .iter()
        .map(|item| (item.meta().id.clone(), item.meta().status))
        .collect::<std::collections::HashMap<_, _>>();
    let (loops, loop_errors) = crate::cmd::loop_cmd::load_loop_states_reporting(config);
    for diagnostic in loop_errors {
        warnings.push(Diagnostic::new(
            DiagnosticCode::W0117StaleLocalState,
            format!("Could not read loop state: {}", diagnostic.message),
            diagnostic.file,
        ));
    }
    for state in loops {
        if !matches!(
            state.loop_meta.state,
            crate::loop_state::LoopLifecycleState::Pending
                | crate::loop_state::LoopLifecycleState::Active
                | crate::loop_state::LoopLifecycleState::Paused
        ) {
            continue;
        }
        if crate::cmd::loop_cmd::closed_work_set(&state.loop_meta.work, &status_by_id) {
            warnings.push(Diagnostic::new(
                DiagnosticCode::W0117StaleLocalState,
                format!(
                    "Loop {} is still open and every work item in it is done or cancelled",
                    state.loop_meta.id
                ),
                state.loop_meta.id,
            ));
        }
    }

    let legacy_lock = config.gov_root.join(".govctl.lock");
    if legacy_lock.exists() {
        warnings.push(Diagnostic::new(
            DiagnosticCode::W0117StaleLocalState,
            format!(
                "Legacy lock file {} is unused and was not deleted",
                config.display_string(&legacy_lock)
            ),
            config.display_string(&legacy_lock),
        ));
    }
    warnings
}
