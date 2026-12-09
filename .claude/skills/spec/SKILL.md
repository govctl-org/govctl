---
name: spec
description: "Maintain RFC and ADR artifacts without implementation work"
allowed-tools: Read, Write, Edit, Bash, Glob, Grep, TodoWrite
argument-hint: <artifact-maintenance-task>
---

# Specification Maintenance

Maintain RFC/ADR artifacts for `$ARGUMENTS` without writing code or creating Work Items.

Discover with `govctl status`, `govctl search <topic>`, `govctl rfc list`, `govctl adr list`, and `show` (`--history` only when needed).

## Hard Stops

- No code, no Work Items, no advancing an RFC beyond `spec`.
- Never edit `gov/` files directly; use govctl commands (root `govctl clause` for Clauses).
- Ask before any lifecycle or destructive verb unless already authorized; stop if phase, sealed baseline, or recovery path is unclear.
- Hand off to `discuss` for unresolved design, or `gov` when behavior changes require code.

## Maintenance & Lifecycle

Follow `rfc-writer` / `adr-writer` and run `rfc-reviewer` / `adr-reviewer` before transitioning substantively changed content.

Per [[RFC-0000:C-PHASE-LIFECYCLE]] and [[RFC-0002:C-LIFECYCLE-VERBS]]:

- Draft RFCs are finalized, never bumped.
- Normative RFCs in `spec` edit freely; do not bump an open `spec` candidate.
- Post-`spec` content edits require an authorized version bump; missing sealed baselines require migration/VCS restore, not an inferred bump.
- Never edit or bump deprecated RFCs; Clause `since` is lifecycle-owned.

Done when authority and lifecycle state are clear, reviewers have no critical findings, `govctl check` passes, projections are rendered, and the user gets the next workflow (`discuss`, `gov`, `quick`, or `commit`). Leave unapproved artifacts `draft`/`proposed`.
