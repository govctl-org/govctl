//! [[RFC-0011:C-EXTERNAL-FACETS]] and [[RFC-0011:C-EXTERNAL-APPLY]].

mod common;

use common::{TestResult, init_project, run_commands};
use std::fs;
use std::path::Path;

fn project_with_external_sprint() -> Result<(tempfile::TempDir, String), Box<dyn std::error::Error>>
{
    let temp_dir = init_project()?;
    let config = temp_dir.path().join("gov/config.toml");
    let mut text = fs::read_to_string(&config)?;
    text.push_str("\n[tags.facets.sprint]\nvalues = [\"s1\", \"s2\"]\nsingle = true\nmanaged_by = \"external\"\n");
    fs::write(&config, text)?;
    let output = run_commands(temp_dir.path(), &[&["work", "new", "Synced work"]])?;
    let id = output
        .lines()
        .find(|line| line.starts_with("WI-"))
        .ok_or_else(|| format!("no ID in: {output}"))?
        .trim()
        .to_string();
    Ok((temp_dir, id))
}

fn write_changes(dir: &Path, name: &str, json: &str) -> Result<String, Box<dyn std::error::Error>> {
    fs::write(dir.join(name), json)?;
    Ok(name.to_string())
}

#[test]
fn ordinary_edits_refuse_external_facets() -> TestResult {
    let (temp_dir, id) = project_with_external_sprint()?;
    let output = run_commands(
        temp_dir.path(),
        &[
            &["work", "edit", &id, "tags", "--add", "sprint:s1"],
            &["work", "edit", &id, "tags", "--remove", "sprint"],
            &["work", "new", "Other", "--tag", "sprint:s1"],
        ],
    )?;
    assert_eq!(output.matches("exit: 1").count(), 3, "{output}");
    assert_eq!(
        output.matches("managed by the tracker").count(),
        3,
        "{output}"
    );
    Ok(())
}

#[test]
fn apply_sets_external_facets_and_links_and_dry_run_writes_nothing() -> TestResult {
    let (temp_dir, id) = project_with_external_sprint()?;
    let dir = temp_dir.path();
    let file = write_changes(
        dir,
        "changes.json",
        &format!(
            r#"{{"format_version": 1, "changes": [{{"id": "{id}", "facets": {{"sprint": "s2"}}, "add_links": [{{"url": "https://t.example/1", "kind": "issue", "label": "Ticket"}}]}}]}}"#
        ),
    )?;
    let work_file = dir.join(format!("gov/work/{id}.toml"));
    let before = fs::read_to_string(&work_file)?;
    let preview = run_commands(dir, &[&["external", "apply", &file, "--dry-run"]])?;
    assert!(preview.contains(&format!("Would update {id}")), "{preview}");
    assert_eq!(fs::read_to_string(&work_file)?, before);

    let applied = run_commands(
        dir,
        &[
            &["external", "apply", &file],
            &["work", "get", &id, "tags"],
            &["work", "get", &id, "links[0].label"],
            &["check"],
        ],
    )?;
    assert!(
        applied.contains("sprint:s2") && applied.contains("Ticket"),
        "{applied}"
    );
    assert!(!applied.contains("error["), "{applied}");

    let cleared = write_changes(
        dir,
        "clear.json",
        &format!(
            r#"{{"format_version": 1, "changes": [{{"id": "{id}", "facets": {{"sprint": null}}, "remove_links": ["https://t.example/1"]}}]}}"#
        ),
    )?;
    let output = run_commands(
        dir,
        &[
            &["external", "apply", &cleared],
            &["work", "get", &id, "tags"],
        ],
    )?;
    assert!(!output.contains("sprint:"), "{output}");
    Ok(())
}

#[test]
fn invalid_change_files_are_rejected_whole() -> TestResult {
    let (temp_dir, id) = project_with_external_sprint()?;
    let dir = temp_dir.path();
    let work_file = dir.join(format!("gov/work/{id}.toml"));
    let before = fs::read_to_string(&work_file)?;
    let cases = [
        (
            r#"{"format_version": 2, "changes": []}"#.to_string(),
            "format_version",
        ),
        (
            format!(
                r#"{{"format_version": 1, "changes": [{{"id": "{id}", "facets": {{"sprint": "s1"}}}}, {{"id": "WI-1999-01-01-001"}}]}}"#
            ),
            "Unknown artifact",
        ),
        (
            format!(
                r#"{{"format_version": 1, "changes": [{{"id": "{id}", "facets": {{"priority": "p0"}}}}]}}"#
            ),
            "not managed_by",
        ),
        (
            format!(
                r#"{{"format_version": 1, "changes": [{{"id": "{id}", "facets": {{"sprint": "s9"}}}}]}}"#
            ),
            "not a value",
        ),
        (
            format!(
                r#"{{"format_version": 1, "changes": [{{"id": "{id}", "facets": {{"sprint": ["s1", "s2"]}}}}]}}"#
            ),
            "single-value",
        ),
        (
            format!(
                r#"{{"format_version": 1, "changes": [{{"id": "{id}", "add_links": [{{"url": "not-a-url", "kind": "bogus", "label": ""}}]}}]}}"#
            ),
            "not absolute",
        ),
        ("{ not json".to_string(), "Invalid change file"),
    ];
    for (index, (json, expected)) in cases.iter().enumerate() {
        let file = write_changes(dir, &format!("case-{index}.json"), json)?;
        let output = run_commands(dir, &[&["external", "apply", &file]])?;
        assert!(
            output.contains("exit: 1") && output.contains(expected),
            "{expected}: {output}"
        );
        assert_eq!(
            fs::read_to_string(&work_file)?,
            before,
            "{expected}: nothing may be written"
        );
    }
    Ok(())
}

#[test]
fn managed_by_must_be_local_or_external() -> TestResult {
    let temp_dir = init_project()?;
    let config = temp_dir.path().join("gov/config.toml");
    let mut text = fs::read_to_string(&config)?;
    text.push_str("\n[tags.facets.area]\nvalues = [\"a\"]\nmanaged_by = \"tracker\"\n");
    fs::write(&config, text)?;
    let output = run_commands(temp_dir.path(), &[&["check"]])?;
    assert!(output.contains("managed_by must be"), "{output}");
    Ok(())
}

#[test]
fn apply_reaches_every_artifact_kind_and_reports_unloadable_files() -> TestResult {
    let (temp_dir, work) = project_with_external_sprint()?;
    let dir = temp_dir.path();
    run_commands(
        dir,
        &[
            &["rfc", "new", "Synced RFC"],
            &["clause", "new", "RFC-0001:C-A", "A"],
            &["adr", "new", "Synced ADR"],
            &["guard", "new", "Synced guard"],
        ],
    )?;
    let guard = fs::read_dir(dir.join("gov/guard"))?
        .filter_map(Result::ok)
        .map(|entry| {
            entry
                .file_name()
                .to_string_lossy()
                .trim_end_matches(".toml")
                .to_string()
        })
        .next()
        .ok_or("no guard")?;
    let ids = [
        "RFC-0001",
        "RFC-0001:C-A",
        "ADR-0001",
        guard.as_str(),
        work.as_str(),
    ];
    let changes: Vec<String> = ids
        .iter()
        .enumerate()
        .map(|(n, id)| {
            format!(r#"{{"id": "{id}", "add_links": [{{"url": "https://t.example/{n}", "kind": "issue"}}]}}"#)
        })
        .collect();
    let file = write_changes(
        dir,
        "all.json",
        &format!(
            r#"{{"format_version": 1, "changes": [{}]}}"#,
            changes.join(", ")
        ),
    )?;
    let output = run_commands(
        dir,
        &[&["external", "apply", &file], &["export", "-o", "json"]],
    )?;
    for id in ids {
        assert!(output.contains(&format!("Updated {id}")), "{id}: {output}");
    }
    assert_eq!(output.matches("https://t.example/").count(), 5, "{output}");

    let unchanged = run_commands(dir, &[&["external", "apply", &file]])?;
    assert!(
        unchanged.contains("exit: 1") && unchanged.contains("already links"),
        "{unchanged}"
    );

    let missing = run_commands(dir, &[&["external", "apply", "no-such-file.json"]])?;
    assert!(missing.contains("exit: 1"), "{missing}");

    fs::write(dir.join("gov/adr/ADR-0099.toml"), "not toml")?;
    let broken = run_commands(dir, &[&["external", "apply", &file]])?;
    assert!(
        broken.contains("exit: 1") && broken.contains("ADR-0099.toml"),
        "{broken}"
    );
    Ok(())
}

#[test]
fn an_empty_change_list_reports_no_changes() -> TestResult {
    let (temp_dir, _) = project_with_external_sprint()?;
    let file = write_changes(
        temp_dir.path(),
        "empty.json",
        r#"{"format_version": 1, "changes": []}"#,
    )?;
    let output = run_commands(temp_dir.path(), &[&["external", "apply", &file]])?;
    assert!(
        output.contains("exit: 0") && output.contains("No changes"),
        "{output}"
    );
    Ok(())
}

#[test]
fn regex_indexed_removal_and_indexed_set_keep_external_values() -> TestResult {
    let (temp_dir, id) = project_with_external_sprint()?;
    let dir = temp_dir.path();
    let file = write_changes(
        dir,
        "set.json",
        &format!(
            r#"{{"format_version": 1, "changes": [{{"id": "{id}", "facets": {{"sprint": "s1"}}}}]}}"#
        ),
    )?;
    let output = run_commands(
        dir,
        &[
            &["external", "apply", &file],
            &["tag", "new", "cli"],
            &["work", "edit", &id, "tags", "--remove", ".*", "--regex"],
            &["work", "edit", &id, "tags[0]", "--remove"],
            &["work", "edit", &id, "tags[0]", "--set", "cli"],
            &["work", "get", &id, "tags"],
        ],
    )?;
    assert_eq!(
        output.matches("managed by the tracker").count(),
        3,
        "{output}"
    );
    assert!(
        output.ends_with("sprint:s1\n") || output.contains("sprint:s1\n"),
        "{output}"
    );
    Ok(())
}

#[test]
fn links_in_change_files_need_schema_seven() -> TestResult {
    let (temp_dir, id) = project_with_external_sprint()?;
    let dir = temp_dir.path();
    let config_path = dir.join("gov/config.toml");
    let config = fs::read_to_string(&config_path)?;
    let start = config.find("[tags.facets").ok_or("facets")?;
    fs::write(
        &config_path,
        config[..start].replace("version = 7", "version = 6"),
    )?;
    let work_file = dir.join(format!("gov/work/{id}.toml"));
    let before = fs::read_to_string(&work_file)?;
    for (name, change) in [
        (
            "add.json",
            r#""add_links": [{"url": "https://t.example/1", "kind": "issue"}]"#,
        ),
        ("remove.json", r#""remove_links": ["https://t.example/1"]"#),
    ] {
        let file = write_changes(
            dir,
            name,
            &format!(r#"{{"format_version": 1, "changes": [{{"id": "{id}", {change}}}]}}"#),
        )?;
        let output = run_commands(dir, &[&["external", "apply", &file]])?;
        assert!(
            output.contains("exit: 1") && output.contains("error[E0505]"),
            "{name}: {output}"
        );
        assert!(output.contains("need schema version 7"), "{name}: {output}");
        assert_eq!(
            fs::read_to_string(&work_file)?,
            before,
            "{name}: nothing may be written"
        );
    }
    Ok(())
}

#[cfg(unix)]
#[test]
fn a_failed_write_restores_files_already_written() -> TestResult {
    use std::os::unix::fs::PermissionsExt;
    let (temp_dir, work) = project_with_external_sprint()?;
    let dir = temp_dir.path();
    run_commands(dir, &[&["adr", "new", "Locked ADR"]])?;
    let work_file = dir.join(format!("gov/work/{work}.toml"));
    let before = fs::read_to_string(&work_file)?;
    let file = write_changes(
        dir,
        "both.json",
        &format!(
            r#"{{"format_version": 1, "changes": [
                {{"id": "{work}", "add_links": [{{"url": "https://t.example/w", "kind": "issue"}}]}},
                {{"id": "ADR-0001", "add_links": [{{"url": "https://t.example/a", "kind": "issue"}}]}}
            ]}}"#
        ),
    )?;
    let adr_dir = dir.join("gov/adr");
    fs::set_permissions(&adr_dir, fs::Permissions::from_mode(0o555))?;
    let output = run_commands(dir, &[&["external", "apply", &file]]);
    fs::set_permissions(&adr_dir, fs::Permissions::from_mode(0o755))?;
    let output = output?;
    assert!(output.contains("exit: 1"), "{output}");
    assert_eq!(
        fs::read_to_string(&work_file)?,
        before,
        "the earlier write is undone: {output}"
    );
    Ok(())
}
