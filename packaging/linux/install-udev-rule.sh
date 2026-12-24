#!/bin/sh
# Installs the bundled udev rule so the logged-in user can open the Yunzii B75 Pro's configuration
# channel. The app runs this through pkexec (ADR-0007), so it takes no arguments, reads nothing the
# user supplies and writes one fixed file. pkexec also clears the environment.
#
# Only for tests: YUNZII_UDEV_TEST_DIR replaces the destination directory and skips the root check
# and the udev reload. pkexec never passes it on.
set -eu
umask 022
PATH=/usr/sbin:/usr/bin:/sbin:/bin
export PATH

[ "$#" -eq 0 ] || { echo "install-udev-rule: takes no arguments" >&2; exit 2; }

name=70-yunzii-b75-pro.rules
here=$(cd "$(dirname "$0")" && pwd)
src="$here/$name"
test_dir=${YUNZII_UDEV_TEST_DIR:-}
dest_dir=${test_dir:-/etc/udev/rules.d}
dest="$dest_dir/$name"

if [ -z "$test_dir" ] && [ "$(id -u)" -ne 0 ]; then
    echo "install-udev-rule: must run as root (the app starts it through pkexec)" >&2
    exit 1
fi
if [ -L "$src" ] || [ ! -f "$src" ]; then
    echo "install-udev-rule: the bundled rule is missing: $src" >&2
    exit 1
fi
if [ -L "$dest_dir" ] || [ ! -d "$dest_dir" ]; then
    echo "install-udev-rule: $dest_dir is not a directory" >&2
    exit 1
fi
if [ -L "$dest" ]; then
    echo "install-udev-rule: refusing to replace a symlink: $dest" >&2
    exit 1
fi

tmp=$(mktemp "$dest_dir/.$name.XXXXXX")
trap 'rm -f "$tmp"' EXIT
cat "$src" > "$tmp"
chmod 0644 "$tmp"
mv -f "$tmp" "$dest"
trap - EXIT

if [ -z "$test_dir" ]; then
    udevadm control --reload-rules
    udevadm trigger --subsystem-match=hidraw
fi
echo "Installed $dest"
