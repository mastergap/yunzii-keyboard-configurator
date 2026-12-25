# Architecture Decision Records

We write an ADR **before** writing code for any significant decision, and we track its
implementation progress here. Process: [../process/workflow.md](../process/workflow.md).
Template: [template.md](template.md).

## Index

| #    | Title                                                         | Status   | Implementation | UX ref |
| ---- | ------------------------------------------------------------- | -------- | -------------- | ------ |
| 0001 | [Record architecture decisions](0001-record-architecture-decisions.md) | Accepted | Implemented    | —      |
| 0002 | [Application stack](0002-application-stack.md)                | Accepted | Implemented    | —      |
| 0003 | [CI/CD and release pipeline](0003-ci-cd-and-release.md)       | Accepted | In progress    | —      |
| 0004 | [Security baseline](0004-security-baseline.md)                | Accepted | In progress    | —      |
| 0005 | [Protocol discovery and device access](0005-protocol-discovery-and-device-access.md) | Accepted | In progress | —      |
| 0006 | [App shell and navigation](0006-app-shell-and-navigation.md) | Accepted | Implemented | [UX 0001](../ux/0001-app-shell/README.md) |
| 0007 | [Linux device access setup](0007-linux-device-access-setup.md) | Accepted | In progress | [UX 0002](../ux/0002-linux-device-access/README.md) |
| 0008 | [Writing configuration to the keyboard](0008-writing-to-the-keyboard.md) | Accepted | In progress | [UX 0003](../ux/0003-apply-verification-and-restore/README.md) |
| 0009 | [Key assignment view and edit model](0009-key-assignment-view-and-edit-model.md) | Accepted | Implemented | [UX 0004](../ux/0004-key-assignment/README.md) |
| 0010 | [Profile switching in the app](0010-profile-switching-in-the-app.md) | Accepted | Implemented | [UX 0005](../ux/0005-profile-switching/README.md) |
| 0011 | [Fn layer overview](0011-fn-layer-overview.md) | Accepted | Implemented | [UX 0006](../ux/0006-fn-layer-overview/README.md) |
| 0012 | [Lighting view and write](0012-lighting-view-and-write.md) | Proposed | Not started | [UX 0007](../ux/0007-lighting/README.md) |

## Legend

**Status** (the decision):

- `Proposed`: drafted, waiting for the maintainer's review. No code yet.
- `Accepted`: approved; implementation may start.
- `Rejected`: considered and declined (kept for the record).
- `Deprecated`: no longer relevant.
- `Superseded by NNNN`: replaced by a newer ADR.

**Implementation** (progress, meaningful once Accepted):

- `Not started` → `In progress` (some checklist items done) → `Implemented` (all done).

The ADR file is the source of truth; this table must match it. Only the maintainer moves an ADR
to `Accepted` or `Rejected`.
