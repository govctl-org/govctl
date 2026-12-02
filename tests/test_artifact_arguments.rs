//! [[RFC-0002:C-ARTIFACT-ARGUMENTS]]: artifact arguments resolve by exact ID only.

mod common;

use common::{TestResult, init_project, run_commands};

#[test]
fn partial_ids_do_not_resolve_to_an_artifact() -> TestResult {
    let temp_dir = init_project()?;
    for title in [
        "One", "Two", "Three", "Four", "Five", "Six", "Seven", "Eight", "Nine", "Ten",
    ] {
        run_commands(temp_dir.path(), &[&["adr", "new", title]])?;
    }
    let work = run_commands(temp_dir.path(), &[&["work", "new", "Task"]])?;
    let work_id = work
        .lines()
        .find(|line| line.starts_with("WI-"))
        .ok_or("work new prints the ID")?
        .trim()
        .to_string();

    for args in [
        &["adr", "accept", "01", "--force"][..],
        &["adr", "get", "01", "title"][..],
        &["adr", "show", "0010"][..],
    ] {
        let output = run_commands(temp_dir.path(), &[args])?;
        assert!(output.contains("exit: 1"), "{args:?}: {output}");
    }
    let accepted = run_commands(temp_dir.path(), &[&["adr", "list", "accepted"]])?;
    assert!(
        !accepted.contains("ADR-00"),
        "no ADR may be accepted: {accepted}"
    );

    let partial = work_id.trim_start_matches("WI-").to_string();
    let output = run_commands(temp_dir.path(), &[&["work", "move", &partial, "active"]])?;
    assert!(output.contains("exit: 1"), "{output}");

    let exact = run_commands(temp_dir.path(), &[&["work", "move", &work_id, "active"]])?;
    assert!(exact.contains("exit: 0"), "{exact}");
    let by_path = format!("gov/work/{work_id}.toml");
    let shown = run_commands(temp_dir.path(), &[&["work", "show", &work_id]])?;
    assert!(
        shown.contains("exit: 0") && shown.contains("Task"),
        "{shown}"
    );
    assert!(temp_dir.path().join(by_path).exists());
    Ok(())
}
