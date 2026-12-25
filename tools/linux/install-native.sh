#!/bin/sh
# X4 Online for Native Linux (ELF64 X4 + libx4lan_gate_64.so + LD_PRELOAD portable math).
# Installs for this user only: no root, no system packages, nothing downloaded.
#
#   ./install-native.sh [--data DIR] [--game-dir DIR] [--skip-game-check]
#
#   --data DIR         install into DIR instead of ~/.local/share/x4-online-native
#   --game-dir DIR     path to the native Linux X4 Foundations folder (holding ELF64 `X4`)
#   --skip-game-check  install without verifying a local X4 ELF64 binary (staging / CI)
#
# Exit status: 0 installed; 1 incomplete/invalid package; 2 no usable python3;
# 10 no native Linux X4 found; 11 unsupported X4 ELF64 Build ID; 12 Windows X4.exe found instead of native X4; 64 usage.
set -eu

here=$(CDPATH='' cd -- "$(dirname -- "$0")" && pwd)
kit="$here/kit"
data=''
game_dir=''
skip_game_check=0

# Supported native Linux X4 ELF64 GNU Build IDs (src/native/engine/x4/build_table_linux.h).
#   77cf7ac0ff32d88ffd3db7eb6ea2e025aecb711d  X4 9.00 (611726, Steam 23660954)
#   74509410c996918796e0c57d629a517553f09c3e  X4 9.00 hotfix 634655 (Steam 27093066)
SUPPORTED_BUILD_IDS='77cf7ac0ff32d88ffd3db7eb6ea2e025aecb711d 74509410c996918796e0c57d629a517553f09c3e'

say() { printf '%s\n' "$*"; }
fail() { code=$1; shift; printf 'X4 Online (native Linux): %s\n' "$*" >&2; exit "$code"; }
usage() { sed -n '5,10p' "$here/install-native.sh" | sed 's/^# \{0,1\}//'; }

while [ $# -gt 0 ]; do
  case $1 in
    --data) [ $# -ge 2 ] || fail 64 '--data needs a folder'; data=$2; shift ;;
    --data=*) data=${1#--data=} ;;
    --game-dir) [ $# -ge 2 ] || fail 64 '--game-dir needs a folder'; game_dir=$2; shift ;;
    --game-dir=*) game_dir=${1#--game-dir=} ;;
    --skip-game-check) skip_game_check=1 ;;
    -h|--help) usage; exit 0 ;;
    *) usage >&2; fail 64 "unknown option: $1" ;;
  esac
  shift
done

[ "$(id -u)" -ne 0 ] || fail 1 'do not run this as root or with sudo: X4 Online installs for your own user only.'
if [ ! -f "$kit/release.json" ] || [ ! -f "$kit/kit-manifest.json" ] || [ ! -f "$here/VERSION" ] || [ ! -f "$here/x4-online-native" ]; then
  fail 1 'this package is incomplete: download it again and unpack the whole file.'
fi
if [ ! -f "$kit/native/libx4lan_gate_64.so" ] || [ ! -f "$kit/native/libx4mp_portable_math.so" ]; then
  fail 1 'this package is missing required native Linux .so libraries.'
fi
read -r version < "$here/VERSION"

PYTHON=${X4ONLINE_PYTHON:-python3}
command -v "$PYTHON" >/dev/null 2>&1 ||
  fail 2 'python3 was not found. Install Python 3.10+ with your system package manager, then run this again.'
"$PYTHON" -c 'import sys; sys.exit(0 if sys.version_info >= (3, 10) else 1)' ||
  fail 2 "X4 Online needs Python 3.10 or newer; this PC has $("$PYTHON" -V 2>&1)."

say "X4 Online $version for Native Linux (ELF64)"

if [ "$skip_game_check" -eq 0 ]; then
  say 'Checking native Linux X4 ELF64 binary and GNU Build ID:'
  status=0
  "$PYTHON" - "$game_dir" "$SUPPORTED_BUILD_IDS" <<'PY' || status=$?
import os, struct, sys
from pathlib import Path

game_dir = sys.argv[1]
supported = set(sys.argv[2].split())

def read_build_id(path):
    data = path.read_bytes()
    if len(data) < 64 or data[:7] != b'\x7fELF\x02\x01\x01':
        return None, 'not-elf64'
    e_type, e_machine = struct.unpack_from('<HH', data, 16)
    if e_machine != 62:
        return None, f'wrong-machine-{e_machine}'
    phoff, = struct.unpack_from('<Q', data, 32)
    phentsize, phnum = struct.unpack_from('<HH', data, 54)
    for i in range(phnum):
        off = phoff + i * phentsize
        if off + 56 > len(data):
            break
        p_type, _p_flags, p_offset, _vaddr, _paddr, p_filesz, _memsz, _align = struct.unpack_from('<IIQQQQQQ', data, off)
        if p_type != 4:  # PT_NOTE
            continue
        note = data[p_offset:p_offset + p_filesz]
        pos = 0
        while pos + 12 <= len(note):
            namesz, descsz, ntype = struct.unpack_from('<III', note, pos)
            pos += 12
            name = note[pos:pos + namesz]
            pos += (namesz + 3) & ~3
            desc = note[pos:pos + descsz]
            pos += (descsz + 3) & ~3
            if name == b'GNU\x00' and ntype == 3:  # NT_GNU_BUILD_ID
                return desc.hex(), 'ok'
    return None, 'no-build-id'

candidates = []
if game_dir:
    candidates.append(Path(game_dir))
else:
    home = Path.home()
    for base in (
        home / '.local/share/Steam/steamapps/common/X4 Foundations',
        home / '.steam/steam/steamapps/common/X4 Foundations',
        home / '.steam/debian-installation/steamapps/common/X4 Foundations',
        home / '.var/app/com.valvesoftware.Steam/.local/share/Steam/steamapps/common/X4 Foundations',
        home / 'snap/steam/common/.local/share/Steam/steamapps/common/X4 Foundations',
    ):
        if base.is_dir():
            candidates.append(base)

found_dir = None
found_win = None
for d in candidates:
    if (d / 'X4').is_file():
        found_dir = d
        break
    if (d / 'X4.exe').is_file():
        found_win = d

if found_dir is None:
    if found_win is not None:
        print(f'X4 Online (native Linux): found Windows X4.exe in {found_win}, not native Linux X4. '
              'Use the linux-proton installer or disable Steam Play compatibility for X4.', file=sys.stderr)
        sys.exit(12)
    print('X4 Online (native Linux): native Linux X4 executable not found. Pass --game-dir DIR pointing to X4 Foundations.',
          file=sys.stderr)
    sys.exit(10)

bid, state = read_build_id(found_dir / 'X4')
if state != 'ok' or not bid:
    print(f'X4 Online (native Linux): {found_dir / "X4"} is not a valid x86-64 ELF64 binary ({state}).', file=sys.stderr)
    sys.exit(11)
if bid not in supported:
    print(f'X4 Online (native Linux): unsupported X4 ELF64 Build ID {bid} (supported: {", ".join(sorted(supported))}).',
          file=sys.stderr)
    sys.exit(11)
print(f'  found native Linux X4: {found_dir / "X4"} (Build ID {bid})')
PY
  [ "$status" -eq 0 ] || exit "$status"
fi

say 'Checking package files against kit-manifest.json:'
"$PYTHON" - "$kit" <<'PY' || fail 1 'the files of this package do not match kit-manifest.json: download it again.'
import hashlib, json, sys
from pathlib import Path

kit = Path(sys.argv[1])
manifest = json.loads((kit / 'kit-manifest.json').read_text(encoding='utf-8'))
want = manifest.get('files', {})
problems = []
for rel, expected in sorted(want.items()):
    p = kit / rel
    if not p.is_file():
        problems.append(f'missing {rel}')
        continue
    actual = hashlib.sha256(p.read_bytes()).hexdigest()
    if actual != expected:
        problems.append(f'changed {rel}')
if problems:
    print('Manifest mismatch: ' + '; '.join(problems[:10]), file=sys.stderr)
    sys.exit(1)
print(f'  manifest OK ({len(want)} files verified)')
PY

if [ -z "$data" ]; then
  data=${XDG_DATA_HOME:-$HOME/.local/share}/x4-online-native
fi
mkdir -p "$data"
data=$(CDPATH='' cd -- "$data" && pwd)

tmp="$data/.installing-$$"
trap 'rm -rf "$tmp"' EXIT
rm -rf "$tmp"
mkdir "$tmp"
cp -R "$kit" "$tmp/kit"
if [ -d "$data/current/kit/repo/.local" ] && [ ! -e "$tmp/kit/repo/.local" ]; then
  mv "$data/current/kit/repo/.local" "$tmp/kit/repo/.local"
fi
for script in x4-online-native uninstall-native.sh; do
  cp "$here/$script" "$data/$script.new"
  chmod 755 "$data/$script.new"
  mv -f "$data/$script.new" "$data/$script"
done
for old in "$data"/*; do
  [ -d "$old" ] && [ ! -L "$old" ] && [ -f "$old/kit/release.json" ] && [ "$old" != "$data/$version" ] && rm -rf "$old"
done
rm -rf "${data:?}/$version"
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

bin=${XDG_BIN_HOME:-$HOME/.local/bin}
apps=${XDG_DATA_HOME:-$HOME/.local/share}/applications
mkdir -p "$bin" "$apps"
ln -sfn "$data/x4-online-native" "$bin/x4-online-native"
exec_path=$(printf '%s' "$data/x4-online-native" | sed 's/[\\"`$]/\\&/g')
desktop="$apps/x4-online-native.desktop"
cat > "$desktop.new" <<EOF
[Desktop Entry]
Type=Application
Name=X4 Online (Native Linux)
Comment=Native Linux ELF64 multiplayer for X4: Foundations (an unofficial fan project)
Exec="$exec_path"
Icon=applications-games
Terminal=false
Categories=Game;
X-X4Online-Native-Data=$data
EOF
mv -f "$desktop.new" "$desktop"
if command -v update-desktop-database >/dev/null 2>&1; then
  update-desktop-database "$apps" >/dev/null 2>&1 || true
fi

{
  say "link $bin/x4-online-native"
  say "desktop $desktop"
} > "$data/installed.txt.new"
mv -f "$data/installed.txt.new" "$data/installed.txt"

say ''
say "X4 Online $version (native Linux) is installed in $data."
say "Command: $bin/x4-online-native"
say "Remove it: $data/uninstall-native.sh"
