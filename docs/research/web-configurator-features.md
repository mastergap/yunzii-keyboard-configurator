# Vendor web configurator: feature inventory

Source: the official Yunzii web configurator (`https://app.qmk.top/v4/`, branded "GearHub"),
which uses WebHID in Chromium browsers. Observed on 2026-12-16 with a B75 Pro connected
(firmware `ID1882_V103`), by browsing its pages without changing any setting.

This inventory lists **functionality only**. We do not copy the vendor's visual design, icons,
assets or code. Our UI is designed independently through UX proposals ([../ux/](../ux/)).

**Priority:** `MVP` (first usable release), `Later`, `Out of scope` (not planned, or needs its
own ADR first). **Protocol:** whether the HID commands are documented in `docs/research/protocol/`
(`No` everywhere for now).

## Device

| Feature | Details | Priority | Protocol |
| ------- | ------- | -------- | -------- |
| Detect device | Auto-detect connected keyboard; manual "add device"; list of known devices | MVP | No |
| Read configuration | Read the current keymap/lighting/settings from the keyboard | MVP | No |
| Firmware version | Shows firmware identifier (e.g. `ID1882_V103`) | MVP | No |
| Physical layout | 75% ANSI layout + rotary knob, Fn key | MVP | No |
| Connection modes | Keyboard has USB, 2.4G and Bluetooth modes (sleep settings per wireless mode) | MVP (USB) / Later (2.4G dongle) | No |

## Key remapping: base layer ("Keyboard Settings → Custom Keys")

Select a key on the layout, then assign one of the following. Keys show a "modified" or
"disabled" state. Settings belong to a profile ("Profile 1..N").

| Feature | Details | Priority | Protocol |
| ------- | ------- | -------- | -------- |
| Key combo | Up to 3 keys: letters, digits, symbols; extended keys (Esc, Tab, Caps Lock, Backspace, Enter, Space, left/right Ctrl/Shift/Alt, Win, Menu, arrows, PrtSc, Scroll Lock, Pause, Home, Ins, End, Del, PgUp, PgDn, F1–F12, full numpad) | MVP | No |
| Assign macro | Bind a macro ("key scheme") from the library to a key | MVP | No |
| Functions | Media: previous, next, stop, play/pause, mute, volume up/down, media player, calculator, mail, browser home, search, file explorer, screen brightness up/down, refresh, zoom in/out | MVP | No |
| Mouse functions | Mouse buttons/movement mapped to keys (exact list to confirm) | Later | No |
| Disable key | Key does nothing | MVP | No |
| Reset key | Restore one key to default | MVP | No |
| Profiles | Several keymap profiles, switchable | MVP | No |

## Fn layer ("Fn Layer Settings")

| Feature | Details | Priority | Protocol |
| ------- | ------- | -------- | -------- |
| Fn layer remap | Same assignment types as base layer, per "Fn Profile N" | MVP | No |
| System keys | Some keys are locked as system keys (Fn, Space observed) | MVP | No |
| Clear function | Remove an Fn assignment | MVP | No |

## Other settings ("Keyboard Settings → Other Settings")

| Feature | Details | Priority | Protocol |
| ------- | ------- | -------- | -------- |
| Debounce | Slider 1–10 | MVP | No |
| Sleep timers (minutes) | 2.4G backlight off, 2.4G deep sleep, Bluetooth backlight off, Bluetooth deep sleep | MVP | No |

## Macros ("Key Scheme Library")

| Feature | Details | Priority | Protocol |
| ------- | ------- | -------- | -------- |
| Macro library | Create, list, edit, delete macros | MVP | No |
| Editing | Record key presses, add steps manually, clear | MVP | No |
| Timing | Recorded delays, or a fixed interval in ms | MVP | No |
| Playback mode | Repeat N times / toggle on and off with the assigned key / repeat while held | MVP | No |

## Lighting ("Light Settings → Light")

| Feature | Details | Priority | Protocol |
| ------- | ------- | -------- | -------- |
| Effects | 21 modes: Wave, Ripple, Starlight, Stream, Shadow, Mountain Wave, Sine Wave, Color Spring, Traceless Snowstep, Flower Wave, Kill Two Birds, Circle Wave, Colorful Cross, Snow Fall, Meteor, Always On, Dynamic Breathing, Spectrum Cycle, Custom, Music Follow, Light Shadow | MVP (on-board effects) | No |
| Colour | Rainbow ("Shining") or a single custom colour | MVP | No |
| Brightness | 0–4 | MVP | No |
| Speed | 0–4 | MVP | No |
| Direction | Outward / inward | MVP | No |

## Per-key RGB ("Light Settings → Light Edit")

| Feature | Details | Priority | Protocol |
| ------- | ------- | -------- | -------- |
| Paint keys | Pen colour, colour picker (eyedropper), random colour, eraser | MVP | No |
| Custom layers | Write to / read from custom light layer N | MVP | No |

## More / global

| Feature | Details | Priority | Protocol |
| ------- | ------- | -------- | -------- |
| Firmware upgrade | Flash new firmware | **Out of scope** until its own ADR (bricking risk) | No |
| Music Follow / Light Shadow | Audio- and screen-reactive lighting; vendor needs an extra "IOT driver" helper app. Host-side, continuous streaming to the device | Later | No |
| Restore factory settings | Reset the whole keyboard | Later (needs explicit confirmation, see ADR-0004) | No |
| Key tester ("Test Tool") | Check that keys register | Later | No |
| "Dynamic RGB", "GEAR LAB" | Footer tools, not inspected yet | To investigate | No |
| Language selector | UI language | Later (i18n) | — |
| AI assistant, community sharing | Online vendor services | Out of scope (app is offline) | — |

## New features (not in the vendor app)

| Feature | Details | Priority |
| ------- | ------- | -------- |
| Local config backup | Export/import the full keyboard configuration as a local JSON file | Later |
