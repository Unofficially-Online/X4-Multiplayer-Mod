"""The bulk lane's relay half (tools/dev/native_gate_bulk_lane.py) with a stand-in barrier: on only when every present slot
said hello, chunks forwarded to the others, NGBLOK only once every present client acknowledged the record, offers of a held
record answered at once, a restarted gate and a slot that missed chunks served from the relay's copy, refusals."""
import hashlib
import os
import select
import socket
import struct
import subprocess
import sys
import tempfile
import time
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
                rid = name(record)
                got = {1: [], 2: []}
                deadline = time.perf_counter()+10
                said = set()
                while time.perf_counter() < deadline and not any(d.startswith(b'NGBLOK') for d in got[2]):
                    for slot, peer in enumerate(peers, 1):
                        if ('hi', slot) not in said or not any(d.startswith(b'NGBLON') for d in got[slot]):
                            peer.sendto(f'NGBLHI|1|{TOKEN}|{slot}|{slot:016x}'.encode(), ('127.0.0.1', port))
                            said.add(('hi', slot))
                    if all(any(d.startswith(b'NGBLON') for d in got[s]) for s in (1, 2)) and 'chunks' not in said:
                        for packet in chunks(2, record):
                            peers[1].sendto(packet, ('127.0.0.1', port))
                        said.add('chunks')
                    if sum(d.startswith(b'NGBLF') for d in got[1]) == 3 and 'ack' not in said:
                        parts = sorted((int(d.split(b'|')[7]), bytes.fromhex(d.split(b'|')[8].decode()))
                                       for d in got[1] if d.startswith(b'NGBLF'))
                        self.assertEqual(b''.join(p for _, p in parts), record)
                        peers[0].sendto(f'NGBLACK|1|{TOKEN}|1|{rid}'.encode(), ('127.0.0.1', port))
                        said.add('ack')
                    for peer in select.select(peers, [], [], .02)[0]:
                        data = peer.recv(8192)
                        if data.startswith(b'NGBL'):
                            got[peers.index(peer)+1].append(data)
                self.assertIn(f'NGBLOK|1|{TOKEN}|2|{rid}'.encode(), got[2], (got, process.stderr.read() if process.poll() else ''))
                self.assertFalse(any(d.startswith(b'NGBLF') for d in got[2]))
            finally:
                for peer in peers:
                    peer.close()
                process.kill()
                out = process.communicate()[0]
            self.assertIn('NATIVE_GATE RELAY BULK_LANE armed', out)
            self.assertIn('NATIVE_GATE RELAY BULK_LANE on slots=1,2', out)


if __name__ == '__main__':
    unittest.main()
