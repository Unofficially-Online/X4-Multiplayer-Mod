"""The probe's PHASES rows (native_gate_phase_summary; tools/dev/native_gate_probe.lua): the window maths of phase_row
and phases_tick's sampling and cadence, the report summary's timing.phases (src/lockstep/launcher/reportsummary.py)
and tools/dev/report_pace.py's reading of them. Synthetic: LuaJIT with a stand-in gate; made-up logs; no X4."""
import importlib.util
import json
import sys
import tempfile
import unittest
from pathlib import Path

from lupa.luajit21 import LuaRuntime

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / 'src'))
from lockstep.launcher import reportsummary  # noqa: E402

SOURCE = (ROOT / 'tools/dev/native_gate_probe.lua').read_text()
PHASES = SOURCE[SOURCE.index('local PHASE_SAMPLE='):SOURCE.index('-- Log rows (native_gate_log_rows:')]
spec = importlib.util.spec_from_file_location('report_pace', ROOT / 'tools/dev/report_pace.py')
report_pace = importlib.util.module_from_spec(spec)
spec.loader.exec_module(report_pace)

# A stand-in gate: every step adds fixed parts to FRAME_TIMING's sums; the clock moves 50 ms a step; 2 drawn frames a step.
PRELUDE = '''
cfg={native_gate_phase_summary=%s}
rows={}
ticklog={phase=0}
function ticklog.due(tick,every) return (tick-ticklog.phase)%%every==0 end
function ticklog.write(text) rows[#rows+1]=text end
probe=nil
steps=0;reads=0
local function sums()
 return string.format('frames=%%d wait_us=%%d frame_us=%%d outside_us=%%d sum_wait_us=%%d sum_frame_us=%%d sum_outside_us=%%d'..
  ' pre_us=900 created_us=0 join_us=0 sum_pre_us=%%d reads=0 pace_us=%%d sum_pace_us=%%d pace_slips=0 pace_slipped_us=0'..
  ' pace_rebases=0 sim_us=%%d checks_us=300 capture_us=500 sum_checks_us=%%d sum_capture_us=%%d hash_calls=0',
  steps,1000+steps%%2*2000,20000,8000,steps*2000,steps*20000,steps*8000,steps*900,4000,steps*4000,15000+steps,steps*300,
  steps*500)
end
gate={frame_timing=function() reads=reads+1;return sums() end,
 render_frames_status=function() return 'fps=240 eff_fps=240 steps='..steps..' rframes='..(2*steps)..' per_step_x100=300' end,
 render_split=function() return 'slot10_us=6000 sim_rest_us=9000 rframes=2 rframe_us=7000' end,
 qpc_us=function() return steps*50000 end}
'''


def lua_with(setting='true'):
    lua = LuaRuntime(unpack_returned_tuples=True)
    lua.execute(PRELUDE % setting + PHASES)
    return lua


def run(lua, ticks, probe_us=700):
    for tick in range(ticks + 1):
        lua.globals().steps = tick
        lua.globals().ticklog.phases_tick(tick, probe_us)


def fields(row):
    return dict(part.split('=', 1) for part in row.split())


class PhaseRowTests(unittest.TestCase):
    def test_the_row_of_a_window(self):
        lua = lua_with('true')
        run(lua, 3600)
        rows = lua.globals().rows
        self.assertEqual(len(rows), 2)                  # tick 0 opens the first window; ticks 1800 and 3600 write rows
        row = fields(rows[2].removeprefix('PHASES '))
        self.assertEqual(row['tick'], '3600')
        self.assertEqual(row['n'], '1800')
        self.assertEqual(row['sampled'], str(1800 // 16 + 1))   # ticks 1808..3600 (tick 1800's sample is the window before's)
        self.assertEqual(row['sps_x10'], '200')         # 1800 steps in 90 s
        self.assertEqual(row['fps_x10'], '600')         # 1800 steps + 3600 drawn frames in 90 s
        self.assertEqual(row['frame'], '20000/20000')   # exact means from the sums; maxima of the sampled steps
        self.assertEqual(row['outside'], '8000/8000')
        self.assertEqual(row['pace'], '4000/4000')
        self.assertEqual(row['wait'], '2000/1000')      # mean exact (1000 and 3000 alternate); the sampled even steps 1000
        self.assertEqual(row['slot10'], '6000/6000')    # sampled only
        self.assertEqual(row['sim'].split('/')[1], '18600')
        self.assertEqual(row['probe'], '700/700')       # every step's
        self.assertEqual(list(row)[:5], ['tick', 'n', 'sampled', 'sps_x10', 'fps_x10'])
        self.assertEqual(list(row)[5:], ['frame', 'sim', 'slot10', 'wait', 'pace', 'outside', 'pre', 'checks', 'capture',
                                          'probe'])

    def test_a_sample_every_sixteenth_step_and_two_reads_a_row(self):
        lua = lua_with('600')
        run(lua, 1200)
        self.assertEqual(len(lua.globals().rows), 2)
        self.assertEqual(lua.globals().reads, 1200 // 16 + 1 + 3)   # the samples and the snapshots at 0, 600, 1200

    def test_counters_that_went_back_write_no_row(self):
        lua = lua_with('true')
        a = lua.table_from({'frames': 100, 'wait': 10, 'frame': 10, 'outside': 10, 'pre': 10, 'pace': 10, 'checks': 10,
                            'capture': 10, 'us': 0})
        b = lua.table_from({'frames': 200, 'wait': 5, 'frame': 20, 'outside': 20, 'pre': 20, 'pace': 20, 'checks': 20,
                            'capture': 20, 'us': 1000000})
        empty, probe = lua.table_from({}), lua.table_from({'sum': 0, 'n': 0, 'max': 0})
        phase_row = lua.globals().ticklog.phase_row
        self.assertIsNone(phase_row(200, a, b, empty, probe))
        b.wait = 110
        row = fields(phase_row(200, a, b, empty, probe))
        self.assertEqual((row['n'], row['sps_x10'], row['fps_x10'], row['wait']), ('100', '1000', '-', '1/0'))
        self.assertNotIn('probe', row)                  # no step's probe time: no field
        self.assertIsNone(phase_row(200, a, a, empty, probe))   # no step in the window

    def test_the_cost_bracket_starts_off_and_switches(self):
        lua = LuaRuntime(unpack_returned_tuples=True)
        lua.execute((PRELUDE % 'true').replace('cfg={', 'cfg={native_gate_phase_summary_plan={ticks={1800,5400}},') + PHASES)
        run(lua, 9000)
        rows = [lua.globals().rows[i] for i in range(1, len(lua.globals().rows) + 1)]
        self.assertEqual([r for r in rows if r.startswith('PHASES_PLAN')],
                         ['PHASES_PLAN tick=1800 planned=1800 on=1', 'PHASES_PLAN tick=5400 planned=5400 on=0'])
        self.assertEqual([fields(r[7:])['tick'] for r in rows if r.startswith('PHASES ')], ['3600'])  # ON from 1800 (it opens the window) to 5400
        self.assertTrue(lua.globals().ticklog.phases_off)

    def test_the_setting_is_checked(self):
        for bad in ("'yes'", '10', '600.5'):
            with self.assertRaises(Exception):
                lua_with(bad)

    def test_the_probe_calls_it_only_when_set(self):
        self.assertIn(' if cfg.native_gate_phase_summary then ticklog.phases_tick(tick,probe_last_us) end', SOURCE)
        self.assertIn('cfg.native_gate_frame_timing or cfg.native_gate_phase_summary and not ticklog.phases_off or X4LAN_SYNCVIEW', SOURCE)


def phases_line(tick, sps=200):
    return (f'[X4LAN] NATIVE_GATE PHASES tick={tick} n=1800 sampled=113 sps_x10={sps} fps_x10=600 frame=20000/31000 '
            f'sim=15000/22000 wait=2000/9000 pace=4000/9000 outside=8000/12000 pre=900/900 probe=700/1500\n')


class SummaryPhasesTests(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.root = Path(self.tmp.name)

    def tearDown(self):
        self.tmp.cleanup()

    def log(self, ticks):
        path = self.root / 'engine-output.log'
        filler = '[X4LAN] NATIVE_GATE BODY_CLOCK_ROW tick=1 ' + 'x' * 300 + '\n'
        with open(path, 'w', newline='\n') as handle:
            for tick in ticks:
                handle.write(filler * 7 + phases_line(tick))
        return path

    def test_the_last_rows_of_the_whole_log(self):
        log = self.log(range(1800, 1800 * 41, 1800))
        rows = reportsummary.phases_rows(log, chunk=1000)    # rows cut by the chunk ends are read whole
        self.assertEqual(len(rows), reportsummary.PHASES_KEPT)
        self.assertEqual(rows[-1].split()[0], 'tick=72000')
        self.assertEqual(rows[0].split()[0], 'tick=19800')
        self.assertFalse(any(row.endswith('\r') or row.endswith('\n') for row in rows))
        self.assertEqual(reportsummary.phases_rows(log, tick=5400, chunk=777)[-1].split()[0], 'tick=5400')

    def test_timing_holds_them(self):
        log = self.log((1800, 3600))
        found = reportsummary.timing(None, log, None)
        self.assertEqual([row.split()[0] for row in found['phases']], ['tick=1800', 'tick=3600'])
        self.assertEqual(reportsummary.timing(None, self.log(()), None), {})

    def test_fractional_maximum_from_lua_in_both_report_paths(self):
        samples = [phases_line(300).replace('700/1500', '7240/1423198.125'),
                   phases_line(600).replace('700/1500', '7280/12000')]
        path = self.root / 'engine-output.log'
        path.write_text(''.join(samples))
        self.assertIn('probe=7.26/1423', '\n'.join(report_pace.engine_lines(path)))
        (self.root / 'files').mkdir()
        rows = [s.split('PHASES ')[1].strip() for s in samples]
        (self.root / 'files/summary.json').write_text(json.dumps({'slot': 1, 'players': 2,
                                                                 'timing': {'relay_pace': [], 'phases': rows}}))
        out = []
        report_pace.report(self.root, out=out.append)
        self.assertIn('probe=7.26/1423', '\n'.join(out))

    def test_invalid_times_do_not_contribute_to_the_mean_or_peak(self):
        bad = ('0/', '0/NaN', '0/inf', '0/1e9', '0/1.2.3', '0/100/2', '0//2000', '0/-3000.1', '0/+3000',
               '0/1000ms', '0.5/5000', '-1/28', '/0', '0/' + '9'*400, '0/10.', '0/.5', '0/²')
        rows = [{'probe': value} for value in bad]
        self.assertNotIn('probe=', report_pace.phase_table(rows)[0])
        self.assertIn('probe=1.00/4', report_pace.phase_table(rows + [{'probe': '1000/3999.7'}])[0])

    def test_report_pace_reads_the_summary(self):
        (self.root / 'files').mkdir()
        rows = [phases_line(t).split('PHASES ')[1].strip() for t in (1800, 3600)]
        (self.root / 'files/summary.json').write_text(json.dumps({'slot': 2, 'players': 3,
                                                                 'timing': {'relay_pace': [], 'phases': rows}}))
        out = []
        report_pace.report(self.root, out=out.append)
        text = '\n'.join(out)
        self.assertIn('slot 2 of 3, 0 pace rows, 2 phase rows', text)
        self.assertIn('frame=20.00/31', text)
        self.assertIn('steps a second 20.0..20.0, frames 60..60', text)


if __name__ == '__main__':
    unittest.main()
