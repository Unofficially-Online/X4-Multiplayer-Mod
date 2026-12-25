"""A join on a line that loses packets (tools/dev/native_gate_join.py): each permit of the catch-up comes again when asked for.

The relay's own class with a joiner written here: it keeps the permits it got, steps only on a held one, and while it waits sends
the reports of its window again, as core/net/adaptive.h does. No X4, no socket."""
import struct
import sys
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / 'tools/dev'))
sys.path.insert(0, str(ROOT / 'src'))

import native_gate_join as ngj  # noqa: E402

TOKEN, KMAX = 'a' * 32, 8
ADDRESS = {slot: ('127.0.0.1', 5000 + slot) for slot in (1, 2, 3)}


class Session:
    """Two players in step and a third who joins; `lose(permit, times)` says whether a datagram to the joiner is lost."""

    def __init__(self, lose, delay=5):
        self.lose, self.sent, self.held = lose, {}, set()
        self.b = b = ngj.AdaptiveJoinBarrier(
            TOKEN, absent=(3,), clients=3, ticks=2000, kmax=KMAX, kmin=delay - 1, tick_hz=30, samples=2, measure_seconds=1.0,
            stall_drop_ms=15000.0, hold_seconds=0.0,
            join_options={'lead': 4, 'handover_gap': 5, 'handover_lead': 4, 'savers': [1]})
        self.clock, self.now = {0: (100.0, 200.0)}, 10.0
        for slot in (1, 2):
            b.receive(self.report(slot, 0), ADDRESS[slot], self.now)
        for _ in range(3):
            self.now += .1
            for address, packet in b.poll(self.now):
                f = packet.decode('ascii').split('|')
                if f[0] == 'NGPING':
                    b.receive(f'NGPONG|5|{TOKEN}|{f[3]}|{f[4]}|0'.encode('ascii'), address, self.now + .02)
        self.now += .2
        b.poll(self.now)
        self.players(11)
        b.receive(ngj.message('NGJOIN', TOKEN, 3, '0123456789abcdef'), ADDRESS[3], self.now)
        self.tick = self.save = b.join.save_tick
        self.players(self.save + 1)
        saved = ngj.encode_record(ngj.OP_SAVED, 3, self.save, size=4096, package=b'\x11' * 32, portable=b'\x22' * 16)
        self.players(self.save + 2, ngj.record_blob(saved))
        self.players(self.save + 40)

    def report(self, slot, tick, blob=''):
        if tick not in self.clock:
            game, real = self.clock[tick - 1]
            self.clock[tick] = (game + 1 / self.b.rate_at(tick), real + 1 / self.b.rate_at(tick))
        game, real = (struct.pack('>d', value).hex() for value in self.clock[tick])
        return f'NGSTATE|5|{TOKEN}|{slot}|{tick}|{game}|{real}|{"b" * 64}|3|{int(tick > 0)}|{blob}'.encode('ascii')

    def players(self, upto, blob=''):
        """The two players' steps up to `upto`; what the relay sends the joiner meanwhile is taken too."""
        while self.b.released < upto:
            before = self.b.released
            self.now += .033
            for slot in (1, 2):
                self.take(self.b.receive(self.report(slot, before + 1, blob if slot == 1 else ''), ADDRESS[slot], self.now))
            self.take(self.b.poll(self.now))
            if self.b.released == before:
                return

    def take(self, out):
        for address, packet in out:
            f = packet.decode('ascii').split('|')
            if address == ADDRESS[3] and f[0] == 'NGGO':
                permit = int(f[4])
                self.sent[permit] = self.sent.get(permit, 0) + 1
                if not self.lose(permit, self.sent[permit]):
                    self.held.add(permit)

    def step(self):
        """The joiner's next step: its report, then the permit of the step after it; False when it never comes."""
        self.now += .005
        self.take(self.b.receive(self.report(3, self.tick), ADDRESS[3], self.now))
        for _ in range(20):
            if self.tick + 1 in self.held:
                self.tick += 1
                return True
            self.now += .1
            for tick in range(max(self.save, self.tick - KMAX), self.tick + 1):
                self.take(self.b.receive(self.report(3, tick), ADDRESS[3], self.now))
            self.players(self.b.released + 1)
        return False


class LostPermitsOfAJoinTests(unittest.TestCase):
    def join(self, lose, delay=5):
        s = Session(lose, delay)
        self.assertEqual(s.b.join.state, 'saved', s.b.take_notices())
        while s.b.join.state != 'joined':
            self.assertTrue(s.step(), f'step {s.tick + 1} never came: save {s.save}, state {s.b.join.state}, '
                                      f'handover {s.b.join.handover}, delay {delay}')
            s.players(s.b.released + (s.tick % 3 == 0))
            self.assertLess(s.tick, 1500)
        for _ in range(3 * KMAX):   # its first steps as a player like the others: the permits its catch-up freed are still coming
            self.assertTrue(s.step(), f'step {s.tick + 1} never came after the handover at {s.b.handovers[3]}, delay {delay}')
            s.players(s.b.released + 1)
        self.assertFalse(s.b.failed)
        self.assertEqual((s.b.dropped, sorted(s.b.absent)), ({}, []))
        return s

    def test_a_clean_line_joins(self):
        s = self.join(lambda permit, times: False)
        self.assertGreater(s.b.handovers[3], s.save)

    def test_a_permit_of_the_first_answer_is_lost(self):
        """The save step's report brings the whole window; each datagram of it lost once, alone and together."""
        for delay in (2, 5, 8):
            for lost in range(delay):
                with self.subTest(delay=delay, lost=lost):
                    first = {}
                    self.join(lambda permit, times: first.setdefault('at', permit) + lost == permit and times == 1, delay)
            with self.subTest(delay=delay, lost='all'):
                self.join(lambda permit, times: times == 1 and permit <= first['at'] + delay, delay)

    def test_every_permit_is_lost_once(self):
        for delay in (2, 5, 8):
            for parts in (1, 2, 7):
                with self.subTest(delay=delay, parts=parts):
                    self.join(lambda permit, times: times == 1 and permit % parts == 0, delay)

    def test_a_permit_is_lost_twice(self):
        self.join(lambda permit, times: times <= 2 and permit % 5 == 0)

    def test_another_address_gets_no_answer(self):
        s = self.join(lambda permit, times: False)
        for tick in (s.save, s.save + 1, s.b.handovers[3] - 1):
            self.assertEqual(s.b.asked_again(3, tick, ('127.0.0.1', 6000)), [])
            self.assertEqual(s.b.receive(s.report(3, tick), ('127.0.0.1', 6000), s.now), [])


if __name__ == '__main__':
    unittest.main()
