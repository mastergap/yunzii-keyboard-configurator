---
name: adr-new
description: Draft a new Architecture Decision Record (status Proposed) from the template and add it to the ADR index. Use before writing any code for a decision that is not yet covered by an Accepted ADR.
argument-hint: "<short decision title>"
---

# Draft a new ADR

Title: $ARGUMENTS

1. Read `docs/adr/README.md` and list `docs/adr/` to find the highest ADR number. The new number is
   that plus one, zero-padded to 4 digits.
2. Check that no existing ADR already covers this decision. If one does, propose amending or
   superseding it instead, and stop.
3. Copy `docs/adr/template.md` to `docs/adr/NNNN-<kebab-case-title>.md` and fill it in:
   - `Status: Proposed`, `Implementation: Not started`, today's date.
   - Context, decision drivers, at least two considered options with honest pros/cons, the
     recommended decision, consequences.
   - **Security considerations** are mandatory (write "None identified" plus why, if so).
   - **UX reference**: if the decision affects UI, link a `Decided` proposal in `docs/ux/`. If none
     exists, say so and recommend running `/ux-proposal` first.
   - **Implementation plan**: a checklist of small, verifiable steps (each one PR-sized).
   - Changelog: `YYYY-MM-DD — Proposed`.
4. Add a row to the index table in `docs/adr/README.md` (keep it sorted by number).
5. Do **not** write implementation code and do **not** set the status to `Accepted`: only the
   user accepts ADRs. End by summarising the decision and asking the user to review it.
