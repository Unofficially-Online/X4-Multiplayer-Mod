"""A saved game continued by more players than it has (add-player: src/lockstep/launcher/milestone.py late_slots and
add_late; the late hulls' MD and config, native_gate_session_start.py; the story and owner lines of the overlay builder).
Synthetic: saves in X4's line shape, sidecars and a stock-data tree written here; the overlay builder is a stand-in. No X4."""
import gzip
import json
import os
from pathlib import Path
import sys
import tempfile
import threading
import unittest
from unittest import mock
import xml.etree.ElementTree as ET

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / 'src'))
sys.path.insert(0, str(ROOT / 'tests'))
sys.path.insert(0, str(ROOT / 'tools/dev'))
from lockstep.launcher import hoststarts, milestone  # noqa: E402
import test_launcher_milestone as tm  # noqa: E402
import test_native_gate_session_start as tss  # noqa: E402
import native_gate_gamestarts as gamestarts  # noqa: E402
import native_gate_milestones as milestones  # noqa: E402
import native_gate_players as players_tool  # noqa: E402
import native_gate_session_start as session_start  # noqa: E402

BASE = 'x4ep1_gamestart_discover'
GAMEDATA = os.environ.get('X4LAN_GAMEDATA')


BETA_PLACE = 'zone="zone002_cluster_91_sector002_macro"><position x="0" y="0" z="0"/></location>'


def catalog_in(directory, beta_place=BETA_PLACE):
    """The synthetic stock tree of the session tests, its war_start being the game's own start (Discover's id).
    beta_place: another place for beta_start."""
    libraries, scripts = tss.stock_tree(directory)
    path = libraries / 'base/libraries/gamestarts.xml'
    text = path.read_text(encoding='utf-8')
    if text.count('id="war_start"') != 1 or text.count(BETA_PLACE) != 1:
        raise AssertionError('the synthetic starts changed')
    path.write_text(text.replace('id="war_start"', f'id="{BASE}"').replace(BETA_PLACE, beta_place), encoding='utf-8')
    return gamestarts.Catalog(libraries, scripts)


def session_dict(n, mode='coop'):
    """A continued session of n players (session.json's shape after continue_session)."""
    slots = {str(k): {'gamestart': BASE, 'class': 'b', 'sector': 'cluster_93_sector001_macro', 'ship': 'ship_tst_s_scout_01_a_macro',
                      'world_omitted': [], 'story': None, 'plots': [], 'kit': None} for k in range(2, n + 1)}
    return {'format': 'X4LAN_SESSION_1', 'base_start': BASE, 'base_class': 'b', 'mode': mode, 'players': n,
            'snapshot': {'path': 'C:/x/session-save.xml.gz', 'sha256': 'a' * 64, 'bytes': 1}, 'player_ship': '0000000000069534',
            'player_macro': 'ship_arg_s_scout_01_a_macro', 'player_sector': 'cluster_23_sector001_macro', 'fixture': [],
            'fixture_form': 'none', 'hulls': {str(k): f'{0x3ce00 + k:016x}' for k in range(2, n + 1)}, 'slots': slots,
            'continue': {'format': milestones.CONTINUE_FORMAT, 'name': tm.NAME, 'kind': 'milestone', 'tick': 541,
                         'from': {'file': 'x.xml.gz', 'sha256': 'b' * 64}, 'slots': {}}}


class RefusalTests(unittest.TestCase):
    def test_how_many_players_a_save_can_be_continued_by(self):
        for saved, wanted in ((2, 2), (2, 3), (2, 4), (7, 8), (2, 8)):
            with self.subTest(saved=saved, wanted=wanted):
                self.assertIsNone(milestone.late_refusal(saved, wanted))
        self.assertIn('at most 8 players', milestone.late_refusal(8, 9))
        self.assertIn('at most 8 players', milestone.late_refusal(2, 9))
        self.assertIn('by 3 to 8 players, not 2', milestone.late_refusal(3, 2))
        # factions: every new player's company must be in the save
        self.assertIn('no company for player 3', milestone.late_refusal(2, 3, 'factions', {1, 2}))
        self.assertIsNone(milestone.late_refusal(2, 4, 'factions', set(range(1, 9))))
        self.assertIsNone(milestone.late_refusal(3, 3, 'factions', set()))   # nobody new: nothing asked

    def test_the_pool_factions_of_a_save(self):
        with tempfile.TemporaryDirectory() as d:
            path = Path(d) / 's.xml.gz'
            with gzip.open(path, 'wt') as f:
                f.write('<factions>\n<faction id="player">\n</faction>\n<faction id="x4lan_player2" x="1">\n'
                        '<faction id="x4lan_player3">\n<relation faction="x4lan_player7"/>\n</factions>\n')
            self.assertEqual(milestone.pool_factions(path), {2, 3})

    def test_the_placeholder_hull_ids(self):
        self.assertEqual(milestone.late_hull(3), '7f4c415445000003')
        self.assertTrue(milestone.is_late_hull('7f4c415445000008') and not milestone.is_late_hull('000000000003ce11'))
        self.assertFalse(milestone.is_late_hull('7f4c415445000000') or milestone.is_late_hull('7f4c415445000009'))


class LateSlotTests(unittest.TestCase):
    def setUp(self):
        self.dir = tempfile.TemporaryDirectory()
        self.addCleanup(self.dir.cleanup)
        self.catalog = catalog_in(self.dir.name)

    def test_a_new_player_gets_the_starts_ship_at_its_place_and_in_coop_money_and_inventory_only(self):
        session = milestone.add_late(session_dict(2), 3, 'alpha_start', self.catalog, log=lambda *_: None)
        self.assertEqual((session['players'], session['hulls']['3'], session['continue']['late']), (3, '7f4c415445000003', [3]))
        slot = session['slots']['3']
        self.assertTrue(slot['late'])
        self.assertEqual((slot['gamestart'], slot['ship'], slot['hull']['zone']),
                         ('alpha_start', 'ship_tst_s_fighter_01_a_macro', 'zone001_cluster_90_sector001_macro'))
        self.assertEqual(slot['hull']['x'], 10 + 300)   # as if slot 2 had taken that start too: never on another start hull
        self.assertFalse(slot['hull']['pilot'])          # nobody in the seat when the player gets up
        self.assertEqual(slot['kit']['money'], 7000)
        self.assertEqual(slot['kit']['inventory'], [{'ware': 'inv_tst', 'amount': 2}])
        self.assertEqual(sorted(slot['kit']['omitted']), sorted(milestone.COOP_LATE_OMIT))
        for part in ('reputation', 'research', 'blueprints', 'known'):
            self.assertNotIn(part, slot['kit'])           # the company keeps its standings and its library
        self.assertEqual(session['slots']['2']['kit'], None)   # the old players: as continued
        self.assertEqual(session['hulls']['2'], f'{0x3ce02:016x}')
        session_start.late_slots_of(session)              # the session tool's own check passes

    def test_factions_give_the_new_company_its_whole_start(self):
        session = milestone.add_late(session_dict(2, 'factions'), 3, 'alpha_start', self.catalog, pools=set(range(1, 9)),
                                     log=lambda *_: None)
        kit = session['slots']['3']['kit']
        self.assertEqual((kit['money'], kit['omitted']), (7000, []))
        self.assertIn('reputation', kit)
        with self.assertRaises(milestone.ContinueError):
            milestone.add_late(session_dict(2, 'factions'), 3, 'alpha_start', self.catalog, pools={1, 2}, log=lambda *_: None)

    def test_two_four_and_seven_eight(self):
        two = milestone.add_late(session_dict(2), 4, None, self.catalog, log=lambda *_: None)   # the game's own start
        self.assertEqual((two['players'], two['continue']['late'], sorted(two['hulls'])), (4, [3, 4], ['2', '3', '4']))
        self.assertEqual([two['slots'][k]['gamestart'] for k in ('3', '4')], [BASE, BASE])
        self.assertEqual([two['slots'][k]['hull']['x'] for k in ('3', '4')], [600, 900])   # beside the game's start, apart
        self.assertEqual([two['slots'][k]['hull']['seed'] for k in ('3', '4')], [5103, 5104])
        seven = milestone.add_late(session_dict(7), 8, None, self.catalog, log=lambda *_: None)
        self.assertEqual((seven['players'], seven['continue']['late'], seven['hulls']['8']), (8, [8], '7f4c415445000008'))
        for k in range(2, 8):
            self.assertEqual(seven['hulls'][str(k)], f'{0x3ce00 + k:016x}')
        with self.assertRaises(milestone.ContinueError) as caught:
            milestone.add_late(session_dict(8), 9, None, self.catalog, log=lambda *_: None)
        self.assertIn('at most 8', str(caught.exception))
        same = milestone.add_late(session_dict(3), 3, None, self.catalog, log=lambda *_: None)
        self.assertNotIn('late', same['continue'])

    def test_each_new_player_its_own_start_and_a_joiner_picks_by_it(self):
        from lockstep.launcher import hotjoin
        from lockstep.launcher.__main__ import new_start_arg
        four = milestone.add_late(session_dict(2), 4, {4: 'alpha_start'}, self.catalog, log=lambda *_: None)
        self.assertEqual([four['slots'][k]['gamestart'] for k in ('3', '4')], [BASE, 'alpha_start'])   # 3: the game's own
        same = milestone.add_late(session_dict(2), 4, None, self.catalog, log=lambda *_: None)
        self.assertEqual(four['slots']['3'], same['slots']['3'])   # a slot's own start changes nothing of the others'
        self.assertNotEqual(four['slots']['4']['ship'], same['slots']['4']['ship'])
        self.assertEqual(four['slots']['4'], milestone.add_late(session_dict(2), 4, 'alpha_start', self.catalog,
                                                                log=lambda *_: None)['slots']['4'])
        recipe = {'open': [3, 4], 'session': four}
        self.assertEqual([(k, start) for k, start, _, own in hotjoin.open_starts(recipe) if own], [(3, BASE), (4, 'alpha_start')])
        self.assertEqual(hotjoin.slots_for_start(recipe, 'alpha_start'), [4])
        with self.assertRaisesRegex(milestone.ContinueError, 'names slot.s. 2'):
            milestone.add_late(session_dict(2), 4, {2: 'alpha_start'}, self.catalog, log=lambda *_: None)
        self.assertEqual((new_start_arg('alpha_start'), new_start_arg('3=a, 4=b'), new_start_arg(None)),
                         ('alpha_start', {3: 'a', 4: 'b'}, None))
        for bad in ('x=a', '3=', '3=a,3=b'):
            with self.subTest(bad=bad), self.assertRaises(SystemExit):
                new_start_arg(bad)

    def test_a_start_without_a_spot_in_space_has_x4_find_one(self):
        """A start docked in a station, and one that names a sector alone (as After the Fall's three do): X4's own search for a
        free place, for each new player its own. Until 28 Dec both were refused, and the page left them out without a word."""
        with tempfile.TemporaryDirectory() as d:
            sector_alone = catalog_in(d, 'sector="cluster_91_sector002_macro"/>')
            for catalog, start, place in ((self.catalog, 'station_start', 'zone'), (sector_alone, 'beta_start', 'sector')):
                with self.subTest(start=start):
                    session = milestone.add_late(session_dict(2), 4, start, catalog, log=lambda *_: None)
                    hulls = [session['slots'][k]['hull'] for k in ('3', '4')]
                    self.assertTrue(all(hull['near'] and bool(hull['zone']) == (place == 'zone') for hull in hulls), hulls)
                    root = ET.fromstring(session_start.late_hulls_md(session).split('\n', 2)[2])
                    ships = root.findall('.//create_ship')
                    self.assertEqual([(len(s.findall('safepos')), len(s.findall('position'))) for s in ships], [(1, 0)] * 2)
                    self.assertEqual({(s.find('safepos').get('min'), s.find('safepos').get('max')) for s in ships}, {('3km', '8km')})
        with self.assertRaises(milestone.ContinueError):
            milestone.add_late(session_dict(2), 3, 'no_such_start', self.catalog, log=lambda *_: None)

    def test_a_late_ship_stands_beside_the_others_or_where_x4_finds_a_place(self):
        spot = {'x': 10.4, 'y': -3, 'z': 7}
        self.assertEqual(milestone.late_place(spot, 0), {'x': 10, 'y': -3, 'z': 7})
        self.assertEqual(milestone.late_place(spot, 2), {'x': 610, 'y': -3, 'z': 7})
        self.assertEqual(milestone.late_place(dict(spot, near=True), 2), {'x': 10, 'y': -3, 'z': 7, 'near': True})


class OfferedStartTests(unittest.TestCase):
    """The Continue page greys what the continue refuses: the start table's new_why is late_slots' own answer."""

    def answers(self, catalog, mode):
        """({start: the table's new_why}, {start: add_late's refusal, a new player given that start by its name})."""
        rows, _ = hoststarts.table(catalog, mode=mode, log=lambda *_: None)
        refused = {}
        for row in rows:
            session = dict(session_dict(2, mode), base_start=row['id'])
            try:
                milestone.add_late(session, 3, row['id'], catalog, pools=set(range(1, 9)), log=lambda *_: None)
                refused[row['id']] = None
            except milestone.ContinueError as error:
                refused[row['id']] = str(error)[:200]
        return {row['id']: row.get('new_why') for row in rows}, refused

    def test_the_table_says_what_the_continue_would_say(self):
        with tempfile.TemporaryDirectory() as d:
            # beta_start names a sector and no place in it, as X4's custom starts and most mods' do: X4 finds the place
            catalog = catalog_in(d, 'sector="cluster_91_sector002_macro"/>')
            proven = hoststarts.HOST_PROVEN_STARTS | {'beta_start'}
            with mock.patch.object(hoststarts, 'HOST_PROVEN_STARTS', proven):
                for mode in ('coop', 'factions'):
                    with self.subTest(mode=mode):
                        said, refused = self.answers(catalog, mode)
                        self.assertEqual(said, refused)
                        self.assertGreater(len(said), 2)
                        self.assertEqual({sid: why for sid, why in said.items() if why}, {})
                        self.assertIn('beta_start', said)
                with mock.patch.object(session_start, 'build_spec', side_effect=session_start.SessionError('no ship of its own')):
                    self.assertIn('no ship of its own', hoststarts.new_player_refusal(catalog, 'beta_start'))

    @unittest.skipUnless(GAMEDATA, 'needs X4LAN_GAMEDATA (the unpacked game data of X4 9.00, read only)')
    def test_the_stock_custom_starts_are_for_new_players_too(self):
        said, refused = self.answers(gamestarts.Catalog(GAMEDATA, GAMEDATA), 'coop')
        self.assertEqual(said, refused)
        self.assertIsNone(said[BASE])
        for start in ('custom_budgeted', 'custom_creative'):   # a sector without a place in it
            self.assertIsNone(said[start])


class HullsMdTests(unittest.TestCase):
    def test_the_late_hulls_md_makes_each_new_hull_as_the_capture_does_and_answers_each(self):
        with tempfile.TemporaryDirectory() as d:
            session = milestone.add_late(session_dict(2), 4, 'alpha_start', catalog_in(d), log=lambda *_: None)
            text = session_start.late_hulls_md(session)
            root = ET.fromstring(text.split('\n', 2)[2])
            self.assertEqual(root.get('name'), 'X4LAN_LateHulls')
            ships = root.findall('.//create_ship')
            self.assertEqual([s.get('macro') for s in ships], ['macro.ship_tst_s_fighter_01_a_macro'] * 2)
            self.assertEqual([s.get('seed') for s in ships], ['5103', '5104'])
            self.assertFalse(root.findall('.//safepos'))   # the start names the spot: no search
            self.assertFalse(root.findall('.//pilot'))
            events = [e.get('name') for e in root.iter('raise_lua_event')]
            self.assertEqual(events, ["'X4LAN_LateHulls.Ship3'", "'X4LAN_LateHulls.Ship4'", "'X4LAN_LateHulls.Ready'"])
            cond = root.find('.//event_ui_triggered')
            self.assertEqual((cond.get('screen'), cond.get('control')), ("'X4LAN_LateHulls'", "'Create'"))
            self.assertEqual(session_start.late_config_lines(session),
                             ["X4LAN_CONFIG.native_gate_late_slots = {[3]='7f4c415445000003',[4]='7f4c415445000004'}"])
            out = Path(d) / 'overlay'
            self.assertEqual(session_start.write_late_md(out, session), [session_start.LATE_MD])
            self.assertEqual((out / session_start.LATE_MD).read_text(encoding='utf-8'), text)
            # the capture's own hulls MD is the form it was
            capture = session_start.hulls_md({'slots': {'3': session['slots']['3']}})
            self.assertIn('X4LAN_SessionHulls', capture)
            self.assertNotIn('X4LAN_SessionHulls.Ship', capture)
            # a session without late slots: nothing
            self.assertIsNone(session_start.late_hulls_md(session_dict(2)))
            self.assertEqual(session_start.late_config_lines(session_dict(2)), [])

    def test_a_late_slot_that_lost_its_hull_is_refused_and_one_without_a_spot_searches_one(self):
        with tempfile.TemporaryDirectory() as d:
            session = milestone.add_late(session_dict(2), 3, 'alpha_start', catalog_in(d), log=lambda *_: None)
            near = json.loads(json.dumps(session))
            near['slots']['3']['hull']['near'] = True
            self.assertIn('<safepos', session_start.late_hulls_md(near))
            bare = json.loads(json.dumps(session))
            del bare['slots']['3']['hull']
            with self.assertRaises(session_start.SessionError):
                session_start.late_config_lines(bare)


class OverlayLineTests(unittest.TestCase):
    def test_continue_block_and_the_stories_of_new_players_only(self):
        with tempfile.TemporaryDirectory() as d:
            session = milestone.add_late(session_dict(2), 3, 'alpha_start', catalog_in(d), log=lambda *_: None)
        block = session['continue']
        milestones.check_continue(block)
        line = milestones.continue_lines(session)[0]
        self.assertTrue(line.endswith(',late={3}}'), line)
        for bad in ([0], [3, 3], [4, 3], [9], 'x', []):
            with self.subTest(bad=bad), self.assertRaises(milestones.MilestoneError):
                milestones.check_continue(dict(block, late=bad))
        with self.assertRaises(milestones.MilestoneError):   # a slot with a saved row is no new player
            milestones.check_continue(dict(block, slots={'3': {'inventory': []}}))
        # an old slot's story copy runs on from the save; the new player's begins (the copies' entries stand in: their own
        # checks are the plot copies' tests')
        plots = {2: [{'script': 'GS_Terran1', 'copy': 'GS_Terran1_P2', 'cue': 'Start'}],
                 3: [{'script': 'GS_Terran1', 'copy': 'GS_Terran1_P3', 'cue': 'Start'}]}
        roots = [(2, 'GS_Terran1_P2.Start'), (3, 'GS_Terran1_P3.Start')]
        with tm.mock.patch.object(session_start.plot_copies, 'slot_plots', lambda slots: plots),                 tm.mock.patch.object(milestones, 'story_roots', lambda s: roots):
            lines, _, _, _ = players_tool.story_config(session)
            story = [x for x in lines if x.startswith('X4LAN_CONFIG.native_gate_story ')]
            self.assertEqual(story, ["X4LAN_CONFIG.native_gate_story = {[3]={false,'GS_Terran1_P3.Start'}}"])
            owned = milestones.owned_lines(session)
            self.assertTrue(owned and 'GS_Terran1_P2' in owned[0] and 'GS_Terran1_P3' not in owned[0], owned)
            # without new players: no story begins in a continued session (as before), every copy is owned by name again
            session['continue'].pop('late')
            lines, _, _, _ = players_tool.story_config(session)
            self.assertFalse([x for x in lines if x.startswith('X4LAN_CONFIG.native_gate_story ')])
            self.assertIn('GS_Terran1_P3', milestones.owned_lines(session)[0])


class PrepareTests(unittest.TestCase):
    """milestone.prepare with players > the save's: the save and the old players exactly as a plain continue makes them."""
    setUp_base = tm.ContinueTests.setUp
    milestone = tm.ContinueTests.milestone

    def setUp(self):
        self.setUp_base()
        self.catalog = catalog_in(self.root / 'stock')

    def continued(self, out, **options):
        self.milestone_path = getattr(self, 'milestone_path', None) or self.milestone()
        calls = []

        def run(cmd, **_):
            calls.append(cmd)
            return tm.mock.Mock(returncode=0, stdout='', stderr='')
        with tm.mock.patch.object(milestone.subprocess, 'run', run):
            result = milestone.prepare(milestone.ContinueOptions(milestone=self.milestone_path, gate_dll=self.root / 'gate.dll',
                                                                 out=self.root / out, **options), log=lambda *_: None)
        return result, calls, json.loads((self.root / out / 'session.json').read_text())

    def test_a_two_player_save_continued_by_three(self):
        _, _, plain = self.continued('plain', catalog=self.catalog)   # one game's data for both, also where X4's own is at hand
        result, calls, three = self.continued('three', players=3, catalog=self.catalog)
        self.assertEqual(result['outcome'], 'ready')
        # the save the session loads is the very same file: nothing of the old players moves
        self.assertEqual(gzip.decompress((self.root / 'plain/session-save.xml.gz').read_bytes()),
                         gzip.decompress((self.root / 'three/session-save.xml.gz').read_bytes()))
        for key in ('player_ship', 'player_macro', 'player_sector', 'fixture'):
            self.assertEqual(three[key], plain[key])
        self.assertEqual(three['slots']['2'], plain['slots']['2'])
        self.assertEqual(three['hulls'], dict(plain['hulls'], **{'3': '7f4c415445000003'}))
        self.assertEqual(three['continue']['slots'], plain['continue']['slots'])
        self.assertEqual((three['players'], three['continue']['late']), (3, [3]))
        self.assertEqual(three['slots']['3']['gamestart'], BASE)   # the game's own start by default
        session_start.session_of(self.root / 'three/session.json')
        cmd = calls[0]
        self.assertEqual(cmd[cmd.index('--players') + 1], '3')
        self.assertIn('--clients 3', result['run'])

    def test_a_save_of_an_older_build_continued_by_three(self):
        """A save of 0.26.5-pre2/pre3's form: its sidecar has no game block and its slot rows no chat names (as made before
        the slot names were saved)."""
        rows = {'1': {'player': '0000000000069539', 'ship': '0000000000069534', 'walking': False, 'inventory': None, 'research': []},
                '2': {'player': '0000000000160455', 'ship': '000000000003ce11', 'walking': False,
                      'inventory': [{'ware': 'weapon_x', 'amount': 4}], 'research': []}}
        self.milestone_path = self.milestone(slots=rows)
        result, _, three = self.continued('old', players=3, new_start='alpha_start', catalog=self.catalog)
        self.assertEqual((result['outcome'], three['players'], three['slots']['3']['gamestart']), ('ready', 3, 'alpha_start'))
        self.assertEqual(three['hulls']['2'], '000000000003ce11')

    def test_more_players_than_eight_or_fewer_than_saved_are_refused_before_anything_is_made(self):
        for wanted in (9, 1):
            with self.subTest(wanted=wanted), self.assertRaises(milestone.ContinueError):
                self.continued(f'n{wanted}', players=wanted, catalog=self.catalog)
            self.assertFalse((self.root / f'n{wanted}').exists())

    def test_the_next_continue_is_an_ordinary_one(self):
        """The session's first save records the new player like every other: its slot row names its hull (the runtime ID
        the save writes as its saved ID); continue_session takes that and drops the late marks."""
        _, _, three = self.continued('three', players=3, catalog=self.catalog)
        sidecar = {'name': tm.NAME, 'tick': 900, 'sha256': 'c' * 64, 'file': 'x.xml.gz',
                   'slots': {'1': {'player': '0000000000069539', 'ship': '0000000000069534'},
                             '2': {'player': '0000000000160455', 'ship': '000000000003ce11', 'inventory': []},
                             '3': {'player': '00000000001604aa', 'ship': '00000000000b0003', 'inventory': [{'ware': 'inv_tst', 'amount': 2}]}}}
        components = {'000000000003ce11': {'class': 'ship_s', 'macro': 'ship_ter_s_fighter_01_a_macro', 'owner': 'player',
                                           'zone': 'z', 'sector': 'cluster_23_sector001_macro'},
                      '00000000000b0003': {'class': 'ship_s', 'macro': 'ship_tst_s_scout_01_a_macro', 'owner': 'player',
                                           'zone': 'z', 'sector': 'cluster_93_sector001_macro'}}
        header = {'player': {'ship': '0000000000069534', 'macro': 'ship_arg_s_scout_01_a_macro', 'sector': 's'}}
        save = self.root / 'three/session-save.xml.gz'
        again, states = milestone.continue_session(sidecar, three, save, header, {}, components)
        self.assertEqual(again['hulls'], {'2': '000000000003ce11', '3': '00000000000b0003'})
        self.assertNotIn('late', again['slots']['3'])
        self.assertNotIn('hull', again['slots']['3'])
        self.assertNotIn('late', again['continue'])
        self.assertIsNone(again['slots']['3']['kit'])   # its start's kit was given once, in the session before
        self.assertEqual(states['3']['inventory'], [{'ware': 'inv_tst', 'amount': 2}])
        # a save made before the session made the new hull (a restart right at the start): the slot is new again
        sidecar['slots']['3'] = {'player': None, 'ship': None}
        early, _ = milestone.continue_session(sidecar, three, save, header, {}, components)
        self.assertEqual((early['hulls']['3'], early['continue']['late']), ('7f4c415445000003', [3]))
        self.assertTrue(early['slots']['3']['late'] and early['slots']['3']['kit'] and early['slots']['3']['hull'])
        session_start.late_slots_of(early)


    def test_new_players_can_be_joined_while_the_continued_game_runs(self):
        result, calls, four = self.continued('drop', players=4, open=(4,), catalog=self.catalog)
        cmd = calls[0]
        self.assertEqual((result['outcome'], four['continue']['late']), ('ready', [3, 4]))
        self.assertEqual((cmd[cmd.index('--open') + 1], cmd[cmd.index('--join-mode') + 1]), ('4', 'report'))
        self.assertTrue(result['run'].endswith(' --open 4'), result['run'])
        _, calls, _ = self.continued('plain3', players=3, catalog=self.catalog)
        self.assertNotIn('--open', calls[0])
        # (11 Dec: a returning player's slot may be open too: test_a_missing_returning_player_is_a_drop_in_place)
        for options, text in (({'players': 3, 'open': (1,)}, 'player 1 loads with the session'),
                              ({'open': (3,)}, 'slots 2..2 can join'), ({'players': 3, 'open': (4,)}, 'slots 2..3 can join')):
            with self.subTest(options=options), self.assertRaisesRegex(milestone.ContinueError, text):
                self.continued('no', catalog=self.catalog, **options)
            self.assertFalse((self.root / 'no').exists())

    def test_a_missing_returning_player_is_a_drop_in_place(self):
        """11 Dec (flexible player count): a two-player save continued with player 2 as a drop-in place (CONTINUE open=2,
        x4ls continue --open 2): the session is the save's own (no new hull, no 'late', no 'fresh'), slot 2's ship is its
        saved ship and its saved state (inventory, active mission) goes into the continue block, which the probe gives
        back at its handover; the recipe and the run name slot 2 open. A plan only: the overlay build is not run."""
        _, _, plain = self.continued('plain')
        result, calls, back = self.continued('back', open=(2,))
        self.assertEqual(result['outcome'], 'ready')
        self.assertEqual((back['players'], back['hulls'], back['slots']['2']), (2, plain['hulls'], plain['slots']['2']))
        self.assertEqual(back['continue']['slots'], plain['continue']['slots'])   # its things, as for a slot that loads
        self.assertNotIn('late', back['continue'])
        self.assertNotIn('fresh', back['continue'])
        cmd = calls[0]
        self.assertEqual(cmd[cmd.index('--open') + 1], '2')
        self.assertTrue(result['run'].endswith(' --open 2'), result['run'])
        session_start.session_of(self.root / 'back' / 'session.json')
        # with a new player too: both open (the returning one and the new one), the new one's hull made at tick 12
        result, calls, three = self.continued('back3', players=3, open=(2, 3), catalog=self.catalog)
        self.assertEqual((three['continue']['late'], three['hulls']['2']), ([3], plain['hulls']['2']))
        cmd = calls[0]
        self.assertEqual(cmd[cmd.index('--open') + 1], '2,3')

    def test_a_slot_never_joined_keeps_its_ship_and_its_story_begins_when_it_joins(self):
        """A save of a game whose new player 3 was open (hot join) and never came: its row names the hull made at tick 12,
        no player object. Continued, the slot keeps that hull (no second one), keeps its start's kit, and its story copy
        begins (the block's 'fresh') instead of being claimed as running."""
        _, _, three = self.continued('three', players=3, catalog=self.catalog)
        rows = {'1': {'player': '0000000000069539', 'ship': '0000000000069534'},
                '2': {'player': '0000000000160455', 'ship': '000000000003ce11', 'inventory': []},
                '3': {'player': None, 'ship': '00000000000b0003', 'inventory': None}}
        sidecar = {'name': tm.NAME, 'tick': 900, 'sha256': 'c' * 64, 'file': 'x.xml.gz', 'slots': rows}
        components = {'000000000003ce11': {'class': 'ship_s', 'macro': 'ship_ter_s_fighter_01_a_macro', 'owner': 'player',
                                           'zone': 'z', 'sector': 'cluster_23_sector001_macro'},
                      '00000000000b0003': {'class': 'ship_s', 'macro': 'ship_tst_s_scout_01_a_macro', 'owner': 'player',
                                           'zone': 'z', 'sector': 'cluster_93_sector001_macro'}}
        header = {'player': {'ship': '0000000000069534', 'macro': 'ship_arg_s_scout_01_a_macro', 'sector': 's'}}
        save = self.root / 'three/session-save.xml.gz'
        again, states = milestone.continue_session(sidecar, three, save, header, {}, components, opened=[3])
        self.assertEqual((again['hulls']['3'], again['continue']['fresh']), ('00000000000b0003', [3]))
        self.assertNotIn('late', again['continue'])
        # its start's kit was never given (a slot that joins gets it at its handover): it keeps it for this session
        self.assertEqual(again['slots']['3']['kit'], three['slots']['3']['kit'])
        self.assertTrue(again['slots']['3']['kit'])
        milestones.check_continue(again['continue'])
        for bad in ([1], [3, 3], [5], 'x', []):
            with self.subTest(bad=bad), self.assertRaises(milestones.MilestoneError):
                milestones.check_continue(dict(again['continue'], fresh=bad))
        plots = {2: [{'script': 'GS_Terran1', 'copy': 'GS_Terran1_P2', 'cue': 'Start'}],
                 3: [{'script': 'GS_Terran1', 'copy': 'GS_Terran1_P3', 'cue': 'Start'}]}
        roots = [(2, 'GS_Terran1_P2.Start'), (3, 'GS_Terran1_P3.Start')]
        with tm.mock.patch.object(session_start.plot_copies, 'slot_plots', lambda slots: plots), \
                tm.mock.patch.object(milestones, 'story_roots', lambda s: roots):
            lines, _, _, _ = players_tool.story_config(again)
            self.assertIn("X4LAN_CONFIG.native_gate_story = {[3]={false,'GS_Terran1_P3.Start'}}", lines)
            self.assertNotIn('GS_Terran1_P3', milestones.owned_lines(again)[0])
        # joined, or not open in that session: an ordinary slot whose story runs on
        rows['3']['player'] = '00000000001604aa'
        self.assertNotIn('fresh', milestone.continue_session(sidecar, three, save, header, {}, components, opened=[3])[0]['continue'])
        rows['3']['player'] = None
        self.assertNotIn('fresh', milestone.continue_session(sidecar, three, save, header, {}, components)[0]['continue'])

    def drop_in_save(self, joined=False):
        """A save of the real layout of a two-player game continued with a third slot open that nobody joined (10 Dec,
        a 2 h 28 min game: session players 3, recipe open [3], slot 3's row its hull made at tick 12 and no player)."""
        _, _, three = self.continued('three', players=3, open=(3,), catalog=self.catalog)
        rows = {'1': {'player': '0000000000069539', 'ship': '0000000000069534', 'walking': False, 'inventory': None,
                      'research': [], 'chat': None},
                '2': {'player': '0000000000160455', 'ship': '000000000003ce11', 'walking': False, 'research': [],
                      'inventory': [{'ware': 'weapon_x', 'amount': 4}], 'active': [2, 'plot'], 'chat': 'Bea'},
                '3': {'player': '00000000001604aa' if joined else None, 'ship': '00000000000b0003', 'walking': False,
                      'inventory': None, 'research': [], 'chat': None}}
        hull3 = ('<component class="ship_s" macro="ship_tst_s_scout_01_a_macro" owner="player" id="[0xb0003]">\n<offset>\n'
                 '<position x="300"/>\n</offset>\n</component>\n')
        fighter = '<component class="ship_s" macro="ship_ter_s_fighter_01_a_macro"'
        self.milestone_path = self.milestone(text=tm.save_text(2).replace(fighter, hull3 + fighter, 1), slots=rows,
                                             session=three, names={'2': 'Bea'}, recipe=dict(tm.RECIPE, players=3, open=[3]))
        return three

    def test_a_drop_in_slot_nobody_joined_is_open_again_in_a_game_of_the_same_shape(self):
        """The owner's 10 Dec word: host such a save again as it was, 3 players with slot 3 open (CONTINUE players=3|open=3):
        slot 3 keeps the hull it had (no second one), its kit and story wait for its handover ('fresh'), and it is open."""
        self.drop_in_save()
        result, calls, three = self.continued('same', players=3, open=(3,))
        self.assertEqual(result['outcome'], 'ready')
        self.assertEqual((three['players'], three['hulls']['3'], three['continue']['fresh']), (3, '00000000000b0003', [3]))
        self.assertNotIn('late', three['continue'])
        cmd = calls[0]
        self.assertEqual((cmd[cmd.index('--players') + 1], cmd[cmd.index('--open') + 1]), ('3', '3'))
        self.assertTrue(result['run'].endswith(' --open 3'), result['run'])
        session_start.session_of(self.root / 'same' / 'session.json')

    def test_a_drop_in_slot_nobody_joined_is_left_out_by_the_players_who_played(self):
        """10 Dec: such a save was refused twice (not listed; 'it can be continued by 3 to 8 players, not 2'). Continued by
        the players who played (no --players, or 2), slot 3 is left out: a plain two-player session and recipe (no open
        slot), its hull no slot's (it stays in the world as saved, the shared company's ship), owning no mission."""
        self.drop_in_save()
        sidecar = milestone.read_sidecar(self.milestone_path)
        self.assertEqual((milestone.left_out_slots(sidecar), milestone.played_players(sidecar)), ([3], 2))
        for options in ({}, {'players': 2}):
            with self.subTest(options=options):
                out = f"two{options.get('players', '')}"
                result, calls, two = self.continued(out, **options)
                self.assertEqual(result['outcome'], 'ready')
                self.assertEqual((two['players'], sorted(two['slots']), two['hulls']), (2, ['2'], {'2': '000000000003ce11'}))
                self.assertNotIn('fresh', two['continue'])
                self.assertNotIn('late', two['continue'])
                self.assertTrue(all(k in (0, 1, 2) for k in two['continue']['missions']), two['continue']['missions'])
                cmd = calls[0]
                self.assertEqual(cmd[cmd.index('--players') + 1], '2')
                self.assertNotIn('--open', cmd)
                self.assertIn('--clients 2', result['run'])
                self.assertNotIn('--open', result['run'])
                session_start.session_of(self.root / out / 'session.json')
                # the save the session loads is the saved world: slot 3's hull is in it as saved (nothing removed for it)
                with gzip.open(self.root / out / 'session-save.xml.gz', 'rt') as f, gzip.open(self.milestone_path, 'rt') as g:
                    self.assertEqual(f.read().count('class="ship_'), g.read().count('class="ship_'))
        with self.assertRaisesRegex(milestone.ContinueError, 'continued by 2 to 8 players, not 1'):
            self.continued('one', players=1)
        self.assertFalse((self.root / 'one').exists())

    def test_the_lobby_continues_such_a_save_as_two_or_as_three_with_slot_3_open(self):
        """The lobby's path (netkit.milestone_session, as nethost's CONTINUE calls it): the save counts the 2 who played;
        players=3|open=3 is a new player's drop-in place to the kit and reaches the continue as --players 3 --open 3."""
        from lockstep.launcher import netkit
        self.drop_in_save()
        (self.root / 'gate.dll').write_bytes(b'dll')
        kit = tm.mock.Mock(gate_dll=self.root / 'gate.dll', sessions=self.root / 'sessions')
        asked = []

        def prepare(o, log):
            asked.append((o.players, o.open))
            raise milestone.ContinueError('stop here')
        self.assertEqual(netkit.milestone_players(self.milestone_path), 2)
        for players, opened in ((3, (3,)), (2, ())):
            with self.assertRaisesRegex(netkit.KitError, 'stop here'):
                netkit.milestone_session(kit, self.milestone_path, players, opened, prepare=prepare, log=lambda *_: None)
        self.assertEqual(asked, [(3, (3,)), (None, ())])

    def test_a_drop_in_slot_that_was_joined_is_an_ordinary_slot(self):
        self.drop_in_save(joined=True)
        sidecar = milestone.read_sidecar(self.milestone_path)
        self.assertEqual((milestone.left_out_slots(sidecar), milestone.played_players(sidecar)), ([], 3))
        with self.assertRaisesRegex(milestone.ContinueError, 'continued by 3 to 8 players, not 2'):
            self.continued('two', players=2)
        # a played slot above a never-joined one keeps it: only the top slots nobody joined are left out
        rows = {'session': {'players': 4}, 'slots': {'2': {'ship': 'a'}, '3': {'ship': 'b'}, '4': {'ship': 'c', 'player': 'd'}}}
        self.assertEqual(milestone.left_out_slots(rows, {'open': [2, 3, 4]}), [])
        rows['slots']['4']['player'] = None
        self.assertEqual(milestone.left_out_slots(rows, {'open': [3, 4]}), [3, 4])
        self.assertEqual(milestone.left_out_slots(rows, {'open': [4]}), [4])
        self.assertEqual(milestone.left_out_slots(rows, {'open': []}), [])

    def test_open_slots_of_a_game_that_stopped_at_its_first_step_are_open_again(self):
        """27 Dec: a host alone with open slots; the game stopped at step 0 and was restarted. An open slot gets its ship at
        tick 12, so the save's rows had neither ship nor player: they counted as players who were away, the restart's
        players=N|open=2..N opened none of them (continue_plan: new players' slots only) and the host started alone."""
        from lockstep.launcher import nethost, netplay
        empty = lambda: {'player': None, 'ship': None, 'walking': False, 'inventory': None, 'research': [], 'chat': None}   # noqa: E731
        rows = {'1': dict(empty(), player='00000000000d8d96', chat='Ann'), **{str(k): empty() for k in range(2, 9)}}
        sidecar = {'session': {'players': 8}, 'recipe': {'open': list(range(2, 9))}, 'slots': rows, 'tick': 0}
        self.assertEqual((milestone.left_out_slots(sidecar), milestone.played_players(sidecar)), (list(range(2, 9)), 1))
        again = netplay.parse_request('CONTINUE|1|0123456789abcdef|x|slot=1|players=8|open=2,3,4,5,6,7,8')
        plan = nethost.continue_plan({'players': milestone.played_players(sidecar)}, again)
        self.assertEqual((plan['players'], plan['open']), (8, tuple(range(2, 9))))
        # somebody sat there: a name, a body or things of its own say so, and it is that player's slot as before
        for part in ({'chat': 'Ben'}, {'player': '00000000001604aa'}, {'walking': True}, {'inventory': [{'ware': 'w', 'amount': 1}]}):
            with self.subTest(part=part):
                rows['8'] = dict(empty(), **part)
                self.assertEqual(milestone.left_out_slots(sidecar), [])
        rows['8'] = empty()
        # one who played the game before and did not come back is waited for, ship or not (issue #9)
        block = {'slots': {'8': {'inventory': []}}, 'fresh': [2, 3, 4, 5, 6, 7]}
        self.assertEqual(milestone.left_out_slots(dict(sidecar, session={'players': 8, 'continue': block})), [])
        del rows['8']   # no row at all says nothing: as before
        self.assertEqual(milestone.left_out_slots(sidecar), [])

    def test_an_open_slot_without_a_ship_yet_begins_as_a_new_players(self):
        """The same save's session: the open slot is 'fresh' (its story and its kit wait for its handover) and gets its
        start's ship; one that was a new player's in the session that saved is new again, once."""
        _, _, three = self.continued('three', players=3, open=(3,), catalog=self.catalog)
        rows = {'1': {'player': '0000000000069539', 'ship': '0000000000069534'},
                '2': {'player': '0000000000160455', 'ship': '000000000003ce11', 'inventory': []},
                '3': {'player': None, 'ship': None, 'inventory': None, 'chat': None}}
        sidecar = {'name': tm.NAME, 'tick': 0, 'sha256': 'c' * 64, 'file': 'x.xml.gz', 'slots': rows}
        components = {'000000000003ce11': {'class': 'ship_s', 'macro': 'ship_ter_s_fighter_01_a_macro', 'owner': 'player',
                                           'zone': 'z', 'sector': 'cluster_23_sector001_macro'}}
        header = {'player': {'ship': '0000000000069534', 'macro': 'ship_arg_s_scout_01_a_macro', 'sector': 's'}}
        save = self.root / 'three/session-save.xml.gz'
        again, _ = milestone.continue_session(sidecar, three, save, header, {}, components, opened=[3])
        self.assertEqual(again['continue']['late'], [3])   # a new player's before: new again, not also 'fresh'
        self.assertNotIn('fresh', again['continue'])
        first = json.loads(json.dumps(three))   # a new game's open slot: no 'late' word of its own
        first['slots']['3'].pop('late', None)
        hull = {'macro': 'ship_tst_s_scout_01_a_macro', 'sector': 'cluster_93_sector001_macro'}
        again, _ = milestone.continue_session(sidecar, first, save, header, {}, components, opened=[3],
                                              replacement_hull=lambda k, slot: dict(hull))
        self.assertEqual((again['continue']['fresh'], again['late_slots']), ([3], [3]))
        self.assertEqual(again['slots']['3']['kit'], first['slots']['3']['kit'])
        milestones.check_continue(again['continue'])

    def test_a_three_player_save_continued_again_takes_a_fourth(self):
        """2 -> 3 -> (a save) -> 4: the third is an ordinary slot by then, the fourth the one new player."""
        _, _, three = self.continued('three', players=3, catalog=self.catalog)
        sidecar = {'name': tm.NAME, 'tick': 900, 'sha256': 'c' * 64, 'file': 'x.xml.gz',
                   'slots': {'1': {'player': '0000000000069539', 'ship': '0000000000069534'},
                             '2': {'player': '0000000000160455', 'ship': '000000000003ce11', 'inventory': []},
                             '3': {'player': '00000000001604aa', 'ship': '00000000000b0003', 'inventory': []}}}
        components = {'000000000003ce11': {'class': 'ship_s', 'macro': 'm', 'owner': 'player', 'zone': 'z', 'sector': 's2'},
                      '00000000000b0003': {'class': 'ship_s', 'macro': 'm', 'owner': 'player', 'zone': 'z', 'sector': 's3'}}
        header = {'player': {'ship': '0000000000069534', 'macro': 'ship_arg_s_scout_01_a_macro', 'sector': 's'}}
        again, _ = milestone.continue_session(sidecar, three, self.root / 'three/session-save.xml.gz', header, {}, components)
        four = milestone.add_late(again, 4, None, self.catalog, log=lambda *_: None)
        self.assertEqual((four['players'], four['continue']['late']), (4, [4]))
        self.assertEqual(four['hulls'], {'2': '000000000003ce11', '3': '00000000000b0003', '4': '7f4c415445000004'})
        self.assertNotIn('late', four['slots']['3'])
        self.assertTrue(four['slots']['4']['late'])
        session_start.late_slots_of(four)


class ProbeLateTests(unittest.TestCase):
    """The probe's late module (tools/dev/native_gate_probe.lua, native_gate_late_slots) in LuaJIT with a stand-in gate, MD
    and identity plan: its block of the probe, run alone."""

    def setUp(self):
        from lupa.luajit21 import LuaRuntime
        source = (ROOT / 'tools/dev/native_gate_probe.lua').read_text(encoding='utf-8')
        start = source.index('if cfg.native_gate_late_slots~=nil then')
        marker = 'X4LAN_LATE=L\nend\n'
        end = source.index(marker, start) + len(marker)
        self.block = source[start:end]
        self.lua = LuaRuntime(unpack_returned_tuples=True)
        self.lua.execute('''
          cfg={native_gate_late_slots={[3]='7f4c415445000003',[4]='7f4c415445000004'},native_gate_player_identity=true,
            native_gate_player_identity_plan={tick=20},native_gate_pilot_window={40,640}}
          PILOT_SLOTS_MAX=8;logs={};asked={};made={};events={}
          DebugError=function(s) logs[#logs+1]=s end
          RegisterEvent=function(name,fn) events[name]=fn end
          AddUITriggeredEvent=function(screen,control) asked[#asked+1]=screen..'.'..control end
          ConvertIDTo64Bit=function(v) return v end
          gate={pilot_slot_made=function(k,id) made[#made+1]=k..':'..id;return 1 end}
        ''')

    def run_block(self):
        self.lua.execute(self.block)

    def test_the_hulls_are_asked_once_and_handed_at_one_tick(self):
        self.run_block()
        g = self.lua.globals()
        for tick in range(1, 4):
            g.X4LAN_LATE.frame(tick)
        self.assertEqual(list(g.asked.values()), [])
        g.X4LAN_LATE.frame(4)
        self.assertEqual(list(g.asked.values()), ['X4LAN_LateHulls.Create'])
        self.lua.execute("events['X4LAN_LateHulls.Ship4'](nil,90004);events['X4LAN_LateHulls.Ship3'](nil,90003);"
                         "events['X4LAN_LateHulls.Ready'](nil,2)")
        for tick in range(5, 12):
            g.X4LAN_LATE.frame(tick)
        self.assertEqual(list(g.made.values()), [])      # the answers wait for the one tick every client acts at
        g.X4LAN_LATE.frame(12)
        self.assertEqual(list(g.made.values()), ['3:90003', '4:90004'])
        self.assertEqual(dict(g.X4LAN_LATE_HULLS), {'7f4c415445000003': '90003', '7f4c415445000004': '90004'})
        self.assertTrue(any('LATE_HULL slot=3 saved=7f4c415445000003 runtime=90003 tick=12' in s for s in g.logs.values()))

    def test_a_missing_hull_or_a_refusal_stops_the_session(self):
        from lupa.luajit21 import LuaError
        self.run_block()
        g = self.lua.globals()
        g.X4LAN_LATE.frame(4)
        self.lua.execute("events['X4LAN_LateHulls.Ship3'](nil,90003);events['X4LAN_LateHulls.Ready'](nil,-1)")
        with self.assertRaisesRegex(LuaError, 'hulls made by tick 12'):
            g.X4LAN_LATE.frame(12)
        self.setUp()
        self.lua.execute('gate.pilot_slot_made=function() return 0 end')
        self.run_block()
        g = self.lua.globals()
        self.lua.execute("events['X4LAN_LateHulls.Ship3'](nil,1);events['X4LAN_LateHulls.Ship4'](nil,2);events['X4LAN_LateHulls.Ready'](nil,2)")
        with self.assertRaisesRegex(LuaError, 'the gate refused its hull'):
            g.X4LAN_LATE.frame(12)

    def test_a_joiner_gets_the_new_hulls_before_its_identity_resolves_them(self):
        """A drop-in or a rejoin of any player starts past tick 12: without the map in its package the identity's restore
        found no ship for the placeholder ('player identity: unmapped slot ship 7f4c...') and the joiner stopped."""
        self.lua.execute((ROOT / 'tools/dev/native_gate_join_core.lua').read_text(encoding='utf-8'))
        self.lua.execute("got={};X4LAN_JOIN_CORE.provide('identity',function() return 'v1|x' end,"
                         "function() got.three=X4LAN_LATE_HULLS['7f4c415445000003'];got.four=X4LAN_LATE_HULLS['7f4c415445000004'] end)")
        self.run_block()
        g = self.lua.globals()
        g.X4LAN_LATE.frame(4)
        self.lua.execute("events['X4LAN_LateHulls.Ship3'](nil,90003);events['X4LAN_LateHulls.Ship4'](nil,90004);"
                         "events['X4LAN_LateHulls.Ready'](nil,2)")
        g.X4LAN_LATE.frame(12)
        text = g.X4LAN_JOIN_CORE.state_text()
        self.assertEqual(text, 'hulls_late=v1|3:90003,4:90004\nidentity=v1|x')   # in name order: the hulls first
        # the joiner: the same overlay, its own probe never saw ticks 4 and 12
        self.setUp()
        self.lua.execute((ROOT / 'tools/dev/native_gate_join_core.lua').read_text(encoding='utf-8'))
        self.lua.execute("got={};X4LAN_JOIN_CORE.provide('identity',function() return 'v1|x' end,"
                         "function() got.three=X4LAN_LATE_HULLS['7f4c415445000003'];got.four=X4LAN_LATE_HULLS['7f4c415445000004'] end)")
        self.run_block()
        g = self.lua.globals()
        g.X4LAN_JOIN_CORE.restore_text(text)
        self.assertEqual((g.got.three, g.got.four), ('90003', '90004'))
        self.assertEqual(dict(g.X4LAN_LATE_HULLS), {'7f4c415445000003': '90003', '7f4c415445000004': '90004'})
        g.X4LAN_LATE.frame(9000)                        # past its join tick nothing is asked or handed again
        self.assertEqual((list(g.asked.values()), list(g.made.values())), ([], []))
        from lupa.luajit21 import LuaError
        for bad in ('hulls_late=v2|3:1,4:2\nidentity=v1|x', 'hulls_late=v1|3:1\nidentity=v1|x', 'hulls_late=v1|3:1,5:2\nidentity=v1|x'):
            with self.subTest(bad=bad), self.assertRaisesRegex(LuaError, 'late slots'):
                g.X4LAN_JOIN_CORE.restore_text(bad)

    def test_what_the_module_needs_is_checked_at_its_start(self):
        from lupa.luajit21 import LuaError
        for change, text in (("cfg.native_gate_late_slots={[0]='7f4c415445000000'}", 'slot 0'),
                             ("cfg.native_gate_late_slots={[3]='xyz'}", 'slot 3'),
                             ('cfg.native_gate_player_identity=false', 'player identity plan'),
                             ('cfg.native_gate_player_identity_plan={tick=10}', 'player identity plan'),
                             ('cfg.native_gate_pilot_window={12,640}', 'take comes after'),
                             ('gate.pilot_slot_made=nil', 'cannot seat a new player')):
            with self.subTest(change=change):
                self.setUp()
                self.lua.execute(change)
                with self.assertRaisesRegex(LuaError, text):
                    self.run_block()


class RequestTests(unittest.TestCase):
    def test_continue_carries_the_players_and_the_new_players_start(self):
        from lockstep.launcher import netplay
        for text in ('CONTINUE|0|0123456789abcdef|Friday|players=3', 'CONTINUE|1|0123456789abcdef|Friday|slot=2|players=4',
                     'CONTINUE|0|0123456789abcdef|Friday|players=3|start=x4ep1_gamestart_fight', 'CONTINUE|0|0123456789abcdef|'):
            self.assertEqual(netplay.request_text(netplay.parse_request(text)), text)
        r = netplay.parse_request('CONTINUE|1|0123456789abcdef|Fri day|start=x4ep1_gamestart_fight|players=5|slot=2')
        self.assertEqual((r.name, r.players, r.start, r.slot), ('Fri day', 5, 'x4ep1_gamestart_fight', 2))
        self.assertEqual(netplay.parse_request('CONTINUE|1|0123456789abcdef|Fri|players=9').name, 'Friplayers=9')   # no 9 players
        self.assertEqual(netplay.parse_request('CONTINUE|1|0123456789abcdef|Fri|players=3|players=4').players, 4)  # once: the rest is the name
        self.assertEqual(netplay.parse_request('CONTINUE|1|0123456789abcdef|Fri').players, 0)
        self.assertIn('players=3', netplay.describe(netplay.parse_request('CONTINUE|0|0123456789abcdef|x|players=3')))


class KitTests(unittest.TestCase):
    def test_the_kit_continues_with_more_players_under_its_own_key(self):
        from lockstep.launcher import netkit
        with tempfile.TemporaryDirectory() as d:
            root = Path(d)
            save = root / 's.xml.gz'
            save.write_bytes(b'save')
            dll = root / 'gate.dll'
            dll.write_bytes(b'dll')
            kit = tm.mock.Mock(gate_dll=dll, sessions=root / 'sessions')
            asked = []

            def prepare(o, log):
                asked.append((o.players, o.new_start))
                raise milestone.ContinueError('stop here')
            with tm.mock.patch.object(netkit, 'milestone_players', lambda *_: 2):
                with self.assertRaisesRegex(netkit.KitError, 'stop here'):
                    netkit.milestone_session(kit, save, 3, prepare=prepare, log=lambda *_: None, new_start='x4ep1_gamestart_fight')
                with self.assertRaisesRegex(netkit.KitError, 'stop here'):
                    netkit.milestone_session(kit, save, 2, prepare=prepare, log=lambda *_: None)
                self.assertEqual(asked, [(3, 'x4ep1_gamestart_fight'), (None, None)])
                for wrong, text in ((9, 'at most 8'), (1, 'by 2 to 8 players')):
                    with self.assertRaisesRegex(netkit.KitError, text):
                        netkit.milestone_session(kit, save, wrong, prepare=prepare, log=lambda *_: None)
                with self.assertRaisesRegex(netkit.KitError, 'needs more players'):
                    netkit.milestone_session(kit, save, 2, prepare=prepare, log=lambda *_: None, new_start='x4ep1_gamestart_fight')
            keys = {netkit.milestone_key(kit, save), netkit.milestone_key(kit, save, players=3),
                    netkit.milestone_key(kit, save, players=3, new_start='x4ep1_gamestart_fight'), netkit.milestone_key(kit, save, players=4)}
            self.assertEqual(len(keys), 4)


class PlaceTests(unittest.TestCase):
    def test_a_new_player_on_a_returning_players_place_leaves_with_a_plain_line(self):
        from lockstep.launcher import netjoin
        with tempfile.TemporaryDirectory() as d:
            path = Path(d) / 'session.json'
            path.write_text(json.dumps({'continue': {'late': [3]}, 'saved_game': {'id': 'a' * 16}}))
            mine = lambda: {'a' * 16}   # noqa: E731
            new = lambda: set()         # noqa: E731
            line, hint = netjoin.returning_place_refusal(path, 2, new)
            self.assertIn("This place is player 2's", line)
            self.assertIn('Join again once the returning players are in', hint)
            self.assertIsNone(netjoin.returning_place_refusal(path, 3, new))    # the new place
            self.assertIsNone(netjoin.returning_place_refusal(path, 2, mine))   # a returning player (this PC has the game)
            path.write_text(json.dumps({'continue': {}, 'saved_game': {'id': 'a' * 16}}))
            self.assertIsNone(netjoin.returning_place_refusal(path, 2, new))    # no new places in this game
            path.write_text('not json')
            self.assertIsNone(netjoin.returning_place_refusal(path, 2, new))
            self.assertIsNone(netjoin.returning_place_refusal(Path(d) / 'none.json', 2, new))

    def test_the_lan_lobby_gives_an_unknown_player_a_new_place_first(self):
        from lockstep.launcher import netlan
        host = netlan.GameHost.__new__(netlan.GameHost)
        host.slot_keys = {1: 'k' * 32, 2: 'm' * 32}
        host.free_slots = lambda: [2, 3]
        self.assertEqual(host.slot_for({'name_key': 'z' * 32}), 3)   # a new player: the new place, not player 2's
        self.assertEqual(host.slot_for({}), 3)
        self.assertEqual(host.slot_for({'name_key': 'm' * 32}), 2)   # player 2 by its name
        host.free_slots = lambda: [2]
        self.assertEqual(host.slot_for({'name_key': 'z' * 32}), 2)   # only a saved player's place left: as before


import test_launcher_netplay as tn  # noqa: E402


class HostFlowTests(tn.FlowCase):
    """The host's CONTINUE with |players=N: the backend makes the session for N, the master is told N players, the saved
    players' names are the slot keys; fewer or more than allowed: refused with the page's line."""
    continuing = tn.ContinuedByAnyPlayer.continuing

    def test_the_host_continues_a_two_player_save_as_three(self):
        master = tn.fakes.FakeMaster()
        host, save_id = self.continuing('tobi', tn.fakes.network(master, tn.fakes.FakeNat(reachable=False)), 'Tobi', 2)
        asked = []
        files = tn.fakes.make_session(self.root / 'host-session3', 3)

        def made(saved, progress, cancelled, players=None, new_start=None):
            asked.append((players, new_start))
            return files
        host.backend.continue_session = made
        host.request(f'CONTINUE|0|{save_id}||players=3|start=x4ep1_gamestart_fight')
        self.wait_phase(host, 'hosting')
        self.assertEqual(asked, [(3, 'x4ep1_gamestart_fight')])
        created = master.called('create_game')[-1][2]
        self.assertEqual((next(iter(master.games.values()))['players_max'], created['host_slot']), (3, 2))
        from lockstep.launcher import savedgames
        self.assertEqual(created['slot_keys'], {'1': savedgames.name_key('Ana')})   # the new place has no key: anyone new
        self.assertTrue(any('1 new player(s): player 3 starts with x4ep1_gamestart_fight' in line for line in host.logs), host.logs[-5:])

    def test_the_hosts_line_for_a_count_that_cannot_be(self):
        from lockstep.launcher import nethost
        saved = {'players': 3, 'mode': 'coop'}
        self.assertIsNone(nethost.new_players_refusal(saved, 4))
        self.assertIn('cannot be continued by 2 players', nethost.new_players_refusal(saved, 2))
        self.assertIn('at most 8 players', nethost.new_players_refusal(saved, 9))


class OverlayBuildTests(unittest.TestCase):
    """The play overlay of a continued session with a new player (native_gate_players.py overlay --session, on the session
    tests' synthetic base): its config, MD and identity plan."""
    setUp = tss.RegisterTests.setUp
    tearDown = tss.RegisterTests.tearDown
    register = tss.RegisterTests.register

    def test_the_overlay_of_a_session_with_a_new_player(self):
        session = self.register()
        session['slots']['2']['kit'] = None
        session['continue'] = {'format': milestones.CONTINUE_FORMAT, 'name': tm.NAME,
                               'slots': {'2': {'inventory': [{'ware': 'inv_tst', 'amount': 2}]}}}
        milestone.add_late(session, 3, 'alpha_start', self.catalog, log=lambda *_: None)
        path = self.root / 'continued.json'
        path.write_text(json.dumps(session))
        rebased = session_start.rebase(session_start.session_of(path), tss.make_base(self.root / 'b', 'a' * 64), self.root / 'rebased')
        args = players_tool.defaults(players_tool.build_parser().parse_args(
            ['overlay', '--session', str(path), '--base', str(rebased), '--out', str(self.root / 'o'),
             '--probe', str(ROOT / 'tools/dev/native_gate_probe.lua'), '--players', '3', '--mode', 'coop', '--source', 'none']))
        out, plan = players_tool.build_overlay(args)
        config = (out / 'ui/config.lua.append').read_text()
        self.assertIn("X4LAN_CONFIG.native_gate_late_slots = {[3]='7f4c415445000003'}", config)
        self.assertIn(',late={3}}', config)
        self.assertEqual([s['ship'] for s in plan['slots']], ['00000000000ae79c', '000000000000b000', '7f4c415445000003'])
        self.assertEqual([k['slot'] for k in plan['kits']], [3])   # the new player's kit only
        self.assertEqual(sorted(plan['kits'][0]['omitted']), sorted(milestone.COOP_LATE_OMIT))
        self.assertIn(session_start.LATE_MD, json.loads((out / 'x4lane-manifest.json').read_text()))
        self.assertIn("'X4LAN_LateHulls.Ship3'", (out / session_start.LATE_MD).read_text(encoding='utf-8'))


if __name__ == '__main__':
    unittest.main()


def continued_files(folder, players, new, opened=(), starts=None):
    """A continued session of `players` whose slots `new` are new players (continue block 'late'), `opened` of them
    joined while it runs, each new slot's start from `starts` ({slot: gamestart}, default Discover)."""
    files = tn.fakes.make_session(folder, players, open_slots=opened)
    session = files.recipe['session']
    session['continue'] = {'late': list(new)}
    session['slots'] = {str(k): {'gamestart': (starts or {}).get(k, BASE)} for k in range(2, players + 1)}
    return files


class ContinuePlanTests(unittest.TestCase):
    """add-player 3 (9 Dec): the Continue screen's new players, each its own start and joined at the start or while the
    game runs; the request's fields and what the host makes of them."""

    def test_the_request_carries_each_new_players_start_and_who_joins_while_it_runs(self):
        from lockstep.launcher import netplay
        text = 'CONTINUE|0|0123456789abcdef|Friday|players=4|starts=3:x4ep1_gamestart_fight,4:x4ep1_gamestart_terran1|open=4'
        r = netplay.parse_request(text)
        self.assertEqual((r.players, r.starts, r.open_slots, r.name),
                         (4, ((3, 'x4ep1_gamestart_fight'), (4, 'x4ep1_gamestart_terran1')), (4,), 'Friday'))
        self.assertEqual(netplay.request_text(r), text)
        self.assertIn('open=4', netplay.describe(r))
        self.assertIsNone(netplay.parse_request('CONTINUE|0|0123456789abcdef|x|players=4|open=4,4'))       # a slot twice
        self.assertIsNone(netplay.parse_request('CONTINUE|0|0123456789abcdef|x|players=4|starts=3:a_b,3:c_d'))
        self.assertEqual(netplay.parse_request('CONTINUE|0|0123456789abcdef|x|open=1').open_slots, ())   # player 1: no key

    def test_the_plan_of_the_new_players(self):
        from lockstep.launcher import nethost, netplay
        saved = {'players': 2, 'mode': 'coop'}
        r = netplay.parse_request('CONTINUE|0|0123456789abcdef|x|players=4|start=x4ep1_gamestart_fight|starts=4:x4ep1_gamestart_terran1|open=3,4')
        plan = nethost.continue_plan(saved, r)
        self.assertEqual(plan['starts'], {3: 'x4ep1_gamestart_fight', 4: 'x4ep1_gamestart_terran1'})
        self.assertEqual(plan['new_start'], {3: 'x4ep1_gamestart_fight', 4: 'x4ep1_gamestart_terran1'})
        self.assertEqual((plan['open'], plan['note']), ((3, 4), ''))
        one = nethost.continue_plan(saved, netplay.parse_request('CONTINUE|0|0123456789abcdef|x|players=3'))
        self.assertEqual((one['new_start'], one['starts'], one['open']), (None, {3: None}, ()))
        # 11 Dec: returning players may be drop-in places too, with or without new players; never player 1
        back = nethost.continue_plan(saved, netplay.parse_request('CONTINUE|0|0123456789abcdef|x|open=2'), returning=True)
        self.assertEqual((back['players'], back['open'], back['starts']), (2, (2,), {}))
        both = nethost.continue_plan(saved, netplay.parse_request('CONTINUE|0|0123456789abcdef|x|players=3|open=2,3'),
                                     returning=True)
        self.assertEqual(both['open'], (2, 3))
        # the round after a restart (returning False): the game's shape only, a returning player loads with everyone
        self.assertEqual(nethost.continue_plan(saved, netplay.parse_request('CONTINUE|0|0123456789abcdef|x|open=2'))['open'], ())
        for why in ('host', 'lan'):   # asked to join while it runs, but this game cannot: with everyone, and the line says why
            plan = nethost.continue_plan(saved, r, False, why)
            self.assertEqual(plan['open'], ())
            self.assertIn('New players join at the start, with everyone', plan['note'])

    def test_the_new_players_slots_as_the_lobby_shows_them(self):
        from lockstep.launcher import nethost, netplay
        with tempfile.TemporaryDirectory() as d:
            files = continued_files(Path(d), 4, [3, 4], opened=(4,), starts={4: 'x4ep1_gamestart_terran1'})
            rows = nethost.new_slot_rows(files)
            self.assertEqual(rows, {3: {'start': BASE, 'open': False}, 4: {'start': 'x4ep1_gamestart_terran1', 'open': True}})
            info = netplay.slot_info({'1': 'Ana', '2': 'Ben'}, (), 4, rows)
            self.assertEqual(info, [{'slot': 1, 'last': 'Ana', 'new': False}, {'slot': 2, 'last': 'Ben', 'new': False},
                                    {'slot': 3, 'last': '', 'new': True, 'start': BASE},
                                    {'slot': 4, 'last': '', 'new': True, 'start': 'x4ep1_gamestart_terran1', 'open': True}])
            # a joiner: an older master names nobody; its own copy of the session still shows the new places
            self.assertEqual(netplay.merged_slot_info([], rows, 4), info[2:])
            self.assertEqual(nethost.new_slot_rows(tn.fakes.make_session(Path(d) / 'plain', 2)), {})

    def test_the_kit_takes_drop_in_places_of_new_players_only(self):
        from lockstep.launcher import netkit
        with tempfile.TemporaryDirectory() as d:
            root = Path(d)
            save = root / 's.xml.gz'
            save.write_bytes(b'save')
            (root / 'gate.dll').write_bytes(b'dll')
            kit = tm.mock.Mock(gate_dll=root / 'gate.dll', sessions=root / 'sessions')
            asked = []

            def prepare(o, log):
                asked.append((o.players, o.new_start, o.open))
                raise milestone.ContinueError('stop here')
            with tm.mock.patch.object(netkit, 'milestone_players', lambda *_: 2):
                with self.assertRaisesRegex(netkit.KitError, 'stop here'):
                    netkit.milestone_session(kit, save, 4, (4,), prepare=prepare, log=lambda *_: None,
                                             new_start={3: 'x4ep1_gamestart_fight'})
                self.assertEqual(asked, [(4, {3: 'x4ep1_gamestart_fight'}, (4,))])
                with self.assertRaisesRegex(netkit.KitError, 'drop-in places 2..4 only'):   # player 1: never
                    netkit.milestone_session(kit, save, 4, (1,), prepare=prepare, log=lambda *_: None)
                # 11 Dec: a returning player's slot (2) may be a drop-in place, with or without new players
                with self.assertRaisesRegex(netkit.KitError, 'stop here'):
                    netkit.milestone_session(kit, save, 2, (2,), prepare=prepare, log=lambda *_: None)
                self.assertEqual(asked[-1], (None, None, (2,)))
            keys = {netkit.milestone_key(kit, save, players=4), netkit.milestone_key(kit, save, players=4, open_slots=(4,)),
                    netkit.milestone_key(kit, save, players=4, new_start={3: 'x4ep1_gamestart_fight'}),
                    netkit.milestone_key(kit, save, players=4, new_start={4: 'x4ep1_gamestart_fight'})}
            self.assertEqual(len(keys), 4)

    def test_x4ls_host_continue_with_each_start_and_drop_in_places(self):
        from lockstep.launcher import netcli
        import argparse
        args = argparse.Namespace(continue_save='0123456789abcdef', public=False, name='Fri', continue_slot=0, players=4,
                                  continue_new_start='3=x4ep1_gamestart_fight,4=x4ep1_gamestart_terran1', continue_open='4')
        self.assertEqual(netcli.host_request(args), 'CONTINUE|0|0123456789abcdef|Fri|players=4'
                         '|starts=3:x4ep1_gamestart_fight,4:x4ep1_gamestart_terran1|open=4')
        args.continue_open = '4,4'
        with self.assertRaises(SystemExit):
            netcli.host_request(args)

    def test_a_drop_in_place_is_never_a_stand_in(self):
        from lockstep.launcher import nethost
        rows = [{'slot': 1, 'host': True, 'ready': True}]
        self.assertEqual(nethost.missing_slots(rows, 4, (4,)), (2, 3))
        self.assertEqual(nethost.missing_slots(rows, 4), (2, 3, 4))


class ContinueOpenHostTests(tn.FlowCase):
    """The host continues a two-player save with two new players, one joining while the game runs (add-player 3)."""

    def setUp(self):   # drop-in places: off in 0.27.0 (netplay.DROP_IN_JOINS), tested switched on
        super().setUp()
        drop_in = tm.mock.patch.object(tn.netplay, 'DROP_IN_JOINS', True)
        drop_in.start()
        self.addCleanup(drop_in.stop)

    continuing = tn.ContinuedByAnyPlayer.continuing

    def test_player_1_hosts_new_players_who_join_while_it_runs(self):
        master = tn.fakes.FakeMaster()
        host, save_id = self.continuing('ana', tn.fakes.network(master, tn.fakes.FakeNat(reachable=False)), 'Ana', 1)
        files = continued_files(self.root / 'host-open', 4, [3, 4], opened=(4,), starts={4: 'x4ep1_gamestart_terran1'})
        asked = []

        def made(saved, progress, cancelled, players=None, new_start=None, open_slots=()):
            asked.append((players, new_start, open_slots))
            return files
        host.backend.continue_session = made
        host.request(f'CONTINUE|0|{save_id}||players=4|starts=4:x4ep1_gamestart_terran1|open=4')
        self.wait_phase(host, 'hosting')
        self.assertEqual(asked, [(4, {4: 'x4ep1_gamestart_terran1'}, (4,))])
        created = master.called('create_game')[-1][2]
        self.assertEqual((created['open_slots'], created['want'], created['direct']), ((4,), 'auto', None))   # not reached: its relay
        lines = ' '.join(host.state.lines)
        self.assertIn('Not here yet: player 2 (Tobi), back with the code; new player 3 before the start and new player 4 '
                      'while the game runs: anyone new, with the code.', lines)
        self.assertIn('Start plays without them: their own places stay open', lines)   # the relay cannot park one beside
        self.assertTrue(self.fields(host).get('can_start'))                            # drop-in places: they are open too
        info = {row['slot']: row for row in self.fields(host)['slot_info']}
        self.assertEqual((info[4]['start'], info[4]['open'], info[2]['last']), ('x4ep1_gamestart_terran1', True, 'Tobi'))

    def test_a_server_that_takes_nobody_late_gets_the_new_players_at_the_start(self):
        """It refused each of them at the join (netplay.late_over_old_server): 26 Dec."""
        master = tn.fakes.FakeMaster()
        master.lane_bytes = 0
        host, save_id = self.continuing('ana', tn.fakes.network(master, tn.fakes.FakeNat(reachable=False)), 'Ana', 1)
        files = continued_files(self.root / 'host-old-server', 3, [3])
        asked = []

        def made(saved, progress, cancelled, players=None, new_start=None, open_slots=()):
            asked.append(open_slots)
            return files
        host.backend.continue_session = made
        host.request(f'CONTINUE|0|{save_id}||players=3|open=3')
        self.wait_phase(host, 'hosting')
        self.assertEqual(asked, [()])
        self.assertIn('Everyone joins at the start', self.fields(host)['notice']['text'])
        self.assertIn('new player 3 before the start: anyone new, with the code.', ' '.join(host.state.lines))

    def test_player_2_as_host_gets_the_new_players_at_the_start_and_is_told_why(self):
        master = tn.fakes.FakeMaster()
        host, save_id = self.continuing('tobi', tn.fakes.network(master, tn.fakes.FakeNat(reachable=False)), 'Tobi', 2)
        files = continued_files(self.root / 'host-at-start', 3, [3])
        asked = []

        def made(saved, progress, cancelled, players=None, new_start=None, open_slots=()):
            asked.append(open_slots)
            return files
        host.backend.continue_session = made
        host.request(f'CONTINUE|0|{save_id}||players=3|open=3')
        self.wait_phase(host, 'hosting')
        self.assertEqual(asked, [()])
        self.assertIn('need player 1 of this game as the host', self.fields(host)['notice']['text'])
        self.assertIn('new player 3 before the start: anyone new, with the code.', ' '.join(host.state.lines))


class ReturningDropInTests(tn.FlowCase):
    """11 Dec (flexible player count): a returning player who is not there can be a drop-in place of the continued game:
    absent at the start, it hot-joins later (here on the host's own relay: no server)."""

    def setUp(self):   # drop-in places: off in 0.27.0 (netplay.DROP_IN_JOINS), tested switched on
        super().setUp()
        drop_in = tm.mock.patch.object(tn.netplay, 'DROP_IN_JOINS', True)
        drop_in.start()
        self.addCleanup(drop_in.stop)

    continuing = tn.ContinuedByAnyPlayer.continuing

    def test_player_1_continues_without_player_2_who_joins_later(self):
        host, save_id = self.continuing('ana', tn.fakes.network(tn.fakes.FakeMaster(reachable=False)), 'Ana', 1)
        files = tn.fakes.make_session(self.root / 'back', 2, open_slots=(2,))
        asked = []

        def made(saved, progress, cancelled, players=None, new_start=None, open_slots=()):
            asked.append((players, open_slots))
            return files
        host.backend.continue_session = made
        host.request(f'CONTINUE|0|{save_id}||open=2')
        self.wait_phase(host, 'hosting')
        self.assertEqual(asked, [(2, (2,))])   # the save's own count, slot 2 a drop-in place
        self.assertIn('1 drop-in slot', ' '.join(host.state.lines))
        self.assertTrue(self.fields(host).get('can_start'), host.state.lines)   # the host alone is the common load
        host.request('START')
        start = host.take_start(timeout=self.WAIT_S)
        self.assertIsNotNone(start, host.state.lines)
        self.assertEqual((start.mode, start.open_slots, start.stand_in), ('lan', (2,), ()))   # not parked: open

    def hosting(self, name, net, request, refuse=False, players=2, names=None, url=None):
        """Ana hosts her game with a drop-in place nobody chose (a new game's empty one); what the sessions were asked with."""
        host, save_id = self.continuing(name, net, 'Ana', 1, players=players, names=names)
        asked, made_files = [], []

        def made(saved, progress, cancelled, players=None, new_start=None, open_slots=()):
            asked.append((players, open_slots))
            if refuse and len(asked) > 1:
                raise tn.netkit.KitError('no game data')
            made_files.append(tn.fakes.make_session(self.root / f'{name}-{len(asked)}', players or saved['players'], save=b'SAVE-%d' % len(asked), open_slots=open_slots))
            return made_files[-1]
        host.backend.continue_session = made
        if url:
            host.config.master_url = url
        host.request(request.format(save_id))
        self.wait_phase(host, 'hosting')
        return host, asked, made_files

    def starts_without(self, net, by_itself):
        # 25 Dec (reading): two of three places taken, one player gone, the host presses Resync: Start and the 90 s both waited
        # for that player for good
        host, asked, files = self.hosting('two', net, 'CONTINUE|0|{}||players=3|open=3')
        self.assertTrue(self.fields(host).get('can_start'), host.state.lines)
        self.assertIn('Start plays without them: their own places stay open', ' '.join(host.state.lines))
        if by_itself:
            host.config.start_after = 1
        else:
            host.request('START')
        start = host.take_start(timeout=self.WAIT_S)
        self.assertIsNotNone(start, (host.state.lines, host.logs[-6:]))
        self.assertEqual(asked, [(3, (3,)), (3, (2, 3))])
        self.assertEqual((start.open_slots, start.stand_in, start.overlay), ((2, 3), (), files[1].overlay))
        self.assertTrue(any('starts without player(s) 2: ' in line for line in host.logs), host.logs[-8:])
        self.assertFalse([line for line in host.logs if 'Tobi' in line])   # the log goes into reports; the page names him

    def test_a_game_with_an_open_place_starts_without_a_missing_player_by_the_hosts_start(self):
        self.starts_without(tn.fakes.network(tn.fakes.FakeMaster(), tn.fakes.FakeNat(reachable=False)), False)

    def test_a_game_with_an_open_place_starts_without_a_missing_player_by_itself(self):
        self.starts_without(tn.fakes.network(tn.fakes.FakeMaster(), tn.fakes.FakeNat(reachable=False)), True)

    def test_a_game_with_an_open_place_on_this_pcs_relay_starts_by_the_hosts_start(self):
        self.starts_without(tn.fakes.network(tn.fakes.FakeMaster(reachable=False)), False)

    def test_a_game_with_an_open_place_on_this_pcs_relay_starts_by_itself(self):
        self.starts_without(tn.fakes.network(tn.fakes.FakeMaster(reachable=False)), True)

    def test_a_host_whose_line_changes_its_address_plays_alone_and_is_not_told_that_they_come_later(self):
        from lockstep.launcher import nethost
        net = tn.fakes.network(tn.fakes.FakeMaster(), tn.fakes.FakeNat(reachable=False))
        with mock.patch.object(nethost.HostJob, 'line_beside', lambda job, master: lambda: True):
            host, asked, _ = self.hosting('line', net, 'CONTINUE|0|{}||players=3|open=3')
            self.assertTrue(tn.fakes.wait_for(lambda: nethost.OPEN_STAYS_EMPTY in host.state.lines, self.WAIT_S), host.state.lines)
            host.request('START')
            start = host.take_start(timeout=self.WAIT_S)
        self.assertIsNotNone(start, (host.state.lines, host.logs[-6:]))
        self.assertEqual((asked, start.mode, start.open_slots, start.stand_in), ([(3, (3,)), (3, (2, 3))], 'lan', (2, 3), ()))
        self.assertFalse([line for line in host.logs if 'open while it runs' in line])

    def test_a_server_that_brings_nobody_into_a_running_game_is_said_before_the_start(self):
        from lockstep.launcher import nethost
        shown = {'continued': True, 'open': (3,), 'code': 'K7Q-X3F', 'public': False, 'players_max': 3, 'network': {'mode': 'relay'}, 'names': {}}
        rows = [{'slot': 1, 'ready': True, 'host': True}]
        for late, words in ((False, nethost.OPEN_NOT_LATER), (True, nethost.OPEN_COMES_LATER), (None, nethost.OPEN_COMES_LATER)):
            with self.subTest(late):
                self.assertEqual(nethost.continued_open_lines({**shown, 'late_joins': late}, rows, False)[-1], words)
        for words in (nethost.OPEN_NOT_LATER, nethost.OPEN_STAYS_EMPTY, nethost.OPEN_COMES_LATER, nethost.LINE_CHOSEN_OPEN):
            self.assertLessEqual(len(words), tn.netplay.LINE_MAX_CHARS)

    def test_with_friends_here_and_such_a_line_no_place_is_opened(self):
        from lockstep.launcher import nethost
        job = mock.Mock(own_slot=lambda: 1, saved=object())
        game = {'continued': True, 'open': (4,), 'line_changes': True}
        ask = lambda **more: nethost.HostJob.places_to_open(job, {**game, **more}, [2], True, [{'slot': 3}])   # noqa: E731
        self.assertEqual((ask(), ask(line_changes=False)), ((), (2,)))   # the server's relay would not hear this host's X4
        rows = [{'slot': 1, 'ready': True, 'host': True}, {'slot': 3, 'ready': True, 'host': False}]
        shown = {**game, 'code': 'K7Q-X3F', 'public': False, 'players_max': 4, 'network': {'mode': 'relay'}, 'names': {}}
        self.assertIn(nethost.LINE_CHOSEN_OPEN, nethost.continued_open_lines(shown, rows, False))

    def test_who_is_there_fetches_the_session_with_the_open_places(self):
        master = tn.fakes.FakeMaster()
        host, asked, files = self.hosting('three', tn.fakes.network(master, tn.fakes.FakeNat(reachable=False)),
                                          'CONTINUE|0|{}||players=4|open=4', players=3, names={'1': 'Ana', '2': 'Tobi', '3': 'Mia'})
        joiner = self.flow('mia', tn.fakes.network(master))
        joiner.backend.chat_name = lambda: 'Mia'
        joiner.request('JOINCODE|k7qx3fna')
        self.assertTrue(tn.fakes.wait_for(lambda: self.fields(host).get('can_start') is True   # Mia is there, ready: the host may start before
                                          and [row.get('ready') for row in self.fields(host)['players']] == [True, True],
                                          self.WAIT_S), host.state.lines)
        host.request('START')
        mine, theirs = host.take_start(timeout=self.WAIT_S), joiner.take_start(timeout=self.WAIT_S)
        self.assertIsNotNone(mine, (host.state.lines, host.logs[-6:]))
        self.assertIsNotNone(theirs, (joiner.state.lines, joiner.logs[-6:]))
        self.assertEqual((asked, mine.open_slots, mine.stand_in, theirs.slot), ([(4, (4,)), (4, (2, 4))], (2, 4), (), 3))

    def test_a_session_made_again_while_it_is_fetched_is_fetched_again(self):
        from lockstep.launcher import netjoin, netkit
        fetch, waited = netjoin.JoinJob.fetched_session, []

        def slow(job, master, game, files):
            if not waited:   # his first fetch begins with the list from before, and ends when the new session is there
                waited.append(tn.fakes.wait_for(lambda: self.game_files() not in ('', files[netkit.RECIPE]['sha256']), self.WAIT_S))
            return fetch(job, master, game, files)
        with mock.patch.object(netjoin.JoinJob, 'fetched_session', slow):
            self.test_a_returning_player_who_comes_while_their_place_is_opened_loads_the_continued_game_with_everybody()
        self.assertEqual(waited, [True])

    def test_who_comes_while_the_game_is_made_again_for_a_friends_own_start_fetches_that_one(self):
        # Tobi brings a start of his own: at the host's Start the session is made again with it, and Mia fetches the old one meanwhile
        import test_launcher_drop_in_places as places
        from lockstep.launcher import customstarts, nethost, netjoin, netkit
        url = places.DropInPlaces.server(self, late=True)
        net = lambda: places.DropInPlaces.net(self)   # noqa: E731
        host, asked, files = self.hosting('own', net(), 'CONTINUE|0|{}||players=3', players=3, names={'1': 'Ana', '2': 'Tobi', '3': 'Mia'}, url=url)
        game, code = next(iter(self.master.games.values())), self.fields(host)['code']
        began, go, waited, fetch = threading.Event(), threading.Event(), [], netjoin.JoinJob.fetched_session

        def again(saved, progress, cancelled, slot_starts=None, **_):
            began.set()
            go.wait(self.WAIT_S)
            asked.append(slot_starts)
            files.append(tn.fakes.make_session(self.root / 'own-start', 3, save=b'SAVE-OWN'))
            return files[-1]

        def slow(job, master, listed_game, listed):
            if job.flow.backend.chat_name() == 'Mia' and not waited:
                old = listed[netkit.RECIPE]['sha256']
                go.set()
                waited.append(tn.fakes.wait_for(lambda: self.game_files() not in ('', old), self.WAIT_S))
            return fetch(job, master, listed_game, listed)
        pick = customstarts.pick_card('eod_lostfish')
        with mock.patch.object(nethost.HostJob, 'pick_allowed', lambda job: {'eod_lostfish': 'Lost fish'}), \
                mock.patch.object(netjoin.JoinJob, 'own_card', lambda job: pick if job.flow.backend.chat_name() == 'Tobi' else None), \
                mock.patch.object(netjoin.JoinJob, 'fetched_session', slow):
            flows = {}
            for name in ('Tobi', 'Mia'):
                flows[name] = flow = self.flow(name.lower(), net(), master_url=url)
                flow.backend.chat_name = lambda name=name: name
                if name == 'Mia':
                    host.backend.continue_session = again
                    host.request('START')
                    self.assertTrue(began.wait(self.WAIT_S), host.logs[-8:])
                flow.request('JOINCODE|' + code)
                if name == 'Tobi':
                    self.assertTrue(tn.fakes.wait_for(lambda: 2 in game.players and game.players[2].ready and self.fields(host).get('can_start'),
                                                      self.WAIT_S), (flow.logs[-6:], host.logs[-6:]))
            starts = [flow.take_start(timeout=self.WAIT_S) for flow in (host, flows['Tobi'], flows['Mia'])]
        why = '\n'.join(['', *(f'{n}: {line}' for n, flow in enumerate((host, *flows.values()), 1) for line in (*flow.state.lines, *flow.logs[-14:]))])
        self.assertNotIn(None, starts, why)
        self.assertEqual((asked[1:], waited), ([{2: 'eod_lostfish'}], [True]), why)
        self.assertEqual(([one.slot for one in starts[1:]], starts[0].stand_in), ([2, 3], ()), why)
        self.assertEqual(sum('the host made the session again while it was fetched here' in line for line in flows['Mia'].logs), 1, why)

    def game_files(self):
        from lockstep.launcher import netkit
        stored = next(iter(self.master.games.values())).files.get(netkit.RECIPE)
        return stored.sha256 if stored is not None else ''

    def test_a_returning_player_who_comes_while_their_place_is_opened_loads_the_continued_game_with_everybody(self):
        # the real server starts no game that names a place somebody sits on, and a new game must never be made of it
        import test_launcher_drop_in_places as places
        url = places.DropInPlaces.server(self, late=True)
        net = lambda: places.DropInPlaces.net(self)   # noqa: E731
        host, asked, _ = self.hosting('behind', net(), 'CONTINUE|0|{}||players=3|open=3', url=url)
        host.backend.host_session = mock.Mock(side_effect=AssertionError('a new game'))
        made, began, go = host.backend.continue_session, threading.Event(), threading.Event()

        def slow(*args, **kw):
            began.set()
            go.wait(self.WAIT_S)
            return made(*args, **kw)
        host.backend.continue_session = slow
        code = self.fields(host)['code']
        host.request('START')
        self.assertTrue(began.wait(self.WAIT_S), host.logs[-8:])
        back = self.flow('tobi', net(), master_url=url)
        back.backend.chat_name = lambda: 'Tobi'
        back.request('JOINCODE|' + code)
        game = next(iter(self.master.games.values()))
        self.assertTrue(tn.fakes.wait_for(lambda: len(game.players) == 2, self.WAIT_S), back.logs[-6:])
        go.set()
        mine, theirs = host.take_start(timeout=self.WAIT_S), back.take_start(timeout=self.WAIT_S)
        why = '\n'.join(['', *(f'{who}: {line}' for who, flow in (('host', host), ('back', back)) for line in (*flow.state.lines, *flow.logs[-14:]))])
        self.assertIsNotNone(mine, why)
        self.assertIsNotNone(theirs, why)
        self.assertEqual(asked, [(3, (3,)), (3, (2, 3)), (3, (3,))])
        self.assertEqual((mine.open_slots, mine.stand_in, theirs.slot, getattr(theirs, 'late', False), game.open_slots),
                         ((3,), (), 2, False, (3,)))

    def test_somebody_on_the_place_the_host_chose_does_not_hold_the_start_up(self):
        import test_launcher_drop_in_places as places
        from lockstep.launcher import nethost
        url = places.DropInPlaces.server(self, late=True)
        host, asked, _ = self.hosting('chosen', places.DropInPlaces.net(self), 'CONTINUE|0|{}||players=3|open=3', url=url)
        game = next(iter(self.master.games.values()))
        flows = {}
        for slot, name in ((2, 'Tobi'), (3, 'Mia')):   # everybody is back, so the new player gets the place for later
            flows[slot] = flow = self.flow(name.lower(), places.DropInPlaces.net(self), master_url=url)
            flow.backend.chat_name = lambda name=name: name
            flow.request('JOINCODE|' + self.fields(host)['code'])
            self.assertTrue(tn.fakes.wait_for(lambda: slot in game.players and game.players[slot].ready, self.WAIT_S), (flow.state.lines, flow.logs[-6:]))
            self.assertTrue(tn.fakes.wait_for(lambda: nethost.OPEN_COMES_LATER not in host.state.lines, self.WAIT_S), host.state.lines)
        flows[2].request('LEAVE')
        self.assertTrue(tn.fakes.wait_for(lambda: sorted(game.players) == [1, 3], self.WAIT_S), flows[2].logs[-6:])
        self.assertTrue(tn.fakes.wait_for(lambda: nethost.OPEN_COMES_LATER in host.state.lines, self.WAIT_S), host.state.lines)
        host.request('START')
        start = host.take_start(timeout=self.WAIT_S)
        self.assertIsNotNone(start, (host.state.lines, host.logs[-10:]))
        self.assertEqual((asked, start.open_slots, game.open_slots), ([(3, (3,)), (3, (2, 3))], (2, 3), (2, 3)))

    def test_places_that_cannot_be_opened_are_waited_for_as_before(self):
        host, asked, _ = self.hosting('refused', tn.fakes.network(tn.fakes.FakeMaster(reachable=False)), 'CONTINUE|0|{}||players=3|open=3',
                                      refuse=True)
        host.request('START')
        self.assertTrue(tn.fakes.wait_for(lambda: 'Start waits for every returning player' in ' '.join(host.state.lines), self.WAIT_S), host.state.lines)
        self.assertFalse(self.fields(host).get('can_start'))
        self.assertEqual(asked, [(3, (3,)), (3, (2, 3))])   # tried once
        self.assertIsNone(host.take_start(timeout=1))

    def test_a_save_only_its_host_played_goes_on_with_its_places_open(self):
        """27 Dec: a game of 3 places nobody came to was asked for as a game of 1 player, which no session takes (2..8)."""
        host, save_id = self.continuing('eva', tn.fakes.network(tn.fakes.FakeMaster(reachable=False)), 'Ana', 1, players=3, names={'1': 'Ana'})
        sidecar = next((self.root / 'eva').rglob('mine-t9000.json'))
        data = json.loads(sidecar.read_text())
        data['recipe']['open'] = [2, 3]
        data['slots'] = {'1': {'player': '01', 'ship': '02'}, **{k: {'player': None, 'ship': f'0{k}'} for k in '23'}}
        sidecar.write_text(json.dumps(data))
        files, asked = tn.fakes.make_session(self.root / 'alone', 3, open_slots=(2, 3)), []

        def made(saved, progress, cancelled, players=None, new_start=None, open_slots=()):
            asked.append((saved['players'], players, open_slots))
            return files
        host.backend.continue_session = made
        host.request(f'CONTINUE|0|{save_id}|')
        self.wait_phase(host, 'hosting')
        self.assertEqual(asked, [(1, 3, (2, 3))])
        self.assertTrue(self.fields(host).get('can_start'), host.state.lines)

    def test_x4ls_host_continue_opens_a_returning_players_slot(self):
        from lockstep.launcher import netcli
        import argparse
        args = argparse.Namespace(continue_save='0123456789abcdef', public=False, name='Fri', continue_slot=0, players=0,
                                  continue_new_start='', continue_open='2')
        self.assertEqual(netcli.host_request(args), 'CONTINUE|0|0123456789abcdef|Fri|open=2')


class JoinerSideTests(unittest.TestCase):
    """A joiner of a continued game with new players (add-player 3): its lines, a full game, a returning player's place."""

    def test_the_lines_of_a_new_player(self):
        from lockstep.launcher import netjoin
        flow = tm.mock.Mock(host_starts=tm.mock.Mock(rows=[{'id': 'x4ep1_gamestart_terran1', 'label': 'Terran Cadet'}]))
        game = {'slot': 4, 'new_rows': {3: {'start': BASE, 'open': False}, 4: {'start': 'x4ep1_gamestart_terran1', 'open': True}}}
        self.assertIn('You are a new player of this game, starting with Terran Cadet. You join it while it runs',
                      netjoin.late_line(game, flow))
        self.assertEqual(netjoin.new_player_lines(game, flow), [])   # a drop-in place: late_line says it
        game['slot'] = 3
        self.assertEqual(netjoin.new_player_lines(game, flow), ['You are a new player of this game, starting with discover.'])
        game['slot'] = 2
        self.assertEqual(netjoin.new_player_lines(game, flow), [])

    def test_no_place_left_is_said_plainly(self):
        from lockstep.launcher import netjoin
        started = tm.mock.Mock(code='started', status=409)
        started.__str__ = lambda self: 'the game has started and takes no more players'
        # Lobby joins only (netplay.DROP_IN_JOINS off): one line, no hint at places that join while it runs
        with tm.mock.patch.object(tn.netplay, 'DROP_IN_JOINS', False):
            self.assertEqual(netjoin.joined_full_line(started), (tn.netplay.STARTED_LINE,))
        with tm.mock.patch.object(tn.netplay, 'DROP_IN_JOINS', True):
            line, hint = netjoin.joined_full_line(started)
        self.assertEqual(line, 'This game is running and takes no new players.')
        # A player who left this game meets the same refusal (25 Dec): the hint names what brings them back
        self.assertIn('Ask the host to press Resync, then join again', hint)
        self.assertIn('own place back', hint)
        full = tm.mock.Mock(code='full', status=409)
        self.assertIn('Every place in this game is taken', netjoin.joined_full_line(full)[0])
        # both say the host's way, in the words of the Continue page; behind it, where somebody may have left, the Resync
        self.assertEqual(netjoin.joined_full_line(full)[1], netjoin.MORE_PLAYERS_WAY)
        self.assertTrue(hint.endswith(' For somebody new: ' + netjoin.MORE_PLAYERS_WAY), hint)
        self.assertIn('choose more under Players', hint)
        self.assertIsNone(netjoin.joined_full_line(tm.mock.Mock(code='forbidden', status=403)))

    def test_a_new_player_on_a_returning_players_place_waits_for_a_new_place(self):
        from lockstep.launcher import netjoin, netplay
        job = netjoin.JoinJob.__new__(netjoin.JoinJob)
        tries, shown = [], []
        job.flow = tm.mock.Mock()
        job.show = lambda *lines, **_: shown.append(lines[1])
        job.sleep = lambda s: None

        def files(code, game_id, listed):
            tries.append(1)
            if len(tries) < 3:
                raise netjoin.PlaceTaken("This place is player 2's", 'Join again')
            raise netplay.Cancelled()   # the third try gets its place: the test ends there
        job.master_files = files
        with self.assertRaises(netplay.Cancelled):
            job.join_master(code='X4-ABC')
        self.assertEqual(len(tries), 3)
        self.assertIn("Waiting for a new player's place", shown[0])
        with tm.mock.patch.object(netjoin, 'PLACE_WAIT_S', 0):
            tries.clear()
            with self.assertRaisesRegex(netplay.JobFailed, "player 2's"):
                job.join_master(code='X4-ABC')

    def test_the_status_window_says_what_a_join_into_the_running_game_does(self):
        from lockstep.launcher import progress
        with tempfile.TemporaryDirectory() as d:
            feed = progress.Feed(Path(d) / 'progress.json', log=lambda *_: None, launch=False)
            try:
                feed.begin('join')
                feed.phase('session', ['You are player 3 of 3, joined while it runs.'], {'late': True})
                self.assertEqual(feed.tracker.step, 'loading')
                self.assertEqual(feed.tracker.details.get('loading'), progress.LATE_LOADING)
                self.assertIn('The others play on meanwhile', progress.LATE_LOADING)
            finally:
                feed.stopped.set()
