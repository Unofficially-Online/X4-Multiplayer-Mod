"""A permit too large for one packet goes in parts (native_gate_adaptive.py permit_parts, core/net/adaptive/parts_join.rs).

A permit holds every slot's inputs. With 4 and more players it passes the 1,472 bytes one packet carries; a path that drops
fragments then loses it every time it is sent again, and the session stood still for good. Clients and relay here are the
models and the real relay of test_native_gate_adaptive.py; the native client's joining is tested in core/net/tests/test_adaptive.h.
"""
import io
import os
import random
import socket
import subprocess
import sys
import tarfile
import tempfile
import threading
import time
import unittest
import zlib
from pathlib import Path
from unittest import mock

HERE = Path(__file__).resolve().parent
sys.path[:0] = [str(HERE), str(HERE.parent/'tools'/'dev')]
import native_gate_adaptive as adaptive          # noqa: E402
import native_gate_join as join                  # noqa: E402
import test_native_gate_adaptive as model        # noqa: E402

TOKEN, PACKET = model.TOKEN, 1472
RELEASED = 'b40e321afde6fb6dc41e7fe1d72a4bb2aaa60d1f'      # 0.29.0.2: relay and clients without parts


class Joiner:
    """What the client does with parts, for the models: the text of a whole permit, or None while one is missing."""

    def __init__(self):
        self.rows, self.joined = {}, 0

    def take(self, datagram):
        word, version, token, slot, tick, part, parts, total, check, text = datagram.split(b'|', 9)
        assert word == b'NGPART' and len(text) == min(adaptive.PART_TEXT, int(total)-int(part)*adaptive.PART_TEXT)
        row = self.rows.setdefault((int(tick), total, check), {})
        row[int(part)] = text
        if len(row) < int(parts):
            return None
        whole = b''.join(row[i] for i in range(int(parts)))
        del self.rows[(int(tick), total, check)]
        assert len(whole) == int(total) and b'%08x' % zlib.crc32(whole) == check
        self.joined += 1
        return whole


class LossySession(model.AdaptiveSession):
    """A session on a path that loses every datagram larger than one packet; `joins`: the slots whose client joins parts."""

    def __init__(self, joins, blob, **kw):
        super().__init__(**kw)
        self.joins, self.joiners = set(joins), {s: Joiner() for s in self.clients}
        self.lost, self.largest, self.reported = 0, 0, {s: set() for s in self.clients}
        for slot, client in self.clients.items():
            client.proposal = lambda tick, c=client, s=slot: '' if c.schedule.entries and c.schedule.quiet(tick) else blob(s, tick)

    def to_relay(self, slot, packet, now):
        super().to_relay(slot, packet, now)
        if packet.startswith(b'NGSTATE|') and slot in self.joins and (not self.reported[slot] or packet in self.reported[slot]):
            super().to_relay(slot, f'NGPARTON|5|{TOKEN}|{slot}|1'.encode(), now)     # the first report and every resend
        self.reported[slot].add(packet)

    def send(self, out, now):
        kept = []
        for dest, packet in out:
            for datagram in self.barrier.datagrams(dest, packet):
                self.largest = max(self.largest, len(datagram))
                if len(datagram) > PACKET:
                    self.lost += 1
                else:
                    kept.append((dest, datagram))
        super().send(kept, now)

    def run(self, horizon=600.0):
        for slot, client in self.clients.items():      # the model reads whole datagrams: a part is joined as it arrives
            deliver = client.deliver

            def arrive(packet, now, deliver=deliver, joiner=self.joiners[slot]):
                if packet.startswith(b'NGPART|'):
                    packet = joiner.take(packet)
                if packet is not None:
                    deliver(packet, now)
            client.deliver = arrive
        return super().run(horizon)


def stock_and_cells(slot, tick):
    """A flight record alone, and from tick 60 on 8 freed runtime IDs beside it, as every slot sends in a real session."""
    return '02'+'532f'+f'{slot:02x}'*47+('4978'+f'{tick % 256:02x}'*120 if 60 <= tick < 90 else '')


def full(slot, tick):
    return f'{(slot*31+tick) % 256:02x}'*240


class PermitPartsTests(unittest.TestCase):
    def setUp(self):
        patch = mock.patch.object(model, 'items', lambda blob: ())     # these blobs are bytes, not the model's items
        patch.start()
        self.addCleanup(patch.stop)

    def session(self, clients, joins, blob=stock_and_cells, horizon=60.0, **kw):
        kw.setdefault('up', lambda s, now: .075)
        kw.setdefault('down', lambda s, now: .075)
        return LossySession(joins, blob, clients=clients, ticks=200, kmax=8, timeout=30.0, **kw).run(horizon)

    def assert_same_inputs(self, sim, blob, slots=None):
        slots = slots or list(sim.clients)
        first = sim.clients[slots[0]]
        for s in slots:
            self.assertEqual(sim.clients[s].applied, first.applied)
            self.assertEqual(sim.clients[s].sources, first.sources)
        carried = 0
        for tick, blobs in first.applied.items():
            source = first.sources[tick]
            if source is not None:
                carried += 1
                self.assertEqual(list(blobs), [blob(s, source) for s in sim.clients])
        self.assertGreater(carried, 150)

    def test_every_size_comes_back_as_it_was_in_any_order(self):
        rng = random.Random(4)
        head = f'NGGO|5|{TOKEN}|8|4000000000|3999999991|1000000|3999999000:25:30|ff~999.5.120|'.encode()
        for size in (len(head), 1023, 1024, 1025, 1201, 2048, 2049, 3938, 4096):
            packet = head+b'a'*(size-len(head))
            parts = list(adaptive.permit_parts(packet))
            self.assertEqual(len(parts), -(-size//1024))
            self.assertLessEqual(max(map(len, parts)), 1200)
            rng.shuffle(parts)
            joiner = Joiner()
            self.assertEqual([joiner.take(p) for p in parts], [None]*(len(parts)-1)+[packet])
        self.assertRaises(ValueError, adaptive.permit_parts, head+b'a'*4096)
        self.assertRaises(ValueError, adaptive.permit_parts, f'NGSTOP|5|{TOKEN}|1|7|x'.encode())

    def test_the_largest_permit_of_eight_slots_fits_the_parts(self):
        b = adaptive.AdaptiveBarrier(TOKEN, clients=8, kmax=8, tick_hz=30)
        b.schedule.entries.append((4000000000, 25, 30))
        b.states[4000000001] = {s: {'blob': 'f'*480} for s in range(1, 9)}
        b.meta[4000000026] = (4000000001, 1, 0)
        packet = b.packet('NGGO', 8, 4000000026)
        self.assertGreater(len(packet), 3900)
        self.assertLessEqual(len(packet)+16, adaptive.PARTS_MAX*adaptive.PART_TEXT)     # 16: a step-rate entry
        self.assertLessEqual(max(map(len, adaptive.permit_parts(packet))), 1200)

    def test_without_parts_the_session_stands_still_for_good(self):
        """The fault: five players, every flight record and eight IDs in one step."""
        sim = self.session(5, ())
        self.assertLess(sim.barrier.released, 80)
        self.assertGreater(sim.lost, 100)
        self.assertEqual({c.stopped for c in sim.clients.values()}, {'timeout'})
        self.assertEqual(sum('PERMIT_WHOLE' in n for n in sim.notices), 5)       # said once a client

    def test_with_parts_it_plays_on_and_every_input_arrives(self):
        for clients, blob in ((3, full), (5, stock_and_cells), (8, stock_and_cells), (8, full)):
            with self.subTest(clients=clients, blob=blob.__name__):
                sim = self.session(clients, range(1, clients+1), blob)
                self.assertEqual({c.stopped for c in sim.clients.values()}, {'NGSTOP'})
                self.assertEqual((sim.lost, sim.barrier.failed), (0, None))
                self.assertLessEqual(sim.largest, 1200)
                self.assertGreater(min(j.joined for j in sim.joiners.values()), 20)
                self.assertGreater(sim.barrier.parts_sent, sim.barrier.parts_permits)
                self.assert_same_inputs(sim, blob)

    def test_lost_datagrams_and_a_lost_hello_cost_a_resend_only(self):
        for seed in range(4):
            sim = self.session(5, range(1, 6), full, loss=.08, seed=seed, horizon=200.0)
            self.assertEqual({c.stopped for c in sim.clients.values()}, {'NGSTOP'}, seed)
            self.assert_same_inputs(sim, full)

    def test_a_client_that_joins_no_parts_gets_every_permit_whole(self):
        sim = self.session(5, (1, 2, 4, 5))
        self.assertEqual(sim.clients[3].stopped, 'timeout')                        # on this path; elsewhere it plays as before
        self.assertEqual(sim.joiners[3].joined, 0)
        b = adaptive.AdaptiveBarrier(TOKEN, clients=5, kmax=8, tick_hz=30)
        large = f'NGGO|5|{TOKEN}|3|9|5|1|0:4:5|00|'.encode()+b'a'*1500
        b.receive(f'NGPARTON|5|{TOKEN}|2|1'.encode(), model.address(2), 0.0)
        self.assertEqual(b.datagrams(model.address(3), large), (large,))
        self.assertEqual(len(b.datagrams(model.address(2), large)), 2)
        small = large[:1200]
        self.assertEqual(b.datagrams(model.address(2), small), (small,))
        other = b'NGFWD|5|'+b'a'*1500
        self.assertEqual(b.datagrams(model.address(2), other), (other,))
        b.part_over = 0
        self.assertEqual(b.datagrams(model.address(2), large), (large,))

    def test_only_a_well_formed_hello_with_the_token_counts(self):
        b = adaptive.AdaptiveBarrier(TOKEN, clients=2, kmax=8, tick_hz=30)
        for text in (f'NGPARTON|5|{"0"*32}|1|1', f'NGPARTON|4|{TOKEN}|1|1', f'NGPARTON|5|{TOKEN}|3|1', f'NGPARTON|5|{TOKEN}|1|2',
                     f'NGPARTON|5|{TOKEN}|01|1', f'NGPARTON|5|{TOKEN}|1', f'NGPARTON|5|{TOKEN}|1|1|1'):
            self.assertEqual(b.receive(text.encode(), model.address(1), 0.0), [])
            self.assertEqual(b.parts_on, set(), text)

    def test_the_200th_joiner_of_a_session_gets_parts_too(self):
        """Every rejoin comes from a new address: old ones are forgotten, never the players' own."""
        b = adaptive.AdaptiveBarrier(TOKEN, clients=2, kmax=8, tick_hz=30)
        b.receive(model.state(1, 0, blob='', clients=2), model.address(1), 0.0)
        b.receive(f'NGPARTON|5|{TOKEN}|1|1'.encode(), model.address(1), 0.0)
        large = f'NGGO|5|{TOKEN}|2|9|5|1|0:4:5|00|'.encode()+b'a'*1500
        for port in range(20000, 20200):
            b.receive(f'NGPARTON|5|{TOKEN}|2|1'.encode(), ('127.0.0.1', port), 0.0)
            self.assertEqual(len(b.datagrams(('127.0.0.1', port), large)), 2, port)
            self.assertIn(model.address(1), b.parts_on)
            self.assertLessEqual(len(b.parts_on), adaptive.PARTS_ADDRESSES)

    def test_a_joiner_gets_its_catch_up_in_parts(self):
        """The barrier of a game with drop-in slots; the joiner is no peer yet while it catches up."""
        b = join.AdaptiveJoinBarrier(TOKEN, absent=(3,), clients=3, ticks=200, kmax=8, kmin=1, tick_hz=30, stall_drop_ms=15000.0,
                                     join_options={'lead': 4, 'handover_gap': 5, 'handover_lead': 4, 'savers': [1]})
        large = f'NGGO|5|{TOKEN}|3|9|5|1|0:4:5|00|'.encode()+b'a'*1500
        self.assertEqual(b.datagrams(model.address(3), large), (large,))
        self.assertEqual(b.receive(f'NGPARTON|5|{TOKEN}|3|1'.encode(), model.address(3), 0.0), [])
        self.assertNotIn(3, b.peers)
        self.assertEqual(len(b.datagrams(model.address(3), large)), 2)

    def test_released_clients_get_the_bytes_they_got_before(self):
        """A game of 0.29.0.2 on this relay, on a path that carries large datagrams: nothing changes, byte for byte."""
        sent = []
        for over in (0, adaptive.PART_OVER):       # 0: the relay before
            rows = []

            class Listening(LossySession):
                def send(self, out, now, rows=rows):
                    rows.extend((round(now, 6), dest, d) for dest, packet in out for d in self.barrier.datagrams(dest, packet))
                    super().send(out, now)
            with mock.patch.object(adaptive, 'PART_OVER', over), mock.patch.dict(globals(), PACKET=9000):
                sim = Listening((), full, clients=5, ticks=200, kmax=8, timeout=30.0, up=lambda s, now: .075,
                                down=lambda s, now: .075)
                self.assertEqual(sim.barrier.part_over, over)
                sim.run(60.0)
            self.assertEqual({c.stopped for c in sim.clients.values()}, {'NGSTOP'})
            sent.append(rows)
        self.assertGreater(max(len(d) for _, _, d in sent[0]), PACKET)
        self.assertEqual(sent[0], sent[1])


class RelayProcessTests(unittest.TestCase):
    """The relay itself, over sockets, on a path that loses what does not fit one packet (--drop-over)."""

    def play(self, *extra, joins=True, steps=30, seconds=12.0, relay=HERE.parent/'tools'/'dev'/'native_gate_relay.py', lossy=True):
        probe = socket.socket(socket.AF_INET, socket.SOCK_DGRAM)
        probe.bind(('127.0.0.1', 0))
        port = probe.getsockname()[1]
        probe.close()
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        process = subprocess.Popen([sys.executable, '-B', str(relay), '--port', str(port),
                                    '--token', TOKEN, '--clients', '5', '--ticks', str(steps+20), '--hold-seconds', '0',
                                    '--report', str(Path(folder.name)/'report.json'),
                                    # as every session: without it the relay writes its whole report before each answer with inputs
                                    '--input-journal', str(Path(folder.name)/'inputs.jsonl'),
                                    '--adaptive', '--lookahead', '8', '--tick-hz', '30',
                                    *(('--drop-over', str(PACKET)) if lossy else ()), *extra], stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True)
        # Connected UDP sockets get ECONNREFUSED on Linux if the relay has not bound yet.
        # Drain the log throughout the run so it cannot block the relay on a full pipe.
        ready, lines, socks = threading.Event(), [], {}

        def read_output():
            for line in process.stdout:
                lines.append(line)
                if line.strip() == 'NATIVE_GATE RELAY READY':
                    ready.set()

        reader = threading.Thread(target=read_output, daemon=True)
        reader.start()
        try:
            self.assertTrue(ready.wait(10), ''.join(lines)[-2000:])
            for slot in range(1, 6):
                s = socks[slot] = socket.socket(socket.AF_INET, socket.SOCK_DGRAM)
                s.bind(('127.0.0.1', 0))
                s.connect(('127.0.0.1', port))
                s.setblocking(False)
            joiners = {s: Joiner() for s in socks}
            step, held, sent = dict.fromkeys(socks, 0), {s: {} for s in socks}, dict.fromkeys(socks, 0.0)
            told, epoch, end = dict.fromkeys(socks, -1), dict.fromkeys(socks, 0), time.monotonic()+seconds
            while time.monotonic() < end and min(step.values()) < steps:
                for slot, sock in socks.items():
                    again = time.monotonic()-sent[slot] > .1               # as the client: each report once, all again after 100 ms
                    if again or told[slot] != step[slot]:
                        out = [model.state(slot, tick, blob=full(slot, tick), clients=5, epoch=epoch[slot] if tick else 0)
                               for tick in range(max(0, step[slot]-8) if again else step[slot], step[slot]+1)]
                        if joins and again:
                            out.append(f'NGPARTON|5|{TOKEN}|{slot}|1'.encode())
                        for data in out:
                            try:
                                sock.send(data)
                            except ConnectionResetError:
                                pass                                       # the relay is not up yet
                        sent[slot], told[slot] = time.monotonic(), step[slot]
                    while True:
                        try:
                            data = sock.recv(8192)
                        except (BlockingIOError, ConnectionResetError):
                            break
                        self.assertLessEqual(len(data), PACKET if lossy else 9000)
                        if data.startswith(b'NGPING|'):
                            sock.send(f'NGPONG|5|{TOKEN}|{slot}|{data.split(b"|")[4].decode()}|0'.encode())
                        if data.startswith(b'NGPART|'):
                            data = joiners[slot].take(data)
                        if data and data.startswith(b'NGGO|'):
                            fields = data.split(b'|')
                            held[slot][int(fields[4])] = fields
                    while step[slot]+1 in held[slot]:
                        fields = held[slot][step[slot]+1]
                        if fields[5] != b'-':
                            self.assertEqual([f.decode() for f in fields[9:]], [full(s, int(fields[5])) for s in socks])
                        epoch[slot] = int(fields[6])
                        step[slot] += 1
                time.sleep(.001)
            return min(steps, min(step.values())), joiners             # all may be one further already
        finally:
            process.kill()
            process.wait(timeout=5)
            reader.join(timeout=5)
            process.stdout.close()
            self.output = ''.join(lines)
            for s in socks.values():
                s.close()

    def test_large_permits_arrive_in_parts(self):
        steps, joiners = self.play()
        self.assertEqual(steps, 30, self.output[-2000:])
        self.assertGreater(min(j.joined for j in joiners.values()), 20)
        self.assertIn('NATIVE_GATE PERMIT_PARTS first slot=', self.output)
        self.assertNotIn('DROPPED_OVER', self.output)

    def test_nearly_every_permit_as_a_part_of_its_own(self):
        """--permit-part-bytes 100: a live game of two then takes every permit through the client's joining."""
        steps, joiners = self.play('--permit-part-bytes', '100')
        self.assertEqual(steps, 30, self.output[-2000:])
        self.assertGreater(min(j.joined for j in joiners.values()), 20)            # the plan's first permits carry nothing: short

    def test_and_are_lost_for_good_without(self):
        for extra, joins in ((('--permit-part-bytes', '0'), True), ((), False)):
            with self.subTest(extra=extra, joins=joins):
                steps, _ = self.play(*extra, joins=joins, seconds=3.0)
                self.assertLess(steps, 10)
                self.assertIn('NATIVE_GATE RELAY DROPPED_OVER n=1 bytes=', self.output)

    def test_one_word_in_the_environment_turns_them_off(self):
        with mock.patch.dict(os.environ, X4MP_PERMIT_PARTS='0'):
            steps, joiners = self.play(lossy=False)
        self.assertEqual((steps, max(j.joined for j in joiners.values())), (30, 0), self.output[-2000:])
        self.assertIn('NATIVE_GATE RELAY PERMIT_PART_BYTES over=0', self.output)

    def test_a_client_with_parts_plays_on_the_released_relay_as_before(self):
        """A lobby server that is not updated yet: the announcement is ignored, permits come whole, nobody waits or is refused."""
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        files = subprocess.run(['git', '-C', str(HERE.parent), 'archive', '--format=tar', RELEASED, 'tools/dev'], capture_output=True)
        if files.returncode:
            self.skipTest('the released source is not in this checkout')
        with tarfile.open(fileobj=io.BytesIO(files.stdout)) as tar:
            tar.extractall(folder.name, filter='data')
        relay = Path(folder.name)/'tools'/'dev'/'native_gate_relay.py'
        self.assertNotIn('NGPARTON', (relay.parent/'native_gate_adaptive.py').read_text(encoding='utf-8'))
        steps, joiners = self.play(relay=relay, lossy=False)
        self.assertEqual((steps, max(j.joined for j in joiners.values())), (30, 0), self.output[-2000:])
        self.assertNotRegex(self.output, 'failure=(?!none)|Traceback')

    def test_released_clients_play_on_this_relay_as_before(self):
        steps, _ = self.play(joins=False, lossy=False)
        self.assertEqual(steps, 30, self.output[-2000:])
        self.assertNotRegex(self.output, 'failure=(?!none)|Traceback')
        self.assertIn('NATIVE_GATE PERMIT_WHOLE slot=', self.output)


if __name__ == '__main__':
    unittest.main()
