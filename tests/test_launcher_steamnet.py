"""lockstep.launcher.steamplay for a release kit: its own menu identity, the netplay helper behind real named pipes with
the spelled requests (tbegin, t0..tf, tend), the hand-over to x4ls lobby --request, and the state of the running game answered
from the lobby's mirror. A fake kit, fake network modules (tests/netplay_fakes.py), a fake start; no X4 runs here."""
import itertools
import os
import sys
import threading
import time
import unittest
from pathlib import Path
from unittest import mock

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / 'src'))
sys.path.insert(0, str(Path(__file__).resolve().parent))
from lockstep.launcher import lobby, netkit, netplay, steamplay  # noqa: E402
import netplay_fakes as fakes  # noqa: E402

NUMBER = itertools.count()
READYING = "phase = '(preparing|joining)'"   # a join is readied before X4 closes


class Identities(unittest.TestCase):
    def test_a_release_has_its_own_menu_beside_a_playtest_kits(self):
        folder = fakes.Folder()
        try:
            release = steamplay.write_menu(folder.path / 'release-menu', identity=steamplay.RELEASE)
            playtest = steamplay.write_menu(folder.path / 'playtest-menu')
            spelled = steamplay.write_menu(folder.path / 'spelled-menu', lobby.LOBBY_LUA, release=True)
            self.assertEqual(steamplay.tree(spelled), steamplay.tree(release))   # make_release_kit.py's spelling
            # Fix 1C: release menu (x4online_menu) ships empty <diff/> placeholders for all release patch paths
            from lockstep.launcher import netlobby
            for path in ('aiscripts/build.shiptrader.xml', 'md/setup.xml', 'extensions/ego_dlc_terran/md/gs_terran1.xml'):
                self.assertEqual((release / path).read_text(encoding='utf-8'), netlobby.PLACEHOLDER)
            self.assertFalse((playtest / 'aiscripts' / 'build.shiptrader.xml').exists())
            self.assertEqual((release / 'ui/config.lua').read_text(),
                             "X4LAN_CONFIG = {enabled = false, lobby = {pipe = 'x4online', netplay = true}}\n")
            self.assertEqual((playtest / 'ui/config.lua').read_text(), steamplay.MENU_CONFIG)   # as it always was
            self.assertIn("lobby = {pipe = 'x4mp-playtest', server = true, title = 'Multiplayer (playtest)'}", steamplay.MENU_CONFIG)
            self.assertIn('id="x4online_menu" name="Silver\'s Multiplayer Mod (menu)"', (release / 'content.xml').read_text())
            self.assertIn('<addon name="x4online_menu">', (release / 'ui.xml').read_text())
            x4 = folder.path / 'X4'
            (x4 / 'extensions').mkdir(parents=True)
            self.assertTrue(steamplay.install_menu(release, x4, steamplay.RELEASE))
            self.assertTrue(steamplay.install_menu(playtest, x4))
            self.assertEqual(sorted(p.name for p in (x4 / 'extensions').iterdir()), ['x4mp_playtest_menu', 'x4online_menu'])
            self.assertTrue(steamplay.remove_menu(x4, steamplay.RELEASE))   # only its own
            self.assertEqual(sorted(p.name for p in (x4 / 'extensions').iterdir()), ['x4mp_playtest_menu'])
            self.assertFalse(steamplay.remove_menu(x4, steamplay.RELEASE))
            kit = fakes.release_kit(folder.path / 'kit')
            self.assertIs(steamplay.identity_of(kit), steamplay.RELEASE)
            self.assertIs(steamplay.identity_of(folder.path), steamplay.PLAYTEST)
        finally:
            folder.cleanup()

    def test_second_window_of_a_release_kit(self):
        folder = fakes.Folder()
        commands = []

        def run(command, **kwargs):
            commands.append(command)
            return mock.Mock(returncode=0, stdout='', stderr='')
        try:
            kit = fakes.release_kit(folder.path / 'kit')
            with mock.patch.object(steamplay.subprocess, 'run', run),                     mock.patch.object(steamplay.progress, 'icon_stage', return_value=None):   # no window in a test
                self.assertEqual(steamplay.second(kit, None), 0)
            self.assertEqual(commands[0][1:], ['repo/tools/x4ls.py', 'doctor'])
            self.assertEqual(commands[1][1:], ['repo/tools/x4ls.py', 'lobby', '--kit', str(kit), '--show', '--close-when-over', '--player-closes'])
        finally:
            folder.cleanup()


class SpelledText(unittest.TestCase):
    def test_begin_digits_end(self):
        logs = []
        text = steamplay.TextRequests(logs.append)

        def spell(request):
            text.open('tbegin')
            for digit in netplay.request_hex(request):
                self.assertIsNone(text.open('t' + digit))
            return text.open('tend')
        self.assertEqual(spell('JOINCODE|K7QX-3FNA'), 'JOINCODE|K7QX-3FNA')
        self.assertEqual(spell('HOST|1|3|Zoë'), 'HOST|1|3|Zoë')
        self.assertIsNone(text.open('tend'))                                  # an end without a begin
        self.assertEqual(len(logs), 1)
        text.open('t4')                                                     # digits without a begin are dropped
        text.open('tbegin')                                                 # (and counted at the next begin)
        text.open('t4')
        self.assertIsNone(text.open('tend'))                                  # an odd number of digits: not hex
        self.assertIsNone(spell('JOINCODE|' + 'x' * 300))                   # over 400 digits
        self.assertEqual(len(logs), 4)
        self.assertIn('1 spelled digit(s) came without a begin', logs[1])
        self.assertIn("begins 'JOINCODE'", logs[3])                          # the kind, never the typed fields


class PipeHelperCase(unittest.TestCase):
    """A NetHelper behind real named pipes, with a fake kit, network and start."""
    def setUp(self):
        self.folder = fakes.Folder()
        self.kit = fakes.release_kit(self.folder.path / 'kit')
        self.prefix = f'x4mp-nettest-{os.getpid()}-{next(NUMBER)}'
        self.logs = []
        self.started = []
        self.release_start = threading.Event()
        self.x4_open = [True]
        self.lan = fakes.FakeLandisco([{'ip': '192.168.10.9', 'candidates': ['192.168.10.9'], 'release': 'other-release',
                                        'code': '-', 'name': 'Basement', 'tcp_port': 47001, 'players': 1, 'players_max': 2}])
        self.say = steamplay.say
        steamplay.say = lambda *args, **kwargs: None
        self.made = []
        self.fetched = []   # what the joins readied before X4 closed (the downloads: tests/test_launcher_one_restart.py)

        def make(kit, players, *args, beside=False, **kwargs):
            self.made.append((players, beside))   # never a real new-session here: it starts X4
        self.helper = steamplay.NetHelper(self.kit, prefix=self.prefix, log=self.logs.append, start=self.start,
                                          running=lambda: self.x4_open[0], net=fakes.network(None, landisco=self.lan),
                                          master_url='', make=make, fits=lambda: True,
                                          release_mutex=lambda log: ([], 0), notice=None)
        self.helper.flow.backend.clipboard_get = lambda: 'k7qx3fna'
        patches = [mock.patch.object(steamplay.JoinHandOver, 'join_lan', lambda job, target: self.fetched.append(target)),
                   mock.patch.object(steamplay.JoinHandOver, 'join_master',
                                     lambda job, code=None, game_id=None, listed=None, hint=(): self.fetched.append(code or game_id))]
        for patch in patches:
            patch.start()
            self.addCleanup(patch.stop)
        self.thread = threading.Thread(target=self.helper.run, daemon=True)
        self.thread.start()

    def tearDown(self):
        self.release_start.set()
        steamplay.ask(self.prefix, 'stop', timeout=1)
        self.thread.join(5)
        steamplay.say = self.say
        self.folder.cleanup()

    def start(self, request):
        self.started.append(request)
        mirror = self.helper.mirror
        lobby.write_atomic(mirror, "return {stamp = 41, phase = 'hosting', code = 'K7QX-3FNA', lines = {'Join code: K7QX-3FNA'}}\n")
        self.release_start.wait(10)
        return 0, ''

    def ask(self, name):
        text = steamplay.ask(self.prefix, name)
        self.assertIsNotNone(text, 'no helper answered')
        return text

    def spell(self, request):
        self.ask('tbegin')
        for digit in netplay.request_hex(request):
            self.ask('t' + digit)
        return self.ask('tend')


@unittest.skipUnless(os.name == 'nt', 'named pipes: Windows')
class NetHelperPipes(PipeHelperCase):
    def test_cancel_on_the_restart_notice_keeps_x4_and_starts_nothing(self):
        self.spell('HOST|1|3|Friday')
        self.assertTrue(fakes.wait_for(lambda: "phase = 'restart'" in self.ask('state')))
        self.assertIn("phase = 'idle'", self.spell('CANCEL'))   # the page's Cancel: back to the page at once
        self.assertTrue(fakes.wait_for(lambda: any('cancelled the restart' in row or 'restart was cancelled' in row
                                                   for row in self.logs)))
        self.x4_open[0] = False                                  # X4 closing later is not a restart
        time.sleep(1.5)
        self.assertEqual(self.started, [])
        self.assertFalse(any(netkit.RESTART_MARK in row for row in self.logs))

    def test_host_spelled_restarts_into_the_lobby_with_the_request(self):
        self.assertIn("phase = 'idle'", self.ask('state'))
        self.assertIn('No master server for this release', self.ask('state'))
        answer = self.spell('HOST|1|3|Zoë 000 game')       # the same digit three times in a row
        self.assertIn("phase = 'preparing'", answer)        # the session is made first, beside this X4
        self.assertTrue(fakes.wait_for(lambda: "phase = 'restart'" in self.ask('state')))
        self.assertEqual(self.made, [(3, True)])
        state = self.ask('state')
        self.assertIn('quit_after = 2', state)             # the page counts down (RESTART_COUNTDOWN_S), with Restart now and Cancel
        self.assertIn("restart_for = 'host'", state)
        self.assertIn('restart_cancel = true', state)
        self.assertIn('X4 will restart into the multiplayer profile to host the game "Zoë 000 game".', state)
        time.sleep(0.5)
        self.assertEqual(self.started, [])                 # not while the Steam-started X4 is open
        self.x4_open[0] = False
        self.assertTrue(fakes.wait_for(lambda: self.started))
        self.assertEqual(self.started, ['HOST|1|3|Zoë 000 game'])
        self.assertEqual(self.helper.restarted_game, 'the game "Zoë 000 game"')   # x4ls lobby --restarted
        self.assertTrue(fakes.wait_for(lambda: "phase = 'hosting'" in self.ask('state')))   # the lobby's state, mirrored
        state = self.ask('state')
        self.assertIn("code = 'K7QX-3FNA'", state)
        self.assertNotIn('stamp = 41', state)              # restamped in the helper's own count
        self.assertIn("phase = 'hosting'", self.spell('BROWSE'))   # ignored while the game runs
        self.release_start.set()
        self.assertTrue(fakes.wait_for(lambda: "phase = 'idle'" in self.ask('state')))

    def test_one_digit_many_times_in_a_row(self):
        self.x4_open[0] = False
        self.release_start.set()
        name = 'D' * 60                                            # hex 44 44 ...: 120 opens of t4 in a row
        self.assertRegex(self.spell('JOINCODE|' + name), READYING)
        self.assertTrue(fakes.wait_for(lambda: self.started))
        self.assertEqual(self.fetched[0].addresses, ((name, 47000),))
        self.assertEqual(self.started, [f'JOINCODE|{name}:47000'])   # a host name, at the default lobby port

    def test_browse_here_join_from_the_lan_and_the_clipboard(self):
        self.x4_open[0] = False
        self.release_start.set()                                   # each game ends at once
        self.assertIn("phase = 'browsing'", self.spell('BROWSE'))
        self.assertTrue(fakes.wait_for(lambda: "name = 'Basement'" in self.ask('state')), self.ask('state'))
        self.assertIn('compatible = false', self.ask('state'))     # another release, shown as such
        self.assertRegex(self.spell('JOINLAN|1'), READYING)
        self.assertTrue(fakes.wait_for(lambda: self.started))
        self.assertEqual(self.started, ['JOINCODE|192.168.10.9:47001'])   # resolved here: the lobby has no list
        self.assertTrue(fakes.wait_for(lambda: "phase = 'idle'" in self.ask('state')))
        self.assertRegex(self.ask('join'), READYING)       # the older pipe name: the code on the clipboard
        self.assertTrue(fakes.wait_for(lambda: len(self.started) == 2))
        self.assertEqual(self.started[1], 'JOINCODE|K7QX-3FNA')
        self.assertEqual(self.fetched[1], 'K7QX-3FNA')



class HelperMadeWhole(unittest.TestCase):
    """10 Dec, an installed rc2 on a fresh PC: helper.log "host starts: not read (AttributeError: 'NetHelper' object has
    no attribute 'install')": netplay.Flow starts the Host form's starts thread in its constructor and that thread read
    the helper's install before NetHelper.__init__ had set it; the page got no start list. A flow that calls the backend
    back at once, in its constructor (the thread's worst case, made deterministic), must find every attribute."""

    def make(self, **kwargs):
        folder = fakes.Folder()
        self.addCleanup(folder.cleanup)
        kit = fakes.release_kit(folder.path / 'kit')
        seen = {}

        class AtOnceFlow:
            def __init__(flow, config, backend, net=None, log=None):
                seen['starts'] = backend.host_starts('coop')
                seen['dlcs'] = backend.installed_dlcs()
                seen['lines'] = backend.idle_lines()
                flow.backend, flow.state = backend, mock.Mock()
        found = folder.path / 'X4 Foundations'
        loaded = []
        with mock.patch.object(steamplay.netplay, 'Flow', AtOnceFlow),                 mock.patch.object(steamplay.game, 'find_install', lambda *a, **k: found),                 mock.patch.object(steamplay.game, 'installed_dlcs', lambda folder: loaded.append(('dlcs', folder)) or {}),                 mock.patch('lockstep.launcher.hoststarts.load',
                           lambda folder, mode='coop', log=None: loaded.append(('starts', folder)) or ([], {})):
            helper = steamplay.NetHelper(kit, prefix=f'x4mp-nettest-{os.getpid()}-{next(NUMBER)}', log=lambda line: None,
                                         start=lambda request: None, running=lambda: False, master_url='',
                                         make=lambda *a, **k: None, fits=lambda: True, release_mutex=lambda log: ([], 0),
                                         notice=None, **kwargs)
        return helper, seen, loaded, found

    def test_the_flows_threads_find_the_install_set_before_they_start(self):
        helper, seen, loaded, found = self.make()
        self.assertEqual(seen['starts'], ([], {}))
        self.assertEqual(loaded, [('starts', found), ('dlcs', found)])   # nothing found yet: looked for with the finder
        self.assertIsNone(helper.install)
        self.assertIsNone(helper.preparer)

    def test_an_install_given_at_the_start_is_what_the_threads_read(self):
        given = Path('D:/Games/X4 Foundations')
        helper, seen, loaded, _ = self.make(install=given)
        self.assertEqual(loaded, [('starts', given), ('dlcs', given)])
        self.assertEqual(helper.x4_folder(), given)
        self.assertEqual(helper.game_kw(), {'game': given})


class SpelledTextCutOff(unittest.TestCase):
    """#130: a spelled request the page could not finish is a row of the log (it used to wait in the buffer, silent)."""
    def test_a_request_without_its_end_is_dropped_and_logged(self):
        logs, now = [], [100.0]
        text = steamplay.TextRequests(logs.append, clock=lambda: now[0])
        text.open('tbegin')
        for digit in netplay.request_hex('HOST|1|4|Jürgen')[:30]:
            text.open('t' + digit)
        now[0] += 2
        self.assertIsNone(text.stale())                  # the page may still be spelling it
        now[0] += 4
        self.assertEqual(len(text.stale()), 30)
        self.assertEqual(len(logs), 1)
        self.assertIn("stopped after 30 digits (begins 'HOST') and never ended", logs[0])
        self.assertNotIn('Jürgen', logs[0])              # the typed fields stay out of it
        self.assertIsNone(text.stale())
        text.open('tbegin')
        text.open('t4')
        text.open('tbegin')                              # begun again before its end: the one before was cut off
        self.assertIn('was cut off after 1 digits', logs[-1])


class MutexList(unittest.TestCase):
    def test_a_list_of_x4s_that_does_not_come_is_logged_not_waited_for(self):
        logs = []

        def hanging():
            raise steamplay.subprocess.TimeoutExpired('powershell', steamplay.OTHER_CLIENTS_S)
        self.assertEqual(steamplay.release_player_mutex(logs.append, clients=hanging), ([], 0))
        self.assertIn('did not come within 60 s', logs[0])


@unittest.skipUnless(os.name == 'nt', 'named pipes: Windows')
class HelperAnswers(PipeHelperCase):
    """#130 behind real pipes: every request is a row of helper.log, a failure in an answer neither ends the pipe nor
    goes unlogged, and the page can open the log's folder."""

    def test_every_request_is_logged_and_a_failing_answer_keeps_the_pipe(self):
        self.x4_open[0] = False
        self.release_start.set()
        self.assertIn('log = ', self.ask('state'))           # the page names helper.log where something failed
        self.assertTrue(any("X4's Multiplayer page reached the helper (first open: state)" in row for row in self.logs))
        real = self.helper.flow.request
        failures = []

        def failing(text):
            if text.startswith('HOST') and len(failures) < 3:
                failures.append(text)
                raise RuntimeError('a failure in the request')
            return real(text)
        self.helper.flow.request = failing
        for _ in range(3):   # more failures than the threads of a name: each used to end one, silently
            self.assertEqual(self.spell('HOST|0|2|Spiel'), '')   # no state: the page says the helper did not take it
        self.assertEqual(sum('the answer to tend failed: RuntimeError: a failure in the request' in row
                             for row in self.logs), 3)
        self.assertIn("phase = 'preparing'", self.spell('HOST|0|2|Spiel'))   # tend is still served
        self.assertTrue(any("netplay: request HOST players=2 drop-in=0 public=0 start=(default) company=(default) "
                            "name='Spiel'" in row for row in self.logs), self.logs[-5:])
        self.assertTrue(fakes.wait_for(lambda: self.started))
        opened = []
        self.helper.open_log_folder = lambda: opened.append(True)
        self.ask('openlog')
        # the answer never waits: the request is handled beside it, so the folder opens a moment after the answer
        self.assertTrue(fakes.wait_for(lambda: opened), 'the page\'s Open log folder never reached the helper')
        self.assertEqual(opened, [True])


try:
    from lupa.luajit21 import LuaRuntime
except ImportError:   # pragma: no cover
    LuaRuntime = None


@unittest.skipUnless(os.name == 'nt' and LuaRuntime, 'named pipes: Windows, with lupa (LuaJIT)')
class PageOverRealPipes(PipeHelperCase):
    """The page's own request code (tools/dev/native_gate_lobby.lua, LuaJIT's real loadfile) against the helper's
    real pipes: what a Steam-started X4 does, without X4. Names outside ASCII and of the longest length arrive whole;
    a request the helper cannot take leaves the page in its error view with the helper's log named, not waiting."""

    def page(self):
        import ctypes
        import test_native_gate_lobby_page as pagetest
        wait = ctypes.windll.kernel32.WaitNamedPipeW
        for name in (*steamplay.LEGACY_NAMES, *steamplay.TEXT_NAMES):   # every name served (the helper just started)
            self.assertTrue(fakes.wait_for(lambda: wait(steamplay.PREFIX + self.prefix + '-' + name, 1)), name)
        lua = LuaRuntime()
        lua.execute('real_loadfile = loadfile\n' + pagetest.STOCK + '\nloadfile = real_loadfile\n'
                    + "X4LAN_CONFIG = {enabled = false, lobby = {pipe = '" + self.prefix + "', netplay = true}}\n")
        lua.execute(pagetest.LOBBY)
        g = lua.globals()
        for _ in range(60):
            g.scripts.onUpdate()
        return g

    def test_host_with_any_name_arrives_whole(self):
        g = self.page()
        got = []
        real = self.helper.handle
        self.helper.handle = lambda text: (got.append(text), real(text))
        self.x4_open[0] = False
        self.release_start.set()
        names = ['Jürgens Spiel für alle ÄÖÜß', 'Ça va? ½ € 漢字 🚀', 'D' * 40, 'ü' * 20]
        for name in names:
            text = f'HOST|1|4|{name}|x4ep1_gamestart_discover|company=own'
            g.X4LAN_LOBBY.request(text)
            self.assertEqual(got[-1], text)
            self.assertEqual(g.X4LAN_LOBBY.answer.phase, 'preparing')
            self.assertTrue(fakes.wait_for(lambda: len(self.started) == len(got)))
            self.assertTrue(fakes.wait_for(lambda: "phase = 'idle'" in self.ask('state')))
        self.assertEqual([text.split('|')[3] for text in self.started], names)

    def test_a_request_the_helper_cannot_take_is_said_on_the_page(self):
        g = self.page()

        def failing(text):
            raise RuntimeError('a failure in the request')
        self.helper.flow.request = failing
        g.X4LAN_LOBBY.request('HOST|0|2|Spiel')
        state = g.X4LAN_LOBBY.state
        self.assertEqual(state.phase, 'error')
        self.assertEqual(state.lines[1], "The mod's helper did not get the request (HOST):")
        self.assertEqual(state.lines[2], 'the helper did not confirm it')
        self.assertIn('press Send report', state.lines[3])   # row 328: never a log file to send, it holds names
        self.assertIsNone(state.lines[4])
        self.assertTrue(any('the answer to tend failed' in row for row in self.logs))

if __name__ == '__main__':
    unittest.main()
