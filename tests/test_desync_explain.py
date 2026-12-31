"""tools/dev/desync_explain.py on synthetic logs shaped as the playtest game 134224's first split (its journal replay's rows)."""
from pathlib import Path
import sys
import tempfile
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / 'tools' / 'dev'))
import desync_explain  # noqa: E402

COMMON = [
    '[X4LAN] NATIVE_GATE SYNCVIEW_OUT first=4842 compared=4842 mismatches=1 diverged=false digests=1:aa,2:bb',
    '[X4LAN] NATIVE_GATE DIGEST_PARTS tick=4841 sample=11 pilot=22 identity=33 rid=44 navmesh=55 input=66 world=77 hash=88',
    '[X4LAN] NATIVE_GATE RUNTIME_IDS_CALLER tick=50 phase=play thread=moveworker route=shared count=1 frames=caab18 cue=PerformPath_Pod_Arrival key=29a7ee55',
]
PC1 = COMMON + [
    '[X4LAN] NATIVE_GATE DIGEST_PARTS tick=4842 sample=11 pilot=22 identity=33 rid=9cb8 navmesh=55 input=66 world=77 hash=eff2',
    '[X4LAN] NATIVE_GATE RUNTIME_IDS_ROW index=1 tick=4841 next=00000000001a9b82 count=1 first=0 last=0 threads=1/0/0 seq=0 sum=0 keys=29a7ee55:1',
    '[X4LAN] NATIVE_GATE RUNTIME_IDS_ROW index=2 tick=4842 next=00000000001a9ba6 count=0 first=0 last=0 threads=0/0/0 seq=0 sum=0 keys=',
    '[X4LAN] NATIVE_GATE CHARACTER_PLAY_ROW index=1 tick=4841 mode=sync ordinal=0 pair=0 character=0 motion=0 before=rr loaded=-- load_us=0 result=1 caller=0 seed=0 exit=0 draws=0 level=11 scope=0 from=0 npc=8010eb836266bcde',
    '[X4LAN] NATIVE_GATE BODY_CLOCK_ROW index=1 tick=4786 id=8010eb836266bcde ask=elapsed motion=00000030 value=0.0417 bits=3fa5555555558000',
    '[X4LAN] NATIVE_GATE BODY_CLOCK_ROW index=2 tick=4841 id=8010eb836266bcde ask=active motion=00000030 value=0',
    '[X4LAN] NATIVE_GATE DESYNC_RENDER first=4842 fps=240 eff_fps=144 x4_limit=0 pacing=front refresh=144 focused=1 background=30',
]
PC2 = COMMON + [
    '[X4LAN] NATIVE_GATE DIGEST_PARTS tick=4842 sample=11 pilot=22 identity=33 rid=f010 navmesh=55 input=66 world=77 hash=c7b7',
    '[X4LAN] NATIVE_GATE RUNTIME_IDS_ROW index=1 tick=4841 next=00000000001a9b7d count=0 first=0 last=0 threads=0/0/0 seq=0 sum=0 keys=',
    '[X4LAN] NATIVE_GATE RUNTIME_IDS_ROW index=2 tick=4842 next=00000000001a9ba6 count=1 first=0 last=0 threads=1/0/0 seq=0 sum=0 keys=29a7ee55:1',
    '[X4LAN] NATIVE_GATE CHARACTER_PLAY_ROW index=1 tick=4842 mode=sync ordinal=0 pair=0 character=0 motion=0 before=rr loaded=-- load_us=0 result=1 caller=0 seed=0 exit=0 draws=0 level=11 scope=0 from=0 npc=8010eb836266bcde',
    '[X4LAN] NATIVE_GATE BODY_CLOCK_ROW index=1 tick=4786 id=8010eb836266bcde ask=elapsed motion=b4000030 value=0.0417 bits=3fa5555560000000',
    '[X4LAN] NATIVE_GATE BODY_CLOCK_ROW index=2 tick=4841 id=8010eb836266bcde ask=active motion=b4000030 value=1',
    '[X4LAN] NATIVE_GATE DESYNC_RENDER first=4842 fps=240 eff_fps=30 x4_limit=0 pacing=front refresh=60 focused=0 background=30',
]


class ExplainTests(unittest.TestCase):
    def test_the_playtest_split_is_named(self):
        with tempfile.TemporaryDirectory() as d:
            for name, rows in (('pc1', PC1), ('pc2', PC2)):
                (Path(d) / name).mkdir()
                (Path(d) / name / 'engine-output.log').write_text('\n'.join(rows) + '\n', encoding='utf-8')
            text = desync_explain.explain(Path(d) / 'pc1', Path(d) / 'pc2')
        self.assertIn("the relay's first differing step: 4842", text)
        self.assertIn('first step with a differing digest in both logs: 4842; parts: rid', text)
        self.assertIn('step 4841: only PC 1 made PerformPath_Pod_Arrival x1', text)
        self.assertIn('8010eb836266bcde at 4841: PC 1 (4841, 1) PC 2 (4842, 1)', text)
        self.assertIn('4786 8010eb836266bcde motion 000030: PC 1 clock, PC 2 X4', text)   # the motion's own byte is left out
        self.assertIn('PC 2: 240 fps (effective 30), window in the background', text)
        self.assertIn("likely cause: person 8010eb836266bcde's animation (motion 000030) was answered by X4's own camera-dependent "
                      'control on PC 2 from step 4786', text)

    def bodies_of(self, second, second_step=60):
        """explain() of a ship parting in its motion at step 50, with one more ship; second: PC 2's words of the first one's shape."""
        com, part = '00000000' * 2 + '3f800000', '3f800000' + '0' * 40
        row = lambda key, com, raw: (f'BODY_PARTS key={key} id=51/1 rec=0 scene=A m=2 at={"0" * 24} rot={"0" * 32} mass=3a83126f shape=1/8 '
                                     f'com={com} parts=2 sum={abs(hash(raw)) % 10 ** 16:016d} {raw}')
        def rows(h, step, com, raw):
            return ['[X4LAN] NATIVE_GATE ' + r for r in (
                'SYNCVIEW_OUT first=50 compared=50 mismatches=1 diverged=false digests=1:aa,2:bb',
                f'DIGEST_PARTS tick=50 sample=11 motion={h} hash={h}', 'MOTION_STEP tick=50 hash=01 near=1 slice=0 spaces=1 rows=1 scope=near',
                f'MOTION_HASHES tick=50 i=0 1e46f:7a7d5:{h * 8}:1', f'DESYNC_BODIES first=50 tick={step}',
                row('000000000001e46f', com, raw), row('00000000000c2004', '0' * 24, part), 'BODY_PARTS_END scenes=1 moving=2 written=2')]
        with tempfile.TemporaryDirectory() as d:
            for name, lines in (('pc1', rows('11', 60, com, f'{part},{part}')), ('pc2', rows('22', second_step, *(second or (com, f'{part},{part}'))))):
                (Path(d) / name).mkdir()
                (Path(d) / name / 'engine-output.log').write_text('\n'.join(lines) + '\n', encoding='utf-8')
            return desync_explain.explain(Path(d) / 'pc1', Path(d) / 'pc2')

    def test_a_ship_whose_shape_is_another_is_the_cause(self):
        part = '3f800000' + '0' * 40
        text = self.bodies_of(('00000000' * 2 + '3f820c4a', f'{part},3f820c4a{"0" * 40}'))   # 1.016 m
        self.assertIn('moving bodies at step 60: 2 on both PCs, 0 on PC 1 only, 0 on PC 2 only; 1 of another shape:', text)
        self.assertIn("000000000001e46f body 0 (scene A): centre of mass, parts' places; centres of mass 0.016", text)
        self.assertIn('m apart; part 1', text)
        self.assertIn('likely cause: the shape of 000000000001e46f is another on the two PCs', text)

    def test_equal_shapes_name_no_body(self):
        text = self.bodies_of(None)
        self.assertIn('2 on both PCs, 0 on PC 1 only, 0 on PC 2 only; 0 of another shape:', text)
        self.assertNotIn('the shape of', text)

    def test_rows_of_different_steps_are_not_compared(self):
        text = self.bodies_of(('0' * 24, '0' * 48), second_step=90)
        self.assertIn('moving bodies: no step both PCs wrote', text)
        self.assertNotIn('the shape of', text)

    def test_hash_only_then_parts(self):
        # dr1/dr2's forced desync (native_gate_test_desync): the first step differs in the hash alone (the test's tag), the
        # parts a step later (the world change it signals on PC 2)
        rows = lambda rid, h1, h2: [
            '[X4LAN] NATIVE_GATE SYNCVIEW_OUT first=1500 compared=1525 mismatches=26 diverged=true digests=1:aa,2:bb',
            '[X4LAN] NATIVE_GATE DIGEST_PARTS tick=1500 sample=11 pilot=22 rid=44 hash=%s' % h1,
            '[X4LAN] NATIVE_GATE DIGEST_PARTS tick=1501 sample=11 pilot=22 rid=%s hash=%s' % (rid, h2)]
        with tempfile.TemporaryDirectory() as d:
            for name, lines in (('pc1', rows('44', 'a1', 'a2')), ('pc2', rows('45', 'b1', 'b2'))):
                (Path(d) / name).mkdir()
                (Path(d) / name / 'engine-output.log').write_text('\n'.join(lines) + '\n', encoding='utf-8')
            text = desync_explain.explain(Path(d) / 'pc1', Path(d) / 'pc2')
        self.assertIn('first step with a differing digest in both logs: 1500; parts: (the hash only)', text)
        self.assertIn('first step whose parts differ: 1501; parts: rid', text)
        self.assertIn('shared runtime IDs:', text)

    def test_same_work_later_on_the_other_pc(self):
        # shaped as the elevator take d7b (9 Dec): PC 2 started an NPC ship's default orders at 4322/4323, PC 1 the same
        # at 4324/4325; the rid part parted at 4323 and was equal again at 4352
        caller = '[X4LAN] NATIVE_GATE RUNTIME_IDS_CALLER tick=50 phase=play thread=moveworker route=shared count=1 frames=caab18 cue=%s key=%s'
        row = '[X4LAN] NATIVE_GATE RUNTIME_IDS_ROW index=%d tick=%d next=0 count=1 first=0 last=0 threads=1/0/0 seq=0 sum=0 keys=%s'
        parts = '[X4LAN] NATIVE_GATE DIGEST_PARTS tick=%d sample=11 rid=%s hash=%s'
        common = [caller % ('ai.order.restock.subordinates', 'c4c16ed3'), caller % ('ai.order.trade.routine', '151f638d'),
                  parts % (4322, '44', '01'), parts % (4352, '99', '02')]
        early = common + [row % (1, 4322, 'c4c16ed3:1'), row % (2, 4323, '151f638d:1'), parts % (4323, '55', 'a3')]
        late = common + [row % (1, 4324, 'c4c16ed3:1'), row % (2, 4325, '151f638d:1'), parts % (4323, '66', 'b3')]
        with tempfile.TemporaryDirectory() as d:
            for name, lines in (('pc1', late), ('pc2', early)):
                (Path(d) / name).mkdir()
                (Path(d) / name / 'engine-output.log').write_text('\n'.join(lines) + '\n', encoding='utf-8')
            text = desync_explain.explain(Path(d) / 'pc1', Path(d) / 'pc2')
        self.assertIn('first step with a differing digest in both logs: 4323; parts: rid', text)
        self.assertIn('step 4322: only PC 1 made -; only PC 2 made ai.order.restock.subordinates x1', text)
        self.assertIn('the same on PC 1 2 steps later: ai.order.restock.subordinates', text)
        self.assertIn('rid part equal again at step 4352', text)
        self.assertIn('likely cause: the same shared work ran on both PCs, on PC 1 2 step(s) later', text)
        self.assertNotIn('not on PC 1 within 60 steps', text)

    def test_one_sided_work_is_not_a_shift(self):
        caller = '[X4LAN] NATIVE_GATE RUNTIME_IDS_CALLER tick=50 phase=play thread=moveworker route=shared count=1 frames=caab18 cue=LastSpeak_Update key=0badf00d'
        lines = lambda keys, rid: [caller, f'[X4LAN] NATIVE_GATE RUNTIME_IDS_ROW index=1 tick=100 next=0 count=1 first=0 last=0 threads=1/0/0 seq=0 sum=0 keys={keys}',
                                   f'[X4LAN] NATIVE_GATE DIGEST_PARTS tick=100 sample=11 rid={rid} hash={rid}']
        with tempfile.TemporaryDirectory() as d:
            for name, rows in (('pc1', lines('0badf00d:2', '44')), ('pc2', lines('', '45'))):
                (Path(d) / name).mkdir()
                (Path(d) / name / 'engine-output.log').write_text('\n'.join(rows) + '\n', encoding='utf-8')
            text = desync_explain.explain(Path(d) / 'pc1', Path(d) / 'pc2')
        self.assertIn('not on PC 2 within 60 steps: LastSpeak_Update', text)
        self.assertIn('likely cause: not named by these rows', text)
    @staticmethod
    def motion_logs(d, pc1, pc2):
        for name, rows in (('pc1', pc1), ('pc2', pc2)):
            (Path(d) / name).mkdir()
            (Path(d) / name / 'engine-output.log').write_text('\n'.join(rows) + '\n', encoding='utf-8')
        return desync_explain.explain(Path(d) / 'pc1', Path(d) / 'pc2')

    @staticmethod
    def motion_pc(states, first=4321, last=4330, other='00000000000000ee'):
        """Emit two synthetic ships, one following the supplied positions and one stationary."""
        import struct
        rows = ['[X4LAN] NATIVE_GATE SYNCVIEW_OUT first=%d compared=%d mismatches=1 diverged=false digests=1:aa,2:bb' % (first, first)]
        h = lambda x: '%016x' % (round(x * 1000000) * 0x9e3779b1 & 0xffffffffffffffff)
        for t in range(first - 2, last + 1):
            x = states[t]
            motion = h(x)[:16] if t >= first else 'aaaa'
            rows.append('[X4LAN] NATIVE_GATE DIGEST_PARTS tick=%d sample=11 pilot=22 rid=44 motion=%s world=77 hash=%s' % (t, motion, motion))
            scope = 'all' if first - 1 <= t <= first + 1 else 'near'
            rows.append('[X4LAN] NATIVE_GATE MOTION_STEP tick=%d hash=%s near=2 slice=0 spaces=1 rows=2 scope=%s' % (t, h(x), scope))
            rows.append('[X4LAN] NATIVE_GATE MOTION_HASHES tick=%d i=0 101ab:201:%s:1 101bb:201:%s:1' % (t, h(x), other))
            if first - 1 <= t <= first + 2:
                words = struct.pack('<3f', x, 2.0, -1.0) + bytes(36) + struct.pack('<3f', x / 10, 0, 0) + bytes(12)
                rows.append('[X4LAN] NATIVE_GATE MOTION_SHIP tick=%d key=00000000000101ab space=0000000000000201 type=2b82440 '
                            'ctl=2c51158 flags=1 count=0 hash=%s w=%s' % (t, h(x), ''.join('%08x' % v for v in struct.unpack('<18I', words))))
        return rows

    def test_motion_ship_ahead_is_named_at_its_first_step(self):
        # The second client runs two steps ahead starting at tick 4321.
        pc1 = {t: 100.0 + max(0, t - 4320) * 0.5 for t in range(4300, 4340)}
        pc2 = {t: pc1[t + 2] if t >= 4321 else pc1[t] for t in range(4300, 4335)}
        with tempfile.TemporaryDirectory() as d:
            text = self.motion_logs(d, self.motion_pc(pc1), self.motion_pc(pc2))
        self.assertIn('first step with a differing digest in both logs: 4321; parts: motion', text)
        self.assertIn('motion: first step with a differing ship: 4321; 1 ship(s) or space(s) differ:', text)
        self.assertIn('ship M 00000000000101ab in space 201: position, velocity differs; position PC 1 (100.5, 2, -1) '
                      'PC 2 (101.5, 2, -1), 1 m apart', text)
        self.assertIn('ahead by 2 steps on PC 2 (PC 1 reaches the same state 2 steps later)', text)
        self.assertIn('likely cause: ship M 00000000000101ab (space 201) is 2 step(s) ahead on PC 2 from step 4321', text)

    def test_motion_that_parts_for_good_is_not_a_shift(self):
        pc1 = {t: 100.0 + max(0, t - 4320) * 0.5 for t in range(4300, 4340)}
        pc2 = {t: pc1[t] + (0.001 if t >= 4321 else 0) for t in range(4300, 4340)}
        with tempfile.TemporaryDirectory() as d:
            text = self.motion_logs(d, self.motion_pc(pc1), self.motion_pc(pc2))
        self.assertIn('ship M 00000000000101ab in space 201: position, velocity differs', text)
        self.assertNotIn('ahead by', text)
        self.assertIn('likely cause: ship M 00000000000101ab (space 201) parted in position, velocity at step 4321', text)

    def test_a_far_ship_shows_its_looks_before_and_behind(self):
        # A far ship is in one step of 64: alike at 4257, then PC 2's is ahead at 4321 and 4385 and beside its way at 4449.
        import struct

        def far(apart):
            rows = []
            for look, x, y in ((-64, 100.0, 2.0), (0, 132.0 + apart, 2.0), (64, 164.0 + apart, 2.0), (128, 196.0, 2.0 + apart)):
                h = '%016x' % (round(x * 1000 + y * 7) * 0x9e3779b1)
                words = struct.pack('<3f', x, y, -1.0) + bytes(36) + struct.pack('<3f', 10.0, 0, 0) + bytes(12)
                rows += ['[X4LAN] NATIVE_GATE MOTION_STEP tick=%d hash=%s near=0 slice=1 spaces=1 rows=1 scope=all' % (4321 + look, h),
                         '[X4LAN] NATIVE_GATE MOTION_HASHES tick=%d i=0 101cc:202:%s:2' % (4321 + look, h),
                         '[X4LAN] NATIVE_GATE MOTION_SHIP tick=%d key=00000000000101cc space=0000000000000202 type=2b82440 '
                         'ctl=2c51158 flags=2 count=0 hash=%s w=%s' % (4321 + look, h, ''.join('%08x' % v for v in struct.unpack('<18I', words)))]
                if not look:
                    rows.append('[X4LAN] NATIVE_GATE DIGEST_PARTS tick=4321 sample=11 pilot=22 rid=44 motion=%s world=77 hash=%s' % (h, h))
            return ['[X4LAN] NATIVE_GATE SYNCVIEW_OUT first=4321 compared=4321 mismatches=1 diverged=false digests=1:aa,2:bb'] + rows
        with tempfile.TemporaryDirectory() as d:
            text = self.motion_logs(d, far(0), far(1.25))
        self.assertIn('ship M 00000000000101cc in space 202: position differs', text)
        self.assertIn('-64 steps: alike; PC 1 at (100, 2, -1), 10 m/s, space 202, controller 2c51158', text)
        self.assertIn('+0 steps: 1.25 m apart: PC 2 +1.25 m along its flight (+0.125 s), 0 m across; PC 1 at (132, 2, -1)', text)
        self.assertIn('+64 steps: 1.25 m apart: PC 2 +1.25 m along its flight (+0.125 s), 0 m across; PC 1 at (164, 2, -1)', text)
        self.assertIn('+128 steps: 1.25 m apart: PC 2 +0 m along its flight (+0 s), 1.25 m across; PC 1 at (196, 2, -1)', text)
        self.assertIn('far from the players, parted in position at step 4321 or up to 63 steps before it', text)
        self.assertNotIn('ahead by', text)

    def test_a_docked_ship_names_its_bay_and_platform(self):
        # A docked motion row carries its bay key and the platform hash.
        pc1 = {t: 100.0 for t in range(4300, 4340)}

        def docked(rows, aux):
            out = []
            for r in rows:
                r = r.replace('101ab:201:', '101ab:301ab:').replace(':1 101bb', ':41 101bb')
                if 'MOTION_SHIP' in r:
                    r = r.replace('space=0000000000000201', 'space=00000000000301ab').replace('flags=1 ', 'flags=41 ')
                    r += ' aux=%016x' % aux
                out.append(r)
            return out
        import re
        rows1 = docked(self.motion_pc(pc1), 1)
        rows2 = []
        for r in docked(self.motion_pc(pc1), 2):   # PC 2's platform differs from 4321 on: its row hash too
            m = re.search(r'(MOTION_HASHES|DIGEST_PARTS) tick=(\d+) ', r)
            if m and int(m.group(2)) >= 4321:
                r = re.sub(r'101ab:301ab:[0-9a-f]{16}', '101ab:301ab:' + 'f' * 16, r)
                r = re.sub(r'motion=[0-9a-f]+ world=77 hash=[0-9a-f]+', 'motion=cccc world=77 hash=cccc', r)
            rows2.append(r)
        with tempfile.TemporaryDirectory() as d:
            text = self.motion_logs(d, rows1, rows2)
        self.assertIn('ship M 00000000000101ab docked in bay 301ab: ', text)
        self.assertIn("its bay's platform", text)

    def test_a_ship_on_one_pc_only(self):
        pc1 = {t: 100.0 for t in range(4300, 4340)}
        rows2 = [r.replace(' 101bb:201:00000000000000ee:1', '') if 'MOTION_HASHES tick=4321' in r else r for r in self.motion_pc(pc1)]
        import re
        rows2 = [re.sub(r'motion=[0-9a-f]+ world=77 hash=[0-9a-f]+', 'motion=bbbb world=77 hash=bbbb', r)
                 if 'DIGEST_PARTS tick=4321 ' in r else r for r in rows2]
        with tempfile.TemporaryDirectory() as d:
            text = self.motion_logs(d, self.motion_pc(pc1), rows2)
        self.assertIn('ship 00000000000101bb in space 201: in the rows of PC 1 only', text)



    def test_no_rows(self):
        with tempfile.TemporaryDirectory() as d:
            for name in ('pc1', 'pc2'):
                (Path(d) / name).mkdir()
                (Path(d) / name / 'engine-output.log').write_text('nothing\n', encoding='utf-8')
            text = desync_explain.explain(Path(d) / 'pc1', Path(d) / 'pc2')
        self.assertIn('not in these logs', text)
        self.assertIn('likely cause: not named by these rows', text)


if __name__ == '__main__':
    unittest.main()
