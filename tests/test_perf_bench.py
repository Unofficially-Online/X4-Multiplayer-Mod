"""Unit tests for tools/dev/perf_bench.py.

Synthetic/offline tests only: made-up log rows, relay JSON artifacts, host-load snapshots,
and --dry-run command generation (no X4 launched). Real-game performance and 0-desync / 0-error
verification require live 2-client runs on heavy-battle and busy-station saves.
"""
import argparse
import gzip
import importlib.util
import io
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest
from contextlib import redirect_stdout
from unittest import mock

ROOT = Path(__file__).resolve().parents[1]
SPEC = importlib.util.spec_from_file_location('perf_bench', ROOT / 'tools/dev/perf_bench.py')
pb = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(pb)


def load_options():
    """The option rules a play overlay must pass (tools/dev/check_gate_options.py)."""
    spec = importlib.util.spec_from_file_location('check_gate_options', ROOT / 'tools/dev/check_gate_options.py')
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def write_text(base: Path, rel: str, text: str) -> Path:
    path = Path(base) / rel
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(text, encoding='utf-8')
    return path


def make_synthetic_run(
    root: Path,
    *,
    sim_base: int = 28000,
    rate_x100: int = 5850,
    busy_us: int = 21000,
    pass_us: int = 8000,
    join_wait_us: int = 4500,
    load_time_s: float = 42.5,
    rate_transitions: list[tuple[int, int, int, int, str]] | None = None,
    hitches: list[tuple[int, int, str, str]] | None = None,
    errors_text: str = '',
    status_row_cut: bool = False,
    desync_count: int = 0,
    clock_splits: int = 0,
    host_samples: list[dict] | None = None,
    ticks_end: int = 1200,
) -> Path:
    """Build a realistic synthetic 2-client x4ls run directory."""
    run_dir = Path(root)
    run_dir.mkdir(parents=True, exist_ok=True)

    for slot in (1, 2):
        lines = [
            '[Init   ] 0.00 Entering startmenu in 9.00 (634655)',
            f'[=ERROR=] 0.00 [X4LAN] NATIVE_GATE ARMED slot=p{slot} hash_scope=battle',
            # Tick 0 with sentinel probe_us=-1 (must be ignored in probe_us distribution)
            '[=ERROR=] 0.03 [X4LAN] NATIVE_GATE FRAME_TIMING tick=0 frames=0 wait_us=500 frame_us=35000 '
            'outside_us=4000 pre_us=1200 join_us=300 checks_us=400 sim_us=30000 probe_us=-1 '
            'slot10_us=3500 sim_rest_us=26500 rframes=0 rframe_us=0',
            # Tick 60 uninitialized midstep (window_n=0, rate_x100=0 -> must be skipped)
            '[X4LAN] NATIVE_GATE RENDER_MIDSTEP tick=60 armed=1 installed=1 busy_us=15000 '
            'busy_mean_us=15000 rate_x100=0 window_n=0',
        ]
        # Warmup + measured ticks
        for i, t in enumerate(range(100, ticks_end + 1, 20)):
            offset = (i % 10) * 500 + (slot - 1) * 400
            sim = sim_base + offset
            outside = 2000 + (i % 5) * 200
            slot10 = 3200 + (i % 4) * 150
            pre = 900 + (i % 5) * 50
            checks = 350 + (i % 3) * 25
            join = 250 + (i % 4) * 40
            wait = 150 + (i % 6) * 30
            probe = 1400 + (i % 5) * 60
            lines.append(
                f'[=ERROR=] {t / 30:.2f} [X4LAN] NATIVE_GATE FRAME_TIMING tick={t} frames={t} '
                f'wait_us={wait} frame_us={sim + pre + wait} outside_us={outside} '
                f'pre_us={pre} created_us=200 join_us={join} checks_us={checks} '
                f'capture_us=0 sim_us={sim} probe_us={probe} slot10_us={slot10} '
                f'sim_rest_us={sim - slot10} rframes=1 rframe_us=16500'
            )
        for i, t in enumerate(range(600, ticks_end + 1, 60)):
            r_x100 = rate_x100 - (i % 4) * 50 + (slot - 1) * 25
            b_us = busy_us + (i % 4) * 600
            lines.append(
                f'[X4LAN] NATIVE_GATE RENDER_MIDSTEP tick={t} armed=1 installed=1 stage=run why=ok '
                f'busy_us={b_us} busy_mean_us={busy_us} rate_x100={r_x100} window_n=30'
            )
            # Duplicate inner tick= (t-1) just like real TRAVEL_DETERMINISM rows!
            p_us = pass_us + (i % 5) * 400
            jw_us = join_wait_us + (i % 5) * 250
            lines.append(
                f'[X4LAN] NATIVE_GATE TRAVEL_DETERMINISM tick={t} armed=1 installed=1 tick={t - 1} '
                f'passes={t} batches=14 agents=320 pass_us={p_us} max_us=18000 '
                f'join_pre_us=700 join_wait_us={jw_us} join_post_us=200'
            )
        if status_row_cut and slot == 1:
            lines.append(
                '[X4LAN] NATIVE_GATE PATH_DETERMINISM tick=660 armed=1 ...CUT'
            )
            lines.append(
                '[X4LAN] NATIVE_GATE ERROR STATUS_ROW_CUT name=PATH_DETERMINISM tick=660 bytes=1023 '
                'seen=1 cuts=3 names=path_determinism_status:3 more=0 '
                '(the row did not fit its buffer in the gate: cut there, the session goes on)'
            )
        lines.append(f'[X4LAN] NATIVE_GATE STOP slot=p{slot} completed={ticks_end} reason=1 restored=1')
        write_text(run_dir, f'client{slot}/engine-output.log', '\n'.join(lines) + '\n')

    # Relay log
    relay_lines = [
        'NATIVE_GATE RELAY TICK_DYNAMIC min=20 max=60 start=30 lead=20 frames=0 gentle=1',
        'NATIVE_GATE RELAY LATENCY round_trip_ms=0',
        'NATIVE_GATE RELAY READY',
        'NATIVE_GATE tick=0 failure=none done=False',
    ]
    transitions = rate_transitions or []
    for epoch, from_tick, old_hz, new_hz, why in transitions:
        relay_lines.append(
            f'NATIVE_GATE RATE epoch={epoch} from={from_tick} hz={old_hz}->{new_hz} why={why} '
            f'slot=2 busy_ms=34.2 frame_ms=2.1 share=1.05 room_hz={new_hz} measured_hz=26.5 '
            f'released={from_tick - 21} permitted={from_tick - 20} frames=0 gentle=1'
        )
    for tick, gap_ms, kind, held in (hitches or []):
        relay_lines.append(
            f'NATIVE_GATE HITCH tick={tick} gap_ms={gap_ms} kind={kind} held_by={held} late=1:+10,2:+{gap_ms}'
        )
    if desync_count:
        relay_lines.append(
            f'NATIVE_GATE DESYNC tick=900 slots=2 first=900 mismatches={desync_count}'
        )
    if clock_splits:
        relay_lines.append(
            f'NATIVE_GATE CLOCK_SPLIT tick=960 why=native_clock_mismatch_tick_960 splits={clock_splits}'
        )
    diverged_tail = f' first_mismatch=900 mismatches={desync_count}' if desync_count else ''
    relay_lines.append(f'NATIVE_GATE tick={ticks_end} failure=none done=True{diverged_tail}')
    write_text(run_dir, 'relay.log', '\n'.join(relay_lines) + '\n')

    # Input journal released_at stamps (28.0 steps/sec achieved)
    journal_lines = [
        json.dumps({'tick': t, 'released_at': round(1000.0 + t / 28.0, 6), 'rows': {}})
        for t in range(0, ticks_end + 1, 10)
    ]
    write_text(run_dir, 'native-inputs.jsonl', '\n'.join(journal_lines) + '\n')

    # errors.log
    write_text(run_dir, 'errors.log', errors_text)

    # desync-status.json
    write_text(run_dir, 'desync-status.json', json.dumps({
        'tick': ticks_end,
        'desync': desync_count > 0,
        'diverged_now': desync_count > 0,
        'first_mismatch': 900 if desync_count else None,
        'mismatches': desync_count,
        'keep_going': True,
        'clock_splits': clock_splits,
        'first_clock_split': 960 if clock_splits else None,
        'failure': None,
        'done': True,
    }))

    # native-barrier.json (light checkpoint with list-typed clock_splits like real relay)
    write_text(run_dir, 'native-barrier.json', json.dumps({
        'clients': 2,
        'tick_hz': transitions[-1][3] if transitions else 30,
        'tick_rate': {
            'base': 30,
            'now': transitions[-1][3] if transitions else 30,
            'changes': [
                {'epoch': e, 'start': ft, 'from': oh, 'hz': nh, 'why': why, 'slot': 2}
                for e, ft, oh, nh, why in transitions
            ],
        },
        'verdict': 'diverged' if desync_count else 'pass',
        'failure': None,
        'first_digest_mismatch': 900 if desync_count else None,
        'digest_mismatch_count': desync_count,
        'clock_splits': [[960 + i, 'native_clock_mismatch'] for i in range(clock_splits)],
    }))

    # summary.json (includes a fake private path that MUST NOT leak into output JSON)
    write_text(run_dir, 'summary.json', json.dumps({
        'outcome': 'played',
        'tick': ticks_end,
        'snapshot': r'C:\Users\PrivateUser\Documents\Egosoft\X4\save\heavy_battle_save.xml.gz',
        'desync_ticks': desync_count,
        'first_desync': 900 if desync_count else None,
        'clock_splits': clock_splits,
        'errors': 1 if errors_text else 0,
    }))

    # bench-meta.json (live monotonic load time)
    write_text(run_dir, 'bench-meta.json', json.dumps({
        'scenario': 'heavy-battle',
        'label': 'baseline',
        'save_name': 'heavy_battle_save.xml.gz',
        'save_sha256': 'abcdef012345',
        'gate_dll_sha256': '112233445566',
        'launch_monotonic': 100.0,
        'tick0_monotonic': 100.0 + load_time_s,
        'load_time_s': load_time_s,
        'load_time_source': 'harness_monotonic',
    }))

    # bench-host-load.jsonl
    samples = host_samples if host_samples is not None else [
        {
            't': 1000.0, 'phase': 'preflight', 'tick': None, 'psutil_available': True,
            'logical_cpus': 16, 'total_cpu_pct': 4.0, 'available_ram_gb': 24.0, 'total_ram_gb': 32.0,
            'own_pids': [100], 'other_x4': [], 'heavy_processes': [], 'non_bench_host_cpu_pct': 2.5,
        },
        {
            't': 1030.0, 'phase': 'in_run', 'tick': 700, 'psutil_available': True,
            'logical_cpus': 16, 'total_cpu_pct': 45.0, 'available_ram_gb': 14.0, 'total_ram_gb': 32.0,
            'own_pids': [100, 200, 201], 'other_x4': [], 'heavy_processes': [], 'non_bench_host_cpu_pct': 3.1,
        },
    ]
    write_text(run_dir, 'bench-host-load.jsonl', '\n'.join(json.dumps(s) for s in samples) + '\n')
    return run_dir


class TestPercentiles(unittest.TestCase):
    def test_empty_and_single(self):
        self.assertIsNone(pb.percentile([], 50))
        self.assertEqual(pb.percentile([42.0], 50), 42.0)
        self.assertEqual(pb.percentile([42.0], 95), 42.0)
        empty = pb.summarize_series([])
        self.assertEqual(empty, {'count': 0, 'mean': None, 'p50': None, 'p90': None, 'p95': None, 'max': None})

    def test_linear_interpolation_quantiles(self):
        data = [100, 10, 90, 20, 80, 30, 70, 40, 60, 50]
        self.assertAlmostEqual(pb.percentile(data, 0), 10.0)
        self.assertAlmostEqual(pb.percentile(data, 50), 55.0)
        self.assertAlmostEqual(pb.percentile(data, 90), 91.0)
        self.assertAlmostEqual(pb.percentile(data, 95), 95.5)
        self.assertAlmostEqual(pb.percentile(data, 100), 100.0)

        summary = pb.summarize_series(data)
        self.assertEqual(summary['count'], 10)
        self.assertAlmostEqual(summary['mean'], 55.0)
        self.assertAlmostEqual(summary['p50'], 55.0)
        self.assertAlmostEqual(summary['p90'], 91.0)
        self.assertAlmostEqual(summary['p95'], 95.5)
        self.assertAlmostEqual(summary['max'], 100.0)

    def test_filters_non_finite_and_validates_p(self):
        vals = [10.0, float('nan'), 30.0, float('inf'), 20.0]
        self.assertAlmostEqual(pb.percentile(vals, 50), 20.0)
        with self.assertRaises(ValueError):
            pb.percentile([1, 2], -1)
        with self.assertRaises(ValueError):
            pb.percentile([1, 2], 101)


class TestClientLogParsing(unittest.TestCase):
    def test_frame_timing_midstep_travel_and_duplicate_tick_handling(self):
        with tempfile.TemporaryDirectory() as tmp:
            log = write_text(
                Path(tmp),
                'client1/x4ls-c1.log',
                '\n'.join([
                    # Tick 0: probe_us=-1 sentinel excluded; warmup_ticks=0 tests inclusion
                    '[=ERROR=] 0.03 [X4LAN] NATIVE_GATE FRAME_TIMING tick=0 sim_us=10000 outside_us=1000 '
                    'pre_us=500 checks_us=100 join_us=50 wait_us=20 probe_us=-1 slot10_us=1500',
                    '[=ERROR=] 2.00 [X4LAN] NATIVE_GATE FRAME_TIMING tick=60 sim_us=20000 outside_us=2000 '
                    'pre_us=600 checks_us=200 join_us=100 wait_us=40 probe_us=1200 slot10_us=2500',
                    '[=ERROR=] 4.00 [X4LAN] NATIVE_GATE FRAME_TIMING tick=120 sim_us=30000 outside_us=3000 '
                    'pre_us=700 checks_us=300 join_us=150 wait_us=60 probe_us=1400',  # missing slot10_us
                    # RENDER_MIDSTEP: uninitialized window_n=0 ignored; rate_x100 converted to Hz; explicit rate_hz works
                    '[X4LAN] NATIVE_GATE RENDER_MIDSTEP tick=60 armed=1 busy_us=18000 rate_x100=0 window_n=0',
                    '[X4LAN] NATIVE_GATE RENDER_MIDSTEP tick=120 armed=1 busy_us=20000 rate_x100=5550 window_n=20',
                    '[X4LAN] NATIVE_GATE RENDER_MIDSTEP tick=180 armed=1 busy_us=24000 rate_hz=61.25 window_n=30',
                    # TRAVEL_DETERMINISM with duplicate inner tick=59 (must keep outer tick=60!)
                    '[X4LAN] NATIVE_GATE TRAVEL_DETERMINISM tick=60 armed=1 tick=59 pass_us=7000 join_wait_us=3000',
                    # TRAVEL_DET alias
                    '[X4LAN] NATIVE_GATE TRAVEL_DET tick=120 pass_us=11000 join_wait_us=5000',
                ]) + '\n',
            )
            parsed = pb.parse_client_log(log, warmup_ticks=60)
            # Tick 0 skipped by warmup=60 -> 2 FRAME_TIMING rows
            self.assertEqual(parsed['rows']['frame_timing_total'], 3)
            self.assertEqual(parsed['rows']['frame_timing_measured'], 2)
            self.assertAlmostEqual(parsed['frame_timing']['sim_us']['p50'], 25000.0)
            self.assertAlmostEqual(parsed['frame_timing']['outside_us']['max'], 3000.0)
            # slot10_us only present on tick 60 (tick 120 omitted it -> count == 1, NOT injected as 0)
            self.assertEqual(parsed['frame_timing']['slot10_us']['count'], 1)
            self.assertAlmostEqual(parsed['frame_timing']['slot10_us']['p50'], 2500.0)
            self.assertEqual(parsed['frame_timing']['probe_us']['count'], 2)
            self.assertAlmostEqual(parsed['frame_timing']['probe_us']['p50'], 1300.0)

            # RENDER_MIDSTEP: tick 60 rate_x100=0 skipped (window_n=0), leaving 55.5 and 61.25
            self.assertEqual(parsed['render_midstep']['rate_hz']['count'], 2)
            self.assertAlmostEqual(parsed['render_midstep']['rate_hz']['p50'], 58.375)
            self.assertEqual(parsed['render_midstep']['busy_us']['count'], 3)
            self.assertAlmostEqual(parsed['render_midstep']['busy_us']['p50'], 20000.0)

            # TRAVEL_DETERMINISM kept outer tick=60 (NOT inner tick=59 which would have failed warmup=60!)
            self.assertEqual(parsed['travel_det']['pass_us']['count'], 2)
            self.assertAlmostEqual(parsed['travel_det']['pass_us']['p50'], 9000.0)
            self.assertAlmostEqual(parsed['travel_det']['join_wait_us']['p50'], 4000.0)

    def test_probe_us_negative_sentinel_excluded_at_warmup_zero(self):
        with tempfile.TemporaryDirectory() as tmp:
            log = write_text(
                Path(tmp),
                'client1/engine-output.log',
                '[X4LAN] NATIVE_GATE FRAME_TIMING tick=0 sim_us=12000 probe_us=-1\n'
                '[X4LAN] NATIVE_GATE FRAME_TIMING tick=1 sim_us=14000 probe_us=900\n',
            )
            parsed = pb.parse_client_log(log, warmup_ticks=0)
            self.assertEqual(parsed['frame_timing']['sim_us']['count'], 2)
            self.assertEqual(parsed['frame_timing']['probe_us']['count'], 1)
            self.assertAlmostEqual(parsed['frame_timing']['probe_us']['p50'], 900.0)

    def test_status_row_cuts_and_gzip_discovery(self):
        with tempfile.TemporaryDirectory() as tmp:
            p = Path(tmp) / 'client2' / 'engine-output.log.gz'
            p.parent.mkdir(parents=True)
            content = (
                '[X4LAN] NATIVE_GATE PATH_DETERMINISM tick=120 armed=1 ...CUT\n'
                '[X4LAN] NATIVE_GATE ERROR STATUS_ROW_CUT name=PATH_DETERMINISM tick=120 bytes=1023 '
                'seen=1 cuts=5 names=path_determinism_status:5 more=0 (cut)\n'
            )
            with gzip.open(p, 'wt', encoding='utf-8') as f:
                f.write(content)
            found = pb.discover_client_logs(Path(tmp))
            self.assertEqual(found, {2: p})
            parsed = pb.parse_client_log(p, warmup_ticks=0)
            self.assertEqual(parsed['status_row_cuts'], 5)
            self.assertEqual(parsed['status_row_cut_details']['gate_cuts_max'], 5)
            self.assertEqual(parsed['status_row_cut_details']['cut_marker_lines'], 1)
            self.assertEqual(parsed['status_row_cut_details']['names']['path_determinism_status'], 5)


class TestRelayAndRunAggregation(unittest.TestCase):
    def test_tick_weighted_target_hz_piecewise_segments(self):
        # Constant rate: 30 Hz
        self.assertAlmostEqual(pb.compute_tick_weighted_target_hz(30, [], 0, 999), 30.0)

        # 0..399 (400 ticks @ 30 Hz), 400..999 (600 ticks @ 25 Hz) -> 27.0 Hz
        trs = [{'epoch': 1, 'from_tick': 400, 'new_hz': 25}]
        self.assertAlmostEqual(pb.compute_tick_weighted_target_hz(30, trs, 0, 999), 27.0)

        # Window starts AFTER transition (600..999 -> all 400 ticks @ 25 Hz)
        self.assertAlmostEqual(pb.compute_tick_weighted_target_hz(30, trs, 600, 999), 25.0)

        # Multi-transition including before start, inside window, at end_tick, and past end_tick
        trs2 = [
            {'epoch': 1, 'from_tick': 200, 'new_hz': 25},
            {'epoch': 2, 'from_tick': 700, 'new_hz': 35},
            {'epoch': 3, 'from_tick': 999, 'new_hz': 45},
            {'epoch': 4, 'from_tick': 1500, 'new_hz': 20},  # past end_tick -> ignored
        ]
        # Window 600..999 (400 ticks): 600..699 (100 @ 25), 700..998 (299 @ 35), 999 (1 @ 45)
        expected = (100 * 25 + 299 * 35 + 1 * 45) / 400.0
        self.assertAlmostEqual(pb.compute_tick_weighted_target_hz(30, trs2, 600, 999), expected)

    def test_relay_rate_dedup_and_slot_dash(self):
        relay_text = (
            'NATIVE_GATE RELAY TICK_DYNAMIC min=20 max=60 start=30 lead=20\n'
            'NATIVE_GATE RATE epoch=1 from=500 hz=30->25 why=behind slot=- busy_ms=None frame_ms=None '
            'share=None room_hz=25 measured_hz=23.5 released=479 permitted=480 frames=0 gentle=1\n'
        )
        barrier = {
            'tick_rate': {
                'base': 30,
                'now': 25,
                'changes': [
                    {'epoch': 1, 'start': 500, 'from': 30, 'hz': 25, 'why': 'behind', 'slot': None},
                    {'epoch': 2, 'start': 900, 'from': 25, 'hz': 28, 'why': 'up', 'slot': 1},
                ],
            }
        }
        info = pb.parse_relay_rate_transitions(relay_text, barrier)
        self.assertEqual(info['base_hz'], 30)
        self.assertEqual(info['final_hz'], 28)
        self.assertEqual(info['transition_count'], 2)
        self.assertIsNone(info['transitions'][0]['slot'])
        self.assertIsNone(info['transitions'][0]['busy_ms'])
        self.assertEqual(info['transitions'][1]['new_hz'], 28)

    def test_load_time_from_meta_and_log_rollover(self):
        with tempfile.TemporaryDirectory() as tmp:
            d1 = Path(tmp) / 'iso'
            write_text(
                d1,
                'bench-runner.log',
                '2026-12-20T01:00:00.250Z BENCH_LAUNCH\n'
                '2026-12-20T01:00:48.750Z BENCH_TICK0\n',
            )
            lt1 = pb.parse_load_time(d1)
            self.assertAlmostEqual(lt1['load_time_s'], 48.5)
            self.assertEqual(lt1['source'], 'log_iso:bench-runner.log')

            # Midnight rollover HH:MM:SS
            d2 = Path(tmp) / 'hms'
            write_text(
                d2,
                'launcher.log',
                '23:59:40.0 client 1: pid 4242, profile 45850\n'
                '00:00:15.5 NATIVE_GATE tick=0 failure=none done=False\n',
            )
            lt2 = pb.parse_load_time(d2)
            self.assertAlmostEqual(lt2['load_time_s'], 35.5)

            # Empty dir -> honest None
            d3 = Path(tmp) / 'empty'
            d3.mkdir()
            lt3 = pb.parse_load_time(d3)
            self.assertIsNone(lt3['load_time_s'])
            self.assertIsNone(lt3['source'])

    def test_full_run_aggregation_and_path_hygiene(self):
        with tempfile.TemporaryDirectory() as tmp:
            run_dir = make_synthetic_run(
                Path(tmp) / '20261220-010000',
                rate_transitions=[(1, 800, 30, 25, 'down'), (2, 1000, 25, 28, 'up')],
                hitches=[(200, 600, 'every', '1,2'), (900, 820, 'slot', '2')],
                errors_text='01:02:03 client1 ERROR something\n',
                status_row_cut=True,
                desync_count=2,
                clock_splits=3,
            )
            rep = pb.aggregate_run(run_dir, warmup_ticks=600)
            self.assertTrue(rep['measured'])
            self.assertEqual(rep['metadata']['save_name'], 'heavy_battle_save.xml.gz')
            # Never leaks private user directory path into serialized JSON!
            raw_json = json.dumps(rep)
            self.assertNotIn('PrivateUser', raw_json)

            self.assertAlmostEqual(rep['load_time']['load_time_s'], 42.5)
            self.assertEqual(set(rep['clients'].keys()), {'1', '2'})
            for field in pb.FRAME_TIMING_FIELDS:
                self.assertGreater(rep['clients']['1']['frame_timing'][field]['count'], 0)
            self.assertEqual(rep['relay']['rate_transition_count'], 2)
            # Measured ticks 600..1200 (601 ticks): 600..799 (200 @ 30), 800..999 (200 @ 25), 1000..1200 (201 @ 28)
            expected_tw = (200 * 30 + 200 * 25 + 201 * 28) / 601.0
            self.assertAlmostEqual(rep['relay']['tick_weighted_target_hz'], expected_tw, places=3)
            self.assertAlmostEqual(rep['relay']['achieved_tps'], 28.0, places=2)
            self.assertEqual(rep['relay']['hitches']['total_count'], 2)
            self.assertEqual(rep['relay']['hitches']['in_window_count'], 1)
            self.assertEqual(rep['relay']['hitches']['max_gap_ms'], 820)
            self.assertGreater(rep['relay']['errors_log_bytes'], 0)
            self.assertEqual(rep['relay']['status_row_cuts'], 3)
            self.assertEqual(rep['relay']['desync_count'], 2)
            self.assertEqual(rep['relay']['clock_splits_count'], 3)
            self.assertEqual(rep['host_load']['status'], 'CLEAN')

    def test_desync_not_double_counted_across_relay_and_desyncs_log(self):
        with tempfile.TemporaryDirectory() as tmp:
            d = Path(tmp) / '20261220-020000'
            line = 'NATIVE_GATE DESYNC tick=500 slots=2 first=500 mismatches=1\n'
            write_text(d, 'relay.log', line + 'NATIVE_GATE tick=510 failure=none done=True\n')
            write_text(d, 'desyncs.log', '02:00:05 ' + line)
            rep = pb.aggregate_run(d, warmup_ticks=0)
            self.assertEqual(rep['relay']['desync_count'], 1)
            self.assertEqual(rep['relay']['first_desync_tick'], 500)


class TestHostLoadTagging(unittest.TestCase):
    def test_clean_host_ignores_own_x4_and_idle(self):
        snap, _ = pb.sample_host_snapshot(
            own_pids={1001, 1002},
            phase='in_run',
            tick=800,
            logical_cpus=16,
            total_cpu_pct=42.0,
            available_ram_gb=12.0,
            total_ram_gb=32.0,
            process_rows=[
                {'pid': 0, 'name': 'System Idle Process', 'core_pct': 900.0},
                {'pid': 1001, 'name': 'X4.exe', 'core_pct': 250.0},
                {'pid': 1002, 'name': 'X4.exe', 'core_pct': 240.0},
                {'pid': 500, 'name': 'explorer.exe', 'core_pct': 4.0},
            ],
        )
        verdict = pb.evaluate_host_load([snap])
        self.assertEqual(verdict['status'], 'CLEAN')
        self.assertTrue(verdict['is_clean'])
        self.assertEqual(verdict['flags'], [])
        self.assertEqual(verdict['other_x4_max'], 0)

    def test_other_x4_and_heavy_processes_flagged_noisy(self):
        snap, _ = pb.sample_host_snapshot(
            own_pids={1001, 1002},
            phase='in_run',
            tick=800,
            logical_cpus=16,
            total_cpu_pct=85.0,
            available_ram_gb=2.5,
            total_ram_gb=32.0,
            process_rows=[
                {'pid': 1001, 'name': 'X4.exe', 'core_pct': 200.0},
                {'pid': 9999, 'name': 'X4.exe', 'core_pct': 0.0},      # another X4 -> NOISY even at 0%
                {'pid': 7777, 'name': 'rustc.exe', 'core_pct': 20.0},  # known heavy >= 15%
                {'pid': 8888, 'name': 'shader_baker.exe', 'core_pct': 260.0},  # heavy + high non-bench CPU
            ],
        )
        verdict = pb.evaluate_host_load([snap])
        self.assertEqual(verdict['status'], 'NOISY')
        self.assertFalse(verdict['is_clean'])
        self.assertIn('other_x4_running', verdict['flags'])
        self.assertIn('heavy_concurrent_processes', verdict['flags'])
        self.assertIn('high_non_bench_cpu', verdict['flags'])
        self.assertIn('low_available_memory', verdict['flags'])
        names = [p['name'] for p in verdict['offending_processes']]
        self.assertIn('X4.exe', names)
        self.assertIn('rustc.exe', names)
        self.assertIn('shader_baker.exe', names)

    def test_release_check_cpu_fallback_and_unknown(self):
        # Empty -> UNKNOWN
        self.assertEqual(pb.evaluate_host_load([])['status'], 'UNKNOWN')
        # release-check-cpu with another X4 -> NOISY
        v_noisy = pb.evaluate_host_load(
            [],
            release_check_cpu_rows=[{'t': 1.0, 'tick': 700, 'cpu': {'1': 10.0}, 'others': [8888]}],
        )
        self.assertEqual(v_noisy['status'], 'NOISY')
        self.assertEqual(v_noisy['flags'], ['other_x4_running'])
        # release-check-cpu with 0 other X4 -> UNKNOWN (general processes were not sampled)
        v_partial = pb.evaluate_host_load(
            [],
            release_check_cpu_rows=[{'t': 1.0, 'tick': 700, 'cpu': {'1': 10.0}, 'others': []}],
        )
        self.assertEqual(v_partial['status'], 'UNKNOWN')
        self.assertEqual(v_partial['other_x4_max'], 0)

    def test_repeat_aggregation_marks_noisy_if_any_repeat_noisy(self):
        with tempfile.TemporaryDirectory() as tmp:
            clean_dir = make_synthetic_run(Path(tmp) / 'r1', sim_base=28000)
            noisy_dir = make_synthetic_run(
                Path(tmp) / 'r2',
                sim_base=32000,
                host_samples=[{
                    't': 1000.0, 'phase': 'in_run', 'tick': 700, 'psutil_available': True,
                    'logical_cpus': 16, 'total_cpu_pct': 70.0, 'available_ram_gb': 16.0, 'total_ram_gb': 32.0,
                    'own_pids': [1], 'other_x4': [], 'non_bench_host_cpu_pct': 20.0,
                    'heavy_processes': [{'pid': 55, 'name': 'ffmpeg.exe', 'core_pct': 180.0, 'host_pct': 11.25, 'known_heavy': True}],
                }],
            )
            r1 = pb.aggregate_run(clean_dir, warmup_ticks=600)
            r2 = pb.aggregate_run(noisy_dir, warmup_ticks=600)
            combined = pb.aggregate_repeats([r1, r2], label='cand', scenario='heavy-battle')
            self.assertEqual(combined['repeats'], 2)
            self.assertEqual(combined['host_load']['status'], 'NOISY')
            self.assertFalse(combined['host_load']['is_clean'])
            self.assertIn('heavy_concurrent_processes', combined['host_load']['flags'])


class TestComparisonFormattingAndCLI(unittest.TestCase):
    def test_markdown_comparison_explicitly_measured_and_complete(self):
        with tempfile.TemporaryDirectory() as tmp:
            base_dir = make_synthetic_run(
                Path(tmp) / 'base',
                sim_base=30000,
                rate_x100=5200,
                busy_us=25000,
                pass_us=9500,
                join_wait_us=5200,
                load_time_s=45.0,
                rate_transitions=[(1, 700, 30, 25, 'down')],
                hitches=[(750, 700, 'slot', '2')],
            )
            cand_dir = make_synthetic_run(
                Path(tmp) / 'cand',
                sim_base=24000,
                rate_x100=5900,
                busy_us=19000,
                pass_us=7000,
                join_wait_us=3600,
                load_time_s=40.5,
                rate_transitions=[],
                hitches=[],
            )
            base_rep = pb.aggregate_run(base_dir, warmup_ticks=600, label='v0.27.2', scenario='heavy-battle')
            cand_rep = pb.aggregate_run(cand_dir, warmup_ticks=600, label='opt-pr', scenario='heavy-battle')
            md = pb.format_comparison_markdown(base_rep, cand_rep)

            # Explicit MEASURED labeling
            self.assertIn('(MEASURED)', md)
            self.assertIn('Baseline: v0.27.2 (MEASURED)', md)
            self.assertIn('Candidate: opt-pr (MEASURED)', md)
            self.assertNotIn('[!WARNING]', md)  # Both clean, 0 desyncs, 0 errors

            # All key metric rows present
            for token in (
                'Wall-clock load time (launch -> Tick 0)',
                '`tick_weighted_target_hz`',
                'Relay `RATE` transitions',
                'Relay hitches (in window)',
                '`errors.log` byte size',
                '`status_row_cuts`',
                'Desync count',
                '`clock_splits` count',
                'Host load sanity check',
                '### Client 1 — `FRAME_TIMING` (MEASURED, us)',
                '### Client 2 — `FRAME_TIMING` (MEASURED, us)',
                '`sim_us` p50', '`outside_us` p90', '`slot10_us` p95', '`pre_us` max',
                '`checks_us` p50', '`join_us` p95', '`wait_us` p90', '`probe_us` max',
                '### Client 1 — `RENDER_MIDSTEP` (MEASURED)',
                '`rate_hz` p50', '`rate_hz` p95', '`busy_us` p90', '`busy_us` max',
                '### Client 1 — `TRAVEL_DET` / `TRAVEL_DETERMINISM` (MEASURED, us)',
                '`pass_us` p50', '`pass_us` p95', '`join_wait_us` p50', '`join_wait_us` p95',
                '### Relay `RATE` Transition History (MEASURED)',
            ):
                self.assertIn(token, md)

    def test_markdown_warns_loudly_on_noisy_host_or_desync(self):
        with tempfile.TemporaryDirectory() as tmp:
            base_dir = make_synthetic_run(
                Path(tmp) / 'noisy_base',
                host_samples=[{
                    't': 1.0, 'phase': 'in_run', 'tick': 700, 'psutil_available': True,
                    'logical_cpus': 8, 'total_cpu_pct': 90.0, 'available_ram_gb': 12.0, 'total_ram_gb': 32.0,
                    'own_pids': [1], 'other_x4': [{'pid': 99, 'name': 'X4.exe', 'core_pct': 50.0, 'host_pct': 6.25}],
                    'heavy_processes': [], 'non_bench_host_cpu_pct': 6.25,
                }],
            )
            cand_dir = make_synthetic_run(Path(tmp) / 'bad_cand', desync_count=1, errors_text='err\n')
            md = pb.format_comparison_markdown(
                pb.aggregate_run(base_dir, warmup_ticks=600, label='base'),
                pb.aggregate_run(cand_dir, warmup_ticks=600, label='cand'),
            )
            self.assertIn('> [!WARNING]', md)
            self.assertIn('host load was NOISY', md)
            self.assertIn('other_x4_running', md)
            self.assertIn('session anomalies', md)

    def test_pair_spec_parsing_handles_windows_drive_letters(self):
        scen, b, c = pb._parse_pair_spec(r'busy-station=C:\tmp\base.json:D:\tmp\cand.json')
        self.assertEqual(scen, 'busy-station')
        self.assertEqual(str(b), r'C:\tmp\base.json')
        self.assertEqual(str(c), r'D:\tmp\cand.json')
        with self.assertRaises(ValueError):
            pb._parse_pair_spec('missing_equals')

    def test_cli_aggregate_compare_and_run_dry_run(self):
        with tempfile.TemporaryDirectory() as tmp:
            t = Path(tmp)
            r1 = make_synthetic_run(t / 'run_battle_base', sim_base=30000)
            r2 = make_synthetic_run(t / 'run_battle_cand', sim_base=25000)
            r3 = make_synthetic_run(t / 'run_station_base', sim_base=33000)
            r4 = make_synthetic_run(t / 'run_station_cand', sim_base=27000)

            out_b = t / 'battle_base.json'
            out_c = t / 'battle_cand.json'
            self.assertEqual(pb.main(['aggregate', str(r1), '--scenario', 'heavy-battle', '--label', 'base', '--out', str(out_b)]), 0)
            self.assertEqual(pb.main(['aggregate', str(r2), '--scenario', 'heavy-battle', '--label', 'cand', '--out', str(out_c)]), 0)

            md_out = t / 'multi.md'
            code = pb.main([
                'compare',
                '--pair', f'heavy-battle={out_b}:{out_c}',
                '--pair', f'busy-station={r3}:{r4}',
                '--out', str(md_out),
            ])
            self.assertEqual(code, 0)
            md_text = md_out.read_text(encoding='utf-8')
            self.assertIn('Multi-Scenario Lockstep Performance Comparison (MEASURED)', md_text)
            self.assertIn('`heavy-battle`', md_text)
            self.assertIn('`busy-station`', md_text)

            # Dry-run with sidecar -> auto-detects `x4ls continue` + windowed `x4ls play`
            save = write_text(t, 'battle.xml.gz', 'fake')
            write_text(t, 'battle.json', '{}')
            dll = write_text(t, 'x4lan_gate_64.dll', 'fake')
            buf = io.StringIO()
            with redirect_stdout(buf):
                dry_code = pb.main([
                    'run', '--scenario', 'heavy-battle', '--label', 'test',
                    '--save', str(save), '--gate-dll', str(dll),
                    '--minutes', '5', '--net-delay', '0', '--dry-run',
                ])
            self.assertEqual(dry_code, 0)
            out_s = buf.getvalue()
            self.assertIn('PREPARE:', out_s)
            self.assertIn('continue', out_s)
            self.assertIn('native_gate_frame_timing=true', out_s)
            self.assertIn('PLAY:', out_s)
            self.assertIn('--clients 2', out_s)
            self.assertIn('--close-when-over', out_s)
            self.assertIn('--never-focus', out_s)

    def test_dry_run_modes_and_fail_on_issues(self):
        with tempfile.TemporaryDirectory() as tmp:
            t = Path(tmp)
            dll = write_text(t, 'x4lan_gate_64.dll', 'fake')
            raw_save = write_text(t, 'megastation.xml.gz', 'fake')

            # raw_save mode -> build_play_overlay.py with --ships and --fixed-hz
            buf = io.StringIO()
            with redirect_stdout(buf):
                code = pb.main([
                    'run', '--scenario', 'busy-station', '--label', 'cand',
                    '--save', str(raw_save), '--gate-dll', str(dll),
                    '--ships', '00000000000ae79c,0000000000176ad5',
                    '--fixed-hz', '30', '--dry-run',
                ])
            self.assertEqual(code, 0)
            self.assertIn('build_play_overlay.py', buf.getvalue())
            self.assertIn('native_gate_tick_dynamic=false', buf.getvalue())
            self.assertIn('--ships 00000000000ae79c,0000000000176ad5', buf.getvalue())

            # session_dir mode -> reads session.json mode/players
            sdir = t / 'sess'
            write_text(sdir, 'session-save.xml.gz', 'fake')
            write_text(sdir, 'session.json', json.dumps({'players': 2, 'mode': 'factions'}))
            buf = io.StringIO()
            with redirect_stdout(buf):
                code = pb.main([
                    'run', '--scenario', 'busy-station', '--label', 'cand',
                    '--session-dir', str(sdir), '--gate-dll', str(dll), '--dry-run',
                ])
            self.assertEqual(code, 0)
            self.assertIn('--mode factions', buf.getvalue())

            # overlay mode -> skips PREPARE
            ov = t / 'ov'
            ov.mkdir()
            buf = io.StringIO()
            with redirect_stdout(buf):
                code = pb.main([
                    'run', '--scenario', 'heavy-battle', '--label', 'pre',
                    '--overlay', str(ov), '--snapshot', str(raw_save), '--dry-run',
                ])
            self.assertEqual(code, 0)
            self.assertNotIn('PREPARE:', buf.getvalue())
            self.assertIn('PLAY:', buf.getvalue())

            # aggregate --fail-on-issues returns 0 when clean, 1 on anomaly
            clean_run = make_synthetic_run(t / 'clean_run')
            bad_run = make_synthetic_run(t / 'bad_run', status_row_cut=True)
            self.assertEqual(pb.main(['aggregate', str(clean_run), '--fail-on-issues', '--out', str(t / 'c.json')]), 0)
            self.assertEqual(pb.main(['aggregate', str(bad_run), '--fail-on-issues', '--out', str(t / 'b.json')]), 1)

    def test_release_times_reordered_json_and_pace_fallback(self):
        with tempfile.TemporaryDirectory() as tmp:
            d = Path(tmp) / 'reordered'
            write_text(
                d,
                'native-inputs.jsonl',
                '{"rows":{},"released_at":100.0,"tick":600}\n'
                '{"rows":{},"released_at":120.0,"tick":1200}\n',
            )
            rt = pb.parse_release_times(d)
            self.assertEqual(rt, {600: 100.0, 1200: 120.0})
            self.assertAlmostEqual(pb.compute_achieved_tps(rt, '', 600, None), 30.0)

            # Without journal, falls back to relay PACE rows
            pace_log = (
                'NATIVE_GATE PACE ticks=1500 from=600 steps_per_s=25.0 '
                'p50_ms=40.0 p90_ms=45.0 p99_ms=52.0 max_ms=80 slips=1/0 held=-\n'
            )
            self.assertAlmostEqual(pb.compute_achieved_tps({}, pace_log, 600, None), 25.0)

    def test_execute_play_run_strict_host_load_and_mocked_load_time(self):
        with tempfile.TemporaryDirectory() as tmp:
            runs_root = Path(tmp) / 'runs'
            runs_root.mkdir()

            # Strict host-load refuses before spawning subprocess when preflight is NOISY
            noisy_snap = {
                't': 1.0, 'phase': 'preflight', 'tick': None, 'psutil_available': True,
                'logical_cpus': 16, 'total_cpu_pct': 80.0, 'available_ram_gb': 16.0, 'total_ram_gb': 32.0,
                'own_pids': [1], 'other_x4': [{'pid': 42, 'name': 'X4.exe', 'core_pct': 10.0, 'host_pct': 0.6}],
                'heavy_processes': [], 'non_bench_host_cpu_pct': 0.6,
            }
            noisy_verdict = pb.evaluate_host_load([noisy_snap])
            with mock.patch.object(pb, 'preflight_host_check', return_value=(noisy_snap, noisy_verdict)):
                with self.assertRaises(RuntimeError) as ctx:
                    pb.execute_play_run(
                        ['fake_cmd'], {}, runs_root=runs_root, strict_host_load=True, log=lambda _: None
                    )
            self.assertIn('other_x4_running', str(ctx.exception))

            # Clean mocked subprocess creates a run dir with tick=0 -> captures exact monotonic load_time_s
            clean_snap = {
                't': 1.0, 'phase': 'preflight', 'tick': None, 'psutil_available': True,
                'logical_cpus': 16, 'total_cpu_pct': 3.0, 'available_ram_gb': 20.0, 'total_ram_gb': 32.0,
                'own_pids': [1], 'other_x4': [], 'heavy_processes': [], 'non_bench_host_cpu_pct': 1.0,
            }
            clean_verdict = pb.evaluate_host_load([clean_snap])

            class FakeProc:
                pid = 54321

                def __init__(self):
                    self.returncode = None
                    self._polls = 0
                    self.stdout = io.StringIO('client 1: pid 1111, profile 45850\nclient 2: pid 2222, profile 45851\n')
                    self._run = runs_root / '20261220-030000'
                    write_text(self._run, 'relay.log', 'NATIVE_GATE tick=0 failure=none done=False\n')

                def poll(self):
                    self._polls += 1
                    if self._polls >= 2:
                        self.returncode = 0
                        return 0
                    return None

            with mock.patch.object(pb, 'preflight_host_check', return_value=(clean_snap, clean_verdict)), \
                 mock.patch.object(pb.subprocess, 'Popen', side_effect=lambda *a, **kw: FakeProc()), \
                 mock.patch.object(pb.time, 'sleep', return_value=None):
                run_dir = pb.execute_play_run(
                    ['fake_cmd'],
                    {'scenario': 'heavy-battle', 'label': 'cand', 'save_name': 'battle.xml.gz'},
                    runs_root=runs_root,
                    host_poll_s=60.0,
                    log=lambda _: None,
                )
            meta = json.loads((run_dir / 'bench-meta.json').read_text(encoding='utf-8'))
            self.assertIsNotNone(meta['load_time_s'])
            self.assertGreaterEqual(meta['load_time_s'], 0.0)
            self.assertEqual(meta['load_time_source'], 'harness_monotonic')
            self.assertTrue((run_dir / 'bench-runner.log').is_file())
            self.assertTrue((run_dir / 'bench-host-load.jsonl').is_file())


class TestBackgroundAndVersus(unittest.TestCase):
    def kit(self, base: Path, version: str) -> Path:
        write_text(base, 'release.json', json.dumps({'version': version}))
        write_text(base, 'native/x4lan_gate_64.dll', version)
        write_text(base, 'repo/tools/x4ls.py', '')
        return base

    def dry(self, *arguments: str) -> str:
        out = io.StringIO()
        with redirect_stdout(out):
            self.assertEqual(pb.main([*arguments, '--dry-run']), 0)
        return out.getvalue()

    def test_a_background_run_asks_for_the_same_pictures_as_a_window_in_front(self):
        with tempfile.TemporaryDirectory() as td:
            base = Path(td)
            save, dll = write_text(base, 'a.xml.gz', ''), write_text(base, 'g.dll', '')
            common = ('run', '--scenario', 's', '--label', 'l', '--save', str(save), '--gate-dll', str(dll))
            text = self.dry(*common, '--background', '--solo', '1', '--lanes', str(base / 'views'), '--set', 'native_gate_render_fps=240')
            self.assertIn('native_gate_render_background_fps=240', text)
            self.assertIn('--no-focus', text)
            self.assertIn('--solo 1', text)
            self.assertNotIn('--clients', text.split('PLAY:')[1])
            text = self.dry(*common)
            self.assertNotIn('native_gate_render_background_fps', text)
            self.assertIn('--never-focus', text)

    def test_a_background_run_without_extra_frames_asks_for_nothing_the_option_rules_refuse(self):
        # the overlay builder writes native_gate_render_fps=false unless told otherwise; the word on the background needs it on
        for settings, asked in (([], False), (['native_gate_render_fps=false'], False), (['native_gate_render_fps=240'], True),
                                (['native_gate_render_fps=240', 'native_gate_render_fps = false'], False)):
            args = pb.build_parser().parse_args(['run', '--scenario', 's', '--label', 'l', '--background', '--lanes', 'v',
                                                 *(word for item in settings for word in ('--set', item))])
            pb._complete(args)
            self.assertEqual(any('background_fps' in item for item in args.set), asked, settings)
        rules = load_options().check('X4LAN_CONFIG.native_gate_render_fps = false\nX4LAN_CONFIG.native_gate_render_background_fps = 240\n')[1]
        self.assertTrue([f for f in rules if 'render_background_fps' in f['rule']])

    def test_a_finished_overlay_that_draws_less_in_the_background_is_named(self):
        with tempfile.TemporaryDirectory() as td:
            config = Path(write_text(Path(td), 'ui/config.lua.append', 'X4LAN_CONFIG.native_gate_render_fps = false\n'))
            self.assertIsNone(pb.background_limit(Path(td)))
            config.write_text('X4LAN_CONFIG.native_gate_render_fps = 240\n', encoding='utf-8')
            self.assertIn('60 pictures a second', pb.background_limit(Path(td)))
            config.write_text('X4LAN_CONFIG.native_gate_render_fps = 240\nX4LAN_CONFIG.native_gate_render_background_fps = 240\n', encoding='utf-8')
            self.assertIsNone(pb.background_limit(Path(td)))
            self.assertIsNone(pb.background_limit(Path(td) / 'none'))

    def test_the_result_says_how_the_window_was_shown_and_a_mixed_comparison_is_refused_the_word_comparable(self):
        done = {'hidden_share': 0.97, 'chosen_by_the_person': 0}
        with tempfile.TemporaryDirectory() as td:
            run = make_synthetic_run(Path(td) / 'one')
            plain = pb.aggregate_run(run)
            meta = json.loads((run / 'bench-meta.json').read_text()) if (run / 'bench-meta.json').is_file() else {}
            (run / 'bench-meta.json').write_text(json.dumps({**meta, 'window_mode': 'background', 'background': done}))
            behind = pb.aggregate_run(run)
        self.assertEqual((plain['metadata']['window_mode'], behind['metadata']['window_mode']), ('visible', 'background'))
        text = pb.format_comparison_markdown(plain, behind)
        self.assertIn('NOT comparable', text)
        self.assertIn('background, 97 % hidden behind other windows', text)
        self.assertNotIn('NOT comparable', pb.format_comparison_markdown(behind, behind))
        both = pb.aggregate_repeats([behind, plain])
        self.assertEqual(both['metadata']['window_mode'], 'background+visible')

    def test_versus_plays_two_versions_in_turn_the_same_way_each_with_its_own_files(self):
        with tempfile.TemporaryDirectory() as td:
            base = Path(td)
            one, two = self.kit(base / 'one', '0.29.0.2'), self.kit(base / 'two', '0.30.0')
            save = write_text(base, 'a.xml.gz', '')
            text = self.dry('versus', '--a', str(one), '--b', str(two / 'repo'), '--save', str(save), '--solo', '1',
                            '--background', '--lanes', str(base / 'views'), '--set', 'native_gate_render_fps=240')
        self.assertIn('ORDER: a b b a a b', text)
        self.assertIn('PLAY a (0.29.0.2)', text)
        self.assertIn('PLAY b (0.30.0)', text)
        for name, kit in (('a', one), ('b', two)):
            play = next(line for line in text.splitlines() if line.startswith(f'PLAY {name}'))
            prepare = next(line for line in text.splitlines() if line.startswith(f'PREPARE {name}'))
            self.assertIn(str(kit / 'repo/tools/x4ls.py'), play)
            self.assertIn(str(kit / 'native/x4lan_gate_64.dll'), prepare)
            self.assertIn('native_gate_render_background_fps=240', prepare)
            self.assertIn('--no-focus', play)

    def test_an_installer_is_unpacked_once_and_not_installed(self):
        calls = []

        def run(command):
            calls.append(command)
            self.kit(Path(command[-1].split('=', 1)[1]) / 'LocalAppDataFolder/X4 Online', '0.30.0')
            return subprocess.CompletedProcess(command, 0)
        with tempfile.TemporaryDirectory() as td, redirect_stdout(io.StringIO()):
            msi, folder = write_text(Path(td), 'X4-Online-0.30.0.msi', ''), Path(td) / 'v'
            first = pb.unpack_msi(msi, folder, run)
            self.assertEqual(pb.unpack_msi(msi, folder, run), first)
            self.assertTrue((first / 'repo/tools/x4ls.py').is_file())
        self.assertEqual(len(calls), 1)
        self.assertEqual(calls[0][:2], ['msiexec', '/a'])   # an administrative unpack: no /i

    def test_a_tool_in_its_own_folder_takes_the_installed_ones_saves_and_x4_folder(self):
        from lockstep.launcher import game
        seen = []
        with tempfile.TemporaryDirectory() as td:
            base = Path(td).resolve()
            python = write_text(self.kit(base / 'installed', '1'), 'python/python.exe', '')
            write_text(base / 'installed', f'repo/.local/{game.SETTINGS_NAME}', json.dumps({'game': str(base / 'x4')}))
            with mock.patch.object(sys, 'executable', str(python)), \
                    mock.patch('lockstep.launcher.savedgames.scan', side_effect=lambda runs: seen.append(runs) or [{'save': 's.xml.gz'}]):
                self.assertEqual((pb.newest_save(), pb.chosen_game()), (Path('s.xml.gz'), base / 'x4'))
            self.assertEqual(seen, [base / 'installed' / 'repo' / '.local' / 'runs'])
            self.assertIsNone(pb.installed_repo(str(base / 'elsewhere' / 'python.exe')))

    def test_a_persons_benchmark_never_plays_in_x4_onlines_own_profiles(self):
        from lockstep.launcher import profile
        self.assertEqual(profile.ALL_PROFILES[pb.OWN_PROFILE], 45863)
        def used(command, given=None, clients=2, env=''):
            args = argparse.Namespace(command=command, background=False, first_profile=given, game=Path('x4'), save=None,
                                      set=[], lanes=Path('views'), clients=clients)
            with mock.patch.dict('os.environ', {'X4LS_FIRST_PROFILE': env}):
                pb._complete(args)
            return args.first_profile
        self.assertEqual([used('versus'), used('run'), used('run', 4), used('run', env='6')], [12, 12, 4, 6])
        for case in ({'given': 0}, {'given': 3}, {'env': '2'}, {'given': 19}, {'clients': 9}):   # the last two wrap round
            for command in ('run', 'versus'):
                with self.assertRaises(SystemExit, msg=(command, case)):
                    used(command, **case)
        with tempfile.TemporaryDirectory() as td, mock.patch.object(pb.subprocess, 'Popen') as popen, \
                mock.patch.object(pb, 'preflight_host_check', return_value=({}, {'is_clean': True})):
            with self.assertRaises(SystemExit):
                pb.execute_play_run(['x4ls'], {}, runs_root=Path(td), first_profile=0)
        popen.assert_not_called()

    def test_the_turns_table_says_when_there_is_no_clear_difference(self):
        def report(tps, sim, label):
            return {'metadata': {'label': label, 'window_mode': 'visible'}, 'host_load': {'status': 'CLEAN'},
                    'relay': {'achieved_tps': tps}, 'clients': {'1': {'frame_timing': {'sim_us': {'p50': sim}}}}}
        a = [report(30.0, 20000, 'A'), report(32.0, 21000, 'A')]
        b = [report(31.0, 15000, 'B'), report(33.0, 16000, 'B')]
        text = pb.format_turns(a[0], b[0], {'a': a, 'b': b}, ['a', 'b', 'b', 'a'])
        steps, ms, pictures = (next(line for line in text.splitlines() if line.startswith(f'| {key}'))
                               for key in ('steps a second', 'ms a step', 'pictures'))
        self.assertIn('+1.00 (no clear difference', steps)
        self.assertTrue(ms.endswith('| -5.00 |'), ms)
        self.assertIn('n/a', pictures)
        self.assertIn('Games in turn: A, B, B, A.', text)

    @unittest.skipUnless(os.name == 'nt', "Windows' own calls")
    def test_the_pcs_load_is_measured_without_psutil(self):
        with mock.patch.dict(sys.modules, {'psutil': None}):
            _, before = pb.sample_host_snapshot()
            snap, _ = pb.sample_host_snapshot(prev_cpu_times=before, elapsed_s=1.0)
        self.assertTrue(snap['psutil_available'])
        self.assertGreater(snap['available_ram_gb'], 0)
        self.assertGreaterEqual(snap['non_bench_host_cpu_pct'], 0)
        self.assertGreater(len(before), 10)
        self.assertIn(pb.evaluate_host_load([snap])['status'], ('CLEAN', 'NOISY'))


if __name__ == '__main__':
    unittest.main()
