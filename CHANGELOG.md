# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

Release entries are curated summaries for readers. Work item traceability remains in
`gov/releases.toml`.

## [Unreleased]

### Added

- CI runs the full test suite on windows-latest (WI-2026-12-03-003)
- facet tags are declared under [tags.facets], validated by check, and rejected with a migrate hint in schema version 6 projects (WI-2026-12-03-004)
- tag new and tag delete manage facet values, and tag list shows them with usage counts (WI-2026-12-03-004)
- adding a value of a single-value facet replaces the old value, and tags --remove <facet> removes every value (WI-2026-12-03-004)
- values of one facet are alternatives in tag filters (WI-2026-12-03-004)
- new accepts --tag on every taggable resource (WI-2026-12-03-004)
- init writes a priority facet into new projects (WI-2026-12-03-004)
- list --sort-by and --group-by, and status --group-by, by facet and by owner (WI-2026-12-03-004)
- every artifact kind can carry links with url, kind, and optional label, validated by check and rejected in schema version 6 projects (WI-2026-12-03-005)
- links --add, links[N].kind and links[N].label --set, and links --remove edit links, and show displays them (WI-2026-12-03-005)
- govctl export -o json writes format_version 1 and every artifact's governed fields without writing files or taking the lock (WI-2026-12-03-005)
- export fails and names every unloadable file (WI-2026-12-03-005)
- a facet declaration may set managed_by to local or external, and check rejects any other value (WI-2026-12-03-006)
- ordinary tag edits and new --tag fail for external facets with a message that the tracker manages them (WI-2026-12-03-006)
- govctl external apply applies an adapter change file of external facet values and links all or nothing, with --dry-run (WI-2026-12-03-006)
- external apply rejects an unsupported format_version, unknown artifacts, non-external facets, invalid values, and results that would not validate, without writing (WI-2026-12-03-006)
- govctl apply reads a TOML or JSON batch file, or standard input with --format, validated by a bundled JSON Schema (WI-2026-12-04-001)
- each operation runs an existing new, edit, or lifecycle command with its arguments by name, and later operations see earlier changes (WI-2026-12-04-001)
- labels on new operations stand for the created IDs in later operations (WI-2026-12-04-001)
- a failing operation or a validation error leaves governed files unchanged and is reported (WI-2026-12-04-001)
- operations that would run verification guards are rejected (WI-2026-12-04-001)
- --dry-run writes nothing, and -o json reports created labels and changed artifacts (WI-2026-12-04-001)
- [check.severity] in gov/config.toml raises chosen warning codes to errors, and invalid keys or values are rejected (WI-2026-12-04-002)
- govctl check --fix rewrites bare artifact IDs reported as W0112 into [[ID]] references, all or nothing, with --dry-run (WI-2026-12-04-002)
- govctl verify GUARD... --work WI --record records only the selected guards, rejecting guards outside the effective set (WI-2026-12-05-001)
- govctl work move WI done accepts repeated --evidence, satisfied when the records share work_id and revision, do not overlap, and together cover the effective guard set (WI-2026-12-05-001)
- <resource> rename <id> [<new-id>] moves the artifact to its new ID and rewrites references in governed artifacts and configuration, all or nothing, with --dry-run (WI-2026-12-05-004)
- without a new ID, RFCs, ADRs, and Work Items get the next ID as new would; invalid or taken IDs are rejected (WI-2026-12-05-004)
- a reference in text that cannot be edited refuses the rename; source references are reported, not rewritten (WI-2026-12-05-004)
- --client agents installs skills into .agents/skills and says no agents were installed (WI-2026-12-05-005)
- ADR records the changelog virtual-view exception to the edit-ops SSOT with rationale and revisit trigger (WI-2026-12-06-001)
- keyboard UX upgrades (global 0-9 view switch, detail g/G/Home/End/Space/b/[/], h/l navigation, search paging + field/line column) reflected in footer and help (WI-2026-12-06-004)
- wide-screen live detail preview split pane on list views with automatic narrow-screen fallback and P toggle (WI-2026-12-06-004)

### Changed

- ADR lifecycle commands and edit, get, and show commands resolve an artifact argument only when it equals the artifact's ID (WI-2026-12-02-008)
- work move accepts an exact Work Item ID or a path to a Work Item file, and no longer matches part of a file name (WI-2026-12-02-008)
- one helper decides whether a directory entry is an artifact file (WI-2026-12-03-002)
- displayed governance paths use / as the separator on every platform (WI-2026-12-03-003)
- schema version 7 is current, and schema version 6 projects keep working without migrating (WI-2026-12-03-004)
- govctl import replaces govctl external apply with the same contract and restrictions (WI-2026-12-05-002)
- C-GLOBAL-COMMANDS lists export, import, claim, and tui (WI-2026-12-05-002)
- init-skills takes --client <claude|codex|agents> instead of --format (WI-2026-12-05-005)
- --client codex installs skills into .agents/skills and agents into .codex/agents, and reports a leftover .codex/skills (WI-2026-12-05-005)
- a match in a list field element exposes the 0-based index and the field is the edit path of the artifact (WI-2026-12-05-006)
- JSON output exposes kind, id, title, path, field, score, snippet plus index and line where applicable (WI-2026-12-05-006)
- results are ordered by BM25-style relevance with exact-ID rows ahead and lexicographic ties, plain output deduplicates artifact IDs (WI-2026-12-05-006)
- C-LIFECYCLE-VERBS specifies coherent changelog read access (bare = current entry, indexed = any entry, all members readable; writes bare-only) (WI-2026-12-06-001)
- remove duplicate src/assets/conformance.schema.json, deduplicate edit/tags loaders, reuse with_file_transaction in import, and clean up apply.rs (WI-2026-12-06-002)
- cache compiled JSON Schema validators and optimize search query statement preparation and line probing (WI-2026-12-06-002)
- mark retired E0405/E0406 codes, fix misplaced lock.rs doc comment, and hoist SQL prepares outside kind loops (WI-2026-12-06-003)
- TUI event loop is event-driven with event coalescing, resize handling, and mouse wheel support (zero idle redraw) (WI-2026-12-06-004)
- detail views cache rendered ratatui Text and wrapped line counts per (view, width) so scrolling does not re-run markdown or syntax highlighting (WI-2026-12-06-004)
- check diagnostics load asynchronously in the background after opening the TUI and R reloads project state (WI-2026-12-06-004)

### Removed

- treating any hyphenated argument as a Work Item in edit commands (WI-2026-12-02-008)

### Fixed

- when the first hard link of a migration rename fails because the file system does not support or allow hard links, govctl migrate reports that cause, states that it stopped before renaming the file, and names the remedies (WI-2026-12-03-001)
- commands that scan artifact directories ignore files whose name begins with a dot, including AppleDouble `._*.toml` files (WI-2026-12-03-002)
- the test suite passes on Windows (WI-2026-12-03-003)
- guards run on Windows with the bash found on PATH, and a missing bash is reported as such (WI-2026-12-03-003)
- on Windows, paths in diagnostic locations and status omit the extended-length `\\?\` prefix (WI-2026-12-03-003)
- changelog.version and changelog.date bare reads work consistently with indexed reads; indexed writes remain rejected (WI-2026-12-06-001)
- ensure_removal_keeps_external_values skips loading artifacts for non-tags fields and propagates tag lookup errors (WI-2026-12-06-002)
- cargo check --no-default-features --all-targets compiles cleanly with zero warnings (WI-2026-12-06-002)
- check --fix wraps bare IDs followed by a colon unless part of a Clause ID (WI-2026-12-06-002)
- rename reuses artifact_kind ID grammar and updates RFC signatures structurally via toml_edit (WI-2026-12-06-002)
- init-skills --force reports newly created files as Created rather than Updated (WI-2026-12-06-002)
- pass_record strips CR on jj paths and guards git diff against leading-dash revisions (WI-2026-12-06-002)
- terminal_md tests avoid unsafe concurrent std::env::set_var (WI-2026-12-06-002)
- artifact_catalog reads file metadata through staging::metadata so newly staged batch artifacts work (WI-2026-12-06-003)
- all project_root call sites reuse Config::project_root so relative gov_root never yields an empty path (WI-2026-12-06-003)
- local_index::open_database sets busy_timeout and catalog/search schema init avoids writing meta when version already matches (WI-2026-12-06-003)
- with_file_transaction restores raw bytes without requiring UTF-8 conversion (WI-2026-12-06-003)
- terminate_guard_process_group skips sleep and SIGKILL when SIGTERM finds no remaining process group (WI-2026-12-06-003)

## [0.23.0] - 2026-12-02

0.23.0 names every ADR, Work Item, and Guard file by its ID, so editing a
title never renames a file, and stops commands from silently skipping
artifact files they cannot load. It also adds Work Item owners, guard
waivers, pass records for closing Work Items without rerunning guards, and
`govctl render --check`.

**Upgrade note:** this release introduces project schema version 6. Commands
that load a project, except `govctl migrate`, refuse a schema 5 project until
you run `govctl migrate` once; project-independent commands such as
`completions` and `self-update` are unaffected. The migration renames each ADR, Work Item, and Guard
file to `{id}.toml` without changing its content; `govctl migrate --dry-run`
lists the renames first. Migrate when few branches are open: a branch that
still edits a file under its old name meets the rename at merge time. If you
already ran a pre-release build that moved your project to schema 6, rename
any Guard file that `govctl check` reports to `{id}.toml` by hand.

### Added

- Project schema version 6: `adr new`, `work new`, and `guard new` write
  `{id}.toml` and refuse to overwrite an existing entry; `govctl check`
  rejects a file whose name differs from its ID; `govctl migrate` renames
  existing files, failing without changes if a file cannot be loaded, an ID
  repeats, or a target name is taken. (WI-2026-12-01-001, WI-2026-12-02-006)
- Work Items can record owners, and `govctl work list --owner` filters by
  them. (WI-2026-11-10-003)
- `govctl work waive` records a waiver for a required Guard with a reason.
  (WI-2026-10-30-001)
- `govctl verify --work <ID> --record <path>` writes a pass record, and
  `govctl work move <ID> done` can close the Work Item from that record
  without rerunning its guards while the checkout still matches the recorded
  commit. (WI-2026-11-10-004)
- `govctl work move <ID> done --dry-run` previews closure: it checks the
  acceptance criteria and guard references and names the guards that would
  run, without running them. (WI-2026-11-11-001)
- `govctl render --check` compares projections with the files on disk,
  reports every missing or different one, and writes nothing.
  (WI-2026-11-29-001)
- `govctl claim prune` releases expired claims whose workspace no longer
  exists, and `govctl loop prune` completes loops whose Work Items are all
  closed; `govctl status` warns about both and about a leftover
  `gov/.govctl.lock`. (WI-2026-11-28-001)

### Changed

- **Unloadable artifact files are no longer skipped silently.** A command
  that needs every artifact of a kind (listing or rendering that kind,
  releasing, numbering, deletion checks) fails while any file of that kind
  cannot be read or parsed, and names every such file. `govctl check`
  reports each one and keeps validating the rest; `govctl status` and
  `govctl tui` still open on what loads and name the rest, and `status` exits
  non-zero. Lists of other kinds, search, showing single artifacts, and
  creating artifacts keep working. (WI-2026-12-02-003, WI-2026-12-02-004,
  WI-2026-12-02-007)
- `govctl work new` writes only the new ID to standard output, so scripts can
  capture it; the human report goes to standard error. (WI-2026-11-10-001)
- Updating a Work Item preserves the comments and fields the command does not
  change. (WI-2026-11-10-002)
- `check`, `init`, and `migrate` accept local-state paths that version control
  already ignores. (WI-2026-10-18-001)
- Reference scanning accepts only ASCII digits in artifact IDs, matching the
  bundled JSON Schemas. (WI-2026-12-02-002)
- Internal consolidation with no behavior change: one artifact-kind type and
  one ID grammar, diagnostic codes derived from their names, and single
  sources for the config location and path display. (WI-2026-12-02-001,
  WI-2026-12-02-002, WI-2026-12-02-005)

### Fixed

- `govctl check` reports every unloadable Conformance Case, RFC, and Clause
  file instead of stopping at the first. (WI-2026-12-02-003,
  WI-2026-12-02-004)
- `govctl search` returns results for loadable artifacts when another
  artifact fails to load, reports the skipped one, and drops an artifact from
  the index once it stops loading. (WI-2026-11-17-001)
- A tracked file inside the local-state directory no longer hides a missing
  ignore rule, and `migrate` does not add a duplicate one.
  (WI-2026-10-18-001, WI-2026-10-18-002)

## [0.22.0] - 2026-10-09

0.22.0 makes govctl's local state easy to find and keeps it out of `gov/`.
`govctl status` gains a **Local State** section that shows where this
workspace keeps its state and where the clone-shared coordination registry
lives. The gov-root write lock moves from `gov/.govctl.lock` to
`.govctl/gov.lock`, so `gov/` holds only governed artifacts.

**Upgrade note:** until every agent and tool that writes to a project runs
0.22.0, older and newer processes lock different files and do not wait for
each other, so upgrade them together. govctl no longer uses or deletes
`gov/.govctl.lock`; once every writer is upgraded, delete that file by hand.

### Added

- `govctl status` shows a Local State section: the workspace's `.govctl/`
  directory, the write lock, and the clone-shared registry path, or why the
  registry is not applicable (no version control) or unavailable.
  (WI-2026-10-09-001)

### Changed

- Write commands lock `.govctl/gov.lock`, creating `.govctl/` when it is
  missing, and no longer create a lock file under `gov/`. (WI-2026-10-09-002)
- The detach skill lists the clone-shared registry as a path outside the
  project that needs separate approval before removal. (WI-2026-10-09-001)

## [0.21.0] - 2026-10-01

0.21.0 runs verification guards in a non-login shell. Guards previously ran
under `bash -lc`, which re-read `/etc/profile` and the user's bash profile, so
`PATH` could be reordered (for example by macOS `path_helper`) and variables
overridden. A guard could then use a different `python`, `cargo`, or `node`
than the active virtualenv, Nix shell, or CI job. This is a breaking change for
guards that relied on profile files to find their tools: provide that setup in
the environment that runs govctl, or source it in the guard command.

### Fixed

- Guard commands inherit the invoking process environment unchanged: a
  caller-prepended `PATH` entry stays first, and login-shell and user profile
  startup files are no longer loaded. (WI-2026-10-01-001)

## [0.20.3] - 2026-09-27

0.20.3 fixes trunk-scope enforcement in jj repositories whose workspaces were
created before jj 0.38. Those workspaces record no root path, so govctl could
not recognize the current workspace: `release`, `release undo`, and `migrate`
warned that enforcement was inactive (W0114) everywhere, including the
`default` primary workspace, and ran even from secondary workspaces.

### Fixed

- Trunk-scoped commands recognize the current jj workspace when jj recorded no
  root path for it: they run without a warning in the primary workspace and
  refuse in a secondary one, naming the primary workspace even when its root
  path is unrecorded. A stale root path no longer identifies the wrong
  workspace. (WI-2026-09-26-001)
- The W0114 warning states why the primary workspace cannot be determined and
  gives a matching hint. It suggests setting `workspace.primary` only when no
  jj workspace has the configured or default primary name.
  (WI-2026-09-26-002)

## [0.20.2] - 2026-09-24

0.20.2 stops agents from over-specifying implementation in RFCs and ADRs.
Agent-written ADRs fixed low-level choices before coding could supply evidence,
and RFCs described internal procedure as prose pseudo-code; implementing agents
then followed those details into defective code. The bundled skills and
reviewer agents now keep both artifacts at the level of behavior and early
decisions, and their text is about a quarter shorter.

### Fixed

- rfc-writer and rfc-reviewer treat internal procedure and unobservable
  ordering in RFC Clauses as defects. (WI-2026-09-24-001)
- adr-writer and adr-reviewer limit ADRs to decisions that must be settled
  before implementation and flag premature low-level choices.
  (WI-2026-09-24-001)
- gov, discuss, and compliance-checker bind implementation only to what RFCs
  and ADRs state. (WI-2026-09-24-001)
- rfc-writer no longer suggests ADR references from RFCs, which the reference
  hierarchy forbids. (WI-2026-09-24-001)

## [0.20.1] - 2026-09-16

0.20.1 stops agents from fabricating ADR alternatives. The ADR-0042 gate
thresholds required a rejected alternative even for genuinely uncontested
decisions, which produced bloated ADRs full of straw options. ADR-0063
supersedes ADR-0042 and relaxes both gates.

### Changed

- Writing an ADR `decision` is blocked only when no alternatives exist, not
  when fewer than two exist or none is rejected. (WI-2026-09-16-001)
- `govctl adr accept` requires at least one accepted alternative and requires
  a rejected alternative only when two or more alternatives exist.
  (WI-2026-09-16-001)

### Fixed

- The adr-writer skill no longer demands at least one rejected option, treats
  bloat as a defect, and the adr-reviewer flags fabricated or quota-filling
  alternatives instead of requiring them.
- The wi-writer skill bans forward references to symbols that do not yet
  exist, and the wi-reviewer flags them, so work items describe planned
  concepts by role rather than by planned identifier.

## [0.20.0] - 2026-09-08

0.20.0 implements RFC-0010: multi-workspace coordination for parallel agents.
Repositories that drive agents in separate git worktrees or jj workspaces of one
clone now share a coordination registry living in VCS-shared storage, while
governance content stays versioned with the branch. Single-checkout and
non-version-controlled projects behave exactly as before.

### Added

- Every command is classified as workspace, branch-content, or trunk scoped.
  `govctl release`, `govctl release undo`, and `govctl migrate` are
  trunk-scoped and refuse to run outside the primary workspace, with a
  diagnostic naming it. (WI-2026-09-08-001)
- The primary workspace is detected from git metadata automatically; jj
  projects treat the workspace named `default` as primary and can override it
  with `[workspace] primary = "<name>"` in `gov/config.toml`.
  (WI-2026-09-08-001, WI-2026-09-08-006)
- Artifact creation reserves generated IDs in a per-clone registry, so two
  workspaces can never assign the same RFC, ADR, or work item ID. Allocation
  consults shared version-control history, so IDs of merged or deleted
  artifacts are never reused. (WI-2026-09-08-002)
- `rfc bump`, `finalize`, `advance`, `deprecate`, and `supersede` acquire an
  exclusive claim on every RFC they mutate and fail without mutation when
  another workspace holds a live claim; content edits warn without blocking.
  Claims expire after a configurable inactivity period and can be released or
  taken over with the new `govctl claim list/release/steal` commands, with
  takeovers recorded in an audit trail. (WI-2026-09-08-003)
- `govctl status` lists work items actively claimed by other workspaces in a
  new "Active in Other Workspaces" section; output is unchanged when no other
  workspace is active. (WI-2026-09-08-004)

### Fixed

- Read-only commands never block on the registry lock, and detected registry
  corruption or write failure degrades to single-checkout behavior with a
  warning instead of failing the command. (WI-2026-09-08-005,
  WI-2026-09-08-007)
- The registry works in jj secondary workspaces by following the `.jj/repo`
  pointer file. (WI-2026-09-08-005)
- Reservations are pruned only once the artifact is witnessed in shared
  version-control history, closing an ID-reuse window for unmerged deletions.
  (WI-2026-09-08-005)
- Bare-repo and nested VCS layouts resolve workspace detection toward a
  warning instead of silently misidentifying the primary workspace.
  (WI-2026-09-08-005)
- Registry edge cases: claim steal records its audit event only after the
  transfer succeeds, corrupt reservations are quarantined aside once instead
  of degrading every later allocation, and a failed supersede releases the
  claims it already acquired. (WI-2026-09-08-008)

## [0.19.2] - 2026-09-06

0.19.2 keeps directories that are not governed by govctl clean. Read-only
commands no longer leave local state behind or pretend an ungoverned
directory is an empty governed project.

### Fixed

- `govctl status` outside a governed project now exits non-zero with a
  diagnostic stating that no govctl project was found, instead of printing
  a zeroed dashboard. (WI-2026-09-06-001)
- `govctl search` and the `<resource> show` commands no longer create
  `.govctl/` local index state outside a governed project. (WI-2026-09-06-001)

## [0.19.1] - 2026-08-24

0.19.1 keeps loop round evidence when `loop run` is retried after a partial
open. A stale `current_round` no longer causes the next open to replace an
existing round artifact.

### Fixed

- `govctl loop run` does not overwrite `rounds/round-NNN.toml` when that file
  already exists and `loop.current_round` has not recorded it. An open or
  submitted artifact is resumed by updating loop state only; a closed or
  invalid artifact is rejected without mutation.

## [0.19.0] - 2026-08-02

0.19.0 makes acceptance-criterion corrections direct and state-preserving.
Agents can replace an indexed criterion without reconstructing its checklist
state, while copyable examples now avoid common shell-expansion traps.

### Added

- `govctl work edit <ID> "acceptance_criteria[N]" --set <value>` replaces a
  criterion in place. Recognized prefixes update its changelog category; plain
  or unrecognized-prefix input updates only its text. Checklist status is
  preserved in both cases.

### Changed

- CLI help, user guides, and bundled agent guidance quote indexed edit paths to
  prevent shell glob expansion and recommend `--stdin` for rich text containing
  shell-sensitive syntax.

## [0.18.0] - 2026-07-31

0.18.0 makes govctl's agent integration a first-class, user-scoped feature.
Codex and Claude can now install the same governed workflows through their
native plugin systems while retaining client-specific agent definitions and
hook protocols.

### Added

- `govctl agent doctor|install|update <codex|claude|all>` checks runtime
  readiness and manages the bundled integration without requiring an initialized
  govctl project.
- Native plugin bundles install shared skills and hooks for Codex and Claude,
  alongside Claude Markdown agents and standalone Codex TOML reviewer roles.
- Session-start hooks provide bounded active-work and loop context inside
  governed projects, remain silent elsewhere, and offer recovery guidance for
  invalid governance state.

### Changed

- Codex reviewer roles follow the current custom-agent contract and apply
  read-only execution constraints to review-only roles.
- Workflow skills name exact reviewer agent types where deterministic delegation
  matters.
- Claude and Codex use runtime-specific hook manifests and protocol adapters
  while sharing the same governance semantics.
- Direct lifecycle-artifact edits receive non-blocking guidance toward canonical
  govctl commands. Hooks do not repeat project-wide validation after edits or at
  session stop.

### Fixed

- Codex-format installation resolves the format-implied `.codex` directory when
  no explicit destination is configured.
- Session-start context retains usable project state alongside non-fatal Work
  Item warnings.
- Hook path handling now supports relative project discovery, filesystem roots,
  CRLF patch headers, and trailing whitespace.
- Shell completions expose public agent-management commands without leaking the
  internal hook adapter.

## [0.17.0] - 2026-07-30

0.17.0 makes source-reference scanning scale with repository shape by pruning
excluded paths during traversal, and replaces platform-specific release builds
with one validated Zig pipeline for six canonical targets. Governance-specific
ignore rules, precise diagnostics, and compatibility packaging keep both large
repositories and existing pre-1.0 installations on a direct upgrade path.

### Changed

- Source scanning now walks the project root using `source_scan.include` as its
  positive domain, project `.gitignore` files as baseline exclusions, and
  higher-priority `.govignore` files for governance-specific exclusions and
  re-inclusions.
- Custom `source_scan.pattern` expressions now use one validated contract:
  capture group 1 must produce a non-empty artifact ID for every match.
- Unknown and outdated source references now report normalized
  `path:line:byte-column` locations in deterministic order.
- Release binaries are built in one pinned Zig environment for x86_64 and ARM64
  Linux, macOS, and Windows targets, then exercised on matching native runners
  before publication.
- Linux releases now use static musl binaries. Windows releases use GNU on
  x86_64 and gnullvm on ARM64, while cargo-binstall maps Windows hosts to the
  corresponding canonical archive.

### Fixed

- Excluded directories are pruned before their contents are visited, avoiding
  the previous cost of walking large generated or dependency trees and
  filtering them afterward.
- Git metadata directories are pruned before traversal, so source scanning does
  not enumerate repository object storage.
- Source scanning no longer silently skips invalid include or ignore rules,
  traversal failures, unreadable or undecodable selected files, or malformed
  reference captures. Duplicate diagnostics for the same occurrence are
  collapsed.
- Invalid pattern matches in governed text retain field and occurrence
  positions instead of collapsing distinct diagnostics.
- Bundled-schema freshness checks and RFC content signatures now treat LF and
  CRLF source text consistently across platforms.
- Schema migration now preserves comments and unrelated formatting in
  `gov/config.toml` while applying required field changes.
- Self-update API requests use `GITHUB_TOKEN` when available, avoiding
  unauthenticated GitHub rate limits in automated environments.

### Security

- Cross-platform release smoke jobs now use read-only repository permissions
  and discard checkout credentials after fetching source.

### Upgrade Notes

- Project schema version 5 removes `source_scan.exclude`. Run `govctl migrate`
  from schema version 4; existing entries are converted, in order, into root
  `.govignore` rules.
- `.govignore` follows normal gitignore ordering and `!` re-inclusion semantics
  and takes precedence over `.gitignore`. Re-including a descendant requires
  re-including each excluded parent directory.
- Every remaining 0.x release publishes legacy Linux GNU and Windows MSVC asset
  aliases containing the canonical binary, so older self-update clients can
  cross the target transition. These aliases end at `1.0.0`, including its
  prereleases.

## [0.16.0] - 2026-07-29

0.16.0 makes indexed scalar-list editing uniform across the canonical `edit`
surface and closes validation gaps discovered while exercising that contract.

### Changed

- Canonical scalar-list items can now be replaced in place with
  `<list-path>[<index>] --set <value>`. Replacement preserves list length and
  position; structured list items still require an explicitly listed child
  path.
- RFC changelog categories and Work Item required Guards now support the same
  indexed replacement model as owners, references, tags, notes, and ADR
  pros/cons.
- The edit capability build now rejects mutable nested scalar-list definitions
  that omit indexed replacement support.

### Fixed

- Fixed indexed replacement for Work Item notes and other nested scalar lists;
  these paths previously passed command planning but failed during mutation.
- Indexed tag replacement now rejects unregistered values before writing the
  artifact, matching the validation applied by `--add`.

## [0.15.0] - 2026-07-27

0.15.0 introduces first-class Conformance Cases for tracing versioned RFC
requirements to project-owned scenarios and reusable verification guards. It
also establishes a canonical-only compatibility baseline ahead of 1.0, adds
low-noise agent introspection, and refreshes the read-only governance TUI.

### Added

- Added `conformance` as a first-class resource with `new`, `list`, `get`,
  `show`, `edit`, and `delete` commands. Cases declare a stable relationship
  between versioned RFC Clauses, project scenarios, and reusable Guards without
  becoming normative authority or a test runner.
- Added `govctl conformance trace` with deterministic table and JSON output,
  requirement and Guard filters, and provisional, candidate, current, and stale
  applicability states.
- Added project schema version 4 for Conformance Case storage and validation,
  including transactional migration from schema version 3.
- Integrated Conformance Cases into validation, search, tags, status, command
  discovery, shell completion, and the TUI.
- Added repository-owned Conformance Cases that exercise the traceability model
  against representative govctl integration scenarios.

### Changed

- `govctl describe` now emits versioned, parser-owned command metadata and can
  include concise actionable project context with `--context`.
- Bundled skills and reviewer agents now use compact policy-and-discovery
  guidance. Heavyweight Guards are selected per Work Item unless they are truly
  universal project defaults.
- Misrouted Clause operations now fail with the corresponding canonical
  `govctl clause` command instead of leaving agents to guess the namespace.
- The TUI now presents aligned lifecycle matrices, separate execution and
  diagnostic regions, a dedicated filter strip, stable scroll indicators, and
  consistent wide and narrow layouts.
- Project status now includes rejected ADRs, Verification Guard totals, and
  release totals.

### Removed

- Removed compatibility command aliases, field-path aliases, wire-layout
  prefixes such as `content.`, `govctl.`, and `check.`, and resource-specific
  mutation flags superseded by the canonical `edit` interface.
- Removed legacy flat RFC and Clause TOML readers, ignored legacy fields,
  obsolete migration steps, and pre-schema-3 signature inference.
- Removed the unsupported `govctl adr deprecate` command.

### Fixed

- Project discovery, explicit configuration, and forced initialization no longer
  fall through to an ancestor project when local governance state is incomplete
  or incompatible.
- RFC loading, Clause loading, and amendment signatures now cover every stored
  Clause while rejecting dangling and storage-escaping paths.
- Artifact creation, deletion, migration, and dry-run paths perform equivalent
  validation and preserve prior state when a multi-file operation fails.
- Conformance Case mutations validate the target and direct dependencies
  without making unrelated invalid Cases impossible to repair.
- Invalid edit paths now list valid fields, and unsupported operations identify
  the permitted operations for the addressed path.
- TUI filtering, lifecycle styling, navigation hints, search navigation, and
  narrow-layout rendering now remain consistent across supported resources.

### Security

- RFC and Clause creation and loading reject path traversal and any Clause
  storage that resolves outside its containing RFC directory before mutation.

### Upgrade Notes

- Run `govctl migrate` to upgrade a schema version 3 repository to schema
  version 4, then run `govctl check`.
- Repositories below schema version 3 must first be upgraded with a compatible
  earlier govctl release. Legacy RFC or Clause JSON storage is now rejected
  explicitly instead of being ignored.
- Replace removed mutation aliases and storage-layout paths with
  `govctl <resource> edit <id> <path> <operation>`. Clause operations always use
  the root `govctl clause` namespace.

## [0.14.2] - 2026-07-25

0.14.2 tightens the bundled agent guidance around verification and RFC
amendments.

### Fixed

- Bundled workflows now treat `govctl work move <WI-ID> done` as the final guard
  gate, avoiding an immediate `govctl verify --work <WI-ID>` that would execute
  the same effective guards twice.
- User guides now reserve standalone work-item verification for early feedback,
  diagnosis, or work that will remain active.

### Changed

- The `gov` skill now states the RFC amendment sequence directly: edit sealed
  RFC or Clause content to form an amendment, then bump to release the next
  version in `spec`.

## [0.14.1] - 2026-07-21

0.14.1 removes unnecessary commit churn from the bundled agent workflows.

### Fixed

- Implementation commits may remain traceable to either active or completed
  work items; agents no longer create or reactivate work items solely to make a
  commit.
- Work-item notes, acceptance criteria, and closure are finalized before the
  final implementation commit so the implementation and its governance record
  can be committed together.
- Quick changes keep their work item active until every acceptance criterion is
  satisfied.

## [0.14.0] - 2026-07-21

0.14.0 separates concise current-state views from complete governance history.
Human-readable `show` output no longer presents deprecated or superseded bodies
as current requirements, while explicit history and structured formats preserve
the full record.

### Added

- Added `show --history` for RFCs, ADRs, Clauses, Work Items, and Guards to
  restore complete human-readable history on demand.
- Added complete YAML and TOML structured output alongside JSON for every
  supported `show` resource.

### Changed

- Human-readable `show` now defaults to a current-state projection. Deprecated
  RFCs and superseded ADRs become metadata-only views, while deprecated or
  superseded Clause text is omitted without hiding lifecycle and replacement
  metadata.
- RFC rendering now includes authoritative owners, tags, and supersession
  metadata in one compact metadata block.

### Compatibility

- `render` remains a complete archival projection, and structured `show`
  remains equivalent to complete `get` retrieval. Combining `--history` with a
  structured output format is rejected because structured output is already
  complete.

## [0.13.0] - 2026-07-20

0.13.0 makes each RFC version a single, explicit authoring candidate. It rejects
attempts to bump away from an unsealed `spec` candidate, seals exactly the
content that enters `impl`, and adds a safe way to remove mistaken Clauses before
that boundary.

### Added

- `govctl clause delete` now permits deletion of an unreferenced Clause
  introduced in the current normative `spec` candidate when its `since` version
  matches the RFC version. Clauses inherited from earlier versions still require
  deprecation or supersession.

### Changed

- Version-changing `govctl rfc bump` operations now open the next candidate only
  from a normative RFC in `impl`, `test`, or `stable` with a sealed signature and
  a content amendment. A second version-changing bump from `spec` is rejected.
- Advancing from `spec` to `impl` establishes the current RFC and Clause content
  as the sealed implementation baseline. Candidate edits made during `spec` are
  no longer reported as unversioned amendments.

### Fixed

- Deprecated and superseded Clause output now shows lifecycle status before
  historical normative text, including the direct replacement for superseded
  Clauses.
- Version bumps and later phase transitions now reject missing sealed signatures
  without modifying RFC or pending-Clause state, with guidance to migrate or
  restore the baseline.
- Later phase transitions reject legacy projection signatures with migration
  guidance instead of silently replacing the sealed baseline.
- Clause deletion now detects structured references, inline governance links,
  and supersession edges, reports every referencing artifact, and applies the
  RFC index update and Clause removal transactionally.

### Upgrade Notes

- Workflows that previously issued another version-changing bump while an RFC
  was already in `spec` must now continue editing that candidate and advance it
  to `impl`. Open the following version only after a later content amendment.
- Repositories with an RFC in `impl`, `test`, or `stable` but no trustworthy
  sealed signature must run migration or restore a consistent RFC-and-Clause
  baseline before further lifecycle progression.

## [0.12.0] - 2026-07-16

0.12.0 completes the current-version RFC authoring model. Normative RFCs can be
refined throughout `spec` and sealed on entry to `impl` without a bookkeeping
bump, while current changelog corrections remain version-preserving operations.

### Added

- Added `govctl rfc get <id> changelog` to expose the unique changelog entry
  matching the RFC's current version as a single object.
- Added controlled current-changelog editing for summaries and categorized
  changes without exposing historical entries or lifecycle-owned fields.

### Changed

- RFC and Clause content can now be refined throughout `spec`; advancing to
  `impl` seals the final current-version content as the implementation baseline.
- Version-changing `govctl rfc bump` operations now require normative status.
  Draft RFCs use finalization as their publication boundary, and deprecated RFCs
  remain terminal.
- `govctl rfc bump --change` without a bump level is explicitly changelog-only
  and preserves the RFC version, phase, changelog date, and amendment signature.
- Clause `since` assignment now follows the RFC lifecycle: draft Clauses are
  assigned at finalization, normative `spec` Clauses at creation, and later
  Clauses at the next content-changing bump.

### Fixed

- RFC and Clause edits made during `spec` no longer require an empty follow-up
  bump before the RFC can advance to `impl`.
- Current-changelog operations resolve entries by version and reject missing,
  duplicate, historical, or lifecycle-owned targets without mutation.
- Entering `impl` now rejects unresolved pending Clause versions instead of
  silently rewriting their provenance.
- Failed lifecycle mutations restore governed-file path existence and byte
  content across create, delete, and overwrite operations.

## [0.11.0] - 2026-07-16

0.11.0 makes lifecycle corrections explicit and failure-safe. RFC amendments
restart their implementation lifecycle, unreleased work can be reopened, and an
accidental latest local release cut can be undone without rewriting history.

### Added

- Added `govctl release undo <expected-version>` to retract only the newest
  local release cut, with guarded version matching and rollback-safe writes.
- ADR validation now rejects renderer-owned headings in proposed ADR source and
  reports the conflicting field and heading, including under `--force`.

### Changed

- Content-changing `govctl rfc bump` operations now start the new RFC version at
  `spec`; phase-only, changelog-only, and signature-baseline updates preserve
  the current phase.
- Unreleased `done` Work Items can return to `active`, while Work Items already
  referenced by a release remain immutable.
- `govctl rfc finalize` now exposes only the `normative` target; deprecation
  remains a separate lifecycle operation.

### Fixed

- Failed lifecycle mutations now preserve the original RFC, Clause, Work Item,
  and release data instead of leaving partial multi-file updates.
- Legacy RFC signature migration now establishes content-only amendment
  baselines without changing versions, phases, or changelog history.
- Release validation now rejects invalid dates, missing Work Item references,
  and Work Item IDs assigned to more than one release.
- RFC and Clause transition errors now identify valid next states or explain
  when the artifact is terminal.
- ADR projection checks now ignore headings inside fenced code blocks, compare
  formatted titles by visible text, and preserve historical terminal ADRs.
- ADR placeholder context now uses its own `W0113` warning instead of the
  missing-reference warning code.

### Known Limitations

- In 0.11.0, changing RFC or Clause content after a version bump has entered
  `spec` requires another bump before advancing to `impl`. Later releases seal
  the final current-version content during the `spec` to `impl` transition.

## [0.10.2] - 2026-07-05

0.10.2 restores compatibility between the bundled Agent Skills and GitHub
Copilot CLI 1.0.65+ by correcting `argument-hint` metadata types.

### Fixed

- Quoted bracket-style `argument-hint` values so YAML parsers read them as
  strings and load the affected skills correctly.

## [0.10.1] - 2026-06-29

0.10.1 is a lifecycle correctness and write-safety patch. Clause supersession
now preserves direct history across replacement chains, validates replacement
targets consistently, and avoids partial updates when lifecycle commands fail.

### Fixed

- Clause supersession now preserves direct replacement history, so chains such
  as `A -> B -> C` remain valid after B is superseded or deprecated.
- `govctl clause supersede` now accepts active same-RFC shorthand and qualified
  cross-RFC replacements while rejecting missing, self-referential, and cyclic
  targets.
- Supersession validation now handles very large acyclic graphs without
  exhausting the call stack.
- RFC bump and finalize operations now stop before making changes when a
  pending clause cannot be read or parsed.
- Lifecycle writes are now failure-atomic: failed multi-file operations restore
  earlier changes, and diagnostics report any incomplete rollback.

## [0.10.0] - 2026-06-17

0.10.0 tightens loop execution semantics and governance validation. Loop rounds
now behave strictly as audit checkpoints rather than retry budgets, RFC bumps
reject empty amendments, and bare-reference warnings point reviewers to the
source prose that needs attention.

### Changed

- `govctl loop run` no longer treats `round_count` as a failure signal for
  loops, work items, or dependency readiness.

### Removed

- Removed `--max-rounds` from `govctl loop run` and stopped persisting
  `max_rounds` in new round artifacts. Repeated execution limits now belong to
  callers rather than govctl loop state.

### Fixed

- `govctl rfc bump` now rejects empty version bumps when no RFC or clause
  content changed since the stored amendment signature.
- Changelog-only updates no longer make a later RFC version bump valid, while
  actual RFC or clause content amendments still permit the next bump.
- `W0112` bare-reference diagnostics now include the scanned artifact field,
  field-local line, and short source context so reviewers can locate raw
  artifact IDs quickly.

## [0.9.5] - 2026-06-12

0.9.5 is a reviewer-evidence and compatibility patch. It gives reviewer agents
source-level diagnostics for raw artifact IDs, fills out the work-item
verification edit surface, and fixes project-root path handling when `check` is
run from a subdirectory.

### Added

- `govctl check` now warns with `W0112` when reviewable governed prose
  mentions a known artifact ID without `[[...]]` inline reference syntax, so
  reviewers can rely on source diagnostics instead of rendered markdown.

### Fixed

- Reviewer agent guidance now treats raw reference syntax as source-sensitive
  and defers to `govctl check` diagnostics rather than inferring syntax from
  rendered output.
- Work-item verification fields are now available through the canonical
  get/edit surface, including `verification.required_guards` add/remove support
  and `verification.waivers` guard/reason updates.
- `govctl check` now resolves project-support files and source scanning from
  the project root even when invoked from a subdirectory, avoiding false
  `W0111` warnings and missed source references.

## [0.9.4] - 2026-06-09

0.9.4 is a workflow hygiene and distribution patch. It tightens agent guidance
around artifact authority boundaries, installs complete skill bundles for local
agents, fixes cargo-binstall release metadata, and makes stale loop plans
visible before agents keep working from outdated dependency state.

### Added

- `govctl loop show` and `govctl loop list` now report whether a persisted loop
  plan is fresh or stale against current Work Item dependencies.

### Changed

- Distributed writer skills and reviewer agents now make RFC, ADR, and Work Item
  authority boundaries more explicit, so agents put requirements, decisions,
  and execution tracking in the right artifacts.
- `init-skills` now installs full skill directory bundles, including bundled
  references and assets, while still excluding plugin/global-only onboarding
  skills.

### Fixed

- `govctl loop run` now rejects stale stored dependency closures before opening
  another round and points users to `govctl loop replan`.
- cargo-binstall metadata now matches the actual GitHub Release assets for both
  Unix `.tar.gz` archives and Windows `.zip` archives.

## [0.9.3] - 2026-06-07

0.9.3 ships the first TUI v2 read-only cockpit. The TUI now gives humans a
denser project overview, artifact discovery, loop-state inspection with DAG
context, search, and diagnostics while keeping all mutation owned by the CLI.

### Added

- Added the TUI v2 cockpit, with dashboard navigation across overview,
  artifact browsing, search, loops, and diagnostics.
- Added loop views that list persisted loop states and render selected loop
  dependency DAGs with item status, selected-work context, and readable
  terminal-size fallbacks.
- Added TUI search and diagnostics views so users can find governed artifacts
  and triage `govctl check` output from the cockpit without mutating project
  state.
- Added RFC and ADR coverage for the TUI v2 architecture, including the
  read-only boundary, responsibility separation, and the decision to defer full
  CRUD editing.

### Fixed

- `govctl check` now reports schema and load diagnostics directly instead of
  printing a successful-looking checked-count summary first.
- TUI cockpit state now stays consistent after sorted supplement loading, empty
  search submissions, loop-state read failures, DAG fallback/error handling,
  and ops summary rendering.
- TUI no longer enables mouse capture when it does not handle mouse events,
  preserving normal terminal selection and copy behavior.

## [0.9.2] - 2026-06-05

0.9.2 focuses on discovery and lookup performance. It adds a project-wide
search command backed by disposable local state, and it speeds up common
single-artifact commands without making local indexes authoritative.

### Added

- Added `govctl search` for ranked discovery across RFCs, clauses, ADRs, work
  items, and verification guards.
- Search can filter by artifact type and tag, limit results, rebuild the local
  index with `--reindex`, and emit table, JSON, or plain output.
- Search indexes are stored under `.govctl/` and refreshed before results are
  returned, so stale local cache data is never treated as source of truth.

### Changed

- Single-artifact RFC, ADR, work item, guard, and clause lookups now use direct
  path resolution or a local artifact catalog where possible, avoiding broad
  scans on common commands.
- Catalog entries are validated against the target artifact ID before use,
  repaired when stale, and bypassed when they cannot be trusted.

## [0.9.1] - 2026-06-04

0.9.1 is a patch release for upgrade safety after 0.9.0. It tightens
reference validation and makes stale local project support state visible before
users hit confusing schema or local-state failures.

### Fixed

- `govctl check` now catches lower-authority artifact references written as bare
  IDs in governed RFC and ADR text, closing the loophole where removing
  `[[...]]` delimiters avoided hierarchy validation.
- `govctl check` now warns when bundled JSON Schema files under `gov/schema/`
  are missing or stale, even if `gov/config.toml` already reports the current
  schema version.
- `govctl migrate` now refreshes missing `.govctl.lock` and `.govctl/`
  `.gitignore` entries for existing projects, matching the local-state
  protection that fresh `govctl init` projects already receive.
- `govctl check` now reports missing govctl-managed local-state `.gitignore`
  entries and points users to `govctl migrate`.

## [0.9.0] - 2026-06-04

### Added

- Added the first local loop workflow. `govctl loop start`, `show`, `resume`, `run`, `list`, `add`, `remove`, and `replan` now operate on persisted loop state under `.govctl/loops/` instead of writing execution trace into work item fields.
- Added canonical loop IDs (`LOOP-YYYY-MM-DD-NNN`), deterministic loop listing, lifecycle filters, and table/plain/json output for local loop state discovery.
- Added work item dependencies through `depends_on`, including display support in `work show`/render output and validation for malformed, unknown, or cyclic dependencies.
- Added dependency-aware loop planning. Loops compute an execution order from `depends_on`, preserve existing item state where possible, and mark downstream items blocked when dependencies fail or cancel.
- Added loop state and round schemas for execution evidence, summaries, verification evidence, and note candidates.
- Added non-blocking diagnostics for work items that still contain legacy inline execution-history entries, with guidance to move durable takeaways to notes and keep new execution trace in loop state.

### Changed

- Work item execution history is no longer modeled as an editable field. New work items omit `content.journal`; existing legacy entries still render correctly in `work show` and generated work item output.
- Loop scope mutation now uses `work` as the editable field, keeps `wi` as the supported alias, and rejects legacy `work_items`/`root_work_items` field names.
- `loop run` is specified as a local execution protocol that records and validates round evidence. It does not introduce a parallel resource CRUD model or a separate testing system.
- CLI-visible command routing, file I/O, serialization, and scan paths now return coded `Diagnostic` values where possible. Remaining `anyhow` boundaries are documented as transport or test-only.
- Embedded skills, agent guidance, CLI help, and `describe` output now direct execution trace to loop state and durable takeaways to notes.
- Integration tests were converted from `include!`-based splitting to normal Rust modules, and several over-split helper modules were folded back into their callers.

### Removed

- Removed path-addressable work item journal operations. `journal` can no longer be fetched, added, edited, ticked, or removed as a work item field.
- Removed support for legacy loop state keys `root_work_items` and `work_items`.
- Removed legacy RFC/clause JSON storage compatibility from normal operation. Repositories that still contain `rfc.json` or clause JSON files now fail with `E0505` and must be migrated with govctl `<0.9` before upgrading.
- Removed RFC/clause JSON conversion from `govctl migrate`. The command now upgrades TOML artifacts and schema metadata only.

### Fixed

- `govctl migrate` now treats the config version bump as part of the same transactional operation set as artifact rewrites, and rollback restores overwritten or deleted files if apply fails.
- `govctl rfc supersede` now updates the source RFC, records the replacement, and rejects missing or invalid replacements with diagnostics.
- `govctl clause delete` now refuses to delete clauses referenced by another artifact while preserving the existing draft-status and section-update behavior for safe deletions.
- `refs` edits now validate target existence and RFC/ADR reference hierarchy before writing, including indexed `refs[N]` updates.
- Acceptance-criteria ticking now matches category-prefixed patterns.
- Commit skill behavior now detects whether a repository is governed before running `govctl` commands, so non-governed repositories skip governance checks while governed repositories keep the full workflow.

## [0.8.5] - 2026-05-25

### Added

- Added controlled-vocabulary tags across the repository and surfaced them in RFC, ADR, work item, and clause list/detail views.
- Expanded the user guide for tags, guard subcommands, `verify`, `self-update`, `init-skills`, `describe`, release workflow, TUI shortcuts, canonical edits, and `govctl migrate` vs `/migrate`.

### Changed

- Made tag listing and deletion scale better by loading artifacts once and reusing a batch tag-usage map.
- Clarified writer/reviewer guidance around global `verification.default_guards`, per-work-item `verification.required_guards`, waivers, and reusable command-style guards.
- Refreshed project documentation, schemas, templates, embedded skills, agents, and CLI help so they match the current command surface and TOML formats.
- Cleaned up governance references by superseding obsolete ADR links and pointing related artifacts at newer ADRs.

### Fixed

- Fixed guard execution for noisy commands, detached child processes, and CI-safe process-group cleanup by collecting output safely, only signaling isolated guard child process groups, and reporting timeout state more clearly.
- Fixed `self-update` archive extraction so release archives and cargo-binstall resolve binaries under `govctl-v{{ version }}-{{ target }}/{{ bin }}`.
- Rendered acceptance-criterion category labels in `govctl work show`, giving reviewers the same category signal as raw TOML.

## [0.8.4] - 2026-04-15

### Added

- Added write-time and lifecycle gates that prevent incomplete ADRs from being accepted or having decisions edited before alternatives are complete.
- Added `adr accept --force` as an explicit escape hatch for historical backfills.

## [0.8.3] - 2026-04-14

### Added

- Added `govctl self-update`, including `--check` mode.
- Added cargo-binstall metadata for binary installation.

## [0.8.2] - 2026-04-10

### Added

- Added tags to RFC, clause, ADR, work item, and guard schemas.
- Added `govctl tag new/delete/list`, tag validation against the configured vocabulary, and `--tag` filters on artifact list commands.

### Fixed

- Fixed `clause edit <ID> text --stdin` so it works without an explicit `--set`.

## [0.8.1] - 2026-04-08

### Added

- Added Codex agent output to `init-skills --format codex`.
- Added `init-skills --dir` for writing generated assets to a caller-provided directory.

## [0.8.0] - 2026-04-08

### Added

- Added canonical `<resource> edit <ID> <path>` entrypoints with `--set`, `--add`, `--remove`, and `--tick`.
- Routed legacy set/add/remove/tick verbs through the same canonical edit planning path, including nested object and array paths.

### Fixed

- Fixed converted-path diagnostics to use stable diagnostic codes.
- Fixed direct CLI command paths so expected user-facing failures no longer surface uncoded temporary errors.

## [0.7.7] - 2026-04-04

### Changed

- Bundled and stamped plugin manifest metadata during release packaging.
- Clarified RFC, ADR, and work-item authority boundaries across skills, reviewer prompts, and guides.

## [0.7.6] - 2026-04-04

### Fixed

- Removed stale `commands/` references from `agent_dir` comments and config templates.

## [0.7.5] - 2026-04-02

### Changed

- Aligned skill `allowed-tools` metadata with Claude Code tool names.
- Reconciled workflow/reviewer handoffs across skills and agents.
- Added a spec-only governance workflow for artifact maintenance.

## [0.7.4] - 2026-03-28

### Added

- Added `rfc add` and `rfc remove` for array fields such as refs, owners, and sections.

## [0.7.3] - 2026-03-28

### Fixed

- Fixed E0112/E0306 diagnostic text so it explains dependency direction instead of bracket syntax.

## [0.7.2] - 2026-03-27

### Added

- Added guard management commands: `govctl guard new`, `list`, `show`, `set`, and `delete`.

## [0.7.1] - 2026-03-26

### Added

- Added `govctl check` enforcement for artifact reference hierarchy and inline `[[...]]` references.

## [0.7.0] - 2026-03-17

### Changed

- Changed `govctl init` to create project files only, with guidance to use `init-skills` or the plugin for skills and agents.
- Renamed the old `sync` command to `init-skills`.

### Fixed

- Fixed migration so bundled schema JSON files are overwritten with the current versions.

## [0.6.0] - 2026-03-17

### Added

- Added runtime JSON Schema validation for RFC, clause, ADR, work item, guard, and release artifacts.
- Added TOML migration for legacy JSON and old-format TOML repositories, including deterministic `#:schema` headers and schema-version upgrades.
- Added reusable verification guard artifacts, default guard enforcement, per-work-item required guards, and structured waivers.
- Added a staged migration engine with backup, commit, and rollback file operations.
- Added semantic terminal colors, styled markdown rendering, and markdown-backed TUI detail views.
- Added TUI scrolling improvements, including half-page and full-page navigation.

### Changed

- Fresh projects and packaged builds now include required artifact schemas.
- Post-migration lifecycle and lookup paths now use TOML artifact layouts.
- RFC and clause files now use `[govctl]` metadata plus `[content]` sections.
- Migration planning is split into reusable migration steps instead of one monolithic plan.

### Removed

- Removed configurable `gov_root`; govctl now uses `gov/`.
- Removed inline `govctl.schema` fields from artifact metadata and JSON schema requirements.

### Fixed

- Fixed migrations so invalid converted artifacts fail before mixed-format partial writes are left behind.
- Fixed lifecycle-owned fields so generic `set` cannot mutate RFC, clause, ADR, or work-item status and release-owned fields.
- Fixed work-item completion so unresolved required guards block `work move done`.
- Fixed TUI scroll behavior for wrapped content and filtered lists.
- Fixed release/since metadata drift in migrated governance artifacts.

## [0.5.4] - 2026-03-14

### Added

- Added Claude plugin packaging, bundled skills/agents/hooks, and plugin marketplace metadata.
- Added `govctl check --has-active` for workflow gating.
- Added `wi` as an alias for the `work` subcommand.

## [0.5.3] - 2026-03-03

### Added

- Added version matching for both `X.Y.Z` and `vX.Y.Z` formats.
- Added a path-based semantic edit engine with strict parsing, typed edit plans, edit-operation SSOT metadata, and JSON/TOML adapters.
- Added generated or table-driven dispatch for resource get/set/add/remove path bindings.
- Added the migrate skill covering the ADR-0032 migration phases.

### Changed

- Reworked changelog rendering to preserve all known releases instead of regenerating only from the active release map.
- Migrated ADR, work, RFC, and clause edit execution to the V2 semantic edit engine.
- Updated ADR/work documentation with path-based edit examples.

### Removed

- Removed V1 manual edit dispatch from `edit.rs`.

### Fixed

- Fixed changelog inline-reference expansion, v-prefixed version matching, and preservation of releases not listed in `releases.toml`.
- Fixed work field help and invalid nested-path diagnostics.
- Fixed `remove` usage errors when indexed paths and matcher flags are mixed.

## [0.5.2] - 2026-02-24

### Fixed

- Fixed `work add journal`.
- Stabilized snapshot tests across days and machines.

## [0.5.1] - 2026-02-22

### Added

- Added work-item journals to schemas, models, and rendered output.
- Added ADR alternative details for pros, cons, and rejection reasons.
- Added bundled `discuss`, `gov`, `quick`, and `commit` skills.

### Changed

- Updated writer guidance, schema docs, and render output for journals and richer ADR alternatives.
- Updated resource get/set/add/remove command help with valid field lists.
- Unified skill template generation.

### Removed

- Removed the low-usage `commands/status.md` asset.

## [0.4.3] - 2026-02-16

### Added

- Added an exclusive gov-root lock for write commands, with bounded waits, clear timeout errors, and crash-safe release behavior.

### Changed

- Renamed `commands_dir` to `agent_dir` and changed the default from `.claude/commands` to `.claude`.

### Fixed

- Fixed user-facing path output so paths are displayed relative to the project root.

## [0.4.2] - 2026-02-13

### Fixed

- Made warning diagnostics include concise, actionable hints.

## [0.4.1] - 2026-02-11

### Added

- Added bundled writer skills for RFCs, ADRs, and work items.
- Added reviewer agents for RFCs, ADRs, work items, and compliance checks.

### Changed

- Moved command assets under `assets/commands/`.
- Renamed the CLI sync command while keeping `sync-commands` as a compatibility alias.

## [0.4.0] - 2026-02-07

### Added

- Added `rfc show`, `adr show`, `work show`, and `clause show`.
- Added structured JSON output for show commands and updated `describe` output accordingly.

### Changed

- Renamed `describe --format` to `describe --output`.

## [0.3.1] - 2026-02-07

### Added

- Added TUI headers, footers, breadcrumbs, counts, filters, quick-jump navigation, and detail scroll indicators.

### Changed

- Documented the TUI keymap and UX.

## [0.3.0] - 2026-01-29

### Added

- Added resource-specific render commands for RFCs, ADRs, and work items.

### Removed

- Removed the global render command's `--rfc-id` flag.

## [0.2.4] - 2026-01-29

### Fixed

- Made RFC, ADR, and work-item loading deterministic by sorting loaded artifacts by ID.

## [0.2.3] - 2026-01-26

### Added

- Added configurable ID strategies, including sequential, author-hash, and random IDs.
- Added coded diagnostics, `NO_COLOR` support, and confirmation prompts for deprecate/supersede commands.
- Added structured `--output`/`-o` formats and examples in command help.

### Changed

- Documented the new ID formats in schema documentation.

### Fixed

- Fixed TUI list scrolling so the selected row remains visible.
- Fixed RFC detail navigation into clauses and clause detail rendering.

## [0.2.2] - 2026-01-26

### Added

- Added the reference-hierarchy clause and `render changelog --force` regeneration mode.

### Changed

- Updated clause/RFC `since` handling and made default changelog rendering update only `Unreleased`.

### Fixed

- Fixed RFC inline-reference expansion and refs-field rendering.
- Fixed changelog rendering so missing release sections are inserted in order.

## [0.2.1] - 2026-01-25

### Added

- Added explicit changelog categories to work acceptance criteria.
- Added validation for acceptance criteria without a category.

### Fixed

- Fixed changelog inline-reference links and configurable docs output paths.

## [0.2.0] - 2026-01-19

### Added

- Added machine-readable `govctl describe` output and context-aware project-state suggestions.
- Added clause and work-item deletion commands with reference and lifecycle safety checks.
- Added shell completions for bash, zsh, fish, and PowerShell.
- Added artifact type auto-detection from IDs, optional type flags, and resource-first command coverage.
- Added RFC amendments, signatures, version bumping, and amended-RFC list indicators.
- Added list `--limit` shorthand and AI IDE asset synchronization.

### Changed

- Relaxed the frozen-normative validation constraint.
- Updated docs and command assets to use the resource-first CLI syntax.

### Removed

- Removed old verb-first commands.
- Removed `-n` from global `--dry-run` to avoid conflict with list limits.

### Fixed

- Fixed new clause creation so `since` is set from the parent RFC version.

## [0.1.0] - 2026-01-18

### Added

- Added the initial governance artifact model for RFCs, clauses, ADRs, work items, releases, changelog entries, signatures, references, and lifecycle state.
- Added core CLI flows for creating, editing, rendering, ticking, checking, releasing, and listing governance artifacts.
- Added structured work-item acceptance criteria, ADR alternatives, inline reference expansion, changelog categories, and Keep a Changelog rendering.
- Added a first TUI with dashboard, list, and detail views for core artifact types.
- Added source-reference scanning, placeholder-description warnings, coded diagnostics, colored output, and a snapshot-based test harness.
- Added initial bundled workflow guidance, README examples, and documentation fixes for the governed workflow.

### Changed

- Consolidated changelog categories into the shared model and updated schemas/templates to store them explicitly.
- Converted CLI failures from uncoded `anyhow` errors to structured diagnostics.

### Fixed

- Preserved backward compatibility for existing work items after checklist category migration.
- Fixed `mv` command help text.
