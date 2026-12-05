#!/bin/sh
set -eu

if [ "$#" -ne 2 ]; then
  echo 'Usage: check-layout.sh <mac|deb> <mounted-dmg-or-extracted-deb-root>' >&2
  exit 2
fi
root=$(CDPATH= cd -- "$(dirname -- "$0")/../.." && pwd)
case "$1" in
  mac) prefix=$2/U2AC.app/Contents; bin=$prefix/MacOS ;;
  deb) prefix=$2/usr; bin=$prefix/bin ;;
  *) echo "Unknown package type: $1" >&2; exit 2 ;;
esac

for name in u2ac-companion u2ac-setup u2ac-hook u2ac-pack; do
  if [ ! -f "$bin/$name" ] || [ ! -x "$bin/$name" ]; then
    echo "Missing or not executable: $bin/$name" >&2
    exit 1
  fi
done
diff -r "$root/integrations/plugin" "$prefix/share/u2ac/plugin"
