//! `render --check` compares projections and does not write them.

mod common;

use common::{TestResult, init_project, run_commands};
use std::fs;

fn write_rfc(dir: &std::path::Path) -> TestResult {
    let rfc_dir = dir.join("gov/rfc/RFC-0001");
    fs::create_dir_all(rfc_dir.join("clauses"))?;
    fs::write(
        rfc_dir.join("rfc.toml"),
        r#"[govctl]
id = "RFC-0001"
title = "Test RFC"
version = "0.1.0"
status = "draft"
phase = "spec"
owners = ["test@example.com"]
created = "2026-01-01"

[[sections]]
title = "Specification"
clauses = ["clauses/C-TEST.toml"]

[[changelog]]
version = "0.1.0"
date = "2026-01-01"
notes = "Initial draft"
"#,
    )?;
    fs::write(
        rfc_dir.join("clauses/C-TEST.toml"),
        r#"[govctl]
id = "C-TEST"
title = "Test Clause"
kind = "normative"
status = "active"

[content]
text = "Test clause content."
"#,
    )?;
    Ok(())
}

#[test]
fn render_check_accepts_a_current_projection_and_rejects_a_stale_one() -> TestResult {
    let temp = init_project()?;
    let dir = temp.path();
    write_rfc(dir)?;

    let missing = run_commands(dir, &[&["render", "--check"]])?;
    assert!(missing.contains("exit: 1"), "{missing}");
    assert!(missing.contains("E0603"), "{missing}");
    assert!(missing.contains("missing"), "{missing}");
    assert!(!dir.join("docs/rfc/RFC-0001.md").exists());

    let rendered = run_commands(dir, &[&["render"]])?;
    assert!(rendered.contains("exit: 0"), "{rendered}");
    let path = dir.join("docs/rfc/RFC-0001.md");
    let current = fs::read_to_string(&path)?;

    let ok = run_commands(dir, &[&["render", "--check"]])?;
    assert!(ok.contains("exit: 0"), "{ok}");
    assert_eq!(fs::read_to_string(&path)?, current);

    fs::write(&path, format!("{current}\nstale\n"))?;
    let stale = run_commands(dir, &[&["render", "--check"]])?;
    assert!(stale.contains("exit: 1"), "{stale}");
    assert!(stale.contains("E0603"), "{stale}");
    assert!(stale.contains("stale"), "{stale}");
    assert_eq!(fs::read_to_string(&path)?, format!("{current}\nstale\n"));
    Ok(())
}

#[test]
fn render_check_reports_every_mismatch_and_rejects_dry_run() -> TestResult {
    let temp = init_project()?;
    let dir = temp.path();
    write_rfc(dir)?;
    let second = dir.join("gov/rfc/RFC-0002");
    fs::create_dir_all(second.join("clauses"))?;
    let first = fs::read_to_string(dir.join("gov/rfc/RFC-0001/rfc.toml"))?;
    fs::write(
        second.join("rfc.toml"),
        first.replace("RFC-0001", "RFC-0002"),
    )?;
    fs::write(
        second.join("clauses/C-TEST.toml"),
        fs::read_to_string(dir.join("gov/rfc/RFC-0001/clauses/C-TEST.toml"))?,
    )?;

    let missing = run_commands(dir, &[&["render", "--check"]])?;
    assert!(missing.contains("RFC-0001"), "{missing}");
    assert!(missing.contains("RFC-0002"), "{missing}");
    assert!(!dir.join("docs/rfc/RFC-0001.md").exists());
    assert!(!dir.join("docs/rfc/RFC-0002.md").exists());

    let conflict = run_commands(dir, &[&["--dry-run", "render", "--check"]])?;
    assert!(conflict.contains("exit: 1"), "{conflict}");
    assert!(
        conflict.contains("cannot be combined with --dry-run"),
        "{conflict}"
    );
    Ok(())
}
