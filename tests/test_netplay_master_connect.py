"""The master client's own connect (masterclient.connect): IPv4 first, a short try per address while another remains,
a large send buffer; MasterClient's calls go through it. Synthetic sockets on loopback, no real master."""
import socket
import sys
import time
import unittest
from pathlib import Path
from unittest import mock

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / 'src'))
sys.path.insert(0, str(ROOT / 'tests'))
from lockstep.launcher import masterclient  # noqa: E402
from lockstep.launcher.masterclient import MasterClient  # noqa: E402
from netplay_fake_master import FakeMaster  # noqa: E402

REAL_SOCKET = socket.socket


def listener(test):
    server = REAL_SOCKET(socket.AF_INET, socket.SOCK_STREAM)
    server.bind(('127.0.0.1', 0))
    server.listen(4)
    test.addCleanup(server.close)
    return server.getsockname()[1]


def info(family, address):
    return (family, socket.SOCK_STREAM, socket.IPPROTO_TCP, '', address)


class SilentSocket:
    """A socket whose connect never gets an answer: it waits its timeout, then times out (a dropped SYN)."""

    def __init__(self, *args):
        self.timeout = None

    def setsockopt(self, *args):
        pass

    def settimeout(self, value):
        self.timeout = value

    def bind(self, address):
        pass

    def connect(self, address):
        time.sleep(self.timeout if self.timeout is not None else 60)
        raise TimeoutError('timed out')

    def close(self):
        pass


class Connect(unittest.TestCase):
    def test_ipv4_is_tried_before_an_ipv6_address_listed_first(self):
        port = listener(self)
        families = []

        def make(family, *rest):
            families.append(family)
            return (SilentSocket() if family == socket.AF_INET6 else REAL_SOCKET(family, *rest))

        infos = [info(socket.AF_INET6, ('2001:db8::1', port, 0, 0)), info(socket.AF_INET, ('127.0.0.1', port))]
        with mock.patch.object(masterclient.socket, 'getaddrinfo', return_value=infos), \
                mock.patch.object(masterclient.socket, 'socket', side_effect=make):
            started = time.monotonic()
            sock = masterclient.connect(('master.test', port), 10)
            elapsed = time.monotonic() - started
        self.addCleanup(sock.close)
        self.assertEqual(families, [socket.AF_INET])
        self.assertLess(elapsed, 1.0)
        self.assertEqual(sock.gettimeout(), 10)

    def test_an_address_that_never_answers_costs_one_short_try(self):
        port = listener(self)

        def make(family, *rest):
            make.calls.append(family)
            return SilentSocket() if len(make.calls) == 1 else REAL_SOCKET(family, *rest)
        make.calls = []

        infos = [info(socket.AF_INET, ('192.0.2.1', port)), info(socket.AF_INET, ('127.0.0.1', port))]
        with mock.patch.object(masterclient.socket, 'getaddrinfo', return_value=infos), \
                mock.patch.object(masterclient.socket, 'socket', side_effect=make), \
                mock.patch.object(masterclient, 'CONNECT_TRY_S', 0.3):
            started = time.monotonic()
            sock = masterclient.connect(('master.test', port), 10)
            elapsed = time.monotonic() - started
        self.addCleanup(sock.close)
        self.assertEqual(len(make.calls), 2)
        self.assertLess(elapsed, 1.0)   # the old connect waited the call's whole timeout (10 s) here

    def test_the_last_address_gets_the_whole_timeout(self):
        infos = [info(socket.AF_INET, ('192.0.2.1', 9))]
        made = []

        def make(family, *rest):
            made.append(SilentSocket())
            return made[-1]

        with mock.patch.object(masterclient.socket, 'getaddrinfo', return_value=infos), \
                mock.patch.object(masterclient.socket, 'socket', side_effect=make), \
                mock.patch.object(SilentSocket, 'connect', side_effect=TimeoutError('timed out')):
            with self.assertRaises(TimeoutError):
                masterclient.connect(('master.test', 9), 7)
        self.assertEqual(made[0].timeout, 7)

    def test_a_silent_address_gets_the_rest_of_the_time_behind_the_others(self):
        """It had CONNECT_TRY_S of every call, however patient, and the address tried last had the rest."""
        made = []

        def make(family, *rest):
            made.append(SilentSocket())
            made[-1].family = family
            return made[-1]

        infos = [info(socket.AF_INET6, ('2001:db8::1', 9, 0, 0)), info(socket.AF_INET, ('192.0.2.1', 9))]
        with mock.patch.object(masterclient.socket, 'getaddrinfo', return_value=infos), \
                mock.patch.object(masterclient.socket, 'socket', side_effect=make), \
                mock.patch.object(SilentSocket, 'connect', side_effect=TimeoutError('timed out')):
            with self.assertRaises(TimeoutError):
                masterclient.connect(('master.test', 9), 14)
        self.assertEqual([(sock.family, sock.timeout) for sock in made],
                         [(socket.AF_INET, 4.0), (socket.AF_INET6, 4.0), (socket.AF_INET, 10.0)])

    def test_the_send_buffer_is_large(self):
        port = listener(self)
        sock = masterclient.connect(('127.0.0.1', port), 5)
        self.addCleanup(sock.close)
        self.assertGreaterEqual(sock.getsockopt(socket.SOL_SOCKET, socket.SO_SNDBUF), masterclient.SEND_BUFFER)


class ClientUsesIt(unittest.TestCase):
    def test_every_call_connects_through_the_master_connect(self):
        master = FakeMaster()
        self.addCleanup(master.close)
        client = MasterClient(master.base_url, timeout=5)
        with mock.patch.object(masterclient, 'connect', wraps=masterclient.connect) as spy:
            client.health()
            client.health()
        self.assertEqual(spy.call_count, 2)

    def test_the_switch_off_is_the_old_way(self):
        master = FakeMaster()
        self.addCleanup(master.close)
        with mock.patch.dict(masterclient.os.environ, {masterclient.NET_FAST_VARIABLE: '0'}):
            client = MasterClient(master.base_url, timeout=5)
        with mock.patch.object(masterclient, 'connect', wraps=masterclient.connect) as spy:
            client.health()
        self.assertEqual(spy.call_count, 0)
        with mock.patch.dict(masterclient.os.environ, {masterclient.NET_FAST_VARIABLE: '1'}):
            self.assertTrue(masterclient.net_fast())


if __name__ == '__main__':
    unittest.main()
