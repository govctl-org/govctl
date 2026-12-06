//! Application state for TUI.

#[cfg(test)]
use super::data::load_supplement;
use super::data::{DiagnosticsUpdate, TuiLoopEntry, TuiSupplement, load_fast_supplement};
use crate::cmd::search::SearchResult;
use crate::config::Config;
use crate::diagnostic::Diagnostic;
use crate::model::ProjectIndex;
use ratatui::layout::Rect;
use ratatui::text::Text;
use ratatui::widgets::{ListState, TableState};

/// Interactive regions captured during rendering for mouse hit-testing.
/// Pure in-memory geometry per [[RFC-0007:C-RESPONSIBILITY-BOUNDARIES]].
#[derive(Debug, Default, Clone)]
pub(crate) struct LayoutRegions {
    pub(crate) tabs: Vec<(Rect, View)>,
    pub(crate) list_body: Option<Rect>,
    pub(crate) list_scroll_offset: usize,
    pub(crate) preview_area: Option<Rect>,
    pub(crate) dashboard_targets: Vec<(Rect, View)>,
    pub(crate) help_popup: Option<Rect>,
}

impl LayoutRegions {
    pub(crate) fn clear(&mut self) {
        self.tabs.clear();
        self.list_body = None;
        self.list_scroll_offset = 0;
        self.preview_area = None;
        self.dashboard_targets.clear();
        self.help_popup = None;
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct DetailCacheKey {
    view: View,
    width: u16,
    generation: u64,
}

struct DetailCache {
    key: DetailCacheKey,
    text: Text<'static>,
    total_lines: usize,
}

enum DetailTargetId {
    Rfc(String),
    Clause(String, String),
    Adr(String),
    Work(String),
    Guard(String),
    Conformance(String),
    Loop(String),
}

mod filter;
mod navigation;

/// Current view in the TUI
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum View {
    #[default]
    Dashboard,
    RfcList,
    ClauseList,
    AdrList,
    WorkList,
    GuardList,
    ConformanceList,
    ReleaseList,
    TagList,
    Search,
    LoopList,
    LoopDetail(usize),
    DiagnosticList,
    RfcDetail(usize),
    AdrDetail(usize),
    WorkDetail(usize),
    GuardDetail(usize),
    ConformanceDetail(usize),
    /// Clause detail view: (rfc_index, clause_index)
    ClauseDetail(usize, usize),
}

#[derive(Clone, Copy)]
struct ListCapabilities {
    label: &'static str,
    opens_detail: bool,
    search_input: bool,
}

#[derive(Clone, Copy)]
enum ViewCapabilities {
    Dashboard,
    List(ListCapabilities),
    Detail,
}

impl View {
    fn capabilities(self) -> ViewCapabilities {
        let list = |label, opens_detail, search_input| {
            ViewCapabilities::List(ListCapabilities {
                label,
                opens_detail,
                search_input,
            })
        };
        match self {
            Self::Dashboard => ViewCapabilities::Dashboard,
            Self::RfcList => list("RFCs", true, false),
            Self::ClauseList => list("Clauses", true, false),
            Self::AdrList => list("ADRs", true, false),
            Self::WorkList => list("Work", true, false),
            Self::GuardList => list("Guards", true, false),
            Self::ConformanceList => list("Cases", true, false),
            Self::ReleaseList => list("Releases", false, false),
            Self::TagList => list("Tags", false, false),
            Self::Search => list("Search", true, true),
            Self::LoopList => list("Loops", true, false),
            Self::DiagnosticList => list("Diagnostics", true, false),
            Self::LoopDetail(_)
            | Self::RfcDetail(_)
            | Self::AdrDetail(_)
            | Self::WorkDetail(_)
            | Self::GuardDetail(_)
            | Self::ConformanceDetail(_)
            | Self::ClauseDetail(_, _) => ViewCapabilities::Detail,
        }
    }

    pub fn is_list(self) -> bool {
        matches!(self.capabilities(), ViewCapabilities::List(_))
    }

    pub fn is_standard_list(self) -> bool {
        matches!(
            self.capabilities(),
            ViewCapabilities::List(ListCapabilities {
                search_input: false,
                ..
            })
        )
    }

    pub fn selection_opens_detail(self) -> bool {
        matches!(
            self.capabilities(),
            ViewCapabilities::List(ListCapabilities {
                opens_detail: true,
                ..
            })
        )
    }

    pub fn list_label(self) -> Option<&'static str> {
        match self.capabilities() {
            ViewCapabilities::List(capabilities) => Some(capabilities.label),
            ViewCapabilities::Dashboard | ViewCapabilities::Detail => None,
        }
    }

    pub fn parent(self) -> Option<Self> {
        match self {
            Self::ClauseDetail(rfc_idx, _) => Some(Self::RfcDetail(rfc_idx)),
            Self::RfcDetail(_) => Some(Self::RfcList),
            Self::AdrDetail(_) => Some(Self::AdrList),
            Self::WorkDetail(_) => Some(Self::WorkList),
            Self::GuardDetail(_) => Some(Self::GuardList),
            Self::ConformanceDetail(_) => Some(Self::ConformanceList),
            Self::LoopDetail(_) => Some(Self::LoopList),
            view if view.is_list() => Some(Self::Dashboard),
            Self::Dashboard => None,
            _ => unreachable!("every non-dashboard view has a declared parent"),
        }
    }
}

/// Application state
pub struct App {
    /// Project configuration
    pub config: Config,
    /// Project data
    pub index: ProjectIndex,
    /// Additional read-only cockpit data
    pub supplement: TuiSupplement,
    /// Current view
    pub view: View,
    /// Selected index in list views
    pub selected: usize,
    /// Selected work item index in loop detail views
    pub loop_selected: usize,
    /// Table state for scrollable list views
    pub table_state: TableState,
    /// List state for clause selection in RFC detail view
    pub clause_list_state: ListState,
    /// Scroll offset for detail views
    pub scroll: u16,
    /// Maximum valid scroll offset for the current detail view (updated on render)
    pub(crate) detail_max_scroll: u16,
    /// Visible content height (set during draw, used for page-scroll)
    pub content_height: u16,
    /// Active filter query for list views
    pub filter_query: String,
    /// Cached filtered indices (invalidated on filter/view change)
    cached_indices: Vec<usize>,
    indices_dirty: bool,
    /// Search query for the TUI search view
    pub search_query: String,
    /// Whether search input mode is active
    pub search_mode: bool,
    /// Search results from the last submitted query
    pub search_results: Vec<SearchResult>,
    /// Search error from the last submitted query
    pub search_error: Option<Diagnostic>,
    /// Load diagnostics for artifacts the last search skipped
    pub search_skipped: Vec<Diagnostic>,
    /// Whether filter input mode is active
    pub filter_mode: bool,
    /// Show live detail preview pane on wide list views
    pub preview_enabled: bool,
    /// Scroll offset for the live preview pane
    pub preview_scroll: u16,
    /// Maximum valid scroll offset for the live preview pane (updated on render)
    pub(crate) preview_max_scroll: u16,
    /// Identity of the last artifact previewed, so target changes reset preview_scroll
    pub(crate) preview_target: Option<View>,
    /// Whether background check diagnostics are still loading
    pub diagnostics_loading: bool,
    /// Animation tick for the loading spinner (advances only while loading)
    pub spinner_tick: usize,
    /// Interactive layout geometry captured by the last rendered frame
    pub(crate) layout: LayoutRegions,
    /// Set by key dispatch (`R`) for the terminal loop to reload project data
    pub needs_reload: bool,
    /// Monotonic generation bumped on reload to invalidate rendered detail cache
    reload_generation: u64,
    /// Cached rendered detail text for the active detail or preview view
    detail_cache: Option<DetailCache>,
    /// Show help overlay
    pub show_help: bool,
    /// Should quit
    pub should_quit: bool,
}

impl App {
    /// Create new app with loaded project index
    pub fn new(mut index: ProjectIndex) -> Self {
        // Sort all items by ID for consistent display
        index.rfcs.sort_by(|a, b| a.rfc.rfc_id.cmp(&b.rfc.rfc_id));
        index.adrs.sort_by(|a, b| a.meta().id.cmp(&b.meta().id));
        index
            .work_items
            .sort_by(|a, b| a.meta().id.cmp(&b.meta().id));
        index
            .conformance_cases
            .sort_by(|a, b| a.meta().id.cmp(&b.meta().id));

        Self {
            config: Config::default(),
            index,
            supplement: TuiSupplement::default(),
            view: View::Dashboard,
            selected: 0,
            loop_selected: 0,
            table_state: TableState::default().with_selected(Some(0)),
            clause_list_state: ListState::default().with_selected(Some(0)),
            scroll: 0,
            detail_max_scroll: u16::MAX,
            content_height: 0,
            filter_query: String::new(),
            cached_indices: Vec::new(),
            indices_dirty: true,
            search_query: String::new(),
            search_mode: false,
            search_results: Vec::new(),
            search_error: None,
            search_skipped: Vec::new(),
            filter_mode: false,
            preview_enabled: true,
            preview_scroll: 0,
            preview_max_scroll: u16::MAX,
            preview_target: None,
            diagnostics_loading: false,
            spinner_tick: 0,
            layout: LayoutRegions::default(),
            needs_reload: false,
            reload_generation: 0,
            detail_cache: None,
            show_help: false,
            should_quit: false,
        }
    }

    #[cfg(test)]
    pub fn with_project(config: Config, index: ProjectIndex) -> Self {
        let mut app = Self::new(index);
        let supplement = load_supplement(&config, &app.index);
        app.config = config;
        app.supplement = supplement;
        app
    }

    /// Create app immediately without blocking on full check diagnostics.
    pub fn with_project_fast(config: Config, index: ProjectIndex) -> Self {
        let mut app = Self::new(index);
        let supplement = load_fast_supplement(&config, &app.index);
        app.config = config;
        app.supplement = supplement;
        app.diagnostics_loading = true;
        app
    }

    /// Apply diagnostics produced by the background check worker.
    pub fn apply_diagnostics(&mut self, update: DiagnosticsUpdate) {
        self.supplement.diagnostics = update.diagnostics;
        self.supplement.check_summary = update.summary;
        self.diagnostics_loading = false;
        if self.view == View::DiagnosticList {
            self.invalidate_indices();
            self.ensure_selection_in_bounds();
        }
    }

    /// Request a project reload from disk (executed by the terminal loop).
    pub fn request_reload(&mut self) {
        self.needs_reload = true;
    }

    /// Replace loaded project state after a reload while preserving detail targets by ID.
    pub fn apply_reload(&mut self, mut index: ProjectIndex, supplement: TuiSupplement) {
        index.rfcs.sort_by(|a, b| a.rfc.rfc_id.cmp(&b.rfc.rfc_id));
        index.adrs.sort_by(|a, b| a.meta().id.cmp(&b.meta().id));
        index
            .work_items
            .sort_by(|a, b| a.meta().id.cmp(&b.meta().id));
        index
            .conformance_cases
            .sort_by(|a, b| a.meta().id.cmp(&b.meta().id));

        let saved_target = self.detail_target_id();

        self.index = index;
        self.supplement = supplement;
        self.diagnostics_loading = true;
        self.needs_reload = false;
        self.reload_generation = self.reload_generation.wrapping_add(1);
        self.detail_cache = None;
        self.detail_max_scroll = u16::MAX;
        self.preview_scroll = 0;
        self.preview_max_scroll = u16::MAX;
        self.preview_target = None;
        // Drop stale search results that may reference removed artifacts while
        // preserving the user's query text; reload_project re-runs the query.
        self.search_results.clear();
        self.search_error = None;
        self.search_skipped.clear();

        if let Some(target_id) = saved_target {
            let resolved = self.resolve_detail_target_id(&target_id);
            if resolved != self.view {
                self.view = resolved;
                self.scroll = 0;
            }
        }
        while !self.is_view_valid() {
            self.view = self.view.parent().unwrap_or(View::Dashboard);
            self.scroll = 0;
            self.detail_max_scroll = u16::MAX;
        }
        self.invalidate_indices();
        if self.view.is_list() {
            self.ensure_selection_in_bounds();
        }
    }

    fn detail_target_id(&self) -> Option<DetailTargetId> {
        match self.view {
            View::RfcDetail(idx) => self
                .index
                .rfcs
                .get(idx)
                .map(|rfc| DetailTargetId::Rfc(rfc.rfc.rfc_id.clone())),
            View::ClauseDetail(rfc_idx, clause_idx) => {
                self.index.rfcs.get(rfc_idx).and_then(|rfc| {
                    rfc.clauses.get(clause_idx).map(|clause| {
                        DetailTargetId::Clause(
                            rfc.rfc.rfc_id.clone(),
                            clause.spec.clause_id.clone(),
                        )
                    })
                })
            }
            View::AdrDetail(idx) => self
                .index
                .adrs
                .get(idx)
                .map(|adr| DetailTargetId::Adr(adr.meta().id.clone())),
            View::WorkDetail(idx) => self
                .index
                .work_items
                .get(idx)
                .map(|item| DetailTargetId::Work(item.meta().id.clone())),
            View::GuardDetail(idx) => self
                .supplement
                .guards
                .get(idx)
                .map(|guard| DetailTargetId::Guard(guard.meta().id.clone())),
            View::ConformanceDetail(idx) => self
                .index
                .conformance_cases
                .get(idx)
                .map(|case| DetailTargetId::Conformance(case.meta().id.clone())),
            View::LoopDetail(idx) => self
                .supplement
                .loops
                .get(idx)
                .map(|entry| DetailTargetId::Loop(entry.id.clone())),
            _ => None,
        }
    }

    fn resolve_detail_target_id(&self, target: &DetailTargetId) -> View {
        match target {
            DetailTargetId::Rfc(id) => self
                .index
                .rfcs
                .iter()
                .position(|rfc| rfc.rfc.rfc_id == *id)
                .map_or(View::RfcList, View::RfcDetail),
            DetailTargetId::Clause(rfc_id, clause_id) => {
                let Some(rfc_idx) = self
                    .index
                    .rfcs
                    .iter()
                    .position(|rfc| rfc.rfc.rfc_id == *rfc_id)
                else {
                    return View::RfcList;
                };
                self.index.rfcs[rfc_idx]
                    .clauses
                    .iter()
                    .position(|clause| clause.spec.clause_id == *clause_id)
                    .map_or(View::RfcDetail(rfc_idx), |clause_idx| {
                        View::ClauseDetail(rfc_idx, clause_idx)
                    })
            }
            DetailTargetId::Adr(id) => self
                .index
                .adrs
                .iter()
                .position(|adr| adr.meta().id == *id)
                .map_or(View::AdrList, View::AdrDetail),
            DetailTargetId::Work(id) => self
                .index
                .work_items
                .iter()
                .position(|item| item.meta().id == *id)
                .map_or(View::WorkList, View::WorkDetail),
            DetailTargetId::Guard(id) => self
                .supplement
                .guards
                .iter()
                .position(|guard| guard.meta().id == *id)
                .map_or(View::GuardList, View::GuardDetail),
            DetailTargetId::Conformance(id) => self
                .index
                .conformance_cases
                .iter()
                .position(|case| case.meta().id == *id)
                .map_or(View::ConformanceList, View::ConformanceDetail),
            DetailTargetId::Loop(id) => self
                .supplement
                .loops
                .iter()
                .position(|entry| entry.id == *id)
                .map_or(View::LoopList, View::LoopDetail),
        }
    }

    fn is_view_valid(&self) -> bool {
        match self.view {
            View::RfcDetail(idx) => idx < self.index.rfcs.len(),
            View::ClauseDetail(rfc_idx, clause_idx) => self
                .index
                .rfcs
                .get(rfc_idx)
                .is_some_and(|rfc| clause_idx < rfc.clauses.len()),
            View::AdrDetail(idx) => idx < self.index.adrs.len(),
            View::WorkDetail(idx) => idx < self.index.work_items.len(),
            View::GuardDetail(idx) => idx < self.supplement.guards.len(),
            View::ConformanceDetail(idx) => idx < self.index.conformance_cases.len(),
            View::LoopDetail(idx) => idx < self.supplement.loops.len(),
            _ => true,
        }
    }

    /// Apply diagnostics produced when reloading the project from disk fails.
    pub fn apply_reload_error(&mut self, diagnostics: Vec<Diagnostic>) {
        self.needs_reload = false;
        self.diagnostics_loading = false;
        self.supplement.diagnostics = diagnostics;
        self.invalidate_indices();
        if self.view.is_list() {
            self.ensure_selection_in_bounds();
        }
    }

    pub fn toggle_preview(&mut self) {
        self.preview_enabled = !self.preview_enabled;
        self.preview_scroll = 0;
    }

    /// Look up the cached rendered markdown `Text` for `(view, width)`.
    pub(crate) fn cached_detail_get(
        &self,
        view: View,
        width: u16,
    ) -> Option<(&Text<'static>, usize)> {
        let key = DetailCacheKey {
            view,
            width,
            generation: self.reload_generation,
        };
        self.detail_cache
            .as_ref()
            .filter(|cache| cache.key == key)
            .map(|cache| (&cache.text, cache.total_lines))
    }

    /// Store rendered markdown `Text` for `(view, width)` in the detail cache.
    pub(crate) fn cached_detail_store(
        &mut self,
        view: View,
        width: u16,
        text: Text<'static>,
        total_lines: usize,
    ) {
        self.detail_cache = Some(DetailCache {
            key: DetailCacheKey {
                view,
                width,
                generation: self.reload_generation,
            },
            text,
            total_lines,
        });
    }

    /// Resolve the detail `View` corresponding to a search result, if supported.
    pub(crate) fn search_result_target(&self, result_idx: usize) -> Option<View> {
        let result = self.search_results.get(result_idx)?;
        match result.kind.as_str() {
            "rfc" => self
                .index
                .rfcs
                .iter()
                .position(|rfc| rfc.rfc.rfc_id == result.id)
                .map(View::RfcDetail),
            "clause" => self
                .index
                .rfcs
                .iter()
                .enumerate()
                .find_map(|(rfc_idx, rfc)| {
                    rfc.clauses
                        .iter()
                        .position(|clause| {
                            format!("{}:{}", rfc.rfc.rfc_id, clause.spec.clause_id) == result.id
                        })
                        .map(|clause_idx| View::ClauseDetail(rfc_idx, clause_idx))
                }),
            "adr" => self
                .index
                .adrs
                .iter()
                .position(|adr| adr.meta().id == result.id)
                .map(View::AdrDetail),
            "work" => self
                .index
                .work_items
                .iter()
                .position(|item| item.meta().id == result.id)
                .map(View::WorkDetail),
            "guard" => self
                .supplement
                .guards
                .iter()
                .position(|guard| guard.meta().id == result.id)
                .map(View::GuardDetail),
            "conformance" => self
                .index
                .conformance_cases
                .iter()
                .position(|case| case.meta().id == result.id)
                .map(View::ConformanceDetail),
            _ => None,
        }
    }

    /// Resolve the detail `View` corresponding to a diagnostic target, if supported.
    pub(crate) fn diagnostic_target_view(&self, diagnostic_idx: usize) -> Option<View> {
        let diagnostic = self.supplement.diagnostics.get(diagnostic_idx)?;
        let file = diagnostic.file.as_str();
        self.index
            .rfcs
            .iter()
            .enumerate()
            .find(|(_, rfc)| file == self.config.display_string(&rfc.path))
            .map(|(idx, _)| View::RfcDetail(idx))
            .or_else(|| {
                self.index
                    .rfcs
                    .iter()
                    .enumerate()
                    .find_map(|(rfc_idx, rfc)| {
                        rfc.clauses
                            .iter()
                            .enumerate()
                            .find(|(_, clause)| file == self.config.display_string(&clause.path))
                            .map(|(clause_idx, _)| View::ClauseDetail(rfc_idx, clause_idx))
                    })
            })
            .or_else(|| {
                self.index
                    .adrs
                    .iter()
                    .enumerate()
                    .find(|(_, adr)| file == self.config.display_string(&adr.path))
                    .map(|(idx, _)| View::AdrDetail(idx))
            })
            .or_else(|| {
                self.index
                    .work_items
                    .iter()
                    .enumerate()
                    .find(|(_, item)| file == self.config.display_string(&item.path))
                    .map(|(idx, _)| View::WorkDetail(idx))
            })
            .or_else(|| {
                self.supplement
                    .guards
                    .iter()
                    .enumerate()
                    .find(|(_, guard)| file == self.config.display_string(&guard.path))
                    .map(|(idx, _)| View::GuardDetail(idx))
            })
            .or_else(|| {
                self.index
                    .conformance_cases
                    .iter()
                    .enumerate()
                    .find(|(_, case)| file == self.config.display_string(&case.path))
                    .map(|(idx, _)| View::ConformanceDetail(idx))
            })
    }

    /// Detail view for the currently selected item in a list view (used for live preview).
    pub(crate) fn selected_preview_target(&mut self) -> Option<View> {
        let indices = self.list_indices();
        let real_idx = *indices.get(self.selected)?;
        match self.view {
            View::RfcList => Some(View::RfcDetail(real_idx)),
            View::ClauseList => self.supplement.clauses.get(real_idx).and_then(|entry| {
                self.index
                    .rfcs
                    .iter()
                    .position(|rfc| rfc.rfc.rfc_id == entry.rfc_id)
                    .and_then(|rfc_idx| {
                        self.index.rfcs[rfc_idx]
                            .clauses
                            .iter()
                            .position(|clause| clause.spec.clause_id == entry.clause.spec.clause_id)
                            .map(|clause_idx| View::ClauseDetail(rfc_idx, clause_idx))
                    })
            }),
            View::AdrList => Some(View::AdrDetail(real_idx)),
            View::WorkList => Some(View::WorkDetail(real_idx)),
            View::GuardList => Some(View::GuardDetail(real_idx)),
            View::ConformanceList => Some(View::ConformanceDetail(real_idx)),
            View::LoopList => Some(View::LoopDetail(real_idx)),
            View::Search => self.search_result_target(real_idx),
            View::DiagnosticList => self.diagnostic_target_view(real_idx),
            _ => None,
        }
    }

    pub fn loop_entries(&self) -> &[TuiLoopEntry] {
        &self.supplement.loops
    }

    pub fn current_loop_state(&self, loop_idx: usize) -> Option<&crate::loop_state::LoopState> {
        self.supplement
            .loops
            .get(loop_idx)
            .and_then(|entry| entry.state.as_ref())
    }

    pub fn current_loop_order(&self, loop_idx: usize) -> Vec<String> {
        self.current_loop_state(loop_idx)
            .and_then(|state| crate::loop_planner::topological_order_for_state(state).ok())
            .unwrap_or_default()
    }

    pub fn selected_loop_work_id(&self, loop_idx: usize) -> Option<String> {
        self.current_loop_order(loop_idx)
            .get(self.loop_selected)
            .cloned()
    }

    // Implements [[RFC-0007:C-SEARCH]] and [[RFC-0007:C-READ-ONLY]].
    pub fn submit_search(&mut self) {
        let query = self.search_query.trim();
        if query.is_empty() {
            self.search_results.clear();
            self.search_error = None;
            self.search_skipped.clear();
            self.selected = 0;
            self.table_state.select(None);
            self.invalidate_indices();
            return;
        }

        match crate::cmd::search::search_with_diagnostics(
            &self.config,
            &[query.to_string()],
            &[],
            &[],
            Some(50),
            false,
        ) {
            Ok((results, skipped)) => {
                self.search_results = results;
                self.search_error = None;
                self.search_skipped = skipped;
            }
            Err(diagnostic) => {
                self.search_results.clear();
                self.search_error = Some(diagnostic);
                self.search_skipped.clear();
            }
        }
        self.selected = 0;
        self.table_state = TableState::default()
            .with_selected((!self.search_results.is_empty()).then_some(self.selected));
        self.invalidate_indices();
    }

    pub fn push_search_char(&mut self, ch: char) {
        self.search_query.push(ch);
    }

    pub fn pop_search_char(&mut self) {
        self.search_query.pop();
    }

    pub fn enter_search_mode(&mut self) {
        self.search_mode = true;
    }

    pub fn exit_search_mode(&mut self) {
        self.search_mode = false;
    }

    pub fn enter_search_result_at(&mut self, result_idx: usize) {
        if let Some(view) = self.search_result_target(result_idx) {
            if matches!(view, View::RfcDetail(_)) {
                self.clause_list_state = ListState::default().with_selected(Some(0));
            }
            self.view = view;
            self.scroll = 0;
            self.detail_max_scroll = u16::MAX;
        }
    }

    pub fn enter_diagnostic_target_at(&mut self, diagnostic_idx: usize) {
        if let Some(view) = self.diagnostic_target_view(diagnostic_idx) {
            if matches!(view, View::RfcDetail(_)) {
                self.clause_list_state = ListState::default().with_selected(Some(0));
            }
            self.view = view;
            self.scroll = 0;
            self.detail_max_scroll = u16::MAX;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Config;
    use crate::diagnostic::{Diagnostic, DiagnosticCode};
    use crate::loop_state::LoopState;
    use crate::model::{
        ClauseEntry, ClauseKind, ClauseSpec, ClauseStatus, ConformanceContent, ConformanceEntry,
        ConformanceMeta, ConformanceSpec, GuardCheck, GuardEntry, GuardMeta, GuardSpec,
        ProjectIndex, RequirementBinding, RfcIndex, RfcPhase, RfcSpec, RfcStatus, WorkItemContent,
        WorkItemEntry, WorkItemMeta, WorkItemSpec, WorkItemStatus, WorkItemVerification,
    };
    use crate::tui::data::TuiLoopEntry;
    use std::collections::BTreeMap;
    use std::path::PathBuf;

    #[test]
    fn with_project_loads_supplement_from_sorted_index() -> Result<(), Box<dyn std::error::Error>> {
        let temp_dir = tempfile::TempDir::new()?;
        let config = Config {
            gov_root: temp_dir.path().join("gov"),
            ..Default::default()
        };
        let index = ProjectIndex {
            rfcs: vec![
                rfc_entry("RFC-0002", "C-TWO"),
                rfc_entry("RFC-0001", "C-ONE"),
            ],
            adrs: vec![],
            work_items: vec![],
            conformance_cases: vec![],
        };

        let app = App::with_project(config, index);

        assert_eq!(app.index.rfcs[0].rfc.rfc_id, "RFC-0001");
        assert_eq!(
            app.supplement
                .clauses
                .iter()
                .map(|entry| entry.rfc_id.as_str())
                .collect::<Vec<_>>(),
            vec!["RFC-0001", "RFC-0002"]
        );
        Ok(())
    }

    #[test]
    fn empty_search_submit_invalidates_cached_indices() {
        let mut app = App::new(project_index());
        app.view = View::Search;
        app.search_results.push(SearchResult {
            kind: "rfc".to_string(),
            id: "RFC-0001".to_string(),
            title: "TUI cockpit".to_string(),
            path: "gov/rfc/RFC-0001/rfc.toml".to_string(),
            snippet: "TUI cockpit".to_string(),
            field: "title".to_string(),
            index: None,
            line: None,
            score: None,
            status: Some("normative".to_string()),
            scenario_path: None,
        });
        app.search_results.push(SearchResult {
            kind: "work".to_string(),
            id: "WI-2026-06-06-001".to_string(),
            title: "Implement TUI v2".to_string(),
            path: "gov/work/WI-2026-06-06-001.toml".to_string(),
            snippet: "work item".to_string(),
            field: "title".to_string(),
            index: None,
            line: None,
            score: None,
            status: Some("active".to_string()),
            scenario_path: None,
        });
        assert_eq!(app.list_indices(), vec![0, 1]);

        app.search_query = "   ".to_string();
        app.submit_search();

        assert!(app.search_results.is_empty());
        assert!(app.list_indices().is_empty());
    }

    #[test]
    fn submit_search_keeps_load_diagnostics_for_skipped_artifacts()
    -> Result<(), Box<dyn std::error::Error>> {
        let temp_dir = tempfile::TempDir::new()?;
        let adr_dir = temp_dir.path().join("gov/adr");
        std::fs::create_dir_all(&adr_dir)?;
        // Cataloged by its `[govctl].id`, but it does not load as an ADR.
        std::fs::write(
            adr_dir.join("ADR-0099-partial.toml"),
            "[govctl]\nid = \"ADR-0099\"\n",
        )?;
        let config = Config {
            gov_root: temp_dir.path().join("gov"),
            governed: true,
            ..Default::default()
        };
        let mut app = App::with_project(config, project_index());
        app.search_query = "cache".to_string();
        app.submit_search();

        assert!(app.search_error.is_none(), "{:?}", app.search_error);
        assert!(
            app.search_skipped
                .iter()
                .any(|diagnostic| diagnostic.file.contains("ADR-0099-partial.toml")),
            "{:?}",
            app.search_skipped
        );

        app.search_query = "  ".to_string();
        app.submit_search();
        assert!(app.search_skipped.is_empty());
        Ok(())
    }

    #[test]
    fn search_result_enters_matching_detail_view() {
        let mut app = App::new(project_index());
        app.view = View::Search;
        app.search_results.push(SearchResult {
            kind: "rfc".to_string(),
            id: "RFC-0001".to_string(),
            title: "TUI cockpit".to_string(),
            path: "gov/rfc/RFC-0001/rfc.toml".to_string(),
            snippet: "TUI cockpit".to_string(),
            field: "title".to_string(),
            index: None,
            line: None,
            score: None,
            status: Some("normative".to_string()),
            scenario_path: None,
        });

        app.enter_search_result_at(0);

        assert_eq!(app.view, View::RfcDetail(0));
    }

    #[test]
    fn jumping_to_rfc_detail_resets_clause_selection_and_guards_bounds() {
        let mut app = App::new(project_index());
        app.view = View::Search;
        app.scroll = 12;
        app.clause_list_state.select(Some(9));
        app.search_results.push(SearchResult {
            kind: "rfc".to_string(),
            id: "RFC-0001".to_string(),
            title: "TUI cockpit".to_string(),
            path: "gov/rfc/RFC-0001/rfc.toml".to_string(),
            snippet: "TUI cockpit".to_string(),
            field: "title".to_string(),
            index: None,
            line: None,
            score: None,
            status: Some("normative".to_string()),
            scenario_path: None,
        });

        app.enter_search_result_at(0);
        assert_eq!(app.view, View::RfcDetail(0));
        assert_eq!(app.scroll, 0);
        assert_eq!(app.clause_list_state.selected(), Some(0));

        // Out-of-bounds clause selection must not enter an invalid ClauseDetail.
        app.clause_list_state.select(Some(9));
        app.enter_clause_detail();
        assert_eq!(app.view, View::RfcDetail(0));

        // Diagnostic jump to an RFC also resets scroll and clause selection.
        app.view = View::DiagnosticList;
        app.scroll = 7;
        app.clause_list_state.select(Some(9));
        app.supplement.diagnostics.push(Diagnostic::new(
            DiagnosticCode::E0901IoError,
            "rfc diagnostic",
            "gov/rfc/RFC-0001/rfc.toml",
        ));
        app.enter_diagnostic_target_at(0);
        assert_eq!(app.view, View::RfcDetail(0));
        assert_eq!(app.scroll, 0);
        assert_eq!(app.clause_list_state.selected(), Some(0));
    }

    #[test]
    fn empty_list_navigation_keeps_selection_none() {
        let mut app = App::new(ProjectIndex::default());
        app.go_to(View::WorkList);
        app.select_next();
        assert_eq!(app.table_state.selected(), None);
        app.select_prev();
        assert_eq!(app.table_state.selected(), None);
        app.select_half_page_up();
        assert_eq!(app.table_state.selected(), None);
    }

    #[test]
    fn conformance_search_result_enters_matching_detail_view() {
        let mut app = App::new(project_index());
        app.view = View::Search;
        app.search_results.push(SearchResult {
            kind: "conformance".to_string(),
            id: "CONF-TUI".to_string(),
            title: "TUI case".to_string(),
            path: "gov/conformance/CONF-TUI.toml".to_string(),
            snippet: "trace scenario".to_string(),
            field: "title".to_string(),
            index: None,
            line: None,
            score: None,
            status: None,
            scenario_path: Some("tests/conformance/tui.toml".to_string()),
        });

        app.enter_search_result_at(0);

        assert_eq!(app.view, View::ConformanceDetail(0));
    }

    #[test]
    fn diagnostic_target_enters_matching_work_detail() {
        let mut app = App::new(project_index());
        app.view = View::DiagnosticList;
        app.supplement.diagnostics.push(Diagnostic::new(
            DiagnosticCode::E0901IoError,
            "work item diagnostic",
            "gov/work/WI-2026-06-06-001.toml",
        ));

        app.enter_diagnostic_target_at(0);

        assert_eq!(app.view, View::WorkDetail(0));
    }

    #[test]
    fn diagnostic_target_enters_matching_clause_detail() {
        let mut app = App::new(project_index());
        app.view = View::DiagnosticList;
        app.supplement.diagnostics.push(Diagnostic::new(
            DiagnosticCode::E0901IoError,
            "clause diagnostic",
            "gov/rfc/RFC-0001/clauses/C-TEST.toml",
        ));

        app.enter_diagnostic_target_at(0);

        assert_eq!(app.view, View::ClauseDetail(0, 0));
    }

    #[test]
    fn diagnostic_target_enters_matching_guard_detail() {
        let mut app = App::new(project_index());
        app.view = View::DiagnosticList;
        app.supplement.guards.push(guard_entry());
        app.supplement.diagnostics.push(Diagnostic::new(
            DiagnosticCode::E0901IoError,
            "guard diagnostic",
            "gov/guard/GUARD-TEST.toml",
        ));

        app.enter_diagnostic_target_at(0);

        assert_eq!(app.view, View::GuardDetail(0));
    }

    #[test]
    fn diagnostic_target_enters_matching_conformance_detail() {
        let mut app = App::new(project_index());
        app.view = View::DiagnosticList;
        app.supplement.diagnostics.push(Diagnostic::new(
            DiagnosticCode::E0901IoError,
            "conformance diagnostic",
            "gov/conformance/CONF-TUI.toml",
        ));

        app.enter_diagnostic_target_at(0);

        assert_eq!(app.view, View::ConformanceDetail(0));
    }

    #[test]
    fn diagnostic_filter_matches_severity() {
        let mut app = App::new(project_index());
        app.view = View::DiagnosticList;
        app.filter_query = "warning".to_string();
        app.supplement.diagnostics.push(Diagnostic::new(
            DiagnosticCode::E0901IoError,
            "error diagnostic",
            "gov/rfc/RFC-0001/rfc.toml",
        ));
        app.supplement.diagnostics.push(Diagnostic::new(
            DiagnosticCode::W0110SchemaOutdated,
            "warning diagnostic",
            "gov/config.toml",
        ));

        assert_eq!(app.list_indices(), vec![1]);
    }

    #[test]
    fn filtered_diagnostic_enters_visible_target() {
        let mut app = App::new(project_index());
        app.view = View::DiagnosticList;
        app.filter_query = "target".to_string();
        app.supplement.diagnostics.push(Diagnostic::new(
            DiagnosticCode::E0901IoError,
            "other diagnostic",
            "gov/rfc/RFC-0001/rfc.toml",
        ));
        app.supplement.diagnostics.push(Diagnostic::new(
            DiagnosticCode::E0901IoError,
            "target diagnostic",
            "gov/work/WI-2026-06-06-001.toml",
        ));

        app.enter_detail();

        assert_eq!(app.view, View::WorkDetail(0));
    }

    #[test]
    fn filtered_search_enters_visible_result() {
        let mut app = App::new(project_index());
        app.view = View::Search;
        app.filter_query = "target".to_string();
        app.search_results.push(SearchResult {
            kind: "work".to_string(),
            id: "WI-2026-06-06-001".to_string(),
            title: "Other result".to_string(),
            path: "gov/work/WI-2026-06-06-001.toml".to_string(),
            snippet: "not the match".to_string(),
            field: "title".to_string(),
            index: None,
            line: None,
            score: None,
            status: Some("active".to_string()),
            scenario_path: None,
        });
        app.search_results.push(SearchResult {
            kind: "rfc".to_string(),
            id: "RFC-0001".to_string(),
            title: "Target result".to_string(),
            path: "gov/rfc/RFC-0001/rfc.toml".to_string(),
            snippet: "target".to_string(),
            field: "title".to_string(),
            index: None,
            line: None,
            score: None,
            status: Some("normative".to_string()),
            scenario_path: None,
        });

        app.enter_detail();

        assert_eq!(app.view, View::RfcDetail(0));
    }

    #[test]
    fn loop_detail_uses_independent_work_selection() -> Result<(), Box<dyn std::error::Error>> {
        let mut app = App::new(ProjectIndex::default());
        app.supplement
            .loops
            .push(loop_entry("LOOP-2026-06-06-001", "WI-2026-06-06-001")?);
        app.supplement
            .loops
            .push(loop_entry("LOOP-2026-06-06-002", "WI-2026-06-06-002")?);
        app.view = View::LoopList;
        app.selected = 1;

        app.enter_detail();

        assert_eq!(app.view, View::LoopDetail(1));
        assert_eq!(app.selected, 1);
        assert_eq!(app.loop_selected, 0);
        assert_eq!(
            app.selected_loop_work_id(1).as_deref(),
            Some("WI-2026-06-06-002")
        );

        app.go_back();

        assert_eq!(app.view, View::LoopList);
        assert_eq!(app.selected, 1);
        Ok(())
    }

    fn project_index() -> ProjectIndex {
        ProjectIndex {
            rfcs: vec![RfcIndex {
                rfc: RfcSpec {
                    rfc_id: "RFC-0001".to_string(),
                    title: "TUI cockpit".to_string(),
                    version: "0.1.0".to_string(),
                    status: RfcStatus::Normative,
                    phase: RfcPhase::Impl,
                    owners: vec![],
                    created: "2026-06-06".to_string(),
                    updated: None,
                    supersedes: None,
                    refs: vec![],
                    tags: vec![],
                    links: Vec::new(),
                    sections: vec![],
                    changelog: vec![],
                    signature: None,
                },
                clauses: vec![ClauseEntry {
                    spec: ClauseSpec {
                        clause_id: "C-TEST".to_string(),
                        title: "Clause test".to_string(),
                        kind: ClauseKind::Normative,
                        status: ClauseStatus::Active,
                        text: "Clause body".to_string(),
                        anchors: vec![],
                        superseded_by: None,
                        since: None,
                        tags: vec![],
                        links: Vec::new(),
                    },
                    path: PathBuf::from("gov/rfc/RFC-0001/clauses/C-TEST.toml"),
                }],
                path: PathBuf::from("gov/rfc/RFC-0001/rfc.toml"),
            }],
            adrs: vec![],
            work_items: vec![WorkItemEntry {
                spec: WorkItemSpec {
                    govctl: WorkItemMeta::new(
                        "WI-2026-06-06-001",
                        "Implement TUI v2",
                        WorkItemStatus::Active,
                    ),
                    content: WorkItemContent::default(),
                    verification: WorkItemVerification::default(),
                },
                path: PathBuf::from("gov/work/WI-2026-06-06-001.toml"),
            }],
            conformance_cases: vec![conformance_entry()],
        }
    }

    fn conformance_entry() -> ConformanceEntry {
        ConformanceEntry {
            spec: ConformanceSpec {
                govctl: ConformanceMeta {
                    id: "CONF-TUI".to_string(),
                    title: "TUI case".to_string(),
                    tags: vec!["testing".to_string()],
                    links: Vec::new(),
                },
                case: ConformanceContent {
                    path: "tests/conformance/tui.toml".to_string(),
                    selector: "tui::case".to_string(),
                    requirements: vec![RequirementBinding {
                        clause_ref: "RFC-0001:C-TEST".to_string(),
                        version: "0.1.0".to_string(),
                    }],
                    guards: vec!["GUARD-TEST".to_string()],
                },
            },
            path: PathBuf::from("gov/conformance/CONF-TUI.toml"),
        }
    }

    fn rfc_entry(rfc_id: &str, clause_id: &str) -> RfcIndex {
        RfcIndex {
            rfc: RfcSpec {
                rfc_id: rfc_id.to_string(),
                title: rfc_id.to_string(),
                version: "0.1.0".to_string(),
                status: RfcStatus::Normative,
                phase: RfcPhase::Impl,
                owners: vec![],
                created: "2026-06-06".to_string(),
                updated: None,
                supersedes: None,
                refs: vec![],
                tags: vec![],
                links: Vec::new(),
                sections: vec![],
                changelog: vec![],
                signature: None,
            },
            clauses: vec![ClauseEntry {
                spec: ClauseSpec {
                    clause_id: clause_id.to_string(),
                    title: clause_id.to_string(),
                    kind: ClauseKind::Normative,
                    status: ClauseStatus::Active,
                    text: "Clause body".to_string(),
                    anchors: vec![],
                    superseded_by: None,
                    since: None,
                    tags: vec![],
                    links: Vec::new(),
                },
                path: PathBuf::from(format!("gov/rfc/{rfc_id}/clauses/{clause_id}.toml")),
            }],
            path: PathBuf::from(format!("gov/rfc/{rfc_id}/rfc.toml")),
        }
    }

    fn guard_entry() -> GuardEntry {
        GuardEntry {
            spec: GuardSpec {
                govctl: GuardMeta::new("GUARD-TEST", "Guard test"),
                check: GuardCheck {
                    command: "true".to_string(),
                    timeout_secs: 1,
                    pattern: None,
                },
            },
            path: PathBuf::from("gov/guard/GUARD-TEST.toml"),
        }
    }

    fn loop_entry(
        loop_id: &str,
        work_id: &str,
    ) -> crate::diagnostic::DiagnosticResult<TuiLoopEntry> {
        let mut dependencies = BTreeMap::new();
        dependencies.insert(work_id.to_string(), Vec::new());
        Ok(TuiLoopEntry {
            id: loop_id.to_string(),
            state: Some(LoopState::new(
                loop_id,
                vec![work_id.to_string()],
                vec![work_id.to_string()],
                dependencies,
            )?),
            diagnostic: None,
        })
    }
}
