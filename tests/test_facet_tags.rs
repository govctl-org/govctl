//! [[RFC-0002:C-FACET-TAGS]] and [[RFC-0002:C-LIST-GROUPING]].

mod common;

use common::{TestResult, init_project, run_commands};
use std::fs;

fn new_work(
    dir: &std::path::Path,
    title: &str,
    tags: &[&str],
) -> Result<String, Box<dyn std::error::Error>> {
    let mut args = vec!["work", "new", title];
    for tag in tags {
        args.extend(["--tag", tag]);
    }
    let output = run_commands(dir, &[&args])?;
    let id = output
        .lines()
        .find(|line| line.starts_with("WI-"))
        .ok_or_else(|| format!("no ID in: {output}"))?;
    Ok(id.trim().to_string())
}

#[test]
fn init_declares_priority_and_single_facets_replace_on_add() -> TestResult {
    let temp_dir = init_project()?;
    let config = fs::read_to_string(temp_dir.path().join("gov/config.toml"))?;
    assert!(config.contains("[tags.facets.priority]"), "{config}");

    let id = new_work(temp_dir.path(), "Task", &["priority:p1"])?;
    let output = run_commands(
        temp_dir.path(),
        &[
            &["work", "edit", &id, "tags", "--add", "priority:p0"],
            &["work", "get", &id, "tags"],
            &["work", "edit", &id, "tags", "--remove", "priority"],
            &["work", "get", &id, "tags"],
        ],
    )?;
    assert!(
        output.contains("Replaced priority:p1 with priority:p0"),
        "{output}"
    );
    let gets: Vec<&str> = output.split("$ govctl work get").collect();
    assert!(
        gets[1].contains("priority:p0") && !gets[1].contains("priority:p1"),
        "{output}"
    );
    assert!(!gets[2].contains("priority:"), "{output}");
    Ok(())
}

#[test]
fn invalid_facet_tags_fail_without_creating_anything() -> TestResult {
    let temp_dir = init_project()?;
    let work_dir = temp_dir.path().join("gov/work");
    let before = fs::read_dir(&work_dir)?.count();
    let output = run_commands(
        temp_dir.path(),
        &[
            &["work", "new", "Bad value", "--tag", "priority:p9"],
            &["work", "new", "Undeclared", "--tag", "area:storage"],
            &[
                "work",
                "new",
                "Twice",
                "--tag",
                "priority:p0",
                "--tag",
                "priority:p1",
            ],
        ],
    )?;
    assert_eq!(output.matches("exit: 1").count(), 3, "{output}");
    assert_eq!(fs::read_dir(&work_dir)?.count(), before);
    Ok(())
}

#[test]
fn tag_new_declares_facets_and_filters_treat_values_as_alternatives() -> TestResult {
    let temp_dir = init_project()?;
    let setup = run_commands(
        temp_dir.path(),
        &[
            &["tag", "new", "area:storage"],
            &["tag", "new", "area:network"],
        ],
    )?;
    assert_eq!(setup.matches("exit: 0").count(), 2, "{setup}");
    new_work(
        temp_dir.path(),
        "Storage p0",
        &["priority:p0", "area:storage"],
    )?;
    new_work(
        temp_dir.path(),
        "Network p2",
        &["priority:p2", "area:network"],
    )?;
    new_work(
        temp_dir.path(),
        "Storage p3",
        &["priority:p3", "area:storage"],
    )?;

    let output = run_commands(
        temp_dir.path(),
        &[&[
            "work",
            "list",
            "--tag",
            "priority:p0,priority:p2,area:storage",
            "-o",
            "json",
        ]],
    )?;
    assert!(output.contains("Storage p0"), "{output}");
    assert!(
        !output.contains("Network p2") && !output.contains("Storage p3"),
        "{output}"
    );

    let listed = run_commands(temp_dir.path(), &[&["tag", "list", "-o", "plain"]])?;
    assert!(
        listed.contains("area:storage\t2") && listed.contains("area:network\t1"),
        "{listed}"
    );
    let deleted = run_commands(temp_dir.path(), &[&["tag", "delete", "area:storage"]])?;
    assert!(
        deleted.contains("exit: 1"),
        "a used value cannot be deleted: {deleted}"
    );
    Ok(())
}

#[test]
fn lists_sort_and_group_by_facet_and_owner() -> TestResult {
    let temp_dir = init_project()?;
    let p2 = new_work(temp_dir.path(), "Second", &["priority:p2"])?;
    new_work(temp_dir.path(), "First", &["priority:p0"])?;
    new_work(temp_dir.path(), "Unranked", &[])?;
    run_commands(
        temp_dir.path(),
        &[&["work", "edit", &p2, "owners", "--add", "alice"]],
    )?;

    let sorted = run_commands(
        temp_dir.path(),
        &[&["work", "list", "--sort-by", "priority", "-o", "json"]],
    )?;
    let (first, second, unranked) = (
        sorted.find("First").ok_or("First")?,
        sorted.find("Second").ok_or("Second")?,
        sorted.find("Unranked").ok_or("Unranked")?,
    );
    assert!(first < second && second < unranked, "{sorted}");

    let grouped = run_commands(
        temp_dir.path(),
        &[&["work", "list", "--group-by", "priority", "-o", "json"]],
    )?;
    let json_start = grouped.find('[').ok_or("no JSON")?;
    let json_end = grouped.rfind(']').ok_or("no JSON")?;
    let groups: serde_json::Value = serde_json::from_str(&grouped[json_start..=json_end])?;
    let names: Vec<serde_json::Value> = groups
        .as_array()
        .ok_or("array")?
        .iter()
        .map(|group| group["group"].clone())
        .collect();
    assert_eq!(
        names,
        vec!["p0".into(), "p2".into(), serde_json::Value::Null]
    );

    let by_owner = run_commands(
        temp_dir.path(),
        &[&["work", "list", "--group-by", "owner", "-o", "json"]],
    )?;
    assert!(by_owner.contains("\"group\": \"alice\""), "{by_owner}");

    let rejected = run_commands(
        temp_dir.path(),
        &[
            &["work", "list", "--group-by", "area"],
            &["adr", "list", "--group-by", "owner"],
        ],
    )?;
    assert_eq!(rejected.matches("exit: 1").count(), 2, "{rejected}");
    Ok(())
}

#[test]
fn schema_six_projects_keep_working_but_reject_facets() -> TestResult {
    let temp_dir = init_project()?;
    let config_path = temp_dir.path().join("gov/config.toml");
    let config = fs::read_to_string(&config_path)?;
    let v6 = config
        .replace("version = 7", "version = 6")
        .replace("[tags.facets.priority]", "")
        .replace(
            "values = [\"p0\", \"p1\", \"p2\", \"p3\"]\nsingle = true\n",
            "",
        );
    fs::write(&config_path, v6)?;

    let ok = run_commands(temp_dir.path(), &[&["work", "new", "Plain"], &["check"]])?;
    assert_eq!(ok.matches("exit: 0").count(), 2, "{ok}");
    assert!(
        !ok.contains("W0110"),
        "schema 6 is not reported as outdated: {ok}"
    );

    let facet = run_commands(temp_dir.path(), &[&["tag", "new", "area:storage"]])?;
    assert!(
        facet.contains("exit: 1") && facet.contains("govctl migrate"),
        "{facet}"
    );

    let migrated = run_commands(
        temp_dir.path(),
        &[&["migrate"], &["tag", "new", "area:storage"]],
    )?;
    assert_eq!(migrated.matches("exit: 0").count(), 2, "{migrated}");
    Ok(())
}

#[test]
fn tag_commands_reject_misuse_and_status_and_conformance_group() -> TestResult {
    let temp_dir = init_project()?;
    let misuse = run_commands(
        temp_dir.path(),
        &[
            &["tag", "new", "cli", "--single"],
            &["tag", "new", "priority"],
            &["tag", "new", "priority:p0"],
            &["tag", "new", "priority:p4", "--single"],
            &["tag", "new", "area:x", "--kinds", "nope"],
            &["tag", "new", "Bad:x"],
            &["tag", "delete", "area:none"],
        ],
    )?;
    assert_eq!(misuse.matches("exit: 1").count(), 7, "{misuse}");

    let ok = run_commands(
        temp_dir.path(),
        &[
            &["tag", "new", "area:solo", "--kinds", "work"],
            &["tag", "delete", "area:solo"],
            &["tag", "list", "-o", "plain"],
        ],
    )?;
    assert_eq!(ok.matches("exit: 0").count(), 3, "{ok}");
    assert!(ok.contains("Removed facet: area"), "{ok}");

    let id = new_work(temp_dir.path(), "Active one", &["priority:p1"])?;
    run_commands(temp_dir.path(), &[&["work", "move", &id, "active"]])?;
    let status = run_commands(temp_dir.path(), &[&["status", "--group-by", "priority"]])?;
    assert!(
        status.contains("p1") && status.contains("Active one"),
        "{status}"
    );
    let bad = run_commands(temp_dir.path(), &[&["status", "--group-by", "area"]])?;
    assert!(bad.contains("exit: 1"), "{bad}");

    let conformance = run_commands(
        temp_dir.path(),
        &[&[
            "conformance",
            "list",
            "--group-by",
            "priority",
            "--sort-by",
            "priority",
            "-o",
            "json",
        ]],
    )?;
    assert!(
        conformance.contains("exit: 0") && conformance.contains('['),
        "{conformance}"
    );
    Ok(())
}

#[test]
fn owner_is_reserved_and_status_rejects_before_output() -> TestResult {
    let temp_dir = init_project()?;
    let reserved = run_commands(temp_dir.path(), &[&["tag", "new", "owner:team-a"]])?;
    assert!(
        reserved.contains("exit: 1") && reserved.contains("reserved"),
        "{reserved}"
    );
    let status = run_commands(temp_dir.path(), &[&["status", "--group-by", "missing"]])?;
    assert!(status.contains("exit: 1"), "{status}");
    assert!(
        !status.contains("RFCs"),
        "no summary may be printed first: {status}"
    );
    Ok(())
}
