# Keymap tables (commands `0x89` and `0x90`)

Evidence: [captures/2026-12-17-read-device-configuration.txt](captures/2026-12-17-read-device-configuration.txt)
(firmware `ID1882_V103`). Framing: [feature-report-framing.md](feature-report-framing.md).
Implemented read-only in `crates/device/src/keymap.rs` (`KeyAction`, `FirmwareFunction`). **Status:** layout and the common entry
shapes and the Fn-table firmware functions are decoded; the meaning of the three base tables is not.

## Table layout (observed)

- A table is **6 pages of 64 bytes** (pages 6 and 7 were all zero and are not read by our code).
  Pages are read with `0x89 <layer> <page>` (base) or `0x90 0 <page>` (Fn layer).
- A page holds **16 entries of 4 bytes**; 6 pages give 96 entries, which is a **16 column × 6 row
  matrix stored column by column**: the entry for `(column, row)` is entry number
  `column * 6 + row` counting across the pages.
- Matrix positions are electrical, not physical. The physical layout is shown in the app as the
  keyboard picture; the mapping from matrix positions to the picture is still to be written
  (the capture fits the 75% layout: column 0 is Esc, `` ` ``, Tab, Caps, Shift, Ctrl).

## Entry shapes (observed)

| Bytes | Meaning | Seen |
| ----- | ------- | ---- |
| `00 00 00 00` | Unassigned (also empty matrix positions) | yes |
| `00 00 UU 00` | USB HID keyboard-page usage `UU` (`0x29` Esc, `0x04` A, `0xE0` Left Ctrl) | yes |
| `03 00 LL HH` | USB HID consumer-page usage `HHLL` (little endian): `0x00E9` volume up, `0x0194` My Computer | yes |
| `0A AA BB 00`, `0D AA BB 00`, `0E 00 BB 00` | Firmware functions, decoded in [Firmware functions](#firmware-functions-fn-table) | yes |
| anything else | Not seen; kept verbatim by the parser | no |

Only the shapes above occur in the capture; byte 1 of keyboard entries and byte 3 were always
zero. Whether byte 1 carries modifiers for key combos ("up to 3 keys" in the vendor app) is
**unknown**: it needs a capture of a combo assignment.

## What the capture shows

- **Base tables `0x89`, indexes 0 to 2.** All three describe the standard 75% ANSI map. They
  differ only at two positions: the knob-press position `(14, 0)` holds `0A 18 00 00` in table 0
  and `0A 0E 00 00` in tables 1 and 2, and position `(1, 4)` (left of Z, no physical key) holds
  `0A 0E 00 00` in table 0 and is empty in tables 1 and 2. What the three tables are (layers,
  profiles, or something else) is **not established**.
- **Knob:** the two entries `03 00 E9 00` (volume up) and `03 00 EA 00` (volume down) sit at
  `(4, 5)` and `(5, 5)`, matrix positions under the space bar that have no physical key. They are
  very likely the knob's clockwise and counter-clockwise actions; unconfirmed.
- **Fn key:** `0A 01 00 00` at `(10, 5)`.
- **Fn table `0x90`.** Same 16 × 6 shape. F1 to F12 (columns 1 to 12, row 0) are consumer
  usages: `0x0194` (My Computer), `0x0223` (browser home), `0x0192` (calculator), `0x0183` (media
  player), `0x00B6` (previous), `0x00B5` (next), `0x00CD` (play/pause), `0x00B7` (stop), `0x00E2`
  (mute), `0x00EA` (volume down), `0x00E9` (volume up), `0x018A` (mail). That matches the vendor
  app's media functions. Other Fn entries use kinds `0A`, `0D` and `0E` (for example `0E 00 00 00`
  to `0E 00 05 00` on the number keys 1 to 4, and `0D xx xx 00` around the arrow keys), probably
  profile, lighting and lock functions; undecoded. A few are keyboard usages: `0x47` Scroll Lock,
  `0x46` PrtSc, `0x4A` Home.
- The `0x90` table was identical in both reads of the capture.

## Firmware functions (Fn table)

Decoded on 2026-12-25 **without any write**: after "Read Device Configuration" the vendor app shows a
tooltip ("Fn + key / function name") when the mouse is over a key assigned on the Fn layer. The live
`0x90` table (read in that same click, identical to the 2026-12-17 capture except for a user-assigned
Fn + P) was matched key by key with those tooltips. The names are the app's, kept verbatim; names in
quotes are shown as written there.

| Entry | Key | Function (app's name) |
| ----- | --- | --------------------- |
| `0A 02 00 00` | Esc | "Reset": a **reset function. Never sent by this project** (ADR-0004) |
| `0A 03 00 00` | Win | "Win lock" |
| `0A 04 00 00` | Space | listed as "System Key" (no name shown; the app does not allow changing it) |
| `0A 05 00 00` / `0A 05 01 00` | 9, A / 0, S | "Switch to Windows" / "Switch to macOS" |
| `0A 08 00 00` | Right Ctrl | "Check battery" |
| `0A 0C 00 00` | Backspace | "KEYCODE_Powersave" (power save) |
| `0D 01 00 00` | Ins | "LEDMODELOOP" (next lighting effect) |
| `0D 02 01 00` / `0D 02 02 00` | Up / Down | "LEDBRIINC" / "LEDBRIDEC" (brightness up / down) |
| `0D 03 01 00` / `0D 03 02 00` | Left / Right | "Speed -" / "Speed +" |
| `0D 05 00 00` / `0D 05 01 00` | PgUp / End | "Effect mode" / "Color" |
| `0E 00 00 00`, `0E 00 01 00`, `0E 00 02 00` | 1, 2, 3 | "Bluetooth 1", "Bluetooth 2", "Bluetooth 3" |
| `0E 00 05 00` | 4 | "2.4G" |

So the kind byte groups them: `0A` system and device functions, `0D` lighting, `0E` connection mode
(the third byte picks the slot; `03` and `04` are not assigned on this keyboard, probably USB
cable and a fifth slot, unconfirmed). Base-table entries `0A 18` (knob press, table 0) and `0A 0E`
(knob press in tables 1 and 2, and the position left of Z in table 0) were not looked at: the tooltips
exist only on the Fn page.

## Hardware check

`cargo test -p yunzii-device keymap -- --ignored` reads the three base tables and the Fn table
from a connected keyboard (inside the vendor app's `0x85` and `0x86` bracket) and compares them
with the capture. It passed on Linux (hidraw) on 2026-12-24 before the accidental factory reset.
**On 2026-12-25 it fails for base table 0 at two positions**: the knob press now holds `0A 0E`
(it was `0A 18`) and the position left of Z is empty (it held `0A 0E`). Table 0 now has the same
shape as tables 1 and 2, which is what a factory reset gives; the other tables and the Fn table
still match. The test needs a fresh capture of the reset keyboard to be green again. It is
read-only. Not verified on macOS or Windows.

## Open questions

- Whether base table `N` really is Profile `N + 1` for tables 1 and 2: confirmed for table 0 by a key write (see [write-commands.md](write-commands.md)).
- The base-table function entries `0A 18` and `0A 0E` (knob press and the matrix position left of Z),
  and the unassigned connection slots `0E 00 03` and `0E 00 04`.
- How a three-key combination and a macro assignment are encoded. A two-key combo (L-Ctrl + C) is stored as `00 E0 06 00`.
- Whether the `0x85` / `0x86` bracket is required for reads.
- All write commands. Not captured, and not to be guessed.
