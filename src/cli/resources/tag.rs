use clap::Subcommand;

/// Tag management subcommands
#[derive(Subcommand, Clone, Debug)]
pub(crate) enum TagCommand {
    /// Add a plain tag, or a facet value (declaring the facet if needed)
    #[command(after_help = "\
EXAMPLES:
    govctl tag new caching
    govctl tag new breaking-change
    govctl tag new area:storage
    govctl tag new priority:p0 --single --kinds work
")]
    New {
        /// Plain tag (^[a-z][a-z0-9-]*$) or facet value `facet:value`
        // The doc comment is CLI help text, so it stays plain rather than rustdoc markup.
        #[allow(rustdoc::broken_intra_doc_links)]
        tag: String,
        /// When declaring a new facet: at most one value per artifact
        #[arg(long)]
        single: bool,
        /// When declaring a new facet: artifact kinds that may carry it
        #[arg(long, value_delimiter = ',')]
        kinds: Vec<String>,
    },
    /// Remove a plain tag or a facet value (fails if any artifact uses it)
    #[command(after_help = "\
EXAMPLES:
    govctl tag delete caching
    govctl tag delete area:storage
")]
    Delete {
        /// Tag name to remove
        tag: String,
    },
    /// List all allowed tags and their usage counts
    #[command(after_help = "\
EXAMPLES:
    govctl tag list
    govctl tag list -o json
")]
    List {
        /// Output format
        #[arg(short = 'o', long, value_enum, default_value = "table")]
        output: crate::OutputFormat,
    },
}
