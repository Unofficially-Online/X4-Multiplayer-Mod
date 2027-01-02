#!/bin/sh
# Remove Silver's Multiplayer Mod for Linux (Proton): exactly what install.sh recorded in <data>/installed.txt (the command's
# link, the menu entry, the Steam library entry: that one also without a record), then the mod's own folder: its versions,
# the run script, the game views it made for X4 (lanes/: links only; the Steam copy of X4 is never touched).
#
#   uninstall.sh [--data DIR] [--purge]
#
# Multiplayer saves and settings (kit/repo/.local) are moved to <data>/kept-saves/<version> and restored automatically
# if you reinstall, and the logs folder stays. Pass --purge to also remove kept saves, settings, and logs.
# X4's own profiles in its Proton prefix (Documents/Egosoft/X4) are not touched: the mod's multiplayer profiles stay
# there, as on Windows.
set -eu

MOD_NAME="Silver's Multiplayer Mod"   # what the player reads; folders, commands and files keep the old name (x4-online)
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
    -h|--help) sed -n '2,11p' "$here/uninstall.sh" | sed 's/^# \{0,1\}//'; exit 0 ;;
    *) fail 64 "unknown option: $1" ;;
  esac
  shift
done
if [ -z "$data" ]; then
  if [ -f "$here/installed.txt" ]; then data=$here; else data=${XDG_DATA_HOME:-$HOME/.local/share}/x4-online; fi
fi
[ -f "$data/installed.txt" ] || fail 1 "the mod is not installed in $data (no installed.txt)."
data=$(CDPATH='' cd -- "$data" && pwd)

# never under a running game of the mod: its X4 runs from a view in lanes/
for cmdline in /proc/[0-9]*/cmdline; do
  if tr '\0' ' ' < "$cmdline" 2>/dev/null | grep -qF -- "$data/lanes/"; then
    fail 3 "the mod's X4 is running: quit it first, then run this again."
  fi
done

PYTHON=${X4ONLINE_PYTHON:-python3}
kit="$data/current/kit"
py() { PYTHONPATH="$kit/repo/src" PYTHONDONTWRITEBYTECODE=1 X4ONLINE_PLATFORM='' "$PYTHON" "$@"; }

# The entry in the Steam library: the one in the record, else the one Steam's own file has (an update to a version with the
# mod's old name forgot the record).
steam_program=$(sed -n 's/^steam-entry //p' "$data/installed.txt" | head -n 1)
if [ -z "$steam_program" ] && py -m lockstep.launcher.linuxplat steam-entry find "$data/x4-online" 2>/dev/null; then
  steam_program="$data/x4-online"
fi
if [ -n "$steam_program" ]; then
  # Check read-only that Steam is closed before moving saves or removing the Steam library entry.
  if py -c 'import sys; from lockstep.launcher import linuxplat as m; sys.exit(0 if m.steam_pids() else 1)'; then
    fail 5 "the entry in your Steam library could not be removed (Steam is running): close Steam, then run this again."
  fi
fi

# Unless --purge, move multiplayer saves and settings (kit/repo/.local) out of every version folder BEFORE
# removing the Steam library entry or deleting anything else. If preserving fails, abort immediately so nothing
# is deleted.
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

# Remove the Steam library entry only after saves are safely preserved; nothing else is removed until it is out.
if [ -n "$steam_program" ]; then
  py -m lockstep.launcher.linuxplat steam-entry remove "$steam_program" ||
    fail 5 "the entry in your Steam library could not be removed (see above): close Steam, then run this again."
fi

while IFS= read -r line; do
  kind=${line%% *}
  path=${line#* }
  case $kind in
    link)   # ours only: the link to this install's command
      if [ -L "$path" ] && [ "$(readlink "$path")" = "$data/x4-online" ]; then rm -f "$path"; say "removed $path"; fi ;;
    desktop)
      if [ -f "$path" ] && grep -qxF "X-X4Online-Data=$data" "$path"; then rm -f "$path"; say "removed $path"; fi ;;
  esac
done < "$data/installed.txt"

# the mod's folder: the versions, the views (rm never follows the links in them), the scripts, the record
for entry in "$data"/*; do
  if [ -d "$entry" ] && [ ! -L "$entry" ] && [ -f "$entry/kit/release.json" ]; then
    rm -rf "$entry"
  fi
done
rm -rf "$data/lanes" "$data/.installing-"*
rm -f "$data/current" "$data/x4-online" "$data/x4-online.png" "$data/installed.txt" "$data/uninstall.sh"
if [ "$purge" -eq 1 ]; then
  say "Removing $data (--purge removes kept multiplayer saves, settings, and logs, including $kept_root)."
  chmod -R u+w "$data" 2>/dev/null || true
  rm -rf "$data"
  say "$MOD_NAME is removed (with kept saves, settings, and logs)."
else
  rmdir "$data" 2>/dev/null || true
  if [ -d "$data/gog-prefix" ]; then
    say "The mod's own Wine prefix with its multiplayer profiles stays in $data/gog-prefix."
  fi
  if [ -d "$data" ]; then
    if [ "$kept_any" -eq 1 ] || [ -d "$kept_root" ]; then
      say "$MOD_NAME is removed. Multiplayer saves and settings stay in $kept_root (reinstalling restores them automatically; pass --purge to remove everything)."
    else
      say "$MOD_NAME is removed; its logs stay in $data (remove that folder when you no longer need them)."
    fi
  else
    say "$MOD_NAME is removed."
  fi
fi
