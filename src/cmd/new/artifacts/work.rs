use super::write_new_artifact_toml_exclusive;
use crate::config::{Config, IdStrategy};
use crate::diagnostic::{Diagnostic, DiagnosticCode, DiagnosticResult, Diagnostics};
use crate::model::{
    WorkItemContent, WorkItemMeta, WorkItemSpec, WorkItemStatus, WorkItemVerification,
};
use crate::schema::ArtifactSchema;
use crate::ui;
use crate::write::{WriteOp, create_dir_all, today};
use std::path::Path;

pub(super) fn create(
    config: &Config,
    title: &str,
    active: bool,
    tags: &[String],
    op: WriteOp,
) -> DiagnosticResult<Diagnostics> {
    crate::cmd::tag::validate_new_tags(config, crate::model::ArtifactKind::Work, tags)?;
    let work_dir = config.work_dir();
    let display_work_dir = config.display_path(&work_dir);
    create_dir_all(&work_dir, op, Some(&display_work_dir))?;

    let date = today();

    // [[RFC-0010:C-ID-RESERVATION]]: reserve the generated ID in the shared
    // registry and allocate from the union of the local tree, live
    // reservations, and shared history. Degrades to local-only with a
    // warning when the registry is unavailable.
    let mut reservation = crate::registry::ReservationSession::begin(config, op.is_preview());

    let work_id = allocate_id(config, &mut reservation, &work_dir, &date)?;

    // The file name is the ID. A title slug is not part of the name, and a
    // second counter is not used when two titles match.
    let work_path = work_dir.join(format!("{work_id}.toml"));

    let (status, started) = if active {
        (WorkItemStatus::Active, Some(date.clone()))
    } else {
        (WorkItemStatus::Queue, None)
    };

    let mut meta = WorkItemMeta::new(work_id.clone(), title, status);
    meta.created = Some(date.clone());
    meta.started = started;
    meta.tags = tags.to_vec();

    let spec = WorkItemSpec {
        govctl: meta,
        content: WorkItemContent {
            description:
                "Describe the work to be done.\nWhat is the goal? What are the acceptance criteria?"
                    .to_string(),
            ..WorkItemContent::default()
        },
        verification: WorkItemVerification::default(),
    };

    write_new_artifact_toml_exclusive(
        config,
        &work_path,
        &spec,
        ArtifactSchema::WorkItem,
        DiagnosticCode::E0401WorkSchemaInvalid,
        "work item",
        op,
    )?;
    reservation.record(&work_id, &work_path);

    let mut warnings = reservation.into_warnings();

    // [[RFC-0010:C-PRESENCE]]: a work item created directly in active status
    // registers a presence record naming this workspace. Advisory only.
    if status == WorkItemStatus::Active {
        let mut presence = crate::registry::PresenceSession::begin(config, op.is_preview());
        presence.register(&work_id, title);
        warnings.extend(presence.into_warnings());
    }

    // [[RFC-0002:C-WORK-NEW-OUTPUT]]: success writes only the ID on stdout.
    // The human report stays on stderr. Dry-run and failure write no stdout.
    if op.is_preview() {
        ui::sub_info(format!("ID: {work_id}"));
    } else {
        let display_path = config.display_path(&work_path);
        ui::created("work item", &display_path);
        ui::sub_info(format!("ID: {work_id}"));
        println!("{work_id}");
    }

    Ok(warnings)
}

fn reject_exhausted_sequence(
    max_seq: u32,
    id_prefix: &str,
    work_dir: &Path,
) -> DiagnosticResult<()> {
    if max_seq >= 999 {
        return Err(Diagnostic::new(
            DiagnosticCode::E0401WorkSchemaInvalid,
            format!("Work Item ID namespace exhausted at {id_prefix}999"),
            work_dir.display().to_string(),
        ));
    }
    Ok(())
}

fn find_max_sequence(config: &Config, id_prefix: &str) -> DiagnosticResult<u32> {
    Ok(crate::parse::load_work_items(config)?
        .into_iter()
        .filter_map(|entry| {
            entry
                .spec
                .govctl
                .id
                .strip_prefix(id_prefix)
                .and_then(|seq| seq.parse::<u32>().ok())
        })
        .max()
        .unwrap_or(0))
}

/// The next Work Item ID for `date` under the configured strategy, as `new`
/// allocates it. [[RFC-0010:C-ID-RESERVATION]]
pub(crate) fn allocate_id(
    config: &Config,
    reservation: &mut crate::registry::ReservationSession,
    work_dir: &std::path::Path,
    date: &str,
) -> DiagnosticResult<String> {
    let id = match config.work_item.id_strategy {
        IdStrategy::Sequential => {
            let id_prefix = format!("WI-{date}-");
            let max_seq =
                reservation.max_witnessed(&id_prefix, find_max_sequence(config, &id_prefix)?);
            reject_exhausted_sequence(max_seq, &id_prefix, work_dir)?;
            format!("WI-{date}-{:03}", max_seq + 1)
        }
        IdStrategy::AuthorHash => {
            let author_hash =
                IdStrategy::get_author_hash().unwrap_or_else(IdStrategy::generate_random_suffix);
            let id_prefix = format!("WI-{date}-{author_hash}-");
            let max_seq =
                reservation.max_witnessed(&id_prefix, find_max_sequence(config, &id_prefix)?);
            reject_exhausted_sequence(max_seq, &id_prefix, work_dir)?;
            format!("WI-{date}-{author_hash}-{:03}", max_seq + 1)
        }
        IdStrategy::Random => {
            let random_suffix = IdStrategy::generate_random_suffix();
            format!("WI-{date}-{random_suffix}")
        }
    };
    Ok(id)
}
