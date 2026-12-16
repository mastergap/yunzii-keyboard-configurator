---
name: ux-decide
description: Record the user's choice for a UX proposal (status Decided) and then create or adjust the ADR that implements it. Use right after the user picks a UX option.
argument-hint: "<NNNN> <chosen option and any tweaks>"
---

# Record a UX decision

Arguments: $ARGUMENTS

1. Open `docs/ux/NNNN-*/README.md`. Confirm the choice matches what the user said in this
   conversation; if it is ambiguous, ask.
2. If the user asked for tweaks or a mix of options, produce `final.html` (same rules as
   `/ux-proposal`) and have the user confirm it.
3. Fill the `Decision` section: chosen option (or `final.html`), rationale, tweaks, rejected
   alternatives and why. Set `Status: Decided` and add the date.
4. Update the row in `docs/ux/README.md`.
5. Find ADRs affected by this decision:
   - If one exists, update it (UX reference, decision details, implementation checklist) and add
     a Changelog line. If it was already Accepted and the decision changes it materially, set it
     back to `Proposed` and tell the user.
   - Otherwise draft a new one with the `/adr-new` steps.
6. Stop and ask the user to review / accept the ADR. No code yet.
