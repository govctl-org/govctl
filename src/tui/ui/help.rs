use super::super::app::{App, View};
use super::panel_block;
use ratatui::{
    prelude::*,
    widgets::{Clear, Paragraph, Wrap},
};

pub(super) fn draw_overlay(frame: &mut Frame, app: &mut App) {
    let area = frame.area();
    let title = "COMMAND MATRIX";
    let block = panel_block(title).border_style(Style::default().fg(Color::Cyan));

    let section = |name: &'static str| {
        Line::from(Span::styled(name, Style::default().fg(Color::Cyan).bold()))
    };
    let entry = |key_text: &'static str, desc: &'static str| {
        Line::from(vec![
            Span::raw("  "),
            Span::styled(key_text, Style::default().fg(Color::Yellow).bold()),
            Span::raw(desc),
        ])
    };

    let mut lines = vec![
        section("Global"),
        entry(
            "0-9",
            "    Jump to Dashboard / primary views (or click top tabs)",
        ),
        entry("R", "      Reload project from disk"),
        entry("?", "      Toggle help"),
        entry("q", "      Quit"),
        Line::from(""),
    ];

    match app.view {
        View::Dashboard => {
            lines.push(section("Dashboard"));
            lines.push(entry("r", "      RFC list"));
            lines.push(entry("c", "      Clause list"));
            lines.push(entry("a", "      ADR list"));
            lines.push(entry("w", "      Work list"));
            lines.push(entry("g", "      Guard list"));
            lines.push(entry("x", "      Conformance Case list"));
            lines.push(entry("s", "      Search"));
            lines.push(entry("l", "      Loop list"));
            lines.push(entry("d", "      Diagnostics"));
            lines.push(entry("9", "      Releases"));
            lines.push(entry("t", "      Tags"));
        }
        view if view.is_standard_list() && view.selection_opens_detail() => {
            lines.push(section("List"));
            lines.push(entry(
                "j/k",
                "    Move selection (or mouse wheel / click row)",
            ));
            lines.push(entry(
                "Enter",
                "  View detail (or l/Right / click selected row)",
            ));
            lines.push(entry("P", "      Toggle wide-screen preview pane"));
            lines.push(entry(
                "J/K",
                "    Scroll preview pane (or wheel over preview)",
            ));
            lines.push(entry("g/G", "    Top/Bottom (Home/End)"));
            lines.push(entry("/", "      Filter"));
            lines.push(entry("n/p", "    Next/Prev match (when filtered)"));
            lines.push(entry(
                "Esc",
                "    Back (or h/Left; clear filter in filter mode)",
            ));
        }
        view if view.is_standard_list() => {
            lines.push(section("List"));
            lines.push(entry("j/k", "    Move selection"));
            lines.push(entry("g/G", "    Top/Bottom (Home/End)"));
            lines.push(entry("/", "      Filter"));
            lines.push(entry("n/p", "    Next/Prev match (when filtered)"));
            lines.push(entry(
                "Esc",
                "    Back (or h/Left; clear filter in filter mode)",
            ));
        }
        View::Search => {
            lines.push(section("Search"));
            lines.push(entry("e or /", " Edit query"));
            lines.push(entry("Enter", "  View selected result (or l/Right)"));
            lines.push(entry("P", "      Toggle wide-screen preview pane"));
            lines.push(entry(
                "J/K",
                "    Scroll preview pane (or wheel over preview)",
            ));
            lines.push(entry("j/k", "    Move selection (^d/^u PgDn/Up)"));
            lines.push(entry("Esc", "    Back (or h/Left)"));
        }
        View::LoopDetail(_) => {
            lines.push(section("Loop DAG"));
            lines.push(entry("j/k", "    Select work item"));
            lines.push(entry("Esc", "    Back (or h/Left)"));
        }
        View::RfcDetail(_) => {
            lines.push(section("RFC Detail"));
            lines.push(entry("j/k", "    Move clause selection"));
            lines.push(entry("Enter", "  View clause (or l/Right)"));
            lines.push(entry("[/]", "    Previous/Next RFC"));
            lines.push(entry("Esc", "    Back (or h/Left)"));
        }
        View::AdrDetail(_)
        | View::WorkDetail(_)
        | View::GuardDetail(_)
        | View::ConformanceDetail(_)
        | View::ClauseDetail(_, _) => {
            lines.push(section("Detail"));
            lines.push(entry("j/k", "      Scroll line (or mouse wheel)"));
            lines.push(entry("g/G", "      Top/Bottom (Home/End)"));
            lines.push(entry("Ctrl+d/u", " Half-page"));
            lines.push(entry("Space/b", "  Full page (PgDn/Up)"));
            lines.push(entry("[/]", "      Previous/Next sibling artifact"));
            lines.push(entry("Esc", "      Back (or h/Left)"));
        }
        _ => unreachable!("every view has a declared help group"),
    }

    // Size popup to fit all wrapped lines (including 2 border rows) on 80x24 terminals.
    let popup_width = area.width.saturating_sub(4).min(72).max(20.min(area.width));
    let inner_width = popup_width.saturating_sub(2);
    let wrapped_rows = super::wrapped_line_count(&lines, inner_width) as u16;
    let desired_height = wrapped_rows.saturating_add(2);
    let popup = centered_sized_rect(popup_width, desired_height, area);
    app.layout.help_popup = Some(popup);
    frame.render_widget(Clear, popup);
    let content = Paragraph::new(lines).block(block).wrap(Wrap { trim: true });
    frame.render_widget(content, popup);
}

fn centered_sized_rect(width: u16, height: u16, area: Rect) -> Rect {
    // Keep header (3 rows) and footer (3 rows) unobstructed when space permits.
    let vertical_margin = if area.height >= 12 { 6 } else { 2 };
    let clamped_h = height
        .min(area.height.saturating_sub(vertical_margin))
        .max(6.min(area.height));
    let clamped_w = width.min(area.width);
    let top_pad = area.height.saturating_sub(clamped_h) / 2;
    let left_pad = area.width.saturating_sub(clamped_w) / 2;
    Rect::new(area.x + left_pad, area.y + top_pad, clamped_w, clamped_h)
}

#[cfg(test)]
fn centered_rect(percent_x: u16, percent_y: u16, area: Rect) -> Rect {
    let vertical = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Percentage((100 - percent_y) / 2),
            Constraint::Percentage(percent_y),
            Constraint::Percentage((100 - percent_y) / 2),
        ])
        .split(area);

    let horizontal = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([
            Constraint::Percentage((100 - percent_x) / 2),
            Constraint::Percentage(percent_x),
            Constraint::Percentage((100 - percent_x) / 2),
        ])
        .split(vertical[1]);

    horizontal[1]
}

#[cfg(test)]
mod tests {
    use super::super::test_support::{project_index, render_app};
    use super::*;

    #[test]
    fn centered_rect_returns_inner_popup_area() {
        let area = Rect::new(0, 0, 100, 40);
        let rect = centered_rect(70, 50, area);

        assert_eq!(rect.width, 70);
        assert_eq!(rect.height, 20);
        assert_eq!(rect.x, 15);
        assert_eq!(rect.y, 10);
    }

    #[test]
    fn help_overlay_renders_view_specific_sections() -> Result<(), Box<dyn std::error::Error>> {
        for (view, expected) in [
            (View::Dashboard, "Dashboard"),
            (View::RfcList, "List"),
            (View::Search, "Search"),
            (View::LoopDetail(0), "Loop DAG"),
            (View::RfcDetail(0), "RFC Detail"),
            (View::WorkDetail(0), "Detail"),
        ] {
            let mut app = App::new(project_index(vec![], vec![], vec![]));
            app.view = view;
            let (_, rendered) = render_app(100, 30, app, |frame, app| {
                draw_overlay(frame, app);
            })?;

            assert!(rendered.iter().any(|line| line.contains("Global")));
            assert!(rendered.iter().any(|line| line.contains(expected)));
        }
        Ok(())
    }
}
