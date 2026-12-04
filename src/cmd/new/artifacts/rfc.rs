use super::write_new_artifact_toml;
use crate::config::Config;
use crate::diagnostic::{Diagnostic, DiagnosticCode, DiagnosticResult, Diagnostics};
use crate::model::{ChangelogEntry, RfcPhase, RfcSpec, RfcStatus, RfcWire, SectionSpec};
use crate::schema::ArtifactSchema;
use crate::ui;
use crate::write::{WriteOp, create_dir_all, today};

pub(super) fn create(
    config: &Config,
    title: &str,
    manual_id: Option<&str>,
    tags: &[String],
    op: WriteOp,
) -> DiagnosticResult<Diagnostics> {
    crate::cmd::tag::validate_new_tags(config, crate::model::ArtifactKind::Rfc, tags)?;
    let rfcs_dir = config.rfc_dir();

    // [[RFC-0010:C-ID-RESERVATION]]: reserve the generated ID in the shared
    // registry and allocate from the union of the local tree, live
    // reservations, and shared history. Degrades to local-only with a
    // warning when the registry is unavailable.
    let mut reservation = crate::registry::ReservationSession::begin(config, op.is_preview());

    let rfc_id = match manual_id {
        Some(id) => {
            if !crate::load::valid_rfc_id(id) {
                return Err(Diagnostic::new(
                    DiagnosticCode::E0110RfcInvalidId,
                    format!("Invalid RFC ID: {id} (expected RFC-NNNN)"),
                    id,
                ));
            }
            if crate::staging::exists(&rfcs_dir.join(id)) {
                return Err(Diagnostic::new(
                    DiagnosticCode::E0109RfcAlreadyExists,
                    format!("RFC already exists: {id}"),
                    id,
                ));
            }
            id.to_string()
        }
        None => allocate_id(config, &mut reservation)?,
    };

    let rfc_dir = config.rfc_artifact_dir(&rfc_id);
    let clauses_dir = config.clause_dir(&rfc_id);

    if crate::staging::exists(&rfc_dir) {
        return Err(Diagnostic::new(
            DiagnosticCode::E0109RfcAlreadyExists,
            format!("RFC already exists: {}", rfc_dir.display()),
            rfc_dir.display().to_string(),
        ));
    }

    let display_clauses_dir = config.display_path(&clauses_dir);
    create_dir_all(&clauses_dir, op, Some(&display_clauses_dir))?;

    let rfc = RfcSpec {
        rfc_id: rfc_id.to_string(),
        title: title.to_string(),
        version: "0.1.0".to_string(),
        status: RfcStatus::Draft,
        phase: RfcPhase::Spec,
        owners: vec![config.project.default_owner.clone()],
        created: today(),
        updated: None,
        supersedes: None,
        refs: vec![],
        tags: tags.to_vec(),
        links: Vec::new(),
        sections: vec![
            SectionSpec {
                title: "Summary".to_string(),
                clauses: vec![],
            },
            SectionSpec {
                title: "Specification".to_string(),
                clauses: vec![],
            },
        ],
        changelog: vec![ChangelogEntry {
            version: "0.1.0".to_string(),
            date: today(),
            notes: Some("Initial draft".to_string()),
            added: vec![],
            changed: vec![],
            deprecated: vec![],
            removed: vec![],
            fixed: vec![],
            security: vec![],
        }],
        signature: None, // Sealed when the RFC first advances from spec to impl.
    };

    let rfc_toml = config.rfc_source_path(&rfc_id, "toml");
    let wire: RfcWire = rfc.into();
    write_new_artifact_toml(
        config,
        &rfc_toml,
        &wire,
        ArtifactSchema::Rfc,
        DiagnosticCode::E0101RfcSchemaInvalid,
        "RFC",
        op,
    )?;
    reservation.record(&rfc_id, &rfc_toml);

    if !op.is_preview() {
        ui::created("RFC", &config.display_path(&rfc_toml));
        ui::sub_info(format!(
            "Clauses dir: {}",
            config.display_path(&clauses_dir).display()
        ));
    }

    Ok(reservation.into_warnings())
}

/// The next RFC ID, as `new` allocates it. [[RFC-0010:C-ID-RESERVATION]]
pub(crate) fn allocate_id(
    config: &Config,
    reservation: &mut crate::registry::ReservationSession,
) -> DiagnosticResult<String> {
    let rfcs_dir = config.rfc_dir();
    let local_max = crate::staging::read_dir_paths_lossy(&rfcs_dir)
        .into_iter()
        .filter_map(|path| {
            let name_str = path.file_name()?.to_string_lossy().into_owned();
            crate::load::valid_rfc_id(&name_str)
                .then(|| name_str.strip_prefix("RFC-")?.parse::<u32>().ok())
                .flatten()
        })
        .max()
        .unwrap_or(0);
    let max_num = reservation.max_witnessed("RFC-", local_max);

    if max_num == 9999 {
        return Err(Diagnostic::new(
            DiagnosticCode::E0110RfcInvalidId,
            "RFC ID namespace exhausted at RFC-9999",
            rfcs_dir.display().to_string(),
        ));
    }
    Ok(format!("RFC-{:04}", max_num + 1))
}
