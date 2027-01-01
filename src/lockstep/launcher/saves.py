"""Periodic saves of a play session (native_gate_save_every; tools/build_play_overlay.py --save-every).

Every client's gate saves the world at the same tick boundaries and plays on (session/periodic_save.h); the probe writes
one PERIODIC_SAVE row per save. x4ls play moves each save of its own clients out of the disposable profile into
RUN/saves/c<K>-t<TICK>.xml.gz, checks it against the SHA-256 the gate announced, lists it in RUN/saves/saves.jsonl and
keeps only what a later look needs:
  - while the session is in sync: the newest KEEP ticks (default 3: 45 minutes at a save every 15 minutes);
  - once the relay has named a first desync tick D: the newest KEEP ticks before D stay for good (the worlds a rerun starts
    from), so does the first one from D on (both clients' worlds right after the split, for tools/dev/checkpoint_diff.py),
    and of the later ones the newest KEEP, as in sync. The relay names D for the whole session, also when the worlds were
    the same again some steps later: until 25 Dec every later autosave was deleted as it arrived, and an hour of play
    after a difference of one step had one autosave, the oldest.
A save is about the size of the session save (25 MB at the start of a two-player session, more as the world grows).

Every save of a session (native_gate_milestones; tools/dev/native_gate_milestones.py) has SAVE_SLOT rows before it (each
slot's player, ship, inventory, research) and a sidecar beside its file: the kind, its tick, the slots' rows, the
clients' file hashes and the session it belongs to (session.json, spec.json, the play recipe), all that x4ls continue needs
(src/lockstep/launcher/milestone.py):
  - periodic: RUN/saves/c<K>-t<T>.json beside each kept file (pruned with it);
  - milestone (a mission chapter of a story is over, MILESTONE_SAVE saved): RUN/saves/milestones/<story>-M<n>-slot<k>.xml.gz;
  - player (a person's Save game or quick save, PLAYER_SAVE saved): RUN/saves/player/<name>-t<T>.xml.gz, the sidecar with
    who asked, the name they typed and the menu's save file.
The last two are one file each (the save of the lowest client of this PC; every client's SHA-256 is in the sidecar) and
never pruned. A remote PC's clients are not seen here.

Raw saves (native_gate_save_raw, opt-in; the session default is X4's own compression at level 1, native_gate_save_level): the gate writes these saves without X4's compression (its deflate was
nearly all of the ~3 s step a save held), so a client's row names mpsave/s<T>.xml and the XML's SHA-256. The file is
collected and checked as it is, then gzipped here on one background thread at low priority (Gzipper: CPU, I/O and memory
priority lowered), off every client's step: <name>.xml.gz beside it, then the .xml goes. Its sidecar then names the .gz
with the .gz's SHA-256 and size (what x4ls continue checks the file against) and keeps the gate's hash of the XML as
xml_sha256 (what the clients' hashes are). A run's end waits for the gzips still running (Collector.finish). The hot-join
save (save/mpjoin) is X4's compressed save, not one of these.
"""
from concurrent.futures import ThreadPoolExecutor
import contextlib
import errno
import gzip
import hashlib
import json
import math
import os
from pathlib import Path
import queue
import re
import secrets
import shutil
import struct
import sys
import threading
import time
from urllib.parse import unquote
import zlib

from . import perflog

SAVED = re.compile(r'NATIVE_GATE PERIODIC_SAVE saved tick=(\d+) file=(\S+) bytes=(\d+) sha256=([0-9a-f]{64}) ms=(\d+)')
OPENING = re.compile(r'NATIVE_GATE PERIODIC_SAVE armed tick=(\d+) at=\d+ for=opening ')   # a test's save (native_gate_sector_open_saves)
FAILED = re.compile(r'NATIVE_GATE ERROR PERIODIC_SAVE_FAILED tick=(\d+) state=(\S+) why=(\S+)')
NAME = re.compile(r'c(\d+)-t(\d+)\.xml(?:\.gz)?$')
SAVE_XML_NAME = re.compile(rb'(<save\b[^>]*?\bname=")([^"]*)(")')
RETAG_SYNC_BYTES = 2 * 1024 * 1024
FULL_BYTES = 256 * 1024 * 1024   # less free than this where X4 could not write its save: the disk is full
RETRY_S = 15   # a save or record the disk did not take is tried again this often
WINDOWS_RESERVED = frozenset({'CON', 'PRN', 'AUX', 'NUL', *(f'COM{i}' for i in range(1, 10)), *(f'LPT{i}' for i in range(1, 10))})
DEFAULT_KEEP = 3
MILESTONE_SAVED = re.compile(r'NATIVE_GATE MILESTONE_SAVE saved name=([a-z][a-z0-9_]{0,31}-M\d{1,3}-slot[1-8]) tick=(\d+) file=(\S+) '
                             r'bytes=(\d+) sha256=([0-9a-f]{64}) ms=(\d+)')
PLAYER_SAVED = re.compile(r'NATIVE_GATE PLAYER_SAVE saved name=([A-Za-z0-9_-]{1,40}-t\d+) tick=(\d+) file=(\S+) '
                          r'bytes=(\d+) sha256=([0-9a-f]{64}) ms=(\d+) slot=([1-8]) save=([A-Za-z0-9_]{1,32})')
# A client's own save after its session ended (the probe's ticklog.local_save: the relay went silent, X4's own SaveGame
# after the gate stopped): no hash in the row, the collector hashes the file once X4 has finished writing it.
LOCAL_SAVED = re.compile(r'NATIVE_GATE LOCAL_SAVE written name=([A-Za-z0-9_-]{1,40}-t\d+) tick=(\d+) file=(\S+) slot=([1-8]) '
                         r'save=([A-Za-z0-9_]{1,32}) ok=true')
LOCAL_SETTLE_S = 5   # the local save's file unchanged this long: X4 has written it (its writer compresses on a job thread)
# ... and written at most this long before its row was read: an older file of that name (an earlier game's in an X4 kept
# from round to round, never collected) is not this step's save: it waits for X4's own (16 Dec, an outside reading)
LOCAL_FRESH_S = 30
# ... and there at all: X4's word comes when it begins, the file has its name only when it is whole (31 Dec 2026: born in the
# second of the stop, there under its name 10 s later, 30 MB; a longer game or a slower PC takes a multiple of that)
LOCAL_COMES_S = 90
LOCAL_WAIT_S = 60    # a run's end waits at most this long for the saves announced before it (Collector.finish)
SAVE_SLOT = re.compile(r'NATIVE_GATE SAVE_SLOT name=(\S+) tick=(\d+) slot=([1-8]) player=(\S+) ship=(\S+) walking=([01]) '
                       r'inventory=(\S+) research=(\S+)(?: active=(\S+))?(?: chat=(\S+))?(?: post=([a-z][a-z0-9_]{0,39}|-))?(?: aboard=([a-z][a-z0-9_]{0,39}:\d+|-))?(?: left=(\d+))?')
# slot k's inventory read again right after the save was made (the SAVE_SLOT rows are read up to 30 steps before it), and
# how far its throttle was open then (X4's save has its own player's only); stands: where a slot from 2 on stood on foot
SAVE_SLOT_AFTER = re.compile(r'NATIVE_GATE SAVE_SLOT_AFTER name=(\S+) tick=(\d+) slot=([1-8]) inventory=(\S+)(?: throttle=(-?[\d.e+-]{1,20}|-))? at=(\d+)'
                             r'(?: stands=(\S{1,200}))?')
# slot k's blueprints, own companies, 50 a row: part I/N of COUNT; 'error': the probe could not read them all
SAVE_SLOT_BLUEPRINTS = re.compile(r'NATIVE_GATE SAVE_SLOT_BLUEPRINTS name=(\S+) tick=(\d+) slot=([2-8]) part=(\d{1,4})/(\d{1,4}) of=(\d{1,5}) '
                                  r'wares=([A-Za-z0-9_,]{1,8000}) at=\d+')
# the stations whose prices slot k's company remembers, 100 a row, 'station:until' in hex (row 544): part I/N of COUNT; 'none'
SAVE_SLOT_PRICES = re.compile(r'NATIVE_GATE SAVE_SLOT_PRICES name=(\S+) tick=(\d+) slot=([2-8]) part=(\d{1,4})/(\d{1,4}) of=(\d{1,5}) '
                              r'prices=(none|[0-9a-f]{1,16}:[0-9a-f]{16}(?:,[0-9a-f]{1,16}:[0-9a-f]{16}){0,99}) at=\d+')
ACTIVE = re.compile(r'([1-9]\d{0,4}):([A-Za-z0-9_]{1,40}|-)')   # slot k's active mission: its place in the list and its type
MILESTONE_REACHED = re.compile(r'NATIVE_GATE MILESTONE reached name=(\S+) age=(\S+) due=(\d+) save=(\S+)')
MILESTONE_NAME = re.compile(r'([a-z][a-z0-9_]{0,31})-M(\d{1,3})-slot([1-8])')
MILESTONES = 'milestones'
PLAYER = 'player'
SIDECAR_FORMAT = 'X4LAN_MILESTONE_SAVE_1'


def _swapped(session, away, here):
    """`session` with every slot's 'plots', player 1's 'own_plots' and the 'terran_way' put aside under the name `away` and those
    of the name `here` in their place; the session itself where it has none of those."""
    slots = (session or {}).get('slots')
    if not isinstance(slots, dict) or not (session.get('own_plots' + here) or
                                           any(isinstance(v, dict) and 'plots' + here in v for v in slots.values())):
        return session
    out = dict(session, slots=dict(slots))
    if out.get('own_plots' + here):
        out['own_plots' + away], out['own_plots'] = out.get('own_plots') or [], out.pop('own_plots' + here)
    for k, v in slots.items():
        if isinstance(v, dict) and 'plots' + here in v:   # [] too: a place whose copies an older launcher cannot make
            v = dict(v)
            v['plots' + away], v['plots'] = v.get('plots') or [], v.pop('plots' + here)
            out['slots'][k] = v
    if 'terran_way' + here in out:
        way, before = out.pop('terran_way', None), out.pop('terran_way' + here)
        out['terran_way' + away] = way
        if before is not None:
            out['terran_way'] = before
    return out


def for_older(session):
    """The session as a save's sidecar names it. A player's own copies are made again from the game's files at a Continue and
    compared; a launcher that makes one differently refuses the save. In one shared company the Terran way is a player's own
    since the version after 0.29.7: so 'plots' keeps the copies as the launchers before it make them ('plots_before',
    native_gate_session_start.before_the_way), and the ones that played stand in 'plots_now', which those do not read."""
    return _swapped(session, '_now', '_before')


def from_older(session, forms):
    """The session of a sidecar as this launcher runs it: for_older turned back. forms: the sidecar's own field, which only a
    launcher that wrote both writes. Without it 'plots_now' is what an older launcher took along from the save before: it
    played the copies in 'plots', so those are the game's, and the others are gone."""
    if forms:
        return _swapped(session, '_before', '_now')
    slots = (session or {}).get('slots')
    if not isinstance(slots, dict) or not ('own_plots_now' in session or
                                           any(isinstance(v, dict) and 'plots_now' in v for v in slots.values())):
        return session
    out = {k: v for k, v in session.items() if k not in ('terran_way_now', 'own_plots_now')}
    out['slots'] = {k: {n: x for n, x in v.items() if n != 'plots_now'} if isinstance(v, dict) else v for k, v in slots.items()}
    return out


def hex_id(text):
    """A decimal runtime ID of a row as the save writes it (16 hex digits); None for '-'."""
    return f'{int(text):016x}' if text and text.isdigit() and int(text) > 0 else None


STANDS = ('x', 'y', 'z', 'fx', 'fz')   # a walker's place in its room and its forward axis (milestone.foot_places)


def standing(text):
    """A SAVE_SLOT_AFTER row's 'ROOM:x,y,z,fx,fz' as {room, x, y, z, fx, fz} (the room as the save writes its ID); None: on no
    foot, or not readable."""
    room, _, place = (text or '').partition(':')
    try:
        numbers = [float(n) for n in place.split(',')]
    except ValueError:
        return None
    if not hex_id(room) or len(numbers) != len(STANDS) or not all(math.isfinite(n) and abs(n) <= 100000 for n in numbers):
        return None
    out = dict(zip(STANDS, numbers))
    return {'room': hex_id(room), **out, **{axis: max(-1.0, min(1.0, out[axis])) for axis in ('fx', 'fz')}}


def wares(text, amounts=True):
    """A row's ware list: 'ware:n,ware:n' (amounts) or 'ware,ware'; '-', 'none' and 'error' are none."""
    if text in ('-', 'none', 'error', ''):
        return []
    out = []
    for item in text.split(','):
        ware, _, n = item.partition(':')
        if not re.fullmatch(r'[a-z][a-z0-9_]{0,63}', ware):
            continue
        if amounts:
            if n.isdigit() and int(n) > 0:
                out.append({'ware': ware, 'amount': int(n)})
        else:
            out.append(ware)
    return out


NAME_BYTES = 40   # a chat name (native_gate_chat_core.lua K.NAME_BYTES is less)


def chat_name(text):
    """A SAVE_SLOT row's chat field (percent-encoded by the probe; '-' none) as the player's name, or None."""
    if not text or text == '-':
        return None
    name = ''.join(ch for ch in unquote(text, errors='replace') if ch.isprintable()).strip()
    return name.encode('utf-8')[:NAME_BYTES].decode('utf-8', 'ignore').strip() or None


def game_of(context, saved_game=None):
    """The game a session's saves belong to (savedgames.py groups them by it): {id, name, played_ticks}. A continued
    session's session.json names its game and the ticks played before it ('saved_game', milestone.continue_session);
    any other session is a new game of its own (a new id per play session). saved_game: the launcher's {name} (a hosted
    or joined game's name)."""
    before = ((context or {}).get('session') or {}).get('saved_game') or {}
    game_id = before.get('id') if isinstance(before.get('id'), str) and re.fullmatch(r'[0-9a-f]{16}', before.get('id')) else None
    played = before.get('played_ticks') if type(before.get('played_ticks')) is int and before.get('played_ticks') >= 0 else 0
    name = (saved_game or {}).get('name') or before.get('name') or ''
    out = {'id': game_id or secrets.token_hex(8), 'name': str(name)[:NAME_BYTES], 'played_ticks': played}
    slot = (saved_game or {}).get('slot')
    if type(slot) is int and 1 <= slot <= 8:   # this PC's player in that game (a joiner's: its Continue plays player 1)
        out['slot'] = slot
    return out


def own_release():
    """The release this launcher is (its kit's release.json), as the sidecars of its saves name it: 'checkout' for code
    that lies in no kit, '' when the kit's file cannot be read."""
    from . import netkit
    kit = netkit.kit_root_of_checkout()
    if kit is None:
        return 'checkout'
    try:
        return str(json.loads((kit / netkit.RELEASE_FILE).read_text(encoding='utf-8'))['release'])
    except (OSError, ValueError, KeyError, TypeError):
        return ''


def overlay_context(overlay):
    """What a milestone's sidecar names of the session a play overlay runs: its recipe, the registered session.json and the
    spec beside the session save when it is that session's (x4ls new-session writes OUT/spec.json). {} without a recipe."""
    try:
        recipe = json.loads((Path(overlay) / 'play-recipe.json').read_text(encoding='utf-8'))
    except (OSError, ValueError, TypeError):
        return {}
    context = {'overlay': str(Path(overlay).resolve()), 'recipe': recipe, 'session': recipe.get('session'), 'spec': None}
    session = recipe.get('session') or {}
    path = (session.get('snapshot') or {}).get('path')
    if path and not Path(path).is_absolute():   # a kept session names its save by file name, beside the overlay folder
        path = Path(overlay).resolve().parent / path
    if path:
        try:
            spec = json.loads(Path(path).with_name('spec.json').read_text(encoding='utf-8'))
            if hashlib.sha256(json.dumps(spec, sort_keys=True).encode()).hexdigest() == session.get('spec_sha256'):
                context['spec'] = spec
        except (OSError, ValueError):
            pass
    return context


def milestone_title(name):
    """The catalogue's title of a milestone name (tools/dev/native_gate_milestones.py); None when unknown."""
    try:
        import sys
        sys.path.insert(0, str(Path(__file__).resolve().parents[3] / 'tools/dev'))
        import native_gate_milestones as catalogue
        story, n, _ = catalogue.parse_name(name)
        return catalogue.milestone(story, n)['title']
    except (ImportError, TypeError, ValueError, KeyError):
        return None


def sha256(path):
    digest = hashlib.sha256()
    with open(path, 'rb') as f:
        for block in iter(lambda: f.read(1 << 20), b''):
            digest.update(block)
    return digest.hexdigest()


def _low_priority():
    """The calling thread at background priority (Windows: THREAD_MODE_BACKGROUND_BEGIN, lowering its CPU, I/O and memory
    priority; elsewhere nice 19 for this thread). Best effort."""
    try:
        if sys.platform == 'win32':
            import ctypes
            kernel = ctypes.WinDLL('kernel32', use_last_error=True)
            kernel.GetCurrentThread.restype = ctypes.c_void_p
            kernel.SetThreadPriority.argtypes = [ctypes.c_void_p, ctypes.c_int]
            kernel.SetThreadPriority(kernel.GetCurrentThread(), 0x00010000)
        else:
            os.setpriority(os.PRIO_PROCESS, threading.get_native_id(), 19)
    except (OSError, AttributeError, ValueError):
        pass


class _Hashing:
    """A file object that hashes and counts what is written through it."""

    def __init__(self, f):
        self.f, self.digest, self.bytes = f, hashlib.sha256(), 0

    def write(self, data):
        self.digest.update(data)
        self.bytes += len(data)
        return self.f.write(data)

    def flush(self):
        self.f.flush()


def _sidecar_path(path):
    path = Path(path)
    return path.with_name(re.sub(r'\.xml(?:\.gz)?$', '.json', path.name))


def write_record(path, data):
    """A save's sidecar, whole or not at all: written beside it, on the disk, then put in its place. Written over in place, a
    crash in that moment left half a record, and the save was gone from the list."""
    path, text = Path(path), json.dumps(data, indent=1, sort_keys=True) + '\n'
    part = path.with_name(path.name + '.part')
    with open(part, 'w', encoding='utf-8') as f:
        f.write(text)
        f.flush()
        os.fsync(f.fileno())
    for _ in range(20):
        try:
            os.replace(part, path)
            return
        except PermissionError:
            time.sleep(0.05)   # Windows: the page's list reads the record at this moment
    path.write_text(text, encoding='utf-8')
    part.unlink(missing_ok=True)


def safe_filename_prefix(game_name, limit=32):
    """Filesystem-safe filename prefix from the hosted game's name ('' when unnamed or default 'X4 game')."""
    text = ''.join(ch for ch in str(game_name or '') if ch.isprintable()).strip()
    if not text or text.casefold() == 'x4 game':
        return ''
    if text.casefold().startswith('x4 game - '):
        text = text[len('x4 game - '):].strip()
    slug = re.sub(r'[^A-Za-z0-9]+', '_', text).strip('_')[:limit].strip('_')
    if not slug or slug.upper() in WINDOWS_RESERVED:
        return ''
    return slug


def save_description(game_name, save_label='', kind='periodic', save_file=None):
    """Human-readable save description carrying the hosted game name (for XML <save name="..."/> and Continue UI):
    - Named game ('Terran Coop'): 'X4 game - Terran Coop' (autosave),
      'X4 game - Terran Coop (desync)' (desync), 'X4 game - Terran Coop - <label>' (named/milestone).
    - Unnamed or default 'X4 game': 'X4 game', 'X4 game (desync)', 'X4 game - <label>'."""
    gname = ''.join(ch for ch in str(game_name or '') if ch.isprintable() and ch != '|').strip()
    gname = gname.encode('utf-8')[:NAME_BYTES].decode('utf-8', 'ignore').strip()
    if not gname or gname.casefold() == 'x4 game':
        base = 'X4 game'
    elif gname.casefold().startswith('x4 game - '):
        base = gname
    else:
        base = f'X4 game - {gname}'
    label = ''.join(ch for ch in str(save_label or '') if ch.isprintable() and ch != '|').strip()
    sf = str(save_file or '').strip().lower()
    if sf == 'desync' or (kind == 'player' and label.casefold() == 'desync'):
        return f'{base} (desync)'
    if sf == 'hostleft' or (kind == 'player' and label.casefold() == 'host-left'):
        return f'{base} (host left)'
    if sf == 'long' or (kind == 'player' and label.casefold() == 'long-session'):
        return f'{base} (session limit)'
    if kind == 'player' and label and label.casefold() not in ('saved game', 'x4 game'):
        return f'{base} - {label}'
    if kind == 'milestone' and label:
        return f'{base} - {label}'
    return base


def xml_attr_escape(text, limit=120):
    cleaned = ''.join(ch for ch in str(text or '') if ch.isprintable()).strip()
    cleaned = cleaned.encode('utf-8')[:limit].decode('utf-8', 'ignore').strip()
    return cleaned.replace('&', '&amp;').replace('"', '&quot;').replace('<', '&lt;').replace('>', '&gt;')


def _patch_xml_head(head, description):
    """Replace <save name="..."/> in the first 4 KB of an X4 save XML header. Returns (bytes, changed)."""
    if not description or b'<savegame' not in head:
        return head, False
    match = SAVE_XML_NAME.search(head)
    if match is None:
        return head, False
    escaped = xml_attr_escape(description).encode('utf-8')
    if not escaped or match.group(2) == escaped:
        return head, False
    return head[:match.start(2)] + escaped + head[match.end(2):], True


def _move_replace(source, target):
    """Move `source` to `target`, falling back to atomic copy-and-unlink on EXDEV (cross-device mounts, e.g. Linux
    SteamLibrary on a secondary drive -> ~/.local/share/x4-online)."""
    source, target = Path(source), Path(target)
    target.parent.mkdir(parents=True, exist_ok=True)
    try:
        source.replace(target)
    except OSError as error:
        if error.errno != errno.EXDEV:
            raise
        size = source.stat().st_size
        if shutil.disk_usage(target.parent).free < size + (64 << 20):   # not filled to the brim for a copy that cannot end
            raise OSError(errno.ENOSPC, 'not enough room for the save', str(target)) from error
        part = target.with_name(target.name + '.part')
        try:
            shutil.copy2(source, part)
            part.replace(target)
        except BaseException:
            part.unlink(missing_ok=True)
            raise
        source.unlink()


def _move_when_free(source, target):
    """_move_replace for the saves folder's change: a file somebody has open right now (the page's own list reads the
    sidecars) is tried again for a second; one left behind took its game out of the list."""
    for _ in range(20):
        try:
            return _move_replace(source, target)
        except PermissionError:
            time.sleep(0.05)
    return _move_replace(source, target)


def _copy_tree_move(src_dir, dst_dir):
    """Move every file under `src_dir` into `dst_dir` (cross-drive safe) without overwriting existing targets."""
    src_dir, dst_dir = Path(src_dir), Path(dst_dir)
    moved_files = 0
    for root, _dirs, files in os.walk(src_dir):
        rel = Path(root).relative_to(src_dir)
        out_dir = dst_dir / rel
        out_dir.mkdir(parents=True, exist_ok=True)
        for name in files:
            src_file = Path(root) / name
            dst_file = out_dir / name
            if dst_file.exists():
                continue
            _move_when_free(src_file, dst_file)
            moved_files += 1
    for root, _dirs, _files in os.walk(src_dir, topdown=False):
        try:
            Path(root).rmdir()
        except OSError:
            pass
    return moved_files


def relocate_saves(old_dir, new_dir, log=print, left=None):
    """Move existing multiplayer save folders and loose save/sidecar pairs from `old_dir` to `new_dir`.
    Cross-drive safe (frees space on a full boot drive immediately). Returns the count of save groups/files moved;
    the names of those that stayed behind go into the list `left`."""
    old_dir = Path(old_dir).expanduser().resolve()
    new_dir = Path(new_dir).expanduser().resolve()
    new_dir.mkdir(parents=True, exist_ok=True)
    if old_dir == new_dir or not old_dir.is_dir():
        return 0
    try:
        if new_dir.is_relative_to(old_dir) or old_dir.is_relative_to(new_dir):
            return 0
    except ValueError:
        pass
    moved = 0
    left = [] if left is None else left
    for child in sorted(old_dir.iterdir()):
        if child.is_dir() and (child / 'saves').is_dir():
            target = new_dir / child.name
            try:
                if _copy_tree_move(child / 'saves', target / 'saves') > 0:
                    moved += 1
                for meta in ('desync-status.json', 'summary.json'):
                    src_meta = child / meta
                    if src_meta.is_file() and not (target / meta).exists():
                        _move_when_free(src_meta, target / meta)
            except OSError as error:
                log(f'saves: could not move {child.name} to {new_dir}: {error}')
                left.append(child.name)
    for sub in ('saves', 'player', 'milestones'):
        src_sub = old_dir / sub
        if src_sub.is_dir():
            try:
                if _copy_tree_move(src_sub, new_dir / sub) > 0:
                    moved += 1
            except OSError as error:
                log(f'saves: could not move {sub} to {new_dir}: {error}')
                left.append(sub)
    for sidecar in sorted(old_dir.glob('*.json')):
        try:
            data = json.loads(sidecar.read_text(encoding='utf-8'))
        except (OSError, ValueError):
            continue
        if not isinstance(data, dict) or data.get('format') != SIDECAR_FORMAT:
            continue
        save_name = Path(str(data.get('file') or '')).name
        if save_name and (old_dir / save_name).is_file() and not (new_dir / save_name).exists():
            try:
                _move_when_free(old_dir / save_name, new_dir / save_name)
                if not (new_dir / sidecar.name).exists():
                    _move_when_free(sidecar, new_dir / sidecar.name)
                moved += 1
            except OSError as error:
                log(f'saves: could not move {save_name} to {new_dir}: {error}')
                left.append(save_name)
    return moved


def _needs_xml_name_patch(path, description):
    """Fast header-only check (<1 ms) for whether an X4 save file's <save name="..."/> needs updating."""
    if not description:
        return False
    path = Path(path)
    try:
        if path.name.endswith('.gz'):
            with gzip.open(path, 'rb') as f:
                head = f.read(4096)
        else:
            with open(path, 'rb') as f:
                head = f.read(4096)
    except (OSError, EOFError, ValueError):
        return False
    _, changed = _patch_xml_head(head, description)
    return changed


# Parallel single-member RFC 1952 gzip (pigz algorithm): 4 MiB plain blocks compressed concurrently in C zlib
# (GIL-released) using raw DEFLATE + Z_SYNC_FLUSH, joined into ONE standard gzip member with GF(2) crc32_combine.
_PAR_GZIP_BLOCK = 4 * 1024 * 1024
_PAR_GZIP_MIN_WORKERS = 2
_PAR_GZIP_MAX_WORKERS = 4
_GZIP_HEADER_FAST = b'\x1f\x8b\x08\x00\x00\x00\x00\x00\x04\xff'
_GZIP_HEADER_DEFAULT = b'\x1f\x8b\x08\x00\x00\x00\x00\x00\x00\xff'
_DEFLATE_EMPTY_FINAL = b'\x03\x00'


def _gf2_matrix_times(mat, vec):
    acc = 0
    idx = 0
    while vec:
        if vec & 1:
            acc ^= mat[idx]
        vec >>= 1
        idx += 1
    return acc


def _gf2_matrix_square(mat):
    return [_gf2_matrix_times(mat, row) for row in mat]


def _crc32_zeros_matrix(n_bytes):
    """Precompute the GF(2) 32x32 shift matrix for advancing CRC-32 across exactly `n_bytes` zero bytes."""
    odd = [0xEDB88320] + [1 << i for i in range(31)]
    even = _gf2_matrix_square(odd)
    odd = _gf2_matrix_square(even)
    mat = [1 << i for i in range(32)]
    n = n_bytes
    while n:
        even = _gf2_matrix_square(odd)
        if n & 1:
            mat = [_gf2_matrix_times(even, row) for row in mat]
        n >>= 1
        if not n:
            break
        odd = _gf2_matrix_square(even)
        if n & 1:
            mat = [_gf2_matrix_times(odd, row) for row in mat]
        n >>= 1
    return mat


_CRC_BLOCK_MATRIX = _crc32_zeros_matrix(_PAR_GZIP_BLOCK)


def _crc32_combine(crc1, crc2, len2):
    """Combine two IEEE 802.3 CRC-32 values over consecutive byte streams (zlib crc32_combine)."""
    if len2 <= 0:
        return crc1 & 0xFFFFFFFF
    if len2 == _PAR_GZIP_BLOCK:
        return (_gf2_matrix_times(_CRC_BLOCK_MATRIX, crc1 & 0xFFFFFFFF) ^ (crc2 & 0xFFFFFFFF)) & 0xFFFFFFFF
    odd = [0xEDB88320] + [1 << i for i in range(31)]
    even = _gf2_matrix_square(odd)
    odd = _gf2_matrix_square(even)
    c1 = crc1 & 0xFFFFFFFF
    n = len2
    while True:
        even = _gf2_matrix_square(odd)
        if n & 1:
            c1 = _gf2_matrix_times(even, c1)
        n >>= 1
        if n == 0:
            break
        odd = _gf2_matrix_square(even)
        if n & 1:
            c1 = _gf2_matrix_times(odd, c1)
        n >>= 1
        if n == 0:
            break
    return (c1 ^ (crc2 & 0xFFFFFFFF)) & 0xFFFFFFFF


def _compress_raw_deflate_block(data, level):
    comp = zlib.compressobj(level, zlib.DEFLATED, -zlib.MAX_WBITS)
    compressed = comp.compress(data) + comp.flush(zlib.Z_SYNC_FLUSH)
    return compressed, zlib.crc32(data) & 0xFFFFFFFF, len(data)


def _parallel_gzip_write(plain_chunks, raw_out, level=1, workers=None):
    """Write a 100% standard single-member RFC 1952 gzip stream from an iterable of uncompressed byte chunks.
    Compresses 2 MiB blocks concurrently in C zlib (GIL released) and combines CRC-32 via GF(2) matrix math."""
    out = _Hashing(raw_out)
    header = _GZIP_HEADER_FAST if level <= 1 else _GZIP_HEADER_DEFAULT
    out.write(header)
    n_workers = workers or min(_PAR_GZIP_MAX_WORKERS, max(_PAR_GZIP_MIN_WORKERS, (os.cpu_count() or 2)))
    buf = bytearray()
    total_crc = 0
    total_len = 0
    pending = []
    max_inflight = n_workers * 2

    def drain(limit):
        nonlocal total_crc, total_len
        while len(pending) > limit:
            compressed, block_crc, block_len = pending.pop(0).result()
            out.write(compressed)
            total_crc = _crc32_combine(total_crc, block_crc, block_len)
            total_len += block_len

    with ThreadPoolExecutor(max_workers=n_workers, thread_name_prefix='x4ls-gz') as pool:
        for piece in plain_chunks:
            if not piece:
                continue
            buf.extend(piece)
            while len(buf) >= _PAR_GZIP_BLOCK:
                block = bytes(buf[:_PAR_GZIP_BLOCK])
                del buf[:_PAR_GZIP_BLOCK]
                pending.append(pool.submit(_compress_raw_deflate_block, block, level))
                drain(max_inflight)
        if buf:
            if not pending:
                # Small payload (< 2 MiB): single direct raw-deflate block with Z_FINISH (no pool wait).
                block = bytes(buf)
                comp = zlib.compressobj(level, zlib.DEFLATED, -zlib.MAX_WBITS)
                out.write(comp.compress(block) + comp.flush(zlib.Z_FINISH))
                total_crc = zlib.crc32(block) & 0xFFFFFFFF
                total_len = len(block)
                out.write(struct.pack('<II', total_crc, total_len & 0xFFFFFFFF))
                return out
            pending.append(pool.submit(_compress_raw_deflate_block, bytes(buf), level))
        drain(0)
    out.write(_DEFLATE_EMPTY_FINAL)
    out.write(struct.pack('<II', total_crc & 0xFFFFFFFF, total_len & 0xFFFFFFFF))
    return out


def _iter_decompressed_patched(path, description):
    """Stream uncompressed bytes from a .gz file, patching <save name="..."/> in the first chunk."""
    dec = zlib.decompressobj(16 + zlib.MAX_WBITS)
    head_buf = bytearray()
    head_patched = False
    with open(path, 'rb') as source:
        while True:
            raw = source.read(1 << 20)
            if not raw:
                break
            plain = dec.decompress(raw)
            if not plain:
                continue
            if not head_patched:
                head_buf.extend(plain)
                if len(head_buf) < 4096:
                    continue
                patched, changed = _patch_xml_head(bytes(head_buf), description)
                head_buf.clear()
                head_patched = True
                if not changed:
                    return
                yield patched
            else:
                yield plain
    rem = dec.flush()
    if not head_patched:
        if rem:
            head_buf.extend(rem)
        if head_buf:
            patched, changed = _patch_xml_head(bytes(head_buf), description)
            if not changed:
                return
            yield patched
    elif rem:
        yield rem


def patch_save_xml_name(path, description, level=1):
    """Rewrite <info><save name="..."/> inside an X4 save (.xml or .xml.gz) atomically.
    Returns (path, sha256, bytes) when modified, or None if the file is not X4 save XML or already matches."""
    if not description:
        return None
    path = Path(path)
    if not _needs_xml_name_patch(path, description):
        return None
    part = path.with_name(path.name + '.retag.part')
    try:
        if path.name.endswith('.gz'):
            with open(part, 'wb') as raw:
                out = _parallel_gzip_write(_iter_decompressed_patched(path, description), raw, level=level)
                raw.flush()
                os.fsync(raw.fileno())
        else:
            with open(path, 'rb') as source, open(part, 'wb') as raw:
                out = _Hashing(raw)
                head = source.read(4096)
                patched, changed = _patch_xml_head(head, description)
                if not changed:
                    return None
                out.write(patched)
                for block in iter(lambda: source.read(1 << 20), b''):
                    out.write(block)
                raw.flush()
                os.fsync(raw.fileno())
        os.replace(part, path)
        return path, out.digest.hexdigest(), out.bytes
    except (OSError, EOFError, ValueError, zlib.error):
        try:
            part.unlink(missing_ok=True)
        except OSError:
            pass
        return None


# A periodic save as X4 itself writes it (session/periodic_save.h: the title 'MP save <step>', native_gate_save_level 1): one
# gzip member with this header, X4's own zlib at level 1. MEASURED 24 Dec: the same bytes come out of zlib 1.3.1 here.
GAME_GZIP_HEAD = b'\x1f\x8b\x08\x00\x00\x00\x00\x00\x04\x0a'
GAME_SAVE_NAME = 'MP save {tick}'


def only_renamed(path, sidecar):
    """True when a periodic save differs from the file its sidecar names by nothing but the name this launcher wrote inside
    it. 0.28.3 .. 0.29.0.2 noted a big save's hash before that rewrite and the new one only at the next save or the
    session's regular end: after a crash the newest autosave was refused. The proof is the noted hash itself: with the
    game's own name back and packed as the game packs, the bytes must have the sidecar's SHA-256 and length. Only reads."""
    tick, sha, size = sidecar.get('tick'), sidecar.get('sha256'), sidecar.get('bytes')
    if (sidecar.get('kind') != 'periodic' or sidecar.get('verified') is not True or sidecar.get('xml_sha256')
            or type(tick) is not int or type(size) is not int or not str(path).endswith('.xml.gz')):
        return False   # with xml_sha256 the rewrite was noted: a file with another hash is another file
    digest, length = hashlib.sha256(GAME_GZIP_HEAD), len(GAME_GZIP_HEAD)
    unpack, pack = zlib.decompressobj(16 + zlib.MAX_WBITS), zlib.compressobj(1, zlib.DEFLATED, -zlib.MAX_WBITS, 8)
    crc = count = 0
    head = b''   # the first 4 KB, until the name in them is the game's again; then None
    try:
        with open(path, 'rb') as source:
            for raw in iter(lambda: source.read(1 << 20), b''):
                if unpack.eof:
                    return False
                plain = unpack.decompress(raw)
                if head is not None:
                    head += plain
                    if len(head) < 4096 and not unpack.eof:
                        continue
                    plain, renamed = _patch_xml_head(head, GAME_SAVE_NAME.format(tick=tick))
                    if not renamed:
                        return False
                    head = None
                crc, count = zlib.crc32(plain, crc), count + len(plain)
                packed = pack.compress(plain)
                digest.update(packed)
                length += len(packed)
    except (OSError, zlib.error):
        return False
    if not unpack.eof or unpack.unused_data:
        return False
    tail = pack.flush() + struct.pack('<II', crc, count & 0xFFFFFFFF)
    digest.update(tail)
    return digest.hexdigest() == sha and length + len(tail) == size


def gzip_save(path, level=6, description=None):
    """<name>.xml -> <name>.xml.gz beside it (written as .part, synced, renamed), then the .xml goes. Returns (gz path,
    its SHA-256, its size). When `description` is given and the XML has an X4 <save name="..."/> header, updates it on
    the fly while compressing."""
    path = Path(path)
    target = path.with_name(path.name + '.gz')
    part = path.with_name(path.name + '.gz.part')

    def _iter_plain(source):
        head = source.read(4096)
        if description:
            head, _ = _patch_xml_head(head, description)
        if head:
            yield head
        for block in iter(lambda: source.read(1 << 20), b''):
            yield block

    with open(path, 'rb') as source:
        try:
            with open(part, 'wb') as raw:
                out = _parallel_gzip_write(_iter_plain(source), raw, level=level)
                raw.flush()
                os.fsync(raw.fileno())
        except BaseException:
            part.unlink(missing_ok=True)
            raise
    os.replace(part, target)
    try:
        path.unlink()
    except OSError:
        pass
    return target, out.digest.hexdigest(), out.bytes


class Gzipper:
    """Raw saves gzipped one at a time on a background thread at low priority (gzip_save). add() queues a file with a
    tag; results() hands back (tag, xml path, gz path or None, sha256, bytes, error) for the files done since the last
    call; busy() counts the files queued or running."""

    def __init__(self, level=6, work=gzip_save):
        self.level, self.work = level, work
        self.jobs, self.lock, self.done, self.count, self.thread = queue.Queue(), threading.Lock(), [], 0, None

    def add(self, path, tag, description=None):
        with self.lock:
            self.count += 1
            if self.thread is None:
                self.thread = threading.Thread(target=self.run, name='x4ls-gzip', daemon=True)
                self.thread.start()
        self.jobs.put((Path(path), tag, description))

    def run(self):
        _low_priority()
        while True:
            path, tag, description = self.jobs.get()
            gz_t0 = time.monotonic()
            tag_kind = tag[0] if isinstance(tag, tuple) and tag else 'save'
            try:
                if isinstance(tag, tuple) and tag and tag[0] == 'retag_periodic':
                    patched = patch_save_xml_name(path, description, level=1)
                    if patched is not None:
                        gz, sha, size = patched
                        result = (tag, path, gz, sha, size, None)
                    else:
                        result = (tag, path, None, None, None, None)
                elif self.work is gzip_save and description:
                    gz, sha, size = self.work(path, self.level, description=description)
                    result = (tag, path, gz, sha, size, None)
                else:
                    gz, sha, size = self.work(path, self.level)
                    result = (tag, path, gz, sha, size, None)
                if result[2] is not None:
                    perflog.record('save', f'{tag_kind}_gzip', (time.monotonic() - gz_t0) * 1000.0,
                                   bytes=result[4] or 0, ok=True)
            except (OSError, EOFError, ValueError) as error:
                perflog.record('save', f'{tag_kind}_gzip', (time.monotonic() - gz_t0) * 1000.0,
                               ok=False, err=type(error).__name__)
                result = (tag, path, None, None, None, str(error))
            with self.lock:
                self.done.append(result)
                self.count -= 1

    def busy(self):
        with self.lock:
            return self.count

    def unread(self):
        """Files done that results() has not handed back yet."""
        with self.lock:
            return len(self.done)

    def results(self):
        with self.lock:
            out, self.done = self.done, []
        return out

    def wait(self, timeout):
        """Until nothing is queued or running, or timeout seconds; True when idle."""
        end = time.monotonic() + timeout
        while self.busy() and time.monotonic() < end:
            time.sleep(0.2)
        return not self.busy()


def keep_ticks(ticks, keep, first_desync=None):
    """Which of the saved ticks stay (see the module text)."""
    ticks = sorted(set(ticks))
    if first_desync is None:
        return set(ticks[-keep:])
    before = [t for t in ticks if t < first_desync]
    after = [t for t in ticks if t >= first_desync]
    return set(before[-keep:]) | set(after[:1]) | set(after[-keep:])


class Collector:
    """The saves of one run. line() takes a client's save rows; poll() moves what is ready and prunes."""

    def __init__(self, folder, keep=DEFAULT_KEEP, tick_hz=30, log=print, context=None, saved_game=None):
        self.folder, self.keep, self.tick_hz, self.log = Path(folder), max(1, int(keep)), tick_hz, log
        self.pending, self.kept, self.failed, self.frozen_before = [], {}, 0, None   # kept: tick -> {client: path}
        self.made, self.refused, self.uneven = {}, {}, set()                         # tick -> clients; ticks already named
        self.openings = set()                              # ticks of a test's saves behind an opened sector
        self.context = context or {}
        self.game = game_of(self.context, saved_game)
        self.release = own_release()   # who made these saves: savedgames.keep_start
        self.milestones, self.milestone_pending = {}, []   # name -> what its sidecar says; saves to collect (both kinds)
        self.players = {}                                  # a person's saves: name -> what its sidecar says
        self.slot_rows, self.reached = {}, {}              # (client, name, tick) -> {slot: row}; name -> reached row
        self.blueprint_parts = {}                          # (client, name, tick, slot) -> {part: wares}, until all are there
        self.price_parts = {}                              # the same with the stations whose prices are remembered
        self.zipper = Gzipper()                            # raw saves (.xml) gzipped off the steps
        self.owed, self.owed_at = {}, 0.0                  # records the disk did not take: path -> data; the next try
        self.trouble = self.game_trouble = False           # the disk does not take something of ours / of X4's: said once
        self.notice = None                                 # the player's chat (session.Options.save_notice): a text, None when it is over

    def zipping(self):
        """Saves still being gzipped or renamed inside, and those done whose sidecar does not say so yet: until it does, the
        sidecar names the file's old hash and Continue refuses the save."""
        return self.zipper.busy() + self.zipper.unread()

    def not_written(self, what, error):
        """The disk is full, or the folder of the saves is gone: the game goes on, whatever happens to its saves (24 Dec, by
        reading: the error went through the session's loop and closed X4). Said once in the log and to the player; what was
        not written is tried again until it is."""
        if self.trouble:
            return
        self.trouble = True
        why = 'the disk is full' if error.errno == errno.ENOSPC else 'the saves folder cannot be written'
        self.log(f'{what} not written: {why} ({error}); the game goes on, tried again every {RETRY_S} s')
        self.tell(f'{what} failed: {why}. The game goes on; it is written as soon as there is room.' if error.errno == errno.ENOSPC else
                  f'{what} failed: {why}. The game goes on; it is written as soon as that is possible.')

    def game_not_written(self, folder):
        """X4 could not write its autosave: said to the player once, until one is written again."""
        if self.game_trouble:
            return
        self.game_trouble = True
        try:
            full = shutil.disk_usage(folder).free < FULL_BYTES
        except OSError:
            full = False
        self.tell('Autosave failed: the disk is full. The game goes on.' if full else
                  'Autosave failed: X4 could not write the file. The game goes on.')

    def tell(self, text):
        if self.notice is not None:
            try:
                self.notice(text)
            except Exception as error:   # noqa: BLE001 - the words are never worth the game
                self.log(f'the player was not told about the save: {type(error).__name__}: {error}')

    def put_record(self, path, data, what='Autosave'):
        """A save's sidecar on the disk, or owed: write_owed writes it later."""
        try:
            write_record(path, data)
            self.owed.pop(path, None)
        except OSError as error:
            self.owed[path], self.owed_at = data, time.monotonic() + RETRY_S
            self.not_written(what, error)

    def write_owed(self, now=False):
        if self.owed and (now or time.monotonic() >= self.owed_at):
            for path, data in list(self.owed.items()):
                self.put_record(path, data)
        if self.trouble and not self.owed and not any(item.get('again') for item in self.pending + self.milestone_pending):
            self.trouble = False
            self.log('the saves that were not written are written now')
            self.tell(None)

    def index(self, row):
        """A line of saves.jsonl, a list for people: never worth an error."""
        try:
            with (self.folder / 'saves.jsonl').open('a', encoding='utf-8') as index:
                index.write(json.dumps(row, sort_keys=True) + '\n')
        except OSError:
            pass

    def try_again(self, item, source, error, what):
        """True when a save that could not be moved stays waiting. One X4 still holds: 30 quick looks. A full disk or a
        folder that is gone: as long as the file is there, every RETRY_S."""
        item['tries'] += 1
        moved = item.get('moved')   # already in the run folder: gone for good only when that folder is there without it
        if not source.exists() and (moved is None or (moved.parent.is_dir() and not moved.exists())):
            return False
        if not isinstance(error, PermissionError) or item['tries'] >= 30:
            item['again'] = time.monotonic() + RETRY_S
            self.not_written(what, error)
        return True

    def file_stem(self, base_name):
        prefix = safe_filename_prefix(self.game.get('name'))
        return f'{prefix}-{base_name}' if prefix else base_name

    def description_for(self, kind, save_label='', save_file=None):
        return save_description(self.game.get('name'), save_label, kind, save_file)

    def milestone_line(self, client, line, save_folder):
        """A milestone or person's save row of a client's log, or a save's slot row (see the module text); True when it was one."""
        match = SAVE_SLOT.search(line)
        if match:
            name, tick, slot, player, ship, walking, inventory, research, active, chat, post, aboard, left = match.groups()
            place = ACTIVE.fullmatch(active or '')
            self.slot_rows.setdefault((client, name, int(tick)), {})[int(slot)] = {
                'player': hex_id(player), 'ship': hex_id(ship), 'walking': walking == '1',
                'inventory': None if inventory in ('-', 'error') else wares(inventory), 'research': wares(research, amounts=False),
                'active': [int(place.group(1)), place.group(2)] if place else None, 'chat': chat_name(chat),
                'post': post if post and post != '-' else None}   # at a secondary control post (gunner, ...): its name
            if inventory == 'error':   # the probe could not read it: unknown, not empty (milestone.slot_state)
                self.slot_rows[(client, name, int(tick))][int(slot)]['inventory_failed'] = True
            if aboard and aboard != '-':   # ...of another ship than its own: the post and the room there
                self.slot_rows[(client, name, int(tick))][int(slot)]['aboard'] = {'post': aboard.split(':')[0], 'room': hex_id(aboard.split(':')[1])}
            if hex_id(left):   # out in its spacesuit: the ship it left (milestone.suit_ships)
                self.slot_rows[(client, name, int(tick))][int(slot)]['left'] = hex_id(left)
            return True
        match = SAVE_SLOT_BLUEPRINTS.search(line)
        if match:   # behind the slot's row; they count once every part is there
            name, tick, slot, part, parts, count, got = match.groups()
            row = (self.slot_rows.get((client, name, int(tick))) or {}).get(int(slot))
            if row is not None and got != 'error':
                read = self.blueprint_parts.setdefault((client, name, int(tick), int(slot)), {})
                read[int(part)] = got.split(',')
                every = [ware for i in sorted(read) for ware in read[i]]
                if sorted(read) == list(range(1, int(parts) + 1)) and len(every) == int(count):
                    row['blueprints'] = sorted(set(every))
                    del self.blueprint_parts[(client, name, int(tick), int(slot))]
            return True
        match = SAVE_SLOT_PRICES.search(line)
        if match:   # behind the slot's row, too: no list until every part is there
            name, tick, slot, part, parts, count, got = match.groups()
            row = (self.slot_rows.get((client, name, int(tick))) or {}).get(int(slot))
            if row is not None:
                read = self.price_parts.setdefault((client, name, int(tick), int(slot)), {})
                read[int(part)] = [] if got == 'none' else got.split(',')
                if sorted(read) == list(range(1, int(parts) + 1)) and sum(map(len, read.values())) == int(count):
                    row['prices'] = [' '.join(read[i]) for i in sorted(read) if read[i]]
                    del self.price_parts[(client, name, int(tick), int(slot))]
            return True
        match = SAVE_SLOT_AFTER.search(line)
        if match:   # the read nearest the save wins: an item spent or gained between the row and the save is as saved
            name, tick, slot, inventory, throttle, at, stands = match.groups()
            row = (self.slot_rows.get((client, name, int(tick))) or {}).get(int(slot))
            if row is not None and throttle not in (None, '-'):
                try:
                    row['throttle'] = max(-1.0, min(1.0, float(throttle)))
                except ValueError:
                    pass   # no number: as an older row
            if row is not None and (place := standing(stands)):
                row['stands'] = place
            if row is not None and inventory not in ('-', 'error'):
                after = wares(inventory)
                if row.get('inventory_failed') or after != row.get('inventory'):
                    row.pop('inventory_failed', None)
                    row.update(inventory=after, inventory_at=int(at))
            return True
        match = MILESTONE_REACHED.search(line)
        if match:
            self.reached.setdefault(match.group(1), {'age': match.group(2), 'due': int(match.group(3)), 'save': match.group(4)})
            return True
        match = LOCAL_SAVED.search(line)
        if match:
            name, tick, file, slot, save_file = match.groups()
            if '..' in file or file.startswith(('/', '\\')) or ':' in file:
                self.log(f'client {client}: save row names {file!r}: ignored')
                return True
            self.milestone_pending.append({'client': client, 'name': name, 'tick': int(tick), 'source': Path(save_folder) / file,
                                           'bytes': 0, 'sha256': None, 'ms': 0, 'tries': 0, 'kind': 'player',
                                           'asked_by': int(slot), 'save_file': save_file, 'local': True, 'announced': time.time(),
                                           'since': time.monotonic()})
            return True
        match = MILESTONE_SAVED.search(line) or PLAYER_SAVED.search(line)
        if match:
            name, tick, file, size, digest, ms = match.groups()[:6]
            if '..' in file or file.startswith(('/', '\\')) or ':' in file:
                self.log(f'client {client}: save row names {file!r}: ignored')
                return True
            item = {'client': client, 'name': name, 'tick': int(tick), 'source': Path(save_folder) / file, 'bytes': int(size),
                    'sha256': digest, 'ms': int(ms), 'tries': 0, 'kind': 'milestone'}
            if match.re is PLAYER_SAVED:
                item.update(kind='player', asked_by=int(match.group(7)), save_file=match.group(8))
            self.milestone_pending.append(item)
            return True
        return False

    def milestone_poll(self):
        """Moves the announced milestone saves: the lowest client's file is the milestone's, every client's hash goes into
        its sidecar, the other files are deleted (one world, saved by each client)."""
        waiting = []
        for item in self.milestone_pending:
            if item.get('again', 0) > time.monotonic():
                waiting.append(item)
                continue
            folder = self.folder / (PLAYER if item['kind'] == 'player' else MILESTONES)
            records = self.players if item['kind'] == 'player' else self.milestones
            source = item['source']
            if not source.exists() and source.name.endswith('.xml.gz') and source.with_suffix('').exists():
                source = source.with_suffix('')
            if not source.exists():
                if item.get('local'):   # X4 writes it still (LOCAL_COMES_S): by the clock, 30 looks are over in 3 s
                    comes = time.monotonic() - item['since'] < LOCAL_COMES_S
                else:   # the gate hashed this one: it was there
                    item['tries'] += 1
                    comes = item['tries'] < 30
                if comes:
                    waiting.append(item)
                else:
                    self.log(f"client {item['client']}: milestone save {item['name']} not found ({source})")
                continue
            if item.get('local'):   # this client's own save (no gate hash): once X4 is done writing it, its own hash
                try:
                    info = source.stat()
                except OSError:
                    waiting.append(item)
                    continue
                if info.st_mtime < item.get('announced', 0) - LOCAL_FRESH_S:   # not written for this row: not its save
                    if not item.get('stale_said'):
                        item['stale_said'] = True
                        self.log(f"client {item['client']}: {source.name} is older than the save {item['name']} it announced: "
                                 "an earlier game's file, not taken; waiting for X4's")
                    waiting.append(item)
                    continue
                if (info.st_size, info.st_mtime) != item.get('seen') or time.time() - info.st_mtime < LOCAL_SETTLE_S:
                    item['seen'] = (info.st_size, info.st_mtime)
                    waiting.append(item)
                    continue
                try:
                    item['sha256'], item['bytes'] = sha256(source), info.st_size
                except OSError:
                    waiting.append(item)
                    continue
            try:   # the file the gate hashed: its hash and its length (a row whose length differs is no proof of the file)
                ok = sha256(source) == item['sha256'] and source.stat().st_size == item['bytes']
            except OSError:
                waiting.append(item)
                continue
            record = records.setdefault(item['name'], {'tick': item['tick'], 'clients': {}, 'client': None, 'kind': item['kind'],
                                                       'asked_by': item.get('asked_by'), 'save_file': item.get('save_file')})
            if record['tick'] != item['tick']:
                self.log(f"client {item['client']}: milestone {item['name']} saved at tick {item['tick']}, the others at {record['tick']}")
            kept = record['clients'].get(str(record['client'])) if record['client'] is not None else None
            record['clients'][str(item['client'])] = {'sha256': item['sha256'], 'bytes': item['bytes'], 'verified': ok,
                                                      'save_ms': item['ms'], 'tick': item['tick']}
            stem = self.file_stem(item['name'])
            target = folder / (stem + ('.xml.gz' if source.name.endswith('.gz') else '.xml'))
            save_label = item['name'].rsplit('-t', 1)[0] if item['kind'] == 'player' else (milestone_title(item['name']) or item['name'])
            desc = self.description_for(item['kind'], save_label, item.get('save_file'))
            # the lowest client's verified file; a verified file takes the place of one that is not (Continue refuses that)
            keep = kept is None or (ok and (item['client'] < record['client'] or not kept['verified']))
            try:
                folder.mkdir(parents=True, exist_ok=True)
                if keep:
                    _move_replace(source, target)
                    if record.get('file') and record['file'] != target.name:   # the file it takes the place of
                        with contextlib.suppress(OSError):   # it is only in the way: the new one is here and gets its record
                            (folder / record['file']).unlink(missing_ok=True)
                    record['client'], record['file'], record['stem'], record['description'] = item['client'], target.name, stem, desc
                else:
                    source.unlink()
            except OSError as error:
                if self.try_again(item, source, error, 'Save'):
                    waiting.append(item)
                else:
                    self.log(f"client {item['client']}: milestone save {item['name']} not collected ({error})")
                continue
            item.pop('again', None)
            if keep:
                record.pop('file_sha256', None)
                record.pop('file_bytes', None)
                if ok and target.name.endswith('.xml.gz'):
                    patched = patch_save_xml_name(target, desc, level=1)
                    if patched is not None:
                        record['file_sha256'], record['file_bytes'] = patched[1], patched[2]
                if item['kind'] == 'player':
                    phase_name = ('desync_save' if (item.get('save_file') == 'desync'
                                                    or str(item['name']).startswith('desync-'))
                                  else 'player_save')
                else:
                    phase_name = 'milestone_save'
                ms_val = float(item['ms']) if item['ms'] else max(0.0, (time.time() - item.get('announced', time.time())) * 1000.0)
                perflog.record('save', phase_name, ms_val,
                               bytes=record.get('file_bytes') or item['bytes'], tick=item['tick'],
                               verified=bool(ok), local=bool(item.get('local')), retries=int(item.get('tries', 0)))
            self.write_sidecar(item['name'], item['kind'])
            self.log(f"{'save' if item['kind'] == 'player' else 'milestone'} {item['name']} (tick {item['tick']}), client {item['client']}: "
                     + (f'kept as {target.name}' if keep else 'its hash noted') + ('' if ok else ", SHA-256 DIFFERS from the gate's"))
            if keep and target.name.endswith('.xml'):
                self.zipper.add(target, (item['kind'], item['name'], item['client']), description=desc)
        self.milestone_pending = waiting

    def sidecar(self, kind, name, rows, client, tick, file, sha, size, verified, clients=None, description=None):
        """What a save's sidecar says (any kind): the rows of the client whose file it is, the session's files."""
        slots = self.slot_rows.get((client, rows, tick)) or {}
        names = {str(k): v['chat'] for k, v in sorted(slots.items()) if v.get('chat')}
        game = dict(self.game, played_ticks=self.game['played_ticks'] + tick, tick_hz=self.tick_hz)
        out = {'format': SIDECAR_FORMAT, 'game': game, 'names': names, 'kind': kind, 'name': name, 'story': None, 'milestone': None, 'slot': None, 'title': None,
               'tick': tick, 'file': file, 'client': client, 'sha256': sha, 'bytes': size, 'verified': verified,
               'clients': clients or {str(client): {'sha256': sha, 'bytes': size, 'verified': verified, 'tick': tick}},
               'slots': {str(k): v for k, v in sorted(slots.items())}, 'prepared': bool(slots),
               'session': for_older(self.context.get('session')), 'spec': self.context.get('spec'), 'recipe': self.context.get('recipe'),
               'release': self.release, 'overlay': self.context.get('overlay'), 'run': str(self.folder.parent), 'collected': time.strftime('%Y-%m-%d %H:%M:%S')}
        if out['session'] is not self.context.get('session'):   # it names a player's copies in both forms (for_older)
            out['forms'] = 1
        if description:
            out['description'] = description
        return out

    def write_sidecar(self, name, kind='milestone'):
        record = (self.players if kind == 'player' else self.milestones)[name]
        kept = record['clients'][str(record['client'])]
        data = self.sidecar(kind, name, name, record['client'], record['tick'], record.get('file'), record.get('file_sha256') or kept['sha256'],
                            record.get('file_bytes') or kept['bytes'], kept['verified'], record['clients'],
                            description=record.get('description'))
        if record.get('file_sha256'):   # gzipped or retagged here: the file's hash; the gate's beside it
            data.update(xml_sha256=kept['sha256'], xml_bytes=kept['bytes'])
        if kind == 'player':
            data.update(slot=record['asked_by'], asked_by=record['asked_by'], save_file=record['save_file'],
                        save_name=name.rsplit('-t', 1)[0])
        else:
            story, n, slot = MILESTONE_NAME.fullmatch(name).groups()
            data.update(story=story, milestone=int(n), slot=int(slot), title=milestone_title(name), reached=self.reached.get(name))
        folder = self.folder / (PLAYER if kind == 'player' else MILESTONES)
        stem = record.get('stem') or name
        self.put_record(folder / f'{stem}.json', data, 'Save')

    def line(self, client, line, save_folder):
        """A client's log line: queues a save it announces; True when the line was a periodic or milestone save row."""
        if ('MILESTONE' in line or 'SAVE_SLOT' in line or 'PLAYER_SAVE' in line or 'LOCAL_SAVE' in line) and                 self.milestone_line(client, line, save_folder):
            return True
        match = OPENING.search(line)
        if match:
            self.openings.add(int(match.group(1)))
            return True
        match = SAVED.search(line)
        if match:
            tick, name, size, digest, ms = int(match.group(1)), match.group(2), int(match.group(3)), match.group(4), int(match.group(5))
            if '..' in name or name.startswith(('/', '\\')) or ':' in name:
                self.log(f'client {client}: periodic save row names {name!r}: ignored')
                return True
            self.made.setdefault(tick, set()).add(client)
            if self.game_trouble:
                self.game_trouble = False
                if not self.trouble:
                    self.tell(None)
            self.uneven_check(tick)
            if tick in self.openings:
                self.take_opening(client, tick, Path(save_folder) / name)
                return True
            self.pending.append({'client': client, 'tick': tick, 'source': Path(save_folder) / name, 'bytes': size,
                                 'sha256': digest, 'ms': ms, 'tries': 0})
            return True
        match = FAILED.search(line)
        if match:
            self.failed += 1
            self.refused.setdefault(int(match.group(1)), set()).add(client)
            self.log(f'client {client}: no periodic save of tick {match.group(1)} ({match.group(2)}, {match.group(3)})')
            self.uneven_check(int(match.group(1)))
            if match.group(3) in ('save_file', 'mpsave_folder'):   # X4 itself could not write it
                self.game_not_written(Path(save_folder))
            return True
        return False

    def take_opening(self, client, tick, source):
        """A test's save behind an opened sector: into RUN/saves/openings, all of them, without a record. It is there to be compared
        with the other PC's; it is no saved game, so no list shows it and nothing makes room at its cost."""
        target = self.folder / 'openings' / f"c{client}-t{tick}{'.xml.gz' if source.name.endswith('.gz') else '.xml'}"
        try:
            target.parent.mkdir(parents=True, exist_ok=True)
            _move_replace(source, target)
        except OSError as error:
            self.log(f'client {client}: the save of tick {tick} behind an opened sector was not collected ({error})')
            return
        self.log(f'client {client}: save of tick {tick}, behind an opened sector: openings/{target.name}')

    def uneven_check(self, tick):
        """A tick some clients saved and others did not: said once (a save has effects on the world that made it)."""
        if tick not in self.uneven and self.made.get(tick) and self.refused.get(tick):
            self.uneven.add(tick)
            self.log(f'PERIODIC SAVE UNEVEN at tick {tick}: saved by client(s) {sorted(self.made[tick])}, not by {sorted(self.refused[tick])}; '
                     f'a desync after this tick may come from the save itself')

    def poll(self, first_desync=None):
        """One look at the announced saves (look). It runs in the session's loop: no error of a disk may leave it."""
        try:
            self.look(first_desync)
        except OSError as error:
            self.not_written('Autosave', error)

    def look(self, first_desync=None):
        """Moves the announced saves into the run folder (a file X4 still holds is tried again) and prunes."""
        if self.milestone_pending:
            self.milestone_poll()
        for item in list(self.pending):
            if item.get('again', 0) > time.monotonic():
                continue
            try:
                self.take(item)
            except OSError as error:   # its file is moved already: the rest at a later look, the other saves now
                item['again'] = time.monotonic() + RETRY_S
                self.not_written('Autosave', error)
        stay = keep_ticks({item['tick'] for item in self.pending}, self.keep, first_desync)
        for item in list(self.pending):   # a drive gone for hours: no more autosaves wait in X4's folder than would be kept
            if item['tick'] not in stay:
                try:
                    item['source'].unlink(missing_ok=True)
                    if 'moved' in item:   # in the run folder already, without a record: nobody would ever delete it
                        item['moved'].unlink(missing_ok=True)
                except OSError:
                    continue
                self.forget(item)
                self.log(f"client {item['client']}: the autosave of tick {item['tick']} was never collected and makes room for newer ones")
        self.zip_poll()
        self.prune(first_desync)
        self.write_owed()

    def forget(self, item):
        self.pending = [one for one in self.pending if one is not item]

    def take(self, item):
        """One announced autosave into the run folder with its record. It leaves self.pending the moment its record is there
        (24 Dec, by v3-apart: an error at the next one took it again, its file renamed inside by then, and its record then
        said 'not verified', which Continue refuses)."""
        source = item['source']
        if not source.exists() and source.name.endswith('.xml.gz') and source.with_suffix('').exists():
            source = source.with_suffix('')   # a profile that writes its saves uncompressed
        base_name = f"c{item['client']}-t{item['tick']}"
        stem = self.file_stem(base_name)
        # moved at an earlier look that a disk error ended before its record: it is there, under that name
        target = item.get('moved') or self.folder / f"{stem}{'.xml.gz' if source.name.endswith('.gz') else '.xml'}"
        desc = self.description_for('periodic')
        try:
            self.folder.mkdir(parents=True, exist_ok=True)
            if 'moved' not in item:
                _move_replace(source, target)
                item['moved'] = target
            target.stat()   # a drive that went away after the move: wait for it, do not forget the save
        except OSError as error:
            if not self.try_again(item, source, error, 'Autosave'):
                self.forget(item)
                self.log(f"client {item['client']}: periodic save of tick {item['tick']} not collected ({error})")
            return
        ok = sha256(target) == item['sha256'] and target.stat().st_size == item['bytes']
        file_sha, file_bytes = item['sha256'], target.stat().st_size
        retagged = False
        retag_async = False
        if ok and target.name.endswith('.xml.gz') and _needs_xml_name_patch(target, desc):
            if file_bytes <= RETAG_SYNC_BYTES:
                patched = patch_save_xml_name(target, desc, level=1)
                if patched is not None:
                    file_sha, file_bytes, retagged = patched[1], patched[2], True
            else:
                retag_async = True
        record = {'tick': item['tick'], 'client': item['client'], 'file': target.name, 'bytes': file_bytes,
                  'sha256': file_sha, 'verified': ok, 'save_ms': item['ms'], 'minute': round(item['tick'] / self.tick_hz / 60, 1),
                  'collected': time.strftime('%Y-%m-%d %H:%M:%S')}
        self.index(record)
        self.kept.setdefault(item['tick'], {})[item['client']] = target
        # its sidecar (x4ls continue --save): the rows the probe wrote before it, the session it belongs to
        data = self.sidecar('periodic', base_name, f"periodic-t{item['tick']}", item['client'], item['tick'],
                            target.name, file_sha, file_bytes, ok,
                            clients={str(item['client']): {'sha256': item['sha256'], 'bytes': item['bytes'], 'verified': ok, 'tick': item['tick']}},
                            description=desc)
        if retagged:
            data.update(xml_sha256=item['sha256'], xml_bytes=item['bytes'])
        self.put_record(_sidecar_path(target), data)
        self.forget(item)   # its record is written or owed: whatever goes wrong from here on, it is never taken again
        self.log(f"save of tick {item['tick']} (minute {record['minute']:g}), client {item['client']}: {target.name}, "
                 f"{record['bytes'] / 1e6:.1f} MB, written in {item['ms'] / 1000:.1f} s" + ('' if ok else ', SHA-256 DIFFERS from the gate\'s'))
        perflog.record('save', 'periodic_save', float(item['ms']), bytes=file_bytes, tick=item['tick'],
                       verified=bool(ok), retries=int(item.get('tries', 0)))
        if target.name.endswith('.xml'):
            self.zipper.add(target, ('periodic', item['tick'], item['client']), description=desc)
        elif retag_async:
            self.zipper.add(target, ('retag_periodic', item['tick'], item['client']), description=desc)

    def zip_poll(self):
        """The raw saves gzipped since the last look: each kept save now names its .gz (the sidecar with the .gz's hash and
        size, the gate's XML hash as xml_sha256; a line in saves.jsonl); one pruned meanwhile goes with its .gz."""
        for tag, xml, gz, sha, size, error in self.zipper.results():
            if error:
                if tag[0] not in ('periodic', 'retag_periodic') or self.kept.get(tag[1], {}).get(tag[2]) == xml:   # not one pruned meanwhile
                    self.log(f'{xml.name}: not gzipped ({error}); kept as it is')
                continue
            if tag[0] == 'retag_periodic':
                _, tick, client = tag
                if gz is None or self.kept.get(tick, {}).get(client) != xml:
                    continue
                sidecar = _sidecar_path(gz)
                try:
                    data = self.owed.get(sidecar) or json.loads(sidecar.read_text(encoding='utf-8'))
                    data.update(file=gz.name, xml_sha256=data.get('xml_sha256') or data.get('sha256'),
                                xml_bytes=data.get('xml_bytes') or data.get('bytes'), sha256=sha, bytes=size)
                    self.put_record(sidecar, data)
                except (OSError, ValueError) as failure:
                    self.log(f'{sidecar.name}: not updated for {gz.name} ({failure})')
                continue
            if tag[0] == 'periodic':
                _, tick, client = tag
                if self.kept.get(tick, {}).get(client) != xml:
                    try:
                        gz.unlink()
                    except OSError:
                        pass
                    continue
                self.kept[tick][client] = gz
                sidecar = _sidecar_path(gz)
                try:
                    data = self.owed.get(sidecar) or json.loads(sidecar.read_text(encoding='utf-8'))
                    data.update(file=gz.name, xml_sha256=data.get('xml_sha256') or data.get('sha256'),
                                xml_bytes=data.get('xml_bytes') or data.get('bytes'), sha256=sha, bytes=size)
                    self.put_record(sidecar, data)
                except (OSError, ValueError) as failure:
                    self.log(f'{sidecar.name}: not updated for {gz.name} ({failure})')
                self.index({'tick': tick, 'client': client, 'file': gz.name, 'gzip_of': xml.name, 'sha256': sha, 'bytes': size,
                            'collected': time.strftime('%Y-%m-%d %H:%M:%S')})
                self.log(f'save of tick {tick}, client {client}: gzipped to {gz.name}, {size / 1e6:.1f} MB')
                continue
            kind, name, client = tag
            record = (self.players if kind == 'player' else self.milestones).get(name)
            if not record or record.get('file') != xml.name or record.get('client') != client:
                continue   # another client's file took its place meanwhile: its own gzip follows
            record.update(file=gz.name, file_sha256=sha, file_bytes=size)
            self.write_sidecar(name, kind)
            self.log(f"{'save' if kind == 'player' else 'milestone'} {name}: gzipped to {gz.name}, {size / 1e6:.1f} MB")

    def finish(self, timeout=600, local_wait=LOCAL_WAIT_S, nap=1.0):
        """At the run's end: every save announced but not yet collected waited for, at most local_wait seconds: a client's
        own save after its session ended (LOCAL_SAVE: no gate hash, collected once X4 has written it; hl10b, 7 Dec: the
        session ended with the connection, the run's result came at once and the save the page named was never collected)
        and a person's, host-left or desync save whose file is not there yet (a player who closes X4 right after the ended
        page); then the gzips still running finished (at most timeout seconds; a save not gzipped by then stays a valid
        .xml with its sidecar) and noted."""
        for item in self.pending + self.milestone_pending:   # the disk may have room by now: a last try of each
            item.pop('again', None)
        if self.pending:
            self.poll(self.frozen_before)
        self.write_owed(now=True)
        deadline, said = time.time() + local_wait, False
        while self.milestone_pending:
            try:
                self.milestone_poll()
            except OSError as error:
                self.not_written('Save', error)
            if not self.milestone_pending or time.time() >= deadline or all(item.get('again') for item in self.milestone_pending):
                break   # all there, too late, or only saves the disk did not take in this last try
            if not said:
                said = True
                self.log(f'waiting for {len(self.milestone_pending)} save(s) to be written before the run ends')
            time.sleep(nap)
        if self.zipper.busy():
            self.log(f'gzipping {self.zipper.busy()} save(s) before the run ends')
            if not self.zipper.wait(timeout):
                self.log(f'{self.zipper.busy()} save(s) not gzipped in {timeout} s: they stay .xml')
        self.zip_poll()
        for item in self.pending:
            self.log(f"client {item['client']}: the autosave of tick {item['tick']} stays in X4's own folder: {item['source']}")
        for path in self.owed:
            self.log(f'{path.name} could not be written: this save is not in the list of saved games')

    def prune(self, first_desync=None):
        stay = keep_ticks(self.kept, self.keep, first_desync)
        for tick in sorted(set(self.kept) - stay):
            for path in self.kept.pop(tick).values():
                self.owed.pop(_sidecar_path(path), None)
                for one in (path, _sidecar_path(path),
                            path.with_name(path.name + '.gz') if path.name.endswith('.xml') else path):
                    try:
                        one.unlink()
                    except OSError:
                        pass
        if first_desync is not None and self.frozen_before != first_desync:
            self.frozen_before = first_desync
            before = sorted(t for t in self.kept if t < first_desync)
            self.log(f'first desync at tick {first_desync}: the saves of ' + (', '.join(f'tick {t}' for t in before) or 'no earlier tick') +
                     f' stay in {self.folder} (a rerun starts from one of them)')

    def summary(self):
        return {'folder': str(self.folder), 'ticks': sorted(self.kept), 'failed': self.failed, 'uneven': sorted(self.uneven),
                'files': sorted(path.name for files in self.kept.values() for path in files.values()),
                'milestones': sorted(self.milestones), 'player_saves': sorted(self.players)}
