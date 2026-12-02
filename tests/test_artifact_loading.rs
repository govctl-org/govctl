//! [[RFC-0002:C-ARTIFACT-LOADING]]: unloadable artifact files.

mod common;

use common::{TestResult, init_project, run_commands};
use std::fs;

/// Two unparseable ADRs next to a valid one, plus one unparseable Work Item
/// and one unparseable Guard.
fn project_with_unloadable_files() -> Result<tempfile::TempDir, Box<dyn std::error::Error>> {
    let temp_dir = init_project()?;
    run_commands(temp_dir.path(), &[&["adr", "new", "Valid decision"]])?;
    let gov = temp_dir.path().join("gov");
    fs::write(gov.join("adr/ADR-0098.toml"), "not = [valid")?;
    fs::write(gov.join("adr/ADR-0099.toml"), "also = [bad")?;
    fs::write(gov.join("work/WI-2026-01-01-001.toml"), "broken = [")?;
    fs::create_dir_all(gov.join("guard"))?;
    fs::write(gov.join("guard/broken.toml"), "broken = [")?;
    Ok(temp_dir)
}

#[test]
fn list_commands_fail_and_name_every_unloadable_file_of_their_kind() -> TestResult {
    let temp_dir = project_with_unloadable_files()?;

    let adrs = run_commands(temp_dir.path(), &[&["adr", "list"]])?;
    assert!(adrs.contains("exit: 1"), "{adrs}");
    assert!(
        adrs.contains("ADR-0098.toml") && adrs.contains("ADR-0099.toml"),
        "{adrs}"
    );
    assert!(
        !adrs.contains("Valid decision"),
        "a partial list must not be printed: {adrs}"
    );

    let work = run_commands(temp_dir.path(), &[&["work", "list"]])?;
    assert!(work.contains("exit: 1"), "{work}");
    assert!(work.contains("WI-2026-01-01-001.toml"), "{work}");

    let guards = run_commands(temp_dir.path(), &[&["guard", "list"]])?;
    assert!(guards.contains("exit: 1"), "{guards}");
    assert!(guards.contains("broken.toml"), "{guards}");
    Ok(())
}

#[test]
fn commands_that_change_files_fail_before_writing() -> TestResult {
    let temp_dir = project_with_unloadable_files()?;
    let work_dir = temp_dir.path().join("gov/work");
    let before = fs::read_dir(&work_dir)?.count();

    let output = run_commands(temp_dir.path(), &[&["work", "new", "Must not be created"]])?;
    assert!(output.contains("exit: 1"), "{output}");
    assert!(output.contains("WI-2026-01-01-001.toml"), "{output}");
    assert_eq!(fs::read_dir(&work_dir)?.count(), before);
    Ok(())
}

#[test]
fn check_reports_every_unloadable_file_and_keeps_validating() -> TestResult {
    let temp_dir = project_with_unloadable_files()?;

    let output = run_commands(temp_dir.path(), &[&["check"]])?;
    assert!(output.contains("exit: 1"), "{output}");
    for file in [
        "ADR-0098.toml",
        "ADR-0099.toml",
        "WI-2026-01-01-001.toml",
        "broken.toml",
    ] {
        assert!(output.contains(file), "{file} missing from: {output}");
    }
    // The valid ADR still loads and is validated: its placeholder context is reported.
    assert!(output.contains("W0113"), "{output}");
    Ok(())
}

/// RFCs are artifact files too: one unloadable RFC must not hide another,
/// nor hide unloadable files of other kinds, nor stop validation.
#[test]
fn check_reports_every_unloadable_rfc_alongside_other_kinds() -> TestResult {
    let temp_dir = project_with_unloadable_files()?;
    let rfc_dir = temp_dir.path().join("gov/rfc");
    for id in ["RFC-0001", "RFC-0002"] {
        fs::create_dir_all(rfc_dir.join(id))?;
        fs::write(rfc_dir.join(id).join("rfc.toml"), "broken = [")?;
    }

    let output = run_commands(temp_dir.path(), &[&["check"]])?;
    assert!(output.contains("exit: 1"), "{output}");
    for file in [
        "RFC-0001/rfc.toml",
        "RFC-0002/rfc.toml",
        "ADR-0098.toml",
        "ADR-0099.toml",
        "WI-2026-01-01-001.toml",
    ] {
        assert!(output.contains(file), "{file} missing from: {output}");
    }
    assert!(
        output.contains("W0113"),
        "validation must continue: {output}"
    );

    let listed = run_commands(temp_dir.path(), &[&["rfc", "list"]])?;
    assert!(listed.contains("exit: 1"), "{listed}");
    assert!(
        listed.contains("RFC-0001/rfc.toml") && listed.contains("RFC-0002/rfc.toml"),
        "{listed}"
    );
    Ok(())
}

/// Clause files are artifact files: two unloadable Clauses in one RFC are
/// both reported, and the RFC's loadable content is still validated.
#[test]
fn check_reports_every_unloadable_clause_in_one_rfc() -> TestResult {
    let temp_dir = init_project()?;
    run_commands(
        temp_dir.path(),
        &[
            &["rfc", "new", "Clause host", "--id", "RFC-0001"],
            &["adr", "new", "Valid decision"],
        ],
    )?;
    let clauses = temp_dir.path().join("gov/rfc/RFC-0001/clauses");
    fs::create_dir_all(&clauses)?;
    fs::write(clauses.join("C-BAD-A.toml"), "broken = [")?;
    fs::write(clauses.join("C-BAD-B.toml"), "broken = [")?;

    let output = run_commands(temp_dir.path(), &[&["check"]])?;
    assert!(output.contains("exit: 1"), "{output}");
    assert!(
        output.contains("C-BAD-A.toml") && output.contains("C-BAD-B.toml"),
        "{output}"
    );
    assert!(
        output.contains("1 RFCs"),
        "the RFC itself still loads: {output}"
    );
    assert!(
        output.contains("W0113"),
        "validation must continue: {output}"
    );

    let listed = run_commands(temp_dir.path(), &[&["rfc", "list"]])?;
    assert!(listed.contains("exit: 1"), "{listed}");
    assert!(
        listed.contains("C-BAD-A.toml") && listed.contains("C-BAD-B.toml"),
        "{listed}"
    );
    Ok(())
}

/// A list loads only the kind it lists: a bad ADR blocks `adr list` but
/// not the lists of other kinds.
#[test]
fn an_unloadable_file_blocks_only_lists_of_its_own_kind() -> TestResult {
    let temp_dir = init_project()?;
    run_commands(
        temp_dir.path(),
        &[
            &["rfc", "new", "Listed spec", "--id", "RFC-0001"],
            &["work", "new", "Listed task"],
        ],
    )?;
    fs::write(temp_dir.path().join("gov/adr/ADR-0099.toml"), "broken = [")?;

    for (args, expected) in [
        (&["rfc", "list"][..], "Listed spec"),
        (&["clause", "list"][..], ""),
        (&["work", "list"][..], "Listed task"),
    ] {
        let output = run_commands(temp_dir.path(), &[args])?;
        assert!(output.contains("exit: 0"), "{args:?}: {output}");
        assert!(!output.contains("ADR-0099.toml"), "{args:?}: {output}");
        assert!(output.contains(expected), "{args:?}: {output}");
    }

    let adrs = run_commands(temp_dir.path(), &[&["adr", "list"]])?;
    assert!(
        adrs.contains("exit: 1") && adrs.contains("ADR-0099.toml"),
        "{adrs}"
    );
    Ok(())
}

/// `status` shows what loads, names every unloadable file before the
/// summary, and still exits non-zero.
#[test]
fn status_shows_what_loads_and_names_every_unloadable_file() -> TestResult {
    let temp_dir = project_with_unloadable_files()?;

    let output = run_commands(temp_dir.path(), &[&["status"]])?;
    assert!(output.contains("exit: 1"), "{output}");
    let banner = output
        .find("could not be loaded; the summary below excludes them")
        .ok_or("missing unloadable-file banner")?;
    let summary = output.find("\nADRs").ok_or("missing ADR summary")?;
    assert!(
        banner < summary,
        "the files must be named before the summary: {output}"
    );
    for file in [
        "gov/adr/ADR-0098.toml",
        "gov/adr/ADR-0099.toml",
        "gov/work/WI-2026-01-01-001.toml",
        "gov/guard/broken.toml",
    ] {
        let listed = output[banner..summary].contains(file);
        assert!(listed, "{file} missing from the banner: {output}");
    }
    assert!(output.contains("4 artifact file(s)"), "{output}");
    Ok(())
}

/// A later fatal load failure in `status` is reported together with the
/// per-file failures already collected, not instead of them.
#[test]
fn status_keeps_earlier_failures_when_releases_cannot_be_loaded() -> TestResult {
    let temp_dir = project_with_unloadable_files()?;
    fs::write(temp_dir.path().join("gov/releases.toml"), "broken = [")?;

    let output = run_commands(temp_dir.path(), &[&["status"]])?;
    assert!(output.contains("exit: 1"), "{output}");
    for file in [
        "ADR-0098.toml",
        "ADR-0099.toml",
        "WI-2026-01-01-001.toml",
        "releases.toml",
    ] {
        assert!(output.contains(file), "{file} missing from: {output}");
    }
    Ok(())
}

/// [[RFC-0002:C-ARTIFACT-LOADING]]: hidden files such as macOS AppleDouble
/// `._*.toml` and `._*.json` metadata are not artifact files, so they are
/// neither loaded, reported, nor renamed by migration.
#[test]
fn hidden_files_in_artifact_directories_are_ignored() -> TestResult {
    let temp_dir = init_project()?;
    let setup = run_commands(
        temp_dir.path(),
        &[
            &["rfc", "new", "Spec", "--id", "RFC-0001"],
            &["adr", "new", "Decision"],
            &["work", "new", "Task"],
            &["guard", "new", "Lint"],
        ],
    )?;
    assert_eq!(setup.matches("exit: 0\n").count(), 4, "{setup}");
    let gov = temp_dir.path().join("gov");
    fs::create_dir_all(gov.join("rfc/RFC-0001/clauses"))?;
    let appledouble: &[u8] = &[0x00, 0x05, 0x16, 0x07, 0xff, 0xfe];
    for path in [
        "adr/._ADR-0001.toml",
        "work/._WI-2026-01-01-001.toml",
        "guard/._GUARD-LINT.toml",
        "rfc/RFC-0001/clauses/._C-X.toml",
        "rfc/RFC-0001/clauses/._C-OLD.json",
    ] {
        fs::write(gov.join(path), appledouble)?;
    }

    for args in [
        &["check"][..],
        &["adr", "list"][..],
        &["work", "list"][..],
        &["guard", "list"][..],
        &["rfc", "list"][..],
    ] {
        let output = run_commands(temp_dir.path(), &[args])?;
        assert!(output.trim_end().ends_with("exit: 0"), "{args:?}: {output}");
        assert!(!output.contains("._"), "{args:?}: {output}");
    }

    let config = gov.join("config.toml");
    let text = fs::read_to_string(&config)?.replace("version = 6", "version = 5");
    fs::write(&config, text)?;
    let migrated = run_commands(temp_dir.path(), &[&["migrate"]])?;
    assert!(migrated.trim_end().ends_with("exit: 0"), "{migrated}");
    assert!(!migrated.contains("error["), "{migrated}");
    assert!(gov.join("adr/._ADR-0001.toml").exists());
    Ok(())
}

/// An RFC section that names a hidden Clause file is rejected, not loaded.
#[test]
fn an_rfc_section_cannot_reference_a_hidden_clause_file() -> TestResult {
    let temp_dir = init_project()?;
    let setup = run_commands(
        temp_dir.path(),
        &[
            &["rfc", "new", "Spec", "--id", "RFC-0001"],
            &["clause", "new", "RFC-0001:C-VISIBLE", "Visible"],
        ],
    )?;
    assert_eq!(setup.matches("exit: 0\n").count(), 2, "{setup}");
    let rfc_dir = temp_dir.path().join("gov/rfc/RFC-0001");
    fs::copy(
        rfc_dir.join("clauses/C-VISIBLE.toml"),
        rfc_dir.join("clauses/.C-VISIBLE.toml"),
    )?;
    let rfc_toml = rfc_dir.join("rfc.toml");
    let text = fs::read_to_string(&rfc_toml)?
        .replace("\"clauses/C-VISIBLE.toml\"", "\"clauses/.C-VISIBLE.toml\"");
    assert!(text.contains("clauses/.C-VISIBLE.toml"), "{text}");
    fs::write(&rfc_toml, text)?;

    let output = run_commands(temp_dir.path(), &[&["check"]])?;
    assert!(output.contains("exit: 1"), "{output}");
    assert!(
        output.contains("Invalid clause path: clauses/.C-VISIBLE.toml"),
        "{output}"
    );
    Ok(())
}
