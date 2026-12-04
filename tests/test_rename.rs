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
        (
            &["adr", "rename", "ADR-0001", "ADR-12"],
            "not a valid adr ID",
        ),
        (&["adr", "rename", "ADR-0001", "ADR-0002"], "already taken"),
        (&["adr", "rename", "ADR-0009"], "No adr with ID"),
        (&["guard", "rename", "GUARD-UNIT-TESTS"], "give the new ID"),
        (
            &["adr", "rename", "ADR-0001", "ADR-0001"],
            "is the current ID",
        ),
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
        refused.contains("exit: 1") && refused.contains("release records"),
        "{refused}"
    );
    assert_eq!(
        fs::read_to_string(dir.join(format!("gov/work/{work}.toml")))?,
        before
    );
    Ok(())
}
