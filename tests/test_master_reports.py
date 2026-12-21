"""The master's problem reports (src/lockstep/master/reports.py, docs/NETPLAY.md "Problem reports"): the upload
endpoint and its limits, the store, which slots of a game reported, the relay files kept after a game, the pruning of
automatic reports; and the launcher's client (MasterClient.send_report) against a real master on 127.0.0.1."""
import hashlib
import io
import json
import sys
import tempfile
import time
import unittest
import zipfile
from pathlib import Path

from master_support import HOST_IP, OTHER_IP, PLAYER_IP, RELEASE, MasterCase, MasterLimits  # noqa: E402

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / 'src'))
from lockstep.launcher import masterclient  # noqa: E402
from lockstep.master import reports  # noqa: E402


def a_zip(text='log line\n'):
    buffer = io.BytesIO()
    with zipfile.ZipFile(buffer, 'w') as z:
        z.writestr('helper.log', text)
    return buffer.getvalue()


class ReportApi(MasterCase):
    def post(self, data, query='release=' + RELEASE, ip=PLAYER_IP, sha=None):
        headers = {'X-X4MP-Sha256': sha or hashlib.sha256(data).hexdigest(), 'Content-Type': 'application/zip'}
        return self.call('POST', '/api/v1/reports?' + query, ip=ip, headers=headers, raw=data)

    def test_a_report_is_stored_with_its_facts(self):
        data = a_zip()
        answer = self.post(data, f'release={RELEASE}&game=0123456789abcdef&slot=2&kind=desync&names=0&note=it%20broke%0A')
        self.assertEqual(answer.status, 200, answer.body)
        code = answer.json['code']
        self.assertRegex(code, r'^R-[A-HJ-NP-Z2-9]{4}$')
        folder = next((self.data / 'reports').glob(f'*/{code}'))
        self.assertEqual((folder / 'report.zip').read_bytes(), data)
        meta = json.loads((folder / 'meta.json').read_text())
        self.assertEqual((meta['game'], meta['slot'], meta['kind'], meta['note'], meta['auto'], meta['release']),
                         ('0123456789abcdef', 2, 'desync', 'it broke', False, RELEASE))
        self.assertNotIn(PLAYER_IP, (folder / 'meta.json').read_text())   # the sender's address is not kept
        rows = (self.data / 'reports' / 'index.jsonl').read_text().splitlines()
        self.assertEqual(json.loads(rows[0])['code'], code)

    def test_who_reported_in_a_game_and_no_listing(self):
        self.post(a_zip(), f'release={RELEASE}&game=0123456789abcdef&slot=1&kind=ended')
        second = self.post(a_zip('b'), f'release={RELEASE}&game=0123456789abcdef&slot=2', ip=OTHER_IP)
        self.assertEqual([row['slot'] for row in second.json['others']], [1])
        listed = self.call('GET', '/api/v1/reports/game/0123456789abcdef').json
        self.assertEqual([(row['slot'], row['kind']) for row in listed['reports']], [(1, 'ended'), (2, 'manual')])
        self.assertNotIn('R-', json.dumps(listed))                          # no codes
        self.assertError(self.call('GET', '/api/v1/reports'), 400, 'bad_method')   # no listing of reports

    def test_limits(self):
        self.assertError(self.post(b'not a zip at all, but long enough'), 400, 'not_zip')
        self.assertError(self.post(a_zip(), sha='0' * 64), 400, 'bad_sha256')
        self.assertError(self.post(a_zip(), 'release=Bad%20Release'), 400, 'bad_request')
        self.assertError(self.post(a_zip(), f'release={RELEASE}&kind=other'), 400, 'bad_request')
        self.assertError(self.post(a_zip(), f'release={RELEASE}&slot=9'), 400, 'bad_request')
        big = self.call('POST', f'/api/v1/reports?release={RELEASE}', ip=PLAYER_IP,
                        headers={'X-X4MP-Sha256': 'a' * 64, 'Content-Length': str(reports.REPORT_MAX + 1)}, raw=b'')
        self.assertError(big, 413, 'too_large')
        self.assertEqual(list((self.data / 'reports').glob('*/R-*')), [])

    def test_the_rate_limit_per_address(self):
        for _ in range(int(MasterLimits().reports_burst)):   # 8: a desync's two parts and the game's end, two players
            self.assertEqual(self.post(a_zip(), ip=HOST_IP).status, 200)
        self.assertError(self.post(a_zip(), ip=HOST_IP), 429, 'rate_limited')
        self.assertEqual(self.post(a_zip(), ip=OTHER_IP).status, 200)    # another address is not held back

    def test_a_game_hears_of_the_reports_in_its_lobby(self):
        game = self.host_game()
        self.post(a_zip(), f'release={RELEASE}&game={game["game_id"]}&slot=1')
        answer = self.lobby(game, game['host_ticket'], ip=HOST_IP).json
        self.assertEqual([row['slot'] for row in answer['reports']], [1])

    def test_the_client(self):
        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp) / 'r.zip'
            path.write_bytes(a_zip())
            client = masterclient.MasterClient(f'http://127.0.0.1:{self.port}')
            answer = client.send_report(path, '0123456789abcdef', RELEASE, 2, 'ended', 'note ä', auto=True)
            self.assertRegex(answer['code'], r'^R-')
            self.assertEqual([(row['slot'], row['kind']) for row in client.game_reports('0123456789abcdef')],
                             [(2, 'ended')])
            meta = json.loads(next((self.data / 'reports').glob(f'*/{answer["code"]}/meta.json')).read_text())
            self.assertEqual((meta['note'], meta['auto']), ('note ä', True))
            with self.assertRaises(masterclient.MasterError) as refused:
                client.send_report(path, '', 'Not A Release', 0, 'manual')
            self.assertEqual(refused.exception.code, 'bad_request')

    def test_a_desync_reports_part_and_step_throttled(self):
        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp) / 'r.zip'
            path.write_bytes(a_zip('x' * 40_000))
            client = masterclient.MasterClient(f'http://127.0.0.1:{self.port}')
            started = time.monotonic()
            answer = client.send_report(path, '0123456789abcdef', RELEASE, 2, 'desync', auto=True,
                                        extra={'part': 1, 'tick': 5891}, rate=64 * 1024)
            self.assertGreater(time.monotonic() - started, path.stat().st_size / (64 * 1024) * 0.8)   # throttled
            folder = next((self.data / 'reports').glob(f'*/{answer["code"]}'))
            self.assertEqual(folder.joinpath('report.zip').read_bytes(), path.read_bytes())
            meta = json.loads((folder / 'meta.json').read_text())
            self.assertEqual((meta['kind'], meta['part'], meta['tick'], meta['slot']), ('desync', 1, 5891, 2))
            row = json.loads((self.data / 'reports' / 'index.jsonl').read_text().splitlines()[-1])
            self.assertEqual((row['part'], row['tick']), (1, 5891))
            plain = client.send_report(path, '', RELEASE, 0, 'manual')      # no part, no step: neither field
            meta = json.loads(next((self.data / 'reports').glob(f'*/{plain["code"]}/meta.json')).read_text())
            self.assertNotIn('part', meta)
            self.assertNotIn('tick', meta)
        self.assertError(self.post(a_zip(), f'release={RELEASE}&kind=desync&part=0'), 400, 'bad_request')
        self.assertError(self.post(a_zip(), f'release={RELEASE}&kind=desync&part=x'), 400, 'bad_request')
        self.assertError(self.post(a_zip(), f'release={RELEASE}&kind=desync&tick=-5'), 400, 'bad_request')

    def test_reporter_username_and_steam_user_stored_and_omitted_when_opted_out(self):
        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp) / 'r.zip'
            path.write_bytes(a_zip())
            client = masterclient.MasterClient(f'http://127.0.0.1:{self.port}')
            with_name = client.send_report(path, '0123456789abcdef', RELEASE, 1, 'desync', auto=True,
                                           extra={'part': 1, 'tick': 42, 'player': 'Pilot One | bad',
                                                  'steam_user': 'SteamPilot'})
            meta = json.loads(next((self.data / 'reports').glob(f'*/{with_name["code"]}/meta.json')).read_text())
            self.assertEqual(meta['player'], 'Pilot One bad')
            self.assertEqual(meta['steam_user'], 'SteamPilot')
            row = json.loads((self.data / 'reports' / 'index.jsonl').read_text().splitlines()[-1])
            self.assertEqual(row['player'], 'Pilot One bad')
            self.assertEqual(row['steam_user'], 'SteamPilot')
            # HTTP game_reports never exposes usernames
            listed = self.call('GET', '/api/v1/reports/game/0123456789abcdef').json
            self.assertNotIn('Pilot', json.dumps(listed))
            self.assertNotIn('SteamPilot', json.dumps(listed))
            # Opt-out: no player or steam_user field in meta.json or index.jsonl
            opted_out = client.send_report(path, '0123456789abcdef', RELEASE, 2, 'desync', auto=True)
            meta2 = json.loads(next((self.data / 'reports').glob(f'*/{opted_out["code"]}/meta.json')).read_text())
            self.assertNotIn('player', meta2)
            self.assertNotIn('steam_user', meta2)
            row2 = json.loads((self.data / 'reports' / 'index.jsonl').read_text().splitlines()[-1])
            self.assertNotIn('player', row2)
            self.assertNotIn('steam_user', row2)


class StoreTests(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.now = [time.time()]
        self.store = reports.ReportStore(Path(self.tmp.name) / 'reports', 1 << 30, clock=lambda: self.now[0],
                                         log=lambda _t: None, auto_bytes_max=3000)

    def tearDown(self):
        self.tmp.cleanup()

    def put(self, auto=True, size=1000, game='0123456789abcdef'):
        data = b'PK\x03\x04' + b'x' * (size - 4)
        self.store.reserve(len(data))
        try:
            return self.store.store(io.BytesIO(data), len(data), hashlib.sha256(data).hexdigest(), game, RELEASE, 1,
                                    'ended', '', False, auto=auto)
        finally:
            self.store.release(len(data))

    def test_automatic_reports_are_pruned_by_age_and_size(self):
        old = self.put()
        hand = self.put(auto=False)
        self.now[0] += reports.AUTO_KEEP_S + 10
        kept = [self.put() for _ in range(4)]   # 4000 bytes of auto reports: the oldest of them goes too
        self.assertEqual(self.store.prune_auto(), 2)
        codes = {json.loads(line)['code'] for line in self.store.index_file.read_text().splitlines()}
        self.assertEqual(codes, {hand.code, *(meta.code for meta in kept[1:])})
        self.assertFalse((self.store.folder / old.date / old.code).exists())
        self.assertTrue((self.store.folder / hand.date / hand.code).exists())   # by hand: kept
        again = reports.ReportStore(self.store.folder, 1 << 30, log=lambda _t: None)   # a restart reads the index
        self.assertEqual(again.codes, codes)

    def test_a_relayed_games_files_are_kept_after_it(self):
        relay = Path(self.tmp.name) / 'relay'
        relay.mkdir()
        (relay / 'relay.log').write_text('NATIVE_GATE DESYNC tick=1\n')
        (relay / 'desync-status.json').write_text(json.dumps({'desync': True, 'first_mismatch': 1, 'mismatches': 229}))
        (relay / 'native-barrier.json').write_text('{}')
        (relay / 'allow.txt').write_text('81.2.69.142\n')
        folder = self.store.keep_relay('0123456789abcdef', RELEASE, relay, players=2, step=229,
                                       status=json.loads((relay / 'desync-status.json').read_text()))
        self.assertEqual(sorted(p.name for p in folder.iterdir()),
                         ['desync-status.json', 'meta.json', 'native-barrier.json', 'relay.log'])   # no addresses
        row = json.loads(self.store.index_file.read_text().splitlines()[-1])
        self.assertEqual((row['code'], row['kind'], row['auto'], row['first_mismatch'], row['step']),
                         ('G-0123456789abcdef', 'relay', True, 1, 229))
        self.assertEqual(self.store.recent('0123456789abcdef'), [])   # not a player's report
        self.now[0] += reports.AUTO_KEEP_S + 10
        self.assertEqual(self.store.prune_auto(), 1)                  # pruned as the automatic reports
        self.assertFalse(folder.exists())


class RelayFilesOnStop(MasterCase):
    def test_the_master_keeps_a_relay_games_files_when_it_ends(self):
        relay_dir = Path(self.tmp.name) / 'relaydir'
        relay_dir.mkdir()
        (relay_dir / 'relay.log').write_text('NATIVE_GATE RELAY READY\n')
        (relay_dir / 'desync-status.json').write_text(json.dumps({'desync': True, 'first_mismatch': 1, 'mismatches': 229}))

        class Relay:
            port = self.relay_ports[0]
            run_dir = relay_dir
            status_file = relay_dir / 'desync-status.json'

            def step(self):
                return 229

            def stop(self):
                pass
        game = self.host_game()
        self.master.pool.taken.add(Relay.port)
        self.master.stop_relay(game['game_id'], Relay())
        kept = list((self.data / 'reports').glob(f'*/G-{game["game_id"]}'))
        self.assertEqual(len(kept), 1)
        self.assertTrue((kept[0] / 'relay.log').is_file())
        self.assertTrue(any('relay files kept' in line for line in self.logs))


if __name__ == '__main__':
    unittest.main()
