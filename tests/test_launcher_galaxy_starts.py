"""A game mod's own starts (docs/MODS.md "The mod's own starts"): the host's alone (galaxy starts). Slot 1 is the start
as X4 makes it (fleets, stations, crews: never copied), slots 2..N take a start of the base game (new-session --start
K=<it> --omit K=world). The hosted-start table (hoststarts.py), the pairing for the session tools (netkit), the HOST
request's others field, Flow.host_start, the new players of a continued game (milestone.game_start_for_new). Synthetic
catalogs with a stand-in mod; no X4 runs here."""
import json
import os
from pathlib import Path
import sys
import tempfile
from types import SimpleNamespace
import unittest
from unittest import mock

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / 'src'))
sys.path.insert(0, str(ROOT / 'tools/dev'))
sys.path.insert(0, str(Path(__file__).resolve().parent))
from lockstep.launcher import hoststarts, milestone, mods, netkit, netplay  # noqa: E402
import native_gate_gamestarts as gamestarts  # noqa: E402
import native_gate_session_start as session_start  # noqa: E402
import test_native_gate_session_start as stock  # noqa: E402

MOD = 'ws_123'
# A stand-in mod's gamestarts diff (own text): a start with a fleet, a crew and a sector without a zone (as After the
# Fall's three), and one that begins docked (the capture's docked form: not offered for hosting yet).
MOD_DIFF = '''<?xml version="1.0" encoding="utf-8"?>
<diff>
 <add sel="/gamestarts">
  <gamestart id="mod_fleet_start" group="1" name="{1021,500}">
   <location galaxy="xu_ep2_universe_macro" sector="cluster_90_sector001_macro"/>
   <player macro="character_tst_macro" money="5000">
    <ship macro="ship_tst_l_carrier_01_a_macro">
     <loadout><crew><person macro="person_tst_macro"/></crew></loadout>
     <people ref="crew_tst"/>
    </ship>
    <property><ship macro="ship_tst_m_frigate_01_a_macro"/></property>
    <knownspace/>
   </player>
  </gamestart>
  <gamestart id="mod_docked_start" group="1">
   <location galaxy="xu_ep2_universe_macro" zone="zone001_cluster_92_sector001_macro" station="station_tst_macro" room="room_tst_macro"/>
   <player macro="character_tst_macro" money="1"><ship macro="ship_tst_s_scout_01_a_macro"/></player>
  </gamestart>
 </add>
</diff>
'''
BASE_ROWS = ['alpha_start', 'beta_start', 'war_start', 'gamma_start']
BASE_DLCS = {'gamma_start': 'ego_dlc_split'}   # the start that needs a DLC pack (hoststarts.table)


def mod_catalog(directory, extra=(MOD,)):
    libraries, scripts = stock.stock_tree(directory)
    (libraries / MOD / 'libraries').mkdir(parents=True)
    (libraries / MOD / 'libraries' / 'gamestarts.xml').write_text(MOD_DIFF, encoding='utf-8')
    return gamestarts.Catalog(libraries, scripts, extra)


def active(folder=MOD):
    """X4LS_GAME_MODS naming one mod (its folder name in the views)."""
    data = [{'folder': folder, 'path': 'C:/mods/' + folder, 'id': folder, 'name': 'Stand-in', 'version': '1',
             'sha256': '0' * 64, 'workshop': '123', 'link': ''}]
    return mock.patch.dict(os.environ, {mods.ENV: json.dumps(data)})


class TableTests(unittest.TestCase):
    def setUp(self):
        patcher = mock.patch.dict(os.environ)
        patcher.start()
        self.addCleanup(patcher.stop)
        for name in (mods.ENV, netkit.PLAYERS_START_ENV):
            os.environ.pop(name, None)

    def test_the_mods_own_starts_come_from_the_mod(self):
        with tempfile.TemporaryDirectory() as d:
            cat = mod_catalog(d)
            origins = cat.origins()
            self.assertEqual(origins['mod_fleet_start'], MOD)
            self.assertEqual(origins['mod_docked_start'], MOD)
            self.assertEqual(origins['alpha_start'], 'base')
            self.assertEqual(origins['gamma_start'], 'base')   # a stock DLC's start is the base game's

    def test_what_refuses_a_fleet_start_is_its_copies_only(self):
        """OBSERVED with After the Fall's three starts (state mods-2): the base form is fine; the copies are not."""
        with tempfile.TemporaryDirectory() as d:
            rec = mod_catalog(d).record('mod_fleet_start')
            self.assertEqual(gamestarts.classify(rec)[0], 'b')
            self.assertIsNone(gamestarts.session_base_refusal(rec))
            self.assertIsNone(hoststarts.base_unproven(gamestarts, rec))
            self.assertIn('player property', gamestarts.per_player_refusal(rec, world=True))
            self.assertIn('loadout crew', gamestarts.per_player_refusal(rec, world=True))
            self.assertIn('sector centre', hoststarts.copy_unproven(gamestarts, rec))

    def test_without_the_mod_the_table_is_as_before(self):
        with tempfile.TemporaryDirectory() as d:
            rows, refused = hoststarts.table(stock.catalog_in(d))
            self.assertEqual([row['id'] for row in rows], BASE_ROWS)
            self.assertFalse([row for row in rows if set(row) - {'id', 'label', 'story', 'page', 'line', 'dlc'}])
            self.assertEqual({row['id']: row['dlc'] for row in rows if 'dlc' in row}, BASE_DLCS)
            self.assertEqual(sorted(refused), ['lesson_start', 'station_start', 'suit_start'])
        with tempfile.TemporaryDirectory() as d:   # the mod's catalog read, the mod not a game mod: no galaxy start
            rows, refused = hoststarts.table(mod_catalog(d))
            self.assertEqual([row['id'] for row in rows], BASE_ROWS)
            self.assertIn('mod_fleet_start', refused)

    def test_a_game_mods_starts_are_the_hosts_alone(self):
        with tempfile.TemporaryDirectory() as d, active():
            cat = mod_catalog(d)
            for mode in ('coop', 'factions'):
                rows, refused = hoststarts.table(cat, {(1021, 500): 'The Fleet'}, mode)
                self.assertEqual([row['id'] for row in rows], BASE_ROWS + ['mod_fleet_start'])
                # near: the base start placed in the mod start's own sector (cluster_90): the others' default there
                why = rows[-1].pop('players_why')   # its crew and fleet entries are of no form a copy reads: greyed for the others
                self.assertIn('parts this reader does not know', why)
                self.assertIn('new players cannot start with mod_fleet_start', rows[-1].pop('new_why'))   # nor at a Continue
                self.assertEqual(rows[-1], {'id': 'mod_fleet_start', 'label': 'The Fleet', 'story': False, 'galaxy': True,
                                            'mod': MOD, 'near': ['alpha_start'], 'page': 1021, 'line': 500})
                self.assertFalse([row for row in rows[:-1] if 'galaxy' in row or 'new_why' in row])   # the base rows as before
                self.assertIn("capture's docked form", refused['mod_docked_start'])
            with active('ws_999'):   # another mod is the game's: this one's starts are no galaxy starts
                rows, refused = hoststarts.table(cat)
                self.assertEqual([row['id'] for row in rows], BASE_ROWS)

    def test_the_other_players_start(self):
        rows = [{'id': 'a', 'story': False}, {'id': 'x4ep1_gamestart_discover', 'story': False},
                {'id': 't', 'story': True}, {'id': 'g', 'story': False, 'galaxy': True, 'mod': MOD}]
        self.assertEqual(hoststarts.players_default(rows)['id'], 'x4ep1_gamestart_discover')
        self.assertEqual(hoststarts.players_default(rows[:1] + rows[3:])['id'], 'a')
        self.assertIsNone(hoststarts.players_default(rows[3:]))
        self.assertEqual(hoststarts.players_start(rows, 'g'), (rows[3], rows[1]))
        self.assertEqual(hoststarts.players_start(rows, 'g', 't'), (rows[3], rows[2]))
        self.assertEqual(hoststarts.players_start(rows, 't', 'a'), (rows[2], None))   # no galaxy start: no others
        self.assertEqual(hoststarts.players_start(rows, 'nope'), (None, None))
        for wrong in ('g', 'nope'):   # a galaxy start is nobody's but the host's
            with self.subTest(others=wrong), self.assertRaises(ValueError):
                hoststarts.players_start(rows, 'g', wrong)

    def test_in_a_mods_galaxy_the_others_start_in_the_hosts_known_space(self):
        """After the Fall (atf-combo, 18 Dec): the Discover start's sector is the Xenon's in the mod's galaxy; a start
        placed in the mod start's own sector or its known space comes first, DEFAULT only without one."""
        rows = [{'id': 'a', 'story': False}, {'id': 'x4ep1_gamestart_discover', 'story': False}, {'id': 'b', 'story': False},
                {'id': 'g', 'story': False, 'galaxy': True, 'mod': MOD, 'near': ['gone', 'b', 'a']}]
        self.assertEqual(hoststarts.players_default(rows, rows[3])['id'], 'b')
        self.assertEqual(hoststarts.players_start(rows, 'g'), (rows[3], rows[2]))
        self.assertEqual(hoststarts.players_start(rows, 'g', 'a'), (rows[3], rows[0]))   # the host's own choice stands
        rows[3]['near'] = ['gone']
        self.assertEqual(hoststarts.players_default(rows, rows[3])['id'], 'x4ep1_gamestart_discover')

    def test_the_session_spec_of_a_galaxy_start(self):
        with tempfile.TemporaryDirectory() as d, active():
            cat = mod_catalog(d)
            spec = session_start.build_spec(cat, 'mod_fleet_start', 3, 'coop', {2: 'beta_start', 3: 'beta_start'},
                                            {2: 'world', 3: 'world'})
            self.assertEqual((spec['base_start'], spec['base_form'], spec['base_class']), ('mod_fleet_start', 'space', 'b'))
            self.assertEqual({k: v['gamestart'] for k, v in spec['slots'].items()}, {'2': 'beta_start', '3': 'beta_start'})
            with self.assertRaises(session_start.SessionError):   # a copy of it for a slot: refused, as before
                session_start.build_spec(cat, 'mod_fleet_start', 2, 'coop', {2: 'mod_fleet_start'}, {2: 'world'})


class SessionToolTests(unittest.TestCase):
    def setUp(self):
        patcher = mock.patch.dict(os.environ)
        patcher.start()
        self.addCleanup(patcher.stop)
        for name in (mods.ENV, netkit.PLAYERS_START_ENV, 'X4LS_SERVER_SLOT', netkit.SERVER_STARTS_ENV):
            os.environ.pop(name, None)
        self.kit = SimpleNamespace(gate_dll=None)

    def command(self, base, players=3, **options):
        return netkit.new_session_command(SimpleNamespace(gate_dll=Path('g.dll')), players, 'coop', base, Path('out'), **options)

    def test_the_pair_names_the_other_players_start(self):
        before = (netkit.host_session_key(self.kit, 3, 'coop', 'mod_fleet_start'), self.command('mod_fleet_start'))
        self.assertNotIn('--start', before[1])
        netkit.set_players_start('mod_fleet_start', 'x4ep1_gamestart_discover')
        self.assertEqual(netkit.players_start_of('mod_fleet_start'), 'x4ep1_gamestart_discover')
        self.assertEqual(netkit.host_session_key(self.kit, 3, 'coop', 'mod_fleet_start'),
                         'host-mod_fleet_start-3p-odiscover-coop-nogate-n')
        command = self.command('mod_fleet_start', story=True)
        self.assertEqual(command[command.index('--start'):command.index('--story')],
                         ['--start', '2=x4ep1_gamestart_discover', '--omit', '2=world',
                          '--start', '3=x4ep1_gamestart_discover', '--omit', '3=world'])
        self.assertEqual(command[command.index('--story') + 1], '2,3')
        # any other start ignores the pair: a prepared game of the default start keeps its key and command
        self.assertEqual(netkit.players_start_of('x4ep1_gamestart_discover'), '')
        self.assertEqual(netkit.host_session_key(self.kit, 2, 'coop', 'x4ep1_gamestart_discover'),
                         'host-x4ep1_gamestart_discover-2p-coop-nogate-n')
        self.assertNotIn('--start', self.command('x4ep1_gamestart_discover'))
        netkit.set_players_start()
        self.assertEqual((netkit.host_session_key(self.kit, 3, 'coop', 'mod_fleet_start'), self.command('mod_fleet_start')),
                         before)
        for text in ('mod_fleet_start', 'mod_fleet_start=', 'mod_fleet_start=Bad Start', '=x'):
            with self.subTest(text=text), mock.patch.dict(os.environ, {netkit.PLAYERS_START_ENV: text}):
                self.assertEqual(netkit.players_start_of('mod_fleet_start'), '')

    def test_drop_in_slots_take_the_other_players_start_too(self):
        netkit.set_players_start('mod_fleet_start', 'beta_start')
        command = self.command('mod_fleet_start', players=4, open_slots=(3, 4))
        self.assertEqual([command[i + 1] for i, part in enumerate(command) if part == '--start'],
                         ['2=beta_start', '3=beta_start', '4=beta_start'])

    def test_a_server_rigs_own_starts_stay(self):
        netkit.set_players_start('mod_fleet_start', 'beta_start')
        with mock.patch.dict(os.environ, {'X4LS_SERVER_SLOT': '1', netkit.SERVER_STARTS_ENV: '3=gamma_start'}):
            command = self.command('mod_fleet_start')
        self.assertEqual([command[i + 1] for i, part in enumerate(command) if part == '--start'],
                         ['3=gamma_start', '2=beta_start'])


# A total conversion's starts (the shape of SW Interworlds, own text): two galaxies of its own; in the first two starts in
# space with zones of the stock naming, in the second one start whose zone does not name its sector.
TC = 'ws_777'
TC_DIFF = '''<?xml version="1.0" encoding="utf-8"?>
<diff>
 <add sel="/gamestarts">
  <gamestart id="tc_trader" group="1" name="{1021,600}">
   <location galaxy="tc_galaxy_macro" zone="zone001_cluster_70_sector001_macro"><position x="10" y="0" z="20"/></location>
   <player macro="character_tst_macro" money="5000"><ship macro="ship_tst_s_scout_01_a_macro"/></player>
  </gamestart>
  <gamestart id="tc_pilot" group="1">
   <location galaxy="tc_galaxy_macro" zone="zone002_cluster_71_sector001_macro"/>
   <player macro="character_tst_macro" money="10"><ship macro="ship_tst_s_scout_01_a_macro"/></player>
  </gamestart>
  <gamestart id="tc_show" group="1">
   <location galaxy="tc_show_galaxy_macro" zone="tcs_zone001_showcase_macro"/>
   <player macro="character_tst_macro" money="10"><ship macro="ship_tst_s_scout_01_a_macro"/></player>
  </gamestart>
 </add>
</diff>
'''


def tc_catalog(directory):
    libraries, scripts = stock.stock_tree(directory)
    (libraries / TC / 'libraries').mkdir(parents=True)
    (libraries / TC / 'libraries' / 'gamestarts.xml').write_text(TC_DIFF, encoding='utf-8')
    return gamestarts.Catalog(libraries, scripts, (TC,))


class OtherGalaxyTests(unittest.TestCase):
    """The session's galaxy follows the host's start: a start of another galaxy can be hosted, its other players take
    starts of that same galaxy only, and nothing changes for the default galaxy."""

    def setUp(self):
        patcher = mock.patch.dict(os.environ)
        patcher.start()
        self.addCleanup(patcher.stop)
        for name in (mods.ENV, netkit.PLAYERS_START_ENV):
            os.environ.pop(name, None)

    def test_the_classifier_takes_the_starts_galaxy_as_the_sessions(self):
        with tempfile.TemporaryDirectory() as d:
            cat = tc_catalog(d)
            rec = cat.record('tc_trader')
            self.assertEqual(gamestarts.galaxy_of(rec), 'tc_galaxy_macro')
            self.assertEqual(gamestarts.galaxy_of(cat.record('alpha_start')), gamestarts.MAIN_GALAXY)
            self.assertEqual(gamestarts.classify(rec), ('a', []))
            self.assertIsNone(gamestarts.hostable(rec))
            self.assertIn("another galaxy than the host's", gamestarts.per_player_refusal(rec, world=True))
            self.assertIsNone(gamestarts.per_player_refusal(rec, world=True, galaxy='tc_galaxy_macro'))
            self.assertIn("another galaxy than the host's",
                          gamestarts.per_player_refusal(cat.record('alpha_start'), world=True, galaxy='tc_galaxy_macro'))
            self.assertEqual(gamestarts.classify(cat.record('lesson_start'))[0], '-')   # the tutorial's galaxy: refused as before

    def test_the_table_offers_them_with_their_galaxy(self):
        with tempfile.TemporaryDirectory() as d, active(TC):
            rows, refused = hoststarts.table(tc_catalog(d), {(1021, 600): 'Trader'})
            self.assertEqual([row['id'] for row in rows], BASE_ROWS + ['tc_trader', 'tc_pilot'])
            self.assertFalse([row for row in rows[:4] if set(row) - {'id', 'label', 'story', 'page', 'line', 'dlc'}])
            self.assertEqual({row['id']: row['dlc'] for row in rows if 'dlc' in row}, BASE_DLCS)
            self.assertEqual(rows[4], {'id': 'tc_trader', 'label': 'Trader', 'story': False, 'galaxy': True, 'mod': TC,
                                       'universe': 'tc_galaxy_macro', 'others': True, 'page': 1021, 'line': 600})
            self.assertIn('no start of its galaxy tc_show_galaxy_macro', refused['tc_show'])

    def test_the_other_players_take_a_start_of_that_galaxy(self):
        with tempfile.TemporaryDirectory() as d, active(TC):
            rows, _ = hoststarts.table(tc_catalog(d))
        trader, pilot = rows[4], rows[5]
        self.assertEqual(hoststarts.players_start(rows, 'tc_trader'), (trader, trader))   # its own start when it fits
        self.assertEqual(hoststarts.players_start(rows, 'tc_trader', 'tc_pilot'), (trader, pilot))
        with self.assertRaisesRegex(ValueError, "another galaxy than the host's"):
            hoststarts.players_start(rows, 'tc_trader', 'alpha_start')
        self.assertEqual(hoststarts.players_start(rows, 'alpha_start'), (rows[0], None))
        main = rows + [{'id': 'g', 'story': False, 'galaxy': True, 'mod': MOD}]
        self.assertEqual(hoststarts.players_start(main, 'g')[1]['id'], 'alpha_start')   # default galaxy: as before
        with self.assertRaises(ValueError):
            hoststarts.players_start(main, 'g', 'tc_pilot')

    def test_the_session_spec_of_a_start_of_another_galaxy(self):
        with tempfile.TemporaryDirectory() as d, active(TC):
            cat = tc_catalog(d)
            spec = session_start.build_spec(cat, 'tc_trader', 3, 'coop', {2: 'tc_pilot', 3: 'tc_trader'},
                                            {2: 'world', 3: 'world'})
            self.assertEqual({k: v['gamestart'] for k, v in spec['slots'].items()}, {'2': 'tc_pilot', '3': 'tc_trader'})
            with self.assertRaisesRegex(session_start.SessionError, "another galaxy than the host's"):
                session_start.build_spec(cat, 'tc_trader', 2, 'coop', {2: 'alpha_start'}, {2: 'world'})
            with self.assertRaisesRegex(session_start.SessionError, "another galaxy than the host's"):
                session_start.build_spec(cat, 'alpha_start', 2, 'coop', {2: 'tc_pilot'}, {2: 'world'})


class RequestTests(unittest.TestCase):
    def test_the_host_request_names_the_other_players_start(self):
        for text in ('HOST|0|2|Fleet night|eod_lostfish|others=x4ep1_gamestart_discover',
                     'HOST|0|2|Fleet night|eod_lostfish|others=x4ep1_gamestart_discover|company=own|seta=host',
                     'HOST|0|2|Fleet night|eod_lostfish|seta=host|others=x4ep1_gamestart_discover|company=own'):
            with self.subTest(text=text):
                request = netplay.parse_request(text)
                self.assertEqual((request.name, request.start, request.others), ('Fleet night', 'eod_lostfish',
                                                                                    'x4ep1_gamestart_discover'))
                self.assertIn('others=x4ep1_gamestart_discover', netplay.describe(request))
        request = netplay.parse_request('HOST|0|2|Fleet night|eod_lostfish')
        self.assertEqual((request.start, request.others), ('eod_lostfish', ''))
        self.assertNotIn('others', netplay.describe(request))
        request = netplay.parse_request('HOST|0|2|Fleet night|others=Not A Start')   # not a key field: part of the name
        self.assertEqual(request.others, '')


class ModRequestTests(unittest.TestCase):
    def test_one_mod_on_or_off_per_request(self):
        request = netplay.parse_request('MOD|ws_3306781107|on')
        self.assertEqual((request.kind, request.text, request.on), ('MOD', 'ws_3306781107', True))
        self.assertEqual(netplay.request_text(request), 'MOD|ws_3306781107|on')
        self.assertFalse(netplay.parse_request('MOD|SW Interworlds|off').on)
        for text in ('MOD|ws_1|maybe', 'MOD||on', 'MOD|../x|on', 'MOD|ws_1'):
            with self.subTest(text=text):
                self.assertIsNone(netplay.parse_request(text))
        self.assertEqual(netplay.mod_choice(['a', 'b'], 'c', True), ['a', 'b', 'c'])
        self.assertEqual(netplay.mod_choice(['a', 'b'], 'a', True), ['b', 'a'])
        self.assertEqual(netplay.mod_choice(['a', 'b'], 'a', False), ['b'])
        self.assertEqual(netplay.mod_choice([str(k) for k in range(32)], 'x', True), [str(k) for k in range(32)])
        # the page's request is short whatever the number of mods on (a spelled request carries 200 bytes at most)
        self.assertLess(len('MOD|' + 'm' * 80 + '|off'), 200)


class FlowTests(unittest.TestCase):
    ROWS = [{'id': 'x4ep1_gamestart_discover', 'story': False, 'default': True}, {'id': 'x4ep1_gamestart_terran1', 'story': True},
            {'id': 'eod_lostfish', 'story': False, 'galaxy': True, 'mod': 'ws_3306781107'}]

    def setUp(self):
        patcher = mock.patch.dict(os.environ)
        patcher.start()
        self.addCleanup(patcher.stop)
        os.environ.pop(netkit.PLAYERS_START_ENV, None)
        self.logs = []
        self.flow = SimpleNamespace(host_starts=SimpleNamespace(wait=lambda timeout: self.ROWS, refused={'eod_galaxy': 'why'}),
                                    default_start=lambda: 'x4ep1_gamestart_discover', log=self.logs.append)

    def host_start(self, *args):
        return netplay.Flow.host_start(self.flow, *args)

    def test_a_galaxy_start_names_its_other_players_start(self):
        self.assertEqual(self.host_start('eod_lostfish'), ('eod_lostfish', False))
        self.assertEqual(netkit.players_start_of('eod_lostfish'), 'x4ep1_gamestart_discover')
        self.assertIn('the other players start in x4ep1_gamestart_discover', self.logs[-1])
        self.assertEqual(self.host_start('eod_lostfish', 'x4ep1_gamestart_terran1'), ('eod_lostfish', True))   # its story
        self.assertEqual(netkit.players_start_of('eod_lostfish'), 'x4ep1_gamestart_terran1')
        self.assertEqual(self.host_start('x4ep1_gamestart_terran1'), ('x4ep1_gamestart_terran1', True))
        self.assertIsNone(os.environ.get(netkit.PLAYERS_START_ENV))   # another start: the pair is gone
        with self.assertRaises(netplay.JobFailed):
            self.host_start('eod_lostfish', 'eod_lostfish')
        with self.assertRaises(netplay.JobFailed):
            self.host_start('eod_galaxy')

    def test_netkit_start_story_follows_the_pair(self):
        load = lambda game, cache, log=print: (self.ROWS, {})   # noqa: E731
        self.assertFalse(netkit.start_story('eod_lostfish', load=load))
        netkit.set_players_start('eod_lostfish', 'x4ep1_gamestart_terran1')
        self.assertTrue(netkit.start_story('eod_lostfish', load=load))
        netkit.set_players_start('eod_lostfish', 'eod_lostfish')
        with self.assertRaises(netkit.KitError):
            netkit.start_story('eod_lostfish', load=load)


class ContinueTests(unittest.TestCase):
    def test_new_players_of_a_galaxy_game_take_slot_2s_start(self):
        with tempfile.TemporaryDirectory() as d:
            cat = mod_catalog(d)
            first = {'base_start': 'mod_fleet_start', 'slots': {'2': {'gamestart': 'beta_start'}}}
            self.assertEqual(milestone.game_start_for_new(first, cat), 'beta_start')
            self.assertEqual(milestone.game_start_for_new({'base_start': 'alpha_start', 'slots': {'2': {'gamestart': 'beta_start'}}},
                                                          cat), 'alpha_start')   # a start every player may take: as before
            self.assertEqual(milestone.game_start_for_new({'base_start': 'mod_fleet_start', 'slots': {}}, cat), 'mod_fleet_start')


if __name__ == '__main__':
    unittest.main()
