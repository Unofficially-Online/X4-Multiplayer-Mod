"""Every mission and every start, played as player 1 and as player 2, with a ledger that keeps what each reached.

    python tools/dev/mission_sweep.py plan [--missions gm:GM_Scan:1,...] [--drive 120]
    python tools/dev/mission_sweep.py run --snapshot SAVE.xml.gz --session session.json --gate-dll x4lan_gate_64.dll
                                          [--world NAME] [--missions ...|--family generic] [--batch 10] [--drive 120]
    python tools/dev/mission_sweep.py chains --snapshot ... --session ... --gate-dll ... [--players 1] [--family plot]
                                             [--missions plot:story_boron,...] [--drive 600]   (tools/dev/mission_chains.py)
    python tools/dev/mission_sweep.py report [--ledger FILE] [--how]
    python tools/dev/mission_sweep.py parse CLIENT1.log CLIENT2.log [--run RUNDIR] [--missions ...]

The list of what there is to play comes from tools/dev/mission_catalog.py (the game's own scripts). `run` plays the
generic missions in sessions of --batch missions each (one session after another, each recorded as soon as it ends),
in the world of the given session save (--world names it in the ledger: the start it was made from). For each mission,
both players, a few seconds apart, in the same session:
  1. X4's own generator of that mission is asked for that variant at the stations nearest the player's ship, inside
     that player's scope (script op gm_force; MD GmForce): the offer is that player's, as X4's per-player offers are;
  2. the player accepts it as the mission offer menus do (offers_mark, offer_accept_new);
  3. every client lists its own player's missions (mis_list): an individual mission is in its player's list only;
  4. the mission bot (op bot) plays it for --drive seconds with a person's calls (active mission, autopilot, target,
     guns, scan, docking request), reading the objective every two seconds; the player's ship cannot die (op god) and
     the account has money (op wallet): the cheats a test may use;
  5. what is left of it is aborted; the generator's end report gives the mission's feedback value.
The NPC location missions (ids gmnpc:<GM>:<N>, --family npc: every variant of every generator md.NPC_Missions.SelectMission
asks in the stock scripts, npc_missions) are played the same way but offered as X4 offers them, by a person on a station:
  1. X4's own md.<GM>.GenerateNPCMission is asked for that variant at the stations nearest the player's ship, inside
     that player's scope (op npc_force in place of gm_force; MD NpcForce, tools/dev/native_gate_bot_npcforce.xml): its
     client stands on the station and offers the job in person (an offer the offer lists do not show);
  2. the bot takes it as a person does (its taker npc: dock at the client's station, talk, "Ask for: Job offer", the
     briefing's Accept), NPC_TAKE ticks on top of the drive window, then plays the mission;
  3. every client lists its own player's missions every NPC_LIST_EVERY ticks (the accept comes when the flight is done);
  4. as above. Accepted is the MD's own accept (MT_NPC_ACCEPTED), started the mission in its player's list.
What it reached, per player: generated, accepted, started, objective (the mission named a step), progress (a step
counted up), completed (X4's own completion: its logbook entry or a positive end value). A player passes a mission
when it reaches what player 1 reaches (player 1 is X4's own player: the reference), with no more script errors, with
the mission in its own list only, while the clients stay in step. `no_variant`: X4 would not make that variant in this
world for that player (try another world: another start).

Single player first (--solo, the user's order of 23 Nov): player 1, X4's own player, plays alone (the session stack
needs two clients: the second only watches); the bot's score per mission (completed = pass, anything less is open: a
bot to improve, not a fault), in the ledger's 'sp' column. Then multiplayer with the same bots, where player 2 is held to player 1.

The ledger (.local/mission-sweep/ledger.json) keeps, per mission and per player, the best level ever reached and every
run's row (world, level, verdict, notes), and per start and player whether a session ran on it; `report` prints what
is done and what is open. Rows and playbooks kept under an id the catalogue renamed (mission_catalog.RENAMED) are carried
to its first new id; the rows of an id renamed to none (no mission) are kept apart under the ledger's 'excluded'.
Exit code of run: 0 every played mission passed, 1 a failure or a split, 2 the run itself did not work.
"""
import argparse
import datetime
import json
import re
import sys
from pathlib import Path
import xml.etree.ElementTree as ElementTree

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / 'tools/dev'))
import mission_catalog  # noqa: E402
import mission_matrix   # noqa: E402

LEVELS = ('none', 'no_variant', 'generated', 'accepted', 'started', 'objective', 'progress', 'completed')
LEDGER = ROOT / '.local/mission-sweep/ledger.json'
START = 120           # window tick of the first mission
GAP = 200             # ticks between player 1's ask and player 2's (player 1 has accepted before player 2's ask
                      # removes the open offers)
ACCEPT = 150          # ticks from the ask to the accept
OFFERS_SHOWN = 100    # ticks from the ask to every client's look at its offer list (generated, not yet accepted)
SHOWN = re.compile(r'n=(\d+) all=(\d+) owners=(\S+)')
WALLET = 50000000     # credits the test account gets once (enough for wares and fees)
GOD_TICK, WALLET_TICK = 31, 40   # plan ticks of the cheats (slot k's god at GOD_TICK + k - 1)
DRIVE_MIN, DRIVE_MAX, DRIVE_DEFAULT = 5.0, 60.0, 15.0   # minutes of a mission's drive window (drive_windows)
NPC_TAKE = 5 * 60 * 30   # ticks on top of an NPC mission's drive window: the bot flies, docks and talks to take it
NPC_LIST_EVERY = 600     # ticks between two mission lists of every client during an NPC mission's test

GM_ROW = re.compile(r'\[X4LAN\] MT_GM result=(\w+) gen=(\w+) variant=(\d+) slot=(\d+) player=(\S+)(.*?) time=(\S+)')
GM_ASK = re.compile(r'\[X4LAN\] MT_GM_ASK gen=(\w+) variant=(\d+) slot=(\d+) player=(\S+) ship=(\S+) sector=(.*?) stations=(\d+)')
GM_END = re.compile(r'\[X4LAN\] MT_GM_END gen=(\w+) variant=(\d+) slot=(\d+) player=(\S+) value=(\S+)')
REAL_END = re.compile(r'\[X4LAN\] MT_REAL end=(\w+) name=(.*?) reward=(\S+) player=(\S+) money=')
OP_ROW = re.compile(r'UI_REPLAY_SCRIPT tick=(\d+) op=(\w+) ok=(\w+) result=(.*)')
BOT_ROW = re.compile(r'MT_BOT mission=(\S+) type=(\S+) progress=(\d+)/(\d+) (.*?) action=(.*?) objective=(\S*)')
# The NPC force's rows (MD NpcForce) and the bot's take rows (its taker npc, tools/dev/native_gate_bot_npcforce.lua)
NPC_ROW = re.compile(r'\[X4LAN\] MT_NPC result=(\w+) gen=(\w+) variant=(\d+) slot=(\d+) player=(\S+)(.*?) time=(\S+)')
NPC_ASK = re.compile(r'\[X4LAN\] MT_NPC_ASK gen=(\w+) variant=(\d+) slot=(\d+) player=(\S+) ship=(\S+) sector=(.*?) stations=(\d+)')
NPC_END = re.compile(r'\[X4LAN\] MT_NPC_END gen=(\w+) variant=(\d+) slot=(\d+) player=(\S+) value=(\S+)')
NPC_ACCEPTED = re.compile(r'\[X4LAN\] MT_NPC_ACCEPTED gen=(\w+) variant=(\d+) slot=(\d+) player=(\S+)')
NPC_WAIT = re.compile(r'\[X4LAN\] MT_NPC_WAIT gen=(\w+) variant=(\d+) slot=(\d+) player=(\S+) station=(\S+)')
TAKE_ROW = re.compile(r'MT_BOT take=(\S+) action=(\S*)')
# What NpcForce answers when X4 makes no such offer there (no station to offer at, no client placed, no variant)
NPC_NO_OFFER = ('no_variant', 'no_scene', 'no_station')


def norm(name):
    return re.sub(r'\s+', '_', (name or '').strip())


def parse_ids(text):
    """'gm:GM_Scan:1' -> ('GM_Scan', 1); 'gmnpc:GM_Scan:1' the same."""
    _, gen, variant = text.split(':')
    return gen, int(variant)


def is_npc(mission):
    """An NPC location mission: offered in person by a client on a station (npc_force), not by a generator's offer."""
    return mission.startswith('gmnpc:')


def carried_id(mission):
    """The catalogue id that a ledger row or a playbook kept under `mission` belongs to now: by mission_catalog.RENAMED
    the first new id of a renamed one (the others were inside it), None for one renamed to none (no mission: the
    catalogue's EXCLUDED says why), else `mission` itself."""
    if mission not in mission_catalog.RENAMED:
        return mission
    new_ids = mission_catalog.RENAMED[mission]
    return new_ids[0] if new_ids else None


# ---------------------------------------------------------------- the NPC location missions

NPC_ASKED = re.compile(r'md\.([A-Za-z0-9_]+)\.GenerateNPCMission\b')
NPC_VARIANT = re.compile(r'<cue\s+name="GenerateNPCMission_Variant_(\d+)"')
XML_COMMENT = re.compile(r'<!--.*?-->', re.S)


def select_mission_asks(text):
    """The GM names SelectMission's cue asks in one npc_missions.xml (comments are not read: ElementTree drops them);
    a file that does not parse is read whole, its comments cut out."""
    try:
        root = ElementTree.fromstring(text.encode('utf-8'))
    except ElementTree.ParseError:
        return NPC_ASKED.findall(XML_COMMENT.sub('', text))
    cue = next((c for c in root.iter('cue') if c.get('name') == 'SelectMission'), None)
    if cue is None:
        return []
    return [name for element in cue.iter() for value in element.attrib.values() for name in NPC_ASKED.findall(value)]


def npc_generators(md):
    """The generators md.NPC_Missions.SelectMission asks, in its order: the GM names of its cue's live lines (a
    commented-out line, GM_Transport_Passengers in 9.00, is no offer). A DLC's diff of the script adds its lines."""
    names = []
    for _, _, text, is_diff in md.get('npc_missions', ()):
        found = NPC_ASKED.findall(XML_COMMENT.sub('', text)) if is_diff else select_mission_asks(text)
        names += [name for name in found if name not in names]
    return names


def npc_missions(root):
    """Every NPC location mission of the stock game (base and DLCs): each variant, a GenerateNPCMission_Variant_N cue
    of a generator SelectMission asks, as a catalogue-shaped entry 'gmnpc:<GM>:<N>' (the catalogue's own entries, when
    it lists them, have the same ids). A generator without a variant cue makes no id."""
    md = mission_catalog.scripts(root)
    by_name = {}
    for stem, versions in md.items():
        for _, _, text, _ in versions:
            match = mission_catalog.MDSCRIPT.search(text)
            if match:
                by_name.setdefault(match.group(1), stem)
    out = []
    for name in npc_generators(md):
        versions = md.get(by_name.get(name), ())
        texts = [XML_COMMENT.sub('', text) for _, _, text, _ in versions]
        variants = sorted({int(v) for text in texts for v in NPC_VARIANT.findall(text)})
        files = ['%s/md/%s.xml' % (ext, by_name[name]) for ext, _, _, _ in versions]
        for variant in variants:
            out.append({'id': 'gmnpc:%s:%d' % (name, variant), 'family': 'npc', 'script': name, 'files': files,
                        'part': 'NPC variant %d' % variant, 'scope': 'individual',
                        'why': "a generic mission is the player's own (decision of 1 Nov 2026)", 'test': 'npc_force',
                        'generator': 'md.%s.GenerateNPCMission' % name, 'variant': variant,
                        'offered': 'in person by a client on a station (md.NPC_Missions.SelectMission)'})
    return out


def with_npc(catalog, root):
    """The catalogue and the NPC location missions it does not list yet."""
    known = {e['id'] for e in catalog}
    return catalog + [e for e in npc_missions(root) if e['id'] not in known]


# ---------------------------------------------------------------- the plan

class Test:
    """One mission played by one player: where its ops sit in the plans. An NPC mission's bot starts at the accept's
    tick (it takes the offer itself) and has NPC_TAKE ticks more for that."""

    def __init__(self, mission, slot, ask, drive):
        self.mission, self.slot, self.ask = mission, slot, ask
        self.gen, self.variant = parse_ids(mission)
        self.npc = is_npc(mission)
        self.accept = ask + ACCEPT
        self.listed = self.accept + 60
        if self.npc:
            self.bot = self.accept
            drive += NPC_TAKE
        else:
            self.bot = self.accept + 90
        self.drive = drive
        self.abort = self.bot + drive + 30
        self.until = self.abort + 60


def drive_of(drive, mission):
    """The bot's ticks for one mission: a number for all, or a function of the mission (drive_windows)."""
    return drive(mission) if callable(drive) else drive


def drive_windows(playbooks=None):
    """Per-mission drive windows from the playbooks' minutes (.local/mission-sweep/playbooks/<id>.json, 'minutes': a
    person's play-through): 1.5 times that, at least DRIVE_MIN and at most DRIVE_MAX minutes, in ticks; a mission
    without a playbook gets DRIVE_DEFAULT. Live 23 Nov: 150 s flat left every flight to another sector unfinished.
    A playbook of a renamed id is the first new id's (carried_id) unless that id has one of its own; one of an id
    renamed to none is no mission's."""
    folder = Path(playbooks) if playbooks else SWEEP / 'playbooks'
    own = {}
    carried = {}
    for path in folder.glob('*.json') if folder.is_dir() else ():
        try:
            book = json.loads(path.read_text(encoding='utf-8'))
        except (OSError, ValueError):
            continue
        if not isinstance(book.get('minutes'), (int, float)) or not book.get('id'):
            continue
        mission = carried_id(book['id'])
        if mission is None:
            continue
        if mission == book['id']:
            own[mission] = float(book['minutes'])
        else:
            carried[mission] = float(book['minutes'])
    known = dict(carried)
    known.update(own)

    def window(mission):
        minutes = known.get(mission)
        minutes = DRIVE_DEFAULT if minutes is None else min(DRIVE_MAX, max(DRIVE_MIN, minutes * 1.5))
        return int(minutes * 60 * 30)
    return window


def schedule(missions, players, drive, solo=False):
    """[Test] in plan order: per mission, each player GAP ticks after the one before; the next mission when the last
    player's test is over. solo: player 1 alone plays (single player: the other clients only watch)."""
    tests, tick = [], START
    under = [1] if solo else list(range(1, players + 1))
    for mission in missions:
        first = tick
        for n, slot in enumerate(under):
            tests.append(Test(mission, slot, first + n * GAP, drive_of(drive, mission)))
        tick = max(t.until for t in tests[-len(under):]) + 30
    return tests, tick


def plans(tests, players, drive):
    out = [[] for _ in range(players)]
    for k in range(1, players + 1):                        # the cheats, canonical: in every plan at the same ticks
        for plan in out:
            plan.append((GOD_TICK - 1 + k, 'god', k))
    for plan in out:
        plan.append((WALLET_TICK, 'wallet', WALLET))
    for t in tests:
        own = out[t.slot - 1]
        own.append((t.ask - 10, 'offers_mark'))
        if t.npc:
            # the client's offer in person: the bot takes it (taker npc) and plays it; every client's list on a stride,
            # since the accept comes whenever the flight to the client is done
            for plan in out:
                plan.append((t.ask, 'npc_force', t.gen, t.variant, t.slot))
                plan.append((t.bot, 'every', NPC_LIST_EVERY, t.abort - 30, [['mis_list']]))
            own += [(t.bot, 'bot', t.drive), (t.abort, 'mis_abort_new')]
            continue
        for plan in out:
            plan.append((t.ask, 'gm_force', t.gen, t.variant, t.slot))
            plan.append((t.ask + OFFERS_SHOWN, 'offers_shown'))   # #57: whose offers each client's map list shows
        own += [(t.accept, 'offer_accept_new'), (t.accept + 45, 'mis_new'), (t.accept + 50, 'mis_look'),
                (t.bot, 'bot', t.drive), (t.abort, 'mis_abort_new')]
        for plan in out:
            plan.append((t.listed, 'mis_list'))
    return [sorted(p, key=lambda e: e[0]) for p in out]


def script(missions, players, drive_ticks, solo=False):
    tests, end = schedule(missions, players, drive_ticks, solo)
    return mission_matrix.lua(plans(tests, players, drive_ticks)), end, tests


# ---------------------------------------------------------------- the rows

def read_client(path):
    """What one client logged: gm rows, op rows by tick, end rows, bot rows and script errors (with the last op tick
    seen before each error line: errors belong to the test whose window holds that tick); the NPC force's rows (npc,
    npc_ask, npc_wait, npc_end, npc_accepted) and the bot's take rows (take: tick, taker, action)."""
    out = {'gm': [], 'ask': [], 'end': [], 'real': [], 'ops': [], 'bot': [], 'errors': [],
           'npc': [], 'npc_ask': [], 'npc_wait': [], 'npc_end': [], 'npc_accepted': [], 'take': []}
    lines = mission_matrix.read_lines(path)
    # The rows give the session's tick; the plan's ticks count from the window's first (live, 23 Nov: +40). The plan's
    # wallet op sits at WALLET_TICK, its first god at GOD_TICK: their rows give the offset.
    offset = 0
    for line in lines:
        m = OP_ROW.search(line)
        if m and m.group(2) in ('wallet', 'god'):
            offset = int(m.group(1)) - (WALLET_TICK if m.group(2) == 'wallet' else GOD_TICK)
            if m.group(2) == 'wallet':
                break
    out['offset'] = offset
    tick = 0
    for line in lines:
        if 'Error in MD' in line or 'Error in AI' in line:
            out['errors'].append(tick)
            continue
        m = OP_ROW.search(line)
        if m:
            tick = int(m.group(1)) - offset
            out['ops'].append((tick, m.group(2), m.group(3), m.group(4).strip()))
            b = BOT_ROW.search(m.group(4))
            if b:
                out['bot'].append((tick,) + b.groups())
            taken = TAKE_ROW.search(m.group(4))
            if taken:
                out['take'].append((tick,) + taken.groups())
            continue
        for key, rx in (('gm', GM_ROW), ('ask', GM_ASK), ('end', GM_END), ('real', REAL_END), ('npc', NPC_ROW),
                        ('npc_ask', NPC_ASK), ('npc_wait', NPC_WAIT), ('npc_end', NPC_END), ('npc_accepted', NPC_ACCEPTED)):
            m = rx.search(line)
            if m:
                out[key].append(m.groups())
                break
    return out


def judge(tests, clients):
    """{(mission, slot): {level, notes, errors, own_only}} from every client's rows."""
    result = {}
    for t in tests:
        own = clients[t.slot - 1]
        if t.npc:
            result[(t.mission, t.slot)] = judge_npc(t, own, clients)
            continue
        notes, level, offers_ok = [], 'none', True
        made = [g for g in own['gm'] if g[1] == t.gen and int(g[2]) == t.variant and int(g[3]) == t.slot]
        if made:
            level = 'generated' if made[0][0] == 'generated' else ('no_variant' if made[0][0] == 'no_variant' else 'none')
            if made[0][0] not in ('generated', 'no_variant'):
                notes.append(made[0][0])
        name = None
        if made and made[0][0] == 'generated':
            found = re.search(r' name=(.*)$', made[0][5])
            name = norm(found.group(1)) if found else None
        ops = [o for o in own['ops'] if t.ask - 10 <= o[0] <= t.until]

        def op(kind):
            return next((o for o in ops if o[1] == kind), None)
        accepted = op('offer_accept_new')
        if level == 'generated' and accepted and accepted[2] == 'true' and accepted[3].startswith('accepted '):
            level = 'accepted'
            if name and not accepted[3].endswith(name):
                notes.append('accepted another offer: ' + accepted[3][9:80])
        elif accepted and level == 'generated':
            notes.append('accept: ' + accepted[3][:60])
        new = op('mis_new')
        started = new and re.match(r'new=([1-9])', new[3])
        if level == 'accepted' and started:
            level = 'started'
        bots = [b for b in own['bot'] if t.bot <= b[0] <= t.abort]
        if level == 'started' and any(b[7] for b in bots):
            level = 'objective'
        if level == 'objective' and any(int(b[3]) > 0 for b in bots):
            level = 'progress'
        player = next((a[3] for a in own['ask'] if int(a[2]) == t.slot), None)
        ended = [e for e in own['real'] if e[0] == 'completed' and (player is None or e[3] == player) and (not name or norm(e[1]) == name)]
        values = [e for e in own['end'] if e[0] == t.gen and int(e[1]) == t.variant and int(e[2]) == t.slot]
        if level in ('started', 'objective', 'progress') and (ended or any(_positive(v[4]) for v in values)):
            level = 'completed'
        if values:
            notes.append('end value ' + values[0][4])
        if bots:
            notes.append('bot: ' + ', '.join(sorted({b[6].split(' ')[0] for b in bots})))
        # individual: the mission is in its own player's list only. Two players' missions of one generator often have
        # the same name (Barter wares, live 30 Nov): a client's list holds this one when the name is there once more
        # than in its last list before this accept (its own mission of the same kind stays where it was).
        own_only = None
        if name and level not in ('none', 'no_variant', 'generated', 'accepted'):
            own_only = True
            for k, client in enumerate(clients, 1):
                row = next((o for o in client['ops'] if o[1] == 'mis_list' and o[0] == t.listed), None)
                before = [o for o in client['ops'] if o[1] == 'mis_list' and o[0] < t.accept]
                had = before[-1][3].split().count(name) if before else 0
                listed = bool(row and row[3].split().count(name) > had)
                if (k == t.slot) != listed:
                    own_only = False
                    notes.append('client %d %s it in its list' % (k, 'has' if listed else 'lacks'))
        if level != 'no_variant' and level != 'none' and t.slot != 1:
            for k, client in enumerate(clients, 1):
                shown = shown_owners(client, t.ask + OFFERS_SHOWN)
                if shown is None:
                    continue
                others = sorted(s for s in shown if s not in (0, k))
                if others:
                    offers_ok = False
                    notes.append('client %d lists offers of slot %s' % (k, ','.join(map(str, others))))
                elif k == t.slot and k not in shown:
                    notes.append('client %d lists no offer of its own' % k)
        errors = sum(1 for e in own['errors'] if t.ask - 10 <= e <= t.until)   # an op's MD errors print before its row
        result[(t.mission, t.slot)] = {'level': level, 'notes': notes, 'errors': errors, 'own_only': own_only, 'name': name,
                                       'offers_own': offers_ok}
    return result


def shown_owners(client, tick):
    """{slot: count} of the offers_shown row at that plan tick (0: nobody's), or None without one."""
    row = next((o for o in client['ops'] if o[1] == 'offers_shown' and o[0] == tick and o[2] == 'true'), None)
    m = row and SHOWN.match(row[3])
    if not m:
        return None
    return {} if m.group(3) == '-' else {int(k): int(v) for k, v in (p.split(':') for p in m.group(3).split(','))}


def listed_ticks(client, name, t):
    """The ticks of a test's window at which this client's mission list holds the mission (its name), in order."""
    if not name:
        return []
    return sorted(o[0] for o in client['ops']
                  if o[1] == 'mis_list' and t.bot <= o[0] <= t.until and name in o[3].split())


def take_steps(takes):
    """The taker's steps in the order they first came ('npc_dock', 'npc_talk', 'npc_ask', 'npc_accept' ...)."""
    steps = []
    for _, _, action in takes:
        step = '_'.join(action.split('_')[:2])
        if step not in steps:
            steps.append(step)
    return steps


def judge_npc(t, own, clients):
    """One NPC mission's test, on the same levels as a generic mission's: generated (MT_NPC result=generated), accepted
    (the MD's own accept, MT_NPC_ACCEPTED, or the mission in its player's list), started (in its player's list), then
    the bot's rows and the end as for a generic mission. No offer (no station, no client placed, no variant) is
    no_variant with the reason. Own only: at the first list that holds it, every other client's list does not."""
    notes, level, name = [], 'none', None
    rows = [r for r in own['npc'] if r[1] == t.gen and int(r[2]) == t.variant and int(r[3]) == t.slot]
    made = next((r for r in rows if r[0] == 'generated'), None)
    if made:
        level = 'generated'
        found = re.search(r' name=(.*)$', made[5])
        name = norm(found.group(1)) if found else None
    elif rows:
        if rows[0][0] in NPC_NO_OFFER:
            level = 'no_variant'
        notes.append('no offer: %s%s' % (rows[0][0], rows[0][5]))
    if any(r[0] == 'offer_removed' for r in rows):
        notes.append('the offer was removed before the accept')
    waits = [w for w in own['npc_wait'] if w[0] == t.gen and int(w[1]) == t.variant and int(w[2]) == t.slot]
    if waits:
        notes.append('waited at %s for the player (no client placed before)' % waits[0][4])
    accepted = [a for a in own['npc_accepted'] if a[0] == t.gen and int(a[1]) == t.variant and int(a[2]) == t.slot]
    lists = listed_ticks(own, name, t)
    if level == 'generated' and (accepted or lists):
        level = 'accepted'
    if level == 'accepted' and lists:
        level = 'started'
    takes = [k for k in own['take'] if t.bot <= k[0] <= t.until and k[1] == 'npc']
    if takes:
        notes.append('take: %s; last: %s' % (', '.join(take_steps(takes)), takes[-1][2][:80]))
    bots = [b for b in own['bot'] if t.bot <= b[0] <= t.abort]
    if level == 'started' and any(b[7] for b in bots):
        level = 'objective'
    if level == 'objective' and any(int(b[3]) > 0 for b in bots):
        level = 'progress'
    player = next((a[3] for a in own['npc_ask'] if a[0] == t.gen and int(a[1]) == t.variant and int(a[2]) == t.slot), None)
    ended = [e for e in own['real'] if e[0] == 'completed' and (player is None or e[3] == player) and (not name or norm(e[1]) == name)]
    values = [e for e in own['npc_end'] if e[0] == t.gen and int(e[1]) == t.variant and int(e[2]) == t.slot]
    if level in ('started', 'objective', 'progress') and (ended or any(_positive(v[4]) for v in values)):
        level = 'completed'
    if values:
        notes.append('end value ' + values[0][4])
    if bots:
        notes.append('bot: ' + ', '.join(sorted({b[6].split(' ')[0] for b in bots})))
    own_only = None
    if lists:
        own_only = True
        for k, client in enumerate(clients, 1):
            row = next((o for o in client['ops'] if o[1] == 'mis_list' and o[0] == lists[0]), None)
            listed = bool(row and name in row[3].split())
            if (k == t.slot) != listed:
                own_only = False
                notes.append('client %d %s it in its list' % (k, 'has' if listed else 'lacks'))
    errors = sum(1 for e in own['errors'] if t.ask - 10 <= e <= t.until)
    return {'level': level, 'notes': notes, 'errors': errors, 'own_only': own_only, 'name': name}


def _positive(value):
    try:
        return float(value) > 0
    except ValueError:
        return False


def verdicts(results, players, solo=False):
    """{(mission, slot): 'pass' | 'FAIL: why' | 'reference: why'} — player 1 is the reference."""
    out = {}
    for (mission, slot), r in results.items():
        ref = results.get((mission, 1))
        if solo:                         # single player: the bot's own score (what it cannot finish yet is open, not a fault)
            out[(mission, slot)] = 'pass' if r['level'] == 'completed' else 'open: reached %s' % r['level']
            continue
        if slot == 1:
            out[(mission, slot)] = 'reference' if r['level'] not in ('none',) else 'reference: nothing happened'
            if r['own_only'] is False:
                out[(mission, slot)] = 'FAIL: not in its own list only'
            continue
        why = []
        if ref and LEVELS.index(r['level']) < LEVELS.index(ref['level']):
            why.append('reached %s, player 1 %s' % (r['level'], ref['level']))
        if ref and r['errors'] > ref['errors']:
            why.append('%d script errors, player 1 %d' % (r['errors'], ref['errors']))
        if r['own_only'] is False:
            why.append('not in its own list only')
        if r.get('offers_own') is False:
            why.append("its offer listed to other players (#57)")
        out[(mission, slot)] = 'FAIL: ' + '; '.join(why) if why else 'pass'
    return out


def table(tests, results, verdict, players, out=print):
    missions = list(dict.fromkeys(t.mission for t in tests))
    slots = sorted({t.slot for t in tests})
    width = max(len(m) for m in missions) + 2
    out('%-*s %s verdict' % (width, 'mission', ''.join('%-12s' % ('player %d' % k) for k in slots)))
    for m in missions:
        cells = [results[(m, k)]['level'] for k in slots]
        v = [verdict[(m, k)] for k in slots if k != 1] or [verdict[(m, 1)]]
        out('%-*s %s %s' % (width, m, ''.join('%-12s' % c for c in cells), '; '.join(v)))
        for k in slots:
            r = results[(m, k)]
            if r['notes'] or r['errors']:
                out('%-*s   player %d: %s%s' % (width, '', k, '; '.join(r['notes']), ', %d script errors' % r['errors'] if r['errors'] else ''))


# ---------------------------------------------------------------- the ledger

def load(path=LEDGER):
    """The ledger, its rows under the catalogue's current ids (carry); saving it keeps them there."""
    try:
        ledger = json.loads(Path(path).read_text(encoding='utf-8'))
    except (OSError, ValueError):
        return {'missions': {}, 'starts': {}}
    return carry(ledger)


def carry(ledger):
    """The ledger with its rows carried by mission_catalog.RENAMED: a renamed id's columns go to its first new id
    (carried_id), merged with any that id has (the runs of both in time order, each carried run naming its old id under
    'was', the better best); an id renamed to none goes from 'missions' to 'excluded' (no mission: no count holds it,
    report names it). A new dict: the ledger given is not changed."""
    missions = {}
    renamed = []
    for mission, columns in ledger.get('missions', {}).items():
        if carried_id(mission) == mission:
            missions[mission] = copied_columns(columns)
        else:
            renamed.append((mission, columns))
    excluded = {mission: copied_columns(columns) for mission, columns in ledger.get('excluded', {}).items()}
    for mission, columns in renamed:
        new_id = carried_id(mission)
        if new_id is None:
            excluded[mission] = merged_columns(excluded.get(mission, {}), columns, None, LEVELS)
        else:
            missions[new_id] = merged_columns(missions.get(new_id, {}), columns, mission, levels_of(new_id))
    out = dict(ledger)
    out['missions'] = missions
    if excluded:
        out['excluded'] = excluded
    return out


def copied_columns(columns):
    """A copy of one mission's ledger columns ('sp', '1', '2': {best, runs}), their run lists copied."""
    out = {}
    for column, row in columns.items():
        copied = dict(row)
        if 'runs' in row:
            copied['runs'] = list(row['runs'])
        out[column] = copied
    return out


def merged_columns(kept, added, was, levels):
    """One mission's ledger columns `kept` with another id's `added` merged in: per column the runs of both in time order
    (each added run naming the id it came from under 'was', when `was` is given) and the better best by `levels`."""
    out = copied_columns(kept)
    for column, row in added.items():
        target = out.setdefault(column, {'best': 'none', 'runs': []})
        runs = target.setdefault('runs', [])
        for run in row.get('runs', []):
            moved = dict(run)
            if was:
                moved.setdefault('was', was)
            runs.append(moved)
        runs.sort(key=lambda run: run.get('when', ''))
        target['best'] = better_level(target.get('best', 'none'), row.get('best', 'none'), levels)
    return out


def better_level(first, second, levels):
    """The higher of two ledger levels in the order `levels` (a level not in it counts as none)."""
    first_rank = levels.index(first) if first in levels else 0
    second_rank = levels.index(second) if second in levels else 0
    return second if second_rank > first_rank else first


def levels_of(mission):
    """The order of a mission's ledger levels: a chain's (mission_chains.LEVELS: begun before taken) for the plots,
    guilds, emergent sources and tutorials, else a generic mission's and a start's (LEVELS)."""
    if mission.split(':', 1)[0] in CHAIN_FAMILIES:
        import mission_chains
        return mission_chains.LEVELS
    return LEVELS


DESYNC_ROW = re.compile(r'NATIVE_GATE (DESYNC|RESYNC) tick=(\d+)')


def split_state(run_dir):
    """(the DESYNC lines of a split that never healed, [(first tick, tick equal again)] of mismatches that did) from the
    run's desyncs.log. Live 23 Nov (run 181035): the clients were one tick apart at 40107 in the runtime IDs only (NPC
    path cues a tick early on one client) and equal again at 40108; that voided every result of the session."""
    lines = mission_matrix.read_lines(Path(run_dir) / 'desyncs.log') if run_dir else []
    open_line, open_tick, healed = None, None, []
    for line in lines:
        m = DESYNC_ROW.search(line)
        if not m:
            continue
        if m.group(1) == 'DESYNC' and open_line is None:
            open_line, open_tick = line, int(m.group(2))
        elif m.group(1) == 'RESYNC' and open_line is not None:
            healed.append((open_tick, int(m.group(2))))
            open_line, open_tick = None, None
    return ([open_line] if open_line else []), healed


def key(slot, solo):
    """The ledger's column: 'sp' for single player (player 1 alone), else the player's number."""
    return 'sp' if solo else str(slot)


def record(ledger, world, run, results, verdict, split, solo=False, levels=LEVELS):
    """Adds a run row per (mission, slot) and raises its best level. `levels` is the order of the results' levels: a
    chains run passes mission_chains.LEVELS (a chain begins before it is taken). A result's 'end' (how a chain ended:
    completed, failed, aborted, ended) goes into its run row."""
    stamp = datetime.datetime.now().strftime('%Y-%m-%d %H:%M')
    for (mission, slot), r in results.items():
        row = ledger['missions'].setdefault(mission, {}).setdefault(key(slot, solo), {'best': 'none', 'runs': []})
        v = verdict[(mission, slot)] if not split else 'FAIL: the clients split'
        run_row = {'when': stamp, 'world': world, 'run': run, 'level': r['level'], 'verdict': v,
                   'errors': r['errors'], 'notes': r['notes']}
        if 'end' in r:
            run_row['end'] = r['end']
        row['runs'].append(run_row)
        best = row['best'] if row['best'] in levels else 'none'
        if levels.index(r['level']) > levels.index(best) and not v.startswith('FAIL'):
            row['best'] = r['level']
    return ledger


def save(ledger, path=LEDGER):
    path = Path(path)
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(json.dumps(ledger, indent=1), encoding='utf-8')


def report(ledger, catalog, out=print, how=False, excluded=None):
    """Every catalogue mission with the best level per player and its last verdict (with `how`, under each one how it
    ends: the catalogue's how_it_ends, tools/dev/mission_chains.py); the starts; the totals. The ledger is read under
    the catalogue's current ids (carry): a renamed id's rows are its new id's, and an id renamed to none is counted
    nowhere and named as excluded. With the catalogue's EXCLUDED rows (`excluded`), their count per kind and where to
    read why each one is left out."""
    ledger = carry(ledger)
    counts = {}
    for e in catalog:
        if e['family'] == 'start':
            continue
        rows = ledger['missions'].get(e['id'], {})
        cells = []
        for k in ('sp', '1', '2'):
            r = rows.get(k)
            cells.append('%-10s' % (r['best'] if r else '-') + (' (%s)' % r['runs'][-1]['verdict'][:40] if r and r['runs'] and r['runs'][-1]['verdict'].startswith('FAIL') else ''))
        done = all(rows.get(k, {}).get('best') == 'completed' for k in ('1', '2'))
        counts[e['family']] = counts.get(e['family'], [0, 0, 0])
        counts[e['family']][0] += 1
        counts[e['family']][1] += 1 if rows else 0
        counts[e['family']][2] += 1 if done else 0
        out('%-62s %-10s sp %-22s p1 %-22s p2 %s' % (e['id'], e['scope'], cells[0], cells[1], cells[2]))
        if how:
            out('    ends: %s' % e.get('how_it_ends', '-'))
    out('')
    for e in [e for e in catalog if e['family'] == 'start']:
        row = ledger['starts'].get(e['part'], {})
        out('%-34s as player 1: %-4s %-14s as player 2: %-10s %s' % (e['part'], e['as_player1'], row.get('1', {}).get('state', 'not run'),
                                                                     e['as_player2'], row.get('2', {}).get('state', 'not run')))
        if how:
            out('    ends: %s' % e.get('how_it_ends', '-'))
    out('')
    for family, (n, tried, done) in counts.items():
        out('%-9s %3d missions, %3d played at least once, %3d completed by both players in multiplayer' % (family, n, tried, done))
    sp = sum(1 for e in catalog if ledger['missions'].get(e['id'], {}).get('sp', {}).get('best') == 'completed')
    out('single player: the bot completed %d of %d missions' % (sp, sum(1 for e in catalog if e['family'] != 'start')))
    dropped = ledger.get('excluded', {})
    if dropped:
        out('excluded (mission_catalog.RENAMED to none), counted nowhere, their rows kept under the ledger\'s "excluded":')
        for mission, columns in sorted(dropped.items()):
            out('  ' + dropped_text(mission, columns, excluded))
    if excluded is not None:
        mission_catalog.show_excluded(excluded, listed=False, out=out)
        out('  why each one is left out: python tools/dev/mission_catalog.py --json FILE (its "excluded" rows)')


def dropped_text(mission, columns, excluded):
    """One ledger id renamed to none: its runs and the catalogue's EXCLUDED row that answers for it (the row of the id
    itself, or the one that names it under 'was': gm:GM_AchieveCoverage for gm:GM_AchieveCoverage:1)."""
    runs = sum(len(row.get('runs', [])) for row in columns.values())
    text = '%s: %d run%s' % (mission, runs, '' if runs == 1 else 's')
    answer = None
    for row in excluded or ():
        if row['id'] == mission or mission in row.get('was', []):
            answer = row
            break
    if answer:
        text += '; EXCLUDED as %s: %s' % (answer['id'], answer['why'][:160])
    return text


# ---------------------------------------------------------------- the starts
# Each start, by each player: a session where that player has that start (player 1: the session's base start; player 2:
# a discover base and that start as slot 2's own, with its story when it has one), captured by `x4ls new-session`, then
# played: the cheats, the player's own look (ship, sector, account, missions) after 10 s, the bot on the start's own
# chain for --drive seconds, the look again. A start passes for a player when that player sits in its own ship, the
# start's (when the start has one), its chain has begun (when it has one), and the clients stayed in step without an
# error row. The look (op own_look) is the player's own only inside its client's presentation scope: there X4's player
# is that client's slot; in the probe's canonical frame it is slot 1's on every client (live, 23 Nov: every start as
# player 2 was judged by player 1's ship and sector). A player 2..N's look from outside the scope is no look at it.
SWEEP = ROOT / '.local/mission-sweep'
# The look's row: ship, sector, money and the listed missions, then fields at its end in any order: sectormacro, types
# (each listed mission's main type, in list order), own (1: the ship is the client's own slot ship) and scope (the op
# runner's: 1 read inside the client's presentation scope). The rows before 24 Nov have no types, own or scope.
LOOK_HEAD = re.compile(r'ship=(\S+) sector=(\S+) money=(\S+) missions=(\d+)(.*)$')
LOOK_TAIL = re.compile(r' (sectormacro|types|own|scope)=(\S*)$')
# Main types of a listed mission that is never a start's chain: X4's upkeep for the player faction's ships and stations
# (Acquire_Captain for a ship without a captain, nobody's: every client lists it) and a course the player plotted.
NOT_CHAIN_TYPES = ('upkeep', 'guidance')
DISCOVER = 'x4ep1_gamestart_discover'


def start_cases(rows, only=None, players=(1, 2)):
    """[(row, slot, form or None, why not)]; form = new-session arguments for that start played by that slot."""
    out = []
    for r in rows:
        if r['tutorial'] or (only and r['id'] not in only):
            continue
        for k in players:
            if k == 1:
                form = {'base': r['id'], 'start': None, 'story': False, 'world': False} if r['as_player1'] == 'yes' else None
                why = r['why_not_1']
            else:
                form = None if r['as_player2'] == 'no' else {
                    'base': DISCOVER if r['id'] != DISCOVER else 'x4ep1_gamestart_fight', 'start': r['id'],
                    'story': r['as_player2'] == 'ship+story', 'world': r['as_player2'] in ('ship+story', 'ship-only')}
                why = r['why_not_2']
            out.append((r, k, form, why))
    return out


def capture_command(form, out, gate_dll, minutes=40, timeout=900, lanes=None, display=None):
    command = [sys.executable, str(ROOT / 'tools/x4ls.py'), 'new-session', '--base-start', form['base'], '--players', '2',
               '--mode', 'coop', '--gate-dll', str(gate_dll), '--out', str(out), '--minutes', str(minutes), '--timeout', str(timeout),
               '--no-focus']
    if lanes:      # the capture client's game view in this run's own lanes (others' runs on this PC use their own)
        command += ['--lanes', str(lanes)]
    if display is not None:
        command += ['--display', str(display)]
    if form['start']:
        command += ['--start', '2=' + form['start']]
    if form['world']:
        command += ['--omit', '2=world']
    if form['story']:
        command += ['--story', '2']
    return command


def start_plan(slot, drive):
    out = [[] for _ in range(2)]
    for plan in out:
        plan += [(GOD_TICK, 'god', 1), (GOD_TICK + 1, 'god', 2), (WALLET_TICK, 'wallet', WALLET), (300, 'own_look'), (360 + drive + 30, 'own_look')]
    out[slot - 1].append((330, 'bot', drive))
    return mission_matrix.lua([sorted(p, key=lambda e: e[0]) for p in out]), 360 + drive + 60


# What a start's own chain gives in its first minutes, from its checked playbook (.local/mission-sweep/playbooks/start_*,
# 23 Nov): 'mission' (a plot mission the player has), 'offer' (an offer the player must take; the plan takes none yet, so
# it is open, not failed), 'none' (no mission and no offer by design: judged by the world it gives, ship and sector). A
# start not listed: 'mission' when it has a chain (row['story']). Live 23 Nov: scientist and tutorial were failed for
# 'no mission' that their chains never give.
START_EXPECTS = {
    'x4ep1_gamestart_terran1': 'mission', 'x4ep1_gamestart_terran2': 'mission', 'x4ep1_gamestart_pirate1': 'mission',
    'x4ep1_gamestart_boron1': 'mission', 'x4ep1_gamestart_boron2': 'mission', 'x4ep1_gamestart_dlc_mini_02': 'mission',
    'x4ep1_gamestart_split1': 'mission', 'x4ep1_gamestart_pirate2': 'mission',
    'x4ep1_gamestart_intro': 'offer',
    'x4ep1_gamestart_scientist': 'none', 'x4ep1_gamestart_tutorial': 'none', 'x4ep1_gamestart_discover': 'none',
    'x4ep1_gamestart_fight': 'none', 'x4ep1_gamestart_split2': 'none', 'custom_budgeted': 'none', 'custom_creative': 'none',
    # GS_Hyperion: ship and map setup, no mission/objective/logbook/reward; GS_Boso: cue states only; GS_Trade: no mission
    # (the upkeep mission that follows is emergent:upkeep's, not the start's)
    'x4ep1_gamestart_hyperion': 'none', 'x4ep1_gamestart_boso': 'none', 'x4ep1_gamestart_trade': 'none',
}


def parse_look(result):
    """One own_look result as a dict, or None for another text: ship (macro), sector (name), money, missions (the count),
    names (the listed missions' names), types (their main types; [] when the row has none), and sectormacro, own and
    scope (their text, None when the row has no such field)."""
    fields = {}
    text = result.rstrip()
    tail = LOOK_TAIL.search(text)
    while tail and tail.group(1) not in fields:
        fields[tail.group(1)] = tail.group(2)
        text = text[:tail.start()]
        tail = LOOK_TAIL.search(text)
    head = LOOK_HEAD.match(text)
    if not head:
        return None
    types = fields.get('types')
    return {'ship': head.group(1), 'sector': head.group(2), 'money': head.group(3), 'missions': int(head.group(4)),
            'names': [name for name in head.group(5).split(' ') if name],
            'types': types.split(',') if types and types != '-' else [],
            'sectormacro': fields.get('sectormacro'), 'own': fields.get('own'), 'scope': fields.get('scope')}


def own_looks(client):
    """[(tick, look)] of the client's own_look rows that ran and parse."""
    looks = []
    for tick, op, ok, result in client['ops']:
        if op != 'own_look' or ok != 'true':
            continue
        look = parse_look(result)
        if look:
            looks.append((tick, look))
    return looks


def chain_missions(look):
    """(chain, other) of a look: the listed missions that can be its start's chain, and the others with their main
    types (NOT_CHAIN_TYPES). A row without types counts every mission (the rows before 24 Nov)."""
    names = look['names']
    kinds = look['types']
    if not kinds:
        return list(names), []
    if len(kinds) != len(names):   # names and types that do not pair up: the types alone say what counts
        return [kind for kind in kinds if kind not in NOT_CHAIN_TYPES], []
    chain = [name for name, kind in zip(names, kinds) if kind not in NOT_CHAIN_TYPES]
    other = ['%s (%s)' % (name, kind) for name, kind in zip(names, kinds) if kind in NOT_CHAIN_TYPES]
    return chain, other


def seat_notes(row, slot, look, notes):
    """Whether the player sits where its start puts it: in a ship, its own slot ship, the start's ship macro, in the
    start's sector (a start without a chain is judged by what it gives; a player 2 start's ship is put in its start's
    sector too). What differs, and a sector that agrees, go into notes."""
    ok = True
    if look['ship'] == 'none':
        ok = False
        notes.append('sits in no ship' + (', the start gives %s' % row['ship'] if row['ship'] else ''))
    else:
        if look['own'] == '0':
            ok = False
            notes.append('sits in a ship that is not its own (not slot %d\'s ship)' % slot)
        if row['ship'] and look['ship'] != row['ship']:
            ok = False
            notes.append('sits in %s, the start gives %s' % (look['ship'], row['ship']))
    sector = look['sectormacro']
    if row.get('sector') and sector and sector != 'none' and sector != row['sector']:
        ok = False
        notes.append('is in sector %s, the start gives %s' % (sector, row['sector']))
    elif row.get('sector') and sector == row['sector']:
        notes.append('sector %s as the start gives' % sector)
    return ok


def judge_start(row, slot, client, drive):
    """(state, level, notes) of one start played by one slot, from that client's rows."""
    looks = own_looks(client)
    notes = []
    level = 'none'
    if not looks:
        return 'FAIL: no look at the player (the session did not run its plan)', level, notes
    first = looks[0][1]
    level = 'generated'                   # the session ran with that start: the lowest level a start reaches
    if slot >= 2 and first['scope'] != '1':
        # Outside client k's presentation scope X4's player is player 1: such a look says nothing about player k.
        notes.append("the look shows player 1, not player %d: it ran outside client %d's presentation scope (scope=%s)"
                     % (slot, slot, first['scope'] or 'none'))
        return 'FAIL: ' + notes[0], level, notes
    ok = seat_notes(row, slot, first, notes)
    expects = START_EXPECTS.get(row.get('id'), 'mission' if row['story'] else 'none')
    is_open = False
    chain, other = chain_missions(first)
    if other:
        notes.append('not its chain: ' + ', '.join(other)[:80])
    if chain:
        level = 'started'
        notes.append('chain: ' + ' '.join(chain)[:80])
    elif expects == 'mission':
        ok = False
        notes.append('the start has its own chain (%s) and the player has no mission' % row['story'])
    elif expects == 'offer':
        is_open = True
        notes.append('the start makes an offer (%s); the plan takes none yet' % (row['story'] or 'its chain'))
    else:
        notes.append('no mission, as the start gives none')
    bots = [b for b in client['bot'] if b[0] >= 330]
    if level == 'started' and any(b[7] for b in bots):
        level = 'objective'
    if level == 'objective' and len({(b[3], b[7]) for b in bots}) > 1:
        level = 'progress'
        notes.append('the chain moved on while the bot played it')
    if bots:
        notes.append('bot: ' + ', '.join(sorted({b[6].split(' ')[0] for b in bots})))
    if len(looks) < 2:
        ok = False
        notes.append('the session ended before the plan did')
    if not ok:
        return 'FAIL: ' + '; '.join(notes), level, notes
    return ('open: ' + '; '.join(notes) if is_open else 'pass'), level, notes


def record_start(ledger, start, slot, entry):
    ledger.setdefault('starts', {}).setdefault(start, {})[str(slot)] = entry
    if entry.get('level'):
        row = ledger['missions'].setdefault('start:' + start, {}).setdefault(str(slot), {'best': 'none', 'runs': []})
        row['runs'].append({'when': entry['when'], 'world': start, 'run': entry.get('run', '-'), 'level': entry['level'],
                            'verdict': entry['state'], 'errors': 0, 'notes': entry.get('notes', [])})
        if LEVELS.index(entry['level']) > LEVELS.index(row['best']) and not entry['state'].startswith('FAIL'):
            row['best'] = entry['level']


def starts(args):
    root = mission_catalog.gamedata(args.gamedata)
    rows = mission_catalog.starts(root)
    only = [s for s in (args.only or '').split(',') if s]
    cases = start_cases(rows, only, tuple(int(k) for k in args.as_players.split(',')))
    code = 0
    for row, slot, form, why in cases:
        stamp = datetime.datetime.now().strftime('%Y-%m-%d %H:%M')
        ledger = load(args.ledger)
        if not form:
            record_start(ledger, row['id'], slot, {'state': 'blocked: ' + why, 'when': stamp})
            save(ledger, args.ledger)
            print('%s as player %d: blocked (%s)' % (row['id'], slot, why))
            continue
        done_before = ledger.get('starts', {}).get(row['id'], {}).get(str(slot), {}).get('state', '')
        if args.skip_done and done_before == 'pass':
            continue
        out = SWEEP / 'sessions' / ('%s-p%d' % (row['id'], slot))
        if not (out / 'session.json').exists() or args.recapture:
            if out.exists():
                import shutil
                shutil.rmtree(out)
            print('%s as player %d: capturing (%s)' % (row['id'], slot, ' '.join(capture_command(form, out, args.gate_dll, lanes=args.lanes, display=args.display)[3:])))
            env = dict(__import__('os').environ)
            if args.first_profile is not None:
                env['X4LS_FIRST_PROFILE'] = str(args.first_profile)
            if args.beside:      # other sessions' X4 run on this PC: the capture client starts beside them
                env['X4LS_BESIDE'] = '1'
            made = __import__('subprocess').run(capture_command(form, out, args.gate_dll, lanes=args.lanes, display=args.display), cwd=ROOT, env=env, capture_output=True, text=True)
            (SWEEP / 'sessions').mkdir(parents=True, exist_ok=True)
            (SWEEP / 'sessions' / ('%s-p%d.capture.log' % (row['id'], slot))).write_text(made.stdout + made.stderr, encoding='utf-8')
            if made.returncode or not (out / 'session.json').exists():
                tail = (made.stdout + made.stderr).strip().splitlines()[-1:] or ['no output']
                record_start(ledger, row['id'], slot, {'state': 'FAIL: the capture did not work: ' + tail[0][:200], 'when': stamp})
                save(ledger, args.ledger)
                print('%s as player %d: the capture did not work: %s' % (row['id'], slot, tail[0][:200]))
                code = max(code, 1)
                continue
        args.snapshot, args.session = out / 'session-save.xml.gz', out / 'session.json'
        drive = args.drive * 30
        plan, end = start_plan(slot, drive)
        verdict = {}

        def done(logs):
            return all(p.exists() and b'op=own_look ' in p.read_bytes()[-2000000:] and
                       len(re.findall(rb'op=own_look ok=', p.read_bytes())) >= 2 for p in logs)

        def finish(logs, run_dir, row=row, slot=slot):
            client = read_client(logs[slot - 1])
            state, level, notes = judge_start(row, slot, client, drive)
            desyncs = split_state(run_dir)[0]     # a split that never healed (a healed one is a note)
            errors = mission_matrix.read_lines(Path(run_dir) / 'errors.log') if run_dir else []
            if desyncs:
                state = 'FAIL: the clients split: ' + desyncs[0].strip()[:120]
            elif errors:
                state = 'FAIL: %d error rows, first: %s' % (len(errors), errors[0].strip()[:120])
            verdict.update(state=state, level=level, notes=notes, run=Path(run_dir).name if run_dir else '-')
            print('%s as player %d: %s (%s)' % (row['id'], slot, state, level))
            for n in notes:
                print('   ' + n)
            return 0 if state == 'pass' else 1

        print('%s as player %d: playing the start' % (row['id'], slot))
        outcome = mission_matrix.session(args, plan, end, done, finish, 'the start, %d s of its chain' % args.drive)
        ledger = load(args.ledger)
        record_start(ledger, row['id'], slot, {'state': verdict.get('state', 'FAIL: the session did not work'), 'level': verdict.get('level', 'none'),
                                               'notes': verdict.get('notes', []), 'run': verdict.get('run', '-'), 'when': stamp,
                                               'session': str(out.relative_to(ROOT))})
        save(ledger, args.ledger)
        if outcome == 2:
            code = max(code, 1)
            continue
        code = max(code, outcome)
        if args.with_generic and verdict.get('state') == 'pass':
            args.world = row['id']
            code = max(code, run(args))
    return code


# ---------------------------------------------------------------- the chains
# The plots, guild chains, emergent missions and tutorials (tools/dev/mission_chains.py): one session per player under
# test carries a watch MD made from this PC's game data (every change of each entry's watched cues is a row MT_CHAIN);
# that player takes every new offer of the entries' offer types (op chain_take, the offer menus' accept), the bot plays
# its newest mission, and the rows say how far each entry got. Nothing is jumped forward.
CHAIN_FAMILIES = ('plot', 'guild', 'emergent', 'tutorial')


def chain_entries(catalog, families, only=None, tests=('chain', 'watch')):
    return [e for e in catalog if e['family'] in families and e.get('test') in tests and (not only or e['id'] in only)]


def chain_kinds(entries):
    """The offer types the player under test takes: those of the entries that begin with an offer."""
    import mission_chains
    kinds = sorted({e['kind'] for e in entries if e.get('test') == 'chain' and e.get('kind')})
    return kinds or list(mission_chains.TAKE_KINDS)


def chain_table(entries, results, verdict, slot, out=print):
    width = max(len(e['id']) for e in entries) + 2
    out('%-*s %-10s %-11s %s' % (width, 'entry', 'scope', 'player %d' % slot, 'verdict'))
    for e in entries:
        r = results[e['id']]
        out('%-*s %-10s %-11s %s' % (width, e['id'], e['scope'], r['level'], verdict[e['id']]))
        for note in r['notes']:
            out('%-*s   %s' % (width, '', note[:200]))


def chains(args):
    import mission_chains
    catalog = mission_catalog.missions(mission_catalog.gamedata(args.gamedata))
    only = [m for m in (args.missions or '').split(',') if m]
    families = (args.family or ','.join(CHAIN_FAMILIES)).split(',')
    entries = chain_entries(catalog, families, only)
    if not entries:
        print('no plot, guild, emergent or tutorial entry to watch')
        return 0
    kinds = chain_kinds(entries)
    watch = mission_chains.watch_md(entries)
    drive = args.drive * 30
    code = 0
    for slot in [int(k) for k in args.as_players.split(',') if k.strip()]:
        if slot > args.players:
            continue
        plans, end = mission_chains.plan(args.players, slot, drive, kinds)
        plan_text = mission_matrix.lua(plans)
        last_look = end - 30

        def done(logs):
            # every client looked at its player at the end (a byte search: the logs are long)
            return all(p.exists() and (b'tick=%d op=own_look ' % last_look) in p.read_bytes() for p in logs)

        def finish(logs, run_dir, slot=slot):
            order = [logs[slot - 1]] + [p for k, p in enumerate(logs, 1) if k != slot]
            rows = [mission_chains.read_rows(p) for p in order]
            takes = [o[3] for o in read_client(logs[slot - 1])['ops'] if o[1] == 'chain_take' and o[3] != 'none']
            results = mission_chains.judge(entries, rows, takes)
            verdict = mission_chains.verdicts(entries, results)
            chain_table(entries, results, verdict, slot)
            for take in takes:
                print('player %d took: %s' % (slot, take[:200]))
            desyncs = split_state(run_dir)[0]     # a split that never healed (a healed one is a note)
            errors = mission_matrix.read_lines(Path(run_dir) / 'errors.log') if run_dir else []
            if desyncs:
                print('FAIL: the clients split: ' + desyncs[0].strip()[:160])
                mission_matrix.print_lines(mission_matrix.split_note(logs, desyncs[0]))
            if errors:
                print('FAIL: %d error rows, first: %s' % (len(errors), errors[0].strip()[:200]))
            if not rows[0]:
                print('FAIL: no MT_CHAIN row: the watch MD did not run (look for its MD errors in the client log)')
            shaped = {(e['id'], slot): {'level': results[e['id']]['level'], 'end': results[e['id']]['end'],
                                        'notes': results[e['id']]['notes'], 'errors': 0, 'own_only': None, 'name': None}
                      for e in entries}
            shaped_verdict = {(e['id'], slot): verdict[e['id']] if slot > 1 or verdict[e['id']] != 'pass' else 'reference'
                              for e in entries}
            ledger = record(load(args.ledger), args.world, Path(run_dir).name if run_dir else '-', shaped, shaped_verdict,
                            bool(desyncs or errors), levels=mission_chains.LEVELS)
            save(ledger, args.ledger)
            failures = sum(1 for v in verdict.values() if v.startswith('FAIL'))
            return failures + len(desyncs) + len(errors) + (0 if rows[0] else 1)

        print('player %d: %d entries watched, offers taken: %s' % (slot, len(entries), ' '.join(kinds)))
        outcome = mission_matrix.session(args, plan_text, end, done, finish, '%d chains, %d s' % (len(entries), args.drive),
                                         extra_files={'md/' + mission_chains.WATCH_MD: watch})
        if outcome == 2:
            return 2
        code = max(code, outcome)
    return code


# ---------------------------------------------------------------- a run

def pick(args, catalog):
    """The missions to play: --missions, or every forced one of --family (generic by default; npc: the NPC location
    missions, with_npc). Only generic (gm:) and NPC location (gmnpc:) missions are played here."""
    if args.missions:
        wanted = [m for m in args.missions.split(',') if m]
    else:
        families = (args.family or 'generic').split(',')
        wanted = [e['id'] for e in catalog if e['family'] in families and e['test'] in ('force', 'npc_force')]
        if 'npc' in families:
            wanted += [e['id'] for e in catalog if is_npc(e['id']) and e['id'] not in wanted]
    known = {e['id'] for e in catalog}
    unknown = [m for m in wanted if m not in known or not m.startswith(('gm:', 'gmnpc:'))]
    if unknown:
        raise SystemExit('not a generic or NPC location mission of the catalogue: ' + ', '.join(unknown))
    if args.skip_done:
        ledger = load(args.ledger)
        wanted = [m for m in wanted if not all(ledger['missions'].get(m, {}).get(key(k, args.solo), {}).get('best') == 'completed'
                                               for k in ([1] if args.solo else range(1, args.players + 1)))]
    return wanted


def run(args):
    root = mission_catalog.gamedata(args.gamedata)
    catalog = with_npc(mission_catalog.missions(root), root)
    wanted = pick(args, catalog)
    if not wanted:
        print('nothing left to play')
        return 0
    drive = drive_windows() if args.drive == 0 else args.drive * 30
    batches = [wanted[i:i + args.batch] for i in range(0, len(wanted), args.batch)]
    code = 0
    for n, batch in enumerate(batches, 1):
        plan, end, tests = script(batch, args.players, drive, args.solo)
        wanted_rows = {(t.mission, t.slot) for t in tests}
        print('session %d of %d: %s' % (n, len(batches), ', '.join(batch)))

        def done(logs, tests=tests):    # every player under test logged all its aborts (a byte count: the logs are long)
            want = {}
            for t in tests:
                want[t.slot] = want.get(t.slot, 0) + 1
            return all(logs[k - 1].exists() and logs[k - 1].read_bytes().count(b' op=mis_abort_new ') >= n for k, n in want.items())

        def finish(logs, run_dir, tests=tests):
            clients = [read_client(p) for p in logs]
            results = judge(tests, clients)
            verdict = verdicts(results, args.players, args.solo)
            desyncs, transients = split_state(run_dir)
            errors = mission_matrix.read_lines(Path(run_dir) / 'errors.log') if run_dir else []
            for first, back in transients:      # apart and together again: the results stand, each carries the note
                for r in results.values():
                    r['notes'].append('transient mismatch %d..%d' % (first, back))
            table(tests, results, verdict, args.players)
            for first, back in transients:
                print('note: the clients differed at %d and were equal again at %d' % (first, back))
                mission_matrix.print_lines(mission_matrix.split_note(logs, 'DESYNC tick=%d' % first))
            if desyncs:
                print('FAIL: the clients split: ' + desyncs[0].strip()[:160])
                mission_matrix.print_lines(mission_matrix.split_note(logs, desyncs[0]))
            if errors:
                print('FAIL: %d error rows, first: %s' % (len(errors), errors[0].strip()[:200]))
            ledger = record(load(args.ledger), args.world, Path(run_dir).name if run_dir else '-', results, verdict, bool(desyncs or errors), args.solo)
            save(ledger, args.ledger)
            return sum(1 for v in verdict.values() if v.startswith('FAIL')) + len(desyncs) + len(errors)

        assert len(wanted_rows) == len(tests)
        outcome = mission_matrix.session(args, plan, end, done, finish, '%d missions x %d players' % (len(batch), args.players))
        if outcome == 2:
            return 2
        code = max(code, outcome)
    return code


# ---------------------------------------------------------------- offers per player (#57)
OFFERS_LOOKS = (300, 1200, 2400, 3600)    # plan ticks of every client's look at its offer list
OFFERS_GEN = 600                          # plan tick of slot 1's generation; slot k's GAP ticks apart after it


def offers_plans(players):
    """Every client looks at its offer list (offers_shown) before and after X4's own selection made offers for each player
    (offers_gen, canonical: slot 1 as X4's manager does, outside every scope; slot k in its scope, as the session's slot
    offers)."""
    out = [[] for _ in range(players)]
    for plan in out:
        plan.append((WALLET_TICK, 'wallet', WALLET))
        for k in range(1, players + 1):
            plan.append((OFFERS_GEN + (k - 1) * GAP, 'offers_gen', k))
        plan += [(t, 'offers_shown') for t in OFFERS_LOOKS]
    return [sorted(p, key=lambda e: e[0]) for p in out]


def offers_judge(clients):
    """(lines, failures): per client and look, whose offers it lists; a client listing another slot's offer fails, and so
    does a slot that has none of its own in its list after its generation (the generator made nothing around it)."""
    lines, failures = [], []
    last_gen = OFFERS_GEN + (len(clients) - 1) * GAP
    for k, client in enumerate(clients, 1):
        for tick in OFFERS_LOOKS:
            shown = shown_owners(client, tick)
            lines.append('client %d tick %d: %s' % (k, tick, 'no row' if shown is None else
                                                    ', '.join('%s %d' % ('nobody' if s == 0 else 'slot %d' % s, n) for s, n in sorted(shown.items())) or 'none'))
            if shown is None:
                failures.append('client %d: no offers_shown row at %d' % (k, tick))
                continue
            others = [s for s in shown if s not in (0, k)]
            if others:
                failures.append('client %d at %d lists offers of slot %s' % (k, tick, ','.join(map(str, others))))
            if tick > last_gen and not shown.get(k):
                failures.append('client %d at %d lists no offer of its own player' % (k, tick))
    return lines, failures


def offers(args):
    plan = mission_matrix.lua(offers_plans(args.players))
    end = max(OFFERS_LOOKS) + 60

    def done(logs):
        return all(p.exists() and p.read_bytes().count(b' op=offers_shown ') >= len(OFFERS_LOOKS) for p in logs)

    def finish(logs, run_dir):
        clients = [read_client(p) for p in logs]
        lines, failures = offers_judge(clients)
        for line in lines:
            print(line)
        desyncs, _ = split_state(run_dir)
        failures += ['the clients split: ' + d.strip()[:160] for d in desyncs[:1]]
        for f in failures:
            print('FAIL: ' + f)
        print('PASS' if not failures else '%d failures' % len(failures))
        return len(failures)
    return mission_matrix.session(args, plan, end, done, finish, 'offers per player, %d players' % args.players)


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    commands = parser.add_subparsers(dest='command', required=True)
    for name in ('plan', 'run', 'report', 'parse', 'starts', 'chains', 'offers'):
        sub = commands.add_parser(name)
        sub.add_argument('--ledger', type=Path, default=LEDGER)
        sub.add_argument('--gamedata', type=Path)
        sub.add_argument('--players', type=int, default=2)
        if name in ('plan', 'run', 'parse', 'starts', 'chains'):
            sub.add_argument('--missions', help='catalogue ids, comma separated (default: every generic mission)')
            sub.add_argument('--family', help='default generic; npc: the NPC location missions (gmnpc ids)')
            sub.add_argument('--drive', type=int, default=120, help='seconds the bot plays each mission (default 120; 0: '
                             "each mission's own window from its playbook, drive_windows)")
            sub.add_argument('--skip-done', action='store_true', help='leave out what both players completed already')
            sub.add_argument('--solo', action='store_true', help='single player: player 1 alone plays, the other client only watches')
        if name == 'chains':
            sub.add_argument('--as-players', default='1', help='the players under test, one session each (default 1)')
        if name == 'starts':
            sub.add_argument('--only', help='these starts (gamestart ids, comma separated; default: every start)')
            sub.add_argument('--as-players', default='1,2', help='play each start as these players (default 1,2)')
            sub.add_argument('--recapture', action='store_true', help='capture the session again even if there is one')
            sub.add_argument('--with-generic', action='store_true', help='after a start passes, play the generic missions in its world')
        if name in ('run', 'starts', 'chains', 'offers'):
            sub.add_argument('--world', default='unnamed', help="the session's start, as the ledger names the world")
            sub.add_argument('--batch', type=int, default=10, help='missions per session (default 10)')
            for opt, kw in (('--snapshot', dict(type=Path, required=name != 'starts')), ('--session', dict(type=Path, required=name != 'starts')),
                            ('--gate-dll', dict(type=Path, required=True)), ('--size', dict(default='960x540')),
                            ('--mode', dict(choices=('coop', 'factions'), default='coop')),
                            ('--display', dict(type=int)), ('--tile-skip', dict(type=int, default=0)), ('--lanes', dict(type=Path)),
                            ('--first-profile', dict(type=int)), ('--set', dict(action='append', default=[]))):
                sub.add_argument(opt, **kw)
            for flag in ('--beside', '--keep', '--low-priority'):
                sub.add_argument(flag, action='store_true')
        if name == 'parse':
            sub.add_argument('logs', nargs='+', type=Path)
            sub.add_argument('--run', type=Path)
        if name == 'report':
            sub.add_argument('--how', action='store_true', help='under each mission, how it ends (the watch\'s marks in words)')
    args = parser.parse_args(argv)
    if args.command == 'report':
        root = mission_catalog.gamedata(args.gamedata)
        made = mission_catalog.build(root)
        report(load(args.ledger), with_npc(made['missions'], root), how=args.how, excluded=made['excluded'])
        return 0
    if args.command == 'run':
        return run(args)
    if args.command == 'offers':
        return offers(args)
    if args.command == 'starts':
        return starts(args)
    if args.command == 'chains':
        return chains(args)
    root = mission_catalog.gamedata(args.gamedata)
    catalog = with_npc(mission_catalog.missions(root), root)
    args.batch = 10**6
    wanted = pick(args, catalog)
    text, end, tests = script(wanted, args.players, drive_windows() if args.drive == 0 else args.drive * 30, args.solo)
    if args.command == 'plan':
        print(text)
        print('-- %d missions, %d ticks (%d min)' % (len(wanted), end, end // 1800), file=sys.stderr)
        return 0
    clients = [read_client(p) for p in args.logs]
    results = judge(tests, clients)
    verdict = verdicts(results, args.players, args.solo)
    table(tests, results, verdict, args.players)
    return 1 if any(v.startswith('FAIL') for v in verdict.values()) else 0


if __name__ == '__main__':
    sys.exit(main())
