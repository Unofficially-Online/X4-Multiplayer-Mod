"""Tests for Cloudflare Realtime TURN broker, RFC 5766 UDP TurnHostBridge, and master/launcher integration."""
from __future__ import annotations

import hashlib
import hmac
import io
import json
import os
from pathlib import Path
import select
import socket
import struct
import sys
import tempfile
import threading
import time
import unittest
from unittest import mock

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / 'src'))
sys.path.insert(0, str(ROOT / 'tests'))

from lockstep.launcher import masterclient, netplay, turn as lturn  # noqa: E402
from lockstep.master import games, server as mserver, turn as mturn  # noqa: E402


class FakeTurnServer:
    """Minimal real RFC 5766 UDP TURN server on 127.0.0.1 for offline end-to-end TurnHostBridge tests."""

    REALM = 'test.turn.local'
    NONCE = 'nonce-123456'

    def __init__(self, username: str, password: str):
        self.username = username
        self.password = password
        self.key = lturn.md5_key(username, self.REALM, password)
        self.ctrl = socket.socket(socket.AF_INET, socket.SOCK_DGRAM)
        self.ctrl.bind(('127.0.0.1', 0))
        self.ctrl.setblocking(False)
        self.port = self.ctrl.getsockname()[1]

        self.relay_sock = socket.socket(socket.AF_INET, socket.SOCK_DGRAM)
        self.relay_sock.bind(('127.0.0.1', 0))
        self.relay_sock.setblocking(False)
        self.relayed_addr = self.relay_sock.getsockname()

        self.client_addr: tuple[str, int] | None = None
        self.permissions: set[str] = set()
        self.channels: dict[int, tuple[str, int]] = {}
        self.peer_to_chan: dict[tuple[str, int], int] = {}
        self.refreshes: list[int] = []
        self.nonce = self.NONCE
        self.lose: dict[int, int] = {}      # message type -> how many of its next requests get lost
        self.asked: list[int] = []          # the type of every request that arrived or got lost
        self.forbidden: set[str] = set()    # addresses a permission is refused for (403)
        self.stop = threading.Event()
        self.thread = threading.Thread(target=self._run, daemon=True)
        self.thread.start()

    def _check_mi(self, pkt: bytes) -> bool:
        # Verify HMAC-SHA1 over packet up to MESSAGE-INTEGRITY attribute
        mlen = struct.unpack('!H', pkt[2:4])[0]
        end = 20 + mlen
        i = 20
        while i + 4 <= end:
            atype, alen = struct.unpack('!HH', pkt[i:i + 4])
            if atype == lturn.ATTR_MESSAGE_INTEGRITY:
                got = pkt[i + 4:i + 4 + alen]
                adj_len = (i - 20) + 24
                head = pkt[:2] + struct.pack('!H', adj_len) + pkt[4:i]
                expect = hmac.new(self.key, head, hashlib.sha1).digest()
                return hmac.compare_digest(got, expect)
            i += 4 + ((alen + 3) & ~3)
        return False

    def _run(self):
        while not self.stop.is_set():
            readable, _, _ = select.select([self.ctrl, self.relay_sock], [], [], 0.05)
            for s in readable:
                try:
                    if s is self.ctrl:
                        pkt, addr = self.ctrl.recvfrom(65535)
                        self._on_ctrl(pkt, addr)
                    elif s is self.relay_sock:
                        pkt, peer = self.relay_sock.recvfrom(65535)
                        self._on_peer(pkt, peer)
                except OSError:
                    continue

    def _on_ctrl(self, pkt: bytes, addr: tuple[str, int]):
        if len(pkt) >= 4 and (pkt[0] & 0xC0) == 0x40:
            ch, length = struct.unpack('!HH', pkt[:4])
            peer = self.channels.get(ch)
            if peer is not None:
                self.relay_sock.sendto(pkt[4:4 + length], peer)
            return
        parsed = lturn.parse_message(pkt)
        if not parsed:
            return
        mtype, txid, attrs = parsed
        self.asked.append(mtype)
        if self.lose.get(mtype, 0) > 0:
            self.lose[mtype] -= 1
            return
        if mtype in (lturn.MSG_REFRESH_REQ, lturn.MSG_CREATE_PERM_REQ, lturn.MSG_CHANNEL_BIND_REQ):
            peer = lturn.unpack_xor_addr(attrs.get(lturn.ATTR_XOR_PEER_ADDRESS, b''))
            refused = None
            if attrs[lturn.ATTR_NONCE].decode() != self.nonce:
                refused = b'\x00\x00\x04\x26Stale Nonce'
            elif mtype == lturn.MSG_CREATE_PERM_REQ and peer and peer[0] in self.forbidden:
                refused = b'\x00\x00\x04\x03Forbidden'
            if refused:
                self.ctrl.sendto(lturn.build_message(mtype | 0x0110, txid, [
                    lturn.pack_attr(lturn.ATTR_ERROR_CODE, refused),
                    lturn.pack_attr(lturn.ATTR_NONCE, self.nonce.encode()),
                ], key=self.key), addr)
                return
        if mtype == lturn.MSG_ALLOCATE_REQ:
            if lturn.ATTR_MESSAGE_INTEGRITY not in attrs:
                resp = lturn.build_message(lturn.MSG_ALLOCATE_ERR, txid, [
                    lturn.pack_attr(lturn.ATTR_ERROR_CODE, b'\x00\x00\x04\x01Unauthorized'),
                    lturn.pack_attr(lturn.ATTR_REALM, self.REALM.encode()),
                    lturn.pack_attr(lturn.ATTR_NONCE, self.NONCE.encode()),
                ])
                self.ctrl.sendto(resp, addr)
                return
            assert self._check_mi(pkt), 'bad MESSAGE-INTEGRITY on Allocate'
            self.client_addr = addr
            resp = lturn.build_message(lturn.MSG_ALLOCATE_OK, txid, [
                lturn.pack_attr(lturn.ATTR_XOR_RELAYED_ADDRESS, lturn.pack_xor_addr(*self.relayed_addr)),
                lturn.pack_attr(lturn.ATTR_XOR_MAPPED_ADDRESS, lturn.pack_xor_addr(*addr)),
                lturn.pack_attr(lturn.ATTR_LIFETIME, struct.pack('!I', 600)),
            ], key=self.key)
            self.ctrl.sendto(resp, addr)
        elif mtype == lturn.MSG_CREATE_PERM_REQ:
            assert self._check_mi(pkt)
            # parse all XOR-PEER-ADDRESS attributes
            mlen = struct.unpack('!H', pkt[2:4])[0]
            i, end = 20, 20 + mlen
            while i + 4 <= end:
                t, l = struct.unpack('!HH', pkt[i:i + 4])
                if t == lturn.ATTR_XOR_PEER_ADDRESS:
                    peer = lturn.unpack_xor_addr(pkt[i + 4:i + 4 + l])
                    if peer:
                        self.permissions.add(peer[0])
                i += 4 + ((l + 3) & ~3)
            resp = lturn.build_message(lturn.MSG_CREATE_PERM_OK, txid, [], key=self.key)
            self.ctrl.sendto(resp, addr)
        elif mtype == lturn.MSG_CHANNEL_BIND_REQ:
            assert self._check_mi(pkt)
            ch = struct.unpack('!H', attrs[lturn.ATTR_CHANNEL_NUMBER][:2])[0]
            peer = lturn.unpack_xor_addr(attrs[lturn.ATTR_XOR_PEER_ADDRESS])
            assert peer is not None
            self.permissions.add(peer[0])
            self.channels[ch] = peer
            self.peer_to_chan[peer] = ch
            resp = lturn.build_message(lturn.MSG_CHANNEL_BIND_OK, txid, [], key=self.key)
            self.ctrl.sendto(resp, addr)
        elif mtype == lturn.MSG_SEND_IND:
            peer = lturn.unpack_xor_addr(attrs[lturn.ATTR_XOR_PEER_ADDRESS])
            data = attrs[lturn.ATTR_DATA]
            if peer and peer[0] in self.permissions:
                self.relay_sock.sendto(data, peer)
        elif mtype == lturn.MSG_REFRESH_REQ:
            assert self._check_mi(pkt)
            life = struct.unpack('!I', attrs[lturn.ATTR_LIFETIME])[0]
            self.refreshes.append(life)
            resp = lturn.build_message(lturn.MSG_REFRESH_OK, txid, [
                lturn.pack_attr(lturn.ATTR_LIFETIME, struct.pack('!I', life)),
            ], key=self.key)
            self.ctrl.sendto(resp, addr)

    def _on_peer(self, pkt: bytes, peer: tuple[str, int]):
        if self.client_addr is None or peer[0] not in self.permissions:
            return
        ch = self.peer_to_chan.get(peer)
        if ch is not None:
            self.ctrl.sendto(struct.pack('!HH', ch, len(pkt)) + pkt, self.client_addr)
        else:
            ind = lturn.build_message(lturn.MSG_DATA_IND, os.urandom(12), [
                lturn.pack_attr(lturn.ATTR_XOR_PEER_ADDRESS, lturn.pack_xor_addr(*peer)),
                lturn.pack_attr(lturn.ATTR_DATA, pkt),
            ])
            self.ctrl.sendto(ind, self.client_addr)

    def close(self):
        self.stop.set()
        self.thread.join(2)
        self.ctrl.close()
        self.relay_sock.close()


class TurnBrokerTests(unittest.TestCase):
    def test_broker_loads_env_file_mints_caches_and_forgets(self):
        calls = []

        class FakeResp(io.BytesIO):
            def __enter__(self):
                return self

            def __exit__(self, *a):
                return False

        def opener(req, timeout=8.0):
            calls.append((req.full_url, dict(req.header_items()), json.loads(req.data.decode())))
            payload = {
                'iceServers': [
                    {'urls': ['stun:stun.cloudflare.com:3478']},
                    {
                        'urls': [
                            'turn:turn.cloudflare.com:3478?transport=udp',
                            'turn:turn.cloudflare.com:3478?transport=tcp',
                            'turn:turn.cloudflare.com:443?transport=udp',
                        ],
                        'username': 'temp-user-1',
                        'credential': 'temp-cred-1',
                    },
                ]
            }
            return FakeResp(json.dumps(payload).encode())

        with tempfile.TemporaryDirectory() as td:
            env_file = Path(td) / 'turn.env'
            env_file.write_text('CF_TURN_KEY_ID=key123\nCF_TURN_API_TOKEN=tok_secret_xyz\n', encoding='utf-8')
            with mock.patch.dict(os.environ, {'CF_TURN_KEY_ID': '', 'CF_TURN_API_TOKEN': ''}):
                broker = mturn.TurnBroker(env_file=env_file, opener=opener)
        self.assertTrue(broker.enabled)
        c1 = broker.mint('0123456789abcdef', ttl=3600)
        c2 = broker.mint('0123456789abcdef', ttl=3600)   # cached
        self.assertEqual(len(calls), 1)
        self.assertEqual(c1, c2)
        self.assertEqual(c1['urls'], ['turn:turn.cloudflare.com:3478?transport=udp', 'turn:turn.cloudflare.com:443?transport=udp'])
        self.assertEqual(calls[0][0], 'https://rtc.live.cloudflare.com/v1/turn/keys/key123/credentials/generate-ice-servers')
        self.assertEqual(calls[0][1].get('Authorization'), 'Bearer tok_secret_xyz')
        self.assertEqual(calls[0][1].get('User-agent'), mturn.USER_AGENT)
        self.assertEqual(calls[0][2]['customIdentifier'], 'g-0123456789abcdef')
        broker.forget('0123456789abcdef')
        broker.mint('0123456789abcdef', ttl=3600)
        self.assertEqual(len(calls), 2)

    def test_broker_disabled_when_missing_keys(self):
        with mock.patch.dict(os.environ, {'CF_TURN_KEY_ID': '', 'CF_TURN_API_TOKEN': '', 'X4MP_TURN_ENV': '0'}):
            broker = mturn.TurnBroker()
        self.assertFalse(broker.enabled)
        with self.assertRaises(mturn.TurnError):
            broker.mint('0123456789abcdef')


class TurnHostBridgeTests(unittest.TestCase):
    def test_end_to_end_udp_and_channeldata_forwarding(self):
        fake = FakeTurnServer('u1', 'p1')
        self.addCleanup(fake.close)

        # Mock local host relay echoing packets back with b'ACK:' prefix
        relay_sock = socket.socket(socket.AF_INET, socket.SOCK_DGRAM)
        relay_sock.bind(('127.0.0.1', 0))
        relay_sock.settimeout(0.1)
        relay_port = relay_sock.getsockname()[1]
        relay_stop = threading.Event()
        relay_seen = []

        def relay_loop():
            while not relay_stop.is_set():
                try:
                    data, frm = relay_sock.recvfrom(4096)
                except socket.timeout:
                    continue
                except OSError:
                    break
                relay_seen.append((frm, data))
                relay_sock.sendto(b'ACK:' + data, frm)

        rt = threading.Thread(target=relay_loop, daemon=True)
        rt.start()
        self.addCleanup(lambda: (relay_stop.set(), rt.join(2), relay_sock.close()))

        creds = {
            'urls': [f'turn:127.0.0.1:{fake.port}?transport=udp'],
            'username': 'u1',
            'credential': 'p1',
            'ttl': 600,
        }
        bridge = lturn.TurnHostBridge(relay_port, creds, peers=['127.0.0.1'], log=lambda *a: None)
        self.addCleanup(bridge.close)
        self.assertEqual((bridge.relayed_ip, bridge.relayed_port), fake.relayed_addr)
        self.assertIn('127.0.0.1', fake.permissions)

        joiner = socket.socket(socket.AF_INET, socket.SOCK_DGRAM)
        joiner.settimeout(3.0)
        self.addCleanup(joiner.close)

        # First packet arrives via Data indication and triggers ChannelBind
        joiner.sendto(b'NGHI|first', fake.relayed_addr)
        got1, frm1 = joiner.recvfrom(4096)
        self.assertEqual(got1, b'ACK:NGHI|first')
        self.assertEqual(frm1, fake.relayed_addr)

        # Wait briefly for async ChannelBind confirmation, then verify ChannelData path
        deadline = time.monotonic() + 2.0
        while time.monotonic() < deadline and not bridge._chan_bound:
            time.sleep(0.02)
        self.assertTrue(bridge._chan_bound)

        joiner.sendto(b'NGIN|second', fake.relayed_addr)
        got2, _ = joiner.recvfrom(4096)
        self.assertEqual(got2, b'ACK:NGIN|second')
        self.assertGreaterEqual(bridge.stats['channel_rx'], 1)
        self.assertGreaterEqual(bridge.stats['channel_tx'], 1)

        bridge.close()
        # close sends the final datagram. The server processes it on its own thread.
        self.assertTrue(self.until(lambda: 0 in fake.refreshes), fake.refreshes)

    # A request counts when it is answered. Before, each counted when it was SENT: one lost renewal (or one answered 'stale
    # nonce') was next tried 200 s later, and the permission of 300 s ended in between: that player's X4 heard nothing for
    # up to 100 s, or for good when the bridge's first word about a new address was the lost one.

    def bridge(self, *peers):
        fake = FakeTurnServer('u1', 'p1')
        self.addCleanup(fake.close)
        self.rows = []
        made = lturn.TurnHostBridge(9, {'urls': [f'turn:127.0.0.1:{fake.port}?transport=udp'], 'username': 'u1',
                                        'credential': 'p1'}, peers=peers, log=self.rows.append)
        self.addCleanup(made.close)
        return fake, made

    def until(self, wanted, seconds=3.0):
        end = time.monotonic() + seconds
        while time.monotonic() < end and not wanted():
            time.sleep(0.02)
        return wanted()

    def test_a_lost_permission_request_goes_out_again(self):
        fake, bridge = self.bridge()
        fake.lose[lturn.MSG_CREATE_PERM_REQ] = 1
        bridge.allow_peer('198.51.100.7')
        self.assertTrue(self.until(lambda: '198.51.100.7' in fake.permissions))
        self.assertTrue(self.until(lambda: any('permission request was answered after' in r for r in self.rows)), self.rows)
        self.assertFalse([r for r in self.rows if '198.51.100.7' in r])   # no player's address in a row

    def test_a_lost_renewal_of_a_permission_goes_out_again(self):
        fake, bridge = self.bridge('198.51.100.7')
        fake.permissions.clear()                       # the server's 300 s are over
        fake.lose[lturn.MSG_CREATE_PERM_REQ] = 1
        bridge._allowed_ips['198.51.100.7'] = time.monotonic() - lturn.PERM_REFRESH_S
        self.assertTrue(self.until(lambda: '198.51.100.7' in fake.permissions))
        self.assertEqual(fake.asked.count(lturn.MSG_CREATE_PERM_REQ), 3)
        time.sleep(1.3)                                # answered: not asked again before it runs out
        self.assertEqual(fake.asked.count(lturn.MSG_CREATE_PERM_REQ), 3)

    def test_a_permission_refused_for_an_old_nonce_goes_out_again_with_the_new_one(self):
        fake, bridge = self.bridge('198.51.100.7')
        fake.permissions.clear()
        fake.nonce = 'nonce-of-the-next-hour'
        bridge._allowed_ips['198.51.100.7'] = time.monotonic() - lturn.PERM_REFRESH_S
        self.assertTrue(self.until(lambda: '198.51.100.7' in fake.permissions))

    def test_a_lost_channel_request_goes_out_again(self):
        fake, bridge = self.bridge('127.0.0.1')
        fake.lose[lturn.MSG_CHANNEL_BIND_REQ] = 1
        joiner = socket.socket(socket.AF_INET, socket.SOCK_DGRAM)
        self.addCleanup(joiner.close)
        joiner.sendto(b'NGHI|first', fake.relayed_addr)
        self.assertTrue(self.until(lambda: bridge._chan_bound))
        self.assertEqual(fake.asked.count(lturn.MSG_CHANNEL_BIND_REQ), 2)

    def test_a_lost_renewal_of_the_lifetime_goes_out_again(self):
        fake, bridge = self.bridge()
        fake.lose[lturn.MSG_REFRESH_REQ] = 1
        bridge._last_refresh = time.monotonic() - 300.0
        self.assertTrue(self.until(lambda: fake.refreshes))

    def test_one_refused_address_does_not_hold_up_the_others(self):
        fake, bridge = self.bridge()
        fake.forbidden.add('10.0.0.9')
        for ip in ('10.0.0.9', '198.51.100.7', '198.51.100.8'):
            bridge.allow_peer(ip)
        self.assertTrue(self.until(lambda: {'198.51.100.7', '198.51.100.8'} <= fake.permissions))
        time.sleep(1.3)
        self.assertEqual([r for r in self.rows if 'refused' in r], ['turn: the permission request was refused (403 Forbidden)'])
        self.assertEqual(fake.asked.count(lturn.MSG_CREATE_PERM_REQ), 3)   # the refused one again after ASK_SLOW_S only

    def test_a_channel_nobody_renewed_is_not_used_any_more(self):
        fake, bridge = self.bridge('127.0.0.1')
        joiner = socket.socket(socket.AF_INET, socket.SOCK_DGRAM)
        self.addCleanup(joiner.close)
        joiner.sendto(b'NGHI|first', fake.relayed_addr)
        self.assertTrue(self.until(lambda: bridge._chan_bound))
        fake.lose[lturn.MSG_CHANNEL_BIND_REQ] = 10**6
        channel = next(iter(bridge._chan_bound))
        bridge._chan_bound_at[channel] = time.monotonic() - lturn.CHAN_LIFE_S
        self.assertTrue(self.until(lambda: not bridge._chan_bound))
        fake.lose.clear()
        self.assertTrue(self.until(lambda: bridge._chan_bound))


class MasterTurnApiTests(unittest.TestCase):
    def test_master_turn_endpoint_and_turn_path_start_without_vps_relay(self):
        fake_broker = mock.Mock()
        fake_broker.enabled = True
        fake_broker.mint.return_value = {
            'urls': ['turn:127.0.0.1:3478?transport=udp'],
            'username': 'u-test',
            'credential': 'c-test',
            'ttl': 3600,
        }
        with tempfile.TemporaryDirectory() as td:
            opts = mserver.MasterOptions(
                bind='127.0.0.1',
                http_port=0,
                echo_port=0,
                relay_ports=(47400, 47404),
                data=Path(td),
                public_host='127.0.0.1',
                turn_broker=fake_broker,
            )
            master = mserver.Master(opts, log=lambda *a: None)
            master.start()
            self.addCleanup(master.close)

            client = masterclient.MasterClient(f'http://127.0.0.1:{master.http_port}')
            health = client.health()
            self.assertTrue(health.get('turn'))

            created = client.create_game('TURN Game', False, '0.28.14-test', 2, 'a' * 64, want='auto', adaptive=True)
            self.assertTrue(created.get('turn'))
            gid, secret = created['game_id'], created['secret']

            joined = client.join(gid, '0.28.14-test', code=created['code'])
            ticket = joined['ticket']
            client.ready(gid, ticket, page=True)

            # Non-host ticket is refused on /turn
            with self.assertRaises(masterclient.MasterError) as err:
                client.turn_credentials(gid, ticket)
            self.assertEqual(err.exception.status, 403)

            # Host secret gets short-lived TURN creds + peer list
            turn_ans = client.turn_credentials(gid, secret)
            self.assertEqual(turn_ans['turn']['username'], 'u-test')
            self.assertEqual(turn_ans['peers'], ['127.0.0.1'])

            # Host starts with its TURN relayed endpoint -> master picks mode='relay', path='turn' with 0 VPS relays
            started = client.start(gid, secret, page=True, turn={'host': '104.30.148.126', 'port': 23285})
            self.assertEqual(started['mode'], 'relay')
            self.assertEqual(started['path'], 'turn')
            self.assertEqual(master.pool.running(), 0)

            # Host lobby poll sees start (with path='turn') AND peer IP for CreatePermission
            host_lobby = client.lobby(gid, created['host_ticket'], since=0, wait=0)
            self.assertEqual(host_lobby['start']['mode'], 'relay')
            self.assertEqual(host_lobby['start']['path'], 'turn')
            self.assertEqual(host_lobby['start']['relay']['host'], '104.30.148.126')
            self.assertEqual(host_lobby['start']['relay']['port'], 23285)
            self.assertEqual(host_lobby['start']['relay']['adaptive'], True)
            p2_row = [r for r in host_lobby['players'] if r['slot'] == 2][0]
            self.assertEqual(p2_row['ip'], '127.0.0.1')

            # checked_start preserves path='turn'
            checked = netplay.checked_start(host_lobby['start'])
            self.assertEqual((checked['mode'], checked['path'], checked['host'], checked['port']),
                             ('relay', 'turn', '104.30.148.126', 23285))

            # Clean delete forgets TURN cache entry
            client.delete(gid, secret)
            fake_broker.forget.assert_called_with(gid)


class PrepareTurnErrorTests(unittest.TestCase):
    def _make_host(self):
        from lockstep.launcher import nethost
        logs = []
        host = object.__new__(nethost.HostJob)
        host.flow = mock.Mock(
            net={'masterclient': masterclient},
            config=mock.Mock(port=47000, relay_only=False),
            log=logs.append,
        )
        game = {'game_id': '0123456789abcdef', 'secret': 's' * 32, 'network': {'mode': 'relay'},
                'open': False, 'auto_open_promoted': [], 'turn_available': True}
        return host, game, logs

    def test_prepare_turn_catches_turn_timeout_master_error_and_oserror(self):
        """prepare_turn must unpack netplay.master_error_types(self.net) so TurnClientError, MasterError,
        and OSError fall back cleanly to the master server relay instead of raising TypeError."""
        host, game, logs = self._make_host()
        master = mock.Mock()
        master.turn_credentials.return_value = {
            'turn': {'urls': ['turn:127.0.0.1:3478?transport=udp'], 'username': 'u', 'credential': 'p'},
            'peers': ['127.0.0.1'],
        }
        with mock.patch.dict(os.environ, {'X4MP_NO_TURN': ''}):
            # 1) Cloudflare TURN allocation times out -> TurnClientError caught cleanly
            with mock.patch.object(lturn, 'TurnHostBridge', side_effect=lturn.TurnClientError('all TURN endpoints failed (timed out)')):
                self.assertIsNone(host.prepare_turn(master, game))
            self.assertTrue(any('falling back to master server relay' in line and 'timed out' in line for line in logs), logs)

            # 2) MasterError from master.turn_credentials -> caught cleanly
            logs.clear()
            master.turn_credentials.side_effect = masterclient.MasterError(503, 'turn_unavailable', 'TURN down')
            self.assertIsNone(host.prepare_turn(master, game))
            self.assertTrue(any('falling back to master server relay' in line for line in logs), logs)

            # 3) OSError from TurnHostBridge -> caught cleanly
            logs.clear()
            master.turn_credentials.side_effect = None
            with mock.patch.object(lturn, 'TurnHostBridge', side_effect=OSError('network unreachable')):
                self.assertIsNone(host.prepare_turn(master, game))
            self.assertTrue(any('falling back to master server relay' in line and 'network unreachable' in line for line in logs), logs)


if __name__ == '__main__':
    unittest.main()
