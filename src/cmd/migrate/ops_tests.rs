use super::*;
use crate::config::Config;
use std::fs;

fn test_config(temp_dir: &tempfile::TempDir) -> Config {
    let mut config = Config {
        gov_root: temp_dir.path().join("gov"),
        ..Config::default()
    };
    config.paths.docs_output = temp_dir.path().join("docs");
    config
}

#[test]
fn execute_ops_removes_created_files_when_later_apply_fails()
-> Result<(), Box<dyn std::error::Error>> {
    let temp_dir = tempfile::tempdir()?;
    let config = test_config(&temp_dir);
    fs::create_dir_all(&config.gov_root)?;
    let created = config.gov_root.join("created.txt");
    let bad_target = config.gov_root.join("bad-target");
    fs::create_dir_all(&bad_target)?;

    let result = execute_ops(
        &config,
        &[
            FileOp::Write {
                path: created.clone(),
                content: "created".to_string(),
            },
            FileOp::Write {
                path: bad_target,
                content: "cannot replace directory".to_string(),
            },
        ],
    );

    assert!(result.is_err());
    assert!(
        !created.exists(),
        "created migration target should be removed on rollback"
    );
    assert!(!config.gov_root.join(".migrate-stage").exists());
    assert!(!config.gov_root.join(".migrate-backup").exists());
    Ok(())
}

#[test]
fn execute_ops_restores_modified_and_renamed_files_when_later_apply_fails()
-> Result<(), Box<dyn std::error::Error>> {
    let temp_dir = tempfile::tempdir()?;
    let config = test_config(&temp_dir);
    fs::create_dir_all(&config.gov_root)?;
    let modified = config.gov_root.join("modified.txt");
    let renamed = config.gov_root.join("renamed.txt");
    let moved = config.gov_root.join("moved.txt");
    let bad_target = config.gov_root.join("bad-target");
    fs::write(&modified, "old")?;
    fs::write(&renamed, "kept")?;
    fs::create_dir_all(&bad_target)?;

    let result = execute_ops(
        &config,
        &[
            FileOp::Write {
                path: modified.clone(),
                content: "new".to_string(),
            },
            FileOp::Rename {
                from: renamed.clone(),
                to: moved.clone(),
            },
            FileOp::Write {
                path: bad_target,
                content: "cannot replace directory".to_string(),
            },
        ],
    );

    assert!(result.is_err());
    assert_eq!(fs::read_to_string(modified)?, "old");
    assert_eq!(fs::read_to_string(renamed)?, "kept");
    assert!(!moved.exists());
    assert!(!config.gov_root.join(".migrate-stage").exists());
    assert!(!config.gov_root.join(".migrate-backup").exists());
    Ok(())
}

#[test]
fn execute_ops_retains_backup_and_reports_e0903_when_rollback_fails()
-> Result<(), Box<dyn std::error::Error>> {
    let temp_dir = tempfile::tempdir()?;
    let config = test_config(&temp_dir);
    fs::create_dir_all(&config.gov_root)?;
    let victim = config.gov_root.join("victim");
    let bad_target = config.gov_root.join("bad-target");
    fs::write(&victim, "old")?;
    fs::create_dir(&bad_target)?;

    let error = match execute_ops(
        &config,
        &[
            FileOp::Write {
                path: victim.clone(),
                content: "new".to_string(),
            },
            FileOp::Rename {
                from: victim.clone(),
                to: config.gov_root.join("victim-moved"),
            },
            FileOp::Write {
                path: victim.join("child"),
                content: "forces victim to become a directory".to_string(),
            },
            FileOp::Write {
                path: bad_target,
                content: "cannot replace directory".to_string(),
            },
        ],
    ) {
        Ok(()) => return Err("rollback unexpectedly succeeded".into()),
        Err(error) => error,
    };

    assert_eq!(error.code, DiagnosticCode::E0903UnexpectedError);
    assert!(error.message.contains("restoration may be incomplete"));
    assert!(error.message.contains("recovery backup retained at"));
    assert!(!config.gov_root.join(".migrate-stage").exists());
    assert!(config.gov_root.join(".migrate-backup").exists());
    Ok(())
}

#[test]
fn execute_ops_renames_back_when_a_later_rename_target_exists()
-> Result<(), Box<dyn std::error::Error>> {
    let temp_dir = tempfile::tempdir()?;
    let config = test_config(&temp_dir);
    fs::create_dir_all(&config.gov_root)?;
    let first = config.gov_root.join("ADR-0001-first.toml");
    let second = config.gov_root.join("ADR-0002-second.toml");
    let occupied = config.gov_root.join("ADR-0002.toml");
    fs::write(&first, "first")?;
    fs::write(&second, "second")?;
    fs::write(&occupied, "kept")?;

    let result = execute_ops(
        &config,
        &[
            FileOp::Rename {
                from: first.clone(),
                to: config.gov_root.join("ADR-0001.toml"),
            },
            FileOp::Rename {
                from: second.clone(),
                to: occupied.clone(),
            },
        ],
    );

    assert!(result.is_err());
    assert_eq!(fs::read_to_string(&first)?, "first");
    assert_eq!(fs::read_to_string(&second)?, "second");
    assert_eq!(fs::read_to_string(&occupied)?, "kept");
    assert!(!config.gov_root.join("ADR-0001.toml").exists());
    Ok(())
}

#[cfg(unix)]
#[test]
fn execute_ops_never_replaces_a_dangling_symlink_at_the_rename_target()
-> Result<(), Box<dyn std::error::Error>> {
    let temp_dir = tempfile::tempdir()?;
    let config = test_config(&temp_dir);
    fs::create_dir_all(&config.gov_root)?;
    let source = config.gov_root.join("ADR-0001-slug.toml");
    let target = config.gov_root.join("ADR-0001.toml");
    fs::write(&source, "source")?;
    std::os::unix::fs::symlink(config.gov_root.join("missing.toml"), &target)?;

    let result = execute_ops(
        &config,
        &[FileOp::Rename {
            from: source.clone(),
            to: target.clone(),
        }],
    );

    let Err(err) = result else {
        return Err("an occupied rename target must be rejected".into());
    };
    assert!(err.message.contains("already exists"), "{}", err.message);
    assert_eq!(fs::read_to_string(&source)?, "source");
    assert!(fs::symlink_metadata(&target)?.file_type().is_symlink());
    Ok(())
}

#[test]
fn execute_ops_renames_a_file_whose_name_differs_only_in_case()
-> Result<(), Box<dyn std::error::Error>> {
    let temp_dir = tempfile::tempdir()?;
    let config = test_config(&temp_dir);
    fs::create_dir_all(&config.gov_root)?;
    let source = config.gov_root.join("adr-0001.toml");
    let target = config.gov_root.join("ADR-0001.toml");
    fs::write(&source, "content")?;

    execute_ops(
        &config,
        &[FileOp::Rename {
            from: source,
            to: target.clone(),
        }],
    )?;

    let names: Vec<String> = fs::read_dir(&config.gov_root)?
        .filter_map(Result::ok)
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .filter(|name| name.ends_with(".toml"))
        .collect();
    assert_eq!(names, vec!["ADR-0001.toml".to_string()]);
    assert_eq!(fs::read_to_string(&target)?, "content");
    Ok(())
}

/// A hard link to the source that appears at the target after planning
/// occupies the target. The move must fail and leave both names in place
/// rather than treat the link as the source itself.
#[test]
fn execute_ops_rejects_a_hard_link_created_at_the_target_after_planning()
-> Result<(), Box<dyn std::error::Error>> {
    let temp_dir = tempfile::tempdir()?;
    let config = test_config(&temp_dir);
    fs::create_dir_all(&config.gov_root)?;
    let source = config.gov_root.join("ADR-0001-slug.toml");
    let target = config.gov_root.join("ADR-0001.toml");
    fs::write(&source, "source")?;
    let ops = [FileOp::Rename {
        from: source.clone(),
        to: target.clone(),
    }];
    fs::hard_link(&source, &target)?;

    let Err(err) = execute_ops(&config, &ops) else {
        return Err("a hard link at the target must be rejected".into());
    };
    assert!(err.message.contains("already exists"), "{}", err.message);
    assert_eq!(fs::read_to_string(&source)?, "source");
    assert_eq!(fs::read_to_string(&target)?, "source");
    Ok(())
}

/// On a case-sensitive file system, a hard link whose name differs from the
/// source only in case is a separate entry, not a case alias.
#[test]
fn execute_ops_rejects_a_case_variant_hard_link_at_the_target()
-> Result<(), Box<dyn std::error::Error>> {
    let temp_dir = tempfile::tempdir()?;
    let config = test_config(&temp_dir);
    fs::create_dir_all(&config.gov_root)?;
    let source = config.gov_root.join("adr-0001.toml");
    let target = config.gov_root.join("ADR-0001.toml");
    fs::write(&source, "source")?;
    if fs::hard_link(&source, &target).is_err() {
        // Case-insensitive file system: both names are one entry.
        return Ok(());
    }

    let Err(err) = execute_ops(
        &config,
        &[FileOp::Rename {
            from: source.clone(),
            to: target.clone(),
        }],
    ) else {
        return Err("a case-variant hard link at the target must be rejected".into());
    };
    assert!(err.message.contains("already exists"), "{}", err.message);
    assert!(source.exists() && target.exists());
    Ok(())
}

fn staged_leftovers(dir: &std::path::Path) -> Result<Vec<String>, std::io::Error> {
    Ok(fs::read_dir(dir)?
        .filter_map(Result::ok)
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .filter(|name| name.starts_with(".govctl-move-"))
        .collect())
}

/// The temporary link used to move a file is removed whether the move
/// succeeds or the target turns out to be occupied.
#[test]
fn execute_ops_leaves_no_staged_link_after_success_or_rejection()
-> Result<(), Box<dyn std::error::Error>> {
    let temp_dir = tempfile::tempdir()?;
    let config = test_config(&temp_dir);
    fs::create_dir_all(&config.gov_root)?;
    let moved = config.gov_root.join("ADR-0001-slug.toml");
    let blocked = config.gov_root.join("ADR-0002-slug.toml");
    let occupied = config.gov_root.join("ADR-0002.toml");
    fs::write(&moved, "moved")?;
    fs::write(&blocked, "blocked")?;
    fs::write(&occupied, "kept")?;

    execute_ops(
        &config,
        &[FileOp::Rename {
            from: moved,
            to: config.gov_root.join("ADR-0001.toml"),
        }],
    )?;
    assert!(
        execute_ops(
            &config,
            &[FileOp::Rename {
                from: blocked.clone(),
                to: occupied.clone(),
            }],
        )
        .is_err()
    );

    assert_eq!(staged_leftovers(&config.gov_root)?, Vec::<String>::new());
    assert_eq!(fs::read_to_string(&blocked)?, "blocked");
    assert_eq!(fs::read_to_string(&occupied)?, "kept");
    Ok(())
}

/// When the target is occupied and the source name is also taken before it
/// can be restored, the content survives under the temporary name and the
/// diagnostic says where.
#[test]
fn move_reports_where_content_is_kept_when_the_source_cannot_be_restored()
-> Result<(), Box<dyn std::error::Error>> {
    let temp_dir = tempfile::tempdir()?;
    let source = temp_dir.path().join("ADR-0001-slug.toml");
    let target = temp_dir.path().join("ADR-0001.toml");
    fs::write(&source, "original")?;

    let result = move_no_replace_with(&source, &target, || {
        let _ = fs::write(&target, "occupant");
        let _ = fs::write(&source, "intruder");
    });
    let Err(err) = result else {
        return Err("an occupied target must be rejected".into());
    };
    let diagnostic = rename_error(&source, &target, err);

    assert_eq!(
        diagnostic.code,
        crate::diagnostic::DiagnosticCode::E0903UnexpectedError
    );
    let kept = std::path::PathBuf::from(&diagnostic.file);
    assert!(
        kept.file_name()
            .is_some_and(|name| name.to_string_lossy().starts_with(".govctl-move-")),
        "{}",
        diagnostic.message
    );
    // The location uses `/`; the message shows the native path.
    assert!(
        diagnostic
            .message
            .replace('\\', "/")
            .contains(&diagnostic.file)
    );
    assert_eq!(fs::read_to_string(&kept)?, "original");
    assert_eq!(fs::read_to_string(&source)?, "intruder");
    assert_eq!(fs::read_to_string(&target)?, "occupant");
    Ok(())
}

#[test]
fn unsupported_hard_links_get_an_explanatory_diagnostic() {
    use std::io;
    assert!(super::links_unsupported(&io::Error::from(
        io::ErrorKind::Unsupported
    )));
    assert!(!super::links_unsupported(&io::Error::from(
        io::ErrorKind::NotFound
    )));
    #[cfg(unix)]
    {
        assert!(
            super::links_unsupported(&io::Error::from_raw_os_error(1)),
            "EPERM"
        );
        assert!(
            !super::links_unsupported(&io::Error::from_raw_os_error(13)),
            "EACCES"
        );
    }
    #[cfg(target_os = "macos")]
    assert!(super::links_unsupported(&io::Error::from_raw_os_error(45)));
    #[cfg(target_os = "linux")]
    assert!(super::links_unsupported(&io::Error::from_raw_os_error(95)));

    let diagnostic = super::rename_error(
        Path::new("gov/adr/ADR-0001-slug.toml"),
        Path::new("gov/adr/ADR-0001.toml"),
        super::MoveError::LinksUnsupported(io::Error::from(io::ErrorKind::Unsupported)),
    );
    assert_eq!(diagnostic.code, DiagnosticCode::E0901IoError);
    assert!(
        diagnostic
            .message
            .contains("hard link next to gov/adr/ADR-0001-slug.toml")
    );
    assert!(
        diagnostic
            .message
            .contains("file system that supports hard links")
    );
    assert!(diagnostic.message.contains("govctl migrate --dry-run"));
    assert!(diagnostic.message.contains("run `govctl migrate` again"));
}

/// A failing first hard link stops the move before the source is touched.
/// An unwritable directory makes the link fail with `EACCES`, an ordinary
/// permission error rather than missing hard-link support.
#[cfg(unix)]
#[test]
fn a_failing_first_link_leaves_the_source_untouched() -> Result<(), Box<dyn std::error::Error>> {
    use std::os::unix::fs::PermissionsExt;
    let temp = tempfile::tempdir()?;
    let dir = temp.path().join("adr");
    fs::create_dir(&dir)?;
    let from = dir.join("ADR-0001-slug.toml");
    fs::write(&from, "content")?;
    fs::set_permissions(&dir, fs::Permissions::from_mode(0o555))?;

    let result = super::move_no_replace(&from, &dir.join("ADR-0001.toml"));
    fs::set_permissions(&dir, fs::Permissions::from_mode(0o755))?;
    match result {
        // Permission checks do not apply, for example when running as root.
        Ok(()) => return Ok(()),
        Err(super::MoveError::Io(err)) => {
            assert_eq!(err.kind(), std::io::ErrorKind::PermissionDenied);
        }
        Err(_) => return Err("expected a plain I/O error".into()),
    }
    assert_eq!(fs::read_to_string(&from)?, "content");
    assert!(!dir.join("ADR-0001.toml").exists());
    Ok(())
}
