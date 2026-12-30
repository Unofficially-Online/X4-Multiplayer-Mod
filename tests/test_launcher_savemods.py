"""Mods added to a game that goes on from a save (src/lockstep/launcher/savemods.py; docs/MODS.md): the ticks for one save, the
rules behind a press, the order, the record and the session of the game that goes on, a restart to a save from before a mod
was added, and nothing changed without a tick. Synthetic folders only; no X4 runs."""
import json
import os
from pathlib import Path
import sys
import unittest
from unittest import mock

sys.path.insert(0, str(Path(__file__).resolve().parent))
import test_launcher_mods as fixtures  # noqa: E402
from lockstep.launcher import game, mods, netcli, nethost, netkit, netplay, savemods  # noqa: E402

SAVE, OTHER = 'a1' * 8, 'b2' * 8


class Base(fixtures.Fixture):
    def setUp(self):
        super().setUp()
        self.settings = {}
        for patch in (mock.patch.object(game, 'read_settings', lambda local=None: json.loads(json.dumps(self.settings))),
                      mock.patch.object(game, 'write_settings', self.keep),
                      mock.patch.object(mods, 'default_cache', lambda: mods.HashCache(None))):
            patch.start()
            self.addCleanup(patch.stop)
        os.environ.pop(savemods.SWITCH, None)
        ext = self.install / 'extensions'
        self.mod(ext, 'zeta', 'zeta', 'Zeta')
        self.mod(ext, 'api', 'ws_2042', 'The API')
        self.mod(ext, 'alpha', 'alpha', 'Alpha', '<dependency id="ws_2042" name="The API"/>')
        self.mod(ext, 'split', 'split', 'Needs Split', '<dependency id="ego_dlc_split" name="Split Vendetta"/>')
        self.mod(ext, 'boron', 'boron', 'Needs Boron', '<dependency id="ego_dlc_boron" name="Kingdom End"/>')
        self.local = mods.installed(self.install)

    def keep(self, data, local=None):
        self.settings = json.loads(json.dumps(data))

    def mod(self, ext, folder, ext_id, name, needs=''):
        fixtures.extension_folder(ext / folder, ext_id, name)
        path = ext / folder / 'content.xml'
        path.write_text(path.read_text().replace('</content>', f'\n{needs}</content>'))

    def entries(self, *names):
        return [mods.with_hash(self.local[name], mods.HashCache(None)) for name in names]

    def flow(self, saved=None):
        flow = fixtures.FlowModsTest.flow(self)
        flow.backend.installed_dlcs.return_value = {}
        flow.saved_game = lambda save_id: saved
        flow.refresh_host_starts = lambda: None
        flow.save_mods_asked, flow.save_mods_worker = SAVE, None
        flow.lines = []
        flow.log = flow.lines.append
        return flow

    def saved(self, *names):
        return {'id': SAVE, 'mods': mods.record(self.entries(*names)), 'save': None, 'mode': 'coop'}

    def folders(self, record=None):
        return [mod['folder'] for mod in (mods.active_record() if record is None else record)]


class TickTest(Base):
    def test_the_ticks_are_one_saves(self):
        self.settings = {'host_mods': ['sitemod']}
        savemods.tick(SAVE, ['zeta', 'api'])
        self.assertEqual((savemods.ticked(SAVE), savemods.ticked(OTHER), savemods.ticked('')), (['zeta', 'api'], [], []))
        savemods.tick(OTHER, ['api'])
        self.assertEqual((savemods.ticked(SAVE), savemods.ticked(OTHER)), ([], ['api']))
        savemods.tick(OTHER, [])
        self.assertEqual(self.settings, {'host_mods': ['sitemod']})   # the Host form's own choice is another thing
        for wrong in ('x', {'save': SAVE}, {'save': SAVE, 'mods': 'api'}):
            self.settings = {savemods.SETTING: wrong}
            self.assertEqual(savemods.ticked(SAVE), [])

    def test_the_switch_turns_it_all_off(self):
        savemods.tick(SAVE, ['api'])
        saved = self.saved('zeta')
        request = netplay.parse_request(f'CONTINUE|0|{SAVE}|Game|mods=1')
        with mock.patch.dict(os.environ, {savemods.SWITCH: '0'}):
            self.assertIs(savemods.for_continue(saved, request, {'mods': mods.record(self.entries('zeta', 'api'))}), saved)
            flow = self.flow(saved)
            flow._say_save_mods(SAVE)
            self.assertEqual(flow.state.view()[3]['save_mods'], {'save': SAVE})

    def test_a_press_follows_the_host_forms_rules_and_the_saves_own_stay(self):
        own, dlcs = self.entries('zeta'), game.installed_dlcs(self.install)
        self.assertEqual(savemods.choice(own, [], 'alpha', True, self.local, dlcs), (['alpha', 'api'], ['Also on, Alpha needs it: The API']))
        self.assertEqual(savemods.choice(own, ['alpha', 'api'], 'api', False, self.local, dlcs)[0], [])        # what needs it goes with it
        self.assertEqual(savemods.choice(self.entries('api'), [], 'alpha', True, self.local, dlcs), (['alpha'], []))   # the save has it
        self.assertEqual(savemods.choice(own, ['api'], 'zeta', False, self.local, dlcs), (['api'], []))         # its own: no press counts
        self.assertEqual(savemods.choice(own, ['api'], 'nowhere', True, self.local, dlcs), (['api'], []))
        names, lines = savemods.choice(own, [], 'split', True, self.local, dlcs)
        self.assertEqual((names, lines), ([], ['Needs Split stays off. It needs Split Vendetta, which this PC does not have']))
        self.assertEqual(savemods.choice(self.entries('alpha'), [], 'zeta', True, self.local, dlcs)[0], ['zeta'])   # an own mod's own lack is not Zeta's


class PageTest(Base):
    def press(self, flow, folder='', on=False):
        flow._say_save_mods(SAVE, folder, on)
        return flow.state.view()[3]['save_mods']

    def test_what_the_continue_form_is_told(self):
        flow = self.flow(self.saved('zeta'))
        self.assertEqual(self.press(flow), {'save': SAVE, 'own': ['zeta'], 'added': [], 'new_line': '', 'note': [],
                                            'own_line': 'Mods of this save, they stay on: Zeta'})
        shown = self.press(flow, 'alpha', True)
        self.assertEqual((shown['added'], shown['note']), (['alpha', 'api'], ['Also on, Alpha needs it: The API']))
        self.assertEqual(shown['new_line'], 'New in this game: Alpha, The API. Every player needs them, and so does every save '
                                            'made from now on. The old save stays as it is.')
        self.assertEqual(savemods.ticked(SAVE), ['alpha', 'api'])
        self.assertEqual(self.press(flow)['added'], ['alpha', 'api'])   # shown again: kept
        self.press(flow, 'alpha', False)
        self.assertEqual(self.press(flow, 'api', True)['new_line'], 'New in this game: The API. Every player needs it, '
                         'and so does every save made from now on. The old save stays as it is.')
        self.assertEqual(self.press(flow, 'api', False)['new_line'], '')
        self.assertEqual(self.settings, {})

    def test_a_pack_the_save_was_made_without_counts_as_missing(self):
        saved = self.saved()
        flow = self.flow(saved)
        self.assertEqual(self.press(flow, 'boron', True)['added'], ['boron'])
        self.press(flow, 'boron', False)
        flow.save_and_installed_dlcs = lambda saved: ({}, {'ego_dlc_boron': '900'})
        shown = self.press(flow, 'boron', True)
        self.assertEqual(shown['added'], [])
        self.assertIn('Needs Boron stays off. It needs Kingdom End', shown['note'][0])

    def test_a_save_whose_own_mods_are_not_here_offers_nothing(self):
        gone = [dict(self.saved('zeta')['mods'][0], folder='gone')]
        flow = self.flow(dict(self.saved(), mods=gone))
        self.assertEqual(self.press(flow), {'save': SAVE})
        self.assertEqual(self.press(self.flow(None)), {'save': SAVE})

    def test_an_answer_for_a_save_no_longer_shown_is_not_said(self):
        flow = self.flow(self.saved())
        flow.save_mods_asked = OTHER
        flow._say_save_mods(SAVE)
        self.assertNotIn('save_mods', flow.state.view()[3])

    def test_the_requests(self):
        asked = netplay.parse_request(f'SAVEMODS|{SAVE}')
        self.assertEqual((asked.kind, asked.save, netplay.request_text(asked)), ('SAVEMODS', SAVE, f'SAVEMODS|{SAVE}'))
        for value in ('on', 'off'):
            text = f'SAVEMOD|{SAVE}|ws_3306781107|{value}'
            press = netplay.parse_request(text)
            self.assertEqual((press.save, press.text, press.on, netplay.request_text(press)), (SAVE, 'ws_3306781107', value == 'on', text))
        for bad in ('SAVEMODS|', 'SAVEMODS|../x', f'SAVEMOD|{SAVE}|../x|on', f'SAVEMOD|{SAVE}|x|yes', 'SAVEMOD|x|api|on', f'SAVEMOD|{SAVE}'):
            self.assertIsNone(netplay.parse_request(bad), bad)
        text = f'CONTINUE|0|{SAVE}|Game|slot=2|players=3|mods=1'
        self.assertTrue(netplay.parse_request(text).mods)
        self.assertEqual(netplay.request_text(netplay.parse_request(text)), text)
        self.assertFalse(netplay.parse_request(f'CONTINUE|0|{SAVE}|Game').mods)
        self.assertEqual(netplay.request_text(netplay.parse_request(f'CONTINUE|0|{SAVE}|Game')), f'CONTINUE|0|{SAVE}|Game')
        longest = f'SAVEMOD|{SAVE}|{"m" * 80}|off'
        self.assertLessEqual(len(longest), 200)   # the page's longest request (native_gate_lobby.lua MAX_REQUEST_BYTES)
        self.assertIsNotNone(netplay.parse_request(longest))


    def test_the_lines_fit_the_page(self):
        many = {f'm{i}': dict(self.local['zeta'], folder=f'm{i}', name='N' * 80) for i in range(30)}
        shown = savemods.page(SAVE, list(many.values()), list(many), many)
        self.assertLessEqual(max(len(shown['own_line']), len(shown['new_line'])), 320)   # native_gate_lobby.lua KNOWN_BYTES
        self.assertTrue(shown['new_line'].endswith('stays as it is.'))


class ContinueTest(Base):
    def go_on(self, saved, text='', info=None, flow=None):
        flow = flow or self.flow(saved)
        request = netplay.parse_request(f'CONTINUE|0|{SAVE}|Game{text}')
        flow.activate_saved_mods(savemods.for_continue(saved, request, info))
        return flow

    def test_the_old_ones_first_in_their_order_and_the_new_ones_behind(self):
        saved = self.saved('zeta', 'sitemod')
        savemods.tick(SAVE, ['api', 'alpha'])
        flow = self.go_on(saved, '|mods=1')
        self.assertEqual(self.folders(), ['zeta', 'sitemod', 'api', 'alpha'])
        self.assertEqual(self.folders(savemods.recipe_mods({'mods': saved['mods']})), ['zeta', 'sitemod', 'api', 'alpha'])
        self.assertTrue(mods.borrowed())
        self.assertTrue([line for line in flow.lines if 'mods added to this save: 2: api' in line])
        self.assertEqual(self.folders(saved['mods']), ['zeta', 'sitemod'])   # the save's own record is not written to

    def test_without_a_tick_or_without_the_word_nothing_is_added(self):
        saved = self.saved('zeta')
        self.go_on(saved, '|mods=1')
        self.assertEqual(self.folders(), ['zeta'])
        savemods.tick(SAVE, ['api'])
        flow = self.go_on(saved)
        self.assertEqual(self.folders(), ['zeta'])
        self.assertIsNone(savemods.recipe_mods({'mods': saved['mods']}))
        self.assertFalse([line for line in flow.lines if 'added' in line])
        self.go_on(self.saved())
        self.assertEqual((self.folders(), savemods.recipe_mods({'mods': []})), ([], None))

    def test_a_save_without_mods_gets_its_first(self):
        savemods.tick(SAVE, ['api'])
        self.go_on(self.saved(), '|mods=1')
        self.assertEqual(self.folders(savemods.recipe_mods({'mods': []})), ['api'])
        self.assertEqual(self.folders(savemods.recipe_mods({})), ['api'])

    def test_a_continue_counts_every_press_before_it(self):
        saved = self.saved('zeta')
        flow, go = self.flow(saved), netplay.threading.Event()
        here = flow.saved_mods_here
        flow.saved_mods_here = lambda saved: (go.wait(10), here(saved))[1]   # the first look at the mods takes its time
        flow.dispatch = lambda request: netplay.Flow.dispatch(flow, request)
        flow.job = None
        for text in (f'SAVEMODS|{SAVE}', f'SAVEMOD|{SAVE}|sitemod|on', f'SAVEMOD|{SAVE}|alpha|on', f'SAVEMOD|{SAVE}|sitemod|off'):
            flow.dispatch(netplay.parse_request(text))
        self.assertEqual(savemods.ticked(SAVE), [])
        with mock.patch.object(netplay, 'SAVE_MODS_WAIT_S', 0.01), self.assertRaises(netplay.JobFailed) as failed:
            flow.with_added_mods(saved, netplay.parse_request(f'CONTINUE|0|{SAVE}|Game|mods=1'))
        self.assertIn('still being read', failed.exception.lines[0])
        netplay.threading.Timer(0.05, go.set).start()
        out = flow.with_added_mods(saved, netplay.parse_request(f'CONTINUE|0|{SAVE}|Game|mods=1'))
        self.assertEqual(out['add_mods'], ['alpha', 'api'])
        self.assertIs(flow.with_added_mods(saved, netplay.parse_request(f'CONTINUE|0|{SAVE}|Game')), saved)
        savemods.tick(SAVE, [])                                         # the word without a tick: never a game without the mod in silence
        with self.assertRaises(netplay.JobFailed):
            flow.with_added_mods(saved, netplay.parse_request(f'CONTINUE|0|{SAVE}|Game|mods=1'))

    def test_a_ticked_mod_that_went_is_named(self):
        savemods.tick(SAVE, ['gone'])
        with self.assertRaises(netplay.JobFailed) as failed:
            self.go_on(self.saved('zeta'), '|mods=1')
        self.assertIn('The mod gone, ticked for this save', ' '.join(failed.exception.lines))

    def test_a_restart_to_a_save_from_before_goes_on_with_the_running_games_mods(self):
        ran = {'mods': mods.record(self.entries('zeta', 'api', 'alpha'))}
        flow = self.go_on(self.saved('zeta'), '', ran)
        self.assertEqual(self.folders(), ['zeta', 'api', 'alpha'])
        self.assertTrue([line for line in flow.lines if 'mods added to this save: 2: api' in line])
        new = self.saved('zeta', 'api', 'alpha')                       # a Resync: its save names them all already
        request = netplay.parse_request(f'CONTINUE|0|{SAVE}|Game')
        self.assertIs(savemods.for_continue(new, request, ran), new)
        self.assertIs(savemods.for_continue(new, request, {'mods': []}), new)
        more = self.saved('zeta', 'api', 'alpha', 'sitemod')           # a save with more than the game ran: its own
        self.assertIs(savemods.for_continue(more, request, ran), more)
        with self.assertRaises(netplay.JobFailed) as failed:           # gone from this PC meanwhile: named
            self.go_on(self.saved('zeta'), '', {'mods': [dict(ran['mods'][1], folder='gone', name='Gone Mod', workshop='')]})
        self.assertIn('Gone Mod', ' '.join(failed.exception.lines))

    def test_a_workshop_mod_is_one_mod_whatever_its_folder(self):
        own, = mods.record(self.entries('ws_3306781107'))
        self.assertEqual(savemods.still_on({'mods': [dict(own, folder='after_the_fall')]}, {'mods': [own]}), [])
        self.assertEqual(len(savemods.beside([own], [dict(own, folder='after_the_fall')])), 1)

    def test_the_restart_round_is_told_what_the_game_runs(self):
        mods.activate(self.entries('zeta', 'api'))
        job = mock.Mock(join_way='', config=mock.Mock(port=1, rejoin=None), saved=None, request=None, net=None)
        job.flow.session_info = {}
        job.own_slot.return_value = 1
        start = mock.Mock(mode='lan', clients=2, relay=None, open_slots=(), stand_in=(), token='')
        with mock.patch.object(nethost.HostJob, 'never_played', return_value=[]), mock.patch.object(nethost.HostJob, 'sat_in', return_value=[]), \
                mock.patch.object(nethost.HostJob, 'away_at_start', return_value=[]):
            info = nethost.HostJob.rejoin_info(job, start, {})
        self.assertEqual(self.folders(info['mods']), ['zeta', 'api'])


class SessionTest(Base):
    def test_a_session_with_added_mods_is_kept_apart_and_without_them_named_as_before(self):
        save = fixtures.write(Path(self.tmp.name) / 'one-slot1.xml', '<savegame/>')
        fixtures.write(save.with_suffix('.json'), json.dumps({'recipe': {'mods': mods.record(self.entries('zeta'))}}))
        kit = mock.Mock(gate_dll=None)
        mods.activate([])
        plain = netkit.milestone_key(kit, save)
        self.assertTrue(plain.endswith(f'-nogate-{netkit.CONTINUE_COPIES}'), plain)
        mods.activate(self.entries('zeta'))
        self.assertEqual(netkit.milestone_key(kit, save), plain)
        mods.activate(self.entries('zeta', 'api'))
        one = netkit.milestone_key(kit, save)
        self.assertEqual(one, f'{plain}-m{mods.key()}')
        mods.activate(self.entries('zeta', 'alpha', 'api'))
        self.assertEqual(len({plain, one, netkit.milestone_key(kit, save)}), 3)
        mods.activate(self.entries('api'))                             # not the save's own first: another game's, not this one's
        self.assertEqual(netkit.milestone_key(kit, save), plain)

    def test_the_command_line(self):
        def text(*names):
            args = mock.Mock(continue_save=SAVE, milestone=None, base_start='', continue_slot=0, players=None, continue_new_start='',
                             continue_open='', public=False, continue_mods=list(names))
            args.name = 'Game'
            return netcli.host_request(args)
        self.assertEqual((text(), self.settings), (f'CONTINUE|0|{SAVE}|Game', {}))
        self.assertEqual(text('api', 'alpha'), f'CONTINUE|0|{SAVE}|Game|mods=1')
        self.assertEqual(savemods.ticked(SAVE), ['api', 'alpha'])
        with self.assertRaises(SystemExit):
            text('../x')


class UpdatedModTest(Base):
    """What happens today with a mod that was updated since the save (nothing here changes it)."""
    def test_a_newer_copy_is_refused_with_both_versions(self):
        saved = self.saved('zeta')
        path = self.install / 'extensions/zeta/content.xml'
        path.write_text(path.read_text().replace('version="100"', 'version="110"'))
        with self.assertRaises(netplay.JobFailed) as failed:
            self.flow(saved).activate_saved_mods(saved)
        said = ' | '.join(failed.exception.lines)
        self.assertIn('Zeta (version 100)', said)
        self.assertIn('this PC has version 110, a newer copy: the game goes on only with the version it was saved with', said)


if __name__ == '__main__':
    unittest.main()
