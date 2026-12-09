# Parallel Workspaces

When multiple agents share one clone via Git worktrees or Jujutsu workspaces, `govctl` coordinates IDs, RFC version claims, and trunk-scoped commands using clone-shared VCS storage ([[RFC-0010]]). Single checkouts and non-VCS directories behave unchanged; unreadable shared state degrades to single-checkout mode with `W0115`.

## Local State Layout

Neither location is committed or governed:

| Scope           | Contents                                      | Location                                                                                |
| --------------- | --------------------------------------------- | --------------------------------------------------------------------------------------- |
| Workspace-local | Search index, loops, write lock, `local.toml` | `.govctl/` at workspace root                                                            |
| Clone-shared    | ID reservations, RFC claims, presence         | git: `<git-common-dir>/govctl/registry/<hash>/`; jj: `.jj/repo/govctl/registry/<hash>/` |

`govctl status` prints exact paths under **Local State**. `<hash>` isolates multiple `govctl` roots inside a monorepo; colocated jj+git repos use the jj store. Delete any leftover pre-v0.23 `gov/.govctl.lock` only after all agents upgrade.

## IDs, Claims & Presence

- **IDs:** reserved across workspaces on creation and checked against shared history so deleted IDs are not reused.
- **RFC claims:** version-semantics verbs (`bump`, `finalize`, `advance`, `deprecate`, `supersede`) take an exclusive claim; conflicting workspaces fail with `E0824`. Content/clause edits never block (they warn with `W0116`).
- **Presence:** `govctl status` lists Work Items active in other workspaces (informational only; never blocks).

```bash
govctl claim list
govctl claim release RFC-0001
govctl claim steal RFC-0001   # Audited takeover
```

Claims expire when their workspace disappears or stays inactive for `workspace.claim_ttl_days` (default `7` in `gov/config.toml`).

## Primary Workspace & Trunk-Scoped Commands

`govctl release`, `govctl release undo`, and `govctl migrate` must run in the primary workspace (git's main working tree, or jj's `workspace.primary`, defaulting to `"default"`). Secondary workspaces fail with `E0823` without changing files. If the primary cannot be determined (missing VCS, bare repo, shared jj working-copy commit, or unknown `workspace.primary`), commands run with warning `W0114`.
