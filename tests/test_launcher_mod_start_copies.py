"""A game mod's own starts for every player (docs/MODS.md "The mod's own starts"): players 2..N may take a mod's start
of the default galaxy, and each gets its own COPY of it: the start's ship with its editor-form loadout and crew, its
place (two players of one start apart), money and kit, known space, and the start's stations and further ships (the
capture's generated MD makes them, owned by the shared company or, with own companies, by the player's own). A start
whose copy cannot be read is greyed for the other players with the reason. Synthetic catalogs with a stand-in mod (own
text, no third-party file); no X4 runs here."""
import os
from pathlib import Path
import sys
import tempfile
import unittest
from unittest import mock
import xml.etree.ElementTree as ET

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / 'src'))
sys.path.insert(0, str(ROOT / 'tools/dev'))
sys.path.insert(0, str(Path(__file__).resolve().parent))
from lockstep.launcher import hoststarts, mods, netkit  # noqa: E402
import native_gate_gamestarts as gamestarts  # noqa: E402
import native_gate_session_start as session_start  # noqa: E402
import test_launcher_galaxy_starts as galaxy  # noqa: E402
import test_native_gate_session_start as stock  # noqa: E402

MOD = galaxy.MOD
LOADOUT = '''<loadout>
      <macros><engine macro="engine_tst_l_01_macro" path="../con_engine_01"/></macros>
      <groups><shields macro="shield_tst_m_01_macro" group="group_a" exact="2"/>
       <turrets macro="turret_tst_m_01_macro" group="group_a"/></groups>
      <ammunition><ammunition macro="missile_tst_01_macro" exact="4"/><unit macro="ship_tst_xs_drone_01_macro" exact="3"/></ammunition>
      <software><software ware="software_dockmk1"/></software>
      <virtualmacros><thruster macro="thruster_tst_l_01_macro"/></virtualmacros>
      <crew><crew role="service" exact="0"/></crew>
     </loadout>'''
# Own text in the custom game start editor's form (as After the Fall's starts are written): a carrier with a grouped
# loadout and a crew fill, a station by a construction plan, a fleet leader with two followers, a ship without position.
MOD_DIFF = f'''<?xml version="1.0" encoding="utf-8"?>
<diff>
 <add sel="/gamestarts">
  <gamestart id="mod_copy_start" group="1">
   <location galaxy="xu_ep2_universe_macro" sector="cluster_90_sector001_macro"/>
   <player macro="character_tst_macro" money="7000">
    <inventory><ware ware="inv_tst" amount="2"/></inventory>
    <knownspace><space sector="cluster_90_sector001_macro"/><space sector="cluster_91_sector001_macro"/></knownspace>
    <ship macro="ship_tst_l_carrier_01_a_macro">
     {LOADOUT}
     <people people="crew_tst" fillpercent="80"/>
    </ship>
    <property>
     <station id="hq_1" macro="station_tst_base_01_macro">
      <location sector="cluster_91_sector001_macro"><position x="1000.5" z="-2000"/></location>
      <construction ref="plan_tst"/>
      <manager><skills><skill type="management" value="8"/><skill type="morale"/></skills></manager>
     </station>
     <ship id="lead_1" macro="ship_tst_m_frigate_01_a_macro">
      <location sector="cluster_90_sector001_macro"><position x="500" y="0" z="500"/></location>
      {LOADOUT}
      <pilot><skills><skill type="piloting" value="5"/></skills></pilot>
      <people people="crew_tst" fillpercent="50"/>
     </ship>
     <ship id="wing_1" count="2" commander="lead_1" macro="ship_tst_s_fighter_01_a_macro">
      <location sector="cluster_90_sector001_macro"/>
      <people fillpercent="100"/>
     </ship>
     <ship id="free_1" macro="ship_tst_s_fighter_01_a_macro"><people people="crew_tst" fillpercent="100"/></ship>
    </property>
   </player>
   <universe><stories><story ref="story_tst" state="1"/></stories></universe>
  </gamestart>
  <gamestart id="mod_odd_start" group="1">
   <location galaxy="xu_ep2_universe_macro" sector="cluster_90_sector001_macro"/>
   <player macro="character_tst_macro" money="1">
    <ship macro="ship_tst_s_scout_01_a_macro"/>
    <property><station id="odd" macro="station_tst_base_01_macro"><location sector="cluster_90_sector001_macro"/></station></property>
   </player>
  </gamestart>
 </add>
</diff>
'''


def catalog(directory):
    libraries, scripts = stock.stock_tree(directory)
    (libraries / MOD / 'libraries').mkdir(parents=True)
    (libraries / MOD / 'libraries' / 'gamestarts.xml').write_text(MOD_DIFF, encoding='utf-8')
    return gamestarts.Catalog(libraries, scripts, (MOD,))


class ReaderTests(unittest.TestCase):
    def test_the_editor_form_is_read(self):
        with tempfile.TemporaryDirectory() as d:
            rec = catalog(d).record('mod_copy_start')
            self.assertEqual(rec['unknown'], [])
            ship = rec['player']['ship']
            self.assertEqual(ship['people'], 'crew_tst')
            self.assertEqual(ship['people_fill'], 80)
            self.assertEqual(ship['groups'][0], {'kind': 'shields', 'macro': 'shield_tst_m_01_macro', 'group': 'group_a', 'exact': 2})
            self.assertEqual(ship['units'], {'ship_tst_xs_drone_01_macro': 3})
            self.assertEqual(ship['ammunition'], {'missile_tst_01_macro': 4})   # a drone is no ammunition
            prop = rec['player']['property']
            self.assertEqual([s['id'] for s in prop['stations']], ['hq_1'])
            self.assertEqual(prop['stations'][0]['position'], [1000, 0, -2000])
            self.assertEqual([(s['id'], s['count'], s['commander']) for s in prop['ships']],
                             [('lead_1', 1, None), ('wing_1', 2, 'lead_1'), ('free_1', 1, None)])
            self.assertIn('player property (1 stations, 4 ships)', rec['world'])
            # the skills the start gives a value (a skill named without one is X4's own pick)
            self.assertEqual(prop['stations'][0]['manager_skills'], {'management': 8})
            self.assertEqual([s['pilot_skills'] for s in prop['ships']], [{'piloting': 5}, {}, {}])

    def test_a_skill_it_cannot_read_is_named(self):
        with tempfile.TemporaryDirectory() as d:
            cat = catalog(d)
            for bad in ('<skill type="luck" value="3"/>', '<skill type="piloting" value="16"/>',
                        '<skill type="piloting" value="2.5"/>', '<skill type="piloting" value="x"/>'):
                node = ET.fromstring(f'<pilot><skills>{bad}</skills></pilot>')
                with self.assertRaises(gamestarts.CatalogError):
                    gamestarts._skills(node, 'property ship s')
            self.assertEqual(gamestarts._skills(None, 'x'), {})
            self.assertIsNotNone(cat)

    def test_a_property_it_cannot_read_is_named(self):
        with tempfile.TemporaryDirectory() as d:
            rec = catalog(d).record('mod_odd_start')
            self.assertTrue(any('a construction plan by name' in u for u in rec['unknown']), rec['unknown'])


class SpecTests(unittest.TestCase):
    def spec(self, d, mode='coop', base='alpha_start', starts=None):
        cat = catalog(d)
        starts = starts or {2: 'mod_copy_start', 3: 'mod_copy_start'}
        return session_start.build_spec(cat, base, 3, mode, starts, {k: 'world' for k in starts})

    def test_players_2_and_3_each_get_ship_place_money_and_a_copy(self):
        with tempfile.TemporaryDirectory() as d:
            spec = self.spec(d)
            for k in ('2', '3'):
                slot = spec['slots'][k]
                self.assertEqual(slot['hull']['macro'], 'ship_tst_l_carrier_01_a_macro')
                self.assertEqual(slot['hull']['sector'], 'cluster_90_sector001_macro')
                self.assertEqual(slot['kit']['money'], 7000)
                self.assertEqual(slot['kit']['known']['sectors'], ['cluster_90_sector001_macro', 'cluster_91_sector001_macro'])
                self.assertEqual([s['macro'] for s in slot['copies']['stations']], ['station_tst_base_01_macro'])
                self.assertEqual(sum(s['count'] for s in slot['copies']['ships']), 4)
                self.assertIsNone(slot['copies']['ships'][2]['sector'])   # no location: beside the slot's hull
            # two players of one start never overlap: hulls 300 m apart, stations and placed ships 20 km
            s2, s3 = spec['slots']['2'], spec['slots']['3']
            self.assertEqual(s3['hull']['x'] - s2['hull']['x'], gamestarts.SAME_START_OFFSET)
            self.assertEqual(s3['copies']['stations'][0]['position'][0] - s2['copies']['stations'][0]['position'][0],
                             gamestarts.COPY_OFFSET)
            self.assertEqual(s2['copies']['stations'][0]['position'], [1000, 0, -2000])   # no host copy: the start's own place
            self.assertEqual(s3['copies']['ships'][0]['position'][0] - s2['copies']['ships'][0]['position'][0], gamestarts.COPY_OFFSET)

    def test_the_host_on_the_same_start_is_copy_zero(self):
        with tempfile.TemporaryDirectory() as d:
            spec = self.spec(d, base='mod_copy_start', starts={2: 'mod_copy_start'})
            self.assertEqual(spec['slots']['2']['copies']['stations'][0]['position'], [1000 + gamestarts.COPY_OFFSET, 0, -2000])

    def test_omit_copies_makes_none(self):
        with tempfile.TemporaryDirectory() as d:
            spec = session_start.build_spec(catalog(d), 'alpha_start', 2, 'coop', {2: 'mod_copy_start'}, {2: 'world,copies'})
            self.assertNotIn('copies', spec['slots']['2'])

    def md(self, spec):
        return ET.fromstring(session_start.hulls_md(spec).split('\n', 2)[2])

    def test_the_capture_makes_each_copy_for_its_company(self):
        with tempfile.TemporaryDirectory() as d:
            for mode, owner2 in (('coop', 'faction.player'), ('factions', '@$pools.$x4lan_player2')):
                root = self.md(self.spec(d + mode, mode))
                stations = root.findall('.//create_station')
                self.assertEqual(len(stations), 2)   # one per player
                self.assertEqual(stations[0].get('constructionplan'), "'plan_tst'")
                self.assertEqual(stations[0].get('owner'), owner2)
                self.assertEqual(stations[0].get('state'), 'componentstate.operational')
                self.assertEqual(stations[1].find('position').get('x'), f'{1000 + gamestarts.COPY_OFFSET}m')
                # each copied station gets a manager of its company (live sm3: a copy without one does not trade)
                posts = root.findall(".//assign_control_entity[@post='controlpost.manager']")
                self.assertEqual([p.get('object') for p in posts], ['$copy', '$copy'])
                actors = root.findall(".//create_cue_actor[@name='$copymanager']")
                self.assertEqual([a.find('owner').get('exact') for a in actors], [s.get('owner') for s in stations])
                self.assertEqual(actors[0].find('select').get('tags'), 'controlpost.manager.tag')
                # the start's manager skills with a value (player 1's manager has them)
                self.assertEqual([(k.get('type'), k.get('exact')) for k in actors[0].findall('skills/skill')], [('management', '8')])
                # copy audit (19 Dec): a defence officer and an engineer per copy (another owner's ship docks only at a
                # station with a defence officer), and the plot paid as X4's start scripts pay player 1's
                officers = root.findall(".//create_control_entity[@object='$copy']")
                self.assertEqual([o.get('post') for o in officers], ['controlpost.defence', 'controlpost.engineer'] * 2)
                self.assertEqual({o.find('owner').get('exact') for o in officers}, {'$copy.owner'})
                self.assertEqual({o.find('select').get('faction') for o in officers}, {None})
                plots = root.findall('.//set_build_plot')
                self.assertEqual(len(plots), 2)
                self.assertEqual({(p.get('object'), p.get('paid'), p.get('x')) for p in plots}, {('$copy', 'true', '$copy.buildplot.max.x')})
                self.assertIn('not $copy.paidbuildplot.exists', root.find(".//do_if[set_build_plot]").get('value'))
                ships = [s for s in root.findall('.//create_ship') if s.get('name') == '$copy']
                self.assertEqual(len(ships), 6)   # lead + wing (count 2 by do_all) + free per player
                self.assertIsNotNone(root.find(".//set_value[@exact='$ship.sector']"))
                self.assertEqual(ships[0].find('owner').get('exact'), owner2)
                self.assertEqual(ships[0].find('people').get('ref'), "'crew_tst'")
                self.assertEqual(ships[0].find('people/fillpercent').get('exact'), '50')
                # the start's pilot skills with a value; a ship whose start gives none keeps X4's pick
                self.assertEqual([(k.get('type'), k.get('exact')) for k in ships[0].findall('pilot/skills/skill')], [('piloting', '5')])
                self.assertIsNone(ships[1].find('pilot/skills'))
                self.assertEqual(ships[1].find('pilot/select').get('tags'), 'tag.aipilot')
                self.assertIsNone(ships[1].find('people'))   # a fill without a people ref: no crew made
                self.assertEqual(len(root.findall('.//set_object_commander')), 2)
                loadout = root.find('.//create_loadout')   # the player hull's own: grouped loadout, drones, crew
                self.assertEqual(loadout.find('groups/shields').get('exact'), '2')
                self.assertEqual(loadout.find('ammunition/unit').get('macro'), 'ship_tst_xs_drone_01_macro')
                self.assertEqual(loadout.find('crew/crew').get('role'), 'service')
                hull = [s for s in root.findall('.//create_ship') if s.get('name') == '$ship'][0]
                self.assertEqual(hull.find('people/fillpercent').get('exact'), '80')
                if mode == 'factions':
                    self.assertIsNotNone(root.find(".//do_all[@exact='lookup.faction.count']"))

    def test_a_continued_games_new_player_gets_no_copies(self):
        # late hulls are made on every client at one tick: the copies' safe-position search is not done there
        with tempfile.TemporaryDirectory() as d:
            spec = self.spec(d)
            text = session_start.hulls_md({'slots': spec['slots']}, session_start.LATE_SCRIPT, session_start.LATE_CUE,
                                          session_start.LATE_ANSWER)
            self.assertNotIn('create_station', text)
            self.assertNotIn('$copies', text)
            self.assertIn('ship_tst_l_carrier_01_a_macro', text)

    def test_no_copies_no_copy_md(self):
        with tempfile.TemporaryDirectory() as d:
            spec = session_start.build_spec(stock.catalog_in(d), 'alpha_start', 2, 'coop', {2: 'alpha_start'})
            text = session_start.hulls_md(spec)
            self.assertNotIn('$copies', text)
            self.assertNotIn('create_station', text)


class TableTests(unittest.TestCase):
    def setUp(self):
        patcher = mock.patch.dict(os.environ)
        patcher.start()
        self.addCleanup(patcher.stop)
        for name in (mods.ENV, netkit.PLAYERS_START_ENV):
            os.environ.pop(name, None)

    def rows(self, d, mode='coop'):
        with galaxy.active(), mock.patch.object(session_start, 'NAME', session_start.NAME):
            return hoststarts.table(catalog(d), mode=mode, log=lambda *a: None)

    def test_the_other_players_may_take_the_mods_start(self):
        with tempfile.TemporaryDirectory() as d:
            rows, refused = self.rows(d)
            row = hoststarts.find(rows, 'mod_copy_start')
            self.assertTrue(row['galaxy'])
            self.assertTrue(row['players'], row)
            self.assertIn('1 station', row['copies'])
            self.assertIn('4 further ships', row['copies'])
            self.assertIn('its story states', row['copies'])
            self.assertIn(row, hoststarts.others_rows(rows, hoststarts.find(rows, 'mod_copy_start')))
            self.assertIn(row, hoststarts.others_rows(rows, hoststarts.find(rows, 'alpha_start')))
            host, own = hoststarts.players_start(rows, 'mod_copy_start', 'mod_copy_start')
            self.assertEqual(own['id'], 'mod_copy_start')
            host, own = hoststarts.players_start(rows, 'alpha_start', 'mod_copy_start')   # a base host start
            self.assertEqual((host['id'], own['id']), ('alpha_start', 'mod_copy_start'))
            self.assertEqual(hoststarts.players_start(rows, 'alpha_start', ''), (host, None))   # as before

    def test_a_start_whose_copy_cannot_be_read_is_greyed_with_its_reason(self):
        with tempfile.TemporaryDirectory() as d:
            rows, refused = self.rows(d)
            odd = hoststarts.find(rows, 'mod_odd_start')
            why = (odd or {}).get('players_why') or refused.get('mod_odd_start')
            self.assertIn('a construction plan by name', why)
            self.assertNotIn(odd, hoststarts.others_rows(rows, hoststarts.find(rows, 'mod_copy_start')))
            with self.assertRaises(ValueError):
                hoststarts.players_start(rows, 'alpha_start', 'mod_odd_start') if odd else (_ for _ in ()).throw(ValueError())


if __name__ == '__main__':
    unittest.main()
