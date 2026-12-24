# Write commands seen so far (profile, lighting, key)

Evidence: [captures/2026-12-24-profile-lighting-key-writes.txt](captures/2026-12-24-profile-lighting-key-writes.txt)
(firmware `ID1882_V103`). Framing of read requests: [feature-report-framing.md](feature-report-framing.md).
**Status:** observed only. Nothing here is implemented in code, and nothing may be sent from our
code until an ADR covers writing (ADR-0004: write only what the user asked, read before, verify after).

## Checksum depends on the command

All frames are 64 bytes, report ID 0. The checksum is always `0xFF` minus the sum of every byte
before it (modulo 256), but its position differs:

| Command | Checksum at | Covers |
| ------- | ----------- | ------ |
| `0x05` profile, and all read requests | byte 7 | bytes 0 to 6 |
| `0x07` lighting | byte 8 | bytes 0 to 7 |
| `0x13` key | byte 7 | bytes 0 to 6 only; the payload at bytes 8 to 11 is **not** covered |

All three were checked against every captured frame. The writes were followed by no read of a
reply in the app.

## `0x05`: set active profile

`05 PP 00 00 00 00 00 CC`, with `PP` = `00`, `01`, `02` for Profile 1, 2, 3. The base tables read
with `0x89` and the profile index in write frames line up (see below), so base table `N` is
Profile `N + 1`.

## `0x07`: lighting state (read with `0x87`)

The app's `0x87` read returns the current state and `0x07` writes it, with the same 7 data bytes:

| Byte | Meaning |
| ---- | ------- |
| 0 | `0x07` (write) / `0x87` (read reply) |
| 1 | Effect: `0x04` Wave, `0x0B` Color Spring (others not captured) |
| 2 | Speed, **inverted**: `4 − UI speed` (UI 2 is `02`, UI 3 is `01`, UI 0 is `04`) |
| 3 | Brightness, 0 to 4 |
| 4 | Not understood: `0x08` for Wave; `0x11` and `0x17` seen with Color Spring |
| 5 to 7 | RGB colour; the app writes `fa ff fa` for Wave and `ff 80 00` for the custom colour it shows |

The keyboard's own value before the session was `0b 04 04 11 b0 56 03` (Color Spring, speed 0,
brightness 4, custom colour RGB 176, 86, 3), and after a factory reset `04 02 04 08 ff ff ff`.
**The app does not write back what it read**: restoring an effect through the UI replaced the
custom colour and byte 4. A future restore feature must keep the original bytes.

## `0x13`: write one key

`13 PP II 00 00 00 00 CC` then `E0 E1 E2 E3` at bytes 8 to 11:

- `PP` is the profile (`00` for Profile 1), `II` is the entry index, `column * 6 + row` as in
  [keymap-tables.md](keymap-tables.md) (Ins is `0x55` = 85, column 14 row 1).
- `E0..E3` is the 4-byte table entry that ends up stored. Both writes read back exactly as sent.
- Default Ins: `00 00 49 00` (`0x49` = Insert). Combo L-Ctrl + C: `00 E0 06 00`.
- Hypothesis, one sample only: a combo stores its keys after the kind byte, in press order
  (`E0` = Left Ctrl, `06` = C), and a single key sits in the second slot. A three-key combo is
  needed to confirm.
- "Reset Key" in the app is the same write with the default entry.

## Not captured

Fn layer writes (`0x90` side), macros, key disabling, the knob function, per-key lighting, and
anything that restores or resets the device. The last category is out of scope by rule
([capture-procedure.md](capture-procedure.md)).
