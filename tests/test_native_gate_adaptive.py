"""Protocol 5 adaptive window: relay rules, schedule exactness, simulated clients over latency/jitter/spikes, CLI (no game).

python tests/test_native_gate_adaptive.py --table prints the speed-versus-round-trip tables of
reports/LOCKSTEP-ADAPTIVE-DELAY-20261101.txt (same seeds as the tests).
"""
import contextlib
import heapq
import importlib.util
import io
import json
import math
from pathlib import Path
import random
import re
import select
import types
import socket
import struct
import subprocess
import sys
import tempfile
import time
import unittest
from unittest import mock

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT/'tools/dev'))
import native_gate_relay as relay  # noqa: E402
import native_gate_adaptive as adaptive  # noqa: E402
spec = importlib.util.spec_from_file_location('native_gate_lookahead_tests', ROOT/'tests/test_native_gate_lookahead.py')
lookahead_tests = importlib.util.module_from_spec(spec)
spec.loader.exec_module(lookahead_tests)
TOKEN = 'a'*32
FRAME = 1/30
ALIVE_EVERY_S = 2.0   # session.ALIVE_EVERY_S: how often a launcher says NGALIVE (a test holds the two equal)


def state(slot, tick, blob='', clients=2, epoch=0, version=5, digest='b'*64, hz=30, token=TOKEN, delta=0):
    game = 20+tick/hz+delta
    fields = ['NGSTATE', str(version), token, str(slot), str(tick), struct.pack('>d', game).hex(), struct.pack('>d', game).hex(), digest]
    if version == 3: fields += [str(clients), blob]
    if version == 4: fields += [str(clients), '2', blob]
    if version == 5: fields += [str(clients), str(epoch), blob]
    return '|'.join(fields).encode()


def items(blob):
    """The simulated inputs of a blob: ('01', slot, made), ('02', slot, apply), ('03', slot, capture, apply)."""
    i = 0
    while i < len(blob):
        size = 16 if blob[i:i+2] == '03' else 10
        part = blob[i:i+size]
        yield (part[:2], int(part[2:4], 16))+tuple(int(part[j:j+6], 16) for j in range(4, size, 6))
        i += size


def address(slot):
    return ('127.0.0.1', 10000+slot)


def kinds(out, kind):
    return [(a[1]-10000, p.decode()) for a, p in out if p.startswith(kind.encode())]


def pong_all(b, out, now):
    """Answer every ping in out at time now (the client is waiting, so at once)."""
    for slot, packet in kinds(out, 'NGPING'):
        nonce = packet.split('|')[4]
        b.receive(f'NGPONG|5|{TOKEN}|{slot}|{nonce}|0'.encode(), address(slot), now)


def measured_barrier(clients=2, rtt=0.0, polls=10, hello=False, early_hello=(), **kw):
    """A barrier whose tick 0 reports are in and whose plan is made after polls pings per slot of round trip rtt (s);
    hello: every client also said NGFWDON (forwarding)."""
    kw.setdefault('hold_tick', 10**6)
    kw.setdefault('tick_hz', 30)
    b = adaptive.AdaptiveBarrier(TOKEN, clients=clients, **kw)
    now = 0.0
    for s in range(1, clients+1):
        b.receive(state(s, 0, clients=clients), address(s), now)
        if hello:
            b.receive(f'NGFWDON|5|{TOKEN}|{s}|1'.encode(), address(s), now)
        if s in early_hello:
            b.receive(f'NGEARLY|5|{TOKEN}|{s}|1'.encode(), address(s), now)
    out = []
    for _ in range(polls):
        pings = b.poll(now)
        out += [x for x in pings if not x[1].startswith(b'NGPING')]
        now += rtt
        pong_all(b, pings, now)
        now += .021
    out += b.poll(now)
    return b, out, now


class EarlyTests(unittest.TestCase):
    """--adaptive-early: the pilot delay k+1 when every client applies its inputs in the step they arrive in
    (native_gate_pilot_early, src/native/engine/players/input/pilot_early.h). The window k is the same with or without it."""

    def plan(self, **kw):
        return measured_barrier(rtt=.1, kmax=8, **kw)[0].schedule.entries[0]

    def test_one_step_less_only_when_the_relay_and_every_client_have_it(self):
        self.assertEqual(self.plan(), (0, 5, 6))
        self.assertEqual(self.plan(early=True), (0, 5, 6))                                 # no client said so
        self.assertEqual(self.plan(early=True, early_hello=(1,)), (0, 5, 6))               # one of them not
        self.assertEqual(self.plan(early_hello=(1, 2)), (0, 5, 6))                         # the relay not
        self.assertEqual(self.plan(early=True, early_hello=(1, 2)), (0, 5, 5))
        self.assertEqual(self.plan(early=True, early_hello=(1, 2), hello=True, forward=True), (0, 5, 5))
        b = measured_barrier(rtt=.1, kmax=8, early=True, early_hello=(1, 2))[0]
        self.assertTrue(any(n.startswith('NATIVE_GATE PLAN') and n.endswith(' early=1') for n in b.take_notices()))

    def test_a_hello_counts_from_the_slots_own_address_before_the_plan(self):
        b = measured_barrier(rtt=.1, kmax=8, early=True, early_hello=(1,))[0]
        b.receive(f'NGEARLY|5|{TOKEN}|2|1'.encode(), address(2), 99.0)                     # after the plan
        self.assertEqual((b.early_on, b.schedule.entries[0][2]), ({1}, 6))
        c = adaptive.AdaptiveBarrier(TOKEN, clients=2, early=True)
        c.receive(state(1, 0), address(1), 0.0)
        for text in (f'NGEARLY|5|{TOKEN}|1|1', f'NGEARLY|5|{TOKEN}|1|0', f'NGEARLY|4|{TOKEN}|1|1', f'NGEARLY|5|{TOKEN}|3|1'):
            c.receive(text.encode(), address(2), 0.0)
        self.assertEqual(c.early_on, set())
        c.receive(f'NGEARLY|5|{TOKEN}|1|1'.encode(), address(1), 0.0)
        self.assertEqual(c.early_on, {1})

    def test_the_slack_and_the_maximum_stay(self):
        b = adaptive.AdaptiveBarrier(TOKEN, clients=2, kmax=8, tick_hz=30, slack=1, pilot_max=10)
        b.schedule.early = True
        self.assertEqual([b.plan_pilot(7, 200.0), b.plan_pilot(7, 215.0), b.plan_pilot(8, None), b.plan_pilot(1, 10.0)], [8, 9, 10, 2])

    def test_the_schedule_never_lets_the_lag_pass_the_delay(self):
        s = adaptive.Schedule(early=True)
        self.assertFalse(s.valid(0, 5, 4))
        s.add(0, 5, 5)
        self.assertFalse(s.valid(10, 6, 5))
        self.assertFalse(adaptive.Schedule().valid(0, 5, 5))

    def test_no_record_is_late_or_applied_twice_over_a_jittery_link(self):
        for seed in range(3):
            rng = random.Random(seed)
            one_way = lambda s, now: .04+rng.uniform(0, .03)
            sim = AdaptiveSession(ticks=500, kmax=8, seed=seed, up=one_way, down=one_way, loss=.02, pilot='fixed')
            sim.early = sim.barrier.schedule.early = True
            sim.barrier.early, sim.barrier.early_on = True, {1, 2}
            for client in sim.clients.values():
                client.schedule.early = True
            sim.run()
            start, lag, pilot = sim.barrier.schedule.entries[0]
            self.assertEqual(pilot, lag)
            self.assertEqual((sim.late, sim.barrier.summary()['verdict']), ([], 'pass'))


class SyncStatusTests(unittest.TestCase):
    """--sync-status: NGSYNC|1 once a second to every client (presentation only; docs/NETPLAY.md "Sync view")."""

    def test_the_verdict_the_digests_and_the_round_trips_go_to_every_client(self):
        self.assertEqual(adaptive.AdaptiveBarrier(TOKEN, clients=2).sync_packets(0.0), [])   # nothing compared yet
        b, out, now = measured_barrier(rtt=0.04)
        compared = b.compared
        self.assertIsNotNone(compared)
        now += 5
        packets = b.sync_packets(now)
        self.assertEqual(sorted(a[1]-10000 for a, _ in packets), [1, 2])
        f = packets[0][1].decode().split('|')
        self.assertEqual(f[:4], ['NGSYNC', '1', TOKEN, str(packets[0][0][1]-10000)])
        self.assertEqual((f[4], f[5], f[6], f[7]), (str(compared), '0', '-', '0'))  # in sync
        self.assertEqual(f[8], '1:bbbbbbbb,2:bbbbbbbb')                       # the same short digest on both
        self.assertRegex(f[9], r'^1:\d+,2:\d+$')                            # round trips per slot
        self.assertTrue(f[10].isdigit() and f[11].isdigit())                  # the window k and the pilot delay
        self.assertEqual(b.sync_packets(now+0.5), [])                         # once a second
        self.assertEqual(len(b.sync_packets(now+1.0)), 2)

    def test_waiting_names_only_the_missing_reports_for_the_current_tick(self):
        b, _, now = measured_barrier(clients=3, rtt=0.04)
        tick = b.released + 1
        b.states[tick] = {2: {}}
        b.arrivals[tick] = now
        b.released_at[b.released] = now + 0.5
        self.assertEqual(b.sync_waiting(now + 1), '')
        before = b.sync_text(2)
        packets = b.sync_packets(now + 2)
        self.assertTrue(packets)
        for _, packet in packets:
            self.assertTrue(packet.endswith(f'|b,{tick},1,3'.encode()), packet)
        self.assertEqual(b.sync_text(2), before)
        b.states[tick][1] = {}
        self.assertEqual(b.sync_waiting(now + 3), f'b,{tick},3')
        b.dropped[3] = tick
        self.assertEqual(b.sync_waiting(now + 4), '')
        b.states[tick] = {}
        self.assertEqual(b.sync_waiting(now + 5), '')

    def test_waiting_skips_loads_stand_ins_and_intentional_holds(self):
        b = relay.DropBarrier(TOKEN, clients=3, lookahead=1, stand_in=(3,))
        b.states[0] = {1: {}}
        b.arrivals[0] = 1
        self.assertEqual(b.sync_waiting(10), '')
        b.released, b.released_at[0], b.arrivals[1] = 0, 10, 10
        b.states[1] = {1: {}}
        self.assertEqual(b.sync_waiting(12), 'b,1,2')
        b.states[1][2] = {}
        self.assertEqual(b.sync_waiting(13), '')
        b.resync = {'word': '1'}
        self.assertTrue(b.sync_text(1, 'b,1,2').endswith(relay.SYNC_RESYNC + b':1'))
        self.assertNotIn(b'|b,1,2', b.sync_text(1, 'b,1,2'))

    def test_the_share_of_waiting_per_player_rides_along(self):
        b, _, now = measured_barrier(rtt=0.04)
        b.held_shares = lambda at: {2: 413, 1: 0}
        f = b.sync_packets(now+5)[0][1].decode().split('|')
        self.assertEqual((len(f), f[12], f[13]), (17, '1:0,2:413', ''))      # held, the rate ('' without one), ...
        self.assertEqual(f[14], '-')                                          # ... no split, ...
        self.assertRegex(f[15], r'^1:\d+,2:\d+$')                             # ... the network round trips, the step times
        b.held_shares = lambda at: {}
        self.assertEqual(b.sync_packets(now+9)[0][1].decode().split('|')[12], '')
        text = '|'.join(f[4:])
        self.assertLess(len(text), 400)                                       # core/net/sync_view.h SYNC_VIEW_TEXT_MAX
        self.assertRegex(text, r'^[|,:0-9a-f-]*$')                            # and its characters

    def test_the_network_round_trip_leaves_out_the_pcs_own_step(self):
        """11 Dec, the owner: a slow PC's 'ping' was 'ridiculously high': the pong waits for the client's frame (54 ms a
        step there) and the shown p90 of the middle held half of it and every hitch. The network field takes the lower end
        (the measured round trip less the pong's own wait) over the last 30 s; the step field is the PC's own work per
        step (its NGLOAD)."""
        b, _, now = measured_barrier(rtt=0.04)
        for slot in (1, 2):
            b.rtt.samples[slot].clear()
        for i in range(20):   # player 2: 90 ms measured of which 50 ms waited for its frame; a 900 ms hitch once
            b.rtt.add(1, now+i, 42.0, 2.0)
            b.rtt.add(2, now+i, 900.0 if i == 7 else 90.0, 0.0 if i == 7 else 50.0)
        self.assertEqual({s: round(ms) for s, ms in b.sync_network().items()}, {1: 40, 2: 40})
        self.assertEqual(b.sync_extra()[0][2], 65.0)                         # the old field: the middle's p90, as before
        b.rate = types.SimpleNamespace(epoch=0)
        b.rate_note = lambda: '25:2:a'
        b.rate_policy = types.SimpleNamespace(loads={1: {'step_us': 9800.0}, 2: {'step_us': 54300.0}, 9: {'step_us': 1.0}})
        self.assertEqual(b.sync_split_players()[1:], ['1:40,2:40', '1:10,2:54'])
        self.assertEqual(b.status(now)['step_ms'], {1: 9.8, 2: 54.3})
        self.assertEqual(b.status(now)['net_ms'], {1: 40.0, 2: 40.0})

    def test_eight_players_stay_within_the_gates_400_characters(self):
        b = adaptive.AdaptiveBarrier(TOKEN, clients=8)
        b.compared, b.compared_digests = 123456, {s: 'abcdef01' for s in range(1, 9)}
        b.mismatches, b.split_start = [100000, 123450], 123450
        for s in range(1, 9):
            b.rtt.add(s, 1.0, 999.0, 0.0)
        b.sync_held = {s: 1000 for s in range(1, 9)}
        b.rate = True
        b.rate_note = lambda: '25:3:a'
        b.rate_policy = types.SimpleNamespace(loads={s: {'step_us': 999000.0} for s in range(1, 9)})
        text = b.sync_text(1).decode().split('|', 4)[4]
        self.assertLess(len(text), 400)
        self.assertRegex(text, r'^[|,:0-9a-f-]*$')
        self.assertEqual(text.split('|')[10], '123450:123450')                 # the newest split: its first and last step
        b.resync = {'word': '2:' + 'ab' * 16 + ':bb80:' + ','.join(['0a000001'] * 3)}
        text = b.sync_text(1).decode().split('|', 4)[4]
        self.assertLess(len(text), 400)                                       # the restart's word: the new fields left out
        self.assertNotIn('123450:123450', text)

    def test_a_split_says_since_when_and_how_often(self):
        b = relay.Barrier(TOKEN, ticks=20, hold_tick=99, observe=True, tick_hz=30)
        b.keep_going = True
        for tick in range(3):
            b.receive(state(1, tick, version=3), address(1), 0.0)
            b.receive(state(2, tick, version=3, digest=('c' if tick >= 1 else 'b')*64), address(2), 0.0)
        f = b.sync_text(1).decode().split('|')
        self.assertEqual((f[4], f[5], f[6], f[7]), ('2', '2', '1', '1'))      # compared 2, 2 mismatches since 1, diverged
        self.assertEqual(f[8], '1:bbbbbbbb,2:cccccccc')
        self.assertEqual((f[9], f[10], f[11]), ('', '-', '-'))                # protocol 3: no round trips or window
        self.assertEqual(f[14], '1:2')                                        # the split: from step 1, last differing 2

    def test_adaptive_restarts_the_split_clock_for_both_players_after_a_blip(self):
        for enabled, start in (('0', 3), ('1', 85)):
            with self.subTest(enabled=enabled), mock.patch.dict('os.environ', {'X4LS_SYNC_NEWEST_SPLIT': enabled}):
                b, _, now = measured_barrier(rtt=0.15, ticks=160, observe=True)
                for tick in range(1, 91):
                    for slot in (1, 2):
                        different = slot == 2 and (tick == 3 or tick >= 85)
                        packet = state(slot, tick, epoch=len(b.schedule), digest=('c' if different else 'b') * 64)
                        b.receive(packet, address(slot), now + tick * FRAME)
                    if tick in (4, 84, 85, 90):
                        for slot in (1, 2):
                            fields = b.sync_text(slot).decode().split('|')
                            self.assertEqual(fields[4], str(tick))
                            self.assertEqual(fields[6], '3')
                            self.assertEqual(fields[14], '3:3' if tick < 85 else f'{start}:{tick}')
                self.assertIsNone(b.failed)

    def test_the_split_field_names_the_newest_split(self):
        """A one-step split that matched again, then another one: the field names the newest (its first and last step),
        the page judges each split on its own (native_gate_syncview.lua M.judge)."""
        b = relay.Barrier(TOKEN, ticks=30, hold_tick=99, observe=True, tick_hz=30)
        b.keep_going = True
        for tick in range(12):
            b.receive(state(1, tick, version=3), address(1), 0.0)
            b.receive(state(2, tick, version=3, digest=('c' if tick in (3, 8, 9) else 'b')*64), address(2), 0.0)
        self.assertEqual(b.notices[-4:], ['NATIVE_GATE DESYNC tick=3 slots=2 first=3 mismatches=1',
                                          'NATIVE_GATE RESYNC tick=4 mismatches=1',
                                          'NATIVE_GATE DESYNC tick=8 slots=2 first=3 mismatches=2',
                                          'NATIVE_GATE RESYNC tick=10 mismatches=3'])
        self.assertEqual(b.sync_text(1).decode().split('|')[14], '8:9')


class ScheduleTests(unittest.TestCase):
    def test_apply_ticks_rise_by_one_except_gaps_and_quiet_ticks_carry_nothing(self):
        s = adaptive.Schedule([(0, 2, 5), (20, 4, 5), (40, 1, 5), (60, 3, 5)])
        self.assertEqual([s.lag(c) for c in (0, 19, 20, 36, 37, 39, 40, 60)], [2, 2, 4, 4, 4, 4, 1, 3])
        self.assertEqual([c for c in range(80) if s.quiet(c)], [37, 38, 39])        # lag 4 -> 1: three quiet ticks before 40
        applied = [s.apply(c) for c in range(80) if not s.quiet(c)]
        self.assertEqual(applied, sorted(set(applied)))                               # strictly increasing: nothing twice
        gaps = sorted(set(range(2, applied[-1]+1))-set(applied))
        self.assertEqual(gaps, [22, 23, 61, 62])                                      # lag 2 -> 4 at 20, 1 -> 3 at 60
        self.assertEqual([s.first_affected(i) for i in range(4)], [0, 20, 37, 60])
        self.assertEqual(s.next_source(36), 40)
        self.assertEqual(s.text(2), '40:1:5')

    def test_entries_are_refused_unless_they_follow_the_rules(self):
        s = adaptive.Schedule()
        for bad in ((1, 2, 4), (0, 0, 2), (0, 10, 30), (0, 2, 2), (0, 2, 31), (0, 2.0, 4)):
            self.assertFalse(s.valid(*bad), bad)
        s.add(0, 2, 4)
        for bad in ((10, 2, 4),      # no change
                    (10, 4, 5),      # the pilot delay is the plan's
                    (10, 4, 4),      # lag above pilot-1
                    (0, 3, 4),       # must start after the previous entry
                    (1, 1, 4)):      # its quiet tick (0) is not after the previous start
            self.assertFalse(s.valid(*bad), bad)
        self.assertTrue(s.valid(2, 1, 4))
        with self.assertRaises(ValueError):
            s.add(10, 9, 4, kmax=8)
        self.assertFalse(adaptive.Schedule([(0, 2, 4)]).valid(5, 4, 4, kmax=2))       # above the window maximum
        full = adaptive.Schedule([(0, 2, 30)]+[(10*i, 2+i % 2, 30) for i in range(1, adaptive.ENTRIES_MAX)])
        self.assertFalse(full.valid(10*adaptive.ENTRIES_MAX, 3, 30))


class AdaptiveBarrierTests(unittest.TestCase):
    def test_tick0_is_held_until_measured_then_the_plan_rides_the_first_permits(self):
        b = adaptive.AdaptiveBarrier(TOKEN, clients=2, hold_tick=99, kmax=4, tick_hz=30, samples=4)
        self.assertEqual(b.receive(state(1, 1), address(1), 0), [])                  # nothing permitted before tick 0
        self.assertEqual(b.receive(state(1, 0), address(1), 0), [])
        pings = b.poll(0)
        self.assertEqual(kinds(pings, 'NGPING'), [(1, f'NGPING|5|{TOKEN}|1|1')])      # only known peers are pinged
        pong_all(b, pings, .1)                                                        # 100 ms round trip
        self.assertEqual(b.receive(state(2, 0), address(2), 0.001), [])               # complete, not measured: held
        now = .021
        for _ in range(3):
            pings = b.poll(now)
            pong_all(b, pings, now+.1)
            now += .021
        pings = b.poll(now)
        self.assertEqual(kinds(pings, 'NGGO'), [])                                    # slot 2 has 3 samples so far
        pong_all(b, pings, now+.1)
        out = b.poll(now+.1)
        got = dict(((s, int(p.split('|')[4])), p) for s, p in kinds(out, 'NGGO'))
        # 100 ms + 10 ms margin at 30 Hz: k = ceil(110/33.3) = 4, lag 5, pilot delay 6; permits 1..4 are gaps.
        self.assertEqual(sorted(got), sorted((s, t) for t in range(1, 6) for s in (1, 2)))
        self.assertEqual(got[(1, 1)], f'NGGO|5|{TOKEN}|1|1|-|1|0:5:6|00||')
        self.assertEqual(got[(2, 5)], f'NGGO|5|{TOKEN}|2|5|0|1|0:5:6|00||')
        self.assertEqual(b.schedule.entries, [(0, 5, 6)])
        self.assertTrue(any(n.startswith('NATIVE_GATE PLAN epoch=1 k=4 lag=5 pilot_delay=6 rtt_p90_ms=100.') for n in b.take_notices()))
        summary = b.summary()['adaptive']
        self.assertEqual((summary['rtt_ms'][1]['n'], round(summary['rtt_ms'][2]['p90'])), (5, 100))
        self.assertEqual(summary['schedule'], [{'start': 0, 'lag': 5, 'k': 4, 'pilot': 6}])

    def test_round_trip_and_target_choose_the_window_within_its_bounds(self):
        for rtt, kw, k in ((0, {}, 1), (.02, {}, 1), (.05, {}, 2), (.1, {}, 4), (.3, {}, 4), (.1, {'margin_ms': 0}, 3),
                           (.1, {'target_hz': 24}, 3), (0, {'kmin': 2}, 2), (.3, {'kmax': 8}, 8), (.1, {'headroom': 2}, 4)):
            kw.setdefault('kmax', 4)
            b, out, _ = measured_barrier(rtt=rtt, **kw)
            self.assertEqual(b.schedule.entries[0][1]-1, k, (rtt, kw))
            self.assertEqual(b.schedule.entries[0][2], k+2+kw.get('headroom', 0))
            self.assertEqual(max(int(p.split('|')[4]) for _, p in kinds(out, 'NGGO')), k+1)

    def test_steady_releases_follow_the_lag_and_carry_the_sources(self):
        b, out, now = measured_barrier(rtt=.05, kmax=3)                                 # k = 2, lag 3
        self.assertEqual(b.schedule.entries, [(0, 3, 4)])
        for tick in range(1, 4):
            for s in (1, 2):
                out = b.receive(state(s, tick, blob=f'{s:02x}{tick:02x}', epoch=1), address(s), now)
        self.assertEqual(kinds(out, 'NGGO'), [(1, f'NGGO|5|{TOKEN}|1|6|3|1|0:3:4|00|0103|0203'),
                                              (2, f'NGGO|5|{TOKEN}|2|6|3|1|0:3:4|00|0103|0203')])
        # A resent report of an already released tick gets that tick's permits again, byte-identical.
        again = b.receive(state(1, 2, blob='0102', epoch=1), address(1), now)
        self.assertEqual(again, [(address(1), f'NGGO|5|{TOKEN}|1|5|2|1|0:3:4|00|0102|0202'.encode())])
        self.assertTrue(relay.permit_carries_inputs(again[0][1]))
        self.assertFalse(relay.permit_carries_inputs(f'NGGO|5|{TOKEN}|1|1|-|1|0:3:4|00||'.encode()))
        # Each slot's first report of a tick is timed (a resent one keeps the first time): which client a release waited for.
        b.receive(state(2, 4, blob='0204', epoch=1), address(2), now+.25)
        b.receive(state(2, 4, blob='0204', epoch=1), address(2), now+.5)
        arrived = b.summary()['arrived']
        self.assertEqual(arrived[2], {1: round(now, 6), 2: round(now, 6)})
        self.assertEqual(arrived[4], {2: round(now+.25, 6)})

    def test_agreement_is_enforced_fail_closed(self):
        cases = {'epoch ahead of the schedule': (state(1, 1, epoch=2), 'adaptive_epoch_slot_1_tick_1'),
                 'old transport': (state(2, 0, version=4), 'lookahead_mismatch_slot_2'),
                 'protocol 3': (state(1, 1, version=3), 'lookahead_mismatch_slot_1')}
        for name, (packet, reason) in cases.items():
            b, _, now = measured_barrier()
            b.receive(packet, address(int(packet.split(b'|')[3])), now)
            self.assertEqual(b.failed, reason, name)
        # A report of a tick an announced entry changes, sealed without knowing that entry.
        b, _, now = measured_barrier(changes=True, kmax=6, headroom=2, rtt=.1)       # k 4, lag 5, pilot 8: permits to 5
        b.schedule.add(4, 6, 8)
        b.receive(state(1, 3, epoch=1), address(1), now)
        self.assertIsNone(b.failed)
        b.receive(state(1, 4, epoch=1), address(1), now)
        self.assertEqual(b.failed, 'adaptive_unannounced_slot_1_tick_4')
        # Input sealed at a quiet tick.
        b, _, now = measured_barrier(changes=True, decrease=True, kmax=4, rtt=.1)   # lag 5
        b.schedule.add(6, 2, 6)                                                       # quiet 3, 4, 5
        b.receive(state(2, 2, epoch=2, blob='01'), address(2), now)
        self.assertIsNone(b.failed)
        out = b.receive(state(2, 3, epoch=2, blob='01'), address(2), now)
        self.assertEqual(b.failed, 'adaptive_quiet_input_slot_2_tick_3')
        self.assertEqual(out, [(address(2), f'NGSTOP|5|{TOKEN}|2|3'.encode())])
        # Malformed or unauthenticated reports and pongs never fail the session.
        for packet in (state(1, 1, token='0'*32), state(1, 1, epoch='01'), state(1, 1, clients=3), state(9, 1), state(1, 1)+b'|',
                       b'NGSTATE|5|'+b'0'*1020, f'NGPONG|5|{TOKEN}|1|999|0'.encode(), f'NGPONG|5|{TOKEN}|1|01|0'.encode(),
                       f'NGPONG|4|{TOKEN}|1|1|0'.encode(), f'NGPONG|5|{TOKEN}|1|1'.encode(), f'NGPONG|5|{TOKEN}|1|1|01'.encode(),
                       f'NGPONG|5|{TOKEN}|1|1|1000000001'.encode(), state(1, 1, blob='0A'), state(1, 1, epoch=99)):
            b, _, now = measured_barrier()
            self.assertEqual(b.receive(packet, address(1), now), [], packet[:60])
            self.assertIsNone(b.failed, packet[:60])
        b, _, now = measured_barrier()
        self.assertEqual(b.receive(state(1, 1, epoch=1, version=4), ('127.0.0.1', 20001), now), [])   # spoofed address
        self.assertIsNone(b.failed)

    def test_unmeasured_clients_stop_the_session_after_the_measure_time(self):
        b = adaptive.AdaptiveBarrier(TOKEN, clients=2, hold_tick=99, kmax=3, tick_hz=30, measure_seconds=1)
        b.receive(state(1, 0), address(1), 0);b.receive(state(2, 0), address(2), 0)
        for now in (0, .5):
            pong_all(b, [x for x in b.poll(now) if x[0] == address(1)], now+.01)          # slot 2 never answers
        self.assertIsNone(b.failed)
        out = b.poll(1.01)
        self.assertEqual(b.failed, 'adaptive_unmeasured_slot_2')
        self.assertEqual(sorted(kinds(out, 'NGSTOP')), [(1, f'NGSTOP|5|{TOKEN}|1|0'), (2, f'NGSTOP|5|{TOKEN}|2|0')])
        self.assertEqual(b.poll(1.2), [])                                                 # stopped once

    def test_constructor_refuses_invalid_settings(self):
        for kw in ({'kmax': 0}, {'kmax': 9}, {'kmin': 0}, {'kmin': 5, 'kmax': 4}, {'headroom': -1}, {'kmax': 8, 'headroom': 21},
                   {'samples': 1}, {'decrease': True}, {'margin_ms': -1}, {'measure_seconds': 0}, {'target_hz': 61},
                   {'stall_report_ms': 1000, 'stall_drop_ms': 500}, {'session_ping_ms': 0}, {'margin_ms': float('nan')}):
            with self.assertRaises(ValueError, msg=kw):
                adaptive.AdaptiveBarrier(TOKEN, **kw)


class JournalReplayTests(unittest.TestCase):
    """--replay-journal: the recorded plan, the journal's proposals in every permit, the digests against the journal."""
    def journal(self):
        return {0: {1: {'blob': '', 'digest': 'a'*64}, 2: {'blob': '', 'digest': 'a'*64}},
                1: {1: {'blob': '4d01', 'digest': 'b'*64}, 2: {'blob': '4d02', 'digest': 'c'*64}}}

    def test_plan_permits_and_digests(self):
        b = adaptive.JournalReplayBarrier(TOKEN, self.journal(), (2, 5), ticks=20, clients=2, kmax=8, tick_hz=30, observe=True)
        out = b.receive(state(1, 0, digest='a'*64), ('127.0.0.1', 1), 0.0)
        out += b.receive(state(2, 0, digest='a'*64), ('127.0.0.1', 2), 0.0)
        out += b.advance(1.0)
        self.assertIsNone(b.failed)
        self.assertEqual(b.schedule.entries, [(0, 3, 5)])
        self.assertIn('NATIVE_GATE PLAN epoch=1 k=2 lag=3 pilot_delay=5 replay=journal', b.notices)
        # tick 1: the clients' own proposals differ from the journal's; the permit carries the journal's
        out = b.receive(state(1, 1, blob='ffff', epoch=1, digest='b'*64), ('127.0.0.1', 1), 1.1)
        out += b.receive(state(2, 1, epoch=1, digest='b'*64), ('127.0.0.1', 2), 1.1)
        permits = sorted({packet.decode() for _, packet in out})
        self.assertEqual([p.split('|', 3)[3] for p in permits], ['1|4|1|1|0:3:5|00|4d01|4d02', '2|4|1|1|0:3:5|00|4d01|4d02'])
        self.assertEqual(b.replay_first, {2: 1})
        self.assertTrue(any(n.startswith('NATIVE_GATE REPLAY_DIFFERS tick=1 slot=2') for n in b.notices))
        self.assertEqual(b.summary()['replay']['first_differs'], {'2': 1})

    def test_replay_live_ids_preserves_recorded_actions_and_digest_comparisons(self):
        from native_gate_inputs import encode
        old, new = ('0101000000000001' + cell*14 for cell in ('11', '22'))
        journal = self.journal()
        journal[1][1]['blob'] = encode({'orders': '5001', 'ids': old})
        journal[1][2]['blob'] = encode({'ids': old})
        b = adaptive.JournalReplayBarrier(TOKEN, journal, (2, 5), live_ids=True, ticks=20, clients=2,
                                         kmax=8, tick_hz=30, observe=True)
        for s in (1, 2):
            b.receive(state(s, 0, digest='a'*64), ('127.0.0.1', s), 0.0)
        b.advance(1.0)
        current = encode({'orders': '50ff', 'ids': new})
        b.receive(state(1, 1, blob=current, epoch=1, digest='b'*64), ('127.0.0.1', 1), 1.1)
        out = b.receive(state(2, 1, epoch=1, digest='b'*64), ('127.0.0.1', 2), 1.1)
        expected = [encode({'orders': '5001', 'ids': new}), '']
        permits = [p.decode().split('|')[-2:] for _, p in out if p.startswith(b'NGGO|')]
        self.assertEqual(permits, [expected, expected])
        self.assertEqual(b.packet('NGGO', 2, 4).decode().split('|')[-2:], expected)
        self.assertEqual(b.replay_first, {2: 1})
        self.assertTrue(b.summary()['replay']['live_ids'])
        self.assertEqual(journal[1][1]['blob'], encode({'orders': '5001', 'ids': old}))
        with self.assertRaisesRegex(ValueError, 'every played slot'):
            adaptive.JournalReplayBarrier(TOKEN, journal, (2, 5), absent=(2,), live_ids=True,
                                          ticks=20, clients=2, kmax=8, tick_hz=30)

    def test_live_recycle_cells_never_displace_recorded_input(self):
        from native_gate_inputs import encode, Refused
        cells = encode({'ids': '0101000000000001' + '00'*14})
        self.assertEqual(adaptive.replay_with_live_ids('', cells), cells)
        self.assertEqual(adaptive.replay_with_live_ids(cells, ''), '')
        self.assertEqual(adaptive.replay_with_live_ids(cells, cells), cells)
        full = encode({'orders': '50' + 'aa'*239})
        self.assertEqual(adaptive.replay_with_live_ids(full, cells), full)
        with self.assertRaises(Refused):
            adaptive.replay_with_live_ids('4d02', cells)

    def test_a_recorded_games_rates_and_delays_are_announced_again(self):
        """--replay-log: a game at the automatic step rate, whose input delay followed it: each change in its recorded permit."""
        log = chr(10).join(('NATIVE_GATE PLAN epoch=1 k=2 lag=3 pilot_delay=3 rtt_p90_ms=50.0 early=1 follow=1',
                            'NATIVE_GATE RATE epoch=1 from=27 hz=25->27 why=up slot=2 busy_ms=24.17 released=3 permitted=6',
                            'NATIVE_GATE DELAY epoch=2 from=28 steps=3->4 hz=27 ms=148 path_ms=50.0 released=4 permitted=7'))
        changes, follow = adaptive.recorded_changes(log)
        self.assertEqual((changes, follow), ([(6, 'RATE', 27, 27), (7, 'DELAY', 28, 4)], True))
        journal = {t: {s: {'blob': '4d%02x' % (t % 256), 'digest': 'a'*64} for s in (1, 2)} for t in range(60)}
        b = adaptive.JournalReplayBarrier(TOKEN, journal, (2, 3), recorded=changes, follow=follow, ticks=59, clients=2, kmax=8, tick_hz=25,
                                          observe=True)
        b.measure_from = 0.0
        sent = {}
        for tick in range(9):
            for s in (1, 2):
                for _, data in b.receive(state(s, tick, epoch=0 if not tick else len(b.schedule), digest='a'*64, hz=25), ('127.0.0.1', s), float(tick)):
                    f = data.decode().split('|')
                    if f[0] == 'NGGO':
                        sent[int(f[4])] = f
            b.rate_poll(float(tick))
            if b.failed:
                break
        self.assertEqual(b.schedule.entries, [(0, 3, 3), (28, 4, 4)])
        self.assertEqual(b.rate.entries, [(1, 27, 27)])
        self.assertEqual([sent[t][8] for t in (6, 7, 8)], ['00', '00~1.27.27', '00~1.27.27'])
        self.assertEqual([sent[t][6:8] for t in (7, 8)], [['1', '0:3:3'], ['2', '28:4:4']])

    def test_a_replay_never_forwards(self):
        """The launcher's default relay options carry --adaptive-forward; a replay's permits are the journal's, so no copies."""
        b = adaptive.JournalReplayBarrier(TOKEN, self.journal(), (2, 5), ticks=20, clients=2, kmax=8, tick_hz=30, forward=True)
        self.assertFalse(b.forward)
        self.assertEqual(b.forward_window(), 0)

    def test_an_absent_slot_is_served_and_not_awaited(self):
        b = adaptive.JournalReplayBarrier(TOKEN, self.journal(), (2, 5), absent=(1,), ticks=20, clients=2, kmax=8, tick_hz=30,
                                          observe=True)
        out = b.receive(state(2, 0, digest='a'*64), ('127.0.0.1', 2), 0.0)
        out += b.advance(1.0)
        self.assertIsNone(b.failed)
        out = b.receive(state(2, 1, epoch=1, digest='c'*64), ('127.0.0.1', 2), 1.1)
        permits = sorted({packet.decode() for _, packet in out})
        self.assertEqual([p.split('|', 3)[3] for p in permits], ['2|4|1|1|0:3:5|00|4d01|4d02'])   # slot 1's recorded blob too
        self.assertEqual(b.replay_first, {})                                                    # slot 2 equal to its journal row
        with self.assertRaises(ValueError):
            adaptive.JournalReplayBarrier(TOKEN, self.journal(), (2, 5), absent=(1, 2), ticks=20, clients=2, kmax=8, tick_hz=30)

    def test_plan_bounds(self):
        # k+1: a recorded session of native_gate_pilot_early (EarlyTests); the clients of any other refuse the plan (stop 190)
        self.assertTrue(adaptive.JournalReplayBarrier(TOKEN, self.journal(), (2, 3), ticks=20, clients=2, kmax=8, tick_hz=30).schedule.early)
        self.assertFalse(adaptive.JournalReplayBarrier(TOKEN, self.journal(), (2, 4), ticks=20, clients=2, kmax=8, tick_hz=30).schedule.early)
        with self.assertRaises(ValueError):
            adaptive.JournalReplayBarrier(TOKEN, self.journal(), (2, 2), ticks=20, clients=2, kmax=8, tick_hz=30)
        with self.assertRaises(ValueError):
            adaptive.JournalReplayBarrier(TOKEN, self.journal(), (9, 12), ticks=20, clients=2, kmax=8, tick_hz=30)


class JournalReplayStandInTests(unittest.TestCase):
    """A continued 3-slot game played by two, its slot 3 stood in by the live relay (RELAY STAND_IN slots=3): the journal has
    no rows of slot 3, and the replay must stand in for it again exactly as live (the drop mask from tick 0)."""
    def journal(self, ticks=8):
        return {t: {s: {'blob': '' if not t else '4d0%d' % s, 'digest': '%064x' % t} for s in (1, 2)} for t in range(ticks)}

    def start(self, **kw):
        b = adaptive.JournalReplayBarrier(TOKEN, self.journal(kw.pop('journal_ticks', 8)), (2, 3), clients=3, kmax=8, tick_hz=30,
                                          observe=True, **kw)
        out = b.receive(state(1, 0, clients=3, digest='0'*64), address(1), 0.0)
        out += b.receive(state(2, 0, clients=3, digest='0'*64), address(2), 0.0)
        out += b.advance(1.0)
        self.assertIsNone(b.failed)
        return b, out

    def run_ticks(self, b, last, slots=(1, 2)):
        sent = []
        for tick in range(1, last+1):
            for s in slots:
                sent += b.receive(state(s, tick, clients=3, epoch=1, digest='%064x' % tick), address(s), 1.0+tick/30)
        return sent

    @staticmethod
    def sourced(sent):
        return [f for f in (p.decode().split('|') for _, p in sent if p.startswith(b'NGGO')) if f[5] not in ('-', '0')]

    def test_a_stood_in_slot_is_dropped_from_tick_0_as_the_live_relay_did(self):
        b, _ = self.start(stand_in=(3,), ticks=7)
        self.assertEqual(b.dropped, {3: 0})
        self.assertIn('NATIVE_GATE PLAN epoch=1 k=2 lag=3 pilot_delay=3 replay=journal', b.notices)
        # a stray client of slot 3 is answered NGDROP, never awaited
        self.assertEqual(b.receive(state(3, 0, clients=3), address(3), 1.0), [(address(3), f'NGDROP|5|{TOKEN}|3|0'.encode())])
        sent = self.run_ticks(b, 6)
        self.assertIsNone(b.failed)
        sourced = self.sourced(sent)
        self.assertTrue(sourced)
        self.assertEqual({f[8] for f in sourced}, {'04'})                   # every permit names slot 3 dropped, as live
        self.assertEqual({tuple(f[9:]) for f in sourced}, {('4d01', '4d02', '')})
        self.assertFalse(any(a == address(3) for a, p in sent if p.startswith(b'NGGO')))
        self.assertEqual((b.replay_first, b.replay_checked), ({}, 6))       # slots 1 and 2 equal to the journal
        self.assertEqual(b.summary()['replay']['stand_in'], [3])

    def test_the_old_absent_slot_was_a_played_slot_without_records(self):
        """--replay-absent 3 (live-29's G4 run 2): no mask, so every gate took slot 3 for a played slot whose records never
        came (155 stock_missing_slot at its first pilot tick): a stood-in slot is --stand-in, never --replay-absent."""
        b, _ = self.start(absent=(3,), ticks=7)
        self.assertEqual({f[8] for f in self.sourced(self.run_ticks(b, 6))}, {'00'})
        with self.assertRaises(ValueError):                                 # one slot must stay played
            adaptive.JournalReplayBarrier(TOKEN, self.journal(), (2, 3), absent=(1,), stand_in=(2,), clients=2, kmax=8, tick_hz=30)

    def test_a_recorded_drop_is_made_again_at_its_tick(self):
        """The live host left at its tick (DROP slot=1 tick=T): from T slot 1 is in the mask, not awaited, and hears NGDROP."""
        b, _ = self.start(stand_in=(3,), drops=[(1, 5)], ticks=11, journal_ticks=12)
        sent = self.run_ticks(b, 10)
        self.assertIsNone(b.failed)
        self.assertEqual(b.dropped, {3: 0, 1: 5})
        self.assertIn((address(1), f'NGDROP|5|{TOKEN}|1|5'.encode()), sent)
        self.assertTrue(any(n.startswith('NATIVE_GATE DROP slot=1 tick=5 ') for n in b.notices))
        masks = {int(f[5]): f[8] for f in self.sourced(sent)}
        self.assertEqual({m for source, m in masks.items() if source < 5}, {'04'})
        self.assertEqual({m for source, m in masks.items() if source >= 5}, {'05'})
        self.assertEqual(b.replay_checked, 10)                              # slot 2 alone completes the ticks after it
        self.assertEqual(b.summary()['replay']['dropped'], {'1': 5})
        b0 = adaptive.JournalReplayBarrier(TOKEN, self.journal(), (2, 3), drops=[(2, 0)], clients=3, kmax=8, tick_hz=30)
        self.assertEqual(b0.dropped, {2: 0})                                # dropped at the common load: from tick 0

    def test_the_relay_log_names_the_stand_ins_and_drops(self):
        log = chr(10).join(('NATIVE_GATE RELAY STAND_IN slots=3 from=0 played=1,2 protocol=5', 'NATIVE_GATE RELAY READY',
                            'NATIVE_GATE PLAN epoch=1 k=4 lag=5 pilot_delay=5 rtt_p90_ms=212.7 early=1 follow=1',
                            'NATIVE_GATE DESYNC tick=3600 slots=2 first=3600 mismatches=1',
                            'NATIVE_GATE DROP slot=1 tick=6096 waited_ms=0 remaining=2 at=2026-12-12T05:02:56.823Z'))
        self.assertEqual(adaptive.recorded_slots(log), ([3], [(1, 6096)]))
        self.assertEqual(adaptive.recorded_slots('NATIVE_GATE RELAY READY'), ([], []))

    def test_the_relay_takes_the_recorded_stand_ins_and_refuses_others(self):
        with tempfile.TemporaryDirectory() as d:
            journal, log = Path(d)/'journal.jsonl', Path(d)/'relay.log'
            journal.write_text(''.join(json.dumps({'tick': t, 'rows': {str(s): r for s, r in rows.items()}})+chr(10)
                                       for t, rows in self.journal().items()), encoding='ascii')
            log.write_text('NATIVE_GATE RELAY STAND_IN slots=3 from=0 played=1,2 protocol=5'+chr(10)
                           +'NATIVE_GATE PLAN epoch=1 k=2 lag=3 pilot_delay=3 rtt_p90_ms=50 early=1 follow=1'+chr(10))
            base = ['--token', TOKEN, '--report', str(Path(d)/'r.json'), '--clients', '3', '--ticks', '7', '--tick-hz', '30',
                    '--lookahead', '8', '--adaptive', '--replay-journal', str(journal), '--replay-plan', '2:3', '--replay-log', str(log)]
            for extra in ([], ['--stand-in', '2'], ['--replay-absent', '3']):   # not the recorded stand-ins
                with mock.patch('sys.argv', ['relay', '--port', '12345', *base, *extra]), contextlib.redirect_stderr(io.StringIO()) as err:
                    with self.assertRaises(SystemExit, msg=extra):
                        relay.main()
                self.assertIn('the recorded game stood in for slot(s) 3', err.getvalue())
            with socket.socket(socket.AF_INET, socket.SOCK_DGRAM) as reservation:
                reservation.bind(('127.0.0.1', 0))
                port = reservation.getsockname()[1]
            process = subprocess.Popen([sys.executable, str(ROOT/'tools/dev/native_gate_relay.py'), '--port', str(port), *base,
                                        '--stand-in', '3', '--replay-absent', '3'], stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True)
            try:
                lines = []
                deadline = time.perf_counter()+10
                while time.perf_counter() < deadline and not any('RELAY READY' in line for line in lines):
                    line = process.stdout.readline()
                    if not line:
                        break
                    lines.append(line.strip())
                stderr = process.stderr.read() if process.poll() is not None else ''
                self.assertIn('NATIVE_GATE RELAY REPLAY absent_is_stand_in=3', lines, (lines, stderr))
                self.assertIn('NATIVE_GATE RELAY REPLAY journal=journal.jsonl ticks=8 plan=2:3 stand_in=3', lines)
                self.assertIn('NATIVE_GATE RELAY STAND_IN slots=3 from=0 played=1,2 protocol=5', lines)
            finally:
                process.kill()
                process.communicate()


class Client:
    """One native client of core/net/adaptive.h: window, schedule, quiet ticks, pongs, inputs."""

    def __init__(self, sim, slot, kmax):
        self.sim, self.slot, self.kmax = sim, slot, kmax
        self.completed, self.cursor, self.mask = 0, 0, 0
        self.schedule = adaptive.Schedule(early=sim.follow)
        self.schedule.follow = sim.follow
        self.held, self.sent, self.sealed = {}, {}, {}
        self.waiting, self.stopped, self.running = None, None, False
        self.inbox = []                                       # pings read at the next drain
        self.empty = 0.0                                      # when the socket was last found empty
        self.pending = []                                     # generic inputs not yet proposed
        self.starts, self.applied, self.sources = {}, {}, {}
        self.staged_orders, self.staged_pilot = {}, {}
        # Forwarding (core/net/adaptive.h): the relay's copies of the other clients' proposals by proposal tick, the ticks run
        # on them (their source and inputs, checked against their permits), and F, the newest tick whose permit and every
        # earlier one this client holds or checked.
        self.fwd, self.ran, self.confirmed, self.final = {}, {}, set(), 0
        self.fwd_runs = self.fwd_checked = 0
        self.window = relay.LOOKAHEAD_MAX                     # k+m, wider once the relay said so (NGFWDW)

    def fail(self, reason):
        self.stopped = self.stopped or reason

    # inputs: kind 1 generic (slot, made), kind 2 order (slot, apply tick), kind 3 pilot record (slot, capture, apply)
    def proposal(self, c):
        if self.schedule.entries and self.schedule.quiet(c):
            return ''
        items = [f'01{self.slot:02x}{made:06x}' for made in self.pending[:20]]
        self.pending = self.pending[20:]
        if not self.schedule.entries:
            return ''.join(items)                                              # tick 0: sealed before the plan
        lag = self.schedule.lag(c)
        if self.sim.orders(self.slot, c):
            items.append(f'02{self.slot:02x}{c+lag:06x}')                      # orders: delay = lag at the proposal
        if self.sim.pilot:
            pilot = lag if self.sim.follow else lag+1 if self.sim.pilot == 'schedule' else self.schedule.entries[0][2]
            items.append(f'03{self.slot:02x}{c:06x}{c+pilot:06x}')
        return ''.join(items)

    def report(self, now):
        c = self.completed
        if self.stopped or c in self.sim.crash.get(self.slot, ()):
            self.stopped = self.stopped or 'crashed'
            return
        if self.sim.makes(self.slot, c):
            self.pending.append(c)
        blob = self.proposal(c)
        if blob and self.schedule.entries and self.schedule.quiet(c):
            return self.fail('quiet')
        self.sealed[c] = blob
        packet = state(self.slot, c, blob=blob, clients=self.sim.n, epoch=len(self.schedule), digest=self.sim.digest(self.slot, c))
        self.sent[c] = [packet, now]
        for old in [t for t in self.sent if t < c-max(self.kmax, self.window)]:
            del self.sent[old]
        self.sim.to_relay(self.slot, packet, now)
        if c == 0 and self.sim.follow:
            for kind in ('NGEARLY', 'NGDELAY'):
                self.sim.push(now+.05+self.sim.up(self.slot, now), 'relay', self.slot, f'{kind}|5|{TOKEN}|{self.slot}|1'.encode())   # never lost: said again with tick 0
        if c == 0 and self.sim.forward:
            self.sim.to_relay(self.slot, f'NGFWDON|5|{TOKEN}|{self.slot}|1'.encode(), now)
            if self.slot not in self.sim.old:
                self.sim.to_relay(self.slot, f'NGFWDON|5|{TOKEN}|{self.slot}|{adaptive.FORWARD_MAX}'.encode(), now)
        self.drain(now)
        self.try_run(now)

    def drain(self, now):
        for nonce in self.inbox:
            held = round(1e6*(now-self.empty))
            self.sim.to_relay(self.slot, f'NGPONG|5|{TOKEN}|{self.slot}|{nonce}|{held}'.encode(), now)
        self.inbox = []
        self.empty = now

    def deliver(self, packet, now):
        f = packet.decode().split('|')
        if self.stopped:
            return
        if f[0] == 'NGPING':
            # Read at once while waiting (blocked in a receive: held 0); else at the next drain after the frame,
            # naming the time since the socket was last found empty (the start of the frame).
            if self.running: self.inbox.append(f[4])
            else: self.sim.to_relay(self.slot, f'NGPONG|5|{TOKEN}|{self.slot}|{f[4]}|0'.encode(), now)
            return
        if f[0] in ('NGSTOP', 'NGDROP'):
            return self.fail(f[0])
        if f[0] == 'NGFWDW':
            if self.slot not in self.sim.old:
                self.window = max(self.window, min(int(f[4]), adaptive.FORWARD_MAX))
            return
        if f[0] == 'NGFWD':
            if self.sim.forward:
                sender, source, blob = int(f[4]), int(f[5]), f[6]
                have = self.fwd.setdefault(source, {})
                if sender in have and have[sender] != blob:
                    return self.fail('forward_twice')
                have[sender] = blob
                if self.waiting is not None:
                    self.try_run(now)
            return
        tick = int(f[4])
        if tick <= self.completed:
            if self.sim.forward and tick in self.ran:      # a tick run on forwarded copies: its permit must name the same
                source = None if f[5] == '-' else int(f[5])
                if (source, tuple(f[9:])) != self.ran.pop(tick):
                    return self.fail('forward_differs')
                self.fwd_checked += 1
                self.confirm(tick)
            return
        if tick > self.completed+1+self.kmax:
            return self.fail('ahead')
        source = None if f[5] == '-' else int(f[5])
        epoch, entry, mask, blobs = int(f[6]), tuple(map(int, f[7].split(':'))), int(f[8], 16), f[9:]
        if len(blobs) != self.sim.n:
            return self.fail('malformed')
        if source is None:
            if any(blobs): return self.fail('gap_inputs')
        elif not (source <= self.completed and tick-source <= self.kmax+1 and blobs[self.slot-1] == self.sealed[source]):
            return self.fail('own_proposal')
        if epoch == len(self.schedule)+1:
            if not self.schedule.valid(*entry, self.kmax):
                return self.fail('entry')
            self.schedule.add(*entry, self.kmax)
            if len(self.schedule) > 1 and self.schedule.first_affected(len(self.schedule)-1) <= self.completed:
                return self.fail('late_entry')
        elif not 1 <= epoch <= len(self.schedule) or tuple(self.schedule.entries[epoch-1]) != entry:
            return self.fail('entry_conflict')
        permit = (source, epoch, mask, blobs)
        if tick in self.held and self.held[tick] != permit:
            return self.fail('conflict')
        self.held[tick] = permit
        if self.waiting is not None:
            self.try_run(now)

    def confirm(self, tick):
        self.confirmed.add(tick)
        while self.final+1 in self.confirmed:
            self.final += 1
            self.confirmed.discard(self.final)

    def forward_ready(self, want):
        """The inputs of want from forwarded copies (own proposal from its own report), or None: a fixed plan, want the apply
        tick of the next source, at most m = W-k past F, every other active slot's copy held."""
        if not self.sim.forward or not self.schedule.entries or (len(self.schedule) != 1 and not self.sim.follow):
            return None
        lag = max(lag for _, lag, _ in self.schedule.entries[-2:])
        if want > self.final+self.window-(lag-1):
            return None
        if len(self.schedule) > 1 and self.schedule.apply(self.cursor) > want:
            return ['']*self.sim.n                              # a gap of the schedule
        if self.schedule.apply(self.cursor) != want or self.cursor not in self.sealed:
            return None
        have, blobs = self.fwd.get(self.cursor, {}), []
        for s in range(1, self.sim.n+1):
            if s == self.slot:
                blobs.append(self.sealed[self.cursor])
            elif self.mask >> (s-1) & 1:
                blobs.append('')
            elif s in have:
                blobs.append(have[s])
            else:
                return None
        return blobs

    def try_run(self, now):
        if self.stopped or self.running:
            return
        want = self.completed+1
        if want not in self.held and (forwarded := self.forward_ready(want)) is not None:
            source = self.cursor if self.schedule.apply(self.cursor) == want else None
            self.held[want] = (source, 1, self.mask, forwarded)
            self.ran[want] = (source, tuple(forwarded))
            self.fwd_runs += 1
            self.fwd.pop(source, None)
        elif want in self.held:
            self.confirm(want)
        if want not in self.held:
            if self.waiting is None:
                self.waiting = now
                self.sim.push(now, 'poll', self.slot)
            return
        source, epoch, mask, blobs = self.held.pop(want)
        expected = self.cursor if self.schedule.apply(self.cursor) == want else None
        if source != expected:
            return self.fail('source')
        if expected is not None:
            self.cursor = self.schedule.next_source(self.cursor)
        if mask & self.mask != self.mask:
            return self.fail('mask')
        self.mask = mask
        if mask >> (self.slot-1) & 1:
            return self.fail('dropped')
        self.waiting = None
        self.starts[want], self.applied[want], self.sources[want] = now, tuple(blobs), source
        for blob in blobs:
            for item in items(blob):
                if item[0] == '02':
                    if item[2] < want: self.sim.late.append(('order', self.slot, want, item))
                    self.staged_orders.setdefault(item[2], []).append(item)
                elif item[0] == '03':
                    if self.sim.follow and item[3] != want: self.sim.late.append(('pilot_step', self.slot, want, item))
                    if item[3] < want+(0 if self.sim.early else 1): self.sim.late.append(('pilot', self.slot, want, item))
                    staged = self.staged_pilot.setdefault(item[1], {})
                    if item[3] in staged: self.sim.late.append(('pilot_twice', self.slot, item))
                    staged[item[3]] = item[2]
        self.running = True
        self.empty = now
        self.sim.push(now+self.sim.frame(self.slot, want), 'done', self.slot, want)

    def poll(self, now):
        if self.waiting is None or self.stopped:
            return
        if now-self.waiting > self.sim.timeout:
            return self.fail('timeout')
        for entry in self.sent.values():
            if now-entry[1] >= .1-1e-9:
                entry[1] = now
                self.sim.to_relay(self.slot, entry[0], now)
        self.sim.push(now+.025, 'poll', self.slot)

    def done(self, tick, now):
        self.running = False
        self.completed = tick
        self.report(now)


class AdaptiveSession:
    """Discrete-event model: N clients (Client), the real AdaptiveBarrier, per-datagram delays and losses.

    up/down(slot, now) give one-way delays (jitter and spikes come from the functions); the relay's poll
    runs every 5 ms. Inputs: generic items (queued, proposed at the next non-quiet tick), orders naming
    their apply tick (proposal + lag) and, with pilot, one record per tick ('schedule': delay lag+1;
    'fixed': the plan's pilot delay, as the native pilot modules do today).
    """

    def __init__(self, clients=2, ticks=400, kmax=4, frame=lambda s, t: FRAME, up=None, down=None, loss=0.0, seed=1,
                 pilot=None, makes=None, orders=None, crash=None, digest=None, timeout=60.0, old=(), alive=(), cut=None, **barrier):
        self.n, self.ticks, self.frame, self.loss, self.pilot = clients, ticks, frame, loss, pilot
        # alive: the slots whose launcher says NGALIVE every ALIVE_EVERY_S while its client has not stopped (session.Alive:
        # its own thread, so the beats go on while a frame of its X4 hangs; a crash or any stop ends them)
        self.alive = set(alive)
        self.cut = cut or {}   # slot -> (from, to): its line is dead between these seconds, both ways
        self.follow = bool(barrier.get('delay'))   # the delay follows the rate and the round trips
        self.early = self.follow              # inputs applied in the step they arrive in (native_gate_pilot_early)
        self.up = up or (lambda s, now: .0005)
        self.down = down or (lambda s, now: .0005)
        self.rng = random.Random(seed)
        self.old = set(old)                                    # slots of a release that knows the 8-step window only
        self.makes = makes or (lambda s, c: (c*7+s) % 5 == 0)
        self.orders = orders or (lambda s, c: (c+s) % 11 == 0)
        self.crash, self.digest, self.timeout = crash or {}, digest or (lambda s, t: 'b'*64), timeout
        barrier.setdefault('hold_tick', 10**9)
        barrier.setdefault('tick_hz', 30)
        self.forward = barrier.get('forward', False)
        self.barrier = adaptive.AdaptiveBarrier(TOKEN, ticks=ticks, clients=clients, kmax=kmax, **barrier)
        self.clients = {s: Client(self, s, kmax) for s in range(1, clients+1)}
        self.events, self.sequence, self.late = [], 0, []
        self.notices = []

    def push(self, at, kind, *data):
        self.sequence += 1
        heapq.heappush(self.events, (at, self.sequence, kind, data))

    def dead(self, slot, now):
        first, last = self.cut.get(slot, (0, 0))
        return first <= now < last

    def to_relay(self, slot, packet, now):
        if not (self.loss and self.rng.random() < self.loss) and not self.dead(slot, now):
            self.push(now+self.up(slot, now), 'relay', slot, packet)

    def send(self, out, now):
        for address_, packet in out:
            slot = address_[1]-10000
            if not (self.loss and self.rng.random() < self.loss) and not self.dead(slot, now):
                self.push(now+self.down(slot, now), 'client', slot, packet)

    def run(self, horizon=600.0):
        for client in self.clients.values():
            client.report(0.0)
        self.push(0.0, 'relay_poll')
        for slot in sorted(self.alive):
            self.push(.1, 'alive', slot)
        while self.events:
            now, _, kind, data = heapq.heappop(self.events)
            if now > horizon:
                break
            if kind == 'alive':
                if not self.clients[data[0]].stopped:
                    self.to_relay(data[0], f'NGALIVE|5|{TOKEN}|{data[0]}|1'.encode(), now)
                    self.push(now+ALIVE_EVERY_S, 'alive', data[0])
            elif kind == 'relay':
                slot, packet = data
                self.send(self.barrier.receive(packet, address(slot), now), now)
            elif kind == 'relay_poll':
                self.send(self.barrier.poll(now), now)
                self.notices += self.barrier.take_notices()
                if not (self.barrier.done or self.barrier.failed) or not all(c.stopped for c in self.clients.values()):
                    self.push(now+.005, 'relay_poll')
            elif kind == 'client':
                self.clients[data[0]].deliver(data[1], now)
            elif kind == 'poll':
                self.clients[data[0]].poll(now)
            elif kind == 'done':
                self.clients[data[0]].done(data[1], now)
            if all(c.stopped for c in self.clients.values()):
                break
        return self

    def rate(self, slot=1, first=None, last=None):
        starts = self.clients[slot].starts
        first, last = first or min(starts)+60, last or max(starts)
        return (last-first)/(starts[last]-starts[first])


class AdaptiveSimulationTests(unittest.TestCase):
    def assert_exact(self, sim, slots=None):
        """Every client applied the same permits; every generic input exactly once, in order, after it was made;
        no order or pilot record late; pilot apply ticks once each."""
        slots = slots or list(sim.clients)
        reference = sim.clients[slots[0]]
        for s in slots:
            c = sim.clients[s]
            common = set(c.applied) & set(reference.applied)
            self.assertTrue(all(c.applied[t] == reference.applied[t] for t in common))
            self.assertTrue(all(c.sources[t] == reference.sources[t] for t in common))
        self.assertEqual(sim.late, [])
        seen = {}
        for tick in sorted(reference.applied):
            for blob in reference.applied[tick]:
                for item in items(blob):
                    if item[0] == '01':
                        key = item[1:]
                        self.assertNotIn(key, seen, 'an input applied twice')
                        self.assertLess(key[1], tick)
                        seen[key] = tick
        for s in slots:
            made = [c for c in range(max(reference.applied)) if sim.makes(s, c) and c+20 < max(reference.applied)-sim.barrier.kmax-8]
            for c in made:
                if s in sim.barrier.dropped and c >= sim.barrier.dropped[s]:
                    continue
                self.assertIn((s, c), seen, f'input of slot {s} made at {c} never applied')
            ordered = [seen[(s, c)] for c in sorted(c for (t, c) in seen if t == s)]
            self.assertEqual(ordered, sorted(ordered))
        # Sources: strictly increasing, never a proposal tick twice, quiet ticks never carried.
        sources = [reference.sources[t] for t in sorted(reference.sources) if reference.sources[t] is not None]
        self.assertEqual(sources, sorted(set(sources)))
        self.assertFalse(any(sim.barrier.schedule.quiet(c) for c in sources))
        missing = set(range(sources[0], sources[-1]+1))-set(sources)
        self.assertTrue(all(sim.barrier.schedule.quiet(c) for c in missing), sorted(missing)[:10])

    def test_plan_at_tick0_reaches_the_frame_rate_for_every_round_trip(self):
        for rtt_ms, k in ((0, 1), (40, 2), (100, 4), (150, 5), (200, 7)):
            half = rtt_ms/2000
            sim = AdaptiveSession(ticks=300, kmax=8, up=lambda s, now, h=half: h, down=lambda s, now, h=half: h).run()
            self.assertEqual(sim.barrier.summary()['verdict'], 'pass', rtt_ms)
            self.assertEqual(sim.barrier.schedule.entries[0][1]-1, k, rtt_ms)
            self.assertGreater(sim.rate(), 29.5, (rtt_ms, sim.rate()))
            self.assert_exact(sim)
            self.assertEqual({c.stopped for c in sim.clients.values()}, {'NGSTOP'})

    def paced(self, pings, hz, **kw):
        """Steps a second of a forwarding session at hz with these round trips (ms). The model runs at 30 Hz, so every time
        is scaled by hz/30 (the pings, the plan's margin) and the rate back."""
        x = hz/30
        way = lambda s, now: x*pings[s-1]/2000
        sim = AdaptiveSession(clients=len(pings), ticks=700, kmax=8, up=way, down=way, forward=True, margin_ms=10*x, **kw).run()
        self.assertEqual(sim.barrier.summary()['verdict'], 'pass')
        self.assert_exact(sim)
        self.assertEqual({c.stopped for c in sim.clients.values()}, {'NGSTOP'})
        return x*sim.rate(1), sim

    def test_a_far_player_no_longer_slows_the_steps_of_a_near_one(self):
        """A client waits once it is a whole window past the newest step every player's report confirmed. With 8 steps a far
        player's round trip to the relay held everybody; with 16 both run at the session's rate, the input lag the same."""
        for pings, hz, slow in (((20, 60, 120, 250), 35, 30), ((20, 250), 35, 30), ((20, 150), 60, 54), ((20, 200), 60, 43)):
            with self.subTest(pings=pings, hz=hz):
                eight, narrow = self.paced(pings, hz, forward_max=8)
                sixteen, wide = self.paced(pings, hz)
                self.assertLess(eight, slow)
                self.assertGreater(sixteen, hz-0.5)
                self.assertEqual(narrow.barrier.schedule.entries, wide.barrier.schedule.entries)
                self.assertEqual((narrow.barrier.fwd_total, wide.barrier.fwd_total), (8, adaptive.FORWARD_MAX))
                self.assertIn(f' window={adaptive.FORWARD_MAX} ', ' '.join(wide.notices))

    def test_players_who_are_all_far_are_held_by_the_input_window_instead(self):
        """What the wider window does not change: pings that are equal and large meet the input window's own maximum (k = 8)."""
        for pings, hz in (((250, 250), 35), ((200, 200), 60)):
            eight, _ = self.paced(pings, hz, forward_max=8)
            sixteen, sim = self.paced(pings, hz)
            self.assertEqual(sim.barrier.schedule.entries[0][1]-1, 8)
            self.assertAlmostEqual(eight, sixteen, delta=0.5)
            self.assertLess(sixteen, hz-2)

    def test_a_client_of_an_older_release_keeps_the_window_at_eight(self):
        rate, sim = self.paced((20, 250), 35, old=(2,))
        self.assertEqual((sim.barrier.fwd_total, [c.window for c in sim.clients.values()]), (8, [8, 8]))
        self.assertLess(rate, 30)

    def test_the_wide_window_holds_with_lost_datagrams(self):
        way = lambda s, now: .0117 if s == 1 else .146     # 20 and 250 ms at 35 steps a second
        sim = AdaptiveSession(ticks=700, kmax=8, up=way, down=way, loss=.03, seed=7, forward=True).run()
        self.assertEqual(sim.barrier.summary()['verdict'], 'pass')
        self.assert_exact(sim)
        self.assertEqual(sim.barrier.fwd_total, adaptive.FORWARD_MAX)

    def test_the_window_is_granted_before_the_plan_only_and_to_the_reporting_address(self):
        b = adaptive.AdaptiveBarrier(TOKEN, clients=2, kmax=8, tick_hz=30, forward=True)
        b.receive(state(1, 0), address(1), 0.0)
        b.receive(f'NGFWDON|5|{TOKEN}|1|16'.encode(), address(2), 0.0)
        b.receive(f'NGFWDON|5|{TOKEN}|2|16'.encode(), address(2), 0.0)     # no report from slot 2 yet
        b.receive(f'NGFWDON|5|{TOKEN}|1|016'.encode(), address(1), 0.0)
        self.assertEqual(b.fwd_can, {})
        b.receive(f'NGFWDON|5|{TOKEN}|1|16'.encode(), address(1), 0.0)
        self.assertEqual(b.fwd_can, {1: 16})
        for bad in (7, adaptive.FORWARD_MAX + 1, float(adaptive.FORWARD_MAX)):
            with self.assertRaises(ValueError):
                adaptive.AdaptiveBarrier(TOKEN, clients=2, kmax=8, forward=True, forward_max=bad)

    def test_forwarding_halves_the_input_lag_of_a_relay_at_one_player(self):
        # The 3 Dec internet game: the relay on player 1's PC, player 2 about 200 ms round trip away. Without forwarding every
        # proposal makes its sender's round trip before its permit: k=7 (lag 8). With it a proposal only goes from its sender
        # through the relay to the other player (100 ms): k=4, and the clients run on the forwarded copies up to 8-k ticks
        # past their permits, which still come and confirm every one. Same rate, same inputs on both, the lag nearly halved.
        up = lambda s, now: .0002 if s == 1 else .1
        results = {}
        for forward in (False, True):
            sim = AdaptiveSession(ticks=600, kmax=8, up=up, down=up, forward=forward).run()
            self.assertEqual(sim.barrier.summary()['verdict'], 'pass', forward)
            self.assertEqual({c.stopped for c in sim.clients.values()}, {'NGSTOP'}, forward)
            self.assert_exact(sim)
            k = sim.barrier.schedule.entries[0][1]-1
            results[forward] = (k, sim.rate(1), sim.rate(2), [c.fwd_runs for c in sim.clients.values()],
                                [c.fwd_checked for c in sim.clients.values()])
        self.assertEqual(results[False][0], 7)
        self.assertEqual(results[True][0], 4)
        for forward in (False, True):
            self.assertGreater(results[forward][1], 29.5, results)
            self.assertGreater(results[forward][2], 29.5, results)
        self.assertEqual(results[False][3], [0, 0])
        runs, checked = results[True][3], results[True][4]
        self.assertGreater(runs[1], 500, results)     # the far player starts nearly every tick on the forwarded copies
        self.assertTrue(all(c >= r-12 for r, c in zip(runs, checked)), results)   # and their permits confirm them
        # (the player beside the relay mostly has its permit first: its partner's report reaches the relay one way earlier)
        summary = sim.barrier.summary()['adaptive']
        self.assertEqual(summary['forward'], adaptive.FORWARD_MAX - 4)                  # the window of FORWARD_MAX, less k
        self.assertGreater(summary['forwarded'], 1000)

    def test_forwarding_keeps_inputs_exact_under_jitter_and_loss(self):
        rng = random.Random(7)
        up = lambda s, now: (.0002 if s == 1 else .08)+rng.random()*.03
        sim = AdaptiveSession(ticks=500, kmax=8, up=up, down=up, loss=.02, seed=3, forward=True).run()
        self.assertEqual(sim.barrier.summary()['verdict'], 'pass')
        self.assert_exact(sim)
        self.assertEqual([c.stopped for c in sim.clients.values()], ['NGSTOP', 'NGSTOP'])

    def test_the_delay_follows_the_connection_and_every_input_stays_exact(self):
        """--adaptive-delay with forwarding: the round trip 100 ms, 240, then 60; also with jitter and loss, and one near player."""
        for name, pings, jitter, loss in (('equal', (1, 1), 0, 0), ('one near', (.2, 1), 0, 0), ('jitter', (1, 1, .5), .02, 0), ('loss', (1, .6), .01, .02)):
            rng = random.Random(5)

            def way(s, now):
                ms = 100 if now < 20 else 240 if now < 50 else 60
                if now > 1 and rng.random() < loss:
                    return 10**6                              # lost (after the hellos)
                return pings[s-1]*ms/2000+rng.uniform(0, jitter if now > 1 else 0)
            sim = AdaptiveSession(clients=len(pings), ticks=2700, kmax=8, up=way, down=way, forward=True, early=True, delay=True,
                                  pilot='fixed').run()
            self.assertEqual(sim.barrier.summary()['verdict'], 'pass', (name, sim.barrier.failed, [c.stopped for c in sim.clients.values()]))
            self.assertTrue(sim.barrier.schedule.follow)
            self.assert_exact(sim)
            lags = [lag for _, lag, _ in sim.barrier.schedule.entries]
            self.assertGreater(max(lags), lags[0], name)
            self.assertLess(lags[-1], max(lags), name)
            self.assertLess(len(lags), 14, (name, lags))
            self.assertTrue(all(pilot == lag for _, lag, pilot in sim.barrier.schedule.entries))
            self.assertGreater(sum(c.fwd_checked for c in sim.clients.values()), 0, (name, sim.barrier.forward_window(), sim.barrier.fwd_on))
            self.assertGreater(sim.rate(1), 26.5 if not loss else 24, name)

    def test_the_delay_follows_the_step_rate(self):
        b = measured_barrier(rtt=.1, hello=True, early_hello=(1, 2), early=True, delay=True, forward=True, kmax=8)[0] if False else None
        s = adaptive.Schedule(early=True)
        s.follow = True
        s.add(0, 8, 8)
        s.add(200, 6, 6)
        s.add(300, 7, 7)
        self.assertEqual([c for c in range(190, 310) if s.quiet(c)], [198, 199])
        applied = [c+s.lag(c) for c in range(150, 350) if not s.quiet(c)]
        self.assertEqual(applied[:applied.index(205)+2], list(range(158, 207)))   # no step without a record where it got shorter
        self.assertEqual(sorted(set(range(206, 350))-set(applied)), [306])        # one where it got longer
        self.assertFalse(s.valid(400, 6, 7))                                      # the delay is the lag
        self.assertTrue(s.valid(400, 6, 6))

    def test_slack_only_near_the_planned_limit(self):
        # The 3 Dec game: k=7 covers 223 ms. Round trips up to 200 ms at the samples' upper end leave the slack out (pilot
        # 9 = 300 ms); 215 ms is within half a step of the limit: the slack stays for a raise (pilot 10). Forwarding: none.
        b = adaptive.AdaptiveBarrier(TOKEN, clients=2, kmax=8, tick_hz=30, slack=1, pilot_max=10)
        self.assertEqual(b.plan_pilot(7, 200.0), 9)
        self.assertEqual(b.plan_pilot(7, 215.0), 10)
        self.assertEqual(b.plan_pilot(7, None), 10)
        self.assertEqual(b.plan_pilot(1, 10.0), 3)                      # a LAN plan never had one
        f = adaptive.AdaptiveBarrier(TOKEN, clients=2, kmax=8, tick_hz=30, slack=1, pilot_max=10, forward=True)
        self.assertEqual(f.plan_pilot(4, 215.0), 6)

    def test_forwarded_counts_only_the_extra_copies_sent_to_a_lossy_peer(self):
        b, _, now = measured_barrier(clients=3, rtt=.05, kmax=8, forward=True, hello=True)
        for t in (1, 2):
            b.receive(state(1, t, blob='0101', clients=3, epoch=1), address(1), now)
        b.loss.on.add(3)
        before = b.forwarded
        copies = b.forward_older(1, 4)
        self.assertEqual(copies, [(address(3), f'NGFWD|5|{TOKEN}|3|1|{t}|0101'.encode()) for t in (2, 1)])
        self.assertEqual(b.forwarded - before, len(copies))
        self.assertEqual(b.loss.packets, len(copies))

    def test_forwarding_stops_at_the_last_apply_tick_but_checks_both_final_reports(self):
        # A final NGSTATE still has to be compared. Its copies could let the clients run past NGSTOP.
        for rtt, mismatch in ((0.0, False), (.05, False), (.10, True)):
            with self.subTest(rtt=rtt, mismatch=mismatch):
                b, _, now = measured_barrier(ticks=24, rtt=rtt, kmax=8, forward=True, hello=True)
                self.assertGreater(b.forward_window(), 0)
                forwarded = set()
                stops = set()
                for t in range(1, b.limit+1):
                    for s in (1, 2):
                        digest = 'c'*64 if mismatch and t == b.limit and s == 2 else 'b'*64
                        out = b.receive(state(s, t, blob='0102', epoch=1, digest=digest), address(s), now)
                        for addr, data in out:
                            if data.startswith(b'NGFWD|'):
                                forwarded.add(int(data.split(b'|')[5]))
                            if data.startswith(b'NGSTOP|'):
                                stops.add(addr)
                self.assertEqual(stops, {address(1), address(2)})
                self.assertEqual(set(b.states[b.limit]), {1, 2})
                self.assertEqual(max(b.meta), b.limit)
                self.assertEqual(bool(b.failed), mismatch)
                self.assertEqual(b.done, not mismatch)
                self.assertEqual({b.schedule.apply(t) for t in forwarded},
                                 set(range(b.schedule.apply(1), b.limit+1)))

    def test_forwarded_clients_finish_together_even_when_stop_reaches_one_later(self):
        for clients, delay in ((2, 0), (2, .025), (2, .1), (3, .06)):
            with self.subTest(clients=clients, delay=delay):
                def travel(slot, now):
                    return delay if slot == 2 else 0

                sim = AdaptiveSession(ticks=80, clients=clients, kmax=8, up=travel, down=travel, forward=True).run()
                self.assertEqual(sim.barrier.summary()['verdict'], 'pass')
                self.assert_exact(sim)
                for c in sim.clients.values():
                    self.assertEqual((c.stopped, c.completed, max(c.applied)), ('NGSTOP', 80, 80))
                if delay >= .06:
                    self.assertGreater(sim.clients[2].fwd_runs, 0)

    def test_forwarding_takes_reports_past_the_permits_and_makes_no_changes(self):
        # A client that did not say NGFWDON before the plan keeps the session on round trips: no window, nothing forwarded.
        b, out, now = measured_barrier(rtt=.05, kmax=8, forward=True)
        self.assertEqual(b.forward_window(), 0)
        b.receive(state(1, 1, blob='0101', epoch=1), address(1), now)
        self.assertFalse([p for _, p in b.receive(state(1, 2, blob='0102', epoch=1), address(1), now) if p.startswith(b'NGFWD')])
        b, out, now = measured_barrier(rtt=.05, kmax=8, forward=True, hello=True)   # k = 2: m = 6
        self.assertEqual(b.forward_window(), 6)
        for s in (1, 2):
            b.receive(state(s, 1, blob=f'{s:02x}01', epoch=1), address(s), now)
        out = b.receive(state(1, 2, blob='0102', epoch=1), address(1), now)
        self.assertIn((address(2), f'NGFWD|5|{TOKEN}|2|1|2|0102'.encode()), out)
        self.assertNotIn(address(1), [a for a, p in out if p.startswith(b'NGFWD')])
        # A report up to m ticks past the newest permit is taken (and forwarded); one beyond is not.
        top = b.permitted()+b.forward_window()
        for t in range(3, top+1):
            b.receive(state(1, t, blob='', epoch=1), address(1), now)
        self.assertIn(1, b.states.get(top, {}))
        self.assertEqual(b.receive(state(1, top+1, blob='', epoch=1), address(1), now), [])
        # With session changes on as well (the launcher's netplay options), the plan stays while the clients forward.
        b, out, now = measured_barrier(rtt=.05, kmax=8, forward=True, hello=True, changes=True)
        b.rtt.add(1, now, 400.0, 0.0)
        b.rtt.add(2, now, 400.0, 0.0)
        b.next_policy = now
        b.policy(now+1)
        self.assertEqual(len(b.schedule), 1)

    def test_fixed_window_falls_behind_where_the_plan_does_not(self):
        # Protocol 4 with today's people window (k=1, delay 3) against the plan, 100 ms round trip.
        fixed = lookahead_tests.SimulatedSession(1, clients=2, ticks=200, frame=lambda s, t: FRAME, up=lambda s: .05, down=lambda s: .05).run()
        self.assertAlmostEqual(1/fixed.period(first=100, last=190), 15.0, delta=.2)       # (100+33.3)/2 ms a step
        planned = AdaptiveSession(ticks=200, up=lambda s, now: .05, down=lambda s, now: .05).run()
        self.assertGreater(planned.rate(), 29.5)

    def test_jitter_is_absorbed_by_the_p90_plan_and_inputs_stay_exact(self):
        rng = random.Random(7)
        one_way = lambda s, now: .04+rng.uniform(0, .03)                                   # round trip 80..140 ms
        sim = AdaptiveSession(ticks=500, kmax=8, up=one_way, down=one_way, pilot='fixed').run()
        k = sim.barrier.schedule.entries[0][1]-1
        self.assertIn(k, (4, 5))
        self.assertEqual(sim.barrier.summary()['verdict'], 'pass')
        self.assertGreater(sim.rate(), 29)
        self.assert_exact(sim)

    def test_session_changes_follow_a_spike_up_and_down_and_lose_nothing(self):
        # 40 ms round trip; from 6 s to 12 s it is 240 ms, then 40 ms again.
        def one_way(s, now):
            return .12 if 6 <= now < 12 else .02
        runs = {}
        for changes in (False, True):
            sim = AdaptiveSession(ticks=900, kmax=8, up=one_way, down=one_way, pilot='schedule', changes=changes, decrease=changes,
                                  headroom=6, interval_seconds=1.0, settle=2).run()
            self.assertEqual(sim.barrier.summary()['verdict'], 'pass', changes)
            self.assert_exact(sim)
            runs[changes] = sim
        lags = [lag for _, lag, _ in runs[True].barrier.schedule.entries]
        self.assertEqual(lags[0], 3)                                                       # k=2 for 40 ms
        self.assertGreater(max(lags), 7)                                                   # raised during the spike
        self.assertEqual(lags[-1], 3)                                                      # lowered again after it
        self.assertTrue(any('quiet=' in n and 'gaps=0' in n for n in runs[True].notices))
        # Time for the 900 ticks: the schedule wins back most of what the spike costs a fixed plan.
        end = {c: max(sim.clients[1].starts.values()) for c, sim in runs.items()}
        self.assertLess(end[True], end[False]-2.0, end)

    def test_changes_keep_inputs_exact_under_jitter_spikes_loss_and_mixed_clients(self):
        for seed in range(4):
            rng = random.Random(seed)
            base = {s: rng.uniform(.002, .06) for s in range(1, 5)}
            frames = {s: rng.uniform(.02, .04) for s in range(1, 5)}

            def one_way(s, now, rng=rng, base=base):
                spike = .1 if int(now) % 7 == 3 else 0
                return base[s]+spike+rng.uniform(0, .02)
            sim = AdaptiveSession(clients=4, ticks=600, kmax=8, seed=seed, up=one_way, down=one_way, loss=.02, pilot='schedule',
                                  frame=lambda s, t: max(FRAME, frames[s]*(1.6 if t % 13 == 0 else 1)),
                                  changes=True, decrease=True, headroom=4, interval_seconds=.7, settle=1).run()
            self.assertEqual(sim.barrier.summary()['verdict'], 'pass', seed)
            self.assertGreaterEqual(len(sim.barrier.schedule), 2, seed)
            self.assert_exact(sim)

    def test_fixed_pilot_delay_bounds_session_raises_and_refuses_lowering(self):
        # Native pilot records keep the plan's delay: raises stay within pilot-1 (headroom), lowering would
        # make quiet ticks without records, so a client with pilot records must not get one.
        def one_way(s, now):
            return .12 if 4 <= now < 9 else .005
        sim = AdaptiveSession(ticks=600, kmax=8, up=one_way, down=one_way, pilot='fixed', changes=True, headroom=2,
                              interval_seconds=1.0).run()
        self.assertEqual(sim.barrier.summary()['verdict'], 'pass')
        entries = sim.barrier.schedule.entries
        self.assertEqual((entries[0][1], entries[0][2]), (2, 5))                           # k=1, pilot 1+2+2
        self.assertEqual(max(lag for _, lag, _ in entries), 4)                             # capped at pilot-1
        self.assert_exact(sim)

    def test_a_stalled_client_is_reported_then_dropped_and_the_others_go_on(self):
        sim = AdaptiveSession(clients=3, ticks=400, kmax=4, crash={2: range(150, 10**6)}, stall_report_ms=500, stall_drop_ms=2000).run()
        b = sim.barrier
        self.assertEqual(b.summary()['verdict'], 'pass')
        self.assertEqual(b.dropped, {2: 150})
        self.assertEqual([(s['slot'], s['tick']) for s in b.stalls], [(2, 150)])
        self.assertEqual(sim.clients[2].stopped, 'crashed')
        self.assertEqual({sim.clients[s].stopped for s in (1, 3)}, {'NGSTOP'})
        self.assertEqual(max(sim.clients[1].starts), 400)
        # From the drop on, slot 2's blob is empty and the mask names it, identically on both clients.
        c1 = sim.clients[1]
        for tick, source in c1.sources.items():
            if source is not None and source >= 150:
                self.assertEqual(c1.applied[tick][1], '')
        self.assertTrue(any(n.startswith('NATIVE_GATE STALL slot=2 tick=150') for n in sim.notices))
        self.assertTrue(any(n.startswith('NATIVE_GATE DROP slot=2 tick=150') for n in sim.notices))
        self.assert_exact(sim, slots=[1, 3])
        # Without a drop bound the stall is reported and everyone waits (the clients time out, nothing is guessed).
        sim = AdaptiveSession(clients=3, ticks=400, kmax=4, crash={2: range(150, 10**6)}, stall_report_ms=500, timeout=5).run(horizon=60)
        self.assertEqual(sim.barrier.dropped, {})
        self.assertEqual({sim.clients[s].stopped for s in (1, 3)}, {'timeout'})
        self.assertEqual(len(sim.barrier.stalls), 1)

    def test_a_client_that_left_is_dropped_without_the_wait(self):
        for bound, dropped in ((15000, {2: 4}), (0, {})):           # (no drop bound: everyone waits, as before)
            b, _, now = measured_barrier(clients=3, kmax=2, stall_report_ms=100, stall_drop_ms=bound)
            for tick in range(1, 4):
                for s in (1, 2, 3):
                    b.receive(state(s, tick, clients=3, epoch=1), address(s), now)
            self.assertEqual(b.receive(f'NGLEAVE|1|{TOKEN}|2|6'.encode(), address(1), now), [])
            self.assertEqual(b.left, {})                            # from the slot's own address only
            self.assertEqual(b.receive(f'NGLEAVE|1|{TOKEN}|2|6'.encode(), address(2), now), [])
            b.poll(now)
            self.assertEqual((b.left, b.dropped), ({2: 6}, {}))
            b.receive(state(1, 4, clients=3, epoch=1), address(1), now)
            b.receive(state(3, 4, clients=3, epoch=1), address(3), now)
            out = b.poll(now+.01)
            self.assertEqual(b.dropped, dropped)
            self.assertEqual(sorted((s, int(p.split('|')[4])) for s, p in kinds(out, 'NGGO')), [(1, 6), (3, 6)] if dropped else [])
            self.assertTrue(any(n.startswith('NATIVE_GATE LEFT slot=2 reason=6 ') for n in b.take_notices()))

    def test_a_launcher_whose_x4_is_gone_drops_its_slot_without_the_wait(self):
        """18 Dec (ch1b): the host's X4 ended by taskkill sent no NGLEAVE and the others heard 'the host left' only after
        the 15 s stall bound. Its launcher saw its X4 exit without a stop row and said NGALIVE with 0: the slot counts as
        left (reason 0) and is dropped as soon as the others wait for it, the host too (HOST_LEFT at once). Only with the
        session's token, for a slot of the session, from that slot's IP; plain silence keeps the stall bound."""
        for gone in (2, 1):
            b, _, now = measured_barrier(clients=3, kmax=2, stall_report_ms=100, stall_drop_ms=15000, remote=True)
            b.host_left_s = 30.0
            for tick in range(1, 4):
                for s in (1, 2, 3):
                    b.receive(state(s, tick, clients=3, epoch=1), address(s), now)
            for bad, sender in ((f'NGALIVE|5|{"b"*32}|{gone}|0', address(gone)),          # another token
                                (f'NGALIVE|5|{TOKEN}|9|0', address(gone)),                 # no such slot
                                (f'NGALIVE|5|{TOKEN}|{gone}|0', ('10.1.2.3', 50001)),      # another PC
                                (f'NGALIVE|5|{TOKEN}|0{gone}|0', address(gone)),
                                (f'NGALIVE|5|{TOKEN}|{gone}|00', address(gone))):
                self.assertEqual(b.receive(bad.encode(), sender, now), [])
            self.assertEqual(b.left, {})
            self.assertEqual(b.receive(f'NGALIVE|5|{TOKEN}|{gone}|0'.encode(), ('127.0.0.1', 50001), now), [])  # never answered
            self.assertEqual(b.left, {gone: 0})
            self.assertEqual([n.split(' released=')[0] for n in b.take_notices() if ' LEFT ' in n],
                             [f'NATIVE_GATE LEFT slot={gone} reason=0 why=process_gone'])
            b.receive(f'NGALIVE|5|{TOKEN}|{gone}|0'.encode(), ('127.0.0.1', 50001), now)      # said three times: one row
            b.receive(f'NGALIVE|5|{TOKEN}|{gone}|1'.encode(), ('127.0.0.1', 50001), now)      # a beat in flight: still gone
            self.assertEqual((b.left, b.take_notices()), ({gone: 0}, []))
            others = [s for s in (1, 2, 3) if s != gone]
            for s in others:
                b.receive(state(s, 4, clients=3, epoch=1), address(s), now)
            out = b.poll(now+.01)                                                            # no 15 s wait
            self.assertEqual(b.dropped, {gone: 4})
            self.assertEqual(sorted(s for s, _ in kinds(out, 'NGGO')), others)
            self.assertEqual(b.host_left is not None, gone == 1)
        # plain silence: the stall bound as before
        b, _, now = measured_barrier(clients=3, kmax=2, stall_report_ms=100, stall_drop_ms=15000, remote=True)
        for s in (1, 3):
            b.receive(state(s, 1, clients=3, epoch=1), address(s), now)
        b.poll(now+14)
        self.assertEqual(b.dropped, {})
        b.poll(now+15.5)
        self.assertEqual(b.dropped, {2: 1})

    def test_the_status_names_the_slots_whose_x4_lives(self):
        """24 Dec (pu1): while every PC stands in the same step nobody is missing, so the relay drops nobody; the lobby
        reads here that the X4s live and does not take the game for an empty one (serve.idle_limit)."""
        b, _, now = measured_barrier(clients=3, kmax=2, stall_report_ms=100, stall_drop_ms=15000, remote=True)
        self.assertEqual(b.status(now)['alive'], [])                                      # no launcher said so
        for s in (1, 2, 3):
            b.receive(state(s, 1, clients=3, epoch=1), address(s), now)
            b.receive(f'NGALIVE|5|{TOKEN}|{s}|1'.encode(), address(s), now)
        self.assertEqual(b.status(now+9)['alive'], [1, 2, 3])
        b.receive(f'NGALIVE|5|{TOKEN}|2|0'.encode(), address(2), now+9)                   # its X4 exited
        self.assertEqual(b.status(now+9)['alive'], [1, 3])
        b.receive(f'NGALIVE|5|{TOKEN}|3|1'.encode(), address(3), now+9)
        self.assertEqual(b.status(now+11)['alive'], [3])                                  # 1 went quiet
        self.assertEqual(b.status(now+20)['alive'], [])

    def test_a_slot_that_left_is_not_named_alive(self):
        """Its gate said NGLEAVE, its launcher goes on saying that X4 lives: no step will come from it, so the lobby must
        not wait the long time for it."""
        b, _, now = measured_barrier(clients=2, kmax=2, stall_report_ms=100, stall_drop_ms=15000, remote=True)
        for s in (1, 2):
            b.receive(state(s, 1, clients=2, epoch=1), address(s), now)
        b.receive(f'NGLEAVE|1|{TOKEN}|1|1'.encode(), address(1), now)
        for s in (1, 2):
            b.receive(f'NGALIVE|5|{TOKEN}|{s}|1'.encode(), address(s), now)
        self.assertEqual(b.status(now)['alive'], [2])

    def test_a_launcher_whose_x4_is_gone_during_the_load_drops_it_at_once(self):
        """During the common load (no reports from the slot yet) the word is taken by the token alone, as its beat."""
        b = adaptive.AdaptiveBarrier(TOKEN, clients=2, stall_report_ms=100, stall_drop_ms=15000, hold_tick=10**6,
                                     tick_hz=30)
        b.receive(state(1, 0, clients=2), address(1), 0.0)
        b.poll(1.0)
        self.assertEqual(b.dropped, {})
        b.receive(f'NGALIVE|5|{TOKEN}|2|0'.encode(), ('127.0.0.1', 50002), 1.0)
        self.assertEqual(b.left, {2: 0})
        b.poll(1.1)
        self.assertEqual(b.dropped, {2: 0})

    def test_a_host_inside_a_long_step_is_held_not_dropped(self):
        # 8 Dec (rj2b): the host's X4 held step 342 for 55 s; at the 15 s stall drop the relay dropped it and the session
        # ended. With NGBUSY from its step watch the relay holds it while the word comes (up to BUSY_HOLD_S).
        b, _, now = measured_barrier(clients=2, kmax=2, stall_report_ms=1000, stall_drop_ms=15000)
        b.host_left_s = 120.0
        for tick in range(1, 4):
            for s in (1, 2):
                b.receive(state(s, tick, clients=2, epoch=1), address(s), now)
        b.receive(state(2, 4, clients=2, epoch=1), address(2), now)
        for t in range(3, 55):
            b.receive(f'NGBUSY|1|{TOKEN}|1|4|{1000*t}'.encode(), address(1), now+t)
            b.poll(now+t)
        self.assertEqual((b.dropped, b.host_left), ({}, None))
        notices = b.take_notices()
        self.assertTrue(any(n.startswith('NATIVE_GATE BUSY slot=1 tick=4 ms=3000 ') for n in notices))
        self.assertTrue(any(n.startswith('NATIVE_GATE HOLD slot=1 tick=4 waited_ms=15') for n in notices))
        b.receive(state(1, 4, clients=2, epoch=1), address(1), now+55.5)   # the step ends: the session goes on
        out = b.poll(now+55.6)
        self.assertEqual((b.dropped, b.failed), ({}, None))
        self.assertTrue(b.released >= 4)
        # Without the word, the same wait drops it at the bound (as 0.26.3).
        b, _, now = measured_barrier(clients=2, kmax=2, stall_report_ms=1000, stall_drop_ms=15000)
        for tick in range(1, 4):
            for s in (1, 2):
                b.receive(state(s, tick, clients=2, epoch=1), address(s), now)
        b.receive(state(2, 4, clients=2, epoch=1), address(2), now)
        b.poll(now+15.1)
        self.assertEqual(b.dropped, {1: 4})

    def test_the_session_ends_with_its_host_after_the_others_time_to_save(self):
        # --end-with-host S (netplay since 0.26.3): slot 1 leaves; slots 2 and 3 play on S seconds (they save and leave),
        # then whoever is still there gets the stop. Off (0): a host's drop is a player's drop, the others play on.
        for seconds in (30.0, 0.0):
            b, _, now = measured_barrier(clients=3, kmax=2, stall_report_ms=100, stall_drop_ms=15000)
            b.host_left_s = seconds
            for tick in range(1, 4):
                for s in (1, 2, 3):
                    b.receive(state(s, tick, clients=3, epoch=1), address(s), now)
            b.receive(f'NGLEAVE|1|{TOKEN}|1|0'.encode(), address(1), now)
            for s in (2, 3):
                b.receive(state(s, 4, clients=3, epoch=1), address(s), now)
            out = b.poll(now+.01)
            self.assertEqual(b.dropped, {1: 4})
            self.assertEqual(sorted(s for s, _ in kinds(out, 'NGGO')), [2, 3])   # the others go on
            notices = b.take_notices()
            self.assertEqual(any(n.startswith('NATIVE_GATE HOST_LEFT tick=4 remaining=2,3 ends_in_s=30 ') for n in notices),
                             bool(seconds))
            self.assertEqual(b.host_left is not None, bool(seconds))
            for tick in range(5, 8):   # they play on (and save) within the time
                for s in (2, 3):
                    b.receive(state(s, tick, clients=3, epoch=1), address(s), now+1)
            out = b.poll(now+seconds-1 if seconds else now+100)
            self.assertEqual(kinds(out, 'NGSTOP'), [])
            self.assertIsNone(b.failed)
            b.receive(f'NGLEAVE|1|{TOKEN}|2|0'.encode(), address(2), now+2)   # player 2 saved and left at once
            b.receive(state(3, 8, clients=3, epoch=1), address(3), now+2)
            b.poll(now+2.1)
            self.assertEqual(sorted(b.dropped), [1, 2])
            out = b.poll(now+seconds+.5 if seconds else now+200)
            if seconds:   # player 3 is still there when the time is over: it is stopped
                self.assertEqual(b.failed, 'host_left_tick_4')
                self.assertEqual([s for s, _ in kinds(out, 'NGSTOP')], [3])
                self.assertTrue(any(n.startswith('NATIVE_GATE HOST_LEFT_END ') for n in b.take_notices()))
                self.assertEqual(b.poll(now+seconds+1), [])   # once
            else:
                self.assertIsNone(b.failed)
                self.assertEqual(kinds(out, 'NGSTOP'), [])
        # Every other player saved and left (NGLEAVE, no step reported after it, so no stall drop names them): the session
        # ends then, not after the whole time (hl9b, 7 Dec: the host's relay waited 120 s for nobody).
        b, _, now = measured_barrier(clients=3, kmax=2, stall_report_ms=100, stall_drop_ms=15000)
        b.host_left_s = 120.0
        for tick in range(1, 4):
            for s in (1, 2, 3):
                b.receive(state(s, tick, clients=3, epoch=1), address(s), now)
        b.receive(f'NGLEAVE|1|{TOKEN}|1|6'.encode(), address(1), now)
        for s in (2, 3):
            b.receive(state(s, 4, clients=3, epoch=1), address(s), now)
        b.poll(now+.01)
        self.assertEqual((b.dropped, b.host_left['tick']), ({1: 4}, 4))
        b.receive(f'NGLEAVE|1|{TOKEN}|2|1'.encode(), address(2), now+5)
        b.poll(now+5.1)
        self.assertIsNone(b.failed)                                    # player 3 is still saving
        b.receive(f'NGLEAVE|1|{TOKEN}|3|1'.encode(), address(3), now+6)
        b.poll(now+6.1)
        self.assertEqual(b.failed, 'host_left_tick_4')
        self.assertTrue(any(n.startswith('NATIVE_GATE HOST_LEFT_END ') and ' after_s=6 why=left ' in n for n in b.take_notices()))
        # The host leaving last (nobody else in the session) is no host-left phase: every slot is gone, the session fails.
        b, _, now = measured_barrier(clients=2, kmax=2, stall_report_ms=100, stall_drop_ms=15000)
        b.host_left_s = 30.0
        b.host_left_note(5, now, [])
        self.assertIsNone(b.host_left)

    def test_the_host_removes_a_player_at_once_and_it_hears_so(self):
        """Item 17 (7 Dec): the host's Remove reaches the relay (--control-file 'kick K'): slot K is dropped from the first
        tick it has not reported, the others go on without a wait, and K hears it (NGSYNC ... SYNC_KICKED, then NGDROP)."""
        b, _, now = measured_barrier(clients=3, kmax=2, stall_report_ms=100, stall_drop_ms=15000)
        for tick in range(1, 4):
            for s in (1, 2, 3):
                b.receive(state(s, tick, clients=3, epoch=1), address(s), now)
        b.receive(state(2, 4, clients=3, epoch=1), address(2), now)   # player 2 is ahead by one report
        self.assertEqual(b.kick(1, now), [])                          # never the host
        out = b.kick(2, now)
        self.assertEqual(b.dropped, {2: 5})                            # its report of 4 still counts
        to_two = [p for a, p in out if a == address(2)]
        self.assertTrue(to_two[0].startswith(f'NGSYNC|1|{TOKEN}|2|'.encode()) and to_two[0].endswith(relay.SYNC_KICKED), to_two)
        self.assertEqual(to_two[1], f'NGDROP|5|{TOKEN}|2|5'.encode())
        notices = b.take_notices()
        self.assertTrue(any(n.startswith('NATIVE_GATE KICK slot=2 tick=5 ') for n in notices))
        self.assertTrue(any(n.startswith('NATIVE_GATE DROP slot=2 tick=5 waited_ms=0 remaining=1,3 ') for n in notices))
        self.assertEqual(b.kick(2, now), [])                           # once
        for s in (1, 3):
            b.receive(state(s, 4, clients=3, epoch=1), address(s), now)
        for s in (1, 3):
            b.receive(state(s, 5, clients=3, epoch=1), address(s), now)
        b.poll(now+.01)
        self.assertEqual((b.released, b.failed), (5, None))           # on without player 2, no wait
        again = b.receive(state(2, 5, clients=3, epoch=1), address(2), now+.1)   # its later reports: told again
        self.assertEqual([p.split(b'|')[0] for _, p in again], [b'NGSYNC', b'NGDROP'])
        # before the plan (the common load) too, since row 79 (9 Dec): from tick 0, as a stand-in
        b2 = adaptive.AdaptiveBarrier(TOKEN, clients=3, hold_tick=10**6, tick_hz=30, stall_drop_ms=15000)
        b2.kick(2, 0.0)
        self.assertEqual(b2.dropped, {2: 0})

    def test_the_restart_after_a_desync_ends_the_session_for_everyone(self):
        """The restart after a desync (0.26.3, --control-file 'resync W'): '1' rides every NGSYNC (the pages say the game
        is saved and restarted), '0' takes it away, '2:<where>' too and the session ends once every client left (no
        host-left phase when the host's client leaves with the others) or RESYNC_END_S after the word."""
        b, _, now = measured_barrier(clients=3, kmax=2, stall_report_ms=100, stall_drop_ms=15000)
        b.host_left_s = 120.0
        for tick in range(1, 4):
            for s in (1, 2, 3):
                b.receive(state(s, tick, clients=3, epoch=1), address(s), now)
        self.assertEqual(b.resync_word('9', now), [])                   # not a word
        out = b.resync_word('1', now)
        self.assertEqual(sorted(a for a, _ in out), sorted(address(s) for s in (1, 2, 3)))
        self.assertTrue(all(p.startswith(b'NGSYNC|') and p.endswith(relay.SYNC_RESYNC+b':1') for _, p in out), out)
        self.assertTrue(any(n.startswith('NATIVE_GATE RESYNC_SAVING ') for n in b.take_notices()))
        self.assertTrue(b.sync_text(2).endswith(relay.SYNC_RESYNC+b':1'))
        # the word comes after the held, rate and busy fields (empty here), never in one of their places
        self.assertEqual(len(b.sync_text(2)[:-len(relay.SYNC_RESYNC+b':1')].split(b'|')), 15)
        b.resync_word('0', now)
        self.assertFalse(b.sync_text(2).endswith(b':1'))
        self.assertTrue(any(n.startswith('NATIVE_GATE RESYNC_CANCEL ') for n in b.take_notices()))
        out = b.resync_word('2:4142434445464748:b7b9:c0000215', now+1)
        self.assertTrue(all(p.endswith(relay.SYNC_RESYNC+b':2:4142434445464748:b7b9:c0000215') for _, p in out))
        self.assertEqual(b.resync_word('0', now+1), [])                 # nothing changes after '2'
        self.assertTrue(b.resync_ending())
        for s in (1, 2):
            b.receive(f'NGLEAVE|1|{TOKEN}|{s}|1'.encode(), address(s), now+2)
        b.poll(now+2.1)
        self.assertIsNone(b.host_left)                                  # the host left with everyone: no host-left phase
        self.assertIsNone(b.failed)                                     # player 3 has not ended yet
        b.receive(f'NGLEAVE|1|{TOKEN}|3|1'.encode(), address(3), now+3)
        b.poll(now+3.1)
        self.assertEqual(b.failed, 'resync_tick_3')
        self.assertTrue(any(n.startswith('NATIVE_GATE RESYNC_END ') and ' why=left ' in n for n in b.take_notices()))
        # a client that never ends: stopped RESYNC_END_S after the word
        b, _, now = measured_barrier(clients=2, kmax=2, stall_report_ms=100, stall_drop_ms=15000)
        for tick in range(1, 3):
            for s in (1, 2):
                b.receive(state(s, tick, clients=2, epoch=1), address(s), now)
        b.resync_word('2:-:-:-', now)
        b.receive(f'NGLEAVE|1|{TOKEN}|1|1'.encode(), address(1), now+1)
        b.poll(now+1.1)
        self.assertIsNone(b.failed)
        for tick in range(3, 6):   # player 2's game never heard the word: it plays on (its reports keep coming)
            b.receive(state(2, tick, clients=2, epoch=1), address(2), now+relay.RESYNC_END_S)
        out = b.poll(now+relay.RESYNC_END_S+1.5)
        self.assertTrue(str(b.failed).startswith('resync_tick_'), b.failed)
        self.assertIn(2, [s for s, _ in kinds(out, 'NGSTOP')])
        self.assertTrue(any(' why=time ' in n for n in b.take_notices() if n.startswith('NATIVE_GATE RESYNC_END ')))

    def test_stand_ins_from_tick_0_under_the_adaptive_window(self):
        """A continued game without some of its saved players (hostslot, 7 Dec; before, the relay refused --stand-in with
        --adaptive and such a game never started): the stand-ins are dropped from proposal tick 0. Nobody waits for their
        tick 0 report or round trip, every permit's mask names them from the first one on, and the others play the whole
        session. Slot 1 may be one (a game continued by its player 2)."""
        for stand_in, played in (((1,), (2, 3)), ((1, 3), (2,)), ((2,), (1, 3))):
            crash = {s: range(0, 10**6) for s in stand_in}
            sim = AdaptiveSession(clients=3, ticks=300, kmax=4, crash=crash, stand_in=stand_in, stall_report_ms=500,
                                  stall_drop_ms=2000).run()
            b = sim.barrier
            self.assertEqual(b.summary()['verdict'], 'pass', stand_in)
            self.assertEqual(b.dropped, {s: 0 for s in stand_in})
            self.assertEqual(b.stalls, [])
            self.assertEqual(b.adaptive_summary()['stand_in'], list(stand_in))
            mask = sum(1 << (s-1) for s in stand_in)
            for s in played:
                c = sim.clients[s]
                self.assertEqual(max(c.starts), 300)
                self.assertEqual(c.mask, mask)
                for tick, source in c.sources.items():
                    if source is not None:
                        self.assertTrue(all(c.applied[tick][i] == '' for i in range(3) if (mask >> i) & 1), (tick, c.applied[tick]))
            self.assert_exact(sim, slots=list(played))
        with self.assertRaises(ValueError):
            adaptive.AdaptiveBarrier(TOKEN, clients=2, stand_in=(1, 2))      # one slot must be played
        with self.assertRaises(ValueError):
            adaptive.AdaptiveBarrier(TOKEN, clients=2, stand_in=(3,))
        # A stand-in's report (a stray client of that slot) is answered NGDROP and never counted.
        b, _, now = measured_barrier(clients=2, kmax=2, stall_report_ms=100, stall_drop_ms=15000, stand_in=(1,))
        self.assertEqual(b.receive(state(1, 0, clients=2), address(1), now), [(address(1), f'NGDROP|5|{TOKEN}|1|0'.encode())])
        self.assertEqual(b.dropped, {1: 0})

    def test_a_game_hosted_by_another_slot_ends_with_that_slot_and_never_removes_it(self):
        """--host-slot K (a continued game hosted by its player K): the session ends with K, not with slot 1, and kick
        refuses K and may remove slot 1."""
        b, _, now = measured_barrier(clients=3, kmax=2, stall_report_ms=100, stall_drop_ms=15000)
        b.host_slot, b.host_left_s = 2, 30.0
        for tick in range(1, 4):
            for s in (1, 2, 3):
                b.receive(state(s, tick, clients=3, epoch=1), address(s), now)
        b.receive(f'NGLEAVE|1|{TOKEN}|1|0'.encode(), address(1), now)   # player 1 leaves: a player, not the host
        for s in (2, 3):
            b.receive(state(s, 4, clients=3, epoch=1), address(s), now)
        b.poll(now+.01)
        self.assertEqual((b.dropped, b.host_left), ({1: 4}, None))
        self.assertEqual(b.kick(2, now), [])                            # never the host
        self.assertTrue(b.kick(3, now))
        b.receive(f'NGLEAVE|1|{TOKEN}|2|0'.encode(), address(2), now)
        b, _, now = measured_barrier(clients=3, kmax=2, stall_report_ms=100, stall_drop_ms=15000)
        b.host_slot, b.host_left_s = 2, 30.0
        for tick in range(1, 4):
            for s in (1, 2, 3):
                b.receive(state(s, tick, clients=3, epoch=1), address(s), now)
        b.receive(f'NGLEAVE|1|{TOKEN}|2|0'.encode(), address(2), now)   # the host leaves
        for s in (1, 3):
            b.receive(state(s, 4, clients=3, epoch=1), address(s), now)
        b.poll(now+.01)
        self.assertEqual(b.dropped, {2: 4})
        self.assertTrue(any(n.startswith('NATIVE_GATE HOST_LEFT tick=4 remaining=1,3 ') for n in b.take_notices()))

    def load_without(self, missing, clients=3):
        """The common load: every slot but `missing` reports tick 0 at time 0."""
        b = adaptive.AdaptiveBarrier(TOKEN, clients=clients, kmax=2, hold_tick=10**6, tick_hz=30, stall_report_ms=1000,
                                     stall_drop_ms=15000)
        for s in range(1, clients+1):
            if s != missing:
                b.receive(state(s, 0, clients=clients), address(s), 0.0)
        return b

    def plan_after(self, b, now):
        """Pings answered until the plan releases tick 0: (the NGGO packets, now)."""
        out = []
        for _ in range(12):
            sent = b.poll(now)
            out += [x for x in sent if not x[1].startswith(b'NGPING')]
            now += .01
            pong_all(b, sent, now)
            now += .021
        return out+b.poll(now), now

    def test_a_late_loader_that_arrives_is_said_once(self):
        """14 Dec (load99-1): the relay said after 1 s whom the load waited for, then nothing until the drop, so no record
        and no board could say when each late player finished. Now its arrival is a STALL_END row, once."""
        b = self.load_without(2)
        b.poll(5.0)
        self.assertTrue(any(n.startswith('NATIVE_GATE STALL slot=2 tick=0 ') for n in b.take_notices()))
        b.receive(state(2, 0, clients=3), address(2), 94.0)
        b.receive(state(2, 0, clients=3), address(2), 95.0)   # a resend: not said again
        ends = [n for n in b.take_notices() if 'STALL_END' in n]
        self.assertEqual(len(ends), 1)
        self.assertTrue(ends[0].startswith('NATIVE_GATE STALL_END slot=2 tick=0 at='), ends)
        b = self.load_without(2)
        b.receive(state(2, 0, clients=3), address(2), 0.5)   # before any STALL row: nothing to end
        self.assertFalse([n for n in b.take_notices() if 'STALL_END' in n])

    def test_a_joiner_that_never_reaches_the_first_step_is_dropped_after_the_load_bound(self):
        """Row 79 (9 Dec): a joiner that left or crashed during its load never reports tick 0 (so its NGLEAVE never counts);
        the others were held at tick 0 for good. Now it is dropped from tick 0 after LOAD_DROP_S, as a stand-in (every
        permit's mask names it), and the others play on. A slow loader within the bound is waited for (not the 15 s stall
        drop: a PC that loads slowly is not dropped)."""
        b = self.load_without(2)
        b.poll(60.0)
        self.assertEqual((b.dropped, b.released), ({}, -1))                   # 60 s: still waited for (no 15 s drop)
        b.poll(adaptive.LOAD_DROP_S-1)
        self.assertEqual(b.dropped, {})
        out, now = self.plan_after(b, adaptive.LOAD_DROP_S+.5)
        self.assertEqual(b.dropped, {2: 0})
        notices = b.take_notices()
        self.assertTrue(any(n.startswith('NATIVE_GATE DROP slot=2 tick=0 ') and n.endswith(' why=load') for n in notices), notices)
        self.assertEqual(b.released, 0)
        go = kinds(out, 'NGGO')
        self.assertEqual(sorted({s for s, _ in go}), [1, 3])
        sourced = [p for _, p in go if p.split('|')[5] != '-']
        self.assertTrue(sourced and all(p.split('|')[8].startswith('02') for p in sourced), go)   # as a stand-in's mask
        self.assertEqual(b.receive(state(2, 0, clients=3), address(2), now), [(address(2), f'NGDROP|5|{TOKEN}|2|0'.encode())])
        b.receive(state(1, 1, clients=3, epoch=1), address(1), now)
        b.receive(state(3, 1, clients=3, epoch=1), address(3), now)
        self.assertEqual((b.released, b.failed), (1, None))
        # no stall drop bound (stand-ins only): never dropped, as before
        b = adaptive.AdaptiveBarrier(TOKEN, clients=3, kmax=2, hold_tick=10**6, tick_hz=30, stand_in=(3,))
        b.receive(state(1, 0, clients=3), address(1), 0.0)
        b.poll(adaptive.LOAD_DROP_S*2)
        self.assertEqual(b.dropped, {3: 0})

    def test_the_load_drop_ends_well_before_a_waiting_clients_own_wait(self):
        """Live, 9 Dec: the relay dropped a joiner that had gone after 240 s, and the host's gate, armed with a 240 s wait
        for its first step, stopped with 'relay timeout' one second later, still at tick 0. The drop must come at least a
        minute before any waiting client gives up."""
        import re
        sys.path.insert(0, str(ROOT/'src'))
        from lockstep.launcher import session
        wait = int(re.search(r'native_gate_arm_timeout_ms = (\d+)', session.client_tail(0)).group(1))/1000
        self.assertLessEqual(adaptive.LOAD_DROP_S+60, wait)
        first = int(re.search(r'native_gate_first_wait_ms = (\d+)', session.client_tail(0)).group(1))/1000
        self.assertLessEqual(adaptive.LOAD_ALIVE_DROP_S+60, first)  # a live loader: a minute below the first permit's wait
        self.assertLessEqual(first, 900)       # the probe's and gate.first_wait's bound
        self.assertLessEqual(wait, 300)        # the probe's bound for native_gate_arm_timeout_ms
        self.assertGreaterEqual(adaptive.LOAD_DROP_S, 120)   # a slow loader is still waited for
        self.assertGreater(adaptive.LOAD_ALIVE_DROP_S, adaptive.LOAD_DROP_S)
        # the default (the lobby server's relay: games of every release) stays a minute below a released DLL's 300 s
        self.assertLessEqual(adaptive.LOAD_ALIVE_DROP_S+60, 300)
        # a host's own relay of this release (--load-alive-drop-ms): a minute below this release's first permit's wait
        self.assertLessEqual(session.OWN_RELAY_LOAD_ALIVE_MS/1000+60, first)

    def test_a_hosts_own_relay_waits_longer_for_a_live_loader_when_told(self):
        """--load-alive-drop-ms (a host's own relay of a release whose DLL waits 900 s for its first permit)."""
        b = adaptive.AdaptiveBarrier(TOKEN, clients=3, kmax=2, hold_tick=10**6, tick_hz=30, stall_report_ms=1000,
                                     stall_drop_ms=15000, load_alive_drop_ms=840000)
        for s in (1, 3):
            b.receive(state(s, 0, clients=3), address(s), 0.0)
        now = 0.0
        while now < 839:
            b.receive(f'NGALIVE|5|{TOKEN}|2|1'.encode(), ('127.0.0.1', 40000), now)
            b.poll(now)
            now += ALIVE_EVERY_S
        self.assertEqual(b.dropped, {})
        self.assertIn('why=loading drop_after_s=840', ' '.join(b.take_notices()))
        self.plan_after(b, 840.5)
        self.assertEqual(b.dropped, {2: 0})
        with self.assertRaises(ValueError):
            adaptive.AdaptiveBarrier(TOKEN, clients=2, load_alive_drop_ms=float('nan'))

    def test_a_slow_loader_whose_launcher_lives_is_waited_for_longer(self):
        """11 Dec (the owner's game): a 2010 Xeon reached its first step 153 s after the host, 47 s short of the load drop.
        A slot still loading whose launcher says NGALIVE (before its first report: by the token alone) is waited for up to
        LOAD_ALIVE_DROP_S (BUSY ... why=loading once past LOAD_DROP_S); one whose launcher went quiet is dropped as before."""
        b = self.load_without(2)
        now = 0.0
        while now < adaptive.LOAD_ALIVE_DROP_S-1:
            b.receive(f'NGALIVE|5|{TOKEN}|2|1'.encode(), ('127.0.0.1', 40000), now)   # its launcher's own socket
            b.poll(now)
            now += ALIVE_EVERY_S
        self.assertEqual(b.dropped, {})
        notices = b.take_notices()
        busy = [n for n in notices if n.startswith('NATIVE_GATE BUSY slot=2 tick=0 ')]
        self.assertEqual(len(busy), 1, notices)
        self.assertIn(f'why=loading drop_after_s={adaptive.LOAD_ALIVE_DROP_S:g}', busy[0])
        self.plan_after(b, adaptive.LOAD_ALIVE_DROP_S+.5)
        self.assertEqual(b.dropped, {2: 0})
        # its launcher stopped speaking at 100 s (X4 gone): dropped at the silent bound
        b = self.load_without(2)
        for t in range(0, 100, 2):
            b.receive(f'NGALIVE|5|{TOKEN}|2|1'.encode(), address(2), float(t))
            b.poll(float(t))
        b.poll(adaptive.LOAD_DROP_S-1)
        self.assertEqual(b.dropped, {})
        self.plan_after(b, adaptive.LOAD_DROP_S+.5)
        self.assertEqual(b.dropped, {2: 0})

    def test_the_hosts_remove_drops_a_joiner_during_the_load(self):
        """The host's Remove (kick) during the common load: the slot that never came is dropped from tick 0 at once."""
        b = self.load_without(3)
        out = b.kick(3, 5.0)
        self.assertEqual(b.dropped, {3: 0})
        self.assertTrue(any(n.startswith('NATIVE_GATE KICK slot=3 tick=0 ') for n in b.take_notices()))
        self.assertEqual(b.kick(1, 5.0), [])                                  # never the host
        out, now = self.plan_after(b, 5.0)
        self.assertEqual(b.released, 0)
        self.assertEqual(sorted({s for s, _ in kinds(out, 'NGGO')}), [1, 2])
        # a slot already at tick 0 is dropped from tick 1, its tick 0 row counted
        b = self.load_without(0)
        b.kick(2, 1.0)
        self.assertEqual(b.dropped, {2: 1})

    def test_a_late_client_rejoining_after_its_drop_is_told_so(self):
        b, _, now = measured_barrier(clients=3, kmax=2, stall_report_ms=100, stall_drop_ms=300)
        for tick in range(1, 4):
            for s in (1, 2, 3):
                b.receive(state(s, tick, clients=3, epoch=1), address(s), now)
        b.receive(state(1, 4, clients=3, epoch=1), address(1), now)
        b.receive(state(3, 4, clients=3, epoch=1), address(3), now)
        out = b.poll(now+.35)
        self.assertEqual(b.dropped, {2: 4})
        got = dict(((s, int(p.split('|')[4])), p) for s, p in kinds(out, 'NGGO'))
        self.assertEqual(sorted(got), [(1, 6), (3, 6)])
        self.assertEqual(got[(1, 6)], f'NGGO|5|{TOKEN}|1|6|4|1|0:2:3|02|||')
        self.assertEqual(b.receive(state(2, 4, clients=3, epoch=1), address(2), now+.4), [(address(2), f'NGDROP|5|{TOKEN}|2|4'.encode())])
        # The digest of a dropped slot is no longer compared.
        b.receive(state(1, 5, clients=3, epoch=1), address(1), now+.5)
        b.receive(state(3, 5, clients=3, epoch=1), address(3), now+.5)
        self.assertEqual((b.released, b.failed), (5, None))

    # ---- busy is not gone (stall-1, 9 Dec jb1) ----------------------------------------------------
    # The relay's options of a played game (session.PLAY_STALL_DROP_S, relay --stall-busy-ms / --stall-grace-ms defaults).
    PLAYED = dict(stall_report_ms=1000, stall_drop_ms=15000, busy_drop_ms=120000, grace_ms=60000)

    def hang(self, slot, tick, seconds):
        """A frame function: slot's step `tick` takes `seconds` (its main thread hangs: no report, no pong)."""
        return lambda s, t: seconds if (s, t) == (slot, tick) else FRAME

    def drop_of(self, sim, slot, tick):
        """(whole seconds waited, why) of the DROP notice of slot at tick (the relay polls every 5 ms: a few ms over)."""
        found = [re.search(r' waited_ms=(\d+) .*?(?: why=(\w+))?$', n) for n in sim.notices
                 if n.startswith(f'NATIVE_GATE DROP slot={slot} tick={tick} ')]
        self.assertEqual(len(found), 1, sim.notices)
        return int(found[0].group(1))//1000, found[0].group(2)

    def test_a_host_slow_in_its_first_steps_is_waited_for_not_dropped(self):
        """jb1 (9 Dec, second test PC, a continued game through the LAN lobby): the host's X4 held its main loop 22.7 s at
        step 2 (3.1 GB read from a fresh game folder); its pongs come from that thread, so the relay heard nothing; its 15 s
        stall drop dropped the HOST (HOST_LEFT) and the game ended. Now it is waited for, whether its launcher says NGALIVE
        (a build of this release) or not (the first steps' grace alone), and the game goes on in step on both PCs."""
        for alive, why in (((1, 2), 'busy'), ((), 'grace')):
            sim = AdaptiveSession(clients=2, ticks=300, kmax=4, frame=self.hang(1, 2, 22.7), timeout=300, alive=alive,
                                  **self.PLAYED).run()
            b = sim.barrier
            self.assertEqual((b.dropped, b.host_left, b.summary()['verdict']), ({}, None, 'pass'), alive)
            self.assertEqual({max(sim.clients[s].starts) for s in (1, 2)}, {300})
            busy = [n for n in sim.notices if n.startswith('NATIVE_GATE BUSY ')]
            self.assertEqual(len(busy), 1, sim.notices)
            self.assertIn('slot=1 tick=2 ', busy[0])     # its report of step 2 (sent once that step is done) is the one missing
            self.assertIn(f' why={why} drop_after_s=120 ', busy[0])
            self.assertEqual([(w['slot'], w['why']) for w in b.adaptive_summary()['busy']], [(1, why)])
            self.assert_exact(sim)
        # The rule before (and a relay run without --stall-busy-ms: the master's relay until it is deployed): dropped at 15 s.
        sim = AdaptiveSession(clients=2, ticks=300, kmax=4, frame=self.hang(1, 2, 22.7), timeout=300, alive=(1, 2),
                              **dict(self.PLAYED, busy_drop_ms=0)).run()
        self.assertEqual(sim.barrier.dropped, {1: 2})
        self.assertEqual(self.drop_of(sim, 1, 2), (15, None))

    def test_a_busy_player_later_in_the_game_is_waited_for_while_its_launcher_says_its_x4_lives(self):
        """A save of a busy game (13 s on a friend's PC, more on a slow one), entering a busy sector, a shader compile: after
        the grace a long step is waited for up to the busy bound while the player's launcher says NGALIVE; without its word
        (an older launcher) the stall drop's 15 s still drop it, as before."""
        played = dict(self.PLAYED, grace_ms=1000)   # the hang at step 150 (5 s in) is after the grace
        sim = AdaptiveSession(clients=3, ticks=400, kmax=4, frame=self.hang(2, 150, 40.0), timeout=300, alive=(1, 2, 3),
                              **played).run()
        self.assertEqual((sim.barrier.dropped, sim.barrier.summary()['verdict']), ({}, 'pass'))
        self.assertTrue(any(n.startswith('NATIVE_GATE BUSY slot=2 tick=150 ') and ' why=busy ' in n for n in sim.notices), sim.notices)
        self.assertEqual({max(c.starts) for c in sim.clients.values()}, {400})
        self.assert_exact(sim)
        sim = AdaptiveSession(clients=3, ticks=400, kmax=4, frame=self.hang(2, 150, 40.0), timeout=300, alive=(1, 3),
                              **played).run()
        self.assertEqual(sim.barrier.dropped, {2: 150})
        self.assertEqual(self.drop_of(sim, 2, 150), (15, None))
        self.assertEqual(max(sim.clients[1].starts), 400)

    def test_a_line_that_is_dead_for_20_seconds_costs_nobody_their_place(self):
        """Main, 25 Dec (3c9618): a player's connection breaks and comes back (a router, a W-LAN). Until 0.29.3 the relay
        let the player go after 15 s of silence; now after 30, and all play on together, in step."""
        sim = AdaptiveSession(clients=3, ticks=400, kmax=4, cut={2: (12.0, 32.0)}, timeout=300, alive=(1, 2, 3), **self.PLAYED).run()
        b = sim.barrier
        self.assertEqual((b.dropped, b.summary()['verdict']), ({}, 'pass'))
        self.assertEqual({max(c.starts) for c in sim.clients.values()}, {400})
        self.assertGreater(max(b-a for c in sim.clients.values() for a, b in zip(sorted(c.starts.values()), sorted(c.starts.values())[1:])), 15)
        self.assert_exact(sim)
        sim = AdaptiveSession(clients=3, ticks=400, kmax=4, cut={2: (12.0, 102.0)}, timeout=300, alive=(1, 2, 3), **self.PLAYED).run()
        self.assertEqual(list(sim.barrier.dropped), [2])   # 90 s: the others play on without it
        self.assertEqual(self.drop_of(sim, 2, sim.barrier.dropped[2]), (30, 'silent'))
        self.assertEqual(max(sim.clients[1].starts), 400)

    def test_two_lines_that_go_together_cost_one_wait(self):
        """25 Dec, three players on 0.29.3, the host's own connection gone for 90 s: the others' last reports were a step apart, and the
        host stood 15 s for the one and then 15 s for the other. One wait of 30 s for all of them."""
        for second in (12.0, 12.1, 12.4):
            sim = AdaptiveSession(clients=4, ticks=400, kmax=4, cut={2: (12.0, 10**6), 3: (second, 10**6)}, timeout=300,
                                  alive=(1, 2, 3, 4), **self.PLAYED).run()
            b = sim.barrier
            self.assertEqual((sorted(b.dropped), b.summary()['verdict']), ([2, 3], 'pass'), second)
            starts = sorted(sim.clients[1].starts.values())
            waits = [z-a for a, z in zip(starts, starts[1:]) if z-a > 1]
            self.assertEqual(len([w for w in waits if w > 5]), 1, (second, waits))
            self.assertLess(sum(waits), 33, (second, waits))
            self.assertEqual({max(sim.clients[s].starts) for s in (1, 4)}, {400})
            self.assert_exact(sim, slots=[1, 4])

    def test_when_the_relays_own_line_was_gone_everybody_plays_on(self):
        """All three are silent for 40 to 45 s and come back one after the other: the first one back must not cost the others their
        place (their gates wait 60 s). Two of three gone for 40 s are let go as before."""
        for off in (0.0, 0.013, 0.027, 0.041):
            for cut in ({1: (12.0, 52.0), 2: (12.0, 52.0), 3: (12.0, 52.0)}, {1: (12.0, 57.0), 2: (12.0, 57.5), 3: (12.0, 58.0)},
                        {2: (12.0, 52.0), 3: (12.0, 52.0)}):
                sim = AdaptiveSession(clients=3, ticks=400, kmax=4, cut={k: (a+off, z+off) for k, (a, z) in cut.items()},
                                      timeout=300, alive=(1, 2, 3), **self.PLAYED).run()
                b = sim.barrier
                self.assertEqual((sorted(b.dropped), b.summary()['verdict']), ([] if 1 in cut else [2, 3], 'pass'), (off, cut))
                self.assertEqual({max(sim.clients[k].starts) for k in ((1, 2, 3) if 1 in cut else (1,))}, {400}, (off, cut))

    def own_line(self, seconds, clients=3, word=20.0, cut=None, timeout=60.0):
        """The host's own line (its relay hears no guest) is gone from 12.0 s on for `seconds`; its launcher's word comes `word` s
        after that (None: never, today's launcher)."""
        sim = AdaptiveSession(clients=clients, ticks=400, kmax=4, timeout=timeout, alive=range(1, clients+1), **self.PLAYED,
                              cut=cut or {k: (12.0, 12.0+seconds) for k in range(2, clients+1)})
        sim.taken, poll = [], sim.barrier.poll

        def with_word(now):
            if word is not None and now >= 12.0+word and not sim.taken:
                sim.taken.append(sim.barrier.own_line_word(now))
                sim.hints = {k: sim.barrier.sync_text(k, sim.barrier.sync_waiting(now)) for k in (1, 2)}
                sim.hints['sent'] = dict(sim.barrier.sync_packets(now))
            return poll(now)
        sim.barrier.poll = with_word
        return sim.run()

    def test_the_hosts_own_line_down_for_50_seconds_costs_nobody_their_place(self):
        """26 Dec: the relay on the host's PC hears nobody while that PC's own connection is down, and let every guest go after
        30 s. The host's launcher asks the lobby server; silent too: 'ownline', and all go on together, in step."""
        for clients in (2, 3, 4):
            sim = self.own_line(50.0, clients, word=None)   # without the word: every guest gone
            self.assertEqual(sorted(sim.barrier.dropped), list(range(2, clients+1)))
            sim = self.own_line(50.0, clients)
            b = sim.barrier
            self.assertEqual((sim.taken, b.dropped, b.summary()['verdict']), ([True], {}, 'pass'), clients)
            self.assertEqual({max(c.starts) for c in sim.clients.values()}, {400})
            self.assert_exact(sim)
            said = [n for n in sim.notices if n.startswith('NATIVE_GATE OWN_LINE ')]
            self.assertEqual(len(said), 1)
            self.assertIn(f"slots={','.join(map(str, range(2, clients+1)))} ", said[0])
            self.assertIn(' drop_after_s=75 ', said[0])

    def test_the_guests_come_back_one_after_the_other_behind_the_hosts_line(self):
        cut = {2: (12.0, 57.0), 3: (12.0, 59.5), 4: (12.0, 61.0)}
        sim = self.own_line(0, 4, cut=cut)
        self.assertEqual((sim.barrier.dropped, sim.barrier.summary()['verdict']), ({}, 'pass'))
        self.assertEqual({max(c.starts) for c in sim.clients.values()}, {400})
        # one that is not back 30 s behind the first one is let go, the others play on
        sim = self.own_line(0, 4, cut={**cut, 4: (12.0, 10**6)}, timeout=300)
        self.assertEqual(sorted(sim.barrier.dropped), [4])
        waited, _ = self.drop_of(sim, 4, sim.barrier.dropped[4])
        self.assertLessEqual(waited, 76)
        self.assertEqual({max(sim.clients[k].starts) for k in (1, 2, 3)}, {400})

    def test_the_hosts_line_that_stays_down_ends_as_before(self):
        sim = self.own_line(90.0, timeout=300)   # (the host's own X4 hears its relay all the time)
        self.assertEqual(sorted(sim.barrier.dropped), [2, 3])
        self.assertEqual(self.drop_of(sim, 2, sim.barrier.dropped[2]), (75, 'silent'))
        self.assertEqual(max(sim.clients[1].starts), 400)

    def test_the_word_is_refused_while_a_guest_is_heard(self):
        """One guest's line is gone, the other is heard: it is not the host's line, whatever its launcher says."""
        sim = self.own_line(0, 3, cut={2: (12.0, 62.0)})
        self.assertEqual((sim.taken, list(sim.barrier.dropped)), ([False], [2]))
        self.assertEqual(self.drop_of(sim, 2, sim.barrier.dropped[2]), (30, 'silent'))
        self.assertFalse([n for n in sim.notices if ' OWN_LINE ' in n])

    def test_only_the_hosts_page_is_told_that_its_line_is_down(self):
        sim = self.own_line(50.0)
        sent = {a[1]-10000: p for a, p in sim.hints['sent'].items()}
        self.assertRegex(sent[1], rb'\|c,\d+,2,3$')
        self.assertRegex(sent[2], rb'\|b,\d+,2,3$')

    def test_a_player_whose_pc_is_gone_is_dropped_after_twice_the_stall_bound(self):
        """A gone client is not busy: its launcher's word ends with its PC, so it is dropped after twice the stall drop's
        15 s, in the first steps' grace too (why=silent), and the others play on. A client that never said
        NGALIVE and stops in the grace is waited for the busy bound (the price of the grace for an older launcher)."""
        sim = AdaptiveSession(clients=3, ticks=400, kmax=4, crash={2: range(30, 10**6)}, timeout=300, alive=(1, 2, 3),
                              **self.PLAYED).run()
        b = sim.barrier
        self.assertEqual((b.dropped, b.summary()['verdict']), ({2: 30}, 'pass'))
        self.assertEqual(self.drop_of(sim, 2, 30), (30, 'silent'))
        self.assertEqual([(w['slot'], w['tick'], w['why']) for w in b.busy_waits], [(2, 30, 'silent')])   # said once
        self.assertEqual(max(sim.clients[1].starts), 400)
        self.assert_exact(sim, slots=[1, 3])
        sim = AdaptiveSession(clients=3, ticks=400, kmax=4, crash={2: range(30, 10**6)}, timeout=300, alive=(1, 3),
                              **self.PLAYED).run()
        self.assertEqual(sim.barrier.dropped, {2: 30})
        self.assertEqual(self.drop_of(sim, 2, 30), (120, 'grace'))

    def test_a_game_hung_for_good_is_dropped_after_the_busy_bound(self):
        """An X4 that never comes back (a deadlock, a crash dialog that holds the process) while its launcher still says it
        lives: dropped after the busy bound, the host the same as a joiner (HOST_LEFT: the others save and the game ends);
        that bound stays well inside a waiting client's own wait for a permit (native_gate_arm_timeout_ms)."""
        for slot in (2, 1):
            sim = AdaptiveSession(clients=2, ticks=400, kmax=4, frame=self.hang(slot, 200, 10**4), timeout=300, alive=(1, 2),
                                  **self.PLAYED)
            sim.barrier.host_left_s = 30.0 if slot == 1 else 0.0
            sim.run(horizon=400)
            b = sim.barrier
            self.assertEqual(b.dropped, {slot: 200})
            self.assertEqual(self.drop_of(sim, slot, 200), (120, 'busy'))
            self.assertEqual(b.host_left is not None, slot == 1)
            if slot == 2:
                self.assertEqual(max(sim.clients[1].starts), 400)
        import re
        sys.path.insert(0, str(ROOT/'src'))
        from lockstep.launcher import session
        wait = int(re.search(r'native_gate_arm_timeout_ms = (\d+)', session.client_tail(0)).group(1))/1000
        self.assertLessEqual(self.PLAYED['busy_drop_ms']/1000+60, wait)
        self.assertEqual(self.PLAYED['stall_drop_ms'], 1000*session.PLAY_STALL_DROP_S)
        self.assertGreaterEqual(adaptive.ALIVE_QUIET_S, 4*ALIVE_EVERY_S)   # a lost beat or three is no exit
        self.assertLess(adaptive.ALIVE_QUIET_S, session.PLAY_STALL_DROP_S)  # a gone client: the silent bound decides,
        self.assertLess(adaptive.SILENT_BOUNDS*session.PLAY_STALL_DROP_S, 60)  # before its own game gives up (relay_gone)

    def test_alive_counts_by_the_token_and_gone_from_the_slots_own_address_only(self):
        b, _, now = measured_barrier(clients=3, kmax=2, remote=True, **self.PLAYED)
        own_ip_other_port, other_ip = ('127.0.0.1', 50001), ('10.1.2.3', 10002)
        b.receive(f'NGALIVE|5|{TOKEN}|2|0'.encode(), other_ip, now)
        self.assertNotIn(2, b.left)
        b.receive(f'NGALIVE|5|{"b"*32}|2|1'.encode(), own_ip_other_port, now)    # another token
        for bad in ('NGALIVE|5|{t}|2|2', 'NGALIVE|5|{t}|02|1', 'NGALIVE|4|{t}|2|1', 'NGALIVE|5|{t}|9|1', 'NGALIVE|5|{t}|2|1|x'):
            b.receive(bad.format(t=TOKEN).encode(), own_ip_other_port, now)
        self.assertEqual(b.alive_at, {})
        self.assertEqual(b.receive(f'NGALIVE|5|{TOKEN}|2|1'.encode(), own_ip_other_port, now), [])   # never answered
        self.assertEqual(b.alive_at, {2: now})
        # a line that gives every socket another address: the launcher's is on the relay's list (its web calls), X4's is another
        b.receive(f'NGALIVE|5|{TOKEN}|2|1'.encode(), other_ip, now+20)
        self.assertEqual(b.drop_bound(2, now+20, now+25), (120.0, 'busy'))
        b.alive_at = {2: now}
        fresh = adaptive.AdaptiveBarrier(TOKEN, clients=2, **self.PLAYED)            # before the slot's first report: its
        fresh.receive(f'NGALIVE|5|{TOKEN}|2|1'.encode(), address(2), 0.0)           # X4 still loads (loadui-1, 11 Dec):
        self.assertEqual(fresh.alive_at, {2: 0.0})                                   # the token alone says it
        b.kick(3, now)
        b.receive(f'NGALIVE|5|{TOKEN}|3|1'.encode(), address(3), now)            # a dropped slot's word changes nothing
        self.assertNotIn(3, b.alive_at)
        # The rule decides on the newest word: busy while it is fresh, silent once ALIVE_QUIET_S passed without one.
        self.assertEqual(b.drop_bound(2, now+100, now+100+adaptive.ALIVE_QUIET_S-1)[1], 'silent')
        b.receive(f'NGALIVE|5|{TOKEN}|2|1'.encode(), address(2), now+100)
        self.assertEqual(b.drop_bound(2, now+100, now+100+adaptive.ALIVE_QUIET_S-1), (120.0, 'busy'))
        self.assertEqual(b.drop_bound(2, now+100, now+100+adaptive.ALIVE_QUIET_S), (30.0, 'silent'))
        self.assertEqual(b.drop_bound(1, now+100, now+101), (15.0, None))      # never said so, after the grace: as before
        self.assertEqual(b.drop_bound(1, b.plan_at+59, b.plan_at+70), (120.0, 'grace'))
        off = adaptive.AdaptiveBarrier(TOKEN, clients=2, stall_drop_ms=15000)   # no busy bound: the stall drop alone
        self.assertEqual(off.drop_bound(1, 0.0, 1.0), (15.0, None))
        with self.assertRaises(ValueError):
            adaptive.AdaptiveBarrier(TOKEN, clients=2, stall_drop_ms=15000, busy_drop_ms=-1)


# The 9 Dec internet game (two players, the relay on player 1's PC): round trips of player 1 p50 4.7 / p90 14.1 ms, of
# player 2 p50 178 / p90 194 ms (min 143, max 222); the step rate 20-23; a desync save stopped both clients 2.75 s at
# step 257. Samples spread over these quantiles (the game's relay keeps summaries, not every sample).
GAME_RTT = {1: ((0, .5), (.5, 4.7), (.9, 14.1), (1, 20.0)), 2: ((0, 143.0), (.5, 178.0), (.9, 194.0), (1, 222.0))}


def game_rtt(slot, u):
    points = GAME_RTT[slot]
    for (p0, v0), (p1, v1) in zip(points, points[1:]):
        if u <= p1:
            return v0+(v1-v0)*(u-p0)/(p1-p0)
    return points[-1][1]


class DeafLineTests(unittest.TestCase):
    """A line dead on the way to a player only (three players' games, 26 and 28 Dec): his X4 waits and says so, no ping is
    answered. The relay names it (why=deaf) and waits as long as for a busy one; his game then speaks from another port."""

    def setUp(self):
        self.b, _, self.now = measured_barrier(rtt=.02, remote=True, stall_drop_ms=15000, busy_drop_ms=120000)
        self.tick = self.b.released

    def wait(self, seconds, repeats, answers=False):
        """Player 1 is a step ahead; player 2's launcher is heard, his X4 repeats its last report or says nothing."""
        self.b.receive(state(1, self.tick+1, epoch=1), address(1), self.now)
        until = self.now+seconds
        while self.now < until:
            self.now += .1
            for slot in (1, 2):
                self.b.receive(f'NGALIVE|5|{TOKEN}|{slot}|1'.encode(), ('127.0.0.1', 30000+slot), self.now)
            if repeats:
                self.b.receive(state(2, self.tick, epoch=1 if self.tick else 0), address(2), self.now)
            for to, data in self.b.poll(self.now):
                if data.startswith(b'NGPING|') and (answers or to == address(1)):
                    f = data.decode().split('|')
                    self.b.receive(f'NGPONG|5|{TOKEN}|{f[3]}|{f[4]}|0'.encode(), to, self.now)

    def busy(self):
        return [re.search(r' slot=(\d) .* why=(\w+) drop_after_s=(\d+) ', n).groups() for n in self.b.notices
                if n.startswith('NATIVE_GATE BUSY ')]

    def test_a_player_who_hears_nothing_is_called_deaf_and_waited_for(self):
        self.wait(20, repeats=True)
        self.assertEqual((self.busy(), self.b.dropped, self.b.failed), ([('2', 'deaf', '120')], {}, None))

    def test_a_player_whose_x4_says_nothing_is_busy(self):
        self.wait(20, repeats=False)
        self.assertEqual((self.busy(), self.b.dropped, self.b.failed), ([('2', 'busy', '120')], {}, None))

    def test_a_player_who_answers_the_pings_is_not_deaf(self):
        self.wait(20, repeats=True, answers=True)
        self.assertEqual(self.busy(), [('2', 'busy', '120')])


class NewPortTests(unittest.TestCase):
    """A slot whose reports come from another port of the same address (the player's router gave X4's connection a new one):
    the relay follows it once the new port proves itself, else that player waits for its permits until the drop."""

    NEW = ('127.0.0.1', 20002)

    def setUp(self):
        self.b, _, self.now = measured_barrier(rtt=.02, remote=True)
        self.tick = self.b.released
        for t in range(self.tick+1, self.tick+4):
            self.step(t)
        self.tick += 3

    def report(self, slot, tick, **kw):
        return state(slot, tick, epoch=1 if tick else 0, **kw)

    def step(self, tick, slots=(1, 2)):
        out = []
        for s in slots:
            out += self.b.receive(self.report(s, tick), address(s), self.now)
        self.now += FRAME
        return out

    def rows(self, kind):
        return [r for r in self.b.notices if r.startswith(f'NATIVE_GATE {kind} ')]

    def asked(self, tick, wait=2.0, at=None, data=None):
        """Player 2's old port falls silent for wait seconds, then its report comes from at."""
        self.now += wait
        return self.b.receive(data or self.report(2, tick), at or self.NEW, self.now)

    def answer(self, out, at=None):
        nonce = out[0][1].decode().split('|')[4]
        return self.b.receive(f'NGPONG|5|{TOKEN}|2|{nonce}|0'.encode(), at or self.NEW, self.now)

    def test_the_relay_follows_a_new_port_that_answers(self):
        self.b.receive(self.report(1, self.tick+1), address(1), self.now)
        self.b.parts_on.add(address(2))
        out = self.asked(self.tick+1)
        self.assertEqual([(a, p.split(b'|')[0]) for a, p in out], [(self.NEW, b'NGPING')])
        self.assertEqual(self.b.peers[2], address(2))                 # asked, not followed yet
        self.answer(out)
        self.assertEqual(self.b.peers[2], self.NEW)
        self.assertIn(self.NEW, self.b.parts_on)
        out = self.b.receive(self.report(2, self.tick+1), self.NEW, self.now)   # the client's own resend
        self.assertIn(self.NEW, [a for a, p in out if p.startswith(b'NGGO')])
        self.assertIsNone(self.b.failed)
        moved = self.rows('PORT_MOVED')
        self.assertEqual(len(moved), 1)
        self.assertRegex(moved[0], rf'^NATIVE_GATE PORT_MOVED slot=2 tick={self.tick} silent_ms=20\d\d moves=1 at=')
        self.assertNotIn('127.0.0.1', moved[0])
        self.assertEqual([m[:2] for m in self.b.adaptive_summary()['port_moves']], [(2, self.tick)])

    def test_a_report_sent_again_follows_too_when_it_is_the_same_bit_for_bit(self):
        self.answer(self.asked(self.tick))
        self.assertEqual(self.b.peers[2], self.NEW)

    def test_the_question_goes_out_again_when_it_is_lost(self):
        first = self.asked(self.tick+1)
        self.assertEqual(self.asked(self.tick+1, .1), [])             # not for every resend
        again = self.asked(self.tick+1, .2)
        self.assertEqual(first, again)                                # the same number: a slow path's answer still counts
        self.answer(first)
        self.assertEqual(self.b.peers[2], self.NEW)

    def test_a_slot_that_is_heard_is_not_taken_over(self):
        self.assertEqual(self.asked(self.tick+1, .5), [])
        self.assertEqual(self.b.peers[2], address(2))
        out = self.asked(self.tick+1, 1.0)
        self.b.receive(self.report(2, self.tick), address(2), self.now)     # the old port again, before the answer
        self.answer(out)
        self.assertEqual(self.b.peers[2], address(2))
        self.assertEqual(self.rows('PORT_MOVED'), [])

    def test_only_the_slots_own_line_from_its_own_address_is_asked(self):
        cases = {'other_address': dict(at=('198.51.100.7', 20002)),
                 'other_report': dict(data=self.report(2, self.tick, delta=.001))}
        for why, case in cases.items():
            with self.subTest(why=why):
                self.b.move_said.clear()
                self.assertEqual(self.asked(self.tick+1, **case), [])
                self.assertEqual(self.asked(self.tick+1, 1.0, **case), [])
                self.assertEqual(len([r for r in self.rows('PORT_REFUSED') if f'slot=2 tick={self.tick+1 if case.get("at") else self.tick} why={why} ' in r]), 1)
        self.assertEqual(self.asked(self.tick+1, data=self.report(2, self.tick+1, token='b'*32)), [])
        self.assertEqual(self.b.peers[2], address(2))
        self.assertFalse(self.b.moving)
        self.assertIsNone(self.b.failed)

    def test_an_answer_from_elsewhere_or_with_another_number_moves_nothing(self):
        out = self.asked(self.tick+1)
        self.answer(out, at=('127.0.0.1', 20003))
        self.b.receive(f'NGPONG|5|{TOKEN}|2|1|0'.encode(), self.NEW, self.now)
        self.assertEqual(self.b.peers[2], address(2))
        self.answer(out)
        self.assertEqual(self.b.peers[2], self.NEW)

    def test_a_dropped_player_on_a_new_port_hears_that_it_is_out(self):
        self.b.dropped[2] = self.tick+1
        self.answer(self.asked(self.tick+1))
        out = self.b.receive(self.report(2, self.tick+1), self.NEW, self.now)
        self.assertEqual([p for a, p in out if a == self.NEW], [f'NGDROP|5|{TOKEN}|2|{self.tick+1}'.encode()])


class DelayRuleTests(unittest.TestCase):
    """--adaptive-delay (the delay follows the step rate): the steps it chooses, the short delay, the stops."""

    def barrier(self, pace_loss=adaptive.DELAY_PACE_LOSS, samples=50, now=100.0):
        b = measured_barrier(rtt=.1, hello=True, early_hello=(1, 2), early=True, forward=True, kmax=8,
                             delay_pace_loss=pace_loss)[0]
        b.schedule.follow = True
        self.assertTrue(b.forward_window())
        b.rtt = adaptive.RoundTrips(b.slots)
        for i in range(samples):
            for s in (1, 2):
                value = game_rtt(s, (i+.5)/samples)
                held = min(40.0, value)                           # up to a frame: the middle of the range is the value
                b.rtt.add(s, now-9+8*i/samples, value+held/2, held)
        b.delay_from = 0.0
        return b

    def stop(self, b, now=100.0, seconds=2.75):
        """The pongs of a stop of both clients: each waited unread up to the stop's length (held), the network as usual."""
        for i in range(14):
            for s in (1, 2):
                held = seconds*1000*(i+1)/14
                b.rtt.add(s, now-2+i/14, game_rtt(s, .5)+held, held)

    def test_the_games_round_trips_give_three_steps_at_its_rates_and_four_without_the_short_delay(self):
        b, cover = self.barrier(), self.barrier(pace_loss=None)
        self.assertAlmostEqual(cover.pair_trip(90, 'net'), 103.7, delta=.5)
        self.assertAlmostEqual(b.pair_trip(90, 'net', .5), 91.4, delta=.5)
        for hz in (20, 21, 22):
            self.assertEqual(cover.delay_steps(100.0, hz, 3)+1, 4, hz)      # what the game had: 4 steps, 174..200 ms
            self.assertEqual(b.delay_steps(100.0, hz, 3)+1, 3, hz)          # 3 steps: 136..150 ms
            self.assertTrue(b.delay_short)
        # 23: the median path allows 21.9 steps a second with 2, more than 4 % below 23: four steps; a short delay already
        # held stays to 6 % (no change back and forth). 24: four steps. 30: four steps instead of five (133 ms).
        self.assertEqual(b.delay_steps(100.0, 23, 3)+1, 4)
        self.assertEqual(b.delay_steps(100.0, 23, 2)+1, 3)
        self.assertEqual(b.delay_steps(100.0, 24, 2)+1, 4)
        self.assertEqual((b.delay_steps(100.0, 30, 4)+1, cover.delay_steps(100.0, 30, 4)+1), (4, 5))
        # Never below the window's minimum; a LAN pair keeps its one step.
        lan = self.barrier()
        lan.rtt = adaptive.RoundTrips(lan.slots)
        for i in range(20):
            for s in (1, 2):
                lan.rtt.add(s, 95.0+i/10, 2.0, 0.0)
        self.assertEqual(lan.delay_steps(100.0, 30, 1), 1)

    def test_a_stop_of_the_clients_is_no_round_trip(self):
        """9 Dec: the desync save's 2.75 s stop made the path 370 ms and the delay 9 steps for 13 s. The pongs that waited
        unread through it count at their lower end (the connection) plus half of HELD_CAP_MS."""
        for pace_loss, steps in ((adaptive.DELAY_PACE_LOSS, 3), (None, 4)):
            b = self.barrier(pace_loss)
            self.stop(b)
            self.assertGreater(b.pair_trip(90), 300)                      # the middle of each range, as before: 9 steps
            self.assertLess(b.pair_trip(90, 'net'), 150)
            self.assertEqual(b.delay_steps(100.0, 20, 3)+1, steps)
        rows = adaptive.RoundTrips((1,))
        rows.add(1, 0.0, 2800.0, 2700.0)
        rows.add(1, 0.0, 200.0, 40.0)
        self.assertEqual(rows.values(1, which='net'), [150.0, 180.0])

    def policy_ready(self, b, now, hz):
        """Every client knows the newest entry; the steps run; the rate is hz."""
        b.epochs = {s: len(b.schedule) for s in b.slots}
        b.released = max(b.released, b.schedule.entries[-1][0]+1, 300)
        b.released_at[b.released] = now
        b.next_permit = max(b.next_permit, b.released+5)
        b.tick_hz = hz

    def look(self, b, at, hz, ran=None):
        """One call of the policy at time at, the rate hz, the newest step released at ran (default: at, the steps run)."""
        b.released_at[b.released] = at if ran is None else ran
        b.tick_hz = hz
        b.delay_policy(at)

    def test_no_change_while_the_steps_stand_still_and_a_rate_change_raises_only_what_it_explains(self):
        b, now = self.barrier(pace_loss=None), 100.0
        self.policy_ready(b, now, 21)
        b.delay_policy(now)                                              # the first look: the game's 4 steps at 21 Hz
        self.assertEqual(b.schedule.entries[-1][1], 4)
        self.policy_ready(b, now, 21)
        # The steps stand still (a save): the rate falls to 20 and the pongs of the stop come in: nothing changes.
        self.stop(b, now+3)
        self.look(b, now+3.0, 20, ran=now+.5)
        self.assertEqual((len(b.schedule), b.delay_hz), (2, 21))
        # They run again: the stop's pongs count as the connection they crossed, so the delay stays (it was 9 steps).
        for t in (3.2, 4.3, 5.4, 6.5):
            self.look(b, now+t, 20)
        self.assertEqual((len(b.schedule), b.schedule.entries[-1][1], b.delay_hz), (2, 4, 20))
        # A connection that really got longer (player 2 at 330 ms) and a rate change down: no raise at the change, and the
        # change's look is no extra look: three looks a second apart.
        for i in range(60):
            b.rtt.add(2, now+7+i/60, 350.0, 40.0)
        self.look(b, now+8.0, 20)
        self.look(b, now+8.01, 19)
        self.assertEqual(len(b.schedule), 2)
        self.look(b, now+9.1, 19)
        self.assertEqual(len(b.schedule), 2)
        self.look(b, now+10.2, 19)
        self.assertEqual(len(b.schedule), 3)
        self.assertGreater(b.schedule.entries[-1][1], 4)
        # A rate change up raises at once by what it explains (the same milliseconds in more steps).
        c = self.barrier(pace_loss=None)
        self.policy_ready(c, now, 20)
        c.delay_policy(now)
        self.policy_ready(c, now, 20)
        before = len(c.schedule)
        self.look(c, now+.01, 30)                                        # k 3 at 20 Hz explains up to 5 at 30; 4 is needed
        self.assertEqual((len(c.schedule), c.schedule.entries[-1][1]), (before+1, 5))

    def test_the_short_delay_keeps_every_input_exact_at_the_games_connection(self):
        """The model runs at 30 steps a second; the game's 22 is scaled in (times by 22/30). With the short delay one step less
        and the steps nearly as fast; every input applied once and in order on both clients."""
        x = 22/30
        results = {}
        for pace_loss in (None, adaptive.DELAY_PACE_LOSS):
            def way(s, now):   # player 2: a round trip of 152..176 ms at 22 Hz, slowly varying (no datagram overtakes another)
                return .0003 if s == 1 else x*(.076+.006*(1+math.sin(now*7.3)))
            sim = AdaptiveSession(ticks=1300, kmax=8, up=way, down=way, forward=True, early=True, delay=True, pilot='fixed',
                                  margin_ms=10*x, delay_pace_loss=pace_loss).run()
            self.assertEqual(sim.barrier.summary()['verdict'], 'pass', pace_loss)
            self.assertTrue(sim.barrier.schedule.follow)
            self.assertEqual(sim.barrier.fwd_total, adaptive.FORWARD_MAX)
            self.assert_exact(sim)
            results[pace_loss] = (sim.barrier.schedule.entries[-1][1], sim.rate(1, first=500), sim.rate(2, first=500))
        (cover, *cover_rates), (short, *short_rates) = results[None], results[adaptive.DELAY_PACE_LOSS]
        self.assertEqual((cover, short), (4, 3), results)
        self.assertGreater(min(cover_rates), 28.5, results)
        self.assertGreater(min(short_rates), 28.5, results)   # the steps as fast (the model has no frame jitter of its own)
        self.assertLess(1000*short/min(short_rates), 1000*cover/max(cover_rates)-25, results)   # 25 model ms less at least


DelayRuleTests.assert_exact = AdaptiveSimulationTests.assert_exact


class RelayProcessAdaptiveTests(unittest.TestCase):
    def test_cli_refuses_inconsistent_options(self):
        for extra in (['--adaptive'], ['--adaptive', '--lookahead', '2', '--live-inputs'], ['--adaptive', '--lookahead', '2', '--adaptive-min', '3'],
                      ['--latency-jitter-ms', '-1'], ['--latency-spike', '0,10,10'], ['--latency-spike', 'x'],
                      ['--adaptive', '--lookahead', '2', '--adaptive-decrease'],
                      ['--lookahead', '2', '--stall-drop-ms', '15000', '--end-with-host', '30'],   # protocol 5 only
                      ['--adaptive', '--lookahead', '2', '--end-with-host', '30'],                 # needs the stall drop
                      ['--adaptive', '--lookahead', '2', '--clients', '2', '--stand-in', '1,2'],   # one slot played
                      ['--adaptive', '--lookahead', '2', '--join', '--stand-in', '1'],
                      ['--adaptive', '--lookahead', '2', '--clients', '2', '--host-slot', '3'],
                      ['--lookahead', '2', '--clients', '2', '--host-slot', '2'],                  # protocol 5 only
                      ['--adaptive', '--lookahead', '2', '--clients', '2', '--host-slot', '2', '--stand-in', '2']):
            with tempfile.TemporaryDirectory() as d:
                argv = ['relay', '--port', '12345', '--token', TOKEN, '--report', str(Path(d)/'r.json'), *extra]
                with mock.patch('sys.argv', argv), contextlib.redirect_stderr(io.StringIO()):
                    with self.assertRaises(SystemExit, msg=extra):
                        relay.main()

    def test_a_relay_stands_in_under_the_adaptive_window_for_a_game_hosted_by_player_2(self):
        """The command line a continued game hosted by its player 2 without player 1 gets (hostslot, 7 Dec)."""
        with tempfile.TemporaryDirectory() as directory, socket.socket(socket.AF_INET, socket.SOCK_DGRAM) as reservation:
            reservation.bind(('127.0.0.1', 0))
            port = reservation.getsockname()[1]
            reservation.close()
            process = subprocess.Popen([sys.executable, str(ROOT/'tools/dev/native_gate_relay.py'), '--port', str(port), '--token', TOKEN,
                                        '--clients', '2', '--ticks', '40', '--lookahead', '8', '--tick-hz', '30', '--adaptive',
                                        '--stall-drop-ms', '15000', '--end-with-host', '120', '--stand-in', '1', '--host-slot', '2',
                                        '--report', str(Path(directory)/'report.json')],
                                       stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True)
            try:
                lines = []
                deadline = time.perf_counter()+10
                while time.perf_counter() < deadline and not any('STALL_BUSY' in line for line in lines):
                    line = process.stdout.readline()
                    if not line:
                        break
                    lines.append(line.strip())
                self.assertIn('NATIVE_GATE RELAY STAND_IN slots=1 from=0 played=2 protocol=5', lines, (lines, process.stderr.read() if process.poll() is not None else ''))
                self.assertIn('NATIVE_GATE RELAY HOST_SLOT slot=2', lines)
                # busy is not gone, by default with a stall drop: the bounds the simulation tests play with (AdaptiveSimulationTests.PLAYED)
                played = AdaptiveSimulationTests.PLAYED
                self.assertIn(f'NATIVE_GATE RELAY STALL_BUSY busy_ms={played["busy_drop_ms"]} grace_ms={played["grace_ms"]} '
                              f'drop_ms={played["stall_drop_ms"]}', lines)
            finally:
                process.kill()
                process.communicate()

    def test_link_delay_jitter_and_spikes(self):
        d = relay.LinkDelay(100, 40, (10, 2000, 300), seed=3, start=100.0)
        values = [d(100.0+5+i/100) for i in range(100)]                                   # outside the spike
        self.assertTrue(all(.05 <= v <= .07 for v in values) and max(values)-min(values) > .01)
        self.assertTrue(all(.2 <= d(100.0+i/100) <= .22 for i in range(150)))               # inside: +150 ms each way
        self.assertFalse(relay.LinkDelay())
        self.assertEqual(relay.parse_spike('20,2000,300'), (20.0, 2000.0, 300.0))

    def test_real_udp_plan_with_latency_and_jitter(self):
        with tempfile.TemporaryDirectory() as directory, socket.socket(socket.AF_INET, socket.SOCK_DGRAM) as reservation:
            reservation.bind(('127.0.0.1', 0))
            port = reservation.getsockname()[1]
            reservation.close()
            report = Path(directory)/'report.json'
            process = subprocess.Popen([sys.executable, str(ROOT/'tools/dev/native_gate_relay.py'), '--port', str(port), '--token', TOKEN,
                                        '--hold-tick', '99', '--clients', '2', '--ticks', '4', '--lookahead', '4', '--tick-hz', '30',
                                        '--report', str(report), '--adaptive', '--adaptive-samples', '4', '--latency-ms', '60',
                                        '--latency-jitter-ms', '10', '--latency-seed', '1'],
                                       stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True)
            peers = []
            try:
                self.assertEqual(process.stdout.readline().strip(), 'NATIVE_GATE RELAY READY')
                self.assertEqual(process.stdout.readline().strip(), 'NATIVE_GATE RELAY LATENCY round_trip_ms=60')
                self.assertEqual(process.stdout.readline().strip(), 'NATIVE_GATE RELAY JITTER jitter_ms=10 spike=none')
                for _ in range(2):
                    peer = socket.socket(socket.AF_INET, socket.SOCK_DGRAM)
                    peer.bind(('127.0.0.1', 0));peers.append(peer)
                for slot, peer in enumerate(peers, 1):
                    peer.sendto(state(slot, 0, blob='0a' if slot == 1 else ''), ('127.0.0.1', port))
                permits = {1: {}, 2: {}}
                deadline = time.perf_counter()+10
                # Waiting clients: answer pings at once, collect permits (the plan rides permit 1).
                while time.perf_counter() < deadline and not all(len(p) >= 4 for p in permits.values()):
                    for peer in select.select(peers, [], [], .005)[0]:
                        slot = peers.index(peer)+1
                        data = peer.recv(8192).decode()
                        f = data.split('|')
                        if f[0] == 'NGPING': peer.sendto(f'NGPONG|5|{TOKEN}|{slot}|{f[4]}|0'.encode(), ('127.0.0.1', port))
                        elif f[0] == 'NGGO': permits[slot][int(f[4])] = data
                # 60..70 ms round trip + 10 ms margin at 30 Hz: k = 3 (lag 4, pilot 5); a coarse Windows timer
                # (select timeouts in 15.6 ms steps) can add a hop's worth: then k = 4 and only permits 1..4 count.
                plan = permits[1][1].split('|')[7]
                self.assertIn(plan, ('0:4:5', '0:5:6'))
                self.assertEqual(permits[1][1], f'NGGO|5|{TOKEN}|1|1|-|1|{plan}|00||')
                if plan == '0:4:5':
                    self.assertEqual(permits[2][4], f'NGGO|5|{TOKEN}|2|4|0|1|0:4:5|00|0a|')
                for tick in range(1, 5):
                    for slot, peer in enumerate(peers, 1):
                        peer.sendto(state(slot, tick, epoch=1), ('127.0.0.1', port))
                for line in iter(process.stdout.readline, ''):
                    if 'done=True' in line: break
                saved = json.loads(report.read_text())
                self.assertEqual((saved['verdict'], saved['protocol_version']), ('pass', 5))
                lag = int(plan.split(':')[1])
                self.assertEqual(saved['adaptive']['schedule'], [{'start': 0, 'lag': lag, 'k': lag-1, 'pilot': lag+1}])
                self.assertGreaterEqual(saved['adaptive']['rtt_ms']['1']['min'], 59)
            finally:
                for peer in peers: peer.close()
                process.terminate();process.communicate(timeout=5)


def table():
    """The report's tables: steps per second at 30 Hz, 2 clients, for fixed windows and the plan."""
    print('round trip ms | fixed k=1 d=3 | fixed k=3 d=5 | adaptive: k, pilot delay, steps/s')
    for rtt in (0, 20, 50, 100, 150, 200, 300):
        half = rtt/2000
        fixed = []
        for k in (1, 3):
            sim = lookahead_tests.SimulatedSession(k, clients=2, ticks=300, frame=lambda s, t: FRAME, up=lambda s, h=half: h,
                                                   down=lambda s, h=half: h).run()
            fixed.append(1/sim.period(first=100, last=280))
        sim = AdaptiveSession(ticks=300, kmax=8, up=lambda s, now, h=half: h, down=lambda s, now, h=half: h).run()
        lag, pilot = sim.barrier.schedule.entries[0][1:]
        print(f'{rtt:13} | {fixed[0]:13.1f} | {fixed[1]:13.1f} | k={lag-1} d={pilot} {sim.rate():.1f}')
    print('\njitter: one-way 40..70 ms uniform (round trip 80..140), 500 ticks')
    rng = random.Random(7)
    one_way = lambda s, now: .04+rng.uniform(0, .03)
    for k in (1, 3, 4, 5):
        rng.seed(7)
        sim = lookahead_tests.SimulatedSession(k, clients=2, ticks=500, frame=lambda s, t: FRAME, up=lambda s: one_way(s, 0),
                                               down=lambda s: one_way(s, 0)).run()
        print(f'fixed k={k}: {1/sim.period(first=100, last=480):.1f} steps/s')
    rng.seed(7)
    sim = AdaptiveSession(ticks=500, kmax=8, up=one_way, down=one_way).run()
    print(f'adaptive: k={sim.barrier.schedule.entries[0][1]-1} {sim.rate():.1f} steps/s')
    print('\nspike: 40 ms round trip, 240 ms from 6 s to 12 s, 900 ticks')

    def spike(s, now):
        return .12 if 6 <= now < 12 else .02
    for changes in (False, True):
        sim = AdaptiveSession(ticks=900, kmax=8, up=spike, down=spike, pilot='schedule', changes=changes, decrease=changes,
                              headroom=6, interval_seconds=1.0, settle=2).run()
        starts = sim.clients[1].starts
        print(f'changes={changes}: 900 ticks in {max(starts.values())-starts[1]:.2f} s, schedule '
              f'{[(s, l-1) for s, l, _ in sim.barrier.schedule.entries]}')
    print('\nlive comparison: frame 36.6 ms (27.3 steps/s measured without latency), round trip 100 and 125 ms')
    for rtt in (100, 125):
        half = rtt/2000
        row = []
        for k in (1, 3, 4, 5):
            sim = lookahead_tests.SimulatedSession(k, clients=2, ticks=300, frame=lambda s, t: .0366, up=lambda s, h=half: h,
                                                   down=lambda s, h=half: h).run()
            row.append(f'k={k} {1/sim.period(first=100, last=280):.1f}')
        print(f'{rtt} ms: '+', '.join(row))


if __name__ == '__main__':
    if '--table' in sys.argv:
        table()
    else:
        unittest.main()
