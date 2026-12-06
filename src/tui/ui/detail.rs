use super::super::app::{App, View};
use super::{
    components::{ClauseListRow, SelectableList, StatusText},
    panel_block, phase_style, wrapped_line_count,
};
use crate::model::RfcStatus;
use crate::render::RenderProjection;
use crate::tui::dag::dag_lines;
use ratatui::{
    prelude::*,
    widgets::{
        List, ListItem, ListState, Paragraph, Scrollbar, ScrollbarOrientation, ScrollbarState, Wrap,
    },
};
use std::borrow::Cow;

struct MetadataPanel<'a> {
    title: String,
    border_color: Color,
    lines: Vec<Line<'a>>,
}

impl<'a> MetadataPanel<'a> {
    fn new(title: impl Into<String>, border_color: Color, lines: Vec<Line<'a>>) -> Self {
        Self {
            title: title.into(),
            border_color,
            lines,
        }
    }

    fn outer_height(&self) -> u16 {
        (self.lines.len() as u16) + 2
    }

    fn render(self, frame: &mut Frame, area: Rect) {
        let block = panel_block(&self.title).border_style(Style::default().fg(self.border_color));
        let panel = Paragraph::new(self.lines).block(block);
        frame.render_widget(panel, area);
    }
}

struct MarkdownPanelSpec<'a> {
    cache_view: View,
    title: &'a str,
    border_color: Color,
    scroll: u16,
}

fn render_cached_markdown_panel(
    frame: &mut Frame,
    app: &mut App,
    area: Rect,
    spec: MarkdownPanelSpec<'_>,
    build_markdown: impl FnOnce(&App) -> String,
) -> DetailViewport {
    let block = panel_block(spec.title).border_style(Style::default().fg(spec.border_color));
    let inner_width = block.inner(area).width;
    if app
        .cached_detail_get(spec.cache_view, inner_width)
        .is_none()
    {
        let md = build_markdown(app);
        let rendered = crate::terminal_md::render_to_tui_text_width(&md, inner_width as usize);
        let total_lines = wrapped_line_count(&rendered.lines, inner_width);
        app.cached_detail_store(spec.cache_view, inner_width, rendered, total_lines);
    }
    let Some((text, total_lines)) = app.cached_detail_get(spec.cache_view, inner_width) else {
        return DetailViewport::new(0);
    };
    let clamped_scroll = spec.scroll.min(total_lines.saturating_sub(1) as u16);
    let content = Paragraph::new(text.clone())
        .wrap(Wrap { trim: false })
        .scroll((clamped_scroll, 0))
        .block(block);

    frame.render_widget(content, area);
    let viewport_length = area.height.saturating_sub(2) as usize;
    if total_lines > viewport_length && area.height >= 3 {
        let scrollbar = Scrollbar::new(ScrollbarOrientation::VerticalRight)
            .begin_symbol(None)
            .end_symbol(None)
            .thumb_style(Style::default().fg(Color::Cyan))
            .track_style(Style::default().fg(Color::DarkGray));
        let mut scrollbar_state = ScrollbarState::new(total_lines)
            .position(clamped_scroll as usize)
            .viewport_content_length(viewport_length);
        frame.render_stateful_widget(
            scrollbar,
            area.inner(Margin {
                vertical: 1,
                horizontal: 0,
            }),
            &mut scrollbar_state,
        );
    }
    DetailViewport::new(total_lines)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct DetailViewport {
    total_lines: usize,
}

impl DetailViewport {
    fn new(total_lines: usize) -> Self {
        Self { total_lines }
    }

    pub(super) fn max_scroll(self) -> u16 {
        self.total_lines.saturating_sub(1) as u16
    }

    pub(super) fn footer_status(self, scroll: &mut u16) -> String {
        let max_scroll = self.max_scroll();
        if *scroll > max_scroll {
            *scroll = max_scroll;
        }
        format!(
            "Scroll {}/{}",
            (*scroll).saturating_add(1),
            self.total_lines
        )
    }
}

struct MetadataLine<'a> {
    label: &'static str,
    value: Vec<Span<'a>>,
}

impl<'a> MetadataLine<'a> {
    fn plain(label: &'static str, value: impl Into<Cow<'a, str>>) -> Self {
        Self {
            label,
            value: vec![Span::raw(value.into())],
        }
    }

    fn styled(label: &'static str, value: impl Into<Cow<'a, str>>, style: Style) -> Self {
        Self {
            label,
            value: vec![Span::styled(value.into(), style)],
        }
    }

    fn status(label: &'static str, status: &str) -> Self {
        Self {
            label,
            value: StatusText::new(status).spans(),
        }
    }

    fn phase(label: &'static str, phase: &str) -> Self {
        Self {
            label,
            value: vec![Span::styled(phase.to_string(), phase_style(phase))],
        }
    }

    fn joined(label: &'static str, values: &[String], separator: &str) -> Self {
        Self::plain(label, values.join(separator))
    }

    fn tags(label: &'static str, tags: &[String]) -> Self {
        Self {
            label,
            value: vec![Span::styled(
                tags.join("  "),
                Style::default().fg(Color::Magenta).bold(),
            )],
        }
    }

    fn render(mut self) -> Line<'a> {
        let mut spans = vec![Span::styled(
            self.label,
            Style::default().fg(Color::DarkGray),
        )];
        spans.append(&mut self.value);
        Line::from(spans)
    }
}

pub(super) fn draw_rfc(frame: &mut Frame, app: &mut App, area: Rect, idx: usize) {
    draw_rfc_inner(frame, app, area, idx, None);
}

fn draw_rfc_preview(
    frame: &mut Frame,
    app: &mut App,
    area: Rect,
    idx: usize,
    scroll: u16,
) -> DetailViewport {
    draw_rfc_inner(frame, app, area, idx, Some(scroll))
}

fn draw_rfc_inner(
    frame: &mut Frame,
    app: &mut App,
    area: Rect,
    idx: usize,
    preview_scroll: Option<u16>,
) -> DetailViewport {
    let Some(rfc) = app.index.rfcs.get(idx) else {
        return DetailViewport::new(0);
    };

    let status = rfc.rfc.status.as_ref();
    let phase = rfc.rfc.phase.as_ref();

    let mut header_lines = vec![
        MetadataLine::styled("ID:      ", &rfc.rfc.rfc_id, Style::default().bold()).render(),
        MetadataLine::plain("Title:   ", &rfc.rfc.title).render(),
        MetadataLine::styled(
            "Version: ",
            &rfc.rfc.version,
            Style::default().fg(Color::Cyan),
        )
        .render(),
        MetadataLine::status("Status:  ", status).render(),
        MetadataLine::phase("Phase:   ", phase).render(),
        MetadataLine::joined("Owners:  ", &rfc.rfc.owners, ", ").render(),
    ];

    if !rfc.rfc.refs.is_empty() {
        header_lines.push(MetadataLine::joined("Refs:    ", &rfc.rfc.refs, ", ").render());
    }

    if let Some(supersedes) = &rfc.rfc.supersedes {
        header_lines.push(MetadataLine::plain("Supersedes: ", supersedes.as_str()).render());
    }

    if !rfc.rfc.tags.is_empty() {
        header_lines.push(MetadataLine::tags("Tags:    ", &rfc.rfc.tags).render());
    }

    let suppress_clauses = rfc.rfc.status == RfcStatus::Deprecated;
    if suppress_clauses
        && let Some(replacement) = app
            .index
            .rfcs
            .iter()
            .find(|candidate| candidate.rfc.supersedes.as_deref() == Some(&rfc.rfc.rfc_id))
    {
        header_lines
            .push(MetadataLine::plain("Superseded by: ", replacement.rfc.rfc_id.as_str()).render());
    }

    let header_panel = MetadataPanel::new(
        format!("RFC // {}", rfc.rfc.rfc_id),
        Color::Blue,
        header_lines,
    );
    let header_height = header_panel.outer_height();

    if suppress_clauses {
        header_panel.render(frame, area);
        return DetailViewport::new(1);
    }

    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Length(header_height), Constraint::Min(5)])
        .split(area);

    header_panel.render(frame, chunks[0]);

    let clause_count = rfc.clauses.len();
    let clause_items = rfc
        .clauses
        .iter()
        .map(|clause| {
            let clause_status = clause.spec.status.as_ref();
            ClauseListRow {
                id: &clause.spec.clause_id,
                title: &clause.spec.title,
                status: clause_status,
            }
            .render()
        })
        .collect();

    let border_color = if preview_scroll.is_some() {
        Color::DarkGray
    } else {
        Color::Cyan
    };
    if let Some(scroll) = preview_scroll {
        let clamped = (scroll as usize).min(clause_count.saturating_sub(1));
        let mut preview_state = ListState::default()
            .with_offset(clamped)
            .with_selected(Some(clamped));
        SelectableList::new("CLAUSE INDEX", border_color, clause_items).render(
            frame,
            chunks[1],
            &mut preview_state,
        );
    } else {
        SelectableList::new("CLAUSE INDEX", border_color, clause_items).render(
            frame,
            chunks[1],
            &mut app.clause_list_state,
        );
    }
    DetailViewport::new(clause_count.max(1))
}

pub(super) fn draw_adr(frame: &mut Frame, app: &mut App, area: Rect, idx: usize) -> DetailViewport {
    draw_adr_with_scroll(frame, app, area, idx, app.scroll, Color::Green)
}

fn draw_adr_with_scroll(
    frame: &mut Frame,
    app: &mut App,
    area: Rect,
    idx: usize,
    scroll: u16,
    border_color: Color,
) -> DetailViewport {
    let Some(id) = app.index.adrs.get(idx).map(|adr| adr.meta().id.clone()) else {
        return DetailViewport::new(0);
    };
    let title = format!("ADR // {id}");
    render_cached_markdown_panel(
        frame,
        app,
        area,
        MarkdownPanelSpec {
            cache_view: View::AdrDetail(idx),
            title: &title,
            border_color,
            scroll,
        },
        |app| {
            app.index
                .adrs
                .get(idx)
                .and_then(|adr| {
                    crate::render::render_adr_with_projection(adr, RenderProjection::Current).ok()
                })
                .unwrap_or_default()
        },
    )
}

pub(super) fn draw_work(
    frame: &mut Frame,
    app: &mut App,
    area: Rect,
    idx: usize,
) -> DetailViewport {
    draw_work_with_scroll(frame, app, area, idx, app.scroll, Color::Yellow)
}

fn draw_work_with_scroll(
    frame: &mut Frame,
    app: &mut App,
    area: Rect,
    idx: usize,
    scroll: u16,
    border_color: Color,
) -> DetailViewport {
    let Some(id) = app
        .index
        .work_items
        .get(idx)
        .map(|item| item.meta().id.clone())
    else {
        return DetailViewport::new(0);
    };
    let title = format!("WI // {id}");
    render_cached_markdown_panel(
        frame,
        app,
        area,
        MarkdownPanelSpec {
            cache_view: View::WorkDetail(idx),
            title: &title,
            border_color,
            scroll,
        },
        |app| {
            app.index
                .work_items
                .get(idx)
                .and_then(|item| crate::render::render_work_item(item).ok())
                .unwrap_or_default()
        },
    )
}

// Implements [[RFC-0007:C-COCKPIT-VIEWS]]: guard artifacts are browsable read-only.
pub(super) fn draw_guard(
    frame: &mut Frame,
    app: &mut App,
    area: Rect,
    idx: usize,
) -> DetailViewport {
    draw_guard_with_scroll(frame, app, area, idx, app.scroll, Color::LightBlue)
}

fn draw_guard_with_scroll(
    frame: &mut Frame,
    app: &mut App,
    area: Rect,
    idx: usize,
    scroll: u16,
    border_color: Color,
) -> DetailViewport {
    let Some(id) = app
        .supplement
        .guards
        .get(idx)
        .map(|guard| guard.meta().id.clone())
    else {
        return DetailViewport::new(0);
    };
    let title = format!("GUARD // {id}");
    render_cached_markdown_panel(
        frame,
        app,
        area,
        MarkdownPanelSpec {
            cache_view: View::GuardDetail(idx),
            title: &title,
            border_color,
            scroll,
        },
        |app| {
            let Some(guard) = app.supplement.guards.get(idx) else {
                return String::new();
            };
            let meta = guard.meta();
            let mut markdown = format!(
                "# {}\n\n**ID:** {}\n\n**Command:** `{}`\n\n**Timeout:** {} seconds\n",
                meta.title, meta.id, guard.spec.check.command, guard.spec.check.timeout_secs
            );
            if let Some(pattern) = &guard.spec.check.pattern {
                markdown.push_str(&format!("\n**Pattern:** `{pattern}`\n"));
            }
            if !meta.refs.is_empty() {
                markdown.push_str(&format!("\n**References:** {}\n", meta.refs.join(", ")));
            }
            if !meta.tags.is_empty() {
                markdown.push_str(&format!("\n**Tags:** `{}`\n", meta.tags.join("`, `")));
            }
            markdown
        },
    )
}

// Implements [[RFC-0007:C-CONFORMANCE-VIEWS]] without implying execution evidence.
pub(super) fn draw_conformance(
    frame: &mut Frame,
    app: &mut App,
    area: Rect,
    idx: usize,
) -> DetailViewport {
    draw_conformance_with_scroll(frame, app, area, idx, app.scroll, Color::LightMagenta)
}

fn draw_conformance_with_scroll(
    frame: &mut Frame,
    app: &mut App,
    area: Rect,
    idx: usize,
    scroll: u16,
    border_color: Color,
) -> DetailViewport {
    let Some(id) = app
        .index
        .conformance_cases
        .get(idx)
        .map(|entry| entry.meta().id.clone())
    else {
        return DetailViewport::new(0);
    };
    let title = format!("CASE // {id}");
    render_cached_markdown_panel(
        frame,
        app,
        area,
        MarkdownPanelSpec {
            cache_view: View::ConformanceDetail(idx),
            title: &title,
            border_color,
            scroll,
        },
        |app| {
            let Some(entry) = app.index.conformance_cases.get(idx) else {
                return String::new();
            };
            let case = crate::model::derive_conformance_trace(entry, &app.index);
            let mut markdown = format!(
                "# {}\n\n**ID:** {}\n\n**Requirement applicability:** {}\n\n\
                 **Scenario path:** `{}`\n\n**Selector:** `{}`\n",
                case.title, case.id, case.requirement_applicability, case.path, case.selector
            );
            if !case.tags.is_empty() {
                markdown.push_str(&format!("\n**Tags:** `{}`\n", case.tags.join("`, `")));
            }
            markdown.push_str("\n## Requirements\n");
            for requirement in &case.requirements {
                markdown.push_str(&format!(
                    "\n- `{}` at `{}`: **{}**\n",
                    requirement.clause_ref,
                    requirement.version,
                    requirement.requirement_applicability
                ));
            }
            markdown.push_str("\n## Verification Guards\n");
            if case.guards.is_empty() {
                markdown.push_str("\nNone declared.\n");
            } else {
                for guard in &case.guards {
                    markdown.push_str(&format!("\n- `{guard}`\n"));
                }
            }
            markdown
        },
    )
}

// Implements [[RFC-0007:C-LOOP-VIEWS]] and [[RFC-0007:C-LOOP-DAG]].
pub(super) fn draw_loop(
    frame: &mut Frame,
    app: &mut App,
    area: Rect,
    idx: usize,
) -> DetailViewport {
    draw_loop_inner(frame, app, area, idx, app.scroll)
}

fn draw_loop_inner(
    frame: &mut Frame,
    app: &mut App,
    area: Rect,
    idx: usize,
    scroll: u16,
) -> DetailViewport {
    let Some(entry) = app.supplement.loops.get(idx) else {
        return DetailViewport::new(0);
    };
    let Some(state) = entry.state.as_ref() else {
        let message = entry
            .diagnostic
            .as_ref()
            .map(|diag| diag.to_string())
            .unwrap_or_else(|| "Invalid loop state".to_string());
        frame.render_widget(
            Paragraph::new(message)
                .wrap(Wrap { trim: false })
                .block(panel_block("LOOP CONTROL").border_style(Style::default().fg(Color::Red))),
            area,
        );
        return DetailViewport::new(1);
    };

    let selected = app.selected_loop_work_id(idx);
    let chunks = if area.width >= 110 {
        Layout::default()
            .direction(Direction::Horizontal)
            .constraints([Constraint::Percentage(58), Constraint::Percentage(42)])
            .split(area)
    } else {
        Layout::default()
            .direction(Direction::Vertical)
            .constraints([Constraint::Percentage(60), Constraint::Percentage(40)])
            .split(area)
    };

    let max_lines = chunks[0].height.saturating_sub(2) as usize;
    let dag_items = match dag_lines(state, selected.as_deref(), max_lines) {
        Ok(lines) => lines
            .into_iter()
            .map(|line| {
                let style = if line.hidden {
                    Style::default().fg(Color::DarkGray)
                } else if line.selected {
                    Style::default().fg(Color::Cyan).bold()
                } else {
                    Style::default()
                };
                ListItem::new(Line::from(Span::styled(line.text, style)))
            })
            .collect::<Vec<_>>(),
        Err(diagnostic) => vec![ListItem::new(Line::from(Span::styled(
            format!(
                "DAG unavailable for {} (selected: {}, max lines: {}): {}",
                state.loop_meta.id,
                selected.as_deref().unwrap_or("-"),
                max_lines,
                diagnostic
            ),
            Style::default().fg(Color::Red),
        )))],
    };
    let dag = List::new(dag_items)
        .block(panel_block("DEPENDENCY DAG").border_style(Style::default().fg(Color::Yellow)));
    frame.render_widget(dag, chunks[0]);

    let inspector_block =
        panel_block("SELECTED WORK").border_style(Style::default().fg(Color::Cyan));
    let inspector_inner_width = inspector_block.inner(chunks[1]).width;
    let inspector = loop_inspector_lines(state, selected.as_deref());
    let inspector_rows = wrapped_line_count(&inspector, inspector_inner_width).max(1);
    let clamped_scroll = scroll.min(inspector_rows.saturating_sub(1) as u16);
    frame.render_widget(
        Paragraph::new(inspector)
            .wrap(Wrap { trim: false })
            .scroll((clamped_scroll, 0))
            .block(inspector_block),
        chunks[1],
    );
    DetailViewport::new(inspector_rows)
}

// Implements [[RFC-0007:C-LOOP-VIEWS]]: selected loop work inspector.
fn loop_inspector_lines<'a>(
    state: &'a crate::loop_state::LoopState,
    selected: Option<&'a str>,
) -> Vec<Line<'a>> {
    let mut lines = vec![
        Line::from(vec![
            Span::styled("Loop: ", Style::default().fg(Color::DarkGray)),
            Span::raw(state.loop_meta.id.clone()),
        ]),
        Line::from(vec![
            Span::styled("State: ", Style::default().fg(Color::DarkGray)),
            Span::raw(state.loop_meta.state.as_str()),
        ]),
        Line::from(vec![
            Span::styled("Next:  ", Style::default().fg(Color::DarkGray)),
            Span::raw(state.loop_meta.next_action.as_str()),
        ]),
        Line::from(vec![
            Span::styled("Work:  ", Style::default().fg(Color::DarkGray)),
            Span::raw(state.loop_meta.work.join(", ")),
        ]),
        Line::from(""),
    ];

    let Some(work_id) = selected else {
        lines.push(Line::from("No work item selected"));
        return lines;
    };
    lines.push(Line::from(vec![
        Span::styled("ID:     ", Style::default().fg(Color::DarkGray)),
        Span::styled(work_id.to_string(), Style::default().bold()),
    ]));
    if let Some(item) = state.items.get(work_id) {
        lines.push(Line::from(vec![
            Span::styled("Status: ", Style::default().fg(Color::DarkGray)),
            Span::raw(item.status.as_str()),
        ]));
        lines.push(Line::from(vec![
            Span::styled("Rounds: ", Style::default().fg(Color::DarkGray)),
            Span::raw(format!("{} (last {})", item.round_count, item.last_round)),
        ]));
    }
    let deps = state
        .dependencies
        .get(work_id)
        .filter(|deps| !deps.is_empty())
        .map(|deps| deps.join(", "))
        .unwrap_or_else(|| "-".to_string());
    lines.push(Line::from(vec![
        Span::styled("Needs:  ", Style::default().fg(Color::DarkGray)),
        Span::raw(deps),
    ]));
    let dependents = state
        .dependencies
        .iter()
        .filter_map(|(candidate, deps)| {
            deps.iter()
                .any(|dep| dep == work_id)
                .then_some(candidate.clone())
        })
        .collect::<Vec<_>>();
    lines.push(Line::from(vec![
        Span::styled("Feeds:  ", Style::default().fg(Color::DarkGray)),
        Span::raw(if dependents.is_empty() {
            "-".to_string()
        } else {
            dependents.join(", ")
        }),
    ]));
    lines
}

pub(super) fn draw_clause(
    frame: &mut Frame,
    app: &mut App,
    area: Rect,
    rfc_idx: usize,
    clause_idx: usize,
) -> DetailViewport {
    draw_clause_with_scroll(
        frame,
        app,
        area,
        rfc_idx,
        clause_idx,
        app.scroll,
        Color::Magenta,
    )
}

fn draw_clause_with_scroll(
    frame: &mut Frame,
    app: &mut App,
    area: Rect,
    rfc_idx: usize,
    clause_idx: usize,
    scroll: u16,
    border_color: Color,
) -> DetailViewport {
    let Some(clause_id) = app
        .index
        .rfcs
        .get(rfc_idx)
        .and_then(|rfc| rfc.clauses.get(clause_idx))
        .map(|clause| clause.spec.clause_id.clone())
    else {
        return DetailViewport::new(0);
    };
    let title = format!("CLAUSE // {clause_id}");
    render_cached_markdown_panel(
        frame,
        app,
        area,
        MarkdownPanelSpec {
            cache_view: View::ClauseDetail(rfc_idx, clause_idx),
            title: &title,
            border_color,
            scroll,
        },
        |app| {
            let Some(rfc) = app.index.rfcs.get(rfc_idx) else {
                return String::new();
            };
            let Some(clause) = rfc.clauses.get(clause_idx) else {
                return String::new();
            };
            let mut raw = String::new();
            crate::render::render_clause_with_projection(
                &mut raw,
                &rfc.rfc.rfc_id,
                clause,
                RenderProjection::Current,
            );
            raw
        },
    )
}

/// Render a live read-only preview of `target` in the right split pane of a wide list view.
pub(super) fn draw_preview(frame: &mut Frame, app: &mut App, area: Rect, target: Option<View>) {
    if app.preview_target != target {
        app.preview_scroll = 0;
        app.preview_max_scroll = u16::MAX;
        app.preview_target = target;
    }
    let scroll = app.preview_scroll;
    // Preview uses muted secondary border so the active list pane holds visual focus.
    let preview_border = Color::DarkGray;
    let viewport = match target {
        Some(View::RfcDetail(idx)) => draw_rfc_preview(frame, app, area, idx, scroll),
        Some(View::ClauseDetail(rfc_idx, clause_idx)) => draw_clause_with_scroll(
            frame,
            app,
            area,
            rfc_idx,
            clause_idx,
            scroll,
            preview_border,
        ),
        Some(View::AdrDetail(idx)) => {
            draw_adr_with_scroll(frame, app, area, idx, scroll, preview_border)
        }
        Some(View::WorkDetail(idx)) => {
            draw_work_with_scroll(frame, app, area, idx, scroll, preview_border)
        }
        Some(View::GuardDetail(idx)) => {
            draw_guard_with_scroll(frame, app, area, idx, scroll, preview_border)
        }
        Some(View::ConformanceDetail(idx)) => {
            draw_conformance_with_scroll(frame, app, area, idx, scroll, preview_border)
        }
        Some(View::LoopDetail(idx)) => draw_loop_inner(frame, app, area, idx, scroll),
        _ => {
            app.preview_max_scroll = 0;
            frame.render_widget(
                Paragraph::new("Select an item to preview.")
                    .alignment(Alignment::Center)
                    .style(Style::default().fg(Color::DarkGray))
                    .block(
                        panel_block("PREVIEW").border_style(Style::default().fg(preview_border)),
                    ),
                area,
            );
            return;
        }
    };
    let max_scroll = viewport.max_scroll();
    app.preview_max_scroll = max_scroll;
    if app.preview_scroll > max_scroll {
        app.preview_scroll = max_scroll;
    }
}

#[cfg(test)]
#[path = "detail_tests.rs"]
mod tests;
