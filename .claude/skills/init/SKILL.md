---
name: init
description: "Set up govctl in the current project with explicit installation and overwrite authorization"
allowed-tools: Read, Write, Edit, Bash, Glob, Grep, TodoWrite
argument-hint: "[optional setup scope]"
---

# Initialize Govctl

Create a valid governance scaffold and route the user to their next workflow.

Check for `gov/config.toml`, a working `govctl`, and existing local agent assets. Use `--help` on `init`, `agent`, and `init-skills` for current options (`agent doctor|install|update` manages user-scoped runtime hooks/plugins; `init-skills` writes local copies).

## Hard Stops

- Create no Work Items, code, RFCs, or ADRs; do not edit governed files directly; hand VCS work to `commit`.
- Get explicit approval before installing a binary, passing `--force`, running `agent install`/`update`, or replacing existing skills/agents.
- Never use `init --force` to repair an existing project.
- Before `init-skills`, resolve the destination and check ancestors for symlinks; targets outside the project root or behind symlinked ancestors need separate approval.

## Setup

- Missing `govctl`: ask before installing (stop if Rust tooling is also missing).
- Missing `gov/config.toml`: run `govctl init`; otherwise run `govctl status` (outdated schemas → `govctl migrate`).
- Runtime integration: run `govctl agent doctor` first, report failures verbatim, and remind the user to restart their session after install/update.
- Local skills/agents: install only on request inside a non-symlinked project path.

Done when `govctl status` and `govctl check` succeed with no unresolved failures (routing outdated schemas to `govctl migrate`), created/skipped/replaced files are reported, and the user is pointed to `discuss`, `spec`, `gov`, `quick`, or `migrate`.
