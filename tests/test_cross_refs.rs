//! End-to-end integration tests for cross-project governance references ([[RFC-0012]]).

mod common;

use common::{init_project, run_commands, run_commands_with_env, toml_escaped};
use std::fs;
use std::process::Command;

fn govctl_bin() -> &'static str {
    env!("CARGO_BIN_EXE_govctl")
}

#[test]
fn cross_project_snapshot_local_override_drift_and_render_work_end_to_end() -> common::TestResult {
    let upstream = init_project()?;
    let downstream = init_project()?;

    // 1. Upstream project creates RFC-0001 with C-CONTRACT and exports a snapshot.
    run_commands(
        upstream.path(),
        &[
            &["rfc", "new", "Upstream Contract"],
            &[
                "clause",
                "new",
                "RFC-0001:C-CONTRACT",
                "Contract",
                "-s",
                "Specification",
                "-k",
                "normative",
            ],
            &["rfc", "finalize", "RFC-0001", "normative"],
        ],
    )?;

    let export_out = Command::new(govctl_bin())
        .current_dir(upstream.path())
        .args(["export", "-o", "json"])
        .output()?;
    assert!(export_out.status.success(), "upstream export failed");
    let snap_dir = downstream.path().join("gov/external");
    fs::create_dir_all(&snap_dir)?;
    fs::write(snap_dir.join("upstream.export.json"), &export_out.stdout)?;

    // 2. Downstream declares [projects.upstream] with snapshot + docs_url and enables source_scan.
    let cfg_path = downstream.path().join("gov/config.toml");
    let mut cfg_text = fs::read_to_string(&cfg_path)?;
    cfg_text.push_str(
        "\n[source_scan]\nenabled = true\ninclude = [\"src/**/*.rs\"]\n\n\
         [projects.upstream]\nsnapshot = \"gov/external/upstream.export.json\"\n\
         docs_url = \"https://example.org/upstream\"\n",
    );
    fs::write(&cfg_path, cfg_text)?;

    // 3. Downstream creates ADR referencing upstream::RFC-0001 in refs + inline prose,
    //    and a Rust source file referencing [[upstream::RFC-0001:C-CONTRACT]].
    let step3_out = run_commands(
        downstream.path(),
        &[
            &["adr", "new", "Adopt Upstream Contract"],
            &[
                "adr",
                "edit",
                "ADR-0001",
                "refs",
                "--add",
                "upstream::RFC-0001",
            ],
            &[
                "adr",
                "edit",
                "ADR-0001",
                "context",
                "--set",
                "Follows [[upstream::RFC-0001:C-CONTRACT]].",
            ],
        ],
    )?;
    assert!(
        step3_out.contains("upstream::RFC-0001"),
        "step3 output: {step3_out}"
    );
    fs::create_dir_all(downstream.path().join("src"))?;
    fs::write(
        downstream.path().join("src/lib.rs"),
        "// Implements [[upstream::RFC-0001:C-CONTRACT]]\npub fn ok() {}\n",
    )?;

    // 4. Snapshot-only check passes with zero errors and zero drift warnings.
    let check_snap = Command::new(govctl_bin())
        .current_dir(downstream.path())
        .arg("check")
        .output()?;
    let check_snap_out = format!(
        "{}{}",
        String::from_utf8_lossy(&check_snap.stdout),
        String::from_utf8_lossy(&check_snap.stderr)
    );
    assert!(
        check_snap.status.success(),
        "snapshot check failed: {check_snap_out}"
    );
    assert!(
        check_snap_out.contains("1 source files scanned"),
        "source scan must actually run: {check_snap_out}"
    );
    assert!(
        !check_snap_out.contains("W0119"),
        "unexpected drift: {check_snap_out}"
    );

    // 5. Export preserves alias::ID in downstream refs.
    let ds_export = Command::new(govctl_bin())
        .current_dir(downstream.path())
        .args(["export", "-o", "json"])
        .output()?;
    assert!(ds_export.status.success());
    let ds_json = String::from_utf8_lossy(&ds_export.stdout);
    assert!(
        ds_json.contains("upstream::RFC-0001"),
        "step3_out:\n{step3_out}\nds_json:\n{ds_json}\nds_err:\n{}",
        String::from_utf8_lossy(&ds_export.stderr)
    );

    // 6. Render ADR expands both structured refs and inline [[...]] to docs_url links.
    run_commands(downstream.path(), &[&["render", "adr"]])?;
    let adr_md = fs::read_to_string(downstream.path().join("docs/adr/ADR-0001.md"))?;
    assert!(
        adr_md.contains("[upstream::RFC-0001](https://example.org/upstream/rfc/RFC-0001.html)")
    );
    assert!(adr_md.contains(
        "[upstream::RFC-0001:C-CONTRACT](https://example.org/upstream/rfc/RFC-0001.html#rfc-0001c-contract)"
    ));

    // 7. Upstream adds C-NEW (not in snapshot). Per-workspace .govctl/local.toml override
    //    lets downstream validate upstream::RFC-0001:C-NEW while emitting W0119 snapshot drift.
    run_commands(
        upstream.path(),
        &[&[
            "clause",
            "new",
            "RFC-0001:C-NEW",
            "New Clause",
            "-s",
            "Specification",
            "-k",
            "normative",
        ]],
    )?;
    fs::create_dir_all(downstream.path().join(".govctl"))?;
    fs::write(
        downstream.path().join(".govctl/local.toml"),
        format!(
            "[projects.upstream]\npath = \"{}\"\n",
            toml_escaped(upstream.path())
        ),
    )?;
    run_commands(
        downstream.path(),
        &[&[
            "adr",
            "edit",
            "ADR-0001",
            "refs",
            "--add",
            "upstream::RFC-0001:C-NEW",
        ]],
    )?;

    let check_local = Command::new(govctl_bin())
        .current_dir(downstream.path())
        .arg("check")
        .output()?;
    let check_local_out = format!(
        "{}{}",
        String::from_utf8_lossy(&check_local.stdout),
        String::from_utf8_lossy(&check_local.stderr)
    );
    assert!(
        check_local.status.success(),
        "local override check should succeed with drift warning: {check_local_out}"
    );
    assert!(
        check_local_out.contains("W0119"),
        "expected W0119 snapshot drift warning: {check_local_out}"
    );

    // 8. Env override GOVCTL_PROJECT_UPSTREAM also works and takes precedence.
    fs::remove_file(downstream.path().join(".govctl/local.toml"))?;
    let env_val = upstream.path().display().to_string();
    let env_out = run_commands_with_env(
        downstream.path(),
        &[&["check"]],
        &[("GOVCTL_PROJECT_UPSTREAM", env_val.as_str())],
    )?;
    assert!(env_out.contains("W0119"), "env override output: {env_out}");

    // 9. Authority hierarchy rejects RFC referencing peer ADR (even via refs edit).
    run_commands(downstream.path(), &[&["rfc", "new", "Downstream Spec"]])?;
    let bad_edit = Command::new(govctl_bin())
        .current_dir(downstream.path())
        .args([
            "rfc",
            "edit",
            "RFC-0001",
            "refs",
            "--add",
            "upstream::ADR-0001",
        ])
        .output()?;
    assert!(
        !bad_edit.status.success(),
        "RFC -> peer ADR must be rejected"
    );
    let bad_err = String::from_utf8_lossy(&bad_edit.stderr);
    assert!(bad_err.contains("E0112"), "expected E0112: {bad_err}");

    Ok(())
}
