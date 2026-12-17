# 0002. Application stack

- **Status:** Accepted
- **Implementation:** Implemented
- **Date:** 2026-12-16
- **Supersedes / Superseded by:** —
- **UX reference:** — (UX proposals for the app shell will follow; they must be implementable with
  the toolkit chosen here)

## Context

We are replacing the vendor's web configurator (WebHID, Chrome-only, online) with an offline
desktop app for macOS, Windows and Linux. Target: **functional parity** with the vendor app (see
[feature inventory](../research/web-configurator-features.md)) with a **new, modern look and
feel**, not a copy of its visuals.

The app talks to the keyboard over **USB HID** (vendor-specific reports, to be documented in a
later protocol ADR). It needs a custom-drawn keyboard layout (75% + knob) with per-key colour
painting, plus fairly standard forms (sliders, lists, toggles).

The maintainer's preferences: **no TypeScript UI, no browser**: a native window, using the most
common stack for Rust native apps with modern UIs.

## Decision drivers

- Native window on all three OSes, offline, no browser and no TypeScript.
- Memory-safe language for parsing untrusted device data.
- Reliable cross-platform USB HID access.
- A modern-looking UI with custom drawing (keyboard canvas, colour picker).
- Small binaries, simple CI builds, license compatible with MIT.
- Healthy, widely used ecosystem.

## Considered options

### Option A: Rust + iced (recommended)

Pure-Rust, Elm-style declarative GUI. MIT license. GPU-rendered (wgpu, with a software fallback),
`Canvas` widget for custom drawing, theming support. Used in production by System76's COSMIC
desktop, which drives active development.
**Pros:** one language end to end; MIT matches the repo; modern look achievable; strong
architecture (state → view → message) that is easy to test. **Cons:** pre-1.0, so breaking changes
between releases; fewer ready-made widgets (colour picker and keyboard view will be custom).

### Option B: Rust + Slint

Declarative `.slint` markup with live preview, polished widgets.
**Pros:** fast UI iteration, good-looking defaults. **Cons:** licensing is GPLv3 or a
royalty-free license that requires attribution, not MIT; a second language (Slint markup).

### Option C: Rust + egui

Immediate-mode GUI, MIT/Apache.
**Pros:** most widely used, very fast to build with. **Cons:** looks like a developer tool; a
polished consumer look takes considerable custom styling.

### Option D: Tauri 2 + Rust web UI (Leptos/WASM)

**Pros:** HTML mockups translate almost 1:1. **Cons:** embeds a system webview (bigger attack and
compatibility surface, WebKitGTK quirks on Linux); web tech in the UI layer, against the
maintainer's preference.

## Decision

Option A: **Rust (stable, edition 2024) + iced** for the UI, **`hidapi`** crate for
USB HID, in a single Cargo workspace:

- `crates/device`: HID transport, protocol encoding/decoding, device model. No UI dependencies.
  Fully unit-testable with byte fixtures and a mock transport.
- `crates/app`: iced application (views, state, messages), depending on `device`.

## Consequences

- Positive: memory-safe end to end; small native binaries; a clean device/UI boundary makes the
  protocol layer testable without hardware.
- Negative: iced upgrades may require migration work, so we pin the version and upgrade
  deliberately; custom widgets (keyboard canvas, colour picker) must be built.
- UX proposals (HTML) must stay within what iced can render (no browser-only effects).
- Linux needs udev rules for non-root HID access; packaging must ship or document them.
- Follow-ups: protocol discovery ADR; CI/CD (ADR-0003) uses the Rust toolchain.

## Security considerations

- Rust removes most memory-safety risks in parsing device reports; we still validate lengths and
  values and forbid `unsafe` in our crates (`#![forbid(unsafe_code)]`) unless an ADR allows it.
- `hidapi` wraps native C libraries (hidapi/libusb/IOKit/Windows HID): keep it updated and
  audited via `cargo-audit` / `cargo-deny`.
- No webview means no web content attack surface. The app makes no network calls.
- udev rule must be scoped to the keyboard's vendor/product IDs only.

## Implementation plan

- [x] Cargo workspace with `crates/device` and `crates/app`, `rust-toolchain.toml`, lints
      (`clippy` pedantic where sensible, `forbid(unsafe_code)`)
- [x] `cargo-deny` config (licenses allow-list, advisories, bans, sources)
- [x] `device`: transport trait + mock transport; enumerate the B75 Pro (read-only)
- [x] `device`: `hidapi` transport implementation (open, feature reports), once captures confirm
      the framing (ADR-0005)
- [x] `app`: minimal iced window showing device connection state (after the app-shell UX is decided)
- [x] Linux udev rule file + docs

## Changelog

- 2026-12-16 — Proposed
- 2026-12-16 — Accepted by the maintainer
- 2026-12-16 — Workspace scaffold (`crates/device`, `crates/app`, pinned toolchain, lints) implemented
- 2026-12-17 — `cargo-deny` config added (`deny.toml`)
- 2026-12-17 — `device`: transport trait, `MockTransport`, bounds-checked `Report`, read-only B75 Pro enumeration (`hidapi` 2.6.7, pinned). The `hidapi` I/O implementation is deferred until the framing is captured
- 2026-12-17 — Linux udev rule (`packaging/linux/`) and `docs/linux-udev.md` added
- 2026-12-17 — `HidApiTransport` implemented (64-byte feature reports, report ID 0) and verified against a real keyboard
- 2026-12-17 — Window shows the keyboard connection state with a Rescan button; every checklist item is done
