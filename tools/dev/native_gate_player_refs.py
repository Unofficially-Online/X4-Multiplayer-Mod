"""Every mission's reference to a player points at that mission's own player after a continue (user request, 4 Dec 2026:
every mission must point at the right player).

x4ls continue takes players 2..N's player objects out of the save (X4 loads one player object only; new ones are made at the
take and named about tick 130, src/lockstep/launcher/milestone.py). Whatever a script kept OF them points at nothing after
the load, and a story copy's frames before the take ran as player 1, so they could keep player 1's objects. The user's
continued three-player game of 3 Dec (c1-t36000) held 73 such references in MD cues: 62 generic offers and missions whose
$X4LAN_Owner (native_gate_generic_offers.xml: whose selection made them; the sector limit counts each player's own) was
a removed player, so after the load every player 2..N's offers counted as player 1's; player 2's story held player 1's
ship as $CurrentPlayerShip and player 1's object as a step's $ApproachObject; a shared prelude step held player 3's
removed object; and 8 upkeep cues nobody owns held players 2 and 3's ships (right: the ship is the mission's subject).
Outside MD the Terran cadet's wingmate of player 3 (aiscripts/order.fight.protect.ship.xml) held the removed player as
$leaderpilot and $X4LAN_Escorted, so it flew loose and was not shown as player 3's escort.

The check (scan + judge, also the CLI below) walks the whole save: every MD cue variable (lists, tables and groups
followed through the save's pools), every AI script's variables and every mission's objective targets, for the slots'
player objects and ships (the save's sidecar rows). A cue's player is its mission owner (the owner table the probe keeps
in md.$X4LAN_Owners / md.$X4LAN_OwnerSlots, the cue or its nearest owned ancestor), else its script's (a slot's story copy
or claimed stock script, native_gate_milestones.script_owners), else nobody's (a shared script: a step any player may
take). One row per finding:
  removed        a player object that the continue takes out (slots 2..N)
  other          another player's object, in a cue of a player's own
  unowned_other  a player 2..N's ship in a cue nobody owns (named; not wrong: the upkeep missions of that ship)
Our own MD scripts (X4LAN_*) keep their own references and are not judged.

The repoint (plan, applied by the continue in its one copy of the save, so every client loads the same file):
  - a ship, or player 1's object (both are in the save): the value is written anew in the copy (fix=save);
  - a player 2..N's object (made only at the take): the copy carries the cue and the slot in md-level lists
    (md.$X4LAN_RefCues, $X4LAN_RefSlots, $X4LAN_RefVars, $X4LAN_RefWant: X4 saves and loads cue references so, as
    md.$X4LAN_Owners), and this session's MD (refs_md, md/x4lan_player_refs.xml, generated from the session's
    'continue' block so a joiner's overlay has the same) sets each one to global.$X4LAN_Players.{slot} once the probe
    has named every slot's new object (fix=md). It also checks every entry, both kinds, and writes one row per entry
    (PLAYER_REF ... result=repointed|right|wrong|gone|changed) and the count (PLAYER_REFS checked= ... wrong=): a value a
    script set anew to another object meanwhile is left (changed), a cue that ended is gone;
  - an AI script holding a removed player: the protect order (the wingmate) is started over at its label start by a
    signal to the ship it protects (md.$X4LAN_RefShips; native_gate_player_escort.xml's handler), which takes its
    leader pilot and escort list from the player groups again (fix=signal). Another AI script: named (fix=none).
  - a reference inside a list, table or group: named (fix=none; the user's save held none).
A hot joiner loads the gate's join save, which keeps every player object: its references stay as the session's (the
lists and the MD's instance travel in that save until the repoint ran, so a joiner before it repoints with the others).

    python tools/dev/native_gate_player_refs.py check SAVE [--sidecar JSON] [--live]
(--live: a save of a running session judged as it is, nothing taken out: only another player's objects are findings.)
"""
import argparse
from collections import Counter, namedtuple
import gzip
import json
from pathlib import Path
import re
import sys
import xml.etree.ElementTree as ET

FORMAT = 'X4LAN_PLAYER_REFS_1'
MD_FILE = 'md/x4lan_player_refs.xml'
SCRIPT = 'X4LAN_PlayerRefs'
LISTS = ('$X4LAN_RefCues', '$X4LAN_RefSlots', '$X4LAN_RefVars', '$X4LAN_RefWant', '$X4LAN_RefShips', '$X4LAN_RefReset')
# A container path the session's MD repoints (the part after the variable): a list element ({N}, nested {N}{M}) or a
# group's member ({group}); anything else in a list, table or group stays named only.
TABLE_KEY = re.compile(r'\$?[A-Za-z_][A-Za-z0-9_]{0,63}')
CONTAINER = re.compile(r"(?:\{\d{1,4}\}){1,4}|\{group\}|\{'\$?[A-Za-z_][A-Za-z0-9_]{0,63}'\}")
SIGNAL = 'x4lan_player_repoint'
ESCORT = 'order.fight.protect.ship'
VAR = re.compile(r'\$[A-Za-z_][A-Za-z0-9_]{0,63}')
OURS = re.compile(r'(?i)x4lan')
OWNED_SCRIPT = re.compile(r'_P([2-8])$')
MAX_SLOTS = 8
MAX_VARS = 64
CHECK_INTERVAL = '100ms'   # the repoint 0.1 s after the players are named (3 s into the window, after the take)

REFS = re.compile(rb'^\s*<refs type="(\w+)">')
REF = re.compile(rb'^\s*<ref id="(\d+)"')
ELEMENT = re.compile(rb'^\s*<(value|key|member|param)\b([^>]*?)/>')
ATTR = re.compile(rb'(\w+)="([^"]*)"')
CUE = re.compile(rb'^\s*<cue id="(\d+)"([^>]*?)(/?)>')
SCRIPT_LINE = re.compile(rb'^\s*<script id="\d+" name="([^"]+)"[^>]*?(/?)>')
ENTITY = re.compile(rb'^\s*<entity id="\[0x([0-9a-f]{1,16})\]"')
COMPONENT = re.compile(rb'^\s*<component\b([^>]*?)(/?)>')
LIBRARY = re.compile(rb'^\s*<library id="(\d+)" name="([^"]+)"')
MISSION = re.compile(rb'^\s*<mission id="(\d+)"')
ACTIVE = b' active="1"'
OFFER = re.compile(rb'^\s*<offer id="(\d+)"')
OBJ = re.compile(rb'\[0x([0-9a-f]{1,16})\]')
OPERATION = re.compile(rb'^\s*<operation id="\[0x([0-9a-f]{1,16})\]"([^>]*?)(/?)>')
ATTACKER = re.compile(rb'^\s*<attacker object="\[0x([0-9a-f]{1,16})\]"')
BOARDING_SCRIPT = 'Boarding'          # md/boarding.xml: OperationCreated's instance is the operation's mission cue
BOARDING_VAR = '$Operation'           # ...and holds its operation
POOLED = ('list', 'table', 'group')


class RefsError(ValueError):
    pass


def _attrs(text):
    return {k.decode(): v.decode('utf-8', 'replace') for k, v in ATTR.findall(text)}


def _obj(value):
    m = OBJ.search(value.encode() if isinstance(value, str) else value)
    return int(m.group(1), 16) if m else None


def objects_of(slots):
    """{saved object number: (slot, 'player'|'ship')} from a sidecar's slot rows ({'1': {'player': hex, 'ship': hex}})."""
    out = {}
    for k, row in (slots or {}).items():
        for kind in ('player', 'ship'):
            if (row or {}).get(kind):
                out[int(str(row[kind]), 16)] = (int(k), kind)
    return out


MdRef = namedtuple('MdRef', 'line cue var path obj vtype')
AiRef = namedtuple('AiRef', 'line script entity var obj target')
MissionRef = namedtuple('MissionRef', 'line mission obj')


class Scan:
    """What one pass over a save finds (scan())."""

    def __init__(self):
        self.md, self.ai, self.missions = [], [], []
        self.accepted, self.offers = [], []   # the cues of the mission manager's missions and offers, in its order
        self.mission_keys = []        # (main type, name) of each accepted mission, in the same order (the probe's pairing)
        self.parent, self.names, self.script_of = {}, {}, {}
        self.md_vars = {}             # md-level variables: name -> (type, value)
        self.md_vars_line = None      # the md-level <vars> line (None: the save has none)
        self.md_end_line = None       # </md>
        self.list_end_line = None     # the </refs> of the list pool
        self.max_ref = 0              # the highest pool ID of any pool
        self.players = []             # saved numbers of every class="player" component
        self.lists = {}               # list pool ID -> [(type, value)] of its cue and integer entries (the owner table)
        self.active = None            # (line, index in accepted) of the mission X4 saved as its own active one, or None
        self.ref_of, self.state_of = {}, {}   # a cue's library or library cue (its ref=), its saved state
        self.base_of = {}             # an instance's sub-cue: its static cue (base=)
        self.strings = {}             # the string pool: id -> text
        self.children = {}            # cue -> its child cues
        self.cue_operation = {}       # a boarding instance's cue -> the saved number of its operation ($Operation)
        self.boarding = {}            # a boarding operation's saved number -> (faction, [its attackers' saved numbers])
        self.objects = {}             # the slots' objects the scan was given ({saved number: (slot, kind)})
        self.line_ending = b'\n'
        self.how = 'fast'             # the form of the pass: 'fast' or 'line by line (why)'


# The lines that do anything while scan is outside the pools, the MD, an operation, an AI script and a mission: the
# others are passed over at C speed (numbered_lines; 11 Dec: the scan was 11 s of the owner's 54 MB save's continue, most
# of it the universe's 9 M lines of components that this pass never reads).
IDLE_STARTS = re.compile(rb'\n[ \t]*<(?:refs type="|md>|operation |component\b|entity id="\[0x|script |mission |offer )')
# ...and inside an AI script: those, its end and its values
AI_STARTS = re.compile(rb'\n[ \t]*<(?:refs type="|md>|operation |component\b|entity id="\[0x|script |mission |offer |/script>|value )')
BLOCK = 16 << 20
# sync-4 (13 Dec, the resync's prepare): with SPANS_SWITCH=1 three more kinds of lines pass at C speed. Outside the parts:
# only a component line of class="player" (a universe has ~440 k component lines, one or a few players'); inside the MD
# only the lines scan() reads there (its ~0.7 M cues stay, its listeners, params, conditions and events pass); inside an
# AI script only the values that name an object. ON by default since its live OFF / ON pair (with X4MP_COPY_RUNS); '0': off.
SPANS_SWITCH = 'X4MP_SCAN_SPANS'
IDLE_SPANS = re.compile(rb'\n[ \t]*<(?:refs type="|md>|operation |component\b[^\n>]*class="player"|entity id="\[0x|script |mission |offer )')
AI_SPANS = re.compile(rb'\n[ \t]*<(?:refs type="|md>|operation |component\b[^\n>]*class="player"|entity id="\[0x|script |mission |offer |/script>|value [^\n]*\[0x)')
MD_SPANS = re.compile(rb'\n[ \t]*<(?:/md>|script |/script>|library |cue |/cue>|vars>|/vars>|value )')
MD_SPANS_OUT = re.compile(rb'\n[ \t]*<(?:/md>|script |/script>|library |cue |/cue>|vars>|/vars>)')   # outside <vars>


def spans_on(environ=None):
    import os
    environ = os.environ if environ is None else environ
    return str(environ.get(SPANS_SWITCH, '')).strip() != '0'   # unset (or empty) = on


def numbered_lines(save, skip):
    """(line number, line with its line end) of every line of a save, as enumerate(file, 1) gives them, but while skip()
    names a pattern only the lines that begin as it says: the lines between are counted, not made."""
    import io   # GzipFile's own reads are Python per call: through a C buffer
    opener = (lambda path: io.BufferedReader(gzip.GzipFile(path, 'rb'), 1 << 20)) if str(save).endswith('.gz') else (lambda path: open(path, 'rb'))
    n, rest = 0, b''
    with opener(save) as source:
        while True:
            data = source.read(BLOCK)
            if data:
                cut = data.rfind(b'\n')
                if cut < 0:
                    rest += data
                    continue
                block, rest = b'\n' + rest + data[:cut + 1], data[cut + 1:]
            elif rest:
                block, rest = b'\n' + rest, b''
            else:
                return
            pos, last = 0, len(block) - 1   # pos: the line end before the next line; none after a line end at `last`
            while pos < last:
                starts = skip()
                if starts is not None:
                    m = starts.search(block, pos)
                    if m is None:
                        n += block.count(b'\n', pos, last)
                        break
                    n += block.count(b'\n', pos, m.start())
                    pos = m.start()
                end = block.find(b'\n', pos + 1)
                end = len(block) if end < 0 else end + 1
                n += 1
                yield n, block[pos + 1:end]
                pos = end - 1


# The owner's order of 19 Dec (the reference scan, 9 of the ~15 s left of his busy save's prepare): the pools and the MD
# kept as text and only the lines that can matter read (native_gate_refs_fast.py); another line shape: the line scan. '0': off.
FAST_SWITCH = 'X4MP_SCAN_FAST'
# a Scan's tables by cue: in the fast form they hold the cues read so far and are asked with .get (it reads a cue's script)
CUE_TABLES = ('parent', 'names', 'script_of', 'ref_of', 'base_of', 'state_of', 'children', 'cue_operation')


def fast_on(environ=None):
    import os
    environ = os.environ if environ is None else environ
    return str(environ.get(FAST_SWITCH, '')).strip() != '0' and spans_on(environ)   # unset (or empty) = on


def scan(save, objects, spans=None, fast=None, look=None):
    """One streaming pass over a save (X4 writes one element per line). objects: {saved number: (slot, kind)}. spans:
    the wider C-speed passes (SPANS_SWITCH; None: the switch decides); the same Scan either way. fast: the pass of
    native_gate_refs_fast (None: FAST_SWITCH, when spans is not given): the same answers; s.how says which it was.
    look: optional {'ids': iterable of saved ints, 'script': MD script name or None} fused into the fast pass."""
    how = 'line by line'
    if fast or (fast is None and spans is None and fast_on()):
        import native_gate_refs_fast
        try:
            return native_gate_refs_fast.scan(save, objects, sys.modules[__name__], look=look)
        except native_gate_refs_fast.Other as error:
            how += f' ({error})'
    s, hits, children = Scan(), {}, {}
    s.objects, s.how = dict(objects), how

    def lines(skip):
        return numbered_lines(save, skip)
    read_lines(s, objects, lines, hits, children, spans_on() if spans is None else bool(spans))
    reach(s, hits, children)
    return s


def read_lines(s, objects, lines, hits, children, spans=True, in_md=False, init_script=None, init_cues=None):
    """The line loop of scan: what the lines say goes into s, hits and children. lines(skip) -> (number, line) ...; skip()
    names what begins the next line the loop needs, or None: every line. in_md: the lines are of the MD."""
    idle, ai_idle, md_idle, md_out = (IDLE_SPANS, AI_SPANS, MD_SPANS, MD_SPANS_OUT) if spans else \
        (IDLE_STARTS, AI_STARTS, None, None)
    pool, ref, index, key = None, None, 0, None
    script, cues = init_script, list(init_cues) if init_cues else []
    in_vars = None                    # 'cue', 'md' or None
    ai_script, ai_entity, ai_rows, ai_target = None, None, [], None
    mission = None
    offer = False                     # inside an offer's element: a <mission> there is not an accepted mission
    operation = None                  # the boarding operation whose attackers follow, else None

    def skip():   # outside the parts whose lines all count only a line that begins one does anything (IDLE_STARTS);
        # in an AI script those and its own end and values (AI_STARTS)
        if in_md and pool is None:
            return md_idle if in_vars else md_out
        if pool is not None or operation is not None or mission is not None or offer:
            return None
        return idle if ai_script is None else ai_idle
    import contextlib
    with contextlib.closing(lines(skip)) as source:
        for n, line in source:
            text = line.strip()
            if not text:
                continue
            head = text[:12]
            if pool is not None:
                if text.startswith(b'</refs>'):
                    if pool == b'list':
                        s.list_end_line = n
                        s.line_ending = line[len(line.rstrip(b'\r\n')):] or b'\n'
                    pool, ref = None, None
                    continue
                m = REF.match(text)
                if m:
                    s.max_ref = max(s.max_ref, int(m.group(1)))
                    ref, index, key = (pool.decode(), m.group(1).decode()), 0, None
                    if pool == b'string' and b'string="' in text:   # the strings a table's keys name
                        s.strings[m.group(1).decode()] = _attrs(text).get('string')
                    continue
                if text.startswith(b'</ref>'):
                    ref = None
                    continue
                if ref is None or ref[0] not in POOLED:
                    continue
                m = ELEMENT.match(text)
                if not m:
                    continue
                tag, a = m.group(1), _attrs(m.group(2))
                if tag == b'member':
                    piece, kind, value = '{group}', 'component', a.get('id')
                elif tag == b'key':
                    piece, kind, value = '{key}', a.get('type'), a.get('value')
                    key = s.strings.get(value) if kind == 'string' else None
                else:
                    index += 1
                    piece, kind, value = ('{%d}' % index) if ref[0] == 'list' else '{value}', a.get('type'), a.get('value')
                    if ref[0] == 'table' and key and TABLE_KEY.fullmatch(key):   # a table's value under a name: addressable
                        piece = "{'%s'}" % key
                if ref[0] == 'list' and kind in ('cue', 'integer'):
                    s.lists.setdefault(ref[1], []).append((kind, value))
                elif ref[0] == 'list':
                    s.lists.setdefault(ref[1], []).append((kind, None))
                if kind in POOLED and value:
                    children.setdefault(ref, []).append((piece, (kind, value)))
                elif value and value.startswith('[0x'):
                    obj = _obj(value)
                    if obj in objects:
                        hits.setdefault(ref, []).append((piece, obj))
                continue
            m = REFS.match(text)
            if m:
                pool = m.group(1)
                continue
            if head.startswith(b'<md>'):
                in_md = True
                continue
            if in_md:
                if text.startswith(b'</md>'):
                    in_md, s.md_end_line = False, n
                    continue
                m = SCRIPT_LINE.match(text)
                if m:
                    script = None if m.group(2) else m.group(1).decode()
                    continue
                if text.startswith(b'</script>'):
                    script = None
                    continue
                m = LIBRARY.match(text)
                if m:   # a library's definition (its sub-cues follow as cues): named by its id, the ref= of its users
                    s.names[m.group(1).decode()] = m.group(2).decode()
                m = CUE.match(text)
                if m:
                    cid = m.group(1).decode()
                    a = _attrs(m.group(2))
                    s.parent[cid] = cues[-1] if cues else None
                    s.names[cid] = a.get('name') or ('ref' if a.get('ref') else '?')
                    s.script_of[cid] = script
                    if a.get('ref'):
                        s.ref_of[cid] = a['ref']
                    if a.get('base'):
                        s.base_of[cid] = a['base']
                    if a.get('state'):
                        s.state_of[cid] = a['state']
                    if cues:
                        s.children.setdefault(cues[-1], []).append(cid)
                    if not m.group(3):
                        cues.append(cid)
                    continue
                if text.startswith(b'</cue>'):
                    if cues:
                        cues.pop()
                    continue
                if text.startswith(b'<vars>'):
                    if cues:
                        in_vars = 'cue'
                    elif script is None:
                        in_vars, s.md_vars_line = 'md', n
                    continue
                if text.startswith(b'</vars>'):
                    in_vars = None
                    continue
                if in_vars and text.startswith(b'<value '):
                    a = _attrs(text)
                    name, vtype, value = a.get('name'), a.get('type'), a.get('value')
                    if in_vars == 'md':
                        s.md_vars[name] = (vtype, value)
                        continue
                    if not (name and value and cues):
                        continue
                    if vtype == 'operation' and name == BOARDING_VAR and script == BOARDING_SCRIPT:
                        s.cue_operation[cues[-1]] = _obj(value)
                        continue
                    if vtype in POOLED:
                        s.md.append(MdRef(n, cues[-1], name, None, (vtype, value), vtype))
                    elif value.startswith('[0x'):
                        obj = _obj(value)
                        if obj in objects:
                            s.md.append(MdRef(n, cues[-1], name, name, obj, vtype))
                continue
            if operation is not None:
                if text.startswith(b'</operation>'):
                    operation = None
                    continue
                m = ATTACKER.match(text)
                if m:
                    s.boarding[operation][1].append(int(m.group(1), 16))
                continue
            if text.startswith(b'<operation '):
                m = OPERATION.match(text)
                if m and not m.group(3) and b'class="boarding"' in m.group(2):
                    operation = int(m.group(1), 16)
                    s.boarding[operation] = (_attrs(m.group(2)).get('faction'), [])
                continue
            m = COMPONENT.match(text)
            if m:
                a = _attrs(m.group(1))
                if a.get('class') == 'player' and a.get('id'):
                    s.players.append(_obj(a['id']))
                continue
            m = ENTITY.match(text)
            if m:
                ai_entity = int(m.group(1), 16)
                continue
            if text.startswith(b'<script '):
                m = SCRIPT_LINE.match(text)
                if m and not m.group(2):
                    ai_script, ai_rows, ai_target = m.group(1).decode(), [], None
                continue
            if ai_script is not None:
                if text.startswith(b'</script>'):
                    s.ai += [r._replace(target=ai_target) for r in ai_rows]
                    ai_script = None
                    continue
                if text.startswith(b'<value ') and b'[0x' in text:
                    a = _attrs(text)
                    obj = _obj(a.get('value') or '')
                    if a.get('name') == '$target':
                        ai_target = obj
                    if obj in objects:
                        ai_rows.append(AiRef(n, ai_script, ai_entity, a.get('name'), obj, None))
                continue
            ended = False
            if text.startswith(b'<mission '):
                m = MISSION.match(text)
                # Only a mission of the manager's list: X4 writes a thread's current sub-mission inside the thread's own
                # element too (<thread><mission id="N"/></thread>), and lists that sub-mission once, as its own element
                # (the owner's continued game, 19 Dec: the Boron story's 'Debriefing' counted twice shifted every later
                # owner of the probe's check by one).
                if m and mission is None and not offer:
                    mission = m.group(1).decode()
                    a = _attrs(text)
                    s.accepted.append(mission)
                    s.mission_keys.append((main_type(a.get('type')), save_text(a.get('name') or '')))
                    if ACTIVE in text:
                        s.active = (n, len(s.accepted) - 1)
                    ended = text.endswith(b'/>')
            elif text.startswith(b'<offer ') and OFFER.match(text):
                s.offers.append(OFFER.match(text).group(1).decode())
                offer = not text.endswith(b'/>')
            elif offer and text.startswith(b'</offer>'):
                offer = False
            if mission and b'[0x' in text:
                for found in OBJ.findall(text):
                    obj = int(found, 16)
                    if obj in objects:
                        s.missions.append(MissionRef(n, mission, obj))
            if text.startswith(b'</mission>') or ended:
                mission = None


def reach(s, hits, children):
    """The pooled values of the cues, followed through the pools (a pool may hold itself: each walked once per value). hits:
    pool key -> [(path, obj)]; children: pool key -> [(path, child key)]."""
    md = []
    for r in s.md:
        if r.path is not None:
            md.append(r)
            continue
        seen, todo = set(), [(r.var, r.obj)]
        while todo:
            path, key = todo.pop()
            if key in seen:
                continue
            seen.add(key)
            md += [MdRef(r.line, r.cue, r.var, path + piece, obj, r.vtype) for piece, obj in hits.get(key, ())]
            todo += [(path + piece, child) for piece, child in children.get(key, ())]
    s.md = md


def owner_table(s):
    """{cue: slot} of the probe's owner table in this save (md.$X4LAN_Owners and md.$X4LAN_OwnerSlots, in step)."""
    cues = s.lists.get((s.md_vars.get('$X4LAN_Owners') or (None, None))[1]) or []
    slots = s.lists.get((s.md_vars.get('$X4LAN_OwnerSlots') or (None, None))[1]) or []
    out = {}
    for (kind, value), (skind, slot) in zip(cues, slots):
        if kind == 'cue' and value and skind == 'integer':
            out[value] = int(slot or 0)
    return out


def owner(s, cue, table, scripts):
    """(slot, how) of a cue: the owner table (the cue or its nearest owned ancestor), else its script's slot, else (None, '-')."""
    at, depth = cue, 0
    while at and depth < 64:
        if table.get(at):
            return table[at], 'table'
        at, depth = s.parent.get(at), depth + 1
    name = s.script_of.get(cue) or ''
    if name in scripts:
        return int(scripts[name]), 'script'
    m = OWNED_SCRIPT.search(name)
    if m:
        return int(m.group(1)), 'script'
    return None, '-'


def boarding_owner(s, cue):
    """The slot whose boarding a mission nobody owns is, by the operation itself, else None. X4 keeps no maker of an
    operation; md Boarding's instance (the mission's cue) holds the operation, the save's operation its attackers. A
    player's boarding is its own as player 1's is in the stock game: the ship that player flies (the save's slot rows)
    is an attacker, and md Boarding asks for exactly that ship (player.entity.controlled: its pods go when it is within
    2 km). A save of 9 Dec (0.26.5-pre1, before the operation's instance was claimed for its maker): player 2's
    operation was nobody's, so player 1's frames ran it, player 2's corvette never sent its marines and the operation
    stood in its approach for good; its mission was listed for player 1, not player 2. Two slots' ships in one operation
    (another player's ship is refused at the boarding's capture, so only an older build's) give the lowest slot. Only the
    player faction's operations; one with no slot's ship (a fleet of NPC pilots) stays nobody's."""
    op = s.cue_operation.get(cue)
    faction, attackers = s.boarding.get(op, (None, ()))
    if op is None or faction != 'player':
        return None
    slots = sorted({s.objects[a][0] for a in attackers if s.objects.get(a, (None, None))[1] == 'ship'})
    return slots[0] if slots else None


def mission_owners(s, scripts, first=()):
    """[slot] of the save's missions in the mission manager's order, 0 nobody's: the owner table's, else the script's (a
    slot's own, or in first: the stock scripts that are player 1's in this session), else a boarding's by its attackers
    (boarding_owner). The probe checks a load by it and gives a mission nobody owns after the load to its slot."""
    table, names = owner_table(s), dict({name: 1 for name in first}, **scripts)
    return [owner(s, cue, table, names)[0] or boarding_owner(s, cue) or 0 for cue in s.accepted]


# A course: the mission of md.Guidance's one GuidanceMission cue. It is its own client's and never a slot's (the probe's
# M.claim leaves it nobody's). X4 lists it after a load as any other accepted mission (the owner's continued game, 19 Dec:
# last of 13; df234f398 had taken it for one the load does not list).
COURSE_TYPE = 'guidance'
MAIN_TYPE = re.compile(r'[A-Za-z0-9_]{1,64}')
ESCAPE = re.compile(r'\[\\([0-7]{3})\]|&(#x[0-9A-Fa-f]{1,6}|#[0-9]{1,7}|quot|apos|lt|gt|amp);')
NAMED = {'quot': '"', 'apos': "'", 'lt': '<', 'gt': '>', 'amp': '&'}


def main_type(value):
    """A mission's main type as the save writes it (type=), '-' for none or another shape (the probe reads it the same)."""
    return value if value and MAIN_TYPE.fullmatch(value) else '-'


def save_text(value):
    """An attribute's text as X4 gives it to Lua after the load: the XML entities and X4's [\\NNN] (octal) undone."""
    def one(m):
        if m.group(1):
            return chr(int(m.group(1), 8))
        name = m.group(2)
        if name.startswith('#'):
            code = int(name[2:], 16) if name[1:2] in ('x', 'X') else int(name[1:])
            return chr(code) if 0 < code < 0x110000 else ''
        return NAMED[name]
    return ESCAPE.sub(one, value)


def saved_owners(s, owners):
    """mission_owners' list as the continue writes it (session 'continue' missions): a course nobody's (COURSE_TYPE)."""
    return [0 if key[0] == COURSE_TYPE else k for k, key in zip(owners, s.mission_keys)]


def mission_keys(s):
    """[[main type, name]] of the save's missions, in the order of mission_owners (session 'continue' mission_keys): the
    probe pairs each saved mission with the load's list by them (native_gate_probe.lua M.pair_missions), not by place."""
    return [[kind, name] for kind, name in s.mission_keys]


def cue_path(s, cue):
    parts, at = [], cue
    while at:
        parts.append(s.names.get(at, '?'))
        at = s.parent.get(at)
    return '%s.%s' % (s.script_of.get(cue), '.'.join(reversed(parts)))


Finding = namedtuple('Finding', 'why fix where owner how held kind obj cue path var line target')


def judge(s, objects, removed, scripts=None, keep=None):
    """(findings, counts): one Finding per reference that is not its holder's own current object. removed: the saved
    numbers of the player objects the continue takes out (empty: a save judged as it is). keep: X4's own player object."""
    table, scripts = owner_table(s), scripts or {}
    ships = {slot: obj for obj, (slot, kind) in objects.items() if kind == 'ship'}
    players = {slot: obj for obj, (slot, kind) in objects.items() if kind == 'player'}
    if keep is not None:
        players[1] = keep
    out, counts = [], Counter()
    for r in s.md:
        script = s.script_of.get(r.cue) or ''
        if OURS.search(script):
            counts['ours'] += 1
            continue
        held, kind = objects[r.obj]
        slot, how = owner(s, r.cue, table, scripts)
        why, target = None, None
        if kind == 'player' and r.obj in removed:
            why, target = 'removed', slot or held
        elif slot and held != slot:
            why, target = 'other', slot
        elif not slot and kind == 'ship' and held != 1:
            why = 'unowned_other'
        if why is None:
            counts['own'] += 1
            continue
        if why == 'unowned_other':
            fix = 'none'
        elif r.path != r.var and not (kind == 'player' and target != 1 and CONTAINER.fullmatch(r.path[len(r.var):])):
            fix = 'unsupported'      # inside a table, or a ship / player 1's object inside a container
        elif kind == 'player' and target != 1:
            fix = 'md'               # a player 2..N's object: made at the take (a list element or a group member too)
        else:
            fix = 'save'             # a ship, or player 1's object: both in the save
        if fix == 'save' and (ships if kind == 'ship' else players).get(target) is None:
            fix = 'unsupported'
        out.append(Finding(why, fix, 'md', slot, how, held, kind, r.obj, r.cue, cue_path(s, r.cue), r.path, r.line, target))
    for r in s.ai:
        if r.obj not in removed:
            continue
        held, kind = objects[r.obj]
        fix = 'signal' if r.script == ESCORT and r.target else 'none'
        out.append(Finding('removed', fix, 'ai', None, '-', held, kind, r.obj, r.entity, r.script, r.var, r.line, r.target))
    for r in s.missions:
        held, kind = objects[r.obj]
        if r.obj in removed:
            out.append(Finding('removed', 'none', 'mission', None, '-', held, kind, r.obj, r.mission, cue_path(s, r.mission), 'target',
                               r.line, None))
    return out, counts


def row(f):
    """The finding's row (the continue's log, the CLI)."""
    cue = f.cue if f.where != 'ai' else '0x%x' % f.cue if f.cue is not None else '-'
    return (f"PLAYER_REF why={f.why} fix={f.fix} where={f.where} owner={f.owner or '-'}/{f.how} holds={f.held}:{f.kind} "
            f"obj=0x{f.obj:x} cue={cue} path={f.path} var={f.var}"
            + ((f' target=0x{f.target:x}' if f.where == 'ai' else f' target={f.target}') if f.target else ''))


# The listeners md.LIB_Generic's waiting libraries register on an object given to them (9.00, read from the library
# definitions: the sub-cue whose event condition names that parameter): {library: {variable: ((sub-cue, event), ...)}}.
# A listener of a waiting sub-cue is made when the save loads; on a player 2..N's object the continue took out it is made
# on nothing (X4: "Error evaluating <event_...> event object: Component 0x0"), and the repoint gives the variable the new
# object but not the listener: an event on that object never reaches that sub-cue (the polls read the variable again).
LISTENED = {'ApproachObject_Handler': {'$ApproachObject': (('ApproachObject_Failed', 'event_object_destroyed'),)},
            'ApproachLocation_Handler': {'$ApproachObject': (('ApproachLocation_Activate_Trigger', 'event_object_changed_sector'),
                                                             ('ApproachLocation_Deactivate_Trigger', 'event_object_changed_sector'))},
            'ReachedSector': {'$TargetObject': (('In_Sector_Check', 'event_object_changed_sector'), ('Target_Destroyed', 'event_object_destroyed'))},
            'LeftSector': {'$TargetObject': (('Left_Sector_Check', 'event_object_changed_sector'),
                                             ('Left_Sector_Target_Destroyed', 'event_object_destroyed'))},
            'ReachedSameSector': {name: (('ReachedSameSector_Check', 'event_object_changed_sector'),
                                         ('ReachedSameSector_Target_Destroyed', 'event_object_destroyed'))
                                  for name in ('$TargetObject', '$TargetObject2')},
            'TransportStoryPassenger': {'$Passenger': (('TransportStoryPassenger_PassengerInShip', 'event_object_changed_object'),
                                                       ('TransportStoryPassenger_PassengerLeftShip', 'event_object_changed_object'))}}
LOST = re.compile(r'[A-Za-z0-9_]{1,96}:event_[a-z_]{1,48}')


def lost_waiting(s, cue, var):
    """[('<sub-cue>:<event>', the waiting sub-cue's saved id), ...]: the listeners on `var` that the library this cue
    refers to registers in a sub-cue the save holds waiting (made at the load on the object it held there), in the
    library's order."""
    table = LISTENED.get(s.names.get(library_of(s, cue), ''), {}).get(var, ())
    if not table:
        return []
    waiting, todo, seen = {}, [cue], set()
    while todo:
        at = todo.pop()
        for child in s.children.get(at, ()):
            if child in seen:
                continue
            seen.add(child)
            todo.append(child)
            if s.state_of.get(child) == 'waiting':
                at_library = library_of(s, child)
                waiting.setdefault(s.names.get(at_library) if at_library else static_name(s, child), child)
    return [(f'{sub}:{event}', waiting[sub]) for sub, event in table if sub in waiting]


def library_of(s, cue):
    """The library cue a saved cue refers to (ref=), its own or, for an instance's cue, its static cue's (base=, whose
    ref= names the library's cue); None when neither refers to one."""
    return s.ref_of.get(cue) or s.ref_of.get(s.base_of.get(cue))


def static_name(s, cue):
    """The definition's name of a saved cue: its own, its static cue's (an instance's sub-cue, base=) or the library
    cue's it refers to (ref=); None when the save names none."""
    for at in (cue, s.base_of.get(cue), library_of(s, cue)):
        name = s.names.get(at) if at else None
        if name and name not in ('?', 'ref'):
            return name
    return None


EVENT_ATTRS = ('object', 'group', 'actor', 'space', 'ship', 'container', 'entity', 'faction')


def listeners_of(script_xml, var):
    """{cue name: event} of a script's definition: the cues whose conditions hold an event on `var` (the variable or a
    property of it: object="$Player", object="$Player.ship")."""
    token = re.compile(re.escape(var) + r'(?![A-Za-z0-9_])')
    out = {}
    for cue in script_xml.iter('cue'):
        conditions = cue.find('conditions')
        if conditions is None or not cue.get('name'):
            continue
        for event in conditions.iter():
            if event.tag.startswith('event_') and any(token.search(event.get(a) or '') for a in EVENT_ATTRS):
                out.setdefault(cue.get('name'), event.tag)
    return out


def defined_waiting(s, cue, var, definition):
    """[('<cue>:<event>', the saved id), ...]: the waiting cues under this cue (the cue holding the variable) whose
    definition (definition(script) -> its parsed md, or None) listens on `var`."""
    script = s.script_of.get(cue)
    xml = definition(script) if definition and script else None
    if xml is None:
        return []
    listen = listeners_of(xml, var)
    out, todo, seen = [], [cue], set()
    while todo:
        at = todo.pop()
        for child in s.children.get(at, ()):
            if child in seen:
                continue
            seen.add(child)
            todo.append(child)
            name = static_name(s, child)
            if s.state_of.get(child) == 'waiting' and name in listen:
                out.append((f'{name}:{listen[name]}', child))
    return sorted(out, key=lambda x: int(x[1]))


def lost_listeners(s, cue, var):
    """['<sub-cue>:<event>', ...] of lost_waiting."""
    return [name for name, _ in lost_waiting(s, cue, var)]


Plan = namedtuple('Plan', 'edits entries vars ships slots findings counts lost paths resets', defaults=((), (), ()))


def plan(s, findings, objects, keep=None, definition=None):
    """The copy's edits for these findings: {source line number: bytes to write in its place}, the MD entries
    [(cue, slot, var index, want)] (want: a saved number, or 0 for the slot's new player object), the variables' names,
    the ships to signal, the slots whose new objects the MD waits for. Raises RefsError on a save it cannot edit."""
    ships = {slot: obj for obj, (slot, kind) in objects.items() if kind == 'ship'}
    players = {slot: obj for obj, (slot, kind) in objects.items() if kind == 'player'}
    if keep is not None:
        players[1] = keep
    rewrites, entries, names, signal, lost, paths, resets = {}, [], [], [], [], [], []
    for f in findings:
        if f.fix == 'save':
            want = (ships if f.kind == 'ship' else players)[f.target]
            rewrites[f.line] = (f.obj, want)
        elif f.fix == 'md':
            want = 0
        elif f.fix == 'signal':
            if f.target not in signal:
                signal.append(f.target)
            continue
        else:
            continue
        var = f.var if f.fix != 'md' else next((r.var for r in s.md if r.line == f.line and r.cue == f.cue and r.path == f.var), f.var)
        if f.fix == 'md' and var != f.var:   # a container: the variable, and the path in it for the MD
            if not CONTAINER.fullmatch(f.var[len(var):]):
                raise RefsError(f'container path {f.var!r}')
        if not VAR.fullmatch(var or ''):
            raise RefsError(f'variable name {var!r}')
        if var not in names:
            names.append(var)
        entries.append((f.cue, f.target, names.index(var) + 1, want))
        gone = (lost_waiting(s, f.cue, var) or defined_waiting(s, f.cue, var, definition)) if f.fix == 'md' and var == f.var else []
        lost.append(','.join(name for name, _ in gone))
        paths.append(f.var if f.fix == 'md' and var != f.var else '')
        resets.extend(c for _, c in gone if c not in resets)
    if len(names) > MAX_VARS:
        raise RefsError(f'{len(names)} variable names (at most {MAX_VARS})')
    slots = sorted({e[1] for e in entries if e[3] == 0})
    counts = Counter(f.fix for f in findings)
    edits = {}
    if entries or signal:
        if s.list_end_line is None or s.md_end_line is None:
            raise RefsError('the save has no list pool or no md section')
        end = s.line_ending
        first = s.max_ref + 1
        ids = list(range(first, first + len(LISTS)))
        columns = ([('cue', e[0]) for e in entries], [('integer', e[1]) for e in entries], [('integer', e[2]) for e in entries],
                   [('component', e[3]) if e[3] else ('integer', 0) for e in entries], [('component', o) for o in signal],
                   [('cue', c) for c in resets])
        pools = b''
        for pid, column in zip(ids, columns):
            if not column:
                pools += b'<ref id="%d"/>' % pid + end
                continue
            pools += b'<ref id="%d">' % pid + end
            for kind, value in column:
                if kind == 'component':
                    pools += b'<value type="component" value="[0x%x]"/>' % value + end
                elif kind == 'integer' and not value:
                    pools += b'<value type="integer"/>' + end
                else:
                    pools += b'<value type="%s" value="%s"/>' % (kind.encode(), str(value).encode()) + end
            pools += b'</ref>' + end
        edits[s.list_end_line] = ('before', pools)
        values = b''.join(b'<value name="%s" type="list" value="%d"/>' % (name.encode(), pid) + end for name, pid in zip(LISTS, ids))
        if s.md_vars_line is not None:
            edits[s.md_vars_line] = ('after', values)
        else:
            edits[s.md_end_line] = ('before', b'<vars>' + end + values + b'</vars>' + end)
        for name in LISTS:
            if name in s.md_vars:
                raise RefsError(f'the save holds md.{name} already (a repoint that never ran)')
    for line, (was, want) in rewrites.items():
        if line in edits:
            raise RefsError(f'line {line} edited twice')
        edits[line] = ('value', was, want)
    return Plan(edits, entries, names, signal, slots, findings, counts, tuple(lost), tuple(paths), tuple(resets))


def active_edit(s, missions):
    """(edits, owner): the copy's edit that takes X4's own active mission away when it is another player's (missions: the
    owners mission_owners() gives, in the same order). X4 saves one active mission, its own player's, and a continue makes it
    slot 1's. A build before the refusal of another player's mission (lockstep_mission_owners.h mpp_active_keep) could keep
    one there: the user's save of 7 Dec held player 2's cadet story as X4's active mission, and after the continue player
    1's HUD led to player 2's satellite. ({}, owner) when it is slot 1's, nobody's or there is none (owner 0)."""
    if s.active is None:
        return {}, 0
    line, index = s.active
    who = missions[index] if index < len(missions) else 0
    return ({line: ('drop', ACTIVE)} if who >= 2 else {}), who


def rewrite(line, edit):
    """What the copy writes for a source line with an edit (plan().edits, active_edit()): the line with its value written
    anew, an attribute taken out, or the line with lines inserted before or after it."""
    if edit[0] == 'before':
        return edit[1] + line
    if edit[0] == 'after':
        return line + edit[1]
    if edit[0] == 'drop':
        if line.count(edit[1]) != 1:
            raise RefsError(f'a rewritten line does not hold {edit[1].decode()} once: {line[:120]!r}')
        return line.replace(edit[1], b'')
    _, was, want = edit
    old = b'[0x%x]' % was
    if line.count(old) != 1:
        raise RefsError(f'a rewritten line does not hold {old.decode()} once: {line[:120]!r}')
    return line.replace(old, b'[0x%x]' % want)


MDSCRIPT = re.compile(rb'<mdscript\s+name="([^"]+)"')


def definitions(folders, aliases=None, log=print):
    """definition(script) -> its parsed md, from the md files of these folders (the unpacked game data's <ext>/md, a
    session overlay's md), read once each on first use; aliases: {a slot's copy: the stock script it is made from} (a
    copy's cues have the stock cues' names). None for a script no folder holds."""
    files, cache = {}, {}
    for folder in folders:
        for path in sorted(Path(folder).glob('*.xml')) if folder and Path(folder).is_dir() else []:
            try:
                with open(path, 'rb') as f:
                    m = MDSCRIPT.search(f.read(4096))
            except OSError:
                continue
            if m:
                files.setdefault(m.group(1).decode(), path)

    def definition(script):
        name = (aliases or {}).get(script, script)
        if name not in cache:
            try:
                cache[name] = ET.parse(files[name]).getroot() if name in files else None
            except (OSError, ET.ParseError) as error:
                log(f'player references: {files[name]}: {error}')
                cache[name] = None
        return cache[name]
    return definition


def block(p):
    """The 'refs' part of a continued session's 'continue' block (session.json; a joiner's overlay makes the MD from it)."""
    out = {'format': FORMAT, 'vars': list(p.vars), 'slots': list(p.slots), 'entries': len(p.entries), 'ships': len(p.ships),
           'findings': dict(Counter(f'{f.why}:{f.fix}' for f in p.findings))}
    if any(p.lost):   # per entry, in the lists' order: the listeners the load made on nothing (lost_listeners)
        out['lost'] = list(p.lost)
    if any(p.paths):  # per entry: the variable and the path in its list or group ('' the variable itself)
        out['paths'] = list(p.paths)
    if p.resets:      # the waiting sub-cues the MD resets after the repoint, so their listeners are made on the new object
        out['resets'] = len(p.resets)
    return out


def check_block(refs):
    """A session's refs block, checked (its names reach the generated MD)."""
    if not isinstance(refs, dict) or refs.get('format') != FORMAT:
        raise RefsError('refs: not a player references block')
    names = refs.get('vars') or []
    if not isinstance(names, list) or len(names) > MAX_VARS or not all(isinstance(v, str) and VAR.fullmatch(v) for v in names) \
            or len(set(names)) != len(names):
        raise RefsError('refs: vars')
    slots = refs.get('slots') or []
    if not isinstance(slots, list) or not all(type(k) is int and 2 <= k <= MAX_SLOTS for k in slots) or len(set(slots)) != len(slots):
        raise RefsError('refs: slots')
    for key in ('entries', 'ships', 'resets'):
        if type(refs.get(key, 0)) is not int or not 0 <= refs.get(key, 0) <= 100000:
            raise RefsError(f'refs: {key}')
    lost = refs.get('lost')
    if lost is not None and not (isinstance(lost, list) and len(lost) == refs.get('entries', 0) and all(
            isinstance(v, str) and (v == '' or all(LOST.fullmatch(part) for part in v.split(','))) and len(v) <= 400 for v in lost)):
        raise RefsError('refs: lost')
    paths = refs.get('paths')
    if paths is not None and not (isinstance(paths, list) and len(paths) == refs.get('entries', 0) and
                                  all(isinstance(v, str) and (v == '' or container_of(v)) for v in paths)):
        raise RefsError('refs: paths')
    return refs


def container_of(path):
    """(variable, container part) of an entry's path ('$Things{2}' -> ('$Things', '{2}')), None when it is none."""
    m = re.fullmatch(r'(\$[A-Za-z_][A-Za-z0-9_]{0,63})(.+)', path or '')
    return (m.group(1), m.group(2)) if m and CONTAINER.fullmatch(m.group(2)) else None


def add_container(branch, full):
    """The MD of one container entry (refs_md): $was the element or the member as it is, the slot's new object put in
    when that is gone (a list element read as null) or another player's, $now as it is after."""
    var, path = container_of(full)
    if path == '{group}':
        ET.SubElement(branch, 'set_value', {'name': '$g', 'exact': f'@$c.{var}'})
        ET.SubElement(branch, 'set_value', {'name': '$was', 'exact': 'if @$g.indexof.{$w} then $w else null'})
        put = ET.SubElement(branch, 'do_if', {'value': '@$w.exists and typeof $g == datatype.group and not $g.indexof.{$w}'})
        ET.SubElement(put, 'add_to_group', {'groupname': '$g', 'object': '$w'})
        ET.SubElement(put, 'set_value', {'name': '$repointed', 'exact': '1', 'operation': 'add'})
        ET.SubElement(branch, 'set_value', {'name': '$now', 'exact': 'if @$g.indexof.{$w} then $w else null'})
        ET.SubElement(branch, 'remove_value', {'name': '$g'})
        return
    if path.startswith("{'"):   # a table's value under a name
        key = path[1:-1]
        ET.SubElement(branch, 'set_value', {'name': '$t', 'exact': f'@$c.{var}'})
        ET.SubElement(branch, 'set_value', {'name': '$was', 'exact': f'if typeof $t == datatype.table then @$t.{{{key}}} else null'})
        put = ET.SubElement(branch, 'do_if', {'value': '@$w.exists and typeof $t == datatype.table and $was != $w and '
                                                       '(not @$was.exists or @global.$X4LAN_Players.indexof.{$was})'})
        ET.SubElement(put, 'set_value', {'name': f'$c.{var}.{{{key}}}', 'exact': '$w'})
        ET.SubElement(put, 'set_value', {'name': '$repointed', 'exact': '1', 'operation': 'add'})
        ET.SubElement(branch, 'set_value', {'name': '$now', 'exact': f'if typeof $t == datatype.table then @$t.{{{key}}} else null'})
        ET.SubElement(branch, 'remove_value', {'name': '$t'})
        return
    steps = [int(n) for n in re.findall(r'\{(\d+)\}', path)]
    inner = f'$c.{var}' + ''.join(f'.{{{n}}}' for n in steps[:-1])
    ET.SubElement(branch, 'set_value', {'name': '$l', 'exact': f'@{inner}'})
    ET.SubElement(branch, 'set_value', {'name': '$was', 'exact': f'if typeof $l == datatype.list and $l.count ge {steps[-1]} then $l.{{{steps[-1]}}} else null'})
    put = ET.SubElement(branch, 'do_if', {'value': f'@$w.exists and typeof $l == datatype.list and $l.count ge {steps[-1]} and $was != $w and '
                                                   '(not @$was.exists or @global.$X4LAN_Players.indexof.{$was})'})
    ET.SubElement(put, 'set_value', {'name': f'{inner}.{{{steps[-1]}}}', 'exact': '$w'})
    ET.SubElement(put, 'set_value', {'name': '$repointed', 'exact': '1', 'operation': 'add'})
    ET.SubElement(branch, 'set_value', {'name': '$now', 'exact': f'if typeof $l == datatype.list and $l.count ge {steps[-1]} then $l.{{{steps[-1]}}} else null'})
    ET.SubElement(branch, 'remove_value', {'name': '$l'})


def refs_md(refs):
    """md/x4lan_player_refs.xml of a continued session (its 'continue' block's refs): once every slot it repoints to has its
    new player object (the probe's naming, global.$X4LAN_Players), every entry the continue put in the save's lists is
    set (a player 2..N's object) and checked, one row each and the count; the protected ships are signalled. An instance
    per set of lists: they are removed at once, so a later continue's lists make a new one."""
    refs = check_block(refs)
    names, slots = refs.get('vars') or [], refs.get('slots') or []
    root = ET.Element('mdscript', {'name': SCRIPT, 'xmlns:xsi': 'http://www.w3.org/2001/XMLSchema-instance',
                                   'xsi:noNamespaceSchemaLocation': 'md.xsd'})
    cue = ET.SubElement(ET.SubElement(root, 'cues'), 'cue', {'name': 'Repoint', 'instantiate': 'true', 'checkinterval': CHECK_INTERVAL})
    ready = ' and '.join([f'md.{LISTS[0]}?', 'global.$X4LAN_Players?'] + [f'@global.$X4LAN_Players.{{{k}}}.exists' for k in slots])
    ET.SubElement(ET.SubElement(cue, 'conditions'), 'check_value', {'value': ready})
    a = ET.SubElement(cue, 'actions')
    for local, name in zip(('$cues', '$slots', '$vars', '$want', '$ships', '$resets'), LISTS):
        ET.SubElement(a, 'set_value', {'name': local, 'exact': f'if md.{name}? then md.{name} else []'})
        ET.SubElement(a, 'remove_value', {'name': f'md.{name}'})
    ET.SubElement(a, 'set_value', {'name': '$names', 'exact': '[' + ', '.join(f"'{n}'" for n in names) + ']'})
    lost = refs.get('lost') or []
    ET.SubElement(a, 'set_value', {'name': '$lost', 'exact': '[' + ', '.join(f"'{v}'" for v in lost) + ']'})
    for counter in ('$repointed', '$right', '$wrong', '$gone', '$changed', '$signalled', '$listeners', '$reset'):
        ET.SubElement(a, 'set_value', {'name': counter, 'exact': '0'})
    each = ET.SubElement(a, 'do_all', {'exact': '$cues.count', 'counter': '$i'})
    ET.SubElement(each, 'set_value', {'name': '$c', 'exact': '$cues.{$i}'})
    ET.SubElement(each, 'set_value', {'name': '$k', 'exact': '@$slots.{$i}'})
    ET.SubElement(each, 'set_value', {'name': '$w', 'exact': 'if typeof $want.{$i} == datatype.component then $want.{$i} '
                                                             'else @global.$X4LAN_Players.{$k}'})
    ET.SubElement(each, 'set_value', {'name': '$was', 'exact': 'null'})
    ET.SubElement(each, 'set_value', {'name': '$now', 'exact': 'null'})
    ET.SubElement(each, 'set_value', {'name': '$result', 'exact': "'gone'"})
    alive = ET.SubElement(each, 'do_if', {'value': 'typeof $c == datatype.cue'})
    # a container (paths): this entry's element of a list, or a member of a group, by the entry's own number
    paths = refs.get('paths') or []
    first = True
    for n, path in enumerate(paths, 1):
        if not path:
            continue
        branch = ET.SubElement(alive, 'do_if' if first else 'do_elseif', {'value': f'$i == {n}'})
        first = False
        add_container(branch, path)
    for index, name in enumerate(names, 1):
        branch = ET.SubElement(alive, 'do_if' if index == 1 and first else 'do_elseif', {'value': f'@$vars.{{$i}} == {index}'})
        ET.SubElement(branch, 'set_value', {'name': '$was', 'exact': f'@$c.{name}'})
        # gone (the removed object reads as null) or another player's object: the slot's own; anything else a script
        # set meanwhile stays
        moved = ET.SubElement(branch, 'do_if', {'value': '@$w.exists and $was != $w and (not @$was.exists or '
                                                         '@global.$X4LAN_Players.indexof.{$was})'})
        ET.SubElement(moved, 'set_value', {'name': f'$c.{name}', 'exact': '$w'})
        ET.SubElement(moved, 'set_value', {'name': '$repointed', 'exact': '1', 'operation': 'add'})
        ET.SubElement(branch, 'set_value', {'name': '$now', 'exact': f'@$c.{name}'})
    judged = ET.SubElement(alive, 'do_if', {'value': '$now == $w and @$w.exists'})
    ET.SubElement(judged, 'set_value', {'name': '$result', 'exact': "if $was == $w then 'right' else 'repointed'"})
    ET.SubElement(judged, 'set_value', {'name': '$right', 'exact': '1', 'operation': 'add'})
    wrong = ET.SubElement(alive, 'do_elseif', {'value': 'not @$now.exists or @global.$X4LAN_Players.indexof.{$now} or '
                                                        '@player.entity.$X4LAN_Pilots.{$now}.exists'})
    ET.SubElement(wrong, 'set_value', {'name': '$result', 'exact': "'wrong'"})
    ET.SubElement(wrong, 'set_value', {'name': '$wrong', 'exact': '1', 'operation': 'add'})
    changed = ET.SubElement(alive, 'do_else')
    ET.SubElement(changed, 'set_value', {'name': '$result', 'exact': "'changed'"})
    ET.SubElement(changed, 'set_value', {'name': '$changed', 'exact': '1', 'operation': 'add'})
    gone = ET.SubElement(each, 'do_if', {'value': "$result == 'gone'"})
    ET.SubElement(gone, 'set_value', {'name': '$gone', 'exact': '1', 'operation': 'add'})
    ET.SubElement(each, 'debug_text', {'text': "'[X4LAN] PLAYER_REF n=%s slot=%s cue=%s var=%s was=%s now=%s result=%s time=%s'"
                                               ".[$i, $k, $c, @$names.{@$vars.{$i}}, $was, $now, $result, player.age]"})
    # the listeners the load made on nothing in that cue's waiting sub-cues (named by the continue): an event on the object
    # never reaches them, the step's polls do; one row each entry, so a step stuck after a continue is named in the log
    listener = ET.SubElement(each, 'do_if', {'value': "@$lost.{$i} != '' and @$lost.{$i} != null"})
    ET.SubElement(listener, 'set_value', {'name': '$listeners', 'exact': '1', 'operation': 'add'})
    ET.SubElement(listener, 'debug_text', {'text': "'[X4LAN] PLAYER_REF_LISTENER n=%s slot=%s cue=%s var=%s lost=%s result=%s time=%s'"
                                                   ".[$i, $k, $c, @$names.{@$vars.{$i}}, $lost.{$i}, $result, player.age]"})
    # the waiting sub-cues whose listeners the load made on nothing: reset, so they wait again and make them on the
    # objects their variables hold now (a cue no longer waiting is left as it is)
    again = ET.SubElement(a, 'do_all', {'exact': '$resets.count', 'counter': '$i'})
    ET.SubElement(again, 'set_value', {'name': '$r', 'exact': '$resets.{$i}'})
    ET.SubElement(again, 'set_value', {'name': '$result', 'exact': "'gone'"})
    waits = ET.SubElement(again, 'do_if', {'value': 'typeof $r == datatype.cue and $r.state == cuestate.waiting'})
    ET.SubElement(waits, 'reset_cue', {'cue': '$r'})
    ET.SubElement(waits, 'set_value', {'name': '$reset', 'exact': '1', 'operation': 'add'})
    ET.SubElement(waits, 'set_value', {'name': '$result', 'exact': "'reset'"})
    other = ET.SubElement(again, 'do_elseif', {'value': 'typeof $r == datatype.cue'})
    ET.SubElement(other, 'set_value', {'name': '$result', 'exact': "'not_waiting'"})
    ET.SubElement(again, 'debug_text', {'text': "'[X4LAN] PLAYER_REF_RESET n=%s cue=%s result=%s time=%s'.[$i, $r, $result, player.age]"})
    signal = ET.SubElement(a, 'do_all', {'exact': '$ships.count', 'counter': '$i'})
    alive = ET.SubElement(signal, 'do_if', {'value': '@$ships.{$i}.exists'})
    ET.SubElement(alive, 'signal_objects', {'object': '$ships.{$i}', 'param': f"'{SIGNAL}'"})
    ET.SubElement(alive, 'set_value', {'name': '$signalled', 'exact': '1', 'operation': 'add'})
    ET.SubElement(a, 'debug_text', {'text': "'[X4LAN] PLAYER_REFS checked=%s repointed=%s right=%s wrong=%s gone=%s changed=%s "
                                            "ships=%s/%s vars=" + ','.join(names) + " listeners_lost=%s reset=%s/%s time=%s'.[$cues.count, $repointed, $right, "
                                            "$wrong, $gone, $changed, $signalled, $ships.count, $listeners, $reset, $resets.count, player.age]"})
    ET.indent(root, ' ')
    return ('<?xml version="1.0" encoding="utf-8"?>\n'
            '<!-- Generated by tools/dev/native_gate_player_refs.py for one continued session (overlay only, never in git). -->\n'
            + ET.tostring(root, encoding='unicode') + '\n')


def write_md(out, session):
    """The refs MD of a continued session in an overlay folder; [] when its continue block repoints nothing in MD."""
    refs = ((session or {}).get('continue') or {}).get('refs')
    if not refs or not (refs.get('entries') or refs.get('ships')):
        return []
    path = Path(out) / MD_FILE
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(refs_md(refs), encoding='utf-8')
    return [MD_FILE]


def main(argv=None):
    ap = argparse.ArgumentParser(description=__doc__.split('\n\n')[0])
    sub = ap.add_subparsers(dest='cmd', required=True)
    c = sub.add_parser('check', help='every player reference of a save that is not its holder\'s own (one row each, the count)')
    c.add_argument('save')
    c.add_argument('--sidecar', help='the save\'s sidecar (default: SAVE without .xml.gz, .json)')
    c.add_argument('--live', action='store_true', help='judge the save as it is (nothing taken out)')
    args = ap.parse_args(argv)
    save = Path(args.save)
    sidecar = Path(args.sidecar) if args.sidecar else save.with_name(save.name[:-len('.xml.gz')] + '.json')
    side = json.loads(sidecar.read_text(encoding='utf-8'))
    objects = objects_of(side.get('slots'))
    s = scan(save, objects)
    keep = objects_of({'1': (side.get('slots') or {}).get('1') or {}})
    keep = next((o for o, (k, kind) in keep.items() if kind == 'player'), None)
    removed = set() if args.live else {o for o in s.players if o != keep and o in objects}
    import native_gate_milestones as milestones
    findings, counts = judge(s, objects, removed, milestones.script_owners((side.get('session') or {}).get('slots')), keep)
    for f in findings:
        print(row(f))
    total = Counter(f.why for f in findings)
    wrong = sum(n for why, n in total.items() if why != 'unowned_other')
    print(f"PLAYER_REFS findings={len(findings)} wrong={wrong} " + ' '.join(f'{k}={v}' for k, v in sorted(total.items()))
          + f" own={counts['own']} ours={counts['ours']}")
    return 1 if wrong else 0


if __name__ == '__main__':
    sys.path.insert(0, str(Path(__file__).resolve().parent))
    sys.exit(main())
