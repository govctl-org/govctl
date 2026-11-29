//! Stale claim, loop, and lock cleanup.

mod common;

use common::{TestResult, init_project, run_commands};
use std::fs;

#[test]
fn loop_prune_completes_only_closed_work_and_keeps_rounds() -> TestResult {
    let temp = init_project()?;
    let dir = temp.path();
    fs::write(
        dir.join("gov/work/WI-2026-01-01-001.toml"),
        r#"[govctl]
id = "WI-2026-01-01-001"
title = "Closed"
status = "done"
created = "2026-01-01"

[content]
description = "Closed work"
"#,
    )?;
    fs::write(
        dir.join("gov/work/WI-2026-01-01-002.toml"),
        r#"[govctl]
id = "WI-2026-01-01-002"
title = "Still open"
status = "active"
created = "2026-01-01"
started = "2026-01-01"

[content]
description = "Open work"
"#,
    )?;
    let closed = r#"[loop]
id = "LOOP-2026-01-01-001"
state = "pending"
work = ["WI-2026-01-01-001"]
resolved = ["WI-2026-01-01-001"]

[dependencies]
"WI-2026-01-01-001" = []

[items.WI-2026-01-01-001]
status = "pending"
round_count = 0
"#;
    let open = closed
        .replace("LOOP-2026-01-01-001", "LOOP-2026-01-01-002")
        .replace("WI-2026-01-01-001", "WI-2026-01-01-002");
    fs::create_dir_all(dir.join(".govctl/loops/LOOP-2026-01-01-001/rounds"))?;
    fs::create_dir_all(dir.join(".govctl/loops/LOOP-2026-01-01-002/rounds"))?;
    fs::write(
        dir.join(".govctl/loops/LOOP-2026-01-01-001/state.toml"),
        closed,
    )?;
    fs::write(
        dir.join(".govctl/loops/LOOP-2026-01-01-001/rounds/round-001.toml"),
        "round record stays\n",
    )?;
    fs::write(
        dir.join(".govctl/loops/LOOP-2026-01-01-002/state.toml"),
        open,
    )?;

    let preview = run_commands(dir, &[&["--dry-run", "loop", "prune"]])?;
    assert!(preview.contains("exit: 0"), "{preview}");
    assert!(preview.contains("LOOP-2026-01-01-001"), "{preview}");
    let pending = fs::read_to_string(dir.join(".govctl/loops/LOOP-2026-01-01-001/state.toml"))?;
    assert!(pending.contains("state = \"pending\""), "{pending}");

    let pruned = run_commands(dir, &[&["loop", "prune"]])?;
    assert!(pruned.contains("exit: 0"), "{pruned}");
    let completed = fs::read_to_string(dir.join(".govctl/loops/LOOP-2026-01-01-001/state.toml"))?;
    assert!(completed.contains("state = \"completed\""), "{completed}");
    assert!(
        dir.join(".govctl/loops/LOOP-2026-01-01-001/rounds/round-001.toml")
            .is_file()
    );
    let untouched = fs::read_to_string(dir.join(".govctl/loops/LOOP-2026-01-01-002/state.toml"))?;
    assert!(untouched.contains("state = \"pending\""), "{untouched}");

    fs::write(
        dir.join("gov/work/WI-2026-01-01-003.toml"),
        r#"[govctl]
id = "WI-2026-01-01-003"
title = "Cancelled"
status = "cancelled"
created = "2026-01-01"

[content]
description = "Cancelled work"
"#,
    )?;
    fs::create_dir_all(dir.join(".govctl/loops/LOOP-2026-01-01-003"))?;
    fs::write(
        dir.join(".govctl/loops/LOOP-2026-01-01-003/state.toml"),
        r#"[loop]
id = "LOOP-2026-01-01-003"
state = "paused"
work = ["WI-2026-01-01-003"]
resolved = ["WI-2026-01-01-003"]

[dependencies]
"WI-2026-01-01-003" = []

[items.WI-2026-01-01-003]
status = "pending"
round_count = 0
"#,
    )?;
    fs::create_dir_all(dir.join(".govctl/loops/LOOP-2026-01-01-004"))?;
    fs::write(
        dir.join(".govctl/loops/LOOP-2026-01-01-004/state.toml"),
        closed
            .replace("LOOP-2026-01-01-001", "LOOP-2026-01-01-004")
            .replace("state = \"pending\"", "state = \"completed\""),
    )?;
    fs::create_dir_all(dir.join(".govctl/loops/LOOP-2026-01-01-005"))?;
    fs::write(
        dir.join(".govctl/loops/LOOP-2026-01-01-005/state.toml"),
        r#"[loop]
id = "LOOP-2026-01-01-005"
state = "pending"
work = []
resolved = []

[dependencies]

[items]
"#,
    )?;

    let pruned = run_commands(dir, &[&["loop", "prune"]])?;
    assert!(
        pruned.contains("Completed loop LOOP-2026-01-01-003"),
        "{pruned}"
    );
    assert!(!pruned.contains("LOOP-2026-01-01-004"), "{pruned}");
    assert!(!pruned.contains("LOOP-2026-01-01-005"), "{pruned}");
    let paused = fs::read_to_string(dir.join(".govctl/loops/LOOP-2026-01-01-003/state.toml"))?;
    assert!(paused.contains("state = \"completed\""), "{paused}");
    let already = fs::read_to_string(dir.join(".govctl/loops/LOOP-2026-01-01-004/state.toml"))?;
    assert!(already.contains("state = \"completed\""), "{already}");
    let empty = fs::read_to_string(dir.join(".govctl/loops/LOOP-2026-01-01-005/state.toml"))?;
    assert!(empty.contains("state = \"pending\""), "{empty}");
    Ok(())
}

#[test]
fn status_reports_one_bad_loop_and_still_warns_about_another() -> TestResult {
    let temp = init_project()?;
    let dir = temp.path();
    fs::write(
        dir.join("gov/work/WI-2026-01-01-001.toml"),
        r#"[govctl]
id = "WI-2026-01-01-001"
title = "Closed"
status = "done"
created = "2026-01-01"

[content]
description = "Closed work"
"#,
    )?;
    fs::create_dir_all(dir.join(".govctl/loops/LOOP-2026-01-01-001"))?;
    fs::write(
        dir.join(".govctl/loops/LOOP-2026-01-01-001/state.toml"),
        r#"[loop]
id = "LOOP-2026-01-01-001"
state = "pending"
work = ["WI-2026-01-01-001"]
resolved = ["WI-2026-01-01-001"]

[dependencies]
"WI-2026-01-01-001" = []

[items.WI-2026-01-01-001]
status = "pending"
round_count = 0
"#,
    )?;
    fs::create_dir_all(dir.join(".govctl/loops/LOOP-2026-01-01-002"))?;
    fs::write(
        dir.join(".govctl/loops/LOOP-2026-01-01-002/state.toml"),
        "not toml\n",
    )?;

    let output = run_commands(dir, &[&["status"]])?;
    assert!(output.contains("exit: 0"), "{output}");
    assert!(
        output.contains("LOOP-2026-01-01-001") && output.contains("W0117"),
        "{output}"
    );
    assert!(output.contains("Could not read loop state"), "{output}");
    Ok(())
}

#[cfg(unix)]
#[test]
fn loop_prune_continues_after_one_loop_cannot_be_written() -> TestResult {
    use std::os::unix::fs::PermissionsExt;

    let temp = init_project()?;
    let dir = temp.path();
    for (id, seq) in [
        ("LOOP-2026-01-01-001", "001"),
        ("LOOP-2026-01-01-002", "002"),
    ] {
        fs::write(
            dir.join(format!("gov/work/WI-2026-01-01-{seq}.toml")),
            format!(
                r#"[govctl]
id = "WI-2026-01-01-{seq}"
title = "Closed"
status = "done"
created = "2026-01-01"

[content]
description = "Closed work"
"#
            ),
        )?;
        let loop_dir = dir.join(format!(".govctl/loops/{id}"));
        fs::create_dir_all(&loop_dir)?;
        fs::write(
            loop_dir.join("state.toml"),
            format!(
                r#"[loop]
id = "{id}"
state = "pending"
work = ["WI-2026-01-01-{seq}"]
resolved = ["WI-2026-01-01-{seq}"]

[dependencies]
"WI-2026-01-01-{seq}" = []

[items.WI-2026-01-01-{seq}]
status = "pending"
round_count = 0
"#
            ),
        )?;
    }
    let blocked = dir.join(".govctl/loops/LOOP-2026-01-01-001");
    let mut perms = fs::metadata(&blocked)?.permissions();
    perms.set_mode(0o555);
    fs::set_permissions(&blocked, perms)?;
    struct Restore(std::path::PathBuf);
    impl Drop for Restore {
        fn drop(&mut self) {
            if let Ok(metadata) = fs::metadata(&self.0) {
                let mut perms = metadata.permissions();
                perms.set_mode(0o755);
                let _ = fs::set_permissions(&self.0, perms);
            }
        }
    }
    let _restore = Restore(blocked.clone());
    let probe = blocked.join(".write-probe");
    if fs::write(&probe, b"probe").is_ok() {
        let _ = fs::remove_file(&probe);
        return Ok(());
    }

    let output = run_commands(dir, &[&["loop", "prune"]])?;
    assert!(output.contains("exit: 1"), "{output}");
    assert!(
        output.contains("Completed loop LOOP-2026-01-01-002"),
        "{output}"
    );
    let blocked_state = fs::read_to_string(blocked.join("state.toml"))?;
    assert!(
        blocked_state.contains("state = \"pending\""),
        "{blocked_state}"
    );
    let written = fs::read_to_string(dir.join(".govctl/loops/LOOP-2026-01-01-002/state.toml"))?;
    assert!(written.contains("state = \"completed\""), "{written}");
    Ok(())
}

#[test]
fn loop_prune_reports_when_nothing_can_be_completed() -> TestResult {
    let temp = init_project()?;
    let output = run_commands(temp.path(), &[&["loop", "prune"]])?;
    assert!(output.contains("exit: 0"), "{output}");
    assert!(output.contains("No loops to complete"), "{output}");
    Ok(())
}

#[test]
fn status_warns_about_the_legacy_lock_and_leaves_it() -> TestResult {
    let temp = init_project()?;
    let dir = temp.path();
    fs::write(dir.join("gov/.govctl.lock"), "legacy\n")?;
    let output = run_commands(dir, &[&["status"]])?;
    assert!(output.contains("exit: 0"), "{output}");
    assert!(output.contains("W0117"), "{output}");
    assert!(output.contains("gov/.govctl.lock"), "{output}");
    assert_eq!(fs::read(dir.join("gov/.govctl.lock"))?, b"legacy\n");
    Ok(())
}
