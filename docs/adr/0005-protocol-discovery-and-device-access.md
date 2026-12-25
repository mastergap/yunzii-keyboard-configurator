# 0005. Protocol discovery and device access

- **Status:** Accepted
- **Implementation:** In progress
- **Date:** 2026-12-16
- **Supersedes / Superseded by:** —
- **UX reference:** — (no UI; protocol layer only)

## Context

Every feature in the [feature inventory](../research/web-configurator-features.md) depends on the
keyboard's USB HID protocol, and none of it is documented (`Protocol: No` everywhere). The vendor
web configurator (WebHID) is the only known client. The device reports firmware `ID1882_V103`.

We need a way to learn the protocol that is legal-minded (interoperability with hardware the user
owns), does not copy vendor code, and cannot brick a keyboard. We also need to fix how the
`device` crate reaches the hardware, so protocol code stays testable without it
(ADR-0002: `hidapi` behind a transport trait).

## Decision drivers

- **Never brick a keyboard**: no guessed writes, no firmware or bootloader traffic (ADR-0004).
- No vendor code, assets or scripts copied or redistributed.
- Reproducible: every command we implement is backed by a recorded capture and a byte fixture.
- Works without hardware in CI (mock transport, fixtures).
- Cross-platform HID access, with Linux udev handled explicitly.

## Considered options

### Option A: Passive capture of the vendor app's traffic, then a documented protocol (recommended)

Run the vendor configurator on the maintainer's own keyboard while recording USB/HID traffic
(Linux `usbmon` + Wireshark, or the browser's WebHID devtools log). Decode the observed reports
by hand, record them in `docs/research/protocol/` with the user action that caused them, and turn
them into byte fixtures. Write the spec in our own words.
**Pros:** only known-good commands; the capture is the evidence; no vendor code involved.
**Cons:** slow; covers only what we exercise; needs one capture per feature.

### Option B: Read the vendor's web app source to learn the protocol

**Pros:** fast and complete. **Cons:** copies knowledge of vendor code that is not ours to
reuse, risks licence and clean-room problems, and bundles may be minified or change at any time.

### Option C: Active probing (send candidate commands and watch the reply)

**Pros:** can find undocumented features. **Cons:** unknown commands may erase config, flip the
device into a bootloader or brick it. Contradicts ADR-0004.

### Option D: Assume the firmware is QMK/VIA-compatible and use its public protocol

The vendor host is `app.qmk.top`, which hints at a QMK-derived firmware. **Pros:** public,
documented protocol; many tools. **Cons:** an unverified assumption; vendor firmwares often use
custom commands. Worth a **read-only** check (see decision), not a plan.

## Decision

Option A, with a read-only check of Option D first.

**Discovery rules**

1. Capture only on the maintainer's own keyboard, using the vendor app unmodified.
2. Do not capture, document or replay firmware-update, bootloader or factory-reset traffic.
   Those stay out of scope until a dedicated ADR (ADR-0004).
3. Captures live in `docs/research/protocol/captures/` as text (hex dump + the action performed +
   firmware version); the decoded spec in `docs/research/protocol/*.md`. No vendor scripts,
   binaries or assets are stored.
4. Before replaying anything, check whether standard QMK/VIA read-only queries answer
   (protocol version, device identification). Only read commands, only if the capture shows the
   vendor app uses the same framing.
5. A command enters the code only when it has: a capture, a decoded description, and a byte
   fixture. Writes additionally require read-before-write and verify-after-write, and are tested
   first by replaying captures against a mock.

**Device access**

6. `device` defines a `Transport` trait (open, read/write one report, with timeouts and a maximum
   report length). Implementations: `HidApiTransport` (`hidapi`) and `MockTransport` (scripted
   fixtures). Protocol code depends only on the trait.
7. Report parsing is total: every length and field is bounds-checked, errors are typed, and
   parsers are fuzz/property-tested (satisfies ADR-0004 item "HID report validation").
8. Enumeration filters on the B75 Pro's vendor/product ID and usage page, recorded from the
   capture. The Linux udev rule is scoped to those IDs.

## Consequences

- Positive: evidence-backed protocol, no bricking risk from guesses, fully testable offline.
- Negative / trade-offs: slow, feature by feature; the maintainer must run the captures; only
  firmware seen is `ID1882_V103`, so other versions are unsupported until captured.
- Follow-up decisions needed: device quirks across firmware versions; 2.4G dongle and Bluetooth
  (USB only first); a separate ADR for firmware update or factory reset if ever wanted.

## Security considerations

- Device replies are untrusted: strict bounds and length checks, no allocation from
  device-supplied sizes without a cap, no `unsafe` (ADR-0002/0004).
- Capture files may contain device serials or typed text (key presses). Review and scrub before
  committing; never commit captures taken while typing real passwords.
- Writes are limited to what the user asked for, with read-before-write and verify-after-write.
- The QMK/VIA read-only check must use only known read opcodes; no probing of other opcodes.

## Implementation plan

- [x] `docs/research/protocol/` skeleton: capture procedure (usbmon + Wireshark), scrubbing
      checklist, spec template
- [x] Device enumeration and descriptors (vendor/product ID, usage page, report sizes), read-only:
      recorded in `docs/research/protocol/usb-descriptors.md` (from `lsusb` and sysfs)
- [x] `Transport` trait, `MockTransport`, bounds-checked report types in `crates/device`
- [x] `HidApiTransport` (open, feature reports) and request framing with checksum
- [ ] Captures and decoded spec for: read configuration (captured, partially decoded in
      `feature-report-framing.md`), firmware version (command not identified yet)
- [x] Linux udev rule scoped to the keyboard's IDs, plus docs
- [ ] One PR per further feature (keymap, lighting, settings, macros), each with captures and
      fixtures

## Changelog

- 2026-12-16 — Proposed
- 2026-12-17 — Accepted by the maintainer (confirmed in session; status recorded here)
- 2026-12-17 — Descriptors recorded; `Transport`, `MockTransport`, `Report` and read-only enumeration implemented. The config interface uses 64-byte feature reports (vendor page `0xFFFF`, usage `0x02`), so the transport is feature-report based
- 2026-12-17 — First capture ("Read Device Configuration", read-only, 47 request/response pairs) and capture procedure recorded; framing (64-byte feature reports, report ID 0, checksum byte 7) documented
- 2026-12-17 — `HidApiTransport` and `build_request` implemented; a hardware test replays three captured read exchanges (`0x85`, `0x88`, `0x86`) and matches the recorded replies
- 2026-12-24 — Keymap tables decoded from the capture (`keymap-tables.md`): 16 × 6 matrix of 4-byte entries for the three `0x89` base tables and the `0x90` Fn table. Read-only `read_table` and `KeyAction` decoding in `crates/device`, tested against the capture and checked against the live keyboard on Linux. The read-configuration checklist item stays open for the firmware version (command not identified) and the undecoded function entries
- 2026-12-24 — Udev rule narrowed from all three hidraw interfaces of the keyboard to interface 2 only (the configuration channel): the old rule also gave the logged-in user raw read access to the typing interfaces. `packaging/linux/check-udev-rule.sh` checks it without installing. The udev item is ticked (the rule and `docs/linux-udev.md` first came with ADR-0002)
- 2026-12-25 — Write capture of one Fn-layer function (Fn + Q: Stop, Brightness Up, Reset Key), done and undone with the maintainer's consent. The app names functions in a hover tooltip, so the `0A/0D/0E` entries can be decoded read-only. The two open checklist items stay open
- 2026-12-25 — Fn-table firmware functions (`0A`, `0D`, `0E` entries) decoded read-only from the vendor app's hover tooltips and the live `0x90` table (`keymap-tables.md`). The read-configuration item stays open for the firmware version (command not identified) and the base-table entries `0A 18` / `0A 0E`
- 2026-12-25 — `crates/device` decodes the named firmware functions (`FirmwareFunction`), tested against the captured Fn table; the knob entries `0A 18` / `0A 0E` and `0A 04` stay `Special`. The keymap hardware test now fails for base table 0 because the factory reset changed it (two entries); it needs a fresh capture
- 2026-12-25 — `KeyAction::decode` reads the combo screen's single-key shape `00 UU 00 00` as the key `UU` (a user's Fn + P set to PrtSc in the vendor app showed as a locked built-in function). Writes keep the keyboard's own shape `00 00 UU 00`
