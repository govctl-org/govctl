use crate::model::ClauseKind;
use clap::{Subcommand, ValueEnum};

/// Artifact kinds double as list and search targets on the CLI.
pub(crate) use crate::model::ArtifactKind;

#[derive(Subcommand, Clone, Debug)]
pub(crate) enum NewTarget {
    /// Create a new RFC
    Rfc {
        /// RFC title
        title: String,
        /// RFC ID (e.g., RFC-0010). Auto-generated if omitted.
        #[arg(long)]
        id: Option<String>,
        /// Tag to assign (plain or facet:value); repeatable
        #[arg(long = "tag")]
        tags: Vec<String>,
    },
    /// Create a new clause
    Clause {
        /// Clause ID (e.g., RFC-0010:C-SCOPE)
        clause_id: String,
        /// Clause title
        title: String,
        /// Section to add the clause to
        #[arg(short = 's', long, default_value = "Specification")]
        section: String,
        /// Clause kind
        #[arg(short = 'k', long, value_enum, default_value = "normative")]
        kind: ClauseKind,
        /// Tag to assign (plain or facet:value); repeatable
        #[arg(long = "tag")]
        tags: Vec<String>,
    },
    /// Create a new ADR
    Adr {
        /// ADR title
        title: String,
        /// Tag to assign (plain or facet:value); repeatable
        #[arg(long = "tag")]
        tags: Vec<String>,
    },
    /// Create a new work item
    Work {
        /// Work item title
        title: String,
        /// Immediately activate the work item
        #[arg(long)]
        active: bool,
        /// Tag to assign (plain or facet:value); repeatable
        #[arg(long = "tag")]
        tags: Vec<String>,
    },
}

/// Output format for CLI command output per [[RFC-0002:C-OUTPUT-FORMAT]].
#[derive(ValueEnum, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum OutputFormat {
    /// Table format (default)
    #[default]
    Table,
    /// JSON format
    Json,
    /// Plain text (one item per line)
    Plain,
}

/// Output formats available to resource `list` commands.
#[derive(ValueEnum, Clone, Copy, Debug, PartialEq, Eq)]
pub enum ListOutputFormat {
    /// Human-readable table
    Table,
    /// JSON array
    Json,
    /// YAML sequence
    Yaml,
}

/// Output formats available to resource `get` commands.
#[derive(ValueEnum, Clone, Copy, Debug, PartialEq, Eq)]
pub enum GetOutputFormat {
    /// Human-readable table for complete resources
    Table,
    /// JSON structured data
    Json,
    /// YAML structured data
    Yaml,
    /// TOML structured data for complete resources
    Toml,
    /// Plain text for logical field values
    Plain,
}

/// Output formats for scoped graph-style trace queries.
#[derive(ValueEnum, Clone, Copy, Debug, PartialEq, Eq)]
pub enum TraceOutputFormat {
    /// Human-readable table
    Table,
    /// JSON structured data
    Json,
}

/// Output formats available to resource `show` commands.
#[derive(ValueEnum, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ShowOutputFormat {
    /// Human-readable rendered content (default)
    #[default]
    Table,
    /// JSON structured data
    Json,
    /// YAML structured data
    Yaml,
    /// TOML structured data
    Toml,
    /// Human-readable rendered content without changing projection semantics
    Plain,
}

impl ShowOutputFormat {
    pub(crate) fn is_structured(self) -> bool {
        matches!(self, Self::Json | Self::Yaml | Self::Toml)
    }
}

#[derive(ValueEnum, Clone, Copy, Debug)]
pub(crate) enum RenderTarget {
    /// Render RFCs only (default, published to repo)
    Rfc,
    /// Render ADRs (local only, .gitignore'd)
    Adr,
    /// Render Work Items (local only, .gitignore'd)
    Work,
    /// Render CHANGELOG.md from completed work items
    Changelog,
    /// Render all artifact types (local use)
    All,
}

#[derive(ValueEnum, Clone, Copy, Debug)]
pub(crate) enum FinalizeStatus {
    Normative,
}

/// The agent client `init-skills` installs for. [[RFC-0002:C-GLOBAL-COMMANDS]] [[ADR-0061]]
#[derive(Clone, Debug, Default, ValueEnum, PartialEq, Eq)]
pub enum SkillClient {
    /// Claude Code / Cursor / Windsurf: .claude/skills and .claude/agents/*.md
    #[default]
    Claude,
    /// Codex: skills in .agents/skills, agents as .codex/agents/*.toml
    Codex,
    /// Any client reading the .agents/skills convention: skills only
    Agents,
}
