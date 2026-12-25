# UX 0003: Apply verification and restore

- **Status:** Decided (2026-12-25)
- **Date:** 2026-12-25
- **For:** [ADR-0008](../../adr/0008-writing-to-the-keyboard.md) (writing to the keyboard), step "UX proposal and decision for the verification-failed and restore states"
- **Builds on:** [UX 0001](../0001-app-shell/README.md) (the unsaved-changes banner and "Apply all") and the amber/green banner language of [UX 0002](../0002-linux-device-access/README.md)

## The problem

ADR-0008 makes Apply safe: a restore point is saved first, each key is written, then the keyboard
is read back and compared. The UI has to show what that means to someone who just pressed Apply:

1. **Progress**: which change is being written.
2. **Success**: everything was written *and checked*.
3. **A key did not take** (the read-back differs): which one, what was not attempted, what to do.
4. **Connection lost mid-write**: the state of one key is *unknown*; say so honestly.
5. **Keyboard changed since it was read**: nothing is written; the edits are kept.
6. **Restore**: go back to the restore point, with a check afterwards.

Mock data in all three files: three edits (Caps Lock → Left Ctrl, F5 → Mute, Insert → Delete). Use
the **State** dropdown at the top to see every case; the buttons also move between states. Light and
dark theme, keyboard focus and WCAG AA contrast are covered. Nothing talks to a keyboard.

## Options

Open `option-a.html`, `option-b.html` and `option-c.html` in a browser (double-click; offline).

### Option A: the existing banner reports and offers Restore

No new surface. The unsaved-changes banner from UX 0001 changes with the result: a spinner while
writing, green when verified ("Undo these changes"), red when something did not take ("Try again",
"Restore previous", **Details** unfolds a per-key table). Changed keys on the keyboard picture get
a green, red or dashed marker.

### Option B: a report dialog after Apply

Apply opens a dialog that lists every change with its result (Verified / Did not take / Unknown /
Not written) and the restore point used, with the next actions as buttons. Closing it leaves a
small banner ("Last apply: not everything was written. View report"). Esc closes it, but not while
writing.

### Option C: a Changes panel with restore points

A right-hand panel (like the inspector in UX 0001) permanently shows the pending changes with their
results and a list of **restore points** (the newest 10 from ADR-0008, each with a "Restore this"
button). It also gives a way back long after an Apply, not only right after a failure.

## Comparison

| | A: banner | B: report dialog | C: Changes panel |
| --- | --- | --- | --- |
| Interrupts the user | no | yes (modal), on every Apply | no |
| Per-key detail | on demand (Details) | always | always |
| Restore after the moment has passed | only the latest, until dismissed | only via "View report" | any of the last 10, any time |
| Extra screen space | none | none (overlay) | a 300 px column |
| Fits the iced shell (ADR-0006) | simplest: existing banner | needs a modal widget | needs a third column; narrow windows lose width |
| Risk of missing a failure | low (red banner stays) | lowest (must be dismissed) | low (panel stays, but can be ignored) |
| Effort | smallest | medium | largest |

## Open questions

- Should "Restore" ask for confirmation first? The mockups show a confirmation; restoring writes to the keyboard.
- Should a successful Apply leave a banner at all, or only a short toast?
- How much of the restore-point file name belongs in the UI (the mockups show it; users may only need the time)?
- With option C, should the panel be hidden by default on narrow windows?

## Decision

**Option A** ([option-a.html](option-a.html)), chosen by the maintainer on 2026-12-25.

- **Why:** it adds no new surface: the unsaved-changes banner from UX 0001 reports the result, so it
  is the cheapest to build in iced and keeps the layout as it is.
- **Tweaks:** none. The mockup is the reference for the seven states (edits pending, writing,
  verified, a key did not take, connection lost, keyboard changed since it was read, restored),
  the Details table and the copy of the texts.
- **Open questions:** the maintainer did not answer them, so implementation follows the mockup:
  Restore asks for confirmation first; a successful Apply leaves the green banner with "Undo these
  changes" until it is dismissed; the Details drawer shows the restore point's file name.
  Say so if any of these should change.
- **Rejected:** B (report dialog) interrupts the user on every Apply and needs a focus-trapping
  overlay in iced; C (Changes panel) costs a third column and the most work, for a restore history
  that is not needed yet.
- **ADR:** [0008](../../adr/0008-writing-to-the-keyboard.md).
