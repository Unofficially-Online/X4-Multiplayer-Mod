"""Tests for automatic router port forwarding when hosting without the master server."""
import sys
import threading
import types
import unittest
from pathlib import Path
from unittest import mock

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / 'src'))
sys.path.insert(0, str(ROOT / 'tools' / 'dev'))

import nat_fake_gateway  # noqa: E402
from lockstep.launcher import lobby, nat, nethost, netlan, netplay  # noqa: E402


class FakeMapping:
    def __init__(self, method='upnp', external_ip='203.0.113.42', udp_port=47000, tcp_port=47001,
                 extra_tcp_ports=None, lease=3600):
        self.method = method
        self.external_ip = external_ip
        self.udp_port = udp_port
        self.tcp_port = tcp_port
        self.internal_udp_port = 47000
        self.internal_tcp_port = 47001
        self.extra_tcp_ports = dict(extra_tcp_ports) if extra_tcp_ports is not None else {47001: tcp_port, 47000: 47000}
        self.lease = lease
        self.released = False

    def renew(self):
        return True

    def release(self):
        self.released = True


class FakeLobbyHost:
    def __init__(self, port=47000, clients=2):
        self.port = port
        self.clients = clients
        self.token = ''
        self.players = {}
        self.files = {}
        self.file_port = 0
        self.external_port = 0
        self.external_lobby_port = 0
        self.allow = types.SimpleNamespace(path=Path('allow.txt'), addresses=set())

    def poll(self):
        pass

    def rows(self):
        return []

    def away_rows(self):
        return []

    def all_ready(self):
        return False

    def ready_slots(self):
        return ()

    def free_slots(self):
        return (2,)

    def present_players(self):
        return {}


class OfflinePortForwardTests(unittest.TestCase):
    def test_nat_map_ports_extra_tcp_ports_pcp_and_release(self):
        gw = nat_fake_gateway.FakePcp('pcp', external_ip='198.51.100.7')
        try:
            mapping = nat.map_ports(47000, 47001, lease=600, timeout=1.0,
                                    gateway=gw.address, methods=('pcp',), state_file=None,
                                    extra_tcp_ports=(47000,))
            self.assertIsNotNone(mapping)
            self.assertEqual(mapping.method, 'pcp')
            self.assertEqual(mapping.external_ip, '198.51.100.7')
            self.assertEqual(mapping.udp_port, 47000)
            self.assertEqual(mapping.tcp_port, 47001)
            self.assertEqual(mapping.extra_tcp_ports.get(47000), 47000)
            self.assertEqual(mapping.extra_tcp_ports.get(47001), 47001)
            self.assertEqual(len(mapping._entries), 3)
            self.assertTrue(mapping.renew())
            mapping.release()
            self.assertEqual(gw.mappings, {})
        finally:
            gw.close()

    def test_nat_map_ports_extra_tcp_ports_upnp_and_double_nat_refused(self):
        upnp = nat_fake_gateway.FakeIgd('grant', external_ip='203.0.113.55')
        try:
            mapping = nat.map_ports(47000, 47001, lease=600, timeout=1.0,
                                    ssdp=upnp.ssdp_address, interfaces=[{'ip': '127.0.0.1'}],
                                    methods=('upnp',), state_file=None, extra_tcp_ports=(47000,))
            self.assertIsNotNone(mapping)
            self.assertEqual(mapping.method, 'upnp')
            self.assertEqual(mapping.external_ip, '203.0.113.55')
            self.assertEqual(mapping.extra_tcp_ports.get(47000), 47000)
            self.assertEqual(len(mapping._entries), 3)
            mapping.release()
        finally:
            upnp.close()

        priv = nat_fake_gateway.FakePcp('pcp', external_ip='100.64.1.2')
        try:
            reasons = []
            mapping = nat.map_ports(47000, 47001, lease=600, timeout=1.0,
                                    gateway=priv.address, methods=('pcp',), state_file=None,
                                    reasons=reasons, extra_tcp_ports=(47000,))
            self.assertIsNone(mapping)
            self.assertTrue(any('double_nat' in r for r in reasons))
            self.assertEqual(priv.mappings, {})
        finally:
            priv.close()

    def _make_job(self, nat_stub, advertise=''):
        logs = []
        shown = []
        clip = []
        cfg = types.SimpleNamespace(port=47000, advertise=advertise, rejoin=None, load_wait=10)
        flow = types.SimpleNamespace(
            config=cfg,
            net={'nat': nat_stub},
            log=logs.append,
            copy_text='',
            backend=types.SimpleNamespace(clipboard_set=clip.append),
        )
        job = object.__new__(nethost.HostJob)
        job.flow = flow
        job.legacy = False
        job.saved = None
        job.base_start = 'x4ep1_gamestart_discover'
        job.open_note = ''
        job._end = []
        job.on_end = job._end.append
        job.show = lambda phase, *lines, **kw: shown.append((phase, lines, kw))
        job.check = lambda: None
        job.announce = lambda *a, **kw: None
        job.update_announcer = lambda *a, **kw: None
        job.rejoin_waiting = lambda *a, **kw: None
        job.log_lobby = lambda *a, **kw: None
        job.takeovers = lambda *a, **kw: ()
        job.start_after_due = lambda *a, **kw: False
        job.all_back = lambda *a, **kw: False
        job.own_slot = lambda: 1
        job.join_game = lambda legacy=False: False
        job.new_slot_rows = lambda files: {}
        job.offer_files = lambda *a, **kw: None
        job.sleep = lambda *a, **kw: None
        # Cancel on second command poll so host_lan runs setup + one UI render then exits cleanly.
        calls = {'n': 0}

        def next_cmd():
            calls['n'] += 1
            if calls['n'] >= 2:
                return netplay.Request('LEAVE')
            return None

        job.command = next_cmd
        return job, logs, shown, clip

    def test_host_lan_uses_public_ip_and_ports_when_router_mapping_succeeds(self):
        mapped = FakeMapping(method='upnp', external_ip='203.0.113.88', udp_port=47002, tcp_port=47002,
                             extra_tcp_ports={47000: 47002})
        calls = []
        nat_stub = types.SimpleNamespace(
            map_ports=lambda u, t, lease=3600, log=None, extra_tcp_ports=(): (calls.append((u, t, extra_tcp_ports)) or mapped),
            keep_mapped=lambda m, stop: None,
            is_private=nat.is_private,
        )
        job, logs, shown, clip = self._make_job(nat_stub)
        lh = FakeLobbyHost(port=47000, clients=2)
        with mock.patch.object(netplay, 'no_direct', return_value=False), \
             mock.patch.object(netplay, 'firewall_allowed', return_value=True):
            with self.assertRaises(netplay.Cancelled):
                job.host_lan(None, lh, 'Test', False, '', players=2)

        self.assertEqual(calls, [(47000, 47000, ())])
        self.assertEqual(lh.external_port, 47002)
        self.assertEqual(lh.external_lobby_port, 47002)
        self.assertEqual(job.lan_file_ext_port, 47002)
        parsed = lobby.parse_invite(clip[0])
        self.assertIsNotNone(parsed)
        self.assertEqual(parsed[0], '203.0.113.88')
        self.assertEqual(parsed[1], 47002)
        hosting = [row for row in shown if row[0] == 'hosting']
        self.assertTrue(hosting)
        self.assertEqual(hosting[0][2]['network']['mode'], 'lan')
        self.assertEqual(hosting[0][2]['network']['mapping'], 'upnp')
        self.assertTrue(hosting[0][2]['network']['offline_direct'])
        self.assertIn('UPNP port forwarding', hosting[0][1][0])
        self.assertIn('47002, TCP+UDP', hosting[0][1][0])

    def test_host_lan_falls_back_with_clear_warning_when_mapping_fails(self):
        nat_stub = types.SimpleNamespace(
            map_ports=lambda *a, **kw: None,
            keep_mapped=lambda m, stop: None,
            is_private=nat.is_private,
        )
        job, logs, shown, clip = self._make_job(nat_stub)
        lh = FakeLobbyHost(port=47000, clients=2)
        with mock.patch.object(netplay, 'no_direct', return_value=False), \
             mock.patch.object(lobby, 'local_address', return_value='192.168.1.50'):
            with self.assertRaises(netplay.Cancelled):
                job.host_lan(None, lh, 'Test', False, '', players=2)

        parsed = lobby.parse_invite(clip[0])
        self.assertEqual(parsed[0], '192.168.1.50')
        self.assertEqual(parsed[1], 47000)
        hosting = [row for row in shown if row[0] == 'hosting']
        self.assertEqual(hosting[0][2]['network']['mode'], 'lan')
        self.assertTrue(hosting[0][2]['network']['offline_lan_only'])
        self.assertTrue(any('automatic port forwarding did not succeed' in line for line in hosting[0][1]))

    def test_host_lan_respects_explicit_advertise_without_mapping(self):
        called = []
        nat_stub = types.SimpleNamespace(
            map_ports=lambda *a, **kw: called.append(True),
            keep_mapped=lambda m, stop: None,
            is_private=nat.is_private,
        )
        job, _logs, _shown, clip = self._make_job(nat_stub, advertise='127.0.0.1')
        lh = FakeLobbyHost(port=47000, clients=2)
        with self.assertRaises(netplay.Cancelled):
            job.host_lan(None, lh, 'Test', False, '', players=2)
        self.assertEqual(called, [])
        self.assertEqual(lobby.parse_invite(clip[0])[0], '127.0.0.1')


class SinglePortMultiplexTest(unittest.TestCase):
    def test_single_tcp_port_serves_lobby_x4ns_and_x4jf(self):
        import hashlib
        import socket
        import tempfile
        import threading
        import time
        from lockstep.launcher import joinfiles, netfiles, netlan

        with tempfile.TemporaryDirectory() as td:
            root = Path(td)
            session_file = root / 'session-save.xml.gz'
            session_bytes = b'session-payload-' * 128
            session_file.write_bytes(session_bytes)
            join_file = root / 'j100.xml.gz'
            join_bytes = b'join-payload-' * 128
            join_file.write_bytes(join_bytes)
            token = 'ab' * 16

            with socket.socket() as probe:
                probe.bind(('127.0.0.1', 0))
                port = probe.getsockname()[1]

            allow = netlan.AllowList(root / 'allow.txt')
            host = netlan.GameHost(port, 3, 'rel-1', 'kit-1', allow, log=lambda *a: None, bind='127.0.0.1', token=token)
            host.game_id = 'game-1'
            host.checkin_slots = {2}
            host.session_files = netfiles.FileHost(token, port, allow.addresses, slots=(2, 3), listen=False)
            _size, session_sha = host.session_files.offer('session-save.xml.gz', session_file)
            host.join_files = joinfiles.FileService(token, '127.0.0.1', port, allow=('127.0.0.1',), slots=(3,), listen=False)
            join_sha = hashlib.sha256(join_bytes).hexdigest()
            host.join_files.offer('j100.xml.gz', join_file, join_sha)

            stop = threading.Event()
            def poll_loop():
                while not stop.is_set():
                    host.poll()
                    time.sleep(0.01)
            t = threading.Thread(target=poll_loop, daemon=True)
            t.start()
            try:
                # 1. JSON lobby check-in on TCP `port`
                self.assertEqual(netlan.check_in([('127.0.0.1', port)], 'game-1', 2), '127.0.0.1')
                # 2. X4NS session file download on the exact same TCP `port`
                out_session = root / 'got-session.xml.gz'
                netfiles.fetch('127.0.0.1', port, token, 2, 'session-save.xml.gz', out_session, expect_sha=session_sha)
                self.assertEqual(out_session.read_bytes(), session_bytes)
                # 3. X4JF hot-join file fetch on the exact same TCP `port`
                out_join = root / 'got-j100.xml.gz'
                joinfiles.fetch('127.0.0.1', port, token, 3, 'j100.xml.gz', out_join, expect_sha=join_sha)
                self.assertEqual(out_join.read_bytes(), join_bytes)
            finally:
                stop.set()
                t.join(5)
                host.close()


if __name__ == '__main__':
    unittest.main()
