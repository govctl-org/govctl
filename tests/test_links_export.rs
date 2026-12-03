//! [[RFC-0011:C-LINKS]] and [[RFC-0011:C-EXPORT]].

mod common;

use common::{TestResult, init_project, run_commands};
use std::fs;

fn json_after(output: &str) -> Result<serde_json::Value, Box<dyn std::error::Error>> {
    let start = output.find('{').ok_or("no JSON")?;
    let end = output.rfind('}').ok_or("no JSON")?;
    Ok(serde_json::from_str(&output[start..=end])?)
}

#[test]
fn links_are_edited_validated_and_shown_on_every_kind() -> TestResult {
    let temp_dir = init_project()?;
    let dir = temp_dir.path();
    run_commands(
        dir,
        &[
            &["rfc", "new", "Linked RFC"],
            &["clause", "new", "RFC-0001:C-A", "A"],
            &["adr", "new", "Linked ADR"],
            &["work", "new", "Linked work"],
            &["guard", "new", "Linked guard"],
        ],
    )?;
    let work = run_commands(dir, &[&["work", "list", "-o", "json"]])?;
    let work_id = work
        .split('"')
        .find(|part| part.starts_with("WI-"))
        .ok_or("no work item")?
        .to_string();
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
    let targets = [
        ("rfc", "RFC-0001".to_string()),
        ("clause", "RFC-0001:C-A".to_string()),
        ("adr", "ADR-0001".to_string()),
        ("work", work_id),
        ("guard", guard),
    ];
    for (kind, id) in &targets {
        let output = run_commands(
            dir,
            &[
                &[
                    kind,
                    "edit",
                    id,
                    "links",
                    "--add",
                    "https://tracker.example/1",
                ],
                &[kind, "edit", id, "links[0].kind", "--set", "issue"],
                &[kind, "edit", id, "links[0].label", "--set", "Tracker"],
                &[kind, "get", id, "links[0].kind"],
                &[
                    kind,
                    "edit",
                    id,
                    "links",
                    "--add",
                    "https://tracker.example/1",
                ],
                &[kind, "edit", id, "links[0].kind", "--set", "bogus"],
                &[kind, "show", id],
            ],
        )?;
        assert_eq!(output.matches("exit: 1").count(), 2, "{kind}: {output}");
        assert!(output.contains("issue"), "{kind}: {output}");
        assert!(
            output.contains("https://tracker.example/1"),
            "{kind}: {output}"
        );
    }
    let check = run_commands(dir, &[&["check"]])?;
    assert!(!check.contains("error["), "{check}");

    let removed = run_commands(
        dir,
        &[
            &[
                "adr",
                "edit",
                "ADR-0001",
                "links",
                "--remove",
                "https://tracker.example/1",
            ],
            &["adr", "get", "ADR-0001", "links"],
        ],
    )?;
    assert!(
        removed.contains("exit: 0") && !removed.contains("\"url\""),
        "{removed}"
    );
    Ok(())
}

#[test]
fn schema_six_projects_reject_links() -> TestResult {
    let temp_dir = init_project()?;
    let dir = temp_dir.path();
    run_commands(dir, &[&["adr", "new", "Linked ADR"]])?;
    let adr = dir.join("gov/adr/ADR-0001.toml");
    let text = fs::read_to_string(&adr)?;
    let linked = text.replacen(
        "[govctl]\n",
        "[govctl]\nlinks = [{ url = \"https://tracker.example/1\", kind = \"issue\" }]\n",
        1,
    );
    fs::write(&adr, linked)?;
    let config_path = dir.join("gov/config.toml");
    let config = fs::read_to_string(&config_path)?
        .replace("version = 7", "version = 6")
        .replace("[tags.facets.priority]", "")
        .replace(
            "values = [\"p0\", \"p1\", \"p2\", \"p3\"]\nsingle = true\n",
            "",
        );
    fs::write(&config_path, config)?;
    let output = run_commands(dir, &[&["check"]])?;
    assert!(output.contains("need schema version 7"), "{output}");
    Ok(())
}

#[test]
fn export_writes_a_versioned_document_and_fails_on_unloadable_files() -> TestResult {
    let temp_dir = init_project()?;
    let dir = temp_dir.path();
    run_commands(
        dir,
        &[
            &["rfc", "new", "Exported RFC"],
            &["work", "new", "Exported work", "--tag", "priority:p1"],
            &["adr", "new", "Exported ADR"],
        ],
    )?;
    let output = run_commands(dir, &[&["export", "-o", "json"]])?;
    let document = json_after(&output)?;
    assert_eq!(document["format_version"], 1);
    let artifacts = document["artifacts"].as_array().ok_or("artifacts")?;
    let kinds: Vec<&str> = artifacts
        .iter()
        .filter_map(|a| a["kind"].as_str())
        .collect();
    assert_eq!(kinds, vec!["rfc", "adr", "work"], "{output}");
    let work = &artifacts[2];
    assert_eq!(work["facets"]["priority"], serde_json::json!(["p1"]));
    assert!(
        work["owners"].is_array() && work["depends_on"].is_array(),
        "{work}"
    );
    assert_eq!(artifacts[0]["phase"], "spec");

    fs::write(dir.join("gov/work/WI-2026-01-01-999.toml"), "not toml")?;
    fs::write(dir.join("gov/adr/ADR-0099.toml"), "not toml")?;
    fs::create_dir_all(dir.join("gov/guard"))?;
    fs::write(dir.join("gov/guard/GUARD-BROKEN.toml"), "not toml")?;
    let failed = run_commands(dir, &[&["export", "-o", "json"]])?;
    assert!(failed.contains("exit: 1"), "{failed}");
    assert!(
        failed.contains("WI-2026-01-01-999.toml") && failed.contains("ADR-0099.toml"),
        "{failed}"
    );
    assert!(
        failed.contains("GUARD-BROKEN.toml"),
        "guards are reported too: {failed}"
    );
    assert!(!failed.contains("format_version"), "{failed}");
    Ok(())
}

#[test]
fn export_covers_clauses_guards_and_links() -> TestResult {
    let temp_dir = init_project()?;
    let dir = temp_dir.path();
    run_commands(
        dir,
        &[
            &["rfc", "new", "Exported RFC"],
            &["clause", "new", "RFC-0001:C-A", "A"],
            &["guard", "new", "Exported guard"],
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
    let shown = run_commands(
        dir,
        &[
            &[
                "guard",
                "edit",
                &guard,
                "links",
                "--add",
                "https://t.example/g",
            ],
            &["guard", "show", &guard, "-o", "plain"],
            &[
                "clause",
                "edit",
                "RFC-0001:C-A",
                "links",
                "--add",
                "https://t.example/c",
            ],
            &["clause", "get", "RFC-0001:C-A", "links"],
        ],
    )?;
    assert!(shown.contains("Links: https://t.example/g"), "{shown}");
    assert!(shown.contains("https://t.example/c"), "{shown}");
    let output = run_commands(dir, &[&["export", "-o", "json"]])?;
    let document = json_after(&output)?;
    let artifacts = document["artifacts"].as_array().ok_or("artifacts")?;
    let kinds: Vec<&str> = artifacts
        .iter()
        .filter_map(|a| a["kind"].as_str())
        .collect();
    assert_eq!(kinds, vec!["rfc", "clause", "guard"], "{output}");
    assert_eq!(artifacts[1]["links"][0]["url"], "https://t.example/c");
    assert_eq!(artifacts[2]["links"][0]["url"], "https://t.example/g");
    assert_eq!(artifacts[1]["status"], "active");
    Ok(())
}
