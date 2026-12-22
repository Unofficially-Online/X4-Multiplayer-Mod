#!/bin/sh
# Remove X4 Online for Native Linux: removes exactly what install-native.sh recorded in <data>/installed.txt,
# then X4 Online's own install directory. X4's own profiles in ~/.config/EgoSoft/X4 are never touched.
#
#   uninstall-native.sh [--data DIR] [--purge]
set -eu

here=$(CDPATH='' cd -- "$(dirname -- "$0")" && pwd)
data=''
purge=0

say() { printf '%s\n' "$*"; }
fail() { code=$1; shift; printf 'X4 Online (native Linux): %s\n' "$*" >&2; exit "$code"; }

while [ $# -gt 0 ]; do
  case $1 in
    --data) [ $# -ge 2 ] || fail 64 '--data needs a folder'; data=$2; shift ;;
    --data=*) data=${1#--data=} ;;
    --purge) purge=1 ;;
    -h|--help) sed -n '2,5p' "$here/uninstall-native.sh" | sed 's/^# \{0,1\}//'; exit 0 ;;
    *) fail 64 "unknown option: $1" ;;
  esac
  shift
done
if [ -z "$data" ]; then
  if [ -f "$here/installed.txt" ]; then data=$here; else data=${XDG_DATA_HOME:-$HOME/.local/share}/x4-online-native; fi
fi
[ -f "$data/installed.txt" ] || fail 1 "no X4 Online (native Linux) installation in $data (no installed.txt)."
data=$(CDPATH='' cd -- "$data" && pwd)

while IFS= read -r line; do
  kind=${line%% *}
  path=${line#* }
  case $kind in
    link)
      if [ -L "$path" ] && [ "$(readlink "$path")" = "$data/x4-online-native" ]; then rm -f "$path"; say "removed $path"; fi ;;
    desktop)
      if [ -f "$path" ] && grep -qxF "X-X4Online-Native-Data=$data" "$path"; then rm -f "$path"; say "removed $path"; fi ;;
  esac
done < "$data/installed.txt"

for entry in "$data"/*; do
  if [ -d "$entry" ] && [ ! -L "$entry" ] && [ -f "$entry/kit/release.json" ]; then
    rm -rf "$entry"
  fi
done
rm -rf "$data/lanes" "$data/.installing-"*
rm -f "$data/current" "$data/x4-online-native" "$data/installed.txt" "$data/uninstall-native.sh"
if [ "$purge" -eq 1 ]; then
  rm -rf "$data"
  say 'X4 Online (native Linux) is removed (with its logs).'
else
  rmdir "$data" 2>/dev/null || say "X4 Online (native Linux) is removed; its logs stay in $data."
  [ -d "$data" ] || say 'X4 Online (native Linux) is removed.'
fi
