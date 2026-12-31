"""The Terran way to the headquarters (md Story_HQ_Discovery, the ship Oberth) for a player whose own start brings it while the
host's start is another one, and X4's usual way for every company of its own (the owner, 27 Dec). X4 begins the first only when
the GAME's start is a Terran one, puts its station into the world for such a game alone, and switches the second off in it.
Synthetic starts and scripts of our own text (the shapes the stock scripts have); no X4 and no game file. That X4 runs the
copies, and whose company gets the station, is a live run's."""
from heapq import heappop, heappush
from itertools import count
from pathlib import Path
import re
import sys
import tempfile
import unittest
import xml.etree.ElementTree as ET

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / 'tests'))
sys.path.insert(0, str(ROOT / 'tools' / 'dev'))
sys.path.insert(0, str(ROOT / 'src'))
import test_hq_plot_per_player as hq_tests  # noqa: E402  (its own text of the headquarters plot)
import test_native_gate_plot_copies as plot_tests  # noqa: E402  (its cadet start, that start's story and the plot after it)
import test_two_headquarters as shared_tests  # noqa: E402  (the headquarters plot with its raid)
from lockstep.launcher import milestone  # noqa: E402
from lockstep.launcher import saves  # noqa: E402
import native_gate_milestones as milestones  # noqa: E402
import native_gate_players as players  # noqa: E402
import native_gate_plot_copies as copies  # noqa: E402
import native_gate_session_start as session_start  # noqa: E402

T1, CADET = plot_tests.T1, plot_tests.CADET
WAY = '''<?xml version="1.0" encoding="utf-8"?>
<mdscript name="Story_HQ_Discovery" xmlns:xsi="http://www.w3.org/2001/XMLSchema-instance" xsi:noNamespaceSchemaLocation="md.xsd">
  <cues>
    <cue name="Start" namespace="this" version="4">
      <conditions>
        <event_cue_signalled cue="md.Setup.Start"/>
        <check_value value="player.module == 'x4ep1_gamestart_terran1' or player.module == 'tst_second_start' or @$Other"/>
      </conditions>
      <actions>
        <set_value name="$HasCustomGamestartSkip" exact="gamestart.storystate.tst_state"/>
        <set_value name="$PioneerVariant" exact="player.module == 'tst_second_start'"/>
        <find_sector name="$HQSector" macro="macro.tst_sector_macro"/>
        <do_if value="$HasCustomGamestartSkip">
          <create_station name="$HQ" macro="macro.station_tst_way_macro" constructionplan="'tst_way_plan'" sector="$HQSector" owner="faction.tst">
            <safepos x="1000" y="20" z="-3000"/>
          </create_station>
        </do_if>
        <do_else>
          <find_station name="$HQ" macro="macro.station_tst_way_macro" space="$HQSector"/>
        </do_else>
        <find_dockingbay name="$HQDock" object="$HQ" required="true"><match_dock size="tag.dock_l"/></find_dockingbay>
        <destroy_object object="$HQ.tradenpc"/>
      </actions>
      <cues>
        <cue name="Journey">
          <actions>
            <fade_screen/>
            <spawn_docked ship="$Ship" dock="$HQDock"/>
          </actions>
        </cue>
        <cue name="Last">
          <conditions><event_cue_signalled cue="md.Story_Yaki.Offer_Management"/></conditions>
          <actions>
            <set_object_position object="$HQ" sector="$HQSector"><safepos value="position.[128km, 0m, 198km]"/></set_object_position>
            <set_owner object="$HQ" faction="faction.player"/>
            <signal_cue cue="md.X4Ep1_Mentor_Subscriptions.Start"/>
          </actions>
        </cue>
      </cues>
    </cue>
  </cues>
</mdscript>
'''
HQ_PLOT = hq_tests.PLOT.replace('<set_value name="$story_hq_boso"',
                                '<set_value name="$TerranVariant" exact="@$TerranVariant"/>\n        <set_value name="$story_hq_boso"', 1)
# One shared company: the plot with its raid, and the way's last line as X4 has it.
SHARED_HQ = shared_tests.PLOT.replace('<set_value name="$story_hq_boso"',
                                      '<set_value name="$TerranVariant" exact="@$TerranVariant"/>\n        <set_value name="$story_hq_boso"', 1)
# (X4 opens the step that gives the order only when the one that activates the story has been signalled.)
SHARED_WAY = WAY.replace('<signal_cue cue="md.X4Ep1_Mentor_Subscriptions.Start"/>',
                         '<signal_cue_instantly cue="md.X4Ep1_Mentor_Subscriptions.Phase_Terranborn" param="$HandoverTable"/>').replace(
    '        <cue name="Journey">', '''        <cue name="Story_Activation_Manager"><cues>
          <cue name="Activate_Story"><conditions><event_cue_signalled/></conditions>
            <actions><signal_cue cue="Ch1_Intro"/><cancel_cue cue="Story_Activation_Manager"/></actions></cue>
        </cues></cue>
        <cue name="Ch1_Intro"><conditions><event_cue_signalled/></conditions><cues>
          <cue name="Ch1_Intro_Fly_To_Scientist"><conditions><event_cue_signalled/></conditions></cue>
        </cues></cue>
        <cue name="Journey">''')
STATION = {'macro': 'station_tst_way_macro', 'plan': 'tst_way_plan', 'owner': 'tst', 'sector': 'tst_sector_macro', 'position': [1000.0, 20.0, -3000.0]}


def way_data(folder, way=WAY, hq=HQ_PLOT):
    catalog = plot_tests.terran_data(folder)
    for name, text in (('ego_dlc_terran/md/story_hq_discovery.xml', way), ('base/md/x4ep1_mentor_subscription.xml', hq)):
        if text is not None:
            path = Path(catalog.scripts) / name
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_text(text, encoding='utf-8')
    return catalog


def tree(entry, root):
    return ET.fromstring(copies.generate([entry], root)[entry['target']].split('-->', 1)[1])


def play(top, holds):
    """The steps of a script by X4's rules for them, as games have shown them: a step waits once its parent was set off, not before;
    a signal reaches only a step that waits; and its delay counts from the moment its own conditions held, which for a step
    without any is the moment its parent's held, whatever delay the parent has. holds: the steps whose conditions hold at once.
    Returns each step's state and the texts written, with their seconds."""
    steps, state, said, due, turn = {c.get('name'): c for c in top.iter('cue')}, {}, [], [], count()

    def wait(step, now):
        state[step.get('name')] = 'waiting'
        if step.find('conditions') is None or step.get('name') in holds:
            set_off(step, now)

    def set_off(step, now):
        state[step.get('name')] = 'active'
        delay = step.find('delay')
        heappush(due, (now + (0 if delay is None else float(delay.get('exact').rstrip('s'))), next(turn), step))
        for below in step.findall('cues/cue'):
            wait(below, now)

    def act(actions, now):
        for e in actions if actions is not None else ():
            asked = re.fullmatch(r'(\w+)\.state == cuestate\.waiting', e.get('value') or '')
            if e.tag == 'signal_cue' and state.get(e.get('cue')) == 'waiting':
                set_off(steps[e.get('cue')], now)
            elif e.tag == 'cancel_cue':
                state.update({c.get('name'): 'cancelled' for c in steps[e.get('cue')].iter('cue') if state.get(c.get('name')) in ('waiting', 'active')})
            elif e.tag == 'debug_text':
                said.append((now, e.get('text')))
            elif e.tag == 'do_if' and asked and state.get(asked[1]) == 'waiting':
                act(e, now)

    wait(top, 0)
    while due:
        now, _, step = heappop(due)
        if state[step.get('name')] == 'active':
            state[step.get('name')] = 'complete'
            act(step.find('actions'), now)
    return state, said


def branches(spec, plots=copies.slot_plots):
    md = ET.fromstring(session_start.story_md({}, plots(spec['slots'] if plots is copies.slot_plots else spec), None, session_start.terran_way(spec)).split('-->', 1)[1])
    return md, {e.get('value').rpartition(' ')[2]: e for e in md.find('cues/cue/actions') if e.tag == 'do_elseif'}


class WayTests(unittest.TestCase):
    def setUp(self):
        self.dir = tempfile.TemporaryDirectory()
        self.addCleanup(self.dir.cleanup)
        self.catalog = way_data(self.dir.name)
        self.root = self.catalog.scripts

    def spec(self, base, starts, mode, omit=None, catalog=None, **more):
        omit = {**{k: 'world' for k in starts}, **(omit or {})}
        return session_start.build_spec(catalog or self.catalog, base, 1 + len(starts), mode, starts, omit, **more)

    def test_the_starts_and_the_station_are_read_from_x4s_own_script(self):
        self.assertEqual(copies.way_starts(self.root), ['tst_second_start', T1])
        self.assertEqual(copies.way_station(self.root), STATION)
        self.assertEqual(copies.way_starts(None), [])
        self.assertEqual(session_start.way_data(self.catalog), (['tst_second_start', T1], STATION, None))
        for bad in (dict(STATION, plan="a'b"), dict(STATION, position=[1, 2]), dict(STATION, position=[1, 2, float('inf')]), None):
            with self.subTest(bad=bad), self.assertRaises(copies.PlotError):
                copies.check_way_station(bad)

    def test_own_companies_the_friend_has_the_whole_way_as_one_set_with_a_station_of_their_own(self):
        spec = self.spec('war_start', {2: T1}, 'factions', story_if=(2,))
        plots = spec['slots']['2']['plots']
        self.assertEqual([e['id'] for e in plots], ['story', 'yaki', 'hq', 'terran_way'])
        self.assertEqual({e['faction'] for e in plots}, {'x4lan_player2'})
        self.assertEqual(plots[2]['before'], ['$TerranVariant'])   # the usual way never starts: it waits for this one's end
        self.assertEqual(spec['terran_way'], {'station': STATION, 'slots': [2], 'shared': []})
        self.assertNotIn('left_out', spec)
        way = tree(plots[3], self.root)
        sets = {e.get('name'): e.get('exact') for e in way.iter('set_value')}
        self.assertEqual((sets['$HQ'], sets['$HasCustomGamestartSkip']), ('md.$X4LAN_WayStation.{2}', 'false'))
        self.assertEqual(list(way.iter('find_station')), [])   # never the world's station, which may be another player's
        self.assertEqual(way.find('.//set_owner').get('faction'), 'faction.x4lan_player2')
        self.assertEqual(way.find('.//signal_cue').get('cue'), 'md.X4Ep1_Mentor_Subscriptions_P2.Start')
        found = ' '.join(v for e in way.iter() for v in e.attrib.values())
        self.assertNotRegex(found, r'player\.module|faction\.player\b|md\.Story_Yaki\.')
        _, begins = branches(spec)
        self.assertEqual(sorted(begins), ['102', '202', '302', '402'])
        first = begins['102']   # the station stands before any of the four begins
        self.assertEqual(first.find('.//create_station').get('macro'), 'macro.station_tst_way_macro')
        # Without a state X4 makes a building site: no module, no dock for the ship at the way's end (md-0296m13-ownway-1).
        self.assertEqual({s.get('state') for b in begins.values() for s in b.iter('create_station')}, {'componentstate.operational'})
        self.assertLess([e.tag for e in first].index('do_if'), [e.tag for e in first].index('signal_cue_instantly'))
        self.assertEqual([e.get('name') for e in begins['302'].findall('set_value')], ['md.X4Ep1_Mentor_Subscriptions_P2.Start.$TerranVariant'])
        self.assertEqual([s.get('cue') for s in begins['402'].findall('signal_cue_instantly')], ['md.Story_HQ_Discovery_P2.Start'])

    def test_the_dock_and_the_manager_are_looked_for_where_the_journey_ends(self):
        # In the step the station is made in it has neither: X4's search says 'Invalid space', the ship then docks nowhere.
        spec = self.spec('war_start', {2: T1}, 'factions', story_if=(2,))
        way = tree(spec['slots']['2']['plots'][3], self.root)
        first, journey = way.find("cues/cue/actions"), way.find(".//cue[@name='Journey']/actions")
        self.assertEqual([list(first.iter(tag)) for tag in ('find_dockingbay', 'destroy_object')], [[], []])
        self.assertEqual([e.tag for e in journey], ['fade_screen', 'do_if', 'spawn_docked'])
        late = journey.find('do_if')
        self.assertEqual(late.get('value'), 'not @$HQDock.exists')
        dock = late.find('find_dockingbay')
        self.assertEqual((dock.get('name'), dock.get('object'), dock.find('match_dock').get('size')),
                         ('$HQDock', '$HQ', 'tag.dock_l'))
        self.assertEqual((late.find('do_if').get('value'), late.find('do_if/destroy_object').get('object')),
                         ('@$HQ.tradenpc', '$HQ.tradenpc'))
        self.assertIn('WAY_DOCK slot=2 ', late.find('debug_text').get('text'))
        with tempfile.TemporaryDirectory() as folder:   # a script that puts no ship there: as X4 has it, no step is lost
            catalog = way_data(folder, way=WAY.replace('dock="$HQDock"', 'dock="$Other"'))
            spec = self.spec('war_start', {2: T1}, 'factions', story_if=(2,), catalog=catalog)
            first = tree(spec['slots']['2']['plots'][3], catalog.scripts).find('cues/cue/actions')
            self.assertEqual([len(list(first.iter(tag))) for tag in ('find_dockingbay', 'destroy_object')], [1, 1])

    def test_two_friends_with_the_start_have_a_station_each_apart(self):
        spec = self.spec(T1, {2: T1, 3: T1}, 'factions', story_if=(2, 3))
        self.assertEqual(spec['terran_way']['slots'], [2, 3])
        _, begins = branches(spec)
        at = [float(begins[f'10{k}'].find('.//create_station/safepos').get('x')) for k in (2, 3)]
        self.assertEqual(at, [1000.0 + session_start.WAY_APART, 1000.0 + 2 * session_start.WAY_APART])   # and off the world's own
        self.assertEqual([begins[f'10{k}'].find(".//set_value[@exact='$waystation']").get('name') for k in (2, 3)],
                         ['md.$X4LAN_WayStation.{2}', 'md.$X4LAN_WayStation.{3}'])

    def test_each_players_headquarters_ends_at_a_point_of_its_own(self):
        # X4 has one player: its usual way sets the station at one exact point, and the Terran way jumps to the same one
        spec = self.spec('war_start', {2: 'war_start', 3: T1, 4: 'war_start'}, 'factions', story_if=(3,))
        at = {}
        for k, slot in spec['slots'].items():
            for e in slot['plots']:
                for x in tree(e, self.root).iter():
                    point = copies.POSITION.fullmatch(x.get('exact') or x.get('value') or '')
                    if point:
                        at[k, e['id']] = point.groups()
        self.assertEqual(at, {(k, way): (f'128km - {copies.HQ_APART * -(int(k) - 1)}m', '0m', '198km')
                              for k, way in (('2', 'hq'), ('3', 'hq'), ('3', 'terran_way'), ('4', 'hq'))})
        self.assertEqual({e['apart'] for e in spec['slots']['4']['plots']}, {3 * copies.HQ_APART})
        # an entry made before stays the copy it was, byte for byte; a made one is checked
        old = copies.entry('hq', 2, self.root, 'x4lan_player2')
        self.assertNotIn('apart', old)
        self.assertIn('position.[128km, 0m, 198km]', copies.generate([old], self.root)[old['target']])
        for bad in (0, 1.5, True, '20', 300001):
            with self.subTest(bad=bad), self.assertRaises(copies.PlotError):
                copies.check_entry(dict(spec['slots']['2']['plots'][0], apart=bad))

    def test_a_boron_form_moves_with_it_and_a_script_without_a_point_is_refused(self):
        made = ET.fromstring('<a><get_safe_pos result="$HQPosition" value="position.[9000m, 0m, 93404m]"/><get_safe_pos result="$Else" '
                             'value="position.[9000m, 0m, 93404m]"/><set_value name="$HQPosition" exact="position.[$Here.x, 0m, 1km]"/></a>')
        copies.move_point(made, 'A', -20000)
        self.assertEqual([e.get('value') or e.get('exact') for e in made],
                         ['position.[9000m - 20000m, 0m, 93404m]', 'position.[9000m, 0m, 93404m]', 'position.[$Here.x - 20000m, 0m, 1km]'])
        with self.assertRaisesRegex(copies.PlotError, 'names no place'):
            copies.move_point(ET.fromstring('<a><safepos value="$HQPosition"/></a>'), 'A', -20000)

    def test_every_other_company_has_the_usual_way_whoever_hosts(self):
        for base in (T1, 'war_start'):
            with self.subTest(base=base):
                spec = self.spec(base, {2: 'war_start'}, 'factions')
                [hq] = spec['slots']['2']['plots']
                self.assertEqual((hq['id'], hq['copy'], hq['faction']), ('hq', 'X4Ep1_Mentor_Subscriptions_P2', 'x4lan_player2'))
                self.assertNotIn('before', hq)   # nothing tells it to wait: X4's usual way begins
                self.assertNotIn('terran_way', spec)
        self.assertNotIn('plots', self.spec(T1, {2: 'war_start'}, 'factions', {2: 'world,hq'})['slots']['2'])
        self.assertNotIn('plots', self.spec(T1, {2: 'war_start'}, 'coop')['slots']['2'])   # one company: player 1's plot is everyone's

    def test_one_company_the_games_one_story_begins_once_for_the_friend_who_comes_first(self):
        spec = self.spec('war_start', {2: 'war_start', 3: T1, 4: T1}, 'coop', story_if=(3, 4))
        self.assertEqual([e['id'] for e in spec['slots']['3']['plots']], ['story', 'yaki'])   # no copy of the way: the game's one
        self.assertEqual(spec['terran_way'], {'station': STATION, 'slots': [], 'shared': [{'slot': 3, 'start': T1}, {'slot': 4, 'start': T1}]})
        _, begins = branches(spec)
        for code, station in (('103', 'md.$X4LAN_WayStation.{3}'), ('104', 'md.$X4LAN_WayStation.{4}')):
            # each of them may: a friend who never comes, or comes late, keeps it from nobody; begun once, it is asked no more
            [once] = [e for e in begins[code] if e.tag == 'do_if' and e.get('value') == 'not md.$X4LAN_TerranWay?']
            made = [(e.tag, e.get('name') or e.get('cue')) for e in once if e.tag in ('set_value', 'signal_cue')]
            self.assertEqual(made, [('set_value', 'md.$X4LAN_TerranWay'), ('signal_cue', 'md.Story_HQ_Discovery.Start')])
            self.assertEqual(once.find("set_value[@name='md.$X4LAN_TerranWay']").get('exact'), f"'{T1}'")
            self.assertEqual(len(begins[code].findall('.//create_station')), 1)
            self.assertIn(station, [e.get('name') for e in once.iter('set_value')])
            self.assertIsNone(begins[code].find('signal_cue'))   # nothing of it outside that question
        # a Terran host's game has it already, as X4 begins it
        self.assertNotIn('terran_way', self.spec(T1, {2: T1}, 'coop', story_if=(2,)))
        # left out by name
        self.assertNotIn('terran_way', self.spec('war_start', {2: T1}, 'coop', {2: 'world,terran_way'}, story_if=(2,)))
        own = self.spec('war_start', {2: T1}, 'factions', {2: 'world,terran_way'}, story_if=(2,))
        self.assertEqual([e['id'] for e in own['slots']['2']['plots']], ['story', 'yaki', 'hq'])
        self.assertNotIn('before', own['slots']['2']['plots'][2])   # without that way the usual one

    def shared(self, base='war_start', starts=None):
        """A game of one company with the scripts in the shape X4's have: every friend's own Terran way."""
        catalog = way_data(Path(self.dir.name) / f'shared-{base}', SHARED_WAY, SHARED_HQ)
        starts = starts or {2: T1}
        return self.spec(base, starts, 'coop', catalog=catalog, story_if=tuple(starts)), catalog.scripts

    def test_one_company_every_friend_has_the_way_as_their_own(self):
        for base in ('war_start', T1):   # another start's host, and a Terran host, who has X4's own script
            with self.subTest(base=base):
                spec, root = self.shared(base, {2: T1, 3: 'war_start', 4: T1})
                self.assertNotIn('left_out', spec)
                plots = spec['slots']['4']['plots']
                self.assertEqual([(e['id'], e.get('shares'), e['faction']) for e in plots],
                                 [('story', None, None), ('yaki', None, None), ('hq', 'way', None), ('terran_way', 'way', None)])
                self.assertEqual([(e['id'], e['shares']) for e in spec['slots']['3']['plots'] + spec['own_plots']], [('hq', True), ('hq', True)])
                self.assertEqual(plots[2]['before'], ['$TerranVariant'])
                self.assertEqual(spec['terran_way'], {'station': STATION, 'slots': [2, 4], 'shared': [], 'one': True})
                self.assertEqual(session_start.terran_way(spec), spec['terran_way'])
                copies.all_plots(spec)
                md, begins = branches(spec)
                for k in (2, 4):   # X4's own script never goes to them
                    [said] = begins[f'10{k}'].findall(f"set_value[@name='md.$X4LAN_WayCopies.{{{k}}}']")
                    self.assertEqual(said.get('exact'), 'true')
                    self.assertEqual(len(begins[f'10{k}'].findall('.//create_station')), 1)
                self.assertNotIn('WayCopies.{3}', ET.tostring(md, encoding='unicode'))
                self.assertNotIn('md.Story_HQ_Discovery.', ET.tostring(md, encoding='unicode'))   # it is player 1's or nobody's
                found = ' '.join(v for e in plots for v in [ET.tostring(tree(e, root), encoding='unicode')])
                self.assertNotRegex(found, r'md\.Story_HQ_Discovery\.|md\.Story_Yaki\.')   # every step of one leads to the next of the same player

    def test_one_company_the_first_one_home_gives_the_station_to_x4s_own_script(self):
        spec, root = self.shared()
        way = tree(spec['slots']['2']['plots'][3], root)
        last = way.find(".//cue[@name='Last']/actions")
        stock, mine = 'md.X4Ep1_Mentor_Subscriptions', 'md.X4Ep1_Mentor_Subscriptions_P2.Phase_Terranborn'
        goes = last.find("set_value[@name='$X4LAN_Goes']").get('exact')
        for word in ('.Start.$X4LAN_Copies', '.X4LAN_Arrival.state == cuestate.waiting', '.Phase_Terranborn.state == cuestate.waiting'):
            self.assertIn('@' + stock + word, goes)
        self.assertIn(f'not @{stock}.Start.$HQ.exists', goes)
        first, later = last.find('do_if'), last.find('do_elseif')
        self.assertEqual(later.get('value'), mine + '.state == cuestate.waiting')   # else the company's all the same, and no second begin
        self.assertEqual([(e.tag, e.get('cue') or e.get('name'), e.get('param')) for e in first],
                         [('set_value', stock + '.Start.$X4LAN_HolderSlot', None), ('signal_cue_instantly', stock + '.X4LAN_StoryTake', None),
                          ('signal_cue_instantly', stock + '.Phase_Terranborn', '$HandoverTable')])
        self.assertEqual([(e.tag, e.get('cue'), e.get('param')) for e in later], [('signal_cue_instantly', mine, '$HandoverTable')])
        self.assertEqual(last.find('set_owner').get('faction'), 'faction.player')
        # nothing wakes the usual way of a player who has this one; a player without it still begins it when it is another's
        names = lambda e: {c.get('name') for c in tree(e, root).iter('cue')}
        self.assertNotIn('X4LAN_Wake', names(spec['slots']['2']['plots'][2]))
        self.assertIn('X4LAN_Leave', names(spec['slots']['2']['plots'][2]))
        self.assertIn('X4LAN_Wake', names(spec['own_plots'][0]))
        other = way_data(Path(self.dir.name) / 'twice', SHARED_WAY.replace('<fade_screen/>',
                         '<signal_cue_instantly cue="md.X4Ep1_Mentor_Subscriptions.Phase_Terranborn" param="$HandoverTable"/>'), SHARED_HQ)
        spec = self.spec('war_start', {2: T1}, 'coop', catalog=other, story_if=(2,))   # another shape: the game's one way, as before
        self.assertEqual([e['id'] for e in spec['slots']['2']['plots']], ['story', 'yaki', 'hq'])
        self.assertNotIn('left_out', spec)
        self.assertNotIn('plots_before', spec['slots']['2'])

    def test_a_save_names_the_copies_older_launchers_can_make(self):
        spec, root = self.shared('war_start', {2: T1, 3: 'war_start'})
        slot = spec['slots']['2']
        self.assertEqual([(e['id'], e.get('shares')) for e in slot['plots_before']], [('story', None), ('yaki', None), ('hq', True)])
        copies.generate(slot['plots_before'], root)
        self.assertEqual(spec['terran_way_before'], {'station': STATION, 'slots': [], 'shared': [{'slot': 2, 'start': T1}]})
        saved = saves.for_older(spec)
        self.assertEqual((saved['slots']['2']['plots'], saved['slots']['2']['plots_now']), (slot['plots_before'], slot['plots']))
        self.assertEqual((saved['terran_way'], saved['terran_way_now']), (spec['terran_way_before'], spec['terran_way']))
        self.assertEqual(saved['slots']['3'], spec['slots']['3'])
        self.assertEqual(saves.from_older(saved, 1), spec)
        # carried on by an older launcher, which takes our field along and played the others: those are the game's
        back = saves.from_older(saved, None)
        self.assertEqual(back['slots']['2']['plots'], slot['plots_before'])
        self.assertFalse({'plots_now', 'plots_before'} & set(back['slots']['2']) or 'terran_way_now' in back)
        # a Terran host's game had no field of its own for the way
        spec, _ = self.shared(T1)
        self.assertIsNone(spec['terran_way_before'])
        self.assertNotIn('terran_way', saves.for_older(spec))
        self.assertEqual(saves.from_older(saves.for_older(spec), 1), spec)
        own = self.spec('war_start', {2: T1}, 'factions', story_if=(2,))
        self.assertIs(saves.for_older(own), own)

    def test_a_changed_script_never_keeps_a_game_from_beginning(self):
        broken = way_data(Path(self.dir.name) / 'broken', WAY.replace('<find_station name="$HQ"', '<find_station name="$Else"'))
        spec = self.spec('war_start', {2: T1}, 'factions', catalog=broken, story_if=(2,))
        self.assertEqual([e['id'] for e in spec['slots']['2']['plots']], ['story', 'yaki', 'hq'])
        self.assertEqual([(e['slot'], e['what']) for e in spec['left_out']], [(2, 'terran_way')])
        self.assertIn('looks for $HQ 0 times', spec['left_out'][0]['why'])
        self.assertIn("slot 2 begins without the Terran way to a headquarters: ", session_start.left_out_words(spec['left_out'])[0])
        self.assertEqual(session_start.left_out_config(spec), ["X4LAN_CONFIG.native_gate_left_out = {{2,'terran_way'}}"])
        self.assertEqual(session_start.left_out_config(dict(spec, **{'continue': {'name': 'a'}})), [])   # said when the game began
        self.assertEqual(session_start.left_out_config(None), [])
        no_station = way_data(Path(self.dir.name) / 'no_station', WAY.replace('create_station', 'create_thing'))
        spec = self.spec('war_start', {2: T1}, 'factions', catalog=no_station, story_if=(2,))
        self.assertEqual([(e['slot'], e['what']) for e in spec['left_out']], [(None, 'terran_way')])
        self.assertNotIn('terran_way', spec)
        # a start's own story: a pick begins without it, --story by name still refuses
        story = Path(broken.scripts) / 'ego_dlc_terran/md/story_yaki.xml'
        story.write_text(story.read_text(encoding='utf-8').replace('<cue name="Start"', '<cue name="Begin"', 1), encoding='utf-8')
        spec = self.spec('war_start', {2: T1}, 'coop', catalog=broken, story_if=(2,))
        self.assertNotIn('plots', spec['slots']['2'])
        # ('hq': this data's headquarters script has no raid to hand a station over at: test_two_headquarters.py)
        self.assertEqual([(e['slot'], e['what']) for e in spec['left_out']], [(2, 'story'), (2, 'hq')])
        with self.assertRaisesRegex(session_start.SessionError, 'its story as its own copy'):
            self.spec('war_start', {2: T1}, 'coop', catalog=broken, story=(2,))
        # the usual headquarters plot, which nobody asks for by name
        other = way_data(Path(self.dir.name) / 'other', hq=HQ_PLOT.replace('<cue name="Start"', '<cue name="Begin"', 1))
        spec = self.spec('war_start', {2: 'war_start'}, 'factions', catalog=other)
        self.assertNotIn('plots', spec['slots']['2'])
        self.assertEqual([(e['slot'], e['what']) for e in spec['left_out']], [(2, 'hq')])

    def test_the_chat_says_what_was_left_out(self):
        chat = (ROOT / 'tools/dev/native_gate_chat.lua').read_text(encoding='utf-8')
        said = set(re.findall(r'(\w+)=', re.search(r'M\.LEFT_OUT=\{(.*?)\}', chat).group(1)))
        self.assertEqual(said, set(session_start.LEFT_OUT))
        self.assertEqual(chat.count('M.say_left_out()'), 2)
        self.assertIn("'native_gate_left_out'", (ROOT / 'tools/dev/native_gate_defaults.lua').read_text(encoding='utf-8'))

    def test_the_gate_has_room_for_the_names_of_eight_players(self):
        spec = self.spec(T1, {k: T1 for k in range(2, 9)}, 'factions', story_if=tuple(range(2, 9)))
        lines, _, _, _ = players.story_config(spec)
        self.assertEqual(lines[-1], "X4LAN_CONFIG.native_gate_plot_first = {'GS_Terran1','Story_HQ_Discovery','Story_Yaki',"
                                    "'X4Ep1_Mentor_Subscriptions'}")
        kept = int(re.search(r'#define MPP_FIRST (\d+)u', (ROOT / 'src/native/engine/players/missions/mission_owners/types.h')
                             .read_text(encoding='utf-8')).group(1))
        rust = int(re.search(r'pub const FIRST: usize = (\d+);', (ROOT / 'src/native/rust/engine/players/missions/mission_owners/types.rs')
                             .read_text(encoding='utf-8')).group(1))
        self.assertEqual(kept, rust)
        owned = sum(len(s['plots']) for s in spec['slots'].values())   # a continued game names each copy too (native_gate_plot_owned)
        self.assertGreaterEqual(kept, 41 + 4 + owned)

    def test_a_terran_way_field_is_checked(self):
        way = {'station': STATION, 'slots': [2], 'shared': []}
        self.assertEqual(session_start.terran_way({'terran_way': way}), way)
        self.assertIsNone(session_start.terran_way({}))
        for bad in (dict(way, slots=[1]), dict(way, slots=['2']), dict(way, shared=[{'slot': 9, 'start': T1}]),
                    dict(way, shared=[{'slot': 2, 'start': "a' or '"}]), dict(way, shared=[{'slot': 2}]),
                    dict(way, shared={'slot': 2, 'start': T1}), dict(way, shared=None), dict(way, station={}), []):
            with self.subTest(bad=bad), self.assertRaises(session_start.SessionError):
                session_start.terran_way({'terran_way': bad})


class ContinueTests(unittest.TestCase):
    """Games of 0.29.4 and 0.29.5: two cadets, a company each, one Terran way. The way's end gives the station to the company of
    whoever flew it, and that company needs its own headquarters plot for it."""

    def setUp(self):
        self.dir = tempfile.TemporaryDirectory()
        self.addCleanup(self.dir.cleanup)
        self.catalog = way_data(self.dir.name)
        self.lines = []

    def session(self, base, plots, mode='factions'):
        return {'mode': mode, 'base_start': base, 'players': 2, 'slots': {'2': {'gamestart': T1, 'plots': plots}},
                'continue': {'format': milestones.CONTINUE_FORMAT, 'name': 'desync-t1234', 'slots': {'2': {}}}}

    def before(self):   # as 0.29.5 made player 2's: the start's story and the plot after it
        return copies.story_entries(CADET, T1, 2, self.catalog.scripts, 'x4lan_player2', ['yaki'])

    def one_company(self, base, starts, way=None, **block):
        """A game of one shared company as a launcher without copies of the way saved it: made now, and named as those name it."""
        self.shared = way_data(Path(self.dir.name) / 'one', way or SHARED_WAY, SHARED_HQ)
        spec = WayTests.spec(self, base, starts, 'coop', catalog=self.shared, story_if=tuple(starts))
        out = dict(saves.from_older(saves.for_older(spec), None), mode='coop', base_start=base)
        out['continue'] = dict({'format': milestones.CONTINUE_FORMAT, 'name': 'desync-t1234', 'slots': {str(k): {} for k in starts}}, **block)
        return out

    def carry(self, session, environ=None):
        return milestone.hq_plots(session, self.shared, self.lines.append, environ=environ or {})

    def test_one_company_every_cadet_of_an_older_game_gets_the_way_as_their_own_once(self):
        session = self.one_company(T1, {2: T1, 3: 'war_start'})
        was = {k: v['plots'] for k, v in session['slots'].items()}
        mine = session['own_plots']
        self.assertEqual(self.carry(session), {1: ['Story_HQ_Discovery_P1'], 2: ['Story_HQ_Discovery_P2']})
        self.assertEqual(session['continue']['new_plots'], [[1, 'Story_HQ_Discovery_P1'], [2, 'Story_HQ_Discovery_P2']])
        milestones.check_continue(session['continue'])
        self.assertEqual((session['own_plots_before'], session['slots']['2']['plots_before']), (mine, was['2']))
        self.assertEqual(session['slots']['3']['plots'], was['3'])   # the usual way is theirs already
        for old, new in ((mine, session['own_plots']), (was['2'], session['slots']['2']['plots'])):
            self.assertEqual([e['copy'] for e in new[:-1]], [e['copy'] for e in old])   # the steps the save holds go on
            self.assertEqual((new[-1]['id'], new[-1]['shares'], new[-1]['carried']), ('terran_way', 'way', True))
        copies.all_plots(session)
        for entries in (session['own_plots'], session['slots']['2']['plots']):
            copies.generate(entries, self.shared.scripts)
        session.update(session_start.way_fields(session['slots'], 'coop', T1, self.shared, own_plots=session['own_plots']))
        self.assertEqual(session_start.terran_way(session)['slots'], [1, 2])
        # the next save names both forms, an older launcher finds what it can make, and the next Continue begins nothing
        saved = saves.for_older(session)
        self.assertEqual((saved['own_plots'], saved['slots']['2']['plots']), (mine, was['2']))
        self.assertEqual(saves.from_older(saved, 1), session)
        back = saves.from_older(saved, None)
        self.assertFalse({'own_plots_now', 'own_plots_before', 'terran_way_now'} & set(back))
        self.assertEqual(back['own_plots'], mine)
        again = dict(session, **{'continue': {'format': milestones.CONTINUE_FORMAT, 'name': 'desync-t1234', 'slots': {'2': {}, '3': {}}}})
        self.assertEqual(self.carry(again), {})
        self.assertNotIn('new_plots', again['continue'])

    def test_one_company_the_running_game_says_who_still_wants_a_ship_of_their_own(self):
        session = self.one_company(T1, {2: T1})
        self.carry(session)
        session.update(session_start.way_fields(session['slots'], 'coop', T1, self.shared, own_plots=session['own_plots']))
        _, begins = branches(session, copies.all_plots)
        taker = '@md.Story_HQ_Discovery.Start.$X4LAN_Taker'
        for k, asks in ((1, f'{taker} ge 2'), (2, f'not ({taker} == 2)')):
            [branch] = [b for b in begins.values() if any(e.get('cue') == f'md.Story_HQ_Discovery_P{k}.Start' for e in b.iter('signal_cue_instantly'))]
            wanted = branch.find('do_if').get('value')
            self.assertTrue(wanted.startswith(asks + ' and not @md.X4Ep1_Mentor_Subscriptions_P'), wanted)
            self.assertIn('$TerranVariant or not (@md.Story_Yaki' + ('' if k == 1 else '_P2') + '.Ch9_1_Conversation_HQ', wanted)
            # neither the station, nor the mark, nor the beginning without it
            self.assertFalse([e.tag for e in branch if e.tag in ('create_station', 'signal_cue_instantly', 'set_value')])
            self.assertEqual(len(branch.findall('do_if//create_station')), 1)
            idle = branch.find('do_if/do_if')   # a way begun for the friends alone, which nobody has taken, ends
            self.assertTrue(idle.get('value').startswith('md.$X4LAN_TerranWay? and not ' + taker), idle.get('value'))
            self.assertEqual(idle.find('cancel_cue').get('cue'), 'md.Story_HQ_Discovery.Start')
        for b in begins.values():   # the stories the save holds are begun by nobody's station
            if not any('Story_HQ_Discovery_P' in (e.get('cue') or '') for e in b.iter('signal_cue_instantly')):
                self.assertEqual(b.findall('.//create_station'), [])

    def test_one_company_the_carried_way_begins_when_its_players_own_story_has_given_the_order(self):
        """md-0298q6-oberth-onef2: WAY_GIVEN slot=1 waits=0. The copy asked for the step that gives the order, which X4 opens only
        behind the story's activation: the order never came."""
        session = self.one_company(T1, {2: T1})
        self.carry(session)
        for entries, slot in ((session['own_plots'], 1), (session['slots']['2']['plots'], 2)):
            [top] = tree(entries[-1], self.shared.scripts).findall('cues/cue')
            state, said = play(top, {'Start'})
            self.assertEqual((state['X4LAN_Given'], state['Activate_Story'], state.get('Ch1_Intro_Fly_To_Scientist')), ('waiting', 'waiting', None))
            state, said = play(top, {'Start', 'X4LAN_Given'})
            self.assertEqual((state['Activate_Story'], state.get('Ch1_Intro_Fly_To_Scientist')), ('complete', 'complete'))
            told = [(now, re.match(r"'\[X4LAN\] (WAY_\w+) slot=(\d)", text).groups()) for now, text in said if 'WAY_' in text]
            self.assertEqual(told, [(10, ('WAY_GIVEN', str(slot))), (15, ('WAY_ORDER', str(slot)))])

    def test_one_company_x4s_own_script_is_player_1s_only_when_the_others_have_copies(self):
        first = lambda session: next((l for l in players.story_config(session)[0] if 'plot_first' in l), '')
        session = self.one_company(T1, {2: T1})
        session.update(session_start.way_fields(session['slots'], 'coop', T1, self.shared, own_plots=session['own_plots']))
        self.assertNotIn("'Story_HQ_Discovery'", first(session))
        self.carry(session)
        session.update(session_start.way_fields(session['slots'], 'coop', T1, self.shared, own_plots=session['own_plots']))
        self.assertIn("'Story_HQ_Discovery'", first(session))
        self.assertIn("'Story_HQ_Discovery_P1'", first(session))

    def test_one_company_what_keeps_an_older_game_as_it_was(self):
        session = self.one_company('war_start', {2: T1})   # player 1 did not bring the start: theirs is the usual way
        self.assertEqual(sorted(self.carry(session)), [2])
        self.assertNotIn('own_plots_before', session)
        session = self.one_company(T1, {2: T1})
        self.assertEqual(self.carry(session, {'X4LS_HQ_PLOTS': '0'}), {})
        self.assertNotIn('plots_before', session['slots']['2'])
        # who comes new is not in the save: build_spec has given them theirs
        session = self.one_company(T1, {2: T1}, late=[2], slots={})
        self.assertEqual(sorted(self.carry(session)), [1])
        # a script without the step that sends the player to the ship: everything as saved, with a line
        session = self.one_company(T1, {2: T1}, SHARED_WAY.replace('Ch1_Intro_Fly_To_Scientist', 'Other'))
        self.lines.clear()
        self.assertEqual(self.carry(session), {})
        self.assertIn('stays one for the whole company', self.lines[0])
        self.assertNotIn('own_plots_before', session)

    def test_player_2_gets_a_headquarters_plot_that_waits(self):
        session = self.session(T1, self.before())
        self.assertEqual(milestone.hq_plots(session, self.catalog, self.lines.append, environ={}), {2: ['X4Ep1_Mentor_Subscriptions_P2']})
        self.assertEqual(session['slots']['2']['plots'][-1]['before'], ['$TerranVariant'])
        self.assertEqual(session['continue']['new_plots'], [[2, 'X4Ep1_Mentor_Subscriptions_P2']])
        self.assertIn('waits', self.lines[0])
        milestones.check_continue(session['continue'])
        self.assertEqual(session_start.way_field(session['slots'], 'factions', T1, self.catalog), {})   # no second way, no second station
        self.assertEqual(milestone.hq_plots(session, self.catalog, self.lines.append, environ={}), {})   # once

    def test_only_a_cadet_with_its_story_and_a_company_of_its_own(self):
        for session in (self.session(T1, self.before(), 'coop'), self.session(T1, []), self.session('war_start', self.before())):
            with self.subTest(mode=session['mode'], base=session['base_start'], plots=len(session['slots']['2']['plots'])):
                self.assertEqual(milestone.hq_plots(session, self.catalog, self.lines.append, environ={}), {})


if __name__ == '__main__':
    unittest.main()
