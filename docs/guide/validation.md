# Validation & Rendering

## Validation & Source Scanning

```bash
govctl check              # Exit 0 on pass, 1 on errors (schemas, phases, refs, tags, source scans)
govctl check --fix        # Rewrite bare artifact IDs (W0112) to [[ID]] (--dry-run previews)
```

Promote chosen warnings to errors in `gov/config.toml`:

```toml
[check.severity]
W0112 = "error"
```

Enable source scanning for `[[artifact-id]]` and peer `[[<alias>::<artifact-id>]]` comments:

```toml
[source_scan]
enabled = true
include = ["src/**/*.rs"]
```

`include` uses gitignore semantics; `.gitignore` gives baseline exclusions and `.govignore` overrides them (including `!` re-inclusions). Custom `source_scan.pattern` overrides must return the target ID in capture group 1. Source scanning is opt-in (`enabled = false` by default) and reports diagnostics only; peer links in rendered artifact prose use `docs_url` when valid. See [Cross-Project References](./cross-project-references.md).

## Controlled-Vocabulary Tags

Tags must be registered in `gov/config.toml` before use. Schema v7 adds faceted tags (such as `priority:p0`–`p3`; new projects get a single-value `priority` facet):

```bash
govctl tag list
govctl tag new caching
govctl tag new area:storage --single             # Declare facet (--single: at most one value per artifact)
govctl tag delete caching                        # Fails if still in use
govctl work edit WI-2026-01-01-001 tags --add priority:p0
govctl work list --tag priority:p0,priority:p1 --sort priority --group area
```

### Tracker Links, External Facets & Export/Import

```bash
govctl work edit WI-2026-01-01-001 links --add https://github.com/org/repo/issues/42
govctl export -o json                            # Versioned read-only snapshot (RFC-0011)
govctl import changes.json [--dry-run]           # Atomic update for links & managed_by="external" facets
```

Facets declared `managed_by = "external"` in `gov/config.toml` are owned by an external adapter and updated via `govctl import`.

## Verification Guards

Guards (`gov/guard/GUARD-*.toml`) are non-interactive commands run from the project root before Work Items close:

```bash
govctl guard new "My Lint Check"
govctl guard edit GUARD-MY-LINT command --set "npm run lint"
govctl guard edit GUARD-MY-LINT timeout_secs --set 60
govctl guard list | show GUARD-MY-LINT | delete GUARD-MY-LINT
govctl verify [GUARD-ID...] [--work WI-ID]       # Run guards without closing a Work Item
```

Configure project-wide baseline guards in `gov/config.toml`:

```toml
[verification]
enabled = true
default_guards = ["GUARD-GOVCTL-CHECK"]
```

### Per-Work-Item Guards

Keep `default_guards` fast and universal (needed even by doc-only items). Attach heavier or domain-specific guards per Work Item via `verification.required_guards`, or record an audited exception via `govctl work waive <WI-ID> <GUARD-ID> --reason "..."` (if waivers repeat, narrow the guard's scope). See [Working with Work Items](./work-items.md#per-work-item-guards) for pass records.

## Rendering & Viewing

```bash
govctl render [rfc|adr|work|changelog|all]       # Write SHA-256 signed Markdown projections to docs/
govctl rfc|adr|work render <ID>                  # Render one artifact
govctl rfc|adr|work|clause show <ID> [--history] # Styled Markdown to stdout (no files written)
govctl status                                    # Project counts, active work, and local state paths
govctl self-update [--check]                     # Update binary from GitHub Releases (uses GITHUB_TOKEN if set)
```

## Agent Integration

Install or refresh user-scoped skills, hooks, and reviewer agents through the client's native plugin mechanism (restart your session afterward):

```bash
govctl agent doctor all
govctl agent install claude|codex
govctl agent update all
```

Hooks inject compact active-work/loop context only in governed repos and advise (never block) CLI usage over direct edits. For project-local or custom-directory copies instead of a native plugin, use `govctl init-skills [--client claude|codex|agents] [--dir <path>]`.

## Schema Migration & Unloadable Files

```bash
govctl migrate [--dry-run]                       # Transactional format/schema upgrade (schemas v3–v7)
```

- **v5 -> v6:** renames ADR, Work Item, and Guard files to `{id}.toml` (run with few open branches).
- **v6 -> v7:** enables faceted tags, tracker `links`, and `export`/`import` without rewriting existing artifacts.
- Schemas below v3 require an earlier `govctl` version first; legacy JSON RFC/clause storage is rejected. Use the `/migrate` skill (not `govctl migrate`) to adopt governance in a brownfield repo.
- **Unloadable files:** `govctl check` reports every broken file and keeps validating the rest; commands requiring a complete kind (list/render/release/delete) refuse and name every broken file; `status` and `tui` open on what loads and list broken files (`status` exits non-zero).
