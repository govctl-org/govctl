# Working with Work Items

Work Items track durable units of work from inception to completion, including scope, lifecycle state, acceptance criteria, references, dependencies, and durable notes. Round-by-round execution trace belongs in local loop state and round artifacts.

> **See also:** [Tags](../guide/validation.md#controlled-vocabulary-tags), [TUI](../guide/getting-started.md#interactive-tui), [Canonical Edit](../guide/getting-started.md#canonical-edit-surface)

## Creating Work Items

```bash
# Create in queue (pending)
govctl work new "Implement caching layer"

# Create and activate immediately
govctl work new --active "Urgent bug fix"
```

Work items are automatically assigned IDs like `WI-2026-01-17-001`.

## Work Item Structure

Work items are TOML files with `#:schema` headers:

```toml
#:schema ../schema/work.schema.json

[govctl]
id = "WI-2026-01-17-001"
title = "Implement caching layer"
status = "active"
started = "2026-01-17"
refs = ["RFC-0010", "ADR-0003"]
depends_on = ["WI-2026-01-16-001"]

[content]
description = "Add Redis caching for the query endpoint."
notes = ["Do not retry the old validation path"]

[[content.acceptance_criteria]]
text = "Cache invalidation on write"
status = "pending"
category = "added"

[[content.acceptance_criteria]]
text = "govctl check passes"
status = "pending"
category = "chore"
```

Work items contain:

- **Title** — Brief description
- **Description** — Task scope declaration
- **Notes** — Durable learnings and constraints
- **Acceptance Criteria** — Checkable completion criteria with changelog category
- **Refs** — Links to related RFCs, ADRs, or external resources
- **Depends On** — Blocking dependencies on other work items

## Status Lifecycle

```
queue → active → done
    ↘        ↘ cancelled
```

An unreleased `done` work item can move back to `active` to correct a premature
completion. Released work items stay `done`.

### Move Between States

```bash
# By ID
govctl work move WI-2026-01-17-001 active
govctl work move WI-2026-01-17-001 done

# By filename (without path)
govctl work move implement-caching.toml active
```

Moving to `done` requires all verification guards to pass (see [Validation](./validation.md#verification-guards)).

## Acceptance Criteria

### Add Criteria

```bash
govctl work edit WI-2026-01-17-001 acceptance_criteria --add "chore: Unit tests pass"
govctl work edit WI-2026-01-17-001 acceptance_criteria --add "add: Documentation updated"
```

Category prefixes (`add:`, `fix:`, `change:`, `chore:`, etc.) are required and drive changelog generation. Conventional-commit aliases like `feat:`, `refactor:`, `test:`, `docs:` are also accepted.

Canonical changelog categories are still the preferred form in stored artifacts. The conventional-commit aliases are accepted as input sugar and normalized into the changelog model.

### Correct Criteria

Set an indexed criterion directly to correct its text. A recognized category
prefix updates the category at the same time; input without one preserves the
existing category. Both forms preserve checklist status.

```bash
govctl work edit WI-2026-01-17-001 "acceptance_criteria[0]" --set "fix: Handle empty input"
govctl work edit WI-2026-01-17-001 "acceptance_criteria[0]" --set "Handle empty input"
```

Use the child path when a recognized prefix must remain literal text:

```bash
govctl work edit WI-2026-01-17-001 "acceptance_criteria[0].text" --set "fix: shown to the user"
```

### Mark Criteria Complete

```bash
govctl work edit WI-2026-01-17-001 "acceptance_criteria[0]" --tick done
```

Checklist state changes address one item by index.

### Canonical Edit Paths

Most work item fields are accessible through the unified path-based edit interface. Lifecycle-managed fields (such as `status`) are excluded — use `govctl work move` for status transitions instead.

```bash
# Set scalar fields
govctl work edit WI-2026-01-17-001 description --set --stdin <<'EOF'
New description here
EOF

# Add to array fields
govctl work edit WI-2026-01-17-001 refs --add RFC-0010
govctl work edit WI-2026-01-17-001 depends_on --add WI-2026-01-16-001
govctl work edit WI-2026-01-17-001 acceptance_criteria --add "fix: Handle edge case"

# Remove by index
govctl work edit WI-2026-01-17-001 "acceptance_criteria[0]" --remove

# Tick checklist items
govctl work edit WI-2026-01-17-001 "acceptance_criteria[0]" --tick done
govctl work edit WI-2026-01-17-001 "acceptance_criteria[1]" --tick cancelled
```

Edit paths use logical field names:

| Field               | Path                              |
| ------------------- | --------------------------------- |
| Description         | `description`                     |
| Acceptance criteria | `acceptance_criteria`             |
| Notes               | `notes`                           |
| Criterion category  | `acceptance_criteria[i].category` |

## Dependencies and Execution Loops

Use `depends_on` for hard execution ordering between work items. Keep `refs` for
informational links to RFCs, ADRs, clauses, guards, or related work.

```bash
govctl work edit WI-2026-01-17-002 depends_on --add WI-2026-01-17-001
govctl check
```

`govctl check` validates dependency targets and rejects dependency cycles. A
work item should only depend on another work item when the dependent work cannot
start until the blocker has completed.

For a batch with multiple independently meaningful work items, create one local
execution loop and let govctl generate the loop ID:

```bash
govctl loop list open
govctl loop start WI-2026-01-17-001 WI-2026-01-17-002
govctl loop run <LOOP-ID>
```

Loop state and round evidence live under `.govctl/loops/<LOOP-ID>/`. `loop run`
opens or validates local rounds; it does not implement code, tick acceptance
criteria, add notes, or move work items to `done`.

When batch scope changes, keep the same loop identity:

```bash
govctl loop add <LOOP-ID> work WI-2026-01-17-003
govctl loop remove <LOOP-ID> work WI-2026-01-17-002
govctl loop replan <LOOP-ID>
```

Use work item `notes` only for durable lessons or constraints. Put transient
execution trace, failed attempts, blockers, next actions, and round summaries in
loop state and round artifacts.

### Tagging Work Items

Once tags are registered in the project vocabulary, apply them to work items:

```bash
govctl work edit WI-2026-01-17-001 tags --add backend
govctl work edit WI-2026-01-17-001 tags --add performance
```

Filter lists by tag:

```bash
govctl work list --tag backend
govctl work list --tag backend,performance
```

## Per-Work-Item Guards

Work items can require extra verification guards in addition to the project's default guard set.

Example:

```toml
[verification]
required_guards = ["GUARD-CLIPPY"]
```

This means:

- `GUARD-CLIPPY` is required for this work item even if it is not a project default
- project defaults from `gov/config.toml` still apply when verification is enabled
- the work item cannot move to `done` until the effective required guards pass or are explicitly waived

Project defaults should contain only the checks required by every Work Item.
Choose additional guards from the Work Item's changed surface, governing
references, and acceptance criteria. Prefer a narrow domain guard over a full
test suite; require the full suite when the change crosses shared boundaries or
cannot be covered reliably by narrower checks.

To run the effective guard set for a single work item:

```bash
govctl verify --work WI-2026-01-17-001
```

Use this command for early feedback or diagnosis while the Work Item remains
active. Moving the Work Item to `done` runs the same effective guard set, so
running both commands back to back repeats the guards.

### Waiving A Guard

If a specific guard must be waived for this work item, record the Guard and a reason:

```bash
govctl work waive WI-2026-01-17-001 GUARD-CARGO-TEST --reason "Temporarily flaky on macOS runners; tracked in issue #123"
```

The Guard must already be required for this work item. The command stores:

```toml
[[verification.waivers]]
guard = "GUARD-CARGO-TEST"
reason = "Temporarily flaky on macOS runners; tracked in issue #123"
```

`work edit` can correct the Guard or reason, or remove the waiver, after it exists. Waivers are per-work-item only. They do not disable the guard globally, and they should remain rare and justified.

### Pass Records

A pass record lets a Work Item close without running its guards again. Record the guards on a clean checkout, then close with the record:

```bash
govctl verify --work WI-2026-04-06-001 --record pass.toml
govctl work move WI-2026-04-06-001 done --evidence pass.toml
```

Guards that run apart (for example, a long hardware suite on another machine) can be recorded separately for the same commit and combined at close:

```bash
govctl verify GUARD-UNIT --work WI-2026-04-06-001 --record unit.toml
govctl verify GUARD-HW --work WI-2026-04-06-001 --record hw.toml
govctl work move WI-2026-04-06-001 done --evidence unit.toml --evidence hw.toml
```

The records must name the same Work Item and commit, no guard may appear in two records, and together they must cover exactly the Work Item's effective guards. The closing checkout must match that commit; pass records for the same Work Item and commit are the only allowed difference, so records may sit inside the checkout.

## Notes

Add closure-worthy durable notes for constraints or retry rules that should remain useful after the work item is done:

```bash
govctl work edit WI-2026-01-17-001 notes --add --stdin <<'EOF'
Do not retry the old validation path; it fails on missing refs
EOF
govctl work edit WI-2026-01-17-001 "notes[0]" --set --stdin <<'EOF'
Retry only after the referenced RFC is normative
EOF
```

Notes are free text. For `--add` and `--set`, always pass note text through `--stdin` (a heredoc, or `--add --stdin < file`) rather than inline: inline text passes through the shell first, and backticks or `$()` in it would execute as commands. Quote the heredoc delimiter (`<<'EOF'`, not `<<EOF`): an unquoted heredoc still expands `$()` and backticks in its body. Choose a delimiter that cannot appear alone on a line in the note text: a line that is exactly the delimiter ends the heredoc early, and the shell runs the remaining lines as commands. For arbitrary text, write it to a file first and use `--add --stdin < file`. Stdin input strips trailing newlines, so file input does not preserve a file's final empty lines; if a note must end in newline characters, pass it as a single-quoted inline argument instead (safe from shell expansion, but it cannot represent text containing a single quote). `--remove` does not accept `--stdin`; to remove a note whose text is hard to quote, use the index form (`"notes[0]" --remove`).

Do not use notes for progress updates, commands run, validation output, current plans, next actions, temporary blockers, or TODOs. Put transient execution trace in local loop state and round artifacts instead.

Nested path edits are also available for structured fields:

```bash
govctl work edit WI-2026-01-17-001 "acceptance_criteria[0]" --set "fix: Handle edge case"
govctl work edit WI-2026-01-17-001 "acceptance_criteria[0].category" --set fixed
```

## Removing Items

Remove items from array fields by exact value, index, or regex:

```bash
# Exact value
govctl work edit WI-2026-01-17-001 notes --remove "Discovered edge case in validation"

# By index (0-based)
govctl work edit WI-2026-01-17-001 "notes[0]" --remove

# Regex pattern
govctl work edit WI-2026-01-17-001 refs --remove "RFC-.*" --regex

# Remove every item
govctl work edit WI-2026-01-17-001 refs --remove --all
```

## Deleting Work Items

Accidentally created work items can be deleted if they're still in **queue** status:

```bash
govctl work delete WI-2026-01-17-999 -f
```

**Safety:** Deletion is only allowed when:

- The work item status is `queue` (never activated)
- No other artifacts reference it

For work items that have been activated, use status transitions instead:

```bash
govctl work move WI-2026-01-17-001 cancelled
```

## Listing and Viewing

```bash
govctl work list
govctl work list queue      # Pending items
govctl work list active     # In progress
govctl work list done       # Completed
govctl work show WI-2026-01-17-001  # Styled markdown to stdout
```

## Renaming Artifacts

When two clones create the same ID (for example two branches both add `ADR-0081`), give one artifact a new ID before merging:

```bash
govctl adr rename ADR-0081 --dry-run    # next free ID, preview
govctl adr rename ADR-0081              # next free ID
govctl guard rename GUARD-UNIT GUARD-UNIT-FAST
```

`rename` works for RFCs, ADRs, Work Items, Guards, and Conformance Cases. It moves the file, rewrites every reference in governed artifacts and `gov/config.toml` (including `[[...]]` references and an RFC's Clause IDs), and keeps lifecycle state and sealed RFC signatures valid, all or nothing. References in released changelogs or release records cannot be edited, so they refuse the rename; references in source code are listed but not rewritten. For Work Items in projects with several clones, the `author-hash` or `random` ID strategy avoids collisions altogether.

## Batch Changes with `govctl apply`

Recording one change often takes many commands. `govctl apply` runs them from one file as a single unit: every operation takes effect, or nothing is written.

```toml
format_version = 1

[[ops]]
command = "work new"
label = "login"
title = "Add login page"
tag = ["priority:p1"]

[[ops]]
command = "work edit"
id = "@login"
path = "description"
set = '''Users need a login page before the beta.
Text here never passes through a shell, so `backticks` stay literal.'''

[[ops]]
command = "work edit"
id = "@login"
path = "acceptance_criteria"
add = "added: a login page at /login"

[[ops]]
command = "work move"
file_or_id = "@login"
status = "active"
```

```bash
govctl apply batch.toml --dry-run
govctl apply batch.toml
generate-batch | govctl apply - -o json
```

- Each operation names a command (`<resource> new`, `<resource> edit`, or a lifecycle verb such as `adr accept` or `work move`) and gives its arguments by name: positional arguments by the name `--help` shows, options by their long name.
- `label` on a `new` operation names the created artifact; later operations write `@label` for its ID.
- Later operations see the changes of earlier ones. The resulting project is validated like `govctl check` before anything is written.
- No operation runs verification guards; closing a Work Item in a batch needs `evidence` (a pass record).
- Batch files are TOML or JSON, with the same structure; `gov/schema/apply.schema.json` describes it. The syntax comes from the extension; on standard input, a batch starting with `{` is JSON and anything else TOML.
