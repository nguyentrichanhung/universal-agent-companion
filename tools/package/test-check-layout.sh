#!/bin/sh
# Check the extracted .deb layout without launching the desktop app.
set -eu
root=$(CDPATH= cd -- "$(dirname -- "$0")/../.." && pwd)
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
mkdir -p "$tmp/usr/bin" "$tmp/usr/share/u2ac" "$tmp/usr/lib/U2AC/resources"
for name in u2ac-companion u2ac-setup u2ac-hook; do
  touch "$tmp/usr/bin/$name"
  chmod +x "$tmp/usr/bin/$name"
done
cp "${1:-$root/target/debug/u2ac-pack}" "$tmp/usr/bin/u2ac-pack"
cp -R "$root/integrations/plugin" "$tmp/usr/share/u2ac/plugin"
rose="$tmp/usr/lib/U2AC/resources/rose-chibi"
cp -R "$root/characters/rose-chibi" "$rose"
check() { "$root/tools/package/check-layout.sh" deb "$tmp"; }
check
failed=0
reject() {
  if check; then
    echo "Expected layout check to reject: $1" >&2
    failed=1
  fi
}
mv "$rose/LICENSE" "$tmp/LICENSE"
reject 'missing Rose LICENSE'
printf 'wrong licence\n' > "$rose/LICENSE"
reject 'different Rose LICENSE'
mv "$tmp/LICENSE" "$rose/LICENSE"
set -- "$rose"/assets/generated/*.webp
mv "$1" "$tmp/pose.webp"
reject 'missing manifest asset'
mv "$tmp/pose.webp" "$1"
rm "$rose/assets/rig/eyes-closed.webp"
reject 'missing Rose rig variant'
test "$failed" -eq 0
echo 'Package layout accepts complete Rose and rejects all four damaged layouts.'
