# UX 0001. App shell and navigation

- **Status:** Decided
- **Date:** 2026-12-16 (decided 2026-12-16)
- **Decision:** [final.html](final.html): option A layout with option C colours, plus an unsaved-changes banner
- **ADR:** [0006](../../adr/0006-app-shell-and-navigation.md)

## Problem

Define the frame every feature lives in: how the user moves between **Keys**, **Fn layer**,
**Lighting**, **Per-key RGB**, **Macros** and **Settings**, where the keyboard is shown, where
controls go, and how device state (connection, firmware, profile) is surfaced. Later screens
(remap, lighting, macros) will be designed inside the chosen shell.

Constraints: native app built with iced (ADR-0002), offline, USB first, 75% layout plus knob,
light and dark themes, keyboard accessible. Nothing is written to the keyboard until the user
presses **Apply**.

## How to review

Open the files in a browser (double-click, they work offline). Each is interactive: switch
sections, click keys, try the segmented controls, toggle light/dark with the button top right.
Open a section directly with a hash, e.g. `option-a.html#paint`, `#light`, `#macros`.

- [option-a.html](option-a.html): **Sidebar and inspector**
- [option-b.html](option-b.html): **Top tabs and bottom dock**
- [option-c.html](option-c.html): **Keyboard-first, floating editor**

Mock data only. No file talks to a device, and no network is used.

## Options

### A. Sidebar and inspector

Left sidebar with the six sections. The keyboard sits in the centre and a right-hand inspector
shows the controls for the current section. Macros and Settings replace the whole content area
with a page. Device chip, profile select and theme toggle live in the top bar.
Familiar "pro tool" layout; controls stay in a fixed place.

### B. Top tabs and bottom dock

Horizontal tabs on top, a large keyboard in the middle, and the controls in a wide dock at the
bottom (arranged in columns). Macros and Settings are full-width pages. A status bar shows
unsaved changes. Maximises keyboard size; works best on wide windows.

### C. Keyboard-first, floating editor

The keyboard is always the hero. A small tool rail switches mode (Remap, Fn layer, Lighting,
Paint) and the editor appears as a card attached to the selected key. Macros and Settings open
as modal dialogs from the top bar. Least chrome, most direct manipulation.

## Comparison

| | A. Sidebar + inspector | B. Tabs + dock | C. Keyboard-first |
| --- | --- | --- | --- |
| Discoverability of sections | Best: all labelled, always visible | Good: tabs | Fair: Macros/Settings hidden in top bar |
| Keyboard size | Medium (inspector takes width) | Largest | Large |
| Controls layout | Vertical, scrolls in inspector | Wide columns, can feel cramped in short windows | Floating card, may cover keys |
| Scales to more sections later | Best (sidebar can grow) | Tab bar wraps | Needs a menu |
| Narrow windows | Inspector stacks below | Dock grows tall | Card overlaps keyboard |
| Direct manipulation feel | Medium | Medium | Best |
| iced implementation effort | Low (row + column + canvas) | Low–medium | Highest (anchored overlay, modal dialogs, positioning) |
| Accessibility (focus order, labels) | Simple, predictable | Simple | More complex (floating focus, modals) |

## Open questions

- Should changes apply immediately to the keyboard, or only on **Apply** (all options assume
  Apply)? Is there a global "n unsaved changes" indicator?
- Should the profile selector live in the top bar (shown) or inside the Keys section?
- Minimum supported window size?
- Where should device-level actions (Backup/Restore, connection status details) live as the
  app grows?
- Is a per-key **tooltip/legend editor** (rename what a key displays) wanted?

## Decision

**Chosen: [final.html](final.html)**, a mix of option A and option C.

- **Layout from A:** left sidebar with the six sections, the keyboard in the centre, a right-hand
  inspector for the current section, full-width pages for Macros and Settings, and device chip,
  profile select and theme toggle in the top bar.
- **Colours from C:** the amber accent (`#a8420a` light, `#ffb454` dark; the app uses `#983806` in light so that derived hover colours keep WCAG AA, see ADR-0006) on the neutral surfaces
  shared by all options.
- **Addition requested by the maintainer:** an unsaved-changes indicator: a sticky banner
  ("N unsaved changes in …") with **Discard changes** and **Apply all to keyboard**, an accent dot
  on each sidebar section with pending edits, and per-section Apply buttons that clear only that
  section.

**Rationale:** A is the simplest to build in iced (rows, columns, one canvas) and scales to more
sections. C's palette was preferred visually.

**Rejected:**
- **B (top tabs + bottom dock):** the dock gets cramped in short windows and the tab bar wraps as
  sections are added.
- **C's interaction model (tool rail, floating editor, dialogs):** the highest iced effort
  (anchored overlays, modals) and a more complex focus order. Only its colours were kept.

**Answers to the open questions:** changes are written only on Apply (per section or all);
the profile selector stays in the top bar. Minimum window size, device-level action placement and
a key-legend editor are left to later proposals.
