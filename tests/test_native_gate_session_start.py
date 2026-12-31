"""Sessions from stock game starts and per-player starts (reports/LOCKSTEP-STARTS-20261101.txt).

Synthetic stock data written by the tests (no Egosoft file is read or copied): the start catalogue and its
classes (a/b/c/refused), the diff reader, templates and the per-mode part rules; the session spec, the generated
hull MD and capture overlay, the capture script's hull step (LuaJIT), registering a synthetic save, the identity
plan kits (Lua core vs Python reference, the real glue on synthetic clients) and the N-player builder's --session.
Offline only: no X4, no lane. The stock data catalogue of the real game runs with X4LAN_GAME_LIBRARIES and
X4LAN_GAME_SCRIPTS set (skipped otherwise).
"""
import contextlib
import gzip
import hashlib
import importlib.util
import io
import json
import os
from pathlib import Path
import re
import sys
import tempfile
import unittest
from unittest import mock
import xml.etree.ElementTree as ET

from lupa.luajit21 import LuaRuntime, LuaError

ROOT = Path(__file__).resolve().parents[1]
DEV = ROOT / 'tools/dev'
sys.path.insert(0, str(DEV))
CAPTURE = (DEV / 'native_gate_snapshot.lua').read_text(encoding='utf-8')
CORE = (DEV / 'native_gate_player_identity_core.lua').read_text(encoding='utf-8')
IDENTITY_MD = DEV / 'native_gate_player_identity.xml'


def load(name, path):
    spec = importlib.util.spec_from_file_location(name, path)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


gamestarts = load('native_gate_gamestarts_t', DEV / 'native_gate_gamestarts.py')
session_start = load('native_gate_session_start_t', DEV / 'native_gate_session_start.py')
scenarios = session_start.scenarios
identity = load('player_identity_reference_starts', DEV / 'native_gate_player_identity.py')
players = load('native_gate_players_builder_starts', DEV / 'native_gate_players.py')
identity_tests = load('identity_tests_for_starts', ROOT / 'tests/test_native_gate_player_identity.py')
try:
    from lxml import etree
except ImportError:
    etree = None
RE = Path(os.environ.get('X4_RE', ROOT.parent / 'x4-re'))
MD_XSD = RE / 'gamescripts/resolved/base/libraries/md.xsd'
NO_MD_SCHEMA = 'the generated MD is not validated: lxml and the read-only x4-re md.xsd are not at hand'


def md_schema():
    """X4's md.xsd (the read-only x4-re) as an lxml schema, or None where either is missing (a hosted runner)."""
    return etree.XMLSchema(etree.parse(str(MD_XSD))) if etree is not None and MD_XSD.is_file() else None

# ---------------------------------------------------------------- synthetic stock data (own text)

GAMESTARTS = '''<?xml version="1.0" encoding="utf-8"?>
<gamestarts>
 <groups><group group="1"/></groups>
 <gamestart id="alpha_start" group="1">
  <info><item name="n" value="v"/></info>
  <cutscene ref="c"/>
  <location galaxy="xu_ep2_universe_macro" zone="zone001_cluster_90_sector001_macro">
   <position x="10.4" y="-20" z="30.6"/><rotation yaw="200" pitch="3" roll="1"/>
  </location>
  <player macro="character_tst_macro" money="7000">
   <ship macro="ship_tst_s_fighter_01_a_macro">
    <loadout>
     <macros><engine macro="engine_tst_macro" path="../con_engine_01"/><weapon macro="weapon_tst_macro" path="../con_weapon_01" optional="true"/></macros>
     <ammunition><ammunition macro="missile_tst_macro" exact="4"/></ammunition>
     <software><software ware="software_tstmk1"/></software>
     <virtualmacros><thruster macro="thruster_tst_macro"/></virtualmacros>
    </loadout>
   </ship>
   <inventory><ware ware="inv_tst" amount="2"/></inventory>
   <blueprints><ware ware="module_tst_b"/><ware ware="module_tst_a"/></blueprints>
   <research><ware ware="research_tst"/></research>
   <encyclopedia><entry type="warebasket" ref="basket_tst"/></encyclopedia>
   <theme paint="paint_tst"/>
  </player>
  <universe><factions><relations><relation faction="argon" otherfaction="player" relation="0.0032"/></relations></factions></universe>
 </gamestart>
 <gamestart id="beta_start" group="1">
  <location galaxy="xu_ep2_universe_macro" zone="zone002_cluster_91_sector002_macro"><position x="0" y="0" z="0"/></location>
  <player macro="character_tst_macro" money="1000"><ship macro="ship_tst_s_scout_01_a_macro"/></player>
 </gamestart>
 <gamestart id="station_start" group="1">
  <location galaxy="xu_ep2_universe_macro" zone="zone001_cluster_92_sector001_macro" room="room_tst_macro" faction="player" station="station_tst_macro">
   <player disembarked="true"/>
  </location>
  <player macro="character_tst_macro" money="200000"><ship macro="ship_tst_s_scout_01_a_macro"/></player>
 </gamestart>
 <gamestart id="war_start" group="1">
  <location galaxy="xu_ep2_universe_macro" zone="zone001_cluster_93_sector001_macro"/>
  <player macro="character_tst_macro" money="1"><ship macro="ship_tst_s_scout_01_a_macro"/></player>
  <universe><factions><relations><relation faction="argon" otherfaction="xenon" relation="1"/></relations></factions><god enabled="false"/></universe>
 </gamestart>
 <gamestart id="suit_start" group="1">
  <location galaxy="xu_ep2_universe_macro" zone="zone001_cluster_94_sector001_macro"/>
  <player macro="character_tst_macro" money="1"><ship macro="ship_tst_xs_spacesuit_01_a_macro"/></player>
 </gamestart>
 <gamestart id="lesson_start" group="1" tags="tutorial nosave">
  <location galaxy="tutorial_galaxy_macro" zone="zone001_cluster_95_sector001_macro"/>
  <player macro="character_tst_macro" money="1"><ship macro="ship_tst_s_scout_01_a_macro"/></player>
 </gamestart>
 <!-- PLACEHOLDER_TST -->
</gamestarts>
'''
DLC_DIFF = '''<?xml version="1.0" encoding="utf-8"?>
<diff>
 <replace sel="/gamestarts/comment()[. = ' PLACEHOLDER_TST ']">
  <gamestart id="gamma_start" group="1">
   <location galaxy="xu_ep2_universe_macro" zone="zone001_cluster_96_sector001_macro"><position x="5" y="6" z="7"/></location>
   <player macro="character_tst_macro" money="3000"><ship macro="ship_tst_s_scout_01_a_macro"/></player>
  </gamestart>
 </replace>
 <add sel="/gamestarts/gamestart[@id='alpha_start']/universe/factions/relations">
  <relation faction="split" otherfaction="player" relation="-0.032"/>
 </add>
 <replace sel="/gamestarts/gamestart[@id='beta_start']/player/@money">9000</replace>
 <remove sel="/gamestarts/gamestart[@id='beta_start']/player/blueprints" silent="true"/>
</diff>
'''
GOD = '''<god><stations><station id="st_tst" race="teladi" owner="player" type="factory"><quotas><quota galaxy="1" gamestart="station_start"/></quotas></station></stations></god>'''
GS_ALPHA = '''<mdscript name="GS_Alpha"><cues><cue name="Start" module="alpha_start"><conditions><event_cue_signalled cue="md.Setup.GameStart"/></conditions>
<actions/><cues><cue name="Map"><actions>
<set_value name="$M" exact="[macro.cluster_90_sector001_macro, macro.cluster_97_sector001_macro, macro.cluster_90_sector001_macro]"/>
<run_actions ref="md.LIB_Generic.UncoverMap_SectorsAndGates"><param name="InitialMap" value="$M"/><param name="UncoverStationFaction" value="faction.argon"/>
<param name="UncoverShipyardsAndWharfs" value="true"/></run_actions></actions></cue></cues></cue></cues></mdscript>'''
GS_STATION = '''<mdscript name="GS_Station"><cues><cue name="Start" module="station_start"><actions><create_ship name="$s" macro="macro.x_macro" zone="player.zone"/></actions></cue></cues></mdscript>'''
OTHER = '''<mdscript name="Other"><cues><cue name="Story"><conditions><check_value value="player.module == 'war_start'"/></conditions>
<actions><add_inventory entity="player.entity" ware="ware.inv_tst"/></actions></cue>
<cue name="NotFor"><conditions><check_value value="player.module != 'beta_start'"/></conditions><actions><add_inventory entity="player.entity" ware="ware.inv_tst"/></actions></cue></cues></mdscript>'''


def stock_tree(root):
    root = Path(root)
    files = {'libraries/base/libraries/gamestarts.xml': GAMESTARTS, 'libraries/ego_dlc_split/libraries/gamestarts.xml': DLC_DIFF,
             'libraries/base/libraries/god.xml': GOD, 'scripts/base/md/gs_alpha.xml': GS_ALPHA, 'scripts/base/md/gs_station.xml': GS_STATION,
             'scripts/ego_dlc_split/md/other.xml': OTHER, 'libraries/not_stock/libraries/gamestarts.xml': '<diff><remove sel="/gamestarts"/></diff>'}
    for name, text in files.items():
        (root / name).parent.mkdir(parents=True, exist_ok=True)
        (root / name).write_text(text, encoding='utf-8')
    return root / 'libraries', root / 'scripts'


def catalog_in(directory):
    return gamestarts.Catalog(*stock_tree(directory))


class CatalogTests(unittest.TestCase):
    def test_every_start_gets_one_class_with_its_world_parts_named(self):
        with tempfile.TemporaryDirectory() as d:
            c = catalog_in(d)
            classes = {r['id']: r['class'] for r in c.rows()}
            self.assertEqual(classes, {'alpha_start': 'c', 'beta_start': 'a', 'gamma_start': 'a', 'station_start': 'b', 'war_start': 'b',
                                       'suit_start': 'a', 'lesson_start': '-'})
            self.assertEqual(c.sources, ['base', 'ego_dlc_split'])   # a non-stock extension is not read
            station = gamestarts.classify(c.record('station_start'))[1]
            self.assertIn('player-owned station station_tst_macro (location)', station)
            self.assertTrue(any(r.startswith('god station id=st_tst owner=player type=factory race=teladi') for r in station))
            self.assertTrue(any('MD base/md/gs_station.xml Start (module): create_ship' in r for r in station))
            war = gamestarts.classify(c.record('war_start'))[1]
            self.assertIn('relation argon/xenon 1', war)
            self.assertIn('universe god disabled', war)
            self.assertTrue(any('ego_dlc_split/md/other.xml Story (test): add_inventory' in r for r in war))
            # 'player.module != id' runs for every other start: not a part of beta_start.
            self.assertEqual(gamestarts.classify(c.record('beta_start')), ('a', []))
            self.assertEqual(gamestarts.classify(c.record('alpha_start'))[1], ['rebuilt: map uncover (MD base/md/gs_alpha.xml Start)'])
            self.assertIn('tutorial', gamestarts.classify(c.record('lesson_start'))[1])

    def test_stock_diffs_apply_in_extension_order(self):
        with tempfile.TemporaryDirectory() as d:
            c = catalog_in(d)
            self.assertEqual(c.record('beta_start')['player']['money'], 9000)
            self.assertEqual(c.record('alpha_start')['player']['reputation'], {'argon': 0.0032, 'split': -0.032})
            self.assertEqual(c.record('gamma_start')['player']['location']['zone'], 'zone001_cluster_96_sector001_macro')
        root = ET.fromstring('<a><b id="1"/><b id="2"><c x="1"/></b></a>')
        for diff, error in (('<diff><replace sel="/a/b">x</replace></diff>', 'matches 2 nodes'),
                            ('<diff><remove sel="/a/b[@id=\'3\']"/></diff>', 'matches nothing'),
                            ('<diff><add sel="/a/b[last()]"/></diff>', 'not supported'),
                            ('<diff><move sel="/a"/></diff>', 'unsupported diff operation'),
                            ('<diff><add sel="a/b"/></diff>', 'not absolute')):
            with self.subTest(diff=diff), self.assertRaises(gamestarts.CatalogError) as caught:
                gamestarts.apply_diff(root, ET.fromstring(diff))
            self.assertIn(error, str(caught.exception))
        gamestarts.apply_diff(root, ET.fromstring('<diff><add sel="/a/b[@id=\'2\']" pos="before"><d/></add>'
                                                  '<replace sel="/a/b[2]/c/@x">5</replace><remove sel="/a/b[1]"/></diff>'))
        self.assertEqual(ET.tostring(root, encoding='unicode'), '<a><d /><b id="2"><c x="5" /></b></a>')

    def test_per_player_and_session_base_refusals_name_the_start_and_why(self):
        with tempfile.TemporaryDirectory() as d:
            c = catalog_in(d)
            self.assertIsNone(gamestarts.per_player_refusal(c.record('alpha_start')))
            self.assertIn('station_start is class b: player-owned station', gamestarts.per_player_refusal(c.record('station_start')))
            self.assertIn('spacesuit', gamestarts.per_player_refusal(c.record('suit_start')))
            self.assertIn('is class -', gamestarts.per_player_refusal(c.record('lesson_start')))
            self.assertIsNone(gamestarts.session_base_refusal(c.record('war_start')))    # class b: the session's own start
            self.assertIn('or a ship of its start to seat it in (on_foot)', gamestarts.session_base_refusal(c.record('station_start')))
            self.assertIn('spacesuit', gamestarts.session_base_refusal(c.record('suit_start')))
            self.assertIn('refused', gamestarts.session_base_refusal(c.record('lesson_start')))
            with self.assertRaises(gamestarts.CatalogError):
                gamestarts.template(c, 'war_start')
            with self.assertRaises(gamestarts.CatalogError):
                c.record('nope')

    def test_template_resolves_values_and_slot_kits_follow_the_mode_rules(self):
        with tempfile.TemporaryDirectory() as d:
            c = catalog_in(d)
            t = gamestarts.template(c, 'alpha_start')
            self.assertEqual(t['place'], {'zone': 'zone001_cluster_90_sector001_macro', 'sector': 'cluster_90_sector001_macro',
                                          'x': 10, 'y': -20, 'z': 31, 'yaw': -160})
            self.assertEqual(t['ship']['equipment'], [{'kind': 'engine', 'macro': 'engine_tst_macro', 'path': '../con_engine_01'},
                                                      {'kind': 'weapon', 'macro': 'weapon_tst_macro', 'path': '../con_weapon_01'}])
            self.assertEqual((t['money'], t['inventory'], t['blueprints'], t['research']),
                             (7000, {'inv_tst': 2}, ['module_tst_a', 'module_tst_b'], ['research_tst']))
            self.assertEqual(t['known'], {'part': 'map uncover', 'source': 'MD base/md/gs_alpha.xml Start', 'station_faction': 'argon',
                                          'shipyards': True, 'sectors': ['cluster_90_sector001_macro', 'cluster_97_sector001_macro']})
            self.assertEqual(t['presentation'], ['cutscene', 'info', 'player encyclopedia', 'player theme'])
            # Factions: blueprints and research are the slot's faction's own (a library per faction); the start's map
            # uncover goes to the one shared map, as in coop.
            kit = gamestarts.slot_kit(t, 'factions', 2)
            self.assertEqual((kit['blueprints'], kit['research']), (['module_tst_a', 'module_tst_b'], ['research_tst']))
            self.assertEqual(kit['known'], {'sectors': ['cluster_90_sector001_macro', 'cluster_97_sector001_macro'], 'shipyards': True,
                                            'faction': 'argon'})
            kit = gamestarts.slot_kit(t, 'factions', 2, ['known'])
            self.assertNotIn('known', kit)
            # Coop takes a start's reputation too (the shared faction only gains: reputation_raise in the identity plan).
            self.assertEqual(gamestarts.slot_kit(t, 'coop', 3)['reputation'], [{'faction': 'argon', 'value': 3200}, {'faction': 'split', 'value': -32000}])
            # The start's inventory goes to the slot's own player in both modes, unless it is left out by name.
            self.assertEqual(gamestarts.slot_kit(t, 'coop', 3, ['reputation'])['inventory'], [{'ware': 'inv_tst', 'amount': 2}])
            self.assertEqual(gamestarts.slot_kit(t, 'factions', 2, ['research', 'blueprints', 'known'])['inventory'], [{'ware': 'inv_tst', 'amount': 2}])
            kit = gamestarts.slot_kit(t, 'factions', 2, ['research', 'blueprints', 'known', 'inventory'])
            self.assertEqual(kit, {'slot': 2, 'gamestart': 'alpha_start', 'money': 7000, 'omitted': ['blueprints', 'inventory', 'known', 'research'],
                                   'reputation': [{'faction': 'argon', 'value': 3200}, {'faction': 'split', 'value': -32000}]})
            kit = gamestarts.slot_kit(t, 'coop', 3, ['inventory', 'reputation'])
            self.assertEqual(kit['blueprints'], ['module_tst_a', 'module_tst_b'])
            self.assertEqual(kit['known'], {'sectors': ['cluster_90_sector001_macro', 'cluster_97_sector001_macro'], 'shipyards': True, 'faction': 'argon'})
            # An applicable part may be left out on purpose (named, never silently).
            self.assertNotIn('blueprints', gamestarts.slot_kit(t, 'coop', 3, ['inventory', 'reputation', 'blueprints']))
            for bad in ((t, 'coop', 1, ['inventory', 'reputation']), (t, 'coop', 2, ['inventory', 'reputation', 'ship'])):
                with self.subTest(bad=bad[2:]), self.assertRaises(gamestarts.CatalogError):
                    gamestarts.slot_kit(*bad)
            beta = gamestarts.slot_kit(gamestarts.template(c, 'beta_start'), 'factions', 2)
            self.assertEqual(beta, {'slot': 2, 'gamestart': 'beta_start', 'money': 9000, 'omitted': []})

    def test_command_line_needs_the_game_data_roots(self):
        env = {k: os.environ.pop(k) for k in ('X4LAN_GAME_LIBRARIES', 'X4LAN_GAME_SCRIPTS') if k in os.environ}
        try:
            with contextlib.redirect_stderr(io.StringIO()) as err, self.assertRaises(SystemExit):
                gamestarts.main(['catalog'])
            self.assertIn('never copied into git', err.getvalue())
            with tempfile.TemporaryDirectory() as d:
                libraries, scripts = stock_tree(d)
                out = io.StringIO()
                with contextlib.redirect_stdout(out):
                    gamestarts.main(['catalog', '--libraries', str(libraries), '--scripts', str(scripts)])
                self.assertIn('alpha_start', out.getvalue())
                self.assertNotIn('lesson_start', out.getvalue())
        finally:
            os.environ.update(env)

    @unittest.skipUnless(os.environ.get('X4LAN_GAME_LIBRARIES') and os.environ.get('X4LAN_GAME_SCRIPTS'),
                         'set X4LAN_GAME_LIBRARIES and X4LAN_GAME_SCRIPTS to the resolved stock data (read only)')
    def test_stock_game_data_classes(self):
        c = gamestarts.Catalog(os.environ['X4LAN_GAME_LIBRARIES'], os.environ['X4LAN_GAME_SCRIPTS'])
        classes = {r['id']: r['class'] for r in c.rows()}
        self.assertEqual(classes['x4ep1_gamestart_fight'], 'c')
        self.assertEqual(classes['x4ep1_gamestart_discover'], 'c')
        self.assertEqual(classes['x4ep1_gamestart_trade'], 'b')
        self.assertEqual(classes['custom_creative'], 'b')
        self.assertIsNone(gamestarts.session_base_refusal(c.record('custom_creative')))
        # how the capture takes the docked and on-foot starts (fork B of the mission sweep, 23 Nov 2026)
        forms = {sid: gamestarts.base_form(c.record(sid)) for sid in (
            'x4ep1_gamestart_intro', 'x4ep1_gamestart_tutorial', 'x4ep1_gamestart_trade', 'x4ep1_gamestart_scientist',
            'x4ep1_gamestart_terran2', 'x4ep1_gamestart_pirate1', 'x4ep1_gamestart_boso', 'x4ep1_gamestart_boron2',
            'x4ep1_gamestart_pirate2')}
        self.assertEqual(forms, {'x4ep1_gamestart_intro': 'docked', 'x4ep1_gamestart_tutorial': 'docked',
                                 'x4ep1_gamestart_trade': 'seat', 'x4ep1_gamestart_scientist': 'seat',
                                 'x4ep1_gamestart_terran2': 'seat', 'x4ep1_gamestart_pirate1': 'space',
                                 'x4ep1_gamestart_boso': None, 'x4ep1_gamestart_boron2': None, 'x4ep1_gamestart_pirate2': None})
        # the seat table names the ship each stock start docks beside the player: its own ship, or the one its script makes
        scripts = Path(os.environ['X4LAN_GAME_SCRIPTS'])
        for sid, (macro, _) in gamestarts.SEATED_STARTS.items():
            with self.subTest(start=sid):
                if c.record(sid)['player'].get('ship'):
                    self.assertEqual(c.record(sid)['player']['ship']['macro'], macro)
                    continue
                texts = [p.read_text(encoding='utf-8') for p in scripts.glob('*/md/gs_*.xml')]
                own = [text for text in texts if f'module="{sid}"' in text]
                self.assertEqual(len(own), 1)
                docked = [tag for tag in re.findall(r'<create_ship\b[^>]*>', own[0]) if ' dock=' in tag and macro in tag]
                self.assertTrue(docked, f'{sid}: no docked create_ship of {macro}')
        # the ship parts beside the loadout are known now: the Hyperion, the second mini DLC and the Pirate start 1
        for sid in ('x4ep1_gamestart_hyperion', 'x4ep1_gamestart_dlc_mini_02', 'x4ep1_gamestart_pirate1'):
            with self.subTest(start=sid):
                self.assertEqual(c.record(sid)['unknown'], [])
                self.assertIsNone(gamestarts.per_player_refusal(c.record(sid), world=True))


# ---------------------------------------------------------------- session spec, capture, register

class SpecTests(unittest.TestCase):
    def test_spec_resolves_each_slot_and_offsets_slots_that_share_a_start(self):
        with tempfile.TemporaryDirectory() as d:
            c = catalog_in(d)
            spec = session_start.build_spec(c, 'war_start', 4, 'coop', {2: 'alpha_start', 3: 'alpha_start', 4: 'beta_start'},
                                            {2: 'inventory,reputation', 3: ['inventory', 'reputation']})
            self.assertEqual((spec['base_start'], spec['base_class']), ('war_start', 'b'))
            self.assertEqual([spec['slots'][k]['hull']['x'] for k in ('2', '3', '4')], [10, 310, 0])
            self.assertEqual([spec['slots'][k]['hull']['seed'] for k in ('2', '3', '4')], [5102, 5103, 5104])
            self.assertEqual(spec['slots']['2']['inventory_not_applied'], {'inv_tst': 2})
            self.assertNotIn('inventory', spec['slots']['2']['kit'])
            kept = session_start.build_spec(c, 'war_start', 2, 'coop', {2: 'alpha_start'}, {2: 'reputation'})
            self.assertEqual(kept['slots']['2']['kit']['inventory'], [{'ware': 'inv_tst', 'amount': 2}])   # applied: the kit carries it
            self.assertEqual(kept['slots']['2']['inventory_not_applied'], {})
            self.assertEqual(spec['slots']['4']['kit'], {'slot': 4, 'gamestart': 'beta_start', 'money': 9000, 'omitted': []})
            same = session_start.build_spec(c, 'beta_start', 3, 'coop', {2: 'beta_start', 3: 'beta_start'})   # the base's own start: beside slot 1
            self.assertEqual([same['slots'][k]['hull']['x'] for k in ('2', '3')], [300, 600])
            refusals = [((c, 'station_start', 2, 'coop', {}), 'session base refused'),
                        ((c, 'war_start', 2, 'coop', {2: 'station_start'}), 'slot 2: start station_start is class b'),
                        ((c, 'war_start', 2, 'coop', {1: 'beta_start'}), 'slot 1 plays the session base start war_start'),
                        ((c, 'war_start', 9, 'coop', {}), '2..8 players'),
                        ((c, 'war_start', 2, 'coop', {}, {2: 'inventory'}), 'slot 2 has no per-player start')]
            for call, text in refusals:
                with self.subTest(text=text), self.assertRaises(session_start.SessionError) as caught:
                    session_start.build_spec(*call)
                self.assertIn(text, str(caught.exception))

    def test_ship_only_takes_a_class_b_starts_ship_place_and_kit_when_the_world_parts_are_omitted_by_name(self):
        # --omit K=world: the player gets the start's ship, place and kit; its world-level parts are listed, not applied.
        delta = ''' <gamestart id="delta_start" group="1">
  <location galaxy="xu_ep2_universe_macro" sector="cluster_98_sector001_macro"><position x="38140" y="40" z="114620"/><rotation yaw="6.4"/></location>
  <player macro="character_tst_macro" money="5000"><ship macro="ship_tst_s_fighter_02_a_macro">
   <loadout><macros><engine macro="engine_tst_macro" path="../con_engine_01"/></macros></loadout></ship></player>
  <universe><god enabled="false"/></universe>
 </gamestart>
 <!-- PLACEHOLDER_TST -->'''
        with tempfile.TemporaryDirectory() as d:
            libraries, scripts = stock_tree(d)
            path = libraries / 'base/libraries/gamestarts.xml'
            path.write_text(path.read_text(encoding='utf-8').replace(' <!-- PLACEHOLDER_TST -->', delta), encoding='utf-8')
            c = gamestarts.Catalog(libraries, scripts)
            rec = c.record('delta_start')
            self.assertEqual(gamestarts.classify(rec)[0], 'b')
            self.assertIn('is class b', gamestarts.per_player_refusal(rec))
            self.assertIsNone(gamestarts.per_player_refusal(rec, world=True))
            self.assertIn('is class -', gamestarts.per_player_refusal(c.record('lesson_start'), world=True))      # refused stays refused
            self.assertIn('is class b', gamestarts.per_player_refusal(c.record('station_start')))                 # not without the word
            self.assertIsNone(gamestarts.per_player_refusal(c.record('station_start'), world=True))               # its ship near its zone
            near = gamestarts.template(c, 'station_start', world=True)
            self.assertEqual(near['place'], {'zone': 'zone001_cluster_92_sector001_macro', 'sector': 'cluster_92_sector001_macro',
                                             'x': 0, 'y': 0, 'z': 0, 'yaw': 0, 'near': True})
            near_spec = session_start.build_spec(c, 'war_start', 2, 'coop', {2: 'station_start'}, {2: 'world'})
            self.assertTrue(near_spec['slots']['2']['hull']['near'])
            near_ship = ET.fromstring(session_start.hulls_md(near_spec).split('-->', 1)[1]).find('.//create_ship')
            self.assertEqual(near_ship.get('zone'), '$zone')
            self.assertIsNone(near_ship.find('position'))
            self.assertEqual(near_ship.find('safepos').attrib, {'value': 'position.[0m, 0m, 0m]', 'min': '3km', 'max': '8km'})
            row = next(r for r in c.rows() if r['id'] == 'delta_start')
            self.assertTrue(row['per_player'] and row['ship_only'] is None)
            tpl = gamestarts.template(c, 'delta_start', world=True)
            self.assertEqual(tpl['place'], {'zone': None, 'sector': 'cluster_98_sector001_macro', 'x': 38140, 'y': 40, 'z': 114620, 'yaw': 6})
            self.assertTrue(tpl['world_omitted'])
            self.assertEqual(gamestarts.template(c, 'alpha_start')['world_omitted'], [])
            with self.assertRaises(session_start.SessionError) as caught:
                session_start.build_spec(c, 'war_start', 2, 'coop', {2: 'delta_start'})
            self.assertIn('is class b', str(caught.exception))
            self.assertIn('add --omit 2=world', str(caught.exception))
            spec = session_start.build_spec(c, 'war_start', 3, 'coop', {2: 'delta_start', 3: 'alpha_start'},
                                            {2: 'world', 3: 'inventory,reputation'})
            slot = spec['slots']['2']
            self.assertEqual((slot['class'], slot['hull']['zone'], slot['hull']['sector'], slot['hull']['x']),
                             ('b', None, 'cluster_98_sector001_macro', 38140))
            self.assertEqual(slot['world_omitted'], tpl['world_omitted'])
            self.assertEqual(slot['kit'], {'slot': 2, 'gamestart': 'delta_start', 'money': 5000, 'omitted': []})   # 'world' is no kit part
            self.assertEqual(spec['slots']['3']['world_omitted'], [])
            md = ET.fromstring(session_start.hulls_md(spec).split('-->', 1)[1])
            actions = md.find('.//actions')
            sector = actions.find('find_sector')
            self.assertEqual(sector.attrib, {'name': '$zone', 'macro': 'macro.cluster_98_sector001_macro'})
            ships = actions.findall('.//create_ship')
            self.assertEqual([s.get('sector') for s in ships], ['$zone', None])     # slot 2 by its sector, slot 3 by its zone
            self.assertEqual([s.get('zone') for s in ships], [None, '$zone'])
            self.assertEqual(ships[0].find('position').attrib, {'x': '38140m', 'y': '40m', 'z': '114620m'})

    def test_hull_md_creates_the_stock_loadout_at_the_start_and_answers_the_capture(self):
        with tempfile.TemporaryDirectory() as d:
            c = catalog_in(d)
            spec = session_start.build_spec(c, 'war_start', 3, 'factions', {2: 'alpha_start', 3: 'gamma_start'},
                                            {2: 'blueprints,inventory,known,research'})
            text = session_start.hulls_md(spec)
            root = ET.fromstring(text.split('\n', 2)[2])
            self.assertEqual(root.get('name'), 'X4LAN_SessionHulls')
            self.assertEqual([c.get('name') for c in root.iter('cue')], ['Create'])
            ships = list(root.iter('create_ship'))
            self.assertEqual([(s.get('macro'), s.get('zone'), s.get('seed')) for s in ships],
                             [('macro.ship_tst_s_fighter_01_a_macro', '$zone', '5102'), ('macro.ship_tst_s_scout_01_a_macro', '$zone', '5103')])
            self.assertEqual([z.get('macro') for z in root.iter('find_zone')],
                             ['macro.zone001_cluster_90_sector001_macro', 'macro.zone001_cluster_96_sector001_macro'])
            self.assertEqual([(p.get('x'), p.get('y'), p.get('z')) for p in root.iter('position')], [('10m', '-20m', '31m'), ('5m', '6m', '7m')])
            first = next(root.iter('create_loadout'))
            self.assertEqual([(e.tag, e.get('macro'), e.get('path')) for e in first.find('macros')],
                             [('engine', 'engine_tst_macro', '../con_engine_01'), ('weapon', 'weapon_tst_macro', '../con_weapon_01')])
            self.assertEqual(first.find('ammunition/ammunition').attrib, {'macro': 'missile_tst_macro', 'exact': '4'})
            self.assertEqual([o.get('exact') for o in root.iter('owner')], ['faction.player'] * 2)
            self.assertEqual([e.get('param') for e in root.iter('raise_lua_event')], ["if $failed == '' then $ships.count else -1"])
            self.assertIsNone(root.find('.//find_closest_safe_pos'))
            self.assertIsNone(root.find('.//safepos'))
            bad = json.loads(json.dumps(spec))
            bad['slots']['2']['hull']['macro'] = "x' or true or '"
            with self.assertRaises(session_start.SessionError):
                session_start.hulls_md(bad)
            dll = Path(d) / 'fixed.dll'
            dll.write_bytes(b'fixed')
            out = session_start.build_capture(spec, dll, Path(d) / 'cap')
            self.assertEqual((out / 'md/x4lan_session_hulls.xml').read_text(encoding='utf-8'), text)
            fixture = (out / 'md/native_gate_battle.xml').read_text(encoding='utf-8')
            self.assertIn("player.module == 'war_start'", fixture)
            # A new spec has no fixture: the Spawn cue makes no ships and does not move the player's ship.
            spawn = fixture.partition('<cue name="Engage">')[0]
            self.assertEqual(spec['fixture'], 'none')
            self.assertNotIn('<warp', spawn)
            self.assertIn('<do_all exact="0" counter="$i">', spawn)
            config = (out / 'ui/config.lua.append').read_text()
            self.assertTrue(config.endswith('X4LAN_CONFIG.native_gate_snapshot_gamestart = "war_start"\n'
                                            'X4LAN_CONFIG.native_gate_snapshot_no_fixture = true\nX4LAN_CONFIG.native_gate_snapshot_hulls = 2\n'))
            # A spec made before 24 Nov (no fixture field) keeps the battle form.
            old = {k: v for k, v in spec.items() if k != 'fixture'}
            spawn = (session_start.build_capture(old, dll, Path(d) / 'cap-old') / 'md/native_gate_battle.xml').read_text(
                encoding='utf-8').partition('<cue name="Engage">')[0]
            self.assertIn('<warp', spawn)
            self.assertIn('md/x4lan_session_hulls.xml', json.loads((out / 'x4lane-manifest.json').read_text()))
            command = session_start.capture_command(spec, out, 'collect')
            self.assertIn('--gamestart war_start', command)
            self.assertIn('--expect "NATIVE_SNAPSHOT HULLS_READY count=2"', command)
            self.assertIn('SESSION_HULL_FAILED', command)
            # Factions kits set pool accounts: the new game is made with the pool library (own accounts) of this tree.
            out = Path(d) / 'cap'
            self.assertEqual((out / 'libraries/factions.xml').read_bytes(), (session_start.EXTENSION / 'libraries/factions.xml').read_bytes())
            self.assertEqual(json.loads((out / 'x4lane-manifest.json').read_text())['libraries/factions.xml'],
                             hashlib.sha256((out / 'libraries/factions.xml').read_bytes()).hexdigest())
            # Without per-player starts the capture is the plain one for that start.
            plain = session_start.build_spec(c, 'beta_start', 2, 'coop', {})
            out = session_start.build_capture(plain, dll, Path(d) / 'cap2')
            self.assertFalse((out / 'md/x4lan_session_hulls.xml').exists())
            self.assertFalse((out / 'libraries').exists())
            self.assertNotIn('hulls', (out / 'ui/config.lua.append').read_text())
            coop = session_start.build_spec(c, 'war_start', 2, 'coop', {2: 'alpha_start'}, {2: 'inventory,reputation'})
            self.assertFalse((session_start.build_capture(coop, dll, Path(d) / 'cap3') / 'libraries').exists())

    @unittest.skipUnless(os.environ.get('X4LAN_MD_SCHEMA') == '1' and etree is not None and MD_XSD.is_file(),
                         'set X4LAN_MD_SCHEMA=1 with lxml and the read-only x4-re md.xsd')
    def test_generated_hull_md_and_identity_md_validate_against_game_schema(self):
        schema = etree.XMLSchema(etree.parse(str(MD_XSD)))
        with tempfile.TemporaryDirectory() as d:
            spec = session_start.build_spec(catalog_in(d), 'war_start', 2, 'coop', {2: 'alpha_start'}, {2: 'inventory,reputation'})
            path = Path(d) / 'hulls.xml'
            path.write_text(session_start.hulls_md(spec), encoding='utf-8')
            for md in (path, IDENTITY_MD):
                self.assertTrue(schema.validate(etree.parse(str(md))), schema.error_log)


CAPTURE_HARNESS = '''
  X4LAN_CONFIG={enabled=false,test_profile='45841',native_gate_snapshot='capture',native_gate_snapshot_gamestart='war_start'}
  logs={};raised={};callbacks={};now=7;saved=nil;paused=false;real=100;saves=0
  package.loadlib=function(path) assert(path:find('fixedtick'));return function() return {start=function() return 1 end} end end
  local ffi={cdef=function() end,string=function(s) return s end,
    C={GetSaveFolderPath=function() return 'fake/45841/save' end,IsPlayerValid=function() return true end,
      IsGamePaused=function() return paused end,GetCurrentGameTime=function() return now end,
      IsSaveListLoadingComplete=function() return true end,ReloadSaveList=function() end,
      IsFullscreenCutsceneActive=function() return false end,GetGameStartName=function() return 'war_start' end}}
  getElapsedTime=function() return real end
  Unpause=function() paused=false end
  require=function(name) assert(name=='ffi');return ffi end
  DebugError=function(s) logs[#logs+1]=s end
  RegisterEvent=function(name,fn) callbacks[name]=fn end
  SetScript=function(name,fn) update=fn end
  GetSaveList=function() return {} end
  IsSavingPossible=function() return true end
  Pause=function() paused=true end
  SaveGame=function(slot) saved=slot;saves=saves+1 end
  AddUITriggeredEvent=function(screen,control,param) raised[#raised+1]=screen..'/'..control..(param and param.count and ('#'..param.count) or '') end
'''


# A start script of the stock shape: one root cue Start, gated on the start (module=) and on another cue's signal.
GS_STATION_STORY = '''<mdscript name="GS_Station"><cues><cue name="Start" module="station_start" namespace="this">
<conditions><event_cue_completed cue="md.Setup_Gamestarts.Station_Shared"/></conditions>
<actions><create_ship name="$s" macro="macro.x_macro" zone="player.zone"/></actions></cue></cues></mdscript>'''


# The stock setup script's grant to every new game (own text, the shape gamestarts.default_grants reads).
SETUP_GRANTS = '''<?xml version="1.0" encoding="utf-8"?>
<mdscript name="Setup">
 <cues>
  <cue name="EnableVentures">
   <conditions><event_cue_signalled cue="md.Setup.Start"/></conditions>
   <actions>
    <do_if value="player.module != 'beta_start' and not player.allmodules.{player.module}.isscenario">
     <add_research ware="ware.research_tst_venture"/>
     <add_blueprints wares="[ware.module_tst_v1, ware.module_tst_v2]"/>
    </do_if>
   </actions>
  </cue>
 </cues>
</mdscript>
'''


class StartDefaultsTests(unittest.TestCase):
    """18 Dec (players' own-company games): X4's player held its start's 17 blueprints + 8 and 1 research more (the stock
    setup script's grant to every new game); players 2..N, with companies of their own, the start's 17 alone."""

    def catalog(self, d, grants=True):
        libraries, scripts = stock_tree(d)
        if grants:
            (scripts / 'base/md/setup.xml').write_text(SETUP_GRANTS, encoding='utf-8')
        return gamestarts.Catalog(libraries, scripts)

    def test_the_grant_is_read_with_the_starts_it_leaves_out(self):
        with tempfile.TemporaryDirectory() as d:
            c = self.catalog(d)
            self.assertEqual(gamestarts.default_grants(c.scripts),
                             {'blueprints': ['module_tst_v1', 'module_tst_v2'], 'research': ['research_tst_venture'],
                              'except': ['beta_start'], 'scenario': True})
            self.assertEqual(c.defaults('alpha_start'), {'blueprints': ['module_tst_v1', 'module_tst_v2'], 'research': ['research_tst_venture']})
            self.assertEqual(c.defaults('beta_start'), {'blueprints': [], 'research': []})     # named by the cue
            self.assertEqual(c.defaults('lesson_start'), {'blueprints': [], 'research': []})   # nosave: a scenario's kind
        with tempfile.TemporaryDirectory() as d:   # no setup script (another game version): no defaults, kits as before
            self.assertEqual(self.catalog(d, grants=False).defaults('alpha_start'), {'blueprints': [], 'research': []})

    def test_three_slots_on_three_starts_each_company_gets_its_own_starts_library(self):
        with tempfile.TemporaryDirectory() as d:
            c = self.catalog(d)
            spec = session_start.build_spec(c, 'war_start', 3, 'factions', {2: 'alpha_start', 3: 'beta_start'})
            kits = {k: spec['slots'][k]['kit'] for k in ('2', '3')}
            # slot 2 (alpha): the start's own lists + X4's defaults for a new game, as X4's own player gets them
            self.assertEqual(kits['2']['blueprints'], ['module_tst_a', 'module_tst_b', 'module_tst_v1', 'module_tst_v2'])
            self.assertEqual(kits['2']['research'], ['research_tst', 'research_tst_venture'])
            # slot 3 (beta): a start the grant leaves out and with no lists of its own: nothing
            self.assertNotIn('blueprints', kits['3'])
            self.assertNotIn('research', kits['3'])
            # the plan the session gives every client carries them (the probe's kit step gives them in the slot's scope)
            plan = identity.validate(identity.build_plan(3, 'factions', kits=[kits['2'], kits['3']]))
            self.assertIn('module_tst_v1', identity.canonical(plan))
            # coop: unchanged (one shared library, X4's player's, which has the defaults)
            coop = session_start.build_spec(c, 'war_start', 3, 'coop', {2: 'alpha_start', 3: 'beta_start'})
            self.assertEqual(coop['slots']['2']['kit']['blueprints'], ['module_tst_a', 'module_tst_b'])
            self.assertEqual(coop['slots']['2']['kit']['research'], ['research_tst'])
            # a slot that leaves the blueprints out by name gets none, defaults included
            left = session_start.build_spec(c, 'war_start', 2, 'factions', {2: 'alpha_start'}, {2: 'blueprints'})
            self.assertNotIn('blueprints', left['slots']['2']['kit'])

    def test_rekit_gives_an_older_sessions_kits_the_defaults(self):
        with tempfile.TemporaryDirectory() as d:
            spec = session_start.build_spec(self.catalog(d, grants=False), 'war_start', 2, 'factions', {2: 'alpha_start'})
        with tempfile.TemporaryDirectory() as d:
            c = self.catalog(d)
            old = {'base_start': 'war_start', 'mode': 'factions', 'slots': json.loads(json.dumps(spec['slots']))}
            self.assertEqual(old['slots']['2']['kit']['blueprints'], ['module_tst_a', 'module_tst_b'])
            new = session_start.rekit(old, c, ())
            self.assertEqual(new['slots']['2']['kit']['blueprints'], ['module_tst_a', 'module_tst_b', 'module_tst_v1', 'module_tst_v2'])
            self.assertEqual(session_start.rekit(new, c, ())['slots']['2']['kit'], new['slots']['2']['kit'])   # once
            # a session made while the kits held the start's own standings only gets X4's for every other faction too
            folder = Path(d) / 'libraries/base/libraries'
            (folder / 'factions.xml').write_text(FACTIONS, encoding='utf-8')
            c = gamestarts.Catalog(Path(d) / 'libraries', Path(d) / 'scripts')
            kit = session_start.rekit(new, c, ())['slots']['2']['kit']
            self.assertTrue(kit['own_standings'])
            self.assertEqual(len(kit['reputation']), 4)

    def test_a_company_of_its_own_gets_the_standings_its_start_has_in_x4_alone(self):
        """Two groups of players and the owner (28 Dec): player 2 'does not get separate reputation': their company had
        player 1's standing toward every faction their own start did not name."""
        with tempfile.TemporaryDirectory() as d:
            self.catalog(d)   # the fixture's files
            root = Path(d) / 'libraries'
            (root / 'base/libraries/factions.xml').write_text(FACTIONS, encoding='utf-8')
            (root / 'ego_dlc_split/libraries/factions.xml').write_text(FACTIONS_SPLIT, encoding='utf-8')
            c = gamestarts.Catalog(root, Path(d) / 'scripts')
            # X4's player's own row, else the faction's row about them, else 0; no locked faction, no company of ours; the DLC's
            # change of a faction this game lacks is left out, its other changes count
            self.assertEqual(c.standings(), {'argon': 0.0, 'outlaw': -0.32, 'split': -0.05, 'teladi': 0.0, 'yaki': -0.1})
            spec = session_start.build_spec(c, 'war_start', 2, 'factions', {2: 'alpha_start'})
            kit = spec['slots']['2']['kit']
            self.assertEqual({r['faction']: r['value'] for r in kit['reputation']},
                             {'argon': 3200, 'outlaw': -320000, 'split': -32000, 'teladi': 0, 'yaki': -100000})   # the start's own list wins
            self.assertTrue(kit['own_standings'])
            P = identity.validate(identity.build_plan(2, 'factions', kits=[kit]))
            heads = [s['head'] for s in identity.steps(P)]
            self.assertIn('tick=20 ordinal=2 step=faction slot=2 faction=x4lan_player2 mirror=0 own=1', heads)   # nothing of player 1's
            self.assertEqual(len([h for h in heads if ' step=reputation ' in h]), 5)
            # one shared company keeps X4's one set: the start's own list alone, and only upward
            coop = session_start.build_spec(c, 'war_start', 2, 'coop', {2: 'alpha_start'})['slots']['2']['kit']
            self.assertNotIn('own_standings', coop)
            self.assertEqual([r['faction'] for r in coop['reputation']], ['argon', 'split'])
            # left out by name (a host who allows no own relations): player 1's, as before
            left = session_start.build_spec(c, 'war_start', 2, 'factions', {2: 'alpha_start'}, {2: 'reputation'})['slots']['2']['kit']
            self.assertFalse({'own_standings', 'reputation'} & set(left))

    def test_a_game_with_more_factions_than_a_kit_holds_keeps_the_starts_own_and_the_hostile_ones(self):
        many = {f'mod_{n:03d}': (-0.5 if n == 99 else 0.0) for n in range(100)}
        rows = gamestarts.kit_reputation({'zzz': 0.1}, many)
        self.assertEqual(len(rows), identity.KIT_ITEMS)
        self.assertEqual(rows, sorted(rows, key=lambda r: r['faction']))
        self.assertIn({'faction': 'mod_099', 'value': -500000}, rows)
        self.assertIn({'faction': 'zzz', 'value': 100000}, rows)


FACTIONS = '''<factions>
 <faction id="player"><relations><relation faction="outlaw" relation="-0.32"/><relation faction="xenon" relation="-1"/></relations></faction>
 <faction id="argon"><relations><relation faction="xenon" relation="-1"/></relations></faction>
 <faction id="outlaw"><relations><relation faction="player" relation="-0.32"/></relations></faction>
 <faction id="teladi"/>
 <faction id="xenon"><relations locked="1"><relation faction="player" relation="-1"/></relations></faction>
 <faction id="x4lan_player2"><relations><relation faction="player" relation="0.75"/></relations></faction>
</factions>'''
FACTIONS_SPLIT = '''<diff>
 <add sel="/factions/faction[@id='court']/relations"><relation faction="argon" relation="0.1"/></add>
 <add sel="/factions/faction[@id='player']/relations"><relation faction="split" relation="-0.05"/></add>
 <add sel="/factions"><faction id="split"><relations><relation faction="player" relation="-0.05"/></relations></faction>
  <faction id="yaki"><relations><relation faction="player" relation="-0.1"/></relations></faction></add>
</diff>'''


def story_catalog(directory, extension='base'):
    libraries, scripts = stock_tree(directory)
    (scripts / 'base/md/gs_station.xml').unlink()
    (scripts / extension / 'md').mkdir(parents=True, exist_ok=True)
    (scripts / extension / 'md/gs_station.xml').write_text(GS_STATION_STORY, encoding='utf-8')
    return gamestarts.Catalog(libraries, scripts)


class StoryTests(unittest.TestCase):
    """A start's story for the player who took that start (slots 2..N): the catalogue's entry, the spec, the generated
    patch and MD. Synthetic data, text only: that X4 applies the patch and runs the instance in the slot's scope is a
    matter of a live run."""

    def test_the_catalogue_names_a_start_script_of_the_stock_shape_only(self):
        with tempfile.TemporaryDirectory() as d:
            c = catalog_in(d)
            self.assertIsNone(c.story('station_start'))   # its Start cue has no signal to replace
            self.assertIsNone(c.story('beta_start'))      # no script
            self.assertIsNone(gamestarts.template(c, 'station_start', world=True)['story'])
        with tempfile.TemporaryDirectory() as d:
            c = story_catalog(d)
            story = {'extension': 'base', 'file': 'gs_station.xml', 'script': 'GS_Station', 'cue': 'Start'}
            self.assertEqual(c.story('station_start'), story)
            self.assertEqual(gamestarts.template(c, 'station_start', world=True)['story'], story)
            self.assertIsNone(gamestarts.template(c, 'alpha_start')['story'])   # class c: its script is rebuilt, not run

    def test_the_base_starts_own_story_is_named_for_player_1(self):
        """The scripts with a cue module="<start>" (and the plots after that start's story) are the base start's own story
        (session_start.base_story): player 1's in every session form, also without a copy of them in another slot (26 Nov:
        the Teladi start's Envoy calls were nobody's and showed on every client)."""
        with tempfile.TemporaryDirectory() as d:
            c = story_catalog(d)
            self.assertEqual(c.story_scripts('station_start'), ['GS_Station'])
            self.assertEqual(c.story_scripts('alpha_start'), ['GS_Alpha'])
            self.assertEqual(c.story_scripts('war_start'), [])     # only a player.module test of another script (Other)
            self.assertEqual(c.story_scripts('beta_start'), [])
            self.assertEqual(session_start.base_story(c, 'station_start'), ['GS_Station'])
            # the Terran cadet's story goes on in Story_Yaki (plot_copies.PLOTS 'yaki' follows that start)
            self.assertEqual(session_start.base_story(c, 'x4ep1_gamestart_terran1'), ['Story_Yaki'])
            spec = session_start.build_spec(c, 'war_start', 2, 'coop', {2: 'station_start'}, {2: 'world'}, story=[2])
            self.assertEqual(spec['base_story'], [])
        # a session registered before the field: the 9.00 catalog's answer for its base start
        self.assertEqual(session_start.session_base_story({'base_start': 'x4ep1_gamestart_dlc_mini_02'}),
                         ['GS_DLC_Mini_02', 'Story_Unbihexium'])
        self.assertEqual(session_start.session_base_story({'base_start': 'x4ep1_gamestart_terran1'}), ['GS_Terran1', 'Story_Yaki'])
        self.assertEqual(session_start.session_base_story({'base_start': 'war_start'}), [])
        self.assertEqual(session_start.session_base_story({'base_start': 'x4ep1_gamestart_terran1', 'base_story': []}), [])
        self.assertEqual(session_start.session_base_story({'base_story': ['GS_Station']}), ['GS_Station'])
        self.assertEqual(session_start.session_base_story(None), [])
        with self.assertRaisesRegex(session_start.SessionError, 'no MD script name'):
            session_start.session_base_story({'base_story': ['GS_Station; os']})

    def test_the_spec_gives_the_story_to_one_slot_and_omit_leaves_it_out(self):
        with tempfile.TemporaryDirectory() as d:
            c = story_catalog(d, 'ego_dlc_split')
            story = {'extension': 'ego_dlc_split', 'file': 'gs_station.xml', 'script': 'GS_Station', 'cue': 'Start'}
            both = ({2: 'station_start', 3: 'station_start'}, {2: 'world', 3: 'world'})
            spec = session_start.build_spec(c, 'war_start', 3, 'coop', *both, story=[2])
            self.assertEqual(spec['slots']['2']['story'], story)
            self.assertIsNone(spec['slots']['3']['story'])
            self.assertEqual(session_start.story_slots(spec['slots']), {2: story})
            # Not asked for and not a start whose story a live run has shown (gamestarts.STORY_DEFAULT): the ship only.
            quiet = session_start.build_spec(c, 'war_start', 3, 'coop', *both)
            self.assertEqual(session_start.story_slots(quiet['slots']), {})
            shown_in = session_start.gamestarts   # the module the spec reads (this file loads its own copy)
            old = shown_in.STORY_DEFAULT
            shown_in.STORY_DEFAULT = frozenset({'station_start'})
            try:   # ...a shown start has it by default: the stock script for the first slot with it, a copy for the next
                shown = session_start.build_spec(c, 'war_start', 3, 'coop', *both)
                self.assertEqual(session_start.story_slots(shown['slots']), {2: story})
                self.assertEqual([e['copy'] for e in shown['slots']['3']['plots']], ['GS_Station_P3'])
                off = session_start.build_spec(c, 'war_start', 2, 'coop', {2: 'station_start'}, {2: 'world,story'})
                self.assertEqual(session_start.story_slots(off['slots']), {})
            finally:
                shown_in.STORY_DEFAULT = old
            # Two players on one start (24 Nov; before, the second was refused: "another player has the story"): the first
            # slot that asks claims the stock script, every later one plays its own copy of it.
            later = session_start.build_spec(c, 'war_start', 3, 'coop', *both, story=[3])
            self.assertEqual(session_start.story_slots(later['slots']), {3: story})
            self.assertNotIn('plots', later['slots']['3'])
            two = session_start.build_spec(c, 'war_start', 3, 'coop', *both, story=[2, 3])
            self.assertEqual(session_start.story_slots(two['slots']), {2: story})
            self.assertIsNone(two['slots']['3']['story'])
            [copy] = two['slots']['3']['plots']
            self.assertEqual({k: copy[k] for k in ('id', 'slot', 'script', 'copy', 'module', 'faction')},
                             {'id': 'story', 'slot': 3, 'script': 'GS_Station', 'copy': 'GS_Station_P3', 'module': 'station_start',
                              'faction': None})
            self.assertNotIn('links', copy)   # no plot continues this start's story
            # A start picked on the Host page (story_if): its story as the slot's own copy from the first slot on; a start
            # without a story gives none and is not refused; --omit K=story still leaves it out.
            picked = session_start.build_spec(c, 'war_start', 3, 'factions', {2: 'station_start', 3: 'beta_start'}, {2: 'world'},
                                              story_if=[2, 3])
            self.assertEqual(session_start.story_slots(picked['slots']), {})
            [own] = picked['slots']['2']['plots']
            self.assertEqual((own['id'], own['copy'], own['module'], own['faction']),
                             ('story', 'GS_Station_P2', 'station_start', session_start.identity.pool(2)))
            self.assertNotIn('plots', picked['slots']['3'])
            out = session_start.build_spec(c, 'war_start', 2, 'coop', {2: 'station_start'}, {2: 'world,story'}, story_if=[2])
            self.assertNotIn('plots', out['slots']['2'])
            self.assertNotIn('plots', two['slots']['2'])
            for args, text in ((((c, 'war_start', 2, 'coop', {2: 'station_start'}, {2: 'world,story'}), dict(story=[2])), 'left out by --omit'),
                               (((c, 'war_start', 2, 'coop', {2: 'station_start'}, {2: 'world,yaki'}), dict(story=[2])),
                                'start station_start has no such plot after its story'),
                               (((c, 'war_start', 2, 'coop', {2: 'beta_start'}), dict(story=[2])), 'has no story script'),
                               (((c, 'war_start', 2, 'coop', {}), dict(story=[2])), 'slot 2 has no per-player start'),
                               (((c, 'war_start', 2, 'coop', {}), dict(story_if=[2])), 'slot 2 has no per-player start')):
                with self.subTest(text=text), self.assertRaises(session_start.SessionError) as caught:
                    session_start.build_spec(*args[0], **args[1])
                self.assertIn(text, str(caught.exception))
            self.assertEqual(session_start.story_slots(None), {})
        with tempfile.TemporaryDirectory() as d:   # a game mod's start keeps its own rules (docs/MODS.md): no copy of its script
            c = story_catalog(d, 'ws_1234567890')
            mod = session_start.build_spec(c, 'war_start', 2, 'coop', {2: 'station_start'}, {2: 'world'}, story_if=[2])
            self.assertEqual((mod['slots']['2']['story'], mod['slots']['2'].get('plots')), (None, None))
            # An older session.json has no story field: no story.
            self.assertEqual(session_start.story_slots({'2': {'gamestart': 'station_start'}}), {})
            for bad in ({'extension': 'not_stock', **{k: story[k] for k in ('file', 'script', 'cue')}}, dict(story, file='../x.xml'),
                        dict(story, script="A' or '"), dict(story, cue=''), dict(story, more=1), 'GS_Station'):
                with self.subTest(bad=bad), self.assertRaises(session_start.SessionError):
                    session_start.story_slots({'2': {'story': bad}})
            with self.assertRaises(session_start.SessionError):
                session_start.story_slots({'2': {'story': story}, '3': {'story': story}})

    def test_a_slot_hull_can_be_another_ship_with_a_library_loadout(self):
        # --hull K=MACRO@LOADOUT (tests of a bridge's consoles, the secondary posts): slot K's ship is that macro at its start's
        # place, made with the library loadout by name and none of the start ship's own entries; the other slots keep theirs;
        # an unsafe macro or loadout name is refused like any hull's.
        with tempfile.TemporaryDirectory() as d:
            c = catalog_in(d)
            args = (c, 'war_start', 3, 'coop', {2: 'alpha_start', 3: 'alpha_start'}, {2: 'inventory,reputation', 3: 'inventory,reputation'})
            plain = session_start.build_spec(*args)
            spec = session_start.build_spec(*args, hulls={2: ('ship_arg_l_destroyer_01_b_macro', 'story_paranid_buccaneer_flagship_destroyer')})
            hull = spec['slots']['2']['hull']
            self.assertEqual((hull['macro'], hull['loadout_ref'], hull['equipment'], hull['software'], hull['thrusters']),
                             ('ship_arg_l_destroyer_01_b_macro', 'story_paranid_buccaneer_flagship_destroyer', [], [], []))
            self.assertEqual({k: hull[k] for k in ('zone', 'sector', 'x', 'y', 'z')},
                             {k: plain['slots']['2']['hull'][k] for k in ('zone', 'sector', 'x', 'y', 'z')})
            self.assertEqual(spec['slots']['3'], plain['slots']['3'])
            md = ET.fromstring(session_start.hulls_md(spec).split('-->', 1)[1])
            ship = [s for s in md.findall('.//create_ship') if 'destroyer' in s.get('macro', '')][0]
            self.assertEqual(ship.find('loadout').get('ref'), "'story_paranid_buccaneer_flagship_destroyer'")
            level = session_start.build_spec(*args, hulls={2: ('ship_gen_m_yacht_01_a_macro', 'level_60')})   # X4's own loadout at a level
            md = ET.fromstring(session_start.hulls_md(level).split('-->', 1)[1])
            ship = [s for s in md.findall('.//create_ship') if 'yacht' in s.get('macro', '')][0]
            self.assertEqual((ship.find('loadout').get('ref'), ship.find('loadout/level').get('exact')), (None, '0.60'))
            schema = md_schema()
            path = Path(d) / 'hulls.xml'
            path.write_text(session_start.hulls_md(level), encoding='utf-8')
            if schema is not None:
                self.assertTrue(schema.validate(etree.parse(str(path))), schema.error_log)
            bare = session_start.build_spec(*args, hulls={2: ('ship_gen_m_yacht_01_a_macro',)})['slots']['2']['hull']   # no loadout: bare
            self.assertEqual((bare['macro'], bare['equipment'], 'loadout_ref' in bare), ('ship_gen_m_yacht_01_a_macro', [], False))
            for bad in (('ship x', 'loadout'), ('ship_arg_l_destroyer_01_b_macro', 'a;b')):
                with self.assertRaises(session_start.SessionError):
                    session_start.build_spec(*args, hulls={2: bad})
        if schema is None:
            self.skipTest(NO_MD_SCHEMA)

    def test_player_one_can_be_put_at_the_helm_of_another_hull(self):
        # --hull 1=MACRO@LOADOUT (several players on one ship: a carrier piloted by player 1): the hull is made beside the
        # player's start ship, the player put at its helm by X4's teleport_player, and the capture answered only once the
        # player pilots it (or -1 after 60 s); the MD validates against the game's schema; the slots' hulls are unchanged.
        schema = md_schema()
        with tempfile.TemporaryDirectory() as d:
            c = catalog_in(d)
            args = (c, 'war_start', 2, 'coop', {2: 'alpha_start'}, {2: 'inventory,reputation'})
            plain = session_start.build_spec(*args)
            spec = session_start.build_spec(*args, hulls={1: ('ship_arg_xl_carrier_01_b_macro', 'story_paranid_buccaneer_flagship_carrier')})
            self.assertEqual(spec['player_hull'], {'macro': 'ship_arg_xl_carrier_01_b_macro', 'seed': session_start.HULL_SEED + 1,
                                                   'loadout_ref': 'story_paranid_buccaneer_flagship_carrier'})
            self.assertEqual(spec['base_ship'], 'ship_arg_xl_carrier_01_b_macro')
            self.assertEqual(spec['slots'], plain['slots'])
            text = session_start.hulls_md(spec)
            path = Path(d) / 'hulls.xml'
            path.write_text(text, encoding='utf-8')
            if schema is not None:
                self.assertTrue(schema.validate(etree.parse(str(path))), schema.error_log)
            md = ET.fromstring(text.split('-->', 1)[1])
            own = [s for s in md.findall('.//create_ship') if 'carrier' in s.get('macro', '')][0]
            self.assertEqual((own.get('zone'), own.find('loadout').get('ref'), own.find('safepos').get('value')),
                             ('player.ship.zone', "'story_paranid_buccaneer_flagship_carrier'", 'player.ship.position'))
            teleport = md.find('.//teleport_player')
            self.assertEqual((teleport.get('object'), teleport.get('control'), teleport.get('instant')), ('$own', 'true', 'true'))
            create = md.find('.//cue[@name="Create"]')
            self.assertIsNone(create.find('actions/raise_lua_event'))   # the answer waits for the seat
            self.assertIsNotNone(md.find('.//cue[@name="OwnSeated"]/actions/raise_lua_event'))
            self.assertIsNotNone(md.find('.//cue[@name="OwnLate"]/delay'))
            self.assertIsNotNone(ET.fromstring(session_start.hulls_md(plain).split('-->', 1)[1]).find('.//cue[@name="Create"]/actions/raise_lua_event'))
            for bad in (('ship x',), ('ship_arg_xl_carrier_01_b_macro', 'a;b')):
                with self.assertRaises(session_start.SessionError):
                    session_start.build_spec(*args, hulls={1: bad})
        if schema is None:
            self.skipTest(NO_MD_SCHEMA)

    def test_a_hull_has_no_pilot_unless_named(self):
        # A stock start's own ship has no NPC pilot, and so has a session hull: no pilot and no order in the generated MD.
        # --piloted K keeps slot K's NPC pilot with its Wait order (the form before); --unpiloted K is what every hull is.
        with tempfile.TemporaryDirectory() as d:
            c = catalog_in(d)
            args = (c, 'war_start', 3, 'coop', {2: 'alpha_start', 3: 'alpha_start'}, {2: 'inventory,reputation', 3: 'inventory,reputation'})
            plain = session_start.build_spec(*args)
            self.assertEqual([plain['slots'][k]['hull']['pilot'] for k in '23'], [False, False])
            self.assertEqual(ET.fromstring(session_start.hulls_md(plain).split('-->', 1)[1]).findall('.//create_ship/pilot'), [])
            self.assertEqual(session_start.build_spec(*args, unpiloted=[2, 3]), plain)
            spec = session_start.build_spec(*args, piloted=[2])
            self.assertNotIn('pilot', spec['slots']['2']['hull'])
            self.assertIs(spec['slots']['3']['hull']['pilot'], False)
            md = ET.fromstring(session_start.hulls_md(spec).split('-->', 1)[1])
            ships = md.findall('.//create_ship')
            self.assertEqual([s.find('pilot') is not None for s in ships], [True, False])
            self.assertEqual(len(md.findall(".//create_order")), 1)
            self.assertEqual(len(md.findall(".//append_to_list[@name='$ships']")), 2)   # both hulls are still counted
            for name in ('unpiloted', 'piloted'):
                with self.subTest(name=name), self.assertRaises(session_start.SessionError) as caught:
                    session_start.build_spec(c, 'war_start', 2, 'coop', {}, **{name: [2]})
                self.assertIn('slot 2 has no per-player start', str(caught.exception))
            with self.assertRaises(session_start.SessionError) as caught:
                session_start.build_spec(*args, unpiloted=[2], piloted=[2])
            self.assertIn('both name slot 2', str(caught.exception))

    def test_the_patch_and_the_begin_script(self):
        base = {'extension': 'base', 'file': 'gs_station.xml', 'script': 'GS_Station', 'cue': 'Start'}
        dlc = {'extension': 'ego_dlc_terran', 'file': 'gs_terran1.xml', 'script': 'GS_Terran1', 'cue': 'Start'}
        files = session_start.story_files({2: dlc, 4: base})
        # A patch of another extension's file lies under extensions/<that extension>/ of ours; a base file at its own path.
        self.assertEqual(sorted(files), ['extensions/ego_dlc_terran/md/gs_terran1.xml', 'md/gs_station.xml', 'md/x4lan_story.xml'])
        self.assertEqual(session_start.story_files({}), {})
        diff = ET.fromstring(files['md/gs_station.xml'].split('-->', 1)[1])
        sel = "/mdscript/cues/cue[@name='Start']"
        # No module, its own signal, nothing else: the cue stays the static cue X4 wrote (an instance of it loses the
        # signals to cues of branches that have not started: the first live run).
        self.assertEqual([(e.tag, e.get('sel'), e.get('type')) for e in diff],
                         [('remove', sel + '/@module', None), ('replace', sel + '/conditions', None)])
        self.assertNotIn('instantiate', files['md/gs_station.xml'])
        self.assertEqual([c.tag for c in diff[1].find('conditions')], ['event_cue_signalled'])
        self.assertEqual(diff[1].find('conditions')[0].attrib, {})   # its own signal, nobody else's
        md = ET.fromstring(files['md/x4lan_story.xml'].split('-->', 1)[1])
        cue = md.find('cues/cue')
        self.assertEqual((md.get('name'), cue.get('name'), cue.get('instantiate')), ('X4LAN_Story', 'Begin', 'true'))
        self.assertEqual(cue.find('conditions/event_object_signalled').attrib, {'object': 'player.galaxy', 'param': "'x4lan_story'"})
        branches = {e.get('value'): e for e in cue.find('actions') if e.tag == 'do_elseif'}
        self.assertEqual(sorted(branches), ['$slot == 2', '$slot == 4'])
        self.assertEqual(branches['$slot == 2'].find('signal_cue_instantly').get('cue'), 'md.GS_Terran1.Start')
        self.assertEqual(branches['$slot == 4'].find('signal_cue_instantly').get('cue'), 'md.GS_Station.Start')
        # Once per slot: the list is asked before any branch and filled in the branch.
        tags = [e.tag for e in cue.find('actions')]
        self.assertEqual(tags, ['set_value', 'do_if', 'do_if', 'do_elseif', 'do_elseif', 'do_else'])
        self.assertEqual(cue.find('actions')[2].get('value'), 'md.$X4LAN_StoryBegun.indexof.{$slot}')
        self.assertEqual(branches['$slot == 2'][0].attrib, {'name': 'md.$X4LAN_StoryBegun', 'exact': '$slot'})

    def test_the_capture_overlay_and_the_session_carry_the_story(self):
        with tempfile.TemporaryDirectory() as d:
            c = story_catalog(d, 'ego_dlc_split')
            spec = session_start.build_spec(c, 'war_start', 2, 'coop', {2: 'station_start'}, {2: 'world'}, story=[2])
            dll = Path(d) / 'fixed.dll'
            dll.write_bytes(b'fixed')
            out = session_start.build_capture(spec, dll, Path(d) / 'cap')
            manifest = json.loads((out / 'x4lane-manifest.json').read_text())
            for name, text in session_start.story_files(session_start.story_slots(spec['slots'])).items():
                self.assertEqual((out / name).read_text(encoding='utf-8'), text)
                self.assertEqual(manifest[name], hashlib.sha256((out / name).read_bytes()).hexdigest())
            self.assertTrue((out / 'extensions/ego_dlc_split/md/gs_station.xml').is_file())
            with self.assertRaises(session_start.SessionError):   # never over a file of the overlay
                session_start.write_story_files(out, session_start.story_slots(spec['slots']))
            plain = session_start.build_spec(c, 'war_start', 2, 'coop', {2: 'station_start'}, {2: 'world'})
            out = session_start.build_capture(plain, dll, Path(d) / 'cap2')
            self.assertFalse((out / 'md/x4lan_story.xml').exists())
            self.assertFalse((out / 'extensions').exists())


class CaptureScriptTests(unittest.TestCase):
    def capture(self, config=''):
        lua = LuaRuntime(unpack_returned_tuples=True)
        lua.execute(CAPTURE_HARNESS)
        lua.execute(config)
        lua.execute(CAPTURE)
        lua.execute('''update()
          callbacks['X4LAN_NativeGate.Ready'](nil,12);now=10;update()
          callbacks['X4LAN_NativeGate.Attention'](nil,12);update()''')
        return lua

    def test_hulls_are_requested_after_the_fixture_check_and_the_save_waits_for_them(self):
        lua = self.capture('X4LAN_CONFIG.native_gate_snapshot_hulls=2')
        g = lua.globals()
        self.assertEqual(list(g.raised.values()), ['X4LAN_NativeGate/Spawn', 'X4LAN_NativeGate/InspectAttention', 'X4LAN_SessionHulls/Create#2'])
        lua.execute('update();update()')
        self.assertIsNone(g.saved)   # no answer yet: no save
        lua.execute("callbacks['X4LAN_SessionHulls.Ready'](nil,2);update();update();update()")
        self.assertEqual(g.saved, 'save_009')
        logs = '\n'.join(g.logs.values())
        self.assertIn('NATIVE_SNAPSHOT HULLS_REQUEST count=2', logs)
        self.assertIn('NATIVE_SNAPSHOT HULLS_READY count=2', logs)
        self.assertLess(logs.index('HULLS_READY'), logs.index('SAVE_REQUEST'))

    def test_from_a_save_the_fixture_is_respawned_and_the_result_is_another_slot(self):
        """native_gate_snapshot_from_save (x4ls resume): no Spawn (the game is a loaded one): three seconds after the first
        frame the MD cue Respawn, a second later RestoreActors (which answers Ready), then the attention check, the hulls and
        the save as in a capture, into save_010 (save_009 is the save that was loaded). Synthetic: a stand-in UI."""
        lua = LuaRuntime(unpack_returned_tuples=True)
        lua.execute(CAPTURE_HARNESS)
        lua.execute('X4LAN_CONFIG.native_gate_snapshot_from_save=true;X4LAN_CONFIG.native_gate_snapshot_hulls=1;now=517')
        lua.execute(CAPTURE)
        g = lua.globals()
        lua.execute('update();now=519;update()')
        self.assertEqual(list(g.raised.values()), [])   # the loaded game's first seconds
        lua.execute('now=520.5;update();update()')
        self.assertEqual(list(g.raised.values()), ['X4LAN_NativeGate/Respawn'])   # RestoreActors a second later
        lua.execute('now=521.6;update()')
        self.assertEqual(list(g.raised.values()), ['X4LAN_NativeGate/Respawn', 'X4LAN_NativeGate/RestoreActors'])
        lua.execute("callbacks['X4LAN_NativeGate.Ready'](nil,12);now=524;update()")
        lua.execute("callbacks['X4LAN_NativeGate.Attention'](nil,12);update()")
        lua.execute("callbacks['X4LAN_SessionHulls.Ready'](nil,1);update();update();update()")
        self.assertEqual(list(g.raised.values()), ['X4LAN_NativeGate/Respawn', 'X4LAN_NativeGate/RestoreActors',
                                                   'X4LAN_NativeGate/InspectAttention', 'X4LAN_SessionHulls/Create#1'])
        self.assertEqual(g.saved, 'save_010')
        lua.execute("callbacks['gameSaved'](nil,true)")
        logs = '\n'.join(g.logs.values())
        self.assertIn('NATIVE_SNAPSHOT LOADED id=war_start', logs)
        self.assertIn('NATIVE_SNAPSHOT SAVED slot=save_010', logs)
        self.assertNotIn('NATIVE_SNAPSHOT ERROR', logs)
        # A loaded save without a player ship or the fixture's MD state: no answer, the capture stops loudly after 30 s.
        lua = LuaRuntime(unpack_returned_tuples=True)
        lua.execute(CAPTURE_HARNESS)
        lua.execute('X4LAN_CONFIG.native_gate_snapshot_from_save=true;now=517')
        lua.execute(CAPTURE)
        lua.execute('update();now=521;update();now=523;update();now=552;update()')
        self.assertTrue(any('NATIVE_SNAPSHOT ERROR' in line and 'gave no fixture' in line for line in lua.globals().logs.values()))

    def test_the_save_waits_while_x4_allows_none(self):
        # The Terran cadet start: its wingmate speaks from second 6 and X4 allows no save until the line is over.
        lua = self.capture()
        g = lua.globals()
        lua.execute('IsSavingPossible=function() return false end;update();update();now=20;update()')
        self.assertIsNone(g.saved)
        self.assertEqual(sum('NATIVE_SNAPSHOT SAVE_WAIT' in line for line in g.logs.values()), 1)
        lua.execute('IsSavingPossible=function() return true end;update()')
        self.assertEqual(g.saved, 'save_009')
        # ...and not for ever: 180 s of game time, then the capture stops loudly.
        lua = self.capture()
        lua.execute('IsSavingPossible=function() return false end;update();update();now=191;update()')
        self.assertIsNone(lua.globals().saved)
        self.assertTrue(any('ERROR' in line and 'native saving unavailable' in line for line in lua.globals().logs.values()))

    def test_the_save_wait_says_x4s_reason(self):
        """4 Dec 2026, a host's capture of the Terran cadet start: 180 s without a save and no row said why. The rows
        now carry X4's own reason (what its options menu says on Save), whether a conversation runs and the queued
        notifications; a new reason is said again. Synthetic: X4's functions stood in."""
        lua = self.capture()
        g = lua.globals()
        lua.execute("""reason='conversationactive'
          local C=require('ffi').C
          C.GetSaveInquiryReason=function() return reason end
          C.IsConversationActive=function() return reason=='conversationactive' end
          C.GetNumNotifications=function() return 2 end
          IsSavingPossible=function() return false end;update();update();now=20;update()""")
        rows = [line for line in g.logs.values() if 'NATIVE_SNAPSHOT' in line]
        self.assertTrue(any('SAVE_WAIT' in r and 'reason=conversationactive conversation=true notifications=2' in r for r in rows), rows)
        self.assertFalse(any('SAVE_REFUSED' in r for r in rows))       # the same reason: said once
        lua.execute("reason='interactivenotification';now=25;update();now=200;update()")
        rows = [line for line in g.logs.values() if 'NATIVE_SNAPSHOT' in line]
        self.assertTrue(any('SAVE_REFUSED time=25 reason=interactivenotification conversation=false' in r for r in rows), rows)
        self.assertTrue(any('ERROR' in r and 'native saving unavailable (reason=interactivenotification' in r for r in rows), rows)
        # an X4 without those functions: the wait goes on as before, the reason unknown
        lua = self.capture()
        lua.execute('IsSavingPossible=function() return false end;update();update()')
        rows = [line for line in lua.globals().logs.values() if 'SAVE_WAIT' in line]
        self.assertTrue(rows and rows[0].endswith('reason=? conversation=? notifications=?'), rows)
        # a test's shorter wait (X4LS_TEST_CAPTURE_SAVE_WAIT): the refusal ends the capture after that many game seconds
        lua = self.capture('X4LAN_CONFIG.native_gate_snapshot_save_wait=5')
        lua.execute('IsSavingPossible=function() return false end;update();update();now=14.5;update()')
        self.assertFalse(any('ERROR' in line for line in lua.globals().logs.values()))
        lua.execute('now=15.5;update()')                               # SAVE_WAIT at second 10
        self.assertTrue(any('ERROR' in line and 'native saving unavailable' in line for line in lua.globals().logs.values()))

    def test_a_save_x4_takes_back_is_asked_for_again(self):
        """27 Dec 2026, a Terran cadet start: X4 allowed the save, its wingmate's call began, and X4's second question three
        frames later said no (gameSaved with false). The start stood paused for the launcher's whole 15 minutes. Now the
        pause goes, the call ends, and the save is asked for again. Synthetic: X4's functions stood in."""
        lua = self.capture()
        g = lua.globals()
        lua.execute('update();update()')
        self.assertEqual((g.saved, g.saves, g.paused), ('save_009', 1, True))
        lua.execute("IsSavingPossible=function() return false end;callbacks['gameSaved'](nil,false)")
        self.assertFalse(g.paused)                                     # else the call never ends
        rows = '\n'.join(g.logs.values())
        self.assertIn('NATIVE_SNAPSHOT SAVE_FAILED count=1 time=10 reason=', rows)
        lua.execute('update();real=100.5;update()')
        self.assertFalse(any('SAVE_WAIT' in line for line in g.logs.values()))   # not asked in the same second
        lua.execute('real=101.1;now=11;update();now=20;update()')
        self.assertEqual(g.saves, 1)                                   # the call runs: no save asked
        self.assertEqual(sum('NATIVE_SNAPSHOT SAVE_WAIT' in line for line in g.logs.values()), 1)
        lua.execute('IsSavingPossible=function() return true end;now=21;update()')
        self.assertEqual((g.saves, g.paused), (2, True))
        lua.execute("callbacks['gameSaved'](nil,true);update();real=200;update()")
        self.assertEqual(g.saves, 2)
        rows = '\n'.join(g.logs.values())
        self.assertIn('NATIVE_SNAPSHOT SAVED slot=save_009 time=21 failed=1', rows)
        self.assertNotIn('ERROR', rows)

    def test_a_save_that_fails_every_time_stops_the_capture_loudly(self):
        lua = self.capture()
        g = lua.globals()
        lua.execute("""update();update()
          for i=1,9 do callbacks['gameSaved'](nil,0);real=real+2;now=now+2;update() end""")
        self.assertEqual(g.saves, 5)
        errors = [line for line in g.logs.values() if 'NATIVE_SNAPSHOT ERROR' in line]
        self.assertEqual(len(errors), 1, errors)
        self.assertIn('native snapshot save failed 5 times', errors[0])

    def test_a_failed_or_missing_hull_stops_the_capture_loudly(self):
        lua = self.capture('X4LAN_CONFIG.native_gate_snapshot_hulls=2')
        lua.execute("update();callbacks['X4LAN_SessionHulls.Ready'](nil,-1);update();update()")
        self.assertIsNone(lua.globals().saved)
        self.assertTrue(any('ERROR' in line and 'session hulls incomplete: -1 of 2' in line for line in lua.globals().logs.values()))
        # Without hulls the capture saves as before.
        lua = self.capture()
        lua.execute('update();update()')
        self.assertEqual(lua.globals().saved, 'save_009')
        self.assertEqual(sum('SessionHulls' in r for r in lua.globals().raised.values()), 0)
        for value in ('0', '16', '1.5', "'2'"):
            with self.subTest(value=value), self.assertRaises(LuaError):
                self.capture('X4LAN_CONFIG.native_gate_snapshot_hulls=' + value)


FIXTURE = [f'{0xa000 + i:016x}' for i in range(1, 13)]


def session_save(directory, start='war_start', hulls=(('ship_tst_s_fighter_01_a_macro', 'zone001_cluster_90_sector001_macro', 'cluster_90_sector001_macro'),),
                 owner='player'):
    ships = ''.join(f'<component id="[0x{0xa000 + i:x}]" class="ship_s" owner="{"argon" if i <= 6 else "xenon"}" '
                    f'macro="{"ship_arg_s_fighter_01_a_macro" if i <= 6 else "ship_xen_s_fighter_01_a_macro"}">'
                    '<movement class="navigation"/></component>' for i in range(1, 13))
    player = ('<component class="ship_s" id="[0xae79c]" macro="ship_tst_s_scout_01_a_macro"><component class="cockpit" id="[0xae79f]">'
              '<component class="player" id="[0x11e12]"/></component></component>')
    far = ''.join(f'<component class="sector" macro="{sector}" id="[0x{0xc10 + i:x}]"><component class="zone" macro="{zone}" id="[0x{0xd10 + i:x}]">'
                  f'<component class="ship_s" id="[0x{0xb000 + i:x}]" macro="{macro}" owner="{owner}"/></component></component>'
                  for i, (macro, zone, sector) in enumerate(hulls))
    fixture = ''.join(f'<value type="component" value="[0x{0xa000 + i:x}]"/>' for i in range(1, 13))
    hull_refs = ''.join(f'<value type="component" value="[0x{0xb000 + i:x}]"/>' for i in range(len(hulls)))
    xml = (f'<savegame><info><game id="X4" version="900" build="611726" time="7.1" start="{start}" seed="276944566"/></info>'
           '<universe><component class="cluster" id="[0x5]"><component class="sector" macro="cluster_93_sector001_macro" id="[0xc01]">'
           f'<component class="zone" macro="tempzone" id="[0xd01]">{ships}{player}</component></component>{far}</component></universe>'
           f'<script><refs type="list"><ref id="77">{fixture}</ref><ref id="78">{hull_refs}</ref></refs></script>'
           '<md><script name="X4LAN_NativeGate"><cue name="Spawn" state="complete"><vars><value name="$ships" type="list" value="77"/>'
           '</vars></cue></script><script name="X4LAN_SessionHulls"><cue name="Create" state="complete"><vars>'
           '<value name="$ships" type="list" value="78"/><value name="$failed" type="string" value=""/></vars></cue></script></md></savegame>')
    path = Path(directory) / 'save_009.xml.gz'
    with gzip.open(path, 'wt') as stream:
        stream.write(xml)
    return path


BASE_CONFIG = identity_tests.BASE_CONFIG


def make_base(root, sha):
    base = Path(root) / 'base'
    for sub in ('ui', 'native', 'md'):
        (base / sub).mkdir(parents=True)
    (base / 'ui/config.lua.append').write_text(BASE_CONFIG.replace('a' * 64, sha))
    (base / 'ui/native_gate_probe.lua').write_text('-- old probe\n')
    (base / 'native/x4lan_gate_64.dll').write_bytes(b'old dll')
    (base / 'md/native_gate_battle.xml').write_text('<mdscript/>\n')
    (base / 'ui.xml.files').write_text('ui/native_gate_probe.lua\n')
    return base


class RegisterTests(unittest.TestCase):
    def setUp(self):
        self.dir = tempfile.TemporaryDirectory()
        self.root = Path(self.dir.name)
        self.catalog = catalog_in(self.root / 'stock')
        self.spec = session_start.build_spec(self.catalog, 'war_start', 2, 'coop', {2: 'alpha_start'}, {2: 'inventory,reputation'})

    def tearDown(self):
        self.dir.cleanup()

    def register(self, **kw):
        save_dir = self.root / f'save{len(list(self.root.glob("save*")))}'
        save_dir.mkdir()
        return session_start.register(self.spec, session_save(save_dir, **kw))

    def test_register_reads_start_fixture_and_hulls_and_hashes_the_save(self):
        s = self.register()
        # A new spec's session has no fixture (fixture 'none'); one made before 24 Nov reads the save's twelve.
        self.assertEqual((s['base_start'], s['player_ship'], s['player_sector'], s['fixture'], s['fixture_form']),
                         ('war_start', '00000000000ae79c', 'cluster_93_sector001_macro', [], 'none'))
        save_dir = self.root / 'save-old'
        save_dir.mkdir()
        old = session_start.register({k: v for k, v in self.spec.items() if k != 'fixture'}, session_save(save_dir))
        self.assertEqual((old['fixture'], old['fixture_form']), (FIXTURE, 'battle'))
        self.assertEqual(s['hulls'], {'2': '000000000000b000'})
        self.assertEqual(s['snapshot']['sha256'], hashlib.sha256(Path(s['snapshot']['path']).read_bytes()).hexdigest())
        self.assertEqual(s['slots']['2']['kit']['gamestart'], 'alpha_start')
        self.assertEqual((s['base_story'], old['base_story']), ([], []))   # war_start has no story script of its own
        cases = [(dict(start='beta_start'), 'not the session base start war_start'),
                 (dict(hulls=()), 'session hulls, the spec 1'),
                 (dict(hulls=(('ship_other_macro', 'zone001_cluster_90_sector001_macro', 'cluster_90_sector001_macro'),)), "'macro'"),
                 (dict(hulls=(('ship_tst_s_fighter_01_a_macro', 'tempzone', 'cluster_90_sector001_macro'),)), "'zone'"),
                 (dict(owner='argon'), "'owner'")]
        for kw, text in cases:
            with self.subTest(text=text), self.assertRaises(session_start.SessionError) as caught:
                self.register(**kw)
            self.assertIn(text, str(caught.exception))

    def write_session(self):
        session = self.register()
        path = self.root / 'session.json'
        path.write_text(json.dumps(session))
        return path, session

    def test_kits_are_made_again_without_a_capture(self):
        """A session registered with the inventory left out gets it: the same save, the same hulls, a new kit."""
        path, session = self.write_session()
        self.assertEqual(session['slots']['2']['kit']['omitted'], ['inventory', 'reputation'])
        again = session_start.rekit(session_start.session_of(path), self.catalog, ['inventory'])
        kit = again['slots']['2']['kit']
        self.assertEqual((kit['inventory'], kit['omitted'], kit['money']), ([{'ware': 'inv_tst', 'amount': 2}], ['reputation'], 7000))
        self.assertEqual((again['snapshot'], again['hulls']), (session['snapshot'], session['hulls']))
        self.assertNotIn('inventory', session['slots']['2']['kit'])            # the given session is not changed
        plan = identity.build_plan(2, 'coop', ships=['00000000000ae79c', '000000000000b000'], occupied_ship='00000000000ae79c', kits=[kit])
        self.assertTrue(identity.canonical(identity.validate(plan)).endswith(':omit=reputation:inv=inv_tst/2'))
        self.assertEqual(session_start.rekit(again, self.catalog, ['inventory']), again)   # again: nothing more to do
        with self.assertRaises(session_start.SessionError) as caught:
            session_start.rekit(session, self.catalog, ['ship'])
        self.assertIn('unknown parts', str(caught.exception))
        # Reputation applies in coop now: a session made with it left out and a kit made with it are different kits.
        with self.assertRaises(session_start.SessionError) as caught:
            session_start.rekit(session, self.catalog, ['reputation'])
        self.assertIn('another kit than the session holds', str(caught.exception))
        other = json.loads(json.dumps(session))
        other['slots']['2']['kit']['money'] = 1
        with self.assertRaises(session_start.SessionError) as caught:
            session_start.rekit(other, self.catalog, ['inventory'])
        self.assertIn('another kit than the session holds', str(caught.exception))
        out = self.root / 'again.json'
        self.assertEqual(session_start.main(['kits', '--libraries', str(self.catalog.libraries), '--scripts', str(self.catalog.scripts), '--session', str(path),
                                             '--out', str(out)]), 0)
        self.assertEqual(json.loads(out.read_text())['slots']['2']['kit']['inventory'], [{'ware': 'inv_tst', 'amount': 2}])

    def test_rebase_and_players_overlay_take_the_session_save_and_its_kits(self):
        path, session = self.write_session()
        sha = session['snapshot']['sha256']
        base = make_base(self.root / 'b', 'a' * 64)
        rebased = session_start.rebase(session_start.session_of(path), base, self.root / 'rebased')
        self.assertIn(f'native_gate_snapshot_sha = "{sha}"', (rebased / 'ui/config.lua.append').read_text())
        args = players.defaults(players.build_parser().parse_args(['overlay', '--session', str(path), '--base', str(rebased),
                                                                  '--out', str(self.root / 'o'), '--probe', str(DEV / 'native_gate_probe.lua'),
                                                                  '--players', '2', '--mode', 'coop', '--source', 'none']))
        out, plan = players.build_overlay(args)
        self.assertEqual([s['ship'] for s in plan['slots']], ['00000000000ae79c', '000000000000b000'])
        self.assertEqual(plan['kits'], [session['slots']['2']['kit']])
        self.assertEqual(json.loads((out / 'session.json').read_text())['snapshot']['sha256'], sha)
        self.assertIn('kits=2:alpha_start:money=7000', identity.canonical(identity.validate(plan)))
        self.assertFalse((out / 'libraries').exists())   # coop: the money is the player's own account
        # The unrebased base boots another save: refused.
        args = players.defaults(players.build_parser().parse_args(['overlay', '--session', str(path), '--base', str(base),
                                                                  '--out', str(self.root / 'o2'), '--probe', str(DEV / 'native_gate_probe.lua'),
                                                                  '--players', '2', '--mode', 'coop', '--source', 'none']))
        with self.assertRaises(ValueError) as caught:
            players.build_overlay(args)
        self.assertIn('rebase it', str(caught.exception))
        changed = dict(session, snapshot=dict(session['snapshot'], sha256='0' * 64))
        with self.assertRaises(session_start.SessionError):
            session_start.rebase(changed, base, self.root / 'r2')

    def test_factions_kits_ship_the_pool_library_with_own_accounts(self):
        # The wallet step sets x4lan_player<k>'s OWN account; a frozen base predates the pool accounts, so the overlay
        # carries this tree's library (16 pool factions, each <account amount="0" />).
        self.spec = session_start.build_spec(self.catalog, 'war_start', 2, 'factions', {2: 'alpha_start'},
                                             {2: 'blueprints,inventory,known,research'})
        path, session = self.write_session()
        rebased = session_start.rebase(session_start.session_of(path), make_base(self.root / 'b', 'a' * 64), self.root / 'rebased')
        args = players.defaults(players.build_parser().parse_args(['overlay', '--session', str(path), '--base', str(rebased),
                                                                  '--out', str(self.root / 'o'), '--probe', str(DEV / 'native_gate_probe.lua'),
                                                                  '--players', '2', '--mode', 'factions', '--source', 'none']))
        out, plan = players.build_overlay(args)
        library = out / 'libraries/factions.xml'
        self.assertEqual(library.read_bytes(), (session_start.EXTENSION / 'libraries/factions.xml').read_bytes())
        pool = [f for f in ET.fromstring(library.read_text(encoding='utf-8')).iter('faction') if f.get('id', '').startswith('x4lan_player')]
        self.assertEqual([[a.get('amount') for a in f.findall('account')] for f in pool], [['0']] * 16)
        self.assertIn('libraries/factions.xml', json.loads((out / 'x4lane-manifest.json').read_text()))
        steps = identity.steps(identity.validate(plan))
        self.assertIn('step=wallet slot=2 wallet=x4lan_player2 op=set money=7000', ' '.join(s['head'] for s in steps))
        self.assertTrue(any(n.startswith('wallet: libraries/factions.xml') for n in players.session_notes(args, plan)))
        self.assertTrue(players.wallet_library(plan))
        self.assertFalse(players.wallet_library(dict(plan, kits=[])))
        self.assertFalse(players.wallet_library(dict(plan, mode='coop')))

    def test_a_session_overlay_listens_for_its_milestones_and_a_continued_one_restores(self):
        """Every session overlay has the milestone MD and its watches (tools/dev/native_gate_milestones.py); a continued session
        (x4ls continue: no kits, a 'continue' block) gives no kit, begins no story again and arms the restore."""
        path, session = self.write_session()
        rebased = session_start.rebase(session_start.session_of(path), make_base(self.root / 'b', 'a' * 64), self.root / 'rebased')
        session['base_start'] = 'x4ep1_gamestart_terran1'   # a session of the Terran cadet start: slot 1 plays its story
        path.write_text(json.dumps(session))

        def build(session_path, out, *extra):
            args = players.defaults(players.build_parser().parse_args(['overlay', '--session', str(session_path), '--base', str(rebased),
                                                                      '--out', str(self.root / out), '--probe', str(DEV / 'native_gate_probe.lua'),
                                                                      '--players', '2', '--mode', 'coop', '--source', 'none', *extra]))
            return players.build_overlay(args)
        out, plan = build(path, 'o')
        config = (out / 'ui/config.lua.append').read_text()
        self.assertIn("X4LAN_CONFIG.native_gate_milestones = {save=true,watch={{'terran_cadet',1,1},", config)
        self.assertTrue((out / 'md/x4lan_milestones.xml').is_file())
        self.assertIn('md/x4lan_milestones.xml', json.loads((out / 'x4lane-manifest.json').read_text()))
        self.assertNotIn('native_gate_continue', config)
        out, _ = build(path, 'o-off', '--milestone-saves', 'off')
        self.assertIn('native_gate_milestones = {save=false,', (out / 'ui/config.lua.append').read_text())
        continued = json.loads(json.dumps(session))
        continued['slots']['2']['kit'] = None
        continued['continue'] = {'format': 'X4LAN_CONTINUE_1', 'name': 'terran_cadet-M1-slot2',
                                 'slots': {'2': {'inventory': [{'ware': 'inv_tst', 'amount': 2}]}}}
        cpath = self.root / 'continued.json'
        cpath.write_text(json.dumps(continued))
        out, plan = build(cpath, 'o-continued')
        config = (out / 'ui/config.lua.append').read_text()
        self.assertEqual(plan.get('kits', []), [])
        self.assertIn("X4LAN_CONFIG.native_gate_continue = {name='terran_cadet-M1-slot2',slots={[2]={inventory={{'inv_tst',2}},"
                      'blueprints={},research={}}}}', config)
        self.assertNotIn('native_gate_story =', config)

    def test_our_scripts_ask_a_later_players_copies_by_the_names_they_have(self):
        """A place that began anew has its copies under other names (plot_copies.suffix). Diplomacy's embassy, the research and who brought
        the Terran station home are asked by our own static scripts, and those knew the first names alone (second reading, 31 Dec)."""
        sys.path.insert(0, str(Path(__file__).resolve().parent))
        import test_native_gate_plot_copies as plot_tests
        copies, stock = session_start.plot_copies, 'X4Ep1_Mentor_Subscriptions'
        path, session = self.write_session()
        rebased = session_start.rebase(session_start.session_of(path), make_base(self.root / 'b', 'a' * 64), self.root / 'rebased')
        config = rebased / 'ui/config.lua.append'   # a real session's base: the default stack's scripts are shipped, too
        config.write_text(config.read_text() + "X4LAN_CONFIG.slot = 'p1'\nX4LAN_CONFIG.port = 47000\nX4LAN_CONFIG.token = 'x'\n")
        data = plot_tests.game_data(self.root / 'plots')

        def build(out, turn):
            e = copies.entry('hq', 2, data, turn=turn)
            session['slots']['2'].update(plots=[e], **({'turn': turn} if turn else {}))
            path.write_text(json.dumps(session))
            args = players.defaults(players.build_parser().parse_args(['overlay', '--session', str(path), '--base', str(rebased),
                                                                      '--out', str(self.root / out), '--probe', str(DEV / 'native_gate_probe.lua'),
                                                                      '--players', '2', '--mode', 'coop', '--source', 'none']))
            made = players.build_overlay(args)[0]
            return {f.relative_to(made).as_posix(): f.read_text(encoding='utf-8') for f in made.rglob('*.xml')}
        first, later, again = build('one', None), build('two', 3), build('three', None)
        self.assertEqual(first, again)   # the files the overlays share were not written into
        made = {'md/x4lan_story.xml', 'md/x4lan_milestones.xml'}   # from the session's own copies: their names already
        changed = {name for name in first if first[name] != later.get(name)} - made
        self.assertEqual(changed, {'md/npc_agent.xml', 'md/diplomacy.xml', 'md/setup.xml', 'extensions/ego_dlc_terran/md/story_hq_discovery.xml',
                                   'md/x4lan_research_p2.xml', 'md/x4lan_timelines_p2.xml'})
        for name in changed:
            self.assertIn(stock + '_T3_P2', later[name])
            self.assertNotRegex(later[name], stock + r'_P2(?!\w)')
            self.assertEqual(later[name].replace('_T3_P2', '_P2'), first[name])
            ET.fromstring(later[name].encode('utf-8'))

    def test_a_session_without_a_fixture_is_played_calm(self):
        """A session registered without a fixture (x4ls new-session since 24 Nov) is valid, and its play overlay sends no
        Attack orders; an older session with the battle fixture keeps the battle."""
        path, session = self.write_session()
        self.assertEqual((session['fixture_form'], session['fixture']), ('none', []))
        self.assertEqual(session_start.session_of(path)['fixture'], [])

        def lines_of(data):
            path.write_text(json.dumps(data))
            a = players.defaults(players.build_parser().parse_args(['plan', '--session', str(path), '--players', '2', '--mode', 'coop',
                                                                     '--source', 'stock', '--stock-script', 'demo']))
            return players.config_block(a)[0]
        self.assertIn('X4LAN_CONFIG.native_gate_battle_engage = false', lines_of(session))
        battle = lines_of(dict(session, fixture_form='battle', fixture=FIXTURE))
        self.assertNotIn('X4LAN_CONFIG.native_gate_battle_engage = false', battle)
        with self.assertRaisesRegex(Exception, 'invalid saved IDs'):   # a battle session needs its twelve
            lines_of(dict(session, fixture_form='battle'))

    def test_builder_session_defaults_and_refusals(self):
        path, session = self.write_session()

        def args(*extra):
            return players.defaults(players.build_parser().parse_args(['plan', '--session', str(path), *extra]))
        a = args('--players', '2', '--mode', 'coop', '--source', 'stock', '--stock-script', 'demo')
        lines, plan, _ = players.config_block(a)
        self.assertIn("X4LAN_CONFIG.native_gate_pilot_slots = {'00000000000ae79c','000000000000b000'}", lines)
        self.assertEqual(plan['kits'][0]['slot'], 2)
        self.assertNotIn('starts', plan)   # the hull is already at its start in the save
        self.assertIn('--session', players.echo_args(a))
        self.assertTrue(any('session: base start war_start' in n for n in players.session_notes(a, plan)))
        # Two sectors: slot 1's (the save's player sector) and the hull's start sector.
        self.assertEqual(players.slot_sectors(a, a.ships, [], {}), {1: 'cluster_93_sector001_macro', 2: 'cluster_90_sector001_macro'})
        for extra, text in ((('--players', '2', '--mode', 'factions', '--source', 'none'), 'not 2 in factions'),
                            (('--players', '3', '--mode', 'coop', '--source', 'none'), '2 players in coop mode, not 3'),
                            (('--players', '2', '--mode', 'coop', '--source', 'script'), 'needs --source stock or none'),
                            (('--players', '2', '--mode', 'coop', '--source', 'none', '--ships', '00000000000ae79c,0000000000176ad5'), 'session hulls'),
                            (('--players', '2', '--mode', 'coop', '--source', 'none', '--occupied-ship', '0000000000176ad5'), 'occupied ship')):
            with self.subTest(text=text), self.assertRaises(ValueError) as caught:
                args(*extra)
            self.assertIn(text, str(caught.exception))
        out = io.StringIO()
        with contextlib.redirect_stderr(out), self.assertRaises(SystemExit):
            players.main(['plan', '--session', str(path), '--players', '3', '--mode', 'coop'])
        self.assertIn('2 players in coop mode', out.getvalue())


# ---------------------------------------------------------------- identity plan kits

KIT_F = {'slot': 2, 'gamestart': 'alpha_start', 'money': 7000, 'reputation': [{'faction': 'argon', 'value': 3200}, {'faction': 'split', 'value': -32000}],
         'omitted': ['blueprints', 'inventory', 'known', 'research']}
KIT_INVENTORY = [{'ware': 'inv_tst', 'amount': 2}, {'ware': 'weapon_tst_laser', 'amount': 1}]   # a start's wares for the slot's own player
KIT_C = {'slot': 2, 'gamestart': 'alpha_start', 'money': 7000, 'blueprints': ['module_tst_a', 'module_tst_b'], 'research': ['research_tst'],
         'known': {'sectors': ['cluster_90_sector001_macro', 'cluster_97_sector001_macro'], 'faction': 'argon', 'shipyards': True},
         'omitted': ['inventory', 'reputation']}


def lua_core():
    lua = LuaRuntime(unpack_returned_tuples=True)
    lua.execute(CORE)
    return lua, lua.globals().X4LAN_PLAYER_IDENTITY_CORE


def lua_validate(lua, K, plan):
    result = K.validate(lua.eval(identity.lua_literal(plan)))
    return result if isinstance(result, tuple) else (result, None)


class KitPlanTests(unittest.TestCase):
    def plans(self):
        return [identity.build_plan(2, 'factions', kits=[KIT_F]), identity.build_plan(3, 'factions', kits=[dict(KIT_F, slot=3), dict(KIT_F, slot=2, reputation=[])]),
                identity.build_plan(2, 'coop', kits=[KIT_C]), identity.build_plan(3, 'coop', kits=[KIT_C, dict(KIT_C, slot=3, known={'sectors': ['cluster_01_sector001_macro'], 'shipyards': False})]),
                identity.build_plan(2, 'coop', kits=[{'slot': 2, 'gamestart': 'beta_start', 'money': 0}]),
                identity.build_plan(2, 'coop', kits=[dict(KIT_C, omitted=['reputation'], inventory=KIT_INVENTORY)]),
                identity.build_plan(2, 'factions', kits=[dict(KIT_F, omitted=['blueprints', 'known', 'research'], inventory=KIT_INVENTORY)]),
                identity.build_plan(2, 'coop', kits=[dict(KIT_C, omitted=['inventory'], reputation=KIT_F['reputation'])]),   # coop takes a start's reputation
                # factions: a start's blueprints and research are the slot's faction's own
                identity.build_plan(2, 'factions', kits=[dict(KIT_F, omitted=['inventory', 'known'], blueprints=['module_tst_a'], research=['research_tst'])]),
                identity.build_plan(3, 'factions', kits=[dict(KIT_F, own_standings=True), dict(KIT_F, slot=3)])]   # slot 2's whole standings, 3's list alone

    def test_a_factions_kit_carries_its_library_without_identity_steps(self):
        """Coop gives a start's blueprints and research to the one shared library by identity steps; in factions mode the
        plan carries them for the probe (given inside the slot's scope, to its faction's own library): no step."""
        P = identity.validate(self.plans()[8])
        self.assertIn(':bp=module_tst_a:rs=research_tst:', identity.canonical(P))
        self.assertEqual([s['step'] for s in identity.steps(P) if s['step'] in ('blueprint', 'research')], [])
        coop = identity.steps(identity.validate(self.plans()[2]))
        self.assertEqual([s['step'] for s in coop if s['step'] in ('blueprint', 'research')], ['blueprint', 'blueprint', 'research'])

    def test_lua_and_python_agree_on_kit_text_digest_and_steps(self):
        lua, K = lua_core()
        for plan in self.plans():
            P = identity.validate(plan)
            with self.subTest(plan=identity.canonical(P)[-80:]):
                LP, why = lua_validate(lua, K, plan)
                self.assertIsNone(why)
                self.assertEqual(K.canonical(LP), identity.canonical(P))
                steps = K.steps(LP, identity.digest(P))
                self.assertEqual([steps[i].head for i in range(1, len(steps) + 1)], [s['head'] for s in identity.steps(P)])
        # A kit's inventory is part of the text (and so of the digest); a kit without one keeps its earlier text.
        with_inventory = identity.canonical(identity.validate(self.plans()[5]))
        self.assertTrue(with_inventory.endswith(':omit=reputation:inv=inv_tst/2+weapon_tst_laser/1'), with_inventory[-80:])
        self.assertNotIn(':inv=', identity.canonical(identity.validate(self.plans()[2])))
        self.assertEqual(identity.validate(self.plans()[6])['kits'][0]['inventory'], KIT_INVENTORY)
        # Standings of its own are part of the text; nothing is copied for that company alone; a kit without them keeps its text.
        P = identity.validate(self.plans()[9])
        self.assertIn(':omit=blueprints+inventory+known+research:own=1;3:', identity.canonical(P))
        self.assertFalse(identity.canonical(P).endswith(':own=1'))
        self.assertEqual([s['text'] for s in identity.steps(P) if s['step'] == 'faction'],
                         ['faction=x4lan_player2 mirror=0 own=1', 'faction=x4lan_player3 mirror=1'])
        LP, _ = lua_validate(lua, K, self.plans()[9])
        steps = K.steps(LP, identity.digest(P))
        self.assertEqual([(steps[i].step, steps[i].mirror, steps[i].own) for i in range(1, len(steps) + 1) if steps[i].step in ('faction', 'reputation')],
                         [('faction', 0, 1), ('faction', 1, None)] + [('reputation', None, 1)] * 2 + [('reputation', None, None)] * 2)
        # A plan without kits keeps its earlier text and digest.
        self.assertNotIn('kits', identity.canonical(identity.validate(identity.build_plan(2, 'coop'))))

    def test_coop_takes_a_starts_reputation_as_a_raise_of_the_shared_faction(self):
        P = identity.validate(identity.build_plan(2, 'coop', kits=[dict(KIT_C, omitted=['inventory'], reputation=KIT_F['reputation'])]))
        heads = [s['head'] for s in identity.steps(P) if s['step'].startswith('reputation')]
        self.assertEqual(['step=reputation_raise ' in h for h in heads], [True, True], heads)   # never the factions mode's set
        self.assertTrue(heads[0].endswith('faction=player other=argon value=3200') and heads[1].endswith('faction=player other=split value=-32000'), heads)
        self.assertIn(':rep=argon/3200+split/-32000:', identity.canonical(P))
        factions = identity.validate(identity.build_plan(2, 'factions', kits=[KIT_F]))
        self.assertEqual({s['step'] for s in identity.steps(factions) if s['step'].startswith('reputation')}, {'reputation'})
        # the MD half: its own branch, the shared faction, both directions, only upward
        md = (ROOT/'tools/dev/native_gate_player_identity.xml').read_text(encoding='utf-8')
        branch = md[md.index("$a.$step == 'reputation_raise'"):md.index("$a.$step == 'reputation'\"")]
        self.assertIn('exact="faction.player"', branch)
        self.assertEqual(branch.count('<set_faction_relation'), 2)
        self.assertEqual(branch.count('lt $a.$value - 0.000001'), 4)      # each direction guarded, and the readback of both

    def test_kit_steps_follow_the_relations_in_slot_order(self):
        P = identity.validate(identity.build_plan(2, 'factions', kits=[KIT_F]))
        self.assertEqual([s['step'] for s in identity.steps(P)],
                         ['begin', 'faction', 'ship', 'ship', 'relation', 'kit', 'wallet', 'reputation', 'reputation', 'end'])
        heads = [s['head'] for s in identity.steps(P)]
        self.assertIn('tick=20 ordinal=6 step=kit slot=2 gamestart=alpha_start faction=x4lan_player2 omitted=blueprints+inventory+known+research', heads)
        self.assertIn('tick=20 ordinal=7 step=wallet slot=2 wallet=x4lan_player2 op=set money=7000', heads)
        self.assertIn('tick=20 ordinal=9 step=reputation slot=2 faction=x4lan_player2 other=split value=-32000', heads)
        P = identity.validate(identity.build_plan(2, 'coop', kits=[KIT_C]))
        self.assertEqual([s['step'] for s in identity.steps(P)],
                         ['begin', 'ship', 'ship', 'kit', 'wallet', 'blueprint', 'blueprint', 'research', 'known_sector', 'known_sector', 'known', 'end'])
        self.assertIn('step=wallet slot=2 wallet=player op=add money=7000', ' '.join(s['head'] for s in identity.steps(P)))
        self.assertTrue(identity.canonical(P).endswith('|kits=2:alpha_start:money=7000:rep=-:bp=module_tst_a+module_tst_b:rs=research_tst'
                                                       ':known=argon/1/cluster_90_sector001_macro+cluster_97_sector001_macro:omit=inventory+reputation'))

    def test_invalid_kits_refuse_with_the_same_reason_in_lua_and_python(self):
        lua, K = lua_core()
        f, c = identity.build_plan(3, 'factions'), identity.build_plan(2, 'coop')

        def kit(plan, **fields):
            out = json.loads(json.dumps(plan))
            row = dict(KIT_F if plan['mode'] == 'factions' else KIT_C)
            row.update(fields)
            for key in [k for k, v in fields.items() if v is None]:
                del row[key]
            out['kits'] = [row]
            return out

        def two(plan, a, b):
            out = json.loads(json.dumps(plan))
            out['kits'] = [a, b]
            return out
        bad = [(dict(f, kits={'slot': 2}), 'kits'), (kit(f, colour=1), 'key_unknown'), (kit(f, slot=1), 'kit_slot'), (kit(f, slot=4), 'kit_slot'),
               (two(f, KIT_F, KIT_F), 'kit_duplicate'), (kit(identity.build_plan(3, 'factions', occupied_ship='0000000000176ad5'), slot=2), 'kit_player_slot'),
               (kit(f, gamestart='Bad_Start'), 'kit_gamestart'), (kit(f, gamestart=None), 'kit_gamestart'), (kit(f, money=-1), 'kit_money'),
               (kit(f, money=10 ** 12 + 1), 'kit_money'), (kit(f, money=True), 'kit_money'),
               (kit(f, reputation={'faction': 'argon'}), 'kit_reputation'),
               (kit(f, reputation=[{'faction': 'player', 'value': 1}]), 'kit_faction'), (kit(f, reputation=[{'faction': 'x4lan_player3', 'value': 1}]), 'kit_faction'),
               (kit(f, reputation=[{'faction': 'argon', 'value': 1000001}]), 'kit_value'),
               (kit(f, reputation=[{'faction': 'split', 'value': 1}, {'faction': 'argon', 'value': 1}]), 'kit_order'),
               (kit(f, reputation=[{'faction': 'argon', 'value': 1, 'x': 2}]), 'key_unknown'),
               (kit(f, blueprints=['b', 'a'], omitted=['inventory']), 'kit_order'), (kit(c, blueprints=['b', 'a']), 'kit_order'),
               (kit(c, research=['A']), 'kit_ware'), (kit(c, blueprints=['w'] * 65), 'kit_wares'),
               (kit(c, known={'sectors': [], 'shipyards': True}), 'kit_known'), (kit(c, known={'sectors': ['x'], 'shipyards': True}), 'kit_known'),
               (kit(c, known={'sectors': ['cluster_01_sector001_macro'] * 2, 'shipyards': True}), 'kit_known'),
               (kit(c, known={'sectors': ['cluster_01_sector001_macro'], 'shipyards': 1}), 'kit_known'),
               (kit(c, known={'sectors': ['cluster_01_sector001_macro'], 'shipyards': True, 'faction': 'player'}), 'kit_faction'),
               (kit(c, known={'sectors': ['cluster_01_sector001_macro'], 'shipyards': True, 'pos': 1}), 'key_unknown'),
               (kit(c, omitted=['reputation', 'inventory']), 'kit_omitted'), (kit(c, omitted=['ship']), 'kit_omitted'),
               (kit(c, omitted=['blueprints', 'inventory', 'reputation']), 'kit_omitted_conflict'),
               (kit(c, inventory=KIT_INVENTORY), 'kit_omitted_conflict'),                        # given and named as left out
               (kit(c, omitted=['reputation'], inventory={'ware': 'inv_tst'}), 'kit_inventory'),
               (kit(c, omitted=['reputation'], inventory=[{'ware': 'inv_tst'}]), 'kit_amount'),
               (kit(c, omitted=['reputation'], inventory=[{'ware': 'inv_tst', 'amount': 1, 'x': 1}]), 'key_unknown'),
               (kit(c, omitted=['reputation'], inventory=[{'ware': 'Inv', 'amount': 1}]), 'kit_ware'),
               (kit(c, omitted=['reputation'], inventory=[{'ware': 'inv_tst', 'amount': 0}]), 'kit_amount'),
               (kit(c, omitted=['reputation'], inventory=[{'amount': 2}]), 'kit_ware'),
               (kit(c, omitted=['reputation'], inventory=[{'ware': 'inv_tst', 'amount': 1000001}]), 'kit_amount'),
               (kit(c, omitted=['reputation'], inventory=[{'ware': 'inv_b', 'amount': 1}, {'ware': 'inv_a', 'amount': 1}]), 'kit_order'),
               (kit(c, omitted=['reputation'], inventory=[{'ware': 'inv_a', 'amount': 1}, {'ware': 'inv_a', 'amount': 1}]), 'kit_order'),
               (kit(c, omitted=['reputation'], inventory=[{'ware': 'inv_%02d' % i, 'amount': 1} for i in range(65)]), 'kit_inventory')]
        for plan, reason in bad:
            with self.subTest(reason=reason):
                with self.assertRaises(identity.Refused) as caught:
                    identity.validate(plan)
                self.assertEqual(str(caught.exception), reason)
                self.assertEqual(lua_validate(lua, K, plan)[1], reason)

    def test_wallet_money_reaches_md_in_two_exact_parts(self):
        # Live l2a: the old step read a pool account back through (money / 1ct)i, a 32-bit integer. The start's whole
        # credits now travel as mega (millions) and units (the rest), each below 2^24 (exact even as a 32-bit float);
        # MD rebuilds the money value as (mega)i * 1000000Cr + (units)i * 1Cr. Lua and Python split alike.
        lua, K = lua_core()
        for money in (0, 1, 7000, 999_999, 1_000_000, 16_777_216, 123_456_789_012, identity.MONEY_MAX - 1, identity.MONEY_MAX):
            for mode, kit in (('factions', KIT_F), ('coop', KIT_C)):
                with self.subTest(money=money, mode=mode):
                    plan = identity.build_plan(2, mode, kits=[dict(kit, money=money)])
                    P = identity.validate(plan)
                    py = [s for s in identity.steps(P) if s['step'] == 'wallet'][0]
                    LP, why = lua_validate(lua, K, plan)
                    self.assertIsNone(why)
                    steps = K.steps(LP, identity.digest(P))
                    lw = [steps[i] for i in range(1, len(steps) + 1) if steps[i].step == 'wallet'][0]
                    self.assertEqual((lw.mega, lw.units), (py['mega'], py['units']))
                    self.assertEqual(py['mega'] * 1_000_000 + py['units'], money)
                    self.assertTrue(0 <= py['mega'] <= 1_000_000 and 0 <= py['units'] < 1_000_000 < 2 ** 24)
                    self.assertIsNone(getattr(lw, 'cents', None))
                    self.assertTrue(py['head'].endswith(f'money={money}'))   # the head (and the plan text) keep whole credits


class KitGlueTests(unittest.TestCase):
    def test_clients_raise_identical_kit_steps_with_md_values_and_compare(self):
        for mode, kit in (('factions', KIT_F), ('coop', KIT_C)):
            with self.subTest(mode=mode):
                plan = identity.build_plan(2, mode, kits=[kit])
                clients = [identity_tests.Client(k, plan, clients=2) for k in (1, 2)]
                states = identity_tests.run(clients, 31)
                self.assertTrue(all(len(s) == 1 for s in states), [s for s in states if len(s) != 1])
                heads = [s['head'] for s in identity.steps(identity.validate(plan))]
                for client in clients:
                    events = list(client.lua.globals().events.values())
                    self.assertEqual([e.head for e in events], heads)
                    wallet = [e for e in events if e.step == 'wallet'][0]
                    self.assertEqual((wallet.faction, wallet.op, wallet.mega, wallet.units),
                                     ('x4lan_player2', 'set', 0, 7000) if mode == 'factions' else ('player', 'add', 0, 7000))
                    if mode == 'factions':
                        self.assertEqual([(e.faction, e.other, e.value) for e in events if e.step == 'reputation'],
                                         [('x4lan_player2', 'argon', 0.0032), ('x4lan_player2', 'split', -0.032)])
                    else:
                        self.assertEqual([e.ware for e in events if e.step in ('blueprint', 'research')], ['module_tst_a', 'module_tst_b', 'research_tst'])
                        self.assertEqual([e.knownsector for e in events if e.step == 'known_sector'],
                                         ['cluster_90_sector001_macro', 'cluster_97_sector001_macro'])
                        known = [e for e in events if e.step == 'known'][0]
                        self.assertEqual((known.count, known.kfaction, known.hasfaction, known.shipyards), (2, 'argon', 1, 1))
                    self.assertEqual([e.gamestart for e in events if e.step == 'kit'], ['alpha_start'])
                    self.assertIn('PLAYER_IDENTITY READY tick=30', client.log())
                ok, details = identity.compare([c.log() for c in clients], plan)
                self.assertTrue(ok, details)

    def test_a_refused_kit_step_is_said_and_ends_nobodys_game(self):
        plan = identity.build_plan(2, 'coop', kits=[KIT_C])
        refused = [s['ordinal'] for s in identity.steps(identity.validate(plan)) if s['step'] == 'known'][0]
        client = identity_tests.Client(1, plan, clients=2)
        identity_tests.run([client], 31, refuse=refused)
        self.assertIn(f'PLAYER_IDENTITY FAULT step=known slot=2 answer={refused}:refused_', client.log())
        # A pool faction without its own account (live l2a) refuses the wallet step loudly.
        lua, K = lua_core()
        plan = identity.build_plan(2, 'factions', kits=[KIT_F])
        LP, _ = lua_validate(lua, K, plan)
        steps = K.steps(LP, identity.digest(identity.validate(plan)))
        rows = [f'{i}|applied|-' for i in range(1, len(steps) + 1)]
        wallet = [i for i in range(1, len(steps) + 1) if steps[i].step == 'wallet'][0]
        rows[wallet - 1] = f'{wallet}|refused_wallet_account|account=none'
        self.assertEqual(list(K.results(steps, lua.table_from(rows))[1].values()), [f'{wallet}:refused_wallet_account'])


class KitMdTests(unittest.TestCase):
    def test_md_copies_nothing_and_gives_no_licence_before_own_standings(self):
        root = ET.fromstring(IDENTITY_MD.read_text(encoding='utf-8'))
        steps = {e.get('value'): e for e in root.iter('do_elseif')}
        faction = steps["$a.$step == 'faction'"]
        self.assertEqual([e.get('exact') for e in faction.iter('do_all') if 'own' in e.get('exact')], ['if $a.$own == 1 then 0 else 2'])
        self.assertEqual(len([e for e in faction.iter('do_if') if e.get('value') == '$a.$mirror == 1']), 1)
        first = steps["$a.$step == 'reputation'"].find('do_if')   # X4's own row of a faction this game lacks or locks: no refusal
        self.assertTrue(first.get('value').startswith('$a.$own == 1 and '))
        self.assertIn("'unchanged'", ET.tostring(first, encoding='unicode'))
        self.assertIn('own=step.own or 0', (DEV / 'native_gate_player_identity.lua').read_text(encoding='utf-8'))

    def test_md_applies_every_kit_step_with_a_readback(self):
        text = IDENTITY_MD.read_text(encoding='utf-8')
        root = ET.fromstring(text)
        for step in ('kit', 'wallet', 'reputation', 'blueprint', 'research', 'known_sector', 'known'):
            self.assertIn(f"$a.$step == '{step}'", text)
        for result in ('refused_wallet_invalid', 'refused_wallet_account', 'refused_wallet_range', 'refused_wallet_readback',
                       'refused_relation_readback', 'refused_blueprint_readback',
                       'refused_research_readback', 'refused_known_invalid', 'refused_known_readback', 'refused_ware_invalid'):
            self.assertIn(f"'{result}'", text)
        self.assertEqual([r.get('ref') for r in root.iter('run_actions')], ['md.LIB_Generic.UncoverMap_SectorsAndGates'])
        # Factions: money moves through the player's wallet into slot k's account and back out, and each of the two reads
        # back what moved (its result). The third is a station's surplus, which goes to its own company; nothing else pays.
        self.assertEqual([(t.get('from'), t.get('to'), t.get('result')) for t in root.iter('transfer_money')],
                         [('faction.player', '$f', '$moved'), ('$f', 'faction.player', '$moved'), ('$s', '$f', None)])
        self.assertEqual([r.get('money') for r in root.iter('reward_player')], ['$want', '$delta', '-$moved'])

    def test_md_wallet_uses_only_an_own_account_bounded_and_in_money_units(self):
        # Live l2a: x4lan_player2 had no own account, so .money answered X4's dummy account (a large random sum) and the
        # (money / 1ct)i readback printed -1638158336. The step now checks the account kind first and never converts
        # money through the 32-bit (..)i.
        text = IDENTITY_MD.read_text(encoding='utf-8')
        root = ET.fromstring(text)
        step = [e for e in root.iter('do_elseif') if e.get('value') == "$a.$step == 'wallet'"]
        self.assertEqual(len(step), 1)
        block = ET.tostring(step[0], encoding='unicode')
        self.assertNotRegex(text, r'1(ct|Cr)\)i')
        self.assertNotIn('$a.$cents', text)
        self.assertIn('($a.$mega)i * 1000000Cr + ($a.$units)i * 1Cr', block)
        # Order of the branches: invalid, then the account kind (before any read of the slot account), then add / set.
        branches = [e for e in step[0] if e.tag in ('do_if', 'do_elseif', 'do_else')]
        self.assertEqual([(b.tag, b.get('value')) for b in branches[-4:]],
                         [('do_if', branches[-4].get('value')), ('do_elseif', 'not $f.hasownaccount'), ('do_elseif', "$a.$op == 'add'"), ('do_else', None)])
        self.assertIn('$want gt $cap', branches[-4].get('value'))
        self.assertNotIn('$f.money', ET.tostring(branches[-4], encoding='unicode') + branches[-4].get('value'))
        self.assertEqual([s.get('exact') for s in branches[-3].iter('set_value') if s.get('name') == '$result'], ["'refused_wallet_account'"])
        before = block[:block.index('not $f.hasownaccount')]
        self.assertNotIn('$f.money', before)
        self.assertIn('<set_value name="$cap" exact="1000000Cr * 1000000" />', block)   # 1e12 Cr, no literal past 32 bits
        # set: the slot account must be in 0..cap before anything moves; readbacks compare money values.
        set_branch = ET.tostring(branches[-1], encoding='unicode')
        self.assertLess(set_branch.index('$was gt $cap'), set_branch.index('<reward_player'))
        self.assertLess(set_branch.index('$was gt $cap'), set_branch.index('<transfer_money'))
        self.assertIn('$f.money != $want or player.money != $before or $moved != (if $delta lt 0Cr then -$delta else $delta)', set_branch)
        self.assertIn('$f.money != $before + $want', ET.tostring(branches[-2], encoding='unicode'))
        for detail in [s.get('exact') for s in step[0].iter('set_value') if s.get('name') == '$detail']:
            self.assertTrue(detail == "'account=none'" or detail.startswith("'account=own "), detail)
            self.assertNotRegex(detail, r'\)i\b')
        self.assertEqual([a.get('wares') for a in root.iter('add_blueprints')], ['$w'])
        self.assertEqual([a.get('ware') for a in root.iter('add_research')], ['$w'])
        # still one APPLIED line per step; the others are CompanyStationOfficers' row (a station given its missing officers),
        # StartCopyStations' row (a copied station given its paid plot), CompanyBuildManagers' row (a storage given its
        # missing manager) and CompanyStationSurplus' two (that it stands, and a payment)
        # (and CompaniesHostNothing's, once for each session: tests/test_native_gate_company_hosts.py)
        self.assertEqual(text.count('<debug_text '), 7)
        self.assertEqual(text.count('[X4LAN] PLAYER_IDENTITY_APPLIED'), 1)
        self.assertNotIn('add_inventory', text)            # P_k is not reachable from MD: inventory is never applied here


# More synthetic starts (own text): a start docked in its ship at a station, one standing on a station beside a ship its
# script docks there, a custom-editor-like start that names a sector only, one whose ship has a library loadout, paint,
# equipment mods and a crew, and one with a ship part this reader does not know.
MORE_STARTS = """
 <gamestart id="dock_start" group="1">
  <location galaxy="xu_ep2_universe_macro" zone="zone001_cluster_98_sector001_macro" station="station_tst_macro" room="dockingbay_tst_macro"><player/></location>
  <player macro="character_tst_macro" money="10"><ship macro="ship_tst_s_fighter_02_a_macro"/></player>
 </gamestart>
 <gamestart id="walk_start" group="1">
  <location galaxy="xu_ep2_universe_macro" sector="cluster_98_sector001_macro" station="station_tst_hq_macro"><player disembarked="true"/>
   <interior module="m_tst_macro" room="room_tst_macro"/></location>
  <player macro="character_tst_macro" money="20"/>
 </gamestart>
 <gamestart id="sector_start" group="1">
  <location galaxy="xu_ep2_universe_macro" sector="cluster_99_sector001_macro"/>
  <player macro="character_tst_macro" money="30"><ship macro="ship_tst_s_scout_01_a_macro"><loadout/></ship></player>
 </gamestart>
 <gamestart id="parts_start" group="1">
  <location galaxy="xu_ep2_universe_macro" zone="zone001_cluster_97_sector001_macro"><position x="1" y="2" z="3"/></location>
  <player macro="character_tst_macro" money="40">
   <ship macro="ship_tst_m_bomber_01_a_macro">
    <loadout ref="tst_library_loadout"/>
    <modification paint="paintmod_tst"/>
    <modification><equipment><engine ware="mod_engine_tst"/><shield ware="mod_shield_tst"/><shield ware="mod_shield_tst"/></equipment></modification>
    <people people="tst_veteran_crew"/>
   </ship>
  </player>
 </gamestart>
 <gamestart id="odd_start" group="1">
  <location galaxy="xu_ep2_universe_macro" zone="zone001_cluster_97_sector001_macro"/>
  <player macro="character_tst_macro" money="1"><ship macro="ship_tst_s_scout_01_a_macro"><modification><weird/></modification></ship></player>
 </gamestart>
"""
SEATED_TEST = {'walk_start': ('ship_tst_s_seat_01_a_macro', 'the ship the test start docks beside the player')}


def more_catalog(directory):
    libraries, scripts = stock_tree(directory)
    path = libraries / 'base/libraries/gamestarts.xml'
    path.write_text(path.read_text(encoding='utf-8').replace('</gamestarts>', MORE_STARTS + '</gamestarts>'), encoding='utf-8')
    return gamestarts.Catalog(libraries, scripts)


class StartFormTests(unittest.TestCase):
    """The starts that put the player docked or on foot, a sector without a place, the ship parts beside the loadout
    (fork B of the mission sweep, 23 Nov 2026). Synthetic data and a synthetic capture UI: the code paths, not the game."""

    # the test's copy of the catalogue module and the one the session tool imports
    TABLES = (gamestarts.SEATED_STARTS, session_start.gamestarts.SEATED_STARTS)

    def setUp(self):
        self.dir = tempfile.TemporaryDirectory()
        self.root = Path(self.dir.name)
        self.seated = [dict(table) for table in self.TABLES]
        for table in self.TABLES:
            table.update(SEATED_TEST)
        self.catalog = more_catalog(self.root / 'stock')

    def tearDown(self):
        for table, before in zip(self.TABLES, self.seated):
            table.clear()
            table.update(before)
        self.dir.cleanup()

    def test_a_docked_start_and_a_seated_start_can_be_the_session_base(self):
        dock, walk = self.catalog.record('dock_start'), self.catalog.record('walk_start')
        self.assertEqual(gamestarts.base_form(dock), 'docked')
        self.assertIsNone(gamestarts.session_base_refusal(dock))
        self.assertEqual(gamestarts.base_form(walk), 'foot')   # 15 Dec: on foot where X4 put it, the ship slot 1's
        with mock.patch.dict(os.environ, {'X4LS_START_SEAT': '1'}):
            self.assertEqual(gamestarts.base_form(walk), 'seat')   # the form before: seated and undocked
        self.assertIsNone(gamestarts.session_base_refusal(walk))
        for table in self.TABLES:
            table.pop('walk_start')
        # on foot without a ship of its start: shipless (15 Dec, Queen's Herald / Stranded / Boso), a place needed
        self.assertEqual(gamestarts.base_form(walk), 'shipless')
        self.assertIsNone(gamestarts.session_base_refusal(walk))
        walk['player']['location'].pop('zone', None)
        walk['player']['location'].pop('sector', None)
        self.assertIsNone(gamestarts.base_form(walk))
        self.assertIn('ship of its start to seat it in (on_foot)', gamestarts.session_base_refusal(walk))
        self.assertEqual(gamestarts.base_form(self.catalog.record('war_start')), 'space')

    def test_the_spec_names_the_base_form_and_the_seat(self):
        # a docked start is seated too: its location may put the player beside the ship in the docking bay (intro)
        spec = session_start.build_spec(self.catalog, 'dock_start', 2, 'coop', {})
        self.assertEqual((spec['base_form'], spec['base_ship']), ('docked', 'ship_tst_s_fighter_02_a_macro'))
        self.assertEqual(spec['base_seat']['macro'], 'ship_tst_s_fighter_02_a_macro')
        spec = session_start.build_spec(self.catalog, 'walk_start', 2, 'coop', {})
        self.assertEqual((spec['base_form'], spec['base_ship']), ('foot', 'ship_tst_s_seat_01_a_macro'))
        self.assertEqual(spec['base_seat']['macro'], 'ship_tst_s_seat_01_a_macro')
        spec = session_start.build_spec(self.catalog, 'war_start', 2, 'coop', {})
        self.assertEqual(spec['base_form'], 'space')

    def test_the_foot_capture_leaves_the_player_on_foot_and_names_the_start_ship_in_the_save(self):
        """15 Dec (starts-2): an on-foot start with a ship of its own (trade, scientist, terran2) begins where X4 put the
        player: the capture only finds that ship and keeps it in a completed cue's variable (slot 1's ship, read by
        snapshot_header); no seat, no undock, no fixture, the Spawn needs no player ship."""
        spec = session_start.build_spec(self.catalog, 'walk_start', 2, 'coop', {})
        self.assertEqual(spec['base_form'], 'foot')
        out = session_start.build_capture(spec, None, self.root / 'cap-foot')
        md = (out / 'md/native_gate_battle.xml').read_text(encoding='utf-8')
        spawn_text = md.split('<cue name="Spawn"')[1].split('<cue name="Engage"')[0]
        self.assertIn('<do_if value="player.module == \'walk_start\'">', spawn_text)
        self.assertNotIn('<warp', spawn_text)
        self.assertIn('<do_all exact="0" counter="$i">', spawn_text)
        config = (out / 'ui/config.lua.append').read_text(encoding='utf-8')
        self.assertIn('native_gate_snapshot_seat = "ship_tst_s_seat_01_a_macro"', config)
        self.assertNotIn('native_gate_snapshot_undock', config)
        self.assertIn('native_gate_snapshot_no_fixture = true', config)
        seat = ET.fromstring((out / 'md/x4lan_session_seat.xml').read_text(encoding='utf-8').split('\n', 2)[2])
        self.assertEqual([c.get('name') for c in seat.iter('cue')], ['Foot', 'Seat'])
        self.assertEqual(list(seat.iter('teleport_player')), [])
        self.assertEqual(list(seat.iter('dismiss_pilot')), [])
        self.assertEqual(next(seat.iter('set_value')).attrib, {'name': 'Foot.$ship', 'exact': '$ships.{1}'})
        self.assertEqual(next(seat.iter('raise_lua_event')).get('param'), 'if Foot.$ship? and Foot.$ship.exists then 1 else 0')
        command = session_start.capture_command(spec, out, self.root / 'collect')
        self.assertIn('NATIVE_SNAPSHOT SEATED', command)
        self.assertNotIn('UNDOCKED', command)

    def test_the_shipless_capture_moves_and_seats_nothing_and_registers_the_placeholder(self):
        """15 Dec (starts-3): a shipless start: no seat MD, no undock, no fixture, the Spawn needs no player ship; the
        session's player ship is the gate's placeholder (late hull of slot 1), never the ship the player stands in."""
        for table in self.TABLES:
            table.pop('walk_start')
        spec = session_start.build_spec(self.catalog, 'walk_start', 2, 'coop', {})
        self.assertEqual((spec['base_form'], spec.get('base_seat')), ('shipless', None))
        out = session_start.build_capture(spec, None, self.root / 'cap-shipless')
        md = (out / 'md/native_gate_battle.xml').read_text(encoding='utf-8')
        spawn_text = md.split('<cue name="Spawn"')[1].split('<cue name="Engage"')[0]
        self.assertIn('<do_if value="player.module == \'walk_start\'">', spawn_text)
        self.assertNotIn('<warp', spawn_text)
        self.assertFalse((out / 'md/x4lan_session_seat.xml').exists())
        config = (out / 'ui/config.lua.append').read_text(encoding='utf-8')
        self.assertNotIn('native_gate_snapshot_seat', config)
        self.assertNotIn('native_gate_snapshot_undock', config)
        command = session_start.capture_command(spec, out, self.root / 'collect')
        self.assertNotIn('NATIVE_SNAPSHOT SEATED', command)
        header = {'start': 'walk_start', 'seed': '1', 'build': '2',
                  'player': {'ship': None, 'macro': None, 'sector': 'cluster_1_sector001_macro', 'aboard': False,
                             'room': '00000000000000e1', 'place': 'room', 'shipless': True}}
        with mock.patch.object(session_start.scenarios, 'snapshot_header', return_value=header) as read, \
                mock.patch.object(session_start.scenarios, 'digest', return_value='0' * 64):
            save = self.root / 'shipless.xml.gz'
            save.write_bytes(b'x')
            got = session_start.register(spec, save)
        read.assert_called_with(save, shipless=True)
        self.assertEqual((got['player_ship'], got['shipless'], got['player_sector']),
                         (gamestarts.SHIPLESS_SHIP, True, 'cluster_1_sector001_macro'))
        self.assertEqual(gamestarts.SHIPLESS_SHIP, f'{0x7f4c415445000000 + 1:016x}')   # milestone.late_hull(1)

    def test_foot_ship_reads_the_capture_ship_from_the_save(self):
        save = self.root / 'foot.xml.gz'
        with gzip.open(save, 'wt', encoding='utf-8') as f:
            f.write('<savegame>\n<md>\n<script name="Other">\n<cue name="Foot" state="complete">\n<vars>\n'
                    '<value name="$ship" type="component" value="[0x99]"/>\n</vars>\n</cue>\n</script>\n'
                    '<script name="X4LAN_SessionSeat">\n<cues>\n<cue name="Foot" state="complete" id="7">\n<vars>\n'
                    '<value name="$ship" type="component" value="[0x7f4c1a2b]"/>\n</vars>\n</cue>\n</cues>\n</script>\n</md>\n</savegame>\n')
        self.assertEqual(session_start.scenarios.foot_ship(save), '000000007f4c1a2b')
        empty = self.root / 'none.xml.gz'
        with gzip.open(empty, 'wt', encoding='utf-8') as f:
            f.write('<savegame>\n<md>\n<script name="X4LAN_SessionSeat">\n<cue name="Foot" state="complete">\n</cue>\n</script>\n</md>\n</savegame>\n')
        self.assertIsNone(session_start.scenarios.foot_ship(empty))

    def test_the_docked_capture_moves_ship_and_fixture_to_the_free_space_nearest_the_undocked_ship(self):
        """23 Nov 2026, live: the intro start's capture (form docked) waited 900 s after GAMESTART: its location names a
        docking bay room without docked="true", and the guard asked for player.ship.dock. The guard now asks for the
        start and a player ship only (the capture seats the player and undocks it first). Third run: a fixture placed in
        the free space nearest to the just undocked ship lay 6.3-7.1 km off ('inzone'): the safe position search keeps
        clear of the whole station. Now the ship is warped there too and the fixture waits beside it in the space form's
        geometry (400 m to each side, 500 m to 1 km ahead), which the space starts show at 'nearby'."""
        for start, macro in (('dock_start', 'ship_tst_s_fighter_02_a_macro'), ('walk_start', 'ship_tst_s_seat_01_a_macro')):
            with mock.patch.dict(os.environ, {'X4LS_START_SEAT': '1'}):   # walk_start in the seat form (foot: below)
                spec = session_start.build_spec(self.catalog, start, 2, 'coop', {})
            out = session_start.build_capture(spec, None, self.root / f'cap-{start}')
            md = (out / 'md/native_gate_battle.xml').read_text(encoding='utf-8')
            self.assertNotIn('y="100km"', md.split('<cue name="Respawn"')[0])   # no warp to the space form's fixture place
            self.assertIn('<warp object="player.ship" sector="player.sector">\n      <position x="$at.x" y="$at.y" z="$at.z"/>', md)
            self.assertIn(f'<do_if value="player.module == \'{start}\' and player.ship">', md)
            self.assertNotIn('player.ship.dock and', md)      # no dock asked for: a ship in a docking bay need not be docked
            self.assertIn('<get_safe_pos result="$at" sector="player.sector" object="player.ship" radius="2km"/>', md)
            spawn_text = md.split('<cue name="Spawn"')[1].split('<cue name="Engage"')[0]
            self.assertLess(spawn_text.index('<get_safe_pos'), spawn_text.index('<warp'))
            self.assertLess(spawn_text.index('<warp'), spawn_text.index('<create_ship'))   # the ship first, then the fixture
            self.assertIn('x="$at.x + (if $i le 6 then -400m else 400m)" y="$at.y"', md)
            self.assertIn("NATIVE_GATE FIXTURE beside ship=", md)
            self.assertIn("<raise_lua_event name=\"'X4LAN_NativeGate.Refused'\"", md)
            self.assertEqual(md.count('<create_ship name="$ship"'), 2)   # Spawn and Respawn, the twelve ships each
            root = ET.fromstring(md.split('\n', 3)[3])
            spawn = next(c for c in root.iter('cue') if c.get('name') == 'Spawn')
            self.assertEqual([c.tag for c in spawn.find('actions')], ['do_if', 'do_else'])
            config = (out / 'ui/config.lua.append').read_text(encoding='utf-8')
            self.assertIn(f'native_gate_snapshot_seat = "{macro}"', config)
            seat = ET.fromstring((out / 'md/x4lan_session_seat.xml').read_text(encoding='utf-8').split('\n', 2)[2])
            find = next(seat.iter('find_ship'))
            self.assertEqual((find.get('macro'), find.get('docked'), find.get('recursive'), find.get('trueowner')),
                             (f'macro.{macro}', None, 'true', 'faction.player'))   # docked or in a bay: any of the player's
            self.assertEqual(next(seat.iter('teleport_player')).attrib,
                             {'object': '$ships.{1}', 'instant': 'true', 'force': 'true', 'control': 'true'})
            # seated = at the helm (third run: the trade scout's stock AI pilot kept the seat, the player stood aboard)
            pilot = '(@player.occupiedship.pilot == player.entity)'
            first = next(seat.iter('do_if'))
            self.assertEqual(first.get('value'), f'not {pilot} and $ships.count gt 0')
            npc = first.find('do_if')
            self.assertEqual(npc.get('value'), '@$ships.{1}.pilot and $ships.{1}.pilot != player.entity')
            self.assertEqual(npc.find('dismiss_pilot').attrib, {'object': '$ships.{1}'})
            self.assertEqual([c.tag for c in first], ['do_if', 'teleport_player', 'debug_text'])   # the NPC pilot leaves first
            self.assertEqual(next(seat.iter('raise_lua_event')).get('param'), f'if {pilot} then 1 else 0')
            # the undock after the seat: the config, and MD's answer whether the ship is out of the station
            self.assertIn('native_gate_snapshot_undock = true', config)
            free = next(c for c in seat.iter('cue') if c.get('name') == 'Free')
            self.assertEqual(free.find('conditions/event_ui_triggered').get('control'), "'Free'")
            self.assertEqual(free.find('actions/set_value').get('exact'),
                             'if player.ship and not player.ship.dock and @player.ship.parent.isclass.zone then 1 else 0')
            self.assertEqual(free.find('actions/raise_lua_event').attrib, {'name': "'X4LAN_SessionSeat.Free'", 'param': '$free'})
            command = session_start.capture_command(spec, out, self.root / 'collect')
            self.assertIn('--expect "NATIVE_SNAPSHOT SEATED"', command)
            self.assertIn('--expect "NATIVE_SNAPSHOT UNDOCKED"', command)
            self.assertIn('Error in MD cue md.X4LAN_SessionSeat', command)
        # a space start has neither seat nor undock
        spec = session_start.build_spec(self.catalog, 'war_start', 2, 'coop', {})
        config = (session_start.build_capture(spec, None, self.root / 'cap-war-config') / 'ui/config.lua.append').read_text(encoding='utf-8')
        self.assertNotIn('native_gate_snapshot_undock', config)
        self.assertNotIn('native_gate_snapshot_seat', config)
        # the space form with the battle fixture is the battle MD with only its guard changed, as before; a session's
        # spec names fixture 'none' (no ships, no warp), the docked forms keep their place beside the station
        spec = session_start.build_spec(self.catalog, 'war_start', 2, 'coop', {})
        self.assertEqual(spec['fixture'], 'none')
        md = (session_start.build_capture(spec, None, self.root / 'cap-war') / 'md/native_gate_battle.xml').read_text(encoding='utf-8')
        original = (DEV / 'native_gate_battle.xml').read_text(encoding='utf-8')
        battle = scenarios.capture_battle_md('war_start', {'war_start'}, fixture='battle')
        self.assertEqual(battle, original.replace("player.module == 'custom_creative'", "player.module == 'war_start'"))
        self.assertEqual(md, scenarios.capture_battle_md('war_start', {'war_start'}, fixture='none'))
        self.assertNotIn('<warp', md.partition('<cue name="Engage">')[0])
        docked = scenarios.capture_battle_md('war_start', {'war_start'}, 'docked', fixture='none')
        self.assertIn('<do_all exact="0" counter="$i">', docked)
        self.assertIn('<get_safe_pos result="$at"', docked)

    def test_the_ship_parts_beside_the_loadout_are_named_and_go_onto_the_hull(self):
        rec = self.catalog.record('parts_start')
        self.assertEqual(rec['unknown'], [])
        self.assertIn('ship paint', rec['presentation'])
        ship = rec['player']['ship']
        self.assertEqual((ship['loadout_ref'], ship['mods'], ship['people'], ship['paint']),
                         ('tst_library_loadout', ['mod_engine_tst', 'mod_shield_tst', 'mod_shield_tst'], 'tst_veteran_crew', 'paintmod_tst'))
        self.assertIn('ship modification', self.catalog.record('odd_start')['unknown'])    # a shape this reader does not know
        spec = session_start.build_spec(self.catalog, 'war_start', 3, 'coop', {2: 'parts_start', 3: 'beta_start'})
        hull = spec['slots']['2']['hull']
        self.assertEqual((hull['loadout_ref'], hull['people']), ('tst_library_loadout', 'tst_veteran_crew'))
        root = ET.fromstring(session_start.hulls_md(spec).split('\n', 2)[2])
        ships = list(root.iter('create_ship'))
        self.assertEqual(ships[0].find('loadout').attrib, {'ref': "'tst_library_loadout'"})
        self.assertEqual(ships[0].find('people').attrib, {'ref': "'tst_veteran_crew'"})
        self.assertEqual(ships[1].find('loadout').attrib, {'loadout': '$loadout'})   # the other slot keeps its own entries
        self.assertEqual(len(list(root.iter('create_loadout'))), 1)
        mods = list(root.iter('add_equipment_mods'))
        self.assertEqual(len(mods), 1)
        self.assertEqual(mods[0].find('mods').get('list'), '[ware.mod_engine_tst, ware.mod_shield_tst, ware.mod_shield_tst]')
        bad = dict(hull, people='bad name')
        with self.assertRaises(session_start.SessionError):
            session_start._check_hull(bad, 2)

    def test_a_start_that_names_only_a_sector_gives_a_hull_near_its_centre(self):
        rec = self.catalog.record('sector_start')
        self.assertIn('location without a zone', gamestarts.per_player_refusal(rec))
        self.assertIsNone(gamestarts.per_player_refusal(rec, world=True))
        spec = session_start.build_spec(self.catalog, 'war_start', 2, 'coop', {2: 'sector_start'}, {2: 'world'})
        hull = spec['slots']['2']['hull']
        self.assertEqual((hull['zone'], hull['sector'], hull['x'], hull['y'], hull['z'], hull.get('near')),
                         (None, 'cluster_99_sector001_macro', 0, 0, 0, True))
        root = ET.fromstring(session_start.hulls_md(spec).split('\n', 2)[2])
        self.assertEqual(next(root.iter('find_sector')).get('macro'), 'macro.cluster_99_sector001_macro')
        self.assertEqual(next(root.iter('safepos')).get('value'), 'position.[0m, 0m, 0m]')

    @unittest.skipUnless(os.environ.get('X4LAN_MD_SCHEMA') == '1' and etree is not None and MD_XSD.is_file(),
                         'set X4LAN_MD_SCHEMA=1 with lxml and the read-only x4-re md.xsd')
    def test_the_seat_md_the_hull_parts_and_the_docked_fixture_validate_against_game_schema(self):
        schema = etree.XMLSchema(etree.parse(str(MD_XSD)))
        spec = session_start.build_spec(self.catalog, 'walk_start', 3, 'coop', {2: 'parts_start', 3: 'sector_start'}, {3: 'world'})
        out = session_start.build_capture(spec, None, self.root / 'cap-schema')
        for name in ('native_gate_battle.xml', 'x4lan_session_seat.xml', 'x4lan_session_hulls.xml'):
            with self.subTest(md=name):
                self.assertTrue(schema.validate(etree.parse(str(out / 'md' / name))), schema.error_log)

    def test_register_refuses_a_docked_save_with_the_player_in_another_ship(self):
        spec = session_start.build_spec(self.catalog, 'dock_start', 2, 'coop', {})
        with self.assertRaises(session_start.SessionError) as caught:
            session_start.register(spec, session_save(self.root, start='dock_start', hulls=()))
        self.assertIn('sits in ship_tst_s_scout_01_a_macro, the base start (docked) gives ship_tst_s_fighter_02_a_macro', str(caught.exception))
        spec['base_ship'] = 'ship_tst_s_scout_01_a_macro'
        self.assertEqual(session_start.register(spec, session_save(self.root, start='dock_start', hulls=()))['player_ship'], '00000000000ae79c')


class SeatCaptureTests(unittest.TestCase):
    """The capture script's seat step (synthetic UI): asked from second 5 every two seconds, the fixture two seconds
    after the answer, a stop after 60 s without a ship."""

    def start(self):
        lua = LuaRuntime(unpack_returned_tuples=True)
        lua.execute(CAPTURE_HARNESS)
        lua.execute("X4LAN_CONFIG.native_gate_snapshot_seat='ship_tst_s_seat_01_a_macro';now=3")
        lua.execute(CAPTURE)
        return lua, lua.globals()

    def test_the_player_is_seated_before_the_fixture(self):
        lua, g = self.start()
        lua.execute('update();now=5;update()')
        self.assertEqual(list(g.raised.values()), ['X4LAN_SessionSeat/Seat'])
        lua.execute("now=6;update();callbacks['X4LAN_SessionSeat.Seated'](nil,0);now=7;update()")
        self.assertEqual(list(g.raised.values()), ['X4LAN_SessionSeat/Seat', 'X4LAN_SessionSeat/Seat'])
        lua.execute("callbacks['X4LAN_SessionSeat.Seated'](nil,1);now=7.5;update();now=8;update()")
        self.assertNotIn('X4LAN_NativeGate/Spawn', list(g.raised.values()))   # two seconds for the seat to take
        lua.execute('now=9.6;update()')
        self.assertEqual(list(g.raised.values())[-1], 'X4LAN_NativeGate/Spawn')
        logs = '\n'.join(g.logs.values())
        self.assertIn('NATIVE_SNAPSHOT SEATED macro=ship_tst_s_seat_01_a_macro', logs)
        self.assertLess(logs.index('SEATED'), logs.index('GAMESTART id=war_start'))

    def test_a_cutscene_between_two_asks_does_not_count(self):
        """The scientist start opens with a cutscene X4 does not let end early: frames are skipped while it runs."""
        lua, g = self.start()
        lua.execute("now=5;update();require('ffi').C.IsFullscreenCutsceneActive=function() return true end;now=150;update()")
        lua.execute("require('ffi').C.IsFullscreenCutsceneActive=function() return false end;now=151;update()")
        self.assertFalse(any('ERROR' in line for line in g.logs.values()))
        lua.execute("callbacks['X4LAN_SessionSeat.Seated'](nil,1);now=152;update()")
        self.assertTrue(any('NATIVE_SNAPSHOT SEATED' in line for line in g.logs.values()))

    def test_no_ship_to_seat_the_player_in_stops_the_capture(self):
        lua, g = self.start()
        lua.execute('for t=5,70 do now=t;update() end')
        self.assertTrue(any('NATIVE_SNAPSHOT ERROR' in line and 'no ship ship_tst_s_seat_01_a_macro of the player' in line for line in g.logs.values()))
        self.assertNotIn('X4LAN_NativeGate/Spawn', list(g.raised.values()))
        with self.assertRaises(LuaError):
            lua = LuaRuntime(unpack_returned_tuples=True)
            lua.execute(CAPTURE_HARNESS)
            lua.execute("X4LAN_CONFIG.native_gate_snapshot_seat='Bad Macro'")
            lua.execute(CAPTURE)


class UndockCaptureTests(unittest.TestCase):
    """23 Nov 2026, live: a session that began docked stopped at its first tick (trade: reason 155 authority_lost, the gate's
    first pass needs X4's player controller in flight), and a docked player's fixture lay 6 km off at 'inzone'. The docked
    and seat forms now undock the player's ship with X4's own undock after the seat: the session starts in open space
    just outside the start's station. Synthetic UI and MD answers: the order of the steps and their rows, not the game."""

    UI = '''
      SHIP_DOCKED=true;ASSIST=true;UNDOCK_ANSWER='granted';undock_calls=0;toggles=0
      require('ffi').C.GetPlayerOccupiedShipID=function() return 777 end
      require('ffi').C.UndockPlayerShip=function(check) undock_calls=undock_calls+1;return UNDOCK_ANSWER end
      require('ffi').C.IsFlightAssistActive=function() return ASSIST end
      require('ffi').C.ToggleFlightAssist=function() toggles=toggles+1 end
      ConvertStringToLuaID=function(s) return 'lua:'..s end
      GetComponentData=function(id,what) assert(id=='lua:777' and what=='isdocked');return SHIP_DOCKED end
      X4LAN_CONFIG.native_gate_snapshot_seat='ship_tst_s_seat_01_a_macro';X4LAN_CONFIG.native_gate_snapshot_undock=true;now=3
    '''

    def start(self, before=''):
        lua = LuaRuntime(unpack_returned_tuples=True)
        lua.execute(CAPTURE_HARNESS)
        lua.execute(self.UI + before)
        lua.execute(CAPTURE)
        lua.execute("now=5;update();callbacks['X4LAN_SessionSeat.Seated'](nil,1);now=6;update();now=8.5;update()")   # seated, settled
        return lua, lua.globals()

    def test_the_ship_undocks_and_clears_the_station_before_the_fixture(self):
        lua, g = self.start()
        self.assertEqual(g.undock_calls, 1)                                  # the docked menu's Undock, once it answers granted
        self.assertEqual(list(g.raised.values())[-1], 'X4LAN_SessionSeat/Free')
        lua.execute("callbacks['X4LAN_SessionSeat.Free'](nil,0);SHIP_DOCKED=false;now=11;update()")
        self.assertEqual(g.undock_calls, 1)
        self.assertNotIn('X4LAN_NativeGate/Spawn', list(g.raised.values()))
        lua.execute("callbacks['X4LAN_SessionSeat.Free'](nil,1);now=12;update();now=21;update()")
        self.assertNotIn('X4LAN_NativeGate/Spawn', list(g.raised.values()))  # ten seconds for the undock flight
        lua.execute('now=22.5;update()')
        self.assertEqual(list(g.raised.values())[-1], 'X4LAN_NativeGate/Spawn')
        logs = '\n'.join(g.logs.values())
        for row in ('UNDOCK_ASK answer=granted', 'UNDOCKED time=12 answer=granted', 'GAMESTART id=war_start'):
            self.assertIn(row, logs)
        self.assertLess(logs.index('SEATED'), logs.index('UNDOCK_ASK'))
        self.assertLess(logs.index('UNDOCKED'), logs.index('GAMESTART'))
        self.assertEqual(g.toggles, 0)
        self.assertFalse(any('ERROR' in line for line in g.logs.values()))

    def test_an_undock_not_granted_is_asked_again_and_a_ship_that_stays_in_stops_the_capture(self):
        lua, g = self.start("UNDOCK_ANSWER='tradecomputerbusy'")
        lua.execute('for t=9,12 do now=t;update() end')
        self.assertEqual(g.undock_calls, 1)                                  # asked at 8.5, again only 5 s later
        lua.execute('now=13.5;update()')
        self.assertEqual(g.undock_calls, 2)
        lua.execute('for t=14,120 do now=t;update() end')
        self.assertTrue(any('NATIVE_SNAPSHOT ERROR' in line and 'not out of the station (undock tradecomputerbusy' in line
                            for line in g.logs.values()))
        self.assertNotIn('X4LAN_NativeGate/Spawn', list(g.raised.values()))

    def test_flight_assist_off_after_the_undock_is_switched_on_once(self):
        lua, g = self.start()
        g.ASSIST = False
        lua.execute("callbacks['X4LAN_SessionSeat.Free'](nil,1);now=9;update();now=19.5;update()")
        self.assertEqual(g.toggles, 1)                                       # X4's flight assist key, once
        lua.execute('now=20;update()')
        self.assertNotIn('X4LAN_NativeGate/Spawn', list(g.raised.values()))
        g.ASSIST = True
        lua.execute('now=21;update()')
        self.assertEqual(list(g.raised.values())[-1], 'X4LAN_NativeGate/Spawn')
        # ...and an assist that stays off stops the capture
        lua, g = self.start()
        g.ASSIST = False
        lua.execute("callbacks['X4LAN_SessionSeat.Free'](nil,1);now=9;update();now=19.5;update();now=23;update()")
        self.assertEqual(g.toggles, 1)
        self.assertTrue(any('NATIVE_SNAPSHOT ERROR' in line and 'flight assist stays off after the undock' in line for line in g.logs.values()))

    def test_without_the_undock_config_the_seat_goes_straight_to_the_fixture(self):
        lua = LuaRuntime(unpack_returned_tuples=True)
        lua.execute(CAPTURE_HARNESS)
        lua.execute(self.UI.replace('X4LAN_CONFIG.native_gate_snapshot_undock=true;', ''))
        lua.execute(CAPTURE)
        lua.execute("now=5;update();callbacks['X4LAN_SessionSeat.Seated'](nil,1);now=6;update();now=8.5;update()")
        self.assertEqual(list(lua.globals().raised.values())[-1], 'X4LAN_NativeGate/Spawn')
        self.assertEqual(lua.globals().undock_calls, 0)


class CaptureStageTests(unittest.TestCase):
    """Every stage the capture waits on has a row (WAIT stage=...), when it begins and every 30 game seconds while it
    lasts; a Spawn without an answer, a refused Spawn and an incomplete fixture stop the capture with a named ERROR row
    (23 Nov 2026: the intro start's capture waited 900 s after GAMESTART without a word). Synthetic UI."""

    def start(self, config=''):
        lua = LuaRuntime(unpack_returned_tuples=True)
        lua.execute(CAPTURE_HARNESS)
        lua.execute('now=3;' + config)
        lua.execute(CAPTURE)
        return lua, lua.globals()

    def stages(self, g):
        return [line.split('stage=')[1].split(' ')[0] for line in g.logs.values() if 'NATIVE_SNAPSHOT WAIT stage=' in line]

    def test_each_stage_has_a_row_once_and_again_every_30_seconds(self):
        lua, g = self.start('X4LAN_CONFIG.native_gate_snapshot_hulls=1')
        lua.execute('update();update()')                                     # second 3: before the Spawn
        lua.execute('now=5;update();now=6;update()')                         # the Spawn, no Ready yet
        lua.execute('now=37;update()')                                       # 31 s later: the row again
        lua.execute("callbacks['X4LAN_NativeGate.Ready'](nil,12);now=38;update()")
        lua.execute("now=40.5;update();update();now=41;update()")              # attention asked, no answer
        lua.execute("callbacks['X4LAN_NativeGate.Attention'](nil,12);update();update()")
        lua.execute("callbacks['X4LAN_SessionHulls.Ready'](nil,1);update();update()")
        self.assertEqual(g.saved, 'save_009')
        self.assertEqual(self.stages(g), ['start', 'fixture', 'fixture', 'fixture_settle', 'attention', 'hulls'])
        logs = '\n'.join(g.logs.values())
        self.assertIn('WAIT stage=fixture time=6 Spawn asked at 5, no Ready yet', logs)
        self.assertIn('ACTORS_READY count=12', logs)
        self.assertNotIn('ERROR', logs)
        lua.execute('update()')
        self.assertEqual(self.stages(g)[-1], 'saved')                         # the save asked for, no gameSaved yet

    def test_a_spawn_without_an_answer_stops_the_capture_after_60_seconds(self):
        lua, g = self.start()
        lua.execute('now=5;update();now=40;update();now=64;update()')
        self.assertFalse(any('ERROR' in line for line in g.logs.values()))
        lua.execute('now=65.5;update()')
        self.assertTrue(any('NATIVE_SNAPSHOT ERROR' in line and 'gave no answer to the Spawn in 60 s' in line for line in g.logs.values()))
        self.assertIsNone(g.saved)

    def test_a_refused_spawn_and_an_incomplete_fixture_stop_the_capture_with_their_reason(self):
        lua, g = self.start()
        lua.execute("now=5;update();callbacks['X4LAN_NativeGate.Refused'](nil,'module=war_start ship=null container=Bay');now=6;update()")
        self.assertTrue(any('NATIVE_SNAPSHOT ERROR' in line and 'refused the Spawn: module=war_start ship=null container=Bay' in line
                            for line in g.logs.values()))
        lua, g = self.start()
        lua.execute("now=5;update();callbacks['X4LAN_NativeGate.Ready'](nil,7);now=6;update()")
        self.assertTrue(any('NATIVE_SNAPSHOT ERROR' in line and 'snapshot fixture incomplete: 7 of 12' in line for line in g.logs.values()))

    def test_the_player_and_cutscene_stages(self):
        lua, g = self.start()
        lua.execute("require('ffi').C.IsPlayerValid=function() return false end;update()")
        lua.execute("require('ffi').C.IsPlayerValid=function() return true end;cutscene_on=true")
        lua.execute("require('ffi').C.IsFullscreenCutsceneActive=function() return true end;now=4;update()")
        self.assertEqual(self.stages(g), ['player', 'cutscene'])


if __name__ == '__main__':
    unittest.main()
