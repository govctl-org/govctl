use super::{
    ToPlan, compile_common_edit, compile_common_get, compile_common_list, compile_common_render,
    compile_common_show, compile_common_supersede,
};
use crate::cmd;
use crate::command_router::{CommandPlan, CreateOp, LifecycleOp, plan_create, plan_lifecycle};
use crate::diagnostic::DiagnosticResult;
use crate::{AdrCommand, ArtifactKind, CommonIdArgs};

impl ToPlan for AdrCommand {
    fn to_plan(&self) -> DiagnosticResult<CommandPlan> {
        match self {
            AdrCommand::List(args) => Ok(compile_common_list(ArtifactKind::Adr, args)),
            AdrCommand::Get(args) => compile_common_get(args),
            AdrCommand::Show(args) => Ok(compile_common_show(cmd::edit::ArtifactKind::Adr, args)),
            AdrCommand::New { title, tags } => Ok(plan_create(
                ArtifactKind::Adr,
                CreateOp::Adr {
                    title: title.clone(),
                    tags: tags.clone(),
                },
            )),
            AdrCommand::Rename(args) => {
                super::compile_rename(crate::model::ArtifactKind::Adr, args)
            }
            AdrCommand::Edit(args) => compile_common_edit(args),
            AdrCommand::Accept { id, force } => Ok(plan_lifecycle(
                cmd::edit::ArtifactKind::Adr,
                id,
                LifecycleOp::AcceptAdr { force: *force },
            )),
            AdrCommand::Reject(CommonIdArgs { id }) => Ok(plan_lifecycle(
                cmd::edit::ArtifactKind::Adr,
                id,
                LifecycleOp::RejectAdr,
            )),
            AdrCommand::Supersede(args) => {
                compile_common_supersede(cmd::edit::ArtifactKind::Adr, args)
            }
            AdrCommand::Render(args) => compile_common_render(cmd::edit::ArtifactKind::Adr, args),
        }
    }
}
