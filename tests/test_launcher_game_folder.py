"""Where X4 Online finds X4 (launcher game.locate): Steam's libraries first, then the folder the player chose in the
status window ("Choose the X4 folder"), kept in the launcher's settings file. Synthetic folders only: no Steam, no X4."""
import json
import sys
import tempfile
import unittest
from pathlib import Path
from unittest import mock

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / 'src'))
from lockstep.launcher import game  # noqa: E402


class GameFolderTests(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.root = Path(self.tmp.name)
        self.local = self.root / 'kit' / 'repo' / '.local'
        self.nosteam = self.root / 'nosteam'   # no libraryfolders.vdf: as a PC without Steam

    def tearDown(self):
        self.tmp.cleanup()

    def steam_with_x4(self):
        steam = self.root / 'Steam'
        (steam / 'steamapps').mkdir(parents=True)
        (steam / 'steamapps' / 'libraryfolders.vdf').write_text('"libraryfolders"\n{\n "0"\n {\n  "path" "%s"\n }\n}\n'
                                                                % str(steam).replace('\\', '\\\\'))
        (steam / 'steamapps' / f'appmanifest_{game.APP_ID}.acf').write_text('"AppState" {}')
        x4 = steam / 'steamapps' / 'common' / 'X4 Foundations'
        x4.mkdir(parents=True)
        (x4 / 'X4.exe').write_bytes(b'MZ')
        return steam, x4

    def x4_folder(self, name='Copy of X4'):
        folder = self.root / name
        folder.mkdir(parents=True)
        (folder / 'X4.exe').write_bytes(b'MZ')
        return folder

    def test_steam_first_then_the_chosen_folder(self):
        chosen = self.x4_folder()
        game.write_settings({'game': str(chosen)}, self.local)
        steam, x4 = self.steam_with_x4()
        self.assertEqual(game.locate(steam=steam, local=self.local), (x4, 'steam'))
        self.assertEqual(game.locate(steam=self.nosteam, local=self.local), (chosen, 'chosen'))
        self.assertEqual(game.find_install(steam=self.nosteam, local=self.local), chosen)

    def test_nothing_found_in_plain_words(self):
        with self.assertRaises(game.NotFound) as caught:
            game.locate(steam=self.nosteam, local=self.local)
        self.assertEqual(caught.exception.kind, 'none')
        self.assertIsInstance(caught.exception, SystemExit)   # every caller that stopped on a missing X4 still does
        self.assertIn('could not find X4: Foundations on this PC', str(caught.exception))
        self.assertNotIn('--game', str(caught.exception))

    def test_a_chosen_folder_that_went_is_said(self):
        chosen = self.x4_folder()
        game.write_settings({'game': str(chosen), 'other': 1}, self.local)
        (chosen / 'X4.exe').unlink()
        with self.assertRaises(game.NotFound) as caught:
            game.locate(steam=self.nosteam, local=self.local)
        self.assertEqual((caught.exception.kind, caught.exception.folder), ('gone', chosen))

    def test_a_broken_settings_file_is_no_choice(self):
        self.local.mkdir(parents=True)
        game.settings_path(self.local).write_text('{not json')
        self.assertIsNone(game.chosen_folder(self.local))
        game.settings_path(self.local).write_text('[1]')
        self.assertIsNone(game.chosen_folder(self.local))

    def test_a_folder_is_checked_for_x4_and_its_build(self):
        empty = self.root / 'Empty'
        empty.mkdir()
        folder, why = game.check_folder(empty)
        self.assertIsNone(folder)
        self.assertIn('There is no X4.exe in', why)
        x4 = self.x4_folder('Library/steamapps/common/X4 Foundations')
        folder, why = game.check_folder(x4)   # an X4.exe of no build X4 Online plays (2 bytes)
        self.assertIsNone(folder)
        self.assertIn("a version Silver's Multiplayer Mod does not know", why)
        self.assertIn(f"build {game.PLAYED['number']}", why)
        with mock.patch.object(game, 'exe_build', return_value=game.BUILDS[0]):
            folder, why = game.check_folder(x4)
            self.assertIsNone(folder)
            self.assertIn('please update X4 in Steam', why)
        with mock.patch.object(game, 'exe_build', return_value=game.PLAYED):
            for picked in (x4, self.root / 'Library', self.root / 'Library' / 'steamapps', x4.parent):
                self.assertEqual(game.check_folder(picked), (x4, None), picked)

    def test_the_choice_from_the_window_is_kept_or_refused(self):
        choice = self.local / 'x4ls' / game.CHOICE_NAME
        self.assertEqual(game.take_choice(self.local), (None, None))   # none written
        choice.parent.mkdir(parents=True)
        choice.write_text(json.dumps({'folder': str(self.root / 'nowhere')}))
        folder, why = game.take_choice(self.local)
        self.assertIsNone(folder)
        self.assertIn('There is no X4.exe', why)
        self.assertFalse(choice.exists())                  # a refused choice is asked for again
        self.assertIsNone(game.chosen_folder(self.local))
        x4 = self.x4_folder()
        choice.write_text(json.dumps({'folder': str(x4)}))
        with mock.patch.object(game, 'exe_build', return_value=game.PLAYED):
            self.assertEqual(game.take_choice(self.local), (x4, None))
        self.assertEqual(game.chosen_folder(self.local), x4)
        self.assertFalse(choice.exists())

    def test_one_x4_is_played_and_every_other_is_refused_in_words(self):
        self.assertEqual(game.PLAYED['number'], 634655)
        self.assertEqual(game.LEGACY_BUILD, 'x4-611726')   # what a launcher that names no build ran
        exe = self.root / 'X4.exe'

        def linked(at):   # a PE header with that link time
            exe.write_bytes(b'MZ'.ljust(0x3c, b'\0') + (0x40).to_bytes(4, 'little') + b'PE\0\0\x64\x86\1\0' + at.to_bytes(4, 'little'))
            return exe
        old, new, unknown = 'please update X4 in Steam', 'please install the newest version of the mod', 'does not know'
        self.assertIsNone(game.refusal(exe, game.PLAYED))
        self.assertIn(old, game.refusal(exe, game.BUILDS[0]))
        self.assertIn(old, game.refusal(linked(game.BUILDS[0]['timestamp'] - 1), None))
        self.assertIn(new, game.refusal(linked(game.PLAYED['timestamp'] + 1), None))
        exe.write_bytes(b'MZ')
        self.assertIn(unknown, game.refusal(exe, None))
        self.assertIn(unknown, game.refusal(self.root / 'none', None))
        for text in (game.supported_text(), game.refusal(exe, None), game.refusal(exe, game.BUILDS[0])):
            self.assertNotIn('environment_zone', text)   # the build table's internal name is no word for a player
            self.assertNotIn('gate', text)

    def test_an_older_x4_does_not_start(self):
        x4 = self.x4_folder()
        with mock.patch.dict(game.VERIFIED, {}, clear=True):
            with mock.patch.object(game, 'exe_build', return_value=game.BUILDS[0]), self.assertRaises(SystemExit) as raised:
                game.verify_exe(x4)
            self.assertIn('please update X4 in Steam', str(raised.exception))
            self.assertIsNone(game.local_build())
            with mock.patch.object(game, 'exe_build', return_value=game.PLAYED):
                self.assertEqual(game.verify_exe(x4), game.PLAYED)
            self.assertEqual(game.local_build(), 'x4-634655')


if __name__ == '__main__':
    unittest.main()
