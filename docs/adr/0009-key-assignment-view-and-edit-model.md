# 0009. Key assignment view and edit model

- **Status:** Accepted
- **Implementation:** Implemented
- **Date:** 2026-12-25
- **Supersedes / Superseded by:** —
- **UX reference:** [UX 0004](../ux/0004-key-assignment/README.md) (Decided: Option A, inspector tabs with a searchable picker); the result states come from [UX 0003](../ux/0003-apply-verification-and-restore/README.md)

## Context

Reading the keymap works (ADR-0005) and so does writing one key safely (ADR-0008: `apply_key`,
snapshots, read-back). The app uses none of it. The shell (ADR-0006) has placeholder stage and
inspector content, and `Pending` only counts edits per section, so there is nothing to apply and
the Keys and Fn layer sections are empty. Missing pieces:

- the keyboard picture is drawn with a hard-coded layout, and **the mapping from matrix positions
  `(column, row)` to the drawn keys is not written down** (`keymap-tables.md`, open question);
- the app never reads the keymap from the keyboard, so it cannot show what a key does now;
- there is no catalogue that turns a name ("Left Ctrl", "Mute") into a `KeyAction` and back;
- an edit is not a thing: it has no target, no new value and no "was".

## Decision drivers

- Show only what is true: what the keyboard holds now, and only assignments the protocol can write.
- The device layer stays free of UI types; the catalogue of names belongs to the app.
- Edits are data (target, new action, was) so Apply (ADR-0008, UX 0003) can act on them.
- Small PR-sized steps, each testable without a keyboard.

## Considered options

### Option A: Edits as data in the app, names in a catalogue module

An `Edit { layer, profile, column, row, action, was }` list replaces the counters in `Pending`.
A catalogue module maps names to `KeyAction` (keys, media). The matrix-to-picture mapping is a
table in the app, checked by a test against the captured base table. **Pros:** testable, plain
data, matches ADR-0008. **Cons:** a second place (the table) that must match the real layout.

### Option B: Derive the picture from the keyboard

Build the drawn layout from the data read from the keyboard. **Pros:** no table. **Cons:** the
keyboard does not hold geometry; empty matrix positions and the knob make it impossible.

### Option C: Keep counters, store edits inside each section's widget state

**Pros:** no change to `Pending`. **Cons:** Apply cannot see the edits; a loss of the model that
ADR-0008 and UX 0003 rely on.

## Decision

Option A.

1. **Layout table.** The app holds the physical layout of the 75% board and the knob as a table of
   keys with their `(column, row)` matrix position. A test reads the captured base table and checks
   that the entries under the table's positions are the keys it names (Esc, F1 to F12, letters,
   arrows) and that no physical key has an empty position. The picture and the table are the same
   data.
2. **Read on connect.** When the keyboard is openable, the app reads the base table of the active
   profile and the Fn table (read commands only) and shows each key's current assignment. A read
   failure leaves the sections read-only with the reason, never guessed values.
3. **Names.** A catalogue module maps display names to `KeyAction` and back for the assignable
   set: the keyboard-page keys of UX 0004 (letters, numbers, symbols, editing and navigation,
   modifiers, F keys) and the media usages already decoded. A key whose entry is not in the
   catalogue shows its raw meaning (for example "Combo" or a firmware function) and is **locked**.
4. **Edit model.** `Pending` holds `Edit`s: target (layer, profile, column, row), the new
   `KeyAction`, and the entry it replaces. Editing a key twice keeps the first "was"; setting a key
   back to its current value drops the edit. Counts for the sidebar and banner derive from the
   list.
5. **Inspector (UX 0004 Option A).** Selecting a key shows the current-assignment card (with "Was"
   after a change), tabs Keys and Media, a search box and grouped buttons, Reset key. **Reset key**
   restores the entry that was read, not a computed default. Combo, Macro and Disable are shown as
   "soon" and disabled until captured. Locked keys (firmware functions, unknown entries) show their
   name and a note; the **Reset function is never offered**.
6. **Apply.** Apply all feeds the edits to ADR-0008's `apply_key` one by one, after saving a
   snapshot, and reports with the UX 0003 banner. That wiring is its own step.
7. **Scope for now:** the base layer of the active profile and the Fn layer of profile 0 (the only
   Fn table that can be read back). Other profiles wait for the open profile mapping question.

## Consequences

- Positive: the app finally shows the real keymap, edits are real data, and Apply has something to
  apply.
- Negative / trade-offs: the layout table must be kept in step with the hardware (the test guards
  it for this one board); only one board is supported anyway.
- Follow-up decisions needed: the profile list and switching (needs the `0x05` work in ADR-0008);
  what Reset key means for keys the app did not read; combos, macros and Disable after their
  captures.

## Security considerations

- Device data is untrusted: tables are read through the existing bounds-checked path, and entries
  outside the catalogue are shown locked, never rewritten.
- The app writes only what the user changed, through ADR-0008's allow-listed writer; locked keys
  cannot be edited, so an entry the app does not understand is never rewritten.
- No new network, file or process access.

## Implementation plan

- [x] Layout table with matrix positions, and a test against the captured base table
- [x] Read the keymap on connect (read-only) and show each key's current assignment, with the read-failure state
- [x] Catalogue of names to `KeyAction` (keys and media), with round-trip tests
- [x] Edit model: `Pending` holds edits with "was"; sidebar and banner counts derive from it
- [x] Inspector per UX 0004 Option A: card, tabs, search, groups, Reset key, locked keys, "soon" markers
- [x] Wire Apply all to `apply_key` with the UX 0003 banner states and Restore (needs the snapshot store in the app)

## Changelog

- 2026-12-25 — Proposed
- 2026-12-25 — Accepted by the maintainer (confirmed in session; status recorded in the first implementation PR)
- 2026-12-25 — Layout table: every drawn key carries its matrix `(column, row)`, tested against the captured base table. The drawn navigation labels now match the keys the keyboard stores (Ins, End, PgUp, PgDn)
- 2026-12-25 — Keymap read on connect (read-only, base layer 0 and the Fn layer, on a background thread), with Reading and Failed states; the inspector shows the raw meaning until the catalogue exists. The active profile cannot be read yet, so Profile 1 is shown
- 2026-12-25 — Name catalogue: letters, digits, symbols, editing and navigation keys, modifiers, F1 to F12 and the 12 decoded media usages, with round-trip tests; the inspector text uses the names. Groups and tabs come with the inspector step
- 2026-12-25 — Edit model: `Pending` holds key edits (target, action, was); the first "was" is kept, an edit back to the current value is dropped, and the Keys count in the sidebar and banner includes them. Its methods are marked `expect(dead_code)` until the inspector step uses them
- 2026-12-25 — Inspector per UX 0004 Option A for the Keys and Fn layer sections: assignment card with "Was", Keys and Media tabs, search, grouped buttons, Reset key, locked built-in functions and reserved keys, "soon" markers. Edited keys are marked on the picture. Apply all does not touch key edits until the Apply step
- 2026-12-25 — Apply wired: Apply all saves a restore point, checks the keyboard against what was read, writes each edit through `apply_changes` (stops at the first that does not verify), then re-reads. The banner shows the UX 0003 states; Restore asks first and writes back the previous entries. Implemented; not yet run on a real keyboard
- 2026-12-25 — The app's apply and restore path (`write_edits` with a restore point, then `restore_changes` from the report) ran on the keyboard with the maintainer's consent, on the unused position (1, 4) of the active profile: verified, restored, keymap identical. The GUI widgets were not driven (no way to click them from here)
