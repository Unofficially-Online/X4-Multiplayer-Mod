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

    def __init__(self, lose, delay=5, **barrier):
        self.lose, self.sent, self.held = lose, {}, set()
        self.b = b = ngj.AdaptiveJoinBarrier(
            TOKEN, absent=(3,), clients=3, ticks=2000, kmax=KMAX, kmin=delay - 1, tick_hz=30, samples=2, measure_seconds=1.0,
            stall_drop_ms=15000.0, hold_seconds=0.0, **barrier,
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
    def join(self, lose, delay=5, session=None):
        s = session or Session(lose, delay)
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
        self.assertEqual((s.b.dropped, sorted(s.b.absent)), ({}, sorted(s.b.rejoin_dropped)))
        return s

    def test_another_player_drops_out_while_the_joiner_loads(self):
        """28 Dec, a server's game: friend 3 was loading the server's file when player 2 was let go, whose own word of the save had
        not come yet: 'refused_by_relay:saver_dropped', and friend 3 stood there without a word."""
        s = Session(lambda permit, times: False, rejoin=(2,))
        self.assertEqual((s.b.join.savers, sorted(s.b.join.saved)), ([1, 2], [1]))
        s.b.kick(2, s.now)
        self.assertEqual((s.b.join.state, s.b.join.failure), ('saved', None))
        s.players(s.b.released + 5)
        self.assertEqual(sorted(self.join(None, session=s).b.absent), [2])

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


class AJoinThatIsOver(unittest.TestCase):
    """Its X4 has loaded meanwhile and reports for the first time."""
    def ended(self, why):
        s = Session(lambda permit, times: False)
        s.b.join.fail(why, s.now)
        s.b.take_notices()
        s.players(s.b.released + 3)
        return s

    def test_its_x4_is_told(self):
        for why, word in (('refused_by_relay:saver_dropped', 'NGDROP'), ('joiner_lost:never_reported', 'NGDROP'),
                          ('mismatch:digest_tick_20', 'NGSTOP')):
            with self.subTest(why=why):
                s = self.ended(why)
                for _ in range(2):   # each report: the first answer may be lost
                    self.assertEqual(s.b.receive(s.report(3, s.save), ADDRESS[3], s.now),
                                     [(ADDRESS[3], f'{word}|5|{TOKEN}|3|{s.save}'.encode('ascii'))])
                said = [line for line in s.b.take_notices() if 'told_over' in line]
                self.assertEqual(said, [f'NATIVE_GATE JOIN slot=3 told_over tick={s.save} reason={why}'])
                before = s.b.released
                s.players(before + 3)
                self.assertEqual((s.b.released, s.b.failed), (before + 3, None))   # the others play on

    def test_the_next_join_of_that_place_is_a_join_like_the_first(self):
        s = self.ended('joiner_lost:never_reported')
        s.b.receive(s.report(3, s.save), ADDRESS[3], s.now)
        old = s.save
        s.b.receive(ngj.message('NGJOIN', TOKEN, 3, 'fedcba9876543210'), ADDRESS[3], s.now)
        self.assertEqual((len(s.b.joins), s.b.join.state), (2, 'queued'))
        self.assertEqual(s.b.receive(s.report(3, old), ADDRESS[3], s.now), [])

    def test_a_place_nobody_joined_and_another_game_get_no_word(self):
        b = Session(lambda permit, times: False).b
        b.joins.clear()
        b.join = None
        self.assertEqual(ngj.join_over(b, 3, 20, 5, ADDRESS[3]), [])
        s = self.ended('joiner_lost:never_reported')
        other = s.report(3, s.save).replace(TOKEN.encode('ascii'), b'b' * 32)
        self.assertEqual(s.b.receive(other, ADDRESS[3], s.now), [])


class NotNow(unittest.TestCase):
    def test_a_join_before_the_game_begins_is_left_without_a_word(self):
        # 27 Dec, a server's game begun again after a crash: the player was back before the server's X4 had loaded, got
        # 'failed busy', and its launcher gave the join up for good. Without a word it asks again every second.
        b = ngj.AdaptiveJoinBarrier(TOKEN, absent=(3,), clients=3, ticks=2000, kmax=KMAX, kmin=4, tick_hz=30, samples=2,
                                    measure_seconds=1.0, stall_drop_ms=15000.0, hold_seconds=0.0)
        ask = ngj.message('NGJOIN', TOKEN, 3, '0123456789abcdef')
        self.assertEqual((b.receive(ask, ADDRESS[3], 1.0), b.join), ([], None))

    def test_a_second_player_waits_without_a_word_until_the_first_is_in(self):
        s = Session(lambda permit, times: False)
        other = ngj.message('NGJOIN', TOKEN, 2, 'fedcba9876543210')
        self.assertEqual(s.b.receive(other, ('127.0.0.1', 6002), s.now), [])
        self.assertEqual(s.b.join.slot, 3)


class WhoLives(unittest.TestCase):
    def test_a_friend_who_catches_up_keeps_no_dead_hosts_game(self):
        """The lobby server ends a game without a step once no player's launcher says any more that his X4 lives
        (serve.Words). The launcher of the friend who catches up goes on saying so: he must not count."""
        s = Session(lambda permit, times: False)

        def says(slot):
            s.b.receive(f'NGALIVE|5|{TOKEN}|{slot}|1'.encode('ascii'), ADDRESS[slot], s.now)
        for slot in (1, 2, 3):
            says(slot)
        self.assertEqual((s.b.join.slot, s.b.status(s.now)['alive']), (3, [1, 2]))
        s.now += 11   # the PCs of the two who play are gone
        says(3)
        self.assertEqual(s.b.status(s.now)['alive'], [])


if __name__ == '__main__':
    unittest.main()
