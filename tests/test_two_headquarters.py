"""A headquarters for every player of ONE SHARED COMPANY (27 Dec, the owner): every player, player 1 too, plays the usual way as a
copy of X4's headquarters script; the first copy at the end of the raid hands its station to X4's own script, which slept until then
(native_gate_plot_copies.py share_way, native_gate_hq_usual_way.xml X4LAN_Sleep / X4LAN_Arrival / X4LAN_HolderTold). Synthetic
starts and a plot script of our own text; no X4 and no game file. That X4 plays it so is shown by games."""
import copy
from pathlib import Path
import re
import sys
import tempfile
import unittest
import xml.etree.ElementTree as ET

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / 'tests'))
import test_hq_plot_per_player as base  # noqa: E402

copies, players, session_start, milestones, milestone = base.copies, base.players, base.session_start, base.milestones, base.milestone
STOCK = 'X4Ep1_Mentor_Subscriptions'
TOLD = ('Research_Started', 'Research_Cancelled', 'Research_Completed')
LISTENER = '<cue name="{0}"><conditions><event_cue_signalled/></conditions><actions/></cue>'
WAY = ''.join(LISTENER.format(name) for name in (
    'Phase_SignalLeak', 'Phase_Terranborn', 'UnlockResearch', 'Datavaults', 'Patch_UnlockResearch', 'Research_Entry_Selected',
    'Research_Added', 'Boron_Arrives')) + ''.join(f'<cue name="{name}"><conditions><event_player_production_{word} research="true"/></conditions><actions/></cue>'
                                                  for name, word in zip(TOLD, ('started', 'cancelled', 'finished'))) + '''
        <cue name="Phase_Escape">
          <conditions><event_cue_signalled/></conditions>
          <cues>
            <cue name="Killed"><actions><signal_cue_instantly cue="Boron_Arrives" param="30s"/></actions></cue>
            <cue name="Launched"><actions><signal_cue_instantly cue="Boron_Arrives" param="30s"/></actions></cue>
          </cues>
        </cue>
'''
PLOT = base.PLOT.replace('        <cue name="Manage_Office">', WAY + '        <cue name="Manage_Office">')


class TwoHeadquarters(unittest.TestCase):
    def setUp(self):
        self.dir = tempfile.TemporaryDirectory()
        self.addCleanup(self.dir.cleanup)
        self.catalog, self.root = base.game_data(self.dir.name)
        (self.root / 'base/md/x4ep1_mentor_subscription.xml').write_text(PLOT, encoding='utf-8')

    def spec(self, starts, mode='coop', first='base_start', omit=None):
        return session_start.build_spec(self.catalog, first, 1 + len(starts), mode, starts, {**{k: 'world' for k in starts}, **(omit or {})})

    def session(self, starts, **more):
        return dict(self.spec(starts, **more), base_story=[])

    def test_every_player_has_a_copy_and_the_stock_script_is_nobodys(self):
        spec = self.session({2: 'base_start', 3: 'base_start'})
        plots = copies.all_plots(spec)
        self.assertEqual({k: [(e['copy'], e['slot'], e['shares'], e['faction'], e.get('apart')) for e in v] for k, v in plots.items()},
                         {1: [(STOCK + '_P1', 1, True, None, None)], 2: [(STOCK + '_P2', 2, True, None, -20000)],
                          3: [(STOCK + '_P3', 3, True, None, copies.hq_apart(3))]})
        self.assertNotIn('left_out', spec)
        self.assertEqual([e['copy'] for e in spec['own_plots']], [STOCK + '_P1'])
        lines = players.story_config(spec)[0]
        self.assertEqual(lines, [f"X4LAN_CONFIG.native_gate_story = {{[1]={{false,'{STOCK}_P1.Start'}},[2]={{false,'{STOCK}_P2.Start'}},"
                                 f"[3]={{false,'{STOCK}_P3.Start'}}}}",
                                 f"X4LAN_CONFIG.native_gate_plot_first = {{'{STOCK}_P1'}}"])   # his own by name; X4's stays nobody's

    def test_the_stock_script_is_put_to_sleep_once_before_a_copy_begins(self):
        plots = copies.all_plots(self.session({2: 'base_start'}))
        md = ET.fromstring(session_start.story_md({}, plots).split('-->', 1)[1])
        begins = {}
        for e in md.find('cues/cue/actions'):
            if e.tag in ('do_if', 'do_elseif') and e.get('value', '').startswith('$slot =='):
                begins[e.get('value')] = [s.get('cue') for s in e.iter('signal_cue_instantly')]
                asks = [d.get('value') for d in e.findall('do_if')]
                self.assertIn(f'@md.{STOCK}.X4LAN_Sleep.state == cuestate.waiting', asks)
        self.assertEqual(begins, {f'$slot == {k}': [f'md.{STOCK}.X4LAN_Sleep', f'md.{STOCK}_P{k - 100}.Start'] for k in (101, 102)})
        # without a copy of player 1's (a start that comes with the station) nobody stops X4's script; it is told that there are others
        del plots[1]
        md = session_start.story_md({}, plots)
        self.assertNotIn('X4LAN_Sleep', md)
        told = [e for e in ET.fromstring(md.split('-->', 1)[1]).iter('do_if') if e.get('value') == f'not md.{STOCK}.Start.$X4LAN_Copies?']
        self.assertEqual([(e[0].tag, e[0].attrib) for e in told], [('set_value', {'name': f'md.{STOCK}.Start.$X4LAN_Copies', 'exact': 'false'})])

    def test_the_copy_hands_its_station_over_at_the_end_of_the_raid(self):
        plots = copies.all_plots(self.session({2: 'base_start'}))
        for k in (1, 2):
            with self.subTest(slot=k):
                [e] = plots[k]
                copies.check_entry(e)
                tree = base.copy_tree(e, self.root)
                text = ET.tostring(tree, encoding='unicode')
                start = tree.find("cues/cue[@name='Start']")
                tops = {c.get('name'): c for c in start.findall('cues/cue')}
                raid = [s.get('cue') for s in tops['Phase_Escape'].iter('signal_cue_instantly')]
                self.assertEqual(raid, ['X4LAN_Arrive', 'X4LAN_Arrive'])
                arrive = tops['X4LAN_Arrive']
                calls = [s.get('cue') for s in arrive.iter('signal_cue_instantly')]
                self.assertEqual(calls, ([] if k == 1 else [f'md.{STOCK}.X4LAN_StoryTake']) + [f'md.{STOCK}.X4LAN_Arrival', 'Boron_Arrives'])
                self.assertEqual(arrive.find('.//do_else/signal_cue_instantly').get('cue'), 'Boron_Arrives')
                self.assertIn('Phase_Boron_Player_Enters_Heretics_End.state != cuestate.complete', arrive.find(".//set_value[@name='$X4LAN_Goes']").get('exact'))
                self.assertIn(f'$slot = {k},', text)
                self.assertEqual('$X4LAN_HolderSlot" exact' in text, k == 2)
                # it leaves when the stock script is this player's, and wakes when the Terran way is another's
                self.assertEqual(tops['X4LAN_Leave'].find('conditions/check_value').get('value'), f'@md.{STOCK}.Start.$X4LAN_Holder == {k}')
                self.assertEqual(tops['X4LAN_Leave'].find('.//cancel_cue').get('cue'), 'Start')
                self.assertTrue(tops['X4LAN_Wake'].findall('conditions/check_value')[1].get('value').endswith(f'!= {k}'))
                self.assertEqual(['$Leaks' in ET.tostring(tops['X4LAN_Leave'], encoding='unicode'), tops['X4LAN_Leave'][1][-1].tag], [True, 'cancel_cue'])
                # the company's listeners stay with the stock script; a research of another station is no news here
                self.assertFalse({'Datavaults', 'Patch_UnlockResearch'} & set(tops))
                for name in copies.SHARED_RESEARCH:
                    self.assertEqual(tops[name].find('conditions')[-1].get('value'), 'UnlockResearch.state == cuestate.complete')
                for name in TOLD:   # and one of its own station's rooms only
                    self.assertEqual(tops[name].find('conditions')[-1].get('value'), f'@md.{STOCK}_P{k}.Start.$HQ.exists and @event.param.container == md.{STOCK}_P{k}.Start.$HQ')
                self.assertIn("'x4lan_usual' == 'tst_scientist'", text)
                self.assertNotIn('player.module', text)

    def test_each_copy_keeps_its_own_station_on_its_player(self):
        plots = copies.all_plots(self.session({2: 'base_start', 3: 'base_start'}))
        diff = ET.parse(ROOT / 'tools/dev/native_gate_hq_usual_way.xml')
        said = {c.get('name'): c for c in diff.iter('cue')}['X4LAN_OwnStation']
        for k in (1, 2, 3):
            with self.subTest(slot=k):
                start = base.copy_tree(plots[k][0], self.root).find("cues/cue[@name='Start']")
                tops = {c.get('name'): c for c in start.findall('cues/cue')}
                own, join = tops['X4LAN_OwnStation'], tops['X4LAN_OwnStationJoin']
                # the same question, answer and row as the step in X4's own script, and only as this copy's player
                self.assertEqual([c.get('value') for c in own.find('conditions')],
                                 [f'player.entity.exists and @global.$X4LAN_Players.{{{k}}} == player.entity',
                                  [c.get('value') for c in said.find('conditions')][1]])
                self.assertEqual([(e.get('name'), e.get('exact')) for e in own.iter('set_value')],
                                 [(e.get('name'), e.get('exact')) for e in said.iter('set_value')])
                self.assertIn('[X4LAN] HQ_OWN ', own.find('.//debug_text').get('text'))
                # behind a late guest's load the name is off on every PC in one step, never player 1's (his object is in the save)
                event, mine = join.find('conditions')
                self.assertEqual((event.tag, event.get('object'), event.get('param')), ('event_object_signalled', 'player.galaxy', "'x4lan_join_plot_watch'"))
                self.assertEqual(mine.get('value'), f'@event.param2.{{1}} and player.entity != event.param2.{{1}} and @event.param2.{{{k}}} == player.entity')
                self.assertEqual([e.get('name') for e in join.iter('remove_value')], ['player.entity.$X4LAN_HQ'])
                for one in (own, join):   # it asks again, and makes no instance: that would take a number all PCs share
                    self.assertIsNone(one.get('instantiate'))
                    self.assertEqual([(c.find('delay').get('exact'), c.find('actions/reset_cue').get('cue')) for c in one.findall('cues/cue')],
                                     [('1s', one.get('name'))])

    def test_only_such_a_copy_is_ever_player_1s(self):
        [e] = self.spec({2: 'base_start'})['own_plots']
        for bad in (dict(e, shares=None), dict(e, shares=1), dict(e, faction='x4lan_player2'), dict(e, slot=0),
                    {k: v for k, v in e.items() if k != 'shares'}):
            with self.subTest(bad={k: bad.get(k) for k in ('slot', 'shares', 'faction')}), self.assertRaises(copies.PlotError):
                copies.check_entry(bad)
        with self.assertRaises(copies.PlotError):
            copies.entry('hq', 1, self.root)
        with self.assertRaisesRegex(copies.PlotError, 'a company of its own'):
            copies.entry('hq', 2, self.root, 'x4lan_player2', copies.SHARED_MODULE, None, copies.hq_sets({}), copies.HQ_OWN, shares=True)
        with self.assertRaisesRegex(copies.PlotError, 'not copies of player 1'):
            copies.all_plots({'own_plots': [dict(e, slot=2, copy=STOCK + '_P2', target='md/x4lan_plot_hq_p2.xml')]})
        again = copy.deepcopy(e)
        self.assertEqual(copies.watched(again, self.root), e)
        # another shape of X4's script (a game update): no copies and a word to the players, never half a way
        (self.root / 'base/md/x4ep1_mentor_subscription.xml').write_text(PLOT.replace('cue="Boron_Arrives"', 'cue="Arrives"'), encoding='utf-8')
        spec = self.spec({2: 'base_start'})
        self.assertNotIn('own_plots', spec)
        self.assertEqual([x['slot'] for x in spec['left_out'] if x['what'] == 'hq'], [2])

    def test_where_it_is_not_for(self):
        # a start that comes with the station: X4's script has it, player 1 needs no copy; the friend still has a way of their own
        spec = self.spec({2: 'base_start'}, first='hq_start')
        self.assertNotIn('own_plots', spec)
        self.assertEqual([e['copy'] for e in spec['slots']['2']['plots']], [STOCK + '_P2'])
        # a company each: as before, no such copy
        own = self.spec({2: 'base_start'}, mode='factions')
        self.assertNotIn('own_plots', own)
        self.assertFalse(any(e.get('shares') for e in own['slots']['2']['plots']))
        # left out by name
        self.assertFalse(any(v.get('plots') for v in self.spec({2: 'base_start'}, omit={2: 'world,hq'})['slots'].values()))

    def test_a_continued_game_begins_no_copy_again(self):
        session = self.session({2: 'base_start'})
        session['continue'] = {'format': milestones.CONTINUE_FORMAT, 'name': base.SAVE, 'slots': {'2': {}}}
        lines = players.story_config(session)[0]
        self.assertEqual(lines, [f"X4LAN_CONFIG.native_gate_plot_first = {{'{STOCK}_P1'}}"])
        self.assertEqual(milestones.owned_lines(session), [f"X4LAN_CONFIG.native_gate_plot_owned = {{{{'{STOCK}_P2',2}}}}"])
        self.assertEqual([e['copy'] for e in milestone.copy_entries(session)], [STOCK + '_P1', STOCK + '_P2'])
        # a friend who comes later begins their own then, and the stock script, awake or taken, is asked first
        session['continue']['late'] = [2]
        self.assertEqual(players.story_config(session)[0][0], f"X4LAN_CONFIG.native_gate_story = {{[2]={{false,'{STOCK}_P2.Start'}}}}")


    def before(self, starts, first='base_start', **block):
        """A session of one company saved by a release without these copies."""
        out = self.session(starts, first=first)
        out.pop('own_plots', None)
        for slot in out['slots'].values():
            slot['plots'] = []
        out['continue'] = dict({'format': milestones.CONTINUE_FORMAT, 'name': base.SAVE, 'slots': {str(k): {} for k in starts}}, **block)
        return out

    def test_a_game_saved_before_gives_every_player_theirs_once(self):
        lines = []
        session = self.before({2: 'base_start', 3: 'base_start'})
        added = milestone.hq_plots(session, self.catalog, lines.append, environ={})
        self.assertEqual(added, {k: [f'{STOCK}_P{k}'] for k in (1, 2, 3)})
        self.assertEqual([e['copy'] for e in session['own_plots']], [STOCK + '_P1'])
        self.assertEqual(session['continue']['new_plots'], [[k, f'{STOCK}_P{k}'] for k in (1, 2, 3)])
        self.assertEqual((len(lines), 'stays with the player who plays it' in lines[0]), (1, True))
        milestones.check_continue(session['continue'])
        config = players.story_config(session)[0]
        self.assertEqual(config, ["X4LAN_CONFIG.native_gate_story = {" + ','.join(f"[{k}]={{false,'{STOCK}_P{k}.Start'}}" for k in (1, 2, 3)) + '}',
                                  f"X4LAN_CONFIG.native_gate_plot_first = {{'{STOCK}_P1'}}"])
        self.assertEqual(milestones.owned_lines(session), [])   # claimed at their begin
        # the same entries as a new game's, and the next Continue adds nothing and begins nothing
        new = self.session({2: 'base_start', 3: 'base_start'})
        self.assertEqual(copies.all_plots(session), copies.all_plots(new))
        again = dict(session, **{'continue': {'format': milestones.CONTINUE_FORMAT, 'name': base.SAVE, 'slots': {'2': {}, '3': {}}}})
        self.assertEqual(milestone.hq_plots(again, self.catalog, lines.append, environ={}), {})
        self.assertNotIn('new_plots', again['continue'])

    def test_a_game_saved_before_with_a_new_friend_a_station_from_the_start_and_the_switch(self):
        # who comes new has their own already (build_spec) and begins it with their other stories
        session = self.before({2: 'base_start', 3: 'base_start'}, late=[3], slots={'2': {}})
        session['slots']['3']['plots'] = self.session({2: 'base_start', 3: 'base_start'})['slots']['3']['plots']
        self.assertEqual(sorted(milestone.hq_plots(session, self.catalog, lambda _: None, environ={})), [1, 2])
        self.assertEqual(session['continue']['new_plots'], [[k, f'{STOCK}_P{k}'] for k in (1, 2)])
        # the base start came with a headquarters: player 1 has theirs
        session = self.before({2: 'base_start'}, first='hq_start')
        self.assertEqual(sorted(milestone.hq_plots(session, self.catalog, lambda _: None, environ={})), [2])
        self.assertNotIn('own_plots', session)
        # switched off: as saved
        session = self.before({2: 'base_start'})
        self.assertEqual(milestone.hq_plots(session, self.catalog, lambda _: None, environ={'X4LS_HQ_PLOTS': '0'}), {})
        self.assertNotIn('own_plots', session)


class StockSide(unittest.TestCase):
    """native_gate_hq_usual_way.xml and native_gate_hq_story_players.xml: the stock scripts' side."""
    def test_the_stock_script_sleeps_takes_the_station_and_tells_the_copy(self):
        diff = ET.parse(ROOT / 'tools/dev/native_gate_hq_usual_way.xml').getroot()
        cues = {c.get('name'): c for c in diff.iter('cue')}
        sleep = cues['X4LAN_Sleep']
        self.assertEqual(sleep.find('.//cancel_cue').get('cue'), 'Phase_SignalLeak')
        asks = ' '.join(sleep.find("actions/set_value[@name='$X4LAN_Copies']").get('exact').split())
        self.assertEqual(asks.split(' and ', 3)[:3], ['not @$HQ.exists', 'not @$BoronMet', 'not $X4LAN_HolderSlot?'])
        for half in ('$CurrentPhase == Phase_SignalLeak', 'Phase_SignalLeak_Unlocked.state != cuestate.complete',
                     'not @$MissionCue.hasmission', 'not @$MissionCue.hasoffer'):   # a way somebody plays already goes on
            self.assertIn(half, asks)
        arrival = cues['X4LAN_Arrival']
        self.assertEqual([(s.get('cue'), s.get('param')) for s in arrival.find('actions').iter('signal_cue_instantly')],
                         [('Manage_PlayerOffice_Room', None), ('Boron_Arrives', '$X4LAN_Arrived.$wait')])
        given = set(re.findall(r'\$X4LAN_Arrived\.(\$[a-z]+)', ET.tostring(arrival, encoding='unicode')))
        source = (ROOT / 'tools/dev/native_gate_plot_copies.py').read_text(encoding='utf-8')
        table = re.search(r'X4LAN_Arrival" param="table\[(.*?)\]"', source)[1]
        self.assertEqual(given, set(re.findall(r'(\$[a-z]+) =', table)))   # what the copy hands over is what is taken
        self.assertEqual(cues['X4LAN_Arrival_Home'].find("actions/set_value").get('name'), '$X4LAN_Holder')
        told = cues['X4LAN_HolderTold'].find('conditions/check_value').get('value')
        self.assertTrue(told.startswith('$X4LAN_Copies? and '))   # a game without copies: never
        self.assertIn('Phase_Terranborn.state != cuestate.waiting or not $X4LAN_Copies', told)   # or the way was somebody's before them
        # the third way to a station, Boso Ta's in Heretic's End, stays with X4's script: neither other way may put a second one there
        met = 'Phase_Boron_Player_Enters_Heretics_End.state'
        self.assertIn(f'X4LAN_Arrival.state == cuestate.waiting and {met} == cuestate.complete', ' '.join(told.split()))
        story = (ROOT / 'tools/dev/native_gate_hq_story_players.xml').read_text(encoding='utf-8')
        self.assertIn(f'@md.{STOCK}.{met} != cuestate.complete', story)
        [office] = [a for a in diff.findall('add') if a.get('type') == '@chance']
        self.assertTrue(office.get('sel').endswith("cue[@name='Manage_PlayerOffice_Room']/actions/create_dynamic_interior"))
        self.assertEqual(office.text, 'if @$OfficeRoom.exists then 0 else 100')

    def test_the_terran_way_goes_to_the_sleeping_stock_script_first(self):
        diff = ET.parse(ROOT / 'tools/dev/native_gate_hq_story_players.xml').getroot()
        take = next(c for c in diff.iter('cue') if c.get('name') == 'X4LAN_StoryTake')
        self.assertEqual(take.find('actions/set_value').attrib['name'], '$X4LAN_Taker')
        last = diff.findall('replace')[-1]
        free = [e for e in last.iter('do_if') if '$X4LAN_Copies' in e.get('value')]
        self.assertEqual(len(free), 1)
        self.assertEqual((free[0].find('set_value').get('name'), free[0].find('set_value').get('exact')), ('$X4LAN_Next', 'null'))
        order = [e for e in last if e.tag == 'do_if']
        self.assertLess(order.index(free[0]), next(i for i, e in enumerate(order) if e.find("signal_cue_instantly") is not None))


if __name__ == '__main__':
    unittest.main()
