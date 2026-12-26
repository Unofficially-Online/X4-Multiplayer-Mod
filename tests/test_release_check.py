"""tools/dev/release_check.py and its script ops (rc_look, rc_accept, rc_activate, rc_drive in
native_gate_ui_replay_core.lua): the plans, the row readers, the performance comparison, the verdicts and the lock
rules, on synthetic logs and a mocked game (no X4). The checks themselves need X4 (X4LAN_GAMEDATA, a gate DLL)."""
import argparse
import importlib.util
import io
import json
import os
import sys
import tempfile
import time
import unittest
from contextlib import redirect_stdout
from unittest import mock
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
HAS_PSUTIL = importlib.util.find_spec('psutil') is not None   # the tool sees other processes only through it
spec = importlib.util.spec_from_file_location('release_check', ROOT / 'tools/dev/release_check.py')
rc = importlib.util.module_from_spec(spec)
spec.loader.exec_module(rc)


def write(folder, name, text):
    path = Path(folder) / name
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(text, encoding='latin-1')
    return path


def timing_log(sim, rframe, eye_per_tick, ticks=range(600, 1300, 60)):
    """A client log with FRAME_TIMING every 60 ticks and a status counter."""
    lines = ['[General] 0.00 start']
    for t in ticks:
        lines.append('[=ERROR=] %.2f [X4LAN] NATIVE_GATE FRAME_TIMING tick=%d frames=%d wait_us=100 frame_us=9000 outside_us=20000 '
                     'pre_us=500 sim_us=%d pace_us=300 probe_us=1500 slot10_us=1800 sim_rest_us=%d rframes=2 rframe_us=%d' %
                     (t / 30, t, t, sim, sim - 1800, rframe))
        lines.append('[X4LAN] NATIVE_GATE PILOT_INPUTS tick=%d eye=seat/%d/%d/0/0.000 scopes=%d' % (t, t * 2, t * eye_per_tick, t * 9))
        lines.append('[X4LAN] NATIVE_GATE MASS_TRAFFIC tick=%d total_wait_us=%d wait_us=40' % (t, t * 1500))
    return '\n'.join(lines) + '\n'


class Rows(unittest.TestCase):
    def test_fields_split_slashed_values(self):
        f = rc.fields('tick=60 eye=seat/52961/456680/0 hud_zone=1/5961/3 mode=sim')
        self.assertEqual(f['eye.1'], '52961')
        self.assertEqual(f['hud_zone.2'], '3')
        self.assertEqual(f['mode'], 'sim')
        self.assertNotIn('eye.0', f)          # 'seat' is no number

    def test_rows_carry_the_last_stamp(self):
        with tempfile.TemporaryDirectory() as d:
            log = write(d, 'c.log', '[=ERROR=] 12.50 [X4LAN] NATIVE_GATE RENDER_FRAMES tick=60 x=1\n[X4LAN] NATIVE_GATE STATE_END tick=60 e=0\n')
            self.assertEqual([(s, k) for s, k, _ in rc.rows(log)], [(12.5, 'RENDER_FRAMES'), (12.5, 'STATE_END')])

    def test_dll_specs(self):
        self.assertEqual(rc.parse_dll('C:/x/build-all10/x4lan_gate_64.dll@3fb2dc25'), (Path('C:/x/build-all10/x4lan_gate_64.dll'), '3fb2dc25'))
        self.assertEqual(rc.parse_dll('C:/x/x4lan_gate_64.dll'), (Path('C:/x/x4lan_gate_64.dll'), None))
        self.assertEqual(rc.parse_dll('C:/a@b/x.dll'), (Path('C:/a@b/x.dll'), None))

    def test_lua_literal(self):
        self.assertEqual(rc.lua([[1, 'rc_look'], [2, 'input', 'state', 13, 1, True, 0.5, "it's"]]),
                         "{{1,'rc_look'},{2,'input','state',13,1,true,0.5,'it\\'s'}}")


class Leave(unittest.TestCase):
    """The 'leave' check (5 Dec: the leaver's X4 ended with 574 after Exit to main menu, three runs of three on rc3)."""
    REPORT = ('running   ok   no X4 exited\n'
              "menu_2    ok   player 2's Escape: shown=OptionsMenu\n"
              "menu_up_2 ok   player 2's X4 at the start menu after Exit\n")

    def test_pass_only_with_every_row_ok(self):
        self.assertEqual(rc.leave_verdict(0, self.REPORT), 'PASS')
        failed = self.REPORT.replace('menu_up_2 ok ', 'menu_up_2 FAIL ')
        self.assertEqual(rc.leave_verdict(0, failed), 'FAIL')
        self.assertEqual(rc.leave_verdict(1, self.REPORT), 'FAIL')
        self.assertEqual(rc.leave_verdict(0, 'the overlay was not built'), 'FAIL')   # no report at all

    def test_in_all_and_its_own_command(self):
        text = (ROOT / 'tools/dev/release_check.py').read_text(encoding='utf-8')
        self.assertIn("for name in ('perf', 'missions', 'satellite', 'story', 'leave', 'render'):", text)
        self.assertIn("'leave': cmd_leave", text)
        with mock.patch.object(rc, 'cmd_leave', return_value=0) as leave:
            self.assertEqual(rc.main(['leave', '--gate-dll', 'x.dll']), 0)
        self.assertEqual(leave.call_args[0][0].gate_dll, 'x.dll')


class Plans(unittest.TestCase):
    def test_perf_plan_repeats_one_minute_of_flight(self):
        plan = rc.perf_plan(300 + 3 * 1800)
        self.assertEqual([e for e in plan if e[1] == 'travel_key'][:2], [[600, 'travel_key'], [1050, 'travel_key']])
        self.assertEqual(sum(1 for e in plan if e[1] == 'aim_fire' and e[2] == 1), 3)
        every = [e for e in plan if e[1] == 'every']
        self.assertEqual(every[0][2:4], [2, 1500])
        self.assertTrue(all(e[0] < 300 + 3 * 1800 for e in plan))

    def test_plans_only_for_the_played_slots(self):
        self.assertEqual(rc.plans_for(3, ['x'], [2]), [[], ['x'], []])
        self.assertEqual(rc.plans_for(2, ['x']), [['x'], ['x']])

    def test_missions_plan_looks_before_and_after_shift_a(self):
        plan = rc.missions_plan(25000)
        looks = [e[0] for e in plan if e[1] == 'rc_look']
        key = [e[0] for e in plan if e[1] == 'input_local' and e[3] == rc.AUTOPILOT_KEY]
        self.assertTrue(looks[0] < key[0] < looks[1])
        self.assertIn([400, 'rc_mm', 'open'], plan)
        # the autopilot's state every 3 ticks from the key to the look after it (X4 may end it at once: its arrival)
        every = [e for e in plan if e[1] == 'every' and e[4] == [['rc_state']]]
        self.assertEqual(len(every), 1)
        self.assertTrue(key[0] < every[0][0] and every[0][2] == 3 and every[0][3] < looks[1])

    def test_a_solo_client_takes_its_locks_first_profile(self):
        firsts = {'x4-a': 45855, 'x4-b': 45857, 'x4-c': 45850, 'x4-d': 45853}
        for lock, profile in firsts.items():
            for slot in range(1, 9):
                self.assertEqual(rc.profile_of(rc.solo_first_profile(lock, slot), slot), profile)
        self.assertEqual([rc.profile_of(rc.CLIENTS_FIRST, k) for k in (1, 2, 3)], [45855, 45856, 45857])
        self.assertEqual(rc.lock_profiles(['x4-a', 'x4-b', 'x4-c']), {45855, 45856, 45857, 45858, 45850, 45851})

    def test_play_refuses_profiles_outside_the_held_slots_and_touches_nothing(self):
        """5 Dec, friendsaves p4a: this test called play() on the checkout itself while a plain x4ls play of that checkout
        ran; play_once cleared the 'stale' state before refusing the profiles and stopped that session (both X4 exited
        with code 15). Now the refusal comes first, on a tree of its own, and a live session recorded there survives it."""
        import subprocess
        with tempfile.TemporaryDirectory() as d:
            tree = Path(d) / 'tree-refused'
            state = tree / '.local/x4ls/session.json'
            state.parent.mkdir(parents=True)
            client = subprocess.Popen([sys.executable, '-c', 'import time; time.sleep(60)', str(tree / 'lanes/c1')])
            try:
                state.write_text(json.dumps({'views': [str(tree / 'lanes/c1')], 'pids': [client.pid], 'relay_pid': None}))
                with self.assertRaises(RuntimeError):         # client 1 at index 0 is 45850: not x4-a's or x4-b's
                    rc.play(tree, 'o', 's', rc.Lane(), 'x', 0, solo=1, log=lambda s: None)
                self.assertIsNone(client.poll())
                self.assertTrue(state.exists())
            finally:
                client.kill()
                client.wait(10)


class Perf(unittest.TestCase):
    def test_profile_means_rates_and_relay_pace(self):
        with tempfile.TemporaryDirectory() as d:
            log = write(d, 'client2/x4ls-c2.log', timing_log(20000, 3000, 70))
            write(d, 'native-inputs.jsonl', ''.join('{"tick":%d,"released_at":%.3f,"rows":{}}\n' % (t, 1000 + t / 25.0) for t in range(0, 1300, 10)))
            p = rc.perf_profile(log, d)
            self.assertAlmostEqual(p['tick_us'], 20500)
            self.assertAlmostEqual(p['frame_us'], 3000)
            self.assertAlmostEqual(p['tps'], 25.0, places=3)
            self.assertAlmostEqual(p['rates']['PILOT_INPUTS.eye.2'], 70)
            self.assertAlmostEqual(p['rates']['MASS_TRAFFIC.total_wait_us'], 1500)      # a cumulative time: us per tick
            self.assertAlmostEqual(p['timing']['MASS_TRAFFIC.wait_us'], 40)
            self.assertAlmostEqual(p['timing']['FRAME_TIMING.slot10_us'], 1800)

    def test_verdict_fails_beyond_ten_percent_and_names_the_differences(self):
        with tempfile.TemporaryDirectory() as d:
            base = rc.perf_profile(write(d, 'b.log', timing_log(20000, 3000, 10)))
            same = rc.perf_profile(write(d, 's.log', timing_log(21000, 3100, 10)))
            slow = rc.perf_profile(write(d, 'c.log', timing_log(24000, 3000, 70)))
            lines, failed = rc.perf_verdict('x', base, same)
            self.assertEqual(failed, 0)
            lines, failed = rc.perf_verdict('x', base, slow)
            self.assertEqual(failed, 1)
            text = '\n'.join(lines)
            self.assertIn('FRAME_TIMING.sim_us', text)
            self.assertIn('PILOT_INPUTS.eye.2', text)          # 10 -> 70 poses per tick
            times, activity = rc.differences(base, slow)
            self.assertIn('FRAME_TIMING.sim_us', [e[0] for e in times[:2]])

    def test_report_groups_runs_by_name(self):
        with tempfile.TemporaryDirectory() as d:
            for name, sim in (('a', 20000), ('b', 20400), ('c', 30000), ('e', 21000)):
                write(d, '%s/client1/engine-output.log' % name, timing_log(sim, 3000, 10))
            self.assertEqual(list(rc.client_logs(Path(d) / 'a')), [1])
            out = io.StringIO()
            with redirect_stdout(out):
                code = rc.main(['report', 'perf', 'candidate=%s/c' % d, 'candidate=%s/e' % d, 'rk9=%s/a' % d, 'rk9=%s/b' % d,
                                'without-own_throttle=%s/a' % d])
            text = out.getvalue()
            self.assertEqual(code, 1, text)                     # (30000+21000)/2 against (20000+20400)/2: 26% slower
            self.assertIn('FAIL  client 1: candidate vs rk9', text)
            self.assertIn('own_throttle', text)                 # the ablation's difference is that module's cost

    def test_module_costs_are_set_against_the_run_to_run_spread(self):
        def p(tick, frame):
            return {'tick_us': tick, 'frame_us': frame, 'timing': {}, 'rates': {}, 'log': 'x', 'samples': 1, 'ticks': 1}
        self.assertIsNone(rc.run_noise({('candidate', 1): [p(100, 10)]}, 1))
        profiles = {('candidate', 1): [p(30000, 1500), p(32000, 1560)], ('baseline', 1): [p(31000, 1550)],
                    ('without-own_throttle', 1): [p(32500, 1540)]}
        self.assertEqual(rc.run_noise(profiles, 1), (2, 2000, 60))
        out = io.StringIO()
        with redirect_stdout(out):
            rc.perf_summary(profiles, [('candidate', '', '', ()), ('baseline', '', '', ()), ('without-own_throttle', '', '', ())], [1])
        self.assertIn('run-to-run spread of one build: 2000 us per tick, 60 us per frame', out.getvalue())
        self.assertIn('own_throttle', out.getvalue())
        self.assertIn('(within the noise)', out.getvalue())

    def test_shown_frames_from_the_display_rows(self):
        # the step's own frame plus RENDER_DISPLAY's render-only and midstep frames, at the relay's tick rate
        with tempfile.TemporaryDirectory() as d:
            lines = [timing_log(20000, 3000, 10)]
            for t in range(600, 1300, 60):
                lines.append('[X4LAN] NATIVE_GATE RENDER_DISPLAY tick=%d render_frames=%d swapped=%d\n' % (t, t, t * 20))
                lines.append('[X4LAN] NATIVE_GATE RENDER_FRAMES tick=%d rframes=%d steps=%d\n' % (t, t // 4, t))
            log = write(d, 'client1/x4ls-c1.log', ''.join(lines))
            write(d, 'native-inputs.jsonl', ''.join('{"tick":%d,"released_at":%.3f,"rows":{}}\n' % (t, 1000 + t / 25.0) for t in range(0, 1300, 10)))
            p = rc.perf_profile(log, d)
            self.assertAlmostEqual(p['frames_per_tick'], 2.0)                 # one midstep or render-only frame a tick
            self.assertAlmostEqual(p['shown_us'], 1e6 / (25.0 * 2.0), places=1)
            self.assertAlmostEqual(p['rframes_n'], 0.25 * (1260 - 600), places=3)
            kept = {'rates': p['rates'], 'ticks': list(p['ticks']), 'tps': p['tps']}   # a profile kept from before these figures
            self.assertAlmostEqual(rc.shown_figures(kept)['shown_us'], p['shown_us'])
            self.assertIsNone(rc.shown_figures({'rates': {}, 'ticks': None, 'tps': None})['shown_us'])

    def test_shown_frames_with_no_extra_frame(self):
        # a run that never draws a frame besides the step's own (the midstep skipped as behind in every step): the
        # counter stays flat, perf_profile keeps it as a level, and that is 1 frame per tick, not an unknown
        with tempfile.TemporaryDirectory() as d:
            lines = [timing_log(40000, 3000, 10)]
            for t in range(600, 1300, 60):
                lines.append('[X4LAN] NATIVE_GATE RENDER_DISPLAY tick=%d render_frames=3 swapped=%d\n' % (t, t * 20))
            log = write(d, 'client1/x4ls-c1.log', ''.join(lines))
            write(d, 'native-inputs.jsonl', ''.join('{"tick":%d,"released_at":%.3f,"rows":{}}\n' % (t, 1000 + t / 24.0) for t in range(0, 1300, 10)))
            p = rc.perf_profile(log, d)
            self.assertNotIn('RENDER_DISPLAY.render_frames', p['rates'])
            self.assertAlmostEqual(p['frames_per_tick'], 1.0)
            self.assertAlmostEqual(p['shown_us'], 1e6 / 24.0, places=0)
            kept = json.loads(json.dumps({'rates': p['rates'], 'timing': p['timing'], 'ticks': list(p['ticks']), 'tps': p['tps']}))
            self.assertAlmostEqual(rc.shown_figures(kept)['frames_per_tick'], 1.0)    # a kept profile (report perf)
            self.assertIsNone(rc.shown_figures({'rates': {}, 'timing': {}, 'ticks': [600, 1200], 'tps': 24.0})['frames_per_tick'])

    def test_render_only_frames_decide_only_when_comparable(self):
        def p(frame, n, shown, tick=30000, tps=29.0):
            return {'tick_us': tick, 'frame_us': frame, 'rframes_n': n, 'shown_us': shown, 'tps': tps, 'timing': {}, 'rates': {}}
        base = p(1600, 2500, 28000)
        # a midstep build: few render-only frames left, a slow mean of them, more frames shown: no failure
        lines, failed = rc.perf_verdict('x', base, p(3100, 50, 17500))
        self.assertEqual(failed, 0, lines)
        self.assertIn('not comparable', next(l for l in lines if l.strip().startswith('frame_us')))
        lines, failed = rc.perf_verdict('x', base, p(1900, 1200, 17000))   # 1,200 against 2,500: another sample, not compared
        self.assertEqual(failed, 0, lines)
        # about as many render-only frames: the per-frame figure decides as before
        lines, failed = rc.perf_verdict('x', base, p(1800, 2000, 28500))
        self.assertEqual(failed, 1, lines)
        self.assertIn('FAIL', next(l for l in lines if l.strip().startswith('frame_us')))
        # fewer frames shown (longer between them by more than 10%): a failure whatever the render-only frames say
        lines, failed = rc.perf_verdict('x', base, p(1600, 2500, 31500))
        self.assertEqual(failed, 1, lines)
        self.assertIn('FAIL', next(l for l in lines if l.strip().startswith('shown_us')))
        self.assertTrue(rc.rframes_comparable(None, 40))                  # an older profile without the count: as before

    def test_each_measure_against_its_judging_baseline(self):
        # rk22: the game's speed against rk20 (no midstep), the frames on screen against rk21 (the first with it)
        self.assertEqual(rc.baseline_name('rk20=C:/x/build-rel20/x4lan_gate_64.dll@f370035a'),
                         ('rk20', 'C:/x/build-rel20/x4lan_gate_64.dll@f370035a'))
        self.assertEqual(rc.baseline_name('C:/x/x4lan_gate_64.dll@f370035a'), (None, 'C:/x/x4lan_gate_64.dll@f370035a'))
        args = argparse.Namespace(rule='rk22', judge=['frame_us=rk21'])
        judge = rc.judge_map(args)
        self.assertEqual(judge['tps'], {'rk20'})
        self.assertEqual(judge['shown_us'], {'rk21'})
        self.assertEqual(judge['frame_us'], {'rk21'})
        self.assertIsNone(rc.judge_map(argparse.Namespace(rule=None, judge=[])))
        with self.assertRaises(SystemExit):
            rc.judge_map(argparse.Namespace(rule=None, judge=['fps=rk21']))

        def p(tick, tps, cpu, shown):
            return {'tick_us': tick, 'frame_us': None, 'tps': tps, 'cpu_us': cpu, 'shown_us': shown, 'timing': {}, 'rates': {},
                    'log': 'x', 'samples': 1, 'ticks': 1}
        cand = p(31500, 29.8, 40500, 19600)
        rk21, rk20 = p(32000, 29.3, 42500, 16200), p(31450, 29.7, 40250, 23700)
        # against rk21 the frames on screen decide (21% longer between frames: a failure), its speed only reported
        lines, failed = rc.perf_verdict('rk21', rk21, cand, judged={'frame_us', 'shown_us'})
        self.assertEqual(failed, 1, lines)
        self.assertIn('info', next(l for l in lines if l.strip().startswith('tps')))
        # against rk20 the speed decides, the frames are only reported
        lines, failed = rc.perf_verdict('rk20', rk20, cand, judged={'tick_us', 'frame_us', 'tps', 'cpu_us'})
        self.assertEqual(failed, 0, lines)
        self.assertIn('info', next(l for l in lines if l.strip().startswith('shown_us')))
        out = io.StringIO()
        with redirect_stdout(out):
            code = rc.perf_summary({('candidate', 1): [cand], ('rk21', 1): [rk21], ('rk20', 1): [rk20]},
                                   [('candidate', '', '', ()), ('rk21', '', '', ()), ('rk20', '', '', ())], [1], judge=judge)
        self.assertEqual(code, 1, out.getvalue())
        self.assertIn('FAIL  client 1: candidate vs rk21', out.getvalue())
        self.assertIn('PASS  client 1: candidate vs rk20', out.getvalue())
        with redirect_stdout(io.StringIO()):            # a judging baseline that did not run: no verdict without it
            code = rc.perf_summary({('candidate', 1): [cand], ('rk20', 1): [rk20]}, [('candidate', '', '', ()), ('rk20', '', '', ())],
                                   [1], judge=judge)
        self.assertEqual(code, 1)

    def test_shown_frames_against_a_baseline_only_where_it_kept_the_pace(self):
        # rk22 (the coordinator, 28 Nov): where rk21 ran below 95% of the tick rate its midstep gave its frames up by design
        # (game speed before extra frames): there the shown frames are reported and the speed against rk20 decides alone
        args = argparse.Namespace(rule='rk22', judge=[])
        judge, pace = rc.judge_map(args), rc.pace_map(args)
        self.assertEqual(pace, {'shown_us': 95})
        self.assertIsNone(rc.pace_map(argparse.Namespace(rule=None, judge=[])))

        def p(tps, shown, hz=30):
            return {'tick_us': 34000, 'frame_us': None, 'tps': tps, 'cpu_us': 42000, 'shown_us': shown, 'tick_hz': hz,
                    'timing': {}, 'rates': {}, 'log': 'x', 'samples': 1, 'ticks': 1}
        cand, rk20 = p(28.4, 23200), p(28.2, 30200)
        variants = [('candidate', '', '', ()), ('rk21', '', '', ()), ('rk20', '', '', ())]
        for rk21_tps, hz, code, verdict in ((27.7, 30, 0, 'not judged: rk21 ran at 27.7 ticks/s, below 95% of the tick rate 30'),
                                            (28.5, 30, 1, 'FAIL'),            # at 95% exactly: the frames decide
                                            (27.7, None, 1, 'FAIL')):         # the tick rate unknown: judged as before
            out = io.StringIO()
            with redirect_stdout(out):
                got = rc.perf_summary({('candidate', 1): [cand], ('rk21', 1): [p(rk21_tps, 18100, hz)], ('rk20', 1): [rk20]},
                                      variants, [1], judge=judge, pace=pace)
            self.assertEqual(got, code, out.getvalue())
            row = next(l for l in out.getvalue().splitlines() if l.strip().startswith('shown_us') and '18100' in l)
            self.assertIn(verdict, row)
        # the pace condition only holds back what that baseline judges: against rk20 the shown frames stay information
        self.assertEqual(rc.paced_out(p(20.0, 1), pace, 'rk20'), {'shown_us': mock.ANY})
        lines, failed = rc.perf_verdict('rk20', rk20, cand, judged={'tick_us', 'tps', 'cpu_us'}, held={})
        self.assertIn('judged against another baseline', next(l for l in lines if l.strip().startswith('shown_us')))

    def test_the_tick_rate_of_a_run_from_its_overlay(self):
        with tempfile.TemporaryDirectory() as d:
            session = ('X4LAN_CONFIG.native_gate_test = true\nX4LAN_CONFIG.slot = "@X4LANE_SLOT@"\n'
                       'X4LAN_CONFIG.port = @X4LANE_PORT@\nX4LAN_CONFIG.token = "@X4LANE_TOKEN@"\n')      # a session overlay's lines
            for config, hz in (('X4LAN_CONFIG.native_gate_tick_hz = 20\n', 20), ('', 30)):       # '': the session default
                write(d, 'overlay/ui/config.lua.append', session + config)
                write(d, 'run/summary.json', json.dumps({'overlay': str(Path(d) / 'overlay')}))
                self.assertEqual(rc.run_tick_hz(Path(d) / 'run'), hz)
            self.assertIsNone(rc.run_tick_hz(Path(d) / 'nothing'))
            # a profile kept from before the field takes it in report perf; a kept profile's tick rate counts in the merge
            self.assertEqual(rc.merge_profiles([{'log': 'a', 'samples': 1, 'ticks': 1, 'tick_hz': 30, 'timing': {}, 'rates': {}},
                                                {'log': 'b', 'samples': 1, 'ticks': 1, 'tick_hz': 30, 'timing': {}, 'rates': {}}])['tick_hz'], 30)

    def test_a_perf_measurement_counts_only_without_other_x4(self):
        # the coordinator, 28 Nov: the rk22 solo runs had a pair and a third X4 of another tree beside them
        with tempfile.TemporaryDirectory() as d:
            rows = [{'t': 1, 'tick': 300, 'cpu': {'7': 1.0}, 'others': [11, 12, 13]},     # before the window: not counted
                    {'t': 2, 'tick': 700, 'cpu': {'7': 2.0}, 'others': []},
                    {'t': 3, 'tick': 900, 'cpu': {'7': 3.0}, 'others': [11]}]
            write(d, 'release-check-cpu.jsonl', ''.join(json.dumps(r) + '\n' for r in rows))
            self.assertEqual(rc.other_x4_seen(d, skip=600), 1)
            write(d, 'old/release-check-cpu.jsonl', json.dumps({'t': 1, 'tick': 700, 'cpu': {'7': 1.0}}) + '\n')
            self.assertIsNone(rc.other_x4_seen(Path(d) / 'old', skip=600))       # samples from before the field

        def p(others):
            return {'tick_us': 34000, 'frame_us': None, 'tps': 29.0, 'cpu_us': 42000, 'shown_us': 20000, 'other_x4': others,
                    'timing': {}, 'rates': {}, 'log': 'x', 'samples': 1, 'ticks': 1}
        variants = [('candidate', '', '', ()), ('baseline', '', '', ())]
        out = io.StringIO()
        with redirect_stdout(out):
            code = rc.perf_summary({('candidate', 1): [p(0)], ('baseline', 1): [p(2)]}, variants, [1])
        self.assertEqual(code, 2, out.getvalue())                 # does not count: a run that did not work
        self.assertIn('baseline client 1: up to 2', out.getvalue())
        with redirect_stdout(io.StringIO()):
            self.assertEqual(rc.perf_summary({('candidate', 1): [p(0)], ('baseline', 1): [p(2)]}, variants, [1], beside=True), 0)
            self.assertEqual(rc.perf_summary({('candidate', 1): [p(None)], ('baseline', 1): [p(0)]}, variants, [1]), 0)
        # before a run: it waits for other X4 to end, then refuses
        with mock.patch.object(rc, 'other_x4_now', return_value=[]):
            rc.wait_alone(log=lambda text: None, limit=0)
        with mock.patch.object(rc, 'other_x4_now', return_value=[(4242, 'X4.exe -profile x')]):
            with self.assertRaises(rc.NotAlone) as caught:
                rc.wait_alone(log=lambda text: None, limit=0)
        self.assertIn('pid 4242', str(caught.exception))
        seen = []
        with mock.patch.object(rc, 'other_x4_now', side_effect=[[(4242, 'X4.exe')], []]), mock.patch.object(rc.time, 'sleep'):
            rc.wait_alone(log=seen.append, limit=600)
        self.assertIn('waits for them', seen[0])

    def test_perf_plan_lua_replaces_the_flight_plan(self):
        # contrib/ferrite-parallel: --plan-lua gives every build of the run the same op lists (a battle) instead of the flight
        class Stop(Exception):
            pass
        seen = {}

        def capture(repo, dll, save, out, minutes, sets=(), **kw):
            seen['sets'] = list(sets)
            raise Stop()
        with tempfile.TemporaryDirectory() as d:
            plan = write(d, 'battle.lua', "{{{400,'hostile',1,'Raider'}},{{400,'hostile',1,'Raider'}}}\n")
            args = argparse.Namespace(set=['native_gate_path_parallel=2'], sample_ms=0, plan_lua=str(plan), session=None, solo=None,
                                      minutes=1, ablate='', with_keys='', save=str(Path(d) / 'c3.xml.gz'), tag='', recipe=None)
            with mock.patch.object(rc, 'Runner'), mock.patch.object(rc, 'build_list', return_value=[('candidate', 'g.dll', ROOT)]), \
                    mock.patch.object(rc, 'default_keys', return_value=set()), mock.patch.object(rc, 'file_sha', return_value='0' * 64), \
                    mock.patch.object(rc, 'continue_session', side_effect=capture):
                with self.assertRaises(Stop):
                    rc.cmd_perf(args)
        scripts = [s for s in seen['sets'] if s.startswith('native_gate_ui_replay_script=')]
        self.assertEqual(scripts, ["native_gate_ui_replay_script={{{400,'hostile',1,'Raider'}},{{400,'hostile',1,'Raider'}}}"])
        self.assertIn('native_gate_path_parallel=2', seen['sets'])

    def test_the_perf_plan_turns_by_the_stock_yaw_range(self):
        # 29 Nov: the yaw used the range 0xd, which turns nothing (release_check hud: the ship kept its picture and HUD)
        plan = rc.perf_plan(3600)
        self.assertEqual(rc.YAW_AXIS, 1)
        self.assertIn([1200, 'every', 2, 1500, [['input', 'range', 1, 0.5]]], plan)
        self.assertIn([1502, 'input', 'range', 1, 0.0], plan)

    def test_missing_measures_are_not_failures(self):
        lines, failed = rc.perf_verdict('x', {'timing': {}, 'rates': {}}, {'timing': {}, 'rates': {}})
        self.assertEqual(failed, 0)
        self.assertTrue(all('n/a' in l for l in lines[:3]))


def look(slot, active, listed, all_=None, guidance='none', target='0', ap=0, menus='-'):
    """An rc_look answer: active (id, owner, name), listed [(id, owner, name)], all_ [(id, owner)]."""
    def part(items):
        return '%d[%s]' % (len(items), ','.join('%s/%s' % (i[0], i[1]) for i in items))
    all_ = all_ if all_ is not None else [(i, o) for i, o, _ in listed]
    own = [n for i, o, n in listed if o == str(slot)]
    return ('slot=%d active=%s/%s ap=%d guidance=%s target=%s distance=- step=1/6 listed=%s all=%s own=[%s] menus=%s objective=Fly' %
            (slot, active[0], active[1], ap, guidance, target, part(listed), part(all_), ','.join(own), menus))


def script_log(rows_):
    return ''.join('[X4LAN] UI_REPLAY_SCRIPT tick=%d op=%s ok=true result=%s%s\n' % (t, op, r, ' scope=1' if op != 'rc_accept' else '')
                   for t, op, r in rows_)


class MissionVerdicts(unittest.TestCase):
    def run_verdict(self, logs, offer=None, fresh=False):
        report = rc.Report('t')
        with tempfile.TemporaryDirectory() as d:
            paths = {k: write(d, 'c%d.log' % k, text) for k, text in logs.items()}
            rc.missions_verdict(report, paths, offer, fresh)
            rc.shift_a_verdict(report, paths)
        return report

    def test_own_missions_and_the_accepted_offer(self):
        p2 = script_log([
            (190, 'rc_look', look(2, ('11', '2', 'Cadet'), [('11', '2', 'Cadet')], [('11', '2'), ('7', '1')], guidance='55', target='55')),
            (330, 'rc_look', look(2, ('11', '2', 'Cadet'), [('11', '2', 'Cadet')], [('11', '2'), ('7', '1')], guidance='55', target='55', ap=1)),
            (440, 'rc_mm', 'opened'),
            (500, 'rc_look', look(2, ('11', '2', 'Cadet'), [('11', '2', 'Cadet')], guidance='55', target='55', menus='MapMenu:mission')),
            (1990, 'rc_offers', 'n=12 story=2[2/Defenders_of_Sol,1/Defenders_of_Sol] other=1'),
            (2000, 'rc_accept', 'accepted 90 plot/x terran Defenders_of_Sol'),
            (2300, 'rc_look', look(2, ('91', '2', 'Defenders_of_Sol'), [('11', '2', 'Cadet'), ('91', '2', 'Defenders_of_Sol')],
                                   guidance='60', target='60')),
        ])
        report = self.run_verdict({2: p2}, 'Defenders')
        text = report.text()
        self.assertEqual(report.failed, 0, text)
        self.assertIn('PASS  player 2: story offer "Defenders" accepted', text)
        self.assertIn('PASS  player 2: Shift+A after the continue', text)
        self.assertIn('offers of another player in its list', text)

    def test_the_world_count_follows_the_managers_row(self):
        rows_ = [(190, 'rc_look', look(2, ('11', '2', 'C'), [('11', '2', 'C')], [('11', '2'), ('7', '1')]))]
        state = '[X4LAN] NATIVE_GATE UI_MISSIONS_STATE tick=100 missions=%d offers=40 conversation=1.0 active=0\n'
        self.assertIn('PASS  player 2: world count = the manager', self.run_verdict({2: state % 2 + script_log(rows_)}).text())
        self.assertIn('FAIL  player 2: world count = the manager', self.run_verdict({2: state % 3 + script_log(rows_)}).text())

    def test_another_players_mission_on_this_client_fails(self):
        p1 = script_log([(190, 'rc_look', look(1, ('7', '1', 'Old'), [('7', '1', 'Old'), ('11', '2', 'Cadet')]))])
        report = self.run_verdict({1: p1})
        self.assertIn("FAIL  player 1: lists only its own missions", report.text())

    def test_a_mission_md_gave_but_the_list_hides_fails(self):
        p2 = script_log([(190, 'rc_look', look(2, ('0', '0', '-'), [], [('11', '2')]))])
        report = self.run_verdict({2: p2})
        self.assertIn('FAIL  player 2: lists every mission MD gave it', report.text())
        self.assertIn('FAIL  player 2: active mission is its own', report.text())

    def test_guidance_elsewhere_and_shift_a_that_does_nothing_fail(self):
        p2 = script_log([(190, 'rc_look', look(2, ('11', '2', 'C'), [('11', '2', 'C')], guidance='77', target='55')),
                         (330, 'rc_look', look(2, ('11', '2', 'C'), [('11', '2', 'C')], guidance='77', target='55', ap=0))])
        text = self.run_verdict({2: p2}).text()
        self.assertIn('FAIL  player 2: objective marker = its mission', text)
        self.assertIn('FAIL  player 2: Shift+A after the continue', text)
        self.assertIn('the autopilot is off', text)

    def test_an_autopilot_x4_ends_at_once_flew(self):
        # X4's own autopilot ends by itself within its approach (27 Nov: player 1, objective at 431 m, on for 15 ticks):
        # on at any rc_state row between the key and the look after it passes; never on fails.
        def p1(states):
            return script_log([(190, 'rc_look', look(1, ('7', '1', 'C'), [('7', '1', 'C')], target='55'))] +
                              [(241 + 3 * i, 'rc_state', 'ap=%d active=7 target=55 td=%d soft=0 sd=- in_range=false pos=1,2,3 group=1/1 primary=3' % (a, 431 - i))
                               for i, a in enumerate(states)] +
                              [(330, 'rc_look', look(1, ('7', '1', 'C'), [('7', '1', 'C')], target='55', ap=0))])
        text = self.run_verdict({1: p1([0, 1, 1, 1, 1, 1, 0, 0, 0])}).text()
        self.assertIn('PASS  player 1: Shift+A after the continue', text)
        self.assertIn('flew (on 15 ticks, then X4 ended it at 425 m: its arrival)', text)
        text = self.run_verdict({1: p1([0] * 9)}).text()
        self.assertIn('FAIL  player 1: Shift+A after the continue', text)
        self.assertIn('is off (in 9 rows after the key)', text)

    def test_no_guidance_mission_is_no_failure(self):
        p1 = script_log([(190, 'rc_look', look(1, ('7', '1', 'C'), [('7', '1', 'C')], guidance='none', target='55')),
                         (330, 'rc_look', look(1, ('7', '1', 'C'), [('7', '1', 'C')], guidance='none', target='55', ap=1))])
        text = self.run_verdict({1: p1}).text()
        self.assertIn('PASS  player 1: objective marker = its mission', text)
        self.assertIn('PASS  player 1: Shift+A after the continue', text)

    def test_an_offer_never_made_for_a_copy_fails(self):
        p2 = script_log([(190, 'rc_look', look(2, ('11', '2', 'C'), [('11', '2', 'C')]))])
        self.assertIn('FAIL  player 2: story offer "Defenders" accepted', self.run_verdict({2: p2}, 'Defenders').text())


class WeaponPanel(unittest.TestCase):
    def test_every_player_sees_its_active_group(self):
        row = ('[X4LAN] UI_REPLAY_SCRIPT tick=%d op=hud_weapons ok=true result=ship=5 stance=false groups=1/1 p1=%d/1/0/7/0 '
               'p2=%d/1/0/7/0 s1=0/0/0/0/0 scope=1' + chr(10))
        with tempfile.TemporaryDirectory() as d:
            logs = {1: write(d, 'c1.log', row % (180, 1, 1)), 2: write(d, 'c2.log', row % (180, 0, 0))}
            report = rc.Report('t')
            rc.weapons_verdict(report, logs)
            text = report.text()
            self.assertIn('PASS  player 1: weapon panel', text)
            self.assertIn('FAIL  player 2: weapon panel', text)
            self.assertIn('(player 1: 2 of 2)', text)
        self.assertTrue(rc.has_op(ROOT, 'rc_look'))
        self.assertFalse(rc.has_op(ROOT, 'no_such_op'))


class LeadMarkRange(unittest.TestCase):
    def test_in_range_near_out_far_as_player_one(self):
        def rows_(near, far, assist=('2', '2'), distances=None):
            text = ''.join('[X4LAN] UI_REPLAY_SCRIPT tick=%d op=aim_look ok=true result=assist=%s mouse=false target=77 in_range=%s scope=1%s'
                           % (t, a, r, chr(10)) for t, a, r in ((2360, assist[0], near), (2450, assist[1], far)))
            if distances:
                lines = text.splitlines(True)
                text = ''.join(line + '[X4LAN] UI_REPLAY_SCRIPT tick=%d op=rc_state ok=true result=ap=0 active=0 target=0 td=- soft=77 sd=%d '
                               'in_range=%s pos=1,2,3 group=1/1 primary=3 scope=1%s' % (t + 1, m, r, chr(10))
                               for line, t, m, r in zip(lines, (2360, 2450), distances, (near, far)))
            return text
        with tempfile.TemporaryDirectory() as d:
            logs = {1: write(d, 'c1.log', rows_('true', 'false', distances=(1003, 9998))), 2: write(d, 'c2.log', rows_('true', 'true')),
                    3: write(d, 'c3.log', rows_('true', 'false', ('2', '0'))), 4: write(d, 'c4.log', rows_('false', 'false', distances=(3488, 9901)))}
            report = rc.Report('t')
            rc.range_verdict(report, logs)
            text = report.text()
            self.assertIn('PASS  player 1: lead mark range', text)
            self.assertIn('(measured 1003 m and 9998 m)', text)
            self.assertIn('FAIL  player 2: lead mark range', text)       # in range at 10 km
            self.assertIn('FAIL  player 3: lead mark range', text)       # another assist state than player 1
            self.assertIn('FAIL  player 4: lead mark range', text)       # out of range "near": it was 3.5 km away
            self.assertIn('the near look was 3488 m away: the ship moved after its placement', text)
        plan = rc.range_plan(2, 3)
        self.assertEqual(plan[0], [2300 - rc.RANGE_STOP, 'input', 'action', rc.STOP_KEY, 0])   # every player at rest first
        self.assertEqual(rc.range_plan(3, 3)[0], plan[0])
        self.assertEqual(plan[1], [2600, 'goto_slot', 3, 1000])
        self.assertEqual(rc.range_plan(3, 3)[1][2], 1)
        self.assertIn([2661, 'rc_state'], plan)                        # the distance right after each look
        self.assertEqual(rc.range_plan(1, 1), [])


class SatelliteVerdicts(unittest.TestCase):
    def test_a_hosted_session_of_the_cadet_start(self):
        with tempfile.TemporaryDirectory() as d:
            folder = Path(d) / 'host-x4ep1_gamestart_terran1-2p-coop-0123abcd-n'
            story = {'gamestart': rc.CADET, 'plots': [{'id': 'story', 'copy': 'GS_Terran1_P2'}]}
            write(folder, 'session.json', json.dumps({'base_start': rc.CADET, 'players': 2, 'slots': {'2': story}}))
            write(folder, 'session-save.xml.gz', 'save')
            self.assertEqual(rc.hosted_session(folder, 2), folder)
            for data, why in (({'base_start': 'x4ep1_gamestart_discover', 'players': 2, 'slots': {'2': story}}, 'not of'),
                              ({'base_start': rc.CADET, 'players': 3, 'slots': {'2': story}}, 'not of'),
                              ({'base_start': rc.CADET, 'players': 2, 'slots': {'2': {'plots': []}}}, 'no cadet story')):
                write(folder, 'session.json', json.dumps(data))
                with self.assertRaises(SystemExit) as refused:
                    rc.hosted_session(folder, 2)
                self.assertIn(why, str(refused.exception))
            with self.assertRaises(SystemExit):
                rc.hosted_session(Path(d) / 'none', 2)

    def test_milestones_speech_and_sync(self):
        with tempfile.TemporaryDirectory() as d:
            c1 = ('[X4LAN] NATIVE_GATE MILESTONE reached name=terran_cadet-M1-slot1 due=3 save=900\n'
                  '[X4LAN] NATIVE_GATE MILESTONE reached name=terran_cadet-M1-slot2 due=3 save=990\n'
                  '[X4LAN] NATIVE_GATE SPEECH_START tick=500 speaker=1a owner=1 scope=1 muted=0 state=1\n'
                  '[X4LAN] NATIVE_GATE SPEECH_START tick=600 speaker=1b owner=2 scope=2 muted=1 state=1\n'
                  '[X4LAN] NATIVE_GATE WORLD_HASH tick=1800 objects=5 state=W:1800:5:aa\n')
            c2 = c1.replace('owner=1 scope=1 muted=0', 'owner=1 scope=1 muted=1').replace('owner=2 scope=2 muted=1', 'owner=2 scope=2 muted=0')
            logs = {1: write(d, 'client1/x4ls-c1.log', c1), 2: write(d, 'client2/x4ls-c2.log', c2)}
            write(d, 'desyncs.log', '')
            report = rc.Report('t')
            rc.satellite_verdict(report, logs, 2, d)
            self.assertEqual(report.failed, 0, report.text())
            # player 2's line heard on client 1 as well, and a third player without M1
            write(d, 'client1/x4ls-c1.log', c1.replace('owner=2 scope=2 muted=1', 'owner=2 scope=2 muted=0'))
            report = rc.Report('t')
            rc.satellite_verdict(report, logs, 3, d)
            text = report.text()
            self.assertIn('FAIL  player 2: its speech on its client only', text)
            self.assertIn('FAIL  player 3: cadet chapter 1 (M1)', text)

    def test_through_a_continue_player_1_keeps_its_own_active_mission(self):
        # satellite --continue-at (the user's hand test of 7 Dec): every continued run's CONTINUE_ACTIVE row, the same on
        # every client: player 1's own active mission (slot1=own), every slot 2..N's own one back, in sync.
        with tempfile.TemporaryDirectory() as d:
            row = ('[X4LAN] NATIVE_GATE CONTINUE_ACTIVE name=rcsat1a-t1500 tick=32 missions=2 slots=2:saved:746378:plot restored=1 '
                   'slot1=own repaired=-\n[X4LAN] NATIVE_GATE WORLD_HASH tick=1800 objects=5 state=W:1800:5:aa\n')
            logs = {1: write(d, 'client1/x4ls-c1.log', row), 2: write(d, 'client2/x4ls-c2.log', row)}
            write(d, 'desyncs.log', '')
            report = rc.Report('t')
            rc.continue_verdict(report, logs, d, 2)
            self.assertEqual(report.failed, 0, report.text())
            # player 2's mission repaired away from player 1 (a save of an older build): said, and failed; a third slot without one
            write(d, 'client1/x4ls-c1.log', row.replace('slot1=own repaired=-', 'slot1=slot2:746378:set repaired=1:b638a'))
            write(d, 'client2/x4ls-c2.log', row.replace('slot1=own repaired=-', 'slot1=slot2:746378:set repaired=1:b638a'))
            report = rc.Report('t')
            rc.continue_verdict(report, logs, d, 3)
            self.assertIn('FAIL  continue', report.text())
            self.assertEqual(report.failed, 2, report.text())
            # a row missing on one client, or an older gate's row (no slot1 field): failed
            write(d, 'client2/x4ls-c2.log', '')
            report = rc.Report('t')
            rc.continue_verdict(report, logs, d, 2)
            self.assertGreaterEqual(report.failed, 1)

    def test_a_run_that_ends_with_a_persons_save(self):
        with tempfile.TemporaryDirectory() as d:
            logs = {1: write(d, 'c1.log', '[X4LAN] NATIVE_GATE PLAYER_SAVE asked from=script file=save_009 name=rcsat1a\n')}
            until = rc.saved_until('rcsat1a', settle=0)
            self.assertIsNone(until(logs))
            with open(logs[1], 'a', encoding='latin-1') as f:
                f.write('[X4LAN] NATIVE_GATE PLAYER_SAVE saved name=rcsat1b-t1500 tick=1500 file=x\n')
            self.assertIsNone(until(logs))                        # another save's name
            with open(logs[1], 'a', encoding='latin-1') as f:
                f.write('[X4LAN] NATIVE_GATE PLAYER_SAVE saved name=rcsat1a-t1500 tick=1500 file=x\n')
            self.assertIsNone(until(logs))                        # seen: the settle begins
            self.assertEqual(until(logs), 'the save rcsat1a written')

    def test_the_run_ends_once_every_milestone_is_in(self):
        with tempfile.TemporaryDirectory() as d:
            row = '[X4LAN] NATIVE_GATE MILESTONE reached name=terran_cadet-M1-slot%d due=1 save=2' + chr(10)
            logs = {1: write(d, 'c1.log', row % 1), 2: write(d, 'c2.log', row % 1)}
            until = rc.milestones_done([1, 2], 2, settle=0)
            self.assertIsNone(until(logs))                       # slot 2's M1 is missing
            with open(logs[1], 'a', encoding='latin-1') as f:
                f.write(row % 2)
            self.assertIsNone(until(logs))                       # on client 1 only
            with open(logs[2], 'a', encoding='latin-1') as f:
                f.write(row % 2)
            self.assertEqual(until(logs), 'every M1 on every client')

    def test_an_earlier_runs_log_is_not_read_and_a_new_log_is_read_from_its_start(self):
        with tempfile.TemporaryDirectory() as d:
            row = '[X4LAN] NATIVE_GATE MILESTONE reached name=terran_cadet-M1-slot%d due=1 save=2' + chr(10)
            old = write(d, 'c1.log', 'x' * 5000 + chr(10) + row % 1)          # the profile's log of an earlier run
            os.utime(old, (time.time() - 3600, time.time() - 3600))
            watch = rc.Watch()
            watch.read({1: old}, since=time.time() - 60)
            self.assertEqual(watch.found, {})                       # not this run's
            watch.read({1: old})
            self.assertIn(1, watch.found['terran_cadet-M1-slot1'])
            write(d, 'c1.log', 'starting' + chr(10))                # X4 started its log anew: shorter than read
            watch.read({1: old})
            self.assertNotIn(1, watch.found['terran_cadet-M1-slot1'])
            with open(old, 'a', encoding='latin-1') as f:
                f.write(row % 1)
            watch.read({1: old})
            self.assertIn(1, watch.found['terran_cadet-M1-slot1'])

    def test_a_split_run_ends_once_each_m1_is_in_on_its_own_client(self):
        with tempfile.TemporaryDirectory() as d:
            row = '[X4LAN] NATIVE_GATE MILESTONE reached name=terran_cadet-M1-slot%d due=1 save=2' + chr(10)
            logs = {1: write(d, 'c1.log', row % 1), 2: write(d, 'c2.log', '')}
            host = write(d, 'host.log', 'tick 900 (game 0.5 min), in sync' + chr(10))
            until = rc.milestones_done([1, 2], 2, settle=0)
            self.assertIsNone(until(logs, host))                 # in sync: wait for every M1 everywhere
            with open(logs[2], 'a', encoding='latin-1') as f:
                f.write(row % 2)
            self.assertIsNone(until(logs, host))
            with open(host, 'a', encoding='utf-8') as f:
                f.write('relay: NATIVE_GATE DESYNC tick=6600 slots=2 first=6600 mismatches=1' + chr(10))
            self.assertEqual(until(logs, host), 'the session split; every M1 on its own client')
            self.assertIsNone(rc.milestones_done([1, 2], 2, settle=0)({1: logs[1], 2: write(d, 'c3.log', '')}, host))

    def test_the_first_tick_whose_digest_parts_differ(self):
        with tempfile.TemporaryDirectory() as d:
            rows_ = '[X4LAN] NATIVE_GATE DIGEST_PARTS tick=%d hash=%s world=aa pilot=%s' + chr(10)
            logs = {1: write(d, 'c1.log', rows_ % (10, 'x1', 'p1') + rows_ % (11, 'x2', 'p2')),
                    2: write(d, 'c2.log', rows_ % (10, 'y1', 'p1') + rows_ % (11, 'y2', 'q2'))}
            self.assertEqual(rc.first_part_split(logs), (11, ['pilot']))
        self.assertEqual(rc.suit_plan(600), [[600, 'input', 'action', 0x115, 0], [700, 'suit_out']])

    def test_the_planned_end_is_no_stop(self):
        with tempfile.TemporaryDirectory() as d:
            end = ('[X4LAN] NATIVE_GATE STOP slot=p1 completed=5441 reason=1 restored=1 wait_game_delta=0' + chr(10) +
                   '[X4LAN] NATIVE_GATE STOP_NOTICE reason=1 the relay ended the session (its tick limit or a mismatch)' + chr(10))
            stop = '[X4LAN] NATIVE_GATE STOP slot=p2 completed=2811 reason=79 restored=1 stage=budget_owner' + chr(10)
            logs = {1: write(d, 'c1.log', end), 2: write(d, 'c2.log', stop)}
            self.assertEqual(len(rc.stops(logs)), 1)
            self.assertIn('reason=79', rc.stops(logs)[0])

    def test_refused_settings_fail_the_run(self):
        with tempfile.TemporaryDirectory() as d:
            line = '[=ERROR=] 4.30 [X4LAN] NATIVE_GATE ERROR CONFIG_REFUSED [string "x"]:268: native_gate_world_record must be a file count 1..16' + chr(10)
            logs = {1: write(d, 'c1.log', line), 2: write(d, 'c2.log', 'nothing' + chr(10))}
            report = rc.Report('t')
            rc.common_checks(report, logs)
            self.assertTrue(report.failed)
            self.assertIn('file count 1..16', report.text())
            armed = '[=ERROR=] 4.37 [X4LAN] NATIVE_GATE ERROR [string "extensions/x4_lan_lab/ui/native_gate_probe.lua"]:8402: runtime ids callers refused mode=set' + chr(10)
            self.assertIn('runtime ids callers refused', rc.config_refusals({3: write(d, 'c3.log', armed)})[0][1])

    def test_a_split_fails(self):
        with tempfile.TemporaryDirectory() as d:
            logs = {1: write(d, 'client1/x4ls-c1.log', '[X4LAN] NATIVE_GATE WORLD_HASH tick=1800 state=W:a\n'),
                    2: write(d, 'client2/x4ls-c2.log', '[X4LAN] NATIVE_GATE WORLD_HASH tick=1800 state=W:b\n')}
            report = rc.Report('t')
            rc.sync_verdict(report, logs, d)
            self.assertIn('FAIL  in sync', report.text())

    def test_throttle_pulse(self):
        with tempfile.TemporaryDirectory() as d:
            steady = ''.join('[X4LAN] NATIVE_GATE OWN_THROTTLE tick=%d s=1 desired=1 smoothed=1 key=0 hud=%d shown=1 targeted=1/1 boost=0/0 '
                             'travel=1/1 actual=1/1 mps=%.6g/%.6g dv=0\n' % (t, t, 2000.0, 2000.0 if t % 2 else 1500.0) for t in range(100, 200))
            report = rc.Report('t')
            rc.throttle_verdict(report, {2: write(d, 'c2.log', steady)})
            self.assertIn('FAIL  player 2: HUD speed steady', report.text())
            fine = steady.replace('/1500/', '/2000/').replace('mps=2000/1500', 'mps=2000/2000')
            report = rc.Report('t')
            rc.throttle_verdict(report, {2: write(d, 'c3.log', fine)})
            self.assertIn('PASS  player 2: HUD speed steady', report.text())


class LockRules(unittest.TestCase):
    def test_the_users_priority_holds_until_its_lift(self):
        # the coordinator, 29 Nov: a 'PRIORITY (user)' note holds every start until a later "showcase PRIORITY lifted"
        with tempfile.TemporaryDirectory() as d:
            notes = Path(d) / 'PROFILES.txt'
            locks = rc.Locks('agent-a', 'test', root=d, log=lambda s: None, poll=0)
            allowed = rc.Locks('agent-b', 'film', root=d, log=lambda s: None, poll=0, during_priority=True)

            def note(text):
                with notes.open('a', encoding='utf-8') as f:
                    f.write(text + chr(10))
            note('UPDATE 28 Nov 23:44: showcase 4-client turn DONE (rot4; 1 takes played). Normal slot rules again.')
            self.assertIsNone(locks.showcase_priority())
            note('2026-11-29 00:06 PRIORITY (user): the SHOWCASE and what it needs come first on this PC.')
            self.assertIn('PRIORITY (user)', locks.showcase_priority())
            held, why = locks.try_acquire('two')
            self.assertIsNone(held)
            self.assertIn('showcase priority', why)
            # a showcase per-turn DONE, a NOT lifted, another rule LIFTED, a quoted lift phrase: still held
            note('UPDATE 29 Nov 00:22: showcase 4-client turn DONE (walk4, crisis6t). Normal slot rules again until the next PRIORITY note.')
            note('2026-11-29 00:54 PRIORITY (user) STILL IN FORCE: the showcase priority is NOT lifted by per-turn "DONE" notes.')
            note('UPDATE 29 Nov 01:40 (user): the no-recursive-delete rule is LIFTED.')
            note('UPDATE 29 Nov 01:45: only a line with "showcase PRIORITY lifted" ends a PRIORITY (user) hold.')
            self.assertIsNotNone(locks.showcase_priority())
            # the runs the showcase asks for start under it
            self.assertIsNone(allowed.showcase_priority())
            self.assertEqual(sorted(allowed.try_acquire('two')[0]), ['x4-a', 'x4-b'])
            allowed.done()
            note('UPDATE 29 Nov 03:00: showcase PRIORITY lifted (user): normal slot rules again.')
            self.assertIsNone(locks.showcase_priority())
            note('2026-11-29 04:00 PRIORITY (user): the showcase again.')       # a new one holds again
            self.assertIsNotNone(locks.showcase_priority())

    def test_a_showcase_turn_holds_until_its_done_whatever_it_quotes(self):
        with tempfile.TemporaryDirectory() as d:
            notes = Path(d) / 'PROFILES.txt'
            locks = rc.Locks('agent-a', 'test', root=d, log=lambda s: None, poll=0, during_priority=True)
            notes.write_text('UPDATE 29 Nov 00:05: showcase PRIORITY for ONE 4-client turn (walk4): no other X4 starts until '
                             '"showcase 4-client turn DONE".' + chr(10), encoding='utf-8')
            self.assertIsNotNone(locks.showcase_priority())     # its quoted DONE ends nothing; --during-priority neither
            with notes.open('a', encoding='utf-8') as f:
                f.write('UPDATE 29 Nov 00:22: showcase 4-client turn DONE (walk4). Normal slot rules again.' + chr(10))
            self.assertIsNone(locks.showcase_priority())

    def test_one_two_three_and_the_user(self):
        with tempfile.TemporaryDirectory() as d:
            a = rc.Locks('agent-a', 'test', root=d, log=lambda s: None, poll=0)
            b = rc.Locks('agent-b', 'test', root=d, log=lambda s: None, poll=0)
            c = rc.Locks('agent-c', 'test', root=d, log=lambda s: None, poll=0)
            self.assertEqual(a.try_acquire('one')[0], ['x4-b'])
            self.assertEqual(a.index, 6)
            self.assertIn('agent-a', (Path(d) / 'x4-b/owner.txt').read_text())
            self.assertEqual(sorted(b.try_acquire('two')[0]), ['x4-c', 'x4-d'])   # the other pair is free
            self.assertEqual(b.index, 0)
            held, why = c.try_acquire('two')                   # neither pair: queued
            self.assertIsNone(held)
            self.assertEqual((Path(d) / 'want-both.txt').read_text().split(), ['agent-c'])
            self.assertIsNone(a.try_acquire('one')[0])          # a queued run of several clients comes first
            a.done()
            self.assertEqual(sorted(c.try_acquire('two')[0]), ['x4-a', 'x4-b'])
            self.assertEqual(c.index, 4)
            c.done()
            b.done()
            self.assertFalse((Path(d) / 'want-both.txt').exists())
            self.assertEqual(sorted(p.name for p in Path(d).iterdir()), [])
            self.assertEqual(sorted(b.try_acquire('three')[0]), ['x4-a', 'x4-b', 'x4-c'])
            self.assertEqual(b.index, 4)
            b.done()
            (Path(d) / 'USER-PLAYING.txt').write_text('playing')
            held, why = b.try_acquire('three')
            self.assertIsNone(held)
            self.assertIn('USER-PLAYING', why)
            self.assertIsNone(b.try_acquire('one')[0])          # no X4 at all while the user plays (the user's order)
            b.beside_user = a.beside_user = c.beside_user = True  # unless the user allows one --solo X4 beside the game
            self.assertEqual(b.try_acquire('one')[0], ['x4-b'])
            self.assertEqual(a.try_acquire('one')[0], ['x4-a'])
            self.assertIsNone(c.try_acquire('one')[0])          # x4-c and x4-d are closed then
            self.assertIsNone(c.try_acquire('two')[0])
            a.done()
            b.done()
            self.assertEqual(sorted(c.try_acquire('two')[0]), ['x4-a', 'x4-b'])   # the open pair, never c+d
            self.assertIsNone(a.try_acquire('three')[0])
            c.done()


class Pause(unittest.TestCase):
    def test_a_pause_file_holds_new_runs(self):
        with tempfile.TemporaryDirectory() as d:
            pause = Path(d) / 'PAUSE'
            locks = rc.Locks('t', 'test', root=Path(d) / 'locks', log=lambda s: None, pause=pause)
            (Path(d) / 'locks').mkdir()
            pause.write_text('fix agent first', encoding='utf-8')
            held, why = locks.try_acquire('one')
            self.assertIsNone(held)
            self.assertIn('paused', why)
            pause.unlink()
            held, why = locks.try_acquire('one')
            self.assertEqual(held, ['x4-b'])
            locks.done()

    def test_a_paused_pair_run_keeps_its_line_and_lets_the_next_one_go(self):
        # 27 Nov: the pause took the waiting run's line out of want-both.txt, so it came back at the end of the queue
        with tempfile.TemporaryDirectory() as d:
            root = Path(d) / 'locks'
            root.mkdir()
            for lock in ('x4-a', 'x4-b', 'x4-c', 'x4-d'):
                (root / lock).mkdir()                          # every slot taken: the pair runs queue
            pause = Path(d) / 'PAUSE'
            first = rc.Locks('first', 'test', root=root, log=lambda s: None, pause=pause)
            second = rc.Locks('second', 'test', root=root, log=lambda s: None)
            third = rc.Locks('third', 'test', root=root, log=lambda s: None)
            for run in (first, second, third):
                self.assertIsNone(run.try_acquire('two')[0])
            self.assertEqual(first.queue(), ['first', 'second', 'third'])
            pause.write_text('the showcase goes first', encoding='utf-8')
            held, why = first.try_acquire('two')
            self.assertIsNone(held)
            self.assertIn('paused', why)
            self.assertEqual(first.queue(), ['second', 'first', 'third'])   # kept, right behind the next run
            self.assertIsNone(first.try_acquire('two')[0])
            self.assertEqual(first.queue(), ['second', 'first', 'third'])   # not first: its place does not move
            for lock in ('x4-a', 'x4-b'):
                (root / lock).rmdir()
            self.assertIsNone(first.try_acquire('two')[0])                 # still paused: the free pair is not its
            self.assertEqual(sorted(second.try_acquire('two')[0]), ['x4-a', 'x4-b'])
            self.assertEqual(first.queue(), ['first', 'third'])
            self.assertIsNone(first.try_acquire('two')[0])                 # still paused: behind the next one again
            self.assertEqual(first.queue(), ['third', 'first'])
            pause.unlink()
            second.done()
            self.assertEqual(sorted(first.try_acquire('two')[0]), ['x4-a', 'x4-b'])   # the pause lifted: back at the head, its turn
            self.assertEqual(first.queue(), ['third'])
            first.done()
            third.done()

    def test_a_pause_does_not_add_a_line_a_run_never_queued(self):
        with tempfile.TemporaryDirectory() as d:
            root = Path(d) / 'locks'
            root.mkdir()
            pause = Path(d) / 'PAUSE'
            pause.write_text('hold', encoding='utf-8')
            run = rc.Locks('run', 'test', root=root, log=lambda s: None, pause=pause)
            self.assertIsNone(run.try_acquire('two')[0])
            self.assertEqual(run.queue(), [])
            self.assertIsNone(run.try_acquire('one')[0])
            self.assertEqual(run.queue(), [])


class Suites(unittest.TestCase):
    @unittest.skipUnless(HAS_PSUTIL, 'psutil is not installed on this PC')
    def test_a_suite_running_from_the_tree_holds_the_run(self):
        import subprocess
        with tempfile.TemporaryDirectory() as d:
            self.assertEqual(rc.suites_in(d), [])
            suite = subprocess.Popen([sys.executable, '-c', 'import time; time.sleep(60)', 'unittest', 'discover'], cwd=d)
            try:
                for _ in range(50):
                    if rc.suites_in(d):
                        break
                    time.sleep(0.1)
                self.assertEqual(rc.suites_in(d), [suite.pid])
                with self.assertRaises(RuntimeError):
                    rc.wait_for_suites(d, log=lambda s: None, limit=0, poll=0)
            finally:
                suite.kill()
                suite.wait()
            self.assertEqual(rc.suites_in(d), [])
            self.assertEqual(rc.suites_in(ROOT), [])            # this test's own suite does not count


class Recording(unittest.TestCase):
    def test_no_x4_starts_while_a_video_is_recorded(self):
        with tempfile.TemporaryDirectory() as d:
            locks = rc.Locks('t', 'test', root=d, log=lambda s: None)
            (Path(d) / 'SHOWCASE-RECORDING.txt').write_text('recording', encoding='utf-8')
            held, why = locks.try_acquire('one')
            self.assertIsNone(held)
            self.assertIn('recording', why)
            (Path(d) / 'SHOWCASE-RECORDING.txt').unlink()
            self.assertEqual(locks.try_acquire('one')[0], ['x4-b'])
            locks.done()


    def test_a_waiting_pair_run_keeps_its_place_while_a_video_is_recorded(self):
        with tempfile.TemporaryDirectory() as d:
            for lock in ('x4-a', 'x4-b', 'x4-c', 'x4-d'):
                (Path(d) / lock).mkdir()                       # every slot taken: the pair run queues
            first = rc.Locks('first', 'test', root=d, log=lambda s: None)
            second = rc.Locks('second', 'test', root=d, log=lambda s: None)
            self.assertIsNone(first.try_acquire('two')[0])
            self.assertIsNone(second.try_acquire('two')[0])
            self.assertEqual(first.queue(), ['first', 'second'])
            (Path(d) / 'SHOWCASE-RECORDING.txt').write_text('recording', encoding='utf-8')
            self.assertIn('recording', first.try_acquire('two')[1])
            self.assertIn('recording', second.try_acquire('two')[1])
            self.assertEqual(first.queue(), ['first', 'second'])   # the order holds through the recording
            (Path(d) / 'SHOWCASE-RECORDING.txt').unlink()


class TreeLocks(unittest.TestCase):
    def test_one_run_per_tree_and_a_dead_owner_is_taken_over(self):
        import subprocess
        with tempfile.TemporaryDirectory() as d:
            tree = Path(d) / 'tree-x'
            tree.mkdir()
            old_work = rc.WORK
            rc.WORK = Path(d) / 'work'
            try:
                with rc.TreeLock(tree, log=lambda s: None) as lock:
                    self.assertTrue(lock.path.exists())
                self.assertFalse(lock.path.exists())
                dead = subprocess.Popen([sys.executable, '-c', 'pass'])
                dead.wait()
                path = rc.WORK / 'tree-locks' / 'tree-x'
                path.mkdir(parents=True)
                (path / 'pid').write_text(str(dead.pid), encoding='utf-8')
                with rc.TreeLock(tree, log=lambda s: None, poll=0) as lock:     # the owner is gone: taken over
                    self.assertEqual((lock.path / 'pid').read_text(encoding='utf-8'), str(os.getpid()))
            finally:
                rc.WORK = old_work


class Disk(unittest.TestCase):
    """A run's raw logs and saves go after its verdict; the verdict, the census records and the crash notes stay."""

    def test_a_run_keeps_its_verdict_and_census_records(self):
        with tempfile.TemporaryDirectory() as d:
            run = Path(d)
            for name in ('client1/engine-output.log', 'client1/x4lan-census-3.txt', 'client1/x4lan-crash.txt',
                         'client1/installed/ui/a.lua', 'saves/milestones/m1.xml.gz', 'native-inputs.jsonl', 'native-barrier.json',
                         'summary.json', 'desyncs.log'):
                (run / name).parent.mkdir(parents=True, exist_ok=True)
                (run / name).write_text('x' * 100, encoding='utf-8')
            self.assertEqual(rc.prune_run(run, log=lambda s: None), 0)              # no verdict kept yet: nothing goes
            rc.save_report(run, rc.Report('t'))
            self.assertGreater(rc.prune_run(run, log=lambda s: None), 0)
            left = sorted(str(p.relative_to(run)).replace(chr(92), '/') for p in run.rglob('*') if p.is_file())
            self.assertEqual(left, ['client1/x4lan-census-3.txt', 'client1/x4lan-crash.txt', 'desyncs.log',
                                    'release-check-report.txt', 'summary.json'])
            self.assertFalse((run / 'saves').exists())

    def test_a_run_waits_for_free_space(self):
        self.assertIsNotNone(rc.disk_free_gb(ROOT))
        self.assertIsNotNone(rc.wait_for_disk(0, log=lambda s: None))

    def test_a_run_waits_for_free_memory(self):
        seen, said = iter([5.0, 30.0]), []
        keep = rc.memory_free_gb, rc.time.sleep
        rc.memory_free_gb, rc.time.sleep = (lambda: next(seen)), (lambda s: None)
        try:
            self.assertEqual(rc.wait_for_memory(24, log=said.append), 30.0)
        finally:
            rc.memory_free_gb, rc.time.sleep = keep
        self.assertEqual(len(said), 1)
        self.assertIn('needs 24 GB', said[0])


class GraftOps(unittest.TestCase):
    """Every release is driven by this checkout's ops: an older core gets the hook and the block, a core with an older
    block gets this one, the rest of that core stays as it was."""

    def test_old_and_older_cores_get_these_ops(self):
        mine = rc.ops_block((ROOT / rc.CORE).read_text(encoding='utf-8').replace(chr(13) + chr(10), chr(10)))
        self.assertIsNotNone(mine)
        mine_core = (ROOT / rc.CORE).read_text(encoding='utf-8').replace(chr(13) + chr(10), chr(10))
        head = mine_core[:len(mine_core) - len(mine)]
        older = head.replace(rc.OPS_HOOK + chr(10) + rc.NEW_TAIL, rc.OLD_TAIL)         # a core of before the ops
        self.assertEqual(older.count(rc.OLD_TAIL), 1)
        with tempfile.TemporaryDirectory() as d:
            core = Path(d) / rc.CORE
            core.parent.mkdir(parents=True)
            for text in (older, head + '-- ------' + chr(10) + rc.OPS_START + ' an older block' + chr(10) + 'X=1' + chr(10)):
                core.write_bytes(text.replace(chr(10), chr(13) + chr(10)).encode('utf-8'))
                self.assertTrue(rc.graft_ops(d, log=lambda s: None))
                got = core.read_bytes().decode('utf-8')
                self.assertIn(chr(13) + chr(10), got)                                   # its line ends kept
                got = got.replace(chr(13) + chr(10), chr(10))
                self.assertEqual(rc.ops_block(got), mine)
                self.assertEqual(got.count(rc.OPS_HOOK), 1)
                self.assertTrue(rc.graft_ops(d, log=lambda s: None))                    # again: nothing changes
                self.assertEqual(core.read_bytes().decode('utf-8').replace(chr(13) + chr(10), chr(10)), got)


class StaleState(unittest.TestCase):
    @unittest.skipUnless(HAS_PSUTIL, 'psutil is not installed on this PC')
    def test_a_stopped_runs_state_goes_a_running_ones_stays(self):
        with tempfile.TemporaryDirectory() as d:
            view = Path(d) / 'lanes/c1'
            view.mkdir(parents=True)
            state = Path(d) / '.local/x4ls/session.json'
            state.parent.mkdir(parents=True)
            state.write_text(json.dumps({'views': [str(view)], 'pids': [os.getpid()], 'relay_pid': None}))
            self.assertFalse(rc.clear_stale_state(d, log=lambda s: None))        # this process runs: kept
            self.assertTrue(state.exists())
            state.write_text(json.dumps({'views': [str(view)], 'pids': [], 'relay_pid': None}))
            self.assertTrue(rc.clear_stale_state(d, log=lambda s: None))
            self.assertFalse(state.exists())
            self.assertFalse(view.exists())                                       # an empty view folder goes too
            self.assertTrue(rc.clear_stale_state(d, log=lambda s: None))

    @unittest.skipUnless(HAS_PSUTIL, 'psutil is not installed on this PC')
    def test_a_stopped_runs_own_relay_is_stopped(self):
        import subprocess
        with tempfile.TemporaryDirectory() as d:
            state = Path(d) / '.local/x4ls/session.json'
            state.parent.mkdir(parents=True)
            relay = subprocess.Popen([sys.executable, '-c', 'import time; time.sleep(60)', str(Path(d) / 'relay-of-this-checkout')])
            try:
                state.write_text(json.dumps({'views': [], 'pids': [], 'relay_pid': relay.pid}))
                self.assertTrue(rc.clear_stale_state(d, log=lambda s: None))     # its command line names this checkout
                self.assertIsNotNone(relay.poll())
                self.assertFalse(state.exists())
            finally:
                if relay.poll() is None:
                    relay.kill()

    @unittest.skipUnless(HAS_PSUTIL, 'psutil is not installed on this PC')
    def test_a_live_session_is_never_stopped(self):
        """Its launcher still runs (the 'launcher' pid of the state): a live session, nothing of it touched (5 Dec,
        friendsaves p4a: both X4 of a running session stopped with code 15)."""
        import subprocess
        with tempfile.TemporaryDirectory() as d:
            state = Path(d) / '.local/x4ls/session.json'
            state.parent.mkdir(parents=True)
            client = subprocess.Popen([sys.executable, '-c', 'import time; time.sleep(60)', str(Path(d) / 'lanes/c1')])
            try:
                state.write_text(json.dumps({'views': [], 'pids': [client.pid], 'relay_pid': None, 'launcher': os.getpid()}))
                said = []
                self.assertFalse(rc.clear_stale_state(d, log=said.append))
                self.assertIsNone(client.poll())
                self.assertTrue(state.exists())
                self.assertIn('a live session, left alone', said[0])
            finally:
                client.kill()
                client.wait(10)

    def test_a_pid_of_another_checkout_with_the_same_beginning_is_kept(self):
        """A recorded pid used again by a process of another tree whose path only begins with this one's: not this run's,
        the state stays and nothing is stopped (whole path components, 5 Dec)."""
        import subprocess
        with tempfile.TemporaryDirectory() as d:
            tree = Path(d) / 'X4-Multiplayer-a'
            state = tree / '.local/x4ls/session.json'
            state.parent.mkdir(parents=True)
            other = subprocess.Popen([sys.executable, '-c', 'import time; time.sleep(60)', str(Path(d) / 'X4-Multiplayer-a2' / 'x')])
            try:
                state.write_text(json.dumps({'views': [], 'pids': [other.pid], 'relay_pid': None}))
                self.assertFalse(rc.clear_stale_state(tree, log=lambda s: None))
                self.assertIsNone(other.poll())
                self.assertTrue(state.exists())
            finally:
                other.kill()
                other.wait(10)

    def test_names_folder(self):
        self.assertTrue(rc.names_folder('python x.py C:\\t\\X4-Multiplayer-a\\tests', 'C:/t/X4-Multiplayer-a'))
        self.assertTrue(rc.names_folder('"C:/T/x4-multiplayer-a"', 'C:\\t\\X4-Multiplayer-a'))
        self.assertFalse(rc.names_folder('python x.py C:\\t\\X4-Multiplayer-a2\\tests', 'C:/t/X4-Multiplayer-a'))
        self.assertFalse(rc.names_folder('', ''))


class EndOwn(unittest.TestCase):
    """The tool ends a client X4 only while it descends from the launcher the tool started (end_own, proctree): never
    taskkill /T, whose tree also held orphans of an older process with that PID; a reused or made-up pid is refused.
    Fake process tables only (nothing is ended)."""
    def table(self):
        P = self.proctree.Proc
        return {p.pid: p for p in (
            P(50, 4, 1000.0, 'python.exe'),            # the launcher the tool started
            P(100, 50, 1001.0, 'X4.exe'),              # its client X4
            P(101, 100, 1002.0, 'crashhandler.exe'),   # ... and the client's own child
            P(200, 100, 900.0, 'bash.exe'),            # an orphan of an older process 100
            P(300, 7, 950.0, 'X4.exe'))}               # another program's X4

    def setUp(self):
        if str(ROOT / 'src') not in sys.path:
            sys.path.insert(0, str(ROOT / 'src'))
        from lockstep.launcher import proctree
        self.proctree = proctree
        self.ended = []
        for name, value in (('snapshot', self.table), ('end', self.ended.append)):
            patcher = mock.patch.object(proctree, name, value)
            patcher.start()
            self.addCleanup(patcher.stop)

    def test_the_launchers_client_goes_with_its_own_children_only(self):
        self.assertEqual(rc.end_own(100, 50), [101, 100])
        self.assertEqual(self.ended, [101, 100])                    # the orphan 200 stays

    def test_without_its_tree_only_the_client_goes(self):
        self.assertEqual(rc.end_own(100, 50, tree=False), [100])
        self.assertEqual(self.ended, [100])

    def test_a_pid_not_from_the_launcher_is_refused(self):
        for pid in (300, 200, 4242, 50):                            # another program's, an orphan, made up, the launcher
            for tree in (True, False):
                self.assertEqual(rc.end_own(pid, 50, tree=tree), [], (pid, tree))
        self.assertEqual(self.ended, [])

    def test_no_taskkill_in_the_tool(self):
        text = (ROOT / 'tools/dev/release_check.py').read_text(encoding='utf-8')
        self.assertNotIn("'taskkill'", text)


class Limits(unittest.TestCase):
    """Every wait of the tool has a time limit (CI, 30 Nov: a lock wait hung the Linux job): at the limit it refuses."""

    def test_another_run_of_the_tree_is_waited_for_up_to_the_limit(self):
        import subprocess
        with tempfile.TemporaryDirectory() as d:
            tree = Path(d) / 'tree-y'
            tree.mkdir()
            old_work = rc.WORK
            rc.WORK = Path(d) / 'work'
            owner = subprocess.Popen([sys.executable, '-c', 'import time; time.sleep(60)'])
            try:
                path = rc.WORK / 'tree-locks' / 'tree-y'
                path.mkdir(parents=True)
                (path / 'pid').write_text(str(owner.pid), encoding='utf-8')
                started = time.time()
                with self.assertRaises(RuntimeError):
                    with rc.TreeLock(tree, log=lambda s: None, poll=0.05, limit=0.3):
                        pass
                self.assertLess(time.time() - started, 30)
                self.assertTrue(path.exists())                    # the other run's lock stays
            finally:
                owner.kill()
                owner.wait()
                rc.WORK = old_work

    def test_a_pid_is_alive_or_gone_without_psutil(self):
        import builtins
        import subprocess
        real = builtins.__import__

        def no_psutil(name, *args, **kw):
            if name == 'psutil':
                raise ImportError(name)
            return real(name, *args, **kw)
        dead = subprocess.Popen([sys.executable, '-c', 'pass'])
        dead.wait()
        with mock.patch('builtins.__import__', no_psutil):
            self.assertTrue(rc.pid_alive(os.getpid()))
            self.assertFalse(rc.pid_alive(dead.pid))

    def test_the_capture_profile_is_waited_for_up_to_the_limit(self):
        with tempfile.TemporaryDirectory() as d:
            gate = Path(d) / 'capture-45841'
            with mock.patch.object(rc, 'captures_running', return_value=[1234]):
                with self.assertRaises(RuntimeError):
                    rc.take_capture_gate(gate, limit=0, poll=0)
            self.assertFalse(gate.exists())
            with mock.patch.object(rc, 'captures_running', return_value=[]):
                rc.take_capture_gate(gate, limit=0, poll=0)
            self.assertTrue(gate.is_dir())

    def test_disk_and_memory_are_waited_for_up_to_the_limit(self):
        with mock.patch.object(rc, 'disk_free_gb', return_value=1.0):
            with self.assertRaises(RuntimeError):
                rc.wait_for_disk(50, log=lambda s: None, poll=0, limit=0)
        with mock.patch.object(rc, 'memory_free_gb', return_value=1.0):
            with self.assertRaises(RuntimeError):
                rc.wait_for_memory(24, log=lambda s: None, poll=0, limit=0)

    def test_a_lock_wait_without_a_deadline_has_one(self):
        with tempfile.TemporaryDirectory() as d:
            for lock in ('x4-a', 'x4-b', 'x4-c', 'x4-d'):
                (Path(d) / lock).mkdir()                      # every slot taken
            run = rc.Locks('waiting', 'test', root=d, log=lambda s: None, poll=0)
            with mock.patch.object(rc, 'LOCK_WAIT_LIMIT', 0):
                with self.assertRaises(TimeoutError):
                    run.acquire('two')
            run.done()


class LockSlots(unittest.TestCase):
    def test_a_run_limited_to_some_slots(self):
        with tempfile.TemporaryDirectory() as d:
            a = rc.Locks('agent-a', 'test', root=d, log=lambda s: None, poll=0, slots=['x4-a', 'x4-b'])
            (Path(d) / 'x4-a').mkdir()
            (Path(d) / 'x4-b').mkdir()
            held, why = a.try_acquire('one')
            self.assertIsNone(held)                              # x4-c and x4-d are free, but not this run's
            self.assertFalse((Path(d) / 'x4-c').exists())
            held, why = a.try_acquire('two')
            self.assertIsNone(held)
            self.assertFalse((Path(d) / 'x4-d').exists())
            a.done()



class StoryScenario(unittest.TestCase):
    """release_check.py story: the Terran story as one player plays it (plans and verdict; synthetic logs only)."""

    def test_the_plan_chains_the_cadet_flight_travel_offer_and_story(self):
        plans = rc.story_plans(3, 2, 108000)
        self.assertEqual(len(plans), 3)
        for k, plan in enumerate(plans, 1):
            self.assertEqual([e for e in plan if e[1] == 'god'], [[31, 'god', 1], [32, 'god', 2], [33, 'god', 3]])
            self.assertIn([200, 'every', 300, 108000, [['rc_offers', 'Defenders'], ['rc_look'], ['rc_where']]], plan)
            self.assertEqual(any(e[1] == 'chain' for e in plan), k == 2)
        chain = [e for e in plans[1] if e[1] == 'chain'][0]
        self.assertEqual(chain[2], 108000 - 330)
        self.assertEqual([s[0] for s in chain[3]], ['cadet_ch1', 'cadet_ch2', 'travel', 'offer', 'accept', 'comm', 'comm_wait',
                                                    'comm_end', 'story_ch1'])
        self.assertIn(['travel', 'poll', '^arrived', 60, 18000, 'go', 'sector:cluster_102_sector001_macro', 0, 0, 'travel'], chain[3])
        self.assertIn("{'cadet_ch1','poll','did=chapter_done',30,24000,'rc_drive'}", rc.lua(plans[1]))

    def logs(self, d, slot=2, offer_elsewhere=False, accepted=True, split=False, comm_refused=False):
        def look(t, own, step='1/3', objective='Escort_the_transport'):
            return ('[X4LAN] NATIVE_GATE UI_REPLAY_SCRIPT tick=%d op=rc_look ok=true result=slot=%d active=1/%d ap=0 guidance=5 '
                    'target=5 distance=10 step=%s listed=1[1/%d] all=1[1/%d] own=[%s] objective=%s menus=-\n'
                    % (t, slot, slot, step, slot, slot, own, objective))
        own = ''.join([
            '[X4LAN] NATIVE_GATE MILESTONE reached name=terran_cadet-M1-slot%d due=3 save=7500\n' % slot,
            '[X4LAN] NATIVE_GATE MILESTONE reached name=terran_cadet-M2-slot%d due=3 save=11300\n' % slot,
            '[X4LAN] NATIVE_GATE UI_REPLAY_SCRIPT tick=12000 op=chain ok=true result=step=travel n=3 at=11700 ok=true arrived '
            'sector distance=- guidance=none asked=2\n',
            '[X4LAN] NATIVE_GATE UI_REPLAY_SCRIPT tick=12100 op=rc_where ok=true result=sector=cluster_102_sector001_macro known=1 owner=terran ship=1\n',
            '[X4LAN] NATIVE_GATE UI_REPLAY_SCRIPT tick=12150 op=rc_offers ok=true result=n=20 story=1[%d/Defenders_of_Sol] other=0\n' % slot,
            ('[X4LAN] NATIVE_GATE UI_REPLAY_SCRIPT tick=12300 op=chain ok=true result=step=accept n=5 at=12000 ok=true accepted '
             '90 plot terran Defenders_of_Sol\n') if accepted else '',
            '[X4LAN] NATIVE_GATE UI_REPLAY_SCRIPT tick=12330 op=chain ok=true result=step=comm n=6 at=12030 ok=true comm ship=77 pilot=78\n',
            '[Scripts] 411.00 *** Context:md.X4LAN_UiReplay.ConversationStartSlot: [X4LAN] UI_CONVERSATION_MD_START name=default actor=78 param=77 player=P2 time=411\n',
            look(12400, 'Defenders_of_Sol' if accepted else ''), look(13000, 'Defenders_of_Sol' if accepted else '', '2/3', 'Deploy_mines'),
            '[X4LAN] NATIVE_GATE MILESTONE reached name=terran_cadet-M3-slot%d due=3 save=20000\n' % slot,
            '[X4LAN] NATIVE_GATE WORLD_HASH tick=18000 objects=5 state=W:18000:5:aa\n'])
        other = ''.join([
            '[X4LAN] NATIVE_GATE MILESTONE reached name=terran_cadet-M1-slot%d due=3 save=7500\n' % slot,
            '[X4LAN] NATIVE_GATE MILESTONE reached name=terran_cadet-M2-slot%d due=3 save=11300\n' % slot,
            '[X4LAN] NATIVE_GATE UI_REPLAY_SCRIPT tick=12150 op=rc_offers ok=true result=n=20 story=%s other=%d\n'
            % (('1[%d/Defenders_of_Sol]' % slot, 1) if offer_elsewhere else ('0[]', 0)),
            '' if comm_refused else
            '[Scripts] 411.00 *** Context:md.X4LAN_UiReplay.ConversationStartSlot: [X4LAN] UI_CONVERSATION_MD_START name=default actor=78 param=77 player=P2 time=411\n',
            '[=ERROR=] 412.00 [X4LAN] NATIVE_GATE UI_GUARD_REFUSED tick=12340 op=PerformCompSlotPlayerAction group=flight\n' if comm_refused else '',
            '[X4LAN] NATIVE_GATE MILESTONE reached name=terran_cadet-M3-slot%d due=3 save=20000\n' % slot,
            '[X4LAN] NATIVE_GATE WORLD_HASH tick=18000 objects=5 state=W:18000:5:%s\n' % ('bb' if split else 'aa')])
        other_slot = 1 if slot != 1 else 2
        logs = {slot: write(d, 'client%d/x4ls-c%d.log' % (slot, slot), own),
                other_slot: write(d, 'client%d/x4ls-c%d.log' % (other_slot, other_slot), other)}
        write(d, 'desyncs.log', '')
        return logs

    def test_every_step_passes_on_a_good_run(self):
        with tempfile.TemporaryDirectory() as d:
            report = rc.Report('t')
            steps = rc.story_verdict(report, self.logs(d), 2, 2, d)
            self.assertEqual(report.failed, 0, report.text())
            self.assertEqual(sorted(steps), sorted(rc.STORY_STEPS))
            self.assertIn('arrived at tick 12000', steps['travel'][1])
            self.assertEqual(steps['objective'][1], '2 objective(s) shown on client 2')

    def test_a_leaked_offer_no_accept_and_a_split_fail_their_steps(self):
        with tempfile.TemporaryDirectory() as d:
            report = rc.Report('t')
            steps = rc.story_verdict(report, self.logs(d, offer_elsewhere=True, accepted=False, split=True, comm_refused=True), 2, 2, d)
            failed = sorted(n for n, (ok, _) in steps.items() if ok is False)
            self.assertEqual(failed, ['accepted', 'comm', 'in sync', 'objective', 'offer for its player only'], report.text())
            self.assertIn('the pilot answered on client(s) [2] of [1, 2]; 1 refusal row(s)', steps['comm'][1])
            self.assertIn('1 look(s) of another client listed it', steps['offer for its player only'][1])

    def test_a_continued_save_after_the_cadet_mission_starts_at_the_flight(self):
        chain = [e for e in rc.story_plans(2, 2, 30000, after_cadet=True)[1] if e[1] == 'chain'][0]
        self.assertEqual([s[0] for s in chain[3]], ['travel', 'offer', 'accept', 'comm', 'comm_wait', 'comm_end', 'story_ch1'])
        with tempfile.TemporaryDirectory() as d:
            report = rc.Report('t')
            steps = rc.story_verdict(report, self.logs(d), 2, 2, d, after_cadet=True)
            self.assertEqual((steps['cadet M1'][0], steps['cadet M2'][0]), (None, None))
            self.assertEqual(report.failed, 0, report.text())

    def test_the_ledger_keeps_the_last_steps_and_every_run(self):
        with tempfile.TemporaryDirectory() as d:
            report = rc.Report('t')
            steps = rc.story_verdict(report, self.logs(d, slot=1), 2, 1, d)
            path = Path(d) / 'ledger.json'
            rc.story_ledger(steps, 'run-a', 2, 1, 'factions', 'abc', path)
            ledger = rc.story_ledger(dict(steps, travel=(False, 'no arrival')), 'run-b', 2, 1, 'factions', 'abc', path)
            entry = ledger['2p-slot1-factions']
            self.assertEqual([r['run'] for r in entry['runs']], ['run-a', 'run-b'])
            self.assertEqual(entry['last']['steps']['travel'], ['FAIL', 'no arrival'])
            self.assertEqual(entry['last']['steps']['cadet M1'][0], 'pass')
            self.assertNotIn('travel', entry['runs'][1]['passed'])


class ScriptOps(unittest.TestCase):
    """The ops under LuaJIT with a mocked game: what rc_look reports, which offer rc_accept takes, rc_drive's steps."""

    @classmethod
    def setUpClass(cls):
        try:
            from lupa.luajit21 import LuaRuntime
        except ImportError:
            raise unittest.SkipTest('needs lupa (LuaJIT 2.1)')
        cls.Lua = LuaRuntime

    def setUp(self):
        self.L = self.Lua()
        self.L.execute((ROOT / 'tools/dev/native_gate_ui_replay_core.lua').read_text(encoding='utf-8'))
        self.L.execute(r'''
          calls={}
          missions={{id='11',name='Terran Cadet',owner=2},{id='7',name='Old Job',owner=1},{id='12',name='Patrol',owner=0}}
          offers={{id='90',name='Defenders of Sol',kind='plot/x',faction='terran',actor='a90',owner=1},
                  {id='91',name='Defenders of Sol',kind='plot/x',faction='terran',actor='a91',owner=2}}
          state={active='11',ap=false,suit=false,objective='Fly to the satellite',target='55',distance=4000}
          local function visible() local out={} for _,m in ipairs(missions) do if m.owner==2 or m.owner==0 then out[#out+1]=m end end return out end
          local function details(m) return m.id,m.name,'d',1,'t',m.kind or 'plot','s','sn','f',1,'r',{{step=1,text='x'},{step=2,text=state.objective}},2 end
          env={GetNumMissions=function() return #visible() end,GetMissionDetails=function(i) return details(visible()[i]) end,
            X4LAN_UI_REPLAY_STOCK={GetNumMissions=function() return #missions end,GetMissionDetails=function(i) return details(missions[i]) end},
            GetMissionObjective=function(i) if missions[i].id==state.active then return state.objective end return 'other' end,
            ConvertStringTo64Bit=function(s) return tostring(s) end,ConvertStringToLuaID=function(s) return 'L'..tostring(s) end,
            GetActiveGuidanceMissionComponent=function() return state.target end,
            GetComponentData=function(id,key) if key=='speed' then return state.speed end return 'sector1' end,
            SignalObject=function(...) calls[#calls+1]='signal:'..table.concat({...},',') end,
            OpenMenu=function(name,p) calls[#calls+1]='open:'..name..':'..tostring(p[6]) end}
          C={GetActiveMissionID=function() return state.active..'ULL' end,IsAutoPilotActive=function() return state.ap end,
            GetMissionIDObjectiveTarget=function() return state.target..'ULL' end,GetPlayerOccupiedShipID=function() return '5ULL' end,
            GetObjectPositionInSector=function(id) if tostring(id):match('%d+')=='5' then return state.suit_pos or {x=0,y=0,z=0} end return {x=0,y=0,z=state.distance} end,
            SetActiveMission=function(id) calls[#calls+1]='active:'..tostring(id);state.active=tostring(id) end,
            LaunchSatellite=function(ship,macro) calls[#calls+1]='launch:'..macro end,
            IsComponentClass=function() return state.suit end,GetPlayerGalaxyID=function() return 'g' end,
            SetSofttarget=function(id) calls[#calls+1]='target:'..tostring(id) end,
            TransportPlayerToTarget=function() calls[#calls+1]='suit_out';state.suit=true end}
          gate={mpp_owner=function(id) for _,m in ipairs(missions) do if m.id==id then return m.owner end end
                                       for _,o in ipairs(offers) do if o.id==id then return o.owner end end return 0 end,
            pilot_stock_inject=function(kind,id,v) calls[#calls+1]=kind..':'..string.format('0x%x',id);return 1 end,
            pilot_stock_local=function(kind,id,v) calls[#calls+1]='local_'..kind..':'..string.format('0x%x',id);return 1 end,
            pilot_aim_script=function(mode) calls[#calls+1]='aim:'..mode;return 1 end}
          tools={env=env,C=C,gate=gate,own_slot=2,missions={offers=function() return offers end},
            menu=function() return nil end,slot_id=function(s) return 'ship'..s end,suit_target=function() return {} end}
          RC=X4LAN_RELEASE_CHECK
        ''')

    def test_where_names_the_sector_and_whether_the_map_knows_it(self):
        self.L.execute("env.GetComponentData=function(id,a,b) if a=='sectorid' then return 'S7' end return 'cluster_102_sector001_macro','terran' end;"
                       "C.IsKnownToPlayer=function(id) calls[#calls+1]='known:'..tostring(id);return true end")
        self.assertEqual(self.L.eval('RC.where(tools)'), 'sector=cluster_102_sector001_macro known=1 owner=terran ship=1')
        self.L.execute("C.IsKnownToPlayer=function() return false end")
        self.assertIn('known=0', self.L.eval('RC.where(tools)'))
        self.L.execute("C.GetPlayerOccupiedShipID=function() return '0ULL' end")
        self.assertEqual(self.L.eval('RC.where(tools)'), 'sector=none known=- owner=- ship=0')

    def test_a_chain_step_gets_the_frame_state(self):
        # rc_drive times its steps by the frame's tick: inside a chain step it gets the frame's S as a plan entry does
        self.L.execute("TICKS={};X4LAN_RELEASE_CHECK.drive=function(tools,text,tick) TICKS[#TICKS+1]=tick;return 'did=fly' end")
        self.L.execute("K=X4LAN_UI_REPLAY_CORE;CH=K.chain(tools,{{'a','poll','did=chapter_done',30,90,'rc_drive'}},200)")
        self.L.execute("for i=1,31 do CH.step(i,{tick=1000+i}) end")   # a poll every 30 calls
        self.assertEqual(list(self.L.eval('TICKS').values()), [1000 + 1, 1000 + 31])

    def test_comm_talks_to_the_objective_ships_pilot_as_the_menus_comm_button(self):
        self.L.execute("env.GetComponentData=function(id,key) if key=='pilot' then return 'ID: 78' end return nil end;"
                       "env.StartConversationFromMenu=function(name,actor,param) calls[#calls+1]='conv:'..name..':'..tostring(actor)..':'..tostring(param) end;"
                       "env.CancelConversation=function() calls[#calls+1]='cancel' end")
        self.assertEqual(self.L.eval('RC.comm(tools)'), 'comm ship=55 pilot=78')
        self.assertIn('conv:default:ID: 78:L55', list(self.L.eval('calls').values()))
        self.L.execute("env.GetComponentData=function() return nil end")
        self.assertEqual(self.L.eval('RC.comm(tools)'), 'no_pilot ship=55')
        self.L.execute("state.target='0'")
        self.assertEqual(self.L.eval('RC.comm(tools)'), 'no_target')

    def test_look_lists_own_and_all_with_owners(self):
        text = self.L.eval('RC.look(tools)')
        self.assertIn('slot=2 active=11/2 ap=0 guidance=55 target=55 distance=4000 step=2/2', text)
        self.assertIn('listed=2[11/2,12/0] all=3[11/2,7/1,12/0] own=[Terran_Cadet]', text)
        self.assertIn('objective=Fly_to_the_satellite', text)
        self.assertLess(len(text), 420)                    # one X4 log line
        look = rc.parse_look(text)
        self.assertEqual(look['active'], ('11', '2'))
        self.assertEqual(look['all'], [('11', '2'), ('7', '1'), ('12', '0')])
        self.assertEqual(look['own'], ['Terran_Cadet'])
        self.assertEqual(look['distance'], 4000)

    def test_missions_name_every_mission_with_its_owner_step_and_objective(self):
        # all players' missions (the stock list), three at a time from the one asked: a continued game's against its save
        self.assertEqual(self.L.eval("RC.missions(tools,1)"),
                         'n=3 from=1 [1:11/2:plot:2/2:Terran_Cadet:Fly_to_the_satellite,2:7/1:plot:2/2:Old_Job:other,3:12/0:plot:2/2:Patrol:other]')
        self.assertEqual(self.L.eval("RC.missions(tools,3)"), 'n=3 from=3 [3:12/0:plot:2/2:Patrol:other]')
        self.assertEqual(self.L.eval("RC.missions(tools,9)"), 'n=3 from=9 []')
        self.L.execute("missions[2].name='A: very long name of a mission'")
        self.assertIn(',2:7/1:plot:2/2:A__very_long_name_of:', self.L.eval("RC.missions(tools,1)"))
        self.L.execute("for i=1,30 do missions[#missions+1]={id='ID: '..(100+i),name=string.rep('Job ',9),owner=0} end;"
                       "state.objective=string.rep('Fly to the satellite ',9)")
        self.assertLess(len(self.L.eval("RC.missions(tools,1)")), 420)   # one X4 log line

    def test_state_reads_the_targets_hull(self):
        # a repair objective's progress: the hull of the active mission's target (a suit that fires and repairs nothing)
        self.L.execute("env.GetComponentData=function(id,key) if key=='hullpercent' and id=='L55' then return 20 end return nil end")
        text = self.L.eval('RC.state(tools)')
        self.assertIn('active=11 target=55 ', text)
        self.assertTrue(text.endswith(' th=20'), text)
        self.L.execute("state.target='0'")
        self.assertTrue(self.L.eval('RC.state(tools)').endswith(' th=-'))

    def test_body_reads_the_physics_bodies_of_the_target_and_the_own_ship(self):
        # 4 Dec: a repair laser that fires at a satellite without a body repairs nothing; gate.body_look's text, as is
        self.L.execute("tools.gate.body_look=function(id) return 'body:'..tostring(id) end")
        self.assertRegex(self.L.eval('RC.body(tools)'), r'^target=55 t\[body:55\] ship\[body:\d+\]$')
        self.L.execute("state.target='0'")
        self.assertRegex(self.L.eval('RC.body(tools)'), r'^target=0 t\[-\] ship\[')
        self.L.execute("tools.gate.body_look=nil")
        self.assertEqual(self.L.eval('RC.body(tools)'), 'body_look=none')
        # a script op of this player's client (live s3 stopped at 'unknown ui replay script op rc_body': the table missed it)
        self.assertTrue(self.L.eval('RC.SCRIPT_OPS.rc_body and RC.SCOPED.rc_body and true or false'))
        self.assertEqual(self.L.eval("type(RC.script_call({1,'rc_body'},tools))"), 'function')

    def test_lua_ids_and_long_lists(self):
        self.L.execute("for i=1,30 do missions[#missions+1]={id='ID: '..(100+i),name='Job '..i,owner=0} end")
        text = self.L.eval('RC.look(tools)')
        self.assertIn('listed=32[11/2,12/0,101/0,', text)
        self.assertIn(',+]', text)
        self.assertLess(len(text), 420)
        self.assertEqual(self.L.eval("RC.decimal('ID: 1416125')"), '1416125')
        self.assertEqual(self.L.eval("RC.decimal('258362ULL')"), '258362')

    def test_offers_name_the_story_and_other_players(self):
        self.assertEqual(self.L.eval("RC.offers(tools,'Defenders')"), 'n=2 story=2[1/Defenders_of_Sol,2/Defenders_of_Sol] other=1')
        offers = rc.parse_offers(self.L.eval("RC.offers(tools)"))
        self.assertEqual(offers['story'], [('1', 'Defenders_of_Sol'), ('2', 'Defenders_of_Sol')])

    def test_accept_takes_only_this_players_offer_once(self):
        self.assertTrue(self.L.eval("RC.accept(tools,'Defenders')").startswith('accepted 91 '))
        self.assertEqual(self.L.eval("calls[1]"), 'signal:a91,accept,L91')
        self.assertEqual(self.L.eval("RC.accept(tools,'Defenders')"), 'accepted_before 91')
        self.assertIsNone(self.L.eval("RC.accept(tools,'Nothing')"))

    def test_drive_flies_deploys_and_repairs(self):
        L = self.L
        L.execute("state.active='7'")                                   # another mission is active: make the story's active
        self.assertIn('activate set 11', L.eval("RC.drive(tools,nil,100)"))
        self.assertIn('did=shift_a', L.eval("RC.drive(tools,nil,130)"))
        self.assertIn('local_action:0xb3', list(L.eval('calls').values()))     # Shift+A as this client's own key
        self.assertIn('did=fly', L.eval("RC.drive(tools,nil,160)"))      # no second key before the retry time
        L.execute("state.objective='Deploy a satellite'")
        self.assertIn('did=launch', L.eval("RC.drive(tools,nil,200)"))
        self.assertIn('did=wait_deploy', L.eval("RC.drive(tools,nil,230)"))
        L.execute("state.objective='Repair the satellite';state.distance=300")
        self.assertIn('did=get_up', L.eval("RC.drive(tools,nil,300)"))
        self.assertIn('did=wait_up', L.eval("RC.drive(tools,nil,330)"))
        self.assertIn('did=suit_out true', L.eval("RC.drive(tools,nil,400)"))
        # the exit as X4 gives it for SUIT_SETTLE ticks (its 2 m/s push second)
        self.assertIn('did=wait_settle', L.eval("RC.drive(tools,nil,430)"))
        # then the suit's own controls: X4's stop key as this player's own action, BEFORE the placement (the placement
        # keeps the velocity; a stop after it left the suits a second's fall below the satellite, live 28 Nov)
        self.assertIn('did=stop', L.eval("RC.drive(tools,nil,480)"))
        L.execute("state.suit_pos={x=0,y=-2,z=0}")                       # falling 2 m/s (X4's exit push)
        row = L.eval("RC.drive(tools,nil,510)")
        self.assertIn('did=wait_still', row)
        self.assertIn('speed=2.00', row)                                 # from the suit's own movement
        self.assertIn('rel=0.0/-2.0/-300.0', row)                        # the suit below and before the satellite
        L.execute("state.suit_pos={x=0,y=-4,z=0}")
        self.assertIn('did=stop_again', L.eval("RC.drive(tools,nil,540)"))   # still moving after HOLD_EVERY
        L.execute("state.suit_pos={x=0,y=-4.1,z=0}")
        self.assertIn('did=place', L.eval("RC.drive(tools,nil,570)"))    # at rest (0.1 m/s): placed once
        self.assertIn('did=repairing', L.eval("RC.drive(tools,nil,600)"))
        self.assertIn('did=fire', L.eval("RC.drive(tools,nil,630)"))
        L.execute("state.distance=45")                                   # never put back
        for t in (690, 750, 810):
            self.assertIn('did=repairing', L.eval("RC.drive(tools,nil,%d)" % t))
        calls = list(L.eval('calls').values())
        self.assertEqual(calls.count('action:0x7b'), 2)
        self.assertEqual(sum(c.startswith('signal:') and 'x4lan_goto' in c for c in calls), 1)   # placed once
        self.assertLess(calls.index('action:0x7b'), next(i for i, c in enumerate(calls) if 'x4lan_goto' in c))
        L.execute("state.distance=12")
        L.execute("state.objective='Follow your wingmate'")
        self.assertIn('did=cease_fire', L.eval("RC.drive(tools,nil,530)"))
        self.assertIn('did=chapter_done', L.eval("RC.drive(tools,nil,560)"))
        calls = list(L.eval('calls').values())
        for expected in ('active:11', 'launch:eq_arg_satellite_01_macro', 'action:0x115', 'suit_out', 'target:55', 'aim:1', 'aim:0'):
            self.assertIn(expected, calls)
        self.assertEqual(calls.count('launch:eq_arg_satellite_01_macro'), 1)
        self.assertIn('signal:g,x4lan_goto,L55,12', calls)       # the suit 12 m from the satellite: the laser's reach

    def test_the_repair_waits_for_its_tick_when_asked(self):
        # a film's two players repairing at once (each chapter reaches the repair at its own time): the get-up waits
        L = self.L
        L.execute("state.objective='Repair the satellite';state.distance=300")
        self.assertIn('did=wait_until 1000', L.eval("RC.drive(tools,'',940,1000)"))
        self.assertNotIn('action:0x115', list(L.eval('calls').values()))
        self.assertIn('did=get_up', L.eval("RC.drive(tools,'',1000,1000)"))
        self.assertIn('did=wait_up', L.eval("RC.drive(tools,'',1030,1000)"))     # once up, the tick no longer matters
        # the release check's own plan is unchanged; the option only where a caller sets it
        self.assertEqual(rc.lua(rc.satellite_plan(9000)), "{{200,'rc_look'},{210,'rc_offers'},{300,'every',30,9000,{{'rc_drive'}}},"
                                                          "{330,'every',300,9000,{{'rc_look'}}}}")
        self.assertIn("{300,'every',30,9000,{{'rc_drive','',7100}}}", rc.lua(rc.satellite_plan(9000, repair_not_before=7100)))

    def test_the_film_watcher_is_placed_once_between_both_repair_targets(self):
        # the showcase's 3-client take (29 Nov): slot 3 watches slots 1 and 2 repairing their satellites
        L = self.L
        L.execute('''
          missions={{id='21',name='Cadet A',owner=1,kind='plot'},{id='22',name='Cadet B',owner=2,kind='plot'}}
          objective={['21']='Repair: Satellite to 100%',['22']='Deploy a satellite'}
          env.GetMissionObjective=function(i) return objective[missions[i].id] end
          C.GetMissionIDObjectiveTarget=function(id) return (tostring(id):match('21') and '301' or '302')..'ULL' end
          C.GetObjectPositionInSector=function(id)
            local s=tostring(id)
            if s:match('301') then return {x=104000,y=0,z=66003} end
            if s:match('302') then return {x=104300,y=0,z=66003} end
            if s=='5' then return state.suit_pos or {x=0,y=0,z=0} end     -- this player's ship
            return {x=0,y=0,z=0} end
          env.SignalObject=function(galaxy,name,ref,at) calls[#calls+1]='signal:'..name..':'..tostring(ref)..':'..table.concat(at,'/') end
        ''')
        self.assertEqual(L.eval("RC.watch(tools,1,2,nil,6900)"), 'did=stop')           # held by the stop key first
        self.assertEqual(L.eval("RC.watch(tools,1,2,nil,6930)"), 'did=wait a=301 b=nil')    # slot 2 not at the repair yet
        L.execute("objective['22']='Repair: Satellite to 100%'")
        row = L.eval("RC.watch(tools,1,2,nil,6960)")
        self.assertIn('did=place a=301 b=302', row)
        self.assertIn('mid=104150/0/66003 spot=104150/120/65723 apart=300', row)
        # never again; the row says where the ship is and how far from its spot (an MD that did not move it shows)
        L.execute("state.suit_pos={x=104150,y=120,z=65723}")
        self.assertEqual(L.eval("RC.watch(tools,1,2,nil,6990)"), 'did=held placed=6960 at=104150/120/65723 off=0')
        L.execute("state.suit_pos={x=100600,y=0,z=50000}")                  # 29 Nov take 2: the ship never moved
        self.assertIn('off=16119', L.eval("RC.watch(tools,1,2,nil,7020)"))
        calls = list(L.eval('calls').values())
        # the spot and the look-at point from slot 1's satellite, in metres: midpoint + offset, and the midpoint
        self.assertEqual([c for c in calls if c.startswith('signal:x4lan_goto_look')], ['signal:x4lan_goto_look:L301:150/120/-280/150/0/0'])
        self.assertEqual(calls.count('action:0x7b'), 1)
        # the release check's plan: slot 3 placed by at-360 at the latest, slots 1 and 2 held until `at`
        plan = rc.film_plan(3, 8200, 7500)
        self.assertEqual(plan[2], [[6900, 'every', 30, 7140, [['rc_watch', 1, 2, [0, 120, -280]]]]])
        self.assertEqual(plan[0], rc.satellite_plan(8200, repair_not_before=7500))
        # a later window end when a capture reaches the repair objectives late (29 Nov: the 3p's second after at-360)
        self.assertEqual(rc.film_plan(3, 8600, 7900, watch_until=7700)[2], [[7300, 'every', 30, 7700, [['rc_watch', 1, 2, [0, 120, -280]]]]])

    def test_the_two_client_film_puts_slot_1_beside_slot_2s_satellite(self):
        # 29 Nov (the user): one player looks at the other while the other keeps repairing its satellite
        L = self.L
        L.execute('''
          missions={{id='22',name='Cadet B',owner=2,kind='plot'}}
          env.GetMissionObjective=function(i) return 'Repair: Satellite to 100%' end
          C.GetMissionIDObjectiveTarget=function(id) return '302ULL' end
          C.GetObjectPositionInSector=function(id)
            if tostring(id):match('302') then return {x=104300,y=0,z=66003} end
            return {x=104000,y=0,z=65991} end
          env.SignalObject=function(galaxy,name,ref,at) calls[#calls+1]='signal:'..name..':'..tostring(ref)..':'..table.concat(at,'/') end
        ''')
        self.assertEqual(L.eval("RC.watch(tools,2,2,{-45,10,-6},8410,{0,0,-6})"), 'did=stop')
        row = L.eval("RC.watch(tools,2,2,{-45,10,-6},8440,{0,0,-6})")
        # the look-at point halfway between slot 2's satellite and its suit (12 m before it), the spot 45 m to its side
        self.assertIn('did=place a=302 b=302', row)
        self.assertIn('mid=104300/0/65997 spot=104255/10/65991', row)
        self.assertIn('signal:x4lan_goto_look:L302:-45/10/-12/0/0/-6', list(L.eval('calls').values()))
        plan = rc.film2p_plan(8460, 7300)
        self.assertEqual(plan[0][-2:], [[7795, 'aim_fire', 0], [7810, 'every', 30, 7900, [['rc_watch', 2, 2, [-45, 10, -6], [0, 0, -6]]]]])
        self.assertIn([300, 'every', 30, 7780, [['rc_drive', '', 7300]]], plan[0])      # slot 1's drive ends after its repair
        self.assertEqual(plan[1], rc.satellite_plan(8460, repair_not_before=7750))      # slot 2's get-up 450 ticks later
        # a closer side view (the showcase, 29 Nov: at 45 m the pair was small): 15 m off the midpoint of satellite and suit
        self.assertEqual(rc.film2p_plan(8460, 7300, spot=(-15, 3, -6))[0][-1][4], [['rc_watch', 2, 2, [-15, 3, 0], [0, 0, -6]]])

    def test_an_objective_the_autopilot_left_out_of_reach_is_reached_by_placement(self):
        L = self.L
        L.execute("state.objective='Check on your wingmate';state.distance=761")
        self.assertIn('did=fly', L.eval("RC.drive(tools,nil,100)"))
        self.assertIn('did=fly', L.eval("RC.drive(tools,nil,200)"))          # not yet RETRY ticks without progress
        self.assertIn('did=place_near', L.eval("RC.drive(tools,nil,340)"))
        self.assertIn('signal:g,x4lan_goto,L55,300', list(L.eval('calls').values()))
        L.execute("state.distance=300")
        self.assertIn('did=fly', L.eval("RC.drive(tools,nil,700)"))          # inside the step's reach: nothing more

    def test_the_left_ship_is_logged_from_the_get_up(self):
        L = self.L
        self.assertEqual(L.eval("RC.ship_state(tools)"), 'ship=none')
        L.execute("state.objective='Repair the satellite';state.distance=300")
        L.eval("RC.drive(tools,nil,300)")                             # the get-up: the ship the player sits in
        L.execute("C.GetNumOrders=function() return 0 end;C.IsFlightAssistActive=function() return true end")
        text = L.eval("RC.ship_state(tools)")
        self.assertTrue(text.startswith('ship=5ULL speed='), text)
        self.assertIn('pos=0.0,0.0,0.0', text)
        self.assertIn('orders=0', text)
        self.assertIn('fa=1 ap=0', text)
        self.assertNotIn(' ', text.split('ai=')[1].split(' orders=')[0])

    def test_the_story_not_an_upkeep_job(self):
        self.L.execute("table.insert(missions,1,{id='5',name='Acquire Captain',owner=2,kind='upkeep'})")
        self.assertEqual(self.L.eval("RC.own_mission(tools).id"), '11')

    def test_mission_manager_opens_the_maps_mission_mode(self):
        self.assertEqual(self.L.eval("RC.mm(tools,'open')"), 'opened')
        self.assertEqual(self.L.eval('calls[1]'), 'open:MapMenu:mission')



class GameFolder(unittest.TestCase):
    """x4ls play's --game from X4LS_PLAY_GAME (2 Dec: the pinned 9.00 install after Steam's update)."""
    def test_from_the_environment(self):
        self.assertEqual(rc.game_args({'X4LS_PLAY_GAME': 'C:/x4-900-pinned'}), ['--game', 'C:/x4-900-pinned'])
        self.assertEqual(rc.game_args({'X4LS_PLAY_GAME': ''}), [])
        self.assertEqual(rc.game_args({}), [])
        with mock.patch.dict(os.environ, {'X4LS_PLAY_GAME': 'D:/x4'}):
            self.assertEqual(rc.game_args(), ['--game', 'D:/x4'])

if __name__ == '__main__':
    unittest.main()


class Colours(unittest.TestCase):
    """release_check.py colours (native_gate_player_colours): the plans and the verdict on synthetic logs (no X4)."""

    def test_the_plans(self):
        core = (ROOT / 'tools/dev/native_gate_ui_replay_core.lua').read_text(encoding='utf-8')
        for players in (2, 3):
            plans = [rc.colours_plan(k, players) for k in range(1, players + 1)]
            for k, plan in enumerate(plans, 1):
                self.assertEqual([e[0] for e in plan], sorted(e[0] for e in plan))
                for e in plan:   # every op is one the core (or its release-check scripts) runs
                    self.assertTrue(("op=='%s'" % e[1]) in core or ("'%s'" % e[1]) in core, e)
                looks = {e[0] for e in plan if e[1] == 'colour_look'}
                self.assertTrue(set(rc.COLOUR_STAGES) <= looks, k)
                self.assertEqual([e[2] for e in plan if e[1] == 'target_slot'], [2 if k == 1 else 1])
            # the fixture in every plan at the same ticks (canonical by its UI event), never moving slot 1
            faces = [[e for e in plan if e[1] == 'slot_face'] for plan in plans]
            self.assertTrue(all(f == faces[0] for f in faces))
            self.assertEqual(sorted(e[2] for e in faces[0]), list(range(2, players + 1)))
            self.assertTrue(all(e[3] == 1 for e in faces[0]))

    def test_the_verdict(self):
        status = ('armed=1 set=3 sets=2 checks=12728 injected=1 failed=0 hud=1 rel=739 held=0 map=1505 kept=0 why=-')
        with tempfile.TemporaryDirectory() as run:
            for k, other in ((1, 2), (2, 1)):
                write(run, 'client%d/x4log.txt' % k, '\n'.join([
                    '[=ERROR=] 1.00 [X4LAN] NATIVE_GATE PLAYER_COLOURS_ARMED colours=4dff4d armed=1 set=0',
                    '[X4LAN] NATIVE_GATE PLAYER_COLOURS_SET tick=405 slot=%d objects=3 codes=%d=3 set=1 ids=1:%d' % (k, other, other),
                    '[X4LAN] NATIVE_GATE UI_REPLAY_SCRIPT tick=1000 op=colour_look ok=true result=status=[%s] slot1=5/map=77,255,77 slot2=6/map=0,149,255' % status,
                    '[X4LAN] NATIVE_GATE WORLD_HASH tick=900 hash=abc']) + '\n')
            logs = {1: Path(run) / 'client1/x4log.txt', 2: Path(run) / 'client2/x4log.txt'}
            report = rc.Report('colours')
            rc.colours_verdict(report, logs, 2, run)
            text = report.text()
            for k in (1, 2):
                self.assertIn('PASS  client %d: target system entries' % k, text)
                self.assertIn('PASS  client %d: HUD, radar and map answers' % k, text)
                self.assertIn('PASS  client %d: every other player, never its own' % k, text)
            self.assertIn('client 1 map lists: slot1=5/map=77,255,77 slot2=6/map=0,149,255', text)
            # a client that also coloured its own slot fails
            p = logs[2]
            p.write_text(p.read_text() + '[X4LAN] NATIVE_GATE PLAYER_COLOURS_SET tick=420 slot=2 objects=1 codes=2=1 set=1 ids=1:2\n')
            report = rc.Report('colours')
            rc.colours_verdict(report, logs, 2, run)
            self.assertIn('FAIL  client 2: every other player, never its own', report.text())
