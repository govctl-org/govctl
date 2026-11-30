//! ADR ID filenames and the field merge driver.

mod common;

use common::{TestResult, init_project, run_commands, run_commands_with_env};
use std::fs;
use std::process::Command;

#[test]
fn adr_new_writes_an_id_file_and_refuses_to_overwrite_it() -> TestResult {
    let temp = init_project()?;
    let dir = temp.path();
    let created = run_commands(dir, &[&["adr", "new", "Long Decision Title"]])?;
    assert!(created.contains("exit: 0"), "{created}");
    assert!(created.contains("gov/adr/ADR-0001.toml"), "{created}");
    assert!(
        !dir.join("gov/adr/ADR-0001-long-decision-title.toml")
            .exists()
    );
    let occupied = fs::read_to_string(dir.join("gov/adr/ADR-0001.toml"))?;

    let again = run_commands(dir, &[&["adr", "new", "Another Title"]])?;
    assert!(again.contains("exit: 0"), "{again}");
    assert!(dir.join("gov/adr/ADR-0002.toml").is_file(), "{again}");

    fs::remove_file(dir.join("gov/adr/ADR-0002.toml"))?;
    fs::write(dir.join("gov/adr/ADR-0002.toml"), &occupied)?;
    let blocked = run_commands(dir, &[&["adr", "new", "Blocked"]])?;
    assert!(blocked.contains("exit: 0"), "{blocked}");
    assert!(dir.join("gov/adr/ADR-0003.toml").is_file(), "{blocked}");
    assert_eq!(
        fs::read_to_string(dir.join("gov/adr/ADR-0002.toml"))?,
        occupied
    );
    Ok(())
}

#[test]
fn merge_driver_regenerates_a_docs_projection_without_line_merging() -> TestResult {
    let temp = init_project()?;
    let dir = temp.path();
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
    let rendered = run_commands(dir, &[&["rfc", "render", "RFC-0001"]])?;
    assert!(rendered.contains("exit: 0"), "{rendered}");
    let expected = fs::read_to_string(dir.join("docs/rfc/RFC-0001.md"))?;
    let source_before = fs::read(rfc_dir.join("rfc.toml"))?;
    let clause_before = fs::read(rfc_dir.join("clauses/C-TEST.toml"))?;
    let ancestor = dir.join("ancestor.md");
    let current = dir.join("current.md");
    let other = dir.join("other.md");
    fs::write(&ancestor, "ancestor junk\n")?;
    fs::write(
        &current,
        "<<<<<<< ours\ncurrent junk\n=======\nother junk\n>>>>>>> theirs\n",
    )?;
    fs::write(&other, "other junk\n")?;

    let output = run_commands(
        dir,
        &[&[
            "merge-driver",
            "merge",
            ancestor.to_str().unwrap(),
            current.to_str().unwrap(),
            other.to_str().unwrap(),
            "docs/rfc/RFC-0001.md",
        ]],
    )?;
    assert!(output.contains("exit: 0"), "{output}");
    assert!(!output.contains("<<<<<<<"), "{output}");
    assert_eq!(fs::read_to_string(&current)?, expected);
    assert_eq!(fs::read(rfc_dir.join("rfc.toml"))?, source_before);
    assert_eq!(
        fs::read(rfc_dir.join("clauses/C-TEST.toml"))?,
        clause_before
    );
    Ok(())
}

#[test]
fn adr_new_counts_an_id_stored_under_another_file_name() -> TestResult {
    let temp = init_project()?;
    let dir = temp.path();
    fs::create_dir_all(dir.join("gov/adr"))?;
    fs::write(
        dir.join("gov/adr/decision.toml"),
        "[govctl]\nid = \"ADR-0005\"\n",
    )?;
    let output = run_commands(dir, &[&["adr", "new", "Next"]])?;
    assert!(output.contains("exit: 0"), "{output}");
    assert!(dir.join("gov/adr/ADR-0006.toml").is_file(), "{output}");
    assert!(dir.join("gov/adr/decision.toml").is_file());
    Ok(())
}

#[test]
fn merge_driver_install_dry_run_does_not_write() -> TestResult {
    let temp = init_project()?;
    let dir = temp.path();
    Command::new("git")
        .args(["init"])
        .current_dir(dir)
        .status()?;
    let output = run_commands(dir, &[&["--dry-run", "merge-driver", "install"]])?;
    assert!(output.contains("exit: 0"), "{output}");
    assert!(output.contains("Dry run"), "{output}");
    assert!(!dir.join(".gitattributes").exists());
    Ok(())
}

#[test]
fn merge_driver_install_is_idempotent() -> TestResult {
    let temp = init_project()?;
    let dir = temp.path();
    Command::new("git")
        .args(["init"])
        .current_dir(dir)
        .status()?;
    let first = run_commands(dir, &[&["merge-driver", "install"]])?;
    assert!(first.contains("exit: 0"), "{first}");
    let second = run_commands(dir, &[&["merge-driver", "install"]])?;
    assert!(second.contains("exit: 0"), "{second}");
    let attributes = fs::read_to_string(dir.join(".gitattributes"))?;
    assert_eq!(
        attributes
            .lines()
            .filter(|line| *line == "gov/**/*.toml merge=govctl")
            .count(),
        1,
        "{attributes}"
    );
    assert!(
        attributes.contains("docs/rfc/**/*.md merge=govctl"),
        "{attributes}"
    );
    assert!(
        !attributes.contains("docs/**/*.md merge=govctl"),
        "{attributes}"
    );
    Ok(())
}

#[test]
fn rendered_docs_include_both_sides_of_a_merged_source() -> TestResult {
    let temp = init_project()?;
    let dir = temp.path();
    Command::new("git")
        .args(["init", "-b", "main"])
        .current_dir(dir)
        .status()?;
    Command::new("git")
        .args(["config", "user.email", "dev@example.com"])
        .current_dir(dir)
        .status()?;
    Command::new("git")
        .args(["config", "user.name", "Dev"])
        .current_dir(dir)
        .status()?;

    fs::create_dir_all(dir.join("gov/adr"))?;
    let adr = dir.join("gov/adr/ADR-0001.toml");
    fs::write(
        &adr,
        r#"[govctl]
id = "ADR-0001"
title = "Merged"
status = "proposed"
date = "2026-01-01"
refs = ["RFC-0001"]

[content]
context = "Base"
decision = "Base"
consequences = "Base"
"#,
    )?;
    let rendered = run_commands(dir, &[&["adr", "render", "ADR-0001"]])?;
    assert!(rendered.contains("exit: 0"), "{rendered}");
    commit_all(dir, "base")?;

    Command::new("git")
        .args(["checkout", "-b", "other"])
        .current_dir(dir)
        .status()?;
    fs::write(
        &adr,
        fs::read_to_string(&adr)?.replace("RFC-0001", "RFC-0002"),
    )?;
    let rendered = run_commands(dir, &[&["adr", "render", "ADR-0001"]])?;
    assert!(rendered.contains("exit: 0"), "{rendered}");
    commit_all(dir, "other")?;

    Command::new("git")
        .args(["checkout", "main"])
        .current_dir(dir)
        .status()?;
    fs::write(
        &adr,
        fs::read_to_string(&adr)?.replace(
            "refs = [\"RFC-0001\"]",
            "refs = [\"RFC-0001\", \"RFC-0003\"]",
        ),
    )?;
    let rendered = run_commands(dir, &[&["adr", "render", "ADR-0001"]])?;
    assert!(rendered.contains("exit: 0"), "{rendered}");
    commit_all(dir, "current")?;

    let installed = run_commands(dir, &[&["merge-driver", "install"]])?;
    assert!(installed.contains("exit: 0"), "{installed}");
    let merge = Command::new("git")
        .args(["merge", "other", "--no-edit"])
        .current_dir(dir)
        .output()?;
    let merge_text = format!(
        "{}{}",
        String::from_utf8_lossy(&merge.stdout),
        String::from_utf8_lossy(&merge.stderr)
    );
    assert!(merge.status.success(), "{merge_text}");
    let toml = fs::read_to_string(&adr)?;
    let markdown = fs::read_to_string(dir.join("docs/adr/ADR-0001.md"))?;
    assert!(
        toml.contains("RFC-0002") && toml.contains("RFC-0003"),
        "toml:\n{toml}\nmerge:\n{merge_text}"
    );
    assert!(
        markdown.contains("RFC-0002"),
        "markdown:\n{markdown}\nmerge:\n{merge_text}"
    );
    assert!(markdown.contains("RFC-0003"), "{markdown}");
    assert!(!markdown.contains("<<<<<<<"), "{markdown}");
    Ok(())
}

#[test]
fn a_field_conflict_in_the_source_leaves_the_projection_unwritten() -> TestResult {
    let temp = init_project()?;
    let dir = temp.path();
    Command::new("git")
        .args(["init", "-b", "main"])
        .current_dir(dir)
        .status()?;
    Command::new("git")
        .args(["config", "user.email", "dev@example.com"])
        .current_dir(dir)
        .status()?;
    Command::new("git")
        .args(["config", "user.name", "Dev"])
        .current_dir(dir)
        .status()?;

    fs::create_dir_all(dir.join("gov/adr"))?;
    let adr = dir.join("gov/adr/ADR-0001.toml");
    fs::write(
        &adr,
        r#"[govctl]
id = "ADR-0001"
title = "Merged"
status = "proposed"
date = "2026-01-01"
refs = ["RFC-0001"]

[content]
context = "Base"
decision = "Base"
consequences = "Base"
"#,
    )?;
    let rendered = run_commands(dir, &[&["adr", "render", "ADR-0001"]])?;
    assert!(rendered.contains("exit: 0"), "{rendered}");
    commit_all(dir, "base")?;

    Command::new("git")
        .args(["checkout", "-b", "other"])
        .current_dir(dir)
        .status()?;
    fs::write(
        &adr,
        fs::read_to_string(&adr)?.replace("Base", "Other side"),
    )?;
    let rendered = run_commands(dir, &[&["adr", "render", "ADR-0001"]])?;
    assert!(rendered.contains("exit: 0"), "{rendered}");
    commit_all(dir, "other")?;

    Command::new("git")
        .args(["checkout", "main"])
        .current_dir(dir)
        .status()?;
    fs::write(
        &adr,
        fs::read_to_string(&adr)?.replace("decision = \"Base\"", "decision = \"Current side\""),
    )?;
    let rendered = run_commands(dir, &[&["adr", "render", "ADR-0001"]])?;
    assert!(rendered.contains("exit: 0"), "{rendered}");
    commit_all(dir, "current")?;

    let projection = fs::read_to_string(dir.join("docs/adr/ADR-0001.md"))?;
    let other_oid = Command::new("git")
        .args(["rev-parse", "other"])
        .current_dir(dir)
        .output()?;
    assert!(other_oid.status.success());
    let other_oid = String::from_utf8(other_oid.stdout)?.trim().to_string();
    let head_key = format!("GITHEAD_{other_oid}");
    let current = dir.join("current.md");
    fs::write(&current, "do not replace\n")?;
    let ancestor = dir.join("ancestor.md");
    let other = dir.join("other.md");
    fs::write(&ancestor, "ancestor\n")?;
    fs::write(&other, "other\n")?;

    let output = run_commands_with_env(
        dir,
        &[&[
            "merge-driver",
            "merge",
            ancestor.to_str().unwrap(),
            current.to_str().unwrap(),
            other.to_str().unwrap(),
            "docs/adr/ADR-0001.md",
        ]],
        &[(&head_key, "other")],
    )?;
    assert!(output.contains("exit: 1"), "{output}");
    assert!(!output.contains("<<<<<<<"), "{output}");
    assert_eq!(fs::read_to_string(&current)?, "do not replace\n");
    assert_eq!(
        fs::read_to_string(dir.join("docs/adr/ADR-0001.md"))?,
        projection
    );
    Ok(())
}

#[test]
fn merge_driver_install_requires_a_git_repository() -> TestResult {
    let temp = init_project()?;
    let output = run_commands(temp.path(), &[&["merge-driver", "install"]])?;
    assert!(output.contains("exit: 1"), "{output}");
    assert!(!temp.path().join(".gitattributes").exists());
    Ok(())
}

#[test]
fn merge_driver_rejects_an_unrelated_path() -> TestResult {
    let temp = init_project()?;
    let dir = temp.path();
    let ancestor = dir.join("ancestor.txt");
    let current = dir.join("current.txt");
    let other = dir.join("other.txt");
    fs::write(&ancestor, "a\n")?;
    fs::write(&current, "b\n")?;
    fs::write(&other, "c\n")?;
    let output = run_commands(
        dir,
        &[&[
            "merge-driver",
            "merge",
            ancestor.to_str().unwrap(),
            current.to_str().unwrap(),
            other.to_str().unwrap(),
            "README.txt",
        ]],
    )?;
    assert!(output.contains("exit: 1"), "{output}");
    assert!(output.contains("does not handle"), "{output}");
    assert_eq!(fs::read_to_string(&current)?, "b\n");
    Ok(())
}

#[test]
fn merge_driver_writes_both_scalar_values() -> TestResult {
    let temp = init_project()?;
    let dir = temp.path();
    let ancestor = dir.join("ancestor.toml");
    let current = dir.join("current.toml");
    let other = dir.join("other.toml");
    fs::write(&ancestor, "title = \"base\"\n")?;
    fs::write(&current, "title = \"ours\"\n")?;
    fs::write(&other, "title = \"theirs\"\n")?;
    let output = run_commands(
        dir,
        &[&[
            "merge-driver",
            "merge",
            ancestor.to_str().unwrap(),
            current.to_str().unwrap(),
            other.to_str().unwrap(),
            "gov/adr/ADR-0001.toml",
        ]],
    )?;
    assert!(output.contains("exit: 1"), "{output}");
    let merged = fs::read_to_string(&current)?;
    assert!(
        merged.contains("ours") && merged.contains("theirs"),
        "{merged}"
    );
    assert!(merged.contains("<<<<<<<"), "{merged}");
    Ok(())
}

#[test]
fn merge_driver_reports_a_missing_docs_source() -> TestResult {
    let temp = init_project()?;
    let dir = temp.path();
    let ancestor = dir.join("ancestor.md");
    let current = dir.join("current.md");
    let other = dir.join("other.md");
    fs::write(&ancestor, "ancestor\n")?;
    fs::write(&current, "leave this\n")?;
    fs::write(&other, "other\n")?;
    let output = run_commands(
        dir,
        &[&[
            "merge-driver",
            "merge",
            ancestor.to_str().unwrap(),
            current.to_str().unwrap(),
            other.to_str().unwrap(),
            "docs/adr/ADR-0099.md",
        ]],
    )?;
    assert!(output.contains("exit: 1"), "{output}");
    assert!(!output.contains("<<<<<<<"), "{output}");
    assert_eq!(fs::read_to_string(&current)?, "leave this\n");
    Ok(())
}

#[test]
fn merge_driver_regenerates_a_work_projection() -> TestResult {
    let temp = init_project()?;
    let dir = temp.path();
    fs::create_dir_all(dir.join("gov/work"))?;
    fs::write(
        dir.join("gov/work/WI-2026-01-01-001.toml"),
        r#"[govctl]
id = "WI-2026-01-01-001"
title = "Merged work"
status = "queue"
created = "2026-01-01"

[content]
description = "Both sides stay in the source."
"#,
    )?;
    let rendered = run_commands(dir, &[&["work", "render", "WI-2026-01-01-001"]])?;
    assert!(rendered.contains("exit: 0"), "{rendered}");
    let expected = fs::read_to_string(dir.join("docs/work/WI-2026-01-01-001.md"))?;
    let ancestor = dir.join("ancestor.md");
    let current = dir.join("current.md");
    let other = dir.join("other.md");
    fs::write(&ancestor, "ancestor\n")?;
    fs::write(
        &current,
        "<<<<<<< current\nours\n=======\ntheirs\n>>>>>>> other\n",
    )?;
    fs::write(&other, "other\n")?;
    let output = run_commands(
        dir,
        &[&[
            "merge-driver",
            "merge",
            ancestor.to_str().unwrap(),
            current.to_str().unwrap(),
            other.to_str().unwrap(),
            "docs/work/WI-2026-01-01-001.md",
        ]],
    )?;
    assert!(output.contains("exit: 0"), "{output}");
    assert_eq!(fs::read_to_string(&current)?, expected);
    assert!(!expected.contains("<<<<<<<"));
    Ok(())
}

#[test]
fn adr_new_dry_run_does_not_create_the_file() -> TestResult {
    let temp = init_project()?;
    let output = run_commands(temp.path(), &[&["--dry-run", "adr", "new", "Preview"]])?;
    assert!(output.contains("exit: 0"), "{output}");
    assert!(!temp.path().join("gov/adr/ADR-0001.toml").exists());
    Ok(())
}

#[test]
fn merge_driver_install_keeps_an_existing_attributes_line() -> TestResult {
    let temp = init_project()?;
    let dir = temp.path();
    Command::new("git")
        .args(["init"])
        .current_dir(dir)
        .status()?;
    fs::write(dir.join(".gitattributes"), "* text=auto")?;
    let output = run_commands(dir, &[&["merge-driver", "install"]])?;
    assert!(output.contains("exit: 0"), "{output}");
    let attributes = fs::read_to_string(dir.join(".gitattributes"))?;
    assert!(attributes.starts_with("* text=auto\n"), "{attributes}");
    assert!(
        attributes.contains("gov/**/*.toml merge=govctl"),
        "{attributes}"
    );
    Ok(())
}

#[test]
fn merge_driver_install_leaves_an_existing_driver_command() -> TestResult {
    let temp = init_project()?;
    let dir = temp.path();
    Command::new("git")
        .args(["init"])
        .current_dir(dir)
        .status()?;
    Command::new("git")
        .args(["config", "merge.govctl.driver", "sentinel %O %A %B %P"])
        .current_dir(dir)
        .status()?;
    Command::new("git")
        .args(["config", "merge.govctl.name", "sentinel"])
        .current_dir(dir)
        .status()?;
    let output = run_commands(dir, &[&["merge-driver", "install"]])?;
    assert!(output.contains("exit: 0"), "{output}");
    let driver = Command::new("git")
        .args(["config", "--local", "--get", "merge.govctl.driver"])
        .current_dir(dir)
        .output()?;
    assert!(driver.status.success());
    assert_eq!(
        String::from_utf8(driver.stdout)?.trim(),
        "sentinel %O %A %B %P"
    );
    let attributes = fs::read_to_string(dir.join(".gitattributes"))?;
    assert!(
        attributes.contains("gov/**/*.toml merge=govctl"),
        "{attributes}"
    );
    Ok(())
}

#[test]
fn merge_driver_merge_dry_run_does_not_write() -> TestResult {
    let temp = init_project()?;
    let dir = temp.path();
    let ancestor = dir.join("ancestor.toml");
    let current = dir.join("current.toml");
    let other = dir.join("other.toml");
    fs::write(&ancestor, "title = \"base\"\n")?;
    fs::write(&current, "title = \"ours\"\n")?;
    fs::write(&other, "title = \"theirs\"\n")?;
    let output = run_commands(
        dir,
        &[&[
            "--dry-run",
            "merge-driver",
            "merge",
            ancestor.to_str().unwrap(),
            current.to_str().unwrap(),
            other.to_str().unwrap(),
            "gov/adr/ADR-0001.toml",
        ]],
    )?;
    assert!(output.contains("exit: 1"), "{output}");
    assert_eq!(fs::read_to_string(&current)?, "title = \"ours\"\n");
    Ok(())
}

#[test]
fn a_one_sided_source_change_is_what_the_projection_renders() -> TestResult {
    let temp = init_project()?;
    let dir = temp.path();
    init_git(dir)?;
    fs::create_dir_all(dir.join("gov/adr"))?;
    let adr = dir.join("gov/adr/ADR-0001.toml");
    fs::write(
        &adr,
        r#"[govctl]
id = "ADR-0001"
title = "Merged"
status = "proposed"
date = "2026-01-01"
refs = ["RFC-0001", "RFC-0002"]

[content]
context = "Base"
decision = "Base"
consequences = "Base"
"#,
    )?;
    assert!(run_commands(dir, &[&["adr", "render", "ADR-0001"]])?.contains("exit: 0"));
    commit_all(dir, "base")?;

    Command::new("git")
        .args(["checkout", "-b", "other"])
        .current_dir(dir)
        .status()?;
    fs::write(
        &adr,
        fs::read_to_string(&adr)?.replace(", \"RFC-0002\"", ""),
    )?;
    assert!(run_commands(dir, &[&["adr", "render", "ADR-0001"]])?.contains("exit: 0"));
    commit_all(dir, "other")?;

    Command::new("git")
        .args(["checkout", "main"])
        .current_dir(dir)
        .status()?;
    let markdown = dir.join("docs/adr/ADR-0001.md");
    fs::write(
        &markdown,
        format!(
            "{}\n<!-- current -->\n",
            fs::read_to_string(&markdown)?.trim_end()
        ),
    )?;
    commit_all(dir, "current")?;

    assert!(run_commands(dir, &[&["merge-driver", "install"]])?.contains("exit: 0"));
    let merge = Command::new("git")
        .args(["merge", "other", "--no-edit"])
        .current_dir(dir)
        .output()?;
    let merge_text = format!(
        "{}{}",
        String::from_utf8_lossy(&merge.stdout),
        String::from_utf8_lossy(&merge.stderr)
    );
    assert!(merge.status.success(), "{merge_text}");
    let rendered = fs::read_to_string(&markdown)?;
    assert!(!rendered.contains("RFC-0002"), "{rendered}\n{merge_text}");
    assert!(rendered.contains("RFC-0001"), "{rendered}");
    Ok(())
}

#[test]
fn a_clause_added_on_the_other_side_is_in_the_projection() -> TestResult {
    let temp = init_project()?;
    let dir = temp.path();
    init_git(dir)?;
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
clauses = ["clauses/C-ONE.toml"]

[[changelog]]
version = "0.1.0"
date = "2026-01-01"
notes = "Initial draft"
"#,
    )?;
    fs::write(
        rfc_dir.join("clauses/C-ONE.toml"),
        r#"[govctl]
id = "C-ONE"
title = "One"
kind = "normative"
status = "active"

[content]
text = "Current clause stays."
"#,
    )?;
    assert!(run_commands(dir, &[&["rfc", "render", "RFC-0001"]])?.contains("exit: 0"));
    commit_all(dir, "base")?;

    Command::new("git")
        .args(["checkout", "-b", "other"])
        .current_dir(dir)
        .status()?;
    fs::write(
        rfc_dir.join("rfc.toml"),
        fs::read_to_string(rfc_dir.join("rfc.toml"))?.replace(
            "clauses = [\"clauses/C-ONE.toml\"]",
            "clauses = [\"clauses/C-ONE.toml\", \"clauses/C-TWO.toml\"]",
        ),
    )?;
    fs::write(
        rfc_dir.join("clauses/C-TWO.toml"),
        r#"[govctl]
id = "C-TWO"
title = "Two"
kind = "normative"
status = "active"

[content]
text = "Other clause arrives."
"#,
    )?;
    assert!(run_commands(dir, &[&["rfc", "render", "RFC-0001"]])?.contains("exit: 0"));
    commit_all(dir, "other")?;

    Command::new("git")
        .args(["checkout", "main"])
        .current_dir(dir)
        .status()?;
    fs::write(
        rfc_dir.join("clauses/C-ONE.toml"),
        fs::read_to_string(rfc_dir.join("clauses/C-ONE.toml"))?
            .replace("Current clause stays.", "Current clause changed."),
    )?;
    assert!(run_commands(dir, &[&["rfc", "render", "RFC-0001"]])?.contains("exit: 0"));
    commit_all(dir, "current")?;

    assert!(run_commands(dir, &[&["merge-driver", "install"]])?.contains("exit: 0"));
    let merge = Command::new("git")
        .args(["merge", "other", "--no-edit"])
        .current_dir(dir)
        .output()?;
    let merge_text = format!(
        "{}{}",
        String::from_utf8_lossy(&merge.stdout),
        String::from_utf8_lossy(&merge.stderr)
    );
    assert!(merge.status.success(), "{merge_text}");
    let rendered = fs::read_to_string(dir.join("docs/rfc/RFC-0001.md"))?;
    assert!(
        rendered.contains("Current clause changed."),
        "{rendered}\n{merge_text}"
    );
    assert!(rendered.contains("Other clause arrives."), "{rendered}");
    Ok(())
}

#[test]
fn an_unrelated_adr_conflict_does_not_block_another_projection() -> TestResult {
    let temp = init_project()?;
    let dir = temp.path();
    init_git(dir)?;
    fs::create_dir_all(dir.join("gov/adr"))?;
    let first = dir.join("gov/adr/ADR-0001.toml");
    let second = dir.join("gov/adr/ADR-0002.toml");
    fs::write(&first, adr_toml("ADR-0001", "Base", "[\"RFC-0001\"]"))?;
    fs::write(&second, adr_toml("ADR-0002", "Base", "[\"RFC-0001\"]"))?;
    assert!(run_commands(dir, &[&["adr", "render", "ADR-0001"]])?.contains("exit: 0"));
    assert!(run_commands(dir, &[&["adr", "render", "ADR-0002"]])?.contains("exit: 0"));
    commit_all(dir, "base")?;

    Command::new("git")
        .args(["checkout", "-b", "other"])
        .current_dir(dir)
        .status()?;
    fs::write(&first, adr_toml("ADR-0001", "Other", "[\"RFC-0001\"]"))?;
    fs::write(
        &second,
        adr_toml("ADR-0002", "Base", "[\"RFC-0001\", \"RFC-0002\"]"),
    )?;
    assert!(run_commands(dir, &[&["adr", "render", "ADR-0001"]])?.contains("exit: 0"));
    assert!(run_commands(dir, &[&["adr", "render", "ADR-0002"]])?.contains("exit: 0"));
    commit_all(dir, "other")?;

    Command::new("git")
        .args(["checkout", "main"])
        .current_dir(dir)
        .status()?;
    fs::write(&first, adr_toml("ADR-0001", "Current", "[\"RFC-0001\"]"))?;
    fs::write(
        &second,
        adr_toml("ADR-0002", "Base", "[\"RFC-0001\", \"RFC-0003\"]"),
    )?;
    assert!(run_commands(dir, &[&["adr", "render", "ADR-0001"]])?.contains("exit: 0"));
    assert!(run_commands(dir, &[&["adr", "render", "ADR-0002"]])?.contains("exit: 0"));
    commit_all(dir, "current")?;

    assert!(run_commands(dir, &[&["merge-driver", "install"]])?.contains("exit: 0"));
    let merge = Command::new("git")
        .args(["merge", "other", "--no-edit"])
        .current_dir(dir)
        .output()?;
    let rendered = fs::read_to_string(dir.join("docs/adr/ADR-0002.md"))?;
    assert!(
        rendered.contains("RFC-0002"),
        "{rendered}\n{}",
        String::from_utf8_lossy(&merge.stderr)
    );
    assert!(rendered.contains("RFC-0003"), "{rendered}");
    assert!(!rendered.contains("<<<<<<<"), "{rendered}");
    Ok(())
}

#[test]
fn merge_driver_install_overrides_a_later_toml_rule() -> TestResult {
    let temp = init_project()?;
    let dir = temp.path();
    Command::new("git")
        .args(["init"])
        .current_dir(dir)
        .status()?;
    fs::write(
        dir.join(".gitattributes"),
        "gov/**/*.toml merge=govctl\n*.toml merge=text\n",
    )?;
    let output = run_commands(dir, &[&["merge-driver", "install"]])?;
    assert!(output.contains("exit: 0"), "{output}");
    let attributes = fs::read_to_string(dir.join(".gitattributes"))?;
    let text_rule = attributes.find("*.toml merge=text").expect(&attributes);
    let gov_rule = attributes
        .find("gov/**/*.toml merge=govctl")
        .expect(&attributes);
    assert!(text_rule < gov_rule, "{attributes}");
    assert!(
        !attributes.contains("docs/**/*.md merge=govctl"),
        "{attributes}"
    );
    let check = Command::new("git")
        .args(["check-attr", "merge", "--", "gov/adr/ADR-0001.toml"])
        .current_dir(dir)
        .output()?;
    let check = String::from_utf8(check.stdout)?;
    assert!(check.contains("govctl"), "{check}");
    Ok(())
}

#[test]
fn a_merge_stage_directory_is_not_loaded_as_an_rfc() -> TestResult {
    let temp = init_project()?;
    let dir = temp.path();
    fs::create_dir_all(dir.join("gov/rfc/.govctl-merge-test"))?;
    fs::write(
        dir.join("gov/rfc/.govctl-merge-test/rfc.toml"),
        "this is not an rfc\n",
    )?;
    let output = run_commands(dir, &[&["rfc", "list"]])?;
    assert!(output.contains("exit: 0"), "{output}");
    Ok(())
}

#[test]
fn a_rename_keeps_the_other_sides_edit_in_the_projection() -> TestResult {
    let temp = init_project()?;
    let dir = temp.path();
    init_git(dir)?;
    fs::create_dir_all(dir.join("gov/adr"))?;
    let old = dir.join("gov/adr/ADR-0001-old-title.toml");
    fs::write(
        &old,
        adr_toml("ADR-0001", "Base", "[\"RFC-0001\"]")
            .replace("context = \"Base\"", "context = \"Base\""),
    )?;
    assert!(run_commands(dir, &[&["adr", "render", "ADR-0001"]])?.contains("exit: 0"));
    commit_all(dir, "base")?;

    Command::new("git")
        .args(["checkout", "-b", "other"])
        .current_dir(dir)
        .status()?;
    fs::write(&old, adr_toml("ADR-0001", "Edited", "[\"RFC-0001\"]"))?;
    assert!(run_commands(dir, &[&["adr", "render", "ADR-0001"]])?.contains("exit: 0"));
    commit_all(dir, "other")?;

    Command::new("git")
        .args(["checkout", "main"])
        .current_dir(dir)
        .status()?;
    let renamed = dir.join("gov/adr/ADR-0001.toml");
    Command::new("git")
        .args([
            "mv",
            "gov/adr/ADR-0001-old-title.toml",
            "gov/adr/ADR-0001.toml",
        ])
        .current_dir(dir)
        .status()?;
    fs::write(
        &renamed,
        adr_toml("ADR-0001", "Base", "[\"RFC-0001\"]")
            .replace("context = \"Base\"", "context = \"Current\""),
    )?;
    assert!(run_commands(dir, &[&["adr", "render", "ADR-0001"]])?.contains("exit: 0"));
    commit_all(dir, "current")?;

    assert!(run_commands(dir, &[&["merge-driver", "install"]])?.contains("exit: 0"));
    let merge = Command::new("git")
        .args(["merge", "other", "--no-edit"])
        .current_dir(dir)
        .output()?;
    let merge_text = format!(
        "{}{}",
        String::from_utf8_lossy(&merge.stdout),
        String::from_utf8_lossy(&merge.stderr)
    );
    assert!(merge.status.success(), "{merge_text}");
    let rendered = fs::read_to_string(dir.join("docs/adr/ADR-0001.md"))?;
    assert!(rendered.contains("Current"), "{rendered}\n{merge_text}");
    assert!(rendered.contains("Edited"), "{rendered}");
    Ok(())
}

#[test]
fn merge_driver_uses_the_configured_docs_output() -> TestResult {
    let temp = init_project()?;
    let dir = temp.path();
    let config = dir.join("gov/config.toml");
    let text = fs::read_to_string(&config)?
        .replace("docs_output = \"docs\"", "docs_output = \"docs/generated\"");
    fs::write(&config, text)?;
    Command::new("git")
        .args(["init"])
        .current_dir(dir)
        .status()?;
    let installed = run_commands(dir, &[&["merge-driver", "install"]])?;
    assert!(installed.contains("exit: 0"), "{installed}");
    let attributes = fs::read_to_string(dir.join(".gitattributes"))?;
    assert!(
        attributes.contains("docs/generated/adr/**/*.md merge=govctl"),
        "{attributes}"
    );
    assert!(
        !attributes.contains("docs/adr/**/*.md merge=govctl"),
        "{attributes}"
    );

    fs::create_dir_all(dir.join("gov/adr"))?;
    fs::write(
        dir.join("gov/adr/ADR-0001.toml"),
        adr_toml("ADR-0001", "Base", "[\"RFC-0001\"]"),
    )?;
    let rendered = run_commands(dir, &[&["adr", "render", "ADR-0001"]])?;
    assert!(rendered.contains("exit: 0"), "{rendered}");
    let projection = dir.join("docs/generated/adr/ADR-0001.md");
    let expected = fs::read_to_string(&projection)?;
    let current = dir.join("current.md");
    fs::write(&current, "junk\n")?;
    fs::write(dir.join("ancestor.md"), "ancestor\n")?;
    fs::write(dir.join("other.md"), "other\n")?;
    let output = run_commands(
        dir,
        &[&[
            "merge-driver",
            "merge",
            "ancestor.md",
            "current.md",
            "other.md",
            "docs/generated/adr/ADR-0001.md",
        ]],
    )?;
    assert!(output.contains("exit: 0"), "{output}");
    assert_eq!(fs::read_to_string(&current)?, expected);
    Ok(())
}

#[test]
fn cherry_pick_keeps_both_sides_in_the_projection() -> TestResult {
    let temp = init_project()?;
    let dir = temp.path();
    init_git(dir)?;
    fs::create_dir_all(dir.join("gov/adr"))?;
    let adr = dir.join("gov/adr/ADR-0001.toml");
    fs::write(&adr, adr_toml("ADR-0001", "Base", "[\"RFC-0001\"]"))?;
    assert!(run_commands(dir, &[&["adr", "render", "ADR-0001"]])?.contains("exit: 0"));
    commit_all(dir, "base")?;

    Command::new("git")
        .args(["checkout", "-b", "picked"])
        .current_dir(dir)
        .status()?;
    fs::write(
        &adr,
        fs::read_to_string(&adr)?.replace("consequences = \"Base\"", "consequences = \"Picked\""),
    )?;
    assert!(run_commands(dir, &[&["adr", "render", "ADR-0001"]])?.contains("exit: 0"));
    commit_all(dir, "picked")?;

    Command::new("git")
        .args(["checkout", "main"])
        .current_dir(dir)
        .status()?;
    fs::write(
        &adr,
        fs::read_to_string(&adr)?.replace("decision = \"Base\"", "decision = \"Current\""),
    )?;
    assert!(run_commands(dir, &[&["adr", "render", "ADR-0001"]])?.contains("exit: 0"));
    commit_all(dir, "current")?;
    assert!(run_commands(dir, &[&["merge-driver", "install"]])?.contains("exit: 0"));

    let pick = Command::new("git")
        .args(["cherry-pick", "picked"])
        .current_dir(dir)
        .output()?;
    let pick_text = format!(
        "{}{}",
        String::from_utf8_lossy(&pick.stdout),
        String::from_utf8_lossy(&pick.stderr)
    );
    assert!(pick.status.success(), "{pick_text}");
    let rendered = fs::read_to_string(dir.join("docs/adr/ADR-0001.md"))?;
    let toml = fs::read_to_string(&adr)?;
    assert!(
        rendered.contains("Picked"),
        "toml:\n{toml}\nmarkdown:\n{rendered}\npick:\n{pick_text}"
    );
    assert!(rendered.contains("Current"), "{rendered}");
    Ok(())
}

#[test]
fn unrelated_histories_keep_both_ref_lists_in_the_projection() -> TestResult {
    let temp = init_project()?;
    let dir = temp.path();
    init_git(dir)?;
    fs::create_dir_all(dir.join("gov/adr"))?;
    let adr = dir.join("gov/adr/ADR-0001.toml");
    fs::write(&adr, adr_toml("ADR-0001", "Base", "[\"RFC-0001\"]"))?;
    assert!(run_commands(dir, &[&["adr", "render", "ADR-0001"]])?.contains("exit: 0"));
    commit_all(dir, "main")?;

    Command::new("git")
        .args(["checkout", "--orphan", "side"])
        .current_dir(dir)
        .status()?;
    fs::write(&adr, adr_toml("ADR-0001", "Base", "[\"RFC-0002\"]"))?;
    assert!(run_commands(dir, &[&["adr", "render", "ADR-0001"]])?.contains("exit: 0"));
    commit_all(dir, "side")?;

    Command::new("git")
        .args(["checkout", "main"])
        .current_dir(dir)
        .status()?;
    assert!(run_commands(dir, &[&["merge-driver", "install"]])?.contains("exit: 0"));
    let merge = Command::new("git")
        .args(["merge", "side", "--allow-unrelated-histories", "--no-edit"])
        .current_dir(dir)
        .output()?;
    let merge_text = format!(
        "{}{}",
        String::from_utf8_lossy(&merge.stdout),
        String::from_utf8_lossy(&merge.stderr)
    );
    assert!(merge.status.success(), "{merge_text}");
    let rendered = fs::read_to_string(dir.join("docs/adr/ADR-0001.md"))?;
    assert!(rendered.contains("RFC-0001"), "{rendered}\n{merge_text}");
    assert!(rendered.contains("RFC-0002"), "{rendered}");
    Ok(())
}

fn adr_toml(id: &str, decision: &str, refs: &str) -> String {
    format!(
        r#"[govctl]
id = "{id}"
title = "Merged"
status = "proposed"
date = "2026-01-01"
refs = {refs}

[content]
context = "Base"
decision = "{decision}"
consequences = "Base"
"#
    )
}

fn init_git(dir: &std::path::Path) -> TestResult {
    Command::new("git")
        .args(["init", "-b", "main"])
        .current_dir(dir)
        .status()?;
    Command::new("git")
        .args(["config", "user.email", "dev@example.com"])
        .current_dir(dir)
        .status()?;
    Command::new("git")
        .args(["config", "user.name", "Dev"])
        .current_dir(dir)
        .status()?;
    Ok(())
}

fn commit_all(dir: &std::path::Path, message: &str) -> TestResult {
    Command::new("git")
        .args(["add", "-A"])
        .current_dir(dir)
        .status()?;
    let status = Command::new("git")
        .args(["commit", "-m", message])
        .current_dir(dir)
        .status()?;
    assert!(status.success());
    Ok(())
}
