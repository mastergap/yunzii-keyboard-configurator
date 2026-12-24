#!/bin/sh
# Checks the udev rule without installing it: syntax first, then (if a B75 Pro is plugged in) which
# of its hidraw nodes the rule would tag for the logged-in user. Runs in a private mount namespace,
# changes nothing on the system and needs no root. Expected: only interface 2 gets "uaccess".
set -eu
here=$(cd "$(dirname "$0")" && pwd)
rule="$here/70-yunzii-b75-pro.rules"
udevadm verify --no-style "$rule"

work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
mkdir "$work/rules" "$work/empty"
cp "$rule" "$work/rules/"

found=0
for node in /sys/class/hidraw/hidraw*; do
    usb=$(readlink -f "$node/device/../..")
    [ "$(cat "$usb/idVendor" 2>/dev/null)" = 3151 ] || continue
    [ "$(cat "$usb/idProduct" 2>/dev/null)" = 4015 ] || continue
    found=1
    iface=$(cat "$node/device/../bInterfaceNumber")
    tags=$(unshare -Urm sh -c "mount --bind '$work/rules' /etc/udev/rules.d &&
        mount --bind '$work/empty' /usr/lib/udev/rules.d &&
        udevadm test '$node' 2>&1" | sed -n '/^Current Tags:/,/^Properties:/p')
    if [ "$iface" = 02 ]; then want=yes; else want=no; fi
    if printf '%s\n' "$tags" | grep -q uaccess; then got=yes; else got=no; fi
    echo "$(basename "$node") interface $iface: uaccess=$got (expected $want)"
    [ "$got" = "$want" ] || { echo "FAIL" >&2; exit 1; }
done
[ "$found" = 1 ] || echo "No B75 Pro connected: only the syntax was checked."
echo OK
