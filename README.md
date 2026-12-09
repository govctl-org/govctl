<p align="center">
  <img src="https://raw.githubusercontent.com/govctl-org/govctl/main/assets/logo.svg" alt="govctl logo" width="120" height="120">
</p>

<h1 align="center">govctl</h1>

<p align="center">
  <a href="https://github.com/govctl-org/govctl/actions/workflows/ci.yml"><img src="https://github.com/govctl-org/govctl/actions/workflows/ci.yml/badge.svg" alt="CI"></a>
  <a href="https://codecov.io/gh/govctl-org/govctl"><img src="https://codecov.io/gh/govctl-org/govctl/graph/badge.svg" alt="codecov"></a>
  <a href="https://crates.io/crates/govctl"><img src="https://img.shields.io/crates/v/govctl.svg" alt="Crates.io"></a>
  <a href="https://opensource.org/licenses/MIT"><img src="https://img.shields.io/badge/License-MIT-yellow.svg" alt="License: MIT"></a>
  <a href="https://discord.gg/buBB9G8Z6n"><img src="https://img.shields.io/discord/1466789912211620066?logo=discord&label=Discord" alt="Discord"></a>
  <a href="https://github.com/govctl-org/govctl"><img src="https://img.shields.io/badge/governed%20by-govctl-6366F1" alt="governed by govctl"></a>
</p>

<p align="center">
  <strong>A governance harness for AI coding.</strong><br>
  <em>Turn prompts and patches into RFCs, ADRs, work items, and guarded delivery.</em>
</p>

<p align="center">
  <img src="https://raw.githubusercontent.com/govctl-org/govctl/main/assets/readme-hero.png" alt="govctl hero illustration showing AI coding workflows flowing through RFCs, ADRs, work items, and guards into reviewed delivery" width="1200">
</p>

---

`govctl` is a governance-as-code CLI that puts an AI-operable control plane directly in your repository (`gov/` TOML files — diffable, PR-reviewable, schema-validated):

- **RFCs** define what must be true (with first-class `govctl clause` resources and gated `spec -> impl -> test -> stable` phases)
- **ADRs** record why a design won over alternatives
- **Work items** track execution scope, acceptance criteria, and dependencies
- **Verification guards** enforce executable completion gates
- **Conformance cases** map reusable scenarios to versioned RFC clauses and guards

## Quick Start

```bash
cargo binstall govctl   # or: cargo install govctl
govctl init && govctl status

govctl rfc new "Caching Strategy"
govctl clause new RFC-0001:C-TTL "Cache TTL" -s "Specification" -k normative
govctl adr new "Choose cache backend"
govctl work new --active "implement caching"
```

Upgrade later with `govctl self-update`.

### Agent Integration

Install bundled skills, reviewer agents, and hooks for Claude Code or Codex:

```bash
govctl agent doctor claude && govctl agent install claude
govctl agent doctor codex  && govctl agent install codex
```

Run `govctl agent update <claude|codex|all>` after upgrading `govctl`, then start a new session. Use `/discuss`, `/gov`, `/quick`, `/spec`, `/migrate`, and `/commit` directly in your agent.

## Core Capabilities

- **Canonical CLI & edits:** `list`, `show`, `get`, path-first `edit`, resource lifecycle verbs, and machine-readable `govctl describe --context`.
- **Search:** `govctl search <query>` across RFCs, clauses, ADRs, work items, guards, and conformance cases via a disposable `.govctl/` FTS5 index.
- **Loops & dependencies:** `depends_on` for hard Work Item ordering; `govctl loop start|run` for resumable local round evidence under `.govctl/loops/`.
- **Verification guards:** executable completion checks in `gov/config.toml` (`default_guards`) and per work item (`required_guards`), plus audited waivers. See [Validation & Rendering](https://github.com/govctl-org/govctl/blob/main/docs/guide/validation.md#per-work-item-guards) and [Working with Work Items](https://github.com/govctl-org/govctl/blob/main/docs/guide/work-items.md#per-work-item-guards).
- **Traceability:** `govctl conformance new|trace` links versioned RFC clauses to project scenarios and guards ([Conformance Cases](docs/guide/conformance-cases.md)).
- **Cross-project references:** reference peer projects with `<alias>::<artifact-id>` via `[projects.<alias>]` (`path` or `govctl export -o json` `snapshot`, per-workspace `.govctl/local.toml` overrides, `W0119` drift warnings, and `docs_url` links). See [Cross-Project References](docs/guide/cross-project-references.md).
- **Parallel workspaces:** clone-shared ID reservations, RFC claims, and trunk-scoped release/migrate guards for Git worktrees and Jujutsu workspaces ([Parallel Workspaces](docs/guide/parallel-workspaces.md)).
- **Brownfield & upgrades:** `/migrate` adopts governance incrementally in existing repos; `govctl migrate` upgrades on-disk formats (schemas 3–7; schema 7 adds facets, tracker links, and `export`/`import`).
- **Interactive TUI:** `govctl tui` opens a read-only cockpit with wide-screen live preview (`P`), mouse support, search, loops, tags, and live `check` diagnostics (`R`).

## Documentation & Community

- [User Guide](https://govctl-org.github.io/govctl/) · [Validation & Rendering](https://github.com/govctl-org/govctl/blob/main/docs/guide/validation.md) · [Working with Work Items](https://github.com/govctl-org/govctl/blob/main/docs/guide/work-items.md) · [Changelog](https://github.com/govctl-org/govctl/blob/main/CHANGELOG.md) · [Website](https://govctl.org)
- [Discord](https://discord.gg/buBB9G8Z6n) · [GitHub Issues](https://github.com/govctl-org/govctl/issues) · [GitHub Discussions](https://github.com/govctl-org/govctl/discussions)

## License

MIT

## Star History

<a href="https://star-history.com/#govctl-org/govctl&Date">
 <picture>
   <source media="(prefers-color-scheme: dark)" srcset="https://api.star-history.com/svg?repos=govctl-org/govctl&type=Date&theme=dark" />
   <source media="(prefers-color-scheme: light)" srcset="https://api.star-history.com/svg?repos=govctl-org/govctl&type=Date" />
   <img alt="Star History Chart" src="https://api.star-history.com/svg?repos=govctl-org/govctl&type=Date" />
 </picture>
</a>

---

> _"Discipline is not the opposite of creativity. It is the foundation."_
