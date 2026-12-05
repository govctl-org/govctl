use super::{
    ToPlan, compile_common_delete, compile_common_edit, compile_common_get, compile_common_list,
    compile_common_show,
};
use crate::cmd;
use crate::command_router::{CommandPlan, CreateOp, plan_create};
use crate::diagnostic::DiagnosticResult;
use crate::{ArtifactKind, GuardCommand};

impl ToPlan for GuardCommand {
    fn to_plan(&self) -> DiagnosticResult<CommandPlan> {
        match self {
            GuardCommand::List(args) => Ok(compile_common_list(ArtifactKind::Guard, args)),
            GuardCommand::Get(args) => compile_common_get(args),
            GuardCommand::Show(args) => {
                Ok(compile_common_show(cmd::edit::ArtifactKind::Guard, args))
            }
            GuardCommand::New { title, tags } => Ok(plan_create(
                ArtifactKind::Guard,
                CreateOp::Guard {
                    title: title.clone(),
                    tags: tags.clone(),
                },
            )),
            GuardCommand::Rename(args) => {
                super::compile_rename(crate::model::ArtifactKind::Guard, args)
            }
            GuardCommand::Edit(args) => compile_common_edit(args),
            GuardCommand::Delete(args) => {
                compile_common_delete(cmd::edit::ArtifactKind::Guard, args)
            }
        }
    }
}
