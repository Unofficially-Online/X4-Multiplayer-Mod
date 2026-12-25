"""RFC 5766 UDP TURN client and local host-relay bridge (stdlib only).

Used when a host is behind CGNAT / double NAT and cannot accept direct inbound UDP on port 47000:
  1. `TurnHostBridge` opens one UDP allocation on Cloudflare Realtime TURN (`turn.cloudflare.com:3478` or `:443`).
  2. The host publishes the allocation's `XOR-RELAYED-ADDRESS` (`relayed_ip:relayed_port`) to the master server.
  3. Joiners' X4 clients send normal raw UDP packets straight to `relayed_ip:relayed_port` (zero changes in X4/DLL).
  4. `TurnHostBridge` grants `CreatePermission` for every joiner's public IP, binds a 4-byte `ChannelData` channel
     (`0x4000+`) on first packet from each `(peer_ip, peer_port)`, and forwards between Cloudflare TURN and a dedicated
     local loopback UDP socket talking to the host's local `native_gate_relay.py` (`127.0.0.1:<local_port>`).
  5. Allocation lifetime, permissions (300s RFC expiry), and channel bindings (600s RFC expiry) are automatically
     refreshed in the single I/O loop thread for multi-hour sessions. A request counts when its answer is here: it goes out
     again every second until then (UDP loses packets; one lost renewal used to close a player's line for minutes).
"""
from __future__ import annotations

import hashlib
import hmac
import os
import re
import select
import socket
import struct
import threading
import time
from urllib.parse import urlparse

STUN_MAGIC = 0x2112A442

# STUN / TURN message types (RFC 5389 / RFC 5766)
MSG_ALLOCATE_REQ = 0x0003
MSG_ALLOCATE_OK = 0x0103
MSG_ALLOCATE_ERR = 0x0113
MSG_REFRESH_REQ = 0x0004
MSG_REFRESH_OK = 0x0104
MSG_REFRESH_ERR = 0x0114
MSG_CREATE_PERM_REQ = 0x0008
MSG_CREATE_PERM_OK = 0x0108
MSG_CREATE_PERM_ERR = 0x0118
MSG_CHANNEL_BIND_REQ = 0x0009
MSG_CHANNEL_BIND_OK = 0x0109
MSG_CHANNEL_BIND_ERR = 0x0119
MSG_SEND_IND = 0x0016
MSG_DATA_IND = 0x0017

# STUN / TURN attributes
ATTR_USERNAME = 0x0006
ATTR_MESSAGE_INTEGRITY = 0x0008
ATTR_ERROR_CODE = 0x0009
ATTR_CHANNEL_NUMBER = 0x000C
ATTR_LIFETIME = 0x000D
ATTR_XOR_PEER_ADDRESS = 0x0012
ATTR_DATA = 0x0013
ATTR_REALM = 0x0014
ATTR_NONCE = 0x0015
ATTR_XOR_RELAYED_ADDRESS = 0x0016
ATTR_REQUESTED_TRANSPORT = 0x0019
ATTR_XOR_MAPPED_ADDRESS = 0x0020

TRANSPORT_UDP = b'\x11\x00\x00\x00'
CHANNEL_MIN = 0x4000
CHANNEL_MAX = 0x7FFE
DEFAULT_LIFETIME_S = 600
PERM_REFRESH_S = 200.0     # RFC 5766 permissions expire after 300 s
CHAN_REFRESH_S = 420.0     # RFC 5766 channel bindings expire after 600 s
CHAN_LIFE_S = 590.0        # a binding not renewed for this long is not used any more: Send indications carry the packets
ASK_AGAIN_S = 1.0          # an unanswered request (lifetime, permission, channel) goes out again after this,
ASK_QUICK = 10             # after this many of them (or a refusal) only every
ASK_SLOW_S = 5.0
IPV4_RE = re.compile(r'^(?:\d{1,3}\.){3}\d{1,3}$')


class TurnClientError(RuntimeError):
    """TURN allocation or protocol failure."""


def _pad4(data: bytes) -> bytes:
    rem = (-len(data)) & 3
    return data + (b'\x00' * rem) if rem else data


def pack_attr(attr_type: int, value: bytes) -> bytes:
    return struct.pack('!HH', attr_type, len(value)) + _pad4(value)


def pack_xor_addr(ip: str, port: int) -> bytes:
    ip_int = struct.unpack('!I', socket.inet_aton(ip))[0] ^ STUN_MAGIC
    return struct.pack('!BBHI', 0, 1, (port & 0xFFFF) ^ (STUN_MAGIC >> 16), ip_int)


def unpack_xor_addr(value: bytes) -> tuple[str, int] | None:
    if len(value) < 8 or value[1] != 1:
        return None
    port = struct.unpack('!H', value[2:4])[0] ^ (STUN_MAGIC >> 16)
    ip_int = struct.unpack('!I', value[4:8])[0] ^ STUN_MAGIC
    return socket.inet_ntoa(struct.pack('!I', ip_int)), port


def md5_key(username: str, realm: str, password: str) -> bytes:
    return hashlib.md5(f'{username}:{realm}:{password}'.encode('utf-8')).digest()


def build_message(msg_type: int, txid: bytes, attrs: list[bytes], key: bytes | None = None) -> bytes:
    body = b''.join(attrs)
    if key is not None:
        hdr = struct.pack('!HHI12s', msg_type, len(body) + 24, STUN_MAGIC, txid)
        integrity = hmac.new(key, hdr + body, hashlib.sha1).digest()
        body += pack_attr(ATTR_MESSAGE_INTEGRITY, integrity)
    return struct.pack('!HHI12s', msg_type, len(body), STUN_MAGIC, txid) + body


def parse_message(packet: bytes) -> tuple[int, bytes, dict[int, bytes]] | None:
    if len(packet) < 20:
        return None
    msg_type, length, magic, txid = struct.unpack('!HHI12s', packet[:20])
    if magic != STUN_MAGIC or 20 + length > len(packet):
        return None
    attrs: dict[int, bytes] = {}
    i = 20
    end = 20 + length
    while i + 4 <= end:
        atype, alen = struct.unpack('!HH', packet[i:i + 4])
        vstart = i + 4
        vend = vstart + alen
        if vend > end:
            break
        if atype not in attrs:
            attrs[atype] = packet[vstart:vend]
        i = vstart + ((alen + 3) & ~3)
    return msg_type, txid, attrs


def parse_error_code(attrs: dict[int, bytes]) -> tuple[int, str]:
    raw = attrs.get(ATTR_ERROR_CODE)
    if not raw or len(raw) < 4:
        return 0, ''
    code = (raw[2] & 0x07) * 100 + raw[3]
    reason = raw[4:].decode('utf-8', 'replace')
    return code, reason


def parse_turn_udp_endpoints(urls) -> list[tuple[str, int]]:
    """Extract ordered (host, port) UDP TURN endpoints from ICE URLs (preferring 3478, then 443, then others)."""
    if isinstance(urls, str):
        urls = [urls]
    seen: set[tuple[str, int]] = set()
    found: list[tuple[str, int]] = []
    for raw in urls or ():
        if not isinstance(raw, str):
            continue
        text = raw.strip()
        if not text.startswith('turn:') or 'transport=tcp' in text:
            continue
        rest = text[5:].split('?', 1)[0]
        if rest.startswith('['):
            continue   # IPv4 only
        host, colon, port_s = rest.rpartition(':')
        if not colon:
            host, port = rest, 3478
        else:
            if not port_s.isdigit():
                continue
            port = int(port_s)
        host = host.strip()
        if not host or not (0 < port < 65536):
            continue
        pair = (host, port)
        if pair not in seen:
            seen.add(pair)
            found.append(pair)
    # Prefer 3478 then 443 then remaining ports
    found.sort(key=lambda hp: (0 if hp[1] == 3478 else 1 if hp[1] == 443 else 2, hp[1]))
    return found


def _auth_attrs(username: str, realm: str, nonce: str) -> list[bytes]:
    return [
        pack_attr(ATTR_USERNAME, username.encode('utf-8')),
        pack_attr(ATTR_REALM, realm.encode('utf-8')),
        pack_attr(ATTR_NONCE, nonce.encode('utf-8')),
    ]


def _resolve_ipv4(host: str) -> str:
    if IPV4_RE.fullmatch(host):
        return host
    return socket.gethostbyname(host)


class TurnHostBridge:
    """UDP TURN allocation bridging remote joiners <-> local host relay (`127.0.0.1:<local_relay_port>`).

    Starts its own daemon I/O thread after synchronously obtaining the TURN `XOR-RELAYED-ADDRESS`, so `relayed_ip`
    and `relayed_port` are immediately ready when `__init__` returns.
    """

    def __init__(self, local_relay_port: int, creds: dict, peers=(), *, local_host: str = '127.0.0.1',
                 timeout: float = 4.0, log=print):
        self.local_host = local_host
        self.local_relay_port = int(local_relay_port)
        self.username = str(creds.get('username') or '')
        self.credential = str(creds.get('credential') or '')
        self.endpoints = parse_turn_udp_endpoints(creds.get('urls') or ())
        self.log = log
        if not (self.username and self.credential and self.endpoints):
            raise TurnClientError('TURN credentials missing username, credential, or UDP URLs')

        self.sock: socket.socket | None = None
        self.server_addr: tuple[str, int] = ('', 0)
        self.realm: str = ''
        self.nonce: str = ''
        self.key: bytes = b''
        self.lifetime: int = DEFAULT_LIFETIME_S
        self.relayed_ip: str = ''
        self.relayed_port: int = 0
        self.mapped_addr: tuple[str, int] | None = None

        self._stop = threading.Event()
        self._lock = threading.Lock()
        self._allowed_ips: dict[str, float] = {}           # peer_ip -> when its permission was last granted (0.0: not yet)
        self._peer_to_chan: dict[tuple[str, int], int] = {}
        self._chan_to_peer: dict[int, tuple[str, int]] = {}
        self._chan_bound: set[int] = set()                 # confirmed 0x109 channels
        self._chan_bound_at: dict[int, float] = {}
        # The requests without an answer: ('lifetime', 0), ('permission', ip) or ('channel', number) -> [first sent, last sent,
        # times sent, refusals named]; and which of them a transaction id belongs to.
        self._asks: dict[tuple, list] = {}
        self._asked: dict[bytes, tuple] = {}
        self._peer_socks: dict[tuple[str, int], socket.socket] = {}
        self._sock_to_peer: dict[socket.socket, tuple[str, int]] = {}
        self._next_channel: int = CHANNEL_MIN
        self._last_refresh: float = 0.0
        self.stats = {'rx_turn': 0, 'tx_turn': 0, 'channel_rx': 0, 'channel_tx': 0, 'asked_again': 0}

        # Synchronously allocate on the first reachable TURN endpoint
        self._allocate(timeout=timeout)
        for ip in peers or ():
            ip_s = str(ip or '').strip()
            if IPV4_RE.fullmatch(ip_s):
                self._allowed_ips[ip_s] = 0.0
        self._send_initial_permissions(timeout=min(timeout, 2.5))

        self.sock.setblocking(False)
        self._thread = threading.Thread(target=self._run, name='turn-host-bridge', daemon=True)
        self._thread.start()

    def _allocate(self, timeout: float) -> None:
        last_err: Exception | None = None
        for host, port in self.endpoints:
            sock = socket.socket(socket.AF_INET, socket.SOCK_DGRAM)
            sock.settimeout(timeout)
            try:
                server_ip = _resolve_ipv4(host)
                addr = (server_ip, port)
                # 1. Unauthenticated Allocate -> 401 with REALM + NONCE
                tx1 = os.urandom(12)
                sock.sendto(build_message(MSG_ALLOCATE_REQ, tx1, [pack_attr(ATTR_REQUESTED_TRANSPORT, TRANSPORT_UDP)]), addr)
                data, _ = sock.recvfrom(2048)
                parsed = parse_message(data)
                if not parsed:
                    raise TurnClientError('invalid STUN response to initial Allocate')
                mtype, rtx, attrs = parsed
                if mtype == MSG_ALLOCATE_ERR and ATTR_REALM in attrs and ATTR_NONCE in attrs:
                    realm = attrs[ATTR_REALM].decode('utf-8', 'replace')
                    nonce = attrs[ATTR_NONCE].decode('utf-8', 'replace')
                else:
                    code, reason = parse_error_code(attrs)
                    raise TurnClientError(f'unexpected Allocate challenge ({hex(mtype)}, {code} {reason})')
                key = md5_key(self.username, realm, self.credential)
                # 2. Authenticated Allocate
                tx2 = os.urandom(12)
                req = build_message(
                    MSG_ALLOCATE_REQ,
                    tx2,
                    [pack_attr(ATTR_REQUESTED_TRANSPORT, TRANSPORT_UDP), *_auth_attrs(self.username, realm, nonce)],
                    key=key,
                )
                sock.sendto(req, addr)
                data, _ = sock.recvfrom(2048)
                parsed = parse_message(data)
                if not parsed:
                    raise TurnClientError('invalid STUN response to authenticated Allocate')
                mtype, rtx, attrs = parsed
                if mtype != MSG_ALLOCATE_OK:
                    code, reason = parse_error_code(attrs)
                    raise TurnClientError(f'TURN Allocate failed ({code} {reason})')
                relayed = unpack_xor_addr(attrs.get(ATTR_XOR_RELAYED_ADDRESS, b''))
                if not relayed:
                    raise TurnClientError('TURN Allocate response missing XOR-RELAYED-ADDRESS')
                life_raw = attrs.get(ATTR_LIFETIME)
                lifetime = struct.unpack('!I', life_raw)[0] if life_raw and len(life_raw) == 4 else DEFAULT_LIFETIME_S
                self.sock = sock
                self.server_addr = addr
                self.realm = realm
                self.nonce = nonce
                self.key = key
                self.lifetime = max(60, min(3600, lifetime))
                self.relayed_ip, self.relayed_port = relayed
                self.mapped_addr = unpack_xor_addr(attrs.get(ATTR_XOR_MAPPED_ADDRESS, b''))
                self._last_refresh = time.monotonic()
                self.log(f'turn: allocated {self.relayed_ip}:{self.relayed_port} via {host}:{port} '
                         f'(lifetime {self.lifetime}s)')
                return
            except (OSError, TurnClientError) as err:
                sock.close()
                last_err = err
                self.log(f'turn: {host}:{port} failed ({err})')
        raise TurnClientError(f'all TURN endpoints failed ({last_err})')

    def _send_initial_permissions(self, timeout: float) -> None:
        """Synchronously grant initial peer permissions before the host publishes its relayed address."""
        ips = sorted(self._allowed_ips)
        if not ips or self.sock is None:
            return
        self.sock.settimeout(timeout)
        attrs = [pack_attr(ATTR_XOR_PEER_ADDRESS, pack_xor_addr(ip, 0)) for ip in ips[:16]]
        tx = os.urandom(12)
        pkt = build_message(MSG_CREATE_PERM_REQ, tx, attrs + _auth_attrs(self.username, self.realm, self.nonce), key=self.key)
        try:
            self.sock.sendto(pkt, self.server_addr)
            data, _ = self.sock.recvfrom(2048)
            parsed = parse_message(data)
            if parsed and parsed[0] == MSG_CREATE_PERM_OK:
                now = time.monotonic()
                for ip in ips[:16]:
                    self._allowed_ips[ip] = now
            elif parsed and parsed[0] == MSG_CREATE_PERM_ERR:
                code, _ = parse_error_code(parsed[2])
                if code == 438 and ATTR_NONCE in parsed[2]:
                    self.nonce = parsed[2][ATTR_NONCE].decode('utf-8', 'replace')
        except OSError:
            pass

    def allow_peer(self, ip: str) -> None:
        """Authorize a joiner's public IPv4 to send UDP datagrams to this TURN allocation."""
        ip_s = str(ip or '').strip()
        if not IPV4_RE.fullmatch(ip_s):
            return
        with self._lock:
            self._allowed_ips.setdefault(ip_s, 0.0)

    def _ask(self, key: tuple, now: float) -> None:
        """Send the request of key (_asks), the first time or again."""
        if self.sock is None:
            return
        kind, what = key
        ask = self._asks.setdefault(key, [now, now, 0, set()])
        ask[1] = now
        ask[2] += 1
        self.stats['asked_again'] += ask[2] > 1
        if ask[2] == ASK_QUICK:
            self.log(f'turn: no answer to the {kind} request for {now - ask[0]:.0f} s ({ask[2]} times asked)')
        tx = os.urandom(12)
        self._asked[tx] = key
        if len(self._asked) > 256:
            del self._asked[next(iter(self._asked))]
        if kind == 'lifetime':
            msg, attrs = MSG_REFRESH_REQ, [pack_attr(ATTR_LIFETIME, struct.pack('!I', int(self.lifetime)))]
        elif kind == 'permission':   # one address a request: a server refuses a request whole for one address in it
            msg, attrs = MSG_CREATE_PERM_REQ, [pack_attr(ATTR_XOR_PEER_ADDRESS, pack_xor_addr(what, 0))]
        else:
            msg, attrs = MSG_CHANNEL_BIND_REQ, [pack_attr(ATTR_CHANNEL_NUMBER, struct.pack('!HH', what, 0)),
                                                pack_attr(ATTR_XOR_PEER_ADDRESS, pack_xor_addr(*self._chan_to_peer[what]))]
        attrs += _auth_attrs(self.username, self.realm, self.nonce)
        try:
            self.sock.sendto(build_message(msg, tx, attrs, key=self.key), self.server_addr)
        except OSError:
            pass

    def _ask_if_due(self, key: tuple, now: float) -> None:
        ask = self._asks.get(key)
        if ask is None or now - ask[1] >= (ASK_AGAIN_S if ask[2] < ASK_QUICK else ASK_SLOW_S):
            self._ask(key, now)

    def _granted(self, txid: bytes, now: float) -> None:
        """The server said yes to the request of txid: only now it counts as renewed."""
        key = self._asked.get(txid)
        if key is None:
            return
        self._asked = {tx: k for tx, k in self._asked.items() if k != key}
        first, _, times, _ = self._asks.pop(key)
        kind, what = key
        if times > 1:
            self.log(f'turn: the {kind} request was answered after {now - first:.1f} s ({times} times asked)')
        if kind == 'lifetime':
            self._last_refresh = now
        elif kind == 'permission':
            with self._lock:
                self._allowed_ips[what] = now
        else:
            self._chan_bound.add(what)
            self._chan_bound_at[what] = now

    def _refused(self, txid: bytes, attrs: dict[int, bytes], now: float) -> None:
        """The server said no: with a new nonce (438) the same request again at once, else a row and the slow pace."""
        key = self._asked.pop(txid, None)
        code, reason = parse_error_code(attrs)
        fresh = ''
        if code == 438 and ATTR_NONCE in attrs:
            fresh = attrs[ATTR_NONCE].decode('utf-8', 'replace')
            self.nonce = fresh
        ask = self._asks.get(key)
        if ask is None:
            return
        if fresh and ask[2] < ASK_QUICK:
            self._ask(key, now)
            return
        ask[2] = max(ask[2], ASK_QUICK)
        if code not in ask[3]:
            ask[3].add(code)
            self.log(f'turn: the {key[0]} request was refused ({code} {reason})')

    def _send_release(self) -> None:
        """Give the allocation back (lifetime 0); nobody waits for the answer."""
        attrs = [pack_attr(ATTR_LIFETIME, struct.pack('!I', 0)), *_auth_attrs(self.username, self.realm, self.nonce)]
        self.sock.sendto(build_message(MSG_REFRESH_REQ, os.urandom(12), attrs, key=self.key), self.server_addr)

    def _ensure_peer_channel(self, peer: tuple[str, int]) -> socket.socket:
        psock = self._peer_socks.get(peer)
        if psock is None:
            psock = socket.socket(socket.AF_INET, socket.SOCK_DGRAM)
            psock.bind((self.local_host, 0))
            psock.setblocking(False)
            self._peer_socks[peer] = psock
            self._sock_to_peer[psock] = peer
            ch = self._next_channel
            self._next_channel = CHANNEL_MIN if ch >= CHANNEL_MAX else ch + 1
            self._peer_to_chan[peer] = ch
            self._chan_to_peer[ch] = peer
            self._chan_bound_at[ch] = 0.0
            self._ask(('channel', ch), time.monotonic())
        return psock

    def _forward_to_relay(self, peer: tuple[str, int], payload: bytes) -> None:
        psock = self._ensure_peer_channel(peer)
        try:
            psock.sendto(payload, (self.local_host, self.local_relay_port))
            self.stats['rx_turn'] += 1
        except OSError:
            pass

    def _forward_to_turn(self, peer: tuple[str, int], payload: bytes) -> None:
        if self.sock is None:
            return
        ch = self._peer_to_chan.get(peer)
        try:
            if ch is not None and ch in self._chan_bound:
                self.sock.sendto(struct.pack('!HH', ch, len(payload)) + payload, self.server_addr)
                self.stats['channel_tx'] += 1
            else:
                tx = os.urandom(12)
                attrs = [
                    pack_attr(ATTR_XOR_PEER_ADDRESS, pack_xor_addr(peer[0], peer[1])),
                    pack_attr(ATTR_DATA, payload),
                ]
                self.sock.sendto(build_message(MSG_SEND_IND, tx, attrs), self.server_addr)
            self.stats['tx_turn'] += 1
        except OSError:
            pass

    def _handle_turn_packet(self, packet: bytes) -> None:
        if len(packet) < 4:
            return
        # ChannelData (RFC 5766 §11.4): top 2 bits == 01 (0x4000..0x7FFF)
        if (packet[0] & 0xC0) == 0x40:
            ch, length = struct.unpack('!HH', packet[:4])
            if 4 + length <= len(packet):
                peer = self._chan_to_peer.get(ch)
                if peer is not None:
                    self.stats['channel_rx'] += 1
                    self._forward_to_relay(peer, packet[4:4 + length])
            return
        parsed = parse_message(packet)
        if not parsed:
            return
        mtype, txid, attrs = parsed
        if mtype == MSG_DATA_IND:
            peer = unpack_xor_addr(attrs.get(ATTR_XOR_PEER_ADDRESS, b''))
            data = attrs.get(ATTR_DATA)
            if peer is not None and data is not None:
                self._forward_to_relay(peer, data)
        elif mtype in (MSG_REFRESH_OK, MSG_CREATE_PERM_OK, MSG_CHANNEL_BIND_OK):
            self._granted(txid, time.monotonic())
        elif mtype in (MSG_REFRESH_ERR, MSG_CREATE_PERM_ERR, MSG_CHANNEL_BIND_ERR):
            self._refused(txid, attrs, time.monotonic())

    def _housekeep(self, now: float) -> None:
        """Ask for what is new or runs out, and again for what was not answered (_ask_if_due)."""
        # 1. The allocation's lifetime, well before its end
        if now - self._last_refresh >= min(self.lifetime * 0.5, 240.0):
            self._ask_if_due(('lifetime', 0), now)
        # 2. The permissions (RFC 5766: 300 s)
        with self._lock:
            due = [ip for ip, at in self._allowed_ips.items() if at <= 0.0 or now - at >= PERM_REFRESH_S]
        for ip in due:
            self._ask_if_due(('permission', ip), now)
        # 3. The channels (600 s)
        for ch, at in list(self._chan_bound_at.items()):
            if at <= 0.0 or now - at >= CHAN_REFRESH_S:
                self._ask_if_due(('channel', ch), now)
            if now - at >= CHAN_LIFE_S:
                self._chan_bound.discard(ch)

    def _run(self) -> None:
        while not self._stop.is_set() and self.sock is not None:
            sockets = [self.sock, *self._sock_to_peer.keys()]
            try:
                readable, _, _ = select.select(sockets, [], [], 0.05)
            except (OSError, ValueError):
                break
            for s in readable:
                if s is self.sock:
                    while True:
                        try:
                            pkt, _ = self.sock.recvfrom(65535)
                        except BlockingIOError:
                            break
                        except OSError:
                            break
                        self._handle_turn_packet(pkt)
                else:
                    peer = self._sock_to_peer.get(s)
                    if peer is None:
                        continue
                    while True:
                        try:
                            pkt, _ = s.recvfrom(65535)
                        except BlockingIOError:
                            break
                        except OSError:
                            break
                        self._forward_to_turn(peer, pkt)
            self._housekeep(time.monotonic())

    def close(self) -> None:
        if self._stop.is_set():
            return
        self._stop.set()
        if getattr(self, '_thread', None) is not None:
            self._thread.join(2.0)
        if self.sock is not None:
            try:
                self.sock.setblocking(True)
                self._send_release()
            except OSError:
                pass
            try:
                self.sock.close()
            except OSError:
                pass
            self.sock = None
        for psock in list(self._peer_socks.values()):
            try:
                psock.close()
            except OSError:
                pass
        self._peer_socks.clear()
        self._sock_to_peer.clear()
