# Working with RFCs

RFCs are normative specifications composed of metadata (`gov/rfc/RFC-NNNN/rfc.toml`) and atomic Clauses (`clauses/C-*.toml`).

## Creating & Editing RFCs

```bash
govctl rfc new "Feature Title"             # Auto-assign ID (or --id RFC-0010)
govctl rfc edit RFC-0010 refs --add RFC-0001
govctl rfc edit RFC-0010 tags --add api
govctl rfc edit RFC-0010 owners --add "@co-maintainer"
govctl rfc list [normative|impl|--tag api]
govctl rfc show RFC-0010
```

Editable fields use the unified [Canonical Edit Surface](./getting-started.md#canonical-edit-surface). Lifecycle-owned fields (version, changelog dates, Clause `since`) use dedicated verbs. Current-version changelog corrections use `rfc edit RFC-0010 changelog.summary --set ...` or `rfc bump --change "fix: ..."`.

## Working with Clauses

Every Clause operation uses the root `govctl clause` namespace:

```bash
govctl clause new RFC-0010:C-SCOPE "Scope" -s "Specification" -k normative
govctl clause edit RFC-0010:C-SCOPE text --set --stdin <<'EOF'
The system MUST validate all inputs.
EOF
govctl clause list [RFC-0010|--tag core]
govctl clause show RFC-0010:C-SCOPE
govctl clause delete RFC-0010:C-MISTAKE -f   # Only unreferenced draft or current normative/spec clauses
```

`since` is assigned automatically: on finalization for draft clauses, immediately for clauses added in normative `spec`, and on the next version bump for clauses added post-`spec`. Inherited clauses in sealed versions are `deprecate`d or `supersede`d, never deleted.

## Status & Phase Lifecycles

```text
Status: draft -> normative -> deprecated
Phase:  spec  -> impl -> test -> stable
```

```bash
govctl rfc finalize RFC-0010 normative
govctl rfc advance RFC-0010 impl|test|stable
govctl rfc deprecate RFC-0010
```

- `spec -> impl` requires `status = normative`, resolved `since` on every clause, and seals the RFC content signature.
- `impl -> test -> stable` require the sealed signature to match. Code-only bug fixes do not require editing the RFC; content amendments require a version bump before advancing.

## Versioning

```bash
govctl rfc bump RFC-0010 --patch -m "Fix typo in C-SCOPE"
govctl rfc bump RFC-0010 --minor -m "Add clause for edge case"
govctl rfc bump RFC-0010 --major -m "Publish 1.0 contract"
```

- Draft RFCs finalize (never bump); deprecated RFCs cannot bump.
- A version-changing bump starts a new `spec` candidate from `impl`, `test`, or `stable`. While in `spec`, continue editing freely without bumping again until `advance impl` seals the version.
- Bump flags are literal SemVer components (pre-1.0 breaking changes use `--minor`; reserve `--major` for `1.0.0`).
