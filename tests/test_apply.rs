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
    // On standard input, TOML is detected from the content as well.
    use std::io::Write as _;
    let mut child = std::process::Command::new(env!("CARGO_BIN_EXE_govctl"))
        .args(["apply", "-", "-o", "json"])
        .current_dir(dir)
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()?;
    child
        .stdin
        .take()
        .ok_or("stdin")?
        .write_all(b"# a TOML batch\nformat_version = 1\n[[ops]]\ncommand = \"adr new\"\nlabel = \"t\"\ntitle = \"From TOML\"\n")?;
    let piped = child.wait_with_output()?;
    let stdout = String::from_utf8_lossy(&piped.stdout);
    assert!(
        piped.status.success(),
        "{}",
        String::from_utf8_lossy(&piped.stderr)
    );
    assert_eq!(json_after(&stdout)?["created"]["t"], "ADR-0002", "{stdout}");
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
        .args(["apply", "-", "-o", "json"])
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

fn govctl_in(
    cwd: &Path,
    args: &[&str],
) -> Result<std::process::Output, Box<dyn std::error::Error>> {
    Ok(std::process::Command::new(env!("CARGO_BIN_EXE_govctl"))
        .args(args)
        .current_dir(cwd)
        .output()?)
}

#[test]
fn claims_are_taken_only_when_the_batch_commits() -> TestResult {
    let temp_dir = init_project()?;
    let dir = temp_dir.path();
    let git = std::process::Command::new("git")
        .args(["init", "-q"])
        .current_dir(dir)
        .status();
    if !git.is_ok_and(|status| status.success()) {
        return Ok(());
    }
    let failing = "format_version = 1\n[[ops]]\ncommand = \"rfc new\"\nlabel = \"r\"\ntitle = \"R\"\n[[ops]]\ncommand = \"rfc finalize\"\nid = \"@r\"\nstatus = \"normative\"\n[[ops]]\ncommand = \"work edit\"\nid = \"WI-1999-01-01-001\"\npath = \"description\"\nset = \"x\"\n";
    fs::write(dir.join("fail.toml"), failing)?;
    let failed = run_commands(dir, &[&["apply", "fail.toml"]])?;
    assert!(failed.contains("exit: 1"), "{failed}");
    let claims = run_commands(dir, &[&["claim", "list"]])?;
    assert!(
        !claims.contains("RFC-"),
        "no claim after a failed batch: {claims}"
    );

    let ok = failing
        .rsplit_once("[[ops]]")
        .map(|(head, _)| head)
        .ok_or("ops")?;
    fs::write(dir.join("ok.toml"), ok)?;
    let applied = run_commands(dir, &[&["apply", "ok.toml", "-o", "json"]])?;
    let rfc = json_after(&applied)?["created"]["r"]
        .as_str()
        .ok_or("r")?
        .to_string();
    let claims = run_commands(dir, &[&["claim", "list"]])?;
    assert!(
        claims.contains(&rfc),
        "the committed batch holds its claim: {claims}"
    );
    Ok(())
}

#[test]
fn arguments_are_checked_by_kind_and_labels_only_fill_ids() -> TestResult {
    let temp_dir = init_project()?;
    let dir = temp_dir.path();
    fs::write(
        dir.join("literal.toml"),
        "format_version = 1\n[[ops]]\ncommand = \"work new\"\nlabel = \"w\"\ntitle = \"@oncall rotation\"\ntag = [\"priority:p1\"]\n",
    )?;
    let output = run_commands(dir, &[&["apply", "literal.toml", "-o", "json"]])?;
    let work = json_after(&output)?["created"]["w"]
        .as_str()
        .ok_or("w")?
        .to_string();
    let title = run_commands(dir, &[&["work", "get", &work, "title"]])?;
    assert!(title.contains("@oncall rotation"), "{title}");

    let cases = [
        (
            "tags.toml",
            "format_version = 1\n[[ops]]\ncommand = \"work new\"\ntitle = \"T\"\ntags = [\"priority:p1\"]\n",
            "does not accept 'tags'",
        ),
        (
            "smuggle.toml",
            &format!(
                "format_version = 1\n[[ops]]\ncommand = \"work move\"\nfile_or_id = [\"{work}\", \"done\"]\n"
            ),
            "takes one value, not a list",
        ),
        (
            "flag.toml",
            "format_version = 1\n[[ops]]\ncommand = \"work new\"\ntitle = \"T\"\nactive = \"yes\"\n",
            "is a flag",
        ),
        (
            "value.toml",
            "format_version = 1\n[[ops]]\ncommand = \"work new\"\ntitle = true\n",
            "takes a value",
        ),
        (
            "scalar.toml",
            "format_version = 1\n[[ops]]\ncommand = \"work new\"\ntitle = \"T\"\ntag = \"priority:p1\"\n",
            "takes a list",
        ),
        (
            "twice.toml",
            &format!(
                "format_version = 1\n[[ops]]\ncommand = \"work move\"\nfile-or-id = \"{work}\"\nfile_or_id = \"done\"\n"
            ),
            "another key already gives",
        ),
    ];
    for (name, content, expected) in cases {
        fs::write(dir.join(name), content)?;
        let output = run_commands(dir, &[&["apply", name]])?;
        assert!(
            output.contains("exit: 1") && output.contains(expected),
            "{name}: {output}"
        );
    }
    Ok(())
}

#[test]
fn confirmation_needs_force_and_evidence_must_come_first() -> TestResult {
    let temp_dir = init_project()?;
    let dir = temp_dir.path();
    run_commands(
        dir,
        &[
            &["rfc", "new", "R"],
            &["clause", "new", "RFC-0001:C-A", "A"],
            &["work", "new", "W"],
        ],
    )?;
    fs::write(
        dir.join("deprecate.toml"),
        "format_version = 1\n[[ops]]\ncommand = \"clause deprecate\"\nid = \"RFC-0001:C-A\"\n",
    )?;
    let refused = run_commands(dir, &[&["apply", "deprecate.toml"]])?;
    assert!(
        refused.contains("exit: 1") && refused.contains("force = true"),
        "{refused}"
    );

    fs::write(
        dir.join("evidence.toml"),
        "format_version = 1\n[[ops]]\ncommand = \"work new\"\ntitle = \"Other\"\n[[ops]]\ncommand = \"work move\"\nfile_or_id = \"x\"\nstatus = \"done\"\nevidence = \"pass.toml\"\n",
    )?;
    let late = run_commands(dir, &[&["apply", "evidence.toml"]])?;
    assert!(
        late.contains("exit: 1") && late.contains("must be the first operation"),
        "{late}"
    );
    Ok(())
}

#[test]
fn batches_run_from_subdirectories_and_never_write_outside_the_project() -> TestResult {
    let temp_dir = init_project()?;
    let dir = temp_dir.path();
    let nested = dir.join("tasks");
    fs::create_dir_all(&nested)?;
    fs::write(
        nested.join("b.toml"),
        "format_version = 1\n[[ops]]\ncommand = \"adr new\"\ntitle = \"From below\"\n",
    )?;
    let output = govctl_in(
        &nested,
        &["--config", "../gov/config.toml", "apply", "b.toml"],
    )?;
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(dir.join("gov/adr/ADR-0001.toml").exists());

    let outside = tempfile::tempdir()?;
    run_commands(dir, &[&["work", "new", "W"]])?;
    let work = fs::read_dir(dir.join("gov/work"))?
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .next()
        .ok_or("work")?;
    let copy = outside.path().join(work.file_name().ok_or("name")?);
    fs::copy(&work, &copy)?;
    let before = fs::read_to_string(&copy)?;
    fs::write(
        dir.join("outside.toml"),
        format!(
            "format_version = 1\n[[ops]]\ncommand = \"work move\"\nfile_or_id = '{}'\nstatus = \"active\"\n",
            copy.display()
        ),
    )?;
    let refused = run_commands(dir, &[&["apply", "outside.toml"]])?;
    assert!(refused.contains("exit: 1"), "{refused}");
    assert_eq!(fs::read_to_string(&copy)?, before);
    Ok(())
}

#[test]
fn dry_runs_leave_no_staging_and_new_rfcs_keep_their_clause_directory() -> TestResult {
    let temp_dir = init_project()?;
    let dir = temp_dir.path();
    fs::write(
        dir.join("rfc.toml"),
        "format_version = 1\n[[ops]]\ncommand = \"rfc new\"\ntitle = \"R\"\n",
    )?;
    run_commands(dir, &[&["apply", "rfc.toml", "--dry-run"]])?;
    assert!(
        !dir.join(".govctl/apply").exists(),
        "a dry run stages outside the project"
    );
    let applied = run_commands(
        dir,
        &[
            &["apply", "rfc.toml"],
            &["clause", "new", "RFC-0001:C-A", "A"],
        ],
    )?;
    assert!(!applied.contains("error["), "{applied}");
    assert!(dir.join("gov/rfc/RFC-0001/clauses/C-A.toml").exists());
    Ok(())
}

#[test]
fn spaced_commands_and_dot_dot_paths_get_the_same_checks() -> TestResult {
    let temp_dir = init_project()?;
    let dir = temp_dir.path();
    fs::write(
        dir.join("spaced.toml"),
        "format_version = 1\n[[ops]]\ncommand = \"work new\"\ntitle = \"Other\"\n[[ops]]\ncommand = \" work  move \"\nfile_or_id = \"x\"\nstatus = \"active\"\nevidence = \"pass.toml\"\n",
    )?;
    let spaced = run_commands(dir, &[&["apply", "spaced.toml"]])?;
    assert!(
        spaced.contains("exit: 1") && spaced.contains("must be the first operation"),
        "{spaced}"
    );

    let outside = dir.parent().ok_or("parent")?.join(format!(
        "{}-outside",
        dir.file_name().ok_or("name")?.to_string_lossy()
    ));
    fs::create_dir_all(&outside)?;
    run_commands(dir, &[&["work", "new", "W"]])?;
    let work = fs::read_dir(dir.join("gov/work"))?
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .next()
        .ok_or("work")?;
    let copy = outside.join(work.file_name().ok_or("name")?);
    fs::copy(&work, &copy)?;
    let before = fs::read_to_string(&copy)?;
    let traversal = format!(
        "gov/../../{}/{}",
        outside.file_name().ok_or("name")?.to_string_lossy(),
        copy.file_name().ok_or("name")?.to_string_lossy()
    );
    fs::write(
        dir.join("dotdot.toml"),
        format!(
            "format_version = 1\n[[ops]]\ncommand = \"work move\"\nfile_or_id = '{traversal}'\nstatus = \"active\"\n"
        ),
    )?;
    let refused = run_commands(dir, &[&["apply", "dotdot.toml"]])?;
    let unchanged = fs::read_to_string(&copy)? == before;
    let _ = fs::remove_dir_all(&outside);
    assert!(refused.contains("exit: 1") && unchanged, "{refused}");
    Ok(())
}

#[test]
fn dry_runs_work_without_a_lock_file_and_leave_registry_records_alone() -> TestResult {
    let temp_dir = init_project()?;
    let dir = temp_dir.path();
    // Skip only when git is not installed; once it is, every setup step
    // must succeed so the test cannot pass vacuously.
    if std::process::Command::new("git")
        .arg("--version")
        .output()
        .is_err()
    {
        return Ok(());
    }
    let init = std::process::Command::new("git")
        .args(["init", "-q"])
        .current_dir(dir)
        .status()?;
    assert!(init.success(), "git init failed");
    run_commands(dir, &[&["work", "new", "Seed the registry"]])?;
    // A witnessed reservation: its ID is in git history and its artifact is
    // gone, which a real allocation would prune.
    let seeded = fs::read_dir(dir.join("gov/work"))?
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .next()
        .ok_or("seeded work item")?;
    let git_ok = |args: &[&str]| {
        std::process::Command::new("git")
            .args(args)
            .current_dir(dir)
            .env("GIT_AUTHOR_NAME", "t")
            .env("GIT_AUTHOR_EMAIL", "t@example.com")
            .env("GIT_COMMITTER_NAME", "t")
            .env("GIT_COMMITTER_EMAIL", "t@example.com")
            .status()
            .is_ok_and(|status| status.success())
    };
    assert!(git_ok(&["add", "-A"]), "git add failed");
    assert!(git_ok(&["commit", "-q", "-m", "seed"]), "git commit failed");
    fs::remove_file(&seeded)?;
    let status = run_commands(dir, &[&["status"]])?;
    let registry = status
        .lines()
        .find_map(|line| line.trim().strip_prefix("registry").map(str::trim))
        .ok_or("registry location")?;
    let reservations = Path::new(registry).join("reservations");
    fs::create_dir_all(&reservations)?;
    let seeded_id = seeded
        .file_stem()
        .ok_or("seeded id")?
        .to_string_lossy()
        .into_owned();
    let witnessed = reservations.join(format!("{seeded_id}.toml"));
    assert!(witnessed.exists(), "the seeded reservation exists");
    let corrupt = reservations.join("WI-1999-01-01-001.toml");
    fs::write(&corrupt, "not = = toml")?;
    let _ = fs::remove_file(dir.join(".govctl/gov.lock"));

    fn registry_files(root: &Path) -> std::io::Result<Vec<(std::path::PathBuf, Vec<u8>)>> {
        let mut found = Vec::new();
        let mut stack = vec![root.to_path_buf()];
        while let Some(next) = stack.pop() {
            for entry in fs::read_dir(&next)? {
                let path = entry?.path();
                if path.is_dir() {
                    stack.push(path);
                } else {
                    let bytes = fs::read(&path)?;
                    found.push((path, bytes));
                }
            }
        }
        found.sort();
        Ok(found)
    }
    let registry_before = registry_files(Path::new(registry))?;
    let before = snapshot(dir)?;
    fs::write(
        dir.join("b.toml"),
        "format_version = 1\n[[ops]]\ncommand = \"work new\"\ntitle = \"Preview\"\n",
    )?;
    let output = run_commands(dir, &[&["apply", "b.toml", "--dry-run"]])?;
    assert!(output.contains("exit: 0"), "{output}");
    assert_eq!(snapshot(dir)?, before, "a dry run changes no governed file");
    assert!(
        corrupt.exists(),
        "a dry run does not quarantine registry records"
    );
    assert!(
        witnessed.exists(),
        "a dry run does not prune witnessed reservations"
    );
    assert_eq!(
        registry_files(Path::new(registry))?,
        registry_before,
        "a dry run changes no shared coordination state"
    );
    Ok(())
}

#[test]
fn batch_failures_have_their_own_codes() -> TestResult {
    let temp_dir = init_project()?;
    let dir = temp_dir.path();
    run_commands(
        dir,
        &[
            &["rfc", "new", "R"],
            &["clause", "new", "RFC-0001:C-A", "A"],
        ],
    )?;
    let cases = [
        ("bad.toml", "format_version = 2\nops = []\n", "error[E1501]"),
        (
            "fails.toml",
            "format_version = 1\n[[ops]]\ncommand = \"work edit\"\nid = \"WI-1999-01-01-001\"\npath = \"description\"\nset = \"x\"\n",
            "error[E1502]",
        ),
        (
            "confirm.toml",
            "format_version = 1\n[[ops]]\ncommand = \"clause deprecate\"\nid = \"RFC-0001:C-A\"\n",
            "E1503",
        ),
    ];
    for (name, content, expected) in cases {
        fs::write(dir.join(name), content)?;
        let output = run_commands(dir, &[&["apply", name]])?;
        assert!(output.contains(expected), "{name}: {output}");
    }
    Ok(())
}

#[test]
fn flags_list_values_and_leaving_active_are_handled() -> TestResult {
    let temp_dir = init_project()?;
    let dir = temp_dir.path();
    fs::write(
        dir.join("start.toml"),
        "format_version = 1\n[[ops]]\ncommand = \"work new\"\nlabel = \"w\"\ntitle = \"Started\"\nactive = true\n",
    )?;
    let started = json_after(&run_commands(
        dir,
        &[&["apply", "start.toml", "-o", "json"]],
    )?)?;
    let work = started["created"]["w"].as_str().ok_or("w")?.to_string();
    let status = run_commands(dir, &[&["work", "get", &work, "status"]])?;
    assert!(status.contains("active"), "{status}");

    fs::write(
        dir.join("back.toml"),
        format!(
            "format_version = 1\n[[ops]]\ncommand = \"work move\"\nfile_or_id = \"{work}\"\nstatus = \"cancelled\"\n"
        ),
    )?;
    let back = run_commands(
        dir,
        &[&["apply", "back.toml"], &["work", "get", &work, "status"]],
    )?;
    assert!(
        back.contains("cancelled") && !back.contains("error["),
        "{back}"
    );

    fs::write(
        dir.join("typed.toml"),
        "format_version = 1\n[[ops]]\ncommand = \"work new\"\ntitle = \"T\"\ntag = [true]\n",
    )?;
    let typed = run_commands(dir, &[&["apply", "typed.toml"]])?;
    assert!(typed.contains("error[E1501]"), "{typed}");
    Ok(())
}
