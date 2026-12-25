# Linux: device access (udev)

On Linux the configurator reads and writes the keyboard through `/dev/hidraw*`, which is
root-only by default. A udev rule gives your normal user access to **only** the Yunzii B75 Pro's
configuration channel (USB `3151:4015`, interface 2). You need it once, and there are three ways
to get it.

## 1. From the app (AppImage and tarball installs)

When the keyboard is found but cannot be opened, the app shows an amber banner. **Set up access**
shows the exact rule and where it goes, then asks your system for your password through `pkexec`
(polkit) and installs it. The app never sees the password. Afterwards press **Rescan**; if the
keyboard is still not readable, unplug and replug it. The banner's **Details** button explains the
rule, and **Manual commands** shows the commands below with a Copy button.

## 2. By hand

```sh
sudo install -m 0644 packaging/linux/70-yunzii-b75-pro.rules /etc/udev/rules.d/
sudo udevadm control --reload-rules
sudo udevadm trigger --subsystem-match=hidraw
```

Then unplug and replug the keyboard. The rule uses the `uaccess` tag, so access is granted to the
user logged in at the console (systemd-logind); no group membership is needed.

`packaging/linux/install-udev-rule.sh` does the same in one step (as root, no arguments): it installs
the bundled rule atomically, refuses to follow symlinks, and reloads udev. The app runs it through
`pkexec` when you choose "Set up access" (ADR-0007).

## 3. Inside Flatpak

A Flatpak sandbox cannot write to the host's udev rules, so the app does not offer **Set up
access** there. Its banner shows the manual commands instead: run them in a terminal on your
computer, not inside the sandbox.

To remove it: delete `/etc/udev/rules.d/70-yunzii-b75-pro.rules` and reload the rules.

The rule opens up **only interface 2**, the vendor-defined configuration channel. The keyboard's
typing interfaces (0 and 1) stay as they are: granting them would let any program you run read your
raw keystrokes.

To check the rule without installing it (no root, nothing on the system changes), run
`packaging/linux/check-udev-rule.sh`. It verifies the syntax and, with a keyboard plugged in, shows
which of its hidraw nodes would be tagged. Other software can still grant more on your machine:
for example OpenRGB's own udev rules also match `3151:4015` and open every interface.

The 2.4G dongle and Bluetooth modes have different identifiers and are not covered.
