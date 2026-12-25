# Yunzii B75 Pro Configurator (unofficial)

An **offline**, open-source desktop app to configure the **Yunzii B75 Pro** keyboard on
**macOS, Windows and Linux**: key remapping, Fn layer, macros, lighting effects and per-key RGB,
without a browser or an internet connection.

> **Status: early design phase.** No usable app yet. Decisions are being made in
> [docs/adr/](docs/adr/); see the [ADR index](docs/adr/README.md) for what is planned and what is
> implemented.

> **Disclaimer:** this is an independent community project. It is **not affiliated with, endorsed
> by or supported by Yunzii**. "Yunzii" and "B75 Pro" are used only to describe compatibility.
> Using this software is at your own risk. It never sends firmware or bootloader commands.

## Why

The vendor's configurator is a web app that needs a Chromium browser with WebHID and an internet
connection. This project aims for the same features in a native, offline app with a modern design.
Planned scope: [feature inventory](docs/research/web-configurator-features.md).

## Planned stack

Rust with a native GUI (iced) and USB HID via `hidapi`: see
[ADR-0002](docs/adr/0002-application-stack.md).

## Linux: keyboard access

Linux needs a one-time udev rule before the app can open the keyboard. The app offers to install
it (**Set up access** in the banner) and shows the manual commands as a fallback. Details, undo
steps and the Flatpak case: [docs/linux-udev.md](docs/linux-udev.md).

## How this project is developed

- Decisions first: every significant change starts as an **ADR** ([docs/adr/](docs/adr/)).
- UI first: UI changes start as **HTML mockups** to compare ([docs/ux/](docs/ux/)).
- Then implementation, with tests and CI.

Full process: [docs/process/workflow.md](docs/process/workflow.md). Contributing:
[CONTRIBUTING.md](CONTRIBUTING.md). Security: [SECURITY.md](SECURITY.md).

## License

[MIT](LICENSE)
