---
name: wi-writer
description: "Write durable work items with scoped descriptions, testable categorized acceptance criteria, governing references, and risk-matched guards"
allowed-tools: Read, Write, Edit, Bash, Glob, Grep, TodoWrite
argument-hint: "[optional work-item topic]"
---

# Work Item Writer

A Work Item records one durable execution outcome and how to verify completion — never a spec, design decision, or progress journal. This helper owns field quality; the invoking workflow owns code, lifecycle, loops, and VCS.

Discover with `govctl work list active|queue`, `govctl work show <WI-ID>`, `govctl guard list`, and `govctl loop list open`.

## Hard Stops

- Do not introduce new product obligations (RFC) or design rationale (ADR) in Work Items.
- Never put progress, command logs, validation output, temporary blockers, or next actions in `description` or `notes`.
- Do not split one outcome into mechanical-substep items; do not delete items without explicit approval.
- Stop when no governing authority defines the acceptance criteria.

## Fields

- **Description:** one concise paragraph of scope and why. Name existing concepts by role; never forward-reference uncreated types/functions/files.
- **Acceptance Criteria:** independently testable, observable outcomes prefixed with a changelog category (`add`, `fix`, `change`, `remove`, `deprecate`, `security`, `chore` for internal work). Edit via `govctl work edit <ID> "acceptance_criteria[N]" --set <value>` (`.text` preserves literal prefixes; `--tick` changes status; quote bracketed paths; use `--stdin` for backticks/`$()`).
- **Notes:** durable closure-worthy constraints, retry rules, or cancellation reason only.
- **Refs & Deps:** governing RFCs/ADRs go in `refs`; `depends_on` is hard execution order only. Peer `refs` use `<alias>::<artifact-id>` for declared `[projects.<alias>]` peers ([[RFC-0012]]); `depends_on` stays local.

## Guards & Handoff

`default_guards` = fast baseline needed by every item; `required_guards` = narrowest reusable guards covering this item's risk (full suites for cross-cutting changes only; use `guard-writer` if missing; do not add criteria repeating guard command success).

Verify `govctl check` passes. The invoking workflow runs `govctl work move <WI-ID> done` (which executes effective guards — do not rerun them right before).
