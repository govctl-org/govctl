---
name: rfc-writer
description: "Write precise, implementation-independent RFCs with testable normative clauses and correct lifecycle handoff"
allowed-tools: Read, Write, Edit, Bash, Glob, Grep, TodoWrite
argument-hint: "[optional RFC topic]"
---

# RFC Writer

Write the product contract: observable obligations, invariants, interfaces, and compatibility rules — never a design diary, code sketch, or task plan.

Discover with `govctl rfc show`, `govctl clause show`, and `govctl search`. Use root `govctl clause` for every Clause operation.

## Hard Stops

- Do not implement or run lifecycle verbs (hand to `spec`/`gov`).
- Keep obligations in RFCs (never ADRs/Work Items); do not edit lifecycle-owned metadata (`since`) or duplicate renderer headings/status.
- Stop on conflicts with normative content or unclear lifecycle state.

## Contract Quality

- Include only what an external observer, validator, stored artifact, or integration can test and that survives private refactors. Exclude private types, helper signatures, module layout, and task steps.
- **Specify outcomes, not procedure:** no prose pseudo-code ("first compute X, then Y"). Constrain order only when externally observable; grant latitude with `MAY` rather than pinning incidental choices.
- Use uppercase RFC 2119 keywords, one testable obligation per sentence, informative Clauses for overview, `C-UPPER-CASE` IDs, and `[[RFC-NNNN:C-NAME]]` links. Peer references use `[[<alias>::<artifact-id>]]` for declared `[projects.<alias>]` peers ([[RFC-0012]]): RFCs/Clauses only, never draft peers from a normative RFC.

## Lifecycle

Per [[RFC-0000:C-PHASE-LIFECYCLE]], [[RFC-0000:C-CLAUSE-DEF]], and [[RFC-0002:C-LIFECYCLE-VERBS]]: draft RFCs finalize (never bump); normative `spec` edits freely; post-`impl` edits require a bump; inherited Clauses are deprecated/superseded, not deleted.

Before handoff: every normative statement is observable and non-procedural, tags/refs are current, `govctl check` passes, and `rfc-reviewer` has no unresolved blocker.
