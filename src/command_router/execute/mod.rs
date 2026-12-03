mod builtin;
mod render;
mod scope;

use super::{CommandPlan, CreateOp, EditOp, LifecycleOp, Op, Scope};
use crate::cmd;
use crate::config::Config;
use crate::diagnostic::{Diagnostic, DiagnosticCode, DiagnosticResult, Diagnostics};
use crate::write::WriteOp;
use crate::{GetOutputFormat, ListOutputFormat, NewTarget, ShowOutputFormat};
use builtin::execute_builtin;
use render::execute_artifact_render;
use scope::{ShowKind, extract_artifact_scope, extract_collection_scope, extract_target_scope};

type CommandResult = DiagnosticResult<Diagnostics>;

fn execute_create(config: &Config, create: &CreateOp, op: WriteOp) -> CommandResult {
    match create {
        CreateOp::Rfc { title, id, tags } => cmd::new::create(
            config,
            &NewTarget::Rfc {
                title: title.clone(),
                id: id.clone(),
                tags: tags.clone(),
            },
            op,
        ),
        CreateOp::Clause {
            clause_id,
            title,
            section,
            kind,
            tags,
        } => {
            // [[RFC-0010:C-ARTIFACT-CLAIM]]: clause authoring is content work;
            // a foreign live claim on the parent RFC warns without blocking.
            let mut diags = claim_content_warnings(config, rfc_id_of_clause(clause_id), op);
            diags.extend(cmd::new::create(
                config,
                &NewTarget::Clause {
                    clause_id: clause_id.clone(),
                    title: title.clone(),
                    section: section.clone(),
                    kind: *kind,
                    tags: tags.clone(),
                },
                op,
            )?);
            Ok(diags)
        }
        CreateOp::Adr { title, tags } => cmd::new::create(
            config,
            &NewTarget::Adr {
                title: title.clone(),
                tags: tags.clone(),
            },
            op,
        ),
        CreateOp::Work {
            title,
            active,
            tags,
        } => cmd::new::create(
            config,
            &NewTarget::Work {
                title: title.clone(),
                active: *active,
                tags: tags.clone(),
            },
            op,
        ),
        CreateOp::Guard { title, tags } => cmd::guard::new_guard(config, title, tags, op),
    }
}

fn execute_list(
    plan: &CommandPlan,
    config: &Config,
    filter: Option<&str>,
    limit: Option<usize>,
    output: Option<ListOutputFormat>,
    query: &cmd::list::ListQuery<'_>,
) -> CommandResult {
    cmd::list::list(
        config,
        extract_collection_scope(&plan.scope)?,
        filter,
        limit,
        output,
        query,
    )
}

fn execute_get(
    plan: &CommandPlan,
    config: &Config,
    output: Option<GetOutputFormat>,
) -> CommandResult {
    match &plan.scope {
        Scope::Artifact { id, .. } => cmd::edit::get_field(config, id, None, output),
        Scope::Target { id, target, .. } => {
            let path = target.display_path();
            cmd::edit::get_field(config, id, Some(path.as_str()), output)
        }
        Scope::Global | Scope::Collection { .. } => Err(Diagnostic::new(
            DiagnosticCode::E0821InvalidCommandScope,
            "get requires artifact scope",
            "command router",
        )),
    }
}

fn execute_show(
    plan: &CommandPlan,
    config: &Config,
    output: ShowOutputFormat,
    history: bool,
) -> CommandResult {
    let (artifact, id) = extract_artifact_scope(&plan.scope)?;
    match ShowKind::from_artifact(artifact) {
        ShowKind::Rfc => cmd::render::show_rfc(config, id, output, history),
        ShowKind::Clause => cmd::render::show_clause(config, id, output, history),
        ShowKind::Adr => cmd::render::show_adr(config, id, output, history),
        ShowKind::Work => cmd::render::show_work(config, id, output, history),
        ShowKind::Guard => cmd::guard::show_guard(config, id, output, history),
        ShowKind::Conformance => cmd::conformance::show(config, id, output, history),
    }
}

fn execute_edit(plan: &CommandPlan, config: &Config, edit: &EditOp, op: WriteOp) -> CommandResult {
    match edit {
        EditOp::Field { action } => {
            let (artifact, id, target) = extract_target_scope(&plan.scope)?;
            let path = target.display_path();
            // [[RFC-0010:C-ARTIFACT-CLAIM]]: content edits on an RFC claimed
            // by another workspace warn without blocking.
            let mut diags = match artifact {
                cmd::edit::ArtifactKind::Rfc => claim_content_warnings(config, id, op),
                cmd::edit::ArtifactKind::Clause => {
                    claim_content_warnings(config, rfc_id_of_clause(id), op)
                }
                _ => vec![],
            };
            diags.extend(cmd::edit::edit_field(cmd::edit::EditFieldRequest {
                config,
                id,
                path: &path,
                action,
                op,
            })?);
            Ok(diags)
        }
    }
}

fn execute_lifecycle(
    plan: &CommandPlan,
    config: &Config,
    lifecycle: &LifecycleOp,
    op: WriteOp,
) -> CommandResult {
    let (artifact, id) = extract_artifact_scope(&plan.scope)?;
    // [[RFC-0010:C-ARTIFACT-CLAIM]]: RFC version-semantics operations acquire
    // exclusive claims before mutating and fail without mutation when another
    // workspace holds a live claim; clause lifecycle operations are content
    // work and warn without blocking.
    let (mut claim_session, mut diags) = coordinate_claims(config, artifact, id, lifecycle, op)?;
    let result = match lifecycle {
        LifecycleOp::Bump {
            level,
            summary,
            changes,
        } => cmd::lifecycle::bump(config, id, *level, summary.as_deref(), changes, op),
        LifecycleOp::Finalize { status } => cmd::lifecycle::finalize(config, id, *status, op),
        LifecycleOp::Advance { phase } => cmd::lifecycle::advance(config, id, *phase, op),
        LifecycleOp::Deprecate { force } => cmd::lifecycle::deprecate(config, id, *force, op),
        LifecycleOp::Supersede { by, force } => {
            cmd::lifecycle::supersede(config, id, by, *force, op)
        }
        LifecycleOp::AcceptAdr { force } => {
            debug_assert!(matches!(artifact, cmd::edit::ArtifactKind::Adr));
            cmd::lifecycle::accept_adr(config, id, *force, op)
        }
        LifecycleOp::RejectAdr => {
            debug_assert!(matches!(artifact, cmd::edit::ArtifactKind::Adr));
            cmd::lifecycle::reject_adr(config, id, op)
        }
        LifecycleOp::MoveWork {
            file_or_id,
            status,
            evidence,
        } => cmd::move_::move_item(config, file_or_id, *status, evidence.as_deref(), op),
        LifecycleOp::WaiveWork {
            work_id,
            guard_id,
            reason,
        } => cmd::waive::waive_guard(config, work_id, guard_id, reason.as_deref(), op),
    };
    match result {
        Ok(op_diags) => diags.extend(op_diags),
        Err(err) => {
            // The operation failed before completing its version-semantics
            // work: release the claims this invocation acquired (e.g. the
            // first of a supersede's two claims) rather than leaving them
            // behind. On success they persist as designed.
            if let Some(session) = &mut claim_session {
                session.release_acquired();
            }
            return Err(err);
        }
    }
    if let Some(session) = claim_session {
        diags.extend(session.into_warnings());
    }
    Ok(diags)
}

/// Claim coordination for lifecycle operations — [[RFC-0010:C-ARTIFACT-CLAIM]].
///
/// RFC-scoped bump/finalize/advance/deprecate acquire a claim on the RFC;
/// RFC supersede acquires claims on both the superseded and the superseding
/// RFC. Clause-scoped deprecate/supersede are content operations on the
/// parent RFC and receive soft warnings only.
///
/// Returns the claim session alongside the diagnostics so the caller can
/// release newly acquired claims when the operation itself fails.
fn coordinate_claims(
    config: &Config,
    artifact: cmd::edit::ArtifactKind,
    id: &str,
    lifecycle: &LifecycleOp,
    op: WriteOp,
) -> DiagnosticResult<(Option<crate::registry::ClaimSession>, Diagnostics)> {
    let is_rfc = artifact == cmd::edit::ArtifactKind::Rfc;
    let hard_ids: Vec<&str> = match lifecycle {
        LifecycleOp::Bump { .. } | LifecycleOp::Finalize { .. } | LifecycleOp::Advance { .. }
            if is_rfc =>
        {
            vec![id]
        }
        LifecycleOp::Deprecate { .. } if is_rfc => vec![id],
        LifecycleOp::Supersede { by, .. } if is_rfc => vec![id, by],
        _ => vec![],
    };
    let soft_ids: Vec<&str> = match lifecycle {
        LifecycleOp::Deprecate { .. } | LifecycleOp::Supersede { .. }
            if artifact == cmd::edit::ArtifactKind::Clause =>
        {
            vec![rfc_id_of_clause(id)]
        }
        _ => vec![],
    };
    if hard_ids.is_empty() && soft_ids.is_empty() {
        return Ok((None, vec![]));
    }
    let mut session = crate::registry::ClaimSession::begin(config, op.is_preview());
    session.acquire(&hard_ids)?;
    let diags = session.foreign_claim_warnings(&soft_ids);
    Ok((Some(session), diags))
}

/// Parent RFC of a clause ID (`RFC-0001:C-FOO` → `RFC-0001`).
fn rfc_id_of_clause(id: &str) -> &str {
    id.split(':').next().unwrap_or(id)
}

/// Soft claim warnings for content operations on an RFC —
/// [[RFC-0010:C-ARTIFACT-CLAIM]].
fn claim_content_warnings(config: &Config, rfc_id: &str, op: WriteOp) -> Diagnostics {
    let mut session = crate::registry::ClaimSession::begin(config, op.is_preview());
    let mut diags = session.foreign_claim_warnings(&[rfc_id]);
    diags.extend(session.into_warnings());
    diags
}

fn execute_delete(plan: &CommandPlan, config: &Config, force: bool, op: WriteOp) -> CommandResult {
    let (artifact, id) = extract_artifact_scope(&plan.scope)?;
    match artifact {
        cmd::edit::ArtifactKind::Clause => {
            // [[RFC-0010:C-ARTIFACT-CLAIM]]: clause deletion is content work;
            // a foreign live claim on the parent RFC warns without blocking.
            let mut diags = claim_content_warnings(config, rfc_id_of_clause(id), op);
            diags.extend(cmd::edit::delete_clause(config, id, force, op)?);
            Ok(diags)
        }
        cmd::edit::ArtifactKind::Work => cmd::edit::delete_work_item(config, id, force, op),
        cmd::edit::ArtifactKind::Guard => cmd::guard::delete_guard(config, id, force, op),
        cmd::edit::ArtifactKind::Conformance => cmd::conformance::delete(config, id, force, op),
        cmd::edit::ArtifactKind::Rfc | cmd::edit::ArtifactKind::Adr => Err(Diagnostic::new(
            DiagnosticCode::E0822UnsupportedOperation,
            "delete is not supported for this artifact",
            id,
        )),
    }
}

pub(super) fn execute_plan(plan: &CommandPlan, config: &Config, op: WriteOp) -> CommandResult {
    match &plan.op {
        Op::Builtin(builtin) => execute_builtin(config, builtin, op),
        Op::Create(create) => execute_create(config, create, op),
        Op::List {
            filter,
            limit,
            output,
            tags,
            owners,
            order,
        } => execute_list(
            plan,
            config,
            filter.as_deref(),
            *limit,
            *output,
            &cmd::list::ListQuery {
                tags,
                owners,
                order,
            },
        ),
        Op::Get { output } => execute_get(plan, config, *output),
        Op::Show { output, history } => execute_show(plan, config, *output, *history),
        Op::Edit(edit) => execute_edit(plan, config, edit, op),
        Op::Lifecycle(lifecycle) => execute_lifecycle(plan, config, lifecycle, op),
        Op::Delete { force } => execute_delete(plan, config, *force, op),
        Op::RenderArtifact { dry_run } => execute_artifact_render(plan, config, *dry_run),
    }
}
