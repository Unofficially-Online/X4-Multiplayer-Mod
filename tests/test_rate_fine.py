"""The step rate in whole Hz (native_gate_tick_rate.py, FINE_KEEP; X4MP_RATE_FINE): a session's clock without X4.

The relay's permits, every PC's pace hold (src/native/engine/core/tick.h: due times that add up, a new origin 250 ms behind; what the
clock lost is paid back, 5 % of a step at most), its load
reports twice a second and the RatePolicy, played over step times measured in two-player games (fixtures/step_times.json). With the
rungs of 5 Hz the replay changes the rate at the steps the real relay did, give or take 60."""
import base64
import json
from pathlib import Path
import struct
import sys
import unittest
from unittest import mock
import zlib

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT/'tools/dev'))
sys.path.insert(0, str(ROOT/'tests'))
import native_gate_adaptive as adaptive  # noqa: E402
import native_gate_relay as relay  # noqa: E402
import native_gate_tick_rate as tick_rate  # noqa: E402

CATCHUP_S, CUSHION_S, STALL_S = 0.25, 0.002, 1.0      # GATE_PACE_CATCHUP_MS, GATE_PACE_SLIP_CUSHION_US, TRATE_STALL_US
OWED_S, PAY_PART, LEAD_STEPS = 2.0, 20, 8             # GATE_PACE_OWED_MS, GATE_PACE_PAY_PART, GATE_PACE_LEAD_STEPS
LOOKAHEAD, WIRE_S = 2, 0.0003


def measured():
    games = json.loads((ROOT/'tests/fixtures/step_times.json').read_text(encoding='utf-8'))['games']
    out = {}
    for name, pcs in games.items():
        raw = [zlib.decompress(base64.b64decode(pc)) for pc in pcs]
        out[name] = [[v/1e4 for v in struct.unpack(f'<{len(r)//2}H', r)] for r in raw]
    return out


class Pace:
    """gate_pace_slip, gate_pace_pay and gate_pace_deadline: when a step begins."""
    keeps = True                                      # native_gate_pace_debt; False: what a slip or a re-base took was gone
    looks = True                                      # pictures between the steps: the gate knows when a late permit came

    def __init__(self):
        self.origin, self.count, self.hz, self.debt = None, 0, None, 0.0
        self.low, self.before, self.steps = 0.0, 0.0, 0

    def shift(self, by):
        self.origin, self.low, self.before = self.origin+by, self.low+by, self.before+by

    def owe(self, behind):
        self.debt = min(OWED_S, self.debt+behind) if self.keeps else 0.0

    def pay(self, inputs, now, hz):
        due = self.origin+(self.count+1)/hz
        self.steps += 1
        if self.steps % LEAD_STEPS == 0:
            self.before, self.low = self.low, 1e6
        if inputs is not None:
            self.low = min(self.low, due-inputs-CUSHION_S)
        pay = min(self.debt, 1/hz/PAY_PART, self.low, self.before, due-now)
        if pay > 0:
            self.shift(-pay)
            self.debt -= pay

    def begin(self, ready, permit, hz):
        now = max(ready, permit)
        if self.hz != hz:
            if self.origin is not None:
                self.origin, self.count = self.origin+self.count/self.hz, 0
            self.hz = hz
        if self.origin is None:
            self.origin = now
            return now
        inputs = permit if self.looks and permit > ready else None      # one held at the first look was in time
        late = permit-(self.origin+(self.count+1)/hz)
        if inputs is not None and 0 < late <= CATCHUP_S:
            self.shift(late+CUSHION_S)
            self.owe(late+CUSHION_S)
        self.pay(inputs, now, hz)
        self.count += 1
        due = self.origin+self.count/hz
        if now-due > CATCHUP_S:
            self.owe(now-due) if now-due <= OWED_S else setattr(self, 'debt', 0.0)
            self.low, self.before = self.low+now-due, self.before+now-due
            self.origin, self.count = now, 0
            return now
        return max(now, due)


class Game:
    """The game of these step times ([PC][step], seconds) under a policy."""
    def __init__(self, work, policy, hz=60):
        self.released, self.changes, self.ends = [0.0], [], [[0.0] for _ in work]
        pace, load, marks, entry = [Pace() for _ in work], [[0.0, 0, 0.0, 0.0] for _ in work], [], None
        self.rates = []
        for t in range(1, len(work[0])+1):
            if entry and t >= entry[0]:
                hz, entry = entry[1], None
                self.changes[-1][3] = self.released[-1]
            self.rates.append(hz)
            permit = self.released[t-LOOKAHEAD]+WIRE_S if t > LOOKAHEAD else 0.0
            for i, pc in enumerate(work):
                end = pace[i].begin(self.ends[i][-1], permit, hz)+pc[t-1]
                self.ends[i].append(end)
                row = load[i]
                if pc[t-1] < STALL_S:
                    row[0], row[1], row[2] = row[0]+pc[t-1], row[1]+1, max(row[2], pc[t-1])
                if end-row[3] >= 0.5 and row[1]:
                    policy.load(i+1, end, t, int(1e6*row[0]/row[1]), row[1], int(1e6*row[2]), hz)
                    load[i] = [0.0, 0, 0.0, end]
            now = max(e[-1] for e in self.ends)+WIRE_S
            self.released.append(now)
            before = policy.next_at
            want = policy.decide(now, hz, tuple(range(1, len(work)+1)), measured_hz=self.made(now, t, marks), blocked=entry is not None)
            if policy.next_at != before:
                marks.append((now, t))
            if want is not None and want != hz:
                entry = (t+LOOKAHEAD+1+tick_rate.LEAD, want)
                self.changes.append([hz, want, policy.last['why'], None])

    def made(self, now, t, marks):
        """rate_poll's measured rate: over BEHIND_S at one rate, without pauses."""
        while len(marks) > 1 and now-marks[1][0] >= tick_rate.BEHIND_S:
            marks.pop(0)
        switched = self.changes[-1][3] if self.changes and self.changes[-1][3] else 0.0
        if not marks or now-max(marks[0][0], switched) < tick_rate.BEHIND_S:
            return None
        first = marks[0][1]
        pauses = [g for g in (b-a for a, b in zip(self.released[max(first, 1)-1:], self.released[max(first, 1):])) if g > tick_rate.PAUSE_S]
        spent = now-marks[0][0]-sum(pauses)
        return (t-first-len(pauses))/spent if spent >= tick_rate.BEHIND_S/2 else None

    def steps_a_second(self, skip=300):
        return (len(self.released)-1-skip)/(self.released[-1]-self.released[skip])

    def real_time(self, skip=300):
        """The time the game's own clock moved in a second."""
        return sum(1/hz for hz in self.rates[skip:])/(self.released[-1]-self.released[skip])

    def long_pictures(self, ms=50, skip=300):
        return max(sum(b-a > ms/1000 for a, b in zip(e[skip:], e[skip+1:])) for e in self.ends)


def rungs():
    return tick_rate.RatePolicy(20, 120, rate_120hz=True)


def whole():
    return tick_rate.RatePolicy(20, 120, rate_120hz=True, fine=True)


class MeasuredGames(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.games = {name: (Game(work, rungs()), Game(work, whole()), work) for name, work in measured().items()}

    def test_more_steps_out_of_the_same_work(self):
        gains = []
        for name, (old, new, work) in self.games.items():
            most = (len(work[0])-300)/sum(max(v) for v in list(zip(*work))[300:])       # no clock at all: the slower PC's own work
            gains.append(new.steps_a_second()/old.steps_a_second())
            self.assertGreater(gains[-1], 1.005, name)
            self.assertGreater(new.steps_a_second(), 0.86*most, name)
            self.assertLess(new.steps_a_second(), most, name)
        self.assertGreater(sum(gains)/len(gains), 1.05, gains)

    def test_the_game_stays_at_real_time(self):
        """What a late step takes from the clock comes back (24 Dec: 99.5, 97.0, 92.1 and 97.9 % while it did not)."""
        for looks in (True, False):
            for name, (_, _, work) in self.games.items():
                with mock.patch.object(Pace, 'looks', looks):
                    new = Game(work, whole())
                    with mock.patch.object(Pace, 'keeps', False):
                        old = Game(work, whole())
                clock = new.real_time()
                self.assertGreater(clock, old.real_time()+0.005, (name, looks))
                self.assertGreater(clock, 0.99 if name != 'busy save' else 0.94, (name, looks))   # its slow stretches are longer
                self.assertGreater(new.steps_a_second(), 0.99*old.steps_a_second(), (name, looks))
                self.assertLess(new.long_pictures(), 1.1*old.long_pictures()+3, (name, looks))

    def test_fewer_long_pictures(self):
        old, new = (sum(game[i].long_pictures() for game in self.games.values()) for i in (0, 1))
        self.assertLess(new, 0.7*old)

    def test_the_rate_does_not_run_up_and_down(self):
        for name, (_, new, _) in self.games.items():
            self.assertLess(len(new.changes)/(new.released[-1]/60), 20, (name, new.changes))   # a minute


class PaidBack(unittest.TestCase):
    """The pace hold's debt over a connection: permits come late, by the same time or by another one each."""

    def play(self, late, keeps, steps=1500, work=0.012, hz=40):
        with mock.patch.object(Pace, 'keeps', keeps):
            pace, end, at = Pace(), 0.0, []
            for t in range(steps):
                permit = t/hz+late(t)
                at.append(pace.begin(end, permit, hz))
                end = at[-1]+work
        return at, [b-a for a, b in zip(at, at[1:])]

    def test_one_late_step_is_made_up_within_seconds(self):
        late = lambda t: 0.150 if t == 200 else -0.040
        for keeps, left in ((False, 0.152), (True, 0.0)):
            at, gaps = self.play(late, keeps)
            self.assertAlmostEqual(at[-1]-1499/40-(at[0]-0), left, delta=0.003)
            self.assertGreaterEqual(min(gaps[201:]), 0.95/40-1e-9)                # never more than 5 % faster
        self.assertAlmostEqual(at[400]-at[0], 400/40, delta=0.004)

    def test_a_connection_that_became_slower_leaves_the_steps_even(self):
        late = lambda t: -0.040 if t < 200 else 0.030
        _, gaps = self.play(late, True)
        self.assertLess(max(abs(g-1/40) for g in gaps[210:]), 1e-6)

    def test_a_connection_that_jitters_makes_the_steps_no_less_even(self):
        import random
        for ms in (2, 8):
            spread = []
            for keeps in (False, True):
                r = random.Random(7)
                _, gaps = self.play(lambda t: r.uniform(-ms, ms)/1000, keeps, 6000)
                spread.append(sum(abs(g-1/40) for g in gaps[1000:])/len(gaps[1000:]))
            self.assertLess(spread[1], spread[0]+0.0003, (ms, spread))


class MadeUpGames(unittest.TestCase):
    def slow_moment(self, policy, ms, seconds, calm=0.020):
        slow = int(seconds/(ms/1000))
        game = Game([[0.012]*3000, [calm]*1000+[ms/1000]*slow+[calm]*(2000-slow)], policy)
        over = game.released[1000+slow]
        return game, over, [(round(at-over, 1), a, b) for a, b, _, at in game.changes if at and at > over-seconds]

    def test_a_steady_load_fills_its_time(self):
        for ms in (10.0, 14.2, 19.9, 22.35, 31.0, 38.0):
            game = Game([[0.6*ms/1000]*4000, [ms/1000]*4000], whole())
            hz = game.rates[-1]
            self.assertLessEqual(hz*ms, 1000*tick_rate.FINE_KEEP, ms)
            self.assertGreaterEqual((hz+2)*ms, 1000*tick_rate.FINE_FIT, (ms, hz))
            self.assertEqual(len(set(game.rates[-2000:])), 1, ms)                         # and stays

    def test_the_old_rate_is_back_seconds_after_a_slow_moment(self):
        for ms, seconds in ((60, 2.5), (139, 2.0), (60, 1.5)):
            game, _, changes = self.slow_moment(whole(), ms, seconds)
            before = game.rates[999]
            back = [at for at, _, to in changes if to >= 0.95*before][:1]
            self.assertTrue(back or not changes, (ms, changes))
            self.assertLess(max(back, default=0.0), 6.0, (ms, changes))

    def test_after_a_fight_within_ten_seconds(self):
        game, _, changes = self.slow_moment(whole(), 35, 20)
        self.assertLess(min(at for at, _, to in changes if at > 0 and to >= 0.9*game.rates[999]), 10.0, changes)
        _, _, old = self.slow_moment(rungs(), 35, 20)
        self.assertGreater(min((at for at, _, to in old if at > 0 and to >= 0.9*game.rates[999]), default=99), 10.0, old)   # today

    def test_one_long_step_moves_nothing(self):
        game = Game([[0.012]*3000, [0.020]*1500+[0.4]+[0.020]*1499], whole())
        self.assertEqual(len(set(game.rates[1000:])), 1, game.changes)


class HiddenWork(unittest.TestCase):
    """The game the wall was made for (tests/test_rate_60hz.py WallTests): 17.2 ms of work at every rate the PC makes, full at 43.7."""

    def play(self, policy, seconds, **loads):
        from test_rate_60hz import WallTests
        return WallTests().play(policy, seconds, **loads)

    def test_it_settles_where_the_pc_is_full(self):
        hz, changes, made = self.play(whole(), 900)
        _, _, before = self.play(rungs(), 900)
        self.assertIn(hz, (42, 43, 44), changes)
        self.assertLess(len(changes), 40, changes)
        self.assertGreater(made, before, changes)
        self.assertTrue(all(b <= 44 for _, _, b, _ in changes[10:]), changes)      # after its time only the wall itself is tried

    def test_the_wall_falls_with_the_load(self):
        light = lambda t: t >= 300
        hz, changes, _ = self.play(whole(), 330, seen=lambda t: 12.0 if light(t) else 17.2, full=lambda t: 13.0 if light(t) else 1000/43.7)
        self.assertGreaterEqual(hz, 60, changes)

    def test_a_heavier_scene_goes_down(self):
        hz, changes, _ = self.play(whole(), 200, seen=lambda t: 30.0 if t >= 150 else 17.2, full=lambda t: 31.0 if t >= 150 else 1000/43.7)
        self.assertIn(hz, (31, 32), changes)


class Edges(unittest.TestCase):
    def looks(self, policy, hz, count, ms, start=0.0, measured=None, net=None, frame_ms=0.0):
        """count looks at a steady load; the first new rate, or None."""
        for i in range(count):
            now = start+0.5*(i+1)
            policy.load(1, now, 0, int(1000*ms), 11, int(1200*ms), hz, int(1000*frame_ms))
            want = policy.decide(now, hz, (1,), measured_hz=measured, net_max_hz=net)
            if want is not None:
                return want
        return None

    def test_under_the_floor_with_room_over_it_only(self):
        """22 steps, 37.5 ms of work, the floor of 25 back on: half the way up is under the floor (linux-wire, 24 Dec: ended the relay)."""
        policy = tick_rate.RatePolicy(20, 120, rate_120hz=True, fine=True, warmup_epochs=0)
        self.assertEqual(policy.floor, 25)
        self.assertEqual(self.looks(policy, 22, 30, 37.5), 25)

    def test_every_load_has_an_answer(self):
        for hz in range(20, 121):
            for ms in (5, 8, 12, 20, 30, 34, 36, 37.5, 38.5, 39.5, 45, 60, 200):
                policy = tick_rate.RatePolicy(20, 120, rate_120hz=True, fine=True, warmup_epochs=0)
                want = self.looks(policy, hz, 14, ms)
                self.assertTrue(want is None or 20 <= want <= 120 and want != hz, (hz, ms, want))
                if want and want > hz:
                    self.assertLessEqual(want*ms, 1000*tick_rate.FINE_FIT, (hz, ms, want))

    def test_a_slow_connection_only_stops_the_climb(self):
        policy = tick_rate.RatePolicy(20, 120, rate_120hz=True, fine=True, warmup_epochs=0)
        self.assertIsNone(self.looks(policy, 50, 40, 12.0, measured=44.0))        # as the rungs: down only when a PC is full
        self.assertIsNone(policy.wall_hz)
        self.assertIn(self.looks(policy, 50, 40, 12.0, start=30.0, measured=50.0, net=55.0), range(51, 56))

    def test_the_reserve_for_pictures_changed_in_a_running_game(self):
        policy = tick_rate.RatePolicy(20, 120, rate_120hz=True, fine=True, warmup_epochs=0)
        policy.wall_hz, policy.wall_until = 45, 100.0                             # the rungs' wall: no load beside it
        self.assertIn(self.looks(policy, 40, 30, 12.0), range(41, 121))

    def test_the_picture_inside_a_step_is_work(self):
        policy = tick_rate.RatePolicy(20, 120, rate_120hz=True, fine=True, warmup_epochs=0)
        self.assertIsNone(self.looks(policy, 42, 40, 17.4, frame_ms=5.5))         # 22.9 ms with it: 42 is what fits
        policy = tick_rate.RatePolicy(20, 120, rate_120hz=True, fine=True, warmup_epochs=0)
        self.assertGreater(self.looks(policy, 42, 40, 17.4), 42)

    def test_a_load_that_swings_moves_the_rate_seldom(self):
        import math
        work = [0.022*(1+0.05*math.sin(2*math.pi*t*0.0227/20)) for t in range(6000)]
        game, old = Game([[0.012]*6000, work], whole()), Game([[0.012]*6000, work], rungs())
        self.assertLess(len(game.changes)/(game.released[-1]/600), 80, game.changes)      # in ten minutes
        self.assertGreater(game.steps_a_second(), old.steps_a_second()+2)


class Switch(unittest.TestCase):
    def test_on_unless_switched_off_and_only_in_the_120_hz_mode(self):
        self.assertTrue(tick_rate.rate_fine_enabled({}))
        self.assertFalse(tick_rate.rate_fine_enabled({'X4MP_RATE_FINE': '0'}))
        self.assertFalse(tick_rate.RatePolicy(20, 60, rate_60hz=True, rate_120hz=False, fine=True).fine)
        self.assertEqual((whole().keep, whole().up), (tick_rate.FINE_KEEP, tick_rate.FINE_FIT))
        self.assertTrue(whole().summary()['fine'])
        self.assertNotIn('fine', rungs().summary())

    def test_the_relay_starts_with_it(self):
        class Configured(Exception):
            pass
        for environ, fine in (({}, True), ({'X4MP_RATE_FINE': '0'}, False)):
            made = []

            def stop(barrier, lo, hi, **policy):
                made.append(policy)
                raise Configured
            argv = ['relay', '--port', '0', '--token', 'a'*32, '--report', str(ROOT/'.local/never.json'), '--tick-dynamic', '20:120',
                    '--lookahead', '12', '--tick-hz', '60', '--adaptive', '--relative-real']
            env = {'X4MP_RATE_120HZ': '1', **environ}
            with mock.patch.object(relay.Barrier, 'enable_tick_dynamic', stop), mock.patch.dict('os.environ', env), \
                    mock.patch.object(sys, 'argv', argv), self.assertRaises(Configured):
                relay.main()
            self.assertEqual(made[0].get('fine'), fine)


if __name__ == '__main__':
    unittest.main()
