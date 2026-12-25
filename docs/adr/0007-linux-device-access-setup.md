# 0007. Linux device access setup

- **Status:** Accepted
- **Implementation:** In progress
- **Date:** 2026-12-24
- **Supersedes / Superseded by:** —
- **UX reference:** [UX 0002](../ux/0002-linux-device-access/README.md) (Decided: Option C, banner under the top bar)

## Context

On Linux a normal user cannot open the keyboard's hidraw node. The repo ships a udev rule
(`packaging/linux/70-yunzii-b75-pro.rules`, interface 2 only) and `docs/linux-udev.md`, but
nothing installs it. A user who downloads the app sees the keyboard as "Detected" and then every
read fails. The connection chip only enumerates devices and never opens one, so a permission
failure is not represented. ADR-0002 requires packaging to ship or document the rule; this ADR
decides how users actually get it.

Constraints: the app is offline by design (ADR-0004), must not run as root, and Flatpak/Snap
sandboxes cannot install host udev rules.

## Decision drivers

- A first-time Linux user should reach a working app without reading docs.
- Least privilege: the app itself never runs as root and never gets broad file-write rights.
- The privileged action must be small, fixed and auditable.
- Works for packages, AppImage and plain tarballs.
- No network, no new heavy dependencies.

## Considered options

### Option A: Docs only

Keep `docs/linux-udev.md`; users copy the commands. **Pros:** nothing to build, no privileged
code. **Cons:** poor first-run experience; the app still fails opaquely.

### Option B: Distro packages ship the rule

`.deb`, `.rpm` and Arch packages install the rule to `/usr/lib/udev/rules.d/`. **Pros:** the
standard, zero-friction route; rule removed with the package. **Cons:** does not help AppImage or
tarball users; needs packaging work.

### Option C: In-app setup through `pkexec`

A "Set up keyboard access" action runs `pkexec` on a small helper script bundled with the app.
The helper installs only the bundled rule to a fixed path, reloads udev and retriggers hidraw.
**Pros:** one click for any install type; polkit shows the system password prompt and the app
never sees the password. **Cons:** a privileged code path to keep tight; needs `pkexec` (polkit);
useless inside Flatpak.

### Option D: Run the whole app as root or add a setuid helper

**Pros:** none worth having. **Cons:** large attack surface, rejected outright.

## Decision

Combine B, C and A as layers:

1. **Packages** (B) ship the rule in `/usr/lib/udev/rules.d/` where a package format exists.
2. **In-app setup** (C) for AppImage/tarball installs:
   - The device layer reports a new state, **found, but no permission**, when the node exists but
     opening it fails with a permission error. The chip and a setup prompt use it (UI per UX 0002 Option C: an amber banner with Set up access, Details and Manual commands).
   - The user confirms in the app, which shows the exact rule text and target path.
   - The app runs `pkexec` on a bundled helper with **no user-controlled arguments**. The helper
     installs the rule it ships with to `/etc/udev/rules.d/70-yunzii-b75-pro.rules`, runs
     `udevadm control --reload-rules` and `udevadm trigger --subsystem-match=hidraw`, and exits.
   - If `pkexec` is missing, cancelled or fails, the app shows the manual commands with a Copy
     button and an undo hint (delete that file).
   - After installation the app rescans; if the node is still unreadable it asks the user to
     replug the keyboard.
3. **Docs** (A) stay as the fallback and are updated to match.

Inside Flatpak the app does not offer the pkexec action; it shows the manual commands for the
host plus a note.

## Consequences

- Positive: first run works in one click on most distros; packages need no user action; the
  failure is explained instead of opaque.
- Negative / trade-offs: one small privileged helper to maintain and review; the rule exists in
  two places (repo file and bundled copy) and must stay in sync; polkit-less systems fall back to
  the terminal.
- Follow-up decisions needed: packaging formats and which ones to build (ADR-0003); whether CI
  should run `udevadm verify` on the rule.

## Security considerations

- **Privilege boundary:** the helper takes no arguments, reads no user-supplied paths and writes
  one fixed destination from a file bundled with the app. It is invoked by absolute path, with a
  cleared environment. A tampered app directory is out of scope (the user already runs that code),
  but the helper must not follow symlinks at the destination and writes atomically with mode 0644.
- **Scope of access granted:** interface 2 only (USB 3151:4015); the keystroke interfaces are not
  exposed (`uaccess` is tagged on interface 2 alone, verified by `packaging/linux/check-udev-rule.sh`).
- **Consent:** nothing is installed without an explicit in-app confirmation showing the file
  contents, followed by the system's own polkit prompt. The app never handles the password.
- **No network, no auto-run:** the action runs only on user request, never at startup.
- **Reversibility:** the undo is documented (delete the file, reload rules).
- Uses `std::process::Command` with fixed arguments; no shell, no `unsafe`.

## Implementation plan

- [x] Device layer: distinguish permission-denied from other open failures (`TransportError::PermissionDenied`, classified from hidapi's open error; unit-tested)
- [x] Connection state "found, but no permission" in the app: probe on scan, chip text and the amber banner message (banner buttons come with the next steps)
- [x] Helper script in `packaging/linux/` that installs the bundled rule; shellcheck clean; tested in a temp root (`install-udev-rule.sh`, `test-install-udev-rule.sh`, both run in CI)
- [x] App action: confirm, run `pkexec`, handle cancel/failure/no-`pkexec`, rescan and replug hint (`access.rs`; real install not yet exercised on hardware)
- [x] Manual-commands view with Copy (Details and Manual commands drawers in the banner; always open without `pkexec`; `access.rs`, `shell.rs`)
- [x] Flatpak: hide the pkexec action, show host commands (sandbox detected by `/.flatpak-info`; Details and Manual commands stay, with a note to run them on the host)
- [ ] `.deb`/`.rpm`/Arch packages install the rule to `/usr/lib/udev/rules.d/` (with ADR-0003)
- [x] Update `docs/linux-udev.md` and the README
- [x] CI: `udevadm verify` on the rule (strict, with style checks; in the `fmt + deny` job)

## Changelog

- 2026-12-24 — Proposed
- 2026-12-24 — UX 0002 Decided (Option C); references updated
- 2026-12-24 — Accepted by the maintainer
- 2026-12-24 — Device layer reports `PermissionDenied`
- 2026-12-24 — App reports "found, no permission" with the Option C banner (message only)
- 2026-12-24 — Install helper script and its tests added
- 2026-12-24 — Set-up action in the access banner (confirm, pkexec, outcomes, rescan)
- 2026-12-25 — Manual-commands and Details drawers with a Copy button
- 2026-12-25 — Inside Flatpak the app hides Set up access and shows the host commands with a note
- 2026-12-25 — `docs/linux-udev.md` and the README describe the in-app setup, manual and Flatpak routes
- 2026-12-25 — CI runs `udevadm verify` on the rule
