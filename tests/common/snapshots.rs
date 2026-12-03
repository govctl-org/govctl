use std::path::{Path, PathBuf};

pub fn snapshot_path() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/snapshots")
}

pub fn current_test_snapshot_name(prefix: &str, function_name: &str) -> String {
    let test_name = function_name.rsplit("::").next().unwrap_or(function_name);
    let snapshot_case = test_name.strip_prefix("test_").unwrap_or(test_name);
    format!("{prefix}__{snapshot_case}")
}

pub fn named_snapshot_name(prefix: &str, name: &str) -> String {
    format!("{prefix}__{name}")
}

/// Normalize output for stable snapshots:
/// - Replace temp directory paths with `<TEMPDIR>`
/// - Replace today's date with `<DATE>`
/// - Replace work item IDs (WI-YYYY-MM-DD-NNN) with WI-<DATE>-NNN
/// - Replace ADR IDs with date component normalized
pub fn normalize_output(output: &str, dir: &Path, date: &str) -> Result<String, regex::Error> {
    let canonical = dir.canonicalize().unwrap_or_else(|_| dir.to_path_buf());
    let canonical_str = canonical.display().to_string();
    let dir_str = dir.display().to_string();
    let mut normalized = output.to_string();
    // On Windows the temp dir can appear with or without the `\\?\` prefix
    // and with either separator; replace every form.
    for base in [&canonical_str, &dir_str] {
        let plain = base.strip_prefix(r"\\?\").unwrap_or(base);
        for form in [
            base.to_string(),
            plain.to_string(),
            plain.replace('\\', "/"),
        ] {
            normalized = normalized.replace(&form, "<TEMPDIR>");
        }
    }
    normalized = normalized.replace("govctl.exe", "govctl");
    normalized = normalized.replace(date, "<DATE>");

    // Replace work item IDs
    let wi_pattern = regex::Regex::new(r"WI-\d{4}-\d{2}-\d{2}-(\d{3})")?;
    normalized = wi_pattern
        .replace_all(&normalized, "WI-<DATE>-$1")
        .to_string();

    // Replace ADR filenames. Slug names keep the title; ID names stay ID-only.
    let adr_slug_pattern = regex::Regex::new(r"ADR-(\d{4})-")?;
    normalized = adr_slug_pattern
        .replace_all(&normalized, "ADR-XXXX-")
        .to_string();
    let adr_id_file_pattern = regex::Regex::new(r"ADR-(\d{4})\.toml")?;
    normalized = adr_id_file_pattern
        .replace_all(&normalized, "ADR-XXXX.toml")
        .to_string();

    // Replace signature hashes (date-dependent due to embedded dates in specs)
    let sig_pattern = regex::Regex::new(r"sha256:[0-9a-f]{64}")?;
    normalized = sig_pattern
        .replace_all(&normalized, "sha256:<HASH>")
        .to_string();

    // Replace govctl version in JSON contexts to avoid snapshot churn on version bumps.
    // Only replace inside double quotes to avoid corrupting semver strings in CHANGELOG fixtures.
    let version = env!("CARGO_PKG_VERSION");
    normalized = normalized.replace(&format!("\"{version}\""), "\"<VERSION>\"");

    Ok(normalized)
}
