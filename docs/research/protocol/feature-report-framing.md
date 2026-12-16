# Configuration protocol: framing and first findings

Evidence: [captures/2026-12-17-read-device-configuration.txt](captures/2026-12-17-read-device-configuration.txt)
(firmware `ID1882_V103`, USB `3151:4015`, interface 2). This is our own description of the
observed bytes. **Status: partial.** Only what the capture shows is stated as fact.

## Transport (observed)

- HID **feature reports** on interface 2 (usage page `0xFFFF`, usage `0x0002`), report ID `0`,
  **64 bytes** each (WebHID's `sendFeatureReport` / `receiveFeatureReport`).
- Strictly request/response: the app sends one feature report, then immediately reads one back.
  47 request/response pairs were seen, no input or output reports on this interface.

## Request frame (observed)

| Byte | Meaning |
| ---- | ------- |
| 0 | Command code |
| 1 | Parameter 1 (for `0x89`: layer index `0..2`; for `0x90`: always `0` here) |
| 2 | Parameter 2 (for `0x89` and `0x90`: page index `0..7`) |
| 3 to 6 | Zero in every captured request |
| 7 | Checksum: `0xFF − (bytes 0..6 summed, modulo 256)`, so bytes 0..7 sum to `0xFF` modulo 256 |
| 8 to 63 | Zero in every captured read request |

The checksum rule held for all 47 captured requests (verified when the capture file was built).

## Response frame (observed)

- For the single-shot commands the response echoes the command code in byte 0 and carries
  data after it (for example `0x87`, `0x88`, `0x92`).
- For the paged commands `0x89` and `0x90` the response has **no echoed header**: all 64 bytes
  are data for the requested page.
- Responses were not checksum-verified yet (the capture does not show a rule for them).

## Commands seen during "Read Device Configuration" (in order)

| Code | Request | Response summary | Likely meaning (unconfirmed) |
| ---- | ------- | ---------------- | ---------------------------- |
| `0x85` | no params | exact echo | handshake or "enter configuration" |
| `0x89` | layer `0..2` × page `0..7` (24 requests) | 64-byte pages; pages 6 and 7 are all zero | keymap read: pages 0 to 5 carry data |
| `0x90` | page `0..7`, read twice (16 requests) | pages 0 to 5 carry data, 6 and 7 are zero | a second table (Fn layer or macro data) |
| `0x87` | no params | `87 0b 04 04 11 b0 56 03` | version or device info |
| `0x88` | no params | `88 04 02 04 00 ff ff ff` | device info or lighting state |
| `0x92` | no params | `92 78 00 78 00 90 06 90 06` | possibly timers (two values `0x0078`, two `0x0690`) |
| `0x97` | no params | `97 01 00 …` | unknown flag |
| `0x91` | no params | `91 00 01 00 …` | unknown |
| `0x86` | no params | exact echo | possibly "leave configuration" |

All 47 requests carried no payload, consistent with queries.

## Keymap data (partial reading)

In the `0x89` pages, the values include USB HID usage IDs that match the physical layout read
column by column from the top left: `0x29` Esc, `0x35` grave, `0x2B` Tab, `0x39` Caps Lock,
`0xE1` Left Shift, `0xE0` Left Ctrl, then `0x3A` F1, `0x1E` 1, `0x14` Q, `0x04` A, and so on
(`0x1D` Z and `0xE3` Left GUI start page 1). Layer index 0 differs from 1 and 2 in a few bytes
(pages 0 and 5, around `0a 0e` / `0a 18` byte pairs); layers 1 and 2 are identical in this capture. The exact per-key entry layout
is **not decoded yet**.

## Open questions

- Entry layout in the keymap pages (width, meaning of `0a 0e` markers) and what layers 0 to 2 mean
  (base layer, Fn layer, profile?).
- What `0x90` stores, and why the app reads it twice.
- Meaning of `0x87`, `0x88`, `0x91`, `0x92`, `0x97` responses; where the firmware string
  (`ID1882_V103`) comes from.
- Write commands (not captured, and not to be guessed): capture a single, deliberate
  assignment change on a test key with the maintainer, with read-before and read-after.
- Whether the response carries a checksum.

## Verification on hardware

On Linux with `hidapi` (hidraw backend), a feature report is framed as 65 bytes: the report ID
byte `0x00` followed by the 64-byte payload, for both send and get. A replay of the captured
exchanges `0x85`, `0x88` and `0x86` returned exactly the recorded replies (`cargo test -p
yunzii-device -- --ignored`). The same framing on macOS and Windows is **not yet verified**.

## Consequence for the code (ADR-0005)

`HidApiTransport` and `build_request` (framing and checksum) are implemented from this
document. Parsing of responses stays out until the entries are decoded.
