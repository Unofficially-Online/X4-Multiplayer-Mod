"""Loopback coordinator for opt-in native FrameTick gates; no engine memory access."""
import argparse
from collections import deque
import functools
import hmac
import importlib.util
import heapq
import json
import math
import os
from pathlib import Path
import random
import re
import secrets
import signal
import socket
import struct
import sys
import threading
import time
import traceback
import zlib

# Protocol 3 (docs/LOCKSTEP-NSLOT-WIRE.txt): N=2..8 clients, one opaque input
# blob of 0..480 lowercase hex characters (whole bytes) per client and tick.
CLIENTS_MAX = 8
BLOB_HEX_MAX = 480
STATE_MAX = {1: 512, 2: 512, 3: 1024}   # matches GATE_STATE_MAX in core/net/wire.h (protocol 4 as 3)
# Protocol 4 = the protocol 3 input wire with a permit window of k=1..8 ticks
# (--lookahead; GATE_LOOKAHEAD_MAX in core/net/wire.h). The permit for tick T
# needs every client's report of tick T-1-k (of tick 0 for T <= k+1) and
# carries the blobs sealed with tick T-1-k (empty for T <= k).
LOOKAHEAD_MAX = 8
# Opt-in 60 Hz / 120 Hz Cadence Modes (X4LS_RATE_60HZ=1 / X4MP_RATE_120HZ=1, protocol 5 --adaptive):
# scales kmax cleanly up to 12 when tick_hz > 40.
LOOKAHEAD_MAX_60HZ = 12
LOOKAHEAD_MAX_120HZ = 24
# Peer links, extension 1 over protocol 4 (--peer-window M; tools/dev/native_gate_peer.py,
# src/native/engine/core/net/peer.h): clients also send each sealed proposal straight to the
# other players and may run up to M ticks past the newest permit they hold on those copies.
# The relay then accepts reports up to M ticks past its newest permit and hands out the
# peer sockets' addresses once every client opted in (NGPHELLO). k + M <= LOOKAHEAD_MAX.
PEER_VERSION = 1
# native_gate_tick_hz (src/native/engine/core/tick.h).
TICK_RATES = tuple(range(20, 121))   # any whole rate 20..120 (core/tick.h)
TICK_RATES_120HZ = TICK_RATES        # compatibility alias (20..120)
# SETA (src/native/engine/session/seta.h, docs/SETA.md): a step advances the game time by dt * speed, speed 1 .. 6 (X4's
# own SETA factor); the real time always by dt. Every client's game time stays equal (the clock check below).
SETA_FACTOR_MAX = 6.0
# Opt-in M4 Zero-Pause Merkle Resync wire forwarder (X4LS_MERKLE_RESYNC=1, default OFF): routes binary `X4MR` frames
# (src/native/rust/perf_engine/src/merkle_resync/wire.rs) between host (host_slot) and clients (2..N) without pausing
# the lockstep barrier (host_pause_ticks == 0).
MERKLE_RESYNC_SWITCH = 'X4LS_MERKLE_RESYNC'
X4MR_MAGIC = b'X4MR'
X4MR_VERSION = 1
X4MR_HEADER = struct.Struct('<4sBBHI')
X4MR_HEADER_LEN = 12
X4MR_TRAILER_LEN = 4
X4MR_OVERHEAD = X4MR_HEADER_LEN + X4MR_TRAILER_LEN
X4MR_MAX_PAYLOAD = 2048
X4MR_TAG_ROOT_ANNOUNCE = 1
X4MR_TAG_SUBTREE_REQUEST = 2
X4MR_TAG_SECTOR_PATCH_CHUNK = 3
X4MR_TAG_WAKE_PATCH_BATCH = 4
X4MR_TAG_APPLY_BARRIER_ACK = 5
X4MR_TAG_NAMES = {
    X4MR_TAG_ROOT_ANNOUNCE: 'RootAnnounce',
    X4MR_TAG_SUBTREE_REQUEST: 'SubtreeRequest',
    X4MR_TAG_SECTOR_PATCH_CHUNK: 'SectorPatchChunk',
    X4MR_TAG_WAKE_PATCH_BATCH: 'WakePatchBatch',
    X4MR_TAG_APPLY_BARRIER_ACK: 'ApplyBarrierAck',
}


def merkle_resync_enabled(environ=None):
    """Whether opt-in X4LS_MERKLE_RESYNC is enabled (default OFF for zero impact on existing relay sessions)."""
    environ = os.environ if environ is None else environ
    return str(environ.get(MERKLE_RESYNC_SWITCH, '')).strip().lower() in ('1', 'true', 'yes', 'on')


def parse_x4mr_frame(data):
    """Validate one binary `X4MR` frame (magic, version, tag, exact payload size, IEEE CRC32).

    Returns `(tag, flags, payload_view)` on success, or `None` when malformed or corrupted.
    """
    if not isinstance(data, (bytes, bytearray, memoryview)) or len(data) < X4MR_OVERHEAD:
        return None
    magic, version, tag, flags, payload_len = X4MR_HEADER.unpack_from(data, 0)
    if magic != X4MR_MAGIC or version != X4MR_VERSION or tag not in X4MR_TAG_NAMES:
        return None
    if payload_len > X4MR_MAX_PAYLOAD or len(data) != X4MR_OVERHEAD + payload_len:
        return None
    payload_end = X4MR_HEADER_LEN + payload_len
    (expected_crc,) = struct.unpack_from('<I', data, payload_end)
    if (zlib.crc32(memoryview(data)[:payload_end]) & 0xFFFFFFFF) != expected_crc:
        return None
    if tag == X4MR_TAG_ROOT_ANNOUNCE and payload_len != 24:
        return None
    if tag == X4MR_TAG_SUBTREE_REQUEST and payload_len != 52:
        return None
    if tag == X4MR_TAG_SECTOR_PATCH_CHUNK:
        if payload_len < 24 or (payload_len - 24) % 60 != 0 or (payload_len - 24) // 60 > 16:
            return None
    if tag == X4MR_TAG_WAKE_PATCH_BATCH:
        if payload_len < 16 or (payload_len - 16) % 24 != 0 or (payload_len - 16) // 24 > 32:
            return None
    if tag == X4MR_TAG_APPLY_BARRIER_ACK and payload_len != 24:
        return None
    return tag, flags, memoryview(data)[X4MR_HEADER_LEN:payload_end]


class MerkleResyncForwarder:
    """Opt-in zero-pause `X4MR` binary frame router between host (`host_slot`) and active client slots.

    Never pauses or mutates the lockstep barrier (`host_pause_ticks == 0`); only forwards authenticated
    and CRC-verified `X4MR` datagrams among already-pinned session peers.
    """

    def __init__(self, barrier):
        self.barrier = barrier
        self.forwarded = 0
        self.by_tag = {name: 0 for name in X4MR_TAG_NAMES.values()}
        self.dropped_invalid = 0
        self.dropped_unauth = 0
        self.dropped_role = 0
        self.dropped_slot_mismatch = 0
        self.host_pause_ticks = 0
        self.acks = []

    def _active_peers(self):
        gone = getattr(self.barrier, 'dropped', {}) or {}
        left = getattr(self.barrier, 'left', {}) or {}
        return {s: addr for s, addr in self.barrier.peers.items() if s not in gone and s not in left}

    def _client_targets(self, active, host_slot, flags):
        target_slot = flags & 0xFF
        if 1 <= target_slot <= CLIENTS_MAX and target_slot != host_slot and target_slot in active:
            return [active[target_slot]]
        return [active[s] for s in sorted(active) if s != host_slot]

    def receive(self, data, address):
        if self.barrier.failed or self.barrier.done or (address[0] != '127.0.0.1' and not self.barrier.remote):
            return []
        parsed = parse_x4mr_frame(data)
        if parsed is None:
            self.dropped_invalid += 1
            return []
        tag, flags, payload = parsed
        active = self._active_peers()
        src_slot = next((s for s, addr in active.items() if addr == address), None)
        if src_slot is None:
            self.dropped_unauth += 1
            return []
        # Verify embedded sender/client slot when present so no peer can spoof another slot.
        if tag == X4MR_TAG_ROOT_ANNOUNCE:
            declared = payload[18]
            if declared and declared != src_slot:
                self.dropped_slot_mismatch += 1
                return []
        elif tag == X4MR_TAG_SUBTREE_REQUEST:
            declared = payload[48]
            if declared and declared != src_slot:
                self.dropped_slot_mismatch += 1
                return []
        elif tag == X4MR_TAG_APPLY_BARRIER_ACK:
            declared = payload[16]
            if declared and declared != src_slot:
                self.dropped_slot_mismatch += 1
                return []

        host_slot = getattr(self.barrier, 'host_slot', 1)
        is_host = src_slot == host_slot
        if tag in (X4MR_TAG_SECTOR_PATCH_CHUNK, X4MR_TAG_WAKE_PATCH_BATCH):
            if not is_host:
                self.dropped_role += 1
                return []
            targets = self._client_targets(active, host_slot, flags)
        elif tag in (X4MR_TAG_ROOT_ANNOUNCE, X4MR_TAG_SUBTREE_REQUEST, X4MR_TAG_APPLY_BARRIER_ACK):
            if is_host:
                targets = self._client_targets(active, host_slot, flags)
            else:
                host_addr = active.get(host_slot)
                targets = [host_addr] if host_addr is not None else []
        else:
            return []

        if tag == X4MR_TAG_APPLY_BARRIER_ACK and not is_host:
            apply_tick, post_root, client_slot, rnd, stage, status, applied_count = struct.unpack('<QQBBBBI', payload)
            self.acks.append({
                'apply_tick': apply_tick,
                'post_root': f'{post_root:016x}',
                'slot': client_slot or src_slot,
                'round': rnd,
                'stage': stage,
                'status': status,
                'applied_count': applied_count,
            })
            if stage in (1, 2):
                label = 'APPLIED_OK' if stage == 1 else 'ESCALATE'
                self.barrier.notices.append(
                    f'NATIVE_GATE MERKLE_RESYNC {label} slot={client_slot or src_slot} '
                    f'apply_tick={apply_tick} round={rnd} applied={applied_count} status={status}'
                )

        if not targets:
            return []
        raw = bytes(data)
        self.forwarded += len(targets)
        self.by_tag[X4MR_TAG_NAMES[tag]] += len(targets)
        return [(dest, raw) for dest in targets]

    def summary(self):
        return {
            'enabled': True,
            'forwarded': self.forwarded,
            'by_tag': dict(self.by_tag),
            'dropped_invalid': self.dropped_invalid,
            'dropped_unauth': self.dropped_unauth,
            'dropped_role': self.dropped_role,
            'dropped_slot_mismatch': self.dropped_slot_mismatch,
            'host_pause_ticks': self.host_pause_ticks,
        }


# Opt-in Split-Attention & Multi-Shard wire forwarder (X4LS_SPLIT_ATTENTION=1, default OFF): routes binary `X4SA`
# puppet deltas, `X4GT`/`X4GA` 2PC jump-gate shard handoffs, and `X4EC` economy digests between active slots with
# zero lockstep pause (`host_pause_ticks == 0`). Matches `perf_engine/src/split_attention/{puppet,sharding}.rs`.
SPLIT_ATTENTION_SWITCH = 'X4LS_SPLIT_ATTENTION'
CPU_WEIGHTS_SWITCH = 'X4LS_CPU_WEIGHTS'
X4SA_MAGIC = b'X4SA'
X4GT_MAGIC = b'X4GT'
X4GA_MAGIC = b'X4GA'
X4EC_MAGIC = b'X4EC'
X4OW_MAGIC = b'X4OW'
X4SA_MAGICS = (X4SA_MAGIC, X4GT_MAGIC, X4GA_MAGIC, X4EC_MAGIC, X4OW_MAGIC)
X4SA_VERSION = 1
X4SA_HEADER = struct.Struct('<4sBBHQBBH')
X4OW_BODY = struct.Struct('<4sBBBBQII')
X4OW_WIRE_LEN = 28
X4SA_HEADER_LEN = 20
X4SA_TRAILER_LEN = 4
X4SA_OVERHEAD = X4SA_HEADER_LEN + X4SA_TRAILER_LEN
X4SA_DELTA_BYTES = 44
X4SA_MAX_DELTAS = 24
X4GT_FIXED_LEN = 104
X4GT_CHILD_BYTES = 16
X4GT_MAX_CHILDREN = 8
X4GA_WIRE_LEN = 36
X4EC_HEADER_LEN = 20
X4EC_WARE_BYTES = 12
X4EC_MAX_WARES = 32
X4SA_MAX_SHARDS = 16


def split_attention_enabled(environ=None):
    """Whether the relay hands the split-attention frames on: only when asked (X4LS_SPLIT_ATTENTION=1 or X4MP_SPLIT_ATTENTION=2).

    Dynamic Sector Loading does not depend on it: the gate has it on by default and sends none of these frames then (only
    X4MP_BUBBLE_REMERGE=1, the comparing mode, does). Releases since 0.28.9 write such a frame into their world."""
    environ = os.environ if environ is None else environ
    raw = str(environ.get(SPLIT_ATTENTION_SWITCH, '')).strip().lower()
    if raw:
        return raw in ('1', 'true', 'yes', 'on')
    satt = str(environ.get('X4MP_SPLIT_ATTENTION', '')).strip()
    if satt:
        return satt == '2'
    return False


def parse_cpu_weights_env(text):
    """Parse deterministic per-slot CPU weights (`16,12`, `1:16,2:12`, `1:80D,2:10`) into `{slot: dict}`."""
    result = {}
    if not text:
        return result
    implicit_slot = 1
    for raw in str(text).replace(';', ',').split(','):
        token = raw.strip()
        if not token:
            continue
        if ':' in token:
            slot_str, weight_str = token.split(':', 1)
            slot_str = slot_str.strip()
            weight_str = weight_str.strip()
            if not slot_str.isdigit():
                continue
            slot = int(slot_str)
        else:
            slot = implicit_slot
            implicit_slot += 1
            weight_str = token
        if slot < 0 or slot > CLIENTS_MAX:
            continue
        dedicated = weight_str.endswith(('d', 'D'))
        digits = weight_str[:-1] if dedicated else weight_str
        if not digits.isdigit():
            continue
        weight = int(digits)
        result[slot] = {
            'weight': weight,
            'dedicated': dedicated,
            'opt_out': weight == 0,
        }
    return result


def parse_split_attention_frame(data):
    """Validate one binary `X4SA`, `X4GT`, `X4GA`, or `X4EC` frame (magic, version, exact length, IEEE CRC32).

    Returns `(kind, meta)` on success, or `None` when malformed or corrupted.
    """
    if not isinstance(data, (bytes, bytearray, memoryview)) or len(data) < X4SA_OVERHEAD:
        return None
    magic = bytes(data[:4])
    if magic not in X4SA_MAGICS:
        return None
    if data[4] != X4SA_VERSION:
        return None

    if magic == X4SA_MAGIC:
        _, _, frame_flags, entry_count, tick, authority_slot, bubble_id, reserved = X4SA_HEADER.unpack_from(data, 0)
        if entry_count > X4SA_MAX_DELTAS or len(data) != X4SA_OVERHEAD + entry_count * X4SA_DELTA_BYTES:
            return None
        meta = {
            'tick': tick,
            'frame_flags': frame_flags,
            'entry_count': entry_count,
            'authority_slot': authority_slot,
            'bubble_id': bubble_id,
            'target_slot': reserved & 0xFF,
        }
    elif magic == X4GT_MAGIC:
        if len(data) < X4GT_FIXED_LEN + X4SA_TRAILER_LEN:
            return None
        child_count, src_shard, dst_shard = data[5], data[6], data[7]
        if (child_count > X4GT_MAX_CHILDREN or src_shard >= X4SA_MAX_SHARDS or dst_shard >= X4SA_MAX_SHARDS
                or src_shard == dst_shard):
            return None
        if len(data) != X4GT_FIXED_LEN + child_count * X4GT_CHILD_BYTES + X4SA_TRAILER_LEN:
            return None
        handoff_id, tick = struct.unpack_from('<QQ', data, 8)
        meta = {
            'handoff_id': handoff_id,
            'tick': tick,
            'src_shard': src_shard,
            'dst_shard': dst_shard,
            'child_count': child_count,
        }
    elif magic == X4GA_MAGIC:
        if len(data) != X4GA_WIRE_LEN:
            return None
        src_shard, dst_shard, bits = data[5], data[6], data[7]
        if src_shard >= X4SA_MAX_SHARDS or dst_shard >= X4SA_MAX_SHARDS or src_shard == dst_shard:
            return None
        handoff_id, entity_rid, commit_tick = struct.unpack_from('<QQQ', data, 8)
        meta = {
            'handoff_id': handoff_id,
            'entity_rid': entity_rid,
            'commit_tick': commit_tick,
            'src_shard': src_shard,
            'dst_shard': dst_shard,
            'accepted': bool(bits & 1),
            'already_committed': bool(bits & 2),
        }
    elif magic == X4OW_MAGIC:
        if len(data) != X4OW_WIRE_LEN:
            return None
        _, _, flags, slot_id, core_count, tick, explicit_weight, busy_us = X4OW_BODY.unpack_from(data, 0)
        if slot_id > CLIENTS_MAX:
            return None
        meta = {
            'tick': tick,
            'slot_id': slot_id,
            'core_count': core_count,
            'explicit_weight': explicit_weight,
            'busy_us': busy_us,
            'dedicated': bool(flags & 1),
            'opt_out': bool(flags & 2) or explicit_weight == 0,
        }
    else:  # X4EC_MAGIC
        shard_id, ware_count = data[5], data[6]
        if shard_id >= X4SA_MAX_SHARDS or ware_count > X4EC_MAX_WARES:
            return None
        if len(data) != X4EC_HEADER_LEN + ware_count * X4EC_WARE_BYTES + X4SA_TRAILER_LEN:
            return None
        (tick,) = struct.unpack_from('<Q', data, 8)
        meta = {
            'tick': tick,
            'shard_id': shard_id,
            'ware_count': ware_count,
        }

    payload_end = len(data) - X4SA_TRAILER_LEN
    (expected_crc,) = struct.unpack_from('<I', data, payload_end)
    if (zlib.crc32(memoryview(data)[:payload_end]) & 0xFFFFFFFF) != expected_crc:
        return None
    return magic.decode('ascii'), meta


class SplitAttentionForwarder:
    """Opt-in zero-pause router for `X4SA`, `X4GT`, `X4GA`, and `X4EC` binary frames among session peers.

    Never pauses or mutates the lockstep barrier (`host_pause_ticks == 0`); only forwards authenticated,
    CRC-verified datagrams between pinned active session slots.
    """

    def __init__(self, barrier, environ=None):
        self.barrier = barrier
        self.forwarded = 0
        self.by_kind = {'X4SA': 0, 'X4GT': 0, 'X4GA': 0, 'X4EC': 0, 'X4OW': 0}
        self.dropped_invalid = 0
        self.dropped_unauth = 0
        self.dropped_role = 0
        self.dropped_slot_mismatch = 0
        self.host_pause_ticks = 0
        self.handoff_acks = []
        env = os.environ if environ is None else environ
        self.cpu_weights = parse_cpu_weights_env(env.get(CPU_WEIGHTS_SWITCH, ''))

    def _active_peers(self):
        gone = getattr(self.barrier, 'dropped', {}) or {}
        left = getattr(self.barrier, 'left', {}) or {}
        return {s: addr for s, addr in self.barrier.peers.items() if s not in gone and s not in left}

    def _other_peers(self, active, src_slot):
        return [active[s] for s in sorted(active) if s != src_slot]

    def _shard_targets(self, active, src_slot, sender_shard, target_shard):
        # Support both 0-based shards (slot = shard + 1, matching sharding.rs) and 1-based shards, else fan out.
        if sender_shard + 1 == src_slot:
            dst_slot = target_shard + 1
            if dst_slot != src_slot and dst_slot in active:
                return [active[dst_slot]]
        if sender_shard == src_slot:
            dst_slot = target_shard
            if dst_slot != src_slot and dst_slot in active:
                return [active[dst_slot]]
        return self._other_peers(active, src_slot)

    def receive(self, data, address):
        if self.barrier.failed or self.barrier.done or (address[0] != '127.0.0.1' and not self.barrier.remote):
            return []
        parsed = parse_split_attention_frame(data)
        if parsed is None:
            self.dropped_invalid += 1
            return []
        kind, meta = parsed
        active = self._active_peers()
        src_slot = next((s for s, addr in active.items() if addr == address), None)
        if src_slot is None:
            self.dropped_unauth += 1
            return []

        host_slot = getattr(self.barrier, 'host_slot', 1)
        if kind == 'X4SA':
            authority_slot = meta['authority_slot']
            if authority_slot == 0:
                if src_slot != host_slot:
                    self.dropped_role += 1
                    return []
            elif authority_slot != src_slot:
                self.dropped_slot_mismatch += 1
                return []
            target_slot = meta['target_slot']
            if 1 <= target_slot <= CLIENTS_MAX and target_slot != src_slot and target_slot in active:
                targets = [active[target_slot]]
            else:
                targets = self._other_peers(active, src_slot)
        elif kind == 'X4GT':
            targets = self._shard_targets(active, src_slot, meta['src_shard'], meta['dst_shard'])
        elif kind == 'X4GA':
            targets = self._shard_targets(active, src_slot, meta['dst_shard'], meta['src_shard'])
            self.handoff_acks.append({
                'handoff_id': meta['handoff_id'],
                'entity_rid': meta['entity_rid'],
                'commit_tick': meta['commit_tick'],
                'src_shard': meta['src_shard'],
                'dst_shard': meta['dst_shard'],
                'accepted': meta['accepted'],
                'already_committed': meta['already_committed'],
                'from_slot': src_slot,
            })
        elif kind == 'X4OW':
            slot_id = meta['slot_id']
            if slot_id == 0:
                if src_slot != host_slot:
                    self.dropped_role += 1
                    return []
            elif slot_id != src_slot:
                self.dropped_slot_mismatch += 1
                return []
            self.cpu_weights[slot_id] = {
                'weight': meta['explicit_weight'],
                'core_count': meta['core_count'],
                'busy_us': meta['busy_us'],
                'dedicated': meta['dedicated'],
                'opt_out': meta['opt_out'],
                'tick': meta['tick'],
            }
            targets = self._other_peers(active, src_slot)
        else:  # X4EC
            targets = self._other_peers(active, src_slot)

        if not targets:
            return []
        raw = bytes(data)
        self.forwarded += len(targets)
        self.by_kind[kind] += len(targets)
        return [(dest, raw) for dest in targets]

    def summary(self):
        return {
            'enabled': True,
            'forwarded': self.forwarded,
            'by_kind': dict(self.by_kind),
            'dropped_invalid': self.dropped_invalid,
            'dropped_unauth': self.dropped_unauth,
            'dropped_role': self.dropped_role,
            'dropped_slot_mismatch': self.dropped_slot_mismatch,
            'host_pause_ticks': self.host_pause_ticks,
            'cpu_weights': {str(k): dict(v) for k, v in sorted(self.cpu_weights.items())},
        }


@functools.cache
def _tick_rate():
    """tools/dev/native_gate_tick_rate.py (the dynamic step rate), imported when a relay or a test asks for it. Kept from
    then on: the relay's loop asks many times a step, and looking up this file's path is a question to the disk each time.
    The module reads its switches whenever it is asked, so a setting changed later still counts."""
    here = str(Path(__file__).resolve().parent)
    if here not in sys.path:
        sys.path.insert(0, here)
    import native_gate_tick_rate
    return native_gate_tick_rate


def step_mismatch(row, before, tick_hz, real=True):
    """A slot's step from row `before` (tick-1) to `row` against the session's rate: the game step between 1/hz and
    SETA_FACTOR_MAX/hz, and (real=True: the absolute real clock) the real step exactly 1/hz, so a client at another tick
    rate parts there whatever its speed. --relative-real (every session) checks each slot's elapsed real time against
    tick/hz instead (the clock check), which catches the same; a stand-in row (a dropped or joining slot: the relay
    carries another slot's clock) has no real step of its own."""
    dt = 1/tick_hz
    if not dt-1e-8 <= row['game']-before['game'] <= SETA_FACTOR_MAX*dt+1e-8:
        return True
    return real and not (row.get('standin') or before.get('standin')) and abs(row['real']-before['real']-dt) > 1e-8


def elapsed_real_equal(now, start, tick, tick_hz, expected=None):
    """--relative-real: every slot's real clock ran tick steps of 1/hz from its admission (now, start: the slots' clocks
    at `tick` and at tick 0, in one order); expected: their time instead of tick/hz (the dynamic step rate). X4 adds 1/hz to the clock each step, and each addition rounds by up to half
    the clock's last place, mostly the same way: from 1e-8 s at the start the room grows by one last place a step (two
    clocks' roundings), 8e-8 s after 85 minutes at 30 Hz. With 1e-8 alone an honest clock was out at tick 152,875 there
    (4 Dec: an adaptive game ended so). A client at another rate is out by a whole step's difference at once."""
    room = 1e-8 + tick*math.ulp(max(max(map(abs, now)), max(map(abs, start))))
    elapsed = [a-b for a, b in zip(now, start)]
    expected = tick/tick_hz if expected is None else expected
    return all(abs(elapsed[0]-t) <= room and abs(t-expected) <= room for t in elapsed)


HEX = frozenset('0123456789abcdef')
# Observe mode: while digests keep differing, repeat the DESYNC notice at most
# once per this many ticks (a real desync usually differs on every later tick).
DESYNC_REPEAT = 600


# --sync-status (docs/NETPLAY.md "Sync view"): once a second every client gets the relay's verdict, presentation only
# (the gate keeps it for the in-session page and the overlay; nothing of the simulation reads it):
#   NGSYNC|1|<token>|<slot>|<compared>|<mismatches>|<first>|<diverged>|<digests>|<rtt>|<k>|<pilot>|<held>|<rate>|<split>|<net>|<step>[|<busy>]
# compared: the last tick whose reports the relay compared ('-' none yet); first: the first differing tick ('-');
# diverged: 1 while the digests differ now; digests: 'slot:first 8 hex' of every compared client at that tick; rtt:
# 'slot:ms' (protocol 5's round trips, '' otherwise); k, pilot: protocol 5's window and pilot delay ('-' otherwise);
# held (6 Dec): 'slot:permille', how much of the last seconds the game waited for that slot (PaceWatch.shares).
# SYNC_SPLIT_PLAYERS (11 Dec, the owner: a one-step mismatch that matched again at the next step was told as a game out of
# sync for good; a slow PC's 'ping' held its own step time): after held and the rate (both '' when unknown) three more
# fields: |<split>|<net>|<step>: split '<first step>:<last differing step>' of the newest split ('-' none), net 'slot:ms'
# the network round trip alone (the pong's wait for the client's frame taken out), step 'slot:ms' each PC's own work per
# step (its NGLOAD). Left out while the restart's word rides along. Old pages ignore fields they do not read.
# The port can append a busy field (slot:seconds) after the step times. With a restart it follows the rate.
# Old gates ignore a datagram they do not know (protocols 4 and 5), and the relay sends it only with --sync-status.
SYNC_VERSION = 1
# The host removed this player (kick, --control-file): a last field of the NGSYNC the removed client hears with its NGDROP,
# in the characters the gate's sync view takes (core/net/sync_view.h); its page reads it (native_gate_probe.lua).
SYNC_KICKED = b'|ee:dead'
# The game restarts after a desync (--control-file 'resync W', docs/NETPLAY.md "Restart after a desync"): every NGSYNC
# ends in SYNC_RESYNC and the host's word W: '1' the host's launcher saves the game to restart it, '2:<where>' it is saved
# and the session ends now (<where>: the continued game's join code in hex, the host's lobby port in hex and its IPv4
# addresses in hex, ':'-separated; '-' for none). '0' (the host cancelled, or the save failed) takes the field away.
SYNC_RESYNC = b'|ee:5e5c'
RESYNC_WORD = re.compile(r'(0|1|2(?::[0-9a-f,-]{0,110}){0,3})')
RESYNC_END_S = 30.0   # after '2': every client still there is stopped this long after the word (most leave at once)
SYNC_EVERY_S = 1.0
RESYNC_SYNC_EVERY_S = 0.2   # while ending for a resync: resend '2:...' every 200 ms to slots that have not left yet
CONTROL_POLL_S = 0.1        # --control-file mtime check interval (cheap stat(); fast kick/resync reaction)
# A client inside a long step (NGBUSY, diagnostics/watches/step_watch.h; 8 Dec: one client's X4 held a step 55 s while its gate's
# synchronous loads waited on X4's asset loader, and the relay dropped it after the 15 s stall bound, which ended the
# session because it was the host). Its gate's watch thread says so once a second from BUSY_AFTER_S into the step:
#   NGBUSY|1|<token>|<slot>|<tick>|<ms>      tick: the step it is in, ms: how long it has been in it
# While those keep coming (the last one less than BUSY_FRESH_S old, for the tick the others wait for, one either side)
# the relay holds that slot past the stall drop, up to BUSY_HOLD_S of waiting, then drops it as before. BUSY and HOLD
# notices name it; the others' sync view carries 'slot:seconds' of every slot held so (a field after held and rate).
# Never answered. A relay of an earlier release ignores the datagram and a gate of an earlier release never sends one:
# the 15 s drop as before. Plain UDP with the token, as NGLEAVE: a sealed wire (protocols 3 and 4 with wire crypto)
# never carries it.
BUSY_FRESH_S = 5.0
BUSY_HOLD_S = 120.0
# The report while a journaled game runs (--input-journal): a light checkpoint every REPORT_LIGHT_S, its states those of
# the ticks within CHECKPOINT_STATES of the first desync and the last ones (Barrier.light_summary); the full report at
# the end, indented while it holds at most REPORT_INDENT_TICKS ticks (the C encoder only writes unindented JSON: about
# 4x faster on the 15 MB report of 3 Dec).
CHECKPOINT_STATES = 3
# A journaled play session (--keep-going) keeps the rows of its last HISTORY_TICKS ticks in memory (Barrier.prune): the 40
# minutes at 30 Hz a whole game had before, so a game of many hours takes no more memory, and its last report no longer.
HISTORY_TICKS = 72000
CHECKPOINT_MISMATCHES = 1000     # a split game's mismatch ticks (one per tick once split): the first ones and a count
SETTLED_MARGIN = 256             # ticks this far below the released one no longer change (counted once, settled_count)


def settled_count(owner, key, mapping, keep, released, margin=SETTLED_MARGIN):
    """How many values of `mapping` (keyed by tick) `keep` holds for, without walking the whole game at each light
    checkpoint: the ticks more than `margin` below `released` are counted once and cached on `owner` under `key`."""
    upto, count = getattr(owner, key, (-1, 0))
    settled = released - margin
    for tick in range(upto+1, settled+1):
        value = mapping.get(tick)
        if value is not None and keep(value):
            count += 1
    if settled > upto:
        setattr(owner, key, (settled, count))
        upto = settled
    for tick in range(upto+1, released+margin+1):
        value = mapping.get(tick)
        if value is not None and keep(value):
            count += 1
    return count
REPORT_LIGHT_S = 10
# The most room the input journal of a play session (--keep-going) takes on the disk, in megabytes (--journal-mb): its start
# gets nearly all of it, so about 27 hours of two players at 30 Hz can be replayed from the game's start.
JOURNAL_MB = 2048
JOURNAL_LATE_MB = 128            # a later part, at most


class InputJournal:
    """--input-journal FILE: one line a released tick. room 0: one file, however long (tests, census runs). Else a game of
    many hours takes at most `room` bytes on the disk, in up to four files (three late ones of an eighth of the room or
    JOURNAL_LATE_MB, the start the rest):
      FILE            the game's start (what journal_replay.py needs, and the whole of a short game, as ever),
      FILE-late1, -2  the ticks since: the newest whole part or more, written in turn (NAME-late1.jsonl),
      FILE-desync     the late part with the first desync, kept once when its turn to be overwritten comes.
    Its ticks before the late parts are nowhere any more; the first desync of a game, its start and its end always are.
    A write that fails then (a full disk) ends the journal, not the game."""

    def __init__(self, path, room=0):
        self.path, self.room = Path(path), room
        self.late_bytes = min(room//8, JOURNAL_LATE_MB << 20)
        self.start_bytes = room-3*self.late_bytes
        for old in (self.late(1), self.late(2), self.desync()):
            old.unlink(missing_ok=True)
        self.file, self.size, self.turn, self.parts, self.failed = self.path.open('w', encoding='ascii', newline='\n'), 0, 0, {}, None
        self.notices = []

    def late(self, turn):
        return self.path.with_name(f'{self.path.stem}-late{turn}{self.path.suffix}')

    def desync(self):
        return self.path.with_name(f'{self.path.stem}-desync{self.path.suffix}')

    def write(self, tick, line, first_mismatch=None):
        if self.failed:
            return
        try:
            if self.room and self.size and self.size+len(line) > (self.late_bytes if self.turn else self.start_bytes):
                self.rotate(tick, first_mismatch)
            self.file.write(line)
            self.size += len(line)
            if self.turn:
                self.parts[self.turn][1] = tick
        except (OSError, ValueError) as error:
            self.fail(error)

    def rotate(self, tick, first_mismatch):
        self.file.close()
        turn = 2 if self.turn == 1 else 1
        held = self.parts.get(turn)
        if held and first_mismatch is not None and held[0] <= first_mismatch <= held[1] and not self.desync().exists():
            self.late(turn).replace(self.desync())
        self.file = self.late(turn).open('w', encoding='ascii', newline='\n')
        self.turn, self.size, self.parts[turn] = turn, 0, [tick, tick]
        self.notices.append(f'NATIVE_GATE RELAY JOURNAL part=late{turn} from={tick}')

    def flush(self):
        if not self.failed:
            try: self.file.flush()
            except (OSError, ValueError) as error: self.fail(error)

    def fail(self, error):
        if not self.room:
            raise error   # a test's whole record: without it the run proves nothing
        self.failed = error
        self.notices.append(f'NATIVE_GATE RELAY JOURNAL stopped: {error}')
        self.close()

    def close(self):
        try: self.file.close()
        except OSError: pass


def journal_files(path):
    """The files of an input journal that exist, oldest ticks first (InputJournal): the start, then the later parts."""
    path = Path(path)
    found = []
    for part in (path, *(path.with_name(f'{path.stem}-{name}{path.suffix}') for name in ('desync', 'late1', 'late2'))):
        if part.is_file():
            with part.open(encoding='ascii') as lines:
                first = re.match(r'\{"tick":(\d+),', lines.readline())
            if first or part == path:
                found.append((int(first[1]) if first else -1, part))
    return [part for _, part in sorted(found)]
REPORT_INDENT_TICKS = 20000


def blob_valid(value):
    return len(value) <= BLOB_HEX_MAX and len(value) % 2 == 0 and all(c in HEX for c in value)


def canonical(value):
    return value.isdecimal() and value.isascii() and str(int(value)) == value


def relay_cut_parse(text, clients):
    """--p2p-relay-cut 'SLOT@S' (test only): (slot, seconds after the start), or None when malformed."""
    slot, at, seconds = text.partition('@')
    try:
        slot, seconds = int(slot), float(seconds)
    except ValueError:
        return None
    return (slot, seconds) if at and 1 <= slot <= clients and 0 < seconds < 86400 else None


def wall_text(seconds):
    """UTC wall-clock seconds as 2026-12-04T11:32:05.123Z: the at= of the relay's STALL and DROP notices (the gate's
    STEP_HANG lines in a client's crash note and log use the same form, diagnostics/watches/step_watch.h)."""
    whole, ms = divmod(int(seconds*1000), 1000)
    return time.strftime('%Y-%m-%dT%H:%M:%S', time.gmtime(whole))+f'.{ms:03d}Z'


def permit_carries_inputs(packet):
    """A protocol 4 or 5 permit with any non-empty blob (NGGO|4|token|slot|T|k|blobs..., NGGO|5|token|slot|T|source|
    epoch|entry|mask|blobs...)."""
    if packet.startswith(b'NGGO|5|'):
        return any(packet.split(b'|')[9:])
    return packet.startswith(b'NGGO|4|') and any(packet.split(b'|')[6:])


class LiveInputs:
    """Opt-in loopback command inboxes; only each game proposes its inputs."""
    def __init__(self, token, clients=2):
        self.token = token
        self.rows = {slot: {} for slot in range(1, clients+1)}
        self.captured = {slot: 0 for slot in range(1, clients+1)}
        self.peers = {}

    def receive(self, data, address):
        if address[0] != '127.0.0.1' or len(data) > 256:
            return []
        try:
            f = data.decode('ascii').split('|')
            if len(f) != 6 or f[0] not in ('NGCMD', 'NGPOLL') or f[1] != '1' or not hmac.compare_digest(f[2], self.token):
                return []
            if any(not value.isdecimal() or str(int(value)) != value for value in f[3:5]):
                return []
            slot, sequence = map(int, f[3:5])
            if slot not in self.rows or not 0 <= sequence <= 4096:
                return []
            rows = self.rows[slot]
            if f[0] == 'NGCMD':
                command = f[5]
                if not sequence or command == '00000000' or len(command) != 8 or any(c not in '0123456789abcdef' for c in command):
                    return []
                if sequence in rows:
                    if rows[sequence]['command'] != command:
                        return []  # Never replace a previously queued command.
                elif sequence == len(rows)+1 and len(rows)-self.captured[slot] < 64:
                    rows[sequence] = {'command': command}
                else:
                    return []
                row = rows[sequence]
                reply = (f'NGCAPTURED|1|{self.token}|{slot}|{sequence}|{row["tick"]}'
                         if 'tick' in row else f'NGQUEUED|1|{self.token}|{slot}|{sequence}')
                return [(address, reply.encode())]
            if slot in self.peers and self.peers[slot] != address:
                return []
            if not f[5].isdecimal() or str(int(f[5])) != f[5]:
                return []
            tick = int(f[5])
            if not 0 <= tick <= 18000 or (sequence == 0) != (tick == 0):
                return []
            if sequence > self.captured[slot]+1 or (sequence and sequence not in rows):
                return []
            if sequence:
                row = rows[sequence]
                if 'tick' in row and row['tick'] != tick:
                    return []
                if sequence == self.captured[slot]+1:
                    if sequence > 1 and tick <= rows[sequence-1]['tick']:
                        return []
                    row['tick'] = tick
                    self.captured[slot] = sequence
            self.peers[slot] = address
            following = self.captured[slot]+1
            if following not in rows:
                return []
            reply = f'NGNEXT|1|{self.token}|{slot}|{following}|{rows[following]["command"]}'
            return [(address, reply.encode())]
        except (ValueError, UnicodeError):
            return []


def compare_slot_extensions(slot_exts, host_slot=1):
    """Compare per-slot loaded extensions ({slot: ['ws_123:100', 'ego_dlc_boron:900', ...]}).
    Returns None when all reported slots agree, else {'kind', 'ref_slot', 'slots', 'reason'}."""
    if not isinstance(slot_exts, dict) or len(slot_exts) < 2:
        return None
    own = frozenset(('x4_lan_lab', 'x4online_menu'))
    parsed = {}
    for slot, items in slot_exts.items():
        table = {}
        for raw in items or ():
            key, _, ver = str(raw).partition(':')
            key, ver = key.strip(), ver.strip()
            if not key or key.lower() in own:
                continue
            table[key.lower()] = (key, ver)
        parsed[int(slot)] = table
    slots = sorted(parsed)
    ref_slot = int(host_slot) if int(host_slot) in parsed else slots[0]
    ref = parsed[ref_slot]
    differing = []
    parts = []
    has_ws = has_mod = has_dlc = False

    def fmt_list(names, limit=3):
        if len(names) <= limit:
            return ', '.join(names)
        return ', '.join(names[:limit]) + f', +{len(names) - limit} more'

    for slot in slots:
        if slot == ref_slot:
            continue
        cur = parsed[slot]
        extra = [cur[k][0] for k in sorted(cur) if k not in ref]
        missing = [ref[k][0] for k in sorted(ref) if k not in cur]
        vdiffs = []
        for k in sorted(set(ref) & set(cur)):
            rk, rv = ref[k]
            _, cv = cur[k]
            if rv and cv and rv != cv:
                vdiffs.append((rk, rv, cv))
        if not (extra or missing or vdiffs):
            continue
        differing.append(slot)
        for name in extra + missing + [v[0] for v in vdiffs]:
            low = name.lower()
            if low.startswith('ws_'):
                has_ws = True
            elif low.startswith('ego_dlc_'):
                has_dlc = True
            else:
                has_mod = True
        if extra:
            ws = [n for n in extra if n.lower().startswith('ws_')]
            target = ws or extra
            noun = 'Workshop mod' if ws else ('DLC' if all(n.lower().startswith('ego_dlc_') for n in target) else 'mod')
            parts.append(f'Player {slot} has {len(target)} extra {noun}{"s" if len(target) != 1 else ""} '
                         f'({fmt_list(target)}) that Player {ref_slot} does not have')
        if missing:
            ws = [n for n in missing if n.lower().startswith('ws_')]
            target = ws or missing
            noun = 'Workshop mod' if ws else ('DLC' if all(n.lower().startswith('ego_dlc_') for n in target) else 'mod')
            parts.append(f'Player {slot} is missing {len(target)} {noun}{"s" if len(target) != 1 else ""} '
                         f'({fmt_list(target)}) that Player {ref_slot} has')
        if vdiffs:
            name, rv, cv = vdiffs[0]
            low = name.lower()
            noun = 'Workshop mod' if low.startswith('ws_') else ('DLC' if low.startswith('ego_dlc_') else 'mod')
            more = f' (+{len(vdiffs) - 1} more)' if len(vdiffs) > 1 else ''
            parts.append(f'{noun} {name} version differs (Player {ref_slot}: {rv}, Player {slot}: {cv}){more}')
    if not differing:
        return None
    kind = 'workshop_mod_mismatch' if has_ws else ('mod_mismatch' if has_mod else 'dlc_mismatch')
    title = {'workshop_mod_mismatch': 'Workshop mod mismatch',
             'mod_mismatch': 'Mod mismatch',
             'dlc_mismatch': 'DLC mismatch'}[kind]
    return {'kind': kind, 'ref_slot': ref_slot, 'slots': differing, 'reason': f'{title}: {"; ".join(parts)}'}


class Barrier:
    # The wall clock of the STALL and DROP notices (at=, UTC): the relay's own times are perf_counter seconds, which no
    # client log can be matched against (3 Dec: a friend's drop at tick 8161 could be placed in his log by its tick only).
    # Tests set it on the instance.
    wall = staticmethod(time.time)

    def wall_at(self):
        return wall_text(self.wall())

    def __init__(self, token, ticks=120, hold_tick=10, hold_seconds=3, compare=True, relative_real=False, live_inputs=False,
                 observe=False, clients=2, remote=False, lookahead=0, tick_hz=60, peer_window=None,
                 lookahead_max=LOOKAHEAD_MAX, merkle_resync=None, split_attention=None, rate_120hz=None):
        # remote: the caller already restricts sources (--allow-from); state reports may then
        # come from non-loopback addresses. Peers are still pinned per slot and authenticated.
        self.remote = remote
        valid_rates = TICK_RATES
        if len(token) != 32 or any(c not in '0123456789abcdef' for c in token):
            raise ValueError('invalid token')
        if type(clients) is not int or not 2 <= clients <= CLIENTS_MAX:
            raise ValueError('clients must be 2..8')
        if type(lookahead) is not int or not 0 <= lookahead <= lookahead_max:
            raise ValueError(f'lookahead must be 0..{lookahead_max}')
        if lookahead and live_inputs:
            raise ValueError('live inputs carry protocol 2 commands; lookahead needs protocol 4')
        if tick_hz not in valid_rates:
            raise ValueError(f'tick rate must be a whole number from 20 to {valid_rates[-1]}')
        self.rate_120hz = (_tick_rate().rate_120hz_enabled() or tick_hz > 60) if rate_120hz is None else bool(rate_120hz)
        if peer_window is not None and (type(peer_window) is not int or not lookahead or not 0 <= peer_window <= LOOKAHEAD_MAX-lookahead):
            raise ValueError('peer window needs lookahead k >= 1 and 0 <= window <= 8-k')
        # native_gate_tick_hz of every client: each tick advances game and real time by 1/hz.
        self.tick_hz = tick_hz
        # 0: protocols 1-3, unchanged. k>0: only protocol 4 with the same k; any
        # other authenticated report fails the session (lookahead_mismatch_slot_S).
        self.lookahead = lookahead
        # Peer links (None: off, the default). Reports may then run peer_window ticks past the
        # newest permit; peer socket addresses (slot -> (ip, port), never written to a report)
        # go out only once every client sent NGPHELLO: nobody's address unless all opted in.
        self.peer_window, self.peer_addresses, self.peer_exchanged = peer_window, {}, False
        # Protocol 2 carries exactly two 8-hex commands; protocols 1, 3 and 4 admit N.
        self.clients, self.slots = clients, tuple(range(1, clients+1))
        self.token, self.limit = token, ticks
        self.hold_tick, self.hold_seconds, self.compare = hold_tick, hold_seconds, compare
        self.peers, self.states, self.arrivals = {}, {}, {}
        # When each slot's report of a tick first arrived (relay time, as released_at): which client a slow release waited
        # for, and how early each input reached the relay (native-barrier.json 'arrived', native-inputs.jsonl).
        self.slot_arrivals = {}
        self.released, self.failed, self.done = -1, None, False
        # Timestamps from time.perf_counter: time.monotonic is the 15.6 ms tick on Windows
        # before Python 3.13, which made every frame period a multiple of it.
        self.released_at = {}
        self.relative_real = relative_real
        self.version = None
        self.live_inputs = LiveInputs(token, clients) if live_inputs else None
        # Census mode records every differing declared-state tick and keeps
        # releasing frames, so one run shows how divergence spreads. Clock,
        # timestep and transport checks still stop the session.
        self.observe = observe
        self.mismatches = []
        self.mismatch_slots = {}   # tick -> slots whose digest differs from slot 1
        # Observe-mode notices for people watching a session (desync indicator):
        # NATIVE_GATE DESYNC on the first differing tick of a run (repeated every
        # DESYNC_REPEAT ticks while it lasts) and NATIVE_GATE RESYNC when the
        # digests agree again. No wire change; the main loop prints them.
        self.diverged = False
        self.notices = []
        self.last_notice = None
        # Play sessions (--keep-going, set after construction; implies observe): a timestep or clock split is a notice
        # (NATIVE_GATE CLOCK_SPLIT, the first of a run and every DESYNC_REPEAT ticks while it lasts) and a row of
        # clock_splits instead of the end of the session. Off: such a split stops everyone, as before.
        self.keep_going = False
        self.kept_from, self.pruned_common = 0, 0   # prune(): ticks before kept_from are gone; the complete ones among them
        self.clock_splits = []     # [tick, failure name] per split tick (the first name of the tick)
        self.last_clock_notice = None
        # The dynamic step rate (--tick-dynamic, enable_tick_dynamic; native_gate_tick_rate.py): None = the fixed rate.
        # tick_hz then follows the rate of the newest released step; tick_hz_base is the session's start rate.
        self.tick_hz_base = tick_hz
        self.rate = self.rate_policy = self.rate_test = None
        self.rate_meta = {}        # permit -> the rate epoch it was issued under (its field, the same on every resend)
        self.rate_marks = []       # (time, released) of the policy's last looks: the session's release rate
        self.rate_changes = []
        self.left = {}             # slot -> the stop reason its gate gave (NGLEAVE): it reports no more
        self.busy = {}             # slot -> (when, tick, ms) of its last NGBUSY: inside a long step, alive
        self.busy_held = set()     # (slot, tick) held past the stall drop (one HOLD notice each)
        # The session ends with its host (--end-with-host S, set after construction; protocol 5, every netplay game since
        # 0.26.3): once slot 1 is dropped (its player quit or left: NGLEAVE, or it stalled past the drop bound) the others
        # play on for at most S seconds, in which each of their clients saves the game and leaves (the probe's host-left
        # save: docs/NETPLAY.md "When the host leaves"); then every client still there gets the stop (failure host_left).
        # 0: off, a host's drop is a player's drop as before (the others play on until the relay ends).
        self.host_left_s = 0.0
        self.host_left = None      # {'tick', 'at' (perf seconds), 'wall'} once the host's slot was dropped with others still in
        # The slot of the PC that hosts (--host-slot, set after construction): 1, or in a continued game the slot of the
        # player who continued it on its PC (it plays its own saved player there; docs/NETPLAY.md "Continued by any player").
        # The session ends with it (--end-with-host), and it is never removed (kick).
        self.host_slot = 1
        # The restart after a desync (--control-file 'resync W', protocol 5): {'word', 'at', 'wall'} while the host's word
        # is '1' or '2:...' (SYNC_RESYNC); after '2' the session ends once every client left, or RESYNC_END_S after it.
        self.resync = None
        # Loaded extension audit (NGEXTS): per-slot extensions reported by each launcher/X4 so a Workshop/mod mismatch
        # is surfaced immediately and attached to DESYNC notices and desync-status.json.
        self.slot_extensions = {}
        self.extensions_mismatch = None
        self.extensions_mismatch_noticed = False
        # Opt-in M4 Zero-Pause Merkle Resync frame router (X4LS_MERKLE_RESYNC=1; default None/OFF).
        use_merkle = merkle_resync_enabled() if merkle_resync is None else bool(merkle_resync)
        self.merkle_resync = MerkleResyncForwarder(self) if use_merkle else None
        # Opt-in Split-Attention & Multi-Shard frame router (X4LS_SPLIT_ATTENTION=1; default None/OFF).
        use_satt = split_attention_enabled() if split_attention is None else bool(split_attention)
        self.split_attention = SplitAttentionForwarder(self) if use_satt else None

    # ---- the dynamic step rate (native_gate_tick_rate.py) ----
    def enable_tick_dynamic(self, lo, hi, **policy):
        """--tick-dynamic MIN:MAX: protocols 4 and 5 without peer links or live inputs; the start rate inside the range."""
        tick_rate = _tick_rate()
        if not self.lookahead or self.peer_window is not None or self.live_inputs:
            raise ValueError('--tick-dynamic needs protocol 4 or 5 (--lookahead K) without --peer-window or --live-inputs')
        if 'rate_120hz' not in policy and (getattr(self, 'rate_120hz', False) or hi > 60):
            policy['rate_120hz'] = True
        valid_rates = TICK_RATES
        if lo not in valid_rates or hi not in valid_rates or not lo <= self.tick_hz_base <= hi:
            raise ValueError('--tick-dynamic MIN:MAX must hold the start rate (--tick-hz) within two valid rates')
        if 'rate_60hz' not in policy and getattr(self, 'rate_60hz', None) is not None:
            policy['rate_60hz'] = self.rate_60hz
        self.rate = tick_rate.RateSchedule(self.tick_hz_base)
        self.rate_policy = tick_rate.RatePolicy(lo, hi, **policy)
        self.rate_test = tick_rate.rate_test(lo, hi)   # tests only: a list of rates in place of the policy

    def rate_at(self, tick):
        return self.rate.rate_at(tick) if self.rate else self.tick_hz_base

    def rate_elapsed(self, tick):
        return self.rate.elapsed(tick) if self.rate else tick/self.tick_hz_base

    def rate_field(self, permit):
        """The permit's rate field (~E.N.H after the window; '' before the first entry and without --tick-dynamic)."""
        if not self.rate:
            return ''
        return self.rate.field(self.rate_meta.setdefault(permit, self.rate.epoch))

    def rate_load(self, data, address, now):
        """NGLOAD|1|<token>|<slot>|...: a client's load, from the slot's own report address only. Never answered."""
        if not self.rate or len(data) > 176:
            return []
        tick_rate = _tick_rate()
        try:
            f = data.decode('ascii').split('|')
        except UnicodeError:
            return []
        if len(f) < 3 or not hmac.compare_digest(f[2], self.token):
            return []
        load = tick_rate.parse_load(f)
        if load and load[0] in self.slots and self.peers.get(load[0]) == address:
            self.rate_policy.load(load[0], now, *load[1:])
        return []

    def leave(self, data, address, now=None):
        """NGLEAVE|1|<token>|<slot>|<reason>: a client's gate stopped for good (its player quit, left, or its gate stopped), from the
        slot's own report address only (session/leave.h). With a stall drop the slot is dropped as soon as the others wait for
        it, not after the bound. Never answered; a client sends it more than once."""
        if len(data) > 96:
            return []
        try:
            f = data.decode('ascii').split('|')
        except UnicodeError:
            return []
        if len(f) != 5 or f[1] != '1' or not hmac.compare_digest(f[2], self.token) or not f[3].isdigit() or not f[4].isdigit():
            return []
        slot = int(f[3])
        if slot in self.slots and slot not in self.left and self.peers.get(slot) == address and not self.failed and not self.done:
            self.left[slot] = int(f[4])
            self.notices.append(f'NATIVE_GATE LEFT slot={slot} reason={self.left[slot]} released={self.released} at={self.wall_at()}')
            if now is not None and self.resync_ending():
                self.resync_due(now)
        return []

    def busy_note(self, data, address, now):
        """NGBUSY|1|<token>|<slot>|<tick>|<ms> (BUSY_FRESH_S above): the slot is inside a long step, from the slot's own
        report address only. Never answered; one BUSY notice per slot and tick."""
        if len(data) > 96:
            return []
        try:
            f = data.decode('ascii').split('|')
        except UnicodeError:
            return []
        if (len(f) != 6 or f[0] != 'NGBUSY' or f[1] != '1' or not hmac.compare_digest(f[2], self.token)
                or not all(canonical(v) for v in f[3:])):
            return []
        slot, tick, ms = int(f[3]), int(f[4]), int(f[5])
        join = getattr(self, 'join', None)
        if join is not None:
            join.busy_note(slot, address, now)
        if slot in self.slots and slot not in self.left and self.peers.get(slot) == address and not self.failed and not self.done:
            if self.busy.get(slot, (0, -1, 0))[1] != tick:
                self.notices.append(f'NATIVE_GATE BUSY slot={slot} tick={tick} ms={ms} at={self.wall_at()}')
            self.busy[slot] = (now, tick, ms)
        return []

    def busy_holds(self, slot, tick, now, waited):
        """True while slot says it is inside a long step (NGBUSY) of tick, one either side, its last word less than
        BUSY_FRESH_S old and the others waiting less than BUSY_HOLD_S: the stall drop waits. One HOLD notice once it does."""
        seen = self.busy.get(slot)
        if not seen or waited >= BUSY_HOLD_S or now-seen[0] >= BUSY_FRESH_S or abs(seen[1]-tick) > 1:
            return False
        if waited >= self.stall_drop and (slot, tick) not in self.busy_held:
            self.busy_held.add((slot, tick))
            self.notices.append(f'NATIVE_GATE HOLD slot={slot} tick={tick} waited_ms={1000*waited:.0f} busy_ms={seen[2]} '
                                f'at={self.wall_at()}')
        return True

    def busy_text(self, now):
        """The sync view's busy field: 'slot:seconds' of every slot whose NGBUSY is fresh, '' none."""
        return ','.join(f'{s}:{ms//1000}' for s, (at, _, ms) in sorted(self.busy.items())
                        if now-at < BUSY_FRESH_S and s not in getattr(self, 'dropped', {}) and s not in self.left)

    def rate_slots(self):
        """The slots whose load counts (subclasses leave out stand-ins and dropped or absent slots)."""
        return self.slots

    def rate_blocked(self):
        """No change now: the session's first steps, a played slot that never sent a load (a gate without the dynamic rate, or a joiner just in), an
        entry not yet in force everywhere, a hot join running (JoinBarrier)."""
        if self.released < _tick_rate().START_STEPS or not all(s in self.rate_policy.loads for s in self.rate_slots()):
            return True
        if self.rate.entries and self.released < self.rate.entries[-1][1]:
            return True
        join = getattr(self, 'join', None)
        return bool(join) and getattr(join, 'state', 'idle') not in ('idle', 'joined', 'failed')

    def rate_net_max(self):
        """The highest rate the input window covers (protocol 5 overrides); None: no bound."""
        return None

    def rate_poll(self, now):
        """The policy's look (between datagrams): a new entry from the next permit plus LEAD steps on."""
        if not self.rate or self.failed or self.done or self.released < 1:
            return []
        tick_rate = _tick_rate()
        measured = None
        while len(self.rate_marks) > 1 and now-self.rate_marks[1][0] >= tick_rate.BEHIND_S:
            self.rate_marks.pop(0)
        since = max([self.rate_marks[0][0]] + [self.released_at.get(start, now) for _, start, _ in self.rate.entries[-1:]]) if self.rate_marks else now
        if now-since >= tick_rate.BEHIND_S:
            # The session's release rate over the last BEHIND_S at one rate, without the pauses in it (a release more than PAUSE_S
            # after the one before: a save, a load, a join, a PC's stall): a pause is no rate. The slots' loads leave those out too.
            first, times = self.rate_marks[0][1], self.released_at
            gaps = [times[t]-times[t-1] for t in range(max(first, 1), self.released+1) if t in times and t-1 in times]
            pauses = [g for g in gaps if g > tick_rate.PAUSE_S]
            # A pause still running (no release for PAUSE_S: a save, a PC's stop) is no rate either: before, its time counted as
            # steps not made, measured fell to 0 and the rate dropped to the floor 'behind' (9 Dec: 21->20, 22->20, 42->28->20).
            still = now-max(times.get(self.released, now), self.rate_marks[0][0])
            spent = now-self.rate_marks[0][0]-sum(pauses)-(still if now-times.get(self.released, now) > tick_rate.PAUSE_S else 0.0)
            if spent >= tick_rate.BEHIND_S/2:
                measured = (self.released-first-len(pauses))/spent
        hz = self.rate_at(self.released)
        before = self.rate_policy.next_at
        target = self.rate_policy.decide(now, hz, self.rate_slots(), measured_hz=measured, net_max_hz=self.rate_net_max(),
                                         rates=TICK_RATES_120HZ if self.rate_policy.rate_120hz else TICK_RATES,
                                         blocked=self.rate_blocked())
        if self.rate_policy.next_at != before:
            self.rate_marks.append((now, self.released))
        if self.rate_test:
            target = None if self.rate_blocked() else tick_rate.rate_test_at(self.rate_test, self.released)
        if target is None or target == hz:
            return []
        start = self.permitted()+1+tick_rate.LEAD
        epoch, start, target = self.rate.add(start, target)
        last = self.rate_policy.last or {}
        change = {'epoch': epoch, 'start': start, 'from': hz, 'hz': target, 'why': last.get('why'), 'slot': last.get('slot'),
                  'busy_ms': last.get('busy_ms'), 'frame_ms': last.get('frame_ms'), 'share': last.get('share'), 'room_hz': last.get('room_hz'),
                  'measured_hz': last.get('measured_hz'), 'released': self.released, 'permitted': self.permitted(), 'at': round(now, 3)}
        self.rate_changes.append(change)
        self.notices.append(f'NATIVE_GATE RATE epoch={epoch} from={start} hz={hz}->{target} why={change["why"]} '
                            f'slot={change["slot"] if change["slot"] is not None else "-"} busy_ms={change["busy_ms"]} '
                            f'frame_ms={change["frame_ms"]} share={change["share"]} room_hz={change["room_hz"]} measured_hz={change["measured_hz"]} '
                            f'released={self.released} permitted={self.permitted()} frames={self.rate_policy.frames:g} '
                            f'gentle={int(self.rate_policy.gentle)}')
        return []

    def rate_control(self, words):
        """The control lines 'rate frames F' (0..1.5) and 'rate gentle 1|0' (native_gate_tick_rate.py): the policy's frame
        reserve and gentle rule at run time, for ON / OFF phases in one session. The rate itself still moves only by
        entries of the schedule, so every client switches at the same step. True when taken."""
        if not self.rate_policy or len(words) != 3 or words[0] != 'rate':
            return False
        try:
            if words[1] == 'frames':
                self.rate_policy.set_frames(float(words[2]))
            elif words[1] == 'gentle' and words[2] in ('0', '1'):
                self.rate_policy.gentle = words[2] == '1'
            else:
                return False
        except ValueError:
            return False
        self.rate_controls = getattr(self, 'rate_controls', 0)+1
        self.notices.append(f'NATIVE_GATE RATE_POLICY released={self.released} hz={self.rate_at(self.released)} '
                            f'frames={self.rate_policy.frames:g} gentle={int(self.rate_policy.gentle)} controls={self.rate_controls}')
        return True

    def rate_note(self):
        """The players' panel (NGSYNC): <hz>:<slot>:<limit>, the rate now, the PC with the least room (0: unknown) and what
        holds the rate there (native_gate_tick_rate.RatePolicy.last: a a PC, b the connection, c the range's top, d it rises)."""
        last = self.rate_policy.last or {}
        return f'{self.rate_at(self.released)}:{last.get("slot") or 0}:{last.get("limit") or "d"}'

    def rate_summary(self):
        if not self.rate:
            return {}
        return {'tick_rate': {'base': self.tick_hz_base, 'now': self.tick_hz, 'schedule': self.rate.summary(),
                              'changes': self.rate_changes, 'policy': self.rate_policy.summary()}}

    def receive(self, data, address, now):
        if self.merkle_resync and data.startswith(X4MR_MAGIC):
            return self.merkle_resync.receive(data, address)
        if self.split_attention and data[:4] in X4SA_MAGICS:
            return self.split_attention.receive(data, address)
        if data.startswith(b'NGLOAD|'):
            return self.rate_load(data, address, now)
        if data.startswith(b'NGLEAVE|'):
            return self.leave(data, address, now)
        if data.startswith(b'NGBUSY|'):
            return self.busy_note(data, address, now)
        if data.startswith(b'NGEXTS|'):
            try:
                f = data.decode('ascii').split('|')
            except UnicodeError:
                return []
            if len(f) == 5 and hmac.compare_digest(f[2], self.token):
                return self.note_extensions(f, address)
            return []
        if self.live_inputs and data.startswith((b'NGCMD|', b'NGPOLL|')):
            return self.live_inputs.receive(data, address) if not self.done and not self.failed else []
        if data.startswith(b'NGPHELLO|'):
            return self.peer_hello(data, address)
        if data.startswith(b'NGPFAIL|'):
            return self.peer_fail(data, address)
        if len(data) > STATE_MAX[3 if data.startswith((b'NGSTATE|3|', b'NGSTATE|4|')) else 1] or (address[0] != '127.0.0.1' and not self.remote):
            return []
        try:
            f = data.decode('ascii').split('|')
            if len(f) not in (8, 9, 10, 11) or f[0] != 'NGSTATE' or f[1] not in ('1', '2', '3', '4') or not hmac.compare_digest(f[2], self.token):
                return []
            version = int(f[1])
            # A relay serves protocol 4 (--lookahead k>0) or protocols 1-3, never both.
            mismatch = (version == 4) != (self.lookahead > 0)
            if len(f) != 7+version or (self.version not in (None, version) and not mismatch):
                return []
            if version == 2 and (self.clients != 2 or len(f[8]) != 8 or any(c not in '0123456789abcdef' for c in f[8])):
                return []
            # Protocols 3 and 4: the client declares its configured N; refuse any other.
            if version >= 3 and (f[8] != str(self.clients) or not blob_valid(f[-1]) or not canonical(f[3]) or not canonical(f[4])):
                return []
            if version == 4:
                if not canonical(f[9]) or not 1 <= int(f[9]) <= LOOKAHEAD_MAX_120HZ:
                    return []
                mismatch = mismatch or int(f[9]) != self.lookahead
            slot, tick = int(f[3]), int(f[4])
            if slot not in self.slots or not self.kept_from <= tick <= self.limit or tick > self.accepted():
                return []
            if any(len(value) != size or any(c not in '0123456789abcdef' for c in value)
                   for value, size in ((f[5], 16), (f[6], 16), (f[7], 64))):
                return []
            game, real = (struct.unpack('>d', bytes.fromhex(value))[0] for value in f[5:7])
            if not math.isfinite(game) or not math.isfinite(real):
                return []
            if slot in self.peers and self.peers[slot] != address:
                return []
            if mismatch:
                # Old and new transports never mix: a client with another window
                # (or none) would apply other ticks' inputs. Stop the session.
                self.failed = self.failed or f'lookahead_mismatch_slot_{slot}'
                return [(address, f'NGSTOP|{version}|{self.token}|{slot}|{tick}'.encode('ascii'))]
            self.peers[slot] = address
            self.version = version
            row = {'game': game, 'real': real, 'digest': f[7]}
            if version == 2:
                row['command'] = f[8]
            if version >= 3:
                row['blob'] = f[-1]
            rows = self.states.setdefault(tick, {})
            if slot in rows and rows[slot] != row:
                self.failed = self.failed or f'changed_state_while_waiting_tick_{tick}'
            else:
                rows[slot] = row
            self.arrivals.setdefault(tick, now)
            self.slot_arrivals.setdefault(tick, {}).setdefault(slot, now)
            if self.failed or self.done:
                return [(address, self.packet('NGSTOP', slot, tick))]
            if tick <= self.released:
                # A retransmitted report: answer the permits its tick released.
                return [(address, self.packet('NGGO', slot, permit)) for permit in self.unlocked(tick)]
            return self.advance(now)
        except (ValueError, UnicodeError, OverflowError):
            return []

    def permitted(self):
        """Highest permit issued; reports of later ticks cannot exist yet."""
        return min(self.limit, self.released+1+self.lookahead) if self.released >= 0 else 0

    def accepted(self):
        """Highest tick a report may carry: the newest permit, with peer links up to
        peer_window ticks later (a client runs at most that far past its permits)."""
        extra = self.peer_window if self.peer_window and self.released >= 0 else 0
        return min(self.limit, self.permitted()+extra)

    def peer_hello(self, data, address):
        """NGPHELLO|1|<token>|<slot>|<clients>|<k>|<m> from a client's peer socket (its opt-in).

        Once every slot said hello, every hello is answered with NGPADDR|1|<token>|<slot>|<m>|
        <last>|<ip:port of slot 1>|...|<slot N> (the addresses this relay saw; last = --ticks, past
        which no client may run on peer records: the session ends there); a relay without
        --peer-window, or another N/k/m, answers NGPREFUSE|1|<token>|<slot>|off or mismatch.
        The hello must come from the host whose reports the slot is pinned to; the first
        hello address of a slot is kept. Malformed or unauthenticated hellos are dropped."""
        if len(data) > 128 or (address[0] != '127.0.0.1' and not self.remote) or self.failed or self.done:
            return []
        try:
            f = data.decode('ascii').split('|')
        except UnicodeError:
            return []
        if len(f) != 7 or f[0] != 'NGPHELLO' or f[1] != str(PEER_VERSION) or not hmac.compare_digest(f[2], self.token):
            return []
        if not all(canonical(value) for value in f[3:]):
            return []
        slot, clients, k, window = map(int, f[3:])
        if slot not in self.slots or slot not in self.peers or self.peers[slot][0] != address[0]:
            return []
        if self.peer_window is None or (clients, k, window) != (self.clients, self.lookahead, self.peer_window):
            reason = 'off' if self.peer_window is None else 'mismatch'
            return [(address, f'NGPREFUSE|{PEER_VERSION}|{self.token}|{slot}|{reason}'.encode('ascii'))]
        if self.peer_addresses.setdefault(slot, address) != address:
            return []
        if len(self.peer_addresses) < self.clients:
            return []
        book = '|'.join(f'{ip}:{port}' for ip, port in (self.peer_addresses[s] for s in self.slots))
        targets = self.slots if not self.peer_exchanged else (slot,)
        self.peer_exchanged = True
        return [(self.peer_addresses[s], f'NGPADDR|{PEER_VERSION}|{self.token}|{s}|{self.peer_window}|{self.limit}|{book}'.encode('ascii'))
                for s in targets]

    def peer_fail(self, data, address):
        """NGPFAIL|1|<token>|<slot>|<tick>|<reason>: a client stopped on a peer check (a peer copy
        that differs from a permit, 104; two different peer copies, 108; two different permits, 103).
        The session fails (peer_link_stop_<reason>_slot_<S>_tick_<T>) and every client gets NGSTOP
        for the newest tick it reported, instead of waiting for its timeout. Only with
        --peer-window, only from the slot's pinned host; anything else is dropped."""
        if self.peer_window is None or len(data) > 128 or (address[0] != '127.0.0.1' and not self.remote) or self.done:
            return []
        try:
            f = data.decode('ascii').split('|')
        except UnicodeError:
            return []
        if len(f) != 6 or f[0] != 'NGPFAIL' or f[1] != str(PEER_VERSION) or not hmac.compare_digest(f[2], self.token):
            return []
        if not all(canonical(value) for value in f[3:]) or f[5] not in ('103', '104', '108'):
            return []
        slot = int(f[3])
        if slot not in self.slots or slot not in self.peers or self.peers[slot][0] != address[0]:
            return []
        self.failed = self.failed or f'peer_link_stop_{f[5]}_slot_{slot}_tick_{f[4]}'
        return [(self.peers[s], self.packet('NGSTOP', s, max(t for t, rows in self.states.items() if s in rows)))
                for s in self.slots if s in self.peers]

    def unlocked(self, tick):
        """Permits released once every client's report of tick passed its checks."""
        permits = range(1, self.lookahead+2) if tick == 0 else (tick+1+self.lookahead,)
        return [permit for permit in permits if permit <= self.limit]

    def advance(self, now):
        """Check complete ticks in order; release their permits or stop everyone."""
        out = []
        while not self.failed and not self.done:
            tick = self.released+1
            if tick > self.limit or len(self.states.get(tick, {})) != self.clients:
                break
            self.check(tick)
            if self.failed or tick == self.limit:
                self.done = not self.failed
                return out+[(self.peers[s], self.packet('NGSTOP', s, tick)) for s in self.slots]
            if tick == self.hold_tick and now-self.arrivals[tick] < self.hold_seconds:
                break
            self.released = tick
            self.released_at[tick] = now
            out += [(self.peers[s], self.packet('NGGO', s, permit)) for permit in self.unlocked(tick) for s in self.slots]
        return out

    def check(self, tick):
        """Timestep, declared digest and clock checks of one complete tick."""
        rows = self.states[tick]
        split = None
        if tick > 0:
            if self.rate:
                self.tick_hz = self.rate_at(tick)
            for s in self.slots:
                if step_mismatch(rows[s], self.states[tick-1][s], self.rate_at(tick), not self.relative_real):
                    split = split or f'native_dt_mismatch_player_{s}_tick_{tick}'
                    if not self.keep_going:
                        self.failed = f'native_dt_mismatch_player_{s}_tick_{tick}'
        differing = [s for s in self.slots if rows[s]['digest'] != rows[1]['digest']]
        self.note_compared(tick, rows, self.slots)
        if self.compare and differing:
            self.mismatch_slots[tick] = differing
            if self.observe:
                if tick not in self.mismatches:
                    self.mismatches.append(tick)
                    if not self.diverged:
                        self.split_start = tick   # the newest split's first step (NGSYNC's split field)
                    if not self.diverged or tick-self.last_notice >= DESYNC_REPEAT:
                        extra = ''
                        if len(self.slots) >= 3:
                            extra = f' active={len(self.slots)}'
                            by_digest = {}
                            for s in self.slots:
                                by_digest.setdefault(rows[s]['digest'], []).append(s)
                            host_group = len(by_digest.get(rows[1]['digest'], ()))
                            best_other = max((len(g) for d, g in by_digest.items() if d != rows[1]['digest']), default=0)
                            if best_other > host_group:
                                extra += ' host_outlier=1'
                        self.notices.append(f'NATIVE_GATE DESYNC tick={tick} slots={",".join(map(str, differing))} '
                                            f'first={self.mismatches[0]} mismatches={len(self.mismatches)}{extra}')
                        if self.extensions_mismatch:
                            self.notices.append(
                                f"NATIVE_GATE DESYNC_CAUSE tick={tick} kind={self.extensions_mismatch['kind']} "
                                f"reason={self.extensions_mismatch['reason']}")
                        self.last_notice = tick
                    self.diverged = True
            else:
                self.failed = f'battle_state_mismatch_tick_{tick}'
        elif self.compare and self.observe and self.diverged:
            self.diverged = False
            self.notices.append(f'NATIVE_GATE RESYNC tick={tick} mismatches={len(self.mismatches)}')
        real_equal = all(rows[s]['real'] == rows[1]['real'] for s in self.slots)
        if self.relative_real:
            # Loading duration is process-local. Keep raw clocks as evidence
            # and require the same elapsed real ticks from the admission point.
            real_equal = elapsed_real_equal([rows[s]['real'] for s in self.slots], [self.states[0][s]['real'] for s in self.slots],
                                            tick, self.rate_at(tick), self.rate_elapsed(tick))
        if not self.failed and (any(rows[s]['game'] != rows[1]['game'] for s in self.slots) or not real_equal):
            split = split or f'native_clock_mismatch_tick_{tick}'
            if not self.keep_going:
                self.failed = f'native_clock_mismatch_tick_{tick}'
        if split and self.keep_going:
            self.clock_splits.append([tick, split])
            if self.last_clock_notice is None or tick-self.last_clock_notice >= DESYNC_REPEAT or \
                    (len(self.clock_splits) > 1 and self.clock_splits[-2][0] != tick-1):
                self.notices.append(f'NATIVE_GATE CLOCK_SPLIT tick={tick} why={split} splits={len(self.clock_splits)}')
                self.last_clock_notice = tick

    def packet(self, kind, slot, tick):
        data = f'{kind}|{self.version or 1}|{self.token}|{slot}|{tick}'
        if kind == 'NGGO' and self.version == 2:
            data += ''.join('|'+self.states[tick-1][s]['command'] for s in (1, 2))
        if kind == 'NGGO' and self.version == 3:
            # Every client's sealed proposal of tick-1 in slot order: the exact
            # blobs each client applies at this tick.
            data += ''.join('|'+self.states[tick-1][s]['blob'] for s in self.slots)
        if kind == 'NGGO' and self.version == 4:
            # The window k, then every client's proposal sealed with tick-1-k
            # (none before tick 0): the exact blobs each client applies at tick.
            source = tick-1-self.lookahead
            data += f'|{self.lookahead}{self.rate_field(tick)}'+''.join('|'+(self.states[source][s]['blob'] if source >= 0 else '')
                                                                       for s in self.slots)
        return data.encode('ascii')

    def status(self, now):
        """Small, fixed-size live status for --status-file (desync indicator)."""
        last = self.mismatches[-1] if self.mismatches else None
        return {'tick': self.released, 'desync': bool(self.mismatches), 'diverged_now': self.diverged,
                'first_mismatch': self.mismatches[0] if self.mismatches else None, 'last_mismatch': last,
                'mismatches': len(self.mismatches), 'slots': self.mismatch_slots.get(last, []) if last is not None else [],
                'failure': self.failed, 'done': self.done, 'observe': self.observe, 'updated': round(now, 3),
                **({'keep_going': True, 'clock_splits': len(self.clock_splits),
                    'first_clock_split': self.clock_splits[0][0] if self.clock_splits else None} if self.keep_going else {}),
                **({'lookahead': self.lookahead, 'permitted': self.permitted()} if self.lookahead else {}),
                **({'tick_hz': self.tick_hz, 'tick_rate_epoch': self.rate.epoch} if self.rate else {}),
                # the host left (--end-with-host): the others save now; the master keeps the relay until it is done
                **({'host_left': {'tick': self.host_left['tick'], 'seconds': self.host_left_s}} if self.host_left else {}),
                **({'extensions_mismatch': self.extensions_mismatch} if self.extensions_mismatch else {}),
                **self.peer_summary()}

    def note_extensions(self, f, address):
        """NGEXTS|<proto>|<token>|<slot>|<ext1,ext2,...>: per-slot loaded extensions reported by each client's launcher.
        Authenticated by token and slot IP (when peer is known; while loading, token alone as NGALIVE). Never answered."""
        if len(f) != 5 or not canonical(f[3]):
            return []
        slot = int(f[3])
        if slot not in self.slots:
            return []
        peer = self.peers.get(slot)
        if peer is not None and peer[0] != address[0]:
            return []
        raw_items = [item.strip() for item in f[4].split(',') if item.strip()]
        cleaned = []
        for item in raw_items[:128]:
            if re.fullmatch(r'[A-Za-z0-9_.:-]{1,80}', item):
                cleaned.append(item)
        cleaned.sort(key=str.lower)
        if self.slot_extensions.get(slot) == cleaned:
            return []
        self.slot_extensions[slot] = cleaned
        mismatch = compare_slot_extensions(self.slot_extensions, getattr(self, 'host_slot', 1))
        prev_reason = (self.extensions_mismatch or {}).get('reason')
        self.extensions_mismatch = mismatch
        if mismatch and (not self.extensions_mismatch_noticed or mismatch['reason'] != prev_reason):
            self.extensions_mismatch_noticed = True
            self.notices.append(
                f"NATIVE_GATE EXTENSIONS_MISMATCH kind={mismatch['kind']} "
                f"slots={','.join(map(str, mismatch['slots']))} reason={mismatch['reason']}")
        return []

    # ---- --sync-status ----
    def note_compared(self, tick, rows, slots):
        """check() compared these slots' digests at tick: the sync view's newest comparison."""
        self.compared = tick
        self.compared_digests = {s: str(rows[s]['digest'])[:8] for s in slots}

    def sync_extra(self):
        """(rtt {slot: ms}, k, pilot delay) for the sync view; protocol 5 has them."""
        return {}, None, None

    def sync_waiting(self, now):
        """Optional HUD hint b,report,slot[,slot...] (c,...: the host's own line is down). Only the first unreleased report
        counts. Past speed, stand-ins, the common load and deliberate holds say nothing."""
        tick = self.released + 1
        rows = self.states.get(tick)
        if self.failed or self.done or not rows or tick <= 0 or tick > self.limit:
            return ''
        since = max(self.arrivals.get(tick, now), self.released_at.get(self.released, now))
        if now - since < 1:
            return ''
        playing = set(self.rate_slots())
        if hasattr(self, 'standing'):
            playing.difference_update(self.standing(tick))
        missing = sorted(playing.difference(rows))
        if not missing or not playing.intersection(rows):
            return ''
        return f'b,{tick},' + ','.join(map(str, missing))

    def sync_text(self, slot, waiting=''):
        compared = getattr(self, 'compared', None)
        digests = getattr(self, 'compared_digests', {})
        rtt, k, pilot = self.sync_extra()
        first = self.mismatches[0] if self.mismatches else None
        fields = ['NGSYNC', str(SYNC_VERSION), self.token, str(slot), '-' if compared is None else str(compared),
                  str(len(self.mismatches)), '-' if first is None else str(first), '1' if self.diverged else '0',
                  ','.join(f'{s}:{d}' for s, d in sorted(digests.items())),
                  ','.join(f'{s}:{int(round(ms))}' for s, ms in sorted(rtt.items()) if ms is not None),
                  '-' if k is None else str(k), '-' if pilot is None else str(pilot)]
        held = getattr(self, 'sync_held', None)
        rate = getattr(self, 'rate', None)
        busy = getattr(self, 'sync_busy', '')
        resync = getattr(self, 'resync', None)
        resync = (getattr(self, 'resync_slots_told', None) or {}).get(slot) or resync   # the join resync: this slot's own
        fields.append(','.join(f'{s}:{share}' for s, share in sorted((held or {}).items())))
        fields.append(self.rate_note() if rate else '')
        if resync:
            fields.append(busy)   # keep the restart word last, outside the fields the port reads by position
        else:
            fields += self.sync_split_players()
            # Keep the release positions for split, network and step. The gate has 400 bytes after the slot.
            if busy and len('|'.join(fields[4:])) + 1 + len(busy) < 400:
                fields.append(busy)
            # The waiting hint last (syncview reads it at the end); older gates ignore it. Never displace a verdict.
            if waiting and len('|'.join(fields[4:])) + 1 + len(waiting) < 400:
                fields.append(waiting)
        return '|'.join(fields).encode('ascii')+(SYNC_RESYNC+b':'+resync['word'].encode('ascii') if resync else b'')

    def sync_split_players(self):
        """NGSYNC's fields 11..13 (SYNC_SPLIT_PLAYERS): the newest split '<first step>:<last differing step>' ('-': none),
        each player's network round trip 'slot:ms' (sync_network: without the time its PC takes to answer) and its PC's
        step time 'slot:ms' (the load the client sends for the dynamic step rate: its own work per step)."""
        split = '-'
        if self.mismatches:
            split = f'{getattr(self, "split_start", None) or self.mismatches[0]}:{self.mismatches[-1]}'
        net = self.sync_network()
        steps = {}
        policy = getattr(self, 'rate_policy', None) if getattr(self, 'rate', None) else None
        for s, row in sorted((getattr(policy, 'loads', None) or {}).items()):
            if s in self.slots and row.get('step_us') is not None:
                steps[s] = row['step_us']/1000.0
        return [split, ','.join(f'{s}:{int(round(ms))}' for s, ms in sorted(net.items()) if ms is not None),
                ','.join(f'{s}:{int(round(ms))}' for s, ms in sorted(steps.items()))]

    def sync_network(self):
        """{slot: ms}: the network round trip alone (protocol 5 overrides); {} without pings."""
        return {}

    def sync_packets(self, now, every=SYNC_EVERY_S):
        """The NGSYNC datagrams due now (one per client with an address, once every `every` seconds), or []."""
        ending = self.resync_ending()
        interval = min(every, RESYNC_SYNC_EVERY_S) if ending else every
        if getattr(self, 'compared', None) is None or now - getattr(self, 'sync_at', float('-inf')) < interval:
            return []
        self.sync_at = now
        shares = getattr(self, 'held_shares', None)   # the relay's loop sets it (PaceWatch.shares)
        self.sync_held = shares(now) if shares else None
        self.sync_busy = self.busy_text(now)
        gone = getattr(self, 'dropped', {}) or {}
        waiting = self.sync_waiting(now)
        down = getattr(self, 'own_line_down', None)   # the host's own page says that it is its line ('c' for 'b')
        return [(self.peers[s], self.sync_text(s, 'c'+waiting[1:] if waiting and s == self.host_slot and down and down() else waiting))
                for s in self.slots
                if s in self.peers and s not in gone and (not ending or s not in self.left)]

    def prune(self, upto):
        """Forget the ticks more than HISTORY_TICKS below the released one, of those up to `upto` (the last one written to
        the journal). Tick 0 (the clock check's origin), the hold tick's times and the ticks
        around the first desync (the report's) stay. No client can be that far back: its reports of a forgotten tick are
        not answered (kept_from)."""
        first = self.mismatches[0] if self.mismatches else None
        while self.kept_from <= min(upto, self.released-HISTORY_TICKS):
            self.forget(self.kept_from, first is not None and abs(self.kept_from-first) <= CHECKPOINT_STATES)
            self.kept_from += 1

    def forget(self, tick, keep_rows):
        if tick and not keep_rows:
            self.pruned_common += len(self.states.pop(tick, ())) == self.clients
        self.slot_arrivals.pop(tick, None)
        if not keep_rows:
            self.rate_meta.pop(tick, None)   # the dynamic step rate: a forgotten step's permit is never sent again
        if tick != self.hold_tick:
            self.arrivals.pop(tick, None)
            self.released_at.pop(tick, None)

    def take_notices(self):
        notices, self.notices = self.notices, []
        return notices

    # ---- the host leaves (--end-with-host) ----
    def host_left_note(self, tick, now, remaining):
        """The host's slot was dropped at tick while `remaining` slots play on: with --end-with-host they get its seconds to save."""
        if not self.host_left_s or self.host_left is not None or not remaining or self.resync_ending():
            return   # (the restart after a desync: the host's client leaves with everyone, no host-left save)
        self.host_left = {'tick': tick, 'at': now, 'wall': self.wall_at()}
        self.notices.append(f'NATIVE_GATE HOST_LEFT tick={tick} remaining={",".join(map(str, remaining))} '
                            f'ends_in_s={self.host_left_s:g} at={self.host_left["wall"]}')

    def host_left_due(self, now):
        """True once every other client left (NGLEAVE: its host-left save made or given up, its session ended) or their time
        after the host's drop is over: the caller stops every client still there. Without the first, the relay of the host's
        PC served nobody for the whole time (hl9b, 7 Dec: player 2 saved and left 6 s after the host, the relay waited 120 s):
        a client that left reports no more steps, so no stall drop ever names it."""
        if self.host_left is None or self.failed or self.done:
            return False
        waited = now-self.host_left['at']
        still = [s for s in self.active() if s not in self.left] if hasattr(self, 'active') else [None]
        if waited < self.host_left_s and still:
            return False
        self.failed = f'host_left_tick_{self.host_left["tick"]}'
        self.notices.append(f'NATIVE_GATE HOST_LEFT_END tick={self.released} after_s={waited:.0f} '
                            f'why={"time" if still else "left"} at={self.wall_at()}')
        return True

    # ---- the restart after a desync (--control-file 'resync W') ----
    def resync_ending(self):
        return bool(self.resync and self.resync['word'].startswith('2'))

    def resync_word(self, word, now):
        """The host's word about the restart after a desync (RESYNC_WORD): '1' saving, '2:<where>' saved, every client ends
        its session now (its page restarts the game), '0' none any more. Every client hears it in its next NGSYNC; the
        datagrams for every client at once are returned. A word after '2' changes nothing."""
        if self.failed or self.done or not RESYNC_WORD.fullmatch(word) or self.resync_ending():
            return []
        if word == '0':
            if self.resync is not None:
                self.notices.append(f'NATIVE_GATE RESYNC_CANCEL tick={self.released} at={self.wall_at()}')
            self.resync = None
        else:
            self.resync = {'word': word, 'at': now, 'wall': self.wall_at()}
            self.notices.append(f'NATIVE_GATE RESYNC_{"SAVING" if word == "1" else "ENDING"} tick={self.released} '
                                f'word={word} at={self.resync["wall"]}')
        gone = getattr(self, 'dropped', {}) or {}
        packets = [(self.peers[s], self.sync_text(s)) for s in self.slots if s in self.peers and s not in gone and s not in self.left]
        if word.startswith('2'):
            self.resync_due(now)
        return packets

    def resync_slot_word(self, slot, word, now):
        """The join resync (fastsync-2, X4MP_JOIN_RESYNC): the host's '2:<where>' for ONE slot (control 'resync-slot K W'):
        that client alone ends its session for the resync and comes back into this same running session as a late joiner of
        its own slot (a join game: its rejoin slot is freed once it left, NGLEAVE); the others, the host's own client too,
        play on and hear nothing. The word is forgotten when the slot is dropped (its rejoiner must not end again)."""
        if self.failed or self.done or not word.startswith('2') or not RESYNC_WORD.fullmatch(word) or slot not in self.slots:
            return []
        if slot not in self.resync_slots() or slot in (getattr(self, 'dropped', {}) or {}):
            # nobody plays it: kept, the word would end the session of whoever joins there next
            self.notices.append(f'NATIVE_GATE RESYNC_SLOT_EMPTY slot={slot} tick={self.released} at={self.wall_at()}')
            return []
        told = self.__dict__.setdefault('resync_slots_told', {})
        told[slot] = {'word': word, 'at': now, 'wall': self.wall_at()}
        self.notices.append(f'NATIVE_GATE RESYNC_REJOIN slot={slot} tick={self.released} word={word} at={told[slot]["wall"]}')
        gone = getattr(self, 'dropped', {}) or {}
        if slot in self.peers and slot not in gone and slot not in self.left:
            return [(self.peers[slot], self.sync_text(slot))]
        return []

    def resync_slots(self):
        """The slots whose clients end their session at '2' (resync_due waits for them): every slot here; the drop-in
        relay leaves out the slots nobody plays (native_gate_join.JoinBarrier)."""
        return list(self.slots)

    def resync_due(self, now):
        """After '2': True once every client still in the session left (NGLEAVE: its page ended its session for the
        restart) or RESYNC_END_S went by; the session fails 'resync_tick_T' and the caller stops whoever is still there."""
        if not self.resync_ending() or self.failed or self.done:
            return False
        waited = now-self.resync['at']
        gone = getattr(self, 'dropped', {}) or {}
        still = [s for s in self.resync_slots() if s not in gone and s not in self.left]
        if still and waited < RESYNC_END_S:
            return False
        self.failed = f'resync_tick_{self.released}'
        self.notices.append(f'NATIVE_GATE RESYNC_END tick={self.released} after_s={waited:.0f} '
                            f'why={"time" if still else "left"} at={self.wall_at()}')
        return True

    def summary(self, light=False):
        """The report (--report). light: the checkpoint of a journaled run (--input-journal holds every released tick:
        its states, release time and arrivals): the same fields without the per-tick history (common_ticks, released_at,
        arrived, every state; protocol 5's permits), so writing it costs the same at any length of game. Its states are
        those of the ticks within CHECKPOINT_STATES of the first desync and the last CHECKPOINT_STATES released ones.
        The full history is written at the end (done, failure, SIGTERM): built and encoded in the relay's loop, it grew
        with the game and held every player for up to 4 s once a minute in the games of 3 Dec (docs/NETPLAY.md,
        "Hitches")."""
        if light:
            return self.light_summary()
        common = [tick for tick, rows in self.states.items() if len(rows) == self.clients]
        return {'scope': 'native FrameTick gate and declared state subset',
                'protocol_version': self.version, 'clients': self.clients, 'tick_hz': self.tick_hz, **self.rate_summary(),
                'real_time_domain': 'elapsed from snapshot admission' if self.relative_real else 'absolute',
                'verdict': 'fail' if self.failed else 'diverged' if self.mismatches else 'pass' if self.done else 'incomplete',
                'failure': self.failed, 'common_ticks': common,
                'observe': self.observe,
                **({'keep_going': True, 'clock_splits': self.clock_splits} if self.keep_going else {}),
                'first_digest_mismatch': self.mismatches[0] if self.mismatches else None,
                'digest_mismatch_ticks': self.mismatches,
                'digest_mismatch_slots': self.mismatch_slots,
                # Wall-clock monotonic seconds when each tick was released: frame cost.
                'released_at': {tick: round(at, 6) for tick, at in self.released_at.items()},
                'arrived': {tick: {s: round(at, 6) for s, at in rows.items()} for tick, rows in self.slot_arrivals.items()},
                'hold_seconds': self.released_at.get(self.hold_tick, 0)-self.arrivals.get(self.hold_tick, 0),
                'states': self.states,
                'live_inputs': self.live_inputs.rows if self.live_inputs else None,
                # Protocol 4 only: the permit window; released_at then names the
                # tick whose reports released the permit for tick+1+lookahead.
                **({'lookahead': self.lookahead} if self.lookahead else {}),
                'common_tick_count': len(common)+self.pruned_common,
                **({'history_from': self.kept_from} if self.kept_from else {}),   # earlier ticks: the journal's parts (prune)
                **({'merkle_resync': self.merkle_resync.summary()} if getattr(self, 'merkle_resync', None) else {}),
                **({'split_attention': self.split_attention.summary()} if getattr(self, 'split_attention', None) else {}),
                **({'slot_extensions': {str(s): exts for s, exts in sorted(self.slot_extensions.items())}}
                   if getattr(self, 'slot_extensions', None) else {}),
                **({'extensions_mismatch': self.extensions_mismatch} if getattr(self, 'extensions_mismatch', None) else {}),
                **self.peer_summary()}

    def light_summary(self):
        """summary(light=True): every field of the report whose size does not grow with the game's length (the mismatch
        lists grow only while the game is split), the states of a few ticks and 'checkpoint' (what was left out)."""
        first = self.mismatches[0] if self.mismatches else None
        shown = self.mismatches[:CHECKPOINT_MISMATCHES]
        keep = set(range(max(0, self.released-CHECKPOINT_STATES+1), self.released+1))
        if first is not None:
            keep.update(range(first-CHECKPOINT_STATES, first+CHECKPOINT_STATES+1))
        return {'scope': 'native FrameTick gate and declared state subset',
                'protocol_version': self.version, 'clients': self.clients, 'tick_hz': self.tick_hz, **self.rate_summary(),
                'real_time_domain': 'elapsed from snapshot admission' if self.relative_real else 'absolute',
                'verdict': 'fail' if self.failed else 'diverged' if self.mismatches else 'pass' if self.done else 'incomplete',
                'failure': self.failed, 'observe': self.observe,
                **({'keep_going': True, 'clock_splits': self.clock_splits[:CHECKPOINT_MISMATCHES]} if self.keep_going else {}),
                'first_digest_mismatch': first,
                'digest_mismatch_ticks': shown,
                'digest_mismatch_slots': {tick: self.mismatch_slots[tick] for tick in shown if tick in self.mismatch_slots},
                'digest_mismatch_count': len(self.mismatches),
                'hold_seconds': self.released_at.get(self.hold_tick, 0)-self.arrivals.get(self.hold_tick, 0),
                'states': {tick: self.states[tick] for tick in sorted(keep) if tick in self.states},
                **({'lookahead': self.lookahead} if self.lookahead else {}),
                'common_tick_count': settled_count(self, '_common_counted', self.states,
                                                   lambda rows: len(rows) == self.clients, self.released),
                'checkpoint': {'light': True, 'released': self.released,
                               'left_out': 'common_ticks, released_at, arrived, the other states, the mismatch ticks after '
                                           f'the first {CHECKPOINT_MISMATCHES} (the input journal holds every released tick; '
                                           'the full report is written at the end)'},
                **({'merkle_resync': self.merkle_resync.summary()} if getattr(self, 'merkle_resync', None) else {}),
                **({'split_attention': self.split_attention.summary()} if getattr(self, 'split_attention', None) else {}),
                **({'slot_extensions': {str(s): exts for s, exts in sorted(self.slot_extensions.items())}}
                   if getattr(self, 'slot_extensions', None) else {}),
                **({'extensions_mismatch': self.extensions_mismatch} if getattr(self, 'extensions_mismatch', None) else {}),
                **self.peer_summary()}

    def peer_summary(self):
        """Peer links only: the window and whether addresses went out (never the addresses)."""
        if self.peer_window is None:
            return {}
        return {'peer_window': self.peer_window, 'peer_links': 'exchanged' if self.peer_exchanged else 'waiting'}



class DropBarrier(Barrier):
    """Protocol 4 with --stall-drop-ms (roadmap D15): a client the others waited for that long is dropped. From the first tick
    it did not report, the relay stands in for it (the reference row's digest and game time, its own real clock offset, an
    empty blob), sends it NGDROP|4 instead of permits and ignores its later reports. Every permit whose proposal tick is at or
    after a slot's first stand-in names that slot in its window field, k/<mask> (two hex digits, bit s-1), so every client
    sees the drop with the same permit and its records stop with the same proposal tick (core/net/lookahead.h). Without a
    drop the wire is the protocol 4 wire byte for byte. With --wire-crypto a stand-in record carries a zero signature
    (native_gate_crypto.py). Not with --join, --live-inputs or --peer-window.
    stand_in (--stand-in, x4ls play --solo): slots nobody plays, dropped from tick 0 before any client reports. Their rows are
    stand-ins from tick 0 (no real clock offset: they have no tick 0 of their own) and every permit from the first that
    carries proposals (tick k+1, proposal tick 0) names them in its mask, so every client's gate notes them dropped at
    proposal tick 0 (pilot_drop_note c=0): seated and neutral, silent from tick pilot_delay on, long before the pilot window.
    Slot 1 may be one (the gate's drop path covers MD's player: players/input/pilot_inputs.h), unlike an absent hot-join slot. A
    report from a stand-in slot is never admitted. With stand-ins the stall drop bound may be 0 (never drop a played slot)."""
    def __init__(self, *args, stall_report_ms=1000.0, stall_drop_ms=0.0, stand_in=(), **kw):
        super().__init__(*args, **kw)
        if not self.lookahead or self.peer_window is not None or self.live_inputs:
            raise ValueError('--stall-drop-ms without --adaptive covers protocol 4 (--lookahead K) without peer links or live inputs')
        stand_in = sorted(set(stand_in))
        if stand_in and (not set(stand_in) <= set(self.slots) or len(stand_in) >= self.clients):
            raise ValueError('stand-in slots must be slots of the session and leave at least one slot that is played')
        if (stall_drop_ms or not stand_in) and (not stall_drop_ms > 0 or stall_drop_ms < stall_report_ms):
            raise ValueError('the stall drop bound must be positive and not below the stall report bound')
        # No drop bound (stand-ins only): a played slot is reported when the others wait for it, never dropped.
        self.stall_report, self.stall_drop = stall_report_ms/1000.0, stall_drop_ms/1000.0 if stall_drop_ms else math.inf
        self.stand_in = tuple(stand_in)
        self.dropped = {s: 0 for s in stand_in}   # slot -> its first stand-in tick
        self.stall_seen = set()
        self.stalls, self.drops = [], []

    def live(self):
        return [s for s in self.slots if s not in self.dropped]

    def rate_slots(self):
        return self.live()

    def mask(self, source):
        return sum(1 << (s-1) for s, first in self.dropped.items() if source >= first)

    def packet(self, kind, slot, tick):
        if kind == 'NGDROP':
            return f'NGDROP|4|{self.token}|{slot}|{tick}'.encode('ascii')
        data = super().packet(kind, slot, tick)
        mask = self.mask(tick-1-self.lookahead) if kind == 'NGGO' else 0
        if not mask:
            return data
        head = f'NGGO|4|{self.token}|{slot}|{tick}|{self.lookahead}'.encode('ascii')
        assert data.startswith(head+b'|') or data.startswith(head+b'~')   # the mask comes before a rate field
        return head+f'/{mask:02x}'.encode('ascii')+data[len(head):]

    def receive(self, data, address, now):
        if data.startswith(b'NGSTATE|4|'):
            f = data.split(b'|')
            if len(f) > 4 and f[3].isdigit() and int(f[3]) in self.dropped and hmac.compare_digest(f[2], self.token.encode('ascii')):
                slot = int(f[3])
                return [(address, self.packet('NGDROP', slot, self.dropped[slot]))] if self.peers.get(slot) == address else []
        return super().receive(data, address, now)

    def fill(self, tick):
        """Stand-in rows of the dropped slots at tick, once every live slot reported it."""
        rows = self.states.get(tick, {})
        live = self.live()
        if not live or not all(s in rows for s in live):
            return
        ref = min(live)
        for s, first in self.dropped.items():
            if tick >= first and s not in rows:
                # The real clock check compares each slot's elapsed real time since tick 0: keep the slot's own offset.
                offset = self.states[0][s]['real']-self.states[0][ref]['real'] if first > 0 else 0.0
                rows[s] = {'game': rows[ref]['game'], 'real': rows[ref]['real']+offset, 'digest': rows[ref]['digest'], 'blob': '',
                           'standin': True}

    def advance(self, now):
        out = []
        while not self.failed and not self.done:
            tick = self.released+1
            if tick > self.limit:
                break
            self.fill(tick)
            if len(self.states.get(tick, {})) != self.clients:
                break
            self.check(tick)
            live = [s for s in self.live() if s in self.peers]
            if self.failed or tick == self.limit:
                self.done = not self.failed
                return out+[(self.peers[s], self.packet('NGSTOP', s, tick)) for s in live]
            if tick == self.hold_tick and now-self.arrivals[tick] < self.hold_seconds:
                break
            self.released = tick
            self.released_at[tick] = now
            out += [(self.peers[s], self.packet('NGGO', s, permit)) for permit in self.unlocked(tick) for s in live]
        return out

    def poll(self, now):
        """Between datagrams: the clients the others wait for at the first unreleased tick are reported, then dropped."""
        if self.failed or self.done or self.released < 0:
            return []
        tick = self.released+1
        if tick > self.limit:
            return []
        rows = self.states.get(tick, {})
        live = self.live()
        missing = [s for s in live if s not in rows]
        if not missing or len(missing) == len(live):
            return []
        since = max(self.arrivals.get(tick, now), self.released_at.get(self.released, now))
        waited = now-since
        for s in missing:
            if waited >= self.stall_report and (s, tick) not in self.stall_seen:
                self.stall_seen.add((s, tick))
                at = self.wall_at()
                self.stalls.append({'slot': s, 'tick': tick, 'reported_ms': round(1000*waited, 1), 'at': at})
                self.notices.append(f'NATIVE_GATE STALL slot={s} tick={tick} waited_ms={1000*waited:.0f} at={at}')
        gone = [s for s in missing if (waited >= self.stall_drop and not self.busy_holds(s, tick, now, waited))
                or s in self.left]   # (left: NGLEAVE, no wait; busy: NGBUSY, a held wait)
        if not gone:
            return []
        out = []
        for s in gone:
            self.dropped[s] = tick
            at = self.wall_at()
            self.drops.append({'slot': s, 'tick': tick, 'waited_ms': round(1000*waited, 1), 'at': at})
            self.notices.append(f'NATIVE_GATE DROP slot={s} tick={tick} waited_ms={1000*waited:.0f} '
                                f'remaining={",".join(map(str, self.live()))} at={at}')
            if s in self.peers:
                out.append((self.peers[s], self.packet('NGDROP', s, tick)))
        return out+self.advance(now)

    def status(self, now):
        out = super().status(now)
        if self.stand_in:
            out['stand_in'] = list(self.stand_in)
        return out

    def summary(self, light=False):
        out = super().summary(light)
        out['drop'] = {'stall_report_ms': 1000*self.stall_report,
                       'stall_drop_ms': 1000*self.stall_drop if math.isfinite(self.stall_drop) else 0,
                       'stalls': self.stalls, 'drops': self.drops, **({'stand_in': list(self.stand_in)} if self.stand_in else {})}
        return out

class LinkDelay:
    """Test only (--latency-ms, --latency-jitter-ms, --latency-spike): the extra one-way delay of each datagram.

    Half the round trip each way, plus a uniform 0..jitter/2 per datagram and direction, plus half
    the spike's extra round trip while a spike lasts (every period seconds from the start, for its
    duration). With jitter datagrams may overtake each other, as on the internet.
    """
    def __init__(self, round_trip_ms=0.0, jitter_ms=0.0, spike=None, seed=None, start=0.0, loss=0.0, slots=None, slot_of=None,
                 loss_slots=None):
        self.half, self.jitter = round_trip_ms/2000.0, jitter_ms/2000.0
        # --latency-slot-ms: a round trip of its own per slot (an address the barrier has not tied to a slot yet: the default),
        # e.g. the relay on player 1's PC and player 2 far away (forwarding's live test).
        self.slot_half = {s: ms/2000.0 for s, ms in (slots or {}).items()}
        self.slot_of = slot_of
        self.spike, self.start = spike, start
        self.loss = loss                  # --latency-loss: each datagram and direction is lost with this probability
        self.slot_loss = dict(loss_slots or {})   # --latency-loss-slot: one of its own for these slots
        self.random = random.Random(seed)
        self.lost = 0

    def __bool__(self):
        return bool(self.half or self.jitter or self.spike or self.loss or self.slot_half or any(self.slot_loss.values()))

    def dropped(self, address=None):
        slot = self.slot_of(address) if self.slot_loss and self.slot_of and address is not None else None
        loss = self.slot_loss.get(slot, self.loss)
        if loss and self.random.random() < loss:
            self.lost += 1
            return True
        return False

    def __call__(self, now, address=None):
        slot = self.slot_of(address) if self.slot_half and self.slot_of and address is not None else None
        delay = self.slot_half.get(slot, self.half)+(self.random.uniform(0, self.jitter) if self.jitter else 0.0)
        if self.spike:
            period, duration, extra = self.spike
            if (now-self.start) % period < duration/1000.0:
                delay += extra/2000.0
        return delay


def is_permit(packet):
    """A permit datagram (NGGO, plain or sealed by --wire-crypto: then it is not copied, its nonce is single-use)."""
    return isinstance(packet, (bytes, bytearray)) and packet.startswith(b'NGGO|')


class RelayTiming:
    """The relay's own timing (10 Dec: a hand test froze for 1-15 s and the logs could not say whether the relay or a
    client held the steps). Every EVERY released ticks one row:

      NATIVE_GATE RELAY_TIMING tick=T ticks=N loop_gap_max_ms=G loop_gaps_slow=K recv_late_max_ms=R send_late_max_ms=S
                               release_wait_max_ms=W slow=0|1
        loop_gap: the longest time between two rounds of the relay's loop (a starved relay, one that waited on a write
                  or the PC paused it shows a long gap; idle without an emulated link a round waits up to 100 ms for a
                  datagram), loop_gaps_slow the rounds over SLOW_GAP_S;
        recv_late / send_late: with an emulated link (--latency-ms), how much later than due a datagram was taken in
                  or sent ('-' without one);
        release_wait: the longest time from the arrival of the report that completed a tick to its release (the
                  permits it unlocks leave in the same round, through the emulated link's delay if any);
        slow=1:   any of them over its SLOW_ limit: this window's step gaps were (also) the relay's. The launcher copies
                  those rows into its own log (play.log); the others stay in relay.log.
    A pure accumulator: the loop tells it its rounds, its delayed datagrams and the released ticks."""
    EVERY = 60
    SLOW_GAP_S = 0.25
    SLOW_LATE_S = 0.05
    SLOW_WAIT_S = 0.1

    def __init__(self, every=EVERY):
        self.every = every
        self.next = every
        self.last = None                      # the previous round's start
        self._clear()

    def _clear(self):
        self.gap = self.recv_late = self.send_late = self.wait = 0.0
        self.gaps_slow = self.ticks = 0

    def loop(self, now):
        if self.last is not None:
            gap = now - self.last
            self.gap = max(self.gap, gap)
            self.gaps_slow += gap >= self.SLOW_GAP_S
        self.last = now

    def received(self, due, now):
        self.recv_late = max(self.recv_late, now - due)

    def sent(self, due, now):
        self.send_late = max(self.send_late, now - due)

    def released(self, released_at, arrived):
        """One released tick: its release time and when each slot's report of it arrived (the relay's clock)."""
        self.ticks += 1
        if released_at is not None and arrived:
            self.wait = max(self.wait, released_at - max(arrived.values()))

    def row(self, tick, delayed):
        """The row once tick reached the next multiple of EVERY (then a new window starts), else None."""
        if tick < self.next:
            return None
        def ms(value):
            return f'{1000*value:.0f}' if delayed else '-'
        slow = (self.gap >= self.SLOW_GAP_S or self.wait >= self.SLOW_WAIT_S
                or delayed and max(self.recv_late, self.send_late) >= self.SLOW_LATE_S)
        out = (f'NATIVE_GATE RELAY_TIMING tick={tick} ticks={self.ticks} loop_gap_max_ms={1000*self.gap:.0f} '
               f'loop_gaps_slow={self.gaps_slow} recv_late_max_ms={ms(self.recv_late)} send_late_max_ms={ms(self.send_late)} '
               f'release_wait_max_ms={1000*self.wait:.0f} slow={int(slow)}')
        self.next = (tick//self.every+1)*self.every
        self._clear()
        return out


class Beat(threading.Thread):
    """Tests only (X4LS_RELAY_BEAT=1): a second thread of the relay that sleeps STEP_S and looks at the clock, over and over. When
    the loop stands and this thread went on, only the loop's own call was held (a write the disk kept waiting); when both were
    silent, the PC gave the whole process nothing (no processor, or its memory was fetched back from the disk)."""
    STEP_S = 0.005
    SILENT_S = 0.03

    def __init__(self):
        super().__init__(name='relay-beat', daemon=True)
        self.last, self.silent, self.over = time.perf_counter(), deque(maxlen=256), False

    def run(self):
        while not self.over:
            time.sleep(self.STEP_S)
            self.note(time.perf_counter())

    def note(self, now):
        if now-self.last >= self.SILENT_S:
            self.silent.append((self.last, now))
        self.last = now

    def silence(self, since, until):
        """The seconds between since and until in which this thread did not run (a silence that still lasts counts)."""
        spans = [*self.silent]
        if until-self.last >= self.SILENT_S:
            spans.append((self.last, until))
        return sum(max(0.0, min(b, until)-max(a, since)) for a, b in spans)


class StandWatch:
    """What the relay's loop did in a round of STAND_S and more (26 Dec: one round of a game on a busy PC lost 51 s in its
    first 3,000 steps to such stands, everybody waiting, and no row said what held the relay). Every round's own calls are
    timed by kind: the journal, the log (each printed row), the status file, the report, the looks at the control file, the sends;
    so is the time a wait for datagrams lasted beyond what was asked for, and the thread's own processor time.

      NATIVE_GATE RELAY STAND tick=T ms=G by=KIND journal=MS log=MS status=MS report=MS look=MS send=MS over=MS cpu=MS beat=MS|- at=UTC
        by: the kind that took at least half of it (work: the relay's own computing; over: it woke late from a wait), else pc:
        none of them, the PC gave the relay nothing. beat: how long the test's second thread was silent too ('-': not asked for).
        At most one a second: the row is written by the very loop it watches, and where a write takes 60 ms each row would
        be the next round's stand and bring the next row. A stand of a second and more always has its row.
      NATIVE_GATE RELAY WRITES tick=T stands=N/MS KIND=CALLS/SUM_MS/LONGEST_MS ... by=KIND:N/MS,...
        every ROW_TICKS released steps, all since the relay's start, the stands without a row too. aside=CALLS/SUM_MS/LONGEST_MS:
        the files FileHelper wrote beside the loop (status and report then count only what it took to hand them over)."""
    STAND_S = 0.06
    ROW_S = 1.0
    ROW_TICKS = 1200
    KINDS = ('journal', 'log', 'status', 'report', 'look', 'send')

    def __init__(self, beat=None, wall=time.time, cpu=time.thread_time, files=None):
        self.beat, self.wall, self.cpu, self.files = beat, wall, cpu, files
        self.last = self.last_cpu = None
        self.round = {}                                       # this round's seconds by kind
        self.idle = self.over = 0.0                           # ... of its wait: as asked, and beyond
        self.calls = {kind: [0, 0.0, 0.0] for kind in self.KINDS}
        self.stands = {}                                      # by -> [how many, seconds]
        self.next = self.ROW_TICKS
        self.told = None                                      # when the last STAND row went out

    def took(self, kind, seconds):
        self.round[kind] = self.round.get(kind, 0.0)+seconds
        calls = self.calls[kind]
        calls[0] += 1
        calls[1] += seconds
        calls[2] = max(calls[2], seconds)

    def timed(self, kind, call, *args, **kw):
        started = time.perf_counter()
        try:
            return call(*args, **kw)
        finally:
            self.took(kind, time.perf_counter()-started)

    def waited(self, asked, took):
        self.idle += min(asked, took)
        self.over += max(0.0, took-asked)

    def loop(self, now, tick):
        """A round begins: the row of the one before when it stood, else None."""
        cpu, row = self.cpu(), None
        if self.last is not None and now-self.last-self.idle >= self.STAND_S:
            row = self.stand(now-self.last-self.idle, now, cpu-self.last_cpu, tick)
            if self.told is not None and now-self.told < self.ROW_S:
                row = None
            else:
                self.told = now
        self.last, self.last_cpu = now, cpu
        self.idle = self.over = 0.0
        if self.round:
            self.round.clear()
        return row

    def stand(self, seconds, now, cpu, tick):
        parts = {**self.round, 'over': self.over, 'work': cpu}
        kind = max(parts, key=parts.get)
        by = kind if parts[kind] >= 0.5*seconds else 'pc'
        count = self.stands.setdefault(by, [0, 0.0])
        count[0] += 1
        count[1] += seconds
        beat = '-' if self.beat is None else f'{1000*self.beat.silence(self.last, now):.0f}'
        return (f'NATIVE_GATE RELAY STAND tick={tick} ms={1000*seconds:.0f} by={by} '
                + ' '.join(f'{kind}={1000*self.round.get(kind, 0.0):.0f}' for kind in self.KINDS)
                + f' over={1000*self.over:.0f} cpu={1000*cpu:.0f} beat={beat} at={wall_text(self.wall())}')

    def row(self, tick, last=False):
        if tick < self.next and not last:
            return None
        self.next = (tick//self.ROW_TICKS+1)*self.ROW_TICKS
        stands = ','.join(f'{by}:{n}/{1000*s:.0f}' for by, (n, s) in sorted(self.stands.items())) or '-'
        aside = ''
        if self.files is not None:
            n, s, most = self.files.calls
            aside = f' aside={n}/{1000*s:.0f}/{1000*most:.1f}'
        return (f'NATIVE_GATE RELAY WRITES tick={tick} stands={sum(n for n, _ in self.stands.values())}/'
                f'{1000*sum(s for _, s in self.stands.values()):.0f} '
                + ' '.join(f'{kind}={n}/{1000*s:.0f}/{1000*most:.1f}' for kind, (n, s, most) in self.calls.items())+aside
                + f' by={stands}')


class Traffic:
    """How much goes over each player's line, to and from the relay:

      NATIVE_GATE RELAY TRAFFIC tick=T s=SECONDS SLOT=IN_PACKETS/IN_BYTES/OUT_PACKETS/OUT_BYTES ... at=UTC
        every ROW_TICKS released steps and at the end, all since the relay's start; '-': addresses that are no player's now.
        The datagrams' contents alone (IPv4 and UDP add 28 bytes each). What a test loses on purpose (--latency-loss) counts:
        it was sent."""
    ROW_TICKS = 1200
    ADDRESSES = 64                                            # a stranger's packets must not fill the memory

    def __init__(self, now, wall=time.time):
        self.start, self.wall, self.by, self.next = now, wall, {}, self.ROW_TICKS

    def note(self, address, size, out):
        if address not in self.by and len(self.by) >= self.ADDRESSES:
            address = None
        row = self.by.setdefault(address, [0, 0, 0, 0])
        row[2 if out else 0] += 1
        row[3 if out else 1] += size

    def row(self, tick, peers, now, last=False):
        if tick < self.next and not last:
            return None
        self.next = (tick//self.ROW_TICKS+1)*self.ROW_TICKS
        slots, sums = {address: str(slot) for slot, address in peers.items()}, {}
        for address, row in self.by.items():
            total = sums.setdefault(slots.get(address, '-'), [0, 0, 0, 0])
            for k, value in enumerate(row):
                total[k] += value
        return (f'NATIVE_GATE RELAY TRAFFIC tick={tick} s={now-self.start:.1f} '
                + ''.join(f'{slot}={"/".join(map(str, row))} ' for slot, row in sorted(sums.items())) + f'at={wall_text(self.wall())}')


class Strangers:
    """Packets from addresses nobody named (--allow-from, --allow-file). The list holds the addresses a player's web calls came
    from; a line whose provider hands every new connection another public address of its pool sends the game's UDP from one more,
    and the relay threw all of it away without a word (27 Dec: a host's X4 waited a minute at step 0 and stopped).

    look(): such an address is known once it has shown two things. That it knows the session: a report of protocol 5 or a join
    request with this session's whole token and a slot of it. And that it is there: such a packet is not read further, it gets
    one ping (NGPING, never longer than the packet itself), and the answer with the ping's own number (NGPONG) comes from the
    same address and port. A player may write a stranger's address on a packet; the stranger gets NEW_ADDRESSES short pings a
    slot and minute at most, and no step of the game. A slot that reports from one address is not asked for at another. The
    launcher's word that its X4 lives is taken by its token (nothing is ever sent for it; AdaptiveBarrier.alive), its address
    stays unknown. Nothing else of a stranger is read or answered. Sealed sessions (--wire-crypto) and X4MP_ADMIT_BY_TOKEN=0:
    the list alone, as before.

      NATIVE_GATE RELAY ADMITTED slot=S by=token kind=K addresses=N at=UTC
      NATIVE_GATE RELAY UNKNOWN_ADDRESS packets=N addresses=M silent=K released=T at=UTC
        what was thrown away for its address, once FIRST_S after the first one and at the end (silent: of the addresses, those
        that knew the token and never answered). No address in either row."""
    NEW_ADDRESSES = 2                                         # asked a slot and minute
    ADDRESSES = 64                                            # a flood of addresses must not fill the memory
    ASK_S, ANSWER_S, FIRST_S = 0.2, 10.0, 5.0

    def __init__(self, token, clients, on=True, wall=time.time):
        self.token, self.slots, self.on, self.wall = token.encode('ascii'), {str(k).encode(): k for k in range(1, clients+1)}, on, wall
        self.asked = {}                                       # (IP, port) -> [slot, nonce, kind, first asked, last asked, packets]
        self.times = {}                                       # slot -> when a new address was asked for it
        self.admitted, self.packets, self.seen, self.silent, self.first, self.said, self.rows = 0, 0, set(), 0, None, False, []

    def look(self, data, address, now, peers):
        """(the packet for the barrier or None, a packet back to that address or None, the IP is known from now on)."""
        self.expire(now)
        part = data[:200].split(b'|', 5)
        kind, slot = part[0], self.slots.get(part[3]) if self.on and len(part) >= 5 else None
        if slot is None or not hmac.compare_digest(part[2], self.token):
            return self.threw(address, now)
        waits = self.asked.get(address)
        if kind == b'NGPONG' and part[1] == b'5' and len(part) == 6 and waits and waits[0] == slot and part[4] == b'%d' % waits[1]:
            del self.asked[address]
            self.admitted += 1
            self.rows.append(f'NATIVE_GATE RELAY ADMITTED slot={slot} by=token kind={waits[2]} addresses={self.admitted} '
                             f'at={wall_text(self.wall())}')
            return None, None, True
        if kind == b'NGALIVE' and part[1:2]+part[4:] == [b'5', b'1']:
            return data, None, False
        peer = peers.get(slot)
        if not (kind == b'NGSTATE' and part[1] == b'5' and (peer is None or peer[0] == address[0]) or kind == b'NGJOIN' and part[1] == b'1'):
            return self.threw(address, now)
        if waits is None or waits[0] != slot:
            times = self.times[slot] = [at for at in self.times.get(slot, ()) if now-at < 60]
            if len(times) >= self.NEW_ADDRESSES:
                return self.threw(address, now)
            times.append(now)
            waits = self.asked[address] = [slot, secrets.randbelow(1 << 31)+1, kind.decode(), now, float('-inf'), 0]
        waits[5] += 1
        ping = b'NGPING|5|%s|%d|%d' % (self.token, slot, waits[1])
        if now-waits[4] < self.ASK_S or len(ping) > len(data):
            return None, None, False
        waits[4] = now
        return None, ping, False

    def threw(self, address, now, packets=1):
        self.packets += packets
        if self.first is None:
            self.first = now
        if len(self.seen) < self.ADDRESSES:
            self.seen.add(address[0])
        return None, None, False

    def expire(self, now, last=False):
        """An address that knew the token and never answered: what it sent was thrown away."""
        for address, waits in [(a, w) for a, w in self.asked.items() if last or now-w[3] >= self.ANSWER_S]:
            del self.asked[address]
            self.silent += 1
            self.threw(address, now, waits[5])

    def count(self):
        return {'packets': self.packets+sum(w[5] for w in self.asked.values()), 'addresses': len(self.seen),
                'silent': self.silent, 'admitted': self.admitted}

    def take_rows(self, now, released, last=False):
        if self.asked:
            self.expire(now, last)
        rows, self.rows = self.rows, []
        if self.packets and (last or not self.said and now-self.first >= self.FIRST_S):
            self.said = True
            rows.append(f'NATIVE_GATE RELAY UNKNOWN_ADDRESS packets={self.packets} addresses={len(self.seen)} silent={self.silent} '
                        f'released={released} at={wall_text(self.wall())}')
        return rows


class PaceWatch:
    """Who held the steps (docs/NETPLAY.md "Hitches"). Fed each released tick in order (its release time and when each
    slot's report of it arrived, the relay's clock), it notes:

      NATIVE_GATE HITCH tick=T gap_ms=G kind=K held_by=S late=1:+3280,2:+3140,3:+3160
        a release HITCH_S or more after the one before. late: each slot's report after that earlier release (ms);
        held_by: the slots late by most of the gap, latest first.
        kind relay:  the relay itself was busy then (a report write it timed, or the late reports read within a few ms
                     of each other after the gap: queued behind the relay's loop);
             every:  every slot came late by most of the gap: every PC paused at the same tick (a save: the periodic one,
                     a milestone's, a player's);
             slot:   the slot(s) in held_by came late, the others on time: that PC (its X4's step, its link);
             drop:   released without the slot(s) in held_by, which stopped answering (--stall-drop-ms);
             hold:   no slot was late: the relay held the release (the start hold).
      NATIVE_GATE PACE ticks=N steps_per_s=R p50_ms= p90_ms= p99_ms= max_ms= slips=A/B held=1:MS/N,2:MS/N
        every PACE_S: the steps released, their intervals, slips (intervals over 50 and 100 ms) and per slot the time
        the releases waited for its report after every other one (MS) in N releases.

    A slow PC shows as held time growing for its slot; a hitch names its kind. Notices are text rows only.
    shares() is the same held time over the last SHARE_S, for the players' own panel (NGSYNC's held field)."""
    SHARE_S = 5.0
    HITCH_S = 0.5
    PACE_S = 60.0
    EVERY_SHARE = 0.6        # 'every': each slot at least this share of the gap late
    TOGETHER_S = 0.005       # 'relay' without a timed busy span: every report within this of each other after the gap

    def __init__(self, tick_hz, hitch_s=HITCH_S, pace_s=PACE_S, keep=False):
        self.step_s = 1/tick_hz
        self.hitch_s, self.pace_s = hitch_s, pace_s
        self.last = None                      # (tick, release time) of the last tick fed
        self.busy = []                        # the relay's own busy spans (start, end), newest last
        self.window = None
        self.notices = []
        self.hitches = 0
        self.records = [] if keep else None   # keep: each HITCH and PACE as a dict too (tools/dev/relay_hitches.py)
        self.slots = set()                    # the slots whose reports the last tick had
        self.recent = deque()                 # (release time, slot, seconds held) of the last SHARE_S
        self.began = None

    def note_busy(self, start, end):
        """The relay's loop did something slow from start to end (its clock): a hitch then is the relay's."""
        self.busy = [span for span in self.busy if span[1] > end - 4*self.pace_s][-16:] + [(start, end)]

    def _relay_busy(self, since, until):
        return sum(max(0.0, min(b, until) - max(a, since)) for a, b in self.busy)

    def feed(self, tick, released, arrived):
        if released is None:
            return
        if self.began is None:
            self.began = released
        if self.window is None:
            self.window = {'start': released, 'first': tick, 'gaps': [], 'held': {}, 'holds': {}}
        if self.last is not None and tick == self.last[0]+1:
            before = self.last[1]
            gap = released - before
            self.window['gaps'].append(gap)
            order = sorted(arrived.items(), key=lambda kv: kv[1])
            if len(order) >= 2 and gap > 1.2*self.step_s and order[-1][1] > before:
                slot, at = order[-1]
                held = at - max(order[-2][1], before)
                self.window['held'][slot] = self.window['held'].get(slot, 0.0) + held
                self.window['holds'][slot] = self.window['holds'].get(slot, 0) + 1
                self.recent.append((released, slot, held))
            if gap >= self.hitch_s and order:
                self.hitch(tick, gap, before, order, sorted(self.slots - set(arrived)))
        self.slots = set(arrived)
        self.last = (tick, released)
        while self.recent and self.recent[0][0] < released - self.SHARE_S:
            self.recent.popleft()
        if released - self.window['start'] >= self.pace_s:
            self.pace(released)

    def shares(self, now, arrived=()):
        """{slot: permille} of the last SHARE_S the game waited for that slot's report after every other one's. arrived:
        the slots whose report of the next step is in: while that step is late, the others among the players hold it
        (not when none has come: every PC pauses, or the relay itself)."""
        if self.last is None:
            return {}
        held = dict.fromkeys(self.slots, 0.0)
        for at, slot, seconds in self.recent:
            if at >= now - self.SHARE_S:
                held[slot] = held.get(slot, 0.0) + seconds
        late = now - self.last[1]
        missing = self.slots - set(arrived)
        if late > 1.2*self.step_s and missing and missing != self.slots:
            for slot in missing:
                held[slot] += late
        span = max(self.step_s, min(self.SHARE_S, now - self.began))
        return {slot: min(1000, int(round(1000*seconds/span))) for slot, seconds in held.items()}

    def hitch(self, tick, gap, before, order, gone=()):
        late = {slot: at - before for slot, at in order}
        held = [slot for slot, value in late.items() if value >= self.EVERY_SHARE*gap]
        arrived = dict(order)
        # Two PCs do not finish a stall within a few ms of each other: reports read together were queued behind the relay.
        together = len(held) >= 2 and max(arrived[s] for s in held) - min(arrived[s] for s in held) <= self.TOGETHER_S
        if gone:
            kind, held = 'drop', list(gone)   # released without them (--stall-drop-ms): they had stopped answering
            late.update({slot: gap for slot in gone})
        elif self._relay_busy(before, before+gap) >= 0.5*gap or together:
            kind = 'relay'
        elif not held:
            kind = 'hold'        # every report was in well before the release: the relay held it (the start hold)
        elif len(held) == len(order) and len(order) >= 2:
            kind = 'every'
        else:
            kind = 'slot'
        held_by = sorted(held, key=lambda s: -late[s])
        self.hitches += 1
        self.notices.append(f'NATIVE_GATE HITCH tick={tick} gap_ms={1000*gap:.0f} kind={kind} '
                            f'held_by={",".join(str(slot) for slot in held_by) or "-"} late='
                            + ','.join(f'{slot}:{1000*value:+.0f}' for slot, value in sorted(late.items())))
        if self.records is not None:
            self.records.append({'what': 'hitch', 'tick': tick, 'at': before, 'gap_ms': round(1000*gap), 'kind': kind,
                                 'held_by': held_by, 'late_ms': {slot: round(1000*value) for slot, value in late.items()}})

    def pace(self, now):
        window, self.window = self.window, None
        gaps = sorted(window['gaps'])
        if not gaps:
            return
        def q(share):
            return 1000*gaps[min(len(gaps)-1, int(share*len(gaps)))]
        seconds = max(now - window['start'], 1e-9)
        held = ','.join(f'{slot}:{1000*window["held"][slot]:.0f}/{window["holds"][slot]}' for slot in sorted(window['held']))
        if self.records is not None:
            self.records.append({'what': 'pace', 'tick': window['first'], 'at': window['start'], 'ticks': len(gaps),
                                 'steps_per_s': round(len(gaps)/seconds, 2), 'p50_ms': round(q(.5), 1),
                                 'p99_ms': round(q(.99), 1), 'max_ms': round(1000*gaps[-1]),
                                 'slips': [sum(1 for g in gaps if g > .05), sum(1 for g in gaps if g > .1)],
                                 'held_ms': {slot: round(1000*value) for slot, value in window['held'].items()}})
        self.notices.append(f'NATIVE_GATE PACE ticks={len(gaps)} from={window["first"]} steps_per_s={len(gaps)/seconds:.1f} '
                            f'p50_ms={q(.5):.1f} p90_ms={q(.9):.1f} p99_ms={q(.99):.1f} max_ms={1000*gaps[-1]:.0f} '
                            f'slips={sum(1 for g in gaps if g > .05)}/{sum(1 for g in gaps if g > .1)} held={held or "-"}')

    def flush(self):
        """The PACE row of the last, shorter window (the end of the game)."""
        if self.window is not None and self.last is not None:
            self.pace(self.last[1])

    def take_notices(self):
        notices, self.notices = self.notices, []
        return notices


def parse_spike(text):
    """PERIOD_S,DURATION_MS,EXTRA_MS (e.g. 20,2000,300: every 20 s, for 2 s, 300 ms more round trip)."""
    period, duration, extra = (float(v) for v in text.split(','))
    if not (1 <= period <= 3600 and 0 < duration < period*1000 and 0 < extra <= 5000):
        raise ValueError('spike outside 1..3600 s, 0..period, 0..5000 ms')
    return period, duration, extra


def write_checkpoint(path, text):
    """One checkpoint file, written beside and swapped in: None, or the error that kept it from it.
    On Windows a reader of the old file (an indexer, a scanner, a tool) makes the replace fail for a moment, and p4-L lost
    its relay to that at tick 1164. A session must not end for a checkpoint: the next one tries again."""
    temporary = path.with_suffix('.tmp')
    try:
        temporary.write_text(text, encoding='utf-8')
        temporary.replace(path)
    except OSError as error:
        return error
    return None


def atomic_write(path, text):
    error = write_checkpoint(path, text)
    if error is not None:
        print(f'NATIVE_GATE checkpoint not written: {error}', flush=True)
    return error is None


class FileHelper(threading.Thread):
    """The checkpoints a running game rewrites over and over (the status file once a second, the journaled run's light report)
    are written by this thread, not by the relay's loop: Windows holds such a write or its swap for up to 3.5 s now and then
    (a scanner, a busy disk), and as long as the loop did it itself every player's game stood still with it (28 Dec: 84 stands
    in 1.1 million steps of test games, 13 of them over a second). Only the newest text of a file counts: one that comes while
    the last is still being written takes the place of any that waits.

    now() is for what must be on the disk before the loop goes on (the end of a game): the loop writes it itself, and waits only
    for a write of the same file that is under way, so an older text never lands on a newer one. hand() and now() are the
    loop's alone. The thread prints nothing: its errors are the loop's rows (take_errors)."""
    CLOSE_S = 5.0

    def __init__(self, write=write_checkpoint):
        super().__init__(name='relay-files', daemon=True)
        self.write = write
        self.wake = threading.Condition()
        self.waiting = {}                 # path -> (text, seconds a test holds the write)
        self.writing = None               # the path this thread writes just now
        self.over = False
        self.errors = deque(maxlen=16)
        self.calls = [0, 0.0, 0.0]        # writes, seconds, the longest

    def hand(self, path, text, held=0.0):
        with self.wake:
            self.waiting[path] = (text, held)
            self.wake.notify_all()

    def now(self, path, text, held=0.0):
        with self.wake:
            self.waiting.pop(path, None)
            while self.writing == path:
                self.wake.wait()
        error = self.put(path, text, held)
        if error is not None:
            self.errors.append(error)
        return error is None

    def put(self, path, text, held):
        started = time.perf_counter()
        if held:
            time.sleep(held)
        try:
            return self.write(path, text)
        except Exception as error:   # noqa: BLE001 - a checkpoint's fault: told, the next one tries again
            return error
        finally:
            took = time.perf_counter()-started
            self.calls[0] += 1
            self.calls[1] += took
            self.calls[2] = max(self.calls[2], took)

    def run(self):
        while True:
            with self.wake:
                while not self.waiting and not self.over:
                    self.wake.wait()
                if not self.waiting:
                    return
                path = self.writing = next(iter(self.waiting))
                text, held = self.waiting.pop(path)
            error = self.put(path, text, held)
            if error is not None:
                self.errors.append(error)
            with self.wake:
                self.writing = None
                self.wake.notify_all()

    def take_errors(self):
        out = []
        while self.errors:
            out.append(f'NATIVE_GATE checkpoint not written: {self.errors.popleft()}')
        return out

    def close(self):
        """What still waits is written, then the thread ends; a disk that holds it longer than CLOSE_S keeps nobody."""
        with self.wake:
            self.over = True
            self.wake.notify_all()
        if self.is_alive():
            self.join(self.CLOSE_S)


class HeldWrites:
    """Tests only (X4LS_TEST_FILE_HOLD=MS:STEPS): the status file's write is held for MS, the first one after every STEPS
    released steps, as a scanner or a busy disk does it, wherever that write is done (FileHelper or the loop)."""
    def __init__(self, text):
        self.seconds, self.steps, self.next = 0.0, 0, 0
        if text:
            ms, _, steps = text.partition(':')
            self.seconds, self.steps = int(ms)/1000, int(steps or 500)
            if not (0 < self.seconds <= 10 and self.steps > 0):
                raise ValueError('X4LS_TEST_FILE_HOLD outside 1..10000 ms, 1.. steps')
            self.next = self.steps

    def due(self, tick):
        if not self.seconds or tick < self.next:
            return 0.0
        self.next = (tick//self.steps+1)*self.steps
        print(f'NATIVE_GATE RELAY FILE_HOLD test ms={1000*self.seconds:.0f} tick={tick}', flush=True)
        return self.seconds


def never_dont_fragment(sock):
    """Linux: the relay's datagrams are sent without the don't-fragment bit (IP_PMTUDISC_DONT). A permit carries every
    player's input blob of one tick, and with three or more full blobs it passes 1200 bytes (docs/NETPLAY.md, "Datagram
    sizes"). With Linux's default the first such permit on a smaller path (a VPN, a tunnel, VLAN tags) is lost until an
    ICMP message teaches the path MTU, and a path that filters those ICMP messages loses every one; without DF the kernel
    fragments it at once, as Windows always does. No effect elsewhere. True when set."""
    setter = getattr(sock, 'setsockopt', None)   # the tests' stand-in sockets have none
    if not sys.platform.startswith('linux') or setter is None:
        return False
    try:
        setter(socket.IPPROTO_IP, getattr(socket, 'IP_MTU_DISCOVER', 10), getattr(socket, 'IP_PMTUDISC_DONT', 0))
    except OSError:
        return False
    return True


def room_for_a_long_step(sock):
    """A player's datagrams of a long step come in one go (native_gate_bulk_lane.py), and Windows has room for 64 KB unless it
    is asked for more. What is lost all the same is asked for again. True when set."""
    setter = getattr(sock, 'setsockopt', None)   # the tests' stand-in sockets have none
    if setter is None:
        return False
    try:
        setter(socket.SOL_SOCKET, socket.SO_RCVBUF, 1 << 20)
    except OSError:
        return False
    return True


# A send the operating system refuses for a moment: Windows WSAENOBUFS 10055 (no buffer space / a queue full: it ended
# the relay of a 3-player game on 13 Dec at tick 60160), WSAEWOULDBLOCK 10035; Linux ENOBUFS / EAGAIN. Retried a few
# times a millisecond apart; any other refused send is counted and dropped. Never fatal: the relay serves the others.
SEND_TRANSIENT = frozenset({10055, 10035, 105, 11, 35, 55})   # WSAENOBUFS, WSAEWOULDBLOCK, ENOBUFS/EAGAIN (Linux, macOS)
SEND_RETRIES = 3
SEND_RETRY_S = 0.001


class SendGuard:
    """sendto that cannot end the relay. A refused datagram is retried briefly (only the first of a burst: later ones to
    the same destination go once, so a refusing link never stalls the loop for the others) and then dropped; one
    SEND_REFUSED row when a destination's burst begins and one when it ends (n = datagrams lost), no address in either.
    A reset (WSAECONNRESET on UDP: a departed peer's ICMP) stays silent, as before."""

    def __init__(self, sock, slot_of=lambda dest: None, sleep=time.sleep, out=print):
        self.sock, self.slot_of, self.sleep, self.out = sock, slot_of, sleep, out
        self.refused = 0          # datagrams lost in total
        self.burst = {}           # dest -> [datagrams lost in its current burst, last error code]

    @staticmethod
    def code(error):
        return getattr(error, 'winerror', None) or error.errno or 0

    def send(self, packet, dest, tick=0):
        tries = 1 if dest in self.burst else 1+SEND_RETRIES
        for attempt in range(tries):
            try:
                self.sock.sendto(packet, dest)
            except ConnectionResetError:
                return False
            except OSError as error:
                code = self.code(error)
                if code in SEND_TRANSIENT and attempt+1 < tries:
                    self.sleep(SEND_RETRY_S)
                    continue
                self.refused += 1
                if dest not in self.burst:
                    self.burst[dest] = [0, code]
                    self.out(f'NATIVE_GATE RELAY SEND_REFUSED err={code} dest={self.slot_of(dest)} n=1 tick={tick} '
                             f'burst=begin', flush=True)
                self.burst[dest][0] += 1
                self.burst[dest][1] = code
                return False
            else:
                lost = self.burst.pop(dest, None)
                if lost:
                    self.out(f'NATIVE_GATE RELAY SEND_REFUSED err={lost[1]} dest={self.slot_of(dest)} n={lost[0]} '
                             f'tick={tick} burst=end', flush=True)
                return True
        return False


# recvfrom's transient refusals besides a reset (handled where it is read): no buffer space, and the network's ICMP
# answers to an earlier send (WSAENETRESET 10052, WSAENETUNREACH 10051, WSAEHOSTUNREACH 10065; ENETRESET, ENETUNREACH,
# EHOSTUNREACH, ECONNREFUSED on Linux and macOS).
RECV_TRANSIENT = SEND_TRANSIENT | frozenset({10052, 10051, 10065, 102, 101, 113, 111, 52, 51, 65, 61})


class RecvGuard:
    """recvfrom's transient refusals: counted, one RECV_REFUSED row when a burst begins and one when it ends; the loop goes
    on. Any other error (a closed socket, a refused permission) still ends the relay: it cannot serve anyone."""

    def __init__(self, out=print):
        self.out, self.refused, self.burst = out, 0, None

    def failed(self, error, tick=0):
        """True when the error ends the relay."""
        code = SendGuard.code(error)
        if code not in RECV_TRANSIENT:
            return True
        self.refused += 1
        if self.burst is None:
            self.burst = [0, code]
            self.out(f'NATIVE_GATE RELAY RECV_REFUSED err={code} n=1 tick={tick} burst=begin', flush=True)
        self.burst[0] += 1
        self.burst[1] = code
        return False

    def ok(self, tick=0):
        if self.burst is not None:
            n, code = self.burst
            self.burst = None
            self.out(f'NATIVE_GATE RELAY RECV_REFUSED err={code} n={n} tick={tick} burst=end', flush=True)


class PacketErrors:
    """The last-resort guard of one datagram's handling: an exception a datagram meets inside the barrier (a fault of ours)
    drops that datagram, not the relay: the first of each kind is printed with its traceback, then every 100th as a count.
    The client resends an unanswered report, so a fault that repeats is visible as its count."""

    def __init__(self, out=print):
        self.out, self.seen = out, {}

    def note(self, error, tick=0):
        frame = traceback.extract_tb(error.__traceback__)[-1] if error.__traceback__ else None
        key = (type(error).__name__, frame and frame.lineno)
        n = self.seen[key] = self.seen.get(key, 0)+1
        if n == 1:
            text = ''.join(traceback.format_exception(type(error), error, error.__traceback__)).rstrip()
            self.out(f'NATIVE_GATE RELAY PACKET_ERROR kind={key[0]} line={key[1]} tick={tick} n=1 (datagram dropped)\n{text}',
                     flush=True)
        elif n % 100 == 0:
            self.out(f'NATIVE_GATE RELAY PACKET_ERROR kind={key[0]} line={key[1]} tick={tick} n={n}', flush=True)


class SafeOut:
    """The relay's stdout (its log file): a refused write (a full disk, a closed pipe) loses that row, not the relay."""

    def __init__(self, stream):
        self.stream, self.lost = stream, 0
        self.took = None   # StandWatch.took: a row goes to the disk at its flush

    def write(self, text):
        try:
            return self.stream.write(text)
        except (OSError, ValueError):
            self.lost += 1
            return len(text)

    def flush(self):
        started = time.perf_counter()
        try:
            self.stream.flush()
        except (OSError, ValueError):
            self.lost += 1
        if self.took:
            self.took('log', time.perf_counter()-started)

    def __getattr__(self, name):
        return getattr(self.stream, name)


def everyone_left(barrier):
    """Every client still in the session said it left (NGLEAVE)."""
    here = [s for s in barrier.peers if s not in (getattr(barrier, 'dropped', None) or {})]
    return bool(here) and all(s in barrier.left for s in here)


# --sessions: the control file's lines already acted on carry over to the next session (its 'resync' words are the old
# session's: read again, they would end the new one at once).
CONTROL_DONE = [0]


def next_session(argv, index):
    """--sessions: the arguments of session index+1 (its own report and journal)."""
    out = list(argv)
    if '--session-index' in out:
        at = out.index('--session-index')
        del out[at:at+2]
    for option in ('--report', '--input-journal'):
        if option in out:
            path = Path(out[out.index(option)+1])
            stem = path.stem[:-len(f'-{index}')] if index > 1 else path.stem
            out[out.index(option)+1] = str(path.with_name(f'{stem}-{index+1}{path.suffix}'))
    return out+['--session-index', str(index+1)]


def main():
    if sys.stdout is not None and not isinstance(sys.stdout, SafeOut):
        sys.stdout = SafeOut(sys.stdout)
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('--bind', default='127.0.0.1')
    p.add_argument('--allow-from', default='', metavar='IP[,IP...]',
                   help='required for a non-loopback --bind: only datagrams from these IPv4 source addresses are read')
    p.add_argument('--allow-file', type=Path, metavar='FILE',
                   help='with --allow-from: more allowed source addresses, one per line, read again whenever the file changes '
                        '(x4ls serve adds the address of a player who joins the running game)')
    p.add_argument('--port', type=int, required=True)
    p.add_argument('--token', required=True)
    p.add_argument('--ticks', type=int, default=120)
    p.add_argument('--hold-tick', type=int, default=10)
    p.add_argument('--hold-seconds', type=float, default=3)
    p.add_argument('--report', type=Path, required=True)
    p.add_argument('--relative-real', action='store_true')
    p.add_argument('--live-inputs', action='store_true', help='accept local per-client tactical input queues')
    p.add_argument('--observe', action='store_true', help='census: record state mismatches and keep running to --ticks')
    p.add_argument('--sync-status', action='store_true',
                   help='once a second every client gets NGSYNC|1 (the last compared tick, the mismatches, the digests, the '
                        'round trips): the in-session sync view, presentation only (not with --wire-crypto)')
    p.add_argument('--sessions', type=int, default=0, metavar='N',
                   help='test only (a second session in the same X4): when every client has left (NGLEAVE), serve a new session on the same '
                        'port, N in all, then end. The report and the journal of session k get -k before their suffix')
    p.add_argument('--session-index', type=int, default=1, help=argparse.SUPPRESS)
    p.add_argument('--keep-going', action='store_true',
                   help='play sessions (x4ls play): --observe, and a timestep or clock split is a CLOCK_SPLIT notice and a '
                        'clock_splits row instead of the end of the session')
    p.add_argument('--clients', type=int, default=2, help='full-simulation clients 2..8 (more than 2 needs protocol 1 or 3)')
    p.add_argument('--lookahead', type=int, default=0, metavar='K',
                   help='protocol 4: release the permit for tick T once every client reported tick T-1-K (0..8; '
                        '0 keeps protocols 1-3). Input delays must cover it: pilot >= K+2, orders >= K+1')
    p.add_argument('--peer-window', type=int, default=None, metavar='M',
                   help='peer links extension 1 (default off): accept reports up to M ticks past the newest permit and, once '
                        'every client opted in, give each client the peer socket addresses of all (players then learn each '
                        "other's IP addresses). Needs --lookahead K >= 1 and K+M <= 8")
    p.add_argument('--tick-hz', type=int, default=60, metavar='20..120',
                   help="the clients' native_gate_tick_hz; the timestep and relative-real checks use 1/hz (20..120)")
    rate = p.add_argument_group('dynamic step rate (tools/dev/native_gate_tick_rate.py, src/native/engine/core/tick_rate.h)')
    rate.add_argument('--tick-dynamic', default='', metavar='MIN:MAX',
                      help="the step rate follows the slowest client's load within MIN..MAX Hz (--tick-hz is the start rate); "
                           'protocols 4 and 5, not with --peer-window, --live-inputs or --wire-crypto (default off)')
    rate.add_argument('--tick-dynamic-busy', default='', metavar='KEEP:UP',
                      help='shares of a step the slowest client may be busy, its extra frames included: the rate falls above KEEP, '
                           'and rises to one that stays within UP (default 0.98:0.95; lower values are a test knob)')
    rate.add_argument('--tick-dynamic-settle', default='', metavar='DOWN:UP:S',
                      help='policy intervals (0.5 s) in a row before a step down and a step up, and seconds after a change (default 2:6:1)')
    rate.add_argument('--tick-dynamic-frames', type=float, default=None, metavar='F',
                      help='the extra drawn frames the rate keeps room for, scaled (1: the old reserve, 0.5 half, 0: none, the '
                           "steps alone); at run time the control line 'rate frames F' (default 0: the reserve goes to the steps)")
    rate.add_argument('--tick-dynamic-gentle', nargs='?', const=1, type=int, choices=(0, 1),
                      help='a step down goes to the highest rate that fits at KEEP, and a step up taken back doubles the wait to '
                           "go up only to 20 s. Use 0 to disable or 'rate gentle 0' during play (default 1)")
    rate.add_argument('--tick-floor', type=int, default=25, metavar='HZ',
                      help='with --tick-dynamic: no rate below HZ unless the session cannot make it (a PC busy over 39 ms a step, or '
                           'the session behind, for 3 s); then MIN for 60 s at least (default 25; 0: off, the floor is MIN)')
    rate.add_argument('--tick-dynamic-plan', type=int, default=0, metavar='HZ',
                      help='protocol 5: the step rate the input delay is planned for (default: the start rate, at least 25)')
    p.add_argument('--input-journal', type=Path, metavar='FILE',
                   help='append every released tick (its reports: digests, clocks, inputs) as one JSON line, flushed before '
                        'its permits leave. The full --report is then written every 60 s and at the end instead of before each '
                        'release that carries inputs: that rewrite grows with the run (7 ms at 600 ticks, about 1 ms more per '
                        '100 ticks) and every pilot record is an input')
    p.add_argument('--journal-mb', type=int, metavar='MB',
                   help=f'the most room the input journal takes on the disk, in megabytes (InputJournal); 0: one '
                        f'file without a limit. Default: {JOURNAL_MB} with --keep-going, else 0')
    p.add_argument('--latency-ms', type=float, default=0, metavar='MS',
                   help='test only: an added round trip for every client (half before a datagram is read, half before a '
                        'reply leaves), to try internet latency with all clients on one PC; 0 (default) adds nothing')
    p.add_argument('--latency-jitter-ms', type=float, default=0, metavar='MS',
                   help='test only, with or without --latency-ms: every datagram waits a further uniform 0..MS/2 in each '
                        'direction (datagrams may then overtake each other)')
    p.add_argument('--latency-loss', type=float, default=0, metavar='PCT',
                   help='test only: every datagram is lost with this probability in percent, each direction (0..50)')
    p.add_argument('--permit-copies', type=int, default=1, metavar='N',
                   help='every permit is sent N times (1..4; default 1): a lost permit costs nothing while one copy arrives '
                   '(the clients drop the duplicates)')
    p.add_argument('--permit-part-bytes', type=int, default=None, metavar='BYTES',
                   help='with --adaptive: a permit larger than this goes in parts to every client that can join them (default 1200; '
                        '0: always whole, as X4MP_PERMIT_PARTS=0 in the environment; test only: a small number, then nearly every '
                        'permit is a part of its own)')
    p.add_argument('--drop-over', type=int, default=0, metavar='BYTES',
                   help='test only: every datagram to a client larger than this is lost, as on a path that drops fragments (1472)')
    p.add_argument('--latency-spike', type=str, default='', metavar='PERIOD_S,DURATION_MS,EXTRA_MS',
                   help='test only: every PERIOD_S seconds from the start, for DURATION_MS, the round trip grows by EXTRA_MS')
    p.add_argument('--latency-seed', type=int, default=None, help='test only: seed of the jitter draws')
    p.add_argument('--latency-loss-slot', type=str, default='', metavar='S=PCT[,S=PCT]',
                   help='test only: a loss of their own for these slots instead of --latency-loss (e.g. 3=10: one bad line among good ones)')
    p.add_argument('--latency-slot-ms', type=str, default='', metavar='S=MS[,S=MS]',
                   help='test only: an emulated round trip of their own for these slots instead of --latency-ms (e.g. 1=0,2=200: the relay on '
                   'the PC of player 1, player 2 far away)')
    adaptive = p.add_argument_group('protocol 5 (adaptive window, tools/dev/native_gate_adaptive.py)')
    adaptive.add_argument('--adaptive', action='store_true',
                          help='measure every client round trip at tick 0 and choose the window k (1..--lookahead) and the pilot '
                               'delay (k+2+headroom) from it; clients need native_gate_lookahead = "adaptive"')
    adaptive.add_argument('--adaptive-min', type=int, default=1, metavar='K', help='smallest window the relay chooses (default 1)')
    adaptive.add_argument('--adaptive-target-hz', type=float, default=None, metavar='HZ',
                          help='step rate the window should reach (default --tick-hz)')
    adaptive.add_argument('--adaptive-margin-ms', type=float, default=10, metavar='MS',
                          help='added to the slowest p90 round trip before the window is chosen (default 10)')
    adaptive.add_argument('--adaptive-samples', type=int, default=8, metavar='N', help='round trips per client before the plan (default 8)')
    adaptive.add_argument('--adaptive-measure-seconds', type=float, default=5, metavar='S',
                          help='longest wait for the samples after the last tick 0 report; fewer than 2 then stop (default 5)')
    adaptive.add_argument('--adaptive-headroom', type=int, default=0, metavar='H',
                          help='pilot delay = k+2+H: lets session changes raise k by up to H with pilot records (default 0)')
    adaptive.add_argument('--adaptive-slack', type=int, default=0, metavar='S',
                          help='pilot delay ticks added to the plan when it needs more than --adaptive-min (an internet '
                          'link): room for --adaptive-changes to raise k (default 0)')
    adaptive.add_argument('--adaptive-pilot-max', type=int, default=30, metavar='P',
                          help='the plan\'s pilot delay at most P (never below k+2; default 30)')
    adaptive.add_argument('--adaptive-early', action='store_true',
                          help='pilot delay k+1 instead of k+2 when every client applies its inputs in the step they arrive in '
                          '(native_gate_pilot_early)')
    adaptive.add_argument('--adaptive-delay', action='store_true',
                          help='the input delay follows the step rate and the round trips, once every client said it can (needs '
                               '--adaptive-early; src/native/engine/players/input/pilot_early.h)')
    adaptive.add_argument('--adaptive-delay-pace-loss', type=float, default=0.04, metavar='F',
                          help='with --adaptive-delay: one step less input delay than the p90 path needs when the median path '
                               'still lets the steps run at the rate within this share of it (later inputs wait, never a desync; '
                               'default 0.04; below 0: off, the delay always covers the p90 path)')
    adaptive.add_argument('--adaptive-raise-settle', type=int, default=1, metavar='N',
                          help='with --adaptive-changes: raise k only after N policy intervals in a row wanted it (default 1)')
    adaptive.add_argument('--adaptive-changes', action='store_true',
                          help='also change the window during the session (raise it when round trips grow)')
    adaptive.add_argument('--adaptive-decrease', action='store_true',
                          help='with --adaptive-changes: also lower it again (quiet ticks; refused by clients with pilot records)')
    adaptive.add_argument('--adaptive-interval', type=float, default=2, metavar='S', help='session policy interval (default 2)')
    adaptive.add_argument('--replay-journal', type=Path, metavar='FILE',
                          help='test only: serve every slot from this recorded input journal (native-inputs.jsonl of a protocol 5 '
                               'session, run again from its start; X4 needs X4LAN_REPLAY_INPUTS=1) and compare the digests with it')
    adaptive.add_argument('--replay-absent', default='', metavar='K[,K...]',
                          help='with --replay-journal: slots no client plays (served from the journal, never awaited); a slot the '
                               'recorded game stood in for is --stand-in instead (the drop mask from tick 0, as live)')
    adaptive.add_argument('--replay-log', type=Path, metavar='FILE',
                          help="with --replay-journal: the recorded game's relay.log, for its step rates and input delays (a game at "
                               'the automatic step rate), its stand-ins (checked against --stand-in) and its later drops (made '
                               'again at their recorded ticks)')
    adaptive.add_argument('--replay-plan', default='', metavar='K:PILOT',
                          help="with --replay-journal: the recorded plan (the relay log's PLAN k and pilot_delay)")
    adaptive.add_argument('--replay-live-ids', action='store_true',
                          help="test only: replay the journal with the current clients' runtime ID recycling cells")
    adaptive.add_argument('--adaptive-forward-window', type=int, default=32, metavar='W',
                          help='with --adaptive-forward: how many steps a client may run past the newest confirmed one, k included '
                               '(8..16, default 16; a client of an older release keeps the session at 8)')
    adaptive.add_argument('--adaptive-forward', action='store_true',
                          help='forward the proposal of every report to the other clients at once (NGFWD): clients run up to W-k ticks '
                          'past their permits on them, and the plan covers the slowest pair of players instead of the round '
                          'trip of each (docs/LOCKSTEP-NSLOT-WIRE.txt FORWARDING); no --adaptive-changes with it')
    adaptive.add_argument('--bulk-lane', action='store_true',
                          help='the bulk lane (native_gate_bulk_lane.py, core/net/bulk_lane.h): big player data such as a station '
                          "plan's build batch crosses once beside the inputs, in datagrams of at most 1,200 bytes, and the input "
                          'carries only its name once every present client holds it; on when every present client says NGBLHI')
    adaptive.add_argument('--adaptive-p2p', action='store_true',
                          help='with --adaptive-forward: peer-to-peer input paths (docs/LOCKSTEP-NSLOT-WIRE.txt P2P): tell every client '
                          "the others' addresses (NGP2PADDR), take their direct round trips (NGP2PRTT) and size the delay from each "
                          "pair's best path; the clients send each proposal direct as well; the relay stays the one authority")
    adaptive.add_argument('--p2p-pair-ms', type=str, default='', metavar='I-J=MS[,...]',
                          help='test only, with --adaptive-p2p and every client on one PC: an emulated direct link of this round trip '
                          'for each pair named (a proxy on loopback); the other pairs get no candidate and stay relayed')
    adaptive.add_argument('--p2p-cut-at-s', type=float, default=0, metavar='S',
                          help="test only, with --p2p-pair-ms: the emulated direct links drop every datagram from S seconds after the "
                          "relay's start (the direct path lost in the middle of a game); the control file's 'p2pcut' does it at once")
    adaptive.add_argument('--p2p-relay-cut', type=str, default='', metavar='SLOT@S',
                          help='test only, with --p2p-pair-ms: from S seconds after the start the relay hears nothing from SLOT and '
                          'sends it nothing (its link to the relay alone lost; its emulated direct links live on): a drop with harvest')
    adaptive.add_argument('--stall-report-ms', type=float, default=1000, metavar='MS',
                          help='report a client the others have waited for this long (default 1000)')
    adaptive.add_argument('--stall-drop-ms', type=float, default=0, metavar='MS',
                          help='drop a client the others have waited for this long: its later proposals are empty for everyone and '
                               'it is stopped (0, the default: never); protocol 5, and protocol 4 (--lookahead K) without '
                               '--peer-window (DropBarrier); its ship goes neutral (roadmap D15). With --join: --rejoin slots and '
                               'joined slots, a later join takes the slot again (roadmap 15)')
    adaptive.add_argument('--load-alive-drop-ms', type=float, default=None, metavar='MS',
                          help='protocol 5 with --stall-drop-ms: at the common load, a slot whose launcher says its X4 lives '
                               'is dropped after this long (default native_gate_adaptive.LOAD_ALIVE_DROP_S, 240 s: safe '
                               'against every released gate DLL; a host\'s own relay of a release whose DLL waits 900 s for '
                               'its first permit passes 840000)')
    adaptive.add_argument('--stall-busy-ms', type=float, default=120000, metavar='MS',
                          help='protocol 5 with --stall-drop-ms: busy is not gone. A client whose launcher says its X4 lives '
                               '(NGALIVE, every 2 s: a long step, a save, a cold disk) is dropped only after this wait (default '
                               '120000; 0: the stall drop alone, as before); one whose launcher went quiet after --stall-drop-ms')
    adaptive.add_argument('--stall-grace-ms', type=float, default=60000, metavar='MS',
                          help='protocol 5 with --stall-busy-ms: a stall that begins within this time after the plan (the first '
                               'steps after a load) waits --stall-busy-ms for a client that never said NGALIVE (default 60000; 0: none)')
    p.add_argument('--control-file', type=Path, metavar='FILE',
                   help="the host's word to the relay, a line each, read when the file changes: 'kick K' (protocol 5) removes "
                        "player K (slot 2..N) at once (the host's Remove on its page; playtest 7 Dec); 'resync W' the restart "
                        "after a desync (protocol 5 and the drop-in relay, --join); 'resync-slot K W' the join resync: slot K alone ends "
                        "its session and rejoins its slot of this session (a join game); 'ownline' this PC's own connection is down (protocol 5): the wait that runs lasts "
                        "longer (native_gate_adaptive.OWN_LINE_S)")
    p.add_argument('--end-with-host', type=float, default=0, metavar='S',
                   help='protocol 5 (--adaptive) with --stall-drop-ms: once the host (--host-slot) is dropped, the others play on at '
                        'most S seconds (their clients save the game and leave), then every client still there is stopped '
                        '(failure host_left; 0, the default: the others play on)')
    p.add_argument('--host-slot', type=int, default=1, metavar='K',
                   help="protocol 5 (--adaptive): the slot of the PC that hosts (default 1; a continued game hosted by its player "
                        "K): --end-with-host ends the session with it, and kick never removes it")
    p.add_argument('--stand-in', default='', metavar='K[,K...]',
                   help='protocols 4 (--lookahead K) and 5 (--adaptive): the relay stands in for these slots from tick 0, nobody '
                        'plays them (x4ls play --solo, a continued game without some of its saved players): every client sees '
                        'them dropped at proposal tick 0, seated and neutral (DropBarrier; AdaptiveBarrier). Slot 1 may be one; at '
                        'least one slot stays played. Not with --join, --peer-window, --live-inputs or --wire-crypto; '
                        '--stall-drop-ms may be 0 (never drop a played slot). With --replay-journal: the recorded game\'s '
                        'stand-ins (its relay.log RELAY STAND_IN line; --replay-log checks them), stood in again as live')
    p.add_argument('--status-file', type=Path, help='observe mode: small live JSON status (desync flag, first/last mismatch), '
                   'rewritten atomically on every notice and at most once a second otherwise')
    p.add_argument('--rendezvous-port', type=int, default=0, metavar='P',
                   help='opt-in NGNAT/1 rendezvous for direct player links (roadmap B7, native_gate_rendezvous.py) on UDP P and '
                        'P+1 of --bind, same token and --allow-from; a separate thread and sockets, the barrier is unchanged. '
                        '0 (default): off')
    p.add_argument('--wire-crypto', type=Path, metavar='KEYFILE',
                   help='opt-in wire crypto (protocols 3 and 4): handshake, sealed datagrams, signed input records and permits '
                        '(tools/dev/native_gate_crypto.py keygen/credential); every unsealed datagram is then dropped')
    p.add_argument('--merkle-resync', action='store_true',
                   help='opt-in M4 Zero-Pause Merkle Resync binary X4MR frame forwarder (also enabled by X4LS_MERKLE_RESYNC=1; default off)')
    p.add_argument('--split-attention', action='store_true',
                   help='opt-in Split-Attention & Multi-Shard binary X4SA/X4GT/X4GA/X4EC forwarder (also enabled by X4LS_SPLIT_ATTENTION=1; default off)')
    p.add_argument('--wire-crypto-lib', type=Path, metavar='PATH', help='the x4mp_wire_crypto library (default: the build output)')
    join = p.add_argument_group('hot join (tools/dev/native_gate_join.py, reports/LOCKSTEP-HOTJOIN-20261101.txt)')
    join.add_argument('--join', action='store_true',
                      help='a player may join the running session into an absent slot (protocols 3 and 4): the relay stands in '
                           'for absent slots, asks every saver to save at an agreed tick, replays the session to the joiner and '
                           'hands the slot over at an announced tick')
    join.add_argument('--absent', default='', metavar='K[,K...]', help='with --join: slots nobody plays at the start')
    join.add_argument('--rejoin', default='', metavar='K[,K...]',
                      help='with --join and --stall-drop-ms: slots played from the start that may be dropped and joined again '
                           '(the clients\' native_gate_join.rejoin; never slot 1; roadmap 15)')
    join.add_argument('--gone-at-start', default='', metavar='K[,K...]',
                      help='with --rejoin: rejoin slots nobody plays at the start (a slot is a slot, 11 Dec): dropped from tick 0, '
                           'each joined later like a dropped slot')
    join.add_argument('--load-drop-ms', type=float, default=0.0, metavar='MS',
                      help='with --rejoin: a rejoin slot that has not reached tick 0 this long after another slot did is dropped '
                           'from tick 0 (0: waited for)')
    join.add_argument('--join-savers', default='', metavar='S[,S...]', help='slots that save (default: every present slot)')
    join.add_argument('--join-lead', type=int, default=30, metavar='TICKS',
                      help='ticks between the save request reaching the clients and the save tick (default 30)')
    join.add_argument('--join-save-at', type=int, default=0, metavar='TICK',
                      help='DIAGNOSTIC (default off): the save tick no earlier than TICK, so a test join lands on a chosen T')
    join.add_argument('--join-handover-gap', type=int, default=60, metavar='TICKS',
                      help='announce the handover once the joiner is this close to the live tick (default 60)')
    join.add_argument('--join-handover-lead', type=int, default=8, metavar='TICKS',
                      help='ticks between the handover record reaching the clients and the handover tick (default 8)')
    join.add_argument('--join-max-pause', type=float, default=60, metavar='S',
                      help='longest expected wait of the session at the handover tick before the join is refused (default 60)')
    join.add_argument('--join-catchup-limit', type=float, default=300, metavar='S',
                      help='after this many seconds of catch-up the handover is announced even with a larger gap, if the '
                           'expected pause stays within --join-max-pause (default 300)')
    join.add_argument('--join-converge-limit', type=float, default=600, metavar='S',
                      help='a joiner that gains on the session catches up without any pause while its expected arrival lies within '
                           'this many seconds of its first report (default 600; 0: only --join-catchup-limit, as before)')
    join.add_argument('--join-catchup-pace', type=float, default=0.5, metavar='F',
                      help='a joiner that does not gain on the session: the session is slowed (to no less than F of its tick '
                           'rate) until the joiner is within --join-handover-gap, instead of a pause for the whole gap at the '
                           'handover (default 0.5; 0: the pause, as before)')
    join.add_argument('--join-observe', action='store_true',
                      help='DIAGNOSTIC (default off): a joiner whose declared digest differs before its handover is counted and '
                           'noticed instead of stopped (game and real time stay exact), so the handover runs while the join is not '
                           'yet equal; its lines say diagnostic=join_observe and such a run is never a J2 acceptance')
    join.add_argument('--join-joiner-timeout', type=float, default=900, metavar='S',
                      help='a joiner that stays silent this long is given up (default 900: load time included)')
    args = p.parse_args()
    args.observe = args.observe or args.keep_going   # a play session never stops on a digest split either
    allowed = set(filter(None, (part.strip() for part in args.allow_from.split(','))))
    if args.bind != '127.0.0.1':
        # A remote relay (e.g. the dedicated server host) serves only the listed client
        # addresses, and one that proves the session's token (Strangers); everything else is dropped before parsing.
        try:
            for address in allowed | {args.bind}: socket.inet_aton(address)
        except OSError: p.error('--bind and --allow-from need dotted IPv4 addresses')
        if not allowed: p.error('a non-loopback --bind needs --allow-from')
    allow_file_seen = [None, 0.0]   # the file's change time as last read, and when it was last looked at

    def allow_more(now):
        """--allow-file: an unknown source address may have been added since the relay started. At most twice a second."""
        if not args.allow_file or not allowed or now - allow_file_seen[1] < 0.5: return
        allow_file_seen[1] = now
        try:
            stamp = args.allow_file.stat().st_mtime_ns
            if stamp == allow_file_seen[0]: return
            allow_file_seen[0] = stamp
            for line in args.allow_file.read_text(encoding='ascii', errors='replace').split():
                try: socket.inet_aton(line)
                except OSError: continue
                if line.count('.') == 3 and line not in allowed:
                    allowed.add(line)
                    print(f'NATIVE_GATE RELAY ALLOW address={line}', flush=True)
        except OSError: return
    if not 2 <= args.clients <= CLIENTS_MAX: p.error('--clients must be 2..8')
    rate_120hz = _tick_rate().rate_120hz_enabled() or args.tick_hz > 60
    if args.tick_dynamic:
        try:
            _, _dyn_hi = _tick_rate().parse_range(args.tick_dynamic, TICK_RATES)
            if _dyn_hi > 60:
                rate_120hz = True
        except ValueError:
            pass
    active_rates = TICK_RATES
    if args.tick_hz not in active_rates:
        p.error(f'--tick-hz must be 20..{active_rates[-1]}')
    lookahead_max = (LOOKAHEAD_MAX_120HZ if args.adaptive and (rate_120hz or _tick_rate().rate_60hz_enabled())
                     else LOOKAHEAD_MAX)
    if not 0 <= args.lookahead <= lookahead_max: p.error(f'--lookahead must be 0..{lookahead_max}')
    if args.lookahead and args.live_inputs: p.error('--live-inputs needs protocol 2; --lookahead needs protocol 4')
    if args.peer_window is not None and (not args.lookahead or not 0 <= args.peer_window <= LOOKAHEAD_MAX-args.lookahead):
        p.error('--peer-window needs --lookahead K >= 1 and 0 <= M <= 8-K')
    if not 0 <= args.latency_ms <= 2000: p.error('--latency-ms must be 0..2000')
    try:
        for item in (i for i in args.latency_slot_ms.split(',') if i.strip()):
            k, eq, v = item.partition('=')
            if not eq or not 1 <= int(k) <= args.clients or not 0 <= float(v) <= 2000: raise ValueError(item)
    except ValueError: p.error('--latency-slot-ms must be S=MS[,S=MS] with slots 1..clients and 0..2000 ms')
    try:
        slot_loss = {int(k): float(v)/100.0 for k, _, v in (item.partition('=') for item in args.latency_loss_slot.split(',') if item.strip())}
        if not all(1 <= k <= args.clients and 0 <= v <= .5 for k, v in slot_loss.items()): raise ValueError(args.latency_loss_slot)
    except ValueError: p.error('--latency-loss-slot must be S=PCT[,S=PCT] with slots 1..clients and 0..50 percent')
    if args.rendezvous_port and (not 1024 <= args.rendezvous_port <= 65534 or args.port in (args.rendezvous_port, args.rendezvous_port+1)):
        p.error('--rendezvous-port P needs 1024..65534 and P, P+1 apart from --port')
    if not 0 <= args.latency_jitter_ms <= 2000: p.error('--latency-jitter-ms must be 0..2000')
    if not 0 <= args.latency_loss <= 50: p.error('--latency-loss must be 0..50 (percent)')
    if not 1 <= args.permit_copies <= 4: p.error('--permit-copies must be 1..4')
    if args.permit_part_bytes is not None and not (args.permit_part_bytes == 0 or 100 <= args.permit_part_bytes <= 1472):
        p.error('--permit-part-bytes must be 0 or 100..1472')
    if args.permit_part_bytes is None and os.environ.get('X4MP_PERMIT_PARTS', '').strip() == '0':
        args.permit_part_bytes = 0     # one word for the PC whose relay runs the session
    if args.drop_over < 0: p.error('--drop-over must not be negative')
    try: spike = parse_spike(args.latency_spike) if args.latency_spike else None
    except ValueError as error: p.error(f'--latency-spike: {error}')
    if args.wire_crypto and args.live_inputs: p.error('--wire-crypto covers protocols 3 and 4; --live-inputs carries protocol 2 commands')
    if args.wire_crypto and args.adaptive: p.error('--wire-crypto covers protocols 3 and 4; --adaptive is protocol 5')
    if args.peer_window is not None and args.adaptive: p.error('--peer-window extends protocol 4; --adaptive is protocol 5')
    # The crypto relay drops every unsealed datagram, NGPHELLO too; a sealed address exchange is not built yet.
    if args.peer_window is not None and args.wire_crypto: p.error('--peer-window with --wire-crypto: the sealed peer address exchange is not built')
    if args.join and (args.wire_crypto or args.live_inputs or args.peer_window is not None):
        p.error('--join covers protocols 3, 4 and 5 (--adaptive) without --wire-crypto, --live-inputs or --peer-window')
    if (args.absent or args.join_savers or args.rejoin or args.join_observe) and not args.join:
        p.error('--absent, --join-savers, --rejoin and --join-observe need --join')
    if args.rejoin and not args.stall_drop_ms: p.error('--rejoin needs --stall-drop-ms')
    if (args.gone_at_start or args.load_drop_ms) and not args.rejoin: p.error('--gone-at-start and --load-drop-ms need --rejoin')
    # Protocol 4 drops (DropBarrier; with --wire-crypto the stand-in record carries a zero signature); the join path has its own
    # stand-ins: a drop there is an ABORT record in the slot's stand-in row (JoinBarrier, protocols 3 and 4).
    if args.stall_drop_ms and not args.adaptive and not args.join and (args.live_inputs or args.peer_window is not None or not args.lookahead):
        p.error('--stall-drop-ms without --adaptive or --join needs --lookahead K and no --live-inputs or --peer-window')
    # Stand-ins from tick 0 (x4ls play --solo, a continued game without some of its players) ride the drop mask of protocol 4
    # (DropBarrier) or 5 (AdaptiveBarrier: dropped from proposal tick 0, so no round trip of theirs is measured); the join
    # path's absent slots never include slot 1.
    stand_in = []
    if args.stand_in:
        try: stand_in = [int(v) for v in args.stand_in.split(',') if v.strip()]
        except ValueError: p.error('--stand-in takes slot numbers K[,K...]')
        if not stand_in or len(set(stand_in)) != len(stand_in) or not all(1 <= k <= args.clients for k in stand_in) \
                or len(stand_in) >= args.clients:
            p.error('--stand-in: slots 1..--clients, each once, at least one slot played')
        if not args.lookahead or args.join or args.peer_window is not None or args.live_inputs or args.wire_crypto:
            p.error('--stand-in needs --lookahead K (protocol 4) or --adaptive, and no --join, --peer-window, --live-inputs '
                    'or --wire-crypto')
        # With --replay-journal: the recorded game's stand-ins (a continued game without some of its saved players), stood in
        # again from tick 0 with the same drop mask, as the live relay did (JournalReplayBarrier; checked against --replay-log).
    if not 1 <= args.host_slot <= args.clients or (args.host_slot != 1 and not args.adaptive):
        p.error('--host-slot K: a slot 1..--clients, other than 1 only with --adaptive')
    if args.host_slot != 1 and args.host_slot in stand_in:   # (slot 1 is the default: x4ls play --solo K stands in for it)
        p.error('--host-slot: the host plays its slot, the relay cannot stand in for it')
    # Every client builds the absent slot's player at H-2 (players/input/pilot_inputs.h PILOT_HANDOVER_LEAD): the record must be
    # applied at least 3 ticks before H, and it is applied handover-lead ticks before it.
    if args.join and args.join_handover_lead < 3: p.error('--join-handover-lead must be at least 3 (the slot is built at H-2)')
    wire = None
    if args.wire_crypto:
        # Imported only when asked for: without --wire-crypto the relay is unchanged and needs no library.
        import native_gate_crypto
        try:
            wire = native_gate_crypto.RelayCrypto(native_gate_crypto.Library(args.wire_crypto_lib),
                                                  native_gate_crypto.load_key(args.wire_crypto), args.token, args.clients, args.lookahead)
        except (OSError, ValueError, RuntimeError, KeyError) as error:
            p.error(f'--wire-crypto: {error}')
    if args.replay_live_ids and not (args.adaptive and args.replay_journal):
        p.error('--replay-live-ids requires --adaptive and --replay-journal')
    if args.adaptive:
        if not args.lookahead: p.error('--adaptive needs --lookahead K, the largest window the relay may choose')
        if args.live_inputs: p.error('--adaptive needs protocol 5; --live-inputs needs protocol 2')
        sys.path.insert(0, str(Path(__file__).resolve().parent))
        from native_gate_adaptive import AdaptiveBarrier, JournalReplayBarrier
        from native_gate_p2p import PairProxy, parse_pairs
        if args.adaptive_p2p and not args.adaptive_forward: p.error('--adaptive-p2p needs --adaptive-forward')
        if args.bulk_lane and not args.adaptive: p.error('--bulk-lane needs --adaptive')
        if (args.p2p_pair_ms or args.p2p_cut_at_s) and not args.adaptive_p2p: p.error('--p2p-pair-ms and --p2p-cut-at-s need --adaptive-p2p')
        try: p2p_pairs = parse_pairs(args.p2p_pair_ms, args.clients)
        except ValueError as error: p.error(f'--p2p-pair-ms: {error} is not I-J=MS with two slots 1..clients and 0..2000 ms')
        if args.p2p_cut_at_s and not p2p_pairs: p.error('--p2p-cut-at-s needs --p2p-pair-ms')
        if args.p2p_relay_cut and (not p2p_pairs or not relay_cut_parse(args.p2p_relay_cut, args.clients)):
            p.error('--p2p-relay-cut needs --p2p-pair-ms and SLOT@S (a slot of the session, S > 0)')
        replay = {}
        if args.replay_journal:
            from native_gate_join import load_journal
            try:
                k, pilot = (int(v) for v in args.replay_plan.split(':'))
            except ValueError:
                p.error('--replay-journal needs --replay-plan K:PILOT')
            try:
                absent = [int(v) for v in args.replay_absent.split(',') if v.strip()]
            except ValueError:
                p.error('--replay-absent takes slot numbers K[,K...]')
            if set(absent) & set(stand_in):
                # a stood-in slot is the live game's stand-in (drop mask from tick 0), not a played slot served from the journal
                print(f'NATIVE_GATE RELAY REPLAY absent_is_stand_in={",".join(map(str, sorted(set(absent) & set(stand_in))))}', flush=True)
                absent = [s for s in absent if s not in stand_in]
            replay = {'journal': load_journal(args.replay_journal), 'plan': (k, pilot), 'absent': absent}
            if args.replay_live_ids:
                replay['live_ids'] = True
                print('NATIVE_GATE RELAY REPLAY ids=live', flush=True)
            if args.replay_log:
                from native_gate_adaptive import recorded_changes, recorded_slots
                text = args.replay_log.read_text(encoding='utf-8', errors='replace')
                replay['recorded'], replay['follow'] = recorded_changes(text)
                recorded_stand_in, replay['drops'] = recorded_slots(text)
                # Nothing guessed: the stand-ins are the recorded game's, or the replay is not that game.
                if recorded_stand_in != sorted(stand_in):
                    p.error(f'--replay-log: the recorded game stood in for slot(s) {",".join(map(str, recorded_stand_in)) or "none"}; '
                            f'give the same --stand-in (now {",".join(map(str, sorted(stand_in))) or "none"})')
            print(f'NATIVE_GATE RELAY REPLAY journal={args.replay_journal.name} ticks={len(replay["journal"])} plan={k}:{pilot}'
                  + (f' stand_in={",".join(map(str, sorted(stand_in)))}' if stand_in else '')
                  + (f' drops={",".join(f"{s}@{t}" for s, t in replay.get("drops", ()))}' if replay.get('drops') else ''), flush=True)
            if args.adaptive_forward:   # the permits carry the journal's proposals, never the live ones a forwarded copy holds
                print('NATIVE_GATE RELAY REPLAY forward=off (a replay serves the journal: no forwarded copies)', flush=True)
        elif args.replay_plan:
            p.error('--replay-plan needs --replay-journal')
        if args.join:
            sys.path.insert(0, str(Path(__file__).resolve().parent))
            from native_gate_join import AdaptiveJoinBarrier
            if replay:
                p.error('--adaptive --join cannot combine with --replay-journal')
            try:
                absent = [int(v) for v in args.absent.split(',') if v.strip()]
                savers = [int(v) for v in args.join_savers.split(',') if v.strip()]
                rejoin = [int(v) for v in args.rejoin.split(',') if v.strip()]
                gone = [int(v) for v in args.gone_at_start.split(',') if v.strip()]
                barrier = AdaptiveJoinBarrier(
                    args.token, absent=absent, rejoin=rejoin, gone_at_start=gone, load_drop_ms=args.load_drop_ms,
                    ticks=args.ticks, hold_tick=args.hold_tick, hold_seconds=args.hold_seconds,
                    relative_real=args.relative_real, observe=args.observe, clients=args.clients, remote=bool(allowed),
                    kmax=args.lookahead, kmin=args.adaptive_min, tick_hz=args.tick_hz, target_hz=args.adaptive_target_hz,
                    samples=args.adaptive_samples, margin_ms=args.adaptive_margin_ms,
                    measure_seconds=args.adaptive_measure_seconds, changes=args.adaptive_changes,
                    decrease=args.adaptive_decrease, headroom=args.adaptive_headroom,
                    interval_seconds=args.adaptive_interval, stall_report_ms=args.stall_report_ms,
                    stall_drop_ms=args.stall_drop_ms, slack=args.adaptive_slack,
                    pilot_max=args.adaptive_pilot_max, raise_settle=args.adaptive_raise_settle,
                    forward=args.adaptive_forward, forward_max=args.adaptive_forward_window, early=args.adaptive_early,
                    delay=args.adaptive_delay,
                    delay_pace_loss=None if args.adaptive_delay_pace_loss < 0 else args.adaptive_delay_pace_loss,
                    busy_drop_ms=args.stall_busy_ms if args.stall_drop_ms else 0.0,
                    grace_ms=args.stall_grace_ms if args.stall_drop_ms else 0.0,
                    **({'load_alive_drop_ms': args.load_alive_drop_ms} if args.load_alive_drop_ms is not None else {}),
                    **({'stand_in': stand_in} if stand_in else {}),
                    **({'rate_120hz': True} if rate_120hz else {}),
                    **({'p2p': True, 'p2p_pairs': p2p_pairs} if args.adaptive_p2p else {}),
                    join_options={'lead': args.join_lead, 'handover_gap': args.join_handover_gap,
                                  'handover_lead': args.join_handover_lead, 'max_pause': args.join_max_pause,
                                  'catchup_limit': args.join_catchup_limit, 'joiner_timeout': args.join_joiner_timeout,
                                  'converge_limit': args.join_converge_limit, 'catchup_pace': args.join_catchup_pace,
                                  'savers': savers or None, 'observe': args.join_observe,
                                  'save_at': args.join_save_at or None})
            except ValueError as error: p.error(f'--adaptive --join: {error}')
            print(f'NATIVE_GATE RELAY JOIN absent={",".join(map(str, sorted(barrier.absent))) or "none"} protocol=5'
                  + (f' rejoin={",".join(map(str, sorted(barrier.rejoin))) or "none"} stall_drop_ms={args.stall_drop_ms:g}'
                     if args.stall_drop_ms else '')+(' join_observe=1 diagnostic=join_observe' if args.join_observe else ''), flush=True)
        else:
            try:
                barrier = (JournalReplayBarrier if replay else AdaptiveBarrier)(args.token, **replay, ticks=args.ticks, hold_tick=args.hold_tick,
                                          hold_seconds=args.hold_seconds, relative_real=args.relative_real,
                                          observe=args.observe, clients=args.clients, remote=bool(allowed), kmax=args.lookahead,
                                          kmin=args.adaptive_min, tick_hz=args.tick_hz, target_hz=args.adaptive_target_hz,
                                          samples=args.adaptive_samples, margin_ms=args.adaptive_margin_ms,
                                          measure_seconds=args.adaptive_measure_seconds, changes=args.adaptive_changes,
                                          decrease=args.adaptive_decrease, headroom=args.adaptive_headroom,
                                          interval_seconds=args.adaptive_interval, stall_report_ms=args.stall_report_ms,
                                          stall_drop_ms=args.stall_drop_ms, slack=args.adaptive_slack,
                                          pilot_max=args.adaptive_pilot_max, raise_settle=args.adaptive_raise_settle,
                                          forward=args.adaptive_forward, forward_max=args.adaptive_forward_window, early=args.adaptive_early, delay=args.adaptive_delay,
                                          delay_pace_loss=None if args.adaptive_delay_pace_loss < 0 else args.adaptive_delay_pace_loss,
                                          busy_drop_ms=args.stall_busy_ms if args.stall_drop_ms else 0.0,
                                          grace_ms=args.stall_grace_ms if args.stall_drop_ms else 0.0,
                                          **({'load_alive_drop_ms': args.load_alive_drop_ms}
                                             if args.load_alive_drop_ms is not None else {}),
                                          **({'stand_in': stand_in} if stand_in else {}),
                                          **({'rate_120hz': True} if rate_120hz else {}),
                                          **({'p2p': True, 'p2p_pairs': p2p_pairs} if args.adaptive_p2p and not replay else {}))
            except ValueError as error: p.error(f'--adaptive: {error}')
        if args.adaptive_p2p and replay:
            print('NATIVE_GATE RELAY REPLAY p2p=off (a replay serves the journal: no direct copies)', flush=True)
        elif p2p_pairs:
            barrier.p2p.proxy = PairProxy(p2p_pairs)
            barrier.p2p.proxy.start()
            print('NATIVE_GATE RELAY P2P_TEST pairs=' + ','.join(f'{i}-{j}={ms:g}' for (i, j), ms in sorted(p2p_pairs.items()))
                  + (f' cut_at_s={args.p2p_cut_at_s:g}' if args.p2p_cut_at_s else ''), flush=True)
        if stand_in:
            print(f'NATIVE_GATE RELAY STAND_IN slots={",".join(map(str, barrier.stand_in))} from=0 '
                  f'played={",".join(map(str, barrier.active()))} protocol=5', flush=True)
    elif args.join:
        sys.path.insert(0, str(Path(__file__).resolve().parent))
        from native_gate_join import JoinBarrier
        try:
            absent = [int(v) for v in args.absent.split(',') if v.strip()]
            savers = [int(v) for v in args.join_savers.split(',') if v.strip()]
            rejoin = [int(v) for v in args.rejoin.split(',') if v.strip()]
            gone = [int(v) for v in args.gone_at_start.split(',') if v.strip()]
            barrier = JoinBarrier(args.token, absent=absent, rejoin=rejoin, gone_at_start=gone, load_drop_ms=args.load_drop_ms,
                                  stall_report_ms=args.stall_report_ms,
                                  stall_drop_ms=args.stall_drop_ms, ticks=args.ticks, hold_tick=args.hold_tick, hold_seconds=args.hold_seconds,
                                  relative_real=args.relative_real, observe=args.observe, clients=args.clients, remote=bool(allowed),
                                  lookahead=args.lookahead, tick_hz=args.tick_hz,
                                  join_options={'lead': args.join_lead, 'handover_gap': args.join_handover_gap,
                                                'handover_lead': args.join_handover_lead, 'max_pause': args.join_max_pause,
                                                'catchup_limit': args.join_catchup_limit, 'joiner_timeout': args.join_joiner_timeout,
                                                'converge_limit': args.join_converge_limit, 'catchup_pace': args.join_catchup_pace,
                                                'savers': savers or None, 'observe': args.join_observe,
                                                'save_at': args.join_save_at or None})
        except ValueError as error: p.error(f'--join: {error}')
        print(f'NATIVE_GATE RELAY JOIN absent={",".join(map(str, sorted(barrier.absent))) or "none"}'
              + (f' rejoin={",".join(map(str, sorted(barrier.rejoin))) or "none"} stall_drop_ms={args.stall_drop_ms:g}'
                 if args.stall_drop_ms else '')+(' join_observe=1 diagnostic=join_observe' if args.join_observe else ''), flush=True)
    elif args.stall_drop_ms or stand_in:
        try:
            barrier = DropBarrier(args.token, args.ticks, args.hold_tick, args.hold_seconds, relative_real=args.relative_real,
                                  observe=args.observe, clients=args.clients, remote=bool(allowed), lookahead=args.lookahead,
                                  tick_hz=args.tick_hz, stall_report_ms=args.stall_report_ms, stall_drop_ms=args.stall_drop_ms,
                                  stand_in=stand_in)
        except ValueError as error: p.error(f'--stall-drop-ms: {error}')
        print(f'NATIVE_GATE RELAY DROP stall_drop_ms={args.stall_drop_ms:g}', flush=True)
        if stand_in:
            print(f'NATIVE_GATE RELAY STAND_IN slots={",".join(map(str, barrier.stand_in))} from=0 '
                  f'played={",".join(str(s) for s in barrier.live())}', flush=True)
    else:
        barrier = Barrier(args.token, args.ticks, args.hold_tick, args.hold_seconds, relative_real=args.relative_real, live_inputs=args.live_inputs,
                          observe=args.observe, clients=args.clients, remote=bool(allowed), lookahead=args.lookahead, tick_hz=args.tick_hz,
                          peer_window=args.peer_window, **({'rate_120hz': True} if rate_120hz else {}))
    if args.tick_dynamic:
        sys.path.insert(0, str(Path(__file__).resolve().parent))
        tick_rate = _tick_rate()
        if args.wire_crypto: p.error('--tick-dynamic with --wire-crypto: not built')
        if args.replay_journal: p.error('--tick-dynamic with --replay-journal: a replay keeps the recorded fixed rate')
        try:
            lo, hi = tick_rate.parse_range(args.tick_dynamic, active_rates)
            policy = {'floor': args.tick_floor or None}
            if rate_120hz:
                policy['rate_120hz'] = True
            if args.tick_dynamic_gentle is not None:
                policy['gentle'] = bool(args.tick_dynamic_gentle)
            if args.tick_dynamic_frames is not None:
                policy['frames'] = args.tick_dynamic_frames
            if args.tick_dynamic_busy:
                policy['keep'], policy['up'] = (float(v) for v in args.tick_dynamic_busy.split(':'))
            if args.tick_dynamic_settle:
                down, up, seconds = args.tick_dynamic_settle.split(':')
                policy.update(down_settle=int(down), up_settle=int(up), settle_s=float(seconds))
            policy['fine'] = tick_rate.rate_fine_enabled() and not (args.tick_dynamic_busy or args.tick_dynamic_settle)
            barrier.enable_tick_dynamic(lo, hi, **policy)
            barrier.rate_plan_hz = min(hi, args.tick_dynamic_plan or max(args.tick_hz, tick_rate.PLAN_HZ))
        except ValueError as error: p.error(f'--tick-dynamic: {error}')
        print(f'NATIVE_GATE RELAY TICK_DYNAMIC min={lo} max={hi} start={args.tick_hz} lead={tick_rate.LEAD} '
              f'busy={barrier.rate_policy.keep:g}:{barrier.rate_policy.up:g} plan={barrier.rate_plan_hz} '
              f'settle={barrier.rate_policy.down_settle}:{barrier.rate_policy.up_settle}:{barrier.rate_policy.settle_s:g} floor={barrier.rate_policy.floor or lo} '
              f'frames={barrier.rate_policy.frames:g} gentle={int(barrier.rate_policy.gentle)}'
              + (' rate_60hz=1' if barrier.rate_policy.rate_60hz else '')
              + (' rate_120hz=1' if barrier.rate_policy.rate_120hz else '')
              + (' fine=1' if barrier.rate_policy.fine else ''), flush=True)
    elif (args.tick_dynamic_busy or args.tick_dynamic_settle or args.tick_dynamic_plan or args.tick_dynamic_gentle is not None
          or args.tick_dynamic_frames is not None):
        p.error('--tick-dynamic-busy, --tick-dynamic-settle, --tick-dynamic-plan, --tick-dynamic-frames and --tick-dynamic-gentle need --tick-dynamic')
    barrier.host_slot = args.host_slot
    if args.host_slot != 1:
        print(f'NATIVE_GATE RELAY HOST_SLOT slot={args.host_slot}', flush=True)
    if args.end_with_host:
        if not (args.adaptive and args.stall_drop_ms) or args.end_with_host < 0 or not math.isfinite(args.end_with_host):
            p.error('--end-with-host needs --adaptive and --stall-drop-ms, and a positive number of seconds')
        barrier.host_left_s = float(args.end_with_host)
        print(f'NATIVE_GATE RELAY END_WITH_HOST seconds={args.end_with_host:g}', flush=True)
    if getattr(barrier, 'busy_drop', 0):   # protocol 5 with a stall drop: busy is not gone (NGALIVE)
        print(f'NATIVE_GATE RELAY STALL_BUSY busy_ms={1000*barrier.busy_drop:g} grace_ms={1000*barrier.grace:g} '
              f'drop_ms={1000*barrier.stall_drop:g}', flush=True)
    if args.keep_going:
        barrier.keep_going = True
        print('NATIVE_GATE RELAY KEEP_GOING observe=1 clock_splits=notice', flush=True)
    poll = getattr(barrier, 'poll', None)
    s = socket.socket(socket.AF_INET, socket.SOCK_DGRAM)
    never_dont_fragment(s)
    room_for_a_long_step(s)
    s.bind((args.bind, args.port));s.settimeout(.1)
    sends = SendGuard(s, lambda dest: slot_of(dest))   # a refused send is counted and dropped, never the relay's end (13 Dec)
    receives, packet_errors = RecvGuard(), PacketErrors()
    rendezvous = None
    if args.rendezvous_port:
        spec = importlib.util.spec_from_file_location('native_gate_rendezvous', Path(__file__).with_name('native_gate_rendezvous.py'))
        module = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(module)
        rendezvous = module.start_thread(args.token, args.bind, args.rendezvous_port, args.clients, allow=allowed or None,
                                         allow_loopback=args.bind == '127.0.0.1')
        print(f'NATIVE_GATE RENDEZVOUS ports={args.rendezvous_port},{args.rendezvous_port+1}', flush=True)
    if wire: print(f'NATIVE_GATE RELAY WIRE_CRYPTO relay_key={wire.relay_public.hex()} clients={args.clients}', flush=True)
    print('NATIVE_GATE RELAY READY', flush=True)
    all_left = False
    beat = Beat() if os.environ.get('X4LS_RELAY_BEAT') == '1' else None
    if beat:
        beat.start()
    files = None if os.environ.get('X4MP_FILE_HELPER', '').strip() == '0' else FileHelper()   # 0: the loop writes them itself
    stands = StandWatch(beat, files=files)   # what held a round of the loop (RELAY STAND rows)
    held_writes = HeldWrites(os.environ.get('X4LS_TEST_FILE_HOLD', '').strip())
    if files is None:
        print('NATIVE_GATE RELAY FILE_HELPER off', flush=True)
    else:
        files.start()
    traffic = Traffic(time.perf_counter())   # each player's packets and bytes (RELAY TRAFFIC rows)
    strangers = Strangers(args.token, args.clients, not wire and os.environ.get('X4MP_ADMIT_BY_TOKEN', '').strip() != '0')
    if isinstance(sys.stdout, SafeOut):
        sys.stdout.took = stands.took
    def report_text(light=False):
        summary = barrier.summary(light)
        if wire: summary['wire_crypto'] = wire.summary()
        if sends.refused or receives.refused:   # datagrams the operating system refused (SendGuard, RecvGuard)
            summary['refused'] = {'sends': sends.refused, 'receives': receives.refused}
        if strangers.packets or strangers.asked or strangers.admitted:   # addresses nobody named: thrown away, let in
            summary['unknown_addresses'] = strangers.count()
        if light or len(barrier.states) <= REPORT_INDENT_TICKS:
            return json.dumps(summary, indent=2)+'\n'
        return json.dumps(summary, separators=(',', ':'))+'\n'
    pace = PaceWatch(args.tick_hz)
    barrier.held_shares = lambda now: pace.shares(now, barrier.slot_arrivals.get(barrier.released+1, ()))
    full_written = [False]   # the full report of the end (done, failure) is on disk

    def write_report(light):
        """The report (light: the journaled run's checkpoint), timed: a slow write is a RELAY BUSY row, and a hitch
        while it ran is the relay's own (PaceWatch)."""
        text = report_text(light)
        if light and files is not None:   # a checkpoint of the running game: beside the loop
            stands.timed('report', files.hand, args.report, text)
            return True
        started = time.perf_counter()
        written = stands.timed('report', files.now if files is not None else atomic_write, args.report, text)
        ended = time.perf_counter()
        pace.note_busy(started, ended)
        if ended-started >= 0.1:
            print(f'NATIVE_GATE RELAY BUSY what=report light={int(light)} ms={1000*(ended-started):.0f} '
                  f'released={barrier.released}', flush=True)
        if written and not light and (barrier.failed or barrier.done):
            full_written[0] = True
        return written

    def terminated(signum, frame):
        # The master ends its relays with SIGTERM (master/relays.py stop): the loop ends through the finally below,
        # which writes the full report a journaled run keeps for its end.
        raise SystemExit(0)
    try: signal.signal(signal.SIGTERM, terminated)
    except (ValueError, OSError, AttributeError): pass
    last = None
    last_report = float('-inf')  # perf_counter's origin is arbitrary (Linux: near boot); first report always writes
    last_status, final_written = 0, False
    def write_status(now, wait=False):
        """wait: the file is there when this returns (the first and the last of a game); else FileHelper writes it."""
        if not args.status_file:
            return
        status = barrier.status(now)
        if sends.refused:   # the launcher's page: 'the network refused N packets; the game continued'
            status['send_refused'] = sends.refused
        text, held = json.dumps(status)+'\n', held_writes.due(barrier.released)
        if files is not None:
            stands.timed('status', files.now if wait else files.hand, args.status_file, text, held)
        else:
            stands.timed('status', lambda: (time.sleep(held), atomic_write(args.status_file, text)))
    write_status(time.perf_counter(), wait=True)
    # --input-journal: the proposals a permit releases are durable before it is sent, one
    # line per tick, without rewriting the history; the full report becomes a checkpoint.
    journal_mb = args.journal_mb if args.journal_mb is not None else JOURNAL_MB if args.keep_going else 0
    journal = InputJournal(args.input_journal, journal_mb << 20) if args.input_journal else None
    journaled = -1
    # Without a journal the full report is the only record: rewritten once a second. With one, a light checkpoint every
    # REPORT_LIGHT_S (its cost does not grow with the game) and the full report at the end.
    checkpoint = REPORT_LIGHT_S if journal else 1
    fed = -1
    timing = RelayTiming()   # the relay's own round gaps and delays (RELAY_TIMING rows)
    # --latency-ms (and jitter, spikes): datagrams wait in each direction, ordered by their due time.
    slot_ms = {int(k): float(v) for k, _, v in (item.partition('=') for item in args.latency_slot_ms.split(',') if item.strip())}

    def slot_of(address):
        return next((s for s, a in getattr(barrier, 'peers', {}).items() if a == address), None)
    delay = LinkDelay(args.latency_ms, args.latency_jitter_ms, spike, args.latency_seed, time.perf_counter(),
                      loss=args.latency_loss/100.0, slots=slot_ms, slot_of=slot_of, loss_slots=slot_loss)
    inbound, outbound, order = [], [], 0
    if args.latency_ms: print(f'NATIVE_GATE RELAY LATENCY round_trip_ms={args.latency_ms:g}', flush=True)
    if slot_ms: print('NATIVE_GATE RELAY LATENCY_SLOTS '+' '.join(f's{k}={v:g}' for k, v in sorted(slot_ms.items())), flush=True)
    if args.latency_jitter_ms or spike:
        print(f'NATIVE_GATE RELAY JITTER jitter_ms={args.latency_jitter_ms:g} spike={args.latency_spike or "none"}', flush=True)
    if args.latency_loss: print(f'NATIVE_GATE RELAY LOSS percent={args.latency_loss:g}', flush=True)
    if slot_loss: print('NATIVE_GATE RELAY LOSS_SLOTS '+' '.join(f's{k}={100*v:g}' for k, v in sorted(slot_loss.items())), flush=True)
    if args.permit_copies > 1: print(f'NATIVE_GATE RELAY PERMIT_COPIES copies={args.permit_copies}', flush=True)
    if os.environ.get('X4MP_LOSS_COPIES', '').strip() == '0' and getattr(barrier, 'loss', None):
        barrier.loss = None     # one word for the PC whose relay runs the session, as X4MP_PERMIT_PARTS
        print('NATIVE_GATE RELAY LOSS_COPIES off', flush=True)
    if args.permit_part_bytes is not None:
        barrier.part_over = args.permit_part_bytes
        print(f'NATIVE_GATE RELAY PERMIT_PART_BYTES over={args.permit_part_bytes}', flush=True)
    if args.drop_over: print(f'NATIVE_GATE RELAY DROP_OVER bytes={args.drop_over}', flush=True)
    dropped_over = 0                   # test only (--drop-over)
    if args.merkle_resync or merkle_resync_enabled():
        if not getattr(barrier, 'merkle_resync', None):
            barrier.merkle_resync = MerkleResyncForwarder(barrier)
        print(f'NATIVE_GATE RELAY MERKLE_RESYNC on host_slot={getattr(barrier, "host_slot", 1)}', flush=True)
    if args.split_attention or split_attention_enabled():
        if not getattr(barrier, 'split_attention', None):
            barrier.split_attention = SplitAttentionForwarder(barrier)
        print('NATIVE_GATE RELAY SPLIT_ATTENTION on', flush=True)

    control = {'next': 0.0, 'mtime': None, 'done': CONTROL_DONE[0]}
    hole = {'until': 0.0, 'slots': ()}   # test only ('hole S [K]'): those slots' packets are thrown away, both ways

    def read_control(now):
        """New lines of --control-file: 'kick K' (protocol 5's barrier.kick), 'resync W' (the restart after a desync:
        barrier.resync_word), 'resync-slot K W' (the join resync: barrier.resync_slot_word), 'ownline' (barrier.own_line_word),
        'hole S [K]' (test only: S seconds without the guests' packets, or without slot K's). Each line acts once, in order."""
        try:
            mtime = stands.timed('look', args.control_file.stat).st_mtime_ns
        except OSError:
            return []
        if mtime == control['mtime']:
            return []
        control['mtime'] = mtime
        try:
            lines = args.control_file.read_text(encoding='ascii', errors='replace').splitlines()
        except OSError:
            return []
        out = []
        for line in lines[control['done']:]:
            words = line.split()
            if len(words) == 2 and words[0] == 'kick' and words[1].isdigit() and hasattr(barrier, 'kick'):
                print(f'NATIVE_GATE RELAY CONTROL kick slot={words[1]}', flush=True)
                out += barrier.kick(int(words[1]), now)
            elif words == ['ownline'] and hasattr(barrier, 'own_line_word'):   # this PC's own connection is down (launcher/ownline.py)
                print(f'NATIVE_GATE RELAY CONTROL ownline taken={int(barrier.own_line_word(now))}', flush=True)
            elif words and words[0] == 'hole' and len(words) in (2, 3) and all(w.isdigit() for w in words[1:]):
                host = getattr(barrier, 'host_slot', 1)   # test only: as if the host's own line were gone (or slot K's)
                hole.update(until=now+int(words[1]), slots=(int(words[2]),) if len(words) == 3 else tuple(k for k in barrier.slots if k != host))
                print(f'NATIVE_GATE RELAY CONTROL hole seconds={words[1]} slots={",".join(map(str, hole["slots"]))} '
                      f'all={int(len(words) == 2)}', flush=True)
            elif words == ['p2pcut'] and getattr(getattr(barrier, 'p2p', None), 'proxy', None) is not None:
                print('NATIVE_GATE RELAY CONTROL p2pcut', flush=True)   # test only: the emulated direct links go quiet
                barrier.p2p.proxy.cut()
            elif words == ['p2prestore'] and getattr(getattr(barrier, 'p2p', None), 'proxy', None) is not None:
                print('NATIVE_GATE RELAY CONTROL p2prestore', flush=True)   # test only: the emulated direct links return
                barrier.p2p.proxy.restore()
            elif len(words) == 2 and words[0] == 'resync' and RESYNC_WORD.fullmatch(words[1]) and hasattr(barrier, 'resync_word'):
                # (every barrier with the word: protocol 5's and the drop-in relay's JoinBarrier, 10 Dec: a game with
                # drop-in slots refused the host's resync here)
                print(f'NATIVE_GATE RELAY CONTROL resync word={words[1]}', flush=True)
                out += barrier.resync_word(words[1], now)
            elif words and words[0] == 'rate' and hasattr(barrier, 'rate_control') and barrier.rate_control(words):
                print(f'NATIVE_GATE RELAY CONTROL {" ".join(words)}', flush=True)
            elif len(words) == 3 and words[0] == 'resync-slot' and words[1].isdigit() and RESYNC_WORD.fullmatch(words[2]) \
                    and hasattr(barrier, 'resync_slot_word'):   # the join resync (fastsync-2): one slot leaves and rejoins
                print(f'NATIVE_GATE RELAY CONTROL resync-slot slot={words[1]} word={words[2]}', flush=True)
                out += barrier.resync_slot_word(int(words[1]), words[2], now)
            elif words:
                print(f'NATIVE_GATE RELAY CONTROL refused line={line[:40]!r}', flush=True)
        control['done'] = CONTROL_DONE[0] = len(lines)
        return out

    def deliver(packet, dest):
        nonlocal order, dropped_over
        traffic.note(dest, len(packet), True)
        if args.drop_over and len(packet) > args.drop_over:
            dropped_over += 1
            if dropped_over == 1 or dropped_over % 1000 == 0:
                print(f'NATIVE_GATE RELAY DROPPED_OVER n={dropped_over} bytes={len(packet)} kind={packet[:6]!r} '
                      f'slot={slot_of(dest)} tick={barrier.released}', flush=True)
            return
        if not delay:
            stands.timed('send', sends.send, packet, dest, barrier.released)
            return
        if delay.dropped(dest):
            return
        order += 1
        heapq.heappush(outbound, (time.perf_counter()+delay(time.perf_counter(), dest), order, packet, dest))
    lane = None
    if getattr(args, 'bulk_lane', False):
        from native_gate_bulk_lane import BulkLane
        lane = BulkLane(args.token)
        print('NATIVE_GATE RELAY BULK_LANE armed', flush=True)
    started_at = time.perf_counter()   # --p2p-cut-at-s counts from here
    relay_cut = set()                  # test only (--p2p-relay-cut): the cut slot's addresses, once cut
    try:
        while True:
            began = time.perf_counter()
            timing.loop(began)
            stood = stands.loop(began, barrier.released)
            if stood:
                print(stood, flush=True)
            wait = 0.1
            if delay or poll:
                now = time.perf_counter()
                while outbound and outbound[0][0] <= now:
                    due, _, packet, dest = heapq.heappop(outbound)
                    timing.sent(due, now)
                    stands.timed('send', sends.send, packet, dest, barrier.released)
                # Protocol 5: pings, the plan once measured, stalls and the session policy run between datagrams.
                wait = 0.005 if poll else 0.1
                for queue in (inbound, outbound):
                    if queue: wait = min(wait, max(0.0, queue[0][0]-now))
                # Windows rounds a socket timeout up to its 15.6 ms timer tick, which made --latency-ms 100 a
                # 125 ms round trip (measured 1 Nov). With an emulated link the socket is polled and the loop
                # sleeps in high-resolution steps of at most 1 ms (time.sleep, Python 3.11+) instead.
                s.settimeout(0.0 if delay else max(0.0005, wait))
            # Larger than any UDP payload: an oversize datagram is read whole
            # and refused by the barrier instead of raising WSAEMSGSIZE here.
            asked, began = 0.0 if delay else wait, time.perf_counter()
            try: data, address = s.recvfrom(65536)
            except (socket.timeout, BlockingIOError, ConnectionResetError):
                # Windows reports a previous UDP send to a closed peer as an
                # ICMP port-unreachable error here. It supplies no state report;
                # keep serving the other peer and preserve the admission gate.
                data = None
                if delay and wait > 0:
                    asked = min(wait, 0.001)
                    time.sleep(asked)
            except OSError as error:   # a transient refusal: counted, the loop goes on (any other still ends it)
                if receives.failed(error, barrier.released):
                    raise
                data = None
                time.sleep(0.001)
            else:
                receives.ok(barrier.released)
            stands.waited(asked, time.perf_counter()-began)
            if data is not None and allowed and address[0] not in allowed:
                allow_more(time.perf_counter())
                if address[0] not in allowed:
                    data, asked_back, known = strangers.look(data, address, time.perf_counter(), barrier.peers)
                    if known:
                        allowed.add(address[0])
                    if asked_back:
                        deliver(asked_back, address)
            for notice in strangers.take_rows(time.perf_counter(), barrier.released):
                print(notice, flush=True)
            if data is not None:
                traffic.note(address, len(data), False)
            replies = poll(time.perf_counter()) if poll else []
            if delay:
                if data is not None and not delay.dropped(address):
                    order += 1
                    heapq.heappush(inbound, (time.perf_counter()+delay(time.perf_counter(), address), order, data, address))
                data = None
                if inbound and inbound[0][0] <= time.perf_counter():
                    due, _, data, address = heapq.heappop(inbound)
                    timing.received(due, time.perf_counter())
            direct = []
            if wire and data is not None:
                # Handshakes and key requests are answered here; reports reach the barrier opened and
                # signature-checked; everything else (unsealed, forged, replayed) is dropped.
                data, direct = wire.inbound(data, address)
                if wire.failure and not barrier.failed:
                    barrier.failed = wire.failure
                    print(f'NATIVE_GATE WIRE_CRYPTO failure={wire.failure}', flush=True)
            proxy = getattr(getattr(barrier, 'p2p', None), 'proxy', None)
            if proxy is not None and args.p2p_cut_at_s and proxy.cut_at is None and time.perf_counter()-started_at >= args.p2p_cut_at_s:
                print(f'NATIVE_GATE RELAY P2P_TEST cut at_s={args.p2p_cut_at_s:g}', flush=True)   # test only (--p2p-cut-at-s)
                proxy.cut()
            if args.p2p_relay_cut and not relay_cut and time.perf_counter()-started_at >= relay_cut_parse(args.p2p_relay_cut, args.clients)[1]:
                cut_slot = relay_cut_parse(args.p2p_relay_cut, args.clients)[0]   # test only (--p2p-relay-cut)
                relay_cut.update(['cut']+[a for a in (barrier.peers.get(cut_slot), (barrier.p2p.seen.get(cut_slot) or (None,))[0]) if a])
                print(f'NATIVE_GATE RELAY P2P_TEST relay_cut slot={cut_slot} addresses={len(relay_cut)-1}', flush=True)
            if relay_cut and data is not None and address in relay_cut:
                data = None
            holed = {barrier.peers.get(k) for k in hole['slots']} if time.perf_counter() < hole['until'] else ()
            if holed and data is not None and (address in holed or data.startswith(b'NGALIVE|')
                                               and data.split(b'|')[3:4] in [[b'%d' % k] for k in hole['slots']]):
                data = None
            if args.control_file and time.perf_counter() >= control['next']:   # the host's word (kick/resync)
                control['next'] = time.perf_counter() + CONTROL_POLL_S
                replies += read_control(time.perf_counter())
            if barrier.rate:   # the dynamic step rate's policy (a new entry rides the next permits; notices only)
                replies += barrier.rate_poll(time.perf_counter())
                pace.step_s = 1/barrier.tick_hz
            if lane is not None:   # the bulk lane's datagrams never reach the barrier (records beside the inputs)
                if data is not None and data[:4] in (b'NGBL', b'NGBR'):
                    try:
                        replies += lane.receive(data, address, barrier, time.perf_counter())
                    except Exception as error:   # noqa: BLE001 - as the barrier's: dropped and logged
                        packet_errors.note(error, barrier.released)
                    data = None
                replies += lane.due(barrier, time.perf_counter())
                for notice in lane.take_notices():
                    print(notice, flush=True)
            if data is not None:
                try:
                    if getattr(barrier, 'merkle_resync', None) and data.startswith(X4MR_MAGIC):
                        replies += barrier.merkle_resync.receive(data, address)
                    elif getattr(barrier, 'split_attention', None) and data[:4] in X4SA_MAGICS:
                        replies += barrier.split_attention.receive(data, address)
                    else:
                        replies += barrier.receive(data, address, time.perf_counter())
                except Exception as error:   # noqa: BLE001 - one datagram's fault: dropped and logged, the others served
                    packet_errors.note(error, barrier.released)
            elif not replies and not direct and not barrier.notices and (barrier.released, barrier.failed, barrier.done) == last:
                continue
            notices = barrier.take_notices()
            for notice in notices:
                print(notice, flush=True)
            # An action can fail on the first admitted UI callback. Preserve its
            # proposals before releasing the clients, even inside the one-second
            # periodic checkpoint interval. Never infer missing commands later.
            command_release = any(packet.startswith((b'NGGO|2|', b'NGGO|3|')) for _,packet in replies) and any(
                row.get('command', '00000000') != '00000000' or row.get('blob', '') != ''
                for row in barrier.states.get(barrier.released, {}).values()) or any(
                permit_carries_inputs(packet) for _,packet in replies)
            if journal and barrier.released > journaled:
                for tick in range(journaled+1, barrier.released+1):
                    line = {'tick': tick, 'released_at': round(barrier.released_at.get(tick, 0), 6), 'rows': barrier.states.get(tick, {}),
                            'arrived': {s: round(at, 6) for s, at in barrier.slot_arrivals.get(tick, {}).items()}}
                    if wire: line['sigs'] = wire.journal_sigs(tick)  # every released record stays verifiable
                    stands.timed('journal', journal.write, tick, json.dumps(line, separators=(',', ':'))+'\n',
                                 barrier.mismatches[0] if barrier.mismatches else None)
                stands.timed('journal', journal.flush)
                for notice in journal.notices:
                    print(notice, flush=True)
                journal.notices.clear()
                journaled = barrier.released
                if barrier.keep_going:
                    barrier.prune(min(journaled, fed))   # (fed: the pace rows read the ticks before)
            elif command_release and not journal:
                if write_report(False):
                    last_report = time.perf_counter()
            if barrier.released > fed:   # who held the steps: HITCH and PACE rows
                for tick in range(fed+1, barrier.released+1):
                    pace.feed(tick, barrier.released_at.get(tick), barrier.slot_arrivals.get(tick, {}))
                    timing.released(barrier.released_at.get(tick), barrier.slot_arrivals.get(tick, {}))
                fed = barrier.released
                for notice in pace.take_notices():
                    print(notice, flush=True)
                for timing_row in (timing.row(barrier.released, bool(delay)), stands.row(barrier.released),
                                   traffic.row(barrier.released, barrier.peers, time.perf_counter())):
                    if timing_row:
                        print(timing_row, flush=True)
            if args.sync_status and not wire:   # the sync view (presentation only): once a second
                replies += barrier.sync_packets(time.perf_counter())
            if wire:
                # Sealed per destination; permits carry every record signature and the relay's own.
                replies = [(dest, sealed) for dest, sealed in ((dest, wire.outbound(dest, packet)) for dest, packet in replies)
                           if sealed is not None]+direct
                wire.prune(barrier.released)
            if relay_cut:
                replies = [(dest, packet) for dest, packet in replies if dest not in relay_cut]
            if holed:
                replies = [(dest, packet) for dest, packet in replies if dest not in holed]
            for dest, packet in replies:
                # A departed peer must not prevent the other peer's STOP or retry (deliver
                # ignores its reset). Missing reports still cannot advance the gate.
                # --permit-copies: a permit goes out N times (the gate counts and drops duplicates).
                parts = barrier.datagrams(dest, packet) if is_permit(packet) and hasattr(barrier, 'datagrams') else (packet,)
                for _ in range(args.permit_copies if is_permit(packet) else 1):
                    for part in parts:
                        deliver(part, dest)
            status = (barrier.released, barrier.failed, barrier.done)
            if status != last:
                last = status
                # Rewriting the complete growing history every frame makes long
                # tests quadratic in disk/serialization work. Checkpoint once a
                # second (every 60 s with --input-journal, which holds every
                # released tick), immediately on stop/failure, atomic replace.
                now = time.perf_counter()
                final = bool(barrier.failed or barrier.done)
                if now-last_report >= checkpoint or final:
                    written = write_report(journal is not None and not final)
                    # Nothing follows the last report, so it waits out a reader.
                    for _ in range(20):
                        if written or not final:
                            break
                        time.sleep(0.1)
                        written = write_report(False)
                    if written:
                        last_report = now
                diverged = f' first_mismatch={barrier.mismatches[0]} mismatches={len(barrier.mismatches)}' if barrier.mismatches else ''
                print(f'NATIVE_GATE tick={barrier.released} failure={barrier.failed or "none"} done={barrier.done}{diverged}', flush=True)
            # Live status for desync watchers: at once on a notice or the end,
            # otherwise at most once a second.
            now = time.perf_counter()
            final = bool(barrier.failed or barrier.done)
            if args.status_file and (notices or (final and not final_written) or now-last_status >= 1):
                write_status(now, wait=final and not final_written)
                last_status, final_written = now, final
            if files is not None:
                for row in files.take_errors():
                    print(row, flush=True)
            # The host's resync with --sessions (the resync in place, test only): its end (RESYNC_END, every client left
            # or stopped) serves the next session on the same port, the continued game the same X4s load.
            if args.sessions and ((barrier.left and everyone_left(barrier)) or str(barrier.failed or '').startswith('resync_tick_')):
                all_left = True
                break
    finally:
        s.close()
        if beat:
            beat.over = True
        if files is not None:
            files.close()
            for row in files.take_errors():
                print(row, flush=True)
        print(stands.row(barrier.released, last=True), flush=True)
        print(traffic.row(barrier.released, barrier.peers, time.perf_counter(), last=True), flush=True)
        for notice in strangers.take_rows(time.perf_counter(), barrier.released, last=True):
            print(notice, flush=True)
        if journal:
            journal.close()
            if not full_written[0]:   # a journaled run's checkpoints are light: the full report once, at its end
                try: write_report(False)
                except Exception as error: print(f'NATIVE_GATE checkpoint not written: {error}', flush=True)
        if rendezvous:
            rendezvous[1].set()
            rendezvous[0].join(1)
            for r in rendezvous[3]: r.close()
    if all_left:
        print(f'NATIVE_GATE RELAY SESSION_OVER index={args.session_index} of={args.sessions} tick={barrier.released}', flush=True)
        if args.session_index < args.sessions:
            sys.argv = next_session(sys.argv, args.session_index)
            main()


if __name__ == '__main__': main()
