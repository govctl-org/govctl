//! [[RFC-0002:C-APPLY-COMMAND]]

mod common;

use common::{TestResult, init_project, run_commands};
use std::fs;
use std::path::Path;

const BATCH: &str = r#"format_version = 1

[[ops]]
command = "work new"
label = "login"
title = "Add login page"
tag = ["priority:p1"]

[[ops]]
command = "work edit"
id = "@login"
path = "description"
set = '''Users need a login page before the beta.
- Backticks `like this` and $(no shell) stay literal.'''

[[ops]]
command = "work edit"
id = "@login"
path = "acceptance_criteria"
add = "added: a login page at /login"

[[ops]]
command = "adr new"
label = "auth"
title = "Use sessions for auth"

[[ops]]
command = "work edit"
id = "@login"
path = "refs"
add = "@auth"

[[ops]]
command = "work move"
file_or_id = "@login"
status = "active"
"#;

fn snapshot(dir: &Path) -> Result<Vec<(String, String)>, Box<dyn std::error::Error>> {
    fn walk(dir: &Path, out: &mut Vec<(String, String)>) -> std::io::Result<()> {
        for entry in fs::read_dir(dir)? {
            let path = entry?.path();
            if path.is_dir() {
                walk(&path, out)?;
            } else {
                out.push((
                    path.display().to_string(),
                    fs::read_to_string(&path).unwrap_or_default(),
                ));
            }
        }
        Ok(())
    }
    let mut files = Vec::new();
    walk(&dir.join("gov"), &mut files)?;
    files.sort();
    Ok(files)
}

fn json_after(output: &str) -> Result<serde_json::Value, Box<dyn std::error::Error>> {
    let start = output.find('{').ok_or("no JSON")?;
    let end = output.rfind('}').ok_or("no JSON")?;
    Ok(serde_json::from_str(&output[start..=end])?)
}

#[test]
fn a_batch_applies_every_operation_with_labels_and_literal_text() -> TestResult {
    let temp_dir = init_project()?;
    let dir = temp_dir.path();
    fs::write(dir.join("batch.toml"), BATCH)?;
    let output = run_commands(dir, &[&["apply", "batch.toml", "-o", "json"]])?;
    let result = json_after(&output)?;
    let work = result["created"]["login"]
        .as_str()
        .ok_or("login")?
        .to_string();
    let adr = result["created"]["auth"]
        .as_str()
        .ok_or("auth")?
        .to_string();
    assert!(work.starts_with("WI-") && adr == "ADR-0001", "{output}");
    assert_eq!(
        result["changed"].as_array().map(Vec::len),
        Some(2),
        "{output}"
    );

    let shown = run_commands(
        dir,
        &[
            &["work", "get", &work, "description"],
            &["work", "get", &work, "refs"],
            &["work", "get", &work, "status"],
            &["work", "get", &work, "tags"],
            &["check"],
        ],
    )?;
    assert!(
        shown.contains("- Backticks `like this` and $(no shell) stay literal."),
        "{shown}"
    );
    assert!(
        shown.contains("ADR-0001") && shown.contains("active") && shown.contains("priority:p1"),
        "{shown}"
    );
    assert!(!shown.contains("error["), "{shown}");
    assert_eq!(
        fs::read_dir(dir.join(".govctl/apply"))?.count(),
        0,
        "staging is removed"
    );
    Ok(())
}

#[test]
fn dry_run_writes_nothing_and_uses_no_ids() -> TestResult {
    let temp_dir = init_project()?;
    let dir = temp_dir.path();
    fs::write(dir.join("batch.toml"), BATCH)?;
    let before = snapshot(dir)?;
    let preview = run_commands(dir, &[&["apply", "batch.toml", "--dry-run", "-o", "json"]])?;
    assert_eq!(snapshot(dir)?, before, "{preview}");
    let previewed = json_after(&preview)?;
    let applied = json_after(&run_commands(
        dir,
        &[&["apply", "batch.toml", "-o", "json"]],
    )?)?;
    assert_eq!(
        previewed["created"], applied["created"],
        "the dry run reserved no IDs"
    );
    Ok(())
}

#[test]
fn a_failing_operation_leaves_the_project_unchanged() -> TestResult {
    let temp_dir = init_project()?;
    let dir = temp_dir.path();
    run_commands(dir, &[&["work", "new", "Existing"]])?;
    let before = snapshot(dir)?;
    fs::write(
        dir.join("bad.toml"),
        "format_version = 1\n[[ops]]\ncommand = \"work new\"\nlabel = \"t\"\ntitle = \"T\"\n[[ops]]\ncommand = \"work edit\"\nid = \"@t\"\npath = \"depends_on\"\nadd = \"WI-1999-01-01-001\"\n",
    )?;
    let output = run_commands(dir, &[&["apply", "bad.toml"]])?;
    assert!(
        output.contains("exit: 1") && output.contains("Operation 2"),
        "{output}"
    );
    assert_eq!(snapshot(dir)?, before);
    Ok(())
}

#[test]
fn invalid_batches_are_rejected_before_running() -> TestResult {
    let temp_dir = init_project()?;
    let dir = temp_dir.path();
    let before = snapshot(dir)?;
    let cases = [
        (
            "case1.toml",
            "format_version = 1\n[[ops]]\ncommand = \"work move\"\nfile_or_id = \"x\"\nstatus = \"done\"\n",
            "needs evidence",
        ),
        (
            "case2.toml",
            "format_version = 1\n[[ops]]\ncommand = \"work edit\"\nid = \"@nope\"\npath = \"description\"\nset = \"x\"\n",
            "earlier label",
        ),
        (
            "case3.toml",
            "format_version = 1\n[[ops]]\ncommand = \"work delete\"\nid = \"x\"\n",
            "not a new, edit, or lifecycle",
        ),
        (
            "case4.toml",
            "format_version = 1\n[[ops]]\ncommand = \"work new\"\ntitle = \"T\"\nbogus = \"x\"\n",
            "does not accept 'bogus'",
        ),
        (
            "case5.toml",
            "format_version = 1\n[[ops]]\ncommand = \"work new\"\ntitle = \"T\"\nstdin = true\n",
            "cannot appear in a batch",
        ),
        (
            "case6.toml",
            "format_version = 2\nops = []\n",
            "format_version",
        ),
        (
            "case7.yaml",
            "format_version: 1\n",
            "name it .toml or .json",
        ),
        (
            "case8.toml",
            "format_version = 1\n[[ops]]\ncommand = \"work new\"\nlabel = \"a\"\ntitle = \"A\"\n[[ops]]\ncommand = \"work new\"\nlabel = \"a\"\ntitle = \"B\"\n",
            "defined twice",
        ),
        (
            "case9.toml",
            "format_version = 1\n[[ops]]\ncommand = \"work edit\"\nlabel = \"a\"\nid = \"x\"\npath = \"description\"\nset = \"x\"\n",
            "only new operations take a label",
        ),
        ("case10.json", "{ not json", "Invalid JSON batch"),
    ];
    for (name, content, expected) in cases {
        fs::write(dir.join(name), content)?;
        let output = run_commands(dir, &[&["apply", name]])?;
        assert!(
            output.contains("exit: 1") && output.contains(expected),
            "{name}: {output}"
        );
    }
    assert_eq!(snapshot(dir)?, before);
    Ok(())
}

#[test]
fn json_batches_and_standard_input_are_accepted() -> TestResult {
    let temp_dir = init_project()?;
    let dir = temp_dir.path();
    fs::write(
        dir.join("batch.json"),
        r#"{"format_version": 1, "ops": [{"command": "adr new", "label": "a", "title": "From JSON"}]}"#,
    )?;
    let output = run_commands(dir, &[&["apply", "batch.json", "-o", "json"]])?;
    assert_eq!(json_after(&output)?["created"]["a"], "ADR-0001", "{output}");
    let missing_format = run_commands(dir, &[&["apply", "-"]])?;
    assert!(
        missing_format.contains("requires --format"),
        "{missing_format}"
    );
    Ok(())
}
