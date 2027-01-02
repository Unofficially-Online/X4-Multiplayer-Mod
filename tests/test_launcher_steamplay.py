"""lockstep.launcher.steamplay: the helper behind "Play in Steam, then Multiplayer". Real named pipes, a fake kit, a fake
session start; the page's Lua under LuaJIT talks to the helper through the pipes as X4 would. No X4 runs here."""
import itertools
import json
import os
import sys
import tempfile
import threading
import time
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / 'src'))
from lockstep.launcher import steamplay  # noqa: E402

try:
    from lupa.luajit21 import LuaRuntime
except ImportError:   # pragma: no cover
    LuaRuntime = None

NUMBER = itertools.count()


def fake_kit(folder):
    (folder / 'overlay').mkdir(parents=True)
    (folder / 'overlay' / 'play-recipe.json').write_text(json.dumps({'players': 2, 'mode': 'coop', 'minutes': 40.0}))
    return folder


class Menu(unittest.TestCase):
    def test_the_menu_extension_goes_into_x4_and_out_again(self):
        with tempfile.TemporaryDirectory() as tmp:
            tmp = Path(tmp)
            source = steamplay.write_menu(tmp / 'steam-menu')
            self.assertEqual(sorted(steamplay.tree(source)), ['content.xml', 'ui.xml', 'ui/config.lua', 'ui/native_gate_lobby.lua'])
            self.assertIn("lobby = {pipe = 'x4mp-playtest', server = true, title = 'Multiplayer (playtest)'}", (source / 'ui/config.lua').read_text())
            self.assertIn('save="false"', (source / 'content.xml').read_text())     # no save depends on the menu
            x4 = tmp / 'X4'
            (x4 / 'extensions' / 'ego_dlc_boron').mkdir(parents=True)
            (x4 / 'extensions' / 'ego_dlc_boron' / 'content.xml').write_text('<content id="ego_dlc_boron" />')
            self.assertTrue(steamplay.install_menu(source, x4))
            self.assertFalse(steamplay.install_menu(source, x4))                    # up to date: nothing written
            (source / 'ui/config.lua').write_text(steamplay.MENU_CONFIG + '-- newer\n')
            self.assertTrue(steamplay.install_menu(source, x4))
            self.assertTrue(steamplay.remove_menu(x4))
            self.assertEqual(sorted(p.name for p in (x4 / 'extensions').iterdir()), ['ego_dlc_boron'])   # nothing else is touched
            self.assertFalse(steamplay.remove_menu(x4))
            other = x4 / 'extensions' / steamplay.MENU_ID
            other.mkdir()
            (other / 'content.xml').write_text('<content id="somebody_elses" />')
            self.assertFalse(steamplay.remove_menu(x4))                             # a folder of that name that is not ours stays
            self.assertTrue(other.is_dir())


class HelperIdle(unittest.TestCase):
    def test_the_idle_refresh_never_turns_a_join_back_to_idle(self):
        """The run loop's idle view (every 3 s, the server's status) and the page's Join on a pipe thread: a Join
        answered while the view is made stays a Join (the check and the change were two steps; the Join went back to
        idle and X4 never closed for it)."""
        with tempfile.TemporaryDirectory() as tmp:
            helper = steamplay.Helper(fake_kit(Path(tmp) / 'kit'), 'snapshot/save_009.xml.gz', prefix='x4mp-test-none',
                                      log=lambda text: None, start=lambda: (0, ''), running=lambda: True)
            view = helper.idle_view

            def joined_meanwhile():
                helper.answer('join')   # the page's Join, answered on a pipe thread while the view is made
                return view()
            helper.idle_view = joined_meanwhile
            helper.refresh_idle()
            self.assertEqual(helper.phase, 'restart')
            self.assertIs(helper.wanted, True)
            self.assertIn('X4 closes now', helper.answer('state'))
            helper.idle_view = view
            helper.server = {'running': True}
            helper.refresh_idle()   # while a Join is under way the view is not touched
            self.assertEqual(helper.phase, 'restart')


@unittest.skipUnless(os.name == 'nt', 'named pipes: Windows')
class Helper(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.kit = fake_kit(Path(self.tmp.name) / 'kit')
        self.prefix = f'x4mp-test-{os.getpid()}-{next(NUMBER)}'
        self.logs, self.starts, self.said = [], [], []
        self.x4_open, self.result = [True], [(0, '')]
        self.say, steamplay.say = steamplay.say, lambda text, error=False: self.said.append((text, error))
        self.helper = steamplay.Helper(self.kit, 'snapshot/save_009.xml.gz', prefix=self.prefix, log=self.logs.append,
                                       start=self.start, running=lambda: self.x4_open[0])
        self.thread = threading.Thread(target=self.helper.run, daemon=True)
        self.thread.start()
        # The helper has only just started: wait until every pipe of it is made (the condition, not a time). The page
        # tries a failed open again at once, so a Join before the helper's -join pipe existed was lost (3 Dec: the page
        # test failed so in full suites on a busy PC: "cannot open ...-join: No such file", the phase stayed idle).
        self.wait(lambda: steamplay.serving(self.prefix, steamplay.Helper.NAMES), seconds=60)

    def tearDown(self):
        steamplay.ask(self.prefix, 'stop', timeout=1)
        self.thread.join(5)
        steamplay.say = self.say
        self.tmp.cleanup()

    def start(self):
        self.starts.append(self.helper.phase)
        return self.result[0]

    def state(self, name='state'):
        text = steamplay.ask(self.prefix, name)
        self.assertIsNotNone(text, 'no helper answered')
        return text

    def wait(self, what, seconds=30):   # the condition; seconds only bound a failure
        end = time.time() + seconds
        while time.time() < end:
            if what():
                return
            time.sleep(0.02)
        self.fail('waited in vain')

    def test_join_restarts_x4_for_the_session(self):
        self.assertIn("phase = 'idle'", self.state())
        self.assertIn("'2 players, coop'", self.state())   # its recipe's 40 minutes are no limit (session.game_minutes)
        self.assertIn("phase = 'restart'", self.state('join'))     # the page quits X4 on this
        self.assertIn("phase = 'restart'", self.state())
        time.sleep(0.5)
        self.assertEqual(self.starts, [])                          # not while the Steam-started X4 is still open
        self.x4_open[0] = False
        self.wait(lambda: self.starts)
        self.assertEqual(self.starts, ['playing'])
        self.wait(lambda: "phase = 'idle'" in self.state())
        self.assertEqual(self.said, [])
        self.assertIn("phase = 'restart'", self.state('join'))     # and again, for the next game
        self.wait(lambda: len(self.starts) == 2)

    def test_a_failed_start_is_shown_and_the_helper_goes_on(self):
        self.x4_open[0], self.result[0] = False, (1, 'X4.exe is not the pinned 9.00 build')
        self.state('join')
        self.wait(lambda: self.said)
        self.assertTrue(self.said[0][1])
        self.assertIn('not the pinned 9.00 build', self.said[0][0])
        self.wait(lambda: "phase = 'idle'" in self.state())

    def test_this_process_is_not_guarded(self):
        self.assertFalse(steamplay.redirection_guarded())          # tests are not started by Windows Installer

    def test_one_helper_at_a_time_and_stop(self):
        import _winapi
        owner = steamplay.first_instance(self.prefix)
        self.assertIsNotNone(owner)
        self.assertIsNone(steamplay.first_instance(self.prefix))   # a second helper sees the first
        _winapi.CloseHandle(owner)
        self.assertTrue(steamplay.stop(self.prefix, wait=3))
        self.thread.join(5)
        self.assertFalse(self.thread.is_alive())
        self.assertIsNone(steamplay.ask(self.prefix, 'state', timeout=0.3))   # nobody answers any more

    def test_a_stop_that_never_answers_ends_the_kits_helpers_by_pid(self):
        hung, ended = threading.Event(), []
        started = time.time()
        self.assertTrue(steamplay.stop_bounded(self.prefix, Path('C:/kit'), wait=0.2,
                                               ask_stop=lambda prefix, wait: hung.wait(30),   # the pipe read never ends
                                               pids=lambda kit: [101, 102], end=ended.append))
        self.assertLess(time.time() - started, 10)                 # the deadline holds: no install waits for ever
        self.assertEqual(ended, [101, 102])
        hung.set()

    def test_a_stop_that_works_ends_nothing_by_pid(self):
        ended = []
        self.assertTrue(steamplay.stop_bounded(self.prefix, Path('C:/kit'), wait=1, ask_stop=lambda prefix, wait: True,
                                               pids=lambda kit: [101], end=ended.append))
        self.assertEqual(ended, [])

    def test_only_this_kits_helper_counts(self):
        import subprocess
        lines = '\n'.join([r'11|"C:\K\python\pythonw.exe" "C:\K\helper.pyw" --quiet',
                           r'12|"C:\Other\pythonw.exe" "C:\Other\helper.pyw"',
                           str(os.getpid()) + r'|"C:\K\python\pythonw.exe" "C:\K\helper.pyw" --remove',
                           r'13|"C:\K\python\pythonw.exe" "C:\K\helper.pyw" --play --first',
                           # 9 Dec: Pythons that only name the helper among their arguments are not the helper
                           r'14|"C:\Users\u\AppData\Local\Programs\Python\python.exe" idle.py -- "C:\K\helper.pyw" --stop',
                           r'15|python.exe -c "import subprocess; subprocess.run([r\"C:\K\helper.pyw\"])"',
                           r'16|C:\K\python\python.exe C:\K\helper.pyw --quiet'])
        original = subprocess.run
        subprocess.run = lambda *a, **k: type('R', (), {'stdout': lines})()
        try:
            self.assertEqual(steamplay.helper_pids(Path('C:/K')), [11, 13, 16])
            self.assertEqual(
                steamplay.other_kit_helpers(Path('C:/K'), is_kit_dir=lambda d: str(d).lower().endswith('other')),
                [(12, r'C:\Other')],
            )
            self.assertEqual(
                steamplay.other_kit_helpers(Path('C:/K'), is_kit_dir=lambda d: False),
                [],
            )
        finally:
            subprocess.run = original

    def test_replace_stale_helper_takes_over_old_or_other_install_only(self):
        logs, stopped = [], []
        kit = Path('D:/Games/X4 Online')
        # Same kit already owns the pipe: fast-path no-op
        self.assertFalse(steamplay.replace_stale_helper(
            kit, steamplay.RELEASE, log=logs.append,
            ask_kit=lambda p: r'd:\games\x4 online',
            stop_fn=lambda *a, **kw: stopped.append((a, kw)),
            other_helpers=lambda k: [(99, r'C:\Old')],
        ))
        self.assertEqual((logs, stopped), ([], []))
        # Non-release identity: never takes over
        self.assertFalse(steamplay.replace_stale_helper(
            kit, steamplay.PLAYTEST, log=logs.append,
            ask_kit=lambda p: None,
            stop_fn=lambda *a, **kw: stopped.append((a, kw)),
        ))
        self.assertEqual(stopped, [])
        # Another install folder owns the release pipe: stops it with include_other_kits=True
        self.assertTrue(steamplay.replace_stale_helper(
            kit, steamplay.RELEASE, log=logs.append,
            ask_kit=lambda p: r'C:\Users\u\AppData\Local\X4 Online',
            stop_fn=lambda *a, **kw: stopped.append((a, kw)),
        ))
        self.assertEqual(len(stopped), 1)
        self.assertTrue(stopped[0][1].get('include_other_kits'))
        self.assertTrue(any('duplicate install detected' in m for m in logs))
        # Older v0.27.x helper (no kit pipe -> ask_kit returns None): stops it too
        logs.clear()
        stopped.clear()
        self.assertTrue(steamplay.replace_stale_helper(
            kit, steamplay.RELEASE, log=logs.append,
            ask_kit=lambda p: None,
            stop_fn=lambda *a, **kw: stopped.append((a, kw)),
            other_helpers=lambda k: [(20116, r'C:\Users\u\AppData\Local\X4 Online')],
        ))
        self.assertEqual(len(stopped), 1)
        self.assertTrue(any('20116' in m for m in logs))

    @unittest.skipUnless(LuaRuntime, 'needs lupa (LuaJIT)')
    def test_the_page_in_a_steam_started_x4(self):
        """native_gate_lobby.lua with lobby.pipe, as the menu extension runs it: no io, no package (protected UI mode)."""
        from test_launcher_lobby import LOBBY, SETUP
        lua = LuaRuntime()
        lua.execute(SETUP + f"\npackage = nil\nquits = 0\nfunction QuitGame() quits = quits + 1 end\n"
                            f"X4LAN_CONFIG = {{enabled = false, lobby = {{pipe = '{self.prefix}', server = true}}}}\n")
        lua.execute(LOBBY)
        g = lua.globals()

        def frames(n):
            for _ in range(n):
                g.scripts.onUpdate()

        frames(1)
        g.menu.submenuHandler('x4lan_lobby')
        rows = [g.drawn[i] for i in range(1, len(g.drawn) + 1)]
        self.assertEqual([r.id for r in rows][6:], ['line', 'x4lan_lobby_join', 'x4lan_lobby_cancel'])
        frames(40)
        self.assertEqual(rows[0].name(), '2 players, coop')
        self.assertTrue(rows[7].selectable())
        rows[7].callback()                                         # Join: the helper sees the open of <pipe>-join
        self.assertEqual(self.helper.phase, 'restart')
        frames(40)
        self.assertIn('X4 closes now', rows[0].name())
        self.assertEqual(g.quits, 0)                               # the page shows why for a moment
        frames(90)
        self.assertEqual(g.quits, 1)
        frames(200)
        self.assertEqual(g.quits, 1)                               # once

    @unittest.skipUnless(LuaRuntime, 'needs lupa (LuaJIT)')
    def test_the_page_says_when_no_helper_runs(self):
        from test_launcher_lobby import LOBBY, SETUP
        lua = LuaRuntime()
        lua.execute(SETUP + "\npackage = nil\nX4LAN_CONFIG = {enabled = false, lobby = {pipe = 'x4mp-test-nobody', server = true}}\n")
        lua.execute(LOBBY)
        g = lua.globals()
        g.scripts.onUpdate()
        g.menu.submenuHandler('x4lan_lobby')
        rows = [g.drawn[i] for i in range(1, len(g.drawn) + 1)]
        for _ in range(40 * 3):
            g.scripts.onUpdate()
        self.assertEqual(rows[0].name(), 'The multiplayer helper is not running.')
        self.assertFalse(rows[7].selectable())


class FixSteam(unittest.TestCase):
    """steamplay.fix_steam (the removal, helper.pyw --fix-steam) with a stand-in Steam setup: Steam is closed when
    something is left, started again afterwards, and the player is told what to clear when it cannot be closed."""

    class Setup:
        def __init__(self, left, running):
            self.left, self.running = left, running

        def undo(self):
            if self.left and self.running[0]:
                return False
            self.left = []
            return True

        def leftovers(self):
            return list(self.left)

    def test_nothing_left_needs_no_steam_shutdown(self):
        calls = []
        done = steamplay.fix_steam('K', setup=self.Setup([], [True]), shutdown=lambda log: calls.append('shut'),
                                   restart=lambda log: calls.append('start'), tell=calls.append)
        self.assertEqual((done, calls), (True, []))

    def test_steam_is_closed_cleaned_and_started_again(self):
        running, calls = [True], []

        def shutdown(log):
            calls.append('shut')
            running[0] = False
            return True
        done = steamplay.fix_steam('K', setup=self.Setup([('c', 'play')], running), shutdown=shutdown,
                                   restart=lambda log: calls.append('start'), tell=calls.append)
        self.assertEqual((done, calls), (True, ['shut', 'start']))

    def test_a_steam_that_does_not_close_is_tried_twice_then_the_player_is_told(self):
        calls, told = [], []
        done = steamplay.fix_steam(Path('K'), setup=self.Setup([('c', 'play')], [True]),
                                   shutdown=lambda log: calls.append('shut') or False,
                                   restart=lambda log: calls.append('start'), tell=told.append)
        self.assertEqual((done, calls), (False, ['shut', 'shut']))
        self.assertEqual(len(told), 1)
        self.assertIn('Launch options', told[0])
        self.assertIn(str(Path('K') / 'python' / 'pythonw.exe'), told[0])
        # a silent removal (msiexec /qn): no message box
        self.assertFalse(steamplay.fix_steam('K', setup=self.Setup([('c', 'play')], [True]), shutdown=lambda log: False,
                                             restart=lambda log: None, tell=None))

    def test_the_removal_log_never_fails(self):
        with tempfile.TemporaryDirectory() as tmp:
            log = steamplay.removal_log(Path(tmp) / 'removal.log')
            log('steam: closed')
            self.assertIn('steam: closed', (Path(tmp) / 'removal.log').read_text(encoding='utf-8'))
            steamplay.removal_log(Path(tmp) / 'missing' / 'x.log')('nothing happens')


class DesktopShortcutCleanup(unittest.TestCase):
    """Non-upgrade uninstall cleanup for the Permanent PlayOnlineDesktop MSI component."""

    class EmptySetup:
        def undo(self):
            return True

        def leftovers(self):
            return []

    def test_remove_desktop_shortcut_removes_only_product_lnk_and_handles_errors(self):
        from unittest import mock
        with tempfile.TemporaryDirectory() as tmp:
            desktop = Path(tmp) / 'Desktop'
            desktop.mkdir()
            ours = desktop / "Silver's Multiplayer Mod.lnk"
            other = desktop / 'Other App.lnk'
            ours.write_bytes(b'lnk')
            other.write_bytes(b'other')
            logs = []
            self.assertTrue(steamplay.remove_desktop_shortcut(steamplay.RELEASE, desktop=desktop, log=logs.append))
            self.assertFalse(ours.exists())
            self.assertTrue(other.is_file())
            self.assertTrue(any('removed desktop shortcut' in line for line in logs))
            # Already absent (e.g. user intentionally deleted it): quiet False, no error
            self.assertFalse(steamplay.remove_desktop_shortcut(steamplay.RELEASE, desktop=desktop, log=logs.append))
            # Directory with the same name is never deleted
            ours.mkdir()
            self.assertFalse(steamplay.remove_desktop_shortcut(steamplay.RELEASE, desktop=desktop, log=logs.append))
            self.assertTrue(ours.is_dir())
            # Broken OneDrive desktop raising OSError is logged and swallowed
            broken = Path(tmp) / 'BrokenOneDrive' / 'Desktop'
            real_is_file = Path.is_file

            def flaky_is_file(self_path):
                if broken in self_path.parents:
                    raise OSError(2, 'The system cannot find the file specified')
                return real_is_file(self_path)

            logs.clear()
            with mock.patch.object(Path, 'is_file', flaky_is_file):
                self.assertFalse(steamplay.remove_desktop_shortcut(steamplay.RELEASE, desktop=broken, log=logs.append))
            self.assertTrue(any('stays:' in line for line in logs))

    def test_uninstall_removes_desktop_shortcut_and_registry_marker_for_release_kit(self):
        with tempfile.TemporaryDirectory() as tmp:
            tmp = Path(tmp)
            kit = tmp / 'kit'
            (kit / 'repo' / '.local').mkdir(parents=True)
            (kit / 'release.json').write_text(json.dumps({'release': 'rk29'}), encoding='utf-8')
            desktop = tmp / 'Desktop'
            desktop.mkdir()
            ours = desktop / "Silver's Multiplayer Mod.lnk"
            other = desktop / 'Keep Me.lnk'
            ours.write_bytes(b'lnk')
            other.write_bytes(b'other')
            lanes = tmp / 'lanes'
            lanes.mkdir()
            cleared, logs = [], []
            steamplay.uninstall(
                kit,
                setup=self.EmptySetup(),
                lanes=lanes,
                shutdown=lambda log: True,
                log=logs.append,
                restart=lambda log: None,
                desktop=desktop,
                clear_registry=lambda log: cleared.append(True),
            )
            self.assertFalse(ours.exists())
            self.assertTrue(other.is_file())
            self.assertEqual(cleared, [True])

    def test_main_calls_uninstall_only_with_uninstall_flag_not_upgrade_remove(self):
        from unittest import mock
        with tempfile.TemporaryDirectory() as tmp:
            kit = Path(tmp) / 'kit'
            (kit / 'repo' / '.local').mkdir(parents=True)
            (kit / 'release.json').write_text(json.dumps({'release': 'rk29'}), encoding='utf-8')
            calls = []
            with mock.patch.object(steamplay.console, 'guard', lambda: None), \
                    mock.patch.object(steamplay, 'stop_bounded', lambda *a, **k: True), \
                    mock.patch.object(steamplay.game, 'known_folders', lambda **k: []), \
                    mock.patch.object(steamplay, 'uninstall', lambda *a, **k: calls.append((a, k))):
                # Upgrade pass (StopHelper): --remove without --uninstall -> must NOT run uninstall()
                self.assertEqual(steamplay.main(kit, argv=['--remove']), 0)
                self.assertEqual(calls, [])
                # Real uninstall pass (UninstallHelper): --remove --uninstall --ui 2 -> MUST run uninstall()
                self.assertEqual(steamplay.main(kit, argv=['--remove', '--uninstall', '--ui', '2']), 0)
                self.assertEqual(len(calls), 1)
                self.assertIsNone(calls[0][1]['tell'])


if __name__ == '__main__':
    unittest.main()
