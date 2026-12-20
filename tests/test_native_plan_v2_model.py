"""The station plan record's version 2 (tools/dev/plan_v2_model.py): byte-exact round trips against version 1 on
synthetic plans, the refusals, the fixed vectors the C and Rust tests share, and the numbers."""
import io
import re
import sys
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / 'tools' / 'dev'))

import plan_v2_model as m  # noqa: E402


class PlanV2Model(unittest.TestCase):
    def test_rotation_table(self):
        self.assertEqual(len(set(m.ROTATIONS)), 24)
        for code in range(24):
            r = m.ROTATIONS[code]
            rows = [r[0:3], r[3:6], r[6:9]]
            det = (rows[0][0] * (rows[1][1] * rows[2][2] - rows[1][2] * rows[2][1]) -
                   rows[0][1] * (rows[1][0] * rows[2][2] - rows[1][2] * rows[2][0]) +
                   rows[0][2] * (rows[1][0] * rows[2][1] - rows[1][1] * rows[2][0]))
            self.assertEqual(det, 1)
        # Codes the C and Rust tables must carry at the same places (row-major, -1/0/1).
        self.assertEqual(m.ROTATIONS[0], (1, 0, 0, 0, 1, 0, 0, 0, 1))
        self.assertEqual(m.ROTATIONS[3], (1, 0, 0, 0, -1, 0, 0, 0, -1))
        self.assertEqual(m.ROTATIONS[9], (0, 1, 0, -1, 0, 0, 0, 0, 1))
        self.assertEqual(m.ROTATIONS[23], (0, 0, -1, 0, -1, 0, -1, 0, 0))

    def test_varint_and_zigzag(self):
        for value, hexed in (m.VECTORS['varint_300'], m.VECTORS['varint_max']):
            w = m.Writer()
            w.varint(value)
            self.assertEqual(w.b.hex(), hexed)
            self.assertEqual(m.Reader(w.b).varint(), value)
        self.assertEqual(m.zigzag(m.VECTORS['zigzag_minus2'][0]), m.VECTORS['zigzag_minus2'][1])
        for d in (0, 1, 2, (1 << 64) - 1, 1 << 63, 12345):
            self.assertEqual(m.unzigzag(m.zigzag(d)), d)
        with self.assertRaises(m.Refused):
            m.Reader(bytes([0xff] * 9 + [2])).varint()       # above 2^64
        with self.assertRaises(m.Refused):
            m.Reader(bytes([0x80, 0x80, 0x80, 0x80, 0x10])).varint(0xFFFFFFFF)

    def assert_same_apply(self, p):
        """Both versions decode to the plan the apply gets, entry by entry (IDs, names, predecessors, the 16 raw
        transform words, flags, loadouts)."""
        one, two = m.plan_read(m.v1_write(p).b), m.plan_read(m.v2_write(p).b)
        self.assertEqual(one, p)
        self.assertEqual(two, p)
        self.assertEqual(m.plan_read(m.v2_write(p, share_loadouts=False).b), p)

    def test_round_trips(self):
        for n in (1, 5, 20, 60, 129, 300):
            for ids in (False, True):
                self.assert_same_apply(m.synthetic_plan(n, seed=n, ids=ids))
        self.assert_same_apply(m.vector_plan())

    def test_raw_words_kept(self):
        """Odd bit patterns stay raw: -0.0, NaN, a nearly-one rotation, a nonzero fourth column."""
        p = m.vector_plan()
        t = list(p.entries[0].transform)
        t[3], t[4], t[7], t[15], t[1] = 0x80000000, 0x3F7FFFFF, 0x7FC00000, 1, 0xFFFFFFFF
        p.entries[0].transform = tuple(t)
        self.assert_same_apply(p)

    def test_ids_wrap(self):
        p = m.vector_plan()
        p.entries[1].id, p.entries[2].id = (1 << 64) - 1, 1
        self.assert_same_apply(p)

    def test_refusals_alike(self):
        good = m.v2_write(m.vector_plan()).b
        self.assertEqual(m.plan_read(good), m.vector_plan())
        for why, b in (('plan_version', bytes([3]) + good[1:]),
                       ('short', good[:-1]),
                       ('length', good + b'\0')):
            with self.assertRaises(m.Refused) as c:
                m.plan_read(b)
            self.assertEqual(c.exception.args[0], why)
        # entry 1 (head 0x74: bookmark flag, ID, predecessor, rotation coded; ID 1000 = zigzag d00f): the reserved
        # head bit, a predecessor before the first entry, a rotation code past the table
        at = good.index(bytes([0x74, 0xd0, 0x0f]))
        for why, b in (('flags', good[:at] + b'\xf4' + good[at + 1:]),):
            with self.assertRaises(m.Refused) as c:
                m.plan_read(b)
            self.assertEqual(c.exception.args[0], why)
        p = m.vector_plan()
        p.entries[1].pred = 1                          # itself: v2 writes distance -1, refused as v1 refuses
        with self.assertRaises((m.Refused, AssertionError)):
            m.plan_read(m.v2_write(p).b)
        with self.assertRaises(m.Refused) as c:
            m.plan_read(m.v1_write(p).b)
        self.assertEqual(c.exception.args[0], 'order')
        code = good.index(bytes([0x09, 0x38]))         # entry 1's rotation code 9, then entry 2's head 0x38
        with self.assertRaises(m.Refused) as c:
            m.plan_read(good[:code] + b'\x18' + good[code + 1:])
        self.assertEqual(c.exception.args[0], 'transform')
        too_many = m.Plan(0, (0,) * 6, 0, 0, [m.Entry(0, 'x', None, m.NONE, None, (0,) * 16)] * 201)
        for write in (m.v1_write, m.v2_write):
            with self.assertRaises(m.Refused) as c:
                m.plan_read(write(too_many).b, entries_limit=200)
            self.assertEqual(c.exception.args[0], 'entries')
        bad = m.vector_plan()
        bad.entries[0].pred_conn = 'snap1'            # a predecessor's connection without a predecessor
        for write in (m.v1_write, m.v2_write):
            with self.assertRaises(m.Refused) as c:
                m.plan_read(write(bad).b)
            self.assertEqual(c.exception.args[0], 'order')

    def test_vector(self):
        """The fixed vector of the C and Rust tests (python tools/dev/plan_v2_model.py vector prints it)."""
        b = bytes(m.v2_write(m.vector_plan()).b)
        self.assertEqual(b[:1], b'\x02')
        self.assertEqual(len(b), 178)
        self.assertEqual(m.plan_read(b), m.vector_plan())
        self.assertEqual(len(m.v1_write(m.vector_plan()).b), 276)

    def test_engine_tables_and_vectors_are_the_models(self):
        """The C (capture.h, test_ui_construct.h) and Rust (plan_v2.rs) rotation tables and vectors are the model's."""
        root = Path(__file__).resolve().parents[1]
        menus = root / 'src/native/engine/presentation/ui/menus'
        capture = (menus / 'ui_construct/capture.h').read_text(encoding='utf-8')
        rust = (root / 'src/native/rust/engine/presentation/ui/menus/ui_construct/plan_v2.rs').read_text(
            encoding='utf-8')
        rows = lambda text, start, end: [tuple(int(v) for v in row.split(','))
                                         for row in re.findall(r'[{\[]\s*(-?\d(?:,\s*-?\d){8})\s*[}\]]',
                                                               text[text.index(start):text.index(end)])]
        self.assertEqual(rows(capture, 'uicons_rotations[', 'uicons_pos_words'), list(m.ROTATIONS))
        self.assertEqual(rows(rust, 'pub const ROTATIONS', 'pub trait Out'), list(m.ROTATIONS))
        hexes = lambda text, start: ''.join(re.findall(r'"([0-9a-f]+)"', text[text.index(start):].split(';')[0]))
        test = (menus / 'tests/test_ui_construct.h').read_text(encoding='utf-8')
        v2, v1 = bytes(m.v2_write(m.vector_plan()).b), bytes(m.v1_write(m.vector_plan()).b)
        self.assertEqual(hexes(test, 'tco_v2_hex[] ='), v2.hex())
        self.assertEqual(hexes(test, 'tco_v1_hex[] ='), v1.hex())
        self.assertEqual(hexes(rust, 'const VECTOR: &str'), v2.hex())

    def test_engine_refusal_bytes(self):
        """The single-byte changes and cut records of the C and Rust refusal tests are refused by the model too."""
        v2 = bytes(m.v2_write(m.vector_plan()).b)
        changed = lambda at, value: v2[:at] + bytes([value]) + v2[at + 1:]
        cases = [(changed(0, 3), 'plan_version'), (changed(36, 193), 'flags'), (changed(176, 24), 'transform'),
                 (changed(175, 128), 'transform'), (changed(99, 3), 'transform'), (changed(69, 1), 'order'),
                 (changed(173, 3), 'order'), (changed(177, 2), 'loadout'), (changed(177, 4), 'loadout'),
                 (v2[:-1], 'short'), (v2[:35] + bytes([129, 64]), 'entries'),
                 (v2[:33] + bytes([128, 128, 128, 128, 16]), 'varint'), (v2[:33] + bytes([255] * 9 + [2]), 'varint')]
        for record, why in cases:
            with self.assertRaises(m.Refused) as c:
                m.plan_read(record)
            self.assertEqual(c.exception.args[0], why, record.hex())

    def test_numbers(self):
        out = io.StringIO()
        rows = {(r[0], r[1]): r for r in m.numbers(out)}
        v1, steps1 = rows[(129, 'first')][2:4]
        v2, steps2, filled2 = rows[(129, 'first')][7:10]
        self.assertLess(v2 * 1.8, v1)                 # at least 1.8 times smaller with shared loadouts
        self.assertLess(filled2 * 2.5, steps1)        # and 2.5 times fewer steps with filled sections
        self.assertEqual(m.steps_filled(41), 1)
        self.assertEqual(m.parts_today(18290 - 31)[0], 118)   # the measured 129-module plan: 118 parts


if __name__ == '__main__':
    unittest.main()
