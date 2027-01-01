"""Game views another session holds (5 Dec, x4ls server proof: a second joiner's lobby on lane 2 removed the view of the
first joiner's live hot join, which had taken c2 for slot 2): hot-join views are hj<slot>, a running X4's view is never
removed by a lobby, and a lobby lane whose profile a running X4 holds is not chosen. Temporary folders only; no X4."""
import os
import shutil
import sys
import tempfile
import unittest
from pathlib import Path
from unittest import mock

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / 'src'))
from lockstep.launcher import game, lobby, profile, session  # noqa: E402


def fake_view(path):
    path.mkdir(parents=True)
    (path / game.MARKER).write_text('game')
    (path / 'note.txt').write_text('x')
    return path


class ViewGuard(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.root = Path(self.tmp.name)

    def tearDown(self):
        self.tmp.cleanup()

    def test_a_hot_join_never_takes_a_lobby_lanes_view(self):
        lanes = self.root / 'lanes'
        self.assertEqual(session.join_view(lanes, 2), lanes / 'hj2')              # hot join (no arm time)
        self.assertEqual(session.join_view(lanes, 2, arm_at=1796480419), lanes / 'c2')   # loads with the others

    def test_the_x4_running_from_a_view_holds_it(self):
        view = self.root / 'lanes' / 'c2'
        running = [(11, str(view / 'X4.exe')), (12, str(self.root / 'lanes' / 'c20' / 'X4.exe')), (13, 'C:/other/X4.exe')]
        self.assertEqual(game.view_holders(view, running), [11])
        self.assertEqual(game.view_holders(self.root / 'lanes' / 'c3', running), [])

    def test_a_held_view_stays_and_a_free_one_goes(self):
        held, free = fake_view(self.root / 'lanes' / 'c2'), fake_view(self.root / 'lanes' / 'c3')
        running = [(11, str(held / 'X4.exe'))]
        said = []
        self.assertFalse(game.remove_view_unless_held(held, said.append, running))
        self.assertTrue((held / 'note.txt').is_file())
        self.assertIn('in use by a running X4 (pid 11)', said[0])
        self.assertTrue(game.remove_view_unless_held(free, said.append, running))
        self.assertFalse(free.exists())

    @unittest.skipUnless(os.name == 'nt', 'only Windows keeps a loaded library from being deleted')
    def test_a_view_goes_while_the_x4_of_another_view_has_the_same_files_loaded(self):
        # 28 Dec, two X4 from one folder on one PC: the second one's launcher fell over a library the first one had loaded
        import _ctypes
        lanes, install = self.root / 'lanes', self.root / 'game'
        install.mkdir()
        shutil.copyfile(_ctypes.__file__, install / 'codec.dll')
        view = fake_view(lanes / 'c2')
        os.link(install / 'codec.dll', view / 'codec.dll')
        os.link(install / 'codec.dll', self.root / 'second-name.dll')
        loaded = _ctypes.LoadLibrary(str(install / 'codec.dll'))
        try:
            try:
                (self.root / 'second-name.dll').unlink()
            except PermissionError:
                pass
            else:   # a Windows 11 of 2026 (10.0.26300): a loaded file's second name goes, so there is nothing to set aside
                with mock.patch.object(game, 'x4_executables', return_value=[(12, str(install / 'X4.exe'))]):
                    game.remove_view(view)
                self.assertFalse(view.exists())
                self.assertTrue((install / 'codec.dll').is_file())
                self.skipTest("this Windows lets a loaded library's second name be deleted: the view goes, and nothing can hold it")
            for running in ([], [(11, str(view / 'X4.exe')), (12, str(install / 'X4.exe'))]):   # nobody else, or this view's own X4
                with mock.patch.object(game, 'x4_executables', return_value=running), self.assertRaises(PermissionError):
                    game.remove_view(view)
                self.assertTrue((view / game.MARKER).is_file() and (view / 'codec.dll').is_file())
            with mock.patch.object(game, 'x4_executables', return_value=[(12, str(install / 'X4.exe'))]):
                game.remove_view(view)
            self.assertFalse(view.exists())
            self.assertEqual(len(list((lanes / game.HELD).iterdir())), 1)
        finally:
            _ctypes.FreeLibrary(loaded)
        self.assertTrue((install / 'codec.dll').is_file())   # X4's own file has only lost a link
        (install / 'extensions').mkdir()
        game.create_view(install, lanes / 'c2', log=lambda *_: None)   # the next game empties the folder
        self.assertFalse((lanes / game.HELD).exists())
        self.assertTrue((lanes / 'c2' / 'codec.dll').is_file())

    def test_a_lane_whose_profile_a_running_x4_holds_is_not_chosen(self):
        state, lanes = self.root / 'state', self.root / 'lanes'
        state.mkdir()
        with mock.patch.object(profile, 'running_profiles', return_value={profile.PROFILES[0]: 4242}):
            self.assertEqual(lobby.free_lane(state, lanes, log=lambda *_: None), 2)
        with mock.patch.object(profile, 'running_profiles', return_value={}):
            self.assertEqual(lobby.free_lane(state, lanes, log=lambda *_: None), 1)


if __name__ == '__main__':
    unittest.main()
