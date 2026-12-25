# 0012. Lighting view and write

- **Status:** Accepted
- **Implementation:** In progress
- **Date:** 2026-12-25
- **Supersedes / Superseded by:** —
- **UX reference:** [UX 0007](../ux/0007-lighting/README.md) (Decided: Option A, unsaved until Apply all)

## Context

The Lighting section is a placeholder. The keyboard's on-board lighting is one state of seven data
bytes, read with `0x87` and written with `0x07` (byte 8 of the frame is the checksum over bytes 0
to 7); see [write-commands.md](../research/protocol/write-commands.md). What is known:

| Byte | Meaning | Known |
| --- | --- | --- |
| 1 | Effect | `04` Wave and `0B` Color Spring only; 19 more effects exist and are not captured |
| 2 | Speed, stored inverted (`4 - UI speed`) | yes |
| 3 | Brightness 0 to 4 | yes |
| 4 | High nibble: direction (`0` outward, `1` inward), seen with Color Spring; low nibble not understood (`8` for Wave, `7` after picking a colour, `1` in the original state) | partly |
| 5 to 7 | RGB colour; for Wave the vendor app writes `fa ff fa` | partly |

The vendor app does not write back what it read, and restoring through it replaced the custom
colour and byte 4. This app must not do that. The key edit pipeline (ADR-0008, ADR-0009) already
has a restore point (`Snapshot`, tables only), a checked write with read-back, and the UX 0003
banner.

## Decision drivers

- Never write anything that was not read or chosen: unknown bits and unknown effects are kept.
- Only expose a control where its encoding was captured; everything else is shown as "soon".
- One apply flow for everything: lighting joins the unsaved banner, one restore point (UX 0007 A).
- Writes are verified by read-back and undoable (ADR-0008).

## Considered options

### Option A: Lighting edits join Apply all (UX 0007 A)

**Pros:** one model, reuses the banner and Restore. **Cons:** the result is seen only after Apply.

### Option B: Live with Undo (UX 0007 B)

**Pros:** instant. **Cons:** a write per click, most work.

### Option C: A page-level Apply (UX 0007 C)

**Pros:** separate from keys. **Cons:** a second apply flow.

## Decision

Option A.

1. **State.** A `LightingState` in `crates/device` decodes the seven data bytes of `0x87` and keeps
   all of them: the effect is `Wave`, `ColorSpring` or `Other(byte)`; speed and brightness are the
   UI values (speed converted from the stored inverted value); direction is the high nibble of
   byte 4; the low nibble of byte 4 and the colour are kept as read. A read that does not look like
   a `0x87` reply is refused.
2. **The write.** `build_lighting_write` builds the `0x07` frame from a `LightingState`
   (byte-exact against the captured frames) and nothing else builds one. It refuses a state whose
   effect is `Other`: **the effect can only be changed to Wave or Color Spring**. A change that
   leaves an `Other` effect as it is (brightness, speed) is allowed because the effect byte is
   written back exactly as read.
3. **Which controls are editable** (read-modify-write, only the changed field differs from what was
   read): effect (Wave, Color Spring), brightness, speed. **Direction** only while the effect is
   Color Spring (its encoding is captured only there). **Colour** only while the effect is Color
   Spring (for Wave the vendor writes a fixed colour whose meaning is not known). Everything else
   is shown but disabled with a short reason. Rainbow and the other 19 effects are shown as "soon".
4. **Checked write.** `apply_lighting` reads `0x87`, refuses with nothing sent when it differs from
   the state the app read (stale), sends the frame, polls `0x87` until it matches (as for keys)
   and reports verified, did not take, or unknown. Read-back compares all seven bytes.
5. **Restore point.** The snapshot format gains an optional lighting state (a schema version
   bump; older files still load). It is saved before the first write of an apply and holds the
   exact seven bytes read, so Restore writes back the original bytes, including the unknown ones.
6. **Pending and the banner.** Lighting edits are one pending item beside the key edits; the banner
   counts them ("N unsaved changes in Lighting") and Apply all writes keys first, then lighting,
   stopping at the first failure. Discard drops them. One restore point covers both.
7. **View.** The Lighting section follows UX 0007 A: the effect list, brightness, speed, direction,
   colour (swatches plus hex and R/G/B fields) and an approximate preview strip.
8. **Hardware.** The write is first run on the keyboard with the maintainer's consent in an
   opt-in test that reads the state, changes brightness by one step, checks it and restores the
   original seven bytes. No other write is tried until that passes.

## Consequences

- Positive: lighting is editable without losing the bytes the app does not understand.
- Negative / trade-offs: only two effects, and direction and colour only for Color Spring, until
  more is captured; the preview is approximate.
- Follow-up decisions needed: captures of the other effects and of the rainbow colour, each with
  the maintainer's supervision; Per-key RGB (its own topic).

## Security considerations

- Device I/O: the only new command is `0x07`, built from a validated `LightingState`; no raw
  bytes API. No firmware-update, bootloader or reset traffic.
- Untrusted data: `0x87` replies are checked (command byte) before use; nothing is indexed by a
  device-supplied length.
- Files: the snapshot parser stays strict with its size limit; the new lighting field is parsed
  defensively and a corrupt file is refused.
- No network, no new dependencies, no `unsafe`.

## Implementation plan

- [x] `LightingState` decode and encode, `read_lighting` and `build_lighting_write`, byte-exact against the captured `0x07` frames (all 11) and the keyboard's own `0x87` reply. The `Other` refusal lives in `with_effect` (an `Other` effect can only come from a read), so a state read with an uncaptured effect can still have its brightness or speed written; a reply with speed or brightness above 4 or a play mode above 1 is refused
- [x] Snapshot with an optional lighting state (schema bump, old files still load) and the store tests
- [x] `apply_lighting` and `restore_lighting`: stale check, send, read-back poll, per-result outcome, mock-tested
- [x] Opt-in hardware test of the write (brightness one step, restore the original seven bytes), run with the maintainer's consent
- [x] The app reads the lighting state with the keymap; pending lighting edit; banner count; Apply all and Restore include it. The app side is in place and tested; nothing in the window stages a lighting edit until the Lighting view (next item)
- [ ] The Lighting section per UX 0007 A, with the disabled-with-reason rules

## Changelog

- 2026-12-25 — Proposed, after UX 0007 was decided (Option A)
- 2026-12-25 — Accepted by the maintainer. Step 1: `lighting.rs` in `crates/device` (state, read, frame). Nothing sends the write yet
- 2026-12-25 — Step 2: the snapshot format gains an optional `lighting` line (version 2; version 1 files still load and are still written when there is no lighting) and `capture_with_lighting` reads the state before the tables
- 2026-12-25 — Step 3: `apply_lighting` and `restore_lighting` in `lighting_write.rs` (stale check, send, read-back poll comparing all seven bytes). Mock-tested only; nothing in the app calls them yet and no hardware write has been run
- 2026-12-25 — Step 4: opt-in hardware test of the lighting write (`YUNZII_ALLOW_LIGHTING_WRITE=1`). Run with the maintainer's consent: brightness 3 → 2 verified by read-back, then the original seven bytes restored and verified. The first attempt failed on the read-only session start (config interface unresponsive, as before); nothing was written, and it passed after a replug
- 2026-12-25 — Step 5: the keymap read includes the lighting state; `Pending` holds one lighting edit (counted per changed control in the banner); Apply all writes keys, then lighting only if every key verified, with one restore point holding both; Restore puts the lighting back first, then the keys; the Details table has a Lighting row. No control stages an edit yet (the view is the last item)
