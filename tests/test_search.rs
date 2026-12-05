mod common;

use common::{init_project, run_commands, write_guard_with_timeout};
use rusqlite::Connection;
use std::fs;
use std::path::Path;

/// run_commands wraps command output with `$ govctl ...` headers and `exit:`
/// trailers; extract the outermost JSON array from the captured text.
fn parse_json_rows(output: &str) -> Result<Vec<serde_json::Value>, Box<dyn std::error::Error>> {
    let start = output.find('[').ok_or("json array start missing")?;
    let end = output.rfind(']').ok_or("json array end missing")?;
    Ok(serde_json::from_str(&output[start..=end])?)
}

fn write_clause(
    dir: &Path,
    rfc_id: &str,
    clause_id: &str,
    tag: Option<&str>,
) -> common::TestResult {
    let tags = tag
        .map(|tag| format!("tags = [\"{tag}\"]\n"))
        .unwrap_or_default();
    let path = dir
        .join("gov/rfc")
        .join(rfc_id)
        .join("clauses")
        .join(format!("{clause_id}.toml"));
    fs::write(
        path,
        format!(
            r#"[govctl]
id = "{clause_id}"
title = "Cache Clause"
kind = "normative"
status = "active"
anchors = ["cache-anchor"]
since = "0.1.0"
superseded_by = "C-NEXT"
{tags}
[content]
text = "cache clause body"
"#
        ),
    )?;
    Ok(())
}

fn write_search_rfc(dir: &Path) -> common::TestResult {
    let rfc_dir = dir.join("gov/rfc/RFC-0001");
    fs::create_dir_all(rfc_dir.join("clauses"))?;
    fs::write(
        rfc_dir.join("rfc.toml"),
        r#"[govctl]
id = "RFC-0001"
title = "Cache Policy"
version = "0.1.0"
status = "draft"
phase = "spec"
owners = ["@test-user"]
created = "2026-01-01"
refs = ["ADR-0001"]
tags = ["rfctag"]

[[sections]]
title = "Cache Specification"
clauses = ["clauses/C-CACHE.toml"]

[[changelog]]
version = "0.1.0"
date = "2026-01-01"
notes = "cache changelog note"
added = ["cache added"]
changed = ["cache changed"]
deprecated = ["cache deprecated"]
removed = ["cache removed"]
fixed = ["cache fixed"]
security = ["cache security"]
"#,
    )?;
    Ok(())
}

fn write_adr(dir: &Path) -> common::TestResult {
    fs::write(
        dir.join("gov/adr/ADR-0001-cache-decision.toml"),
        r#"[govctl]
id = "ADR-0001"
title = "Cache Decision"
status = "superseded"
date = "2026-01-01"
superseded_by = "ADR-0002"
refs = ["RFC-0001"]
tags = ["adrtag"]

[content]
context = "cache context"
decision = "Use cache search"
consequences = "Searchable ADR"

[[content.alternatives]]
text = "cache alternative"
status = "rejected"
pros = ["cache pro"]
cons = ["cache con"]
rejection_reason = "cache reason"
"#,
    )?;
    Ok(())
}

fn write_work(dir: &Path, id: &str, title: &str, description: &str) -> common::TestResult {
    fs::write(
        dir.join("gov/work/2026-01-01-search-work.toml"),
        format!(
            r#"[govctl]
id = "{id}"
title = "{title}"
status = "active"
created = "2026-01-01"
started = "2026-01-01"
refs = ["RFC-0001"]
depends_on = ["WI-2026-01-01-999"]
tags = ["worktag"]

[content]
description = "{description}"
notes = ["cache durable note"]

[[content.acceptance_criteria]]
text = "cache criterion"
status = "pending"
category = "chore"
"#
        ),
    )?;
    Ok(())
}

fn write_work_with_journal(dir: &Path) -> common::TestResult {
    fs::write(
        dir.join("gov/work/2026-01-01-journal-work.toml"),
        r#"[govctl]
id = "WI-2026-01-01-002"
title = "Journal Work"
status = "active"
created = "2026-01-01"
started = "2026-01-01"

[content]
description = "stable searchable body"

[[content.journal]]
date = "2026-01-01"
content = "journalonlytoken"
"#,
    )?;
    Ok(())
}

#[test]
fn test_search_finds_all_artifact_types_and_output_formats() -> common::TestResult {
    let temp_dir = init_project()?;
    write_search_rfc(temp_dir.path())?;
    write_clause(temp_dir.path(), "RFC-0001", "C-CACHE", Some("searchtag"))?;
    write_adr(temp_dir.path())?;
    write_work(
        temp_dir.path(),
        "WI-2026-01-01-001",
        "Cache Work",
        "cache work body",
    )?;
    write_guard_with_timeout(
        temp_dir.path(),
        "GUARD-CACHE",
        "echo cache",
        Some("cache"),
        5,
    )?;

    let json = run_commands(
        temp_dir.path(),
        &[&["search", "cache", "-o", "json", "-n", "40"]],
    )?;
    assert!(json.contains("\"kind\": \"rfc\""), "{json}");
    assert!(json.contains("\"kind\": \"clause\""), "{json}");
    assert!(json.contains("\"kind\": \"adr\""), "{json}");
    assert!(json.contains("\"kind\": \"work\""), "{json}");
    assert!(json.contains("\"kind\": \"guard\""), "{json}");
    assert!(json.contains("\"path\""), "{json}");
    assert!(json.contains("\"snippet\""), "{json}");

    let plain = run_commands(
        temp_dir.path(),
        &[&["search", "cache", "--type", "guard", "-o", "plain"]],
    )?;
    assert!(plain.contains("GUARD-CACHE"), "{plain}");
    assert!(!plain.contains("ADR-0001"), "{plain}");

    let tagged = run_commands(
        temp_dir.path(),
        &[&["search", "cache", "--tag", "searchtag", "-o", "plain"]],
    )?;
    assert!(tagged.contains("RFC-0001:C-CACHE"), "{tagged}");
    assert!(!tagged.contains("ADR-0001"), "{tagged}");

    let table = run_commands(temp_dir.path(), &[&["search", "cache", "--type", "rfc"]])?;
    assert!(table.contains("Kind"), "{table}");
    assert!(table.contains("ID"), "{table}");
    assert!(table.contains("Title"), "{table}");
    assert!(table.contains("Path"), "{table}");
    assert!(table.contains("Snippet"), "{table}");

    let stemmed = run_commands(
        temp_dir.path(),
        &[&["search", "caching", "--type", "work", "-o", "plain"]],
    )?;
    assert!(stemmed.contains("WI-2026-01-01-001"), "{stemmed}");

    let clause = run_commands(
        temp_dir.path(),
        &[&["search", "cache", "--type", "clause", "-o", "plain"]],
    )?;
    assert!(clause.contains("RFC-0001:C-CACHE"), "{clause}");

    let adr = run_commands(
        temp_dir.path(),
        &[&[
            "search",
            "cache",
            "--type",
            "adr",
            "--reindex",
            "-o",
            "plain",
        ]],
    )?;
    assert!(adr.contains("ADR-0001"), "{adr}");
    Ok(())
}

#[test]
fn test_search_sync_updates_changed_and_deleted_artifacts() -> common::TestResult {
    let temp_dir = init_project()?;
    let work_id = "WI-2026-01-01-001";
    write_work(temp_dir.path(), work_id, "Needle Work", "needle body")?;

    let initial = run_commands(
        temp_dir.path(),
        &[&["search", "needle", "--type", "work", "-o", "plain"]],
    )?;
    assert!(initial.contains(work_id), "{initial}");

    write_work(temp_dir.path(), work_id, "Haystack Work", "haystack body")?;
    let stale_query = run_commands(
        temp_dir.path(),
        &[&["search", "needle", "--type", "work", "-o", "plain"]],
    )?;
    assert!(!stale_query.contains(work_id), "{stale_query}");

    let changed_query = run_commands(
        temp_dir.path(),
        &[&["search", "haystack", "--type", "work", "-o", "plain"]],
    )?;
    assert!(changed_query.contains(work_id), "{changed_query}");

    fs::remove_file(temp_dir.path().join("gov/work/2026-01-01-search-work.toml"))?;
    let deleted_query = run_commands(
        temp_dir.path(),
        &[&["search", "haystack", "--type", "work", "-o", "plain"]],
    )?;
    assert!(!deleted_query.contains(work_id), "{deleted_query}");
    Ok(())
}

#[test]
fn test_search_repairs_manifest_fts_divergence() -> common::TestResult {
    let temp_dir = init_project()?;
    let work_id = "WI-2026-01-01-001";
    let work_path = temp_dir.path().join("gov/work/2026-01-01-search-work.toml");
    let db_path = temp_dir.path().join(".govctl/index.db");
    write_work(temp_dir.path(), work_id, "Needle Work", "needle body")?;

    let initial = run_commands(
        temp_dir.path(),
        &[&["search", "needle", "--type", "work", "-o", "plain"]],
    )?;
    assert!(initial.contains(work_id), "{initial}");

    {
        let connection = Connection::open(&db_path)?;
        connection.execute(
            "DELETE FROM search_fts WHERE kind = 'work' AND id = ?1",
            [work_id],
        )?;
    }
    let repaired = run_commands(
        temp_dir.path(),
        &[&["search", "needle", "--type", "work", "-o", "plain"]],
    )?;
    assert!(repaired.contains(work_id), "{repaired}");

    {
        let connection = Connection::open(&db_path)?;
        connection.execute(
            "DELETE FROM search_manifest WHERE kind = 'work' AND id = ?1",
            [work_id],
        )?;
    }
    fs::remove_file(work_path)?;
    let orphan_removed = run_commands(
        temp_dir.path(),
        &[&["search", "needle", "--type", "work", "-o", "plain"]],
    )?;
    assert!(!orphan_removed.contains(work_id), "{orphan_removed}");
    Ok(())
}

#[test]
fn test_search_rejects_legacy_work_journal() -> common::TestResult {
    let temp_dir = init_project()?;
    write_work_with_journal(temp_dir.path())?;

    let checked = run_commands(temp_dir.path(), &[&["check"]])?;
    assert!(
        checked.contains("Additional properties are not allowed ('journal' was unexpected)"),
        "{checked}"
    );

    let search = run_commands(
        temp_dir.path(),
        &[&[
            "search",
            "journalonlytoken",
            "--type",
            "work",
            "-o",
            "plain",
        ]],
    )?;
    assert!(!search.contains("WI-2026-01-01-002"), "{search}");
    Ok(())
}

#[test]
fn test_search_skips_cataloged_artifact_that_fails_to_load() -> common::TestResult {
    let temp_dir = init_project()?;
    let work_id = "WI-2026-01-01-001";
    write_work(temp_dir.path(), work_id, "Needle Work", "needle body")?;
    write_adr(temp_dir.path())?;

    let initial = run_commands(temp_dir.path(), &[&["search", "cache", "-o", "plain"]])?;
    assert!(initial.contains("ADR-0001"), "{initial}");

    // A file with a `[govctl].id` is cataloged even though it does not load.
    fs::write(
        temp_dir.path().join("gov/adr/ADR-0099-partial.toml"),
        "[govctl]\nid = \"ADR-0099\"\n",
    )?;
    let healthy = run_commands(temp_dir.path(), &[&["search", "needle", "-o", "plain"]])?;
    assert!(healthy.contains(work_id), "{healthy}");
    assert!(healthy.contains("ADR-0099-partial.toml"), "{healthy}");

    // An indexed artifact that stops loading must not keep its stale entry.
    fs::write(
        temp_dir.path().join("gov/adr/ADR-0001-cache-decision.toml"),
        "[govctl]\nid = \"ADR-0001\"\n",
    )?;
    let stale = run_commands(temp_dir.path(), &[&["search", "cache", "-o", "plain"]])?;
    assert!(!stale.contains("ADR-0001\n"), "{stale}");
    assert!(stale.contains("ADR-0001-cache-decision.toml"), "{stale}");
    Ok(())
}

#[test]
fn test_search_rebuilds_unversioned_existing_fts_table() -> common::TestResult {
    let temp_dir = init_project()?;
    let db_dir = temp_dir.path().join(".govctl");
    fs::create_dir_all(&db_dir)?;
    {
        let connection = Connection::open(db_dir.join("index.db"))?;
        connection.execute_batch(
            "
            CREATE TABLE search_meta (
                key TEXT PRIMARY KEY,
                value TEXT NOT NULL
            );
            CREATE VIRTUAL TABLE search_fts USING fts5(
                kind UNINDEXED,
                id UNINDEXED,
                title,
                path UNINDEXED,
                tags UNINDEXED,
                status UNINDEXED,
                body
            );
            ",
        )?;
    }
    write_work(
        temp_dir.path(),
        "WI-2026-01-01-003",
        "Cache Work",
        "cache body",
    )?;

    let search = run_commands(
        temp_dir.path(),
        &[&["search", "caching", "--type", "work", "-o", "plain"]],
    )?;
    assert!(search.contains("WI-2026-01-01-003"), "{search}");
    Ok(())
}

#[test]
fn test_search_reports_per_field_matches_with_index_and_line() -> common::TestResult {
    let temp_dir = init_project()?;
    fs::write(
        temp_dir.path().join("gov/work/2026-01-01-fields-work.toml"),
        r#"[govctl]
id = "WI-2026-01-01-010"
title = "Field Probe"
status = "active"
created = "2026-01-01"
started = "2026-01-01"

[content]
description = "plain description"
notes = ["needle in first note", "line one\nsecond needle line\nline three"]
"#,
    )?;

    let json = run_commands(
        temp_dir.path(),
        &[&["search", "needle", "--type", "work", "-o", "json"]],
    )?;
    let rows = parse_json_rows(&json)?;
    assert_eq!(rows.len(), 2, "{json}");

    for row in &rows {
        assert_eq!(row["kind"], "work", "{row}");
        assert_eq!(row["id"], "WI-2026-01-01-010", "{row}");
        assert!(row["title"].is_string(), "{row}");
        assert!(row["path"].is_string(), "{row}");
        assert!(row["score"].is_number(), "{row}");
        assert!(row["snippet"].is_string(), "{row}");
        assert_eq!(row["field"], "notes", "{row}");
    }

    let first = rows
        .iter()
        .find(|row| row["index"] == 0)
        .ok_or("a row for notes[0]")?;
    assert!(first.get("line").is_none(), "single-line note: {first}");

    let second = rows
        .iter()
        .find(|row| row["index"] == 1)
        .ok_or("a row for notes[1]")?;
    assert_eq!(second["line"], 2, "the needle is on line 2: {second}");
    Ok(())
}

#[test]
fn test_search_exact_id_row_ranks_first_and_plain_deduplicates() -> common::TestResult {
    let temp_dir = init_project()?;
    write_work(
        temp_dir.path(),
        "WI-2026-01-01-020",
        "Identity Probe",
        "probe body",
    )?;

    let json = run_commands(
        temp_dir.path(),
        &[&["search", "WI-2026-01-01-020", "-o", "json"]],
    )?;
    let rows = parse_json_rows(&json)?;
    assert!(!rows.is_empty(), "{json}");
    assert_eq!(rows[0]["id"], "WI-2026-01-01-020", "{json}");
    assert_eq!(rows[0]["field"], "title", "{json}");

    // The same artifact matches in several fields; plain output still
    // emits its ID only once.
    write_work(
        temp_dir.path(),
        "WI-2026-01-01-020",
        "Identity Probe needle",
        "needle body",
    )?;
    let plain = run_commands(temp_dir.path(), &[&["search", "needle", "-o", "plain"]])?;
    let occurrences = plain.matches("WI-2026-01-01-020").count();
    assert_eq!(occurrences, 1, "{plain}");
    Ok(())
}

#[test]
fn test_search_ranks_short_field_matches_ahead_of_long_ones() -> common::TestResult {
    let temp_dir = init_project()?;
    fs::write(
        temp_dir.path().join("gov/work/2026-01-01-short-work.toml"),
        r#"[govctl]
id = "WI-2026-01-01-030"
title = "Short"
status = "active"
created = "2026-01-01"
started = "2026-01-01"

[content]
description = "x"
notes = ["needle"]
"#,
    )?;
    let padding = "filler ".repeat(200);
    fs::write(
        temp_dir.path().join("gov/work/2026-01-01-long-work.toml"),
        format!(
            r#"[govctl]
id = "WI-2026-01-01-031"
title = "Long"
status = "active"
created = "2026-01-01"
started = "2026-01-01"

[content]
description = "x"
notes = ["needle {padding}"]
"#
        ),
    )?;

    let json = run_commands(
        temp_dir.path(),
        &[&["search", "needle", "--type", "work", "-o", "json"]],
    )?;
    let rows = parse_json_rows(&json)?;
    let positions = rows
        .iter()
        .filter(|row| row["field"] == "notes")
        .map(|row| row["id"].as_str().unwrap_or_default().to_string())
        .collect::<Vec<_>>();
    assert_eq!(
        positions.first().map(String::as_str),
        Some("WI-2026-01-01-030"),
        "length normalization ranks the short field first: {json}"
    );
    Ok(())
}

#[test]
fn test_search_multi_term_matches_across_fields_of_one_artifact() -> common::TestResult {
    let temp_dir = init_project()?;
    fs::write(
        temp_dir.path().join("gov/work/2026-01-01-cross-work.toml"),
        r#"[govctl]
id = "WI-2026-01-01-040"
title = "orchid title"
status = "active"
created = "2026-01-01"
started = "2026-01-01"

[content]
description = "marigold body"
"#,
    )?;

    // Each term occurs in a different field; the artifact still matches,
    // with one row per matching field.
    let json = run_commands(
        temp_dir.path(),
        &[&["search", "orchid", "marigold", "-o", "json"]],
    )?;
    let rows = parse_json_rows(&json)?;
    let fields = rows
        .iter()
        .filter(|row| row["id"] == "WI-2026-01-01-040")
        .map(|row| row["field"].as_str().unwrap_or_default().to_string())
        .collect::<Vec<_>>();
    assert!(fields.contains(&"title".to_string()), "{json}");
    assert!(fields.contains(&"description".to_string()), "{json}");

    // A term absent from the artifact excludes it entirely.
    let missing = run_commands(
        temp_dir.path(),
        &[&["search", "orchid", "xyzzy", "-o", "plain"]],
    )?;
    assert!(!missing.contains("WI-2026-01-01-040"), "{missing}");
    Ok(())
}

#[test]
fn test_search_line_follows_engine_matching() -> common::TestResult {
    let temp_dir = init_project()?;
    fs::write(
        temp_dir.path().join("gov/work/2026-01-01-lines-work.toml"),
        r#"[govctl]
id = "WI-2026-01-01-050"
title = "Lines"
status = "active"
created = "2026-01-01"
started = "2026-01-01"

[content]
description = "x"
notes = ["skies above\nthe sky below", "un café noir\nsecond line"]
"#,
    )?;
    // Original Porter stems "skies" to "ski", so query "sky" matches only
    // line 2. A scan with different stemming rules would report line 1.
    let json = run_commands(
        temp_dir.path(),
        &[&["search", "sky", "--type", "work", "-o", "json"]],
    )?;
    let rows = parse_json_rows(&json)?;
    let note_row = rows
        .iter()
        .find(|row| row["field"] == "notes" && row["index"] == 0)
        .ok_or("a row for notes[0]")?;
    assert_eq!(note_row["line"], 2, "{json}");

    // unicode61 folds diacritics, so query "cafe" matches "café" on line 1.
    let json = run_commands(
        temp_dir.path(),
        &[&["search", "cafe", "--type", "work", "-o", "json"]],
    )?;
    let rows = parse_json_rows(&json)?;
    let note_row = rows
        .iter()
        .find(|row| row["field"] == "notes" && row["index"] == 1)
        .ok_or("a row for notes[1]")?;
    assert_eq!(note_row["line"], 1, "{json}");
    Ok(())
}

#[test]
fn test_search_nested_content_is_attributed_to_edit_paths() -> common::TestResult {
    let temp_dir = init_project()?;
    fs::write(
        temp_dir.path().join("gov/adr/ADR-0001-nested.toml"),
        r#"[govctl]
id = "ADR-0001"
title = "Nested"
status = "accepted"
date = "2026-01-01"

[content]
context = "c"
decision = "d"
consequences = "k"

[[content.alternatives]]
text = "orchid alternative text"
status = "rejected"
pros = ["marigold pro"]
"#,
    )?;
    let rfc_dir = temp_dir.path().join("gov/rfc/RFC-0001");
    fs::create_dir_all(rfc_dir.join("clauses"))?;
    fs::write(
        rfc_dir.join("rfc.toml"),
        r#"[govctl]
id = "RFC-0001"
title = "Chained"
version = "0.2.0"
status = "draft"
phase = "spec"
owners = ["@test-user"]
created = "2026-01-01"

[[sections]]
title = "S"
clauses = []

[[changelog]]
version = "0.2.0"
date = "2026-01-02"
notes = "current entry"

[[changelog]]
version = "0.1.0"
date = "2026-01-01"
added = ["daffodil addition"]
"#,
    )?;

    let json = run_commands(
        temp_dir.path(),
        &[&["search", "orchid", "--type", "adr", "-o", "json"]],
    )?;
    let rows = parse_json_rows(&json)?;
    let text_row = rows
        .iter()
        .find(|row| row["id"] == "ADR-0001")
        .ok_or("an ADR row")?;
    assert_eq!(text_row["field"], "alternatives[0].text", "{json}");
    assert!(text_row.get("index").is_none(), "{json}");

    let json = run_commands(
        temp_dir.path(),
        &[&["search", "marigold", "--type", "adr", "-o", "json"]],
    )?;
    let rows = parse_json_rows(&json)?;
    let pro_row = rows
        .iter()
        .find(|row| row["id"] == "ADR-0001")
        .ok_or("an ADR row")?;
    assert_eq!(pro_row["field"], "alternatives[0].pros", "{json}");
    assert_eq!(pro_row["index"], 0, "{json}");

    // A changelog entry member is attributed to its nested edit path, and
    // `get` resolves the same locator.
    let json = run_commands(
        temp_dir.path(),
        &[&["search", "daffodil", "--type", "rfc", "-o", "json"]],
    )?;
    let rows = parse_json_rows(&json)?;
    let entry_row = rows
        .iter()
        .find(|row| row["id"] == "RFC-0001")
        .ok_or("an RFC row")?;
    assert_eq!(entry_row["field"], "changelog[1].added", "{json}");
    assert_eq!(entry_row["index"], 0, "{json}");

    let gotten = run_commands(
        temp_dir.path(),
        &[&["rfc", "get", "RFC-0001", "changelog[1].added[0]"]],
    )?;
    assert!(gotten.contains("daffodil addition"), "{gotten}");

    // Indexed changelog entries are read-only; writes still target the
    // current entry only.
    let rejected = run_commands(
        temp_dir.path(),
        &[&[
            "rfc",
            "edit",
            "RFC-0001",
            "changelog[1].added",
            "--add",
            "x",
        ]],
    )?;
    assert!(rejected.contains("read-only"), "{rejected}");
    Ok(())
}
