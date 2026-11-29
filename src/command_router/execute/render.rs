use super::{CommandResult, scope::extract_artifact_scope};
use crate::RenderTarget;
use crate::cmd;
use crate::command_router::CommandPlan;
use crate::config::Config;
use crate::diagnostic::{Diagnostic, DiagnosticCode};

fn render_rfc(config: &Config, id: Option<&str>, dry_run: bool, check: bool) -> CommandResult {
    cmd::render::render(config, id, dry_run, check)
}

fn render_adr(config: &Config, id: Option<&str>, dry_run: bool, check: bool) -> CommandResult {
    cmd::render::render_adrs(config, id, dry_run, check)
}

fn render_work(config: &Config, id: Option<&str>, dry_run: bool, check: bool) -> CommandResult {
    cmd::render::render_work_items(config, id, dry_run, check)
}

fn render_changelog(config: &Config, dry_run: bool, check: bool, force: bool) -> CommandResult {
    cmd::render::render_changelog(config, dry_run, check, force)
}

pub(super) fn execute_global_render(
    config: &Config,
    target: RenderTarget,
    dry_run: bool,
    check: bool,
    force: bool,
) -> CommandResult {
    let mut all_diags = vec![];
    match target {
        RenderTarget::Rfc => all_diags.extend(render_rfc(config, None, dry_run, check)?),
        RenderTarget::Adr => all_diags.extend(render_adr(config, None, dry_run, check)?),
        RenderTarget::Work => all_diags.extend(render_work(config, None, dry_run, check)?),
        RenderTarget::Changelog => {
            all_diags.extend(render_changelog(config, dry_run, check, force)?)
        }
        RenderTarget::All => {
            all_diags.extend(render_rfc(config, None, dry_run, check)?);
            all_diags.extend(render_adr(config, None, dry_run, check)?);
            all_diags.extend(render_work(config, None, dry_run, check)?);
        }
    }
    Ok(all_diags)
}

pub(super) fn execute_artifact_render(
    plan: &CommandPlan,
    config: &Config,
    dry_run: bool,
) -> CommandResult {
    let (artifact, id) = extract_artifact_scope(&plan.scope)?;
    match artifact {
        cmd::edit::ArtifactType::Rfc => render_rfc(config, Some(id), dry_run, false),
        cmd::edit::ArtifactType::Adr => render_adr(config, Some(id), dry_run, false),
        cmd::edit::ArtifactType::WorkItem => render_work(config, Some(id), dry_run, false),
        cmd::edit::ArtifactType::Clause
        | cmd::edit::ArtifactType::Guard
        | cmd::edit::ArtifactType::Conformance => Err(Diagnostic::new(
            DiagnosticCode::E0822UnsupportedOperation,
            "render is not supported for this artifact",
            id,
        )),
    }
}
