"""A start chosen when a running game is loaded again (a friend at a server, or at a host's common reload) brings its story, as in the
lobby before the first Start (the owner, 31 Dec: the Terran Cadet at the public server had ship, money and place and no mission).
The save holds the copies the place began at the first Start, so what a place begins anew has names and codes of its own. Synthetic
starts and scripts of our own text; no X4 and no game file. That X4 offers the first mission is a game's to show."""
import copy
import gzip
from pathlib import Path
import sys
import tempfile
import unittest
from unittest import mock
import xml.etree.ElementTree as ET

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / 'tests'))
import test_terran_way as way  # noqa: E402

copies, milestone, milestones, players, saves, session_start = way.copies, way.milestone, way.milestones, way.players, way.saves, way.session_start
T1, STOCK = way.T1, 'X4Ep1_Mentor_Subscriptions'
FIRST = ['GS_Terran1_T1_P2', 'Story_Yaki_T1_P2', STOCK + '_T1_P2', 'Story_HQ_Discovery_T1_P2']


class StartAtAJoin(unittest.TestCase):
    def setUp(self):
        self.dir = tempfile.TemporaryDirectory()
        self.addCleanup(self.dir.cleanup)
        self.catalog = way.way_data(Path(self.dir.name) / 'one', way.SHARED_WAY, way.SHARED_HQ)
        self.lines = []

    def game(self, mode='coop', starts=None):
        """The session of a running game that is loaded again: every place began at the first Start."""
        starts = starts or {2: 'war_start', 3: 'war_start'}
        spec = session_start.build_spec(self.catalog, 'war_start', 1 + len(starts), mode, starts, {k: 'world' for k in starts},
                                        story_if=tuple(starts))
        return self.saved(dict(spec, hulls={str(k): f'{k:016x}' for k in starts}, base_story=[]))

    def saved(self, session):
        out = copy.deepcopy(session)
        out['continue'] = {'format': milestones.CONTINUE_FORMAT, 'name': 'desync-t1234', 'slots': {k: {} for k in out['slots']}}
        for slot in out['slots'].values():
            slot.pop('late', None)
        return out

    def join(self, session, starts, headquarters=None):
        milestone.apply_continue_starts(session, {}, starts, self.catalog, headquarters=headquarters, log=self.lines.append)
        self.assertEqual(milestone.hq_plots(session, self.catalog, self.lines.append, environ={}), {})
        self.assertEqual(milestone.give_missing_copies(session, self.catalog, headquarters, self.lines.append), {})
        milestones.check_continue(session['continue'])
        copies.all_plots(session)
        for slot in session['slots'].values():
            copies.generate(slot.get('plots') or [], self.catalog.scripts)
        session.pop('terran_way', None)
        session.pop('terran_way_before', None)
        session.update(session_start.way_fields(session['slots'], session['mode'], 'war_start', self.catalog, own_plots=session.get('own_plots') or ()))
        return session

    def names(self, session, k):
        return [e['copy'] for e in session['slots'][str(k)]['plots']]

    def begins(self, session):
        """{what the script remembers: the copy begun} of the generated story script, for each code the gate signals."""
        text = session_start.story_md({}, copies.all_plots(session), None, session_start.terran_way(session))
        actions = ET.fromstring(text.split('-->', 1)[1]).find("cues/cue[@name='Begin']/actions")
        marks = {e.get('value').rpartition(' ')[2]: e.find("set_value[@name='$begun']").get('exact') for e in actions
                 if e.find("set_value[@name='$begun']") is not None}
        out = {}
        for e in actions:
            put = e.find('append_to_list')
            if put is not None:
                code = e.get('value').rpartition(' ')[2]
                kept = marks.get(code, code) if put.get('exact') == '$begun' else code
                out[int(kept)] = [s.get('cue') for s in e.findall('signal_cue_instantly')][-1]
        asked = [e.get('value') for e in actions if 'indexof' in (e.get('value') or '')]
        self.assertEqual(asked, ['md.$X4LAN_StoryBegun.indexof.{%s}' % ('$begun' if marks else '$slot')])
        return out

    def test_a_friend_who_comes_to_a_running_game_gets_the_story_of_the_start_they_chose(self):
        before = self.game()
        self.assertEqual(self.names(before, 2), [STOCK + '_P2'])   # begun at the first Start, though nobody sat there
        session = self.join(copy.deepcopy(before), {2: T1})
        self.assertEqual(self.names(session, 2), FIRST)
        self.assertEqual(session['slots']['2']['story'], None)
        self.assertEqual(session['slots']['2']['kit']['omitted'], ['blueprints', 'known', 'reputation', 'research'])
        self.assertEqual(session['slots']['3']['plots'], before['slots']['3']['plots'])
        self.assertEqual(session['continue']['late'], [2])
        self.assertNotIn('new_plots', session['continue'])
        lines = players.story_config(session)[0]
        self.assertEqual(lines[0], 'X4LAN_CONFIG.native_gate_story = {[2]={false,' + ','.join(f"'{name}.Start'" for name in FIRST) + '}}')
        # the save remembers code 102 from the first Start: the story there is another one
        kept = self.begins(session)
        self.assertEqual({kept[10000 + 100 * i + 2] for i in (1, 2, 3, 4)}, {f'md.{name}.Start' for name in FIRST})
        self.assertNotIn(102, kept)
        self.assertEqual(kept[103], f'md.{STOCK}_P3.Start')
        self.assertEqual(session['terran_way']['slots'], [2])
        self.assertIn(', own story GS_Terran1_T1_P2, ', self.lines[-1])

    def test_it_is_begun_once_and_goes_on_behind_every_later_load(self):
        session = self.saved(self.join(self.game(), {2: T1}))
        self.assertEqual(milestone.hq_plots(session, self.catalog, self.lines.append, environ={}), {})
        self.assertEqual(milestone.places_without_copies(session), [])
        self.assertNotIn('native_gate_story', ' '.join(players.story_config(session)[0]))
        owned = milestones.owned_lines(session)[0]
        for name in FIRST:
            self.assertIn("{'%s',2}" % name, owned)

    def test_the_next_person_in_that_place_gets_a_story_of_their_own(self):
        session = self.saved(self.join(self.game(), {2: T1}))
        session = self.join(session, {2: T1})
        self.assertEqual(self.names(session, 2), [name.replace('_T1_', '_T2_') for name in FIRST])
        self.assertIn(20102, self.begins(session))
        self.assertEqual(milestones.owned_lines(session)[0], "X4LAN_CONFIG.native_gate_plot_owned = {{'%s_P3',3}}" % STOCK)
        session = self.join(self.saved(session), {2: 'war_start'})   # a start without a story: the usual way alone
        self.assertEqual(self.names(session, 2), [STOCK + '_T3_P2'])

    def test_a_company_of_its_own_gets_the_whole_way_and_keeps_a_headquarters_it_has(self):
        session = self.join(self.game('factions'), {2: T1}, headquarters=lambda k: False)
        self.assertEqual(self.names(session, 2), FIRST)
        self.assertEqual({e['faction'] for e in session['slots']['2']['plots']}, {'x4lan_player2'})
        self.assertEqual(session['slots']['2']['kit']['omitted'], [])   # relations, research and blueprints come with it
        session = self.join(self.saved(session), {2: T1}, headquarters=lambda k: k == 2)
        self.assertEqual(self.names(session, 2), ['GS_Terran1_T2_P2', 'Story_Yaki_T2_P2', STOCK + '_T1_P2'])
        kept = session['slots']['2']['plots'][-1]   # its sisters are gone: it names X4's own scripts, as a start's without a story does
        self.assertNotIn('links', kept)
        self.assertNotRegex(copies.generate([kept], self.catalog.scripts)[kept['target']], r'(GS_Terran1|Story_Yaki|Story_HQ_Discovery)_T\d')
        self.assertIn("[2]={false,'GS_Terran1_T2_P2.Start','Story_Yaki_T2_P2.Start',false}", players.story_config(session)[0][0])
        self.assertIn("{'%s_T1_P2',2}" % STOCK, milestones.owned_lines(session)[0])   # it goes on, and is that player's
        # Nobody sat in that place before the next load: a new player's place still, whose company's headquarters goes on (second reading, 31 Dec)
        session = self.saved(session)
        session['continue'].update(late=[2])
        session['continue']['slots'].pop('2')
        milestones.check_continue(session['continue'])
        self.assertEqual(milestones.owned_lines(session)[0].count(',2}'), 1)
        self.assertIn("{'%s_T1_P2',2}" % STOCK, milestones.owned_lines(session)[0])
        self.assertIn("[2]={false,'GS_Terran1_T2_P2.Start','Story_Yaki_T2_P2.Start',false}", players.story_config(session)[0][0])

    def test_a_headquarters_story_that_cannot_go_on_keeps_nobody_out(self):
        session = self.join(self.game('factions'), {2: T1}, headquarters=lambda k: False)
        with mock.patch.object(copies, 'alone_entry', side_effect=copies.PlotError('no such file')):
            session = self.join(self.saved(session), {2: T1}, headquarters=lambda k: k == 2)
        self.assertEqual(self.names(session, 2), ['GS_Terran1_T2_P2', 'Story_Yaki_T2_P2'])
        self.assertTrue(any('does not go on' in line for line in self.lines))

    def test_who_joined_without_a_story_gets_it_also_with_a_start_that_brings_a_headquarters(self):
        states = self.catalog.story_states   # the order of a load: hq_plots first (second reading, 31 Dec)
        self.catalog.story_states = lambda start: {'story_hq_boso': 1} if start == T1 else states(start)
        session = self.game('factions')
        session['slots']['2'].update(gamestart=T1, plots=[])
        self.assertEqual(milestone.hq_plots(session, self.catalog, self.lines.append, environ={}), {})
        given = milestone.give_missing_copies(session, self.catalog, lambda k: False, self.lines.append)
        self.assertEqual(sorted(given), [2])
        self.assertIn('GS_Terran1_T1_P2', given[2])
        self.assertIn(STOCK + '_T1_P2', given[2])
        self.assertTrue(all('_T1_P2' in name for name in given[2]))

    def test_who_joined_without_a_story_gets_it_at_the_next_load(self):
        session = self.game()
        session['slots']['2'].update(gamestart=T1, plots=[])   # as the launchers before wrote the place
        self.assertEqual(milestone.places_without_copies(session), [2])
        given = milestone.give_missing_copies(session, self.catalog, None, self.lines.append)
        self.assertEqual(given, {2: FIRST})
        self.assertEqual(session['continue']['new_plots'], sorted([2, name] for name in FIRST))
        milestones.check_continue(session['continue'])
        self.assertIn(','.join(f"'{name}.Start'" for name in FIRST), players.story_config(session)[0][0])
        self.assertEqual(milestone.give_missing_copies(self.saved(session), self.catalog, None, self.lines.append), {})
        cards = dict(self.game(), cards={'2': {}})
        cards['slots']['2'].update(gamestart=T1, plots=[])
        self.assertEqual(milestone.places_without_copies(cards), [])   # a player's own custom start has no story

    def test_an_older_launcher_finds_no_copies_it_cannot_make(self):
        session = self.join(self.game(), {2: T1})
        saved = saves.for_older(session)
        self.assertEqual((saved['slots']['2']['plots'], [e['copy'] for e in saved['slots']['2']['plots_now']]), ([], FIRST))
        self.assertNotIn('terran_way', saved)
        self.assertEqual(saves.from_older(saved, 1), session)
        self.assertEqual(saves.for_older(saves.from_older(saved, 1)), saved)

    def test_game_data_that_cannot_make_the_story_keeps_nobody_out(self):
        story = Path(self.catalog.scripts) / 'ego_dlc_terran/md/story_yaki.xml'
        session = self.game()
        story.write_text(story.read_text(encoding='utf-8').replace('<cue name="Start"', '<cue name="Begin"', 1), encoding='utf-8')
        milestone.apply_continue_starts(session, {}, {2: T1}, self.catalog, log=self.lines.append)
        self.assertEqual([e['id'] for e in session['slots']['2']['plots']], ['hq'])
        self.assertTrue(any(line.startswith("slot 2: begins without their start's story: ") for line in self.lines))

    def test_a_turn_is_checked_and_belongs_to_the_names(self):
        [e] = self.game()['slots']['2']['plots']
        self.assertNotIn('turn', e)
        turned = copies.shared_hq_entry(2, self.catalog.scripts, False, 4)
        self.assertEqual((turned['copy'], turned['turn']), (STOCK + '_T4_P2', 4))
        text = copies.generate([turned], self.catalog.scripts)[turned['target']]
        self.assertNotRegex(text, r'\$[A-Za-z]+_P2\b')   # its characters are its own too
        for bad in (dict(turned, turn=5), dict(turned, turn=0), dict(turned, turn=True), dict(turned, turn='4'),
                    dict(e, turn=1), {k: v for k, v in turned.items() if k != 'turn'}):
            with self.subTest(turn=bad.get('turn')), self.assertRaises(copies.PlotError):
                copies.check_entry(bad)

    def test_a_companys_headquarters_is_read_from_the_save(self):
        path = Path(self.dir.name) / 's.xml.gz'
        line = '<component class="station" macro="{}" connection="space" code="AAA-111" owner="{}" id="[0x1]"{}>\n</component>\n'
        with gzip.open(path, 'wb') as f:
            f.write(('<savegame>\n' + line.format('station_pla_headquarters_base_01_macro', 'x4lan_player3', '')
                     + line.format('station_pla_headquarters_base_01_macro', 'x4lan_player4', ' state="wreck"')
                     + line.format('station_gen_factory_base_01_macro', 'x4lan_player2', '') + '</savegame>\n').encode())
        self.assertEqual(milestone.with_headquarters(path, {f'x4lan_player{k}' for k in range(2, 9)}), {'x4lan_player3'})


if __name__ == '__main__':
    unittest.main()
