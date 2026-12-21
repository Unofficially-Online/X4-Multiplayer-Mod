"""tools/dev/fetch_reports.py: the index's filters, a report fetched over (a fake) ssh and unpacked safely, a game id's
reports with the relay files of that game, and the one-screen summary. Made-up reports only."""
import importlib.util
import io
import json
import subprocess
import sys
import tarfile
import tempfile
import unittest
import zipfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
spec = importlib.util.spec_from_file_location('fetch_reports', ROOT / 'tools/dev/fetch_reports.py')
fetch = importlib.util.module_from_spec(spec)
spec.loader.exec_module(fetch)

GAME = '0123456789abcdef'
ROWS = [
    {'code': 'R-AAAA', 'date': '2026-12-01', 'game': GAME, 'release': 'r1', 'slot': 1, 'kind': 'desync', 'auto': True,
     'size': 2048},
    {'code': 'R-BBBB', 'date': '2026-12-01', 'game': GAME, 'release': 'r1', 'slot': 2, 'kind': 'manual', 'auto': False,
     'note': 'froze', 'size': 1024},
    {'code': 'G-' + GAME, 'date': '2026-12-01', 'game': GAME, 'release': 'r1', 'slot': 0, 'kind': 'relay', 'auto': True,
     'desync': True, 'first_mismatch': 1, 'step': 229, 'size': 512},
    {'code': 'R-CCCC', 'date': '2026-12-02', 'game': '', 'release': 'r2', 'slot': 0, 'kind': 'error', 'auto': True,
     'size': 10},
]


def machine_json(vendor, threads, effects, workers):
    return {'schema': 1, 'hardware': {'cpu': {'brand': f'{vendor} CPU', 'vendor': vendor, 'physical_cores': threads // 2,
                                              'logical_cpus': threads, 'x4_native_workers': workers,
                                              'features': {'avx2': True, 'fma3': True}},
                                      'memory': {'total_mb': 32768}, 'gpus': [{'name': 'GPU', 'driver': '1.0'}]},
            'os': {'name': 'Windows 11', 'build': '26200.1'},
            'x4': {'log': {'x4_version': '9.00 (634655)'}, 'dlcs': {'ego_dlc_boron': '900'}, 'extensions': []},
            'mod': {'release': 'r1', 'gate_sha256': 'ab' * 32},
            'settings': {'config': {'effectdistance': effects, 'lodfactor': '1.0', 'res_width': '1920',
                                    'res_height': '1080', 'gamma': '1.0' if vendor == 'AuthenticAMD' else '1.2'}},
            'network': {'path': 'relay'}, 'session': {'players': 2, 'start': 'x4ep1_gamestart_discover'}}


MACHINES = {'R-AAAA': machine_json('AuthenticAMD', 32, '1.0', 30), 'R-BBBB': machine_json('GenuineIntel', 16, '0.50', 14)}


def report_zip(machine=None):
    buffer = io.BytesIO()
    with zipfile.ZipFile(buffer, 'w') as z:
        z.writestr('report.json', json.dumps({'release': 'r1', 'game': GAME, 'slot': 1, 'scrubbed': {'ip': 2}}))
        if machine is not None:
            z.writestr('machine.json', json.dumps(machine))
        z.writestr('runs/20261201-120000-lobby1/summary.json', json.dumps(
            {'outcome': 'played', 'slot': 1, 'mode': 'relay', 'tick': 300, 'first_desync': 1, 'desync_ticks': 229,
             'stopped': {'client1': 104}}))
        z.writestr('runs/20261201-120000-lobby1/errors.log', 'ERROR first\nERROR second\n')
        z.writestr('runs/20261201-120000-lobby1/client1/engine-output.log', 'x\n[X4LAN] SESSION_ENDED slot=p1 cause=stop\n')
        z.writestr('../evil.txt', 'outside')
    return buffer.getvalue()


def folder_tar(code, files):
    buffer = io.BytesIO()
    with tarfile.open(fileobj=buffer, mode='w') as tar:
        for name, data in files.items():
            info = tarfile.TarInfo(f'{code}/{name}')
            info.size = len(data)
            tar.addfile(info, io.BytesIO(data))
        info = tarfile.TarInfo('../escape.txt')
        info.size = 1
        tar.addfile(info, io.BytesIO(b'x'))
    return buffer.getvalue()


class FakeSsh:
    def __init__(self):
        self.commands = []

    def __call__(self, argv, capture_output=True):
        command = argv[-1]
        self.commands.append(command)
        if command.startswith('cat '):
            out = ''.join(json.dumps(row) + '\n' for row in ROWS).encode() + b'not json\n'
        elif ' -cf - R-AAAA' in command:
            out = folder_tar('R-AAAA', {'report.zip': report_zip(MACHINES['R-AAAA']), 'meta.json': json.dumps(ROWS[0]).encode()})
        elif ' -cf - R-BBBB' in command:
            out = folder_tar('R-BBBB', {'report.zip': report_zip(MACHINES['R-BBBB']), 'meta.json': json.dumps(ROWS[1]).encode()})
        elif f' -cf - G-{GAME}' in command:
            barrier = {'first_digest_mismatch': 1, 'states': {'1': {'1': {'digest': 'aa', 'world': 5, 'blob': 'x'},
                                                                    '2': {'digest': 'bb', 'world': 5, 'blob': 'y'}}}}
            out = folder_tar(f'G-{GAME}', {'meta.json': json.dumps(ROWS[2]).encode(),
                                           'native-barrier.json': json.dumps(barrier).encode(),
                                           'desync-status.json': json.dumps({'tick': 229, 'desync': True,
                                                                             'first_mismatch': 1}).encode()})
        else:
            return subprocess.CompletedProcess(argv, 1, b'', b'no such file')
        return subprocess.CompletedProcess(argv, 0, out, b'')


class FetchReports(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.out = []
        self.ssh = FakeSsh()

    def tearDown(self):
        self.tmp.cleanup()

    def main(self, *args):
        return fetch.main(['--ssh', 'admin@master.invalid', '--out', self.tmp.name, *args], run=self.ssh,
                          out=self.out.append)

    def test_the_filters(self):
        self.assertEqual([r['code'] for r in fetch.matching(ROWS, desyncs=True)], ['R-AAAA', 'G-' + GAME])
        self.assertEqual([r['code'] for r in fetch.matching(ROWS, auto=False)], ['R-BBBB'])
        self.assertEqual([r['code'] for r in fetch.matching(ROWS, date='2026-12-02')], ['R-CCCC'])
        self.assertEqual([r['code'] for r in fetch.matching(ROWS, release='r1', auto=True)], ['R-AAAA', 'G-' + GAME])
        self.main('list', '--desyncs')
        self.assertEqual(self.out[-1], '2 of 4 rows')
        self.assertIn('step 229, desync True, first 1', self.out[1])

    def test_player_and_steam_username_in_list_and_filter(self):
        rows = [
            {**ROWS[0], 'player': 'PilotOne', 'steam_user': 'SteamPilot'},
            ROWS[1],
        ]
        self.assertEqual([r['code'] for r in fetch.matching(rows, player='pilot')], ['R-AAAA'])
        self.assertEqual([r['code'] for r in fetch.matching(rows, player='steampilot')], ['R-AAAA'])
        self.assertIn('by PilotOne (steam:SteamPilot)', fetch.row_line(rows[0]))
        self.assertNotIn(' by ', fetch.row_line(rows[1]))

    def test_get_by_code_unpacks_safely_and_sums_up(self):
        self.assertEqual(self.main('get', 'r-aaaa'), 0)
        folder = Path(self.tmp.name) / 'R-AAAA'
        self.assertTrue((folder / 'files' / 'runs' / '20261201-120000-lobby1' / 'summary.json').is_file())
        self.assertFalse((Path(self.tmp.name) / 'evil.txt').exists())
        self.assertFalse((Path(self.tmp.name).parent / 'escape.txt').exists())
        text = '\n'.join(self.out)
        for expected in ('== R-AAAA  desync (auto)', f'game {GAME}  slot 1', 'taken out: ip 2',
                         'first desync 1, desync ticks 229', "stops: {'client1': 104}", 'ERROR first',
                         'stop: client1/engine-output.log: SESSION_ENDED slot=p1 cause=stop'):
            self.assertIn(expected, text)

    def test_a_game_id_brings_every_report_and_the_relay_files(self):
        self.assertEqual(self.main('game', GAME), 0)
        text = '\n'.join(self.out)
        self.assertIn(f'game {GAME}: 3 report(s) and relay files', text)
        self.assertIn('native-barrier.json: first digest mismatch 1: ', text)
        self.assertIn('  digest: 1=aa 2=bb', text)
        self.assertNotIn('world:', text)                     # equal parts are not listed
        self.assertIn('desync-status.json: tick 229, desync True, first 1', text)
        self.assertTrue((Path(self.tmp.name) / f'G-{GAME}' / 'native-barrier.json').is_file())

    def test_the_players_pcs_side_by_side(self):
        self.assertEqual(self.main('game', GAME), 0)
        text = '\n'.join(self.out)
        self.assertIn('machine.json side by side (* = differs):', text)
        rows = {line[2:32].strip(): line for line in self.out if line[:1] in ('*', ' ') and len(line) > 32}
        for label in ('CPU vendor', 'cores / threads', 'X4 workers (layout)', 'config effectdistance', 'config gamma'):
            self.assertTrue(rows[label].startswith('* '), label)        # differs
        for label in ('X4 build', 'release', 'config lodfactor', 'resolution', 'DLCs'):
            self.assertTrue(rows[label].startswith('  '), label)        # the same
        self.assertIn('AuthenticAMD', rows['CPU vendor'])
        self.assertIn('GenuineIntel', rows['CPU vendor'])
        self.assertIn('16 / 32', rows['cores / threads'])
        self.assertIn('differs: CPU, CPU vendor, cores / threads, X4 workers (layout), config effectdistance', text)
        self.assertLess(text.index('machine.json side by side'), text.index('census:'))
        self.out.clear()                                                 # the machine command, of fetched folders
        folders = [str(Path(self.tmp.name) / code) for code in ('R-AAAA', 'R-BBBB')]
        self.assertEqual(fetch.main(['machine', *folders], out=self.out.append), 0)
        self.assertEqual(self.out[0], 'machine.json side by side (* = differs):')
        self.assertTrue(all(len(line) <= 120 for line in self.out[:-1]))
        self.out.clear()
        fetch.main(['machine', str(Path(self.tmp.name))], out=self.out.append)
        self.assertIn('no machine.json', self.out[0])

    def test_held_settings_and_fov_are_starred_rows(self):
        """Character and traffic density, reduced speed and FOV: rows of their own, starred when players differ."""
        root = Path(self.tmp.name)
        configs = ({'chardensity': '1.0', 'trafficdensity': '0.5', 'gamespeed': '0.3', 'fov': '0.8'},
                   {'chardensity': '0.2', 'trafficdensity': '0.5', 'gamespeed': '0.8', 'fov': '1.25'})
        folders = []
        for slot, config in enumerate(configs, 1):
            folder = root / f'held-s{slot}'
            (folder / 'files').mkdir(parents=True)
            (folder / 'files' / 'machine.json').write_text(json.dumps({'settings': {'config': config}}), encoding='utf-8')
            (folder / 'meta.json').write_text(json.dumps({'slot': slot}), encoding='utf-8')
            folders.append(str(folder))
        differ = fetch.machine_table(folders, out=self.out.append)
        self.assertEqual(differ, ['config chardensity', 'config gamespeed', 'config fov'])
        rows = {line[2:32].strip(): line for line in self.out if line[:1] in ('*', ' ') and len(line) > 32}
        self.assertTrue(rows['config trafficdensity'].startswith('  '))
        self.assertIn('1.25', rows['config fov'])

    def test_the_gpu_is_the_displays(self):
        """A PC whose first display adapter is the CPU's integrated one shows the card that drives its display."""
        data = {'hardware': {'gpus': [{'name': 'iGPU', 'driver': '1', 'vram_mb': 512},
                                      {'name': 'Card A', 'driver': '2', 'vram_mb': 32768},
                                      {'name': 'Card B', 'driver': '3', 'vram_mb': 16384}],
                             'displays': [{'primary': False, 'adapter': 'Card A'}, {'primary': True, 'adapter': 'Card B'}]}}
        rows = dict(fetch.MACHINE_ROWS)
        self.assertEqual(rows['GPU'](data), 'Card B')
        self.assertEqual(rows['GPU driver (VRAM MB)'](data), '3 16384')
        del data['hardware']['displays']                    # no display named: the one with the most memory
        self.assertEqual(rows['GPU'](data), 'Card A')
        self.assertIsNone(rows['GPU']({'hardware': {}}))

    def test_ssh_is_needed(self):
        with self.assertRaises(SystemExit):
            fetch.main(['--ssh', '', 'list'], run=self.ssh, out=self.out.append)


if __name__ == '__main__':
    unittest.main()
