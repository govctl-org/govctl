# Getting Started

Requires **Rust 1.96+**.

## Installation & Completions

```bash
cargo install govctl                        # From crates.io (includes TUI by default)
cargo install govctl --no-default-features  # Without TUI
cargo binstall govctl                       # Prebuilt binary (requires cargo-binstall)
govctl completions bash                     # Also supports: zsh, fish, powershell
```

## Quick Walkthrough

```bash
govctl init                                        # Creates gov/ (config, rfc, adr, work, guard, conformance, schema, templates)
govctl rfc new "Feature Title"
govctl clause new RFC-0001:C-SCOPE "Scope" -s "Specification" -k normative
govctl clause edit RFC-0001:C-SCOPE text --set "The feature MUST do X."
govctl rfc show RFC-0001                           # Styled markdown (--history for deprecated/superseded bodies)
govctl check                                       # Validate schemas, phases, refs, tags, and source scans
govctl render                                      # Render Markdown projections into docs/
```

See [Recommended Workflows](./recommended-workflows.md) for how RFCs, ADRs, Work Items, loops, and guards fit together.

## Search & Output Formats

`govctl search` queries RFCs, clauses, ADRs, work items, guards, and conformance cases using a disposable FTS5 index under `.govctl/` (`--reindex` rebuilds):

```bash
govctl search "schema migration" --type rfc --type adr -n 5
govctl search RFC-0002 --output json    # Match rows with edit path, index, and line
govctl rfc list --output yaml           # list: table (TTY) | json (piped) | yaml
govctl rfc get RFC-0002 phase           # get field: plain (default) | json | yaml; whole resource adds table | toml
```

Human `show` hides deprecated/superseded bodies by default; pass `--history` for complete prose. Structured `-o json|yaml|toml` and `render` are always complete.

## Interactive TUI

```bash
govctl tui
```

Read-only cockpit with overview, artifact lists, wide-screen live preview (`>= 120` cols; `>= 150` for search), search, loop DAGs, guards, releases, tags, and background `check` diagnostics. Supports mouse clicks (tabs, rows, double-click/re-click to open) and scroll wheel.

| Key                                                 | Action                                                                                         |
| --------------------------------------------------- | ---------------------------------------------------------------------------------------------- |
| `0` / `1`–`9`                                       | Dashboard / jump to RFC, Clause, ADR, Work, Guard, Search, Loop, Diagnostics, Release          |
| `r`/`c`/`a`/`w`/`g`/`x`/`s`/`l`/`d`/`t`             | Dashboard shortcuts (`x`: Conformance Cases, `t`: Tags)                                        |
| `R` / `P` / `J`,`K` / `[`,`]`                       | Reload from disk / toggle preview pane / scroll preview / prev & next sibling in detail        |
| `j`/`k`/`↑`/`↓`, `g`/`G`/`Home`/`End`, `Ctrl+d`/`u` | Navigate lists, RFC clauses, loop DAGs, and scroll text details (`PageDown`/`Up`, `Space`/`b`) |
| `Enter`/`l`/`→`, `Esc`, `h`/`←`/`Backspace`         | Open or submit / back or cancel input (+ clear filter) / back (non-input)                      |
| `/` / `e` / `n`,`p` / `?` / `q`                     | Filter or search / edit search query / next & prev match / help / quit                         |

## Releases & Migration

```bash
govctl release 0.2.0 [--date YYYY-MM-DD]   # Collect unreleased done work items into gov/releases.toml
govctl release undo 0.2.0                  # Undo newest release only (keeps items done; leaves git/CHANGELOG untouched)
govctl migrate                             # Upgrade existing govctl TOML files & schemas (v3–v7)
```

Use `govctl migrate` for format upgrades; use the `/migrate` agent skill for adopting `govctl` in a brownfield repo.

## Canonical Edit Surface

All editable fields use path-based `edit` (quote bracketed paths in shells; use `--stdin` for backticks/`$()`):

```bash
govctl rfc edit RFC-0010 title --set "Updated title"
govctl adr edit ADR-0003 refs --add RFC-0010
govctl rfc edit RFC-0010 "owners[0]" --set "@new-owner"
govctl work edit WI-2026-01-17-001 "acceptance_criteria[0]" --set "fix: Handle edge case"
govctl work edit WI-2026-01-17-001 "acceptance_criteria[0]" --tick done
govctl work edit WI-2026-01-17-001 "acceptance_criteria[0]" --remove
govctl adr edit ADR-0003 "alternatives[0].pros" --add "Low latency"
```

Machine-readable CLI grammar and actionable project state: `govctl describe [--context]`.

## Next Steps

[RFCs](./rfcs.md) · [ADRs](./adrs.md) · [Work Items](./work-items.md) · [Validation & Rendering](./validation.md) · [Parallel Workspaces](./parallel-workspaces.md) · [Cross-Project References](./cross-project-references.md)
