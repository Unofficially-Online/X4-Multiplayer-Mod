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
import json
import os
import re
import shutil
import subprocess
import sys
from pathlib import Path

APP_ID = '392160'
X4_FOLDER = 'X4 Foundations'
PLATFORM_ENV = 'X4ONLINE_PLATFORM'
PLATFORM = 'linux-proton'
HOME_ENV = 'X4ONLINE_HOME'          # the install's data folder (~/.local/share/x4-online); the run script sets it
GAME_ENV = 'X4ONLINE_GAME'          # an X4 Foundations folder the player chose (overrides Steam library search)
PROTON_ENV = 'X4ONLINE_PROTON'      # a Proton folder the player chose (overrides the discovery)
PROTON_LOG_ENV = 'X4ONLINE_PROTON_LOG'   # 1: Proton's own log (PROTON_LOG) into <data>/logs
FLATPAK_ID = 'com.valvesoftware.Steam'
MIN_PYTHON = (3, 10)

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
         'sandbox': 16}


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
    """Where everything is on this PC for one X4 started through Proton."""
    steam: Path          # Steam's folder (STEAM_COMPAT_CLIENT_INSTALL_PATH)
    library: Path        # the library X4 is in
    game: Path           # X4's folder (X4.exe)
    compatdata: Path     # <library>/steamapps/compatdata/392160 (STEAM_COMPAT_DATA_PATH)
    proton: Path         # the Proton folder (its 'proton' script)
    proton_name: str     # how it was chosen: 'mapping <name>', 'prefix', 'newest', 'chosen'
    runtime: Path        # the runtime's _v2-entry-point, or None when the Proton needs none
    flavour: str         # 'native', 'flatpak', 'snap'

    @property
    def documents(self):
        return self.compatdata / 'pfx/drive_c/users/steamuser/Documents'

    def as_json(self):
        return {k: (str(v) if isinstance(v, Path) else v) for k, v in dataclasses.asdict(self).items()} | {
            'documents': str(self.documents), 'x4_profiles': str(self.documents / 'Egosoft/X4')}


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


def discover(home=None, environ=None):
    """This PC's Setup, or Problem (what is missing, in the player's words)."""
    environ = os.environ if environ is None else environ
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
    can read), else $XDG_DATA_HOME/x4-online (~/.local/share/x4-online)."""
    environ = os.environ if environ is None else environ
    if environ.get(HOME_ENV):
        return Path(environ[HOME_ENV])
    if setup is not None and setup.flavour in ('flatpak', 'snap'):
        return Path(setup.steam).parent / 'x4-online'
    base = environ.get('XDG_DATA_HOME') or str(Path(home or Path.home()) / '.local/share')
    return Path(base) / 'x4-online'


# ---- how X4 is started ----

NUMA_PIN_ENV = 'X4LS_NUMA_PIN'  # '0' disables automatic DRAM-local NUMA pinning on memoryless-die CPUs (Threadripper WX)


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


def x4_rows(setup=None, proc=Path('/proc')):
    """[(pid, X4.exe's Linux path, its command line)] of every running X4 under Wine: the process whose command line
    runs X4.exe (Wine shows the Windows path or the Linux one; /proc/<pid>/exe is Wine's loader, not X4.exe). The Proton
    and runtime processes that only pass X4.exe on (their command line has 'proton' or the entry point first) are not X4,
    nor is Proton's steam.exe, which starts X4.exe with X4's own command line after its name."""
    found = []
    for pid, words in _command_lines(proc):
        if words and re.search(r'(^|[\\/])steam\.exe$', words[0], re.I):
            continue
        exe = next((w for w in words[:2] if re.search(r'(^|[\\/])X4\.exe$', w, re.I)), None)
        if exe:
            found.append((pid, wine_to_unix(exe, setup), ' '.join(words[words.index(exe):])))
    return found


def linux_x4s(setup=None, proc=Path('/proc')):
    """[(pid, X4.exe's path)] of every running X4 under Wine (x4_rows)."""
    return [(pid, path) for pid, path, _command in x4_rows(setup, proc)]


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
    for path in (Path(setup.steam).parent / 'registry.vdf', Path(setup.steam) / '../registry.vdf',
                 Path.home() / '.steam/registry.vdf'):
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
# any of them the player types or pastes the code into the page's text box (Wine's clipboard is the desktop's).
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


def clipboard_get(run=subprocess.run, tool=None):
    """The clipboard's text ('' when there is none or no clipboard program)."""
    tool = tool or clipboard_tool()
    if not tool:
        return ''
    try:
        done = run(tool[0], stdin=subprocess.DEVNULL, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, timeout=3)
    except (OSError, subprocess.SubprocessError):
        return ''
    return done.stdout.decode('utf-8', 'replace') if done.returncode == 0 else ''


def clipboard_set(text, run=subprocess.run, tool=None):
    """Put text on the clipboard; False when there is no clipboard program or it failed. (wl-copy and xclip stay in
    the background to serve the text: their output is not waited for.)"""
    tool = tool or clipboard_tool()
    if not tool:
        return False
    try:
        done = run(tool[1], input=str(text).encode('utf-8'), stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL,
                   timeout=3)
    except (OSError, subprocess.SubprocessError):
        return False
    return done.returncode == 0


# ---- the Windows launcher's functions this module replaces on Linux ----

_SETUP = None


def setup():
    global _SETUP
    if _SETUP is None:
        _SETUP = discover()
    return _SETUP


# (module, function): every function install() replaces; tests check they exist with these parameters
REPLACED = {
    ('game', 'steam_root'): (), ('game', 'lanes_root'): ('install',), ('game', 'create_view'): ('game', 'view', 'junction', 'leave_out'),
    ('game', 'x4_executables'): (), ('steamlib', 'steam_root'): (), ('steamlib', 'steam_running'): ('tasklist',),
    ('steam', 'steam_pids'): (), ('steam', 'status'): (), ('steam', 'client_environment'): (),
    ('steam', 'fix'): ('state_file',), ('steam', 'restore'): ('state_file',),
    ('session', 'client_command'): ('view', 'profile_id', 'k', 'seed'), ('session', 'release_beside'): ('own', 'log'),
    ('instance', 'release_instance_mutex'): ('pid',), ('profile', 'known_documents'): (),
    ('ownsettings', 'steam_user'): (), ('x4mem', 'force_seed'): ('pid', 'exe', 'seed', 'memory', 'log'),
    ('steamplay', 'kit_python'): ('kit',), ('lobby', 'clipboard_get'): (), ('lobby', 'clipboard_set'): ('text',),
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
    from . import (game, hangstacks, instance, lobby, netkit, ownsettings, profile, session, steam, steamlib, steamplay,
                   x4mem)
    if _installed or getattr(session.client_command, 'linuxplat', False):   # also when run as __main__ beside it
        return
    _installed = True
    subprocess.Popen = _Popen
    original_view = game.create_view
    original_command = session.client_command

    def create_view(game_folder, view, junction=symlink_folder, leave_out=(), log=print):
        real_link = os.link
        os.link = _hard_or_soft(real_link)   # a view's files: hard links, symbolic ones across disks
        try:
            return original_view(game_folder, view, junction=junction, leave_out=leave_out, log=log)
        finally:
            os.link = real_link

    def client_command(view, profile_id, k, seed=session.SESSION_SEED):
        windows = original_command(view, profile_id, k, seed)
        return proton_command(setup(), windows[0], windows[1:])

    def status():
        pids = steam_pids()
        if pids:
            return True, f'Steam runs (pid {pids[0]}).'
        return False, 'Steam is not running. Start Steam and sign in first (X4 under Proton needs it).'

    def refused(*_args, **_kwargs):
        raise x4mem.Refused('not on Linux (X4 runs inside Wine)')

    client_command.linuxplat = True
    game.steam_root = lambda: setup().steam
    game.lanes_root = lambda install: data_home(setup()) / 'lanes'
    game.create_view = create_view
    game.x4_executables = lambda: linux_x4s(setup())
    steamlib.steam_root = lambda: setup().steam
    steamlib.steam_running = lambda tasklist=None: bool(steam_pids()) if tasklist is None else 'steam' in tasklist.lower()
    steam.steam_pids = steam_pids
    steam.status = status
    steam.client_environment = lambda: proton_environment(setup())
    steam.fix = lambda state_file: None
    steam.restore = lambda state_file: None
    session.client_command = client_command
    session.release_beside = lambda own, log=print: None
    instance.release_instance_mutex = lambda pid: 0
    profile.known_documents = lambda: setup().documents
    ownsettings.steam_user = lambda: active_user(setup())
    x4mem.force_seed = refused
    steamplay.kit_python = lambda kit: Path(sys.executable)
    lobby.clipboard_get = clipboard_get
    lobby.clipboard_set = clipboard_set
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
        out(json.dumps({'ok': True, **found.as_json(), 'data': str(data_home(found)), 'note': note}, indent=1))
    else:
        out(f'Steam:   {found.steam} ({found.flavour})\nX4:      {found.game}\nProton:  {found.proton} ({found.proton_name})'
            f'\nRuntime: {found.runtime or "none"}\nPrefix:  {found.compatdata}\nX4 profiles: {found.documents / "Egosoft/X4"}')
        if note:
            out('Note: ' + note)
    return 0


def x4ls(argv):
    """The launcher's command line (lockstep.launcher.__main__) with the Linux functions in place."""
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
    env = dict(os.environ, **{PLATFORM_ENV: PLATFORM, HOME_ENV: str(data_home(found))})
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
