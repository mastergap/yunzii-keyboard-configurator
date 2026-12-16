# Linux: device access (udev)

On Linux the configurator reads and writes the keyboard through `/dev/hidraw*`, which is
root-only by default. Install the udev rule once so your normal user can access **only** the
Yunzii B75 Pro (USB `3151:4015`):

```sh
sudo install -m 0644 packaging/linux/70-yunzii-b75-pro.rules /etc/udev/rules.d/
sudo udevadm control --reload-rules
sudo udevadm trigger --subsystem-match=hidraw
```

Then unplug and replug the keyboard. The rule uses the `uaccess` tag, so access is granted to the
user logged in at the console (systemd-logind); no group membership is needed.

To remove it: delete `/etc/udev/rules.d/70-yunzii-b75-pro.rules` and reload the rules.

The 2.4G dongle and Bluetooth modes have different identifiers and are not covered.
