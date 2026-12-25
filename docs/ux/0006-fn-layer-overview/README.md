# UX 0006: Fn layer overview

- **Status:** Decided (2026-12-25)
- **Date:** 2026-12-25
- **For:** the Fn layer section of the shell ([UX 0001](../0001-app-shell/README.md)), on top of the key inspector of [UX 0004](../0004-key-assignment/README.md); [ADR-0009](../../adr/0009-key-assignment-view-and-edit-model.md)

## The problem

The Fn layer section draws the same keyboard as Keys. To learn what Fn + a key does, the user
has to click the key and read the inspector, one key at a time. Most keys have nothing assigned
and about forty have something, so finding the assigned ones is slow.

The Fn table holds three kinds of entry, and the picture should tell them apart at a glance:

| Kind | Examples (the maintainer's keyboard) | In the app |
| --- | --- | --- |
| **Yours** (editable) | Fn + F1 to F12 media functions, Fn + P = PrtSc, Fn + O = Scroll Lock, Fn + [ = Home | can be changed |
| **Built-in** | Bluetooth 1 to 3, 2.4G, Windows/macOS mode, Win lock, battery, lighting mode/colour/speed/brightness, power save, Reset | shown, locked (Reset is never offered) |
| **Not assigned** | most keys | can be assigned |

The mockups use the maintainer's real Fn table (read from the keyboard, no writes). Unsaved edits
keep their marker (a dot, as in UX 0004): use "Toggle an unsaved edit on Fn + P". Kinds are told
apart by shape and not only by colour (solid accent bar, dashed outline, faded), so they work in
both themes and for colour-blind users. Light and dark theme, keyboard focus (Tab to a key shows
its function) and WCAG AA contrast are covered.

## Options

Open `option-a.html`, `option-b.html` and `option-c.html` in a browser (offline).

### Option A: tinted keys with captions

Each assigned key carries a short caption under its label ("Mute", "PrtSc", "BT 1", "Bri +"),
plus the kind styling. A legend sits above the keyboard. Everything is readable without
interacting.

### Option B: keyboard plus an index list

The keyboard shows the kinds (no captions, so keys stay uncluttered). The inspector column
adds a list of every assigned function, grouped Yours / Built-in, each row "Fn + key, function".
Clicking a row selects the key.

### Option C: filter by kind

Chips (All, Yours, Built-in, Not assigned) with counts fade every other kind, so the user can
ask "which keys have I changed?" and see only those. Function names appear on hover and keyboard
focus.

## Comparison

| | A: captions | B: index list | C: filter chips |
| --- | --- | --- | --- |
| Function visible without interacting | yes, abbreviated | yes, in the list | no (hover or focus) |
| Works with a screen reader | each key has a full label | list is plain buttons | each key has a full label |
| Clutter on the keys | most (captions at small sizes) | least | least |
| Answers "what did I change?" | partly (accent bar, unsaved dot) | yes (Yours group) | best (one chip) |
| Fits iced | text under the label in the canvas | a scrollable list of buttons | row of toggle buttons |
| Effort | small (draw a second line of text) | medium (list widget and selection sync) | small |

Captions need short names for about forty functions; the short names in the mockups are
placeholders and would be defined with the catalogue.

## Open questions

- Are captions legible at the smallest window size? The mockup uses 44 px keys; the app's keys
  are drawn on a canvas that scales.
- Should Keys (base layer) get the same marks? Only the unsaved marker applies there today.
- Option B and C can be combined with A (captions plus the filter chips); say if you want a mix.

## Decision

**Option A** ([option-a.html](option-a.html)), chosen by the maintainer on 2026-12-25.

- **Why:** the function of every assigned key is readable without clicking, which is the problem.
- **Tweaks:** none. The mockup is the reference for the three kinds (solid accent bar, dashed
  outline, faded), the short captions, the legend, the unsaved dot and the inspector summary. The
  hover tooltip of the mockup is not part of the first step (the full name is in the inspector).
- **Open questions, answered:** captions are tried at the app's key sizes and shortened if they
  do not fit (the app truncates, never wraps); the Keys section keeps only its unsaved marks.
- **Not chosen:** B (index list) needs a list widget and selection sync; C (filter chips) hides
  the names until hover. Either can be added on top of A later.
- **ADR:** [0011](../../adr/0011-fn-layer-overview.md) (Proposed).
