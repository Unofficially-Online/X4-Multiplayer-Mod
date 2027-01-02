#!/bin/sh
# Silver's Multiplayer Mod for Linux players who run the Windows X4: Foundations through Proton: X4 from Steam, or X4 from
# GOG with Heroic or Lutris (docs/LINUX-PROTON.md, README-LINUX.txt).
# Installs for this user only: no root, no system packages, nothing downloaded.
#
#   ./install.sh [--x4 DIR] [--steam-entry] [--data DIR] [--no-install-deps]
#
#   --x4 DIR          play the X4 in this folder (the one that holds X4.exe). Only needed when X4 is neither in Steam nor in
#                     Heroic or Lutris, or to choose between two; `x4-online folder DIR` changes it later.
#   --steam-entry     also add the mod to the Steam library (Steam must be closed). Needed for the Flatpak and snap
#                     Steam and for the Steam Deck's Game Mode: Steam then starts the mod inside its own sandbox.
#   --data DIR        install into DIR instead of ~/.local/share/x4-online (or the Flatpak / snap Steam's own folder)
#   --no-install-deps skip automatic installation of missing system helpers (python3, numactl on asymmetric NUMA CPUs)
#
# Exit status: 0 installed; 1 a problem with this package; 2 no usable python3; 10..16 what the mod needs from Steam, Heroic
# or Lutris and X4 (linuxplat.CODES: 12 = the Linux X4 is installed, not the Windows one); 5 Steam must be closed; 64 usage.
set -eu

MOD_NAME="Silver's Multiplayer Mod"   # what the player reads; folders, commands and files keep the old name (x4-online)
here=$(CDPATH='' cd -- "$(dirname -- "$0")" && pwd)
kit="$here/kit"
steam_entry=0
install_deps=1
[ "${X4ONLINE_NO_INSTALL_DEPS:-0}" = "1" ] && install_deps=0
data=''
x4=''

say() { printf '%s\n' "$*"; }
fail() { code=$1; shift; printf '%s: %s\n' "$MOD_NAME" "$*" >&2; exit "$code"; }
usage() { sed -n '6,14p' "$here/install.sh" | sed 's/^# \{0,1\}//'; }

pkg_install_cmd() {
  pkg=$1
  if command -v apt-get >/dev/null 2>&1; then
    printf 'apt-get update && apt-get install -y %s' "$pkg"
  elif command -v dnf >/dev/null 2>&1; then
    printf 'dnf install -y %s' "$pkg"
  elif command -v pacman >/dev/null 2>&1; then
    pac_pkg=$pkg
    [ "$pkg" = python3 ] && pac_pkg=python
    printf 'pacman -S --needed --noconfirm %s' "$pac_pkg"
  elif command -v zypper >/dev/null 2>&1; then
    printf 'zypper --non-interactive install -y %s' "$pkg"
  elif command -v apk >/dev/null 2>&1; then
    printf 'apk add %s' "$pkg"
  else
    printf ''
  fi
}

maybe_install_pkg() {
  pkg=$1
  reason=$2
  raw=$(pkg_install_cmd "$pkg")
  if [ -z "$raw" ]; then
    say "Note: $reason (install '$pkg' with your distro's package manager)."
    return 1
  fi
  if [ "$install_deps" -eq 0 ]; then
    say "Note: $reason — run: sudo $raw"
    return 1
  fi
  if [ -t 0 ] && command -v sudo >/dev/null 2>&1; then
    say "Installing $pkg ($reason)..."
    sudo sh -c "$raw" && return 0 || return 1
  fi
  if [ -n "${DISPLAY:-}${WAYLAND_DISPLAY:-}" ] && command -v pkexec >/dev/null 2>&1; then
    say "Installing $pkg ($reason)..."
    pkexec sh -c "$raw" && return 0 || return 1
  fi
  if command -v sudo >/dev/null 2>&1 && sudo -n true 2>/dev/null; then
    say "Installing $pkg ($reason)..."
    sudo -n sh -c "$raw" && return 0 || return 1
  fi
  say "Tip: $reason — run: sudo $raw"
  return 1
}

while [ $# -gt 0 ]; do
  case $1 in
    --steam-entry) steam_entry=1 ;;
    --install-deps) install_deps=1 ;;
    --no-install-deps) install_deps=0 ;;
    --data) [ $# -ge 2 ] || fail 64 '--data needs a folder'; data=$2; shift ;;
    --data=*) data=${1#--data=} ;;
    --x4) [ $# -ge 2 ] || fail 64 '--x4 needs a folder'; x4=$2; shift ;;
    --x4=*) x4=${1#--x4=} ;;
    -h|--help) usage; exit 0 ;;
    *) usage >&2; fail 64 "unknown option: $1" ;;
  esac
  shift
done

[ "$(id -u)" -ne 0 ] || fail 1 'do not run this as root or with sudo: the mod installs for your own user only.'
if [ ! -f "$kit/release.json" ] || [ ! -f "$here/VERSION" ] || [ ! -f "$here/x4-online" ]; then
  fail 1 'this package is incomplete: download it again and unpack the whole file.'
fi
read -r version < "$here/VERSION"

PYTHON=${X4ONLINE_PYTHON:-python3}
if ! command -v "$PYTHON" >/dev/null 2>&1; then
  if [ "$PYTHON" = python3 ]; then
    maybe_install_pkg python3 "$MOD_NAME needs Python 3.10 or newer" || true
  fi
fi
command -v "$PYTHON" >/dev/null 2>&1 ||
  fail 2 "python3 was not found. Install it with your system's package manager (for example: sudo apt install python3, sudo dnf install python3, sudo pacman -S python), then run this again."
"$PYTHON" -c 'import sys; sys.exit(0 if sys.version_info >= (3, 10) else 1)' ||
  fail 2 "the mod needs Python 3.10 or newer; this PC has $("$PYTHON" -V 2>&1)."

if [ -n "$x4" ]; then   # the folder of X4.exe, by its full name
  [ -f "$x4" ] && x4=$(dirname -- "$x4")
  [ -d "$x4" ] || fail 64 "there is no folder $x4 (--x4 names the folder that holds X4.exe)."
  x4=$(CDPATH='' cd -- "$x4" && pwd)
  X4ONLINE_GAME=$x4
  export X4ONLINE_GAME
fi

py() {
  PYTHONPATH="$kit/repo/src" PYTHONDONTWRITEBYTECODE=1 X4ONLINE_PLATFORM='' X4ONLINE_HOME="${data:-${X4ONLINE_HOME:-}}" "$PYTHON" "$@"
}

say "$MOD_NAME $version for Linux (Proton)"
say 'Looking for X4 (the Windows version, from Steam or from GOG), its Proton and its prefix:'
status=0
py -m lockstep.launcher.linuxplat check || status=$?
[ "$status" -eq 0 ] || exit "$status"

numa_nodes=$(py -c 'from lockstep.launcher import linuxplat as m; print(",".join(map(str, m.dram_local_numa_nodes()[0])))' 2>/dev/null || true)
if [ -n "$numa_nodes" ] && ! command -v numactl >/dev/null 2>&1; then
  maybe_install_pkg numactl "Asymmetric NUMA CPU detected (DRAM-local nodes $numa_nodes): numactl pins X4 CPUs + memory for ~2x faster multiplayer" || true
fi

say 'Checking the files of this package against its manifest:'
py "$kit/repo/tools/make_release_kit.py" --verify "$kit" || fail 1 'the files of this package are not complete or not the released ones: download it again.'

custom_data=0
if [ -n "$data" ]; then
  custom_data=1
else
  data=$(py -c 'from lockstep.launcher import linuxplat as m; print(m.data_home(m.discover()))')
fi
flavour=$(py -c 'from lockstep.launcher import linuxplat as m; print(m.discover().flavour)')
program=$(py -c 'from lockstep.launcher import linuxplat as m; print(m.discover().program)')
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
# so launching the mod can never accidentally pick up an older version.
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

# Fresh install after a previous uninstall: when no active kit/repo/.local was migrated above,
# restore the newest kept saves/settings folder from <data>/kept-saves/.
kept_root="$data/kept-saves"
if [ ! -e "$data/$version/kit/repo/.local" ] && [ -d "$kept_root" ]; then
  kept_pick=$("$PYTHON" - "$kept_root" <<'PY'
import os, sys
root = sys.argv[1]
dirs = []
try:
    with os.scandir(root) as it:
        for entry in it:
            if entry.is_dir(follow_symlinks=False):
                try:
                    mtime = entry.stat(follow_symlinks=False).st_mtime_ns
                except OSError:
                    mtime = 0
                dirs.append((mtime, entry.name))
except OSError:
    sys.exit(0)
if dirs:
    dirs.sort(reverse=True)
    sys.stdout.write(dirs[0][1])
PY
)
  kept_pick=$(printf '%s' "$kept_pick" | tr -d '\r')
  if [ -n "$kept_pick" ] && [ -d "$kept_root/$kept_pick" ]; then
    kept_src="$kept_root/$kept_pick"
    if mv -- "$kept_src" "$data/$version/kit/repo/.local"; then
      say "Restored multiplayer saves and settings from: $kept_src"
      rmdir "$kept_root" 2>/dev/null || true
      if [ -d "$kept_root" ]; then
        remaining=$("$PYTHON" - "$kept_root" <<'PY'
import os, sys
try:
    names = sorted(e.name for e in os.scandir(sys.argv[1]) if e.is_dir(follow_symlinks=False))
except OSError:
    names = []
sys.stdout.write(', '.join(names))
PY
)
        remaining=$(printf '%s' "$remaining" | tr -d '\r')
        if [ -n "$remaining" ]; then
          say "Older kept saves remain in $kept_root: $remaining"
        fi
      fi
    else
      say "Warning: could not restore multiplayer saves and settings from $kept_src (they remain safely in $kept_src)."
    fi
  fi
fi

# the command and the menu entry
bin=${XDG_BIN_HOME:-$HOME/.local/bin}
apps=${XDG_DATA_HOME:-$HOME/.local/share}/applications
mkdir -p "$bin" "$apps"
ln -sfn "$data/x4-online" "$bin/x4-online"
exec_path=$(printf '%s' "$data/x4-online" | sed 's/[\\"`$]/\\&/g')
desktop="$apps/x4-online.desktop"
icon=applications-games
if [ -f "$here/x4-online.png" ] && cp "$here/x4-online.png" "$data/x4-online.png"; then icon="$data/x4-online.png"; fi
cat > "$desktop.new" <<EOF
[Desktop Entry]
Type=Application
Name=$MOD_NAME
Comment=Multiplayer for X4: Foundations through Proton (an unofficial fan project)
Exec="$exec_path"
Icon=$icon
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

# An entry in the Steam library stays in the record, so that uninstall.sh takes it out again; one with the name the mod had
# before gets the one of today (linuxplat.steam_entry; never two, and none for a player who took it out). Steam's own file
# is asked at every update: under the old name this script forgot the entry at each one without --steam-entry.
old_entry=''
[ -f "$data/installed.txt" ] && old_entry=$(sed -n 's/^steam-entry //p' "$data/installed.txt" | head -n 1)
if [ "$steam_entry" -eq 1 ]; then
  if py -m lockstep.launcher.linuxplat steam-entry add "$data/x4-online"; then
    say "steam-entry $data/x4-online" >> "$data/installed.txt.new"
  else
    say 'The Steam library entry was not added (see above); the mod is installed without it.'
  fi
elif py -m lockstep.launcher.linuxplat steam-entry update "${old_entry:-$data/x4-online}" || [ -n "$old_entry" ]; then
  say "steam-entry ${old_entry:-$data/x4-online}" >> "$data/installed.txt.new"
fi
mv -f "$data/installed.txt.new" "$data/installed.txt"

say ''
say "$MOD_NAME $version is installed in $data."
if [ -n "$x4" ]; then
  "$data/x4-online" folder "$x4" || say "The folder was not kept (see above): x4-online folder /path/to/X4 sets it."
fi
if [ "$program" = Steam ]; then
  say "Start it: \"$MOD_NAME\" in your applications menu, or the command x4-online (Steam must be running)."
else
  say "Start it: \"$MOD_NAME\" in your applications menu, or the command x4-online."
fi
case ":$PATH:" in
  *":$bin:"*) ;;
  *) say "($bin is not in your PATH: the command is $bin/x4-online.)" ;;
esac
if [ "$flavour" != native ] && ! grep -q '^steam-entry ' "$data/installed.txt"; then
  say "Your Steam is the $flavour package: the mod has to run inside its sandbox. Close Steam and run"
  say "  ./install.sh --steam-entry"
  say "or, when you have the .run file,"
  say "  sh X4-Online-$version-linux-proton.run --steam-entry"
  say "then start $MOD_NAME from your Steam library."
fi
say "Remove it: $data/uninstall.sh"
