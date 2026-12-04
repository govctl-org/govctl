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

#[test]
fn a_batch_creates_and_transitions_rfcs_clauses_adrs_and_guards() -> TestResult {
    let temp_dir = init_project()?;
    let dir = temp_dir.path();
    fs::write(
        dir.join("governance.toml"),
        r#"format_version = 1

[[ops]]
command = "rfc new"
label = "spec"
title = "Login"

[[ops]]
command = "clause new"
clause_id = "RFC-0001:C-LOGIN"
title = "Login page"

[[ops]]
command = "clause edit"
id = "RFC-0001:C-LOGIN"
path = "text"
set = "The product MUST offer a login page."

[[ops]]
command = "rfc finalize"
id = "@spec"
status = "normative"

[[ops]]
command = "adr new"
label = "decision"
title = "Use sessions"

[[ops]]
command = "adr edit"
id = "@decision"
path = "refs"
add = "RFC-0001:C-LOGIN"

[[ops]]
command = "adr edit"
id = "@decision"
path = "alternatives"
add = "Server-side sessions"

[[ops]]
command = "adr edit"
id = "@decision"
path = "alternatives[0]"
tick = "accepted"

[[ops]]
command = "adr accept"
id = "@decision"

[[ops]]
command = "guard new"
label = "guard"
title = "Login tests"
"#,
    )?;
    let output = run_commands(dir, &[&["apply", "governance.toml", "-o", "json"]])?;
    let result = json_after(&output)?;
    assert_eq!(result["created"]["spec"], "RFC-0001", "{output}");
    assert_eq!(result["created"]["decision"], "ADR-0001", "{output}");
    assert!(
        result["created"]["guard"]
            .as_str()
            .is_some_and(|id| id.starts_with("GUARD-")),
        "{output}"
    );
    let shown = run_commands(
        dir,
        &[
            &["rfc", "get", "RFC-0001", "status"],
            &["clause", "get", "RFC-0001:C-LOGIN", "text"],
            &["adr", "get", "ADR-0001", "status"],
        ],
    )?;
    assert!(
        shown.contains("normative") && shown.contains("MUST offer") && shown.contains("accepted"),
        "{shown}"
    );

    // An existing artifact edited in a later batch is staged, then committed.
    fs::write(
        dir.join("edit.toml"),
        "format_version = 1\n[[ops]]\ncommand = \"adr edit\"\nid = \"ADR-0001\"\npath = \"tags\"\nadd = \"priority:p2\"\n",
    )?;
    let edited = run_commands(
        dir,
        &[&["apply", "edit.toml"], &["adr", "get", "ADR-0001", "tags"]],
    )?;
    assert!(
        edited.contains("priority:p2") && edited.contains("Changed 1 artifact"),
        "{edited}"
    );
    Ok(())
}

#[test]
fn a_batch_is_refused_when_the_result_does_not_validate() -> TestResult {
    let temp_dir = init_project()?;
    let dir = temp_dir.path();
    run_commands(dir, &[&["work", "new", "Broken by hand"]])?;
    let work = fs::read_dir(dir.join("gov/work"))?
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .next()
        .ok_or("no work item")?;
    let text = fs::read_to_string(&work)?;
    fs::write(
        &work,
        text.replacen("[govctl]\n", "[govctl]\nrefs = [\"RFC-9999\"]\n", 1),
    )?;
    let before = snapshot(dir)?;
    fs::write(
        dir.join("ok.toml"),
        "format_version = 1\n[[ops]]\ncommand = \"adr new\"\ntitle = \"Unrelated\"\n",
    )?;
    let output = run_commands(dir, &[&["apply", "ok.toml"]])?;
    assert!(
        output.contains("exit: 1") && output.contains("would leave the project invalid"),
        "{output}"
    );
    assert_eq!(snapshot(dir)?, before);
    Ok(())
}

#[test]
fn standard_input_and_non_string_values_work() -> TestResult {
    use std::io::Write;
    let temp_dir = init_project()?;
    let dir = temp_dir.path();
    let batch = r#"{"format_version": 1, "ops": [
        {"command": "work new", "label": "w", "title": "Piped", "active": false, "tag": ["priority:p0"]},
        {"command": "guard new", "label": "g", "title": "Timed"},
        {"command": "guard edit", "id": "@g", "path": "timeout_secs", "set": 30}
    ]}"#;
    let mut child = std::process::Command::new(env!("CARGO_BIN_EXE_govctl"))
        .args(["apply", "-", "--format", "json", "-o", "json"])
        .current_dir(dir)
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()?;
    child
        .stdin
        .take()
        .ok_or("stdin")?
        .write_all(batch.as_bytes())?;
    let output = child.wait_with_output()?;
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        output.status.success(),
        "{stdout}{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let result = json_after(&stdout)?;
    let guard = result["created"]["g"].as_str().ok_or("guard")?.to_string();
    let work = result["created"]["w"].as_str().ok_or("work")?.to_string();
    let shown = run_commands(
        dir,
        &[
            &["guard", "get", &guard, "timeout_secs"],
            &["work", "get", &work, "status"],
        ],
    )?;
    assert!(shown.contains("30") && shown.contains("queue"), "{shown}");
    Ok(())
}
