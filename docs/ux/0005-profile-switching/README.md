# UX 0005: Profile switching

- **Status:** Decided (2026-12-25)
- **Date:** 2026-12-25
- **For:** the top bar and sidebar of the shell ([UX 0001](../0001-app-shell/README.md)); the Keys section ([UX 0004](../0004-key-assignment/README.md)); [ADR-0008](../../adr/0008-writing-to-the-keyboard.md) (`switch_profile`, `read_active_profile`)

## The problem

The B75 Pro has three profiles, each with its own keymap, and one of them is in use. Today the app
always shows Profile 1, whatever the keyboard is using. The device layer can now read the active
profile and switch it with a read-back check, so the app needs to:

- show which profile the keyboard is using, and show **that** profile's keys;
- let the user switch, and say honestly what happened (switched and checked / did not switch /
  keyboard gone);
- handle unsaved key edits. Edits belong to one profile each and stay in the list when the
  profile changes. **Switching is written to the keyboard at once** and is not part of Apply all,
  so it must not look like an unsaved change.

Not covered: renaming profiles (no protocol support), per-profile lighting (separate topic), the
Fn layer (the keyboard only lets us read Fn for Profile 1, see ADR-0008). Profile 3 has not been
read back on hardware yet; the mockups show it as any other profile.

In the mockups, use the "Keyboard answers" menu to see the failure states, and "Edit Caps in the
profile shown" to create an unsaved edit. Light and dark theme, keyboard focus and WCAG AA
contrast are covered. Mock data only.

## Options

Open `option-a.html`, `option-b.html` and `option-c.html` in a browser (offline).

### Option A: a switch in the top bar

A three-way switch (Profile 1 / 2 / 3) sits in the top bar of every section. Pressing one switches
the keyboard at once; the keys redraw when the keyboard confirms. A small count on a profile means
it holds unsaved edits.

### Option B: look first, then make it active

The sidebar lists the profiles. Selecting one only **shows** it (read from the keyboard); an
"in use" badge marks the active one. When you look at another profile, a **Make Profile N active**
button appears. Looking never changes the keyboard.

### Option C: a Profiles section

A Profiles page shows the three profiles as cards (in use, unsaved count, what differs from the
factory layout). Choosing another one asks for confirmation, then switches. Keys always shows the
active profile.

## Comparison

| | A: top-bar switch | B: look, then activate | C: Profiles section |
| --- | --- | --- | --- |
| Clicks to switch | 1 | 2 (select, Make active) | 3 (page, card, confirm) |
| Risk of an accidental keyboard change | highest (one click writes) | lowest (look is separate) | low (confirm) |
| Can compare or inspect a profile without changing the keyboard | no | yes | no |
| Shows the profile is not the one in use | n/a (always the active one) | yes, in the title bar and a button | n/a |
| Always visible | yes | yes (sidebar) | no |
| Complexity (two states: shown vs in use) | smallest | largest: edits on a profile that is not in use need a rule | small, but an extra section and dialog |
| Fits iced | segmented buttons | list plus a conditional button | cards plus a modal (needs an overlay) |

## Open questions

- **Option B only:** may the user edit keys of a profile that is not in use? The keyboard accepts
  writes to any base profile, but the user then cannot try the result until they switch.
- Should switching be refused while unsaved edits exist, or allowed as drawn (edits stay listed)?
- Should the app switch profiles automatically when the user changes profile with the keyboard's
  own keys? The device layer can poll the active profile; each poll is a read.

## Decision

**Option A** ([option-a.html](option-a.html)), chosen by the maintainer on 2026-12-25.

- **Why:** one click, always visible, and the keyboard confirms before the keys redraw. Switching
  is quick to undo (press the other profile) and has no extra "shown vs in use" state.
- **Tweaks:** none. The mockup is the reference for the switch, the "switching" and failure
  messages, the dimmed keyboard while switching, and the unsaved count on a profile.
- **Open questions, answered by the defaults of the mockup** (change them in the ADR if wrong):
  switching is allowed with unsaved edits and leaves them listed; the app reads the active
  profile on connect and after each switch and does not poll for switches made with the
  keyboard's own keys (Rescan reads it again).
- **Not chosen:** B (look first, then activate) adds a second state and the question of editing a
  profile that is not in use; C (Profiles section) costs three clicks and a dialog for a
  reversible action.
- **ADR:** [0010](../../adr/0010-profile-switching-in-the-app.md) (Proposed).
