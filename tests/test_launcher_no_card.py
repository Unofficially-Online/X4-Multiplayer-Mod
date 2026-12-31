"""A server without a graphics card (src/lockstep/launcher/nocard.py): our two libraries go into the server's own view, never
into X4's folder. Synthetic folders: no X4, no real library."""
import os
import sys
import tempfile
import unittest
from pathlib import Path
from unittest import mock

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / 'src'))
from lockstep.launcher import game, nocard  # noqa: E402


class NoCard(unittest.TestCase):
    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.root = Path(folder.name)
        self.kit, self.x4 = self.root / 'kit', self.root / 'x4'
        self.x4.mkdir()
        (self.x4 / 'X4.exe').write_bytes(b'MZ x4')

    def carry(self):
        folder = self.kit / nocard.FOLDER
        folder.mkdir(parents=True)
        for name in (nocard.VULKAN, nocard.PADS):
            (folder / name).write_bytes(b'MZ ours ' + name.encode())
        return folder

    def system(self, *names):
        folder = self.root / 'System32'
        folder.mkdir()
        for name in names:
            (folder / name).write_bytes(b'MZ windows')
        return folder

    def test_the_players_kit_carries_none_and_nothing_changes(self):
        environ = {'A': '1', 'WINEDLLOVERRIDES': 'winmm=n'}
        self.assertFalse(nocard.use(environ, self.kit, in_wine=True))
        self.assertEqual(environ, {'A': '1', 'WINEDLLOVERRIDES': 'winmm=n'})
        self.assertEqual(nocard.lay(self.x4, environ), ())
        self.assertEqual([p.name for p in self.x4.iterdir()], ['X4.exe'])

    def test_one_of_the_two_alone_is_none(self):
        (self.carry() / nocard.PADS).unlink()
        self.assertFalse(nocard.use({}, self.kit, in_wine=False))

    def test_the_card_when_the_person_wants_it(self):
        self.carry()
        environ = {nocard.ENV: 'left over'}
        self.assertFalse(nocard.use(environ, self.kit, card=True, in_wine=False))
        self.assertEqual(environ, {})

    def test_windows_needs_no_word_and_wine_hears_one(self):
        folder = self.carry()
        windows, wine = {}, {'WINEDLLOVERRIDES': 'winmm=n;vulkan-1=b;d3d11=n'}
        self.assertTrue(nocard.use(windows, self.kit, in_wine=False) and nocard.use(wine, self.kit, in_wine=True))
        self.assertEqual(windows, {nocard.ENV: str(folder)})
        self.assertEqual(wine, {nocard.ENV: str(folder), 'WINEDLLOVERRIDES': 'winmm=n;d3d11=n;vulkan-1=n,b'})

    def test_x4s_own_file_behind_a_second_name_stays_as_it_is(self):
        folder, view = self.carry(), self.root / 'view'
        view.mkdir()
        (self.x4 / nocard.VULKAN).write_bytes(b'MZ the shop\'s')
        os.link(self.x4 / nocard.VULKAN, view / nocard.VULKAN)
        names = nocard.lay(view, {nocard.ENV: str(folder)}, system=self.system())
        self.assertEqual(names, (nocard.VULKAN, nocard.PADS))
        self.assertEqual((self.x4 / nocard.VULKAN).read_bytes(), b'MZ the shop\'s')
        self.assertEqual((view / nocard.VULKAN).read_bytes(), (folder / nocard.VULKAN).read_bytes())

    def test_a_windows_with_pads_keeps_its_own(self):
        folder, view = self.carry(), self.root / 'view'
        view.mkdir()
        self.assertEqual(nocard.lay(view, {nocard.ENV: str(folder)}, system=self.system(nocard.PADS)), (nocard.VULKAN,))
        self.assertFalse((view / nocard.PADS).exists())

    def test_a_view_gets_them_and_x4s_folder_does_not(self):
        folder, said = self.carry(), []
        for environ, there in (({}, False), ({nocard.ENV: str(folder), 'SystemRoot': str(self.root / 'none')}, True)):
            with mock.patch.dict(os.environ, environ):
                if not there:
                    os.environ.pop(nocard.ENV, None)
                view = game.create_view(self.x4, self.root / f'view-{there}', junction=lambda a, b: None, log=said.append)
            self.assertEqual((view / nocard.VULKAN).is_file(), there)
            self.assertEqual((view / 'X4.exe').read_bytes(), b'MZ x4')
        self.assertEqual([p.name for p in self.x4.iterdir()], ['X4.exe'])
        self.assertEqual(len(said), 1)
        self.assertIn('draws nothing', said[0])


if __name__ == '__main__':
    unittest.main()
