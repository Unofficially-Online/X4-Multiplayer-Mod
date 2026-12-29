"""The hold check after a Resync (resynchold.py; netplay.Flow.arm_resync_hold). Synthetic: no X4, no master."""
import sys
import types
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / 'src'))
sys.path.insert(0, str(ROOT / 'tests'))
from lockstep.launcher import loadview, progress, resynchold  # noqa: E402
from test_report_flow import FlowCase  # noqa: E402


def row(tick, name='STATUS_ROWS'):
    return f'[=ERROR=] 12.00 [X4LAN] NATIVE_GATE {name} tick={tick} why=stride'


class HoldAlone(unittest.TestCase):
    def setUp(self):
        self.said, self.logs = [], []

    def hold(self, host=True, reader=None):
        clock = iter(range(0, 10 ** 6, 2))
        return resynchold.Hold(host, 1, lambda v, t: self.said.append((v, t)), self.logs.append, reader,
                               clock=lambda: next(clock))

    def test_held_after_the_watched_steps(self):
        h = self.hold()
        for t in (1, 60, 599):
            h.line(row(t))
        self.assertEqual(self.said, [])
        h.line(row(600))
        h.line(row(660))
        self.assertEqual(self.said, [('held', resynchold.TEXT['held'])])
        self.assertEqual(h.fields()['state'], 'held')

    def test_a_host_alone_is_not_told_that_it_held(self):
        # 26 Dec, a test game: the friend never came back, the host played alone and read 'held (615 steps equal)'
        h = resynchold.Hold(True, 1, lambda v, t: self.said.append((v, t)), self.logs.append, alone=True)
        h.line(row(610))
        self.assertEqual(self.said, [('alone', resynchold.TEXT['alone'])])
        self.assertTrue(h.done() and 'nothing compared' in self.logs[-1] and not [r for r in self.logs if 'held (' in r])
        h.line(row(700))
        self.assertEqual(len(self.said), 1)

    def test_who_plays_alone(self):
        def start(slot, clients, **empty):
            return types.SimpleNamespace(slot=slot, clients=clients, **empty)
        self.assertTrue(resynchold.nobody_else(start(1, 2, stand_in=(2,))))
        self.assertTrue(resynchold.nobody_else(start(3, 4, stand_in=(1,), open_slots=(2,), gone_at_start=(4,))))
        self.assertFalse(resynchold.nobody_else(start(1, 3, stand_in=(2,))))
        self.assertFalse(resynchold.nobody_else(start(2, 2)))

    def test_a_round_that_ends_before_its_first_step_did_not_hold(self):
        # 25 Dec, a player's game: X4's stop rows without a step said 'Resync held' on the page of a game that never ran
        h = self.hold()
        h.line('[=ERROR=] 9.07 [X4LAN] NATIVE_GATE TRAVEL_DETERMINISM_STOP armed=0 installed=0 tick=18446744073709551615 passes=0')
        self.assertEqual((self.said, h.state, h.step), ([], 'watching', 0))
        h.line(row(600))
        self.assertEqual([v for v, _ in self.said], ['held'])

    def test_no_reader_takes_the_stop_row_for_a_step(self):
        row = 'NATIVE_GATE PATH_PARALLEL_STOP armed=0 tick=18446744073709551615 passes=0'
        for module in (resynchold, loadview, progress):
            self.assertIsNone(module.GATE_TICK.search(row), module.__name__)
            self.assertEqual(module.GATE_TICK.search('NATIVE_GATE PATH_PARALLEL tick=1 order=size tick=18446744073709551615').group(1), '1')

    def test_a_split_inside_says_so_on_the_host(self):
        h = self.hold(host=True)
        h.line(row(30))
        h.desync(42)
        self.assertEqual(h.state, 'checking')
        h.verdict('apart', 42)
        self.assertEqual(self.said[0][0], 'split')
        self.assertIn('Press Resync once more', self.said[0][1])
        self.assertIn('step 42', self.said[0][1])
        h.line(row(700))   # nothing more after the verdict
        self.assertEqual(len(self.said), 1)

    def test_the_joiner_hears_the_host_decides(self):
        h = self.hold(host=False)
        h.verdict('apart', 42)
        self.assertEqual(self.said, [('split', resynchold.TEXT['split_other'].format(tick=42))])

    def test_a_healed_split_is_no_failure(self):
        h = self.hold()
        h.desync(100)
        h.verdict('healed', 100)
        self.assertEqual(h.state, 'watching')
        h.line(row(600))
        self.assertEqual([v for v, _ in self.said], ['held'])

    def test_a_split_never_judged_counts_after_the_rule_s_limit(self):
        h = self.hold()
        h.desync(100)
        h.line(row(650))
        self.assertEqual(self.said, [])
        h.line(row(100 + resynchold.CHECK_MAX_STEPS))
        self.assertEqual([v for v, _ in self.said], ['split'])

    def test_a_split_after_the_watched_steps_is_the_next_desync(self):
        h = self.hold()
        h.line(row(500))
        h.poll()
        h.at_step(650)
        self.assertEqual([v for v, _ in self.said], ['held'])
        self.said.clear()
        h.desync(900)
        self.assertEqual(self.said, [])

    def test_the_relay_s_step_moves_it_on(self):
        ticks = iter([-1, 300, 640])
        h = self.hold(reader=lambda: next(ticks))
        for _ in range(3):
            h.poll()
        self.assertEqual([v for v, _ in self.said], ['held'])

    def test_rows_without_a_step_change_nothing(self):
        h = self.hold()
        h.line('[X4LAN] SOMETHING ELSE tick=900')
        h.line('[X4LAN] NATIVE_GATE STATUS_HELD first=2361 last=2361 ticks=1')
        self.assertEqual((h.step, self.said), (0, []))


class HoldOnTheFlow(FlowCase):
    def test_the_page_and_the_log_say_held(self):
        flow = self.flow()
        flow.arm_resync_hold(True, 2)
        flow.client_line(1, row(300))
        flow.client_line(1, row(610))
        hold = self.fields(flow).get('resync_hold')
        self.assertEqual((hold['state'], hold['round']), ('held', 2))
        self.assertIn(resynchold.TEXT['held'], flow.state.view()[2])
        self.assertTrue(any('resync hold: round 2: held' in line for line in self.logs))

    def test_alone_the_page_does_not_say_back_in_sync(self):
        flow = self.flow()
        flow.state.stick(resync={'phase': 'back', 'text': 'started'})
        flow.arm_resync_hold(True, 2, alone=True)
        flow.client_line(1, row(610))
        self.assertEqual((self.fields(flow)['resync']['text'], self.fields(flow)['resync_hold']['state']), ('started', 'alone'))
        self.assertIn(resynchold.TEXT['alone'], flow.state.view()[2])

    def test_a_split_on_the_flow_reaches_the_hold(self):
        flow = self.flow()
        flow.arm_resync_hold(True, 1)
        flow.client_line(1, row(30))
        flow.client_line(1, '[=ERROR=] [X4LAN] SYNCVIEW_SPLIT kind=apart start=42 last=103 steps=62 why=stays')
        hold = self.fields(flow).get('resync_hold')
        self.assertEqual((hold['state'], hold['tick']), ('split', 42))
        self.assertIn('did not hold', hold['text'])


if __name__ == '__main__':
    unittest.main()
