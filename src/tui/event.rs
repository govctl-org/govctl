//! Event handling for TUI.

use super::app::{App, View};
use super::data::{DiagnosticsUpdate, load_fast_supplement, spawn_diagnostics_loader};
use super::ui;
use crate::diagnostic::DiagnosticResult;
use crate::load::load_project_with_warnings;
use crossterm::event::{
    self, Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers, MouseButton, MouseEvent,
    MouseEventKind,
};
use ratatui::backend::CrosstermBackend;
use ratatui::layout::Position;
use ratatui::prelude::*;
use std::collections::VecDeque;
use std::io::Stdout;
use std::sync::mpsc;
use std::time::Duration;

const MOUSE_SCROLL_LINES: u16 = 3;
/// Cap burst coalescing per draw so sustained input never starves frames or
/// background diagnostics delivery.
const MAX_COALESCED_EVENTS: usize = 32;

fn is_preview_scroll_event(app: &App, ev: &Event) -> bool {
    if app.show_help || !app.view.is_list() {
        return false;
    }
    match ev {
        Event::Key(key) if key.kind == KeyEventKind::Press => {
            let in_text = app.filter_mode || (app.view == View::Search && app.search_mode);
            !in_text && matches!(key.code, KeyCode::Char('J' | 'K'))
        }
        Event::Mouse(mouse)
            if matches!(
                mouse.kind,
                MouseEventKind::ScrollDown | MouseEventKind::ScrollUp
            ) =>
        {
            let pos = Position::new(mouse.column, mouse.row);
            app.layout
                .preview_area
                .is_some_and(|preview| preview.contains(pos))
        }
        _ => false,
    }
}

pub(super) fn poll_diagnostics(
    app: &mut App,
    diagnostics_rx: &mut Option<mpsc::Receiver<DiagnosticsUpdate>>,
) -> bool {
    let Some(rx) = diagnostics_rx.as_ref() else {
        return false;
    };
    match rx.try_recv() {
        Ok(update) => {
            app.apply_diagnostics(update);
            *diagnostics_rx = None;
            true
        }
        Err(mpsc::TryRecvError::Disconnected) => {
            app.diagnostics_loading = false;
            *diagnostics_rx = None;
            true
        }
        Err(mpsc::TryRecvError::Empty) => false,
    }
}

/// Run the main event loop (event-driven with coalescing; zero idle redraws).
pub fn run_event_loop(
    terminal: &mut Terminal<CrosstermBackend<Stdout>>,
    app: &mut App,
    diagnostics_rx: Option<mpsc::Receiver<DiagnosticsUpdate>>,
) -> DiagnosticResult<()> {
    run_event_loop_with(terminal, app, diagnostics_rx, event::poll, event::read)
}

fn is_click_down(ev: &Event) -> bool {
    matches!(
        ev,
        Event::Mouse(MouseEvent {
            kind: MouseEventKind::Down(_),
            ..
        })
    )
}

struct EventQueueState {
    pending: VecDeque<Event>,
    // Stays true after a view/filter change until the OS input queue actually
    // drains empty once, so any MouseDown already queued against the previous
    // frame (even past MAX_COALESCED_EVENTS) is rejected without starving draws.
    ignore_ready_clicks: bool,
}

impl EventQueueState {
    fn next_event(
        &mut self,
        app: &mut App,
        diagnostics_pending: bool,
        dirty: &mut bool,
        poll_event: &mut impl FnMut(Duration) -> std::io::Result<bool>,
        read_event: &mut impl FnMut() -> std::io::Result<Event>,
    ) -> DiagnosticResult<(Option<Event>, bool)> {
        if let Some(ev) = self.pending.pop_front() {
            return Ok((Some(ev), true));
        }
        if self.ignore_ready_clicks
            && poll_event(Duration::ZERO)
                .map_err(|err| super::terminal_error("poll queued terminal event", err))?
        {
            let ev =
                read_event().map_err(|err| super::terminal_error("read terminal event", err))?;
            return Ok((Some(ev), true));
        }
        // Queue is empty: any subsequent click arrives after the new frame is visible.
        self.ignore_ready_clicks = false;
        if diagnostics_pending {
            if poll_event(Duration::from_millis(80))
                .map_err(|err| super::terminal_error("poll terminal event", err))?
            {
                let ev = read_event()
                    .map_err(|err| super::terminal_error("read terminal event", err))?;
                return Ok((Some(ev), false));
            }
            app.spinner_tick = app.spinner_tick.wrapping_add(1);
            *dirty = true;
            return Ok((None, false));
        }
        let ev = read_event().map_err(|err| super::terminal_error("read terminal event", err))?;
        Ok((Some(ev), false))
    }

    fn process_burst(
        &mut self,
        app: &mut App,
        first_event: Event,
        from_ready_queue: bool,
        dirty: &mut bool,
        poll_event: &mut impl FnMut(Duration) -> std::io::Result<bool>,
        read_event: &mut impl FnMut() -> std::io::Result<Event>,
    ) -> DiagnosticResult<()> {
        let view_before = app.view;
        let filter_before = app.filter_query.clone();
        if !(self.ignore_ready_clicks && from_ready_queue && is_click_down(&first_event))
            && handle_event(app, first_event)
        {
            *dirty = true;
        }
        // Coalesce burst events (e.g. key repeat or wheel scroll) up to a
        // fixed budget so navigation stays responsive without starving
        // frames or diagnostics. Stop early on view/filter changes or when
        // a preview scroll arrives for an unmeasured preview target.
        let mut coalesced = 0usize;
        while !app.should_quit
            && !app.needs_reload
            && app.view == view_before
            && app.filter_query == filter_before
            && coalesced < MAX_COALESCED_EVENTS
        {
            let queued = if let Some(next) = self.pending.pop_front() {
                next
            } else if poll_event(Duration::ZERO)
                .map_err(|err| super::terminal_error("poll queued terminal event", err))?
            {
                read_event()
                    .map_err(|err| super::terminal_error("read queued terminal event", err))?
            } else {
                self.ignore_ready_clicks = false;
                break;
            };
            if self.ignore_ready_clicks && is_click_down(&queued) {
                coalesced += 1;
                continue;
            }
            if is_preview_scroll_event(app, &queued) {
                let current_target = app.selected_preview_target();
                if app.preview_target != current_target {
                    self.pending.push_front(queued);
                    break;
                }
            }
            if handle_event(app, queued) {
                *dirty = true;
            }
            coalesced += 1;
        }
        if !app.should_quit
            && !app.needs_reload
            && (app.view != view_before || app.filter_query != filter_before)
        {
            self.pending.retain(|ev| !is_click_down(ev));
            self.ignore_ready_clicks = true;
        }
        Ok(())
    }
}

fn run_event_loop_with<B: Backend>(
    terminal: &mut Terminal<B>,
    app: &mut App,
    mut diagnostics_rx: Option<mpsc::Receiver<DiagnosticsUpdate>>,
    mut poll_event: impl FnMut(Duration) -> std::io::Result<bool>,
    mut read_event: impl FnMut() -> std::io::Result<Event>,
) -> DiagnosticResult<()>
where
    B::Error: std::fmt::Display,
{
    let mut dirty = true;
    let mut queue = EventQueueState {
        pending: VecDeque::new(),
        ignore_ready_clicks: false,
    };
    loop {
        if poll_diagnostics(app, &mut diagnostics_rx) {
            dirty = true;
        }
        if app.needs_reload {
            reload_project(app, &mut diagnostics_rx);
            dirty = true;
        }
        if dirty {
            terminal
                .draw(|frame| ui::draw(frame, app))
                .map_err(|err| super::terminal_error("draw TUI frame", err))?;
            dirty = false;
        }
        if app.should_quit {
            break;
        }

        let (first_event, from_ready_queue) = queue.next_event(
            app,
            diagnostics_rx.is_some(),
            &mut dirty,
            &mut poll_event,
            &mut read_event,
        )?;
        if let Some(ev) = first_event {
            queue.process_burst(
                app,
                ev,
                from_ready_queue,
                &mut dirty,
                &mut poll_event,
                &mut read_event,
            )?;
        }
        if app.should_quit {
            break;
        }
    }
    Ok(())
}

fn reload_project(app: &mut App, diagnostics_rx: &mut Option<mpsc::Receiver<DiagnosticsUpdate>>) {
    let config = app.config.clone();
    match load_project_with_warnings(&config) {
        Ok(loaded) => {
            let supplement = load_fast_supplement(&config, &loaded.index);
            app.apply_reload(loaded.index, supplement);
            if !app.search_query.trim().is_empty() {
                app.submit_search();
            }
            *diagnostics_rx = Some(spawn_diagnostics_loader(config));
        }
        Err(diagnostics) => {
            app.apply_reload_error(diagnostics);
            *diagnostics_rx = None;
        }
    }
}

pub(super) fn handle_event(app: &mut App, ev: Event) -> bool {
    match ev {
        Event::Key(key) => {
            if key.kind != KeyEventKind::Press {
                return false;
            }
            handle_key(app, key);
            true
        }
        Event::Mouse(mouse) => handle_mouse(app, mouse),
        Event::Resize(_, _) => true,
        _ => false,
    }
}

pub(super) fn handle_mouse(app: &mut App, mouse: MouseEvent) -> bool {
    let pos = Position::new(mouse.column, mouse.row);
    if app.show_help {
        if matches!(mouse.kind, MouseEventKind::Down(MouseButton::Left))
            && app
                .layout
                .help_popup
                .is_some_and(|popup| !popup.contains(pos))
        {
            app.show_help = false;
            return true;
        }
        return false;
    }

    match mouse.kind {
        MouseEventKind::Down(MouseButton::Left) => handle_mouse_click(app, pos),
        MouseEventKind::ScrollDown => {
            if app.view.is_list()
                && app
                    .layout
                    .preview_area
                    .is_some_and(|preview| preview.contains(pos))
            {
                app.preview_scroll_down();
                return true;
            }
            match app.view {
                view if view.is_list() => app.select_next(),
                View::RfcDetail(_) => app.clause_next(),
                View::LoopDetail(_) => app.loop_item_next(),
                View::AdrDetail(_)
                | View::WorkDetail(_)
                | View::GuardDetail(_)
                | View::ConformanceDetail(_)
                | View::ClauseDetail(_, _) => app.scroll_down_by(MOUSE_SCROLL_LINES),
                View::Dashboard => return false,
                _ => return false,
            }
            true
        }
        MouseEventKind::ScrollUp => {
            if app.view.is_list()
                && app
                    .layout
                    .preview_area
                    .is_some_and(|preview| preview.contains(pos))
            {
                app.preview_scroll_up();
                return true;
            }
            match app.view {
                view if view.is_list() => app.select_prev(),
                View::RfcDetail(_) => app.clause_prev(),
                View::LoopDetail(_) => app.loop_item_prev(),
                View::AdrDetail(_)
                | View::WorkDetail(_)
                | View::GuardDetail(_)
                | View::ConformanceDetail(_)
                | View::ClauseDetail(_, _) => app.scroll_up_by(MOUSE_SCROLL_LINES),
                View::Dashboard => return false,
                _ => return false,
            }
            true
        }
        _ => false,
    }
}

fn handle_mouse_click(app: &mut App, pos: Position) -> bool {
    if let Some((_, target)) = app
        .layout
        .tabs
        .iter()
        .find(|(rect, _)| rect.contains(pos))
        .copied()
    {
        app.go_to(target);
        if target == View::Search {
            app.enter_search_mode();
        }
        return true;
    }

    if app.view == View::Dashboard
        && let Some((_, target)) = app
            .layout
            .dashboard_targets
            .iter()
            .find(|(rect, _)| rect.contains(pos))
            .copied()
    {
        app.go_to(target);
        if target == View::Search {
            app.enter_search_mode();
        }
        return true;
    }

    if app.view.is_list()
        && let Some(body) = app.layout.list_body
        && body.contains(pos)
    {
        let idx = app.layout.list_scroll_offset + (pos.y - body.y) as usize;
        if idx < app.list_len() {
            if app.selected == idx && app.view.selection_opens_detail() {
                app.enter_detail();
            } else {
                app.select_index(idx);
            }
            return true;
        }
    }

    false
}

pub(super) fn handle_key(app: &mut App, key: KeyEvent) {
    if key.kind != KeyEventKind::Press {
        return;
    }

    if matches!(key.code, KeyCode::Char('?')) {
        app.show_help = !app.show_help;
        return;
    }

    if app.show_help {
        if matches!(key.code, KeyCode::Esc) {
            app.show_help = false;
        }
        return;
    }

    let in_text_input = (app.view.is_standard_list() && app.filter_mode)
        || (app.view == View::Search && (app.search_mode || app.filter_mode));
    if !in_text_input && handle_global_shortcut(app, key) {
        return;
    }

    match app.view {
        View::Dashboard => handle_dashboard_keys(app, key),
        view if view.is_standard_list() => {
            if app.filter_mode {
                handle_filter_input(app, key);
            } else {
                handle_list_keys(app, key);
            }
        }
        View::Search => {
            if app.search_mode {
                handle_search_input(app, key);
            } else if app.filter_mode {
                handle_filter_input(app, key);
            } else {
                handle_search_keys(app, key);
            }
        }
        View::LoopDetail(_) => handle_loop_detail_keys(app, key),
        View::RfcDetail(_) => handle_rfc_detail_keys(app, key),
        View::AdrDetail(_)
        | View::WorkDetail(_)
        | View::GuardDetail(_)
        | View::ConformanceDetail(_)
        | View::ClauseDetail(_, _) => {
            handle_detail_keys(app, key);
        }
        _ => unreachable!("every view has a declared input mode"),
    }
}

fn handle_global_shortcut(app: &mut App, key: KeyEvent) -> bool {
    if is_ctrl(&key) {
        return false;
    }
    match key.code {
        KeyCode::Char('0') => app.go_to(View::Dashboard),
        KeyCode::Char('1') => app.go_to(View::RfcList),
        KeyCode::Char('2') => app.go_to(View::ClauseList),
        KeyCode::Char('3') => app.go_to(View::AdrList),
        KeyCode::Char('4') => app.go_to(View::WorkList),
        KeyCode::Char('5') => app.go_to(View::GuardList),
        KeyCode::Char('6') => {
            app.go_to(View::Search);
            app.enter_search_mode();
        }
        KeyCode::Char('7') => app.go_to(View::LoopList),
        KeyCode::Char('8') => app.go_to(View::DiagnosticList),
        KeyCode::Char('9') => app.go_to(View::ReleaseList),
        KeyCode::Char('R') => app.request_reload(),
        _ => return false,
    }
    true
}

fn is_ctrl(key: &KeyEvent) -> bool {
    key.modifiers.contains(KeyModifiers::CONTROL)
}

fn handle_dashboard_keys(app: &mut App, key: KeyEvent) {
    match key.code {
        KeyCode::Char('q') => app.should_quit = true,
        // Implements [[RFC-0007:C-COCKPIT-VIEWS]]: dashboard entry point.
        KeyCode::Char('r') => app.go_to(View::RfcList),
        // Implements [[RFC-0007:C-COCKPIT-VIEWS]]: dashboard entry point.
        KeyCode::Char('c') => app.go_to(View::ClauseList),
        // Implements [[RFC-0007:C-COCKPIT-VIEWS]]: dashboard entry point.
        KeyCode::Char('a') => app.go_to(View::AdrList),
        // Implements [[RFC-0007:C-COCKPIT-VIEWS]]: dashboard entry point.
        KeyCode::Char('w') => app.go_to(View::WorkList),
        // Implements [[RFC-0007:C-COCKPIT-VIEWS]]: dashboard entry point.
        KeyCode::Char('g') => app.go_to(View::GuardList),
        // Implements [[RFC-0007:C-CONFORMANCE-VIEWS]]: dashboard entry point.
        KeyCode::Char('x') => app.go_to(View::ConformanceList),
        // Implements [[RFC-0007:C-SEARCH]]: enter search with single-focus input.
        KeyCode::Char('s') => {
            app.go_to(View::Search);
            app.enter_search_mode();
        }
        // Implements [[RFC-0007:C-LOOP-VIEWS]]: dashboard entry point.
        KeyCode::Char('l') => app.go_to(View::LoopList),
        // Implements [[RFC-0007:C-DIAGNOSTICS]]: dashboard entry point.
        KeyCode::Char('d') => app.go_to(View::DiagnosticList),
        // Implements [[RFC-0007:C-COCKPIT-VIEWS]]: dashboard entry point.
        KeyCode::Char('t') => app.go_to(View::TagList),
        KeyCode::Esc => app.should_quit = true,
        _ => {}
    }
}

fn handle_list_keys(app: &mut App, key: KeyEvent) {
    match key.code {
        KeyCode::Char('q') => app.should_quit = true,
        KeyCode::Char('j') | KeyCode::Down => app.select_next(),
        KeyCode::Char('k') | KeyCode::Up => app.select_prev(),
        KeyCode::Char('J') => app.preview_scroll_down(),
        KeyCode::Char('K') => app.preview_scroll_up(),
        KeyCode::Char('P') => app.toggle_preview(),
        KeyCode::Char('g') | KeyCode::Home => app.select_top(),
        KeyCode::Char('G') | KeyCode::End => app.select_bottom(),
        KeyCode::Char('d') if is_ctrl(&key) => app.select_half_page_down(),
        KeyCode::Char('u') if is_ctrl(&key) => app.select_half_page_up(),
        KeyCode::PageDown => app.select_half_page_down(),
        KeyCode::PageUp => app.select_half_page_up(),
        KeyCode::Char('n') if app.filter_active() => app.select_next(),
        KeyCode::Char('p') if app.filter_active() => app.select_prev(),
        KeyCode::Enter | KeyCode::Char('l') | KeyCode::Right => app.enter_detail(),
        KeyCode::Esc | KeyCode::Char('h') | KeyCode::Left | KeyCode::Backspace => app.go_back(),
        // Implements [[RFC-0003:C-FILTER]]
        KeyCode::Char('/') => {
            app.clear_filter();
            app.enter_filter_mode();
        }
        _ => {}
    }
}

fn handle_search_keys(app: &mut App, key: KeyEvent) {
    match key.code {
        KeyCode::Char('q') => app.should_quit = true,
        KeyCode::Char('j') | KeyCode::Down => app.select_next(),
        KeyCode::Char('k') | KeyCode::Up => app.select_prev(),
        KeyCode::Char('J') => app.preview_scroll_down(),
        KeyCode::Char('K') => app.preview_scroll_up(),
        KeyCode::Char('P') => app.toggle_preview(),
        KeyCode::Char('g') | KeyCode::Home => app.select_top(),
        KeyCode::Char('G') | KeyCode::End => app.select_bottom(),
        KeyCode::Char('d') if is_ctrl(&key) => app.select_half_page_down(),
        KeyCode::Char('u') if is_ctrl(&key) => app.select_half_page_up(),
        KeyCode::PageDown => app.select_half_page_down(),
        KeyCode::PageUp => app.select_half_page_up(),
        // Implements [[RFC-0007:C-SEARCH]]: selected result opens contextual detail.
        KeyCode::Enter | KeyCode::Char('l') | KeyCode::Right => app.enter_detail(),
        // Implements [[RFC-0007:C-SEARCH]]: search keeps a single focused input mode.
        KeyCode::Char('/') | KeyCode::Char('e') => app.enter_search_mode(),
        // Implements [[RFC-0007:C-HUMAN-UX]]: keyboard-only return navigation.
        KeyCode::Esc | KeyCode::Char('h') | KeyCode::Left | KeyCode::Backspace => app.go_back(),
        _ => {}
    }
}

fn handle_search_input(app: &mut App, key: KeyEvent) {
    match key.code {
        // Implements [[RFC-0007:C-HUMAN-UX]]: leave focused input without mutating state.
        KeyCode::Esc => app.exit_search_mode(),
        // Implements [[RFC-0007:C-SEARCH]]: submit query through the CLI search contract.
        KeyCode::Enter => {
            app.exit_search_mode();
            app.submit_search();
        }
        KeyCode::Backspace => app.pop_search_char(),
        KeyCode::Char(ch) => app.push_search_char(ch),
        _ => {}
    }
}

fn handle_rfc_detail_keys(app: &mut App, key: KeyEvent) {
    match key.code {
        KeyCode::Char('q') => app.should_quit = true,
        KeyCode::Char('j') | KeyCode::Down => app.clause_next(),
        KeyCode::Char('k') | KeyCode::Up => app.clause_prev(),
        KeyCode::Char('[') => app.detail_prev(),
        KeyCode::Char(']') => app.detail_next(),
        // Implements [[RFC-0007:C-COCKPIT-VIEWS]]: browse from RFC to clause detail.
        KeyCode::Enter | KeyCode::Char('l') | KeyCode::Right => app.enter_clause_detail(),
        // Implements [[RFC-0007:C-HUMAN-UX]]: keyboard-only return navigation.
        KeyCode::Esc | KeyCode::Char('h') | KeyCode::Left | KeyCode::Backspace => app.go_back(),
        _ => {}
    }
}

fn handle_detail_keys(app: &mut App, key: KeyEvent) {
    match key.code {
        KeyCode::Char('q') => app.should_quit = true,
        KeyCode::Char('j') | KeyCode::Down => app.scroll_down(),
        KeyCode::Char('k') | KeyCode::Up => app.scroll_up(),
        KeyCode::Char('g') | KeyCode::Home => app.scroll_top(),
        KeyCode::Char('G') | KeyCode::End => app.scroll_bottom(),
        KeyCode::Char('d') if is_ctrl(&key) => app.scroll_half_page_down(),
        KeyCode::Char('u') if is_ctrl(&key) => app.scroll_half_page_up(),
        KeyCode::PageDown | KeyCode::Char(' ') => app.scroll_page_down(),
        KeyCode::PageUp | KeyCode::Char('b') => app.scroll_page_up(),
        KeyCode::Char('[') => app.detail_prev(),
        KeyCode::Char(']') => app.detail_next(),
        // Implements [[RFC-0007:C-HUMAN-UX]]: keyboard-only return navigation.
        KeyCode::Esc | KeyCode::Char('h') | KeyCode::Left | KeyCode::Backspace => app.go_back(),
        _ => {}
    }
}

fn handle_loop_detail_keys(app: &mut App, key: KeyEvent) {
    match key.code {
        KeyCode::Char('q') => app.should_quit = true,
        // Implements [[RFC-0007:C-LOOP-DAG]]: selection changes preserve DAG context.
        KeyCode::Char('j') | KeyCode::Down => app.loop_item_next(),
        // Implements [[RFC-0007:C-LOOP-DAG]]: selection changes preserve DAG context.
        KeyCode::Char('k') | KeyCode::Up => app.loop_item_prev(),
        // Implements [[RFC-0007:C-HUMAN-UX]]: keyboard-only return navigation.
        KeyCode::Esc | KeyCode::Char('h') | KeyCode::Left | KeyCode::Backspace => app.go_back(),
        _ => {}
    }
}

fn handle_filter_input(app: &mut App, key: KeyEvent) {
    match key.code {
        // Implements [[RFC-0003:C-FILTER]]
        KeyCode::Esc => {
            app.clear_filter();
            app.exit_filter_mode();
        }
        KeyCode::Enter => app.exit_filter_mode(),
        KeyCode::Backspace => app.pop_filter_char(),
        KeyCode::Char(ch) => app.push_filter_char(ch),
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{
        ClauseEntry, ClauseKind, ClauseSpec, ClauseStatus, ProjectIndex, RfcIndex, RfcPhase,
        RfcSpec, RfcStatus, WorkItemContent, WorkItemEntry, WorkItemMeta, WorkItemSpec,
        WorkItemStatus, WorkItemVerification,
    };
    use std::path::PathBuf;

    #[test]
    fn handle_key_routes_dashboard_and_help_overlay() {
        let mut app = App::new(ProjectIndex::default());

        handle_key(&mut app, key(KeyCode::Char('s')));
        assert_eq!(app.view, View::Search);
        assert!(app.search_mode);

        handle_key(&mut app, key(KeyCode::Char('?')));
        assert!(app.show_help);
        handle_key(&mut app, key(KeyCode::Char('q')));
        assert!(!app.should_quit);
        handle_key(&mut app, key(KeyCode::Esc));
        assert!(!app.show_help);

        app.view = View::Dashboard;
        handle_key(&mut app, key(KeyCode::Char('x')));
        assert_eq!(app.view, View::ConformanceList);
    }

    #[test]
    fn handle_key_routes_list_filter_and_selection() {
        let mut app = App::new(project_index());
        app.go_to(View::WorkList);

        handle_key(&mut app, key(KeyCode::Char('j')));
        assert_eq!(app.selected, 1);
        handle_key(&mut app, key(KeyCode::Char('g')));
        assert_eq!(app.selected, 0);
        handle_key(&mut app, key(KeyCode::Char('G')));
        assert_eq!(app.selected, 1);
        handle_key(&mut app, key(KeyCode::Char('/')));
        assert!(app.filter_mode);
        handle_key(&mut app, key(KeyCode::Char('a')));
        assert_eq!(app.filter_query, "a");
        handle_key(&mut app, key(KeyCode::Backspace));
        assert!(app.filter_query.is_empty());
        handle_key(&mut app, key(KeyCode::Enter));
        assert!(!app.filter_mode);
        handle_key(&mut app, key(KeyCode::Enter));
        assert_eq!(app.view, View::WorkDetail(1));
    }

    #[test]
    fn handle_key_routes_search_modes() {
        let mut app = App::new(ProjectIndex::default());
        app.go_to(View::Search);

        handle_key(&mut app, key(KeyCode::Char('e')));
        assert!(app.search_mode);
        handle_key(&mut app, key(KeyCode::Char('r')));
        handle_key(&mut app, key(KeyCode::Char('f')));
        assert_eq!(app.search_query, "rf");
        handle_key(&mut app, key(KeyCode::Backspace));
        assert_eq!(app.search_query, "r");
        handle_key(&mut app, key(KeyCode::Esc));
        assert!(!app.search_mode);
        handle_key(&mut app, key(KeyCode::Esc));
        assert_eq!(app.view, View::Dashboard);
    }

    #[test]
    fn handle_key_routes_detail_loop_and_rfc_detail_keys() {
        let mut app = App::new(project_index());
        app.view = View::WorkDetail(0);
        app.content_height = 6;

        handle_key(&mut app, key(KeyCode::Char('j')));
        assert_eq!(app.scroll, 1);
        handle_key(&mut app, ctrl_key(KeyCode::Char('d')));
        assert_eq!(app.scroll, 4);
        handle_key(&mut app, key(KeyCode::Esc));
        assert_eq!(app.view, View::WorkList);

        app.view = View::RfcDetail(0);
        handle_key(&mut app, key(KeyCode::Enter));
        assert_eq!(app.view, View::ClauseDetail(0, 0));
    }

    fn key(code: KeyCode) -> KeyEvent {
        KeyEvent::new(code, KeyModifiers::NONE)
    }

    fn ctrl_key(code: KeyCode) -> KeyEvent {
        KeyEvent::new(code, KeyModifiers::CONTROL)
    }

    fn project_index() -> ProjectIndex {
        ProjectIndex {
            rfcs: vec![RfcIndex {
                rfc: RfcSpec {
                    rfc_id: "RFC-0001".to_string(),
                    title: "RFC".to_string(),
                    version: "0.1.0".to_string(),
                    status: RfcStatus::Normative,
                    phase: RfcPhase::Impl,
                    owners: vec![],
                    created: "2026-06-07".to_string(),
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
                        title: "Clause".to_string(),
                        kind: ClauseKind::Normative,
                        status: ClauseStatus::Active,
                        text: "Clause text".to_string(),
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
            work_items: vec![
                work_item("WI-2026-06-07-001", "Alpha"),
                work_item("WI-2026-06-07-002", "Beta"),
            ],
            conformance_cases: vec![],
        }
    }

    fn work_item(id: &str, title: &str) -> WorkItemEntry {
        WorkItemEntry {
            spec: WorkItemSpec {
                govctl: WorkItemMeta::new(id, title, WorkItemStatus::Active),
                content: WorkItemContent::default(),
                verification: WorkItemVerification::default(),
            },
            path: PathBuf::from(format!("gov/work/{id}.toml")),
        }
    }

    #[test]
    fn global_shortcuts_jump_views_and_respect_text_input_mode() {
        let mut app = App::new(project_index());
        app.go_to(View::WorkList);

        handle_key(&mut app, key(KeyCode::Char('1')));
        assert_eq!(app.view, View::RfcList);
        handle_key(&mut app, key(KeyCode::Char('0')));
        assert_eq!(app.view, View::Dashboard);
        handle_key(&mut app, key(KeyCode::Char('R')));
        assert!(app.needs_reload);

        // Inside filter input, digits append to the filter instead of switching views.
        app.go_to(View::WorkList);
        handle_key(&mut app, key(KeyCode::Char('/')));
        handle_key(&mut app, key(KeyCode::Char('1')));
        assert_eq!(app.view, View::WorkList);
        assert_eq!(app.filter_query, "1");
    }

    #[test]
    fn detail_navigation_supports_bounds_paging_and_siblings() {
        let mut app = App::new(project_index());
        app.content_height = 20;
        app.view = View::WorkDetail(0);

        handle_key(&mut app, key(KeyCode::Char('G')));
        assert_eq!(app.scroll, u16::MAX);
        handle_key(&mut app, key(KeyCode::Char('g')));
        assert_eq!(app.scroll, 0);
        handle_key(&mut app, key(KeyCode::Char(' ')));
        assert_eq!(app.scroll, 20);
        handle_key(&mut app, key(KeyCode::Char('b')));
        assert_eq!(app.scroll, 0);

        handle_key(&mut app, key(KeyCode::Char(']')));
        assert_eq!(app.view, View::WorkDetail(1));
        handle_key(&mut app, key(KeyCode::Char('[')));
        assert_eq!(app.view, View::WorkDetail(0));
        handle_key(&mut app, key(KeyCode::Char('h')));
        assert_eq!(app.view, View::WorkList);
    }

    #[test]
    fn mouse_wheel_resize_and_preview_controls_work() {
        let mut app = App::new(project_index());
        app.go_to(View::WorkList);

        let wheel = |kind| {
            Event::Mouse(MouseEvent {
                kind,
                column: 0,
                row: 0,
                modifiers: KeyModifiers::NONE,
            })
        };
        assert!(handle_event(&mut app, wheel(MouseEventKind::ScrollDown)));
        assert_eq!(app.selected, 1);
        assert!(handle_event(&mut app, wheel(MouseEventKind::ScrollUp)));
        assert_eq!(app.selected, 0);
        assert!(handle_event(&mut app, Event::Resize(140, 40)));

        handle_key(&mut app, key(KeyCode::Char('J')));
        assert_eq!(app.preview_scroll, 3);
        handle_key(&mut app, key(KeyCode::Char('K')));
        assert_eq!(app.preview_scroll, 0);
        handle_key(&mut app, key(KeyCode::Char('P')));
        assert!(!app.preview_enabled);

        app.view = View::WorkDetail(0);
        assert!(handle_event(&mut app, wheel(MouseEventKind::ScrollDown)));
        assert_eq!(app.scroll, MOUSE_SCROLL_LINES);
        assert!(handle_event(&mut app, wheel(MouseEventKind::ScrollUp)));
        assert_eq!(app.scroll, 0);
    }

    #[test]
    fn mouse_clicks_switch_tabs_dashboard_rows_list_rows_and_close_help() {
        let mut app = App::new(project_index());
        let click = |col, row| {
            Event::Mouse(MouseEvent {
                kind: MouseEventKind::Down(MouseButton::Left),
                column: col,
                row,
                modifiers: KeyModifiers::NONE,
            })
        };
        let wheel = |kind, col, row| {
            Event::Mouse(MouseEvent {
                kind,
                column: col,
                row,
                modifiers: KeyModifiers::NONE,
            })
        };

        // Click a header tab to switch views.
        app.layout
            .tabs
            .push((Rect::new(12, 1, 8, 1), View::WorkList));
        assert!(handle_event(&mut app, click(14, 1)));
        assert_eq!(app.view, View::WorkList);

        // Click a dashboard target to jump into Search.
        app.go_to(View::Dashboard);
        app.layout
            .dashboard_targets
            .push((Rect::new(2, 14, 30, 1), View::Search));
        assert!(handle_event(&mut app, click(5, 14)));
        assert_eq!(app.view, View::Search);
        assert!(app.search_mode);

        // Click row 1 in WorkList selects it; clicking it again opens detail.
        app.go_to(View::WorkList);
        app.layout.list_body = Some(Rect::new(1, 6, 60, 10));
        app.layout.preview_area = Some(Rect::new(64, 6, 70, 10));
        assert!(handle_event(&mut app, click(5, 7)));
        assert_eq!(app.selected, 1);
        assert_eq!(app.view, View::WorkList);

        // Wheel over preview scrolls preview pane instead of moving selection.
        assert!(handle_event(
            &mut app,
            wheel(MouseEventKind::ScrollDown, 70, 8)
        ));
        assert_eq!(app.preview_scroll, 3);
        assert_eq!(app.selected, 1);
        assert!(handle_event(
            &mut app,
            wheel(MouseEventKind::ScrollUp, 70, 8)
        ));
        assert_eq!(app.preview_scroll, 0);

        // Clicking the already-selected row opens its detail view.
        assert!(handle_event(&mut app, click(5, 7)));
        assert_eq!(app.view, View::WorkDetail(1));

        // Clicking outside the help popup dismisses it.
        app.show_help = true;
        app.layout.help_popup = Some(Rect::new(20, 5, 60, 14));
        assert!(!handle_event(&mut app, click(30, 8)));
        assert!(app.show_help);
        assert!(handle_event(&mut app, click(1, 1)));
        assert!(!app.show_help);
    }

    #[test]
    fn poll_diagnostics_and_all_global_and_sibling_paths_work() {
        let mut app = App::new(project_index());
        app.diagnostics_loading = true;
        let (tx, rx) = mpsc::channel();
        let mut slot = Some(rx);
        assert!(!poll_diagnostics(&mut app, &mut slot));
        let _ = tx.send(DiagnosticsUpdate {
            diagnostics: vec![],
            summary: crate::cmd::check::CheckSummary::default(),
        });
        assert!(poll_diagnostics(&mut app, &mut slot));
        assert!(!app.diagnostics_loading);
        assert!(slot.is_none());

        // Disconnected sender also clears diagnostics_loading.
        let (tx2, rx2) = mpsc::channel::<DiagnosticsUpdate>();
        drop(tx2);
        app.diagnostics_loading = true;
        let mut slot2 = Some(rx2);
        assert!(poll_diagnostics(&mut app, &mut slot2));
        assert!(!app.diagnostics_loading);

        // Global 0-9 shortcuts cover every primary view.
        for (ch, expected) in [
            ('1', View::RfcList),
            ('2', View::ClauseList),
            ('3', View::AdrList),
            ('4', View::WorkList),
            ('5', View::GuardList),
            ('6', View::Search),
            ('7', View::LoopList),
            ('8', View::DiagnosticList),
            ('9', View::ReleaseList),
            ('0', View::Dashboard),
        ] {
            app.exit_search_mode();
            handle_key(&mut app, key(KeyCode::Char(ch)));
            assert_eq!(app.view, expected);
        }

        // RFC detail sibling & clause navigation.
        app.view = View::RfcDetail(0);
        handle_key(&mut app, key(KeyCode::Char('l')));
        assert_eq!(app.view, View::ClauseDetail(0, 0));
        handle_key(&mut app, key(KeyCode::Char('[')));
        handle_key(&mut app, key(KeyCode::Char(']')));
        handle_key(&mut app, key(KeyCode::Backspace));
        assert_eq!(app.view, View::RfcDetail(0));
    }

    #[test]
    fn event_loop_with_coalesces_events_advances_spinner_and_reloads()
    -> Result<(), Box<dyn std::error::Error>> {
        use ratatui::backend::TestBackend;
        use std::collections::VecDeque;

        let temp_dir = tempfile::tempdir()?;
        let gov_root = temp_dir.path().join("gov");
        std::fs::create_dir_all(&gov_root)?;
        let config = crate::config::Config {
            gov_root,
            governed: true,
            ..crate::config::Config::default()
        };

        let mut app = App::with_project_fast(config, project_index());
        let (tx, rx) = mpsc::channel();
        let mut backend = Terminal::new(TestBackend::new(100, 20))?;

        // Script:
        // 1. Poll times out once while diagnostics pending -> spinner ticks, then tx delivers update.
        // 2. Next read returns '4' (WorkList) with queued 'j' coalesced in the same frame.
        // 3. Next read returns 'R' (reload project from disk).
        // 4. Next read returns 'q' (quit).
        let queue = std::cell::RefCell::new(VecDeque::from([
            Event::Key(key(KeyCode::Char('4'))),
            Event::Key(key(KeyCode::Char('j'))),
            Event::Key(key(KeyCode::Char('R'))),
            Event::Key(key(KeyCode::Char('q'))),
        ]));
        let mut poll_calls = 0usize;
        let mut tx_opt = Some(tx);

        run_event_loop_with(
            &mut backend,
            &mut app,
            Some(rx),
            |timeout| {
                poll_calls += 1;
                if timeout > Duration::ZERO {
                    if poll_calls == 1 {
                        return Ok(false);
                    }
                    if let Some(sender) = tx_opt.take() {
                        let _ = sender.send(DiagnosticsUpdate {
                            diagnostics: vec![],
                            summary: crate::cmd::check::CheckSummary::default(),
                        });
                    }
                    return Ok(!queue.borrow().is_empty());
                }
                // Coalesce only the immediate queued 'j' right after '4'.
                Ok(matches!(
                    queue.borrow().front(),
                    Some(Event::Key(k)) if k.code == KeyCode::Char('j')
                ))
            },
            || {
                Ok(queue
                    .borrow_mut()
                    .pop_front()
                    .unwrap_or_else(|| Event::Key(key(KeyCode::Char('q')))))
            },
        )?;

        assert!(app.should_quit);
        assert!(app.spinner_tick >= 1);
        assert_eq!(app.view, View::WorkList);

        // Also cover reload_project error path when an artifact dir is unreadable.
        let bad_gov = temp_dir.path().join("broken-gov");
        std::fs::create_dir_all(&bad_gov)?;
        std::fs::write(bad_gov.join("rfc"), "not a directory")?;
        let mut bad_app = App::new(ProjectIndex::default());
        bad_app.config.gov_root = bad_gov;
        let mut bad_rx = None;
        reload_project(&mut bad_app, &mut bad_rx);
        assert!(!bad_app.diagnostics_loading);
        assert!(!bad_app.supplement.diagnostics.is_empty());
        Ok(())
    }

    #[test]
    fn queued_enter_g_k_clamps_to_rendered_detail_max_before_stepping_up()
    -> Result<(), Box<dyn std::error::Error>> {
        use ratatui::backend::TestBackend;
        use std::collections::VecDeque;

        let mut idx = project_index();
        idx.work_items[0].spec.content.description = (1..=30)
            .map(|n| format!("Line {n} of work item details."))
            .collect::<Vec<_>>()
            .join("\n");
        let mut app = App::new(idx);
        app.go_to(View::WorkList);

        let mut terminal = Terminal::new(TestBackend::new(80, 14))?;
        let queue = std::cell::RefCell::new(VecDeque::from([
            Event::Key(key(KeyCode::Enter)),
            Event::Key(key(KeyCode::Char('G'))),
            Event::Key(key(KeyCode::Char('k'))),
            Event::Key(key(KeyCode::Char('q'))),
        ]));

        run_event_loop_with(
            &mut terminal,
            &mut app,
            None,
            |_| Ok(!queue.borrow().is_empty()),
            || {
                Ok(queue
                    .borrow_mut()
                    .pop_front()
                    .unwrap_or_else(|| Event::Key(key(KeyCode::Char('q')))))
            },
        )?;

        assert_eq!(app.view, View::WorkDetail(0));
        assert!(app.detail_max_scroll > 5);
        assert_eq!(app.scroll, app.detail_max_scroll - 1);
        Ok(())
    }

    #[test]
    fn queued_preview_scroll_measures_new_target_and_filter_esc_blocks_stale_click()
    -> Result<(), Box<dyn std::error::Error>> {
        use ratatui::backend::TestBackend;
        use std::collections::VecDeque;

        // 1. Wide RFC list: second RFC has 3 clauses (max_scroll = 2).
        // Queue j, J, J, K -> must measure new preview before applying J/J/K -> final offset 0.
        let mut idx = project_index();
        let make_clause = |id: &str| ClauseEntry {
            spec: ClauseSpec {
                clause_id: id.to_string(),
                title: id.to_string(),
                kind: ClauseKind::Normative,
                status: ClauseStatus::Active,
                text: "body".to_string(),
                since: None,
                tags: vec![],
                links: vec![],
                superseded_by: None,
                anchors: vec![],
            },
            path: PathBuf::from(format!("gov/rfc/RFC-0002/clauses/{id}.toml")),
        };
        idx.rfcs.push(RfcIndex {
            rfc: RfcSpec {
                rfc_id: "RFC-0002".to_string(),
                title: "Second RFC".to_string(),
                version: "1.0.0".to_string(),
                status: RfcStatus::Normative,
                phase: RfcPhase::Impl,
                owners: vec!["@test".to_string()],
                created: "2026-01-01".to_string(),
                updated: None,
                supersedes: None,
                refs: vec![],
                tags: vec![],
                links: vec![],
                sections: vec![],
                changelog: vec![],
                signature: None,
            },
            clauses: vec![make_clause("C-1"), make_clause("C-2"), make_clause("C-3")],
            path: PathBuf::from("gov/rfc/RFC-0002/rfc.toml"),
        });

        let mut app = App::new(idx);
        app.go_to(View::RfcList);
        let mut terminal = Terminal::new(TestBackend::new(140, 22))?;
        let queue = std::cell::RefCell::new(VecDeque::from([
            Event::Key(key(KeyCode::Char('j'))),
            Event::Key(key(KeyCode::Char('J'))),
            Event::Key(key(KeyCode::Char('J'))),
            Event::Key(key(KeyCode::Char('K'))),
            Event::Key(key(KeyCode::Char('q'))),
        ]));
        run_event_loop_with(
            &mut terminal,
            &mut app,
            None,
            |_| Ok(!queue.borrow().is_empty()),
            || {
                Ok(queue
                    .borrow_mut()
                    .pop_front()
                    .unwrap_or_else(|| Event::Key(key(KeyCode::Char('q')))))
            },
        )?;
        assert_eq!(app.selected, 1);
        assert_eq!(app.preview_max_scroll, 2);
        assert_eq!(app.preview_scroll, 0);

        // 2. Filtered WorkList through run_event_loop_with: Esc clears filter and
        // discards a stale click already queued against Beta's displayed row so
        // redrawing [Alpha, Beta] does not open Alpha.
        let mut app = App::new(project_index());
        app.go_to(View::WorkList);
        app.enter_filter_mode();
        app.push_filter_char('b');
        app.push_filter_char('e');
        let mut terminal = Terminal::new(TestBackend::new(100, 20))?;
        terminal.draw(|frame| ui::draw(frame, &mut app))?;
        let body = app.layout.list_body.ok_or("missing list_body")?;
        let mouse_up = Event::Mouse(MouseEvent {
            kind: MouseEventKind::Up(MouseButton::Left),
            column: body.x + 2,
            row: body.y,
            modifiers: KeyModifiers::NONE,
        });
        let click_row0 = Event::Mouse(MouseEvent {
            kind: MouseEventKind::Down(MouseButton::Left),
            column: body.x + 2,
            row: body.y,
            modifiers: KeyModifiers::NONE,
        });
        let mut stale_events = VecDeque::new();
        stale_events.push_back(Event::Key(key(KeyCode::Esc)));
        // Interleave more than MAX_COALESCED_EVENTS (32) MouseUp events before
        // the queued click so the click sits well beyond a single drain budget.
        for _ in 0..40 {
            stale_events.push_back(mouse_up.clone());
        }
        stale_events.push_back(click_row0);
        stale_events.push_back(Event::Key(key(KeyCode::Char('q'))));
        let queue2 = std::cell::RefCell::new(stale_events);
        run_event_loop_with(
            &mut terminal,
            &mut app,
            None,
            |_| Ok(!queue2.borrow().is_empty()),
            || {
                Ok(queue2
                    .borrow_mut()
                    .pop_front()
                    .unwrap_or_else(|| Event::Key(key(KeyCode::Char('q')))))
            },
        )?;
        assert_eq!(app.view, View::WorkList);
        assert!(app.filter_query.is_empty());

        // 3. Reload drops stale search results while keeping query text.
        app.search_query = "beta".to_string();
        app.search_results.push(crate::cmd::search::SearchResult {
            kind: "work".to_string(),
            id: "WI-2026-06-07-002".to_string(),
            title: "Beta".to_string(),
            path: "gov/work/WI-2026-06-07-002.toml".to_string(),
            snippet: "Beta".to_string(),
            field: "title".to_string(),
            index: None,
            line: None,
            score: None,
            status: None,
            scenario_path: None,
        });
        app.apply_reload(
            ProjectIndex::default(),
            crate::tui::data::TuiSupplement::default(),
        );
        assert_eq!(app.search_query, "beta");
        assert!(app.search_results.is_empty());
        Ok(())
    }
}
