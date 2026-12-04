use super::help;
use super::{
    AdrCommand, ArtifactKind, ClauseCommand, ConformanceCommand, GuardCommand, LoopCommand,
    OutputFormat, RenderTarget, RfcCommand, SkillFormat, TagCommand, WorkCommand,
};
use clap::{Args, Subcommand};
use std::path::PathBuf;

#[derive(clap::ValueEnum, Clone, Copy, Debug)]
pub(crate) enum AgentHookEvent {
    SessionStart,
    PreToolUse,
}

#[derive(Subcommand, Clone, Copy, Debug)]
pub(crate) enum AgentCommand {
    /// Check whether native agent plugin operations are available
    Doctor {
        /// Agent runtime to inspect
        runtime: agent_plugin_installer::AgentSelector,
    },
    /// Install the bundled govctl agent integration
    Install {
        /// Agent runtime to configure
        runtime: agent_plugin_installer::AgentSelector,
    },
    /// Update the installed govctl agent integration
    Update {
        /// Agent runtime to refresh
        runtime: agent_plugin_installer::AgentSelector,
    },
    /// Handle a bundled native-client hook event
    #[command(hide = true)]
    Hook { event: AgentHookEvent },
}

#[derive(Subcommand)]
pub(crate) enum ReleaseCommand {
    /// Undo the newest local release cut
    Undo {
        /// Version expected at the head of the release history
        expected_version: String,
    },
}

/// Artifact-claim management — [[RFC-0010:C-ARTIFACT-CLAIM]].
#[derive(Subcommand)]
pub(crate) enum ClaimCommand {
    /// List artifact claims held across this clone's workspaces
    List,
    /// Release a claim held by this workspace
    Release {
        /// RFC ID whose claim to release
        id: String,
    },
    /// Take over a claim held by another workspace (records an audit event)
    Steal {
        /// RFC ID whose claim to take over
        id: String,
    },
    /// Release expired claims whose workspace path no longer exists
    Prune,
}

#[derive(Args)]
#[command(
    arg_required_else_help = true,
    args_conflicts_with_subcommands = true,
    subcommand_precedence_over_arg = true
)]
pub(crate) struct ReleaseArgs {
    /// Version number (semver, e.g., 0.2.0)
    #[arg(value_name = "VERSION")]
    pub(crate) version: Option<String>,

    /// Release date (defaults to the host's local date)
    #[arg(long, requires = "version")]
    pub(crate) date: Option<String>,

    #[command(subcommand)]
    pub(crate) command: Option<ReleaseCommand>,
}

#[derive(Subcommand)]
pub(crate) enum Commands {
    /// Initialize govctl in the current directory
    #[command(after_help = help::INIT)]
    Init {
        /// Overwrite existing config
        #[arg(short = 'f', long)]
        force: bool,
    },

    /// Install skills and agents into the project's agent directory
    #[command(name = "init-skills")]
    #[command(after_help = help::INIT_SKILLS)]
    InitSkills {
        /// Force overwrite existing assets
        #[arg(short = 'f', long)]
        force: bool,
        /// Output format for agent definitions: claude (default) or codex
        #[arg(long, default_value = "claude")]
        format: SkillFormat,
        /// Override output directory (default: agent_dir from config, or format-implied)
        #[arg(long)]
        dir: Option<PathBuf>,
    },

    /// Manage the user-scoped govctl agent integration.
    ///
    /// [[RFC-0002:C-AGENT-INTEGRATION]] defines the command contract;
    /// [[RFC-0002:C-GLOBAL-COMMANDS]] keeps it in the global namespace.
    #[command(after_help = help::AGENT)]
    Agent {
        #[command(subcommand)]
        command: AgentCommand,
    },

    /// Validate all governed documents
    #[command(after_help = help::CHECK)]
    Check {
        /// Treat warnings as errors
        #[arg(short = 'W', long)]
        deny_warnings: bool,
        /// Rewrite bare artifact IDs (W0112) as [[ID]] references
        #[arg(long)]
        fix: bool,
    },

    /// Show summary counts
    #[command(after_help = help::STATUS)]
    Status {
        /// Group active work by a facet, or by `owner`
        #[arg(long, value_name = "FACET|owner")]
        group_by: Option<String>,
    },

    /// Render artifacts to markdown from SSOT (bulk operation)
    ///
    /// For single-item render, use: govctl rfc render <ID>, govctl adr render <ID>, etc.
    // The doc comment is CLI help text, so it stays plain rather than rustdoc markup.
    #[allow(rustdoc::invalid_html_tags)]
    #[command(after_help = help::RENDER)]
    Render {
        /// What to render: rfc (default), adr, work, changelog, or all
        #[arg(value_enum, default_value = "rfc")]
        target: RenderTarget,
        /// Dry run: show what would be written
        #[arg(long)]
        dry_run: bool,
        /// Compare projections with the files on disk and write nothing
        #[arg(long, conflicts_with = "dry_run")]
        check: bool,
        /// Force full regeneration (for changelog: overwrites released sections)
        #[arg(long, short)]
        force: bool,
    },

    /// Migrate legacy governance storage to current canonical formats
    #[command(after_help = help::MIGRATE)]
    Migrate,

    /// Execute reusable verification guards
    #[command(after_help = help::VERIFY)]
    Verify {
        /// Verification guard IDs to run
        #[arg(value_name = "GUARD-ID")]
        guard_ids: Vec<String>,
        /// Run the effective guard set for a specific work item
        #[arg(long, conflicts_with = "guard_ids")]
        work: Option<String>,
        /// Write a pass record after the work item's guards pass
        #[arg(
            long,
            requires = "work",
            conflicts_with = "guard_ids",
            value_name = "PATH"
        )]
        record: Option<PathBuf>,
    },

    /// Search governed artifacts.
    ///
    /// Traceability: global search is an explicit namespace exception in
    /// [[RFC-0002:C-GLOBAL-COMMANDS]] and is specified by
    /// [[RFC-0002:C-SEARCH-COMMAND]].
    #[command(after_help = help::SEARCH)]
    Search {
        /// Query terms to search for.
        ///
        /// [[RFC-0002:C-SEARCH-COMMAND]]: `<query>...` is required and is
        /// interpreted as user search terms, not backend raw query syntax.
        #[arg(value_name = "QUERY", required = true)]
        query: Vec<String>,
        /// Restrict results to artifact kind (repeatable).
        ///
        /// [[RFC-0002:C-SEARCH-COMMAND]]: searches all supported artifact
        /// kinds unless one or more `--type` filters are provided.
        #[arg(long = "type", value_enum)]
        types: Vec<ArtifactKind>,
        /// Filter by tag (repeatable; artifact must have ALL specified tags).
        ///
        /// [[RFC-0002:C-SEARCH-COMMAND]]: multiple `--tag` values use ALL-tag
        /// semantics; results must contain every requested tag.
        #[arg(long)]
        tag: Vec<String>,
        /// Limit number of results.
        ///
        /// [[RFC-0002:C-SEARCH-COMMAND]]: `--limit` is supported and omission
        /// applies a finite default limit.
        #[arg(short = 'n', long)]
        limit: Option<usize>,
        /// Output format.
        ///
        /// [[RFC-0002:C-SEARCH-COMMAND]]: supports table, JSON, and plain
        /// result contracts, with table as the CLI default.
        #[arg(short = 'o', long, value_enum, default_value = "table")]
        output: OutputFormat,
        /// Force a full rebuild of the local search index before querying.
        ///
        /// [[RFC-0002:C-SEARCH-COMMAND]]: `--reindex` rebuilds the local
        /// derived search index before returning results.
        #[arg(long)]
        reindex: bool,
    },

    /// Loop execution-state commands
    #[command(after_help = help::LOOP)]
    Loop {
        #[command(subcommand)]
        command: LoopCommand,
    },

    /// Manage RFC artifact claims across this clone's workspaces.
    ///
    /// [[RFC-0010:C-ARTIFACT-CLAIM]] defines the claim contract; the command
    /// stays global per [[RFC-0002:C-GLOBAL-COMMANDS]] criterion 4 (it manages
    /// local coordination state, not a governed resource).
    #[command(after_help = help::CLAIM)]
    Claim {
        #[command(subcommand)]
        command: ClaimCommand,
    },

    /// RFC operations
    #[command(after_help = help::RFC)]
    Rfc {
        #[command(subcommand)]
        command: RfcCommand,
    },

    /// Clause operations
    #[command(after_help = help::CLAUSE)]
    Clause {
        #[command(subcommand)]
        command: ClauseCommand,
    },

    /// ADR operations
    #[command(after_help = help::ADR)]
    Adr {
        #[command(subcommand)]
        command: AdrCommand,
    },

    /// Work item operations
    #[command(after_help = help::WORK)]
    Work {
        #[command(subcommand)]
        command: WorkCommand,
    },

    /// Verification guard operations
    #[command(after_help = help::GUARD)]
    Guard {
        #[command(subcommand)]
        command: GuardCommand,
    },

    /// Conformance Case operations
    Conformance {
        #[command(subcommand)]
        command: ConformanceCommand,
    },

    /// Manage local release cuts
    #[command(after_help = help::RELEASE)]
    Release(ReleaseArgs),

    /// Apply a batch of operations from a TOML or JSON file as one unit
    #[command(after_help = "\
EXAMPLES:
    govctl apply changes.toml --dry-run
    govctl apply changes.toml
    generate-batch | govctl apply - --format json -o json
")]
    Apply {
        /// Batch file (.toml or .json), or - for standard input
        file: std::path::PathBuf,
        /// Batch syntax; required with -
        #[arg(long, value_enum)]
        format: Option<crate::cmd::apply::BatchFormat>,
        /// Output format
        #[arg(short = 'o', long, value_enum, default_value = "plain")]
        output: ApplyOutput,
    },

    /// Apply tracker-owned values from an adapter change file
    #[command(after_help = "\
EXAMPLES:
    govctl external apply changes.json
    govctl external apply changes.json --dry-run
")]
    External {
        #[command(subcommand)]
        command: ExternalCommand,
    },

    /// Write governed state as one versioned JSON document (read-only)
    #[command(after_help = "\
EXAMPLES:
    govctl export -o json
    govctl export -o json > governance.json
")]
    Export {
        /// Output format
        #[arg(short = 'o', long, value_enum, default_value = "json")]
        output: ExportFormat,
    },

    /// Output machine-readable CLI metadata for agents
    #[command(after_help = help::DESCRIBE)]
    Describe {
        /// Include project state and suggested actions
        #[arg(long)]
        context: bool,
    },

    /// Generate shell completion scripts
    #[command(after_help = help::COMPLETIONS)]
    Completions {
        /// Shell to generate completions for
        #[arg(value_enum)]
        shell: clap_complete::Shell,
    },

    /// Update govctl binary to the latest release
    #[command(name = "self-update")]
    #[command(after_help = help::SELF_UPDATE)]
    SelfUpdate {
        /// Check for updates without installing
        #[arg(long)]
        check: bool,
    },

    /// Launch interactive TUI dashboard
    #[cfg(feature = "tui")]
    Tui,

    /// Manage controlled-vocabulary tags
    #[command(after_help = help::TAG)]
    Tag {
        #[command(subcommand)]
        command: TagCommand,
    },
}

/// Output formats for `govctl export`. [[RFC-0011:C-EXPORT]]
#[derive(clap::ValueEnum, Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ExportFormat {
    Json,
}

/// Tracker adapter write path. [[RFC-0011:C-EXTERNAL-APPLY]]
#[derive(clap::Subcommand, Clone, Debug)]
pub(crate) enum ExternalCommand {
    /// Apply external facet values and links from a JSON change file, all or nothing
    Apply {
        /// Path to the change file
        file: std::path::PathBuf,
    },
}

/// Output formats for `govctl apply`. [[RFC-0002:C-APPLY-COMMAND]]
#[derive(clap::ValueEnum, Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ApplyOutput {
    Plain,
    Json,
}
