# Capture procedure

How protocol captures are made (ADR-0005). Captures live in [captures/](captures/).

## Rules

1. Only on the maintainer's own keyboard, using the vendor web app unmodified.
2. **Read-only first.** Use controls that read ("Read Device Configuration", switching views).
   Do not press Confirm, Reset Key, Write, Restore Factory Settings or anything under firmware
   upgrade. Never capture, document or replay firmware, bootloader or factory-reset traffic.
   Write captures (a profile, a lighting value, one key) need the maintainer's explicit consent,
   one change at a time, each undone afterwards; see
   [write-commands.md](write-commands.md).
3. One capture per user action. Write the action next to the bytes.
4. Never type real text (passwords, messages) while a capture runs. Key presses may appear in
   input reports.
5. Before committing, run the scrubbing checklist below.

## Driving the vendor app safely

The vendor app has a "Restore Factory Settings" link in the bottom right corner of every page and
it acts **without a confirmation dialog**. On 2026-12-24 an automated click landed on it after the
window was resized, and the keyboard was reset. When a tool clicks for you:

- Never resize the window or change zoom during a session: the layout moves.
- Screenshot before every click and keep every target well away from the bottom right corner.
- If a click needs text input, confirm the field has focus before typing. The colour picker is
  Chrome's native popup: set the page's colour input from script instead of clicking in it, and
  never click in the row where the picker's number fields overlap the factory link.
- Do writes by hand, or one change at a time with the maintainer watching.

## Method: log the WebHID calls in the browser

The vendor app talks to the keyboard with the browser's WebHID API. We wrap three methods of
`HIDDevice.prototype` so each call is recorded and then passed through **unchanged** (the app
behaves as normal). Nothing is modified in the vendor's code or files.

1. Open the vendor configurator in Chromium (the device must already be authorised for the site,
   or authorise it through the browser's own chooser).
2. In the page console (or an automation tool), install the logger:

   ```js
   window.__cap = [];
   const hex = (b) => Array.from(new Uint8Array(b.buffer.slice(b.byteOffset, b.byteOffset + b.byteLength)))
     .map((x) => x.toString(16).padStart(2, "0")).join("");
   const proto = HIDDevice.prototype;
   const t0 = performance.now();
   const where = (d) => d.collections.map((c) => c.usagePage.toString(16) + "/" + c.usage).join(",");
   for (const method of ["sendFeatureReport", "sendReport"]) {
     const original = proto[method];
     proto[method] = function (id, data) {
       window.__cap.push({ t: Math.round(performance.now() - t0), op: method, dev: where(this), id, hex: hex(data) });
       return original.apply(this, arguments);
     };
   }
   const receive = proto.receiveFeatureReport;
   proto.receiveFeatureReport = async function (id) {
     const result = await receive.apply(this, arguments);
     window.__cap.push({ t: Math.round(performance.now() - t0), op: "receiveFeatureReport", dev: where(this), id, hex: hex(result) });
     return result;
   };
   ```
3. Perform **one** read-only action in the app.
4. Read `window.__cap`, check that every request is a query (see the checks below), and save it
   under `captures/YYYY-MM-DD-<action>.txt` with the header used in the existing capture.

Alternative on Linux: `usbmon` + Wireshark, filtering on the device address and the
`GET_REPORT` / `SET_REPORT` control transfers of interface 2.

## Checks before saving

- Every request has the framing in [feature-report-framing.md](feature-report-framing.md)
  (checksum valid) and contains no payload beyond the header, for a read capture.
- The action did not change any setting. When in doubt, read the configuration again and compare.

## Scrubbing checklist

- [ ] No typed text, no serial number, no host-specific path or username in the file.
- [ ] No traffic from firmware update, bootloader or factory reset.
- [ ] The header says date, firmware version, interface and the single action performed.
- [ ] No vendor scripts, binaries or assets are stored.
