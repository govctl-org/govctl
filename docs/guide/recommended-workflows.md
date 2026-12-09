# Recommended Workflows

The default workflow is upstream-first: clarify requirements before design, design before execution, and execution before release.

```text
RFC -> ADR -> Work Item -> Code -> Verification -> Release
```

## Artifact Roles

| Layer      | Owns                        | Keep Out                                      |
| ---------- | --------------------------- | --------------------------------------------- |
| RFC        | Observable obligations      | Private layout, helper names, task plans      |
| ADR        | Design choices & trade-offs | New product requirements, progress logs       |
| Work Item  | Task scope & criteria       | Normative behavior, rationale, transient logs |
| Loop       | Local round evidence        | Durable requirements or design decisions      |
| Agent goal | Current session focus       | Governance artifacts or Work Item notes       |

Not every change needs every artifact:

| Change                            | Path                                         |
| --------------------------------- | -------------------------------------------- |
| Typo, comment, small docs cleanup | Direct edit -> `govctl check` (`/quick`)     |
| Bug fix for specified behavior    | Work Item -> Code -> Verification (`/gov`)   |
| New/changed user-visible behavior | RFC -> ADR if needed -> Work Item -> Code    |
| Architectural trade-off           | ADR -> Work Item -> Code                     |
| Mechanical cleanup                | No Work Item (or one coarse item if durable) |

## Upstream-First Refinement

If implementation reveals a wrong, incomplete, or ambiguous requirement, amend the RFC/ADR first and then continue the Work Item — never patch specs after coding to rationalize drift. Unspecified low-level choices belong to implementation; record one in an ADR only if it turns out to be a costly design decision.

## Work Items & Loops

Create an active Work Item with governing `refs` and testable categorized `acceptance_criteria`, tick criteria as they pass, keep `notes` strictly to durable constraints, run `govctl check`, and close via `govctl work move <WI-ID> done` (which runs effective guards when verification is enabled — do not run `govctl verify --work` immediately beforehand).

Use a local loop (`.govctl/loops/`) only for multi-round or multi-Work-Item batches with `depends_on` edges:

```bash
govctl loop list open
govctl loop start WI-YYYY-MM-DD-001 WI-YYYY-MM-DD-002
govctl loop run LOOP-YYYY-MM-DD-NNN
govctl loop add LOOP-YYYY-MM-DD-NNN work WI-YYYY-MM-DD-003     # add item to batch
govctl loop remove LOOP-YYYY-MM-DD-NNN work WI-YYYY-MM-DD-002  # remove item from batch
govctl loop replan LOOP-YYYY-MM-DD-NNN                         # refresh dependency plan
```

`loop run` advances local round state only — it never edits code, ticks criteria, adds notes, or closes Work Items. If your agent runtime has `/goal`, point it at the active loop/round rather than duplicating the Work Item list.

## Review & Verification

- **Deterministic checks:** `govctl check` validates schemas, lifecycles, references, tags, and source annotations.
- **Semantic review:** use `rfc-reviewer`, `adr-reviewer`, `wi-reviewer`, and `compliance-checker` to catch vague specs, fabricated alternatives, premature implementation details, and spec drift.
- **Domain guards:** keep `default_guards` fast and universal; attach heavier or domain-specific checks via `verification.required_guards` on affected Work Items. See [Validation & Rendering](./validation.md#verification-guards).
