#!/bin/sh
# Tests install-udev-rule.sh in a temporary directory: needs no root and changes nothing else.
set -eu
here=$(cd "$(dirname "$0")" && pwd)
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
name=70-yunzii-b75-pro.rules
fail() { echo "FAIL: $*" >&2; exit 1; }
run() { YUNZII_UDEV_TEST_DIR="$1" sh "$here/install-udev-rule.sh" >/dev/null 2>&1; }

mkdir "$work/ok"
run "$work/ok" || fail "install into an empty directory"
cmp -s "$here/$name" "$work/ok/$name" || fail "installed file differs from the bundled rule"
[ "$(stat -c %a "$work/ok/$name")" = 644 ] || fail "mode is not 0644"
[ -z "$(find "$work/ok" -name '.*' -type f)" ] || fail "left temporary files behind"

echo "old" > "$work/ok/$name"
run "$work/ok" || fail "re-install over an older copy"
cmp -s "$here/$name" "$work/ok/$name" || fail "old copy was not replaced"

mkdir "$work/link"
echo "target" > "$work/target"
ln -s "$work/target" "$work/link/$name"
run "$work/link" && fail "replaced a symlink"
[ "$(cat "$work/target")" = target ] || fail "wrote through the symlink"

ln -s "$work/ok" "$work/dirlink"
run "$work/dirlink" && fail "accepted a symlinked destination directory"
run "$work/missing" && fail "accepted a missing destination directory"
YUNZII_UDEV_TEST_DIR="$work/ok" sh "$here/install-udev-rule.sh" extra >/dev/null 2>&1 && fail "accepted an argument"
sh "$here/install-udev-rule.sh" >/dev/null 2>&1 && fail "ran without root and without the test override"

echo "install-udev-rule: all checks passed"
