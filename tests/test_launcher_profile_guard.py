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


class BrokenDocumentsFolder(unittest.TestCase):
    """Windows' FOLDERID_Documents still pointing to a deleted or broken OneDrive folder (or blocked by
    Windows Defender Controlled folder access) raised raw FileNotFoundError: [WinError 2] in profile.prepare().
    X4.exe itself reads SHGetKnownFolderPath(FOLDERID_Documents) directly, so X4 Online must fail cleanly with a
    human-readable ProfileFolderError (SystemExit) naming the broken path and how to fix it."""

    def test_missing_onedrive_documents_fails_with_actionable_error(self):
        with tempfile.TemporaryDirectory() as tmp:
            missing = Path(tmp) / 'OneDrive' / 'Documents'
            with mock.patch.object(profile.os, 'name', 'nt'), \
                    mock.patch.object(profile, 'documents_folder', return_value=missing), \
                    mock.patch.object(profile, 'documents', return_value=missing / 'Egosoft' / 'X4'):
                with self.assertRaises(profile.ProfileFolderError) as err:
                    profile.check_documents()
            msg = str(err.exception)
            self.assertIsInstance(err.exception, SystemExit)
            self.assertIn(str(missing), msg)
            self.assertIn('OneDrive', msg)
            self.assertIn('Properties -> Location -> Restore Default', msg)
            self.assertFalse(missing.exists())   # never recreates a zombie OneDrive folder

    def test_broken_onedrive_reparse_scandir_winerror2_in_check_documents(self):
        with tempfile.TemporaryDirectory() as tmp:
            docs = Path(tmp) / 'OneDrive' / 'Documents'
            x4_dir = docs / 'Egosoft' / 'X4'
            x4_dir.mkdir(parents=True)
            winerr2 = FileNotFoundError(2, 'The system cannot find the file specified', str(x4_dir))
            winerr2.winerror = 2
            real_scandir = profile.os.scandir

            def broken_scandir(target):
                if Path(target) == x4_dir:
                    raise winerr2
                return real_scandir(target)

            with mock.patch.object(profile.os, 'name', 'nt'), \
                    mock.patch.object(profile, 'documents_folder', return_value=docs), \
                    mock.patch.object(profile, 'documents', return_value=x4_dir), \
                    mock.patch.object(profile.os, 'scandir', side_effect=broken_scandir):
                with self.assertRaises(profile.ProfileFolderError) as err:
                    profile.check_documents()
            msg = str(err.exception)
            self.assertIn(str(x4_dir), msg)
            self.assertIn('WinError 2', msg)
            self.assertIn('Restore Default', msg)

    def test_prepare_winerror2_on_mkdir_raises_profile_folder_error(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp) / 'OneDrive' / 'Documents' / 'Egosoft' / 'X4'
            root.mkdir(parents=True)
            prof_path = root / str(profile.PROFILES[0])
            winerr2 = FileNotFoundError(2, 'The system cannot find the file specified', str(prof_path))
            winerr2.winerror = 2
            with mock.patch.object(Path, 'mkdir', side_effect=winerr2):
                with self.assertRaises(profile.ProfileFolderError) as err:
                    profile.prepare(profile.PROFILES[0], ['x'], root=root)
            msg = str(err.exception)
            self.assertIn(str(prof_path), msg)
            self.assertIn('WinError 2', msg)
            self.assertIn('OneDrive', msg)
            self.assertIn('Restore Default', msg)

    def test_prepare_non_onedrive_controlled_folder_access_message(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp) / 'Documents' / 'Egosoft' / 'X4'
            root.mkdir(parents=True)
            prof_path = root / str(profile.PROFILES[0])
            winerr5 = PermissionError(5, 'Access is denied', str(prof_path))
            winerr5.winerror = 5
            with mock.patch.object(Path, 'mkdir', side_effect=winerr5):
                with self.assertRaises(profile.ProfileFolderError) as err:
                    profile.prepare(profile.PROFILES[0], ['x'], root=root)
            msg = str(err.exception)
            self.assertIn(str(prof_path), msg)
            self.assertIn('WinError 5', msg)
            self.assertIn('Controlled folder access', msg)
            self.assertNotIn('OneDrive', msg)

    def test_doctor_checks_documents_folder(self):
        from lockstep.launcher import __main__ as cli
        with tempfile.TemporaryDirectory() as tmp:
            missing = Path(tmp) / 'OneDrive - Personal' / 'Documents'
            args = mock.Mock(game=tmp, overlay=None)
            with mock.patch.object(cli.game, 'verify_exe', return_value={'name': '9.00', 'steam': 1, 'number': 2}), \
                    mock.patch.object(profile.os, 'name', 'nt'), \
                    mock.patch.object(profile, 'documents_folder', return_value=missing), \
                    mock.patch.object(profile, 'documents', return_value=missing / 'Egosoft' / 'X4'):
                with self.assertRaises(profile.ProfileFolderError) as err:
                    cli.doctor(args)
            self.assertIn(str(missing), str(err.exception))

    def test_plain_reason_preserves_profile_folder_error_and_translates_raw_winerror2(self):
        from lockstep.launcher import progress
        err_text = profile.profile_folder_error(Path(r'C:\Users\alice\OneDrive\Documents\Egosoft\X4\45850'))
        self.assertEqual(progress.plain_reason('X4: C:\\X4\n' + err_text + '\n'), err_text)
        raw = ("Traceback (most recent call last):\n  File 'pathlib.py', line 1311, in mkdir\n"
               r"FileNotFoundError: [WinError 2] The system cannot find the file specified: 'C:\Users\alice\OneDrive\Documents\Egosoft\X4\45850'")
        plain = progress.plain_reason(raw)
        self.assertIn('OneDrive', plain)
        self.assertIn('Restore Default', plain)
        self.assertNotIn('FileNotFoundError', plain)

    def test_ownsettings_roots_skips_broken_onedrive_known_documents(self):
        from lockstep.launcher import ownsettings
        with tempfile.TemporaryDirectory() as tmp:
            home = Path(tmp)
            local_x4 = home / 'Documents' / 'Egosoft' / 'X4'
            local_x4.mkdir(parents=True)
            broken_docs = home / 'OneDrive' / 'Documents'
            broken_x4 = broken_docs / 'Egosoft' / 'X4'
            real_is_dir = Path.is_dir

            def flaky_is_dir(self_path):
                if self_path == broken_x4:
                    raise OSError(1920, 'The file cannot be accessed by the system')
                return real_is_dir(self_path)

            with mock.patch.dict(ownsettings.os.environ, {'USERPROFILE': str(home)}), \
                    mock.patch.object(profile, 'known_documents', return_value=broken_docs), \
                    mock.patch.object(Path, 'is_dir', flaky_is_dir):
                found = ownsettings.roots()
            self.assertEqual(found, [local_x4])

    def test_installed_shortcut_skips_broken_onedrive_desktop(self):
        from lockstep.launcher import steamplay
        with tempfile.TemporaryDirectory() as tmp:
            broken_desktop = Path(tmp) / 'OneDrive' / 'Desktop'
            menu = Path(tmp) / 'StartMenu'
            menu.mkdir(parents=True)
            menu_lnk = menu / "Silver's Multiplayer Mod (play).lnk"
            menu_lnk.write_bytes(b'lnk')
            real_is_file = Path.is_file

            def flaky_is_file(self_path):
                if broken_desktop in self_path.parents:
                    raise OSError(2, 'The system cannot find the file specified')
                return real_is_file(self_path)

            with mock.patch.object(Path, 'is_file', flaky_is_file):
                found = steamplay.installed_shortcut(steamplay.RELEASE, folders=(broken_desktop, menu))
            self.assertEqual(found, menu_lnk)

    def test_netplay_job_surfaces_profile_folder_error_to_page(self):
        from lockstep.launcher import netplay
        msg = profile.profile_folder_error(Path(r'C:\Users\alice\OneDrive\Documents\Egosoft\X4\45850'))
        failed_calls = []

        class FakeFlow:
            def log(self, text):
                pass
            def failed(self, job, lines):
                failed_calls.append(lines)
            def ended(self, job):
                pass

        class FailingJob(netplay.Job):
            def run(self):
                raise profile.ProfileFolderError(msg)

        job = FailingJob(FakeFlow(), None)
        job.main()
        self.assertEqual(failed_calls, [(msg,)])
