---
name: detach
description: "Remove project-local govctl integration through an ownership-aware dry run, archival plan, explicit confirmation, and recoverable edits"
allowed-tools: Read, Write, Edit, Bash, Glob, Grep, TodoWrite
argument-hint: "[optional scope hint]"
---

# Detach Govctl

Remove govctl integration while archiving `gov/` and preserving unrelated config.

## Inventory (Read-Only)

Change nothing first. Inspect `gov/` and its config; docs, source-scan, and agent-asset paths; local skills/agents; hooks, plugins, instructions, and editor config invoking govctl; `[[...]]` references; existing `gov.archived/`; working-copy changes; and clone-shared registry path from `govctl status` (Local State). Record logical/resolved paths and check ancestors for symlinks. Keep generated docs by default; when ownership is unclear, keep and list for manual review.

## Hard Stops

- Require explicit approval of a file-level dry-run plan — including a recoverable baseline for every touched file and exact restoration steps — before changing anything.
- Archive `gov/`; never delete it, and stop if the archive destination already exists.
- `gov/`, its archive target, and their ancestors must be non-symlink paths inside the project root; any external or symlinked target (including the clone-shared registry directory — never its parent `govctl/registry/`) needs separate explicit approval.
- Never delete shared skills/agents/hooks/editor directories unless govctl owns all of them; keep unrelated config and working-copy changes.
- Run no project-scoped `govctl` commands after archiving `gov/`; stop at the first unexpected failure and report exact restore steps (operations are not atomic).

## Execute

1. Rename `gov/` to the approved archive path.
2. Remove only verified govctl assets; edit hooks/config surgically and strip govctl instruction sections from shared files without touching neighboring policy.
3. Strip `[[...]]` markup only where comments stay accurate (drop reference-only comments; preserve historical prose).
4. Delete a directory only if empty and in the plan.

Report archived, removed, edited, kept, and unresolved paths plus restoration steps. Use `commit` if requested.
