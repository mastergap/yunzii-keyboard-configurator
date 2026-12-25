# UX 0004: Key assignment ("what does this key do")

- **Status:** Decided (2026-12-25)
- **Date:** 2026-12-25
- **For:** the Keys and Fn layer sections of the shell ([UX 0001](../0001-app-shell/README.md), [ADR-0006](../../adr/0006-app-shell-and-navigation.md)); the first real source of edits for [ADR-0008](../../adr/0008-writing-to-the-keyboard.md) and the banner of [UX 0003](../0003-apply-verification-and-restore/README.md)

## The problem

The shell has placeholder stage and inspector content. Nothing lets a user pick a key and change
what it does, and the app's pending edits are only counts. Before Apply can write anything real,
the app needs a key assignment view. It has to cover what the protocol supports today and be
honest about what it does not:

| Can be assigned now | Not yet (shown as "soon", disabled) |
| --- | --- |
| A single key (letters, numbers, symbols, editing and navigation keys, modifiers, F keys) | Combinations of 2 or 3 keys (the captured two-key shape is not encodable yet; needs a capture) |
| A media or system function (play/pause, mute, volume, calculator, mail, brightness, …) | Macros (no capture) |
| Reset a key to its default | Disable key (the encoding of the "disabled" state is not captured) |
| | The built-in keyboard functions (Bluetooth 1 to 3, 2.4G, Win lock, lighting …): shown as locked, with their names; changing them is not available. The Reset function is never offered (ADR-0008) |

Edits stay unsaved (the banner from UX 0001 counts them) until **Apply all**; a restore point is
saved first (UX 0003). In the mockups, click a key, choose something, and use the sidebar to switch
between **Keys** and **Fn layer** (the Fn layer shows locked built-in functions on Esc, 1 to 4 and
Ins). Light and dark theme, keyboard focus and WCAG AA contrast are covered. Mock data only.

## Options

Open `option-a.html`, `option-b.html` and `option-c.html` in a browser (offline).

### Option A: inspector tabs with a searchable picker

Selecting a key fills the right-hand inspector: a card with the current assignment (and "Was" once
changed), then tabs **Keys / Media** (and disabled Combo and Macro), a search box and grouped
buttons. Reset key and Disable key sit at the bottom.

### Option B: press the key you want

The inspector leads with a capture box: click it and press the key you want on your physical
keyboard. Below it, a collapsed "Pick from a list" for keys the browser or OS keeps for itself,
and a searchable list of functions. Fastest for single keys.

### Option C: a popover on the key

Selecting a key opens a small card next to it with Key / Function (and disabled Combo) and a search
box, so the eyes stay on the keyboard. The inspector becomes a list of this section's changes with
their "Was" values.

## Comparison

| | A: inspector tabs | B: press a key | C: popover |
| --- | --- | --- | --- |
| Speed for one ordinary key | medium (find it in the list) | fastest (just press it) | medium |
| Discoverability of functions | high (tabs and groups) | medium (list below) | medium (needs a mode switch) |
| Works with a screen reader and keyboard only | best (plain widgets) | needs a custom capture control | popover needs focus handling |
| Covers keys the OS intercepts (Win, PrtSc, media) | yes | no: needs the list as fallback | yes |
| Overview of all edits | banner count only | banner count only | inspector lists them |
| Fits iced | simplest (inspector widgets) | needs raw key events (iced has them) mapped to HID usages per OS | needs an overlay anchored to a key |
| Effort | smallest | medium (key-event to usage table for three platforms) | largest |

## Open questions

- Should B's capture be an addition to A rather than a replacement? (A plus a capture box is a likely mix.)
- Should built-in functions on the Fn layer ever be editable? That needs captures of what the keyboard accepts.
- Combinations, macros and Disable need captures before they can leave "soon". Should they be hidden instead of shown disabled until then?
- Where does "Reset key" go when a key is unchanged on the keyboard but not at its default?

## Decision

**Option A** ([option-a.html](option-a.html)), chosen by the maintainer on 2026-12-25.

- **Why:** plain inspector widgets are the simplest to build in iced, the best fit for keyboard-only
  and screen-reader use, and they cover keys the OS intercepts (Win, PrtSc, media keys).
- **Tweaks:** none. The mockup is the reference for the inspector: the current-assignment card with
  "Was", the Keys and Media tabs, the search box, the grouped buttons, Reset key, the "soon" markers
  (Combo, Macro, Disable key) and the locked built-in functions.
- **Not chosen:** B (press the key you want) needs a key-event to HID-usage table per platform; it
  stays a possible later addition on top of A. C (popover) needs an anchored overlay and the most
  work.
- **ADR:** [0009](../../adr/0009-key-assignment-view-and-edit-model.md) (Proposed).
