"""A game view left at a lane's path with no session record naming it (18 Dec, player reports: a capture killed with its
app, its record then deleted by hand: every Host was refused with '<lanes>\\capture already exists; remove it with x4ls
clean'). game.clear_view_path, which create_view runs first: an x4ls view no running X4 holds goes (a row says so); a
held one refuses with the plain still-running line; a folder without the marker and a link are kept and refused with a
line that names the folder. No line names a tool. Synthetic folders and process lists; no X4 runs."""
import os
import sys
import tempfile
import unittest
from pathlib import Path
from unittest import mock

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / 'src'))
from lockstep.launcher import game, proctree, session, steamwhy  # noqa: E402


def make_view(path):
    """What a killed capture leaves: the view folder, its marker, a file and a (here: plain) folder in it."""
    path.mkdir(parents=True)
    (path / game.MARKER).write_text('C:\\game\n')
    (path / 'X4.exe').write_bytes(b'x')
    (path / 'extensions').mkdir()
    return path


class OrphanView(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory()
        self.addCleanup(self.temp.cleanup)
        self.root = Path(self.temp.name)
        self.lanes = self.root / 'lanes'
        self.logs = []

    def assert_plain(self, text):
        self.assertNotIn('x4ls', text)
        self.assertNotIn('clean', text)

    def test_an_orphaned_view_with_no_record_is_removed_with_a_row(self):
        view = make_view(self.lanes / 'capture')
        self.assertTrue(game.clear_view_path(view, self.logs.append, running=[]))
        self.assertFalse(view.exists())
        self.assertIn('removed', self.logs[-1])

    def test_nothing_there_is_nothing_to_do(self):
        self.assertFalse(game.clear_view_path(self.lanes / 'capture', self.logs.append, running=[]))
        self.assertEqual(self.logs, [])

    def test_a_view_a_running_x4_holds_stays_and_refuses_plainly(self):
        view = make_view(self.lanes / 'c1')
        with self.assertRaises(SystemExit) as raised:
            game.clear_view_path(view, self.logs.append, running=[(4242, str(view / 'X4.exe'))])
        self.assertEqual(str(raised.exception), game.STILL_RUNNING)
        self.assertEqual(session.STILL_RUNNING, game.STILL_RUNNING)
        self.assertTrue((view / game.MARKER).is_file())
        self.assert_plain(str(raised.exception))

    def test_an_x4_of_another_folder_does_not_hold_it(self):
        view = make_view(self.lanes / 'c1')
        other = str(self.lanes / 'c12' / 'X4.exe')   # a prefix of the name is not the folder
        self.assertTrue(game.clear_view_path(view, self.logs.append, running=[(4242, other)]))
        self.assertFalse(view.exists())

    def test_a_folder_without_the_marker_is_kept(self):
        folder = self.lanes / 'capture'
        folder.mkdir(parents=True)
        (folder / 'save.xml').write_text('mine')
        with self.assertRaises(SystemExit) as raised:
            game.clear_view_path(folder, self.logs.append, running=[])
        self.assertTrue((folder / 'save.xml').is_file())
        self.assertIn(str(folder), str(raised.exception))
        self.assertIn('do not delete game folders by hand', str(raised.exception))
        self.assert_plain(str(raised.exception))

    @unittest.skipUnless(sys.platform == 'win32', 'NTFS junctions: Windows only')
    def test_a_junction_is_kept_and_its_target_untouched(self):
        import _winapi
        target = make_view(self.root / 'elsewhere')   # even a view behind it: the link is never followed
        self.lanes.mkdir()
        link = self.lanes / 'capture'
        _winapi.CreateJunction(str(target), str(link))
        with self.assertRaises(SystemExit) as raised:
            game.clear_view_path(link, self.logs.append, running=[])
        self.assertTrue(os.path.lexists(link))
        self.assertTrue((target / game.MARKER).is_file())
        self.assertTrue((target / 'X4.exe').is_file())
        self.assertIn('do not delete game folders by hand', str(raised.exception))
        os.rmdir(link)

    def test_create_view_goes_past_an_orphaned_view(self):
        install = self.root / 'game'
        install.mkdir()
        (install / 'X4.exe').write_bytes(b'new')
        view = make_view(self.lanes / 'c2')
        (view / 'stale.txt').write_text('old')
        with mock.patch.object(game, 'x4_executables', return_value=[]):
            game.create_view(install, view, junction=lambda target, link: link.mkdir(), log=self.logs.append)
        self.assertFalse((view / 'stale.txt').exists())
        self.assertEqual((view / 'X4.exe').read_bytes(), b'new')
        self.assertTrue(any('removed' in row for row in self.logs))

    def test_the_hosts_capture_goes_past_an_orphaned_capture_view_with_no_record(self):
        """The reports' case: no session.json, a capture view left: the capture reaches making its view."""
        state = self.root / 'x4ls'
        state.mkdir()
        view = make_view(self.lanes / 'capture')
        made = []

        def create(install, at, **kw):
            made.append(Path(at))
            raise SystemExit('made')

        with mock.patch.object(session, 'x4_running', return_value=False), \
                mock.patch.object(session.steam, 'status', return_value=(True, '')), \
                mock.patch.object(session.game, 'verify_exe'), \
                mock.patch.object(session.game, 'x4_executables', return_value=[]), \
                mock.patch.object(session.game, 'create_view', create), \
                mock.patch.object(proctree, 'snapshot', return_value={}), \
                mock.patch.object(session, 'restore_steam_fix', create=True):
            with self.assertRaisesRegex(SystemExit, 'made'):
                session.capture_once(self.root / 'out.xml.gz', 'x4ep1_gamestart_discover', str(self.root / 'game'),
                                     str(self.lanes), 60, str(self.root / 'runs'), str(state), self.logs.append, 1,
                                     False, str(self.root / 'overlay'), False, None, False)
        self.assertEqual(made, [view])
        self.assertFalse(view.exists())
        self.assertTrue(any('removed' in row for row in self.logs))

    def test_locked_unheld_capture_view_falls_back_to_sibling_lane(self):
        """Wine/CrossOver: an unheld leftover capture view whose DLL unlink raises PermissionError
        falls back to a fresh capture-<pid> sibling lane instead of permanently blocking Host."""
        state = self.root / 'x4ls'
        state.mkdir()
        view = make_view(self.lanes / 'capture')
        made = []

        def create(install, at, **kw):
            made.append(Path(at))
            raise SystemExit('made')

        with mock.patch.object(session, 'x4_running', return_value=False), \
                mock.patch.object(session.steam, 'status', return_value=(True, '')), \
                mock.patch.object(session.game, 'verify_exe'), \
                mock.patch.object(session.game, 'x4_executables', return_value=[]), \
                mock.patch.object(session.game, 'remove_view', side_effect=PermissionError(13, 'Access denied')), \
                mock.patch.object(session.game, 'create_view', create), \
                mock.patch.object(proctree, 'snapshot', return_value={}), \
                mock.patch.object(session, 'restore_steam_fix', create=True):
            with self.assertRaisesRegex(SystemExit, 'made'):
                session.capture_once(self.root / 'out.xml.gz', 'x4ep1_gamestart_discover', str(self.root / 'game'),
                                     str(self.lanes), 60, str(self.root / 'runs'), str(state), self.logs.append, 1,
                                     False, str(self.root / 'overlay'), False, None, False)
        self.assertEqual(len(made), 1)
        self.assertTrue(made[0].name.startswith(f'capture-{os.getpid()}'))
        self.assertTrue(any('using' in row for row in self.logs))

    def capture_that_ends(self, code, log_text, note='', box=None):
        """The launcher's lines of a capture whose X4 (a stand-in) writes log_text and the note and ends with code."""
        state, home = self.root / 'x4ls', self.root / 'profile'
        state.mkdir()
        home.mkdir()

        class X4:
            pid = 4

            def __init__(self, *args, **kwargs):
                (home / 'x4ls-capture.log').write_text(log_text)
                if note:
                    (home / 'x4lan-crash.txt').write_text(note)

            def poll(self):
                return code

            def wait(self, timeout=None):
                return code

        for where, name, stand_in in (
                (session, 'x4_running', lambda: False), (session.steam, 'status', lambda: (True, '')),
                (session.steam, 'client_environment', dict), (session.game, 'verify_exe', mock.DEFAULT),
                (session.game, 'x4_executables', list), (session.game, 'installed_dlcs', lambda *args: {}),
                (session.game, 'dlc_ids', lambda *args: []),
                (session.game, 'create_view', lambda install, at, **kw: make_view(Path(at))),
                (session.game, 'remove_view', mock.Mock(side_effect=PermissionError(13, 'Access denied'))),
                (session.extension, 'compose', mock.DEFAULT), (session.profile, 'prepare', mock.DEFAULT),
                (session.profile, 'profile_dir', lambda *args, **kw: home), (session, 'client_command', lambda *args: ['X4', 'log']),
                (session, 'release_beside', mock.DEFAULT), (session, 'head_shake_view', mock.DEFAULT),
                (session, 'no_activate_startup', lambda: None), (session, 'yield_focus', mock.DEFAULT),
                (session, 'kill', mock.DEFAULT), (session.subprocess, 'Popen', X4), (session.time, 'sleep', mock.DEFAULT),
                (steamwhy, 'box', lambda pid: box), (steamwhy, 'facts', lambda: None),
                (proctree, 'snapshot', dict)):
            patch = mock.patch.object(where, name, stand_in)
            patch.start()
            self.addCleanup(patch.stop)
        outcome = session.capture_once(
            self.root / 'out.xml.gz', 'x4ep1_gamestart_discover', str(self.root / 'game'), str(self.lanes), 60,
            str(self.root / 'runs'), str(state), self.logs.append, 1, False, str(self.root / 'overlay'), False, None, False)
        self.assertEqual(outcome, 'failed')
        return [row for row in self.logs if row.startswith('the first save was not made: ')]

    def test_a_capture_x4_that_ends_by_itself_is_named_as_the_reason(self):
        """28 Dec, a Mac that hosted: its capture X4 ended after a minute and only the folder left behind was named."""
        said = self.capture_that_ends(0xC0000005, '[General] 0.00 start\n[General] 0.00 loading galaxy\n')
        self.assertEqual(len(said), 1, self.logs)
        self.assertIn('an access violation', said[0])
        self.assertIn('its log ends with: [General] 0.00 loading galaxy', said[0])
        self.assertTrue(any('capture view kept for later cleanup' in row for row in self.logs))

    def test_a_capture_x4_at_its_own_steam_box_ends_at_once_with_the_reason(self):
        """28 Dec: it stood there for 107 s, and the page said only that the save was waited for."""
        said = self.capture_that_ends(None, '', box='Steam client is required, please start the Steam client and try again.')
        self.assertEqual(len(said), 1, self.logs)
        self.assertIn('X4 does not reach Steam: Steam is open, but it does not answer X4. Close Steam completely', said[0])
        self.assertTrue(any('its own box "X4 - Startup error": Steam client is required' in row for row in self.logs))

    def test_another_box_ends_no_capture_but_is_the_reason_when_x4_ends(self):
        said = self.capture_that_ends(1, '', box='Your graphics card has no Vulkan driver.')
        self.assertIn('X4 says: "Your graphics card has no Vulkan driver."', said[0])

    def test_a_capture_the_script_ended_names_the_scripts_own_row(self):
        said = self.capture_that_ends(None, '[=ERROR=] 9.10 NATIVE_SNAPSHOT ERROR no player ship\n[General] 9.20 more\n')
        self.assertEqual(said, ['the first save was not made: X4 wrote: [=ERROR=] 9.10 NATIVE_SNAPSHOT ERROR no player ship'])

    def test_remove_view_clears_readonly_file(self):
        import stat
        view = make_view(self.lanes / 'ro')
        ro = view / 'avcodec_64-55.dll'
        ro.write_bytes(b'dll')
        os.chmod(ro, stat.S_IREAD)
        game.remove_view(view)
        self.assertFalse(view.exists())


if __name__ == '__main__':
    unittest.main()
