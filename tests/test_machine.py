"""machine.json in every problem report (src/lockstep/launcher/machine.py, docs/NETPLAY.md "Problem reports"):
the PC's facts collected once and cached, a report's facts from the cache and cheap files, nothing identifying."""
import json
import os
import sys
import tempfile
import time
import unittest
import zipfile
from pathlib import Path
from unittest import mock

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / 'src'))
from lockstep.launcher import machine, report  # noqa: E402

RUN = '20261203-170046-lobby1'
MAC = '3c:7c:3f:1a:2b:4d'
IDS = ('SerialNumber', 'uuid', 'mac_address', 'pnp_id', 'device_id', 'hardware_id', 'machine_id')


def write(path, text):
    path = Path(path)
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(text, encoding='utf-8', newline='')
    return path


def regs(vendor, eax, ecx, ebx7):
    words = [int.from_bytes(vendor[i:i + 4].encode('ascii'), 'little') for i in (0, 4, 8)]
    return {'l0': [7, words[0], words[2], words[1]], 'l1': [eax, 0, ecx, 0], 'l7': [0, ebx7, 0, 0]}


def static_facts(**_kwargs):
    """A cache's facts as a PC could give them, with things a report must never carry."""
    return {'hardware': {'cpu': {'brand': 'AMD Ryzen 9 7950X 16-Core Processor', 'vendor': 'AuthenticAMD',
                                 'family': 26, 'model': 68, 'stepping': 0, 'physical_cores': 16, 'logical_cpus': 32,
                                 'features': {'avx2': True, 'avx512f': True, 'fma3': True, 'source': 'cpuid'},
                                 'SerialNumber': 'CPU-SERIAL-123'},
                         'memory': {'total_mb': 95859, 'available_mb': 34100, 'page_file_mb': 100000},
                         'gpus': [{'name': 'NVIDIA GeForce RTX 4070', 'vendor': 'NVIDIA', 'driver': '32.0.16.1088',
                                   'vram_mb': 32607, 'pnp_id': 'PCI\\VEN_10DE&DEV_2B85', 'device_id': 'DEV_2B85'}],
                         'displays': [{'width': 3840, 'height': 2160, 'refresh_hz': 240, 'primary': True,
                                       'adapter': f'NVIDIA on ALICE-PC {MAC}'}]},
            'os': {'system': 'Windows', 'name': 'Windows 11 Home', 'build': '26200.9974', 'uuid': 'aaaa-bbbb',
                   'locale': {'name': 'de-DE', 'decimal': ','}, 'utc_offset_min': 60},
            'x4': {'found': True, 'exe_build': {'name': '9.00', 'number': 611726, 'steam': 23660954},
                   'steam_build': 23660954, 'dlcs': {'ego_dlc_boron': '900'},
                   'extensions': [{'id': 'ws_1', 'name': 'Alice mod from C:\\Users\\alice\\Desktop', 'version': '1'}]},
            'mod': {'release': 'r1', 'gate_sha256': 'ab' * 32}}


LOG = '\n'.join((
    "[Init   ] 0.00 - Saved in 9.00 (611726), game time = 0d, gamestart 'x4ep1_gamestart_discover' started in 9.00 (611726)",
    '[X4LAN] NATIVE_GATE X4_BUILD number=611726 name=9.00 unmapped=0 first=0',
    '[X4LAN] NATIVE_GATE WORKER_LAYOUT_ARMED armed=1 applied=0 workers=30 native_workers=30 layout=10+20 native=10+20',
    '[X4LAN] NATIVE_GATE WORKER_LAYOUT tick=1 armed=1 applied=1 workers=14 native_workers=14 layout=4+10 native=4+10',
    '[X4LAN] NATIVE_GATE DEFAULTS version=1 applied=3 explicit=2 off=1 skipped=1',
    '[X4LAN] NATIVE_GATE DEFAULTS_APPLIED keys=world_identities,seed_rng',
    '[X4LAN] NATIVE_GATE DEFAULTS_APPLIED keys=flight_rng',
    '[X4LAN] NATIVE_GATE DEFAULTS_EXPLICIT keys=hash,lookahead',
    '[X4LAN] NATIVE_GATE DEFAULTS_EXPLICIT_OFF keys=snapshot_fixture',
    '[X4LAN] NATIVE_GATE ERROR DEFAULT_SKIPPED key=native_gate_peer_window why=relay',
    '[X4LAN] NATIVE_GATE DEFAULTS_STACK digest=8e9ddad0c8dbaa93',
    '[X4LAN] NATIVE_GATE ADAPTIVE_PLAN tick=1 epoch=1 k=6 pilot_delay=9 adaptive kmax=8 pings=15 resends=4 stale=0 '
    'duplicates=0 why=none',
)) + '\n'
CONFIG = ('<?xml version="1.0" encoding="utf-8"?>\n<config>\n  <res_width>2560</res_width>\n  <res_height>1440</res_height>\n'
          '  <effectdistance>0.50</effectdistance>\n  <lodfactor>1.0</lodfactor>\n  <autosave>false</autosave>\n'
          '  <lastuser>C:\\Users\\alice\\Documents</lastuser>\n</config>\n')


class Facts(unittest.TestCase):
    def test_cpuid_leaves(self):
        # AMD family 0x1A model 0x44: base family 0xF + extended 0x0B, model 0x4 + extended 0x4 << 4
        found = machine.cpuid_facts(regs('AuthenticAMD', 0x00B40F40, (1 << 19) | (1 << 20) | (1 << 28) | (1 << 12),
                                         (1 << 5) | (1 << 16)))
        self.assertEqual((found['vendor'], found['family'], found['model'], found['stepping']), ('AuthenticAMD', 26, 68, 0))
        self.assertEqual({k for k, v in found['features'].items() if v is True},
                         {'sse4_1', 'sse4_2', 'avx', 'avx2', 'avx512f', 'fma3'})
        intel = machine.cpuid_facts(regs('GenuineIntel', 0x000B0671, 1 << 19, 0))   # family 6 model 0xB7 stepping 1
        self.assertEqual((intel['vendor'], intel['family'], intel['model'], intel['stepping']), ('GenuineIntel', 6, 0xB7, 1))
        self.assertEqual({k for k, v in intel['features'].items() if v is True}, {'sse4_1'})

    def test_cpuid_needs_a_child_that_answers(self):
        fake = mock.Mock(return_value=mock.Mock(returncode=0, stdout=json.dumps(regs('GenuineIntel', 0x906EA, 0, 0)) + '\n'))
        with mock.patch.object(machine.os, 'name', 'nt'), mock.patch.object(machine.platform, 'machine', return_value='AMD64'):
            self.assertEqual(machine.run_cpuid(fake)['l1'][0], 0x906EA)
            self.assertIn('-I', fake.call_args[0][0])
            fake.return_value = mock.Mock(returncode=3221225477, stdout='')   # the child crashed: no features, no harm
            self.assertIsNone(machine.run_cpuid(fake))

    def test_proc_files(self):
        cpuinfo = ''.join(f'processor\t: {n}\nvendor_id\t: GenuineIntel\ncpu family\t: 6\nmodel\t\t: 183\n'
                          f'model name\t: Intel Core i9\nstepping\t: 1\nphysical id\t: 0\ncore id\t\t: {n // 2}\n'
                          f'flags\t\t: fpu sse4_1 sse4_2 avx avx2 fma\n\n' for n in range(4))
        found = machine.proc_cpuinfo(cpuinfo)
        self.assertEqual((found['brand'], found['family'], found['model'], found['physical_cores']), ('Intel Core i9', 6, 183, 2))
        self.assertEqual(found['features']['fma3'], True)
        self.assertEqual(found['features']['avx512f'], False)
        memory = machine.proc_meminfo('MemTotal:  16384000 kB\nMemAvailable: 8192000 kB\nSwapTotal: 2048000 kB\n')
        self.assertEqual((memory['total_mb'], memory['available_mb'], memory['page_file_mb']), (16000, 8000, 2000))

    def test_a_probe_that_fails_is_a_null(self):
        self.assertIsNone(machine.safe(lambda: 1 / 0))
        facts = machine.collect_static(install=None, run=mock.Mock(side_effect=OSError('no child')))
        self.assertEqual(set(facts), {'hardware', 'os', 'x4', 'mod'})
        self.assertEqual(facts['x4'], {'found': False})
        self.assertEqual(facts['hardware']['cpu']['logical_cpus'], os.cpu_count())

    def test_x4_install_names_and_versions_only(self):
        with tempfile.TemporaryDirectory() as tmp:
            library = Path(tmp) / 'steamapps'
            install = library / 'common' / 'X4 Foundations'
            write(install / 'X4.exe', 'not X4')
            write(library / 'appmanifest_392160.acf', '"AppState"\n{\n\t"appid"\t\t"392160"\n\t"buildid"\t\t"27093066"\n}\n')
            write(install / 'extensions' / 'ego_dlc_boron' / 'content.xml', '<content id="ego_dlc_boron" version="900"/>')
            write(install / 'extensions' / 'ws_42' / 'content.xml', '<?xml version="1.0"?>\n<content id="ws_42" '
                  'name="Some ships" version="210" author="a person" date="2026-01-01"/>')
            found = machine.x4_facts(install)
        self.assertEqual(found['steam_build'], 27093066)
        self.assertIsNone(found['exe_build'])                       # not a build the gate knows
        self.assertEqual(found['dlcs'], {'ego_dlc_boron': '900'})
        self.assertEqual(found['extensions'], [{'id': 'ws_42', 'name': 'Some ships', 'version': '210', 'enabled': None}])
        self.assertNotIn(tmp, json.dumps(found))
        self.assertNotIn('a person', json.dumps(found))

    def test_log_rows(self):
        with tempfile.TemporaryDirectory() as tmp:
            filler = ''.join(f'[General] row {n}\n' for n in range(4000))
            tail = ('[X4LAN] NATIVE_GATE ADAPTIVE_SCHEDULE tick=900 epoch=2 k=7 pilot_delay=10 kmax=8 resends=9 duplicates=1\n'
                    '[X4LAN] NATIVE_GATE RENDER_FRAMES tick=600 fps=60 refresh=144 frames=2\n'
                    '[X4LAN] NATIVE_GATE RENDER_FRAMES tick=1200 fps=58 refresh=144 frames=3\n'
                    '[X4LAN] NATIVE_GATE DESYNC_RENDER first=1951 fps=57 eff_fps=55 focused=1\n'
                    '[X4LAN] NATIVE_GATE DESYNC_DAMAGE_RING first=1951 ok=1 rows=40 torn=0 file=x4lan-damage-ring.txt\n')
            path = write(Path(tmp) / 'x4.log', LOG + filler + tail)
            found = machine.log_facts(path, head=4096, tail=1024)
        self.assertEqual(found['x4_build'], {'number': 611726, 'name': '9.00'})
        self.assertEqual(found['gamestart'], 'x4ep1_gamestart_discover')
        self.assertEqual(found['worker_layout'], {'workers': 14, 'native_workers': 14, 'layout': '4+10', 'native': '4+10'})
        defaults = found['defaults']
        self.assertEqual((defaults['applied'], defaults['explicit'], defaults['off'], defaults['skipped']), (3, 2, 1, 1))
        self.assertEqual(defaults['applied_keys'], ['world_identities', 'seed_rng', 'flight_rng'])
        self.assertEqual(defaults['skipped_keys'], ['native_gate_peer_window'])
        self.assertEqual(found['adaptive']['plan']['k'], 6)
        self.assertEqual(found['adaptive']['last'], {'epoch': 2, 'k': 7, 'pilot_delay': 10, 'kmax': 8, 'resends': 9,
                                                     'duplicates': 1})
        self.assertEqual(found['adaptive']['schedules'], 1)
        # log-1: the rendering at the desync (the last row of each kind)
        self.assertEqual(found['render']['frames'], {'tick': '1200', 'fps': '58', 'refresh': '144', 'frames': '3'})
        self.assertEqual(found['render']['at_desync']['eff_fps'], '55')
        self.assertEqual(found['render']['damage_ring']['rows'], '40')

    def test_log_rows_defaults_stack_uses_latest_session(self):
        with tempfile.TemporaryDirectory() as tmp:
            # In-place resync in the same X4 process emits a second DEFAULTS_STACK row;
            # report summaries must pick the latest session's digest, not the first.
            in_head = LOG + '[X4LAN] NATIVE_GATE DEFAULTS_STACK digest=1122334455667788\n'
            path = write(Path(tmp) / 'x4-resync-head.log', in_head)
            found = machine.log_facts(path, head=4096, tail=1024)
            self.assertEqual(found['defaults']['stack_digest'], '1122334455667788')
            # Also when a later resync lands in the tail of a long log.
            filler = ''.join(f'[General] row {n}\n' for n in range(4000))
            in_tail = in_head + filler + '[X4LAN] NATIVE_GATE DEFAULTS_STACK digest=aabbccddeeff0011\n'
            path2 = write(Path(tmp) / 'x4-resync-tail.log', in_tail)
            found2 = machine.log_facts(path2, head=4096, tail=1024)
            self.assertEqual(found2['defaults']['stack_digest'], 'aabbccddeeff0011')


class Cache(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.local = Path(self.tmp.name)
        self.calls = []

    def tearDown(self):
        self.tmp.cleanup()

    def collect(self, **kwargs):
        self.calls.append(kwargs)
        return static_facts()

    def test_collected_once_a_day_and_for_each_release(self):
        first = machine.refresh(self.local, None, 'r1', None, now=1000.0, collect=self.collect)
        self.assertEqual(len(self.calls), 1)
        self.assertEqual(first['collected_at'], 1000.0)
        again = machine.refresh(self.local, None, 'r1', None, now=1000.0 + 3600, collect=self.collect)
        self.assertEqual(len(self.calls), 1)                         # an hour later: the cache
        self.assertEqual(again['key'], first['key'])
        machine.refresh(self.local, None, 'r2', None, now=1000.0 + 7200, collect=self.collect)
        self.assertEqual(len(self.calls), 2)                         # another release
        machine.refresh(self.local, None, 'r2', None, now=1000.0 + 7200 + machine.CACHE_MAX_S + 1, collect=self.collect)
        self.assertEqual(len(self.calls), 3)                         # a day old
        machine.refresh(self.local, None, 'r2', None, now=1000.0 + 7200 + machine.CACHE_MAX_S + 2, force=True,
                        collect=self.collect)
        self.assertEqual(len(self.calls), 4)
        self.assertEqual(machine.read_cache(self.local)['mod']['release'], 'r1')   # the fake's facts, as written
        self.assertEqual(list(self.local.glob('*.tmp')), [])

    def test_an_x4_update_refreshes_it(self):
        install = self.local / 'X4 Foundations'
        exe = write(install / 'X4.exe', 'one build')
        machine.refresh(self.local, install, 'r1', None, now=5000.0, collect=self.collect)
        machine.refresh(self.local, install, 'r1', None, now=5001.0, collect=self.collect)
        self.assertEqual(len(self.calls), 1)
        exe.write_text('another, longer build')
        machine.refresh(self.local, install, 'r1', None, now=5002.0, collect=self.collect)
        self.assertEqual(len(self.calls), 2)
        self.assertNotIn(str(install), (self.local / machine.CACHE).read_text(encoding='utf-8'))   # a hash, no folder

    def test_a_broken_cache_is_collected_again(self):
        write(self.local / machine.CACHE, '{not json')
        self.assertIsNone(machine.read_cache(self.local))
        machine.refresh(self.local, None, 'r1', None, collect=self.collect)
        self.assertEqual(len(self.calls), 1)

    def test_in_the_background_at_start(self):
        thread = machine.refresh_soon(self.local, None, 'r1', None, log=lambda _line: None, env={}, collect=self.collect)
        thread.join(10)
        self.assertTrue(thread.daemon)
        self.assertEqual(len(self.calls), 1)
        self.assertTrue((self.local / machine.CACHE).is_file())
        self.assertIsNone(machine.refresh_soon(self.local, env={'X4MP_MACHINE_INFO': '0'}, collect=self.collect))
        lines = []
        broken = machine.refresh_soon(self.local / 'x', None, 'r9', None, log=lines.append, env={},
                                      collect=mock.Mock(side_effect=RuntimeError('probe')))
        broken.join(10)
        self.assertIn('not collected (RuntimeError: probe)', lines[0])


class ReportFiles(unittest.TestCase):
    """report_files: the cache, the game folder, the X4 log and the session profile, scrubbed."""

    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        root = Path(self.tmp.name)
        self.local = root / 'local'
        self.runs = self.local / 'runs'
        self.run = self.runs / RUN
        self.profile = root / 'Documents' / 'Egosoft' / 'X4' / '45857'
        self.own = root / 'Documents' / 'Egosoft' / 'X4' / '76561198000000000'
        machine.refresh(self.local, None, 'r1', None, collect=static_facts)
        write(self.run / 'desync-status.json', json.dumps({'tick': 900, 'desync': False, 'k': 6, 'pilot_delay': 9,
                                                            'lookahead': 8, 'adaptive': True, 'epoch': 1, 'stalls': 1,
                                                            'dropped': {}, 'rtt_p90_ms': {'1': 170.3, '2': 168.5},
                                                            'relay': '203.0.113.7:47001'}))
        write(self.run / 'relay.log', 'start\nNATIVE_GATE PLAN epoch=1 k=6 lag=7 pilot_delay=9 rtt_p90_ms=177.2 s1=152.6 '
              's2=177.2 measure_ms=300\nrelay at 203.0.113.7:47001\n')
        write(self.run / 'launcher.log', 'netplay: request HOST players=2\nlobby: X4 pid 4, profile 45857, view a\n'
              'netplay: player 1 of 2, relay\nnetplay: the game starts in relay mode (relay 203.0.113.7)\n')
        write(self.run / 'chat.log', 'input delay 300 ms, planned for a ping up to 190 ms\n')
        write(self.run / 'native-barrier.json', json.dumps({'adaptive': {
            'rtt_ms': {'1': {'n': 50, 'min': 80.0, 'p50': 150.0, 'p90': 170.0, 'max': 400.0, 'addr': '203.0.113.7'}},
            'pongs': 300, 'late_pongs': 2, 'dropped': {'2': 1}, 'stalls': [{'tick': 5}]}}))
        write(self.run / 'client1' / 'engine-output.log', LOG)
        write(self.profile / 'config.xml', CONFIG)
        write(self.profile / 'inputmap.xml', '<inputmap><action id="1"/></inputmap>')
        write(self.profile / 'inputmap_1.xml', '<inputmap>' + 'x' * machine.SMALL_FILE + '</inputmap>')
        write(self.own / 'config.xml', CONFIG.replace('2560', '1111'))
        self.scrubber = report.Scrubber(user_names=['alice'], pc_names=['ALICE-PC'], home='C:\\Users\\alice')

    def tearDown(self):
        self.tmp.cleanup()

    def sources(self, **context):
        return report.Sources(local=self.local, runs=self.runs, current=self.run, machine=context or None)

    def files(self, **context):
        found = dict(machine.report_files(self.sources(**context), {'game': 'G-1', 'slot': 1}, self.scrubber))
        return found, json.loads(found['machine.json'])

    def test_every_part(self):
        files, data = self.files(profile=self.profile)
        self.assertEqual(sorted(files), ['machine.json', 'settings/config.xml', 'settings/inputmap.xml'])
        self.assertEqual(data['hardware']['cpu']['x4_native_workers'], 14)
        self.assertEqual(data['x4']['log']['x4_version'], '9.00 (611726)')
        self.assertEqual(data['mod']['defaults']['explicit_keys'], ['hash', 'lookahead'])
        self.assertEqual(data['settings']['config']['res_width'], '2560')
        self.assertEqual(data['settings']['session_config'], {'autosave': 'false', 'effectdistance': '0.50'})
        self.assertEqual(data['settings']['left_out'], [f'inputmap_1.xml ({(machine.SMALL_FILE + 23) >> 10} KiB)'])
        network = data['network']
        self.assertEqual(network['relay_status']['k'], 6)
        self.assertEqual(network['relay_plan']['first']['measure_ms'], 300)
        self.assertEqual(network['rtt_ms']['1'], {'n': 50, 'min': 80.0, 'p50': 150.0, 'p90': 170.0, 'max': 400.0})
        self.assertEqual(network['jitter_ms'], {'1': 20.0})
        self.assertEqual((network['pongs'], network['late_pongs'], network['stalls']), (300, 2, 1))
        self.assertEqual((network['path'], network['input_delay_ms'], network['planned_ping_ms']), ('relay', 300, 190))
        self.assertEqual(network['client']['plan']['k'], 6)
        self.assertIs(network['peer_links'], False)
        self.assertEqual(data['session'], {'game_id': 'G-1', 'slot': 1, 'players': 2, 'role': 'host',
                                           'start': 'x4ep1_gamestart_discover', 'universe': None})

    def test_a_control_profiles_name(self):
        """The player types it, and it may be his own; X4 keeps it in the map's first row."""
        own = '<?xml version="1.0"?>\n<inputmap id="player_1" name="Bravos stick" version="3"><action id="1" name="x"/></inputmap>'
        write(self.profile / 'inputmap.xml', own)
        write(self.profile / 'inputmap_2.xml', own)
        write(self.profile / 'inputmap_1.xml', own)
        (self.profile / 'inputmap_2.xml').rename(self.profile / 'inputmap Bravo.xml')
        for keep in (False, True):
            self.scrubber = report.Scrubber(keep_usernames=keep)
            files, data = self.files(profile=self.profile)
            self.assertEqual('Bravo' in '\n'.join([*files, *files.values()]), keep)
            self.assertEqual(data['settings']['files'], [name for name in files if name != 'machine.json'])
            self.assertIn('settings/inputmap_1.xml', files)
            self.assertIn('settings/inputmap.xml', files)
            self.assertEqual(len(files), 5)
            self.assertIn('id="player_1" name="' + ('Bravos stick' if keep else '-') + '" version="3"><action id="1" name="x"/>', files['settings/inputmap.xml'])
        write(self.profile / 'inputmap Bravo.xml', 'x' * machine.SMALL_FILE)
        self.scrubber = report.Scrubber()
        self.assertNotIn('Bravo', json.dumps(self.files(profile=self.profile)))

    def test_nothing_that_names_the_pc_or_the_player(self):
        files, data = self.files(profile=self.profile)
        text = '\n'.join(files.values())
        for word in ('alice', 'ALICE-PC', MAC, 'CPU-SERIAL', 'VEN_10DE', 'DEV_2B85', 'aaaa-bbbb', '203.0.113.7',
                     'C:\\Users', 'C:\\\\Users'):
            self.assertNotIn(word, text)
        for key in IDS:
            self.assertNotIn(f'"{key}"', files['machine.json'])
        self.assertIn('<mac>', files['machine.json'])
        self.assertIn('%USERPROFILE%', files['settings/config.xml'])
        self.assertEqual(data['hardware']['gpus'][0], {'name': 'NVIDIA GeForce RTX 4070', 'vendor': 'NVIDIA',
                                                       'driver': '32.0.16.1088', 'vram_mb': 32607})
        self.assertIsNotNone(machine.MAC.search('ab-cd-ef-01-23-45'))
        self.assertIsNone(machine.MAC.search('2026-12-03 10:11:12'))

    def test_only_a_disposable_profile(self):
        files, data = self.files(profile=self.own)                       # never the player's own X4 profile
        self.assertEqual(sorted(files), ['machine.json'])
        self.assertEqual(data['settings'], {'files': []})
        with mock.patch.object(machine, 'disposable_profile', return_value=self.profile) as found:
            files, _data = self.files()                                  # a helper's report: launcher.log names it
        found.assert_called_once_with('45857')
        self.assertIn('settings/config.xml', files)
        census = report.Sources(local=self.local, runs=self.runs, current=self.run, census=(('client1', self.own, 0),))
        files = dict(machine.report_files(census, {}, self.scrubber))
        self.assertEqual(sorted(files), ['machine.json'])

    def test_a_refusal_is_a_null(self):
        with mock.patch.dict(os.environ, {'X4LS_UNIVERSE': 'no-such-universe'}):   # universe.current: SystemExit
            _files, data = self.files(profile=self.profile)
        self.assertIsNone(data['session']['universe'])
        self.assertEqual(data['session']['role'], 'host')

    def test_no_cache_yet(self):
        (self.local / machine.CACHE).unlink()
        _files, data = self.files(profile=self.profile)
        self.assertIsNone(data['collected'])
        self.assertIn('none yet', data['missing'])
        self.assertEqual(data['x4']['log']['x4_build']['number'], 611726)   # the game's facts still

    def test_cheap_at_report_time(self):
        with mock.patch.object(machine, 'collect_static', side_effect=AssertionError('no collection at report time')), \
                mock.patch.object(machine.subprocess, 'run', side_effect=AssertionError('no child at report time')):
            started = time.perf_counter()
            self.files(profile=self.profile)
        self.assertLess(time.perf_counter() - started, 5)


class ReportHook(unittest.TestCase):
    """report.collect and collect_desync put machine.json and the settings first."""

    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.root = Path(self.tmp.name)
        self.local = self.root / 'local'
        self.run = self.local / 'runs' / RUN
        self.profile = self.root / '45857'
        machine.refresh(self.local, None, 'r1', None, collect=static_facts)
        write(self.run / 'launcher.log', 'netplay: player 2 of 2, direct\n')
        write(self.run / 'desync-status.json', json.dumps({'tick': 4, 'k': 6}))
        write(self.profile / 'config.xml', CONFIG)
        self.scrubber = report.Scrubber(user_names=['alice'], pc_names=['ALICE-PC'])
        self.sources = report.Sources(local=self.local, runs=self.local / 'runs', current=self.run,
                                      machine={'profile': self.profile})

    def tearDown(self):
        self.tmp.cleanup()

    def names(self, path):
        with zipfile.ZipFile(path) as z:
            return z.namelist(), json.loads(z.read('machine.json')) if 'machine.json' in z.namelist() else None

    def test_collect(self):
        out = self.root / 'r.zip'
        manifest = report.collect(self.sources, out, {'game': 'G-2', 'slot': 2}, self.scrubber)
        names, data = self.names(out)
        self.assertEqual(names[:2], ['machine.json', 'settings/config.xml'])
        self.assertIn('machine.json', [entry['name'] for entry in manifest.files])
        self.assertEqual(data['session']['role'], 'join')
        self.assertEqual(data['session']['slot'], 2)
        self.assertNotIn('ALICE-PC', json.dumps(data))

    def test_collect_desync(self):
        out = self.root / 'd.zip'
        report.collect_desync(self.sources, out, {'game': 'G-2', 'slot': 2}, self.scrubber, tick=4)
        names, data = self.names(out)
        self.assertEqual(names[:2], ['machine.json', 'settings/config.xml'])
        self.assertEqual(data['network']['relay_status']['k'], 6)

    def test_a_failure_leaves_it_out(self):
        out = self.root / 'f.zip'
        with mock.patch.object(machine, 'report_files', side_effect=RuntimeError('broken')):
            manifest = report.collect(self.sources, out, {}, self.scrubber)
        self.assertIn({'name': 'machine.json', 'why': 'not made (RuntimeError)'}, manifest.left_out)
        names, _data = self.names(out)
        self.assertNotIn('machine.json', names)
        self.assertIn(f'runs/{RUN}/launcher.log', names)


if __name__ == '__main__':
    unittest.main()
