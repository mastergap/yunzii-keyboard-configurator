# 0004. Security baseline

- **Status:** Accepted
- **Implementation:** In progress
- **Date:** 2026-12-16
- **Supersedes / Superseded by:** —
- **UX reference:** —

## Context

The app talks directly to USB hardware and is distributed publicly as binaries. A malicious or
buggy device response, a compromised dependency or CI action, or an accidental firmware command
could harm users or brick keyboards. We set a baseline before any code exists.

## Decision drivers

- Protect users' keyboards (no bricking) and machines (no code execution from device data).
- Protect the supply chain (dependencies, CI, releases).
- Keep the app offline and private.

## Considered options

### Option A: explicit baseline enforced by repo settings, CI and CLAUDE.md (chosen)

### Option B: ad-hoc security reviews only

Rejected: inconsistent, easy to forget with AI-assisted development.

## Decision

**Application**

1. Device data is untrusted: validate lengths and values of every HID report; no `unsafe` code in
   our crates without an ADR.
2. No firmware-update, bootloader or factory-reset commands unless a specific Accepted ADR covers
   them and the UI asks for explicit confirmation.
3. Offline only: no telemetry, analytics, auto-update or other network access at runtime.
4. Local files (config backups) are parsed defensively with size limits and schema validation.

**Repository and supply chain**

5. Secret scanning with push protection, Dependabot alerts and security updates, private
   vulnerability reporting ([SECURITY.md](../../SECURITY.md)).
6. GitHub Actions pinned to full commit SHAs, least-privilege `permissions:`, kept updated by
   Dependabot; no `pull_request_target`; no untrusted input interpolated into `run:`.
7. `repo-checks.yml`: actionlint (workflow lint) and gitleaks (secret scan) on every push/PR.
8. `main` protected: PRs required, status checks required, no force-push or deletion.
9. Rust dependencies audited with `cargo-deny` (advisories, licenses, sources); see ADR-0003.

## Consequences

- Positive: a clear, reviewable security bar for every change.
- Negative: some friction (SHA pinning, PR-only `main`).

## Security considerations

This ADR is the security baseline; other ADRs must state how they comply with it.

## Implementation plan

- [x] `SECURITY.md` with private vulnerability reporting
- [x] `CLAUDE.md` security rules
- [x] Dependabot for GitHub Actions
- [x] `repo-checks.yml` (actionlint + gitleaks), SHA-pinned, read-only permissions
- [x] GitHub settings: secret scanning + push protection, Dependabot alerts/updates, private
      vulnerability reporting
- [x] Branch protection on `main`
- [x] `cargo-deny` + `#![forbid(unsafe_code)]` (with ADR-0002 implementation)
- [ ] HID report validation helpers + fuzz/property tests (with the protocol ADR)

## Changelog

- 2026-12-16 — Accepted; repository baseline implemented with the project bootstrap
- 2026-12-17 — `cargo-deny` config added (`deny.toml`); `unsafe_code = forbid` is set in the workspace lints
