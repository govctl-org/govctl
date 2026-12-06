use super::super::app::{App, View};
use super::test_support::{adr, clause, project_index, render_app, rfc, work_item};
use super::*;
use crate::model::{AdrStatus, RfcPhase, RfcStatus, WorkItemStatus};

#[test]
fn draw_renders_chrome_and_help_overlay() -> Result<(), Box<dyn std::error::Error>> {
    let mut app = ui_app();
    app.view = View::RfcList;
    app.show_help = true;

    let (_, rendered) = render_app(100, 18, app, draw)?;
    assert!(rendered.iter().any(|line| line.contains("GOVCTL")));
    assert!(
        rendered
            .iter()
            .any(|line| line.contains("DASHBOARD > RFCS"))
    );
    assert!(rendered.iter().any(|line| line.contains("SEL 1 / 1")));
    assert!(rendered.iter().any(|line| line.contains("Global")));
    assert!(rendered.iter().any(|line| line.contains("List")));
    assert!(
        rendered
            .iter()
            .any(|line| line.contains("Enter  View detail"))
    );
    Ok(())
}

#[test]
fn narrow_list_draws_filter_strip_result_context_and_records()
-> Result<(), Box<dyn std::error::Error>> {
    let mut app = ui_app();
    app.view = View::RfcList;
    app.enter_filter_mode();

    let (_, rendered) = render_app(72, 18, app, draw)?;
    assert!(
        rendered
            .iter()
            .any(|line| line.contains("FILTER // EDITING"))
    );
    assert!(rendered.iter().any(|line| line.contains("MATCH SET")));
    assert!(rendered.iter().any(|line| line.contains("/▏")));
    assert!(rendered.iter().any(|line| line.contains("RFC INDEX")));
    assert!(rendered.iter().any(|line| line.contains("1 RECORD")));
    assert!(rendered.iter().any(|line| line.contains("[q] Quit")));
    Ok(())
}

#[test]
fn draw_clamps_detail_scroll_and_renders_footer_status() -> Result<(), Box<dyn std::error::Error>> {
    for view in [
        View::AdrDetail(0),
        View::WorkDetail(0),
        View::ClauseDetail(0, 0),
    ] {
        let (scroll, rendered) = render_scrolled_detail(view)?;

        assert!(scroll < u16::MAX);
        assert!(rendered.iter().any(|line| line.contains("Scroll ")));
    }

    Ok(())
}

#[test]
fn wide_list_draws_live_preview_and_falls_back_on_narrow_or_toggle()
-> Result<(), Box<dyn std::error::Error>> {
    let mut app = ui_app();
    app.go_to(View::WorkList);

    // Wide terminal (140 cols) renders list alongside live Work Item preview.
    let (app, wide) = render_app(140, 20, app, draw)?;
    assert!(wide.iter().any(|line| line.contains("WORK QUEUE")));
    assert!(
        wide.iter()
            .any(|line| line.contains("WI // WI-2026-01-01-001"))
    );

    // Narrow terminal (< 120 cols) automatically drops the split pane.
    let (mut app, narrow) = render_app(100, 20, app, draw)?;
    assert!(narrow.iter().any(|line| line.contains("WORK QUEUE")));
    assert!(
        !narrow
            .iter()
            .any(|line| line.contains("WI // WI-2026-01-01-001"))
    );

    // Toggling preview off keeps wide list full-width.
    app.toggle_preview();
    let (_, toggled) = render_app(140, 20, app, draw)?;
    assert!(
        !toggled
            .iter()
            .any(|line| line.contains("WI // WI-2026-01-01-001"))
    );
    Ok(())
}

#[test]
fn detail_cache_reuses_rendered_text_until_reload_or_width_change()
-> Result<(), Box<dyn std::error::Error>> {
    let mut app = ui_app();
    app.view = View::AdrDetail(0);

    let (mut app, _) = render_app(100, 18, app, draw)?;
    assert!(app.cached_detail_get(View::AdrDetail(0), 98).is_some());

    // Reload invalidates cached detail text.
    let fresh = project_index(vec![], vec![], vec![]);
    app.apply_reload(fresh, crate::tui::data::TuiSupplement::default());
    assert!(app.cached_detail_get(View::AdrDetail(0), 98).is_none());
    assert_eq!(app.view, View::AdrList);
    Ok(())
}

#[test]
fn dashboard_header_shows_checking_while_diagnostics_load() -> Result<(), Box<dyn std::error::Error>>
{
    let mut app = ui_app();
    app.diagnostics_loading = true;

    let (mut app, loading) = render_app(100, 18, app, draw)?;
    assert!(loading.iter().any(|line| line.contains("CHECKING")));

    app.apply_diagnostics(crate::tui::data::DiagnosticsUpdate {
        diagnostics: vec![],
        summary: crate::cmd::check::CheckSummary::default(),
    });
    let (_, ready) = render_app(100, 18, app, draw)?;
    assert!(ready.iter().any(|line| line.contains("NOMINAL")));
    Ok(())
}

#[test]
fn search_list_renders_match_location_column() -> Result<(), Box<dyn std::error::Error>> {
    let mut app = ui_app();
    app.preview_enabled = false;
    app.search_results.push(crate::cmd::search::SearchResult {
        kind: "work".to_string(),
        id: "WI-2026-01-01-001".to_string(),
        title: "Work title".to_string(),
        path: "gov/work/WI-2026-01-01-001.toml".to_string(),
        snippet: "matched text".to_string(),
        field: "notes".to_string(),
        index: Some(2),
        line: Some(4),
        score: Some(-1.0),
        status: Some("active".to_string()),
        scenario_path: None,
    });
    app.go_to(View::Search);

    let (_, rendered) = render_app(120, 18, app, draw)?;
    assert!(rendered.iter().any(|line| line.contains("notes[2]:4")));
    Ok(())
}

#[test]
fn wide_preview_renders_every_supported_target_and_empty_state()
-> Result<(), Box<dyn std::error::Error>> {
    let mut rfc_item = rfc(
        "RFC-0001",
        "RFC title",
        RfcStatus::Normative,
        RfcPhase::Impl,
        &["core", "priority:high"],
    );
    rfc_item
        .clauses
        .push(clause("C-TEST", "Clause title", "Clause text"));
    let mut index = project_index(
        vec![rfc_item],
        vec![adr(
            "ADR-0001",
            "ADR title",
            AdrStatus::Accepted,
            &["design", "scope:core"],
        )],
        vec![work_item(
            "WI-2026-01-01-001",
            "Work title",
            WorkItemStatus::Active,
            &["cleanup", "priority:low"],
        )],
    );
    index
        .conformance_cases
        .push(crate::model::ConformanceEntry {
            spec: crate::model::ConformanceSpec {
                govctl: crate::model::ConformanceMeta {
                    id: "CONF-TEST".to_string(),
                    title: "Case title".to_string(),
                    tags: vec!["tui".to_string()],
                    links: vec![],
                },
                case: crate::model::ConformanceContent {
                    path: "tests/t.rs".to_string(),
                    selector: "t".to_string(),
                    requirements: vec![],
                    guards: vec!["GUARD-TEST".to_string()],
                },
            },
            path: std::path::PathBuf::from("gov/conformance/CONF-TEST.toml"),
        });

    let mut app = App::new(index);
    app.supplement
        .clauses
        .push(crate::tui::data::TuiClauseEntry {
            rfc_id: "RFC-0001".to_string(),
            clause: app.index.rfcs[0].clauses[0].clone(),
        });
    app.supplement.guards.push(crate::model::GuardEntry {
        spec: crate::model::GuardSpec {
            govctl: crate::model::GuardMeta::new("GUARD-TEST", "Guard title"),
            check: crate::model::GuardCheck {
                command: "true".to_string(),
                timeout_secs: 10,
                pattern: Some("ok".to_string()),
            },
        },
        path: std::path::PathBuf::from("gov/guard/GUARD-TEST.toml"),
    });
    let mut deps = std::collections::BTreeMap::new();
    deps.insert("WI-2026-01-01-001".to_string(), Vec::new());
    app.supplement.loops.push(crate::tui::data::TuiLoopEntry {
        id: "LOOP-2026-01-01-001".to_string(),
        state: Some(crate::loop_state::LoopState::new(
            "LOOP-2026-01-01-001",
            vec!["WI-2026-01-01-001".to_string()],
            vec!["WI-2026-01-01-001".to_string()],
            deps,
        )?),
        diagnostic: None,
    });
    app.supplement
        .diagnostics
        .push(crate::diagnostic::Diagnostic::new(
            crate::diagnostic::DiagnosticCode::E0901IoError,
            "adr issue",
            "gov/adr/ADR-0001.toml",
        ));

    // Wide dashboard captures tab bar and dashboard target geometry.
    let (mut app, dash) = render_app(140, 24, app, draw)?;
    assert!(!app.layout.tabs.is_empty());
    assert!(!app.layout.dashboard_targets.is_empty());
    assert!(dash.iter().any(|line| line.contains("0:Overview")));
    assert!(dash.iter().any(|line| line.contains("WORK ")));

    for (view, expected_preview) in [
        (View::RfcList, "RFC // RFC-0001"),
        (View::ClauseList, "CLAUSE // C-TEST"),
        (View::AdrList, "ADR // ADR-0001"),
        (View::WorkList, "WI // WI-2026-01-01-001"),
        (View::GuardList, "GUARD // GUARD-TEST"),
        (View::ConformanceList, "CASE // CONF-TEST"),
        (View::LoopList, "DEPENDENCY DAG"),
        (View::DiagnosticList, "ADR // ADR-0001"),
    ] {
        app.go_to(view);
        let (next_app, rendered) = render_app(140, 22, app, draw)?;
        app = next_app;
        assert!(
            rendered.iter().any(|line| line.contains(expected_preview)),
            "view {view:?} missing preview '{expected_preview}'"
        );
        assert!(app.layout.preview_area.is_some());
        assert!(app.layout.list_body.is_some());
    }

    // Empty search view renders placeholder preview and empty-list prompt (needs >= 150 cols to split Search).
    app.go_to(View::Search);
    let (_, empty_search) = render_app(160, 20, app, draw)?;
    assert!(
        empty_search
            .iter()
            .any(|line| line.contains("Select an item to preview."))
    );
    assert!(
        empty_search
            .iter()
            .any(|line| line.contains("Press / or e to search"))
    );
    Ok(())
}

#[test]
fn review_regressions_reload_ancestors_scroll_clamping_diagnostics_loading_and_help_fit()
-> Result<(), Box<dyn std::error::Error>> {
    // 1. ClauseDetail whose RFC disappears on reload walks all the way up to RfcList.
    let mut app = ui_app();
    app.view = View::ClauseDetail(0, 0);
    app.apply_reload(
        project_index(vec![], vec![], vec![]),
        crate::tui::data::TuiSupplement::default(),
    );
    assert_eq!(app.view, View::RfcList);

    // 2. Failed reload invalidates cached indices so new diagnostics become visible immediately.
    let mut app = ui_app();
    app.go_to(View::DiagnosticList);
    assert_eq!(app.list_len(), 0);
    app.apply_reload_error(vec![crate::diagnostic::Diagnostic::new(
        crate::diagnostic::DiagnosticCode::E0901IoError,
        "broken file",
        "gov/work/WI-1.toml",
    )]);
    assert_eq!(app.list_len(), 1);

    // 3. Diagnostics view shows loading state while background check runs.
    let mut app = ui_app();
    app.go_to(View::DiagnosticList);
    app.diagnostics_loading = true;
    let (_, diag_loading) = render_app(100, 18, app, draw)?;
    assert!(
        diag_loading
            .iter()
            .any(|line| line.contains("Checking project diagnostics"))
    );

    // 4. Help overlay fits all wrapped list lines (including full Esc line) on an 80x24 terminal.
    let mut app = ui_app();
    app.go_to(View::WorkList);
    app.show_help = true;
    let (_, help_80x24) = render_app(80, 24, app, draw)?;
    assert!(
        help_80x24
            .iter()
            .any(|line| line.contains("Back (or h/Left; clear filter in filter mode)"))
    );

    // 4b. Loop preview scroll bound accounts for wrapped inspector lines with many work roots.
    let many_ids: Vec<String> = (1..=30).map(|n| format!("WI-2026-01-01-{n:03}")).collect();
    let deps = many_ids
        .iter()
        .map(|id| (id.clone(), Vec::new()))
        .collect::<std::collections::BTreeMap<_, _>>();
    let mut loop_app = ui_app();
    loop_app
        .supplement
        .loops
        .push(crate::tui::data::TuiLoopEntry {
            id: "LOOP-2026-01-01-001".to_string(),
            state: Some(crate::loop_state::LoopState::new(
                "LOOP-2026-01-01-001",
                many_ids.clone(),
                many_ids,
                deps,
            )?),
            diagnostic: None,
        });
    loop_app.go_to(View::LoopList);
    let (mut loop_app, _) = render_app(140, 24, loop_app, draw)?;
    // Scroll to the final wrapped row and verify the last inspector field ("Feeds:") is visible.
    assert!(loop_app.preview_max_scroll > 14);
    loop_app.preview_scroll = loop_app.preview_max_scroll;
    let (mut loop_app, scrolled_preview) = render_app(140, 24, loop_app, draw)?;
    assert!(
        scrolled_preview.iter().any(|line| line.contains("Feeds:")),
        "final wrapped inspector row must be reachable at preview_max_scroll"
    );
    // Verify exact wrapped-row count at 75-col inspector inner width (30 work IDs).
    let work_line = Line::from(vec![
        Span::raw("Work:  "),
        Span::raw(
            (1..=30)
                .map(|n| format!("WI-2026-01-01-{n:03}"))
                .collect::<Vec<_>>()
                .join(", "),
        ),
    ]);
    assert_eq!(wrapped_line_count(&[work_line], 75), 8);

    // LoopDetail also records detail_max_scroll and clamps scroll.
    loop_app.view = View::LoopDetail(0);
    loop_app.scroll = u16::MAX;
    let (loop_app, _) = render_app(100, 24, loop_app, draw)?;
    assert!(loop_app.detail_max_scroll < u16::MAX);
    assert_eq!(loop_app.scroll, loop_app.detail_max_scroll);

    // 5. Scroll down at max offset clamps immediately so a queued scroll up moves back cleanly.
    let mut app = ui_app();
    app.detail_max_scroll = 10;
    app.scroll = 10;
    app.scroll_down();
    assert_eq!(app.scroll, 10);
    app.scroll_up();
    assert_eq!(app.scroll, 9);

    // 6. Preview scroll resets when filtering changes the targeted artifact.
    let mut app = App::new(project_index(
        vec![],
        vec![
            adr("ADR-0001", "Alpha", AdrStatus::Accepted, &[]),
            adr("ADR-0002", "Beta", AdrStatus::Accepted, &[]),
        ],
        vec![],
    ));
    app.go_to(View::AdrList);
    app.preview_scroll = 5;
    let (mut app, _) = render_app(140, 20, app, draw)?;
    app.preview_scroll = 4;
    app.push_filter_char('b');
    app.push_filter_char('e');
    let (app, _) = render_app(140, 20, app, draw)?;
    assert_eq!(app.preview_target, Some(View::AdrDetail(1)));
    assert_eq!(app.preview_scroll, 0);

    // 7. Search at 140 cols stays full-width so Match and Snippet remain visible.
    let mut app = ui_app();
    app.search_results.push(crate::cmd::search::SearchResult {
        kind: "work".to_string(),
        id: "WI-2026-01-01-001".to_string(),
        title: "Work title".to_string(),
        path: "gov/work/WI-2026-01-01-001.toml".to_string(),
        snippet: "distinguishable snippet".to_string(),
        field: "notes".to_string(),
        index: Some(0),
        line: Some(2),
        score: Some(-1.0),
        status: Some("active".to_string()),
        scenario_path: None,
    });
    app.go_to(View::Search);
    let (app, search_140) = render_app(140, 20, app, draw)?;
    assert!(app.layout.preview_area.is_none());
    assert!(search_140.iter().any(|line| line.contains("notes[0]:2")));
    assert!(
        search_140
            .iter()
            .any(|line| line.contains("distinguishable snippet"))
    );

    // 8. Reload preserves detail target by ID when earlier items are removed.
    let mut app = App::new(project_index(
        vec![
            rfc(
                "RFC-0001",
                "First",
                RfcStatus::Normative,
                RfcPhase::Impl,
                &[],
            ),
            rfc(
                "RFC-0002",
                "Second",
                RfcStatus::Normative,
                RfcPhase::Impl,
                &[],
            ),
        ],
        vec![],
        vec![],
    ));
    app.go_to(View::RfcList);
    app.select_next();
    app.enter_detail();
    assert_eq!(app.view, View::RfcDetail(1));
    assert_eq!(app.selected, 1);
    app.apply_reload(
        project_index(
            vec![rfc(
                "RFC-0002",
                "Second",
                RfcStatus::Normative,
                RfcPhase::Impl,
                &[],
            )],
            vec![],
            vec![],
        ),
        crate::tui::data::TuiSupplement::default(),
    );
    assert_eq!(app.view, View::RfcDetail(0));
    app.go_back();
    assert_eq!(app.view, View::RfcList);
    assert_eq!(app.selected, 0);

    // 9. Wide dashboard column-aligned hit targets map col 45 (`[c]`) to ClauseList.
    let app = ui_app();
    let (app, _) = render_app(100, 22, app, draw)?;
    let clause_hit = app
        .layout
        .dashboard_targets
        .iter()
        .find(|(_, view)| *view == View::ClauseList)
        .map(|(rect, _)| rect.x);
    assert_eq!(clause_hit, Some(46)); // inner_x (1) + wide left span (45)

    // 10. Search list_body excludes the skipped-artifact panel at the bottom.
    let mut app = ui_app();
    app.search_skipped.push(crate::diagnostic::Diagnostic::new(
        crate::diagnostic::DiagnosticCode::E0901IoError,
        "bad artifact",
        "gov/work/WI-BAD.toml",
    ));
    app.go_to(View::Search);
    let (app, _) = render_app(120, 20, app, draw)?;
    let body = app.layout.list_body.ok_or("missing search list_body")?;
    assert!(body.y + body.height < 16);

    // 11. enter_clause_detail resets stale detail_max_scroll; preview_scroll syncs target.
    let mut app = ui_app();
    app.index.rfcs[0]
        .clauses
        .push(clause("C-TEST", "Clause", "Body"));
    app.view = View::RfcDetail(0);
    app.detail_max_scroll = 0;
    app.enter_clause_detail();
    assert_eq!(app.detail_max_scroll, u16::MAX);

    let mut app = App::new(project_index(
        vec![],
        vec![
            adr("ADR-0001", "Alpha", AdrStatus::Accepted, &[]),
            adr("ADR-0002", "Beta", AdrStatus::Accepted, &[]),
        ],
        vec![],
    ));
    app.go_to(View::AdrList);
    app.preview_target = Some(View::AdrDetail(0));
    app.preview_max_scroll = 0;
    app.select_next();
    app.preview_scroll_down();
    assert_eq!(app.preview_target, Some(View::AdrDetail(1)));
    assert_eq!(app.preview_scroll, 3);

    // 12. Reload ID preservation & fallback across all detail kinds + sibling navigation.
    let mut r1 = rfc("RFC-0001", "One", RfcStatus::Normative, RfcPhase::Impl, &[]);
    r1.clauses.push(clause("C-A", "A", "Body A"));
    r1.clauses.push(clause("C-B", "B", "Body B"));
    let r2 = rfc("RFC-0002", "Two", RfcStatus::Normative, RfcPhase::Impl, &[]);
    let mut idx = project_index(
        vec![r1.clone(), r2.clone()],
        vec![
            adr("ADR-0001", "A1", AdrStatus::Accepted, &[]),
            adr("ADR-0002", "A2", AdrStatus::Accepted, &[]),
        ],
        vec![
            work_item("WI-2026-01-01-001", "W1", WorkItemStatus::Active, &[]),
            work_item("WI-2026-01-01-002", "W2", WorkItemStatus::Active, &[]),
        ],
    );
    let make_conf = |id: &str| crate::model::ConformanceEntry {
        spec: crate::model::ConformanceSpec {
            govctl: crate::model::ConformanceMeta {
                id: id.to_string(),
                title: id.to_string(),
                tags: vec![],
                links: vec![],
            },
            case: crate::model::ConformanceContent {
                path: "t.rs".to_string(),
                selector: "t".to_string(),
                requirements: vec![],
                guards: vec![],
            },
        },
        path: std::path::PathBuf::from(format!("gov/conformance/{id}.toml")),
    };
    let make_guard = |id: &str| crate::model::GuardEntry {
        spec: crate::model::GuardSpec {
            govctl: crate::model::GuardMeta::new(id, id),
            check: crate::model::GuardCheck {
                command: "true".to_string(),
                timeout_secs: 1,
                pattern: None,
            },
        },
        path: std::path::PathBuf::from(format!("gov/guard/{id}.toml")),
    };
    let make_loop = |id: &str| crate::tui::data::TuiLoopEntry {
        id: id.to_string(),
        state: None,
        diagnostic: None,
    };
    idx.conformance_cases
        .extend([make_conf("CONF-A"), make_conf("CONF-B")]);

    let mut app = App::new(idx.clone());
    app.supplement
        .guards
        .extend([make_guard("GUARD-A"), make_guard("GUARD-B")]);
    app.supplement.loops.extend([
        make_loop("LOOP-2026-01-01-001"),
        make_loop("LOOP-2026-01-01-002"),
    ]);

    // Sibling next/prev across RFC, Clause, ADR, Work, Guard, Conformance.
    for (first, second) in [
        (View::RfcDetail(0), View::RfcDetail(1)),
        (View::ClauseDetail(0, 0), View::ClauseDetail(0, 1)),
        (View::AdrDetail(0), View::AdrDetail(1)),
        (View::WorkDetail(0), View::WorkDetail(1)),
        (View::GuardDetail(0), View::GuardDetail(1)),
        (View::ConformanceDetail(0), View::ConformanceDetail(1)),
    ] {
        app.view = first;
        app.detail_next();
        assert_eq!(app.view, second);
        app.detail_prev();
        assert_eq!(app.view, first);
    }

    // Reload target ID resolution across Clause (missing clause keeps RFC), ADR, Work, Guard, Conformance, Loop.
    let mut r1_only_a = rfc("RFC-0001", "One", RfcStatus::Normative, RfcPhase::Impl, &[]);
    r1_only_a.clauses.push(clause("C-A", "A", "Body A"));
    let mut shifted_idx = project_index(
        vec![r1_only_a],
        vec![adr("ADR-0002", "A2", AdrStatus::Accepted, &[])],
        vec![work_item(
            "WI-2026-01-01-002",
            "W2",
            WorkItemStatus::Active,
            &[],
        )],
    );
    shifted_idx.conformance_cases.push(make_conf("CONF-B"));
    let mut shifted_sup = crate::tui::data::TuiSupplement::default();
    shifted_sup.guards.push(make_guard("GUARD-B"));
    shifted_sup.loops.push(make_loop("LOOP-2026-01-01-002"));

    for (before, expected_after) in [
        (View::ClauseDetail(0, 1), View::RfcDetail(0)),
        (View::ClauseDetail(0, 0), View::ClauseDetail(0, 0)),
        (View::AdrDetail(1), View::AdrDetail(0)),
        (View::WorkDetail(1), View::WorkDetail(0)),
        (View::GuardDetail(1), View::GuardDetail(0)),
        (View::ConformanceDetail(1), View::ConformanceDetail(0)),
        (View::LoopDetail(1), View::LoopDetail(0)),
    ] {
        let mut probe = App::new(idx.clone());
        probe
            .supplement
            .guards
            .extend([make_guard("GUARD-A"), make_guard("GUARD-B")]);
        probe.supplement.loops.extend([
            make_loop("LOOP-2026-01-01-001"),
            make_loop("LOOP-2026-01-01-002"),
        ]);
        probe.view = before;
        probe.apply_reload(shifted_idx.clone(), shifted_sup.clone());
        assert_eq!(probe.view, expected_after, "before: {before:?}");
    }

    // Render ReleaseList, TagList, and Search error view via top-level draw.
    let mut app = ui_app();
    for view in [View::ReleaseList, View::TagList] {
        app.go_to(view);
        let (next, _) = render_app(100, 18, app, draw)?;
        app = next;
    }
    app.go_to(View::Search);
    app.search_error = Some(crate::diagnostic::Diagnostic::new(
        crate::diagnostic::DiagnosticCode::E0901IoError,
        "search boom",
        "search",
    ));
    let (app, _) = render_app(120, 18, app, draw)?;
    assert!(app.layout.list_body.is_none());
    Ok(())
}

fn render_scrolled_detail(view: View) -> Result<(u16, Vec<String>), Box<dyn std::error::Error>> {
    let mut rfc = rfc(
        "RFC-0001",
        "RFC title",
        RfcStatus::Normative,
        RfcPhase::Impl,
        &["core"],
    );
    rfc.clauses
        .push(clause("C-TEST", "Clause title", "Clause text"));

    let mut app = App::new(project_index(
        vec![rfc],
        vec![adr(
            "ADR-0001",
            "ADR title",
            AdrStatus::Accepted,
            &["design"],
        )],
        vec![work_item(
            "WI-2026-01-01-001",
            "Work title",
            WorkItemStatus::Active,
            &["cleanup"],
        )],
    ));
    app.view = view;
    app.scroll = u16::MAX;

    let (app, rendered) = render_app(100, 18, app, draw)?;
    Ok((app.scroll, rendered))
}

fn ui_app() -> App {
    App::new(project_index(
        vec![rfc(
            "RFC-0001",
            "RFC title",
            RfcStatus::Normative,
            RfcPhase::Impl,
            &["core"],
        )],
        vec![adr(
            "ADR-0001",
            "ADR title",
            AdrStatus::Accepted,
            &["design"],
        )],
        vec![work_item(
            "WI-2026-01-01-001",
            "Work title",
            WorkItemStatus::Active,
            &["cleanup"],
        )],
    ))
}
