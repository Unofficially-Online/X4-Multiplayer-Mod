"""A launcher profile that a running X4 was started with is not wiped (src/lockstep/launcher/profile.py)."""
import sys
import tempfile
import unittest
from pathlib import Path
from unittest import mock

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / 'src'))
from lockstep.launcher import profile  # noqa: E402


class InUse(unittest.TestCase):
    def test_a_profile_of_a_running_client_is_refused_and_another_is_not(self):
        with mock.patch.object(profile, 'running_profiles', return_value={profile.PROFILES[1]: 4321}):
            with self.assertRaises(SystemExit) as refused:
                profile.refuse_in_use(profile.PROFILES[1])
            self.assertIn('pid 4321', str(refused.exception))
            self.assertIn('X4LS_FIRST_PROFILE', str(refused.exception))
            profile.refuse_in_use(profile.PROFILES[0])            # nobody has it

    def test_prepare_asks_for_the_real_profiles_only(self):
        with tempfile.TemporaryDirectory() as folder, mock.patch.object(profile, 'running_profiles', return_value={profile.PROFILES[0]: 7}) as asked:
            path = profile.prepare(profile.PROFILES[0], ['x'], root=folder)      # a test's own folder: no question
            self.assertTrue((path / 'config.xml').exists())
            self.assertFalse(asked.called)
        with tempfile.TemporaryDirectory() as folder, mock.patch.object(profile, 'documents', return_value=Path(folder)), \
                mock.patch.object(profile, 'running_profiles', return_value={profile.PROFILES[0]: 7}):
            kept = Path(folder) / str(profile.PROFILES[0]) / 'save'
            kept.mkdir(parents=True)
            (kept / 'keep.txt').write_text('a running client reads this')
            with self.assertRaises(SystemExit):
                profile.prepare(profile.PROFILES[0], ['x'])
            self.assertTrue((kept / 'keep.txt').exists())                         # nothing was wiped
            profile.prepare(profile.PROFILES[1], ['x'])                           # the free one is made
            self.assertTrue((Path(folder) / str(profile.PROFILES[1]) / 'config.xml').exists())

    def test_the_command_lines_it_reads(self):
        rows = ('100|"C:\\x4ls-lanes\\c1\\X4.exe" -personalfolderid 45850 -skipintro\n200|"D:\\Steam\\X4.exe"\nnoise\n'
                '300|X4.exe  -personalfolderid   45857 -logfile x4ls-c1.log\n')
        done = mock.Mock(stdout=rows)
        with mock.patch.object(profile.os, 'name', 'nt'), mock.patch.object(profile.subprocess, 'run', return_value=done):
            self.assertEqual(profile.running_profiles(), {45850: 100, 45857: 300})   # a person's own X4 has no profile of ours
        with mock.patch.object(profile.os, 'name', 'nt'), mock.patch.object(profile.subprocess, 'run', side_effect=OSError):
            self.assertEqual(profile.running_profiles(), {})



class DocumentsFolder(unittest.TestCase):
    """X4 keeps its profiles in the Documents known folder, which OneDrive's folder backup can move (seen on a player
    laptop: the user folder's OneDrive/Documents); %USERPROFILE%/Documents is only the fallback."""

    def test_off_windows_or_without_the_shell_it_is_the_profile_folder(self):
        with mock.patch.object(profile, 'known_documents', return_value=None), mock.patch.dict(profile.os.environ, {'USERPROFILE': r'C:\Users\someone'}):
            self.assertEqual(profile.documents_folder(), Path(r'C:\Users\someone') / 'Documents')
            self.assertEqual(profile.documents(), Path(r'C:\Users\someone') / 'Documents' / 'Egosoft' / 'X4')

    @unittest.skipUnless(sys.platform == 'win32', 'the known folder is asked on Windows only')
    def test_on_windows_the_shell_answers_with_a_folder_that_exists(self):
        self.assertTrue(profile.documents_folder().is_dir())


if __name__ == '__main__':
    unittest.main()


class LockedFile(unittest.TestCase):
    """12 Dec (rc2's start check, a restarting resync): the host's 'HostJob failed at starting': the profile wipe raised
    WinError 32 on x4ls-c1.log, held by another program; round 2 never started. A file merely in use no longer stops the
    start: the wipe is tried again, then the file is set aside, emptied (a log) or kept, one line each; only a file X4
    reads at its start that cannot even be set aside stops it (ProfileLocked)."""

    def setUp(self):
        import os
        self.os = os
        self.tmp = tempfile.TemporaryDirectory()
        self.addCleanup(self.tmp.cleanup)
        self.root = Path(self.tmp.name)
        self.path = self.root / str(profile.PROFILES[0])
        (self.path / 'save').mkdir(parents=True)
        (self.path / 'x4ls-c1.log').write_text('Entering startmenu\nthe last round\n')
        (self.path / 'config.xml').write_text('<old/>')
        (self.path / 'save' / 'old.xml.gz').write_bytes(b'old save')
        for name, value in (('LOCKED_WAIT_S', 0.2), ('LOCKED_EVERY_S', 0.05)):
            patcher = mock.patch.object(profile, name, value)
            patcher.start()
            self.addCleanup(patcher.stop)

    def lock(self, *names, rename=False):
        """os.unlink (and os.replace unless rename) refused for these file names, as Windows refuses a file in use;
        the whole-tree wipe refused while any of them is there."""
        real_unlink, real_replace = self.os.unlink, self.os.replace

        def unlink(target, *a, **k):
            if Path(target).name in names:
                raise PermissionError(32, 'The process cannot access the file because it is being used by another process',
                                      str(target))
            return real_unlink(target, *a, **k)

        def replace(src, dst, *a, **k):
            if Path(src).name in names and not rename:
                raise PermissionError(32, 'in use', str(src))
            return real_replace(src, dst, *a, **k)

        def remove_tree(path):
            if any(p.name in names for p in Path(path).rglob('*')):
                raise PermissionError(32, 'in use', str(path))
            return profile.shutil.rmtree(path)
        for target, value in ((self.os, ('unlink', unlink)), (self.os, ('replace', replace)),
                              (profile, ('remove_tree', remove_tree))):
            patcher = mock.patch.object(target, value[0], value[1])
            patcher.start()
            self.addCleanup(patcher.stop)

    def test_a_locked_log_is_emptied_and_the_profile_is_made(self):
        self.lock('x4ls-c1.log')
        path = profile.prepare(profile.PROFILES[0], ['x'], root=self.root)
        self.assertNotIn('<old/>', (path / 'config.xml').read_text())       # the profile is made fresh
        self.assertFalse((path / 'save' / 'old.xml.gz').exists())         # what could go went
        self.assertEqual((path / 'x4ls-c1.log').read_text(), '')          # the old round's log: emptied
        line = 'profile: x4ls-c1.log is in use by another program: emptied; the session starts anyway'
        self.assertEqual(profile.locked_notes, [line])
        self.assertIn(line, profile.last_note)

    def test_a_locked_log_does_not_take_station_plans_with_it(self):
        plans = self.path / 'constructionplans.xml'
        plans.write_bytes(b'<plans><plan id="player_2"/></plans>')
        self.lock('x4ls-c1.log')
        path = profile.prepare(profile.PROFILES[0], ['x'], root=self.root, own=profile.FIND_OWN)
        self.assertEqual(plans.read_bytes(), b'<plans><plan id="player_2"/></plans>')
        self.assertEqual((path / 'x4ls-c1.log').read_bytes(), b'')
        self.assertFalse((path / 'save' / 'old.xml.gz').exists())

    def test_a_lock_that_ends_during_the_wait_leaves_no_line(self):
        calls = []
        real = profile.remove_tree

        def remove_tree(path):
            calls.append(path)
            if len(calls) < 3:
                raise PermissionError(32, 'in use', str(path))
            return real(path)
        with mock.patch.object(profile, 'remove_tree', remove_tree):
            path = profile.prepare(profile.PROFILES[0], ['x'], root=self.root)
        self.assertEqual(len(calls), 3)
        self.assertEqual(profile.locked_notes, [])
        self.assertFalse((path / 'x4ls-c1.log').exists())

    def test_a_locked_save_is_set_aside(self):
        self.lock('old.xml.gz', rename=True)
        path = profile.prepare(profile.PROFILES[0], ['x'], root=self.root)
        self.assertFalse((path / 'save' / 'old.xml.gz').exists())
        aside = list((path / 'save').glob('old.xml.gz.in-use-*'))
        self.assertEqual(len(aside), 1)
        self.assertIn('profile: save/old.xml.gz is in use by another program: set aside as old.xml.gz.in-use-',
                      profile.locked_notes[0])

    def test_a_locked_file_x4_reads_that_cannot_be_set_aside_stops_the_start(self):
        self.lock('old.xml.gz')
        with self.assertRaises(profile.ProfileLocked) as stopped:
            profile.prepare(profile.PROFILES[0], ['x'], root=self.root)
        self.assertIn('save/old.xml.gz in the X4 profile', str(stopped.exception))

    def test_a_log_that_cannot_be_emptied_is_kept(self):
        def no_open(*a, **k):
            raise PermissionError(32, 'in use')
        with mock.patch.object(profile, 'open', no_open, create=True), \
                mock.patch.object(self.os, 'replace', side_effect=PermissionError(32, 'in use')):
            line = profile.locked_note(self.path / 'x4ls-c1.log', self.path)
        self.assertEqual(line, 'profile: x4ls-c1.log is in use by another program: kept; the session starts anyway')

    @unittest.skipUnless(sys.platform == 'win32', 'a real lock: Windows refuses to delete a file another handle holds')
    def test_a_real_open_log_on_windows(self):
        with open(self.path / 'x4ls-c1.log', 'rb'):   # another program reading the log (a log copier)
            path = profile.prepare(profile.PROFILES[0], ['x'], root=self.root)
            self.assertTrue((path / 'config.xml').exists())
            self.assertEqual(len(profile.locked_notes), 1)
            self.assertIn('x4ls-c1.log is in use by another program', profile.locked_notes[0])


class CustomStartsPreserved(unittest.TestCase):
    """X4 Online profile (45850) preserves customgamestart/*.xml(.gz) across prepare() wipes for player profiles only."""

    def test_prepare_preserves_custom_starts_for_player_profiles_and_wipes_for_test_lanes(self):
        import gzip
        import os
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            prof = root / str(profile.PROFILES[0])
            cs = prof / profile.CUSTOM_STARTS_DIR
            cs.mkdir(parents=True)
            xml_file = cs / 'BoronFighter.xml'
            gz_file = cs / 'Packed.xml.gz'
            junk_file = cs / 'notes.txt'
            huge_file = cs / 'Huge.xml'
            xml_bytes = b'<gamestarts><gamestart id="custom_creative" name="Boron"/></gamestarts>'
            gz_bytes = gzip.compress(xml_bytes)
            xml_file.write_bytes(xml_bytes)
            gz_file.write_bytes(gz_bytes)
            junk_file.write_text('ignore me', encoding='utf-8')
            huge_file.write_bytes(b'x' * (profile.CUSTOM_START_BYTES + 1))
            os.utime(xml_file, (1700000123, 1700000123))

            # Player profile (own is not None): XML & XML.GZ <= limit are kept with mtime; junk & huge are dropped
            prepared = profile.prepare(profile.PROFILES[0], ['x'], root=root, own=profile.FIND_OWN)
            self.assertEqual((prepared / profile.CUSTOM_STARTS_DIR / 'BoronFighter.xml').read_bytes(), xml_bytes)
            self.assertEqual((prepared / profile.CUSTOM_STARTS_DIR / 'Packed.xml.gz').read_bytes(), gz_bytes)
            self.assertAlmostEqual((prepared / profile.CUSTOM_STARTS_DIR / 'BoronFighter.xml').stat().st_mtime,
                                   1700000123, delta=2)
            self.assertFalse((prepared / profile.CUSTOM_STARTS_DIR / 'notes.txt').exists())
            self.assertFalse((prepared / profile.CUSTOM_STARTS_DIR / 'Huge.xml').exists())
            self.assertIn('customgamestart (2 kept in multiplayer)', profile.last_note)
            self.assertNotIn('BoronFighter', profile.last_note)   # no player filenames in logs

            # Test lane (own is None): wiped completely clean
            prepared_test = profile.prepare(profile.PROFILES[0], ['x'], root=root, own=None)
            self.assertFalse((prepared_test / profile.CUSTOM_STARTS_DIR).exists())
