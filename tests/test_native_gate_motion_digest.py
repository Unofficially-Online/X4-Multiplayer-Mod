"""The motion part of the per-step digest on the probe's side (tools/dev/native_gate_probe.lua: ticklog.motion_part,
ticklog.motion_rows, frame's part 'motion' after 'rid'; diagnostics/motion_digest.h is the gate's side): with
native_gate_motion_digest (a session default) every step's declared state carries the gate's MOTION_1 part, the DIGEST_PARTS
row names it, the status row MOTION_DIGEST comes every 600 steps, a gate without the part refuses loudly, and at the first
desync the gate ring's rows go out behind a DESYNC_MOTION header (then each step until DESYNC.after).

LuaJIT under lupa with a stand-in gate: this proves the Lua paths, not the gate's walk (the C test does that)."""
from pathlib import Path
import re
import sys
import unittest

from lupa.luajit21 import LuaRuntime

sys.path.insert(0, str(Path(__file__).resolve().parent))
import test_native_gate_probe as probe_tests  # noqa: E402

SOURCE = probe_tests.SOURCE

GATE = '''
  local gate=package.loadlib('gate')();digests={};asked={}
  gate.motion_digest=function(tick) return string.format('MOTION_1:%016x:3:%d',tick*7,tick%64==0 and 5 or 0) end
  gate.motion_digest_status=function() return 'armed=1 us=9 max_us=40 avg_us=11' end
  gate.motion_digest_rows=function(a,b,c,d,e,f)
    asked[#asked+1]=table.concat({a,b,c,d,e,f},',')
    return 'MOTION_STEP tick='..b..' hash=01 near=1 slice=0 spaces=1 rows=1 scope=near\\nMOTION_HASHES tick='..b..' i=0 107007:107004:00000000000000aa:1\\n'
  end
  X4LAN_SHA256.digest=function(data) digests[#digests+1]=data;return string.rep('b',64) end
'''

# after GATE: the lane's call on top of it
GATE_BESIDE = """
  beside_gate=function(gate)
    local plain=gate.motion_digest
    handed={}
    gate.motion_digest=function(tick,beside)
      if beside==1 then handed[#handed+1]=tick;return 1 end
      return plain(tick)
    end
    gate.path_parallel_status=function(what) if what=='background' then return 'bg=on pchk_mode=2 pchk_parts=PARTS' end end
  end
"""


class MotionPartTests(unittest.TestCase):
    setUp = probe_tests.SnapshotProbeTests.setUp

    def run_ticks(self, last, config):
        self.lua.execute(config + GATE + 'if beside_gate then beside_gate(gate) end;state.boot_phase=3;state.issued=1;is_menu=false')
        self.lua.execute(SOURCE)
        self.lua.execute(f'for tick=1,{last} do state.issued=tick;update() end')
        return [line for call in self.lua.globals().logs.values() for line in call.split('\n')]

    def test_the_part_joins_every_step_after_rid_and_is_named(self):
        lines = self.run_ticks(600, 'X4LAN_CONFIG.native_gate_motion_digest=true;X4LAN_CONFIG.native_gate_digest_parts={1,5}\n')
        digests = [d for d in self.lua.globals().digests.values() if d.startswith('CLOCK_ONLY_1|')]
        self.assertEqual(len(digests), 600)
        for tick, d in enumerate(digests, 1):
            self.assertTrue(d.endswith('|MOTION_1:%016x:3:%d' % (tick * 7, 5 if tick % 64 == 0 else 0)), (tick, d))
        parts = [line for line in lines if 'DIGEST_PARTS tick=' in line]
        self.assertEqual(len(parts), 5)
        self.assertTrue(all(re.search(r' sample=[0-9a-f]{16} motion=[0-9a-f]{16} hash=', p) for p in parts), parts)
        self.assertTrue(any('MOTION_DIGEST tick=600 armed=1 us=9' in line for line in lines))
        self.assertFalse(any('MOTION_DIGEST tick=599' in line for line in lines))

    def test_the_part_beside_the_frame_thread_is_the_same_part(self):
        """X4MP_PIPE_CHECKS part 32 (ticklog.beside): handed over among the step's rows, taken at its own place."""
        for parts, handed in (('32', list(range(61, 101))), ('64', [])):
            self.setUp()
            self.run_ticks(100, 'X4LAN_CONFIG.native_gate_motion_digest=true\n' + GATE_BESIDE.replace('PARTS', parts))
            digests = [d for d in self.lua.globals().digests.values() if d.startswith('CLOCK_ONLY_1|')]
            self.assertEqual(len(digests), 100)
            for tick, d in enumerate(digests, 1):
                self.assertTrue(d.endswith('|MOTION_1:%016x:3:%d' % (tick * 7, 5 if tick % 64 == 0 else 0)), (tick, d))
            self.assertEqual(list(self.lua.globals().handed.values()), handed)

    def test_the_part_is_handed_over_behind_the_level_pass(self):
        """The latch of the view points moves levels, and X4 then drops the animations of docks, which the part reads (their
        arms): a part read beside it was one PC's own (24 Dec, step 358 of a two-player game: a desync that was none)."""
        views = """
          X4LAN_CONFIG.native_gate_motion_digest=true;X4LAN_CONFIG.native_gate_view_points='players'
          X4LAN_CONFIG.native_gate_region_pass='sync';X4LAN_CONFIG.native_gate_region_camera='view'
          order={}
        """
        latch = GATE_BESIDE.replace('PARTS', '32').replace('handed={}', """handed={}
    gate.view_points=function() return 1 end;gate.view_points_status=function() return 'armed=1' end
    gate.view_points_frame=function(tick) order[tick]=(order[tick] or '')..'latch ';return 1 end
    gate.region_pass=function() return 1 end;gate.region_pass_status=function() return 'armed=1' end
    gate.region_camera=function() return 1 end;gate.region_camera_status=function() return 'armed=1' end
    gate.region_camera_frame=function(tick) order[tick]=(order[tick] or '')..'camera ';return 1 end
""").replace('if beside==1 then handed', "order[tick]=(order[tick] or '')..(beside==1 and 'hand ' or 'take ');if beside==1 then handed")
        lines = self.run_ticks(70, views + latch)
        self.assertTrue(any('VIEW_POINTS_ARMED' in line for line in lines), lines[-5:])
        order = dict(self.lua.globals().order.items())
        self.assertEqual({t: order[t].split() for t in (60, 61, 70)},
                         {60: ['latch', 'camera', 'take'], 61: ['latch', 'camera', 'hand', 'take'],
                          70: ['latch', 'camera', 'hand', 'take']})

    def test_off_leaves_the_digest_as_it_was(self):
        self.run_ticks(3, 'X4LAN_CONFIG.native_gate_motion_digest=false\n')
        digests = [d for d in self.lua.globals().digests.values() if d.startswith('CLOCK_ONLY_1|') or d == 'CLOCK_ONLY_1']
        self.assertTrue(digests and not any('MOTION_1' in d for d in digests))

    def test_a_gate_without_the_part_refuses(self):
        self.lua.execute('X4LAN_CONFIG.native_gate_motion_digest=true\n' + GATE +
                         'gate.motion_digest=nil;state.boot_phase=3;state.issued=1;is_menu=false')
        self.lua.execute(SOURCE)
        self.lua.execute('state.issued=1;update()')
        lines = [line for call in self.lua.globals().logs.values() for line in call.split('\n')]
        self.assertTrue(any('motion digest refused' in line for line in lines), lines[-5:])

    def test_the_first_desync_writes_the_ring_then_each_step(self):
        self.run_ticks(40, 'X4LAN_CONFIG.native_gate_motion_digest=true;X4LAN_CONFIG.native_gate_desync_record=true\n')
        self.lua.execute('X4LAN_SYNCVIEW={out_first=37};X4LAN_STATUS_ROWS("desync")')
        asked = list(self.lua.globals().asked.values())
        self.assertEqual(asked, ['35,40,36,38,36,39'])     # steps first-2..now; all rows 36..38; raw 36..39
        lines = [line for call in self.lua.globals().logs.values() for line in call.split('\n')]
        self.assertTrue(any(line.endswith('DESYNC_MOTION first=37 from=35 to=40') for line in lines))
        self.assertTrue(any(line.endswith('MOTION_HASHES tick=40 i=0 107007:107004:00000000000000aa:1') for line in lines))
        self.lua.execute('for tick=41,43 do state.issued=tick;update() end')
        self.assertEqual(list(self.lua.globals().asked.values())[1:], ['41,41,36,38,36,39', '42,42,36,38,36,39', '43,43,36,38,36,39'])

    def test_the_row_of_the_ways_has_only_what_every_pc_counts_alike(self):
        rows = [line for line in self.run_ticks(120, """X4LAN_CONFIG.native_gate_spline_phase=true
          beside_gate=function(gate)
            gate.spline_phase=function() return 1 end
            gate.spline_calc_watch_status=function() return 'installed=1 us=5:6 obs=1:0 ways=3:a:b:c last=9:7:2>4/1:d:e:f' end
          end
        """) if 'SPLINE_WAYS' in line]
        self.assertEqual([row[row.index('SPLINE_WAYS'):] for row in rows],
                         [f'SPLINE_WAYS tick={tick} ways=3:a:b:c last=9:7:2>4/1:d:e:f' for tick in range(1, 121)])   # the stand-in's every step is one of status

    def test_the_bodies_are_written_at_the_same_steps_whenever_a_pc_hears(self):
        written = {}
        for heard in (10, 35):   # the stand-in game ends at step 120
            self.setUp()
            self.run_ticks(heard, 'X4LAN_CONFIG.native_gate_motion_digest=true;X4LAN_CONFIG.native_gate_desync_record=true\n'
                                  "BODY_ROWS=function() return 'BODY_PARTS key=01\\nBODY_PARTS_END scenes=1 moving=1 written=1\\n' end\n")
            self.lua.execute('package.loadlib("gate")().body_parts_rows=BODY_ROWS;X4LAN_SYNCVIEW={out_first=8};X4LAN_STATUS_ROWS("desync")')
            self.lua.execute(f'for tick={heard + 1},120 do state.issued=tick;update() end')
            lines = [line for call in self.lua.globals().logs.values() for line in call.split('\n')]
            written[heard] = [int(re.search(r'tick=(\d+)', line)[1]) for line in lines if 'DESYNC_BODIES' in line]
            self.assertEqual(sum('BODY_PARTS key=01' in line for line in lines), 3)
        self.assertEqual(written, {10: [30, 60, 90], 35: [60, 90, 120]})

    def test_a_far_ships_other_looks_go_out_whole(self):
        # The part holds a far ship in one step of 64: the look before the first differing step and the two behind it.
        self.run_ticks(110, 'X4LAN_CONFIG.native_gate_motion_digest=true;X4LAN_CONFIG.native_gate_desync_record=true\n')
        self.lua.execute('X4LAN_SYNCVIEW={out_first=100};X4LAN_STATUS_ROWS("desync")')
        self.assertEqual(list(self.lua.globals().asked.values()), ['36,36,36,36,36,36', '98,110,99,101,99,102'])
        self.lua.execute('for tick=111,240 do state.issued=tick;update() end')
        asked = list(self.lua.globals().asked.values())[2:]
        self.assertEqual([a for a in asked if not a.endswith(',99,101,99,102')], ['164,164,164,164,164,164', '228,228,228,228,228,228'])
        steps = [int(a.split(',')[0]) for a in asked]
        self.assertEqual(steps, list(range(111, 229)))      # each step once; the last look (100 + 128) ends the record

    def test_a_late_word_of_the_desync_still_shows_the_look_behind_it(self):
        self.run_ticks(180, 'X4LAN_CONFIG.native_gate_motion_digest=true;X4LAN_CONFIG.native_gate_desync_record=true\n')
        self.lua.execute('X4LAN_SYNCVIEW={out_first=100};X4LAN_STATUS_ROWS("desync")')
        self.assertEqual(list(self.lua.globals().asked.values()),
                         ['36,36,36,36,36,36', '98,163,99,101,99,102', '164,164,164,164,164,164', '165,180,99,101,99,102'])

    def test_a_word_too_late_for_the_look_before_says_so(self):
        for at, first, gone in ((400, 200, True), (400, 230, False), (40, 37, False)):   # 200 - 64 < 400 - 250; 37 - 64: no such step
            self.setUp()
            self.run_ticks(at, 'X4LAN_CONFIG.native_gate_motion_digest=true;X4LAN_CONFIG.native_gate_desync_record=true\n')
            self.lua.execute('X4LAN_SYNCVIEW={out_first=%d};X4LAN_STATUS_ROWS("desync")' % first)
            lines = [line for call in self.lua.globals().logs.values() for line in call.split('\n')]
            rows = [line for line in lines if 'DESYNC_LOOK_GONE' in line]
            self.assertEqual(len(rows), int(gone), (at, first, rows))
            if gone:
                self.assertTrue(rows[0].endswith('DESYNC_LOOK_GONE first=200 look=136 ring_from=150'), rows)

    def test_the_probe_still_loads_in_luajit(self):
        why = LuaRuntime().eval('function(s) local f, e = loadstring(s, "=native_gate_probe.lua") return e end')(SOURCE)
        self.assertIsNone(why)


if __name__ == '__main__':
    unittest.main()
