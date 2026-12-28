"""X4 Online on Linux: this launcher on the system's python3, X4.exe (Steam's Windows build) under Proton.

docs/LINUX-PROTON.md says it for players. The Linux package (tools/make_linux_package.py) holds the same release kit as
the Windows installer, byte for byte (the same gate DLL, the same release id), plus install.sh and the run script
`x4-online`, which sets X4ONLINE_PLATFORM=linux-proton and runs main() of this module (play).

Everything Linux-only lives in this module. install() (called by lockstep/launcher/__init__.py in every launcher
process when X4ONLINE_PLATFORM=linux-proton) replaces the few functions of the Windows launcher that ask Windows
(REPLACED below), so a release's Windows changes need no Linux twin; tests/test_linux_proton.py fails when one of those
functions is renamed or loses a parameter.

How X4 runs: from a lane view (symlinks to the Steam copy of X4, the overlay in its extensions folder), started through
Steam's own Proton in X4's own prefix, the way Steam starts it:

  <Steam Linux Runtime>/_v2-entry-point --verb=waitforexitandrun -- <Proton>/proton waitforexitandrun <view>/X4.exe ...

with STEAM_COMPAT_CLIENT_INSTALL_PATH (Steam), STEAM_COMPAT_DATA_PATH (<library>/steamapps/compatdata/392160) and
SteamAppId=392160. Steam must be running (Proton's lsteamclient talks to it). The Proton is the one Steam uses for X4:
its compat tool mapping (config/config.vdf), else the one that made X4's prefix (compatdata/392160/config_info), else the
newest installed. The runtime is the one the Proton's toolmanifest.vdf asks for.

What the launcher and the X4 it starts say to each other are files (the page's state files in the view, config.lua, the
-logfile rows in the profile folder) and sockets: all reach into Wine. The Steam-started X4's Multiplayer button talks to
the Windows helper through named pipes, which live inside Wine: that path is not offered on Linux (the player starts
"X4 Online", which opens X4 on its Multiplayer page). One X4 per Linux PC: X4's instance mutex is inside Wine too.

Where things are under Proton: X4's profiles <compatdata>/pfx/drive_c/users/steamuser/Documents/Egosoft/X4; this app's
files, lanes and logs <data>/x4-online (data: ~/.local/share, or the Flatpak / snap Steam's own .local/share)."""
import argparse
import dataclasses
import hashlib
import json
import os
import re
import select
import shutil
import tempfile
import signal
import struct
import subprocess
import sys
import threading
from pathlib import Path

APP_ID = '392160'
X4_FOLDER = 'X4 Foundations'
PLATFORM_ENV = 'X4ONLINE_PLATFORM'
PLATFORM = 'linux-proton'
NATIVE_PLATFORM = 'linux-native'
PLATFORMS = (PLATFORM, NATIVE_PLATFORM)
HOME_ENV = 'X4ONLINE_HOME'          # the install's data folder (~/.local/share/x4-online); the run script sets it
GAME_ENV = 'X4ONLINE_GAME'          # an X4 Foundations folder the player chose (overrides Steam library search)
NATIVE_GATE_ENV = 'X4ONLINE_NATIVE_GATE_SO'      # explicit path to ELF64 libx4lan_gate_64.so
PORTABLE_MATH_ENV = 'X4ONLINE_PORTABLE_MATH_SO'  # explicit path to ELF64 libx4mp_portable_math.so
VK_DISCARD_DIR_ENV = 'X4ONLINE_VK_DISCARD_DIR'   # explicit path to vklayer dir (libVkLayer_x4mp_discard.so + json)
HEADLESS_ENV = 'X4LS_HEADLESS'                   # '1': headless server mode (Xvfb + lavapipe + VK_LAYER_X4MP_discard)
PROTON_ENV = 'X4ONLINE_PROTON'      # a Proton folder the player chose (overrides the discovery)
PROTON_LOG_ENV = 'X4ONLINE_PROTON_LOG'   # 1: Proton's own log (PROTON_LOG) into <data>/logs
NUMA_PIN_ENV = 'X4LS_NUMA_PIN'      # '0' disables automatic DRAM-local NUMA pinning on asymmetric Threadripper CPUs
FLATPAK_ID = 'com.valvesoftware.Steam'
MIN_PYTHON = (3, 10)
NATIVE_GATE_SO = 'libx4lan_gate_64.so'
PORTABLE_MATH_SO = 'libx4mp_portable_math.so'
VK_DISCARD_LAYER = 'VK_LAYER_X4MP_discard'
VK_DISCARD_SO = 'libVkLayer_x4mp_discard.so'
VK_DISCARD_JSON = 'VkLayer_x4mp_discard.json'
LAVAPIPE_ICDS = (
    Path('/usr/share/vulkan/icd.d/lvp_icd.x86_64.json'),
    Path('/usr/share/vulkan/icd.d/lvp_icd.json'),
)
ELF64_LE_MAGIC = b'\x7fELF\x02\x01\x01'
ELF_ET_EXEC = 2
ELF_ET_DYN = 3
ELF_EM_X86_64 = 62

# Supported native Linux ELF64 X4 builds (mirrors src/native/engine/x4/build_table_linux.h).
NATIVE_LINUX_BUILDS = (
    {
        'name': '9.00',
        'number': 611726,
        'steam': 23660954,
        'size': 60459280,
        'sha256': '113f73d74570084f6ce18a659b365009eccf579fb66dbabb5dad2b1718045f20',
        'build_id': '77cf7ac0ff32d88ffd3db7eb6ea2e025aecb711d',
    },
    {
        'name': 'environment_zone',
        'number': 634655,
        'steam': 27093066,
        'size': 60459280,
        'sha256': 'f7e9f8f2035506d64fcefa535a72424a32cfeeb9078f529d7affe118c36e97df',
        'build_id': '74509410c996918796e0c57d629a517553f09c3e',
    },
)

NATIVE_PARITY_ENV = {
    'X4MP_PORTABLE_DECIMAL': '1',
    'X4MP_EXACT_RECIPROCAL': '1',
    'X4MP_SPLINE_MEAN': '1',
    'X4MP_CONTACT_BIAS': '1',
    'X4MP_SAMPLE_RECIP': '1',
}

WINE_PROTON_STRIP_ENV = (
    'WINEPREFIX', 'WINEDLLOVERRIDES', 'WINELOADER', 'WINESERVER', 'WINEESYNC', 'WINEFSYNC',
    'PROTON_LOG', 'PROTON_LOG_DIR', 'PROTON_USE_NTSYNC',
    'STEAM_COMPAT_DATA_PATH', 'STEAM_COMPAT_CLIENT_INSTALL_PATH', 'STEAM_COMPAT_INSTALL_PATH',
    'STEAM_COMPAT_TOOL_PATHS', 'STEAM_COMPAT_MOUNTS', 'STEAM_COMPAT_APP_ID', 'STEAM_COMPAT_SHADER_PATH',
)


def is_native_linux(environ=None):
    """True when X4ONLINE_PLATFORM=linux-native (native ELF64 X4 instead of Windows X4.exe under Proton)."""
    env = os.environ if environ is None else environ
    return str(env.get(PLATFORM_ENV, '')).strip().lower() == NATIVE_PLATFORM


def is_elf64_x86_64(path):
    """True when `path` is a readable 64-bit little-endian x86-64 ELF binary (ET_EXEC or ET_DYN)."""
    try:
        with open(path, 'rb') as f:
            hdr = f.read(64)
    except OSError:
        return False
    if len(hdr) < 64 or hdr[:7] != ELF64_LE_MAGIC:
        return False
    e_type, e_machine = struct.unpack_from('<HH', hdr, 16)
    return e_type in (ELF_ET_EXEC, ELF_ET_DYN) and e_machine == ELF_EM_X86_64


def read_elf64_build_id(path):
    """Return lowercase hex NT_GNU_BUILD_ID from an ELF64 PT_NOTE segment, or None."""
    try:
        with open(path, 'rb') as f:
            hdr = f.read(64)
            if len(hdr) < 64 or hdr[:7] != ELF64_LE_MAGIC:
                return None
            e_type, e_machine = struct.unpack_from('<HH', hdr, 16)
            if e_type not in (ELF_ET_EXEC, ELF_ET_DYN) or e_machine != ELF_EM_X86_64:
                return None
            phoff, = struct.unpack_from('<Q', hdr, 32)
            phentsize, phnum = struct.unpack_from('<HH', hdr, 54)
            if phentsize < 56 or phnum == 0 or phnum > 128:
                return None
            f.seek(phoff)
            phdrs = f.read(phentsize * phnum)
            for i in range(phnum):
                off = i * phentsize
                if off + 56 > len(phdrs):
                    break
                p_type, _flags, p_offset, _vaddr, _paddr, p_filesz, _memsz, _align = struct.unpack_from(
                    '<IIQQQQQQ', phdrs, off
                )
                if p_type != 4 or p_filesz == 0 or p_filesz > 0x10000:
                    continue
                f.seek(p_offset)
                note = f.read(p_filesz)
                pos = 0
                while pos + 12 <= len(note):
                    namesz, descsz, ntype = struct.unpack_from('<III', note, pos)
                    pos += 12
                    name = note[pos:pos + namesz]
                    pos += (namesz + 3) & ~3
                    desc = note[pos:pos + descsz]
                    pos += (descsz + 3) & ~3
                    if name == b'GNU\x00' and ntype == 3 and descsz > 0:
                        return desc.hex()
    except OSError:
        return None
    return None


def native_exe_build(exe):
    """The NATIVE_LINUX_BUILDS row for a native Linux ELF64 `X4` binary by ELF64 header, size, and SHA-256, or None."""
    exe = Path(exe)
    if not exe.is_file() or not is_elf64_x86_64(exe):
        return None
    size = exe.stat().st_size
    if size not in {b['size'] for b in NATIVE_LINUX_BUILDS}:
        return None
    digest = hashlib.sha256()
    with exe.open('rb') as f:
        for block in iter(lambda: f.read(1 << 20), b''):
            digest.update(block)
    sha = digest.hexdigest()
    return next((b for b in NATIVE_LINUX_BUILDS if b['size'] == size and b['sha256'] == sha), None)


def verify_native_exe(game_folder):
    """Verify native Linux ELF64 `X4` in `game_folder`; record in game.VERIFIED or raise SystemExit."""
    from . import game
    exe = Path(game_folder) / 'X4'
    if not exe.is_file():
        raise SystemExit(f'{exe} not found (expected native Linux ELF64 X4 executable)')
    if not is_elf64_x86_64(exe):
        raise SystemExit(f'{exe} is not a valid x86-64 ELF64 executable')
    build = native_exe_build(exe)
    why = game.refusal(exe, build)
    if why:
        raise SystemExit(f"{exe} is not the X4 build that is played (size {exe.stat().st_size}, Build ID "
                         f"{read_elf64_build_id(exe) or 'unknown'}): {why}")
    game.VERIFIED[str(Path(game_folder))] = build
    return build


def native_config_root(home=None, environ=None):
    """Parent directory of EgoSoft/X4 on native Linux ($XDG_CONFIG_HOME or ~/.config)."""
    env = os.environ if environ is None else environ
    xdg = str(env.get('XDG_CONFIG_HOME', '')).strip()
    if xdg:
        return Path(xdg)
    return Path(home or Path.home()) / '.config'


def native_profiles_root(home=None, environ=None):
    """Native Linux X4 user data / profiles directory (~/.config/EgoSoft/X4)."""
    return native_config_root(home=home, environ=environ) / 'EgoSoft/X4'

# Steam's runtimes by app id (a Proton's toolmanifest.vdf names one; its folder comes from that app's manifest, these
# are only the fallback names)
RUNTIME_FOLDERS = {'1628350': 'SteamLinuxRuntime_sniper', '1391110': 'SteamLinuxRuntime_soldier'}
# Steam's names of Valve's Protons (CompatToolMapping) and their folders
VALVE_PROTONS = {'proton_experimental': 'Proton - Experimental', 'proton_hotfix': 'Proton Hotfix'}

FORCE_PROTON_STEPS = (
    'X4 Online plays the Windows version of X4 through Proton, but this Steam has the native Linux version installed.',
    'In Steam: right-click X4: Foundations, Properties..., Compatibility, tick "Force the use of a specific Steam Play '
    'compatibility tool" and choose Proton 11.0 (or newer).',
    'Steam then downloads the Windows version of X4. Start X4 once from Steam (to the main menu, then quit), then run '
    'this installer again.')


class Problem(SystemExit):
    """Why X4 Online cannot run X4 here, in words for the player; code: what is missing (install.sh's exit status
    names it: CODES). Not .code: SystemExit keeps its message there."""

    def __init__(self, kind, lines):
        self.kind, self.lines = kind, tuple(lines)
        super().__init__('\n'.join(self.lines))


CODES = {'no-steam': 10, 'no-x4': 11, 'native-build': 12, 'no-prefix': 13, 'no-proton': 14, 'no-runtime': 15,
         'sandbox': 16, 'windows-build': 12, 'invalid-elf': 11}


# ---- Steam's folders and files ----

def flavour(root):
    """'flatpak', 'snap' or 'native': which Steam package a Steam folder belongs to."""
    text = str(root)
    if f'/.var/app/{FLATPAK_ID}/' in text:
        return 'flatpak'
    if '/snap/steam/' in text:
        return 'snap'
    return 'native'


def steam_candidates(home):
    """Every folder a Steam of this user may live in, most usual first (native, Debian's, Flatpak, snap)."""
    home = Path(home)
    return [home / '.steam/steam', home / '.steam/root', home / '.local/share/Steam', home / '.steam/debian-installation',
            home / f'.var/app/{FLATPAK_ID}/.local/share/Steam', home / f'.var/app/{FLATPAK_ID}/data/Steam',
            home / 'snap/steam/common/.local/share/Steam', home / 'snap/steam/common/.steam/steam']


def steam_roots(home=None):
    """The Steam folders that exist (each once, by its real path): those with a steamapps folder."""
    out, seen = [], set()
    for candidate in steam_candidates(home or Path.home()):
        try:
            real = candidate.resolve()
        except OSError:
            continue
        if (real / 'steamapps').is_dir() and real not in seen:
            seen.add(real)
            out.append(real)
    return out


def read_vdf(path):
    """A text KeyValues file as steamlib.read_text's [(key, value or [children])]; [] when missing or unreadable."""
    from . import steamlib
    try:
        return steamlib.read_text(Path(path).read_text(encoding='utf-8', errors='replace'))
    except (OSError, steamlib.VdfError):
        return []


def vdf_get(entries, *keys):
    """The value under keys (case-insensitive, as Steam reads them), or None."""
    for key in keys:
        if not isinstance(entries, list):
            return None
        entries = next((value for name, value in entries if name.lower() == key.lower()), None)
        if entries is None:
            return None
    return entries


def libraries(root):
    """A Steam's library folders: itself first, then libraryfolders.vdf's paths that exist (each once)."""
    root = Path(root)
    out = [root]
    folders = vdf_get(read_vdf(root / 'steamapps/libraryfolders.vdf'), 'libraryfolders') or []
    for _, value in folders if isinstance(folders, list) else []:
        path = vdf_get(value, 'path') if isinstance(value, list) else value   # old files: "1" "path"
        if isinstance(path, str) and path:
            path = Path(path)
            if path.is_dir() and path.resolve() not in [p.resolve() for p in out]:
                out.append(path)
    return out


def app_folder(libs, app_id, fallback=None):
    """(library, the app's folder) of an installed Steam app (appmanifest_<id>.acf's installdir), or (None, None)."""
    for library in libs:
        manifest = Path(library) / f'steamapps/appmanifest_{app_id}.acf'
        if manifest.is_file():
            installdir = vdf_get(read_vdf(manifest), 'AppState', 'installdir') or fallback
            if installdir:
                return Path(library), Path(library) / 'steamapps/common' / installdir
    return None, None


@dataclasses.dataclass(frozen=True)
class Setup:
    """Where everything is on this PC for one X4 started on Linux (Proton or native ELF64)."""
    steam: Path | None       # Steam's folder (STEAM_COMPAT_CLIENT_INSTALL_PATH), or None for standalone native
    library: Path | None     # the library X4 is in
    game: Path               # X4's folder (X4.exe under Proton; ELF64 X4 under linux-native)
    compatdata: Path | None  # <library>/steamapps/compatdata/392160 (Proton only; None under linux-native)
    proton: Path | None      # the Proton folder (Proton only; None under linux-native)
    proton_name: str         # how it was chosen: 'mapping <name>', 'prefix', 'newest', 'chosen', or 'native-elf64'
    runtime: Path | None     # the runtime's _v2-entry-point, or None when none is needed
    flavour: str             # 'native', 'flatpak', 'snap'
    platform: str = PLATFORM # 'linux-proton' or 'linux-native'
    config_root: Path | None = None  # ~/.config (or $XDG_CONFIG_HOME) for native Linux

    @property
    def documents(self):
        if self.platform == NATIVE_PLATFORM:
            return self.config_root if self.config_root is not None else native_config_root()
        return self.compatdata / 'pfx/drive_c/users/steamuser/Documents'

    @property
    def x4_profiles(self):
        if self.platform == NATIVE_PLATFORM:
            return self.documents / 'EgoSoft/X4'
        return self.documents / 'Egosoft/X4'

    def as_json(self):
        return {k: (str(v) if isinstance(v, Path) else v) for k, v in dataclasses.asdict(self).items()} | {
            'documents': str(self.documents), 'x4_profiles': str(self.x4_profiles)}


def _x4_exe(folder):
    """True when folder holds X4's Windows executable (X4.exe, case-insensitive fallback for unusual mounts)."""
    folder = Path(folder)
    if (folder / 'X4.exe').is_file():
        return True
    try:
        return any(p.name.lower() == 'x4.exe' and p.is_file() for p in folder.iterdir())
    except OSError:
        return False


def _app_folders(libs, app_id, fallback=None):
    """Yield every (library, folder) where app_id has a manifest or fallback common folder across all libraries."""
    seen = set()
    for library in libs:
        manifest = Path(library) / f'steamapps/appmanifest_{app_id}.acf'
        if manifest.is_file():
            installdir = vdf_get(read_vdf(manifest), 'AppState', 'installdir') or fallback
            if installdir:
                folder = Path(library) / 'steamapps/common' / installdir
                key = str(folder)
                if key not in seen:
                    seen.add(key)
                    yield Path(library), folder
    if fallback:
        for library in libs:
            folder = Path(library) / 'steamapps/common' / fallback
            key = str(folder)
            if folder.is_dir() and key not in seen:
                seen.add(key)
                yield Path(library), folder


def find_x4(roots, environ=None):
    """(Steam folder, library, X4's folder) of the first Steam + library that actually holds X4.exe, or Problem.
    Scans every library of every Steam root so a stale appmanifest_392160.acf or old native folder in one library
    never shadows a real Proton install with X4.exe in another library. Honors X4ONLINE_GAME if set."""
    environ = os.environ if environ is None else environ
    if not roots:
        raise Problem('no-steam', ['X4 Online found no Steam in your home folder (native, Flatpak or snap Steam).',
                                   'Install Steam, sign in, install X4: Foundations, then run this again.'])
    chosen = environ.get(GAME_ENV, '').strip()
    if chosen:
        game = Path(chosen)
        if not _x4_exe(game):
            raise Problem('native-build', [*FORCE_PROTON_STEPS, f'({GAME_ENV}={game}, without X4.exe.)'])
        library = game.parent.parent.parent if game.parent.name == 'common' and game.parent.parent.name == 'steamapps' else roots[0]
        return roots[0], library, game
    native = []
    for root in roots:
        for library, game in _app_folders(libraries(root), APP_ID, X4_FOLDER):
            if _x4_exe(game):
                return root, library, game
            if game.is_dir():
                native.append(game)
    if native:
        listed = ', '.join(str(p) for p in native)
        raise Problem('native-build', [*FORCE_PROTON_STEPS, f'(X4 found in {listed}, without X4.exe.)'])
    raise Problem('no-x4', ['X4: Foundations is not installed in this Steam (' + ', '.join(map(str, roots)) + ').',
                            'Install it in Steam, set it to Proton (Properties..., Compatibility), start it once, then '
                            'run this again.'])


def find_native_x4(roots, environ=None):
    """(Steam folder or None, library or None, X4's folder) of a native Linux ELF64 X4 installation, or Problem.
    Honors X4ONLINE_GAME first (allowing standalone/non-Steam or explicit folders) and validates ELF64 x86-64 magic."""
    environ = os.environ if environ is None else environ
    chosen = str(environ.get(GAME_ENV, '')).strip()
    if chosen:
        game = Path(chosen)
        exe = game / 'X4'
        if not exe.is_file():
            if _x4_exe(game):
                raise Problem('windows-build', [
                    f'{GAME_ENV}={game} holds Windows X4.exe, not native Linux X4.',
                    'Use the Linux (Proton) package (`x4-online`) or switch X4 in Steam to the native Linux build.',
                ])
            raise Problem('no-x4', [f'{GAME_ENV}={game} has no native Linux X4 executable.'])
        if not is_elf64_x86_64(exe):
            raise Problem('invalid-elf', [f'{exe} is not a valid x86-64 ELF64 executable.'])
        steam = roots[0] if roots else None
        library = (game.parent.parent.parent
                   if game.parent.name == 'common' and game.parent.parent.name == 'steamapps' else steam)
        return steam, library, game
    if not roots:
        raise Problem('no-steam', [
            'X4 Online (native Linux) found no Steam in your home folder and X4ONLINE_GAME is not set.',
            'Install Steam with native Linux X4: Foundations, or set X4ONLINE_GAME=/path/to/X4 Foundations.',
        ])
    windows_only, bad_elf = [], []
    for root in roots:
        for library, game in _app_folders(libraries(root), APP_ID, X4_FOLDER):
            exe = game / 'X4'
            if exe.is_file():
                if is_elf64_x86_64(exe):
                    return root, library, game
                bad_elf.append(exe)
            elif _x4_exe(game):
                windows_only.append(game)
    if bad_elf:
        raise Problem('invalid-elf', [f'{bad_elf[0]} is not a valid x86-64 ELF64 executable.'])
    if windows_only:
        listed = ', '.join(str(p) for p in windows_only)
        raise Problem('windows-build', [
            f'Found Windows X4.exe in {listed}, not native Linux ELF64 X4.',
            'Use X4 Online (Proton) for Windows X4.exe, or disable Steam Play compatibility for X4 to install native Linux X4.',
        ])
    raise Problem('no-x4', [
        'Native Linux X4: Foundations is not installed in this Steam (' + ', '.join(map(str, roots)) + ').',
        'Install native Linux X4: Foundations in Steam or set X4ONLINE_GAME=/path/to/X4 Foundations.',
    ])


def version_key(name):
    """A sort key from the numbers in a Proton's name ('Proton 11.0' > 'Proton 9.0 (Beta)'); Experimental last-but-new."""
    numbers = tuple(int(n) for n in re.findall(r'\d+', name))
    return (1 if numbers else 0, numbers, name)


def is_proton(folder):
    return (Path(folder) / 'proton').is_file()


def proton_folders(roots, libs):
    """{folder name: folder} of every Proton: Valve's in steamapps/common, the player's in compatibilitytools.d."""
    out = {}
    for library in libs:
        common = Path(library) / 'steamapps/common'
        for folder in sorted(common.glob('Proton*')) if common.is_dir() else []:
            if is_proton(folder):
                out.setdefault(folder.name, folder)
    for root in roots:
        tools = Path(root) / 'compatibilitytools.d'
        for folder in sorted(tools.iterdir()) if tools.is_dir() else []:
            if is_proton(folder):
                out.setdefault(folder.name, folder)
    return out


def mapped_tool(root):
    """The compat tool Steam's settings give X4 (CompatToolMapping 392160 name, e.g. proton_11), or ''."""
    config = read_vdf(Path(root) / 'config/config.vdf')
    mapping = vdf_get(config, 'InstallConfigStore', 'Software', 'Valve', 'Steam', 'CompatToolMapping', APP_ID)
    name = vdf_get(mapping, 'name') if isinstance(mapping, list) else None
    return name or ''


def tool_folder(name, folders, roots):
    """The folder of a CompatToolMapping name: a custom tool's compatibilitytool.vdf key, Valve's 'proton_<N>' as
    'Proton <N>.x', or the named ones (VALVE_PROTONS). None when not installed."""
    for root in roots:
        tools = Path(root) / 'compatibilitytools.d'
        for vdf in sorted(tools.glob('*/compatibilitytool.vdf')) if tools.is_dir() else []:
            listed = vdf_get(read_vdf(vdf), 'compatibilitytools', 'compat_tools')
            if isinstance(listed, list) and any(key == name for key, _ in listed) and is_proton(vdf.parent):
                return vdf.parent
    if name in VALVE_PROTONS and VALVE_PROTONS[name] in folders:
        return folders[VALVE_PROTONS[name]]
    match = re.fullmatch(r'proton_(\d+)(?:_(\d+))?', name)
    if match:
        wanted = [int(match.group(1))] + ([int(match.group(2))] if match.group(2) else [])
        hits = [f for f in folders if re.fullmatch(r'Proton \d+(\.\d+)?', f)
                and [int(n) for n in re.findall(r'\d+', f)][:len(wanted)] == wanted]
        if hits:
            return folders[max(hits, key=version_key)]
    return None


def prefix_tool(compatdata, folders):
    """The Proton that made or last ran X4's prefix: config_info's lines after the first name its files
    (<Proton>/files/share/fonts/...); that folder, or an installed one of the same name (the prefix moved here)."""
    try:
        lines = (Path(compatdata) / 'config_info').read_text(encoding='utf-8', errors='replace').splitlines()
    except OSError:
        return None
    for line in lines[1:]:
        parts = Path(line.strip()).parts
        for marker in ('files', 'dist'):
            if marker in parts and parts.index(marker) > 0:
                folder = Path(*parts[:parts.index(marker)])
                if is_proton(folder):
                    return folder
                if folder.name in folders:
                    return folders[folder.name]
    return None


def choose_proton(roots, libs, compatdata, environ=None):
    """(Proton folder, how it was chosen), or Problem."""
    environ = os.environ if environ is None else environ
    if environ.get(PROTON_ENV):
        folder = Path(environ[PROTON_ENV])
        if not is_proton(folder):
            raise Problem('no-proton', [f'{PROTON_ENV}={folder} has no proton script.'])
        return folder, 'chosen'
    folders = proton_folders(roots, libs)
    for root in roots:
        name = mapped_tool(root)
        if name:
            folder = tool_folder(name, folders, roots)
            if folder is not None:
                return folder, f'mapping {name}'
    folder = prefix_tool(compatdata, folders)
    if folder is not None:
        return folder, 'prefix'
    numbered = [name for name in folders if re.search(r'\d', name)]
    if numbered:
        return folders[max(numbered, key=version_key)], 'newest'
    if folders:
        return folders[sorted(folders)[0]], 'newest'
    raise Problem('no-proton', ['No Proton is installed in this Steam.',
                                'In Steam: X4: Foundations, Properties..., Compatibility: force Proton 11.0 (Steam '
                                'installs it), start X4 once, then run this again.'])


def runtime_entry(proton, libs):
    """The entry point of the runtime the Proton asks for (toolmanifest.vdf require_tool_appid), None when it asks for
    none; Problem when it is not installed."""
    manifest = read_vdf(Path(proton) / 'toolmanifest.vdf')
    app = vdf_get(manifest, 'manifest', 'require_tool_appid')
    if not app:
        return None
    _, folder = app_folder(libs, app, RUNTIME_FOLDERS.get(app))
    if folder is None:   # a runtime without its manifest (copied by hand): by its usual name
        folder = next((Path(lib) / 'steamapps/common' / RUNTIME_FOLDERS[app] for lib in libs
                       if app in RUNTIME_FOLDERS and (Path(lib) / 'steamapps/common' / RUNTIME_FOLDERS[app]).is_dir()), None)
    entry = folder / '_v2-entry-point' if folder is not None else None
    if entry is None or not entry.is_file():
        name = RUNTIME_FOLDERS.get(app, f'Steam app {app}')
        raise Problem('no-runtime', [f'{Path(proton).name} needs the Steam Linux Runtime {name}, which is not '
                                     'installed.', 'Start X4 once from Steam (Steam installs it), then run this again.'])
    return entry


def in_sandbox(environ=None):
    """True inside the Flatpak or snap Steam's sandbox (a program started from Steam's library there)."""
    environ = os.environ if environ is None else environ
    return environ.get('FLATPAK_ID') == FLATPAK_ID or environ.get('SNAP_NAME') == 'steam'


def discover_native(home=None, environ=None):
    """This PC's Setup for native Linux ELF64 X4 (no Proton, no Wine prefix, profiles under ~/.config/EgoSoft/X4)."""
    environ = os.environ if environ is None else environ
    roots = steam_roots(home)
    root, library, game = find_native_x4(roots, environ=environ)
    return Setup(steam=root, library=library, game=game, compatdata=None, proton=None,
                 proton_name='native-elf64', runtime=None, flavour=flavour(root) if root else 'native',
                 platform=NATIVE_PLATFORM, config_root=native_config_root(home=home, environ=environ))


def discover(home=None, environ=None):
    """This PC's Setup, or Problem (what is missing, in the player's words)."""
    environ = os.environ if environ is None else environ
    if is_native_linux(environ):
        return discover_native(home=home, environ=environ)
    roots = steam_roots(home)
    root, library, game = find_x4(roots, environ=environ)
    libs = libraries(root)
    compatdata = library / 'steamapps/compatdata' / APP_ID
    if not (compatdata / 'pfx').is_dir():
        for other in [root, *libs]:
            cand = Path(other) / 'steamapps/compatdata' / APP_ID
            if (cand / 'pfx').is_dir():
                compatdata = cand
                break
    if not (compatdata / 'pfx').is_dir():
        raise Problem('no-prefix', ['X4 has not run under Proton on this PC yet (no ' + str(compatdata / 'pfx') + ').',
                                    'Start X4 once from Steam (to the main menu, then quit), then run this again.'])
    proton, how = choose_proton(roots, libs, compatdata, environ)
    entry = runtime_entry(proton, libs)
    return Setup(steam=root, library=library, game=game, compatdata=compatdata, proton=proton, proton_name=how,
                 runtime=entry, flavour=flavour(root))


def data_home(setup=None, home=None, environ=None):
    """X4 Online's own folder: $X4ONLINE_HOME, else beside a Flatpak / snap Steam's folder (the only place its sandbox
    can read), else $XDG_DATA_HOME/x4-online (~/.local/share/x4-online, or x4-online-native for linux-native)."""
    environ = os.environ if environ is None else environ
    if environ.get(HOME_ENV):
        return Path(environ[HOME_ENV])
    native_mode = (setup is not None and setup.platform == NATIVE_PLATFORM) or is_native_linux(environ)
    folder_name = 'x4-online-native' if native_mode else 'x4-online'
    if setup is not None and setup.steam is not None and setup.flavour in ('flatpak', 'snap'):
        return Path(setup.steam).parent / folder_name
    base = environ.get('XDG_DATA_HOME') or str(Path(home or Path.home()) / '.local/share')
    return Path(base) / folder_name


# ---- how X4 is started ----


def dram_local_numa_nodes(sys_node=Path('/sys/devices/system/node')):
    """Detect asymmetric NUMA topologies that have both DRAM-backed nodes and memoryless compute-only dies
    (e.g. AMD Threadripper 2970WX / 2990WX where nodes 0 & 2 have RAM and nodes 1 & 3 have 0 kB MemTotal).
    Returns (local_node_ids, combined_cpulist) when memoryless compute dies exist, else ((), '')."""
    root = Path(sys_node)
    if not root.is_dir():
        return (), ''
    local_nodes, local_cpus, memoryless_compute = [], [], []
    try:
        entries = sorted(
            (int(p.name[4:]), p) for p in root.iterdir()
            if p.is_dir() and p.name.startswith('node') and p.name[4:].isdigit()
        )
    except OSError:
        return (), ''
    if len(entries) < 2:
        return (), ''
    for node_id, path in entries:
        try:
            cpulist = (path / 'cpulist').read_text(encoding='utf-8', errors='replace').strip()
            meminfo = (path / 'meminfo').read_text(encoding='utf-8', errors='replace')
        except OSError:
            continue
        if not cpulist:
            continue
        match = re.search(r'MemTotal:\s*(\d+)\s*kB', meminfo)
        if not match:
            continue
        if int(match.group(1)) > 0:
            local_nodes.append(node_id)
            local_cpus.append(cpulist)
        else:
            memoryless_compute.append(node_id)
    if not local_nodes or not memoryless_compute:
        return (), ''
    return tuple(local_nodes), ','.join(local_cpus)


def numa_prefix(environ=None, sys_node=Path('/sys/devices/system/node'), which=shutil.which):
    """Return a numactl (or taskset fallback) argv prefix pinning X4 to DRAM-local dies on asymmetric NUMA CPUs."""
    env = os.environ if environ is None else environ
    if str(env.get(NUMA_PIN_ENV, '')).strip().lower() in ('0', 'false', 'off', 'no'):
        return []
    nodes, cpulist = dram_local_numa_nodes(sys_node)
    if not nodes:
        return []
    nodes_csv = ','.join(str(n) for n in nodes)
    numactl = which('numactl')
    if numactl:
        return [numactl, f'--cpunodebind={nodes_csv}', f'--membind={nodes_csv}']
    taskset = which('taskset')
    if taskset and cpulist:
        return [taskset, '-c', cpulist]
    return []


def _prepend_colon_path(existing, entry):
    """Prepend `entry` to a colon-separated env path (e.g. LD_PRELOAD, LD_LIBRARY_PATH) without duplicating it."""
    entry_str = str(entry)
    existing_str = str(existing or '')
    if not existing_str:
        return entry_str
    if (existing_str == entry_str or existing_str.startswith(entry_str + ':')
            or existing_str.endswith(':' + entry_str) or f':{entry_str}:' in existing_str):
        return existing_str
    return f'{entry_str}:{existing_str}'


def native_gate_so(kit=None, environ=None):
    """Locate ELF64 libx4lan_gate_64.so: X4ONLINE_NATIVE_GATE_SO, X4MP_GATE_SO, <kit>/native/, or dev build tree."""
    env = os.environ if environ is None else environ
    candidates = []
    for key in (NATIVE_GATE_ENV, 'X4MP_GATE_SO'):
        val = str(env.get(key, '')).strip()
        if val:
            candidates.append(Path(val))
    if kit is not None:
        candidates.append(Path(kit) / 'native' / NATIVE_GATE_SO)
    kit_dir = kit_folder()
    candidates.append(kit_dir / 'native' / NATIVE_GATE_SO)
    repo_root = Path(__file__).resolve().parents[3]
    candidates.append(repo_root / '.local/native-lockstep/linux' / NATIVE_GATE_SO)
    for path in candidates:
        if path.is_file():
            return path
    return None


def portable_math_so(kit=None, environ=None):
    """Locate ELF64 libx4mp_portable_math.so: X4ONLINE_PORTABLE_MATH_SO, <kit>/native/, or dev build tree."""
    env = os.environ if environ is None else environ
    candidates = []
    val = str(env.get(PORTABLE_MATH_ENV, '')).strip()
    if val:
        candidates.append(Path(val))
    if kit is not None:
        candidates.append(Path(kit) / 'native' / PORTABLE_MATH_SO)
    kit_dir = kit_folder()
    candidates.append(kit_dir / 'native' / PORTABLE_MATH_SO)
    repo_root = Path(__file__).resolve().parents[3]
    candidates.append(repo_root / '.local/portable-math/preload' / PORTABLE_MATH_SO)
    for path in candidates:
        if path.is_file():
            return path
    return None


def is_headless(environ=None):
    """True when X4LS_HEADLESS is enabled or a parked server runs without an X11 DISPLAY."""
    env = os.environ if environ is None else environ
    flag = str(env.get(HEADLESS_ENV, '')).strip().lower()
    if flag in ('1', 'true', 'yes', 'on'):
        return True
    if flag in ('0', 'false', 'no', 'off'):
        return False
    return bool(str(env.get('X4LS_PARKED', '')).strip()) and not str(env.get('DISPLAY', '')).strip()


def vk_discard_dir(kit=None, environ=None):
    """Locate the directory containing libVkLayer_x4mp_discard.so and VkLayer_x4mp_discard.json."""
    env = os.environ if environ is None else environ
    candidates = []
    val = str(env.get(VK_DISCARD_DIR_ENV, '')).strip()
    if val:
        candidates.append(Path(val))
    if kit is not None:
        candidates.append(Path(kit) / 'native' / 'vklayer')
    kit_dir = kit_folder()
    candidates.append(kit_dir / 'native' / 'vklayer')
    repo_root = Path(__file__).resolve().parents[3]
    candidates.append(repo_root / '.local/native-lockstep/linux/vklayer')
    candidates.append(Path('/opt/x4mp/vklayer'))
    for folder in candidates:
        if (folder / VK_DISCARD_SO).is_file() and (folder / VK_DISCARD_JSON).is_file():
            return folder
    return None


def lavapipe_icd(candidates=LAVAPIPE_ICDS):
    """Return the first installed Mesa Lavapipe Vulkan ICD manifest, or None."""
    for path in candidates:
        if Path(path).is_file():
            return Path(path)
    return None


def _xvfb_executable(environ=None, which=shutil.which):
    """Return path to xvfb-run when headless/parked mode has no DISPLAY, else None."""
    env = os.environ if environ is None else environ
    if str(env.get('DISPLAY', '')).strip():
        return None
    if not (is_headless(env) or str(env.get('X4LS_PARKED', '')).strip()):
        return None
    return which('xvfb-run') if which else None


def native_command(setup, exe, args=(), environ=None, sys_node=Path('/sys/devices/system/node'), which=shutil.which, kit=None):
    """The command that runs native Linux ELF64 X4 directly (no Proton, no Wine, with optional NUMA pinning and
    automatic xvfb-run wrapping when running headlessly without a DISPLAY).

    When wrapping through xvfb-run (a /bin/sh script), LD_PRELOAD for libx4mp_portable_math.so is applied inside
    the wrapper via `env` immediately before X4 so /bin/sh, xauth, and Xvfb never inherit the X4-pinned preload."""
    env = os.environ if environ is None else environ
    numa = numa_prefix(environ=env, sys_node=sys_node, which=which)
    xvfb = _xvfb_executable(env, which=which)
    if xvfb:
        math_path = portable_math_so(kit=kit, environ=env)
        inner = [*numa, str(exe), *map(str, args)]
        if math_path is not None:
            preload = _prepend_colon_path(env.get('LD_PRELOAD', ''), math_path)
            inner = ['env', f'LD_PRELOAD={preload}', *inner]
        return [xvfb, '-a', '-s', '-screen 0 800x600x24 -nolisten tcp', *inner]
    return [*numa, str(exe), *map(str, args)]


def headless_alsoft_conf():
    """Ensure a low-overhead OpenAL-Soft config file exists for headless servers (100% sim-identical:
    keeps OpenAL timing intact while avoiding 48 kHz surround software resampling on null output)."""
    uid = getattr(os, 'getuid', lambda: 0)()
    path = Path(tempfile.gettempdir()) / f'x4mp-alsoft-headless-{uid}.conf'
    body = (
        '[general]\n'
        'drivers = null\n'
        'channels = mono\n'
        'frequency = 8000\n'
        'resampler = point\n'
        'hrtf = false\n'
        'period_size = 4096\n'
        'periods = 2\n'
    )
    try:
        if not path.is_file() or path.read_text(encoding='utf-8') != body:
            path.write_text(body, encoding='utf-8')
        return path
    except OSError:
        return None


def native_environment(setup=None, base=None, environ=None, kit=None, which=shutil.which):
    """The environment for native Linux ELF64 X4: LD_PRELOAD with libx4mp_portable_math.so (preserving existing entries),
    parity env flags, X4ONLINE_PLATFORM=linux-native, X4MP_GATE_SO/LUA_CPATH, SteamAppId, headless Vulkan discard/lavapipe
    when X4LS_HEADLESS or X4LS_PARKED is active, and NO Wine/Proton vars."""
    environ = os.environ if environ is None else environ
    env = dict(environ if base is None else base)
    for key in WINE_PROTON_STRIP_ENV:
        env.pop(key, None)
    env[PLATFORM_ENV] = NATIVE_PLATFORM
    env['SteamAppId'] = APP_ID
    env['SteamGameId'] = APP_ID
    for key, value in NATIVE_PARITY_ENV.items():
        env.setdefault(key, value)
    math_path = portable_math_so(kit=kit, environ=environ)
    wrapped_xvfb = _xvfb_executable(env, which=which) is not None
    if math_path is not None:
        env[PORTABLE_MATH_ENV] = str(math_path)
        if not wrapped_xvfb:
            env['LD_PRELOAD'] = _prepend_colon_path(env.get('LD_PRELOAD', ''), math_path)
        elif 'LD_PRELOAD' in env:
            kept = [p for p in env['LD_PRELOAD'].split(':') if p and p != str(math_path)]
            if kept:
                env['LD_PRELOAD'] = ':'.join(kept)
            else:
                env.pop('LD_PRELOAD', None)
    gate_path = native_gate_so(kit=kit, environ=environ)
    if gate_path is not None:
        env[NATIVE_GATE_ENV] = str(gate_path)
        env['X4MP_GATE_SO'] = str(gate_path)
        gate_dir = str(gate_path.parent)
        cpath_parts = [f'{gate_dir}/?.so', f'{gate_dir}/lib?.so']
        existing_cpath = env.get('LUA_CPATH', '')
        extra = ';'.join(p for p in cpath_parts if p not in existing_cpath)
        if extra:
            env['LUA_CPATH'] = f'{extra};{existing_cpath}' if existing_cpath else f'{extra};;'
    if setup is not None and setup.game is not None:
        game_lib = Path(setup.game) / 'lib'
        if game_lib.is_dir():
            env['LD_LIBRARY_PATH'] = _prepend_colon_path(env.get('LD_LIBRARY_PATH', ''), game_lib)
    headless = is_headless(env)
    parked = bool(str(env.get('X4LS_PARKED', '')).strip())
    if (headless or parked) and str(env.get('X4MP_GRAVIDAR_OVERLAP', '')).strip().lower() not in ('0', 'off', 'false'):
        env.setdefault('X4MP_GRAVIDAR_OVERLAP', 'shadow')
    if (headless or parked) and str(env.get('X4MP_VK_DISCARD', '')).strip() != '0':
        vklayer = vk_discard_dir(kit=kit, environ=env)
        if vklayer is not None:
            env[VK_DISCARD_DIR_ENV] = str(vklayer)
            env['VK_LAYER_PATH'] = _prepend_colon_path(env.get('VK_LAYER_PATH', ''), vklayer)
            layers = [x for x in env.get('VK_INSTANCE_LAYERS', '').split(':') if x]
            if VK_DISCARD_LAYER not in layers:
                layers.append(VK_DISCARD_LAYER)
            env['VK_INSTANCE_LAYERS'] = ':'.join(layers)
            env.setdefault('X4MP_VK_DISCARD', '1')
    if headless and not str(env.get('VK_ICD_FILENAMES', '')).strip():
        lvp = lavapipe_icd()
        if lvp is not None:
            env['VK_ICD_FILENAMES'] = str(lvp)
            env.setdefault('VK_DRIVER_FILES', str(lvp))
    if headless:
        env.setdefault('SDL_AUDIODRIVER', 'dummy')
        env.setdefault('ALSOFT_DRIVERS', 'null')
        if (not str(env.get('ALSOFT_CONF', '')).strip() and
                str(env.get('X4MP_HEADLESS_AUDIO_LOW', '')).strip().lower() not in ('0', 'off', 'false')):
            alconf = headless_alsoft_conf()
            if alconf is not None:
                env['ALSOFT_CONF'] = str(alconf)
    return env


def proton_command(setup, exe, args=(), environ=None, sys_node=Path('/sys/devices/system/node'), which=shutil.which):
    """The command that runs a Windows exe in X4's prefix the way Steam does."""
    run = [str(setup.proton / 'proton'), 'waitforexitandrun', str(exe), *map(str, args)]
    cmd = run if setup.runtime is None else [str(setup.runtime), '--verb=waitforexitandrun', '--', *run]
    return [*numa_prefix(environ=environ, sys_node=sys_node, which=which), *cmd]


def proton_environment(setup, base=None, environ=None, ntsync_dev=Path('/dev/ntsync')):
    """The environment Steam gives a Proton game: Steam's and the prefix's folders, the app id, the Steam shader cache
    path (so Proton/DXVK/Vulkan reuses Steam's Fossilize/Mesa/NVIDIA caches instead of recompiling on load),
    PROTON_USE_NTSYNC=1 when the kernel exposes /dev/ntsync (cutting Wine multi-thread WaitForSingleObject/SetEvent
    contention), and the folders the runtime's container must show (the game, the lanes, Proton, the runtime, the
    shader cache)."""
    environ = os.environ if environ is None else environ
    env = dict(environ if base is None else base)
    own = data_home(setup, environ=environ)
    shadercache = setup.library / 'steamapps/shadercache' / APP_ID
    mesa_cache = shadercache / 'mesa_shader_cache_sf'
    nvidia_cache = shadercache / 'nvidiav1'
    mounts = [str(p) for p in (own, setup.library, shadercache) if p]
    env.update({'STEAM_COMPAT_CLIENT_INSTALL_PATH': str(setup.steam), 'STEAM_COMPAT_DATA_PATH': str(setup.compatdata),
                'STEAM_COMPAT_INSTALL_PATH': str(setup.game), 'STEAM_COMPAT_SHADER_PATH': str(shadercache),
                'STEAM_COMPAT_APP_ID': APP_ID, 'SteamAppId': APP_ID, 'SteamGameId': APP_ID,
                'STEAM_COMPAT_TOOL_PATHS': ':'.join(str(p) for p in (setup.proton, setup.runtime.parent if setup.runtime else None) if p),
                'STEAM_COMPAT_MOUNTS': ':'.join(dict.fromkeys(mounts))})
    env.setdefault('MESA_SHADER_CACHE_DIR', str(mesa_cache))
    env.setdefault('MESA_SHADER_CACHE_MAX_SIZE', '10G')
    env.setdefault('__GL_SHADER_DISK_CACHE_PATH', str(nvidia_cache))
    env.setdefault('__GL_SHADER_DISK_CACHE_SKIP_CLEANUP', '1')
    if 'PROTON_USE_NTSYNC' not in env and ntsync_dev is not None and Path(ntsync_dev).exists():
        env['PROTON_USE_NTSYNC'] = '1'
    if environ.get(PROTON_LOG_ENV) == '1':
        env.update({'PROTON_LOG': '1', 'PROTON_LOG_DIR': str(own / 'logs')})
    return env


def wine_to_unix(text, setup):
    """A path as Wine spells it (Z:\\home\\..., C:\\users\\...) as the Linux path; other text unchanged."""
    match = re.match(r'^([A-Za-z]):[\\/](.*)$', text)
    if not match:
        return text
    rest = match.group(2).replace('\\', '/')
    if match.group(1).upper() == 'Z':
        return '/' + rest
    if match.group(1).upper() == 'C' and setup is not None:
        return str(setup.compatdata / 'pfx/drive_c' / rest)
    return text


def _command_lines(proc=Path('/proc')):
    """[(pid, [words of its command line])] of every process this user may read."""
    out = []
    for entry in Path(proc).iterdir() if Path(proc).is_dir() else []:
        if not entry.name.isdigit():
            continue
        try:
            args = (entry / 'cmdline').read_bytes().split(b'\0')
        except OSError:
            continue
        out.append((int(entry.name), [a.decode('utf-8', 'surrogateescape') for a in args if a]))
    return out


def x4_rows(setup=None, proc=Path('/proc'), environ=None):
    """[(pid, executable's Linux path, its command line)] of every running X4 (X4.exe under Proton, or native ELF64 X4
    when X4ONLINE_PLATFORM=linux-native)."""
    found = []
    native_mode = (setup is not None and getattr(setup, 'platform', None) == NATIVE_PLATFORM) or is_native_linux(environ)
    pattern = r'(^|[\\/])X4(\.exe)?$' if native_mode else r'(^|[\\/])X4\.exe$'
    flags = 0 if native_mode else re.I
    for pid, words in _command_lines(proc):
        if words and re.search(r'(^|[\\/])steam\.exe$', words[0], re.I):
            continue
        exe = next((w for w in words[:2] if re.search(pattern, w, flags)), None)
        if exe:
            path = exe if (native_mode and not exe.lower().endswith('.exe')) else wine_to_unix(exe, setup)
            found.append((pid, path, ' '.join(words[words.index(exe):])))
    return found


def linux_x4s(setup=None, proc=Path('/proc'), environ=None):
    """[(pid, X4's path)] of every running X4 (x4_rows)."""
    return [(pid, path) for pid, path, _command in x4_rows(setup, proc, environ=environ)]


# the Windows versions ask PowerShell or tasklist; these ask /proc (the same answers as wineplat's in a Mac's bottle)
def x4_running():
    """session.x4_running / steamplay.x4_running: whether any X4 runs."""
    return bool(x4_rows())


def other_clients(timeout=None):
    """session.other_clients: [(pid, is a launcher client)] of the running X4s."""
    from . import ownsettings
    out = []
    for pid, _path, command in x4_rows():
        match = re.search(r'-personalfolderid\s+(\d+)', command)
        out.append((pid, bool(match) and ownsettings.ours(match.group(1))))
    return out


def running_profiles():
    """profile.running_profiles: {profile id: pid} of the X4s started with -personalfolderid."""
    found = {}
    for pid, _path, command in x4_rows():
        match = re.search(r'-personalfolderid\s+(\d+)', command)
        if match:
            found[int(match.group(1))] = pid
    return found


def x4_list(timeout=None):
    """steamplay.x4_list: [(pid, executable path, command line)] of every X4."""
    return x4_rows(setup_or_none())


def running_commands(clients=None):
    """steamplay.running_commands: 'executable command line' of every running X4."""
    return [f'{path} {command}' for _pid, path, command in x4_rows(setup_or_none())]


def x4_command_lines():
    """hangstacks.x4_command_lines: {pid: command line} of every X4."""
    return {pid: command for pid, _path, command in x4_rows()}


def helper_pids(kit):
    """steamplay.helper_pids: the Python processes running this kit's helper.pyw (as the program's first word), this
    process left out."""
    script = os.path.normpath(str(Path(kit) / 'helper.pyw'))
    return [pid for pid, words in _command_lines()
            if pid != os.getpid() and len(words) >= 2 and 'python' in Path(words[0]).name.lower()
            and os.path.normpath(words[1]) == script]


def setup_or_none():
    """setup(), or None where Steam or X4 is not found (a process list needs no Steam)."""
    try:
        return setup()
    except Problem:
        return None


def steam_pids(home=None, proc=Path('/proc')):
    """pids of the running Steam client (its pid file, else a process called steam)."""
    pids = set()
    for pidfile in (Path(home or Path.home()) / '.steam/steam.pid',
                    Path(home or Path.home()) / f'.var/app/{FLATPAK_ID}/.steam/steam.pid',
                    Path(home or Path.home()) / 'snap/steam/common/.steam/steam.pid'):
        try:
            pid = int(pidfile.read_text().strip())
        except (OSError, ValueError):
            continue
        if (Path(proc) / str(pid)).is_dir():
            pids.add(pid)
    for entry in Path(proc).iterdir() if Path(proc).is_dir() else []:
        if entry.name.isdigit():
            try:
                if (entry / 'comm').read_text().strip() == 'steam':
                    pids.add(int(entry.name))
            except OSError:
                continue
    return sorted(pids)


def active_user(setup):
    """The signed-in Steam account (registry.vdf ActiveUser), as text, or None."""
    candidates = [Path.home() / '.steam/registry.vdf']
    if setup is not None and setup.steam is not None:
        candidates = [Path(setup.steam).parent / 'registry.vdf', Path(setup.steam) / '../registry.vdf', *candidates]
    for path in candidates:
        value = vdf_get(read_vdf(path), 'Registry', 'HKCU', 'Software', 'Valve', 'Steam', 'ActiveProcess', 'ActiveUser')
        if isinstance(value, str) and value.isdigit():
            return value if int(value) else None
    return None


def symlink_folder(target, link):
    os.symlink(str(target), str(link), target_is_directory=True)


class _Popen(subprocess.Popen):
    """subprocess.Popen without Windows' creationflags / startupinfo (the Windows code passes them; POSIX refuses them)."""

    def __init__(self, *args, **kwargs):
        kwargs.pop('creationflags', None)
        kwargs.pop('startupinfo', None)
        super().__init__(*args, **kwargs)


# The desktop's own clipboard programs (never installed by X4 Online): Wayland's wl-clipboard, else X11's xclip / xsel.
# The lobby puts a host's invite or join code there and the page's "Join (code from the clipboard)" reads it; without
# any of them the X display is asked itself (x11clip.py). Only without that, too, the player has to paste the code into the
# page's text box (Wine's clipboard is the desktop's), and is told so (clipboard_missing).
CLIPBOARD_TOOLS = (
    ('WAYLAND_DISPLAY', ['wl-paste', '--no-newline', '--type', 'text'], ['wl-copy', '--type', 'text/plain']),
    ('DISPLAY', ['xclip', '-selection', 'clipboard', '-out'], ['xclip', '-selection', 'clipboard', '-in']),
    ('DISPLAY', ['xsel', '--clipboard', '--output'], ['xsel', '--clipboard', '--input']),
)


def clipboard_tool(environ=None, which=shutil.which):
    """(paste argv, copy argv) of the first clipboard program this desktop session has, or None."""
    environ = os.environ if environ is None else environ
    for session_var, paste, copy in CLIPBOARD_TOOLS:
        if environ.get(session_var) and which(paste[0]) and which(copy[0]):
            return paste, copy
    return None


NO_CLIPBOARD = ('X4 Online cannot read the clipboard on this PC. On the Join page, click the box under "Join with a code", press Ctrl+V, '
                'then press Join. (Or install wl-clipboard or xclip with your system\'s package manager.)')


def x11_clipboard(run=subprocess.run, what='get'):
    """The clipboard's text as the X display has it ('' = empty), None when this PC has no way to ask (x11clip.py). what='probe':
    only whether it can be asked; the text is not read."""
    try:
        done = run([sys.executable, '-I', '-B', str(Path(__file__).with_name('x11clip.py')), what], stdin=subprocess.DEVNULL,
                   stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, timeout=6)
    except (OSError, subprocess.SubprocessError):
        return None
    return done.stdout.decode('utf-8', 'replace') if done.returncode == 0 else None


def clipboard_get(run=subprocess.run, tool=None):
    """The clipboard's text ('' when there is none or no way to read it)."""
    tool = tool or clipboard_tool()
    if not tool:
        return x11_clipboard(run) or ''
    try:
        done = run(tool[0], stdin=subprocess.DEVNULL, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, timeout=3)
    except (OSError, subprocess.SubprocessError):
        return ''
    return done.stdout.decode('utf-8', 'replace') if done.returncode == 0 else ''


def clipboard_missing(run=subprocess.run):
    """What the page says when the clipboard cannot be read on this PC at all, '' when it can: a player with a code on it was told
    that it is empty (a report of 25 Dec 2026)."""
    return '' if clipboard_tool() or x11_clipboard(run, 'probe') is not None else NO_CLIPBOARD


def clipboard_facts(environ=None):
    """For a report's machine.json: the desktop's kind, and the program that reads its clipboard ('x11' = x11clip.py, 'none')."""
    environ = os.environ if environ is None else environ
    tool = clipboard_tool(environ)
    return {'session': environ.get('XDG_SESSION_TYPE') or None, 'desktop': environ.get('XDG_CURRENT_DESKTOP') or None,
            'clipboard': tool[0][0] if tool else 'x11' if x11_clipboard(what='probe') is not None else 'none'}


def clipboard_set(text, run=subprocess.run, tool=None):
    """Put text on the clipboard; False when there is no clipboard program or it failed. (wl-copy and xclip stay in
    the background to serve the text: their output is not waited for.)"""
    tool = tool or clipboard_tool()
    if not tool:
        return x11_clipboard_set(text)
    try:
        done = run(tool[1], input=str(text).encode('utf-8'), stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL,
                   timeout=3)
    except (OSError, subprocess.SubprocessError):
        return False
    return done.returncode == 0


def x11_clipboard_set(text):
    """The same without a clipboard program: a process of its own hands the text out until another program takes the clipboard."""
    try:
        child = subprocess.Popen([sys.executable, '-I', '-B', str(Path(__file__).with_name('x11clip.py')), 'set'], stdin=subprocess.PIPE,
                                 stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, start_new_session=True)
    except OSError:
        return False
    threading.Thread(target=child.wait, name='x11clip', daemon=True).start()   # its end is taken, no zombie
    ours = False
    try:
        child.stdin.write(str(text).encode('utf-8'))
        child.stdin.close()
        ready, _, _ = select.select([child.stdout], [], [], 3)
        ours = bool(ready) and child.stdout.readline() == b'ok\n'
        child.stdout.close()
    except (OSError, ValueError):   # it ended before it read the text: no display
        pass
    if not ours:
        child.kill()
    return ours


# ---- the Windows launcher's functions this module replaces on Linux ----

_SETUP = None


def setup():
    global _SETUP
    if _SETUP is None:
        _SETUP = discover()
    return _SETUP


# (module, function): every function install() replaces; tests check they exist with these parameters
REPLACED = {
    ('game', 'steam_root'): (), ('game', 'lanes_root'): ('install',), ('game', 'create_view'): ('game', 'view', 'junction', 'leave_out', 'log',
                                'turned_off'),
    ('game', 'x4_executables'): (), ('game', 'locate'): ('steam', 'local'), ('game', 'verify_exe'): ('game',),
    ('steamlib', 'steam_root'): (), ('steamlib', 'steam_running'): ('tasklist',),
    ('steam', 'steam_pids'): (), ('steam', 'status'): (), ('steam', 'client_environment'): (),
    ('steam', 'fix'): ('state_file',), ('steam', 'restore'): ('state_file',),
    ('session', 'client_command'): ('view', 'profile_id', 'k', 'seed'), ('session', 'release_beside'): ('own', 'log'),
    ('instance', 'release_instance_mutex'): ('pid',), ('profile', 'known_documents'): (), ('profile', 'documents'): (),
    ('ownsettings', 'steam_user'): (), ('ownsettings', 'roots'): (), ('x4mem', 'force_seed'): ('pid', 'exe', 'seed', 'memory', 'log'),
    ('steamplay', 'kit_python'): ('kit',), ('lobby', 'clipboard_get'): (), ('lobby', 'clipboard_set'): ('text',),
    ('lobby', 'clipboard_missing'): (),
    ('session', 'x4_running'): (), ('session', 'other_clients'): ('timeout',), ('steamplay', 'x4_running'): (),
    ('steamplay', 'x4_list'): ('timeout',), ('steamplay', 'running_commands'): ('clients',),
    ('steamplay', 'helper_pids'): ('kit',), ('hangstacks', 'x4_command_lines'): (), ('profile', 'running_profiles'): (),
}
# these also stand in as default arguments (steamplay's Helper takes running=x4_running): swapped there too
PROCESS_LIST = ('x4_running', 'other_clients', 'x4_list', 'running_commands', 'helper_pids', 'x4_command_lines',
                'running_profiles')


def _swap_defaults(module, old, new):
    """Default arguments that hold the old function get the new one (as wineplat does in a Mac's bottle)."""
    for value in vars(module).values():
        functions = [value] if callable(value) and hasattr(value, '__defaults__') else []
        if isinstance(value, type):
            functions += [f for f in vars(value).values() if hasattr(f, '__defaults__')]
        for function in functions:
            if function.__defaults__ and any(d is old for d in function.__defaults__):
                function.__defaults__ = tuple(new if d is old else d for d in function.__defaults__)
            if function.__kwdefaults__ and any(d is old for d in function.__kwdefaults__.values()):
                function.__kwdefaults__ = {k: new if d is old else d for k, d in function.__kwdefaults__.items()}

_installed = False


def install():
    """Put the Linux versions in place (once per process). Nothing is asked of this PC until a function needs it."""
    global _installed
    from . import (game, hangstacks, instance, lobby, netkit, ownsettings, profile, session, shop, steam, steamlib,
                   steamplay, x4mem)
    if _installed or getattr(session.client_command, 'linuxplat', False):   # also when run as __main__ beside it
        return
    _installed = True
    subprocess.Popen = _Popen
    original_view = game.create_view
    original_command = session.client_command
    original_locate = game.locate
    original_verify = game.verify_exe
    original_own_roots = ownsettings.roots

    def create_view(game_folder, view, junction=symlink_folder, leave_out=(), log=print, turned_off=()):
        real_link = os.link
        os.link = _hard_or_soft(real_link)   # a view's files: hard links, symbolic ones across disks
        try:
            return original_view(game_folder, view, junction=junction, leave_out=leave_out, log=log, turned_off=turned_off)
        finally:
            os.link = real_link

    def client_command(view, profile_id, k, seed=session.SESSION_SEED):
        base_cmd = original_command(view, profile_id, k, seed)
        found = setup()
        if found.platform == NATIVE_PLATFORM or is_native_linux():
            return native_command(found, Path(view) / 'X4', base_cmd[1:])
        return proton_command(found, base_cmd[0], base_cmd[1:])

    def client_environment():
        found = setup()
        if found.platform == NATIVE_PLATFORM or is_native_linux():
            return native_environment(found)
        return proton_environment(found)

    def locate(steam=None, local=None):
        found = setup()
        if found.platform == NATIVE_PLATFORM or is_native_linux():
            return found.game, 'steam' if found.steam is not None else 'chosen'
        return original_locate(steam=steam, local=local)

    def verify_exe(game_folder):
        found = setup_or_none()
        if (found is not None and found.platform == NATIVE_PLATFORM) or is_native_linux():
            return verify_native_exe(game_folder)
        return original_verify(game_folder)

    def own_roots():
        found = setup()
        if found.platform == NATIVE_PLATFORM or is_native_linux():
            p = found.x4_profiles
            return [p] if p.is_dir() else []
        return original_own_roots()

    def status():
        if shop.HERE == shop.GOG:   # (a test: game.GOG_LINUX)
            return True, 'not needed: this X4 is from GOG.'
        pids = steam_pids()
        if pids:
            return True, f'Steam runs (pid {pids[0]}).'
        if is_native_linux():
            return False, 'Steam is not running. Start Steam and sign in first.'
        return False, 'Steam is not running. Start Steam and sign in first (X4 under Proton needs it).'

    def refused(*_args, **_kwargs):
        raise x4mem.Refused('not on Linux (X4 runs natively or inside Wine)')

    client_command.linuxplat = True
    game.steam_root = lambda: setup().steam
    game.lanes_root = lambda install: data_home(setup()) / 'lanes'
    game.create_view = create_view
    game.x4_executables = lambda: linux_x4s(setup())
    game.locate = locate
    game.verify_exe = verify_exe
    steamlib.steam_root = lambda: setup().steam
    steamlib.steam_running = lambda tasklist=None: bool(steam_pids()) if tasklist is None else 'steam' in tasklist.lower()
    steam.steam_pids = steam_pids
    steam.status = status
    steam.client_environment = client_environment
    steam.fix = lambda state_file: None
    steam.restore = lambda state_file: None
    session.client_command = client_command
    session.release_beside = lambda own, log=print: None
    instance.release_instance_mutex = lambda pid: 0
    profile.known_documents = lambda: setup().documents
    profile.documents = lambda: setup().x4_profiles
    ownsettings.steam_user = lambda: active_user(setup())
    ownsettings.roots = own_roots
    x4mem.force_seed = refused
    steamplay.kit_python = lambda kit: Path(sys.executable)
    lobby.clipboard_get = clipboard_get
    lobby.clipboard_set = clipboard_set
    lobby.clipboard_missing = clipboard_missing
    netkit.NO_SECOND_X4 = 'on Linux, one X4 runs in X4\'s Proton prefix at a time'
    modules = {'game': game, 'hangstacks': hangstacks, 'profile': profile, 'session': session, 'steam': steam,
               'steamlib': steamlib, 'steamplay': steamplay}
    for (module_name, name) in REPLACED:
        if name in PROCESS_LIST:
            module = modules[module_name]
            old = getattr(module, name)
            setattr(module, name, globals()[name])
            for other in modules.values():
                _swap_defaults(other, old, globals()[name])


def _hard_or_soft(real_link):
    def link(source, target, *args, **kwargs):
        try:
            real_link(source, target, *args, **kwargs)
        except OSError:
            os.symlink(source, target)
    return link


# ---- the commands: check, play, x4ls ----

def kit_folder():
    """The release kit this module runs from (<kit>/repo/src/lockstep/launcher/linuxplat.py)."""
    return Path(__file__).resolve().parents[4]


def check(as_json=False, out=print):
    """install.sh's and the run script's check: 0 and the Setup, or the Problem's code and its words."""
    if sys.version_info < MIN_PYTHON:
        out(f'X4 Online needs Python {".".join(map(str, MIN_PYTHON))} or newer; this python3 is {sys.version.split()[0]}.')
        return 2
    try:
        found = discover()
    except Problem as problem:
        out(json.dumps({'ok': False, 'problem': problem.kind, 'lines': problem.lines}) if as_json else str(problem))
        return CODES.get(problem.kind, 1)
    if found.flavour != 'native' and not in_sandbox():
        note = (f'Your Steam is the {found.flavour} package: start X4 Online from its entry in your Steam library '
                '(install.sh --steam-entry adds it), so that it runs inside Steam\'s sandbox.')
    else:
        note = ''
    if as_json:
        extra = {}
        if found.platform == NATIVE_PLATFORM:
            extra['gate_so'] = str(native_gate_so() or '')
            extra['portable_math_so'] = str(portable_math_so() or '')
            extra['numa_prefix'] = numa_prefix()
        out(json.dumps({'ok': True, **found.as_json(), 'data': str(data_home(found)), 'note': note, **extra}, indent=1))
    elif found.platform == NATIVE_PLATFORM:
        out(f'Platform: {found.platform}\nSteam:    {found.steam or "none"} ({found.flavour})\nX4:       {found.game}'
            f'\nX4 profiles: {found.x4_profiles}\nGate .so: {native_gate_so() or "missing"}'
            f'\nMath .so: {portable_math_so() or "missing"}')
        if note:
            out('Note: ' + note)
    else:
        out(f'Steam:   {found.steam} ({found.flavour})\nX4:      {found.game}\nProton:  {found.proton} ({found.proton_name})'
            f'\nRuntime: {found.runtime or "none"}\nPrefix:  {found.compatdata}\nX4 profiles: {found.x4_profiles}')
        if note:
            out('Note: ' + note)
    return 0


def _install_sigterm_handler():
    """Translate SIGTERM into KeyboardInterrupt so systemd stops run clean master-unregister and X4 cleanup."""
    sigterm = getattr(signal, 'SIGTERM', None)
    if sigterm is None:
        return
    def _on_sigterm(_signum, _frame):
        raise KeyboardInterrupt('SIGTERM')
    try:
        signal.signal(sigterm, _on_sigterm)
    except (OSError, ValueError):
        pass


def x4ls(argv):
    """The launcher's command line (lockstep.launcher.__main__) with the Linux functions in place."""
    _install_sigterm_handler()
    install()
    from .__main__ import main
    return main(list(argv))


def play(kit=None, run=subprocess.run, out=print, extra=()):
    """"X4 Online": X4 opens in its multiplayer profile on the Multiplayer page (as the Windows "X4 Online (play)":
    steamplay.second for a release kit). One X4 per Linux PC: an X4 that runs already is said, not started beside.
    extra: x4ls lobby options the player adds (`x4-online play --port 47100` when another program holds 47000/47001)."""
    install()
    kit = Path(kit or kit_folder())
    found = setup()
    if found.flavour != 'native' and not in_sandbox():
        out(f'Note: your Steam is the {found.flavour} package; if X4 does not start, start X4 Online from its entry in '
            'your Steam library.')
    running = linux_x4s(found)
    if running:
        out(f'X4 is running already (pid {running[0][0]}): close it, then start X4 Online again.')
        return 3
    if not steam_pids():
        out('Steam is not running. Start Steam and sign in, then start X4 Online again.')
        return 4
    base = [sys.executable, str(kit / 'repo/tools/x4ls.py')]
    active_platform = NATIVE_PLATFORM if (found.platform == NATIVE_PLATFORM or is_native_linux()) else PLATFORM
    env = dict(os.environ, **{PLATFORM_ENV: active_platform, HOME_ENV: str(data_home(found))})
    code = run([*base, 'doctor'], cwd=kit, env=env).returncode
    if code:
        return code
    lanes = data_home(found) / 'lanes'
    lanes.mkdir(parents=True, exist_ok=True)
    return run([*base, 'lobby', '--kit', str(kit), '--lanes', str(lanes), '--show', '--close-when-over',
                '--player-closes', *extra], cwd=kit, env=env).returncode


STEAM_ENTRY = 'X4 Online'


def steam_entry(action, program, home=None, out=print, running=None):
    """The "X4 Online" entry in the Steam library (a non-Steam game shortcut that runs `program`, the installed
    x4-online script): Steam starts it inside its own sandbox (Flatpak, snap) and in the Steam Deck's Game Mode. Steam
    rewrites shortcuts.vdf while it runs, so this is done only while Steam is closed (steamlib's rule). 0 when done."""
    from . import steamlib
    if (steam_pids(home) if running is None else running):
        out('Close Steam first (Steam, Exit), then run this again: Steam rewrites its library file while it runs.')
        return 5
    roots = steam_roots(home)
    configs = [config for root in roots for config in steamlib.user_configs(root)]
    if not configs:
        out('No Steam user has signed in on this PC yet: start Steam once and sign in, then run this again.')
        return 6
    changed = 0
    for config in configs:
        if action == 'add':
            changed += steamlib.add_shortcut(config, STEAM_ENTRY, str(program), str(Path(program).parent), '')
        else:
            changed += steamlib.remove_shortcut(config, STEAM_ENTRY, str(program))
    out(f'Steam library entry "{STEAM_ENTRY}": {"added" if action == "add" else "removed"} '
        f'({changed} of {len(configs)} Steam user(s) changed).')
    return 0


def main(argv=None):
    from . import console
    console.guard()
    argv = sys.argv[1:] if argv is None else list(argv)
    if argv[:1] == ['x4ls']:
        return x4ls(argv[1:])
    p = argparse.ArgumentParser(prog='x4-online', description='X4 Online on Linux (Proton): docs/LINUX-PROTON.md')
    sub = p.add_subparsers(dest='command', required=True)
    c = sub.add_parser('check', help='find Steam, X4 (Windows build), its Proton prefix, Proton and its runtime')
    c.add_argument('--json', action='store_true')
    sub.add_parser('play', help='open X4 on the Multiplayer page (the default of the x4-online command); options after '
                   'it go to x4ls lobby, e.g. --port 47100 when another program holds TCP 47001')
    sub.add_parser('paths', help='where X4 Online and X4 keep their files on this PC (JSON)')
    sub.add_parser('x4ls', help='the launcher command line: x4ls ARGS')
    e = sub.add_parser('steam-entry', help='add or remove the "X4 Online" entry in the Steam library (Steam closed)')
    e.add_argument('action', choices=('add', 'remove'))
    e.add_argument('program', help='the installed x4-online script')
    extra = []
    if argv[:1] == ['play']:   # the rest is the player's x4ls lobby options, passed on unread
        argv, extra = argv[:1], argv[1:]
    args = p.parse_args(argv)
    if args.command == 'steam-entry':
        return steam_entry(args.action, args.program)
    if args.command == 'check':
        return check(args.json)
    if args.command == 'paths':
        return check(True)
    try:
        return play(extra=extra)
    except Problem as problem:
        print(problem, file=sys.stderr)
        return CODES.get(problem.kind, 1)


if __name__ == '__main__':   # python3 -m lockstep.launcher.linuxplat: the package's module (installed once) runs it
    from lockstep.launcher import linuxplat as _package_module
    sys.exit(_package_module.main())
