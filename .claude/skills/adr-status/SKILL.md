---
name: adr-status
description: Report which ADRs are planned vs implemented, or update one ADR's status / implementation progress and keep the ADR index in sync. Use when asked about project progress or after the user accepts/rejects an ADR.
argument-hint: "[NNNN <new status or progress note>]"
---

# ADR status

Arguments: $ARGUMENTS

## With no arguments: report

1. Read every `docs/adr/NNNN-*.md` file (the files are the source of truth, not the index).
2. Report in three groups:
   - **Proposed** (awaiting the user's decision)
   - **Accepted, planned / in progress**, with checklist progress (`3/7 steps`) and the next
     unchecked step
   - **Implemented**, plus Rejected / Deprecated / Superseded in one line each
3. If `docs/adr/README.md` disagrees with any file, list the mismatches and fix the index.

## With arguments: update

1. Apply the change to the ADR file:
   - Status values: `Proposed`, `Accepted`, `Rejected`, `Deprecated`, `Superseded by NNNN`.
     Only set `Accepted` or `Rejected` when the user said so in this conversation.
   - Implementation values: `Not started`, `In progress`, `Implemented`. Set `Implemented` only
     when every checklist item is ticked.
   - Tick checklist items that are verifiably done (link the PR or commit if known).
   - Append a Changelog line: `YYYY-MM-DD — <what changed>`.
2. When superseding, also update the superseded ADR's status and link both ways.
3. Update the matching row in `docs/adr/README.md`.
