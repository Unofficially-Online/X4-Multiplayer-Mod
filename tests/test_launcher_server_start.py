"""START SERVER of the server package (src/lockstep/launcher/serverstart.py): its questions, its look at the PC, the server it
starts and what its window says. Synthetic: no X4, no server process, no lobby server."""
import json
import os
import sys
import tempfile
import time
import unittest
from pathlib import Path
from types import SimpleNamespace
from unittest import mock

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / 'src'))
from lockstep.launcher import game, linuxplat, lobby, mods, serverkeep, serverstart, session, shop, steam  # noqa: E402

GOOD = {'memory_mb': 32600, 'commit_mb': 48000, 'processors': 8, 'free_gb': 200, 'file_system': 'NTFS'}


class ServerStart(unittest.TestCase):
    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.root = Path(folder.name)
        self.at, self.x4 = self.root / 'server', self.root / 'X4 Foundations'
        self.x4.mkdir()
        (self.x4 / 'X4.exe').write_bytes(b'MZ')
        self.said = []
        self.settings = {'game': str(self.x4), 'friends': 3, 'own': False, 'mods': [], 'name': 'My server', 'public': False, 'reports': True}

    def answers(self, *texts):
        left = list(texts)
        self.asked = []

        def ask(question):
            self.asked.append(question)
            return left.pop(0)
        return ask

    # ---- the questions ----
    def test_enter_each_time_takes_what_was_found(self):
        with mock.patch.object(game, 'locate', return_value=(self.x4, 'gog')):
            got = serverstart.questions({}, self.answers('', '', '', '', '', ''), self.said.append)
        self.assertEqual(got, self.settings)

    def test_wrong_answers_are_asked_again(self):
        none = mock.patch.object(game, 'locate', side_effect=game.NotFound('none'))
        with none, mock.patch('builtins.print'):
            got = serverstart.questions({}, self.answers('', str(self.root), f'"{self.x4 / "X4.exe"}"', '0', '8', 'x', '7', 'each', 'OWN',
                                                         'a|b', 'n' * 41, 'Friday', 'maybe', 'ALL', 'no'), self.said.append)
        self.assertEqual(got, {'game': str(self.x4), 'friends': 7, 'own': True, 'mods': [], 'name': 'Friday', 'public': True, 'reports': False})

    def test_a_missing_proton_is_said_and_no_folder_is_asked_for(self):
        why = linuxplat.Problem('no-proton', ['No Proton is installed in this Steam.'])
        with mock.patch.object(game, 'locate', side_effect=why), self.assertRaisesRegex(SystemExit, 'No Proton is installed'):
            serverstart.questions({}, self.answers(), self.said.append)
        self.assertEqual(self.asked, [])

    def test_no_x4_under_linux_is_said_without_the_players_installer(self):
        why = linuxplat.nothing_found(linuxplat.Problem('no-x4', ['X4 is not in this Steam.']))
        self.assertIn('./install.sh', str(why))
        with mock.patch.object(game, 'locate', side_effect=why):
            got = serverstart.questions({}, self.answers(str(self.x4), '', '', '', '', ''), self.said.append)
        self.assertEqual(got, self.settings)
        self.assertEqual(self.said[0], 'No X4 was found by itself: not in Steam, Heroic or Lutris.')

    def test_questions_broken_off_keep_and_start_nothing(self):
        for end in (EOFError, KeyboardInterrupt):
            ask = mock.Mock(side_effect=end)
            with mock.patch.object(serverstart, 'folder', return_value=self.at), \
                    mock.patch.object(game, 'locate', return_value=(self.x4, 'gog')), \
                    mock.patch.object(serverstart, 'start') as start, self.assertRaisesRegex(SystemExit, 'Nothing is kept'):
                serverstart.main(SimpleNamespace(stop=False, settings=False, new=False, fresh=False), ask, self.said.append)
            start.assert_not_called()
            self.assertFalse((self.at / serverstart.SETTINGS).exists())

    def test_settings_offers_the_old_answers(self):
        old = dict(self.settings, friends=5, own=True, name='Friday', public=True, reports=False)
        self.assertEqual(serverstart.questions(old, self.answers('', '', '', '', '', ''), self.said.append), old)

    def mod(self, folder, name):
        (self.x4 / 'extensions' / folder).mkdir(parents=True)
        (self.x4 / 'extensions' / folder / 'content.xml').write_text(f'<content id="{folder}" name="{name}" version="100"/>', encoding='utf-8')
        (self.x4 / 'extensions' / folder / 'ext_01.cat').write_bytes(b'')

    def test_mods_are_offered_by_number_and_kept(self):
        self.mod('b_ships', 'More ships'), self.mod('a_trade', 'Trade view')
        with mock.patch.object(game, 'locate', return_value=(self.x4, 'gog')), mock.patch.object(game, 'install_of', return_value=self.x4), \
                mock.patch('builtins.print'):
            got = serverstart.questions({}, self.answers('', '', '', '3', '2,1', '', '', ''), self.said.append)
            self.assertEqual(got['mods'], ['b_ships', 'a_trade'])
            self.assertEqual(serverstart.questions(got, self.answers(*[''] * 7), self.said.append), got)
            self.assertEqual(serverstart.questions(got, self.answers('', '', '', 'none', '', '', ''), self.said.append)['mods'], [])
        self.assertIn('  1  More ships', ' '.join(self.said))

    def test_the_answers_reach_the_server(self):
        self.assertNotIn('--mode', serverstart.command(self.settings, self.at))
        words = serverstart.command(dict(self.settings, own=True), self.at)
        self.assertEqual(words[words.index('--mode') + 1], 'factions')
        made = mock.Mock(return_value=SimpleNamespace(pid=os.getpid()))
        serverstart.start(dict(self.settings, mods=['a_trade']), self.at, popen=made)
        given = made.call_args.kwargs['env'][mods.SERVER_MODS_ENV]
        with mock.patch.dict(os.environ, {mods.SERVER_MODS_ENV: given}):
            self.assertEqual(mods.chosen(), ['a_trade'])
        serverstart.start(self.settings, self.at, popen=made)
        self.assertNotIn(mods.SERVER_MODS_ENV, made.call_args.kwargs['env'])

    # ---- the look at the PC ----
    def look(self, here=shop.GOG, status=(True, ''), **facts):
        with mock.patch.object(game, 'install_of', return_value=self.x4), mock.patch.object(shop, 'HERE', here), \
                mock.patch.object(game, 'verify_exe', return_value={}), mock.patch.object(steam, 'status', return_value=status):
            serverstart.look(self.settings, self.root, self.said.append, get=lambda *a: dict(GOOD, **facts))
        return ' '.join(self.said)

    def test_a_good_pc_hears_no_hint(self):
        self.assertNotIn('Please note', self.look())

    def test_what_is_short_is_said_and_it_starts(self):
        text = self.look(memory_mb=8000, processors=2, free_gb=3)
        self.assertEqual(text.count('Please note'), 3)
        self.assertIn('page file', ' '.join(serverstart.hints(dict(GOOD, commit_mb=16500))))

    def test_steam_has_to_be_signed_in_and_the_drive_has_to_take_links(self):
        with self.assertRaisesRegex(SystemExit, 'signed in. Steam is not running'):
            self.look(shop.STEAM, (False, 'Steam is not running'))
        with self.assertRaisesRegex(SystemExit, 'exFAT'):
            self.look(file_system='exFAT')

    def test_an_x4_that_is_gone(self):
        (self.x4 / 'X4.exe').unlink()
        with self.assertRaisesRegex(SystemExit, 'SETTINGS'):
            self.look()

    def closed(self, running, clients, record=None, new=False):
        self.said, asked = [], []
        with mock.patch.object(session, 'x4_running', side_effect=running), mock.patch.object(session, 'other_clients', return_value=clients), \
                mock.patch.object(serverkeep, 'read_record', return_value=record):
            serverstart.x4_closed(self.at, new, asked.append, self.said.append)
        return len(asked)

    def test_another_x4_is_closed_before_a_world_is_made(self):
        mine, bare = [('7', True)], [('8', False)]
        self.assertEqual(self.closed([False], []), 0)
        self.assertEqual(self.closed([True, True, False], mine), 2)                 # the first world: no other X4 at all
        self.assertEqual(self.closed([True], mine, record={'game': 'x'}), 0)        # a game that goes on: beside X4 Online
        self.assertEqual(self.closed([True, False], bare, record={'game': 'x'}), 1)
        self.assertEqual(self.closed([True, False], mine, record={'game': 'x'}, new=True), 1)
        with self.assertRaisesRegex(SystemExit, 'still running'):
            self.closed([True] * 5, bare)

    # ---- the server ----
    def start(self, settings=None, new=False):
        calls = []
        with mock.patch.dict(os.environ):
            for name in ('X4MP_AUTO_REPORTS', 'X4MP_RELAY_ONLY', 'X4MP_NO_DIRECT'):
                os.environ.pop(name, None)
            serverstart.start(settings or self.settings, self.at, new,
                              popen=lambda words, **more: calls.append((words, more)) or SimpleNamespace(pid=os.getpid()))
        return calls[0]

    def test_the_server_it_starts(self):
        words, more = self.start()
        said = ' '.join(words)
        for part in ('server --lane 7', '--slots 4', '--name My server', f'--game {self.x4}', '--close-when-over'):
            self.assertIn(part, said)
        self.assertNotIn('--public', words)
        self.assertNotIn('--new', words)
        env = more['env']
        self.assertEqual((env['X4MP_RELAY_ONLY'], env['X4MP_NO_DIRECT']), ('1', '1'))
        self.assertNotIn('X4MP_AUTO_REPORTS', env)
        self.assertEqual(serverstart.running(self.at), os.getpid())

    def test_public_new_and_no_reports(self):
        words, more = self.start(dict(self.settings, public=True, reports=False), new=True)
        self.assertTrue({'--public', '--new'} <= set(words))
        self.assertEqual(more['env']['X4MP_AUTO_REPORTS'], '0')

    def test_the_words_are_x4ls_servers_own(self):
        """The command goes through x4ls' own parser: an option renamed there fails here."""
        import argparse
        from lockstep.launcher import netcli
        parser = argparse.ArgumentParser()
        netcli.add_parsers(parser.add_subparsers(dest='command'))
        self.assertNotIn('--lanes', serverstart.command(self.settings, self.at))
        with mock.patch.dict(os.environ, {serverstart.LANES_ENV: 'D:\\other'}):
            self.assertEqual(serverstart.command(self.settings, self.at)[-2:], ['--lanes', 'D:\\other'])
        words = serverstart.command(dict(self.settings, public=True, graphics_card=True), self.at, new=True)
        args = parser.parse_args(words[words.index('server'):])
        self.assertEqual((args.lane, args.port, args.slots, args.name, args.public, args.new, args.graphics_card),
                         (7, 47020, 4, 'My server', True, True, True))

    def test_another_process_of_that_number_is_no_server(self):
        self.start()
        record = json.loads((self.at / serverstart.RUNNING).read_text(encoding='utf-8'))
        for stamp in record['stamps'].values():
            stamp['created'] += 1
        (self.at / serverstart.RUNNING).write_text(json.dumps(record), encoding='utf-8')
        self.assertIsNone(serverstart.running(self.at))

    # ---- the window ----
    def page(self, phase, code):
        self.at.mkdir(exist_ok=True)
        (self.at / serverstart.PAGE).write_text(f"return {{stamp = 1, phase = '{phase}', code = '{code}'}}", encoding='utf-8')

    def watch(self, *steps):
        """The window over these steps, one a look; the server is gone behind the last."""
        left, clock = list(steps), [0.0]

        def sleep(seconds):
            clock[0] += seconds
            if left:
                left.pop(0)()
        with mock.patch.object(serverstart, 'running', side_effect=lambda at: 5 if left else None):
            code = serverstart.watch(self.at, self.said.append, sleep=sleep, clock=lambda: clock[0])
        return code, '\n'.join(self.said)

    def error_page(self):
        self.at.mkdir(exist_ok=True)
        (self.at / serverstart.PAGE).write_text("return {stamp = 2, phase = 'error', lines = {'The session could not be made: slot 2\\'s start | "
                                                "X4 is running; close it first', 'Cancel to go back.'}}", encoding='utf-8')

    def test_a_start_that_fails_is_said_and_ended(self):
        with mock.patch.object(serverstart, 'end_now') as end:
            code, said = self.watch(self.error_page, *[lambda: None] * 40)
        self.assertEqual(code, 1)
        self.assertIn('could not start its game:\n  X4 is running; close it first', said)
        end.assert_called_once()

    def test_an_error_that_mends_itself_ends_nothing(self):
        with mock.patch.object(serverstart, 'end_now') as end:
            _code, said = self.watch(self.error_page, *[lambda: None] * 5, lambda: self.page('session', 'ABCD-2345'), *[lambda: None] * 40)
        end.assert_not_called()
        self.assertNotIn('could not start', said)

    def test_stop_ends_a_server_without_a_game(self):
        self.error_page()
        with mock.patch.object(serverstart, 'running', return_value=5), mock.patch.object(serverstart, 'end_now') as end:
            self.assertTrue(serverstart.stop(self.at, self.said.append, ask=lambda *a: None, wait=lambda *a: None))
        end.assert_called_once()

    def test_the_code_once_it_runs_and_each_new_one(self):
        code, text = self.watch(lambda: self.page('running', 'ABCD-EFGH'), lambda: self.page('session', 'ABCD-EFGH'),
                                lambda: self.page('session', 'ABCD-EFGH'), lambda: self.page('session', 'JKLM-NPQR'), lambda: None)
        self.assertEqual(text.count('ABCD-EFGH'), 1)
        self.assertIn('THE SERVER RUNS. JOIN CODE:  ABCD-EFGH', text)
        self.assertIn('THE JOIN CODE IS NEW. JOIN CODE:  JKLM-NPQR', text)
        self.assertEqual(code, 1)

    def record(self, at, what='stopped'):
        serverkeep.write_atomic(serverkeep.record_path(self.at, serverstart.LANE), json.dumps(
            {'format': serverkeep.FORMAT, 'info': {}, 'ended': what, 'answer': {'word': 'STOP', 'what': what, 'at': at}}))

    def test_a_stop_is_no_fault_and_an_older_stop_is_not_this_ones(self):
        self.start()
        self.record(time.time() + 5)
        code, text = self.watch(lambda: None)
        self.assertEqual(code, 0)
        self.assertIn('its game is saved', text)
        self.said.clear()
        self.record(time.time() - 500)
        (self.at / serverstart.LOG).write_text('row\n{\n  "outcome": "failed",\n  "ended": "X4 is an older build",\n  "x": 1\n}\n')
        code, text = self.watch(lambda: None)
        self.assertEqual(code, 1)
        self.assertIn('X4 is an older build', text)
        self.assertNotIn('its game is saved', text)

    def stop(self, answer, runs=(5, None)):
        left = list(runs)
        with mock.patch.object(serverstart, 'running', side_effect=lambda at: left.pop(0) if len(left) > 1 else left[0]):
            return serverstart.stop(self.at, self.said.append, sleep=lambda s: None, ask=lambda *a: None, wait=lambda *a: answer)

    def test_the_words_of_a_stop(self):
        self.at.mkdir()
        self.assertTrue(self.stop({'what': 'stopped'}))
        self.assertFalse(self.stop({'what': 'not saved'}))
        self.assertIn('did not save just now', self.said[-1])
        self.assertFalse(self.stop(None))
        self.assertIn('gave no answer', self.said[-1])
        self.assertTrue(self.stop(None, runs=(None,)))


if __name__ == '__main__':
    unittest.main()
