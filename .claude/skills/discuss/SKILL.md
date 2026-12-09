---
name: discuss
description: "Explore a governance design, resolve ambiguity, and draft RFC or ADR artifacts without implementation"
allowed-tools: Read, Write, Edit, Bash, Glob, Grep, TodoWrite
argument-hint: <topic-or-question>
---

# Design Discussion

Explore `$ARGUMENTS` against existing governance and draft only the artifacts the discussion justifies.

Inspect context with `govctl status`, `govctl search <topic>`, `govctl rfc list`, `govctl adr list`, and `show` (`--history` only when prior versions matter).

## Hard Stops

- No code, no Work Items, no lifecycle/destructive verbs (`spec`/`gov` own those), and no raw VCS commands (use `commit`).
- Keep artifact boundaries strict: RFC = obligations, ADR = design rationale, Work Item = execution scope.
- Ask when requirements conflict, breaking impacts are unacknowledged, or ambiguity cannot be resolved from evidence.

## Outcome Routing

- New/changed obligations → draft **RFC** or amendment (`rfc-writer`)
- Design trade-off rationale → draft **ADR** (`adr-writer`, alternatives before conclusion)
- Meaning of existing spec → clarify in conversation (not every discussion needs an artifact)
- Ready to implement → hand off to `gov`

Use `decision-analysis` for high-risk trade-offs. Use root `govctl clause` commands and `[[artifact-id]]` links; omit non-contract implementation details better settled during coding. Run `govctl check` and the matching reviewer (`rfc-reviewer` / `adr-reviewer`) before calling a draft ready.

Report problem, options, recommendation, drafts (left in `draft`/`proposed` until approved), open risks, validation/review results, and next workflow (`spec`, `gov`, or `commit`).
