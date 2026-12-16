# 0001. Record architecture decisions

- **Status:** Accepted
- **Implementation:** Implemented
- **Date:** 2026-12-16
- **Supersedes / Superseded by:** —
- **UX reference:** —

## Context

The project is built largely with an AI coding assistant (Claude Code). Without a written record,
decisions get made implicitly in code, are hard to review, and get revisited repeatedly. We also
want to know at any time what is planned and what is already built.

## Decision drivers

- Decisions must be reviewed by the maintainer before code is written.
- Progress (planned vs implemented) must be visible without reading the code.
- UI changes must be designed and chosen visually before they are specified and built.

## Considered options

### Option A: ADRs with status + implementation tracking, UX proposals first

Lightweight Markdown ADRs (MADR-style) in `docs/adr/` with a decision status and an
implementation checklist, an index table, and HTML UX proposals in `docs/ux/` that feed ADRs.
**Pros:** reviewable in PRs, versioned with the code, simple. **Cons:** needs discipline to keep
the index in sync.

### Option B: GitHub issues/projects only

**Pros:** built into GitHub. **Cons:** decisions are not versioned with code, hard for the
assistant to consult offline, rationale gets lost in comment threads.

## Decision

Option A. The workflow is described in [docs/process/workflow.md](../process/workflow.md) and
enforced through `CLAUDE.md` and the project skills (`/adr-new`, `/adr-status`, `/ux-proposal`,
`/ux-decide`, `/implement-adr`).

## Consequences

- Positive: every significant change has a reviewed rationale and a visible progress state.
- Negative: some overhead for small decisions; trivial changes are exempt (see `CLAUDE.md`).

## Security considerations

ADRs must contain a Security considerations section, which forces threat thinking per decision.

## Implementation plan

- [x] ADR template and index (`docs/adr/`)
- [x] UX proposal process and index (`docs/ux/`)
- [x] Workflow documentation (`docs/process/workflow.md`)
- [x] `CLAUDE.md` rules and project skills (`.claude/skills/`)

## Changelog

- 2026-12-16 — Proposed, Accepted and Implemented with the project bootstrap
