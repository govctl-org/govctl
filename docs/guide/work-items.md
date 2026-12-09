# Working with Work Items

Work Items (`gov/work/WI-*.toml`) track durable units of work: scope, lifecycle state, acceptance criteria, references, dependencies, verification guards, and closure-worthy notes. Round-by-round trace belongs in local `.govctl/loops/`.

> **See also:** [Tags](../guide/validation.md#controlled-vocabulary-tags), [TUI](../guide/getting-started.md#interactive-tui), [Canonical Edit](../guide/getting-started.md#canonical-edit-surface)

## Creating & Lifecycle

```text
queue -> active -> done
     \->        \-> cancelled
```

```bash
govctl work new "Implement caching layer"          # Created in queue
govctl work new --active "Urgent bug fix"          # Created active
govctl work move WI-2026-01-17-001 active|done|cancelled
govctl work list [queue|active|done|--tag backend]
govctl work show WI-2026-01-17-001
govctl work delete WI-2026-01-17-999 -f            # Queue-only & unreferenced; active items move to cancelled
```

Moving to `done` runs all effective verification guards ([Validation](./validation.md#verification-guards)). Unreleased `done` items may move back to `active`; released items stay `done`.

## Acceptance Criteria, Notes & Edits

```bash
# Add categorized criteria (add|fix|change|remove|deprecate|security|chore; feat/test/docs aliases normalize)
govctl work edit WI-2026-01-17-001 acceptance_criteria --add "add: Cache invalidation on write"
govctl work edit WI-2026-01-17-001 "acceptance_criteria[0]" --set "fix: Handle empty input"
govctl work edit WI-2026-01-17-001 "acceptance_criteria[0].text" --set "fix: literal prefix"
govctl work edit WI-2026-01-17-001 "acceptance_criteria[0]" --tick done|cancelled

# Refs, tags, and durable notes (use --stdin with quoted <<'EOF' to avoid shell expansion)
govctl work edit WI-2026-01-17-001 refs --add RFC-0010
govctl work edit WI-2026-01-17-001 tags --add backend
govctl work edit WI-2026-01-17-001 notes --add --stdin <<'EOF'
Do not retry the old validation path; it fails on missing refs.
EOF

# Remove by exact value, index, regex, or --all
govctl work edit WI-2026-01-17-001 "notes[0]" --remove
govctl work edit WI-2026-01-17-001 refs --remove "RFC-.*" --regex
```

Keep `notes` strictly to durable constraints or retry rules — never progress, commands, or validation logs.

## Dependencies & Execution Loops

Use `depends_on` for hard execution ordering (`govctl check` rejects cycles); keep informational links in `refs`:

```bash
govctl work edit WI-2026-01-17-002 depends_on --add WI-2026-01-17-001
govctl loop start WI-2026-01-17-001 WI-2026-01-17-002
govctl loop run <LOOP-ID>
govctl loop add|remove <LOOP-ID> work <WI-ID> && govctl loop replan <LOOP-ID>
```

`loop run` manages `.govctl/loops/<LOOP-ID>/` round state only; it never edits code, ticks criteria, or closes Work Items.

## Per-Work-Item Guards

Require extra domain guards beyond project `default_guards` on a specific Work Item:

```bash
govctl work edit WI-2026-01-17-001 verification.required_guards --add GUARD-CLIPPY
govctl verify --work WI-2026-01-17-001                                        # Early check only; move done runs guards automatically
govctl work waive WI-2026-01-17-001 GUARD-CARGO-TEST --reason "Flaky CI runner; #123"
```

### Pass Records

Avoid rerunning long/remote guards at closure by recording passes on a clean commit and passing them to `move done`:

```bash
govctl verify GUARD-UNIT --work WI-2026-04-06-001 --record unit.toml
govctl verify GUARD-HW   --work WI-2026-04-06-001 --record hw.toml
govctl work move WI-2026-04-06-001 done --evidence unit.toml --evidence hw.toml
```

Records must match the Work Item and current commit with no overlapping guards and cover the exact effective guard set.

## Renaming & Batch Apply

```bash
# Rename an artifact ID (rewrites refs/config/[[...]] atomically; refuses released refs; lists source refs)
govctl adr rename ADR-0081 [--dry-run]
govctl guard rename GUARD-UNIT GUARD-UNIT-FAST

# Atomic multi-command batch (TOML or JSON, validated like `govctl check` before writing)
govctl apply batch.toml [--dry-run]
generate-batch | govctl apply - -o json
```

In `apply` files (`gov/schema/apply.schema.json`), `label` on a `new` op lets later ops reference `@label`. Closing a Work Item in a batch requires `evidence` (a pass record), as `apply` does not execute guards.
