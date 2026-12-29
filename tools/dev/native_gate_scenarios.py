"""Census scenario fixtures and other player starts (no installation, no launch).

Scenario fixtures (docs/LOCKSTEP-SCENARIOS.txt) add mission activity or highway travel to a
full-stack census overlay; the probe raises their MD cues at fixed gated ticks on every client.
Other player starts need one imported snapshot per gamestart; this tool builds the capture
overlay and rebases a census overlay onto the captured save.

  python tools/dev/native_gate_scenarios.py config missions
  python tools/dev/native_gate_scenarios.py config highway [--mode warp|fly] [--super] [--target highway|beacon]
  python tools/dev/native_gate_scenarios.py overlay missions --base <full-stack overlay> --out <new dir>
  python tools/dev/native_gate_scenarios.py compare <run>/client1/x4lan-debug.txt <run>/client2/x4lan-debug.txt
  python tools/dev/native_gate_scenarios.py starts
  python tools/dev/native_gate_scenarios.py capture-overlay --gamestart <id> --fixedtick-dll <dll> --out <new dir>
  python tools/dev/native_gate_scenarios.py snapshot-info <save_009.xml.gz>          (read only)
  python tools/dev/native_gate_scenarios.py rebase --base <full-stack overlay> --snapshot <save> --out <new dir>
"""
import argparse
from concurrent.futures import ThreadPoolExecutor
import gzip
import hashlib
import json
import os
from pathlib import Path
import re
import shutil
import sys
import threading
import xml.etree.ElementTree as ET

_MANIFEST_SHA_LOCK = threading.Lock()
_MANIFEST_SHA_CACHE = {}   # (st_dev, st_ino, st_size, st_mtime_ns) -> hex_digest
_MANIFEST_SHA_CACHE_MAX = 2048

ROOT = Path(__file__).resolve().parents[2]
DEV = ROOT / 'tools/dev'
sys.path.insert(0, str(DEV))

LINE = re.compile(r'^X4LAN_CONFIG\.([a-z0-9_]+)\s*=\s*(.*?)\s*$')
HEADER = '-- Census scenario fixture (tools/dev/native_gate_scenarios.py); docs/LOCKSTEP-SCENARIOS.txt'
# Keys this tool sets; base lines with these keys are replaced.
OWNED = ('native_gate_missions', 'native_gate_highway', 'native_gate_highway_super', 'native_gate_highway_target',
         'native_gate_highway_trace', 'native_gate_gravidar_watch', 'native_gate_speech_game_time')
MD = {'missions': 'native_gate_missions.xml', 'highway': 'native_gate_highway.xml'}
# Base options the scenario fixtures refuse (the probe refuses them too).
REFUSED = {'none': (), 'missions': ('native_gate_player_tour',),
           'highway': ('native_gate_player_tour', 'native_gate_pilot_inputs', 'native_gate_player_orders')}
# Lines of interest in a client debug log, without the per-client log prefix.
PAYLOAD = re.compile(r'\[X4LAN\] (NATIVE_GATE (?:MISSION|HIGHWAY|HIGHWAY_TRACE|SCENARIO) .*?)\s*$')

# Player starts that put the player in a ship in open space of the main galaxy. Others
# (on foot, docked in a station, spacesuit, fullscreen plot cutscene, Timelines) are refused.
STARTS = {
    'custom_creative': 'snapshot 005: Argon scout, cluster_14_sector001 (Argon Prime), no plot',
    'x4ep1_gamestart_fight': 'base game: Paranid fighter, zone001_cluster_47_sector001, map-uncover script only',
    'x4ep1_gamestart_terran1': 'Cradle of Humanity: Terran fighter, cluster_101_sector001, gs_terran1 plot (wingmate, satellites, plot missions)',
    'x4ep1_gamestart_split2': 'Split Vendetta: Split fighter, cluster_421_sector001, gs_split2 plot',
    'x4ep1_gamestart_discover': 'base game: Argon scout, zone001_cluster_23_sector001, map-uncover script only',
}
RECOMMENDED = ('x4ep1_gamestart_fight', 'x4ep1_gamestart_terran1', 'x4ep1_gamestart_split2')
MODULE_GUARD = "player.module == 'custom_creative'"
# The capture copy for a start that puts the player inside a station with its start ship (base form 'docked' or
# 'seat', native_gate_gamestarts.base_form). Before the Spawn the capture script has seated the player in that ship
# (X4LAN_SessionSeat) and undocked it with X4's own undock, so the ship is in open space just outside the station.
# The guard asks for the start and a player ship only (23 Nov 2026: a guard that asked for a dock waited 900 s, the
# intro start's location names a docking bay room without docking the ship). The ship has just left the dock, and
# X4's safe position search keeps clear of the whole station: the nearest free 2 km lies some km out (live, the third
# run: a fixture placed there without the ship lay 6.3-7.1 km off, at 'inzone' attention, not 'nearby'). So the ship
# is warped there, as the space form warps it to the fixture's place, and the fixture waits beside it in the space
# form's own geometry (400 m to each side, 500 m to 1 km ahead): the same twelve ships, seeds, orders and
# Spawn.$ships list. A Spawn the guard refuses says so (row FIXTURE refused, Lua event Refused) and the capture stops.
FIXTURE_WARP = """     <warp object="player.ship" sector="player.sector">
      <position x="0m" y="100km" z="0m"/><rotation yaw="0deg" pitch="0deg" roll="0deg"/>
     </warp>
"""
FIXTURE_BESIDE = """     <!-- capture copy, a start inside a station: the capture seated the player and undocked its ship, which has just
          left the dock; ship and fixture go to the free space nearest to it (2 km free: the ship and the formation) -->
     <get_safe_pos result="$at" sector="player.sector" object="player.ship" radius="2km"/>
     <do_if value="not @$at">
      <get_safe_pos result="$at" sector="player.sector" object="player.ship" radius="1200m"/>
     </do_if>
     <debug_text text="'[X4LAN] NATIVE_GATE FIXTURE beside ship=%s in=%s dock=%s at=%s'.[player.ship.knownname, @player.ship.container.knownname, @player.ship.dock, @$at]"/>
     <warp object="player.ship" sector="player.sector">
      <position x="$at.x" y="$at.y" z="$at.z"/><rotation yaw="0deg" pitch="0deg" roll="0deg"/>
     </warp>
"""
FIXTURE_END = """     <debug_text text="'[X4LAN] NATIVE_GATE FIXTURE spawned=%s'.[$ships.count]"/>
    </do_if>
"""
FIXTURE_REFUSED = """     <debug_text text="'[X4LAN] NATIVE_GATE FIXTURE spawned=%s'.[$ships.count]"/>
    </do_if>
    <do_else>
     <!-- capture copy: the guard refused the Spawn; the capture script stops with this reason -->
     <debug_text text="'[X4LAN] NATIVE_GATE FIXTURE refused module=%s ship=%s container=%s zone=%s'.[player.module, player.ship, @player.container.knownname, @player.zone.knownname]"/>
     <raise_lua_event name="'X4LAN_NativeGate.Refused'" param="'module=%s ship=%s container=%s'.[player.module, player.ship, @player.container.knownname]"/>
    </do_else>
"""
FIXTURE_PLACE = '<position x="if $i le 6 then -400m else 400m" y="100km" z="500m + (($i - 1) % 6) * 100m"/>'
FIXTURE_PLACE_BESIDE = ('<position x="$at.x + (if $i le 6 then -400m else 400m)" y="$at.y" '
                        'z="$at.z + 500m + (($i - 1) % 6) * 100m"/>')


def parse_config(text):
    values = {}
    for line in text.splitlines():
        m = LINE.match(line)
        if m:
            values[m[1]] = m[2]
    return values


def scenario_lines(scenario, mode='warp', super_=False, target='highway', trace=None):
    """The config block (Lua assignments) and the recommended relay tick count."""
    if scenario in ('missions', 'none'):
        if mode != 'warp' or super_ or target != 'highway' or trace:
            raise ValueError('highway options apply to the highway scenario only')
        if scenario == 'none':
            # Control run: the same overlay without any scenario fixture.
            return [], 1500
        return [HEADER, 'X4LAN_CONFIG.native_gate_missions = true'], 1800
    if scenario != 'highway':
        raise ValueError('scenario is missions or highway')
    if mode not in ('warp', 'fly') or target not in ('highway', 'beacon'):
        raise ValueError('highway mode is warp or fly, target is highway or beacon')
    lines = [HEADER, f'X4LAN_CONFIG.native_gate_highway = "{mode}"']
    if super_:
        lines.append('X4LAN_CONFIG.native_gate_highway_super = true')
    if target != 'highway':
        lines.append(f'X4LAN_CONFIG.native_gate_highway_target = "{target}"')
    if trace:
        first, last = trace
        if not 1 <= first <= last or last - first > 3600:
            raise ValueError('highway trace window is FIRST..LAST ticks, at most 3600 apart')
        lines.append(f'X4LAN_CONFIG.native_gate_highway_trace = {{{first},{last}}}')
    ticks = {('warp', False): 1500, ('warp', True): 2700, ('fly', False): 3000, ('fly', True): 4500}[mode, super_]
    return lines, ticks


def merged_config(base_text, scenario, lines):
    """Base config without scenario-owned keys, then the scenario block."""
    values = parse_config(base_text)
    if values.get('native_gate_hash') != '"battle"' or 'native_gate_snapshot_sha' not in values:
        raise ValueError('base overlay needs native_gate_hash = "battle" and a snapshot boot')
    refused = [key for key in REFUSED[scenario] if values.get(key) not in (None, 'false', 'nil')]
    if refused:
        raise ValueError(f'base overlay has options the {scenario} fixture excludes: ' + ', '.join(refused))
    kept = []
    for line in base_text.splitlines():
        m = LINE.match(line)
        if (m and m[1] in OWNED) or line == HEADER:
            continue
        kept.append(line)
    while kept and not kept[-1].strip():
        kept.pop()
    return '\n'.join(kept + lines) + '\n'


def _hash_manifest_file(path):
    try:
        st = path.stat()
        key = (st.st_dev, st.st_ino, st.st_size, st.st_mtime_ns) if st.st_ino else None
    except OSError:
        key = None
    if key is not None:
        with _MANIFEST_SHA_LOCK:
            cached = _MANIFEST_SHA_CACHE.get(key)
        if cached is not None:
            return cached
    digest = hashlib.sha256(path.read_bytes()).hexdigest()
    if key is not None:
        with _MANIFEST_SHA_LOCK:
            if len(_MANIFEST_SHA_CACHE) >= _MANIFEST_SHA_CACHE_MAX:
                _MANIFEST_SHA_CACHE.clear()
            _MANIFEST_SHA_CACHE[key] = digest
    return digest


def write_manifest(out):
    out = Path(out)
    files = [f for f in sorted(out.rglob('*')) if f.is_file() and f.name != 'x4lane-manifest.json']
    if len(files) >= 16:
        with ThreadPoolExecutor(max_workers=min(8, len(files))) as pool:
            digests = list(pool.map(_hash_manifest_file, files))
    else:
        digests = [_hash_manifest_file(f) for f in files]
    manifest = {str(f.relative_to(out)).replace('\\', '/'): dig for f, dig in zip(files, digests)}
    (out / 'x4lane-manifest.json').write_text(json.dumps(manifest, indent=2) + '\n', encoding='utf-8')


def gate_overlay(base):
    base = Path(base)
    config = base / 'ui/config.lua.append'
    files = (base / 'ui.xml.files').read_text(encoding='utf-8').split() if (base / 'ui.xml.files').is_file() else []
    if 'ui/native_gate_probe.lua' not in files or not config.is_file() or not (base / 'native/x4lan_gate_64.dll').is_file():
        raise ValueError('base is not a native gate overlay (probe, config or gate DLL missing)')
    return config


def copy_base(base, out):
    out = Path(out)
    if out.exists():
        raise ValueError(f'{out} exists; refusing to overwrite')
    shutil.copytree(base, out, ignore=shutil.ignore_patterns('x4lane-manifest.json'))
    return out


def watch_line(ids):
    """Config line for the read-only Gravidar contact watch (census_gravidar.py)."""
    if not 1 <= len(ids) <= 8 or len(set(ids)) != len(ids) or any(not re.fullmatch(r'[0-9a-f]{16}', i) or int(i, 16) == 0 for i in ids):
        raise ValueError('Gravidar watch takes 1..8 unique nonzero saved IDs (16 lowercase hex digits)')
    return 'X4LAN_CONFIG.native_gate_gravidar_watch = {' + ','.join(repr(i) for i in ids) + '}'


def build_overlay(scenario, base, out, lines, probe=None, gate_dll=None, watch=(), speech_game_time=False):
    """Copy a full-stack overlay, add the scenario MD and config block and this checkout's probe."""
    config = gate_overlay(base)
    if speech_game_time:
        lines = lines + ['X4LAN_CONFIG.native_gate_speech_game_time = true']
    if watch:
        if parse_config(config.read_text(encoding='utf-8')).get('native_gate_gravidar_key_all') != 'true':
            raise ValueError('the Gravidar watch rides native_gate_gravidar_key_all, which the base does not set')
        lines = lines + [watch_line(list(watch))]
    if gate_dll and not Path(gate_dll).is_file():
        raise ValueError(f'gate DLL {gate_dll} missing')
    text = merged_config(config.read_text(encoding='utf-8'), scenario, lines)
    out = copy_base(base, out)
    (out / 'md').mkdir(exist_ok=True)
    for name in MD.values():
        if (out / 'md' / name).is_file():
            (out / 'md' / name).unlink()  # a scenario MD without its config stays idle; drop it anyway
    if scenario in MD:
        shutil.copy2(DEV / MD[scenario], out / 'md' / MD[scenario])
    shutil.copy2(probe or DEV / 'native_gate_probe.lua', out / 'ui/native_gate_probe.lua')
    if gate_dll:
        shutil.copy2(gate_dll, out / 'native/x4lan_gate_64.dll')
    (out / 'ui/config.lua.append').write_text(text, encoding='utf-8')
    write_manifest(out)
    return out


STOP = re.compile(r'\[X4LAN\] NATIVE_GATE STOP .*?completed=(\d+)')


def session(text):
    """Scenario lines of the gated session and the completed tick (None without a STOP line).

    The relay ends the session with STOP; the clients keep running ungated afterwards
    (sc-highway2 logged a player zone change 190 ticks after STOP), so lines after it
    are not lockstep evidence. A frame's MD lines are logged before its STOP line."""
    out = []
    for line in text.splitlines():
        m = STOP.search(line)
        if m:
            return out, int(m.group(1)), sum(1 for rest in text[text.index(line) + len(line):].splitlines() if PAYLOAD.search(rest))
        m = PAYLOAD.search(line)
        if m:
            out.append(m.group(1))
    return out, None, 0


def payloads(text):
    return session(text)[0]


def compare(texts):
    """Return (ok, details) for the ordered scenario lines of several client logs (gated session only)."""
    sessions = [session(t) for t in texts]
    ends = ', '.join(f'client {i} stop={s[1]} after={s[2]}' for i, s in enumerate(sessions, 1))
    # Per-tick traces and event-timed lines are separate streams: an event line that moves
    # by a tick must not be reported as a trace difference (and the other way round).
    streams = {'events': [[l for l in s[0] if not l.startswith('NATIVE_GATE HIGHWAY_TRACE ')] for s in sessions],
               'trace': [[l for l in s[0] if l.startswith('NATIVE_GATE HIGHWAY_TRACE ')] for s in sessions]}
    failures = []
    for stream, lines in streams.items():
        reference = lines[0]
        for index, other in enumerate(lines[1:], 2):
            mismatch = next(((row, a, b) for row, (a, b) in enumerate(zip(reference, other), 1) if a != b), None)
            if mismatch:
                failures.append(f'{stream}: client {index} differs at line {mismatch[0]}: {mismatch[1]!r} != {mismatch[2]!r}')
            elif len(reference) != len(other):
                failures.append(f'{stream}: client {index} has {len(other)} lines, client 1 has {len(reference)}')
    if failures:
        return False, '; '.join(failures) + f' ({ends})'
    reference = sessions[0][0]
    kinds = {}
    for line in reference:
        parts = line.split() + ['']
        kind = parts[1] if '=' in parts[2] or not parts[2] else ' '.join(parts[1:3])
        kinds[kind] = kinds.get(kind, 0) + 1
    summary = ', '.join(f'{k}={v}' for k, v in sorted(kinds.items()))
    return True, f'{len(reference)} identical lines on {len(texts)} clients ({summary}; {ends})'


# A player session's capture has no fixture (fixture 'none', x4ls new-session since 24 Nov): its Spawn cue makes no
# ships and leaves the player's ship where the start put it, and the session's play overlay names no fixture, so the
# gate binds none (native_gate_snapshot_fixture absent: session/snapshot_fixture.h only binds a configured one). The
# battle form (census and sandbox overlays) warps the player's ship 100 km up beside six Argon and six Xenon fighters
# that the play overlay sends at each other: a two-PC game of 24 Nov saw them at the Terran cadet start, the players
# about 150 km from the start's own place, and player 2 in one of those fighters.
NONE_WARP = re.compile(r'\n *<warp object="player\.ship" sector="player\.sector">\s*<position x="0m" y="100km" z="0m"/>'
                       r'<rotation yaw="0deg" pitch="0deg" roll="0deg"/>\s*</warp>')
NONE_SHIPS = ('<do_all exact="12" counter="$i">', '<do_all exact="0" counter="$i">')
FIXTURES = ('battle', 'none')


def capture_battle_md(gamestart, allowed=None, form='space', fixture='battle'):
    """The battle fixture MD with its gamestart guard changed (capture overlays only). allowed: the starts a caller has
    checked itself (native_gate_session_start.py classifies every stock start); default STARTS. form 'docked' (also
    for 'seat': the player is seated before the Spawn): no warp, the fixture is placed in the free space nearest to the
    player's ship (FIXTURE_BESIDE), and a refused Spawn answers why (FIXTURE_REFUSED). fixture 'none': the Spawn cue
    makes no ships; the space form moves nothing (NONE_WARP), a docked or seated start's ship still goes beside the
    station it left; the cues after it stay the file's own."""
    if gamestart not in (STARTS if allowed is None else allowed) or not re.fullmatch(r'[a-z][a-z0-9_]*', gamestart or ''):
        raise ValueError(f'unsupported gamestart {gamestart!r}; see the starts command')
    if form not in ('space', 'docked', 'seat', 'foot', 'shipless'):
        raise ValueError(f'capture form {form!r}')
    if form == 'shipless':   # on foot with no ship of its own: the capture moves and makes nothing, as for 'foot'
        form = 'foot'
    if form == 'foot' and fixture != 'none':
        raise ValueError("capture form 'foot' takes no fixture (the player is on foot: nothing to place the ships beside)")
    if fixture not in FIXTURES:
        raise ValueError(f'fixture {fixture!r}')
    text = (DEV / 'native_gate_battle.xml').read_text(encoding='utf-8')
    if text.count(MODULE_GUARD) != 1:
        raise ValueError('battle fixture gamestart guard not found exactly once')
    guard = f"player.module == '{gamestart}'"
    if form == 'foot':   # the player on foot beside its ship: the Spawn needs no player ship (it makes nothing, moves nothing)
        spawn_guard = MODULE_GUARD + ' and player.ship"'
        if text.count(spawn_guard) != 1:
            raise ValueError('battle fixture Spawn guard not of the known shape')
        text = text.replace(spawn_guard, guard + '"')
    elif form == 'space':
        text = text.replace(MODULE_GUARD, guard)
    else:
        spawn_guard = MODULE_GUARD + ' and player.ship"'
        for part in (spawn_guard, FIXTURE_WARP, FIXTURE_PLACE, FIXTURE_END):
            if text.count(part) != 1:
                raise ValueError('battle fixture Spawn cue not of the known shape (guard, warp, fixture place, end)')
        text = text.replace(MODULE_GUARD, guard)
        text = text.replace(FIXTURE_WARP, FIXTURE_BESIDE)
        text = text.replace(FIXTURE_PLACE, FIXTURE_PLACE_BESIDE)
        text = text.replace(FIXTURE_END, FIXTURE_REFUSED)
    if fixture == 'battle':
        return text
    # fixture 'none': no fixture ships; the space form's warp 100 km up goes too (a docked or seated start's ship still
    # goes to the free space beside the station it just left)
    head, sep, rest = text.partition('<cue name="Engage">')
    warps = len(NONE_WARP.findall(head))
    if not sep or warps != (1 if form in ('space', 'foot') else 0) or head.count(NONE_SHIPS[0]) != 1:
        raise ValueError("battle fixture: the Spawn cue's warp or ship loop not found exactly once")
    return NONE_WARP.sub('', head).replace(*NONE_SHIPS) + sep + rest


def build_capture_overlay(gamestart, fixedtick_dll, out, allowed=None, extra_md=None, extra_config=(), form='space',
                          fixture='battle'):
    """Overlay for tools/dev/native_gate_lane.py --capture-snapshot with another gamestart. extra_md: {name: text} of
    further MD files (the session tool's hulls); extra_config: further config lines. Without a fixed-tick DLL
    the capture runs at the normal frame rate (native_gate_snapshot_fixed = false). form, fixture: capture_battle_md
    (fixture 'none': the capture expects no fixture ships: native_gate_snapshot_no_fixture)."""
    md = capture_battle_md(gamestart, allowed, form, fixture=fixture)
    fixedtick_dll = Path(fixedtick_dll) if fixedtick_dll else None
    if fixedtick_dll and not fixedtick_dll.is_file():
        raise ValueError(f'fixed-tick DLL {fixedtick_dll} missing')
    out = Path(out)
    if out.exists():
        raise ValueError(f'{out} exists; refusing to overwrite')
    extra_md = dict(extra_md or {})
    for name in extra_md:
        if not re.fullmatch(r'[a-z0-9_]+\.xml', name) or name == 'native_gate_battle.xml':
            raise ValueError(f'capture MD name {name!r}')
    for directory in ('md', 'native', 'ui'):
        (out / directory).mkdir(parents=True)
    (out / 'md/native_gate_battle.xml').write_text(md, encoding='utf-8')
    for name, text in sorted((extra_md or {}).items()):
        (out / 'md' / name).write_text(text, encoding='utf-8')
    if fixedtick_dll:
        shutil.copy2(fixedtick_dll, out / 'native/x4lan_fixedtick_64.dll')
    shutil.copy2(DEV / 'native_gate_snapshot.lua', out / 'ui/native_gate_snapshot.lua')
    (out / 'ui.xml.files').write_text('ui/native_gate_snapshot.lua\n', encoding='utf-8')
    (out / 'ui/config.lua.append').write_text(
        'X4LAN_CONFIG.enabled = false\nX4LAN_CONFIG.test_profile = "45841"\n'
        'X4LAN_CONFIG.native_gate_snapshot = "capture"\n'
        f'X4LAN_CONFIG.native_gate_snapshot_gamestart = "{gamestart}"\n'
        + ('' if fixedtick_dll else 'X4LAN_CONFIG.native_gate_snapshot_fixed = false\n')
        + ('X4LAN_CONFIG.native_gate_snapshot_no_fixture = true\n' if fixture == 'none' else '')
        + ''.join(line + '\n' for line in extra_config), encoding='utf-8')
    write_manifest(out)
    return out


def digest(path):
    """SHA-256 of a file, read in pieces: hashlib.file_digest came with Python 3.11, a Linux player may have 3.10."""
    sha = hashlib.sha256()
    with open(path, 'rb') as f:
        while piece := f.read(1 << 20):
            sha.update(piece)
    return sha.hexdigest()


SAVE_ID = re.compile(r'\[0x[0-9a-f]{1,16}\]')


WALKABLE = ('room', 'dockingbay')   # where X4's own player walks outside a ship (snapshot_header)


def _is_ship(element):
    return (element.get('class') or '').startswith('ship_') or element.get('class') == 'spacesuit'


def _of_another(components, ship):
    """For the players' own ship around X4's own player (or one without an owner in the save): {}, or {'around': {last, room,
    place, place_macro}} when it stands in a room there or controlled another ship last (a guest aboard the ship another
    player flies: milestone.slot1_own_ship); else whose it is, the ship
    X4's player last controlled and where it stands in it ({owner, last, room, place, place_macro}): a host on foot aboard a
    story's carrier (GitHub issue 47). A continue gives slot 1 a ship of its own then (launcher milestone.slot1_own_ship)."""
    owner = ship.get('owner')
    if ship.get('class') == 'spacesuit':
        return {}
    last = components[-1].get('lastcontrolled') or ''
    room = next((s for s in reversed(components[:-1]) if s.get('class') in WALKABLE), None) or {}
    saved = lambda i: f'{int(i[3:-1], 16):016x}' if SAVE_ID.fullmatch(i or '') else None
    at = {'last': saved(last), 'room': saved(room.get('id')), 'place': room.get('class'), 'place_macro': room.get('macro')}
    if not owner or owner == 'player':
        return {'around': at} if at['room'] or at['last'] and at['last'] != saved(ship.get('id')) else {}
    return {'owner': owner, **at}


def _not_ours(ship):
    """{} for a ship of the players' (or one without an owner in the save); else {'given': its owner}: X4's player stands
    outside the ship it flew last and that one is somebody else's by now (given to another player, sold). A continue does
    not make it player 1's again (launcher milestone.slot1_own_ship)."""
    owner = ship.get('owner')
    return {} if not owner or owner == 'player' or ship.get('class') == 'spacesuit' else {'given': owner}


class _NotLines(Exception):
    """A save whose head is not as X4 writes it (snapshot_header then reads it with ElementTree)."""


INFO_LINE = re.compile(rb'\n[ \t]*<info>')
INFO_END = re.compile(rb'\n[ \t]*</info>')
PLAYER_CLASS = b'class="player"'


def _info_of(block):
    """The savegame's <info> <game> attributes from the save's first block: the first <info> line, directly after the
    <savegame> line, through its </info> line, read by ElementTree; _NotLines for any other shape."""
    import native_gate_save_lines as save_lines
    start = INFO_LINE.search(block)
    if start is None or not save_lines.shaped(block) or block[:start.start()].strip().split(b'\n')[-1].strip()[:9] != b'<savegame' \
            or b'<component' in block[:start.start()]:
        raise _NotLines()
    end = INFO_END.search(block, start.end())
    if end is None:
        raise _NotLines()
    stop = block.find(b'\n', end.end())
    info = {}
    for child in ET.fromstring(block[start.end() - len(b'<info>'):stop if stop >= 0 else len(block)].strip()):
        if child.tag == 'game':
            info = {k: child.get(k) for k in ('start', 'seed', 'version', 'build', 'time')}
    return info


def _header_lines(path, ship=None, shipless=False):
    """snapshot_header on the save's component lines (native_gate_save_lines: 11 Dec, the ElementTree pass took 3.2 s of
    a 54 MB save's continue): the same answers and refusals, the attributes of a component and its ancestors read only at
    X4's own player."""
    import native_gate_save_lines as save_lines
    info, stack, wanted, first = None, [], None, True
    ship_id = (ship or '').strip().lower()
    for block in save_lines.blocks(path):
        if first:
            info, first = _info_of(block), False
        for m in save_lines.LINE.finditer(block):
            if m.group(1):
                if not m.group(2) and stack:
                    stack.pop()
                continue
            raw = m.group(2)
            if PLAYER_CLASS in raw:
                element = save_lines.attributes(raw)
                if element.get('class') == 'player':
                    components = [save_lines.attributes(r) for r in stack] + [element]
                    found = next((s for s in reversed(components) if _is_ship(s)), None)
                    sector = next((s for s in reversed(components) if s.get('class') == 'sector'), None)
                    if shipless:
                        room = next((s for s in reversed(components[:-1]) if s.get('class') in WALKABLE), None)
                        rid = room.get('id', '') if room is not None else ''
                        player = {'ship': None, 'macro': None, 'sector': sector.get('macro') if sector is not None else None,
                                  'aboard': False, 'room': f'{int(rid[3:-1], 16):016x}' if SAVE_ID.fullmatch(rid) else None,
                                  'place': room.get('class') if room is not None else None, 'shipless': True}
                    elif found is None:
                        player = _last_controlled_lines(path, _walks_at(components, ship_id))
                    else:
                        if not SAVE_ID.fullmatch(found.get('id', '')):
                            raise ValueError('snapshot player is not inside a ship')
                        player = {'ship': f'{int(found.get("id")[3:-1], 16):016x}', 'macro': found.get('macro'),
                                  'sector': sector.get('macro') if sector is not None else None, **_of_another(components, found)}
                    if not info.get('start'):
                        raise ValueError('snapshot header or player ship missing')
                    return {**info, 'player': player}
            if not m.group(0).rstrip().endswith(b'/>'):
                stack.append(raw)
    raise ValueError('snapshot header or player ship missing')


def _walks_at(components, ship_id):
    """Where X4's own player walks and the ship it last controlled ({id, room, place, place_macro}); components: its
    enclosing components' attributes, its own last; ship_id: the sidecar's ship of the slot or ''."""
    last = components[-1].get('lastcontrolled') or ''
    if not SAVE_ID.fullmatch(last) and ship_id and re.fullmatch(r'[0-9a-f]{1,16}', ship_id):
        last = f'[0x{int(ship_id, 16):x}]'   # the sidecar's ship of the slot
    room = next((s for s in reversed(components[:-1]) if s.get('class') in WALKABLE), None)
    if not SAVE_ID.fullmatch(last) or room is None or not SAVE_ID.fullmatch(room.get('id', '')):
        where = room.get('class') if room is not None else components[-2].get('class') if len(components) > 1 else '-'
        raise ValueError(f'snapshot player is not inside a ship (on foot under a {where}, '
                         f"{'no' if not SAVE_ID.fullmatch(last) else 'a'} last controlled ship)")
    return {'id': last, 'room': f'{int(room.get("id")[3:-1], 16):016x}', 'place': room.get('class'),
            'place_macro': room.get('macro')}


def header_of(first, components, ship, chain_of):
    """snapshot_header from what a look gave (native_gate_save_look): the save's first block, X4's own player's enclosing
    components and chain_of(number), those of another component. LookupError for anything the passes above must judge."""
    try:
        info = _info_of(first)
    except _NotLines:
        raise LookupError('the save has another head') from None
    if not info.get('start') or components[-1].get('class') != 'player':
        raise LookupError("no start, or X4's own player is no player object")
    sector = next((s for s in reversed(components) if s.get('class') == 'sector'), {})
    found = next((s for s in reversed(components) if _is_ship(s)), None)
    if found is not None:
        if not SAVE_ID.fullmatch(found.get('id', '')):
            raise LookupError('a ship without an ID')
        return {**info, 'player': {'ship': f'{int(found["id"][3:-1], 16):016x}', 'macro': found.get('macro'), 'sector': sector.get('macro'),
                                   **_of_another(components, found)}}
    try:
        wanted = _walks_at(components, (ship or '').strip().lower())
    except ValueError as error:
        raise LookupError(str(error)) from None
    chain = chain_of(int(wanted['id'][3:-1], 16))
    if not chain or not _is_ship(chain[-1]):
        raise LookupError('the last controlled ship is no ship of the save')
    sector = next((s for s in reversed(chain[:-1]) if s.get('class') == 'sector'), {})
    return {**info, 'player': {'ship': f'{int(wanted["id"][3:-1], 16):016x}', 'macro': chain[-1].get('macro'), 'sector': sector.get('macro'),
                               'aboard': False, 'room': wanted['room'], 'place': wanted['place'], 'place_macro': wanted['place_macro'],
                               **_not_ours(chain[-1])}}


def _last_controlled_lines(path, wanted):
    """_last_controlled on the save's component lines."""
    import native_gate_save_lines as save_lines
    stack, key = [], b'id="' + wanted['id'].encode() + b'"'
    for block in save_lines.blocks(path):
        for m in save_lines.LINE.finditer(block):
            if m.group(1):
                if not m.group(2) and stack:
                    stack.pop()
                continue
            raw = m.group(2)
            if key in raw:
                element = save_lines.attributes(raw)
                if element.get('id') == wanted['id']:
                    if not _is_ship(element):
                        raise ValueError(f"snapshot player is on foot and its last controlled object {wanted['id']} is not a ship")
                    sector = next((s for s in (save_lines.attributes(r) for r in reversed(stack)) if s.get('class') == 'sector'), None)
                    return {'ship': f'{int(wanted["id"][3:-1], 16):016x}', 'macro': element.get('macro'),
                            'sector': sector.get('macro') if sector is not None else None, 'aboard': False,
                            'room': wanted['room'], 'place': wanted.get('place') or 'room', 'place_macro': wanted.get('place_macro'), **_not_ours(element)}
            if not m.group(0).rstrip().endswith(b'/>'):
                stack.append(raw)
    raise ValueError(f"snapshot player is on foot and its last controlled ship {wanted['id']} is not in the save")


def snapshot_header(path, ship=None, shipless=False):
    """Read-only: savegame start/seed/build and the player's ship (the spacesuit it is out in) and sector.

    X4's own player on foot outside any ship (walking on a station: the owner's desync save of 9 Dec, player 1 in a
    station corridor, its corvette docked there): its ship is the one it last controlled (the player component's
    lastcontrolled), wherever that ship is; 'aboard' False then and 'room' the room it stands in. The session starts with
    player 1 walking where it stood (the gate's pfoot_walking_start needs a room only) and that ship as slot 1's.

    The place it walks may be a station's dock pad as well (WALKABLE: the owner's save of 10 Dec after a view bug, player 1
    walking, movement firstperson, under the 'player' connection of an M dockingbay of a trade station, its corvette out in
    space); 'place' names the class. ship: the slot's ship from the session's sidecar (slots.1.ship, 16 hex digits), taken
    when the player object names no lastcontrolled ship.

    Read on the save's component lines (_header_lines); a save whose head is not as X4 writes it with ElementTree
    (_header_tree, the reading until 11 Dec).

    A session capture of an on-foot start (base form 'foot', 15 Dec: trade, scientist, terran2) names the start's ship,
    which X4's player never controlled, in the save itself (FOOT_SHIP: our capture MD's completed cue variable): taken
    when the player object names no usable last controlled ship and no sidecar ship is given.

    shipless: a shipless start's capture (base form 'shipless': Queen's Herald, Stranded, Boso): the player owns no ship
    and may stand inside another faction's: no ship is looked for; player ship and macro None, the sector the player is
    in, aboard False, room / place where it stands (None when it stands in none of WALKABLE)."""
    if shipless:
        return _header_lines(path, shipless=True)
    try:
        return _header_read(path, ship)
    except ValueError as error:
        if ship or 'on foot' not in str(error):
            raise
        found = foot_ship(path)
        if not found:
            raise
        return _header_read(path, found)


def _header_read(path, ship):
    try:
        return _header_lines(path, ship)
    except _NotLines:
        return _header_tree(path, ship)


FOOT_SHIP = ('X4LAN_SessionSeat', 'Foot', '$ship')   # native_gate_session_start.FOOT_CUE in SEAT_SCRIPT
_FOOT_VALUE = re.compile(r'<value name="\$ship" type="component" value="\[0x([0-9a-f]{1,16})\]"')


def foot_ship(path):
    """The ship a 'foot' capture named in the save (FOOT_SHIP), 16 hex digits, or None. One read of the save's lines."""
    script, cue, _ = FOOT_SHIP
    in_script = in_cue = False
    with gzip.open(path, 'rt', encoding='utf-8', errors='replace') as source:
        for line in source:
            if not in_script:
                in_script = '<script name="%s"' % script in line
                continue
            if '</script>' in line:
                return None
            if '<cue name="%s"' % cue in line:
                in_cue = 'state="complete"' in line
                continue
            if in_cue:
                m = _FOOT_VALUE.search(line)
                if m:
                    return f'{int(m.group(1), 16):016x}'
                if '</cue>' in line:
                    in_cue = False
    return None


def _header_tree(path, ship=None):
    """snapshot_header with ElementTree."""
    info, player, stack, wanted = {}, None, [], None
    ship_id = (ship or '').strip().lower()
    with gzip.open(path, 'rb') as source:
        for event, element in ET.iterparse(source, events=('start', 'end')):
            if event == 'start':
                stack.append(element)
                if element.tag == 'game' and len(stack) == 3 and stack[1].tag == 'info':
                    info = {k: element.get(k) for k in ('start', 'seed', 'version', 'build', 'time')}
                if element.tag == 'component' and element.get('class') == 'player' and player is None and wanted is None:
                    components = [s for s in stack if s.tag == 'component']
                    ship = next((s for s in reversed(components) if _is_ship(s)), None)
                    sector = next((s for s in reversed(components) if s.get('class') == 'sector'), None)
                    if ship is None:
                        last = element.get('lastcontrolled') or ''
                        if not SAVE_ID.fullmatch(last) and ship_id and re.fullmatch(r'[0-9a-f]{1,16}', ship_id):
                            last = f'[0x{int(ship_id, 16):x}]'   # the sidecar's ship of the slot
                        room = next((s for s in reversed(components[:-1]) if s.get('class') in WALKABLE), None)
                        if not SAVE_ID.fullmatch(last) or room is None or not SAVE_ID.fullmatch(room.get('id', '')):
                            where = room.get('class') if room is not None else components[-2].get('class') if len(components) > 1 else '-'
                            raise ValueError(f'snapshot player is not inside a ship (on foot under a {where}, '
                                             f"{'no' if not SAVE_ID.fullmatch(last) else 'a'} last controlled ship)")
                        wanted = {'id': last, 'room': f'{int(room.get("id")[3:-1], 16):016x}', 'place': room.get('class'),
                                  'place_macro': room.get('macro')}
                        if info.get('start'):
                            break   # the ship is looked up in a second pass (it may be before the player in the file)
                        continue
                    if not SAVE_ID.fullmatch(ship.get('id', '')):
                        raise ValueError('snapshot player is not inside a ship')
                    player = {'ship': f'{int(ship.get("id")[3:-1], 16):016x}', 'macro': ship.get('macro'),
                              'sector': sector.get('macro') if sector is not None else None, **_of_another(components, ship)}
                    break
                continue
            stack.pop()
            if stack:
                stack[-1].remove(element)
            element.clear()
    if wanted is not None:
        player = _last_controlled(path, wanted)
    if not info.get('start') or player is None:
        raise ValueError('snapshot header or player ship missing')
    return {**info, 'player': player}


def _last_controlled(path, wanted):
    """The ship X4's player on foot last controlled (snapshot_header): its id, macro and sector, aboard False."""
    stack = []
    with gzip.open(path, 'rb') as source:
        for event, element in ET.iterparse(source, events=('start', 'end')):
            if event == 'start':
                stack.append(element)
                if element.tag == 'component' and element.get('id') == wanted['id']:
                    if not _is_ship(element):
                        raise ValueError(f"snapshot player is on foot and its last controlled object {wanted['id']} is not a ship")
                    sector = next((s for s in reversed(stack) if s.tag == 'component' and s.get('class') == 'sector'), None)
                    return {'ship': f'{int(wanted["id"][3:-1], 16):016x}', 'macro': element.get('macro'),
                            'sector': sector.get('macro') if sector is not None else None, 'aboard': False,
                            'room': wanted['room'], 'place': wanted.get('place') or 'room', 'place_macro': wanted.get('place_macro'), **_not_ours(element)}
                continue
            stack.pop()
            if stack:
                stack[-1].remove(element)
            element.clear()
    raise ValueError(f"snapshot player is on foot and its last controlled ship {wanted['id']} is not in the save")


def snapshot_lines(path, fixture=True):
    """Config lines that bind a census overlay to this save (checksum, fixture, watch list). fixture False: a save without
    one (a player session's, fixture 'none'): the fixture key false, the player's ship alone on the watch list."""
    import build_native_gate_overlay as builder
    before = digest(path)
    fixture = builder.snapshot_fixture(path) if fixture else []
    header = snapshot_header(path)
    if digest(path) != before:
        raise ValueError('snapshot changed while reading it')
    watch = fixture + ([header['player']['ship']] if header['player']['ship'] not in fixture else [])
    lines = [f'X4LAN_CONFIG.native_gate_snapshot_sha = "{before}"']
    # without a fixture the key says false: absent, the defaults table (native_gate_defaults.lua) gives it snapshot 005's
    # twelve, and the gate stops at the load (rk5, 24 Nov: SNAPSHOT_BOUNDARY stage=bind_actor check=object:imports)
    lines.append('X4LAN_CONFIG.native_gate_snapshot_fixture = ' + ('{' + ','.join(repr(s) for s in fixture) + '}' if fixture else 'false'))
    if not fixture:   # the defaults table makes the false above absent: this key tells the probe (its battle sample)
        lines.append('X4LAN_CONFIG.native_gate_snapshot_no_fixture = true')
    lines.append('X4LAN_CONFIG.native_gate_world_hash_watch = {' + ','.join(repr(s) for s in watch) + '}')
    return lines, header


SNAPSHOT_KEYS = ('native_gate_snapshot_sha', 'native_gate_snapshot_fixture', 'native_gate_snapshot_no_fixture', 'native_gate_world_hash_watch')


def rebased_config(base_text, lines):
    values = parse_config(base_text)
    if 'native_gate_snapshot_sha' not in values or 'native_gate_snapshot_fixture' not in values:
        raise ValueError('base overlay needs the snapshot boot and its fixture manifest')
    for key in ('native_gate_npc_pilot',):
        if key in values:
            raise ValueError(f'base overlay has snapshot-005-specific option {key}; rebuild it for the new snapshot')
    replaced = {LINE.match(line)[1]: line for line in lines}
    kept = []
    for line in base_text.splitlines():
        m = LINE.match(line)
        if m and m[1] in SNAPSHOT_KEYS:
            if m[1] in replaced:
                kept.append(replaced.pop(m[1]))
            continue
        kept.append(line)
    while kept and not kept[-1].strip():
        kept.pop()
    kept += [line for key, line in replaced.items() if key != 'native_gate_world_hash_watch' or 'native_gate_world_hash_stride' in values]
    return '\n'.join(kept) + '\n'


def build_rebased(base, snapshot, out):
    config = gate_overlay(base)
    lines, header = snapshot_lines(snapshot)
    text = rebased_config(config.read_text(encoding='utf-8'), lines)
    out = copy_base(base, out)
    (out / 'ui/config.lua.append').write_text(text, encoding='utf-8')
    write_manifest(out)
    return out, header


def build_parser():
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    sub = p.add_subparsers(dest='command', required=True)
    common = argparse.ArgumentParser(add_help=False)
    common.add_argument('scenario', choices=('missions', 'highway', 'none'), help='none: control overlay without a scenario')
    common.add_argument('--mode', choices=('warp', 'fly'), default='warp', help='highway: warp to the entry (default) or fly there')
    common.add_argument('--super', dest='super_', action='store_true', help='highway: add the Grand Exchange superhighway stage')
    common.add_argument('--target', choices=('highway', 'beacon'), default='highway', help='highway: autopilot target')
    common.add_argument('--trace', type=int, nargs=2, metavar=('FIRST', 'LAST'),
                        help='highway: per-tick exact pose of the player ship and the convoy in this tick window')
    sub.add_parser('config', parents=[common], help='print the config block and relay ticks')
    overlay = sub.add_parser('overlay', parents=[common], help='copy a full-stack overlay and add the scenario')
    overlay.add_argument('--base', required=True)
    overlay.add_argument('--out', required=True)
    overlay.add_argument('--probe', help='probe to install (default: this checkout)')
    overlay.add_argument('--gate-dll', help='gate DLL to install (e.g. with the Gravidar watch)')
    overlay.add_argument('--speech-game-time', action='store_true',
                         help='complete speech lines on the game clock (native_gate_speech_game_time; needs a matching gate DLL)')
    overlay.add_argument('--gravidar-watch', action='append', default=[], metavar='SAVED_ID',
                         help='read-only Gravidar contact watch for a saved unit ID (repeat, up to 8)')
    c = sub.add_parser('compare', help='compare NATIVE_GATE MISSION/HIGHWAY lines across client logs')
    c.add_argument('logs', nargs='+')
    sub.add_parser('starts', help='list supported player starts for snapshot capture')
    cap = sub.add_parser('capture-overlay', help='overlay for native_gate_lane.py --capture-snapshot with another gamestart')
    cap.add_argument('--gamestart', required=True)
    cap.add_argument('--fixedtick-dll', help='optional; without it the capture runs at the normal frame rate')
    cap.add_argument('--out', required=True)
    info = sub.add_parser('snapshot-info', help='read-only: header, player ship and census config lines of a save')
    info.add_argument('snapshot')
    rebase = sub.add_parser('rebase', help='copy a full-stack overlay and bind it to another snapshot')
    rebase.add_argument('--base', required=True)
    rebase.add_argument('--snapshot', required=True)
    rebase.add_argument('--out', required=True)
    return p


def main(argv=None):
    p = build_parser()
    args = p.parse_args(argv)
    try:
        if args.command in ('config', 'overlay'):
            lines, ticks = scenario_lines(args.scenario, args.mode, args.super_, args.target, args.trace)
            if args.command == 'config':
                print('\n'.join(lines))
                print(f'-- copy tools/dev/{MD[args.scenario]} to <overlay>/md/; relay ticks: {ticks}' if args.scenario in MD else f'-- control: no scenario lines; relay ticks: {ticks}')
            else:
                out = build_overlay(args.scenario, args.base, args.out, lines, args.probe, args.gate_dll, args.gravidar_watch,
                                    args.speech_game_time)
                print(f'overlay {out}')
                print(f'relay ticks: {ticks}   (.local/census/run.sh <name> {out} b1,b2 {ticks})')
        elif args.command == 'compare':
            texts = [Path(path).read_text(encoding='utf-8', errors='replace') for path in args.logs]
            ok, details = compare(texts)
            print(('PASS ' if ok else 'FAIL ') + details)
            return 0 if ok else 1
        elif args.command == 'starts':
            for gamestart, note in STARTS.items():
                print(f'{gamestart:28} {"recommended " if gamestart in RECOMMENDED else ""}{note}')
        elif args.command == 'capture-overlay':
            out = build_capture_overlay(args.gamestart, args.fixedtick_dll, args.out)
            print(f'capture overlay {out}')
        elif args.command == 'snapshot-info':
            lines, header = snapshot_lines(args.snapshot)
            print(json.dumps(header, sort_keys=True))
            print('\n'.join(lines))
        else:
            out, header = build_rebased(args.base, args.snapshot, args.out)
            print(f'overlay {out} start={header["start"]} player_ship={header["player"]["ship"]} sector={header["player"]["sector"]}')
    except (ValueError, OSError, ET.ParseError) as error:
        p.error(str(error))
    return 0


if __name__ == '__main__':
    sys.exit(main())
