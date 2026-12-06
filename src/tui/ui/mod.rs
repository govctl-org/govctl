//! UI rendering for TUI.

mod chrome;
mod components;
mod dashboard;
mod detail;
mod help;
mod lists;
#[cfg(test)]
mod test_support;

use super::app::{App, View};
use crate::theme::{phase_semantic, status_semantic};
use detail::DetailViewport;
use ratatui::{
    prelude::*,
    symbols::border,
    widgets::{Block, Borders},
};

fn status_style(status: &str) -> Style {
    Style::default().fg(status_semantic(status).to_ratatui())
}

fn phase_style(phase: &str) -> Style {
    Style::default().fg(phase_semantic(phase).to_ratatui())
}

/// Main draw function
pub fn draw(frame: &mut Frame, app: &mut App) {
    app.layout.clear();
    let area = frame.area();
    let command_height = if chrome::shows_command_strip(app.view) {
        3
    } else {
        0
    };
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(3), // Header
            Constraint::Length(command_height),
            Constraint::Min(5),    // Content
            Constraint::Length(3), // Footer
        ])
        .split(area);

    chrome::Header::new(app).render(frame, chunks[0]);
    if command_height > 0 {
        chrome::CommandStrip::new(app).render(frame, chunks[1]);
    }
    app.content_height = chunks[2].height;

    let mut footer_status = None;

    if let Some(viewport) = draw_content(frame, app, chunks[2]) {
        app.detail_max_scroll = viewport.max_scroll();
        footer_status = Some(viewport.footer_status(&mut app.scroll));
    }

    chrome::Footer::new(app.view, footer_status.as_deref()).render(frame, chunks[3]);

    if app.show_help {
        help::draw_overlay(frame, app);
    }
}

/// Minimum terminal width to show the side-by-side live detail preview pane.
/// Below this width, list views fall back to full-width tables per [[RFC-0007:C-HUMAN-UX]].
const PREVIEW_MIN_WIDTH: u16 = 120;
/// Search results need at least 90 columns to display Match and Snippet context
/// per [[RFC-0007:C-SEARCH]], so Search only splits when enough width remains for both panes.
const SEARCH_PREVIEW_MIN_WIDTH: u16 = 150;

fn draw_content(frame: &mut Frame, app: &mut App, area: Rect) -> Option<DetailViewport> {
    let min_width = if app.view == View::Search {
        SEARCH_PREVIEW_MIN_WIDTH
    } else {
        PREVIEW_MIN_WIDTH
    };
    let show_preview = app.preview_enabled
        && area.width >= min_width
        && app.view.is_list()
        && app.view.selection_opens_detail();

    if show_preview {
        let constraints = if app.view == View::Search {
            [Constraint::Min(90), Constraint::Min(50)]
        } else {
            [Constraint::Percentage(46), Constraint::Percentage(54)]
        };
        let panes = Layout::default()
            .direction(Direction::Horizontal)
            .constraints(constraints)
            .split(area);
        let target = app.selected_preview_target();
        draw_list_view(frame, app, panes[0]);
        app.layout.preview_area = Some(panes[1]);
        detail::draw_preview(frame, app, panes[1], target);
        return None;
    }

    match app.view {
        View::Dashboard => {
            dashboard::draw(frame, app, area);
            None
        }
        view if view.is_list() => {
            draw_list_view(frame, app, area);
            None
        }
        View::LoopDetail(idx) => Some(detail::draw_loop(frame, app, area, idx)),
        View::RfcDetail(idx) => {
            detail::draw_rfc(frame, app, area, idx);
            None
        }
        View::AdrDetail(idx) => {
            // Implements [[RFC-0003:C-DETAIL]]
            Some(detail::draw_adr(frame, app, area, idx))
        }
        View::WorkDetail(idx) => {
            // Implements [[RFC-0003:C-DETAIL]]
            Some(detail::draw_work(frame, app, area, idx))
        }
        View::GuardDetail(idx) => Some(detail::draw_guard(frame, app, area, idx)),
        View::ConformanceDetail(idx) => Some(detail::draw_conformance(frame, app, area, idx)),
        View::ClauseDetail(rfc_idx, clause_idx) => {
            // Implements [[RFC-0003:C-DETAIL]]
            Some(detail::draw_clause(frame, app, area, rfc_idx, clause_idx))
        }
        _ => None,
    }
}

fn draw_list_view(frame: &mut Frame, app: &mut App, area: Rect) {
    let table_area = match app.view {
        View::RfcList => {
            lists::draw_rfc(frame, app, area);
            Some(area)
        }
        View::ClauseList => {
            lists::draw_clause(frame, app, area);
            Some(area)
        }
        View::AdrList => {
            lists::draw_adr(frame, app, area);
            Some(area)
        }
        View::WorkList => {
            lists::draw_work(frame, app, area);
            Some(area)
        }
        View::GuardList => {
            lists::draw_guard(frame, app, area);
            Some(area)
        }
        View::ConformanceList => {
            lists::draw_conformance(frame, app, area);
            Some(area)
        }
        View::ReleaseList => {
            lists::draw_release(frame, app, area);
            Some(area)
        }
        View::TagList => {
            lists::draw_tag(frame, app, area);
            Some(area)
        }
        View::Search => lists::draw_search_table(frame, app, area),
        View::LoopList => {
            lists::draw_loop(frame, app, area);
            Some(area)
        }
        View::DiagnosticList => {
            lists::draw_diagnostics(frame, app, area);
            if app.diagnostics_loading && app.supplement.diagnostics.is_empty() {
                None
            } else {
                Some(area)
            }
        }
        _ => None,
    };
    if let Some(table_area) = table_area
        && table_area.width > 2
        && table_area.height > 4
    {
        app.layout.list_body = Some(Rect::new(
            table_area.x + 1,
            table_area.y + 3,
            table_area.width.saturating_sub(2),
            table_area.height.saturating_sub(4),
        ));
        app.layout.list_scroll_offset = app.table_state.offset();
    }
}

/// Estimate the number of rendered lines after word-wrap (`Wrap { trim: false }`),
/// matching Ratatui's `WordWrapper` whitespace behavior (leading whitespace on
/// the first line is kept; inter-word whitespace that triggers a wrap is dropped).
///
/// Implements [[RFC-0003:C-DETAIL]] scroll position accuracy.
fn wrapped_line_count(lines: &[Line], render_width: u16) -> usize {
    if render_width == 0 {
        return lines.len();
    }
    let max_w = render_width as usize;
    lines
        .iter()
        .map(|line| {
            let text: String = line.spans.iter().map(|s| s.content.as_ref()).collect();
            if text.is_empty() {
                return 1;
            }
            let mut rows = 1usize;
            let mut col = 0usize;
            let mut chars = text.chars().peekable();
            while chars.peek().is_some() {
                let mut ws = String::new();
                while let Some(&c) = chars.peek() {
                    if !c.is_whitespace() {
                        break;
                    }
                    ws.push(c);
                    chars.next();
                }
                let mut word = String::new();
                while let Some(&c) = chars.peek() {
                    if c.is_whitespace() {
                        break;
                    }
                    word.push(c);
                    chars.next();
                }
                let ws_w = Span::raw(ws).width();
                let word_w = Span::raw(word).width();
                if word_w == 0 {
                    // Trailing whitespace only wraps if it alone overflows on an empty line.
                    if col == 0 && ws_w > max_w {
                        rows += (ws_w - 1) / max_w;
                    }
                    break;
                }
                if col == 0 {
                    if ws_w + word_w <= max_w {
                        col = ws_w + word_w;
                    } else if ws_w > 0 && word_w <= max_w {
                        rows += 1;
                        col = word_w;
                    } else {
                        let total = ws_w + word_w;
                        rows += (total - 1) / max_w;
                        col = ((total - 1) % max_w) + 1;
                    }
                } else if col + ws_w + word_w <= max_w {
                    col += ws_w + word_w;
                } else {
                    // Wrap drops the inter-word separator whitespace.
                    rows += 1;
                    if word_w > max_w {
                        rows += (word_w - 1) / max_w;
                        col = ((word_w - 1) % max_w) + 1;
                    } else {
                        col = word_w;
                    }
                }
            }
            rows
        })
        .sum()
}

fn panel_block(title: &str) -> Block<'_> {
    Block::default()
        .title(Line::from(format!(" {title} ")).bold())
        .borders(Borders::ALL)
        .border_set(border::ROUNDED)
}

#[cfg(test)]
mod tests;
