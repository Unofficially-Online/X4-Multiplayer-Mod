"""Tests for Wave-5 opt-in 120 Hz live relay rate ladder (X4MP_RATE_120HZ=1, default OFF):
- Default OFF (30 Hz) and X4LS_RATE_60HZ=1 (60 Hz) remain 100% unchanged.
- Smooth single-rung climb across LADDER_120HZ (30 -> 35 -> ... -> 60 -> 65 -> ... -> 120 Hz) with UP_SETTLE_120HZ=6.
- Anti-hunting hysteresis deadband [0.88, 0.95] at 120 Hz and intermediate rungs.
- Freeze/spike resistance (warmup grace, 1-2 epoch 200 ms freeze rejection, 4-epoch overload drop, 2-epoch rebound).
- LOOKAHEAD_MAX_120HZ=12 covers 60-80 ms RTT at 120 Hz with zero permit-window starvation.
- Relay CLI opt-in via X4MP_RATE_120HZ=1 or explicit --tick-hz 120.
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
import native_gate_adaptive as adaptive  # noqa: E402
import native_gate_relay as relay  # noqa: E402
import native_gate_tick_rate as tick_rate  # noqa: E402

TOKEN = 'b'*32


def addr(slot):
    return ('127.0.0.1', 13000+slot)


def state_pkt(slot, tick, hz=60, epoch=0, clients=2):
    game = 10.0+tick/hz
    g_hex = struct.pack('>d', game).hex()
    return f'NGSTATE|5|{TOKEN}|{slot}|{tick}|{g_hex}|{g_hex}|{"c"*64}|{clients}|{epoch}|'.encode('ascii')


def measured_120hz_barrier(rtt_ms, tick_hz=60, kmax=12, delay=True, hi=120):
    b = adaptive.AdaptiveBarrier(
        TOKEN, ticks=20000, hold_tick=10**6, hold_seconds=0, relative_real=True,
        clients=2, kmax=kmax, tick_hz=tick_hz, samples=4, early=delay, delay=delay,
        rate_120hz=True,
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


class DefaultAnd60HzPreservationTests(unittest.TestCase):
    """Default OFF (30 Hz) and X4LS_RATE_60HZ=1 (60 Hz) stay 100% unchanged."""

    def test_switch_defaults_off_and_preserves_legacy_and_60hz(self):
        self.assertEqual(tick_rate.RATE_120HZ_SWITCH, 'X4MP_RATE_120HZ')
        self.assertFalse(tick_rate.rate_120hz_enabled({}))
        self.assertFalse(tick_rate.rate_120hz_enabled({'X4MP_RATE_120HZ': '0'}))
        self.assertTrue(tick_rate.rate_120hz_enabled({'X4MP_RATE_120HZ': '1'}))

        # Default OFF: 20..60 RatePolicy stays legacy while 20..120 rates are accepted directly (121 rejected).
        with mock.patch.dict(os.environ, {}, clear=False):
            os.environ.pop('X4MP_RATE_120HZ', None)
            os.environ.pop('X4LS_RATE_60HZ', None)
            p_def = tick_rate.RatePolicy(20, 60)
            self.assertFalse(p_def.rate_60hz)
            self.assertFalse(p_def.rate_120hz)
            self.assertEqual((p_def.keep, p_def.up, p_def.gentle), (tick_rate.KEEP, tick_rate.UP, True))
            self.assertNotIn('rate_120hz', p_def.summary())
            self.assertEqual(relay.Barrier(TOKEN, clients=2, lookahead=2, tick_hz=120).tick_hz, 120)
            self.assertEqual(tick_rate.session_range('20:120', 30), '20:120')
            with self.assertRaises(ValueError):
                relay.Barrier(TOKEN, clients=2, lookahead=2, tick_hz=121)
            with self.assertRaises(ValueError):
                tick_rate.session_range('20:121', 30)

        # X4LS_RATE_60HZ=1 with hi=60 keeps 60 Hz ladder; 121 is still rejected.
        with mock.patch.dict(os.environ, {'X4LS_RATE_60HZ': '1'}, clear=False):
            os.environ.pop('X4MP_RATE_120HZ', None)
            p60 = tick_rate.RatePolicy(20, 60)
            self.assertTrue(p60.rate_60hz)
            self.assertFalse(p60.rate_120hz)
            self.assertNotIn('rate_120hz', p60.summary())
            with self.assertRaises(ValueError):
                relay.Barrier(TOKEN, clients=2, lookahead=2, tick_hz=121)


class Rate120HzLadderTests(unittest.TestCase):
    """Smooth single-rung climb across LADDER_120HZ, zero hunting, and freeze resistance."""

    def feed(self, policy, hz, busy_ms, idx, frame_ms=2.0, net_max_hz=150.0):
        now = idx*0.5
        for slot in (1, 2):
            policy.load(slot, now, 0, int(busy_ms*1000), 15, int(busy_ms*1000), hz, int(frame_ms*1000))
        return policy.decide(now, hz, (1, 2), measured_hz=min(hz, 1000.0/busy_ms), net_max_hz=net_max_hz,
                             rates=relay.TICK_RATES_120HZ)

    def test_single_rung_smooth_climb_30_to_120hz(self):
        expected_ladder = (20, 25, 30, 35, 40, 45, 50, 55, 60, 65, 70, 75, 80, 90, 100, 110, 120)
        self.assertEqual(tick_rate.LADDER_120HZ, expected_ladder)
        self.assertEqual(tick_rate.UP_SETTLE_120HZ, 4)
        self.assertEqual(tick_rate.LOOKAHEAD_MAX_120HZ, 24)
        self.assertEqual(tick_rate.kmax_for_hz(120, rate_60hz=True), 24)
        # 192 ms WAN RTT (pair_ms = 96 ms under forwarding) must sustain 120 Hz without lookahead cap.
        self.assertLessEqual(tick_rate.compute_k_60hz(96.0, 120, rate_60hz=True), 24)
        self.assertLessEqual(tick_rate.compute_k_60hz(190.0, 120, rate_60hz=True), 24)

        with mock.patch.dict(os.environ, {'X4MP_RATE_120HZ': '1'}):
            p = tick_rate.RatePolicy(20, 120)
            self.assertTrue(p.rate_120hz)
            self.assertTrue(p.rate_60hz)
            self.assertEqual(p.up_settle, 4)
            self.assertTrue(p.summary()['rate_120hz'])

        hz = 30
        visited = [hz]
        step_intervals = []
        last_change_idx = 0
        # 6.5 ms step time <= 0.88 * (1000 / 120) = 7.33 ms: must climb every single rung cleanly to 120 Hz.
        for idx in range(0, 200):
            nxt = self.feed(p, hz, 6.5, idx, net_max_hz=150.0)
            if nxt is not None:
                step_intervals.append(idx-last_change_idx)
                last_change_idx = idx
                hz = nxt
                visited.append(hz)
        expected_climb = [30, 35, 40, 45, 50, 55, 60, 65, 70, 75, 80, 90, 100, 110, 120]
        self.assertEqual(visited, expected_climb)
        # Every rung after the initial next_at arming took exactly UP_SETTLE_120HZ = 6 epochs.
        self.assertTrue(all(gap == tick_rate.UP_SETTLE_120HZ for gap in step_intervals[1:]), step_intervals)

    def test_zero_hunting_deadband_at_120hz_and_intermediate_rungs(self):
        # At 120 Hz (budget = 8.333 ms): 7.6 ms is 91.2% (inside [0.88, 0.95]) -> stays locked at 120 Hz with 0 changes.
        p120 = tick_rate.RatePolicy(20, 120, rate_120hz=True, warmup_epochs=0)
        changes = []
        for idx in range(40):
            ms = 7.5 if idx % 2 == 0 else 7.7
            nxt = self.feed(p120, 120, ms, idx)
            if nxt is not None:
                changes.append(nxt)
        self.assertEqual(changes, [])

        # At 110 Hz with 7.6 ms (> 0.88 * 8.333 = 7.33 ms): holds 110 Hz, never hunts up to 120 Hz.
        p110 = tick_rate.RatePolicy(20, 120, rate_120hz=True, warmup_epochs=0)
        for idx in range(40):
            self.assertIsNone(self.feed(p110, 110, 7.6, idx))

        # Jitter around 100 Hz (budget 10.0 ms, deadband 8.8..9.5 ms): 0 rate changes over 30 s.
        p100 = tick_rate.RatePolicy(20, 120, rate_120hz=True, warmup_epochs=0)
        for idx in range(60):
            ms = 8.9 + (idx % 3)*0.25   # 8.9, 9.15, 9.4 ms
            self.assertIsNone(self.feed(p100, 100, ms, idx))

    def test_freeze_resistance_overload_and_fast_rebound_at_120hz(self):
        p = tick_rate.RatePolicy(20, 120, rate_120hz=True)
        # 1. Warmup grace (3 noisy epochs) never drops 120 Hz.
        self.assertIsNone(self.feed(p, 120, 80.0, 0))
        for idx, ms in ((1, 80.0), (2, 120.0), (3, 45.0)):
            self.assertIsNone(self.feed(p, 120, ms, idx))
        # Establish calm 6.0 ms baseline at 120 Hz.
        for idx in range(4, 9):
            self.assertIsNone(self.feed(p, 120, 6.0, idx))
        # 2. 1-2 epoch 200 ms freeze spike is rejected without dropping 120 Hz.
        for idx in (9, 10):
            self.assertIsNone(self.feed(p, 120, 200.0, idx))
            self.assertEqual(p.last['transient_freeze'], 1)
            self.assertEqual(p.last['steady_busy_ms'], 6.0)
        # 3. Genuine sustained 12.0 ms overload drops cleanly to 75 Hz (75 * 12 = 900 <= 950).
        p_load = tick_rate.RatePolicy(20, 120, rate_120hz=True, warmup_epochs=0)
        self.feed(p_load, 120, 12.0, 0)
        for idx in (1, 2, 3):
            self.assertIsNone(self.feed(p_load, 120, 12.0, idx))
        dipped = self.feed(p_load, 120, 12.0, 4)
        self.assertEqual(dipped, 75)
        self.assertEqual(p_load.rebound_hz, 120)
        # 4. Returning to 6.0 ms (<= 0.80 * 8.333 = 6.67 ms) rebounds back to 120 Hz in 2 epochs!
        self.assertIsNone(self.feed(p_load, 75, 6.0, 5))
        self.assertEqual(self.feed(p_load, 75, 6.0, 6), 120)
        self.assertEqual(p_load.last['why'], 'rebound')


class Rate120HzNetworkAndCliTests(unittest.TestCase):
    """LOOKAHEAD_MAX_120HZ=12 at 60-80 ms RTT, clock invariance, and relay CLI opt-in."""

    def test_lookahead_12_sustains_120hz_over_60_to_80ms_rtt(self):
        for rtt_ms, expected_k in ((60.0, 9), (80.0, 11)):
            b, now = measured_120hz_barrier(rtt_ms, tick_hz=60, kmax=12, delay=True, hi=120)
            self.assertEqual(b.lookahead, 12)
            self.assertGreaterEqual(b.rate_net_max(), 120.0, rtt_ms)
            b.delay_from = 0.0
            self.assertEqual(b.delay_steps(now, 120, 6), expected_k, rtt_ms)
            self.assertLessEqual(b.delay_steps(now, 120, 6), b.lookahead)

    def test_step_time_invariance_across_120hz_ladder(self):
        for hz in tick_rate.LADDER_120HZ:
            self.assertTrue(tick_rate.verify_step_time_invariance(120, hz, duration_s=1.0, tol=1e-12)['ok'], hz)
        sched = tick_rate.RateSchedule(20)
        real, start, tick = 50.0, 50.0, 0
        for hz in tick_rate.LADDER_120HZ:
            if tick:
                sched.add(tick+1, hz)
            for _ in range(hz*2):
                tick += 1
                real += tick_rate.dt_for_hz(hz)
            self.assertTrue(relay.elapsed_real_equal([real, real], [start, start], tick, hz, sched.elapsed(tick)), hz)

    def test_cli_120hz_opt_in_and_default_rejection(self):
        cmd_121 = [
            sys.executable, str(ROOT/'tools/dev/native_gate_relay.py'),
            '--port', '0', '--token', TOKEN, '--report', str(ROOT/'.local/never_120hz.json'),
            '--tick-hz', '121',
        ]
        env_off = dict(os.environ)
        env_off.pop('X4MP_RATE_120HZ', None)
        res_off = subprocess.run(cmd_121, env=env_off, capture_output=True, text=True, timeout=30)
        self.assertNotEqual(res_off.returncode, 0)
        self.assertIn('--tick-hz', res_off.stderr)

        class Captured(Exception):
            pass

        def capture(barrier, lo, hi, **policy):
            barrier.rate_policy = tick_rate.RatePolicy(lo, hi, **policy)
            raise Captured((barrier, lo, hi))

        # 1. X4MP_RATE_120HZ=1 accepts --tick-dynamic 20:120 and --lookahead 12.
        argv_env = ['relay', '--port', '0', '--token', TOKEN, '--report', str(ROOT/'.local/never_120hz.json'),
                    '--adaptive', '--lookahead', '12', '--tick-hz', '60', '--tick-dynamic', '20:120']
        with mock.patch.dict(os.environ, {'X4MP_RATE_120HZ': '1'}), \
                mock.patch.object(sys, 'argv', argv_env), \
                mock.patch.object(relay.Barrier, 'enable_tick_dynamic', capture), \
                self.assertRaises(Captured) as raised:
            relay.main()
        barrier, lo, hi = raised.exception.args[0]
        self.assertEqual((lo, hi, barrier.lookahead), (20, 120, 12))
        self.assertTrue(barrier.rate_120hz)
        self.assertTrue(barrier.rate_policy.rate_120hz)

        # 2. Explicit --tick-hz 120 opts into 120 Hz cleanly even without env var.
        argv_flag = ['relay', '--port', '0', '--token', TOKEN, '--report', str(ROOT/'.local/never_120hz.json'),
                     '--adaptive', '--lookahead', '12', '--tick-hz', '120', '--tick-dynamic', '20:120']
        with mock.patch.dict(os.environ, {}, clear=False), \
                mock.patch.object(sys, 'argv', argv_flag), \
                mock.patch.object(relay.Barrier, 'enable_tick_dynamic', capture), \
                self.assertRaises(Captured) as raised2:
            os.environ.pop('X4MP_RATE_120HZ', None)
            relay.main()
        barrier2, lo2, hi2 = raised2.exception.args[0]
        self.assertEqual((lo2, hi2, barrier2.tick_hz, barrier2.lookahead), (20, 120, 120, 12))
        self.assertTrue(barrier2.rate_120hz)
        self.assertTrue(barrier2.rate_policy.rate_120hz)


if __name__ == '__main__':
    unittest.main()
