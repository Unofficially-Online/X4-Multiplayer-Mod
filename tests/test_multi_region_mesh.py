"""Unit & live loopback UDP simulation tests for tools/dev/multi_region_mesh.py.

Proves:
  1. Dual-server (US + EU) NAT classification accurately distinguishes OPEN, CONE (EIM),
     and SYMMETRIC_CGNAT (EDM) over live loopback UDP sockets.
  2. Direct P2P is selected for Cone<->Cone pairs (lowest RTT), with immediate zero-disconnect
     failover to Regional Relay when the direct P2P path drops (plus anti-flap hysteresis).
  3. Two EU CGNAT peers route locally through the EU server (0 data packets sent to US server).
  4. US CGNAT <-> EU CGNAT peers communicate bidirectionally across the live loopback
     US-server <-> EU-server authenticated UDP bridge, with failover if one server goes down.
  5. Unauthenticated, tampered, undersized (amplification), and spoofed packets are silently
     rejected with zero reply bytes (no open UDP amplification).
"""
from __future__ import annotations

from pathlib import Path
import select
import socket
import sys
import threading
import time
import unittest

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / 'tools/dev'))

import multi_region_mesh as mesh  # noqa: E402

SECRET = '0123456789abcdef' * 4
WRONG_SECRET = 'fedcba9876543210' * 4


class FakeNatBox:
    """Loopback UDP NAT gateway simulator for realistic Cone vs. Symmetric/CGNAT tests.

    Exposes one virtual server-entryport per real regional server so a client sends to
    `box.server_endpoints` from a single local UDP socket:
      - `mode='cone'`: allocates ONE external UDP socket shared across all destinations
        (US and EU both observe the exact same external (ip, port)).
      - `mode='symmetric_cgnat'`: allocates a DIFFERENT external UDP socket per destination
        (US observes port A, EU observes port B, A != B).
    """

    def __init__(self, mode: str, real_servers: dict[str, mesh.Address]):
        if mode not in ('cone', 'symmetric_cgnat'):
            raise ValueError(mode)
        self.mode = mode
        self.real_servers = dict(real_servers)
        self._entry_socks: dict[str, socket.socket] = {}
        self.server_endpoints: dict[str, mesh.Address] = {}
        for region in self.real_servers:
            s = socket.socket(socket.AF_INET, socket.SOCK_DGRAM)
            s.bind(('127.0.0.1', 0))
            s.setblocking(False)
            self._entry_socks[region] = s
            addr = s.getsockname()
            self.server_endpoints[region] = (str(addr[0]), int(addr[1]))

        self._ext_socks: dict[tuple, socket.socket] = {}
        self._ext_to_client: dict[socket.socket, tuple[mesh.Address, str]] = {}
        self._stop = threading.Event()
        self._thread = threading.Thread(target=self._run, name=f'fake-nat-{mode}', daemon=True)
        self._thread.start()

    def _get_ext_socket(self, client_addr: mesh.Address, region: str) -> socket.socket:
        key = (client_addr,) if self.mode == 'cone' else (client_addr, region)
        sock = self._ext_socks.get(key)
        if sock is None:
            sock = socket.socket(socket.AF_INET, socket.SOCK_DGRAM)
            sock.bind(('127.0.0.1', 0))
            sock.setblocking(False)
            self._ext_socks[key] = sock
        # Remember latest entry region for returning responses to client via that entry socket
        self._ext_to_client[sock] = (client_addr, region)
        return sock

    def _run(self) -> None:
        entry_by_sock = {sock: region for region, sock in self._entry_socks.items()}
        # Track reverse mapping from server address -> region for Cone shared sockets
        addr_to_region = {addr: reg for reg, addr in self.real_servers.items()}
        while not self._stop.is_set():
            watch = list(entry_by_sock) + list(self._ext_socks.values())
            try:
                readable, _, _ = select.select(watch, [], [], 0.02)
            except (OSError, ValueError):
                break
            for sock in readable:
                try:
                    data, src = sock.recvfrom(65536)
                except OSError:
                    continue
                if sock in entry_by_sock:
                    region = entry_by_sock[sock]
                    ext = self._get_ext_socket((str(src[0]), int(src[1])), region)
                    try:
                        ext.sendto(data, self.real_servers[region])
                    except OSError:
                        pass
                else:
                    info = self._ext_to_client.get(sock)
                    if info is None:
                        continue
                    client_addr, fallback_region = info
                    region = addr_to_region.get((str(src[0]), int(src[1])), fallback_region)
                    entry_sock = self._entry_socks.get(region)
                    if entry_sock is not None:
                        try:
                            entry_sock.sendto(data, client_addr)
                        except OSError:
                            pass

    def close(self) -> None:
        self._stop.set()
        self._thread.join(timeout=2.0)
        for s in list(self._entry_socks.values()) + list(self._ext_socks.values()):
            try:
                s.close()
            except OSError:
                pass


def _start_us_eu_mesh(secret: str = SECRET, bridge_ping_s: float = 0.05) -> tuple[mesh.RegionRelayNode, mesh.RegionRelayNode]:
    """Spin up two live loopback RegionRelayNode servers (US & EU) bridged to each other."""
    us = mesh.RegionRelayNode('us', ('127.0.0.1', 0), secret, bridge_ping_s=bridge_ping_s)
    eu = mesh.RegionRelayNode('eu', ('127.0.0.1', 0), secret, bridge_ping_s=bridge_ping_s)
    us_addr = us.start()
    eu_addr = eu.start()
    us.peer_server = eu_addr
    eu.peer_server = us_addr
    # Wait briefly for at least one BRIDGE_PING/BRIDGE_PONG RTT sample on both nodes
    deadline = time.monotonic() + 2.0
    while time.monotonic() < deadline:
        if us.bridge_rtt_ms is not None and eu.bridge_rtt_ms is not None:
            break
        time.sleep(0.02)
    return us, eu


def _wait_for_messages(client: mesh.MeshPeerClient, expected_count: int, timeout: float = 2.0) -> None:
    deadline = time.monotonic() + timeout
    while len(client.received_messages) < expected_count and time.monotonic() < deadline:
        client.pump(timeout=0.03)


class TestDualServerNatClassification(unittest.TestCase):
    def test_pure_nat_classification_matrix(self) -> None:
        # Same public endpoint at US & EU, differs from private LAN -> CONE (EIM)
        self.assertEqual(
            mesh.classify_nat(('192.168.1.50', 50000), ('198.51.100.10', 61001), ('198.51.100.10', 61001)),
            mesh.NatKind.CONE,
        )
        # Different external port at US vs EU -> SYMMETRIC_CGNAT (EDM)
        self.assertEqual(
            mesh.classify_nat(('100.64.12.5', 50000), ('198.51.100.10', 61001), ('198.51.100.10', 61499)),
            mesh.NatKind.SYMMETRIC_CGNAT,
        )
        # Different external IP at US vs EU (multi-IP CGNAT pool) -> SYMMETRIC_CGNAT
        self.assertEqual(
            mesh.classify_nat(('100.64.12.5', 50000), ('198.51.100.10', 61001), ('198.51.100.11', 61001)),
            mesh.NatKind.SYMMETRIC_CGNAT,
        )
        # Public IP matches local socket directly -> OPEN
        self.assertEqual(
            mesh.classify_nat(('203.0.113.5', 47300), ('203.0.113.5', 47300), ('203.0.113.5', 47300)),
            mesh.NatKind.OPEN,
        )
        # Only one server answered behind NAT -> UNKNOWN
        self.assertEqual(
            mesh.classify_nat(('192.168.1.50', 50000), ('198.51.100.10', 61001), None),
            mesh.NatKind.UNKNOWN,
        )
        # Punch eligibility matrix
        self.assertTrue(mesh.should_attempt_direct_punch(mesh.NatKind.CONE, mesh.NatKind.CONE))
        self.assertTrue(mesh.should_attempt_direct_punch(mesh.NatKind.CONE, mesh.NatKind.SYMMETRIC_CGNAT))
        self.assertFalse(mesh.should_attempt_direct_punch(mesh.NatKind.SYMMETRIC_CGNAT, mesh.NatKind.SYMMETRIC_CGNAT))
        self.assertTrue(mesh.is_cgnat_ip('100.64.0.1'))
        self.assertFalse(mesh.is_cgnat_ip('203.0.113.1'))

    def test_live_loopback_dual_server_cone_vs_cgnat_detection(self) -> None:
        us, eu = _start_us_eu_mesh()
        real_servers = {'us': us.bound_address, 'eu': eu.bound_address}
        cone_box = FakeNatBox('cone', real_servers)
        cgnat_box = FakeNatBox('symmetric_cgnat', real_servers)
        cone_client = mesh.MeshPeerClient('sess1', 'cone-peer', SECRET, cone_box.server_endpoints)
        cgnat_client = mesh.MeshPeerClient('sess1', 'cgnat-peer', SECRET, cgnat_box.server_endpoints)
        open_client = mesh.MeshPeerClient('sess1', 'open-peer', SECRET, real_servers, allow_loopback_open=True)
        try:
            # 1. Cone NAT client: US and EU observe the exact SAME external (ip, port) != local
            cone_kind = cone_client.detect_nat('us', 'eu')
            self.assertEqual(cone_kind, mesh.NatKind.CONE)
            self.assertEqual(cone_client.observed_by_region['us'], cone_client.observed_by_region['eu'])
            self.assertNotEqual(cone_client.observed_by_region['us'], cone_client.local_addr)

            # 2. Symmetric / CGNAT client: US and EU observe DIFFERENT external ports
            cgnat_kind = cgnat_client.detect_nat('us', 'eu')
            self.assertEqual(cgnat_kind, mesh.NatKind.SYMMETRIC_CGNAT)
            self.assertNotEqual(cgnat_client.observed_by_region['us'], cgnat_client.observed_by_region['eu'])

            # 3. Direct Open client: US and EU observe the client's own socket address
            open_kind = open_client.detect_nat('us', 'eu')
            self.assertEqual(open_kind, mesh.NatKind.OPEN)
            self.assertEqual(open_client.observed_by_region['us'], open_client.local_addr)
        finally:
            cone_client.close()
            cgnat_client.close()
            open_client.close()
            cone_box.close()
            cgnat_box.close()
            us.stop()
            eu.stop()


class TestDirectP2pAndFailover(unittest.TestCase):
    def test_cone_pair_selects_direct_p2p_then_fails_over_to_regional_relay(self) -> None:
        us, eu = _start_us_eu_mesh()
        servers = {'us': us.bound_address, 'eu': eu.bound_address}
        p1 = mesh.MeshPeerClient('sess-p2p', 'p1', SECRET, servers)
        p2 = mesh.MeshPeerClient('sess-p2p', 'p2', SECRET, servers)
        try:
            self.assertIsNotNone(p1.register('us'))
            self.assertIsNotNone(p2.register('us'))

            now = time.monotonic()
            p1.selector.update_server_health('us', now, alive=True)
            p1.selector.update_pair_nats('p2', mesh.NatKind.CONE, mesh.NatKind.CONE)
            # Relay hairpin RTT = 30 + 30 = 60 ms
            p1.selector.update_region_rtts('p2', local_rtts={'us': 30.0}, remote_rtts={'us': 30.0}, local_home='us', remote_home='us')

            # Background responder on p2 for direct P2P_PING -> P2P_PONG
            responder_stop = threading.Event()

            def _pump_p2() -> None:
                while not responder_stop.is_set():
                    p2.pump(timeout=0.02)

            t = threading.Thread(target=_pump_p2, daemon=True)
            t.start()
            try:
                direct_rtt = p1.probe_direct_peer('p2', p2.local_addr, timeout=1.0)
                self.assertIsNotNone(direct_rtt)
                assert direct_rtt is not None
                self.assertLess(direct_rtt, 60.0)

                # Tier 1 Direct P2P should be selected (lowest RTT)
                route1 = p1.send_to_peer('p2', b'NGDIR|5|tick1|direct')
                self.assertEqual(route1.tier, mesh.PathTier.DIRECT_P2P)

                deadline = time.monotonic() + 1.5
                while len(p2.received_messages) < 1 and time.monotonic() < deadline:
                    time.sleep(0.01)

                self.assertEqual(len(p2.received_messages), 1)
                self.assertEqual(p2.received_messages[0], ('p1', 'direct_p2p', b'NGDIR|5|tick1|direct'))
                self.assertEqual(us.stats['hairpin_forwarded'], 0)

                # Simulate P2P drop (peer stops answering direct probes for > QUIET_MS)
                later = time.monotonic() + mesh.DEFAULT_DIRECT_QUIET_S + 0.5
                p1.selector.update_server_health('us', later, alive=True)
                route2 = p1.send_to_peer('p2', b'NGFWD|5|tick2|failover', now=later)
                self.assertEqual(route2.tier, mesh.PathTier.REGIONAL_RELAY)
                self.assertEqual(route2.relay_region, 'us')

                deadline = time.monotonic() + 1.5
                while len(p2.received_messages) < 2 and time.monotonic() < deadline:
                    time.sleep(0.01)

                self.assertEqual(len(p2.received_messages), 2)
                self.assertEqual(p2.received_messages[1], ('p1', 'relay:us', b'NGFWD|5|tick2|failover'))
                self.assertEqual(us.stats['hairpin_forwarded'], 1)
            finally:
                responder_stop.set()
                t.join(timeout=1.5)
        finally:
            p1.close()
            p2.close()
            us.stop()
            eu.stop()

    def test_selector_hysteresis_prevents_flapping_between_healthy_paths(self) -> None:
        sel = mesh.PairPathSelector(hysteresis_ms=12.0, switch_confirmations=2, direct_bonus_ms=0.0)
        sel.update_server_health('us', 10.0, alive=True)
        sel.update_server_health('eu', 10.0, alive=True)
        sel.update_region_rtts('p2', local_rtts={'us': 40.0, 'eu': 50.0}, remote_rtts={'us': 40.0, 'eu': 50.0})
        # Initial pick: US hairpin (80 ms vs EU 100 ms)
        c0 = sel.select('p2', 10.0)
        self.assertEqual((c0.tier, c0.relay_region), (mesh.PathTier.REGIONAL_RELAY, 'us'))

        # EU improves slightly to 75 ms (only 5 ms better < 12 ms hysteresis): must NOT flap
        sel.update_region_rtts('p2', local_rtts={'us': 40.0, 'eu': 37.5}, remote_rtts={'us': 40.0, 'eu': 37.5})
        c1 = sel.select('p2', 11.0)
        self.assertEqual(c1.relay_region, 'us')

        # EU improves sharply to 40 ms (40 ms better >= 12 ms): switches after 2 consecutive confirmations
        sel.update_region_rtts('p2', local_rtts={'us': 40.0, 'eu': 20.0}, remote_rtts={'us': 40.0, 'eu': 20.0})
        c2 = sel.select('p2', 12.0)
        self.assertEqual(c2.relay_region, 'us')  # confirmation 1/2
        c3 = sel.select('p2', 13.0)
        self.assertEqual(c3.relay_region, 'eu')  # confirmation 2/2 -> switched!


class TestEuCgnatRegionalHairpin(unittest.TestCase):
    def test_two_eu_cgnat_peers_route_locally_with_zero_packets_to_us_server(self) -> None:
        us, eu = _start_us_eu_mesh()
        real_servers = {'us': us.bound_address, 'eu': eu.bound_address}
        nat_a = FakeNatBox('symmetric_cgnat', real_servers)
        nat_b = FakeNatBox('symmetric_cgnat', real_servers)
        eu_a = mesh.MeshPeerClient('sess-eu', 'eu_alice', SECRET, nat_a.server_endpoints)
        eu_b = mesh.MeshPeerClient('sess-eu', 'eu_bob', SECRET, nat_b.server_endpoints)
        try:
            # Both detect SYMMETRIC_CGNAT via dual-server probes
            self.assertEqual(eu_a.detect_nat('us', 'eu'), mesh.NatKind.SYMMETRIC_CGNAT)
            self.assertEqual(eu_b.detect_nat('us', 'eu'), mesh.NatKind.SYMMETRIC_CGNAT)
            self.assertFalse(mesh.should_attempt_direct_punch(eu_a.nat_kind, eu_b.nat_kind))

            # Both register on their nearest regional server (EU)
            reg_a = eu_a.register('eu')
            reg_b = eu_b.register('eu')
            self.assertIsNotNone(reg_a)
            self.assertIsNotNone(reg_b)
            assert reg_a is not None and reg_b is not None
            self.assertEqual(reg_a['region'], 'eu')
            self.assertEqual(reg_b['region'], 'eu')

            # Configure realistic EU vs US RTTs (EU ~15 ms, US ~110 ms)
            now = time.monotonic()
            for client, other in ((eu_a, 'eu_bob'), (eu_b, 'eu_alice')):
                client.selector.update_server_health('eu', now, alive=True)
                client.selector.update_server_health('us', now, alive=True)
                client.selector.update_bridge('us', 'eu', 85.0, now)
                client.selector.update_pair_nats(other, mesh.NatKind.SYMMETRIC_CGNAT, mesh.NatKind.SYMMETRIC_CGNAT)
                client.selector.update_region_rtts(
                    other,
                    local_rtts={'eu': 15.0, 'us': 110.0},
                    remote_rtts={'eu': 18.0, 'us': 115.0},
                    local_home='eu',
                    remote_home='eu',
                )

            # Exchange payloads in both directions
            for i in range(3):
                r_ab = eu_a.send_to_peer('eu_bob', f'eu-a-to-b-{i}'.encode())
                r_ba = eu_b.send_to_peer('eu_alice', f'eu-b-to-a-{i}'.encode())
                self.assertEqual((r_ab.tier, r_ab.relay_region), (mesh.PathTier.REGIONAL_RELAY, 'eu'))
                self.assertEqual((r_ba.tier, r_ba.relay_region), (mesh.PathTier.REGIONAL_RELAY, 'eu'))

            _wait_for_messages(eu_b, 3)
            _wait_for_messages(eu_a, 3)

            self.assertEqual(
                [msg for msg in eu_b.received_messages],
                [('eu_alice', 'relay:eu', f'eu-a-to-b-{i}'.encode()) for i in range(3)],
            )
            self.assertEqual(
                [msg for msg in eu_a.received_messages],
                [('eu_bob', 'relay:eu', f'eu-b-to-a-{i}'.encode()) for i in range(3)],
            )

            # Strict proof: 6 local EU hairpins, 0 forwarded/bridged data packets touched US server!
            self.assertEqual(eu.stats['hairpin_forwarded'], 6)
            self.assertEqual(eu.stats['bridge_fwd_sent'], 0)
            self.assertEqual(us.stats['hairpin_forwarded'], 0)
            self.assertEqual(us.stats['bridge_fwd_sent'], 0)
            self.assertEqual(us.stats['bridge_fwd_received'], 0)
        finally:
            eu_a.close()
            eu_b.close()
            nat_a.close()
            nat_b.close()
            us.stop()
            eu.stop()


class TestCrossRegionBridgeAndFailover(unittest.TestCase):
    def test_us_cgnat_and_eu_cgnat_communicate_across_us_eu_bridge_and_survive_server_loss(self) -> None:
        us, eu = _start_us_eu_mesh()
        real_servers = {'us': us.bound_address, 'eu': eu.bound_address}
        nat_us = FakeNatBox('symmetric_cgnat', real_servers)
        nat_eu = FakeNatBox('symmetric_cgnat', real_servers)
        us_peer = mesh.MeshPeerClient('sess-transatlantic', 'us_host', SECRET, nat_us.server_endpoints)
        eu_peer = mesh.MeshPeerClient('sess-transatlantic', 'eu_friend', SECRET, nat_eu.server_endpoints)
        try:
            # Verify dual-server NAT classification
            self.assertEqual(us_peer.detect_nat('us', 'eu'), mesh.NatKind.SYMMETRIC_CGNAT)
            self.assertEqual(eu_peer.detect_nat('us', 'eu'), mesh.NatKind.SYMMETRIC_CGNAT)

            # US peer registers on US server, EU peer registers on EU server
            self.assertIsNotNone(us_peer.register('us'))
            self.assertIsNotNone(eu_peer.register('eu'))

            # Allow BRIDGE_SYNC to propagate peer directories across US <-> EU
            deadline = time.monotonic() + 1.5
            while time.monotonic() < deadline:
                if ('sess-transatlantic', 'eu_friend') in us.remote_peers and ('sess-transatlantic', 'us_host') in eu.remote_peers:
                    break
                time.sleep(0.02)
            self.assertIn(('sess-transatlantic', 'eu_friend'), us.remote_peers)
            self.assertIn(('sess-transatlantic', 'us_host'), eu.remote_peers)

            # Configure selector: each peer is 15 ms from its own regional server, bridge is 80 ms
            # (total 110 ms via bridge vs 130+ ms direct across consumer trans-Atlantic path)
            now = time.monotonic()
            for client, own_reg, other, other_reg in (
                (us_peer, 'us', 'eu_friend', 'eu'),
                (eu_peer, 'eu', 'us_host', 'us'),
            ):
                client.selector.update_server_health('us', now, alive=True)
                client.selector.update_server_health('eu', now, alive=True)
                client.selector.update_bridge('us', 'eu', 80.0, now)
                client.selector.update_pair_nats(other, mesh.NatKind.SYMMETRIC_CGNAT, mesh.NatKind.SYMMETRIC_CGNAT)
                client.selector.update_region_rtts(
                    other,
                    local_rtts={own_reg: 15.0, other_reg: 120.0},
                    remote_rtts={other_reg: 15.0, own_reg: 120.0},
                    local_home=own_reg,
                    remote_home=other_reg,
                )

            # Send binary + ASCII payloads across the live US <-> EU UDP bridge
            payload_us_to_eu = b'X4C1\x01\x02\x00\xffsealed-lockstep-input'
            payload_eu_to_us = b'NGDIR|5|eu-pilot-input-tick-42'

            route_us = us_peer.send_to_peer('eu_friend', payload_us_to_eu, now=now)
            route_eu = eu_peer.send_to_peer('us_host', payload_eu_to_us, now=now)
            self.assertEqual(route_us.tier, mesh.PathTier.CROSS_REGION_BRIDGE)
            self.assertEqual((route_us.relay_region, route_us.bridge_target_region), ('us', 'eu'))
            self.assertEqual(route_eu.tier, mesh.PathTier.CROSS_REGION_BRIDGE)
            self.assertEqual((route_eu.relay_region, route_eu.bridge_target_region), ('eu', 'us'))

            _wait_for_messages(eu_peer, 1)
            _wait_for_messages(us_peer, 1)

            self.assertEqual(eu_peer.received_messages[0], ('us_host', 'relay:us->eu', payload_us_to_eu))
            self.assertEqual(us_peer.received_messages[0], ('eu_friend', 'relay:eu->us', payload_eu_to_us))
            self.assertGreaterEqual(us.stats['bridge_fwd_sent'], 1)
            self.assertGreaterEqual(eu.stats['bridge_fwd_received'], 1)
            self.assertGreaterEqual(eu.stats['bridge_fwd_sent'], 1)
            self.assertGreaterEqual(us.stats['bridge_fwd_received'], 1)

            # Test CGNAT keepalive works on home server
            self.assertTrue(us_peer.send_keepalive('us'))
            deadline = time.monotonic() + 1.0
            while us.stats['keepalives'] < 1 and time.monotonic() < deadline:
                time.sleep(0.02)
            self.assertGreaterEqual(us.stats['keepalives'], 1)

            # Simulate EU server going DOWN -> automatic failover to surviving US server!
            eu.stop()
            failover_now = time.monotonic()
            us_peer.selector.update_server_health('eu', failover_now, alive=False)
            eu_peer.selector.update_server_health('eu', failover_now, alive=False)
            us_peer.selector.update_server_health('us', failover_now, alive=True)
            eu_peer.selector.update_server_health('us', failover_now, alive=True)
            # EU peer re-registers on surviving US server
            self.assertIsNotNone(eu_peer.register('us'))

            failover_route = us_peer.send_to_peer('eu_friend', b'survive-eu-outage', now=failover_now)
            self.assertEqual(failover_route.tier, mesh.PathTier.REGIONAL_RELAY)
            self.assertEqual(failover_route.relay_region, 'us')

            _wait_for_messages(eu_peer, 2)
            self.assertEqual(eu_peer.received_messages[1], ('us_host', 'relay:us', b'survive-eu-outage'))
        finally:
            us_peer.close()
            eu_peer.close()
            nat_us.close()
            nat_eu.close()
            us.stop()
            eu.stop()


class TestSecurityNoAmplificationOrSpoofing(unittest.TestCase):
    def test_unauthenticated_spoofed_and_amplifying_packets_are_silently_rejected(self) -> None:
        node = mesh.RegionRelayNode('us', ('127.0.0.1', 0), SECRET, peer_server=('127.0.0.1', 59999))
        node_addr = node.start()
        legit_a = mesh.MeshPeerClient('sess-sec', 'alice', SECRET, {'us': node_addr})
        legit_b = mesh.MeshPeerClient('sess-sec', 'bob', SECRET, {'us': node_addr})
        attacker = socket.socket(socket.AF_INET, socket.SOCK_DGRAM)
        attacker.bind(('127.0.0.1', 0))
        attacker.settimeout(0.12)
        try:
            self.assertIsNotNone(legit_a.register('us'))
            self.assertIsNotNone(legit_b.register('us'))

            def assert_no_reply(pkt: bytes) -> None:
                attacker.sendto(pkt, node_addr)
                with self.assertRaises(socket.timeout):
                    attacker.recvfrom(65536)

            # 1. Raw garbage
            assert_no_reply(b'GET / HTTP/1.1\r\n\r\n' * 8)

            # 2. Valid framing but WRONG secret token
            wrong_ping = mesh.build_ping(mesh.client_key(WRONG_SECRET), 'deadbeef01')
            assert_no_reply(wrong_ping)

            # 3. Valid secret but tampered MAC byte
            good_ping = bytearray(mesh.build_ping(mesh.client_key(SECRET), 'deadbeef02'))
            good_ping[-1] ^= 0xFF
            assert_no_reply(bytes(good_ping))

            # 4. Undersized PING (amplification attempt below PING_MIN_BYTES)
            short_ping = mesh.encode_frame(mesh.client_key(SECRET), ('PING', 'tiny', ''))
            self.assertLess(len(short_ping), mesh.PING_MIN_BYTES)
            assert_no_reply(short_ping)

            # 5. Spoofed FWD claiming to be registered peer 'alice' from attacker's socket
            spoof_fwd = mesh.encode_frame(
                mesh.client_key(SECRET),
                ('FWD', 'sess-sec', 'alice', 'bob', '1'),
                b'spoofed-payload',
            )
            assert_no_reply(spoof_fwd)
            # Ensure bob never received the spoofed payload!
            self.assertEqual(legit_b.pump(timeout=0.08), 0)
            self.assertEqual(legit_b.received_messages, [])

            # 6. Spoofed BRIDGE_FWD from attacker's IP:port (not configured peer_server)
            spoof_bridge = mesh.encode_frame(
                mesh.bridge_key(SECRET),
                ('BRIDGE_FWD', 'sess-sec', 'alice', 'bob', '2', 'eu'),
                b'spoofed-bridge',
            )
            assert_no_reply(spoof_bridge)
            self.assertEqual(legit_b.pump(timeout=0.08), 0)
            self.assertEqual(legit_b.received_messages, [])

            # Verify counters accurately recorded every rejection
            self.assertGreaterEqual(node.stats['rejected_unauth'], 3)
            self.assertGreaterEqual(node.stats['rejected_amplification'], 1)
            self.assertGreaterEqual(node.stats['rejected_spoof'], 2)

            # 7. Anti-amplification check on legitimate PING -> PONG: len(pong) <= len(ping)
            valid_ping = mesh.build_ping(mesh.client_key(SECRET), 'goodnonce1')
            replies = node.handle_datagram(valid_ping, ('127.0.0.1', 45000))
            self.assertEqual(len(replies), 1)
            self.assertLessEqual(len(replies[0][1]), len(valid_ping))
        finally:
            attacker.close()
            legit_a.close()
            legit_b.close()
            node.stop()


class TestCliParser(unittest.TestCase):
    def test_cli_arguments_match_deployment_spec(self) -> None:
        parser = mesh.build_arg_parser()
        args = parser.parse_args(
            [
                '--region', 'us',
                '--listen', '0.0.0.0:47300',
                '--peer-server', '203.0.113.20:47300',
                '--secret', SECRET,
            ]
        )
        self.assertEqual(args.region, 'us')
        self.assertEqual(mesh.parse_host_port(args.listen), ('0.0.0.0', 47300))
        self.assertEqual(mesh.parse_host_port(args.peer_server), ('203.0.113.20', 47300))
        self.assertEqual(args.secret, SECRET)


if __name__ == '__main__':
    unittest.main()
