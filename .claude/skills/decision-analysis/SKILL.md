---
name: decision-analysis
description: "Stress-test consequential design options with premortem and backcast reasoning, then return a risk-calibrated recommendation to the owning governance workflow"
---

# Decision Analysis

Stress-test consequential design choices for `discuss` or `adr-writer`. Analysis only: no artifacts, lifecycle changes, code, Work Items, or VCS ops.

Use deep analysis for hard-to-reverse or high-risk trade-offs; use a brief comparison for reversible choices; skip when a normative RFC already decides the answer.

## Hard Stops

- Do not invent scenarios, probabilities, or unsupported confidence.
- Never recommend behavior conflicting with a normative RFC or turn an ADR into new obligations.
- No implementation experiments before the lifecycle permits implementation.
- Escalate unknowns that could reverse the ranking or cross authority boundaries.

## Method

1. **Frame:** decision, real options, constraints, success criteria, facts vs assumptions, and rank-flipping evidence.
2. **Premortem:** concrete failure per option — material causes, early signals, impact, prevention (spec drift, coupling, migration/data loss, verification gaps, operational cost).
3. **Backcast:** trace prerequisites, dependencies, and signals needed for success.
4. **Recommend:** `Go`, `No-Go`, or `Conditional Go` with preferred option, required conditions, pivot triggers, and smallest lifecycle-valid de-risking step.

## Destinations

- Obligations / compatibility / validation → **RFC**
- Context / alternatives / choice / consequences → **ADR** (durable rationale only; never paste full analysis)
- Scope / criteria / mitigation → **Work Item**; repeatable checks → **Guard**
- Assumptions / temporary evidence → **Discussion or final response**
