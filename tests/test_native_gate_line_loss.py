"""A line that loses packets (native_gate_adaptive.LineLoss, NGCARRY): which line it is, the older reports that then go along with
each new one, both ways, and a good line that never gets one byte more."""
import os
from pathlib import Path
import socket
import subprocess
import sys
import tempfile
import unittest
from unittest import mock

ROOT = Path(__file__).resolve().parents[1]
if str(ROOT / 'tools/dev') not in sys.path:
    sys.path.insert(0, str(ROOT / 'tools/dev'))

import native_gate_adaptive as adaptive  # noqa: E402
import relay_mesh_soak as soak  # noqa: E402

TOKEN = 'a' * 32
STEP = 1 / 30


def feed(loss, slot, steps, lost=(), late=(), start=0, now=0.0, pings=(), nonce=0):
    """Reports of a client that takes one older one along. lost: steps whose own packet never comes; late: steps whose own
    packet comes 60 ms after the copy of it. pings: steps whose ping gets no answer. Returns the clock and the last ping."""
    rows, newest = [], start - 1
    for t in range(start, start + steps):
        at = now + (t - start) * STEP
        if t not in lost:
            rows.append((at + (STEP + .06 if t in late else 0), t))
        if t > start:
            rows.append((at + .0001, t - 1))
    seen, changes, unanswered, t = set(), [], [], start
    for at, tick in sorted(rows):
        loss.report(slot, tick, tick not in seen, newest, at)
        seen.add(tick)
        newest = max(newest, tick)
        while t < start + steps and now + (t - start) * STEP <= at:
            nonce += 1
            if t in pings:
                unanswered.append(nonce)
            else:
                loss.pong(slot, nonce, at)
                while unanswered:
                    loss.expired(slot, unanswered.pop(), at)
            t += 1
        changes += loss.look(at)
    return changes, now + steps * STEP, nonce


class SignTests(unittest.TestCase):
    def test_a_good_line_and_one_that_only_shuffles_are_never_named(self):
        for late in ((), range(0, 3000, 3), range(3000)):
            loss = adaptive.LineLoss()
            self.assertEqual(feed(loss, 2, 3000, late=late)[0], [])
            self.assertIsNone(loss.told(2, 100.0))
            self.assertEqual((loss.begun, loss.packets, loss.bytes), (0, 0, 0))

    def test_one_lost_packet_now_and_then_is_no_losing_line(self):
        self.assertEqual(feed(adaptive.LineLoss(), 2, 3000, lost=range(100, 3000, 400))[0], [])
        self.assertEqual(feed(adaptive.LineLoss(), 2, 900, lost=(10, 12, 14, 16, 18))[0], [])   # nor a hiccup at the start

    def test_lost_reports_begin_it_and_a_clean_minute_ends_it(self):
        loss = adaptive.LineLoss()
        changes, now, nonce = feed(loss, 2, 900, lost=range(50, 900, 10))
        self.assertEqual([c[:2] for c in changes], [(2, 1)])
        self.assertLess(changes[0][2], 400)                      # within some 13 s at 10 % lost
        self.assertEqual((loss.told(2, now), loss.told(1, now)), (loss.CARRY, None))
        changes, end, _ = feed(loss, 2, 3000, start=900, now=now, nonce=nonce)
        self.assertEqual([c[:2] for c in changes], [(2, 0)])
        self.assertEqual(loss.on, set())
        off = loss.said_off[2]
        self.assertTrue(now + 50 < off - loss.SAY_OFF_S < now + 80, off - now)
        self.assertEqual((loss.told(2, off - .1), loss.told(2, off + .1)), (1, None))   # said again for a while, then nothing

    def test_the_way_to_the_player_shows_in_the_pings_alone(self):
        changes, _, _ = feed(adaptive.LineLoss(), 2, 900, pings=range(100, 900, 10))
        self.assertEqual([c[:2] for c in changes], [(2, 1)])
        self.assertEqual(changes[0][3], 0)                       # not one report lost

    def test_a_pc_that_stands_still_has_no_losing_line(self):
        """Its pings are answered late, all together, and in order: none is overtaken."""
        loss = adaptive.LineLoss()
        for nonce in range(1, 41):
            loss.expired(2, nonce, 6.0)                          # five seconds old, no newer one has an answer yet
        for nonce in range(41, 60):
            loss.pong(2, nonce, 8.0)
        self.assertEqual(loss.look(9.0), [])


def game(on, loss=0.0, one_line=False, ticks=1500, seed=3, jitter=0.0):
    """A whole game of two made-up players on the relay's own code: (its simulation, its result, packets and bytes to each)."""
    got = {1: [0, 0], 2: [0, 0]}
    sent = {1: [0, 0], 2: [0, 0]}
    plain_egress, plain_pop, plain_lost = soak.RelayMeshSoak.client_egress, soak.RelayMeshSoak._pop_egress, soak.RelayMeshSoak._hop_lost

    def egress(self, client, port, dest, data, now):
        sent[client.slot][0] += 1
        sent[client.slot][1] += len(data)
        return plain_egress(self, client, port, dest, data, now)

    def pop(self, region, dest, packet, now):
        slot = self._slot_for_pub_ip(dest[0])
        got[slot][0] += 1
        got[slot][1] += len(packet)
        return plain_pop(self, region, dest, packet, now)

    def lost(self, now, slot=None, **kw):
        return False if one_line and slot != 2 else plain_lost(self, now, slot=slot, **kw)
    patches = [mock.patch.object(soak.RelayMeshSoak, 'client_egress', egress), mock.patch.object(soak.RelayMeshSoak, '_pop_egress', pop),
               mock.patch.object(soak.RelayMeshSoak, '_hop_lost', lost)]
    if not on:
        patches.append(mock.patch.object(adaptive.LineLoss, 'look', lambda self, now: []))
    for patch in patches:
        patch.start()
    try:
        sim = soak.RelayMeshSoak(soak.SoakConfig(name='line', peers=(soak.PeerSpec(1, 'us', 'full_cone', access_ms=75.0),
                                                                    soak.PeerSpec(2, 'us', 'full_cone', access_ms=75.0)),
                                                 ticks=ticks, kmax=8, tick_hz=30, jitter_ms=jitter, loss=loss, seed=seed, p2p=False,
                                                 horizon_s=300.0))
        result = sim.run()
    finally:
        for patch in patches:
            patch.stop()
    return sim, result, sent, got


class SwitchTests(unittest.TestCase):
    def test_one_word_in_the_environment_of_the_relays_pc_turns_it_off(self):
        for value, off in (('0', True), ('', False)):
            with self.subTest(value=value), tempfile.TemporaryDirectory() as directory:
                with socket.socket(socket.AF_INET, socket.SOCK_DGRAM) as reservation:
                    reservation.bind(('127.0.0.1', 0))
                    port = reservation.getsockname()[1]
                process = subprocess.Popen([sys.executable, str(ROOT/'tools/dev/native_gate_relay.py'), '--port', str(port), '--token', TOKEN,
                                            '--clients', '2', '--ticks', '4', '--lookahead', '8', '--tick-hz', '30', '--adaptive',
                                            '--adaptive-forward', '--permit-part-bytes', '1200', '--report', str(Path(directory)/'report.json')],
                                           stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True,
                                           env={**os.environ, 'X4MP_LOSS_COPIES': value})
                lines = []
                try:
                    while not lines or lines[-1] and 'PERMIT_PART_BYTES over=1200' not in lines[-1]:   # said right after it
                        lines.append(process.stdout.readline())
                finally:
                    process.kill()
                    process.communicate()
                self.assertIn('PERMIT_PART_BYTES', lines[-1], lines)
                self.assertEqual('NATIVE_GATE RELAY LOSS_COPIES off\n' in lines, off, lines)


def seconds(sim, first, last):
    starts = sim.clients[1].starts
    return starts[last] - starts[first]


class GameTests(unittest.TestCase):
    def test_without_loss_not_one_byte_more(self):
        for jitter in (0.0, 60.0):
            with self.subTest(jitter=jitter):
                (_, plain, *before), (sim, result, *after) = game(False, jitter=jitter), game(True, jitter=jitter)
                self.assertTrue(plain.passed and result.passed)
                self.assertEqual(after, before)
                self.assertEqual((sim.barrier.loss.begun, sim.barrier.loss.packets, sim.barrier.loss.bytes), (0, 0, 0))
                self.assertNotIn('line_loss', sim.barrier.summary()['adaptive'])

    def test_a_line_that_loses_ten_percent_waits_less(self):
        (old, plain, *_), (sim, result, *_) = game(False, loss=.10), game(True, loss=.10)
        self.assertTrue(plain.passed and result.passed)
        self.assertEqual((result.desyncs, result.dropped_slots, result.late_inputs), (0, {}, 0))
        self.assertLess(seconds(sim, 800, 1490), .92 * seconds(old, 800, 1490))
        row = sim.barrier.summary()['adaptive']['line_loss']
        self.assertEqual((row['on'], row['begun']), ([1, 2], 2))

    def test_the_friend_with_a_good_line_hears_no_copy_of_it(self):
        """Player 2's line loses, player 1's does not: 1 sends as before and gets, a step, what it gets without the cure at most."""
        (_, _, sent, got), (sim, result, sent_on, got_on) = game(False, loss=.10, one_line=True), game(True, loss=.10, one_line=True)
        self.assertTrue(result.passed)
        self.assertEqual(sim.barrier.loss.on, {2})
        self.assertIn(2, sim.barrier.loss.carries)
        self.assertEqual((sim.clients[1].carry, sim.clients[2].carry), (1, adaptive.LineLoss.CARRY))
        self.assertLessEqual(got_on[1][0], got[1][0] * 1.02)
        self.assertLessEqual(sent_on[1][0], sent[1][0] * 1.02)

    def test_a_client_of_an_older_release_still_gets_the_relays_copies(self):
        """It passes over NGCARRY; the relay's half helps it all the same, and the game is in step."""
        plain = soak.MeshClient.deliver_report_port

        def older(self, data, now):
            return None if data.startswith(b'NGCARRY|') else plain(self, data, now)
        with mock.patch.object(soak.MeshClient, 'deliver_report_port', older):
            sim, result, _, _ = game(True, loss=.10)
        self.assertTrue(result.passed)
        self.assertEqual(sim.barrier.loss.carries, set())
        self.assertGreater(sim.barrier.loss.packets, 100)


if __name__ == '__main__':
    unittest.main()
