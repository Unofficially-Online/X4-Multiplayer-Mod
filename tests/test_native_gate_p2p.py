"""Peer-to-peer input paths, the relay's part (tools/dev/native_gate_p2p.py, native_gate_adaptive.py): the rendezvous, the
best-path delay rule, the fallback when a direct path goes quiet, refused hellos and reports, the status row, the CLI and the
test proxy (no game)."""
from pathlib import Path
import socket
import struct
import subprocess
import sys
import tempfile
import time
import unittest

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT/'tools/dev'))
import native_gate_adaptive as adaptive  # noqa: E402
import native_gate_p2p as p2p  # noqa: E402
sys.path.insert(0, str(ROOT/'tests'))
import test_native_gate_adaptive as at  # noqa: E402

TOKEN = 'a'*32
LAN = p2p.ip_value('192.168.1.20')


def state(slot, tick, clients=3):
    game = struct.pack('>d', 20+tick/30).hex()
    return '|'.join(['NGSTATE', '5', TOKEN, str(slot), str(tick), game, game, 'b'*64, str(clients), '0', '']).encode()


def report_address(slot, ip='127.0.0.1'):
    return (ip, 10000+slot)


def p2p_address(slot, ip='127.0.0.1'):
    return (ip, 20000+slot)


def hello(slot, lan_ip=LAN, lan_port=20000):
    return f'NGP2PHELLO|5|{TOKEN}|{slot}|{lan_ip}|{lan_port+slot}'.encode()


def rtt(slot, peers, counters=(0, 0, 0, 0, 0)):
    """NGP2PRTT with (peer, rtt_us, held_us, direct) rows."""
    head = [f'NGP2PRTT|5|{TOKEN}|{slot}'] + [str(c) for c in counters] + [str(len(peers))]
    return '|'.join(head + [f'{p},{r},{h},{d}' for p, r, h, d in peers]).encode()


def barrier(clients=3, ip='127.0.0.1', **kw):
    b = adaptive.AdaptiveBarrier(TOKEN, clients=clients, kmax=8, tick_hz=20, forward=True, p2p=True, remote=ip != '127.0.0.1', **kw)
    for s in range(1, clients+1):
        b.receive(state(s, 0, clients), report_address(s, ip), 0.0)
    return b


def table(datagram):
    """NGP2PADDR's entries: slot -> ((ip, port), (ip, port) or None)."""
    f = datagram.decode().split('|')
    assert f[0] == 'NGP2PADDR' and f[1] == '5' and f[2] == TOKEN and int(f[4]) == len(f)-5, datagram
    out = {}
    for item in f[5:]:
        s, a, b, c, d = (int(v) for v in item.split(','))
        out[s] = ((p2p.ip_text(a), b), (p2p.ip_text(c), d) if c else None)
    return int(f[3]), out


class Rendezvous(unittest.TestCase):
    def test_a_hello_is_answered_and_every_client_hears_of_a_new_one(self):
        b = barrier()
        out = b.receive(hello(2), p2p_address(2), 0.1)
        self.assertEqual([to for to, _ in out], [report_address(1), report_address(2), report_address(3)])
        self.assertEqual(table(out[0][1]), (1, {}))           # slot 1 said no hello: no pair with it yet
        self.assertEqual(table(out[1][1]), (2, {}))           # never its own candidates
        out = b.receive(hello(3), p2p_address(3), 0.2)
        self.assertEqual(table(out[1][1]), (2, {3: (p2p_address(3), ('192.168.1.20', 20003))}))
        self.assertEqual(table(out[2][1]), (3, {2: (p2p_address(2), ('192.168.1.20', 20002))}))
        # the same hello again: only its sender is answered (it may not have heard)
        out = b.receive(hello(3), p2p_address(3), 0.3)
        self.assertEqual([to for to, _ in out], [report_address(3)])
        self.assertEqual(table(out[0][1]), (3, {2: (p2p_address(2), ('192.168.1.20', 20002))}))

    def test_refused_hellos(self):
        b = barrier(ip='10.0.0.5')
        for data, source in ((hello(2), ('10.0.0.6', 20002)),                       # not the IP of slot 2's reports
                             (hello(2).replace(TOKEN.encode(), b'b'*32), ('10.0.0.5', 20002)),   # wrong token
                             (hello(9), ('10.0.0.5', 20009)),                       # no such slot
                             (f'NGP2PHELLO|5|{TOKEN}|2|01|5'.encode(), ('10.0.0.5', 20002)),   # not canonical
                             (f'NGP2PHELLO|5|{TOKEN}|2|1|70000'.encode(), ('10.0.0.5', 20002))):   # no port
            self.assertEqual(b.receive(data, source, 0.1), [])
        self.assertEqual(b.p2p.seen, {})
        self.assertEqual(b.p2p.refused, 4)                 # the wrong token never reaches the book

    def test_loopback_candidates_only_for_loopback_clients(self):
        b = barrier(ip='10.0.0.5')
        b.peers[1] = ('127.0.0.1', 10001)                   # the host: its relay on its own PC
        b.receive(f'NGP2PHELLO|5|{TOKEN}|1|0|0'.encode(), ('127.0.0.1', 20001), 0.1)
        out = b.receive(hello(2, p2p.ip_value('10.0.0.5')), ('10.0.0.5', 20002), 0.2)
        rows = dict(table(d) for _, d in out)
        self.assertEqual(rows[2], {})                       # the host's loopback address is no use to slot 2
        self.assertEqual(rows[1], {})                       # so the host gets none of slot 2's either (one-sided)
        b.receive(hello(3, p2p.ip_value('10.0.0.5')), ('10.0.0.5', 20003), 0.3)
        out = b.receive(hello(2, p2p.ip_value('10.0.0.5')), ('10.0.0.5', 20002), 0.4)
        self.assertEqual(table(out[0][1]), (2, {3: (('10.0.0.5', 20003),
                                                    None)}))   # the LAN candidate equal to the seen one is not repeated

    def test_dropped_and_replay_sessions_get_no_candidates(self):
        b = barrier()
        b.dropped[3] = 5
        self.assertEqual(b.receive(hello(3), p2p_address(3), 0.1), [])
        out = b.receive(hello(2), p2p_address(2), 0.2)
        self.assertEqual([to for to, _ in out], [report_address(1), report_address(2)])
        plain = adaptive.AdaptiveBarrier(TOKEN, clients=2, kmax=8, forward=True)
        self.assertEqual(plain.receive(hello(2), p2p_address(2), 0.1), [])
        with self.assertRaises(ValueError):
            adaptive.AdaptiveBarrier(TOKEN, clients=2, kmax=8, p2p=True)   # needs forwarding


class BestPath(unittest.TestCase):
    def measured(self, b, rtts):
        for s, ms in rtts.items():
            for k in range(8):
                b.rtt.add(s, k*0.1, ms)

    def test_the_owners_game_pair_falls_to_the_direct_path(self):
        b = barrier()
        self.measured(b, {1: 0.4, 2: 179.0, 3: 114.0})
        self.assertAlmostEqual(b.pair_trip(), (179+114)/2)          # without direct samples: through the relay
        for k in range(5):
            b.receive(rtt(2, [(3, 80000, 0, 1)]), report_address(2), 1.0+k*0.5)
        b.p2p_now = 3.0
        paths = b.pair_paths()
        self.assertAlmostEqual(paths[(2, 3)], 40.0)                  # half the direct round trip
        self.assertAlmostEqual(paths[(1, 2)], (0.4+179)/2)           # the host pairs stay
        self.assertAlmostEqual(b.pair_trip(), (0.4+179)/2)           # now the slowest pair is client 2 and the host
        self.assertAlmostEqual(b.pair_paths(relayed_only=True)[(2, 3)], (179+114)/2)

    def test_a_longer_direct_path_is_not_taken(self):
        b = barrier()
        self.measured(b, {1: 0.4, 2: 60.0, 3: 60.0})
        for k in range(5):
            b.receive(rtt(3, [(2, 200000, 0, 1)]), report_address(3), 1.0+k*0.5)
        b.p2p_now = 3.0
        self.assertAlmostEqual(b.pair_paths()[(2, 3)], 60.0)

    def test_held_time_and_the_delay_rule_window(self):
        b = barrier()
        self.measured(b, {1: 0.4, 2: 179.0, 3: 114.0})
        for k in range(5):   # 100 ms measured, 40 of them possibly waiting for a frame: net 60..100
            b.receive(rtt(2, [(3, 100000, 40000, 1)]), report_address(2), 1.0+k*0.5)
        b.p2p_now = 3.0
        self.assertAlmostEqual(b.pair_paths(which='lower')[(2, 3)], 30.0)
        self.assertAlmostEqual(b.pair_paths(which='mid')[(2, 3)], 40.0)
        self.assertIsNone(b.p2p.direct_ms(2, 3, 2.5, 'mid', .9, 3.0))   # fewer than SAMPLES_MIN in the window

    def test_fallback_when_the_direct_path_goes_quiet(self):
        b = barrier()
        self.measured(b, {1: 0.4, 2: 179.0, 3: 114.0})
        for k in range(5):
            b.receive(rtt(2, [(3, 80000, 0, 1)]), report_address(2), 1.0+k*0.5)
        b.p2p_now = 3.0+p2p.FRESH_S-0.01
        self.assertAlmostEqual(b.pair_paths()[(2, 3)], 40.0)
        b.p2p_now = 3.0+p2p.FRESH_S+0.01                              # no new direct round trip: through the relay again
        self.assertAlmostEqual(b.pair_paths()[(2, 3)], (179+114)/2)
        b.receive(rtt(2, [(3, 0, 0, 0)]), report_address(2), 7.0)    # a report without a sample changes nothing
        self.assertAlmostEqual(b.pair_paths()[(2, 3)], (179+114)/2)

    def test_refused_reports(self):
        b = barrier()
        for data, source in ((rtt(2, [(3, 80000, 0, 1)]), p2p_address(2)),       # not from the report address
                             (rtt(2, [(3, 80000, 0, 1)]).replace(b'|1|3,', b'|2|3,'), report_address(2)),   # wrong count
                             (rtt(9, [(3, 80000, 0, 1)]), report_address(2))):
            b.receive(data, source, 1.0)
        self.assertEqual(dict(b.p2p.samples), {})
        self.assertEqual(b.p2p.refused, 3)
        b.receive(rtt(2, [(2, 80000, 0, 1), (7, 80000, 0, 1), (3, 'x', 0, 1)]), report_address(2), 1.0)   # rows refused one by one
        self.assertEqual(dict(b.p2p.samples), {})


class Rows(unittest.TestCase):
    def test_the_whole_status_row(self):
        b = barrier()
        for s, ms in {1: 0.4, 2: 179.0, 3: 114.0}.items():
            for k in range(8):
                b.rtt.add(s, 50.0+k*0.1, ms)
        for k in range(5):
            b.receive(rtt(2, [(3, 80000, 0, 1)], (40, 2, 0, 1, 100)), report_address(2), 55.0+k*0.5)
        b.receive(rtt(3, [(2, 80000, 0, 1)], (38, 3, 0, 0, 98)), report_address(3), 57.0)
        text, direct = b.p2p.row(57.5, b.active(), b.pair_paths(47.5, relayed_only=True))
        self.assertEqual(text, 'NATIVE_GATE P2P pairs=1/3 1-2=-/89.7 1-3=-/57.2 2-3=40.0/146.5 first=78/5 mismatched=0 '
                               'refused=1 sent=198 hellos=0')
        self.assertEqual(direct, 1)
        self.assertEqual(b.p2p.due_row(57.5, b.active(), {}) is not None, True)
        self.assertIsNone(b.p2p.due_row(58.0, b.active(), {}))                    # nothing changed, not ROW_S yet
        self.assertIsNotNone(b.p2p.due_row(57.5+p2p.ROW_S, b.active(), {}))
        summary = b.adaptive_summary()['p2p']
        self.assertEqual((summary['direct_pairs'], summary['clients'][2]['direct'], summary['test_pairs']), (1, [3], None))


class Cli(unittest.TestCase):
    def run_relay(self, *args):
        with tempfile.TemporaryDirectory() as folder:
            return subprocess.run([sys.executable, str(ROOT/'tools/dev/native_gate_relay.py'), '--token', TOKEN, '--clients', '3',
                                   '--ticks', '1', '--port', '0', '--report', str(Path(folder)/'r.json'), *args],
                                  capture_output=True, text=True, timeout=60)

    def test_options_are_checked(self):
        for args, why in ((['--lookahead', '8', '--adaptive', '--adaptive-p2p'], 'needs --adaptive-forward'),
                          (['--lookahead', '8', '--adaptive', '--adaptive-forward', '--p2p-pair-ms', '2-3=80'], 'need --adaptive-p2p'),
                          (['--lookahead', '8', '--adaptive', '--adaptive-forward', '--adaptive-p2p', '--p2p-pair-ms', '2-2=80'], 'I-J=MS'),
                          (['--lookahead', '8', '--adaptive', '--adaptive-forward', '--adaptive-p2p', '--p2p-cut-at-s', '5'],
                           'needs --p2p-pair-ms'),
                          (['--lookahead', '8', '--adaptive', '--adaptive-forward', '--adaptive-p2p', '--p2p-relay-cut', '2@5'],
                           'needs --p2p-pair-ms'),
                          (['--lookahead', '8', '--adaptive', '--adaptive-forward', '--adaptive-p2p', '--p2p-pair-ms', '2-3=80',
                            '--p2p-relay-cut', '4@5'], 'SLOT@S')):
            r = self.run_relay(*args)
            self.assertNotEqual(r.returncode, 0)
            self.assertIn(why, r.stderr)

    def test_pairs_parse(self):
        self.assertEqual(p2p.parse_pairs('3-2=80, 1-2=0', 3), {(2, 3): 80.0, (1, 2): 0.0})
        for bad in ('2-3', '2-4=80', '2-3=-1', '2-3=2001', 'x-3=5'):
            with self.assertRaises(ValueError):
                p2p.parse_pairs(bad, 3)


class Proxy(unittest.TestCase):
    def test_the_emulated_direct_link_delays_and_cuts(self):
        b = barrier(p2p_pairs={(2, 3): 80.0})
        proxy = b.p2p.proxy = p2p.PairProxy(b.p2p.pairs)
        proxy.start()
        ends = {s: socket.socket(socket.AF_INET, socket.SOCK_DGRAM) for s in (2, 3)}
        try:
            for s, sock in ends.items():
                sock.bind(('127.0.0.1', 0))
                sock.settimeout(2.0)
                b.receive(hello(s), sock.getsockname(), 0.1)
            out = b.receive(hello(2), ends[2].getsockname(), 0.2)
            _, rows = table(out[0][1])
            stand_for_3 = rows[3][0]                       # client 2 sees client 3 at the proxy's stand-in, nothing else
            self.assertEqual(rows[3][1], None)
            out = b.receive(hello(3), ends[3].getsockname(), 0.3)
            _, rows = table(out[0][1])
            stand_for_2 = rows[2][0]
            self.assertEqual(table(b.p2p.addresses(1, report_address(1), b.active(), b.peers))[1], {})   # the host: none
            sent = time.monotonic()
            ends[2].sendto(b'NGP2PPING', stand_for_3)
            data, source = ends[3].recvfrom(100)
            took = time.monotonic()-sent
            self.assertEqual((data, source), (b'NGP2PPING', stand_for_2))
            self.assertGreaterEqual(took, 0.035)
            self.assertLess(took, 0.5)
            other = socket.socket(socket.AF_INET, socket.SOCK_DGRAM)
            other.bind(('127.0.0.1', 0))
            other.sendto(b'spoof', stand_for_3)             # not client 2's P2P address: dropped
            proxy.cut()
            ends[2].sendto(b'late', stand_for_3)
            ends[3].settimeout(0.3)
            with self.assertRaises(socket.timeout):
                ends[3].recvfrom(100)
            proxy.restore()
            ends[2].sendto(b'back', stand_for_3)
            ends[3].settimeout(2.0)
            self.assertEqual(ends[3].recvfrom(100), (b'back', stand_for_2))
            other.close()
        finally:
            proxy.stop()
            for sock in ends.values():
                sock.close()


class Launcher(unittest.TestCase):
    def test_the_switch_needs_forwarding_and_names_the_test_links(self):
        sys.path.insert(0, str(ROOT/'src'))
        from lockstep.launcher import session
        self.assertFalse(session.p2p_switch({}))
        self.assertFalse(session.p2p_switch({'X4LS_P2P': '1', 'X4LS_ADAPTIVE_FORWARD': '0'}))
        self.assertTrue(session.p2p_switch({'X4LS_P2P': '1'}))
        self.assertEqual(session.p2p_relay_args({}), [])
        self.assertEqual(session.p2p_relay_args({'X4LS_P2P': '1', 'X4LS_P2P_PAIR_MS': '2-3=80', 'X4LS_P2P_CUT_AT_S': '420'}),
                         ['--adaptive-p2p', '--p2p-pair-ms', '2-3=80', '--p2p-cut-at-s', '420'])
        self.assertEqual(session.p2p_relay_args({'X4LS_P2P': '1', 'X4LS_P2P_PAIR_MS': '2-3=80', 'X4LS_P2P_RELAY_CUT': '2@300'}),
                         ['--adaptive-p2p', '--p2p-pair-ms', '2-3=80', '--p2p-relay-cut', '2@300'])
        sys.path.insert(0, str(ROOT/'tools/dev'))
        import native_gate_relay as relay
        self.assertEqual(relay.relay_cut_parse('2@300', 3), (2, 300.0))
        for bad in ('2', '0@5', '4@5', '2@0', '2@x', '@5'):
            self.assertIsNone(relay.relay_cut_parse(bad, 3), bad)


class Harvest(unittest.TestCase):
    """The known limit closed (main 18 Dec): before the relay drops a silent slot it asks the others for the direct
    copies of it they hold (NGP2PHAVE), forwards their union as its own copies and drops the slot past the newest one,
    so a client that ran ahead on a direct copy agrees with the permits (no 114)."""

    def session(self, p2p_on=True, hellos=(1, 2, 3)):
        b, _, now = at.measured_barrier(clients=3, kmax=2, stall_report_ms=100, stall_drop_ms=15000, forward=True,
                                        hello=True, p2p=p2p_on)
        for s in hellos if p2p_on else ():
            b.receive(hello(s), p2p_address(s), now)
        for tick in range(1, 4):
            for s in (1, 2, 3):
                b.receive(at.state(s, tick, clients=3, epoch=1, blob='0a'), at.address(s), now)
        for tick in range(4, 7):   # slot 2's link to the relay is gone from tick 4 on; its direct copies still go
            for s in (1, 3):
                b.receive(at.state(s, tick, clients=3, epoch=1, blob='0a'), at.address(s), now)
        b.poll(now)
        return b, now

    def had(self, b, slot, count, index, blob, now, s=2, start=4):
        return b.receive(f'NGP2PHAD|5|{TOKEN}|{slot}|{s}|{start}|{count}|{index}|{blob}'.encode(), at.address(slot), now)

    def permits(self, out, source):
        """(slot, mask, slot 2's blob) of every NGGO in out whose inputs are those of proposal tick source."""
        rows = [p.split('|') for _, p in at.kinds(out, 'NGGO')]
        return sorted({(int(f[3]), f[8][:2], f[10]) for f in rows if f[5] == str(source)})

    def test_the_union_is_forwarded_and_the_slot_dropped_past_it(self):
        b, now = self.session()
        out = b.poll(now+16)
        self.assertEqual(at.kinds(out, 'NGP2PHAVE'), [(1, f'NGP2PHAVE|5|{TOKEN}|1|2|4'), (3, f'NGP2PHAVE|5|{TOKEN}|3|2|4')])
        self.assertEqual(b.dropped, {})                                # asked first: no drop yet
        for index, blob in enumerate(('aa', 'bb')):
            self.had(b, 1, 2, index, blob, now+16.05)
        for index, blob in enumerate(('aa', 'bb', 'cc')):              # client 3 ran one tick further on a direct copy
            self.had(b, 3, 3, index, blob, now+16.05)
        out = b.poll(now+16.1)
        self.assertEqual(b.dropped, {2: 7})
        self.assertEqual(sorted(at.kinds(out, 'NGFWD')),
                         sorted((c, f'NGFWD|5|{TOKEN}|{c}|2|{t}|{x}') for c in (1, 3) for t, x in ((4, 'aa'), (5, 'bb'), (6, 'cc'))))
        self.assertEqual([b.states[t][2]['blob'] for t in (4, 5, 6)], ['aa', 'bb', 'cc'])
        notices = b.take_notices()
        self.assertTrue([n for n in notices if n.startswith('NATIVE_GATE P2P_HARVEST slot=2 tick=4 copies=3 asked=2 answered=2 differ=0 ')])
        self.assertTrue([n for n in notices if n.startswith('NATIVE_GATE DROP slot=2 tick=7 ') and n.endswith(' harvested=3')])
        out += b.poll(now+16.2)
        self.assertEqual(self.permits(out, 6), [(1, '00', 'cc'), (3, '00', 'cc')])   # what client 3 ran on: confirmed
        out = []
        for s in (1, 3):
            out += b.receive(at.state(s, 7, clients=3, epoch=1, blob='0a'), at.address(s), now+16.3)
        out += b.poll(now+16.4)
        self.assertEqual(self.permits(out, 7), [(1, '02', ''), (3, '02', '')])      # from 7 on: dropped
        self.assertFalse(b.failed)
        self.assertEqual(b.summary()['adaptive']['p2p']['harvests'],
                         [{'slot': 2, 'tick': 4, 'copies': 3, 'asked': [1, 3], 'answered': [1, 3], 'differ': 0}])

    def test_differing_copies_end_the_harvest_before_them(self):
        b, now = self.session()
        b.poll(now+16)
        self.had(b, 1, 2, 0, 'aa', now+16.05)
        self.had(b, 1, 2, 1, 'bb', now+16.05)
        self.had(b, 3, 2, 0, 'aa', now+16.05)
        self.had(b, 3, 2, 1, 'b0', now+16.05)
        b.poll(now+16.1)
        self.assertEqual(b.dropped, {2: 5})   # a client that ran tick 5 on either copy stops 114, as without the harvest
        self.assertTrue([n for n in b.take_notices() if ' copies=1 asked=2 answered=2 differ=1 ' in n])

    def test_a_missing_answer_is_asked_again_and_waited_for_one_drop_bound(self):
        b, now = self.session()
        b.poll(now+16)
        self.had(b, 1, 1, 0, 'aa', now+16.05)
        out = b.poll(now+16.6)
        self.assertEqual(at.kinds(out, 'NGP2PHAVE'), [(3, f'NGP2PHAVE|5|{TOKEN}|3|2|4')])   # only the open one
        b.poll(now+30)
        self.assertEqual(b.dropped, {})
        b.poll(now+31.1)
        self.assertEqual(b.dropped, {2: 5})   # client 1's copy kept; client 3's answer never came
        self.assertEqual(b.harvested[-1]['answered'], [1])

    def test_empty_answers_drop_at_the_stall_tick_and_wrong_answers_are_ignored(self):
        b, now = self.session()
        b.poll(now+16)
        self.had(b, 1, 0, 0, '', now+16.05)
        self.had(b, 2, 1, 0, 'aa', now+16.05)                         # the slot to drop is not asked
        self.had(b, 3, 1, 0, 'aa', now+16.05, start=5)                # another harvest's tick
        self.assertEqual(b.receive(f'NGP2PHAD|5|{TOKEN}|3|2|4|1|0|aa'.encode(), at.address(1), now+16.05), [])  # wrong address
        self.had(b, 3, 1, 1, 'aa', now+16.05)                         # index past its count
        self.had(b, 3, 1, 0, 'xyz', now+16.05)                        # not a blob
        b.poll(now+16.1)
        self.assertEqual(b.dropped, {})
        self.had(b, 3, 0, 0, '', now+16.2)
        b.poll(now+16.3)
        self.assertEqual(b.dropped, {2: 4})

    def test_a_slot_heard_again_is_not_dropped(self):
        b, now = self.session()
        b.poll(now+16)
        b.receive(at.state(2, 4, clients=3, epoch=1, blob='0a'), at.address(2), now+16.05)
        b.poll(now+16.1)
        self.assertEqual((b.dropped, b.harvests), ({}, {}))

    def test_without_p2p_or_hellos_the_drop_is_as_before(self):
        for kw in ({'p2p_on': False}, {'hellos': (2,)}):
            b, now = self.session(**kw)
            out = b.poll(now+16)
            self.assertEqual(at.kinds(out, 'NGP2PHAVE'), [])
            self.assertEqual(b.dropped, {2: 4})


if __name__ == '__main__':
    unittest.main()
