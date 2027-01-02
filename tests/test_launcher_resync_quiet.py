"""No report work in a resync (resync-time-13, 19 Dec: the owner's 5-minute resync; rejoin.resync_running): while a
resync runs on this PC (its timetable rejoin.RESYNC_T0, from the first mark to the continued game's first step) the
ended round's report, the queue's sending, a desync report's next part, the records for the host, the whole logs of a
report and the background capture of a first game wait; the session save's pack takes the fast preset. Synthetic:
fakes for the flow, the master and the files; no X4."""
import sys
import threading
import time
import types
import unittest
from pathlib import Path
from unittest import mock

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / 'src'))
sys.path.insert(0, str(Path(__file__).resolve().parent))
from lockstep.launcher import nethost, netlobby, netplay, rejoin, savepack  # noqa: E402
import test_launcher_netprep as netprep_tests  # noqa: E402  (its fixture; the module's own tests are not collected here)


class ResyncRuns(unittest.TestCase):
    """RESYNC_T0 set as a press sets it; cleared again after each test."""

    def setUp(self):
        self.saved = (rejoin.RESYNC_T0[0], set(rejoin.RESYNC_SEEN), rejoin.RESYNC_QUIET_POLL_S)
        rejoin.RESYNC_T0[0] = None   # no resync left running by an earlier test
        rejoin.RESYNC_QUIET_POLL_S = 0.02

    def tearDown(self):
        rejoin.RESYNC_T0[0] = self.saved[0]
        rejoin.RESYNC_SEEN.clear()
        rejoin.RESYNC_SEEN.update(self.saved[1])
        rejoin.RESYNC_QUIET_POLL_S = self.saved[2]

    def press(self):
        rejoin.RESYNC_T0[0] = None
        rejoin.resync_begin()

    def first_step(self):
        rejoin.resync_step(lambda text: None, 'load_step', end=True)


class Gate(ResyncRuns):
    def test_running_from_the_first_mark_to_the_first_step(self):
        self.assertFalse(rejoin.resync_running())
        self.press()
        self.assertTrue(rejoin.resync_running())
        self.first_step()
        self.assertFalse(rejoin.resync_running())

    def test_a_resync_that_never_reached_its_first_step_holds_nothing_after_the_cap(self):
        rejoin.RESYNC_T0[0] = 100.0
        self.assertTrue(rejoin.resync_running(clock=lambda: 100.0 + rejoin.RESYNC_QUIET_MAX_S - 1))
        self.assertFalse(rejoin.resync_running(clock=lambda: 100.0 + rejoin.RESYNC_QUIET_MAX_S + 1))

    def test_the_wait_ends_at_the_first_step_or_its_stop(self):
        self.assertLess(rejoin.wait_resync_quiet(), 0.05)   # no resync: no wait
        self.press()
        threading.Timer(0.2, self.first_step).start()
        self.assertGreaterEqual(rejoin.wait_resync_quiet(), 0.15)
        self.press()
        stop = threading.Event()
        threading.Timer(0.1, stop.set).start()
        began = time.monotonic()
        rejoin.wait_resync_quiet(stop=stop)
        self.assertLess(time.monotonic() - began, 2.0)
        self.assertTrue(rejoin.resync_running())

    def test_this_pcs_own_end_alone_holds_nobody(self):
        """Who lost his line and sends a report by hand then: its whole logs go now, not ten minutes later."""
        def waited(most):
            stop = threading.Event()
            threading.Timer(most, stop.set).start()
            return rejoin.wait_resync_quiet(stop=stop)
        self.press()
        rejoin.resync_step(lambda text: None, 'stopped')
        self.assertLess(waited(0.5), 0.3)
        rejoin.resync_step(lambda text: None, 'start_told')                 # the host continues the game: a resync now
        self.assertGreaterEqual(waited(0.2), 0.15)


class Flow:
    """flow.game_over that notes when it ran."""

    def __init__(self):
        self.at = None
        self.done = threading.Event()

    def game_over(self, result, run_dir=None):
        self.at = 'running' if rejoin.resync_running() else 'after'
        self.done.set()


class EndedRoundReport(ResyncRuns):
    """The ended round's report has ONE wait: netlobby's hold (hold_report / release_reports, X4MP_REPORT_AFTER_START):
    while the resync's continue is prepared it is not made; the next round's game loading (round_start) makes it."""

    def setUp(self):
        super().setUp()
        self.addCleanup(netlobby.release_reports)   # never a held report left for another test

    def test_the_ended_rounds_report_waits_for_the_next_rounds_game(self):
        for handed, beside in ((True, False), (False, True)):   # in place / X4 restarted
            self.press()
            flow, lines = Flow(), []
            with mock.patch.dict('os.environ', {netlobby.REPORT_HOLD_SWITCH: '1'}):
                worker = netlobby.game_over(flow, {'outcome': 'desync'}, Path('run'), handed, lines.append,
                                            beside=beside)
            self.assertFalse(flow.done.wait(0.3))   # the resync runs, its continue is prepared: not made yet
            self.assertEqual(netlobby.release_reports(lines.append, "this round's game loads"), 1)
            worker.join(5)
            self.assertTrue(flow.done.is_set())
            self.assertTrue(any("is made now (this round's game loads)" in line for line in lines), lines)
            self.first_step()

    def test_without_a_resync_it_is_made_at_once_as_before(self):
        flow = Flow()
        self.assertIsNone(netlobby.game_over(flow, {'outcome': 'desync'}, Path('run'), False, print))
        self.assertEqual(flow.at, 'after')


def flow_self(**more):
    """The fields of netplay.Flow its report methods use (the unbound methods run on it)."""
    master = mock.Mock(return_value=(None, ''))
    fields = dict(report_folder=lambda: Path('reports'), playing=lambda: False, replaced=lambda: False, auto_sending=False,
                  report_settings={'auto': True}, master=master, auto_refused=lambda: False, save_reports_on=lambda: True, log=print,
                  host_on=lambda: True, state=types.SimpleNamespace(phase='idle'), net={},
                  config=types.SimpleNamespace(master_url='http://127.0.0.1:9'))
    fields.update(more)
    return types.SimpleNamespace(**fields)


class Sending(ResyncRuns):
    def test_the_queue_is_not_sent_while_a_resync_runs(self):
        me = flow_self()
        with mock.patch('lockstep.launcher.report.queued', return_value=[(Path('r.zip'), {'meta': {}})]), \
                mock.patch('lockstep.launcher.report.send_queue', return_value=[]) as send:
            self.press()
            self.assertEqual(netplay.Flow.send_auto_queue(me), [])
            send.assert_not_called()
            me.master.assert_not_called()
            self.first_step()
            netplay.Flow.send_auto_queue(me)
            send.assert_called_once()
            may_send = send.call_args.kwargs['may_send']
            self.assertTrue(may_send())
            self.press()   # a resync begins while the queue goes: the next report waits
            self.assertFalse(may_send())

    def test_no_record_for_the_host_while_a_resync_runs(self):
        me = flow_self()
        self.assertTrue(netplay.Flow.host_may_send(me, False))
        self.press()
        self.assertFalse(netplay.Flow.host_may_send(me, False))
        self.assertFalse(netplay.Flow.host_may_send(me, True))   # a problem's record too: after the first step
        self.first_step()
        self.assertTrue(netplay.Flow.host_may_send(me, True))

    def test_no_desync_part_is_made_while_a_resync_runs(self):
        sources = mock.Mock(return_value=None)
        me = flow_self(desync_sources=sources)
        job = types.SimpleNamespace()
        self.press()
        self.assertEqual(netplay.Flow.desync_part(me, job, 2), ('later', netplay.RESYNC_LATER_LINE))
        sources.assert_not_called()
        self.first_step()
        self.assertIsNone(netplay.Flow.desync_part(me, job, 2))   # as before: its sources asked
        sources.assert_called_once()


class Preset(ResyncRuns):
    def setUp(self):
        super().setUp()
        self.uplink = nethost.UPLINK['bps']

    def tearDown(self):
        nethost.UPLINK['bps'] = self.uplink
        super().tearDown()

    def test_a_slow_uplink_takes_the_slow_preset_only_outside_a_resync(self):
        nethost.UPLINK['bps'] = nethost.SLOW_UPLINK_BPS // 4
        self.assertEqual(nethost.pack_preset(True), savepack.XZ_SLOW_PRESET)
        self.press()
        self.assertEqual(nethost.pack_preset(True), savepack.XZ_PRESET)


class BackgroundCapture(netprep_tests.PreparerCase):
    def setUp(self):
        super().setUp()
        self.saved = rejoin.RESYNC_T0[0]
        rejoin.RESYNC_T0[0] = None

    def tearDown(self):
        rejoin.RESYNC_T0[0] = self.saved
        super().tearDown()

    def test_no_background_capture_while_a_resync_runs(self):
        preparer = self.preparer()
        rejoin.RESYNC_T0[0] = time.monotonic()
        self.assertEqual(preparer.step(), 'a resync runs')
        self.assertEqual(self.made, [])
        rejoin.RESYNC_T0[0] = None
        self.assertIsNone(preparer.step())
        self.wait_for(preparer, 'done')
        self.assertEqual(len(self.made), 1)


if __name__ == '__main__':
    unittest.main()
