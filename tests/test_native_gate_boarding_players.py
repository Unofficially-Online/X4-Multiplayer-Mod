"""A boarding with the ship a player flies itself, for every slot (two-player game of 9 Dec, 0.26.5-pre2: player 2's own
corvette was an attacker of its boarding, its marines never went, the operation stood in its approach for good, every
"Board" on that target opened the running operation (Update greyed, Close Menu only) and its mission was listed for
player 1, not player 2).

Covers what Python can see, with synthetic saves in X4's line shape (own text) and the MD read as XML (not run: what X4
does with it is the live scenario boardown, tools/dev/action_tests.py):
  - a continue (tools/dev/native_gate_player_refs.py mission_owners, boarding_owner): a boarding mission nobody owns in
    the save is the slot whose own ship is an attacker of its operation, for slots 1, 2, 3 and 8; the owner table and a
    slot's script win; an NPC fleet's operation, another faction's and an operation that ended stay nobody's; X4's own
    active mission (slot 1's after the load) is taken off when it is another player's boarding;
  - the session's MD (tools/dev/native_gate_ui_replay.xml PlayersBoarding): valid MD, the slots it asks (2..N, slot 1
    stays md Boarding's own), the conditions of md Boarding's approach for the player's ship, the dwell before a launch,
    and the launch's signal and table as md Boarding's launch helper reads them (with x4-re at hand: checked against the
    stock file, which is only read);
  - the scenario boardown's plan and report.
The probe's claim of such a mission at the continue's tick 32 (native_gate_probe.lua M.check_missions: a mission nobody
owns after the load is claimed for its saved slot) is tested in tests/test_native_gate_milestones_probe.py."""
import argparse
import gzip
import os
from pathlib import Path
import re
import sys
import tempfile
import unittest
import xml.etree.ElementTree as ET

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT/'tests'))
sys.path.insert(0, str(ROOT/'tools/dev'))
import action_tests  # noqa: E402
import native_gate_player_refs as refs  # noqa: E402

try:
    from lxml import etree
except ImportError:
    etree = None
RE = Path(os.environ.get('X4_RE', ROOT.parent/'x4-re'))
MD_XSD = RE/'gamescripts/resolved/base/libraries/md.xsd'
STOCK_BOARDING = RE/'gamescripts/resolved/base/md/boarding.xml'
MD = ROOT/'tools/dev/native_gate_ui_replay.xml'

SLOTS = (1, 2, 3, 8)
P = {k: k * 0x100 for k in SLOTS}
SHIP = {k: k * 0x100 + 0x10 for k in SLOTS}
FLEET = 0x5000             # a player-faction ship with an NPC pilot (nobody's slot ship)
TARGET = 0x6000
ROWS = {str(k): {'player': f'{P[k]:016x}', 'ship': f'{SHIP[k]:016x}'} for k in SLOTS}


def save_text(ops, missions, owners=(), active=None):
    """ops: [(op number, faction, [attackers], closed)]: the save's boarding operations and, for each, md Boarding's
    instance (cue 700 + i, its $Operation); missions: the instances listed as missions, in order; owners: [(cue, slot)] of
    the owner table; active: the mission X4 saved as its own active one."""
    lines = ['<?xml version="1.0" encoding="UTF-8"?>', '<savegame>', '<universe>',
             '<component class="galaxy" macro="xu_ep2_universe_macro" id="[0x1]">', '<connections>', '<connection connection="ships">']
    for k in SLOTS:
        lines += [f'<component class="ship_m" macro="ship_ter_m_corvette_01_a_macro" owner="player" id="[0x{SHIP[k]:x}]">',
                  '<orders>', f'<order id="[0x{900 + k:x}]" order="Board" temp="1">', f'<operation id="[0x{ops[0][0]:x}]"/>' if ops else '',
                  '</order>', '</orders>', '<connections>', '<connection connection="player">',
                  f'<component class="player" macro="character_player_terran_macro" connection="room" owner="player" id="[0x{P[k]:x}]">',
                  '</component>', '</connection>', '</connections>', '</component>']
    lines += ['</connection>', '</connections>', '</component>', '</universe>',
              '<refs type="list">', '<ref id="10">'] + [f'<value type="cue" value="{c}"/>' for c, _ in owners] + ['</ref>', '<ref id="11">'] + \
             [f'<value type="integer" value="{k}"/>' for _, k in owners] + ['</ref>', '</refs>', '<md>',
                                                                            '<script id="1" name="Boarding">',
                                                                            '<cue id="5" name="OperationCreated" version="4" state="waiting">',
                                                                            '<cue id="6" name="ChangePhase"/>', '</cue>', '<instances>']
    for i, (op, _, _, _) in enumerate(ops):
        lines += [f'<cue id="{700 + i}" state="complete" time="3830.835">', '<vars>',
                  '<value name="$PossibleSpeaks" type="list" value="10"/>',
                  f'<value name="$Operation" type="operation" value="[0x{op:x}]"/>',
                  f'<value name="$Target" type="component" value="[0x{TARGET:x}]"/>', '</vars>', '</cue>']
    lines += ['</instances>', '</script>', '<script id="2" name="Upkeep">', '<cue id="800" name="Acquire" state="waiting">', '<vars>',
              f'<value name="$Operation" type="operation" value="[0x{ops[0][0] if ops else 1:x}]"/>', '</vars>', '</cue>', '</script>',
              '<vars>', '<value name="$X4LAN_Owners" type="list" value="10"/>', '<value name="$X4LAN_OwnerSlots" type="list" value="11"/>',
              '</vars>', '</md>', '<missions>']
    for cue in missions:
        now = ' active="1"' if cue == active else ''
        lines.append(f'<mission id="{cue}"{now} name="x" faction="player" type="fight">')
        lines += [f'<objective step="1" target="[0x{TARGET:x}]"/>', '</mission>']
    lines += ['</missions>', '<aidirector>', '</aidirector>', '<operations>', '<boarding>', '<active>']
    for op, faction, attackers, closed in ops:
        if closed:
            continue
        lines += [f'<operation id="[0x{op:x}]" currentphase="approach" faction="{faction}" target="[0x{TARGET:x}]" class="boarding" starttime="3830.835">',
                  '<thresholds approach="100" insertion="100"/>', '<attackers>']
        for a in attackers:
            lines += [f'<attacker object="[0x{a:x}]" behavior="maintaindistance">', '<marines>', '<assigned>',
                      '<entry current="marine" amount="4"/>', '</assigned>', '</marines>', '</attacker>']
        lines += ['</attackers>', '</operation>']
    lines += ['</active>', '</boarding>', '</operations>', '</savegame>']
    return '\n'.join(x for x in lines if x) + '\n'


class ContinueOwnerTests(unittest.TestCase):
    def setUp(self):
        self.dir = tempfile.TemporaryDirectory()
        self.addCleanup(self.dir.cleanup)

    def scan(self, text):
        path = Path(self.dir.name)/'s.xml.gz'
        with gzip.open(path, 'wb') as f:
            f.write(text.encode())
        return refs.scan(path, refs.objects_of(ROWS))

    def test_a_boarding_nobody_owns_is_the_slot_whose_own_ship_is_an_attacker(self):
        """Slots 1, 2, 3 and 8: the operation of the save of 9 Dec in shape (an NPC transport and the player's own ship)."""
        for k in SLOTS:
            s = self.scan(save_text([(0xcdb3, 'player', [FLEET, SHIP[k]], False)], [700]))
            # md Boarding's instance only, not another script's $Operation (asked by .get: the fast scan, X4MP_SCAN_FAST,
            # fills its cue tables as they are asked)
            self.assertEqual((s.cue_operation.get('700'), s.cue_operation.get('800')), (0xcdb3, None), k)
            self.assertEqual(s.boarding, {0xcdb3: ('player', [FLEET, SHIP[k]])}, k)   # the orders' <operation .../> are no operation
            self.assertEqual(refs.boarding_owner(s, '700'), k)
            self.assertEqual(refs.mission_owners(s, {}), [k])

    def test_the_saved_list_keeps_the_course_as_nobodys(self):
        """The owner's continued game (19 Dec, r1204-held): X4 lists the course (md.Guidance's mission) after the load, last
        of 13 as in the save; df234f398 had left it out of the saved list, taking it for one the load does not list (the
        extra entry was a story thread's sub-mission counted twice: native_gate_player_refs.scan). It stays in the list,
        nobody's (a course is never a slot's: the probe's M.claim), in the middle or last; the rest as mission_owners says."""
        from types import SimpleNamespace
        types = ['plot', 'upkeep_subordinates', 'board', 'guidance', 'upkeep_subordinates']
        s = SimpleNamespace(accepted=[str(700 + i) for i in range(5)], mission_keys=[(kind, 'm') for kind in types])
        self.assertEqual(refs.saved_owners(s, [0, 1, 0, 1, 0]), [0, 1, 0, 0, 0])
        s.mission_keys[3], s.mission_keys[4] = ('upkeep_subordinates', 'm'), ('guidance', 'Guidance')
        self.assertEqual(refs.saved_owners(s, [0, 1, 0, 1, 1]), [0, 1, 0, 1, 0])
        s.mission_keys[4] = ('board', 'm')
        self.assertEqual(refs.saved_owners(s, [0, 1, 0, 1, 2]), [0, 1, 0, 1, 2])

    def test_what_stays_nobodys_and_what_the_table_decides(self):
        s = self.scan(save_text([(0x10, 'player', [FLEET], False), (0x11, 'argon', [SHIP[2]], False), (0x12, 'player', [SHIP[3]], True),
                                 (0x13, 'player', [SHIP[8], SHIP[2]], False), (0x14, 'player', [SHIP[3]], False)],
                                [700, 701, 702, 703, 704], owners=[(704, 8)]))
        # an NPC fleet's, another faction's, one that ended, two slots' ships (an older build's: the lowest), the table's
        self.assertEqual(refs.mission_owners(s, {}), [0, 0, 0, 2, 8])
        self.assertIsNone(refs.boarding_owner(s, '800'))   # not a mission of md Boarding

    def test_x4s_own_active_mission_goes_when_it_is_another_players_boarding(self):
        # the game of 9 Dec on 0.26.5-pre1: player 2's boarding became player 1's active mission
        for k in SLOTS:
            text = save_text([(0xcdb3, 'player', [FLEET, SHIP[k]], False)], [700], active=700)
            s = self.scan(text)
            line = text.splitlines().index([x for x in text.splitlines() if x.startswith('<mission id="700"')][0]) + 1
            edits, who = refs.active_edit(s, refs.mission_owners(s, {}))
            self.assertEqual(who, k)
            self.assertEqual(edits, {} if k == 1 else {line: ('drop', b' active="1"')}, k)


def md_cue():
    root = ET.parse(MD).getroot()
    found = [c for c in root.iter('cue') if c.get('name') == 'PlayersBoarding']
    assert len(found) == 1
    return found[0]


class SessionMdTests(unittest.TestCase):
    @unittest.skipUnless(etree is not None and MD_XSD.is_file(), 'lxml or x4-re md.xsd not at hand')
    def test_the_md_is_valid_md(self):
        etree.XMLSchema(etree.parse(str(MD_XSD))).assertValid(etree.parse(str(MD)))

    def test_it_asks_players_2_to_n_and_leaves_player_1_to_md_boarding(self):
        cue = md_cue()
        self.assertEqual((cue.get('instantiate'), cue.get('checkinterval')), ('true', '1s'))
        self.assertEqual(cue.find('conditions/check_value').get('value'), '@global.$X4LAN_Players.count gt 1')
        loop = cue.find('actions/do_all')
        self.assertEqual(loop.get('exact'), 'global.$X4LAN_Players.count - 1')
        first = loop.find('set_value')
        self.assertEqual((first.get('name'), first.get('exact')), ('$E', 'global.$X4LAN_Players.{$i + 1}'))
        # counter 1..count-1 -> slots 2..N in slot order: 2, 3 and 8 of an eight-player game, never 1
        count = 8
        self.assertEqual([i + 1 for i in range(1, count)], [2, 3, 4, 5, 6, 7, 8])

    def test_the_conditions_are_md_boardings_own_for_the_players_ship(self):
        text = ET.tostring(md_cue(), encoding='unicode')
        for piece in ('$E.controlled', '@$S.isclass.ship', '@$S.boardingoperation.exists', '$S.boardingmarines.count gt 0',
                      'not $S.allmarinesdispatched', '$Op.boardingphase == boardingphase.approach',
                      '@$T.isoperational', '$S.sector == $T.sector', '$S.bboxdistanceto.{$T} lt 2km'):
            self.assertIn(piece, text.replace('&gt;', '>'), piece)
        self.assertNotIn('player.entity', text)   # whichever scope the frame has: the players by their slot

    def test_three_checks_in_range_before_a_launch_and_the_count_starts_again(self):
        cue = md_cue()
        sets = {e.get('name'): e.get('exact') for e in cue.iter('set_value')}
        self.assertEqual(sets['$Near'], 'table[]')
        self.assertEqual(sets['global.$X4LAN_BoardNear'], '$Near')   # only ships in range this check keep a count
        dwell = [e for e in cue.iter('do_if') if e.get('value') == '$Near.{$S} ge 3']
        self.assertEqual(len(dwell), 1)
        self.assertEqual(dwell[0][-1].tag, 'remove_value')
        self.assertEqual(dwell[0][-1].get('name'), '$Near.{$S}')

    def test_the_launch_is_md_boardings_own_signal(self):
        signal = md_cue().find('.//signal_objects')
        self.assertEqual((signal.get('object'), signal.get('param'), signal.get('param2')), ('$T', '$Op', "'boarding__launch_boardingpods'"))
        keys = set(re.findall(r'\$(\w+) =', signal.get('param3')))
        self.assertEqual(keys, {'launcher', 'nummarineslaunching', 'marinetieramounts', 'debugchance'})
        self.assertIn('$launcher = $S', signal.get('param3'))

    @unittest.skipUnless(STOCK_BOARDING.is_file(), 'x4-re stock scripts not at hand')
    def test_the_stock_launch_helper_hears_that_signal_and_reads_those_keys(self):
        text = STOCK_BOARDING.read_text(encoding='utf-8', errors='replace')
        self.assertIn("param2=\"'boarding__launch_boardingpods'\"", text)
        read = set(re.findall(r'event\.param3\.\$(\w+)', text))
        signal = md_cue().find('.//signal_objects')
        self.assertEqual(read, set(re.findall(r'\$(\w+) =', signal.get('param3'))))
        # the stock approach asks for the scope's player's ship alone (what this cue adds the other players to)
        self.assertIn('player.entity.controlled', text)


class ScenarioTests(unittest.TestCase):
    def args(self, *extra):
        s = argparse.ArgumentParser()
        action_tests.BoardOwn.options(s)
        return s.parse_args(list(extra))

    def test_registered_and_its_plan_uses_each_players_own_ship(self):
        self.assertIs(action_tests.SCENARIOS['boardown'], action_tests.BoardOwn)
        a = self.args()
        self.assertEqual((a.metres, a.marines, a.macro, a.hull), (1200, 6, 'arg_l_trans_container_01_a', 25))   # an L ship within 2 km
        plans = action_tests.BoardOwn.plan(a)
        for k, plan in zip(action_tests.PLAYERS, plans):
            for j in action_tests.PLAYERS:   # canonical: in every plan alike
                self.assertIn((50, 'marines_stock', j, 6), plan)
            hostile = [e for e in plan if e[1] == 'hostile']
            # replayed on every client: player k's target in player k's plan alone (live 9 Dec: each target made twice)
            self.assertEqual([e[2:4] for e in hostile], [(k, 'X4LAN_Board_%d' % k)])
            self.assertEqual(hostile[0][4:], ('scaleplate', 'arg_l_trans_container_01_a', 1200, 1, 0, '', False, 'wait', 25))
            chain = [e for e in plan if e[1] == 'chain'][0][3]
            names = [step[0] for step in chain]
            self.assertNotIn('behaviour', names)   # nobody gives the player's own ship an order
            self.assertEqual(names[names.index('board'):names.index('boarded') + 1], ['board', 'started', 'sent', 'launched', 'boarded'])
            board = chain[names.index('board')]
            self.assertEqual(board[2:4], ('board_start', k))
            for name in ('near', 'started', 'sent', 'launched'):   # every look reads player k's own ship too
                self.assertEqual(chain[names.index(name)][-4:], ('board_look', 'X4LAN_Board_%d 1' % k, 'scaleplate', k), name)
            self.assertEqual(chain[names.index('boarded')][1], 'try')   # a note: the chain goes on
        whole = self.args('--hull', '0')
        self.assertEqual([e for e in action_tests.BoardOwn.plan(whole)[0] if e[1] == 'hostile'][0][-1], 'wait')

    def test_the_frigate_scenarios_make_each_target_once_too(self):
        for scenario in (action_tests.Board, action_tests.BoardMission):
            s = argparse.ArgumentParser()
            scenario.options(s)
            plans = scenario.plan(s.parse_args([]))
            made = [[e[3] for e in plan if e[1] == 'hostile'] for plan in plans]
            self.assertEqual(made, [['X4LAN_Board_%d' % k] for k in action_tests.PLAYERS], scenario.name)
            marines = [[e for e in plan if e[1] == 'marines_stock'] for plan in plans]
            self.assertEqual(marines[0], marines[1], scenario.name)
            self.assertEqual(len(marines[0]), len(action_tests.PLAYERS), scenario.name)

    def test_every_poll_pattern_holds_as_a_lua_pattern(self):
        """The chain's polls run in the game with Lua's string.find (native_gate_ui_replay_core.lua K.chain): the first
        'launched' pattern 'phase=(pre_infiltration|infiltration|internalfight)' was a Python alternation, a literal in
        Lua, so it could never match there."""
        try:
            from lupa import LuaRuntime
        except ImportError:
            self.skipTest('lupa')
        lua = LuaRuntime()
        find = lua.eval('function(text, pattern) return string.find(text, pattern) ~= nil end')
        texts = {'approach': 'phase=approach owner=scaleplate marines=2 dist=1180 hull=25 shield=0 ',
                 'sent': 'phase=approach owner=scaleplate marines=0 dist=1180 hull=25 shield=0 ',
                 'pre': 'phase=pre_infiltration owner=scaleplate marines=0 dist=1180 hull=25 shield=0 ',
                 'in': 'phase=infiltration owner=scaleplate marines=0 dist=1180 hull=25 shield=0 ',
                 'fight': 'phase=internalfight owner=scaleplate marines=0 dist=1180 hull=25 shield=0 ',
                 'many': 'phase=approach owner=scaleplate marines=10 dist=1180 hull=25 shield=0 '}
        L, S = action_tests.BoardOwn.LAUNCHED, action_tests.BoardOwn.SENT
        self.assertEqual([n for n, t in texts.items() if find(t, L)], ['pre', 'in', 'fight'])
        self.assertEqual([n for n, t in texts.items() if find(t, S)], ['sent', 'pre', 'in', 'fight'])
        for n, t in texts.items():   # the report reads the same rows with Python's re
            self.assertEqual(bool(re.search(L, t)), bool(find(t, L)), n)
            self.assertEqual(bool(re.search(S, t)), bool(find(t, S)), n)
        a = self.args()
        for step in action_tests.BoardOwn.chain(2, a) + action_tests.Board.chain(2, a):
            if step[1] in ('poll', 'try', 'until'):
                self.assertNotIn('|', step[2], step)   # no alternation: Lua has none

    def report(self, launched, sent='marines=0 '):
        clients = {}
        for k in (1, 2):
            steps = {'crew': [{'tick': 10, 'n': 1, 'at': 10, 'ok': True, 'text': 'people=marine:6'}],
                     'near': [{'tick': 15, 'n': 1, 'at': 15, 'ok': True, 'text': 'phase=none owner=scaleplate marines=6 dist=1199 hull=25 shield=0 '}],
                     'board': [{'tick': 20, 'n': 1, 'at': 20, 'ok': True, 'text': 'create=true add=true start=true marines=6'}],
                     'started': [{'tick': 30, 'n': 1, 'at': 30, 'ok': True, 'text': 'phase=approach owner=scaleplate'}],
                     'sent': [{'tick': 35, 'n': 1, 'at': 35, 'ok': True, 'text': 'phase=approach owner=scaleplate %sdist=1199' % sent}],
                     'launched': [{'tick': 40, 'n': 1, 'at': 40, 'ok': True, 'text': 'phase=%s owner=scaleplate' % launched}],
                     'boarded': [{'tick': 50, 'n': 1, 'at': 50, 'ok': True, 'text': 'phase=none owner=player'}]}
            clients[k] = {'steps': steps, 'ops': {}, 'built': []}
        out = []
        action_tests.BoardOwn.report(lambda name, ok, detail: out.append((name, ok, detail)), clients, argparse.Namespace(elsewhere=None))
        return out

    def test_the_report_passes_when_the_pods_went_and_fails_in_the_approach(self):
        out = self.report('infiltration')
        self.assertTrue(all(ok for _, ok, _ in out), out)
        self.assertEqual(sorted({name for name, _, _ in out}), ['fixture', 'launched', 'sent', 'started'])
        out = self.report('approach')
        failed = [(name, detail) for name, ok, detail in out if not ok]
        self.assertEqual([name for name, _ in failed], ['launched', 'launched'], out)
        self.assertIn('stayed in its approach', failed[0][1])
        out = self.report('approach', sent='marines=2 ')
        self.assertEqual([name for name, ok, _ in out if not ok], ['sent', 'launched', 'sent', 'launched'], out)

    def test_boardmission_finds_the_other_clients_look_logged_after_its_plan_tick(self):
        """Live 9 Dec: the timed mis_mine rows planned at 100/2460/4260 were logged at 140/2500/4300, so the 'other' check
        keyed by the plan tick read None for both players (a rig gap; the rows themselves showed neither client listing
        the other player's boarding mission)."""
        M = action_tests.BoardMission
        def client(rows):
            return {'steps': {}, 'ops': {'mis_mine': [(t, True, r) for t, r in rows]}, 'built': []}
        clients = {1: client([(140, 'n=0 active=0 ids=-'), (2500, 'n=0 active=0 ids=-'), (4300, 'n=1 active=900 ids=900')]),
                   2: client([(140, 'n=0 active=0 ids=-'), (2500, 'n=1 active=800 ids=800'), (4300, 'n=1 active=800 ids=800')])}
        for k, mine in ((1, '900'), (2, '800')):
            clients[k]['steps'] = {'mine_before': [{'tick': 1, 'n': 1, 'at': 1, 'ok': True, 'text': 'n=0 active=0 ids=-'}],
                                   'mine_started': [{'tick': 2, 'n': 1, 'at': 2, 'ok': True, 'text': 'n=1 active=%s ids=%s' % (mine, mine)}]}
        self.assertEqual(M.look_at(M.looks(clients[1]), 100), ('0', set()))
        self.assertEqual(M.look_at(M.looks(clients[1]), M.THEN), ('0', set()))
        self.assertIsNone(M.look_at(M.looks(clients[1]), 7000))
        out = []
        M.missions(lambda name, ok, detail: out.append((name, ok, detail)), clients, argparse.Namespace(elsewhere=None))
        self.assertEqual([(name, ok) for name, ok, _ in out], [('own', True), ('own', True), ('other', True), ('other', True)], out)
        clients[1]['ops']['mis_mine'][1] = (2500, True, 'n=1 active=800 ids=800')   # player 2's mission on client 1: fails
        out = []
        M.missions(lambda name, ok, detail: out.append((name, ok, detail)), clients, argparse.Namespace(elsewhere=None))
        self.assertEqual([(name, ok) for name, ok, _ in out if name == 'other'], [('other', True), ('other', False)], out)

    def test_the_boarded_look_is_a_note_in_a_real_check(self):
        check = action_tests.Checks()
        clients = {}
        for k in (1, 2):
            text = 'phase=infiltration owner=scaleplate marines=0 dist=1 hull=25 shield=0 '
            steps = {name: [{'tick': 9, 'n': 1, 'at': 9, 'ok': True, 'text': text}] for name in ('near', 'started', 'sent', 'launched')}
            steps['crew'] = [{'tick': 5, 'n': 1, 'at': 5, 'ok': True, 'text': 'people=marine:6'}]
            steps['board'] = [{'tick': 6, 'n': 1, 'at': 6, 'ok': True, 'text': 'create=true add=true start=true'}]
            steps['boarded'] = [{'tick': 99, 'n': 1, 'at': 99, 'ok': True, 'text': 'gave_up'}]
            clients[k] = {'steps': steps, 'ops': {}, 'built': []}
        import contextlib
        import io
        with contextlib.redirect_stdout(io.StringIO()):
            action_tests.BoardOwn.report(check, clients, argparse.Namespace(elsewhere=None))
        self.assertEqual(check.failed, 0)


class BoardingOpsTests(unittest.TestCase):
    """The rig's ops in the game's Lua (native_gate_ui_replay_core.lua, run by lupa with a mock world): the target's
    'hostile' row carries X4's Wait and the disarm, and board_look reads the own ship's marines and distance."""

    def client(self):
        try:
            import test_action_tests as at
            import test_native_gate_ui_replay as uirep
            lua, g = uirep.client()
        except ImportError as e:
            self.skipTest(str(e))
        lua.execute('ffi=require("ffi")')
        lua.execute(at.WORLD)
        lua.execute('''
          made={}
          tools.env.AddUITriggeredEvent=function(screen,control,v)
            made[#made+1]=control..':'..tostring(v.a)..':'..tostring(v.m)..':'..tostring(v.o)..':'..tostring(v.x)..':'..tostring(v.k) end
          tools.env.GetContainedObjectsByOwner=function(owner) return owner=='scaleplate' and {'t1'} or {} end
          tools.env.ConvertIDTo64Bit=function(x) return 77ULL end
          tools.ship_id=function(ref) return 500ULL end
          MARINES=2
          tools.C.GetCurrentBoardingPhase=function(id,faction) return 'approach' end
          tools.C.GetRoleTiers2=function(buf,n,ship,role,arriving) buf[0].amount=MARINES;buf[0].skilllevel=1;return 1 end
          tools.C.GetDistanceBetween=function(a,b) return 1180.6 end
          tools.env.GetComponentData=function(id,key,key2)
            if key=='name' then return 'X4LAN_Board_2 1' end
            if key=='owner' then return 'scaleplate' end
            if key=='hullpercent' then return 25,0 end
            return nil end''')
        return lua, g

    def test_the_target_holds_still_disarmed_and_board_look_reads_the_own_ship(self):
        from test_action_tests import values
        lua, g = self.client()
        lua.execute('''rows=run({{0,'hostile',2,'X4LAN_Board_2','scaleplate','arg_l_trans_container_01_a',1200,1,0,'',false,'wait',25},
          {1,'hostile',2,'X4LAN_Board_2','scaleplate','arg_l_trans_container_01_a',1200,1},
          {2,'board_look','X4LAN_Board_2 1','scaleplate'},{3,'board_look','X4LAN_Board_2 1','scaleplate',2}},4)
          MARINES=0;later=run({{0,'board_look','X4LAN_Board_2 1','scaleplate',2}},1)''')
        self.assertEqual(values(g.made), ['Hostile:X4LAN_Board_2:arg_l_trans_container_01_a:wait:25:nil',
                                          'Hostile:X4LAN_Board_2:arg_l_trans_container_01_a:nil:nil:nil'])
        rows = values(g.rows)
        self.assertEqual(rows[2], '2 board_look true phase=approach owner=scaleplate')
        self.assertEqual(rows[3], '3 board_look true phase=approach owner=scaleplate marines=2 dist=1180 hull=25 shield=0 ')
        later = values(g.later)[0]
        self.assertIn('marines=0 ', later)
        self.assertRegex(later, action_tests.BoardOwn.SENT)
        self.assertNotRegex(rows[3], action_tests.BoardOwn.SENT)

    def test_the_session_md_holds_the_target_and_disarms_it(self):
        text = MD.read_text(encoding='utf-8')
        cue = text[text.index('<cue name="HostileSpawn">'):text.index('<cue name="HostileWatch"')]
        self.assertIn("<do_elseif value=\"$p.$o? and $p.$o == 'wait'\">", cue)
        self.assertIn('<create_order id="\'Wait\'" object="$h" default="true"/>', cue)
        disarm = cue[cue.index('<do_if value="$p.$x?">'):]
        for part in ('in="[class.turret, class.missileturret, class.weapon]"', 'class="$kind" checkoperational="false" multiple="true"',
                     '<set_object_hull object="$guns.{$j}" exact="0"/>',
                     '<set_object_shield object="$h" exact="0"/>', '<set_object_hull object="$h" exact="$p.$x"/>', 'HOSTILE_DISARMED'):
            self.assertIn(part, disarm)



if __name__ == '__main__':
    unittest.main()
