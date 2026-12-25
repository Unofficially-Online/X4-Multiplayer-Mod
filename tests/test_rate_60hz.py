"""Tests for opt-in M3 60 Hz Cadence Mode (X4LS_RATE_60HZ=1):
- Default OFF preserves legacy relay kmax <= 8 and RatePolicy behavior.
- kmax scaling up to 12 when tick_hz > 40 with exact k = ceil(rtt_p90_s * tick_hz) + 1.
- Eliminates the 50 Hz ceiling at 150 ms RTT while keeping k small (1..4) on LAN.
- Smooth 60 Hz headroom ladder [20, 25, 30, 40, 45, 50, 60] with asymmetric hysteresis.
- Zero extra render-frame reserve when tick_hz >= 45.
- Game-time cadence invariance (dt_for_hz + accumulated step-time drift + GameTimeCadence).
"""
import os
from pathlib import Path
import struct
import subprocess
import sys
import unittest
from unittest import mock

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT/'tools/dev'))
sys.path.insert(0, str(ROOT/'src'))
import native_gate_adaptive as adaptive  # noqa: E402
import native_gate_relay as relay  # noqa: E402
import native_gate_tick_rate as tick_rate  # noqa: E402
from lockstep.launcher import session as launcher_session  # noqa: E402

TOKEN = 'a'*32


def addr(slot):
    return ('127.0.0.1', 12000+slot)


def state_pkt(slot, tick, hz=30, epoch=0, clients=2):
    game = 10.0+tick/hz
    g_hex = struct.pack('>d', game).hex()
    return f'NGSTATE|5|{TOKEN}|{slot}|{tick}|{g_hex}|{g_hex}|{"b"*64}|{clients}|{epoch}|'.encode('ascii')


def measured_60hz_barrier(rtt_ms, tick_hz=30, kmax=8, rate_60hz=True, delay=True, hi=60):
    """Build an AdaptiveBarrier with tick-0 reports, NGEARLY/NGDELAY (if delay=True), and measured pongs at rtt_ms."""
    b = adaptive.AdaptiveBarrier(
        TOKEN, ticks=10000, hold_tick=10**6, hold_seconds=0, relative_real=True,
        clients=2, kmax=kmax, tick_hz=tick_hz, samples=4, early=delay, delay=delay,
        rate_60hz=rate_60hz,
    )
    b.enable_tick_dynamic(20, hi)
    now = 0.0
    for s in (1, 2):
        b.receive(state_pkt(s, 0, hz=tick_hz), addr(s), now)
        if delay:
            b.receive(f'NGEARLY|5|{TOKEN}|{s}|1'.encode('ascii'), addr(s), now)
            b.receive(f'NGDELAY|5|{TOKEN}|{s}|1'.encode('ascii'), addr(s), now)
    rtt_s = rtt_ms/1000.0
    for _ in range(6):
        out = b.poll(now)
        now += rtt_s
        for a, p in out:
            if p.startswith(b'NGPING|'):
                f = p.decode('ascii').split('|')
                b.receive(f'NGPONG|5|{TOKEN}|{f[3]}|{f[4]}|0'.encode('ascii'), a, now)
        now += 0.025
    b.poll(now)
    return b, now


class DefaultOffSwitchTests(unittest.TestCase):
    """With X4LS_RATE_60HZ unset or != '1', legacy behavior stays 100% unchanged."""

    def test_switch_defaults_off_and_respects_env(self):
        self.assertFalse(tick_rate.rate_60hz_enabled({}))
        self.assertFalse(tick_rate.rate_60hz_enabled({'X4LS_RATE_60HZ': '0'}))
        self.assertFalse(tick_rate.rate_60hz_enabled({'X4LS_RATE_60HZ': 'true'}))
        self.assertTrue(tick_rate.rate_60hz_enabled({'X4LS_RATE_60HZ': '1'}))

    def test_default_off_keeps_legacy_kmax_and_50hz_ceiling_at_150ms_rtt(self):
        with mock.patch.dict(os.environ, {}, clear=False):
            os.environ.pop('X4LS_RATE_60HZ', None)
            with self.assertRaises(ValueError):
                adaptive.AdaptiveBarrier(TOKEN, clients=2, kmax=9, tick_hz=60)
            p = tick_rate.RatePolicy(20, 60)
            self.assertFalse(p.rate_60hz)
            self.assertEqual((p.keep, p.up, p.gentle), (tick_rate.KEEP, tick_rate.UP, True))
            b, _ = measured_60hz_barrier(150.0, tick_hz=30, kmax=8, rate_60hz=False, delay=True, hi=60)
            # Legacy kmax=8 at 150 ms RTT + 10 ms margin caps sustainable rate at 8 / 0.160 = 50.0 Hz.
            self.assertAlmostEqual(b.rate_net_max(), 50.0, places=3)


class KmaxScalingTests(unittest.TestCase):
    """60 Hz mode scales kmax cleanly up to 12 when tick_hz > 40 and computes exact k."""

    def test_kmax_scales_above_40hz_only_in_60hz_mode(self):
        for hz in tick_rate.LADDER_60HZ:
            self.assertEqual(tick_rate.kmax_for_hz(hz, base_kmax=8, rate_60hz=False), 8)
        expected = {20: 8, 25: 8, 30: 8, 35: 8, 40: 8, 45: 9, 50: 10, 55: 11, 60: 12}
        for hz, cap in expected.items():
            self.assertEqual(tick_rate.kmax_for_hz(hz, base_kmax=8, rate_60hz=True), cap, hz)

    def test_exact_k_at_150ms_rtt_and_small_k_on_lan(self):
        # 150 ms RTT: ceil(0.150 * hz) + 1
        self.assertEqual(tick_rate.compute_k_60hz(150, 30), 6)
        self.assertEqual(tick_rate.compute_k_60hz(150, 40), 7)
        self.assertEqual(tick_rate.compute_k_60hz(150, 45), 8)
        self.assertEqual(tick_rate.compute_k_60hz(150, 50), 9)
        self.assertEqual(tick_rate.compute_k_60hz(150, 60), 10)
        # Low-latency LAN stays small (1..4) even at 60 Hz.
        self.assertEqual(tick_rate.compute_k_60hz(0, 60), 1)
        self.assertEqual(tick_rate.compute_k_60hz(10, 60), 2)
        self.assertEqual(tick_rate.compute_k_60hz(20, 60), 3)
        self.assertEqual(tick_rate.compute_k_60hz(40, 60), 4)
        # Extreme RTT clamps to kmax=12 in 60 Hz mode vs 8 in default mode.
        self.assertEqual(tick_rate.compute_k_60hz(500, 60, rate_60hz=True), 12)
        self.assertEqual(tick_rate.compute_k_60hz(500, 60, rate_60hz=False), 8)

    def test_adaptive_barrier_eliminates_50hz_ceiling_at_150ms_rtt(self):
        # Follow mode (delay=True) with lookahead=12 + rate_60hz=True scales effective_kmax: 8 (<=40) -> 10 (50) -> 12 (60).
        b, now = measured_60hz_barrier(150.0, tick_hz=30, kmax=12, rate_60hz=True, delay=True, hi=60)
        self.assertEqual(b.lookahead, 12)
        self.assertEqual(b.effective_kmax(30), 8)
        self.assertEqual(b.effective_kmax(50), 10)
        self.assertEqual(b.effective_kmax(60), 12)
        self.assertGreaterEqual(b.rate_net_max(), 60.0)
        b.delay_from = 0.0
        self.assertEqual(b.delay_steps(now, 60, 6), 10)
        self.assertEqual(b.delay_steps(now, 50, 6), 9)
        self.assertEqual(b.delay_steps(now, 45, 6), 8)
        self.assertEqual(b.delay_steps(now, 30, 6), 6)

        # Non-follow mode with lookahead=12 also plans k=10 for 150 ms RTT so 60 Hz is reachable.
        b_fixed, _ = measured_60hz_barrier(150.0, tick_hz=30, kmax=12, rate_60hz=True, delay=False, hi=60)
        self.assertEqual(b_fixed.schedule.entries[0][1]-1, 10)
        self.assertGreaterEqual(b_fixed.rate_net_max(), 60.0)

        # On 20 ms LAN, k stays small (3) even with lookahead=12 and 60 Hz ceiling!
        b_lan, _ = measured_60hz_barrier(20.0, tick_hz=30, kmax=12, rate_60hz=True, delay=False, hi=60)
        self.assertEqual(b_lan.schedule.entries[0][1]-1, 3)

        # Explicit kmax=12 is accepted when X4LS_RATE_60HZ=1, while 13 is rejected.
        with mock.patch.dict(os.environ, {'X4LS_RATE_60HZ': '1'}):
            b12 = adaptive.AdaptiveBarrier(TOKEN, clients=2, kmax=12, tick_hz=60)
            self.assertTrue(b12.rate_60hz)
            self.assertEqual(b12.lookahead, 12)
            self.assertEqual(b12.effective_kmax(60), 12)
            with self.assertRaises(ValueError):
                adaptive.AdaptiveBarrier(TOKEN, clients=2, kmax=13, tick_hz=60)

    def test_hard_lookahead_clamp_prevents_deadlock_on_40_to_50hz_at_150ms_rtt(self):
        """Live regression: X4LS_RATE_60HZ=1 with lookahead=8, 150 ms RTT, busy=17.25 ms must NEVER emit k > 8
        (which deadlocked clients enforcing lag <= lookahead + 1), while lookahead=12 advances cleanly 40->50->60 Hz."""
        # Case 1: lookahead=8 + X4LS_RATE_60HZ=1 -> hard clamp k <= 8, rate_net_max < 50 Hz, zero deadlock!
        b8, now = measured_60hz_barrier(150.0, tick_hz=40, kmax=8, rate_60hz=True, delay=True, hi=60)
        self.assertEqual(b8.lookahead, 8)
        for hz in (30, 40, 45, 50, 60):
            self.assertLessEqual(b8.effective_kmax(hz), 8, hz)
        # rate_net_max caps safely at 1000 * (8 - 1) / 150 = 46.67 Hz (so ladder holds <= 45 Hz, never forcing k=9).
        self.assertLess(b8.rate_net_max(), 50.0)
        self.assertGreaterEqual(b8.rate_net_max(), 45.0)
        b8.delay_from = 0.0
        # Even if delay_steps is queried for 50 or 60 Hz, k strictly clamps to lookahead=8 (lag <= 9).
        self.assertEqual(b8.delay_steps(now, 50, 7), 8)
        self.assertEqual(b8.delay_steps(now, 60, 7), 8)
        # Run barrier steps with simulated client check `lag <= lookahead + 1`: must advance with zero deadlock.
        b8.released = 150
        b8.released_at[150] = now+5.0
        b8.next_permit = 158
        b8.rate.add(180, 50)
        b8.epochs = {1: len(b8.schedule), 2: len(b8.schedule)}
        b8.delay_hz = 40
        b8.delay_policy(now+5.0)
        for start, lag, pilot in b8.schedule.entries:
            self.assertLessEqual(lag-1, b8.lookahead)
            self.assertLessEqual(lag, b8.lookahead+1)
            self.assertLessEqual(pilot, adaptive.PILOT_DELAY_MAX)

        # Case 2: lookahead=12 + X4LS_RATE_60HZ=1 -> 150 ms RTT advances cleanly 40 -> 50 Hz (k=9) -> 60 Hz (k=10)!
        b12, now12 = measured_60hz_barrier(150.0, tick_hz=40, kmax=12, rate_60hz=True, delay=True, hi=60)
        self.assertEqual(b12.lookahead, 12)
        self.assertGreaterEqual(b12.rate_net_max(), 60.0)
        b12.delay_from = 0.0
        b12.released = 150
        b12.released_at[150] = now12+5.0
        b12.next_permit = 158
        b12.epochs = {1: len(b12.schedule), 2: len(b12.schedule)}
        b12.delay_hz = 40
        # Step 40 -> 50 Hz: delay_policy announces k=9 (lag=10 <= 13), valid under lookahead=12.
        b12.rate.add(180, 50)
        b12.delay_policy(now12+5.0)
        self.assertEqual(b12.schedule.entries[-1][1], 10)   # lag=10 -> k=9
        self.assertLessEqual(b12.schedule.entries[-1][1]-1, b12.lookahead)
        # Acknowledge epoch 2 and advance to 50 -> 60 Hz: announces k=10 (lag=11 <= 13), valid under lookahead=12.
        b12.released = b12.schedule.entries[-1][0]+10
        b12.released_at[b12.released] = now12+8.0
        b12.next_permit = b12.released+10
        b12.epochs = {1: len(b12.schedule), 2: len(b12.schedule)}
        b12.rate.add(b12.next_permit+20, 60)
        b12.delay_policy(now12+8.0)
        self.assertEqual(b12.schedule.entries[-1][1], 11)   # lag=11 -> k=10
        self.assertLessEqual(b12.schedule.entries[-1][1]-1, b12.lookahead)


class LadderAndFrameReserveTests(unittest.TestCase):
    """Smooth 60 Hz ladder [20, 25, 30, 40, 45, 50, 60], asymmetric hysteresis, and zero frame reserve >= 45 Hz."""

    def run_policy(self, policy, start_hz, busy_fn, seconds, frame_ms=4.0, net_max_hz=None):
        hz = start_hz
        now = 0.0
        history = []
        while now < seconds:
            now += 0.5
            ms = busy_fn(now)
            for slot in (1, 2):
                policy.load(slot, now, 0, int(ms*1000), 15, int(ms*1000), hz, int(frame_ms*1000))
            nxt = policy.decide(now, hz, (1, 2), measured_hz=min(hz, 1000.0/ms), net_max_hz=net_max_hz,
                                rates=relay.TICK_RATES)
            if nxt is not None:
                history.append((now, hz, nxt, policy.last['why']))
                hz = nxt
        return hz, history

    def test_zero_extra_render_frame_reserve_at_45hz_and_above(self):
        for hz in (45, 50, 55, 60):
            self.assertEqual(tick_rate.keep_frames(hz, 1.0, rate_60hz=True), 0.0)
            self.assertEqual(tick_rate.room_frames(hz, 1.0, rate_60hz=True), 0.0)
            self.assertEqual(tick_rate.room_frames(hz, 0.0, rate_60hz=True), 0.0)
        # Below 45 Hz with explicit scale=1.0, reserve still applies.
        self.assertGreater(tick_rate.keep_frames(30, 1.0, rate_60hz=True), 0.0)
        self.assertGreater(tick_rate.room_frames(30, 1.0, rate_60hz=True), 0.0)
        # Default mode still has nonzero room_frames even at 60 Hz.
        self.assertGreater(tick_rate.room_frames(60, 0.0, rate_60hz=False), 0.0)

        # Even with frames=1.0 and 5 ms extra frame cost, 60 Hz mode reaches 60 Hz at 14.0 ms step time.
        p60 = tick_rate.RatePolicy(20, 60, frames=1.0, rate_60hz=True)
        hz60, hist = self.run_policy(p60, 30, lambda t: 14.0, 45.0, frame_ms=5.0, net_max_hz=75.0)
        self.assertEqual(hz60, 60)
        self.assertTrue(all(to in tick_rate.LADDER_60HZ for _, _, to, _ in hist))

        # By contrast, legacy mode with frames=1.0 and 5 ms extra frame cost is held well below 60 Hz.
        pleg = tick_rate.RatePolicy(20, 60, frames=1.0, rate_60hz=False)
        hzleg, _ = self.run_policy(pleg, 30, lambda t: 14.0, 30.0, frame_ms=5.0, net_max_hz=75.0)
        self.assertLess(hzleg, 60)

    def test_headroom_ladder_and_asymmetric_hysteresis(self):
        p = tick_rate.RatePolicy(20, 60, rate_60hz=True)
        self.assertEqual((p.keep, p.up, p.down_settle, p.up_settle, p.warmup_epochs), (0.95, 0.88, 4, 4, 3))

        # At 14.0 ms (<= 0.88 * 16.667 = 14.667 ms), climbs cleanly along the ladder to 60 Hz.
        hz, hist = self.run_policy(p, 25, lambda t: 14.0, 45.0, net_max_hz=75.0)
        self.assertEqual(hz, 60)
        for _, _, to, _ in hist:
            self.assertIn(to, tick_rate.LADDER_60HZ)

        # Deadband at 60 Hz: 15.2 ms (91.2% of 16.667 ms, between 88% and 95%) stays locked at 60 Hz.
        p_hold = tick_rate.RatePolicy(20, 60, rate_60hz=True)
        hz_hold, hist_hold = self.run_policy(p_hold, 60, lambda t: 15.2, 15.0, net_max_hz=75.0)
        self.assertEqual(hz_hold, 60)
        self.assertEqual(hist_hold, [])

        # At 15.2 ms starting from 55 Hz: 15.2 > 0.88 * 16.667, so it holds 55 Hz and does NOT hunt into 60 Hz.
        p_cap = tick_rate.RatePolicy(20, 60, rate_60hz=True)
        hz_cap, hist_cap = self.run_policy(p_cap, 55, lambda t: 15.2, 20.0, net_max_hz=75.0)
        self.assertEqual(hz_cap, 55)
        self.assertEqual(hist_cap, [])

        # Sustained overload (21 ms) drops cleanly after warmup + down_settle=4 consecutive epochs.
        p_drop = tick_rate.RatePolicy(20, 60, rate_60hz=True, warmup_epochs=0)
        hz_after_spike, hist_drop = self.run_policy(p_drop, 60, lambda t: 21.0, 3.0, net_max_hz=75.0)
        self.assertLessEqual(hz_after_spike, 45)
        self.assertEqual(hist_drop[0][3], 'down')
        self.assertLessEqual(hist_drop[0][0], 2.5)

    def test_150ms_rtt_session_reaches_60hz_when_enabled_vs_capped_at_50hz_when_off(self):
        # Enable 60 Hz mode with lookahead=12: 150 ms RTT + 17.25 ms reaches 50 Hz, 14.0 ms reaches 60 Hz!
        b_on, _ = measured_60hz_barrier(150.0, tick_hz=30, kmax=12, rate_60hz=True, delay=True, hi=60)
        hz_50, _ = self.run_policy(b_on.rate_policy, 40, lambda t: 17.25, 30.0, frame_ms=4.0,
                                   net_max_hz=b_on.rate_net_max())
        self.assertEqual(hz_50, 50)
        b_on60, _ = measured_60hz_barrier(150.0, tick_hz=30, kmax=12, rate_60hz=True, delay=True, hi=60)
        hz_on, _ = self.run_policy(b_on60.rate_policy, 30, lambda t: 14.0, 45.0, frame_ms=4.0,
                                   net_max_hz=b_on60.rate_net_max())
        self.assertEqual(hz_on, 60)

        # With lookahead=8 and X4LS_RATE_60HZ=1: safely clamps <= 45 Hz at 150 ms RTT (never forces k=9 > 8).
        b_clamp, _ = measured_60hz_barrier(150.0, tick_hz=40, kmax=8, rate_60hz=True, delay=True, hi=60)
        hz_clamp, _ = self.run_policy(b_clamp.rate_policy, 40, lambda t: 17.25, 30.0, frame_ms=4.0,
                                      net_max_hz=b_clamp.rate_net_max())
        self.assertLessEqual(hz_clamp, 45)

        # Default OFF: same 150 ms RTT + 14.0 ms CPU is capped at <= 50 Hz by kmax=8!
        b_off, _ = measured_60hz_barrier(150.0, tick_hz=30, kmax=8, rate_60hz=False, delay=True, hi=60)
        hz_off, _ = self.run_policy(b_off.rate_policy, 30, lambda t: 14.0, 30.0, frame_ms=4.0,
                                    net_max_hz=b_off.rate_net_max())
        self.assertLessEqual(hz_off, 50)


class WallTests(unittest.TestCase):
    """A PC whose load at one rate promises room the next rate does not have (21 Dec: 17.2 ms at 40 Hz, full at 45 with 43.7
    steps made): work that fits into the pace hold is no load, until there is no hold left."""

    def play(self, policy, seconds, seen=lambda t: 17.2, full=lambda t: 1000/43.7, hz=40):
        now, pending, changes, made_sum = 0.0, None, [], 0.0
        for _ in range(int(seconds/0.5)):
            now += 0.5
            if pending and now >= pending[0]:
                hz, pending = pending[1], None
            made = min(hz, 1000/full(now))
            busy = 1000/made if made < hz else seen(now)
            for slot in (1, 2):
                policy.load(slot, now, 0, int(1000*busy), int(made/2), int(1200*busy), hz)
            made_sum += made
            target = policy.decide(now, hz, (1, 2), measured_hz=made, net_max_hz=75.0, blocked=pending is not None)
            if target is not None:
                changes.append((now, hz, target, policy.last['why']))
                pending = (now+40/made, target)
        return hz, changes, made_sum/int(seconds/0.5)

    def test_a_rate_that_does_not_hold_is_not_tried_again_at_once(self):
        hz, changes, mean = self.play(tick_rate.RatePolicy(20, 60, rate_60hz=True), 900)
        with mock.patch.object(tick_rate.RatePolicy, 'wall', lambda self, now, hz, want, *rest: want):
            _, before, mean_before = self.play(tick_rate.RatePolicy(20, 60, rate_60hz=True), 900)
        self.assertGreater(len(before), 150)                    # the game of the logs: up and down every few seconds
        self.assertLess(len(changes), 30, changes)
        self.assertGreaterEqual(mean, mean_before-0.7, (mean, mean_before))   # as fast (42 all the time, not 40 and 43.7 by turns)
        self.assertEqual({to for _, _, to, why in changes if why == 'down'}, {42})   # just under what they made, not 40

    def test_the_wall_goes_when_the_load_does(self):
        policy = tick_rate.RatePolicy(20, 60, rate_60hz=True)
        light = lambda t: t >= 300
        hz, changes, _ = self.play(policy, 330, seen=lambda t: 12.0 if light(t) else 17.2, full=lambda t: 13.0 if light(t) else 1000/43.7)
        self.assertGreaterEqual(hz, 55, changes)
        self.assertIsNone(policy.wall_hz)

    def test_a_heavier_scene_still_goes_down_from_the_wall(self):
        policy = tick_rate.RatePolicy(20, 60, rate_60hz=True)
        hz, changes, _ = self.play(policy, 200, seen=lambda t: 30.0 if t >= 150 else 17.2, full=lambda t: 31.0 if t >= 150 else 1000/43.7)
        self.assertLessEqual(hz, 32, changes)
        self.assertGreaterEqual(hz, 25, changes)


class GameTimeCadenceInvarianceTests(unittest.TestCase):
    """dt_for_hz + accumulated step-time drift verification + GameTimeCadence."""

    def test_dt_for_hz_and_accumulated_step_time_invariance(self):
        self.assertAlmostEqual(tick_rate.dt_for_hz(60), 1.0/60.0, places=15)
        self.assertAlmostEqual(tick_rate.dt_for_hz(30), 1.0/30.0, places=15)
        with self.assertRaises(ValueError):
            tick_rate.dt_for_hz(0)
        with self.assertRaises(ValueError):
            tick_rate.dt_for_hz(-30)

        # 60 steps @ 60 Hz == 30 steps @ 30 Hz == 1.000 s game time.
        res_1s = tick_rate.verify_step_time_invariance(60, 30, duration_s=1.0, tol=1e-12)
        self.assertTrue(res_1s['ok'], res_1s)
        self.assertEqual((res_1s['steps_a'], res_1s['steps_b']), (60, 30))
        self.assertAlmostEqual(res_1s['time_a'], 1.0, places=12)
        self.assertAlmostEqual(res_1s['time_b'], 1.0, places=12)

        # Across all 60 Hz ladder rungs over 1 s and 120 s.
        for hz in tick_rate.LADDER_60HZ:
            self.assertTrue(tick_rate.verify_step_time_invariance(60, hz, duration_s=1.0, tol=1e-12)['ok'], hz)
            self.assertTrue(tick_rate.verify_step_time_invariance(60, hz, duration_s=120.0, tol=1e-9)['ok'], hz)

    def test_game_time_cadence_fires_identically_at_30hz_and_60hz(self):
        c30 = (tick_rate.GameTimeCadence(0.5), tick_rate.GameTimeCadence(1.0), tick_rate.GameTimeCadence(5.0))
        c60 = (tick_rate.GameTimeCadence(0.5), tick_rate.GameTimeCadence(1.0), tick_rate.GameTimeCadence(5.0))
        t30 = 0.0
        for _ in range(120*30):
            t30 += tick_rate.dt_for_hz(30)
            for c in c30:
                c.poll(t30)
        t60 = 0.0
        for _ in range(120*60):
            t60 += tick_rate.dt_for_hz(60)
            for c in c60:
                c.poll(t60)
        self.assertEqual([c.fire_count for c in c30], [240, 120, 24])
        self.assertEqual([c.fire_count for c in c60], [240, 120, 24])

        # Jump guard: fires once, no burst catch-up.
        jump = tick_rate.GameTimeCadence(1.0)
        self.assertTrue(jump.poll(10.5))
        self.assertFalse(jump.poll(10.6))
        self.assertTrue(jump.poll(11.0))
        self.assertEqual(jump.fire_count, 2)

    def test_schedule_clock_stays_exact_across_60hz_ladder_switches(self):
        sched = tick_rate.RateSchedule(20)
        real, start, tick = 100.0, 100.0, 0
        for hz in tick_rate.LADDER_60HZ:
            if tick:
                sched.add(tick+1, hz)
            for _ in range(hz*5):
                tick += 1
                real += tick_rate.dt_for_hz(hz)
            self.assertTrue(relay.elapsed_real_equal([real, real], [start, start], tick, hz, sched.elapsed(tick)), hz)


class RelayCliOptInTests(unittest.TestCase):
    """CLI respects X4LS_RATE_60HZ=1 for --lookahead up to 12 and defaults OFF otherwise."""

    def test_cli_lookahead_12_requires_opt_in_env(self):
        cmd = [
            sys.executable, str(ROOT/'tools/dev/native_gate_relay.py'),
            '--port', '0', '--token', TOKEN, '--report', str(ROOT/'.local/never_60hz.json'),
            '--adaptive', '--lookahead', '12', '--tick-hz', '60', '--tick-dynamic', '20:60',
        ]
        env_off = dict(os.environ)
        env_off.pop('X4LS_RATE_60HZ', None)
        res_off = subprocess.run(cmd, env=env_off, capture_output=True, text=True, timeout=30)
        self.assertNotEqual(res_off.returncode, 0)
        self.assertIn('--lookahead must be 0..8', res_off.stderr)

        class Captured(Exception):
            pass

        def capture(barrier, lo, hi, **policy):
            barrier.rate_policy = tick_rate.RatePolicy(lo, hi, rate_60hz=barrier.rate_60hz, **policy)
            raise Captured(barrier)

        argv = ['relay', '--port', '0', '--token', TOKEN, '--report', str(ROOT/'.local/never_60hz.json'),
                '--adaptive', '--lookahead', '12', '--tick-hz', '60', '--tick-dynamic', '20:60']
        with mock.patch.dict(os.environ, {'X4LS_RATE_60HZ': '1'}), \
                mock.patch.object(sys, 'argv', argv), \
                mock.patch.object(relay.Barrier, 'enable_tick_dynamic', capture), \
                self.assertRaises(Captured) as raised:
            relay.main()
        barrier = raised.exception.args[0]
        self.assertTrue(barrier.rate_60hz)
        self.assertEqual(barrier.kmax, 12)
        self.assertEqual(barrier.lookahead, 12)
        self.assertTrue(barrier.rate_policy.rate_60hz)

    def test_launcher_session_raises_adaptive_kmax_to_12_only_when_rate_60hz_enabled(self):
        with mock.patch.dict(os.environ, {}, clear=False):
            os.environ.pop('X4LS_RATE_60HZ', None)
            self.assertEqual(launcher_session.adaptive_kmax(), 8)
            self.assertEqual(launcher_session.adaptive_pilot_max(), 10)
            self.assertIn('native_gate_lookahead_max = 8', launcher_session.adaptive_tail())
            args_off = ' '.join(launcher_session.adaptive_relay_args())
            self.assertIn('--lookahead 8', args_off)
            self.assertIn('--adaptive-pilot-max 10', args_off)

        with mock.patch.dict(os.environ, {'X4LS_RATE_60HZ': '1'}):
            self.assertEqual(launcher_session.adaptive_kmax(), 12)
            self.assertEqual(launcher_session.adaptive_pilot_max(), 14)
            self.assertIn('native_gate_lookahead_max = 12', launcher_session.adaptive_tail())
            self.assertIn('native_gate_tick_hz = 60', launcher_session.adaptive_tail())
            args_on = ' '.join(launcher_session.adaptive_relay_args())
            self.assertIn('--lookahead 12', args_on)
            self.assertIn('--adaptive-pilot-max 14', args_on)

    def test_start_high_at_60hz_and_direct_drop_on_overload(self):
        """Under X4LS_RATE_60HZ=1, start at 60 Hz (overridable via X4LS_RATE_START_HZ) and drop directly to the fitting rung."""
        self.assertEqual(tick_rate.rate_start_hz(default=25, environ={}), 25)
        self.assertEqual(tick_rate.rate_start_hz(default=25, environ={'X4LS_RATE_60HZ': '1'}), 60)
        self.assertEqual(tick_rate.rate_start_hz(default=25, environ={'X4LS_RATE_60HZ': '1', 'X4LS_RATE_START_HZ': '45'}), 45)
        self.assertEqual(tick_rate.rate_start_hz(default=25, environ={'X4LS_RATE_60HZ': '1'}, lookahead=12, rtt_ms=150), 60)
        self.assertEqual(tick_rate.rate_start_hz(default=25, environ={'X4LS_RATE_60HZ': '1'}, lookahead=8, rtt_ms=150), 45)
        self.assertEqual(tick_rate.rate_start_hz(default=25, environ={'X4LS_RATE_60HZ': '1', 'X4LS_RATE_START_HZ': '99'}), 99)
        with self.assertRaises(ValueError):
            tick_rate.rate_start_hz(default=25, environ={'X4LS_RATE_60HZ': '1', 'X4LS_RATE_START_HZ': '121'})

        with mock.patch.dict(os.environ, {'X4LS_RATE_60HZ': '1', 'X4LS_RATE_START_HZ': '50'}):
            self.assertEqual(launcher_session.adaptive_start_hz(), 50)
            self.assertIn('native_gate_tick_hz = 50', launcher_session.adaptive_tail())

        # Direct ladder step-down from 60 Hz on sustained overload (4 epochs), no slow intermediate plateau at 40 Hz.
        for busy_ms, expected_hz in ((18.0, 50), (22.0, 40), (28.0, 30), (35.0, 25)):
            p = tick_rate.RatePolicy(20, 60, rate_60hz=True, warmup_epochs=0)
            hz = 60
            changes = []
            for i in range(1, 8):
                now = i*0.5
                for slot in (1, 2):
                    p.load(slot, now, 0, int(busy_ms*1000), 15, int(busy_ms*1000), hz, 4000)
                nxt = p.decide(now, hz, (1, 2), measured_hz=min(hz, 1000.0/busy_ms), net_max_hz=73.3,
                               rates=relay.TICK_RATES)
                if nxt is not None:
                    changes.append((now, hz, nxt))
                    hz = nxt
                    break
            self.assertEqual(len(changes), 1, (busy_ms, changes))
            self.assertEqual(hz, expected_hz, (busy_ms, changes))


class FreezeResistanceTests(unittest.TestCase):
    """Freeze-resistance mechanisms for X4LS_RATE_60HZ=1: warmup grace, spike rejection, down_settle=4, fast rebound."""

    def feed(self, policy, hz, busy_ms, step_idx, frame_ms=4.0, net_max_hz=73.3):
        now = step_idx*0.5
        for slot in (1, 2):
            policy.load(slot, now, 0, int(busy_ms*1000), 15, int(busy_ms*1000), hz, int(frame_ms*1000))
        return policy.decide(now, hz, (1, 2), measured_hz=min(hz, 1000.0/busy_ms), net_max_hz=net_max_hz,
                             rates=relay.TICK_RATES)

    def test_noisy_startup_ticks_during_warmup_do_not_drop_60hz(self):
        p = tick_rate.RatePolicy(20, 60, rate_60hz=True)
        self.assertEqual(p.warmup_remaining, 3)
        # First call sets next_at (epoch 0), then 3 noisy warmup epochs (90, 150, 45 ms) never drop 60 Hz.
        self.assertIsNone(self.feed(p, 60, 90.0, 0))
        for i, noisy in enumerate((90.0, 150.0, 45.0), start=1):
            self.assertIsNone(self.feed(p, 60, noisy, i), (i, noisy))
        self.assertEqual(p.warmup_remaining, 0)
        # Settled post-warmup at 12 ms stays rock-solid at 60 Hz with zero stale warmup pollution.
        for i in range(4, 9):
            self.assertIsNone(self.feed(p, 60, 12.0, i))
            self.assertEqual(p.last['steady_busy_ms'], 12.0)

        # Env var configurability: X4LS_RATE_WARMUP_EPOCHS and X4LS_RATE_DOWN_SETTLE.
        self.assertEqual(tick_rate.rate_warmup_epochs({'X4LS_RATE_WARMUP_EPOCHS': '5'}), 5)
        self.assertEqual(tick_rate.rate_down_settle({'X4LS_RATE_DOWN_SETTLE': '6'}), 6)
        with mock.patch.dict(os.environ, {'X4LS_RATE_60HZ': '1', 'X4LS_RATE_WARMUP_EPOCHS': '5', 'X4LS_RATE_DOWN_SETTLE': '6'}):
            pe = tick_rate.RatePolicy(20, 60)
            self.assertEqual((pe.warmup_epochs, pe.down_settle), (5, 6))

    def test_transient_200ms_freeze_spike_for_1_or_2_epochs_does_not_drop_60hz(self):
        p = tick_rate.RatePolicy(20, 60, rate_60hz=True, warmup_epochs=0)
        self.feed(p, 60, 12.0, 0)
        # 5 calm epochs establish steady_busy_ms = 12.0 ms.
        for i in range(1, 6):
            self.assertIsNone(self.feed(p, 60, 12.0, i))
            self.assertEqual(p.last['transient_freeze'], 0)
        # 2 consecutive 200 ms OS/shader freeze epochs: flagged transient_freeze=1, never drops 60 Hz!
        for i in (6, 7):
            self.assertIsNone(self.feed(p, 60, 200.0, i))
            self.assertEqual(p.last['transient_freeze'], 1)
            self.assertEqual(p.last['steady_busy_ms'], 12.0)
            self.assertEqual(p.down_runs, 0)
        # Returning to 12 ms stays locked at 60 Hz.
        for i in (8, 9, 10):
            self.assertIsNone(self.feed(p, 60, 12.0, i))

    def test_sustained_28ms_overload_drops_to_30hz_and_12ms_rebounds_in_2_epochs(self):
        p = tick_rate.RatePolicy(20, 60, rate_60hz=True, warmup_epochs=0)
        self.feed(p, 60, 28.0, 0)
        # Epochs 1..3 count up to down_settle=4 without premature drop.
        for i in (1, 2, 3):
            self.assertIsNone(self.feed(p, 60, 28.0, i))
            self.assertEqual(p.down_runs, i)
        # Epoch 4 confirms sustained 28 ms overload and drops directly to 30 Hz.
        target = self.feed(p, 60, 28.0, 4)
        self.assertEqual(target, 30)
        self.assertEqual(p.last['why'], 'down')
        self.assertEqual(p.rebound_hz, 60)

        # Returning to 12 ms (< 0.80 * 16.667 ms = 13.33 ms): rebounds immediately to 60 Hz on 2nd consecutive epoch!
        self.assertIsNone(self.feed(p, 30, 12.0, 5))
        self.assertEqual(p.rebound_runs, 1)
        rebound = self.feed(p, 30, 12.0, 6)
        self.assertEqual(rebound, 60)
        self.assertEqual(p.last['why'], 'rebound')
        self.assertIsNone(p.rebound_hz)

        # reset_warmup re-arms grace window cleanly (e.g. after resync).
        p.warmup_epochs = 3
        p.reset_warmup()
        self.assertEqual(p.warmup_remaining, 3)


if __name__ == '__main__':
    unittest.main()
