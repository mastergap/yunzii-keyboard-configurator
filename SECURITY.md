# Security policy

## Reporting a vulnerability

Please **do not open a public issue** for security problems. Report them privately through
GitHub's [private vulnerability reporting](../../security/advisories/new) ("Security" tab →
"Report a vulnerability").

Please include the affected version or commit, your OS, steps to reproduce, and the impact.
You can expect a first answer within 7 days. Fixes are released as soon as practical, and
reporters are credited unless they prefer otherwise.

## Scope

In scope: this repository's code, its release binaries and CI workflows. For example: memory
safety or crashes triggered by device data or config files, commands sent to the keyboard that the
user did not request, supply-chain issues in dependencies or workflows.

Out of scope: vulnerabilities in the keyboard firmware or in the vendor's own software (report
those to the vendor).

## Supported versions

Until 1.0, only the latest release receives security fixes.

## Security principles

See [ADR-0004: Security baseline](docs/adr/0004-security-baseline.md). In short: the app works
offline, treats device data as untrusted, never flashes firmware, and releases are built by CI
with checksums and build provenance.
