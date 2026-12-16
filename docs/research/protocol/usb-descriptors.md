# B75 Pro: USB and HID descriptors

Source: the keyboard connected over USB to a Linux machine (firmware `ID1882_V103`). Read-only:
`lsusb` and the HID report descriptors exposed by the kernel under
`/sys/class/hidraw/*/device/report_descriptor`. No report was sent to the device.

## Identification

| Field | Value |
| ----- | ----- |
| USB vendor ID | `0x3151` (manufacturer string "ROYUAN") |
| USB product ID | `0x4015` (product string "YUNZII B75 PRO") |

The 2.4G dongle and Bluetooth modes use other identifiers and are not covered here.

## HID interfaces

The device exposes three HID interfaces.

| Interface | Usage page / usage | Purpose | Reports |
| --------- | ------------------ | ------- | ------- |
| 0 | `0x01` / `0x06` (Generic Desktop, Keyboard) | Boot-style keyboard | 8-byte input, 1-byte LED output |
| 1 | several: Consumer (`0x0C`), System Control, Keyboard (NKRO, report ID 1), Mouse (report ID 6), vendor `0xFFFF` / `0x01` (report ID 5, 3-byte input) | Media keys, N-key rollover, mouse emulation | Input reports with IDs 1 to 6 |
| 2 | `0xFFFF` / `0x02` (vendor defined) | **Configuration channel** (assumed from its shape) | One 64-byte **feature** report, no report ID, no input or output reports |

Interface 2's descriptor decodes as: usage page `0xFFFF`, usage `0x02`, application collection,
logical range -128..127, 64 fields of 8 bits, `Feature (Data, Variable, Absolute)`.

So configuration traffic is expected to use 64-byte HID **feature** reports on interface 2
(`GET_REPORT` / `SET_REPORT` control transfers). The command format is **not yet known**; it
needs captures per [ADR-0005](../../adr/0005-protocol-discovery-and-device-access.md).

Our enumeration filter therefore matches vendor ID, product ID, usage page `0xFFFF` and usage
`0x0002`.
