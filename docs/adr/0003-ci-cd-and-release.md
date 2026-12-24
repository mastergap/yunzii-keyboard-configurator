# 0003. CI/CD and release pipeline

- **Status:** Accepted
- **Implementation:** In progress
- **Date:** 2026-12-16
- **Supersedes / Superseded by:** —
- **UX reference:** —

## Context

The repository is public on GitHub. We need test, build and publish pipelines that produce
trustworthy binaries for macOS, Windows and Linux. This depends on the stack in ADR-0002 (Rust),
so it is implemented after ADR-0002 is accepted. Stack-agnostic checks (`repo-checks.yml`) already
exist under ADR-0004.

## Decision drivers

- Every PR is tested on all three OSes.
- Releases are reproducible from a tag, verifiable (checksums + provenance), and built only by CI.
- Supply-chain hygiene: pinned actions, least-privilege tokens, audited dependencies.

## Considered options

### Option A: GitHub Actions with native runners per OS (recommended)

`ubuntu-latest`, `macos-latest` (universal binary via both targets), `windows-latest`.
**Pros:** native toolchains, simplest, free for public repos. **Cons:** macOS runners are slower.

### Option B: cross-compilation from Linux only

**Pros:** faster, cheaper. **Cons:** GUI + HID native deps make cross-compiling fragile, especially
for macOS (SDK licensing) and Windows.

## Decision

Option A, with three workflows:

1. **`ci.yml`** (push to `main`, pull requests): `cargo fmt --check`, `cargo clippy -- -D warnings`,
   `cargo test` on the 3-OS matrix; `cargo deny check` (licenses, advisories, bans, sources); build
   check. Rust cache keyed on `Cargo.lock`.
2. **`release.yml`** (tag `v*.*.*`): build release artifacts per OS: Linux (`.tar.gz`, AppImage,
   `.deb` later), macOS (universal `.dmg`/`.zip`), Windows (`.zip`/`.msi` later); generate
   `SHA256SUMS`; attest build provenance with `actions/attest-build-provenance`; publish a GitHub
   Release (draft first, then published by the maintainer).
3. **`repo-checks.yml`** (exists): actionlint + gitleaks.

Code signing / notarization (Apple Developer ID, Windows Authenticode) is a later decision: it
needs paid certificates and secrets handling.

## Consequences

- Positive: consistent quality gate; verifiable releases (`gh attestation verify`).
- Negative: unsigned binaries trigger Gatekeeper/SmartScreen warnings until signing is added;
  document the workaround in the README.

## Security considerations

- All actions pinned to commit SHAs; Dependabot keeps them updated.
- Default `permissions: contents: read`; only the release job gets `contents: write`,
  `id-token: write` and `attestations: write`.
- No secrets exposed to pull-request workflows; no `pull_request_target`.
- Release builds run only from tags on `main`; tags protected by a ruleset.
- `cargo deny` blocks known-vulnerable crates and incompatible licenses.

## Implementation plan

- [x] `ci.yml`: fmt, clippy, test matrix, cargo-deny
- [x] Add `cargo` ecosystem to Dependabot
- [ ] `release.yml`: per-OS artifacts, `SHA256SUMS`, provenance attestation, draft release
- [ ] Tag protection ruleset for `v*`
- [ ] README: install + verify instructions (`gh attestation verify`, checksums)
- [ ] (Later, separate ADR) code signing and notarization

## Changelog

- 2026-12-16 — Proposed
- 2026-12-17 — Accepted by the maintainer (confirmed in session; status recorded here)
- 2026-12-17 — `ci.yml` (fmt + cargo-deny on Linux; clippy + test on Linux, macOS, Windows) and Dependabot for cargo added. Third-party actions: only `actions/cache` (first-party, SHA-pinned); `cargo-deny` is installed from its release with a verified checksum
- 2026-12-24 — macOS leaves the pull-request checks (runner queue times of 10+ minutes made it unusable as a merge gate). It still runs on pushes to `main`, nightly and on demand, and Linux and Windows stay required on PRs. Only the CI trigger changes; the three-OS matrix decision stands.
