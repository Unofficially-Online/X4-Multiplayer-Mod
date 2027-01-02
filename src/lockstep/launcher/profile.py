"""Disposable X4 profiles (-personalfolderid) for launcher clients.

Only the ids in PROFILES are ever written; anything else, including the player's
own Steam-id profile, is refused. A client profile is wiped before each session
so no world, autosave or setting carries over; only what a player saved there by
X4's own save menu, in a game of his own, stays (own_saves). A profile that a running X4 was
started with is never wiped: it belongs to another session on this PC.
"""
import gzip
import html
import json
import os
import re
import stat
import subprocess
import sys
import time
from pathlib import Path
import shutil

from . import game, report, wineplat
from .modname import MOD_NAME, NAMES

ALL_PROFILES = (45850, 45851, 45853, 45854, 45855, 45856, 45857, 45858, 45859, 45860, 45861, 45862,
                45863, 45864, 45865, 45866, 45867, 45868, 45869, 45870)
# A second session on the same PC beside a running one takes its profiles from further down the list: the environment
# variable X4LS_FIRST_PROFILE is the index its client 1 starts at (2: clients 1 and 2 use 45853 and 45854). 45859..45862
# (indexes 8..11) and 45863..45870 (12..19, 3 Dec) are for a test PC that runs many clients at once
# (docs/LAUNCHER.md "other Windows PCs"). Another session's X4 counts as a launcher client by any launcher profile id
# (ownsettings.ours: 45800..45899), not only these: a slot added later never stops an older checkout's sessions.
FIRST_PROFILE = max(0, min(len(ALL_PROFILES) - 1, int(os.environ.get('X4LS_FIRST_PROFILE', '0') or 0)))
PROFILES = ALL_PROFILES[FIRST_PROFILE:] + ALL_PROFILES[:FIRST_PROFILE]
PLAYER_PROFILE = PROFILES[0]
CAPTURE_PROFILE = 45841  # tools/dev/native_gate_snapshot.lua only saves inside .../45841/save
SNAPSHOT_SLOT = 'save_009.xml.gz'
OWN_SAVES = re.compile(r'(?:save_\d{3}|quicksave|autosave_\d{2})\.xml\.gz')   # the names of X4's own save menu
# (saves.save_description, the probe's and the capture's SaveGame, the library's own saves: a join's or resync's and the timed ones;
# the mod's own name stands before ': ', in saves of older versions the old one)
SESSION_NAMES = (*(f'{name}: ' for name in NAMES), 'X4 game', 'Native lockstep ', 'MP join ', 'MP save ')
SAVES_NOTE = 'x4lan-saves.json'   # in a player's profile: the files of save/ as the launcher left them (note_saves)


def documents_folder():
    """The Windows Documents folder as X4 sees it: the known folder FOLDERID_Documents, which may be redirected (OneDrive's
    folder backup moves it to %USERPROFILE%\\OneDrive\\Documents, and X4's profiles move with it); %USERPROFILE%\\Documents
    when the shell cannot be asked; off Windows (tests, the Linux tools) the home folder's Documents."""
    return known_documents() or Path(os.environ.get('USERPROFILE') or Path.home()) / 'Documents'


def known_documents():
    """FOLDERID_Documents from the shell (SHGetKnownFolderPath), None off Windows or when the shell has no answer."""
    if os.name == 'nt':
        try:
            import ctypes
            import uuid
            guid = (ctypes.c_ubyte * 16).from_buffer_copy(uuid.UUID('{FDD39AD0-238F-46AF-ADB4-6C85480369C7}').bytes_le)
            path = ctypes.c_wchar_p()
            if ctypes.windll.shell32.SHGetKnownFolderPath(ctypes.byref(guid), 0, None, ctypes.byref(path)) == 0:
                try:
                    if path.value:
                        return Path(path.value)
                finally:
                    ctypes.windll.ole32.CoTaskMemFree(path)
        except (OSError, AttributeError, ValueError):
            pass
    return None


class ProfileFolderError(SystemExit):
    """Windows' Documents folder (where X4 reads and writes its profiles) is missing, broken or unwritable."""


def is_onedrive_path(path):
    """True when `path` lies inside a OneDrive folder ('OneDrive', 'OneDrive - ...')."""
    return any(part.lower().startswith('onedrive') for part in Path(path).parts)


def _error_detail(error):
    if error is None:
        return 'folder does not exist'
    winerror = getattr(error, 'winerror', None)
    text = getattr(error, 'strerror', None) or str(error)
    if winerror is not None:
        return f'WinError {winerror}: {text}'
    return text


def profile_folder_error(path, error=None):
    """Plain-English explanation when Windows' Documents / X4 profile folder cannot be accessed or created.
    X4.exe itself calls SHGetKnownFolderPath(FOLDERID_Documents) directly (with no CLI override and no fallback to
    %USERPROFILE%\\Documents), so a broken OneDrive Documents folder must be fixed in Windows rather than silently
    redirected here."""
    detail = _error_detail(error)
    if is_onedrive_path(path):
        return (
            f"Cannot access X4's multiplayer profile folder at {path} ({detail}). "
            "Windows' Documents folder is pointing to a OneDrive folder that no longer exists or cannot be written to "
            "(X4 itself reads Windows' Documents folder directly). "
            "Open File Explorer, right-click Documents -> Properties -> Location -> Restore Default "
            f"(or turn off Documents backup in OneDrive; if Windows Security Controlled folder access is on, allow {MOD_NAME}), "
            "then try again."
        )
    return (
        f"Cannot access X4's multiplayer profile folder at {path} ({detail}). "
        "X4 stores its profiles in Windows' Documents folder. "
        "Check that the folder exists and is writable; if Windows Security -> Ransomware protection -> "
        f"Controlled folder access is turned on, allow {MOD_NAME} (or turn it off), then try again."
    )


def check_documents():
    """Verify Windows' Documents folder is present and readable before preparing a profile (or in `x4ls doctor`).
    Raises ProfileFolderError (a SystemExit) when FOLDERID_Documents points to a deleted or broken OneDrive folder."""
    if os.name != 'nt':
        return
    docs = documents_folder()
    try:
        if not docs.is_dir():
            raise ProfileFolderError(profile_folder_error(docs))
        with os.scandir(docs) as entries:
            next(entries, None)
    except ProfileFolderError:
        raise
    except OSError as error:
        raise ProfileFolderError(profile_folder_error(docs, error)) from error
    x4_dir = documents()
    try:
        os.lstat(x4_dir)
    except FileNotFoundError:
        return   # Egosoft\X4 not created yet (X4 has not been run yet): prepare() will create it
    except OSError as error:
        raise ProfileFolderError(profile_folder_error(x4_dir, error)) from error
    try:
        with os.scandir(x4_dir) as entries:
            next(entries, None)
    except OSError as error:
        raise ProfileFolderError(profile_folder_error(x4_dir, error)) from error


def documents():
    return documents_folder() / 'Egosoft/X4'


def profile_dir(profile, root=None):
    if profile not in (*PROFILES, CAPTURE_PROFILE):
        raise SystemExit(f'profile {profile} is not a disposable launcher profile')
    path = (Path(root) if root else documents()) / str(profile)
    try:
        if game.is_link_or_reparse(path):
            raise SystemExit(f'{path} is a link; refusing')
    except OSError as error:
        raise ProfileFolderError(profile_folder_error(path, error)) from error
    return path


# Render-only settings turned down for unattended soaks (--fast): more frames per second means more
# admitted ticks per second. Detail distances (lodfactor, effectdistance) stay at 1.0: effectdistance decides which effect
# objects the simulation creates (ownsettings.SESSION_CONFIG), lodfactor only the drawn detail; both
# change what the simulation does; every client gets identical settings either way.
FAST = {'gfxquality': 0, 'shaderquality': 0, 'shadows': 0, 'softshadows': 'false', 'ssao': 0, 'glow': 0, 'uiglow': 0,
        'distortion': 'false', 'ssr': 'false', 'texturequality': 'low', 'chromaticaberration': 'false', 'volumetric': 0,
        'pom': 'off', 'envmapprobes': 'low', 'frameratelimit': 'false', 'presentmode': 'immediate', 'nosound': 'true'}


def config_xml(width, height, fast=False, borderless=False):
    """borderless: X4's borderless window (it fills the screen and cannot be resized: a resize reloads X4's UI).
    X4's own option "confine mouse" is off: a test client that has the focus does not keep the cursor inside its window."""
    extra = ''.join(f'<{k}>{v}</{k}>' for k, v in FAST.items()) if fast else ''
    # stopshipinmenu: off, X4's own default being on: a menu does not stop a player's ship or end its travel mode (0.24
    # report, 1 Dec: a player who plays with it off saw the map end its travel drive). Each player's own since 25 Dec: who
    # turns it over in a multiplayer game keeps that (ownsettings.MULTIPLAYER_ONLY).
    # speaktargetname: off (X4's default is on). The ship computer's reading of a new target's name is a spoken line,
    # simulation state, and X4 queues it only on a PC whose own input steers by mouse (input +0x9053): on the other PCs
    # it is not there (the session split at tick 16095). ownsettings.FORCED the same.
    # orderqueue: 'keep' (what X4's interaction menu does while it is unset): without the element X4's map asks its
    # question about queued orders at every opening of every new profile (13 Dec, the owner: "the priority order popup
    # keeps showing"). A player's own answer replaces it (ownsettings.FORMER_SESSION_CONFIG).
    return ('<?xml version="1.0"?><root><autosave>false</autosave><uisafemode>false</uisafemode><stopshipinmenu>false</stopshipinmenu>'
            '<speaktargetname>false</speaktargetname><orderqueue>keep</orderqueue>'
            f'<fullscreen>false</fullscreen><borderless>{"true" if borderless else "false"}</borderless><res_width>{width}</res_width>'
            f'<res_height>{height}</res_height><antialiasing>0</antialiasing><vsync>false</vsync><confinemouse>false</confinemouse>{extra}</root>\n')


def client_settings(spec, client):
    """X4LS_CLIENT_CONFIG (test only): 'K:key=value,key=value;K2:...' gives client K its own X4 settings, as a person on
    another PC has (resolution, detail distances, graphics quality). [] when the client has none."""
    items = []
    for part in (spec or '').split(';'):
        head, _, body = part.partition(':')
        if head.strip().isdigit() and int(head) == client:
            for pair in body.split(','):
                key, _, value = pair.partition('=')
                if not re.fullmatch(r'[a-z_]+', key.strip()) or not re.fullmatch(r'[\w.\-]+', value.strip()):
                    raise SystemExit(f'X4LS_CLIENT_CONFIG: bad setting {pair!r}')
                items.append((key.strip(), value.strip()))
    return items


def test_own_profile(spec, client):
    """X4LS_TEST_OWN_PROFILE (test only): a folder every test client imports its settings from as a player's start does
    (ownsettings.py), or 'K=DIR;K2=DIR2' per client. None for a client without one: test clients import nothing."""
    for part in (spec or '').split(';'):
        head, sep, body = part.partition('=')
        if sep and head.strip().isdigit():
            if int(head) == client:
                return body.strip() or None
        elif part.strip():
            return part.strip()
    return None


def with_settings(text, items):
    """config.xml text with each (key, value): an element replaced where it is, else added before </root>."""
    for key, value in items:
        element = f'<{key}>{value}</{key}>'
        text, n = re.subn(rf'<{key}>[^<]*</{key}>', element, text)
        if not n:
            text = text.replace('</root>', element + '</root>')
    return text


def content_xml(extension_ids, disabled=()):
    """The profile's extensions: the given ones on, and the official ones no client runs off (game.NOT_IN_VIEWS plus
    any session-specific `disabled` DLCs left out of the view: X4 turns on an extension its content.xml does not name,
    wherever X4 finds it)."""
    from .game import NOT_IN_VIEWS
    off = set(NOT_IN_VIEWS) | {str(name) for name in (disabled or ()) if name}
    rows = ''.join(f'<extension id="{attribute(name)}" enabled="true" />' for name in extension_ids if name not in off)
    rows += ''.join(f'<extension id="{attribute(name)}" enabled="false" />' for name in sorted(off))
    return f'<?xml version="1.0"?><content>{rows}</content>\n'


def attribute(text):
    """An extension id as an XML attribute value: a mod's id may hold any character (an id read from its content.xml is
    still escaped there, and stays as it is; a bare '&', '<' or '"' is escaped). The ids of X4 and its DLCs are plain."""
    text = re.sub(r'&(?!(?:amp|lt|gt|quot|apos|#[0-9]+|#x[0-9a-fA-F]+);)', '&amp;', str(text))
    return text.replace('<', '&lt;').replace('>', '&gt;').replace('"', '&quot;')


PROFILE_ARGUMENT = re.compile(r'-personalfolderid\s+(\d+)')
X4_COMMAND = re.compile(r'(?i)\bX4(\.exe)?\b')


def running_profiles():
    """{profile id: pid} of every running X4 that was started with -personalfolderid (this PC's launcher clients, of
    any session and any checkout). An X4 without it is a person's own game and has no profile of ours."""
    found = {}
    try:
        if os.name == 'nt':
            known = wineplat.listed({'x4.exe'})
            if known is not None:
                rows = [(str(pid), command) for pid, _name, _path, command in known]
            else:
                out = wineplat.asked(['powershell', '-NoProfile', '-Command',
                                      "Get-CimInstance Win32_Process -Filter \"Name='X4.exe'\" | ForEach-Object { '{0}|{1}' -f $_.ProcessId, $_.CommandLine }"]) or ''
                rows = [line.partition('|')[::2] for line in out.splitlines()]
        else:
            rows = []
            for entry in Path('/proc').iterdir():
                if entry.name.isdigit():
                    try:
                        rows.append((entry.name, (entry / 'cmdline').read_bytes().replace(bytes(1), b' ').decode('utf-8', 'replace')))
                    except OSError:
                        pass
    except (OSError, subprocess.SubprocessError):
        return found
    for pid, command in rows:
        match = PROFILE_ARGUMENT.search(command)
        if match and pid.strip().isdigit() and X4_COMMAND.search(command):
            found[int(match.group(1))] = int(pid)
    return found


def refuse_in_use(profile):
    """Wiping the profile of a running client took its config, its arm file and its staged save away under it (two
    sessions on one PC that picked the same pair, 16 Nov). The session that comes second stops here instead."""
    pid = running_profiles().get(int(profile))
    if pid:
        raise SystemExit(f'profile {profile} is in use by a running X4 (pid {pid}): another session on this PC has it; '
                         'take other profiles (X4LS_FIRST_PROFILE) or end that session first')


def _writable_again(remove, path, _error):
    """shutil.rmtree's error handler: the entry is made writable and removed again. OneDrive marks the folders of a
    Documents it backs up read-only, and Windows refuses to remove a read-only folder ("Access is denied", the laptop's
    profiles of 23 Nov); a second refusal is raised as it is. The folder holding it too (where a folder without write
    access is what refuses the removal, as on Linux)."""
    for entry in (os.path.dirname(path), path):
        try:
            os.chmod(entry, os.stat(entry).st_mode | stat.S_IWRITE)
        except OSError:
            pass
    remove(path)


def remove_tree(path):
    """A profile folder and everything in it, read-only entries too."""
    if sys.version_info >= (3, 12):
        shutil.rmtree(path, onexc=_writable_again)
    else:
        shutil.rmtree(path, onerror=_writable_again)


# A file in a profile that another program holds open (12 Dec, a restarting resync on the second PC: the host's
# 'HostJob failed at starting': remove_tree raised WinError 32 on the profile's x4ls-c1.log, held by a log copier; on a
# player's PC an antivirus, a search indexer, an editor, or the last X4 not quite gone): the wipe is tried again for
# LOCKED_WAIT_S, then everything that can go goes and a file that stays locked is set aside, emptied or kept, said in one
# line each (locked_notes), and the start goes on. Only a locked file X4 or the gate would READ at the start (not one
# of KEPT_WHEN_LOCKED: logs and the gate's own dumps, which X4 never reads) that cannot even be set aside stops it.
LOCKED_WAIT_S = 5.0
LOCKED_EVERY_S = 0.5
KEPT_WHEN_LOCKED = ('*.log', '*.dmp', 'x4lan-census-*.txt', 'x4lan-*-ring.txt', 'x4lan-crash.txt')
locked_notes = []   # clear_profile(): one line per file of the last prepare that another program held


class ProfileLocked(OSError):
    """A file X4 reads at its start is held by another program and could not be set aside."""


def clear_profile(path, wait_s=None, sleep=time.sleep, remove=None, keep=None):
    """Empty a profile folder for prepare(): remove_tree, tried again every LOCKED_EVERY_S for wait_s seconds while a
    file in it is in use; then what can go goes and each file that stays locked is set aside (renamed), emptied (a log)
    or kept (locked_note). keep: files that stay on disk throughout both paths, a top-level one or some of one folder."""
    remove = remove or remove_tree
    keep = set() if keep is None else {keep} if isinstance(keep, Path) else set(keep)
    deadline = time.monotonic() + (LOCKED_WAIT_S if wait_s is None else wait_s)
    while True:
        try:
            if not keep:
                remove(path)
            else:
                folders = {kept.parent for kept in keep} - {path}
                entries = [e for folder in (path, *folders) for e in folder.iterdir()]
                for entry in entries:
                    if entry in keep or entry in folders:
                        continue
                    if entry.is_dir() and not entry.is_symlink():
                        remove(entry)
                    else:
                        try:
                            entry.unlink()
                        except PermissionError:
                            _writable_again(os.unlink, str(entry), None)
            return []
        except OSError:
            if not Path(path).exists():
                return []
            if time.monotonic() >= deadline:
                break
            sleep(LOCKED_EVERY_S)
    notes = []
    for root, dirs, files in os.walk(path, topdown=False):
        for name in files:
            entry = Path(root) / name
            if entry in keep:
                continue
            try:
                _writable_again(os.unlink, str(entry), None)
            except OSError:
                notes.append(locked_note(entry, Path(path)))
        for name in dirs:
            try:
                os.rmdir(Path(root) / name)
            except OSError:
                pass   # a kept file is in it
    return notes


def locked_note(entry, top):
    """A file that stays in use: set aside (renamed out of X4's way), else emptied when it is one X4 never reads (a log),
    else kept when it is one of KEPT_WHEN_LOCKED; else ProfileLocked. The line for the log."""
    rel = entry.relative_to(top).as_posix()
    harmless = any(entry.match(pattern) for pattern in KEPT_WHEN_LOCKED)
    aside = entry.with_name(f'{entry.name}.in-use-{int(time.time())}')
    try:
        os.replace(entry, aside)
        return f'profile: {rel} is in use by another program: set aside as {aside.name}; the session starts anyway'
    except OSError:
        pass
    if harmless:
        try:
            with open(entry, 'r+b') as handle:
                handle.truncate(0)
            return f'profile: {rel} is in use by another program: emptied; the session starts anyway'
        except OSError:
            return f'profile: {rel} is in use by another program: kept; the session starts anyway'
    raise ProfileLocked(f'{rel} in the X4 profile {top.name} is in use by another program (close it, then start again)')


# X4's own UI memory of a profile: which help windows were shown and dismissed (the map's "default behaviour / priority
# orders" help among them), menu layouts, map filters, "don't show again" ticks. UI only (no game state, nothing the
# session sets). A player's multiplayer profile keeps it from one prepare() to the next (it was wiped with the profile,
# so every new prepare, e.g. after each X4 Online install, showed those windows again, 9 Dec); a profile without one
# takes the player's own once (read only), as config.xml and the inputmaps.
UI_MEMORY = ('uidata.xml',)

# The player's saved ship loadouts (11 Dec, a player's 0.26.5.1 report "saved loadouts aren't working for player 2"):
# X4's "Save loadout" in the ship configuration menu (SaveLoadout2, source "local") writes loadouts.xml in the PROFILE
# folder at once, and X4 reads it once at its start (its library load); it is not part of a save. A multiplayer profile
# had none: the player's own loadouts were never listed in a multiplayer game, and one saved there went with the wipe at
# the next prepare (every new session, resync, rejoin), for every player. Now a player's multiplayer profile gets the own
# profile's loadouts (only read) and keeps those it made itself (entries whose id the own profile lacks; ids are
# "player_<save time>"), at every prepare. Local UI only: the menu lists them and fills its plan from one; Confirm sends
# the concrete plan as the AddBuildTask6 record, and the simulation looks loadouts up only by the ids that jobs and
# scripts name (never a player's), so players with different lists stay in sync. Known limits: an own loadout
# overwritten or deleted in multiplayer is the own profile's again at the next start (the own profile is never written).
LIBRARIES = ('loadouts.xml',)
STATION_PLANS = 'constructionplans.xml'
CUSTOM_STARTS_DIR = 'customgamestart'   # X4 Custom Game Start Editor saves (<profile>/customgamestart/*.xml(.gz))
CUSTOM_START_BYTES = 4 << 20            # matches customstarts.FILE_MAX_BYTES; larger files are skipped
CUSTOM_START_MAX_FILES = 128
LIBRARY_BYTES = 32 << 20     # a larger file is not taken
FIND_OWN = 'find'   # prepare(own=FIND_OWN): the player's own profile (ownsettings.own_profile), for the real profiles only
last_note = ''      # what the last prepare() imported (ownsettings.apply's note), for the caller's log


def own_source(own, root=None):
    """The folder prepare(own=...) imports from: a path as given; FIND_OWN the player's own profile, only for the real
    profiles (root None) and while X4LS_OWN_SETTINGS allows it; None for no import."""
    from . import ownsettings
    if own is None or not ownsettings.enabled():
        return None
    if own == FIND_OWN:
        return ownsettings.own_profile() if root is None else None
    return Path(own) if Path(own).is_dir() else None


speech_lines = 0   # prepare(): the spoken line lengths written into the last profile (speechlengths.py)
save_text = {}     # prepare() / stage(): the snapshot's written-out texts (savetext.copy's note)


def prepare(profile, extension_ids, width=1280, height=720, snapshot=None, root=None, fast=False, borderless=False, settings=(),
            own=None, game=None, language=None, disabled=()):
    """Fresh profile: windowed config, autosave and protected UI off, optional snapshot; settings: client_settings().
    The snapshot goes in with its written-out texts in this PC's language (savetext.py; language: X4's id, None: the
    game's lang.dat).
    own: a player path's own X4 profile (FIND_OWN: found, or a folder) whose window, graphics, sound and control settings
    are copied in (ownsettings.py); last_note says what came over. game: the game folder X4 runs from (a view): the table of
    spoken line lengths from its English text goes into the profile (speechlengths.py; speech_lines: its lines, 0 none)."""
    global last_note
    from . import dlcs, framegen, ownsettings
    path = profile_dir(profile, root)
    if root is None:
        refuse_in_use(profile)   # the real profiles only: a test's own folder has no X4 on it
        check_documents()
    source = own_source(own, root)
    # a DLC pack turned on or off on X4's own Extensions page in this profile is in its content.xml, which goes now
    presses = root is None and profile != CAPTURE_PROFILE and dlcs.counts(own)
    pressed = dlcs.look(profile) if presses else []
    # a player's start without an own profile keeps what the last multiplayer game set (ownsettings.keep_without_own)
    player = own is not None and ownsettings.enabled()
    try:
        path_is_dir = path.is_dir()
    except OSError as error:
        raise ProfileFolderError(profile_folder_error(path, error)) from error
    if source and path_is_dir:
        kept = ownsettings.remember(path, source)
    else:
        kept = ownsettings.remember_player(path) if player and path_is_dir else {}
    ui_memory = kept_ui_memory(path, source) if own is not None else {}
    options_note = keep_mod_options(path, source, ui_memory) if own is not None else ''
    libraries, library_notes = kept_libraries(path, source) if own is not None else ({}, [])
    held_off, held_words = framegen.kept_off(path) if player else ([], '')   # read before the last game's config.xml goes
    settings = held_off + list(settings)
    custom_starts = kept_custom_starts(path) if own is not None else {}
    # X4's station editor saves reusable layouts in this multiplayer profile, outside the game save.
    # Leave the player's file in place even if a restart fails halfway through. Never import plans
    # from a single-player profile or let one player's edits reach another profile.
    keep = multiplayer_plans(path) if own is not None else None
    if keep is not None:
        library_notes.append(f'{STATION_PLANS} (kept in multiplayer)')
    saves = own_saves(path) if own is not None else []
    if saves:
        library_notes.append(f"own saves kept={len(saves)} beyond_slot_10={sum(p.name > 'save_010.xml.gz' for p in saves if p.name[:5] == 'save_')}")
        keep = {*saves, *([keep] if keep is not None else [])}
    global locked_notes
    if presses:
        dlcs.made_anew(profile, done=False)
    try:
        locked_notes = clear_profile(path, keep=keep) if path.exists() else []
        (path / 'save').mkdir(parents=True, exist_ok=True)
        if own is not None:
            note_saves(path, *saves, first=True)
        (path / 'config.xml').write_text(with_settings(config_xml(width, height, fast, borderless), settings), encoding='utf-8')
        last_note = ''
        ownsettings.last_held = []
        if source:
            last_note = ownsettings.apply(path, source, kept, settings)
        elif player:
            last_note = ownsettings.keep_without_own(path, kept, settings)
        elif own is not None:
            last_note = 'own settings: none (X4LS_OWN_SETTINGS=0)'
        if held_off:
            framegen.wrote_off()
        if player and is_onedrive_path(path):
            # a cloud-synced Documents folder: two PCs of one account share this profile folder, and each start rewrites it
            last_note += '; the multiplayer profile is in a OneDrive folder'
        (path / 'content.xml').write_text(content_xml(extension_ids, disabled=disabled), encoding='utf-8')
        if presses:
            dlcs.made_anew(profile, done=True)
        for name, data in ui_memory.items():
            (path / name).write_bytes(data)
        for name, data in libraries.items():
            (path / name).write_bytes(data)
        if custom_starts:
            cs_dir = path / CUSTOM_STARTS_DIR
            cs_dir.mkdir(parents=True, exist_ok=True)
            for name, (data, mtime) in custom_starts.items():
                dst = cs_dir / name
                dst.write_bytes(data)
                try:
                    os.utime(dst, (mtime, mtime))
                except OSError:
                    pass
            library_notes.append(f'{CUSTOM_STARTS_DIR} ({len(custom_starts)} kept in multiplayer)')
    except ProfileLocked:
        raise
    except OSError as error:
        raise ProfileFolderError(profile_folder_error(path, error)) from error
    if pressed:
        library_notes.append(dlcs.told(pressed))
    if held_words:
        library_notes.append(held_words)
    if library_notes or locked_notes:
        last_note = '; '.join(filter(None, [*locked_notes, last_note] + library_notes))
    if options_note:
        last_note = '; '.join(filter(None, [last_note, options_note]))
    if snapshot:
        global save_text
        from . import savetext
        save_text = savetext.copy(snapshot, path / 'save' / SNAPSHOT_SLOT, game, language)
        note_saves(path, path / 'save' / SNAPSHOT_SLOT)
    global speech_lines
    speech_lines = 0
    if game is not None:
        from . import speechlengths
        speech_lines = speechlengths.write(path, game)
    return path


def multiplayer_plans(path):
    plans = path / STATION_PLANS
    if game.is_link_or_reparse(plans):
        raise ProfileLocked(f'{STATION_PLANS} in the multiplayer profile is a link')
    return plans if plans.is_file() else None


def kept_custom_starts(path):
    """{filename: (bytes, mtime)} of <path>/customgamestart/*.xml(.gz) saved inside this multiplayer profile.
    Never imports from a single-player profile or copies across players; skips symlinks and files over CUSTOM_START_BYTES."""
    folder = Path(path) / CUSTOM_STARTS_DIR
    if game.is_link_or_reparse(folder):
        raise ProfileLocked(f'{CUSTOM_STARTS_DIR} in the multiplayer profile is a link')
    if not folder.is_dir():
        return {}
    out = {}
    try:
        entries = sorted(folder.iterdir(), key=lambda p: p.name.lower())
    except OSError:
        return {}
    for entry in entries:
        if len(out) >= CUSTOM_START_MAX_FILES:
            break
        if not entry.name.lower().endswith(('.xml', '.xml.gz')):
            continue
        if game.is_link_or_reparse(entry) or not entry.is_file():
            continue
        try:
            st = entry.stat()
            if st.st_size > CUSTOM_START_BYTES:
                continue
            out[entry.name] = (entry.read_bytes(), st.st_mtime)
        except OSError:
            continue
    return out


def kept_ui_memory(path, source):
    """{name: bytes} of UI_MEMORY for a player's profile about to be made again: the profile's own (what its X4 wrote),
    else the player's own profile's (source, only read), else nothing."""
    out = {}
    for name in UI_MEMORY:
        for folder in (path, source):
            if folder is None:
                continue
            try:
                out[name] = (Path(folder) / name).read_bytes()
                break
            except OSError:
                continue
    return out


def keep_mod_options(path, source, ui_memory):
    """The player's own mod options into ui_memory (modoptions.py): never those a joined game left there. The note."""
    from . import modoptions
    data, state, note = modoptions.carry(path, source, ui_memory.get(modoptions.UI_DATA))
    if data is not None:
        ui_memory[modoptions.UI_DATA] = data
    if state is not None:
        ui_memory[modoptions.STATE] = state
    return note


def read_library(path):
    """A library file's bytes, None when it is missing, unreadable or larger than LIBRARY_BYTES."""
    try:
        if path.stat().st_size > LIBRARY_BYTES:
            return None
        return path.read_bytes()
    except OSError:
        return None


def library_entries(data):
    """(root tag, [(id, element)]) of a library file's bytes; None when they do not parse."""
    from xml.etree import ElementTree
    try:
        root = ElementTree.fromstring(data)
    except ElementTree.ParseError:
        return None
    return root.tag, [(child.get('id'), child) for child in root]


def merge_library(own, mp):
    """(bytes or None, own count, multiplayer count) of LIBRARIES' file: the own profile's file (own) unchanged with the
    multiplayer profile's (mp) entries whose id it lacks inserted before its closing tag, in the multiplayer file's
    order. A file that does not parse, or another root, leaves the other as it is."""
    from xml.etree import ElementTree
    own_entries = library_entries(own) if own is not None else None
    mp_entries = library_entries(mp) if mp is not None else None
    if own_entries is None:
        return (mp, 0, len(mp_entries[1])) if mp_entries is not None else (None, 0, 0)
    tag, entries = own_entries
    if mp_entries is None or mp_entries[0] != tag:
        return own, len(entries), 0
    ids = {entry_id for entry_id, _ in entries}
    extra = [element for entry_id, element in mp_entries[1] if entry_id and entry_id not in ids]
    if not extra:
        return own, len(entries), 0
    if not entries:
        return mp, 0, len(mp_entries[1])
    close = own.rfind(b'</' + tag.encode('utf-8'))
    if close < 0:
        return own, len(entries), 0
    text = b''
    for element in extra:
        element.tail = None
        text += b'  ' + ElementTree.tostring(element, encoding='unicode').encode('utf-8') + b'\n'
    start = own.rfind(b'\n', 0, close) + 1
    if own[start:close].strip():
        start = close           # the closing tag shares its line: insert right before it
        text = b'\n' + text
    return own[:start] + text + own[start:], len(entries), len(extra)


def kept_libraries(path, source):
    """({name: bytes}, notes) of LIBRARIES for a player's profile about to be made again: the own profile's entries
    (source, only read) with those made in multiplayer (the profile's own, path) after them. Notes give counts only."""
    out, notes = {}, []
    for name in LIBRARIES:
        own = read_library(Path(source) / name) if source is not None else None
        data, from_own, from_mp = merge_library(own, read_library(Path(path) / name))
        if data is not None:
            out[name] = data
            notes.append(f'{name} ({from_own} from the own profile, {from_mp} made in multiplayer)')
    return out, notes


def stage(profile, snapshot, root=None, game=None, language=None):
    """Put a save into the snapshot slot of a prepared profile (an early hot joiner: its X4 already waits in the start menu),
    its written-out texts in this PC's language when the game (the view) is given (savetext.py)."""
    global save_text
    from . import savetext
    slot = profile_dir(profile, root) / 'save' / SNAPSHOT_SLOT
    free_slot(slot)
    part = slot.with_name(slot.name + '.part')
    save_text = savetext.copy(snapshot, part, game, language)
    part.replace(slot)
    note_saves(slot.parent.parent, slot)
    return slot


def saves_note(path):
    """{name: [bytes, time], or None for a file that is the launcher's whatever it holds}; None without a note: no player's
    start made this profile (prepare's own)."""
    try:
        note = json.loads((path / SAVES_NOTE).read_text(encoding='utf-8'))
    except (OSError, ValueError):
        return None
    return note if isinstance(note, dict) else None


def note_saves(path, *files, first=False, ours=False):
    """These files of save/ are as the launcher left them now; ours: the launcher's, also what X4 will write there for it."""
    note = {} if first else saves_note(path)
    if note is None:
        return
    for file in files:
        if ours or file.is_file():
            now = None if ours else file.stat()
            note[file.name] = None if ours else [now.st_size, now.st_mtime_ns]
        else:
            note.pop(file.name, None)
    part = path / (SAVES_NOTE + '.part')
    part.write_text(json.dumps(note), encoding='utf-8')
    os.replace(part, path / SAVES_NOTE)


def by_x4(save):
    """True when X4 wrote this file of save/ and not the launcher; without a note: every one but the snapshot slot's."""
    note = saves_note(save.parent.parent)
    if note is None:
        return save.name != SNAPSHOT_SLOT
    left = note.get(save.name, ())
    now = save.stat()
    return left is not None and left != [now.st_size, now.st_mtime_ns]


def own_saves(path):
    """The saves a player made in this profile by X4's own save menu, in a game of his own (a session's are the launcher's and
    leave the folder: saves.py). One in the snapshot slot, which the sessions need, goes to the first free one."""
    folder = path / 'save'
    if not folder.is_dir() or game.is_link_or_reparse(folder):
        return []
    slot = folder / SNAPSHOT_SLOT
    if saves_note(path) is None and slot.is_file() and not of_a_session(slot):   # an older version's profile: no note yet
        note_saves(path, first=True)
    free_slot(slot)
    return sorted(p for p in folder.iterdir() if p.is_file() and p.name != SNAPSHOT_SLOT and OWN_SAVES.fullmatch(p.name))


def free_name(folder, last=999):
    """The first free file of X4's save menu (its slots 1 to 10 without the sessions'), then one beyond them: X4 lists that
    too, but not in the order of the slots. None beyond `last`."""
    names = (folder / f'save_{k:03d}.xml.gz' for k in range(1, last + 1))
    return next((p for p in names if p.name != SNAPSHOT_SLOT and not p.exists()), None)


def free_slot(slot):
    if slot.is_file() and by_x4(slot):
        os.replace(slot, free_name(slot.parent))


def of_a_session(save):
    """True when the name in this save's head is one the sessions' saves have, and not one a player gave it."""
    from . import saves
    try:
        with gzip.open(save, 'rb') as f:
            found = saves.SAVE_XML_NAME.search(f.read(1 << 16))
    except (OSError, EOFError, ValueError):
        return False
    return found is not None and html.unescape(found.group(2).decode('utf-8', 'replace')).startswith(SESSION_NAMES)


def bring_back(profile, runs, lane, root=None):
    """Until 28 Dec 2026 every start emptied the save folder: what the player had saved in a game of his own was only in the
    run folder of that day (collect). Once a PC those come back into free slots, the newest first and at most ten; nothing
    is written over, the copies stay where they are. (how many came back, how many are left), None when it was done."""
    runs, folder = Path(runs), profile_dir(profile, root) / 'save'
    done = runs / f'own-saves-{lane}.txt'
    if done.exists() or not runs.is_dir():
        return None
    def look(save):
        now = save.stat()
        return now.st_size, now.st_mtime_ns
    there = {look(p) for p in folder.iterdir() if p.is_file()}   # one that still stands there does not come twice
    found = [p for p in runs.glob(f'*-lobby{lane}/client{lane}*/*.xml.gz')
             if OWN_SAVES.fullmatch(p.name) and look(p) not in there and not of_a_session(p)]
    back = 0
    for save in sorted(found, key=lambda p: p.stat().st_mtime, reverse=True):
        free = folder / save.name
        if save.name == SNAPSHOT_SLOT or free.exists():
            free = free_name(folder, last=10)
        if free is None or shutil.disk_usage(folder).free < save.stat().st_size + (1 << 30):
            break
        part = free.with_name(free.name + '.part')
        shutil.copy2(save, part)
        os.replace(part, free)
        note_saves(folder.parent, free)
        back += 1
    done.write_text(f'{back} of {len(found)} came back\n', encoding='utf-8')
    return back, len(found) - back


def unstage(profile, root=None):
    """Remove the snapshot prepare() staged: the lane tool shares these profiles and refuses to overwrite a staged save."""
    slot = profile_dir(profile, root) / 'save' / SNAPSHOT_SLOT
    free_slot(slot)   # the player's own over it stays
    if slot.is_file():
        slot.unlink()
        return True
    return False


def collect(profile, logfile, out, root=None, copy_log=shutil.copy2):
    """Copy the client's log (and any saves it wrote) into the run directory. copy_log: a server's (serverfiles.LogParts)."""
    path = profile_dir(profile, root)
    out = Path(out)
    out.mkdir(parents=True, exist_ok=True)
    if (path / logfile).is_file():
        copy_log(path / logfile, out / 'engine-output.log')  # the name the census tools read
    if (path / 'x4lan-crash.txt').is_file():  # the crash note (native_gate_crash_note): an unhandled exception's CRASH line
        shutil.copy2(path / 'x4lan-crash.txt', out / 'x4lan-crash.txt')
    for name in report.RING_FILES:
        if (path / name).is_file():
            shutil.copy2(path / name, out / name)
    # The census record (native_gate_world_record): the objects of the last captures, for tools/dev/census_record_diff.py.
    for record in sorted(path.glob('x4lan-census-*.txt')) if path.is_dir() else []:
        shutil.copy2(record, out / record.name)
    stays = saves_note(path) is not None   # a player's profile: his own saves stay there (own_saves), no copy each time
    saves = [p for p in (path / 'save').glob('*') if p.is_file() and by_x4(p) and not (stays and OWN_SAVES.fullmatch(p.name))] \
        if (path / 'save').is_dir() else []   # files only: a hot join's save/mpjoin stays
    for save in saves:
        shutil.copy2(save, out / save.name)
