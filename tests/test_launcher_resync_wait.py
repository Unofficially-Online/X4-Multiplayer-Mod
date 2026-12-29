"""The wait between X4's start menu and the continue taken at a resync (resync-prep-5, 19 Dec): the next round's CONTINUE
or join ran in the same Python process as the ended round's report (its X4 log's gate rows scrubbed, the zip) and two
reads of the Host form's Start table; start menu -> taken took 10-14 s live, the fingerprint after it 3-7 s (0.2 s alone).
Now the report waits for the next round's game to load and the Start table is read once per launcher.
Synthetic: fakes for the flow, the rounds and the game data; no X4."""
import os
import sys
import threading
import time
import unittest
from pathlib import Path
from unittest import mock

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / 'src'))
from lockstep.launcher import hoststarts, mods, netlobby, netplay  # noqa: E402
from types import SimpleNamespace  # noqa: E402


class Flow:
    """flow.game_over that notes when it ran; end_now (its quick part) noted too."""

    def __init__(self):
        self.calls = []
        self.now = []
        self.done = threading.Event()

    def end_now(self, run_dir=None):
        self.now.append(run_dir)

    def game_over(self, result, run_dir=None):
        self.calls.append((result, run_dir, time.monotonic()))
        self.done.set()


class ReportHoldTest(unittest.TestCase):
    def setUp(self):
        self.lines = []
        patcher = mock.patch.dict(os.environ)
        patcher.start()
        self.addCleanup(patcher.stop)
        os.environ.pop(netlobby.REPORT_HOLD_SWITCH, None)
        self.addCleanup(netlobby.release_reports)   # never a held report left for another test

    def test_a_handed_rounds_report_waits_for_the_next_rounds_game(self):
        flow = Flow()
        began = time.monotonic()
        worker = netlobby.game_over(flow, {'outcome': 'desync'}, Path('run'), True, self.lines.append)
        self.assertLess(time.monotonic() - began, 0.3)   # the next round goes on at once
        self.assertFalse(flow.done.wait(0.4), 'the report was made while the next round prepares its game')
        self.assertTrue(any(line.endswith(', once its game loads') for line in self.lines), self.lines)
        self.assertEqual(netlobby.release_reports(self.lines.append, "this round's game loads"), 1)
        worker.join(5)
        self.assertTrue(flow.done.is_set())
        self.assertIn("netplay: the ended round's report is made now (this round's game loads)", self.lines)

    def test_the_quick_part_is_done_at_once_while_the_rest_waits(self):
        """The host's game folder in its records' registry before the next round's Flow reads it (netplay.Flow.end_now)."""
        flow = Flow()
        worker = netlobby.game_over(flow, {}, Path('run'), True, self.lines.append)
        self.assertEqual(flow.now, [Path('run')])
        self.assertFalse(flow.done.is_set())
        netlobby.release_reports()
        worker.join(5)
        os.environ[netlobby.REPORT_HOLD_SWITCH] = '0'
        flow = Flow()
        netlobby.game_over(flow, {}, Path('run'), True, self.lines.append).join(5)
        self.assertEqual(flow.now, [])   # as before: game_over does it all

    def test_end_now_stops_the_desync_report_and_files_the_hosts_game_folder(self):
        cancel, filed, stopped = threading.Event(), [], []
        pieces = SimpleNamespace(stop=lambda *args, **kw: stopped.append(kw))
        inbox = SimpleNamespace(set_run_dir=lambda game, run_dir: filed.append((game, run_dir)))
        host = SimpleNamespace(desync_job=SimpleNamespace(cancel=cancel), host_inbox=inbox, save_reports={'run': pieces, 'other': None},
                               host_target=SimpleNamespace(local='game-7'))
        netplay.Flow.end_now(host, Path('run'))
        self.assertTrue(cancel.is_set())
        self.assertEqual(stopped, [{'close': True}])   # nor a piece of the report at an autosave, and not waited for
        self.assertEqual(filed, [('game-7', Path('run'))])
        self.assertIsNotNone(host.host_target)   # game_over's host_end still makes the record later
        joiner = SimpleNamespace(desync_job=None, save_reports={}, host_inbox=inbox, host_target=SimpleNamespace(local=None))
        netplay.Flow.end_now(joiner, Path('run'))
        self.assertEqual(len(filed), 1)   # a joiner's records go to the host: nothing filed here

    def test_a_resync_with_x4_restarted_waits_as_well(self):
        flow = Flow()
        worker = netlobby.game_over(flow, {'outcome': 'desync'}, Path('run'), False, self.lines.append, beside=True)
        self.assertFalse(flow.done.wait(0.3))
        netlobby.release_reports()
        worker.join(5)
        self.assertTrue(flow.done.is_set())

    def test_a_round_that_ends_the_launcher_makes_it_at_once(self):
        flow = Flow()
        self.assertIsNone(netlobby.game_over(flow, {'outcome': 'played'}, Path('run'), False, print))
        self.assertTrue(flow.done.is_set())
        self.assertEqual(netlobby.HELD_REPORTS, [])

    def test_the_switch_makes_it_beside_at_once_as_before(self):
        os.environ[netlobby.REPORT_HOLD_SWITCH] = '0'
        flow = Flow()
        worker = netlobby.game_over(flow, {}, Path('run'), True, self.lines.append)
        worker.join(5)
        self.assertTrue(flow.done.is_set())
        self.assertFalse(any('once its game loads' in line for line in self.lines))

    def test_a_next_round_that_never_loads_lets_it_go_after_the_hold(self):
        flow = Flow()
        with mock.patch.object(netlobby, 'REPORT_HOLD_S', 0.2):
            began = time.monotonic()
            worker = netlobby.game_over(flow, {}, Path('run'), True, self.lines.append)
            worker.join(5)
        self.assertTrue(flow.done.is_set())
        self.assertGreaterEqual(flow.calls[0][2] - began, 0.15)
        self.assertTrue(any('did not load within' in line for line in self.lines), self.lines)

    def test_the_next_rounds_start_releases_it_also_without_a_game(self):
        for start in (object(), None):
            with self.subTest(start=start):
                flow = Flow()
                worker = netlobby.game_over(flow, {}, Path('run'), True, self.lines.append)
                with mock.patch.object(netlobby, 'wait_for_start', return_value=({'outcome': 'failed'}, start)):
                    self.assertIs(netlobby.round_start(None, None, None, None, self.lines.append)[1], start)
                worker.join(5)
                self.assertTrue(flow.done.is_set())
        self.assertIn("netplay: the ended round's report is made now (this round ended without a game)", self.lines)

    def test_the_last_round_of_the_launcher_releases_it(self):
        held = netlobby.hold_report()
        with mock.patch.object(netlobby, 'run_once', return_value={'outcome': 'played'}), \
                mock.patch.object(netlobby, 'next_round_options', return_value=None):
            netlobby.run_rounds(object(), self.lines.append)
        self.assertTrue(held.is_set())


class StartsOnceTest(unittest.TestCase):
    def setUp(self):
        self.reads = []
        patcher = mock.patch.dict(netlobby.STARTS_READ, clear=True)
        patcher.start()
        self.addCleanup(patcher.stop)
        self.env = {}

    def load(self, install, mode='coop', log=print):
        self.reads.append((str(install), mode, self.env.get(mods.ENV, '')))
        time.sleep(0.05)
        return hoststarts.Table([{'id': 'x4ep1_gamestart_discover', 'story': False}], {'tut': 'a tutorial'},
                                {'x4ep1_gamestart_discover': 'Discover'}, ['x4ep1_gamestart_discover'])

    def table(self, install='C:/X4', mode='coop'):
        return netlobby.starts_table(install, mode, lambda line: None, environ=self.env, load=self.load)

    def test_the_next_rounds_reads_take_the_table_read_before(self):
        first = self.table()
        again = [self.table() for _ in range(3)]   # a resync's next round: a new Flow, the host's mods
        self.assertEqual(len(self.reads), 1)
        for table in again:
            self.assertEqual(table, first)
            self.assertEqual(table.labels, {'x4ep1_gamestart_discover': 'Discover'})
            self.assertEqual(table.listed, {'x4ep1_gamestart_discover'})
            rows, refused = table   # still the (rows, refused) pair
            self.assertEqual(refused, {'tut': 'a tutorial'})

    def test_a_reader_that_changes_its_rows_does_not_change_the_kept_table(self):
        self.table()[0][0]['story'] = True
        self.assertFalse(self.table()[0][0]['story'])

    def test_two_reads_at_once_read_it_once(self):
        out = []
        threads = [threading.Thread(target=lambda: out.append(self.table())) for _ in range(2)]
        for thread in threads:
            thread.start()
        for thread in threads:
            thread.join(5)
        self.assertEqual(len(out), 2)
        self.assertEqual(len(self.reads), 1)

    def test_other_mods_another_mode_or_another_x4_read_it_again(self):
        self.table()
        self.env[mods.ENV] = '[{"folder": "after_the_fall", "path": "C:/X4/extensions/after_the_fall", "sha256": "ab"}]'
        self.table()
        self.table(mode='factions')
        self.table(install='D:/X4')
        self.table()
        self.assertEqual(len(self.reads), 4)

    def test_no_table_is_not_kept(self):
        self.load_none = []
        self.assertIsNone(netlobby.starts_table('C:/X4', 'coop', print, environ=self.env,
                                                load=lambda *a, **k: self.load_none.append(1)))
        self.table()
        self.assertEqual(len(self.reads), 1)
        self.assertEqual(len(self.load_none), 1)

    def test_the_switch_reads_it_every_time(self):
        self.env[netlobby.STARTS_ONCE_SWITCH] = '0'
        self.table()
        self.table()
        self.assertEqual(len(self.reads), 2)


if __name__ == '__main__':
    unittest.main()
