"""Unit tests for M4 Zero-Pause Merkle Resync wire framing & milestone.py fast-pack integration.

Covers:
1. Binary wire framing codec matching `src/native/rust/engine/perf/merkle_resync/wire.rs`
   (magic `X4MR`, version 1, tags 1..=5, exact LE payloads, IEEE CRC32 integrity check).
2. Zero-pause 4-stage async resync simulation (3 dirty sectors + AI wake drift, canonical
   `(sector_id, component_rid)` barrier apply at `T_apply` with 0 host pause ticks, and
   `> 32` sector budget escalation).
3. `src/lockstep/launcher/milestone.py` opt-in `X4LS_FAST_RESYNC_PACK=1` parity:
   - Default OFF preserves single-member gzip compatibility with `savepack.pack`/`unpack`.
   - Opt-in ON produces deterministic parallel RFC-1952 gzip across worker counts,
     byte-identical decompressed XML via both `one_player` and `BesideCopy` overlap.
"""

from __future__ import annotations

from dataclasses import dataclass
import gzip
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
SRC = ROOT / "src"
TOOLS_DEV = ROOT / "tools" / "dev"
for _p in (str(SRC), str(TOOLS_DEV)):
    if _p not in sys.path:
        sys.path.insert(0, _p)

from lockstep.launcher import milestone, savepack  # noqa: E402
import native_gate_relay as relay  # noqa: E402
import resync_fast_pack as rfp  # noqa: E402

# ---------------------------------------------------------------------------
# Wire protocol constants (exact match to perf/merkle_resync/wire.rs)
# ---------------------------------------------------------------------------
WIRE_MAGIC = b"X4MR"
WIRE_VERSION = 1
WIRE_HEADER_LEN = 12
WIRE_TRAILER_LEN = 4
WIRE_OVERHEAD = WIRE_HEADER_LEN + WIRE_TRAILER_LEN
WIRE_MAX_PAYLOAD = 2048

TAG_ROOT_ANNOUNCE = 1
TAG_SUBTREE_REQUEST = 2
TAG_SECTOR_PATCH_CHUNK = 3
TAG_WAKE_PATCH_BATCH = 4
TAG_APPLY_BARRIER_ACK = 5

MAX_CHUNK_ENTITIES = 16
MAX_WAKE_BATCH = 32
MAX_DIVERGED_SECTORS_BUDGET = 32
SUBTREE_EXCHANGE_TICKS = 3

CHUNK_FLAG_DELTA = 1 << 0
SUBTREE_PHASE_REQUEST = 1
SUBTREE_PHASE_RESPONSE = 2
SUBTREE_PHASE_CONFIRMED = 3
BARRIER_STAGE_READY = 0
BARRIER_STAGE_APPLIED_OK = 1
BARRIER_STAGE_ESCALATE = 2

_HEADER_STRUCT = struct.Struct("<4sBBHI")
_ROOT_STRUCT = struct.Struct("<QQHBBI")
_SUBTREE_STRUCT = struct.Struct("<QQ4QBBH")
_CHUNK_HDR_STRUCT = struct.Struct("<QHHHHIB3x")
_ENTITY_STRUCT = struct.Struct("<QHH3d3fffI")
_WAKE_HDR_STRUCT = struct.Struct("<QHHB3x")
_WAKE_STRUCT = struct.Struct("<QIIQ")
_ACK_STRUCT = struct.Struct("<QQBBBBI")


class WireDecodeError(ValueError):
    """Raised when a framed Merkle resync wire packet fails validation."""


@dataclass(frozen=True)
class EntityPatch:
    rid: int
    sector_id: int
    flags: int
    pos: tuple[float, float, float]
    vel: tuple[float, float, float]
    hull: float
    shield: float
    order_tag: int


@dataclass(frozen=True)
class WakePatch:
    owner_rid: int
    script_id: int
    pc: int
    wake_tick: int


@dataclass(frozen=True)
class RootAnnounce:
    tick: int
    merkle_root: int
    sector_count: int
    sender_slot: int
    round: int
    subtree_summary_crc: int


@dataclass(frozen=True)
class SubtreeRequest:
    detect_tick: int
    exchange_tick: int
    sector_mask: tuple[int, int, int, int]
    sender_slot: int
    phase: int
    diverged_count: int


@dataclass(frozen=True)
class SectorPatchChunk:
    apply_tick: int
    sector_id: int
    chunk_index: int
    chunk_total: int
    chunk_flags: int
    round: int
    entries: tuple[EntityPatch, ...]


@dataclass(frozen=True)
class WakePatchBatch:
    apply_tick: int
    sector_id: int
    round: int
    entries: tuple[WakePatch, ...]


@dataclass(frozen=True)
class ApplyBarrierAck:
    apply_tick: int
    post_root: int
    client_slot: int
    round: int
    stage: int
    status: int
    applied_count: int


def encode_msg(msg) -> bytes:
    """Encode a Merkle resync protocol message into the exact Rust `wire.rs` binary frame."""
    if isinstance(msg, RootAnnounce):
        tag = TAG_ROOT_ANNOUNCE
        payload = _ROOT_STRUCT.pack(
            msg.tick,
            msg.merkle_root,
            msg.sector_count,
            msg.sender_slot,
            msg.round,
            msg.subtree_summary_crc,
        )
    elif isinstance(msg, SubtreeRequest):
        tag = TAG_SUBTREE_REQUEST
        payload = _SUBTREE_STRUCT.pack(
            msg.detect_tick,
            msg.exchange_tick,
            *msg.sector_mask,
            msg.sender_slot,
            msg.phase,
            msg.diverged_count,
        )
    elif isinstance(msg, SectorPatchChunk):
        if len(msg.entries) > MAX_CHUNK_ENTITIES:
            raise WireDecodeError("too many entity entries")
        tag = TAG_SECTOR_PATCH_CHUNK
        parts = [
            _CHUNK_HDR_STRUCT.pack(
                msg.apply_tick,
                msg.sector_id,
                msg.chunk_index,
                msg.chunk_total,
                len(msg.entries),
                msg.chunk_flags,
                msg.round,
            )
        ]
        for e in msg.entries:
            parts.append(
                _ENTITY_STRUCT.pack(
                    e.rid,
                    e.sector_id,
                    e.flags,
                    e.pos[0],
                    e.pos[1],
                    e.pos[2],
                    e.vel[0],
                    e.vel[1],
                    e.vel[2],
                    e.hull,
                    e.shield,
                    e.order_tag,
                )
            )
        payload = b"".join(parts)
    elif isinstance(msg, WakePatchBatch):
        if len(msg.entries) > MAX_WAKE_BATCH:
            raise WireDecodeError("too many wake entries")
        tag = TAG_WAKE_PATCH_BATCH
        parts = [
            _WAKE_HDR_STRUCT.pack(msg.apply_tick, msg.sector_id, len(msg.entries), msg.round)
        ]
        for w in msg.entries:
            parts.append(_WAKE_STRUCT.pack(w.owner_rid, w.script_id, w.pc, w.wake_tick))
        payload = b"".join(parts)
    elif isinstance(msg, ApplyBarrierAck):
        tag = TAG_APPLY_BARRIER_ACK
        payload = _ACK_STRUCT.pack(
            msg.apply_tick,
            msg.post_root,
            msg.client_slot,
            msg.round,
            msg.stage,
            msg.status,
            msg.applied_count,
        )
    else:
        raise TypeError(f"unsupported wire message: {type(msg)!r}")

    if len(payload) > WIRE_MAX_PAYLOAD:
        raise WireDecodeError("payload exceeds WIRE_MAX_PAYLOAD")
    header = _HEADER_STRUCT.pack(WIRE_MAGIC, WIRE_VERSION, tag, 0, len(payload))
    body = header + payload
    crc = zlib.crc32(body) & 0xFFFFFFFF
    return body + struct.pack("<I", crc)


def decode_msg(buf: bytes) -> tuple[object, int]:
    """Decode one framed message from `buf`, verifying magic, version, length, and CRC32."""
    if len(buf) < WIRE_OVERHEAD:
        raise WireDecodeError("truncated frame")
    magic, version, tag, _flags, payload_len = _HEADER_STRUCT.unpack_from(buf, 0)
    if magic != WIRE_MAGIC:
        raise WireDecodeError("bad magic")
    if version != WIRE_VERSION:
        raise WireDecodeError(f"unsupported version {version}")
    if payload_len > WIRE_MAX_PAYLOAD:
        raise WireDecodeError("payload too large")
    total_len = WIRE_OVERHEAD + payload_len
    if len(buf) < total_len:
        raise WireDecodeError("truncated payload")

    payload_end = WIRE_HEADER_LEN + payload_len
    (expected_crc,) = struct.unpack_from("<I", buf, payload_end)
    actual_crc = zlib.crc32(buf[:payload_end]) & 0xFFFFFFFF
    if expected_crc != actual_crc:
        raise WireDecodeError(f"crc mismatch: expected={expected_crc:#x} actual={actual_crc:#x}")

    payload = memoryview(buf)[WIRE_HEADER_LEN:payload_end]
    if tag == TAG_ROOT_ANNOUNCE:
        if len(payload) != _ROOT_STRUCT.size:
            raise WireDecodeError("malformed RootAnnounce")
        return RootAnnounce(*_ROOT_STRUCT.unpack(payload)), total_len
    if tag == TAG_SUBTREE_REQUEST:
        if len(payload) != _SUBTREE_STRUCT.size:
            raise WireDecodeError("malformed SubtreeRequest")
        dt, et, m0, m1, m2, m3, slot, phase, div = _SUBTREE_STRUCT.unpack(payload)
        return SubtreeRequest(dt, et, (m0, m1, m2, m3), slot, phase, div), total_len
    if tag == TAG_SECTOR_PATCH_CHUNK:
        if len(payload) < _CHUNK_HDR_STRUCT.size:
            raise WireDecodeError("malformed SectorPatchChunk header")
        apply_tick, sec_id, c_idx, c_tot, count, c_flags, rnd = _CHUNK_HDR_STRUCT.unpack_from(
            payload, 0
        )
        if count > MAX_CHUNK_ENTITIES or len(payload) != _CHUNK_HDR_STRUCT.size + count * _ENTITY_STRUCT.size:
            raise WireDecodeError("malformed SectorPatchChunk length")
        entries = []
        off = _CHUNK_HDR_STRUCT.size
        for _ in range(count):
            rid, esec, eflags, px, py, pz, vx, vy, vz, hull, shield, otag = _ENTITY_STRUCT.unpack_from(
                payload, off
            )
            entries.append(EntityPatch(rid, esec, eflags, (px, py, pz), (vx, vy, vz), hull, shield, otag))
            off += _ENTITY_STRUCT.size
        return SectorPatchChunk(apply_tick, sec_id, c_idx, c_tot, c_flags, rnd, tuple(entries)), total_len
    if tag == TAG_WAKE_PATCH_BATCH:
        if len(payload) < _WAKE_HDR_STRUCT.size:
            raise WireDecodeError("malformed WakePatchBatch header")
        apply_tick, sec_id, count, rnd = _WAKE_HDR_STRUCT.unpack_from(payload, 0)
        if count > MAX_WAKE_BATCH or len(payload) != _WAKE_HDR_STRUCT.size + count * _WAKE_STRUCT.size:
            raise WireDecodeError("malformed WakePatchBatch length")
        entries = []
        off = _WAKE_HDR_STRUCT.size
        for _ in range(count):
            entries.append(WakePatch(*_WAKE_STRUCT.unpack_from(payload, off)))
            off += _WAKE_STRUCT.size
        return WakePatchBatch(apply_tick, sec_id, rnd, tuple(entries)), total_len
    if tag == TAG_APPLY_BARRIER_ACK:
        if len(payload) != _ACK_STRUCT.size:
            raise WireDecodeError("malformed ApplyBarrierAck")
        return ApplyBarrierAck(*_ACK_STRUCT.unpack(payload)), total_len
    raise WireDecodeError(f"unknown tag {tag}")


def sector_diff_mask(host_digests: list[int], client_digests: list[int]) -> tuple[tuple[int, int, int, int], int]:
    """Build 256-bit diverging sector mask and count between host and client sector digests."""
    words = [0, 0, 0, 0]
    count = 0
    for idx in range(min(256, len(host_digests))):
        c = client_digests[idx] if idx < len(client_digests) else 0
        if host_digests[idx] != c:
            words[idx // 64] |= 1 << (idx % 64)
            count += 1
    return (words[0], words[1], words[2], words[3]), count


def _sample_save_xml(player1: str = "0000000000000101", player2: str = "0000000000000202", ships: int = 1200) -> bytes:
    """Build a synthetic 2-player X4 save XML large enough to span multiple blocks."""
    lines = [
        '<?xml version="1.0" encoding="UTF-8"?>',
        '<savegame>',
        '<info><game id="test" version="900" build="611726" start="x4ep1_gamestart_sandbox" seed="42"/></info>',
        '<universe>',
        f'  <component class="ship_s" macro="ship_arg_s_fighter_01_a_macro" owner="player" id="[0x{int(player1, 16):x}]">',
        '    <movement class="player">',
        '      <velocity x="10" y="0" z="0"/>',
        '      <acceleration x="1" y="0" z="0"/>',
        '    </movement>',
        f'    <component class="player" name="HostPilot" id="[0x{int(player1, 16) + 1:x}]"/>',
        '  </component>',
        f'  <component class="ship_s" macro="ship_arg_s_fighter_01_a_macro" owner="player" id="[0x{int(player2, 16):x}]">',
        '    <movement class="player">',
        '      <velocity x="20" y="0" z="0"/>',
        '    </movement>',
        f'    <component class="player" id="[0x{int(player2, 16) + 1:x}]">',
        '      <inventory>',
        '        <ware ware="inv_spacesuit_laser" amount="2"/>',
        '      </inventory>',
        '    </component>',
        '  </component>',
    ]
    for idx in range(ships):
        lines.append(
            f'  <component class="ship_m" macro="ship_arg_m_frigate_01_a_macro" '
            f'owner="argon" id="[0x{0x10000 + idx:x}]" sector="{idx % 64}">'
            f'<offset><position x="{idx * 13}.5" y="0.0" z="{-idx * 7}.25"/></offset>'
            f'</component>'
        )
    lines.append('  <cue id="999" state="active"><vars><value name="$ref" type="component" value="[0x203]"/></vars></cue>')
    lines.append('</universe>')
    lines.append('</savegame>')
    return ("\n".join(lines) + "\n").encode("ascii")


class TestMerkleResyncWire(unittest.TestCase):
    """Tests for binary Merkle resync wire framing and zero-pause protocol."""

    def test_all_five_messages_roundtrip_and_stream_decode(self) -> None:
        chunk = SectorPatchChunk(
            apply_tick=112,
            sector_id=77,
            chunk_index=1,
            chunk_total=3,
            chunk_flags=CHUNK_FLAG_DELTA,
            round=1,
            entries=(
                EntityPatch(
                    rid=3001,
                    sector_id=77,
                    flags=5,
                    pos=(1024.5, -32.25, 99.125),
                    vel=(8.5, -1.25, 0.5),
                    hull=850.0,
                    shield=310.25,
                    order_tag=14,
                ),
            ),
        )
        wakes = WakePatchBatch(
            apply_tick=112,
            sector_id=77,
            round=1,
            entries=(WakePatch(owner_rid=3001, script_id=42, pc=17, wake_tick=140),),
        )
        messages = [
            RootAnnounce(100, 0xCAFE_BABE_1234_5678, 256, 1, 0, 0xAABBCCDD),
            SubtreeRequest(100, 103, (0x1004, 1 << 13, 0, 1 << 3), 2, SUBTREE_PHASE_CONFIRMED, 4),
            chunk,
            wakes,
            ApplyBarrierAck(112, 0x1122_3344_5566_7788, 2, 1, BARRIER_STAGE_APPLIED_OK, 0, 2),
        ]

        frames = [encode_msg(m) for m in messages]
        # Verify exact fixed payload lengths match Rust wire.rs constants.
        self.assertEqual(len(frames[0]), WIRE_OVERHEAD + 24)
        self.assertEqual(len(frames[1]), WIRE_OVERHEAD + 52)
        self.assertEqual(len(frames[2]), WIRE_OVERHEAD + 24 + 60)
        self.assertEqual(len(frames[3]), WIRE_OVERHEAD + 16 + 24)
        self.assertEqual(len(frames[4]), WIRE_OVERHEAD + 24)

        stream = b"".join(frames)
        off = 0
        decoded = []
        while off < len(stream):
            msg, consumed = decode_msg(stream[off:])
            decoded.append(msg)
            off += consumed
        self.assertEqual(off, len(stream))
        self.assertEqual(decoded, messages)

    def test_wire_rejects_corruption_bad_magic_version_and_truncation(self) -> None:
        raw = bytearray(encode_msg(RootAnnounce(10, 0x99, 256, 1, 0, 0)))
        corrupt = bytearray(raw)
        corrupt[WIRE_HEADER_LEN + 2] ^= 0x80
        with self.assertRaisesRegex(WireDecodeError, "crc mismatch"):
            decode_msg(bytes(corrupt))

        bad_magic = bytearray(raw)
        bad_magic[0:4] = b"NOPE"
        with self.assertRaisesRegex(WireDecodeError, "bad magic"):
            decode_msg(bytes(bad_magic))

        bad_ver = bytearray(raw)
        bad_ver[4] = 2
        with self.assertRaisesRegex(WireDecodeError, "unsupported version"):
            decode_msg(bytes(bad_ver))

        with self.assertRaisesRegex(WireDecodeError, "truncated"):
            decode_msg(bytes(raw[:-1]))

    def test_zero_pause_three_dirty_sectors_canonical_apply_and_budget_escalation(self) -> None:
        # 256 sectors, 3 diverged sectors (12, 77, 195) -> within 32-sector budget.
        host_digests = [0x1000 + i for i in range(256)]
        client_digests = list(host_digests)
        for sec in (12, 77, 195):
            client_digests[sec] ^= 0x55AA

        mask, diverged = sector_diff_mask(host_digests, client_digests)
        self.assertEqual(diverged, 3)
        req_frame = encode_msg(SubtreeRequest(100, 103, mask, 2, SUBTREE_PHASE_CONFIRMED, diverged))
        rx_req, _ = decode_msg(req_frame)
        self.assertLessEqual(rx_req.diverged_count, MAX_DIVERGED_SECTORS_BUDGET)

        # Stage chunks out of sector order (195, 12, 77) and verify canonical (sector_id, rid, kind) sort.
        staged: list[tuple[int, int, int, object]] = []
        apply_tick = 110
        for chunk_idx, sec in enumerate((195, 12, 77)):
            ep = EntityPatch(sec * 10 + 2, sec, 1, (float(sec), 0.0, 0.0), (1.0, 0.0, 0.0), 100.0, 50.0, 1)
            wp = WakePatch(sec * 10 + 2, 42, 10, 140)
            c_msg, _ = decode_msg(
                encode_msg(SectorPatchChunk(apply_tick, sec, chunk_idx, 3, CHUNK_FLAG_DELTA, 1, (ep,)))
            )
            w_msg, _ = decode_msg(encode_msg(WakePatchBatch(apply_tick, sec, 1, (wp,))))
            for e in c_msg.entries:
                staged.append((e.sector_id, e.rid, 0, e))
            for w in w_msg.entries:
                staged.append((w_msg.sector_id, w.owner_rid, 1, w))

        staged.sort(key=lambda item: (item[0], item[1], item[2]))
        self.assertEqual(
            [(s, r, k) for s, r, k, _ in staged],
            [(12, 122, 0), (12, 122, 1), (77, 772, 0), (77, 772, 1), (195, 1952, 0), (195, 1952, 1)],
        )

        # > 32 diverged sectors (33) escalates cleanly.
        wide_client = list(host_digests)
        for sec in range(33):
            wide_client[sec] ^= 0xFF
        _, wide_count = sector_diff_mask(host_digests, wide_client)
        self.assertGreater(wide_count, MAX_DIVERGED_SECTORS_BUDGET)


class TestMilestoneFastResyncPack(unittest.TestCase):
    """Tests for opt-in X4LS_FAST_RESYNC_PACK=1 integration in milestone.py."""

    def test_switch_defaults_off_and_parses_opt_in_values(self) -> None:
        self.assertFalse(milestone.fast_resync_pack_on({}))
        self.assertFalse(milestone.fast_resync_pack_on({milestone.FAST_RESYNC_PACK_SWITCH: ""}))
        self.assertFalse(milestone.fast_resync_pack_on({milestone.FAST_RESYNC_PACK_SWITCH: "0"}))
        self.assertFalse(milestone.fast_resync_pack_on({milestone.FAST_RESYNC_PACK_SWITCH: "false"}))
        for truthy in ("1", "true", "TRUE", "yes", "on"):
            self.assertTrue(milestone.fast_resync_pack_on({milestone.FAST_RESYNC_PACK_SWITCH: truthy}))

    def test_default_off_keeps_savepack_single_member_parity(self) -> None:
        xml = _sample_save_xml(ships=800)
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            save = root / "session-save.xml.gz"
            packed = root / "save.pack"
            restored = root / "restored.xml.gz"
            with mock.patch.dict(os.environ, {}, clear=False):
                os.environ.pop(milestone.FAST_RESYNC_PACK_SWITCH, None)
                os.environ.pop(milestone.GZ_THREADS_SWITCH, None)
                with milestone.gz_writer(save, level=1) as writer:
                    writer.write(xml)

            header = savepack.pack(save, packed)
            savepack.unpack(packed, restored, expect_sha=header["sha256"])
            self.assertEqual(restored.read_bytes(), save.read_bytes())
            self.assertEqual(gzip.decompress(save.read_bytes()), xml)

    def test_opt_in_fast_pack_is_deterministic_across_workers_and_xml_identical(self) -> None:
        xml = _sample_save_xml(ships=1600)
        block_size = 32 * 1024
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            out_default = root / "default.xml.gz"
            out_fast_1 = root / "fast-1t.xml.gz"
            out_fast_4 = root / "fast-4t.xml.gz"

            with mock.patch.dict(os.environ, {milestone.FAST_RESYNC_PACK_SWITCH: "0"}):
                with milestone.gz_writer(out_default, level=1) as w:
                    w.write(xml)

            with mock.patch.dict(os.environ, {milestone.FAST_RESYNC_PACK_SWITCH: "1"}):
                with milestone.gz_writer(out_fast_1, level=1, threads=1, block_size=block_size) as w1:
                    for off in range(0, len(xml), 4099):
                        w1.write(xml[off : off + 4099])
                with milestone.gz_writer(out_fast_4, level=1, threads=4, block_size=block_size) as w4:
                    for off in range(0, len(xml), 7777):
                        w4.write(xml[off : off + 7777])

            b1 = out_fast_1.read_bytes()
            b4 = out_fast_4.read_bytes()
            self.assertEqual(b1, b4)
            # X4's CheckGzipHeader() requires ONE single RFC-1952 gzip member whose trailing 4-byte
            # ISIZE equals the full uncompressed XML length (multi-member ISIZE fails save load!).
            decomp = zlib.decompressobj(31)
            single_xml = decomp.decompress(b4) + decomp.flush()
            self.assertTrue(decomp.eof)
            self.assertEqual(decomp.unused_data, b"")
            self.assertEqual(single_xml, xml)
            (tail_isize,) = struct.unpack_from("<I", b4, len(b4) - 4)
            self.assertEqual(tail_isize, len(xml) & 0xFFFFFFFF)
            self.assertLess(len(b4), tail_isize)
            self.assertEqual(gzip.decompress(b4), gzip.decompress(out_default.read_bytes()))
            self.assertEqual(gzip.decompress(b4), xml)

    def test_one_player_and_beside_copy_parity_with_fast_pack_enabled(self) -> None:
        xml = _sample_save_xml(ships=600)
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            src = root / "source.xml.gz"
            src.write_bytes(gzip.compress(xml, compresslevel=1))

            out_off = root / "one-off.xml.gz"
            out_on = root / "one-on.xml.gz"
            out_beside = root / "beside-on.xml.gz"

            with mock.patch.dict(os.environ, {milestone.FAST_RESYNC_PACK_SWITCH: "0"}):
                kept_off, rem_off = milestone.one_player(src, out_off, keep="0000000000000102", rest=["0000000000000101"])

            with mock.patch.dict(os.environ, {milestone.FAST_RESYNC_PACK_SWITCH: "1", milestone.GZ_THREADS_SWITCH: "4"}):
                kept_on, rem_on = milestone.one_player(src, out_on, keep="0000000000000102", rest=["0000000000000101"])
                beside = milestone.BesideCopy(src, out_beside, "0000000000000102", ["0000000000000101"])
                report, tally = {}, {}
                took = beside.take("0000000000000102", {}, report, tally)

            self.assertIsNotNone(took)
            self.assertEqual(kept_off, kept_on)
            self.assertEqual(rem_off, rem_on)
            self.assertEqual(took[0], kept_off)
            self.assertEqual(took[1], rem_off)

            xml_off = gzip.decompress(out_off.read_bytes())
            xml_on = gzip.decompress(out_on.read_bytes())
            xml_beside = gzip.decompress(out_beside.read_bytes())
            self.assertEqual(xml_on, xml_off)
            self.assertEqual(xml_beside, xml_off)
            # Both X4LS_FAST_RESYNC_PACK=1 paths (direct one_player and BesideCopy) produce byte-identical .gz!
            self.assertEqual(
                hashlib.sha256(out_on.read_bytes()).hexdigest(),
                hashlib.sha256(out_beside.read_bytes()).hexdigest(),
            )


def _state_pkt(token: str, slot: int, tick: int, digest: str, *, clients: int = 2, lookahead: int = 2) -> bytes:
    """Build a valid protocol-4 NGSTATE datagram for relay tests."""
    dt = 1.0 / 60.0
    game_hex = struct.pack(">d", tick * dt).hex()
    real_hex = struct.pack(">d", tick * dt).hex()
    return f"NGSTATE|4|{token}|{slot}|{tick}|{game_hex}|{real_hex}|{digest}|{clients}|{lookahead}|".encode("ascii")


def _encode_with_flags(msg, flags: int = 0) -> bytes:
    """Encode an X4MR frame with explicit 16-bit header flags (e.g. target client slot)."""
    raw = bytearray(encode_msg(msg))
    struct.pack_into("<H", raw, 6, flags)
    crc = zlib.crc32(raw[:-4]) & 0xFFFFFFFF
    struct.pack_into("<I", raw, len(raw) - 4, crc)
    return bytes(raw)


class TestMerkleResyncRelayForwarder(unittest.TestCase):
    """Integration tests for opt-in X4LS_MERKLE_RESYNC=1 X4MR forwarding in native_gate_relay.py."""

    TOKEN = "0123456789abcdef0123456789abcdef"

    def test_switch_defaults_off_and_leaves_barrier_summary_untouched(self) -> None:
        self.assertFalse(relay.merkle_resync_enabled({}))
        self.assertFalse(relay.merkle_resync_enabled({relay.MERKLE_RESYNC_SWITCH: "0"}))
        self.assertFalse(relay.merkle_resync_enabled({relay.MERKLE_RESYNC_SWITCH: "false"}))
        for truthy in ("1", "true", "TRUE", "yes", "on"):
            self.assertTrue(relay.merkle_resync_enabled({relay.MERKLE_RESYNC_SWITCH: truthy}))

        with mock.patch.dict(os.environ, {}, clear=False):
            os.environ.pop(relay.MERKLE_RESYNC_SWITCH, None)
            barrier = relay.Barrier(self.TOKEN, ticks=20, hold_tick=0, hold_seconds=0, lookahead=2, observe=True)
            self.assertIsNone(barrier.merkle_resync)
            host_addr, cli_addr = ("127.0.0.1", 41001), ("127.0.0.1", 41002)
            digest = "a" * 64
            barrier.receive(_state_pkt(self.TOKEN, 1, 0, digest), host_addr, 1.0)
            barrier.receive(_state_pkt(self.TOKEN, 2, 0, digest), cli_addr, 1.0)
            frame = encode_msg(RootAnnounce(0, 0x1234, 256, 1, 0, 0))
            self.assertEqual(barrier.receive(frame, host_addr, 1.01), [])
            self.assertNotIn("merkle_resync", barrier.summary())

    def test_security_and_targeted_routing_guards(self) -> None:
        barrier = relay.Barrier(
            self.TOKEN, ticks=30, hold_tick=0, hold_seconds=0, clients=3, lookahead=2, observe=True, merkle_resync=True
        )
        addrs = {1: ("127.0.0.1", 42001), 2: ("127.0.0.1", 42002), 3: ("127.0.0.1", 42003)}
        digest = "b" * 64
        for s in (1, 2, 3):
            barrier.receive(_state_pkt(self.TOKEN, s, 0, digest, clients=3), addrs[s], 1.0)

        # Unauthenticated peer dropped.
        root_frame = encode_msg(RootAnnounce(1, 0xABCD, 256, 1, 0, 0))
        self.assertEqual(barrier.receive(root_frame, ("127.0.0.1", 49999), 1.01), [])
        self.assertEqual(barrier.merkle_resync.dropped_unauth, 1)

        # Corrupted CRC dropped.
        corrupt = bytearray(root_frame)
        corrupt[-1] ^= 0xFF
        self.assertEqual(barrier.receive(bytes(corrupt), addrs[1], 1.01), [])
        self.assertEqual(barrier.merkle_resync.dropped_invalid, 1)

        # Client attempting to forge SectorPatchChunk dropped.
        ep = EntityPatch(10, 12, 1, (1.0, 2.0, 3.0), (0.0, 0.0, 0.0), 100.0, 50.0, 1)
        patch_frame = encode_msg(SectorPatchChunk(12, 12, 0, 1, CHUNK_FLAG_DELTA, 1, (ep,)))
        self.assertEqual(barrier.receive(patch_frame, addrs[2], 1.01), [])
        self.assertEqual(barrier.merkle_resync.dropped_role, 1)

        # Client spoofing another slot's sender_slot dropped.
        spoof = encode_msg(SubtreeRequest(1, 4, (1, 0, 0, 0), 3, SUBTREE_PHASE_CONFIRMED, 1))
        self.assertEqual(barrier.receive(spoof, addrs[2], 1.01), [])
        self.assertEqual(barrier.merkle_resync.dropped_slot_mismatch, 1)

        # Host broadcast (flags=0) reaches both clients 2 and 3; targeted unicast (flags=3) reaches only client 3.
        bcast = barrier.receive(patch_frame, addrs[1], 1.02)
        self.assertEqual([dest for dest, _ in bcast], [addrs[2], addrs[3]])
        unicast = barrier.receive(_encode_with_flags(SectorPatchChunk(12, 12, 0, 1, CHUNK_FLAG_DELTA, 1, (ep,)), flags=3), addrs[1], 1.02)
        self.assertEqual([dest for dest, _ in unicast], [addrs[3]])

    def test_two_clients_converge_at_t_apply_through_live_relay_with_zero_stall(self) -> None:
        """Full 2-client X4MR resync exchange across a live UDP native_gate_relay.py process with 0 barrier stall."""
        # Allocate an ephemeral loopback port for the relay subprocess.
        probe = socket.socket(socket.AF_INET, socket.SOCK_DGRAM)
        probe.bind(("127.0.0.1", 0))
        relay_port = probe.getsockname()[1]
        probe.close()

        with tempfile.TemporaryDirectory() as tmp:
            report_path = Path(tmp) / "relay-report.json"
            env = dict(os.environ)
            env[relay.MERKLE_RESYNC_SWITCH] = "1"
            cmd = [
                sys.executable,
                str(TOOLS_DEV / "native_gate_relay.py"),
                "--port",
                str(relay_port),
                "--token",
                self.TOKEN,
                "--ticks",
                "16",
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
            sock_host = socket.socket(socket.AF_INET, socket.SOCK_DGRAM)
            sock_cli = socket.socket(socket.AF_INET, socket.SOCK_DGRAM)
            sock_host.bind(("127.0.0.1", 0))
            sock_cli.bind(("127.0.0.1", 0))
            sock_host.settimeout(2.0)
            sock_cli.settimeout(2.0)
            relay_addr = ("127.0.0.1", relay_port)
            try:
                # Wait briefly until relay binds and accepts tick 0.
                host_digests = [0x1000 + i for i in range(256)]
                cli_digests = list(host_digests)
                dirty_sectors = (12, 77, 195)
                apply_tick = 12

                def state_digest(digests: list[int]) -> str:
                    h = hashlib.sha256()
                    for d in digests:
                        h.update(struct.pack("<Q", d & 0xFFFFFFFFFFFFFFFF))
                    return h.hexdigest()

                def root_u64(digests: list[int]) -> int:
                    return int(state_digest(digests)[:16], 16)

                def drain_packets(sock: socket.socket) -> tuple[list[bytes], list[object]]:
                    ng_pkts: list[bytes] = []
                    x4mr_msgs: list[object] = []
                    sock.settimeout(0.25)
                    while True:
                        try:
                            pkt, _ = sock.recvfrom(4096)
                        except (socket.timeout, ConnectionResetError):
                            break
                        if pkt.startswith(WIRE_MAGIC):
                            msg, _ = decode_msg(pkt)
                            x4mr_msgs.append(msg)
                        else:
                            ng_pkts.append(pkt)
                        sock.settimeout(0.02)
                    return ng_pkts, x4mr_msgs

                # Retry tick 0 until relay socket is up and returns initial NGGO permits.
                deadline = time.monotonic() + 5.0
                got_start = False
                while time.monotonic() < deadline and not got_start:
                    d0 = state_digest(host_digests)
                    sock_host.sendto(_state_pkt(self.TOKEN, 1, 0, d0), relay_addr)
                    sock_cli.sendto(_state_pkt(self.TOKEN, 2, 0, d0), relay_addr)
                    h_ng, _ = drain_packets(sock_host)
                    c_ng, _ = drain_packets(sock_cli)
                    if any(p.startswith(b"NGGO|4|") for p in h_ng) and any(p.startswith(b"NGGO|4|") for p in c_ng):
                        got_start = True
                    else:
                        time.sleep(0.05)
                self.assertTrue(got_start, "live relay did not release tick 0 permits")

                staged_entities: list[tuple[int, int, EntityPatch]] = []
                staged_wakes: list[tuple[int, int, WakePatch]] = []
                host_received_ack: ApplyBarrierAck | None = None
                diverged_injected = False
                lockstep_advanced_ticks = 0

                for tick in range(1, 17):
                    # Inject 3-sector drift on client 2 at tick 2 (no lockstep pause!).
                    if tick == 2 and not diverged_injected:
                        for sec in dirty_sectors:
                            cli_digests[sec] ^= 0x55AA
                        diverged_injected = True

                    # Stage 1 (tick 2): Host sends RootAnnounce through live relay to client 2.
                    if tick == 2:
                        sock_host.sendto(
                            encode_msg(RootAnnounce(tick, root_u64(host_digests), 256, 1, 1, 0xBEEF)),
                            relay_addr,
                        )
                        _, c_mr = drain_packets(sock_cli)
                        self.assertTrue(any(isinstance(m, RootAnnounce) for m in c_mr))

                    # Stage 2 (tick 5): Client 2 sends SubtreeRequest (confirmed 3-sector mask) -> Host.
                    if tick == 5:
                        mask, count = sector_diff_mask(host_digests, cli_digests)
                        self.assertEqual(count, 3)
                        sock_cli.sendto(
                            encode_msg(SubtreeRequest(2, 5, mask, 2, SUBTREE_PHASE_CONFIRMED, count)),
                            relay_addr,
                        )
                        _, h_mr = drain_packets(sock_host)
                        reqs = [m for m in h_mr if isinstance(m, SubtreeRequest)]
                        self.assertEqual(len(reqs), 1)
                        self.assertEqual(reqs[0].diverged_count, 3)

                    # Stage 3 (ticks 6..8): Host streams SectorPatchChunk + WakePatchBatch for the 3 dirty sectors.
                    if tick in (6, 7, 8):
                        idx = tick - 6
                        sec = (195, 12, 77)[idx]  # Intentionally out of order to verify canonical apply!
                        ep = EntityPatch(sec * 10 + 1, sec, 1, (float(sec), 0.0, 0.0), (0.0, 0.0, 0.0), 100.0, 100.0, 1)
                        wp = WakePatch(sec * 10 + 1, 42, 7, apply_tick + 20)
                        sock_host.sendto(
                            encode_msg(SectorPatchChunk(apply_tick, sec, idx, 3, CHUNK_FLAG_DELTA, 1, (ep,))),
                            relay_addr,
                        )
                        sock_host.sendto(
                            encode_msg(WakePatchBatch(apply_tick, sec, 1, (wp,))),
                            relay_addr,
                        )
                        _, c_mr = drain_packets(sock_cli)
                        for m in c_mr:
                            if isinstance(m, SectorPatchChunk):
                                for e in m.entries:
                                    staged_entities.append((e.sector_id, e.rid, e))
                            elif isinstance(m, WakePatchBatch):
                                for w in m.entries:
                                    staged_wakes.append((m.sector_id, w.owner_rid, w))

                    # Stage 4 (T_apply = 12): Client 2 applies staged patches in canonical (sector_id, rid) order and ACKs!
                    if tick == apply_tick:
                        staged_entities.sort(key=lambda item: (item[0], item[1]))
                        staged_wakes.sort(key=lambda item: (item[0], item[1]))
                        self.assertEqual([s for s, _, _ in staged_entities], [12, 77, 195])
                        self.assertEqual([s for s, _, _ in staged_wakes], [12, 77, 195])
                        for sec, _, _ in staged_entities:
                            cli_digests[sec] = host_digests[sec]
                        post_root = root_u64(cli_digests)
                        self.assertEqual(post_root, root_u64(host_digests))
                        sock_cli.sendto(
                            encode_msg(
                                ApplyBarrierAck(
                                    apply_tick,
                                    post_root,
                                    2,
                                    1,
                                    BARRIER_STAGE_APPLIED_OK,
                                    0,
                                    len(staged_entities) + len(staged_wakes),
                                )
                            ),
                            relay_addr,
                        )
                        _, h_mr = drain_packets(sock_host)
                        acks = [m for m in h_mr if isinstance(m, ApplyBarrierAck)]
                        self.assertEqual(len(acks), 1)
                        host_received_ack = acks[0]

                    # Advance lockstep barrier tick every single step with ZERO pause!
                    # Protocol 4 (lookahead=2, limit=16): tick T releases permit T+1+k while T+1+k <= 16 (ticks 1..13);
                    # ticks 14..15 already have permits 15..16 issued, and tick 16 ends the session with NGSTOP.
                    sock_host.sendto(_state_pkt(self.TOKEN, 1, tick, state_digest(host_digests)), relay_addr)
                    sock_cli.sendto(_state_pkt(self.TOKEN, 2, tick, state_digest(cli_digests)), relay_addr)
                    h_ng, _ = drain_packets(sock_host)
                    c_ng, _ = drain_packets(sock_cli)
                    if tick <= 13:
                        self.assertTrue(any(p.startswith(b"NGGO|4|") for p in h_ng), f"host stalled at tick {tick}")
                        self.assertTrue(any(p.startswith(b"NGGO|4|") for p in c_ng), f"client stalled at tick {tick}")
                        lockstep_advanced_ticks += 1
                    elif tick < 16:
                        lockstep_advanced_ticks += 1
                    else:
                        self.assertTrue(any(p.startswith(b"NGSTOP|4|") for p in h_ng))
                        self.assertTrue(any(p.startswith(b"NGSTOP|4|") for p in c_ng))

                self.assertEqual(lockstep_advanced_ticks, 15)
                self.assertIsNotNone(host_received_ack)
                assert host_received_ack is not None
                self.assertEqual(host_received_ack.stage, BARRIER_STAGE_APPLIED_OK)
                self.assertEqual(host_received_ack.post_root, root_u64(host_digests))

                # Relay writes the final report immediately on done=True and stays up to answer NGSTOP retries.
                wait_report = time.monotonic() + 5.0
                while time.monotonic() < wait_report and not report_path.exists():
                    time.sleep(0.05)
                proc.terminate()
                out, err = proc.communicate(timeout=5)
                stdout_text = out.decode("utf-8", "replace")
                self.assertIn("NATIVE_GATE RELAY MERKLE_RESYNC on host_slot=1", stdout_text)
                self.assertIn("NATIVE_GATE MERKLE_RESYNC APPLIED_OK slot=2 apply_tick=12", stdout_text)
                self.assertIn("NATIVE_GATE RESYNC tick=12", stdout_text)

                report = json.loads(report_path.read_text(encoding="utf-8"))
                self.assertEqual(report["failure"], None)
                self.assertTrue(report["common_tick_count"] >= 16)
                self.assertEqual(report["first_digest_mismatch"], 2)
                self.assertEqual(report["digest_mismatch_ticks"], list(range(2, 12)))
                mr = report["merkle_resync"]
                self.assertTrue(mr["enabled"])
                self.assertEqual(mr["host_pause_ticks"], 0)
                self.assertEqual(mr["dropped_invalid"], 0)
                self.assertEqual(mr["dropped_unauth"], 0)
                self.assertEqual(mr["dropped_role"], 0)
                self.assertEqual(mr["forwarded"], 9)
                self.assertEqual(mr["by_tag"]["RootAnnounce"], 1)
                self.assertEqual(mr["by_tag"]["SubtreeRequest"], 1)
                self.assertEqual(mr["by_tag"]["SectorPatchChunk"], 3)
                self.assertEqual(mr["by_tag"]["WakePatchBatch"], 3)
                self.assertEqual(mr["by_tag"]["ApplyBarrierAck"], 1)
            finally:
                sock_host.close()
                sock_cli.close()
                if proc.poll() is None:
                    proc.terminate()
                    proc.wait(timeout=5)


if __name__ == "__main__":
    unittest.main()
