## What and why

<!-- Short description of the change. -->

## Decision trail

- ADR: <!-- docs/adr/NNNN-....md (must be Accepted), or "exempt: docs/typo/deps/ci fix" -->
- UX proposal: <!-- docs/ux/NNNN-.../ (Decided), or "n/a" -->
- [ ] ADR implementation checklist and `docs/adr/README.md` updated in this PR

## Tests

- [ ] Tests added/updated for the behaviour change
- [ ] Format, lint (warnings as errors) and tests pass locally

## Security checklist

- [ ] Device data is validated (lengths/values) before use; no new `unsafe`
- [ ] No firmware/bootloader/factory-reset commands (or covered by an Accepted ADR)
- [ ] No network access, telemetry or secrets added
- [ ] New dependencies justified (maintained, MIT-compatible license) or none added
- [ ] Workflow changes: actions SHA-pinned, least-privilege `permissions:`
