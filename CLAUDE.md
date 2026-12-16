# CLAUDE.md

Offline, cross-platform (macOS, Windows, Linux) configurator for the **Yunzii B75 Pro** keyboard,
replacing the vendor's web configurator. Unofficial project, not affiliated with Yunzii.

Goal: **functional parity** with the vendor app (see
[docs/research/web-configurator-features.md](docs/research/web-configurator-features.md)) with a
**new, modern look**. Never copy the vendor's visuals, assets or code.

## The workflow gate (mandatory)

Read [docs/process/workflow.md](docs/process/workflow.md). In short:

1. **No production code without an `Accepted` ADR** in [docs/adr/](docs/adr/) that covers it.
   If none exists, draft one with `/adr-new` (status `Proposed`) and **stop** for the user's review.
   Do not mark an ADR `Accepted` yourself: only the user accepts ADRs.
2. **UI work needs a `Decided` UX proposal first.** If a change adds or reshapes UI, create HTML
   proposals with `/ux-proposal`, and stop. After the user picks an option, record it with
   `/ux-decide`, then write or adjust the ADR to reference it.
3. **Implementation tracks progress in the ADR.** Use `/implement-adr`. In the same change as the
   code, tick the ADR's implementation checklist and update its row in
   [docs/adr/README.md](docs/adr/README.md) (`Not started` → `In progress` → `Implemented`).
   Use `/adr-status` to report what is planned vs implemented.

Exempt from the gate: docs, typo fixes, dependency bumps, and CI/tooling fixes that do not change
an ADR's decision.

## Engineering rules

- Stack: see ADR-0002 (until it is Accepted, do not scaffold application code).
- Small, focused modules. Keep the device/protocol layer separate from the UI and free of UI types.
- Every behaviour change comes with tests. Protocol encoding/decoding is unit-tested against
  recorded byte fixtures; no test may require a physical keyboard unless marked as a hardware test.
- No dead code, no commented-out code, no TODOs without an issue or ADR reference.
- Conventional Commits (`feat:`, `fix:`, `docs:`, `chore:`, `ci:`, `refactor:`, `test:`).
- Work on a branch and open a PR. **Never push to `main` directly and never force-push.**
- Before opening a PR: formatting, linting (warnings are errors) and tests pass locally.

## Security rules

- **Device input is untrusted.** Bounds-check and validate every HID report before use; never
  index or allocate from device-supplied lengths without limits. No `unsafe` without an ADR.
- **Never send firmware-update, bootloader or factory-reset commands** unless an Accepted ADR
  explicitly covers that command, and the UI asks for explicit confirmation.
- Write to the device only what the user asked for. Prefer read-before-write and verify after write.
- **Offline by design:** no telemetry, analytics, auto-update or network calls at runtime unless an
  Accepted ADR allows it.
- No secrets in the repo. Never read or print `.env*`, keys or credentials.
- GitHub Actions: pin third-party actions to a full commit SHA (with the version as a comment), set
  least-privilege `permissions:` per workflow/job, never use `pull_request_target` with checkout of
  PR code, never interpolate untrusted `${{ github.event.* }}` into `run:` scripts.
- New dependencies need a justification (in the PR or ADR): maintained, license compatible with
  MIT, small footprint. Prefer the standard library.
- Report vulnerabilities per [SECURITY.md](SECURITY.md).

## Where things live

- `docs/adr/` — architecture decision records + index (`README.md`) + `template.md`
- `docs/ux/` — UX proposals (self-contained HTML) + index
- `docs/research/` — feature inventory, protocol notes and captures
- `docs/process/workflow.md` — the full workflow
- `.claude/skills/` — `/adr-new`, `/adr-status`, `/ux-proposal`, `/ux-decide`, `/implement-adr`
