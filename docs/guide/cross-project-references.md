# Cross-Project References

Collaborating `govctl` projects can reference peer artifacts with `<alias>::<artifact-id>` ([[RFC-0012]]). Cross-project references are strictly offline and read-only, scoped to `govctl check`, `govctl render`, and `govctl show` (no cross-repo writes, locks, or Conformance Case bindings).

## Syntax

```text
refs = ["govctl::RFC-0011", "govctl::RFC-0011:C-EXPORT"]
// Inline prose & source comments: [[govctl::RFC-0011:C-EXPORT]]
```

`<alias>` must match `^[a-z][a-z0-9_-]*$` and be declared under `[projects.<alias>]`. Unqualified IDs remain local.

## Configuration & Resolution

Declare peers in `gov/config.toml`:

```toml
# Independent multi-repo (recommended: offline snapshot from `govctl export -o json`)
[projects.govctl]
snapshot = "gov/external/govctl.export.json"
docs_url = "https://govctl-org.github.io/govctl"
missing = "warn"   # warn (default) | error | ignore

# Monorepo / submodule (fixed in-repo relative path)
[projects.core]
path = "submodules/core"
```

Refresh a snapshot from the peer repo with:

```bash
mkdir -p gov/external \
  && (cd /path/to/govctl && govctl export -o json) > gov/external/govctl.export.json.tmp \
  && mv gov/external/govctl.export.json.tmp gov/external/govctl.export.json
```

To also validate `[[<alias>::<artifact-id>]]` comments in source files, set `[source_scan] enabled = true` in `gov/config.toml` (off by default).

For cross-repo local development across parallel Git worktrees or Jujutsu workspaces, override a peer's `path` per workspace without touching tracked files:

- `.govctl/local.toml` (gitignored): `[projects.govctl]` with `path = "/abs/or/rel/path"`
- `GOVCTL_PROJECT_<ALIAS>` env var (`-` -> `_`, uppercased; errors if ambiguous across aliases)

Resolution order: `GOVCTL_PROJECT_<ALIAS>` > `.govctl/local.toml` `path` > `gov/config.toml` `path` > `snapshot` > `missing` policy. If an env or `.govctl/local.toml` override fails to load, `govctl` reports the error and falls back directly to any valid `snapshot` without trying `gov/config.toml`'s `path`.

## Validation & Rendering

- **Always checked offline:** declared alias (`E1701`), valid target ID (`E1702`), and [[RFC-0000:C-REFERENCE-HIERARCHY]] (`E0112`/`E0306`/`E0404`).
- **When resolved:** target exists (`E1703`), normative RFCs cannot cite draft peer RFCs (`E1705`), deprecated/superseded targets warn (`W0107`) in reviewable artifacts (draft RFCs, proposed ADRs, non-done Work Items) and scanned source files, and mismatches between local `path` and `snapshot` warn (`W0119`). Unresolved peers follow `missing` (`W0118`/`E1704`).
- **Rendering & export:** valid `http(s)` `docs_url` renders RFC/ADR/Work links to `<docs_url>/<kind>/<id>.html` and Clauses to `<docs_url>/rfc/<rfc-id>.html#<anchor>` (for example `/rfc/RFC-0011.html#rfc-0011c-export`); otherwise renders plain `<alias>::<artifact-id>`. `govctl export -o json` preserves `<alias>::<artifact-id>` in `refs`.
