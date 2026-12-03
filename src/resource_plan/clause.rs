use super::{
    ToPlan, compile_common_delete, compile_common_deprecate, compile_common_edit,
    compile_common_get, compile_common_list, compile_common_show, compile_common_supersede,
};
use crate::cmd;
use crate::command_router::plan_create;
use crate::diagnostic::DiagnosticResult;
use crate::{ArtifactKind, ClauseCommand};

impl ToPlan for ClauseCommand {
    fn to_plan(&self) -> DiagnosticResult<crate::command_router::CommandPlan> {
        match self {
            ClauseCommand::List(args) => Ok(compile_common_list(ArtifactKind::Clause, args)),
            ClauseCommand::Get(args) => compile_common_get(args),
            ClauseCommand::Show(args) => {
                Ok(compile_common_show(cmd::edit::ArtifactKind::Clause, args))
            }
            ClauseCommand::New {
                clause_id,
                title,
                section,
                kind,
                tags,
            } => Ok(plan_create(
                ArtifactKind::Clause,
                crate::command_router::CreateOp::Clause {
                    clause_id: clause_id.clone(),
                    title: title.clone(),
                    section: section.clone(),
                    kind: *kind,
                    tags: tags.clone(),
                },
            )),
            ClauseCommand::Edit(args) => compile_common_edit(args),
            ClauseCommand::Delete(args) => {
                compile_common_delete(cmd::edit::ArtifactKind::Clause, args)
            }
            ClauseCommand::Deprecate(args) => {
                compile_common_deprecate(cmd::edit::ArtifactKind::Clause, args)
            }
            ClauseCommand::Supersede(args) => {
                compile_common_supersede(cmd::edit::ArtifactKind::Clause, args)
            }
        }
    }
}
