"""Locate and verify the X4 installation; build and remove per-client game views.

A view is a directory on the installation's drive whose top-level files are hard
links to the game's files and whose folders are junctions to the game's folders,
except `extensions`: that is a real folder holding junctions to the official DLCs
and the client's own x4_lan_lab. X4 runs from the view, so the probe's relative
`./extensions/x4_lan_lab/...` paths resolve per client. Third-party extensions in
the installation are not linked. Removal unlinks; it never follows a junction.
"""
import gzip
import hashlib
import json
import os
import shutil
import subprocess
from pathlib import Path
import re
import stat
import struct
import time
import uuid
import zlib

from . import fardrive, linuxplat, nocard, shop, wineplat
from .x4_builds import BUILDS
from .modname import MOD_NAME

# The X4.exe builds the lockstep gate accepts (x4_builds.py, generated with the gate's table): X4 9.00 Windows (Steam
# build 23660954), its hotfix of 2 Dec 2026 (Steam build 27093066, X4 build 634655) and GOG's X4.exe of that hotfix (the
# same X4 build, another file: shop.py). Each is pinned by size and full SHA-256 here, and by those, its PE timestamp and
# its per-site hashes in the gate.
EXE_SIZE = BUILDS[0]['size']          # X4 9.00, the build the gate's sources name
EXE_SHA256 = BUILDS[0]['sha256']
EXE_SIZES = frozenset(b['size'] for b in BUILDS)
# The one X4 build that is played (owner, 25 Dec 2026: today's Steam version alone). The rows before it are known only so
# that their players are told to update: refusal(). Every shop's X4.exe of that build is played (PLAYED_FILES).
PLAYED = max((b for b in BUILDS if shop.of_build(b) == shop.STEAM), key=lambda b: b['number'])
PLAYED_FILES = tuple(b for b in BUILDS if b['number'] == PLAYED['number'])
APP_ID = '392160'
MARKER = '.x4ls-view'


def steam_root():
    import winreg
    with winreg.OpenKey(winreg.HKEY_CURRENT_USER, r'Software\Valve\Steam') as key:
        return Path(winreg.QueryValueEx(key, 'SteamPath')[0])


def library_paths(vdf_text):
    return [Path(m.replace('\\\\', '\\')) for m in re.findall(r'"path"\s+"([^"]+)"', vdf_text)]


def lanes_root(install):
    """The lanes folder (client game views) of a command without --lanes: <the game's drive>\\x4ls-lanes (views must be on
    the game's drive for hard links; X4 on a drive without links: on the launcher's own, fardrive). linuxplat replaces it on
    Linux (no drive letters)."""
    far = fardrive.home(install)
    if far is not None:
        return fardrive.lanes(far)
    return Path(os.path.splitdrive(str(install))[0] + '\\x4ls-lanes')


# The X4 folder a player chose (the status window's "Choose the X4 folder", when Steam's libraries have no X4): kept in
# the launcher's own settings file, <kit>\repo\.local\launcher-settings.json (an installed X4 Online: under
# %LOCALAPPDATA%\X4 Online; .local is kept across updates). Steam's library stays the first choice.
LOCAL = Path(__file__).resolve().parents[3] / '.local'
SETTINGS_NAME = 'launcher-settings.json'
CHOICE_NAME = 'game-choice.json'   # .local\x4ls (beside the window's file): the folder just chosen, not checked yet


class NotFound(SystemExit):
    """No X4 for X4 Online: in no Steam library this PC's Steam knows, not in GOG's list of installed games and no folder
    chosen (kind 'none'), or the chosen folder has no X4.exe any more (kind 'gone'). A SystemExit, so every caller that
    stops on a missing X4 still does."""

    def __init__(self, kind, folder=None):
        self.kind, self.folder = kind, folder
        if kind == 'gone':
            text = f'X4: Foundations is no longer in the folder chosen for {MOD_NAME} ({folder})'
        else:
            text = (f"{MOD_NAME} could not find X4: Foundations on this PC: it is in no Steam library of this PC's Steam and "
                    "not in GOG's list of installed games, and no X4 folder was chosen")
        super().__init__(text)


def settings_path(local=None):
    return Path(local or LOCAL) / SETTINGS_NAME


def read_settings(local=None):
    try:
        data = json.loads(settings_path(local).read_text(encoding='utf-8'))
    except (OSError, ValueError):
        return {}
    return data if isinstance(data, dict) else {}


def write_settings(data, local=None):
    path = settings_path(local)
    path.parent.mkdir(parents=True, exist_ok=True)
    tmp = path.with_name(path.name + '.new')
    tmp.write_text(json.dumps(data, indent=1) + '\n', encoding='utf-8')
    os.replace(tmp, path)


def chosen_folder(local=None):
    """The X4 folder the player chose, or None."""
    folder = read_settings(local).get('game')
    return Path(folder) if isinstance(folder, str) and folder.strip() else None


def chosen_saves_folder(local=None):
    """Custom folder where the player chose to store multiplayer saves/runs, or None for default (.local/runs)."""
    folder = read_settings(local).get('saves_dir')
    return Path(folder) if isinstance(folder, str) and folder.strip() else None


def save_saves_folder(folder, local=None):
    """Persist a custom multiplayer saves folder in launcher-settings.json (None clears back to default)."""
    data = read_settings(local)
    if folder is None or not str(folder).strip():
        data.pop('saves_dir', None)
    else:
        data['saves_dir'] = str(Path(folder).expanduser().resolve())
    write_settings(data, local=local)
    return chosen_saves_folder(local=local)


def default_runs(root=None, local=None):
    """Effective runs/saves root: the user's chosen saves_dir if configured, else <root>/.local/runs."""
    chosen = chosen_saves_folder(local=local)
    if chosen is not None:
        return chosen
    base = Path(root) if root is not None else LOCAL.parent
    return base / '.local/runs'


def x4_executable_name(environ=None):
    """'X4' when X4ONLINE_PLATFORM=linux-native, else 'X4.exe'."""
    return 'X4' if linuxplat.is_native_linux(environ) else 'X4.exe'


def _has_x4_binary(folder):
    folder = Path(folder)
    if linuxplat.is_native_linux():
        return (folder / 'X4').is_file() and linuxplat.is_elf64_x86_64(folder / 'X4')
    return (folder / 'X4.exe').is_file()


def steam_install(steam=None):
    """X4 in one of the Steam libraries this PC's Steam knows, or None (no Steam, no X4 there)."""
    try:
        steam = Path(steam) if steam else steam_root()
        if steam is None:
            return None
        libraries = library_paths((steam / 'steamapps/libraryfolders.vdf').read_text(encoding='utf-8', errors='replace'))
    except (OSError, ImportError):
        return None
    for library in [steam, *libraries]:
        if (library / f'steamapps/appmanifest_{APP_ID}.acf').is_file():
            game = library / 'steamapps/common/X4 Foundations'
            if _has_x4_binary(game):
                return game
    return None


def gog_install():
    """X4 as GOG installed it (GOG's own list of installed games: shop.gog_paths), or None."""
    if linuxplat.is_native_linux():
        return None
    return next((folder for folder in shop.gog_paths() if _has_x4_binary(folder)), None)


_READ = {}   # (X4.exe, its size, its time) -> its BUILDS row: read once a process, and again as soon as the file changes


def build_of(folder):
    """The BUILDS row of the X4 in a folder (exe_build), or None: unknown, unreadable or none there."""
    exe = Path(folder) / x4_executable_name()
    try:
        found = exe.stat()
        key = (os.path.normcase(str(exe)), found.st_size, found.st_mtime_ns)
        if key not in _READ:
            _READ[key] = exe_build(exe)
        return _READ[key]
    except OSError:
        return None


def shop_of(folder):
    """The shop the X4 in a folder is from: 'steam' or 'gog', by its X4.exe (the table's row), else by what the folder
    looks like (an X4.exe no row names); None: neither."""
    return shop.of_build(build_of(folder)) or shop.by_place(folder)


def playable(folder):
    """The X4 in a folder is one X4 Online plays."""
    build = build_of(folder)
    return build is not None and refusal(Path(folder) / x4_executable_name(), build) is None


def locate(steam=None, local=None):
    """(X4's folder, 'steam', 'gog' or 'chosen'): the folder the player chose, then Steam's libraries, then GOG's list of
    installed games; the first whose X4 is one X4 Online plays (a chosen copy that is outdated or gone stands in nobody's
    way). None playable: the first of Steam's, GOG's and the chosen one, whose X4 the start then refuses in words.
    NotFound without any."""
    folder, source = _locate(steam, local)
    shop.here(shop_of(folder))
    return folder, source


def _locate(steam, local):
    if linuxplat.is_native_linux() and os.environ.get(linuxplat.GAME_ENV, '').strip():
        chosen_env = Path(os.environ[linuxplat.GAME_ENV].strip())
        if _has_x4_binary(chosen_env):
            return chosen_env, 'chosen'
        raise NotFound('gone', chosen_env)
    chosen = chosen_folder(local)
    there = chosen is not None and _has_x4_binary(chosen)
    if there and playable(chosen):
        return chosen, 'chosen'
    found = [(folder, source) for folder, source in ((steam_install(steam), 'steam'), (gog_install(), 'gog'))
             if folder is not None]
    if there:
        found.append((chosen, 'chosen'))
    if len(found) > 1:
        return next((pair for pair in found if playable(pair[0])), found[0])
    if found:
        return found[0]
    if chosen is None:
        raise NotFound('none')
    raise NotFound('gone', chosen)


def find_install(steam=None, local=None):
    return locate(steam, local)[0]


def install_of(given=None):
    """The X4 folder of a command: the one it was given (--game), else find_install's; shop.HERE is that X4's from here
    on (steam.status and steam.client_environment go by it)."""
    if not given:
        return find_install()
    shop.here(shop_of(given))
    return Path(given)


def copies(steam=None):
    """{'steam': folder, 'gog': folder} of the X4s both shops installed on this PC that X4 Online plays."""
    found = {shop.STEAM: steam_install(steam), shop.GOG: gog_install()}
    return {name: folder for name, folder in found.items() if folder is not None and playable(folder)}


def copy_view(local=None, steam=None):
    """{now, next} for a PC with a playable X4 of both shops: the shop X4 Online plays now and from its next start on.
    None with one X4 (a PC without GOG's: known at once, no file is read)."""
    if gog_install() is None or len(copies(steam)) < 2:
        return None
    return {'now': shop.HERE, 'next': shop_of(_locate(steam, local)[0]) or shop.HERE}


def choose_copy(name, local=None, steam=None):
    """The player's pick between Steam's and GOG's X4 on one PC, kept as the chosen folder. Returns the folder, or None
    when that shop's X4 is not there."""
    folder = copies(steam).get(name)
    if folder is None:
        return None
    settings = read_settings(local)
    settings['game'] = str(folder)
    write_settings(settings, local)
    return folder


def known_folders(steam=None, local=None):
    """Every X4 folder X4 Online may have put something into (its menu extension; its game views on that folder's
    drive), for the removal: Steam's X4, GOG's X4 and the folder the player chose, each that is there, and the chosen
    one also when X4.exe is gone from it (what X4 Online put there is still taken out)."""
    out = []
    for folder in (steam_install(steam), gog_install(), chosen_folder(local)):
        if folder is not None and folder.is_dir() and folder not in out:
            out.append(folder)
    return out


def supported_text():
    """The X4 build X4 Online plays, in words a player reads."""
    from_shops = ' or '.join(shop.NAMES[name] for name in shop.NAMES if any(shop.of_build(b) == name for b in PLAYED_FILES))
    return (f"{MOD_NAME} needs the current X4 version from {from_shops} (build {PLAYED['number']}); older versions are no "
            'longer supported.')


def exe_time(exe):
    """When a Windows X4.exe was linked (its PE header's TimeDateStamp), or None: no such header."""
    try:
        with Path(exe).open('rb') as f:
            head = f.read(4096)
        at, = struct.unpack_from('<I', head, 0x3c)
        return struct.unpack_from('<I', head, at + 8)[0] if head[:2] == b'MZ' and head[at:at + 4] == b'PE\0\0' else None
    except (OSError, struct.error):
        return None


def found_text(exe, name):
    """What an X4.exe no row names is, for the player and for a report: its shop, its date, its size."""
    made = None if linuxplat.is_native_linux() else exe_time(exe)
    parts = [f'an {Path(exe).name}' + (f' from {shop.NAMES[name]}' if name else '')]
    if made:
        parts.append('made on ' + time.strftime('%d %b %Y', time.gmtime(made)).lstrip('0'))
    try:
        parts.append(f'{Path(exe).stat().st_size:,} bytes')
    except OSError:
        pass
    return 'Found: ' + ', '.join(parts) + '.'


def refusal(exe, build):
    """None when `build` (exe_build's row for `exe`) is the X4 that is played, else why X4 does not start, for the player:
    an X4 before it is updated in its shop's program (Steam, GOG Galaxy); one after it needs a newer X4 Online; else its
    files are checked there. An X4.exe no row names is said as it was found (found_text)."""
    name = shop.of_build(build) or shop.by_place(Path(exe).parent)
    if build is not None and build['number'] == PLAYED['number']:
        return None
    if build is not None:
        old, found = build['number'] < PLAYED['number'], ''
    else:   # by its date, beside the X4.exe of its own shop (both shops' when nothing says which it is from)
        made = None if linuxplat.is_native_linux() else exe_time(exe)
        dates = [b['timestamp'] for b in PLAYED_FILES if name is None or shop.of_build(b) == name]
        old = None if made is None or not dates or min(dates) <= made <= max(dates) else made < min(dates)
        found = found_text(exe, name) + ' '
    if old:
        where = shop.manager() if name == shop.GOG else 'Steam'
        return (f"This PC's X4 is an older version: please update X4 in {where}, then try again. " + found
                + supported_text())
    if old is None:
        update = (shop.said('update X4 in GOG Galaxy or verify its files there (Manage installation, Verify / Repair)')
                  if name == shop.GOG else 'let Steam update X4 or verify its files')
        return (f"This PC's X4 is a version {MOD_NAME} does not know: please {update}, then try again. " + found
                + supported_text())
    return (f"This PC's X4 is newer than this version of {MOD_NAME}, which was made for X4 build {PLAYED['number']}: please install the "
            'newest version of the mod, then try again.' + (' ' + found.strip() if found else ''))


def check_folder(folder):
    """A folder the player chose: (X4's folder, None) when it holds an X4 executable of a build X4 Online plays, else
    (None, why in plain words). The folder that holds X4.exe (or ELF64 X4 on linux-native), or one above it."""
    folder = Path(folder)
    candidates = [folder, folder / 'X4 Foundations', folder / 'common' / 'X4 Foundations',
                  folder / 'steamapps' / 'common' / 'X4 Foundations']
    exe_name = x4_executable_name()
    game = next((c for c in candidates if _has_x4_binary(c)), None)
    if game is None:
        return None, (f'There is no {exe_name} in {folder}. Choose the folder that holds {exe_name}: it is usually called '
                      '"X4 Foundations".')
    try:
        build = exe_build(game / exe_name)
    except OSError as error:
        return None, f'{MOD_NAME} could not read {exe_name} in {game} ({error.strerror or error}).'
    why = refusal(game / exe_name, build)
    return (None, f'{game}: {why}') if why else (game, None)


def take_choice(local=None):
    """The folder the player chose in the status window (.local\\x4ls\\game-choice.json, written by the window), checked
    and, when good, kept in the launcher's settings. (None, None) when there was no choice; (folder, None) kept;
    (None, why) refused (the choice is gone either way: a refused one is asked for again)."""
    path = Path(local or LOCAL) / 'x4ls' / CHOICE_NAME
    try:
        data = json.loads(path.read_text(encoding='utf-8'))
    except (OSError, ValueError):
        return None, None
    try:
        path.unlink()
    except OSError:
        pass
    folder = data.get('folder') if isinstance(data, dict) else None
    if not isinstance(folder, str) or not folder.strip():
        return None, None
    game, why = check_folder(folder)
    if game is None:
        return None, why
    settings = read_settings(local)
    settings['game'] = str(game)
    write_settings(settings, local)
    return game, None


def exe_build(exe):
    """The BUILDS row of an X4 executable by size and full SHA-256, or None (any other build)."""
    exe = Path(exe)
    if linuxplat.is_native_linux():
        return linuxplat.native_exe_build(exe)
    size = exe.stat().st_size
    if size not in EXE_SIZES:
        return None
    digest = hashlib.sha256()
    with exe.open('rb') as f:
        for block in iter(lambda: f.read(1 << 20), b''):
            digest.update(block)
    return next((b for b in BUILDS if b['size'] == size and b['sha256'] == digest.hexdigest()), None)


VERIFIED = {}   # install folder -> its BUILDS row, once verify_exe has read it


def verify_exe(game):
    """The installation's build (a BUILDS row); SystemExit for every X4 but the one that is played (progress.PLAIN shows
    the player the text behind the size)."""
    if linuxplat.is_native_linux():
        return linuxplat.verify_native_exe(game)
    exe = Path(game) / 'X4.exe'
    build = exe_build(exe)
    why = refusal(exe, build)
    if why:
        raise SystemExit(f'{exe} is not the X4 build that is played (size {exe.stat().st_size}): {why}')
    VERIFIED[str(Path(game))] = build
    shop.here(shop.of_build(build))
    return build


def build_name(build):
    """The name the version handshakes carry (lobby, netplay join, status): 'x4-<X4 build number>'."""
    return f"x4-{build['number']}"


# A launcher from before 2 Dec 2026 sends no X4 build: it ran X4 9.00 only.
LEGACY_BUILD = build_name(BUILDS[0])


def local_build():
    """This PC's X4 build name for a handshake: the last installation verify_exe read; None before any."""
    return build_name(list(VERIFIED.values())[-1]) if VERIFIED else None


def build_refusal(own, theirs):
    """Why a session of X4 build `own` refuses a player of X4 build `theirs` (None: the same build). Two builds play
    together only once a mixed-build census has shown their simulation equal; until then every build is its own."""
    theirs = theirs or LEGACY_BUILD
    if not own or own == theirs:
        return None
    def label(name):
        row = next((b for b in BUILDS if build_name(b) == name and shop.of_build(b) == shop.STEAM), None)
        return f"{row['name']} (Steam build {row['steam']})" if row else str(name)[:40]
    return (f'this game runs X4 {label(own)} and this PC X4 {label(theirs)}: every player needs the same X4 build '
            '(let Steam update X4 on every PC, then join again)')


def _junction(target, link):
    import _winapi
    _winapi.CreateJunction(str(target), str(link))


# The players' lines when a view's path is taken (18 Dec, player reports: a capture view left by a killed capture whose
# record had been deleted by hand refused every Host with 'already exists; remove it with x4ls clean'). No tool named.
STILL_RUNNING = 'a game of yours is still running on this PC: close that X4 or let it end, then try again'
NOT_A_VIEW = ('{view} is in the way of this game and is not one of this app\'s game copies, so it is kept: do not '
              'delete game folders by hand; move that folder elsewhere or ask for help in the mod\'s channel')


def clear_view_path(view, log=print, running=None):
    """Before a view is made at `view`: an x4ls view there (its marker; never a link) that no running X4 holds is an
    ended session's leftover no record names any more: it is removed with remove_view and a row says so. A view a
    running X4 holds refuses with STILL_RUNNING; a link, or a folder without the marker, is never touched (NOT_A_VIEW).
    Returns True when something was removed."""
    view, log = Path(view), log or print
    if not os.path.lexists(view):
        return False
    if is_link_or_reparse(view) or not view.is_dir() or not (view / MARKER).is_file():
        raise SystemExit(NOT_A_VIEW.format(view=view))
    if view_holders(view, running):
        raise SystemExit(STILL_RUNNING)
    try:
        remove_view(view)
    except OSError as error:   # a file in it is still open (an X4 not in the process list, a virus scanner)
        log(f'{view}: an ended game copy could not be removed yet: {error}')
        raise SystemExit(STILL_RUNNING)
    log(f'{view}: an ended session\'s game copy no record named was removed')
    return True


# X4 in a folder this Windows user may not change (GOG's offline installer, a folder an administrator made; Steam and GOG
# Galaxy let every user write in theirs): Windows then makes no hard link to X4's files, and no view.
NO_RIGHT = (f'Your Windows user may not change the X4 folder {{game}}, and {MOD_NAME} has to link its files. Install X4 in a '
            'folder of your own, or let an administrator give your user that right, then start the mod again.')
IN_USE = ('Another program is using the files of X4 in {game} just now: wait until {shop} has finished with X4 (an update, '
          f'a check of its files), then start {MOD_NAME} again.')
# X4 on a drive that holds no links at all (exFAT, FAT32: external drives): Windows says "Incorrect function" at the first
# one (a player's report, 1 Jan 2027). One line each: the window shows the last line of an error.
NO_LINKS = {shop.STEAM: (f"X4 is on a drive that can't hold the links {MOD_NAME} needs (usually exFAT). Move X4 to an NTFS "
                         'drive: in Steam, right-click X4, Properties, Installed Files, Move install folder.'),
            shop.GOG: (f"X4 is on a drive that can't hold the links {MOD_NAME} needs (usually exFAT). With GOG, install X4 on "
                       'an NTFS drive.')}
LINK_BITS = 0x00000080 | 0x00400000   # a drive's own word: it holds junctions (reparse points) | hard links


def volume_of(path):
    """(name of the file system, its features) of the drive `path` lies on, as Windows says; None where it does not."""
    if os.name != 'nt':
        return None
    import ctypes
    kernel, features = ctypes.windll.kernel32, ctypes.c_ulong()
    root, name = ctypes.create_unicode_buffer(1024), ctypes.create_unicode_buffer(64)
    if not kernel.GetVolumePathNameW(str(path), root, len(root)) or not kernel.GetVolumeInformationW(
            root.value, None, 0, None, None, ctypes.byref(features), name, len(name)):
        return None
    return name.value, features.value


def refuse_without_links(game, log, error=None):
    """SystemExit with the player's way out when X4's drive holds no links. Without `error`: asked of the drive before the
    first link, and only a drive that says it holds neither kind is refused. With `error`: a link Windows just refused as
    unknown to the drive (1, 50). Never for NTFS: Wine calls its drives so and names no features."""
    volume = volume_of(game)
    if volume is not None and volume[0].upper() == 'NTFS' or error is None and (volume is None or volume[1] & LINK_BITS):
        return
    if error is not None and getattr(error, 'winerror', None) not in (1, 50):
        return
    log(f'{game}: no links on its drive ({f"{volume[0]}, features {volume[1]:#x}" if volume else "file system not known"})'
        + (f': {error}' if error is not None else ''))
    raise SystemExit(NO_LINKS[shop.GOG if shop.HERE == shop.GOG else shop.STEAM]) from None


# A test only: these DLCs' folders in a view hold a content.xml X4 does not take (another extension's id), as if they were
# not this account's in Steam: the folder is there and X4 runs without the pack (row 253, 29 Dec).
TEST_NOT_LOADED_ENV = 'X4LS_TEST_DLC_NOT_LOADED'
NOT_LOADED_CONTENT = '<?xml version="1.0" encoding="utf-8"?>\n<content id="x4ls_not_a_dlc" version="900" name="test"/>\n'


def create_view(game, view, junction=_junction, leave_out=(), log=print, turned_off=()):
    """Build a view of `game` at `view` (new directory on the same drive). leave_out: official DLCs this view does not
    link either (a session whose save was made without them: leave_out_for). turned_off: the ones of them X4's own
    Extensions page shall list all the same (dlcs.shown_off): a folder of the pack's name (X4 takes no other for an
    official pack) with its content.xml and the signature, no catalogue: nothing of the pack can come into a game. The
    profile says they are off, and nothing that reads the view's packs counts them (turned_off). A leftover view at
    `view` goes first (clear_view_path)."""
    game, view = Path(game).resolve(), Path(view)
    clear_view_path(view, log)
    empty_held(view.parent)
    if os.path.lexists(view):
        raise SystemExit(NOT_A_VIEW.format(view=view))
    far = fardrive.home(game)   # X4's drive holds no links: the view lies on ours, and its files come another way
    if far is None:
        if os.path.splitdrive(str(game))[0].lower() != os.path.splitdrive(str(view.resolve()))[0].lower():
            raise SystemExit(f'views must be on the game drive ({os.path.splitdrive(str(game))[0]}) for hard links')
        refuse_without_links(game, log)
    view.mkdir(parents=True)
    (view / MARKER).write_text(str(game) + '\n', encoding='utf-8', errors='backslashreplace')   # a folder of any name
    for entry in game.iterdir():
        if entry.name == 'extensions':
            continue
        if entry.is_dir():
            try:
                junction(entry, view / entry.name)
            except OSError as error:
                refuse_without_links(game, log, error)
                raise
        elif far is None:
            try:
                os.link(entry, view / entry.name)
            except PermissionError as error:   # Windows' error 5: no right; 32, 33: a file another program holds
                code = getattr(error, 'winerror', None)
                if code in (32, 33):
                    raise SystemExit(IN_USE.format(game=game, shop=shop.manager() if shop.HERE == shop.GOG else 'Steam')) from None
                if code in (5, None):
                    raise SystemExit(NO_RIGHT.format(game=game)) from None
                raise
            except OSError as error:
                refuse_without_links(game, log, error)
                raise
    if far is not None:
        fardrive.lay_files(game, view, far, log)
    extensions = view / 'extensions'
    extensions.mkdir()
    listed, unknown = [], [name.strip() for name in os.environ.get(TEST_NOT_LOADED_ENV, '').split(',')]
    for dlc in sorted((game / 'extensions').glob('ego_dlc_*')) if (game / 'extensions').is_dir() else []:
        if not dlc.is_dir() or dlc.name in NOT_IN_VIEWS:
            continue
        if dlc.name in unknown and dlc.name not in leave_out:
            (extensions / dlc.name).mkdir()
            (extensions / dlc.name / 'content.xml').write_text(NOT_LOADED_CONTENT, encoding='utf-8')
        elif dlc.name not in leave_out:
            junction(dlc, extensions / dlc.name)
        elif dlc.name in turned_off and (dlc / 'content.xml').is_file():
            listed.append(dlc.name)
            (extensions / dlc.name).mkdir()
            for name in ('content.xml', 'content.xml.sig'):
                if (dlc / name).is_file():
                    shutil.copyfile(dlc / name, extensions / dlc.name / name)
    if listed:
        from . import dlcs
        (view / dlcs.OFF_LIST).write_text('\n'.join(listed) + '\n', encoding='utf-8')
    for name, source in extra_links(game):
        if not (source / 'content.xml').is_file():
            raise SystemExit(f'{EXTRA_ENV} / the game\'s mods: {source} has no content.xml')
        junction(source, extensions / name)
    if os.environ.get(nocard.ENV):   # a server without a graphics card
        log(f'{view}: X4 draws nothing here ({", ".join(nocard.lay(view))} of X4 Online beside it)')
    if far is not None:
        fardrive.lay_library(view)
    return view


# Test only (SWI test, 3 Dec 2026): third-party content extensions a test session runs beside the official DLCs, named by
# their folder under the installation's extensions/ (X4LS_EXTRA_EXTENSIONS=starwarsmod_m1) or by an absolute path to the
# folder, and the test universe of X4LS_UNIVERSE (universe.py: x4ls --universe tiny|small). Each view links them and each
# profile enables them by their content.xml id. Every client of a session must name the same ones. Unset: none, as
# before (third-party mods of the installation are never linked).
EXTRA_ENV = 'X4LS_EXTRA_EXTENSIONS'


def extra_links(game):
    """[(folder name in a view's extensions/, folder)] of the extra extensions for an installation: X4LS_EXTRA_EXTENSIONS's,
    the test universe's (X4LS_UNIVERSE), then the mods of the game this launcher hosts or joins (mods.py, X4LS_GAME_MODS:
    a Workshop item's folder is named ws_<id> in the view, as X4 names it), each name once."""
    from . import mods, universe
    out = {}
    for name in [n.strip() for n in os.environ.get(EXTRA_ENV, '').split(',') if n.strip()] + universe.folders():
        path = Path(name) if os.path.isabs(name) else Path(game) / 'extensions' / name
        out.setdefault(path.name, path)
    for name, path in mods.links():
        out.setdefault(name, path)
    return list(out.items())


def extra_sources(game):
    """The extra extension folders (absolute paths) for an installation (extra_links' folders)."""
    return [path for _, path in extra_links(game)]


def extra_folders():
    """The folder names the extra extensions have in a view's extensions/ (extra_links' names)."""
    from . import mods, universe
    names = [n.strip() for n in os.environ.get(EXTRA_ENV, '').split(',') if n.strip()] + universe.folders()
    return list(dict.fromkeys([Path(n).name for n in names] + [name for name, _ in mods.links()]))


def extension_id(folder):
    """The id attribute of an extension's content.xml (X4 names an extension by it in a profile's content.xml)."""
    with open(Path(folder) / 'content.xml', 'rb') as content:
        head = content.read(_CONTENT_HEAD_BYTES).decode('utf-8', 'replace')
    tag = re.search(r'<content\b[^>]*>', head)
    return (_attributes(tag.group(0)).get('id') if tag else None) or Path(folder).name


def turned_off(folder):
    """The packs a view has by name only (create_view's turned_off); () for every other folder."""
    from . import dlcs
    try:
        return dlcs.clean((Path(folder) / dlcs.OFF_LIST).read_text(encoding='utf-8').split())
    except OSError:
        return ()


def dlc_ids(view):
    """The extension ids a client's profile enables: the official DLCs of its view, then the extra ones (EXTRA_ENV)."""
    off = turned_off(view)
    ids = sorted(p.name for p in (Path(view) / 'extensions').glob('ego_dlc_*')
                 if p.name not in NOT_IN_VIEWS and p.name not in off)
    for folder in extra_folders():   # its content.xml id, and its folder name when that differs (SWI: 'SW Interworlds',
        if (Path(view) / 'extensions' / folder / 'content.xml').is_file():   # starwarsmod_m1): an id X4 does not know is ignored
            ids += list(dict.fromkeys([extension_id(Path(view) / 'extensions' / folder), folder]))
    return ids


# Official extensions no client runs, whatever the PC has installed (each view leaves them out and each profile turns them
# off, profile.content_xml): Ventures (ego_dlc_ventures, X4's online "Multiverse" seasons) is no part of a session's world
# (X4 writes it into a save's <history>, never its <patches>, so neither the DLC check nor the joiner can see that the host
# ran it), it is installed on some PCs only, and what it loads is that PC's alone. Live 1 Dec 2026: two 0.23.0 games
# between a PC that ran Ventures (the session save it made names ego_dlc_ventures 127 in its history) and one without it
# were apart from the first step on, with either PC hosting; two PCs without it agree on that session's first step.
#
# X4LS_DLC_OFF (comma separated DLC ids, e.g. ego_dlc_mini_01,ego_dlc_mini_02) leaves more DLCs out the same way: a
# player who has the Hyperion and Envoy packs plays with a friend who has not (3 Dec 2026). Every player whose PC has a
# DLC the others lack sets it before the helper or x4ls starts; the host's session is then made without them.
DLC_OFF_ENV = 'X4LS_DLC_OFF'
NEVER_RUN = frozenset({'ego_dlc_ventures'})   # off on every PC: no part of any session's world
NOT_IN_VIEWS = frozenset(NEVER_RUN | {name.strip() for name in os.environ.get(DLC_OFF_ENV, '').split(',')
                                      if name.strip().startswith('ego_dlc_')})


# The official DLCs a session's world was made with, and the ones this PC would run. A client's view links every
# ego_dlc_* folder of its installation and its profile enables all of them (profile.prepare), so the DLCs installed on a
# PC are the ones its X4 runs. A joiner whose set differs from the host's runs another world from the first tick: X4
# adds a DLC's content to a save that lacks it and drops what a missing one brought.
DLC_PREFIX = 'ego_dlc_'
_ATTRIBUTE = re.compile(r'\b([a-z]+)="([^"]*)"')
_CONTENT_HEAD_BYTES = 8192
_SAVE_HEAD_CHARS = 1 << 20


def _attributes(tag):
    return dict(_ATTRIBUTE.findall(tag))


def installed_dlcs(game):
    """{DLC id: version} of the official DLCs in the installation (the version attribute of each one's content.xml, ''
    when it has none). A folder without a content.xml (a DLC Steam took out) is no extension to X4 and not counted.
    {} without an extensions folder."""
    extensions = Path(game) / 'extensions'
    off = turned_off(game)
    found = {}
    for folder in sorted(extensions.glob(DLC_PREFIX + '*')) if extensions.is_dir() else []:
        if folder.name in NOT_IN_VIEWS or folder.name in off:   # never run by a client (create_view), or by this one
            continue
        try:
            with open(folder / 'content.xml', 'rb') as content:
                head = content.read(_CONTENT_HEAD_BYTES).decode('utf-8', 'replace')
        except OSError:
            continue
        tag = re.search(r'<content\b[^>]*>', head)
        found[folder.name] = _attributes(tag.group(0)).get('version', '') if tag else ''
    return found


def save_head(save):
    """The first MB of an X4 save (gzip or plain XML) as text, or None when the file is no X4 save."""
    save = Path(save)
    try:
        with open(save, 'rb') as raw:
            magic = raw.read(2)
        opener = gzip.open if magic == b'\x1f\x8b' else open
        with opener(save, 'rb') as source:
            head = source.read(_SAVE_HEAD_CHARS).decode('utf-8', 'replace')
    except (OSError, EOFError, zlib.error):
        return None
    return head if '<savegame' in head[:4096] else None


def save_dlcs(save):
    """{DLC id: version} of the official DLCs a save was made with: the <patch> rows of its <patches> header before the
    <history> X4 keeps there (a DLC once used and later disabled is only in the history). {} when the save's <info> is
    whole and holds no <patches>: X4 writes none for a world of the base game (24 Dec: read as 'unknown',
    a joiner with all seven DLCs entered such a game and was in another world from step 1). None when the file is not an
    X4 save (gzip or plain XML) or its header does not end in the first MB. A DLC this PC leaves out by X4LS_DLC_OFF is
    still the save's (16 Dec, an outside reading, issue #10: dropped here too, a joiner with Kingdom End off joined a save
    made with it and loaded another world); only Ventures (NEVER_RUN) is no DLC of a session's world."""
    head = save_head(save)
    start = head.find('<patches') if head else -1
    if start < 0:
        return {} if head and '</info>' in head else None
    end = min(i for i in (head.find('<history', start), head.find('</patches>', start), len(head)) if i >= 0)
    rows = {}
    for tag in re.findall(r'<patch\b[^>]*>', head[start:end]):
        values = _attributes(tag)
        name = values.get('extension', '')
        if name.startswith(DLC_PREFIX) and name not in NEVER_RUN:
            rows[name] = values.get('version', '')
    return rows


DLC_NAMES = {'ego_dlc_split': 'Split Vendetta', 'ego_dlc_terran': 'Cradle of Humanity', 'ego_dlc_pirate': 'Tides of Avarice',
             'ego_dlc_boron': 'Kingdom End', 'ego_dlc_timelines': 'Timelines', 'ego_dlc_mini_01': 'Hyperion Pack',
             'ego_dlc_mini_02': 'Envoy Pack', 'ego_dlc_ventures': 'Ventures'}


def dlc_names(ids):
    """The DLCs' shop names for a player's message ('Kingdom End, Timelines'); an unknown id as it is."""
    return ', '.join(DLC_NAMES.get(name, name) for name in ids)


def dlc_mismatch(save_rows, installed):
    """(missing, extra, other_version): the DLC ids a save uses that are not installed, the ones installed that the save
    does not use, and the ones whose versions differ (only when both name a version). All empty when they agree."""
    missing = sorted(set(save_rows) - set(installed))
    extra = sorted(set(installed) - set(save_rows))
    other = sorted(name for name in set(save_rows) & set(installed)
                   if save_rows[name] and installed[name] and save_rows[name] != installed[name])
    return missing, extra, other


# DLCs taken into an older game, once (26 Dec 2026, a player's question: 'can our running game get the Hyperion and Envoy
# packs?'). X4 can do it, its load makes what the DLC brings, but not alike on two PCs (leave_out_for, 4 Dec). So ONE X4 does
# it: x4ls continue --add-dlc writes this file beside the session's save, that session is played by player 1's PC alone, the
# other places empty (session.run refuses more), and saves; every player continues from THAT save, whose own header names the
# DLCs then, so nothing is made at a load any more. The older save stays as it is: it was only read.
ADD_FILE = 'dlc-add.json'
ADDABLE = ('ego_dlc_mini_01', 'ego_dlc_mini_02')   # the others bring sectors, stories and starts, and no game has shown one in an old world
ADD_ALONE = ('This game takes new DLC in: only one X4 may play it, the other places stay empty. Save it, then everybody '
             'continues from the new save.')


def added_dlcs(save):
    """The DLC ids the session of `save` takes in (ADD_FILE beside it), sorted; () for every other session."""
    if not save:
        return ()
    try:
        data = json.loads(Path(save).with_name(ADD_FILE).read_text(encoding='utf-8'))
    except FileNotFoundError:
        return ()
    except (OSError, ValueError) as error:
        raise SystemExit(f'{Path(save).with_name(ADD_FILE)} cannot be read ({error}): continue the older save again') from None
    names = data.get('dlcs') if isinstance(data, dict) else None
    if not isinstance(names, list) or not names or not all(isinstance(name, str) and name.startswith(DLC_PREFIX) for name in names):
        raise SystemExit(f'{Path(save).with_name(ADD_FILE)} names no DLC: continue the older save again')
    return tuple(sorted(set(names)))


def add_refusal(save, names):
    """Why the DLCs `names` cannot be taken into the world of `save` (None: they can, as far as the save says)."""
    others = sorted(set(names) - set(ADDABLE))
    if others or not names:
        return f'{dlc_names(others) or "nothing"} cannot be added to a game, only {dlc_names(ADDABLE)}'
    used = save_dlcs(save)
    if used is None:
        return f'{Path(save).name} does not say which DLC it was made with'
    there = sorted(set(names) & set(used))
    return f'{Path(save).name} has {dlc_names(there)} already' if there else None


def leave_out_for(save, game, log=print):
    """The installed official DLCs the clients of a session from `save` leave out of their views (create_view's
    leave_out): the ones the save was not made with. X4 adds a DLC's content to a save that lacks it while it loads, and
    that content's first state depends on each PC's load: live 4 Dec 2026, a continue of a 3 Dec game saved with
    X4LS_DLC_OFF=ego_dlc_mini_01,ego_dlc_mini_02, loaded where both are installed, made their sectors at the load, and a
    Paranid station under construction there had 47, 39 or 27 of its modules' turrets and shields at the first step,
    so the clients were apart from tick 1. Left out, every client loads the save as it was made. SystemExit when the
    save uses an official DLC this PC does not run (X4 would drop what that DLC brought: another world too). () when
    the file is no X4 save or names no DLCs. A session that takes DLCs in (added_dlcs) runs them too."""
    used, name = save_dlcs(save) if save else None, Path(save).name if save else ''
    added = added_dlcs(save)
    if added:
        installed = installed_dlcs(game)
        if used is None or set(added) - set(installed):
            raise SystemExit(f'{name}: {dlc_names(added)} cannot be taken in: '
                             + ('the save names no DLC' if used is None else 'this PC does not run all of them'))
        log(f'{name}: this X4 takes {dlc_names(added)} into the world, alone: save it, then everybody continues from the new save')
        used = {**used, **{dlc: installed[dlc] for dlc in added}}
    return leave_out_used(used, game, name, log)


def leave_out_used(used, game, name, log=print):
    """leave_out_for with the session's DLCs given ({DLC id: version}, a play recipe's 'dlcs'; None: unknown, nothing left
    out). An early hot joiner starts X4 before the join save exists (a stand-in file, hotjoin.EarlyJoin): it takes the
    session's set from the host overlay's recipe. Run d7, 5 Dec 2026: without it the joiner ran ego_dlc_mini_01 and
    _mini_02, which the session's save was made without, and its load made their two clusters and ten story NPCs (358
    objects the session did not have, the digest apart from the first tick)."""
    if used is None:
        return ()
    missing, extra, _ = dlc_mismatch(used, installed_dlcs(game))
    if missing:
        raise SystemExit(f'{name} was made with DLC this PC does not run: {dlc_names(missing)} (installed? '
                         f'left out by {DLC_OFF_ENV}?); X4 would load it without them, another world')
    if extra:
        log(f'{name} was made without {dlc_names(extra)}: this session\'s X4 leave them out')
    return tuple(extra)


def is_link_or_reparse(path):
    """True for a symbolic link and, on Windows, for any reparse point (a junction is one). Path.is_junction is new in
    Python 3.12 and is_symlink is False for a junction: on 3.10 and 3.11 a view's junction would look like a plain folder,
    and removing the view would delete the game's files through it. The file attributes say it on every version."""
    try:
        info = os.lstat(path)
    except FileNotFoundError:
        return False
    if stat.S_ISLNK(info.st_mode):
        return True
    if os.name == 'nt':
        attributes = getattr(info, 'st_file_attributes', None)
        if not isinstance(attributes, int):
            raise OSError(f'cannot read the reparse attributes of {path}')
        return bool(attributes & stat.FILE_ATTRIBUTE_REPARSE_POINT)
    return False


def _unlink_link(entry):
    """Remove the link itself: a directory link or junction with rmdir on Windows, anything else with unlink."""
    if os.name == 'nt' and os.path.isdir(entry):
        os.rmdir(entry)
    else:
        os.unlink(entry)


HELD = '.held'   # beside the views: files of removed views that another view's X4 still has loaded (_set_aside)


def _set_aside(view):
    """What _remove_owned does with a file Windows will not delete. All views link the files of one X4, so while an X4 of
    another view runs (x4ls server beside the own game, a second window), its loaded libraries cannot be deleted here either,
    28 Dec: the launcher of the second one fell over it at its game's end. Such a file may be renamed: it goes to HELD, which
    the next removal and the next new view empty. False: no other X4 runs, so an X4 of this view may be the reason, and the
    view stays."""
    others = []

    def aside(entry):
        if not others:
            running = x4_executables()
            others.append(bool(running) and not view_holders(view, running))
        if others[0]:
            held = view.parent / HELD
            held.mkdir(exist_ok=True)
            os.replace(entry, held / uuid.uuid4().hex)
        return others[0]
    return aside


def empty_held(lanes):
    """Delete what no X4 has loaded any more of the files set aside in this folder of views."""
    held = Path(lanes) / HELD
    if is_link_or_reparse(held) or not held.is_dir():
        return
    for entry in held.iterdir():
        try:
            os.unlink(entry)
        except OSError:
            pass
    try:
        held.rmdir()
    except OSError:
        pass


def _remove_owned(path, aside=None):
    """Delete a folder the launcher created; links inside are unlinked, never entered. The view's marker goes last, so what is
    left of a view when a file in it cannot be deleted (an X4 that still holds it) is a view and can be removed later."""
    for entry in sorted(path.iterdir(), key=lambda e: e.name == MARKER):
        if is_link_or_reparse(entry):
            _unlink_link(entry)
        elif entry.is_dir():
            _remove_owned(entry, aside)
        else:
            try:
                os.unlink(entry)
            except PermissionError:
                try:
                    os.chmod(entry, stat.S_IWRITE)
                except OSError:
                    pass
                try:
                    os.unlink(entry)
                except PermissionError:
                    if aside is None or not aside(entry):
                        raise
    os.rmdir(path)


def x4_executables():
    """[(pid, executable path)] of every running X4.exe on this PC (Windows: Win32_Process; elsewhere /proc's exe link)."""
    found = []
    try:
        if os.name == 'nt':
            known = wineplat.listed({'x4.exe'})
            if known is not None:
                return [(pid, path) for pid, _name, path, _command in known if path]
            out = wineplat.asked(['powershell', '-NoProfile', '-Command',
                                  "Get-CimInstance Win32_Process -Filter \"Name='X4.exe'\" | ForEach-Object { '{0}|{1}' -f $_.ProcessId, $_.ExecutablePath }"]) or ''
            for line in out.splitlines():
                pid, _, path = line.partition('|')
                if pid.strip().isdigit() and path.strip():
                    found.append((int(pid), path.strip()))
        else:
            for entry in Path('/proc').iterdir():
                if entry.name.isdigit():
                    try:
                        exe = os.readlink(entry / 'exe')
                    except OSError:
                        continue
                    if os.path.basename(exe) in ('X4.exe', 'X4'):
                        found.append((int(entry.name), exe))
    except (OSError, subprocess.SubprocessError):
        pass
    return found


def view_holders(view, running=None):
    """pids of running X4 processes started from inside this view (another session's game: a lobby must not remove its
    view, 5 Dec: a second joiner's lobby on lane 2 removed the view of the first joiner's live game). running: the
    [(pid, path)] list to look in (default x4_executables())."""
    base = os.path.normcase(os.path.abspath(str(view))).rstrip('\\/') + os.sep
    return [pid for pid, path in (x4_executables() if running is None else running)
            if os.path.normcase(os.path.abspath(path)).startswith(base)]


def remove_view_unless_held(view, log=print, running=None):
    """remove_view, unless a running X4 holds the view (view_holders): then it stays and the log says so. True: removed."""
    holders = view_holders(view, running)
    if holders:
        log(f'{view} is in use by a running X4 (pid {", ".join(map(str, holders))}) of another session: left as it is')
        return False
    remove_view(view)
    return True


def remove_view(view):
    view = Path(view)
    if is_link_or_reparse(view):
        raise SystemExit(f'{view} is a link; refusing to delete')
    if not (view / MARKER).is_file():
        raise SystemExit(f'{view} is not an x4ls view; refusing to delete')
    kept = (view / MARKER).read_bytes()
    empty_held(view.parent)
    try:
        _remove_owned(view, _set_aside(view))
    except OSError:
        if view.is_dir() and not (view / MARKER).exists():   # only the folder itself is held (an X4's working folder)
            (view / MARKER).write_bytes(kept)
        raise
