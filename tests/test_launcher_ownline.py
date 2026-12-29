"""The host's own internet connection is down for some seconds (26 Dec): its relay hears nobody, its launcher asks the lobby
server once and tells the relay (launcher/ownline.py; the relay's half: test_native_gate_adaptive.py)."""
import sys
import tempfile
import threading
import time
import unittest
from pathlib import Path
from types import SimpleNamespace

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / 'src'))
sys.path.insert(0, str(ROOT / 'tools/dev'))
from lockstep.launcher import masterclient, ownline, session  # noqa: E402
from native_gate_adaptive import OWN_LINE_S, SILENT_BOUNDS, AdaptiveBarrier  # noqa: E402

SILENT = 'NATIVE_GATE BUSY slot=2 tick=1200 waited_ms=15003 why=silent drop_after_s=30 at=2026-12-26T09:00:00Z'


class OwnLineTests(unittest.TestCase):
    def setUp(self):
        self.folder = tempfile.TemporaryDirectory()
        self.addCleanup(self.folder.cleanup)
        self.control = Path(self.folder.name) / session.RELAY_CONTROL
        self.rows, self.asked = [], 0

    def watch(self, answer, wait=2.0):
        def ask():
            self.asked += 1
            return answer() if callable(answer) else answer
        return ownline.Watch(ask, self.control, self.rows.append, wait)

    def settle(self):
        for thread in threading.enumerate():
            if thread.name == 'own-line':
                thread.join(10)
        return self.control.read_text() if self.control.exists() else ''

    def test_a_server_that_does_not_answer_is_this_pcs_own_line(self):
        watch = self.watch(False)
        watch.relay_line(SILENT)
        self.assertEqual(self.settle(), 'ownline\n')
        for other in (SILENT.replace('slot=2', 'slot=3'), SILENT):   # once per silence, however many are missing
            watch.relay_line(other)
        self.assertEqual((self.settle(), self.asked), ('ownline\n', 1))
        watch.relay_line(SILENT.replace('tick=1200', 'tick=4000'))   # the next silence
        self.assertEqual((self.settle(), self.asked), ('ownline\nownline\n', 2))

    def test_an_answer_or_no_question_leaves_all_as_it_was(self):
        for answer in (True, None):
            self.watch(answer).relay_line(SILENT)
            self.assertEqual(self.settle(), '')
        self.assertEqual(self.asked, 2)

    def test_a_busy_player_is_not_asked_about(self):
        watch = self.watch(False)
        for line in (SILENT.replace('silent', 'busy'), SILENT.replace('BUSY', 'DROP'), 'NATIVE_GATE STALL slot=2 tick=1200'):
            watch.relay_line(line)
        self.assertEqual((self.settle(), self.asked), ('', 0))

    def test_a_question_that_hangs_is_no_answer_and_holds_nothing_up(self):
        began = time.monotonic()
        self.watch(lambda: time.sleep(3) or True, wait=0.3).relay_line(SILENT)
        self.assertLess(time.monotonic() - began, 0.2)
        self.assertEqual(self.settle(), 'ownline\n')

    def test_the_question(self):
        beat = SimpleNamespace(answered_at=time.monotonic())
        def server(error=None):
            def probe():
                if error:
                    raise error
                return {}
            return SimpleNamespace(clock_probe=probe)
        down = masterclient.MasterError('unreachable', 'timed out', 0)
        self.assertIs(ownline.question(server(), lambda: beat)(), True)
        self.assertIs(ownline.question(server(down), lambda: beat)(), False)
        self.assertIs(ownline.question(server(masterclient.MasterError('slow_down', '', 429)), lambda: beat)(), True)
        for silent in (None, SimpleNamespace(answered_at=None), SimpleNamespace(answered_at=time.monotonic() - 200)):
            self.assertIsNone(ownline.question(server(down), lambda: silent)())   # it was silent before: nothing is said
        seldom = SimpleNamespace(answered_at=time.monotonic() - 200, forgotten=True, period=lambda: 300)
        self.assertIs(ownline.question(server(down), lambda: seldom)(), False)   # a server started again under this game

    def test_the_answer_comes_before_the_guests_are_let_go(self):
        self.assertLess(session.PLAY_STALL_DROP_S + ownline.ANSWER_S + 2, SILENT_BOUNDS * session.PLAY_STALL_DROP_S)

    def test_the_relays_row_is_told_in_the_log(self):
        barrier = AdaptiveBarrier('a' * 32, ticks=100, clients=2, kmax=4, tick_hz=30, stall_drop_ms=15000, busy_drop_ms=120000)
        barrier.stalled = lambda now: (10, 20.0, [2])
        barrier.alive_at, barrier.heard = {2: 0.0}, {1: 20.0, 2: 0.0}
        self.assertTrue(barrier.own_line_word(20.0))
        self.assertFalse(barrier.own_line_word(21.0))   # one word a wait
        row = [n for n in barrier.take_notices() if ' OWN_LINE ' in n]
        self.watch(None).relay_line(row[0])
        self.assertEqual(len(self.rows), 1)
        self.assertIn('the internet connection of THIS PC is down', self.rows[0])
        self.assertIn(f'up to {OWN_LINE_S:g} s', self.rows[0])


if __name__ == '__main__':
    unittest.main()
