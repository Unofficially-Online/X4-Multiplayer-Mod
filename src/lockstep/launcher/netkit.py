"""What a launcher plays with, and the session files of a netplay game (docs/NETPLAY.md: "Releases and compatibility",
"Release kit and installer", "Trust and safety rules").

- Kit: a release kit (release.json and the gate DLL in native/, no session: one is made here or downloaded), a playtest
  kit (overlay/ and snapshot/: its own session; with server.json the lobby of x4ls serve), or this checkout.
- The host's session: a playtest kit's own, or one that x4ls new-session made and the kit keeps in sessions/.
- The joiner's session: the host's three files (session.json, the session save, play-recipe.json) checked against their
  SHA-256 and against each other, the recipe checked to be data only, and the overlay built here from it with this
  kit's own gate DLL and Lua (tools/build_play_overlay.py). Nothing a host sends is run."""
from dataclasses import dataclass
import contextlib
import hashlib
import io
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import sys
import threading
import time

_ORIG_SUBPROCESS_RUN = subprocess.run
_SHA256_CACHE_LOCK = threading.Lock()
_SHA256_CACHE = {}   # (resolved_str, size, mtime_ns) -> hex_digest
_SHA256_CACHE_MAX = 128
_RENAME_RETRY_DELAYS = (0.05, 0.1, 0.15, 0.25, 0.35, 0.5, 0.5, 0.5, 0.5)   # ~2.9 s for transient Windows AV/indexer locks


def _is_transient_fs_lock(error):
    """True for transient Windows AV / Search Indexer lock errors (WinError 5 Access Denied, 32 Sharing Violation)."""
    return isinstance(error, PermissionError) or getattr(error, 'winerror', None) in (5, 32)


def _rmtree_retry(path, *, delays=_RENAME_RETRY_DELAYS, sleep=time.sleep):
    """Remove directory tree `path`, retrying transient Windows PermissionError / WinError 5/32 locks."""
    path = Path(path)
    for attempt in range(len(delays) + 1):
        if not path.exists():
            return
        try:
            shutil.rmtree(path)
            return
        except FileNotFoundError:
            return
        except OSError as error:
            if not _is_transient_fs_lock(error) or attempt >= len(delays):
                raise
            sleep(delays[attempt])


def _rename_retry(src, dst, *, delays=_RENAME_RETRY_DELAYS, sleep=time.sleep):
    """Rename `src` -> `dst`, retrying transient Windows PermissionError / WinError 5/32 locks (Defender/indexer)
    with short backoff."""
    src, dst = Path(src), Path(dst)
    for attempt in range(len(delays) + 1):
        try:
            src.rename(dst)
            return
        except OSError as error:
            if not _is_transient_fs_lock(error) or attempt >= len(delays):
                raise
            sleep(delays[attempt])


def _replace_dir(work, final, *, delays=_RENAME_RETRY_DELAYS, sleep=time.sleep):
    """Replace `final` (if present) with `work`, retrying transient Windows AV/indexer locks on both rmtree and
    rename."""
    _rmtree_retry(final, delays=delays, sleep=sleep)
    _rename_retry(work, final, delays=delays, sleep=sleep)

from . import hostswitches, linuxplat, lobby, perflog, session

RELEASE_FILE = 'release.json'
SESSION_JSON = 'session.json'
SESSION_SAVE = 'session-save.xml.gz'
RECIPE = 'play-recipe.json'
SESSION_FILES = (SESSION_JSON, SESSION_SAVE, RECIPE)
GATE_DLL = 'x4lan_gate_64.dll'
GATE_SO = 'libx4lan_gate_64.so'
HOST_SESSION_START = 'x4ep1_gamestart_discover'   # the base start of a session a release kit makes (PLAYTEST.md, ns1)
HOST_SESSION_MODE = 'coop'
CONTINUE_COPIES = 'c3'   # milestone_key: the story copies' form of a continued session (c2: with the step watch, 3 Dec;
                         # c3: its form 2, a step holding another player's object too)
HEX64 = re.compile(r'[0-9a-f]{64}')
RELEASE = re.compile(r'[0-9a-z][0-9a-z.-]{0,79}')
# The recipe's values that go into the overlay's config as Lua: a key of the gate and a literal (a number, true/false,
# a quoted word, or a table of those). Anything else could carry code a host wrote, and is refused.
SET_KEY = re.compile(r'native_gate_[a-z0-9_]{1,64}')
LUA_WORD = re.compile(r"'[A-Za-z0-9_ .:/-]{0,64}'|\"[A-Za-z0-9_ .:/-]{0,64}\"")
LUA_NUMBER = re.compile(r'-?\d{1,12}(?:\.\d{1,12})?')
LUA_NAME = re.compile(r'[A-Za-z_][A-Za-z0-9_]{0,63}')
SET_VALUE_MAX = 400
TABLE_DEPTH_MAX = 2
MINUTES_MAX = session.NO_LIMIT_MINUTES   # a recipe's session length (the gate's bound)
SAVE_EVERY_MAX = 600                     # ... and its periodic saves' interval, in minutes
SESSION_MARKS = (('capture client pid', 0.15), ('saved: ', 0.7), (' play it with', 0.95))
# new-session's rows of a leftover it cleaned or kept (session.clear_stale, game.clear_view_path): its other output stays
# out of the launcher's log (18 Dec lobby2: the stale record and the orphaned capture view went, and no row said so)
LEFTOVER_ROWS = ('ended session', 'ended game copy')
# Of the host's own start: how many of its building plans were found, what a start that came as a card lacks
KEPT_ROWS = LEFTOVER_ROWS + ("building plans of the player's own", 'this start came as a card',
                             session.CAPTURE_WHY, 'capture view kept')
CAPTURE_TYPICAL_S = 180   # a capture's usual length (ns1: 2.5 minutes), for the progress between its marks
SESSION_TIME_TEXT = 'about 2 minutes'   # what the page says a new session takes (rk16, 25 Nov: 1 min 55 s for 2 players)
# The capture of a new session runs beside an X4 the player looks at (the Multiplayer page) when this PC has this much
# memory free: two X4s, one in its start menu and one making a new game.
BESIDE_FREE_GIB = 6
# host-norestart-1 (18 Dec): judged on what is really there: free RAM plus what the waiting page X4 gives back when its
# working set is emptied (it keeps TRIM_KEEP_GIB), and Windows' commit left for the capture X4 (READING: 6 GB until
# the capture's peak private bytes are measured). X4MP_TEST_FREE_GIB=<GB> (a test): pretend that much free, nothing back.
BESIDE_COMMIT_GIB = 6
TRIM_KEEP_GIB = 1
TEST_FREE_ENV = 'X4MP_TEST_FREE_GIB'
# '' where a session's capture X4 may run beside the player's open X4; else why not (linuxplat: under Proton the second
# X4 would share the prefix and X4's one-instance lock, which only a process inside Wine can release)
NO_SECOND_X4 = ''
# What the pages say before X4 Online starts a second X4 (the capture: beside the page, with X4 closed, or the first game
# prepared in the background) and when it is done (docs/NETPLAY.md "Second X4 and restart notices", 1 Dec).
SECOND_X4_MEMORY_TEXT = '6-8 GB of memory'
SECOND_X4_KEEP_PLAYING = 'You can keep playing; it closes itself.'
GAME_READY_TEXT = 'The game is ready.'


def second_x4_text(what='this game'):
    """'The mod is starting a second X4 in the background to prepare and save <what> (about 2 minutes, ...).' (Its whole name
    would take the longest <what> past a line of the page, netplay.LINE_MAX_CHARS.)"""
    return (f'The mod is starting a second X4 in the background to prepare and save {what} '
            f'({SESSION_TIME_TEXT}, {SECOND_X4_MEMORY_TEXT}).')
# The log rows that count restarts (count_restarts): the player's X4 closed so that another could start, and a session
# made while no X4 of the player's was open (its capture X4 came and went in the gap).
RESTART_MARK = 'X4 RESTART'
SESSION_ALONE_MARK = 'X4 SESSION MADE alone'
SESSION_BESIDE_MARK = 'X4 SESSION MADE beside'
# A session made in the background (netprep.py: the first game, prepared while nobody hosts, joins or plays): no X4 of
# the player's closed for it, so it counts no restart.
SESSION_BACKGROUND_MARK = 'X4 SESSION MADE background'
BELOW_NORMAL_PRIORITY = 0x00004000   # BELOW_NORMAL_PRIORITY_CLASS: new-session and its capture X4 (inherited)
NO_WINDOW = 0x08000000               # CREATE_NO_WINDOW
# A session kept in a release kit (make_release_kit.py --sessions, --prebuild-sessions): these files and the overlay
# folder, nothing of the PC that made it (no capture overlay, no base overlay, no logs, no paths).
SHIPPED_FILES = (SESSION_JSON, SESSION_SAVE, 'spec.json')
SHIPPED_FOLDER = 'overlay'
OVERLAY_MANIFEST = 'x4lane-manifest.json'


KEEP_OPEN_ENV = 'X4MP_HOST_KEEP_OPEN'


def retry_alone(error, environ=None):
    """Whether a session that could not be made beside the player's open X4 is tried once more with that X4 closed (a
    restart). Only when its capture X4 had started (make_session's KitError.capture_started): a refusal before it (a
    start or kit-step error of the recipe) fails the same way with X4 closed (host-fast, 18 Dec: 7 Host presses on one PC
    closed X4 for nothing), and so does a failure of our own files behind the save it made (KitError.own_files; 28 Dec:
    a PC made the same game three times in nine minutes for one error of our script). X4MP_HOST_KEEP_OPEN=0: every
    failure is tried again with X4 closed, as before."""
    if (os.environ if environ is None else environ).get(KEEP_OPEN_ENV, '1').strip() == '0':
        return True
    return bool(getattr(error, 'capture_started', True)) and not getattr(error, 'own_files', False)


class KitError(SystemExit):
    """A kit or a session file is not what it must be; the text says why (shown on the page). help: what the player can
    do, when the refusal has a way on (a line of its own on the page: failure_lines)."""
    help = None


def failure_lines(title, error):
    """The page's lines for a refusal: the title, the reason and, when the refusal has one, what the player can do. Whole:
    the launcher's log keeps them (netplay.Job.main), and the page cuts its rows itself (netplay.State.set)."""
    help_text = getattr(error, 'help', None)
    return (title, str(error), *([str(help_text)] if help_text else []))


def refusal_reason(error, save):
    """What a refused Continue says: the reason first, the save's name last. The refusals of milestone.py begin with the
    save's whole path, and the page's row and the log ended before the reason (24 Dec, two players' reports)."""
    save = Path(save)
    text = re.sub(re.escape(str(save.parent)) + r'[\\/]', '', str(error)) if save.parent.name else str(error)
    return f'{text.removeprefix(save.name + ": ")} (save: {save.name})'


def sha256_file(path):
    p = Path(path)
    try:
        st = p.stat()
        key = (str(p.resolve()), st.st_size, st.st_mtime_ns)
    except OSError:
        key = None
    if key is not None:
        with _SHA256_CACHE_LOCK:
            cached = _SHA256_CACHE.get(key)
        if cached is not None:
            return cached
    digest = hashlib.sha256()
    with open(p, 'rb') as source:
        for block in iter(lambda: source.read(1 << 20), b''):
            digest.update(block)
    out = digest.hexdigest()
    if key is not None:
        with _SHA256_CACHE_LOCK:
            if len(_SHA256_CACHE) >= _SHA256_CACHE_MAX:
                _SHA256_CACHE.clear()
            _SHA256_CACHE[key] = out
    return out


@dataclass
class SessionFiles:
    """A session as this PC plays it: its overlay (built for this PC), the session save and the overlay's recipe."""
    overlay: Path
    snapshot: Path
    recipe: dict
    players: int
    sha256: str              # the session save's

    @property
    def session(self):
        return self.recipe.get('session')


def kit_root_of_checkout(root=None):
    """The kit around this checkout (a kit's repo/ folder), or None when the checkout is not in a kit."""
    root = Path(root or session.ROOT)
    parent = root.parent
    if root.name == 'repo' and ((parent / RELEASE_FILE).is_file() or (parent / 'kit-manifest.json').is_file()):
        return parent
    return None


def kit_version(kit=None):
    """Best-effort human-readable version of the mod ('0.28.6') from release.json, VERSION file, Windows registry, or
    installed-version.txt; '' when running from an unversioned dev checkout."""
    info = getattr(kit, 'release_info', None)
    if isinstance(info, dict):
        ver = str(info.get('version') or '').strip()
        if ver:
            return ver
    root = getattr(kit, 'root', None)
    if root:
        root = Path(root)
        for cand in (root / 'VERSION', root.parent / 'VERSION', root / 'repo' / '.local' / 'installed-version.txt'):
            try:
                if cand.is_file():
                    ver = cand.read_text(encoding='utf-8', errors='replace').strip().splitlines()[0].strip()
                    if ver:
                        return ver
            except OSError:
                pass
    try:
        from . import progresswin
        ver = str(progresswin.kit_version() or '').strip()
        if ver:
            return ver
    except Exception:   # noqa: BLE001
        pass
    return ''


def version_label(kit=None, release=''):
    """Short version label for the Multiplayer page ('Version 0.28.6', or 'Version <hash>'): the mod's name stands above it,
    for both do not fit into one cell there (native_gate_lobby.lua, native.version_rows)."""
    ver = kit_version(kit)
    if ver:
        return f'Version {ver.lstrip("v")}'
    rel = str(release or (getattr(kit, 'release', '') if kit is not None else '') or '').strip()
    if rel:
        return f'Version {rel[:12]}'
    return ''


class Kit:
    """What this launcher plays with (see the module text). root: the kit folder (None: this checkout alone)."""

    def __init__(self, root=None, overlay=None, snapshot=None, gate_dll=None):
        # absolute (18 Dec, report X: a lobby given --kit . made relative session folders, and build_play_overlay, run
        # in another folder, did not find the joiner's build-session.json)
        self.root = Path(root).resolve() if root else None
        self.overlay = Path(overlay) if overlay else self.find_overlay()
        self.snapshot = Path(snapshot) if snapshot else self.find_snapshot()
        self.given_dll = Path(gate_dll) if gate_dll else None
        self.release_info = self.read_release()

    def find_overlay(self):
        if self.root and (self.root / 'overlay' / RECIPE).is_file():
            return self.root / 'overlay'
        return None

    def find_snapshot(self):
        if not self.root or not (self.root / 'snapshot').is_dir():
            return None
        saves = sorted((self.root / 'snapshot').glob('*.xml.gz'))
        return saves[0] if saves else None

    def read_release(self):
        path = self.root / RELEASE_FILE if self.root else None
        if not path or not path.is_file():
            return None
        try:
            data = json.loads(path.read_text(encoding='utf-8'))
        except ValueError:
            raise KitError(f'{path} is not JSON') from None
        if not isinstance(data, dict) or not RELEASE.fullmatch(str(data.get('release', ''))):
            raise KitError(f'{path} names no release')
        return data

    @property
    def version(self):
        """Human-readable release version (e.g. '0.28.6'), or '' when unknown (dev tree)."""
        return kit_version(self)

    @property
    def server_file(self):
        path = self.root / 'server.json' if self.root else None
        return path if path and path.is_file() else None

    @property
    def kind(self):
        if self.server_file:
            return 'server'
        if self.release_info:
            return 'release'
        if self.overlay and self.snapshot:
            return 'playtest'
        return 'checkout'

    @property
    def gate_dll(self):
        """This kit's own gate library: x4lan_gate_64.dll on Windows/Proton, or libx4lan_gate_64.so on linux-native."""
        if linuxplat.is_native_linux():
            candidates = [self.given_dll]
            env_so = os.environ.get(linuxplat.NATIVE_GATE_ENV, '').strip()
            if env_so:
                candidates.append(Path(env_so))
            if self.root:
                candidates.append(self.root / 'native' / GATE_SO)
            if self.overlay:
                candidates.append(self.overlay / 'native' / GATE_SO)
            for path in candidates:
                if path and path.is_file():
                    return path
            return linuxplat.native_gate_so(kit=self.root)
        candidates = [self.given_dll]
        if self.root:
            candidates.append(self.root / 'native' / GATE_DLL)
        if self.overlay:
            candidates.append(self.overlay / 'native' / GATE_DLL)
        for path in candidates:
            if path and path.is_file():
                return path
        return None

    @property
    def release(self):
        """What two players must have alike (NETPLAY.md "Releases"): a release kit's release; a playtest kit's own
        identity (kit- and its overlay and snapshot); this checkout's gate DLL (dev-)."""
        if self.release_info:
            return str(self.release_info['release'])
        if self.overlay and (self.overlay / 'x4lane-manifest.json').is_file():
            recipe = read_json(self.overlay / RECIPE)
            return 'kit-' + lobby.kit_id(self.overlay, recipe.get('snapshot_sha'))[:24]
        dll = self.gate_dll
        return 'dev-' + (sha256_file(dll)[:12] if dll else 'nogate')

    @property
    def kit_id(self):
        """The older lobby's kit identity (an overlay and its snapshot), for joiners of the same playtest kit."""
        if not self.overlay or not (self.overlay / 'x4lane-manifest.json').is_file():
            return None
        recipe = read_json(self.overlay / RECIPE)
        return lobby.kit_id(self.overlay, recipe.get('snapshot_sha'))

    @property
    def sessions(self):
        """Where sessions are kept: a release kit's sessions/ (NETPLAY.md); a playtest kit and a checkout keep them in
        .local/ (a playtest kit's folder is checked file by file against its manifest)."""
        if self.kind == 'release':
            return self.root / 'sessions'
        return session.ROOT / '.local' / 'netplay' / 'sessions'

    @property
    def local(self):
        """The launcher's own files of this kit (logs, the background preparation's state): a release kit's repo/.local,
        else this checkout's .local."""
        if self.kind == 'release':
            return self.root / 'repo' / '.local'
        return session.ROOT / '.local'

    def own_session(self):
        """The kit's own session (a playtest kit's overlay and snapshot), or None."""
        if not self.overlay or not self.snapshot:
            return None
        return session_of_overlay(self.overlay, self.snapshot)


def read_json(path):
    try:
        data = json.loads(Path(path).read_text(encoding='utf-8'))
    except (OSError, ValueError):
        raise KitError(f'{path} is missing or not JSON') from None
    if not isinstance(data, dict):
        raise KitError(f'{path} is not a JSON object')
    return data


def session_of_overlay(overlay, snapshot):
    recipe = read_json(Path(overlay) / RECIPE)
    players = recipe.get('players')
    if not isinstance(players, int):
        raise KitError(f'{overlay}: the recipe names no players')
    sha = str(recipe.get('snapshot_sha') or '') or sha256_file(snapshot)
    return SessionFiles(overlay=Path(overlay), snapshot=Path(snapshot), recipe=recipe, players=players, sha256=sha)


# ---- the host's session ----
# The form of the sessions x4ls new-session makes, in the hosted session's folder name: 'n' since 24 Nov (every player
# in the start's own ship at its place, no capture fixture: native_gate_session_start.py); a session made before is
# not reused (its players 2..N flew fixture fighters beside a battle, slot 1 warped off its start).
HOST_SESSION_FORM = 'n'
BASE_TEMPLATE_ENV = 'X4MP_BASE_TEMPLATE'   # '0': disable Option B+ base-start template reuse (fall back to capture)


def base_template_on(environ=None):
    """Whether Option B+ reusable base-start template saves are enabled (experimental default ON; X4MP_BASE_TEMPLATE=0 disables)."""
    return ((os.environ if environ is None else environ).get(BASE_TEMPLATE_ENV) or '1').strip() != '0'


def _session_start_tool():
    dev = str(session.ROOT / 'tools/dev')
    if dev not in sys.path:
        sys.path.insert(0, dev)
    import native_gate_session_start as session_start
    return session_start


def can_use_template(spec, cards=None):
    """True when `spec` can be built from a reusable base-start template save via X4LAN_LateHulls (slots 2..8)."""
    return _session_start_tool().can_use_template(spec, cards=cards)


def template_key(base_start, mods_key=''):
    """Folder name for a reusable base-start template save: tpl-<base_start>[-<mods_key>]."""
    return f'tpl-{base_start}-{mods_key}' if mods_key else f'tpl-{base_start}'


def template_folder(kit, base_start, mods_key=None):
    """Path to the reusable base-start template folder in kit.sessions/."""
    if mods_key is None:
        from . import dlcs, mods
        mods_key = '-'.join(part for part in (mods.key(), dlcs.key() and f'd{dlcs.key()}') if part)
    return kit.sessions / template_key(base_start, mods_key)


def cached_template(kit, base_start, install=None, mods_key=None, log=None):
    """(save_path, session_data) for a cached base-start template save matching `base_start` (and active mods / DLCs),
    or None if no matching template is on disk."""
    folder = template_folder(kit, base_start, mods_key)
    save = folder / SESSION_SAVE
    meta = folder / SESSION_JSON
    if not save.is_file() or not meta.is_file():
        return None
    try:
        data = read_json(meta)
    except KitError:
        return None
    if data.get('base_start') != base_start or data.get('fixture_form') != 'none':
        return None
    snap_sha = (data.get('snapshot') or {}).get('sha256')
    if snap_sha and sha256_file(save) != snap_sha:
        return None
    if install is not None and dlc_differs(save, install):
        if log:
            log(f'host: base template {folder.name} was made with other DLCs than this X4 runs: skipped')
        return None
    return save, data


def save_template(kit, base_start, snapshot, template_session, mods_key=None, log=print):
    """Persist a base-start template save and portable session.json into kit.sessions/tpl-<base_start>[-<mods_key>]/."""
    folder = template_folder(kit, base_start, mods_key)
    kit.sessions.mkdir(parents=True, exist_ok=True)
    work = kit.sessions / f'{folder.name}.new-{int(time.time())}'
    shutil.rmtree(work, ignore_errors=True)
    work.mkdir(parents=True)
    save_dest = work / SESSION_SAVE
    try:
        os.link(snapshot, save_dest)
    except OSError:
        shutil.copyfile(snapshot, save_dest)
    data, _ = portable_snapshot(template_session)
    write_session_json(work / SESSION_JSON, data)
    _replace_dir(work, folder)
    log(f'host: saved base-start template {folder.name} (SHA-256 {sha256_file(folder / SESSION_SAVE)[:16]})')
    return folder / SESSION_SAVE, data


def build_from_template(kit, template_save, template_session, spec, players, mode=HOST_SESSION_MODE,
                        base_start=HOST_SESSION_START, open_slots=(), seta='', relations='', p2p='', save_every=None, rejoin=False,
                        progress=None, log=print, run=None):
    """Build a fresh SessionFiles from a reusable base-start template save + X4LAN_LateHulls (slots 2..8) in ~3 s
    with ZERO X4 capture. Keeps the exact same cache key as make_session so later launches hit cached_session()."""
    if kit.gate_dll is None:
        raise KitError('this kit has no gate DLL (native/x4lan_gate_64.dll): it cannot build from a template')
    session_start = _session_start_tool()
    began = time.monotonic()
    described = session_start.session_from_template(template_session, spec, template_save)
    key = host_session_key(kit, players, mode, base_start, open_slots)
    final = kit.sessions / key
    work = kit.sessions / f'{key}.tpl-{int(time.time())}'
    shutil.rmtree(work, ignore_errors=True)
    work.mkdir(parents=True)
    try:
        save_dest = work / SESSION_SAVE
        try:
            os.link(template_save, save_dest)
        except OSError:
            shutil.copyfile(template_save, save_dest)
        write_session_json(work / SESSION_JSON, described)
        (work / 'spec.json').write_text(json.dumps(spec, indent=1, sort_keys=True) + '\n', encoding='utf-8')
        from . import autosavechoice, linuxplat, mods
        opened = sorted(int(s) for s in (open_slots or ()))
        rejoin_list = list(rejoin_slots_of(players, opened)) if rejoin else []
        sets = [f'{P2P_KEY}=true'] if p2p == 'on' else []
        rel_rule = RELATION_NAMES.get(relations, relations) if relations else 'allied'
        recipe = {
            'kind': 'x4ls-play-recipe', 'version': 1, 'role': 'session',
            'players': int(players), 'mode': mode, 'minutes': session.NO_LIMIT_MINUTES,
            'full_logs': False, 'lua_block': 'Pause,Unpause,SaveGame,LoadGame',
            'set': sets, 'open': opened, 'rejoin': rejoin_list, 'join_mode': 'report',
            'gate_dll_sha': sha256_file(kit.gate_dll), 'snapshot_sha': described['snapshot']['sha256'],
            'session': described, 'mixed_platform': False,
            'save_every': 0 if linuxplat.is_native_linux() else autosavechoice.DEFAULT if save_every is None else save_every,   # drop-in slots too: a late join
            # makes the saves the session makes (build_play_overlay.save_every_ticks)
            'seta': seta if seta in SETA_RULES else 'all',
            'relations': rel_rule if mode == 'factions' else None,
            'mods': mods.active_record(),
        }
        validate_recipe(recipe)
        with perflog.span('host', 'overlay_build', players=int(players), mode=mode, template=True):
            build_overlay(recipe, save_dest, kit.gate_dll, work / SHIPPED_FOLDER, progress=progress, log=log, run=run,
                          joiner=False)
        shutil.rmtree(work / 'overlay.base', ignore_errors=True)
        (work / 'build-session.json').unlink(missing_ok=True)
    except BaseException:
        shutil.rmtree(work, ignore_errors=True)
        raise
    _replace_dir(work, final)
    portable_session(final)
    mark_built(kit, final)
    log(f'host: built session from base template in {int((time.monotonic() - began) * 1000)} ms ({key}; 0 s capture)')
    prune_sessions(kit, keep_also=(final.name,), log=log)
    if progress:
        progress(1.0)
    return session_of_overlay(final / SHIPPED_FOLDER, final / SESSION_SAVE)


def capture_base_template(kit, base_start, game=None, lanes=None, steam_fix=False, beside=False, display=None,
                          cancelled=None, log=print, capture_fn=None):
    """Capture a reusable players=1 base-start template save (base start + pool factions x4lan_player1..16, 0 baked
    slot 2..N hulls) and persist it into kit.sessions/tpl-<base_start>[-<mods_key>]/.
    Future 2..8 player games on this base_start with space-spawn starts/cards build from it in ~3 s with 0 capture."""
    from . import newsession, universe
    session_start = _session_start_tool()
    cat = newsession.catalog(game, None, log)
    tpl_spec = session_start.build_spec(cat, base_start, 1, 'factions', {}, template=True)
    work = kit.sessions / f'{template_key(base_start)}.cap-{int(time.time())}'
    shutil.rmtree(work, ignore_errors=True)
    work.mkdir(parents=True)
    try:
        capture_overlay = session_start.build_capture(tpl_spec, None, work / 'capture-overlay')
        save = work / SESSION_SAVE
        cap = capture_fn or session.capture_snapshot
        outcome = cap(save, base_start, game, lanes, 900, log=log, steam_fix=steam_fix,
                      overlay=capture_overlay, display=display, focus=not beside)
        if cancelled is not None and cancelled.is_set():
            raise KitError('cancelled')
        if outcome != 'saved':
            raise KitError(f'base template capture of {base_start} ended {outcome}')
        registered = session_start.register(tpl_spec, save)
        made_in = universe.of_save(save)
        if made_in:
            registered['universe'] = made_in
        return save_template(kit, base_start, save, registered, log=log)
    finally:
        shutil.rmtree(work, ignore_errors=True)


def try_template_session(kit, players, mode=HOST_SESSION_MODE, base_start=HOST_SESSION_START, open_slots=(),
                         story=None, install=None, game=None, cache=None, seta='', relations='', p2p='', save_every=None, rejoin=False,
                         progress=None, log=print, run=None, capture_template=False, cancelled=None, capture_fn=None):
    """Attempt Option B+ zero-capture session build from a cached base-start template save (or capture the template
    once on first uncached base start when `capture_template=True`).
    Returns SessionFiles on success, or None if templates are disabled, no template is cached, or the requested
    starts/cards require a full capture (slot 1 card, near spawn, copies, or unpatched stock story)."""
    if not base_template_on() or kit.gate_dll is None or server_slot():
        return None
    cards_map = player_cards()
    if 1 in cards_map:
        return None
    cached = cached_template(kit, base_start, install=install, log=log)
    if cached is None and not capture_template:
        return None
    try:
        from . import customstarts, newsession
        session_start = _session_start_tool()
        cat = newsession.catalog(game or install, cache, log)
        starts_in = {}
        omit_in = {}
        for k, sid in sorted(slot_starts().items()):
            if 2 <= k <= players and k not in cards_map:
                starts_in[k] = sid
                omit_in[k] = 'world'
        others = players_start_of(base_start)
        if others:
            for k in range(2, players + 1):
                if k not in cards_map and k not in starts_in:
                    starts_in[k] = others
                    omit_in[k] = 'world'
        rules = customstarts.host_rules() if cards_map else {'cards': True, 'creative': True, 'budget': None,
                                                             'relations': True, 'relation_points': None}
        story_slots = tuple(k for k in range(2, players + 1) if k not in cards_map and k not in starts_in)
        picked = tuple(k for k in sorted(slot_starts()) if k <= players and k not in cards_map)
        opt = newsession.NewSessionOptions(
            base_start=base_start, players=players, mode=mode, out=kit.sessions / 'tmp', gate_dll=kit.gate_dll,
            starts=starts_in, omit=omit_in,
            story=story_slots if story else (), story_if=picked,
            cards={k: path for k, path in cards_map.items() if 2 <= k <= players},
            card_rules=rules, game=Path(game or install) if (game or install) else None, cache=cache,
        )
        card_starts, card_omit, cards = newsession.apply_cards(opt, cat, install=game or install, log=log)
        starts, omit = newsession.own_starts(
            newsession.replace(opt, starts=card_starts, omit=card_omit), cat, log)
        spec = session_start.build_spec(cat, base_start, players, mode, starts, omit, story=opt.story, story_if=opt.story_if)
        for line in session_start.left_out_words(spec.get('left_out')):
            log(line)
        if cards:
            spec['cards'] = cards
        if not can_use_template(spec, cards=cards_map):
            log(f'host: base template skipped for {base_start}: spec requires full capture')
            return None
        if cached is None:
            cached = capture_base_template(kit, base_start, game=game or install, cancelled=cancelled, log=log,
                                           capture_fn=capture_fn)
        template_save, template_session = cached
        return build_from_template(kit, template_save, template_session, spec, players, mode=mode,
                                   base_start=base_start, open_slots=open_slots, seta=seta, relations=relations,
                                   p2p=p2p, save_every=save_every, rejoin=rejoin, progress=progress, log=log, run=run)
    except (KitError, SystemExit, OSError, ValueError) as error:
        if str(error) == 'cancelled':
            raise
        log(f'host: base template not used ({error}): falling back to capture')
        return None


def host_session_key(kit, players, mode, base_start, open_slots=()):
    dll = kit.gate_dll
    dll_part = sha256_file(dll)[:8] if dll else 'nogate'
    opened = f'-open{"_".join(map(str, sorted(open_slots)))}' if open_slots else ''
    served = f'-srv{server_slot()}-sv{SERVER_SAVE_EVERY}' if server_slot() else ''
    starts = server_starts_args(players) if server_slot() else []
    if starts:   # its own starts (X4LS_SERVER_STARTS): another session, kept apart
        served += '-st' + hashlib.sha256(' '.join(starts).encode()).hexdigest()[:8]
    sets = server_sets_args() if server_slot() else []
    if sets:     # its own settings (X4LS_SERVER_SETS): another session too
        served += '-se' + hashlib.sha256(' '.join(sets).encode()).hexdigest()[:8]
    from . import dlcs, mods
    modded = f'-mods{mods.key()}' if mods.key() else ''   # a game with mods (mods.py): its world is another, kept apart
    modded += f'-d{dlcs.key()}' if dlcs.key() else ''     # one made without some DLC packs (dlcs.py) too
    others = players_start_of(base_start)                 # a galaxy start's other players: their start, kept apart too
    modded += f'-o{others[len(OWN_PREFIX):] if others.startswith(OWN_PREFIX) else others}' if others else ''
    cards = {k: v for k, v in player_cards().items() if k <= players}
    modded += f'-c{cards_digest(cards)[:8]}' if cards else ''   # the players' own custom starts (set_player_cards)
    picks = {k: v for k, v in slot_starts().items() if k <= players}   # each player's own pick of a game start
    modded += ('-ps' + hashlib.sha256(' '.join(f'{k}={v}' for k, v in sorted(picks.items())).encode()).hexdigest()[:8]
               if picks else '')   # -ps: with their starts' stories (--story-if); -p, before 27 Dec: without
    return f'host-{base_start}-{players}p{opened}{served}{modded}-{mode}-{dll_part}-{HOST_SESSION_FORM}'


# A galaxy start (hoststarts.py: a game mod's own start, the host's alone): slots 2..N take another start (a base game's,
# placing a player only). The launcher hosting it names the pair here ('<galaxy start>=<the others' start>'); a session of
# that galaxy start is then made with --start K=<others> --omit K=world for every slot 2..N (new_session_command) and kept
# under its own key (host_session_key). Any other start ignores it, so a pair left from an earlier game changes nothing.
PLAYERS_START_ENV = 'X4LS_PLAYERS_START'
OWN_PREFIX = 'x4ep1_gamestart_'


def set_players_start(base_start='', others='', environ=None):
    """The other players' start of a galaxy start for the sessions made from now on ('' either: none)."""
    environ = os.environ if environ is None else environ
    if base_start and others:
        environ[PLAYERS_START_ENV] = f'{base_start}={others}'
    else:
        environ.pop(PLAYERS_START_ENV, None)


def players_start_of(base_start, environ=None):
    """The other players' start named for this galaxy start (set_players_start), or ''."""
    text = ((os.environ if environ is None else environ).get(PLAYERS_START_ENV) or '').strip()
    start, _, others = text.partition('=')
    if start != base_start or not re.fullmatch(r'[a-z0-9_]{1,64}', others or ''):
        return ''
    return others


# A server's game is autosaved (minutes), open places or not: after a crash it goes on from there (serverkeep.py).
SERVER_SAVE_EVERY = 20


def server_slot(environ=None):
    """x4ls server (X4LS_SERVER_SLOT, set by netcli.server_request): the headless server's slot, else 0. Its sessions
    carry native_gate_server_slot in the recipe (new_session_command), so every joiner's overlay has the same line, and
    are kept under their own key (host_session_key)."""
    text = ((os.environ if environ is None else environ).get('X4LS_SERVER_SLOT') or '').strip()
    return int(text) if text.isdigit() and 1 <= int(text) <= 8 else 0


def cached_session(kit, players, mode=HOST_SESSION_MODE, base_start=HOST_SESSION_START, open_slots=(), story=None,
                   install=None, log=None):
    """A session x4ls new-session made here before for this many players (these open slots), with this kit's gate
    DLL; None if none. story True: every slot 2..N must play the start's story as its own copy (a session of a story
    start made before 26 Nov gave it to player 1 only, and is made again); False: no slot 2..N has one; None: either."""
    folder = kit.sessions / host_session_key(kit, players, mode, base_start, open_slots)
    if not all((folder / name).is_file() for name in (SESSION_JSON, SESSION_SAVE)) or not (folder / 'overlay' / RECIPE).is_file():
        return None
    data = read_json(folder / SESSION_JSON)
    if data.get('fixture_form') != 'none':
        return None
    wanted_cards = {k: p for k, p in player_cards().items() if k <= players}
    saved_cards = data.get('cards') if isinstance(data.get('cards'), dict) else {}
    if wanted_cards:
        from . import customstarts
        for k, card_path in wanted_cards.items():
            try:
                want = customstarts.file_key(card_path)
            except (customstarts.CardError, OSError, ValueError):
                return None
            if not want or want not in customstarts.record_keys(saved_cards.get(str(k))):
                return None
    elif saved_cards:
        return None
    wanted_picks = {k: sid for k, sid in slot_starts().items() if k <= players and k not in wanted_cards}
    if wanted_picks:
        saved_slots = data.get('slots') if isinstance(data.get('slots'), dict) else {}
        for k, sid in wanted_picks.items():
            if (saved_slots.get(str(k)) or {}).get('gamestart') != sid:
                return None
    files = session_of_overlay(folder / 'overlay', folder / SESSION_SAVE)
    dll = kit.gate_dll
    if not dll or files.recipe.get('gate_dll_sha') != sha256_file(dll) or files.players != players:
        return None
    if sorted(files.recipe.get('open') or []) != sorted(open_slots):
        return None
    if story is not None and not wanted_cards and not wanted_picks and session_stories(data, players) is not bool(story):
        return None
    if install is not None and dlc_differs(files.snapshot, install):   # the key's DLC part: made again
        if log:
            log(f'host: kept session made again: {folder.name} was made with other DLCs than this X4 runs')
        return None
    return files


HQ_PLOT_IDS = ('hq', 'hq_ready')   # tools/dev/native_gate_plot_copies.py PLOTS: the headquarters plot, no start's story


def session_stories(data, players):
    """True when every slot 2..players of a session.json plays its start's story (the claimed stock script or its own
    copy: the slot's story or plots), False when none does; None for a mix (a session tool's own choice per slot). The
    headquarters plot a slot runs as its own copy (its start comes with the headquarters, own companies: hq / hq_ready)
    is no start's story: a session of a start without one that gives it stays such a session (kept, not made again)."""
    slots = data.get('slots') if isinstance(data, dict) else None
    slots = slots if isinstance(slots, dict) else {}

    def story_of(slot):
        return bool(slot.get('story') or any(not (isinstance(e, dict) and e.get('id') in HQ_PLOT_IDS) for e in slot.get('plots') or ()))
    has = [bool(isinstance(slots.get(str(k)), dict) and story_of(slots[str(k)])) for k in range(2, players + 1)]
    if all(has):
        return True
    return False if not any(has) else None


def start_story(base_start, game=None, cache=None, log=print, load=None):
    """Whether a hosted session of this start gives every slot 2..N its own copy of the start's story (hoststarts.py
    'story', from this PC's game data). KitError when the start cannot be hosted. load: a test's hoststarts.load."""
    from . import hoststarts
    try:
        rows, refused = (load or hoststarts.load)(game, cache, log=log)
    except SystemExit as error:
        raise KitError(f"The starts of this PC's game could not be read: {error}") from None
    try:
        row, others = hoststarts.players_start(rows, base_start, players_start_of(base_start))
    except ValueError as error:
        raise KitError(f'A game cannot be hosted with the start {base_start}: {error}') from None
    if row is None:
        raise KitError(f'A game cannot be hosted with the start {base_start}: '
                       + (refused.get(base_start) or "this PC's game has no such start"))
    return bool((others or row)['story'])   # a galaxy start: its other players' start's story


# The players' own custom starts (customstarts.py: a start card per slot, received with the lobby's ready): the host's
# launcher writes them into one folder and names it here; a session is then made with --card K=<card> for each slot 2..N
# (new_session_command) and kept under its own key (host_session_key: '-c' + the cards' digest). None named: as before.
PLAYER_CARDS_ENV = 'X4LS_PLAYER_CARDS'
CARD_FILE = re.compile(r'([1-8])\.json|(1)\.xml')   # 1: the host's own (player 1's) start, .xml: its whole editor save


def set_player_cards(cards, folder, environ=None, whole=None):
    """Write the checked cards ({slot: card}) as <folder>/cards-<digest>/<slot>.json and name that folder for the sessions
    made from now on; no cards: none named. Returns the folder or None. whole: the editor save slot 1's card was cut from
    and the player's own building plans it names (customstarts.host_start): written as 1.xml and 1.plans in its place, for
    X4's own New Game of the whole start."""
    from . import customstarts
    environ = os.environ if environ is None else environ
    checked = {int(k): customstarts.check_card(card) for k, card in (cards or {}).items()}
    if not checked:
        environ.pop(PLAYER_CARDS_ENV, None)
        return None
    for k in checked:
        if not 1 <= k <= 8:
            raise KitError(f'a custom start card for slot {k}: cards are for slots 1..8')
    whole = whole if 1 in checked else None
    keys = {k: customstarts.start_key(card, whole if k == 1 else None) for k, card in checked.items()}
    digest = hashlib.sha256(' '.join(f'{k}={keys[k]}' for k in sorted(keys)).encode()).hexdigest()
    out = Path(folder) / f'cards-{digest[:16]}'
    out.mkdir(parents=True, exist_ok=True)
    for k, card in sorted(checked.items()):
        if k == 1 and whole is not None:
            (out / '1.xml').write_bytes(whole[0].encode('utf-8'))
            if whole[1]:
                (out / '1.plans').write_bytes(whole[1].encode('utf-8'))
        else:
            (out / f'{k}.json').write_text(json.dumps(card, sort_keys=True), encoding='utf-8')
    environ[PLAYER_CARDS_ENV] = str(out)
    return out


# Each player's own pick of a game start (customstarts lobby_picks; starts-mod, 18 Dec): {slot: gamestart id} for the
# sessions made from now on, as new-session --start K=<id> --omit K=world (that start's ship-only form at its place; a game
# mod's start with its copy: native_gate_session_start). A pick comes before the host's default for the others.
SLOT_STARTS_ENV = 'X4LS_SLOT_STARTS'


def set_slot_starts(starts, environ=None):
    """Name the slots' own picks ({slot: gamestart id}, slots 2..8) for the sessions made from now on; {} none."""
    environ = os.environ if environ is None else environ
    items = []
    for k, sid in sorted((int(k), str(v)) for k, v in (starts or {}).items()):
        if not 2 <= k <= 8 or not re.fullmatch(r'[a-z0-9_]{1,64}', sid):
            raise KitError(f'a start pick {k}={sid[:64]!r}: slots 2..8, a gamestart id')
        items.append(f'{k}={sid}')
    if items:
        environ[SLOT_STARTS_ENV] = ','.join(items)
    else:
        environ.pop(SLOT_STARTS_ENV, None)


def slot_starts(environ=None):
    """{slot: gamestart id} of set_slot_starts, or {} (anything else in the text is left out)."""
    text = ((os.environ if environ is None else environ).get(SLOT_STARTS_ENV) or '').strip()
    out = {}
    for item in filter(None, (part.strip() for part in text.split(','))):
        m = re.fullmatch(r'([2-8])=([a-z0-9_]{1,64})', item)
        if m:
            out[int(m.group(1))] = m.group(2)
    return out


def player_cards(environ=None):
    """{slot: card file} of the folder set_player_cards named, or {}."""
    text = ((os.environ if environ is None else environ).get(PLAYER_CARDS_ENV) or '').strip()
    folder = Path(text) if text else None
    if folder is None or not folder.is_dir():
        return {}
    return {int(m.group(1) or m.group(2)): p for p in sorted(folder.iterdir()) if (m := CARD_FILE.fullmatch(p.name))}


def cards_digest(files):
    """One text of the cards' own sha256 values ({slot: card file}; the host's whole editor save: the file's): another
    set of cards is another session."""
    from . import customstarts
    parts = []
    for k, path in sorted(files.items()):
        try:
            parts.append(f'{k}={customstarts.file_key(path)}')
        except (customstarts.CardError, OSError, ValueError):
            parts.append(f'{k}=unreadable')
    return hashlib.sha256(' '.join(parts).encode()).hexdigest()


SERVER_STARTS_ENV = 'X4LS_SERVER_STARTS'
SERVER_START = re.compile(r'([2-8])=([A-Za-z0-9_]+)')


def server_starts_args(players, environ=None):
    """x4ls server's own starts for its drop-in slots (X4LS_SERVER_STARTS='K=GAMESTART,...', a test rig's: the headless proof
    puts its two players in different sectors): new-session's --start K=<start> --omit K=world (the slot's start's own ship
    only, as a hosted game's own_starts), slots 2..players; any other text refused."""
    text = (os.environ if environ is None else environ).get(SERVER_STARTS_ENV, '').strip()
    out = []
    for item in filter(None, (part.strip() for part in text.split(','))):
        m = SERVER_START.fullmatch(item)
        if not m or int(m.group(1)) > players:
            raise SystemExit(f'{SERVER_STARTS_ENV}: {item!r} is not K=GAMESTART for a slot 2..{players}')
        out += ['--start', f'{m.group(1)}={m.group(2)}', '--omit', f'{m.group(1)}=world']
    return out


SERVER_SETS_ENV = 'X4LS_SERVER_SETS'
SERVER_SET = re.compile(r'native_gate_[a-z0-9_]+=[^;]+')


def server_sets_args(environ=None):
    """x4ls server's own settings for its session (X4LS_SERVER_SETS='native_gate_KEY=LUA_VALUE;...', a test rig's: the headless
    proof's per-tick digest parts past the join, an A/B switch): new-session's --set for each, in the recipe every client
    plays, the joiners too; any other text refused."""
    text = (os.environ if environ is None else environ).get(SERVER_SETS_ENV, '').strip()
    out = []
    for item in filter(None, (part.strip() for part in text.split(';'))):
        if not SERVER_SET.fullmatch(item):
            raise SystemExit(f'{SERVER_SETS_ENV}: {item!r} is not native_gate_KEY=LUA_VALUE')
        out += ['--set', item]
    return out


def new_session_command(kit, players, mode, base_start, out, steam_fix=False, open_slots=(), game=None, lanes=None,
                        focus=True, display=None, gate_dll=None, story=False):
    """x4ls new-session for a hosted game: every slot starts in the session start's own ship; open slots (drop-in) start
    absent and are joined while the game runs. story: every slot 2..N (open ones too) plays the start's story as its own
    copy (--story 2..N, as the release check's cadet sessions; slot 1 plays the stock script). A slot with a start of its
    own (slot_starts) plays that start's story if it has one (--story-if), whatever story says. game and lanes: the
    lobby's own (its capture view goes beside its lane, not into the default lanes, where another session's capture may
    be). focus False: the capture's window never takes the keyboard focus (it runs beside an X4 the player looks at);
    display: its monitor. gate_dll: another file than the kit's own (make_release_kit.py, before the kit is written)."""
    command = [sys.executable, str(session.ROOT / 'tools' / 'x4ls.py'), 'new-session', '--base-start', base_start,
               '--players', str(players), '--mode', mode, '--gate-dll', str(Path(gate_dll or kit.gate_dll).resolve()),
               '--minutes', str(session.NO_LIMIT_MINUTES),
               '--out', str(Path(out).resolve())]   # absolute: new-session runs in this checkout, not where the kit was named
    if open_slots:
        command += ['--open', ','.join(map(str, sorted(open_slots)))]
    named = set()
    if server_slot():
        command += ['--set', f'native_gate_server_slot={server_slot()}']   # x4ls server: the same line on every client
        command += ['--save-every', str(SERVER_SAVE_EVERY)]
        starts = server_starts_args(players)
        named = {int(starts[i + 1].split('=')[0]) for i in range(0, len(starts), 4)}
        command += starts
        command += server_sets_args()
    for k, path in sorted(player_cards().items()):   # the players' own custom starts (set_player_cards)
        if k <= players and k not in named:
            command += ['--card', f'{k}={Path(path).resolve()}']
            named.add(k)
    picked = [k for k in sorted(slot_starts()) if k <= players and k not in named]
    for k in picked:   # each player's own pick of a game start (set_slot_starts), with that start's story if it has one
        command += ['--start', f'{k}={slot_starts()[k]}', '--omit', f'{k}=world']
        named.add(k)
    if picked:
        command += ['--story-if', ','.join(map(str, picked))]
    if player_cards():   # the host's rules (customstarts.host_rules): new-session checks them with the game's own prices
        from . import customstarts
        rules = customstarts.host_rules()
        command += [] if rules['creative'] else ['--no-creative-cards']
        command += ['--card-budget', str(rules['budget'])] if rules['budget'] is not None else []
        command += [] if rules.get('relations', True) else ['--no-card-relations']
        command += ['--card-relation-points', str(rules['relation_points'])] if rules.get('relation_points') is not None else []
    others = players_start_of(base_start)
    for k in range(2, players + 1) if others else ():   # a galaxy start: slots 2..N in the others' start, beside its galaxy
        if k not in named:
            command += ['--start', f'{k}={others}', '--omit', f'{k}=world']
    story_slots = [] if 1 in player_cards() else [k for k in range(2, players + 1) if k not in named]
    if story and story_slots:
        command += ['--story', ','.join(str(k) for k in story_slots)]
    if game:
        command += ['--game', str(game)]
    if lanes:
        command += ['--lanes', str(lanes)]
    if steam_fix:
        command.append('--steam-fix')
    if not focus:
        command.append('--no-focus')
    if display:
        command += ['--display', str(int(display))]
    return command


def test_free_gib(environ=None, commit=False):
    """TEST_FREE_ENV=<GB>[,<GB of commit left>] (a test): the free memory beside_fits judges by, nothing to give back; None
    without it. commit: the second figure (a resync's load in place asks for it: netlobby.inplace_memory_figures).
    @FILE: the figures stand in that file, read anew each time (a test that holds the players to a small PC writes it)."""
    text = (os.environ if environ is None else environ).get(TEST_FREE_ENV, '').strip()
    try:
        if text.startswith('@'):
            with open(text[1:], encoding='ascii') as f:
                text = f.read(100)
        text = text.partition(',')[2 if commit else 0].strip()
        return float(text) if text else None
    except (OSError, ValueError):
        return None


def beside_fits(free_gib=BESIDE_FREE_GIB, status=None, reclaim=0, commit=None, log=None):
    """True when this PC has the memory for a session's capture X4 beside an X4 that is open now: free physical memory
    plus what the open X4 gives back while it waits (reclaim: LobbyGame.trimmable; it is trimmed before the capture) at
    least free_gib, and Windows' commit left (RAM + page file not promised: what the capture X4 must be granted, the
    page X4's trimmed pages keep theirs) at least BESIDE_COMMIT_GIB. status: a test's stand-in for GlobalMemoryStatusEx
    ((available bytes) or None); commit: its stand-in for the commit left. Off Windows, or when Windows cannot be asked:
    True (the capture is tried; a failed one is made again with the other X4 closed). TEST_FREE_ENV: a test's free GB."""
    pretend = test_free_gib()
    if pretend is not None:
        available, reclaim, left = int(pretend * (1 << 30)), 0, None
    else:
        available = status() if status else available_memory()
        left = commit() if commit else (memory_status() or {}).get('commit_available') if status is None else None
    if available is None:
        return True
    fits = available + max(0, int(reclaim or 0)) >= free_gib * (1 << 30)
    if fits and left is not None and left < BESIDE_COMMIT_GIB * (1 << 30):
        fits = False
    if log is not None:
        gib = 1 << 30
        log(f'host: memory for a capture X4 beside: free {available / gib:.1f} GB + {int(reclaim or 0) / gib:.1f} GB the '
            f'page X4 gives back, commit left {"?" if left is None else f"{left / gib:.1f}"} GB: '
            f'{"fits" if fits else "does not fit"}' + (' (test setting)' if pretend is not None else ''))
    return fits


def empty_working_set(pid):
    """The working set of process `pid` emptied (K32EmptyWorkingSet): for this launcher's own X4 only. True when done."""
    if sys.platform != 'win32' or not pid:
        return False
    import ctypes
    from ctypes import wintypes
    try:
        kernel = ctypes.windll.kernel32
        kernel.OpenProcess.restype = wintypes.HANDLE
        handle = kernel.OpenProcess(0x0400 | 0x0100, False, int(pid))   # PROCESS_QUERY_INFORMATION | PROCESS_SET_QUOTA
        if not handle:
            return False
        try:
            return bool(kernel.K32EmptyWorkingSet(wintypes.HANDLE(handle)))
        finally:
            kernel.CloseHandle(wintypes.HANDLE(handle))
    except (OSError, AttributeError, ValueError):
        return False


def memory_status():
    """This PC's memory (GlobalMemoryStatusEx): {'total', 'available' (physical), 'commit_limit', 'commit_available'
    (what Windows can still promise: RAM + page file less what is promised)} in bytes, or None off Windows / unknown."""
    if sys.platform != 'win32':
        return None
    import ctypes

    class MemoryStatus(ctypes.Structure):
        _fields_ = [('length', ctypes.c_ulong), ('load', ctypes.c_ulong), ('total', ctypes.c_ulonglong),
                    ('available', ctypes.c_ulonglong), ('total_page', ctypes.c_ulonglong),
                    ('available_page', ctypes.c_ulonglong), ('total_virtual', ctypes.c_ulonglong),
                    ('available_virtual', ctypes.c_ulonglong), ('available_extended', ctypes.c_ulonglong)]
    status = MemoryStatus()
    status.length = ctypes.sizeof(MemoryStatus)
    try:
        if not ctypes.windll.kernel32.GlobalMemoryStatusEx(ctypes.byref(status)):
            return None
    except (OSError, AttributeError):
        return None
    return {'total': int(status.total), 'available': int(status.available),
            'commit_limit': int(status.total_page), 'commit_available': int(status.available_page)}


def process_memory(pid):
    """A process's {'private' (PrivateUsage: its commit), 'ws' (working set), 'peak' (the most commit it ever had)} in
    bytes (K32GetProcessMemoryInfo), or None (off Windows, gone, not allowed)."""
    if sys.platform != 'win32' or not pid:
        return None
    import ctypes
    from ctypes import wintypes

    class Counters(ctypes.Structure):
        _fields_ = [('cb', wintypes.DWORD), ('faults', wintypes.DWORD), ('peak_ws', ctypes.c_size_t),
                    ('ws', ctypes.c_size_t), ('peak_paged_pool', ctypes.c_size_t), ('paged_pool', ctypes.c_size_t),
                    ('peak_nonpaged_pool', ctypes.c_size_t), ('nonpaged_pool', ctypes.c_size_t),
                    ('pagefile', ctypes.c_size_t), ('peak_pagefile', ctypes.c_size_t), ('private', ctypes.c_size_t)]
    try:
        kernel = ctypes.windll.kernel32
        kernel.OpenProcess.restype = wintypes.HANDLE
        handle = kernel.OpenProcess(0x1000, False, int(pid))   # PROCESS_QUERY_LIMITED_INFORMATION
        if not handle:
            return None
        try:
            counters = Counters()
            counters.cb = ctypes.sizeof(Counters)
            if not kernel.K32GetProcessMemoryInfo(wintypes.HANDLE(handle), ctypes.byref(counters), counters.cb):
                return None
            return {'private': int(counters.private), 'ws': int(counters.ws), 'peak': int(counters.peak_pagefile)}
        finally:
            kernel.CloseHandle(wintypes.HANDLE(handle))
    except (OSError, AttributeError, ValueError):
        return None


def available_memory():
    """Free physical memory in bytes (GlobalMemoryStatusEx), or None."""
    if sys.platform != 'win32':
        return None
    import ctypes

    class MemoryStatus(ctypes.Structure):
        _fields_ = [('length', ctypes.c_ulong), ('load', ctypes.c_ulong), ('total', ctypes.c_ulonglong),
                    ('available', ctypes.c_ulonglong), ('total_page', ctypes.c_ulonglong),
                    ('available_page', ctypes.c_ulonglong), ('total_virtual', ctypes.c_ulonglong),
                    ('available_virtual', ctypes.c_ulonglong), ('available_extended', ctypes.c_ulonglong)]
    status = MemoryStatus()
    status.length = ctypes.sizeof(MemoryStatus)
    try:
        if not ctypes.windll.kernel32.GlobalMemoryStatusEx(ctypes.byref(status)):
            return None
    except (OSError, AttributeError):
        return None
    return int(status.available)


def count_restarts(text):
    """How often a player's X4 went away on the way into a game, from the log rows of one press (the helper's
    helper.log, the lobby's launcher.log, or both joined): every RESTART_MARK row (an X4 the player looked at closed so
    that another could start) and every SESSION_ALONE_MARK row (a session made while none of the player's X4s was open:
    its capture X4 came and went in that gap). One restart is the least a Steam-started X4 needs (its profile is the
    player's own); an X4 already in the multiplayer profile needs none."""
    rows = str(text or '').splitlines()
    return sum(1 for row in rows if RESTART_MARK in row or SESSION_ALONE_MARK in row)


def milestone_key(kit, milestone, keep_flight=False, players=None, new_start=None, open_slots=(),
                  slot_cards=None, slot_starts=None):
    """The folder name of a session continued from a milestone save: the save's and this kit's gate DLL's hashes, the
    form of the copy (r: the ships at rest, a session made before that is not taken again; f: their flight kept) and the
    form of its story copies (CONTINUE_COPIES: a session continued before 3 Dec has copies whose waiting steps keep the
    taken-out player objects, milestone.watch_copies; it is made again, not taken). A save continued by more players
    than it has (players: the session's count; new_start: the new players' start, or {slot: start} each one's; open_slots:
    the new players who join while it runs) or with per-slot custom starts (`slot_cards`, `slot_starts`) is kept under
    its own key, and so is one with mods the save was not made with (savemods.py)."""
    dll = kit.gate_dll
    if isinstance(new_start, dict):   # each new player's own start: a short hash of them (folder names stay short)
        new_start = 's' + hashlib.sha256(json.dumps(sorted((int(k), v) for k, v in new_start.items())).encode()).hexdigest()[:10]
    more = f'-p{int(players)}-{new_start or "own"}' if players else ''
    more += f"-o{''.join(map(str, sorted(open_slots)))}" if players and open_slots else ''
    if slot_cards or slot_starts:
        parts = []
        for k, card in sorted((int(k), v) for k, v in (slot_cards or {}).items()):
            sha = card.get('sha256') if isinstance(card, dict) else str(card)
            parts.append(f'c{k}={sha}')
        for k, sid in sorted((int(k), str(v)) for k, v in (slot_starts or {}).items()):
            parts.append(f's{k}={sid}')
        more += '-cs' + hashlib.sha256(' '.join(parts).encode()).hexdigest()[:8]
    from . import savemods
    return (f"continue-{'f' if keep_flight else 'r'}-{sha256_file(milestone)[:16]}-{sha256_file(dll)[:8] if dll else 'nogate'}"
            f"-{CONTINUE_COPIES}{more}{savemods.session_key(milestone)}")


def milestone_players(milestone, session=None):
    """The players of the session a milestone save belongs to (its sidecar), for x4ls host --milestone's default: those
    who played (milestone.played_players: drop-in slots nobody joined are left out)."""
    from . import milestone as continuing
    try:
        sidecar = continuing.read_sidecar(milestone, session)
        int(sidecar['session']['players'])
        return continuing.played_players(sidecar)
    except SystemExit as error:
        raise KitError(str(error)) from None
    except (KeyError, TypeError, ValueError):
        raise KitError(f'{milestone}: its sidecar names no players') from None


def milestone_session(kit, milestone, players, open_slots=(), progress=None, log=print, prepare=None, session=None, overlay=None,
                      keep_flight=False, new_start=None, game=None, ahead=False, slot_cards=None, slot_starts=None, card_rules=None):
    """x4ls host --milestone FILE: the session to host made from a milestone save (x4ls continue: every player as saved;
    no X4 runs, the save is used as it is) and kept in the kit's sessions/ by the save's and the gate's hash, so a second
    game from it needs nothing new. Joiners download its three files as any hosted session's and build their overlay from
    its recipe, the continued session's own block included (session.json 'continue', checked on their PC). game: this
    PC's X4 folder as the start found it (the lobby's, the helper's): the new players' starts and the story copies are
    read from its game data, unpacked once (milestone.game_data_root). A refusal's KitError keeps the continue's help
    (what the player can do; failure_lines)."""
    from . import milestone as continuing
    if kit.gate_dll is None:
        raise KitError('this kit has no gate DLL (native/x4lan_gate_64.dll): it cannot make a session')
    wanted = milestone_players(milestone, session)
    why = continuing.late_refusal(wanted, players)   # more players than the save has: new players (milestone.late_slots)
    if why:
        raise KitError(f'The game could not be continued: {why}.')
    more = players > wanted
    if new_start and not more:
        raise KitError('a start for new players needs more players than the save has')
    # Drop-in slots of a continued game: new players' (add-player 3, 9 Dec) and, since 11 Dec, returning players' who may
    # come later (they hot-join and get their ship and things back at the handover); never slot 1 (X4's own player).
    open_slots = tuple(sorted(int(k) for k in open_slots or ()))
    if open_slots and not set(open_slots) <= set(range(2, players + 1)):
        raise KitError(f'a continued game of {players} players has drop-in places 2..{players} only (player 1 loads with it)')
    from . import savedgames
    savedgames.keep_start(milestone, log)   # the way back to the release that made it
    key = milestone_key(kit, milestone, keep_flight, players if more else None, new_start if more else None, open_slots,
                        slot_cards=slot_cards, slot_starts=slot_starts)
    final = kit.sessions / key
    form = (players, open_slots, new_start if more else None, bool(keep_flight), session, overlay,
            tuple(sorted((int(k), v.get('sha256') if isinstance(v, dict) else str(v)) for k, v in (slot_cards or {}).items())),
            tuple(sorted((int(k), str(v)) for k, v in (slot_starts or {}).items())))
    t_prep = time.monotonic()
    with preparing(key, log):
        made = AHEAD_FORMS.pop(str(final), None)   # made ahead (prepare_ahead): taken only for the very same call
        if (final / 'overlay' / RECIPE).is_file() and (final / SESSION_SAVE).is_file():
            files = session_of_overlay(final / 'overlay', final / SESSION_SAVE)
            # (the key does not name the open places of the saved players: a session kept from a round that waited for them,
            # taken for one that opens their places, stopped at step 44 with a player nobody had, srvH65-2 30 Dec)
            opened = tuple(sorted(int(k) for k in files.recipe.get('open') or ()))
            if (made == form or made is None and opened == open_slots) \
                    and files.recipe.get('gate_dll_sha') == sha256_file(kit.gate_dll) and files.players == players \
                    and of_this_release(kit, final):
                if made is not None:
                    log(f'continue: the session made ahead at the save is taken ({key})')
                    from . import rejoin
                    rejoin.resync_step(log, 'taken')
                perflog.record('resync', 'continue_prepare_ms', (time.monotonic() - t_prep) * 1000.0,
                               cache_hit=True, ahead=bool(made is not None), players=players)
                return files
            _rmtree_retry(final)
        files = make_milestone_session(kit, milestone, players, open_slots, progress, log, prepare, session, overlay,
                                       keep_flight, new_start, game, more, key, final,
                                       slot_cards=slot_cards, slot_starts=slot_starts, card_rules=card_rules)
        perflog.record('resync', 'continue_prepare_ms', (time.monotonic() - t_prep) * 1000.0,
                       cache_hit=False, ahead=bool(ahead), players=players)
        if ahead:
            AHEAD_FORMS[str(final)] = form
        return files


# The resync's continued game prepared ahead (13 Dec, fastsync-1): the host's launcher makes it from the desync save as
# soon as that save is written, beside its X4's leave to the start menu and the ended round's end, instead of after the
# next round's CONTINUE (36 and 41 s of the owner's resyncs). One preparation of a key at a time (PREPARING): the
# CONTINUE that comes while the one made ahead runs waits for it and takes its result. AHEAD_FORMS: the call a session
# made ahead was made with (its folder -> form); a later call of another form (other drop-in slots: the key does not name
# them for a continue of the saved players) makes it again, as before.
PREPARING = {}
PREPARING_LOCK = threading.Lock()
AHEAD_FORMS = {}
AHEAD_PACKS = {}              # str(Path(snapshot).resolve()) -> savepack.PackJob (pre-packed beside the leave)
AHEAD_PACKS_LOCK = threading.Lock()
AHEAD_PACKS_MAX = 4
AHEAD_SWITCH = 'X4MP_PREPARE_AHEAD'   # '0': the continue prepares after the CONTINUE again (a before / after measurement)


def ahead_on():
    return os.environ.get(AHEAD_SWITCH, '1').strip() != '0'


def start_pack_ahead(files, pack_dir, preset=None, log=print):
    """Start packing `files.snapshot` with savepack.PackJob right after prepare_ahead finishes so packing overlaps
    X4's leave to the start menu. Returns the PackJob or None when packing is not wanted."""
    from . import nethost, savepack
    try:
        snap = Path(files.snapshot).resolve()
        size = snap.stat().st_size
    except (OSError, TypeError, AttributeError):
        return None
    if not nethost.pack_wanted(size):
        return None
    key = str(snap)
    with AHEAD_PACKS_LOCK:
        existing = AHEAD_PACKS.get(key)
        if existing is not None and not existing.stopped:
            return existing
        if len(AHEAD_PACKS) >= AHEAD_PACKS_MAX:
            oldest_key = next(iter(AHEAD_PACKS))
            old_job = AHEAD_PACKS.pop(oldest_key)
            old_job.stop()
        folder = Path(pack_dir)
        folder.mkdir(parents=True, exist_ok=True)
        dest = folder / f'ahead-{str(getattr(files, "sha256", "") or "save")[:16]}.pack'
        eff_preset = savepack.XZ_PRESET if preset is None else preset
        job = savepack.PackJob(snap, dest, preset=eff_preset)
        AHEAD_PACKS[key] = job
    log(f'resync: packing the continued save ahead for upload ({size / (1 << 20):.1f} MiB, beside the leave)')
    return job


def take_pack_ahead(snapshot):
    """Claim a pre-started savepack.PackJob for `snapshot` (if any), removing it from AHEAD_PACKS."""
    try:
        key = str(Path(snapshot).resolve())
    except (OSError, TypeError):
        return None
    with AHEAD_PACKS_LOCK:
        job = AHEAD_PACKS.pop(key, None)
    if job is not None and job.stopped:
        return None
    return job


def drop_packs_ahead():
    """Stop and clean up any unclaimed pre-started PackJobs (called when the launcher ends)."""
    with AHEAD_PACKS_LOCK:
        jobs = list(AHEAD_PACKS.values())
        AHEAD_PACKS.clear()
    for job in jobs:
        try:
            job.stop()
        except Exception:   # noqa: BLE001
            pass


class preparing:
    """with preparing(key, log): this thread alone prepares `key`; another one's preparation of it is waited for."""

    def __init__(self, key, log=print):
        self.key, self.log, self.event = key, log, None

    def __enter__(self):
        said = False
        while True:
            with PREPARING_LOCK:
                running = PREPARING.get(self.key)
                if running is None:
                    self.event = PREPARING[self.key] = threading.Event()
                    return self
            if not said:
                self.log('continue: the continued game is being prepared already (ahead, at the save): waited for')
                said = True
            running.wait()

    def __exit__(self, *exc):
        with PREPARING_LOCK:
            if PREPARING.get(self.key) is self.event:
                del PREPARING[self.key]
        self.event.set()
        return False


def prepare_ahead(kit, milestone, players, log=print, game=None, start=threading.Thread,
                  open_slots=(), pack_dir=None, **friends):
    """The session a resync's CONTINUE will ask for (milestone_session with the saved players and any open slots; friends:
    what those of the waiting room change in that call, new_start, slot_cards, card_rules, slot_starts),
    made now in a thread; when `pack_dir` is provided (master games), also kicks off savepack.PackJob immediately
    so both prepare and pack overlap X4's leave to the start menu. Returns the thread; a failure is only logged
    (the CONTINUE then makes it itself and says why)."""
    opened = tuple(sorted(int(k) for k in (open_slots or ())))

    def run():
        began = time.monotonic()
        try:
            files = milestone_session(kit, milestone, players, opened, None, log, game=game, ahead=True, **friends)
            log(f'resync: the continued game was prepared ahead in {time.monotonic() - began:.1f} s')
            from . import rejoin
            rejoin.resync_step(log, 'prepared')
            if pack_dir is not None and files is not None:
                start_pack_ahead(files, pack_dir, log=log)
        except (KitError, OSError, ValueError, SystemExit) as error:
            log(f'resync: the continued game was not prepared ahead ({error}): the continue makes it')
    worker = start(target=run, name='netkit-prepare-ahead', daemon=True)
    worker.start()
    return worker


def make_milestone_session(kit, milestone, players, open_slots, progress, log, prepare, session, overlay, keep_flight,
                           new_start, game, more, key, final, slot_cards=None, slot_starts=None, card_rules=None):
    """milestone_session's making of the session (see there), in kit.sessions/<key>.new-<time>, then renamed to final."""
    from . import milestone as continuing
    kit.sessions.mkdir(parents=True, exist_ok=True)
    work = kit.sessions / f'{key}.new-{int(time.time())}'
    if progress:
        progress(0.2)
    try:
        make = prepare or (continuing.prepare_apart if continuing.apart_on() else continuing.prepare)
        opts = continuing.ContinueOptions(milestone=Path(milestone), gate_dll=kit.gate_dll, out=work, session=session, overlay=overlay,
                                          keep_flight=keep_flight, players=players if more else None,
                                          new_start=new_start if more else None, open=open_slots,
                                          game=Path(game) if game else None,
                                          slot_cards=dict(slot_cards or {}), slot_starts=dict(slot_starts or {}))
        if card_rules is not None:
            opts.card_rules = dict(card_rules)
        make(opts, log=log)
    except SystemExit as error:
        shutil.rmtree(work, ignore_errors=True)
        refusal = KitError(refusal_reason(error, milestone))
        refusal.help = getattr(error, 'help', None)
        refusal.save = Path(milestone).name   # the save is what cannot be continued, not the kit: another one may
        raise refusal from None
    if kit.kind == 'release':
        mark_built(kit, work)
    _replace_dir(work, final)
    if progress:
        progress(1.0)
    return session_of_overlay(final / 'overlay', final / SESSION_SAVE)


def make_session(kit, players, mode=HOST_SESSION_MODE, base_start=HOST_SESSION_START, progress=None, log=print,
                 cancelled=None, popen=None, steam_fix=False, open_slots=(), game=None, lanes=None, beside=False,
                 display=None, story=None, background=False, clean=None, same_x4=None):
    """Make the session to host (x4ls new-session: a capture client on the capture profile) and keep it in the kit's
    sessions/. progress(fraction) follows new-session's lines. Returns SessionFiles.
    beside: an X4 the player looks at stays open meanwhile (the Multiplayer page, which shows the progress): the capture
    is told so (X4LS_BESIDE=1) and its window never takes the keyboard focus. The caller frees that X4's instance mutex
    first (a launcher client's is free once it reached its start menu; a Steam-started X4's: steamplay). Without beside,
    no X4 of the player's runs: the capture then is the only X4 (SESSION_ALONE_MARK, a restart in count_restarts).
    background (netprep.py: the first game, prepared while nobody hosts, joins or plays): as beside, and new-session and
    its capture X4 run below normal priority, the capture window stays behind every other window and keeps no instance
    mutex (X4LS_BACKGROUND=1: the player may start an X4 meanwhile); SESSION_BACKGROUND_MARK, no restart.
    story: every slot 2..N plays the start's story as its own copy (new_session_command); None: as this PC's game data
    says for this start (start_story; the default start, Discover, has none).
    cancelled (an Event) ends new-session with its capture X4 at once (the process tree), and the capture's record and
    game view go (clean: a test's stand-in for clean_capture)."""
    if kit.gate_dll is None:
        raise KitError('this kit has no gate DLL (native/x4lan_gate_64.dll): it cannot make a session')
    if story is None:
        story = False if base_start == HOST_SESSION_START else start_story(base_start, game, log=log)
    beside = beside or background
    key = host_session_key(kit, players, mode, base_start, open_slots)
    final = kit.sessions / key
    work = kit.sessions / f'{key}.new-{int(time.time())}'
    kit.sessions.mkdir(parents=True, exist_ok=True)
    command = new_session_command(kit, players, mode, base_start, work, steam_fix, open_slots, game, lanes,
                                  focus=not beside and display is None, display=display, story=story)
    env = dict(os.environ, X4LS_BESIDE='1') if beside else None
    if background:
        env['X4LS_BACKGROUND'] = '1'
    handoff = None
    if same_x4 is not None and not background:   # the host's own X4 makes the capture (netlobby.SAME_X4_ENV)
        handoff = kit.sessions / f'{key}.handoff-{int(time.time())}'
        env = dict(env if env is not None else os.environ, **{session.CAPTURE_HANDOFF_ENV: str(handoff.resolve())})
    mark = SESSION_BACKGROUND_MARK if background else SESSION_BESIDE_MARK if beside else SESSION_ALONE_MARK
    log(f'{mark}: {players} players'
        + (f', drop-in slots {",".join(map(str, sorted(open_slots)))}' if open_slots else '')
        + (f', start {base_start}' if base_start != HOST_SESSION_START else '') + (', a story per player' if story else '')
        + (' (in the background, below normal priority)' if background else
           ' (the X4 the player looks at stays open)' if beside else ' (no X4 of the player is open meanwhile)'))
    log('netplay: making the session: ' + ' '.join(command[1:]))
    started = time.time()
    reached = 0.05
    tail = []
    capture_started = False   # its capture X4 started (SESSION_MARKS' first): a failure before it is no X4's (retry_alone)
    popen = popen or subprocess.Popen   # looked up now, so that a test's patch of subprocess applies
    options = {'env': env} if env is not None else {}
    if background and sys.platform == 'win32':
        options['creationflags'] = BELOW_NORMAL_PRIORITY | NO_WINDOW
    proc = popen(command, cwd=session.ROOT, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True,
                 encoding='utf-8', errors='replace', **options)
    ended = threading.Event()
    if cancelled is not None:   # new-session prints rarely while X4 loads: a cancel must not wait for its next line
        threading.Thread(target=end_on_cancel, args=(proc, cancelled, ended), name='session-cancel', daemon=True).start()
    if handoff is not None:
        threading.Thread(target=serve_handoff, args=(handoff, same_x4, ended, log), name='session-same-x4',
                         daemon=True).start()
    try:
        for line in proc.stdout:
            tail = (tail + [line.rstrip()])[-20:]
            capture_started = capture_started or SESSION_MARKS[0][0] in line
            if any(mark in line for mark in KEPT_ROWS):   # what new-session cleaned or found: in the launcher's log
                log('netplay: new-session: ' + line.strip())
            for mark_text, fraction in SESSION_MARKS:
                if mark_text in line:
                    reached = max(reached, fraction)
            if progress:
                progress(session_progress(reached, time.time() - started))
            if cancelled is not None and cancelled.is_set():
                kill_tree(proc)
                break
        code = proc.wait()
    finally:
        ended.set()
        if proc.poll() is None:
            kill_tree(proc)
        if handoff is not None:
            shutil.rmtree(handoff, ignore_errors=True)
    if cancelled is not None and cancelled.is_set():
        (clean or clean_capture)(log)
        shutil.rmtree(work, ignore_errors=True)
        raise KitError('cancelled')
    if code:
        shutil.rmtree(work, ignore_errors=True)
        why = [line for line in tail if session.CAPTURE_WHY in line][-1:]   # a capture says why; else what came last
        error = KitError('The session could not be made: ' + ' | '.join(line for line in why + tail[-1 if why else -3:] if line))
        from . import newsession, steamwhy   # steamwhy reads modules that read this one
        # an X4 that does not reach Steam: with the player's own closed it would not either (retry_alone)
        error.capture_started = capture_started and not any(steamwhy.LEFT in line for line in why)
        error.own_files = any(newsession.OVERLAY_REFUSED in line for line in tail)
        dt_ms = (time.time() - started) * 1000.0
        perflog.record('host', 'new_session_capture', dt_ms, players=players, start=base_start,
                       mode=mode, beside=bool(beside), ok=False)
        log(f'host: capture failed {int(dt_ms)} ms (its capture X4 '
            + ('had started)' if capture_started else 'never started)')
            + (': its save was made, our own files for the game were not' if error.own_files else ''))
        raise error
    _replace_dir(work, final)
    portable_session(final)   # its files named the work folder, which is gone now
    mark_built(kit, final)
    seconds = time.time() - started
    perflog.record('host', 'new_session_capture', seconds * 1000.0, players=players, start=base_start,
                   mode=mode, beside=bool(beside), ok=True)
    log(f'host: capture {int(seconds * 1000)} ms ({key}; beside an open X4: {"yes" if beside else "no"})')
    note_capture_seconds(kit, seconds)
    prune_sessions(kit, keep_also=(final.name,), log=log)
    if progress:
        progress(1.0)
    return session_of_overlay(final / 'overlay', final / SESSION_SAVE)


def serve_handoff(folder, same_x4, ended, log=print, poll_s=0.5):
    """make_session's side of session.capture_handed_off: each capture request new-session writes into `folder` is
    made by same_x4(request) (netlobby.LobbyBackend.same_x4_capture: the host's own X4), its answer written back; until
    `ended` (new-session ended). An exception is a 'declined' answer (the capture X4 of before then)."""
    folder = Path(folder)
    request_path, done_path = folder / session.HANDOFF_REQUEST, folder / session.HANDOFF_DONE
    while not ended.is_set():
        if request_path.is_file():
            try:
                request = json.loads(request_path.read_text(encoding='utf-8'))
                request_path.unlink()
                request.setdefault('save_to', str(folder / 'same-x4-save.xml.gz'))
                answer = same_x4(request)
            except Exception as error:   # noqa: BLE001 - said; new-session makes the capture as before
                log(f'host: this X4 makes the capture: no ({type(error).__name__}: {error})')
                answer = {'outcome': 'declined', 'rows': [f'{type(error).__name__}: {error}']}
            part = folder / (session.HANDOFF_DONE + '.part')
            part.write_text(json.dumps(answer), encoding='utf-8')
            part.replace(done_path)
        ended.wait(poll_s)


KEEP_SESSIONS_ENV = 'X4MP_HOST_KEEP_SESSIONS'
KEEP_SESSIONS = 6            # the newest kept host sessions (each ~25 MB save + ~15 MB overlay); older ones go
CAPTURE_SECONDS = 'host-capture-s.json'   # in the kit's sessions/: this PC's last capture, for the page's miss line


def keep_sessions(environ=None):
    try:
        return max(1, int((os.environ if environ is None else environ).get(KEEP_SESSIONS_ENV, KEEP_SESSIONS)))
    except ValueError:
        return KEEP_SESSIONS


def prune_sessions(kit, keep_also=(), log=print, keep=None):
    """The kit's kept host sessions (sessions/host-*: a per-PC cache made here, never shipped) bounded to the newest
    keep (KEEP_SESSIONS) by their folder's time; keep_also (the one just made) stays. Returns the names removed."""
    keep = keep_sessions() if keep is None else keep
    try:
        found = [path for path in Path(kit.sessions).iterdir()
                 if path.is_dir() and path.name.startswith('host-') and '.new-' not in path.name]
    except (OSError, TypeError):
        return []
    found.sort(key=lambda path: path.stat().st_mtime, reverse=True)
    removed = []
    for path in found[keep:]:
        if path.name in keep_also:
            continue
        shutil.rmtree(path, ignore_errors=True)
        removed.append(path.name)
    if removed:
        log(f'host: kept sessions bounded to the newest {keep}: removed {", ".join(removed)}')
    return removed


def note_capture_seconds(kit, seconds):
    try:
        Path(kit.sessions, CAPTURE_SECONDS).write_text(json.dumps({'seconds': round(float(seconds), 1)}), encoding='utf-8')
    except Exception:   # noqa: BLE001 - only the page's estimate
        pass


def capture_seconds(kit):
    """This PC's last capture in seconds (note_capture_seconds), else CAPTURE_TYPICAL_S."""
    try:
        return float(json.loads(Path(kit.sessions, CAPTURE_SECONDS).read_text(encoding='utf-8'))['seconds'])
    except Exception:   # noqa: BLE001 - none made yet here (read_json would raise KitError, a SystemExit)
        return float(CAPTURE_TYPICAL_S)


def miss_text(kit):
    """The page's line for a game this PC has not made before (a cache miss)."""
    return (f"Making this game's first save: about {int(round(capture_seconds(kit) / 10.0) * 10) or 10} seconds: "
            'later starts of the same game are instant.')


def dlc_differs(snapshot, install):
    """True when a kept session's save was made with other official DLCs than a new game made here now has (this PC's
    without the ones the host turned off, dlcs.py): it is made again rather than played with a DLC left out or refused."""
    from . import dlcs, game
    try:
        return set(game.leave_out_for(snapshot, install, lambda text: None)) != set(dlcs.left_out(game.installed_dlcs(install)))
    except SystemExit:   # the save uses a DLC this PC does not run
        return True


def kill_tree(proc):
    """new-session ended with its own children (its capture X4): proctree.kill on Windows (never taskkill /T, which
    also ended unrelated programs whose dead parent had that PID), else the process alone."""
    if proc.poll() is not None:
        return
    if sys.platform == 'win32' and isinstance(getattr(proc, 'pid', None), int):
        from . import proctree
        proctree.kill(proc.pid)
    if proc.poll() is None:
        try:
            proc.kill()
        except OSError:
            pass


def end_on_cancel(proc, cancelled, ended):
    while not ended.is_set() and proc.poll() is None:
        if cancelled.wait(0.5):
            if not ended.is_set():
                kill_tree(proc)
            return


CAPTURE_STATE = 'x4ls'   # .local/x4ls/session.json: what a capture records (its X4 and its game view) while it runs


def clean_capture(log=print, state_dir=None):
    """After a cancelled capture: its record (a capture's run folder is snapshot-...) and what it names, gone, so that
    the next capture is not refused ('a previous session is still recorded'). Another kind of record stays."""
    state_dir = Path(state_dir) if state_dir else session.ROOT / '.local' / CAPTURE_STATE
    path = state_dir / 'session.json'
    try:
        data = json.loads(path.read_text(encoding='utf-8'))
    except (OSError, ValueError):
        return False
    if not isinstance(data, dict) or not Path(str(data.get('run') or '')).name.startswith('snapshot-'):
        return False
    try:
        log(f'netplay: {session.clean(state_dir)} (the cancelled capture)')
    except (OSError, SystemExit, ValueError) as error:
        log(f'netplay: the cancelled capture could not be cleaned up: {error}')
        return False
    return True


# ---- a kept session made by another release of the same gate DLL (an older kit's ready-made one) ----
BUILT_FILE = 'built-with.json'   # beside a kept session's overlay: the release whose code built it, and its manifest
KEPT_SUFFIX = '.kept'            # a host session the installer set aside during an upgrade (make_playtest_msi KeepSessions)


def mark_built(kit, folder):
    folder = Path(folder)
    manifest = folder / SHIPPED_FOLDER / OVERLAY_MANIFEST
    data = {'release': kit.release, 'manifest': sha256_file(manifest) if manifest.is_file() else None}
    (folder / BUILT_FILE).write_text(json.dumps(data, indent=1, sort_keys=True) + '\n', encoding='utf-8')
    return data


def built_by_this_kit(kit, folder):
    """True when this kit's code built the kept session's overlay as it is now (BUILT_FILE)."""
    folder = Path(folder)
    try:
        data = json.loads((folder / BUILT_FILE).read_text(encoding='utf-8'))
    except (OSError, ValueError):
        return False
    manifest = folder / SHIPPED_FOLDER / OVERLAY_MANIFEST
    return (isinstance(data, dict) and data.get('release') == kit.release
            and data.get('manifest') == (sha256_file(manifest) if manifest.is_file() else None))


def of_this_release(kit, folder):
    """A continued or joined game kept in folder may be played again: its scripts, and a continued one's copy of the save,
    are the work of the release that made them, and a hotfix may change those with the same gate DLL."""
    return kit.kind != 'release' or built_by_this_kit(kit, folder)


def current_session(kit, files, log=print, run=None):
    """A kept host session as this kit hosts it: the save and its recipe as they are (the capture, the expensive part,
    is the gate DLL's: cached_session checked it), its overlay built by this kit's own code. An older release of the same
    gate DLL (a kit that shipped ready-made sessions, a session made before an update) built it with its own Lua and
    scripts, which this kit's joiners would not run: it is built again from its recipe (as a joiner builds it) and
    replaces the old one when it differs. Only a release kit's sessions (BUILT_FILE names the release). Returns
    SessionFiles (files itself when nothing changed)."""
    if kit.kind != 'release':
        return files
    folder = Path(files.overlay).parent
    if built_by_this_kit(kit, folder):
        return files
    with FolderLock(folder / 'overlay.lock'):   # the helper's tidy and a Host may come at once (two processes)
        if built_by_this_kit(kit, folder):
            return session_of_overlay(folder / SHIPPED_FOLDER, folder / SESSION_SAVE)
        return rebuild_session(kit, folder, log, run)


class FolderLock:
    """A lock file between processes (O_EXCL); one left by an ended process is taken over after stale seconds."""

    def __init__(self, path, stale=300, wait=600):
        self.path, self.stale, self.wait = Path(path), stale, wait

    def __enter__(self):
        end = time.time() + self.wait
        while True:
            try:
                os.close(os.open(self.path, os.O_CREAT | os.O_EXCL | os.O_WRONLY))
                return self
            except FileExistsError:
                try:
                    if time.time() - self.path.stat().st_mtime > self.stale:
                        self.path.unlink()
                        continue
                except OSError:
                    continue
                if time.time() > end:
                    raise KitError(f'{self.path.parent.name} is being built by another process for too long') from None
                time.sleep(0.5)

    def __exit__(self, *exc):
        try:
            self.path.unlink()
        except OSError:
            pass
        return False


def rebuild_session(kit, folder, log=print, run=None):
    recipe = validate_recipe(read_json(folder / SHIPPED_FOLDER / RECIPE))
    recipe['minutes'] = session.game_minutes(recipe['minutes'])
    fresh = folder / 'overlay.new'
    for leftover in (fresh, folder / 'overlay.new.base', folder / 'overlay.old'):
        shutil.rmtree(leftover, ignore_errors=True)
    log(f'netplay: the kept session {folder.name} was built by another release: its overlay is built again with this one')
    with perflog.span('host', 'overlay_build', rebuild=True):
        build_overlay(recipe, folder / SESSION_SAVE, kit.gate_dll, fresh, log=log, run=run)
    shutil.rmtree(folder / 'overlay.new.base', ignore_errors=True)
    (folder / 'build-session.json').unlink(missing_ok=True)
    old_manifest = folder / SHIPPED_FOLDER / OVERLAY_MANIFEST
    same = (old_manifest.is_file() and (fresh / OVERLAY_MANIFEST).is_file()
            and json.loads(old_manifest.read_text(encoding='utf-8')) == json.loads((fresh / OVERLAY_MANIFEST).read_text(encoding='utf-8')))
    if same:
        shutil.rmtree(fresh)
    else:
        _rename_retry(folder / SHIPPED_FOLDER, folder / 'overlay.old')
        _rename_retry(fresh, folder / SHIPPED_FOLDER)
        shutil.rmtree(folder / 'overlay.old', ignore_errors=True)
        log(f'netplay: the kept session {folder.name} has this release\'s overlay now')
    mark_built(kit, folder)
    return session_of_overlay(folder / SHIPPED_FOLDER, folder / SESSION_SAVE)


def restore_kept_sessions(kit, log=print):
    """The host sessions an upgrade's installer set aside (host-*.kept: an older X4 Online's ready-made sessions, which
    its removal would delete) back under their names, when they are of this kit's gate DLL (cached_session takes them
    then); those of another gate DLL could never be hosted here and go. Returns the names restored."""
    root = kit.sessions
    if not root.is_dir():
        return []
    dll = kit.gate_dll
    dll_part = sha256_file(dll)[:8] if dll else None
    restored = []
    for folder in sorted(root.glob('host-*' + KEPT_SUFFIX)):
        name = folder.name
        while name.endswith(KEPT_SUFFIX):
            name = name[:-len(KEPT_SUFFIX)]
        match = HOST_KEY.fullmatch(name)
        try:
            if not folder.is_dir():
                continue
            if match is None or match.group('dll') != dll_part or (root / name).exists():
                shutil.rmtree(folder)
                log(f'netplay: the set-aside session {folder.name} is not this release\'s (or is here twice): removed')
                continue
            folder.rename(root / name)
        except OSError as error:
            log(f'netplay: the set-aside session {folder.name} stays for now: {error}')
            continue
        restored.append(name)
        log(f'netplay: the kept session {name} of the release before is this one\'s too (the same gate DLL)')
    return restored


def local_save(kit, sha):
    """A session save this PC keeps already whose SHA-256 is sha (a base-start template tpl-*, a host session host-*
    made or shipped here, or a game joined before), or None: a joiner then needs no download of it. Every kept session's
    recipe (or template's session.json) names its save's hash; the file found is hashed again before it is trusted."""
    if not isinstance(sha, str) or not HEX64.fullmatch(sha) or not kit.sessions.is_dir():
        return None
    for folder in sorted(kit.sessions.iterdir()):
        save = folder / SESSION_SAVE
        if not folder.is_dir() or not save.is_file() or folder.name.endswith(KEPT_SUFFIX):
            continue
        named = None
        for recipe_path in (folder / SHIPPED_FOLDER / RECIPE, folder / RECIPE):
            try:
                named = json.loads(recipe_path.read_text(encoding='utf-8')).get('snapshot_sha')
            except (OSError, ValueError, AttributeError):
                continue
            if named:
                break
        if not named:
            try:
                snap = json.loads((folder / SESSION_JSON).read_text(encoding='utf-8')).get('snapshot')
                named = snap.get('sha256') if isinstance(snap, dict) else None
            except (OSError, ValueError, AttributeError):
                named = None
        if named == sha and sha256_file(save) == sha:
            return save
    return None


def local_save_for_delta(kit, sha):
    """Find a local base save matching `sha` for resync delta reconstruction.

    Tries exact gzip SHA-256 match first (local_save); falls back to a kept session whose recipe names
    `snapshot_sha == sha` (covers cross-platform Linux zlib-ng joiners whose repacked gzip bytes differ while
    their decompressed XML is identical; savepack.unpack_delta verifies base_xml_sha256 strictly)."""
    exact = local_save(kit, sha)
    if exact is not None:
        return exact
    if not isinstance(sha, str) or not HEX64.fullmatch(sha) or not kit.sessions.is_dir():
        return None
    for folder in sorted(kit.sessions.iterdir()):
        save = folder / SESSION_SAVE
        if not folder.is_dir() or not save.is_file() or folder.name.endswith(KEPT_SUFFIX):
            continue
        for recipe_path in (folder / SHIPPED_FOLDER / RECIPE, folder / RECIPE):
            try:
                named = json.loads(recipe_path.read_text(encoding='utf-8')).get('snapshot_sha')
            except (OSError, ValueError, AttributeError):
                continue
            if named == sha:
                return save
    return None


# ---- a session as a release kit ships it ----
def portable_snapshot(data):
    """session.json's form without the path of the PC that made it: the save is named by its file name (beside
    session.json, and beside the overlay folder). Returns (data, changed)."""
    if not isinstance(data, dict) or not isinstance(data.get('snapshot'), dict):
        return data, False
    if data['snapshot'].get('path') == SESSION_SAVE:
        return data, False
    out = json.loads(json.dumps(data))
    out['snapshot']['path'] = SESSION_SAVE
    return out, True


def write_session_json(path, data):
    Path(path).write_text(json.dumps(data, indent=1, sort_keys=True) + '\n', encoding='utf-8')


def portable_session(folder):
    """A kept session (folder: session.json, the save, overlay/) without this PC's paths: session.json, the overlay's
    session.json and its recipe's session name the save by its file name; the overlay's manifest follows the files that
    changed. Nothing X4 reads changes (the recipe and session.json are the launcher's), and a session made since 24 Nov
    named its work folder there, which make_session renames anyway. Returns the files rewritten."""
    folder = Path(folder)
    changed = []
    for path in (folder / SESSION_JSON, folder / SHIPPED_FOLDER / SESSION_JSON):
        if path.is_file():
            data, rewritten = portable_snapshot(read_json(path))
            if rewritten:
                write_session_json(path, data)
                changed.append(path)
    recipe_path = folder / SHIPPED_FOLDER / RECIPE
    if recipe_path.is_file():
        recipe = read_json(recipe_path)
        data, rewritten = portable_snapshot(recipe.get('session'))
        if rewritten:
            recipe['session'] = data
            write_session_json(recipe_path, recipe)
            changed.append(recipe_path)
    manifest_path = folder / SHIPPED_FOLDER / OVERLAY_MANIFEST
    if changed and manifest_path.is_file():
        manifest = json.loads(manifest_path.read_text(encoding='utf-8'))
        for path in changed:
            if path.parent == folder / SHIPPED_FOLDER and path.name in manifest:
                manifest[path.name] = sha256_file(path)
        manifest_path.write_text(json.dumps(manifest, indent=2) + '\n', encoding='utf-8')   # as native_gate_scenarios.write_manifest
    return changed


def ship_session(source, target):
    """A host session as a release kit holds it (make_release_kit.py): from the folder x4ls new-session made, only
    SHIPPED_FILES and the overlay (no capture overlay, no base overlay), and portable_session's form. Returns target."""
    source, target = Path(source), Path(target)
    if target.exists():
        raise KitError(f'{target} exists')
    if not (source / SHIPPED_FOLDER / RECIPE).is_file() or not (source / SESSION_SAVE).is_file():
        raise KitError(f'{source} is not a session folder (no overlay/{RECIPE} or {SESSION_SAVE})')
    target.mkdir(parents=True)
    for name in SHIPPED_FILES:
        if (source / name).is_file():
            shutil.copyfile(source / name, target / name)
    shutil.copytree(source / SHIPPED_FOLDER, target / SHIPPED_FOLDER, ignore=shutil.ignore_patterns('__pycache__'))
    portable_session(target)
    return target


def host_sessions(kit):
    """{folder name: SessionFiles} of the host sessions in the kit's sessions/ that this kit can host as they are
    (cached_session's checks: its gate DLL, no fixture, the players and open slots of its name)."""
    found = {}
    root = kit.sessions
    if not root.is_dir() or kit.gate_dll is None:
        return found
    for folder in sorted(root.glob('host-*')):
        match = HOST_KEY.fullmatch(folder.name)
        if not folder.is_dir() or not match:
            continue
        opened = tuple(int(slot) for slot in match.group('open').split('_')) if match.group('open') else ()
        try:
            files = cached_session(kit, int(match.group('players')), match.group('mode'), match.group('start'), opened)
        except KitError:
            files = None
        if files is not None:
            found[folder.name] = files
    return found


HOST_KEY = re.compile(r'host-(?P<start>[a-z0-9_]+)-(?P<players>[2-8])p(?:-open(?P<open>[2-8](?:_[2-8])*))?'
                      r'-(?P<mode>coop|factions)-(?P<dll>[0-9a-f]{8}|nogate)-' + HOST_SESSION_FORM)
JOINED_KEY = re.compile(r'joined-[0-9a-f]{16}-[0-9a-f]{12}')


def joined_sessions(kit):
    """{folder name: SessionFiles} of the games this kit joined before whose overlay was built here with this kit's gate
    DLL (joined_session's folders), newest first."""
    found = {}
    root = kit.sessions
    if not root.is_dir() or kit.gate_dll is None:
        return found
    dll_sha = sha256_file(kit.gate_dll)
    folders = [folder for folder in root.glob('joined-*') if JOINED_KEY.fullmatch(folder.name)]
    for folder in sorted(folders, key=lambda path: path.stat().st_mtime, reverse=True):
        overlay = folder / SHIPPED_FOLDER
        if not (overlay / RECIPE).is_file() or not (overlay / OVERLAY_MANIFEST).is_file() or not (folder / SESSION_SAVE).is_file():
            continue
        try:
            files = session_of_overlay(overlay, folder / SESSION_SAVE)
        except KitError:
            continue
        if files.recipe.get('gate_dll_sha') == dll_sha and of_this_release(kit, folder):
            found[folder.name] = files
    return found


CONTINUE_KEY = re.compile(r'continue-[rf]-[0-9a-f]{16}-(?:[0-9a-f]{8}|nogate)(?:-c\d+)?')


def continued_sessions(kit):
    """{folder name: SessionFiles} of the games this kit continued from a save (milestone_session's folders) whose
    overlay was made with this kit's gate DLL, newest first: an X4 that waits with one takes a session of the same
    kind in place (netlobby.LobbyBackend.kept_session)."""
    found = {}
    root = kit.sessions
    if not root.is_dir() or kit.gate_dll is None:
        return found
    dll_sha = sha256_file(kit.gate_dll)
    folders = [folder for folder in root.glob('continue-*') if CONTINUE_KEY.fullmatch(folder.name)]
    for folder in sorted(folders, key=lambda path: path.stat().st_mtime, reverse=True):
        overlay = folder / SHIPPED_FOLDER
        if not (overlay / RECIPE).is_file() or not (overlay / OVERLAY_MANIFEST).is_file() or not (folder / SESSION_SAVE).is_file():
            continue
        try:
            files = session_of_overlay(overlay, folder / SESSION_SAVE)
        except KitError:
            continue
        if files.recipe.get('gate_dll_sha') == dll_sha and of_this_release(kit, folder):
            found[folder.name] = files
    return found


def session_progress(reached, elapsed):
    """Between new-session's marks the capture runs about three minutes: the bar moves with the time meanwhile."""
    if reached >= 0.7:
        return reached
    estimate = 0.15 + 0.55 * min(1.0, elapsed / CAPTURE_TYPICAL_S)
    return min(0.69, max(reached, estimate if reached >= 0.15 else reached))


def sanitized(data):
    """session.json (or a recipe's session) without this PC's paths: the save is named by its file name only
    (NETPLAY.md: nothing personal is published, no paths)."""
    if not isinstance(data, dict):
        return data
    out = json.loads(json.dumps(data))
    snapshot = out.get('snapshot')
    if isinstance(snapshot, dict) and 'path' in snapshot:
        snapshot['path'] = SESSION_SAVE
    return out


def upload_files(files, folder, kit=None, log=None, dlcs=None):
    """The host's three files for the master (or for LAN joiners), in folder: {name: path}. session.json and the recipe
    are copies without paths; the save is the session's own file. On linux-native with a release kit, recipe['gate_dll_sha']
    is normalized to the kit's release.json Windows gate_dll_sha256 (preserving gate_so_sha for native Linux joiners) so
    Windows/Proton joiners of the same release accept the recipe. The recipe's 'switches': this PC's simulation switches as
    they are now, for every joiner (hostswitches.host_list; its log row goes to log). dlcs: when given ({DLC id: version}),
    refreshes the served recipe's 'dlcs' field to reflect the host's live active DLCs."""
    folder = Path(folder)
    folder.mkdir(parents=True, exist_ok=True)
    recipe = dict(files.recipe, switches=hostswitches.host_list(log))
    if isinstance(dlcs, dict):
        recipe['dlcs'] = {str(k): str(v) for k, v in sorted(dlcs.items())}
    if linuxplat.is_native_linux() and kit is not None:
        win_sha = str((getattr(kit, 'release_info', None) or {}).get('gate_dll_sha256') or '').strip().lower()
        if HEX64.fullmatch(win_sha):
            if recipe.get('gate_dll_sha') and not recipe.get('gate_so_sha') and recipe['gate_dll_sha'] != win_sha:
                recipe['gate_so_sha'] = recipe['gate_dll_sha']
            recipe['gate_dll_sha'] = win_sha
    recipe['session'] = sanitized(recipe.get('session'))
    described = recipe['session'] or {'format': 'x4ls-netplay-session-1', 'players': files.players,
                                      'mode': recipe.get('mode'), 'snapshot': {'path': SESSION_SAVE, 'sha256': files.sha256}}
    (folder / RECIPE).write_text(json.dumps(recipe, indent=1, sort_keys=True) + '\n', encoding='utf-8')
    (folder / SESSION_JSON).write_text(json.dumps(described, indent=1, sort_keys=True) + '\n', encoding='utf-8')
    return {SESSION_JSON: folder / SESSION_JSON, SESSION_SAVE: Path(files.snapshot), RECIPE: folder / RECIPE}


def described_files(paths):
    """{name: {size, sha256}} of upload_files' result (what a LAN host tells its joiners)."""
    return {name: {'size': Path(path).stat().st_size, 'sha256': sha256_file(path)} for name, path in paths.items()}


# ---- the joiner's checks ----
def lua_literal_ok(text, depth=0):
    """True for a Lua literal of plain data: a number, true/false, a quoted word, or a table of those (items positional or
    keyed by a plain name: {save=true,watch={}})."""
    text = text.strip()
    if text in ('true', 'false') or LUA_NUMBER.fullmatch(text) or LUA_WORD.fullmatch(text):
        return True
    if not (text.startswith('{') and text.endswith('}')) or depth >= TABLE_DEPTH_MAX:
        return False
    inner = text[1:-1].strip()
    if not inner:
        return True
    return all(lua_literal_ok(table_value(item), depth + 1) for item in split_table(inner))


def table_value(item):
    """A table item's value: name = VALUE gives VALUE when the name is a plain Lua name, any other item itself. A test
    session's set native_gate_milestones={save=true,watch={}} came into a continued game's recipe and its joiner refused
    the whole game (hs3, 7 Dec)."""
    key, equals, value = item.partition('=')
    if equals and LUA_NAME.fullmatch(key.strip()) and not value.startswith('='):
        return value
    return item


def split_table(inner):
    """The items of a table literal's inside, split at its own commas (not those of a nested table)."""
    items = []
    level = 0
    current = ''
    for ch in inner:
        if ch == '{':
            level += 1
        elif ch == '}':
            level -= 1
        if ch == ',' and level == 0:
            items.append(current)
            current = ''
        else:
            current += ch
    items.append(current)
    return items


def safe_set_item(item):
    """A recipe's --set item (native_gate_KEY=VALUE) that is a gate key and a data literal."""
    if not isinstance(item, str) or len(item) > SET_VALUE_MAX or '\n' in item or '\r' in item:
        return False
    key, equals, value = item.partition('=')
    return bool(equals) and bool(SET_KEY.fullmatch(key.strip())) and lua_literal_ok(value)


RECIPE_TEST_KEYS_ENV = 'X4LS_RECIPE_TEST_KEYS'   # set to 1 by this PC's own launcher start: every gate key of the recipe
# The session keys a recipe may carry besides the defaults' own feature and tuning keys (D.SESSION's game-level ones).
RECIPE_SESSION_KEYS = frozenset((
    'native_gate_server_slot', 'native_gate_milestones', 'native_gate_story', 'native_gate_plot_first', 'native_gate_plot_ready',
    'native_gate_plot_owned', 'native_gate_continue', 'native_gate_seta_skip', 'native_gate_late_slots', 'native_gate_play_resync',
    'native_gate_play_restart', 'native_gate_input_priority', 'native_gate_arm_timeout_ms', 'native_gate_first_wait_ms',
    'native_gate_arm_at', 'native_gate_p2p', 'native_gate_tick_dynamic', 'native_gate_log_rows'))
RECIPE_NAME_OFF = re.compile(r'console|test|debug|exec|dump|shell|cmd')   # never from a recipe
RECIPE_NAME_PLAIN = re.compile(r'script|file|path|load|relay|dir|log|trace|plan|diag|url|host|port|name')   # true/false/number only
_RECIPE_KEYS = None


def recipe_keys():
    """The gate keys a joiner takes from a host's recipe: the session defaults' feature and tuning keys
    (tools/dev/native_gate_defaults.lua D.ON + D.TUNING) and RECIPE_SESSION_KEYS, without D.DIAGNOSTIC, D.EXCLUDED and
    every name RECIPE_NAME_OFF matches."""
    global _RECIPE_KEYS
    if _RECIPE_KEYS is None:
        if str(session.ROOT / 'tools/dev') not in sys.path:
            sys.path.insert(0, str(session.ROOT / 'tools/dev'))
        import native_gate_defaults as defaults
        off = set(defaults.DIAGNOSTIC_KEYS) | set(defaults.EXCLUDED_KEYS)
        keys = (set(defaults.ON_KEYS) | set(defaults.TUNING_KEYS) | RECIPE_SESSION_KEYS) - off
        _RECIPE_KEYS = frozenset(k for k in keys if not RECIPE_NAME_OFF.search(k[len('native_gate_'):]))
    return _RECIPE_KEYS


def recipe_item_allowed(key, value, keys=None):
    """A recipe's key=value that a joiner applies: a listed key; a key whose name RECIPE_NAME_PLAIN matches only with
    true, false or a number."""
    if key not in (recipe_keys() if keys is None else keys):
        return False
    if RECIPE_NAME_PLAIN.search(key[len('native_gate_'):]) and key not in RECIPE_SESSION_KEYS:
        return value in ('true', 'false') or bool(LUA_NUMBER.fullmatch(value))
    return True


def joiner_recipe_sets(sets, log=print, environ=None, keys=None):
    """The recipe's --set items this joiner applies: only listed keys (recipe_item_allowed); every other one is dropped
    with one row (its key) and this PC's own default stays. X4LS_RECIPE_TEST_KEYS=1 in this launcher's own environment
    keeps every item (the test rigs)."""
    if (os.environ if environ is None else environ).get(RECIPE_TEST_KEYS_ENV, '').strip() == '1':
        return list(sets)
    kept = []
    for item in sets:
        key, _, value = str(item).partition('=')
        if recipe_item_allowed(key.strip(), value.strip(), keys):
            kept.append(item)
        else:
            log(f'netplay: recipe key {key.strip()[:80]} not applied here (this PC keeps its own default)')
    return kept


def validate_recipe(data):
    """A host's play-recipe.json checked field by field (build_play_overlay.read_recipe's checks, and every value that
    reaches the config as Lua is plain data). Returns it; KitError names the first bad field."""
    if not isinstance(data, dict):
        raise KitError('the host\'s recipe is not a JSON object')
    checks = (
        ('kind', data.get('kind') == 'x4ls-play-recipe' and data.get('version') == 1),
        ('role', data.get('role', 'session') == 'session'),
        ('players', type(data.get('players')) is int and 2 <= data['players'] <= 8),
        ('mode', data.get('mode') in ('coop', 'factions')),
        ('minutes', isinstance(data.get('minutes'), (int, float)) and 0 < data['minutes'] <= MINUTES_MAX),
        ('set', isinstance(data.get('set'), list) and all(safe_set_item(item) for item in data['set'])),
        ('open', isinstance(data.get('open'), list)
         and all(type(slot) is int and 2 <= slot <= data.get('players', 0) for slot in data['open'])),
        ('rejoin', isinstance(data.get('rejoin', []), list)
         and all(type(slot) is int and 2 <= slot <= data.get('players', 0) and slot not in (data.get('open') or [])
                 for slot in data.get('rejoin', []))),
        ('join_mode', data.get('join_mode') in ('report', 'strict')),
        ('lua_block', isinstance(data.get('lua_block'), str)
         and all(LUA_NAME.fullmatch(name.strip()) for name in data['lua_block'].split(',') if name.strip())),
        ('full_logs', isinstance(data.get('full_logs'), bool)),
        ('mixed_platform', isinstance(data.get('mixed_platform', False), bool)),
        ('save_every', isinstance(data.get('save_every', 0), (int, float)) and 0 <= data.get('save_every', 0) <= SAVE_EVERY_MAX),
        ('seta', data.get('seta', 'all') in SETA_RULES and not (data.get('mixed_platform') and data.get('seta', 'off') != 'off')),
        ('relations', data.get('relations') is None or (data.get('mode') == 'factions' and data['relations'] in RELATION_RULES)),
        ('gate_dll_sha', isinstance(data.get('gate_dll_sha'), str) and bool(HEX64.fullmatch(data['gate_dll_sha']))),
        ('snapshot_sha', isinstance(data.get('snapshot_sha'), str) and bool(HEX64.fullmatch(data['snapshot_sha']))),
        ('session', data.get('session') is None or isinstance(data.get('session'), dict)),
        ('mods', valid_mods(data.get('mods', []))),
        ('switches', data.get('switches') is None or isinstance(data['switches'], dict)),   # each one: hostswitches.take
        ('dlcs', data.get('dlcs') is None or (isinstance(data.get('dlcs'), dict)
         and all(isinstance(k, str) and isinstance(v, str) for k, v in data['dlcs'].items()))),
    )
    for name, ok in checks:
        if not ok:
            raise KitError(f'the host\'s recipe is refused: {name}')
    return data


def valid_mods(data):
    """A recipe's 'mods' (the game's mod list, mods.record) is plain data of the safe shape."""
    from . import mods
    try:
        mods.valid_record(data)
    except mods.ModError:
        return False
    return True


def check_session_files(folder, own_dll_sha, expected=None, kit=None):
    """The downloaded files of a game, checked: each one's SHA-256 against what the master or the host announced
    (expected: {name: {size, sha256}}), the save against the recipe and session.json, the recipe as data only, and the
    gate the host built with against this kit's (another release is refused). Returns the recipe."""
    folder = Path(folder)
    repacked_save_sha = None
    if expected and SESSION_SAVE in expected:
        repacked_save_sha = expected[SESSION_SAVE].get('repacked_sha256')
    file_shas = {}
    for name in SESSION_FILES:
        if not (folder / name).is_file():
            raise KitError(f'the host\'s {name} is missing')
        if expected and name in expected:
            want_sha = repacked_save_sha if (name == SESSION_SAVE and repacked_save_sha) else expected[name].get('sha256')
            got = sha256_file(folder / name)
            file_shas[name] = got
            if got != want_sha:
                raise KitError(f'the host\'s {name} does not match its SHA-256')
    recipe = validate_recipe(read_json(folder / RECIPE))
    save_sha = file_shas.get(SESSION_SAVE) or sha256_file(folder / SESSION_SAVE)
    effective_save_sha = recipe['snapshot_sha'] if (repacked_save_sha and save_sha == repacked_save_sha) else save_sha
    if recipe['snapshot_sha'] != effective_save_sha:
        raise KitError('the host\'s session save is not the one its recipe was built for')
    gate_ok = recipe['gate_dll_sha'] == own_dll_sha
    if not gate_ok and linuxplat.is_native_linux():
        if recipe.get('gate_so_sha') == own_dll_sha:
            gate_ok = True
        elif kit is not None:
            win_sha = str((getattr(kit, 'release_info', None) or {}).get('gate_dll_sha256') or '').strip().lower()
            if HEX64.fullmatch(win_sha) and recipe['gate_dll_sha'] == win_sha:
                gate_ok = True
    if not gate_ok:
        raise KitError('The host plays another release (its gate DLL differs from this one): install the host\'s release.')
    described = read_json(folder / SESSION_JSON)
    if recipe.get('session') is not None and sanitized(described) != sanitized(recipe['session']):
        raise KitError('the host\'s session.json and its recipe name different sessions')
    snapshot = described.get('snapshot') if isinstance(described.get('snapshot'), dict) else {}
    if snapshot.get('sha256') not in (None, effective_save_sha):
        raise KitError('the host\'s session.json names another session save')
    return recipe


def overlay_arguments(recipe, save, gate_dll, out, session_json=None):
    """tools/build_play_overlay.py's arguments for the host's recipe with this PC's save copy and gate DLL."""
    arguments = ['--snapshot', str(save), '--gate-dll', str(gate_dll), '--out', str(out),
                 '--players', str(recipe['players']), '--mode', recipe['mode'], '--minutes', repr(recipe['minutes']),
                 '--lua-block', recipe['lua_block'], '--join-mode', recipe['join_mode'],
                 '--save-every', repr(recipe.get('save_every', 0))]
    if recipe['open']:
        arguments += ['--open', ','.join(str(slot) for slot in recipe['open'])]
    if recipe.get('rejoin'):   # a slot is a slot: every client's config names the same rejoin slots
        arguments += ['--rejoin', ','.join(str(slot) for slot in recipe['rejoin'])]
    if recipe['full_logs']:
        arguments.append('--full-logs')
    if recipe.get('mixed_platform'):
        arguments.append('--mixed-platform')
    if recipe.get('seta'):
        arguments += ['--seta', recipe['seta']]   # the host's SETA rule (an older recipe: its sets or the default)
    if recipe['mode'] == 'factions':   # the companies' relations (an older recipe: neutral, what it was built with)
        arguments += ['--relations', session_relations(recipe)]
    if session_json:
        arguments += ['--session', str(session_json)]
    if recipe.get('snapshot_sha') and Path(save).is_file() and sha256_file(save) != recipe['snapshot_sha']:
        arguments += ['--snapshot-sha', str(recipe['snapshot_sha'])]
    for item in recipe['set']:
        arguments += ['--set', item]
    return arguments


SETA_RULES = ('all', 'majority', 'host', 'off')   # the host's SETA rule (build_play_overlay.py --seta)


def session_seta(recipe):
    """A recipe's SETA rule: its own, else what its overlay was built with by default."""
    return recipe.get('seta') or ('off' if recipe.get('mixed_platform') else 'all')


def session_with_seta(kit, files, rule, log=print, run=None):
    """The session to host with the host's SETA rule: unchanged when its recipe has that rule ('' or None: the session's
    own); else its overlay built again from its recipe with that rule (the session save, its capture and its cache key
    stay: the rule is the overlay's config, never the capture's), in place of the old one."""
    if not rule or rule == session_seta(files.recipe):
        return files
    if rule not in SETA_RULES:
        raise KitError(f'SETA: no such rule {rule!r}')
    log(f'netplay: the session\'s overlay is built again for SETA rule {rule}')
    return session_changed(kit, files, {'seta': rule}, log, run)


RELATION_RULES = ('allied', 'neutral', 'hostile')   # between the players' companies (build_play_overlay.py --relations)
RELATION_NAMES = {'friendly': 'allied', 'neutral': 'neutral', 'hostile': 'hostile'}   # the page's words -> the rule


def session_relations(recipe):
    """A factions recipe's relations between the companies: its own, else neutral (built before the field existed)."""
    return recipe.get('relations') or 'neutral'


def session_with_relations(kit, files, rule, log=print, run=None):
    """The session to host with the host's relations between the companies (factions mode): unchanged when its recipe has
    that rule ('' or None: the session's own) or is coop; else its overlay built again from its recipe with that rule (the
    relations are the identity plan's, the overlay's config; the save and its capture stay)."""
    rule = RELATION_NAMES.get(rule, rule)
    if not rule or files.recipe.get('mode') != 'factions' or rule == session_relations(files.recipe):
        return files
    if rule not in RELATION_RULES:
        raise KitError(f'relations: no such rule {rule!r}')
    log(f'netplay: the session\'s overlay is built again with the companies {rule}')
    return session_changed(kit, files, {'relations': rule}, log, run)


def session_with_autosave(kit, files, minutes, log=print, run=None):
    """The session to host with an autosave every `minutes` (0: none; autosavechoice.py): unchanged when its recipe has them,
    where saving is off (a native Linux PC in the game), and on a dedicated server, which has its own (session_server_slot);
    else its overlay built again from its recipe with them (config only, the same on every PC)."""
    if (minutes is None or server_slot() or files.recipe.get('mixed_platform') or linuxplat.is_native_linux()
            or float(files.recipe.get('save_every') or 0) == float(minutes)):
        return files
    log('netplay: the session\'s overlay is built again ' + (f'with an autosave every {minutes:g} minutes' if minutes
                                                             else 'without autosaves'))
    return session_changed(kit, files, {'save_every': minutes}, log, run)


P2P_KEY = 'native_gate_p2p'   # direct connections between players (peer-to-peer input paths; session.p2p_switch)
P2P_DEFAULT = 'off'           # a HOST without the page's p2p= field (the page's own default: native_gate_lobby.lua P2P_DEFAULT)


def recipe_p2p(recipe):
    """Whether a recipe's own settings turn the direct connections on (its last --set native_gate_p2p=...)."""
    found = None
    for item in recipe.get('set') or ():
        key, equals, value = str(item).replace(' ', '').partition('=')
        if equals and key == P2P_KEY:
            found = value.strip('\'"')
    return found == 'true'


def session_with_p2p(kit, files, choice, log=print, run=None):
    """The session to host with the host's choice of direct connections between players ('on' / 'off'; '' or None: the
    session's own). The choice travels in the recipe's own settings (native_gate_p2p=true), which every joiner builds its
    overlay from and the relay reads (session.overlay_p2p, master relays.recipe_settings); unchanged when the recipe
    already says so, else its overlay built again (the save, its capture and its cache key stay: config only)."""
    if choice not in ('on', 'off'):
        return files
    wanted = choice == 'on'
    if wanted == recipe_p2p(files.recipe):
        return files
    kept = [item for item in files.recipe.get('set') or () if str(item).replace(' ', '').partition('=')[0] != P2P_KEY]
    log(f'netplay: the session\'s overlay is built again with direct connections between players {choice}')
    return session_changed(kit, files, {'set': kept + ([f'{P2P_KEY}=true'] if wanted else [])}, log, run)


def session_shared_keys(kit, files, log=print, run=None):
    """The session to host without the settings its joiners would leave out (joiner_recipe_sets, the same list and the same
    X4LS_RECIPE_TEST_KEYS): a save of a test game or of a command line carries them, and a host that kept one would play
    with another number than everybody else and part from them. Unchanged when it has none; else its overlay built again.
    One that cannot be built again is not hosted (KitError)."""
    given = list(files.recipe.get('set') or ())
    dropped = []
    kept = joiner_recipe_sets(given, dropped.append)
    if len(kept) == len(given):
        return files
    for row in dropped:
        log(row)
    log(f'netplay: the session\'s overlay is built again without {len(given) - len(kept)} setting(s) no joiner would take')
    return session_changed(kit, files, {'set': kept}, log, run)


SERVER_SLOT_KEY = 'native_gate_server_slot'


def session_server_slot(kit, files, log=print, run=None):
    """The session to host, naming the headless server's slot when a server hosts it (server_slot) and none when a PC with a
    player does. new_session_command names it for a game that begins on a server; a game goes on elsewhere too: a player's
    save put on a server, or a server's save continued at home. Without the line the server alone knew that its slot never
    votes SETA (its own native_gate_parked), and every joiner's copy counted it: 'out of sync' from step 1 (srvH65-2,
    30 Dec). A server's game is autosaved as well. Unchanged when the recipe already is so, else its overlay built again."""
    given = list(files.recipe.get('set') or ())
    slot = server_slot()
    want = [item for item in given if str(item).replace(' ', '').partition('=')[0] != SERVER_SLOT_KEY]
    want += [f'{SERVER_SLOT_KEY}={slot}'] if slot else []
    changes = {} if sorted(want) == sorted(given) else {'set': want}
    if slot and not files.recipe.get('save_every'):
        changes['save_every'] = SERVER_SAVE_EVERY
    if not changes:
        return files
    log('netplay: the session\'s overlay is built again ' + (f'for a server: slot {slot} has no player' if slot else
                                                              'for a host who plays: its save came from a server'))
    return session_changed(kit, files, changes, log, run)


def session_unlimited(kit, files, log=print, run=None):
    """The session to host: with the settings its joiners take too (session_shared_keys), the slot nobody plays named on a
    server and only there (session_server_slot), and without the 40-minute end of the sessions made by releases up to 0.26
    (session.game_minutes): unchanged when it has another length; else its overlay
    built again with no limit, so its recipe gives the joiners and the master's relay the same. An overlay that cannot be
    built again for its length is hosted as it is."""
    files = session_server_slot(kit, session_shared_keys(kit, files, log, run), log, run)
    minutes = session.game_minutes(files.recipe.get('minutes'))
    if minutes == files.recipe.get('minutes'):
        return files
    log('netplay: the session\'s overlay is built again without its 40-minute limit')
    try:
        return session_changed(kit, files, {'minutes': minutes}, log, run)
    except (KitError, OSError) as error:
        log(f'netplay: the session keeps its 40-minute limit ({error})')
        return files


def rejoin_slots_of(players, open_slots=()):
    """The rejoin slots of a join game (a slot is a slot): every slot 2..players that is not a drop-in slot. Slot 1 is
    X4's own player and loads with the game (the host's)."""
    return tuple(k for k in range(2, int(players) + 1) if k not in set(open_slots or ()))


def session_with_rejoin(kit, files, on, log=print, run=None):
    """The session to host as a join game (on: every slot 2..N a rejoin slot, build_play_overlay --rejoin; the relay
    drops a slot that is gone and a player joins it while the game runs) or as an ordinary one (on False): unchanged when
    its recipe already is so; else its overlay built again from its recipe (session_changed: the save, its capture and
    its cache key stay; the rejoin slots are the overlay's config only), so that X4MP_SLOTS can be switched both ways."""
    want = list(rejoin_slots_of(files.players, files.recipe.get('open') or ())) if on else []
    if list(files.recipe.get('rejoin') or []) == want:
        return files
    log('netplay: the session\'s overlay is built again ' + (f'with every slot joinable while it runs ({want})' if want
                                                              else 'as an ordinary game (no rejoin slots)'))
    return session_changed(kit, files, {'rejoin': want}, log, run)


def session_changed(kit, files, changes, log=print, run=None):
    """The session with its overlay built again from its recipe with `changes`, in place of the old one."""
    recipe = dict(validate_recipe(dict(files.recipe)))
    recipe.update(changes)
    validate_recipe(recipe)   # (not 'majority' or 'host' with Linux PCs)
    overlay = Path(files.overlay)
    fresh, old = overlay.with_name(overlay.name + '.changed'), overlay.with_name(overlay.name + '.old')
    for leftover in (fresh, fresh.with_name(fresh.name + '.base'), old):
        shutil.rmtree(leftover, ignore_errors=True)
    build_overlay(recipe, files.snapshot, kit.gate_dll, fresh, log=log, run=run, joiner=False)
    shutil.rmtree(fresh.with_name(fresh.name + '.base'), ignore_errors=True)
    _rename_retry(overlay, old)
    try:
        _rename_retry(fresh, overlay)
    except OSError:
        _rename_retry(old, overlay)   # the session keeps the overlay it had
        raise
    shutil.rmtree(old, ignore_errors=True)
    return session_of_overlay(overlay, files.snapshot)


def build_overlay(recipe, save, gate_dll, out, progress=None, log=print, run=None, joiner=True):
    """The joiner's overlay, built here: this checkout's build_play_overlay.py with the host's recipe (checked), this
    PC's copy of the save and this kit's own gate DLL. Returns the overlay folder. joiner: the recipe's settings limited
    to the listed keys (joiner_recipe_sets); False: this PC's own session, every setting kept."""
    out = Path(out)
    if joiner:
        recipe = dict(recipe, set=joiner_recipe_sets(recipe.get('set') or (), log))
    session_json = None
    if recipe.get('session') is not None:
        session_json = out.parent / 'build-session.json'   # as hotjoin.build_joiner_overlay writes it
        session_json.write_text(json.dumps(recipe['session'], indent=1, sort_keys=True) + '\n', encoding='utf-8')
    args = overlay_arguments(recipe, Path(save).resolve(), Path(gate_dll).resolve(), out.resolve(),
                             session_json.resolve() if session_json else None)   # it runs in session.ROOT
    log(f'netplay: building the overlay in {out}')
    if progress:
        progress(0.1)
    if run is None and subprocess.run is _ORIG_SUBPROCESS_RUN:
        tools_dir = str(session.ROOT / 'tools')
        if tools_dir not in sys.path:
            sys.path.insert(0, tools_dir)
        import build_play_overlay
        buf_out, buf_err = io.StringIO(), io.StringIO()
        code = 0
        old_cwd = os.getcwd()
        try:
            os.chdir(session.ROOT)
            with contextlib.redirect_stdout(buf_out), contextlib.redirect_stderr(buf_err):
                rc = build_play_overlay.main(args)
                code = int(rc) if isinstance(rc, int) else 0
        except SystemExit as exc:
            if exc.code is None:
                code = 0
            elif isinstance(exc.code, int):
                code = exc.code
            else:
                buf_err.write(str(exc.code) + '\n')
                code = 1
        finally:
            os.chdir(old_cwd)
        if code:
            log(buf_out.getvalue()[-2000:] + buf_err.getvalue()[-2000:])
            raise KitError(f'The overlay for this game could not be built here ({code}).')
    else:
        command = [sys.executable, str(session.ROOT / 'tools' / 'build_play_overlay.py'), *args]
        run = run or subprocess.run   # looked up now, so that a test's patch of subprocess applies
        result = run(command, cwd=session.ROOT, capture_output=True, text=True, encoding='utf-8', errors='replace')
        if result.returncode:
            log((result.stdout or '')[-2000:] + (result.stderr or '')[-2000:])
            raise KitError(f'The overlay for this game could not be built here ({result.returncode}).')
    if progress:
        progress(1.0)
    return out


def joined_folder(kit, recipe_sha, save_sha):
    """Where a joined game's files and overlay are kept: one folder per session and recipe, so a second game of the
    same session needs no download and no build."""
    return kit.sessions / f'joined-{save_sha[:16]}-{recipe_sha[:12]}'


def joined_session(kit, folder, recipe, progress=None, log=print, run=None):
    """The joiner's SessionFiles of checked files in folder: the overlay built once (kept in folder/overlay)."""
    folder = Path(folder)
    overlay = folder / 'overlay'
    dll_sha = sha256_file(kit.gate_dll)
    if (overlay / RECIPE).is_file():
        built = read_json(overlay / RECIPE)
        # its manifest is written last (build_play_overlay): without it the build was cut short and is built again
        if (built.get('gate_dll_sha') == dll_sha and built.get('snapshot_sha') == recipe['snapshot_sha']
                and (overlay / 'x4lane-manifest.json').is_file() and of_this_release(kit, folder)):
            # the quiet path said (a re-join of the same game): which overlay ran shows in the log
            log(f'netplay: the overlay of this game is here already (gate DLL {dll_sha[:16]}, snapshot '
                f'{str(recipe["snapshot_sha"])[:16]}, in {folder.name}): reused, no build')
            return session_of_overlay(overlay, folder / SESSION_SAVE)
        shutil.rmtree(overlay)
        shutil.rmtree(folder / 'overlay.base', ignore_errors=True)
    shutil.rmtree(folder / 'overlay.base', ignore_errors=True)
    shutil.rmtree(overlay, ignore_errors=True)   # a half-built one of a cut-short build (no recipe yet)
    try:
        build_overlay(recipe, folder / SESSION_SAVE, kit.gate_dll, overlay, progress, log, run)
    except BaseException:   # nothing half-built stays for the next join of this game to take
        shutil.rmtree(overlay, ignore_errors=True)
        shutil.rmtree(folder / 'overlay.base', ignore_errors=True)
        raise
    if kit.kind == 'release':
        mark_built(kit, folder)
    return session_of_overlay(overlay, folder / SESSION_SAVE)
