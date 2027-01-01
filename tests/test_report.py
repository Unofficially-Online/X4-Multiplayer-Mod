"""Send report (src/lockstep/launcher/report.py, docs/NETPLAY.md "Problem reports"): what the collector takes, what it
takes out, the caps, the automatic queue (retry, drop, opt-out). Offline: made-up logs in a temporary folder."""
import hashlib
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
from lockstep.launcher import report  # noqa: E402

PUBLIC = '203.0.113.77'      # documentation addresses are not global: the tests use made-up global ones too
PLAYER_IP = '81.2.69.142'
OTHER_IP = '81.2.69.160'
MASTER_IP = '93.184.216.34'


def write(path, text, binary=False):
    path = Path(path)
    path.parent.mkdir(parents=True, exist_ok=True)
    if binary:
        path.write_bytes(text)
    else:
        path.write_text(text, encoding='utf-8')
    return path


def make_local(root, runs=3):
    """A .local as a release has it: helper logs, game folders, a snapshot folder, saves and session files."""
    local = Path(root) / '.local'
    write(local / 'helper.log', 'helper ready (kit C:\\Users\\Mara\\AppData\\Local\\X4 Online)\nnetplay: request HOST\n')
    write(local / 'helper-lobby.log', 'lobby: started\n')
    for number in range(runs):
        run = local / 'runs' / f'2026120{number + 1}-120000-lobby1'
        write(run / 'launcher.log', f'run {number}: relay {MASTER_IP}:47200 player {PLAYER_IP}\n')
        write(run / 'summary.json', json.dumps({'outcome': 'played', 'first_desync': 229, 'slot': 2}))
        write(run / 'desync-status.json', json.dumps({'tick': 300, 'first_mismatch': 229}))
        write(run / 'errors.log', 'ERROR one\n')
        write(run / 'chat.log', 'tick 5  Mara (player 2): hello\n')
        write(run / 'client1' / 'engine-output.log',
              'X4 log\n[=ERROR=] NATIVE_GATE CHAT tick=5 slot=2 name=Mara text=hello%20there\n')
        write(run / 'client1' / 'x4lan-crash.txt', 'CRASH at 0x1234\n')
        write(run / 'client1' / 'save_009.xml.gz', b'\x1f\x8bSAVE', binary=True)
        write(run / 'client1' / 'installed' / 'x4_lan_lab-config.lua', 'token = "' + 'a' * 32 + '"')
        write(run / 'netplay' / 'upload' / 'session.json', '{"session": 1}')
        write(run / 'saves' / 'save_001.json', '{"save": 1}')
    write(local / 'runs' / 'snapshot-20261125-175607' / 'client1' / 'engine-output.log', 'snapshot\n')
    return local


def names(zip_path):
    with zipfile.ZipFile(zip_path) as z:
        return set(z.namelist())


def read(zip_path, name):
    with zipfile.ZipFile(zip_path) as z:
        return z.read(name).decode('utf-8')


class Collector(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.root = Path(self.tmp.name)
        self.local = make_local(self.root)
        self.sources = report.Sources(local=self.local, runs=self.local / 'runs')

    def tearDown(self):
        self.tmp.cleanup()

    def scrubber(self, names_ok=False):
        return report.Scrubber(user_names=['Mara'], pc_names=['MARA-PC'], home='C:\\Users\\Mara',
                               keep_ips={MASTER_IP}, names=names_ok)

    def test_what_goes_in_and_what_stays_out(self):
        out = self.root / 'r.zip'
        manifest = report.collect(self.sources, out, {'release': 'r1', 'game': 'g1', 'slot': 2, 'kind': 'desync',
                                                      'note': 'it broke'}, self.scrubber())
        inside = names(out)
        self.assertIn('helper.log', inside)
        self.assertIn('helper-lobby.log', inside)
        newest = 'runs/20261203-120000-lobby1/'
        for name in ('launcher.log', 'summary.json', 'desync-status.json', 'errors.log', 'client1/engine-output.log',
                     'client1/x4lan-crash.txt'):
            self.assertIn(newest + name, inside)
        self.assertIn('runs/20261202-120000-lobby1/launcher.log', inside)       # the two newest game folders
        self.assertFalse(any(name.startswith('runs/20261201-') for name in inside))
        self.assertFalse(any('snapshot' in name for name in inside))
        self.assertFalse(any(name.endswith(('.xml.gz', '.lua')) for name in inside))          # no saves, no config
        self.assertFalse(any('/netplay/' in name or '/saves/' in name or '/installed/' in name for name in inside))
        self.assertNotIn(newest + 'chat.log', inside)                                         # the chat: not agreed
        meta = json.loads(read(out, 'report.json'))
        self.assertEqual((meta['release'], meta['game'], meta['slot'], meta['kind'], meta['note']),
                         ('r1', 'g1', 2, 'desync', 'it broke'))
        self.assertFalse(meta['names_included'])
        self.assertEqual(meta['runs'], ['20261203-120000-lobby1', '20261202-120000-lobby1'])
        self.assertIn({'name': newest + 'chat.log', 'why': 'the chat (names left out)'}, meta['left_out'])
        self.assertIn('2 game folders', manifest.summary())

    def test_personal_data_is_taken_out(self):
        out = self.root / 'r.zip'
        report.collect(self.sources, out, {}, self.scrubber())
        helper = read(out, 'helper.log')
        self.assertNotIn('Mara', helper)
        self.assertIn('%USERPROFILE%\\AppData\\Local\\X4 Online', helper)
        launcher = read(out, 'runs/20261203-120000-lobby1/launcher.log')
        self.assertIn(MASTER_IP, launcher)            # the master: what the session needs
        self.assertNotIn(PLAYER_IP, launcher)
        self.assertIn('player ip-1', launcher)
        x4 = read(out, 'runs/20261203-120000-lobby1/client1/engine-output.log')
        self.assertIn('NATIVE_GATE CHAT tick=5 slot=2 name=- text=-', x4)
        self.assertNotIn('hello', x4)

    def test_with_the_players_agreement_the_chat_goes_in(self):
        out = self.root / 'r.zip'
        report.collect(self.sources, out, {}, self.scrubber(names_ok=True))
        self.assertIn('runs/20261203-120000-lobby1/chat.log', names(out))
        x4 = read(out, 'runs/20261203-120000-lobby1/client1/engine-output.log')
        self.assertIn('text=hello%20there', x4)

    def test_the_scrubber(self):
        s = report.Scrubber(user_names=['mara'], pc_names=['DESKTOP-7Q2'], home='C:\\Users\\mara', keep_ips={MASTER_IP})
        text = s.apply('C:\\Users\\Mara\\x and C:/Users/mara/y and "C:\\\\Users\\\\mara\\\\z" and D:\\Users\\Bob\\w '
                       'mara on DESKTOP-7Q2; marathon stays')
        self.assertNotIn('mara', text.replace('marathon', '').lower())
        self.assertNotIn('Bob', text)
        self.assertIn('<pc>', text)
        self.assertIn('marathon', text)
        ips = s.apply(f'{PLAYER_IP} {OTHER_IP} {PLAYER_IP}:47000 127.0.0.1 {MASTER_IP} 1.2.3')
        self.assertEqual(ips, f'ip-1 ip-2 ip-1:47000 127.0.0.1 {MASTER_IP} 1.2.3')
        self.assertEqual(s.apply('from 2a00:1450:4001:82a::200e at 12:34:56'), 'from ip6-1 at 12:34:56')
        self.assertEqual(s.apply('steam 76561198012345678 mail a.b@example.org token=' + 'f' * 32),
                         'steam <steamid> mail <email> token=<token>')
        self.assertGreaterEqual(s.counts['user'], 4)
        self.assertEqual(s.counts['ip'], 4)

    def test_lan_addresses_become_one_name_each(self):
        """A home network's addresses (private, link-local, carrier NAT, IPv6 ULA / link-local) leave the PC as lan-1,
        lan6-1 ...: one address one name, so a relay row and a probe row still match. Loopback, 0.x (a release
        number's shape) and the master stay."""
        s = report.Scrubber(keep_ips={MASTER_IP})
        text = s.apply('direct 192.168.1.5:47010 peer 10.0.0.2 again 192.168.1.5 lan 172.20.3.4 ll 169.254.7.7 '
                       'cgnat 100.72.1.9 v6 fd12:3456:789a::1 ll6 fe80::1 loop 127.0.0.1 ::1 release 0.26.5.9 '
                       f'master {MASTER_IP} other {OTHER_IP}')
        self.assertEqual(text, 'direct lan-1:47010 peer lan-2 again lan-1 lan lan-3 ll lan-4 cgnat lan-5 '
                               'v6 lan6-1 ll6 lan6-2 loop 127.0.0.1 ::1 release 0.26.5.9 '
                               f'master {MASTER_IP} other ip-1')
        self.assertEqual(s.counts['lan'], 8)
        again = report.seeded(report.Scrubber(), report.scrubbed_ips(s))   # the game's next report: the same names
        self.assertEqual(again.apply('10.0.0.2 192.168.1.5'), 'lan-2 lan-1')

    def test_the_vote_for_faster_time_in_a_receipt_is_no_address(self):
        """session/seta.h writes |V<rule>.<running>.<held>.<non-voting>| into every step's receipt: 'V1.0.2.0' became ip-1 in
        one player's report and ip-3 in the other's, so two reports of a pair in step did not read alike (28 Dec)."""
        row = 'receipt=W2:0:0000|D0|V1.0.2.0|PUIREP_1:0:0'
        self.assertEqual(report.Scrubber().apply(row), row)
        s = report.Scrubber()
        self.assertEqual(s.apply(f'D0|V1.1.12.4|P {OTHER_IP} |V{OTHER_IP}| V1.0.2.0 V8.8.8.8|'),
                         'D0|V1.1.12.4|P ip-1 |Vip-1| Vip-2 Vip-3|')   # anything else of that shape still goes

    def test_join_codes_invites_and_secrets_never_leave(self):
        s = report.Scrubber()
        text = s.apply("netplay: page asked: JOINCODE text='K7QX-3FNA'\n"
                       "JOINCODE text='X4MP-192.168.1.5-47000-" + 'a' * 32 + "'\n"
                       'secret=' + 'b' * 32 + ' ticket ' + 'c' * 32 + ' log_token=' + 'd' * 32 + '\n'
                       'a GUID 1234ABCD-5678-90AB stays, as does run 20261203-120000')
        self.assertNotIn('K7QX', text)
        self.assertNotIn('a' * 32, text)
        for secret in ('b', 'c', 'd'):
            self.assertNotIn(secret * 32, text)
        self.assertIn("text='<code>'", text)
        self.assertIn("text='<invite>'", text)
        self.assertIn('1234ABCD-5678-90AB', text)
        self.assertIn('20261203-120000', text)

    def test_secrets_leave_no_json_however_it_is_written(self):
        """summary.json is written with indent=2, so a blank stands behind the colon: the ended game's secret and a LAN
        game's token went up with every report of a host after a Resync."""
        info = {'rejoin_info': {'secret': 'b' * 32, 'token': 'c' * 32, 'tick': 73627}, 'log_token': 'd' * 32}
        for written in (json.dumps(info, indent=2), json.dumps(info), json.dumps(info, separators=(',', ':')),
                        json.dumps({'inner': json.dumps(info)}, indent=2)):
            s = report.Scrubber()
            text = s.apply(written)
            for secret in ('b', 'c', 'd'):
                self.assertNotIn(secret * 32, text)
            self.assertEqual(s.counts['token'], 3)
            self.assertEqual(text.count('<token>'), 3)
            self.assertIn('73627', text)
            json.loads(text)   # the file is still one that can be read

    def test_player_names_become_slots(self):
        """The lobby's names, this PC's own name and the names the gate's rows give by slot become slot-K wherever they
        show (launcher rows, join rows, the config block); a company's name becomes company-K; the host's game name
        <game name>. The chat rows' names and text are dropped as before."""
        s = report.Scrubber(players={'Bravo2Wing': 2, 'Mara Lind': None}, games=['Friday Night Trade'])
        x4 = s.apply('[=ERROR=] NATIVE_GATE CHAT_NAME_TOLD slot=3 name=Zed%20Q ok=true\n'
                     '[=ERROR=] NATIVE_GATE CHAT tick=5 slot=2 name=Bravo2Wing text=hi\n'
                     '[=ERROR=] NATIVE_GATE COMPANY_NAME tick=9 slot=3 faction=x4lan_player3 name=Zed%27s%20Corp\n'
                     'join row: Zed Q took slot 3; Bravo2Wing waits; Mara Lind hosts; Bravo2Winger is another\n'
                     "X4LAN_CONFIG.native_gate_chat_name = 'Mara Lind'\n"
                     "netplay: page asked: HOST players=3 public=1 name='Friday Night Trade'\n"
                     'netplay: CONTINUE: autosave of Friday Night Trade (3 players)')
        for name in ('Bravo2Wing ', 'Mara', 'Zed', 'Friday'):
            self.assertNotIn(name, x4)
        self.assertIn('CHAT_NAME_TOLD slot=3 name=slot-3 ok=true', x4)
        self.assertIn('slot=2 name=- text=-', x4)
        self.assertIn('slot=3 faction=x4lan_player3 name=company-3', x4)
        self.assertIn('join row: slot-3 took slot 3; slot-2 waits; name-1 hosts; Bravo2Winger is another', x4)
        self.assertIn("native_gate_chat_name = '<player>'", x4)
        self.assertIn("name='<game name>'", x4)
        self.assertIn('autosave of <game name> (3 players)', x4)
        # the names the scrubber learnt go with the queue's entry: the whole log packed later uses them too
        later = report.seeded(report.Scrubber(), report.scrubbed_ips(s))
        self.assertEqual(later.apply('Zed Q left'), 'slot-3 left')
        # a player called as one of the logs' own words is not looked for
        self.assertEqual(report.Scrubber(players={'tick': 2, 'ok': 3}).apply('tick=5 ok=1'), 'tick=5 ok=1')
        # with the player's agreement (names in the report) the names stay
        self.assertIn('Bravo2Wing', report.Scrubber(players={'Bravo2Wing': 2}, names=True).apply('Bravo2Wing waits'))

    def test_the_lobby_list_names_feed_the_scrubber(self):
        from lockstep.launcher import netplay
        with mock.patch.dict(report.KNOWN_PLAYERS, clear=True):
            netplay.player_rows({'players': [{'slot': 1, 'host': True, 'name': 'Ben'},
                                             {'slot': 2, 'name': 'Ben'}, {'slot': 3, 'name': 'Quinn'}]})
            with mock.patch.dict(os.environ, {'X4LS_STEAM_NAME': '0', 'X4LS_PLAYER_FILE': str(self.root / 'none.json')}):
                s = report.this_pc_scrubber()
        self.assertEqual(s.apply('Ben and Ben (2) and Quinn'), 'slot-1 and slot-2 and slot-3')

    def test_user_paths_in_every_spelling(self):
        s = report.Scrubber()
        text = s.apply('C:\\Users\\Mara Lind\\AppData x /home/mara/.steam y /Users/mara/Library '
                       'Z:\\home\\mara\\x4 C%3A%5CUsers%5Cmara%5Cx4 C:\\Documents and Settings\\mara\\x '
                       'pfx/drive_c/users/steamuser/Documents C:\\Users\\Public\\x')
        for leak in ('Mara', 'mara', 'Lind'):
            self.assertNotIn(leak, text)
        self.assertIn('users/steamuser/', text)
        self.assertIn('Users\\Public', text)
        self.assertIn('%5CUsers%5C<user>%5Cx4', text)

    def test_a_long_log_keeps_its_start_and_end(self):
        big = 'A' * (report.FILE_MAX + 3 * report.MIB) + 'THE END'
        write(self.local / 'runs' / '20261203-120000-lobby1' / 'client1' / 'engine-output.log', 'START' + big)
        out = self.root / 'r.zip'
        manifest = report.collect(self.sources, out, {}, self.scrubber())
        text = read(out, 'runs/20261203-120000-lobby1/client1/engine-output.log')
        self.assertTrue(text.startswith('START'))
        self.assertTrue(text.endswith('THE END'))
        self.assertIn('bytes of the middle are left out', text)
        self.assertLessEqual(len(text), report.FILE_MAX + 200)
        entry = next(e for e in manifest.files if e['name'].endswith('client1/engine-output.log')
                     and '20261203' in e['name'])
        self.assertTrue(entry['cut'])

    def test_the_cap(self):
        import os
        for index in range(6):   # hardly compressible logs: 6 x 2 MB do not fit a 5 MB report
            write(self.local / 'runs' / '20261203-120000-lobby1' / f'extra{index}.log', os.urandom(report.MIB).hex())
        out = self.root / 'r.zip'
        manifest = report.collect(self.sources, out, {}, self.scrubber(), cap=5 * report.MIB)
        self.assertLessEqual(out.stat().st_size, 5 * report.MIB)
        self.assertTrue(any('the report is full' in e['why'] for e in manifest.left_out))
        self.assertIn('runs/20261203-120000-lobby1/summary.json', names(out))   # the first ones are in

    def test_a_large_barrier_keeps_the_rows_around_the_first_desync(self):
        states = {str(tick): {'1': {'digest': tick, 'blob': 'x' * 500}, '2': {'digest': tick + (tick == 229)}}
                  for tick in range(6000)}
        write(self.local / 'runs' / '20261203-120000-lobby1' / 'native-barrier.json',
              json.dumps({'first_digest_mismatch': 229, 'verdict': 'diverged', 'states': states,
                          'released_at': {str(t): t for t in range(6000)}}))
        out = self.root / 'r.zip'
        report.collect(self.sources, out, {}, self.scrubber())
        data = json.loads(read(out, 'runs/20261203-120000-lobby1/native-barrier.json'))
        self.assertEqual(data['first_digest_mismatch'], 229)
        self.assertEqual(sorted(map(int, data['states'])), [226, 227, 228, 229, 230, 231, 232, 5997, 5998, 5999])
        self.assertIn('left out', data['released_at'])

    def test_the_current_game_folder_and_live_logs(self):
        current = self.local / 'runs' / '20261130-235959-hotjoin2'
        write(current / 'launcher.log', 'hot join\n')
        live = write(self.root / 'profile' / 'x4ls-c1.log', 'live X4 log\n')
        sources = report.Sources(local=self.local, runs=self.local / 'runs', current=current,
                                 live=(('client1/engine-output.log', live),))
        out = self.root / 'r.zip'
        manifest = report.collect(sources, out, {}, self.scrubber())
        self.assertEqual(manifest.runs, ['20261130-235959-hotjoin2', '20261203-120000-lobby1'])
        self.assertIn('live/client1/engine-output.log', names(out))
        self.assertIn("this game's X4 log", manifest.summary())

    def test_a_census_record_goes_as_it_is_and_only_a_whole_one(self):
        """28 Dec: a report with 10 to 16 census records took 19 to 40 s, nearly all of it the search for names in rows of
        hex numbers. A text that is a record to its last sign goes as it is, also with a number in it that looks like the
        player's Steam account (that broke the row); anything else in it, and all of it is cleaned as before."""
        row = '0000000000015df4 02b518c8 0000000f 0000000000015df2 ' + ' '.join(['860fcd13c844775b'] * 4 + ['0000000000000000'] * 2
                                                                                  + ['-' * 16]) + '\n'
        self.assertEqual(len(row), report.CENSUS_ROW)
        head = 'WORLD_RECORD_2 tick=7200 objects=3 changed=3 rows=3 state=WORLD_IMPORTED_2:7200:3'
        head += ':63feb9709f0f78941d0e728748d011cf4f47bd2074babaf2842fa2337db2bad8' * 4 + '\n'
        account = 0x2b518c8

        def cleaned(text):
            return report.Scrubber(user_names=['mara'], names=False, accounts=[account]).apply(text)
        self.assertEqual(cleaned(head + row * 3), head + row * 3)
        self.assertIsInstance(cleaned(head + row * 3), report.Clean)
        cut = head + row + report.CUT_MARK.format(left=171) + row
        self.assertEqual(cleaned(cut), cut)
        for odd in (head + row * 2 + 'C:\\Users\\mara\\x\n',                                   # a line that is no row
                    head + row + row[:100] + '\n' + row,                                        # a row of another width
                    head + row.replace('860fcd13c844775b', 'mara 192.168.7.7', 1) + row,          # a word in a row
                    head.replace('WORLD_IMPORTED_2', '\\Users\\mara\\x') + row,                  # a word in the head
                    'x\n' + head + row):
            with self.subTest(odd=odd[-60:]):
                out = cleaned(odd)
                self.assertNotIn('mara', out)
                self.assertNotIn('192.168.7.7', out)
                self.assertIn('<steamid>', out)      # through the whole cleaner

    def test_a_text_that_fits_as_it_is_is_compressed_once(self):
        writer = report.ZipWriter(self.root / 'once.zip', 1 << 20)
        with mock.patch.object(report.io, 'BytesIO', side_effect=AssertionError('measured first')):
            self.assertTrue(writer.add('a.txt', report.Clean('row\n' * 1000)))
        self.assertTrue(writer.add('b.txt', report.Clean('row\n' * 400000)))           # 1.5 MB, a few KB packed: measured
        noise = report.Clean(''.join(hashlib.sha256(str(k).encode()).hexdigest() for k in range(40000)))
        self.assertFalse(writer.add('c.txt', noise))                                   # 2.4 MB, 1.3 MB packed: over the cap
        writer.close()
        self.assertEqual(sorted(names(self.root / 'once.zip')), ['a.txt', 'b.txt'])

    def test_the_newest_census_records_of_a_running_game(self):
        profile = self.root / 'profile'
        for k, age in ((0, 30), (1, 0), (2, 400), (3, 300), (4, 200)):
            path = write(profile / f'x4lan-census-{k}.txt', f'WORLD_RECORD_1 tick={k}\n')
            stamp = time.time() - age
            os.utime(path, (stamp, stamp))
        newest = report.newest_census_records(profile)
        self.assertEqual([path.name for path in newest], ['x4lan-census-1.txt', 'x4lan-census-0.txt', 'x4lan-census-4.txt'])
        self.assertEqual(report.newest_census_records(self.root / 'nowhere'), [])
        sources = report.Sources(local=self.local, runs=self.local / 'runs',
                                 live=tuple((f'client1/{path.name}', path) for path in newest))
        out = self.root / 'r.zip'
        report.collect(sources, out, {}, self.scrubber())
        self.assertIn('live/client1/x4lan-census-1.txt', names(out))

    def test_the_note(self):
        self.assertEqual(report.clean_note('two\nlines\x00 and\ttabs'), 'two lines and tabs')
        self.assertEqual(len(report.clean_note('ä' * 200).encode('utf-8')), 150)


class FakeClient:
    """send_report of a MasterClient: answers codes, or fails as told."""
    def __init__(self, fail=None):
        self.fail = fail
        self.sent = []

    def send_report(self, path, game_id, release, slot, kind, note='', names=False, auto=False):
        if self.fail:
            raise self.fail
        self.sent.append({'path': Path(path).name, 'game': game_id, 'kind': kind, 'auto': auto, 'names': names,
                          'bytes': Path(path).read_bytes()[:2]})
        return {'code': f'R-AB{len(self.sent):02d}', 'size': Path(path).stat().st_size, 'others': [{'slot': 1}]}


class MasterError(Exception):
    def __init__(self, code, why=''):
        super().__init__(why)
        self.code = code
        self.why = why


class Sending(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.root = Path(self.tmp.name)
        self.local = make_local(self.root, runs=1)
        self.sources = report.Sources(local=self.local, runs=self.local / 'runs')
        self.shown = []

    def tearDown(self):
        self.tmp.cleanup()

    def test_sent_to_the_master(self):
        client = FakeClient()
        outcome = report.make_and_send(self.sources, {'release': 'r1', 'game': 'g1', 'slot': 2, 'kind': 'manual'},
                                       master=client, log=lambda _t: None, desktop=lambda: self.root,
                                       show=self.shown.append)
        self.assertEqual((outcome.state, outcome.code), ('sent', 'R-AB01'))
        self.assertEqual(client.sent[0]['bytes'], b'PK')
        self.assertEqual(list((self.local / 'reports').glob('*.zip')), [])   # sent: not kept

    def test_without_the_master_the_zip_goes_to_the_desktop(self):
        desktop = self.root / 'Desktop'
        desktop.mkdir()
        for client in (None, FakeClient(fail=MasterError('unreachable', 'no answer'))):
            outcome = report.make_and_send(self.sources, {'kind': 'error'}, master=client, log=lambda _t: None,
                                           desktop=lambda: desktop, show=self.shown.append,
                                           errors=(MasterError, OSError))
            self.assertEqual(outcome.state, 'saved')
            self.assertTrue(Path(outcome.path).is_file())
            self.assertEqual(Path(outcome.path).parent, desktop)
            self.assertEqual(self.shown[-1], Path(outcome.path))   # Explorer shows it
            time.sleep(1.1)   # the next zip gets another name
        self.assertEqual(outcome.why, 'no answer')

    def test_a_configured_server_that_does_not_answer_keeps_the_report_and_sends_it_later(self):
        """18 Dec: a Send report from a Steam-started X4 timed out at the master and the player saw no outcome they
        could act on. With a server configured the report stays in the queue (a 'manual' entry) and goes when the
        server answers; nothing lands on the Desktop."""
        desktop = self.root / 'Desktop'
        desktop.mkdir()
        for client in (None, FakeClient(fail=MasterError('unreachable', 'timed out'))):
            outcome = report.make_and_send(self.sources, {'release': 'r1', 'kind': 'manual'}, master=client,
                                           master_url='https://lobby.invalid', log=lambda _t: None,
                                           desktop=lambda: desktop, show=self.shown.append, names=False,
                                           errors=(MasterError, OSError))
            self.assertEqual(outcome.state, 'kept')
            self.assertEqual(Path(outcome.path).parent, report.queue_folder(self.local))
            time.sleep(1.1)
        self.assertEqual(outcome.why, 'timed out')
        self.assertEqual((list(desktop.iterdir()), self.shown), ([], []))
        self.assertEqual(list((self.local / 'reports').glob('*.zip')), [])   # the work zip went into the queue
        entries = [entry for _path, entry in report.queued(self.local)]
        self.assertEqual(len(entries), 2)
        self.assertTrue(all(entry['manual'] and entry['meta']['kind'] == 'manual' for entry in entries))
        client = FakeClient()
        sent = report.send_queue(self.local, client, log=lambda _t: None, errors=(MasterError, OSError))
        self.assertEqual(len(sent), 2)
        self.assertEqual(report.queued(self.local), [])


class Queue(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.local = make_local(Path(self.tmp.name), runs=1)
        self.sources = report.Sources(local=self.local, runs=self.local / 'runs')
        self.logs = []

    def tearDown(self):
        self.tmp.cleanup()

    def queue(self, kind='ended'):
        return report.queue_report(self.sources, {'release': 'r1', 'game': 'g1', 'slot': 1, 'kind': kind},
                                   log=self.logs.append)

    def test_queued_then_sent_and_gone(self):
        path = self.queue('desync')
        self.assertRegex(path.name, r'^\d{8}-\d{6}-desync-\d+\.zip$')   # the time, the kind, this process
        meta = json.loads(read(path, 'report.json'))
        self.assertTrue(meta['auto'])
        self.assertFalse(meta['names_included'])   # an auto report never takes the chat
        client = FakeClient()
        sent = report.send_queue(self.local, client, log=self.logs.append)
        self.assertEqual([code for code, _ in sent], ['R-AB01'])
        self.assertEqual((client.sent[0]['kind'], client.sent[0]['auto'], client.sent[0]['names']), ('desync', True, False))
        self.assertEqual(report.queued(self.local), [])

    def test_offline_it_waits_and_is_tried_again(self):
        self.queue()
        down = FakeClient(fail=MasterError('unreachable', 'down'))
        now = time.time()
        self.assertEqual(report.send_queue(self.local, down, now=now, errors=(MasterError,), log=self.logs.append), [])
        (_, entry), = report.queued(self.local)
        self.assertEqual(entry['tries'], 1)
        self.assertAlmostEqual(entry['next_at'], now + report.RETRY_S[0], delta=1)
        up = FakeClient()
        self.assertEqual(report.send_queue(self.local, up, now=now + 10), [])            # not due yet
        self.assertEqual(len(report.send_queue(self.local, up, now=now + report.RETRY_S[0] + 1, log=self.logs.append)), 1)
        self.assertEqual(report.queued(self.local), [])

    def test_not_while_a_game_runs(self):
        self.queue()
        self.assertEqual(report.send_queue(self.local, FakeClient(), may_send=lambda: False), [])
        self.assertEqual(len(report.queued(self.local)), 1)

    def test_dropped_after_a_week_or_when_refused_for_good(self):
        self.queue()
        report.send_queue(self.local, None, now=time.time() + report.QUEUE_KEEP_S + 5, log=self.logs.append)
        self.assertEqual(report.queued(self.local), [])
        self.assertTrue(any('older than 7 days' in line for line in self.logs))
        self.queue()
        report.send_queue(self.local, FakeClient(fail=MasterError('too_large', 'big')), errors=(MasterError,),
                          log=self.logs.append)
        self.assertEqual(report.queued(self.local), [])

    def test_a_report_being_made_is_not_in_the_queue(self):
        # run ar3 (3 Dec): two lobbies of one PC each dropped the other's game-end report while it was collected (a .zip
        # without its .json); now it is <name>.making until its .json is written
        seen = []
        real = report.collect

        def collect(sources, out_zip, meta, scrubber, **kw):
            seen.append((Path(out_zip).suffix, report.queued(self.local),
                         report.send_queue(self.local, FakeClient(), log=self.logs.append)))
            return real(sources, out_zip, meta, scrubber, **kw)
        with mock.patch.object(report, 'collect', collect):
            path = self.queue()
        self.assertEqual(seen, [('.making', [], [])])
        self.assertFalse(any('dropped' in line for line in self.logs))
        (queued_path, entry), = report.queued(self.local)
        self.assertEqual((queued_path, entry['meta']['kind']), (path, 'ended'))
        self.assertFalse(path.with_suffix(report.MAKING).exists())

    def test_a_failed_collect_leaves_nothing(self):
        with mock.patch.object(report, 'collect', side_effect=OSError('disk full')):
            with self.assertRaises(OSError):
                self.queue()
        self.assertEqual(sorted(p.name for p in report.queue_folder(self.local).iterdir()), [])

    def test_a_zip_without_its_description_waits_then_goes(self):
        folder = report.queue_folder(self.local)
        folder.mkdir(parents=True)
        orphan = folder / '20261203-171045-ended-1.zip'
        orphan.write_bytes(b'PK\x05\x06' + bytes(18))
        report.send_queue(self.local, FakeClient(), log=self.logs.append)
        self.assertTrue(orphan.exists())                                    # an older writer may be at work
        report.send_queue(self.local, FakeClient(), now=time.time() + report.MAKING_GRACE_S + 5, log=self.logs.append)
        self.assertFalse(orphan.exists())
        self.assertTrue(any('no description' in line for line in self.logs))
        making = folder / '20261203-171046-ended-1.making'
        making.write_bytes(b'')
        report.queued(self.local)
        self.assertTrue(making.exists())
        report.queued(self.local, now=time.time() + report.MAKING_STALE_S + 5)   # its process died
        self.assertFalse(making.exists())

    def test_another_process_sending_it_holds_it(self):
        path = self.queue()
        claim = path.with_suffix('.sending')
        path.rename(claim)
        self.assertEqual(report.queued(self.local), [])
        self.assertEqual(len(report.queued(self.local, now=time.time() + report.CLAIM_STALE_S + 5)), 1)   # it died

    def test_settings_default_on(self):
        # developer sending on by default again (0.27.0); host data & reporter username on unless turned off
        self.assertEqual(report.load_settings(self.local), {'auto': True, 'notice_release': '', 'last': None,
                                                            'host': True, 'report_name': True, 'save': True})
        self.assertFalse((self.local / report.SETTINGS).exists())   # nothing written without a file
        report.save_settings(self.local, {'auto': True, 'notice_release': 'r1', 'last': None})
        self.assertTrue(report.load_settings(self.local)['auto'])
        self.assertEqual(json.loads((self.local / report.SETTINGS).read_text(encoding='utf-8')),
                         {'version': report.SETTINGS_VERSION, 'send': True, 'notice_release': 'r1', 'last': None,
                          'host': True, 'report_name': True, 'save': True})
        report.save_settings(self.local, {'auto': True, 'notice_release': 'r1', 'last': None, 'host': False,
                                          'report_name': False})
        self.assertFalse(report.load_settings(self.local)['host'])
        self.assertFalse(report.load_settings(self.local)['report_name'])
        report.save_settings(self.local, {'auto': False, 'notice_release': 'r1', 'last': None})
        self.assertFalse(report.load_settings(self.local)['auto'])   # an off at the new version is kept
        self.assertFalse(report.load_settings(self.local)['auto'])   # and stays so at every later start

    def test_settings_an_older_file_is_on_once_and_written_at_the_new_version(self):
        # 0.26.5.x wrote 'send': false at every save (its default as well as a click): on for everyone at the update
        old = {'send': False, 'notice_release': 'x', 'last': {'code': 'R-AB01'}, 'host': False}
        (self.local / report.SETTINGS).write_text(json.dumps(old), encoding='utf-8')
        settings = report.load_settings(self.local)
        self.assertTrue(settings['auto'])
        self.assertTrue(settings['report_name'])
        self.assertEqual((settings['notice_release'], settings['last'], settings['host'], settings['save']),
                         ('x', {'code': 'R-AB01'}, False, True))
        self.assertEqual(json.loads((self.local / report.SETTINGS).read_text(encoding='utf-8')),
                         {'version': report.SETTINGS_VERSION, 'send': True, 'notice_release': 'x',
                          'last': {'code': 'R-AB01'}, 'host': False, 'report_name': True, 'save': True})
        # releases before 0.26.5.1 wrote 'auto': true: on, and the old key is dropped
        (self.local / report.SETTINGS).write_text(json.dumps({'auto': True, 'notice_release': 'x', 'last': None}),
                                                  encoding='utf-8')
        self.assertTrue(report.load_settings(self.local)['auto'])
        self.assertNotIn('auto', json.loads((self.local / report.SETTINGS).read_text(encoding='utf-8')))
        for version in (1, True, '2', None):   # below the new version, or no number: an older file
            (self.local / report.SETTINGS).write_text(json.dumps({'version': version, 'send': False}), encoding='utf-8')
            self.assertTrue(report.load_settings(self.local)['auto'], version)
        (self.local / report.SETTINGS).write_text(json.dumps({'version': report.SETTINGS_VERSION, 'send': 'yes'}),
                                                  encoding='utf-8')
        self.assertFalse(report.load_settings(self.local)['auto'])   # at the new version only true itself is on

    def test_settings_a_rig_launcher_writes_the_players_value(self):
        # X4MP_AUTO_REPORTS=0 turns 'auto' off in memory only (netplay start_auto_reports): saved_auto goes to the file
        report.save_settings(self.local, {'auto': False, 'saved_auto': True, 'notice_release': 'r1', 'last': None})
        self.assertTrue(report.load_settings(self.local)['auto'])
        report.save_settings(self.local, {'auto': False, 'saved_auto': False})
        self.assertFalse(report.load_settings(self.local)['auto'])

    def test_collect_preserves_usernames_when_enabled_and_scrubs_secrets_and_paths(self):
        write(self.local / 'helper.log',
              'helper: identity steam=SteamPilot name=PilotOne\n'
              'kit C:\\Users\\alice\\AppData\\Local\\X4 Online lan 192.168.1.42 token=' + 'a' * 32 + '\n')
        write(self.local / 'runs' / '20261201-120000-lobby1' / 'launcher.log',
              'netplay: identity steam=SteamPilot name=PilotOne slot=1\n'
              'the first save was not made: X4 ended itself, exit code 0; its log ends with: [=ERROR=] 5.13 no file '
              '"C:\\Users\\alice\\Documents\\Egosoft\\X4\\save" beside 192.168.1.42 token=' + 'b' * 32 + '\n')
        write(self.local / 'runs' / '20261201-120000-lobby1' / 'client1' / 'engine-output.log',
              '[=ERROR=] NATIVE_GATE CHAT tick=5 slot=1 name=PilotOne text=secret%20chat\n')
        # keep_usernames=True (default REPORTNAME=ON): preserves Steam/player usernames in logs, summary.json, report.json
        scrubber_on = report.Scrubber(user_names=['alice'], home='C:\\Users\\alice',
                                      players={'PilotOne': 1, 'SteamPilot': 1}, names=False, keep_usernames=True)
        out_on = self.local / 'out_on.zip'
        report.collect(report.Sources(local=self.local, runs=self.local / 'runs'), out_on,
                       {'release': 'r1', 'game': 'g1', 'slot': 1, 'kind': 'desync',
                        'player': 'PilotOne', 'steam_user': 'SteamPilot'}, scrubber_on)
        with zipfile.ZipFile(out_on) as z:
            hlog = z.read('helper.log').decode('utf-8')
            self.assertIn('steam=SteamPilot name=PilotOne', hlog)
            self.assertIn('%USERPROFILE%\\AppData\\Local\\X4 Online', hlog)
            self.assertNotIn('alice', hlog)
            self.assertNotIn('192.168.1.42', hlog)
            self.assertIn('lan-1', hlog)
            self.assertIn('token=<token>', hlog)
            llog = z.read('runs/20261201-120000-lobby1/launcher.log').decode('utf-8')
            self.assertIn('steam=SteamPilot name=PilotOne slot=1', llog)
            # a row of X4's own log in the launcher's (session.capture_why) is cleaned like every other
            self.assertIn('its log ends with: [=ERROR=] 5.13 no file "%USERPROFILE%\\Documents\\Egosoft', llog)
            for leak in ('alice', '192.168.1.42', 'b' * 32):
                self.assertNotIn(leak, llog)
            x4log = z.read('runs/20261201-120000-lobby1/client1/engine-output.log').decode('utf-8')
            self.assertIn('name=PilotOne text=-', x4log)
            self.assertNotIn('secret', x4log)
            about = json.loads(z.read('report.json'))
            self.assertEqual(about['player'], 'PilotOne')
            self.assertEqual(about['steam_user'], 'SteamPilot')
            summary = json.loads(z.read('summary.json'))
            self.assertEqual(summary['player'], 'PilotOne')
            self.assertEqual(summary['steam_user'], 'SteamPilot')

        # keep_usernames=False (REPORTNAME=OFF): scrubs Steam/player usernames in logs and omits from metadata
        scrubber_off = report.Scrubber(user_names=['alice'], home='C:\\Users\\alice',
                                       players={'PilotOne': 1, 'SteamPilot': 1}, names=False, keep_usernames=False)
        out_off = self.local / 'out_off.zip'
        report.collect(report.Sources(local=self.local, runs=self.local / 'runs'), out_off,
                       {'release': 'r1', 'game': 'g1', 'slot': 1, 'kind': 'desync'}, scrubber_off)
        with zipfile.ZipFile(out_off) as z:
            hlog = z.read('helper.log').decode('utf-8')
            self.assertNotIn('SteamPilot', hlog)
            self.assertNotIn('PilotOne', hlog)
            self.assertIn('slot-1', hlog)
            about = json.loads(z.read('report.json'))
            self.assertNotIn('player', about)
            self.assertNotIn('steam_user', about)
            summary = json.loads(z.read('summary.json'))
            self.assertNotIn('player', summary)
            self.assertNotIn('steam_user', summary)

    def test_what_a_game_end_was(self):
        run = self.local / 'runs' / '20261201-120000-lobby1'
        self.assertEqual(report.game_end_kind({'outcome': 'played'}, run), 'crash')   # its client wrote a crash note
        note = run / 'client1' / 'x4lan-crash.txt'
        note.write_text('[X4LAN] NATIVE_GATE CRASH tick=12636 code=c0000005 at=X4.exe+719f77\r\n', encoding='utf-8')
        self.assertEqual(report.game_end_kind({'outcome': 'played', 'exited': {'client1': 0}}, run), 'crash')   # a CRASH line
        handled = ('[X4LAN] NATIVE_GATE CRASH_FIRST_CHANCE_GATE tick=12636 code=c0000005 at=x4lan_gate_64.dll+41d5fc\r\n'
                   '[X4LAN] NATIVE_GATE CRASH_FIRST_CHANCE_GATE tick=12636 code=c0000005 at=x4lan_gate_64.dll+41d5fc\r\n')
        note.write_text(handled, encoding='utf-8')
        # first-chance lines only (handled), X4 ended with 0: the game simply ended
        self.assertEqual(report.game_end_kind({'outcome': 'played', 'exited': {'client1': 0}}, run), 'ended')
        self.assertEqual(report.game_end_kind({'outcome': 'played', 'exited': {'client1': 0}, 'first_desync': 12}, run), 'desync')
        # the step watch's lines (a frame X4 held 2 s or longer; its stacks may name Lua) beside an exit of 0: no crash either
        note.write_text(handled+'[X4LAN] NATIVE_GATE STEP_HANG tick=8161 ms=2010 sample=1 at=2026-12-04T11:32:05.123Z where=frame '
                        'main=ntdll.dll+9d4f4>9ecbd7 frame=lua51_64.dll+4c3b0\r\n[X4LAN] NATIVE_GATE STEP_HANG_END tick=8161 ms=2260 '
                        'samples=1 at=2026-12-04T11:32:05.373Z ended=gate\r\n', encoding='utf-8')
        self.assertEqual(report.game_end_kind({'outcome': 'played', 'exited': {'client1': 0}}, run), 'ended')
        # what the gate did at the quit's world teardown, beside an exit of 0: no crash; with an exception exit: a crash
        note.write_text(handled+'[X4LAN] NATIVE_GATE EXIT_NOTE what=pass_given tick=1552 gives=1 waited_ms=31 stride=2 result=0\r\n'
                        '[X4LAN] NATIVE_GATE EXIT_NOTE what=player_gone tick=1552 site=727533 objects=3 skipped=1 thread=4242\r\n',
                        encoding='utf-8')
        self.assertEqual(report.game_end_kind({'outcome': 'played', 'exited': {'client1': 0}}, run), 'ended')
        self.assertEqual(report.game_end_kind({'outcome': 'played', 'exited': {'client1': 3221225477}}, run), 'crash')
        # the gate's filter put back at the session's UI reload (every session has this line), beside an exit of 0: no crash
        note.write_text('[X4LAN] NATIVE_GATE CRASH_FILTER tick=0 replaced_by=x4 teardown=0\r\n' + handled, encoding='utf-8')
        self.assertEqual(report.game_end_kind({'outcome': 'played', 'exited': {'client1': 0}}, run), 'ended')
        note.write_text(handled, encoding='utf-8')
        # the same lines with an exception exit (or none known) are a crash
        self.assertEqual(report.game_end_kind({'outcome': 'played', 'exited': {'client1': 3221225477}}, run), 'crash')
        self.assertEqual(report.game_end_kind({'outcome': 'played'}, run), 'crash')
        # a server's STOP or FRESH START: saved for a restart, then its X4 is closed and nobody goes on from here: no crash
        stop = {'outcome': 'played', 'ended': 'restart after a desync', 'session_ended': {}, 'exited': {}}
        self.assertEqual(report.game_end_kind(stop, run), 'ended')
        self.assertEqual(report.game_end_kind(stop | {'exited': {'client1': 3221225477}}, run), 'crash')
        note.write_text('[X4LAN] NATIVE_GATE CRASH_FIRST_CHANCE_OUTSIDE tick=8982 code=c0000005 at=lua51_64.dll+4c3b0\r\n', encoding='utf-8')
        self.assertEqual(report.game_end_kind({'outcome': 'played', 'exited': {'client1': 3221225477}}, run), 'crash')
        note.unlink()
        self.assertEqual(report.game_end_kind({'outcome': 'played', 'first_desync': 12}, run), 'desync')
        self.assertEqual(report.game_end_kind({'outcome': 'played', 'stopped': {'client1': 104}}, run), 'stop')
        self.assertEqual(report.game_end_kind({'outcome': 'played', 'stopped': {'client1': 'left'}}, run), 'ended')
        # a host who quits X4 by its menu: the gate stops with 6 (window closed) and X4 ends with 0; a fault stays one
        quits = {'outcome': 'played', 'stopped': {'client1': 6}, 'session_ended': {'client1': 'stop'}, 'exited': {'client1': 0}}
        self.assertEqual(report.game_end_kind(quits, run), 'ended')
        self.assertEqual(report.game_end_kind(dict(quits, stopped={'client1': 6, 'client2': 104}), run), 'stop')
        self.assertEqual(report.game_end_kind(dict(quits, first_desync=12), run), 'desync')
        self.assertEqual(report.game_end_kind(dict(quits, outcome='failed'), run), 'error')
        self.assertEqual(report.game_end_kind({'outcome': 'failed'}, run), 'error')

    def test_normal_ends_with_teardown_samples_or_a_closed_x4_are_no_crash(self):
        """8 Dec, hlm1 through the real master: the host quit with 0 after the host-left save, its crash note held
        TEARDOWN_SAMPLE lines (the step watch's stacks while X4 tore its world down) beside EXIT_NOTE lines; the joiner's
        session ended on its page (host_left) and its launcher closed its X4, so no exit was known. Both ends were
        reported as crashes."""
        run = self.local / 'runs' / '20261208-003611-lobby1'
        host = run / 'client1' / 'x4lan-crash.txt'
        host.parent.mkdir(parents=True, exist_ok=True)
        host.write_text('[X4LAN] NATIVE_GATE CRASH_FILTER tick=0 replaced_by=x4 teardown=0\r\n'
                        '[X4LAN] NATIVE_GATE EXIT_NOTE what=left tick=3045 state=3 world=whole\r\n'
                        '[X4LAN] NATIVE_GATE TEARDOWN_SAMPLE n=1 ms=0 at=2026-12-08T05:41:35.142Z flag=1 active=0 '
                        'main=KERNELBASE.dll+c1be3>12ae89b>12adb28 frame=fef4ed>b34b6e>b2f402\r\n'
                        '[X4LAN] NATIVE_GATE EXIT_NOTE what=player_gone tick=3045 site=727533 objects=3 skipped=1 thread=4242\r\n'
                        '[X4LAN] NATIVE_GATE TEARDOWN_SAMPLE n=2 ms=250 at=2026-12-08T05:41:35.392Z flag=1 active=0 '
                        'main=ntdll.dll+9d4f4>12ae89b frame=fef4ed\r\n'
                        '[X4LAN] NATIVE_GATE EXIT_NOTE what=process_exit tick=3045\r\n', encoding='utf-8')
        self.assertEqual(report.game_end_kind({'outcome': 'played', 'exited': {'client1': 0}}, run), 'ended')
        # the same samples beside an exception exit: a crash
        self.assertEqual(report.game_end_kind({'outcome': 'played', 'exited': {'client1': 3221225477}}, run), 'crash')
        # a line of another kind beside them: a crash
        host.write_text(host.read_text(encoding='utf-8') + '[X4LAN] NATIVE_GATE CRASH tick=3045 code=c0000005\r\n',
                        encoding='utf-8')
        self.assertEqual(report.game_end_kind({'outcome': 'played', 'exited': {'client1': 0}}, run), 'crash')
        run = self.local / 'runs' / '20261208-003750-lobby2'
        joiner = run / 'client2' / 'x4lan-crash.txt'
        joiner.parent.mkdir(parents=True, exist_ok=True)
        joiner.write_text('[X4LAN] NATIVE_GATE CRASH_FILTER tick=0 replaced_by=x4 teardown=0\r\n'
                          '[X4LAN] NATIVE_GATE STEP_HANG tick=3162 ms=2102 sample=1 at=2026-12-08T05:41:39.582Z where=gate '
                          'loading=0 teardown=0 held=3\r\n'
                          '[X4LAN] NATIVE_GATE STEP_HANG_END tick=3162 ms=2900 samples=1 at=2026-12-08T05:41:40.679Z '
                          'ended=stopped\r\n', encoding='utf-8')
        ended = {'outcome': 'played', 'session_ended': {'client2': 'host_left'}, 'stopped': {'client2': 'host_left'},
                 'exited': {}}
        self.assertNotEqual(report.game_end_kind(ended, run), 'crash')
        self.assertFalse(report.crash_noted(ended, run))
        # no exit known and no session end on its page: X4 went away by itself, a crash
        self.assertTrue(report.crash_noted({'outcome': 'played', 'exited': {}}, run))
        # its session ended, but X4 then ended with an exception: a crash
        self.assertTrue(report.crash_noted(dict(ended, exited={'client2': 3221225477}), run))

    def test_a_resync_pressed_in_step_is_no_desync(self):
        # 25 Dec 2026, the first report of 0.29.3: the host pressed Resync in a game that was in step (RESYNC_PRESSED
        # insync=true), and both players' automatic reports were of the kind 'desync'
        run = self.local / 'runs' / '20261208-003750-lobby2'
        pressed = {'outcome': 'played', 'exited': {'client1': 1}, 'session_ended': {'client1': 'rejoin'},
                   'rejoin': {'role': 'host', 'desync': None, 'manual': True, 'restart': False}}
        guest = {'outcome': 'played', 'exited': {'client1': 1},
                 'rejoin': {'role': 'join', 'desync': None, 'manual': False, 'restart': False}}
        for result in (pressed, guest):
            self.assertEqual(report.game_end_kind(result, run), 'ended')
            self.assertEqual(report.outside_end_why(result, run), {})   # its launcher closed X4, nobody from outside
            # an unlike step known to any of them: a desync, whoever knew it
            self.assertEqual(report.game_end_kind(result, run, 4711), 'desync')
            self.assertEqual(report.game_end_kind(dict(result, first_desync=1), run), 'desync')
            self.assertEqual(report.game_end_kind(dict(result, first_digest_mismatch=1), run), 'desync')
            self.assertEqual(report.game_end_kind(dict(result, rejoin=dict(result['rejoin'], desync=1800)), run), 'desync')
            self.assertEqual(report.game_end_kind(dict(result, rejoin=dict(result['rejoin'], desync=0)), run), 'desync')
        # an older result, without that word
        self.assertEqual(report.game_end_kind({'outcome': 'played', 'rejoin': {'role': 'host', 'save': 'x'}}, run), 'desync')

    def test_teardown_samples_keep_the_actual_game_end(self):
        run = self.local / 'runs' / '20261201-120000-lobby1'
        note = run / 'client1' / 'x4lan-crash.txt'
        rows = ('[X4LAN] NATIVE_GATE TEARDOWN_SAMPLE n=27 ms=6750 flag=0 active=0 main=x4 frame=x4\r\n'
                '[X4LAN] NATIVE_GATE EXIT_NOTE what=process_exit exit_code=0 teardown=1 filter=none\r\n')
        note.write_text(rows, encoding='utf-8')
        result = {'outcome': 'played', 'exited': {'client1': 0}}
        self.assertEqual(report.game_end_kind(result, run), 'ended')
        self.assertEqual(report.game_end_kind(dict(result, first_desync=1), run), 'desync')
        self.assertEqual(report.game_end_kind(dict(result, stopped={'client1': 164}), run), 'stop')
        self.assertEqual(report.game_end_kind({'exited': {'client1': 574}}, run), 'crash')
        self.assertEqual(report.game_end_kind({}, run), 'crash')
        note.write_text(rows + '[X4LAN] NATIVE_GATE CRASH code=c0000005\r\n', encoding='utf-8')
        self.assertEqual(report.game_end_kind(result, run), 'crash')

    def test_sl_guard_and_event_queue_offthread_notes_are_no_crash(self):
        run = self.local / 'runs' / '20261220-114000-lobby1'
        note = run / 'client1' / 'x4lan-crash.txt'
        note.parent.mkdir(parents=True, exist_ok=True)
        rows = ('[X4LAN] NATIVE_GATE CRASH_FILTER tick=0 replaced_by=x4 teardown=0\r\n'
                '[X4LAN] NATIVE_GATE SL_GUARD what=kept tick=2052 kept=1 adopted=0 rearmed=0\r\n'
                '[X4LAN] NATIVE_GATE EVENT_QUEUE_OFFTHREAD count=1 tid=1234\r\n')
        note.write_text(rows, encoding='utf-8')
        result = {'outcome': 'played', 'exited': {'client1': 0}}
        self.assertFalse(report.crash_noted(result, run))
        self.assertEqual(report.game_end_kind(result, run), 'ended')
        self.assertEqual(report.game_end_kind({'outcome': 'played', 'exited': {'client1': 3221225477}}, run), 'crash')

    def test_a_diagnostic_of_any_name_is_no_crash(self):
        """24 Dec: 45 of 54 'crashes' in the players' reports were X4 ending with 0 beside the leak scan's rows; a late
        join's rows and the next diagnostic somebody writes must not do it again."""
        run = self.local / 'runs' / '20261224-090000-lobby1'
        note = run / 'client2' / 'x4lan-crash.txt'
        note.parent.mkdir(parents=True)
        rows = ('[X4LAN] NATIVE_GATE LEAK_SCAN_EVENT tick=25459 slot=1 scope=0 class=2ba9aa0 leak=0 forwarded=0\r\n'
                '[X4LAN] NATIVE_GATE LEAK_SCAN_TRY tick=25460 slot=1 no_ship\r\n'
                '[X4LAN] NATIVE_GATE JOIN_SHAPE tick=900 id=12\r\n'
                '[X4LAN] NATIVE_GATE BULLET_UNTESTED tick=901\r\n'
                '[X4LAN] NATIVE_GATE A_ROW_OF_TOMORROW tick=902 crash=0\r\n')
        note.write_text(rows, encoding='utf-8')
        result = {'outcome': 'played', 'exited': {'client2': 0}}
        self.assertEqual(report.game_end_kind(result, run), 'ended')
        # what the game's end was is told now: the player's PC was dropped, or the PCs disagreed
        self.assertEqual(report.game_end_kind(dict(result, stopped={'client2': 193}), run), 'stop')
        self.assertEqual(report.game_end_kind(dict(result, first_desync=7), run), 'desync')
        # a real one beside the same rows stays a crash: by X4's exit, or by the fault's own row
        self.assertEqual(report.game_end_kind({'outcome': 'played', 'exited': {'client2': 3221225477}}, run), 'crash')
        note.write_text(rows + '[X4LAN] NATIVE_GATE CRASH tick=903 code=c0000005 at=X4.exe+12\r\n', encoding='utf-8')
        self.assertEqual(report.game_end_kind(result, run), 'crash')

    def test_an_end_from_outside_is_no_crash(self):
        # 18 Dec (reports I, N, Q, W, AI, D): the host's X4 ended by End task / taskkill /F right after his save: exit
        # code 1, the note with its quit's rows but no exit row and no crash row: the game ended, with the why line
        run = self.local / 'runs' / '20261218-120000-lobby1'
        note = run / 'client1' / 'x4lan-crash.txt'
        note.parent.mkdir(parents=True)
        rows = ('[X4LAN] NATIVE_GATE CRASH_FILTER tick=0 replaced_by=x4 teardown=0\r\n'
                '[X4LAN] NATIVE_GATE EXIT_NOTE what=left tick=2505 state=3 world=whole\r\n'
                '[X4LAN] NATIVE_GATE TEARDOWN_SAMPLE n=1 ms=0 flag=1 active=0 main=x4 frame=x4\r\n')
        note.write_text(rows, encoding='utf-8')
        result = {'outcome': 'played', 'exited': {'client1': 1}}
        self.assertFalse(report.crash_noted(result, run))
        self.assertEqual(report.game_end_kind(result, run), 'ended')
        why = report.outside_end_why(result, run)
        self.assertEqual(list(why), ['client1'])
        self.assertIn('ended from outside', why['client1'])
        self.assertEqual(report.outside_end_why(dict(result, exit_why={'client1': 'the row'}), run), {'client1': 'the row'})
        self.assertEqual(report.game_end_kind(dict(result, first_desync=5), run), 'desync')   # a desync stays one
        # code 9 (this launcher's end of a stalled X4) and other codes stay crashes
        for code in (9, 3221225477, 2):
            self.assertEqual(report.game_end_kind({'exited': {'client1': code}}, run), 'crash', code)
            self.assertEqual(report.outside_end_why({'exited': {'client1': code}}, run), {})
        # code 1 with X4's own exit row (it ended itself with 1) or with a crash row: a crash
        note.write_text(rows + '[X4LAN] NATIVE_GATE EXIT_NOTE what=process_exit exit_code=1 teardown=1 filter=none\r\n',
                        encoding='utf-8')
        self.assertEqual(report.game_end_kind(result, run), 'crash')
        note.write_text(rows + '[X4LAN] NATIVE_GATE CRASH code=c0000005 at=X4.exe+12\r\n', encoding='utf-8')
        self.assertEqual(report.game_end_kind(result, run), 'crash')
        self.assertEqual(report.outside_end_why(result, run), {})
        self.assertEqual(report.outside_end_why(result, None), {})
        # code 1 after a fault whose crash reporter hung (24 Dec): a crash
        note.write_text(rows + '[X4LAN] NATIVE_GATE CRASH_FIRST_CHANCE tick=9 code=c0000005 at=8aaa3b access=0\r\n'
                        '[X4LAN] NATIVE_GATE STEP_HANG tick=9 ms=4161 sample=2 main=ntdll.dll+1>crashrpt.dll+1be3\r\n',
                        encoding='utf-8')
        self.assertEqual(report.game_end_kind(result, run), 'crash')
        self.assertEqual(report.outside_end_why(result, run), {})
        # the same with the reporter in the frame's thread, whatever code X4 ended with (25 Dec)
        note.write_text(rows + '[X4LAN] NATIVE_GATE CRASH_FIRST_CHANCE tick=9 code=c0000005 at=3dbb36 access=0\r\n'
                        '[X4LAN] NATIVE_GATE STEP_HANG tick=9 ms=4161 sample=2 main=ntdll.dll+1 frame=crashrpt.dll+1be3\r\n',
                        encoding='utf-8')
        for code in (1, 5, 0):
            self.assertEqual(report.game_end_kind({'exited': {'client1': code}}, run), 'crash', code)
            self.assertEqual(report.outside_end_why({'exited': {'client1': code}}, run), {})

    def test_the_game_of_a_report_is_remembered(self):
        report.remember_game(self.local, 'abcdef0123456789', 2, 3, 'join')
        self.assertEqual(report.recent_game(self.local)['slot'], 2)
        self.assertIsNone(report.recent_game(self.local, now=time.time() + report.LAST_GAME_S + 5))


if __name__ == '__main__':
    unittest.main()
