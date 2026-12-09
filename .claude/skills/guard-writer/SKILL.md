---
name: guard-writer
description: "Define reusable, non-interactive verification guards with stable commands and risk-matched scope"
allowed-tools: Read, Write, Edit, Bash, Glob, Grep, TodoWrite
argument-hint: "[optional guard topic]"
---

# Guard Writer

Define reusable executable completion checks under [[RFC-0000:C-GUARD-DEF]]. This helper owns guard quality; the invoking workflow assigns guards to Work Items.

Inspect `govctl guard list`, `govctl guard show <GUARD-ID>`, and `gov/config.toml` first.

## Hard Stops

- No guards for one-off diagnostics; no interactive or TTY-dependent commands.
- Do not add heavy or domain-specific guards to `verification.default_guards`.
- Do not delete guards without explicit user authorization.
- Stop if the command does not give stable evidence for a named risk.

## Authoring & Placement

- Use `govctl guard` commands (`id`, `title`, `command`, optional `refs`, `timeout_secs`, `pattern`).
- Commands must run non-interactively from project root, target the narrowest reliable check for one risk, and use `pattern` only when exit status is insufficient.
- Reference verifying RFCs/ADRs in `refs`; never put `CONF-*` IDs in guard `refs` (attach guards on the Conformance Case instead).
- `default_guards` = fast, portable baseline needed even by doc-only items; `required_guards` = per-WI risk checks; full suites = cross-cutting/release items only. Fix scope instead of repeating waivers.

Verify no duplicate guard exists, run a new/changed command once, pass `govctl check`, and hand VCS work to `commit`.
