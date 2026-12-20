"""A byte-exact model of the station plan record ('Q' of SetConstructionSequenceFromConstructionMap), version 1
and version 2, as ui_construct writes and reads it (C: ui_construct/capture.h and decode.h; Rust: plan_encode.rs,
plan_decode.rs, plan_v2.rs), with the batch's string pool of ui_build/writer.h (long stream), and the sizes of the
parts and steps a plan takes. No compiler needed: the format, its round trip and the numbers are proven here; the C
and Rust tests check the same fixed vectors (VECTORS).

Version 2 (written since 2026-12-19; version 1 is still read):
  u8 2, u64 base, 6 x u32 plot, varint bookmark, u8 sequence flag, varint count, then per entry:
  u8 head: bits 0-3 the flags (fixed 1, flag 2, bookmark 4, loadout 8), 0x10 ID present, 0x20 predecessor present,
           0x40 rotation coded; 0x80 must be 0
  [0x10] varint zigzag(ID - the previous present ID) (wrapping u64; the first against 0)
  string macro, string connection (nullable)
  [0x20] varint (index - 1 - predecessor)
  string predecessor connection (nullable)
  u8 mask of the words 0,1,2,3,7,11,15 that are nonzero, those words (u32 LE)
  [0x40] u8 rotation code 0..23 (the words 4,5,6,8,9,10,12,13,14 are exactly ROTATIONS[code])
  [else] u16 mask of those nine words that are nonzero, those words
  [loadout] varint k: 0 = the loadout (version 1's layout) follows, k >= 1 = the loadout of entry index - k
Strings are the batch pool's (writer.h uibuild_string): 0xfe NULL, 0xff new (length, bytes), an index, or 0xfd
and a u16 index.
"""
from __future__ import annotations

import random
import struct
import sys
from dataclasses import dataclass, field

NONE = 0xFFFF
F_LOADOUT = 8
STR_NEW, STR_NULL, STR_WIDE = 0xFF, 0xFE, 0xFD
POS_WORDS = (0, 1, 2, 3, 7, 11, 15)
ROT_WORDS = (4, 5, 6, 8, 9, 10, 12, 13, 14)
ONE, MINUS_ONE = 0x3F800000, 0xBF800000


def _rotations():
    """The 24 axis rotations, as signed permutations of determinant +1: permutations in lexicographic order, then
    sign masks 0..7 (bit k: row k negative); row k has its one at column perm[k]."""
    from itertools import permutations
    out = []
    for perm in permutations(range(3)):
        inversions = sum(1 for a in range(3) for b in range(a + 1, 3) if perm[a] > perm[b])
        for signs in range(8):
            negatives = bin(signs).count('1')
            if (inversions + negatives) % 2:
                continue
            m = [0] * 9
            for row in range(3):
                m[row * 3 + perm[row]] = -1 if signs >> row & 1 else 1
            out.append(tuple(m))
    return tuple(out)


ROTATIONS = _rotations()
assert len(ROTATIONS) == 24 and ROTATIONS[0] == (1, 0, 0, 0, 1, 0, 0, 0, 1)


def rotation_words(code):
    return tuple({1: ONE, -1: MINUS_ONE, 0: 0}[v] for v in ROTATIONS[code])


def rotation_code(t):
    words = tuple(t[k] for k in ROT_WORDS)
    for code in range(24):
        if rotation_words(code) == words:
            return code
    return None


@dataclass
class Loadout:
    """uicons_loadout1's content: macro lists (macro, type, slot, optional), group lists (macro, path, group,
    count, optional), ammo and units (macro, amount, optional), software wares, thruster (macro, optional)."""
    macros: tuple = ((), (), (), ())
    groups: tuple = ((), ())
    ammo: tuple = ((), ())
    software: tuple = ()
    thruster: tuple = (None, 0)


@dataclass
class Entry:
    id: int
    macro: str
    conn: str | None
    pred: int
    pred_conn: str | None
    transform: tuple
    flags: int = 0
    loadout: Loadout | None = None


@dataclass
class Plan:
    base: int
    plot: tuple
    bookmark: int
    seq_flag: int
    entries: list = field(default_factory=list)


class Writer:
    def __init__(self):
        self.b = bytearray()
        self.pool = {}

    def u8(self, v):
        self.b += bytes([v & 0xFF])

    def u16(self, v):
        self.b += struct.pack('<H', v)

    def u32(self, v):
        self.b += struct.pack('<I', v)

    def u64(self, v):
        self.b += struct.pack('<Q', v)

    def varint(self, v):
        assert 0 <= v < 1 << 64
        while True:
            byte = v & 0x7F
            v >>= 7
            if v:
                self.u8(byte | 0x80)
            else:
                self.u8(byte)
                return

    def string(self, s, nullable):
        if s is None:
            assert nullable
            self.u8(STR_NULL)
            return
        if s in self.pool:
            i = self.pool[s]
            if i < STR_WIDE:
                self.u8(i)
            else:
                self.u8(STR_WIDE)
                self.u16(i)
            return
        raw = s.encode()
        assert len(raw) <= 255
        self.pool[s] = len(self.pool)
        self.u8(STR_NEW)
        self.u8(len(raw))
        self.b += raw


class Refused(Exception):
    pass


class Reader:
    def __init__(self, b, pool=None):
        self.b, self.at, self.pool = bytes(b), 0, pool if pool is not None else []

    def g8(self):
        if self.at >= len(self.b):
            raise Refused('short')
        self.at += 1
        return self.b[self.at - 1]

    def take(self, n):
        if n > len(self.b) - self.at:
            raise Refused('short')
        self.at += n
        return self.b[self.at - n:self.at]

    def g16(self):
        return struct.unpack('<H', self.take(2))[0]

    def g32(self):
        return struct.unpack('<I', self.take(4))[0]

    def g64(self):
        return struct.unpack('<Q', self.take(8))[0]

    def varint(self, limit=(1 << 64) - 1):
        v = 0
        for shift in range(0, 70, 7):
            byte = self.g8()
            if shift == 63 and byte > 1:
                raise Refused('varint')
            v |= (byte & 0x7F) << shift
            if not byte & 0x80:
                if v > limit:
                    raise Refused('varint')
                return v
        raise Refused('varint')

    def string(self, nullable):
        tag = self.g8()
        if tag == STR_NULL:
            if not nullable:
                raise Refused('string')
            return None
        if tag == STR_NEW:
            s = self.take(self.g8()).decode()
            self.pool.append(s)
            return s
        i = self.g16() if tag == STR_WIDE else tag
        if i >= len(self.pool):
            raise Refused('string')
        return self.pool[i]


def zigzag(d):
    d &= (1 << 64) - 1
    return ((d << 1) & ((1 << 64) - 1)) ^ ((1 << 64) - 1 if d >> 63 else 0)


def unzigzag(z):
    return (z >> 1) ^ ((1 << 64) - 1 if z & 1 else 0)


def loadout_write(w, l):
    for lst in l.macros:
        w.u16(len(lst))
        for macro, kind, slot, optional in lst:
            w.string(macro, True)
            w.string(kind, True)
            w.u32(slot)
            w.u8(optional)
    for lst in l.groups:
        w.u16(len(lst))
        for macro, path, group, count, optional in lst:
            w.string(macro, True)
            w.string(path, True)
            w.string(group, True)
            w.u32(count)
            w.u8(optional)
    for lst in l.ammo:
        w.u16(len(lst))
        for macro, amount, optional in lst:
            w.string(macro, True)
            w.u32(amount)
            w.u8(optional)
    w.u16(len(l.software))
    for ware in l.software:
        w.string(ware, True)
    w.string(l.thruster[0], True)
    w.u8(l.thruster[1])


def loadout_read(r):
    macros = tuple(tuple((r.string(True), r.string(True), r.g32(), r.g8()) for _ in range(r.g16())) for _ in range(4))
    groups = tuple(tuple((r.string(True), r.string(True), r.string(True), r.g32(), r.g8()) for _ in range(r.g16()))
                   for _ in range(2))
    ammo = tuple(tuple((r.string(True), r.g32(), r.g8()) for _ in range(r.g16())) for _ in range(2))
    software = tuple(r.string(True) for _ in range(r.g16()))
    thruster = (r.string(True), r.g8())
    return Loadout(macros, groups, ammo, software, thruster)


def head_write(w, p, version):
    w.u8(version)
    w.u64(p.base)
    for word in p.plot:
        w.u32(word)


def v1_write(p, w=None):
    w = w or Writer()
    head_write(w, p, 1)
    w.u32(p.bookmark)
    w.u8(p.seq_flag)
    w.u16(len(p.entries))
    for e in p.entries:
        w.u64(e.id)
        w.string(e.macro, False)
        w.string(e.conn, True)
        w.u16(e.pred)
        w.string(e.pred_conn, True)
        mask = sum(1 << k for k in range(16) if e.transform[k])
        w.u16(mask)
        for word in e.transform:
            if word:
                w.u32(word)
        w.u8(e.flags)
        if e.flags & F_LOADOUT:
            loadout_write(w, e.loadout)
    return w


def v2_write(p, w=None, share_loadouts=True):
    w = w or Writer()
    head_write(w, p, 2)
    w.varint(p.bookmark)
    w.u8(p.seq_flag)
    w.varint(len(p.entries))
    previous = 0
    for i, e in enumerate(p.entries):
        code = rotation_code(e.transform)
        head = e.flags | (0x10 if e.id else 0) | (0x20 if e.pred != NONE else 0) | (0x40 if code is not None else 0)
        w.u8(head)
        if e.id:
            w.varint(zigzag(e.id - previous))
            previous = e.id
        w.string(e.macro, False)
        w.string(e.conn, True)
        if e.pred != NONE:
            w.varint(i - 1 - e.pred)
        w.string(e.pred_conn, True)
        mask = sum(1 << b for b, k in enumerate(POS_WORDS) if e.transform[k])
        w.u8(mask)
        for k in POS_WORDS:
            if e.transform[k]:
                w.u32(e.transform[k])
        if code is not None:
            w.u8(code)
        else:
            mask = sum(1 << b for b, k in enumerate(ROT_WORDS) if e.transform[k])
            w.u16(mask)
            for k in ROT_WORDS:
                if e.transform[k]:
                    w.u32(e.transform[k])
        if e.flags & F_LOADOUT:
            same = next((i - j for j in range(i - 1, -1, -1) if share_loadouts and
                         p.entries[j].flags & F_LOADOUT and p.entries[j].loadout == e.loadout), 0)
            w.varint(same)
            if not same:
                loadout_write(w, e.loadout)
    return w


def plan_read(b, pool=None, entries_limit=8192):
    """The record's plan (either version), as the apply gets it; Refused(why) as the C/Rust decoders refuse."""
    r = Reader(b, pool)
    version = r.g8()
    if version not in (1, 2):
        raise Refused('plan_version')
    base = r.g64()
    plot = tuple(r.g32() for _ in range(6))
    if version == 1:
        bookmark, flag, count = r.g32(), r.g8(), r.g16()
    else:
        bookmark, flag, count = r.varint(0xFFFFFFFF), r.g8(), r.varint(0xFFFFFFFF)
    if count > entries_limit:
        raise Refused('entries')
    p = Plan(base, plot, bookmark, flag)
    previous = 0
    for i in range(count):
        if version == 1:
            eid, macro, conn, pred, pred_conn = r.g64(), r.string(False), r.string(True), r.g16(), r.string(True)
            mask = r.g16()
            t = tuple(r.g32() if mask >> k & 1 else 0 for k in range(16))
            flags = r.g8()
            if flags > 15:
                raise Refused('flags')
        else:
            head = r.g8()
            if head & 0x80:
                raise Refused('flags')
            flags = head & 15
            eid = 0
            if head & 0x10:
                eid = (previous + unzigzag(r.varint())) & ((1 << 64) - 1)
                previous = eid
            macro, conn = r.string(False), r.string(True)
            pred = NONE
            if head & 0x20:
                d = r.varint()
                if d >= i:
                    raise Refused('order')
                pred = i - 1 - d
            pred_conn = r.string(True)
            t = [0] * 16
            mask = r.g8()
            if mask & 0x80:
                raise Refused('transform')
            for b, k in enumerate(POS_WORDS):
                if mask >> b & 1:
                    t[k] = r.g32()
            if head & 0x40:
                code = r.g8()
                if code >= 24:
                    raise Refused('transform')
                for k, word in zip(ROT_WORDS, rotation_words(code)):
                    t[k] = word
            else:
                mask = r.g16()
                if mask >> 9:
                    raise Refused('transform')
                for b, k in enumerate(ROT_WORDS):
                    if mask >> b & 1:
                        t[k] = r.g32()
            t = tuple(t)
        if pred != NONE and pred >= i:
            raise Refused('order')
        if pred == NONE and pred_conn is not None:
            raise Refused('order')
        loadout = None
        if flags & F_LOADOUT:
            same = 0 if version == 1 else r.varint()
            if same:
                if same > i or not p.entries[i - same].flags & F_LOADOUT:
                    raise Refused('loadout')
                loadout = p.entries[i - same].loadout
            else:
                loadout = loadout_read(r)
        p.entries.append(Entry(eid, macro, conn, pred, pred_conn, t, flags, loadout))
    if r.at != len(r.b):
        raise Refused('length')
    return p


# ---- The transport's numbers (ui_build: the long stream; ui_replay: the section) ----

LONG_CHECK = 12          # the first part's length and hash
BATCH_HEAD = 2           # UIBUILD_HEAD: version, record count
RECORD_HEAD = 7          # UIBUILD_LONG_RECORD_HEAD: kind, id, flags, length u32
CLAIM_ARGS = 10          # the plan claim's other arguments (the station and the holomap): an estimate
PART_HEAD = 5            # UIBUILD_LONG_HEAD: seq, index u16, count u16
EVENT_FIT = 160          # UIREP_EVENT_FIT
SECTION = 236            # UIREP_SECTION_MAX: what a step's ui section holds when the other sections are small
SECTION_HEAD, EVENT_HEAD = 4, 2


def stream_bytes(record):
    return LONG_CHECK + BATCH_HEAD + RECORD_HEAD + CLAIM_ARGS + record


def parts_today(record):
    """One event of 160 bytes (155 data bytes) per step: the parts and the steps."""
    n = -(-stream_bytes(record) // (EVENT_FIT - PART_HEAD))
    return n, n


def steps_filled(record, section=SECTION):
    """Steps when a step's section is filled: events of at most 160 bytes, as many as the section holds."""
    left, steps = stream_bytes(record), 0
    while left > 0:
        room = section - SECTION_HEAD
        while left > 0 and room > EVENT_HEAD + PART_HEAD:
            data = min(left, EVENT_FIT - PART_HEAD, room - EVENT_HEAD - PART_HEAD)
            left -= data
            room -= EVENT_HEAD + PART_HEAD + data
        steps += 1
    return steps


# ---- Synthetic plans (deterministic) ----

MACROS = ('prod_gen_energycells_macro', 'prod_arg_foodrations_macro', 'prod_gen_refinedmetals_macro',
          'prod_gen_hullparts_macro', 'prod_gen_siliconwafers_macro', 'prod_arg_meat_macro', 'prod_arg_wheat_macro',
          'prod_gen_graphene_macro', 'prod_gen_antimattercells_macro', 'storage_arg_l_container_01_macro',
          'storage_par_l_liquid_01_macro', 'storage_arg_m_solid_01_macro', 'storage_arg_l_solid_01_macro',
          'hab_arg_l_01_macro', 'hab_arg_m_01_macro', 'struct_bor_cross_01_macro', 'struct_bor_straight_01_macro',
          'struct_bor_vertical_01_macro', 'struct_arg_cross_01_macro', 'struct_arg_base_01_macro',
          'dockarea_arg_m_station_01_macro', 'pier_arg_harbor_01_macro', 'buildmodule_gen_ships_m_macro')
DEFENCE = ('defence_arg_disc_01_macro', 'defence_arg_tube_01_macro')


def _defence_loadout(kind):
    turret = ('turret_arg_l_beam_01_mk1_macro', 'turret_arg_m_gatling_02_mk1_macro')[kind]
    macros = ((), tuple((turret, 'turret', slot, 0) for slot in range(6)), (), ())
    groups = (tuple(('turret_arg_m_plasma_01_mk1_macro', 'con_turret_l_%03d' % g, 'group_%02d' % g, 3, 0)
                    for g in range(4)),
              tuple(('shield_arg_l_standard_01_mk1_macro', 'con_shield_l_%03d' % g, 'group_%02d' % g, 2, 0)
                    for g in range(2)))
    return Loadout(macros, groups)


def f32(x):
    return struct.unpack('<I', struct.pack('<f', x))[0]


def synthetic_plan(n, seed=1, ids=False, id_base=3_100_000):
    """n modules: realistic macro and connection names, predecessors nearby, positions on a 50 m grid, 70 %
    unrotated, 25 % other axis rotations, 5 % at 45 degrees, a defence module about every 11th with turrets."""
    rng = random.Random(seed)
    p = Plan(base=0x4E4F504C414E3031, plot=(f32(-2000.0), 0, f32(-2000.0), f32(2000.0), f32(1000.0), f32(2000.0)),
             bookmark=0, seq_flag=0)
    for i in range(n):
        defence = i % 11 == 10
        macro = DEFENCE[i // 11 % 2] if defence else rng.choice(MACROS)
        if i == 0:
            pred, conn, pred_conn = NONE, None, None
        else:
            pred = max(0, i - 1 - rng.randrange(4))
            conn = 'connectionsnap%03d' % rng.randrange(1, 9)
            pred_conn = 'connectionsnap%03d' % rng.randrange(1, 9)
        t = [0] * 16
        for k in range(3):
            t[k] = f32(rng.randrange(-40, 41) * 50.0) if k != 1 or rng.random() < 0.3 else 0
        roll = rng.random()
        if roll < 0.7:
            rot = rotation_words(0)
        elif roll < 0.95:
            rot = rotation_words(rng.randrange(1, 24))
        else:
            c = f32(0.70710677)
            rot = (c, 0, f32(-0.70710677), 0, ONE, 0, c, 0, c)
        for k, word in zip(ROT_WORDS, rot):
            t[k] = word
        flags = F_LOADOUT if defence else 0
        p.entries.append(Entry(id_base + 7 * i + rng.randrange(3) if ids else 0, macro, conn, pred, pred_conn,
                               tuple(t), flags, _defence_loadout(i // 11 % 2) if defence else None))
    return p


def record_sizes(p):
    v1 = len(v1_write(p).b)
    v2 = len(v2_write(p).b)
    v2_inline = len(v2_write(p, share_loadouts=False).b)
    return v1, v2_inline, v2


def numbers(out=sys.stdout):
    rows = []
    for n in (1, 5, 20, 60, 129, 300):
        for ids in (False, True):
            p = synthetic_plan(n, ids=ids)
            v1, v2i, v2 = record_sizes(p)
            rows.append((n, 'reconfirm' if ids else 'first', v1, parts_today(v1)[0], v2i, parts_today(v2i)[0],
                         steps_filled(v2i), v2, parts_today(v2)[0], steps_filled(v2)))
    out.write('modules confirm   v1_bytes v1_steps | v2_bytes v2_steps v2_filled | v2+loadout_refs steps filled\n')
    for r in rows:
        out.write('%7d %-9s %8d %8d | %8d %8d %9d | %15d %5d %6d\n' % r)
    return rows


# ---- The fixed vectors the C and Rust tests check ----

def vector_plan():
    """Three entries: a new module at the origin, a known module rotated (code 9) after it, a known module at 45
    degrees with a loadout, then a fourth sharing that loadout."""
    l = Loadout(((), (('turret_x_macro', 'turret', 2, 0),), (), ()), ((), ()))
    rot45 = (f32(0.70710677), 0, f32(-0.70710677), 0, ONE, 0, f32(0.70710677), 0, f32(0.70710677))
    t0 = tuple([0] * 4 + [ONE, 0, 0, 0, 0, ONE, 0, 0, 0, 0, ONE, 0])
    t1 = list(t0)
    for k, word in zip(ROT_WORDS, rotation_words(9)):
        t1[k] = word
    t1[0], t1[2] = f32(250.0), f32(-100.0)
    t2 = list(t0)
    for k, word in zip(ROT_WORDS, rot45):
        t2[k] = word
    t2[1] = f32(50.0)
    return Plan(0x1122334455667788, (1, 2, 3, 4, 5, 6), 3, 1, [
        Entry(0, 'a_macro', None, NONE, None, t0, 1),
        Entry(1000, 'b_macro', 'snap1', 0, 'snap2', tuple(t1), 4),
        Entry(998, 'a_macro', 'snap1', 1, 'snap1', tuple(t2), F_LOADOUT, l),
        Entry(0, 'b_macro', 'snap2', 1, None, t0, F_LOADOUT | 2, l)])


VECTORS = {
    'varint_300': (300, 'ac02'),
    'varint_max': ((1 << 64) - 1, 'ffffffffffffffffff01'),
    'zigzag_minus2': ((-2) & ((1 << 64) - 1), 3),
}


def main(argv):
    if argv and argv[0] == 'vector':
        print(v2_write(vector_plan()).b.hex())
        print(v1_write(vector_plan()).b.hex())
        return 0
    numbers()
    p = synthetic_plan(129, ids=True)
    changed = synthetic_plan(129, ids=True)
    changed.entries[64] = Entry(0, 'prod_gen_hullparts_macro', 'connectionsnap002', 63, 'connectionsnap004',
                                changed.entries[64].transform)
    same_record = 1 + 8 + 24 + 8   # forecast: version, base, plot, the plan's hash
    entry = len(v2_write(Plan(0, (0,) * 6, 0, 0, changed.entries[:65])).b) - \
        len(v2_write(Plan(0, (0,) * 6, 0, 0, changed.entries[:64])).b)
    delta_record = same_record + 3 + entry   # + prefix, suffix and middle counts, the changed entry (its new names)
    print('re-confirm (same plan, forecast): %d bytes, %d step(s)' % (same_record, steps_filled(same_record)))
    print('one module changed (delta, forecast): %d bytes, %d step(s)' % (delta_record, steps_filled(delta_record)))
    return 0


if __name__ == '__main__':
    sys.exit(main(sys.argv[1:]))
