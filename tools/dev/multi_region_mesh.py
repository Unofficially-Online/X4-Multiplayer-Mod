"""Multi-region US+EU P2P, CGNAT-proof relay mesh daemon & per-pair path selector.

Standalone, zero-external-dependency Python 3.12 module implementing:
  * Dual-server NAT classification (`NatKind`: OPEN, CONE, SYMMETRIC_CGNAT, UNKNOWN)
    by comparing observed external (ip, port) reflections from two distinct regional
    servers (e.g. US + EU) probed from the same local UDP socket.
  * `RegionRelayNode`: authenticated UDP relay daemon supporting:
      - Observed-endpoint reflection (`PING` -> `PONG`, strictly anti-amplifying)
      - Authenticated client registration & 15 s CGNAT keepalives
      - Tier 2 Regional Hairpin forwarding (same-region peers stay local: 0 packets to remote region)
      - Tier 3 Persistent authenticated cross-region UDP bridge (`US <-> EU`) with peer directory sync
      - Per-IP & global token-bucket rate limiting and strict anti-spoofing (silent drop on bad auth)
  * `PairPathSelector`: per-pair 3-tier path scoring & hysteresis:
      1. Tier 1: Direct P2P UDP (`paths_punch` / `NGDIR` style)
      2. Tier 2: Nearest Regional Hairpin Relay (US or EU)
      3. Tier 3: Cross-Region Server-to-Server Bridge (`US <-> EU`)
      With immediate zero-disconnect failover if Direct P2P or one regional server drops.
  * `MeshPeerClient`: UDP mesh peer helper for probing, registering, direct punching,
    and routing packets through the 3-tier mesh (used in tests and standalone tooling).

CLI usage:
  US server:
    python tools/dev/multi_region_mesh.py --region us --listen 0.0.0.0:47300 \\
        --peer-server <EU_IP>:47300 --secret <64-hex-token>
  EU server:
    python tools/dev/multi_region_mesh.py --region eu --listen 0.0.0.0:47300 \\
        --peer-server <US_IP>:47300 --secret <64-hex-token>
"""
from __future__ import annotations

import argparse
from dataclasses import dataclass, field
from enum import Enum
import hashlib
import hmac
import ipaddress
import secrets
import select
import socket
import threading
import time
from typing import Callable, Optional

MAGIC = b'X4M1'
MAC_BYTES = 16
MAX_DATAGRAM = 1400
PING_MIN_BYTES = 96
DEFAULT_KEEPALIVE_S = 15.0
DEFAULT_CLIENT_TTL_S = 60.0
DEFAULT_BRIDGE_PING_S = 5.0
DEFAULT_BRIDGE_TIMEOUT_S = 15.0
DEFAULT_DIRECT_QUIET_S = 2.0      # matches paths_punch.rs QUIET_MS = 2000
DEFAULT_HYSTERESIS_MS = 12.0
DEFAULT_DIRECT_BONUS_MS = 5.0
DEFAULT_SWITCH_CONFIRMATIONS = 2

_PRIVATE_NETS = tuple(
    ipaddress.IPv4Network(net)
    for net in (
        '10.0.0.0/8',
        '172.16.0.0/12',
        '192.168.0.0/16',
        '100.64.0.0/10',   # RFC 6598 Carrier-Grade NAT shared space
        '169.254.0.0/16',
    )
)
_CGNAT_NET = ipaddress.IPv4Network('100.64.0.0/10')

Address = tuple[str, int]


class NatKind(str, Enum):
    """NAT mapping classification from dual-server observed-endpoint comparison."""

    OPEN = 'open'
    CONE = 'cone'
    SYMMETRIC_CGNAT = 'symmetric_cgnat'
    UNKNOWN = 'unknown'


class PathTier(str, Enum):
    """3-tier routing hierarchy for a peer pair."""

    DIRECT_P2P = 'direct_p2p'
    REGIONAL_RELAY = 'regional_relay'
    CROSS_REGION_BRIDGE = 'cross_region_bridge'
    UNREACHABLE = 'unreachable'


def is_private_or_cgnat(ip: str) -> bool:
    """True for RFC 1918, RFC 6598 CGNAT (100.64/10), and link-local IPv4 addresses."""
    try:
        addr = ipaddress.IPv4Address(ip)
    except ValueError:
        return True
    return any(addr in net for net in _PRIVATE_NETS)


def is_cgnat_ip(ip: str) -> bool:
    """True when IPv4 lies inside RFC 6598 shared CGNAT space (100.64.0.0/10)."""
    try:
        return ipaddress.IPv4Address(ip) in _CGNAT_NET
    except ValueError:
        return False


def is_loopback_ip(ip: str) -> bool:
    try:
        return ipaddress.IPv4Address(ip).is_loopback
    except ValueError:
        return False


def classify_nat(
    local_addr: Optional[Address],
    obs_primary: Optional[Address],
    obs_secondary: Optional[Address],
    *,
    allow_loopback_open: bool = False,
) -> NatKind:
    """Classify NAT mapping behavior using observations from two distinct servers (US + EU).

    When a client probes BOTH the US server and the EU server from the same local UDP socket:
      - Same external (ip, port) at both servers -> Endpoint-Independent Mapping (CONE),
        or OPEN if it matches the socket's own public local (ip, port).
      - Different external (ip, port) at US vs EU -> Endpoint-Dependent Mapping (SYMMETRIC_CGNAT).
      - Only one server answered -> OPEN if local matches public observed, else UNKNOWN.
    """
    if obs_primary is None and obs_secondary is None:
        return NatKind.UNKNOWN

    def _is_public_match(obs: Address) -> bool:
        if local_addr is None or local_addr != obs:
            return False
        if is_loopback_ip(obs[0]):
            return allow_loopback_open
        return not is_private_or_cgnat(obs[0])

    if obs_primary is not None and obs_secondary is not None:
        if obs_primary == obs_secondary:
            return NatKind.OPEN if _is_public_match(obs_primary) else NatKind.CONE
        return NatKind.SYMMETRIC_CGNAT

    only = obs_primary if obs_primary is not None else obs_secondary
    assert only is not None
    if _is_public_match(only):
        return NatKind.OPEN
    return NatKind.UNKNOWN


def should_attempt_direct_punch(local_nat: NatKind, remote_nat: NatKind) -> bool:
    """True when UDP hole-punching has a realistic chance of succeeding.

    Symmetric/CGNAT <-> Symmetric/CGNAT cannot hole-punch reliably without port guessing,
    so we skip futile punch storms and route immediately through the relay mesh.
    Cone <-> Symmetric/CGNAT can still succeed if the Cone side has address/endpoint-independent
    filtering, so asymmetric probing is allowed while relay fallback runs seamlessly.
    """
    if local_nat == NatKind.SYMMETRIC_CGNAT and remote_nat == NatKind.SYMMETRIC_CGNAT:
        return False
    return True


def parse_host_port(text: str) -> Address:
    """Parse 'HOST:PORT' into (host, port)."""
    host, sep, port_text = text.rpartition(':')
    if not sep or not port_text.isdigit():
        raise ValueError(f'expected HOST:PORT, got {text!r}')
    port = int(port_text)
    if not 0 <= port <= 65535:
        raise ValueError(f'port out of range: {port}')
    return (host or '0.0.0.0', port)


def fmt_addr(addr: Optional[Address]) -> str:
    return '-' if addr is None else f'{addr[0]}:{addr[1]}'


def parse_addr_token(text: str) -> Optional[Address]:
    if text == '-' or not text:
        return None
    host, port = parse_host_port(text)
    if port == 0:
        raise ValueError(f'invalid zero port in {text!r}')
    return (host, port)


# ---- Wire Authentication & Framing -----------------------------------------------------------------


def derive_key(secret: str, domain: str) -> bytes:
    """Domain-separated 32-byte HMAC-SHA256 subkey."""
    return hmac.new(secret.encode('utf-8'), domain.encode('ascii'), hashlib.sha256).digest()


def client_key(secret: str) -> bytes:
    return derive_key(secret, 'X4MESH|1|client')


def bridge_key(secret: str) -> bytes:
    return derive_key(secret, 'X4MESH|1|bridge')


def p2p_pair_key(secret: str, session_id: str, peer_a: str, peer_b: str) -> bytes:
    lo, hi = sorted((peer_a, peer_b))
    return derive_key(secret, f'X4MESH|1|p2p|{session_id}|{lo}|{hi}')


def encode_frame(key: bytes, fields: tuple[str, ...] | list[str], payload: bytes = b'') -> bytes:
    """Build an authenticated frame: b'X4M1|' + '|'.join(fields) + b'\\x00' + payload + mac16."""
    header = MAGIC + b'|' + '|'.join(fields).encode('ascii')
    body = header + b'\x00' + payload
    mac = hmac.new(key, body, hashlib.sha256).digest()[:MAC_BYTES]
    frame = body + mac
    if len(frame) > MAX_DATAGRAM:
        raise ValueError(f'frame length {len(frame)} exceeds MAX_DATAGRAM ({MAX_DATAGRAM})')
    return frame


def decode_frame(key: bytes, data: bytes) -> Optional[tuple[list[str], bytes]]:
    """Verify MAC and unpack (fields, payload), or return None if invalid/unauthenticated."""
    if not isinstance(data, (bytes, bytearray)) or len(data) < len(MAGIC) + 2 + MAC_BYTES or len(data) > MAX_DATAGRAM:
        return None
    if not data.startswith(MAGIC + b'|'):
        return None
    body = data[:-MAC_BYTES]
    tag = data[-MAC_BYTES:]
    expected = hmac.new(key, body, hashlib.sha256).digest()[:MAC_BYTES]
    if not hmac.compare_digest(expected, tag):
        return None
    sep = body.find(b'\x00')
    if sep < 0:
        return None
    try:
        header = body[len(MAGIC) + 1 : sep].decode('ascii')
    except UnicodeError:
        return None
    if not header:
        return None
    return header.split('|'), bytes(body[sep + 1 :])


def build_ping(key: bytes, nonce: str, min_bytes: int = PING_MIN_BYTES) -> bytes:
    """Build an anti-amplification padded PING datagram (>= min_bytes)."""
    base = encode_frame(key, ('PING', nonce, ''))
    need = max(0, min_bytes - len(base))
    return encode_frame(key, ('PING', nonce, '.' * need))


# ---- Rate Limiting ---------------------------------------------------------------------------------


class RateBucket:
    """Simple monotonic token bucket for per-IP and global UDP rate limiting."""

    def __init__(self, rate: float, burst: float):
        self.rate = float(rate)
        self.burst = float(burst)
        self.tokens = float(burst)
        self.last: Optional[float] = None

    def take(self, now: float, cost: float = 1.0) -> bool:
        if self.last is not None:
            elapsed = max(0.0, now - self.last)
            self.tokens = min(self.burst, self.tokens + elapsed * self.rate)
        self.last = now
        if self.tokens < cost:
            return False
        self.tokens -= cost
        return True


# ---- 3-Tier Per-Pair Path Selector -----------------------------------------------------------------


@dataclass(frozen=True)
class RouteChoice:
    """Selected forwarding route for a peer pair."""

    tier: PathTier
    relay_region: Optional[str] = None          # local/hairpin server region (Tier 2 or Tier 3 ingress)
    bridge_target_region: Optional[str] = None  # remote server region (Tier 3 egress only)
    estimated_rtt_ms: float = float('inf')
    reason: str = ''


@dataclass
class _PairState:
    local_nat: NatKind = NatKind.UNKNOWN
    remote_nat: NatKind = NatKind.UNKNOWN
    direct_rtt_ms: Optional[float] = None
    direct_last_seen: float = -1.0
    local_rtts: dict[str, float] = field(default_factory=dict)
    remote_rtts: dict[str, float] = field(default_factory=dict)
    local_home: Optional[str] = None
    remote_home: Optional[str] = None
    active: Optional[RouteChoice] = None
    pending_candidate: Optional[RouteChoice] = None
    pending_count: int = 0


class PairPathSelector:
    """Per-pair path scorer & failover state machine with anti-flap hysteresis.

    Evaluates three tiers for every peer pair:
      1. Tier 1 (`DIRECT_P2P`): Direct UDP peer-to-peer when probes are fresh and RTT beats relay.
      2. Tier 2 (`REGIONAL_RELAY`): Single-server regional hairpin (e.g. EU-EU on EU server,
         US-US on US server, or failover to surviving server when one server is offline).
      3. Tier 3 (`CROSS_REGION_BRIDGE`): US-client -> US-server ===(bridge)===> EU-server -> EU-client.

    Failover is immediate (0 hysteresis delay) whenever the active path goes stale/dead.
    Upgrades or switches between two healthy paths require beating the current score by
    `hysteresis_ms` for `switch_confirmations` consecutive evaluations.
    """

    def __init__(
        self,
        *,
        direct_quiet_s: float = DEFAULT_DIRECT_QUIET_S,
        server_timeout_s: float = DEFAULT_BRIDGE_TIMEOUT_S,
        hysteresis_ms: float = DEFAULT_HYSTERESIS_MS,
        direct_bonus_ms: float = DEFAULT_DIRECT_BONUS_MS,
        switch_confirmations: int = DEFAULT_SWITCH_CONFIRMATIONS,
    ):
        self.direct_quiet_s = direct_quiet_s
        self.server_timeout_s = server_timeout_s
        self.hysteresis_ms = hysteresis_ms
        self.direct_bonus_ms = direct_bonus_ms
        self.switch_confirmations = max(1, switch_confirmations)
        self._servers_seen: dict[str, float] = {}
        self._bridge_rtts: dict[tuple[str, str], tuple[float, float]] = {}
        self._pairs: dict[str, _PairState] = {}

    def _pair(self, peer_id: str) -> _PairState:
        st = self._pairs.get(peer_id)
        if st is None:
            st = _PairState()
            self._pairs[peer_id] = st
        return st

    def update_server_health(self, region: str, now: float, alive: bool = True) -> None:
        if alive:
            self._servers_seen[region] = now
        else:
            self._servers_seen.pop(region, None)

    def server_alive(self, region: str, now: float) -> bool:
        seen = self._servers_seen.get(region)
        return seen is not None and (now - seen) <= self.server_timeout_s

    def update_bridge(self, region_a: str, region_b: str, rtt_ms: float, now: float) -> None:
        key = (min(region_a, region_b), max(region_a, region_b))
        self._bridge_rtts[key] = (float(rtt_ms), now)

    def bridge_rtt(self, region_a: str, region_b: str, now: float) -> Optional[float]:
        if region_a == region_b:
            return 0.0
        key = (min(region_a, region_b), max(region_a, region_b))
        entry = self._bridge_rtts.get(key)
        if entry is None:
            return None
        rtt_ms, seen = entry
        if (now - seen) > self.server_timeout_s:
            return None
        return rtt_ms

    def update_pair_nats(self, peer_id: str, local_nat: NatKind, remote_nat: NatKind) -> None:
        st = self._pair(peer_id)
        st.local_nat = local_nat
        st.remote_nat = remote_nat

    def update_direct_rtt(self, peer_id: str, rtt_ms: float, now: float) -> None:
        st = self._pair(peer_id)
        st.direct_rtt_ms = float(rtt_ms)
        st.direct_last_seen = now

    def mark_direct_lost(self, peer_id: str) -> None:
        st = self._pair(peer_id)
        st.direct_rtt_ms = None
        st.direct_last_seen = -1.0

    def update_region_rtts(
        self,
        peer_id: str,
        *,
        local_rtts: Optional[dict[str, float]] = None,
        remote_rtts: Optional[dict[str, float]] = None,
        local_home: Optional[str] = None,
        remote_home: Optional[str] = None,
    ) -> None:
        st = self._pair(peer_id)
        if local_rtts is not None:
            st.local_rtts = {k: float(v) for k, v in local_rtts.items()}
        if remote_rtts is not None:
            st.remote_rtts = {k: float(v) for k, v in remote_rtts.items()}
        if local_home is not None:
            st.local_home = local_home
        if remote_home is not None:
            st.remote_home = remote_home

    def _direct_alive(self, st: _PairState, now: float) -> bool:
        return (
            st.direct_rtt_ms is not None
            and st.direct_last_seen >= 0.0
            and (now - st.direct_last_seen) <= self.direct_quiet_s
        )

    def _effective_score(self, choice: RouteChoice) -> float:
        if choice.tier == PathTier.DIRECT_P2P:
            return max(0.0, choice.estimated_rtt_ms - self.direct_bonus_ms)
        return choice.estimated_rtt_ms

    def _candidates(self, st: _PairState, now: float) -> list[RouteChoice]:
        out: list[RouteChoice] = []

        # Tier 1: Direct P2P UDP
        if self._direct_alive(st, now):
            assert st.direct_rtt_ms is not None
            out.append(
                RouteChoice(
                    tier=PathTier.DIRECT_P2P,
                    estimated_rtt_ms=st.direct_rtt_ms,
                    reason=f'direct_p2p({st.local_nat.value}<->{st.remote_nat.value})',
                )
            )

        # Tier 2: Single-server Regional Hairpin Relay
        common_regions = set(st.local_rtts) & set(st.remote_rtts)
        for region in sorted(common_regions):
            if not self.server_alive(region, now):
                continue
            rtt = st.local_rtts[region] + st.remote_rtts[region]
            out.append(
                RouteChoice(
                    tier=PathTier.REGIONAL_RELAY,
                    relay_region=region,
                    estimated_rtt_ms=rtt,
                    reason=f'regional_hairpin_{region}',
                )
            )

        # Tier 3: Cross-Region Server-to-Server Bridge (r_local -> r_remote)
        for r_local, local_ms in sorted(st.local_rtts.items()):
            if not self.server_alive(r_local, now):
                continue
            for r_remote, remote_ms in sorted(st.remote_rtts.items()):
                if r_local == r_remote or not self.server_alive(r_remote, now):
                    continue
                b_rtt = self.bridge_rtt(r_local, r_remote, now)
                if b_rtt is None:
                    continue
                total_rtt = local_ms + b_rtt + remote_ms
                out.append(
                    RouteChoice(
                        tier=PathTier.CROSS_REGION_BRIDGE,
                        relay_region=r_local,
                        bridge_target_region=r_remote,
                        estimated_rtt_ms=total_rtt,
                        reason=f'bridge_{r_local}_to_{r_remote}',
                    )
                )

        # Fallback if peers only advertised home regions without full RTT tables
        if not out:
            if st.local_home and st.local_home == st.remote_home and self.server_alive(st.local_home, now):
                out.append(
                    RouteChoice(
                        tier=PathTier.REGIONAL_RELAY,
                        relay_region=st.local_home,
                        estimated_rtt_ms=50.0,
                        reason=f'home_hairpin_{st.local_home}',
                    )
                )
            elif (
                st.local_home
                and st.remote_home
                and st.local_home != st.remote_home
                and self.server_alive(st.local_home, now)
                and self.server_alive(st.remote_home, now)
                and self.bridge_rtt(st.local_home, st.remote_home, now) is not None
            ):
                b_rtt = self.bridge_rtt(st.local_home, st.remote_home, now) or 100.0
                out.append(
                    RouteChoice(
                        tier=PathTier.CROSS_REGION_BRIDGE,
                        relay_region=st.local_home,
                        bridge_target_region=st.remote_home,
                        estimated_rtt_ms=b_rtt + 40.0,
                        reason=f'home_bridge_{st.local_home}_to_{st.remote_home}',
                    )
                )

        return out

    @staticmethod
    def _same_route(a: RouteChoice, b: RouteChoice) -> bool:
        return (
            a.tier == b.tier
            and a.relay_region == b.relay_region
            and a.bridge_target_region == b.bridge_target_region
        )

    def select(self, peer_id: str, now: float) -> RouteChoice:
        """Select or maintain the best route for `peer_id` at monotonic time `now`."""
        st = self._pair(peer_id)
        candidates = self._candidates(st, now)
        if not candidates:
            st.active = None
            st.pending_candidate = None
            st.pending_count = 0
            return RouteChoice(tier=PathTier.UNREACHABLE, reason='no_healthy_path')

        best = min(candidates, key=lambda c: (self._effective_score(c), c.tier.value, c.relay_region or ''))

        if st.active is None:
            st.active = best
            st.pending_candidate = None
            st.pending_count = 0
            return best

        # Check if the currently active route is still present & healthy.
        active_now = next((c for c in candidates if self._same_route(c, st.active)), None)
        if active_now is None:
            # Active path died -> immediate zero-wait failover!
            st.active = best
            st.pending_candidate = None
            st.pending_count = 0
            return best

        # Keep active route's fresh RTT estimate updated.
        st.active = active_now
        if self._same_route(best, active_now):
            st.pending_candidate = None
            st.pending_count = 0
            return active_now

        # Active route is healthy: only switch if `best` beats it by >= hysteresis_ms
        # for `switch_confirmations` consecutive evaluations.
        improvement = self._effective_score(active_now) - self._effective_score(best)
        if improvement >= self.hysteresis_ms:
            if st.pending_candidate is not None and self._same_route(st.pending_candidate, best):
                st.pending_count += 1
            else:
                st.pending_candidate = best
                st.pending_count = 1
            if st.pending_count >= self.switch_confirmations:
                st.active = best
                st.pending_candidate = None
                st.pending_count = 0
                return best
        else:
            st.pending_candidate = None
            st.pending_count = 0

        return active_now


# ---- Regional UDP Relay & US<->EU Bridge Node ------------------------------------------------------


@dataclass
class _RegisteredPeer:
    session_id: str
    peer_id: str
    addr: Address
    nat_kind: NatKind
    local_addr: Optional[Address]
    last_seen: float


class RegionRelayNode:
    """Single-UDP-port regional relay node with observed-endpoint reflection, hairpinning,
    and persistent authenticated inter-server bridging (US <-> EU).

    Security guarantees:
      * Every inbound packet MUST pass constant-time HMAC-SHA256 verification.
      * Unauthenticated, malformed, or spoofed packets are silently dropped (0 reply bytes).
      * `PONG` replies are guaranteed `<= len(ping)` (zero UDP amplification).
      * `FWD` packets are accepted ONLY from the registered `(ip, port)` of `(session_id, src_peer)`.
      * Per-IP and global token-bucket rate limiting prevent flood abuse.
    """

    def __init__(
        self,
        region: str,
        listen_addr: Address,
        secret: str,
        *,
        peer_server: Optional[Address] = None,
        peer_region: Optional[str] = None,
        client_ttl_s: float = DEFAULT_CLIENT_TTL_S,
        bridge_ping_s: float = DEFAULT_BRIDGE_PING_S,
        per_ip_rate: float = 400.0,
        per_ip_burst: float = 800.0,
        global_rate: float = 8000.0,
        clock: Callable[[], float] = time.monotonic,
    ):
        if not region or not secret:
            raise ValueError('region and secret must be non-empty')
        self.region = region.lower()
        self.listen_addr = listen_addr
        self.secret = secret
        self.c_key = client_key(secret)
        self.b_key = bridge_key(secret)
        self.peer_server: Optional[Address] = peer_server
        self.peer_region = (
            peer_region.lower()
            if peer_region
            else ('eu' if self.region == 'us' else 'us' if self.region == 'eu' else 'peer')
        )
        self.client_ttl_s = client_ttl_s
        self.bridge_ping_s = bridge_ping_s
        self.per_ip_rate = per_ip_rate
        self.per_ip_burst = per_ip_burst
        self.global_bucket = RateBucket(global_rate, global_rate)
        self.ip_buckets: dict[str, RateBucket] = {}
        self.clock = clock

        self.peers: dict[tuple[str, str], _RegisteredPeer] = {}         # (session_id, peer_id) -> local peer
        self.remote_peers: dict[tuple[str, str], tuple[str, float]] = {}  # (session_id, peer_id) -> (region, seen_at)
        self._bridge_pending: dict[str, float] = {}
        self.bridge_rtt_ms: Optional[float] = None
        self.bridge_last_seen: float = -1.0
        self._next_bridge_ping: float = 0.0
        self._next_bridge_sync: float = 0.0

        self.stats: dict[str, int] = {
            'pings': 0,
            'registrations': 0,
            'keepalives': 0,
            'hairpin_forwarded': 0,
            'bridge_fwd_sent': 0,
            'bridge_fwd_received': 0,
            'bridge_pings': 0,
            'bridge_syncs': 0,
            'rejected_unauth': 0,
            'rejected_spoof': 0,
            'rejected_amplification': 0,
            'rejected_rate': 0,
            'dropped_unknown_dst': 0,
        }

        self._lock = threading.Lock()
        self._sock: Optional[socket.socket] = None
        self._stop = threading.Event()
        self._thread: Optional[threading.Thread] = None

    @property
    def bound_address(self) -> Optional[Address]:
        if self._sock is None:
            return None
        addr = self._sock.getsockname()
        return (str(addr[0]), int(addr[1]))

    def _rate_allow(self, ip: str, now: float) -> bool:
        bucket = self.ip_buckets.get(ip)
        if bucket is None:
            if len(self.ip_buckets) > 2048:
                self.ip_buckets.clear()
            bucket = RateBucket(self.per_ip_rate, self.per_ip_burst)
            self.ip_buckets[ip] = bucket
        if not bucket.take(now) or not self.global_bucket.take(now):
            self.stats['rejected_rate'] += 1
            return False
        return True

    def _expire(self, now: float) -> None:
        stale_local = [k for k, p in self.peers.items() if (now - p.last_seen) > self.client_ttl_s]
        for k in stale_local:
            del self.peers[k]
        stale_remote = [k for k, (_, seen) in self.remote_peers.items() if (now - seen) > self.client_ttl_s]
        for k in stale_remote:
            del self.remote_peers[k]
        stale_pings = [n for n, sent in self._bridge_pending.items() if (now - sent) > DEFAULT_BRIDGE_TIMEOUT_S]
        for n in stale_pings:
            del self._bridge_pending[n]

    def _session_peers_csv(self, session_id: str) -> str:
        """Compact peer directory string for REGOK: 'peer_id@region@nat@ip:port,...'."""
        items: list[str] = []
        for (sid, pid), p in sorted(self.peers.items()):
            if sid == session_id:
                items.append(f'{pid}@{self.region}@{p.nat_kind.value}@{p.addr[0]}:{p.addr[1]}')
        for (sid, pid), (reg, _) in sorted(self.remote_peers.items()):
            if sid == session_id and (sid, pid) not in self.peers:
                items.append(f'{pid}@{reg}@remote@-')
        return ','.join(items)

    def _build_bridge_sync_packets(self) -> list[tuple[Address, bytes]]:
        if self.peer_server is None:
            return []
        by_session: dict[str, list[str]] = {}
        for (sid, pid) in sorted(self.peers):
            by_session.setdefault(sid, []).append(pid)
        out: list[tuple[Address, bytes]] = []
        for sid, pids in by_session.items():
            pkt = encode_frame(self.b_key, ('BRIDGE_SYNC', self.region, sid, ','.join(pids)))
            out.append((self.peer_server, pkt))
        return out

    def handle_datagram(self, data: bytes, src: Address, now: Optional[float] = None) -> list[tuple[Address, bytes]]:
        """Sans-IO packet handler: returns list of (dest_addr, packet_bytes) to transmit."""
        now = self.clock() if now is None else now
        with self._lock:
            self._expire(now)
            if not self._rate_allow(src[0], now):
                return []

            # Try bridge key first if packet comes from peer server or uses bridge framing.
            bridge_decoded = decode_frame(self.b_key, data)
            if bridge_decoded is not None:
                return self._handle_bridge(bridge_decoded[0], bridge_decoded[1], src, now)

            client_decoded = decode_frame(self.c_key, data)
            if client_decoded is None:
                self.stats['rejected_unauth'] += 1
                return []

            return self._handle_client(client_decoded[0], client_decoded[1], len(data), src, now)

    def _handle_bridge(
        self, fields: list[str], payload: bytes, src: Address, now: float
    ) -> list[tuple[Address, bytes]]:
        # If peer_server is explicitly configured, enforce source address match on bridge packets.
        if self.peer_server is not None and src != self.peer_server:
            self.stats['rejected_spoof'] += 1
            return []
        kind = fields[0]
        if kind == 'BRIDGE_PING' and len(fields) == 3:
            remote_region, nonce = fields[1], fields[2]
            self.bridge_last_seen = now
            self.stats['bridge_pings'] += 1
            if self.peer_server is None:
                self.peer_server = src
                self.peer_region = remote_region
            reply = encode_frame(self.b_key, ('BRIDGE_PONG', self.region, nonce))
            return [(src, reply)]

        if kind == 'BRIDGE_PONG' and len(fields) == 3:
            _remote_region, nonce = fields[1], fields[2]
            sent = self._bridge_pending.pop(nonce, None)
            self.bridge_last_seen = now
            if sent is not None:
                self.bridge_rtt_ms = max(0.01, (now - sent) * 1000.0)
            return []

        if kind == 'BRIDGE_SYNC' and len(fields) == 4:
            remote_region, session_id, peers_csv = fields[1], fields[2], fields[3]
            self.bridge_last_seen = now
            self.stats['bridge_syncs'] += 1
            incoming = {p for p in peers_csv.split(',') if p}
            # Refresh or prune remote peers for this (remote_region, session_id)
            for k in [
                k for k, (reg, _) in self.remote_peers.items() if k[0] == session_id and reg == remote_region
            ]:
                if k[1] not in incoming:
                    del self.remote_peers[k]
            for pid in incoming:
                self.remote_peers[(session_id, pid)] = (remote_region, now)
            return []

        if kind == 'BRIDGE_FWD' and len(fields) == 6:
            session_id, src_peer, dst_peer, seq, origin_region = fields[1:6]
            self.bridge_last_seen = now
            self.stats['bridge_fwd_received'] += 1
            target = self.peers.get((session_id, dst_peer))
            if target is None:
                self.stats['dropped_unknown_dst'] += 1
                return []
            via = f'{origin_region}->{self.region}'
            pkt = encode_frame(self.c_key, ('DELIVER', session_id, src_peer, dst_peer, seq, via), payload)
            return [(target.addr, pkt)]

        self.stats['rejected_unauth'] += 1
        return []

    def _handle_client(
        self, fields: list[str], payload: bytes, raw_len: int, src: Address, now: float
    ) -> list[tuple[Address, bytes]]:
        kind = fields[0]

        if kind == 'PING' and len(fields) == 3:
            nonce, pad = fields[1], fields[2]
            if raw_len < PING_MIN_BYTES or any(c != '.' for c in pad):
                self.stats['rejected_amplification'] += 1
                return []
            reply = encode_frame(
                self.c_key,
                ('PONG', nonce, self.region, f'{src[0]}:{src[1]}', str(int(now * 1000))),
            )
            if len(reply) > raw_len:
                self.stats['rejected_amplification'] += 1
                return []
            self.stats['pings'] += 1
            return [(src, reply)]

        if kind == 'REG' and len(fields) == 5:
            session_id, peer_id, nat_text, local_text = fields[1:5]
            if not session_id or not peer_id:
                self.stats['rejected_unauth'] += 1
                return []
            try:
                nat_kind = NatKind(nat_text)
                local_addr = parse_addr_token(local_text)
            except ValueError:
                self.stats['rejected_unauth'] += 1
                return []
            self.peers[(session_id, peer_id)] = _RegisteredPeer(
                session_id=session_id,
                peer_id=peer_id,
                addr=src,
                nat_kind=nat_kind,
                local_addr=local_addr,
                last_seen=now,
            )
            self.remote_peers.pop((session_id, peer_id), None)
            self.stats['registrations'] += 1
            peers_csv = self._session_peers_csv(session_id)
            reply = encode_frame(
                self.c_key,
                ('REGOK', session_id, peer_id, self.region, f'{src[0]}:{src[1]}', peers_csv),
            )
            out: list[tuple[Address, bytes]] = [(src, reply)]
            out.extend(self._build_bridge_sync_packets())
            return out

        if kind == 'KEEPALIVE' and len(fields) == 3:
            session_id, peer_id = fields[1], fields[2]
            reg = self.peers.get((session_id, peer_id))
            if reg is None or reg.addr != src:
                self.stats['rejected_spoof'] += 1
                return []
            reg.last_seen = now
            self.stats['keepalives'] += 1
            reply = encode_frame(self.c_key, ('KEEPALIVE_OK', self.region, f'{src[0]}:{src[1]}'))
            return [(src, reply)]

        if kind == 'FWD' and len(fields) == 5:
            session_id, src_peer, dst_peer, seq = fields[1:5]
            reg = self.peers.get((session_id, src_peer))
            if reg is None or reg.addr != src:
                # Never forward packets claiming to be another peer or unregistered source!
                self.stats['rejected_spoof'] += 1
                return []
            reg.last_seen = now

            # Tier 2: Regional Hairpin (destination peer is registered on THIS server!)
            local_dst = self.peers.get((session_id, dst_peer))
            if local_dst is not None:
                self.stats['hairpin_forwarded'] += 1
                pkt = encode_frame(
                    self.c_key,
                    ('DELIVER', session_id, src_peer, dst_peer, seq, self.region),
                    payload,
                )
                return [(local_dst.addr, pkt)]

            # Tier 3: Cross-Region Bridge (forward to remote server over authenticated UDP bridge!)
            if self.peer_server is not None:
                self.stats['bridge_fwd_sent'] += 1
                pkt = encode_frame(
                    self.b_key,
                    ('BRIDGE_FWD', session_id, src_peer, dst_peer, seq, self.region),
                    payload,
                )
                return [(self.peer_server, pkt)]

            self.stats['dropped_unknown_dst'] += 1
            return []

        self.stats['rejected_unauth'] += 1
        return []

    def poll(self, now: Optional[float] = None) -> list[tuple[Address, bytes]]:
        """Periodic maintenance: bridge keepalive pings and peer directory sync."""
        now = self.clock() if now is None else now
        with self._lock:
            self._expire(now)
            out: list[tuple[Address, bytes]] = []
            if self.peer_server is not None and now >= self._next_bridge_ping:
                self._next_bridge_ping = now + self.bridge_ping_s
                nonce = secrets.token_hex(6)
                self._bridge_pending[nonce] = now
                out.append((self.peer_server, encode_frame(self.b_key, ('BRIDGE_PING', self.region, nonce))))
            if self.peer_server is not None and now >= self._next_bridge_sync:
                self._next_bridge_sync = now + self.bridge_ping_s
                out.extend(self._build_bridge_sync_packets())
            return out

    def start(self) -> Address:
        """Bind UDP socket and launch background serving thread; returns bound (ip, port)."""
        if self._sock is not None:
            assert self.bound_address is not None
            return self.bound_address
        sock = socket.socket(socket.AF_INET, socket.SOCK_DGRAM)
        sock.bind(self.listen_addr)
        sock.setblocking(False)
        self._sock = sock
        self._stop.clear()
        self._thread = threading.Thread(
            target=self._serve_loop,
            name=f'x4mesh-{self.region}',
            daemon=True,
        )
        self._thread.start()
        assert self.bound_address is not None
        return self.bound_address

    def stop(self) -> None:
        """Stop background thread and close UDP socket."""
        self._stop.set()
        if self._thread is not None:
            self._thread.join(timeout=2.0)
            self._thread = None
        if self._sock is not None:
            try:
                self._sock.close()
            except OSError:
                pass
            self._sock = None

    def _send_all(self, packets: list[tuple[Address, bytes]]) -> None:
        sock = self._sock
        if sock is None:
            return
        for dest, pkt in packets:
            try:
                sock.sendto(pkt, dest)
            except OSError:
                pass

    def _serve_loop(self) -> None:
        sock = self._sock
        assert sock is not None
        while not self._stop.is_set():
            try:
                readable, _, _ = select.select([sock], [], [], 0.05)
            except (OSError, ValueError):
                break
            now = self.clock()
            if readable:
                for _ in range(64):
                    try:
                        data, src = sock.recvfrom(65536)
                    except (BlockingIOError, ConnectionResetError):
                        break
                    except OSError:
                        break
                    self._send_all(self.handle_datagram(data, src, now))
            self._send_all(self.poll(now))


# ---- Mesh Peer Client Helper -----------------------------------------------------------------------


class MeshPeerClient:
    """UDP mesh client supporting dual-server NAT detection, regional registration,
    15 s CGNAT keepalives, direct P2P hole-punching, and 3-tier routed delivery.
    """

    def __init__(
        self,
        session_id: str,
        peer_id: str,
        secret: str,
        servers: dict[str, Address],
        *,
        bind_addr: Address = ('127.0.0.1', 0),
        selector: Optional[PairPathSelector] = None,
        allow_loopback_open: bool = False,
    ):
        self.session_id = session_id
        self.peer_id = peer_id
        self.secret = secret
        self.c_key = client_key(secret)
        self.servers = dict(servers)
        self.allow_loopback_open = allow_loopback_open
        self.selector = selector if selector is not None else PairPathSelector()

        self.sock = socket.socket(socket.AF_INET, socket.SOCK_DGRAM)
        self.sock.bind(bind_addr)
        self.local_addr: Address = (str(self.sock.getsockname()[0]), int(self.sock.getsockname()[1]))

        self.observed_by_region: dict[str, Address] = {}
        self.rtts_by_region: dict[str, float] = {}
        self.nat_kind: NatKind = NatKind.UNKNOWN
        self.home_region: Optional[str] = None
        self.peer_direct_addrs: dict[str, Address] = {}
        self.received_messages: list[tuple[str, str, bytes]] = []  # (src_peer, via, payload)
        self._seq = 0

    def close(self) -> None:
        try:
            self.sock.close()
        except OSError:
            pass

    def probe_server(self, region: str, timeout: float = 1.0) -> Optional[tuple[Address, float]]:
        """Send an anti-amplification PING to `region` and return (observed_addr, rtt_ms)."""
        dest = self.servers.get(region)
        if dest is None:
            return None
        nonce = secrets.token_hex(8)
        pkt = build_ping(self.c_key, nonce)
        t0 = time.monotonic()
        self.sock.sendto(pkt, dest)
        deadline = t0 + timeout
        while True:
            rem = deadline - time.monotonic()
            if rem <= 0:
                return None
            self.sock.settimeout(rem)
            try:
                data, _src = self.sock.recvfrom(65536)
            except (socket.timeout, ConnectionResetError, OSError):
                return None
            decoded = decode_frame(self.c_key, data)
            if decoded is None:
                continue
            fields, _payload = decoded
            if fields[0] == 'PONG' and len(fields) == 5 and fields[1] == nonce:
                obs = parse_addr_token(fields[3])
                if obs is None:
                    return None
                rtt_ms = max(0.01, (time.monotonic() - t0) * 1000.0)
                self.observed_by_region[region] = obs
                self.rtts_by_region[region] = rtt_ms
                self.selector.update_server_health(region, time.monotonic(), alive=True)
                return obs, rtt_ms

    def detect_nat(self, primary_region: str = 'us', secondary_region: str = 'eu', timeout: float = 1.0) -> NatKind:
        """Probe two distinct regional servers from the SAME socket to classify NAT behavior."""
        obs_a = self.probe_server(primary_region, timeout=timeout)
        obs_b = self.probe_server(secondary_region, timeout=timeout)
        self.nat_kind = classify_nat(
            self.local_addr,
            obs_a[0] if obs_a else None,
            obs_b[0] if obs_b else None,
            allow_loopback_open=self.allow_loopback_open,
        )
        return self.nat_kind

    def register(self, region: Optional[str] = None, timeout: float = 1.0) -> Optional[dict[str, str]]:
        """Register with the specified (or lowest-RTT) regional server."""
        if region is None:
            if not self.rtts_by_region:
                raise ValueError('no region specified and no server probes completed')
            region = min(self.rtts_by_region, key=lambda r: self.rtts_by_region[r])
        dest = self.servers[region]
        pkt = encode_frame(
            self.c_key,
            ('REG', self.session_id, self.peer_id, self.nat_kind.value, fmt_addr(self.local_addr)),
        )
        self.sock.sendto(pkt, dest)
        deadline = time.monotonic() + timeout
        while True:
            rem = deadline - time.monotonic()
            if rem <= 0:
                return None
            self.sock.settimeout(rem)
            try:
                data, _src = self.sock.recvfrom(65536)
            except (socket.timeout, ConnectionResetError, OSError):
                return None
            decoded = decode_frame(self.c_key, data)
            if decoded is None:
                continue
            fields, _payload = decoded
            if fields[0] == 'REGOK' and len(fields) == 6 and fields[1] == self.session_id and fields[2] == self.peer_id:
                self.home_region = fields[3]
                self.selector.update_server_health(self.home_region, time.monotonic(), alive=True)
                return {
                    'region': fields[3],
                    'observed': fields[4],
                    'peers': fields[5],
                }

    def send_keepalive(self, region: Optional[str] = None) -> bool:
        """Send a lightweight keepalive to hold aggressive carrier CGNAT pinholes open (15 s cadence)."""
        target_region = region or self.home_region
        if target_region is None or target_region not in self.servers:
            return False
        pkt = encode_frame(self.c_key, ('KEEPALIVE', self.session_id, self.peer_id))
        self.sock.sendto(pkt, self.servers[target_region])
        return True

    def probe_direct_peer(self, dst_peer: str, dst_addr: Address, timeout: float = 0.5) -> Optional[float]:
        """Send a direct P2P_PING to `dst_addr` and wait for P2P_PONG; returns RTT in ms."""
        nonce = secrets.token_hex(6)
        pkt = encode_frame(self.c_key, ('P2P_PING', self.session_id, self.peer_id, dst_peer, nonce))
        t0 = time.monotonic()
        self.sock.sendto(pkt, dst_addr)
        deadline = t0 + timeout
        while True:
            rem = deadline - time.monotonic()
            if rem <= 0:
                return None
            self.sock.settimeout(rem)
            try:
                data, src = self.sock.recvfrom(65536)
            except (socket.timeout, ConnectionResetError, OSError):
                return None
            decoded = decode_frame(self.c_key, data)
            if decoded is None:
                continue
            fields, payload = decoded
            if fields[0] == 'P2P_PONG' and len(fields) == 5 and fields[4] == nonce and fields[2] == dst_peer:
                rtt_ms = max(0.01, (time.monotonic() - t0) * 1000.0)
                self.peer_direct_addrs[dst_peer] = src
                self.selector.update_direct_rtt(dst_peer, rtt_ms, time.monotonic())
                return rtt_ms
            self._handle_inbound(fields, payload, src)

    def send_to_peer(self, dst_peer: str, payload: bytes, now: Optional[float] = None) -> RouteChoice:
        """Route `payload` to `dst_peer` using the 3-tier `PairPathSelector`."""
        now = time.monotonic() if now is None else now
        choice = self.selector.select(dst_peer, now)
        self._seq += 1
        seq = str(self._seq)

        if choice.tier == PathTier.DIRECT_P2P and dst_peer in self.peer_direct_addrs:
            pkt = encode_frame(self.c_key, ('P2P_DATA', self.session_id, self.peer_id, dst_peer, seq), payload)
            self.sock.sendto(pkt, self.peer_direct_addrs[dst_peer])
            return choice

        if choice.tier in (PathTier.REGIONAL_RELAY, PathTier.CROSS_REGION_BRIDGE) and choice.relay_region:
            relay_addr = self.servers[choice.relay_region]
            pkt = encode_frame(self.c_key, ('FWD', self.session_id, self.peer_id, dst_peer, seq), payload)
            self.sock.sendto(pkt, relay_addr)
            return choice

        return choice

    def _handle_inbound(self, fields: list[str], payload: bytes, src: Address) -> None:
        kind = fields[0]
        if kind == 'P2P_PING' and len(fields) == 5 and fields[1] == self.session_id and fields[3] == self.peer_id:
            src_peer, nonce = fields[2], fields[4]
            self.peer_direct_addrs[src_peer] = src
            pong = encode_frame(self.c_key, ('P2P_PONG', self.session_id, self.peer_id, src_peer, nonce))
            self.sock.sendto(pong, src)
        elif kind == 'P2P_DATA' and len(fields) == 5 and fields[1] == self.session_id and fields[3] == self.peer_id:
            src_peer = fields[2]
            self.received_messages.append((src_peer, 'direct_p2p', payload))
        elif kind == 'DELIVER' and len(fields) == 6 and fields[1] == self.session_id and fields[3] == self.peer_id:
            src_peer, via = fields[2], fields[5]
            self.received_messages.append((src_peer, f'relay:{via}', payload))

    def pump(self, timeout: float = 0.05) -> int:
        """Process inbound UDP packets (P2P pings/data and relayed deliveries) for up to `timeout` s."""
        handled = 0
        deadline = time.monotonic() + timeout
        while True:
            rem = deadline - time.monotonic()
            if rem <= 0:
                break
            self.sock.settimeout(rem)
            try:
                data, src = self.sock.recvfrom(65536)
            except (socket.timeout, BlockingIOError, ConnectionResetError, OSError):
                break
            decoded = decode_frame(self.c_key, data)
            if decoded is None:
                continue
            self._handle_inbound(decoded[0], decoded[1], src)
            handled += 1
        return handled


# ---- CLI Entrypoint --------------------------------------------------------------------------------


def build_arg_parser() -> argparse.ArgumentParser:
    p = argparse.ArgumentParser(
        description='X4 Multiplayer Multi-Region (US+EU) P2P & CGNAT-Proof Relay Mesh Daemon',
    )
    p.add_argument(
        '--region',
        required=True,
        help='Local server region name (e.g. us or eu).',
    )
    p.add_argument(
        '--listen',
        required=True,
        metavar='HOST:PORT',
        help='Local UDP listen address (e.g. 0.0.0.0:47300).',
    )
    p.add_argument(
        '--peer-server',
        default='',
        metavar='IP:PORT',
        help='Remote regional server UDP endpoint for the persistent US<->EU bridge (optional).',
    )
    p.add_argument(
        '--peer-region',
        default='',
        help='Remote server region name (defaults to eu for us, us for eu).',
    )
    p.add_argument(
        '--secret',
        required=True,
        help='Shared authentication secret token (generate with: python -c "import secrets; print(secrets.token_hex(32))").',
    )
    p.add_argument(
        '--client-ttl-s',
        type=float,
        default=DEFAULT_CLIENT_TTL_S,
        help=f'Seconds before idle client registrations expire (default: {DEFAULT_CLIENT_TTL_S}).',
    )
    p.add_argument(
        '--bridge-ping-s',
        type=float,
        default=DEFAULT_BRIDGE_PING_S,
        help=f'Seconds between US<->EU bridge keepalives & directory syncs (default: {DEFAULT_BRIDGE_PING_S}).',
    )
    p.add_argument(
        '--status-interval-s',
        type=float,
        default=30.0,
        help='Seconds between periodic status log lines (default: 30).',
    )
    return p


def main(argv: Optional[list[str]] = None) -> int:
    parser = build_arg_parser()
    args = parser.parse_args(argv)
    listen_addr = parse_host_port(args.listen)
    peer_server = parse_host_port(args.peer_server) if args.peer_server else None

    node = RegionRelayNode(
        region=args.region,
        listen_addr=listen_addr,
        secret=args.secret,
        peer_server=peer_server,
        peer_region=args.peer_region or None,
        client_ttl_s=args.client_ttl_s,
        bridge_ping_s=args.bridge_ping_s,
    )
    bound = node.start()
    peer_text = fmt_addr(peer_server) if peer_server else 'none'
    print(
        f'X4MESH READY region={node.region} listen={bound[0]}:{bound[1]} '
        f'peer_server={peer_text} peer_region={node.peer_region} ttl_s={args.client_ttl_s:g}',
        flush=True,
    )
    next_status = time.monotonic() + max(1.0, args.status_interval_s)
    try:
        while True:
            time.sleep(0.5)
            now = time.monotonic()
            if now >= next_status:
                next_status = now + max(1.0, args.status_interval_s)
                bridge_rtt = f'{node.bridge_rtt_ms:.1f}ms' if node.bridge_rtt_ms is not None else '-'
                print(
                    f'X4MESH STATUS region={node.region} local_peers={len(node.peers)} '
                    f'remote_peers={len(node.remote_peers)} bridge_rtt={bridge_rtt} '
                    f'hairpin={node.stats["hairpin_forwarded"]} '
                    f'bridge_tx={node.stats["bridge_fwd_sent"]} bridge_rx={node.stats["bridge_fwd_received"]} '
                    f'rejected={node.stats["rejected_unauth"] + node.stats["rejected_spoof"]}',
                    flush=True,
                )
    except KeyboardInterrupt:
        pass
    finally:
        node.stop()
    return 0


if __name__ == '__main__':
    raise SystemExit(main())
