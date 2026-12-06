//! `<resource> rename <id> [<new-id>]`: give an artifact a new ID and rewrite
//! every reference to it. [[RFC-0002:C-CRUD-VERBS]] [[ADR-0082]]
//!
//! References are rewritten as ID tokens in every governed file and in the
//! project configuration, the artifact's storage moves to the new ID, and
//! sealed RFC signatures that were valid before stay valid. Everything is
//! written all or nothing.

use crate::config::Config;
use crate::diagnostic::{Diagnostic, DiagnosticCode, DiagnosticResult, Diagnostics};
use crate::model::ArtifactKind;
use crate::write::WriteOp;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

fn error(code: DiagnosticCode, message: impl Into<String>, id: &str) -> Diagnostic {
    Diagnostic::new(code, message, id)
}

/// The ID pattern of each renamable kind, derived from `artifact_kind` SSOT.
fn id_pattern(kind: ArtifactKind) -> Option<String> {
    use crate::model::artifact_kind::{ADR_ID, CONFORMANCE_ID, GUARD_ID, RFC_ID, WORK_ID};
    let core = match kind {
        ArtifactKind::Rfc => RFC_ID,
        ArtifactKind::Adr => ADR_ID,
        ArtifactKind::Work => WORK_ID,
        ArtifactKind::Guard => GUARD_ID,
        ArtifactKind::Conformance => CONFORMANCE_ID,
        ArtifactKind::Clause => return None,
    };
    Some(format!("^{core}$"))
}

/// The artifact's storage: an RFC directory, or one file.
fn storage(config: &Config, kind: ArtifactKind, id: &str) -> PathBuf {
    match kind {
        ArtifactKind::Rfc => config.rfc_artifact_dir(id),
        _ => config.artifact_dir(kind).join(format!("{id}.toml")),
    }
}

struct RenameTarget {
    new_id: String,
    old_storage: PathBuf,
    new_storage: PathBuf,
    reservation: crate::registry::ReservationSession,
}

fn resolve_rename_target(
    config: &Config,
    kind: ArtifactKind,
    id: &str,
    new_id: Option<&str>,
    op: WriteOp,
) -> DiagnosticResult<RenameTarget> {
    let Some(pattern) = id_pattern(kind) else {
        return Err(error(
            DiagnosticCode::E1604RenameNotSupported,
            "Clauses cannot be renamed; replace a Clause through its lifecycle (supersede)",
            id,
        ));
    };
    let pattern = regex::Regex::new(&pattern)
        .map_err(|err| error(DiagnosticCode::E0903UnexpectedError, err.to_string(), id))?;
    if !pattern.is_match(id) {
        return Err(error(
            DiagnosticCode::E1601RenameSourceNotFound,
            format!("{id} is not a valid {} ID", kind.as_str()),
            id,
        ));
    }
    let old_storage = storage(config, kind, id);
    if !old_storage.exists() {
        return Err(error(
            DiagnosticCode::E1601RenameSourceNotFound,
            format!("No {} with ID {id}", kind.as_str()),
            id,
        ));
    }

    // A preview still sees live reservations, without recording any.
    let mut reservation = if op.is_preview() {
        crate::registry::ReservationSession::begin_readonly(config)
    } else {
        crate::registry::ReservationSession::begin(config, false)
    };
    let new_id = match new_id {
        Some(new_id) => {
            if !pattern.is_match(new_id) {
                return Err(error(
                    DiagnosticCode::E1602RenameIdInvalid,
                    format!("{new_id} is not a valid {} ID", kind.as_str()),
                    new_id,
                ));
            }
            new_id.to_string()
        }
        None => match kind {
            ArtifactKind::Rfc => {
                crate::cmd::new::artifacts::rfc::allocate_id(config, &mut reservation)?
            }
            ArtifactKind::Adr => {
                crate::cmd::new::artifacts::adr::allocate_id(config, &mut reservation)?
            }
            ArtifactKind::Work => crate::cmd::new::artifacts::work::allocate_id(
                config,
                &mut reservation,
                &config.work_dir(),
                &crate::write::today(),
            )?,
            _ => {
                return Err(error(
                    DiagnosticCode::E1604RenameNotSupported,
                    format!(
                        "{} IDs are chosen, not allocated; give the new ID",
                        kind.as_str()
                    ),
                    id,
                ));
            }
        },
    };
    if new_id == id {
        return Err(error(
            DiagnosticCode::E1602RenameIdInvalid,
            "The new ID is the current ID",
            id,
        ));
    }
    let new_storage = storage(config, kind, &new_id);
    let reserved = reservation.is_reserved(&new_id).map_err(|reason| {
        error(
            DiagnosticCode::E1603RenameIdTaken,
            format!("Cannot tell whether {new_id} is reserved ({reason}); not renaming"),
            &new_id,
        )
    })?;
    if new_storage.exists() || reserved {
        return Err(error(
            DiagnosticCode::E1603RenameIdTaken,
            format!("{new_id} is already taken"),
            &new_id,
        ));
    }
    Ok(RenameTarget {
        new_id,
        old_storage,
        new_storage,
        reservation,
    })
}

fn plan_rename_writes(
    config: &Config,
    id: &str,
    new_id: &str,
    old_storage: &Path,
    new_storage: &Path,
) -> DiagnosticResult<(BTreeMap<PathBuf, String>, Vec<PathBuf>)> {
    let mut writes: BTreeMap<PathBuf, String> = BTreeMap::new();
    let mut removals: Vec<PathBuf> = Vec::new();
    for path in governed_files(config)? {
        let text = std::fs::read_to_string(&path).map_err(|err| {
            Diagnostic::io_error("read governed file", err, path.display().to_string())
        })?;
        let rewritten = replace_id(&text, id, new_id);
        let target = relocate(&path, old_storage, new_storage);
        if target != path {
            removals.push(path);
            writes.insert(target, rewritten);
        } else if rewritten != text {
            writes.insert(path, rewritten);
        }
    }
    Ok((writes, removals))
}

pub fn rename(
    config: &Config,
    kind: ArtifactKind,
    id: &str,
    new_id: Option<&str>,
    op: WriteOp,
) -> DiagnosticResult<Diagnostics> {
    let RenameTarget {
        new_id,
        old_storage,
        new_storage,
        mut reservation,
    } = resolve_rename_target(config, kind, id, new_id, op)?;

    let index = crate::load::load_project(config).map_err(|mut diagnostics| {
        diagnostics.pop().unwrap_or_else(|| {
            error(
                DiagnosticCode::E0903UnexpectedError,
                "The project does not load",
                id,
            )
        })
    })?;
    // RFCs whose sealed signature is valid now must stay valid after renaming.
    let sealed: Vec<String> = index
        .rfcs
        .iter()
        .filter(|rfc| rfc.rfc.signature.is_some() && !crate::signature::is_rfc_amended(rfc))
        .map(|rfc| rfc.rfc.rfc_id.clone())
        .collect();
    refuse_immutable_references(config, &index, id)?;

    // Plan: rewritten content per final path, and paths that go away.
    let (writes, removals) = plan_rename_writes(config, id, &new_id, &old_storage, &new_storage)?;

    let changed: BTreeSet<String> = writes
        .keys()
        .filter_map(|path| path.strip_prefix(&config.gov_root).ok())
        .map(|path| path.display().to_string())
        .collect();
    let verb = if op.is_preview() {
        "Would rename"
    } else {
        "Renamed"
    };
    println!(
        "{verb} {id} to {new_id}; {} file(s) changed:",
        changed.len()
    );
    for path in &changed {
        println!("  {path}");
    }
    report_source_references(config, &index, id);
    if op.is_preview() {
        return Ok(reservation.into_warnings());
    }

    let mut targets: Vec<PathBuf> = writes
        .keys()
        .cloned()
        .chain(removals.iter().cloned())
        .collect();
    for rfc in &sealed {
        let rfc = if rfc == id {
            new_id.as_str()
        } else {
            rfc.as_str()
        };
        targets.push(config.rfc_artifact_dir(rfc).join("rfc.toml"));
    }
    targets.sort();
    targets.dedup();
    let target_refs: Vec<&Path> = targets.iter().map(PathBuf::as_path).collect();
    // Directories this rename creates, removed again if it fails, so a retry
    // does not find the new ID "taken" by an empty directory.
    let mut new_dirs: Vec<PathBuf> = Vec::new();
    for path in writes.keys() {
        let mut dir = path.parent();
        while let Some(current) = dir {
            if current.exists() || new_dirs.iter().any(|known| known == current) {
                break;
            }
            new_dirs.push(current.to_path_buf());
            dir = current.parent();
        }
    }
    new_dirs.sort_by_key(|dir| std::cmp::Reverse(dir.components().count()));
    let result = crate::write::with_file_transaction(&target_refs, WriteOp::Execute, || {
        for (path, content) in &writes {
            if let Some(parent) = path.parent() {
                std::fs::create_dir_all(parent).map_err(|err| {
                    Diagnostic::io_error("create directory", err, parent.display().to_string())
                })?;
            }
            crate::write::write_file(path, content, WriteOp::Execute, None)?;
        }
        for path in &removals {
            crate::write::delete_file(path, WriteOp::Execute, None)?;
        }
        reseal(config, &sealed, id, &new_id)
    });
    if let Err(err) = result {
        for dir in &new_dirs {
            let _ = std::fs::remove_dir(dir);
        }
        return Err(err);
    }
    if kind == ArtifactKind::Rfc {
        remove_empty_dirs(&old_storage);
    }
    if matches!(
        kind,
        ArtifactKind::Rfc | ArtifactKind::Adr | ArtifactKind::Work
    ) {
        let anchor = if kind == ArtifactKind::Rfc {
            new_storage.join("rfc.toml")
        } else {
            new_storage.clone()
        };
        reservation.record(&new_id, &anchor);
    }
    Ok(reservation.into_warnings())
}

/// Every governed TOML file: artifacts, configuration, and release records.
fn governed_files(config: &Config) -> DiagnosticResult<Vec<PathBuf>> {
    fn walk(dir: &Path, out: &mut Vec<PathBuf>) -> std::io::Result<()> {
        if !dir.exists() {
            return Ok(());
        }
        for entry in std::fs::read_dir(dir)? {
            let entry = entry?;
            let path = entry.path();
            // A symlinked directory is not followed, so nothing is visited twice.
            if entry.file_type()?.is_dir() {
                walk(&path, out)?;
            } else if crate::model::artifact_kind::is_artifact_file(&path) {
                out.push(path);
            }
        }
        Ok(())
    }
    let mut files = Vec::new();
    for kind in [
        ArtifactKind::Rfc,
        ArtifactKind::Adr,
        ArtifactKind::Work,
        ArtifactKind::Guard,
        ArtifactKind::Conformance,
    ] {
        let dir = if kind == ArtifactKind::Rfc {
            config.rfc_dir()
        } else {
            config.artifact_dir(kind)
        };
        walk(&dir, &mut files).map_err(|err| {
            Diagnostic::io_error("list governed files", err, dir.display().to_string())
        })?;
    }
    for extra in [config.config_path(), config.releases_path()] {
        if extra.exists() {
            files.push(extra);
        }
    }
    files.sort();
    files.dedup();
    Ok(files)
}

/// The path a file has after the artifact's storage moves.
fn relocate(path: &Path, old: &Path, new: &Path) -> PathBuf {
    if path == old {
        return new.to_path_buf();
    }
    match path.strip_prefix(old) {
        Ok(relative) if old.is_dir() => new.join(relative),
        _ => path.to_path_buf(),
    }
}

fn is_id_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '-' || c == '_'
}

/// Replace every whole-token occurrence of `old` with `new`. A token is not
/// part of a longer ID: neither neighbor is a letter, digit, `-`, or `_`.
pub(crate) fn replace_id(text: &str, old: &str, new: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(found) = rest.find(old) {
        let before = rest[..found].chars().last().or_else(|| out.chars().last());
        let after = rest[found + old.len()..].chars().next();
        out.push_str(&rest[..found]);
        if before.is_some_and(is_id_char) || after.is_some_and(is_id_char) {
            out.push_str(old);
        } else {
            out.push_str(new);
        }
        rest = &rest[found + old.len()..];
    }
    out.push_str(rest);
    out
}

fn mentions(text: &str, id: &str) -> bool {
    let mut offset = 0;
    while let Some(found) = text[offset..].find(id) {
        let start = offset + found;
        let end = start + id.len();
        let before = text[..start].chars().last();
        let after = text[end..].chars().next();
        if !before.is_some_and(is_id_char) && !after.is_some_and(is_id_char) {
            return true;
        }
        offset = end;
    }
    false
}

/// [[RFC-0002:C-CRUD-VERBS]]: a reference in text that cannot be edited
/// (release records and released RFC changelog entries) refuses the rename.
fn refuse_immutable_references(
    config: &Config,
    index: &crate::model::ProjectIndex,
    id: &str,
) -> DiagnosticResult<()> {
    let releases = config.releases_path();
    if let Ok(text) = std::fs::read_to_string(&releases)
        && mentions(&text, id)
    {
        return Err(error(
            DiagnosticCode::E1605RenameImmutableReference,
            format!(
                "{id} appears in release records, which cannot be edited; it cannot be renamed"
            ),
            id,
        ));
    }
    for rfc in &index.rfcs {
        // The current entry is the one for the RFC's version; every other
        // entry is released history.
        for entry in rfc
            .rfc
            .changelog
            .iter()
            .filter(|entry| entry.version != rfc.rfc.version)
        {
            let text = toml::to_string(entry).unwrap_or_default();
            if mentions(&text, id) {
                return Err(error(
                    DiagnosticCode::E1605RenameImmutableReference,
                    format!(
                        "{id} appears in released changelog entry {} of {}, which cannot be edited; it cannot be renamed",
                        entry.version, rfc.rfc.rfc_id
                    ),
                    id,
                ));
            }
        }
    }
    Ok(())
}

/// Store a fresh content signature for every RFC that was sealed and valid
/// before the rename, so the rename is not mistaken for an amendment.
fn reseal(config: &Config, sealed: &[String], old: &str, new: &str) -> DiagnosticResult<()> {
    if sealed.is_empty() {
        return Ok(());
    }
    let index = crate::load::load_project(config).map_err(|mut diagnostics| {
        diagnostics.pop().unwrap_or_else(|| {
            error(
                DiagnosticCode::E0903UnexpectedError,
                "The renamed project does not load",
                new,
            )
        })
    })?;
    for rfc_id in sealed {
        let rfc_id = if rfc_id == old { new } else { rfc_id.as_str() };
        let Some(rfc) = index.rfcs.iter().find(|rfc| rfc.rfc.rfc_id == rfc_id) else {
            continue;
        };
        let Some(stored) = rfc.rfc.signature.as_deref() else {
            continue;
        };
        let fresh = crate::signature::compute_rfc_content_signature(rfc)?;
        if fresh == stored {
            continue;
        }
        let path = config.rfc_artifact_dir(rfc_id).join("rfc.toml");
        let text = std::fs::read_to_string(&path)
            .map_err(|err| Diagnostic::io_error("read RFC", err, path.display().to_string()))?;
        let updated = update_rfc_signature_toml(&text, &fresh, rfc_id)?;
        crate::write::write_file(&path, &updated, WriteOp::Execute, None)?;
    }
    Ok(())
}

fn update_rfc_signature_toml(text: &str, fresh: &str, rfc_id: &str) -> DiagnosticResult<String> {
    let mut doc = text.parse::<toml_edit::DocumentMut>().map_err(|err| {
        error(
            DiagnosticCode::E0101RfcSchemaInvalid,
            format!("Failed to parse RFC TOML while resealing: {err}"),
            rfc_id,
        )
    })?;
    let govctl = doc
        .get_mut("govctl")
        .and_then(toml_edit::Item::as_table_like_mut)
        .ok_or_else(|| {
            error(
                DiagnosticCode::E0101RfcSchemaInvalid,
                "RFC TOML is missing [govctl] table while resealing",
                rfc_id,
            )
        })?;
    govctl.insert("signature", toml_edit::value(fresh));
    Ok(doc.to_string())
}

/// Source references are not rewritten; list each one, whether or not
/// `check` scans sources, and say when the scan itself was incomplete.
fn report_source_references(config: &Config, index: &crate::model::ProjectIndex, id: &str) {
    let mut scan_config = config.clone();
    scan_config.source_scan.enabled = true;
    let scan = crate::scan::scan_source_refs(&scan_config, index);
    let prefix = format!("{id}:");
    for (path, line, target) in scan.locations {
        if target == id || target.starts_with(&prefix) {
            eprintln!("source reference not rewritten: {path}:{line} [[{target}]]");
        }
    }
    for diagnostic in scan
        .diagnostics
        .iter()
        .filter(|d| d.code.code().starts_with("E05") || d.code.code().starts_with("E09"))
    {
        eprintln!(
            "source reference report may be incomplete: {}",
            diagnostic.message
        );
    }
}

fn remove_empty_dirs(dir: &Path) {
    let _ = std::fs::remove_dir(dir.join("clauses"));
    let _ = std::fs::remove_dir(dir);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn storage_moves_files_and_rfc_directories() -> Result<(), Box<dyn std::error::Error>> {
        let dir = tempfile::tempdir()?;
        let old = dir.path().join("RFC-0001");
        std::fs::create_dir_all(old.join("clauses"))?;
        let new = dir.path().join("RFC-0002");
        assert_eq!(
            relocate(&old.join("clauses/C-A.toml"), &old, &new),
            new.join("clauses/C-A.toml")
        );
        assert_eq!(relocate(&old, &old, &new), new);
        let other = dir.path().join("RFC-0003/rfc.toml");
        assert_eq!(relocate(&other, &old, &new), other);
        let file = dir.path().join("ADR-0001.toml");
        assert_eq!(
            relocate(&file, &file, &dir.path().join("ADR-0002.toml")),
            dir.path().join("ADR-0002.toml")
        );
        assert!(mentions("see ADR-0001.", "ADR-0001"));
        assert!(!mentions("see ADR-00011.", "ADR-0001"));
        assert_eq!(id_pattern(ArtifactKind::Clause), None);
        let rfc_pattern = id_pattern(ArtifactKind::Rfc).ok_or("rfc pattern")?;
        let rfc_re = regex::Regex::new(&rfc_pattern)?;
        assert!(rfc_re.is_match("RFC-0001"));
        assert!(!rfc_re.is_match("RFC-\u{0660}\u{0661}\u{0662}\u{0663}"));
        assert!(!rfc_re.is_match("RFC-\u{ff10}\u{ff10}\u{ff10}\u{ff11}"));
        Ok(())
    }

    #[test]
    fn ids_are_replaced_only_as_whole_tokens() {
        let old = format!("ADR-{}", "0007");
        let text = format!(
            "{old} and [{}{old}{}] and {old}1 and X{old} and {old}-B and RFC-0001:C-X",
            "[", "]"
        );
        let new = format!("ADR-{}", "0099");
        let out = replace_id(&text, &old, &new);
        assert_eq!(
            out,
            format!(
                "{new} and [{}{new}{}] and {old}1 and X{old} and {old}-B and RFC-0001:C-X",
                "[", "]"
            )
        );
        let rfc = format!("RFC-{}", "0001");
        assert_eq!(
            replace_id(&format!("{rfc}:C-X"), &rfc, "RFC-0042"),
            "RFC-0042:C-X"
        );
    }

    #[test]
    fn reseal_updates_both_standard_and_inline_govctl_tables()
    -> Result<(), Box<dyn std::error::Error>> {
        let standard = "[govctl]\nid = \"RFC-0001\"\nsignature = 'old'\n";
        let updated = update_rfc_signature_toml(standard, "new-sig", "RFC-0001")?;
        assert!(updated.contains("signature = \"new-sig\""), "{updated}");

        let inline = "govctl = { id = \"RFC-0001\", signature = \"old\" }\n";
        let updated_inline = update_rfc_signature_toml(inline, "new-sig", "RFC-0001")?;
        assert!(
            updated_inline.contains("govctl = {")
                && updated_inline.contains("signature = \"new-sig\""),
            "{updated_inline}"
        );

        assert!(update_rfc_signature_toml("not = [valid", "new-sig", "RFC-0001").is_err());
        assert!(update_rfc_signature_toml("other = 1\n", "new-sig", "RFC-0001").is_err());
        Ok(())
    }
}
