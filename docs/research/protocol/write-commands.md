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

The active profile reads back in byte 1 of the reply to `0x85` (checked 2026-12-25 for Profiles 1 and 2: `85 00 …` and `85 01 …`, 500 ms after the switch; `0x87`, `0x88`, `0x91`, `0x92`, `0x97` and `0x86` did not change). Profile 3 reads back as `85 02 …` (hardware test, 2026-12-25).

## `0x07`: lighting state (read with `0x87`)

The app's `0x87` read returns the current state and `0x07` writes it, with the same 7 data bytes:

| Byte | Meaning |
| ---- | ------- |
| 0 | `0x07` (write) / `0x87` (read reply) |
| 1 | Effect: `0x04` Wave, `0x0B` Color Spring (others not captured) |
| 2 | Speed, **inverted**: `4 − UI speed` (UI 2 is `02`, UI 3 is `01`, UI 0 is `04`) |
| 3 | Brightness, 0 to 4 |
| 4 | High nibble: play mode (`0` Outward, `1` Inward), seen with Color Spring. Low nibble not understood: `8` for Wave, `7` after picking a colour, and `1` in the keyboard's original state |
| 5 to 7 | RGB colour; the app writes `fa ff fa` for Wave and `ff 80 00` for the custom colour it shows |

The keyboard's own value before the session was `0b 04 04 11 b0 56 03` (Color Spring, speed 0,
brightness 4, custom colour RGB 176, 86, 3), and after a factory reset `04 02 04 08 ff ff ff`.
**The app does not write back what it read**: restoring an effect through the UI replaced the
custom colour and byte 4. A future restore feature must keep the original bytes.

## `0x13`: write one key

`13 PP II 00 00 00 00 CC` then `E0 E1 E2 E3` at bytes 8 to 11:

- `PP` is the profile byte (`00` for Profile 1). **It does not select the table**: a write always goes to the table of the **active** profile. With Profile 1 active, `PP` = `01` changed table 0; with Profile 2 active, `PP` = `00` changed table 1 ([capture](captures/2026-12-25-write-profile-byte.txt)). To change another profile, switch to it first, write, and switch back. Send `PP` equal to the active profile. `II` is the entry index, `column * 6 + row` as in
  [keymap-tables.md](keymap-tables.md) (Ins is `0x55` = 85, column 14 row 1).
- `E0..E3` is the 4-byte table entry that ends up stored. Both writes read back exactly as sent.
- Default Ins: `00 00 49 00` (`0x49` = Insert). Combo L-Ctrl + C: `00 E0 06 00`.
- Hypothesis, one sample only: a combo stores its keys after the kind byte, in press order
  (`E0` = Left Ctrl, `06` = C), and a single key sits in the second slot. A three-key combo is
  needed to confirm.
- "Reset Key" in the app is the same write with the default entry.

## `0x15`: write one Fn-layer key

`15 PP II 00 00 00 00 CC` then the entry at bytes 8 and up, same shape as `0x13`. Seen once: profile
`00`, entry `0x3E` (62, Fn + P), payload `00 46`, which read back as `00 46 00 00`.

**Fn-layer function assigned in the app (2026-12-25, Fn + Q on Profile 1,
[capture](captures/2026-12-25-fn-layer-function-write.txt)):** index `08` is `column * 6 + row` as for
`0x13` (Q is column 1, row 2). The Functions tab wrote **Stop as `03 00 B7 00`** and **Brightness Up as
`03 00 6F 00`**, the same consumer-usage shape as the keys that are already decoded. "Reset Key" wrote an
all-zero entry (`00 00 00 00`), so a key that was grey before is exactly back at its default. The checksum
is `E2` for all of them: as with `0x13` it covers bytes 0 to 6 only, not the entry.

**The app names the functions on hover.** Hovering a teal key on the Fn-layer page shows a tooltip such as
"Fn + Q / Brightness Up". That gives the function name for the bytes of every assigned entry read with
`0x90`, without any write: the way to decode the `0A`, `0D` and `0E` entries.

**Single keys are stored differently depending on who wrote them.** The keyboard's own defaults
(and "Reset Key") use `00 00 UU 00`; a key assigned in the app's combo screen is written as
`00 UU 00 00` (first slot), and the combo L-Ctrl + C was `00 E0 06 00`. The maintainer's original
Fn + P was `00 00 46 00` and could not be reproduced byte for byte through the app. Presumably the
firmware treats both alike; not tested. A decoder must accept both shapes (done 2026-12-25: `KeyAction::decode` reads `00 UU 00 00` as the key `UU`; writes always use `00 00 UU 00`, the keyboard's own shape. Fn + P is unassigned by default (maintainer, 2026-12-25), so `00 00 46 00` there was set by hand earlier, not a default).

## Choosing a custom colour

Clicking "Custom Color" already sends a lighting write (before any colour is picked). The picker is
Chrome's native colour popup, not page HTML, so automation cannot type in its number fields; its
number fields sit exactly where the page's "Restore Factory Settings" link is in a window of that size.

## A write takes effect a moment later (2026-12-25, hardware)

Reading a table right after a `0x13` / `0x15` write still returns the **old** value; the new one
showed up within about 140 ms (polled every 100 ms, in the same `0x85` session, before `0x86`). So the
closing `0x86` is not what commits a write, but a read-back must wait: our `apply_key` reads the table
up to 15 times, 100 ms apart, and stops at the first read that matches. Not tested: whether a write
without the `0x85` / `0x86` bracket works. Verified on one keyboard (firmware `ID1882_V103`) with
`0x15` (Fn + Q set to Brightness Up, then back to unassigned, whole table identical afterwards).

## Not captured

Other Fn-layer functions (only Stop and Brightness Up), macros, key disabling, the knob function, per-key lighting, and
anything that restores or resets the device. The last category is out of scope by rule
([capture-procedure.md](capture-procedure.md)).
