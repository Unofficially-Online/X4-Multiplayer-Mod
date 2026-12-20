"""Before a client start the launcher frees X4's instance mutex in other sessions' clients (session.release_beside)."""
import contextlib
import io
import sys
import unittest
from pathlib import Path
from unittest import mock

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / 'src'))
from lockstep.launcher import session  # noqa: E402


class ReleaseBeside(unittest.TestCase):
    def test_other_sessions_clients_are_freed_and_reported(self):
        # pid 10: another session's client that holds the mutex; 11: one that does not; 12: this session's own;
        # 13: an X4 that is not a launcher client (never touched); 14: a client that ended since the listing.
        listed = [(10, True), (11, True), (12, True), (13, False), (14, True)]
        asked, lines = [], []

        def release(pid):
            asked.append(pid)
            if pid == 14:
                raise OSError('gone')
            return {10: 2, 11: 0}[pid]

        with mock.patch.object(session, 'other_clients', return_value=listed), \
                mock.patch.object(session.instance, 'release_instance_mutex', side_effect=release):
            session.release_beside({12}, lines.append)
        self.assertEqual(asked, [10, 11, 14])
        self.assertEqual(lines, ['beside X4 pid 10: released 2 instance mutex handle(s)'])

    def test_a_session_beside_others_frees_its_last_client_too(self):
        # alone with the first profiles the last client keeps the mutex; beside other sessions it does not, whatever
        # its profiles are (so no other launcher has to free it, and no other log names this session's client)
        with mock.patch.object(session.profile, 'FIRST_PROFILE', 0):
            with mock.patch.dict(session.os.environ, {}, clear=False):
                session.os.environ.pop('X4LS_BESIDE', None)
                self.assertFalse(session.frees_last_client(False, False))
                self.assertTrue(session.frees_last_client(True, False))
                self.assertTrue(session.frees_last_client(False, [2]))
            with mock.patch.dict(session.os.environ, {'X4LS_BESIDE': '1'}):
                self.assertTrue(session.frees_last_client(False, False))
        with mock.patch.object(session.profile, 'FIRST_PROFILE', 2):
            self.assertTrue(session.frees_last_client(False, False))
        source = (ROOT / 'src/lockstep/launcher/session.py').read_text(encoding='utf-8')
        self.assertIn('frees = k != local[-1] or frees_last_client(remote, opened)', source)

    def test_it_reports_without_a_log_of_its_own(self):
        out = io.StringIO()
        with mock.patch.object(session, 'other_clients', return_value=[(10, True)]),                 mock.patch.object(session.instance, 'release_instance_mutex', return_value=1),                 contextlib.redirect_stdout(out):
            session.release_beside(set())
        self.assertEqual(out.getvalue().strip(), 'beside X4 pid 10: released 1 instance mutex handle(s)')


if __name__ == '__main__':
    unittest.main()


class OtherClients(unittest.TestCase):
    def test_any_launcher_profile_is_a_launcher_client(self):
        # 3 Dec: X4 on profiles 45863/45864 (a slot added after this checkout's list) stopped every older checkout's
        # play with "X4 is running; close it first". Any launcher profile id (45800..45899) counts; a plain X4 (no
        # -personalfolderid) or one in another folder id never does.
        listing = '\n'.join([
            r'101|"C:\x4ls-lanes-pc2-a\c1\X4.exe" -personalfolderid 45850 -skipintro',
            r'102|"C:\x4ls-lanes-pc2-g\c1\X4.exe" -personalfolderid 45863 -skipintro',
            r'103|"C:\x4ls-lanes-x\c1\X4.exe" -personalfolderid 45899',
            r'104|"C:\Steam\steamapps\common\X4 Foundations\X4.exe"',
            r'105|"C:\other\X4.exe" -personalfolderid 12345',
            ''])
        done = mock.Mock(stdout=listing)
        with mock.patch.object(session.subprocess, 'run', return_value=done):
            self.assertEqual(session.other_clients(), [(101, True), (102, True), (103, True), (104, False), (105, False)])
