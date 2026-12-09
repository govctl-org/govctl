---
name: migrate
description: "Adopt govctl in an existing project by discovering and confirming historical decisions, specifications, and active work before backfilling a governed baseline"
allowed-tools: Read, Write, Edit, Bash, Glob, Grep, TodoWrite
argument-hint: '[optional scope hint, e.g. "focus on database decisions"]'
---

# Brownfield Migration

Adopt govctl incrementally per [[ADR-0032]], recovering governance from real evidence without inventing history or changing behavior. (Unlike `govctl migrate`, which upgrades storage schemas.)

## Discovery (Read-Only)

If `gov/config.toml` is missing, scaffold with `init` only when authorized; otherwise ask. Inspect existing migrated items via `govctl status`, `govctl search`, and list commands, then scan high-signal evidence (docs, changelogs, schemas, API contracts, config, comments, VCS history, active tracker items). Extend existing owning artifacts instead of duplicating.

## Hard Stops

- Create artifacts or add source annotations only after the user approves the candidate batch.
- Ask before lifecycle/destructive ops unless authorized; edit `gov/` only via `govctl` (root `govctl clause` for Clauses).
- Never present inferred rationale, alternatives, requirements, or status as fact; never finalize/advance an RFC just because code exists.
- No Work Items tracking migration itself; change product code only via approved behavior-neutral `[[...]]` comments.

## Candidates & Backfill Loop

- **ADR:** hard-to-reverse/cross-cutting choice with evidence of why (omit unrecoverable alternatives; never invent).
- **RFC:** identifiable existing spec/contract (must pass `rfc-writer` contract rules, not a behavior dump).
- **Work Item:** user-confirmed unfinished work (not raw TODO lists).
- **Source ref:** high-signal code sites only, never generated files.

Present candidates with evidence, inferences, and proposed type; let the user select/defer/reject. Then batch: draft (`adr-writer`/`rfc-writer`/`wi-writer`) → review (`adr-reviewer`/`rfc-reviewer`) → apply only approved transitions (each RFC phase needs matching evidence: implementation for `impl`, complete implementation for `test`, implementation + tests for `stable`) → `govctl check` + render → optional `commit`.

On resume, match by subject/evidence, skip completed work, and keep user edits. Never advance lifecycle state to silence a check failure. Report created/deferred items, states, annotated paths, uncertainties, and validation.
