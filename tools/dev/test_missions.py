"""Test missions: small missions of our own, one per mission mechanic, played per player through a matrix of situations
(fresh, through a save and a continue, ...), with a pass/fail table. docs/TEST-MISSIONS.md.

    python tools/dev/test_missions.py list                       the missions and the situations
    python tools/dev/test_missions.py plan --cells CELLS          the plans of each session of the chain (Lua)
    python tools/dev/test_missions.py run --name N --cells CELLS --session-dir DIR --gate-dll DLL --machine big --slot big-a
    python tools/dev/test_missions.py report --name N             the table again from the fetched runs

CELLS: MISSION:OWNERS:SITUATIONS[;...], e.g. 'approach_object,approach_area:1,2:fresh,save1' (every combination).

What runs (docs/TEST-MISSIONS.md): the MD tools/dev/native_gate_test_missions.xml (script TestMissions) and its script
ops (tools/dev/native_gate_test_missions.lua: tm_offer, tm_accept, tm_drive, tm_look, tm_ping), carried by a test
session's overlay only (native_gate_test_missions = true). One chain of sessions plays every cell of a run:
  A  the session of DIR (x4ls new-session; a cadet session of the release check serves): player 2 (and 3) put into other
     clusters (players apart) unless --together; every cell's mission offered to its owner and accepted by the owner's
     client; the fresh cells driven (the owner's ship put at the target) and done; then, when a cell goes through a save,
     a person's save by client 1 (the Multiplayer page's Save, mp_save).
  B  x4ls continue of A's save (on this PC: no X4), played: every mission looks (its references after the continue),
     pings (an event on the held player object), the save1 cells are driven; a save again when a cell goes through two.
  C  the continue of B's save: the save2 cells driven.
Live runs go to another test PC (tools/dev/laptop_run.py push/play, the slot's lock); each session is one run under
17.5 minutes. The verdict of a cell: its rows (TESTMISSION ...) offered, accepted, step1 in A; done after its drive in
its last session; equal on every client; the session in sync (no DESYNC, every client's WORLD_HASH rows equal). The
first failing row is named. Situations not built yet are 'not-run' with the reason.
"""
import argparse
import json
import math
import os
import re
import shutil
import subprocess
import sys
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
DEV = ROOT / 'tools/dev'
WORK = ROOT / '.local/tm'

# ---------------------------------------------------------------------------------------------------------------------
# The overlay's files (native_gate_players.py ships them in a test session only).
KEY = 'native_gate_test_missions'
MD_FILE = 'md/native_gate_test_missions.xml'
LUA_FILE = 'ui/native_gate_test_missions.lua'


def wanted(sets):
    """A test session: native_gate_test_missions=true among the overlay's --set items."""
    for item in sets or ():
        key, sep, value = str(item).partition('=')
        if sep and key.strip() == KEY:
            return value.strip() == 'true'
    return False


def ship(out, order):
    """The MD and the ops into an overlay folder; ui.xml.files' order with the ops right after the mission bot's files
    (they register through X4LAN_MISSION_BOT.op)."""
    out = Path(out)
    for name in (MD_FILE, LUA_FILE):
        (out / name).parent.mkdir(parents=True, exist_ok=True)
        shutil.copy2(DEV / Path(name).name, out / name)
    order = [name for name in order if name != LUA_FILE]
    bots = [i for i, name in enumerate(order) if re.fullmatch(r'ui/native_gate_(mission_bot|bot_\w+)\.lua', name)]
    at = bots[-1] + 1 if bots else len(order)
    return order[:at] + [LUA_FILE] + order[at:]


# ---------------------------------------------------------------------------------------------------------------------
# The missions and the situations.
# id -> (what the player does, what the step waits in, kind, drives). kind: 'drive' the step is done by tm_drive (drives:
# how many, one per step); 'self' it ends by itself 5 s after the accept (judged by every client's active mission);
# 'timer' it ends by itself 90 s after the accept (done in its last session); 'fail' it must fail at its time limit.
MISSIONS = {
    'approach_object': ('fly within 1 km of an object 8 km off', 'md.LIB_Generic.ApproachObject_Handler (ApproachObject: default player.entity)', 'drive', 1),
    'approach_area': ('fly into a 1 km sphere 8 km off', 'md.LIB_Generic.ApproachLocation_Handler (ApproachObject: default player.entity)', 'drive', 1),
    'enter_sector': ('be in another sector', 'md.LIB_Generic.ReachedSector (TargetObject: default player.entity; an event on the object)', 'drive', 1),
    'destroy': ('the object 8 km off destroyed', 'a listener on the object (event_object_destroyed), made at the accept', 'drive', 1),
    'chain': ('approach an object, then fly into an area beyond it; briefing, guidance, reward', 'ApproachObject_Handler, then ApproachLocation_Handler', 'drive', 2),
    'deploy': ('launch a satellite near where the ship was at the accept (the ship put back there, a satellite stocked, '
               "the ship menu's launch)", "md.RML_DeployInPlace.DeployInPlace (the generic missions' library)", 'drive', 1),
    'quick': ("nothing: it completes 5 s after the accept with the stock end (the next mission made active); every client's "
              "active mission must stay its own player's, also after a continue", 'no library (remove_mission activate=next)', 'self', 0),
    'wait': ('nothing: a step that waits 90 s', 'a delay', 'timer', 0),
    'protect': ('the object 8 km off not destroyed for 90 s', 'a listener on the object and a delay', 'timer', 0),
    'timeout': ('nothing: the time limit (90 s) runs out', 'update_mission endtime and a delay: must FAIL (why=timeout)', 'fail', 0),
    'shared_approach': ('a step NOBODY owns (made outside every scope, as a stock prelude step) near the owner ship: the '
                        'owner flies there while player 1 is far away; it must fire once, for the owner (the coop decision)',
                        'ApproachObject_Handler (default player.entity = player 1) and a poll of player.sector / distanceto', 'shared', 1),
}
# situation -> (sessions it spans, the tag of its missions, not built yet: why)
SITUATIONS = {
    'fresh': (1, 'f', None),
    'save1': (2, 's1', None),
    'save2': (3, 's2', None),
    'host_other': (2, 'h', 'continue hosted by the other player: agent hostslot (contrib/ferrite-hostslot), not merged'),
    'absent': (2, 'a', 'the owner stood in while the other plays: no stand-in for a scripted client yet'),
    'join': (2, 'j', 'a hot join or resync reload mid-mission: agent resync, not in sync yet'),
}
# where each tag's targets lie (approach missions): distinct places, so that one drive never finishes another mission
AXES = {('approach_object', 'f'): '+x', ('approach_object', 's1'): '-x', ('approach_object', 's2'): '+y',
        ('approach_area', 'f'): '+z', ('approach_area', 's1'): '-z', ('approach_area', 's2'): '-y',
        ('chain', 'f'): '+x', ('chain', 's1'): '-x', ('chain', 's2'): '+y',
        ('shared_approach', 'f'): '+z', ('shared_approach', 's1'): '-z', ('shared_approach', 's2'): '-y',
        ('deploy', 'f'): '+z', ('deploy', 's1'): '-z', ('deploy', 's2'): '-x'}
# what a drive does beside tm_drive: (who: 'all' every plan | 'own' the owner's, ticks after the tm_drive, op, args...);
# OWNER stands for the owner's slot
OWNER = '<owner>'
DRIVE_OPS = {'deploy': (('all', 30, 'launch_stock', OWNER, 'eq_arg_satellite_01_macro', 1),
                        ('own', 120, 'launch', 'satellite', 'eq_arg_satellite_01_macro'))}
# missions whose targets lie further off than the approach missions' (8 km): 16 km, so their area never holds another's
FAR = {'chain': 16, 'destroy': 4, 'protect': 4, 'shared_approach': 12, 'deploy': 30}
# enter_sector: each tag its own sector (a ship warped there completes that tag's step only)
SECTORS = {'f': 'cluster_14_sector001_macro', 's1': 'cluster_47_sector001_macro', 's2': 'cluster_08_sector001_macro'}
# players apart (every live test): slot k's ship into its own cluster at A's start
APART = {2: ('cluster_01_sector001_macro', 12000, 2000, 12000), 3: ('cluster_49_sector001_macro', -12000, 1000, 9000)}
KM = 8


def parse_cells(text):
    """[(mission, owner, situation)] of 'M[,M]:K[,K]:S[,S];...'."""
    cells = []
    for part in [p for p in (text or '').split(';') if p.strip()]:
        fields = part.strip().split(':')
        if len(fields) != 3:
            raise SystemExit('a cell group is MISSIONS:OWNERS:SITUATIONS, got %r' % part)
        for m in fields[0].split(','):
            if m not in MISSIONS:
                raise SystemExit('unknown mission %r (list: %s)' % (m, ', '.join(MISSIONS)))
            for k in fields[1].split(','):
                if not k.isdigit() or not 1 <= int(k) <= 8:
                    raise SystemExit('owner %r: a slot 1..8' % k)
                for s in fields[2].split(','):
                    if s not in SITUATIONS:
                        raise SystemExit('unknown situation %r (list: %s)' % (s, ', '.join(SITUATIONS)))
                    if (m, int(k), s) not in cells:
                        cells.append((m, int(k), s))
    return cells


def runnable(cells):
    return [c for c in cells if SITUATIONS[c[2]][2] is None]


def chain_length(cells):
    return max([SITUATIONS[s][0] for _, _, s in runnable(cells)] or [1])


# ---------------------------------------------------------------------------------------------------------------------
# Plans. Plan ticks: the session's tick = plan tick + 40 (the pilot window's start).
OFFER_AT, OFFER_EVERY, ACCEPT_AFTER = 240, 15, 90
DRIVE_EVERY, SAVE_WAIT = 45, 2100
# the timer missions' time (wait, protect, timeout) per tag, in seconds: a save1 timer must end after A's save and in B,
# a save2 timer after B's save and in C (the saves come some 90 and 60 s into their sessions)
TIMERS = {'f': 90, 's1': 240, 's2': 420, 'h': 240, 'a': 240, 'j': 240}


def offer_entry(tick, cell):
    m, k, s = cell
    tag = SITUATIONS[s][1]
    if m == 'enter_sector':
        return [tick, 'tm_offer', m, k, tag, SECTORS[tag], KM]
    return [tick, 'tm_offer', m, k, tag, AXES.get((m, tag), '+x'), FAR.get(m, KM), TIMERS[tag]]


SAVE_DELAY = 140          # a person's save: its tick after the ask (2 s plus 60 ticks), and the window's start
ACCEPTED_BY = 1500       # every timer mission of A is accepted by this plan tick (the ordinary missions come first)


def save_ticks(cells, index, players, together=False):
    """The plan ticks of the saves of the sessions before `index`."""
    out = []
    for i in range(index):
        plans, _, _ = session_plans(cells, i, players, together)
        out.append(next(e[0] for e in plans[0] if e[1] == 'mp_save'))
    return out


def session_plans(cells, index, players, together=False):
    """(plans: one list of entries per client, last plan tick, what happens) of session `index` (0 = A) of the chain."""
    cells = runnable(cells)
    plans = [[] for _ in range(players)]
    notes = []

    def every(entry):
        for plan in plans:
            plan.append(list(entry))
            if entry[1] == 'tm_look':          # each client's own active mission beside every look (scoped: its own read)
                plan.append([entry[0] + 1, 'tm_active'])

    length = chain_length(cells)
    t = 60
    if index == 0:
        if not together:
            for k, (sector, x, y, z) in APART.items():
                if k <= players:
                    every([t, 'sector_warp', k, sector, x, y, z])
                    notes.append('player %d into %s' % (k, sector))
        t = OFFER_AT
        # storysat class 1: each owner keeps one waiting mission of its own active (its anchor: the longest-lived drive
        # mission), and its quick missions, made active one at a time after every other offer, end while the other
        # player's anchor is active; X4 then picks the next active mission, which must be the owner's own or none
        ordinary = [c for c in cells if MISSIONS[c[0]][2] != 'self']
        quick = sorted([c for c in cells if MISSIONS[c[0]][2] == 'self'], key=lambda c: (c[1], SITUATIONS[c[2]][0]))
        anchors = {}
        for cell in ordinary:
            if MISSIONS[cell[0]][2] == 'drive':
                best = anchors.get(cell[1])
                if best is None or SITUATIONS[cell[2]][0] > SITUATIONS[best[2]][0]:
                    anchors[cell[1]] = cell
        for cell in ordinary:
            entry = offer_entry(t, cell)
            if MISSIONS[cell[0]][2] == 'shared':   # nobody's: made in the probe's own frame, no offer to accept
                every(['tm_shared' if i == 1 else v for i, v in enumerate(entry)])
            else:
                every(entry)
                plans[cell[1] - 1].append([t + ACCEPT_AFTER, 'tm_accept', cell[0], cell[1], SITUATIONS[cell[2]][1]])
                if anchors.get(cell[1]) == cell:   # made active as a person takes a mission
                    plans[cell[1] - 1].append([t + ACCEPT_AFTER + 30, 'tm_activate', cell[0], cell[1], SITUATIONS[cell[2]][1]])
            t += OFFER_EVERY
        if anchors:
            notes.append('active anchors: ' + ', '.join('p%d %s %s' % (k, c[0], SITUATIONS[c[2]][1]) for k, c in sorted(anchors.items())))
        if quick:
            t += ACCEPT_AFTER + 60
            for cell in quick:                     # one at a time: offered, accepted, made active, ended 5 s later
                tag = SITUATIONS[cell[2]][1]
                every(offer_entry(t, cell))
                plans[cell[1] - 1].append([t + ACCEPT_AFTER, 'tm_accept', cell[0], cell[1], tag])
                plans[cell[1] - 1].append([t + ACCEPT_AFTER + 30, 'tm_activate', cell[0], cell[1], tag])
                for plan in plans:                 # every client's own active mission after the switch
                    plan.append([t + ACCEPT_AFTER + 30 + 150 + 45, 'tm_active'])
                t += ACCEPT_AFTER + 30 + 150 + 90
        t += ACCEPT_AFTER + 150
        every([t, 'tm_look', 0])
        every([t + 30, 'tm_ping', 0])          # the fresh baseline: the listener on the held player object hears it
        every([t + 120, 'tm_look', 0])
        t += 180
        drive = [c for c in cells if c[2] == 'fresh' and MISSIONS[c[0]][2] in ('drive', 'shared')]
    else:
        t = 300
        every([t, 'tm_look', 0])
        every([t + 30, 'tm_ping', 0])
        every([t + 120, 'tm_look', 0])
        t += 180
        drive = [c for c in cells if SITUATIONS[c[2]][0] == index + 1 and MISSIONS[c[0]][2] in ('drive', 'shared')]
    for step in range(max([MISSIONS[c[0]][3] for c in drive] or [0])):
        for cell in drive:
            if step < MISSIONS[cell[0]][3]:
                every([t, 'tm_drive', cell[0], cell[1], SITUATIONS[cell[2]][1]])
                for who, after, *op in DRIVE_OPS.get(cell[0], ()):
                    entry = [t + after] + [cell[1] if v == OWNER else v for v in op]
                    for plan in (plans if who == 'all' else [plans[cell[1] - 1]]):
                        plan.append(list(entry))
                t += DRIVE_EVERY + max([after for _, after, *_ in DRIVE_OPS.get(cell[0], ())] or [0])
        t += 90                                # the libraries poll every 2 or 3 s: the next step has begun
    t += 120
    every([t, 'tm_look', 0])
    if index:
        t += 300                               # a quiet while after the drives: nothing more may end
        every([t, 'tm_look', 0])
    if index + 1 < length:
        t += 60
        plans[0].append([t, 'mp_save', 'tm%s' % 'ABC'[index]])
        notes.append('client 1 saves at plan tick %d (session tick %d)' % (t, t + 40))
        t += SAVE_WAIT
        every([t, 'tm_look', 0])
    # the timer missions of this session's cells end 90 s after their accept (A), or what is left of it after the save
    # (later sessions): the session lasts until then
    timers = [c for c in cells if MISSIONS[c[0]][2] in ('timer', 'fail') and SITUATIONS[c[2]][0] == index + 1]
    if timers:
        # a timer runs from its accept in A; this session starts where the save before it was made (the save's tick
        # plus its delay, SAVE_DELAY): it lasts until the last of its timers ends, with a margin
        start = sum(previous + SAVE_DELAY for previous in save_ticks(cells, index, players, together))
        longest = max(ACCEPTED_BY + TIMERS[SITUATIONS[c[2]][1]] * 30 for c in timers)
        end = max(300, longest - start) + 450
        if end > t:
            t = end
            every([t, 'tm_look', 0])
    t += 150
    for plan in plans:
        plan.sort(key=lambda e: e[0])
    return plans, t, notes


def hand_entries(slot, at, mission='approach_object'):
    """A person's /testmission in session A's chat, scripted (native_gate_chat.lua's chat ops: the box opened, the line
    typed, Enter): offer to itself, accept, drive, look. Rows TESTMISSION_HAND and the mission's own (tag h<time>)."""
    out, t = [], at
    for line, wait in (('/testmission %s +y 6' % mission, 150), ('/testmission accept', 300), ('/testmission go %s' % mission, 150),
                       ('/testmission look', 60)):
        out += [[t, 'chat_open'], [t + 5, 'chat_type', line], [t + 10, 'chat_send']]
        t += wait
    return out, t


def lua(value):
    if isinstance(value, (list, tuple)):
        return '{' + ','.join(lua(v) for v in value) + '}'
    if isinstance(value, bool):
        return 'true' if value else 'false'
    if isinstance(value, str):
        return "'" + value.replace('\\', '\\\\').replace("'", "\\'") + "'"
    return repr(value)


def minutes_for(last_tick):
    """build_play_overlay --minutes: the window must hold the plan (30 Hz; the window starts at 40)."""
    return math.ceil((last_tick + 40 + 60) / 1800 * 10) / 10


# ---------------------------------------------------------------------------------------------------------------------
# Rows and the verdict.
ROW = re.compile(r'\[X4LAN\] TESTMISSION (.*)$')
FIELD = re.compile(r'(\w+)=(\S*)')
SCRIPT_ROW = re.compile(r'\[X4LAN\] NATIVE_GATE UI_REPLAY_SCRIPT tick=(\d+) op=(tm_\w+|mp_save) ok=(\w+) result=(.*)$')
HASH_ROW = re.compile(r'\[X4LAN\] NATIVE_GATE WORLD_HASH tick=(\d+) .*?state=([^\s]+)')
MD_ERROR = re.compile(r'Error in MD cue (md\.TestMissions\S*|[^:]*TestMissions[^:]*)?.*|Component 0x0 does not exist')


def read_log(path):
    try:
        with open(path, encoding='latin-1') as f:
            return [line.rstrip('\r\n') for line in f]
    except OSError:
        return []


def rows_of(lines):
    """[dict] of a client log's TESTMISSION rows, in order (X4 writes a row twice: with and without its time stamp;
    the stamped copy is kept)."""
    out, seen = [], set()
    for line in lines:
        m = ROW.search(line)
        if not m:
            continue
        body = m.group(1).strip()
        row = dict(FIELD.findall(body))
        row['_text'] = body
        key = body
        if key in seen:
            continue
        seen.add(key)
        out.append(row)
    return out


STOP_ROW = re.compile(r'NATIVE_GATE STOP slot=\S+ completed=(\d+)')


def up_to_last_tick(lines):
    """A client log's lines up to the end of the session's last completed tick: the DIGEST_PARTS row of the tick its
    STOP row names (completed=N). After it the gate gives X4 its own frame time back, so each PC runs on by its own
    real time and a row there is no session row (desync8, 7 Dec). Without both rows: every line."""
    done = None
    for line in reversed(lines):
        m = STOP_ROW.search(line)
        if m:
            done = m.group(1)
            break
    if done is None:
        return lines
    mark = 'DIGEST_PARTS tick=%s ' % done
    for i in range(len(lines) - 1, -1, -1):
        if mark in lines[i]:
            return lines[:i + 1]
    return lines


def client_logs(run):
    run = Path(run)
    return sorted(run.glob('client*/engine-output.log'), key=lambda p: int(re.sub(r'\D', '', p.parent.name) or 0))


def session_facts(run):
    """What one played session says: rows per client, script rows, hashes, desyncs, errors."""
    run = Path(run)
    logs = client_logs(run)
    lines = [up_to_last_tick(read_log(p)) for p in logs]
    facts = {'run': str(run), 'clients': len(logs), 'rows': [rows_of(l) for l in lines],
             'script': [[SCRIPT_ROW.search(x).groups() for x in l if SCRIPT_ROW.search(x)] for l in lines],
             'hashes': [dict(HASH_ROW.search(x).groups() for x in l if HASH_ROW.search(x)) for l in lines],
             'md_errors': [[x for x in l if 'TestMissions' in x and ('Error' in x or 'error' in x)] for l in lines],
             'component0': [[x for x in l if 'Component 0x0' in x] for l in lines],
             'player_refs': [[x for x in l if 'PLAYER_REF' in x and 'NATIVE_GATE' not in x] for l in lines],
             'desyncs': [x for x in read_log(run / 'desyncs.log') if 'DESYNC' in x],
             'errors': read_log(run / 'errors.log')}
    try:
        facts['summary'] = json.loads((run / 'summary.json').read_text(encoding='utf-8'))
    except (OSError, ValueError):
        facts['summary'] = {}
    return facts


ACTIVE = re.compile(r'active=(\S+) owner=(\S+) name=(\S+)')


def active_rows(facts):
    """[(client, session tick, active id, owner, name)] of every client's tm_active reads."""
    out = []
    for client, rows in enumerate(facts['script'], 1):
        for tick, op, ok, result in rows:
            m = ACTIVE.search(result) if op == 'tm_active' else None
            if m:
                out.append((client, int(tick), m.group(1), m.group(2), m.group(3)))
    return out


def active_fault(facts, after=None):
    """The first read in which a client's active mission was another player's (owner 2..8 and not the client's own
    slot), as text; '' when none (client k is slot k)."""
    for client, tick, mission, owner, name in active_rows(facts):
        if owner.isdigit() and int(owner) >= 2 and int(owner) != client and (after is None or tick >= after):
            return "client %d at tick %d: active mission %s is player %s's (%s)" % (client, tick, mission, owner, name)
    return ''


def sync_note(facts):
    """'' when the session stayed in sync, else why not (first DESYNC row, or the first world hash two clients differ in)."""
    if facts['desyncs']:
        return 'DESYNC: ' + facts['desyncs'][0][:160]
    hashes = facts['hashes']
    if len(hashes) > 1:
        common = set(hashes[0])
        for h in hashes[1:]:
            common &= set(h)
        for tick in sorted(common, key=int):
            if len({h[tick] for h in hashes}) > 1:
                return 'WORLD_HASH differs at tick %s' % tick
    return ''


def rows_equal(facts):
    """'' when every client wrote the same TESTMISSION rows (in order), else the first difference."""
    texts = [[r['_text'] for r in rows] for rows in facts['rows']]
    if not texts:
        return 'no client logs'
    for i, t in enumerate(texts[1:], 2):
        if t != texts[0]:
            for a, b in zip(texts[0], t):
                if a != b:
                    return 'client 1 vs %d: %s | %s' % (i, a[:140], b[:140])
            return 'client 1 wrote %d rows, client %d %d' % (len(texts[0]), i, len(t))
    return ''


def cell_rows(facts, cell):
    m, k, s = cell
    tag = SITUATIONS[s][1]
    rows = facts['rows'][0] if facts['rows'] else []
    return [r for r in rows if r.get('id') == m and r.get('slot') == str(k) and r.get('tag') == tag]


def verdict(cell, sessions):
    """(PASS|FAIL|NOT-RUN, the first failing row or the reason, notes) of a cell over the chain's sessions' facts."""
    m, k, s = cell
    span, tag, why = SITUATIONS[s]
    if why:
        return 'NOT-RUN', why, ''
    if len(sessions) < span:
        return 'NOT-RUN', 'the chain stopped after session %s' % 'ABC'[len(sessions) - 1] if sessions else 'no session ran', ''
    first = cell_rows(sessions[0], cell)
    states = [r.get('state') for r in first]
    kind = MISSIONS[m][2]
    if kind == 'shared':                          # nobody's step: fired once, for the owner, in its last session
        if 'step1' not in states:
            return 'FAIL', 'session A: no step1 row', ''
        rows = cell_rows(sessions[span - 1], cell)
        fired = [r for r in rows if r.get('state') == 'fired']
        early = [r for f in sessions[:span - 1] for r in cell_rows(f, cell) if r.get('state') == 'fired']
        if early:
            return 'FAIL', 'fired before its drive: ' + early[0]['_text'], ''
        if not fired:
            looks = [r for r in rows if r.get('state') == 'look']
            return 'FAIL', 'session %s: never fired after the owner arrived; %s' % (
                'ABC'[span - 1], (looks[-1]['_text'] if looks else 'no look row')), ''
        ways = [r.get('via') for r in fired]
        if any(ways.count(v) > 1 for v in set(ways)) or any(r.get('who') != str(k) for r in fired):
            return 'FAIL', 'session %s: %s' % ('ABC'[span - 1], ' / '.join(r['_text'] for r in fired)[:300]), ''
        return 'PASS', '', 'fired for player %s via %s' % (k, '+'.join(sorted(ways)))
    for want in ('offered', 'accepted', 'step1'):
        if want not in states:
            bad = next((r for r in first if r.get('state') in ('refused', 'failed')), None)
            return 'FAIL', 'session A: no %s row%s' % (want, (': ' + bad['_text']) if bad else ''), ''
    for r in first:
        if r.get('state') not in ('offered',) and r.get('scope') not in (None, 'ok'):
            return 'FAIL', 'session A: ' + r['_text'], ''
    if kind == 'self':                            # ends by itself in A: its check is every client's active mission
        done = [r for r in first if r.get('state') == 'done']
        if not done:
            return 'FAIL', 'session A: no done row; last: ' + first[-1]['_text'], ''
        for i, facts in enumerate(sessions[:span]):
            fault = active_fault(facts)
            if fault:
                return 'FAIL', 'session %s: %s' % ('ABC'[i], fault), ''
        reads = [r for f in sessions[:span] for r in active_rows(f)]
        if not reads:
            return 'FAIL', 'no tm_active read', ''
        if all(r[2] == 'none' for r in reads):
            return 'NOT-RUN', 'no mission was ever active on any client (%d reads): nothing to judge' % len(reads), ''
        return 'PASS', '', "%d active reads, every client its own or nobody's" % len(reads)
    last = sessions[span - 1]
    rows = cell_rows(last, cell)
    notes = []
    broken = []
    if span > 1:
        # the references after each continue: the look after the ping (the second look of a continued session)
        usable_lib = any(r.get('refs', '').find('lib:ok') >= 0 for r in first)   # a tree whose lib check works
        for i, facts in enumerate(sessions[1:span], 1):
            looks = [r for r in cell_rows(facts, cell) if r.get('state') == 'look']
            if not looks:
                continue
            refs = dict(x.split(':', 1) for x in looks[min(1, len(looks) - 1)].get('refs', '').split(',') if ':' in x)
            notes.append('after continue %d: %s' % (i, looks[min(1, len(looks) - 1)].get('refs', '?')))
            for ref in ('var', 'list', 'table', 'group', 'lib'):
                if ref == 'lib' and not usable_lib:
                    continue
                if refs.get(ref) not in (None, 'ok', '-'):
                    broken.append('%s:%s' % (ref, refs[ref]))
            if refs.get('ping') == 'lost':
                broken.append('ping:lost (a listener on the held player object hears nothing)')
            # a library ref's own cue is complete once its actions ran (its children wait): cancelled is the end
            if refs.get('cue') == 'cancelled' and (MISSIONS[m][2] == 'drive'):
                broken.append('cue:cancelled (the waiting step ended)')
        for mid in sessions[1:span - 1]:
            if any(r.get('state') in ('done', 'failed') for r in cell_rows(mid, cell)):
                return 'FAIL', 'ended before its last session: ' + next(r['_text'] for r in cell_rows(mid, cell) if r.get('state') in ('done', 'failed')), ''
    done = [r for r in rows if r.get('state') == 'done']
    failed = [r for r in rows if r.get('state') == 'failed']
    drive = [r for r in rows if r.get('state') == 'drive']
    if kind == 'fail':                            # it must fail at its limit, in its last session
        if failed and failed[0].get('why') == 'timeout':
            if broken:
                return 'FAIL', 'failed at its limit as it must, but after the continue ' + ', '.join(sorted(set(broken))), '; '.join(notes)
            return 'PASS', '', '; '.join(notes + ['failed at its limit as it must'])
        return 'FAIL', 'session %s: %s' % ('ABC'[span - 1], (failed or done or rows or [{'_text': 'no row of it'}])[0]['_text']), '; '.join(notes)
    if failed:
        return 'FAIL', 'session %s: %s' % ('ABC'[span - 1], failed[0]['_text']), '; '.join(notes)
    if not done:
        looks = [r for r in rows if r.get('state') == 'look']
        last_row = (looks or drive or rows or [{'_text': 'no row of it at all'}])[-1]['_text']
        after = ('its drive (%s)' % drive[-1].get('to') if drive else 'no drive row') if kind == 'drive' else 'its timer'
        return 'FAIL', 'session %s: no done row after %s; last: %s' % ('ABC'[span - 1], after, last_row), '; '.join(notes)
    if done[0].get('scope') != 'ok':
        return 'FAIL', 'done in the wrong scope: ' + done[0]['_text'], '; '.join(notes)
    if broken:
        return 'FAIL', 'step done, but after the continue ' + ', '.join(sorted(set(broken))), '; '.join(notes)
    return 'PASS', '', '; '.join(notes)


PRELUDE = re.compile(r'<cue id="\d+" name="(\w*Prelude\w*Approach\w*_Ref)" ref="\d+"(?: state="(\w+)")?')


def pending_preludes(save):
    """The stock prelude approach steps a session save holds waiting (their library ref cues not complete)."""
    import gzip
    out = []
    try:
        with gzip.open(save, 'rt', encoding='utf-8', errors='replace') as f:
            for line in f:
                if 'Prelude' in line:
                    m = PRELUDE.search(line)
                    if m and m.group(2) not in ('complete', 'cancelled'):
                        out.append(m.group(1))
    except OSError:
        return None
    return sorted(set(out))


def reached(facts):
    """The last tick a played session reached (x4ls's progress lines, else the summary)."""
    run = Path(facts['run'])
    lines = [m for m in (REAL_TIME.search(x) for x in read_log(run.parent / 'job' / 'out.log')) if m]
    ticks = [int(m.group(1)) for m in lines] + [int((facts.get('summary') or {}).get('tick') or 0)]
    return max(ticks)


def prelude_row(sessions, saves):
    """The cell 'a continued session with a pending shared prelude step steps past tick 300' (the 7 Dec hang of a
    prelude approach step's cue that reset itself for ever after a load): (result, why)."""
    checked = []
    for i, facts in enumerate(sessions[1:], 1):
        pending = pending_preludes(saves[i]) if i < len(saves) and saves[i] else None
        if not pending:
            continue
        tick = reached(facts)
        checked.append('%s: %d pending (%s), reached tick %d' % ('ABC'[i], len(pending), ', '.join(pending)[:120], tick))
        if tick < 300:
            return 'FAIL', 'session %s stopped at tick %d with %s pending' % ('ABC'[i], tick, ', '.join(pending)[:200])
    if not checked:
        return 'NOT-RUN', 'no continued session with a pending prelude approach step'
    return 'PASS', '; '.join(checked)


def table(cells, sessions, players, out=print, saves=()):
    """Prints the table; returns the number of cells that did not pass (NOT-RUN cells do not count)."""
    failed = 0
    session_notes = []
    for i, facts in enumerate(sessions):
        note = sync_note(facts)
        equal = rows_equal(facts)
        errors = sum(len(x) for x in facts['md_errors'])
        zero = sum(len(x) for x in facts['component0'])
        fault = active_fault(facts)
        session_notes.append('session %s: %s, %d clients, %s, rows %s, %d TestMissions MD errors, %d "Component 0x0" lines, '
                             'active missions %s%s' % (
            'ABC'[i], Path(facts['run']).name, facts['clients'], 'in sync' if not note else note,
            'equal on every client' if not equal else 'DIFFER: ' + equal, errors, zero,
            "each its own or nobody's (%d reads)" % len(active_rows(facts)) if not fault else 'WRONG: ' + fault,
            ', speed %s' % facts.get('speed') if facts.get('speed') else ''))
        if note or equal:
            failed += 1
    out('%-16s %-5s %-10s %-8s %s' % ('mission', 'owner', 'situation', 'result', 'first failing row / notes'))
    for cell in cells:
        result, why, notes = verdict(cell, sessions)
        if result == 'FAIL':
            failed += 1
        out('%-16s p%-4d %-10s %-8s %s' % (cell[0], cell[1], cell[2], result, (why + (' | ' if why and notes else '') + notes)[:400]))
    if len(sessions) > 1:
        result, why = prelude_row(sessions, saves)
        if result == 'FAIL':
            failed += 1
        out('%-16s %-5s %-10s %-8s %s' % ('prelude_continue', '-', 'continued', result, why[:400]))
    for i, facts in enumerate(sessions):           # the by-hand path (--hand): its missions' states
        hand = [r for r in (facts['rows'][0] if facts['rows'] else []) if r.get('tag', '').startswith('h')]
        if hand:
            out('by hand, session %s: %s' % ('ABC'[i], ', '.join('%s p%s %s' % (r.get('id'), r.get('slot'), r.get('state')) for r in hand)))
    for line in session_notes:
        out(line)
    return failed


# ---------------------------------------------------------------------------------------------------------------------
# The chain: overlays, the remote runs, the continues.
def build_overlay(snapshot, session_json, dll, out, players, minutes, plans, extra_sets=(), mode='coop'):
    sets = ['native_gate_ui_replay_script=' + lua(plans), KEY + '=true', 'native_gate_digest_parts={1,90000}'] + list(extra_sets)
    cmd = [sys.executable, str(ROOT / 'tools/build_play_overlay.py'), '--snapshot', str(snapshot), '--gate-dll', str(dll),
           '--out', str(out), '--players', str(players), '--mode', mode, '--minutes', str(minutes), '--save-every', '0']
    if session_json:
        cmd += ['--session', str(session_json)]
    for s in sets:
        cmd += ['--set', s]
    made = subprocess.run(cmd, cwd=ROOT, capture_output=True, text=True, errors='replace')
    Path(str(out) + '.log').write_text(made.stdout + made.stderr, encoding='utf-8')
    if made.returncode:
        raise SystemExit('the overlay was not built (%s.log):\n%s' % (out, (made.stdout + made.stderr)[-1500:]))


def continue_session(save, dll, out, minutes, plans, recipe_dir, extra_sets=()):
    """x4ls continue of a fetched save (no X4) with the next session's plan in place of the first one's."""
    sidecar = json.loads(Path(str(save)[:-len('.xml.gz')] + '.json').read_text(encoding='utf-8'))
    recipe = dict(sidecar.get('recipe') or {})
    if not recipe:
        raise SystemExit('%s: its sidecar holds no play recipe' % save)
    recipe['set'] = [s for s in recipe.get('set') or [] if not s.startswith('native_gate_ui_replay_script=')]
    if not wanted(recipe['set']):
        recipe['set'].append(KEY + '=true')
    Path(recipe_dir).mkdir(parents=True, exist_ok=True)
    (Path(recipe_dir) / 'play-recipe.json').write_text(json.dumps(recipe, indent=1, sort_keys=True) + '\n', encoding='utf-8')
    cmd = [sys.executable, str(ROOT / 'tools/x4ls.py'), 'continue', '--save', str(save), '--gate-dll', str(dll), '--out', str(out),
           '--overlay', str(recipe_dir), '--minutes', str(minutes), '--save-every', '0',
           '--set', 'native_gate_ui_replay_script=' + lua(plans)] + [x for s in extra_sets for x in ('--set', s)]
    made = subprocess.run(cmd, cwd=ROOT, capture_output=True, text=True, errors='replace')
    Path(str(out) + '.log').write_text(made.stdout + made.stderr, encoding='utf-8')
    if made.returncode or not (Path(out) / 'overlay').exists():
        raise SystemExit('x4ls continue failed (%s.log):\n%s' % (out, (made.stdout + made.stderr)[-1500:]))
    return made.stdout


def laptop(args, *rest, check=True):
    """tools/dev/laptop_run.py with this run's machine, slot and name; its output (also printed)."""
    cmd = [sys.executable, str(DEV / 'laptop_run.py'), rest[0], '--name', args.name]
    if args.machine:
        cmd += ['--machine', args.machine]
    if args.slot and rest[0] not in ('push',):
        cmd += ['--slot', args.slot]
    cmd += list(rest[1:])
    print('$ laptop_run %s' % ' '.join(str(c) for c in cmd[2:])[:300], flush=True)
    made = subprocess.run([str(c) for c in cmd], cwd=ROOT, capture_output=True, text=True, errors='replace')
    text = made.stdout + made.stderr
    (WORK / args.name / ('laptop-%s-%s.log' % (rest[0], time.strftime('%H%M%S')))).write_text(text, encoding='utf-8')
    for line in text.splitlines()[-25:]:
        print('  | ' + line[:220], flush=True)
    if check and made.returncode:
        raise SystemExit('laptop_run %s failed (%d)' % (rest[0], made.returncode))
    return text


def remote(args, *parts):
    return '\\'.join([args.remote_root.rstrip('\\'), args.name] + list(parts))


def fetched_run(args, before):
    """The run folder the last play fetched (.local/tm/NAME/runs/<job>/<run>)."""
    runs = WORK / args.name / 'runs'
    found = [p.parent for p in runs.rglob('summary.json') if p.parent not in before]
    return max(found, key=lambda p: p.stat().st_mtime) if found else None


def play(args, letter, players, last_tick):
    runs = WORK / args.name / 'runs'
    before = {p.parent for p in runs.rglob('summary.json')} if runs.exists() else set()
    laptop(args, 'push', '--commit', args.commit, '--save', str(WORK / args.name / 'push'))
    timeout = int(args.session_minutes * 60)
    laptop(args, 'play', '--clients', str(players), '--tag', args.name + letter, '--out', str(runs),
           '--overlay', remote(args, 'save', letter, 'overlay'), '--snapshot', remote(args, 'save', letter, 'session-save.xml.gz'),
           '--lock-what', 'test missions %s session %s' % (args.name, letter), '--timeout-min', str(args.session_minutes + 2),
           *(['--game', args.game] if args.game else []),
           '--', '--net-delay', '150', '--stall-drop', '60', '--keep-saves', '20', '--timeout', str(timeout), check=False)
    run = fetched_run(args, before)
    if not run:
        raise SystemExit('session %s: no run folder came back (%s)' % (letter, runs))
    return run


REAL_TIME = re.compile(r'tick (\d+) \(game [\d.]+ min, ([\d.]+)x real time\), (in sync|.*)')


def speed(facts):
    """The session's pace as x4ls play reported it last (the job's out.log beside the run), else from the summary."""
    run = Path(facts['run'])
    lines = [m for m in (REAL_TIME.search(x) for x in read_log(run.parent / 'job' / 'out.log')) if m]
    if lines:
        return '%sx real time at tick %s' % (lines[-1].group(2), lines[-1].group(1))
    s = facts.get('summary') or {}
    if s.get('seconds') and s.get('tick'):
        return '%.2fx real time with the load (%d ticks in %d s)' % (s['tick'] / 30 / s['seconds'], s['tick'], s['seconds'])
    return ''


def player_save(run, name):
    saves = sorted((Path(run) / 'saves' / 'player').glob('%s-t*.xml.gz' % name))
    return saves[-1] if saves else None


def run_chain(args):
    cells = parse_cells(args.cells)
    players = args.players or max([k for _, k, _ in cells] + [2])
    session_dir = Path(args.session_dir)
    session = json.loads((session_dir / 'session.json').read_text(encoding='utf-8'))
    if session.get('players') != players:
        raise SystemExit('%s is a session of %s players; these cells need %d' % (session_dir, session.get('players'), players))
    work = WORK / args.name
    # the other PC plays from a git archive of this commit (tools/dev there is the overlay's tools/dev here)
    args.commit = subprocess.run(['git', '-C', str(ROOT), 'rev-parse', args.tree], capture_output=True, text=True, errors='replace', check=True).stdout.strip()
    # what the other PC runs from its tree must be this tree's (this runner itself runs here only)
    dirty = subprocess.run(['git', '-C', str(ROOT), 'diff', '--name-only', args.commit, '--', 'tools', 'src', ':!tools/dev/test_missions.py'],
                           capture_output=True, text=True, errors='replace').stdout.strip()
    dirty += subprocess.run(['git', '-C', str(ROOT), 'ls-files', '--others', '--exclude-standard', '--', 'tools', 'src'],
                            capture_output=True, text=True, errors='replace').stdout.strip()
    if dirty and not args.prepare_only:
        raise SystemExit('tools/ or src/ differ from %s: the other PC would play another tree: %s' % (args.tree, dirty))
    if (work / 'push').exists() and not args.again:
        raise SystemExit('%s exists: name a new run (or --again to play its chain again)' % work)
    (work / 'push').mkdir(parents=True, exist_ok=True)
    (work / 'cells.json').write_text(json.dumps({'cells': cells, 'players': players, 'together': args.together}, indent=1), encoding='utf-8')
    length = chain_length(cells)
    sessions = []
    for index in range(length):
        letter = 'ABC'[index]
        plans, last, notes = session_plans(cells, index, players, args.together)
        if index == 0 and args.hand:                # a person's /testmission on that client, after the plan's offers
            entries, end = hand_entries(args.hand, OFFER_AT + 60)
            plans[args.hand - 1] = sorted(plans[args.hand - 1] + entries, key=lambda e: e[0])
            last = max(last, end + 150)
            notes.append("player %d's /testmission by the chat" % args.hand)
        minutes = minutes_for(last)
        target = work / 'push' / letter
        print('session %s: plan to tick %d (%.1f min), %s' % (letter, last, minutes, '; '.join(notes) or '-'), flush=True)
        if not target.exists():
            if index == 0:
                target.mkdir(parents=True)
                build_overlay(session_dir / 'session-save.xml.gz', session_dir / 'session.json', args.gate_dll, target / 'overlay',
                              players, minutes, plans, mode=getattr(args, 'mode', 'coop'))
                shutil.copyfile(session_dir / 'session-save.xml.gz', target / 'session-save.xml.gz')
            else:
                save = player_save(sessions[-1]['run'], 'tm' + 'ABC'[index - 1])
                if not save:
                    print('session %s: no save of session %s came back: the chain stops' % (letter, 'ABC'[index - 1]))
                    break
                print(continue_session(save, args.gate_dll, target, minutes, plans, work / ('recipe-' + letter))[-1500:], flush=True)
            # only what the other PC plays goes there (the push sends file by file): the overlay and the save
            for extra in [x for x in target.iterdir() if x.name not in ('overlay', 'session-save.xml.gz')]:
                shutil.move(str(extra), str(work / ('%s-%s' % (letter, extra.name))))
            for extra in [target.parent / (target.name + '.log')]:
                if extra.exists():
                    shutil.move(str(extra), str(work / ('%s-continue.log' % letter)))
        if args.prepare_only:
            break
        played = json.loads((work / 'chain.json').read_text(encoding='utf-8')) if (work / 'chain.json').exists() else []
        if index < len(played) and Path(played[index]).exists():
            run = Path(played[index])           # --again: a session of this chain that has run already
            print('session %s: played before (%s)' % (letter, run), flush=True)
        else:
            run = play(args, letter, players, last)
            (work / 'chain.json').write_text(json.dumps(played[:index] + [str(run)], indent=1), encoding='utf-8')
        facts = session_facts(run)
        facts['speed'] = speed(facts)
        facts['letter'] = letter
        sessions.append(facts)
        print('session %s: %s, %s' % (letter, run, facts['speed']), flush=True)
    if args.prepare_only:
        print('prepared %s (no run)' % work)
        return 0
    lines = []
    saves = [work / 'push' / 'ABC'[i] / 'session-save.xml.gz' for i in range(len(sessions))]
    failed = table(cells, sessions, players, out=lambda s: (print(s), lines.append(s)), saves=saves)
    (work / 'table.txt').write_text('\n'.join(lines) + '\n', encoding='utf-8')
    return 1 if failed else 0


def report(args):
    work = WORK / args.name
    spec = json.loads((work / 'cells.json').read_text(encoding='utf-8'))
    cells = [tuple(c) for c in spec['cells']]
    runs = json.loads((work / 'chain.json').read_text(encoding='utf-8')) if (work / 'chain.json').exists() else []
    if args.runs:
        runs = args.runs
    sessions = []
    for run in runs:
        facts = session_facts(run)
        facts['speed'] = speed(facts)
        sessions.append(facts)
    saves = [work / 'push' / 'ABC'[i] / 'session-save.xml.gz' for i in range(len(sessions))]
    return 1 if table(cells, sessions, spec['players'], saves=saves) else 0


def run_facts(work):
    """(spec, sessions' facts, saves, tree) of one run folder (.local/tm/NAME), or None."""
    try:
        spec = json.loads((work / 'cells.json').read_text(encoding='utf-8'))
        runs = json.loads((work / 'chain.json').read_text(encoding='utf-8'))
    except (OSError, ValueError):
        return None
    sessions = []
    for run in runs:
        if not Path(run).exists():
            break
        facts = session_facts(run)
        facts['speed'] = speed(facts)
        sessions.append(facts)
    tree = '-'
    for log in sorted(work.glob('laptop-push-*.log')):
        m = re.search(r'tree ([0-9a-f]{12})', log.read_text(encoding='utf-8', errors='replace'))
        if m:
            tree = m.group(1)
    saves = [work / 'push' / 'ABC'[i] / 'session-save.xml.gz' for i in range(len(sessions))]
    return spec, sessions, saves, tree


def matrix(names, out_path):
    """One table of every cell from the newest run that played it (the release check's input): mission, owner,
    situation, where (apart|together), result, the run, its tree, and the first failing row."""
    best = {}
    runs = []
    for name in names:
        work = WORK / name
        got = run_facts(work)
        if not got:
            continue
        spec, sessions, saves, tree = got
        if not sessions:
            continue
        when = Path(sessions[-1]['run']).name
        where = 'together' if spec.get('together') else 'apart'
        runs.append('%s: tree %s, %d players, %s, sessions %s' % (name, tree, spec['players'], where, ', '.join(
            '%s %s (%s%s)' % ('ABC'[i], Path(f['run']).name, 'in sync' if not sync_note(f) else sync_note(f)[:60],
                             ', ' + f['speed'] if f.get('speed') else '') for i, f in enumerate(sessions))))
        for cell in [tuple(c) for c in spec['cells']]:
            result, why, notes = verdict(cell, sessions)
            key = cell + (where,)
            # the newest run that judged the cell; a run that did not reach it (NOT-RUN) only fills a gap
            rank = (result != 'NOT-RUN', when)
            if key not in best or rank >= (best[key][1] != 'NOT-RUN', best[key][0]):
                best[key] = (when, result, name, tree, (why + (' | ' if why and notes else '') + notes)[:300])
        if len(sessions) > 1:
            result, why = prelude_row(sessions, saves)
            key = ('prelude_continue', 0, 'continued', where)
            if key not in best or when >= best[key][0]:
                best[key] = (when, result, name, tree, why[:300])
    for m in MISSIONS:                             # the matrix's other cells: not run yet, and why
        for k in (1, 2, 3):
            for s, (_, _, why) in SITUATIONS.items():
                if not any(key[:3] == (m, k, s) for key in best):
                    best[(m, k, s, 'apart')] = ('', 'NOT-RUN', '-', '-', why or ('no 3-player run yet' if k == 3 else 'not in a run yet'))
    lines = ['# Test missions: the matrix (tools/dev/test_missions.py matrix; newest run per cell)', '',
             '| mission | owner | situation | where | result | run | tree | first failing row / notes |', '|---|---|---|---|---|---|---|---|']
    order = {m: i for i, m in enumerate(list(MISSIONS) + ['prelude_continue'])}
    for key in sorted(best, key=lambda k: (order.get(k[0], 99), k[3], k[1], list(SITUATIONS).index(k[2]) if k[2] in SITUATIONS else 9)):
        when, result, name, tree, why = best[key]
        lines.append('| %s | %s | %s | %s | %s | %s | %s | %s |' % (key[0], 'p%d' % key[1] if key[1] else '-', key[2], key[3], result, name,
                                                                   tree, why.replace('|', '/')))
    counts = {r: sum(1 for v in best.values() if v[1] == r) for r in ('PASS', 'FAIL', 'NOT-RUN')}
    lines += ['', 'cells: %d pass, %d fail, %d not run' % (counts['PASS'], counts['FAIL'], counts['NOT-RUN']), '', 'runs:'] + ['- ' + r for r in runs]
    Path(out_path).write_text(chr(10).join(lines) + chr(10), encoding='utf-8')
    return lines


def main(argv=None):
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    sub = p.add_subparsers(dest='command', required=True)
    sub.add_parser('list')
    pl = sub.add_parser('plan')
    pl.add_argument('--cells', required=True)
    pl.add_argument('--players', type=int)
    pl.add_argument('--together', action='store_true')
    r = sub.add_parser('run')
    r.add_argument('--name', required=True, help='the run (.local/tm/NAME; the other PC\'s <root>\\NAME)')
    r.add_argument('--cells', required=True)
    r.add_argument('--players', type=int, help='default: the highest owner, at least 2')
    r.add_argument('--session-dir', required=True, type=Path, help='a made session: session.json and session-save.xml.gz (x4ls new-session)')
    r.add_argument('--gate-dll', required=True, type=Path)
    r.add_argument('--mode', choices=('coop', 'factions'), default='coop')
    r.add_argument('--together', action='store_true', help='the players stay together (default: players 2 and 3 into other clusters)')
    r.add_argument('--machine', default='big')
    r.add_argument('--slot', help='the slot(s) there, e.g. big-a')
    r.add_argument('--remote-root', default='C:\\x4mp')
    r.add_argument('--game', default='C:\\x4-hotfix-634655', help="the X4 there (the session's build)")
    r.add_argument('--session-minutes', type=float, default=17.5, help='the most a session may take (x4ls play --timeout)')
    r.add_argument('--prepare-only', action='store_true', help='build session A only (no remote run)')
    r.add_argument('--again', action='store_true')
    r.add_argument('--hand', type=int, help="session A: this player also uses the chat's /testmission (the by-hand path)")
    r.add_argument('--tree', default='HEAD', help='the commit the other PC plays (default HEAD; a run name holds one tree there)')
    mx = sub.add_parser('matrix', help='one table of every cell, from the newest run of each (.local/tm/TABLE.md)')
    mx.add_argument('names', nargs='*', help='runs (default: every .local/tm/NAME with a chain)')
    mx.add_argument('--out', type=Path, default=WORK / 'TABLE.md')
    rp = sub.add_parser('report')
    rp.add_argument('--name', required=True)
    rp.add_argument('runs', nargs='*', help='run folders, session A first (default: the chain of the run)')
    args = p.parse_args(argv)
    if args.command == 'list':
        for m, (what, lib, _) in MISSIONS.items():
            print('%-16s %s; waits in %s' % (m, what, lib))
        for s, (span, tag, why) in SITUATIONS.items():
            print('%-16s %d session(s), tag %s%s' % (s, span, tag, ' (not built: %s)' % why if why else ''))
        return 0
    if args.command == 'plan':
        cells = parse_cells(args.cells)
        players = args.players or max([k for _, k, _ in cells] + [2])
        for index in range(chain_length(cells)):
            plans, last, notes = session_plans(cells, index, players, args.together)
            print('-- session %s (to plan tick %d, %.1f min): %s' % ('ABC'[index], last, minutes_for(last), '; '.join(notes) or '-'))
            print(lua(plans))
        return 0
    if args.command == 'report':
        return report(args)
    if args.command == 'matrix':
        names = args.names or sorted(p.parent.name for p in WORK.glob('*/chain.json'))
        lines = matrix(names, args.out)
        print(chr(10).join(lines[-12:]))
        print('written: %s' % args.out)
        return 0
    return run_chain(args)


if __name__ == '__main__':
    sys.exit(main())
