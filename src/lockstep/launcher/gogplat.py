"""X4 from GOG on a Linux PC: where Heroic and Lutris keep it and how they run it (docs/LINUX-PROTON.md).

GOG has no program of its own for Linux. Its players use the Heroic Games Launcher or Lutris; both keep what they know in
files under the player's home (native package or Flatpak). This module reads those files and never writes one of them, and
hands linuxplat a Copy: X4's folder, its Wine prefix, and the Proton or Wine that is set for it there. linuxplat starts X4
with exactly these, so nothing about the player's prefix changes: another Proton would rebuild it.

  Heroic  <config>/heroic/gog_store/installed.json     GOG's games: appName (GOG's number), install_path, platform
          <config>/heroic/sideload_apps/library.json   programs added by hand
          <config>/heroic/GamesConfig/<appName>.json   winePrefix, wineVersion {type, bin, name}; else config.json's
  Lutris  <data>/lutris/pga.db                         games: service, service_id, runner, directory, configpath
          <config or data>/lutris/games/<configpath>.yml   game: exe, prefix; wine: version; else runners/wine.yml's
  umu     <data>/umu/steamrt3, steamrt4                Valve's container both run a Proton in
          <data>/umu/compatibilitytools                Protons umu fetched

GOG sells a Linux X4 too, and both programs offer that one first: a Copy with native=True, which linuxplat answers with the
steps to the Windows version.
"""
import contextlib
import dataclasses
import json
import os
import shutil
import sqlite3
from pathlib import Path
from urllib.parse import quote

X4_ID = '1588366064'     # X4: Foundations at GOG (goggame-<id>.info beside the game; the DLCs name it as their game)
HEROIC, LUTRIS = 'Heroic', 'Lutris'
FLATPAK = {HEROIC: 'com.heroicgameslauncher.hgl', LUTRIS: 'net.lutris.Lutris'}
RUNTIMES = {'1628350': 'steamrt3', '4183110': 'steamrt4'}    # umu's folders by the Steam app a Proton asks for
NEWEST_GE = 'ge-proton'                                      # Lutris' own default: the newest GE-Proton
WINE_PATHS = {'winehq-devel': '/opt/wine-devel/bin/wine', 'winehq-staging': '/opt/wine-staging/bin/wine'}


@dataclasses.dataclass(frozen=True)
class Copy:
    """One X4 a program (or the player: program '') has on this PC."""
    program: str
    game: Path
    prefix: Path | None = None     # the Wine prefix, or the Proton data folder that holds it as pfx
    kind: str = ''                 # 'proton' or 'wine'; '' when nothing is set
    runner: Path | None = None     # the Proton's folder or the wine program; None: not there (any more)
    runner_name: str = ''          # as the program names it
    native: bool = False           # GOG's Linux X4
    off: tuple = ()                # of 'esync', 'fsync', 'ntsync': what the player turned off there (X4 may hang with it on his PC)


def has_exe(folder):
    return (Path(folder) / 'X4.exe').is_file()


def is_proton(folder):
    return (Path(folder) / 'proton').is_file()


def x64_program(program):
    """X4 is a 64-bit program: a Wine that brings wine64 is started by it. Its plain `wine` is a 32-bit program in some builds
    (Wine-GE), and that needs 32-bit libraries this PC may not have (a Flatpak Heroic has them for itself)."""
    beside = Path(program).with_name('wine64')
    return beside if Path(program).name == 'wine' and beside.is_file() else Path(program)


def library_paths(program, environ):
    """What Heroic and Lutris add for a Wine that lies in a folder of its own, not the system's: its own libraries and GStreamer
    parts first. {} for the system's Wine."""
    root = Path(program).parent.parent
    libs = [p for p in (root / 'lib64', root / 'lib') if (p / 'wine').is_dir()]
    if not libs or root in (Path('/usr'), Path('/usr/local')):
        return {}
    out = {'LD_LIBRARY_PATH': ':'.join([*map(str, libs), *filter(None, [environ.get('LD_LIBRARY_PATH')])])}
    parts = [str(p / 'gstreamer-1.0') for p in libs if (p / 'gstreamer-1.0').is_dir()]
    return {**out, 'GST_PLUGIN_SYSTEM_PATH_1_0': ':'.join(parts)} if parts else out


def wine_prefix(prefix, kind):
    """Wine's own folder of a prefix: <prefix>/pfx for a Proton (umu makes pfx a link to the folder itself), <prefix> for plain
    Wine, also when a Proton left its pfx beside it."""
    prefix = Path(prefix)
    inner = prefix / 'pfx'
    return inner if inner.is_dir() and (kind != 'wine' or not (prefix / 'drive_c').is_dir()) else prefix


def drive_c(prefix, kind):
    return wine_prefix(prefix, kind) / 'drive_c'


def prefix_above(folder):
    """The prefix a folder lies in (.../drive_c/...), as a Proton's data folder when it is one, or None."""
    for parent in Path(folder).parents:
        if parent.name.lower() == 'drive_c':
            prefix = parent.parent
            return prefix.parent if prefix.name == 'pfx' and not (prefix / 'pfx').exists() else prefix
    return None


def documents(prefix, kind, user=None):
    """X4's Documents folder in a prefix: the Windows user's that has X4's folder in it, else the one X4 will take
    (a Proton's is always steamuser, Wine's the Linux user)."""
    users = drive_c(prefix, kind) / 'users'
    user = user or os.environ.get('USER') or os.environ.get('LOGNAME') or 'steamuser'
    names = ['steamuser', user] if kind != 'wine' else [user, 'steamuser']
    for name in names:
        if (users / name / 'Documents/Egosoft/X4').is_dir():
            return users / name / 'Documents'
    return users / names[0] / 'Documents'


def _bases(program, home, environ):
    """[(config folder, data folder)] of a program's native package and its Flatpak."""
    home = Path(home)
    inside = home / '.var/app' / FLATPAK[program]
    return [(Path(environ.get('XDG_CONFIG_HOME') or home / '.config'), Path(environ.get('XDG_DATA_HOME') or home / '.local/share')),
            (inside / 'config', inside / 'data')]


def data_folders(home, environ):
    """The data folders umu may keep its things in: this PC's, and a Flatpak's own (their recipes share this PC's umu folder
    with them, an older one kept its own)."""
    out = []
    for program in (HEROIC, LUTRIS):
        for _config, data in _bases(program, home, environ):
            if data not in out:
                out.append(data)
    return out


# ---- Heroic ----

def _json(path):
    try:
        data = json.loads(Path(path).read_text(encoding='utf-8'))
    except (OSError, ValueError):
        return {}
    return data if isinstance(data, dict) else {}


def _dicts(value):
    return [item for item in value if isinstance(item, dict)] if isinstance(value, list) else []


def _path(value, home):
    """A path as a program wrote it ('~' is the home folder), or None."""
    if not isinstance(value, str) or not value.strip():
        return None
    text = value.strip()
    return Path(home) / text[2:] if text.startswith('~/') else Path(text)


def heroic(home, environ):
    """Heroic's X4s: GOG's (Windows or Linux version) and an X4.exe the player added."""
    out = []
    for config, _data in _bases(HEROIC, home, environ):
        folder = config / 'heroic'
        rows = []
        for entry in _dicts(_json(folder / 'gog_store/installed.json').get('installed')):
            game = _path(entry.get('install_path'), home)
            if str(entry.get('appName')) == X4_ID and game is not None:
                rows.append((X4_ID, game, str(entry.get('platform') or '').lower() == 'linux'))
        for entry in _dicts(_json(folder / 'sideload_apps/library.json').get('games')):
            install = entry.get('install') if isinstance(entry.get('install'), dict) else {}
            exe = _path(install.get('executable'), home)
            if exe is not None and exe.name.lower() == 'x4.exe':
                rows.append((str(entry.get('app_name') or ''), exe.parent, False))
        for app, game, native in rows:
            if native:
                out.append(Copy(HEROIC, game, native=True))
                continue
            general, own = _json(folder / 'config.json').get('defaultSettings'), _json(folder / f'GamesConfig/{app}.json').get(app)
            settings = {**(general if isinstance(general, dict) else {}), **(own if isinstance(own, dict) else {})}
            prefix = _path(settings.get('winePrefix'), home) or Path(home) / 'Games/Heroic/Prefixes/shared'
            wine = settings.get('wineVersion') if isinstance(settings.get('wineVersion'), dict) else {}
            kind, program = str(wine.get('type') or ''), _path(wine.get('bin'), home)
            runner = None
            if kind == 'proton' and program is not None and is_proton(program.parent):
                runner = program.parent
            elif kind == 'wine' and program is not None and program.is_file():
                runner = program
            off = tuple(name for name, no in (('esync', settings.get('enableEsync') is False), ('fsync', settings.get('enableFsync') is False),
                                              ('ntsync', settings.get('disableNTSync') is True)) if no)
            out.append(Copy(HEROIC, game, prefix, kind, runner, str(wine.get('name') or ''), off=off))
    return out


# ---- Lutris ----

def read_yaml(path):
    """{section: {key: text}} of the two levels a Lutris file has here ('game:' over 'exe: ...'). Not a YAML reader: Python
    comes without one. Its writer breaks a long text at a space and goes on one step further in: put together again."""
    try:
        lines = Path(path).read_text(encoding='utf-8', errors='replace').splitlines()
    except OSError:
        return {}
    out, section, step, key = {}, None, None, None
    for line in lines:
        text = line.strip()
        if not text or text.startswith('#'):
            continue
        indent = len(line) - len(line.lstrip(' '))
        if indent == 0:
            name, colon, rest = text.partition(':')
            section, step, key = (out.setdefault(_scalar(name), {}) if colon and not rest.strip() else None), None, None
        elif section is not None:
            step = step or indent
            if indent == step:
                name, colon, rest = text.partition(': ')
                name = name if colon else text[:-1] if text.endswith(':') else ''
                key = _scalar(name) if name and not name.startswith('- ') else None
                if key is not None:
                    section[key] = rest.strip()
            elif key is not None and section[key]:      # further in: the rest of a long text; without one a list or a deeper level
                section[key] += ' ' + text
    return {name: {k: _scalar(v) for k, v in keys.items()} for name, keys in out.items()}


def _scalar(text):
    text = text.strip()
    if len(text) > 1 and text[0] == text[-1] == "'":
        return text[1:-1].replace("''", "'")
    if len(text) > 1 and text[0] == text[-1] == '"':
        with contextlib.suppress(ValueError):
            return str(json.loads(text.replace('\\ \\ ', ' ').replace('\\ ', ' ')))
        return text[1:-1]
    return text


def _lutris_rows(database):
    """The installed games of Lutris' library, read only (a database another program holds or an older one: what it has)."""
    if not database.is_file():
        return []
    try:
        with contextlib.closing(sqlite3.connect(f'file:{quote(str(database))}?mode=ro', uri=True, timeout=2)) as db:
            db.row_factory = sqlite3.Row
            return [dict(row) for row in db.execute('SELECT * FROM games') if dict(row).get('installed')]
    except sqlite3.Error:
        return []


def _lutris_runner(version, custom, data, folders, prefix, which):
    """(kind, runner) of a Lutris wine version: one of its own builds, a Proton of folders, or this PC's Wine."""
    from . import linuxplat
    if version == 'custom':
        program = Path(custom) if custom else None
        return 'wine', program if program is not None and program.is_file() else None
    if version == NEWEST_GE or not version:
        made = linuxplat.prefix_tool(prefix, folders) if prefix is not None else None
        ge = [name for name in folders if name.lower().startswith('ge-proton')]
        return 'proton', made or (folders[max(ge, key=linuxplat.version_key)] if ge else None)
    own = data / 'lutris/runners/wine' / version
    if is_proton(own):
        return 'proton', own
    if (own / 'bin/wine').is_file():
        return 'wine', own / 'bin/wine'
    if version in folders:
        return 'proton', folders[version]
    if version in WINE_PATHS:
        return 'wine', Path(WINE_PATHS[version]) if Path(WINE_PATHS[version]).is_file() else None
    if version.lower().startswith('system'):
        found = which('wine')
        return 'wine', Path(found) if found else None
    return ('proton' if 'proton' in version.lower() else 'wine'), None


def lutris(home, environ, folders=None, which=shutil.which):
    """Lutris' X4s: those from GOG by their number, and any other whose program is an X4.exe. folders: {name: Proton}."""
    out = []
    for config, data in _bases(LUTRIS, home, environ):
        for row in _lutris_rows(data / 'lutris/pga.db'):
            name = str(row.get('configpath') or '')
            files = [base / 'lutris/games' / f'{name}.yml' for base in (config, data)] if name else []
            settings = next((read_yaml(p) for p in files if p.is_file()), {})
            game, wine = settings.get('game', {}), settings.get('wine', {})
            directory = _path(row.get('directory'), home)
            from_gog = str(row.get('service') or '') == 'gog' and str(row.get('service_id') or '') == X4_ID
            exe = _path(game.get('exe'), home)
            if exe is not None and not exe.is_absolute() and directory is not None:
                exe = directory / exe
            if row.get('runner') == 'linux':
                if from_gog or exe is not None and exe.name == 'X4':
                    out.append(Copy(LUTRIS, exe.parent if exe is not None else directory or Path(home), native=True))
                continue
            if row.get('runner') != 'wine' or not (from_gog or exe is not None and exe.name.lower() == 'x4.exe'):
                continue
            places = [p for p in (exe.parent if exe is not None else None, directory,
                                  directory / 'drive_c/GOG Games/X4 Foundations' if directory is not None else None) if p is not None]
            folder = next((p for p in places if has_exe(p)), places[0] if places else None)
            if folder is None:
                continue
            prefix = _path(game.get('prefix'), home)
            if prefix is not None and not prefix.is_absolute() and directory is not None:
                prefix = directory / prefix
            prefix = prefix or prefix_above(folder)
            general = next((read_yaml(base / 'lutris/runners/wine.yml').get('wine', {}) for base in (config, data)
                            if (base / 'lutris/runners/wine.yml').is_file()), {})
            wine = {**general, **{key: value for key, value in wine.items() if value}}
            version = wine.get('version') or NEWEST_GE
            kind, runner = _lutris_runner(version, wine.get('custom_wine_path'), data, folders or {}, prefix, which)
            off = tuple(name for name in ('esync', 'fsync', 'ntsync') if str(wine.get(name, '')).lower() in ('false', 'no', 'off'))
            out.append(Copy(LUTRIS, folder, prefix, kind, runner, version, off=off))
    return out


# ---- the Protons and the container they brought ----

def protons(home, environ, others=None):
    """{folder name: folder} of every Proton on this PC: others first (Steam's), then Heroic's, Lutris' and umu's."""
    out = dict(others or {})
    places = [config / 'heroic/tools/proton' for config, _data in _bases(HEROIC, home, environ)]
    for data in data_folders(home, environ):
        places += [data / 'umu/compatibilitytools', data / 'Steam/compatibilitytools.d', data / 'lutris/runners/wine',
                   data / 'lutris/runners/proton']
    for place in places:
        try:
            folders = sorted(place.iterdir())
        except OSError:
            continue
        for folder in folders:
            if is_proton(folder) and 'arm64' not in folder.name.lower():
                out.setdefault(folder.name, folder)
    return out


def container(app, home, environ):
    """umu's copy of the Steam Linux Runtime a Proton asks for (its _v2-entry-point), or None: Proton then runs without one,
    as Heroic runs it where umu is missing."""
    name = RUNTIMES.get(str(app or ''))
    entries = [data / 'umu' / name / '_v2-entry-point' for data in data_folders(home, environ)] if name else []
    return next((entry for entry in entries if entry.is_file()), None)


def copies(home, environ, folders=None, which=shutil.which):
    """Every X4 Heroic and Lutris have on this PC, those that can be started first (each program's own order kept)."""
    found = [*heroic(home, environ), *lutris(home, environ, folders, which)]
    return sorted(found, key=lambda c: (c.native, not has_exe(c.game), c.runner is None))
