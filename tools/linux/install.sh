#!/bin/sh
# X4 Online for Linux players who run X4: Foundations through Steam's Proton (docs/LINUX-PROTON.md, README-LINUX.txt).
# Installs for this user only: no root, no system packages, nothing downloaded.
#
#   ./install.sh [--steam-entry] [--data DIR]
#
#   --steam-entry  also add "X4 Online" to the Steam library (Steam must be closed). Needed for the Flatpak and snap
#                  Steam and for the Steam Deck's Game Mode: Steam then starts X4 Online inside its own sandbox.
#   --data DIR     install into DIR instead of ~/.local/share/x4-online (or the Flatpak / snap Steam's own folder)
#
# Exit status: 0 installed; 1 a problem with this package; 2 no usable python3; 10..16 what X4 Online needs from Steam
# and X4 (linuxplat.CODES: 12 = Steam has the native Linux X4, not the Windows one); 5 Steam must be closed; 64 usage.
set -eu

here=$(CDPATH='' cd -- "$(dirname -- "$0")" && pwd)
kit="$here/kit"
steam_entry=0
data=''

say() { printf '%s\n' "$*"; }
fail() { code=$1; shift; printf 'X4 Online: %s\n' "$*" >&2; exit "$code"; }
usage() { sed -n '5,10p' "$here/install.sh" | sed 's/^# \{0,1\}//'; }

while [ $# -gt 0 ]; do
  case $1 in
    --steam-entry) steam_entry=1 ;;
    --data) [ $# -ge 2 ] || fail 64 '--data needs a folder'; data=$2; shift ;;
    --data=*) data=${1#--data=} ;;
    -h|--help) usage; exit 0 ;;
    *) usage >&2; fail 64 "unknown option: $1" ;;
  esac
  shift
done

[ "$(id -u)" -ne 0 ] || fail 1 'do not run this as root or with sudo: X4 Online installs for your own user only.'
if [ ! -f "$kit/release.json" ] || [ ! -f "$here/VERSION" ] || [ ! -f "$here/x4-online" ]; then
  fail 1 'this package is incomplete: download it again and unpack the whole file.'
fi
read -r version < "$here/VERSION"

PYTHON=${X4ONLINE_PYTHON:-python3}
command -v "$PYTHON" >/dev/null 2>&1 ||
  fail 2 "python3 was not found. Install it with your system's package manager (for example: sudo apt install python3, sudo dnf install python3, sudo pacman -S python), then run this again."
"$PYTHON" -c 'import sys; sys.exit(0 if sys.version_info >= (3, 10) else 1)' ||
  fail 2 "X4 Online needs Python 3.10 or newer; this PC has $("$PYTHON" -V 2>&1)."

py() { PYTHONPATH="$kit/repo/src" PYTHONDONTWRITEBYTECODE=1 X4ONLINE_PLATFORM='' "$PYTHON" "$@"; }

say "X4 Online $version for Linux (Proton)"
say 'Looking for Steam, X4 (the Windows version), its Proton and its prefix:'
status=0
py -m lockstep.launcher.linuxplat check || status=$?
[ "$status" -eq 0 ] || exit "$status"

say 'Checking the files of this package against its manifest:'
py "$kit/repo/tools/make_release_kit.py" --verify "$kit" || fail 1 'the files of this package are not complete or not the released ones: download it again.'

custom_data=0
if [ -n "$data" ]; then
  custom_data=1
else
  data=$(py -c 'from lockstep.launcher import linuxplat as m; print(m.data_home(m.discover()))')
fi
flavour=$(py -c 'from lockstep.launcher import linuxplat as m; print(m.discover().flavour)')
mkdir -p "$data"
data=$(CDPATH='' cd -- "$data" && pwd)

# a Steam entry is written only while Steam is closed: asked before anything is copied
if [ "$steam_entry" -eq 1 ] && py -c 'import sys; from lockstep.launcher import linuxplat as m; sys.exit(0 if m.steam_pids() else 1)'; then
  fail 5 'close Steam first (Steam, Exit) for --steam-entry, then run this again: Steam rewrites its library file while it runs.'
fi

# the new version beside the old one, then switched over; the run folders and settings the old one made while playing
# (kit/repo/.local) go with it, as the Windows installer keeps them
tmp="$data/.installing-$$"
trap 'rm -rf "$tmp"' EXIT
rm -rf "$tmp"
mkdir "$tmp"
cp -R "$kit" "$tmp/kit"
if [ -d "$data/current/kit/repo/.local" ] && [ ! -e "$tmp/kit/repo/.local" ]; then
  mv "$data/current/kit/repo/.local" "$tmp/kit/repo/.local"
fi
# If a previous release was installed under another standard data folder (e.g. native vs Flatpak/snap Steam),
# migrate its .local saves/settings (when we do not already have one) and clean up its stale release folders
# so launching X4 Online can never accidentally pick up an older version.
if [ "$custom_data" -eq 0 ]; then
  for alt in \
    "${XDG_DATA_HOME:-$HOME/.local/share}/x4-online" \
    "$HOME/.var/app/com.valvesoftware.Steam/.local/share/x4-online" \
    "$HOME/snap/steam/common/.local/share/x4-online"; do
    [ -d "$alt" ] || continue
    alt_real=$(CDPATH='' cd -- "$alt" && pwd)
    [ "$alt_real" != "$data" ] || continue
    if [ -d "$alt_real/current/kit/repo/.local" ] && [ ! -e "$tmp/kit/repo/.local" ]; then
      mv "$alt_real/current/kit/repo/.local" "$tmp/kit/repo/.local"
    fi
    for stale in "$alt_real"/*; do
      if [ -d "$stale" ] && [ ! -L "$stale" ] && { [ -f "$stale/kit/release.json" ] || [ -d "$stale/kit" ]; }; then
        chmod -R u+w "$stale" 2>/dev/null || true
        rm -rf "$stale"
      fi
    done
    rm -f "$alt_real/current"
    if [ -f "$alt_real/x4-online" ] || [ -L "$alt_real/x4-online" ]; then
      ln -sfn "$data/x4-online" "$alt_real/x4-online"
    fi
  done
fi
for script in x4-online uninstall.sh; do
  cp "$here/$script" "$data/$script.new"
  chmod 755 "$data/$script.new"
  mv -f "$data/$script.new" "$data/$script"
done
for old in "$data"/* "$data"/.installing-*; do
  [ -e "$old" ] || continue
  [ "$old" != "$tmp" ] || continue
  [ "$old" != "$data/$version" ] || continue
  if [ -d "$old" ] && [ ! -L "$old" ]; then
    case "$(basename -- "$old")" in
      .installing-*)
        chmod -R u+w "$old" 2>/dev/null || true
        rm -rf "$old"
        ;;
      *)
        if [ -f "$old/kit/release.json" ] || [ -d "$old/kit" ]; then
          chmod -R u+w "$old" 2>/dev/null || true
          rm -rf "$old"
        fi
        ;;
    esac
  fi
done
if [ -e "$data/$version" ]; then
  chmod -R u+w "$data/$version" 2>/dev/null || true
  rm -rf "${data:?}/$version"
fi
mv "$tmp" "$data/$version"
trap - EXIT
ln -sfn "$version" "$data/current"

# the command and the menu entry
bin=${XDG_BIN_HOME:-$HOME/.local/bin}
apps=${XDG_DATA_HOME:-$HOME/.local/share}/applications
mkdir -p "$bin" "$apps"
ln -sfn "$data/x4-online" "$bin/x4-online"
exec_path=$(printf '%s' "$data/x4-online" | sed 's/[\\"`$]/\\&/g')
desktop="$apps/x4-online.desktop"
cat > "$desktop.new" <<EOF
[Desktop Entry]
Type=Application
Name=X4 Online
Comment=Multiplayer for X4: Foundations through Steam's Proton (an unofficial fan project)
Exec="$exec_path"
Icon=applications-games
Terminal=false
Categories=Game;
X-X4Online-Data=$data
EOF
mv -f "$desktop.new" "$desktop"
if command -v update-desktop-database >/dev/null 2>&1; then
  update-desktop-database "$apps" >/dev/null 2>&1 || true
fi

{
  say "link $bin/x4-online"
  say "desktop $desktop"
} > "$data/installed.txt.new"

if [ "$steam_entry" -eq 1 ]; then
  if py -m lockstep.launcher.linuxplat steam-entry add "$data/x4-online"; then
    say "steam-entry $data/x4-online" >> "$data/installed.txt.new"
  else
    say 'The Steam library entry was not added (see above); X4 Online is installed without it.'
  fi
fi
mv -f "$data/installed.txt.new" "$data/installed.txt"

say ''
say "X4 Online $version is installed in $data."
say 'Start it: "X4 Online" in your applications menu, or the command x4-online (Steam must be running).'
case ":$PATH:" in
  *":$bin:"*) ;;
  *) say "($bin is not in your PATH: the command is $bin/x4-online.)" ;;
esac
if [ "$flavour" != native ] && [ "$steam_entry" -eq 0 ]; then
  say "Your Steam is the $flavour package: X4 Online has to run inside its sandbox. Close Steam and run"
  say "  ./install.sh --steam-entry"
  say 'then start X4 Online from your Steam library.'
fi
say "Remove it: $data/uninstall.sh"
