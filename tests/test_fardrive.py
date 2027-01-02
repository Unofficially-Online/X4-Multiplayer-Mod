"""X4 on a drive that holds no links (src/lockstep/launcher/fardrive.py): what its view is made of, that X4's own folder is never
written to, when a file is copied again, and that every other player's view is what it was. X4's folder, the launcher's and the
view are small folders here; what the library beside X4.exe does is src/native/far_drive/tests."""
import json
import os
import shutil
import sys
import tempfile
import types
import unittest
from pathlib import Path
from unittest import mock

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / 'src'))
sys.path.insert(0, str(ROOT / 'tools'))
from lockstep.launcher import fardrive, game, gamedata, nocard, steamplay  # noqa: E402

EXFAT, NTFS = ('exFAT', 0x20206), ('NTFS', 0x3e72eff)


def folder_link(target, link):
    """A junction here, a symbolic link on Linux: both lead to another drive."""
    if os.name == 'nt':
        game._junction(target, link)
    else:
        os.symlink(target, link, target_is_directory=True)


class Base(unittest.TestCase):
    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        base = Path(folder.name).resolve()
        self.x4, self.local, self.view = base / 'E/X4 Foundations', base / 'C/repo/.local', base / 'C/x4ls-lanes/c1'
        self.logs = []
        for name, data in (('X4.exe', b'MZ' + b'x' * 500), ('tobii.dll', b'MZ' + b't' * 300), ('lang.dat', b'44'), ('01.cat', b'c' * 400),
                           ('01.dat', b'd' * 900), ('01_sig.dat', b's' * 500), ('crash.dmp', b'n' * 50), ('t/0001.xml', b'<t/>'),
                           ('extensions/ego_dlc_split/content.xml', b'<content id="ego_dlc_split"/>'),
                           ('extensions/somebodys_mod/content.xml', b'<content id="m"/>')):
            path = self.x4 / name
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_bytes(data)
        self.local.mkdir(parents=True)
        self.library = base / 'kit-library.dll'
        self.library.write_bytes(b'MZ ours')
        self.here = self.local
        for patch in (mock.patch.object(fardrive, 'SMALL', 100), mock.patch.object(fardrive, 'home', lambda install, local=None: self.here),
                      mock.patch.dict(os.environ, {fardrive.LIBRARY_ENV: str(self.library)}), mock.patch.object(fardrive, 'SPARE', 0)):
            patch.start()
            self.addCleanup(patch.stop)

    def make(self):
        return game.create_view(self.x4, self.view, junction=folder_link, log=self.logs.append)

    def x4_now(self):
        return {path.relative_to(self.x4).as_posix(): (path.read_bytes(), path.stat().st_mtime_ns, path.stat().st_nlink)
                for path in self.x4.rglob('*') if path.is_file()}

    def copy(self, name):
        return next((self.local / fardrive.COPIES).glob(f'*/{name}'))


class TheView(Base):
    def test_folders_are_links_small_files_copies_and_the_big_ones_stay_where_they_are(self):
        before = self.x4_now()
        self.make()
        self.assertEqual(sorted(p.name for p in self.view.iterdir()),
                         sorted([game.MARKER, 'X4.exe', 'XINPUT1_3.dll', 'extensions', 'lang.dat', 't', 'tobii.dll', fardrive.LIST]))
        self.assertEqual((self.view / 'X4.exe').read_bytes(), (self.x4 / 'X4.exe').read_bytes())
        self.assertTrue(os.path.samefile(self.view / 'X4.exe', self.copy('X4.exe')))         # one copy on the disk, not one a view
        self.assertEqual((self.view / 't/0001.xml').read_bytes(), b'<t/>')
        self.assertEqual(sorted(p.name for p in (self.view / 'extensions').iterdir()), ['ego_dlc_split'])
        rows = dict(row.split('\t') for row in (self.view / fardrive.LIST).read_text(encoding='utf-8').splitlines())
        self.assertEqual(rows, {name: str(self.x4 / name) for name in ('01.cat', '01.dat', '01_sig.dat')})
        self.assertEqual((self.view / 'XINPUT1_3.dll').read_bytes(), b'MZ ours')
        self.assertEqual(self.x4_now(), before)                                              # nothing written, no second name

    def test_a_drive_with_links_has_the_view_it_always_had(self):
        self.here = None
        with mock.patch.object(game, 'volume_of', return_value=NTFS):
            self.make()
        names = {p.name for p in self.view.iterdir()}
        self.assertEqual(names, {game.MARKER, 'X4.exe', 'tobii.dll', 'lang.dat', '01.cat', '01.dat', '01_sig.dat', 'crash.dmp', 't', 'extensions'})
        for name in ('X4.exe', '01.dat', 'crash.dmp'):
            self.assertTrue(os.path.samefile(self.view / name, self.x4 / name))
        self.assertFalse((self.local / fardrive.COPIES).exists())
        self.assertIsNone(fardrive.said(self.view))
        self.assertIsNone(fardrive.gone(self.view))
        self.assertEqual(self.logs, [])

    def test_a_server_without_a_card_keeps_our_library(self):
        folder = self.local / 'no-card'
        folder.mkdir()
        for name in (nocard.VULKAN, nocard.PADS):
            (folder / name).write_bytes(b'MZ nothing')
        with mock.patch.dict(os.environ, {nocard.ENV: str(folder)}), mock.patch.object(nocard, 'pads_missing', return_value=True):
            self.make()
        self.assertEqual((self.view / 'vulkan-1.dll').read_bytes(), b'MZ nothing')
        self.assertEqual((self.view / 'XINPUT1_3.dll').read_bytes(), b'MZ ours')

    def test_who_reads_x4s_catalogues_through_the_view_finds_them(self):
        self.make()
        self.assertEqual(fardrive.real(self.view), self.x4)
        self.assertEqual(fardrive.real(self.x4), self.x4)
        self.assertEqual([cat for ext, cat in gamedata.catalogs(self.view) if ext == 'base'], [self.x4 / '01.cat'])
        self.assertEqual([cat for ext, cat in gamedata.catalogs(self.x4) if ext == 'base'], [self.x4 / '01.cat'])

    def test_it_goes_and_takes_nothing_of_x4_with_it(self):
        before = self.x4_now()
        self.make()
        (self.view / fardrive.SAID).write_bytes(b'files 3, calls 3 of 3\r\n')   # X4's library made this one: it goes, too
        self.assertTrue(game.remove_view_unless_held(self.view, self.logs.append, running=[]))
        self.assertFalse(self.view.exists())
        self.assertEqual(self.x4_now(), before)
        self.assertEqual(self.copy('X4.exe').read_bytes(), before['X4.exe'][0])              # the next start copies nothing

    def test_the_drive_pulled_out(self):
        self.make()
        self.assertIsNone(fardrive.gone(self.view))
        shutil.move(str(self.x4), str(self.x4) + ' elsewhere')
        self.assertEqual(fardrive.gone(self.view), fardrive.GONE.format(game=self.x4))
        game.remove_view(self.view)
        self.assertFalse(self.view.exists())


class WhetherX4ReadsItsFiles(Base):
    """check(), right after X4 was started."""

    def setUp(self):
        super().setUp()
        self.make()
        self.logs.clear()
        self.ended, self.killed, self.slept = None, [], []
        self.proc = types.SimpleNamespace(pid=77, returncode=0xC0000135, poll=lambda: self.ended)
        from lockstep.launcher import session
        patch = mock.patch.object(session, 'kill', lambda pid, **more: self.killed.append(pid))
        patch.start()
        self.addCleanup(patch.stop)

    def check(self, *said, wait=5, view=None):
        """said: what stands in the library's file at each look; an exit code: X4 ended."""
        said = list(said)

        def sleep(_seconds):
            self.slept.append(1)
            if said:
                self.says(said.pop(0))
        if said:
            self.says(said.pop(0))
        return fardrive.check(view or self.view, self.proc, self.logs.append, wait=wait, sleep=sleep)

    def says(self, what):
        if isinstance(what, int):
            self.ended = what
        elif what is not None:
            (self.view / fardrive.SAID).write_bytes(what)

    def refused(self, *said, **more):
        with self.assertRaises(SystemExit) as error:
            self.check(*said, **more)
        return str(error.exception)

    def test_it_does(self):
        self.check(None, None, b'files 3, calls 3 of 3\r\n')
        self.assertEqual((len(self.logs), self.killed, len(self.slept)), (1, [], 2))
        self.assertIn('files 3, calls 3 of 3; our quick answers about extension files (X4MP_LOAD_FAST) stay off', self.logs[0])

    def test_a_line_still_being_written_is_waited_for(self):
        self.check(b'', b'files 3, ca', b'files 3, calls 3 of 3\r\n')
        self.assertEqual(self.killed, [])

    def test_one_call_was_not_there_or_a_file_is_missing_from_the_list(self):
        for line in (b'files 3, calls 2 of 3\r\n', b'files 2, calls 3 of 3\r\n'):
            self.killed.clear()
            self.assertEqual(self.refused(line), fardrive.UNREAD)
            self.assertEqual(self.killed, [77])
            self.assertIn(f'NOT READ ({line.decode().strip()}; 3 files listed)', self.logs[-1])

    def test_the_library_was_never_asked(self):
        self.assertEqual(self.refused(wait=0), fardrive.UNREAD)
        self.assertEqual(self.killed, [77])
        self.assertIn('its library said nothing', self.logs[-1])

    def test_x4_ended_by_itself(self):
        self.assertEqual(self.refused(None, 1), fardrive.UNREAD)
        self.assertEqual(self.killed, [])
        self.assertIn('X4 ended', self.logs[-1])

    def test_the_drive_is_gone_already(self):
        shutil.move(str(self.x4), str(self.x4) + ' elsewhere')
        self.assertEqual(self.refused(None, 1), fardrive.GONE.format(game=self.x4))

    def test_every_other_view_at_once_and_without_a_word(self):
        self.proc.poll = None
        (self.view / fardrive.LIST).unlink()
        self.check(wait=0)
        self.check(wait=0, view=self.view / 'not there')
        self.assertEqual((self.logs, self.killed), ([], []))


class TheCopies(Base):
    def again(self):
        game.remove_view(self.view)
        self.logs.clear()
        self.make()
        return [row for row in self.logs if 'copied to' in row]

    def test_once_and_again_only_what_an_update_changed(self):
        self.make()
        self.assertEqual(self.again(), [])
        (self.x4 / 'X4.exe').write_bytes(b'MZ' + b'y' * 500)                                 # the same size: its time tells
        os.utime(self.x4 / 'X4.exe', ns=(1, 1_700_000_000_000_000_000))
        (self.x4 / 'tobii.dll').unlink()
        (self.x4 / 'new.dll').write_bytes(b'MZ new')
        self.assertEqual(len(self.again()), 1)
        self.assertIn('2 of its files copied', self.logs[0])
        self.assertEqual((self.view / 'X4.exe').read_bytes(), b'MZ' + b'y' * 500)
        self.assertEqual((self.view / 'new.dll').read_bytes(), b'MZ new')
        self.assertFalse((self.view / 'tobii.dll').exists())
        self.assertEqual(list((self.local / fardrive.COPIES).glob('*/tobii.dll')), [])

    def test_a_copy_that_was_cut_off_is_never_taken_for_whole(self):
        for where in (2, 0):   # the power goes in the middle of a file, and before the first
            with mock.patch.object(fardrive.os, 'fsync', side_effect=[None] * where + [KeyboardInterrupt()]), self.assertRaises(KeyboardInterrupt):
                self.make()
            self.again()
            for name in ('X4.exe', 'tobii.dll', 'lang.dat'):
                self.assertEqual((self.view / name).read_bytes(), (self.x4 / name).read_bytes())
            self.assertEqual(list((self.local / fardrive.COPIES).glob('*/*.new')), [])
            for path in (self.local / fardrive.COPIES).glob('*/*'):
                path.unlink()
            game.remove_view(self.view)
            self.view.mkdir()
            (self.view / game.MARKER).write_text('x', encoding='utf-8')

    def test_a_word_about_a_copy_that_is_damaged_is_no_word(self):
        self.make()
        self.copy('tobii.dll').write_bytes(b'MZ')
        next((self.local / fardrive.COPIES).glob(f'*/{fardrive.KNOWN}')).write_text('[1]', encoding='utf-8')
        self.assertEqual(len(self.again()), 1)
        self.assertEqual((self.view / 'tobii.dll').read_bytes(), (self.x4 / 'tobii.dll').read_bytes())

    def test_a_copy_somebody_cut_short_is_made_anew(self):
        self.make()
        game.remove_view(self.view)
        self.copy('tobii.dll').write_bytes(b'MZ')                            # the word about it is still there
        self.make()
        self.assertEqual((self.view / 'tobii.dll').read_bytes(), (self.x4 / 'tobii.dll').read_bytes())

    def test_back_to_the_version_before_behind_an_update_that_was_cut_off(self):
        old, when = (self.x4 / 'X4.exe').read_bytes(), (self.x4 / 'X4.exe').stat().st_mtime_ns
        self.make()
        game.remove_view(self.view)
        (self.x4 / 'X4.exe').write_bytes(old[:-1] + b'N')                    # the same size
        os.utime(self.x4 / 'X4.exe', ns=(when + 10**10, when + 10**10))
        write = fardrive._write

        def cut(path, data):
            if self.copy('X4.exe').read_bytes() != old:                      # the new X4.exe has its name: no word about it any more
                raise KeyboardInterrupt
            write(path, data)
        with mock.patch.object(fardrive, '_write', cut), self.assertRaises(KeyboardInterrupt):
            self.make()
        game.remove_view(self.view)
        (self.x4 / 'X4.exe').write_bytes(old)
        os.utime(self.x4 / 'X4.exe', ns=(when, when))
        self.make()
        self.assertEqual((self.view / 'X4.exe').read_bytes(), old)

    def test_an_update_while_an_x4_still_runs_from_the_copy(self):
        self.make()
        os.utime(self.x4 / 'X4.exe', ns=(1, 1))
        real = os.replace

        def replace(source, target):
            if Path(target).name == 'X4.exe':
                raise PermissionError(13, 'in use')
            return real(source, target)
        game.remove_view(self.view)
        with mock.patch.object(fardrive.os, 'replace', replace), self.assertRaises(SystemExit) as said:
            self.make()
        self.assertEqual(str(said.exception), game.STILL_RUNNING)
        self.assertEqual(list((self.local / fardrive.COPIES).glob('*/*.new')), [])

    def test_no_room(self):
        with mock.patch.object(fardrive.shutil, 'disk_usage', return_value=types.SimpleNamespace(free=10)), self.assertRaises(SystemExit) as said:
            self.make()
        self.assertIn('has to copy 1 MB of it', str(said.exception))
        self.assertEqual(list((self.local / fardrive.COPIES).glob('*/X4.exe')), [])

    def test_what_two_starts_write_at_once_has_two_names_and_an_old_rest_goes(self):
        folder = fardrive.copies(self.x4, [self.x4 / 'X4.exe'], self.local)
        names, replace = [], os.replace
        with mock.patch.object(fardrive.os, 'replace', lambda a, b: (names.append(Path(a).name), replace(a, b))):
            for when in (10**18, 2 * 10**18):
                os.utime(self.x4 / 'X4.exe', ns=(when, when))
                fardrive.copies(self.x4, [self.x4 / 'X4.exe'], self.local)
        self.assertEqual((len(names), len(set(names))), (6, 6))              # each time the word about the copies, the copy, the word
        for name, age in (('old.1-1.new', 90000), ('now.1-1.new', 60)):
            (folder / name).write_bytes(b'half')
            os.utime(folder / name, (fardrive.time.time() - age,) * 2)
        fardrive.copies(self.x4, [self.x4 / 'X4.exe'], self.local)
        self.assertEqual([p.name for p in folder.glob('*.new')], ['now.1-1.new'])

    def test_two_x4_folders_have_copies_of_their_own(self):
        other = self.x4.with_name('GOG')
        shutil.copytree(self.x4, other)
        (other / 'X4.exe').write_bytes(b'MZ another')
        mine = fardrive.copies(self.x4, [self.x4 / 'X4.exe'], self.local)
        theirs = fardrive.copies(other, [other / 'X4.exe'], self.local)
        self.assertNotEqual(mine, theirs)
        self.assertNotEqual((mine / 'X4.exe').read_bytes(), (theirs / 'X4.exe').read_bytes())


class WhoGetsIt(unittest.TestCase):
    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.local = Path(folder.name)
        self.library = self.local / 'XINPUT1_3.dll'
        self.library.write_bytes(b'MZ')

    def home(self, x4=EXFAT, ours=NTFS, remote=False, system='nt', library=True, environ=()):
        environ = {**dict(environ), **({fardrive.LIBRARY_ENV: str(self.library)} if library else {fardrive.LIBRARY_ENV: str(self.local / 'none')})}
        fake = types.SimpleNamespace(name=system, environ=environ, path=os.path)
        with mock.patch.object(fardrive, 'os', fake), mock.patch.object(fardrive, '_remote', return_value=remote), \
                mock.patch.object(game, 'volume_of', lambda path: ours if Path(path) == self.local else x4):
            return fardrive.home(Path('E:/X4'), self.local)

    def test_only_a_player_whose_x4_lies_on_such_a_drive(self):
        self.assertEqual(self.home(), self.local)
        for why, more in {'NTFS': {'x4': NTFS}, 'not known': {'x4': None}, 'holds links': {'x4': ('ReFS', 0x80)}, 'Linux': {'system': 'posix'},
                          'a network drive': {'remote': True}, 'a kit without the library': {'library': False},
                          'the launcher lies on such a drive, too': {'ours': EXFAT}, 'Wine': {'x4': ('NTFS', 0)}}.items():
            self.assertIsNone(self.home(**more), why)

    def test_the_switch_for_a_test(self):
        self.assertEqual(self.home(x4=NTFS, environ={fardrive.TEST: '1'}), self.local)
        self.assertIsNone(self.home(x4=NTFS, environ={fardrive.TEST: '0'}))

    def test_their_lanes_lie_on_the_launchers_drive(self):
        with mock.patch.object(fardrive, 'home', return_value=self.local):
            self.assertEqual(game.lanes_root(Path('E:/X4')), fardrive.lanes(self.local))
        with mock.patch.object(fardrive, 'home', return_value=None):
            self.assertEqual(game.lanes_root(Path('E:/X4')), Path(os.path.splitdrive(str(Path('E:/X4')))[0] + '\\x4ls-lanes'))

    def test_the_uninstaller_finds_them_without_the_drive_and_takes_the_copies(self):
        with mock.patch.object(game, 'known_folders', return_value=[]):
            self.assertEqual(steamplay.all_lanes(self.local), [])
            (self.local / fardrive.COPIES / 'key').mkdir(parents=True)
            (self.local / fardrive.COPIES / 'key/X4.exe').write_bytes(b'MZ')
            self.assertEqual(steamplay.all_lanes(self.local), [fardrive.lanes(self.local)])
        fardrive.remove(self.local)
        self.assertFalse((self.local / fardrive.COPIES).exists())

    def test_the_kit_lays_the_library_where_the_launcher_looks_for_it(self):
        import make_release_kit
        self.assertEqual(make_release_kit.FAR_DRIVE_DLL, fardrive.LIBRARY)
        kit = self.local / 'kit'
        (kit / fardrive.LIBRARY).parent.mkdir(parents=True)
        (kit / fardrive.LIBRARY).write_bytes(b'MZ')
        with mock.patch.dict(os.environ):
            os.environ.pop(fardrive.LIBRARY_ENV, None)
            self.assertEqual(fardrive.library(kit / 'repo'), kit / fardrive.LIBRARY)
            self.assertIsNone(fardrive.library(self.local / 'repo'))


if __name__ == '__main__':
    unittest.main()
