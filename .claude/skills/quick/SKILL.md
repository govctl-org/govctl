---
name: quick
description: "Execute a trivial non-behavioral change without unnecessary governance ceremony"
allowed-tools: Read, Write, Edit, Bash, Glob, Grep, TodoWrite
argument-hint: <what-to-do>
---

# Quick Change

Complete `$ARGUMENTS` only while it stays small, local, and non-behavioral.

Run `govctl status`. Read a named Work Item with `govctl work show <WI-ID>`, or check `active`/`queue` only if an existing item may own the cleanup.

## Hard Stops

- Leave `quick` if the change alters behavior, edits governance artifacts, exposes an architectural choice, or hits ambiguity.
- Do not create a Work Item or loop for typos, comments, formatting, or mechanical cleanup.
- No lifecycle/destructive artifact ops and no raw VCS commands (use `commit`).

## Routing

- Small non-behavioral cleanup → continue here; reuse an existing owning Work Item if present (activate a queued one only on an exact match).
- Governance-only → `spec`; open design → `discuss`; behavioral/broader work → `gov`.

Make the smallest coherent edit. Verify with `govctl check` plus focused checks if code/generated output changed. When closing a tracked item, let `govctl work move <WI-ID> done` run its guards directly. Report the edit and validation, then hand off to `commit`.
