---
name: commit
description: "Record a focused VCS commit with govctl validation and Work Item traceability"
allowed-tools: Read, Write, Edit, Bash, Glob, Grep, TodoWrite
argument-hint: "[optional commit message hint]"
---

# Commit

Record the current coherent change without inventing governance work or touching unrelated files.

## VCS Detection

Run `jj root` first; if it succeeds, use `jj` exclusively (colocated repos also have `.git`). Fall back to `git` only when `jj root` fails. Inspect with `jj status`/`jj diff` or `git status --short`/`git diff`/`git diff --cached`. A repo is governed when `gov/` exists.

## Hard Stops

- Only workflow that runs raw commit commands.
- Never create/reactivate Work Items just to commit, never perform RFC/ADR lifecycle transitions, and never commit governed changes while `govctl check` fails.
- Never absorb, revert, or reformat unrelated changes.
- Stop if substantive implementation lacks a matching active/done Work Item.

## Traceability & Boundary

In governed repos, run `govctl check` and `govctl work list active` (check `done` only if none matches; spec-only changes need no Work Item). For a matching active item: tick only satisfied criteria, move to `done` only when all criteria and guards pass, and put only durable constraints in `notes`.

Keep one explainable outcome per commit (use `jj split` or stop if unrelated changes are mixed in jj or the git index). Follow repo commit conventions; fallback format: `<type>(<area>): <short summary>` (`feat|fix|refactor|docs|test|chore`). Commit non-interactively (`jj describe -m ... && jj new` or `git add -- <paths> && git commit -m ...`).

Report commit ID/subject, Work Item status, `govctl check` result, and working-copy cleanliness.
