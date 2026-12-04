//! [[RFC-0002:C-CHECK-POLICY]]

mod common;

use common::{TestResult, init_project, run_commands};
use std::fs;

fn project_with_bare_reference() -> Result<(tempfile::TempDir, String), Box<dyn std::error::Error>>
{
    let temp_dir = init_project()?;
    let dir = temp_dir.path();
    let output = run_commands(
        dir,
        &[&["adr", "new", "Decision"], &["work", "new", "Task"]],
    )?;
    let work = output
        .lines()
        .find(|line| line.starts_with("WI-"))
        .ok_or("no work item")?
        .trim()
        .to_string();
    run_commands(
        dir,
        &[&[
            "work",
            "edit",
            &work,
            "description",
            "--set",
            "See ADR-0001 and [[ADR-0001]].",
        ]],
    )?;
    Ok((temp_dir, work))
}

#[test]
fn severity_overrides_raise_warnings_and_reject_bad_entries() -> TestResult {
    let (temp_dir, _) = project_with_bare_reference()?;
    let dir = temp_dir.path();
    let before = run_commands(dir, &[&["check"]])?;
    assert!(
        before.contains("warning[W0112]") && before.contains("exit: 0"),
        "{before}"
    );

    let config = dir.join("gov/config.toml");
    let mut text = fs::read_to_string(&config)?;
    text.push_str("\n[check.severity]\nW0112 = \"error\"\n");
    fs::write(&config, &text)?;
    let raised = run_commands(dir, &[&["check"]])?;
    assert!(
        raised.contains("error[W0112]") && raised.contains("exit: 1"),
        "{raised}"
    );

    for bad in [
        "E0101 = \"error\"\n",
        "W0108 = \"warning\"\n",
        "W9999 = \"error\"\n",
    ] {
        fs::write(&config, format!("{text}{bad}"))?;
        let rejected = run_commands(dir, &[&["check"]])?;
        assert!(
            rejected.contains("error[E0501]") && rejected.contains("[check.severity]"),
            "{bad}: {rejected}"
        );
    }
    Ok(())
}

#[test]
fn fix_wraps_bare_ids_and_dry_run_writes_nothing() -> TestResult {
    let (temp_dir, work) = project_with_bare_reference()?;
    let dir = temp_dir.path();
    let file = dir.join(format!("gov/work/{work}.toml"));
    let before = fs::read_to_string(&file)?;
    let preview = run_commands(dir, &[&["check", "--fix", "--dry-run"]])?;
    assert!(
        preview.contains(&format!("Would fix {work} description")),
        "{preview}"
    );
    assert_eq!(fs::read_to_string(&file)?, before);

    let fixed = run_commands(
        dir,
        &[&["check", "--fix"], &["work", "get", &work, "description"]],
    )?;
    assert!(
        fixed.contains("See [[ADR-0001]] and [[ADR-0001]]."),
        "{fixed}"
    );
    assert!(!fixed.contains("W0112"), "{fixed}");

    let again = run_commands(dir, &[&["check", "--fix"]])?;
    assert!(
        again.contains("No bare artifact references to fix"),
        "{again}"
    );
    Ok(())
}
