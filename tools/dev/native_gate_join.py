"""Hot join: a player joins a running lockstep session (reports/LOCKSTEP-HOTJOIN-20261101.txt).

Three parts, each testable without X4 (tests/test_native_gate_join.py):

1. JOIN records: the input section 'join' (kind 0x4a, version byte 1; mirrors native_gate_join_core.lua and
   session/join/join.h). They ride the deterministic input stream, so every client sees each record in the same
   permit, and a joiner sees the same records again in its replay. Little endian; common head version u8, op u8,
   slot u8 (the joining slot k), tick u32:
     1 SAVE_AT   + saver mask u8, nonce u64      relay, in absent slot k's stand-in blob: every client in the mask
                                                 saves the world after step T and writes the join package
     2 SAVED     + bytes u64, package sha256,    a saving client, in its own blob after its save: the package it
                   portable digest 16 bytes      wrote (it names the save's SHA-256) and the digest of its
                                                 client-independent content (equal on every saver, else a desync;
                                                 OWN_WORLD: this client's world is its own, compared with none)
     3 FAILED    + reason u8                     a saving client whose save or capture failed (REASONS)
     4 HANDOVER  (tick = H)                      relay, in slot k's stand-in blob: from tick H on slot k is a full
                                                 client; every client applies slot k's identity steps at H
     5 ABORT     + reason u8                     relay: the join of slot k ended without a handover; reason 16 dropped:
                                                 the relay dropped slot k from this row (--stall-drop-ms, roadmap 15)
2. The join package (<save folder>/mpjoin/j<T>.x4join, written by session/join/join.h right after the join save
   j<T>.xml.gz): read_package verifies every hash and the record shapes; write_package builds one (tests,
   golden vectors shared with the C test); portable_digest recomputes the digest the SAVED record carries.
   Version 2 adds the world side table (session/join/join_world.h): HEALTH (hull and shield group value and changed time
   of every destructible object) and POSE (the pure-transform controller pose of every positional one), what X4's
   save rounds or omits in the census health and motion domains (reports/LOCKSTEP-HOTJOIN-20261101.txt 1.6).
   Version 3 adds SHIELD (the shield groups' delay, rate, factor and modifiers), NAV (every navigation controller's
   census state by bank role: cursor relation, refresh and parameter/probe dues, both pathing banks, pending entries),
   ATTN (every object's attention level and due) and KEYS (the gate's first-call tables): report 1.7.
   Version 4 adds PATH (the pathing manager's agent batches, their cursors and round-robin indices and the new-agent list, by
   the agents' owners' portable IDs) and REGION (every hazard region's damage field last and next pass time): report 1.8.
   Version 5 adds FLIGHT (every navigation Agent's flight control model: the linear model's target, leg, step clock and
   spline scalars; another model's kind) and SPLINE (the linear models' Bezier segments and parameter pairs): report 1.9.
   Version 6 adds AGENT (one record per FLIGHT record: the model's Agent's step inputs, speed and turn limits, modes, the
   re-target flag, the waypoint, pending, group and formation lengths): report 1.10.
   Version 7 adds ROUTE (per AGENT record a head and the Agent's waypoint and pending waypoint entries, every reference as a
   portable ID, the Agent's IDs and bytes around them and the linear model's SetState word): report 1.11.
   Version 8 adds PARAM (per AGENT record the Agent's three flight parameter slots by role, read, write and its own copy: the
   turn rates the linear step and the Agent update read among them) and DOCK (every dock and undock controller's census
   fields: poses, velocities, start time, animation, options): report 1.12.
   Version 9 adds STEER (every steering flight control model: its scalars and the x, y, z lanes of its vectors, the target IDs
   as portable IDs, its two behaviours by class with the fields their constructors write, the lengths of its path and
   avoidance cache, whether a path job was pending) and STEERPT (those models' path points, as ROUTE's points): report 1.13.
   Version 10 adds SOLVER (every navigation Agent's motion solver, the whole object with its pointers made relative) and BULLET (a
   census of the projectiles in flight at T, the joiner writes nothing): report 1.14. Only SOLVER's (portable, kind) enter the digest.
3. The relay: JoinBarrier (native_gate_relay.py --join) keeps the session's N slots, stands in for absent ones
   (the reference slot's clocks and digest, an empty blob or a relay record) and runs one JoinCoordinator at a
   time: NGJOIN from the joiner's launcher, SAVE_AT, the savers' SAVED records, NGJOINSTATE answers, the replay
   of the session's own rows to the joiner (its gate counts session ticks from T: session/join/join.h tick base),
   the per-tick check of the joiner against the session (game and real time exact, digest from T+1 on),
   HANDOVER at a tick H, then slot k is a normal client. Every refusal is reported (NGJOINSTATE ... failed
   <reason>, a JOIN line) and never desyncs the session: until H slot k stays a stand-in.
   Drop and rejoin (roadmap 15; --stall-drop-ms, --rejoin): a client the others waited for that long is dropped if its
   slot may be (a --rejoin slot, present from the start, or an absent slot after its handover): from its first missing
   row the relay stands in for it, that row carries ABORT(k, dropped), so every client makes the slot neutral from the same
   row (gate.pilot_abort), the slot is absent again and a later NGJOIN takes it like any absent slot. Its old address is
   answered NGDROP; its real clock base becomes the reference slot's (a rejoiner restores the saver's clocks).

Launcher messages (UDP to the relay port, authenticated by the session token like NGSTATE):
  joiner -> relay  NGJOIN|1|token|slot|nonce                    ask to join as absent slot k; resend to poll
  relay -> joiner  NGJOINSTATE|1|token|slot|nonce|state|T|saver|bytes|package_sha|detail
                   state queued (save tick T), saved (saver slot's package ready: fetch, verify, boot),
                   catching_up, joined, failed (detail = reason)
"""
import argparse
import collections
import hashlib
import hmac
import json
import re
import math
from pathlib import Path
import struct
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import native_gate_inputs as mux  # noqa: E402

PROTOCOL = 1
HEX = frozenset('0123456789abcdef')
RECORD_VERSION = 1
OP_SAVE_AT, OP_SAVED, OP_FAILED, OP_HANDOVER, OP_ABORT, OP_START_PICK = 1, 2, 3, 4, 5, 6
OPS = {OP_SAVE_AT: 'save_at', OP_SAVED: 'saved', OP_FAILED: 'failed', OP_HANDOVER: 'handover', OP_ABORT: 'abort',
       OP_START_PICK: 'start_pick'}
START_ID_RE = re.compile(r'^[a-z0-9_]{1,64}$')
_HEAD = struct.Struct('<BBBI')
_BODY = {OP_SAVE_AT: struct.Struct('<BQ'), OP_SAVED: struct.Struct('<Q32s16s'), OP_FAILED: struct.Struct('<B'),
         OP_HANDOVER: struct.Struct(''), OP_ABORT: struct.Struct('<B')}
_START_PICK_HEAD = struct.Struct('<BB')
# FAILED/ABORT reasons (session/join/join.h JOIN_WHY_*; the same numbers in native_gate_join_core.lua).
REASONS = {1: 'not_armed', 2: 'not_possible', 3: 'save_failed', 4: 'file_missing', 5: 'capture', 6: 'unsupported_module',
           7: 'package_write', 8: 'busy', 9: 'timeout', 10: 'mismatch', 11: 'saver_disagree', 12: 'joiner_lost',
           13: 'pause_too_long', 14: 'refused_by_relay', 15: 'platform', 16: 'dropped'}
REASON_CODES = {name: code for code, name in REASONS.items()}


class JoinError(ValueError):
    """A strict refusal; str(error) is the reason token. `detail`: what broke the rule, for this PC's log (hotjoin, serve)."""

    def __init__(self, why, detail=''):
        super().__init__(why)
        self.detail = detail


def encode_record(op, slot, tick, mask=0, nonce=0, size=0, package=b'', portable=b'', reason=0, start='', fresh=False):
    if op not in OPS or not 1 <= slot <= 8 or not 0 <= tick <= 0xffffffff:
        raise JoinError('record_field')
    head = _HEAD.pack(RECORD_VERSION, op, slot, tick)
    if op == OP_SAVE_AT:
        if not 1 <= mask <= 0xff or not 0 <= nonce < 1 << 64:
            raise JoinError('record_field')
        body = _BODY[op].pack(mask, nonce)
    elif op == OP_SAVED:
        if len(package) != 32 or len(portable) != 16 or not 0 < size < 1 << 64:
            raise JoinError('record_field')
        body = _BODY[op].pack(size, package, portable)
    elif op in (OP_FAILED, OP_ABORT):
        if reason not in REASONS:
            raise JoinError('record_field')
        body = _BODY[op].pack(reason)
    elif op == OP_START_PICK:
        if not isinstance(start, str):
            raise JoinError('record_field')
        if start and not START_ID_RE.fullmatch(start):
            raise JoinError('record_field')
        raw = start.encode('ascii')
        if len(raw) > 64:
            raise JoinError('record_field')
        body = _START_PICK_HEAD.pack(1 if fresh else 0, len(raw)) + raw
    else:
        body = b''
    return (head+body).hex()


def decode_record(text):
    """Payload hex -> dict; JoinError on any other shape."""
    if not isinstance(text, str) or len(text) % 2 or set(text) - HEX:
        raise JoinError('encoding')
    b = bytes.fromhex(text)
    if len(b) < _HEAD.size:
        raise JoinError('record_length')
    version, op, slot, tick = _HEAD.unpack_from(b)
    if version != RECORD_VERSION:
        raise JoinError('join_version')
    if op not in OPS:
        raise JoinError('record_op')
    if not 1 <= slot <= 8:
        raise JoinError('record_field')
    out = {'op': OPS[op], 'slot': slot, 'tick': tick}
    if op == OP_START_PICK:
        if len(b) < _HEAD.size + _START_PICK_HEAD.size:
            raise JoinError('record_length')
        flags, slen = _START_PICK_HEAD.unpack_from(b, _HEAD.size)
        if flags not in (0, 1) or slen > 64 or len(b) != _HEAD.size + _START_PICK_HEAD.size + slen:
            raise JoinError('record_length')
        raw = b[_HEAD.size + _START_PICK_HEAD.size:]
        try:
            start = raw.decode('ascii')
        except UnicodeDecodeError:
            raise JoinError('record_field') from None
        if start and not START_ID_RE.fullmatch(start):
            raise JoinError('record_field')
        out['fresh'] = bool(flags & 1)
        out['start'] = start
        return out
    if len(b) != _HEAD.size+_BODY[op].size:
        raise JoinError('record_length')
    fields = _BODY[op].unpack_from(b, _HEAD.size)
    if op == OP_SAVE_AT:
        out['mask'], out['nonce'] = fields
        if not out['mask']:
            raise JoinError('record_field')
    elif op == OP_SAVED:
        out['bytes'], package, portable = fields
        out['package'], out['portable'] = package.hex(), portable.hex()
    elif op in (OP_FAILED, OP_ABORT):
        if fields[0] not in REASONS:
            raise JoinError('record_field')
        out['reason'] = REASONS[fields[0]]
    return out


def record_blob(record_hex):
    """A blob that carries only this JOIN record (the relay's stand-in blob)."""
    return mux.encode({'join': record_hex})


def blob_record(blob):
    """The JOIN record of an admitted blob, or None; JoinError for a malformed blob or record."""
    try:
        sections = mux.decode(blob)
    except mux.Refused as error:
        raise JoinError(f'blob_{error}') from None
    return decode_record(sections['join']) if 'join' in sections else None


# ---- the join package ----
MAGIC = b'X4MPJN01'
PACKAGE_VERSION = 13          # 1: GATE..LUA; 2: and HEALTH, POSE; 3: and SHIELD, NAV, ATTN, KEYS; 4: and PATH, REGION; 5: and FLIGHT,
PACKAGE_VERSIONS = (1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13)   # SPLINE; 6: and AGENT; 7: and ROUTE; 8: and PARAM, DOCK; 9: and STEER,
#                                                        STEERPT; 10: and SOLVER, BULLET; 11: and GRAV, GRAVC, GRAVS; 12: and SPLM, SPLME, SPLMSEG, GRAVN, GRAVP, GRAVQ; 13: and JOBE, EVQT, GRAVD, VIEWK, VIEWKC, VIEWF, VIEWP, SHOOT, ATTK, LIVEF, SPEC, NAVC, JOBS, GONE, BODY, BUPD, LDC, NAVT, NMESH, NOCT, AGTT, AGCB, PBNK, PEND, GRAVB, VIEWL, IKV, RCNT, ECOS, SHPW, TRDN, NPCA, JOBG, CODE, ENGR, SHGR, BNDS
HEADER = struct.Struct('<8sIIQQQ32sQIIQ')      # 96 bytes
SECTION = struct.Struct('<IIQ32s')            # 48 bytes before each payload
SEC_GATE, SEC_IDS, SEC_WAKE, SEC_WAKEVEC, SEC_MDHEAP, SEC_MODULES, SEC_CTX, SEC_LUA, SEC_HEALTH, SEC_POSE = 1, 2, 3, 4, 5, 6, 7, 8, 9, 10
SEC_SHIELD, SEC_NAV, SEC_ATTN, SEC_KEYS = 11, 12, 13, 14
SEC_PATH, SEC_REGION = 15, 16
SEC_FLIGHT, SEC_SPLINE = 17, 18
SEC_AGENT = 19
SEC_ROUTE = 20
SEC_PARAM, SEC_DOCK = 21, 22
SEC_STEER, SEC_STEERPT = 23, 24
SEC_SOLVER, SEC_BULLET = 25, 26
SEC_GRAV, SEC_GRAVC, SEC_GRAVS = 27, 28, 29
SEC_SPLM, SEC_SPLME, SEC_SPLMSEG, SEC_GRAVN, SEC_GRAVP, SEC_GRAVQ, SEC_JOBE, SEC_EVQT, SEC_GRAVD = 30, 31, 32, 33, 34, 35, 36, 37, 38
SEC_VIEWK, SEC_VIEWKC, SEC_VIEWF, SEC_VIEWP, SEC_SHOOT, SEC_ATTK, SEC_LIVEF, SEC_SPEC, SEC_NAVC, SEC_JOBS, SEC_GONE, SEC_BODY, SEC_BUPD, SEC_LDC, SEC_NAVT, SEC_NMESH, SEC_NOCT, SEC_AGTT, SEC_AGCB, SEC_PBNK, SEC_PEND, SEC_GRAVB, SEC_VIEWL, SEC_IKV, SEC_RCNT, SEC_ECOS, SEC_SHPW, SEC_TRDN, SEC_NPCA, SEC_JOBG, SEC_CODE, SEC_ENGR, SEC_SHGR, SEC_BNDS, SEC_OMGS, SEC_RESV, SEC_PCSV, SEC_CONN, SEC_WARP, SEC_ARES, SEC_LSTN, SEC_UNDK, SEC_SRCS, SEC_FOBJ, SEC_CUEI, SEC_ANIS, SEC_ANIL, SEC_ZREF, SEC_SREF, SEC_PMOD, SEC_NEED, SEC_ACCT, SEC_KIDS, SEC_DOOR, SEC_DRON, SEC_REFP, SEC_SPWN, SEC_DKEY, SEC_DEFR, SEC_BCLK, SEC_HWCF = 39, 40, 41, 42, 43, 44, 45, 46, 47, 48, 49, 50, 51, 52, 53, 54, 55, 56, 57, 58, 59, 60, 61, 62, 63, 64, 65, 66, 67, 68, 69, 70, 71, 72, 73, 74, 75, 76, 77, 78, 79, 80, 81, 82, 83, 84, 85, 86, 87, 88, 89, 90, 91, 92, 93, 94, 95, 96, 97, 98, 99
SEC_TURT = 100   # v13: every weapon's next weapon-mode update time (session/join/join.h join_turt_rec)
SEC_SMOV = 101   # v13: a drifting wreck's parts' static movement controllers (session/join/join.h join_smov_rec)
SEC_BAYF = 102   # v13: a docking bay's flag +0x36c where it is not 1 (session/join/join.h join_bayf_rec)
SEC_RRCS = 103   # Optional shared ID recycling state at the join tick.
SEC_VIEWM = 104  # Optional (v13): the published motion of the components' view blocks (session/join/join.h join_viewm_rec); native_gate_join_viewm
SEC_ADAPT = 105  # Optional (v13): protocol-5 adaptive window + dynamic tick-rate state at T (session/join/join.h join_adapt_rec)
SECTION_NAMES = {SEC_GATE: 'gate', SEC_IDS: 'ids', SEC_WAKE: 'wake', SEC_WAKEVEC: 'wakevec', SEC_MDHEAP: 'mdheap',
                 SEC_MODULES: 'modules', SEC_CTX: 'ctx', SEC_LUA: 'lua', SEC_HEALTH: 'health', SEC_POSE: 'pose',
                 SEC_SHIELD: 'shield', SEC_NAV: 'nav', SEC_ATTN: 'attn', SEC_KEYS: 'keys', SEC_PATH: 'path', SEC_REGION: 'region',
                 SEC_FLIGHT: 'flight', SEC_SPLINE: 'spline', SEC_AGENT: 'agent', SEC_ROUTE: 'route', SEC_PARAM: 'param', SEC_DOCK: 'dock',
                 SEC_STEER: 'steer', SEC_STEERPT: 'steerpt', SEC_SOLVER: 'solver', SEC_BULLET: 'bullet',
                 SEC_GRAV: 'grav', SEC_GRAVC: 'gravc', SEC_GRAVS: 'gravs', SEC_SPLM: 'splm', SEC_SPLME: 'splme',
                 SEC_SPLMSEG: 'splmseg', SEC_GRAVN: 'gravn', SEC_GRAVP: 'gravp',
                 SEC_GRAVQ: 'gravq', SEC_JOBE: 'jobe',
                 SEC_EVQT: 'evqt', SEC_GRAVD: 'gravd', SEC_VIEWK: 'viewk', SEC_VIEWKC: 'viewkc', SEC_VIEWF: 'viewf', SEC_VIEWP: 'viewp', SEC_SHOOT: 'shoot', SEC_ATTK: 'attk', SEC_LIVEF: 'livef', SEC_SPEC: 'spec', SEC_NAVC: 'navc', SEC_JOBS: 'jobs', SEC_GONE: 'gone', SEC_BODY: 'body', SEC_BUPD: 'bupd', SEC_LDC: 'ldc', SEC_NAVT: 'navt', SEC_NMESH: 'nmesh', SEC_NOCT: 'noct', SEC_AGTT: 'agtt', SEC_AGCB: 'agcb', SEC_PBNK: 'pbnk', SEC_PEND: 'pend', SEC_GRAVB: 'gravb', SEC_VIEWL: 'viewl', SEC_IKV: 'ikv', SEC_RCNT: 'rcnt', SEC_ECOS: 'ecos', SEC_SHPW: 'shpw', SEC_TRDN: 'trdn', SEC_NPCA: 'npca', SEC_JOBG: 'jobg', SEC_CODE: 'code', SEC_ENGR: 'engr', SEC_SHGR: 'shgr', SEC_BNDS: 'bnds', SEC_OMGS: 'omgs', SEC_RESV: 'resv', SEC_PCSV: 'pcsv', SEC_CONN: 'conn', SEC_WARP: 'warp', SEC_ARES: 'ares', SEC_LSTN: 'lstn', SEC_UNDK: 'undk', SEC_SRCS: 'srcs', SEC_FOBJ: 'fobj', SEC_CUEI: 'cuei', SEC_ANIS: 'anis', SEC_ANIL: 'anil', SEC_ZREF: 'zref', SEC_SREF: 'sref', SEC_PMOD: 'pmod', SEC_NEED: 'need', SEC_ACCT: 'acct', SEC_KIDS: 'kids', SEC_DOOR: 'door', SEC_DRON: 'dron', SEC_REFP: 'refp', SEC_SPWN: 'spwn', SEC_DKEY: 'dkey', SEC_DEFR: 'defr', SEC_BCLK: 'bclk', SEC_HWCF: 'hwcf', SEC_TURT: 'turt', SEC_SMOV: 'smov', SEC_BAYF: 'bayf', SEC_RRCS: 'rrcs', SEC_VIEWM: 'viewm', SEC_ADAPT: 'adapt'}
WORLD_SECTIONS = (SEC_HEALTH, SEC_POSE)         # version 2 and later, always both
WORLD3_SECTIONS = (SEC_SHIELD, SEC_NAV, SEC_ATTN, SEC_KEYS)   # version 3, always all four
WORLD4_SECTIONS = (SEC_PATH, SEC_REGION)                      # version 4, always both
WORLD5_SECTIONS = (SEC_FLIGHT, SEC_SPLINE)                    # version 5, always both
WORLD6_SECTIONS = (SEC_AGENT,)                                # version 6
WORLD7_SECTIONS = (SEC_ROUTE,)                                # version 7
WORLD8_SECTIONS = (SEC_PARAM, SEC_DOCK)                       # version 8, always both
WORLD9_SECTIONS = (SEC_STEER, SEC_STEERPT)                    # version 9, always both
WORLD10_SECTIONS = (SEC_SOLVER, SEC_BULLET)                   # version 10, always both
WORLD11_SECTIONS = (SEC_GRAV, SEC_GRAVC, SEC_GRAVS)           # version 11, always all three
WORLD12_SECTIONS = (SEC_SPLM, SEC_SPLME, SEC_SPLMSEG, SEC_GRAVN, SEC_GRAVP, SEC_GRAVQ)   # version 12, always all six
WORLD13_SECTIONS = (SEC_JOBE, SEC_EVQT, SEC_GRAVD, SEC_VIEWK, SEC_VIEWKC, SEC_VIEWF, SEC_VIEWP, SEC_SHOOT, SEC_ATTK,
                    SEC_LIVEF, SEC_SPEC, SEC_NAVC, SEC_JOBS, SEC_GONE, SEC_BODY, SEC_BUPD, SEC_LDC, SEC_NAVT, SEC_NMESH, SEC_NOCT, SEC_AGTT, SEC_AGCB, SEC_PBNK, SEC_PEND, SEC_GRAVB, SEC_VIEWL, SEC_IKV, SEC_RCNT, SEC_ECOS, SEC_SHPW, SEC_TRDN, SEC_NPCA, SEC_JOBG, SEC_CODE, SEC_ENGR, SEC_SHGR, SEC_BNDS, SEC_OMGS, SEC_RESV, SEC_PCSV, SEC_CONN, SEC_WARP, SEC_ARES, SEC_LSTN, SEC_UNDK, SEC_SRCS, SEC_FOBJ, SEC_CUEI, SEC_ANIS, SEC_ANIL, SEC_ZREF, SEC_SREF, SEC_PMOD, SEC_NEED, SEC_ACCT, SEC_KIDS, SEC_DOOR, SEC_DRON, SEC_REFP, SEC_SPWN, SEC_DKEY, SEC_DEFR, SEC_BCLK, SEC_HWCF, SEC_TURT, SEC_SMOV, SEC_BAYF)   # version 13, all sixty-four
LAST_SECTION = {1: SEC_LUA, 2: SEC_POSE, 3: SEC_KEYS, 4: SEC_REGION, 5: SEC_SPLINE, 6: SEC_AGENT, 7: SEC_ROUTE, 8: SEC_DOCK, 9: SEC_STEERPT,
                10: SEC_BULLET, 11: SEC_GRAVS, 12: SEC_GRAVQ, 13: SEC_BAYF}
TEXT_SECTIONS = (SEC_MODULES, SEC_LUA)          # newline-terminated printable lines; count = lines
# Fixed record shapes (session/join/join.h join_*_rec). GATE is one 256-byte record; MODULES and LUA (the probe's own state
# providers, native_gate_join_core.lua) are text (count = lines).
GATE = struct.Struct('<QQQIIIIIIQQIIIIIIIIIIII64s16sQQII12s12sQQ')
IDS = struct.Struct('<QQII')                  # runtime (the save's ID), portable ID, class (0 saved, 1 created), 0
CTX = struct.Struct('<QQII')                  # owner ID, script name hash, owner class, script version
WAKE = struct.Struct('<QQQIIII')              # owner, script, due bits, class, version, reason, flags
WAKEVEC = struct.Struct('<QQIIIIII')          # owner, script, class, version, vector, position, wake mask, 0
MDHEAP = struct.Struct('<QQQQIIII')           # name, root, time bits, activation bits, seq, kind, ordinal, state
# The world side table (session/join/join_world.h), sorted by portable ID:
HEALTH = struct.Struct('<QQQQQII')            # portable, hull bits, shield value bits, changed bits, maximum bits, flags, count
POSE = struct.Struct('<QII12I')               # portable, controller vtable RVA, form (1: +0x10, 2 and 3: +0x20), x/y/z of 4 vectors
HEALTH_SHIELD, HEALTH_FULL = 1, 2             # flags: a shield group; its value and changed time are the census's full form
# Version 3 (session/join/join.h join_shield_rec, join_nav_rec, join_attn_rec, join_key_rec):
SHIELD = struct.Struct('<QQIIIIII')           # portable, delay bits, rate bits, factor bits, the modifiers' 3 factors, flags (1: modifiers)
SHIELD_MODS_PRESENT = 1
NAV_BANK = '18IQQQQQIBBBB'                    # x/y/z of 6 vectors, 2 references (portable), eta bits, pending reference (portable),
                                              # transition count, mode, arrived, notified, layer, pending state (0 none, 1 a reference)
NAV = struct.Struct('<QQQQIBBBB'+NAV_BANK*2)  # portable, refresh, parameter due, probe due (bits), relation (0 read, 1 write, 2 none),
                                              # parameters on, probe on, flags (unmapped references), 0, the read-role then write-role bank
ATTN = struct.Struct('<QQII')                 # portable, due bits, level, flags (1: an Object's due)
ATTN_DUE = 1
KEYS = struct.Struct('<QII')                  # key (portable), table, actor (fixture index + 1 in tables 4 and 5, else 0)
KEY_TABLES = {1: 'attention_all', 2: 'nav_probe', 3: 'nav_params', 4: 'attention_actor', 5: 'nav_actor'}
# Version 4 (session/join/join.h join_path_rec, join_region_rec):
PATH = struct.Struct('<QIIIIII')              # portable, kind, vector, batch, position, value, flags (session/join/join_world.h)
PATH_MANAGER, PATH_BATCH, PATH_MEMBER, PATH_PENDING = 0, 1, 2, 3   # kinds: a batch vector (batch = its batches, value = the
                                              # round-robin index), a batch (value = members, position = the cursor's index,
                                              # flags = its flag byte), a member and a new agent (portable = the owner)
PATH_LOCAL = 1                                # a member or new agent whose owner has no portable ID (portable 0)
PATH_BATCHES_MAX, PATH_LIST_MAX = 4096, 1000000
REGION = struct.Struct('<QQQII')              # region portable ID, last pass bits, next pass bits, field index, flags (0)
# Version 5 (session/join/join.h join_flight_rec, join_spline_rec):
FLIGHT = struct.Struct('<QIIII204sI')         # owner portable, model vtable RVA, flags, segments, pairs, state (JOIN_FLIGHT_RANGES), 0
SPLINE = struct.Struct('<QII160s')            # owner portable, part (0 a Bezier segment, 1 parameter pairs), index, data
FLIGHT_LINEAR = 0x2c4f610                     # U::Path::LinearFlightControlModel (model type 3)
FLIGHT_HIGHWAY = 0x2c4f6f0                    # U::Path::HighwayFlightControlModel: its words +0x20 on, +0x60 a portable ID
FLIGHT_HIGHWAY_WORDS = 0x78
FLIGHT_OTHER, FLIGHT_WORD, FLIGHT_UNCARRIED = 1, 2, 4
FLIGHT_STATE, FLIGHT_SEGMENTS, FLIGHT_PAIRS, FLIGHT_PAIRS_PER, FLIGHT_BEZIER_AT = 204, 64, 128, 20, 0x10
# The state bytes: the model's ranges in this order (target, leg, spline scale, spline length/min/max, spline flags).
FLIGHT_RANGES = ((0x20, 0x40), (0x68, 0x78), (0xe8, 4), (0x120, 0xc), (0x130, 4))
# Version 6 (session/join/join.h join_agent_rec): one per FLIGHT record, same portable IDs and order. The 18 words at AGENT_VALUE_AT,
# the 10 bytes at AGENT_FLAG_AT (+ 2 zero), the waypoint, pending, group member and formation lengths, the updates since the Agent
# waits for a transition (+0xf6c; the last flag), then the 10 words at AGENT_MADE_AT: its limits when X4 made it.
AGENT = struct.Struct('<Q18I12sHHHHI10I')
# Hosts before those words, and hosts with the first 6 of them alone; their digest is over these bytes
AGENT_OLDER = (struct.Struct('<Q18I12sHHHHI'), struct.Struct('<Q18I12sHHHHI6I'))
AGENT_MADE_AT = (0x4e0, 0x4e4, 0x4e8, 0x4ec, 0x510, 0x514, 0x4f8, 0x4fc, 0x500, 0x50c)
AGENT_VALUE_AT = (0x340, 0x344, 0x348, 0x34c, 0x358, 0x35c, 0x360, 0x364, 0x36c, 0x38c, 0x390, 0x4c8, 0x4d8, 0x504, 0x518, 0x51c, 0x520,
                  0xf34)
AGENT_FLAG_AT = (0x4d0, 0x4d1, 0x4d2, 0x4d3, 0xf33, 0xf5e, 0xf5f, 0xf77, 0xf79, 0xf7a)
# Version 7 (session/join/join.h join_route_rec): per AGENT record (same order) a head, then the Agent's waypoint entries (list 0) and
# pending waypoint entries (list 1) in vector order. portable, kind (0 head, 1 point), list, index, flags, 0, five references
# (portable IDs: head the linear model's word and the Agent's +0xef8, +0xf08, +0xf48, +0xf60; point its +0x10 and its sub-point's),
# 168 data bytes (head: the two lengths u16, the bytes +0xf5c, +0xf5d, +0xf74, +0xf75, +0xf76, +0xf7b, two 0, the word +0xf70;
# point: +0x20..+0x67, +0x70..+0x8f with +0x7f 0, the sub-point's +0x20..+0x5f).
ROUTE = struct.Struct('<QIHHII5Q168s')
ROUTE_HEAD, ROUTE_POINT = 0, 1
ROUTE_UNMAPPED, ROUTE_SUB, ROUTE_CONN, ROUTE_SUB_CONN, ROUTE_OTHER, ROUTE_LINEAR = 0x1f, 0x20, 0x40, 0x80, 0x100, 0x200
# With ROUTE_FORCED each head carries one more portable ID at data[16:24].
ROUTE_FORCED, ROUTE_FORCE_UNMAPPED = 0x400, 0x800
ROUTE_POINTS, ROUTE_PAD = 256, 0x48+0xf   # session/join/join.h JOIN_ROUTE_POINTS (64 until j1-369)
# Version 8 (session/join/join.h join_param_rec, join_dock_rec). PARAM: one per AGENT record (same order): portable, flags (bit role: that
# slot's ID +0x170 had no portable ID), 0, three slot blocks by role (0 the read slot Agent + 0x1a0 x g_PathingStateBufferIndex, 1 the
# write slot, 2 the Agent's own copy +0x340), each PARAM_SLOT bytes: +0x000..+0x13f, +0x160..+0x16f, the ID as a portable ID, the
# refresh time +0x178, +0x180..+0x19b, four 0. DOCK: portable, kind (the controller's vtable RVA), 0, start time bits, animation,
# two option bytes, 0, the x, y, z lanes of 14 vectors (an undock controller's 8, the rest 0); sorted by portable ID.
PARAM_ROLES, PARAM_SLOT = 3, 0x180
PARAM = struct.Struct('<QII%ds%ds%ds' % (PARAM_SLOT, PARAM_SLOT, PARAM_SLOT))
PARAM_OBJECT, PARAM_TURN, PARAMB_ID, PARAMB_TIME, PARAMB_TAIL, PARAMB_PAD = 0x140, 0x38, 0x150, 0x158, 0x160, 0x17c
DOCK = struct.Struct('<QIIQI2sH42I')
DOCK_VT, UNDOCK_VT, DOCK_VECTORS = 0x2c3fdc0, 0x2c3e568, 14
# Version 9 (session/join/join.h join_steer_rec; session/join/join_world.h join_steer_ranges, join_steer_classes). STEER: one per FLIGHT record
# of a steering model (same order): portable, flags (bits 0, 1: ref 0/1 had no portable ID; STEER_UNCARRIED0 << b: behaviour b of a
# class this build does not carry; STEER_POINTS: a path the record cannot carry; STEER_JOB: an async path job pending), kind (the
# model's vtable RVA), ref[2] (+0x60, +0x80 as portable IDs), the two behaviours' vtable RVAs (+0x70 active, +0x78 default; 0 none),
# points (the path vector +0x360's length), contacts (the avoidance cache +0x90's length), 0, the model's carried bytes (STEER_RANGES:
# a vector range carries the x, y, z lanes of each 16 bytes), each behaviour's carried bytes (STEER_CLASSES). STEERPT: ROUTE records,
# kind ROUTE_POINT, list STEER_LIST, sorted by (portable, index).
STEER = struct.Struct('<QII2Q2IHHI592s96s96s')
STEER_VT, STEER_MODEL, STEER_STATE, STEER_LIST = 0x2c4e9c8, 592, 96, 2
# model +0x33c..+0x343 (the wander's two angles, session/join/join_world/steering.h JOIN_STEER_LOCAL) were zeros in the record from
# 5 to 25 Dec; they are carried again since every model starts them at 0 and moves them by keyed draws.
STEER_UNMAPPED, STEER_UNCARRIED0, STEER_UNCARRIED1, STEER_POINTS, STEER_JOB = 3, 4, 8, 16, 32
STEER_RANGES = ((0x20, 0x40, 1), (0x68, 8, 0), (0xa8, 12, 0), (0xb8, 0x60, 0), (0x120, 0xa0, 1), (0x1c0, 8, 0), (0x1d0, 0x20, 0),
                (0x1f0, 0x80, 1), (0x270, 4, 0), (0x280, 0x80, 1), (0x330, 0x14, 0), (0x350, 0x10, 1), (0x378, 9, 0),
                (0x390, 8, 0))
STEER_CLASSES = {0x2c4edc0: ((0x10, 2, 0), (0x18, 1, 0)),                                          # GenericSteeringBehaviour
                 0x2c4dc30: ((0x10, 2, 0), (0x20, 0x40, 1), (0x60, 0x18, 0)),                      # DogfightBehaviour1
                 0x2c4e840: ((0x10, 2, 0), (0x20, 0x40, 1), (0x60, 0x18, 0), (0x80, 0xc, 0), (0x90, 8, 0)),   # ChaseBehaviour
                 0x2c4dab0: ((0x10, 2, 0), (0x18, 5, 0), (0x20, 8, 0)),                            # GainDistanceBehaviour
                 0x2c4d288: ((0x10, 2, 0), (0x20, 0x40, 1), (0x60, 10, 0)),                        # EvasiveSimpleSteeringBehaviour
                 0x2c4e3c0: ((0x10, 2, 0), (0x18, 4, 0), (0x20, 8, 0), (0x28, 1, 0)),              # SpiralBehaviour
                 0x2c4db70: ((0x10, 2, 0), (0x20, 0x40, 1), (0x60, 0x18, 0), (0x80, 4, 0), (0x88, 8, 0)),   # DogfightBehaviour2
                 0x2c4dcf0: ((0x10, 2, 0), (0x18, 4, 0), (0x20, 0x18, 0), (0x38, 1, 0), (0x40, 0x10, 1)),   # CrazyIvanBehaviour
                 0x2c4d1c8: ((0x10, 2, 0), (0x20, 0x40, 1), (0x60, 10, 0)),                        # EvasiveRandomSteeringBehaviour
                 0x2c4d048: ((0x10, 2, 0), (0x18, 0x20, 0), (0x38, 0xc, 0), (0x44, 2, 0)),          # EvasiveSpiralSteeringBehaviour
                 0x2c4f0c0: ((0x10, 2, 0), (0x20, 0x10, 1), (0x30, 4, 0)),                         # ParallelPathSteeringBehaviour
                 0x2c4ed00: ((0x10, 2, 0), (0x18, 4, 0), (0x20, 0x10, 0), (0x30, 0x10, 1), (0x40, 1, 0)),   # FrontalCapitalCombat...
                 0x2c4e6c0: ((0x10, 2, 0), (0x18, 8, 0), (0x20, 0x40, 1)),                         # MiningBehaviour
                 0x2c4f3c0: ((0x10, 2, 0), (0x18, 5, 0)),                                          # KeepInRangeCapitalCombatSteeringBehaviour
                 0x2c4ec38: ((0x10, 2, 0), (0x18, 5, 0)),                                          # BroadsideCapitalCombatSteeringBehaviour
                 0x2c4eb70: ((0x10, 2, 0), (0x18, 5, 0)),                                          # its left one
                 0x2c4eaa8: ((0x10, 2, 0), (0x18, 5, 0)),                                          # its right one
                 0x2c4ee80: ((0x10, 2, 0), (0x20, 0x40, 1), (0x60, 0x18, 0), (0x80, 5, 0)),        # BigFightBehaviour
                 0x2c4d348: ((0x10, 2, 0), (0x18, 0x10, 0)),                                       # EvasiveLoopBehaviour
                 0x2c4d108: ((0x10, 2, 0), (0x18, 0x20, 0), (0x38, 0xc, 0), (0x44, 2, 0)),         # EvasiveRollSteeringBehaviour
                 0x2c51b58: ((0x10, 2, 0), (0xa0, 1, 0)),                                          # AttackRunSteeringBehaviour
                 0x2c4f180: ((0x10, 2, 0),),                                                       # CloseToObjectSteeringBehaviour
                 0x2c4f240: ((0x10, 2, 0),),                                                       # DevelopmentSteeringBehaviour
                 0x2c4dff0: ((0x10, 2, 0), (0x18, 2, 0), (0x1c, 4, 0), (0x20, 0x50, 1)),           # DockBehaviour
                 0x2c4d790: ((0x10, 2, 0),),                                                       # HighspeedDockBehaviour
                 0x2c4e480: ((0x10, 2, 0), (0x18, 1, 0), (0x20, 1, 0)),                            # DroneAttachBehaviour
                 0x2c4e540: ((0x10, 2, 0),),                                                       # DroneLaunchBehaviour
                 0x2c4e240: ((0x10, 2, 0),),                                                       # FollowBehaviour
                 0x2c4f000: ((0x10, 2, 0), (0x18, 0xd, 0)),                                        # GuidedMissileSteeringBehaviour
                 0x2c4e300: ((0x10, 2, 0), (0x18, 0x11, 0)),                                       # HalfLoopBehaviour
                 0x2c4ddb0: ((0x10, 2, 0), (0x18, 4, 0)),                                          # HardBrakingBehaviour
                 0x2c4d610: ((0x10, 2, 0), (0x18, 4, 0)),                                          # KhaakBehaviour
                 0x2c4d550: ((0x10, 2, 0),),                                                       # LaserTowerBehaviour
                 0x2c4e180: ((0x10, 2, 0), (0x18, 0x11, 0)),                                       # FullLoopBehaviour
                 0x2c4d408: ((0x10, 2, 0),),                                                       # MineSteeringBehaviour
                 0x2c4e780: ((0x10, 2, 0), (0x18, 1, 0), (0x20, 0x30, 1), (0x50, 4, 0)),           # ObserveBehaviour
                 0x2c4ef40: ((0x10, 2, 0), (0x18, 1, 0), (0x20, 0x40, 1), (0x60, 9, 0)),           # PickupBehaviour
                 0x2c51a98: ((0x10, 2, 0),),                                                       # PlayerAutoPilotBehaviour
                 0x2c4d6d0: ((0x10, 2, 0), (0x18, 1, 0), (0x20, 0x20, 1), (0x40, 4, 0), (0x50, 0x40, 1), (0x90, 0xe, 0)),# PlayerAutoPilotBehaviour2
                 0x2c4f300: ((0x10, 2, 0),),                                                       # RacingSteeringBehaviour
                 0x2c519d0: ((0x10, 2, 0), (0x18, 5, 0)),                                          # RollClockwiseBehaviour
                 0x2c51908: ((0x10, 2, 0), (0x18, 5, 0)),                                          # RollCounterClockwiseBehaviour
                 0x2c4cf88: ((0x10, 2, 0),),                                                       # BoardingPodBehaviour
                 0x2c4e600: ((0x10, 2, 0), (0x18, 1, 0)),                                          # RunAwayBehaviour
                 0x2c4de70: ((0x10, 2, 0), (0x18, 1, 0), (0x20, 0x10, 1), (0x30, 1, 0)),           # SteerClearBehaviour
                 0x2c4d9f0: ((0x10, 2, 0),),                                                       # SwarmDroneBehaviour
                 0x2c4df30: ((0x10, 2, 0),)}                                                       # UndockBehaviour


# A server serves the joins of older hosts too, whose packages have this version and shorter records of these sections (0.29.1
# and older: AGTT without how a script told a ship to fly). The two X4 of one join are of one build and ask for the full length.
OLDER_SIZES = {SEC_AGTT: 32}
STEER_OLDER_TAIL = {0x2c4d048: 2}              # 0.29.0.3 and older carried two bytes more of this kind


def steer_bytes(ranges):
    """The carried byte count of ranges (a vector range: 12 of each 16)."""
    return sum(n//16*12 if vectors else n for _, n, vectors in ranges)


def steer_offsets(ranges):
    """For each carried byte, the object offset it came from (the inverse of session/join/join_world.h join_steer_read)."""
    out = []
    for at, n, vectors in ranges:
        out += [at+16*v+i for v in range(n//16) for i in range(12)] if vectors else list(range(at, at+n))
    return out


assert steer_bytes(STEER_RANGES) == 569 and all(steer_bytes(r) <= STEER_STATE for r in STEER_CLASSES.values())
# Version 10 (session/join/join.h join_solver_rec, join_bullet_rec; session/join/join_world.h). SOLVER: portable, flags, kind (the model's vtable
# RVA), the number of pointers, 0, the pointer list ((offset/8) << 1 | 1 for the image, in offset order, the rest 0), the object's bytes
# with those qwords as offsets or 9.00 RVAs (flag UNKNOWN: it names a place of X4 the saver's map does not know, no list). BULLET: zone, shooter (portable IDs), position in the zone's children, index among its bullets,
# flags, the movement controller's vtable RVA, the macro's name, the object's and the controller's bytes.
SOLVER_BYTES, SOLVER_POINTERS, SOLVER_ACTIVE, SOLVER_OVERFLOW, SOLVER_UNKNOWN = 0x18f60, 256, 1, 2, 4
SOLVER_IMAGE = 0x6fa9000                       # session/join/join_world.h JOIN_FLIGHT_IMAGE
SOLVER_HEAP = 0x8000000000000007              # version 12: a qword that was an address of the saver's memory (the joiner keeps its own)
PCSV_VT = 0x2c39488                           # PCSV's kind: U::PlayerController (players/slots/pilot_slots.h PSLOT_VTABLE)
SOLVER = struct.Struct('<QIIII%ds%ds' % (4*SOLVER_POINTERS, SOLVER_BYTES))
BULLET_BYTES, BULLET_MOTION, BULLET_MACRO = 0x330, 0xb0, 64
BULLET_NO_SHOOTER, BULLET_NO_MACRO, BULLET_NO_MOTION, BULLET_BEAM = 1, 2, 4, 8
BULLET_SCALE = 0x2c3f258                      # a beam's motion_kind; with BULLET_BEAM its motion holds the beam's own controller's words
BULLET = struct.Struct('<QQIIII%ds%ds%ds' % (BULLET_MACRO, BULLET_BYTES, BULLET_MOTION))
assert SOLVER.size == 103288 and BULLET.size == 1088
# Version 11 (session/join/join.h join_grav_rec, join_gravc_rec, join_gravs_rec; report 1.15): the radar. GRAV: owner, kind (vtable RVA),
# flags, the four contact lists' lengths, the unit's 0xc8 bytes (vtable, IDs, lock and list pointers 0). GRAVC: owner, list, index,
# contact (portable, 0 with UNMAPPED), flags, 0. GRAVS: portable, value, kind (0 pending, 1 current source, 2 sector, 3 the cursor,
# 4 behind it the key of one sector of its round), index, flags, 0.
GRAV_BYTES, GRAV_LISTS = 0xc8, 4
GRAV_ACTIVE_VT, GRAV_PASSIVE_VT = 0x2c67610, 0x2c67660
GRAV_ACTIVE, GRAV_UNCARRIED = 1, 2
GRAVC_UNMAPPED = 1
GRAVC_DEAD = 2      # a destroyed contact the unit still lists: the contact is its runtime ID
GRAVS_PENDING, GRAVS_CURRENT, GRAVS_SECTOR, GRAVS_CURSOR, GRAVS_LISTED = 0, 1, 2, 3, 4
GRAVS_UNMAPPED, GRAVS_SEEN = 1, 2
GRAV = struct.Struct('<QII4I%ds' % GRAV_BYTES)
GRAVC = struct.Struct('<QIIQII')
GRAVS = struct.Struct('<QQIIII')
assert GRAV.size == 232 and GRAVC.size == 32 and GRAVS.size == 32
# Version 12 (session/join/join.h join_splm_rec, join_splme_rec, join_gravn_rec; report 1.16): the spline models and the Gravidar zone groups'
# neighbours. SPLM: portable, flags, entries[2], requests, segments[2], pairs[2], reserved[2], the model's 0x4c0 bytes. SPLME: portable,
# list, index, flags, segments, pairs, 0, the entry's 0x50 bytes, its spline's 0x50 bytes. SPLMSEG: SPLINE's records (part list*2+kind,
# index element << 16 | k). GRAVN: sector, zone, neighbour, flags, 0. GRAVP: a radar owner's (or its ancestor's) published view pose
# (object, rel view 0 current / 1 the other, flags PRESENT, the 0x40-byte transform; zero without PRESENT). GRAVQ: the radar worker's
# pending command list at T in order (source portable ID, index, kind, flags UNMAPPED/OTHER, event vtable RVA, time bits, event qwords).
SPLM_BYTES, SPLM_ENTRIES = 0x4c0, 64
SPLM_REQUESTS, SPLM_UNCARRIED = 1, 2
SPLME_SPLINE = 1
GRAVN_NONE = 4
GRAVP_PRESENT = 1
GRAVQ_UNMAPPED, GRAVQ_OTHER, GRAVQ_EVENT_VT = 1, 2, 0x2baf7d8
JOBE_ENABLED, JOBE_RUNNING, JOBE_GATE, JOBE_CURSOR = 1, 2, 4, 112   # JOBE: the job engine's last run (bits), flags, the cursor job ID
SPLM = struct.Struct('<QI2II2I2I2I%ds' % SPLM_BYTES)
SPLME = struct.Struct('<QIIIIII80s80s')
GRAVN = struct.Struct('<QQQII')
GRAVP = struct.Struct('<QII64s')
GRAVQ = struct.Struct('<QIIIIQQQ')
JOBE = struct.Struct('<QII%ds' % JOBE_CURSOR)
EVQT = struct.Struct('<QIIIIQ')   # EVQT: source portable, class RVA, type ID, place, flags, time bits
EVQT_UNMAPPED = 1
EVQT_RUNTIME = 2   # a source without a portable ID by its runtime ID
EVQT_PAYLOAD = 4   # an NPCCreatedEvent's NPC or a TurretDeactivatedEvent's turret instead of its source (session/join/join.h JOIN_EVQT_PAYLOAD), never UNMAPPED
GRAVD = struct.Struct('<QQII')   # GRAVD: ship, cached parent (portable IDs), view (relative), flags NONE/UNMAPPED
GRAVD_NONE, GRAVD_UNMAPPED = 1, 2
VIEWK = struct.Struct('<QIIII')   # VIEWK: component, view (relative), flags UNMAPPED/UNREAD, the view flags, the children count
VIEWKC = struct.Struct('<QQII')   # VIEWKC: component, child (portable IDs), view, place
VIEWK_UNMAPPED, VIEWK_UNREAD, VIEWK_CHILDREN = 1, 2, 65536
VIEWF = struct.Struct('<QIIII')   # VIEWF: component, its view flags and published attention (current view, the other)
VIEWM = struct.Struct('<Q32s32s')   # VIEWM: a component's published motion, the current view's and the other's
ADAPT = struct.Struct('<4Q10I')     # ADAPT (optional, v13): entry_start, cursor, tick_rate_epoch, tick_rate_start, protocol_version, kmax, epoch, k, lag, pilot_delay, dropped_mask, follows, tick_hz, flags
ADAPT_FLAG_ADAPTIVE, ADAPT_FLAG_TRATE_ARMED, ADAPT_FLAG_TRATE_PENDING, ADAPT_FLAG_FORWARD = 1, 2, 4, 8
assert ADAPT.size == 72
VIEWP = struct.Struct('<Q64s')   # VIEWP: a zone-held component, its settled published pose
# SHOOT: a weapon, its last shot time, its controller's +0x28 +0x40 +0x48 +0x50 +0x58 (double bits), aim, controller vtable RVA,
# the weapon's +0x30c..+0x30e, the controller's +0x84 +0x85, has a controller, padding
SHOOT = struct.Struct('<QQ5Q32sI3s2sB2sI')   # ... has controller, padding, the controller's aim cone (+0x80, float bits)
ATTK = struct.Struct('<QQ3QII')   # ATTK: a destructible, its attacker (portable), attack times (bits), method, kind (1: a ship's evasion, 2: a gun's chosen target, 3: a gun's aim point, 4: a shooter in a player's list)
LIVEF = struct.Struct('<QII')   # LIVEF: a component, the live flag bits to set and to clear (0x20 only)
SPEC = struct.Struct('<QIIIIQQ')   # SPEC: a component, a view cache specification entry: kind, flags, class, truncated, interval, last
NAVC = struct.Struct('<Q96s')   # NAVC: a ship, its navigation controller's cached transform and velocity (+0x60..+0xbf)
JOBS = struct.Struct('<QQIHH')  # JOBS: a job's ID hash (FNV-1a), its state's +0x48, its place in the job DB, active and waiting ships
GONE = struct.Struct('<Q')      # GONE: every saved census row of the session at T and the created rows of gone objects (portable ID, sorted); a joiner adds the absent rows it lacks
BODY = struct.Struct('<QII8I23II8I8I')   # BODY: portable, which, record flags, pose, motion (23 words), moving, pre, delta
BUPD = struct.Struct('<QQ')     # BUPD: a class-0x6f object's last build update (+0xa58, the double's bits)
LDC = struct.Struct('<Q113sB6x')   # LDC: the fields of a controller that flies by a formula, and which of X4's it is (0 slowing, 1 steady, 2 accelerating)
NAVT = struct.Struct('<Q30I')     # NAVT: a navigation controller's bank vectors +0x60..+0xaf, x, y, z lanes, two banks by role
NMESH = struct.Struct('<Q')       # NMESH: the nav mesh receipt, its build count, then the folded terms (sorted, each once)
NOCT = struct.Struct('<QQQQIBBBB')   # NOCT: the octree index table: a, b, c, d, class, flag, kind (0 head, 1 entry, 2 hidden, 3 shown), agreed, shown
AGTT = struct.Struct('<QQQQI12s')    # AGTT: per AGENT record, the Agent's times +0x658, +0xf40, +0xf38 (the doubles' bits), how a script told
#                                      it to fly: the word +0xf68, the bytes +0xf32, +0xf78, +0xf59..+0xf5b, the rest 0
AGTT_WAY = 5
AGCB = struct.Struct('<Q1024s')      # AGCB: command and probes, by role if header flags & 2
PBNK = struct.Struct('<QII'+NAV_BANK*2+'30I')   # PBNK: a pilot slot ship's Agent's banks by role (NAV's fields, NAVT's vectors)
PEND = struct.Struct('<QII')         # PEND: a component's nonzero pending view cache flags (+0x1e0), padding
GRAVB = struct.Struct('<QI3I')       # GRAVB: the Gravidar's mapped bounds by role (0 read, 1 write, 2 base): sector, x, y, r bits
VIEWL = struct.Struct('<QBB6s')      # VIEWL: an object's live view and player view flags (+0x3c8, +0x3c9), either set
IKV = struct.Struct('<QHHI24s')      # IKV: a skeleton IK joint's group, index and bytes +0x08..+0x1f (value, time, rate, target)
SHPW = struct.Struct('<Q6Q')        # SHPW: a ship's object words a load leaves at defaults
TRDN = struct.Struct('<Qd')         # TRDN: a container's next trade offer update (+0x928)
NPCA = struct.Struct('<QII48s')     # NPCA: an active NPC's flags, animation index and bytes +0x5b0 .. +0x5e0
JOBG = struct.Struct('<QQ')         # JOBG: a job's own generator word *(job+0x528), by its ID's FNV-1a hash
CODE = struct.Struct('<II')         # CODE: the object code counter and the game's code seed (one record)
ENGR = struct.Struct('<QdQdII')     # ENGR: an engine's boost ramp time (+0x2f0) and factor word (+0x2f8), travel ramp time (+0x338) and factor (+0x330)
RESV = struct.Struct('<QQQ112sd')   # RESV: a zone's space reservation (owner, index): box node+0x30 .. +0x9f raw, expiry +0xa0
CONN = struct.Struct('<QQQQ')       # CONN: an NPC's (or its partner's) connection (owner, ID) -> its partner (owner, ID), portable owners
WARP = struct.Struct('<QQII64s')    # WARP: a pending WarpEvent's source (portable), due time bits, place, flags, destination transform
LSTN = struct.Struct('<QQQIIII')    # LSTN: an event source's listener (source, owner, script hash, type, place, kind, flags)
NPCA_FLAGS_MAX, LSTN_KIND_MAX, ATTK_KIND_MAX, GUN_BARRELS, GUN_DOES_MAX = 4, 4, 7, 64, 3   # as join/package_read.h and records.h have them (a test compares): a package the gate writes and this file refuses ends the join
ANIS = struct.Struct('<QIHBBII14Q')  # ANIS: a part animation sequence (portable, part, stages, flags, waiting listeners, first stage, signature, start, +0x70, +0x78, +0x80, eight stage keys, state key, next state key)
ANIL = struct.Struct('<QIHBBIIQ')   # ANIL: a listener waiting in a sequence's unit (portable, part, place, flag, 0, class RVA, 0, component portable)
CUEI = struct.Struct('<QII')        # CUEI: an MD cue the save numbered (its live runtime ID, the save's ordinal, 0)
FOBJ = struct.Struct('<QQIIII')     # FOBJ: a region field's spawned object (region, object portable, field, place, flags, 0)
SRCS = struct.Struct('<QQQIIII')    # SRCS: a keyed listener's source (owner, script hash, source portable, kind, index, flags, 0)
UNDK = struct.Struct('<QQII200s')   # UNDK: a steering Agent's undocking behaviour (portable, its ID as a portable, flags, 0, +0x10 .. +0xd7)
ARES = struct.Struct('<QQQII192s')  # ARES: an Agent's result banks by role (portable, the banks' first-qword IDs as portables, flags, 0, banks)
OMGS = struct.Struct('<QII8760s')   # OMGS: a steering ship's OmegaSwitched controller (which 0/1), +0x10 .. +0x2248 raw
BNDS = struct.Struct('<Q51II')      # BNDS: a station's five bounding structs (+0xc90, +0xcc0, +0xcf0, +0xc60, +0xd20: 9 words each), six floats +0xd50
SHGR = struct.Struct('<QQIIdd')     # SHGR: a container's shield recharge group for a ship: value (+0x68), changed time (+0x70)
ECOS = struct.Struct('<Qdd')         # ECOS: a station's, build storage's or ship's next and last economy run (+0xa38, +0xa40)
RCNT = struct.Struct('<QII')         # RCNT: a created ship's or bay's reference count (+0x40)
ZREF = struct.Struct('<QiIQ')       # ZREF: an entry of the zone reference table (the zone's portable ID, count, 0, the time's bits)
assert ZREF.size == 24
SREF = struct.Struct('<II48s')     # SREF: a script value as the join save's <ref> writer was given it (kind 1 rotation, 2 position; 0; its bytes)
assert SREF.size == 56
PMOD = struct.Struct('<QQQ')      # PMOD: a processing module (portable ID), its next update time and its state's time (doubles' bits)
assert PMOD.size == 24
NEED = struct.Struct('<QQiBBH')   # NEED: a container (portable ID); which 0: its class and flags, 1 / 2: a ware (FNV-1a of its ID) and its amount
assert NEED.size == 24
ACCT = struct.Struct('<QQ')       # ACCT: a container (portable ID) and the handle of the account it trades on
assert ACCT.size == 16
KIDS = struct.Struct('<QQII')     # KIDS: a parent and a child (portable IDs), the class bucket and the child's place in it
assert KIDS.size == 24
DOOR = struct.Struct('<QQ')       # DOOR: a container (portable ID); flags 1 its dock doors are not set up, 2 its doors' map is empty
assert DOOR.size == 16
DRON = struct.Struct('<QIIII')    # DRON: a container (portable ID), its three pending drone modes and its user transport mode
assert DRON.size == 24
REFP = struct.Struct('<QQqqII')   # REFP: a container (portable ID), a ware (FNV-1a of its ID), buy and sell in hundredths, which list
assert REFP.size == 40
SPWN = struct.Struct('<QQQIIII')   # SPWN: a field-spawned object, its region, its area's sector (portables), field and area index, flags
assert SPWN.size == 40
DKEY = struct.Struct('<QQ')   # DKEY: a container and a key of its dock door map (portable IDs; key 0: one without)
assert DKEY.size == 16
DEFR = struct.Struct('<QIIQQQQQQII')   # DEFR: a deferred post at T: listener, class, place, time, stamp, word, the trade's parties, amount, flags
assert DEFR.size == 72
DEFR_ARRIVED, DEFR_RETURN = 0x2baab60, 0x2ba7788   # TradeCargoArrivedEvent (flags 1), ReturnUnitEvent (flags 2)
BCLK = struct.Struct('<QQIIQQ')   # BCLK: a body clock note: person, over tick, motion key, slot, start and whole time (bits)
assert BCLK.size == 40
BCLK_ENTRIES = 4096
BCLK_OBSERVED = 0x80000000   # the slot word's top bit: a note the body clock took from X4's answers (native_gate_body_clock_observe)
BCLK_SLOT = 0x7fffffff
TURT = struct.Struct('<Qd')     # TURT: a weapon's next weapon-mode update time (+0x360)
BAYF = struct.Struct('<QII')     # BAYF: a docking bay's flag +0x36c (a byte), pad 0
SMOV = struct.Struct('<Q64s')   # SMOV: a drifting wreck's part: its static movement controller's transform (+0x10, 64 bytes)
HWCF = struct.Struct('<QHHI')   # HWCF: a highway's access point: highway, index, the list's count, fraction (float bits)
assert HWCF.size == 16
HWCF_MAX = 256
assert ANIL.size == 32 and ANIS.size == 136 and CUEI.size == 16 and FOBJ.size == 32 and SRCS.size == 40 and UNDK.size == 224 and LSTN.size == 40 and ARES.size == 224 and WARP.size == 88 and CONN.size == 32 and RESV.size == 144 and SPLM.size == 1264 and SPLME.size == 192 and GRAVN.size == 32 and GRAVP.size == 80 and GRAVQ.size == 48 and JOBE.size == 128 and EVQT.size == 32 and GRAVD.size == 24 and VIEWK.size == 24 and VIEWKC.size == 24 and VIEWF.size == 24 and VIEWP.size == 72 and SHOOT.size == 104 and ATTK.size == 48 and LIVEF.size == 16 and SPEC.size == 40 and NAVC.size == 104 and JOBS.size == 24 and GONE.size == 8 and BODY.size == 208 and BUPD.size == 16 and LDC.size == 128 and NAVT.size == 128 and NMESH.size == 8 and NOCT.size == 40 and AGTT.size == 48 and AGCB.size == 1032 and PBNK.size == 376 and PEND.size == 16 and GRAVB.size == 24 and VIEWL.size == 16 and IKV.size == 40 and RCNT.size == 16 and ECOS.size == 24 and SHPW.size == 56 and TRDN.size == 16 and NPCA.size == 64 and JOBG.size == 16 and CODE.size == 8 and ENGR.size == 40 and SHGR.size == 40 and BNDS.size == 216 and OMGS.size == 8776
RECORDS = {SEC_IDS: IDS, SEC_CTX: CTX, SEC_WAKE: WAKE, SEC_WAKEVEC: WAKEVEC, SEC_MDHEAP: MDHEAP, SEC_HEALTH: HEALTH, SEC_POSE: POSE,
           SEC_SHIELD: SHIELD, SEC_NAV: NAV, SEC_ATTN: ATTN, SEC_KEYS: KEYS, SEC_PATH: PATH, SEC_REGION: REGION,
           SEC_FLIGHT: FLIGHT, SEC_SPLINE: SPLINE, SEC_AGENT: AGENT, SEC_ROUTE: ROUTE, SEC_PARAM: PARAM, SEC_DOCK: DOCK,
           SEC_STEER: STEER, SEC_STEERPT: ROUTE, SEC_SOLVER: SOLVER, SEC_BULLET: BULLET, SEC_GRAV: GRAV, SEC_GRAVC: GRAVC,
           SEC_GRAVS: GRAVS, SEC_SPLM: SPLM, SEC_SPLME: SPLME, SEC_SPLMSEG: SPLINE, SEC_GRAVN: GRAVN,
           SEC_GRAVP: GRAVP, SEC_GRAVQ: GRAVQ, SEC_JOBE: JOBE, SEC_EVQT: EVQT, SEC_GRAVD: GRAVD, SEC_VIEWK: VIEWK, SEC_VIEWKC: VIEWKC, SEC_VIEWF: VIEWF, SEC_VIEWP: VIEWP, SEC_SHOOT: SHOOT, SEC_ATTK: ATTK, SEC_LIVEF: LIVEF, SEC_SPEC: SPEC, SEC_NAVC: NAVC, SEC_JOBS: JOBS, SEC_GONE: GONE, SEC_BODY: BODY, SEC_BUPD: BUPD, SEC_LDC: LDC, SEC_NAVT: NAVT, SEC_NMESH: NMESH, SEC_NOCT: NOCT, SEC_AGTT: AGTT, SEC_AGCB: AGCB, SEC_PBNK: PBNK, SEC_PEND: PEND, SEC_GRAVB: GRAVB, SEC_VIEWL: VIEWL, SEC_IKV: IKV, SEC_RCNT: RCNT, SEC_ECOS: ECOS, SEC_SHPW: SHPW, SEC_TRDN: TRDN, SEC_NPCA: NPCA, SEC_JOBG: JOBG, SEC_CODE: CODE, SEC_ENGR: ENGR, SEC_SHGR: SHGR, SEC_BNDS: BNDS, SEC_OMGS: OMGS, SEC_RESV: RESV, SEC_PCSV: SOLVER, SEC_CONN: CONN, SEC_WARP: WARP, SEC_ARES: ARES, SEC_LSTN: LSTN, SEC_UNDK: UNDK, SEC_SRCS: SRCS, SEC_FOBJ: FOBJ, SEC_CUEI: CUEI, SEC_ANIS: ANIS, SEC_ANIL: ANIL, SEC_ZREF: ZREF, SEC_SREF: SREF, SEC_PMOD: PMOD, SEC_NEED: NEED, SEC_ACCT: ACCT, SEC_KIDS: KIDS, SEC_DOOR: DOOR, SEC_DRON: DRON, SEC_REFP: REFP, SEC_SPWN: SPWN, SEC_DKEY: DKEY, SEC_DEFR: DEFR, SEC_BCLK: BCLK, SEC_HWCF: HWCF, SEC_TURT: TURT, SEC_SMOV: SMOV, SEC_BAYF: BAYF, SEC_VIEWM: VIEWM, SEC_ADAPT: ADAPT}
GATE_FIELDS = ('tick', 'game', 'real', 'wire_version', 'clients', 'lookahead', 'tick_hz', 'slot', 'md_seq', 'rid_next',
               'created_generation', 'created_live', 'identities', 'ctx_count', 'wake_count', 'vec_index', 'vec0', 'vec1',
               'md_count', 'md_void', 'md_release', 'md_queued', 'unsupported', 'digest', 'portable', 'save_us',
               'capture_us', 'ambiguous', 'flags', 'fixture', 'flight', 'cid', 'unpaused')
FLAG_DIAGNOSTIC, FLAG_NO_SAVE = 1, 2
ACTOR_CAPACITY = 30                           # the gate's fixture actor slots (determinism/creation/registry.h ACTOR_CAPACITY: 15 + 16 - 1)
# The session's view of each snapshot fixture actor at T (GATE fixture, one byte per actor; session/snapshot_fixture.h
# SNAPSHOT_VIEW_*): what its gate binds. A joiner binds only nav (with the Agent), drift (a wreck's drift controller) and
# bare (no controller), each equal to its own loaded actor's view. Here as twelve digits; NO_FIXTURE when none was bound.
FIXTURE_VIEWS = ('unset', 'nav', 'drift', 'bare', 'other', 'lost')
NO_FIXTURE = '0'*12
assert HEADER.size == 96 and SECTION.size == 48 and GATE.size == 256
assert (IDS.size, CTX.size, WAKE.size, WAKEVEC.size, MDHEAP.size, HEALTH.size, POSE.size) == (24, 24, 40, 40, 48, 48, 64)
assert (SHIELD.size, NAV.size, ATTN.size, KEYS.size) == (40, 280, 24, 16)
assert (PATH.size, REGION.size) == (32, 32)
assert (FLIGHT.size, SPLINE.size) == (232, 176) and sum(n for _, n in FLIGHT_RANGES) == FLIGHT_STATE
assert AGENT.size == 144 and [older.size for older in AGENT_OLDER] == [104, 128] and ROUTE.size == 232
assert PARAM.size == 1168 and DOCK.size == 200
assert STEER.size == 832


def flight_shape(flights, splines):
    """session/join/join_world.h join_flight_shape: every FLIGHT record well formed (a linear model with its spline lengths, another
    model kind only), and SPLINE exactly the records they name, in (portable, part, index) order. False otherwise."""
    j = 0
    for portable, kind, flags, segments, pairs, state, reserved in flights:
        if not portable or not kind or reserved or flags & ~7 or segments > FLIGHT_SEGMENTS or pairs > FLIGHT_PAIRS:
            return False
        if flags & FLIGHT_OTHER:
            if flags != FLIGHT_OTHER or kind == FLIGHT_LINEAR or any(state):
                return False
        elif kind == FLIGHT_HIGHWAY:
            if flags or segments or pairs or any(state[FLIGHT_HIGHWAY_WORDS:]):
                return False
        elif kind != FLIGHT_LINEAR:
            return False
        if flags & (FLIGHT_OTHER | FLIGHT_UNCARRIED) and (segments or pairs):
            return False
        for k in range(segments):
            if j >= len(splines) or splines[j][:3] != (portable, 0, k) or any(splines[j][3][FLIGHT_BEZIER_AT:FLIGHT_BEZIER_AT+8]):
                return False
            j += 1
        for k in range((pairs+FLIGHT_PAIRS_PER-1)//FLIGHT_PAIRS_PER):
            used = min(pairs-k*FLIGHT_PAIRS_PER, FLIGHT_PAIRS_PER)
            if j >= len(splines) or splines[j][:3] != (portable, 1, k) or any(splines[j][3][8*used:]):
                return False
            j += 1
    return j == len(splines)


def agent_shape(flights, agents):
    """session/join/join_world.h join_agent_shape: one AGENT record per FLIGHT record, in its order; formation 0 or 1, the unused
    flag bytes 0. False otherwise."""
    if len(agents) != len(flights):
        return False
    for flight, agent in zip(flights, agents):
        portable, flags, formation = agent[0], agent[19], agent[23]
        if portable != flight[0] or formation > 1 or any(flags[len(AGENT_FLAG_AT):]):
            return False
    return True


def route_shape(agents, routes):
    """session/join/join_world.h join_route_shape: one ROUTE head per AGENT record, in its order (the lengths AGENT names), each
    followed by exactly its points (none for a head flagged other); unused fields 0, a reference without a portable ID 0. False
    otherwise."""
    j = 0
    for agent in agents:
        if j >= len(routes):
            return False
        portable, kind, lst, index, flags, reserved, refs, data = routes[j][0], routes[j][1], routes[j][2], routes[j][3], \
            routes[j][4], routes[j][5], routes[j][6:11], routes[j][11]
        j += 1
        n = struct.unpack_from('<HH', data)
        forced = flags & ROUTE_FORCED
        allowed = ROUTE_UNMAPPED | ROUTE_OTHER | ROUTE_LINEAR
        if forced:
            allowed |= ROUTE_FORCED | ROUTE_FORCE_UNMAPPED
        if (portable != agent[0] or kind != ROUTE_HEAD or lst or index or reserved or flags & ~allowed
                or forced != (routes[0][4] & ROUTE_FORCED)
                or (not flags & ROUTE_LINEAR and (refs[0] or flags & 1))
                or ((not forced or flags & ROUTE_FORCE_UNMAPPED) and any(data[16:24]))
                or n != (agent[20], agent[21]) or any(data[10:12]) or any(data[24:])):
            return False
        if any(ref and flags >> slot & 1 for slot, ref in enumerate(refs)):
            return False
        if flags & ROUTE_OTHER:
            continue
        if max(n) > ROUTE_POINTS:
            return False
        for want in range(2):
            for k in range(n[want]):
                if j >= len(routes):
                    return False
                p_portable, p_kind, p_list, p_index, p_flags, p_reserved = routes[j][:6]
                p_refs, p_data = routes[j][6:11], routes[j][11]
                j += 1
                if p_portable != portable or p_kind != ROUTE_POINT or p_list != want or p_index != k or p_reserved or \
                        p_flags & ~(3 | ROUTE_SUB | ROUTE_CONN | ROUTE_SUB_CONN) or any(p_refs[2:]) or p_data[ROUTE_PAD] or \
                        (p_refs[0] and p_flags & 1) or (p_refs[1] and p_flags & 2):
                    return False
                if not p_flags & ROUTE_SUB and (p_refs[1] or p_flags & (2 | ROUTE_SUB_CONN) or any(p_data[0x68:])):
                    return False
    return j == len(routes)


def param_shape(agents, params):
    """session/join/join_world.h join_param_shape: one PARAM record per AGENT record, in its order; reserved, unused flags and each
    block's pad 0, an ID beside its role's unmapped bit refused. False otherwise."""
    if len(params) != len(agents):
        return False
    for agent, (portable, flags, reserved, *blocks) in zip(agents, params):
        if portable != agent[0] or reserved or flags & ~7:
            return False
        for role, block in enumerate(blocks):
            ident, = struct.unpack_from('<Q', block, PARAMB_ID)
            if any(block[PARAMB_PAD:]) or (ident and flags >> role & 1):
                return False
    return True


def dock_shape(docks):
    """session/join/join_world.h join_dock_shape: a dock or undock controller's record, its unused fields 0 (an undock controller's
    second option and vectors 8..13), options 0 or 1. False otherwise."""
    for portable, kind, flags, time, animation, option, reserved, *xyz in docks:
        if not portable or kind not in (DOCK_VT, UNDOCK_VT) or flags or reserved or option[0] > 1 or option[1] > 1:
            return False
        if kind == UNDOCK_VT and (option[1] or any(xyz[8*3:])):
            return False
    return True


def steer_shape(flights, steers, points):
    """session/join/join_world.h join_steer_shape: one STEER record per FLIGHT record of a steering model, in its order; unused model
    bytes 0, a behaviour's state only as its class carries it (an unknown class flagged uncarried, state 0), an ID beside its
    unmapped bit refused; a host of 0.29.0.3 or older knows fewer classes and flags the others (its packages have this version,
    and a newer server serves its joins too; the joiner's gate asks by its own table); STEERPT exactly the points each record names (none when flagged STEER_POINTS), each a ROUTE point of list
    STEER_LIST. False otherwise."""
    model = steer_bytes(STEER_RANGES)
    k = j = 0
    for flight in flights:
        if flight[1] != STEER_VT:
            continue
        if k >= len(steers):
            return False
        portable, flags, kind, ref0, ref1, b0, b1, count, contacts, reserved, blob, s0, s1 = steers[k]
        k += 1
        if portable != flight[0] or kind != STEER_VT or reserved or flags & ~63 or any(blob[model:]) or \
                (ref0 and flags & 1) or (ref1 and flags & 2):
            return False
        for slot, (behaviour, state) in enumerate(((b0, s0), (b1, s1))):
            uncarried = bool(flags & STEER_UNCARRIED0 << slot)
            ranges = STEER_CLASSES.get(behaviour) if behaviour else None
            if (not behaviour and uncarried) or (behaviour and ranges is None and not uncarried):
                return False
            if any(state[steer_bytes(ranges)+STEER_OLDER_TAIL.get(behaviour, 0) if ranges and not uncarried else 0:]):
                return False
        if flags & STEER_POINTS:
            continue
        if count > ROUTE_POINTS:
            return False
        for index in range(count):
            if j >= len(points):
                return False
            p_portable, p_kind, p_list, p_index, p_flags, p_reserved = points[j][:6]
            p_refs, p_data = points[j][6:11], points[j][11]
            j += 1
            if p_portable != portable or p_kind != ROUTE_POINT or p_list != STEER_LIST or p_index != index or p_reserved or \
                    p_flags & ~(3 | ROUTE_SUB | ROUTE_CONN | ROUTE_SUB_CONN) or any(p_refs[2:]) or p_data[ROUTE_PAD] or \
                    (p_refs[0] and p_flags & 1) or (p_refs[1] and p_flags & 2):
                return False
            if not p_flags & ROUTE_SUB and (p_refs[1] or p_flags & (2 | ROUTE_SUB_CONN) or any(p_data[0x68:])):
                return False
    return k == len(steers) and j == len(points)


def steer_differences(left, right):
    """The object offsets where two savers' STEER records of one model differ ('model+0x..', 'b0+0x..', 'ref0', 'flags', ...): the
    bytes a saver_disagree naming STEER says are per process (then carried as 0, like FLIGHT's padding)."""
    names = ('portable', 'flags', 'kind', 'ref0', 'ref1', 'b0', 'b1', 'points', 'contacts', 'reserved')
    out = [name for name, x, y in zip(names, left, right) if x != y]
    model = steer_offsets(STEER_RANGES)
    out += [f'model+{model[i]:#x}' for i, (x, y) in enumerate(zip(left[10], right[10])) if x != y and i < len(model)]
    for slot in range(2):
        ranges = STEER_CLASSES.get(left[5+slot]) or ()
        at = steer_offsets(ranges)
        out += [f'b{slot}+{at[i]:#x}' for i, (x, y) in enumerate(zip(left[11+slot], right[11+slot])) if x != y and i < len(at)]
    return out


def solver_shape(records):
    """session/join/join_world.h join_solver_shape: by portable ID, each once; known flags, 0 reserved; the pointer list in offset order, each
    value in range (an offset into the object, an RVA into the image), the rest of the list 0; none on a record flagged OVERFLOW or UNKNOWN."""
    last = 0
    for portable, flags, _, pointers, reserved, listed, data in records:
        if not portable or portable <= last or flags & ~7 or reserved or pointers > SOLVER_POINTERS or (flags & (SOLVER_OVERFLOW | SOLVER_UNKNOWN) and pointers):
            return False
        last = portable
        entries = struct.unpack('<%dI' % SOLVER_POINTERS, listed)
        if any(entries[pointers:]):
            return False
        previous = -1
        for entry in entries[:pointers]:
            at = (entry >> 1)*8
            if at+8 > SOLVER_BYTES or entry >> 1 <= previous:
                return False
            previous = entry >> 1
            if struct.unpack_from('<Q', data, at)[0] >= (SOLVER_IMAGE if entry & 1 else SOLVER_BYTES):
                return False
    return True


def bullet_shape(records):
    """session/join/join_world.h join_bullet_shape: by (zone, position), index counting each zone's bullets, known flags, a shooter only without
    its bit, a macro name of printable characters with 0 behind it, none with its bit."""
    previous = None
    for zone, shooter, position, index, flags, motion_kind, macro, _, _ in records:
        same = previous is not None and previous[0] == zone
        if not zone or (previous is not None and (zone, position) <= previous[:2]) or index != (previous[2]+1 if same else 0) or flags & ~15 or \
                (flags & BULLET_NO_SHOOTER and shooter) or (flags & BULLET_NO_MOTION and motion_kind) or \
                (flags & BULLET_BEAM and motion_kind != BULLET_SCALE):
            return False
        name = macro.split(b'\0', 1)[0]
        if len(name) == BULLET_MACRO or any(not 33 <= c <= 126 for c in name) or any(macro[len(name):]) or bool(flags & BULLET_NO_MACRO) == bool(name):
            return False
        previous = (zone, position, index)
    return True


def solver_differences(left, right):
    """The qword offsets where two savers' SOLVER records of one Agent differ ('q+0x..'; 'pointers': the pointer lists). The constructor's
    unset bytes are expected among them (session/join/join.h)."""
    out = ['pointers'] if left[3] != right[3] or left[5] != right[5] else []
    a, b = left[6], right[6]
    if a != b:
        out += [f'q+{at:#x}' for at in range(0, SOLVER_BYTES, 8) if a[at:at+8] != b[at:at+8]]
    return out


def grav_shape(grav, gravc, gravs):
    """session/join/join_world.h join_grav_shape: GRAV by owner, each once, an active or passive kind with its flag, no contacts on a passive
    or uncarried unit; GRAVC exactly each unit's counted contacts in (list, index) order, a contact 0 only with its flag; GRAVS by kind
    then index (sources counted from 0), SEEN and a value only on a mapped sector, portable 0 only with its flag."""
    at, last = 0, 0
    for portable, kind, flags, *rest in grav:
        counts = rest[:GRAV_LISTS]
        active = kind == GRAV_ACTIVE_VT
        if not portable or portable <= last or (not active and kind != GRAV_PASSIVE_VT) or flags & ~3 or bool(flags & GRAV_ACTIVE) != active:
            return False
        last = portable
        for lst, count in enumerate(counts):
            if (not active or flags & GRAV_UNCARRIED) and count:
                return False
            for k in range(count):
                if at >= len(gravc):
                    return False
                owner, li, index, contact, cflags, reserved = gravc[at]
                if owner != portable or li != lst or index != k or cflags & ~3 or cflags == 3 or reserved or (not contact) != bool(cflags & GRAVC_UNMAPPED):
                    return False
                at += 1
    if at != len(gravc):
        return False
    previous = None
    for at, (portable, value, kind, index, flags, reserved) in enumerate(gravs):
        if kind == GRAVS_LISTED:               # behind the cursor, counted from 0, in the order of their keys
            before = gravs[at-1] if at else None
            if before is None or before[2] < GRAVS_CURSOR or not portable or value or flags or reserved or \
                    index != (before[3]+1 if before[2] == GRAVS_LISTED else 0) or (index and portable < before[0]):
                return False
            continue
        if kind == GRAVS_CURSOR:               # once, last but for its round's sectors, portable 0, no flags, a cursor inside the list (determinism/scripts/radar/gravidar_round_robin.h)
            if portable or flags or reserved or not index or value >= index or (at+1 != len(gravs) and gravs[at+1][2] != GRAVS_LISTED) \
                    or (at and gravs[at-1][2] >= GRAVS_CURSOR):
                return False
            continue
        if kind > GRAVS_SECTOR or flags & ~3 or reserved or (not portable) != bool(flags & GRAVS_UNMAPPED) or \
                (flags & GRAVS_SEEN and kind != GRAVS_SECTOR) or ((kind != GRAVS_SECTOR or not portable) and value):
            return False
        if at and kind < gravs[at-1][2] or previous is not None and (kind < previous[0] or (kind == previous[0] and index <= previous[1])):
            return False
        if kind != GRAVS_SECTOR and index != (previous[1]+1 if previous is not None and previous[0] == kind else 0):
            return False
        previous = (kind, index)
    return True


def splm_shape(splm, splme, splmseg):
    """session/join/join_world.h join_splm_shape: SPLM by portable ID, known flags, requests with their flag, nothing under an uncarried
    record; SPLME exactly entries[0] then entries[1] entries per model (entry pointer 0, no counts without a spline); SPLMSEG exactly each
    spline's segments (part list*2, BezierSpline vtable 0) and ceil(pairs/20) pair records (part list*2+1, unused tail 0) in (part, index)
    order."""
    ei = gi = 0
    last = 0
    for r in splm:
        portable, flags, e0, e1, requests, s0, s1, p0, p1, r0, r1, _ = r
        if not portable or portable <= last or flags & ~3 or r0 or r1 or (not flags & SPLM_REQUESTS) != (not requests) or \
                e0 > SPLM_ENTRIES or e1 > SPLM_ENTRIES:
            return False
        if flags & SPLM_UNCARRIED and (e0 or e1 or s0 or s1 or p0 or p1):
            return False
        last = portable
        seg = {0: [s0], 1: [s1], 2: [], 3: []}
        pair = {0: [p0], 1: [p1], 2: [], 3: []}
        for lst, count in ((0, e0), (1, e1)):
            for k in range(count):
                if ei >= len(splme):
                    return False
                x = splme[ei]
                if x[0] != portable or x[1] != lst or x[2] != k or x[3] & ~1 or x[6] or (not x[3] & SPLME_SPLINE and (x[4] or x[5])) or \
                        x[4] > FLIGHT_SEGMENTS or x[5] > FLIGHT_PAIRS or any(x[7][:8]):
                    return False
                seg[2+lst].append(x[4])
                pair[2+lst].append(x[5])
                ei += 1
        for lst in range(4):
            for kind in (0, 1):
                for element, (ns, np_) in enumerate(zip(seg[lst], pair[lst])):
                    want = (np_+FLIGHT_PAIRS_PER-1)//FLIGHT_PAIRS_PER if kind else ns
                    for k in range(want):
                        if gi >= len(splmseg):
                            return False
                        owner, part, index, data = splmseg[gi]
                        if owner != portable or part != lst*2+kind or index != (element << 16 | k):
                            return False
                        if not kind and any(data[FLIGHT_BEZIER_AT:FLIGHT_BEZIER_AT+8]):
                            return False
                        if kind:
                            used = min(np_-k*FLIGHT_PAIRS_PER, FLIGHT_PAIRS_PER)
                            if any(data[used*8:]):
                                return False
                        gi += 1
    return ei == len(splme) and gi == len(splmseg)


def gravn_shape(gravn):
    """session/join/join_world.h join_gravn_shape: strictly by (sector, zone, neighbour), a sector and a zone, NONE alone for its zone with
    neighbour 0, else a neighbour."""
    for i, (sector, zone, neighbour, flags, reserved) in enumerate(gravn):
        if not sector or not zone or reserved or flags & ~GRAVN_NONE or (not neighbour) != bool(flags & GRAVN_NONE):
            return False
        if i and gravn[i-1][:3] >= (sector, zone, neighbour):
            return False
        if flags & GRAVN_NONE and ((i and gravn[i-1][:2] == (sector, zone)) or (i+1 < len(gravn) and gravn[i+1][:2] == (sector, zone))):
            return False
    return True


def gravp_shape(gravp):
    """session/join/join_world.h join_gravp_shape: strictly by (object, view), a portable ID, view 0 or 1, only PRESENT, no pose without it."""
    for i, (portable, rel, flags, pose) in enumerate(gravp):
        if not portable or rel > 1 or flags & ~GRAVP_PRESENT or (i and gravp[i-1][:2] >= (portable, rel)):
            return False
        if not flags & GRAVP_PRESENT and any(pose):
            return False
    return True


def gravq_shape(gravq):
    """session/join/join_world.h join_gravq_shape: by index from 0, flags UNMAPPED/OTHER only, no portable ID exactly with UNMAPPED."""
    for i, (portable, index, kind, flags, event, time, q0, q1) in enumerate(gravq):
        if index != i or flags & ~3 or (not portable) != bool(flags & GRAVQ_UNMAPPED):
            return False
    return True


def jobe_shape(jobe):
    """session/join/join_world.h join_jobe_shape: at most one, flags ENABLED/RUNNING/GATE only, a printable cursor shorter than the field."""
    if len(jobe) > 1:
        return False
    for last, flags, length, cursor in jobe:
        if flags & ~7 or length >= JOBE_CURSOR or any(cursor[length:]) or any(not 33 <= c <= 126 for c in cursor[:length]):
            return False
    return True


def _evqt_key(r):
    return (r[0], r[1], struct.unpack('<d', struct.pack('<Q', r[5]))[0], r[3])


def evqt_shape(evqt):
    """session/join/join_world.h join_evqt_shape: sorted by (portable, class, time, place), known flags, UNMAPPED exactly without a
    source and never with RUNTIME or PAYLOAD."""
    for i, r in enumerate(evqt):
        if (r[4] & ~(EVQT_UNMAPPED | EVQT_RUNTIME | EVQT_PAYLOAD) or (r[4] & EVQT_UNMAPPED and r[4] & (EVQT_RUNTIME | EVQT_PAYLOAD))
                or (not r[0]) != bool(r[4] & EVQT_UNMAPPED) or (i and _evqt_key(evqt[i-1]) > _evqt_key(r))):
            return False
    return True


def gravd_shape(gravd):
    """session/join/join_world.h join_gravd_shape: by (ship, view) each once, view 0/1, flags NONE or UNMAPPED, a parent exactly without."""
    for i, (portable, parent, rel, flags) in enumerate(gravd):
        if not portable or rel > 1 or flags & ~3 or flags == 3 or (not parent) != bool(flags) or (i and gravd[i-1][0:3:2] >= (portable, rel)):
            return False
    return True


def viewk_shape(viewk, viewkc):
    """session/join/join_world.h join_viewk_shape: by (component, view) each once, view 0/1, flags UNMAPPED/UNREAD, UNREAD without children;
    VIEWKC exactly each record's children in order, a child 0 exactly under UNMAPPED."""
    j = 0
    for i, (portable, rel, flags, vflags, count) in enumerate(viewk):
        if not portable or rel > 1 or flags & ~3 or count > VIEWK_CHILDREN or (flags & VIEWK_UNREAD and count) or \
                (i and viewk[i-1][0:2] >= (portable, rel)):
            return False
        zero = False
        for x in range(count):
            if j >= len(viewkc) or (viewkc[j][0], viewkc[j][2], viewkc[j][3]) != (portable, rel, x):
                return False
            zero = zero or not viewkc[j][1]
            j += 1
        if zero != bool(flags & VIEWK_UNMAPPED):
            return False
    return j == len(viewkc)


def bullet_differences(left, right):
    """The object offsets where two savers' BULLET records of one projectile differ ('fields' for its named ones, 'bullet+0x..', 'motion+0x..')."""
    out = ['fields'] if left[:7] != right[:7] else []
    for name, x, y in (('bullet', left[7], right[7]), ('motion', left[8], right[8])):
        out += [f'{name}+{at:#x}' for at in range(0, len(x), 8) if x[at:at+8] != y[at:at+8]]
    return out


def path_shape(records):
    """session/join/join_world.h join_path_shape: the two vector records, every batch of each, every member of each batch in
    order, then the new agents; a cursor inside a non-empty batch, 0 in an empty one; portable present exactly without the
    local flag. False: not a PATH section."""
    r, i, batches = records, 0, []
    for v in (0, 1):
        if i >= len(r):
            return False
        portable, kind, vector, batch, position, value, flags = r[i]
        if kind != PATH_MANAGER or vector != v or position or portable or flags or batch > PATH_BATCHES_MAX or \
                (value >= batch if batch else value != 0):
            return False
        batches.append(batch)
        i += 1
    first = i
    for v in (0, 1):
        for b in range(batches[v]):
            if i >= len(r):
                return False
            portable, kind, vector, batch, position, value, flags = r[i]
            if kind != PATH_BATCH or vector != v or batch != b or portable or flags > 255 or value > PATH_LIST_MAX or \
                    (position >= value if value else position != 0):
                return False
            i += 1
    def member(record, kind_wanted, v, b, p):
        portable, kind, vector, batch, position, value, flags = record
        return (kind == kind_wanted and vector == v and batch == b and position == p and not value and not flags & ~PATH_LOCAL and
                (portable == 0) == bool(flags & PATH_LOCAL))
    at = first
    for v in (0, 1):
        for b in range(batches[v]):
            for p in range(r[at][5]):
                if i >= len(r) or not member(r[i], PATH_MEMBER, v, b, p):
                    return False
                i += 1
            at += 1
    for p, record in enumerate(r[i:]):
        if not member(record, PATH_PENDING, 0, 0, p):
            return False
    return True


def _records(kind, payload, count):
    if kind == SEC_GATE:
        if count != 1 or len(payload) != GATE.size:
            raise JoinError('gate_shape')
        values = GATE.unpack(payload)
        gate = dict(zip(GATE_FIELDS, values))
        gate['digest'] = gate['digest'].decode('ascii', 'replace')
        gate['portable'] = gate['portable'].hex()
        if any(view >= len(FIXTURE_VIEWS) for view in gate['fixture']):
            raise JoinError('gate_fixture')
        gate['fixture'] = ''.join(str(view) for view in gate['fixture'])
        gate['flight'] = list(gate['flight'])   # each fixture actor's flight sample init generation at T
        return gate
    if kind == SEC_RRCS:   # 16-byte records: the state's length u64, its bytes, zeros (lockstep_join.h join_rrcs_bytes)
        if len(payload) != count*16 or count < 1:
            raise JoinError('rrcs_shape')
        length = struct.unpack_from('<Q', payload)[0]
        if not 4 <= length <= len(payload)-8 or len(payload)-8-length >= 16 or any(payload[8+length:]):
            raise JoinError('rrcs_shape')
        return bytes(payload[8:8+length])
    if kind in TEXT_SECTIONS:
        text = payload.decode('ascii')
        lines = [line for line in text.split('\n') if line]
        if len(lines) != count or (text and not text.endswith('\n')) or re.search(r'[^\n -~]', text):
            raise JoinError(f'{SECTION_NAMES[kind]}_shape')
        return lines
    shape = RECORDS[kind]
    if kind == SEC_AGENT and count:   # an older host's: fewer words a record
        shape = next((older for older in AGENT_OLDER if len(payload) == count*older.size), shape)
    size = OLDER_SIZES.get(kind)
    if size and count and len(payload) == count*size:   # an older host's: what it did not know reads as 0
        payload = b''.join(payload[i*size:(i+1)*size]+bytes(shape.size-size) for i in range(count))
    if len(payload) != count*shape.size:
        raise JoinError(f'{SECTION_NAMES[kind]}_shape')
    return [shape.unpack_from(payload, i*shape.size) for i in range(count)]


ATTK_KINDS = ('attack times', "a ship's evasion", "a gun's chosen target", "a gun's aim point", 'who shot at a player', "a gun's barrels",
              'missiles on the way', "a gun's magazine and aim")


def attk_fault(rows):
    """The first ATTK row that breaks the rule, as text; None: none does. r[6] is its kind: 1 a ship's evasion (time, float);
    2 the target a gun chose last (r[1]); 3 a gun's aim point (four floats); 4 a shooter, the player it shot at (r[1]) and until
    when; 5 a gun's last and next barrel and what it does; 6 how many missiles fly at a ship and 1 when they are enough;
    7 what a gun's next shot waits for: since when it aims and charges, how far it aims and its shots left, 1 with a controller
    and 2 charged (r[5]); 0 attack times."""
    def key(r):
        return r[0], r[6], r[1] if r[6] == 4 else 0
    for i, r in enumerate(rows):
        kind = r[6]
        if not r[0]:
            why = 'has no object'
        elif kind > ATTK_KIND_MAX:
            why = 'is of a kind nobody knows'
        elif i and key(rows[i - 1]) >= key(r):
            why = 'stands there twice' if key(rows[i - 1]) == key(r) else 'is not in order'
        elif (not r[2] or r[3] > 0xffffffff or r[4] or r[1] or r[5] if kind == 1 else
              r[2] | r[3] | r[4] | r[5] if kind == 2 else
              r[4] | r[1] | r[5] if kind == 3 else
              not r[1] or not r[2] or r[3] | r[4] | r[5] if kind == 4 else
              not (r[2] | r[3] | r[4]) or max(r[2], r[3]) >= GUN_BARRELS or r[4] > GUN_DOES_MAX or r[1] or r[5] if kind == 5 else
              not (r[2] | r[3]) or r[3] > 1 or r[4] | r[1] | r[5] if kind == 6 else
              r[1] or r[5] > 3 or not r[5] & 1 and r[2] | r[3] | r[4] & 0xffffffff | r[5] if kind == 7 else
              not (r[2] | r[3] | r[4])):
            why = 'holds what its kind can not'
        else:
            continue
        name = ATTK_KINDS[kind] if kind <= ATTK_KIND_MAX else '?'
        return (f'row {i} of {len(rows)} ({name}) {why}: {" ".join(f"{v:x}" for v in r)}'
                + (f'; the row before: {" ".join(f"{v:x}" for v in rows[i - 1])}' if i else ''))
    return None


def read_package(data):
    """bytes (or a path) -> {'header': {...}, 'sections': {name: records}}; JoinError(reason) on any mismatch."""
    if isinstance(data, (str, Path)):
        data = Path(data).read_bytes()
    if len(data) < HEADER.size+32:
        raise JoinError('package_length')
    if hashlib.sha256(data[:-32]).digest() != data[-32:]:
        raise JoinError('package_sha')
    magic, version, count, tick, game, real, save_sha, save_bytes, slot, flags, reserved = HEADER.unpack_from(data)
    if magic != MAGIC or version not in PACKAGE_VERSIONS or reserved or count > 105:
        raise JoinError('package_magic')
    header = {'tick': tick, 'game': game, 'real': real, 'save_sha': save_sha.hex(), 'save_bytes': save_bytes, 'slot': slot,
              'flags': flags, 'sections': count, 'version': version}
    last = LAST_SECTION[version]
    at, sections, end = HEADER.size, {}, len(data)-32
    for _ in range(count):
        if end-at < SECTION.size:
            raise JoinError('section_truncated')
        kind, records, size, digest = SECTION.unpack_from(data, at)
        at += SECTION.size
        if kind not in SECTION_NAMES or (kind > last and not (kind in (SEC_RRCS, SEC_VIEWM, SEC_ADAPT) and version >= 13)) or SECTION_NAMES[kind] in sections or \
                size > end-at:
            raise JoinError('section_head')
        payload = data[at:at+size]
        at += size
        if hashlib.sha256(payload).digest() != digest:
            raise JoinError(f'{SECTION_NAMES[kind]}_sha')
        sections[SECTION_NAMES[kind]] = _records(kind, payload, records)
    if at != end or 'gate' not in sections or (version >= 2 and not all(SECTION_NAMES[k] in sections for k in WORLD_SECTIONS)) or \
            (version >= 3 and not all(SECTION_NAMES[k] in sections for k in WORLD3_SECTIONS)) or \
            (version >= 4 and not all(SECTION_NAMES[k] in sections for k in WORLD4_SECTIONS)) or \
            (version >= 5 and not all(SECTION_NAMES[k] in sections for k in WORLD5_SECTIONS)) or \
            (version >= 6 and not all(SECTION_NAMES[k] in sections for k in WORLD6_SECTIONS)) or \
            (version >= 7 and not all(SECTION_NAMES[k] in sections for k in WORLD7_SECTIONS)) or \
            (version >= 8 and not all(SECTION_NAMES[k] in sections for k in WORLD8_SECTIONS)) or \
            (version >= 9 and not all(SECTION_NAMES[k] in sections for k in WORLD9_SECTIONS)) or \
            (version >= 10 and not all(SECTION_NAMES[k] in sections for k in WORLD10_SECTIONS)) or \
            (version >= 11 and not all(SECTION_NAMES[k] in sections for k in WORLD11_SECTIONS)) or \
            (version >= 12 and not all(SECTION_NAMES[k] in sections for k in WORLD12_SECTIONS)) or \
            (version >= 13 and not all(SECTION_NAMES[k] in sections for k in WORLD13_SECTIONS)):
        raise JoinError('package_layout')
    for name in ('health', 'pose', 'shield', 'nav', 'attn', 'flight', 'dock', 'steer'):   # sorted by portable ID, each once (world_order)
        keys = [r[0] for r in sections.get(name, [])]
        if any(b <= a for a, b in zip(keys, keys[1:])):
            raise JoinError('world_order')
    for key, table, actor in sections.get('keys', []):         # a known table; an actor only in the actor tables
        if not key or table not in KEY_TABLES or (not 1 <= actor <= ACTOR_CAPACITY if table >= 4 else actor):
            raise JoinError('keys_shape')
    keys = [(table, key) for key, table, _ in sections.get('keys', [])]
    if any(b <= a for a, b in zip(keys, keys[1:])):
        raise JoinError('world_order')
    regions = sections.get('region', [])                      # version 4: by (region, field), each once
    if any(not region or flags for region, _, _, _, flags in regions):
        raise JoinError('region_shape')
    fields = [(region, field) for region, _, _, field, _ in regions]
    if any(b <= a for a, b in zip(fields, fields[1:])):
        raise JoinError('world_order')
    if version >= 4 and not path_shape(sections['path']):
        raise JoinError('path_shape')
    if not flight_shape(sections.get('flight', []), sections.get('spline', [])):   # version 5
        raise JoinError('flight_shape')
    if version >= 6 and not agent_shape(sections['flight'], sections['agent']):
        raise JoinError('agent_shape')
    if version >= 7 and not route_shape(sections['agent'], sections['route']):
        raise JoinError('route_shape')
    if version >= 8 and not param_shape(sections['agent'], sections['param']):
        raise JoinError('param_shape')
    if not dock_shape(sections.get('dock', [])):
        raise JoinError('dock_shape')
    if version >= 9 and not steer_shape(sections['flight'], sections['steer'], sections['steerpt']):
        raise JoinError('steer_shape')
    if version >= 10 and not solver_shape(sections['solver']):
        raise JoinError('solver_shape')
    if version >= 10 and not bullet_shape(sections['bullet']):
        raise JoinError('bullet_shape')
    if version >= 11 and not grav_shape(sections['grav'], sections['gravc'], sections['gravs']):
        raise JoinError('grav_shape')
    if version >= 12 and not splm_shape(sections['splm'], sections['splme'], sections['splmseg']):
        raise JoinError('splm_shape')
    if version >= 12 and not gravn_shape(sections['gravn']):
        raise JoinError('gravn_shape')
    if version >= 12 and not gravp_shape(sections['gravp']):
        raise JoinError('gravp_shape')
    if version >= 12 and not gravq_shape(sections['gravq']):
        raise JoinError('gravq_shape')
    if version >= 13 and not jobe_shape(sections['jobe']):
        raise JoinError('jobe_shape')
    if version >= 13 and not evqt_shape(sections['evqt']):
        raise JoinError('evqt_shape')
    if version >= 13 and not gravd_shape(sections['gravd']):
        raise JoinError('gravd_shape')
    if version >= 13 and not viewk_shape(sections['viewk'], sections['viewkc']):
        raise JoinError('viewk_shape')
    if version >= 13 and any(not r[0] or (i and sections['viewf'][i-1][0] >= r[0]) for i, r in enumerate(sections['viewf'])):
        raise JoinError('viewf_shape')
    if version >= 13 and any(not r[0] or (i and sections['viewp'][i-1][0] >= r[0]) for i, r in enumerate(sections['viewp'])):
        raise JoinError('viewp_shape')
    if any(not r[0] or (i and sections['viewm'][i-1][0] >= r[0]) for i, r in enumerate(sections.get('viewm', []))):   # OPTIONAL
        raise JoinError('viewm_shape')
    if 'adapt' in sections and not adapt_shape(sections['adapt']):   # OPTIONAL: protocol-5 adaptive + dynamic tick-rate state
        raise JoinError('adapt_shape')
    if version >= 13 and any(not r[0] or (i and sections['shoot'][i-1][0] >= r[0]) or r[11] > 1 or (not r[8]) != (not r[11])
                             or max(r[9]) > 1 or max(r[10]) > 1 or any(r[12]) or (not r[11] and r[13]) for i, r in enumerate(sections['shoot'])):
        raise JoinError('shoot_shape')
    fault = attk_fault(sections['attk']) if version >= 13 else None
    if fault:
        raise JoinError('attk_shape', fault)
    if version >= 13 and any(not r[0] or (i and sections['livef'][i-1][0] >= r[0]) or r[1] & r[2] or (r[1] | r[2]) & ~0x20 or not (r[1] | r[2])
                             for i, r in enumerate(sections['livef'])):
        raise JoinError('livef_shape')
    if version >= 13 and any(not r[0] or (i and sections['spec'][i-1][:2] >= r[:2]) for i, r in enumerate(sections['spec'])):
        raise JoinError('spec_shape')
    if version >= 13 and any(not r[0] or (i and sections['navc'][i-1][0] >= r[0]) for i, r in enumerate(sections['navc'])):
        raise JoinError('navc_shape')
    if version >= 13 and any(not r[0] or (i and sections['jobs'][i-1][2] >= r[2]) for i, r in enumerate(sections['jobs'])):
        raise JoinError('jobs_shape')
    if version >= 13 and any(not r[0] or (i and sections['gone'][i-1][0] >= r[0]) for i, r in enumerate(sections['gone'])):
        raise JoinError('gone_shape')
    if version >= 13 and any(not r[0] or r[1] > 2 or r[34] > 1 or (i and (sections['body'][i-1][0], sections['body'][i-1][1]) >= (r[0], r[1]))
                             for i, r in enumerate(sections['body'])):
        raise JoinError('body_shape')
    if version >= 13 and any(not r[0] or (i and sections['bupd'][i-1][0] >= r[0]) for i, r in enumerate(sections['bupd'])):
        raise JoinError('bupd_shape')
    if version >= 13 and any(not r[0] or r[2] > 2 or (i and sections['ldc'][i-1][0] >= r[0]) for i, r in enumerate(sections['ldc'])):
        raise JoinError('ldc_shape')
    if version >= 13 and any(not r[0] or (i and sections['navt'][i-1][0] >= r[0]) for i, r in enumerate(sections['navt'])):
        raise JoinError('navt_shape')
    nmesh = sections.get('nmesh', [])
    if version >= 13 and (len(nmesh) == 1 or any(nmesh[i-1][0] >= nmesh[i][0] for i in range(3, len(nmesh)))):
        raise JoinError('nmesh_shape')
    if version >= 13 and not noct_shape(sections.get('noct', [])):
        raise JoinError('noct_shape')
    agtt = sections.get('agtt', [])
    if version >= 13 and agtt and (len(agtt) != len(sections.get('agent', [])) or
                                   any(r[0] != a[0] or any(r[5][AGTT_WAY:]) for r, a in zip(agtt, sections.get('agent', [])))):
        raise JoinError('agtt_shape')
    if version >= 13 and any(not r[0] or (i and sections['agcb'][i-1][0] >= r[0]) for i, r in enumerate(sections.get('agcb', []))):
        raise JoinError('agcb_shape')
    if version >= 13 and any(not r[0] or r[2] or r[1] & ~63 or (i and sections['pbnk'][i-1][0] >= r[0])
                             for i, r in enumerate(sections.get('pbnk', []))):
        raise JoinError('pbnk_shape')
    if version >= 13 and any(not r[0] or not r[1] or r[2] or (i and sections['pend'][i-1][0] >= r[0])
                             for i, r in enumerate(sections.get('pend', []))):
        raise JoinError('pend_shape')
    if version >= 13 and any(not r[0] or r[1] > 2 or (i and sections['gravb'][i-1][:2] >= r[:2])
                             for i, r in enumerate(sections.get('gravb', []))):
        raise JoinError('gravb_shape')
    if version >= 13 and any(not r[0] or r[1] > 1 or r[2] > 1 or not (r[1] | r[2]) or any(r[3]) or (i and sections['viewl'][i-1][0] >= r[0])
                             for i, r in enumerate(sections.get('viewl', []))):
        raise JoinError('viewl_shape')
    if version >= 13 and any(not r[0] or r[3] or r[1] >= 16 or r[2] >= 64 or (i and sections['ikv'][i-1][:3] >= r[:3])
                             for i, r in enumerate(sections.get('ikv', []))):
        raise JoinError('ikv_shape')
    if version >= 13 and any(not r[0] >> 63 or r[2] or not r[1] or (i and sections['rcnt'][i-1][0] >= r[0])
                             for i, r in enumerate(sections.get('rcnt', []))):
        raise JoinError('rcnt_shape')
    if version >= 13 and any(not r[0] or (i and sections['ecos'][i-1][0] >= r[0]) for i, r in enumerate(sections.get('ecos', []))):
        raise JoinError('ecos_shape')
    if version >= 13 and any(not r[0] or (i and sections['shpw'][i-1][0] >= r[0]) for i, r in enumerate(sections.get('shpw', []))):
        raise JoinError('shpw_shape')
    if version >= 13 and any(not r[0] or (i and sections['trdn'][i-1][0] >= r[0]) for i, r in enumerate(sections.get('trdn', []))):
        raise JoinError('trdn_shape')
    if version >= 13 and any(not r[0] or not r[1] or r[1] > NPCA_FLAGS_MAX or (i and sections['npca'][i-1][0] >= r[0])
                             for i, r in enumerate(sections.get('npca', []))):
        raise JoinError('npca_shape')
    if version >= 13 and any(not r[0] or (i and sections['jobg'][i-1][0] >= r[0]) for i, r in enumerate(sections.get('jobg', []))):
        raise JoinError('jobg_shape')
    code = sections.get('code', [])
    if version >= 13 and (len(code) > 1 or any(r[0] > 0x1000000 or r[1] > 0xffffff for r in code)):
        raise JoinError('code_shape')
    if version >= 13 and any(not r[0] or r[5] or (i and sections['engr'][i-1][0] >= r[0]) for i, r in enumerate(sections.get('engr', []))):
        raise JoinError('engr_shape')
    shgr = sections.get('shgr', [])
    # pad: 1 = the ship by a runtime ID; the bytes above it hold the number of the group's name on the session's PC
    if version >= 13 and any(not r[0] or not r[1] or (r[3] & 255) > 1 or (i and shgr[i-1][:3] >= r[:3]) for i, r in enumerate(shgr)):
        raise JoinError('shgr_shape')
    bnds = sections.get('bnds', [])
    if version >= 13 and any(not r[0] or r[-1] or (i and bnds[i-1][0] >= r[0]) for i, r in enumerate(bnds)):
        raise JoinError('bnds_shape')
    resv = sections.get('resv', [])
    if version >= 13 and any(not r[0] or not r[1] or (i and resv[i-1][:3] >= r[:3]) for i, r in enumerate(resv)):
        raise JoinError('resv_shape')
    if version >= 13 and not solver_shape(sections.get('pcsv', [])):   # PCSV: SOLVER's record, by the ship's portable ID
        raise JoinError('pcsv_shape')
    conn = sections.get('conn', [])   # CONN: keyed ends, sorted by (owner, ID), each once
    if version >= 13 and any(not all(r) or (i and conn[i-1][:2] >= r[:2]) for i, r in enumerate(conn)):
        raise JoinError('conn_shape')
    warp = sections.get('warp', [])   # WARP: keyed sources, sorted by (portable, place), each once, flags 0
    if version >= 13 and any(not r[0] or r[3] or (i and warp[i-1][0] > r[0]) or (i and warp[i-1][0] == r[0] and warp[i-1][2] >= r[2])
                             for i, r in enumerate(warp)):
        raise JoinError('warp_shape')
    ares = sections.get('ares', [])   # ARES: by portable ID, each once, known flags, the banks' first qwords 0
    if version >= 13 and any(not r[0] or r[3] & ~3 or r[4] or any(r[5][0:8]) or any(r[5][0x60:0x68]) or (i and ares[i-1][0] >= r[0])
                             for i, r in enumerate(ares)):
        raise JoinError('ares_shape')
    lstn = sections.get('lstn', [])   # LSTN: sorted by (source, type, place), known kinds and flags
    if version >= 13 and any(not r[0] or r[5] > LSTN_KIND_MAX or r[6] & ~1 or (i and (lstn[i-1][0], lstn[i-1][3], lstn[i-1][4]) >= (r[0], r[3], r[4]))
                             for i, r in enumerate(lstn)):
        raise JoinError('lstn_shape')
    undk = sections.get('undk', [])   # UNDK: by portable ID, each once, known flags, the ID qword 0 in the state
    if version >= 13 and any(not r[0] or r[2] & ~0x3f or r[3] or r[4][8:16] != bytes(8) or (i and undk[i-1][0] >= r[0])
                             for i, r in enumerate(undk)):
        raise JoinError('undk_shape')
    srcs = sections.get('srcs', [])   # SRCS: by (kind, owner, script, index), known kinds and flags, source 0 exactly when unmapped
    if version >= 13 and any(not 1 <= r[3] <= 3 or not r[0] or r[5] & ~1 or r[6] or bool(r[5] & 1) == bool(r[2])
                             or (i and (srcs[i-1][3], srcs[i-1][0], srcs[i-1][1], srcs[i-1][4]) >= (r[3], r[0], r[1], r[4]))
                             for i, r in enumerate(srcs)):
        raise JoinError('srcs_shape')
    cuei = sections.get('cuei', [])   # CUEI: by ordinal, each once, a runtime ID each
    if version >= 13 and any(not r[0] or r[2] or (i and cuei[i-1][1] >= r[1]) for i, r in enumerate(cuei)):
        raise JoinError('cuei_shape')
    anis = sections.get('anis', [])   # ANIS: by (portable, part), each once; no stage, no first index
    if version >= 13 and any(not r[0] or r[2] > 64 or (not r[2] and r[5] != 0xffffffff) or r[8] > 1
                             or (i and (anis[i-1][0], anis[i-1][1]) >= (r[0], r[1])) for i, r in enumerate(anis)):
        raise JoinError('anis_shape')
    anil = sections.get('anil', [])   # ANIL: by (portable, part, place), each once
    if version >= 13 and any(not r[0] or r[4] or r[6] or (i and anil[i-1][:3] >= r[:3]) for i, r in enumerate(anil)):
        raise JoinError('anil_shape')
    zref = sections.get('zref', [])   # ZREF: by the zone, each once
    if version >= 13 and any(not r[0] or r[2] or (i and zref[i-1][0] >= r[0]) for i, r in enumerate(zref)):
        raise JoinError('zref_shape')
    if version >= 13 and any(r[0] not in (1, 2) or r[1] or (r[0] == 2 and any(r[2][16:])) for r in sections.get('sref', [])):
        raise JoinError('sref_shape')   # SREF: a rotation or a position, a position's rest 0
    bclk = sections.get('bclk', [])   # BCLK: a person's note, in slot order, each slot in the table
    if version >= 13 and any(not r[0] or r[3] & BCLK_SLOT >= BCLK_ENTRIES or (i and bclk[i-1][3] & BCLK_SLOT >= r[3] & BCLK_SLOT) for i, r in enumerate(bclk)):
        raise JoinError('bclk_shape')
    if version >= 13 and any(not r[0] or (i and sections['turt'][i-1][0] >= r[0]) for i, r in enumerate(sections.get('turt', []))):
        raise JoinError('turt_shape')
    if version >= 13 and any(not r[0] or (i and sections['smov'][i-1][0] >= r[0]) for i, r in enumerate(sections.get('smov', []))):
        raise JoinError('smov_shape')
    if version >= 13 and any(not r[0] or r[1] > 255 or r[2] or (i and sections['bayf'][i-1][0] >= r[0])
                             for i, r in enumerate(sections.get('bayf', []))):
        raise JoinError('bayf_shape')
    if version >= 13 and not hwcf_shape(sections.get('hwcf', [])):
        raise JoinError('hwcf_shape')
    defr = sections.get('defr', [])   # DEFR: in list order; a trade's arrival or a unit's return, nothing else set
    for i, r in enumerate(defr if version >= 13 else []):
        portable, cls, index, _time, stamp, word, seller, buyer, partner, amount, flags = r
        trade = flags == 1 and cls == DEFR_ARRIVED and not word and (seller or buyer)
        unit = flags == 2 and cls == DEFR_RETURN and not (stamp or seller or buyer or partner or amount)
        if not portable or not (trade or unit) or (i and defr[i-1][2] >= index):
            raise JoinError('defr_shape')
    dkey = sections.get('dkey', [])   # DKEY: by (container, key), each once
    for i, r in enumerate(dkey if version >= 13 else []):
        if not r[0] or (i and (dkey[i-1][0], dkey[i-1][1]) >= (r[0], r[1])):
            raise JoinError('dkey_shape')
    spwn = sections.get('spwn', [])   # SPWN: by object, each once; a field or an area, nothing else set
    for i, r in enumerate(spwn if version >= 13 else []):
        if (not r[0] or not r[1] or not r[5] or r[5] & ~3 or r[6] or (not r[5] & 1 and r[3])
                or ((not r[2]) if r[5] & 2 else (r[2] or r[4])) or (i and spwn[i-1][0] >= r[0])):
            raise JoinError('spwn_shape')
    refp = sections.get('refp', [])   # REFP: by container, which, ware; each once; hundredths in it
    for i, r in enumerate(refp if version >= 13 else []):
        p = refp[i-1] if i else None
        if (not r[0] or not r[1] or r[4] > 1 or r[5] or (not int(r[2] % 100 if r[2] >= 0 else -r[2] % 100) and not int(r[3] % 100 if r[3] >= 0 else -r[3] % 100))
                or (p is not None and (p[0], p[4], p[1]) >= (r[0], r[4], r[1]))):
            raise JoinError('refp_shape')
    dron = sections.get('dron', [])   # DRON: by the container, each once; modes below 0x40
    if version >= 13 and any(not r[0] or max(r[1:]) >= 0x40 or (i and dron[i-1][0] >= r[0]) for i, r in enumerate(dron)):
        raise JoinError('dron_shape')
    door = sections.get('door', [])   # DOOR: by the container, each once
    if version >= 13 and any(not r[0] or not 1 <= r[1] <= 3 or (i and door[i-1][0] >= r[0]) for i, r in enumerate(door)):
        raise JoinError('door_shape')
    kids = sections.get('kids', [])   # KIDS: by parent, bucket, index; a bucket's indices from 0
    for i, r in enumerate(kids if version >= 13 else []):
        p = kids[i-1] if i else None
        same = p is not None and p[0] == r[0] and p[2] == r[2]
        if (not r[0] or not r[1] or r[2] >= 128 or r[3] != (p[3] + 1 if same else 0)
                or (p is not None and not same and (p[0] > r[0] or (p[0] == r[0] and p[2] >= r[2])))):
            raise JoinError('kids_shape')
    acct = sections.get('acct', [])   # ACCT: by the container, each once; never the default
    if version >= 13 and any(not r[0] or r[1] < 2 or (i and acct[i-1][0] >= r[0]) for i, r in enumerate(acct)):
        raise JoinError('acct_shape')
    need = sections.get('need', [])   # NEED: a container's head, then its entries; sorted, each once
    for i, r in enumerate(need if version >= 13 else []):
        p = need[i-1] if i else None
        head = p is None or p[0] != r[0]
        if (not r[0] or r[3] > 2 or r[5] or head != (r[3] == 0) or (not r[3] and (r[2] or r[4] > 7 or not r[1])) or (r[3] and (r[4] or not r[1]))
                or (p is not None and (p[0] > r[0] or (not head and (p[3] > r[3] or (p[3] == r[3] and p[1] >= r[1])))))):
            raise JoinError('need_shape')
    pmod = sections.get('pmod', [])   # PMOD: by the module, each once
    if version >= 13 and any(not r[0] or (i and pmod[i-1][0] >= r[0]) for i, r in enumerate(pmod)):
        raise JoinError('pmod_shape')
    fobj = sections.get('fobj', [])   # FOBJ: by (region, field, place), the object 0 exactly when unmapped
    if version >= 13 and any(not r[0] or r[4] & ~1 or r[5] or bool(r[4] & 1) == bool(r[1])
                             or (i and (fobj[i-1][0], fobj[i-1][2], fobj[i-1][3]) >= (r[0], r[2], r[3])) for i, r in enumerate(fobj)):
        raise JoinError('fobj_shape')
    omgs = sections.get('omgs', [])
    if version >= 13 and any(not r[0] or r[1] > 1 or r[2] or (i and (omgs[i-1][0], omgs[i-1][1]) >= (r[0], r[1])) for i, r in enumerate(omgs)):
        raise JoinError('omgs_shape')
    gate = sections['gate']
    if (gate['tick'], gate['game'], gate['real'], gate['slot']) != (tick, game, real, slot):
        raise JoinError('gate_header')
    if portable_digest(sections) != gate['portable']:
        raise JoinError('portable_digest')
    return {'header': header, 'sections': sections, 'sha': hashlib.sha256(data).hexdigest()}


def portable_text(sections):
    """The client-independent content, as session/join/join.h join_portable folds it (no runtime IDs, no MD seq)."""
    lines = []
    for owner, script, klass, version in sections.get('ctx', []):
        lines.append(f'CTX|{klass}|{owner:016x}|{script:016x}|{version}')
    for owner, script, due, klass, version, reason, flags in sections.get('wake', []):
        lines.append(f'WAKE|{klass}|{owner:016x}|{script:016x}|{version}|{due:016x}|{reason}')
    for owner, script, klass, version, vector, position, mask, _ in sections.get('wakevec', []):
        lines.append(f'VEC|{vector}|{position}|{klass}|{owner:016x}|{script:016x}|{version}|{mask}')
    heap = sorted(sections.get('mdheap', []), key=lambda r: (_double(r[2]), r[4]))
    for name, root, time, activation, seq, kind, ordinal, state in heap:
        lines.append(f'MD|{name:016x}|{root:016x}|{ordinal}|{kind}|{state}|{activation:016x}|{time:016x}')
    fixture = sections.get('gate', {}).get('fixture', NO_FIXTURE)
    if fixture != NO_FIXTURE:                  # only a session with a bound fixture: other packages keep their digest
        lines.append(f'FIXTURE|{fixture}')
    world = (('health', HEALTH), ('pose', POSE))+((('shield', SHIELD), ('nav', NAV), ('attn', ATTN), ('keys', KEYS)) if 'nav' in sections else ())
    world += (('path', PATH), ('region', REGION)) if 'path' in sections else ()
    world += (('flight', FLIGHT), ('spline', SPLINE)) if 'flight' in sections else ()
    world += (('agent', AGENT),) if 'agent' in sections else ()
    world += (('route', ROUTE),) if 'route' in sections else ()
    world += (('param', PARAM), ('dock', DOCK)) if 'param' in sections else ()
    world += (('steer', STEER), ('steerpt', ROUTE)) if 'steer' in sections else ()
    if 'health' in sections:                   # version 2 (and later): the world side table, one line per section
        for name, shape in world:
            records = sections.get(name, [])
            if name == 'agent' and records:
                shape = next((older for older in AGENT_OLDER if len(records[0]) == len(older.unpack(bytes(older.size)))), shape)
            digest = hashlib.sha256(b''.join(shape.pack(*r) for r in records)).hexdigest()
            lines.append(f'{name.upper()}|{len(records)}|{digest}')
    if 'solver' in sections:                   # version 10: which Agents hold a solver and under which model; not its bytes, not BULLET
        records = sections['solver']
        digest = hashlib.sha256(b''.join(struct.pack('<QI', r[0], r[2]) for r in records)).hexdigest()
        lines.append(f'SOLVER|{len(records)}|{digest}')
    if 'grav' in sections:                     # version 11: which units, of which kind, how many contacts per list; not their bytes
        records = sections['grav']
        digest = hashlib.sha256(b''.join(struct.pack('<QI4I', r[0], r[1], *r[3:7]) for r in records)).hexdigest()
        lines.append(f"GRAV|{len(records)}|{len(sections['gravc'])}|{len(sections['gravs'])}|{digest}")
    if 'splm' in sections:                     # version 12: which spline models with how many entries, requests, segments, pairs;
        records = sections['splm']             # and every GRAVN record (keys only)
        digest = hashlib.sha256(b''.join(struct.pack('<Q2II2I2I', r[0], r[2], r[3], r[4], r[5], r[6], r[7], r[8]) for r in records)).hexdigest()
        lines.append(f"SPLM|{len(records)}|{len(sections['splme'])}|{len(sections['splmseg'])}|{digest}")
        gravn = sections['gravn']
        lines.append(f"GRAVN|{len(gravn)}|{hashlib.sha256(b''.join(GRAVN.pack(*r) for r in gravn)).hexdigest()}")
        gravp = sections['gravp']              # which objects and views hold a pose; not its bytes
        lines.append(f"GRAVP|{len(gravp)}|{hashlib.sha256(b''.join(struct.pack('<QII', *r[:3]) for r in gravp)).hexdigest()}")
        gravq = sections['gravq']              # which sources, kinds, flags and events in which order; not the times
        lines.append(f"GRAVQ|{len(gravq)}|{hashlib.sha256(b''.join(struct.pack('<QIIII', *r[:5]) for r in gravq)).hexdigest()}")
    if 'jobe' in sections:                     # version 13: the job engine's schedule, whole
        jobe = sections['jobe']
        lines.append(f"JOBE|{len(jobe)}|{hashlib.sha256(b''.join(JOBE.pack(*r) for r in jobe)).hexdigest()}")
    return ''.join(line+'\n' for line in lines)


def _double(bits):
    return struct.unpack('<d', struct.pack('<Q', bits))[0]


def portable_digest(sections):
    return hashlib.sha256(portable_text(sections).encode('ascii')).digest()[:16].hex()


def adapt_shape(records):
    """session/join/join/package_read.h join_adapt_shape: optional 1-record protocol-4/5 adaptive + dynamic tick-rate snapshot."""
    if len(records) != 1:
        return False
    _entry_start, _cursor, _tr_epoch, _tr_start, proto, kmax, epoch, k, lag, pilot, _mask, follows, tick_hz, flags = records[0]
    if proto not in (4, 5) or flags & ~0xf or follows > 1:
        return False
    if proto == 5:
        return 1 <= kmax <= 24 and 1 <= epoch <= 1000000 and 1 <= lag <= kmax + 1 and k == lag - 1 and 1 <= pilot <= 30 and 20 <= tick_hz <= 120
    return True


def hwcf_shape(records):
    """HWCF as session/join/join_world.h join_hwcf_shape: by highway, each once; count records of index 0.. (one of count 0 for none)."""
    i, previous = 0, None
    while i < len(records):
        portable, _index, count, _frac = records[i]
        span = count or 1
        if not portable or count > HWCF_MAX or span > len(records)-i or (previous is not None and previous >= portable):
            return False
        for k in range(span):
            p, index, c, frac = records[i+k]
            if p != portable or index != k or c != count or (not count and frac):
                return False
        previous, i = portable, i+span
    return True


def noct_shape(records):
    """NOCT (session/join/join.h join_noct_shape): none, or the head (next >= shown), one entry per index shown..next-1 in order
    (flag and live 0/1), then hidden keys (flag 0/1), then the octrees the saver shows (kind 3: a portable key, flag 0/1)."""
    if not records:
        return True
    head = records[0]
    if head[6] != 0 or head[1] > head[0]:
        return False
    i, want = 1, head[1]
    while i < len(records) and records[i][6] == 1:
        if records[i][0] != want or records[i][5] > 1 or records[i][3] > 1:
            return False
        want, i = want+1, i+1
    if want != head[0]:
        return False
    while i < len(records) and records[i][6] == 2:
        if records[i][5] > 1:
            return False
        i += 1
    return all(r[6] == 3 and r[5] <= 1 and r[1] for r in records[i:])


def write_package(gate, sections, save_sha=b'\0'*32, save_bytes=0, flags=0, version=PACKAGE_VERSION):
    """Build a package: gate is a dict of GATE_FIELDS (digest a 64-char str; portable computed here), sections maps
    kind -> list of record tuples (MODULES: list of text lines). Mirrors join_package_write. Version 10 adds SOLVER and BULLET, version 9
    STEER and STEERPT, version 8
    PARAM and DOCK, version 7
    ROUTE, version 6 AGENT, version 5
    FLIGHT and SPLINE (empty when not given) to version 4's sections. Version 4 always carries
    HEALTH, POSE, SHIELD, NAV, ATTN, KEYS, PATH and REGION (empty when not given; an empty PATH is the two vector records
    of no batches), version 3 all but PATH and REGION, version 2 HEALTH and POSE only, version 1 (a saver before the world
    side table) none."""
    if version not in PACKAGE_VERSIONS:
        raise JoinError('package_version')
    sections = dict(sections)
    allowed = (WORLD_SECTIONS if version >= 2 else ())+(WORLD3_SECTIONS if version >= 3 else ())+(WORLD4_SECTIONS if version >= 4 else ())+\
        (WORLD5_SECTIONS if version >= 5 else ())+(WORLD6_SECTIONS if version >= 6 else ())+(WORLD7_SECTIONS if version >= 7 else ())+\
        (WORLD8_SECTIONS if version >= 8 else ())+(WORLD9_SECTIONS if version >= 9 else ())+(WORLD10_SECTIONS if version >= 10 else ())+\
        (WORLD11_SECTIONS if version >= 11 else ())+(WORLD12_SECTIONS if version >= 12 else ())+(WORLD13_SECTIONS if version >= 13 else ())
    if any(kind in sections for kind in WORLD_SECTIONS+WORLD3_SECTIONS+WORLD4_SECTIONS+WORLD5_SECTIONS+WORLD6_SECTIONS+WORLD7_SECTIONS+
           WORLD8_SECTIONS+WORLD9_SECTIONS+WORLD10_SECTIONS+WORLD11_SECTIONS+WORLD12_SECTIONS+WORLD13_SECTIONS if kind not in allowed):
        raise JoinError('package_version')
    if version >= 4:
        sections.setdefault(SEC_PATH, [(0, PATH_MANAGER, 0, 0, 0, 0, 0), (0, PATH_MANAGER, 1, 0, 0, 0, 0)])
    for kind in allowed:
        sections.setdefault(kind, [])
    gate = dict(gate)
    gate['fixture'] = gate.get('fixture') or NO_FIXTURE
    if len(gate['fixture']) != 12 or any(c not in '012345' for c in gate['fixture']):
        raise JoinError('gate_fixture')
    named = {SECTION_NAMES[k]: v for k, v in sections.items()}
    named['gate'] = gate
    gate['portable'] = portable_digest(named)
    gate['flight'] = list(gate.get('flight') or [0]*12)   # a 0 or a missing field: every fixture actor's generation 0
    gate['cid'] = int(gate.get('cid') or 0)   # X4's construction ID counter at T (0: not carried)
    gate['unpaused'] = int(gate.get('unpaused') or 0)   # the unpaused (speech) clock's bits at T (0: not carried)
    if len(gate['flight']) != 12 or any(not 0 <= g <= 255 for g in gate['flight']):
        raise JoinError('gate_flight')
    values = [gate[name] for name in GATE_FIELDS]
    values[GATE_FIELDS.index('fixture')] = bytes(int(c) for c in gate['fixture'])
    values[GATE_FIELDS.index('flight')] = bytes(gate['flight'])
    values[GATE_FIELDS.index('digest')] = gate['digest'].encode('ascii')
    values[GATE_FIELDS.index('portable')] = bytes.fromhex(gate['portable'])
    parts = [(SEC_GATE, 1, GATE.pack(*values))]
    for kind in sorted(sections):
        records = sections[kind]
        if kind in TEXT_SECTIONS:
            parts.append((kind, len(records), ''.join(line+'\n' for line in records).encode('ascii')))
        else:
            parts.append((kind, len(records), b''.join(RECORDS[kind].pack(*r) for r in records)))
    out = bytearray(HEADER.pack(MAGIC, version, len(parts), gate['tick'], gate['game'], gate['real'], save_sha,
                                save_bytes, gate['slot'], flags, 0))
    for kind, count, payload in parts:
        out += SECTION.pack(kind, count, len(payload), hashlib.sha256(payload).digest())+payload
    out += hashlib.sha256(out).digest()
    return bytes(out)


def summary(package):
    gate = package['sections']['gate']
    counts = {name: len(records) for name, records in package['sections'].items() if name != 'gate'}
    return {'tick': gate['tick'], 'slot': gate['slot'], 'save_sha': package['header']['save_sha'], 'version': package['header']['version'],
            'save_bytes': package['header']['save_bytes'], 'flags': package['header']['flags'], 'portable': gate['portable'],
            'md_seq': gate['md_seq'], 'unsupported': gate['unsupported'], 'ambiguous': gate['ambiguous'], 'counts': counts,
            'fixture': gate['fixture'],
            'modules': package['sections'].get('modules', []), 'lua': package['sections'].get('lua', []), 'sha': package['sha']}


def compare_packages(left, right):
    """Two savers' packages of one tick: their client-independent content must agree (portable digest); the
    differing portable lines are listed for the report, and the world side table's differing objects by portable ID."""
    a, b = portable_text(left['sections']).splitlines(), portable_text(right['sections']).splitlines()
    only_a, only_b = sorted(set(a)-set(b)), sorted(set(b)-set(a))
    return {'equal': a == b, 'left_only': only_a[:40], 'right_only': only_b[:40], 'left_count': len(a), 'right_count': len(b),
            'world': world_differences(left['sections'], right['sections'])}


def world_differences(left, right, samples=8):
    """Per world section (version 2): records only on one side and records that differ, by portable ID (samples)."""
    out = {}
    for name in ('health', 'pose', 'shield', 'nav', 'attn', 'keys', 'path', 'region', 'flight', 'spline', 'agent', 'route', 'param',
                 'dock', 'steer', 'steerpt', 'solver', 'bullet', 'grav', 'gravc', 'gravs', 'splm', 'splme', 'splmseg', 'gravn',
                 'gravp', 'gravq', 'jobe', 'evqt', 'gravd', 'viewk', 'viewkc', 'viewf', 'viewp', 'shoot', 'attk', 'livef', 'spec', 'navc', 'jobs', 'gone', 'body', 'bupd', 'ldc', 'navt', 'nmesh', 'noct', 'agtt', 'agcb', 'pbnk', 'pend', 'gravb', 'viewl', 'ikv', 'rcnt', 'ecos', 'shpw', 'trdn', 'npca', 'jobg', 'code', 'engr', 'shgr', 'bnds', 'omgs', 'resv', 'pcsv', 'conn', 'turt', 'smov', 'bayf'):
        if name not in left and name not in right:
            continue
        key = (lambda r: (r[1] << 64) | r[0]) if name == 'keys' else (lambda r: r[0])   # KEYS by (table, key)
        if name in ('body', 'omgs'):          # BODY, OMGS by (portable, which): up to three records an object
            key = lambda r: (r[0] << 2) | r[1]
        if name == 'path':                     # PATH by (kind, vector, batch, position): a batch's position is its cursor (data)
            key = lambda r: (r[1] << 96) | (r[2] << 64) | (r[3] << 32) | (r[4] if r[1] >= PATH_MEMBER else 0)
        elif name == 'region':                 # REGION by (region, field)
            key = lambda r: (r[3] << 64) | r[0]
        elif name == 'spline':                 # SPLINE by (portable, part, index)
            key = lambda r: (r[1] << 96) | (r[2] << 64) | r[0]
        elif name in ('route', 'steerpt'):    # ROUTE and STEERPT by (portable, kind, list, index)
            key = lambda r: (r[1] << 96) | (r[2] << 80) | (r[3] << 64) | r[0]
        elif name == 'bullet':                 # BULLET by (zone, position)
            key = lambda r: (r[2] << 64) | r[0]
        elif name == 'gravc':                  # GRAVC by (owner, list, index)
            key = lambda r: (r[1] << 96) | (r[2] << 64) | r[0]
        elif name == 'gravs':                  # GRAVS by (kind, index)
            key = lambda r: (r[2] << 32) | r[3]
        elif name == 'splme':                  # SPLME by (portable, list, index)
            key = lambda r: (r[1] << 96) | (r[2] << 64) | r[0]
        elif name == 'splmseg':                # SPLMSEG by (portable, part, index)
            key = lambda r: (r[1] << 96) | (r[2] << 64) | r[0]
        elif name == 'gravn':                  # GRAVN by (sector, zone, neighbour)
            key = lambda r: (r[0] << 128) | (r[1] << 64) | r[2]
        elif name == 'gravp':                  # GRAVP by (object, view)
            key = lambda r: (r[1] << 64) | r[0]
        elif name == 'gravq':                  # GRAVQ by its place in the list
            key = lambda r: r[1]
        elif name == 'jobe':                   # JOBE: the one record
            key = lambda r: 0
        elif name == 'evqt':                   # EVQT by (source, class, place)
            key = lambda r: (r[0] << 64) | (r[1] << 32) | r[3]
        elif name == 'gravd':                  # GRAVD by (ship, view)
            key = lambda r: (r[2] << 64) | r[0]
        elif name == 'viewk':                  # VIEWK by (component, view)
            key = lambda r: (r[1] << 64) | r[0]
        elif name == 'viewkc':                 # VIEWKC by (component, view, place)
            key = lambda r: (r[2] << 96) | (r[3] << 64) | r[0]
        x = {key(r): r for r in left.get(name, [])}
        y = {key(r): r for r in right.get(name, [])}
        differ = sorted(i for i in x.keys() & y.keys() if x[i] != y[i])
        out[name] = {'left_only': len(x.keys()-y.keys()), 'right_only': len(y.keys()-x.keys()), 'differ': len(differ),
                     'samples': [_sample(name, i) for i in differ[:samples]]}
        if name == 'steer':                    # the offsets that differ, over every differing model (per process: carry them as 0)
            offsets = collections.Counter(o for i in differ for o in steer_differences(x[i], y[i]))
            out[name]['offsets'] = [f'{o}:{n}' for o, n in offsets.most_common(24)]
        elif name in ('solver', 'bullet', 'pcsv'):   # the same; report 1.14: not in the digest, so a difference here does not refuse the join
            differences = bullet_differences if name == 'bullet' else solver_differences
            offsets = collections.Counter(o for i in differ for o in differences(x[i], y[i]))
            out[name]['offsets'] = [f'{o}:{n}' for o, n in offsets.most_common(96 if name == 'bullet' else 4096)]
        elif name == 'grav':                   # report 1.15: the unit bytes apart, by offset (a pointer or a per-process field)
            offsets = collections.Counter(f'unit+{at:#x}' for i in differ for at in range(0, GRAV_BYTES, 8)
                                          if x[i][7][at:at+8] != y[i][7][at:at+8])
            offsets.update('fields' for i in differ if x[i][:7] != y[i][:7])
            out[name]['offsets'] = [f'{o}:{n}' for o, n in offsets.most_common(64)]
    return out


def _sample(name, key):
    if name == 'path':
        return f'{key >> 96}/{key >> 64 & 0xffffffff}/{key >> 32 & 0xffffffff}/{key & 0xffffffff}'
    if name == 'spline':
        return f'{key & (1 << 64)-1:016x}/{key >> 96}/{key >> 64 & 0xffffffff}'
    if name in ('route', 'steerpt'):
        return f'{key & (1 << 64)-1:016x}/{key >> 96}/{key >> 80 & 0xffff}/{key >> 64 & 0xffff}'
    if name == 'bullet':
        return f'{key & (1 << 64)-1:016x}/{key >> 64}'
    if name == 'gravc':
        return f'{key & (1 << 64)-1:016x}/{key >> 96}/{key >> 64 & 0xffffffff}'
    if name == 'gravs':
        return f'{key >> 32}/{key & 0xffffffff}'
    return f'{key:016x}' if key < 1 << 64 else f'{key >> 64}:{key & (1 << 64)-1:016x}'


# ---- relay side ----
def message(kind, token, *fields):
    return '|'.join([kind, str(PROTOCOL), token, *map(str, fields)]).encode('ascii')


def parse(data, token, kind, count):
    """Fields after the token of an authenticated message of this kind with count fields, else None."""
    try:
        f = data.decode('ascii').split('|')
    except UnicodeError:
        return None
    if len(f) != 3+count or f[0] != kind or f[1] != str(PROTOCOL) or not hmac.compare_digest(f[2], token):
        return None
    return f[3:]


def load_journal(path):
    """The relay's --input-journal: tick -> {slot: row}; JSON object keys are strings, slots become ints again."""
    journal = {}
    with open(path, encoding='ascii') as lines:
        for line in lines:
            if line.strip():
                record = json.loads(line)
                journal[int(record['tick'])] = {int(slot): row for slot, row in record['rows'].items()}
    return journal


def catch_up_seconds(gap_ticks, live_hz, joiner_steps_per_second):
    """Seconds a joiner needs to close a gap while the session keeps running at live_hz; inf if never."""
    margin = joiner_steps_per_second-live_hz
    return math.inf if margin <= 0 else gap_ticks/margin


SAVED_WAIT_S = 120          # a saver's SAVED record: at most this long after T plus the lead (the save's gzip and the
                           # package's write on the saver's writer thread: 1-7 s on an idle PC; 95 s on a PC busy with
                           # seven X4, 4 Dec runs d3/d4, when 30 s failed the join: the raw file's delete took 62 s of it)
OWN_WORLD = '00'*16         # a SAVED record's portable key from a client whose world is its own: with Dynamic Sector Loading on and
                           # the players apart every PC works out its own neighbourhood finely, so the keys of two savers differ
                           # and say nothing (native_gate_join_core.lua K.OWN_WORLD). The joiner loads the first file saver's world
JOINER_SILENT_S = 30.0      # a joiner that replays and says nothing for this long (no report, no NGBUSY) is lost: its X4 is gone.
                           # Its launcher does not always live to say so. Measured on 24 Dec: a joiner's crash held the session at
                           # half speed for two minutes and then paused it for a handover to nobody.
JOINER_BUSY_S = 120.0       # one that keeps saying it is inside a long step (NGBUSY) is given this long without a report
RATE_WINDOW_S = 10.0       # the joiner's rate: its reports of the last 10 s
RATE_SETTLE_S = 10.0       # a rate is trusted after 10 s of catch-up (the first steps after a load are slow)
CONVERGE_MARGIN = 0.05     # gaining: at least 5 % faster than the session
SESSION_RATE_MIN = 20.0    # a session measured below this is held to be at this (the tick rate policy's lowest rate)
CONVERGE_LIMIT_S = 600.0   # the longest catch-up a gaining joiner is given before the pause (--join-converge-limit)
CATCHUP_PACE = 0.5         # a joiner that does not gain: the session is slowed to no less than this share of its tick rate
                           # until the joiner is near (--join-catchup-pace; 0: none, the whole gap is paused for at H)
LOOK_FROM_S = 20.0         # a slowed session looks at its joiner every RATE_WINDOW_S from this many seconds of slowing on, and halts
LOOKS_MISSED = 2           # when so many looks in a row forecast no arrival in time. A joiner whose first RATE_SETTLE_S find no pace
                           # is slowed for all the same: its first steps after a load are its slowest (28 Dec: 34 of 50 joins halted
                           # everybody for 46 to 108 s on them; three read on the clock had settled at once, after some 14 s and
                           # after some 30 s, at about twice the judged rate)
SLOWED_LIMIT_S = 210.0     # all slowing of one join ends this long after its first slowed step: the joiner is in by then, or the
                           # pause comes as before (the longest of those 50 was slowed for 192 s)
BUSY_RETRIES = 20          # a saver's FAILED busy (X4's own save pending, Path orders queued at T: session/join/join.h): the save
                           # is asked again at a later tick, up to this many times, then every TALK_EVERY_S until TALK_WAIT_S
                           # after the first one (a player is dead or on foot: that takes a while), before the join fails
TALK_WAIT_S = 120          # a lone saver's FAILED not_possible (its player talks, sees a call video or sits down): asked again for
                           # this long after the first one, before the join fails
TALK_EVERY_S = 3           # and no more often than this: around each asked step every client holds its mass traffic and maps


def handover_pause(gap_ticks, lead_ticks, live_hz, joiner_steps_per_second):
    """Seconds the live session waits at H when the handover is announced with gap_ticks between the live tick and
    the joiner and H lies lead_ticks after the live tick: the joiner must step gap+lead ticks, the session lead."""
    if joiner_steps_per_second <= 0:
        return math.inf
    return max(0.0, (gap_ticks+lead_ticks)/joiner_steps_per_second-lead_ticks/live_hz)


def _state_fields(data, token):
    """(slot, tick, game hex, real hex, digest, blob, version) of an authenticated NGSTATE 3/4/5 report, else None."""
    try:
        f = data.decode('ascii').split('|')
    except UnicodeError:
        return None
    if len(f) not in (10, 11) or f[0] != 'NGSTATE' or f[1] not in ('3', '4', '5') or not hmac.compare_digest(f[2], token):
        return None
    version = int(f[1])
    expected = 10 if version == 3 else 11
    if len(f) != expected or not f[3].isdigit() or not f[4].isdigit():
        return None
    if any(len(v) != n or set(v)-HEX for v, n in ((f[5], 16), (f[6], 16), (f[7], 64))) or not mux.HEX.fullmatch(f[-1]):
        return None
    return int(f[3]), int(f[4]), f[5], f[6], f[7], f[-1], version


def join_over(barrier, slot, tick, version, address):
    """The answer to an X4 that reports in a join which has failed. One can fail while that X4 still loads: until 28 Dec
    nothing answered its first report, and it waited for as long as the session ran. Told as a dropped player is (NGDROP), after a
    world that did not match as joiner_report says it (NGSTOP); again with each report, for a datagram may be lost."""
    j = next((j for j in reversed(barrier.joins) if j.slot == slot), None)
    if j is None or j.state != 'failed' or slot not in barrier.absent:
        return []
    if not j.told:
        j.told = True
        barrier.notices.append(f'NATIVE_GATE JOIN slot={slot} told_over tick={tick} reason={j.failure}')
    kind = 'NGSTOP' if version < 4 or j.failure.startswith('mismatch:') else 'NGDROP'
    return [(address, f'{kind}|{version}|{barrier.token}|{slot}|{tick}'.encode('ascii'))]


class JoinCoordinator:
    """One join at a time, driven by the JoinBarrier (which owns the session rows). States: idle, queued (SAVE_AT
    placed, waiting for the save tick and the savers' SAVED records), saved (package known, the joiner boots),
    catching_up (the joiner replays), handover (H announced), joined, failed."""
    def __init__(self, barrier, slot, nonce, lead=30, handover_gap=60, handover_lead=8, max_pause=60.0, catchup_limit=300.0,
                 joiner_timeout=900.0, savers=None, observe=False, save_at=None, converge_limit=CONVERGE_LIMIT_S,
                 catchup_pace=CATCHUP_PACE):
        self.b, self.slot, self.nonce = barrier, slot, nonce
        # --join-save-at (diagnostic, default off): the save tick no earlier than this one, so a test lands on a chosen T
        # (the T+2 class of 9 Nov: the session is the same run to run, T is not: the joiner's start moves it by 30 ticks).
        self.save_at = save_at
        # --join-observe (diagnostic, default off): a joiner's declared digest that differs from the session's before H is
        # counted and noticed, not fatal, so the handover and what follows it can run while the join is not yet equal.
        # Game and real time stay exact. Every line of such a join says diagnostic=join_observe: it is never an acceptance.
        self.observe, self.digest_mismatches, self.first_digest_mismatch = observe, 0, None
        self.lead, self.handover_gap, self.handover_lead = lead, handover_gap, handover_lead
        self.max_pause, self.catchup_limit, self.joiner_timeout = max_pause, catchup_limit, joiner_timeout
        # A joiner that gains on the session is never paused for: it catches up for as long as its expected arrival at the
        # handover gap lies within converge_limit seconds of its first report (0: the catch-up limit alone, as before).
        self.converge_limit = converge_limit
        # On 3 Dec the joiner stepped 29.7/s, the session 29.2/s (both sim-bound at about 31 ms a step: a
        # joiner never out-steps a session that runs at its own limit), so the handover paused everyone 170 s for the whole
        # gap. Instead the relay now holds the session's releases to a pace below the joiner's rate (pace, steps a second)
        # until the joiner is within --join-handover-gap: the same lost time, spread as slow motion instead of a freeze.
        self.catchup_pace, self.pace, self.pace_anchor = catchup_pace, None, None
        self.slowed = None            # (time, joiner tick) at the first slowed step of this join; a join is slowed for once
        self.slow_limit = min(SLOWED_LIMIT_S, converge_limit or catchup_limit)
        self.next_look, self.missed, self.slowed_s = None, 0, 0.0    # look; the seconds the session was slowed for it
        present = [s for s in barrier.slots if s not in barrier.absent]
        # Every present slot saves at T (5 Dec, a headless server game: the relay asked only slot 1 to save at 9157 and slot 2, a
        # joiner of before that did not save, parted at 9158: X4's save changes the world of the client that saves). The given
        # savers are the ones whose files the joiner can fetch (x4ls play: the host's own slots, whose profiles its file service
        # reads): the joiner loads the first of them, and the join is ready once they have all sent SAVED; the others save too
        # and their SAVED records are compared as they come (a different portable key: saver_disagree, as before; OWN_WORLD: not).
        self.file_savers = sorted(savers) if savers else present
        if not self.file_savers or any(s not in present for s in self.file_savers):
            raise ValueError('savers must be present slots')
        self.savers = self.file_savers+[s for s in present if s not in self.file_savers]
        self.state, self.failure, self.save_tick, self.handover = 'idle', None, None, None
        self.saved = {}            # saver slot -> SAVED record
        self.saver = None          # the slot whose files the joiner loads
        self.joiner_tick, self.first_real, self.started, self.progress = None, None, None, []
        self.catchup_started = None   # the first report's time (progress keeps the reports of the last RATE_WINDOW_S)
        self.session_progress = []    # the same of the session: (time, tick released) while no pace holds it (session_rate)
        self.decision = None          # why the handover was placed: gap (caught up), not_gaining or limit
        self.busy_retries = 0         # SAVE_ATs asked again after a saver's FAILED busy
        self.talk_retries = 0         # the same after a lone saver's not_possible, counted for the notice: its limit is a time
        self.talk_since = None        # the save tick of the first of those
        self.busy_since = None        # the save tick of the first busy
        self.retry_after = None       # a busy's save tick: the next SAVE_AT waits until it has passed (retry_due)
        self.retry_answered = set()   # the savers whose record of that tick came in
        self.start_pick = ''          # optional per-joiner gamestart id (Step 5)
        self.fresh = False            # optional rejoiner 'start fresh' flag (Step 5)
        self.address, self.last_seen, self.notices = None, None, []
        self.busy_seen = None         # its last NGBUSY while it replays (busy_note)
        self.told = False             # its X4 reported after the join had failed, and was told so (join_over)

    def notice(self, text):
        self.notices.append(f'NATIVE_GATE JOIN slot={self.slot} {text}')

    def fail(self, reason, now=None):
        if self.state in ('failed', 'joined'):
            return
        before, self.state, self.failure = self.state, 'failed', reason
        self.pace = self.pace_anchor = None
        self.notice(f'failed reason={reason} state={before}')
        if before in ('queued', 'saved', 'catching_up', 'handover'):
            if hasattr(self.b, 'schedule_control'):
                self.b.schedule_control(self.slot, encode_record(OP_ABORT, self.slot, max(self.b.released, 0),
                                                                 reason=REASON_CODES.get(reason.split(':')[0], REASON_CODES['refused_by_relay'])))
            else:
                self.b.schedule(self.slot, encode_record(OP_ABORT, self.slot, max(self.b.released, 0),
                                                         reason=REASON_CODES.get(reason.split(':')[0], REASON_CODES['refused_by_relay'])))
        self.b.absent.add(self.slot)   # slot k stays (or becomes again) a stand-in: the session goes on without it
        self.b.handovers.pop(self.slot, None)

    def player_gone(self, slot, now):
        """A player left the session while this join runs. It ends the join when it is the joiner, or when the join still waits for
        that player's own file. Who only saves beside the others at T is not needed for it: on 28 Dec a friend was loading the
        host's file, player 2 dropped out before its SAVED had come, and the friend's join was refused for it."""
        if slot == self.slot:
            self.fail('joiner_lost:dropped', now)
        elif slot in self.file_savers and slot not in self.saved:
            self.fail('refused_by_relay:saver_dropped', now)

    # ---- the request and the save ----
    def _lookahead(self):
        return self.b.current_lookahead() if hasattr(self.b, 'current_lookahead') else self.b.lookahead

    def start(self, now):
        """Place SAVE_AT in slot k's next stand-in blob; the save tick leaves room for the record to reach every
        client (permit P+1+k) and for its probe to arm the gate before step T ends."""
        placed = self.b.next_standin_tick()
        spaced = self.save_tick+TALK_EVERY_S*self.b.tick_hz if self.talk_retries or self.busy_retries > BUSY_RETRIES else 0
        self.save_tick = max(placed+1+self._lookahead()+self.lead, self.save_at or 0, spaced)
        # The dynamic step rate (native_gate_tick_rate.py): the package holds the rate of step T, and the joiner's admission
        # takes step T+1's time from it, so T+1 is never the first step of a pending rate entry.
        rate = getattr(self.b, 'rate', None)
        if rate and any(start == self.save_tick+1 for _, start, _ in rate.entries[-1:]):
            self.save_tick += 1
        sched = getattr(self.b, 'schedule', None)
        while sched is not None and hasattr(sched, 'entries') and sched.entries and sched.quiet(self.save_tick):
            self.save_tick += 1
            if rate and any(start == self.save_tick+1 for _, start, _ in rate.entries[-1:]):
                self.save_tick += 1
        mask = sum(1 << (s-1) for s in self.savers)
        if hasattr(self.b, 'schedule_control'):
            self.b.schedule_control(self.slot, encode_record(OP_SAVE_AT, self.slot, self.save_tick, mask=mask, nonce=int(self.nonce, 16)), placed)
        else:
            self.b.schedule(self.slot, encode_record(OP_SAVE_AT, self.slot, self.save_tick, mask=mask, nonce=int(self.nonce, 16)), placed)
        self.state, self.started = 'queued', now
        self.notice(f'queued save_tick={self.save_tick} placed={placed} savers={",".join(map(str, self.savers))}')

    def retry_due(self, now):
        """After a busy: the next SAVE_AT once the busy's save tick has passed and every saver's record of it came in, or
        that record's wait is over. The headless server proof p3b (6 Dec): a saver still writing its package of 6965 answered
        busy for 7004 at 6981, before T; the relay placed 7012 at once, while 7004 was armed on the others, and the server's
        probe refused the second cockpit park (the session stopped). A SAVE_AT placed after the old T reaches every client
        once it has passed it; a saver's record of it means its writer is done, so the next SAVE_AT finds it free and the
        savers save together (one still writing answers busy again, and its world would part from those that saved)."""
        old = self.retry_after
        if old is None or self.state != 'queued':
            return
        waited = self.b.released > old+self._lookahead()+4*self.lead+SAVED_WAIT_S*self.b.tick_hz
        if self.b.next_standin_tick() > old and (waited or all(s in self.retry_answered or s in self.b.absent for s in self.savers)):
            self.retry_after, self.retry_answered = None, set()
            self.start(now)

    def saver_record(self, slot, record, tick, now):
        """A JOIN record in a present client's own blob (released rows only)."""
        if self.retry_after is not None:   # waiting for the busy's save tick: its records are counted, nothing else
            if record['slot'] == self.slot and record['tick'] == self.retry_after and slot in self.savers:
                self.retry_answered.add(slot)
                self.retry_due(now)
            return
        if record['slot'] != self.slot or record['tick'] != self.save_tick or self.state != 'queued':
            return
        if slot not in self.savers or slot in self.saved:
            self.fail(f'refused_by_relay:unexpected_{record["op"]}_slot_{slot}', now)
            return
        if record['op'] == 'failed':
            # busy: the saver could not save at T but can a few ticks later (its gate declines before X4's save, so nothing
            # was written); every saver sees the same world, so the first one's answer stands for all
            # not_possible: X4 saves no game while its own player talks, sees a call video or sits down. With one saver that
            # is the same: asked again, the join waits for the end of the talk. With more, the others saved at T and this one
            # did not; X4's save itself changes the world, so asking again would not mend it: the join fails, as before.
            talk = record['reason'] == 'not_possible' and len(self.savers) == 1
            if talk and self.talk_since is None:
                self.talk_since = self.save_tick
            busy = record['reason'] == 'busy'
            if busy and self.busy_since is None:
                self.busy_since = self.save_tick
            if (self.save_tick-self.talk_since < TALK_WAIT_S*self.b.tick_hz if talk else busy and (
                    self.busy_retries < BUSY_RETRIES or self.save_tick-self.busy_since < TALK_WAIT_S*self.b.tick_hz)):
                if talk:
                    self.talk_retries += 1
                else:
                    self.busy_retries += 1
                self.saved.clear()
                self.notice(f'{record["reason"]} slot={slot} save_tick={self.save_tick} '
                            f'retry={self.talk_retries if talk else self.busy_retries} at={tick}')
                self.retry_after, self.retry_answered = self.save_tick, {slot}
                self.retry_due(now)
                return
            self.fail(f'{record["reason"]}:slot_{slot}', now)
            return
        if record['op'] != 'saved':
            return
        self.saved[slot] = record
        self.notice(f'saved slot={slot} tick={self.save_tick} bytes={record["bytes"]} package={record["package"]} '
                    f'portable={record["portable"]} at={tick}')
        if record['portable'] == OWN_WORLD:
            self.notice(f'key_not_compared slot={slot} why=own_world (sector loading, the players were apart)')
        if len({r['portable'] for r in self.saved.values()}-{OWN_WORLD}) > 1:
            self.fail('saver_disagree', now)
            return
        if self.state == 'queued' and all(s in self.saved for s in self.file_savers):
            self.saver, self.state = self.file_savers[0], 'saved'
            self.notice(f'ready saver={self.saver} package={self.saved[self.saver]["package"]}')

    def poll(self, now):
        # The savers write and hash the package off the frame (session/join/join.h JOIN_WRITING): their SAVED records may come
        # some seconds after T while the session steps on, so the wait counts SAVED_WAIT_S on top of the lead.
        self.retry_due(now)
        if (self.state == 'queued' and self.retry_after is None
                and self.b.released > self.save_tick+self._lookahead()+4*self.lead+SAVED_WAIT_S*self.b.tick_hz
                and any(s not in self.saved for s in self.file_savers)):
            self.fail('timeout:no_saved_record', now)
        if self.state in ('saved', 'catching_up', 'handover') and self.last_seen is not None and now-self.last_seen > self.joiner_timeout:
            self.fail('joiner_lost', now)
        if self.state == 'saved' and self.last_seen is None and now-self.started > self.joiner_timeout:
            self.fail('joiner_lost:never_reported', now)
        if self.state == 'catching_up' and self.silent(now):
            self.fail('joiner_lost:silent', now)
        if self.state == 'catching_up':
            self.consider_handover(now)

    def busy_note(self, slot, address, now):
        """NGBUSY of the joiner while it replays: it is no client of the barrier yet, so only its join knows its address."""
        if slot == self.slot and address == self.address and self.state == 'catching_up':
            self.busy_seen = now

    def silent(self, now):
        """True when the replaying joiner has said nothing for JOINER_SILENT_S, or only that it is busy for JOINER_BUSY_S."""
        if self.last_seen is None:
            return False
        word = max(self.last_seen, self.busy_seen or self.last_seen)
        return now-word > JOINER_SILENT_S or now-self.last_seen > JOINER_BUSY_S

    def answer(self):
        """NGJOINSTATE fields for the launcher."""
        record = self.saved.get(self.saver) if self.saver else None
        detail = self.failure or (str(self.handover) if self.handover else '-')
        return [self.slot, self.nonce, self.state, self.save_tick if self.save_tick is not None else 0, self.saver or 0,
                record['bytes'] if record else 0, record['package'] if record else '-', detail]

    # ---- the joiner's catch-up ----
    def joiner_report(self, slot, tick, game, real, digest, blob, version, address, now):
        """A report of the joining slot before its handover tick: checked against the session's rows, answered with
        the permits the session itself received (built from the same rows). One that came before is answered again: the
        joiner asks because a datagram with permits was lost, and nothing else brings them."""
        if self.state not in ('saved', 'catching_up', 'handover'):
            return []
        if self.address is not None and address != self.address:
            return []
        expected_v = self.b.expected_protocol() if hasattr(self.b, 'expected_protocol') else (4 if self.b.lookahead else 3)
        if version != expected_v:
            self.fail(f'mismatch:protocol_{version}', now)
            return [(address, f'NGSTOP|{version}|{self.b.token}|{slot}|{tick}'.encode('ascii'))]
        if self.joiner_tick is None and tick != self.save_tick:
            return []                                       # its first report is the loaded world at T
        if self.joiner_tick is not None and tick > self.joiner_tick+1:
            return []
        if self.joiner_tick is not None and tick < self.joiner_tick:
            if tick < self.save_tick:
                return []
            self.last_seen = now                                # compared when it came first
            return self.permits_of(slot, tick, address)
        ref = self.b.reference_row(tick)
        if ref is None:
            return []                                       # not released yet: the joiner retransmits
        real_value = struct.unpack('>d', bytes.fromhex(real))[0]
        reason = None
        if game != struct.pack('>d', ref['game']).hex():
            reason = f'mismatch:game_tick_{tick}'
        elif real_value != ref['real']:
            reason = f'mismatch:real_tick_{tick}'
        elif tick != self.save_tick and digest != ref['digest']:
            # Tick T carries the loaded world's boot report; from T+1 on the declared state must equal the session's.
            if self.observe:
                if self.joiner_tick is None or tick > self.joiner_tick:      # each tick once (resent reports repeat it)
                    self.digest_mismatches += 1
                    if self.first_digest_mismatch is None:
                        self.first_digest_mismatch = tick
                        self.notice(f'digest_mismatch first={tick} diagnostic=join_observe (counted, not fatal)')
            else:
                reason = f'mismatch:digest_tick_{tick}'
                # The early stop (hotjoin.relay_join_args): the join ends here, the session plays on without it, and every
                # client's chat says so once (ABORT reason mismatch); the host's Resync is the way in, never a restart.
                self.notice(f'out_of_sync_at_join first={tick} save_tick={self.save_tick} (the join ends; the host can press Resync)')
        if reason:
            self.fail(reason, now)
            return [(address, f'NGSTOP|{version}|{self.b.token}|{slot}|{tick}'.encode('ascii'))]
        first = self.joiner_tick is None
        if first:
            self.address, self.state, self.catchup_started = address, 'catching_up', now
            self.notice(f'catching_up first_report={tick}')
        if self.joiner_tick is None or tick > self.joiner_tick:
            self.joiner_tick = tick
            self.progress.append((now, tick))
            while len(self.progress) > 2 and self.progress[1][0] < now-RATE_WINDOW_S:
                del self.progress[0]
        self.last_seen = now
        return self.permits_of(slot, tick, address)

    def permits_of(self, slot, tick, address):
        """What a report of the joiner before H brings: of the save tick every permit released up to it, of a later one its own.
        The same datagrams however often the report comes."""
        first = tick == self.save_tick
        if hasattr(self.b, 'replay_permits_for'):
            return [(address, pkt) for pkt in self.b.replay_permits_for(slot, tick, first, self.handover)]
        permits = range(tick+1, tick+2+self.b.lookahead) if first else (tick+1+self.b.lookahead,)
        out = []
        for permit in permits:
            if self.handover is not None and permit-1-self.b.lookahead >= self.handover:
                break                                       # sealed by its own live report: the barrier sends those
            packet = self.b.replay_permit(slot, permit)
            if packet is None:
                break
            out.append((address, packet))
        return out

    def rate(self):
        """The joiner's steps per second over its reports of the last RATE_WINDOW_S (0 until measurable)."""
        if len(self.progress) < 2 or self.progress[-1][0] <= self.progress[0][0]:
            return 0.0
        (t0, k0), (t1, k1) = self.progress[0], self.progress[-1]
        return (k1-k0)/(t1-t0)

    def look(self, now, gap, waited):
        """A slowed session's look at its joiner: does the slowing go on? Not past slow_limit, and not once LOOKS_MISSED looks in a
        row forecast that it will not be in by then. The forecast goes by its last RATE_WINDOW_S or by all it made since the
        slowing began, whichever is more: one slow window halts nobody (28 Dec: 18.7 steps a second over 97 s, then one window of
        11.0, and everyone was halted for 46 s), and one fast at first and slow for good runs out of the limit soon. One that says
        nothing is inside a long step or gone: JOINER_BUSY_S and JOINER_SILENT_S tell which, no look counts it as slow."""
        since, tick = self.slowed
        left = since+self.slow_limit-now
        if left <= 0:
            return False
        if self.last_seen is not None and now-self.last_seen >= RATE_WINDOW_S:
            self.next_look = max(self.next_look, now+RATE_WINDOW_S)
        if now < self.next_look:
            return True
        self.next_look = now+RATE_WINDOW_S
        rate = max(self.rate(), (self.joiner_tick-tick)/(now-since))
        if rate > self.pace*(1+CONVERGE_MARGIN) and (gap-self.handover_gap)/(rate-self.pace) <= left:
            self.missed = 0
            return True
        self.missed += 1
        if self.missed < LOOKS_MISSED:
            pace = self.catchup_pace_for(gap, rate, waited)
            if pace is not None and pace < self.pace:
                self.set_pace(pace, now, gap, rate)
            return True
        return False

    def session_seen(self, now):
        if self.pace is None:
            seen = self.session_progress
            seen.append((now, self.b.released))
            while len(seen) > 2 and seen[1][0] <= now-RATE_WINDOW_S:
                del seen[0]

    def session_rate(self):
        """The session's steps per second before any pace: its tick rate, or what its PCs really made of it over the last
        RATE_WINDOW_S. The tick rate alone called a joiner too slow that was not (25 Dec: some 26 steps a second made, the
        joiner at 20: refused a pace, and everyone stood still for 65 s)."""
        hz, seen = self.b.tick_hz, self.session_progress
        if len(seen) < 2 or seen[-1][0]-seen[0][0] < 0.9*RATE_WINDOW_S:
            return hz
        (t0, k0), (t1, k1) = seen[0], seen[-1]
        return min(hz, max(SESSION_RATE_MIN, (k1-k0)/(t1-t0)))

    def release_due(self, tick, now):
        """Under a catch-up pace: may the session's tick be released now? (Always without one.)"""
        if self.pace is None or self.state != 'catching_up' or self.pace_anchor is None:
            return True
        t0, k0 = self.pace_anchor
        return tick <= k0 or now >= t0+(tick-k0)/self.pace

    def set_pace(self, pace, now, gap, rate):
        if self.pace is not None and abs(pace-self.pace) < 0.05:
            return
        self.hold_pace(pace, now)
        expected = (gap-self.handover_gap)/(rate-pace) if rate > pace else math.inf
        self.notice(f'pace steps_per_s={pace:.1f} joiner_rate={rate:.1f} gap={gap} expected_catch_up_s={expected:.0f}')

    def hold_pace(self, pace, now):
        self.pace, self.pace_anchor = pace, (now, self.b.released)
        if self.slowed is None:
            self.slowed, self.next_look = (now, self.joiner_tick), now+LOOK_FROM_S

    def end_pace(self, now):
        """The session at its own pace again."""
        if self.pace is not None:
            self.slowed_s = now-self.slowed[0]
            self.pace = self.pace_anchor = None
            self.session_progress.clear()

    def begin_second_look(self, now, gap, rate):
        """The session at the floor of the pace, never below what a slowed session goes at anyway, and look decides."""
        self.hold_pace(self.catchup_pace*self.session_rate(), now)
        self.notice(f'second_look steps_per_s={self.pace:.1f} joiner_rate={rate:.1f} gap={gap}')

    def catchup_pace_for(self, gap, rate, waited):
        """The session pace (steps a second) under which a joiner stepping rate closes gap: the fastest one that brings it
        within --join-handover-gap by --join-catchup-limit, never above rate less the gaining margin nor below
        --join-catchup-pace of the tick rate, or, when that is no pace for it, of the rate the session really makes; None
        when even that floor does not bring it within --join-converge-limit (the pause at H then, as before)."""
        remaining = max(self.catchup_limit-waited, RATE_SETTLE_S)
        limit = self.converge_limit or self.catchup_limit
        for hz in (self.b.tick_hz, self.session_rate()) if self.catchup_pace else ():
            floor, top = self.catchup_pace*hz, min(hz, rate/(1+CONVERGE_MARGIN))
            if top <= floor:
                continue
            pace = max(floor, min(top, rate-(gap-self.handover_gap)/remaining))
            if waited+(gap-self.handover_gap)/(rate-pace) <= limit:
                return pace
        return None

    def consider_handover(self, now):
        """Where the catch-up ends. A joiner within --join-handover-gap is handed over at once and nobody waits. A joiner
        that gains on the session (its rate above the session's by CONVERGE_MARGIN) keeps catching up while its expected
        arrival lies within --join-converge-limit: the session never pauses for it. A joiner that does not gain is handed
        over as soon as its rate is known (RATE_SETTLE_S): from then on every second of catch-up only adds the session's
        lead to the pause at H (the pause is the gap over the joiner's rate, and the gap grows while the session outruns
        it). Past --join-catchup-limit a joiner that gains too slowly is handed over too. The pause at H stays bounded by
        --join-max-pause (refused above it). A joiner that does not gain but steps faster than --join-catchup-pace of the tick
        rate slows the session instead (catchup_pace_for): it then gains, and its handover comes at the gap without a pause.
        One too slow for that too gets a second look at the floor before the pause. A slowed session goes on by look, not by the
        converge limit, and a join is slowed for once."""
        if self.handover is not None or self.joiner_tick is None:
            return
        gap = self.b.released-self.joiner_tick
        lead = self._lookahead()+1+self.handover_lead
        self.session_seen(now)
        rate, hz = self.rate(), (self.pace or self.session_rate())
        # Since the catch-up began (not progress[0]: that list keeps only the recent reports, so a joiner no faster than the
        # session would never reach --join-catchup-limit and never be handed over; rj2, rj3).
        waited = now-(self.catchup_started if self.catchup_started is not None else now)
        measured = waited >= RATE_SETTLE_S and rate > 0
        gaining = measured and rate > hz*(1+CONVERGE_MARGIN)
        if gap <= self.handover_gap:
            decision = 'gap'
        elif self.pace is not None:
            if self.look(now, gap, waited):
                return
            decision = 'not_gaining' if self.missed >= LOOKS_MISSED else 'limit'
            self.end_pace(now)
            hz = self.session_rate()
        elif gaining and self.converge_limit and waited+(gap-self.handover_gap)/(rate-hz) <= self.converge_limit:
            return                                          # it arrives in time: no pause for anyone
        elif measured and self.slowed is None and (pace := self.catchup_pace_for(gap, rate, waited)) is not None:
            self.set_pace(pace, now, gap, rate)             # it does not gain at this pace: the session slows down
            return
        elif measured and not gaining and self.slowed is None and self.catchup_pace and self.converge_limit:
            self.begin_second_look(now, gap, rate)
            return
        elif waited < self.catchup_limit and not (measured and not gaining):
            return
        elif self.converge_limit and not measured and rate > hz*(1+CONVERGE_MARGIN):
            return                                          # it looks faster than the session: its rate settles first
        else:
            decision = 'not_gaining' if measured and not gaining and waited < self.catchup_limit else 'limit'
        pause = handover_pause(max(gap, 0), lead, hz, rate) if rate else math.inf
        if gap > self.handover_gap and pause > self.max_pause:
            # The catch-up does not pause the session, so a pause estimate that is too long first lets it go on, up to
            # --join-max-pause past the limit: a joiner in a slow step reports no progress (hj12, 8 Nov: its T+1 capture logged
            # every world page, about 20 s), and its rate stays low for a while after it (the reports keep the stalled ones).
            if waited < self.catchup_limit+self.max_pause:
                return
            self.fail(f'pause_too_long:no_progress_gap_{gap}' if not rate else f'pause_too_long:gap_{gap}_rate_{rate:.1f}', now)
            return
        placed = self.b.next_standin_tick()
        has_pick = bool(self.start_pick or self.fresh)
        handover_placed = placed + 1 if has_pick else placed
        self.handover = handover_placed + lead
        sched = getattr(self.b, 'schedule', None)
        while sched is not None and hasattr(sched, 'entries') and sched.entries and sched.quiet(self.handover):
            self.handover += 1
        paced = self.pace
        self.end_pace(now)                                  # the session's own pace again up to H
        if has_pick:
            pick_rec = encode_record(OP_START_PICK, self.slot, self.handover, start=self.start_pick, fresh=self.fresh)
            if hasattr(self.b, 'schedule_control'):
                self.b.schedule_control(self.slot, pick_rec, placed)
            else:
                self.b.schedule(self.slot, pick_rec, placed)
        if hasattr(self.b, 'schedule_control'):
            self.b.schedule_control(self.slot, encode_record(OP_HANDOVER, self.slot, self.handover), handover_placed)
        else:
            self.b.schedule(self.slot, encode_record(OP_HANDOVER, self.slot, self.handover), handover_placed)
        self.b.handover_at(self.slot, self.handover)
        self.state, self.decision = 'handover', decision
        self.notice(f'handover tick={self.handover} placed={handover_placed} gap={gap} joiner_rate={rate:.1f} '
                    f'expected_pause_s={0.0 if gap <= self.handover_gap and rate > hz else pause:.1f} why={decision} '
                    f'catch_up_s={waited:.1f}' + (f' paced_steps_per_s={paced:.1f}' if paced else '')
                    + (f' slowed_s={self.slowed_s:.1f}' if self.slowed else '')
                    + (f' start_pick={self.start_pick or "-"} fresh={1 if self.fresh else 0}' if has_pick else ''))

    def joined(self, now):
        self.state = 'joined'
        observed = (f' diagnostic=join_observe digest_mismatches={self.digest_mismatches} '
                    f'first_digest_mismatch={self.first_digest_mismatch if self.first_digest_mismatch is not None else "-"}'
                    if self.observe else '')
        self.notice((f'joined tick={self.handover} catch_up_s={now-self.catchup_started:.1f}' if self.catchup_started is not None
                     else 'joined')+observed)


def _barrier_base():
    from native_gate_relay import Barrier
    return Barrier


def _relay():
    import native_gate_relay
    return native_gate_relay


class JoinBarrier(_barrier_base()):
    """The relay's Barrier with absent slots (native_gate_relay.py --join). Absent slots are stand-ins: once every
    present slot reported tick t, each absent slot gets the reference slot's game, real and digest and the blob the
    relay scheduled for it (a JOIN record) or ''. Protocols 3 and 4 only; no live inputs, peer links or crypto.
    stall_drop_ms > 0: drops (module docstring, part 3); rejoin: the slots present from the start that may be dropped."""
    def __init__(self, token, absent=(), join_options=None, rejoin=(), stall_report_ms=1000.0, stall_drop_ms=0.0,
                 gone_at_start=(), load_drop_ms=0.0, **kw):
        super().__init__(token, **kw)
        if kw.get('live_inputs') or kw.get('peer_window') is not None:
            raise ValueError('--join covers protocols 3 and 4 without live inputs or peer links')
        self.absent = set(absent)
        if not self.absent <= set(self.slots) or len(self.absent) >= self.clients:
            raise ValueError('absent slots must leave at least one present slot')
        self.rejoin, self.absent_at_start = set(rejoin), frozenset(self.absent)
        if not self.rejoin <= set(self.slots)-{1} or self.rejoin & self.absent:
            raise ValueError('rejoin slots must be 2..N and not absent')
        if self.rejoin and not stall_drop_ms:
            raise ValueError('rejoin slots need a stall drop bound')
        if stall_drop_ms and (not stall_drop_ms > 0 or stall_drop_ms < stall_report_ms):
            raise ValueError('the stall drop bound must be positive and not below the stall report bound')
        self.stall_report, self.stall_drop = stall_report_ms/1000.0, stall_drop_ms/1000.0
        self.dropped = {}          # slot -> the first stand-in row of its current drop
        self.dropped_peers = {}    # slot -> the dropped client's address (answered NGDROP)
        self.stall_seen = set()
        self.stalls, self.drops = [], []
        self.controls = {}         # (tick, slot) -> blob for an absent slot's stand-in row
        self.handovers = {}        # slot -> H
        self.join, self.joins, self.join_options = None, [], dict(join_options or {})
        savers = self.join_options.get('savers')
        if savers and (not set(savers) <= set(self.slots)-self.absent):
            raise ValueError('savers must be present slots')
        self.filled = -1           # highest tick whose stand-ins are filled
        self._scanned = -1         # highest released tick scanned for JOIN records
        # A slot is a slot (hotjoin-1, 11 Dec): every slot 2..N of a game is a --rejoin slot, so the clients' configs are
        # the same whoever came. The players nobody plays at the start are dropped from tick 0 (stand-in rows and an
        # ABORT in row 0, as a stall drop's: the gate undoes an enrollment before the slot's build), so the game never
        # waits for them and each is an absent slot a later join takes. load_drop_ms: a rejoin slot that never reaches
        # tick 0 while another slot has is dropped from tick 0 after that long (a player whose X4 never loads).
        self.kicked = set()
        self.load_drop = load_drop_ms/1000.0
        gone = sorted(set(gone_at_start))
        if not set(gone) <= self.rejoin:
            raise ValueError('slots gone at the start must be rejoin slots')
        if gone and len(gone) >= len([s for s in self.slots if s not in self.absent]):
            raise ValueError('slots gone at the start must leave at least one present slot')
        if load_drop_ms and not self.rejoin:
            raise ValueError('a load drop needs rejoin slots')
        for slot in gone:
            self.drop(slot, 0, 0.0, 0.0)

    # -- stand-ins --
    def next_standin_tick(self):
        """The first tick whose stand-in rows are not filled yet (a record placed there reaches every client)."""
        return max(self.filled+1, 0)

    def schedule(self, slot, record_hex, tick=None):
        tick = self.next_standin_tick() if tick is None else tick
        while (tick, slot) in self.controls:
            tick += 1
        self.controls[(tick, slot)] = record_blob(record_hex)
        return tick

    def handover_at(self, slot, tick):
        self.handovers[slot] = tick

    def reference_row(self, tick):
        rows = self.states.get(tick, {})
        present = [s for s in self.slots if s in rows and s not in self.absent]
        if tick > self.released or not present:
            return None
        return rows[min(present)]

    def standing(self, tick):
        """The slots whose row at tick is a stand-in: before its handover tick H a slot is one, from H on a client;
        without a handover an absent slot is one."""
        return [s for s in self.slots if (tick < self.handovers[s] if s in self.handovers else s in self.absent)]

    def fill(self, tick):
        rows = self.states.get(tick, {})
        stand = self.standing(tick)
        present = [s for s in self.slots if s not in stand]
        if not all(s in rows for s in present) or not present:
            return False
        ref = rows[min(present)]
        for s in stand:
            if s in rows:
                continue                                    # a joined slot's own report stays (after a late failure)
            rows[s] = {'game': ref['game'], 'real': ref['real'], 'digest': ref['digest'], 'blob': self.controls.pop((tick, s), ''),
                       'standin': True}
        self.filled = max(self.filled, tick)
        return True

    def rate_slots(self):
        """The dynamic step rate's loads (native_gate_relay.Barrier.rate_poll): the slots played now."""
        return [s for s in self.slots if s not in self.absent and s not in getattr(self, 'dropped', {})]

    # -- the barrier --
    def receive(self, data, address, now):
        if data.startswith(b'NGJOIN|'):
            return self.join_request(data, address, now)
        if data.startswith(b'NGJOINCANCEL|'):
            return self.join_cancel(data, address, now)
        if data.startswith(b'NGSTATE|'):
            fields = _state_fields(data, self.token)
            if fields and (fields[0] in self.absent or fields[0] in self.handovers):
                slot, tick = fields[0], fields[1]
                h = self.handovers.get(slot)
                joining = self.join and self.join.slot == slot and self.join.state in ('saved', 'catching_up', 'handover')
                if slot in self.dropped and address == self.dropped_peers.get(slot) and not joining:
                    return [(address, self.drop_packet(slot))] if self.version == 4 else []
                if h is None or tick < h:
                    # Before H: the catch-up replay (also a joined slot's resent older reports, never a session row).
                    return (self.join.joiner_report(*fields, address, now) if joining
                            else self.asked_again(slot, tick, address) or join_over(self, slot, tick, fields[-1], address))
                if slot in self.absent:
                    if not (joining and self.join.state == 'handover'):
                        return []
                    self.absent.discard(slot)           # from H on slot k is a client like any other
                    self.dropped.pop(slot, None)        # a rejoin: its old address is no longer answered
                    self.dropped_peers.pop(slot, None)
                    self.join.joined(now)
        out = super().receive(data, address, now)
        self.after_release(now)
        return out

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
            live = [s for s in self.slots if s in self.peers and s not in self.absent]
            if self.failed or tick == self.limit:
                self.done = not self.failed
                return out+[(self.peers[s], self.packet('NGSTOP', s, tick)) for s in live]
            if tick == self.hold_tick and now-self.arrivals.get(tick, now) < self.hold_seconds:
                break
            if self.join and not self.join.release_due(tick, now):
                break                                       # the catch-up pace (JoinCoordinator.set_pace)
            self.released = tick
            self.released_at[tick] = now
            out += [(self.peers[s], self.packet('NGGO', s, permit)) for permit in self.unlocked(tick) for s in live]
        return out

    def asked_again(self, slot, tick, address):
        """A joined slot sends a report from before its H again: a datagram with permits was lost at the end of its catch-up."""
        if slot in self.absent or slot not in self.handovers or self.peers.get(slot) != address:
            return []
        packet = self.replay_permit(slot, tick+1+self.lookahead)
        return [(address, packet)] if packet is not None else []

    def replay_permit(self, slot, permit):
        """The session's own permit of this tick for slot (its rows; None while not released)."""
        source = permit-1-self.lookahead
        if source > self.released or 0 < source < self.kept_from:   # (kept_from: forgotten, Barrier.prune)
            return None
        return self.packet('NGGO', slot, permit)

    def after_release(self, now):
        """JOIN records in present clients' released rows; the coordinator's timers."""
        if not self.join:
            return
        for tick in range(self._scanned+1, self.released+1):
            for s, row in sorted(self.states.get(tick, {}).items()):
                if row.get('standin') or not row.get('blob'):
                    continue
                try:
                    record = blob_record(row['blob'])
                except JoinError as error:
                    self.join.notice(f'unreadable_record slot={s} tick={tick} reason={error}')
                    continue
                if record:
                    self.join.saver_record(s, record, tick, now)
            self._scanned = tick
        self.join.poll(now)

    def poll(self, now):
        # The relay loop polls between datagrams: timers run, and JOIN notices print without waiting for a datagram.
        if self.join:
            self.join.poll(now)
            self.notices += self.join.notices
            self.join.notices = []
        self.resync_due(now)   # the host's resync (--control-file 'resync 2:...'): every playing client left, or its time is over
        out = self.advance(now) if self.join and self.join.pace is not None else []   # ticks the pace held
        return out+(self.poll_stall(now) if self.stall_drop else [])

    def resync_slots(self):
        """The host's resync of a game with drop-in slots (10 Dec): the clients that end their session at '2' are the
        slots played now; a slot nobody joined (a stand-in, an absent slot, a joiner before its handover) has none."""
        stand = set(self.standing(self.released+1)) if self.released >= 0 else set(self.absent)
        return [s for s in self.slots if s not in stand]

    # -- drops (roadmap 15) --
    def droppable(self, slot):
        """Every client has the slot in its pilot absent mask, so an ABORT makes it neutral: a --rejoin slot, or a slot
        absent at the start (after its handover)."""
        return slot != 1 and (slot in self.rejoin or slot in self.absent_at_start)

    def drop_packet(self, slot):
        return f'NGDROP|4|{self.token}|{slot}|{self.dropped[slot]}'.encode('ascii')

    def poll_stall(self, now):
        """The present clients the others wait for at the first unreleased tick are reported, then dropped."""
        if self.failed or self.done:
            return []
        if self.released < 0:
            return self.poll_load(now)
        tick = self.released+1
        if tick > self.limit:
            return []
        rows = self.states.get(tick, {})
        stand = self.standing(tick)
        present = [s for s in self.slots if s not in stand]
        missing = [s for s in present if s not in rows]
        if not missing or len(missing) == len(present):
            return []
        since = max(self.arrivals.get(tick, now), self.released_at.get(self.released, now))
        waited = now-since
        for s in missing:
            if waited >= self.stall_report and (s, tick) not in self.stall_seen:
                self.stall_seen.add((s, tick))
                at = self.wall_at()   # UTC (native_gate_relay.Barrier.wall)
                self.stalls.append({'slot': s, 'tick': tick, 'reported_ms': round(1000*waited, 1), 'at': at})
                self.notices.append(f'NATIVE_GATE STALL slot={s} tick={tick} waited_ms={1000*waited:.0f}'
                                    f'{"" if self.droppable(s) else " droppable=0"} at={at}')
        out, dropped = [], False
        for s in missing:
            due = s in self.left or (waited >= self.stall_drop and not self.handover_waits(s, now, waited)
                                     and not self.busy_holds(s, tick, now, waited))   # (left: NGLEAVE, no wait; busy: NGBUSY)
            if due and self.droppable(s):
                out += self.drop(s, tick, now, waited)
                dropped = True
        return out+self.advance(now) if dropped else []

    def poll_load(self, now):
        """Before the first release (the common load): a droppable slot that has not reported tick 0 load_drop seconds
        after the first slot did is dropped from tick 0, or at once when it left (NGLEAVE); the others start."""
        rows = self.states.get(0, {})
        if not self.load_drop or not rows:
            return []
        since = self.arrivals.get(0, now)
        missing = [s for s in self.slots if s not in self.standing(0) and s not in rows]
        if not missing or len(missing) == len([s for s in self.slots if s not in self.standing(0)]):
            return []
        out = []
        for s in missing:
            if self.droppable(s) and (s in self.left or now-since >= self.load_drop):
                out += self.drop(s, 0, now, now-since)
        dropped = any(s in self.dropped for s in missing)
        return out+self.advance(now) if dropped else []

    def kick(self, slot, now):
        """The host removes a player (relay --control-file 'kick K', as protocol 5's): a droppable slot is dropped from the
        first tick it has not reported, hears SYNC_KICKED with its NGDROP, and its slot is free for a later join. Never
        slot 1 (the host), never a slot dropped already or absent."""
        if not self.droppable(slot) or slot in self.dropped or slot in self.absent or self.failed or self.done:
            return []
        reported = [t for t, rows in self.states.items() if slot in rows]
        tick = max(self.released+1, max(reported)+1 if reported else 0)
        address = self.peers.get(slot)
        self.kicked.add(slot)
        self.notices.append(f'NATIVE_GATE KICK slot={slot} tick={tick} at={self.wall_at()}')
        out = self.drop(slot, tick, now, 0.0)
        if address is not None and hasattr(self, 'sync_text'):
            out = [(address, self.sync_text(slot)+_relay().SYNC_KICKED)] + out
        return out+self.advance(now)

    def handover_waits(self, slot, now, waited):
        """The joiner in its handover is the slot everyone pauses for: it is waited for up to --join-max-pause (the pause the
        coordinator agreed to) while it still reports progress, not the stall drop's time (hj14, 9 Nov: x4ls dropped it 15 s
        into an expected 71 s pause). One that stops reporting is dropped as any other."""
        j = self.join
        if not j or j.slot != slot or j.state != 'handover' or not j.progress:
            return False
        return now-j.progress[-1][0] < self.stall_drop and waited < j.max_pause

    def drop(self, slot, tick, now, waited):
        """Slot's rows are stand-ins from tick, the first it did not report; that row carries ABORT(slot, dropped)."""
        ref = min(s for s in self.slots if s not in self.standing(tick) and s != slot)
        self.dropped[slot] = tick
        self.left.pop(slot, None)               # (a rejoiner is a client of its own)
        (getattr(self, 'resync_slots_told', None) or {}).pop(slot, None)   # (the join resync's word: its rejoiner plays on)
        record = {'slot': slot, 'tick': tick, 'waited_ms': round(1000*waited, 1), 'at': self.wall_at()}
        base = self.states.get(0, {})
        if slot in base and ref in base and base[slot]['real'] != base[ref]['real']:
            # --relative-real compares each slot's real time since its tick 0: the stand-ins and a rejoiner carry the
            # reference slot's clock from here on.
            record['real_base_was'] = base[slot]['real']
            base[slot] = dict(base[slot], real=base[ref]['real'])
        address = self.peers.pop(slot, None)
        if address is not None:
            self.dropped_peers[slot] = address
        if self.join and self.join.state in ('queued', 'saved', 'catching_up', 'handover'):
            self.join.player_gone(slot, now)                    # (its own: its ABORT goes in the first row it did not report)
            self.notices += self.join.notices
            self.join.notices = []
        self.absent.add(slot)
        self.handovers.pop(slot, None)
        if (tick, slot) not in self.controls:               # (a failed join's ABORT may be there already)
            self.schedule(slot, encode_record(OP_ABORT, slot, tick, reason=REASON_CODES['dropped']), tick)
        self.drops.append(record)
        self.notices.append(f'NATIVE_GATE DROP slot={slot} tick={tick} waited_ms={1000*waited:.0f} '
                            f'remaining={",".join(str(s) for s in self.slots if s not in self.absent)} at={record["at"]}')
        return [(address, self.drop_packet(slot))] if address is not None and self.version == 4 else []

    def take_notices(self):
        notices = super().take_notices()
        if self.join:
            notices += self.join.notices
            self.join.notices = []
        return notices

    # -- the launcher --
    def _parse_ngjoin(self, data):
        """Parse NGJOIN|1|token|slot|nonce[|start[|fresh]] -> (slot, nonce, start, fresh, error) or None."""
        try:
            parts = data.decode('ascii').split('|')
        except UnicodeDecodeError:
            return None
        if len(parts) not in (5, 6, 7) or parts[0] != 'NGJOIN' or parts[1] != str(PROTOCOL):
            return None
        if not hmac.compare_digest(parts[2], self.token):
            return None
        if not parts[3].isdigit() or len(parts[4]) != 16 or set(parts[4]) - HEX:
            return None
        slot, nonce = int(parts[3]), parts[4]
        start = ''
        fresh = False
        if len(parts) >= 6 and parts[5] not in ('', '-'):
            start = parts[5]
            allowed = getattr(self, 'allowed_starts', None)
            if not START_ID_RE.fullmatch(start) or (allowed and start not in allowed):
                return slot, nonce, '', False, 'bad_start'
        if len(parts) == 7:
            if parts[6] not in ('0', '1'):
                return slot, nonce, '', False, 'bad_start'
            fresh = parts[6] == '1'
        return slot, nonce, start, fresh, None

    def join_request(self, data, address, now):
        parsed = self._parse_ngjoin(data)
        if parsed is None:
            return []
        slot, nonce, start, fresh, err = parsed
        if err:
            return [(address, message('NGJOINSTATE', self.token, slot, nonce, 'failed', 0, 0, 0, '-', err))]
        if self.join and self.join.slot == slot and self.join.nonce == nonce:
            pass                                       # a poll: answer with the current state
        elif self.join and self.join.state not in ('joined', 'failed'):
            return []   # another player's join: no answer yet, the launcher asks again (one of before 28 Dec gives up at 'busy')
        elif slot not in self.absent or self.failed or self.done:
            return [(address, message('NGJOINSTATE', self.token, slot, nonce, 'failed', 0, 0, 0, '-', 'slot_not_absent'))]
        else:
            self.join = JoinCoordinator(self, slot, nonce, **self.join_options)
            self.join.start_pick = start
            self.join.fresh = fresh
            self.joins.append(self.join)
            self.join.start(now)
        return [(address, message('NGJOINSTATE', self.token, *self.join.answer()))]

    def join_cancel(self, data, address, now):
        """NGJOINCANCEL|1|<token>|<slot>|<nonce>: the joiner's launcher gave up before its X4 loaded the join (its files
        could not be fetched or were refused: hotjoin.give_up). The join fails at once (joiner_lost:cancelled) and its
        ABORT ends the join's holds on every session client at the same tick (the ID recycling rounds held from T:
        lockstep_runtime_ids.h rrc_join_close; live 10 Dec, v0.26.5: a refused package left them held until RRC_JOIN_HOLD,
        18,000 steps, the relay waiting its joiner timeout of 900 s for a first report). Only the join's own nonce, and only
        before the joiner reports (queued, saved): a joiner that replays is followed by its reports."""
        f = parse(data, self.token, 'NGJOINCANCEL', 2)
        if not f or not f[0].isdigit() or len(f[1]) != 16 or set(f[1])-HEX:
            return []
        slot, nonce = int(f[0]), f[1]
        if not self.join or self.join.slot != slot or self.join.nonce != nonce:
            return []
        if self.join.state in ('queued', 'saved'):
            self.join.fail('joiner_lost:cancelled', now)
        return [(address, message('NGJOINSTATE', self.token, *self.join.answer()))]

    def summary(self, light=False):
        out = super().summary(light)
        out['join'] = [{'slot': j.slot, 'state': j.state, 'failure': j.failure, 'save_tick': j.save_tick, 'saver': j.saver,
                        'saved': j.saved, 'handover': j.handover, 'joiner_tick': j.joiner_tick, 'joiner_rate': round(j.rate(), 2),
                        **({'diagnostic': 'join_observe', 'digest_mismatches': j.digest_mismatches,
                            'first_digest_mismatch': j.first_digest_mismatch} if j.observe else {})}
                       for j in self.joins]
        out['absent'] = sorted(self.absent)
        if self.stall_drop:
            out['drop'] = {'stall_report_ms': 1000*self.stall_report, 'stall_drop_ms': 1000*self.stall_drop,
                           'rejoin': sorted(self.rejoin), 'stalls': self.stalls, 'drops': self.drops}
        return out


def _adaptive_barrier_base():
    from native_gate_adaptive import AdaptiveBarrier
    return AdaptiveBarrier


class AdaptiveJoinBarrier(_adaptive_barrier_base()):
    """Protocol-5 adaptive window + dynamic tick-rate barrier with hot-join support (native_gate_relay.py --adaptive --join).

    Combines AdaptiveBarrier (protocol 5 schedule changes, dynamic tick rate, forwarding, P2P, RTT pings) with
    JoinBarrier's stand-in rows and JoinCoordinator:
    - Absent/open/rejoinable slots use stand-in rows (carrying OP_SAVE_AT, OP_HANDOVER, OP_ABORT in their blobs) and
      NEVER set bits in protocol-5's monotonic drop mask, so they can be joined and rejoined any number of times.
    - Schedule changes are held while a join is queued (so save_tick stays non-quiet) or in handover (so handover tick H
      stays non-quiet), and forwarding pauses during an active join.
    - During catch-up, replay_permits_for replays the exact permits the session received (preserving every adaptive
      window change, gap permit, and dynamic tick-rate transition)."""

    def __init__(self, token, absent=(), join_options=None, rejoin=(), gone_at_start=(), load_drop_ms=0.0, **kw):
        super().__init__(token, **kw)
        self.absent = set(absent)
        if not self.absent <= set(self.slots) or len(self.absent) >= self.clients:
            raise ValueError('absent slots must leave at least one present slot')
        self.rejoin, self.absent_at_start = set(rejoin), frozenset(self.absent)
        if not self.rejoin <= set(self.slots)-{1} or self.rejoin & self.absent:
            raise ValueError('rejoin slots must be 2..N and not absent')
        if self.rejoin and not self.stall_drop:
            raise ValueError('rejoin slots need a stall drop bound')
        self.rejoin_dropped = {}    # slot -> first stand-in tick of its current droppable/rejoinable drop
        self.dropped_peers = {}     # slot -> dropped client's old address (answered NGDROP|5)
        self.drops = []
        self.controls = {}          # (tick, slot) -> blob for an absent slot's stand-in row
        self.handovers = {}         # slot -> H
        self.join, self.joins, self.join_options = None, [], dict(join_options or {})
        savers = self.join_options.get('savers')
        if savers and not set(savers) <= set(self.slots)-self.absent-set(self.dropped):
            raise ValueError('savers must be present slots')
        self.filled = -1
        self._scanned = -1
        self.permit_released_by = {}   # permit -> report tick that released it
        self.load_drop = load_drop_ms/1000.0
        gone = sorted(set(gone_at_start))
        if not set(gone) <= self.rejoin:
            raise ValueError('slots gone at the start must be rejoin slots')
        if gone and len(gone) >= len([s for s in self.slots if s not in self.absent and s not in self.dropped]):
            raise ValueError('slots gone at the start must leave at least one present slot')
        if load_drop_ms and not self.rejoin:
            raise ValueError('a load drop needs rejoin slots')
        for slot in gone:
            self._drop_join_slot(slot, 0, 0.0, 0.0)

    def expected_protocol(self):
        return 5

    def current_lookahead(self):
        return self.schedule.entries[-1][1]-1 if self.schedule.entries else self.kmax

    def _join_active(self):
        return bool(self.join and self.join.state in ('queued', 'saved', 'catching_up', 'handover'))

    def standing(self, tick):
        """Slots using stand-in rows at tick (open/absent/rejoin-dropped before handover)."""
        return [s for s in self.slots if s not in self.dropped and
                (tick < self.handovers[s] if s in self.handovers else s in self.absent)]

    def active(self, tick=None):
        """Slots currently played (neither permanently dropped in mask nor standing-in)."""
        stand = set(self.standing(tick)) if tick is not None else self.absent
        return tuple(s for s in super().active(tick) if s not in stand)

    def forward_window(self):
        if self._join_active():
            return 0
        return super().forward_window()

    def next_standin_tick(self):
        tick = max(self.filled+1, 0)
        while self.schedule.entries and self.schedule.quiet(tick):
            tick += 1
        return tick

    def schedule_control(self, slot, record_hex, tick=None):
        tick = self.next_standin_tick() if tick is None else tick
        while (tick, slot) in self.controls or (self.schedule.entries and self.schedule.quiet(tick)):
            tick += 1
        self.controls[(tick, slot)] = record_blob(record_hex)
        return tick

    def handover_at(self, slot, tick):
        self.handovers[slot] = tick

    def reference_row(self, tick):
        rows = self.states.get(tick, {})
        present = [s for s in self.active(tick) if s in rows]
        if tick > self.released or not present:
            return None
        return rows[min(present)]

    def fill(self, tick):
        rows = self.states.get(tick, {})
        stand = self.standing(tick)
        present = [s for s in self.active(tick)]
        if not present or not all(s in rows for s in present):
            return False
        ref = rows[min(present)]
        for s in stand:
            if s in rows:
                continue
            rows[s] = {'game': ref['game'], 'real': ref['real'], 'digest': ref['digest'],
                       'blob': self.controls.pop((tick, s), ''), 'epoch': len(self.schedule), 'standin': True}
        self.filled = max(self.filled, tick)
        return True

    def issue(self, tick, now):
        issued = super().issue(tick, now)
        for permit in issued:
            self.permit_released_by[permit] = tick
        return issued

    def forget(self, tick, keep_rows):
        super().forget(tick, keep_rows)
        self.permit_released_by.pop(tick, None)

    def prune(self, released):
        if self._join_active() and self.join.save_tick is not None:
            released = min(released, max(-1, self.join.save_tick - self.kmax - 4))
        if released >= 0:
            super().prune(released)

    def replay_permits_for(self, slot, tick, first, handover):
        """Exact protocol-5 permits for a joining slot reporting `tick` (preserving all schedule & tick-rate transitions)."""
        out = []
        if first:
            permit = tick + 1
            while permit < self.next_permit and permit in self.meta:
                rel = self.permit_released_by.get(permit)
                if rel is None or rel > tick:
                    break
                if handover is not None and rel >= handover:
                    break
                out.append(self.packet('NGGO', slot, permit))
                permit += 1
            return out
        if handover is not None and tick >= handover:
            return out
        for permit in self.released_by.get(tick, ()):
            out.append(self.packet('NGGO', slot, permit))
        return out

    def asked_again(self, slot, tick, address):
        """A joined slot sends a report from before its H again: a datagram with permits was lost at the end of its catch-up."""
        if slot in self.absent or slot not in self.handovers or self.peers.get(slot) != address:
            return []
        return [(address, packet) for packet in self.replay_permits_for(slot, tick, False, self.handovers[slot])]

    def policy(self, now):
        if self.join and self.join.state in ('queued', 'handover'):
            return
        super().policy(now)

    def droppable(self, slot):
        return slot != self.host_slot and (slot in self.rejoin or slot in self.absent_at_start)

    def _drop_join_slot(self, slot, tick, now, waited):
        """Drop a droppable/rejoinable slot into stand-in mode with OP_ABORT(dropped), keeping protocol-5 mask clean."""
        present = [s for s in self.active(tick) if s != slot]
        ref = min(present) if present else None
        self.rejoin_dropped[slot] = tick
        self.left.pop(slot, None)
        (getattr(self, 'resync_slots_told', None) or {}).pop(slot, None)
        record = {'slot': slot, 'tick': tick, 'waited_ms': round(1000*waited, 1), 'at': self.wall_at()}
        base = self.states.get(0, {})
        if ref is not None and slot in base and ref in base and base[slot]['real'] != base[ref]['real']:
            record['real_base_was'] = base[slot]['real']
            base[slot] = dict(base[slot], real=base[ref]['real'])
        address = self.peers.pop(slot, None)
        if address is not None:
            self.dropped_peers[slot] = address
        if self._join_active():
            self.join.player_gone(slot, now)
            self.notices += self.join.notices
            self.join.notices = []
        self.absent.add(slot)
        self.handovers.pop(slot, None)
        if (tick, slot) not in self.controls:
            self.schedule_control(slot, encode_record(OP_ABORT, slot, tick, reason=REASON_CODES['dropped']), tick)
        self.drops.append(record)
        self.notices.append(f'NATIVE_GATE DROP slot={slot} tick={tick} waited_ms={1000*waited:.0f} '
                            f'remaining={",".join(map(str, self.active())) or "none"} at={record["at"]}')
        return [(address, f'NGDROP|5|{self.token}|{slot}|{tick}'.encode('ascii'))] if address is not None else []

    def handover_waits(self, slot, now, waited):
        j = self.join
        if not j or j.slot != slot or j.state != 'handover' or not j.progress:
            return False
        return now-j.progress[-1][0] < self.stall_drop and waited < j.max_pause

    def stall(self, now):
        tick, waited, missing = self.stalled(now)
        if not missing:
            return []
        droppable_missing = [s for s in missing if self.droppable(s)]
        if not droppable_missing:
            return super().stall(now)
        out, dropped = [], False
        loading = tick == 0 and not self.schedule.entries
        for s in missing:
            if waited >= self.stall_report and (s, tick) not in self.stall_seen:
                self.stall_seen.add((s, tick))
                at = self.wall_at()
                self.stalls.append({'slot': s, 'tick': tick, 'reported_ms': round(1000*waited, 1), 'at': at})
                self.notices.append(f'NATIVE_GATE STALL slot={s} tick={tick} waited_ms={1000*waited:.0f} at={at}')
        for s in droppable_missing:
            if loading:
                bound = self.load_drop or self.load_bound(s, now)[0]
                due = s in self.left or (self.load_drop and waited >= bound)
            else:
                due = s in self.left or (self.stall_drop and waited >= self.stall_drop
                                         and not self.handover_waits(s, now, waited)
                                         and not self.busy_holds(s, tick, now, waited))
            if due:
                out += self._drop_join_slot(s, tick, now, waited)
                dropped = True
        if dropped:
            self.load_measure(now)
            out += self.advance(now)
            return out
        # Handle any non-droppable missing slots via base stall logic
        if any(not self.droppable(s) for s in missing):
            return super().stall(now)
        return out

    def kick(self, slot, now):
        if self.droppable(slot):
            if slot in self.absent or slot in self.dropped or self.failed or self.done:
                return []
            reported = [t for t, rows in self.states.items() if slot in rows]
            tick = max(self.released+1, max(reported)+1 if reported else 0)
            address = self.peers.get(slot)
            self.kicked.add(slot)
            self.notices.append(f'NATIVE_GATE KICK slot={slot} tick={tick} at={self.wall_at()}')
            out = self._drop_join_slot(slot, tick, now, 0.0)
            if address is not None and hasattr(self, 'sync_text'):
                out = [(address, self.sync_text(slot)+_relay().SYNC_KICKED)] + out
            self.load_measure(now)
            return out+self.advance(now)
        return super().kick(slot, now)

    def receive(self, data, address, now):
        if data.startswith(b'NGJOIN|'):
            return self.join_request(data, address, now)
        if data.startswith(b'NGJOINCANCEL|'):
            return self.join_cancel(data, address, now)
        if data.startswith(b'NGSTATE|'):
            fields = _state_fields(data, self.token)
            if fields and (fields[0] in self.absent or fields[0] in self.handovers):
                slot, tick = fields[0], fields[1]
                h = self.handovers.get(slot)
                joining = self.join and self.join.slot == slot and self.join.state in ('saved', 'catching_up', 'handover')
                if slot in self.rejoin_dropped and address == self.dropped_peers.get(slot) and not joining:
                    said = [(address, self.sync_text(slot)+_relay().SYNC_KICKED)] if slot in self.kicked else []
                    return said + [(address, f'NGDROP|5|{self.token}|{slot}|{self.rejoin_dropped[slot]}'.encode('ascii'))]
                if h is None or tick < h:
                    return (self.join.joiner_report(*fields, address, now) if joining
                            else self.asked_again(slot, tick, address) or join_over(self, slot, tick, fields[-1], address))
                if slot in self.absent:
                    if not (joining and self.join.state == 'handover'):
                        return []
                    self.absent.discard(slot)
                    self.rejoin_dropped.pop(slot, None)
                    self.dropped_peers.pop(slot, None)
                    self.kicked.discard(slot)
                    self.join.joined(now)
        out = super().receive(data, address, now)
        self.after_release(now)
        return out

    def advance(self, now):
        out = []
        while not self.failed and not self.done:
            tick = self.released+1
            if tick > self.limit or not self.complete(tick):
                break
            if tick == 0 and not self.schedule.entries:
                if not self.measured(now):
                    break
                self.plan(now)
                if self.failed:
                    break
            self.fill(tick)
            self.check(tick)
            if self.failed or tick == self.limit:
                self.done = not self.failed
                return out+[(self.peers[s], self.packet('NGSTOP', s, tick)) for s in self.active() if s in self.peers]
            if tick == self.hold_tick and now-self.arrivals[tick] < self.hold_seconds:
                break
            if self.join and not self.join.release_due(tick, now):
                break
            self.released = tick
            self.released_at[tick] = now
            out += [(self.peers[s], self.packet('NGGO', s, permit)) for permit in self.issue(tick, now)
                    for s in self.active() if s in self.peers]
        return out

    def after_release(self, now):
        if not self.join:
            return
        for tick in range(self._scanned+1, self.released+1):
            for s, row in sorted(self.states.get(tick, {}).items()):
                if row.get('standin') or not row.get('blob'):
                    continue
                try:
                    record = blob_record(row['blob'])
                except JoinError as error:
                    self.join.notice(f'unreadable_record slot={s} tick={tick} reason={error}')
                    continue
                if record:
                    self.join.saver_record(s, record, tick, now)
            self._scanned = tick
        self.join.poll(now)

    def poll(self, now):
        if self.join:
            self.join.poll(now)
            self.notices += self.join.notices
            self.join.notices = []
        out = super().poll(now)
        if self.join and self.join.pace is not None:
            out += self.advance(now)
        return out

    def take_notices(self):
        notices = super().take_notices()
        if self.join:
            notices += self.join.notices
            self.join.notices = []
        return notices

    def resync_slots(self):
        stand = set(self.standing(self.released+1)) if self.released >= 0 else set(self.absent)
        return [s for s in self.slots if s not in self.dropped and s not in stand]

    def join_request(self, data, address, now):
        parsed = JoinBarrier._parse_ngjoin(self, data)
        if parsed is None:
            return []
        slot, nonce, start, fresh, err = parsed
        if err:
            return [(address, message('NGJOINSTATE', self.token, slot, nonce, 'failed', 0, 0, 0, '-', err))]
        if self.join and self.join.slot == slot and self.join.nonce == nonce:
            pass
        elif not self.schedule.entries or (self.join and self.join.state not in ('joined', 'failed')):
            return []   # the game has not begun, or another player joins: as above
        elif slot not in self.absent or slot in self.dropped or self.failed or self.done:
            return [(address, message('NGJOINSTATE', self.token, slot, nonce, 'failed', 0, 0, 0, '-', 'slot_not_absent'))]
        else:
            self.join = JoinCoordinator(self, slot, nonce, **self.join_options)
            self.join.start_pick = start
            self.join.fresh = fresh
            self.joins.append(self.join)
            self.join.start(now)
        return [(address, message('NGJOINSTATE', self.token, *self.join.answer()))]

    def join_cancel(self, data, address, now):
        f = parse(data, self.token, 'NGJOINCANCEL', 2)
        if not f or not f[0].isdigit() or len(f[1]) != 16 or set(f[1])-HEX:
            return []
        slot, nonce = int(f[0]), f[1]
        if not self.join or self.join.slot != slot or self.join.nonce != nonce:
            return []
        if self.join.state in ('queued', 'saved'):
            self.join.fail('joiner_lost:cancelled', now)
        return [(address, message('NGJOINSTATE', self.token, *self.join.answer()))]

    def summary(self, light=False):
        out = super().summary(light)
        out['join'] = [{'slot': j.slot, 'state': j.state, 'failure': j.failure, 'save_tick': j.save_tick, 'saver': j.saver,
                        'saved': j.saved, 'handover': j.handover, 'joiner_tick': j.joiner_tick, 'joiner_rate': round(j.rate(), 2),
                        **({'diagnostic': 'join_observe', 'digest_mismatches': j.digest_mismatches,
                            'first_digest_mismatch': j.first_digest_mismatch} if j.observe else {})}
                       for j in self.joins]
        out['absent'] = sorted(self.absent)
        if self.stall_drop:
            out['drop'] = {'stall_report_ms': 1000*self.stall_report, 'stall_drop_ms': 1000*self.stall_drop,
                           'rejoin': sorted(self.rejoin), 'stalls': self.stalls, 'drops': self.drops}
        return out


def main(argv=None):
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    sub = p.add_subparsers(dest='command', required=True)
    v = sub.add_parser('verify', help='verify a join package (every hash, record shape and the portable digest)')
    v.add_argument('package', type=Path)
    v.add_argument('--save', type=Path, help='also check the save file against the SHA-256 the package names')
    v.add_argument('--sha', help='the package SHA-256 the SAVED record announced')
    c = sub.add_parser('compare', help="two savers' packages of one tick: equal client-independent content?")
    c.add_argument('left', type=Path)
    c.add_argument('right', type=Path)
    r = sub.add_parser('record', help='decode a JOIN record payload or a blob carrying one')
    r.add_argument('hex')
    args = p.parse_args(argv)
    try:
        if args.command == 'verify':
            package = read_package(args.package)
            result = summary(package)
            if args.sha and args.sha != package['sha']:
                raise JoinError('package_sha_announced')
            if args.save:
                if hashlib.sha256(args.save.read_bytes()).hexdigest() != result['save_sha']:
                    raise JoinError('save_sha')
                result['save_verified'] = True
            print(json.dumps(result, indent=1))
        elif args.command == 'compare':
            result = compare_packages(read_package(args.left), read_package(args.right))
            print(json.dumps(result, indent=1))
            return 0 if result['equal'] else 1
        else:
            try:
                print(json.dumps(decode_record(args.hex)))
            except JoinError:
                print(json.dumps(blob_record(args.hex)))
    except (JoinError, OSError) as error:
        print(f'refused {error}')
        return 1
    return 0


if __name__ == '__main__':
    sys.exit(main())
