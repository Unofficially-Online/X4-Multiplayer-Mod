"""Multi-region US/EU relay mesh, NAT/CGNAT traversal, and impairment soak harness (Issue #18).

Offline/synthetic harness (zero external network dependencies, Windows + Linux, Python stdlib only):
  1. Virtual-time discrete-event soak matrix combining:
     - RFC 5737 documentation test subnets (192.0.2.x US, 198.51.100.x relay POPs, 203.0.113.x EU)
       and RFC 6598 CGNAT space (100.64.x.x);
     - Real RFC 4787 NAT traversal engine (tools/dev/nat_sim.Nat) including nested CGNAT and
       single-sided firewall blocks;
     - Real multi-region echo + minimax site selection (src/lockstep/master/udp.echo_reply,
       src/lockstep/master/sites.choose) with cross-region US <-> EU relay backbone forwarding;
     - Real Protocol 5 AdaptiveBarrier + P2pBook (tools/dev/native_gate_adaptive.py,
       tools/dev/native_gate_p2p.py) with a client faithful to src/native/rust/engine/core/net/adaptive/.
  2. Real loopback UDP (127.0.0.1) harness exercising:
     - Real lockstep.master.udp.EchoServer instances (US + EU POPs) probed via
       lockstep.launcher.nat.public_endpoint() for lowest-RTT home relay selection;
     - Real tools/dev/native_gate_relay.py subprocess fronted by a loopback US <-> EU UDP backbone
       forwarder + PairProxy mid-session direct P2P cut (`p2pcut`) and recovery (`p2prestore`).

Run directly to execute the soak matrix and print a pass/fail report:
    python tools/dev/relay_mesh_soak.py [--loopback] [--json PATH]
"""
import argparse
from dataclasses import dataclass, field
import heapq
import importlib.util
import json
import math
from pathlib import Path
import random
import select
import socket
import struct
import subprocess
import sys
import tempfile
import threading
import time

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
if str(ROOT / 'src') not in sys.path:
    sys.path.insert(0, str(ROOT / 'src'))
if str(HERE) not in sys.path:
    sys.path.insert(0, str(HERE))

import nat_sim  # noqa: E402
import native_gate_adaptive as adaptive  # noqa: E402
import native_gate_p2p as p2p  # noqa: E402
import native_gate_relay as relay  # noqa: E402
from lockstep.launcher import nat as launcher_nat  # noqa: E402
from lockstep.master import limits as master_limits, sites as master_sites, udp as master_udp  # noqa: E402

TOKEN = '0123456789abcdef0123456789abcdef'
FRAME = 1.0 / 30.0
ECHO_PORT = 47101
RELAY_PORT = 47000

# RFC 5737 documentation test subnets & RFC 6598 CGNAT space
US_SUBNET_PREFIX = '192.0.2'
RELAY_SUBNET_PREFIX = '198.51.100'
EU_SUBNET_PREFIX = '203.0.113'
CGNAT_PREFIX = {'us': '100.64.1', 'eu': '100.64.2'}
REGION_PREFIX = {'us': US_SUBNET_PREFIX, 'eu': EU_SUBNET_PREFIX}

RELAY_POPS = {
    'us': f'{RELAY_SUBNET_PREFIX}.10',
    'eu': f'{RELAY_SUBNET_PREFIX}.20',
}

# Client P2P constants mirroring src/native/rust/engine/core/net/adaptive/paths_punch.rs
P2P_HELLO_S = 1.0
P2P_PROBE_S = 0.5
P2P_QUIET_S = 2.0
P2P_REPORT_S = 0.5
RESEND_S = 0.1


def make_state_packet(slot, tick, blob='', clients=2, epoch=0, digest='b' * 64, hz=30, token=TOKEN):
    game = 20.0 + tick / hz
    fields = [
        'NGSTATE', '5', token, str(slot), str(tick),
        struct.pack('>d', game).hex(), struct.pack('>d', game).hex(),
        digest, str(clients), str(epoch), blob,
    ]
    return '|'.join(fields).encode('ascii')


def parse_blob_items(blob):
    """Yield simulated inputs encoded in a blob: ('01', slot, made), ('02', slot, apply), ('03', slot, cap, apply)."""
    i = 0
    while i < len(blob):
        size = 16 if blob[i:i + 2] == '03' else 10
        part = blob[i:i + size]
        yield (part[:2], int(part[2:4], 16)) + tuple(int(part[j:j + 6], 16) for j in range(4, size, 6))
        i += size


def make_echo_request(nonce_hex):
    """Build a valid 64-byte X4MPECHO|1 datagram (src/lockstep/master/udp.py)."""
    head = f'X4MPECHO|1|{nonce_hex}|'.encode('ascii')
    pad = max(1, 64 - len(head))
    return head + (b'.' * pad)


def parse_echo_reply(data):
    """Parse X4MPSEEN|1|<nonce>|<ip>:<port>[|<dots>] -> (nonce, (ip, port)) or None."""
    parts = data.split(b'|')
    if len(parts) < 4 or parts[0] != master_udp.SEEN_MAGIC or parts[1] != master_udp.PROTOCOL:
        return None
    nonce = parts[2].decode('ascii', errors='replace')
    endpoint = parts[3].decode('ascii', errors='replace')
    host, sep, port = endpoint.rpartition(':')
    if not sep or not port.isdigit():
        return None
    return nonce, (host, int(port))


class FirewallNat(nat_sim.Nat):
    """Single-sided firewall NAT: permits UDP to/from relay POPs, blocks all direct peer UDP."""

    def __init__(self, name, ip, allowed_prefixes=(RELAY_SUBNET_PREFIX + '.',), **kw):
        super().__init__(name, ip, mapping='eim', filtering='apdf', **kw)
        self.allowed_prefixes = tuple(allowed_prefixes)
        self.blocked_outbound = 0
        self.blocked_inbound = 0

    def _allowed(self, ip):
        return any(ip.startswith(prefix) for prefix in self.allowed_prefixes)

    def outbound(self, internal, dest, now):
        if not self._allowed(dest[0]):
            self.blocked_outbound += 1
            return None
        return super().outbound(internal, dest, now)

    def inbound(self, port, source, now):
        if not self._allowed(source[0]):
            self.blocked_inbound += 1
            return None
        return super().inbound(port, source, now)


@dataclass
class PeerSpec:
    slot: int
    region: str                   # 'us' or 'eu'
    nat_kind: str                 # 'open', 'full_cone', 'restricted', 'port_restricted', 'symmetric', 'cgnat', 'firewall_block'
    access_ms: float = 10.0       # one-way latency client <-> home POP (ms)
    nat_timeout_ms: int = 120000  # NAT mapping timeout (ms)
    mapped_port: int | None = None


@dataclass
class SoakConfig:
    name: str
    peers: tuple
    ticks: int = 900
    kmax: int = 8
    tick_hz: int = 30
    backbone_ms: float = 55.0     # one-way US <-> EU relay backbone latency (ms)
    direct_ms: float = 45.0       # one-way direct peer <-> peer latency across regions (ms)
    same_region_direct_ms: float = 10.0
    jitter_ms: float = 0.0        # round-trip jitter budget (0..jitter_ms/2 per one-way hop)
    loss: float = 0.0             # per-datagram drop probability (0.0..1.0)
    seed: int = 1
    p2p: bool = True
    peer_reflexive: bool = False  # False = shipped Rust directs_read.rs exact-port rule; True = NGNAT/1 peer-reflexive
    raw_backbone_proxy: bool = False   # True = reproduce raw NAT-proxy P2pBook.hello() IP mismatch (Finding #3)
    p2p_outages: tuple = ()       # ((start_s, end_s), ...) direct P2P cut/restore windows
    net_freezes: tuple = ()       # ((slot_or_none, start_s, end_s), ...) 1-2 s network blackout spikes
    frame_freezes: dict = field(default_factory=dict)  # {slot: [(start_s, duration_s), ...]}
    stall_report_ms: float = 1000.0
    stall_drop_ms: float = 15000.0
    delay_follow: bool = True
    early: bool = True
    forward: bool = True
    pilot: str = 'fixed'
    horizon_s: float = 180.0
    expected_p2p: bool | None = None


@dataclass
class SoakResult:
    name: str
    passed: bool
    verdict: str
    reason: str
    nat_pair: str
    regions: str
    home_relays: dict
    authoritative_region: str
    backbone_packets: int
    p2p_mode: str                 # 'direct', 'relay_fallback', 'off'
    p2p_connected: bool
    p2p_connect_ms: float | None
    p2p_direct_first: int
    p2p_relay_first: int
    p2p_refused: int
    failover_latency_ms: float | None
    recovery_latency_ms: float | None
    recovered_to_direct: bool
    ticks_completed: int
    max_k: int
    kmax: int
    schedule_changes: int
    stalls_reported: int
    stalls_recovered: int
    dropped_slots: dict
    desyncs: int
    late_inputs: int
    rtt_summary_ms: dict
    firewall_blocked: int = 0
    extra: dict = field(default_factory=dict)


class MeshClient:
    """Protocol 5 + Forwarding + Extension 3 (P2P) client matching src/native/rust/engine/core/net/adaptive/."""

    def __init__(self, sim, spec: PeerSpec):
        self.sim = sim
        self.spec = spec
        self.slot = spec.slot
        self.region = spec.region
        self.lan_ip = f'192.168.{self.slot}.10'
        self.report_port = 5000 + self.slot
        self.p2p_port = 6000 + self.slot
        self.ip = self.lan_ip if spec.nat_kind != 'open' else f'{REGION_PREFIX[spec.region]}.{10 + self.slot}'
        self.realm = None

        # Echo discovery state
        self.echo_sent = {}          # nonce -> (region, sent_at)
        self.site_pings = {}         # region -> rtt_ms
        self.home_region = None
        self.home_pop_addr = None

        # Protocol 5 adaptive + forwarding state
        self.kmax = sim.config.kmax
        self.completed = 0
        self.cursor = 0
        self.mask = 0
        self.schedule = adaptive.Schedule(early=sim.config.early)
        self.schedule.follow = bool(sim.config.delay_follow and sim.config.early)
        self.held = {}
        self.sent = {}
        self.sealed = {}
        self.waiting = None
        self.stopped = None
        self.running = False
        self.inbox = []
        self.empty = 0.0
        self.pending = []
        self.starts = {}
        self.applied = {}
        self.sources = {}
        self.staged_orders = {}
        self.staged_pilot = {}
        self.fwd = {}
        self.fwd_direct_flag = {}    # (source, sender) -> bool
        self.ran = {}
        self.confirmed = set()
        self.final = 0
        self.fwd_runs = 0
        self.fwd_checked = 0
        self.window = relay.LOOKAHEAD_MAX
        self.carry = 1                     # older reports a new one takes along (NGCARRY)

        # Extension 3 P2P state (paths_punch.rs / directs_read.rs)
        self.p2p_told = False
        self.p2p_candidates = {}     # peer -> [addr1, addr2_or_none]
        self.p2p_routes = {}         # peer -> addr
        self.p2p_answered_at = {}    # peer -> float seconds
        self.p2p_nonces = {}         # peer -> int nonce
        self.p2p_probe_sent = {}     # peer -> float seconds
        self.p2p_rtt_us = {}         # peer -> int
        self.p2p_held_us = {}        # peer -> int
        self.p2p_nonce_seq = 0
        self.p2p_next_hello = 0.0
        self.p2p_next_probe = 0.0
        self.p2p_next_report = 0.0
        self.p2p_direct_first = 0
        self.p2p_relay_first = 0
        self.p2p_mismatched = 0
        self.p2p_refused = 0
        self.p2p_sent = 0
        self.p2p_inbox = []          # (source, data, arrived_at) queued while running a frame
        self.p2p_empty = 0.0

        # Freeze spike tracking
        self._frame_freezes = sorted(sim.config.frame_freezes.get(self.slot, ()))
        self._used_freezes = set()

    def fail(self, reason):
        self.stopped = self.stopped or reason

    # ---- Echo discovery ----
    def send_echo_probes(self, now):
        for region, pop_ip in RELAY_POPS.items():
            if region in self.site_pings:
                continue
            nonce = f'{self.slot:02x}{int(now * 1000) & 0xffffffff:08x}{len(self.echo_sent):06x}'
            self.echo_sent[nonce] = (region, now)
            self.sim.client_egress(self, self.report_port, (pop_ip, ECHO_PORT), make_echo_request(nonce), now)

    def handle_echo_reply(self, data, now):
        parsed = parse_echo_reply(data)
        if not parsed:
            return
        nonce, _seen_endpoint = parsed
        sent = self.echo_sent.get(nonce)
        if not sent:
            return
        region, sent_at = sent
        if region not in self.site_pings:
            self.site_pings[region] = round((now - sent_at) * 1000.0, 3)

    # ---- P2P helpers (paths_punch.rs & directs_read.rs) ----
    def p2p_direct(self, peer, now):
        answered = self.p2p_answered_at.get(peer)
        return answered is not None and (now - answered) <= P2P_QUIET_S and peer in self.p2p_routes

    def p2p_poll(self, now):
        if not self.sim.config.p2p or not self.sim.config.forward or self.stopped:
            return
        if not self.p2p_told and now >= self.p2p_next_hello:
            self.p2p_next_hello = now + P2P_HELLO_S
            lan_val = p2p.ip_value(self.ip)
            pkt = f'NGP2PHELLO|5|{TOKEN}|{self.slot}|{lan_val}|{self.p2p_port}'.encode('ascii')
            self.sim.client_egress(self, self.p2p_port, self.home_pop_addr, pkt, now)
        if self.p2p_told and now >= self.p2p_next_probe:
            self.p2p_next_probe = now + P2P_PROBE_S
            self._send_p2p_probes(now)
        if self.p2p_told and now >= self.p2p_next_report:
            self.p2p_next_report = now + P2P_REPORT_S
            self._send_p2p_report(now)

    def _send_p2p_probes(self, now):
        for peer, cands in sorted(self.p2p_candidates.items()):
            if peer == self.slot or not cands:
                continue
            self.p2p_nonce_seq += 1
            nonce = self.p2p_nonce_seq
            self.p2p_nonces[peer] = nonce
            self.p2p_probe_sent[peer] = now
            pkt = f'NGP2PPING|5|{TOKEN}|{peer}|{self.slot}|{nonce}'.encode('ascii')
            route = self.p2p_routes.get(peer)
            if route is not None:
                self.sim.client_egress(self, self.p2p_port, route, pkt, now)
            else:
                for addr in cands:
                    if addr is not None:
                        self.sim.client_egress(self, self.p2p_port, addr, pkt, now)

    def _send_p2p_copies(self, tick, blob, now):
        if not self.sim.config.p2p or not self.sim.config.forward or not self.p2p_told:
            return
        for peer in sorted(self.p2p_candidates):
            if peer == self.slot or not self.p2p_direct(peer, now):
                continue
            pkt = f'NGDIR|5|{TOKEN}|{peer}|{self.slot}|{tick}|{blob}'.encode('ascii')
            self.sim.client_egress(self, self.p2p_port, self.p2p_routes[peer], pkt, now)
            self.p2p_sent += 1

    def _send_p2p_report(self, now):
        named = [peer for peer, cands in sorted(self.p2p_candidates.items()) if cands]
        head = [
            f'NGP2PRTT|5|{TOKEN}|{self.slot}',
            str(self.p2p_direct_first), str(self.p2p_relay_first),
            str(self.p2p_mismatched), str(self.p2p_refused), str(self.p2p_sent),
            str(len(named)),
        ]
        for peer in named:
            rtt_us = self.p2p_rtt_us.get(peer, 0)
            held_us = self.p2p_held_us.get(peer, 0)
            direct_bit = 1 if self.p2p_direct(peer, now) else 0
            head.append(f'{peer},{rtt_us},{held_us},{direct_bit}')
            self.p2p_rtt_us[peer] = 0
        pkt = '|'.join(head).encode('ascii')
        self.sim.client_egress(self, self.report_port, self.home_pop_addr, pkt, now)

    def _receive_p2p_addr(self, f):
        n = int(f[4])
        new_table = {}
        for item in f[5:5 + n]:
            s, ip1, port1, ip2, port2 = (int(v) for v in item.split(','))
            cands = [(p2p.ip_text(ip1), port1)]
            if ip2 and port2:
                cands.append((p2p.ip_text(ip2), port2))
            new_table[s] = cands
        for peer in set(self.p2p_candidates) | set(new_table):
            if self.p2p_candidates.get(peer) != new_table.get(peer):
                if peer in new_table:
                    self.p2p_candidates[peer] = new_table[peer]
                else:
                    self.p2p_candidates.pop(peer, None)
                self.p2p_routes.pop(peer, None)
                self.p2p_answered_at.pop(peer, None)
        self.p2p_told = True

    def _named_in(self, peer, source, kind):
        route = self.p2p_routes.get(peer)
        cands = self.p2p_candidates.get(peer, ())
        if route is not None and source == route:
            return True
        if source in cands:
            return True
        # Optional peer-reflexive learning (NGNAT/1 style) vs shipped Rust directs_read.rs exact-port check
        if self.sim.config.peer_reflexive and kind in ('NGP2PPING', 'NGP2PPONG'):
            if any(c is not None and c[0] == source[0] for c in cands):
                return True
        return False

    def deliver_p2p(self, source, data, now):
        if self.stopped or not self.sim.config.p2p:
            return
        if self.running:
            self.p2p_inbox.append((source, data, now))
            return
        self._process_p2p(source, data, now, held_us=0)

    def _drain_p2p(self, now):
        for source, data, _arrived in self.p2p_inbox:
            held_us = min(10**9, max(0, round(1e6 * (now - self.p2p_empty))))
            self._process_p2p(source, data, now, held_us=held_us)
            if self.stopped:
                break
        self.p2p_inbox = []
        self.p2p_empty = now

    def _process_p2p(self, source, data, now, held_us):
        try:
            f = data.decode('ascii').split('|')
        except UnicodeError:
            self.p2p_refused += 1
            return
        if len(f) < 6 or f[1] != '5' or f[2] != TOKEN or f[3] != str(self.slot):
            self.p2p_refused += 1
            return
        kind = f[0]
        if kind not in ('NGDIR', 'NGP2PPING', 'NGP2PPONG') or not f[4].isdigit():
            self.p2p_refused += 1
            return
        sender = int(f[4])
        if sender == self.slot or not (1 <= sender <= self.sim.n):
            self.p2p_refused += 1
            return
        if not self._named_in(sender, source, kind):
            self.p2p_refused += 1
            return
        if kind == 'NGP2PPING':
            if len(f) != 6 or not f[5].isdigit():
                self.p2p_refused += 1
                return
            if sender not in self.p2p_routes:
                self.p2p_routes[sender] = source
            pong = f'NGP2PPONG|5|{TOKEN}|{sender}|{self.slot}|{f[5]}|{held_us}'.encode('ascii')
            self.sim.client_egress(self, self.p2p_port, source, pong, now)
        elif kind == 'NGP2PPONG':
            if len(f) != 7 or not f[5].isdigit() or not f[6].isdigit():
                self.p2p_refused += 1
                return
            nonce, peer_held = int(f[5]), int(f[6])
            if nonce == 0 or nonce != self.p2p_nonces.get(sender):
                return
            self.p2p_nonces[sender] = 0
            rtt_us = max(1, round(1e6 * (now - self.p2p_probe_sent.get(sender, now))))
            self.p2p_rtt_us[sender] = rtt_us
            self.p2p_held_us[sender] = min(rtt_us, min(10**9, peer_held) + held_us)
            self.p2p_answered_at[sender] = now
            self.p2p_routes[sender] = source
            self.sim.note_p2p_pong(self.slot, sender, now)
        elif kind == 'NGDIR':
            if len(f) != 7 or not f[5].isdigit():
                self.p2p_refused += 1
                return
            self._keep_copy(int(f[5]), sender, f[6], direct=True, now=now)

    # ---- Copies rule (copies_decode.rs) ----
    def _keep_copy(self, source_tick, sender, blob, direct, now):
        if not self.sim.config.forward or source_tick < self.cursor or source_tick >= self.cursor + 32:
            return
        have = self.fwd.setdefault(source_tick, {})
        key = (source_tick, sender)
        if sender not in have:
            have[sender] = blob
            self.fwd_direct_flag[key] = direct
            if direct:
                self.p2p_direct_first += 1
            else:
                self.p2p_relay_first += 1
        elif have[sender] == blob:
            pass
        elif direct:
            self.p2p_mismatched += 1
        elif self.fwd_direct_flag.get(key, False):
            have[sender] = blob
            self.fwd_direct_flag[key] = False
            self.p2p_mismatched += 1
        else:
            return self.fail('forward_twice')
        if self.waiting is not None:
            self.try_run(now)

    # ---- Protocol 5 reports, permits, inputs ----
    def proposal(self, c):
        if self.schedule.entries and self.schedule.quiet(c):
            return ''
        parts = [f'01{self.slot:02x}{made:06x}' for made in self.pending[:20]]
        self.pending = self.pending[20:]
        if not self.schedule.entries:
            return ''.join(parts)
        lag = self.schedule.lag(c)
        if (c + self.slot) % 11 == 0:
            parts.append(f'02{self.slot:02x}{c + lag:06x}')
        if self.sim.config.pilot:
            pilot = lag if self.schedule.follow else self.schedule.entries[0][2]
            parts.append(f'03{self.slot:02x}{c:06x}{c + pilot:06x}')
        return ''.join(parts)

    def send_hellos(self, now):
        if self.sim.config.early:
            self.sim.client_egress(self, self.report_port, self.home_pop_addr,
                                   f'NGEARLY|5|{TOKEN}|{self.slot}|1'.encode('ascii'), now)
            if self.sim.config.delay_follow:
                self.sim.client_egress(self, self.report_port, self.home_pop_addr,
                                       f'NGDELAY|5|{TOKEN}|{self.slot}|1'.encode('ascii'), now)
        if self.sim.config.forward:
            self.sim.client_egress(self, self.report_port, self.home_pop_addr,
                                   f'NGFWDON|5|{TOKEN}|{self.slot}|1'.encode('ascii'), now)
            self.sim.client_egress(self, self.report_port, self.home_pop_addr,
                                   f'NGFWDON|5|{TOKEN}|{self.slot}|{adaptive.FORWARD_MAX}'.encode('ascii'), now)

    def report(self, now):
        c = self.completed
        if self.stopped:
            return
        if (c * 7 + self.slot) % 5 == 0:
            self.pending.append(c)
        blob = self.proposal(c)
        if blob and self.schedule.entries and self.schedule.quiet(c):
            return self.fail('quiet')
        self.sealed[c] = blob
        packet = make_state_packet(self.slot, c, blob=blob, clients=self.sim.n,
                                   epoch=len(self.schedule), hz=self.sim.config.tick_hz)
        self.sent[c] = [packet, now]
        keep_back = max(self.kmax, self.window) + 2
        for old in [t for t in self.sent if t < c - keep_back]:
            del self.sent[old]
        self.sim.client_egress(self, self.report_port, self.home_pop_addr, packet, now)
        # Copies of the reports before it (lookahead/reports_write.rs send_new: redundant, 1 unless the relay said more)
        for older in range(c - 1, max(-1, c - 1 - self.carry), -1):
            if older in self.sent:
                self.sim.client_egress(self, self.report_port, self.home_pop_addr, self.sent[older][0], now)
        self._send_p2p_copies(c, blob, now)
        if c == 0:
            self.send_hellos(now)
        self.drain(now)
        self.try_run(now)

    def drain(self, now):
        self.p2p_poll(now)
        self._drain_p2p(now)
        if self.stopped:
            return
        for nonce in self.inbox:
            held = min(10**9, max(0, round(1e6 * (now - self.empty))))
            self.sim.client_egress(self, self.report_port, self.home_pop_addr,
                                   f'NGPONG|5|{TOKEN}|{self.slot}|{nonce}|{held}'.encode('ascii'), now)
        self.inbox = []
        self.empty = now

    def deliver_report_port(self, data, now):
        if data.startswith(master_udp.SEEN_MAGIC + b'|'):
            self.handle_echo_reply(data, now)
            return
        if self.stopped:
            return
        f = data.decode('ascii').split('|')
        kind = f[0]
        if kind == 'NGPING':
            if self.running:
                self.inbox.append(f[4])
            else:
                self.sim.client_egress(self, self.report_port, self.home_pop_addr,
                                       f'NGPONG|5|{TOKEN}|{self.slot}|{f[4]}|0'.encode('ascii'), now)
            return
        if kind in ('NGSTOP', 'NGDROP'):
            return self.fail(kind)
        if kind == 'NGFWDW':
            self.window = max(self.window, min(int(f[4]), adaptive.FORWARD_MAX))
            return
        if kind == 'NGCARRY':
            self.carry = max(1, min(int(f[4]), adaptive.LineLoss.CARRY))
            return
        if kind == 'NGP2PADDR':
            self._receive_p2p_addr(f)
            self.p2p_poll(now)
            return
        if kind == 'NGFWD':
            self._keep_copy(int(f[5]), int(f[4]), f[6], direct=False, now=now)
            return
        if kind != 'NGGO':
            return
        tick = int(f[4])
        source = None if f[5] == '-' else int(f[5])
        epoch = int(f[6])
        entry = tuple(map(int, f[7].split(':')))
        mask = int(f[8].split('~', 1)[0], 16)
        blobs = f[9:]
        late = tick <= self.completed and self.sim.config.forward and tick in self.ran
        if tick <= self.completed and not late:
            return
        if not late and tick > self.completed + 1 + self.kmax:
            return self.fail('ahead')
        if len(blobs) != self.sim.n:
            return self.fail('malformed')
        if source is None:
            if any(blobs):
                return self.fail('gap_inputs')
        elif not (source <= self.completed and tick - source <= self.kmax + 1 and blobs[self.slot - 1] == self.sealed[source]):
            return self.fail('own_proposal')
        # Schedule epoch check & adoption (permits_decode.rs: runs for BOTH normal and late permits)
        if epoch == len(self.schedule) + 1:
            if not self.schedule.valid(*entry, self.kmax):
                return self.fail('entry')
            self.schedule.add(*entry, self.kmax)
            if len(self.schedule) > 1 and self.schedule.first_affected(len(self.schedule) - 1) <= self.completed:
                return self.fail('late_entry')
        elif not 1 <= epoch <= len(self.schedule) or tuple(self.schedule.entries[epoch - 1]) != entry:
            return self.fail('entry_conflict')
        if late:
            if (source, mask, tuple(blobs)) != self.ran.pop(tick):
                return self.fail('forward_differs')
            self.fwd_checked += 1
            self.confirm(tick)
            return
        permit = (source, epoch, mask, blobs)
        if tick in self.held and self.held[tick] != permit:
            return self.fail('conflict')
        self.held[tick] = permit
        if self.waiting is not None:
            self.try_run(now)

    def confirm(self, tick):
        self.confirmed.add(tick)
        while self.final + 1 in self.confirmed:
            self.final += 1
            self.confirmed.discard(self.final)

    def forward_ready(self, want):
        if not self.sim.config.forward or not self.schedule.entries or (len(self.schedule) != 1 and not self.schedule.follow):
            return None
        lag = max(lag for _, lag, _ in self.schedule.entries[-2:])
        if want > self.final + self.window - (lag - 1):
            return None
        if len(self.schedule) > 1 and self.schedule.apply(self.cursor) > want:
            return [''] * self.sim.n
        if self.schedule.apply(self.cursor) != want or self.cursor not in self.sealed:
            return None
        have = self.fwd.get(self.cursor, {})
        blobs = []
        for s in range(1, self.sim.n + 1):
            if s == self.slot:
                blobs.append(self.sealed[self.cursor])
            elif (self.mask >> (s - 1)) & 1:
                blobs.append('')
            elif s in have:
                blobs.append(have[s])
            else:
                return None
        return blobs

    def _frame_duration(self, now):
        base = 1.0 / self.sim.config.tick_hz
        for idx, (start_s, duration_s) in enumerate(self._frame_freezes):
            if idx not in self._used_freezes and now >= start_s:
                self._used_freezes.add(idx)
                return base + duration_s
        return base

    def try_run(self, now):
        if self.stopped or self.running:
            return
        want = self.completed + 1
        if want not in self.held and (forwarded := self.forward_ready(want)) is not None:
            source = self.cursor if self.schedule.apply(self.cursor) == want else None
            self.held[want] = (source, len(self.schedule), self.mask, forwarded)
            self.ran[want] = (source, self.mask, tuple(forwarded))
            self.fwd_runs += 1
            self.fwd.pop(source, None)
        elif want in self.held:
            self.confirm(want)
        if want not in self.held:
            if self.waiting is None:
                self.waiting = now
                self.sim.push(now, 'client_poll', self.slot)
            return
        source, _epoch, mask, blobs = self.held.pop(want)
        expected = self.cursor if self.schedule.apply(self.cursor) == want else None
        if source != expected:
            return self.fail('source')
        if expected is not None:
            self.cursor = self.schedule.next_source(self.cursor)
        if (mask & self.mask) != self.mask:
            return self.fail('mask')
        self.mask = mask
        if (mask >> (self.slot - 1)) & 1:
            return self.fail('dropped')
        self.waiting = None
        self.starts[want] = now
        self.applied[want] = tuple(blobs)
        self.sources[want] = source
        for blob in blobs:
            for item in parse_blob_items(blob):
                if item[0] == '02':
                    if item[2] < want:
                        self.sim.late_inputs.append(('order', self.slot, want, item))
                    self.staged_orders.setdefault(item[2], []).append(item)
                elif item[0] == '03':
                    if self.schedule.follow and item[3] != want:
                        self.sim.late_inputs.append(('pilot_step', self.slot, want, item))
                    if item[3] < want + (0 if self.sim.config.early else 1):
                        self.sim.late_inputs.append(('pilot', self.slot, want, item))
                    staged = self.staged_pilot.setdefault(item[1], {})
                    if item[3] in staged:
                        self.sim.late_inputs.append(('pilot_twice', self.slot, item))
                    staged[item[3]] = item[2]
        self.running = True
        self.empty = now
        self.p2p_empty = now
        self.sim.push(now + self._frame_duration(now), 'frame_done', self.slot, want)

    def poll(self, now):
        if self.waiting is None or self.stopped:
            return
        if now - self.waiting > 60.0:
            return self.fail('timeout')
        self.p2p_poll(now)
        for tick, entry in sorted(self.sent.items()):
            if now - entry[1] >= RESEND_S - 1e-9:
                entry[1] = now
                self.sim.client_egress(self, self.report_port, self.home_pop_addr, entry[0], now)
                if tick == 0:
                    self.send_hellos(now)
        self.sim.push(now + 0.025, 'client_poll', self.slot)

    def frame_done(self, tick, now):
        self.running = False
        self.completed = tick
        self.report(now)


class RelayMeshSoak:
    """Virtual-time multi-region US/EU relay mesh + RFC 4787 NAT/CGNAT + AdaptiveBarrier soak simulation."""

    def __init__(self, config: SoakConfig):
        self.config = config
        self.n = len(config.peers)
        self.rng = random.Random(config.seed)
        self.events = []
        self.seq = 0
        self.now = 0.0
        self.late_inputs = []
        self.notices = []

        # Simulated public nodes (NATs or open hosts) keyed by public IP
        self.public_nodes = {}       # public_ip -> Nat or MeshClient
        self.nats = []
        self.firewalls = []
        self.clients = {}
        self.cgnat_gateways = {}     # region -> shared carrier-grade symmetric Nat
        for spec in config.peers:
            client = MeshClient(self, spec)
            self.clients[spec.slot] = client
            self._place_client(client, spec)

        # Multi-region POP state
        self.home_relays = {}        # slot -> region
        self.authoritative_region = None
        self.backbone_up = 0
        self.backbone_down = 0
        self.raw_proxy_ports = {}    # (region, client_pub_addr) -> (pop_ip, proxy_port)
        self.raw_proxy_reverse = {}  # (pop_ip, proxy_port) -> (region, client_pub_addr)
        self.raw_proxy_next = 40000

        # Real AdaptiveBarrier (created after home relay selection)
        self.barrier = None
        self.client_home_by_pub = {}  # client_pub_ip -> home_region

        # Failover & recovery latency tracking
        self.p2p_first_pong_s = None
        self.p2p_was_direct = False
        self.p2p_failover_s = None
        self.p2p_recovered_s = None
        self._outage_checked = False
        self._recovery_checked = False

    def _place_client(self, client, spec: PeerSpec):
        kind = spec.nat_kind
        prefix = REGION_PREFIX[spec.region]
        if kind == 'open':
            self.public_nodes[client.ip] = client
            return
        if kind == 'cgnat':
            carrier = self.cgnat_gateways.get(spec.region)
            if carrier is None:
                carrier = nat_sim.Nat(
                    f'cgnat_{spec.region}', f'{prefix}.100',
                    mapping='apdm', filtering='apdf', allocation='sequential',
                    timeout_ms=spec.nat_timeout_ms, seed=self.config.seed + len(self.nats),
                )
                self.cgnat_gateways[spec.region] = carrier
                self.public_nodes[carrier.ip] = carrier
                self.nats.append(carrier)
            home = nat_sim.Nat(
                f'home_{spec.slot}', f'{CGNAT_PREFIX[spec.region]}.{spec.slot}',
                mapping='eim', filtering='apdf',
                timeout_ms=spec.nat_timeout_ms, seed=self.config.seed + 100 + spec.slot,
            )
            home.realm = carrier
            carrier.inside[home.ip] = home
            client.realm = home
            home.inside[client.ip] = client
            self.nats.append(home)
            return
        if kind == 'firewall_block':
            fw = FirewallNat(
                f'fw_{spec.slot}', f'{prefix}.{10 + spec.slot}',
                timeout_ms=spec.nat_timeout_ms, seed=self.config.seed + spec.slot,
            )
            client.realm = fw
            fw.inside[client.ip] = client
            self.public_nodes[fw.ip] = fw
            self.nats.append(fw)
            self.firewalls.append(fw)
            return
        mapping, filtering = nat_sim.PRESETS[kind]
        alloc = 'sequential' if kind == 'symmetric' else 'preserve'
        nat = nat_sim.Nat(
            f'nat_{spec.slot}', f'{prefix}.{10 + spec.slot}',
            mapping=mapping, filtering=filtering, allocation=alloc,
            timeout_ms=spec.nat_timeout_ms, seed=self.config.seed + spec.slot,
        )
        if spec.mapped_port is not None:
            nat.add_static((client.ip, client.p2p_port), spec.mapped_port)
        client.realm = nat
        nat.inside[client.ip] = client
        self.public_nodes[nat.ip] = nat
        self.nats.append(nat)

    def push(self, at, kind, *data):
        self.seq += 1
        heapq.heappush(self.events, (at, self.seq, kind, data))

    def _jitter_s(self):
        return self.rng.uniform(0.0, self.config.jitter_ms / 2000.0) if self.config.jitter_ms else 0.0

    def _is_frozen(self, slot, now):
        for target, start_s, end_s in self.config.net_freezes:
            if (target is None or target == slot) and start_s <= now < end_s:
                return True
        return False

    def _is_p2p_outage(self, now):
        return any(start_s <= now < end_s for start_s, end_s in self.config.p2p_outages)

    def _hop_lost(self, now, slot=None, allow_loss=True):
        if self._is_frozen(slot, now):
            return True
        return bool(allow_loss and self.config.loss and self.rng.random() < self.config.loss)

    def _egress_nat_chain(self, client, local_port, dest, now):
        """Translate outbound packet through client's NAT/CGNAT/firewall chain -> (pub_src) or None if blocked."""
        cur_src = (client.ip, local_port)
        realm = client.realm
        t_ms = int(round(now * 1000.0))
        while realm is not None:
            cur_src = realm.outbound(cur_src, dest, t_ms)
            if cur_src is None:
                return None
            realm = realm.realm
        return cur_src

    def _deliver_nat_chain(self, pub_dest, source, data, now):
        """Deliver inbound packet from internet through target NAT/CGNAT/firewall chain to client."""
        node = self.public_nodes.get(pub_dest[0])
        if node is None:
            return
        cur_dest = pub_dest
        t_ms = int(round(now * 1000.0))
        while isinstance(node, nat_sim.Nat):
            nxt = node.inbound(cur_dest[1], source, t_ms)
            if nxt is None:
                return
            node = node.inside.get(nxt[0])
            if node is None:
                return
            cur_dest = nxt
        if isinstance(node, MeshClient):
            if cur_dest[1] == node.report_port:
                node.deliver_report_port(data, now)
            elif cur_dest[1] == node.p2p_port:
                node.deliver_p2p(source, data, now)

    def _pop_region(self, ip):
        for region, pop_ip in RELAY_POPS.items():
            if pop_ip == ip:
                return region
        return None

    def client_egress(self, client, local_port, dest, data, now):
        pub_src = self._egress_nat_chain(client, local_port, dest, now)
        if pub_src is None:
            return
        pop_region = self._pop_region(dest[0])
        if pop_region is not None:
            # Packet to a regional POP (echo or relay)
            is_echo = dest[1] == ECHO_PORT
            if self._hop_lost(now, slot=client.slot, allow_loss=not is_echo):
                return
            delay = client.spec.access_ms / 1000.0
            if pop_region != client.region:
                delay += self.config.backbone_ms / 1000.0
            if not is_echo:
                delay += self._jitter_s()
            self.push(now + delay, 'pop_arrive', pop_region, pub_src, dest[1], data, client.slot)
            return
        # Direct P2P packet to another peer's public IP
        if self._is_p2p_outage(now) or self._hop_lost(now, slot=client.slot):
            return
        peer_node = self.public_nodes.get(dest[0])
        if peer_node is None:
            return
        # Determine whether peers are in same region or cross-region
        peer_region = 'us' if dest[0].startswith(US_SUBNET_PREFIX + '.') else 'eu'
        base_ms = self.config.same_region_direct_ms if peer_region == client.region else self.config.direct_ms
        delay = base_ms / 1000.0 + self._jitter_s()
        self.push(now + delay, 'peer_arrive', pub_src, dest, data)

    def _pop_arrive(self, pop_region, pub_src, port, data, sender_slot, now):
        pop_ip = RELAY_POPS[pop_region]
        if port == ECHO_PORT:
            reply = master_udp.echo_reply(data, pub_src)
            if reply is None:
                return
            client = self.clients[sender_slot]
            delay = client.spec.access_ms / 1000.0
            if pop_region != client.region:
                delay += self.config.backbone_ms / 1000.0
            self.push(now + delay, 'net_deliver', (pop_ip, ECHO_PORT), pub_src, reply)
            return
        if port != RELAY_PORT or self.barrier is None:
            return
        self.client_home_by_pub[pub_src[0]] = pop_region
        if pop_region != self.authoritative_region:
            # Cross-region US <-> EU relay backbone forwarding!
            self.backbone_up += 1
            if self._hop_lost(now, slot=None):
                return
            if self.config.raw_backbone_proxy:
                # Raw NAT-style forwarder (udp_forward.py): replaces client IP with home POP IP
                key = (pop_region, pub_src)
                if key not in self.raw_proxy_ports:
                    self.raw_proxy_next += 1
                    proxy_addr = (pop_ip, self.raw_proxy_next)
                    self.raw_proxy_ports[key] = proxy_addr
                    self.raw_proxy_reverse[proxy_addr] = (pop_region, pub_src)
                forwarded_src = self.raw_proxy_ports[key]
            else:
                # Encapsulated mesh backbone tunnel: preserves edge-observed client endpoint
                forwarded_src = pub_src
            delay = self.config.backbone_ms / 1000.0 + self._jitter_s()
            self.push(now + delay, 'barrier_arrive', forwarded_src, data, pop_region)
            return
        self._barrier_arrive(pub_src, data, pop_region, now)

    def _barrier_arrive(self, src_addr, data, ingress_region, now):
        out = self.barrier.receive(data, src_addr, now)
        self._send_barrier_out(out, now)

    def _send_barrier_out(self, out, now):
        auth_ip = RELAY_POPS[self.authoritative_region]
        for dest, packet in out:
            if self.config.raw_backbone_proxy and dest in self.raw_proxy_reverse:
                home_region, real_dest = self.raw_proxy_reverse[dest]
                self.backbone_down += 1
                if self._hop_lost(now, slot=None):
                    continue
                delay = self.config.backbone_ms / 1000.0 + self._jitter_s()
                self.push(now + delay, 'pop_egress', home_region, real_dest, packet)
                continue
            home_region = self.client_home_by_pub.get(dest[0], self.authoritative_region)
            if home_region != self.authoritative_region:
                self.backbone_down += 1
                if self._hop_lost(now, slot=None):
                    continue
                delay = self.config.backbone_ms / 1000.0 + self._jitter_s()
                self.push(now + delay, 'pop_egress', home_region, dest, packet)
            else:
                self._pop_egress(home_region, dest, packet, now)

    def _pop_egress(self, pop_region, dest, packet, now):
        pop_ip = RELAY_POPS[pop_region]
        slot = self._slot_for_pub_ip(dest[0])
        if self._hop_lost(now, slot=slot):
            return
        access_ms = self.clients[slot].spec.access_ms if slot in self.clients else 10.0
        delay = access_ms / 1000.0 + self._jitter_s()
        self.push(now + delay, 'net_deliver', (pop_ip, RELAY_PORT), dest, packet)

    def _slot_for_pub_ip(self, pub_ip):
        for slot, c in self.clients.items():
            node = c.realm
            while node is not None and node.realm is not None:
                node = node.realm
            ip = c.ip if node is None else node.ip
            if ip == pub_ip:
                return slot
        return None

    def note_p2p_pong(self, slot, peer, now):
        if self.p2p_first_pong_s is None:
            self.p2p_first_pong_s = now

    def _track_failover_state(self, now):
        if not self.config.p2p or self.barrier is None or self.barrier.p2p is None:
            return
        pairs = [(a, b) for a in self.clients for b in self.clients if a < b]
        any_direct = any(
            self.barrier.p2p.direct_ms(a, b, now - 10.0, 'mid', 0.9, now) is not None
            for a, b in pairs
        )
        if any_direct:
            self.p2p_was_direct = True
        if self.config.p2p_outages:
            cut_start, cut_end = self.config.p2p_outages[0]
            if not self._outage_checked and now >= cut_start and not any_direct and self.p2p_was_direct:
                self._outage_checked = True
                self.p2p_failover_s = now - cut_start
            if self._outage_checked and not self._recovery_checked and now >= cut_end and any_direct:
                self._recovery_checked = True
                self.p2p_recovered_s = now - cut_end

    def _run_echo_discovery(self):
        """Phase 0: each client probes US & EU echo POPs to select lowest-RTT home relay."""
        for client in self.clients.values():
            client.send_echo_probes(0.0)
        # Advance up to 2.0 s virtual time until every client has measured both POPs
        while self.events and self.events[0][0] <= 2.0:
            now, _, kind, data = heapq.heappop(self.events)
            self.now = now
            if kind == 'pop_arrive':
                self._pop_arrive(*data, now)
            elif kind == 'net_deliver':
                src, dst, pkt = data
                self._deliver_nat_chain(dst, src, pkt, now)
            if all(len(c.site_pings) == len(RELAY_POPS) for c in self.clients.values()):
                break
        regions = list(RELAY_POPS.keys())
        all_pings = []
        for slot, client in sorted(self.clients.items()):
            checked = master_sites.parse_pings(client.site_pings)
            home = master_sites.choose(regions, [checked]) or client.region
            client.home_region = home
            client.home_pop_addr = (RELAY_POPS[home], RELAY_PORT)
            self.home_relays[slot] = home
            all_pings.append(checked)
        self.authoritative_region = master_sites.choose(regions, all_pings) or 'us'
        # Reset event clock to 0.0 for the lockstep session
        self.events.clear()
        self.now = 0.0

    def run(self) -> SoakResult:
        self._run_echo_discovery()
        cfg = self.config
        self.barrier = adaptive.AdaptiveBarrier(
            TOKEN,
            ticks=cfg.ticks,
            hold_tick=10**9,
            clients=self.n,
            remote=True,
            kmax=cfg.kmax,
            tick_hz=cfg.tick_hz,
            forward=cfg.forward,
            early=cfg.early,
            delay=cfg.delay_follow,
            changes=not cfg.forward,
            stall_report_ms=cfg.stall_report_ms,
            stall_drop_ms=cfg.stall_drop_ms,
            p2p=cfg.p2p and cfg.forward,
        )
        for client in self.clients.values():
            client.report(0.0)
        self.push(0.0, 'relay_poll')
        while self.events:
            now, _, kind, data = heapq.heappop(self.events)
            if now > cfg.horizon_s:
                break
            self.now = now
            if kind == 'pop_arrive':
                self._pop_arrive(*data, now)
            elif kind == 'barrier_arrive':
                self._barrier_arrive(*data, now)
            elif kind == 'pop_egress':
                self._pop_egress(*data, now)
            elif kind == 'net_deliver':
                src, dst, pkt = data
                self._deliver_nat_chain(dst, src, pkt, now)
            elif kind == 'peer_arrive':
                src, dst, pkt = data
                self._deliver_nat_chain(dst, src, pkt, now)
            elif kind == 'relay_poll':
                out = self.barrier.poll(now)
                self._send_barrier_out(out, now)
                self.notices += self.barrier.take_notices()
                self._track_failover_state(now)
                if not (self.barrier.done or self.barrier.failed) or not all(c.stopped for c in self.clients.values()):
                    self.push(now + 0.005, 'relay_poll')
            elif kind == 'client_poll':
                self.clients[data[0]].poll(now)
            elif kind == 'frame_done':
                self.clients[data[0]].frame_done(data[1], now)
            if all(c.stopped for c in self.clients.values()):
                break
        return self._build_result()

    def _verify_exactness(self):
        slots = sorted(self.clients)
        ref = self.clients[slots[0]]
        if not ref.applied:
            return 'no_ticks_applied'
        for s in slots:
            c = self.clients[s]
            common = set(c.applied) & set(ref.applied)
            if not all(c.applied[t] == ref.applied[t] for t in common):
                return f'input_mismatch_slot_{s}'
            if not all(c.sources[t] == ref.sources[t] for t in common):
                return f'source_mismatch_slot_{s}'
        if self.late_inputs:
            return f'late_inputs_{len(self.late_inputs)}'
        seen = {}
        for tick in sorted(ref.applied):
            for blob in ref.applied[tick]:
                for item in parse_blob_items(blob):
                    if item[0] == '01':
                        key = item[1:]
                        if key in seen:
                            return f'duplicate_input_{key}'
                        if key[1] >= tick:
                            return f'future_input_{key}_at_{tick}'
                        seen[key] = tick
        max_tick = max(ref.applied)
        for s in slots:
            for c_tick in range(max_tick):
                if (c_tick * 7 + s) % 5 == 0 and c_tick + 20 < max_tick - self.config.kmax - 8:
                    if (s, c_tick) not in seen:
                        return f'missing_input_slot_{s}_tick_{c_tick}'
        sources = [ref.sources[t] for t in sorted(ref.sources) if ref.sources[t] is not None]
        if sources != sorted(set(sources)):
            return 'non_monotonic_sources'
        if any(self.barrier.schedule.quiet(c_tick) for c_tick in sources):
            return 'quiet_source_applied'
        return ''

    def _build_result(self) -> SoakResult:
        summary = self.barrier.summary()
        adapt = summary['adaptive']
        schedule = adapt['schedule']
        ks = [entry['k'] for entry in schedule] or [0]
        max_k = max(ks)
        exact_err = self._verify_exactness()
        stalls_ended = sum(1 for n in self.notices if n.startswith('NATIVE_GATE STALL_END '))
        direct_first = sum(c.p2p_direct_first for c in self.clients.values())
        relay_first = sum(c.p2p_relay_first for c in self.clients.values())
        p2p_refused = sum(c.p2p_refused for c in self.clients.values()) + (self.barrier.p2p.refused if self.barrier.p2p else 0)
        p2p_connected = self.p2p_was_direct or self.p2p_first_pong_s is not None
        p2p_mode = 'off' if not self.config.p2p else ('direct' if p2p_connected else 'relay_fallback')
        ticks_completed = min((c.completed for c in self.clients.values()), default=0)
        desyncs = len(self.barrier.mismatches)
        fw_blocked = sum(fw.blocked_outbound + fw.blocked_inbound for fw in self.firewalls)

        reasons = []
        if summary['verdict'] != 'pass':
            reasons.append(f'barrier={summary["verdict"]}:{self.barrier.failed}')
        if ticks_completed < self.config.ticks:
            reasons.append(f'ticks={ticks_completed}/{self.config.ticks}')
        if self.barrier.dropped:
            reasons.append(f'dropped={self.barrier.dropped}')
        if desyncs:
            reasons.append(f'desyncs={desyncs}')
        if max_k > self.config.kmax:
            reasons.append(f'k_exceeded={max_k}>{self.config.kmax}')
        if exact_err:
            reasons.append(exact_err)
        if self.config.expected_p2p is not None and p2p_connected != self.config.expected_p2p:
            reasons.append(f'p2p_expected={self.config.expected_p2p}_got={p2p_connected}')
        for s, c in self.clients.items():
            if c.stopped != 'NGSTOP':
                reasons.append(f'slot{s}_stop={c.stopped}')

        return SoakResult(
            name=self.config.name,
            passed=not reasons,
            verdict=summary['verdict'],
            reason='ok' if not reasons else '; '.join(reasons),
            nat_pair=' <-> '.join(p.nat_kind for p in self.config.peers),
            regions=' <-> '.join(p.region.upper() for p in self.config.peers),
            home_relays=dict(self.home_relays),
            authoritative_region=self.authoritative_region,
            backbone_packets=self.backbone_up + self.backbone_down,
            p2p_mode=p2p_mode,
            p2p_connected=p2p_connected,
            p2p_connect_ms=round(self.p2p_first_pong_s * 1000.0, 1) if self.p2p_first_pong_s is not None else None,
            p2p_direct_first=direct_first,
            p2p_relay_first=relay_first,
            p2p_refused=p2p_refused,
            failover_latency_ms=round(self.p2p_failover_s * 1000.0, 1) if self.p2p_failover_s is not None else None,
            recovery_latency_ms=round(self.p2p_recovered_s * 1000.0, 1) if self.p2p_recovered_s is not None else None,
            recovered_to_direct=self._recovery_checked,
            ticks_completed=ticks_completed,
            max_k=max_k,
            kmax=self.config.kmax,
            schedule_changes=max(0, len(schedule) - 1),
            stalls_reported=len(self.barrier.stalls),
            stalls_recovered=stalls_ended,
            dropped_slots=dict(self.barrier.dropped),
            desyncs=desyncs,
            late_inputs=len(self.late_inputs),
            rtt_summary_ms={s: adapt['rtt_ms'][s].get('p90') for s in sorted(self.clients)},
            firewall_blocked=fw_blocked,
            extra={
                'schedule_lags': [entry['lag'] for entry in schedule],
                'site_pings': {s: dict(c.site_pings) for s, c in sorted(self.clients.items())},
                'backbone_up': self.backbone_up,
                'backbone_down': self.backbone_down,
            },
        )


# ---- Real Loopback UDP Harness (127.0.0.1, zero external network) ---------------------------------

class LoopbackBackboneProxy(threading.Thread):
    """Loopback UDP regional backbone forwarder with per-client upstream sockets (like udp_forward.py)
    plus configurable one-way delay, jitter, and packet loss. Runs strictly on 127.0.0.1."""

    def __init__(self, remote_port, one_way_ms=0.0, jitter_ms=0.0, loss=0.0, seed=1):
        super().__init__(daemon=True, name='loopback-backbone')
        self.remote = ('127.0.0.1', remote_port)
        self.one_way = one_way_ms / 1000.0
        self.jitter = jitter_ms / 1000.0
        self.loss = loss
        self.rng = random.Random(seed)
        self.local = socket.socket(socket.AF_INET, socket.SOCK_DGRAM)
        self.local.bind(('127.0.0.1', 0))
        self.local.setblocking(False)
        self.port = self.local.getsockname()[1]
        self.upstream = {}            # client_addr -> upstream socket
        self.by_up = {}               # upstream socket -> client_addr
        self.queue = []               # (due, seq, sock, data, dest_or_none)
        self.seq = 0
        self.up_count = 0
        self.down_count = 0
        self.dropped = 0
        self.running = True

    def stop(self):
        self.running = False
        if self.is_alive():
            self.join(timeout=2.0)

    def _delay(self):
        return self.one_way + (self.rng.uniform(0.0, self.jitter) if self.jitter else 0.0)

    def run(self):
        try:
            while self.running:
                now = time.monotonic()
                wait = 0.01 if not self.queue else max(0.0, min(0.01, self.queue[0][0] - now))
                sockets = [self.local] + list(self.by_up)
                readable, _, _ = select.select(sockets, [], [], wait)
                now = time.monotonic()
                for sock in readable:
                    try:
                        data, addr = sock.recvfrom(65536)
                    except OSError:
                        continue
                    if self.loss and self.rng.random() < self.loss:
                        self.dropped += 1
                        continue
                    if sock is self.local:
                        up = self.upstream.get(addr)
                        if up is None:
                            up = socket.socket(socket.AF_INET, socket.SOCK_DGRAM)
                            up.bind(('127.0.0.1', 0))
                            up.setblocking(False)
                            self.upstream[addr] = up
                            self.by_up[up] = addr
                        self.up_count += 1
                        self.seq += 1
                        heapq.heappush(self.queue, (now + self._delay(), self.seq, up, data, self.remote))
                    else:
                        peer = self.by_up.get(sock)
                        if peer is not None:
                            self.down_count += 1
                            self.seq += 1
                            heapq.heappush(self.queue, (now + self._delay(), self.seq, self.local, data, peer))
                while self.queue and self.queue[0][0] <= now:
                    _, _, sock, data, dest = heapq.heappop(self.queue)
                    try:
                        sock.sendto(data, dest)
                    except OSError:
                        pass
        finally:
            self.local.close()
            for sock in list(self.by_up):
                try:
                    sock.close()
                except OSError:
                    pass


def run_loopback_echo_selection():
    """Real loopback UDP test: two EchoServer POPs (us, eu) behind delay proxies, probed via nat.public_endpoint."""
    limits = master_limits.MasterLimits()
    us_echo = master_udp.EchoServer('127.0.0.1', 0, limits).start()
    eu_echo = master_udp.EchoServer('127.0.0.1', 0, limits).start()
    # From US player's vantage: US POP ~10 ms RTT, EU POP ~120 ms RTT
    us_to_us = LoopbackBackboneProxy(us_echo.port, one_way_ms=5.0)
    us_to_eu = LoopbackBackboneProxy(eu_echo.port, one_way_ms=60.0)
    # From EU player's vantage: EU POP ~10 ms RTT, US POP ~120 ms RTT
    eu_to_us = LoopbackBackboneProxy(us_echo.port, one_way_ms=60.0)
    eu_to_eu = LoopbackBackboneProxy(eu_echo.port, one_way_ms=5.0)
    proxies = [us_to_us, us_to_eu, eu_to_us, eu_to_eu]
    for proxy in proxies:
        proxy.start()
    try:
        us_pings = {
            'us': launcher_nat.public_endpoint('127.0.0.1', echo_port=us_to_us.port, timeout=2.0)[2],
            'eu': launcher_nat.public_endpoint('127.0.0.1', echo_port=us_to_eu.port, timeout=2.0)[2],
        }
        eu_pings = {
            'us': launcher_nat.public_endpoint('127.0.0.1', echo_port=eu_to_us.port, timeout=2.0)[2],
            'eu': launcher_nat.public_endpoint('127.0.0.1', echo_port=eu_to_eu.port, timeout=2.0)[2],
        }
        us_home = master_sites.choose(['us', 'eu'], [master_sites.parse_pings(us_pings)])
        eu_home = master_sites.choose(['us', 'eu'], [master_sites.parse_pings(eu_pings)])
        session_site = master_sites.choose(['us', 'eu'], [us_pings, eu_pings])
        return {
            'us_pings': {k: round(v, 1) for k, v in us_pings.items()},
            'eu_pings': {k: round(v, 1) for k, v in eu_pings.items()},
            'us_home': us_home,
            'eu_home': eu_home,
            'session_site': session_site,
            'echo_answered': {'us': us_echo.answered, 'eu': eu_echo.answered},
        }
    finally:
        for proxy in proxies:
            proxy.stop()
        us_echo.close()
        eu_echo.close()


def run_loopback_relay_p2p_failover(ticks=45, backbone_one_way_ms=35.0, p2p_pair_ms=10.0):
    """Real loopback UDP test: native_gate_relay.py (--adaptive --adaptive-forward --adaptive-p2p) +
    US <-> EU loopback backbone forwarder + live mid-session p2pcut -> relay fallback -> p2prestore recovery."""
    with tempfile.TemporaryDirectory() as folder:
        tmp = Path(folder)
        report_path = tmp / 'report.json'
        control_path = tmp / 'control.txt'
        control_path.write_text('', encoding='ascii')

        with socket.socket(socket.AF_INET, socket.SOCK_DGRAM) as res:
            res.bind(('127.0.0.1', 0))
            relay_port = res.getsockname()[1]

        proc = subprocess.Popen(
            [
                sys.executable, str(HERE / 'native_gate_relay.py'),
                '--port', str(relay_port), '--token', TOKEN, '--clients', '2',
                '--ticks', str(ticks), '--hold-tick', '9999', '--lookahead', '8', '--tick-hz', '30',
                '--adaptive', '--adaptive-samples', '3', '--adaptive-forward', '--adaptive-early',
                '--adaptive-delay', '--adaptive-p2p', '--p2p-pair-ms', f'1-2={p2p_pair_ms:g}',
                '--stall-drop-ms', '15000', '--control-file', str(control_path),
                '--report', str(report_path),
            ],
            stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True,
        )
        # US client routes through cross-region US->EU loopback backbone proxy; EU client connects to EU POP directly
        us_backbone = LoopbackBackboneProxy(relay_port, one_way_ms=backbone_one_way_ms, jitter_ms=4.0, seed=7)
        us_backbone.start()

        relay_lines = []
        reader_done = threading.Event()

        def read_stdout():
            for line in iter(proc.stdout.readline, ''):
                relay_lines.append(line.strip())
            reader_done.set()

        reader = threading.Thread(target=read_stdout, daemon=True)
        reader.start()

        report_socks = [socket.socket(socket.AF_INET, socket.SOCK_DGRAM) for _ in range(2)]
        p2p_socks = [socket.socket(socket.AF_INET, socket.SOCK_DGRAM) for _ in range(2)]
        for s in report_socks + p2p_socks:
            s.bind(('127.0.0.1', 0))
            s.setblocking(False)
        relay_dests = [('127.0.0.1', us_backbone.port), ('127.0.0.1', relay_port)]

        try:
            deadline = time.monotonic() + 10.0
            while time.monotonic() < deadline and not any(line == 'NATIVE_GATE RELAY READY' for line in relay_lines):
                time.sleep(0.02)
            assert any(line == 'NATIVE_GATE RELAY READY' for line in relay_lines), relay_lines

            peer_standin = {}      # slot -> stand-in addr of other peer from NGP2PADDR
            direct_pong = {1: 0, 2: 0}
            direct_copies = {1: 0, 2: 0}
            relay_copies = {1: 0, 2: 0}
            permits = {1: {}, 2: {}}
            completed = {1: 0, 2: 0}
            epoch_seen = {1: 0, 2: 0}
            p2p_nonce = {1: 0, 2: 0}
            p2p_probe_t = {1: 0.0, 2: 0.0}
            p2p_last_rtt = {1: 0, 2: 0}
            p2p_last_pong = {1: 0.0, 2: 0.0}
            sent_hello_at = 0.0
            sent_probe_at = 0.0
            sent_rtt_at = 0.0

            # Boot tick 0 (NGFWDON/NGEARLY/NGDELAY are also sent after first NGPING so jitter never drops them)
            hellos_acked = set()
            for idx, slot in enumerate((1, 2)):
                report_socks[idx].sendto(make_state_packet(slot, 0, clients=2, epoch=0), relay_dests[idx])

            phase = 'establish'    # establish -> cut -> restore -> finish
            cut_at = None
            restore_at = None
            failover_seen_at = None
            recovery_seen_at = None
            stop_deadline = time.monotonic() + 25.0

            while time.monotonic() < stop_deadline:
                now = time.monotonic()
                # Send NGP2PHELLO until both have candidates (once tick 0 is registered)
                if len(hellos_acked) == 2 and len(peer_standin) < 2 and now - sent_hello_at >= 0.2:
                    sent_hello_at = now
                    for idx, slot in enumerate((1, 2)):
                        port = p2p_socks[idx].getsockname()[1]
                        p2p_socks[idx].sendto(
                            f'NGP2PHELLO|5|{TOKEN}|{slot}|{p2p.ip_value("127.0.0.1")}|{port}'.encode('ascii'),
                            ('127.0.0.1', relay_port),
                        )
                # Send NGP2PPING periodically once candidates known
                if len(peer_standin) == 2 and now - sent_probe_at >= 0.15:
                    sent_probe_at = now
                    for idx, slot in enumerate((1, 2)):
                        other = 3 - slot
                        p2p_nonce[slot] += 1
                        p2p_probe_t[slot] = now
                        p2p_socks[idx].sendto(
                            f'NGP2PPING|5|{TOKEN}|{other}|{slot}|{p2p_nonce[slot]}'.encode('ascii'),
                            peer_standin[slot],
                        )
                # Send NGP2PRTT periodically
                if len(peer_standin) == 2 and now - sent_rtt_at >= 0.2:
                    sent_rtt_at = now
                    for idx, slot in enumerate((1, 2)):
                        other = 3 - slot
                        is_dir = 1 if (p2p_last_pong[slot] and now - p2p_last_pong[slot] <= 1.5) else 0
                        pkt = (
                            f'NGP2PRTT|5|{TOKEN}|{slot}|{direct_copies[slot]}|{relay_copies[slot]}|0|0|'
                            f'{direct_copies[3 - slot]}|1|{other},{p2p_last_rtt[slot]},0,{is_dir}'
                        ).encode('ascii')
                        p2p_last_rtt[slot] = 0
                        report_socks[idx].sendto(pkt, relay_dests[idx])

                # Drain sockets
                readable, _, _ = select.select(report_socks + p2p_socks, [], [], 0.02)
                now = time.monotonic()
                for sock in readable:
                    try:
                        data, src = sock.recvfrom(8192)
                    except OSError:
                        continue
                    f = data.decode('ascii', errors='replace').split('|')
                    if sock in report_socks:
                        idx = report_socks.index(sock)
                        slot = idx + 1
                        if f[0] == 'NGPING':
                            if slot not in hellos_acked:
                                hellos_acked.add(slot)
                                for kind in ('NGEARLY', 'NGDELAY', 'NGFWDON'):
                                    sock.sendto(f'{kind}|5|{TOKEN}|{slot}|1'.encode('ascii'), relay_dests[idx])
                                sock.sendto(f'NGFWDON|5|{TOKEN}|{slot}|16'.encode('ascii'), relay_dests[idx])
                            sock.sendto(f'NGPONG|5|{TOKEN}|{slot}|{f[4]}|0'.encode('ascii'), relay_dests[idx])
                        elif f[0] == 'NGP2PADDR' and int(f[4]) >= 1:
                            _, ip_v, port_v, _, _ = (int(v) for v in f[5].split(','))
                            peer_standin[slot] = (p2p.ip_text(ip_v), port_v)
                        elif f[0] == 'NGFWD':
                            relay_copies[slot] += 1
                        elif f[0] == 'NGGO':
                            t = int(f[4])
                            epoch_seen[slot] = max(epoch_seen[slot], int(f[6]))
                            permits[slot][t] = f
                    else:
                        idx = p2p_socks.index(sock)
                        slot = idx + 1
                        other = 3 - slot
                        if f[0] == 'NGP2PPING':
                            sock.sendto(f'NGP2PPONG|5|{TOKEN}|{other}|{slot}|{f[5]}|0'.encode('ascii'), src)
                        elif f[0] == 'NGP2PPONG':
                            direct_pong[slot] += 1
                            p2p_last_pong[slot] = now
                            p2p_last_rtt[slot] = max(1, round((now - p2p_probe_t[slot]) * 1e6))
                        elif f[0] == 'NGDIR':
                            direct_copies[slot] += 1

                # Advance ticks smoothly on permits while pacing across establish -> cut -> restore -> finish
                phase_cap = {'establish': 15, 'cut': 28, 'restore': 38, 'finish': ticks}[phase]
                for idx, slot in enumerate((1, 2)):
                    nxt = completed[slot] + 1
                    if nxt <= phase_cap and nxt in permits[slot]:
                        completed[slot] = nxt
                        blob = f'{slot:02x}{nxt:04x}'
                        report_socks[idx].sendto(
                            make_state_packet(slot, nxt, blob=blob, clients=2, epoch=epoch_seen[slot]),
                            relay_dests[idx],
                        )
                        if slot in peer_standin and p2p_last_pong[slot] and (now - p2p_last_pong[slot] <= 1.5):
                            p2p_socks[idx].sendto(
                                f'NGDIR|5|{TOKEN}|{3 - slot}|{slot}|{nxt}|{blob}'.encode('ascii'),
                                peer_standin[slot],
                            )

                # Phase transitions driven by real relay P2P status rows
                if phase == 'establish' and any('NATIVE_GATE P2P pairs=1/1' in line for line in relay_lines) and min(completed.values()) >= 10:
                    phase = 'cut'
                    cut_at = time.monotonic()
                    control_path.write_text('p2pcut\n', encoding='ascii')
                elif phase == 'cut' and cut_at is not None:
                    # Wait for relay to observe P2P fallback (pairs=0/1 after FRESH_S=3.0 s)
                    if any('CONTROL p2pcut' in line for line in relay_lines):
                        cut_idx = next(i for i, l in enumerate(relay_lines) if 'CONTROL p2pcut' in l)
                        if any('NATIVE_GATE P2P pairs=0/1' in l for l in relay_lines[cut_idx + 1:]):
                            failover_seen_at = time.monotonic()
                            phase = 'restore'
                            restore_at = time.monotonic()
                            control_path.write_text('p2pcut\np2prestore\n', encoding='ascii')
                elif phase == 'restore' and restore_at is not None:
                    if any('CONTROL p2prestore' in line for line in relay_lines):
                        rest_idx = next(i for i, l in enumerate(relay_lines) if 'CONTROL p2prestore' in l)
                        if any('NATIVE_GATE P2P pairs=1/1' in l for l in relay_lines[rest_idx + 1:]):
                            recovery_seen_at = time.monotonic()
                            phase = 'finish'

                if phase == 'finish' and any('done=True' in line for line in relay_lines):
                    break

            # Relay writes its final report upon done=True and stays up for late resends until terminated.
            if proc.poll() is None:
                proc.terminate()
            proc.wait(timeout=10)
            reader.join(timeout=2)
            saved = json.loads(report_path.read_text(encoding='utf-8'))
            return {
                'verdict': saved['verdict'],
                'protocol_version': saved['protocol_version'],
                'ticks_completed': min(completed.values()),
                'mismatches': len(saved.get('mismatches', [])),
                'dropped': saved['adaptive']['dropped'],
                'max_k': max(e['k'] for e in saved['adaptive']['schedule']),
                'kmax': saved['adaptive']['kmax'],
                'backbone_up': us_backbone.up_count,
                'backbone_down': us_backbone.down_count,
                'direct_pongs': sum(direct_pong.values()),
                'direct_copies': sum(direct_copies.values()),
                'relay_copies': sum(relay_copies.values()),
                'failover_latency_ms': round((failover_seen_at - cut_at) * 1000.0, 1) if failover_seen_at and cut_at else None,
                'recovery_latency_ms': round((recovery_seen_at - restore_at) * 1000.0, 1) if recovery_seen_at and restore_at else None,
                'phase_reached': phase,
                'relay_p2p_rows': [l for l in relay_lines if 'NATIVE_GATE P2P' in l or 'CONTROL p2p' in l],
            }
        finally:
            us_backbone.stop()
            for s in report_socks + p2p_socks:
                s.close()
            if proc.poll() is None:
                proc.terminate()
                try:
                    proc.wait(timeout=5)
                except subprocess.TimeoutExpired:
                    proc.kill()
                    proc.wait(timeout=5)
            for pipe in (proc.stdout, proc.stderr):
                if pipe is not None:
                    try:
                        pipe.close()
                    except OSError:
                        pass


# ---- Standard Issue #18 Soak Matrix & Report Formatter --------------------------------------------

def default_nat_matrix():
    """NAT topology matrix across US (192.0.2.x) <-> EU (203.0.113.x) with US/EU relay POPs (198.51.100.x)."""
    return [
        SoakConfig(
            name='nat_full_cone_x_full_cone',
            peers=(PeerSpec(1, 'us', 'full_cone', access_ms=10.0), PeerSpec(2, 'eu', 'full_cone', access_ms=12.0)),
            ticks=600, backbone_ms=55.0, direct_ms=45.0, expected_p2p=True,
        ),
        SoakConfig(
            name='nat_full_cone_x_port_restricted',
            peers=(PeerSpec(1, 'us', 'full_cone', access_ms=10.0), PeerSpec(2, 'eu', 'port_restricted', access_ms=12.0)),
            ticks=600, backbone_ms=55.0, direct_ms=45.0, expected_p2p=True,
        ),
        SoakConfig(
            name='nat_port_restricted_x_port_restricted',
            peers=(PeerSpec(1, 'us', 'port_restricted', access_ms=10.0), PeerSpec(2, 'eu', 'port_restricted', access_ms=12.0)),
            ticks=600, backbone_ms=55.0, direct_ms=45.0, expected_p2p=True,
        ),
        SoakConfig(
            name='nat_restricted_x_symmetric_p5_strict',
            peers=(PeerSpec(1, 'us', 'restricted', access_ms=10.0), PeerSpec(2, 'eu', 'symmetric', access_ms=12.0)),
            ticks=600, backbone_ms=55.0, direct_ms=45.0, peer_reflexive=False, expected_p2p=False,
        ),
        SoakConfig(
            name='nat_restricted_x_symmetric_peer_reflexive',
            peers=(PeerSpec(1, 'us', 'restricted', access_ms=10.0), PeerSpec(2, 'eu', 'symmetric', access_ms=12.0)),
            ticks=600, backbone_ms=55.0, direct_ms=45.0, peer_reflexive=True, expected_p2p=True,
        ),
        SoakConfig(
            name='nat_symmetric_cgnat_x_symmetric_cgnat',
            peers=(PeerSpec(1, 'us', 'cgnat', access_ms=12.0), PeerSpec(2, 'eu', 'cgnat', access_ms=14.0)),
            ticks=600, backbone_ms=60.0, direct_ms=45.0, expected_p2p=False,
        ),
        SoakConfig(
            name='nat_single_sided_firewall_block',
            peers=(PeerSpec(1, 'us', 'full_cone', access_ms=10.0), PeerSpec(2, 'eu', 'firewall_block', access_ms=12.0)),
            ticks=600, backbone_ms=55.0, direct_ms=45.0, expected_p2p=False,
        ),
    ]


def default_failover_matrix():
    """Multi-region US/EU relay mesh failover and direct P2P <-> relay recovery scenarios."""
    return [
        SoakConfig(
            name='mesh_p2p_failover_and_recovery_us_eu',
            peers=(PeerSpec(1, 'us', 'full_cone', access_ms=10.0), PeerSpec(2, 'eu', 'port_restricted', access_ms=12.0)),
            ticks=1800, backbone_ms=70.0, direct_ms=35.0,
            p2p_outages=((18.0, 34.0),), expected_p2p=True,
        ),
        SoakConfig(
            name='mesh_same_region_us_selects_us_pop',
            peers=(PeerSpec(1, 'us', 'cgnat', access_ms=10.0), PeerSpec(2, 'us', 'cgnat', access_ms=14.0)),
            ticks=450, backbone_ms=60.0, direct_ms=12.0, expected_p2p=False,
        ),
        SoakConfig(
            name='mesh_same_region_eu_selects_eu_pop',
            peers=(PeerSpec(1, 'eu', 'cgnat', access_ms=11.0), PeerSpec(2, 'eu', 'cgnat', access_ms=15.0)),
            ticks=450, backbone_ms=60.0, direct_ms=12.0, expected_p2p=False,
        ),
    ]


def default_impairment_matrix():
    """120-180 ms RTT, 1-3% packet loss, 20 ms jitter, and 1-2 s freeze spikes verifying k <= lookahead."""
    return [
        SoakConfig(
            name='impair_120ms_1pct_loss_20ms_jitter_1p2s_frame_freeze',
            peers=(PeerSpec(1, 'us', 'full_cone', access_ms=10.0), PeerSpec(2, 'eu', 'port_restricted', access_ms=10.0)),
            ticks=1200, backbone_ms=45.0, direct_ms=40.0, jitter_ms=20.0, loss=0.01, seed=11,
            frame_freezes={1: [(12.0, 1.2)], 2: [(25.0, 1.4)]},
        ),
        SoakConfig(
            name='impair_150ms_2pct_loss_20ms_jitter_1p5s_net_freeze_cgnat',
            peers=(PeerSpec(1, 'us', 'cgnat', access_ms=12.0), PeerSpec(2, 'eu', 'cgnat', access_ms=13.0)),
            ticks=1200, backbone_ms=55.0, direct_ms=45.0, jitter_ms=20.0, loss=0.02, seed=22,
            net_freezes=((1, 14.0, 15.5), (None, 28.0, 29.2)),
            expected_p2p=False,
        ),
        SoakConfig(
            name='impair_180ms_3pct_loss_20ms_jitter_2s_freeze_and_p2p_cut',
            peers=(PeerSpec(1, 'us', 'full_cone', access_ms=15.0), PeerSpec(2, 'eu', 'full_cone', access_ms=15.0)),
            ticks=1800, backbone_ms=65.0, direct_ms=45.0, jitter_ms=20.0, loss=0.03, seed=33,
            p2p_outages=((16.0, 32.0),),
            frame_freezes={2: [(10.0, 1.8)]},
            net_freezes=((1, 40.0, 42.0),),
            expected_p2p=True,
        ),
    ]


def run_soak_matrix(include_loopback=False):
    """Run all virtual-time matrices (and optionally the real loopback UDP harness)."""
    results = [
        RelayMeshSoak(cfg).run()
        for cfg in (default_nat_matrix() + default_failover_matrix() + default_impairment_matrix())
    ]
    loopback = None
    if include_loopback:
        loopback = {
            'echo_selection': run_loopback_echo_selection(),
            'relay_p2p_failover': run_loopback_relay_p2p_failover(),
        }
    return {
        'mode': 'offline_synthetic_and_loopback_udp' if include_loopback else 'offline_synthetic',
        'results': results,
        'loopback': loopback,
        'all_passed': all(r.passed for r in results) and (
            loopback is None or (
                loopback['echo_selection']['us_home'] == 'us'
                and loopback['echo_selection']['eu_home'] == 'eu'
                and loopback['relay_p2p_failover']['verdict'] == 'pass'
                and loopback['relay_p2p_failover']['mismatches'] == 0
                and not loopback['relay_p2p_failover']['dropped']
            )
        ),
    }


def format_report(summary):
    """Format a clear ASCII pass/fail soak report covering every NAT pair, failover latency, and drops."""
    lines = [
        'X4 Online Multi-Region US/EU Relay Mesh & CGNAT UDP Traversal Soak Report',
        f'Mode: {summary["mode"]} (no live X4 clients, no external network)',
        '',
        f'{"Scenario":<56} | {"NAT Pair":<36} | {"Home->Auth":<14} | {"Path":<14} | {"Fail/Rec ms":<13} | {"k/max":<5} | {"Drop":<4} | {"Sync":<4} | Status',
        '-' * 170,
    ]
    for r in summary['results']:
        homes = ','.join(f'{r.home_relays[s]}' for s in sorted(r.home_relays))
        route = f'{homes}->{r.authoritative_region}'
        fail_s = '-' if r.failover_latency_ms is None else f'{r.failover_latency_ms:.0f}'
        rec_s = '-' if r.recovery_latency_ms is None else f'{r.recovery_latency_ms:.0f}'
        fr = f'{fail_s}/{rec_s}'
        status = 'PASS' if r.passed else f'FAIL ({r.reason})'
        lines.append(
            f'{r.name:<56} | {r.nat_pair:<36} | {route:<14} | {r.p2p_mode:<14} | {fr:<13} | '
            f'{r.max_k}/{r.kmax:<3} | {len(r.dropped_slots):<4} | {r.desyncs:<4} | {status}'
        )
    if summary.get('loopback'):
        lb = summary['loopback']
        es = lb['echo_selection']
        rf = lb['relay_p2p_failover']
        lines += [
            '',
            'Real Loopback UDP Harness (127.0.0.1):',
            f'  Echo home selection : US->{es["us_home"]} {es["us_pings"]}, EU->{es["eu_home"]} {es["eu_pings"]}, session={es["session_site"]}',
            f'  Relay+P2P failover  : verdict={rf["verdict"]} ticks={rf["ticks_completed"]} k={rf["max_k"]}/{rf["kmax"]} '
            f'failover_ms={rf["failover_latency_ms"]} recovery_ms={rf["recovery_latency_ms"]} '
            f'backbone_pkts={rf["backbone_up"] + rf["backbone_down"]} dropped={len(rf["dropped"])} desyncs={rf["mismatches"]}',
        ]
    passed = sum(1 for r in summary['results'] if r.passed)
    total = len(summary['results'])
    lines += [
        '',
        f'Overall: {"PASS" if summary["all_passed"] else "FAIL"} ({passed}/{total} matrix scenarios passed, '
        f'0 dropped sessions={all(not r.dropped_slots for r in summary["results"])})',
    ]
    return '\n'.join(lines)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--loopback', action='store_true', help='also run the real 127.0.0.1 loopback UDP relay/echo tests')
    parser.add_argument('--json', type=Path, default=None, help='write structured JSON report to this path')
    args = parser.parse_args()
    summary = run_soak_matrix(include_loopback=args.loopback)
    print(format_report(summary))
    if args.json is not None:
        serializable = {
            **summary,
            'results': [r.__dict__ for r in summary['results']],
        }
        args.json.write_text(json.dumps(serializable, indent=2), encoding='utf-8')
    raise SystemExit(0 if summary['all_passed'] else 1)


if __name__ == '__main__':
    main()
