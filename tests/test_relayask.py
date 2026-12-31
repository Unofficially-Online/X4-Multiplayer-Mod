"""The launcher's question to the relay on X4's own way, and the row behind a stop without a single packet (relayask.py; 31 Dec:
a player's X4 stopped at step 0 seven times, and no report said why). The relay's own process on this PC; no X4, no network."""
import contextlib
import re
import socket
import struct
import subprocess
import sys
import tempfile
import time
import unittest
from pathlib import Path
from types import SimpleNamespace
from unittest import mock

ROOT = Path(__file__).resolve().parents[1]
sys.path[:0] = [str(ROOT/'src'), str(ROOT/'tools/dev')]
from lockstep.launcher import relayask  # noqa: E402

TOKEN = 'ab'*16
STOP = ('[=ERROR=] 7.14 [X4LAN] NATIVE_GATE ADAPTIVE_STOP adaptive kmax=24 epoch=0 k=-1 lag=0 pilot=0 start=0 cursor=0 mask=00 gaps=0 '
        'pings={} ready=0 ahead_max=0 idle=2354 resends=495 stale=0 duplicates=0 forward=0 window=8 final=0 why={} replay=0/0')


def rule(app, action, way, active='TRUE'):
    return f'v2.32|Action={action}|Active={active}|Dir={way}|Protocol=17|App={app}|Name=a name|'


class Relay:
    """native_gate_relay.py for a game of two; allow: the address whose packets it reads."""
    def __init__(self, allow='127.0.0.1'):
        with socket.socket(socket.AF_INET, socket.SOCK_DGRAM) as free:
            free.bind(('127.0.0.1', 0))
            self.port = free.getsockname()[1]
        self.tmp = tempfile.TemporaryDirectory()
        self.process = subprocess.Popen([sys.executable, str(ROOT/'tools/dev/native_gate_relay.py'), '--port', str(self.port), '--token', TOKEN,
                                         '--clients', '2', '--ticks', '3', '--lookahead', '8', '--tick-hz', '30', '--adaptive', '--allow-from', allow,
                                         '--report', str(Path(self.tmp.name)/'r.json')], stdout=subprocess.DEVNULL, stderr=subprocess.STDOUT)

    def close(self):
        self.process.kill()
        self.process.wait()
        self.tmp.cleanup()


class Asked(unittest.TestCase):
    def asker(self, relay, **more):
        asker = relayask.Asker('127.0.0.1', relay.port, TOKEN, {1: 2}, lambda k: True, every=0.1, **more)
        self.addCleanup(asker.stop)
        return asker.start()

    def until(self, what, seconds=15.0):
        end = time.monotonic()+seconds
        while time.monotonic() < end and not what():
            time.sleep(0.02)
        return what()

    def test_the_relay_says_whether_it_has_heard_x4_and_is_asked_no_more_then(self):
        with contextlib.closing(Relay()) as relay, contextlib.closing(socket.socket(socket.AF_INET, socket.SOCK_DGRAM)) as x4:
            asker = self.asker(relay)
            self.assertTrue(self.until(lambda: asker.answers[1] >= 3))
            self.assertEqual(asker.heard[1], 0)
            clock = struct.pack('>d', 20.0).hex()
            x4.sendto(f'NGSTATE|5|{TOKEN}|2|0|{clock}|{clock}|{"b"*64}|2|0|'.encode(), ('127.0.0.1', relay.port))
            self.assertTrue(self.until(lambda: asker.heard[1] == 1))
            self.assertTrue(self.until(lambda: not asker.thread.is_alive()))
            self.assertGreaterEqual(asker.best_ms[1], 1)

    def test_an_address_nobody_named_and_a_wrong_token_get_nothing(self):
        with contextlib.closing(Relay(allow='127.0.0.9')) as relay:
            asker = self.asker(relay)
            self.assertTrue(self.until(lambda: asker.asked[1] >= 15))
            self.assertEqual(asker.answers[1], 0)
        with contextlib.closing(Relay()) as relay, contextlib.closing(socket.socket(socket.AF_INET, socket.SOCK_DGRAM)) as sock:
            sock.settimeout(0.3)
            asked = [relayask.question('cd'*16, 2, 7), relayask.question(TOKEN, 3, 7), relayask.question(TOKEN, 2, 7).rstrip(b'.')[:-1],
                     f'NGASK|5|{TOKEN}|2|7|'.encode()]      # another token, no such slot, a field too few, shorter than its answer
            right = relayask.question(TOKEN, 2, 7)
            for _ in range(50):                             # (until the relay is up)
                sock.sendto(right, ('127.0.0.1', relay.port))
                try:
                    answer = sock.recv(2048)
                    break
                except OSError:
                    time.sleep(0.1)
            self.assertEqual(answer, f'NGSAID|5|{TOKEN}|2|7|0'.encode())
            self.assertLessEqual(len(answer), len(right))
            with contextlib.suppress(OSError):
                while sock.recv(2048):
                    pass
            for data in asked:
                sock.sendto(data, ('127.0.0.1', relay.port))
            with self.assertRaises(OSError):
                sock.recv(2048)

    def test_a_relay_that_never_answers_is_asked_for_a_quarter_of_an_hour(self):
        asker = relayask.Asker('127.0.0.1', 9, TOKEN, {1: 2}, lambda k: True)
        asker.sock = SimpleNamespace(sendto=lambda data, address: None)
        self.assertEqual(sum(asker.ask() for _ in range(300)), relayask.ASKS_MAX)
        self.assertAlmostEqual(relayask.ASKS_MAX*relayask.ASK_EVERY_S, 900)
        self.assertLessEqual(len(asker.sent), 64)
        self.assertEqual(len(relayask.question(TOKEN, 2, 1 << 31)), relayask.ASK_BYTES)

    def test_a_question_that_does_not_get_out_is_not_the_last(self):
        out = []

        def sendto(data, address):
            if len(out) < 2:
                out.append(None)
                raise OSError(10051, 'a network that is gone')
            out.append(data)
        asker = relayask.Asker('192.0.2.7', 9, TOKEN, {1: 2}, lambda k: True)
        asker.sock = SimpleNamespace(sendto=sendto)
        self.assertEqual([asker.ask() for _ in range(5)], [True]*5)
        self.assertEqual((asker.asked[1], asker.unsent, len(out)), (5, 2, 5))
        with mock.patch.object(relayask, 'surroundings', return_value='HERE'):
            self.assertIn('; 2 questions did not get out of this PC. HERE', asker.row(1, '495'))

    def test_not_on_the_relays_own_pc(self):
        self.assertIsNone(relayask.asker_for(SimpleNamespace(alive_to=('127.0.0.1', 47000, TOKEN, {1: 1})), None))
        self.assertIsNone(relayask.asker_for(SimpleNamespace(alive_to=None), None))


class Told(unittest.TestCase):
    def asker(self, answers=0, heard=0, refused=0):
        asker = relayask.Asker('192.0.2.7', 47000, TOKEN, {1: 2}, lambda k: True)
        asker.asked[1], asker.answers[1], asker.best_ms[1], asker.heard[1], asker.refused = 14, answers, 42, heard, refused
        return asker

    def told(self, asker, line):
        rows = []
        with mock.patch.object(relayask, 'surroundings', return_value='HERE'):
            thread = relayask.tell(asker, 1, line, rows.append)
            if thread is not None:
                thread.join(5)
        return rows

    def test_one_row_behind_a_stop_without_a_single_packet(self):
        silent = STOP.format(0, 'relay_silent')
        row, = self.told(self.asker(answers=13), silent)
        self.assertEqual(row, "client 1: no packet of the relay ever reached X4, which sent 495. This launcher asked the relay on the same way 14 "
                              "times: 13 answers (best 42 ms), the relay had not heard X4: X4's packets do not leave this PC, or are lost on the "
                              "way. HERE")
        self.assertIn('the relay had heard X4: its answers do not reach X4', self.told(self.asker(13, heard=1), silent)[0])
        self.assertIn('nor from one that does not know this address), 3 times nobody listened there. HERE',
                      self.told(self.asker(refused=3), silent)[0])
        self.assertEqual(self.told(self.asker(), STOP.format(4, 'relay_silent')), [])     # it was there and went away
        self.assertEqual(self.told(self.asker(), STOP.format(0, '-')), [])
        self.assertEqual(self.told(None, silent), [])

    def test_kinds_and_counts_never_a_name_or_an_address(self):
        entries = [{'ip': '192.0.2.5', 'name': 'Home of Tom', 'description': 'Realtek 8822CE Wireless LAN 802.11ac'},
                   {'ip': '192.0.2.6', 'name': 'Radmin VPN', 'description': 'Famatech Radmin VPN Ethernet Adapter'},
                   {'ip': '192.0.2.7', 'name': 'hiddify-tun0', 'description': 'Meta Tunnel'},
                   {'ip': '192.0.2.8', 'name': 'Ethernet 3', 'description': 'VirtualBox Host-Only Ethernet Adapter'},
                   {'ip': '192.0.2.9', 'name': 'Fortune Ethernet', 'description': 'Intel I225-V'}]
        self.assertEqual([relayask.adapter(entry) for entry in entries], ['wireless', 'VPN', 'VPN', 'virtual', 'cable'])
        rules = [rule(r'D:\Games\X4.EXE', 'Block', 'Out'), rule(r'D:\Games\X4.exe', 'Allow', 'In'), rule(r'D:\Games\X4.exe', 'Block', 'In', 'FALSE'),
                 rule(r'C:\Other\MyX4.exe', 'Block', 'In'), 'v2.32|broken', '']
        asker = self.asker()
        with mock.patch.object(relayask.netifs, 'addresses', return_value=entries), mock.patch.object(relayask, 'way_to', return_value='192.0.2.5'), \
                mock.patch.object(relayask.os, 'name', 'nt'), mock.patch.object(relayask, 'firewall_values', return_value=(rules, ['public'])):
            text, row = relayask.surroundings(('203.0.113.1', 47000)), asker.row(1, '495')
        self.assertEqual(text, "The way there: wireless; adapters up: 2 VPN, 1 cable, 1 virtual, 1 wireless. Windows Firewall's rules for X4.exe: "
                               'block 0 in, 1 out; allow 1 in, 0 out; what goes out is blocked by default (public).')
        # Not one word of a name, a maker, a path, an address or the game's token.
        self.assertTrue(row.endswith(text))
        given = [str(value) for entry in entries for value in entry.values()] + [asker.address[0], TOKEN, 'D:', 'Games', 'Other', 'MyX4', 'a name']
        words = {word for value in given for word in [value, *value.split()] if len(word) > 3} - {'Wireless', 'Adapter'}
        self.assertEqual([word for word in words if word.lower() in row.lower()], [])
        self.assertIsNone(re.search(r'\d+\.\d+\.\d+\.\d+|[A-Za-z]:\\|::', row))
        with mock.patch.object(relayask.netifs, 'addresses', side_effect=OSError), mock.patch.object(relayask.os, 'name', 'posix'):
            self.assertEqual(relayask.surroundings(('203.0.113.1', 47000)), 'The adapters were not read (OSError).')

    def test_windows_firewall_is_only_read(self):
        """The registry here has no call that writes, and opens no key for more than reading."""
        asked = []

        @contextlib.contextmanager
        def open_key(root, path):       # a third argument would ask for more rights
            asked.append(path.rsplit('\\', 1)[1])
            yield path

        def value(key, name):
            if 'Domain' in key:
                raise FileNotFoundError(name)
            return int('Public' in key), 4
        rules = [rule(r'D:\Games\X4.exe', 'Block', 'Out'), rule(r'D:\Games\X4.exe', 'Allow', 'In')]
        registry = SimpleNamespace(HKEY_LOCAL_MACHINE=0, OpenKey=open_key, QueryInfoKey=lambda key: (0, len(rules), 0),
                                   EnumValue=lambda key, i: ('{a rule}', rules[i], 1), QueryValueEx=value)
        with mock.patch.dict(sys.modules, winreg=registry):
            self.assertEqual(relayask.firewall_values(), (rules, ['public']))
        self.assertEqual(asked, ['FirewallRules', 'StandardProfile', 'PublicProfile', 'DomainProfile'])


if __name__ == '__main__':
    unittest.main()
