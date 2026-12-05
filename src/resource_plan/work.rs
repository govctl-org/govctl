use super::{
    ToPlan, compile_common_delete, compile_common_edit, compile_common_get, compile_common_render,
    compile_common_show, compile_work_list,
};
use crate::cmd;
use crate::command_router::{CommandPlan, CreateOp, LifecycleOp, plan_create, plan_lifecycle};
use crate::diagnostic::DiagnosticResult;
use crate::{ArtifactKind, WorkCommand};

impl ToPlan for WorkCommand {
    fn to_plan(&self) -> DiagnosticResult<CommandPlan> {
        match self {
            WorkCommand::List(args) => compile_work_list(&args.common, &args.owner),
            WorkCommand::Get(args) => compile_common_get(args),
            WorkCommand::Show(args) => Ok(compile_common_show(cmd::edit::ArtifactKind::Work, args)),
            WorkCommand::Move {
                file,
                status,
                evidence,
            } => Ok(plan_lifecycle(
                cmd::edit::ArtifactKind::Work,
                &file.display().to_string(),
                LifecycleOp::MoveWork {
                    file_or_id: file.clone(),
                    status: *status,
                    evidence: evidence.clone(),
                },
            )),
            WorkCommand::New {
                title,
                active,
                tags,
            } => Ok(plan_create(
                ArtifactKind::Work,
                CreateOp::Work {
                    title: title.clone(),
                    active: *active,
                    tags: tags.clone(),
                },
            )),
            WorkCommand::Waive {
                work_id,
                guard_id,
                reason,
            } => Ok(plan_lifecycle(
                cmd::edit::ArtifactKind::Work,
                work_id,
                LifecycleOp::WaiveWork {
                    work_id: work_id.clone(),
                    guard_id: guard_id.clone(),
                    reason: reason.clone(),
                },
            )),
            WorkCommand::Rename(args) => {
                super::compile_rename(crate::model::ArtifactKind::Work, args)
            }
            WorkCommand::Edit(args) => compile_common_edit(args),
            WorkCommand::Delete(args) => compile_common_delete(cmd::edit::ArtifactKind::Work, args),
            WorkCommand::Render(args) => compile_common_render(cmd::edit::ArtifactKind::Work, args),
        }
    }
}
