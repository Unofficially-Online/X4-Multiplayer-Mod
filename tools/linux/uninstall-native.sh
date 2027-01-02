#!/bin/sh
# Remove Silver's Multiplayer Mod for Native Linux: removes exactly what install-native.sh recorded in <data>/installed.txt,
# then the mod's own install directory. X4's own profiles in ~/.config/EgoSoft/X4 are never touched.
#
#   uninstall-native.sh [--data DIR] [--purge]
#
# Multiplayer saves and settings (kit/repo/.local) are moved to <data>/kept-saves/<version> and restored automatically
# if you reinstall, and the logs folder stays. Pass --purge to also remove kept saves, settings, and logs.
set -eu

MOD_NAME="Silver's Multiplayer Mod (native Linux)"   # what the player reads; folders, commands and files keep the old name
here=$(CDPATH='' cd -- "$(dirname -- "$0")" && pwd)
data=''
purge=0

say() { printf '%s\n' "$*"; }
fail() { code=$1; shift; printf '%s: %s\n' "$MOD_NAME" "$*" >&2; exit "$code"; }

while [ $# -gt 0 ]; do
  case $1 in
    --data) [ $# -ge 2 ] || fail 64 '--data needs a folder'; data=$2; shift ;;
    --data=*) data=${1#--data=} ;;
    --purge) purge=1 ;;
    -h|--help) sed -n '2,8p' "$here/uninstall-native.sh" | sed 's/^# \{0,1\}//'; exit 0 ;;
    *) fail 64 "unknown option: $1" ;;
  esac
  shift
done
if [ -z "$data" ]; then
  if [ -f "$here/installed.txt" ]; then data=$here; else data=${XDG_DATA_HOME:-$HOME/.local/share}/x4-online-native; fi
fi
[ -f "$data/installed.txt" ] || fail 1 "the mod is not installed in $data (no installed.txt)."
data=$(CDPATH='' cd -- "$data" && pwd)

# Unless --purge, move multiplayer saves and settings (kit/repo/.local) out of every version folder BEFORE
# deleting anything. If preserving fails, abort immediately so nothing is deleted.
kept_root="$data/kept-saves"
kept_any=0
if [ "$purge" -eq 0 ]; then
  for entry in "$data"/*; do
    [ -d "$entry" ] && [ ! -L "$entry" ] && [ -f "$entry/kit/release.json" ] || continue
    local_dir="$entry/kit/repo/.local"
    [ -d "$local_dir" ] || continue
    if ! mkdir -p "$kept_root"; then
      fail 1 "could not create $kept_root to preserve multiplayer saves and settings; uninstall aborted and nothing was deleted."
    fi
    if [ ! -d "$kept_root" ] || [ -L "$kept_root" ]; then
      fail 1 "$kept_root is not a directory; cannot preserve multiplayer saves and settings; uninstall aborted and nothing was deleted."
    fi
    ver=$(basename -- "$entry")
    dest="$kept_root/$ver"
    if [ -e "$dest" ] || [ -L "$dest" ]; then
      stamp=$(date +%Y%m%d-%H%M%S)
      dest="$kept_root/$ver-$stamp"
      n=1
      while [ -e "$dest" ] || [ -L "$dest" ]; do
        dest="$kept_root/$ver-$stamp-$n"
        n=$((n + 1))
      done
    fi
    if ! mv -- "$local_dir" "$dest"; then
      fail 1 "could not move multiplayer saves and settings from $local_dir to $dest; uninstall aborted and nothing was deleted."
    fi
    touch "$dest" 2>/dev/null || true
    kept_any=1
    say "Multiplayer saves and settings kept in: $dest"
  done
fi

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
  say "Removing $data (--purge removes kept multiplayer saves, settings, and logs, including $kept_root)."
  chmod -R u+w "$data" 2>/dev/null || true
  rm -rf "$data"
  say "$MOD_NAME is removed (with kept saves, settings, and logs)."
else
  rmdir "$data" 2>/dev/null || true
  if [ -d "$data" ]; then
    if [ "$kept_any" -eq 1 ] || [ -d "$kept_root" ]; then
      say "$MOD_NAME is removed. Multiplayer saves and settings stay in $kept_root (reinstalling restores them automatically; pass --purge to remove everything)."
    else
      say "$MOD_NAME is removed; its logs stay in $data."
    fi
  else
    say "$MOD_NAME is removed."
  fi
fi
