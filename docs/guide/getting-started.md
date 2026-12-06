# Getting Started

This guide walks you through installing govctl and creating your first governed artifact.

## Requirements

- **Rust 1.96+** (per `Cargo.toml` `rust-version`)

## Installation

```bash
# From crates.io (includes TUI by default)
cargo install govctl

# Without TUI
cargo install govctl --no-default-features

# Or build from source
git clone https://github.com/govctl-org/govctl
cd govctl
cargo build --release
# Binary at ./target/release/govctl
```

### Features

| Feature | Default | Description                                   | Dependencies       |
| ------- | ------- | --------------------------------------------- | ------------------ |
| `tui`   | Yes     | Interactive terminal dashboard (`govctl tui`) | ratatui, crossterm |

## Shell Completion

Generate completion scripts for your shell:

```bash
# Bash
govctl completions bash > ~/.local/share/bash-completion/completions/govctl

# Zsh (add to your .zshrc or install to completion directory)
govctl completions zsh > ~/.zsh/completions/_govctl
# Then add to fpath: fpath=(~/.zsh/completions $fpath)

# Fish
govctl completions fish > ~/.config/fish/completions/govctl.fish

# PowerShell (add to your profile)
govctl completions powershell >> $PROFILE
```

Restart your shell or source the configuration to enable tab completion.

## Initialize a Project

```bash
govctl init
```

This creates the governance directory structure:

```
gov/
├── config.toml       # Configuration (project name, schema version, guards)
├── rfc/              # RFC sources (TOML)
├── adr/              # ADR sources (TOML)
├── work/             # Work item sources (TOML)
├── guard/            # Verification guards (TOML)
├── conformance/      # Conformance Case sources (TOML)
├── schema/           # JSON schemas for validation
└── templates/        # Artifact templates
```

`gov/releases.toml` is created by the first `govctl release`.

All governance artifacts use TOML with `#:schema` comment headers for IDE discoverability:

```toml
#:schema ../schema/adr.schema.json

[govctl]
id = "ADR-0001"
title = "My Decision"
status = "proposed"
...
```

## Create Your First RFC

```bash
govctl rfc new "Feature Title"
```

This creates `gov/rfc/RFC-0001/rfc.toml` with the RFC metadata.

## Add a Clause

RFCs are composed of clauses — atomic units of specification:

```bash
govctl clause new RFC-0001:C-SCOPE "Scope" -s "Specification" -k normative
```

## Edit Clause Content

```bash
govctl clause edit RFC-0001:C-SCOPE text --set --stdin <<'EOF'
The feature MUST do X.
The feature SHOULD do Y.
EOF
```

## View Artifacts

```bash
# Styled markdown to stdout
govctl rfc show RFC-0001
govctl adr show ADR-0001
govctl work show WI-2026-01-17-001
govctl clause show RFC-0001:C-SCOPE

# Interactive TUI dashboard
govctl tui
```

## Search Artifacts

Search looks across RFCs, clauses, ADRs, work items, verification guards, and conformance cases:

```bash
govctl search cache
govctl search "schema migration" --type rfc --type adr
govctl search RFC-0002 --output json
govctl search cli --tag validation -n 5
govctl search loop --reindex
```

Search keeps any persisted index under `.govctl/` as disposable local state.
Artifacts under `gov/` remain authoritative; `--reindex` forces a rebuild before
returning results.

Results are matches, not artifacts: one artifact can appear in several rows,
one per matching field. Rows are ordered by relevance (rare terms weigh more
than common ones), with exact-ID matches first. JSON output names the field as
its `edit` path, plus the 0-based `index` for matches inside list elements
(notes, acceptance criteria, changelog entries) and the 1-based `line` for
matches inside multi-line text, so a consumer can pull the matching content
directly:

```bash
# A match reported as field "notes", index 3 reads back as:
govctl work get WI-2026-01-17-001 "notes[3]"
```

Plain output (`-o plain`) prints one artifact ID per line without duplicates.

## Validate Everything

```bash
govctl check
```

This validates all governance artifacts against JSON schemas, phase rules, cross-references, and source code annotations.

## Recommended Workflow

Before using govctl on non-trivial work, read the
[Recommended Workflows](./recommended-workflows.md) guide. It explains when to
use RFCs, ADRs, Work Items, execution loops, reviewer agents, and verification
guards together.

## Render to Markdown

```bash
govctl render
```

Generates human-readable markdown in `docs/`.

## Current Views and History

Human-readable `show` output is optimized for the current governance context.
Deprecated RFC bodies, superseded ADR bodies, and deprecated or superseded
Clause text are hidden by default while their identity, lifecycle state, and
replacement metadata remain visible.

```bash
# Current context for humans and agents
govctl rfc show RFC-0002

# Complete historical body content
govctl rfc show RFC-0002 --history

# Complete structured resources for automation
govctl rfc show RFC-0002 --output json
govctl rfc show RFC-0002 --output yaml
govctl rfc show RFC-0002 --output toml
```

`--history` applies only to human-readable `table` and `plain` output. Structured
output is always complete. `render` also always preserves complete historical
content in generated Markdown; it is not affected by the default `show`
projection. Work Items and Guards have no obsolete-body lifecycle state, so
their current and archival human-readable views are equivalent.

## Read Output Formats

Resource `list` commands support `table`, `json`, and `yaml`. They default to a
table in a terminal and JSON when piped. Complete `get` supports `table`, `json`,
`yaml`, and `toml`; field retrieval supports `plain`, `json`, and `yaml`, with
plain text as the field default.

```bash
govctl rfc list --output yaml
govctl rfc get RFC-0002 --output toml
govctl rfc get RFC-0002 phase
govctl rfc get RFC-0002 owners --output json
```

## Interactive TUI

govctl includes an optional read-only terminal cockpit:

```bash
govctl tui
```

The cockpit is for human inspection: overview, artifact lists with a
wide-screen live preview pane (on terminals `>= 120` columns; `>= 150` for
search), search with per-field match locations, loop state and dependency DAGs,
guards, releases, tags, and background check diagnostics. State-changing
operations remain CLI commands.

Mouse support is also enabled: click top navigation tabs, dashboard index rows,
or list rows (click once to select and preview, click the selected row again to
open detail), scroll lists or the hovered preview pane with the wheel, and
click outside the help popup to dismiss it.

### TUI Keyboard Shortcuts

| Key                                                       | Action                                                                                                                                    |
| --------------------------------------------------------- | ----------------------------------------------------------------------------------------------------------------------------------------- |
| `0`                                                       | Dashboard overview (from any non-input view)                                                                                              |
| `1`–`9`                                                   | Jump directly to RFC / Clause / ADR / Work / Guard / Search / Loop / Diagnostics / Release views                                          |
| `r` / `c` / `a` / `w` / `g` / `x` / `s` / `l` / `d` / `t` | Dashboard quick-open shortcuts (`x`: Conformance Cases, `t`: Tags)                                                                        |
| `R`                                                       | Reload project state from disk                                                                                                            |
| `j` / `↓` and `k` / `↑`                                   | Move selection in lists, RFC clauses, or loop DAG items; scroll line-by-line in text detail views (ADR, Work, Clause, Guard, Conformance) |
| `Enter` / `l` / `→`                                       | Open selected detail, clause, or search result (in input mode, `Enter` submits search or exits filter input)                              |
| `Esc`                                                     | Go back; in input mode, exit input (also clears the filter in filter mode)                                                                |
| `h` / `←` / `Backspace`                                   | Go back (outside search/filter input mode)                                                                                                |
| `P`                                                       | Toggle wide-screen live preview split pane                                                                                                |
| `J` / `K`                                                 | Scroll the live preview pane down / up                                                                                                    |
| `[` / `]`                                                 | Previous / next sibling artifact while staying in detail view                                                                             |
| `/`                                                       | Filter lists; edit query in search view                                                                                                   |
| `e`                                                       | Edit query in search view                                                                                                                 |
| `n` / `p`                                                 | Next / previous filtered match                                                                                                            |
| `g` / `Home` and `G` / `End`                              | Jump to top / bottom in lists, search, and text detail views (ADR, Work, Clause, Guard, Conformance)                                      |
| `Ctrl+d` / `u`                                            | Half-page down / up in lists, search, and text detail views (ADR, Work, Clause, Guard, Conformance)                                       |
| `PageDown` / `PageUp`, `Space`/`b`                        | Full-page scroll in text detail views (`PageDown`/`PageUp` also half-page lists and search)                                               |
| `?`                                                       | Toggle help overlay                                                                                                                       |
| `q`                                                       | Quit                                                                                                                                      |

## Cutting a Release

When a set of work items is complete and ready for release:

```bash
# Collect all unreleased done work items into a version
govctl release 0.2.0

# Specify a custom date
govctl release 0.2.0 --date 2026-04-15
```

This records the release in `gov/releases.toml` and makes those work items available for changelog generation.

To correct a release cut before publishing, undo the newest one by naming its
version:

```bash
govctl release undo 0.2.0
```

Only the newest release can be undone, and only when the version matches. Its
work items stay `done` and become unreleased again. Undo does not touch
`CHANGELOG.md`, Git tags, or published packages.

## Adopting govctl in an Existing Project

`govctl init` is safe to run in existing repositories — it only creates the `gov/` directory structure alongside existing files.

For AI-assisted migration, use the `/migrate` skill to systematically discover undocumented decisions, backfill ADRs, and annotate source code with `[[...]]` references.

### `govctl migrate` vs the `/migrate` Skill

|            | `govctl migrate`                                    | `/migrate` skill                                      |
| ---------- | --------------------------------------------------- | ----------------------------------------------------- |
| **What**   | Upgrade existing govctl artifacts to current format | Adopt govctl in an existing project                   |
| **When**   | After updating govctl version                       | When starting governance in a brownfield repo         |
| **Effect** | Rewrites TOML files in `gov/` and syncs schemas     | Discovers decisions, backfills ADRs, annotates source |
| **Risk**   | Low — transactional, reversible                     | Medium — requires human review of generated ADRs      |

Run `govctl migrate` for supported schema upgrades and bundled-file synchronization. Schema versions below 3 require migration with a compatible earlier govctl version before upgrading. Use the `/migrate` skill when bringing a project under governance for the first time.

## Canonical Edit Surface

Editable artifact fields use a unified path-based edit interface:

Quote every path containing brackets so shells such as zsh do not expand it as
a glob. For rich text containing backticks, `$()`, or other shell syntax, use
`--stdin` so the shell does not interpret the value.

```bash
# Set a scalar value
govctl rfc edit RFC-0010 title --set "Updated title"

# Add to an array
govctl adr edit ADR-0003 refs --add RFC-0010

# Replace a scalar list item in place
govctl rfc edit RFC-0010 "owners[0]" --set "@new-owner"

# Correct criterion text and optionally its category
govctl work edit WI-2026-01-17-001 "acceptance_criteria[0]" --set "fix: Handle edge case"

# Remove by index
govctl work edit WI-2026-01-17-001 "acceptance_criteria[0]" --remove

# Tick checklist items
govctl adr edit ADR-0003 "alternatives[0]" --tick accepted
govctl work edit WI-2026-01-17-001 "acceptance_criteria[0]" --tick done
```

Nested object fields use dot-delimited paths:

```bash
govctl adr edit ADR-0003 decision --set "We will use Redis"
govctl adr edit ADR-0003 "alternatives[0].pros" --add "Low latency"
govctl work edit WI-2026-01-17-001 "acceptance_criteria[0].text" --set "Literal criterion text"
govctl work edit WI-2026-01-17-001 "acceptance_criteria[0].category" --set fixed
```

## CLI Self-Description

govctl provides a machine-readable command catalog:

```bash
govctl describe
govctl describe --context   # Adds actionable project state and read-only next commands
```

The versioned JSON describes the command grammar compiled into the running
binary. Context mode reports complete lifecycle counts but enumerates only
non-terminal RFCs, ADRs, work items, and loops, so historical records do not
inflate an agent's working context. Workflow policy remains in the RFCs and
installed skills.

## Next Steps

- [Working with RFCs](./rfcs.md) — Full RFC lifecycle
- [Working with ADRs](./adrs.md) — Decision records
- [Working with Work Items](./work-items.md) — Task tracking
- [Validation & Rendering](./validation.md) — Quality gates, guards, tags, and more
