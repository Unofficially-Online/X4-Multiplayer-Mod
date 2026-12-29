"""The headquarters plot per player (19 Dec, the owner's own-companies game: player 2's headquarters had no office, no
Boso Ta lab and no mentor; X4 runs its headquarters plot, md X4Ep1_Mentor_Subscriptions, for player 1 alone): a slot whose
start comes with the headquarters (the start's story states) gets the plot as its own copy, ON BY DEFAULT in own companies,
in a new session (session_start.build_spec) and in a continued one (src/lockstep/launcher/milestone.py hq_plots), where it
alone begins for a slot that played before. Synthetic starts and a plot script of our own text (the shapes the stock
script has: its root cue reads the story states, writes the mentor into a global, finds the faction's headquarters); no
X4 and no game file. That X4 runs the copy as player 2 is a live run's (state/hq-office.md)."""
import os
from pathlib import Path
import sys
import tempfile
import unittest
import xml.etree.ElementTree as ET

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / 'tools' / 'dev'))
sys.path.insert(0, str(ROOT / 'tools'))
sys.path.insert(0, str(ROOT / 'src'))
import native_gate_gamestarts as gamestarts  # noqa: E402
import native_gate_milestones as milestones  # noqa: E402
import native_gate_players as players  # noqa: E402
import native_gate_plot_copies as copies  # noqa: E402
import native_gate_session_start as session_start  # noqa: E402
from lockstep.launcher import milestone  # noqa: E402

GAMESTARTS = '''<?xml version="1.0" encoding="utf-8"?>
<gamestarts>
 <groups><group group="1"/></groups>
 <gamestart id="base_start" group="1">
  <location galaxy="xu_ep2_universe_macro" zone="zone001_cluster_80_sector001_macro"><position x="0" y="0" z="0"/></location>
  <player macro="character_tst_macro" money="10"><ship macro="ship_tst_s_scout_01_a_macro"/></player>
 </gamestart>
 <gamestart id="hq_start" group="1">
  <location galaxy="xu_ep2_universe_macro" zone="zone001_cluster_81_sector001_macro"><position x="0" y="0" z="0"/></location>
  <player macro="character_tst_macro" money="10"><ship macro="ship_tst_s_scout_01_a_macro"/></player>
  <universe><stories><story ref="story_other" state="1"/><story ref="story_hq_boso" state="1"/></stories></universe>
 </gamestart>
 <gamestart id="dal_start" group="1">
  <location galaxy="xu_ep2_universe_macro" zone="zone001_cluster_82_sector001_macro"><position x="0" y="0" z="0"/></location>
  <player macro="character_tst_macro" money="10"><ship macro="ship_tst_s_scout_01_a_macro"/></player>
  <universe><stories><story ref="story_hq_dal" state="1"/><story ref="story_hq_boso" state="0"/></stories></universe>
 </gamestart>
</gamestarts>
'''
# Our own text in the shape of the stock headquarters plot's parts the copy changes.
PLOT = '''<?xml version="1.0" encoding="utf-8"?>
<mdscript name="X4Ep1_Mentor_Subscriptions" xmlns:xsi="http://www.w3.org/2001/XMLSchema-instance" xsi:noNamespaceSchemaLocation="md.xsd">
  <cues>
    <cue name="Start" namespace="this" version="25">
      <conditions>
        <event_cue_signalled cue="md.Setup.Start"/>
      </conditions>
      <actions>
        <create_cue_actor name="$Mentor" cue="namespace" macro="character_tst_mentor_macro"/>
        <set_value name="md.$PersistentCharacters.$BosoTa" exact="$Mentor"/>
        <set_value name="md.$PersistentCharacters.$BosoTa.$cutscenekey" exact="table[]"/>
        <set_value name="md.$PersistentCharacters.$BosoTaOther" exact="null"/>
        <debug_text text="'md.$PersistentCharacters.$BosoTa stays a name in a text'"/>
        <set_value name="$story_hq_boso" exact="gamestart.storystate.story_hq_boso"/>
        <set_value name="$story_hq_dal" exact="gamestart.storystate.story_hq_dal"/>
        <set_value name="md.Signal_Leaks.Manager.$SuppressSignalLeakGeneration" exact="true"/>
        <set_value name="$HQPosition" exact="position.[128km, 0m, 198km]"/>
        <do_if value="not md.Signal_Leaks.Manager.$SuppressSignalLeakGeneration"><signal_cue cue="md.Signal_Leaks.TriggerPopulation"/></do_if>
      </actions>
      <cues>
        <cue name="Initialise">
          <conditions><check_value value="not $CurrentPhase"/></conditions>
          <actions>
            <do_if value="player.module == 'tst_scientist' or $story_hq_boso or $story_hq_dal">
              <find_station_by_true_owner name="$HQ" macro="macro.station_tst_hq_macro" faction="faction.player" space="player.galaxy"/>
              <signal_cue cue="Manage_Office"/>
            </do_if>
          </actions>
        </cue>
        <cue name="Manage_Office">
          <conditions><event_cue_signalled/></conditions>
          <actions>
            <create_dynamic_interior roomname="$OfficeRoom" object="$HQ" persistent="true"/>
            <do_if value="@md.$PersistentCharacters.$BosoTa.exists and md.$PersistentCharacters.$BosoTa.isclass.npc" comment="reads"/>
            <do_if value="md.$PersistentCharacters.$DalBusta.isclass.npc">
              <signal_objects object="md.$PersistentCharacters.$DalBusta" param="'new_hq_interior'" param2="$OfficeRoom"/>
            </do_if>
            <set_value name="md.X4Ep1_Mentor_Subscriptions.Start.$Met" exact="player.headquarters == $HQ"/>
          </actions>
        </cue>
      </cues>
    </cue>
  </cues>
</mdscript>
'''
BOSO = 'md.$PersistentCharacters.$BosoTa'
DAL = 'md.$PersistentCharacters.$DalBusta'
LEAKS = 'md.Signal_Leaks.Manager.$SuppressSignalLeakGeneration'


def game_data(folder):
    """(catalog, root): the synthetic starts and the plot script, one tree as the launcher's unpacked data is."""
    root = Path(folder) / 'gamedata'
    for name, text in (('base/libraries/gamestarts.xml', GAMESTARTS), ('base/md/x4ep1_mentor_subscription.xml', PLOT)):
        (root / name).parent.mkdir(parents=True, exist_ok=True)
        (root / name).write_text(text, encoding='utf-8')
    return gamestarts.Catalog(root, root), root


def copy_tree(entry, root):
    return ET.fromstring(copies.generate([entry], root)[entry['target']].split('-->', 1)[1])


def values(tree):
    return [v for e in tree.iter() for v in e.attrib.values()]


class HqCopyTests(unittest.TestCase):
    def setUp(self):
        self.dir = tempfile.TemporaryDirectory()
        self.addCleanup(self.dir.cleanup)
        self.catalog, self.root = game_data(self.dir.name)

    def test_the_catalog_reads_a_starts_story_states(self):
        self.assertEqual(self.catalog.story_states('hq_start'), {'story_other': 1, 'story_hq_boso': 1})
        self.assertEqual(self.catalog.story_states('dal_start'), {'story_hq_dal': 1, 'story_hq_boso': 0})
        self.assertEqual(self.catalog.story_states('base_start'), {})
        self.assertEqual(self.catalog.story_states('no_such_start'), {})
        self.assertTrue(copies.hq_start({'story_hq_boso': 1}))
        self.assertTrue(copies.hq_start({'story_hq_dal': 1, 'story_hq_boso': 0}))
        self.assertFalse(copies.hq_start({'story_hq_boso': 0, 'story_other': 1}))
        self.assertFalse(copies.hq_start({}))
        self.assertEqual(copies.hq_sets({'story_hq_dal': 1}), {'$story_hq_boso': 'false', '$story_hq_dal': 'true'})

    def test_a_slots_copy_takes_its_starts_headquarters_path_with_its_own_mentor(self):
        e = copies.hq_entry(2, self.root, 'x4lan_player2', 'hq_start', self.catalog.story_states('hq_start'))
        self.assertEqual((e['id'], e['copy'], e['target'], e['module'], e['faction']),
                         ('hq', 'X4Ep1_Mentor_Subscriptions_P2', 'md/x4lan_plot_hq_p2.xml', 'hq_start', 'x4lan_player2'))
        self.assertEqual((e['set'], e['keep'], e['watch']),
                         ({'$story_hq_boso': 'true', '$story_hq_dal': 'false'}, [BOSO, DAL, LEAKS], copies.WATCH))
        copies.check_entry(e)
        tree = copy_tree(e, self.root)
        self.assertEqual(tree.get('name'), 'X4Ep1_Mentor_Subscriptions_P2')
        start = tree.find("cues/cue[@name='Start']")
        sets = {a.get('name'): a.get('exact') for a in start.find('actions') if a.tag == 'set_value'}
        # the slot's start's story states, not the game's (player 1's) start
        self.assertEqual((sets['$story_hq_boso'], sets['$story_hq_dal']), ('true', 'false'))
        # X4's one switch for the ordinary signal leaks stays as player 1's script has it: the copy turns a word of its own
        self.assertEqual(sets[LEAKS + '_P2'], 'true')
        self.assertNotIn(LEAKS, sets)
        self.assertIn(f'not @{LEAKS}_P2', values(tree))
        self.assertIn('md.Signal_Leaks.TriggerPopulation', values(tree))   # the script itself is the game's
        # its own mentor in a global of its own; another global and a name inside a text stay as they were
        self.assertEqual(sets['md.$PersistentCharacters.$BosoTa_P2'], '$Mentor')
        self.assertIn('md.$PersistentCharacters.$BosoTa_P2.$cutscenekey', sets)
        self.assertIn('md.$PersistentCharacters.$BosoTaOther', sets)
        self.assertNotIn(BOSO, sets)
        self.assertIn("'md.$PersistentCharacters.$BosoTa stays a name in a text'", values(tree))
        # a kept global is read with '@' (a copy may read one it never wrote), written as it is
        self.assertIn('@md.$PersistentCharacters.$BosoTa_P2.exists and @md.$PersistentCharacters.$BosoTa_P2.isclass.npc', values(tree))
        # player 1's diplomat is never told of this slot's lab: the copy asks its own (none)
        self.assertEqual(tree.find(".//signal_objects").get('object'), '@md.$PersistentCharacters.$DalBusta_P2')
        self.assertEqual(tree.find(".//signal_objects/..").get('value'), '@md.$PersistentCharacters.$DalBusta_P2.isclass.npc')
        self.assertFalse(any(DAL in v and DAL + '_P2' not in v for v in values(tree) if 'stays a name' not in v))
        # the slot's start, faction and headquarters where the stock script names the game's and the player's
        found = values(tree)
        self.assertIn("'hq_start' == 'tst_scientist' or $story_hq_boso or $story_hq_dal", found)
        self.assertIn('faction.x4lan_player2', found)
        self.assertIn('faction.x4lan_player2.headquarters == $HQ', found)
        self.assertIn('md.X4Ep1_Mentor_Subscriptions_P2.Start.$Met', found)
        self.assertFalse(any('player.module' in v or 'faction.player' in v or 'player.headquarters' in v for v in found))
        # another slot keeps another global; a start with the diplomat's story state sets that one
        three = copies.hq_entry(3, self.root, 'x4lan_player3', 'dal_start', self.catalog.story_states('dal_start'))
        self.assertEqual(three['set'], {'$story_hq_boso': 'false', '$story_hq_dal': 'true'})
        self.assertIn('md.$PersistentCharacters.$BosoTa_P3', [a.get('name') for a in copy_tree(three, self.root).iter('set_value')])
        with self.assertRaisesRegex(copies.PlotError, 'does not come with the headquarters'):
            copies.hq_entry(2, self.root, 'x4lan_player2', 'base_start', {})

    def test_entries_made_before_keep_their_copies(self):
        plain = copies.entry('hq', 2, self.root, 'x4lan_player2')
        self.assertNotIn('set', plain)
        self.assertNotIn('keep', plain)
        tree, _ = copies.stock_tree(self.root, copies.PLOTS['hq'])
        made = copies.copy_text(tree, plain['script'], plain['cue'], 2, 'x4lan_player2', None, None, None, copies.WATCH)
        self.assertEqual(copies.sha256_text(made), plain['sha256'])
        self.assertIn(BOSO, values(copy_tree(plain, self.root)))   # as before: the stock global
        # a continue's watch form keeps the new fields
        e = copies.hq_entry(2, self.root, 'x4lan_player2', 'hq_start', {'story_hq_boso': 1})
        self.assertEqual(copies.watched(e, self.root), e)
        old = dict(e, watch=None)
        tree, _ = copies.stock_tree(self.root, copies.PLOTS['hq'])
        old['sha256'] = copies.sha256_text(copies.copy_text(tree, e['script'], e['cue'], 2, 'x4lan_player2', e['set'], 'hq_start',
                                                            None, None, e['keep']))
        self.assertEqual(copies.watched(old, self.root)['sha256'], e['sha256'])

    def test_refusals(self):
        e = copies.hq_entry(2, self.root, 'x4lan_player2', 'hq_start', {'story_hq_boso': 1})
        for bad in (dict(e, set={'$story_hq_boso': "true' or '"}), dict(e, set={'story_hq_boso': 'true'}), dict(e, set={}),
                    dict(e, keep=['md.$X; drop']), dict(e, keep=[BOSO, BOSO]), dict(e, keep=[]), dict(e, keep='md.$A'),
                    dict(e, keep=['player.entity'])):
            with self.subTest(set=bad.get('set'), keep=bad.get('keep')), self.assertRaises(copies.PlotError):
                copies.check_entry(bad)
        with self.assertRaisesRegex(copies.PlotError, 'another launcher version'):
            copies.generate([dict(e, keep=['md.$PersistentCharacters.$DalBusta'])], self.root)
        with self.assertRaisesRegex(copies.PlotError, 'does not set'):
            copies.entry('hq', 2, self.root, 'x4lan_player2', None, None, {'$NotSet': 'true'})


class SessionDefaultTests(unittest.TestCase):
    def setUp(self):
        self.dir = tempfile.TemporaryDirectory()
        self.addCleanup(self.dir.cleanup)
        self.catalog, self.root = game_data(self.dir.name)

    def spec(self, mode, starts, omit=None):
        omit = {**{k: 'world' for k in starts}, **(omit or {})}
        return session_start.build_spec(self.catalog, 'base_start', 1 + len(starts), mode, starts, omit)

    def test_own_companies_give_a_slot_whose_start_comes_with_the_headquarters_its_own_plot(self):
        spec = self.spec('factions', {2: 'hq_start', 3: 'base_start', 4: 'dal_start'})
        [two] = spec['slots']['2']['plots']
        self.assertEqual((two['id'], two['copy'], two['module'], two['faction'], two['set']['$story_hq_boso']),
                         ('hq', 'X4Ep1_Mentor_Subscriptions_P2', 'hq_start', 'x4lan_player2', 'true'))
        # a start without the headquarters: its company goes X4's usual way to one, as player 1's does (27 Dec, the owner)
        self.assertEqual(spec['slots']['3']['plots'][0]['set'], {'$story_hq_boso': 'false', '$story_hq_dal': 'false'})
        self.assertEqual(spec['slots']['4']['plots'][0]['set'], {'$story_hq_boso': 'false', '$story_hq_dal': 'true'})
        self.assertEqual(list(copies.slot_plots(spec['slots'])), [2, 3, 4])
        lines, _, plots, _ = players.story_config(dict(spec, base_story=[]))
        self.assertEqual(lines, ["X4LAN_CONFIG.native_gate_story = {[2]={false,'X4Ep1_Mentor_Subscriptions_P2.Start'},"
                                 "[3]={false,'X4Ep1_Mentor_Subscriptions_P3.Start'},[4]={false,'X4Ep1_Mentor_Subscriptions_P4.Start'}}",
                                 "X4LAN_CONFIG.native_gate_plot_first = {'X4Ep1_Mentor_Subscriptions'}"])
        md = ET.fromstring(session_start.story_md({}, plots).split('-->', 1)[1])
        begins = {e.get('value'): e.find('signal_cue_instantly').get('cue') for e in md.find('cues/cue/actions') if e.tag == 'do_elseif'}
        self.assertEqual(begins, {'$slot == 102': 'md.X4Ep1_Mentor_Subscriptions_P2.Start',
                                  '$slot == 103': 'md.X4Ep1_Mentor_Subscriptions_P3.Start',
                                  '$slot == 104': 'md.X4Ep1_Mentor_Subscriptions_P4.Start'})

    def test_coop_omit_and_an_asked_plot(self):
        self.assertFalse(any(s.get('plots') for s in self.spec('coop', {2: 'hq_start'})['slots'].values()))   # this script's shape has no hand-over: test_two_headquarters.py
        self.assertNotIn('plots', self.spec('factions', {2: 'hq_start'}, {2: 'world,hq'})['slots']['2'])
        spec = self.spec('factions', {2: 'hq_start'})
        session_start.add_plots(spec, {2: ['hq_ready']}, self.root)   # asked by name: it takes the default's place
        self.assertEqual([e['id'] for e in spec['slots']['2']['plots']], ['hq_ready'])


SAVE = 'desync-t1234'


def continued(slots=None, mode='factions', **block):
    return {'mode': mode, 'base_start': 'base_start', 'players': 1 + len(slots or {'2': 0}),
            'slots': {k: {'gamestart': v, 'plots': []} for k, v in (slots or {'2': 'hq_start'}).items()},
            'continue': dict({'format': milestones.CONTINUE_FORMAT, 'name': SAVE, 'slots': {'2': {}}}, **block)}


class ContinueTests(unittest.TestCase):
    def setUp(self):
        self.dir = tempfile.TemporaryDirectory()
        self.addCleanup(self.dir.cleanup)
        self.catalog, self.root = game_data(self.dir.name)
        self.lines = []

    def test_a_game_made_before_gets_the_plot_for_its_player_2_and_begins_it_alone(self):
        session = continued()
        session['slots']['2']['plots'] = []
        added = milestone.hq_plots(session, self.catalog, self.lines.append, environ={})
        self.assertEqual(added, {2: ['X4Ep1_Mentor_Subscriptions_P2']})
        self.assertEqual(session['continue']['new_plots'], [[2, 'X4Ep1_Mentor_Subscriptions_P2']])
        self.assertIn('the headquarters plot is its own', self.lines[0])
        milestones.check_continue(session['continue'])
        session_start.plot_copies.slot_plots(session['slots'])
        lines, _, _, _ = players.story_config(session)
        # only the new copy begins (slot 2 played before: its other stories run on from the save)
        self.assertEqual(lines, ["X4LAN_CONFIG.native_gate_story = {[2]={false,'X4Ep1_Mentor_Subscriptions_P2.Start'}}",
                                 "X4LAN_CONFIG.native_gate_plot_first = {'X4Ep1_Mentor_Subscriptions'}"])
        self.assertEqual(milestones.owned_lines(session), [])   # claimed at its begin, not by name before it
        # the next continue of that game: the copy runs on from the save, the slot's by name; nothing is added again
        again = continued()
        again['slots']['2']['plots'] = session['slots']['2']['plots']
        self.assertEqual(milestone.hq_plots(again, self.catalog, self.lines.append, environ={}), {})
        self.assertNotIn('new_plots', again['continue'])
        self.assertEqual(players.story_config(again)[0], ["X4LAN_CONFIG.native_gate_plot_first = {'X4Ep1_Mentor_Subscriptions'}"])
        self.assertEqual(milestones.owned_lines(again), ["X4LAN_CONFIG.native_gate_plot_owned = {{'X4Ep1_Mentor_Subscriptions_P2',2}}"])

    def test_a_slot_with_another_start_a_coop_game_and_the_switch(self):
        session = continued({'2': 'base_start'})
        self.assertEqual(milestone.hq_plots(session, self.catalog, self.lines.append, environ={}), {})
        self.assertNotIn('new_plots', session['continue'])
        coop = continued(mode='coop')
        self.assertEqual(milestone.hq_plots(coop, self.catalog, self.lines.append, environ={}), {})
        off = continued()
        self.assertEqual(milestone.hq_plots(off, self.catalog, self.lines.append, environ={'X4LS_HQ_PLOTS': '0'}), {})
        self.assertEqual(off['slots']['2']['plots'], [])
        # a new player of this session (late) begins all its stories anyway: no new_plots entry for it
        late = continued({'2': 'hq_start', '3': 'hq_start'}, late=[3])
        self.assertEqual(milestone.hq_plots(late, self.catalog, self.lines.append, environ={}),
                         {2: ['X4Ep1_Mentor_Subscriptions_P2'], 3: ['X4Ep1_Mentor_Subscriptions_P3']})
        self.assertEqual(late['continue']['new_plots'], [[2, 'X4Ep1_Mentor_Subscriptions_P2']])
        lines = players.story_config(late)[0]
        self.assertEqual(lines[0], "X4LAN_CONFIG.native_gate_story = {[2]={false,'X4Ep1_Mentor_Subscriptions_P2.Start'},"
                                   "[3]={false,'X4Ep1_Mentor_Subscriptions_P3.Start'}}")

    def test_the_continue_block_refuses_other_new_plots(self):
        for bad in ([], [[0, 'X4Ep1_Mentor_Subscriptions_P0']], [[2, 'X4Ep1_Mentor_Subscriptions_P3']], [[2, "A_P2'"]],
                    [[3, 'B_P3'], [2, 'A_P2']], [['2', 'A_P2']], [[2, 'A_P2'], [2, 'A_P2']]):
            with self.subTest(bad=bad), self.assertRaises(milestones.MilestoneError):
                milestones.check_continue(continued(new_plots=bad)['continue'])


if __name__ == '__main__':
    unittest.main()
