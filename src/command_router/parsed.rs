use super::{BuiltinOp, CommandPlan, Op, global};
use crate::diagnostic::{Diagnostic, DiagnosticCode, DiagnosticResult};
use crate::{
    AgentCommand, ClaimCommand, Commands, LoopCommand, ReleaseArgs, ReleaseCommand, TagCommand,
};

impl CommandPlan {
    pub fn from_parsed(cmd: &Commands, global_dry_run: bool) -> DiagnosticResult<Self> {
        use crate::resource_plan::ToPlan;

        match cmd {
            Commands::Init { force } => Ok(global(Op::Builtin(BuiltinOp::Init { force: *force }))),
            Commands::InitSkills { force, format, dir } => {
                Ok(global(Op::Builtin(BuiltinOp::InitSkills {
                    force: *force,
                    format: format.clone(),
                    dir: dir.clone(),
                })))
            }
            Commands::Agent { command } => {
                let op = match command {
                    AgentCommand::Doctor { runtime } => BuiltinOp::Agent {
                        operation: agent_plugin_installer::AgentPluginOperation::Doctor,
                        selector: *runtime,
                    },
                    AgentCommand::Install { runtime } => BuiltinOp::Agent {
                        operation: agent_plugin_installer::AgentPluginOperation::Install,
                        selector: *runtime,
                    },
                    AgentCommand::Update { runtime } => BuiltinOp::Agent {
                        operation: agent_plugin_installer::AgentPluginOperation::Update,
                        selector: *runtime,
                    },
                    AgentCommand::Hook { event } => BuiltinOp::AgentHook { event: *event },
                };
                Ok(global(Op::Builtin(op)))
            }
            Commands::Check { fix, .. } => Ok(global(Op::Builtin(BuiltinOp::Check { fix: *fix }))),
            Commands::External {
                command: crate::cli::ExternalCommand::Apply { file },
            } => Ok(global(Op::Builtin(BuiltinOp::ExternalApply {
                file: file.clone(),
            }))),
            Commands::Apply {
                file,
                format,
                output,
            } => Ok(global(Op::Builtin(BuiltinOp::Apply {
                file: file.clone(),
                format: *format,
                json: *output == crate::cli::ApplyOutput::Json,
            }))),
            Commands::Export { output: _ } => Ok(global(Op::Builtin(BuiltinOp::Export))),
            Commands::Status { group_by } => Ok(global(Op::Builtin(BuiltinOp::Status {
                group_by: group_by.clone(),
            }))),
            Commands::Render {
                target,
                dry_run,
                check,
                force,
            } => {
                if *check && (global_dry_run || *dry_run) {
                    return Err(Diagnostic::new(
                        DiagnosticCode::E0822UnsupportedOperation,
                        "render --check cannot be combined with --dry-run",
                        "render",
                    ));
                }
                Ok(global(Op::Builtin(BuiltinOp::RenderGlobal {
                    target: *target,
                    dry_run: global_dry_run || *dry_run,
                    check: *check,
                    force: *force,
                })))
            }
            Commands::Migrate => Ok(global(Op::Builtin(BuiltinOp::Migrate))),
            Commands::Verify {
                guard_ids,
                work,
                record,
            } => Ok(global(Op::Builtin(BuiltinOp::Verify {
                guard_ids: guard_ids.clone(),
                work: work.clone(),
                record: record.clone(),
            }))),
            Commands::Search {
                query,
                types,
                tag,
                limit,
                output,
                reindex,
            } => Ok(global(Op::Builtin(BuiltinOp::Search {
                query: query.clone(),
                types: types.clone(),
                tags: tag.clone(),
                limit: *limit,
                output: *output,
                reindex: *reindex,
            }))),
            Commands::Describe { context } => Ok(global(Op::Builtin(BuiltinOp::Describe {
                context: *context,
            }))),
            Commands::Completions { shell } => Ok(global(Op::Builtin(BuiltinOp::Completions {
                shell: *shell,
            }))),
            Commands::SelfUpdate { check } => {
                Ok(global(Op::Builtin(BuiltinOp::SelfUpdate { check: *check })))
            }
            #[cfg(feature = "tui")]
            Commands::Tui => Ok(global(Op::Builtin(BuiltinOp::Tui))),
            Commands::Rfc { command } => command.to_plan(),
            Commands::Clause { command } => command.to_plan(),
            Commands::Adr { command } => command.to_plan(),
            Commands::Work { command } => command.to_plan(),
            Commands::Guard { command } => command.to_plan(),
            Commands::Conformance { command } => command.to_plan(),
            Commands::Loop { command } => Ok(plan_loop_command(command)),
            Commands::Claim { command } => Ok(plan_claim_command(command)),
            Commands::Release(args) => plan_release_command(args),
            Commands::Tag { command } => Ok(plan_tag_command(command)),
        }
    }
}

fn plan_release_command(args: &ReleaseArgs) -> DiagnosticResult<CommandPlan> {
    let op = match &args.command {
        Some(ReleaseCommand::Undo { expected_version }) => BuiltinOp::ReleaseUndo {
            expected_version: expected_version.clone(),
        },
        None => BuiltinOp::ReleaseCut {
            version: args.version.clone().ok_or_else(|| {
                Diagnostic::new(
                    DiagnosticCode::E0801MissingRequiredArg,
                    "release requires a version or the undo command",
                    "release command",
                )
            })?,
            date: args.date.clone(),
        },
    };
    Ok(global(Op::Builtin(op)))
}

fn plan_loop_command(command: &LoopCommand) -> CommandPlan {
    let op = match command {
        LoopCommand::List {
            filter,
            limit,
            output,
        } => BuiltinOp::LoopList {
            filter: filter.clone(),
            limit: *limit,
            output: *output,
        },
        LoopCommand::Start { id, work_ids } => BuiltinOp::LoopStart {
            loop_id: id.clone(),
            work_ids: work_ids.clone(),
        },
        LoopCommand::Show { id } => BuiltinOp::LoopShow {
            loop_id: id.clone(),
        },
        LoopCommand::Resume { id } => BuiltinOp::LoopResume {
            loop_id: id.clone(),
        },
        LoopCommand::Prune => BuiltinOp::LoopPrune,
        LoopCommand::Replan { id } => BuiltinOp::LoopReplan {
            loop_id: id.clone(),
        },
        LoopCommand::Add { id, field, value } => BuiltinOp::LoopAdd {
            loop_id: id.clone(),
            field: field.clone(),
            value: value.clone(),
        },
        LoopCommand::Remove { id, field, value } => BuiltinOp::LoopRemove {
            loop_id: id.clone(),
            field: field.clone(),
            value: value.clone(),
        },
        LoopCommand::Run {
            id,
            target_work_ids,
        } => BuiltinOp::LoopRun {
            loop_id: id.clone(),
            target_work_ids: target_work_ids.clone(),
        },
    };
    global(Op::Builtin(op))
}

fn plan_tag_command(command: &TagCommand) -> CommandPlan {
    let op = match command {
        TagCommand::New { tag, single, kinds } => BuiltinOp::TagNew {
            tag: tag.clone(),
            single: *single,
            kinds: kinds.clone(),
        },
        TagCommand::Delete { tag } => BuiltinOp::TagDelete { tag: tag.clone() },
        TagCommand::List { output } => BuiltinOp::TagList { output: *output },
    };
    global(Op::Builtin(op))
}

fn plan_claim_command(command: &ClaimCommand) -> CommandPlan {
    let op = match command {
        ClaimCommand::List => BuiltinOp::ClaimList,
        ClaimCommand::Release { id } => BuiltinOp::ClaimRelease { id: id.clone() },
        ClaimCommand::Steal { id } => BuiltinOp::ClaimSteal { id: id.clone() },
        ClaimCommand::Prune => BuiltinOp::ClaimPrune,
    };
    global(Op::Builtin(op))
}
