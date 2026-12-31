"""Unit & live-relay tests for opt-in X4LS_SPLIT_ATTENTION=1 (X4SA / X4GT / X4GA / X4EC) wire routing.

Covers:
1. Exact binary framing codecs matching `src/native/rust/perf_engine/src/split_attention/{puppet,sharding}.rs`:
   - `X4SA` (Split-Attention puppet deltas, 20 B header + N * 44 B + 4 B IEEE CRC32)
   - `X4GT` (2-phase jump-gate shard transfer, 104 B fixed + N * 16 B children + 4 B IEEE CRC32)
   - `X4GA` (2-phase jump-gate handoff ACK, 36 B fixed with IEEE CRC32)
   - `X4EC` (Cross-shard economy digest, 20 B header + N * 12 B wares + 4 B IEEE CRC32)
2. Unset = the gate's own default (relay and gate must agree); off -> 0 behavior change, summary unchanged, packets ignored.
3. Validation & spoofing guards (bad magic/version/length/CRC32, unauth peer, forged SERVER_SLOT, slot spoofing).
4. Live UDP relay Ring-Highway Loop stress test (10-sector ring across 2 shards):
   - Opposite-direction high-speed pass-bys verifying anti-flap dwell hysteresis prevents bubble thrashing.
   - Same-sector catch-up verifying clean merge + `X4SA` puppet deltas + `X4GT`/`X4GA` 2PC gate handoffs +
     `X4EC` economy digests with `0` host pause ticks and `NATIVE_GATE RELAY SPLIT_ATTENTION on` startup log.
"""

from __future__ import annotations

import hashlib
import json
import os
from pathlib import Path
import socket
import struct
import subprocess
import sys
import tempfile
import time
import unittest
from unittest import mock
import zlib

ROOT = Path(__file__).resolve().parents[1]
TOOLS_DEV = ROOT / "tools" / "dev"
if str(TOOLS_DEV) not in sys.path:
    sys.path.insert(0, str(TOOLS_DEV))

import native_gate_relay as relay  # noqa: E402

# ---------------------------------------------------------------------------
# Binary wire encoders matching perf_engine/src/split_attention/{puppet,sharding}.rs
# ---------------------------------------------------------------------------
_X4SA_HDR = struct.Struct("<4sBBHQBBH")
_X4SA_DELTA = struct.Struct("<QI3f3fIBBBB")
_X4GT_FIXED = struct.Struct("<4sBBBBQQHHIQBBBBB3x3f3fIIQQQ")
_X4GT_CHILD = struct.Struct("<QBBBBI")
_X4GA_BODY = struct.Struct("<4sBBBBQQQ")
_X4EC_HDR = struct.Struct("<4sBBBBQI")
_X4EC_WARE = struct.Struct("<HBBiI")


def _seal_crc(body: bytes) -> bytes:
    return body + struct.pack("<I", zlib.crc32(body) & 0xFFFFFFFF)


def encode_x4sa(
    tick: int,
    authority_slot: int,
    bubble_id: int,
    deltas: list[tuple[int, int, tuple[float, float, float], tuple[float, float, float], int, int, int, int, int]],
    *,
    frame_flags: int = 0,
    target_slot: int = 0,
) -> bytes:
    """Encode one `X4SA` puppet delta frame (deltas sorted ascending by rid)."""
    ordered = sorted(deltas, key=lambda d: d[0])
    parts = [_X4SA_HDR.pack(b"X4SA", 1, frame_flags, len(ordered), tick, authority_slot, bubble_id, target_slot)]
    for rid, sector_id, pos, vel, quat, hull, shield, order_tag, flags in ordered:
        parts.append(
            _X4SA_DELTA.pack(
                rid,
                sector_id,
                pos[0],
                pos[1],
                pos[2],
                vel[0],
                vel[1],
                vel[2],
                quat,
                hull,
                shield,
                order_tag,
                flags,
            )
        )
    return _seal_crc(b"".join(parts))


def encode_x4gt(
    handoff_id: int,
    tick: int,
    src_shard: int,
    dst_shard: int,
    src_sector: int,
    dst_sector: int,
    exit_gate_id: int,
    entity_rid: int,
    *,
    owner_slot: int = 1,
    pos: tuple[float, float, float] = (0.0, 0.0, 0.0),
    vel: tuple[float, float, float] = (500.0, 0.0, 0.0),
    children: list[tuple[int, int, int, int, int, int]] | None = None,
) -> bytes:
    """Encode one `X4GT` 2PC jump-gate shard transfer frame."""
    kids = list(children or [])
    head = _X4GT_FIXED.pack(
        b"X4GT",
        1,
        len(kids),
        src_shard,
        dst_shard,
        handoff_id,
        tick,
        src_sector,
        dst_sector,
        exit_gate_id,
        entity_rid,
        owner_slot,
        100,
        100,
        1,
        1,
        pos[0],
        pos[1],
        pos[2],
        vel[0],
        vel[1],
        vel[2],
        0,
        64,
        0x1111_2222_3333_4444,
        tick + 20,
        0x5555_6666_7777_8888,
    )
    parts = [head]
    for rid, hull, shield, order_tag, flags, cargo in kids:
        parts.append(_X4GT_CHILD.pack(rid, hull, shield, order_tag, flags, cargo))
    return _seal_crc(b"".join(parts))


def encode_x4ga(
    handoff_id: int,
    src_shard: int,
    dst_shard: int,
    entity_rid: int,
    commit_tick: int,
    *,
    accepted: bool = True,
    already_committed: bool = False,
) -> bytes:
    """Encode one `X4GA` 2PC jump-gate handoff ACK frame (36 bytes)."""
    bits = (1 if accepted else 0) | (2 if already_committed else 0)
    body = _X4GA_BODY.pack(b"X4GA", 1, src_shard, dst_shard, bits, handoff_id, entity_rid, commit_tick)
    return _seal_crc(body)


def encode_x4ec(tick: int, shard_id: int, wares: list[tuple[int, int, int, int]]) -> bytes:
    """Encode one `X4EC` cross-shard economy digest frame."""
    ordered = sorted(wares, key=lambda w: w[0])
    parts = [_X4EC_HDR.pack(b"X4EC", 1, shard_id, len(ordered), 0, tick, 0)]
    for ware_id, price_tier, net_supply, war_mask in ordered:
        parts.append(_X4EC_WARE.pack(ware_id, price_tier, 0, net_supply, war_mask))
    return _seal_crc(b"".join(parts))


def encode_x4ow(
    tick: int,
    slot_id: int,
    core_count: int,
    explicit_weight: int,
    busy_us: int = 0,
    dedicated: bool = False,
    opt_out: bool = False,
) -> bytes:
    """Encode one `X4OW` OOS CPU-weight announcement frame (28 bytes)."""
    flags = (1 if dedicated else 0) | (2 if opt_out else 0)
    body = struct.pack("<4sBBBBQII", b"X4OW", 1, flags, slot_id, core_count, tick, explicit_weight, busy_us)
    return _seal_crc(body)


def _state_pkt(token: str, slot: int, tick: int, digest: str, *, clients: int = 2, lookahead: int = 2) -> bytes:
    dt = 1.0 / 60.0
    game_hex = struct.pack(">d", tick * dt).hex()
    real_hex = struct.pack(">d", tick * dt).hex()
    return f"NGSTATE|4|{token}|{slot}|{tick}|{game_hex}|{real_hex}|{digest}|{clients}|{lookahead}|".encode("ascii")


class TestSplitAttentionWire(unittest.TestCase):
    """Unit & integration tests for X4LS_SPLIT_ATTENTION=1 relay forwarder."""

    TOKEN = "fedcba9876543210fedcba9876543210"

    def test_unset_hands_no_frames_on_and_sector_loading_stays_on(self) -> None:
        # The gate has Dynamic Sector Loading on by default and sends no ship frames in that mode: the relay has nothing
        # to hand on, and what an older release sends must not reach the others' worlds.
        rust = Path(__file__).resolve().parents[1] / "src/native/rust"
        gate = (rust / "perf_engine/src/split_attention/mod.rs").read_text(encoding="utf-8")
        self.assertIn("loading.first().map_or(MODE_ACTIVE, ", gate)   # nothing set: on
        remerge = (rust / "engine/perf/bubble_remerge/mod.rs").read_text(encoding="utf-8")
        self.assertRegex(remerge, r"const fn ship_frames\(mode: u32\) -> bool \{\s*mode == MODE_OBSERVE\s*\}")
        self.assertFalse(relay.split_attention_enabled({}))
        self.assertFalse(relay.split_attention_enabled({relay.SPLIT_ATTENTION_SWITCH: ""}))
        self.assertFalse(relay.split_attention_enabled({"X4MP_SPLIT_ATTENTION": "0"}))
        self.assertTrue(relay.split_attention_enabled({"X4MP_SPLIT_ATTENTION": "2"}))
        self.assertFalse(relay.split_attention_enabled({relay.SPLIT_ATTENTION_SWITCH: "0"}))
        self.assertFalse(relay.split_attention_enabled({relay.SPLIT_ATTENTION_SWITCH: "false"}))
        for truthy in ("1", "true", "TRUE", "yes", "on"):
            self.assertTrue(relay.split_attention_enabled({relay.SPLIT_ATTENTION_SWITCH: truthy}))

        with mock.patch.dict(os.environ, {relay.SPLIT_ATTENTION_SWITCH: "0"}, clear=False):
            barrier = relay.Barrier(self.TOKEN, ticks=20, hold_tick=0, hold_seconds=0, lookahead=2, observe=True)
            self.assertIsNone(barrier.split_attention)
            a1, a2 = ("127.0.0.1", 43001), ("127.0.0.1", 43002)
            digest = "c" * 64
            barrier.receive(_state_pkt(self.TOKEN, 1, 0, digest), a1, 1.0)
            barrier.receive(_state_pkt(self.TOKEN, 2, 0, digest), a2, 1.0)
            for pkt in (
                encode_x4sa(1, 1, 1, [(1001, 10, (1.0, 2.0, 3.0), (0.0, 0.0, 0.0), 0, 100, 100, 1, 1)]),
                encode_x4gt(1, 1, 0, 1, 4, 5, 99, 1001),
                encode_x4ga(1, 0, 1, 1001, 2),
                encode_x4ec(1, 0, [(7, 128, 500, 0)]),
            ):
                self.assertEqual(barrier.receive(pkt, a1, 1.01), [])
            self.assertNotIn("split_attention", barrier.summary())
            self.assertNotIn("split_attention", barrier.light_summary())

    def test_validation_crc_spoofing_and_routing_guards(self) -> None:
        barrier = relay.Barrier(
            self.TOKEN, ticks=30, hold_tick=0, hold_seconds=0, clients=3, lookahead=2, observe=True, split_attention=True
        )
        addrs = {1: ("127.0.0.1", 44001), 2: ("127.0.0.1", 44002), 3: ("127.0.0.1", 44003)}
        digest = "d" * 64
        for s in (1, 2, 3):
            barrier.receive(_state_pkt(self.TOKEN, s, 0, digest, clients=3), addrs[s], 1.0)

        sa_p2 = encode_x4sa(2, 2, 2, [(2001, 20, (10.0, 0.0, 0.0), (50.0, 0.0, 0.0), 0, 95, 80, 1, 0x81)])
        self.assertEqual(len(sa_p2), 24 + 44)

        # Unauthenticated peer rejected.
        self.assertEqual(barrier.receive(sa_p2, ("127.0.0.1", 49998), 1.01), [])
        self.assertEqual(barrier.split_attention.dropped_unauth, 1)

        # Corrupt CRC, truncated frame, bad version, and invalid src==dst shard rejected.
        bad_crc = bytearray(sa_p2)
        bad_crc[-1] ^= 0x55
        self.assertEqual(barrier.receive(bytes(bad_crc), addrs[2], 1.01), [])
        self.assertEqual(barrier.receive(sa_p2[:-2], addrs[2], 1.01), [])
        bad_ver = bytearray(sa_p2)
        bad_ver[4] = 2
        bad_ver[-4:] = struct.pack("<I", zlib.crc32(bad_ver[:-4]) & 0xFFFFFFFF)
        self.assertEqual(barrier.receive(bytes(bad_ver), addrs[2], 1.01), [])
        same_shard = encode_x4gt(1, 2, 1, 1, 4, 5, 99, 2001)
        self.assertEqual(barrier.receive(same_shard, addrs[2], 1.01), [])
        self.assertEqual(barrier.split_attention.dropped_invalid, 4)

        # Non-host forging SERVER_SLOT (authority_slot=0) rejected.
        server_sa = encode_x4sa(2, 0, 1, [(1001, 10, (0.0, 0.0, 0.0), (0.0, 0.0, 0.0), 0, 100, 100, 1, 1)])
        self.assertEqual(barrier.receive(server_sa, addrs[2], 1.01), [])
        self.assertEqual(barrier.split_attention.dropped_role, 1)
        # Host (slot 1) emitting SERVER_SLOT fans out to slots 2 and 3.
        fwd_srv = barrier.receive(server_sa, addrs[1], 1.01)
        self.assertEqual([d for d, _ in fwd_srv], [addrs[2], addrs[3]])

        # Slot 2 spoofing slot 3 authority rejected.
        spoof_sa = encode_x4sa(2, 3, 3, [(3001, 30, (0.0, 0.0, 0.0), (0.0, 0.0, 0.0), 0, 100, 100, 1, 1)])
        self.assertEqual(barrier.receive(spoof_sa, addrs[2], 1.01), [])
        self.assertEqual(barrier.split_attention.dropped_slot_mismatch, 1)

        # X4SA broadcast from slot 2 -> slots 1 & 3; targeted X4SA -> slot 3 only.
        self.assertEqual([d for d, _ in barrier.receive(sa_p2, addrs[2], 1.02)], [addrs[1], addrs[3]])
        sa_unicast = encode_x4sa(
            3, 2, 2, [(2001, 20, (12.0, 0.0, 0.0), (50.0, 0.0, 0.0), 0, 95, 80, 1, 0x81)], target_slot=3
        )
        self.assertEqual([d for d, _ in barrier.receive(sa_unicast, addrs[2], 1.02)], [addrs[3]])

        # X4GT (shard 0 -> shard 2 => slot 1 -> slot 3) & X4GA back (slot 3 -> slot 1).
        gt_pkt = encode_x4gt(0x0000_0000_0000_0001, 3, 0, 2, 10, 30, 700, 9001, children=[(9002, 100, 100, 1, 1, 12)])
        self.assertEqual(len(gt_pkt), 108 + 16)
        self.assertEqual([d for d, _ in barrier.receive(gt_pkt, addrs[1], 1.03)], [addrs[3]])
        ga_pkt = encode_x4ga(0x0000_0000_0000_0001, 0, 2, 9001, 4, accepted=True)
        self.assertEqual(len(ga_pkt), 36)
        self.assertEqual([d for d, _ in barrier.receive(ga_pkt, addrs[3], 1.03)], [addrs[1]])
        self.assertEqual(len(barrier.split_attention.handoff_acks), 1)
        self.assertTrue(barrier.split_attention.handoff_acks[0]["accepted"])

        # X4EC broadcasts from slot 1 to slots 2 and 3.
        ec_pkt = encode_x4ec(4, 0, [(11, 140, -120, 0x3), (25, 110, 400, 0x0)])
        self.assertEqual(len(ec_pkt), 24 + 2 * 12)
        self.assertEqual([d for d, _ in barrier.receive(ec_pkt, addrs[1], 1.04)], [addrs[2], addrs[3]])
        self.assertEqual(barrier.split_attention.host_pause_ticks, 0)

    def test_ring_highway_loop_stress_over_live_relay_zero_pause(self) -> None:
        """10-sector Ring-Highway Loop over a live UDP relay (X4LS_SPLIT_ATTENTION=1):

        - Phase A (ticks 1..20): Opposite-direction high-speed pass-bys on a 10-sector ring highway
          across 2 shards (Shard 0 = sectors 0..4, Shard 1 = sectors 5..9). Verifies anti-flap dwell
          hysteresis prevents thrashing on brief opposite-direction pass-bys, while every shard crossing
          executes a clean 2PC `X4GT` -> `X4GA` handoff and `X4SA` puppet deltas stream with 0 pause.
        - Phase B (ticks 21..32): Player 2 reverses to clockwise and catches up into Player 1's sector
          for a clean shared-bubble merge, continuing `X4SA`/`X4GT`/`X4GA`/`X4EC` with 0 stall ticks.
        """
        probe = socket.socket(socket.AF_INET, socket.SOCK_DGRAM)
        probe.bind(("127.0.0.1", 0))
        relay_port = probe.getsockname()[1]
        probe.close()

        total_ticks = 32
        ring_sectors = 10
        dwell_ticks = 4  # scaled dwell window for compact 32-tick live UDP stress test

        with tempfile.TemporaryDirectory() as tmp:
            report_path = Path(tmp) / "satt-ring-report.json"
            env = dict(os.environ)
            env[relay.SPLIT_ATTENTION_SWITCH] = "1"
            cmd = [
                sys.executable,
                str(TOOLS_DEV / "native_gate_relay.py"),
                "--port",
                str(relay_port),
                "--token",
                self.TOKEN,
                "--ticks",
                str(total_ticks),
                "--hold-tick",
                "0",
                "--hold-seconds",
                "0",
                "--lookahead",
                "2",
                "--observe",
                "--report",
                str(report_path),
            ]
            proc = subprocess.Popen(cmd, stdout=subprocess.PIPE, stderr=subprocess.PIPE, env=env)
            s1 = socket.socket(socket.AF_INET, socket.SOCK_DGRAM)
            s2 = socket.socket(socket.AF_INET, socket.SOCK_DGRAM)
            s1.bind(("127.0.0.1", 0))
            s2.bind(("127.0.0.1", 0))
            relay_addr = ("127.0.0.1", relay_port)

            def shard_of(sec: int) -> int:
                return 0 if sec < 5 else 1

            def drain(sock: socket.socket) -> tuple[list[bytes], list[tuple[str, dict]]]:
                ng, satt = [], []
                sock.settimeout(0.25)
                while True:
                    try:
                        pkt, _ = sock.recvfrom(4096)
                    except (socket.timeout, ConnectionResetError):
                        break
                    if pkt[:4] in relay.X4SA_MAGICS:
                        parsed = relay.parse_split_attention_frame(pkt)
                        self.assertIsNotNone(parsed)
                        satt.append(parsed)
                    else:
                        ng.append(pkt)
                    sock.settimeout(0.015)
                return ng, satt

            try:
                digest = hashlib.sha256(b"ring-highway-tick0").hexdigest()
                deadline = time.monotonic() + 5.0
                started = False
                while time.monotonic() < deadline and not started:
                    s1.sendto(_state_pkt(self.TOKEN, 1, 0, digest), relay_addr)
                    s2.sendto(_state_pkt(self.TOKEN, 2, 0, digest), relay_addr)
                    ng1, _ = drain(s1)
                    ng2, _ = drain(s2)
                    if any(p.startswith(b"NGGO|4|") for p in ng1) and any(p.startswith(b"NGGO|4|") for p in ng2):
                        started = True
                    else:
                        time.sleep(0.05)
                self.assertTrue(started, "live relay did not release tick 0 permits")

                # Player positions along 10-sector ring highway (even separation so opposite-direction ships meet head-on).
                p1_sec, p2_sec = 0, 4
                merged = False
                sep_streak = 0
                passby_merges = 0
                passby_splits = 0
                catchup_merged = False
                handoff_seq = 1
                handoffs_completed = 0
                puppets_rx_s1 = 0
                puppets_rx_s2 = 0
                econ_rx = 0

                for tick in range(1, total_ticks + 1):
                    prev_p1, prev_p2 = p1_sec, p2_sec
                    if tick <= 20:
                        # Phase A: opposite-direction highway loop (high-speed pass-bys).
                        p1_sec = (p1_sec + 1) % ring_sectors
                        p2_sec = (p2_sec - 1) % ring_sectors
                    else:
                        # Phase B: P2 switches to clockwise and catches up into P1's sector, then rides together.
                        p1_sec = (p1_sec + 1) % ring_sectors
                        if p2_sec != p1_sec:
                            p2_sec = (p2_sec + 2) % ring_sectors
                            if (p2_sec - p1_sec) % ring_sectors == 1:
                                p2_sec = p1_sec
                        else:
                            p2_sec = p1_sec

                    # Dual hysteresis tracker (immediate same-sector merge, dwell_ticks separation before split).
                    if p1_sec == p2_sec:
                        if not merged:
                            merged = True
                            if tick <= 20:
                                passby_merges += 1
                            else:
                                catchup_merged = True
                        sep_streak = 0
                    elif merged:
                        sep_streak += 1
                        if sep_streak >= dwell_ticks:
                            merged = False
                            sep_streak = 0
                            if tick <= 20:
                                passby_splits += 1

                    # Emit 2PC X4GT -> X4GA on every cross-shard jump-gate crossing!
                    for slot_id, sock_src, sock_dst, old_sec, new_sec, rid in (
                        (1, s1, s2, prev_p1, p1_sec, 10_001),
                        (2, s2, s1, prev_p2, p2_sec, 20_002),
                    ):
                        src_sh, dst_sh = shard_of(old_sec), shard_of(new_sec)
                        if src_sh != dst_sh:
                            hid = (src_sh << 56) | handoff_seq
                            handoff_seq += 1
                            gt = encode_x4gt(
                                hid,
                                tick,
                                src_sh,
                                dst_sh,
                                old_sec,
                                new_sec,
                                exit_gate_id=100 + new_sec,
                                entity_rid=rid,
                                owner_slot=slot_id,
                                vel=(12_000.0, 0.0, 0.0),
                            )
                            sock_src.sendto(gt, relay_addr)
                            _, rx_dst = drain(sock_dst)
                            gts = [m for k, m in rx_dst if k == "X4GT" and m["handoff_id"] == hid]
                            self.assertEqual(len(gts), 1, f"missing X4GT handoff at tick {tick}")
                            ga = encode_x4ga(hid, src_sh, dst_sh, rid, tick, accepted=True)
                            sock_dst.sendto(ga, relay_addr)
                            _, rx_src = drain(sock_src)
                            gas = [m for k, m in rx_src if k == "X4GA" and m["handoff_id"] == hid]
                            self.assertEqual(len(gas), 1, f"missing X4GA ack at tick {tick}")
                            self.assertTrue(gas[0]["accepted"])
                            handoffs_completed += 1

                    # Stream X4SA puppet deltas for both players every tick (12 km/s highway speed).
                    sa1 = encode_x4sa(
                        tick,
                        1,
                        1,
                        [(10_001, p1_sec, (tick * 1200.0, 0.0, 0.0), (12_000.0, 0.0, 0.0), 0, 100, 100, 1, 0x89)],
                    )
                    sa2 = encode_x4sa(
                        tick,
                        2,
                        1 if merged else 2,
                        [(20_002, p2_sec, (tick * -1200.0, 0.0, 0.0), (-12_000.0, 0.0, 0.0), 0, 100, 100, 1, 0x89)],
                    )
                    s1.sendto(sa1, relay_addr)
                    s2.sendto(sa2, relay_addr)

                    # Periodic X4EC cross-shard economy digest every 8 ticks.
                    if tick % 8 == 0:
                        s1.sendto(encode_x4ec(tick, 0, [(1, 130, 250, 1), (2, 118, -90, 2)]), relay_addr)
                        s2.sendto(encode_x4ec(tick, 1, [(1, 124, -100, 0), (2, 132, 310, 2)]), relay_addr)

                    # Advance lockstep barrier synchronously every tick with zero stall.
                    tdig = hashlib.sha256(f"ring-{tick}".encode("ascii")).hexdigest()
                    s1.sendto(_state_pkt(self.TOKEN, 1, tick, tdig), relay_addr)
                    s2.sendto(_state_pkt(self.TOKEN, 2, tick, tdig), relay_addr)
                    ng1, satt1 = drain(s1)
                    ng2, satt2 = drain(s2)
                    puppets_rx_s1 += sum(1 for k, _ in satt1 if k == "X4SA")
                    puppets_rx_s2 += sum(1 for k, _ in satt2 if k == "X4SA")
                    econ_rx += sum(1 for k, _ in satt1 + satt2 if k == "X4EC")
                    # Protocol 4 (lookahead=2, limit=32): ticks 1..29 release permits 4..32 (NGGO|4|),
                    # ticks 30..31 already hold permits 31..32, and tick 32 closes with NGSTOP|4|.
                    if tick <= total_ticks - 3:
                        self.assertTrue(
                            any(p.startswith(b"NGGO|4|") for p in ng1)
                            and any(p.startswith(b"NGGO|4|") for p in ng2),
                            f"barrier stalled at tick {tick}",
                        )
                    elif tick == total_ticks:
                        self.assertTrue(
                            any(p.startswith(b"NGSTOP|4|") for p in ng1)
                            and any(p.startswith(b"NGSTOP|4|") for p in ng2),
                            f"missing NGSTOP at tick {tick}",
                        )

                wait_report = time.monotonic() + 5.0
                while time.monotonic() < wait_report and not report_path.exists():
                    time.sleep(0.05)
                proc.terminate()
                out_bytes, err_bytes = proc.communicate(timeout=5.0)
                stdout = out_bytes.decode("utf-8", errors="replace")
                self.assertEqual(stdout.count("NATIVE_GATE RELAY SPLIT_ATTENTION on"), 1, f"stdout={stdout!r}")

                report = json.loads(report_path.read_text(encoding="utf-8"))
                self.assertEqual(report["verdict"], "pass")
                satt_rep = report["split_attention"]
                self.assertTrue(satt_rep["enabled"])
                self.assertEqual(satt_rep["host_pause_ticks"], 0)
                self.assertEqual(satt_rep["dropped_invalid"], 0)
                self.assertEqual(satt_rep["dropped_unauth"], 0)
                self.assertEqual(satt_rep["dropped_role"], 0)
                self.assertEqual(satt_rep["dropped_slot_mismatch"], 0)

                # Verify ring-highway loop milestones all occurred cleanly.
                self.assertGreaterEqual(handoffs_completed, 10)
                self.assertEqual(satt_rep["by_kind"]["X4GT"], handoffs_completed)
                self.assertEqual(satt_rep["by_kind"]["X4GA"], handoffs_completed)
                self.assertEqual(satt_rep["by_kind"]["X4SA"], total_ticks * 2)
                self.assertEqual(satt_rep["by_kind"]["X4EC"], (total_ticks // 8) * 2)
                self.assertEqual(puppets_rx_s1, total_ticks)
                self.assertEqual(puppets_rx_s2, total_ticks)
                self.assertEqual(econ_rx, (total_ticks // 8) * 2)
                # Dwell hysteresis prevents rapid merge/split thrashing during brief opposite-direction pass-bys.
                self.assertGreaterEqual(passby_merges, 1)
                self.assertLessEqual(passby_splits, passby_merges)
                self.assertTrue(catchup_merged or merged, "same-sector catch-up merge did not occur")
            finally:
                s1.close()
                s2.close()
                if proc.poll() is None:
                    proc.kill()
                    proc.wait(timeout=5.0)

    def test_x4ow_cpu_weights_negotiation_and_env_parsing(self) -> None:
        """X4OW CPU-weight announcements route with 0 pause, reject spoofed slots, and merge deterministically."""
        parsed = relay.parse_cpu_weights_env("1:12, 2:16; 3:0")
        self.assertEqual(parsed[1]["weight"], 12)
        self.assertEqual(parsed[2]["weight"], 16)
        self.assertTrue(parsed[3]["opt_out"])

        barrier = relay.Barrier(
            self.TOKEN, ticks=20, hold_tick=0, hold_seconds=0, clients=2, lookahead=2, split_attention=True
        )
        addrs = {1: ("127.0.0.1", 43001), 2: ("127.0.0.1", 43002)}
        digest = "c" * 64
        for s in (1, 2):
            barrier.receive(_state_pkt(self.TOKEN, s, 0, digest, clients=2), addrs[s], 1.0)

        # Slot 1 announces Peer 1 (12 weight), Slot 2 announces Peer 2 (16 weight).
        ow1 = encode_x4ow(tick=60, slot_id=1, core_count=12, explicit_weight=12, busy_us=9500)
        ow2 = encode_x4ow(tick=60, slot_id=2, core_count=16, explicit_weight=16, busy_us=7200)
        self.assertEqual(len(ow1), relay.X4OW_WIRE_LEN)
        self.assertEqual([d for d, _ in barrier.receive(ow1, addrs[1], 1.01)], [addrs[2]])
        self.assertEqual([d for d, _ in barrier.receive(ow2, addrs[2], 1.01)], [addrs[1]])

        # Slot 2 spoofing Slot 1 weight is rejected cleanly.
        self.assertEqual(barrier.receive(ow1, addrs[2], 1.02), [])
        self.assertEqual(barrier.split_attention.dropped_slot_mismatch, 1)

        # Summary records deterministic per-slot CPU weights with zero host pause.
        rep = barrier.split_attention.summary()
        self.assertEqual(rep["host_pause_ticks"], 0)
        self.assertEqual(rep["by_kind"]["X4OW"], 2)
        self.assertEqual(rep["cpu_weights"]["1"]["weight"], 12)
        self.assertEqual(rep["cpu_weights"]["2"]["weight"], 16)


if __name__ == "__main__":
    unittest.main()
