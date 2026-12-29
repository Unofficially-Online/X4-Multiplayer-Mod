"""A player whose packets come from an address nobody named (native_gate_relay.Strangers; 27 Dec: a provider that gives every
connection another address of its pool: the host's X4 waited a minute at step 0 and stopped, and the record said nothing).
The relay's own process on this PC and synthetic packets; no X4, no network."""
import contextlib
import os
from pathlib import Path
import select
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
import native_gate_relay as relay  # noqa: E402

TOKEN = 'a'*32
NAMED, POOL, OTHER = ('198.51.100.2', 10002), ('203.0.113.7', 10001), ('203.0.113.99', 10003)


def report(slot, tick, token=TOKEN):
    clock = struct.pack('>d', 20+tick/30).hex()
    return f'NGSTATE|5|{token}|{slot}|{tick}|{clock}|{clock}|{"b"*64}|2|{int(tick > 0)}|'.encode()


def pong(ping, slot=1, token=TOKEN):
    return f'NGPONG|5|{token}|{slot}|{ping.decode().split("|")[4]}|0'.encode()


class GameTests(unittest.TestCase):
    """A game of two against the relay's own process: player 2's address is on the list, player 1's packets come from another."""

    def played(self, answers=True, limit=15.0, **env):
        with tempfile.TemporaryDirectory() as d, contextlib.ExitStack() as stack:
            one, two = (stack.enter_context(contextlib.closing(socket.socket(socket.AF_INET, socket.SOCK_DGRAM))) for _ in range(2))
            one.bind(('127.0.0.1', 0))
            two.bind(('127.0.0.9', 0))
            with socket.socket(socket.AF_INET, socket.SOCK_DGRAM) as free:
                free.bind(('127.0.0.1', 0))
                port = free.getsockname()[1]
            log = Path(d)/'relay.log'
            with log.open('w') as out:
                process = subprocess.Popen([sys.executable, str(ROOT/'tools/dev/native_gate_relay.py'), '--port', str(port), '--token', TOKEN,
                                            '--clients', '2', '--ticks', '3', '--lookahead', '8', '--tick-hz', '30', '--adaptive',
                                            '--allow-from', '127.0.0.9', '--report', str(Path(d)/'r.json')],
                                           stdout=out, stderr=subprocess.STDOUT, env={**os.environ, **env})
            tick, got, end = {1: 0, 2: 0}, {1: [], 2: []}, time.monotonic()+limit
            try:
                while time.monotonic() < end and min(tick.values()) < 3 and process.poll() is None:
                    for slot, sock in ((1, one), (2, two)):
                        with contextlib.suppress(OSError):
                            sock.sendto(report(slot, tick[slot]), ('127.0.0.1', port))
                    for sock in select.select([one, two], [], [], .04)[0]:
                        slot = 1 if sock is one else 2
                        with contextlib.suppress(OSError):
                            data = sock.recv(65536)
                            got[slot].append(data)
                            if data.startswith(b'NGPING|') and (answers or slot == 2):
                                sock.sendto(pong(data, slot), ('127.0.0.1', port))
                            if data.startswith(b'NGGO|5|'):
                                tick[slot] = max(tick[slot], min(3, int(data.split(b'|')[4])+1))
                time.sleep(.3)
            finally:
                process.terminate()
                process.wait(10)
            return tick, got, log.read_text()

    def test_he_plays_once_his_packets_prove_the_token_and_that_he_is_there(self):
        tick, got, rows = self.played()
        self.assertEqual(tick, {1: 3, 2: 3}, rows)
        self.assertIn('NATIVE_GATE RELAY ADMITTED slot=1 by=token kind=NGSTATE addresses=1 ', rows)
        self.assertNotIn('UNKNOWN_ADDRESS', rows)

    def test_who_never_answers_gets_no_step_of_the_game(self):
        """The right token under an address that is not the sender's: only short pings go there, fewer bytes than came."""
        tick, got, rows = self.played(answers=False, limit=3.0)
        self.assertEqual(tick, {1: 0, 2: 0}, rows)
        self.assertEqual({data.split(b'|')[0] for data in got[1]}, {b'NGPING'})
        self.assertLessEqual(len(got[1]), 3.5/relay.Strangers.ASK_S)
        self.assertNotIn('ADMITTED', rows)

    def test_the_list_alone_when_it_is_switched_off(self):
        tick, got, rows = self.played(limit=3.0, X4MP_ADMIT_BY_TOKEN='0')
        self.assertEqual((tick, got[1]), ({1: 0, 2: 0}, []))
        self.assertNotIn('ADMITTED', rows)


class StrangersTests(unittest.TestCase):
    def setUp(self):
        self.s = relay.Strangers(TOKEN, 2, wall=lambda: 0)

    def test_a_stranger_gets_no_answer_and_is_counted(self):
        good = TOKEN.encode()
        wrong = [report(1, 0, 'b'*32), report(1, 0, TOKEN[:-1]), report(1, 0, ''), report(1, 0, TOKEN+'a'), report(3, 0), report(0, 0),
                 b'NGSTATE|5|'+good+b'|01|0|0', b'NGLEAVE|5|'+good+b'|1|0', b'NGCMD|1|'+good+b'|1|0|x', b'NGPONG|5|'+good+b'|1|7|0',
                 b'NGALIVE|5|'+good+b'|1|0', b'NGSTATE|1|'+good+b'|1|0|0', b'NGSTATE|5|'+good, b'NGSTATE|5|'+good+b'|1|0',
                 b'X4MPECHO|1|0123|', b'', b'\xff'*1400, b'|'*500]
        for n, data in enumerate(wrong):
            with self.subTest(data=data[:60]):
                self.assertEqual(self.s.look(data, OTHER if n % 2 else POOL, 1.0, {})[1:], (None, False))
        self.assertEqual(self.s.count(), {'packets': len(wrong), 'addresses': 2, 'silent': 0, 'admitted': 0})

    def test_the_ping_is_answered_from_there_and_by_nobody_else(self):
        data, ping, known = self.s.look(report(1, 0), POOL, 1.0, {})
        self.assertEqual((data, known, ping.split(b'|')[:4]), (None, False, [b'NGPING', b'5', TOKEN.encode(), b'1']))
        self.assertLess(len(ping), len(report(1, 0)))
        for answer, address in ((pong(ping), OTHER), (pong(ping), (POOL[0], 9)), (pong(ping, 2), POOL), (pong(ping, token='b'*32), POOL),
                                (f'NGPONG|5|{TOKEN}|1|12|0'.encode(), POOL)):
            self.assertFalse(self.s.look(answer, address, 1.1, {})[2], answer)
        self.assertEqual(self.s.look(report(1, 0), POOL, 1.1, {})[1], None)    # not one for every packet
        self.assertEqual(self.s.look(report(1, 0), POOL, 1.3, {})[1], ping)    # the first may be lost: the same number again
        self.assertEqual(self.s.look(pong(ping), POOL, 1.4, {}), (None, None, True))
        rows = self.s.take_rows(1.4, -1)
        self.assertEqual(len(rows), 1)
        self.assertNotIn(POOL[0], rows[0])

    def test_a_slot_that_reports_is_not_asked_for_at_another_address(self):
        self.assertEqual(self.s.look(report(1, 5), OTHER, 1.0, {1: POOL}), (None, None, False))
        self.assertIsNotNone(self.s.look(report(1, 5), (POOL[0], 9), 1.0, {1: POOL})[1])

    def test_a_flood_of_addresses_gets_two_pings_a_minute_and_does_not_fill_the_memory(self):
        pings = [self.s.look(report(1, 0), (f'10.0.{n >> 8}.{n & 255}', 1), n/1000, {})[1] for n in range(5000)]
        self.assertEqual(sum(ping is not None for ping in pings), self.s.NEW_ADDRESSES)
        self.assertLessEqual((len(self.s.asked), len(self.s.seen)), (self.s.NEW_ADDRESSES, self.s.ADDRESSES))
        self.assertIsNotNone(self.s.look(report(2, 0), OTHER, 5.0, {})[1])     # the other slot has its own
        self.assertIsNotNone(self.s.look(report(1, 0), OTHER, 70.0, {})[1])

    def test_a_join_request_is_asked_the_same(self):
        ask = f'NGJOIN|1|{TOKEN}|2|{"c"*16}'.encode()
        ping = self.s.look(ask, POOL, 1.0, {})[1]
        self.assertLessEqual(len(ping), len(ask))
        self.assertTrue(self.s.look(pong(ping, 2), POOL, 1.1, {})[2])

    def test_what_was_thrown_away_is_named_once_and_at_the_end(self):
        self.assertEqual(self.s.take_rows(0, -1), [])
        self.s.look(b'x', OTHER, 1.0, {})
        self.assertEqual(self.s.take_rows(1.1, -1), [])
        self.s.look(report(1, 0), POOL, 2.0, {})                               # knows the token, never answers
        self.assertIn('packets=1 addresses=1 silent=0 released=-1 ', self.s.take_rows(6.0, -1)[0])
        self.assertEqual(self.s.take_rows(60.0, 5), [])
        last = self.s.take_rows(61.0, 9, last=True)
        self.assertIn('packets=2 addresses=2 silent=1 released=9 ', last[0])
        self.assertNotIn(POOL[0], last[0])

    def test_sealed_or_switched_off_the_list_alone_counts(self):
        off = relay.Strangers(TOKEN, 2, on=False)
        self.assertEqual(off.look(report(1, 0), POOL, 1.0, {}), (None, None, False))
        self.assertEqual(off.packets, 1)


class AliveTests(unittest.TestCase):
    def test_the_launchers_word_from_another_address_of_the_same_player(self):
        """Its launcher's socket has an address of its own on such a line: 'my X4 lives' counts by the token, nothing is sent
        there. 'It is gone' does not: every player knows the token, and that word drops the slot."""
        b = adaptive.AdaptiveBarrier(TOKEN, clients=2, remote=True)
        s = relay.Strangers(TOKEN, 2, wall=lambda: 0)
        b.peers[1] = POOL

        def said(word, address):
            data = s.look(f'NGALIVE|5|{TOKEN}|1|{word}'.encode(), address, 1.0, b.peers)[0]
            return b.receive(data, address, 1.0) if data else None
        self.assertEqual((said(1, OTHER), 1 in b.alive_at), ([], True))
        self.assertIsNone(said(0, OTHER))
        b.receive(f'NGALIVE|5|{TOKEN}|1|0'.encode(), OTHER, 1.0)
        self.assertNotIn(1, b.left)
        b.receive(f'NGALIVE|5|{TOKEN}|1|0'.encode(), (POOL[0], 7), 1.0)
        self.assertIn(1, b.left)


if __name__ == '__main__':
    unittest.main()
