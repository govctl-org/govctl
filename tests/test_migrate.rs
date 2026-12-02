//! Tests for versioned storage migration pipeline.

mod common;

use common::{
    TestResult, git_ceiling_above, git_init_isolated, init_project, init_project_v1, run_commands,
    run_commands_with_env,
};
use std::fs;
use std::io;
use std::path::Path;

fn current_schema_version(dir: &Path) -> Result<u32, Box<dyn std::error::Error>> {
    let config = fs::read_to_string(dir.join("gov/config.toml"))?;
    let parsed: toml::Value = toml::from_str(&config)?;
    let version = parsed
        .get("schema")
        .and_then(|schema| schema.get("version"))
        .and_then(toml::Value::as_integer)
        .ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::InvalidData,
                "missing gov/config.toml schema.version",
            )
        })?;
    Ok(u32::try_from(version)?)
}

fn write_schema_four_source_scan(
    dir: &Path,
    exclude: toml::Value,
) -> Result<(), Box<dyn std::error::Error>> {
    let config_path = dir.join("gov/config.toml");
    let mut config: toml::Value = toml::from_str(&fs::read_to_string(&config_path)?)?;
    config["schema"]["version"] = toml::Value::Integer(4);
    config
        .as_table_mut()
        .ok_or("config is not a table")?
        .insert(
            "source_scan".to_string(),
            toml::Value::Table(toml::map::Map::from_iter([
                ("enabled".to_string(), toml::Value::Boolean(true)),
                (
                    "include".to_string(),
                    toml::Value::Array(vec![toml::Value::String("src/**/*.rs".to_string())]),
                ),
                ("exclude".to_string(), exclude),
            ])),
        );
    fs::write(config_path, toml::to_string_pretty(&config)?)?;
    Ok(())
}

fn write_legacy_rfc_project(dir: &std::path::Path) -> Result<(), Box<dyn std::error::Error>> {
    let rfc_dir = dir.join("gov/rfc/RFC-0001");
    fs::create_dir_all(rfc_dir.join("clauses"))?;

    fs::write(
        rfc_dir.join("rfc.json"),
        r#"{
  "rfc_id": "RFC-0001",
  "title": "Legacy RFC",
  "version": "1.0.0",
  "status": "normative",
  "phase": "stable",
  "owners": ["@test-user"],
  "created": "2026-01-01",
  "refs": [],
  "sections": [
    {
      "title": "Specification",
      "clauses": ["clauses/C-LEGACY.json"]
    }
  ],
  "changelog": [
    {
      "version": "1.0.0",
      "date": "2026-01-01",
      "added": ["Initial release"]
    }
  ]
}"#,
    )?;

    fs::write(
        rfc_dir.join("clauses/C-LEGACY.json"),
        r#"{
  "clause_id": "C-LEGACY",
  "title": "Legacy Clause",
  "kind": "normative",
  "status": "active",
  "text": "Legacy clause text.",
  "since": "1.0.0"
}"#,
    )?;

    Ok(())
}

#[test]
fn test_migrate_rejects_legacy_json_storage() -> TestResult {
    let temp_dir = init_project_v1()?;
    write_legacy_rfc_project(temp_dir.path())?;

    let output = run_commands(temp_dir.path(), &[&["migrate"]])?;
    assert!(output.contains("error[E0505]"), "output: {}", output);
    assert!(
        output.contains("Migrate this repository with a compatible earlier govctl version"),
        "output: {}",
        output
    );

    let rfc_dir = temp_dir.path().join("gov/rfc/RFC-0001");
    assert!(rfc_dir.join("rfc.json").exists());
    assert!(rfc_dir.join("clauses/C-LEGACY.json").exists());
    assert!(!rfc_dir.join("rfc.toml").exists());
    assert!(!rfc_dir.join("clauses/C-LEGACY.toml").exists());

    let config = fs::read_to_string(temp_dir.path().join("gov/config.toml"))?;
    assert!(
        config.contains("version = 1"),
        "schema version should not be bumped on legacy JSON rejection: {}",
        config
    );

    Ok(())
}

#[test]
fn test_migrate_dry_run_rejects_legacy_json_storage() -> TestResult {
    let temp_dir = init_project_v1()?;
    write_legacy_rfc_project(temp_dir.path())?;

    let output = run_commands(temp_dir.path(), &[&["--dry-run", "migrate"]])?;
    assert!(output.contains("error[E0505]"), "output: {}", output);
    assert!(
        output.contains("Migrate this repository with a compatible earlier govctl version"),
        "output: {}",
        output
    );
    assert!(
        !output.contains("Would write: gov/rfc/RFC-0001/rfc.toml"),
        "output: {}",
        output
    );
    assert!(
        !output.contains("Would delete: gov/rfc/RFC-0001/rfc.json"),
        "output: {}",
        output
    );

    let rfc_dir = temp_dir.path().join("gov/rfc/RFC-0001");
    assert!(rfc_dir.join("rfc.json").exists());
    assert!(rfc_dir.join("clauses/C-LEGACY.json").exists());
    assert!(!rfc_dir.join("rfc.toml").exists());
    assert!(!rfc_dir.join("clauses/C-LEGACY.toml").exists());

    let config = fs::read_to_string(temp_dir.path().join("gov/config.toml"))?;
    assert!(
        config.contains("version = 1"),
        "dry-run should not bump version: {}",
        config
    );

    Ok(())
}

#[test]
fn test_migrate_dry_run_rejects_unsupported_schema_without_artifact_changes() -> TestResult {
    let temp_dir = init_project_v1()?;

    let output = run_commands(temp_dir.path(), &[&["--dry-run", "migrate"]])?;
    assert!(
        output.contains("Project schema version 1 is unsupported (minimum: 3)"),
        "output: {output}"
    );

    let config = fs::read_to_string(temp_dir.path().join("gov/config.toml"))?;
    assert!(
        config.contains("version = 1"),
        "dry-run should not bump version: {config}"
    );

    Ok(())
}

#[test]
fn test_migrate_is_noop_on_current_version() -> TestResult {
    let temp_dir = init_project()?;
    let expected_version = current_schema_version(temp_dir.path())?;

    // Create an RFC so the project isn't empty, then migrate to bump version
    run_commands(
        temp_dir.path(),
        &[
            &["rfc", "new", "Migrated RFC"],
            &[
                "clause",
                "new",
                "RFC-0001:C-SUMMARY",
                "Summary",
                "-s",
                "Summary",
            ],
            &["migrate"],
        ],
    )?;

    // Second migrate should be a noop
    let output = run_commands(temp_dir.path(), &[&["migrate"]])?;
    assert!(
        output.contains(&format!("already at schema version {expected_version}")),
        "output: {}",
        output
    );

    Ok(())
}

#[test]
fn test_migrate_syncs_stale_schema_file_at_current_version() -> TestResult {
    let temp_dir = init_project()?;
    let expected_version = current_schema_version(temp_dir.path())?;
    let schema_path = temp_dir.path().join("gov/schema/work.schema.json");
    fs::write(&schema_path, "{}\n")?;

    let output = run_commands(temp_dir.path(), &[&["migrate"]])?;
    assert!(
        output.contains(&format!(
            "Synced 1 schema file(s); already at schema version {expected_version}"
        )),
        "output: {}",
        output
    );
    assert_eq!(
        fs::read_to_string(schema_path)?,
        include_str!("../gov/schema/work.schema.json")
    );

    Ok(())
}

#[test]
fn test_migrate_schema_sync_failure_leaves_earlier_schema_unchanged() -> TestResult {
    let temp_dir = init_project()?;
    let rfc_schema = temp_dir.path().join("gov/schema/rfc.schema.json");
    let clause_schema = temp_dir.path().join("gov/schema/clause.schema.json");
    fs::write(&rfc_schema, "stale schema\n")?;
    fs::remove_file(&clause_schema)?;
    fs::create_dir(&clause_schema)?;

    let output = run_commands(temp_dir.path(), &[&["migrate"]])?;

    assert!(output.contains("exit: 1"), "{output}");
    assert_eq!(fs::read_to_string(&rfc_schema)?, "stale schema\n");
    assert!(clause_schema.is_dir());
    Ok(())
}

#[cfg(unix)]
#[test]
fn test_migrate_noop_does_not_require_schema_write_access() -> TestResult {
    use std::os::unix::fs::PermissionsExt;

    let temp_dir = init_project()?;
    let schema_path = temp_dir.path().join("gov/schema/rfc.schema.json");
    let original_permissions = fs::metadata(&schema_path)?.permissions();
    fs::set_permissions(&schema_path, fs::Permissions::from_mode(0o444))?;

    let output = run_commands(temp_dir.path(), &[&["migrate"]])?;

    fs::set_permissions(&schema_path, original_permissions)?;
    assert!(output.contains("exit: 0"), "{output}");
    assert!(output.contains("already at schema version"), "{output}");
    Ok(())
}

#[test]
fn test_migrate_dry_run_reports_would_sync_at_current_version() -> TestResult {
    let temp_dir = init_project()?;
    let expected_version = current_schema_version(temp_dir.path())?;
    let schema_path = temp_dir.path().join("gov/schema/work.schema.json");
    fs::write(&schema_path, "{}\n")?;

    let output = run_commands(temp_dir.path(), &[&["--dry-run", "migrate"]])?;
    assert!(
        output.contains(&format!(
            "Would sync 1 schema file(s); already at schema version {expected_version}"
        )),
        "output: {}",
        output
    );
    assert_eq!(fs::read_to_string(schema_path)?, "{}\n");

    Ok(())
}

#[test]
fn test_migrate_syncs_missing_local_state_gitignore_entry_at_current_version() -> TestResult {
    let temp_dir = init_project()?;
    let expected_version = current_schema_version(temp_dir.path())?;
    let gitignore_path = temp_dir.path().join(".gitignore");
    fs::write(&gitignore_path, ".govctl.lock\n")?;
    // Outside a work tree, migrate decides from the project file. A parent
    // checkout that already excludes the directory would skip the sync.
    let ceiling = git_ceiling_above(temp_dir.path());

    let output = run_commands_with_env(
        temp_dir.path(),
        &[&["migrate"]],
        &[("GIT_CEILING_DIRECTORIES", ceiling.as_str())],
    )?;
    assert!(
        output.contains(&format!(
            "Synced 1 gitignore entry; already at schema version {expected_version}"
        )),
        "output: {}",
        output
    );

    let gitignore = fs::read_to_string(gitignore_path)?;
    assert_eq!(
        gitignore.matches(".govctl.lock").count(),
        1,
        "migrate should not duplicate existing lock ignore entry"
    );
    assert!(
        gitignore.lines().any(|line| line.trim() == ".govctl/"),
        "migrate should add .govctl/ to .gitignore: {}",
        gitignore
    );

    Ok(())
}

#[test]
fn test_migrate_syncs_only_effective_missing_gitignore_entry() -> TestResult {
    let temp_dir = init_project()?;
    git_init_isolated(temp_dir.path())?;
    let expected_version = current_schema_version(temp_dir.path())?;
    // `.govctl.lock` is covered by `.git/info/exclude`; the project
    // `.gitignore` covers neither entry.
    fs::write(temp_dir.path().join(".git/info/exclude"), ".govctl.lock\n")?;
    fs::write(
        temp_dir.path().join(".gitignore"),
        "# project ignores\ntarget/\n",
    )?;

    let output = run_commands(temp_dir.path(), &[&["migrate"]])?;
    assert!(
        output.contains(&format!(
            "Synced 1 gitignore entry; already at schema version {expected_version}"
        )),
        "output: {}",
        output
    );

    let gitignore = fs::read_to_string(temp_dir.path().join(".gitignore"))?;
    assert!(
        gitignore.lines().any(|line| line.trim() == ".govctl/"),
        "migrate should add .govctl/ to .gitignore: {}",
        gitignore
    );
    assert!(
        !gitignore.lines().any(|line| line.trim() == ".govctl.lock"),
        "migrate must not duplicate the exclude-covered entry: {}",
        gitignore
    );

    let check = run_commands(temp_dir.path(), &[&["check"]])?;
    assert!(
        !check.contains("warning[W0111]"),
        "check should be W0111-clean after partial sync: {}",
        check
    );
    Ok(())
}

#[test]
fn test_migrate_repairs_negated_gitignore_entry() -> TestResult {
    let temp_dir = init_project()?;
    git_init_isolated(temp_dir.path())?;
    let expected_version = current_schema_version(temp_dir.path())?;
    // Last-match-wins makes `.govctl.lock` trackable despite its literal line.
    fs::write(
        temp_dir.path().join(".gitignore"),
        ".govctl.lock\n!.govctl.lock\n.govctl/\n",
    )?;

    let check = run_commands(temp_dir.path(), &[&["check"]])?;
    assert!(check.contains("warning[W0111]"), "output: {}", check);
    assert!(check.contains(".govctl.lock"), "output: {}", check);

    let output = run_commands(temp_dir.path(), &[&["migrate"]])?;
    assert!(
        output.contains(&format!(
            "Synced 1 gitignore entry; already at schema version {expected_version}"
        )),
        "output: {}",
        output
    );

    // The re-appended rule sorts after the negation, restoring the ignore.
    let gitignore = fs::read_to_string(temp_dir.path().join(".gitignore"))?;
    assert!(
        gitignore.trim_end().ends_with(".govctl.lock"),
        "migrate should re-append .govctl.lock after the negation: {}",
        gitignore
    );

    let recheck = run_commands(temp_dir.path(), &[&["check"]])?;
    assert!(!recheck.contains("warning[W0111]"), "output: {}", recheck);
    Ok(())
}

#[test]
fn test_tracked_local_state_is_not_synced() -> TestResult {
    let temp_dir = init_project()?;
    git_init_isolated(temp_dir.path())?;
    let git = |args: &[&str]| -> TestResult {
        let status = std::process::Command::new("git")
            .args(args)
            .current_dir(temp_dir.path())
            .status()?;
        assert!(status.success(), "git {args:?} failed");
        Ok(())
    };
    // Commit `.govctl.lock`: ignore rules can never apply to a tracked path,
    // so syncing `.gitignore` entries for it would pile up futile duplicates.
    fs::write(temp_dir.path().join(".govctl.lock"), "lock\n")?;
    git(&["add", "-f", ".govctl.lock"])?;
    git(&[
        "-c",
        "user.email=test@example.com",
        "-c",
        "user.name=govctl-test",
        "commit",
        "-qm",
        "track lock",
    ])?;
    // `.govctl/` stays effectively ignored via its literal line.
    fs::write(temp_dir.path().join(".gitignore"), ".govctl/\n")?;

    let check = run_commands(temp_dir.path(), &[&["check"]])?;
    assert!(
        !check.contains("warning[W0111]"),
        "tracked paths must not warn: {}",
        check
    );

    let before = fs::read_to_string(temp_dir.path().join(".gitignore"))?;
    let migrated = run_commands(temp_dir.path(), &[&["migrate"]])?;
    assert!(
        !migrated.contains("Synced"),
        "migrate must not sync futile entries: {}",
        migrated
    );
    assert_eq!(
        fs::read_to_string(temp_dir.path().join(".gitignore"))?,
        before,
        "migrate must leave .gitignore untouched for tracked paths"
    );

    // A second migrate proves no entries pile up across runs.
    run_commands(temp_dir.path(), &[&["migrate"]])?;
    assert_eq!(
        fs::read_to_string(temp_dir.path().join(".gitignore"))?,
        before,
        "repeated migrate runs must not append duplicates"
    );
    Ok(())
}

#[test]
fn test_tracked_child_does_not_hide_missing_directory_ignore() -> TestResult {
    let temp_dir = init_project()?;
    git_init_isolated(temp_dir.path())?;
    let expected_version = current_schema_version(temp_dir.path())?;
    let git = |args: &[&str]| -> TestResult {
        let status = std::process::Command::new("git")
            .args(args)
            .current_dir(temp_dir.path())
            .status()?;
        assert!(status.success(), "git {args:?} failed");
        Ok(())
    };
    // A tracked file inside `.govctl/` must not make the directory look ignored.
    fs::create_dir_all(temp_dir.path().join(".govctl"))?;
    fs::write(temp_dir.path().join(".govctl/note.txt"), "tracked child\n")?;
    git(&["add", "-f", ".govctl/note.txt"])?;
    git(&[
        "-c",
        "user.email=test@example.com",
        "-c",
        "user.name=govctl-test",
        "commit",
        "-qm",
        "track child",
    ])?;
    fs::write(temp_dir.path().join(".gitignore"), ".govctl.lock\n")?;

    let check = run_commands(temp_dir.path(), &[&["check"]])?;
    assert!(check.contains("warning[W0111]"), "output: {}", check);
    assert!(check.contains(".govctl/"), "output: {}", check);

    let output = run_commands(temp_dir.path(), &[&["migrate"]])?;
    assert!(
        output.contains(&format!(
            "Synced 1 gitignore entry; already at schema version {expected_version}"
        )),
        "output: {}",
        output
    );
    let gitignore = fs::read_to_string(temp_dir.path().join(".gitignore"))?;
    assert_eq!(
        gitignore
            .lines()
            .filter(|line| line.trim() == ".govctl/")
            .count(),
        1,
        "migrate should add the directory ignore once: {}",
        gitignore
    );

    let again = run_commands(temp_dir.path(), &[&["migrate"]])?;
    assert!(
        !again.contains("Synced"),
        "a second migrate must not append another directory entry: {}",
        again
    );
    let gitignore = fs::read_to_string(temp_dir.path().join(".gitignore"))?;
    assert_eq!(
        gitignore
            .lines()
            .filter(|line| line.trim() == ".govctl/")
            .count(),
        1,
        "repeated migrate must not duplicate .govctl/: {}",
        gitignore
    );
    let recheck = run_commands(temp_dir.path(), &[&["check"]])?;
    assert!(
        !recheck.contains("warning[W0111]"),
        "the added directory rule must satisfy check: {}",
        recheck
    );
    Ok(())
}

#[test]
fn test_tracked_child_with_existing_directory_rule_is_stable() -> TestResult {
    let temp_dir = init_project()?;
    git_init_isolated(temp_dir.path())?;
    let git = |args: &[&str]| -> TestResult {
        let status = std::process::Command::new("git")
            .args(args)
            .current_dir(temp_dir.path())
            .status()?;
        assert!(status.success(), "git {args:?} failed");
        Ok(())
    };
    fs::create_dir_all(temp_dir.path().join(".govctl"))?;
    fs::write(temp_dir.path().join(".govctl/note.txt"), "tracked child\n")?;
    git(&["add", "-f", ".govctl/note.txt"])?;
    git(&[
        "-c",
        "user.email=test@example.com",
        "-c",
        "user.name=govctl-test",
        "commit",
        "-qm",
        "track child",
    ])?;

    // Project rule already excludes a new file. The tracked child must not
    // make check warn or migrate append.
    fs::write(
        temp_dir.path().join(".gitignore"),
        ".govctl.lock\n.govctl/\n",
    )?;
    assert_tracked_child_directory_rule_is_stable(temp_dir.path())?;

    // Repo-local exclude is the same contract without a project directory line.
    fs::write(temp_dir.path().join(".gitignore"), ".govctl.lock\n")?;
    fs::write(temp_dir.path().join(".git/info/exclude"), ".govctl/\n")?;
    assert_tracked_child_directory_rule_is_stable(temp_dir.path())?;
    Ok(())
}

fn assert_tracked_child_directory_rule_is_stable(dir: &Path) -> TestResult {
    let before = fs::read_to_string(dir.join(".gitignore"))?;
    let check = run_commands(dir, &[&["check"]])?;
    assert!(
        !check.contains("warning[W0111]"),
        "an existing directory exclusion must not warn while a child is tracked: {}",
        check
    );
    for _ in 0..2 {
        let migrated = run_commands(dir, &[&["migrate"]])?;
        assert!(
            !migrated.contains("Synced"),
            "migrate must not append a directory entry that already excludes new files: {}",
            migrated
        );
    }
    assert_eq!(
        fs::read_to_string(dir.join(".gitignore"))?,
        before,
        "migrate must leave .gitignore untouched"
    );
    Ok(())
}

#[test]
fn test_migrate_rejects_unsupported_schema_even_without_file_changes() -> TestResult {
    let temp_dir = init_project_v1()?;

    let config = fs::read_to_string(temp_dir.path().join("gov/config.toml"))?;
    assert!(config.contains("version = 1"));

    let output = run_commands(temp_dir.path(), &[&["migrate"]])?;
    assert!(
        output.contains("Project schema version 1 is unsupported (minimum: 3)"),
        "output: {output}"
    );

    let config = fs::read_to_string(temp_dir.path().join("gov/config.toml"))?;
    assert!(
        config.contains("version = 1"),
        "unsupported config must remain unchanged: {config}"
    );

    Ok(())
}

#[test]
fn test_migrate_rejects_schema_two_without_rebaselining_signatures() -> TestResult {
    let temp_dir = init_project()?;
    run_commands(
        temp_dir.path(),
        &[
            &["rfc", "new", "Legacy signature RFC"],
            &[
                "clause",
                "new",
                "RFC-0001:C-TEST",
                "Test Clause",
                "-s",
                "Specification",
                "-k",
                "normative",
            ],
            &[
                "clause",
                "edit",
                "RFC-0001:C-TEST",
                "text",
                "--set",
                "Stable normative behavior.",
            ],
            &["rfc", "finalize", "RFC-0001", "normative"],
            &["rfc", "advance", "RFC-0001", "impl"],
            &["rfc", "advance", "RFC-0001", "test"],
        ],
    )?;

    let rfc_path = temp_dir.path().join("gov/rfc/RFC-0001/rfc.toml");
    let mut rfc: toml::Value = toml::from_str(&fs::read_to_string(&rfc_path)?)?;
    rfc.get_mut("govctl")
        .and_then(toml::Value::as_table_mut)
        .ok_or("RFC govctl section is not a table")?
        .insert("signature".to_string(), toml::Value::String("0".repeat(64)));
    fs::write(&rfc_path, toml::to_string_pretty(&rfc)?)?;

    let config_path = temp_dir.path().join("gov/config.toml");
    let mut config: toml::Value = toml::from_str(&fs::read_to_string(&config_path)?)?;
    config["schema"]["version"] = toml::Value::Integer(2);
    fs::write(&config_path, toml::to_string_pretty(&config)?)?;

    let before = fs::read(&rfc_path)?;
    let migrated = run_commands(temp_dir.path(), &[&["migrate"]])?;
    assert!(
        migrated.contains("Project schema version 2 is unsupported (minimum: 3)"),
        "{migrated}"
    );
    assert_eq!(fs::read(&rfc_path)?, before);
    assert_eq!(current_schema_version(temp_dir.path())?, 2);

    Ok(())
}

#[test]
fn test_check_rejects_legacy_json_storage() -> TestResult {
    let temp_dir = init_project_v1()?;
    write_legacy_rfc_project(temp_dir.path())?;

    let output = run_commands(temp_dir.path(), &[&["check"]])?;
    assert!(output.contains("error[E0505]"), "output: {}", output);
    assert!(
        output.contains("Migrate this repository with a compatible earlier govctl version"),
        "output: {}",
        output
    );

    let rfc_dir = temp_dir.path().join("gov/rfc/RFC-0001");
    assert!(rfc_dir.join("rfc.json").exists());
    assert!(!rfc_dir.join("rfc.toml").exists());

    let config = fs::read_to_string(temp_dir.path().join("gov/config.toml"))?;
    assert!(
        config.contains("version = 1"),
        "version should not be bumped on failure: {}",
        config
    );

    Ok(())
}

#[test]
fn test_migrate_v4_source_excludes_to_govignore() -> TestResult {
    let temp_dir = init_project()?;
    write_schema_four_source_scan(
        temp_dir.path(),
        toml::Value::Array(vec![
            toml::Value::String("target/".to_string()),
            toml::Value::String("!literal".to_string()),
            toml::Value::String("#literal".to_string()),
        ]),
    )?;
    fs::write(temp_dir.path().join(".govignore"), "existing-rule\n")?;

    let output = run_commands(temp_dir.path(), &[&["migrate"]])?;
    assert!(output.contains("v4 -> v5"), "{output}");
    assert_eq!(current_schema_version(temp_dir.path())?, 6);
    let config = fs::read_to_string(temp_dir.path().join("gov/config.toml"))?;
    assert!(!config.contains("exclude"), "{config}");
    assert_eq!(
        fs::read_to_string(temp_dir.path().join(".govignore"))?,
        "target/\n\\!literal\n\\#literal\nexisting-rule\n"
    );
    Ok(())
}

#[test]
fn test_migrate_v4_preserves_config_comments_and_section_order() -> TestResult {
    let temp_dir = init_project()?;
    write_schema_four_source_scan(
        temp_dir.path(),
        toml::Value::Array(vec![toml::Value::String("target/".to_string())]),
    )?;
    let config_path = temp_dir.path().join("gov/config.toml");
    let config = fs::read_to_string(&config_path)?
        .replacen("version = 4", "version = 4 # schema version", 1)
        .replacen("[source_scan]", "# source scan settings\n[source_scan]", 1);
    let sections_before = config
        .lines()
        .filter(|line| line.starts_with('['))
        .map(str::to_owned)
        .collect::<Vec<_>>();
    fs::write(&config_path, config)?;

    run_commands(temp_dir.path(), &[&["migrate"]])?;

    let migrated = fs::read_to_string(&config_path)?;
    let sections_after = migrated
        .lines()
        .filter(|line| line.starts_with('['))
        .map(str::to_owned)
        .collect::<Vec<_>>();
    assert!(
        migrated.contains("version = 6 # schema version"),
        "{migrated}"
    );
    assert!(migrated.contains("# source scan settings"), "{migrated}");
    assert!(!migrated.contains("exclude"), "{migrated}");
    assert_eq!(sections_after, sections_before);
    Ok(())
}

#[test]
fn test_migrate_v4_empty_excludes_does_not_create_govignore() -> TestResult {
    let temp_dir = init_project()?;
    write_schema_four_source_scan(temp_dir.path(), toml::Value::Array(vec![]))?;

    let output = run_commands(temp_dir.path(), &[&["migrate"]])?;
    assert!(output.contains("v4 -> v5"), "{output}");
    assert_eq!(current_schema_version(temp_dir.path())?, 6);
    assert!(!temp_dir.path().join(".govignore").exists());
    let config = fs::read_to_string(temp_dir.path().join("gov/config.toml"))?;
    assert!(!config.contains("exclude"), "{config}");
    Ok(())
}

#[test]
fn test_migrate_v4_source_excludes_dry_run_reports_without_writing() -> TestResult {
    let temp_dir = init_project()?;
    write_schema_four_source_scan(
        temp_dir.path(),
        toml::Value::Array(vec![toml::Value::String("target/".to_string())]),
    )?;
    fs::write(temp_dir.path().join(".govignore"), "existing-rule\n")?;
    let config_path = temp_dir.path().join("gov/config.toml");
    let govignore_path = temp_dir.path().join(".govignore");
    let config_before = fs::read(&config_path)?;
    let govignore_before = fs::read(&govignore_path)?;
    let lock_path = temp_dir.path().join("gov/.govctl.lock");
    if lock_path.exists() {
        fs::remove_file(&lock_path)?;
    }

    let output = run_commands(temp_dir.path(), &[&["--dry-run", "migrate"]])?;
    assert!(output.contains("Would write: .govignore"), "{output}");
    assert!(output.contains("Would write: gov/config.toml"), "{output}");
    assert_eq!(fs::read(&config_path)?, config_before);
    assert_eq!(fs::read(&govignore_path)?, govignore_before);
    assert!(!lock_path.exists());
    Ok(())
}

#[test]
fn test_migrate_v4_rejects_multiline_exclude_without_mutation() -> TestResult {
    let temp_dir = init_project()?;
    write_schema_four_source_scan(
        temp_dir.path(),
        toml::Value::Array(vec![toml::Value::String("bad\nrule".to_string())]),
    )?;
    let config_path = temp_dir.path().join("gov/config.toml");
    let config_before = fs::read(&config_path)?;

    let output = run_commands(temp_dir.path(), &[&["migrate"]])?;
    assert!(output.contains("error[E0501]"), "{output}");
    assert!(output.contains("source_scan.exclude[0]"), "{output}");
    assert_eq!(fs::read(&config_path)?, config_before);
    assert!(!temp_dir.path().join(".govignore").exists());
    Ok(())
}

#[test]
fn test_schema_v5_rejects_residual_source_scan_exclude() -> TestResult {
    let temp_dir = init_project()?;
    let config_path = temp_dir.path().join("gov/config.toml");
    let mut config: toml::Value = toml::from_str(&fs::read_to_string(&config_path)?)?;
    config
        .as_table_mut()
        .ok_or("config is not a table")?
        .insert(
            "source_scan".to_string(),
            toml::Value::Table(toml::map::Map::from_iter([(
                "exclude".to_string(),
                toml::Value::Array(vec![]),
            )])),
        );
    fs::write(&config_path, toml::to_string_pretty(&config)?)?;
    let before = fs::read(&config_path)?;

    let output = run_commands(temp_dir.path(), &[&["check"], &["migrate"]])?;
    assert_eq!(output.matches("error[E0501]").count(), 2, "{output}");
    assert!(output.contains("source_scan.exclude"), "{output}");
    assert_eq!(fs::read(&config_path)?, before);
    Ok(())
}

#[test]
fn test_schema_v4_normal_command_requires_migration_without_mutation() -> TestResult {
    let temp_dir = init_project()?;
    write_schema_four_source_scan(temp_dir.path(), toml::Value::Array(vec![]))?;

    let output = run_commands(
        temp_dir.path(),
        &[&["work", "new", "--active", "Must not be created"]],
    )?;
    assert!(output.contains("error[E0505]"), "{output}");
    assert!(output.contains("govctl migrate"), "{output}");
    assert_eq!(fs::read_dir(temp_dir.path().join("gov/work"))?.count(), 0);
    Ok(())
}

#[test]
fn test_schema_v4_gate_precedes_full_config_load_but_not_project_independent_commands() -> TestResult
{
    let temp_dir = init_project()?;
    write_schema_four_source_scan(
        temp_dir.path(),
        toml::Value::String("not-an-array".to_string()),
    )?;

    let output = run_commands(
        temp_dir.path(),
        &[
            &["work", "new", "--active", "Must not be created"],
            &["describe"],
            &["completions", "bash"],
        ],
    )?;
    assert_eq!(output.matches("error[E0505]").count(), 1, "{output}");
    assert!(!output.contains("Failed to parse config"), "{output}");
    assert!(output.contains("\"schema_version\": 1"), "{output}");
    assert!(output.contains("_govctl()"), "{output}");
    assert_eq!(fs::read_dir(temp_dir.path().join("gov/work"))?.count(), 0);
    Ok(())
}

fn set_schema_version(dir: &Path, version: i64) -> TestResult {
    let config_path = dir.join("gov/config.toml");
    let mut config: toml::Value = toml::from_str(&fs::read_to_string(&config_path)?)?;
    config["schema"]["version"] = toml::Value::Integer(version);
    fs::write(config_path, toml::to_string_pretty(&config)?)?;
    Ok(())
}

/// Create one ADR and one Work Item, then give both title-slug file names.
fn slug_named_project() -> Result<tempfile::TempDir, Box<dyn std::error::Error>> {
    let temp_dir = init_project()?;
    run_commands(
        temp_dir.path(),
        &[&["adr", "new", "Slug ADR"], &["work", "new", "Slug work"]],
    )?;
    let adr_dir = temp_dir.path().join("gov/adr");
    fs::rename(
        adr_dir.join("ADR-0001.toml"),
        adr_dir.join("ADR-0001-slug-adr.toml"),
    )?;
    let work_dir = temp_dir.path().join("gov/work");
    let work = fs::read_dir(&work_dir)?
        .next()
        .ok_or("work item missing")??
        .path();
    let stem = work
        .file_stem()
        .and_then(|stem| stem.to_str())
        .ok_or("work item file name")?
        .to_string();
    fs::rename(&work, work_dir.join(format!("{stem}-slug-work.toml")))?;
    set_schema_version(temp_dir.path(), 5)?;
    Ok(temp_dir)
}

type DirSnapshot = Vec<(String, Vec<u8>)>;

fn dir_snapshot(dir: &Path) -> Result<DirSnapshot, Box<dyn std::error::Error>> {
    let mut files = Vec::new();
    for entry in fs::read_dir(dir)? {
        let path = entry?.path();
        if path.is_file() {
            let name = path
                .file_name()
                .ok_or("file name")?
                .to_string_lossy()
                .into_owned();
            files.push((name, fs::read(&path)?));
        }
    }
    files.sort();
    Ok(files)
}

fn renamed_to_ids(
    before: &DirSnapshot,
    after: &DirSnapshot,
) -> Result<bool, Box<dyn std::error::Error>> {
    let mut expected = Vec::new();
    for (_, bytes) in before {
        let parsed: toml::Value = toml::from_str(std::str::from_utf8(bytes)?)?;
        let id = parsed["govctl"]["id"].as_str().ok_or("id")?;
        expected.push((format!("{id}.toml"), bytes.clone()));
    }
    expected.sort();
    Ok(expected == *after)
}

// [[RFC-0002:C-ARTIFACT-FILE-MIGRATION]]
#[test]
fn test_migrate_v5_renames_adr_and_work_files_to_ids() -> TestResult {
    let temp_dir = slug_named_project()?;
    let adr_dir = temp_dir.path().join("gov/adr");
    let work_dir = temp_dir.path().join("gov/work");
    let adrs = dir_snapshot(&adr_dir)?;
    let work = dir_snapshot(&work_dir)?;

    let preview = run_commands(temp_dir.path(), &[&["migrate", "--dry-run"]])?;
    assert!(
        preview.contains("Would rename: gov/adr/ADR-0001-slug-adr.toml -> gov/adr/ADR-0001.toml"),
        "{preview}"
    );
    assert!(
        preview.contains("-slug-work.toml -> gov/work/WI-"),
        "{preview}"
    );
    assert_eq!(dir_snapshot(&adr_dir)?, adrs);
    assert_eq!(dir_snapshot(&work_dir)?, work);
    assert_eq!(current_schema_version(temp_dir.path())?, 5);

    let output = run_commands(temp_dir.path(), &[&["migrate"], &["check"]])?;
    assert!(output.contains("v5 -> v6"), "{output}");
    assert!(output.contains("2 file(s) renamed"), "{output}");
    assert!(!output.contains("error["), "{output}");
    assert_eq!(current_schema_version(temp_dir.path())?, 6);
    assert!(renamed_to_ids(&adrs, &dir_snapshot(&adr_dir)?)?);
    assert!(renamed_to_ids(&work, &dir_snapshot(&work_dir)?)?);
    Ok(())
}

// [[RFC-0002:C-ARTIFACT-FILE-MIGRATION]]
#[test]
fn test_migrate_v5_rejects_rename_conflicts_without_mutation() -> TestResult {
    type Setup = fn(&Path) -> TestResult;
    let cases: [(&str, Setup); 3] = [
        ("cannot be loaded", |dir| {
            fs::write(dir.join("gov/adr/ADR-0009-broken.toml"), "not = [valid")?;
            Ok(())
        }),
        ("duplicate ID ADR-0001", |dir| {
            let adr = dir.join("gov/adr");
            fs::copy(
                adr.join("ADR-0001-slug-adr.toml"),
                adr.join("ADR-0001-copy.toml"),
            )?;
            Ok(())
        }),
        ("is occupied by another file", |dir| {
            let adr = dir.join("gov/adr");
            let text = fs::read_to_string(adr.join("ADR-0001-slug-adr.toml"))?
                .replace("ADR-0001", "ADR-0002");
            fs::write(adr.join("ADR-0001.toml"), text)?;
            Ok(())
        }),
    ];
    for (expected, setup) in cases {
        let temp_dir = slug_named_project()?;
        setup(temp_dir.path())?;
        let adr_dir = temp_dir.path().join("gov/adr");
        let work_dir = temp_dir.path().join("gov/work");
        let adrs = dir_snapshot(&adr_dir)?;
        let work = dir_snapshot(&work_dir)?;

        let output = run_commands(temp_dir.path(), &[&["migrate"]])?;
        assert!(output.contains("error[E0504]"), "{expected}: {output}");
        assert!(output.contains(expected), "{expected}: {output}");
        assert_eq!(dir_snapshot(&adr_dir)?, adrs, "{expected}");
        assert_eq!(dir_snapshot(&work_dir)?, work, "{expected}");
        assert_eq!(current_schema_version(temp_dir.path())?, 5, "{expected}");
    }
    Ok(())
}

// [[RFC-0002:C-COMPATIBILITY-BOUNDARY]]
#[test]
fn test_schema_v5_normal_command_requires_migration_without_mutation() -> TestResult {
    let temp_dir = slug_named_project()?;
    let adr_dir = temp_dir.path().join("gov/adr");
    let adrs = dir_snapshot(&adr_dir)?;

    let output = run_commands(
        temp_dir.path(),
        &[&["adr", "new", "Must not be created"], &["check"]],
    )?;
    assert_eq!(output.matches("error[E0505]").count(), 2, "{output}");
    assert!(output.contains("govctl migrate"), "{output}");
    assert_eq!(dir_snapshot(&adr_dir)?, adrs);
    Ok(())
}

// [[RFC-0002:C-ARTIFACT-FILE]]
#[test]
fn test_check_rejects_adr_and_work_file_names_that_differ_from_ids() -> TestResult {
    let temp_dir = slug_named_project()?;
    set_schema_version(temp_dir.path(), 6)?;

    let output = run_commands(temp_dir.path(), &[&["check"]])?;
    assert!(
        output.contains("error[E0301]: ADR ADR-0001 must be stored in gov/adr/ADR-0001.toml"),
        "{output}"
    );
    assert!(output.contains("error[E0401]: Work Item WI-"), "{output}");
    Ok(())
}

// [[RFC-0002:C-ARTIFACT-FILE-MIGRATION]]: a symlink or directory at the
// target occupies it, and migration must not replace it.
#[cfg(unix)]
#[test]
fn test_migrate_v5_rejects_symlink_and_directory_targets_without_mutation() -> TestResult {
    type Setup = fn(&Path) -> TestResult;
    let cases: [(&str, Setup); 2] = [
        ("dangling symlink", |adr| {
            std::os::unix::fs::symlink(adr.join("missing.toml"), adr.join("ADR-0001.toml"))?;
            Ok(())
        }),
        ("directory", |adr| {
            fs::create_dir(adr.join("ADR-0001.toml"))?;
            Ok(())
        }),
    ];
    for (label, setup) in cases {
        let temp_dir = slug_named_project()?;
        let adr_dir = temp_dir.path().join("gov/adr");
        setup(&adr_dir)?;
        let adrs = dir_snapshot(&adr_dir)?;

        let output = run_commands(temp_dir.path(), &[&["migrate"]])?;
        assert!(
            output.contains("is occupied by another file"),
            "{label}: {output}"
        );
        assert_eq!(dir_snapshot(&adr_dir)?, adrs, "{label}");
        assert!(
            fs::symlink_metadata(adr_dir.join("ADR-0001.toml")).is_ok(),
            "{label}"
        );
        assert_eq!(current_schema_version(temp_dir.path())?, 5, "{label}");
    }
    Ok(())
}

// [[RFC-0002:C-ARTIFACT-FILE]] and [[RFC-0002:C-ARTIFACT-LOADING]]: a dangling
// symlink at the allocated path is an unloadable Work Item file, so creation
// fails, names it, and never writes through the link.
#[cfg(unix)]
#[test]
fn test_work_new_fails_when_a_dangling_symlink_occupies_the_id_path() -> TestResult {
    let temp_dir = init_project()?;
    let work_dir = temp_dir.path().join("gov/work");
    let referent = temp_dir.path().join("referent.toml");
    let link = work_dir.join(format!("WI-{}-001.toml", common::today()));
    std::os::unix::fs::symlink(&referent, &link)?;

    let output = run_commands(temp_dir.path(), &[&["work", "new", "Blocked"]])?;
    assert!(output.contains("exit: 1"), "{output}");
    let link_name = link
        .file_name()
        .ok_or("link has a file name")?
        .to_string_lossy()
        .into_owned();
    assert!(output.contains(&link_name), "{output}");
    assert!(!referent.exists());
    assert!(fs::symlink_metadata(&link)?.file_type().is_symlink());
    Ok(())
}

/// A Guard named from its title slug, as `guard new` wrote before schema 6.
fn slug_named_guard_project() -> Result<tempfile::TempDir, Box<dyn std::error::Error>> {
    let temp_dir = init_project()?;
    run_commands(temp_dir.path(), &[&["guard", "new", "Slug guard"]])?;
    let guard_dir = temp_dir.path().join("gov/guard");
    fs::rename(
        guard_dir.join("GUARD-SLUG-GUARD.toml"),
        guard_dir.join("slug-guard.toml"),
    )?;
    Ok(temp_dir)
}

// [[RFC-0002:C-ARTIFACT-FILE-MIGRATION]]
#[test]
fn test_migrate_v5_renames_guard_files_to_ids() -> TestResult {
    let temp_dir = slug_named_guard_project()?;
    set_schema_version(temp_dir.path(), 5)?;
    let guard_dir = temp_dir.path().join("gov/guard");
    let before = fs::read(guard_dir.join("slug-guard.toml"))?;

    let preview = run_commands(temp_dir.path(), &[&["migrate", "--dry-run"]])?;
    assert!(
        preview.contains("gov/guard/slug-guard.toml -> gov/guard/GUARD-SLUG-GUARD.toml"),
        "{preview}"
    );

    let output = run_commands(temp_dir.path(), &[&["migrate"]])?;
    assert!(!output.contains("error["), "{output}");
    assert_eq!(fs::read(guard_dir.join("GUARD-SLUG-GUARD.toml"))?, before);
    assert!(!guard_dir.join("slug-guard.toml").exists());
    Ok(())
}

// [[RFC-0002:C-ARTIFACT-FILE]]
#[test]
fn test_check_rejects_a_guard_file_name_that_differs_from_its_id() -> TestResult {
    let temp_dir = slug_named_guard_project()?;
    let output = run_commands(temp_dir.path(), &[&["check"]])?;
    assert!(
        output.contains(
            "error[E1001]: Guard GUARD-SLUG-GUARD must be stored in gov/guard/GUARD-SLUG-GUARD.toml"
        ),
        "{output}"
    );
    Ok(())
}

// [[RFC-0002:C-ARTIFACT-FILE]]: an occupied ID path, even a dangling
// symlink, makes `guard new` fail without writing through it.
#[cfg(unix)]
#[test]
fn test_guard_new_fails_when_the_id_path_is_occupied() -> TestResult {
    let temp_dir = init_project()?;
    let guard_dir = temp_dir.path().join("gov/guard");
    fs::create_dir_all(&guard_dir)?;
    let referent = temp_dir.path().join("referent.toml");
    let link = guard_dir.join("GUARD-OCCUPIED.toml");
    std::os::unix::fs::symlink(&referent, &link)?;

    let output = run_commands(temp_dir.path(), &[&["guard", "new", "Occupied"]])?;
    assert!(output.contains("exit: 1"), "{output}");
    assert!(output.contains("GUARD-OCCUPIED.toml"), "{output}");
    assert!(!referent.exists());
    assert!(fs::symlink_metadata(&link)?.file_type().is_symlink());
    Ok(())
}
