---
name: adr-writer
description: "Write decision records that explain context, evaluated alternatives, chosen direction, and consequences without creating product obligations"
allowed-tools: Read, Write, Edit, Bash, Glob, Grep, TodoWrite
argument-hint: "[optional ADR topic]"
---

# ADR Writer

Record why one design direction beat alternatives, under what constraints, and with what consequences — never a mini-RFC or execution log.

Discover with `govctl adr show <ADR-ID>` (`--history` only when superseded history matters) and `govctl search <topic>`.

## Hard Stops

- Do not accept, reject, or supersede here (hand to `spec`/`gov`).
- Never invent behavior, validation, lifecycle, storage, or compatibility obligations in ADR prose, and never record task scope, progress, commands, or validation output.
- Stop if the governing requirement or decision is unclear.

## Writing & Altitude

1. **Context:** problem, constraints, and decision drivers.
2. **Alternatives:** only real options and trade-offs that mattered; never pad quotas (if uncontested, state so plainly; on backfill, separate evidence from inference).
3. **Decision:** clear commitment following from the comparison.
4. **Consequences:** honest benefits, costs, and mitigations.

Decide only costly-to-reverse direction and boundaries; defer data layouts, helper decomposition, algorithms, and error mechanics to coding (record them only after implementation supplies evidence). Keep ADRs short — bloat hides the decision.

## Projection Ownership

Per [[RFC-0000:C-ADR-PROJECTION-OWNERSHIP]]: renderer owns metadata/headings, `refs` owns references, `content.alternatives` owns options/statuses/pros/cons/rejection reasons, and `context`/`decision`/`consequences` own explanatory prose. Never duplicate headings or alternative details in prose. Peer references use `<alias>::<artifact-id>` for declared `[projects.<alias>]` peers ([[RFC-0012]]) under the same authority hierarchy.

Before handoff: real alternatives, honest costs, governing RFC `refs` + tags applied, `govctl check` passes, and `adr-reviewer` has no critical finding.
