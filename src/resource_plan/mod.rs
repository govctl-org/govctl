use crate::cmd;
use crate::command_router::{
    CommandPlan, LifecycleOp, owned_edit_action, plan_artifact_render, plan_delete, plan_edit,
    plan_get, plan_lifecycle, plan_list, plan_show,
};
use crate::diagnostic::{Diagnostic, DiagnosticCode, DiagnosticResult};
use crate::{
    ArtifactKind, CommonDeleteArgs, CommonDeprecateArgs, CommonEditArgs, CommonGetArgs,
    CommonListArgs, CommonRenderArgs, CommonShowArgs, CommonSupersedeArgs,
};

mod adr;
mod clause;
mod conformance;
mod guard;
mod rfc;
mod work;

pub(crate) trait ToPlan {
    fn to_plan(&self) -> DiagnosticResult<CommandPlan>;
}

fn compile_tags(tag: Option<&str>) -> Vec<String> {
    tag.map(|value| {
        value
            .split(',')
            .map(|item| item.trim().to_string())
            .filter(|item| !item.is_empty())
            .collect()
    })
    .unwrap_or_default()
}

/// `--sort-by` and `--group-by`. [[RFC-0002:C-LIST-GROUPING]]
fn list_order(args: &CommonListArgs) -> crate::cmd::list::ListOrder {
    crate::cmd::list::ListOrder {
        sort_by: args.sort_by.clone(),
        group_by: args.group_by.clone(),
    }
}

fn compile_common_list(target: ArtifactKind, args: &CommonListArgs) -> CommandPlan {
    plan_list(
        target,
        args.filter.clone(),
        args.limit,
        args.output,
        compile_tags(args.tag.as_deref()),
        Vec::new(),
        list_order(args),
    )
}

/// Work Item list. `--owner` is trimmed and a whitespace-only value is empty.
/// [[RFC-0002:C-WORK-OWNERS]]
fn compile_work_list(args: &CommonListArgs, owners: &[String]) -> DiagnosticResult<CommandPlan> {
    let mut normalized = Vec::with_capacity(owners.len());
    for owner in owners {
        let trimmed = owner.trim();
        if trimmed.is_empty() {
            return Err(Diagnostic::new(
                DiagnosticCode::E0805EmptyValue,
                "Owner filter must not be empty",
                "work list",
            ));
        }
        normalized.push(trimmed.to_string());
    }
    Ok(plan_list(
        ArtifactKind::Work,
        args.filter.clone(),
        args.limit,
        args.output,
        compile_tags(args.tag.as_deref()),
        normalized,
        list_order(args),
    ))
}

fn compile_common_get(args: &CommonGetArgs) -> DiagnosticResult<CommandPlan> {
    plan_get(&args.id, args.field.as_deref(), args.output)
}

fn compile_common_show(artifact: cmd::edit::ArtifactKind, args: &CommonShowArgs) -> CommandPlan {
    plan_show(artifact, &args.id, args.output, args.history)
}

fn compile_common_edit(args: &CommonEditArgs) -> DiagnosticResult<CommandPlan> {
    plan_edit(&args.id, &args.path, owned_edit_action(&args.action)?)
}

fn compile_common_render(
    artifact: cmd::edit::ArtifactKind,
    args: &CommonRenderArgs,
) -> DiagnosticResult<CommandPlan> {
    Ok(plan_artifact_render(artifact, &args.id, args.dry_run))
}

fn compile_common_delete(
    artifact: cmd::edit::ArtifactKind,
    args: &CommonDeleteArgs,
) -> DiagnosticResult<CommandPlan> {
    Ok(plan_delete(artifact, &args.id, args.force))
}

fn compile_common_deprecate(
    artifact: cmd::edit::ArtifactKind,
    args: &CommonDeprecateArgs,
) -> DiagnosticResult<CommandPlan> {
    Ok(plan_lifecycle(
        artifact,
        &args.id,
        LifecycleOp::Deprecate { force: args.force },
    ))
}

fn compile_common_supersede(
    artifact: cmd::edit::ArtifactKind,
    args: &CommonSupersedeArgs,
) -> DiagnosticResult<CommandPlan> {
    Ok(plan_lifecycle(
        artifact,
        &args.id,
        LifecycleOp::Supersede {
            by: args.by.clone(),
            force: args.force,
        },
    ))
}

/// [[RFC-0002:C-CRUD-VERBS]]
pub(super) fn compile_rename(
    kind: crate::model::ArtifactKind,
    args: &crate::CommonRenameArgs,
) -> DiagnosticResult<CommandPlan> {
    Ok(CommandPlan::new(
        crate::command_router::Scope::Global,
        crate::command_router::Op::Builtin(crate::command_router::BuiltinOp::Rename {
            kind,
            id: args.id.clone(),
            new_id: args.new_id.clone(),
        }),
    ))
}
