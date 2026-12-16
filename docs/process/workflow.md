# Development workflow

Decisions are written down and reviewed **before** code; UI is designed and chosen **before** it is
specified. Rationale: [ADR-0001](../adr/0001-record-architecture-decisions.md).

```text
 idea / feature request
        │
        ▼
 does it add or reshape UI? ──no──────────────────────────┐
        │ yes                                             │
        ▼                                                 │
 /ux-proposal → docs/ux/NNNN-topic/ (2–3 HTML options)    │
        │  maintainer reviews in a browser                │
        ▼                                                 │
 /ux-decide → proposal "Decided"                          │
        │                                                 │
        ▼                                                 ▼
 /adr-new (or adjust existing ADR) → ADR "Proposed", links the UX decision
        │  maintainer reviews
        ▼
 maintainer accepts → ADR "Accepted" (/adr-status NNNN Accepted)
        │
        ▼
 /implement-adr NNNN → branch, code + tests, tick ADR checklist, update index
        │
        ▼
 PR (template: ADR link, UX link, tests, security) → CI green → squash-merge
        │
        ▼
 all checklist items done → ADR "Implemented"
```

## Rules

- **No code without an Accepted ADR.** Exempt: docs, typo fixes, dependency bumps, CI/tooling
  fixes that do not change a decision.
- **Only the maintainer accepts or rejects** ADRs and picks UX options. Claude drafts and stops.
- **Progress lives in the ADR**: its implementation checklist and `Implementation` field, mirrored
  in [docs/adr/README.md](../adr/README.md). Update them in the same PR as the code.
- If implementation reveals the ADR is wrong, amend the ADR first (back to `Proposed` if the
  decision changes materially), then continue.
- One PR = one reviewable step. Conventional Commits. Never push to `main` directly.

## Checking progress

Run `/adr-status` for a report of Proposed, planned/in-progress and implemented decisions.
