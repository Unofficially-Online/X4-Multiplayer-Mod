"""host-fast (18 Dec): hosting without the restart and without the load-and-save wait. Synthetic tests (fake
processes, fake clocks, temporary folders); no X4 runs."""
import io
import json
import os
import sys
import time
import unittest
from pathlib import Path
from unittest import mock

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / 'src'))
sys.path.insert(0, str(Path(__file__).resolve().parent))
from lockstep.launcher import extension, nethost, netkit, netlobby, netprep, newsession  # noqa: E402
import netplay_fakes as fakes  # noqa: E402
import test_launcher_netkit as tnk  # noqa: E402


class OneOrder(unittest.TestCase):
    def test_every_session_loads_after_the_dlcs_by_default(self):
        with mock.patch.dict(os.environ, {extension.ONE_ORDER_ENV: ''}):
            os.environ.pop(extension.ONE_ORDER_ENV)
            self.assertTrue(extension.one_order())
            self.assertEqual(extension.content_text(mod_ids=[]), extension.CONTENT_STORY)
            self.assertIn('<dependency id="a_mod" optional="true" />', extension.content_text(mod_ids=['a_mod']))
            self.assertIn('ego_dlc_split', extension.content_text(mod_ids=['a_mod']))
        with mock.patch.dict(os.environ, {extension.ONE_ORDER_ENV: '0'}):   # the switch off: as before
            self.assertEqual(extension.content_text(mod_ids=[]), extension.CONTENT)
            self.assertEqual(extension.content_text(True, mod_ids=[]), extension.CONTENT_STORY)

    def test_the_load_order_no_longer_refuses_in_place(self):
        folder = fakes.Folder()
        self.addCleanup(folder.cleanup)
        story = folder.path / 'story'
        (story / 'md').mkdir(parents=True)
        (story / extension.STORY_MD).write_text('<mdscript/>')
        plain = folder.path / 'plain'
        plain.mkdir()
        page = netlobby.LobbyGame.__new__(netlobby.LobbyGame)
        page.start_files, page.seed = set(), 7
        for runs_story, overlay in ((False, story), (True, plain)):
            page.story = runs_story
            with mock.patch.dict(os.environ, {extension.ONE_ORDER_ENV: '1'}):
                self.assertIsNone(page.refusal(overlay, 7))
            with mock.patch.dict(os.environ, {extension.ONE_ORDER_ENV: '0'}):
                self.assertIn('load', page.refusal(overlay, 7))


class KeepOpen(unittest.TestCase):
    def test_retry_alone_only_after_the_capture_x4_started(self):
        error = netkit.KitError('no X4 known')
        self.assertTrue(netkit.retry_alone(error, {}))           # not said: as before
        error.capture_started = False
        self.assertFalse(netkit.retry_alone(error, {}))          # refused before its X4: X4 closed changes nothing
        self.assertTrue(netkit.retry_alone(error, {netkit.KEEP_OPEN_ENV: '0'}))
        error.capture_started = True
        self.assertTrue(netkit.retry_alone(error, {}))

    def popen(self, lines, code=1):
        class Proc:
            def __init__(self, command, **kwargs):
                self.stdout = io.StringIO(''.join(line + '\n' for line in lines))
                self.returncode = code

            def wait(self):
                return self.returncode

            def poll(self):
                return self.returncode
        return Proc

    def test_make_session_says_whether_its_capture_started(self):
        folder = fakes.Folder()
        self.addCleanup(folder.cleanup)
        kit = netkit.Kit(fakes.release_kit(folder.path / 'kit'))
        logs = []
        with self.assertRaises(netkit.KitError) as caught:
            netkit.make_session(kit, 2, log=logs.append, popen=self.popen(['slot 2: start x (class b): MD refused']))
        self.assertFalse(caught.exception.capture_started)
        self.assertTrue(any(line.startswith('host: capture failed') and 'never started' in line for line in logs))
        with self.assertRaises(netkit.KitError) as caught:
            netkit.make_session(kit, 2, log=logs.append, popen=self.popen(['capture client pid 9: starting x', 'gone']))
        self.assertTrue(caught.exception.capture_started)
        self.assertTrue(netkit.retry_alone(caught.exception, {}))

    def test_an_error_of_our_own_files_behind_the_save_is_not_tried_again(self):
        """28 Dec: a PC made one game three times in nine minutes, each time ending at the same line of our own script; the
        friend waited all the while."""
        folder = fakes.Folder()
        self.addCleanup(folder.cleanup)
        kit = netkit.Kit(fakes.release_kit(folder.path / 'kit'))
        logs = []
        with self.assertRaises(netkit.KitError) as caught:
            netkit.make_session(kit, 2, log=logs.append, popen=self.popen([
                'capture client pid 9: starting x', 'saved: session-save.xml.gz',
                "build_play_overlay.py: error: 'cp932' codec can't decode byte 0x94 in position 1115970",
                f'{newsession.OVERLAY_REFUSED} (1)']))
        self.assertFalse(netkit.retry_alone(caught.exception, {}))
        self.assertIn("'cp932' codec can't decode byte", str(caught.exception))   # the page says what it was
        self.assertTrue(any('our own files for the game were not' in line for line in logs), logs)

    def test_the_lobby_keeps_x4_open_after_a_refusal_before_the_capture(self):
        lobby_test = __import__('test_launcher_netlobby')
        case = None
        for name in dir(lobby_test):
            klass = getattr(lobby_test, name)
            if isinstance(klass, type) and issubclass(klass, unittest.TestCase) and \
                    hasattr(klass, 'test_host_session_from_the_cache_or_made_beside_the_page'):
                case = klass('test_host_session_from_the_cache_or_made_beside_the_page')
        self.assertIsNotNone(case)
        case.setUp()
        self.addCleanup(case.tearDown)
        tried = []

        def make(kit, players, mode, base_start, progress, log, cancelled, beside=False, **kwargs):
            tried.append(beside)
            raise error
        error = netkit.KitError('The session could not be made: slot 2: start x (class b)')
        error.capture_started = False
        case.game.x4_open = True
        with mock.patch.object(netlobby.netkit, 'cached_session', lambda *args, **kwargs: None), \
                mock.patch.object(netlobby.netkit, 'make_session', make), \
                mock.patch.object(netlobby.netkit, 'beside_fits', lambda **kwargs: True), \
                mock.patch.dict(os.environ, {netkit.KEEP_OPEN_ENV: '1'}):
            with self.assertRaises(netkit.KitError):
                case.backend.host_session(2, None, None)
            # the same behind its save, when our own files fail
            error = netkit.KitError('The session could not be made: the play overlay was refused (1)')
            error.own_files = True
            with self.assertRaises(netkit.KitError):
                case.backend.host_session(2, None, None)
        self.assertEqual((tried, case.game.held), ([True, True], 0))   # tried beside only; X4 never held (no restart)


class Cache(unittest.TestCase):
    def setUp(self):
        self.folder = fakes.Folder()
        self.kit = netkit.Kit(fakes.release_kit(self.folder.path / 'kit'))

    def tearDown(self):
        self.folder.cleanup()

    popen = tnk.HostSessions.popen

    def test_bounded_to_the_newest_and_the_miss_line(self):
        self.kit.sessions.mkdir(parents=True, exist_ok=True)
        now = time.time()
        for k in range(8):
            path = self.kit.sessions / f'host-start{k}-2p-coop-abcd1234-n'
            path.mkdir()
            os.utime(path, (now - 100 * k, now - 100 * k))
        (self.kit.sessions / 'continue-x').mkdir()
        logs = []
        removed = netkit.prune_sessions(self.kit, keep_also=('host-start7-2p-coop-abcd1234-n',), log=logs.append, keep=6)
        self.assertEqual(removed, ['host-start6-2p-coop-abcd1234-n'])
        self.assertTrue((self.kit.sessions / 'continue-x').is_dir())   # only host sessions are bounded
        self.assertTrue(logs[0].startswith('host: kept sessions bounded to the newest 6'))
        self.assertEqual(netkit.keep_sessions({}), 6)
        self.assertEqual(netkit.keep_sessions({netkit.KEEP_SESSIONS_ENV: '2'}), 2)
        self.assertIn('about 180 seconds', netkit.miss_text(self.kit))   # none made here yet: the typical capture
        netkit.note_capture_seconds(self.kit, 161.4)
        self.assertIn('about 160 seconds', netkit.miss_text(self.kit))
        self.assertIn('later starts of the same game are instant', netkit.miss_text(self.kit))

    def test_a_kept_session_with_other_dlcs_is_made_again(self):
        logs = []
        made = netkit.make_session(self.kit, 2, log=logs.append, popen=self.popen([]))
        self.assertTrue(any(line.startswith('host: capture ') for line in logs))
        self.assertIsNotNone(netkit.cached_session(self.kit, 2))
        with mock.patch.object(netkit, 'dlc_differs', lambda snapshot, install: False):
            self.assertIsNotNone(netkit.cached_session(self.kit, 2, install='X4'))
        with mock.patch.object(netkit, 'dlc_differs', lambda snapshot, install: True):
            self.assertIsNone(netkit.cached_session(self.kit, 2, install='X4', log=logs.append))
        self.assertTrue(any('made again' in line for line in logs))
        self.assertTrue(Path(made.overlay).is_dir())


class PrepareLast(unittest.TestCase):
    def setUp(self):
        self.folder = fakes.Folder()
        self.kit = netkit.Kit(fakes.release_kit(self.folder.path / 'kit'))

    def tearDown(self):
        self.folder.cleanup()

    def test_the_target_is_the_last_hosted_game(self):
        self.assertFalse(netprep.prepare_on({}))
        self.assertTrue(netprep.prepare_on({netprep.PREPARE_ENV: '1'}))
        self.assertFalse(netprep.prepare_on({netprep.PREPARE_ENV: '0'}))
        self.assertEqual(netprep.target(self.kit), (2, 'coop', netkit.HOST_SESSION_START, (), False))
        netprep.note_hosted(self.kit, 3, 'factions', 'x4ep1_gamestart_split2', (3,), True)
        self.assertEqual(netprep.target(self.kit), (3, 'factions', 'x4ep1_gamestart_split2', (3,), True))
        self.assertEqual(netprep.key(self.kit),
                         netkit.host_session_key(self.kit, 3, 'factions', 'x4ep1_gamestart_split2', (3,)))
        with mock.patch.dict(os.environ, {netkit.PLAYERS_START_ENV: 'galaxy=x4ep1_gamestart_terran1'}):
            netprep.note_hosted(self.kit, 2, 'coop', 'galaxy', (), None)   # a galaxy start's pair: not noted
        self.assertEqual(netprep.target(self.kit)[2], 'x4ep1_gamestart_split2')
        netprep.note_hosted(object(), 2, 'coop', 'x', (), None)   # a kit without sessions: never raises

    def test_the_preparer_makes_the_last_hosted_game(self):
        netprep.note_hosted(self.kit, 3, 'factions', 'x4ep1_gamestart_split2', (), True)
        asked = []

        def make(kit, players, mode, start, progress, log, cancelled, beside=False, background=False, story=None,
                 open_slots=()):
            asked.append((players, mode, start, beside, background, story, tuple(open_slots)))
            raise netkit.KitError('stand-in')
        preparer = netprep.Preparer(self.kit, log=lambda text: None, make=make, fits=lambda: True, announce_s=0)
        preparer.run()
        self.assertEqual(asked, [(3, 'factions', 'x4ep1_gamestart_split2', True, True, True, ())])


class Rows(unittest.TestCase):
    def test_ms_since_with_a_fake_clock(self):
        self.assertEqual(nethost.ms_since(100.0, clock=lambda: 101.2346), 1235)
        self.assertEqual(nethost.ms_since(100.0, clock=lambda: 99.0), 0)


if __name__ == '__main__':
    unittest.main()
