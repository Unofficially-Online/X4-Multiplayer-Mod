"""The dynamic step rate, relay side (tools/dev/native_gate_tick_rate.py, native_gate_relay.py --tick-dynamic): the schedule
and its clock, the policy (down, up, hysteresis, behind, holds), and whole sessions of simulated clients over protocols 4
and 5 that follow the permits' rate entries the way core/tick_rate.h does, with every step checked by the relay. No game."""
from pathlib import Path
import os
import struct
import subprocess
import sys
import unittest
from unittest import mock

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT/'tools/dev'))
import native_gate_relay as relay  # noqa: E402
import native_gate_adaptive as adaptive  # noqa: E402
import native_gate_tick_rate as tick_rate  # noqa: E402
TOKEN = 'a'*32
FINE = tuple(range(20, 61))          # every integer rate (the tickrates branch)
COARSE = (35, 30, 25, 20)


def addr(slot):
    return ('127.0.0.1', 10000+slot)


class ScheduleTests(unittest.TestCase):
    def test_rate_and_elapsed_follow_the_entries(self):
        s = tick_rate.RateSchedule(30)
        self.assertEqual((s.epoch, s.rate_at(0), s.rate_at(500), s.field(0)), (0, 30, 30, ''))
        self.assertEqual(s.elapsed(90), 90/30)
        self.assertEqual(s.add(101, 25), (1, 101, 25))
        self.assertEqual(s.add(301, 28), (2, 301, 28))
        with self.assertRaises(ValueError):
            s.add(301, 30)
        self.assertEqual([s.rate_at(t) for t in (1, 100, 101, 300, 301, 10**6)], [30, 30, 25, 25, 28, 28])
        self.assertEqual((s.field(1), s.field(2)), ('~1.101.25', '~2.301.28'))
        total = 0.0
        for t in range(1, 1001):
            total += 1/s.rate_at(t)
            self.assertAlmostEqual(s.elapsed(t), total, delta=1e-9)

    def test_an_entry_comes_before_any_client_can_run_its_step(self):
        """A client runs up to a whole forwarding window past the permits it holds: the announcement must lie beyond it."""
        self.assertGreater(tick_rate.LEAD, adaptive.FORWARD_MAX)
        gate = (ROOT/'src/native/engine/core/tick_rate/types.h').read_text()
        self.assertIn(f'#define TRATE_LEAD {tick_rate.LEAD}u', gate)

    def test_hours_of_changing_rates_keep_an_honest_clock_inside_the_check(self):
        """X4 adds 1/hz to its clock step by step, rounding each time; the relay sums the schedule. Four hours, a change a minute."""
        s, real, start, tick = tick_rate.RateSchedule(30), 1234.567, 1234.567, 0
        for minute in range(240):
            hz = 23+minute*7 % 13
            if tick:
                s.add(tick+1, hz)
            hz = s.rate_at(tick+1)
            for _ in range(60*hz):
                tick += 1
                real += 1/hz
            self.assertTrue(relay.elapsed_real_equal([real, real], [start, start], tick, hz, s.elapsed(tick)), minute)
        self.assertFalse(relay.elapsed_real_equal([real+1/30], [start], tick, hz, s.elapsed(tick)))

    def test_range_and_load_parsing(self):
        self.assertEqual(tick_rate.parse_range('20:35', relay.TICK_RATES), (20, 35))
        self.assertEqual(tick_rate.parse_range('20:120', relay.TICK_RATES), (20, 120))
        for bad in ('35:20', '20', '20:121', '19:35', 'a:b', '20:35:40'):
            with self.assertRaises(ValueError):
                tick_rate.parse_range(bad, relay.TICK_RATES)
        f = f'NGLOAD|1|{TOKEN}|3|900|31000|30|40000|30|3500'.split('|')
        self.assertEqual(tick_rate.parse_load(f), (3, 900, 31000, 30, 40000, 30, 3500))
        for bad in (f'NGLOAD|2|{TOKEN}|3|900|31000|30|40000|30|0', f'NGLOAD|1|{TOKEN}|3|900|31000|0|40000|30|0',
                    f'NGLOAD|1|{TOKEN}|3|900|031000|30|40000|30|0', f'NGLOAD|1|{TOKEN}|3|900|31000|30|40000|30',
                    f'NGLOAD|1|{TOKEN}|3|900|-1|30|40000|30|0'):
            self.assertIsNone(tick_rate.parse_load(bad.split('|')))


class Room:
    """A session in real time against the policy: each PC's work per step (ms, a function of the time), what an extra frame
    costs it, and the entry's way (about 28 steps until every client runs it)."""
    def __init__(self, policy, hz, work, frame_ms=4.0, seed=7, noise=0.0, net=None):
        import random
        self.p, self.hz, self.work, self.frame, self.net = policy, hz, work, frame_ms, net
        self.random, self.noise = random.Random(seed), noise
        self.now, self.pending, self.changes, self.slow_s = 0.0, None, [], 0.0

    def run(self, seconds):
        end = self.now+seconds
        while self.now < end:
            self.now += 0.5
            if self.pending and self.now >= self.pending[0]:
                self.hz, self.pending = self.pending[1], None
            made = self.hz
            for slot, work in self.work.items():
                ms = work(self.now)*(1+self.random.uniform(-self.noise, self.noise))
                made = min(made, 1000/ms)
                self.p.load(slot, self.now, 0, int(1000*ms), 15, int(1300*ms), self.hz, int(1000*self.frame))
            self.slow_s += 0.5 if made < 0.97*self.hz else 0.0
            target = self.p.decide(self.now, self.hz, tuple(self.work), measured_hz=made, net_max_hz=self.net, rates=FINE,
                                   blocked=self.pending is not None)
            if target is not None:
                self.changes.append((self.now, self.hz, target, self.p.last['why']))
                self.pending = (self.now+28/made, target)
        return self.hz


class PolicyTests(unittest.TestCase):
    def test_the_measured_game_of_6_dec_runs_at_real_time_with_extra_frames(self):
        """35 steps a second, 36 ms of work on player 2: 0.75 of real time and no extra frame. Down in two seconds, and it stays."""
        r = Room(tick_rate.RatePolicy(20, 60, gentle=False, frames=1.0), 35, {1: lambda t: 24.0, 2: lambda t: 35.5})   # the old reserve
        r.run(2.5)
        self.assertLessEqual(r.hz, 28)
        hz = r.run(60)
        self.assertIn(hz, (23, 24, 25))
        self.assertLess(hz*(35.5+4.0*0.95), 1000)                    # real time with an extra frame a step
        self.assertLess(r.slow_s, 4.0)
        self.assertEqual((r.p.last['slot'], r.p.last['limit']), (2, 'a'))
        n = len(r.changes)
        r.run(600)
        self.assertEqual(len(r.changes), n)

    def test_the_reserve_given_to_the_steps(self):
        """13 Dec (the owner: "lets give the reserve to the simulation"): the same game without the frame reserve runs
        26-27 steps a second at real time (the steps alone fit), stays there, and the old reserve comes back by the knob
        and at run time (set_frames, the relay's 'rate frames F')."""
        self.assertEqual(tick_rate.FRAMES, 0.0)
        self.assertEqual(tick_rate.RatePolicy(20, 60, gentle=False).frames, 0.0)
        r = Room(tick_rate.RatePolicy(20, 60, gentle=False), 35, {1: lambda t: 24.0, 2: lambda t: 35.5})
        hz = r.run(62.5)
        self.assertIn(hz, (26, 27))
        self.assertLessEqual(hz*35.5, 0.98*1000)                      # real time, the steps alone
        self.assertLess(r.slow_s, 4.0)
        n = len(r.changes)
        r.run(600)
        self.assertEqual(len(r.changes), n)
        r.p.set_frames(1.0)
        self.assertIn(r.run(30), (23, 24, 25))                        # the reserve back: down again
        for bad in (-0.1, 1.6):
            with self.assertRaises(ValueError):
                r.p.set_frames(bad)
        # Only the shared reserve is scaled: the gap between keeping and rising stays (no hunting at any scale).
        for hz in (20, 25, 30, 43, 60):
            for s in (0.0, 0.5, 1.0):
                self.assertAlmostEqual(tick_rate.room_frames(hz, s)-tick_rate.keep_frames(hz, s),
                                       tick_rate.room_frames(hz)-tick_rate.keep_frames(hz))

    def test_the_gentle_rule(self):
        """F3 (13 Dec): a step down goes to the highest rate that fits at KEEP, and a step up taken back doubles the wait to
        go up only to GENTLE_UP_WAIT_MAX_S. A spike of two heavy windows from 31 a second (33 ms): the old rule falls to the
        midpoint rate, the gentle one to the rate that fits; after flips the up wait stays within 20 s."""
        work = {1: lambda t: 24.0, 2: lambda t: 33.0 if 60 <= t < 61.5 else 26.0}
        old = Room(tick_rate.RatePolicy(20, 60, gentle=False), 31, work)
        soft = Room(tick_rate.RatePolicy(20, 60), 31, work)
        old.run(59.5); soft.run(59.5)
        old.run(2.5); soft.run(2.5)
        self.assertGreater(soft.hz, old.hz)                           # a stall cluster of 1.5 s: no step down at all
        self.assertGreaterEqual(soft.hz, 30)
        # A lasting load still takes it down, within 2.5 s, to the rate that fits at KEEP (and no lower than the old rule).
        heavy = {1: lambda t: 24.0, 2: lambda t: 33.0 if t >= 60 else 26.0}
        old = Room(tick_rate.RatePolicy(20, 60, gentle=False), 31, heavy)
        soft = Room(tick_rate.RatePolicy(20, 60), 31, heavy)
        old.run(59.5); soft.run(59.5)
        old.run(3.0); soft.run(3.0)
        self.assertLess(soft.hz, 31)
        self.assertGreaterEqual(soft.hz, old.hz)
        step = (33.0*15-1.3*33.0)/14                                  # the policy's busy: the window's longest step left out
        self.assertLessEqual(soft.hz*step, 1000*tick_rate.KEEP)
        p = tick_rate.RatePolicy(20, 60, gentle=True)
        p.last = {'why': 'down'}
        for i in range(8):
            p.last_up = 100.0*i
            p.last['why'] = 'down'
            p.chosen(100.0*i+1, 25)
        self.assertEqual(p.up_wait, tick_rate.GENTLE_UP_WAIT_MAX_S)

    def test_heavy_and_light_again(self):
        r = Room(tick_rate.RatePolicy(20, 60, gentle=False), 25, {1: lambda t: 12.0, 2: lambda t: 38.0 if 120 <= t < 180 else 16.0}, noise=0.05)
        up = r.run(119.5)
        self.assertGreaterEqual(up, 42)                               # 16 ms and one frame of 4: 47 a second at 95 %
        low = r.run(6)
        self.assertLessEqual(low, 28)
        r.run(30)
        self.assertLessEqual(r.hz, 25)
        self.assertGreaterEqual(r.run(90), 40)
        self.assertLess(r.slow_s, 8.0)

    def test_it_does_not_hunt(self):
        """A quarter of an hour of a load that wanders by a tenth: a handful of changes, the game at full speed."""
        for seed in range(6):
            for ms in (18.0, 24.0, 30.0, 36.0):
                r = Room(tick_rate.RatePolicy(20, 60), 25, {1: lambda t: ms, 2: lambda t: ms}, noise=0.1, seed=seed)
                r.run(60)
                n, slow, hz = len(r.changes), r.slow_s, r.hz
                r.run(900)
                self.assertLessEqual(len(r.changes)-n, 8, (seed, ms, r.changes[n:]))
                self.assertLess(r.slow_s-slow, 15, (seed, ms))
                self.assertLessEqual(abs(r.hz-hz), 5, (seed, ms))

    # Player 2's step work in the 9 Dec 15:23 game (relay RATE rows: step, busy ms), the time at about 21.5 steps a second.
    GAME_0923 = ((146, 36.9), (242, 40.5), (391, 25.5), (815, 39.0), (1101, 29.3), (1195, 30.8), (1371, 42.3), (2115, 27.8),
                 (2234, 41.2), (5645, 33.8), (5754, 31.5), (5892, 29.7), (6447, 35.2), (7772, 31.7), (8272, 39.2), (8401, 37.8),
                 (8986, 27.4), (9073, 28.0), (9165, 28.1), (9564, 27.3))

    def game_work(self, rows, hz=21.5):
        return lambda t: next((ms for tick, ms in reversed(rows) if tick/hz <= t), rows[0][1])

    def mean_rate(self, r, seconds, step=0.5):
        total = 0.0
        for _ in range(int(seconds/step)):
            total += r.run(step)*step
        return total/seconds

    def test_the_floor_of_25_and_where_it_gives_way(self):
        """9 Dec: no rate below 25 unless the session cannot make it. 38 ms of work: 25 a second (26 ms of a 40 ms step
        left for nothing: no extra frame, the game at real time); 43 ms (23 a second at most): the floor gives way after
        FLOOR_SLOW_S, and comes back when the work does."""
        r = Room(tick_rate.RatePolicy(20, 60, gentle=False), 30, {1: lambda t: 16.0, 2: lambda t: 38.0})
        r.run(60)
        self.assertEqual(r.hz, 25)
        self.assertLess(r.slow_s, 4.0)
        old = Room(tick_rate.RatePolicy(20, 60, gentle=False, floor=None, frames=1.0), 30, {1: lambda t: 16.0, 2: lambda t: 38.0})
        old.run(60)
        self.assertLess(old.hz, 25)                                   # the rule before: an extra frame a step below 25
        r = Room(tick_rate.RatePolicy(20, 60, gentle=False), 30, {1: lambda t: 16.0, 2: lambda t: 43.0 if 30 <= t < 120 else 30.0})
        r.run(29.5)
        self.assertGreaterEqual(r.hz, 27)
        r.run(3)
        self.assertEqual(r.hz, 25)                                    # held at the floor while it might be a passing load
        r.run(19)
        self.assertLessEqual(r.hz, 23)                                # it is not: below the floor, no lasting slow-down
        slow = r.slow_s
        r.run(62.5)
        self.assertLess(r.slow_s-slow, 1.0)
        r.run(70)                                                     # the work is back at 30 ms: up again, past the floor
        self.assertGreaterEqual(r.hz, 26)

    def test_back_up_within_seconds_after_a_drop(self):
        """9 Dec (the owner: "goes back up faster"): after the work falls from 45 to 20 ms, the rate is at what the PCs have
        room for within five seconds, not in tenths over a minute."""
        r = Room(tick_rate.RatePolicy(20, 60), 30, {1: lambda t: 16.0, 2: lambda t: 45.0 if t < 30 else 20.0})
        r.run(30)
        self.assertLessEqual(r.hz, 23)
        r.run(5)
        self.assertGreaterEqual(r.hz, 38, r.changes)
        n = len(r.changes)
        r.run(300)
        self.assertLessEqual(len(r.changes)-n, 4, r.changes[n:])

    def test_the_9_dec_game_under_the_new_rules(self):
        """Player 2's work of the 9 Dec 15:23 game against the rule before and now: the rate a step and how long the game ran
        slower than real time. Before: 20 to 25 (the floor 20, slow steps up); now: 25 or more nearly all the time, short
        stretches below it while the work stays above 39 ms (25 a second cannot fit it). Measured: before 23.1 a second, slower
        than real time 8.5 s; now 23.8, 13 s (the floor gives way where this PC cannot make 25)."""
        results = {}
        for name, policy in (('before', tick_rate.RatePolicy(20, 60, gentle=False, floor=None, up_wait=5.0)), ('now', tick_rate.RatePolicy(20, 60, gentle=False))):
            r = Room(policy, 30, {1: lambda t: 16.0, 2: self.game_work(self.GAME_0923)}, noise=0.05)
            results[name] = (self.mean_rate(r, 470), r.slow_s, len(r.changes))
        (before, before_slow, _), (now, now_slow, changes) = results['before'], results['now']
        self.assertGreater(now, before, results)
        self.assertGreater(now, 23.5, results)
        self.assertLess(now_slow, 0.05*470, results)
        self.assertLess(changes, 40, results)

    def test_a_hitch_moves_nothing(self):
        p = tick_rate.RatePolicy(20, 60)
        r = Room(p, 30, {1: lambda t: 24.0})
        r.run(60)
        hz, n = r.hz, len(r.changes)
        for _ in range(6):   # 400 ms in one step of each window of 15: 24 ms otherwise
            r.now += 0.5
            p.load(1, r.now, 0, (14*24000+400000)//15, 15, 400000, hz, 4000)
            self.assertIsNone(p.decide(r.now, hz, (1,), rates=FINE))
        self.assertEqual(len(r.changes), n)

    def test_the_range_the_network_and_blocked(self):
        self.assertEqual(Room(tick_rate.RatePolicy(20, 60), 25, {1: lambda t: 5.0}).run(120), 60)
        self.assertEqual(Room(tick_rate.RatePolicy(20, 60), 25, {1: lambda t: 200.0}).run(60), 20)
        r = Room(tick_rate.RatePolicy(20, 60), 25, {1: lambda t: 5.0}, net=32.9)
        self.assertEqual((r.run(120), r.p.last['limit']), (32, 'b'))
        self.assertEqual(Room(tick_rate.RatePolicy(30, 30), 30, {1: lambda t: 50.0}).run(60), 30)
        q = tick_rate.RatePolicy(20, 60)
        q.decide(0.0, 30, (1,), rates=FINE)
        for t in range(1, 20):
            q.load(1, t/2, 0, 80000, 15, 80000, 30, 4000)
            self.assertIsNone(q.decide(t/2, 30, (1,), rates=FINE, blocked=True))
        with self.assertRaises(ValueError):
            tick_rate.RatePolicy(20, 35, keep=0.8, up=0.9)

    def test_an_expensive_frame_holds_no_step_back_further(self):
        """A graphics card at its limit (30 ms a picture): the steps make room for two of 6 ms, not for two of 30."""
        self.assertGreaterEqual(Room(tick_rate.RatePolicy(20, 60), 25, {1: lambda t: 15.0}, frame_ms=30.0).run(120), 32)
        self.assertGreaterEqual(Room(tick_rate.RatePolicy(20, 60), 25, {1: lambda t: 25.0}, frame_ms=0.0).run(120), 37)   # it draws none

    def test_behind_without_loads_steps_down_and_stale_or_other_rate_loads_do_not_count(self):
        p = tick_rate.RatePolicy(20, 60, gentle=False)
        got = [p.decide(t/2, 30, (1, 2), measured_hz=26.0, rates=FINE) for t in range(0, 4)]
        self.assertEqual(got, [None, None, None, 26])
        self.assertEqual(p.last['why'], 'behind')
        q = tick_rate.RatePolicy(20, 60, gentle=False)
        for t in range(0, 20):
            q.load(1, t/2, 0, 5000, 15, 5000, 25, 3000)
            q.load(2, t/2, 0, 5000, 15, 5000, 25, 3000)   # measured at another rate
            self.assertIsNone(q.decide(t/2, 30, (1, 2), rates=FINE))
        self.assertIsNone(q.rows(20.0, 25, (1, 2)))   # stale


class Client:
    """A simulated client: reports each step with game and real time advanced by 1/rate, where the rate comes from the
    permits' entries as core/tick_rate.h applies them (adopted when the next epoch, switched at its step)."""
    def __init__(self, slot, base, version, clients, k, offset=0.0):
        self.slot, self.base, self.version, self.clients, self.k = slot, base, version, clients, k
        self.game, self.real = 20.0, 5.0+offset
        self.entries, self.held = {}, set()
        self.epoch = 0
        self.switched = []

    def rate(self, tick):
        hz = self.base
        for e in sorted(self.entries):
            start, h = self.entries[e]
            if start <= tick:
                hz = h
        return hz

    def report(self, tick):
        g, r = struct.pack('>d', self.game).hex(), struct.pack('>d', self.real).hex()
        fields = ['NGSTATE', str(self.version), TOKEN, str(self.slot), str(tick), g, r, 'b'*64, str(self.clients)]
        fields += [str(self.k), ''] if self.version == 4 else ['1', '']
        return '|'.join(fields).encode()

    def permit(self, text, completed):
        f = text.split('|')
        window = f[5] if f[1] == '4' else f[8]
        if '~' in window:
            e, start, hz = (int(v) for v in window.split('~')[1].split('.'))
            if e in self.entries:
                assert self.entries[e] == (start, hz), 'a different copy'
            else:
                assert e == self.epoch+1, f'epoch {e} after {self.epoch}'
                assert start > completed, f'entry at {start} after step {completed}'
                self.entries[e] = (start, hz)
                self.epoch = e
        self.held.add(int(f[4]))

    def step(self, tick):
        """Runs step tick (its permit held): game and real time advance by its dt."""
        assert tick in self.held, f'slot {self.slot} has no permit for {tick}'
        hz = self.rate(tick)
        if hz != self.rate(tick-1):
            self.switched.append((tick, hz))
        self.game += 1/hz
        self.real += 1/hz


def session(barrier, clients, busy_ms, steps, version, k, base=30):
    """Runs a session: every client reports, takes its permits, steps; slot 2's load comes from busy_ms(tick) (ms), the
    others are light. The relay's clock advances by each step's dt."""
    cs = {s: Client(s, base, version, clients, k, offset=0.25*s) for s in range(1, clients+1)}
    now, out_all = 0.0, []
    for tick in range(0, steps):
        for s, c in cs.items():
            out = barrier.receive(c.report(tick), addr(s), now)
            out_all += out
            for a, p in out:
                p = p.decode()
                if p.startswith('NGGO|'):
                    cs[a[1]-10000].permit(p, tick)
        out_all += barrier.poll(now) if hasattr(barrier, 'poll') else []
        for a, p in out_all:
            p = p.decode()
            if p.startswith('NGGO|'):
                cs[a[1]-10000].permit(p, tick)
        out_all = []
        assert not barrier.failed, barrier.failed
        dt = 1/cs[1].rate(tick+1)
        now += dt
        if tick and tick % 15 == 0:
            for s, c in cs.items():
                ms = busy_ms(tick) if s == 2 else 4.0
                load = f'NGLOAD|1|{TOKEN}|{s}|{tick}|{int(ms*1000)}|15|{int(ms*1000)}|{c.rate(tick)}|3000'.encode()
                barrier.receive(load, addr(s), now)
        barrier.rate_poll(now)
        if tick+1 < steps and (version == 4 or barrier.schedule.entries):
            for c in cs.values():
                c.step(tick+1)
    return cs


class SessionTests(unittest.TestCase):
    def check_session(self, barrier, clients, version, k):
        barrier.enable_tick_dynamic(20, 35, settle_s=1.0)
        # Heavy for the first 30 s of steps, then light: one step down (or more), then up again.
        heavy = lambda tick: 45.0 if tick < 700 else 8.0
        cs = session(barrier, clients, heavy, 2600, version, k)
        self.assertFalse(barrier.failed)
        changes = barrier.rate_changes
        self.assertTrue(any(c['hz'] < c['from'] for c in changes), changes)
        self.assertTrue(any(c['hz'] > c['from'] for c in changes), changes)
        for c in changes:
            self.assertGreaterEqual(c['start'], c['permitted']+1+tick_rate.LEAD)
            self.assertTrue(0.65*c['from'] <= c['hz'] and (c['hz'] <= 1.2*c['from'] or c['hz'] <= c['room_hz']), c)   # up: at most the room
        # Every client switched at the same steps, those of the schedule.
        expected = [(start, hz) for _, start, hz in barrier.rate.entries if start < 2600]
        for c in cs.values():
            self.assertEqual(c.switched, expected)
        self.assertTrue(any('NATIVE_GATE RATE epoch=1 ' in n for n in barrier.take_notices()))
        summary = barrier.summary()
        self.assertEqual(summary['tick_rate']['base'], 30)
        self.assertEqual(len(summary['tick_rate']['schedule']), len(changes))
        return cs

    def test_protocol_4_relay_and_clients_switch_together_down_then_up(self):
        b = relay.Barrier(TOKEN, ticks=4000, hold_tick=99, hold_seconds=0, relative_real=True, clients=3, lookahead=2, tick_hz=30)
        self.check_session(b, 3, 4, 2)

    def test_a_tests_list_of_rates_takes_the_place_of_the_policy(self):
        """X4LS_RATE_TEST: every rate of the list in turn, on every client at the same step, though the loads ask for none."""
        b = relay.Barrier(TOKEN, ticks=4000, hold_tick=99, hold_seconds=0, relative_real=True, clients=2, lookahead=2, tick_hz=30)
        with mock.patch.dict(os.environ, {'X4LS_RATE_TEST': '40,60,45:300'}):
            b.enable_tick_dynamic(20, 120)
        cs = session(b, 2, lambda tick: 20.0, 2000, 4, 2)
        self.assertFalse(b.failed)
        entries = [(start, hz) for _, start, hz in b.rate.entries if start < 2000]
        self.assertEqual([hz for _, hz in entries][:6], [40, 60, 45, 40, 60, 45])
        for start, _ in entries[1:6]:
            self.assertLess(start % 300, 60)      # a turn's first step and the lead
        for c in cs.values():
            self.assertEqual(c.switched, entries)

    def test_a_tests_list_of_rates_is_read_whole_or_refused(self):
        read = lambda text: tick_rate.rate_test(20, 120, {'X4LS_RATE_TEST': text})
        self.assertIsNone(read(''))
        self.assertIsNone(tick_rate.rate_test(20, 120, {}))
        self.assertEqual(read('40,60:300'), ((40, 60), 300))
        self.assertEqual(read('45'), ((45,), 2*tick_rate.LEAD))
        self.assertEqual([tick_rate.rate_test_at(((40, 60), 300), t) for t in (0, 299, 300, 600)], [40, 40, 60, 40])
        for bad in ('40,x:300', '40:', '40,60:30', '10:300', '130:300', ',:300'):
            with self.assertRaises(ValueError, msg=bad):
                read(bad)

    def test_the_control_lines_for_the_frame_reserve_and_the_gentle_rule(self):
        """'rate frames F' and 'rate gentle 1|0' change the policy at run time (phases in one session), each with a
        RATE_POLICY notice at the released step; a bad line is not taken; without --tick-dynamic nothing is taken."""
        b = relay.Barrier(TOKEN, ticks=4000, hold_tick=99, hold_seconds=0, relative_real=True, clients=2, lookahead=2, tick_hz=30)
        self.assertFalse(b.rate_control(['rate', 'frames', '1']))
        b.enable_tick_dynamic(20, 35)
        self.assertEqual((b.rate_policy.frames, b.rate_policy.gentle), (0.0, True))
        self.assertTrue(b.rate_control(['rate', 'gentle', '0']))
        self.assertFalse(b.rate_policy.gentle)
        self.assertTrue(b.rate_control(['rate', 'frames', '0.5']))
        self.assertTrue(b.rate_control(['rate', 'gentle', '1']))
        self.assertEqual((b.rate_policy.frames, b.rate_policy.gentle), (0.5, True))
        for bad in (['rate', 'frames', '2'], ['rate', 'frames', 'x'], ['rate', 'gentle', 'yes'], ['rate', 'hz', '30'], ['rate']):
            self.assertFalse(b.rate_control(bad), bad)
        notes = [n for n in b.take_notices() if 'RATE_POLICY' in n]
        self.assertEqual(len(notes), 3)
        self.assertIn('frames=0 gentle=0 controls=1', notes[0])
        self.assertIn('frames=0.5 gentle=1 controls=3', notes[-1])
        self.assertEqual((b.rate_policy.summary()['frames'], b.rate_policy.summary()['gentle']), (0.5, True))

    def test_protocol_4_with_a_stand_in_puts_the_mask_before_the_rate(self):
        b = relay.DropBarrier(TOKEN, ticks=4000, hold_tick=99, hold_seconds=0, relative_real=True, clients=3, lookahead=2, tick_hz=30,
                              stand_in=(3,))
        b.enable_tick_dynamic(20, 35)
        b.rate.add(40, 25)
        b.states = {t: {s: {'game': 0, 'real': 0, 'digest': 'b'*64, 'blob': ''} for s in (1, 2, 3)} for t in range(0, 40)}
        b.version = 4
        text = b.packet('NGGO', 1, 20).decode()
        self.assertIn('|20|2/04~1.40.25|', text)

    def test_protocol_5_carries_the_entry_after_the_mask(self):
        b = adaptive.AdaptiveBarrier(TOKEN, ticks=4000, hold_tick=99, hold_seconds=0, relative_real=True, clients=2, kmax=4, tick_hz=30,
                                     samples=2)
        b.schedule.add(0, 2, 3)
        b.plan_at, b.next_policy = 0.0, 10**9
        b.enable_tick_dynamic(20, 35)
        b.rate.add(50, 28)
        b.meta[10] = (None, 1, 0)
        self.assertIn('|00~1.50.28|', b.packet('NGGO', 1, 10).decode())
        self.assertEqual(b.packet('NGGO', 1, 10), b.packet('NGGO', 1, 10))
        b.rate.add(90, 30)
        self.assertIn('|00~1.50.28|', b.packet('NGGO', 1, 10).decode())   # frozen with the permit
        b.meta[11] = (None, 1, 0)
        self.assertIn('|00~2.90.30|', b.packet('NGGO', 1, 11).decode())
        self.assertEqual(b.rate_net_max(), None)   # no round trips measured

    def test_protocol_5_relay_and_clients_switch_together_down_then_up(self):
        """The default session's wire: the real adaptive relay measures and plans, then 2,600 steps with a heavy third."""
        b = adaptive.AdaptiveBarrier(TOKEN, ticks=4000, hold_tick=9999, hold_seconds=0, relative_real=True, clients=2, kmax=8, tick_hz=30,
                                     samples=2, changes=True)
        b.enable_tick_dynamic(20, 35)
        cs = {s: Client(s, 30, 5, 2, 0, offset=0.25*s) for s in (1, 2)}
        now, steps, pings = 0.0, 2600, []

        def take(out, tick):
            for a, p in out:
                slot, text = a[1]-10000, p.decode()
                if text.startswith('NGGO|'):
                    cs[slot].permit(text, tick)
                elif text.startswith('NGPING|'):
                    pings.append((now+0.15, slot, text.split('|')[4]))     # a 150 ms round trip

        def answer(tick):
            for item in [x for x in pings if x[0] <= now]:
                pings.remove(item)
                take(b.receive(f'NGPONG|5|{TOKEN}|{item[1]}|{item[2]}|0'.encode(), addr(item[1]), now), tick)

        def report(slot, tick):
            c = cs[slot]
            f = c.report(tick).decode().split('|')
            f[9] = '0' if tick == 0 else str(len(b.schedule))
            return b.receive('|'.join(f).encode(), addr(slot), now)
        for s in cs:
            take(report(s, 0), 0)
        while not b.schedule.entries and now < 10:
            now += 0.01
            answer(0)
            take(b.poll(now), 0)
        self.assertTrue(b.schedule.entries, 'no plan')
        take(b.advance(now), 0)
        for tick in range(1, steps):
            for c in cs.values():
                c.step(tick)
            now += 1/cs[1].rate(tick)
            answer(tick)
            for s in cs:
                take(report(s, tick), tick)
            take(b.poll(now), tick)
            if tick % 15 == 0:
                for s, c in cs.items():
                    us = int(1000*(45.0 if s == 2 and tick < 700 else 8.0))
                    b.receive(f'NGLOAD|1|{TOKEN}|{s}|{tick}|{us}|15|{us}|{c.rate(tick)}|3000'.encode(), addr(s), now)
            b.rate_poll(now)
            self.assertFalse(b.failed, b.failed)
        rates = [c['hz'] for c in b.rate_changes]
        self.assertLessEqual(min(rates), 21)                       # 45 ms a step and extra frames
        self.assertGreater(rates[-1], min(rates))
        expected = [(start, hz) for _, start, hz in b.rate.entries if start < steps]
        self.assertGreaterEqual(len(expected), 3)
        for c in cs.values():
            self.assertEqual(c.switched, expected)

    def test_a_client_that_misses_the_switch_is_caught_by_the_clock_check(self):
        b = relay.Barrier(TOKEN, ticks=200, hold_tick=99, hold_seconds=0, relative_real=True, clients=2, lookahead=1, tick_hz=30)
        b.enable_tick_dynamic(20, 35)
        b.rate.add(20, 25)
        cs = {s: Client(s, 30, 4, 2, 1, offset=s) for s in (1, 2)}
        for tick in range(0, 30):
            for s, c in cs.items():
                b.receive(c.report(tick), addr(s), 0.0)
            if b.failed:
                break
            for s, c in cs.items():
                c.held.add(tick+1)
                if s == 1:
                    c.entries[1] = (20, 25)
                c.step(tick+1)
        self.assertEqual(b.failed, 'native_dt_mismatch_player_2_tick_20')

    def test_loads_only_from_the_slots_report_address(self):
        b = relay.Barrier(TOKEN, ticks=200, hold_tick=99, hold_seconds=0, relative_real=True, clients=2, lookahead=1, tick_hz=30)
        b.enable_tick_dynamic(20, 35)
        c = Client(1, 30, 4, 2, 1)
        b.receive(c.report(0), addr(1), 0.0)
        b.receive(f'NGLOAD|1|{TOKEN}|1|0|9000|30|9000|30|0'.encode(), ('127.0.0.1', 999), 0.0)
        b.receive(f'NGLOAD|1|{"b"*32}|1|0|9000|30|9000|30|0'.encode(), addr(1), 0.0)
        self.assertEqual(b.rate_policy.loads, {})
        b.receive(f'NGLOAD|1|{TOKEN}|1|0|9000|30|9000|30|0'.encode(), addr(1), 0.0)
        self.assertEqual(b.rate_policy.loads[1]['busy_us'], 9000)

    def test_no_entry_before_every_played_slot_sent_a_load(self):
        """A gate without the dynamic rate (an older release, Linux) sends none: its permits must never carry the field."""
        b = relay.Barrier(TOKEN, ticks=4000, hold_tick=99, hold_seconds=0, relative_real=True, clients=2, lookahead=2, tick_hz=30)
        b.enable_tick_dynamic(20, 35)
        b.released, b.version = 200, 4
        b.peers = {1: addr(1), 2: addr(2)}
        for t in range(0, 12):
            now = float(t)
            b.receive(f'NGLOAD|1|{TOKEN}|1|{t}|60000|30|60000|30|0'.encode(), addr(1), now)
            b.rate_poll(now)
        self.assertEqual(b.rate.entries, [])          # slot 2 sent none, though slot 1 cannot hold the rate
        for t in range(12, 20):
            for s in (1, 2):
                b.receive(f'NGLOAD|1|{TOKEN}|{s}|{t}|60000|30|60000|30|0'.encode(), addr(s), float(t))
            b.rate_poll(float(t))
        self.assertTrue(b.rate.entries)

    def run_steps(self, b, now, until, hz, loads_ms=20.0, stop=None):
        """Releases at hz from now to until (stop = (start, end): none inside), every client's load twice a second, the
        policy looked at every 20 ms. Returns the time reached."""
        next_step, next_load = now, now
        while now < until:
            if now >= next_step:
                if stop is None or not stop[0] <= now < stop[1]:
                    b.released += 1
                    b.released_at[b.released] = now
                next_step += 1/hz
            if now >= next_load:
                for s in (1, 2):
                    b.receive(f'NGLOAD|1|{TOKEN}|{s}|{b.released}|{int(loads_ms*1000)}|15|{int(loads_ms*1000)}|{b.rate_at(b.released)}|3000'.encode(),
                              addr(s), now)
                next_load += .5
            b.rate_poll(now)
            now = round(now+.02, 6)
        return now

    def stopped_barrier(self):
        b = relay.Barrier(TOKEN, ticks=10**6, hold_tick=99, hold_seconds=0, relative_real=True, clients=2, lookahead=2, tick_hz=30)
        b.enable_tick_dynamic(20, 30)
        b.released, b.version = 200, 4
        b.peers = {1: addr(1), 2: addr(2)}
        b.released_at[200] = 0.0
        return b

    def test_a_stop_of_the_steps_is_no_slowness(self):
        """9 Dec: a save stopped every client 1-3 s; the look during it measured 0 steps a second and took the rate down
        'behind' to the floor (21->20, 22->20, 42->28->20 in one game) though every PC had room. A pause still running counts
        as a pause, as one that ended always did. The steps at a rate they cannot make still take it down."""
        for stop in ((5.0, 7.75), (5.0, 6.2), (5.0, 9.0)):
            b = self.stopped_barrier()
            self.run_steps(b, 0.0, 16.0, 30, stop=stop)
            self.assertEqual(b.rate.entries, [], (stop, b.rate_policy.last))
        b = self.stopped_barrier()
        now = self.run_steps(b, 0.0, 4.0, 30)
        self.run_steps(b, now, 24.0, 22)                 # the session makes 22 a second, the PCs have room: the connection
        self.assertEqual((b.rate_changes[0]['why'], b.rate_changes[0]['hz']), ('behind', 25), b.rate_changes)   # the floor first
        self.assertTrue(any(20 <= hz <= 23 for _, _, hz in b.rate.entries[1:]), b.rate.entries)   # then, behind for FLOOR_SLOW_S, below it
        self.assertLessEqual(len(b.rate.entries), 4, b.rate.entries)  # no fast climb after 'behind': the loads say nothing there

    def test_a_join_save_is_never_the_step_before_a_pending_switch(self):
        import native_gate_join as join

        class Rows:
            slots, absent, lookahead = (1, 2), {2}, 2
            rate = tick_rate.RateSchedule(30)

            def next_standin_tick(self):
                return 100

            def schedule(self, *a):
                self.placed = a
        b = Rows()
        c = join.JoinCoordinator(b, 2, '0'*16, lead=30, savers=[1])
        c.start(0.0)
        plain = c.save_tick
        b.rate.add(plain+1, 28)
        c.state = 'idle'
        c.start(0.0)
        self.assertEqual(c.save_tick, plain+1)

    def test_the_plan_of_the_input_window(self):
        """Protocol 5 plans k for the whole session: for 25 a second at least, a short one for a faster game too."""
        def plan(rtt, hz, hi=60, dynamic=True):
            b = adaptive.AdaptiveBarrier(TOKEN, ticks=4000, hold_tick=99, hold_seconds=0, relative_real=True, clients=2, kmax=8, tick_hz=hz)
            if dynamic:
                b.enable_tick_dynamic(20, hi)
                b.rate_plan_hz = max(hz, tick_rate.PLAN_HZ)
            k = b.plan_k(rtt)
            self.assertEqual((b.frame_ms, b.target_hz), (1000.0/hz, hz))
            return k
        self.assertEqual([plan(202.7, hz, dynamic=False) for hz in (25, 35)], [6, 8])
        self.assertEqual([plan(202.7, hz) for hz in (20, 25, 30, 35)], [6, 6, 7, 8])
        self.assertEqual([plan(20, 25), plan(20, 25, hi=30), plan(100, 25)], [2, 1, 4])

    def test_the_players_panel_names_the_rate_and_who_sets_it(self):
        b = relay.Barrier(TOKEN, ticks=200, hold_tick=99, hold_seconds=0, relative_real=True, clients=2, lookahead=1, tick_hz=30)
        # (11 Dec) held and the rate ('' without them), then the split, the network round trips and the step times
        self.assertEqual(b.sync_text(1).split(b'|')[12:], [b'', b'', b'-', b'', b''])
        b.enable_tick_dynamic(20, 60)
        self.assertEqual(b.sync_text(1).split(b'|')[12:14], [b'', b'30:0:d'])
        b.rate_policy.last = {'slot': 2, 'limit': 'a'}
        self.assertEqual(b.sync_text(1).split(b'|')[12:14], [b'', b'30:2:a'])
        b.rate_policy.load(2, 0.0, 10, 54300, 10, 60000, 30)
        self.assertEqual(b.sync_text(1).split(b'|')[16], b'2:54')                 # player 2's PC: 54 ms a step

    def test_refusals(self):
        with self.assertRaises(ValueError):
            relay.Barrier(TOKEN, clients=2, lookahead=0, tick_hz=30).enable_tick_dynamic(20, 35)
        with self.assertRaises(ValueError):
            relay.Barrier(TOKEN, clients=2, lookahead=2, tick_hz=30, peer_window=1).enable_tick_dynamic(20, 35)
        with self.assertRaises(ValueError):
            relay.Barrier(TOKEN, clients=2, lookahead=2, tick_hz=40).enable_tick_dynamic(20, 35)
        b = relay.Barrier(TOKEN, clients=2, lookahead=2, tick_hz=30)
        self.assertEqual((b.rate_field(5), b.rate_at(9), b.rate_elapsed(30)), ('', 30, 1.0))   # off: the fixed wire

    def test_cli_default_and_gentle_switch(self):
        class Configured(Exception):
            pass

        def capture(barrier, lo, hi, **options):
            raise Configured(tick_rate.RatePolicy(lo, hi, **options))

        base = ['relay', '--port', '0', '--token', TOKEN, '--report', str(ROOT/'.local/never.json'),
                '--tick-dynamic', '20:35', '--lookahead', '2', '--tick-hz', '30']
        for extra, enabled in (([], True), (['--tick-dynamic-gentle'], True),
                               (['--tick-dynamic-gentle', '1'], True), (['--tick-dynamic-gentle', '0'], False)):
            with self.subTest(extra=extra), mock.patch.object(sys, 'argv', base + extra), \
                    mock.patch.object(relay.Barrier, 'enable_tick_dynamic', capture), self.assertRaises(Configured) as raised:
                relay.main()
            policy = raised.exception.args[0]
            self.assertEqual((policy.frames, policy.gentle), (0.0, enabled))

    def test_cli_refuses_bad_ranges(self):
        for extra in (['--tick-dynamic', '35:20'], ['--tick-dynamic', '20:35', '--tick-hz', '40'], ['--tick-dynamic', '20:35'],
                      ['--tick-dynamic-busy', '0.9:0.8'], ['--tick-dynamic-plan', '35'],
                      ['--tick-dynamic-gentle', '0'], ['--tick-dynamic-gentle', '2']):
            run = subprocess.run([sys.executable, str(ROOT/'tools/dev/native_gate_relay.py'), '--port', '0', '--token', TOKEN, '--report',
                                  str(ROOT/'.local/never.json'), *extra], capture_output=True, text=True, timeout=60)
            self.assertNotEqual(run.returncode, 0, extra)
            self.assertIn('tick-dynamic', run.stderr, extra)



class ModuleTests(unittest.TestCase):
    """The relay's loop asks for the module many times a step (relay._tick_rate)."""
    def test_asking_again_looks_no_path_up(self):
        relay._tick_rate()
        with mock.patch.object(relay, 'Path') as path:
            for _ in range(100):
                self.assertIs(relay._tick_rate(), tick_rate)
        path.assert_not_called()

    def test_a_switch_changed_later_still_counts(self):
        rates = relay._tick_rate()
        with mock.patch.dict(os.environ, {tick_rate.RATE_120HZ_SWITCH: '1', tick_rate.RATE_TEST_ENV: '40,30:300'}):
            self.assertEqual((rates.rate_120hz_enabled(), rates.rate_test(20, 60)), (True, ((40, 30), 300)))
        with mock.patch.dict(os.environ):
            for name in (tick_rate.RATE_120HZ_SWITCH, tick_rate.RATE_TEST_ENV):
                os.environ.pop(name, None)
            self.assertEqual((relay._tick_rate().rate_120hz_enabled(), relay._tick_rate().rate_test(20, 60)), (False, None))


if __name__ == '__main__':
    unittest.main()
