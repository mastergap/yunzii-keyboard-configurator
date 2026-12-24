# 0006. App shell and navigation

- **Status:** Accepted
- **Implementation:** Implemented
- **Date:** 2026-12-16
- **Supersedes / Superseded by:** —
- **UX reference:** [UX 0001: App shell and navigation](../ux/0001-app-shell/README.md) (Decided;
  reference mockup: [final.html](../ux/0001-app-shell/final.html))

## Context

ADR-0002 chose Rust + iced and left the first window ("minimal iced window showing device
connection state") waiting for a decided app-shell design. UX 0001 is now Decided: a sidebar +
inspector layout with an amber accent and an unsaved-changes indicator. This ADR fixes how that
shell is built in iced so later feature screens (remap, lighting, macros, settings) plug into it.

## Decision drivers

- Match the Decided mockup (`final.html`) without browser-only effects.
- Keep UI state testable without a window or a keyboard (Elm-style state, message, view).
- Keep the UI free of protocol details: it depends on the `device` crate through a narrow API.
- Never write to the keyboard without an explicit Apply; never lose pending edits silently.
- Light and dark themes, keyboard navigation, WCAG AA contrast.

## Considered options

### Option A: One `App` state with a `Section` enum and per-section pending state (recommended)

A single iced application. `Section` = Keys, FnLayer, Lighting, PerKeyRgb, Macros, Settings.
Each section owns its draft state and a `dirty` count. The shell renders: sidebar, top bar
(device chip, profile, theme), an unsaved-changes banner, and either *stage + inspector*
(Keys, Fn, Lighting, Per-key RGB) or a full page (Macros, Settings). The keyboard is a shared
`Canvas` widget.
**Pros:** simple, matches the mockup, trivially unit-testable (`update(state, message)`).
**Cons:** one large state type; split into sub-modules per section to keep files small.

### Option B: Separate sub-applications per section communicating via messages

**Pros:** strong isolation. **Cons:** boilerplate and shared state (selected key, profile,
device) becomes awkward; overkill for six sections.

## Decision

Option A, implemented in `crates/app` with small modules:

- `shell`: layout (sidebar, top bar, banner, content), navigation messages.
- `theme`: light/dark palettes from the mockup. Accent `#983806` (light; `final.html` shows `#a8420a`, darkened so iced's derived hover colour
  keeps WCAG AA) and `#ffb454` (dark),
  neutral surfaces as in `final.html`. Follows the OS theme, with a manual toggle.
- `keyboard`: shared canvas widget for the 75% layout + knob (selectable, modified, disabled and
  system-key states; per-key colour bar in lighting modes).
- `sections/*`: one module per section; they are added by later ADRs/steps. This ADR delivers the
  shell with placeholder section content.
- `pending`: tracks unsaved changes per section.

**Unsaved-changes behaviour (maintainer requirement)**

1. Any edit increments the section's pending count; a sticky banner shows
   "N unsaved changes in …" with **Discard changes** and **Apply all to keyboard**; the sidebar
   marks sections with pending edits (dot plus screen-reader text).
2. A section's own Apply writes and clears only that section. Reset key and Read from keyboard
   replace pending edits and clear them.
3. Switching sections never discards pending edits.
4. Closing the window with pending edits asks: Apply, Discard or Cancel.
5. If the device disconnects, pending edits are kept and the user is told the keyboard is gone;
   Apply is disabled until it returns.
6. Device writes follow ADR-0004/0005: write only what was asked, read-before-write, verify after.

## Consequences

- Positive: one shell to build every later screen into; behaviour is covered by pure-state unit
  tests; layout is simple in iced (rows, columns, canvas).
- Negative / trade-offs: the custom keyboard canvas and theme are real work; iced is pre-1.0
  (pinned, see ADR-0002); focus order and screen-reader support in iced are limited and need
  checking per release.
- Follow-up decisions needed: UX proposals for each section (remap, lighting, macros, settings);
  minimum window size; where device-level actions live; i18n.

## Security considerations

- The shell adds no device I/O by itself. Apply paths call the `device` crate, which validates
  all device data (ADR-0004/0005).
- The close/disconnect guards reduce accidental loss, and writes require explicit Apply.
- Local files (future backup/restore) must be parsed defensively (ADR-0004); not part of this ADR.
- No network access, telemetry or webview.

## Implementation plan

- [x] Add `iced` (pinned) to `crates/app` with a justification of maintenance, MIT licence and
      footprint, and a `cargo-deny` allow-list update
- [x] Theme module (light/dark palettes, OS theme detection, manual toggle) with tests for
      palette contrast (WCAG AA) on the key text/background pairs
- [x] Shell layout: sidebar, top bar (static device chip and profile), content switching between
      sections, placeholder section content
- [x] `pending` state and unsaved-changes banner, sidebar dots, Apply/Discard messages
      (unit-tested with pure state)
- [x] Keyboard canvas widget (75% + knob, selection, states) with layout tests
- [x] Close-window and disconnect guards
- [x] Hook the device connection state into the top bar (after ADR-0005 transport exists)

## Changelog

- 2026-12-16 — Proposed (follows UX 0001, Decided)
- 2026-12-17 — Accepted by the maintainer (confirmed in session; status recorded here)
- 2026-12-17 — `iced` 0.14.0 (pinned with `=`) added with a minimal window and theme toggle; `deny.toml` added. Justification: the stack chosen in ADR-0002; MIT licence; maintained (System76 COSMIC). Tree is permissive-licensed (MIT/Apache/BSD/Zlib/Unicode/ISC, plus BSL-1.0 and CC0-1.0 via Windows clipboard and WGSL parsing crates).
- 2026-12-17 — Connection state (detected / not found / several / HID error) with Rescan shown in the window; it moves into the top-bar chip once the shell layout exists
- 2026-12-17 — Theme module: amber palette, OS theme following (`iced::system`) with a manual override, WCAG AA contrast tests on iced's derived palette. Light accent adjusted to `#983806` for the test to pass
- 2026-12-24 — Shell layout: sidebar with the six sections, top bar (static profile, connection chip, rescan, theme toggle) and placeholder stage/inspector and full-page content
- 2026-12-24 — `pending` state, sticky banner, sidebar markers (dot, count and text) and Discard/Apply all messages. An "Add sample edit" button stands in for real section controls; Apply currently only clears state because no section writes to the keyboard yet
- 2026-12-24 — Close-window guard (the window no longer closes on request; with unsaved edits the banner becomes an Apply and close / Discard and close / Cancel prompt) and disconnect guard (edits kept, Apply disabled with an explanation while the keyboard is gone; connection is refreshed by Rescan until hotplug detection exists)
- 2026-12-24 — Keyboard canvas widget: 75% layout plus knob as pure layout data with hit-testing tests, drawn with iced's `canvas` feature (adds `lyon*` and `float_next_after`, all MIT or MIT/Apache-2.0); selection, modified, disabled and system-key states. Not done: per-key colour bar for lighting modes (needs lighting data, comes with its section ADR) and keyboard-only key navigation (iced canvas has no focus support; to revisit per iced release). Modified markers come from the placeholder sample edit and disabled markers have no source until the keymap ADR. All checklist items done: Implemented
