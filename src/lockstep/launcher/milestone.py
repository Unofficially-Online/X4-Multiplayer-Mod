"""x4ls continue: a new session from a session's save, every player as saved: a milestone save
(RUN/saves/milestones/<story>-M<n>-slot<k>.xml.gz), a person's save (RUN/saves/player/<name>-t<T>.xml.gz) or a periodic save
(RUN/saves/c<K>-t<T>.xml.gz), each with its sidecar (<name>.json beside it). A save of an older build has none: then
--session (its session.json) and --overlay (a folder with its play-recipe.json) stand in for it, and the slots' ships and
inventory come from their saved player objects (one per slot 2..N that sat in a ship) and the stories are claimed again
by their scripts' names only.

A story milestone (tools/dev/native_gate_milestones.py) is a completed mission chapter; at each one every client of a play
session saved the world at one tick, and x4ls play kept the save with a JSON sidecar (saves.py: the milestone, every
client's hash, each slot's player, ship, inventory and research at the save, and the session it came from). This turns
that save into a session that goes on from there, so a playthrough is not played again from its start:

  1. one player object: X4 loads a save with exactly one (UniverseClass::Import, "Invalid number of players"), and a
     session's save holds one per seated slot. X4's own player (slot 1) stays as saved, with everything it holds; the
     others are taken out of a copy, their inventory, blueprints and research read from it first;
  2. the session (session.json): the first session's registration with this save, no fixture, slot 1 in the ship the
     save has X4's player in, slot k in the ship the milestone's row names (its saved occupied ship; the ship it sat in
     when it was on foot, from which it stands up at its saved place: foot_places), no kits (money, standing, the shared library and every mission's state are in the save), and
     a 'continue' block: the slots' saved inventory and, with factions, their research and blueprints. A slot out in
     its spacesuit at the save (its row names the suit) starts in that suit, where it was (SUIT);
  3. the play overlay from the first session's recipe (tools/build_play_overlay.py --session): its stories' files and
     copies as before, but no story begins again; the probe gives the missions back (native_gate_continue: the MD's
     saved owner table and the session's story roots, claimed for their slots at tick 32; right after the claims each
     slot 2..N's active mission, named by the save's SAVE_SLOT row: CONTINUE_ACTIVE) and the slots' inventory at the
     window's tick 8.
Then x4ls play as for any session (or x4ls host --milestone for netplay). No X4 runs here: the save is used as it is.

What cannot be kept (the gate's own state, not in an X4 save; rebuilt as said):
  - the slots' player objects 2..N themselves: new ones at the take, as in every session, seated in their saved ships
    (one on foot stands at its saved place, one in its suit is in it: players/slots/pilot_start.h); their inventory, research and blueprints come back, their
    encyclopedia and map knowledge of their own (coop shares the player faction's anyway) and the values scripts kept on
    them do not. What a script kept OF them points at nothing after the load: the stories' library steps that watch
    the player's object (md.LIB_Generic.ApproachObject_Handler's default player.entity: "fly to the wreck") keep it.
    A slot's story copies made since 3 Dec give such a step the slot's new player object once the probe has named it
    (native_gate_plot_copies.py 'watch', step_watch); the copies of a session made before get that here (watch_copies) when
    this PC's game data makes the session's own copies (3 Dec, 0.25.2 three-player continue: player 3's cadet story
    waited for an object that was gone and never left "fly to the wreck"). Every other reference of the save to a player
    that is not its mission's own current player (offers' and missions' owners, a story copy's frames before the take
    that kept player 1's ship, a wingmate's leader pilot) is named in OUT/player-refs.txt and repointed: in the copy, or
    by the session's MD once the new objects are named (player_refs; tools/dev/native_gate_player_refs.py);
  - the mission owner table: rebuilt from the MD lists the probe filled before the save and from the session's story
    roots; the frames of an owned cue before tick 32 run as nobody's (as any story before its begin);
  - the active mission of each player 2..N as an ID (the gate's own: a save holds the manager's, slot 1's): the save's
    SAVE_SLOT row names it by its place in the mission list and its type, and the probe makes the mission there slot k's
    active one again at tick 32 (else the slot's one plot mission); slot 1's is X4's, kept;
  - in factions mode the relation steps between the slots' factions are set again from the recipe (neutral unless named);
  - the gate's per-tick state (clocks, RNG words, caches): a new session from tick 0, as every session from a save.
"""
from collections import Counter
from dataclasses import dataclass, field
import contextlib
import copy
import gzip
import hashlib
import json
import os
import math
from pathlib import Path
import re
import subprocess
import sys
import time
import xml.etree.ElementTree as ET

from . import areaevent
from . import lostfigures
from . import saves
from .modname import MOD_NAME

_ORIG_SUBPROCESS_RUN = subprocess.run

ROOT = Path(__file__).resolve().parents[3]
DEV = ROOT / 'tools/dev'
SESSION_SAVE = 'session-save.xml.gz'
SESSION_JSON = 'session.json'
COMPONENT = re.compile(rb'^\s*<component\b([^>]*)>')
ATTR = re.compile(rb'\b(class|id|macro|owner|name|lastcontrolled|state)="([^"]*)"')
SAVED = re.compile(r'\[0x([0-9a-f]{1,16})\]')
# Our MD scripts whose state belongs to one session start and must begin again in a continued one: the identity setup's
# step counter (X4LAN_PlayerIdentity State.$ordinal; a continued session's step 1 was refused as refused_md_sequence and
# its probe stopped at tick 20, live rk8 continue 24 Nov). Left out of the copy, X4 starts the script afresh at the load,
# as the prepare step of x4ls resume did (its capture overlay has no such script).
# X4LAN_LateHulls makes the ships of a session's new players, once: its one cue stands 'complete' in every save of that
# session. When the next session has new players too, X4 kept the cue as saved, no ship was made, and the game ended for
# everybody in step 12 (srvstart-1, 31 Dec: a second friend with a start of his own, one round behind the first).
FRESH_SCRIPTS = (b'X4LAN_PlayerIdentity', b'X4LAN_LateHulls')
MD_SCRIPT = re.compile(rb'^\s*<script id="\d+" name="([A-Za-z0-9_]+)"(/?)>')
# A ship a player flew keeps X4's player movement in the save (<movement ... class="player">: its PlayerController, made
# again at the load). For slots 2..N the gate makes that controller itself at the take and refuses a ship that has one
# (players/slots/pilot_slots.h pslot_seat_ship: ship_controlled, stop 161; live rk8 continue 24 Nov, both clients at tick 35).
# So only X4's own player's ship keeps it. Until 25 Dec every other one left the copy without a movement, and with it went
# its speed (with --keep-flight) and on a highway its place: there the place is the way done, 0 to 1, only the movement
# has it, and the ship began again where the highway begins (z -110 km instead of 0.75 of the way, measured). Now it stays
# as the movement of a ship X4 steers itself (flies_on): X4 reads both kinds' <position> alike (0xe86bb0, READING), and its
# take of the controls carries place and speed of such a ship over (0x4500a0, 0xd83ae0), as at every seat taken in play.
# A suit's is left out as before: it is relative to another object.
PLAYER_MOVEMENT = re.compile(rb'^\s*<movement\b[^>]*\bclass="player"[^>]*?(/?)>')
# A continued session starts every player's ship at rest (default; x4ls continue --keep-flight keeps the saved flight):
# release rk9, 24 Nov, continued from rk8's c3-t18000, where player 2's ship was saved in travel mode at full speed on
# the way to a sector border. The continued game went on with it at once, and the ship flew far into the void before
# the player saw it. What a save keeps of a ship's flight, all of it in the save (the same file on every client, so the
# same world at load everywhere):
#   - its movement's velocity and acceleration, and in the player movement the autopilot's path (<targetpoints>, behavior
#     playerautopilot2; the ship computer flying the player to a target): emptied, as X4 writes a ship at rest;
#   - the travel drive: <travel active="1" factor="14"/> in its engine, plus two effect objects (the drive's exhaust and
#     the travel bubble, effect durations -1): left out;
#   - <boost start="T"/> (boost running since T) becomes <boost/>; <sound travel="1"/> loses travel;
#   - X4's own player's <autopilot target="..."/> (the ship computer's autopilot): the target is left out, and with it the
#     movement's own two lines of the autopilot (AUTOPILOT_LINES).
# How far the throttle is open stays, so the ship picks up speed again by itself: for X4's own player from the movement
# line, for players 2..N from the session's slots (gate.pilot_slot_start_throttle). And who flew in travel mode does so
# again from the start: X4's own player by its line in the save (activity="travel"), players 2..N by the same word of
# theirs, two steps behind the take of their seat and only while they are there. Orders in a ship's queue stay, since
# X4's AI scripts refer to them by ID; a player's ship runs them only on the autopilot, which is off.
REST_ELEMENTS = (b'velocity', b'acceleration')
TRAVEL = re.compile(rb'^\s*<travel\b[^>]*/>\s*$')
TRAVEL_ATTR = re.compile(rb'\s+travel="[^"]*"')
TARGET_ATTR = re.compile(rb'\s+target="[^"]*"')
# A player out in a spacesuit at the save (X4's suit: class spacesuit, the player object inside it; live 3 Dec 2026, a
# cadet milestone saved while players 2 and 3 repaired the satellites in their suits, "slot 2: ship ... is not a ship of
# the save (spacesuit)"). X4 names the ship the suit left on the player object (lastcontrolled="[0x...]", the ship the
# suit's movement is relative to). Until 6 Dec the continued session seated the slot in that ship again and left the empty
# suit floating (the user: a save resumes every player exactly where they were). Now the suit is the slot's hull: it stays
# in the copy at its place, without its player movement (the gate makes the PlayerController at the slot's seat, as in
# every vessel but X4's own player's; so it starts at rest), and the ship it left is named for the way home (the
# continue block's 'suit').
SUIT = 'spacesuit'
# Where a player on foot stood: the walking players' figures keep it in our MD (tools/dev/native_gate_ui_replay.xml, the
# Avatar cue's instances, one per slot and session start: $slot, $walks, $room and its player's place there), so every save has
# it, periodic ones and those of older builds too (a walking slot 2..N's player object itself is parked: not in the save).
FOOT_SCRIPT = 'X4LAN_UiReplay'
FOOT_VARS = {'$slot', '$walks', '$room', '$body', '$polls', '$yaw'}
FOOT_VALUE = re.compile(rb'^\s*<value name="(\$\w+)"([^>]*)/>')
FOOT_CUE = re.compile(rb'^\s*<cue id="\d+"[^>]*\btime="([\d.]+)"')


PILOTABLE_SHIPS = frozenset({'ship_s', 'ship_m', 'ship_l', 'ship_xl'})


def _vessel(cls):
    """A component class a player sits in and flies: a ship or a spacesuit."""
    return cls == SUIT or (cls or '').startswith('ship_')


def company_of(k, sidecar, mode):
    """The company slot k plays for in a session of `mode`: X4's player faction for slot 1 and in one shared company, else
    the slot's own, or the one of the player it shares a company with (the recipe's companies, 'K=J,...')."""
    if mode != 'factions':
        return 'player'
    shares = dict(pair.split('=', 1) for pair in str((sidecar.get('recipe') or {}).get('companies') or '').split(',') if '=' in pair)
    k = int(shares.get(str(k), k))
    return 'player' if k == 1 else f'x4lan_player{k}'


# A component's line, and a ship's own line of who holds its helm (<control><post id="aipilot" component="[0x...]"/>: X4's
# pilot; playerpilot: a player). An empty post is not written.
OWNED_LINE = re.compile(rb'\n[ \t]*<(?:(/)component>|component\b([^\n]*)|post id="(?:ai|player)pilot"[^\n]*\bcomponent=")')


def _find_owned_ships(save, owners, exclude=()):
    """{saved_id: {class, macro, owner, sector, zone, helm, cockpit}} of pilotable ships in `save` owned by a faction in
    `owners` (excluding IDs in `exclude`; no wrecks, none still being built, no laser towers, which are ships to X4 too).
    helm: somebody holds it; cockpit: it has one. Only called on the rare fallback path when a slot's recorded
    ship was sold to an NPC faction, dismantled or destroyed before the save."""
    owners = set(owners)
    exclude = set(exclude)
    found, stack, ids = {}, [], []
    for m in (m for block in tools_lines().blocks(save) for m in OWNED_LINE.finditer(block)):
        if m.group(1):
            if stack:
                stack.pop()
                ids.pop()
            continue
        if m.group(2) is None:
            if ids and ids[-1] in found:
                found[ids[-1]]['helm'] = True
            continue
        raw, empty = m.group(2), m.group(2).rstrip().endswith(b'/>')
        a = _attrs(raw)
        cls, sid = a.get('class'), None
        if cls == 'cockpit':
            above = next((i for i in reversed(ids) if i in found), None)
            if above:
                found[above]['cockpit'] = True
        if cls in PILOTABLE_SHIPS and a.get('owner') in owners and not a.get('state') and 'lasertower' not in (a.get('macro') or ''):
            sid = _saved(a.get('id'))
            if sid and sid not in exclude and a.get('macro'):
                sector = next((m for c, m in reversed(stack) if c == 'sector' and m), None)
                zone = next((m for c, m in reversed(stack) if c == 'zone' and m), None)
                if sector:
                    found[sid] = {'class': cls, 'macro': a['macro'], 'owner': a['owner'], 'sector': sector, 'zone': zone,
                                  'helm': False, 'cockpit': False}
        if not empty:
            stack.append((cls, a.get('macro')))
            ids.append(sid)
    return found


def _another_ship(pool, sector=None, seat=False, shared=False):
    """The saved ID of the ship of `pool` a player goes on with whose own is sold or gone, or None. The same choice on every
    PC: one nobody flies before one that X4's pilot flies (63 of 65 ships of a played company, 25 Dec), then one in SECTOR,
    then the smallest ID. seat: they begin at its helm, so it must have one; shared: and the company is everybody's, so a
    ship at work stays at work."""
    fit = [i for i, ship in pool.items() if not seat or ship.get('cockpit') and not (shared and ship.get('helm'))]
    return min(fit, key=lambda i: (bool(pool[i].get('helm')), pool[i].get('sector') != sector, i), default=None)


def late_place(place, n):
    """Where the ship of a player who comes late is made at a start's place (gamestarts.template 'place'), n: how many ships
    stand there already. A start with a spot of its own: beside them. One without ('near': it begins docked or on foot, or
    names a sector alone, as most of the mods' starts do): X4's own search for a free place around it, as a new game does it.
    Every PC asks at the same step and the search is one in every session (docs/native/history/safe_pos.md)."""
    _, _, _, session_start = tools()
    at = {axis: int(round(place[axis])) for axis in 'xyz'}
    if place.get('near'):
        return dict(at, near=True)
    return dict(at, x=at['x'] + n * session_start.gamestarts.SAME_START_OFFSET)


def _replacement_hull(k, slot_info, first, catalog):
    """Deterministic starter hull dict for a returning slot `k` whose ship was sold/dismantled while on foot and
    whose company owns no other pilotable ships in the save. Uses the slot's start (falling back to the game's
    new-player start if the slot's start is shipless); at a start without a spot of its own X4 finds a free place (late_place)."""
    _, _, _, session_start = tools()
    gs = session_start.gamestarts
    galaxy = gs.galaxy_of(catalog.record(first['base_start']))
    candidates = []
    if (slot_info or {}).get('gamestart'):
        candidates.append(slot_info['gamestart'])
    fallback = game_start_for_new(first, catalog)
    if fallback and fallback not in candidates:
        candidates.append(fallback)
    tpl = None
    for sid in candidates:
        try:
            got = gs.template(catalog, sid, world=True, galaxy=galaxy)
        except gs.CatalogError:
            continue
        if isinstance(got.get('ship'), dict) and got['ship'].get('macro') and isinstance(got.get('place'), dict) and got['place'].get('sector'):
            tpl = got
            break
    if tpl is None:
        return None
    place = tpl['place']
    hull = dict(tpl['ship'], zone=place.get('zone'), sector=place['sector'], **late_place(place, int(k) - 1),
                yaw=int(round(place['yaw'])), seed=session_start.HULL_SEED + int(k), pilot=False)
    session_start._check_hull(hull, int(k))
    return hull


class ContinueError(SystemExit):
    """A milestone save that cannot be continued as asked (the text says why)."""


def tools_refs():
    sys.path.insert(0, str(DEV))
    import native_gate_player_refs
    return native_gate_player_refs


def tools_lines():
    sys.path.insert(0, str(DEV))
    import native_gate_save_lines
    return native_gate_save_lines


def tools_fast_pack():
    if str(DEV) not in sys.path:
        sys.path.insert(0, str(DEV))
    import resync_fast_pack
    return resync_fast_pack


def tools():
    sys.path.insert(0, str(DEV))
    sys.path.insert(0, str(ROOT / 'tools'))
    import build_play_overlay
    import native_gate_milestones as milestones
    import native_gate_scenarios as scenarios
    import native_gate_session_start as session_start
    return build_play_overlay, milestones, scenarios, session_start


@dataclass
class ContinueOptions:
    milestone: Path              # the save (RUN/saves/milestones/<name>.xml.gz, player/..., c<K>-t<T>...; its <name>.json beside it)
    gate_dll: Path
    out: Path                    # new folder: session-save.xml.gz, session.json, overlay
    overlay: Path | None = None  # the first session's play overlay (default: the recipe the sidecar holds)
    minutes: float | None = None
    sets: list = field(default_factory=list)
    save_every: float | None = None
    keep_player: str | None = None   # the saved ID of X4's own player when neither the sidecar nor a name tells
    session: Path | None = None      # a save without a sidecar: the session.json of the session that saved it
    keep_flight: bool = False        # keep the ships' saved flight (travel, speed, autopilot); default: every one at rest
    gamedata: Path | None = None     # this PC's unpacked game data for the story copies (default: game_data_root)
    game: Path | None = None         # this PC's X4 folder as the start found it (the lobby's, the helper's): its game data
    players: int | None = None       # more players than the save has: slots N+1..players join as new players (late_slots)
    new_start: str | dict | None = None   # the new players' start, or {slot: start} (default: the game's own start)
    open: tuple = ()                 # new players' slots joined while the game runs (hot join; the others load together)
    catalog: object = None           # the stock starts for the new players (default: start_catalog, this PC's game data)
    slot_cards: dict = field(default_factory=dict)   # {slot: card dict or file path} custom starts applied on continue
    slot_starts: dict = field(default_factory=dict)  # {slot: gamestart id} stock start picks applied on continue
    card_rules: dict = field(default_factory=lambda: {'cards': True, 'creative': True, 'budget': None,
                                                      'relations': True, 'relation_points': None})
    add_dlcs: tuple = ()             # DLCs the save lacks, taken in by player 1's X4 alone (game.ADD_FILE); every other place is open


def sha256(path):
    h = hashlib.sha256()
    with open(path, 'rb') as f:
        for block in iter(lambda: f.read(1 << 20), b''):
            h.update(block)
    return h.hexdigest()


def sidecar_of(save):
    """The sidecar beside a milestone save: <name>.json for <name>.xml.gz (or .xml)."""
    save = Path(save)
    name = save.name[:-len('.xml.gz')] if save.name.endswith('.xml.gz') else save.name[:-len('.xml')] if save.name.endswith('.xml') else None
    if not name:
        raise ContinueError(f'{save}: not a milestone save (<story>-M<n>-slot<k>.xml.gz)')
    return save.with_name(name + '.json')


TICK = re.compile(r'-t(\d{1,10})$')


def stand_in_sidecar(save, session):
    """The sidecar of a save that has none (a periodic save of a build before 25 Nov): its name, hash and tick from the
    file, the session from its session.json; no slot rows (continue_session then reads the saved player objects)."""
    try:
        data = json.loads(Path(session).read_text(encoding='utf-8'))
    except (OSError, ValueError) as error:
        raise ContinueError(f'{session}: not a session.json ({error})') from None
    if data.get('format') != 'X4LAN_SESSION_1':
        raise ContinueError(f'{session}: not a session.json (format {data.get("format")!r})')
    name = sidecar_of(save).stem
    tick = TICK.search(name)
    return {'format': 'X4LAN_MILESTONE_SAVE_1', 'kind': 'periodic', 'name': name, 'story': None, 'milestone': None, 'slot': None,
            'title': None, 'tick': int(tick.group(1)) if tick else 0, 'file': Path(save).name, 'sha256': sha256(save), 'slots': {},
            'session': data, 'recipe': None, 'spec': None, 'stand_in': True}


def read_sidecar(save, session=None):
    _, milestones, _, _ = tools()
    path = sidecar_of(save)
    try:
        data = json.loads(path.read_text(encoding='utf-8'))
    except OSError:
        if session:
            return stand_in_sidecar(save, session)
        raise ContinueError(f'{path}: no sidecar beside the save (x4ls play writes it; for a save of an older build give '
                            '--session with its session.json and --overlay with its play overlay)') from None
    except ValueError as error:
        raise ContinueError(f'{path}: not JSON ({error})') from None
    if data.get('format') != milestones.SIDECAR_FORMAT or not milestones.SAVE_NAME.fullmatch(str(data.get('name'))):
        raise ContinueError(f'{path}: not a save sidecar')
    if not isinstance(data.get('session'), dict):
        raise ContinueError(f'{path}: names no session (a play overlay without session.json saved it)')
    data['session'] = saves.from_older(data['session'], data.get('forms'))
    return data


def _attrs(line):
    return {k.decode(): v.decode('utf-8', 'replace') for k, v in ATTR.findall(line)}


def _saved(text):
    m = SAVED.fullmatch(text or '')
    return f'{int(m.group(1), 16):016x}' if m else None


def player_state(lines):
    """A saved player component's own inventory, blueprints and research (its direct children; not those of the
    components below it), what scripts keep on it, and whether it flew in travel mode (X4 writes that into every player's
    own line)."""
    element = ET.fromstring(b''.join(lines))
    inventory, blueprints, research = [], [], []
    for child in element:
        if child.tag == 'inventory':
            for ware in child.iter('ware'):
                name, amount = ware.get('ware'), ware.get('amount', '1')
                if name and amount.isdigit() and int(amount) > 0:
                    inventory.append({'ware': name, 'amount': int(amount)})
        elif child.tag == 'blueprints':
            blueprints += [b.get('ware') for b in child.iter('blueprint') if b.get('ware')]
        elif child.tag == 'research':
            research += [r.get('ware') for r in child.iter('research') if r.get('ware')]
    merged = {}
    for item in inventory:
        merged[item['ware']] = merged.get(item['ware'], 0) + item['amount']
    return {'inventory': [{'ware': w, 'amount': n} for w, n in sorted(merged.items())],
            'blueprints': sorted(set(blueprints)), 'research': sorted(set(research)), 'memory': tools_refs().memory_of(element),
            **({'travel': True} if element.get('activity') == 'travel' else {})}


def _ending(line):
    return b'\r\n' if line.endswith(b'\r\n') else b'\n'


def _indent(line):
    return line[:len(line) - len(line.lstrip())]


def gz_lines(path):
    """A gzipped save's lines at C speed: GzipFile's own readline is Python per line (25 M calls, about half of a continue's
    time; profiled 7 Dec on a 30 MB save)."""
    import io
    return io.BufferedReader(gzip.GzipFile(path, 'rb'), 1 << 20)


# resync-time-6 (18 Dec) + v0.29.0: the copy's deflate runs on several cores by default (savepack supports both
# single-stream and _ParallelGzip 4 MiB piece-synced single-member gzip byte-for-byte, so the upload stays packed while
# saving ~1 s of deflate time). X4MP_GZ_THREADS=1 (or 0): single-threaded deflate as before.
GZ_THREADS_SWITCH = 'X4MP_GZ_THREADS'
GZ_PIECE = 4 << 20
# Opt-in parallel deterministic single-member RFC-1952 deflate packing (_ParallelGzip), overlapped with copy /
# copy-beside-scan. Single-member is required by X4's CheckGzipHeader() (multi-member ISIZE fails save load).
FAST_RESYNC_PACK_SWITCH = 'X4LS_FAST_RESYNC_PACK'


def fast_resync_pack_on(environ=None):
    """Whether X4LS_FAST_RESYNC_PACK is enabled (default OFF to keep explicit worker-count override opt-in)."""
    environ = os.environ if environ is None else environ
    return str(environ.get(FAST_RESYNC_PACK_SWITCH, '')).strip().lower() in ('1', 'true', 'yes', 'on')


def gz_threads(environ=None):
    """The threads that deflate a continued save: X4MP_GZ_THREADS (a number; 'auto' or unset: up to 4, one core left over)."""
    environ = os.environ if environ is None else environ
    value = str(environ.get(GZ_THREADS_SWITCH, '')).strip()
    if value.isdigit():
        return max(1, min(16, int(value)))
    return max(1, min(4, (os.cpu_count() or 1) - 1)) if value in ('', 'auto') else 1


class _FastResyncPackWriter:
    """File-like context manager backed by resync_fast_pack.OverlappedPreparePacker.

    Writes deterministic RFC-1952 concatenated gzip members across worker threads (MTIME=0, OS=0xff)
    so output bytes are identical across worker counts and decompress identically to gzip.GzipFile.
    """

    def __init__(self, path, level=1, workers=None, block_size=None):
        rfp = tools_fast_pack()
        self._file = open(path, 'wb')
        self._packer = rfp.OverlappedPreparePacker(
            self._file,
            workers=workers,
            level=level,
            block_size=block_size or rfp.DEFAULT_BLOCK_SIZE,
        )
        self._raw_bytes = 0
        self._closed = False
        self.result = None

    def write(self, data):
        n = self._packer.write(data)
        self._raw_bytes += n
        return n

    def flush(self):
        self._file.flush()

    def tell(self):
        return self._raw_bytes

    def close(self):
        if self._closed:
            return
        self._closed = True
        try:
            self.result = self._packer.finish()
        finally:
            self._file.close()

    def __enter__(self):
        return self

    def __exit__(self, exc_type, exc, tb):
        if exc_type is None:
            self.close()
        elif not self._closed:
            self._closed = True
            try:
                self._packer._close_pool()
            finally:
                self._file.close()
        return False


import io as _io


class _HashingFile:
    """Thin binary-file wrapper that computes SHA-256 and compressed byte length on the fly as bytes are written."""

    def __init__(self, path):
        self._file = open(path, 'wb')
        self._hash = hashlib.sha256()
        self.written = 0

    def write(self, data):
        n = self._file.write(data)
        self._hash.update(data)
        self.written += len(data)
        return n

    def flush(self):
        self._file.flush()

    def close(self):
        self._file.close()

    def hexdigest(self):
        return self._hash.hexdigest()


class _ParallelGzip(_io.RawIOBase):
    """A raw writer of ONE gzip member whose deflate runs in pieces on threads (zlib frees the GIL), as pigz does: each
    piece a raw deflate primed with the 32 KB before it (so a reference may reach back across pieces as in one stream),
    ended by a sync flush (the last by the stream's end); the CRC-32 and length over the whole text in the trailer. Any
    gzip reader reads it as one member; savepack packs and unpacks it byte-for-byte identically."""

    def __init__(self, path, level, threads, piece=None):
        import concurrent.futures
        import zlib
        super().__init__()
        self.zlib, self.level, self.piece = zlib, level, piece or GZ_PIECE
        self.file = _HashingFile(path)
        self.file.write(b'\x1f\x8b\x08\x00\x00\x00\x00\x00' + (b'\x04' if level == 1 else b'\x00') + b'\xff')
        self.pool = concurrent.futures.ThreadPoolExecutor(threads)
        self.waiting, self.most = [], threads * 2
        self.buf, self.prior, self.crc, self.size, self.ended = bytearray(), b'', 0, 0, False

    def _deflate(self, data, prior, last):
        z = self.zlib
        c = z.compressobj(self.level, z.DEFLATED, -15, z.DEF_MEM_LEVEL, z.Z_DEFAULT_STRATEGY, *((prior,) if prior else ()))
        return c.compress(data) + c.flush(z.Z_FINISH if last else z.Z_SYNC_FLUSH)

    def _send(self, data, last):
        self.waiting.append(self.pool.submit(self._deflate, data, self.prior, last))
        self.prior = data[-32768:]
        self.crc = self.zlib.crc32(data, self.crc)
        self.size += len(data)
        while len(self.waiting) > (0 if last else self.most):
            self.file.write(self.waiting.pop(0).result())

    def writable(self):
        return True

    def write(self, data):
        self.buf += data
        while len(self.buf) >= self.piece:
            piece = bytes(self.buf[:self.piece])
            del self.buf[:self.piece]
            self._send(piece, False)
        return len(data)

    def close(self):
        if self.ended:
            return
        self.ended = True
        try:
            self._send(bytes(self.buf), True)
            self.file.write((self.crc & 0xffffffff).to_bytes(4, 'little') + (self.size & 0xffffffff).to_bytes(4, 'little'))
        finally:
            self.pool.shutdown(wait=True, cancel_futures=True)
            self.file.close()
            super().close()

    def out_digest(self):
        return self.file.hexdigest(), self.file.written


def gz_writer(path, level=1, threads=None, *, fast_pack=None, block_size=None):
    """The copy, written through one buffer (GzipFile.write is Python per call) at a fast level: a continued session's own file
    (rf1, 7 Dec: level 5 and a write per line were a quarter of the copy's time). X4 loads any level. threads: gz_threads()
    when None; more than one: _ParallelGzip (resync-time-6: ~2.5 s of a 330 MB text on one core). When opt-in
    X4LS_FAST_RESYNC_PACK=1 (or fast_pack=True) is set, streams a deterministic single-member parallel RFC-1952 gzip
    (_ParallelGzip) so X4's CheckGzipHeader() validates the full uncompressed ISIZE while scaling across cores."""
    import io
    use_fast = fast_resync_pack_on() if fast_pack is None else bool(fast_pack)
    if use_fast:
        if threads is not None:
            workers = max(1, int(threads))
        else:
            env_threads = gz_threads()
            workers = env_threads if str(os.environ.get(GZ_THREADS_SWITCH, '')).strip() else max(1, min(os.cpu_count() or 1, 8))
        raw = _ParallelGzip(path, level, workers, piece=block_size or GZ_PIECE)
        bw = io.BufferedWriter(raw, 1 << 20)
        bw.out_digest = raw.out_digest
        return bw
    threads = gz_threads() if threads is None else threads
    if threads > 1:
        raw = _ParallelGzip(path, level, threads)
        bw = io.BufferedWriter(raw, 1 << 20)
        bw.out_digest = raw.out_digest
        return bw

    class Writer(io.BufferedWriter):
        def __init__(self, gz, backing):
            super().__init__(gz, 1 << 20)
            self.gz = gz
            self._backing = backing

        def close(self):
            try:
                super().close()
            finally:
                try:
                    self.gz.close()
                finally:
                    self._backing.close()

        def out_digest(self):
            return self._backing.hexdigest(), self._backing.written
    backing = _HashingFile(path)
    return Writer(gzip.GzipFile(filename=os.path.basename(str(path)), mode='wb', compresslevel=level, fileobj=backing), backing)


class _Sink:
    """The copy's writer while ships rest: a <connections> left empty by a travel effect object taken out goes too (X4
    writes none empty)."""

    def __init__(self, target):
        self.target, self.held = target, None

    def write(self, line):
        if self.held is not None:
            held, self.held = self.held, None
            if line.strip() == b'</connections>':
                return
            self.target.write(held)
        if line.strip() == b'<connections>':
            self.held = line
        else:
            self.target.write(line)

    def close(self):
        if self.held is not None:
            self.target.write(self.held)
            self.held = None


RUNS_SWITCH = 'X4MP_COPY_RUNS'   # one_player's copy by spans (_Source.span); ON by default since its live OFF / ON pair; '0': off
EMPTY_CONNECTIONS = re.compile(rb'^[^\S\n]*<connections>\s*\n[^\S\n]*</connections>', re.M)
RUN_BLOCK = 16 << 20


def runs_on():
    return os.environ.get(RUNS_SWITCH, '').strip() != '0'   # unset (or empty) = on


# The owner's order (19 Dec): the copy took 72 s of his busy save's prepare (11.4 M lines, about a million components, a
# Python step for each). On: the copy's fast form (onecopy.py): the line loop sees the players' ships and the few other
# places it changes, everything else goes through in blocks. '0': off.
FAST_SWITCH = 'X4MP_COPY_NATIVE'


def fast_on(environ=None):
    environ = os.environ if environ is None else environ
    return str(environ.get(FAST_SWITCH, '')).strip() != '0' and runs_on()   # unset (or empty) = on; it copies by runs


def stage_row(scan_s, copy_s, spans, runs, tally):
    """The continue's two long stages in one row (resync-time-1, 17 Dec: they were 38 of a resync's 45 s prepare, and an
    OFF / ON run of X4MP_SCAN_SPANS / X4MP_COPY_RUNS must show each switch accepted): the reference scan's and the
    one-player copy's seconds, each switch as this process read it, and the lines the copy wrote in runs (> 0: it acted)."""
    lines, spanned = int(tally.get('lines') or 0), int(tally.get('run_lines') or 0)
    return (f"continue: stages: reference scan {scan_s:.1f} s (X4MP_SCAN_SPANS {'on' if spans else 'off'}), one-player copy "
            f"{copy_s:.1f} s (X4MP_COPY_RUNS {'on' if runs else 'off'}: {spanned} of {lines} lines copied in runs"
            + (f"; X4MP_COPY_FLIES {'on' if flies() else 'off'}: {tally['on']} ship(s) keep their place" if 'on' in tally else '')
            + (f"; X4MP_COPY_NATIVE {tally['fast']}" if tally.get('fast') else '') + ')')


# resync-time-5 (18 Dec, the prepare cut): the reference scan and the one-player copy were one after the other, each one
# core for ~8-10 s over the same save (rt1, second PC: 10.2 + 10.6 s of a 29.8 s prepare; cProfile on the kept rt1 save:
# the scan's own loop and numbered_lines, the copy's span(); gunzip alone 0.5 s, the copy's level-1 deflate 1.3 s). The copy
# needs the scan only for X4's own player object and for the edits it asks of the copy (each a source line written anew:
# the session's refs block inserted before the list pool's end and after the MD's vars line in every kept save so far). So
# a second Python process copies at once with the sidecar's player and no edits, uncompressed, noting where each source
# line went (marks: runs and single lines); after the scan the edits are written into that copy at their lines (rewrite of
# the line as the copy wrote it, as one_player does) and it is deflated at the copy's own level. Taken when the scan names
# the same player and every edited line was written as it is; otherwise the copy runs after the scan as before (an edit
# on a line the copy leaves out stays the old path's refusal). '0': the copy after the scan.
BESIDE_SWITCH = 'X4MP_COPY_BESIDE_SCAN'


def beside_on(environ=None):
    environ = os.environ if environ is None else environ
    return str(environ.get(BESIDE_SWITCH, '')).strip() != '0'   # unset (or empty) = on


def _player_id(saved):
    return None if not saved else f'{int(saved, 16):016x}'


class Marks:
    """Where one_player wrote each source line (marks=): add(first line number, offset in the copy or -1, lines)."""

    def __init__(self):
        from array import array
        self.first, self.offset, self.count = array('q'), array('q'), array('q')

    def add(self, first, offset, count):
        self.first.append(first)
        self.offset.append(offset)
        self.count.append(count)

    def place(self, number, data):
        """(start, end) of source line `number` in the copy `data`, or None (left out, held, or not written as it is)."""
        import bisect
        i = bisect.bisect_right(self.first, number) - 1
        if i < 0 or number >= self.first[i] + self.count[i] or self.offset[i] < 0:
            return None
        start = self.offset[i]
        for _ in range(number - self.first[i]):   # within a run: its lines one by one
            start = data.find(b'\n', start) + 1
            if start <= 0:
                return None
        end = data.find(b'\n', start)
        return start, len(data) if end < 0 else end + 1


def _plain_writer(path):
    return open(path, 'wb', buffering=1 << 20)


class BesideCopy:
    """one_player(save, plain copy, keep, rest, report, None, tally, marks) in a child process, started before the
    reference scan. take(keep, edits, report, tally): (kept, removed) with the continued save written to `out` (the edits
    in, deflated) and report / tally filled when the scan agrees; else None (the child ended, nothing written: the caller
    copies as before). why: the reason of a None (for the log).
    The fast copy (fast_on()) writes the continued save itself, no plain copy and no marks: it goes on to the save's first
    pool (three quarters of a busy save; every edit's line is after it) and waits there for the edits on its stdin."""

    def __init__(self, save, out, keep, rest, popen=subprocess.Popen, pilots=()):
        import pickle
        self.keep, self.out, self.why, self.fast = keep, Path(out), '', fast_on()
        self.box = self.out.parent / (self.out.name + '.beside')
        self.box.mkdir(parents=True, exist_ok=True)
        (self.box / 'args.pickle').write_bytes(pickle.dumps((str(save), str(out), keep, rest, tuple(pilots)), protocol=4))
        src = str(Path(__file__).resolve().parents[2])
        code = 'import sys; sys.path.insert(0, sys.argv[1]); from lockstep.launcher import milestone; milestone.beside_child(sys.argv[2])'
        with open(self.box / 'stderr.txt', 'wb') as err:
            self.proc = popen([sys.executable, '-I', '-c', code, src, str(self.box)],
                              stdin=subprocess.PIPE if self.fast else subprocess.DEVNULL,
                              stdout=subprocess.DEVNULL, stderr=err, creationflags=getattr(subprocess, 'CREATE_NO_WINDOW', 0))

    def end(self):
        if self.proc.poll() is None:
            self.proc.kill()
        self.proc.wait()
        if self.fast:
            with contextlib.suppress(OSError):
                self.proc.stdin.close()
        import shutil
        shutil.rmtree(self.box, ignore_errors=True)

    def take(self, keep, edits, report, tally):
        import pickle
        try:
            if _player_id(keep) != _player_id(self.keep):
                self.why = "the scan names another X4's own player"
            elif self.fast and not self._send(edits) or self.proc.wait() != 0:
                self.proc.wait()
                tail = (self.box / 'stderr.txt').read_bytes()[-300:].decode('utf-8', 'replace').strip().splitlines()
                self.why = f'its process ended with {self.proc.returncode}' + (f' ({tail[-1]})' if tail else '')
            else:
                kept, removed, rep, tal, marks = pickle.loads((self.box / 'result.pickle').read_bytes())
                if self.fast:
                    os.replace(self.box / self.out.name, self.out)
                if self.fast or self.write(marks, edits, removed):
                    report.update(rep)
                    tally.update(tal)
                    return kept, removed
        except (OSError, ValueError, EOFError, pickle.UnpicklingError) as error:
            self.why = f'its result is unreadable ({error})'
        finally:
            self.end()
        self.out.unlink(missing_ok=True)
        return None

    def _send(self, edits):
        """The scan's edits to the fast copy; False when its process has ended (its exit code and stderr say why)."""
        import pickle
        try:
            self.proc.stdin.write(pickle.dumps(dict(edits), protocol=4))
            self.proc.stdin.close()
            return True
        except OSError:
            return False

    def write(self, marks, edits, removed=None):
        """The continued save: the child's copy with every edit at its line, deflated as gz_writer does. False (why
        said) when an edited line is not in the copy as it is."""
        import mmap
        rewrite = tools_refs().rewrite if edits else None
        with open(self.box / 'plain', 'rb') as f, mmap.mmap(f.fileno(), 0, access=mmap.ACCESS_READ) if \
                os.fstat(f.fileno()).st_size else contextlib_null() as data:
            pieces, at = [], 0
            for number in sorted(edits):
                place = marks.place(number, data) if data is not None else None
                if place is None or place[0] < at:
                    self.why = f'line {number} of an edit is not in the copy as it is'
                    return False
                pieces.append((at, place[0], rewrite(bytes(data[place[0]:place[1]]), edits[number], removed)))
                at = place[1]
            view = memoryview(data) if data is not None else memoryview(b'')
            try:
                with gz_writer(self.out) as target:
                    for start, end, line in pieces + [(at, len(view), b'')]:
                        for piece in range(start, end, RUN_BLOCK):
                            target.write(view[piece:min(end, piece + RUN_BLOCK)])
                        target.write(line)
            finally:
                view.release()
        return True


class contextlib_null:   # an empty copy: no mapping (mmap refuses a file of 0 bytes)
    def __enter__(self):
        return None

    def __exit__(self, *exc):
        return False


def beside_child(box):
    """The child of BesideCopy: one_player as the old path calls it without edits, uncompressed, with its marks;
    result.pickle = (kept, removed, report, tally, marks)."""
    import pickle
    box = Path(box)
    save, out, keep, rest, pilots = pickle.loads((box / 'args.pickle').read_bytes())
    report, tally, marks = {}, {}, Marks()
    if fast_on():
        kept, removed = one_player(Path(save), box / Path(out).name, keep, rest, report, lambda: pickle.load(sys.stdin.buffer), tally,
                                   pilots=pilots)
        tally['fast'] += ', beside the scan'
        marks = None
    else:
        kept, removed = one_player(Path(save), box / 'plain', keep, rest, report, None, tally, writer=_plain_writer, marks=marks, pilots=pilots)
    (box / 'result.pickle.t').write_bytes(pickle.dumps((kept, removed, report, tally, marks), protocol=4))
    os.replace(box / 'result.pickle.t', box / 'result.pickle')


class _Source:
    """A save's text (a binary file) line by line (line(): with its line end; None at the end) or as spans of whole lines
    (span()), read in blocks of RUN_BLOCK."""

    def __init__(self, raw, block=None):
        self.raw, self.block = raw, block or RUN_BLOCK
        self.buf, self.pos, self.end, self.eof = b'', 0, 0, False   # end: past the last whole line read so far
        self.offset = 0   # of buf in the text

    def _more(self):
        while self.pos >= self.end:
            if self.eof:
                return False
            data = self.raw.read(self.block)
            rest = self.buf[self.pos:]
            self.offset += self.pos
            if not data:   # the file's last piece without a line end is a line
                self.eof = True
                self.buf, self.pos, self.end = rest, 0, len(rest)
            else:
                self.buf, self.pos = rest + data, 0
                self.end = self.buf.rfind(b'\n') + 1
        return True

    def whole(self):
        """Past the last line with its line end read so far: a run never takes the file's last line without one (line()
        does, as a line)."""
        return self.buf.rfind(b'\n', self.pos, self.end) + 1 or self.pos if self.eof else self.end

    def line(self):
        if not self._more():
            return None
        nl = self.buf.find(b'\n', self.pos, self.end)
        stop = self.end if nl < 0 else nl + 1
        line, self.pos = self.buf[self.pos:stop], stop
        return line

    def span(self, stack, resting, keep, lines_left=None, base=None):
        """(text, lines): the whole lines from here that one_player's copy only copies, the component lines inside taken as its
        line loop takes them while nothing is open (each '<component' pushed on stack, each '</component>' popped). It
        ends before the next line the line loop must see: one of SPAN_STARTS but a component (REST_SPAN_STARTS while a ship at
        rest is on the stack), another player object than keep, an engine (its travel lines), a '<script id=' anywhere in a
        line, an empty <connections> pair; never after a <connections> line; at most lines_left lines; base: not past the
        line that closes the stack down to this height."""
        if (lines_left is not None and lines_left <= 0) or not self._more():
            return b'', 0
        buf, pos, end = self.buf, self.pos, self.whole()
        in_rest = sum(1 for _, sid in stack if sid in resting) if resting else 0
        at, lines, stop = pos, 0, None
        while stop is None:
            # the expressions start with the line end before a line (a literal: C speed); a line at the buffer's start
            # has none, so the first one is tried there on its own
            starts = REST_SPAN_STARTS if in_rest else SPAN_STARTS
            m = starts.match(b'\n' + buf[at:buf.find(b'\n', at, end) + 1 or end]) if at == 0 else None
            if m is not None:
                p = 0
            else:
                m = starts.search(buf, at - 1 if at else 0, end)
                p = m.start() + 1 if m else end
            cut = buf.find(b'<script id=', at, p)
            if cut < 0 and not in_rest and buf.find(b'</connections>', at, p) >= 0:
                e = EMPTY_CONNECTIONS.search(buf, at, p)
                cut = e.start() if e else -1
            if cut >= 0:
                p, m = buf.rfind(b'\n', at, cut) + 1 or at, None
                stop = p
            more = buf.count(b'\n', at, p)
            if lines_left is not None and lines + more > lines_left:
                stop = at
                for _ in range(lines_left - lines):
                    stop = buf.find(b'\n', stop) + 1
                lines = lines_left
                break
            lines += more
            if m is None or m.group(1) is None:   # the end of what is read, or a line the line loop looks at
                stop = p
                break
            nl = buf.find(b'\n', p, end)
            q = end if nl < 0 else nl + 1
            if lines_left is not None and lines + 1 > lines_left:
                stop = p
                break
            line = buf[p:q]
            text = line.strip()
            if m.group(1):   # '</component'
                if text.startswith(b'</component>') and stack:
                    if stack.pop()[1] in resting:
                        in_rest -= 1
                    if base is not None and len(stack) <= base:
                        stop = q
            else:
                c = COMPONENT.match(line)
                if c:
                    kind = ident = None   # _attrs(...).get('class') / .get('id'): the last of each, decoded alone
                    for k, v in ATTR.findall(c.group(1)):
                        if k == b'class':
                            kind = v
                        elif k == b'id':
                            ident = v
                    kind = None if kind is None else kind.decode('utf-8', 'replace')
                    if kind == 'engine' or (kind == 'player' and _saved(None if ident is None else ident.decode('utf-8', 'replace')) != keep):
                        stop = p
                        break
                    if not text.endswith(b'/>'):
                        sid = _saved(None if ident is None else ident.decode('utf-8', 'replace'))
                        stack.append((kind, sid))
                        if sid in resting:
                            in_rest += 1
            lines += 1
            at = q
        if stop > pos:   # never after a <connections> line (_Sink: the line loop holds it for an empty pair)
            last = buf.rfind(b'\n', pos, stop - 1) + 1 or pos
            if buf[last:stop].strip() == b'<connections>':
                stop, lines = last, lines - 1
        if stop <= pos:
            return b'', 0
        self.pos = stop
        return buf[pos:stop], lines


# The line starts one_player's copy looks at while nothing is open (a superset: a line that matches goes through the line
# loop, which copies it unchanged when no branch takes it; _Source.span takes the component lines itself): components,
# movements, scripts (figures_off: '<script id=' in the line, checked over the whole span as well), an engine's travel,
# boosts, sounds, autopilots, a mining area's waiting answer and the areas (areaevent.py). Inside a ship at rest the
# connections as well (its travel effect objects; _Sink's <connections> held). Each starts with the line end before the
# line: a literal, so the search runs at C speed.
SPAN_STARTS = re.compile(rb'\n[^\S\n]*<(?:(/?)component\b|movement\b|script id=|travel\b|boost |sound |autopilot '
                         rb'|event event="resourcearearespawnjobfinished"|area id=")')
REST_SPAN_STARTS = re.compile(rb'\n[^\S\n]*<(?:(/?)component\b|movement\b|script id=|travel\b|boost |sound |autopilot '
                              rb'|/?connections?\b)')


# '0': every ship but X4's own player's loses its movement in the copy, as until 25 Dec.
FLIES_SWITCH = 'X4MP_COPY_FLIES'


def flies():
    return os.environ.get(FLIES_SWITCH, '').strip() != '0'


# '0': the two halves of a player's place go into the copy as they were saved, as until 0.29.6.
PLACE_SWITCH = 'X4MP_COPY_PLACE'
PLACES = {(b'offset',): 'own', (b'position', b'read', b'offset'): 'read', (b'position', b'write', b'offset'): 'write'}
SPACE_ATTR, REF_ATTR = (re.compile(rb'\b' + name + rb'="([^"]*)"') for name in (b'space', b'refobject'))


def places_on():
    return os.environ.get(PLACE_SWITCH, '').strip() != '0'


# What X4 writes into the movement of its own player's ship only while the autopilot flies it: the ship the autopilot has,
# and the flight model it steers by. X4 takes the autopilot for on from the first line alone (0xd83de0, READING). Until 30 Dec
# the copy left both beside the emptied path and target: the ship stood where it was with its throttle open, on an autopilot
# with nowhere to go, for all 882 steps behind a Resync (a battleship of a test game). Without them it is written as a ship
# flown by hand, as every other player's is (flies_on): it goes on by its throttle.
AUTOPILOT_LINES = (b'<autopilot ', b'<flightcontrolmodel type="spline"')
# '0': they stay, as until 0.29.7.
AUTOPILOT_SWITCH = 'X4MP_COPY_AUTOPILOT'


def autopilot_off():
    return os.environ.get(AUTOPILOT_SWITCH, '').strip() != '0'


def one_place(lines, zone):
    """The movement of a player's ship that is put at rest, with one place in it instead of two (its lines, or None: as saved).
    X4 saves the place of a ship that is flown twice, this step's and the step's before; which of <read> and <write> is the
    newer one hangs on the moment of the save. Behind the load X4's own player's ship starts from <read>, every other
    player's (flies_on) from <write>; with its speed emptied, the one that finds the older half there stands one step's way
    behind its last place (30 Dec: 10.9 m of a guest at 327 m/s; 197 m of player 1 in travel mode). The movement's own
    <offset> is the newer place: the older half gets it too. Only in free flight in its zone (zone: its saved ID; the place
    on a highway is the way done), with the movement and both halves relative to the same thing or to none, and only where
    exactly one half has the movement's own place."""
    path, begun, found, heads = [], 0, {}, {}
    for at, line in enumerate(lines):
        text = line.strip()
        if text.startswith(b'</'):
            if not path or text != b'</' + path[-1] + b'>':
                return None   # not X4's form
            half = PLACES.get(tuple(path[1:]))
            if half:
                if half in found:
                    return None
                found[half] = (begun, at + 1)
            path.pop()
            continue
        m = re.match(rb'<([\w.-]+)', text)
        if not m:
            return None
        if m.group(1) in (b'movement', b'read', b'write'):
            heads[m.group(1)] = [(attr.search(text) or [None, b''])[1] for attr in (SPACE_ATTR, REF_ATTR)]
        if not text.endswith(b'/>'):
            path.append(m.group(1))
            if m.group(1) == b'offset':
                begun = at
    if path or len(found) != 3 or not zone or {_saved(heads[half][0].decode()) for half in (b'read', b'write')} != {zone} \
            or len({heads[part][1] for part in (b'movement', b'read', b'write')}) != 1:
        return None
    own, read, write = ([line.strip() for line in lines[slice(*found[half])]] for half in ('own', 'read', 'write'))
    if (own == read) == (own == write) or len(read) != len(write):
        return None
    new, old = (found['read'], found['write']) if own == read else (found['write'], found['read'])
    return [*lines[:old[0]], *lines[slice(*new)], *lines[old[1]:]]


def flies_on(lines, rest=False):
    """A player's movement (its lines, <movement ... class="player"> to </movement>) as that of a ship X4 steers itself: the
    agent's place and speed (<position>, written alike for both) and nothing of the player's own (the autopilot's path, the
    object it is relative to). rest: without its speed. () when it has no such place: the ship stands where its <offset> says."""
    place, open_, taking, blank = [], [], False, None
    for line in lines[1:-1]:
        text = line.strip()
        if text.startswith(b'</'):
            tag, closed = text[2:-1].strip(), True
            if not open_ or open_.pop() != tag:
                return ()   # not X4's form
        else:
            tag, closed = re.match(rb'<?([\w.-]*)', text).group(1), False
            if not open_ and text == b'<position>' and not place:
                taking = True
        if taking:
            if blank is None and rest and not closed and tag in REST_ELEMENTS and not text.endswith(b'/>'):
                blank = len(open_)
                place.append(_indent(line) + b'<' + tag + b'/>' + _ending(line))
            elif blank is None:
                place.append(line)
            elif closed and len(open_) == blank:
                blank = None
        if not closed and not text.endswith(b'/>'):
            open_.append(tag)
        if not open_:
            taking = False
    if open_ or not place:
        return ()
    first, inner, end = _indent(lines[0]), _indent(place[0]), _ending(lines[0])
    return [first + b'<movement class="navigation">' + end, *place, inner + b'<flightcontrolmodel type="linear"/>' + end,
            inner + b'<transition/>' + end, lines[-1]]


def one_player(save, out, keep=None, rest=None, report=None, edits=None, tally=None, writer=None, marks=None, pilots=()):
    """Copies a session's save with X4's own player only; returns (kept saved ID, {removed saved ID: state}). keep: the
    saved ID of X4's own player; else the one player object with a name (the game start names X4's own player, the gate's
    have none). X4 writes one element per line, so a component is its line through the matching </component>; each
    removed player's ancestor ship is noted ('ship', its saved ID) with its own state (player_state), and for one out in its
    spacesuit the ship the suit left ('home': its lastcontrolled; SUIT). X4's own player's ship keeps its player movement,
    every other one flies on as a ship X4 steers itself (flies_on), and a suit loses it (PLAYER_MOVEMENT); our MD scripts in
    FRESH_SCRIPTS lose their state; the walking players' figures end (figures_off).
    rest: None keeps the saved flight; else saved ship IDs (the slots' rows) that start at rest with the ship every player
    object sits in and every suit's home (REST_ELEMENTS ...). report (a dict) gets the counts of what was stopped. edits:
    {source line number: edit} of the player references' repoint (tools/dev/native_gate_player_refs.py plan; lines of the
    pools, the MD and its values, which the copy writes as they are otherwise): every one must be written. tally (a dict):
    gets the copy's line counts, {'lines': every line, 'run_lines': those copied in runs (RUNS_SWITCH; 0 when off)}, and
    'areas': the mining areas whose waiting answer X4 could not load, written as areas that fill up again (areaevent.py).
    edits may be a function that gives them (it may wait): asked at the save's first pool, which every edit's line is after
    (the fast form; else before the copy). pilots: (player object, its row's ship) of the slots that sat at their own helm: the
    ship around X4's own player is one of theirs when it is a guest there, and flies on as every other one. The row's ship
    counts for a player object that is not in the save (helms)."""
    late, edits = (edits, {}) if callable(edits) else (None, dict(edits or {}))
    refs = tools_refs() if edits else None
    found, stack, ships, vessels, homes = [], [], {}, {}, {}
    plan, took = None, 'off'
    if fast_on() and marks is None:
        from . import onecopy
        try:
            plan, took = onecopy.Plan(save, sys.modules[__name__], rest is not None, rest_ids=rest), 'on'
            found, ships, vessels, homes = plan.found, plan.ships, plan.vessels, plan.homes
        except onecopy.PlanError as error:
            took = f'not taken ({error})'
    if late is not None and (plan is None or plan.pools is None):
        edits, late = dict(late() or {}), None
        refs = tools_refs() if edits else None
    # The first pass needs the component lines only: at C speed (native_gate_save_lines; 11 Dec: a Python loop over all
    # 9.8 M lines of the owner's 54 MB save before), each one as the copy's loop below reads it (COMPONENT, '/>' at the
    # line's end, a '</component>' line).
    for closing, raw, empty in tools_lines().component_lines(save) if plan is None else ():
        if closing:
            if stack:
                stack.pop()
            continue
        a = _attrs(raw)
        if a.get('class') == 'player':
            found.append((_saved(a.get('id')), 'name' in a))
            ships[found[-1][0]] = next((sid for c, sid in reversed(stack) if (c or '').startswith('ship_')), None)
            vessels[found[-1][0]] = next(((c, sid) for c, sid in reversed(stack) if _vessel(c)), (None, None))
            if vessels[found[-1][0]][0] == SUIT and _saved(a.get('lastcontrolled')):
                homes[found[-1][0]] = _saved(a.get('lastcontrolled'))
        if not empty:
            stack.append((a.get('class'), _saved(a.get('id'))))
    if not found:
        raise ContinueError(f'{save}: no player object in this save')
    if keep is None:
        named = [saved for saved, has_name in found if has_name]
        if len(found) == 1:
            named = [found[0][0]]
        if len(named) != 1:
            raise ContinueError(f"{save}: {len(found)} player objects, {len(named)} of them named: say which is X4's own with "
                                f"--keep-player ID ({', '.join(str(s) for s, _ in found)})")
        keep = named[0]
    keep = f'{int(keep, 16):016x}'
    if keep not in [saved for saved, _ in found]:
        raise ContinueError(f'{save}: no player object {keep}')
    own_ship = ships.get(keep)
    own_vessel = vessels.get(keep, (None, None))[1]
    if own_vessel and any((vessels[p][1] if p in vessels else ship) == own_vessel for p, ship in pilots if p != keep):
        own_vessel = None
    resting = set()
    if rest is not None:
        resting = {s for s in ships.values() if s} | {f'{int(s, 16):016x}' for s in rest if s} | set(homes.values())
    counts = {'ships': sorted(resting), 'still': 0, 'travel': 0, 'effects': 0, 'boost': 0, 'autopilot': 0, 'helms': 0, 'places': 0}

    def ship_of(stack):   # the innermost ship this line is in
        return next((sid for c, sid in reversed(stack) if (c or '').startswith('ship_')), None)

    def resting_ship(stack):   # this line is an element of a resting ship itself (not of a part of it)
        return bool(stack) and (stack[-1][0] or '').startswith('ship_') and stack[-1][1] in resting

    removed, stack, taking, fresh = {}, [], None, False
    moving, on = None, 0   # the lines of a player movement so far; the ships that keep theirs (flies_on)
    ahead = []   # the rest of a player movement read to its end already (one_place), its last line first
    still, blank, dropping, drop_close, pending, connection = None, None, 0, False, None, None
    helm = None   # in a resting ship's player movement: which of AUTOPILOT_LINES is looked for
    number, spanned, areas = 0, 0, areaevent.Areas(save)
    runs = runs_on()
    out_stream = (writer or gz_writer)(out)
    with (gz_lines(save) if plan is None else onecopy.Inflated(save)) as raw, \
            contextlib.closing(out_stream if plan is None else onecopy.Behind(out_stream)) as target:
        sink = _Sink(target) if resting else target
        source, figures = _Source(raw) if plan is None else onecopy.Source(raw, plan.starts(resting), sys.modules[__name__], plan.pools if late else None), _Figures()
        while True:
            # Whole runs of lines this loop only copies, written as they are at C speed (13 Dec, fastsync-3: 26 of a
            # resync's 45 s prepare were this loop's 8 M lines): only while nothing is open (every state below idle, not
            # in an engine), up to the next line any branch below looks at but a component's (_Source.span: it takes those
            # as this loop does) and never over an edit's line.
            if runs and not (fresh or moving is not None or dropping or drop_close or taking is not None or blank is not None
                             or pending is not None or still is not None) and figures.idle() \
                    and (not resting or sink.held is None) and not (stack and stack[-1][0] == 'engine'):
                run, count = source.span(stack, resting, keep, min(edits) - number - 1 if edits else None)
                if count is None:   # at the first pool: no line before it has an edit
                    edits, late = dict(late() or {}), None
                    refs = tools_refs() if edits else None
                    if edits and min(edits) <= number:
                        raise ContinueError(f'{save}: an edit of the player references on line {min(edits)}, before the pools')
                    continue
                if count:
                    if marks is not None:
                        marks.add(number + 1, target.tell(), count)
                    target.write(run)
                    number += count
                    spanned += count
                    continue
            got, done = ahead.pop() if ahead else source.line(), False
            if got is None:   # the end: a <vars> still held goes out as it is (figures_off)
                got, figures.held, done = figures.held or (), None, True
            else:
                got = figures.feed(got)
            for line in got:
                number += 1
                text = line.strip()
                if fresh:
                    fresh = not text.startswith(b'</script>')
                    continue
                if moving is not None:
                    moving.append(line)
                    if text.startswith(b'</movement>'):
                        if stack[-1][0] != SUIT and flies():
                            flown = flies_on(moving, stack[-1][1] in resting)
                            on += bool(flown)
                            for part in flown:
                                sink.write(part)
                        moving = None
                    continue
                if blank is not None:   # inside a velocity, acceleration or path written empty
                    if text.startswith(blank):
                        blank = None
                    continue
                if dropping:   # inside a travel effect object left out
                    if text.startswith(b'<component') and not text.endswith(b'/>'):
                        dropping += 1
                    elif text.startswith(b'</component>'):
                        dropping -= 1
                        drop_close = connection if not dropping else False
                    continue
                if drop_close:   # ...and the connection it sat in (one component per connection; else it stays)
                    held, drop_close = drop_close, False
                    if text.startswith(b'</connection>'):
                        continue
                    sink.write(held)
                if pending is not None:   # a connection of a resting ship: left out with the travel effect object it holds
                    held, pending = pending, None
                    m = COMPONENT.match(line)
                    a = _attrs(m.group(1)) if m else {}
                    if a.get('class') == 'effectobject' and 'travel' in (a.get('macro') or ''):
                        counts['effects'] += 1
                        connection = held
                        if text.endswith(b'/>'):
                            drop_close = connection
                        else:
                            dropping = 1
                        continue
                    sink.write(held)
                if still is not None:   # the movement of a resting ship
                    if text.startswith(b'</movement>'):
                        still = None
                    else:
                        tag = next((t for t in still if text.startswith(b'<' + t + b'>') or text.startswith(b'<' + t + b' ')), None)
                        if tag is not None:
                            if not text.endswith(b'/>'):
                                blank = b'</' + tag + b'>'
                                counts['still'] += 1
                            sink.write(_indent(line) + b'<' + tag + b'/>' + _ending(line))
                            continue
                        if helm is not None and text.startswith(AUTOPILOT_LINES[helm]) and text.endswith(b'/>') and number not in edits:
                            counts['helms'] += not helm
                            helm = None if helm else 1   # the flight model goes only behind the autopilot's own line
                            continue
                if text.startswith(b'<movement'):
                    movement = PLAYER_MOVEMENT.match(line)
                    if movement and not movement.group(1) and resting_ship(stack) and taking is None and len(got) == 1 and places_on():
                        whole = [line]
                        while not whole[-1].strip().startswith(b'</movement>') and (more := source.line()) is not None:
                            whole.append(more)
                        one = one_place(whole, stack[-2][1] if len(stack) > 1 and stack[-2][0] == 'zone' else None)
                        counts['places'] += one is not None
                        ahead = (one or whole)[:0:-1]
                    if movement and stack and _vessel(stack[-1][0]) and stack[-1][1] != own_vessel:
                        moving = None if movement.group(1) else [line]
                        continue
                    if resting_ship(stack) and taking is None and not text.endswith(b'/>'):
                        still = REST_ELEMENTS + ((b'targetpoints',) if movement else ())
                        helm = 0 if movement and autopilot_off() else None
                        sink.write(line)
                        continue
                if resting and taking is None and stack:
                    if resting_ship(stack) and text.startswith(b'<boost ') and text.endswith(b'/>'):
                        counts['boost'] += 1
                        sink.write(_indent(line) + b'<boost/>' + _ending(line))
                        continue
                    if resting_ship(stack) and text.startswith(b'<sound ') and b' travel=' in text:
                        rest_of = TRAVEL_ATTR.sub(b'', text)
                        if rest_of != b'<sound/>':
                            sink.write(_indent(line) + rest_of + _ending(line))
                        continue
                    if stack[-1][0] == 'engine' and TRAVEL.match(line) and ship_of(stack) in resting:
                        counts['travel'] += 1
                        continue
                    if text.startswith(b'<connection ') and not text.endswith(b'/>') and ship_of(stack) in resting:
                        pending = line
                        continue
                    if stack[-1] == ('player', keep) and text.startswith(b'<autopilot ') and b' target=' in text:
                        counts['autopilot'] += 1
                        sink.write(_indent(line) + TARGET_ATTR.sub(b'', text) + _ending(line))
                        continue
                script = MD_SCRIPT.match(line) if text.startswith(b'<script id=') else None
                if script and script.group(1) in FRESH_SCRIPTS:
                    fresh = not script.group(2)
                    continue
                if taking is not None:
                    taking['lines'].append(line)
                    if text.startswith(b'<component ') and not text.endswith(b'/>'):
                        taking['depth'] += 1
                    elif text.startswith(b'</component>'):
                        taking['depth'] -= 1
                        if not taking['depth']:
                            removed[taking['id']] = dict(player_state(taking['lines']), ship=taking['ship'], home=homes.get(taking['id']))
                            taking = None
                    continue
                m = COMPONENT.match(line)
                if m:
                    a = _attrs(m.group(1))
                    if a.get('class') == 'player' and _saved(a.get('id')) != keep:
                        ship = next((s for c, s in reversed(stack) if (c or '').startswith('ship_')), None)
                        taking = {'id': _saved(a.get('id')), 'ship': ship, 'depth': 0 if text.endswith(b'/>') else 1, 'lines': [line]}
                        if not taking['depth']:
                            removed[taking['id']] = dict(player_state(taking['lines']), ship=ship, home=homes.get(taking['id']))
                            taking = None
                        continue
                    if not text.endswith(b'/>'):
                        stack.append((a.get('class'), _saved(a.get('id'))))
                elif text.startswith(b'</component>') and stack:
                    stack.pop()
                if text.startswith(areaevent.STARTS):
                    line = areas.line(line)
                if number in edits:
                    sink.write(refs.rewrite(line, edits.pop(number), removed))
                    continue
                before = target.tell() if marks is not None else 0
                sink.write(line)
                if marks is not None:   # the line's place in the copy; -1: held or left out by the sink (not written as it is)
                    after = target.tell()
                    marks.add(number, after - len(line) if after - before >= len(line) and not (sink is not target and sink.held is line) else -1, 1)
            if done:
                break
        if resting:
            sink.close()
    if late is not None:
        raise ContinueError(f'{save}: its first pool was not read (not a whole save?)')
    if edits:
        raise ContinueError(f'{save}: {len(edits)} edit(s) of the player references not written (lines {sorted(edits)[:5]})')
    if taking is not None:
        raise ContinueError(f'{save}: a player object does not end (not a whole save?)')
    if pending is not None or dropping or blank is not None or still is not None or moving is not None:
        raise ContinueError(f'{save}: a ship does not end (not a whole save?)')
    if report is not None:
        report.update(counts if rest is not None else {'ships': []})
    if tally is not None:
        tally.update(lines=number, run_lines=spanned, fast=took, on=on, areas=areas.count)
        out_digest_fn = getattr(out_stream, 'out_digest', None)
        if callable(out_digest_fn):
            out_sha, out_bytes = out_digest_fn()
            tally.update(sha256=out_sha, bytes=out_bytes)
    return keep, removed


def _figure_vars(line):
    m = FOOT_VALUE.match(line)
    return m.group(1).decode() if m else None


def figures_off(lines):
    """The save's lines with the figures of its session start ended. Every session start makes each slot a new figure (the
    Avatar cue's instances), and the saved ones went on in the next session: nobody's any more, so as player 1's, they
    heard 'player 2 walks' and stood a second and third Player 2 in player 1's cockpit (live 6 Dec, one more per continue).
    Without its $slot no signal is an instance's, and without its $walks its next step takes the figure out of the room:
    the script's own way. One line out per line in."""
    figures = _Figures()
    for line in lines:
        yield from figures.feed(line)
    yield from figures.held or ()


class _Figures:
    """figures_off line by line: feed(line) gives the lines that go out now (none while a <vars> of the script is held).
    idle(): outside the script, nothing held (a line goes out as it came, unless it opens the script)."""

    def __init__(self):
        self.inside, self.held = False, None

    def idle(self):
        return not self.inside and self.held is None

    def feed(self, line):
        if not self.inside:
            m = MD_SCRIPT.match(line) if b'<script id=' in line else None
            self.inside = bool(m) and m.group(1).decode() == FOOT_SCRIPT and not m.group(2)
            return (line,)
        text = line.strip()
        if self.held is not None:
            self.held.append(line)
            if text != b'</vars>':
                return ()
            held, self.held = self.held, None
            figure = FOOT_VARS <= {_figure_vars(one) for one in held}
            return [re.sub(rb'\s+value="[^"]*"', b'', one) if figure and _figure_vars(one) in ('$slot', '$walks') else one
                    for one in held]
        if text == b'<vars>':
            self.held = [line]
            return ()
        self.inside = not text.startswith(b'</script>')
        return (line,)


def foot_places(save, seated=(), lines=None):
    """{slot: {room, x, y, z, fx, fz}} of the players who walk at this save (FOOT_VARS): the room's saved ID, the place in it,
    the forward axis. A slot's newest instance counts (each session start made one); none for a seated one, but for the slots
    in `seated` (at a post aboard another ship: the last place it walked). lines: FOOT_SCRIPT's lines, already found."""
    newest, inside, time, values = {}, False, 0.0, None
    with gz_lines(save) if lines is None else contextlib.nullcontext(lines) as source:
        for line in source:
            if not inside:
                m = MD_SCRIPT.match(line) if b'<script id=' in line else None
                inside = bool(m) and m.group(1).decode() == FOOT_SCRIPT and not m.group(2)
                continue
            text = line.strip()
            if text.startswith(b'</script>'):
                inside = False
            elif text.startswith(b'<cue '):
                m = FOOT_CUE.match(line)
                time = float(m.group(1)) if m else 0.0
            elif text == b'<vars>':
                values = {}
            elif text == b'</vars>':
                if values is not None and FOOT_VARS <= set(values):
                    k = int(float(values['$slot'] or 0))
                    if k not in newest or time >= newest[k][0]:
                        newest[k] = (time, values)
                values = None
            elif values is not None:
                m = FOOT_VALUE.match(line)
                if m:
                    value = re.search(rb'\bvalue="([^"]*)"', m.group(2))
                    values[m.group(1).decode()] = value.group(1).decode('utf-8', 'replace') if value else ''
    out = {}
    for k, (_, v) in newest.items():
        room = _saved(v['$room'])
        if room is None or (v['$walks'] in ('', '0') and k not in seated):
            continue
        try:
            x, y, z, yaw = (float(v.get(name) or 0) for name in ('$px' if v.get('$px') else '$x', '$y', '$pz' if v.get('$pz') else '$z', '$yaw'))
        except ValueError:
            continue
        if all(math.isfinite(n) and abs(n) <= 100000 for n in (x, y, z, yaw)):
            out[k] = {'room': room, 'x': x, 'y': y, 'z': z, 'fx': round(math.sin(yaw), 7), 'fz': round(math.cos(yaw), 7)}
    return out


def player_of(k, sidecar, removed, slots):
    """The saved ID of slot k's player object in the save: the one the probe's row names; without rows (a save of an older
    build) the one removed player object when slot k is the one slot without a row, else None."""
    rows = sidecar.get('slots') or {}
    named = (rows.get(str(k)) or {}).get('player')
    if named:
        return named
    claimed = {(rows.get(str(j)) or {}).get('player') for j in slots}
    unnamed = [j for j in slots if not (rows.get(str(j)) or {}).get('player')]
    left = [saved for saved in removed if saved not in claimed]
    return left[0] if unnamed == [k] and len(left) == 1 else None


def blueprints_given(k, sidecar):
    """Slot k's blueprints as the session that saved was given them: its continue block's, else its start's kit's. For a save
    that does not name them itself, made while anybody was on foot: the gate then has every player object of the slots 2..N off
    X4's tree (pilot_foot_body.h). What the player learned in that session is not in them. [] when neither has any."""
    session = sidecar.get('session') or {}
    block, slot = session.get('continue') or {}, (session.get('slots') or {}).get(str(k)) or {}
    for had in ((block.get('slots') or {}).get(str(k)), slot.get('kit')):
        if isinstance(had, dict) and had.get('blueprints'):
            return list(had['blueprints'])
    return []


def slot_state(k, sidecar, removed, mode, slots=()):
    """(ship, state) of slot k (2..N) from the milestone: its ship as the probe's row names it (else the ship its saved
    player object sat in) and what the session gives it back (inventory; in factions mode its research and blueprints)."""
    row = (sidecar.get('slots') or {}).get(str(k)) or {}
    saved = removed.get(player_of(k, sidecar, removed, slots or [k]) or '') or {}
    before = waiting(sidecar).get(k) or {}   # a returning player who did not come back: what the session that saved gave it
    ship = row.get('ship') or saved.get('ship')
    # The probe could not read this slot's inventory at the save (its row says 'error'): unknown, not empty. The saved
    # player object's own wares are taken when it has some; with none (no object, or an empty one: slots 2..N's player
    # entities are the gate's own and a save need not hold their inventory, native_gate_ui_inventory_core.lua 'join')
    # there is nothing true to give back, and an empty inventory would lose what the player held (an outside reading, 16 Dec)
    # (refused until 25 Dec; a save is refused only when X4 could not load it either: begun without, and said: prepare)
    unread = bool(row.get('inventory_failed') and row.get('inventory') is None and not saved.get('inventory') and not before.get('inventory'))
    inventory = row.get('inventory') if row.get('inventory') is not None else saved.get('inventory') or before.get('inventory') or []
    state = {'inventory': sorted(inventory, key=lambda i: i['ware']), 'walking': bool(row.get('walking')),
             'player_saved': bool(saved), 'active': row.get('active') or before.get('active'), 'post': row.get('post') or before.get('post'),
             'memory': tools_refs().memory_state(player_of(k, sidecar, removed, slots or [k]), saved['memory'])
             if saved.get('memory') else before.get('memory'),
             'throttle': row.get('throttle'), **({'inventory_unread': True} if unread else {}),
             **({'travel': True} if saved.get('travel') else {})}
    if mode == 'factions':   # coop: the one shared library is X4's player's, kept in the save
        state['research'] = saved.get('research') or [w for w in row.get('research') or []] or list(before.get('research') or [])
        state['blueprints'], state['blueprints_as'] = saved.get('blueprints'), 'saved'
        if not state['blueprints'] and row.get('blueprints'):   # no player object: the probe's own rows of them
            state['blueprints'], state['blueprints_as'] = list(row['blueprints']), 'its row has them'
        elif not state['blueprints']:   # nor rows (a build before 25 Dec: only what a new player on the start has)
            state['blueprints'] = list(before.get('blueprints') or ([] if saved else blueprints_given(k, sidecar)))
            state['blueprints_as'] = 'the session was given them' if state['blueprints'] else 'none'
        # the stations whose prices its company remembers (row 544); none of both: a save from before, the probe then gives all it knows
        state['prices'] = row.get('prices') if row.get('prices') is not None else before.get('prices')
    return ship, state


def not_back_into(room):
    """Why nobody is put back on foot into a room of the save (its record), one of milestones.PUT_BACK; None: they are.
    Into a room of a station and of any ship of the players they are, as X4 itself does with player 1, whoever flies that
    ship: it may take off with them. Not into a stranger's (the owner, 25 Dec: a player was in one after a load, it took off
    with them and they were put out in a dock's booth). From 25 to 30 Dec a small ship of the players that none of them flew
    was refused, too ('npc_ship'), for players 2..N alone: who stood in one woke in their own ship behind a Resync."""
    held = (room or {}).get('in') or {}
    if not room or _vessel(room['class']):
        return 'no_room'
    is_ship = (held.get('class') or '').startswith('ship_')
    return 'stranger' if is_ship and held.get('owner') not in {'player', *(f'x4lan_player{k}' for k in range(2, PLAYERS_MAX + 1))} else None


def aboard_of(sidecar, k):
    """Slot k's post aboard another ship at the save ({post, room}), or None."""
    got = ((sidecar.get('slots') or {}).get(str(k)) or {}).get('aboard')
    return got if isinstance(got, dict) and got.get('post') and got.get('room') else None


def stands_of(sidecar, k):
    """Where slot k stood on foot at the save, as the library had it (saves.standing), or None: a save of a build before."""
    row = (sidecar.get('slots') or {}).get(str(k)) or {}
    return row.get('stands') if row.get('walking') and isinstance(row.get('stands'), dict) else None


def places_of(save, sidecar, players, lines=None):
    """Where the slots 2..N start that are not at their own ship's seat: on foot, or at a post aboard another ship (then with
    its 'post'; a room our figure does not name has no place in it, which the post does not need). A walker's place is the
    row's (stands_of); the figure's, which can lag behind the player, only for a save without it. 'figure': the figure's
    room when it is another one."""
    rows = sidecar.get('slots') or {}
    walking = [k for k in range(2, players + 1) if (rows.get(str(k)) or {}).get('walking')]
    aboard = {k: got for k in range(2, players + 1) if (got := aboard_of(sidecar, k))}
    if not walking and not aboard:
        return {}
    found = foot_places(save, seated=tuple(aboard), lines=lines)
    out = {k: found[k] for k in walking if k in found and k not in aboard}
    for k in walking:
        if k not in aboard and (stands := stands_of(sidecar, k)):
            room = (found.get(k) or {}).get('room')
            out[k] = {**stands, **({'figure': room} if room and room != stands['room'] else {})}
    for k, got in aboard.items():
        at = found.get(k)
        if at is None or at['room'] != got['room']:
            at = {'room': got['room'], 'x': 0.0, 'y': 0.0, 'z': 0.0, 'fx': 0.0, 'fz': 1.0}
        out[k] = dict(at, post=got['post'])
    return out


# resync-prep-1 (19 Dec): the header, the places and the components of a continue were three walks of the whole save after
# the copy (78 s on a player's save of 11.4 million lines). The IDs they ask for are all known by then (the sidecar's slot
# rows, the session's hulls, the copy's players), so the save is searched for them (native_gate_save_look). '0': the walks.
LOOK_SWITCH = 'X4MP_CONTINUE_SIDECAR'


def look_on(environ=None):
    environ = os.environ if environ is None else environ
    return str(environ.get(LOOK_SWITCH, '')).strip() != '0'   # unset (or empty) = on


def looked_up(save, sidecar, first, kept, removed, ships, pre_look=None, pre_searched=()):
    """(header, places, components) of the SAVE as snapshot_header, places_of and session_start.components give them for the
    prepared copy (it keeps every ship and X4's own player where they are), for SHIPS and the rooms of the places. Raises
    LookupError when this reading does not cover the save: those three then read it. pre_look: (first_block, chains,
    foot_lines) fused into the reference scan to avoid decompressing the save a second time; pre_searched: IDs already
    searched across the entire universe during pre_look (so absent IDs are never re-scanned)."""
    _, _, scenarios, _ = tools()
    import native_gate_save_look as save_look
    players, rows = first['players'], sidecar.get('slots') or {}
    own = (rows.get('1') or {}).get('ship')
    away = [k for k in range(2, players + 1) if (rows.get(str(k)) or {}).get('walking') or aboard_of(sidecar, k)]
    posts = [aboard_of(sidecar, k) or stands_of(sidecar, k) for k in away]
    asked = {int(i, 16) for i in [kept, own, *ships, *(at['room'] for at in posts if at)] if i}
    chains = {}

    def look(ids, script=None):
        try:
            head, found, lines = save_look.look(save, ids, script)
        except save_look.NotFoundHere as error:
            raise LookupError(str(error)) from None
        chains.update(found)
        return head, lines
    searched = set(pre_searched) if pre_look is not None else set()
    if pre_look is not None:
        head, pre_chains, lines = pre_look
        chains.update(pre_chains)
        missing_init = asked - set(chains) - searched
        if missing_init:
            look(missing_init)
    else:
        head, lines = look(asked, FOOT_SCRIPT if away else None)
    places = places_of(save, sidecar, players, lines)
    player = chains.get(int(kept, 16))
    if player is None:
        raise LookupError("X4's own player is not in the save by its ID")
    last = _saved(player[-1].get('lastcontrolled'))
    more = {int(i, 16) for i in [last, *(p['room'] for p in places.values())] if i} - set(chains) - searched
    if more:
        look(more)
    header = scenarios.header_of(head, player, own, chains.get)
    wanted = {int(i, 16) for i in [*ships, *(p['room'] for p in places.values())]}
    return header, places, {f'{n:016x}': save_look.record(chains[n]) for n in sorted(wanted) if n in chains}


def player1_walks(sidecar):
    """Player 1 was on foot at the save (its SAVE_SLOT row): X4's own player loads there."""
    return bool(((sidecar.get('slots') or {}).get('1') or {}).get('walking'))


def at_helm(sidecar, k):
    """Slot k sat in its own ship at the save (its row; without one: yes), not on foot and not at a post aboard another."""
    return not ((sidecar.get('slots') or {}).get(str(k)) or {}).get('walking') and not aboard_of(sidecar, k)


def helms(sidecar, removed, slots):
    """{slot: the ship its player sat in at the save}, for the slots at_helm: the save's own world says it, else the slot's row.
    The gate takes every player object of the slots 2..N off X4's tree while anybody is on foot (pilot_foot_body.h), the
    seated ones too: a save made then has none of them (25 Dec: a guest standing aboard got the ship, its pilot a new one)."""
    ships = {}
    for k in slots:
        player = player_of(k, sidecar, removed, slots) if at_helm(sidecar, k) else None
        if player:
            ships[k] = removed[player].get('ship') if player in removed else (sidecar['slots'][str(k)]).get('ship')
    return {k: ship for k, ship in ships.items() if ship}


def parked(sidecar, slots):
    """{slot: its ship}, for the slots that left the helm of the ship they flew last, or whose player is not in the game (not
    come back to it, or never joined: a row with a ship and no player), while player 1's row names another one, or none: player 1
    standing or sitting inside such a ship is a guest there, as in one whose pilot sits at the helm. Nobody sat there on 26 Dec,
    so the ship went to who stood in it and its own player got player 1's, 190 km away."""
    rows = sidecar.get('slots') or {}
    if 'ship' not in (rows.get('1') or {}):   # nothing says what player 1 flew last
        return {}
    own = rows['1']['ship']
    ships = {k: (rows.get(str(k)) or {}).get('ship') for k in slots
             if not at_helm(sidecar, k) or not (rows.get(str(k)) or {}).get('player')}
    return {k: ship for k, ship in ships.items() if ship and ship != own}


def suit_ships(k, sidecar, removed, slots):
    """The ship slot k, out in its spacesuit at the save, left, as the save knows it: its row's 'left', which the game wrote, then
    what its player object last controlled (absent while that object is off X4's tree: anybody walks, or its player is away)."""
    row = (sidecar.get('slots') or {}).get(str(k)) or {}
    return row.get('left'), (removed.get(player_of(k, sidecar, removed, slots) or '') or {}).get('home')


def suit_left(k, sidecar, first, removed, slots):
    """The ship slot k, out in its spacesuit at the save, left (suit_ships), else its ship at the session's start."""
    left, last = suit_ships(k, sidecar, removed, slots)
    return left or last or (first.get('hulls') or {}).get(str(k))


def theirs(sidecar, first, removed, slots, look, around=None):
    """{slot: the ship that is its player's in the save}, those at whose helm somebody sits first. THE ONE RULE (26 Dec): a load
    gives a ship of one of the players 2..N to no other player; player 1 inside it is a guest, and has their own or, without
    one, gets one (slot1_new_ship). It is the ship they sit at the helm of (helms), the one they left (parked), or, out in the
    spacesuit, which their row names then, the one the suit left; when the save does not say which, the one player 1 is a guest
    in (around) and nobody else's. look(ids) -> their components."""
    rows = sidecar.get('slots') or {}
    own = (rows.get('1') or {}).get('ship')   # a slot without a row, and player 1's names that ship: player 1 flies it
    seats = {k: ship for k, ship in helms(sidecar, removed, slots).items() if (rows.get(str(k)) or {}).get('player') or own != ship}
    ships = {**seats, **{k: ship for k, ship in parked(sidecar, slots).items() if k not in seats}}
    named = {k: (rows.get(str(k)) or {}).get('ship') for k in slots}
    got = look(sorted({ship for ship in named.values() if ship})) if any(named.values()) else {}
    for k in slots:
        if (got.get(named[k]) or {}).get('class') == SUIT:
            left, last = suit_ships(k, sidecar, removed, slots)
            ships[k] = left or last or (around if around and around not in (own, *ships.values()) else
                                 suit_left(k, sidecar, first, removed, slots))
    return {k: ship for k, ship in ships.items() if ship and (ship != own or seats.get(k) == ship)}


def slot1_own_ship(header, sidecar, first, others, look, flown=()):
    """The header with a ship of player 1's own when X4's player is on foot aboard a ship that is not the players' at the
    save, or the ship they flew last is another's by now (given to another player, sold: the header's 'given'; until 25 Dec
    the continue made it theirs again, and was refused when its new owner flew it) (GitHub issue 47, 24 Dec: a host walking on a story's carrier; the continue took the ship around them for slot 1's
    and the identity plan's 'ship' step made the Boron carrier the players'). As for a host walking on a station: the ship
    slot 1 last flew is its own and player 1 stands where it stood; that ship is the first of these that is the players' and
    no other slot's (others): the one X4's player last controlled, the save's row of slot 1, the session's first. None is:
    'shipless' where it stood (slot1_new_ship gives them one). look(ids) -> their components.
    flown: the ships of the other players (theirs). Player 1 is a guest aboard one of them, or it is the ship they flew last and
    stand outside of: its player keeps it, player 1 stands where they stood (25 Dec: refused for everybody until then,
    'another slot's too'). Unchanged when the ship is the players' and nobody else's, or when player 1
    does not walk."""
    p = {k: v for k, v in header['player'].items() if k != 'around'}
    at = header['player'].get('around') or p
    if p['ship'] not in flown and (not (p.get('given') or p.get('owner') and p['ship'] not in others) or not player1_walks(sidecar)):
        header['player'].pop('around', None)
        return header
    row = ((sidecar.get('slots') or {}).get('1') or {}).get('ship')
    named = [i for i in dict.fromkeys((at.get('last'), row, first.get('player_ship'))) if i and i != p['ship'] and i not in others]
    got = look(named) if named else {}
    stands = {'aboard': False, 'room': at.get('room'), 'place': at.get('place'), 'place_macro': at.get('place_macro')}
    for i in named:
        ship = got.get(i) or {}
        if ship.get('owner') == 'player' and ship.get('sector') and (ship['class'] or '').startswith('ship_') and not ship.get('wreck'):
            return {**header, 'player': {'ship': i, 'macro': ship['macro'], 'sector': ship['sector'], **stands}}
    return {**header, 'player': {'ship': tools()[3].gamestarts.SHIPLESS_SHIP, 'macro': None, 'sector': p['sector'], **stands,
                                 'shipless': True}}


def slot1_new_ship(header, first, others, fallback_ships, replacement_hull):
    """(header, late_slot1) for a player 1 who stands on foot and has none of the ships slot1_own_ship looks at any more:
    sold, dismantled, destroyed, given to another player. A gate built from the C modules takes no player 1 without a ship,
    and the setup knew no ship of that name: every PC stopped at step 20 behind a Resync and behind a Continue (25 Dec).
    As for players 2..N (continue_session): another ship of player 1's company, else their start's ship, made by every PC
    at the same step (X4LAN_LateHulls) and parked at the start's place. Player 1 stands where they stood either way."""
    p = {k: v for k, v in header['player'].items() if k != 'shipless'}
    pool = fallback_ships({'player'}, others) or {}
    if pool:
        ship = _another_ship(pool, p.get('sector'))
        return {**header, 'player': {**p, 'ship': ship, 'macro': pool[ship]['macro'], 'sector': pool[ship]['sector']}}, None
    hull = replacement_hull(1, {'gamestart': first.get('base_start')})
    if hull is None:
        raise ContinueError('player 1 stands on foot and their company has no ship left, and this PC has no game data to make '
                            'them one')
    return {**header, 'player': {**p, 'ship': late_hull(1), 'macro': hull['macro'], 'sector': hull['sector']}}, \
        {'gamestart': first.get('base_start'), 'hull': hull, 'walks': True}


def player1_foot_blocked(sidecar):
    """A save with player 1 on foot that no session starts from: only with X4LS_P1_FOOT_SAVES=0, the rule before 7 Dec
    (753254c1a). Otherwise the session starts with player 1 walking where it stood (the gate's pfoot_walking_start)."""
    return player1_walks(sidecar) and os.environ.get('X4LS_P1_FOOT_SAVES', '1') == '0'


def earlier_save(save, sidecar):
    """The newest save of the same game before this one that can be continued, among the saves of its run folder; None."""
    save = Path(save)
    root = next((p for p in save.parents if p.name == 'saves'), save.parent)
    game = (sidecar.get('game') or {}).get('id')

    def played(data):
        got = (data.get('game') or {}).get('played_ticks')
        return got if type(got) is int else int(data.get('tick') or 0)
    best = None
    for path in root.rglob('*.json'):
        try:
            data = json.loads(path.read_text(encoding='utf-8'))
        except (OSError, ValueError):
            continue
        if not isinstance(data, dict) or data.get('format') != sidecar.get('format') or (data.get('game') or {}).get('id') != game or player1_foot_blocked(data):
            continue
        file = path.with_name(Path(str(data.get('file') or '')).name)
        if file.is_file() and played(data) < played(sidecar) and (best is None or played(data) > best[0]):
            best = (played(data), file, data)
    return best and (best[1], best[2], played(sidecar) - best[0])


def suit_home(k, left, first, components, taken, company):
    """The ship slot k, out in its spacesuit at the save, left: its way home (`left`: suit_ships), else the slot's ship at the
    session's start (first['hulls']); one of the save, its company's, no other slot's and no wreck. None when none is (they
    gave it away, it was destroyed)."""
    for ship in (*left, (first.get('hulls') or {}).get(str(k))):
        got = components.get(ship) if ship else None
        if got and (got['class'] or '').startswith('ship_') and got['owner'] == company and ship not in taken \
                and not got.get('wreck'):
            return ship
    return None


def waiting(sidecar):
    """{slot: its state as the session that saved was given it} of the returning players that session was continued with
    who did not come back in it (a drop-in place of a returning player, 11 Dec, never taken): no player object at the
    save (their SAVE_SLOT row names their ship only), so what they had is the saving session's continue block's, and
    they played this game before. An outside reading (issue #9, 16 Dec): such a slot was taken for one that never
    joined: left out at the top of the next continue, else begun again as a new player, its things lost."""
    block = (sidecar.get('session') or {}).get('continue')
    if not isinstance(block, dict) or not isinstance(block.get('slots'), dict):
        return {}
    rows = sidecar.get('slots') or {}
    new = {int(k) for k in (block.get('fresh') or []) + (block.get('late') or [])}
    return {int(k): v for k, v in block['slots'].items() if str(k).isdigit() and int(k) not in new and isinstance(v, dict)
            and not (rows.get(str(k)) or {}).get('player')}


def never_joined(sidecar, opened):
    """The slots of the session that saved that were open for a hot join (`opened`, its recipe's) and never joined: their
    SAVE_SLOT row names their ship (the session's, or a new player's made at its tick 12) and no player object of their own;
    not a returning player who did not come back in it (waiting): one who played the game before. A save made before tick 12
    has no ship for them yet: a row with neither ship, player nor name is such a slot too (27 Dec: a host's game stopped at
    its first step; the restart took his seven open slots for players who were away, parked them and nobody could join)."""
    rows, back = sidecar.get('slots') or {}, waiting(sidecar)

    def empty(row):
        if not isinstance(row, dict) or row.get('player'):
            return False
        return bool(row.get('ship')) or row.get('inventory') is None and not any(
            row.get(part) for part in ('chat', 'walking', 'post', 'aboard', 'left', 'inventory_failed'))
    return sorted(k for k in opened if empty(rows.get(str(k))) and k not in back)


def left_out_slots(sidecar, recipe=None):
    """The slots a continue leaves out of a save (10 Dec: the owner's 2 h 28 min game of 2 players hosted with a third
    slot open that nobody joined could not be continued at all): the highest slots of its session that were open for a
    drop-in and never joined (never_joined), from the top down; a played slot above one keeps it. [] for any other save."""
    recipe = recipe if recipe is not None else (sidecar.get('recipe') or {})
    players = int((sidecar.get('session') or {}).get('players') or 0)
    never = set(never_joined(sidecar, [int(k) for k in recipe.get('open') or ()]))
    out = []
    for k in range(players, 1, -1):
        if k not in never:
            break
        out.append(k)
    return sorted(out)


def played_players(sidecar, recipe=None):
    """The players a save's game had in play: its session's players less the slots a continue leaves out (left_out_slots)."""
    return int((sidecar.get('session') or {}).get('players') or 0) - len(left_out_slots(sidecar, recipe))


def leave_out(sidecar, recipe, players):
    """(sidecar, session, recipe) of a save as if its game had had `players` players: the slots above them, open and never
    joined (left_out_slots), taken out of the session (slots, hulls), the sidecar (SAVE_SLOT rows, names) and the recipe
    (players, open). What was theirs stays in the world as saved, the same on every client: the ship the session made
    for such a slot (its start's ship, at its start's place, never flown) is an ordinary ship of its owner (coop: the
    shared company's; factions: that slot's company, which no player plays now). It never had a player object, a story
    begun (a drop-in's story begins at its handover), money or a kit of its own (both come at the handover)."""
    gone = [k for k in left_out_slots(sidecar, recipe) if k > players]
    if not gone:
        return sidecar, sidecar['session'], recipe
    keys = {str(k) for k in gone}
    sidecar = copy.deepcopy(sidecar)
    first = sidecar['session']
    first['players'] = players
    first['slots'] = {k: v for k, v in (first.get('slots') or {}).items() if k not in keys}
    if isinstance(first.get('hulls'), dict):
        first['hulls'] = {k: v for k, v in first['hulls'].items() if k not in keys}
    for part in ('slots', 'names'):
        if isinstance(sidecar.get(part), dict):
            sidecar[part] = {k: v for k, v in sidecar[part].items() if k not in keys}
    recipe = dict(recipe, players=players, open=[k for k in recipe.get('open') or () if int(k) not in gone])
    sidecar['recipe'] = recipe
    return sidecar, first, recipe


def continue_session(sidecar, first, save, header, removed, components, places=None, opened=(), *,
                     fallback_ships=None, replacement_hull=None, save_sha=None, save_bytes=None):
    """session.json of the continued session (native_gate_session_start.session_of checks it). opened: the slots the
    session that saved had open for a hot join; one never joined keeps its ship and gets its start's story in this
    session (the continue block's 'fresh'). fallback_ships(owners, exclude) / replacement_hull(k, slot_info): optional
    recovery callbacks for a walking/aboard slot whose recorded ship was sold to an NPC faction or dismantled; the second
    also for one whose ship or spacesuit was destroyed."""
    _, milestones, _, _ = tools()
    out = copy.deepcopy(first)
    slots_state, hulls = {}, {}
    keys = sorted(out.get('slots') or {}, key=int)
    still_late = []   # a new player whose hull the save does not have yet (saved before the session made it): new again
    replaced_late = []   # a returning slot whose ship was sold/gone while on foot and has no other owned ship: X4LAN_LateHulls
    fresh = [k for k in never_joined(sidecar, opened) if str(k) in out.get('slots', {})]
    all_slots = [int(j) for j in keys]
    # Ships already claimed by slot 1 or named by other slots' rows / saved player objects so fallback never steals another slot's ship.
    rows = sidecar.get('slots') or {}
    other_named = {j: {s for s in ((rows.get(str(j)) or {}).get('ship'),
                                   (removed.get(player_of(j, sidecar, removed, all_slots) or '') or {}).get('ship'),
                                   suit_left(j, sidecar, first, removed, all_slots)
                                   if (components.get((rows.get(str(j)) or {}).get('ship')) or {}).get('class') == SUIT else None) if s}
                   for j in all_slots}
    seats = helms(sidecar, removed, all_slots)
    for key in keys:
        k = int(key)
        row = rows.get(key) or {}
        if (out['slots'][key].get('late') and not row.get('ship')
                and not row.get('player') and not row.get('walking') and not aboard_of(sidecar, k)):
            still_late.append(k)
            hulls[key] = late_hull(k)
            continue
        ship, state = slot_state(k, sidecar, removed, out['mode'], all_slots)
        on_foot_or_aboard = bool(state['walking'] or aboard_of(sidecar, k))
        got = components.get(ship) if ship else None
        sits = seats.get(k)
        # The row's ship and the ship its saved player object sits in are one, for a slot seated in its own ship. Two that differ
        # (rows of two slots swapped) would give each pilot another's ship and cargo (an outside reading, issue #10, 16 Dec): the
        # save's own world says who sits where, so the row is not followed (refused until 25 Dec).
        if sits and sits != ship and (got or {}).get('class') != SUIT and _vessel((components.get(sits) or {}).get('class')) \
                and components[sits]['class'] != SUIT:
            state.update(row_ship=ship, throttle=None)
            ship, got = sits, components[sits]
        home = None
        if got is not None and got['class'] == SUIT:   # out in the spacesuit at the save: in it again, where it was
            home = suit_home(k, suit_ships(k, sidecar, removed, all_slots), first, components, {header['player']['ship'], *hulls.values()}, company_of(k, sidecar, out['mode']))
            state.update(suit=ship, home=home or '', throttle=None)   # the ship it left was not flown
        place = dict((places or {}).get(k) or {}) if on_foot_or_aboard and 'suit' not in state else None
        state['figure'] = (place or {}).pop('figure', None)
        room = components.get(place['room']) if place else None
        why = not_back_into(room)
        if not why:   # on foot at the save: in that room again, where it stood (or at that ship's post)
            state.update(foot=place, post=None)
        elif on_foot_or_aboard and 'suit' not in state and k >= 2 and k not in fresh:   # in its own ship's seat
            state.update(put_back=why, around=(room or {}).get('in'), post=None)
        # Destroyed before the save: X4 keeps the wreck for about 30 minutes, with its ID and its owner, and gives nobody its
        # controls (every PC would stop at its take). Or nothing is left of it: a player killed in the spacesuit has no ship until
        # the session makes one 300 steps later, and the row names the suit. A slot on foot is one without a ship. One that sat
        # in it, or never joined (its parked ship was shot while its player still loaded), gets its start's ship again, as after
        # a death.
        wreck = bool(got and got.get('wreck'))
        missing_ship = not ship or got is None or not _vessel(got['class']) or wreck
        company = company_of(k, sidecar, out['mode'])
        foreign_owner = not missing_ship and got['owner'] not in ('player', company, f'x4lan_player{k}')
        # Taken over by a faction of X4 or another player's company, under the player in its seat (boarded, or sold: X4 makes
        # player 1 stand up at that, the others stay seated in what is no longer theirs) or where it was parked, its player away
        # or never joined: as if it were destroyed, a new one. Player 1's own company: as before, they keep it (saves of one
        # company continued apart have such ships too).
        walks = on_foot_or_aboard and k not in fresh
        # They sat in it when it was sold, given away or taken over: another ship of their own first (main, 25 Dec)
        sat = foreign_owner and not walks and k not in fresh and bool(row.get('player') or state['player_saved'])
        # Player 1's company has it: k gave it to them, standing on foot (a seated player's ship cannot be given)
        given = not missing_ship and walks and got['owner'] == 'player' != company
        # In one company any player may fly any ship: another one sits in the ship this one left. Whoever sits in it keeps it.
        shared = not missing_ship and (ship == header['player']['ship'] or ship in hulls.values()
                                       or sits != ship and any(s == ship for j, s in seats.items() if j != k))
        if missing_ship or foreign_owner or given or shared:
            state.update(throttle=None)   # another ship than the one it was open in
            bad_owner = got['owner'] if foreign_owner or given else None
            # A player standing on foot (or at a post aboard another ship) can sell their active ship at an NPC wharf
            # (terran, boron; dismantled before save -> SAVE_SLOT ship=-), leaving
            # SAVE_SLOT pointing at a ship now owned by that NPC faction, already dismantled, or cleared ('-').
            # Recover via another ship of slot k's company, else a deterministic replacement hull via X4LAN_LateHulls
            # while keeping all saved inventory, library, missions, stories and on-foot position.
            # Or they gave it to another player (25 Dec): it stays with its new owner.
            # A slot that stands nowhere (seated, away, never joined, just dead) begins at the helm of a new one; one that sat
            # in a ship which is somebody else's now, at the helm of another of its company's when there is one (_another_ship).
            # NOTHING ELSE of a slot's ship refuses a save (main, 25 Dec: only what X4 itself could not load is refused).
            said = {'from': ship, 'owner': bad_owner, **({'wreck': True} if wreck else {}), **({'shared': True} if shared and not bad_owner else {}),
                    **({'away': True} if not row.get('player') and not state['player_saved'] else {})}
            if k >= 2:
                company_owners = {company}
                taken = {header['player']['ship'], *hulls.values()} | {s for j, ss in other_named.items() if j != k for s in ss}
                preferred = (first.get('hulls') or {}).get(key)
                pool = {sid: rec for sid, rec in components.items()
                        if sid not in taken and rec.get('class') in PILOTABLE_SHIPS
                        and rec.get('owner') in company_owners and rec.get('macro') and rec.get('sector') and not rec.get('wreck')}
                was = (got or {}).get('sector')
                if not walks:
                    pool = {}   # none of the company's other ships: a new one, begun at its helm
                    if sat and fallback_ships is not None:
                        own = fallback_ships(company_owners, taken) or {}
                        alt = _another_ship(own, was, seat=True, shared=any(company_of(j, sidecar, out['mode']) == company for j in [1, *all_slots] if j != k))
                        pool = {alt: own[alt]} if alt else {}
                    state.update(post=None)
                    for part in ('suit', 'home', 'foot'):
                        state.pop(part, None)
                elif not pool:
                    if fallback_ships is not None:
                        pool = fallback_ships(company_owners, taken) or {}
                    elif Path(save).is_file():
                        pool = _find_owned_ships(save, company_owners, taken)
                if pool:
                    alt = preferred if preferred in pool else _another_ship(pool, was)
                    ship, got = alt, pool[alt]
                    state['recovered'] = {**said, 'how': 'owned', 'ship': alt, **({} if walks else {'seat': True})}
                    missing_ship, foreign_owner = False, False
                elif replacement_hull is not None:
                    hull = replacement_hull(k, out['slots'][key])
                    if hull is not None:
                        hulls[key] = late_hull(k)
                        slot = out['slots'][key]
                        slot.update({'sector': hull['sector'], 'ship': hull['macro'], 'hull': hull, 'late': True,
                                     'kit': (first['slots'][key] or {}).get('kit') if k in fresh else None})
                        state['recovered'] = {**said, 'how': 'late_hull'}
                        replaced_late.append(k)
                        slots_state[key] = state
                        continue
        if missing_ship:
            if not ship:
                raise ContinueError(f'slot {k}: the milestone names no ship for it (' + ('on foot with no remaining owned ship' if on_foot_or_aboard
                                    else 'its player had just died' if row.get('player') else 'no SAVE_SLOT row and no saved player object')
                                    + ' and no replacement hull available)')
            raise ContinueError(f'slot {k}: ship {ship} was destroyed before the save (its wreck is still there)' if wreck else
                                f'slot {k}: ship {ship} is not a ship of the save ({got and got["class"]})')
        if foreign_owner:
            raise ContinueError(f"slot {k}: ship {ship} belongs to {got['owner']}, not to the players")
        if ship == header['player']['ship'] or ship in hulls.values():
            raise ContinueError(f'slot {k}: ship {ship} is another slot\'s too (two players in one ship cannot continue)')
        hulls[key] = ship
        slot = out['slots'][key]
        slot.update({'sector': got['sector'], 'ship': (components[home] if home else got)['macro'], 'kit': None})
        if k in fresh:   # its start's kit is given at a handover (the probe's join_money, kit_inventory): it never had one
            slot['kit'] = (first['slots'][key] or {}).get('kit')
        slots_state[key] = state
    for state in slots_state.values():   # travel mode only at the helm of the ship it flew: not in a new one, nor another of theirs
        if state.get('throttle') is None or 'suit' in state or any(state.get(part) for part in ('walking', 'foot', 'post')):
            state.pop('travel', None)
    block = {'format': milestones.CONTINUE_FORMAT, 'name': sidecar['name'], 'kind': sidecar.get('kind', 'milestone'),
             'story': sidecar.get('story'), 'milestone': sidecar.get('milestone'), 'slot': sidecar.get('slot'),
             'title': sidecar.get('title'), 'tick': sidecar['tick'],
             'from': {'file': Path(sidecar.get('file') or '').name, 'sha256': sidecar['sha256']},
             'slots': {k: {**{part: v[part] for part in ('inventory', 'blueprints', 'research', 'prices', 'memory', 'active', 'post', 'throttle', 'travel', 'foot',
                                                               'put_back') if v.get(part) is not None},
                           **({'suit': v['home']} if 'suit' in v else {})}
                       for k, v in slots_state.items()}}
    keep_late = set(still_late) | set(replaced_late)
    for key in keys:   # a new player of the session before (its 'late' slot) is an ordinary slot of this save now
        if int(key) not in keep_late:
            out['slots'][key].pop('late', None)
            out['slots'][key].pop('hull', None)
    out.pop('late_slot1', None)
    if replaced_late:
        out['late_slots'] = sorted(replaced_late)
    else:
        out.pop('late_slots', None)
    if still_late:
        block['late'] = still_late
    fresh = [k for k in fresh if k not in still_late]   # new again, its hull and story made as at the first try: not twice
    if fresh:   # never joined: no story of its own begun yet (it begins at its handover, as a new player's)
        block['fresh'] = fresh
    milestones.check_continue(block)
    out.update({'snapshot': {'path': str(Path(save).resolve()), 'sha256': save_sha or sha256(save),
                             'bytes': save_bytes if save_bytes is not None else Path(save).stat().st_size},
                'seed': header.get('seed'), 'build': header.get('build'), 'player_ship': header['player']['ship'],
                'player_macro': header['player']['macro'], 'player_sector': header['player']['sector'], 'fixture': [],
                'fixture_form': 'none', 'hulls': hulls, 'continue': block, 'saved_game': saved_game_of(sidecar)})
    if header['player'].get('shipless'):
        out['shipless'] = True
    else:
        out.pop('shipless', None)
    return out, slots_state


# New players of a continued game (add-player, 9 Dec: "can a third player join a 2 player save?"). A save of N players is
# continued by N+k (at most 8): slots N+1..N+k are LATE slots. The save has no ship for them, so every PC makes each one's
# hull at the same early tick of the session (the generated MD of native_gate_session_start.late_hulls_md: the start's own
# ship and loadout at the start's place, a fixed seed, no safe-position search, as the capture makes a fresh game's hulls)
# and the gate seats the slot in it at the take (gate.pilot_slot_made: the respawn's form of a ship without a saved ID).
# Until then the session names the hull by a placeholder saved ID that no save holds (late_hull). The first save of that
# session records the late slot like every other (its SAVE_SLOT row names the hull), so the next continue is an ordinary one.
LATE_HULL_BASE = 0x7f4c415445000000   # 'LATE' in the high bytes, the slot in the low one; X4's saved IDs lie far below
PLAYERS_MAX = 8
# A new player in coop joins the company as it is: its start's money and inventory only. Its standings, research, blueprints
# and map knowledge are the company's (the save's), which the start's would overwrite or add to.
COOP_LATE_OMIT = ('reputation', 'research', 'blueprints', 'known')


def late_hull(k):
    """The placeholder saved ID of late slot k's hull (16 hex digits)."""
    return f'{LATE_HULL_BASE + int(k):016x}'


def is_late_hull(saved):
    try:
        value = int(str(saved), 16)
    except ValueError:
        return False
    return LATE_HULL_BASE < value <= LATE_HULL_BASE + PLAYERS_MAX


def pool_factions(save):
    """The pool factions (x4lan_player<k>) a save has: {k}.

    Handles any attribute order (e.g. `<faction active="1" known="1" id="x4lan_player3">`), single or double quotes,
    and tags spanning multiple lines."""
    found = set()
    pattern = re.compile(rb'<faction\b[^>]*\bid=["\']x4lan_player([1-8])["\']')
    pending = b''
    with gz_lines(save) as source:
        for line in source:
            if pending:
                pending += b' ' + line.strip()
                if b'>' in line:
                    found.update(int(m.group(1)) for m in pattern.finditer(pending))
                    pending = b''
                continue
            if b'<faction' in line:
                if b'>' not in line:
                    pending = line.strip()
                elif b'x4lan_player' in line:
                    found.update(int(m.group(1)) for m in pattern.finditer(line))
    return found


ADD_SEATS = ('player {k} was {where} at this save. Save once with everybody in the seat of their own ship, then add the DLC: '
             'a player who is away while it is added begins in that seat')


def add_refusal(save, sidecar, names, states=None):
    """Why the DLCs `names` are not added to the game of `save` (game.ADD_FILE; None: they are). The players 2..N are away
    while player 1's X4 takes them in, and an away player's place is their own ship's seat: a room, a post aboard another ship
    or the spacesuit would be lost with the save made then. So only a save in which everybody sat there is taken, player 1
    too (one rule to say and to keep). states: continue_session's, once they are known (only they say the spacesuit)."""
    from . import game as x4game
    why = x4game.add_refusal(save, names) if states is None else None
    for k in range(1, int(sidecar['session']['players']) + 1):
        row = (sidecar.get('slots') or {}).get(str(k))
        where = ('somewhere the save does not say' if not row else 'on foot' if row.get('walking') else
                 "aboard another player's ship" if aboard_of(sidecar, k) else
                 'out in the spacesuit' if ((states or {}).get(str(k)) or {}).get('suit') else None)
        if why is None and where:
            why = ADD_SEATS.format(k=k, where=where)
    return why


def open_refusal(saved_players, players, opened, fresh=()):
    """Why `opened` cannot be joined while the continued game runs (None: it can). Any slot 2..players (11 Dec, flexible
    player count): new players' slots, the save's slots that were open and never joined (`fresh`: never_joined), and a
    returning player's slot: absent at the start, its ship in the save, its inventory, library and missions given back at
    its handover (the continue block's slots state, as for every slot). Slot 1 is X4's own player and loads with the
    session (the join path never takes it)."""
    if not opened:
        return None
    top = players or saved_players
    if 1 in set(opened):
        return '--open: player 1 loads with the session (X4\'s own player cannot join while the game runs)'
    if not set(opened) <= set(range(2, top + 1)):
        return f"--open: slots 2..{top} can join while the game runs, not {', '.join(map(str, sorted(opened)))}"
    return None


def late_refusal(saved_players, players, mode='coop', pools=None, fewest=None):
    """Why a save of saved_players cannot be continued by `players` (None: it can). pools: the save's pool factions
    (factions mode only). fewest: the players it had in play (played_players: fewer when drop-in slots nobody joined are
    left out), saved_players by default."""
    fewest = saved_players if fewest is None else fewest
    if type(players) is not int or players < fewest:
        return f'this game has {fewest} players: it can be continued by {fewest} to {PLAYERS_MAX} players, not {players}'
    if players > PLAYERS_MAX:
        return f'a game holds at most {PLAYERS_MAX} players'
    if mode == 'factions' and players > saved_players:
        missing = [k for k in range(saved_players + 1, players + 1) if k not in (pools or set())]
        if missing:
            return (f"this save has no company for player {missing[0]} (x4lan_player{missing[0]}): a factions game made before "
                    'such companies were in every save cannot take new players')
    return None


def start_catalog(log=print, root=None, install=None):
    """The stock starts of this PC's game (the new players' starts are read from them): root, its unpacked game data, else
    game_data_root (install: the X4 folder the start found)."""
    from . import game
    _, _, _, session_start = tools()
    why = []
    root = Path(root) if root else game_data_root(log, install, why=why)
    if root is None:
        raise no_game_data(why[0] if why else (NO_X4_TEXT, NO_X4_HELP))
    return session_start.gamestarts.Catalog(root, root, tuple(game.extra_folders()))


def game_start_for_new(first, catalog):
    """The game's own start for its new players: the session's base start, or, when that start gives no player a copy of
    it (a galaxy start, a game mod's own: hoststarts.py, the host's alone), the start its slot 2 took."""
    _, _, _, session_start = tools()
    base = first['base_start']
    try:
        rec = catalog.record(base)
        copyable = not session_start.gamestarts.per_player_refusal(rec, world=True, galaxy=session_start.gamestarts.galaxy_of(rec))
    except session_start.gamestarts.CatalogError:
        copyable = False
    second = ((first.get('slots') or {}).get('2') or {}).get('gamestart') if isinstance(first.get('slots'), dict) else None
    return base if copyable or not second else second


def top_up_libraries(session, catalog, log=print):
    """A continued factions session: each slot 2..N's saved library (the continue block's blueprints / research) gets
    what X4 gives a new player on that slot's start and it lacks: the start's own <player> lists and X4's defaults for a
    new game (gamestarts Catalog.defaults). Games made before 0.27.2 gave players 2..N the start's lists without the
    defaults (X4 gives them to its own player alone), so their companies missed modules player 1 can build. Only adds,
    never takes anything away; a library that has them already is left as it is (a game continued again adds nothing).
    Coop: nothing (one shared library, X4's player's, in the save). Returns {slot: {'blueprints': [...], 'research':
    [...]}} of what was added."""
    _, _, _, session_start = tools()
    gs = session_start.gamestarts
    block = session.get('continue') or {}
    if session.get('mode') != 'factions' or not isinstance(block.get('slots'), dict):
        return {}
    added = {}
    for key in sorted(block['slots'], key=int):
        if int(key) < 2:
            continue
        slot = (session.get('slots') or {}).get(key) or {}
        start = slot.get('gamestart') or session.get('base_start')
        try:
            player = catalog.record(start).get('player') or {}
            defaults = catalog.defaults(start) if callable(getattr(catalog, 'defaults', None)) else {}
        except gs.CatalogError:
            log(f'slot {key}: start {start} is not in this PC\'s game data: its library is continued as saved')
            continue
        saved = block['slots'][key]
        got = {}
        for part in ('blueprints', 'research'):
            have = list(saved.get(part) or [])
            missing = sorted((set(player.get(part) or ()) | set(defaults.get(part) or ())) - set(have))
            if missing:
                saved[part] = sorted(set(have) | set(missing))
                got[part] = missing
        if got:
            added[int(key)] = got
            log(f"slot {key}: its company's library gets what a new player on {start} has and it lacked: "
                + '; '.join(f"{len(v)} {part} ({', '.join(v)})" for part, v in sorted(got.items())))
    return added


def hq_plots(session, catalog, log=print, environ=None):
    """A continued own-companies session: each slot 2..N whose start comes with the headquarters (its story states) and
    that has no copy of the headquarters plot yet gets its own (session_start.hq_plot, ON BY DEFAULT; X4LS_HQ_PLOTS=0
    leaves the session as saved), begun in this session in that slot's scope (the continue block's 'new_plots': the
    probe begins only those of a slot that played before; its other stories run on from the save). Games made before
    19 Dec ran the plot for player 1 alone: player 2's headquarters had no office, no lab and no mentor.
    And a slot 2..N with a Terran start in a game of a Terran start, whose one Terran way to the headquarters is under way or
    still to come: its own copy too, told so (plot_copies.own_hq_entry), which starts nothing and waits: that way's end
    then hands the station to the company of the player who flew it (games made before 27 Dec gave it to player 1's).
    One shared company: shared_plots. Changed in place; returns {slot: [copy, ...]} of what was added."""
    _, _, _, session_start = tools()
    env = os.environ if environ is None else environ
    block = session.get('continue') or {}
    if env.get('X4LS_HQ_PLOTS', '1') == '0' or not isinstance(session.get('slots'), dict):
        return {}
    if session.get('mode') != 'factions':
        added = shared_plots(session, catalog, log, environ)
        for k, made in shared_way(session, catalog, log, environ).items():
            added[k] = added.get(k, []) + made
        return added
    added, waits = {}, set()
    copies = session_start.plot_copies
    begins = session_start.way_data(catalog)[0]
    anew = places_without_copies(session)   # theirs come under names of their own (give_missing_copies): these were begun at the first Start
    for key in sorted(session['slots'], key=int):
        if int(key) < 2 or int(key) in anew:
            continue
        slot = session['slots'][key]
        start = slot.get('gamestart') or session.get('base_start')
        have = [e.get('script') for e in slot.get('plots') or [] if isinstance(e, dict)]
        try:
            e = session_start.hq_plot(catalog, start, int(key), session['mode'], have)
            if (e is None and start in begins and session.get('base_start') in begins and
                    copies.PLOTS[copies.HQ]['script'] not in have and
                    any(isinstance(p, dict) and p.get('id') == copies.STORY for p in slot.get('plots') or [])):
                e = copies.own_hq_entry(int(key), catalog.scripts, session_start.identity.pool(int(key)), start,
                                        session_start.start_states(catalog, start), terran=True)
                if e is not None:
                    waits.add(int(key))
        except (session_start.SessionError, copies.PlotError) as error:
            log(f'slot {key}: the headquarters plot is not given as its own copy ({error})')
            continue
        if e is None:
            continue
        slot['plots'] = list(slot.get('plots') or []) + [e]
        added[int(key)] = [e['copy']]
    if added:
        late = set(block.get('late') or ()) | set(block.get('fresh') or ())
        new = sorted([k, c] for k, made in added.items() if k not in late for c in made)
        if new:
            block['new_plots'] = sorted((block.get('new_plots') or []) + new)
        for k, made in sorted(added.items()):
            if k in waits:
                log(f"slot {k}: a Terran start in a company of its own: the headquarters plot is its own ({', '.join(made)}) and "
                    'waits: the station at the end of the Terran way goes to the company of the player who flew it')
                continue
            log(f"slot {k}: its start comes with the headquarters: the headquarters plot is its own ({', '.join(made)}): the "
                "office, Boso Ta's lab and its mentor in its company's headquarters, begun in this session")
    return added


def shared_plots_missing(session, environ=None):
    """Whether a continued session of one shared company was saved before its players had the usual way to a headquarters each."""
    _, _, _, session_start = tools()
    script, block = session_start.plot_copies.PLOTS[session_start.plot_copies.HQ]['script'], session.get('continue') or {}
    comers = set(block.get('late') or ()) | set(block.get('fresh') or ())
    slots = session.get('slots')
    return (session.get('mode') != 'factions' and (os.environ if environ is None else environ).get('X4LS_HQ_PLOTS', '1') != '0'
            and isinstance(slots, dict) and bool(slots) and not session.get('template') and not session.get('own_plots') and not any(
                e.get('script') == script for key in slots if int(key) not in comers for e in slots[key].get('plots') or [] if isinstance(e, dict)))


def shared_plots(session, catalog, log=print, environ=None):
    """A continued session of one shared company saved before every player had the usual way to a headquarters (owner, 27 Dec):
    each player gets it now as a copy of their own, player 1's in 'own_plots', begun in this session (plot_copies.shared_hq_entry;
    X4's own script, half played or ended, stays whose it is, and the copy of that player leaves at once: X4LAN_Sleep and
    X4LAN_HolderTold in native_gate_hq_usual_way.xml look at the running game, the launcher does not guess). A base start that
    comes with a headquarters: player 1 has theirs, as in a new game. Nothing when this game data has no such script, for a
    template, and once the copies are there. Changed in place; returns {slot: [copy, ...]}."""
    _, _, _, session_start = tools()
    copies = session_start.plot_copies
    script, block = copies.PLOTS[copies.HQ]['script'], session.get('continue') or {}
    comers = set(block.get('late') or ()) | set(block.get('fresh') or ())
    if not shared_plots_missing(session, environ) or getattr(catalog, 'scripts', None) is None:
        return {}
    begins, base, added = session_start.way_data(catalog)[0], session.get('base_start'), {}
    try:
        for key in sorted(session['slots'], key=int):
            slot = session['slots'][key]
            if int(key) < 2 or any(isinstance(e, dict) and e.get('script') == script for e in slot.get('plots') or []):
                continue
            e = copies.shared_hq_entry(int(key), catalog.scripts, (slot.get('gamestart') or base) in begins)
            if e is not None:
                added[int(key)] = e
        if added and not copies.hq_start(session_start.start_states(catalog, base)):
            added[1] = copies.shared_hq_entry(1, catalog.scripts, base in begins)
    except copies.PlotError as error:
        log(f'the usual way to a headquarters is not given to every player ({error})')
        return {}
    for k, e in sorted(added.items()):
        if k == 1:
            session['own_plots'] = [e]
        else:
            session['slots'][str(k)]['plots'] = list(session['slots'][str(k)].get('plots') or []) + [e]
    new = sorted([k, e['copy']] for k, e in added.items() if k not in comers)
    if new:
        block['new_plots'] = sorted((block.get('new_plots') or []) + new)
    if added:
        log(f"players {', '.join(map(str, sorted(added)))}: X4's usual way to a headquarters is each one's own from now on: the company "
            'gets every station that is played for; a way already begun stays with the player who plays it')
    return {k: [e['copy']] for k, e in sorted(added.items())}


def _way_waits(session, environ=None):
    """The slots of a continued session of one shared company that was saved before a player had the Terran way as their own: those
    whose copy of the headquarters plot waits for that way (native_gate_plot_copies.carried_entries); player 1 as 1."""
    _, _, _, session_start = tools()
    copies, block = session_start.plot_copies, session.get('continue') or {}
    comers = set(block.get('late') or ()) | set(block.get('fresh') or ())
    if (session.get('mode') == 'factions' or (os.environ if environ is None else environ).get('X4LS_HQ_PLOTS', '1') == '0' or
            session.get('template') or not isinstance(session.get('slots'), dict)):
        return []
    of = {1: session.get('own_plots') or [], **{int(k): v.get('plots') or [] for k, v in session['slots'].items() if int(k) > 1}}
    out = []
    for k, entries in sorted(of.items()):
        entries = [e for e in entries if isinstance(e, dict)]
        if (k not in comers and not any(e.get('id') == copies.TERRAN_WAY for e in entries) and
                any(e.get('id') == copies.HQ and e.get('shares') is True and copies.HQ_TERRAN in (e.get('before') or ()) for e in entries) and
                (k == 1 or any(e.get('id') == copies.STORY for e in entries))):
            out.append(k)
    return out


def shared_way(session, catalog, log=print, environ=None):
    """A continued session of one shared company saved before every player had the Terran way as their own: each player whose start
    names that way gets a copy of it with a ship and a station of their own, begun in this session; the running game says whether
    they still want one (native_gate_plot_copies.way_wanted: X4's own script stays with the player who has it). The copies as the
    save names them stay beside them ('plots_before', player 1's 'own_plots_before'): saves.for_older. Nothing when this game data
    has no such script or one of another shape. Changed in place; returns {slot: [copy]}."""
    _, _, _, session_start = tools()
    copies, waits = session_start.plot_copies, _way_waits(session, environ)
    begins, station, _ = session_start.way_data(catalog) if waits else ((), None, None)
    if not waits or not station or getattr(catalog, 'scripts', None) is None:
        return {}
    made, base, block = {}, session.get('base_start'), session.get('continue') or {}
    try:
        for k in waits:
            start = base if k == 1 else session['slots'][str(k)].get('gamestart') or base
            old = session['own_plots'] if k == 1 else session['slots'][str(k)]['plots']
            entries = copies.carried_entries(old, k, start, catalog.scripts) if start in begins else None
            if entries is not None:
                made[k] = entries
    except copies.PlotError as error:
        log(f'the Terran way to a headquarters stays one for the whole company ({error})')
        return {}
    for k, entries in made.items():
        if k == 1:
            session['own_plots_before'], session['own_plots'] = session['own_plots'], entries
        else:
            slot = session['slots'][str(k)]
            slot['plots_before'], slot['plots'] = slot['plots'], entries
    if made:
        block['new_plots'] = sorted((block.get('new_plots') or []) + [[k, entries[-1]['copy']] for k, entries in made.items()])
        log(f"players {', '.join(map(str, made))}: the Terran way to a headquarters is each one's own from now on, with a ship and a "
            'station of their own; the player who has the ship already keeps it')
    return {k: [entries[-1]['copy']] for k, entries in made.items()}


def late_spec(catalog, base, start, players, mode):
    """The slots of a session begun with `base` whose slots 2..players each take `start` as the new players of a continued
    game do: the ship-only form, in coop without the parts the company keeps. ContinueError says why a new player cannot
    take it. This is the one check of such a start: late_slots makes the new players by it, and the Continue page greys
    every start it refuses, with its words (hoststarts.new_player_refusal). A start without a spot in space (docked, on foot
    with a ship of its own, a sector alone) keeps its hull's 'near': X4 finds the free place (late_place)."""
    _, _, _, session_start = tools()
    gs = session_start.gamestarts
    keys = list(range(2, players + 1))
    omit = {k: ['world'] + (list(COOP_LATE_OMIT) if mode == 'coop' else []) for k in keys}
    try:
        story = keys if gs.template(catalog, start, world=True, galaxy=gs.galaxy_of(catalog.record(base))).get('story') else ()
        return session_start.build_spec(catalog, base, players, mode, {k: start for k in keys}, omit, story=story)['slots']
    except (session_start.SessionError, gs.CatalogError) as error:
        raise ContinueError(f'new players cannot start with {start}: {error}') from None


def late_slots(first, players, start, catalog):
    """{slot: session slot} of late slots first['players']+1..players: the start's own ship, place, loadout and kit as in a
    fresh game of that start (session_start.build_spec, ship-only form), offset along x by the slot as if every slot 2..N
    took that start (no hull lands on a place an earlier slot's start hull had); in coop without the parts the company
    keeps (COOP_LATE_OMIT). A start with a story of the stock shape gives each its own copy (GS_<start>_P<k>), begun at
    the session's start. Each entry carries 'late': True. start: one start for every new player, or {slot: start} (each
    new player its own; a slot not named: the game's own start), e.g. a different one per open slot, which a joiner then
    picks by its start (x4ls join --start)."""
    n, mode = int(first['players']), first['mode']
    new = list(range(n + 1, players + 1))
    own = game_start_for_new(first, catalog)
    if isinstance(start, dict):
        if set(start) - set(new):
            raise ContinueError(f"--new-start names slot(s) {', '.join(map(str, sorted(set(start) - set(new))))}: the new players "
                                f"are {', '.join(map(str, new))}")
        starts = {k: start.get(k) or own for k in new}
    else:
        starts = {k: start or own for k in new}
    # each start's slots as if every slot took it (each hull apart as before)
    specs = {one: late_spec(catalog, first['base_start'], one, players, mode) for one in sorted(set(starts.values()))}
    out = {}
    for k in new:
        v = specs[starts[k]][str(k)]
        out[str(k)] = {'gamestart': v['gamestart'], 'class': v['class'], 'sector': v['hull']['sector'], 'ship': v['hull']['macro'],
                       'world_omitted': v.get('world_omitted', []), 'story': v.get('story'), 'plots': v.get('plots') or [],
                       'kit': v['kit'], 'hull': v['hull'], 'late': True, **({'plots_before': v['plots_before']} if v.get('plots_before') else {})}
    return out


def add_late(session, players, start, catalog, pools=None, log=print):
    """The continued session with its late slots (changed in place): players, slots, placeholder hulls, the continue block's
    'late' list. Refused as late_refusal says."""
    n = int(session['players'])
    why = late_refusal(n, players, session['mode'], pools)
    if why:
        raise ContinueError(why)
    if players == n:
        return session
    added = late_slots(session, players, start, catalog)
    session['players'] = players
    for key, slot in added.items():
        session['slots'][key] = slot
        session['hulls'][key] = late_hull(key)
    session['continue']['late'] = sorted(int(k) for k in added)
    for key, slot in sorted(added.items(), key=lambda kv: int(kv[0])):
        hull = slot['hull']
        log(f"slot {key}: a new player: {slot['gamestart']} in {hull['macro']} at {hull['zone'] or hull['sector']} "
            f"({hull['x']}, {hull['y']}, {hull['z']}), money {slot['kit']['money']}"
            + (f", own story {', '.join(e['copy'] for e in slot['plots'])}" if slot['plots'] else ''))
    return session


def chosen_copies(session, k, sid, catalog, picked=True, headquarters=None, log=print):
    """The slot fields 'plots', 'plots_before' and 'turn' of place k of a continued game, whose player begins with the start `sid`
    there: the same copies a new game gives (session_start.build_spec): the start's own story with the plots behind it (picked:
    a start of the game's own; a player's own custom start has none), and the usual way to a headquarters. They are another turn
    of that place (plot_copies.suffix): the save holds the steps of the copies the place had, begun at the first Start whether
    somebody sat there or not, and under their names a story would go on where those stand, or never begin.
    headquarters(k): whether that player's own company has a headquarters in the save. It stays the company's, with the copy
    that made it, and there is no second way to one. What this PC's game data cannot make is said and left out: nobody is kept
    from a game by it."""
    _, _, _, session_start = tools()
    copies, before, mode = session_start.plot_copies, session['slots'].get(str(k)) or {}, session['mode']
    had = [e for e in before.get('plots') or [] if isinstance(e, dict)]
    turn = 1 + max(int(v.get('turn') or 0) for v in [before, *had])
    has = mode == 'factions' and headquarters is not None and bool(headquarters(k))
    kept = [e for e in had if e.get('script') == copies.PLOTS[copies.HQ]['script']] if has else []
    if getattr(catalog, 'scripts', None) is None:
        return {'plots': kept, 'plots_before': kept, 'turn': turn}
    try:
        kept = [copies.alone_entry(e, catalog.scripts) for e in kept]
    except copies.PlotError as error:
        log(f"slot {k}: its company's headquarters stays, the story of it does not go on: {error}")
        kept = []
    parts = ['world'] + (list(COOP_LATE_OMIT) if mode == 'coop' else []) + ([copies.HQ, copies.TERRAN_WAY] if has else [])
    try:
        spec = session_start.build_spec(catalog, session['base_start'], int(session['players']), mode, {k: sid}, {k: parts},
                                        story_if=(k,) if picked else (), turns={k: turn})
    except (session_start.SessionError, session_start.gamestarts.CatalogError, copies.PlotError) as error:
        log(f'slot {k}: its start begins without its story: {error}')
        spec = {'slots': {str(k): {}}}
    for one in spec.get('left_out') or ():
        if one.get('slot') == k:
            log(f"slot {k}: begins without {session_start.LEFT_OUT.get(one['what'], one['what'])}: {one['why']}")
    made = spec['slots'][str(k)].get('plots') or []
    return {'plots': made + kept, 'plots_before': [e for e in kept if not e.get('turn')], 'turn': turn}


def places_without_copies(session):
    """The places of a continued game whose player chose a start when the running game was loaded again, before such a place got
    its start's copies (until 31 Dec): none of its own, while the others have theirs."""
    slots, block = session.get('slots'), session.get('continue') or {}
    comers = set(block.get('late') or ()) | set(block.get('fresh') or ())
    if not isinstance(slots, dict) or session.get('template') or not (
            session.get('own_plots') or any(isinstance(v, dict) and v.get('plots') for v in slots.values())):
        return []
    return [int(k) for k in sorted(slots, key=int) if int(k) >= 2 and int(k) not in comers and not slots[k].get('plots')
            and not slots[k].get('story') and slots[k].get('gamestart') and str(k) not in (session.get('cards') or {})]


def give_missing_copies(session, catalog, headquarters=None, log=print):
    """Those places get them now, begun in this session (the continue block's 'new_plots'). Changed in place."""
    given = {}
    for k in places_without_copies(session):
        slot, block = session['slots'][str(k)], session['continue']
        found = chosen_copies(session, k, slot['gamestart'], catalog, True, headquarters, log)
        if not found['plots']:
            continue
        slot.update(found)
        given[k] = [e['copy'] for e in found['plots']]
        block['new_plots'] = sorted((block.get('new_plots') or []) + [[k, copy] for copy in given[k]])
        log(f"slot {k}: joined a running game with {slot['gamestart']} and got no story then: it begins now ({', '.join(given[k])})")
    return given


HEADQUARTERS_LINE = re.compile(rb'<component class="station" macro="station_pla_headquarters_base_01_macro"[^>]*>')


def with_headquarters(save, owners):
    """Which of these companies own a headquarters in the save."""
    found = set()
    for block in tools_lines().blocks(save):
        for m in HEADQUARTERS_LINE.finditer(block):
            a = _attrs(m.group(0))
            if a.get('owner') in owners and a.get('state') != 'wreck':
                found.add(a['owner'])
    return found


def apply_continue_starts(session, slot_cards, slot_starts, catalog, card_rules=None, install=None, macros=None, headquarters=None, log=print):
    """Apply player-chosen custom start cards (`slot_cards`: {slot: card dict or path}) and/or stock start picks
    (`slot_starts`: {slot: gamestart id}) onto a continued session (changed in place) for ANY slot 1..players.
    Each affected slot spawns fresh in its chosen ship/loadout/location/kit at session start via X4LAN_LateHulls,
    while every untouched slot keeps its exact saved ship and progress. Its start's story begins with it (chosen_copies;
    headquarters: see there)."""
    from . import customstarts, game as x4game
    _, _, _, session_start = tools()
    gs = session_start.gamestarts
    identity = session_start.identity
    players = int(session['players'])
    mode = session['mode']
    rules = dict({'cards': True, 'creative': True, 'budget': None, 'relations': True, 'relation_points': None},
                 **(card_rules or {}))
    cards_in = {int(k): v for k, v in (slot_cards or {}).items() if v is not None}
    starts_in = {int(k): str(v) for k, v in (slot_starts or {}).items() if v}
    for k in sorted(set(cards_in) | set(starts_in)):
        if not 1 <= k <= players:
            raise ContinueError(f'slot {k}: custom start is for slots 1..{players}')
    galaxy = gs.galaxy_of(catalog.record(session['base_start']))
    resolved_cards = {}
    card_sids = {}
    if cards_in:
        wares = customstarts.library_wares(catalog.libraries, catalog.extra, gs.extensions, gs.parse)
        price, by_macro = customstarts.prices(wares)
        if macros is None:
            macros = customstarts.catalog_macros(install or x4game.find_install())
        factors = customstarts.relation_factors(catalog.starts.get('custom_budgeted'))
        session_cards = dict(session.get('cards') or {})
        for k, raw in sorted(cards_in.items()):
            try:
                card = customstarts.check_card(raw) if isinstance(raw, dict) else customstarts.load_card(raw)
                sent = card['sha256']
                card = customstarts.with_base_ship(card, catalog.starts.get(card['base']))
            except (customstarts.CardError, OSError, ValueError) as error:
                raise ContinueError(f'the custom start of player {k}: {error}') from None
            why = (customstarts.content_refusal(card, k, macros, set(wares), catalog.extra)
                   or customstarts.rules_refusal(card, k, rules, price, by_macro, factors))
            if why:
                raise ContinueError(why)
            sid = customstarts.add_to_catalog(catalog, k, card, gs.describe, galaxy)
            resolved_cards[k] = card
            card_sids[k] = sid
            session_cards[str(k)] = {
                'start': sid, 'name': card['name'], 'base': card['base'], 'sha256': card['sha256'], 'sent': sent,
                'value': customstarts.card_value(card, price, by_macro),
            }
        session['cards'] = session_cards
    used = {}
    late_set = set(int(k) for k in (session['continue'].get('late') or ()))
    for k in sorted(set(resolved_cards) | set(starts_in)):
        is_card = k in resolved_cards
        sid = card_sids[k] if is_card else starts_in[k]
        try:
            tpl = gs.template(catalog, sid, world=True, galaxy=galaxy)
        except gs.CatalogError as error:
            raise ContinueError(f'slot {k}: {error}') from None
        place = tpl['place']
        n = used.get(sid, 0)
        used[sid] = n + 1
        hull = dict(tpl['ship'], zone=place['zone'], sector=place['sector'], **late_place(place, n),
                    yaw=place['yaw'], seed=session_start.HULL_SEED + k, pilot=False)
        try:
            session_start._check_hull(hull, k)
        except session_start.SessionError as error:
            raise ContinueError(str(error)) from None
        if k == 1:
            allow_rel = mode == 'factions' and (not is_card or rules.get('relations', True) is not False)
            rep = ([{'faction': fac, 'value': int(round(val * identity.VALUE_SCALE))}
                    for fac, val in sorted((tpl.get('reputation') or {}).items())] if allow_rel else [])
            inv = [{'ware': w, 'amount': int(a)} for w, a in sorted((tpl.get('inventory') or {}).items()) if int(a) > 0]
            bps = sorted(set(tpl.get('blueprints') or ())) if (mode == 'factions' or is_card) else []
            slot1 = {
                'gamestart': sid, 'hull': hull,
                'money': int(tpl.get('money') or 0),
                'inventory': inv,
                'blueprints': bps,
                'reputation': rep,
            }
            session['player_ship'] = late_hull(1)
            session['player_macro'] = hull['macro']
            session['player_sector'] = hull['sector']
            session['late_slot1'] = slot1
            late_set.add(1)
            label = f"'{resolved_cards[k]['name']}'" if is_card else sid
            log(f"slot 1: chosen start {label} in {hull['macro']} at {hull['zone'] or hull['sector']} "
                f"({hull['x']}, {hull['y']}, {hull['z']}), money {slot1['money']}")
            continue
        omit = []
        if mode == 'coop':
            omit = ['reputation', 'research', 'known'] if is_card else list(COOP_LATE_OMIT)
        elif is_card:
            note = customstarts.relations_note(resolved_cards[k], k, mode, rules)
            if note:
                log(note)
                omit.append('reputation')
        try:
            kit = gs.slot_kit(tpl, mode, k, omit, defaults=session_start.start_defaults(catalog, sid, mode))
        except gs.CatalogError as error:
            raise ContinueError(f'slot {k}: {error}') from None
        story = chosen_copies(session, k, sid, catalog, not is_card, headquarters, log)
        session['slots'][str(k)] = {
            'gamestart': sid, 'class': tpl['class'], 'sector': hull['sector'], 'ship': hull['macro'],
            'world_omitted': tpl.get('world_omitted', []), 'story': None, **story,
            'kit': kit, 'hull': hull, 'late': True,
        }
        session['hulls'][str(k)] = late_hull(k)
        session['continue']['slots'].pop(str(k), None)
        if session['continue'].get('fresh'):
            fresh = [j for j in session['continue']['fresh'] if int(j) != k]
            if fresh:
                session['continue']['fresh'] = fresh
            else:
                session['continue'].pop('fresh', None)
        if session.get('late_slots'):
            kept_late = [j for j in session['late_slots'] if int(j) != k]
            if kept_late:
                session['late_slots'] = kept_late
            else:
                session.pop('late_slots', None)
        late_set.add(k)
        label = f"'{resolved_cards[k]['name']}'" if is_card else sid
        log(f"slot {k}: chosen start {label} in {hull['macro']} at {hull['zone'] or hull['sector']} "
            f"({hull['x']}, {hull['y']}, {hull['z']}), money {kit['money']}"
            + (f", own story {', '.join(e['copy'] for e in story['plots'])}" if story['plots'] else ''))
    if late_set:
        session['continue']['late'] = sorted(late_set)
    return session


NO_X4_TEXT = f"the new players' start is read from X4's own files, and {MOD_NAME} cannot find X4 on this PC"
NO_X4_HELP = (f'Start {MOD_NAME} from its icon: it finds X4, or asks for its folder ("Choose the X4 folder"). '
              'Then continue the game again.')
UNREADABLE_TEXT = "the new players' start is read from X4's own files, and they could not be read"
UNREADABLE_HELP = ("Let Steam check X4's files (X4 in the Steam library: Properties, Installed Files, Verify), then "
                   'continue the game again; or continue it without new players.')


def game_data_root(log=print, install=None, cache=None, why=None):
    """This PC's unpacked game data (the new players' starts, the story copies, the scripts of the repoint): the tree the
    launcher unpacked for this PC's X4 (gamedata.unpack: <cache>/<key of the X4's catalogs>, the same tree the host
    starts and the clients' story copies use; when it is in place only the catalogs' sizes and times are read, nothing
    is unpacked again), unpacked once when there is none yet. install: the X4 folder the start found (the lobby's or the
    helper's, passed down); without it the launcher's finder (game.find_install: Steam's libraries, then the folder the
    player chose). With no X4 found or its files unreadable: the tree unpacked before in the cache (the fullest,
    gamedata.current). A cache folder that is one tree itself (X4LS_GAMEDATA naming a tree, the flat layout of 0.25.2)
    is taken as it is. None: no game data at all; why (a list) then gets (reason, what the player can do)."""
    from . import game, gamedata
    cache = Path(cache) if cache else gamedata.default_cache()
    if (cache / gamedata.STAMP).is_file():
        return cache
    problem, error = (NO_X4_TEXT, NO_X4_HELP), None
    try:
        install = Path(install) if install else game.find_install()
    except SystemExit as missing:
        install, error = None, missing
    if install is not None:
        try:
            return gamedata.unpack(install, cache, log=log)
        except (SystemExit, OSError, ValueError) as unreadable:
            problem, error = (f'{UNREADABLE_TEXT} ({install})', UNREADABLE_HELP), unreadable
    tree = gamedata.current(cache)
    if (tree / gamedata.STAMP).is_file():
        log(f'game data: the tree unpacked before, {tree.name} ({error})')
        return tree
    log(f'story copies: no game data on this PC ({error})')
    if why is not None:
        why.append(problem)
    return None


def no_game_data(problem):
    """The continue's refusal when this PC's game data cannot be read: the reason, and what the player can do (help)."""
    text, help_text = problem
    error = ContinueError(text)
    error.help = help_text
    return error


def watch_copies(session, root, log=print):
    """The slots' story copies of a session made before 3 Dec (or with the watch's first form), made again with the cue
    that looks after their waiting library steps in its form of now (native_gate_plot_copies.watched; changed in place),
    which gives such a step the slot's new player object: this continue takes the
    slots' player objects out of the save, and a step that watched one waits for an object that is gone. Only from game
    data that makes the session's own copies (root: its folder, or a function giving it, asked only when an entry is
    to be made again); an entry it cannot make so stays as it was, and that is said. Returns (entries changed, entries
    kept as they were)."""
    _, _, _, session_start = tools()
    copies = session_start.plot_copies
    changed, kept = [], []
    for key in sorted(session.get('slots') or {}, key=int):
        plots = session['slots'][key].get('plots') or []
        for i, e in enumerate(plots):
            try:
                if isinstance(e, dict) and e.get('watch') == copies.WATCH:
                    continue
                copies.check_entry(e)
                if callable(root):
                    root = root()
                if root is None:
                    raise copies.PlotError('no game data on this PC')
                plots[i] = copies.watched(e, root)
                changed.append(plots[i]['copy'])
            except (copies.PlotError, OSError, ValueError) as error:
                kept.append(f"{e.get('copy') if isinstance(e, dict) else e}: {error}")
    if changed:
        log(f"story copies: {', '.join(changed)} made again with the step watch (their waiting steps get the players' new "
            "objects)")
    for why in kept:
        log(f'story copies: {why}; kept as made (a step that waited at the save keeps the old player object)')
    return changed, kept


def copy_entries(session):
    """Every plot copy entry of a session.json, player 1's own ('own_plots', one shared company) and the slots'."""
    return list(session.get('own_plots') or []) + [e for slot in (session.get('slots') or {}).values() for e in slot.get('plots') or []]


def step_definitions(sidecar, first, log=print, overlay=None, gamedata=None):
    """definition(script) for the repoint's lost listeners (native_gate_player_refs.defined_waiting): the scripts' md from
    this PC's unpacked game data, the first session's overlay (OVERLAY, else the sidecar's) and our own scripts (tools/dev,
    which the overlays ship), a slot's story copy read as its stock script. Asked only when a repointed step is not one
    of md.LIB_Generic's; the game data then is found (or unpacked) once (gamedata: the continue's own lookup, a function
    giving the folder or None; default game_data_root)."""
    refs = tools_refs()
    aliases = {e['copy']: e['script'] for e in copy_entries(first) if isinstance(e, dict) and e.get('copy') and e.get('script')}
    state = {}

    def definition(script):
        if 'find' not in state:
            folders = []
            root = gamedata() if gamedata is not None else game_data_root(log)
            if root is not None:
                root = Path(root)
                folders += [m for m in sorted(root.glob('*/md')) + sorted(root.glob('*/*/md')) if m.is_dir()]
            for at in (overlay, sidecar.get('overlay')):
                if at and (Path(at) / 'md').is_dir():
                    folders.append(Path(at) / 'md')
            folders.append(ROOT / 'tools' / 'dev')
            state['find'] = refs.definitions(folders, aliases, log)
        return state['find'](script)
    return definition


def taken_out(s, objects, keep):
    """The saved numbers of the player objects that are gone behind the load: those the save holds but X4's own (keep), and those of
    players 2..N (objects, the sidecar's rows) that it does not hold. X4 writes no object that hangs in nothing, and a player's
    body without a seat does (on foot: parked): while ANYBODY walks, in any game, those of all players 2..8 hang so
    (docs/native/history/pilot_foot_body.md). Until 1 Jan 2027 only what stood in the save counted as taken out: behind every load
    of a save made then whatever a script kept of players 2..8 was nobody, and the check
    called it healthy. MEASURED (the public server, 0.29.9.3 and 0.29.8): 7 of 7 objects not in the save, 46 findings, none of
    them 'removed'; the Hyperion story's step, for one, no longer saw its player come to the gate (Property lookup failed:
    $ApproachObject.sector, every 2 s)."""
    return {o for o in s.players if o != keep} | {o for o, (slot, kind) in objects.items()
                                                  if kind == 'player' and slot != 1 and o != keep}


def player_refs(save, sidecar, first, keep, out, log=print, overlay=None, gamedata=None, look=None, away=()):
    """The continue's repoint of what scripts keep of the players (tools/dev/native_gate_player_refs.py): every reference
    of the save that is not its holder's own current player object, one row each in OUT/player-refs.txt; returns
    {'keep': X4's own player object (16 hex digits) as the scan found it or None, 'edits': one_player's edits, 'block':
    the session's refs block or None, 'missions': whose each mission of the save was, 'mission_keys': each one's [main type,
    name] (the probe pairs the load's list with them)}. A save the repoint cannot edit continues without it (said in the log).
    The edits also have a story's talk spoken again that never was (tools/dev/native_gate_story_heal.py; away: the places
    that are open at the start, whose stories wait for them)."""
    refs = tools_refs()
    _, milestones, _, session_start = tools()
    rows = sidecar.get('slots') or {}
    objects = refs.objects_of(rows)
    wide = lostfigures.looked_for(objects)   # (and what was lost in an earlier load: lostfigures)
    s = refs.scan(save, wide, look=look) if look is not None else refs.scan(save, wide)
    nobodys = lostfigures.apart(s, objects)
    log(f'player references: the save was read {s.how}')
    scripts = dict(milestones.script_owners(first.get('slots')), **{e['copy']: 1 for e in first.get('own_plots') or []})
    # (a plot of one shared company: X4's own script is nobody's or the player's who holds it, never player 1's by name)
    stock = {e['script'] for e in copy_entries(first) if not e.get('shares')} | set(session_start.session_base_story(first))
    missions = refs.mission_owners(s, scripts, stock)
    log(f"missions: {len(missions)} in the save, owners {','.join(str(k) for k in missions) or '-'} (0: nobody's)")
    # X4's own active mission is slot 1's after the continue: another player's is taken off in the copy (an older build's save)
    active, who = refs.active_edit(s, missions)
    if active:
        log(f"active mission: X4's own active mission (mission {s.active[1] + 1} of the save) is player {who}'s; player 1 continues "
            'without one (player ' + str(who) + "'s own comes back from the save's slot rows)")
    try:
        import native_gate_story_heal as story_heal
        talks, said = story_heal.heal(s, save, refs, scripts, {int(k) for k in away})
    except Exception as error:   # every Continue and every Resync comes by here: a story that stays as it is ends none of them
        at = error.__traceback__
        while at.tb_next:
            at = at.tb_next
        # (not the error's own words: a file's path is in them, with the name of who plays here, and this log is sent to us)
        talks, said = {}, [f'STORY_HEAL result=error ({type(error).__name__} in {at.tb_frame.f_code.co_name}, line {at.tb_lineno}): the stories stay as they are']
    for line in said:
        log(line)
    wanted = int(keep, 16) if keep else None
    if wanted not in s.players:
        wanted = s.players[0] if len(s.players) == 1 else None
    if wanted is None:
        log("player references: X4's own player object is not named by the sidecar; not repointed")
        return {'keep': None, 'edits': refs.memory_place(s, {**active, **talks}), 'block': None, 'missions': refs.saved_owners(s, missions),
                'mission_keys': refs.mission_keys(s), 'look': getattr(s, 'look', None), 'marks': refs.memory_marks(s)}
    removed = taken_out(s, objects, wanted)
    absent = len(removed - set(s.players))
    if absent:
        log(f"player references: {absent} of the other players' objects are not in the save; what scripts keep of them is repointed as well")
    findings, counts = refs.judge(s, objects, removed, scripts, wanted)
    definition = step_definitions(sidecar, first, log, overlay, gamedata)
    try:
        findings += lostfigures.heal(s, nobodys, refs, scripts, definition)
    except Exception as error:   # as the stories' heal above: it ends nothing, and this log is sent to us (no words of the error)
        log(f'player references: the steps that lost their player stay as they are ({type(error).__name__})')
    try:
        waiting = refs.unfinished(s, (first.get('continue') or {}).get('refs')).entries
    except refs.RefsError:
        waiting = []   # (plan says it below)
    findings, over = lostfigures.within(findings, {e[2] for e in waiting}, refs.MAX_VARS)
    if over:
        log(f'player references: {over} left as they are: the list has room for {refs.MAX_VARS} names')
    try:
        p = refs.plan(s, findings, objects, wanted, definition,
                      before=(first.get('continue') or {}).get('refs'))
    except refs.RefsError as error:
        log(f'player references: NOT repointed ({error}); {len(findings)} finding(s) stay')
        p = None
    lines = [refs.row(f) for f in findings]
    by = Counter(f'{f.why}:{f.fix}' for f in findings)
    lines.append(f"PLAYER_REFS findings={len(findings)} " + ' '.join(f'{k}={v}' for k, v in sorted(by.items()))
                 + f" own={counts['own']} ours={counts['ours']}")
    (Path(out) / 'player-refs.txt').write_text(''.join(line + '\n' for line in lines), encoding='utf-8')
    log(f'player references: {lines[-1]}' + (f"; repointed in the copy {p.counts['save']}, by the session's MD {p.counts['md']} "
                                             f"(variables {', '.join(p.vars) or '-'}), protected ships signalled "
                                             f"{len(p.ships)} ({p.counts['signal']} reference(s)); named only "
                                             f"{p.counts['none'] + p.counts['unsupported']} (player-refs.txt)" if p else ''))
    if p and p.taken:
        log(f'player references: {p.taken} more wait in the save for a player who was away in that game')
    edits = {**talks, **(p.edits if p else {})}   # (a talk's line is a cue's, the others' are values, lists and missions)
    for line, edit in active.items():
        if line in edits:   # the line holds a reference to repoint too: the probe's continue repairs it at its claim tick
            log("active mission: its line holds a player reference as well; repaired in the game, not in the copy")
        else:
            edits[line] = edit
    return {'keep': f'{wanted:016x}', 'edits': refs.memory_place(s, edits), 'block': refs.block(p) if p and (p.entries or p.ships) else None,
            'missions': refs.saved_owners(s, missions), 'mission_keys': refs.mission_keys(s),
            'look': getattr(s, 'look', None), 'marks': refs.memory_marks(s)}   # a course nobody's


def saved_game_of(sidecar):
    """session.json's 'saved_game' of a session continued from this save: the game it goes on (its id, so that its own
    saves are listed with this one: savedgames.py), its name and the ticks played until the save (saves.game_of reads
    it back). A save of an older build names no game: one of its own, from the save's hash. No player names: session.json
    goes to every joiner (and through the master)."""
    game = sidecar.get('game') if isinstance(sidecar.get('game'), dict) else {}
    game_id = game.get('id') if isinstance(game.get('id'), str) and re.fullmatch(r'[0-9a-f]{16}', game['id']) else sidecar['sha256'][:16]
    played = game.get('played_ticks') if type(game.get('played_ticks')) is int else int(sidecar.get('tick') or 0)
    name = ''.join(ch for ch in str(game.get('name') or '') if ch.isprintable())[:40]
    return {'id': game_id, 'name': name, 'played_ticks': max(0, played)}


# resync-prep-1 (19 Dec): the preparation ran in a thread of the helper, which shares one interpreter lock with every other
# thread there: the same walks of the same save took 78 s in a player's resync and 11 s alone on that PC. It runs in a
# process of its own; '0': in the caller's thread, as before.
APART_SWITCH = 'X4MP_CONTINUE_APART'


def apart_on(environ=None):
    environ = os.environ if environ is None else environ
    return str(environ.get(APART_SWITCH, '')).strip() != '0'   # unset (or empty) = on


def prepare_apart(o, log=print, popen=subprocess.Popen):
    """prepare(o, log) in a process of its own: the same result, log lines and refusals. A process that does not start or
    ends without an answer: prepare here, said in the log."""
    import pickle
    import shutil
    import tempfile
    began, why, answer = time.monotonic(), None, None
    with tempfile.TemporaryDirectory(prefix='x4mp-continue-', ignore_cleanup_errors=True) as box:
        (Path(box) / 'args.pickle').write_bytes(pickle.dumps(o, protocol=4))
        code = 'import sys; sys.path.insert(0, sys.argv[1]); from lockstep.launcher import milestone; milestone.apart_child(sys.argv[2])'
        try:
            with popen([sys.executable, '-I', '-X', 'utf8', '-c', code, str(Path(__file__).resolve().parents[2]), box],
                       stdin=subprocess.DEVNULL, stdout=subprocess.PIPE, stderr=subprocess.STDOUT,
                       creationflags=getattr(subprocess, 'CREATE_NO_WINDOW', 0)) as child:
                for line in child.stdout:
                    log(line.decode('utf-8', 'replace').rstrip('\r\n'))
            answer = pickle.loads((Path(box) / 'answer.pickle').read_bytes())
        except (OSError, ValueError, EOFError, pickle.UnpicklingError) as error:
            why = error
    if answer is None or answer[0] == 'failed':
        log(f"continue: its own process gave no session ({answer[1] if answer else why}): prepared here")
        shutil.rmtree(o.out, ignore_errors=True)
        return prepare(o, log)
    kind, value, hint, cpu = answer
    log(f'continue: prepared in a process of its own in {time.monotonic() - began:.1f} s (CPU {cpu:.1f} s)')
    if kind == 'refused':
        refusal = ContinueError(value)
        if hint is not None:
            refusal.help = hint
        raise refusal
    return value


def apart_child(box):
    """The process of prepare_apart: answer.pickle = ('made', the result) | ('refused', text, help) | ('failed', text)."""
    import pickle
    box = Path(box)
    try:
        answer = ('made', prepare(pickle.loads((box / 'args.pickle').read_bytes()), lambda text: print(text, flush=True)), None)
    except SystemExit as error:
        answer = ('refused', str(error), getattr(error, 'help', None))
    except Exception as error:   # the caller's thread tries again and raises it as it was
        answer = ('failed', f'{type(error).__name__}: {error}', None)
    (box / 'answer.pickle.t').write_bytes(pickle.dumps(answer + (time.process_time(),), protocol=4))
    os.replace(box / 'answer.pickle.t', box / 'answer.pickle')


def prepare(o, log=print):
    """Save, session.json and play overlay of a continued session in o.out; returns the result dict."""
    build_play_overlay, milestones, scenarios, session_start = tools()
    from . import resume
    save, out = Path(o.milestone), Path(o.out)
    if not save.is_file():
        raise ContinueError(f'{save}: no such milestone save')
    test = os.environ.get('X4LS_TEST_REFUSE_SAVE')   # a test only: every save with this in its name is refused
    if test and test in save.name:
        raise ContinueError(f'{save}: refused by a test (X4LS_TEST_REFUSE_SAVE)')
    if out.exists():
        raise ContinueError(f'{out} exists (a session folder is made once; pick a new --out)')
    sidecar = read_sidecar(save, o.session)
    if player1_foot_blocked(sidecar):   # a save nobody can start from is not lost play: the one before it, said
        other = earlier_save(save, sidecar)
        if other is None:
            raise ContinueError(f'{save.name}: player 1 was on foot at this save, which cannot start a session yet, and no earlier save of this game is beside it')
        hz = (sidecar.get('game') or {}).get('tick_hz') or 30
        log(f'{save.name}: player 1 was on foot at this save, which cannot start a session yet. Continuing {other[0].name} instead, saved '
            f'{other[2] / hz / 60:.1f} minutes of play earlier.')
        save, sidecar = other[0], read_sidecar(other[0], None)
    if o.session and not sidecar.get('stand_in'):
        raise ContinueError(f'{save} has its own sidecar: --session is for a save without one')
    from . import netkit, saves
    renamed = False
    if netkit.sha256_file(save) != sidecar.get('sha256'):
        renamed = saves.only_renamed(save, sidecar)
        if not renamed:
            raise ContinueError(f'{save} is not the save its sidecar names (SHA-256 differs)')
        log(f'{save.name}: its sidecar names the hash from before X4 Online wrote the game\'s name into the save; with that '
            'undone it is the save the game wrote, byte for byte: it continues')
    if not renamed and type(sidecar.get('bytes')) is int and save.stat().st_size != sidecar['bytes']:
        raise ContinueError(f"{save} is not the save its sidecar names ({save.stat().st_size} bytes, the sidecar says {sidecar['bytes']})")
    if sidecar.get('verified') is False:   # its file is not the one the game hashed when it saved (saves.Collector): its
        # content may not be the world the players had (an outside reading, issue #10, 16 Dec: one went on to 'ready')
        raise ContinueError(f"{save.name}: this save's file is not the one the game reported when it saved (its SHA-256 or "
                            'length differs from the save report); it is not continued: continue an earlier save of this game')
    first = sidecar['session']
    missing = [key for key in ('base_start', 'mode', 'players', 'slots') if key not in first]
    if missing:
        raise ContinueError(f"the milestone's session names no {', '.join(missing)}")
    if o.overlay:
        recipe = build_play_overlay.read_recipe(o.overlay)
    else:
        recipe = sidecar.get('recipe')
    if not recipe or recipe.get('role', 'session') != 'session' or recipe.get('kind') != build_play_overlay.RECIPE_KIND:
        raise ContinueError('no play recipe of the first session (the sidecar holds none: give --overlay with its play overlay)')
    from . import savemods
    more = savemods.recipe_mods(recipe)   # mods the host added to the save: this game's record holds them, and so do its saves
    if more is not None:
        log(f"continue: {len(more) - len(recipe.get('mods') or [])} mod(s) more than the save was made with")
        recipe = dict(recipe, mods=more)
    if recipe['players'] != first.get('players') or recipe['mode'] != first.get('mode'):
        raise ContinueError(f"the recipe is for {recipe['players']} players in {recipe['mode']} mode, the session {first.get('players')} in {first.get('mode')}")
    # The drop-in slots nobody joined at the top (left_out_slots) are left out when the continue asks for the players who
    # played (o.players None) or for fewer than the session had: the continued game is an ordinary one of those players.
    played = played_players(sidecar, recipe)
    if played < int(first['players']) and (o.players is None or played <= o.players < int(first['players'])):
        target = played if o.players is None else o.players
        gone = [k for k in left_out_slots(sidecar, recipe) if k > target]
        sidecar, first, recipe = leave_out(sidecar, recipe, target)
        for k in gone:
            log(f"slot {k}: open in the session that saved and never joined: left out, a game of {target} players (the ship "
                f"made for it stays in the world, its owner's)")
    elif o.players is not None and o.players < played:
        raise ContinueError(late_refusal(int(first['players']), o.players, first['mode'], fewest=played))
    # A session with open slots (hot join) continues with every slot loading together; a slot never joined keeps its ship
    # and begins its story when it joins (continue_session 'fresh'). Open again only this continue's new players' (o.open).
    opened_before = sorted(int(k) for k in recipe.get('open') or ())
    keep = o.keep_player or ((sidecar.get('slots') or {}).get('1') or {}).get('player')
    late, pools = o.players is not None and o.players != first['players'], None
    if late or o.new_start:   # more players than the save has: refused here, before anything is made, as late_refusal says
        pools = pool_factions(save) if first['mode'] == 'factions' else None
        why = late_refusal(int(first['players']), first['players'] if o.players is None else o.players, first['mode'], pools)
        if why:
            raise ContinueError(why)
    if o.add_dlcs:
        why = 'new players come after the DLC is in, from the save made then' if late or o.new_start or o.slot_cards or o.slot_starts \
            else add_refusal(save, sidecar, o.add_dlcs)
        if why:
            raise ContinueError(f'{save.name}: no DLC is added: {why}')
        o.open = tuple(range(2, int(first['players']) + 1))   # nobody plays there until the new save is continued
    why = open_refusal(int(first['players']), o.players, o.open, never_joined(sidecar, opened_before))
    if why:
        raise ContinueError(why)
    out.mkdir(parents=True)
    prepared = out / SESSION_SAVE
    log(f"continue: {sidecar['name']} ({sidecar.get('title') or '-'}), tick {sidecar['tick']}, {save.stat().st_size / 1e6:.1f} MB")
    rest = None if o.keep_flight else [((sidecar.get('slots') or {}).get(str(k)) or {}).get(what)   # left: a suit's way home
                                       for k in range(1, first['players'] + 1) for what in ('ship', 'left')]
    flight = {}
    pilots = [(row['player'], row.get('ship')) for k in range(2, first['players'] + 1)
              if (row := (sidecar.get('slots') or {}).get(str(k)) or {}).get('player') and at_helm(sidecar, k)]
    pilots += [('', ship) for ship in parked(sidecar, range(2, first['players'] + 1)).values()]
    data = {}

    def game_data():   # this PC's unpacked game data: looked up once in a continue, and only when something needs it
        if 'root' not in data:
            why = []
            data['root'] = Path(o.gamedata) if o.gamedata else game_data_root(log, o.game, why=why)
            data['why'] = why[0] if why else (NO_X4_TEXT, NO_X4_HELP)
        return data['root']
    look_req = None
    if look_on():
        rows = sidecar.get('slots') or {}
        own_ship = (rows.get('1') or {}).get('ship')
        away = [k for k in range(2, first['players'] + 1) if (rows.get(str(k)) or {}).get('walking') or aboard_of(sidecar, k)]
        posts = [aboard_of(sidecar, k) or stands_of(sidecar, k) for k in away]
        init_ids = {int(i, 16) for i in [
            keep, own_ship,
            *((rows.get(str(k)) or {}).get('ship') for k in range(2, first['players'] + 1)),
            *(row.get('left') for row in rows.values()),
            *(first.get('hulls') or {}).values(),
            *(at['room'] for at in posts if at),
        ] if i}
        look_req = {'ids': init_ids, 'script': FOOT_SCRIPT if away else None}
    began = time.monotonic()
    beside = None
    if beside_on():
        try:
            beside = BesideCopy(save, prepared, keep, rest, pilots=pilots)
        except OSError as error:
            log(f'one player: the copy beside the scan did not start ({error}): it runs after the scan')
    try:
        refs = player_refs(save, sidecar, first, keep, out, log, o.overlay, game_data, look=look_req, away=o.open)
    except BaseException:
        if beside is not None:
            beside.end()
            prepared.unlink(missing_ok=True)
        raise
    scanned, tally = time.monotonic(), {}
    took = beside.take(refs['keep'] or keep, refs['edits'], flight, tally) if beside is not None else None
    if beside is not None:
        log('one player: the copy made beside the scan is taken' if took else f'one player: the copy made beside the scan is '
            f'not taken ({beside.why}): copied after the scan')
    try:
        kept, removed = took if took else one_player(save, prepared, refs['keep'] or keep, rest, flight, refs['edits'], tally,
                                                       pilots=pilots)
    except ContinueError:
        if keep and not o.keep_player and not refs['keep']:   # the row's ID is not in the file: try X4's own by its name
            kept, removed = one_player(save, prepared, None, rest, flight, tally=tally, pilots=pilots)
        else:
            raise
    log(f"one player: X4's own player object {kept} kept" + (f", {len(removed)} other slot(s)' taken out ({', '.join(sorted(removed))})" if removed else ''))
    if tally.get('areas'):
        log(f"mining areas: {tally['areas']} waiting answer(s) that end X4 at the load taken out of the save; full again in "
            f'{areaevent.FILLS // 60} minutes of play')
    for saved, what in sorted(removed.items()):
        held = what.get('memory') or {}
        if held.get('values') or held.get('left'):
            log(f"player object {saved}: {len(held['values'])} value(s) scripts keep on it go to its new one"
                + (f", {len(held['left'])} do not ({', '.join(held['left'][:6])})" if held['left'] else ''))
    copied = time.monotonic()
    log(stage_row(scanned - began, copied - scanned, tools_refs().spans_on(), runs_on(), tally))
    if o.keep_flight:
        log('flight: kept as saved (--keep-flight)')
        for saved in removed.values():
            saved.pop('travel', None)   # their drives run on as saved: a second start would end them
    else:
        log(f"flight: {len(flight['ships'])} player ship(s) at rest (speeds and paths emptied {flight['still']}, travel drives off "
            f"{flight['travel']}, travel effects {flight['effects']}, boosts {flight['boost']}, autopilot targets {flight['autopilot']}; "
            f"{AUTOPILOT_SWITCH} {'on' if autopilot_off() else 'off'}: {flight['helms']} on X4's autopilot start with it off; "
            f"{PLACE_SWITCH} {'on' if places_on() else 'off'}: {flight['places']} saved with two places a step apart start at the newer one)")
    used = time.thread_time()
    ships = [s for s in (((sidecar.get('slots') or {}).get(str(k)) or {}).get('ship') for k in range(2, first['players'] + 1)) if s]
    ships += [v['ship'] for v in removed.values() if v.get('ship')]
    ships += [v['home'] for v in removed.values() if v.get('home')]   # suits' ships
    ships += [row['left'] for row in (sidecar.get('slots') or {}).values() if row.get('left')]   # ...by the slots' own rows
    named = set(ships)   # the other slots' by the save: what player 1 flew last is theirs, though it was another slot's start ship
    ships += (first.get('hulls') or {}).values()
    looked_at = None
    if look_on():
        try:
            looked_at = looked_up(save, sidecar, first, kept, removed, ships,
                                  pre_look=refs.get('look'),
                                  pre_searched=(look_req or {}).get('ids', ()))
        except LookupError as error:
            log(f'continue: header, places and components: the save is walked for them ({error})')
    try:
        header = looked_at[0] if looked_at else \
            scenarios.snapshot_header(prepared, ship=((sidecar.get('slots') or {}).get('1') or {}).get('ship'))
    except ValueError as error:
        header = None
        if 'on foot' in str(error):   # whatever its row says, or without one: the save says where it stands (25 Dec)
            # Slot 1 was on foot and sold/dismantled its last controlled ship (e.g. SAVE_SLOT ship=-):
            # they stand there again, their ship is found or made below (slot1_new_ship).
            try:
                cand = scenarios.snapshot_header(prepared, shipless=True)
            except ValueError:
                cand = None
            if cand is not None and cand['player'].get('sector') and cand['player'].get('room'):
                cand['player']['ship'] = session_start.gamestarts.SHIPLESS_SHIP
                header = cand
                log(f'{save.name}: slot 1 was on foot with no resolved ship ({error}); continuing slot 1 shipless where it stood')
        if header is None:
            raise ContinueError(f"{save}: X4's own player has no ship there ({error}): neither aboard one nor one it last "
                                'controlled') from None
    def on_foot(sidecar):   # the save says that player 1 stands, their row does not
        if header['player'].get('aboard') is not False or player1_walks(sidecar):
            return sidecar
        log(f'{save.name}: slot 1 has no row that says so, but player 1 stands on foot in the save: as the save has it')
        rows = sidecar.get('slots') or {}
        return {**sidecar, 'slots': {**rows, '1': {**(rows.get('1') or {}), 'walking': True}}}
    sidecar = on_foot(sidecar)
    if header['start'] != first['base_start']:
        raise ContinueError(f"{save}: a save of {header['start']}, the session's base start is {first['base_start']}")
    around = header['player']
    rows, slots = sidecar.get('slots') or {}, range(2, first['players'] + 1)
    flown = theirs(sidecar, first, removed, slots, lambda ids: looked_at[2] if looked_at else session_start.components(prepared, ids),
                   None if around.get('aboard') is False or 'ship' not in (rows.get('1') or {}) else around['ship'])
    seats, unsaid = helms(sidecar, removed, slots), set(flown.values()) - set(ships)   # unsaid: a suit's, no row names it
    others = named | {ship for ship in ships if ship != (rows.get('1') or {}).get('ship')}
    # A company each, and no row names the ship around player 1, standing or sitting (another one of theirs): its owner says whose it is.
    guest = around.get('aboard') is not False and str(around.get('owner') or '').startswith('x4lan_player') \
        and (rows.get('1') or {}).get('ship', around['ship']) != around['ship']
    header = slot1_own_ship(header, sidecar, first, others, lambda ids: session_start.components(prepared, ids),
                            {*flown.values(), *([around['ship']] if guest else [])})
    if header['player'] is not around:
        pilot = next((k for k, ship in flown.items() if ship == around['ship']), None)
        whose = f"the ship player 1 flew last ({around['macro']}) is {around['given']}'s now" if around.get('given') else \
            f"player {pilot} {'flies' if seats.get(pilot) == around['ship'] else 'left'} {around['macro']}, " + (
                'the ship player 1 flew last' if around.get('aboard') is False else 'player 1 is a guest aboard') if pilot else \
            f"player 1 stands aboard {around['macro']} of {around['owner']}"
        log(f"{save.name}: {whose}: it stays theirs; slot 1's own ship is {header['player']['macro'] or 'none (shipless)'}")
    sidecar = on_foot(sidecar)
    if looked_at:
        places, components = looked_at[1:]
    else:
        places = places_of(save, sidecar, first['players'])   # of the save: the copy's figures are ended (figures_off)
        ships += [v['room'] for v in places.values()]
        components = session_start.components(prepared, sorted(set(ships)))
    looked, used = time.monotonic(), time.thread_time() - used
    catalog_box = [o.catalog]

    def get_catalog(required=False):
        if catalog_box[0] is None:
            if game_data() is not None:
                catalog_box[0] = start_catalog(log, game_data(), o.game)
            elif required:
                raise no_game_data(data['why'])
        return catalog_box[0]

    owned_cache = []

    def fallback_ships(owners, exclude):
        if not owned_cache:
            all_owners = {'player'} | {f'x4lan_player{j}' for j in range(2, first['players'] + 1)}
            began = time.monotonic()
            owned_cache.append(_find_owned_ships(prepared, all_owners))
            log(f"the players' companies have {len(owned_cache[0])} ships in this save (looked through in {time.monotonic() - began:.1f} s)")
        return {sid: rec for sid, rec in owned_cache[0].items() if sid not in exclude and sid not in unsaid and rec['owner'] in owners}

    def replacement_hull(k, slot_info):
        cat = get_catalog(required=False)
        return _replacement_hull(k, slot_info, first, cat) if cat is not None else None

    slot1 = None
    if header['player'].get('shipless'):
        header, slot1 = slot1_new_ship(header, first, set(ships), fallback_ships, replacement_hull)
        log(f"{save.name}: player 1 stands on foot and has no ship they flew; "
            + (f"a new {slot1['hull']['macro']} waits in {slot1['hull']['sector']}" if slot1 else
               f"slot 1's ship is another one of theirs: {header['player']['ship']} ({header['player']['macro']})"))
    session, states = continue_session(sidecar, first, prepared, header, removed, components, places, opened_before,
                                       fallback_ships=fallback_ships, replacement_hull=replacement_hull,
                                       save_sha=tally.get('sha256'), save_bytes=tally.get('bytes'))
    if o.add_dlcs and (why := add_refusal(save, sidecar, o.add_dlcs, states)):
        raise ContinueError(f'{save.name}: no DLC is added: {why}')
    if slot1:
        session['late_slot1'] = slot1
        session['late_slots'] = sorted({1, *(session.get('late_slots') or ())})
    session['continue']['missions'] = [k if k <= first['players'] else 0 for k in refs['missions']] \
        if isinstance(refs['missions'], list) else refs['missions']   # a slot left out owns nothing (leave_out)
    if refs.get('mission_keys') is not None:   # the probe pairs the load's list with the saved missions by them, not by place
        session['continue']['mission_keys'] = refs['mission_keys']
    if refs['block'] is not None:
        session['continue']['refs'] = refs['block']
    for k, slot in session['continue']['slots'].items():   # what the load before had not given back yet when this was saved
        before = (((first.get('continue') or {}).get('slots') or {}).get(k) or {}).get('memory')
        if before and refs.get('marks'):
            memory = tools_refs().memory_waiting(slot.get('memory'), before, refs['marks'])
            if memory and memory != slot.get('memory'):
                slot['memory'] = memory
                log(f'slot {k}: value(s) scripts kept on its person were still waiting for its new one when this was saved: they go to the next')
    catalog = catalog_box[0]
    if session.get('mode') == 'factions':   # players 2..N's companies get their start's library where the save lacks it
        catalog = get_catalog(required=False)
        if catalog is None:
            log("players 2..N's libraries continued as saved (no game data on this PC to read their starts from)")
        else:
            top_up_libraries(session, catalog, log)
    if late:
        catalog = get_catalog(required=True)
        add_late(session, o.players, o.new_start, catalog, pools, log)
        recipe = dict(recipe, players=o.players)
    companies = []

    def headquarters(k):
        if not companies:
            companies.append(with_headquarters(prepared, {session_start.identity.pool(j) for j in range(2, int(session['players']) + 1)}))
        return session_start.identity.pool(k) in companies[0]

    if o.slot_cards or o.slot_starts:
        catalog = get_catalog(required=True)
        apply_continue_starts(session, o.slot_cards, o.slot_starts, catalog, card_rules=o.card_rules,
                              install=o.game, headquarters=headquarters, log=log)
    if catalog is None and (shared_plots_missing(session) or _way_waits(session) or places_without_copies(session)):   # once in a game: the save this writes has them
        try:
            catalog = get_catalog(required=False)
        except session_start.gamestarts.CatalogError as error:
            log(f'the usual way to a headquarters is not given to every player: the game data of this PC cannot be read ({error})')
    if catalog is not None:   # players 2..N's own headquarters plot, when their start has one; one shared company: everybody's usual way
        hq_plots(session, catalog, log)
        give_missing_copies(session, catalog, headquarters, log)
    if catalog is not None:   # the Terran way of new players and the stations of the slots that have it
        session.pop('terran_way', None)
        session.pop('terran_way_before', None)
        session.update(session_start.way_fields(session['slots'], session['mode'], session['base_start'], catalog,
                                                own_plots=session.get('own_plots') or ()))
    recipe = dict(recipe, open=sorted(int(k) for k in o.open), join_mode=recipe.get('join_mode') or 'report')
    for k in session['continue'].get('fresh') or ():
        log(f"slot {k}: never joined in the session that saved: its ship is {'new' if k in (session.get('late_slots') or ()) else 'kept'}"
            ' and its story begins when it joins')
    if o.open:
        log(f"slot(s) {', '.join(map(str, sorted(o.open)))}: open, joined while the game runs (x4ls join --slot K)")
    milestones.check_continue(session['continue'])
    if any(not (isinstance(e, dict) and e.get('watch') == session_start.plot_copies.WATCH)
           for slot in (session.get('slots') or {}).values() for e in slot.get('plots') or []):
        watch_copies(session, game_data, log)
    (out / SESSION_JSON).write_text(json.dumps(session, indent=1, sort_keys=True) + '\n', encoding='utf-8')
    if o.add_dlcs:
        from . import game as x4game
        (out / x4game.ADD_FILE).write_text(json.dumps({'dlcs': sorted(set(o.add_dlcs))}) + '\n', encoding='utf-8')
        log(f'{save.name}: {x4game.dlc_names(sorted(set(o.add_dlcs)))} come into the new game; this save stays without them')
    (out / 'continued-from.json').write_text(json.dumps({'milestone': str(save.resolve()), 'sidecar': str(sidecar_of(save).resolve()),
                                                         'name': sidecar['name'], 'sha256': sidecar['sha256'], 'kept_player': kept,
                                                         'removed_players': sorted(removed), 'slots': states,
                                                         'flight': 'kept' if o.keep_flight else dict(flight, form='rest')},
                                                        indent=1, sort_keys=True) + '\n', encoding='utf-8')
    try:
        session_start.session_of(out / SESSION_JSON)
    except session_start.SessionError as error:
        raise ContinueError(f'the continued session is refused: {error}') from None
    for key, state in sorted(states.items(), key=lambda kv: int(kv[0])):
        rec = state.get('recovered')
        if rec:
            if rec.get('from'):
                why = ('was destroyed' if rec.get('wreck') else f"belongs to {rec['owner']}" if rec.get('owner')
                       else 'is flown by another player' if rec.get('shared') else 'is no longer in the save')
                desc = f"saved ship {rec['from']} {why}"
            else:
                desc = 'had no ship at save' + (' (sold or dismantled)' if state['walking'] or aboard_of(sidecar, int(key)) else '')
            if rec['how'] == 'owned':
                log(f"slot {key}: {desc} ({'in it' if rec.get('seat') else 'on foot'} at save); continuing with owned ship "
                    f"{session['hulls'][key]} ({session['slots'][key]['ship']} in {session['slots'][key]['sector']})")
            else:
                how = ('never joined' if int(key) in (session['continue'].get('fresh') or ()) else
                       'on foot at save, no other owned ships' if state['walking'] or aboard_of(sidecar, int(key)) else
                       'its player was away' if rec.get('away') else
                       'in it at the save' if rec.get('wreck') or rec.get('owner') or rec.get('shared') else 'its player had just died')
                log(f"slot {key}: {desc} ({how}); spawning "
                    f"replacement {session['slots'][key]['ship']} in {session['slots'][key]['sector']}")
        if 'row_ship' in state:
            log(f"slot {key}: its row names ship {state['row_ship'] or '-'}, its saved player sits in another: as the save has it")
        if state.get('inventory_unread'):
            log(f'slot {key}: its inventory could not be read when this game was saved: it begins with none (an earlier save of this '
                'game may still have it)')
        log(f"slot {key}: ship {session['hulls'][key]} ({session['slots'][key]['ship']} in {session['slots'][key]['sector']}), "
            f"{len(state['inventory'])} ware(s) back"
            + (f", in room {state['foot']['room']} again" if state.get('foot') else
               f", was on foot in {state['around']['macro']} of {state['around']['owner'] or 'nobody'}: seated in its own ship"
               if state.get('put_back') == 'stranger' else
               ', was on foot, no place in the save: seated again' if state['walking'] else '')
            + (f" (its figure was in room {state['figure']})" if state.get('figure') else '')
            + (f", at the post {state['foot']['post']} there" if (state.get('foot') or {}).get('post') else '')
            + (f", out in its spacesuit again (left {state['home'] or 'no ship'})" if state.get('suit') else '')
            + ('' if state['player_saved'] else ', its player object was not in the save (on foot: parked)')
            + (f", {len(state['blueprints'])} blueprint(s) as {state['blueprints_as']}" if state.get('blueprints') else ''))
    overlay_args = resume.overlay_command(recipe, prepared, out / SESSION_JSON, o.gate_dll, out / 'overlay',
                                          o.minutes, o.sets, o.save_every, build_play_overlay.PLAY_LUA_BLOCK)
    sessioned = time.monotonic()
    snap_sha = (session.get('snapshot') or {}).get('sha256')
    if subprocess.run is _ORIG_SUBPROCESS_RUN:
        inproc_args = list(overlay_args)
        if snap_sha and '--snapshot-sha' not in inproc_args:
            inproc_args += ['--snapshot-sha', str(snap_sha)]
        buf_out, buf_err = _io.StringIO(), _io.StringIO()
        code = 0
        old_cwd = os.getcwd()
        try:
            os.chdir(ROOT)
            with contextlib.redirect_stdout(buf_out), contextlib.redirect_stderr(buf_err):
                rc = build_play_overlay.main(inproc_args)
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
        result = subprocess.CompletedProcess([], code, buf_out.getvalue(), buf_err.getvalue())
    else:
        cmd = [sys.executable, str(ROOT / 'tools/build_play_overlay.py')] + overlay_args
        result = subprocess.run(cmd, cwd=ROOT, capture_output=True, text=True, encoding='utf-8', errors='replace')
    fast_note = ', fast-resync-pack on' if fast_resync_pack_on() else ''
    log(f'continue: stages after the copy: header + places + components {looked - copied:.1f} s (CPU {used:.1f} s, '
        f'{"looked up" if looked_at else "walked"}), session {sessioned - looked:.1f} s, '
        f'overlay {time.monotonic() - sessioned:.1f} s (deflate threads {gz_threads()}{fast_note})')
    if result.returncode:
        sys.stdout.write(result.stdout[-3000:])
        sys.stderr.write(result.stderr[-3000:])
        raise ContinueError(f'the play overlay was refused ({result.returncode})')
    run = f'python tools/x4ls.py play --clients {recipe["players"]} --overlay "{out / "overlay"}" --snapshot "{prepared}"' +         (f' --open {",".join(map(str, recipe["open"]))}' if recipe['open'] else '')
    place = header['player'].get('place') or 'room'
    on = f"room {header['player'].get('room')}" if place == 'room' else f"{place} {header['player'].get('room')} ({header['player'].get('place_macro')})"
    where = (f"slot 1 walks where it stood ({on}), its ship {session['player_macro']} in "
             f"{session['player_sector']}" if header['player'].get('aboard') is False else
             f"slot 1 flies {session['player_macro']} in {session['player_sector']}")
    log(f"continued session {out}: from {sidecar['name']}; {where}; play it with:\n  {run}")
    return {'outcome': 'ready', 'session': str(out / SESSION_JSON), 'save': str(prepared), 'overlay': str(out / 'overlay'), 'run': run,
            'milestone': sidecar['name']}
