use super::write_new_artifact_toml_exclusive;
use crate::config::Config;
use crate::diagnostic::{Diagnostic, DiagnosticCode, DiagnosticResult, Diagnostics};
use crate::model::{AdrContent, AdrMeta, AdrSpec, AdrStatus};
use crate::schema::ArtifactSchema;
use crate::ui;
use crate::write::{WriteOp, create_dir_all, today};
pub(super) fn create(
    config: &Config,
    title: &str,
    tags: &[String],
    op: WriteOp,
) -> DiagnosticResult<Diagnostics> {
    crate::cmd::tag::validate_new_tags(config, crate::model::ArtifactKind::Adr, tags)?;
    let adr_dir = config.adr_dir();
    let display_adr_dir = config.display_path(&adr_dir);
    create_dir_all(&adr_dir, op, Some(&display_adr_dir))?;

    // [[RFC-0010:C-ID-RESERVATION]]: reserve the generated ID in the shared
    // registry and allocate from the union of the local tree, live
    // reservations, and shared history. Degrades to local-only with a
    // warning when the registry is unavailable.
    let mut reservation = crate::registry::ReservationSession::begin(config, op.is_preview());

    let adr_id = allocate_id(config, &mut reservation)?;
    // [[RFC-0002:C-ARTIFACT-FILE]]: the file name is the ID. The title is not part of it.
    let adr_path = adr_dir.join(format!("{adr_id}.toml"));

    let mut govctl = AdrMeta::new(adr_id.clone(), title, AdrStatus::Proposed, today());
    govctl.tags = tags.to_vec();
    let spec = AdrSpec {
        govctl,
        content: AdrContent {
            context: "Describe the context and problem statement.\nWhat is the issue that we're seeing that is motivating this decision?".to_string(),
            decision: "Describe the decision that was made.\nWhat is the change that we're proposing and/or doing?".to_string(),
            consequences: "Describe the resulting context after applying the decision.\nWhat becomes easier or more difficult to do because of this change?".to_string(),
            alternatives: vec![],
        },
    };

    write_new_artifact_toml_exclusive(
        config,
        &adr_path,
        &spec,
        ArtifactSchema::Adr,
        DiagnosticCode::E0301AdrSchemaInvalid,
        "ADR",
        op,
    )?;
    reservation.record(&adr_id, &adr_path);

    if !op.is_preview() {
        ui::created("ADR", &config.display_path(&adr_path));
    }

    Ok(reservation.into_warnings())
}

fn adr_number_in_file_name(name: &str) -> Option<u32> {
    let rest = name.strip_prefix("ADR-")?;
    let digits: String = rest.chars().take_while(char::is_ascii_digit).collect();
    if digits.is_empty() {
        return None;
    }
    digits.parse().ok()
}

/// The next ADR ID, as `new` allocates it. [[RFC-0010:C-ID-RESERVATION]]
pub(crate) fn allocate_id(
    config: &Config,
    reservation: &mut crate::registry::ReservationSession,
) -> DiagnosticResult<String> {
    let adr_dir = config.adr_dir();
    let mut max_num = 0u32;
    {
        for path in crate::staging::read_dir_paths_lossy(&adr_dir) {
            let Some(name) = path.file_name() else {
                continue;
            };
            let name_str = name.to_string_lossy();
            if let Some(num) = adr_number_in_file_name(&name_str) {
                max_num = max_num.max(num);
            }
        }
    }
    let max_num = reservation.max_witnessed("ADR-", max_num);

    if max_num >= 9999 {
        return Err(Diagnostic::new(
            DiagnosticCode::E0301AdrSchemaInvalid,
            "ADR ID namespace exhausted at ADR-9999",
            adr_dir.display().to_string(),
        ));
    }
    let next_num = max_num + 1;
    let adr_id = format!("ADR-{next_num:04}");
    Ok(adr_id)
}
