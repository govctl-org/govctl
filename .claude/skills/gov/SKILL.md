---
name: gov
description: "Execute governed implementation with work-item traceability, RFC/ADR authority, risk-scoped verification, and closure"
allowed-tools: Read, Write, Edit, Bash, Glob, Grep, TodoWrite
argument-hint: <what-to-do>
---

# Governed Implementation

Deliver `$ARGUMENTS` under the repo's governance model. Hand off trivial non-behavioral edits to `quick` and artifact-only edits to `spec`.

Discover with `govctl status`, `govctl work list active|queue`, `govctl loop list open`, `govctl search <topic>`, and `show`.

## Hard Stops

- Stop if the request conflicts with a normative RFC or behavior is unspecified; never implement against draft or deprecated RFCs.
- Ask before lifecycle or destructive artifact ops unless already authorized; stop if a post-`spec` RFC lacks a sealed baseline.
- Edit `gov/` only through `govctl` commands (root `govctl clause` for Clauses).
- Substantive code changes need a matching active Work Item (no items for mechanical substeps).

## Workflow & Authority

- Normative RFC covers change → implement; new/changed/ambiguous behavior → amend RFC first (add ADR only for costly design rationale).
- One Work Item per durable outcome (`wi-writer`, narrowest guards matching changed risk). Use a local loop only for multi-round/multi-item batches; never put progress or command logs in `description`/`notes`. Conformance Cases (`govctl conformance trace`) map scenarios to Clauses and Guards but are never authority.
- **RFC lifecycle** ([[RFC-0000:C-PHASE-LIFECYCLE]], [[RFC-0002:C-LIFECYCLE-VERBS]]): post-`impl` edits need an authorized version bump before advancing; Clause `since` is lifecycle-owned.

## Implement & Verify

Keep code aligned with governing RFCs and accepted ADRs; repair specification defects through the lifecycle instead of silently deviating. Leave unspecified low-level choices to implementation.

- **Source scan:** `source_scan.include` sets the positive domain; `.gitignore` and `.govignore` (higher precedence) control exclusions; capture group 1 is the artifact ID.
- **Peer refs** (`<alias>::<artifact-id>`, [[RFC-0012]]): declare `[projects.<alias>]` in `gov/config.toml` (optional per-workspace `.govctl/local.toml` or `GOVCTL_PROJECT_<ALIAS>` override); strictly offline and read-only.

Run narrow checks while iterating; use `compliance-checker` for material RFC-governed changes. Do not manually rerun guards right before `govctl work move <WI-ID> done`, which executes them.

Done when code matches RFCs/ADRs, `govctl check` and projections are current, no critical review finding remains, and the Work Item closes `done`. Use `commit` for VCS.
