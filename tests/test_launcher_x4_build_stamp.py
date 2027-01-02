"""The helper's Host and join from X4's own Multiplayer page say this PC's X4 build to the master (18 Dec, reports R, S:
the helper never read X4.exe in its own process, its join sent no build, and the master refused it: 'this PC did not
say its X4 build'). steamplay.read_build reads it (game.verify_exe) or says plainly what is wrong with this PC's X4.
Synthetic X4 folders; no X4 runs."""
import sys
import tempfile
import unittest
from pathlib import Path
from unittest import mock

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / 'src'))
from lockstep.launcher import game, masterclient, netplay, steamplay  # noqa: E402


class X4BuildStamp(unittest.TestCase):
    def setUp(self):
        saved = dict(game.VERIFIED)
        game.VERIFIED.clear()
        self.addCleanup(lambda: (game.VERIFIED.clear(), game.VERIFIED.update(saved)))
        self.temp = tempfile.TemporaryDirectory()
        self.addCleanup(self.temp.cleanup)
        self.install = Path(self.temp.name) / 'X4 Foundations'
        self.install.mkdir()

    def verify_as(self, row):
        def verify(install):
            game.VERIFIED[str(Path(install))] = row
            return row
        return verify

    def test_the_read_build_goes_into_the_masters_join_and_create(self):
        self.assertIsNone(game.local_build())
        body = {}
        masterclient._add_x4_build(body)
        self.assertEqual(body, {})   # before: nothing said, and the master refuses the join
        row = game.BUILDS[-1]
        self.assertEqual(steamplay.read_build(self.install, verify=self.verify_as(row)), row)
        masterclient._add_x4_build(body)
        self.assertEqual(body, {'x4': game.build_name(row)})

    def test_an_x4_the_gate_does_not_take_is_said_plainly(self):
        (self.install / 'X4.exe').write_bytes(b'MZ not X4')
        with self.assertRaises(netplay.JobFailed) as raised:
            steamplay.read_build(self.install)
        text = str(raised.exception)
        self.assertIn("a version Silver's Multiplayer Mod does not know", text)
        self.assertIn('let Steam update X4', text)
        self.assertNotIn('x4ls', text)
        self.assertNotIn('size', text)
        with mock.patch.object(game, 'exe_build', return_value=game.BUILDS[0]), self.assertRaises(netplay.JobFailed) as raised:
            steamplay.read_build(self.install)
        self.assertEqual(str(raised.exception), game.refusal(self.install / 'X4.exe', game.BUILDS[0]))

    def test_an_unreadable_x4_exe_is_said_plainly(self):
        with self.assertRaises(netplay.JobFailed) as raised:
            steamplay.read_build(self.install)   # no X4.exe there
        self.assertIn('could not read this PC\'s X4', str(raised.exception))
        self.assertIn('Verify integrity of game files', str(raised.exception))

    def test_the_helper_reads_its_own_x4_folder_only(self):
        helper = steamplay.NetHelper.__new__(steamplay.NetHelper)
        helper.install = None
        self.assertIsNone(helper.read_x4_build())   # a helper without the start's folder (a test) reads nothing
        helper.install = self.install
        with mock.patch.object(steamplay.game, 'verify_exe', self.verify_as(game.BUILDS[0])) as verify:
            self.assertEqual(helper.read_x4_build(), game.BUILDS[0])
        self.assertEqual(game.local_build(), game.build_name(game.BUILDS[0]))
        del verify

    def test_both_hand_overs_read_the_build_first(self):
        import inspect
        for job in (steamplay.HostHandOver, steamplay.JoinHandOver):
            source = inspect.getsource(job.run)
            self.assertIn('read_x4_build', source.split('netprep.stop')[0] if job is steamplay.JoinHandOver else source)


if __name__ == '__main__':
    unittest.main()
