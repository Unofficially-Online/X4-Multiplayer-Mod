"""Tests for client-side lifecycle & MSI performance profiling (perflog, MSI actions, reports, fleet analyzer)."""
import importlib.util
import io
import json
import os
from pathlib import Path
import sys
import tempfile
import threading
import time
import unittest
import zipfile

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / 'src'))
sys.path.insert(0, str(ROOT / 'tools'))
sys.path.insert(0, str(ROOT / 'tools/dev'))

from lockstep.launcher import inplace, perflog, rejoin, report, reportsummary, saves, steamplay
import analyze_lifecycle_perf as analyzer


class PerflogCoreTests(unittest.TestCase):
    def setUp(self):
        self._old_env = os.environ.get(perflog.ENV_SWITCH)
        os.environ.pop(perflog.ENV_SWITCH, None)
        perflog.set_run_dir(None)
        perflog.set_local_dir(None)

    def tearDown(self):
        if self._old_env is None:
            os.environ.pop(perflog.ENV_SWITCH, None)
        else:
            os.environ[perflog.ENV_SWITCH] = self._old_env
        perflog.set_run_dir(None)
        perflog.set_local_dir(None)

    def test_record_span_and_summarize(self):
        with tempfile.TemporaryDirectory() as tmp:
            run_dir = Path(tmp) / 'run1'
            run_dir.mkdir()
            perflog.set_run_dir(run_dir)
            perflog.record('host', 'upload_session', 2000.0, bytes=20_000_000, packed=True)
            perflog.record('host', 'upload_session', 4000.0, bytes=20_000_000, packed=True)
            perflog.record('load', 'load_to_tick0', 18500.0)
            with perflog.span('join', 'overlay_prepare', cache_hit=False):
                time.sleep(0.01)

            jsonl = run_dir / perflog.TIMINGS_FILE
            self.assertTrue(jsonl.is_file())
            events = perflog.read_events(jsonl)
            self.assertEqual(len(events), 4)
            rollup = perflog.summarize(jsonl)
            self.assertEqual(rollup['schema'], 1)
            self.assertEqual(rollup['events'], 4)
            cats = rollup['categories']
            self.assertIn('host', cats)
            up = cats['host']['phases']['upload_session']
            self.assertEqual(up['n'], 2)
            self.assertEqual(up['max_ms'], 4000.0)
            self.assertEqual(up['bytes'], 40_000_000)
            self.assertAlmostEqual(up['mb_s'], 6.358, places=2)
            self.assertIn('join', cats)
            self.assertEqual(cats['join']['phases']['overlay_prepare']['n'], 1)
            self.assertGreaterEqual(cats['join']['phases']['overlay_prepare']['p50_ms'], 0.0)

    def test_opt_out_env_disables_recording(self):
        with tempfile.TemporaryDirectory() as tmp:
            run_dir = Path(tmp) / 'run_off'
            run_dir.mkdir()
            perflog.set_run_dir(run_dir)
            os.environ[perflog.ENV_SWITCH] = '0'
            self.assertFalse(perflog.enabled())
            perflog.record('load', 'load_to_tick0', 1234.0)
            with perflog.span('host', 'fingerprint'):
                pass
            self.assertFalse((run_dir / perflog.TIMINGS_FILE).exists())

    def test_thread_safety_concurrent_writes(self):
        with tempfile.TemporaryDirectory() as tmp:
            run_dir = Path(tmp) / 'run_mt'
            run_dir.mkdir()
            perflog.set_run_dir(run_dir)
            errors = []

            def worker(tid):
                try:
                    for i in range(40):
                        perflog.record('save', 'periodic_save', float(100 + i), bytes=1024 * (tid + 1))
                except Exception as exc:   # noqa: BLE001
                    errors.append(exc)

            threads = [threading.Thread(target=worker, args=(t,)) for t in range(6)]
            for t in threads:
                t.start()
            for t in threads:
                t.join()

            self.assertEqual(errors, [])
            events = perflog.read_events(run_dir / perflog.TIMINGS_FILE)
            self.assertEqual(len(events), 240)

    def test_failsafe_on_unwritable_path(self):
        with tempfile.TemporaryDirectory() as tmp:
            # Make perf-timings.jsonl a directory so open(..., 'a') fails with IsADirectoryError / PermissionError
            run_dir = Path(tmp) / 'run_bad'
            (run_dir / perflog.TIMINGS_FILE).mkdir(parents=True)
            perflog.set_run_dir(run_dir)
            # Must swallow silently and never raise
            self.assertFalse(perflog.record('host', 'create_game', 50.0))
            with perflog.span('host', 'master_health'):
                pass

    def test_privacy_zero_pii_or_path_leakage(self):
        with tempfile.TemporaryDirectory() as tmp:
            run_dir = Path(tmp) / 'run_priv'
            run_dir.mkdir()
            perflog.set_run_dir(run_dir)
            perflog.record(
                'host', 'create_game', 250.0,
                cache_hit=True,
                players=4,
                start='x4ep1_gamestart_tutorial',
                # Adversarial PII fields that MUST be dropped
                path=r'C:\Users\Alice\Documents\Egosoft\X4',
                unix_path='/home/alice/x4/save.xml.gz',
                ip='192.168.1.42',
                public_ip='203.0.113.9',
                email='alice@example.com',
                invite='X4MP-192.168.1.42-5000-' + 'a' * 32,
                join_code='ABCD-EFGH',
                user='Alice',
                hostname='ALICE-PC',
                game_name='Secret Campaign',
                token='0123456789abcdef0123456789abcdef',
            )
            raw = (run_dir / perflog.TIMINGS_FILE).read_text(encoding='utf-8')
            for forbidden in ('Alice', 'alice', '192.168.1.42', '203.0.113.9', 'example.com',
                              'X4MP-', 'ABCD-EFGH', 'ALICE-PC', 'Secret Campaign', '0123456789abcdef'):
                self.assertNotIn(forbidden, raw)
            ev = json.loads(raw.strip())
            self.assertEqual(ev['cat'], 'host')
            self.assertEqual(ev['phase'], 'create_game')
            self.assertTrue(ev['cache_hit'])
            self.assertEqual(ev['players'], 4)
            self.assertEqual(ev['start'], 'x4ep1_gamestart_tutorial')


class MsiPerfTests(unittest.TestCase):
    def test_msi_time_parsing_and_midnight_rollover(self):
        self.assertEqual(perflog.parse_msi_time('14:32:05'), 14 * 3600 + 32 * 60 + 5)
        self.assertEqual(perflog.parse_msi_time('2:05:10 PM'), 14 * 3600 + 5 * 60 + 10)
        self.assertEqual(perflog.parse_msi_time('12:00:01 AM'), 1)
        self.assertEqual(perflog.msi_delta_ms('23:59:50', '00:00:15'), 25000.0)
        self.assertIsNone(perflog.parse_msi_time(''))

    def test_record_msi_install_and_post_updates(self):
        with tempfile.TemporaryDirectory() as tmp:
            kit = Path(tmp) / 'X4 Online'
            local = kit / 'repo' / '.local'
            local.mkdir(parents=True)
            (local / 'installed-version.txt').write_text('26.12.1000\n', encoding='utf-8')

            rc = steamplay.install_perf(kit, [
                '--version', '26.12.2000',
                '--upgrade', '{OLD-GUID}',
                '--files', '420',
                '--t-start', '10:00:00',
                '--t-stop', '10:00:03',
                '--t-keep', '10:00:05',
                '--t-files', '10:00:25',
            ])
            self.assertEqual(rc, 0)
            data = perflog.read_install_perf(local)
            self.assertIsNotNone(data)
            self.assertTrue(data['upgrade'])
            self.assertEqual(data['from_version'], '26.12.1000')
            self.assertEqual(data['to_version'], '26.12.2000')
            self.assertEqual(data['file_count'], 420)
            self.assertEqual(data['stages_ms']['stop_running'], 3000.0)
            self.assertEqual(data['stages_ms']['keep_sessions'], 2000.0)
            self.assertEqual(data['stages_ms']['install_files'], 20000.0)
            self.assertIn('msi_total', data['stages_ms'])

            # Post-MSI helper startup updates
            perflog.update_msi_post(local, 'steam_setup', 450.0)
            perflog.update_msi_post(local, 'helper_start', 820.0)
            updated = perflog.read_install_perf(local)
            self.assertEqual(updated['stages_ms']['steam_setup'], 450.0)
            self.assertEqual(updated['stages_ms']['helper_start'], 820.0)
            self.assertGreaterEqual(updated['stages_ms']['total'], 25000.0)

    @unittest.skipUnless(importlib.util.find_spec('msilib'), 'MSI database tests require msilib (Windows, up to Python 3.12)')
    def test_msi_perf_sequence_order(self):
        import msilib
        import make_playtest_msi as msi
        from test_playtest_msi import fake_release_kit
        with tempfile.TemporaryDirectory() as tmp:
            tmp = Path(tmp)
            fake_release_kit(tmp / 'kit')
            made = msi.build(tmp / 'kit', tmp / 'x4-online.msi')
            def read_seq(msi_path):
                db = msilib.OpenDatabase(msi_path, msilib.MSIDBOPEN_READONLY)
                view = db.OpenView('SELECT `Action`, `Condition`, `Sequence` FROM `InstallExecuteSequence`')
                view.Execute(None)
                out = {}
                while True:
                    rec = view.Fetch()
                    if rec is None:
                        break
                    out[rec.GetString(1)] = (rec.GetString(2), int(rec.GetString(3)))
                view.Close()
                db.Close()
                return out

            seq = read_seq(made['msi'])
            self.assertLess(seq['PerfStart'][1], seq['StopRunning'][1])
            self.assertLess(seq['StopRunning'][1], seq['PerfAfterStop'][1])
            self.assertLess(seq['PerfAfterStop'][1], seq['KeepSessions'][1])
            self.assertLess(seq['KeepSessions'][1], seq['PerfAfterKeep'][1])
            self.assertLess(seq['PerfAfterKeep'][1], seq['InstallFiles'][1])
            self.assertLess(seq['InstallFiles'][1], seq['PerfAfterFiles'][1])
            self.assertLess(seq['PerfAfterFiles'][1], seq['RecordInstallPerf'][1])
            self.assertLess(seq['RecordInstallPerf'][1], seq['StartHelper'][1])
            self.assertEqual(seq['RecordInstallPerf'][0], 'NOT REMOVE')


class ReportAndInstrumentationTests(unittest.TestCase):
    def tearDown(self):
        perflog.set_run_dir(None)
        perflog.set_local_dir(None)
        rejoin.RESYNC_T0[0] = None
        rejoin.RESYNC_SEEN.clear()

    def test_report_zip_and_summary_include_perf_and_install_perf(self):
        with tempfile.TemporaryDirectory() as tmp:
            local = Path(tmp) / '.local'
            runs = local / 'runs'
            run_dir = runs / '20261221-120000-lobby1'
            run_dir.mkdir(parents=True)
            (run_dir / 'saves').mkdir()
            (run_dir / 'saves' / 'saves.jsonl').write_text('{"tick": 100}\n', encoding='utf-8')
            (run_dir / 'launcher.log').write_text('12:00:00 lobby started\n', encoding='utf-8')

            perflog.set_local_dir(local)
            perflog.set_run_dir(run_dir)
            perflog.record('launch', 'x4_spawn_to_lobby_ready', 14200.0, ready=True)
            perflog.record('load', 'load_to_tick0', 22500.0)
            perflog.record('load', 'tick0_to_tick1', 4100.0)
            perflog.record_msi_install(local, '26.12.2000', False, 350, t_start='11:00:00', t_files='11:00:18')

            out_zip = Path(tmp) / 'report.zip'
            sources = report.Sources(local=local, runs=runs, current=run_dir)
            scrubber = report.Scrubber(user_names=['Alice'], home=r'C:\Users\Alice')
            meta = {'release': '0.28.13', 'game': 'g-perf', 'slot': 1, 'kind': 'ended', 'note': ''}
            report.collect(sources, out_zip, meta, scrubber)

            with zipfile.ZipFile(out_zip, 'r') as zf:
                names = set(zf.namelist())
                self.assertIn(f'runs/{run_dir.name}/perf-timings.jsonl', names)
                self.assertIn('install-perf.json', names)
                self.assertNotIn(f'runs/{run_dir.name}/saves/saves.jsonl', names)
                summary = json.loads(zf.read('summary.json').decode('utf-8'))
                self.assertIn('perf', summary)
                self.assertIn('categories', summary['perf'])
                self.assertIn('load', summary['perf']['categories'])
                self.assertEqual(summary['perf']['categories']['load']['phases']['load_to_tick0']['p50_ms'], 22500.0)
                self.assertIn('msi', summary['perf']['categories'])
                self.assertEqual(summary['perf']['categories']['msi']['meta']['to_version'], '26.12.2000')

    def test_rejoin_and_save_perf_instrumentation(self):
        with tempfile.TemporaryDirectory() as tmp:
            run_dir = Path(tmp) / 'run_resync'
            run_dir.mkdir()
            perflog.set_run_dir(run_dir)

            # Simulate Watch desync -> saving (with retry) -> ending -> over -> total_ms
            t = [100.0]
            watch = rejoin.Watch('host', run_dir, 0, log=lambda _m: None, tell=lambda _w: True,
                                 where=lambda: '2:4142:1389:-', own_relay=False, clock=lambda: t[0])
            watch.client_line(1, 'NATIVE_GATE SYNCVIEW_OUT first=600')
            t[0] = 105.0
            watch.request(True)
            watch.poll()   # enters saving -> records desync_to_save
            watch.client_line(1, 'NATIVE_GATE RESYNC_PRESSED slot=1 at=610')
            watch.client_line(1, 'NATIVE_GATE PLAYER_SAVE_RETRY name=desync-t615 why=is_saving_possible_9')
            # Create a collected desync save sidecar + gz file
            pdir = run_dir / 'saves' / 'player'
            pdir.mkdir(parents=True)
            gz = pdir / 'desync-t620.xml.gz'
            gz.write_bytes(b'\x1f\x8b\x08\x00test')
            import hashlib
            sha = hashlib.sha256(gz.read_bytes()).hexdigest()
            sidecar = {
                'format': saves.SIDECAR_FORMAT,
                'game': {'id': '0123456789abcdef', 'name': 'Test', 'played_ticks': 620},
                'kind': 'player', 'name': 'desync-t620', 'tick': 620, 'file': gz.name,
                'client': 1, 'sha256': sha, 'bytes': gz.stat().st_size, 'verified': True,
                'clients': {'1': {'sha256': sha, 'bytes': gz.stat().st_size, 'verified': True, 'tick': 620}},
                'slots': {'1': {'player': '0000000000000001'}, '2': {'player': '0000000000000002'}}, 'prepared': True,
                'session': {'players': 2}, 'recipe': {'mode': 'coop'},
            }
            (pdir / 'desync-t620.json').write_text(json.dumps(sidecar), encoding='utf-8')
            t[0] = 109.5
            watch.poll()   # finds save -> enters ending -> records save_ms with retries=1
            t[0] = 112.0
            watch.client_line(1, 'NATIVE_GATE SESSION_ENDED slot=1 cause=resync reason=0')
            watch.poll()   # enters over -> records end_session_ms
            rejoin.resync_step(lambda _m: None, 'load_step', end=True)

            events = perflog.read_events(run_dir / perflog.TIMINGS_FILE)
            by_phase = {e['phase']: e for e in events if e['cat'] == 'resync'}
            self.assertIn('desync_to_save', by_phase)
            self.assertIn('save_ms', by_phase)
            self.assertEqual(by_phase['save_ms']['retries'], 1)
            self.assertIn('end_session_ms', by_phase)
            self.assertIn('total_ms', by_phase)


class FleetAnalyzerTests(unittest.TestCase):
    def _write_machine(self, folder, ram_gb, cores, storage, os_name='Windows'):
        data = {
            'schema': 1,
            'hardware': {
                'cpu': {'physical_cores': cores, 'logical_cores': cores * 2},
                'memory': {'total_gb': ram_gb},
                'storage': {'type': storage},
            },
            'os': {'system': os_name},
        }
        (folder / 'machine.json').write_text(json.dumps(data), encoding='utf-8')

    def test_analyze_fleet_across_dirs_zips_and_summaries(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp) / 'fleet'
            # PC 1: extracted report folder (16 GB, 6 cores, HDD)
            pc1 = root / 'R-PC01'
            (pc1 / 'runs' / '20261221-100000-lobby1').mkdir(parents=True)
            self._write_machine(pc1, 16, 6, 'HDD')
            (pc1 / 'install-perf.json').write_text(json.dumps({
                'schema': 1, 'upgrade': False, 'file_count': 400,
                'stages_ms': {'install_files': 28000.0, 'total': 32000.0},
            }), encoding='utf-8')
            (pc1 / 'runs' / '20261221-100000-lobby1' / 'perf-timings.jsonl').write_text(
                '\n'.join(json.dumps(x) for x in (
                    {'cat': 'launch', 'phase': 'x4_spawn_to_lobby_ready', 'ms': 38000.0},
                    {'cat': 'load', 'phase': 'load_to_tick0', 'ms': 62000.0},
                    {'cat': 'load', 'phase': 'total_to_playable', 'ms': 71000.0},
                    {'cat': 'save', 'phase': 'periodic_save', 'ms': 4200.0, 'bytes': 30_000_000},
                    {'cat': 'resync', 'phase': 'total_ms', 'ms': 145000.0, 'inplace': True},
                )) + '\n',
                encoding='utf-8',
            )
            (pc1 / 'report.json').write_text('{"kind": "x4online-report"}\n', encoding='utf-8')

            # PC 2: report.zip archive (32 GB, 8 cores, SSD)
            pc2_zip = root / 'R-PC02.zip'
            with zipfile.ZipFile(pc2_zip, 'w', zipfile.ZIP_DEFLATED) as zf:
                zf.writestr('machine.json', json.dumps({
                    'hardware': {'cpu': {'physical_cores': 8}, 'memory': {'total_gb': 32}, 'storage': {'type': 'SSD'}},
                    'os': {'system': 'Windows'},
                }))
                zf.writestr('install-perf.json', json.dumps({
                    'schema': 1, 'upgrade': True, 'file_count': 400,
                    'stages_ms': {'install_files': 12000.0, 'total': 15500.0},
                }))
                zf.writestr('runs/r1/perf-timings.jsonl', '\n'.join(json.dumps(x) for x in (
                    {'cat': 'launch', 'phase': 'x4_spawn_to_lobby_ready', 'ms': 19000.0},
                    {'cat': 'host', 'phase': 'new_session_total', 'ms': 3200.0, 'cache_hit': True},
                    {'cat': 'host', 'phase': 'upload_session', 'ms': 4000.0, 'bytes': 24_000_000},
                    {'cat': 'load', 'phase': 'load_to_tick0', 'ms': 28000.0},
                    {'cat': 'load', 'phase': 'total_to_playable', 'ms': 32500.0},
                    {'cat': 'save', 'phase': 'periodic_save', 'ms': 2100.0, 'bytes': 30_000_000},
                    {'cat': 'resync', 'phase': 'total_ms', 'ms': 58000.0, 'inplace': True},
                )) + '\n')

            # PC 3: summary.json-only folder (64 GB, 16 cores, NVMe, Linux)
            pc3 = root / 'R-PC03'
            pc3.mkdir(parents=True)
            self._write_machine(pc3, 64, 16, 'NVMe', os_name='Linux')
            (pc3 / 'summary.json').write_text(json.dumps({
                'perf': {
                    'categories': {
                        'launch': {'x4_spawn_to_lobby_ready': {'n': 1, 'p50_ms': 14000.0, 'max_ms': 14000.0}},
                        'load': {'load_to_tick0': {'n': 1, 'p50_ms': 19000.0, 'max_ms': 19000.0},
                                 'total_to_playable': {'n': 1, 'p50_ms': 21500.0, 'max_ms': 21500.0}},
                        'join': {'download_session': {'n': 1, 'p50_ms': 2000.0, 'max_ms': 2000.0, 'bytes': 24_000_000, 'mbps': 12.0}},
                    },
                    'install': {'stages_ms': {'total': 9500.0}},
                },
            }), encoding='utf-8')

            reports = analyzer.discover_reports([root])
            self.assertEqual(len(reports), 3)
            agg = analyzer.aggregate(reports)
            self.assertEqual(agg['reports'], 3)
            self.assertEqual(agg['categories']['load']['load_to_tick0']['n'], 3)
            self.assertEqual(agg['categories']['load']['load_to_tick0']['p50_ms'], 28000.0)
            self.assertEqual(agg['categories']['load']['load_to_tick0']['max_ms'], 62000.0)
            self.assertEqual(agg['categories']['msi']['total']['n'], 3)
            self.assertEqual(agg['categories']['host']['upload_session']['avg_mbps'], 6.0)
            self.assertEqual(agg['categories']['host']['new_session_total']['cache_hit_pct'], 100.0)
            self.assertIn('ram', agg['hardware_tiers'])
            self.assertIn('<=16 GB', agg['hardware_tiers']['ram'])
            self.assertIn('32 GB', agg['hardware_tiers']['ram'])
            self.assertIn('64+ GB', agg['hardware_tiers']['ram'])
            self.assertIn('storage', agg['hardware_tiers'])

            table = analyzer.format_table(agg)
            self.assertIn('load_to_tick0', table)
            self.assertIn('Hardware Tier Breakdown', table)

            # Verify CLI --json output
            json_out = Path(tmp) / 'fleet.json'
            self.assertEqual(analyzer.main([str(root), '--json', str(json_out)]), 0)
            parsed = json.loads(json_out.read_text(encoding='utf-8'))
            self.assertEqual(parsed['reports'], 3)


if __name__ == '__main__':
    unittest.main()
