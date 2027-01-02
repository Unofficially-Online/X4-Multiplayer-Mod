"""The bulk lane's relay half (tools/dev/native_gate_bulk_lane.py) with a stand-in barrier: on only when every present slot
said hello, chunks forwarded to the others, NGBLOK only once every present client acknowledged the record, offers of a held
record answered at once, a restarted gate and a slot that missed chunks served from the relay's copy, refusals."""
import hashlib
import os
import random
import select
import socket
import struct
import subprocess
import sys
import tempfile
import time
import types
import unittest
from pathlib import Path

sys.path.insert(0, os.path.join(os.path.dirname(os.path.dirname(os.path.abspath(__file__))), 'tools', 'dev'))
import native_gate_bulk_lane as bl  # noqa: E402

TOKEN = 'a' * 32


class Barrier:
    def __init__(self, slots=(1, 2)):
        self.slots = tuple(slots)
        self.peers = {s: ('127.0.0.1', 40000+s) for s in slots}
        self.dropped = set()

    def active(self, tick=None):
        return tuple(s for s in self.slots if s not in self.dropped)


def name(record):
    return hashlib.sha256(record).hexdigest()[:32]


def chunks(slot, record):
    rid = name(record)
    return [f'NGBL|1|{TOKEN}|{slot}|{rid}|{len(record)}|{i}|{record[i*bl.CHUNK:(i+1)*bl.CHUNK].hex()}'.encode()
            for i in range((len(record)+bl.CHUNK-1)//bl.CHUNK)]


def runs(slot, record, stamp=0):
    """The record as a gate that reads bytes sends it: two chunks a datagram."""
    head = f'NGBR|1|{TOKEN}|{slot}|{name(record)}|{len(record)}|'
    size = bl.RUN*bl.CHUNK
    return [f'{head}{at//bl.CHUNK}|{stamp}|'.encode()+record[at:at+size] for at in range(0, len(record), size)]


class BulkLaneTests(unittest.TestCase):
    def setUp(self):
        self.barrier = Barrier((1, 2, 3))
        self.lane = bl.BulkLane(TOKEN)

    def send(self, slot, text, now=0.0):
        data = text if isinstance(text, bytes) else text.encode()
        return self.lane.receive(data, self.barrier.peers[slot], self.barrier, now)

    def hello(self, slots, nonce='0123456789abcdef'):
        out = []
        for s in slots:
            out += self.send(s, f'NGBLHI|1|{TOKEN}|{s}|{nonce}')
        return out

    def test_on_only_when_every_present_slot_said_hello(self):
        self.assertEqual(self.hello((1, 2)), [])
        self.assertFalse(self.lane.on)
        out = self.hello((3,))
        self.assertTrue(self.lane.on)
        self.assertEqual(out, [(self.barrier.peers[3], f'NGBLON|1|{TOKEN}|3'.encode())])
        self.assertEqual(self.hello((1,)), [(self.barrier.peers[1], f'NGBLON|1|{TOKEN}|1'.encode())])
        # another session's token, another slot's address, a malformed hello: ignored
        lane = bl.BulkLane(TOKEN)
        self.assertEqual(lane.receive(f'NGBLHI|1|{"b"*32}|1|0123456789abcdef'.encode(), self.barrier.peers[1], self.barrier, 0), [])
        self.assertEqual(lane.receive(f'NGBLHI|1|{TOKEN}|1|0123456789abcdef'.encode(), self.barrier.peers[2], self.barrier, 0), [])
        self.assertEqual(lane.receive(f'NGBLHI|1|{TOKEN}|1|0123'.encode(), self.barrier.peers[1], self.barrier, 0), [])
        self.assertEqual(lane.hello, {})
        # nothing of the lane before it is on
        self.assertEqual(lane.receive(chunks(1, b'x' * 600)[0], self.barrier.peers[1], self.barrier, 0), [])

    def test_a_record_crosses_and_is_ok_only_when_everybody_holds_it(self):
        self.hello((1, 2, 3))
        record = bytes(range(256)) * 29 + b'end'   # 7,427 bytes: 15 chunks
        rid = name(record)
        forwarded = {1: {}, 3: {}}
        for packet in chunks(2, record):
            for address, data in self.send(2, packet):
                f = data.decode().split('|')
                self.assertEqual(f[0], 'NGBLF')
                self.assertLessEqual(len(data), bl.DATAGRAM_MAX)
                self.assertEqual((f[3], f[4], f[5], f[6]), (str({v: k for k, v in self.barrier.peers.items()}[address]), '2', rid, str(len(record))))
                forwarded[int(f[3])][int(f[7])] = bytes.fromhex(f[8])
        self.assertEqual(sorted(forwarded), [1, 3])
        for s in (1, 3):
            self.assertEqual(b''.join(forwarded[s][i] for i in range(15)), record)
        self.assertEqual(self.send(1, f'NGBLACK|1|{TOKEN}|1|{rid}'), [])     # slot 3 still lacks it
        out = self.send(3, f'NGBLACK|1|{TOKEN}|3|{rid}')
        self.assertEqual(out, [(self.barrier.peers[2], f'NGBLOK|1|{TOKEN}|2|{rid}'.encode())])
        # a resend after the OK: the OK again, nothing forwarded
        self.assertEqual(self.send(2, chunks(2, record)[0]), [(self.barrier.peers[2], f'NGBLOK|1|{TOKEN}|2|{rid}'.encode())])
        # the same record confirmed again: an offer, answered at once
        self.assertEqual(self.send(2, f'NGBLO|1|{TOKEN}|2|{rid}|{len(record)}'),
                         [(self.barrier.peers[2], f'NGBLOK|1|{TOKEN}|2|{rid}'.encode())])
        # an offer of bytes the relay never had: NGBLNEED
        other = name(b'other')
        self.assertEqual(self.send(2, f'NGBLO|1|{TOKEN}|2|{other}|5'),
                         [(self.barrier.peers[2], f'NGBLNEED|1|{TOKEN}|2|{other}'.encode())])

    def test_a_dropped_slot_is_not_waited_for_and_a_restarted_gate_is_served(self):
        self.hello((1, 2, 3))
        record = b'plan' * 300
        rid = name(record)
        for packet in chunks(1, record):
            self.send(1, packet)
        self.send(2, f'NGBLACK|1|{TOKEN}|2|{rid}')
        self.barrier.dropped.add(3)
        self.assertEqual(self.send(1, f'NGBLO|1|{TOKEN}|1|{rid}|{len(record)}'),
                         [(self.barrier.peers[1], f'NGBLOK|1|{TOKEN}|1|{rid}'.encode())])
        self.barrier.dropped.clear()
        # slot 2's gate restarted (a new nonce): it holds nothing, the relay's copy goes to it at the next sweep
        self.send(2, f'NGBLHI|1|{TOKEN}|2|fedcba9876543210')
        self.send(3, f'NGBLACK|1|{TOKEN}|3|{rid}')
        out = self.lane.due(self.barrier, 10.0)
        self.assertEqual(len(out), 3)
        self.assertTrue(all(a == self.barrier.peers[2] and d.startswith(f'NGBLF|1|{TOKEN}|2|1|{rid}|'.encode()) for a, d in out))
        self.assertEqual(self.send(1, f'NGBLO|1|{TOKEN}|1|{rid}|{len(record)}'), [])
        self.assertEqual(self.send(2, f'NGBLACK|1|{TOKEN}|2|{rid}'),
                         [(self.barrier.peers[1], f'NGBLOK|1|{TOKEN}|1|{rid}'.encode())])
        self.assertEqual(self.lane.due(self.barrier, 20.0), [])

    def test_a_change_of_base_carries_only_the_chunks_that_differ(self):
        """The same plan confirmed again (a new base fingerprint): the offer names the record everybody holds and the chunks
        taken from it; one chunk travels; the others build it from their base."""
        self.hello((1, 2, 3))
        a = bytes(range(256))*29+b'end'
        b = b'X'+a[1:]
        for packet in chunks(2, a):
            self.send(2, packet)
        for s in (1, 3):
            self.send(s, f'NGBLACK|1|{TOKEN}|{s}|{name(a)}')
        n = (len(b)+bl.CHUNK-1)//bl.CHUNK
        bits = bytearray((n+7)//8)
        for i in range(1, n):
            bits[i//8] |= 1 << (i % 8)
        out = self.send(2, f'NGBLO|1|{TOKEN}|2|{name(b)}|{len(b)}|{name(a)}|{bits.hex()}')
        self.assertEqual(sorted(d.decode().split('|')[3] for _, d in out), ['1', '3'])
        self.assertTrue(all(d.startswith(b'NGBLFO|1|') and d.endswith(bits.hex().encode()) for _, d in out))
        out = self.send(2, chunks(2, b)[0])
        self.assertEqual(len(out), 2)
        self.assertEqual(self.lane.records[name(b)].whole, b)
        self.send(1, f'NGBLACK|1|{TOKEN}|1|{name(b)}')
        self.assertEqual(self.send(3, f'NGBLACK|1|{TOKEN}|3|{name(b)}'),
                         [(self.barrier.peers[2], f'NGBLOK|1|{TOKEN}|2|{name(b)}'.encode())])
        # a base the relay does not hold: the whole record, please
        other = name(b'zz')
        self.assertEqual(self.send(2, f'NGBLO|1|{TOKEN}|2|{other}|{len(b)}|{name(b"no")}|{bits.hex()}'),
                         [(self.barrier.peers[2], f'NGBLNEED|1|{TOKEN}|2|{other}'.encode())])
        self.assertEqual(self.send(2, f'NGBLO|1|{TOKEN}|2|{other}|{len(b)}|{name(a)}|00'), [])   # bits of another size

    def test_refusals(self):
        self.hello((1, 2, 3))
        record = b'z' * 1000
        rid = name(record)
        good = chunks(1, record)
        bad = [good[0].replace(b'|1000|', b'|01000|'), good[0][:-2], good[0].upper(), good[0].replace(b'|0|', b'|5|'),
               f'NGBL|1|{TOKEN}|1|{rid}|{bl.RECORD_MAX+1}|0|00'.encode(), b'NGBL|1|' + b'x' * 1300]
        for packet in bad:
            self.assertEqual(self.send(1, packet), [])
        self.assertNotIn(rid, self.lane.records)
        # bytes that are not the named record: dropped whole, the sender sends again
        wrong = [g.replace(b'7a7a', b'7a7b', 1) for g in good]
        for packet in wrong:
            self.send(1, packet)
        self.assertNotIn(rid, self.lane.records)
        self.assertGreater(self.lane.counts['bad'], 0)
        # an ack of a record the relay does not hold changes nothing
        self.assertEqual(self.send(2, f'NGBLACK|1|{TOKEN}|2|{rid}'), [])

    def test_bytes_go_as_they_are_to_who_reads_them(self):
        """An old gate and two new ones in one session: each is written to in the form it reads, whatever the bytes are; a record
        has one name in both. The relay keeps bytes, so a sweep does the same."""
        self.assertEqual(self.send(1, f'NGBLRW|1|{TOKEN}|1'), [(self.barrier.peers[1], f'NGBLRW|1|{TOKEN}|1'.encode())])
        self.hello((1, 2, 3))
        self.assertEqual(self.lane.raw, set())           # a hello of a new gate: it says again what it reads
        for s in (1, 2):
            self.send(s, f'NGBLRW|1|{TOKEN}|{s}')
        record = (b'|\0\r\nNGBL|' + bytes(range(256)))*10   # 2,650 bytes: five whole chunks and 90 bytes
        rid = name(record)
        out = []
        for packet in runs(1, record):
            self.assertLessEqual(len(packet), bl.DATAGRAM_MAX)
            out += self.send(1, packet)
        new = [d for a, d in out if a == self.barrier.peers[2]]
        old = [d for a, d in out if a == self.barrier.peers[3]]
        self.assertEqual((len(new), len(old), len(out)), (3, 6, 9))
        parts = [d.split(b'|', 8) for d in new]
        self.assertEqual([p[:8] for p in parts], [[b'NGBRF', b'1', TOKEN.encode(), b'2', b'1', rid.encode(), b'2650', b'%d' % i]
                                                  for i in (0, 2, 4)])
        self.assertEqual(b''.join(p[8] for p in parts), record)
        self.assertEqual(b''.join(bytes.fromhex(d.decode().split('|')[8]) for d in old), record)
        self.assertEqual([d.split(b'|')[7] for d in old], [b'0', b'1', b'2', b'3', b'4', b'5'])
        self.assertEqual(self.lane.records[rid].whole, record)
        # what slot 3, an old gate, sends as hex goes to the new ones as bytes
        plan = b'plan'*200
        out = [d for packet in chunks(3, plan) for a, d in self.send(3, packet) if a == self.barrier.peers[2]]
        self.assertEqual([d.split(b'|', 8)[0] for d in out], [b'NGBRF']*2)
        self.assertEqual(b''.join(d.split(b'|', 8)[8] for d in out), plan)
        # the sweep of a record both lack: the new gate gets its end, and asks for what it misses; the old one all of it
        out = self.lane.due(self.barrier, 9.0)
        swept = {s: [d for a, d in out if a == self.barrier.peers[s] and rid.encode() in d] for s in (2, 3)}
        self.assertEqual((len(swept[2]), len(swept[3])), (1, 6))
        self.assertEqual(swept[2][0].split(b'|', 8)[7:], [b'4', record[2048:]])
        for i, (index, count, runs_, size) in enumerate(((0, 6, 3, 2650), (1, 1, 1, 512), (1, 3, 2, 1536), (5, 1, 1, 90), (6, 1, 0, 0),
                                                         (0, 0, 0, 0))):
            self.assertEqual(self.send(2, f'NGBLGP|1|{TOKEN}|2|{rid}|{index}|{count}', now=9.05+i/20), [])
            got = self.lane.due(self.barrier, 9.05+i/20)
            self.assertEqual((len(got), sum(len(d.split(b'|', 8)[8]) for _, d in got)), (runs_, size), (index, count))
            self.assertEqual(b''.join(d.split(b'|', 8)[8] for _, d in got), record[index*512:index*512+size])
        self.send(2, f'NGBLGP|1|{TOKEN}|2|{rid}|-1|1', now=9.4)
        self.send(2, f'NGBLGP|1|{TOKEN}|2|{name(b"none")}|0|1', now=9.4)
        self.assertEqual((self.lane.due(self.barrier, 9.4), self.lane.queue, self.lane.queued), ([], [], set()))
        for s in (2, 3):
            out = self.send(s, f'NGBLACK|1|{TOKEN}|{s}|{rid}')
        self.assertEqual(out, [(self.barrier.peers[1], f'NGBLOK|1|{TOKEN}|1|{rid}'.encode())])

    def test_a_lost_datagram_is_asked_for(self):
        """The sender's datagram that never came here: asked for after 0.1 s, later each time; one that never came to a client:
        that one asks (the gate's side: core/net/tests/test_bulk_lane.h). An old gate is asked nothing."""
        self.hello((1, 2, 3))
        for s in (1, 2):
            self.send(s, f'NGBLRW|1|{TOKEN}|{s}')
        record = b'X4PC'+os.urandom(6000)                             # 12 chunks
        rid = name(record)
        packets = runs(1, record)
        for i in (0, 2, 4):
            self.send(1, packets[i], now=50.0)
        self.assertEqual(self.lane.due(self.barrier, 50.09), [])
        asked = [(self.barrier.peers[1], f'NGBLGP|1|{TOKEN}|1|{rid}|{i}|2'.encode()) for i in (2, 6, 10)]
        self.assertEqual(self.lane.due(self.barrier, 50.15), asked)
        self.assertEqual(self.lane.due(self.barrier, 50.30), [])
        self.assertEqual(self.lane.due(self.barrier, 50.40), asked)
        # slot 2 asks for what is not here either: only what is
        self.send(2, f'NGBLGP|1|{TOKEN}|2|{rid}|2|4', now=50.41)
        got = self.lane.due(self.barrier, 50.42)
        self.assertEqual([(a, d.split(b'|', 8)[7:]) for a, d in got], [(self.barrier.peers[2], [b'4', record[2048:3072]])])
        for i in (1, 3, 5):
            self.send(1, packets[i], now=50.5)
        self.assertEqual(self.lane.records[rid].whole, record)
        self.assertEqual(self.lane.due(self.barrier, 50.8), [])
        # a sender of the old kind: nothing it could read
        plan = b'X4PC'+os.urandom(3000)
        self.send(3, chunks(3, plan)[1], now=60.0)
        self.assertEqual([d for _, d in self.lane.due(self.barrier, 60.2) if d.startswith(b'NGBLGP')], [])

    def test_bytes_that_are_not_right_are_refused(self):
        self.hello((1, 2, 3))
        record = os.urandom(1500)
        good = runs(1, record)
        head, body = good[0][:-1024], good[0][-1024:]
        for packet in (head+body[:-1], head+body+b'x', head[:-1], head.replace(b'|1500|', b'|01500|')+body,
                       head.replace(b'|0|0|', b'|3|0|')+body, head.replace(b'|0|0|', b'|0|-1|')+body, good[1]+b'x',
                       head.replace(TOKEN.encode(), b'b'*32)+body, head+body+b'x'*200):
            self.assertEqual(self.send(1, packet), [], packet[:110])
        self.assertEqual(self.lane.records, {})
        self.assertEqual(self.lane.receive(good[0], self.barrier.peers[2], self.barrier, 0.0), [])   # another player's address
        wrong = [good[0], good[1][:-1]+bytes([good[1][-1] ^ 1])]   # not the named record: dropped whole
        for packet in wrong:
            self.send(1, packet)
        self.assertEqual(self.lane.records, {})
        for packet in good:
            self.send(1, packet)
        self.assertEqual(self.lane.records[name(record)].whole, record)

    def goes(self, slot, record, stamp, now):
        """The NGBLGO a run with this stamp brings: (queue, late, most, answer), or None; three of them without the round trips."""
        found = [d.decode().split('|') for a, d in self.send(slot, runs(slot, record, stamp)[0], now) if d.startswith(b'NGBLGO|')]
        self.assertLessEqual(len(found), 1)
        said = tuple(int(x) for x in found[0][4:]) if found else None
        return said if said is None or hasattr(self.barrier, 'rtt') else said[:3]

    def test_a_sender_is_told_how_long_an_input_would_wait(self):
        """The way of a stamped datagram against the shortest of the last while: the clocks of the two PCs need not agree. A line
        that got longer for good is the shortest again after 30 s; the wait on the way to another player counts too."""
        self.hello((1, 2, 3))
        self.assertIsNone(self.goes(1, b'0'*600, 0, 100.0))           # no stamp: nothing asked
        clock = 777000                                                # the sender's milliseconds at the relay's 100.0 s
        self.assertEqual(self.goes(1, b'1'*600, clock, 100.040), (0, 0, 32))
        self.assertEqual(self.goes(1, b'2'*600, clock+1000, 101.040), (0, 0, 32))
        self.assertEqual(self.goes(1, b'3'*600, clock+2000, 102.120), (70, 0, 32))   # 80 ms; it trembles by 5 now
        self.assertEqual(self.goes(1, b'4'*600, clock+3000, 103.030), (0, 0, 32))   # shorter than ever
        line = bl.Line()
        self.assertEqual(line.queue(30.0, 103.0), 0.0)
        for i in range(200):
            way = line.queue(40.0, 104.0+i/100)
        self.assertEqual(round(way, 1), 10.0)
        self.assertEqual(round(line.queue(90.0, 120.0)), 54)                        # 60 longer than 30, and 6.25 for the jump
        self.assertGreater(line.queue(90.0, 134.0), 48)
        self.assertEqual(line.queue(90.0, 136.0), 0.0)                              # so long that it is the line itself

        class Trips:
            samples = {1: [(136.0, 500.0, 500.0)]*9,
                       3: [(130.0+i/10, 40.0, 41.0) for i in range(50)]+[(136.0+i/10, 73.0, 90.0) for i in range(6)]}
        self.barrier.rtt, self.lane.lines, self.lane.trips = Trips, {}, {}
        queue, late, most, answer = self.goes(1, b'9'*600, clock+36500, 136.590)
        self.assertEqual((queue, late, most, answer), (32, 0, 32, 573))   # slot 3: 73 at least, 41 at most; there and back: 500+73
        # two who send share; one who stopped a second ago does not
        self.assertEqual(self.goes(2, b'a'*600, 5, 136.600), (32, 0, 16, 500))   # slot 2 was never pinged here
        self.assertEqual(self.goes(2, b'b'*600, 1405, 138.000)[2], 32)

    def test_an_x4_with_long_steps_is_not_a_full_line(self):
        """It reads its socket once a step: a ping lies there up to a whole one, and its pong names no more than the time since
        the socket was last empty. The gate goes down when the best of four answers is over 10 ms (BLANE_QUEUE_MS)."""
        def said(step, more):
            rnd, samples, drains = random.Random(7), [], [5.0]
            while drains[-1] < 60.0:
                drains.append(drains[-1]+rnd.uniform(0.6, 1.4)*step+(0.2 if rnd.random() < .05 else 0.0))
            barrier = types.SimpleNamespace(rtt=types.SimpleNamespace(samples={3: samples}))
            lane, out, due = bl.BulkLane('t'), [], []
            for i in range(280):
                now = i*0.2                                         # a ping every 200 ms; 150 ms there and back
                there = now+0.075+(more if now > 40.0 else 0.0)
                read = next((d for d in drains if d > there), there) if there > 5.0 else there
                held = read-max(d for d in drains if d <= read-1e-9) if there > 5.0 else 0.0
                due.append((read+0.075, (read+0.075-now-min(held, read+0.075-now))*1000.0, (read+0.075-now)*1000.0))
                samples += [d for d in due if d[0] <= now]
                due = [d for d in due if d[0] > now]
                if now > 41.5:
                    out.append(lane.longer(barrier, 3, now))
            return [min(out[i:i+4]) for i in range(0, len(out)-3, 4)]
        for step in (0.017, 0.045, 0.09, 0.15):
            self.assertLessEqual(max(said(step, 0.0)), 10.0, step)
        for step in (0.017, 0.045, 0.09):
            best = said(step, 0.15)
            self.assertGreater(sum(x > 10.0 for x in best), 0.8*len(best), step)

    def test_a_line_that_trembles_is_not_full(self):
        shaky, full, wait = bl.Line(), bl.Line(), 0.0
        said = []
        for i in range(400):
            said.append(shaky.queue(50.0+(i*7919 % 25), 1+i/30))   # 50 to 74 ms, never twice the same way
            wait = full.queue(50.0+min(i, 60), 1+i/30)               # a queue that grows by 1 ms a step to 60
        best = [min(said[i:i+4]) for i in range(20, 396)]
        self.assertLess(max(best), 5.0)
        self.assertGreater(wait, 55.0)

    def over_a_long_way(self, first):
        """In which tenth of a second a piece and a player's plan go again, and to whom."""
        self.setUp()
        self.lane.is_first = first
        self.hello((1, 2, 3))

        class Trips:
            samples = {2: [(99.9, 40.0, 40.0)], 3: [(99.9, 600.0, 600.0)]}
        self.barrier.rtt = Trips
        piece, plan = b'X4PC'+b'p'*200, b'plan'*50
        for record in (piece, plan):
            self.send(1, chunks(1, record)[0], now=100.0)
        who = {name(piece): [], name(plan): []}
        for tenth in range(1, 60):
            now = 100.0+tenth/10
            Trips.samples = {2: [(now, 40.0, 40.0)], 3: [(now, 600.0, 600.0)]}
            for a, d in self.lane.due(self.barrier, now):
                who[d.decode().split('|')[5]].append((tenth, a[1]-40000))
        return who[name(piece)], who[name(plan)]

    def test_a_long_way_is_waited_for(self):
        """Nobody is sent a piece again while the answer can still be on its way, and each time later: a line that is too small
        would only get fuller. A player's plan goes again as soon as an answer could be here. And the piece everything waits for
        goes again after the same wait each time, but no sooner."""
        piece, plan = self.over_a_long_way(False)
        # 0.7 s for slot 2, 0.1+1.5*0.6 for slot 3; the sweeps come every half second
        self.assertEqual(piece[0], (11, 2))
        self.assertTrue(4 <= len(piece) <= 6, piece)
        self.assertEqual(plan[:2], [(1, 2), (6, 2)])
        self.assertIn((11, 3), plan)
        piece, _ = self.over_a_long_way(True)
        for slot, wait in ((2, 7), (3, 10)):
            at = [0]+[tenth for tenth, t in piece if t == slot]
            self.assertTrue(all(wait <= b-a <= wait+1 for a, b in zip(at, at[1:])), (slot, at))

    def test_a_late_answer_is_told_to_the_sender(self):
        self.hello((1, 2, 3))
        record = b'X4PC'+b'r'*600
        for packet in runs(1, record):
            self.send(1, packet, now=10.0)
        self.send(2, f'NGBLACK|1|{TOKEN}|2|{name(record)}', now=10.1)
        self.lane.due(self.barrier, 10.1)
        self.lane.due(self.barrier, 10.65)
        self.assertEqual(self.goes(1, b'1'*600, 5, 10.66)[1], 0)
        self.lane.due(self.barrier, 11.2)
        self.assertEqual(self.goes(1, b'2'*600, 5, 11.21)[1], 1)     # slot 3 answers nothing
        self.send(3, f'NGBLACK|1|{TOKEN}|3|{name(record)}', now=11.3)
        # who joins now lacks the record too, but was never sent it: nobody's answer is late for that
        self.send(3, f'NGBLHI|1|{TOKEN}|3|{"9"*16}', now=30.0)
        self.lane.records[name(record)].to.discard(3)
        for rid in list(self.lane.records):
            if rid != name(record):
                self.lane.forget(rid)
        self.assertTrue(self.lane.due(self.barrier, 30.1))
        self.assertEqual(self.lane.late, {1: 1})

    def test_a_sweep_waits_for_the_answer_to_a_piece(self):
        """A sector owner's piece is not sent again while its ack can still be on the way; lost, it goes again. A player's
        plan goes with every sweep: with losses it is there sooner."""
        self.hello((1, 2, 3))
        plan = b'plan' * 300
        for packet in chunks(1, plan):
            self.send(1, packet, now=90.0)
        self.assertEqual(len(self.lane.due(self.barrier, 90.1)), 6)
        for s in (2, 3):
            self.send(s, f'NGBLACK|1|{TOKEN}|{s}|{name(plan)}', now=90.2)
        self.lane.counts['pushes'] = 0
        record = b'X4PC' * 300
        for packet in chunks(1, record):
            self.assertEqual(len(self.send(1, packet, now=100.0)), 2)
        self.assertEqual(self.lane.due(self.barrier, 100.4), [])
        self.assertEqual(self.lane.due(self.barrier, 101.0)[0][0], self.barrier.peers[2])
        self.assertEqual(self.lane.counts['pushes'], 6)

    def again(self, first):
        """Three pieces of slot 1 that slot 3 never gets, of 2, 3 and 1 datagrams, for 30 s: when each went there again, and with how
        many datagrams."""
        self.setUp()
        self.lane.is_first = first
        self.hello((1, 2, 3))
        for s in (1, 2, 3):
            self.send(s, f'NGBLRW|1|{TOKEN}|{s}')
        pieces = [struct.pack('<4sIQII', b'X4PC', 1, n, 0, 1)+bytes([n])*size for n, size in ((1, 1500), (2, 2900), (3, 60))]
        went = {name(p): [] for p in pieces}
        for p in pieces:
            for packet in runs(1, p):
                self.send(1, packet, now=100.0)
            self.send(2, f'NGBLACK|1|{TOKEN}|2|{name(p)}', now=100.0)
        for i in range(1, 3000):
            now = 100.0+i/100
            for address, packet in self.lane.due(self.barrier, now):
                self.assertEqual(address, self.barrier.peers[3])
                went[packet.split(b'|')[5].decode()].append(round(now, 1))
        return [went[name(p)] for p in pieces]

    def test_the_piece_everything_waits_for_goes_again_first(self):
        """Once its answer is late it goes again after the same short wait each time, whole from the second time on; the others
        wait longer each time. Without the rule it waits like them."""
        first, second, third = self.again(True)
        self.assertEqual(first[0], 100.7)                                  # its end alone: who has the rest answers
        self.assertEqual(len(first), 1+2*(len(set(first))-1))              # ... and then both datagrams
        self.assertGreater(len(set(first)), 36)                            # every 0.7 to 0.8 s for 30 s
        self.assertLessEqual(max(b-a for a, b in zip(first, first[1:])), 0.9)
        for others in (second, third):
            self.assertLess(len(others), 8)
        before, _, _ = self.again(False)
        self.assertLess(len(before), 8)
        self.assertGreater(max(b-a for a, b in zip(before, before[1:])), 5)

    def test_who_keeps_a_sender_waiting_is_written_down(self):
        """Once a second, of each sender the oldest record somebody lacks for more than 3 s: which, who, how often it went there
        again; and when the last one has it. The counts of this half once a minute."""
        self.hello((1, 2, 3))
        record, other = struct.pack('<4sIQII', b'X4PC', 1, 77, 0, 1)+b'x'*900, b'plan'*300
        for packet in chunks(1, record)+chunks(1, other):
            self.send(1, packet, now=100.0)
        self.send(2, f'NGBLACK|1|{TOKEN}|2|{name(record)}', now=100.1)
        at = 100.0
        while at < 103.9:
            at += 0.1
            self.lane.due(self.barrier, at)
        rows = [n for n in self.lane.take_notices() if 'BULK_WAIT' in n]
        self.assertEqual(len(rows), 1)
        self.assertRegex(rows[0], f' from=1 id={name(record)[:8]} piece=77.0 bytes=924 age_ms=3[0-9]+ missing_here=0 lacks=3 '
                                  r'again=3:[0-9]+:[0-9]+$')
        self.send(3, f'NGBLACK|1|{TOKEN}|3|{name(record)}', now=104.0)
        self.assertRegex(self.lane.take_notices()[-1], ' piece=77.0 bytes=924 age_ms=4000 missing_here=0 lacks=- again=- over=1 last=3$')
        self.lane.receive(f'NGBLACK|1|{TOKEN}|3|{name(other)}'.encode(), ('10.0.0.9', 9), self.barrier, 104.0)
        self.lane.due(self.barrier, 165.0)
        row = [n for n in self.lane.take_notices() if 'BULK_COUNTS' in n]
        self.assertEqual(len(row), 1)
        self.assertIn(' acks=2 ', row[0])
        self.assertIn(' elsewhere=1 ', row[0])

    def test_a_sector_owners_piece_is_forgotten_after_its_use(self):
        """A joiner gets what the others hold, but not every piece of the session: one that everybody has had for a while is
        gone; a player's record of the same age stays."""
        self.hello((1, 2, 3))
        piece, plan = b'X4PC' + b'p' * 1000, b'plan' * 300
        for record in (piece, plan):
            for packet in chunks(1, record):
                self.send(1, packet, now=100.0)
        self.send(2, f'NGBLACK|1|{TOKEN}|2|{name(piece)}', now=100.2)
        for s in (2, 3):
            self.send(s, f'NGBLACK|1|{TOKEN}|{s}|{name(plan)}', now=100.2)
        self.lane.due(self.barrier, 120.0)
        self.assertIn(name(piece), self.lane.records)     # slot 3 lacks it still
        self.send(3, f'NGBLACK|1|{TOKEN}|3|{name(piece)}', now=120.1)
        self.lane.due(self.barrier, 125.0)
        self.assertIn(name(piece), self.lane.records)     # sent to slot 3 five seconds ago: its OK may be lost
        self.lane.due(self.barrier, 131.0)
        self.assertEqual(sorted(self.lane.records), [name(plan)])
        self.assertEqual(self.lane.bytes, len(plan))

    def test_the_store_keeps_records_until_everybody_holds_them(self):
        self.hello((1, 2, 3))
        old_max = bl.STORE_MAX
        bl.STORE_MAX = 3000
        try:
            a, b = b'a' * 2000, b'b' * 2000
            for packet in chunks(1, a):
                self.send(1, packet)
            for packet in chunks(1, b):   # no room: a is not held everywhere yet
                self.send(1, packet)
            self.assertIn(name(a), self.lane.records)
            self.assertNotIn(name(b), self.lane.records)
            self.assertEqual(self.lane.counts['refused'], 4)
            for s in (2, 3):
                self.send(s, f'NGBLACK|1|{TOKEN}|{s}|{name(a)}')
            for packet in chunks(1, b):   # a is everybody's: evicted for b
                self.send(1, packet)
            self.assertEqual(sorted(self.lane.records), [name(b)])
            self.assertEqual(self.lane.counts['evicted'], 1)
        finally:
            bl.STORE_MAX = old_max


class RelayProcessTests(unittest.TestCase):
    """The relay process with --adaptive --bulk-lane and two clients over real UDP: on after both hellos, a record's chunks
    forwarded, the receiver's ack, the sender's NGBLOK; the inputs' own protocol untouched beside it."""

    def test_a_record_through_the_relay(self):
        self.through_the_relay(raw=False)

    def test_a_record_of_bytes_through_the_relay(self):
        self.through_the_relay(raw=True)

    def through_the_relay(self, raw):
        root = Path(__file__).resolve().parents[1]
        with tempfile.TemporaryDirectory() as directory, socket.socket(socket.AF_INET, socket.SOCK_DGRAM) as reservation:
            reservation.bind(('127.0.0.1', 0))
            port = reservation.getsockname()[1]
            reservation.close()
            process = subprocess.Popen([sys.executable, str(root/'tools/dev/native_gate_relay.py'), '--port', str(port),
                                        '--token', TOKEN, '--hold-tick', '99', '--clients', '2', '--ticks', '40',
                                        '--lookahead', '4', '--tick-hz', '30', '--adaptive', '--bulk-lane',
                                        '--report', str(Path(directory)/'report.json')],
                                       stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True)
            peers = []
            try:
                self.assertEqual(process.stdout.readline().strip(), 'NATIVE_GATE RELAY READY')
                for slot in (1, 2):
                    peer = socket.socket(socket.AF_INET, socket.SOCK_DGRAM)
                    peer.bind(('127.0.0.1', 0))
                    peers.append(peer)
                    game = struct.pack('>d', 20.0).hex()
                    peer.sendto('|'.join(['NGSTATE', '5', TOKEN, str(slot), '0', game, game, 'b'*64, '2', '0', '']).encode(),
                                ('127.0.0.1', port))
                record = bytes(range(256))*6
                form, datagrams = (b'NGBRF|', 2) if raw else (b'NGBLF|', 3)
                rid = name(record)
                got = {1: [], 2: []}
                deadline = time.perf_counter()+10
                said = set()
                while time.perf_counter() < deadline and not any(d.startswith(b'NGBLOK') for d in got[2]):
                    for slot, peer in enumerate(peers, 1):
                        if ('hi', slot) not in said or not any(d.startswith(b'NGBLON') for d in got[slot]):
                            peer.sendto(f'NGBLHI|1|{TOKEN}|{slot}|{slot:016x}'.encode(), ('127.0.0.1', port))
                            if raw:
                                peer.sendto(f'NGBLRW|1|{TOKEN}|{slot}'.encode(), ('127.0.0.1', port))
                            said.add(('hi', slot))
                    if all(any(d.startswith(b'NGBLON') for d in got[s]) for s in (1, 2)) and 'chunks' not in said:
                        for packet in runs(2, record, 7) if raw else chunks(2, record):
                            peers[1].sendto(packet, ('127.0.0.1', port))
                        said.add('chunks')
                    if sum(d.startswith(form) for d in got[1]) == datagrams and 'ack' not in said:
                        parts = sorted((int(d.split(b'|')[7]), d.split(b'|', 8)[8] if raw else bytes.fromhex(d.split(b'|')[8].decode()))
                                       for d in got[1] if d.startswith(form))
                        self.assertEqual(b''.join(p for _, p in parts), record)
                        peers[0].sendto(f'NGBLACK|1|{TOKEN}|1|{rid}'.encode(), ('127.0.0.1', port))
                        said.add('ack')
                    for peer in select.select(peers, [], [], .02)[0]:
                        data = peer.recv(8192)
                        if data.startswith((b'NGBL', b'NGBR')):
                            got[peers.index(peer)+1].append(data)
                self.assertIn(f'NGBLOK|1|{TOKEN}|2|{rid}'.encode(), got[2], (got, process.stderr.read() if process.poll() else ''))
                self.assertFalse(any(d.startswith(form) for d in got[2]))
                self.assertEqual(any(d.startswith(b'NGBLGO|') for d in got[2]), raw)
            finally:
                for peer in peers:
                    peer.close()
                process.kill()
                out = process.stdout.read()   # communicate() alone would skip, on Linux, what readline() above took in with its line
                process.communicate()
            self.assertIn('NATIVE_GATE RELAY BULK_LANE armed', out)
            self.assertIn('NATIVE_GATE RELAY BULK_LANE on slots=1,2', out)


if __name__ == '__main__':
    unittest.main()
