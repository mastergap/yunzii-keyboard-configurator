# UX 0002: Linux device access ("Set up keyboard access")

**Status:** Decided (2026-12-24)

## Problem

On Linux a normal user cannot open the keyboard's configuration channel (hidraw interface 2)
until a udev rule is installed. Today the app shows the chip "Detected" and then fails. The user
needs a clear "found, but no permission" state and an easy, safe way to fix it:

- **Primary path:** one button that installs the bundled rule through `pkexec` (the system asks for
  the password; the app never sees it).
- **Fallback:** copyable manual commands (no `pkexec`, install failed, or the user prefers a terminal).
- **Transparency:** show exactly which file is created, that only interface 2 is opened (typing is
  unaffected), and how to undo it.
- **States to cover:** needs setup, waiting for the password prompt, done, installed but replug
  needed, cancelled, no `pkexec`, install failed.

Each mockup has a "Mock-up" bar to switch between these states, and a theme toggle. Open the
files by double-click; they work offline.

## Options

| File | Idea |
| ---- | ---- |
| [option-a.html](option-a.html) | **Setup card in the keyboard area.** The keyboard is dimmed and a card explains the problem, with "Set up access" and "Show manual commands". Everything lives in one place; the card disappears when access works. |
| [option-b.html](option-b.html) | **Step-by-step dialog.** A modal (Review, Authorise, Finish) opens on first detection. "Not now" closes it and leaves a small banner so the user can come back. |
| [option-c.html](option-c.html) | **Banner under the top bar.** Reuses the unsaved-changes banner pattern from UX 0001: one amber line with "Set up access", "Details" and "Manual commands" drawers. Nothing blocks the window. |

## Comparison

| | A: card | B: dialog | C: banner |
| --- | --- | --- | --- |
| Discoverability | High, fills the empty area | Highest, interrupts | Medium, easy to ignore |
| Interrupts the user | No | Yes (can dismiss) | No |
| Consistent with UX 0001 | New pattern | New pattern (modal) | Reuses banner |
| Room for the rule text and commands | Plenty | Plenty | Drawer, tighter |
| iced effort | Container over a dimmed canvas | Modal overlay + focus trap to build | Cheapest, existing banner widget |
| Fits other future errors | Per screen | Generic | Generic |

## Open questions

1. Should the app ever show this unprompted at startup, or only when the keyboard is found but
   cannot be opened (the proposal assumes the latter)?
2. After "Done", is a toast enough, or should the success state stay until dismissed?
3. Should the manual commands also be offered when `pkexec` works (all options do, behind a button)?
4. Replug: the app cannot trigger it, so the proposals only explain it. Acceptable?

## Decision

**Option C** ([option-c.html](option-c.html)), chosen by the maintainer on 2026-12-24.

- **Why:** it reuses the banner pattern from UX 0001, never blocks the window, and is the
  cheapest to build in iced.
- **Tweaks:** none. The mockup is the reference for the seven states (needs setup, waiting,
  done, replug, cancelled, no `pkexec`, failed), the Details and Manual commands drawers, and the
  copy of the texts.
- **Rejected:** A (card over the keyboard) adds a new pattern and hides the layout; B (modal
  dialog) interrupts the user and needs a focus-trapping overlay in iced.
- **ADR:** [0007](../../adr/0007-linux-device-access-setup.md).
