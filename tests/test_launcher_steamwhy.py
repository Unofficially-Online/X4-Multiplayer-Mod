"""X4 that stands at its own box because it does not reach Steam (src/lockstep/launcher/steamwhy.py, menuwait.MenuWait.look,
28 Dec: a player's window went on saying 'X4 is still loading its menu' beside that box). Steam's level, its user and the
box are stand-ins here; on Windows a real box and this process's own level are read too. No X4, no Steam, nothing changed."""
import argparse
import contextlib
import io
import os
import subprocess
import sys
import tempfile
import time
import unittest
from pathlib import Path
from unittest import mock

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / 'src'))
sys.path.insert(0, str(ROOT / 'tests'))
from lockstep.launcher import (__main__ as x4ls, menuwait, netkit, progress, session, shop, steam, steamplay,  # noqa: E402
                               steamwhy, wineplat)
import netplay_fakes as fakes  # noqa: E402
import test_launcher_menuwait as before  # noqa: E402

REQUIRED = ('Steam client is required, please start the Steam client and try again.\n\n(Clear the environment variable '
            "SteamAppId (set to '392160') to avoid this error.)\n\nSteam error message: %s")
PIPE = REQUIRED % 'Cannot create IPC pipe to Steam client process.  Steam is probably not running.'
NOBODY = REQUIRED % 'ConnectToGlobalUser failed.'
EMPTY = REQUIRED % ''   # the player's two pictures: X4 found no Steam at all
WELL = dict(runs=True, steam='user', ours='user', user=True, desktop=True, registered=True, answers='yes', always='', up=4000)


def seen(**other):
    return dict(WELL, **other)


class Words(unittest.TestCase):
    CASES = (   # (what is known, X4's text, words the window must have, the button)
        (seen(ours='administrator'), PIPE, "Silver's Multiplayer Mod runs as administrator and Steam does not", False),
        (seen(ours='administrator', user=False), PIPE, "Silver's Multiplayer Mod runs as administrator and Steam does not", False),
        (seen(steam='closed', user=None), PIPE, "Steam has more rights than Silver's Multiplayer Mod on this PC", True),
        (seen(steam='closed', user=None), PIPE, 'without your doing, when an installer or another program', True),
        (seen(steam='closed', user=None, always='user'), EMPTY, "Compatibility, and take out the tick at 'Run this", True),
        (seen(steam='closed', user=None, always='all'), EMPTY, 'Compatibility, Change settings for all users, and', True),
        (seen(steam='user', answers='refused'), EMPTY, 'another program, a virus scanner for example', True),
        (seen(registered=False, answers='gone'), EMPTY, 'Close Steam completely', True),
        (seen(steam='administrator'), PIPE, "Steam has more rights than Silver's Multiplayer Mod on this PC", True),
        (seen(steam='closed', user=None, desktop=False), PIPE, 'another Windows user', True),
        (seen(user=False), PIPE, 'another Windows user', True),
        (seen(desktop=False), PIPE, 'Close Steam completely', True),
        (seen(), NOBODY, 'nobody is signed in', True),
        (seen(runs=False), PIPE, 'Steam was closed', True),
        (seen(steam='administrator', ours='administrator'), PIPE, 'Close Steam completely', True),
        (seen(), PIPE, 'Close Steam completely', True),
        (None, '', 'Close Steam completely', True),
        (seen(), 'Game is not owned on current Steam account.', 'does not own X4', True),
        (seen(), 'Your graphics card has no Vulkan driver.', 'X4 says: "Your graphics card has no Vulkan driver."', True))

    def test_each_cause_has_its_own_way_out(self):
        for known, text, has, button in self.CASES:
            with self.subTest(has=has, known=known):
                left, note, again = steamwhy.words(text, known)
                self.assertIn(has, note)
                self.assertEqual(again, button)
                self.assertLess(len(left), 40)
                self.assertNotIn('Steam runs as administrator', note)   # he may never have done that: it is no fact to tell him
                self.assertEqual(progress.plain_reason(note), note)   # whole, and no other known reason's words

    def test_the_log_names_both_levels_and_nobody(self):
        self.assertEqual(steamwhy.row(seen(steam='closed', user=None, up=12)), 'Steam level=closed user=? desktop=same '
                         'registered=yes answers=yes always admin=no up=12s; X4 Online level=user')
        self.assertIn(' always admin=all ', steamwhy.row(seen(always='all')))
        self.assertEqual(steamwhy.row(dict(seen(runs=False), steam=None)),
                         'Steam runs=no; X4 Online level=user')


class Facts(unittest.TestCase):
    def look(self, tokens, listed=((40, 'steam.exe', '', ''),), registered=40):
        """facts() on a made-up PC: {pid: (level, user id)}; a level Windows does not show is steamwhy.CLOSED."""
        def token(pid):
            return tokens['steam'] if pid == 40 else tokens['ours']
        with mock.patch.object(sys, 'platform', 'win32'), mock.patch.object(shop, 'HERE', shop.STEAM), \
                mock.patch.object(wineplat, 'listed', return_value=None if listed is None else list(listed)), \
                mock.patch.object(steam, 'registered_pid', return_value=registered), \
                mock.patch.object(steam, 'reach', return_value='refused' if tokens['steam'][0] == steamwhy.CLOSED else 'yes'), \
                mock.patch.object(steam, 'always_admin', return_value=''), \
                mock.patch.object(steamwhy, 'token', token), mock.patch.object(steamwhy, 'same_desktop', return_value=True), \
                mock.patch.object(steamwhy.lobby, 'process_identity', return_value=(0, 'steam.exe')):
            return steamwhy.facts()

    def test_levels_that_differ_are_seen_before_the_start(self):
        alike = self.look({'ours': ('user', b'me'), 'steam': ('user', b'me')})
        self.assertEqual((alike['ours'], alike['steam'], alike['user'], alike['registered']), ('user', 'user', True, True))
        higher = self.look({'ours': ('user', b'me'), 'steam': (steamwhy.CLOSED, b'')})
        self.assertEqual((higher['ours'], higher['steam'], higher['user']), ('user', 'closed', None))
        self.assertIn("Steam has more rights than Silver's Multiplayer Mod on this PC", steamwhy.words(PIPE, higher)[1])
        ours = self.look({'ours': ('administrator', b'me'), 'steam': ('user', b'me')})
        self.assertIn("Silver's Multiplayer Mod runs as administrator", steamwhy.words(PIPE, ours)[1])

    def test_a_steam_x4_cannot_reach_stops_before_x4_starts(self):
        """steam.status() makes the try X4's own steam_api64.dll makes; before, it said yes and X4 stood at its box."""
        with mock.patch.object(shop, 'HERE', shop.STEAM), mock.patch.object(steam, 'steam_pids', return_value=[40]):
            with mock.patch.object(steam, 'registered_pid', return_value=40):
                for found, goes in ((steam.REFUSED, False), (steam.YES, True), (steam.GONE, True), (None, True)):
                    with self.subTest(found=found), mock.patch.object(steam, 'reach', return_value=found):
                        self.assertEqual(steam.status()[0], goes)
                for level, has in ((steamwhy.CLOSED, "Steam has more rights than Silver's Multiplayer Mod on this PC"),
                                   (steamwhy.USER, 'may guard it')):
                    with mock.patch.object(steam, 'reach', return_value=steam.REFUSED), \
                            mock.patch.object(steam, 'always_admin', return_value=None), \
                            mock.patch.object(steamwhy, 'token', return_value=(level, b'')):
                        said = steam.status()
                    self.assertFalse(said[0])
                    self.assertIn(has, said[1])
                    self.assertIn("then start Silver's Multiplayer Mod again", said[1])
                    self.assertEqual(progress.plain_reason(said[1]), said[1])
            with mock.patch.object(steam, 'registered_pid', side_effect=FileNotFoundError()):
                self.assertEqual(steam.status(), (False, steam.NOT_HERE))
        self.assertEqual(progress.plain_reason(steam.NOT_HERE), steam.NOT_HERE)

    def test_the_helper_asks_without_a_list_of_programs(self):
        """X4 waits for the page's answer: steam.closed_to_us reads the registered pid and tries to open it, nothing more."""
        def ask(registered, reach=steam.YES, here=shop.STEAM):
            with mock.patch.object(sys, 'platform', 'win32'), mock.patch.object(shop, 'HERE', here), \
                    mock.patch.object(steam, 'steam_pids', side_effect=AssertionError('a list')), \
                    mock.patch.object(steam, 'registered_pid', side_effect=registered), \
                    mock.patch.object(steam, 'reach', return_value=reach), \
                    mock.patch.object(steam, 'always_admin', return_value=''), \
                    mock.patch.object(steamwhy, 'token', return_value=(steamwhy.CLOSED, b'')):
                return steam.closed_to_us()
        self.assertIn("Steam has more rights than Silver's Multiplayer Mod on this PC", ask([40], steam.REFUSED))
        self.assertEqual(ask(FileNotFoundError()), steam.NOT_HERE)
        for registered, reach in (([40], steam.YES), ([40], steam.GONE), ([40], None), (OSError(), steam.REFUSED)):
            self.assertIsNone(ask(registered, reach))
        self.assertIsNone(ask(AssertionError('Steam was looked at'), here=shop.GOG))
        with mock.patch.object(sys, 'platform', 'linux'):
            self.assertIsNone(steam.closed_to_us())

    def test_the_tick_that_starts_steam_as_administrator_each_time(self):
        exe = 'C:\\Games\\Steam\\steam.exe'
        steams = {('user', r'Software\Valve\Steam'): {'SteamExe': 'C:/Games/Steam/steam.exe'}}
        for lists, found in (({}, ''), ({'user': {exe: '~ RUNASADMIN'}}, 'user'), ({'all': {exe: '~ WIN8RTM RUNASADMIN'}}, 'all'),
                             ({'user': {exe: '~ HIGHDPIAWARE'}, 'all': {'C:\\other.exe': 'RUNASADMIN'}}, '')):
            keys = {**steams, **{(whose, steam.LAYERS): values for whose, values in lists.items()}}

            class Registry:   # a made-up one: this PC's is not looked at
                HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_READ, KEY_WOW64_64KEY = 'user', 'all', 1, 2

                @staticmethod
                @contextlib.contextmanager
                def OpenKey(root, name, reserved=0, access=1):
                    if (root, name) not in keys:
                        raise FileNotFoundError(name)
                    yield keys[root, name]

                @staticmethod
                def QueryValueEx(key, name):
                    if name not in key:
                        raise FileNotFoundError(name)
                    return key[name], 1
            with self.subTest(found=found, lists=lists), mock.patch.object(sys, 'platform', 'win32'), \
                    mock.patch.dict(sys.modules, winreg=Registry):
                self.assertEqual(steam.always_admin(), found)
        with mock.patch.object(sys, 'platform', 'win32'), mock.patch.dict(sys.modules, winreg=None):
            self.assertIsNone(steam.always_admin())   # not to be read: no reason to stop

    def test_what_cannot_be_read_stops_no_start(self):
        with mock.patch.object(sys, 'platform', 'win32'), mock.patch.object(shop, 'HERE', shop.STEAM), \
                mock.patch.object(wineplat, 'listed', return_value=[(40, 'steam.exe', '', '')]), \
                mock.patch.object(steam, 'registered_pid', side_effect=OSError()), \
                mock.patch.object(steamwhy, 'token', side_effect=OSError()), \
                mock.patch.object(steam, 'always_admin', return_value=None), \
                mock.patch.object(steamwhy, 'same_desktop', side_effect=OSError()), \
                mock.patch.object(steamwhy.lobby, 'process_identity', side_effect=OSError()):
            known = steamwhy.facts()
        self.assertEqual(steamwhy.row(known), 'Steam level=? user=? desktop=? registered=? answers=? always admin=? up=?s; '
                         'X4 Online level=?')
        self.assertIn('Close Steam completely', steamwhy.words(PIPE, known)[1])

    def test_x4_from_gog_and_no_windows_ask_nothing(self):
        with mock.patch.object(steamwhy, 'token', side_effect=AssertionError('Steam was looked at')), \
                mock.patch.object(wineplat, 'listed', side_effect=AssertionError('Steam was looked at')):
            with mock.patch.object(sys, 'platform', 'win32'), mock.patch.object(shop, 'HERE', shop.GOG):
                self.assertIsNone(steamwhy.facts())
            with mock.patch.object(sys, 'platform', 'linux'):
                self.assertIsNone(steamwhy.facts())
                self.assertIsNone(steamwhy.box(1))


class Box(unittest.TestCase):
    """LobbyGame.wait_start_menu beside an X4 that stands at its box."""

    def beside(self, boxes, texts, known, asked=lambda: False):
        """boxes: what each look at X4's windows finds (the last one again and again)."""
        looks = list(boxes)
        with mock.patch.object(steamwhy, 'box', lambda pid: looks.pop(0) if len(looks) > 1 else looks[0]), \
                mock.patch.object(steamwhy, 'facts', return_value=known), mock.patch.object(menuwait, 'BOX_LOOK_S', 0):
            return before.Starts.run_with(self, texts, asked)

    def test_the_window_says_at_once_what_to_do_and_the_button_starts_x4_again(self):
        presses = iter([False, False, True])
        answer, game, shown, _kept = self.beside([None, PIPE, None], ['', 'Entering startmenu\n'],
                                                 seen(steam='closed', user=None), lambda: next(presses, False))
        self.assertIs(answer, True)
        self.assertEqual(len(game.started), 2)
        self.assertEqual((shown[0]['left'], shown[0]['ask'], shown[-1]), (steamwhy.LEFT, menuwait.BUTTON, None))
        self.assertIn("Steam has more rights than Silver's Multiplayer Mod on this PC", shown[0]['note'])
        rows = [line for line in game.lines if 'its own box' in line]
        self.assertEqual(len(rows), 1)
        self.assertIn('Cannot create IPC pipe to Steam client process. Steam is probably not running. | Steam level=closed',
                      rows[0])

    def test_the_words_stay_after_the_usual_time(self):
        shown = []
        wait = menuwait.MenuWait(lambda line: None, shown.append, box=lambda pid: PIPE, facts=seen)
        wait.look(7)
        for waited in range(240, 1800, 60):
            self.assertTrue(wait.late(waited, waited, 0))
        self.assertEqual(len(shown), 1)
        with self.assertRaisesRegex(SystemExit, 'Close Steam completely'):
            wait.late(1800, 1800, 0)

    def test_ok_in_x4s_box_ends_the_wait_with_the_reason(self):
        ended = mock.Mock(pid=7, returncode=1)
        ended.poll.side_effect = [None, 1, 1]
        wait = menuwait.MenuWait(lambda line: None, lambda words: None, box=lambda pid: PIPE,
                                 facts=lambda: seen(ours='administrator'))
        with self.assertRaisesRegex(SystemExit, "Silver's Multiplayer Mod runs as administrator .* start the mod with its icon"):
            menuwait_wait(wait, ended)

    def test_an_x4_that_goes_on_behind_its_box_takes_the_words_back(self):
        shown, lines, boxes = [], [], ['Your graphics card has an old driver.', None, None, None]
        wait = menuwait.MenuWait(lines.append, shown.append, box=lambda pid: boxes.pop(0) if boxes else None, facts=seen)
        with mock.patch.object(menuwait, 'BOX_LOOK_S', 0):
            wait.look(7)
            wait.look(7)            # gone: its OK may end X4 any moment, the reason stays
            self.assertEqual(shown[-1]['left'], 'X4 stopped with a message')
            with self.assertRaisesRegex(SystemExit, 'an old driver'):
                wait.ended()
            with mock.patch.object(menuwait, 'BOX_GONE_S', 0):
                wait.look(7)
                self.assertEqual(len(shown), 1)   # gone alone says nothing: X4 has not written a row
                wait.text('[General] 0.00 start\n')
                wait.look(7)
        self.assertEqual((shown[-1], len(shown), lines[-1]), (None, 2, 'lobby: X4 goes on behind its box'))
        wait.ended()                # an end later on has another reason

    def test_the_words_stay_beside_x4s_crash_question(self):
        """OK in X4's Steam box brought X4's crash question on a real Windows, and our window said 'This is taking too long'
        without the button (soak, 28 Dec, kit 0296m26)."""
        shown, lines, stands = [], [], [steamwhy.BOX]
        wait = menuwait.MenuWait(lines.append, shown.append, facts=seen, asked=lambda: False,
                                 box=lambda pid, title=steamwhy.BOX: PIPE if title in stands else None)
        with mock.patch.object(menuwait, 'BOX_LOOK_S', 0), mock.patch.object(menuwait, 'BOX_GONE_S', 0):
            wait.look(7)
            self.assertEqual((shown[0]['left'], shown[0]['detail'], shown[0]['ask']), (steamwhy.LEFT, '', menuwait.BUTTON))
            stands[:] = [steamwhy.CRASHED]
            wait.text('[=ERROR=] 0.00 a crash writes its rows, too\n')
            for _ in range(20):
                wait.look(7)
            stands.clear()                      # answered: X4 ends, or stands there without a word
            wait.look(7)
            self.assertTrue(wait.late(300, 300, 0))
        self.assertEqual((len(shown), [line for line in lines if 'goes on' in line]), (1, []))
        self.assertEqual(lines[-1], 'lobby: behind it X4 stands at "X4 - Error"')
        with self.assertRaisesRegex(SystemExit, 'Close Steam completely'):
            wait.ended()

    def test_the_window_shows_no_line_that_x4_loads_its_menu(self):
        with tempfile.TemporaryDirectory() as folder:
            feed = progress.Feed(Path(folder) / 'p.json', log=lambda text: None, launch=False)
            feed.begin('launch', None)
            feed.event('x4_started', pid=1)
            feed.event('x4_window')
            self.assertIn('loads its main menu', feed.snapshot()['detail'])
            feed.menu_late({'left': steamwhy.LEFT, 'note': 'n', 'detail': ''})
            self.assertEqual(feed.snapshot()['detail'], '')

    def test_an_end_before_its_log_is_told_from_one_behind_it(self):
        with tempfile.TemporaryDirectory() as folder:
            log = Path(folder) / 'x4ls-c1.log'
            with self.assertRaisesRegex(SystemExit, r'X4 exited \(1\) before "Entering startmenu" in x4ls-c1.log: it wrote no log$'):
                session.wait_for_log(log, 'Entering startmenu', mock.Mock(**{'poll.return_value': 1}, returncode=1), 5)
            log.write_text('[General] 0.00 start\n')
            with self.assertRaisesRegex(SystemExit, r'in x4ls-c1.log$'):
                session.wait_for_log(log, 'Entering startmenu', mock.Mock(**{'poll.return_value': 1}, returncode=1), 5)

    def test_an_x4_without_a_box_is_waited_for_as_before(self):
        answer, game, shown, _kept = self.beside([None], ['Entering startmenu\n'], seen())
        self.assertEqual((answer, len(game.started), shown), (True, 1, []))


class FromSteamsX4(unittest.TestCase):
    """Host in an X4 that Steam started with its own rights: it was closed, and the X4 of X4 Online stood at its box for
    107 s (28 Dec, the same player's second report)."""
    WHY = steamwhy.refused(steamwhy.CLOSED, '', "start Silver's Multiplayer Mod again")

    def helper(self):
        folder = fakes.Folder()
        self.addCleanup(folder.cleanup)
        self.lines, self.made = [], []

        def make(kit, players, *args, **kwargs):
            self.made.append(players)
            raise netkit.KitError('the test makes no session')
        helper = steamplay.NetHelper(fakes.release_kit(folder.path / 'kit'), log=self.lines.append, start=lambda request: (0, ''),
                                     running=lambda: True, net=fakes.network(None), master_url='', make=make, fits=lambda: True,
                                     release_mutex=lambda log: ([], 0), install=folder.path / 'X4')
        return helper

    def test_his_x4_stays_open_and_the_page_says_why(self):
        for request in ('HOST|1|3|Friday', 'CONTINUE|0|0123456789abcdef|Friday', 'MPPROFILE', 'JOINCODE|K7QX-3FNA'):
            with self.subTest(request=request):
                helper = self.helper()
                with mock.patch.object(steam, 'closed_to_us', return_value=self.WHY), \
                        mock.patch.object(steamwhy, 'facts', return_value=seen(steam='closed', answers='refused')):
                    helper.flow.request(request)
                self.assertEqual((helper.flow.state.phase, helper.flow.job, helper.flow.handover, self.made),
                                 ('error', None, None, []))
                self.assertIn(self.WHY, helper.flow.state.lines)
                self.assertTrue(any(row.startswith('no X4 started: Steam level=closed') for row in self.lines), self.lines)

    def test_with_steam_in_reach_it_goes_on(self):
        helper = self.helper()
        with mock.patch.object(steam, 'closed_to_us', return_value=None):
            helper.flow.request('MPPROFILE')
        self.assertEqual((helper.flow.state.phase, helper.flow.handover), ('restart', 'MPPROFILE'))

    def test_a_new_game_that_failed_at_steam_closes_no_x4(self):
        out = ['capture client pid 9: starting x', session.CAPTURE_WHY + f'{steamwhy.LEFT}: {self.WHY}', 'failed: runs/x']
        proc = mock.Mock(stdout=io.StringIO('\n'.join(out) + '\n'), **{'wait.return_value': 1, 'poll.return_value': 1})
        folder = fakes.Folder()
        self.addCleanup(folder.cleanup)
        with self.assertRaises(netkit.KitError) as caught:
            netkit.make_session(netkit.Kit(fakes.release_kit(folder.path / 'kit')), 2, log=lambda text: None,
                                popen=lambda *args, **kwargs: proc)
        self.assertIn(self.WHY, str(caught.exception))
        self.assertFalse(netkit.retry_alone(caught.exception, {}))   # it would stand at the same box


class Player(unittest.TestCase):
    """What stands in the X4 Online icon's window in the end (a player pressed OK in X4's box within seconds, 28 Dec)."""

    def test_the_launchers_own_check_says_why_no_x4_was_started(self):
        told = [steamwhy.refused(level, always, "start Silver's Multiplayer Mod again") for level, always in
                (('user', ''), ('closed', ''), ('closed', 'user'), ('closed', 'all'), (None, None))]
        for why in (*told, steam.NOT_HERE):
            said = io.StringIO()
            with mock.patch.object(x4ls.game, 'install_of', return_value='X4'), \
                    mock.patch.object(x4ls.game, 'verify_exe', return_value={'name': 'n', 'steam': 1, 'number': 1}), \
                    mock.patch.object(x4ls.shop, 'of_build', return_value=shop.STEAM), \
                    mock.patch.object(x4ls.profile, 'check_documents'), \
                    mock.patch.object(x4ls.profile, 'documents', return_value='D'), \
                    mock.patch.object(steam, 'status', return_value=(False, why)), \
                    mock.patch.object(steamwhy, 'facts', return_value=seen(steam='closed')), \
                    contextlib.redirect_stdout(said):
                self.assertEqual(x4ls.doctor(argparse.Namespace(game=None, overlay=None)), 1)
            self.assertEqual(progress.plain_reason(said.getvalue()), why)   # not its last row
            self.assertRegex(said.getvalue(), r'\nno X4 started: Steam level=closed .* X4 Online level=user\n$')

    def test_the_words_stay_when_x4_is_gone(self):
        _left, note, _again = steamwhy.words(EMPTY, seen(steam='closed', user=None, answers='refused'))
        with tempfile.TemporaryDirectory() as folder:
            feed = progress.Feed(Path(folder) / 'p.json', log=lambda text: None, launch=False)
            feed.begin('launch', None)
            feed.event('x4_started', pid=1)
            feed.menu_late({'left': steamwhy.LEFT, 'note': note, 'ask': dict(menuwait.BUTTON)})
            feed.end({'outcome': 'failed', 'ended': note})                      # the lobby: OK in X4's box
            self.assertEqual(feed.snapshot()['failure']['lines'], [note])
            self.assertTrue(progress.stage_failed(feed, 'another reason', 'its log'))   # the icon's first stage behind it
            self.assertEqual(feed.snapshot()['failure']['lines'], [note])


def menuwait_wait(wait, proc):
    before.session.wait_for_log(Path(__file__).with_suffix('.nothing'), 'Entering startmenu', proc, 240, watch=wait)


@unittest.skipUnless(sys.platform == 'win32', 'Windows')
class RealWindows(unittest.TestCase):
    def test_a_real_box_is_read_whole_and_only_of_its_own_process(self):
        work = f'import ctypes; ctypes.windll.user32.MessageBoxW(0, {PIPE!r}, "X4 - Startup error", 0x10)'
        python = getattr(sys, '_base_executable', sys.executable)   # a venv's python.exe starts another: the box would be that one's
        proc = subprocess.Popen([python, '-I', '-c', work])
        try:
            end, text = time.time() + 20, None
            while text is None and time.time() < end:
                time.sleep(0.1)
                text = steamwhy.box(proc.pid)
            self.assertEqual(steamwhy.one_line(text), steamwhy.one_line(PIPE))
            self.assertIsNone(steamwhy.box(os.getpid()))
            self.assertIsNone(steamwhy.box(proc.pid, steamwhy.CRASHED))
        finally:
            proc.kill()
            proc.wait(30)

    def test_this_process_has_a_level_and_a_user(self):
        level, person = steamwhy.token(os.getpid())
        self.assertIn(level, (steamwhy.ADMIN, steamwhy.USER))
        self.assertTrue(person)
        self.assertTrue(steamwhy.same_desktop(os.getpid()))
        self.assertEqual(steam.reach(os.getpid()), steam.YES)
        self.assertEqual(steam.reach(0), steam.GONE)
        self.assertIn(steam.always_admin(), ('', 'user', 'all', None))


if __name__ == '__main__':
    unittest.main()
