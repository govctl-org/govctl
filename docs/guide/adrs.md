# Working with ADRs

ADRs (Architectural Decision Records) live in `gov/adr/ADR-NNNN.toml` and record _why_ a design direction was chosen over alternatives.

## Creating & Editing ADRs

```bash
govctl adr new "Use Redis for caching"
govctl adr edit ADR-0003 refs --add RFC-0001
govctl adr edit ADR-0003 tags --add caching
govctl adr edit ADR-0003 context --set --stdin <<'EOF'
We need sub-millisecond reads with persistence.
EOF
govctl adr edit ADR-0003 decision --set "Use Redis."
govctl adr edit ADR-0003 consequences --set "Faster reads; adds operational dependency."
```

Manage structured alternatives with dot/bracket paths (quote bracketed paths in shells):

```bash
govctl adr edit ADR-0003 alternatives --add "Redis"
govctl adr edit ADR-0003 "alternatives[0].pros" --add "Sub-ms reads, persistence"
govctl adr edit ADR-0003 "alternatives[0].cons" --add "Extra service to operate"
govctl adr edit ADR-0003 "alternatives[0]" --tick accepted
govctl adr edit ADR-0003 alternatives --add "Memcached"
govctl adr edit ADR-0003 "alternatives[1]" --tick rejected
govctl adr edit ADR-0003 "alternatives[1].rejection_reason" --set "No persistence"
```

## Status Lifecycle

```text
proposed -> accepted -> superseded
         \-> rejected
```

```bash
govctl adr accept ADR-0003              # Requires >=1 accepted alternative (and >=1 rejected if >=2 exist)
govctl adr accept ADR-0003 --force      # Historical backfill when alternatives cannot be recovered
govctl adr reject ADR-0003
govctl adr supersede ADR-0001 --by ADR-0005
govctl adr list [accepted|--tag caching]
govctl adr show ADR-0003 [--history]
```

Record only options actually considered (an uncontested decision needs only one accepted alternative). Accepted ADRs are superseded, not deprecated.
