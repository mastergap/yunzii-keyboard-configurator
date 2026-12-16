---
name: implement-adr
description: Implement the next step(s) of an Accepted ADR on a branch, with tests, updating the ADR checklist and index, then open a PR. Use when the user asks to build something covered by an ADR.
argument-hint: "<NNNN> [specific checklist step]"
---

# Implement an ADR

Arguments: $ARGUMENTS

## 1. Check the gates (stop if any fails)

- The ADR exists and its status is **Accepted**. If it is `Proposed`, ask the user to accept it
  first. Never accept it yourself.
- If the work touches UI, the ADR links a **Decided** UX proposal in `docs/ux/`. If not, stop and
  suggest `/ux-proposal`.
- The step you are about to do is in the ADR's implementation checklist. If the work needs
  something the ADR does not cover, propose an ADR amendment first.

## 2. Implement

- `git switch -c <type>/adr-NNNN-<short-step>` from an up-to-date `main`.
- Implement the smallest step that can be reviewed alone. Follow the engineering and security
  rules in `CLAUDE.md`.
- Add or update tests. Run format, lint (warnings as errors) and tests; all must pass.
- Run `/security-review` on the change if it touches device I/O, file handling, CI or
  dependencies.

## 3. Track progress (same branch, same PR)

- Tick the completed checklist items in the ADR, set `Implementation: In progress` (or
  `Implemented` when every item is ticked), and add a Changelog line.
- Update the ADR's row in `docs/adr/README.md`.

## 4. Open the PR

- Commit with Conventional Commits, push the branch, and open a PR with `gh pr create`, filling
  the PR template (ADR link, UX link, tests, security checklist).
- Report the PR link and the ADR's remaining unchecked steps.
