//! [[RFC-0002:C-CRUD-VERBS]] rename

mod common;

use common::{TestResult, init_project, run_commands};
use std::fs;

fn sealed_project() -> Result<(tempfile::TempDir, String), Box<dyn std::error::Error>> {
    let temp_dir = init_project()?;
    let dir = temp_dir.path();
    let output = run_commands(
        dir,
        &[
            &["rfc", "new", "Spec"],
            &["clause", "new", "RFC-0001:C-A", "A"],
            &[
                "clause",
                "edit",
                "RFC-0001:C-A",
                "text",
                "--set",
                "The product MUST work.",
            ],
            &["rfc", "finalize", "RFC-0001", "normative"],
            &["rfc", "advance", "RFC-0001", "impl"],
            &["adr", "new", "Decision"],
            &["adr", "edit", "ADR-0001", "refs", "--add", "RFC-0001:C-A"],
            &["work", "new", "Task"],
        ],
    )?;
    let work = output
        .lines()
        .find(|line| line.starts_with("WI-"))
        .ok_or("no work item")?
        .trim()
        .to_string();
    run_commands(
        dir,
        &[
            &["work", "edit", &work, "refs", "--add", "ADR-0001"],
            &[
                "work",
                "edit",
                &work,
                "description",
                "--set",
                "Implements [[RFC-0001:C-A]] per [[ADR-0001]].",
            ],
        ],
    )?;
    Ok((temp_dir, work))
}

#[test]
fn renaming_an_adr_moves_it_and_rewrites_references() -> TestResult {
    let (temp_dir, work) = sealed_project()?;
    let dir = temp_dir.path();
    let preview = run_commands(dir, &[&["adr", "rename", "ADR-0001", "--dry-run"]])?;
    assert!(
        preview.contains("Would rename ADR-0001 to ADR-0002"),
        "{preview}"
    );
    assert!(dir.join("gov/adr/ADR-0001.toml").exists());

    let renamed = run_commands(dir, &[&["adr", "rename", "ADR-0001", "ADR-0007"]])?;
    assert!(
        renamed.contains("Renamed ADR-0001 to ADR-0007"),
        "{renamed}"
    );
    assert!(!dir.join("gov/adr/ADR-0001.toml").exists());
    assert!(dir.join("gov/adr/ADR-0007.toml").exists());
    let shown = run_commands(
        dir,
        &[
            &["work", "get", &work, "refs"],
            &["work", "get", &work, "description"],
            &["check"],
        ],
    )?;
    assert!(
        shown.contains("ADR-0007") && !shown.contains("ADR-0001"),
        "{shown}"
    );
    assert!(!shown.contains("error["), "{shown}");
    Ok(())
}

#[test]
fn renaming_a_sealed_rfc_keeps_its_seal_and_moves_its_clauses() -> TestResult {
    let (temp_dir, work) = sealed_project()?;
    let dir = temp_dir.path();
    let renamed = run_commands(dir, &[&["rfc", "rename", "RFC-0001", "RFC-0042"]])?;
    assert!(
        renamed.contains("Renamed RFC-0001 to RFC-0042"),
        "{renamed}"
    );
    assert!(!dir.join("gov/rfc/RFC-0001").exists());
    assert!(dir.join("gov/rfc/RFC-0042/clauses/C-A.toml").exists());
    let shown = run_commands(
        dir,
        &[
            &["rfc", "show", "RFC-0042"],
            &["work", "get", &work, "description"],
            &["adr", "get", "ADR-0001", "refs"],
            &["check"],
        ],
    )?;
    assert!(
        shown.contains("Phase:** impl") && shown.contains("RFC-0042:C-A"),
        "{shown}"
    );
    assert!(
        !shown.contains("RFC-0001") && !shown.contains("error["),
        "{shown}"
    );
    assert!(
        !shown.to_lowercase().contains("amended"),
        "the seal must stay valid: {shown}"
    );
    Ok(())
}

#[test]
fn invalid_taken_and_unallocated_ids_are_rejected() -> TestResult {
    let (temp_dir, _) = sealed_project()?;
    let dir = temp_dir.path();
    run_commands(
        dir,
        &[&["guard", "new", "Unit tests"], &["adr", "new", "Second"]],
    )?;
    let cases: [(&[&str], &str); 5] = [
        (&["adr", "rename", "ADR-0001", "ADR-12"], "error[E1602]"),
        (&["adr", "rename", "ADR-0001", "ADR-0002"], "error[E1603]"),
        (&["adr", "rename", "ADR-0009"], "error[E1601]"),
        (&["guard", "rename", "GUARD-UNIT-TESTS"], "error[E1604]"),
        (&["adr", "rename", "ADR-0001", "ADR-0001"], "error[E1602]"),
    ];
    for (args, expected) in cases {
        let output = run_commands(dir, &[args])?;
        assert!(
            output.contains("exit: 1") && output.contains(expected),
            "{args:?}: {output}"
        );
    }
    run_commands(
        dir,
        &[&["guard", "rename", "GUARD-UNIT-TESTS", "GUARD-UNIT"]],
    )?;
    let listed = run_commands(dir, &[&["guard", "list"]])?;
    assert!(
        listed.contains("\"GUARD-UNIT\"") && !listed.contains("\"GUARD-UNIT-TESTS\""),
        "{listed}"
    );
    Ok(())
}

#[test]
fn references_in_release_records_refuse_the_rename() -> TestResult {
    let (temp_dir, work) = sealed_project()?;
    let dir = temp_dir.path();
    fs::write(
        dir.join("gov/releases.toml"),
        format!(
            "#:schema ./schema/release.schema.json\n\n[[releases]]\nversion = \"0.1.0\"\ndate = \"2026-01-01\"\nrefs = [\"{work}\"]\n"
        ),
    )?;
    let before = fs::read_to_string(dir.join(format!("gov/work/{work}.toml")))?;
    let refused = run_commands(dir, &[&["work", "rename", &work]])?;
    assert!(
        refused.contains("error[E1605]") && refused.contains("release records"),
        "{refused}"
    );
    assert_eq!(
        fs::read_to_string(dir.join(format!("gov/work/{work}.toml")))?,
        before
    );
    Ok(())
}

#[test]
fn invalid_source_ids_are_rejected_before_any_path_is_used() -> TestResult {
    let (temp_dir, _) = sealed_project()?;
    let dir = temp_dir.path();
    for args in [
        &["rfc", "rename", "", "RFC-0002"][..],
        &["adr", "rename", "../ADR-0001", "ADR-0002"][..],
    ] {
        let output = run_commands(dir, &[args])?;
        assert!(output.contains("error[E1601]"), "{args:?}: {output}");
    }
    Ok(())
}

#[test]
fn source_references_are_reported_even_when_check_does_not_scan_sources() -> TestResult {
    let (temp_dir, _) = sealed_project()?;
    let dir = temp_dir.path();
    let config = dir.join("gov/config.toml");
    let text = fs::read_to_string(&config)?;
    let text = if text.contains("[source_scan]") {
        text.replace(
            "[source_scan]\nenabled = true",
            "[source_scan]\nenabled = false",
        )
    } else {
        format!("{text}\n[source_scan]\nenabled = false\n")
    };
    fs::write(&config, text)?;
    fs::create_dir_all(dir.join("src"))?;
    let reference = format!("// Implements [{}ADR-0001{}]\n", "[", "]");
    fs::write(dir.join("src/lib.rs"), reference)?;
    let output = run_commands(dir, &[&["adr", "rename", "ADR-0001", "ADR-0005"]])?;
    assert!(
        output.contains("source reference not rewritten: src/lib.rs:1"),
        "{output}"
    );
    Ok(())
}

#[cfg(unix)]
#[test]
fn symlinked_directories_are_not_walked_twice() -> TestResult {
    let (temp_dir, work) = sealed_project()?;
    let dir = temp_dir.path();
    std::os::unix::fs::symlink(".", dir.join("gov/adr/loop"))?;
    let output = run_commands(
        dir,
        &[
            &["adr", "rename", "ADR-0001", "ADR-0006"],
            &["work", "get", &work, "refs"],
        ],
    )?;
    assert!(
        output.contains("Renamed ADR-0001 to ADR-0006") && output.contains("ADR-0006"),
        "{output}"
    );
    Ok(())
}

#[test]
fn references_in_released_changelog_entries_refuse_the_rename() -> TestResult {
    let (temp_dir, _) = sealed_project()?;
    let dir = temp_dir.path();
    // An older, released changelog entry that mentions the ADR.
    let rfc = dir.join("gov/rfc/RFC-0001/rfc.toml");
    let mut text = fs::read_to_string(&rfc)?;
    text.push_str(&format!(
        "\n[[changelog]]\nversion = \"0.0.1\"\ndate = \"2026-01-01\"\nadded = [\"per [{}ADR-0001{}]\"]\n",
        "[", "]"
    ));
    fs::write(&rfc, text)?;
    let refused = run_commands(dir, &[&["adr", "rename", "ADR-0001", "ADR-0004"]])?;
    assert!(
        refused.contains("error[E1605]") && refused.contains("released changelog"),
        "{refused}"
    );
    assert!(dir.join("gov/adr/ADR-0001.toml").exists());
    Ok(())
}
