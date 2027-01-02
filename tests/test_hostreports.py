"""Players' logs to the host (hostreports.py, docs/NETPLAY.md "Players' logs on the host's PC"): every player's record
of a desync, of its own game's stop and of the game's end reaches the host's launcher through its TCP lobby
(netlan.GameHost) and is kept next to the host's own; a hostile upload is refused; the switch off sends nothing; what
leaves a PC has no user name. Three launchers' flows in one process (fake backends, made-up logs), the host's lobby on
a loopback port; no X4, no master."""
import io
import json
import lzma
import os
import socket
import sys
import threading
import time
import unittest
import zipfile
from pathlib import Path
from unittest import mock

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / 'src'))
sys.path.insert(0, str(ROOT / 'tests'))
from lockstep.launcher import hostreports, netlan, netplay, report  # noqa: E402
from test_report import make_local, write  # noqa: E402
from test_report_desync import write_census  # noqa: E402
from test_report_flow import GAME, RELEASE, SYNC_OUT, DesyncBackend, FlowCase, wait_for  # noqa: E402

TOKEN = 'c0ffee' + '0' * 26
ARM = 1765400000


def free_port():
    """A port free for the host's TCP lobby on loopback."""
    for _ in range(50):
        with socket.socket() as probe:
            probe.bind(('127.0.0.1', 0))
            port = probe.getsockname()[1]
        try:
            with socket.socket() as again:
                again.bind(('0.0.0.0', port))
            return port
        except OSError:
            continue
    raise OSError('no free port')


class PlayerBackend(DesyncBackend):
    def __init__(self, local, slot, name):
        super().__init__(local, slot)
        self.name = name

    def chat_name(self):
        return self.name


def record_zip(path, members):
    Path(path).parent.mkdir(parents=True, exist_ok=True)
    with zipfile.ZipFile(path, 'w') as archive:
        for name, text in members.items():
            archive.writestr(name, text)
    return Path(path)


def members(path):
    with zipfile.ZipFile(path) as archive:
        return archive.namelist()


class Lobby:
    """The host's lobby polled in a thread, as nethost's loop does."""

    def __init__(self, inbox, log):
        self.port = free_port()
        allow = netlan.AllowList(Path(inbox.local) / 'allow.txt')
        self.host = netlan.GameHost(self.port, 3, RELEASE, 'kit', allow, log, bind='127.0.0.1', public=True)
        self.host.inbox = inbox
        self.stop = threading.Event()
        self.thread = threading.Thread(target=self.run, daemon=True)
        self.thread.start()

    def run(self):
        while not self.stop.is_set():
            try:
                self.host.poll()
            except OSError:
                return
            time.sleep(0.01)

    def close(self):
        self.stop.set()
        self.thread.join(2)
        self.host.close()


class HostRecordsCase(FlowCase):

    def setUp(self):
        super().setUp()
        os.environ[netplay.AUTO_REPORTS_VARIABLE] = '0'   # a rig's word: no automatic report to the developers, only the host gets records
        mock.patch.object(netplay.Flow, 'HOST_SETTLE_S', 0.05).start()
        mock.patch.object(netplay.Flow, 'HOST_SEND_POLL_S', 0.05).start()
        mock.patch.object(hostreports, 'RATE_PROBLEM', 64 << 20).start()
        mock.patch.object(hostreports, 'RATE_END', 64 << 20).start()
        mock.patch.object(hostreports, 'RETRY_S', (0.05,)).start()

    def player(self, slot, name, port=None, host=False):
        local = make_local(self.root / f'pc{slot}', runs=0)
        backend = PlayerBackend(local, slot, name)
        flow = self.flow(backend)
        flow.game_seen(GAME, slot, 3, 'host' if host else 'join')
        if host:
            flow.session_info['rejoin'] = {'role': 'host', 'game_id': GAME}
        else:
            flow.session_info['rejoin'] = {'role': 'join', 'game_id': GAME, 'address': '127.0.0.1', 'tcp_port': port}
        start = netplay.SessionStart(slot=slot, clients=3, relay_host='127.0.0.1', port=port or 0, token=TOKEN,
                                     arm_at=ARM, overlay=Path('.'), snapshot=Path('.'), mode='direct')
        flow.begin_session(start)
        flow.session_running(run_dir=backend.run, tick=lambda: 5002)
        backend.census(1800, 0)
        backend.census(3600, 1)
        return flow, backend

    def game(self):
        """The host (slot 1, its lobby open) and two players of a direct game."""
        host, host_backend = self.player(1, 'Silver', host=True)
        self.lobby = Lobby(host.host_inbox, self.logs.append)
        self.addCleanup(self.lobby.close)
        two, b2 = self.player(2, 'Bravo2Wing', self.lobby.port)
        three, b3 = self.player(3, 'Mara', self.lobby.port)
        return (host, host_backend), (two, b2), (three, b3)

    def events(self, backend):
        folder = backend.run / 'reports'
        return {path.name: sorted(item.name for item in path.glob('*.zip')) for path in folder.iterdir()
                if path.is_dir() and not path.name.startswith('.')} if folder.is_dir() else {}


class ThreePlayers(HostRecordsCase):
    def test_a_desync_every_players_record_in_one_folder_on_the_host(self):
        (host, hb), (two, b2), (three, b3) = self.game()
        for flow, slot in ((host, 1), (two, 2), (three, 3)):
            flow.client_line(slot, SYNC_OUT)
        self.assertTrue(wait_for(lambda: sum(len(files) for files in self.events(hb).values()) == 3), self.logs[-12:])
        events = self.events(hb)
        self.assertEqual(len(events), 1, events)
        name, files = next(iter(events.items()))
        self.assertTrue(name.endswith('-desync-step5000'), name)
        self.assertEqual(files, ['slot1-Silver.zip', 'slot2-Bravo2Wing.zip', 'slot3-Mara.zip'])
        three_zip = hb.run / 'reports' / name / 'slot3-Mara.zip'
        inside = members(three_zip)
        self.assertIn('live/client3/x4lan-census-t3600.txt', inside)       # the census records around the step
        self.assertIn('live/client3/engine-output.log', inside)           # the X4 log's rows around it
        self.assertFalse([item for item in inside if item.endswith('chat.log')])   # never the chat
        with zipfile.ZipFile(three_zip) as archive:
            about = json.loads(archive.read('report.json'))
        self.assertEqual((about['slot'], about['kind'], about['desync_tick'], about['to']), (3, 'desync', 5000, 'host'))
        # the host's page lists what arrived (not its own); the Inbox moves a zip into the folder BEFORE its arrival
        # callback fills the page's list, so the list is waited for too (under load it lagged: 0 rows, 17 Dec)
        self.assertTrue(wait_for(lambda: len(self.fields(host).get('host_reports', {}).get('rows', [])) == 2),
                        self.fields(host).get('host_reports'))
        rows = self.fields(host)['host_reports']['rows']
        self.assertEqual(len(rows), 2)
        self.assertEqual(sorted(row.split(',')[0] for row in rows), ['From Bravo2Wing: desync at step 5', 'From Mara: desync at step 5'])
        self.assertEqual(self.fields(host)['host_reports']['folder'], str(hb.run / 'reports'))
        self.assertTrue(wait_for(lambda: not list(two.host_outbox.folder.glob('*.zip'))))   # sent, gone from the outbox
        # Send report on the host: everyone's records go along to the developers
        host.request('REPORT|0|desync|')
        self.assertTrue(wait_for(lambda: self.master.more))
        files = self.master.more[-1]['files']
        self.assertTrue([item for item in files if item.startswith('players/') and item.endswith('slot2-Bravo2Wing.zip')],
                        files)

    def test_a_stopped_players_record_arrives_while_the_game_goes_on(self):
        (host, hb), (two, b2), (_three, _b3) = self.game()
        two.end_session({'outcome': 'played', 'stopped': {'client2': 161}})
        b2.game_ended()
        two.game_over({'outcome': 'played', 'stopped': {'client2': 161}}, b2.run)
        self.assertTrue(wait_for(lambda: any('-stop-player2' in name for name in self.events(hb))), self.logs[-12:])
        name = next(name for name in self.events(hb) if '-stop-player2' in name)
        record = hb.run / 'reports' / name / 'slot2-Bravo2Wing.zip'
        inside = members(record)
        self.assertIn('runs/20261203-130000-lobby2/launcher.log', inside)
        rows = [item for item in inside if item.endswith('.rows.log.xz')]
        self.assertTrue(rows, inside)                                     # the X4 log's gate rows
        with zipfile.ZipFile(record) as archive:
            text = lzma.decompress(archive.read(rows[0])).decode('utf-8')
        self.assertIn('NATIVE_GATE ARMED', text)
        self.assertNotIn('boot row', text)                                # only the gate's rows
        self.assertFalse(host.session_over.is_set())                       # the host's game went on
        self.assertTrue(wait_for(lambda: self.fields(host).get('host_reports', {}).get('rows')))   # the page's list
        self.assertIn('its game stopped', self.fields(host)['host_reports']['rows'][-1])

    def test_the_game_end_record_waits_until_the_player_plays_no_more(self):
        (host, hb), (_two, _b2), (three, b3) = self.game()
        b3.busy = True   # another game already runs on that PC
        three.end_session({'outcome': 'played'})
        b3.game_ended()
        three.game_over({'outcome': 'played'}, b3.run)
        self.assertTrue(wait_for(lambda: list(three.host_outbox.folder.glob('*.zip'))))
        time.sleep(0.3)
        self.assertFalse([name for name in self.events(hb) if name.endswith('-end')])
        b3.busy = False
        three.host_wake.set()
        self.assertTrue(wait_for(lambda: [name for name in self.events(hb) if name.endswith('-end')]), self.logs[-12:])

    def test_switched_off_nothing_is_made_or_sent(self):
        (host, hb), (two, _b2), (three, _b3) = self.game()
        two.request('HOSTREPORT|0')
        self.assertEqual(self.fields(two)['report_host']['on'], False)
        self.assertEqual(report.load_settings(two.report_folder())['host'], False)
        two.client_line(2, SYNC_OUT)
        three.client_line(3, SYNC_OUT)
        self.assertTrue(wait_for(lambda: any('slot3-Mara.zip' in files for files in self.events(hb).values())))
        time.sleep(0.3)
        self.assertFalse([files for files in self.events(hb).values() if any('slot2' in item for item in files)])
        self.assertFalse(two.host_outbox.folder.is_dir() and list(two.host_outbox.folder.glob('*.zip')))

    def test_on_by_default_with_its_line(self):
        local = make_local(self.root / 'fresh', runs=0)
        flow = self.flow(PlayerBackend(local, 2, 'Mara'))
        self.assertEqual(self.fields(flow)['report_host'], {'on': True, 'text': hostreports.HOST_LINE})
        self.assertIn('your game\'s logs', hostreports.HOST_LINE)

    def test_no_user_name_leaves_the_pc(self):
        env = {'USERNAME': 'Bravo2', 'USERPROFILE': 'C:\\Users\\Bravo2', 'COMPUTERNAME': 'BRAVO2-PC'}
        with mock.patch.dict(os.environ, env):
            (host, hb), (two, b2), (_three, _b3) = self.game()
            with open(b2.log, 'a', encoding='utf-8') as out:
                out.write('[=ERROR=] [X4LAN] NATIVE_GATE STOP reason=161 path=C:\\Users\\Bravo2\\Documents\\x4 pc=BRAVO2-PC\n')
            write(b2.run / 'launcher.log', 'lobby: C:\\Users\\Bravo2\\AppData\\Local\\X4 Online on BRAVO2-PC\n')
            two.client_line(2, SYNC_OUT)
            self.assertTrue(wait_for(lambda: any('slot2-Bravo2Wing.zip' in f for f in self.events(hb).values())))
        name = next(name for name, files in self.events(hb).items() if 'slot2-Bravo2Wing.zip' in files)
        with zipfile.ZipFile(hb.run / 'reports' / name / 'slot2-Bravo2Wing.zip') as archive:
            for item in archive.namelist():
                data = archive.read(item)
                self.assertNotIn(b'Bravo2\\', data, item)
                self.assertNotIn(b'BRAVO2-PC', data, item)
                self.assertNotRegex(data.decode('utf-8', 'replace'), r'(?i)(?<![A-Za-z])bravo2(?![A-Za-z])', item)


class Reader(HostRecordsCase):
    """tools/dev/host_reports.py on what arrived: the planted object of a desync is named, the stop rows, the speed."""

    def test_the_reader_names_the_planted_object_and_the_stop(self):
        sys.path.insert(0, str(ROOT / 'tools' / 'dev'))
        import host_reports
        (host, hb), (two, b2), (three, b3) = self.game()
        # player 3's ship moved otherwise at the capture of step 3600: the planted split (its motion root differs)
        write_census(b3.profile, 1, 3600, [(0x72b, 0x729, ('1', '2', '9', '4'))],
                     state_roots=('a' * 64, 'b' * 64, 'e' * 64, 'd' * 64))
        with open(b2.log, 'a', encoding='utf-8') as out:
            out.write('[=ERROR=] [X4LAN] NATIVE_GATE STEP_HANG tick=4000 ms=2300\n')
        write(hb.run / 'relay.log', 'NATIVE_GATE PACE ticks=600 steps_per_s=30 p50_ms=33 held=1:60/600,2:1200/600,3:32400/600\n'
              'NATIVE_GATE HITCH tick=4100 gap_ms=900 kind=late held_by=3 late=1:+10,2:+12,3:+880\n'
              'NATIVE_GATE RATE epoch=1 from=4200 hz=30->20 why=a slot=3 busy_ms=54.0 frame_ms=9.5 share=1.2\n')
        for flow, slot in ((host, 1), (two, 2), (three, 3)):
            flow.client_line(slot, SYNC_OUT)
        self.assertTrue(wait_for(lambda: sum(len(files) for files in self.events(hb).values()) == 3), self.logs[-12:])
        folder = next((hb.run / 'reports').glob('*-desync-step5000'))
        printed = []
        self.assertTrue(host_reports.read_event(folder, out=printed.append))
        text = '\n'.join(printed)
        self.assertIn('desync at step 5,000, 3 record(s)', text)
        self.assertIn('-- player 1 against player 3 (desync_explain.py):', text)
        self.assertRegex(text, r'0*72b')                # the census names the planted object
        table = text[text.index('-- speed per player:'):]
        self.assertRegex(table, r'\n  3 +Mara +54\.0 +1 +54\.0 +9\.5')
        self.assertRegex(table, r'\n  2 +Bravo2Wing +2\.0 +0 +- +- +1 ')
        self.assertTrue((folder / 'unpacked' / 'slot3-Mara' / 'report.json').is_file())

class HostileSenders(unittest.TestCase):
    """The host's lobby takes only a signed, whole, plain zip of a game it hosts, into a folder it names itself."""

    def setUp(self):
        import tempfile
        self.tmp = tempfile.TemporaryDirectory(ignore_cleanup_errors=True)
        self.root = Path(self.tmp.name)
        self.logs = []
        self.inbox = hostreports.Inbox(self.root / 'host', log=self.logs.append)
        self.run = self.root / 'host' / 'runs' / 'game1'
        self.game = self.inbox.add_game(TOKEN, ARM, GAME, run_dir=self.run)
        self.lobby = Lobby(self.inbox, self.logs.append)
        self.addCleanup(self.lobby.close)
        self.addCleanup(self.tmp.cleanup)

    def target(self, token=TOKEN, slot=2, name='Mara'):
        return hostreports.Target((('127.0.0.1', self.lobby.port),), token, ARM, GAME, slot, name)

    def stored(self):
        return sorted(str(path.relative_to(self.root)) for path in self.root.rglob('*.zip')
                      if '.incoming' not in path.parts)

    def test_a_good_record_is_stored_where_the_host_says(self):
        path = record_zip(self.root / 'r.zip', {'report.json': '{}', 'live/client2/engine-output.log': 'rows'})
        stored = hostreports.upload(self.target(name='../../evil'), path, 'desync', 77)
        self.assertRegex(stored, r'^\d{8}-\d{6}-desync-step77/slot2-evil\.zip$')
        self.assertTrue((self.run / 'reports' / stored).is_file())

    def test_a_wrong_token_is_refused(self):
        path = record_zip(self.root / 'r.zip', {'report.json': '{}'})
        with self.assertRaises(hostreports.Refused) as refused:
            hostreports.upload(self.target(token='f' * 32), path, 'desync', 77)
        self.assertEqual(refused.exception.code, 'mac')
        self.assertEqual(self.stored(), ['r.zip'])

    def test_a_path_in_the_zip_is_refused(self):
        for bad in ('../../outside.txt', '/etc/passwd', 'C:/Windows/x.dll', 'a/../../b'):
            path = record_zip(self.root / 'r.zip', {'report.json': '{}', bad: 'x'})
            with self.assertRaises(hostreports.Refused) as refused:
                hostreports.upload(self.target(), path, 'stop')
            self.assertEqual(refused.exception.code, 'zip', bad)
        self.assertEqual(self.stored(), ['r.zip'])
        self.assertFalse((self.root / 'outside.txt').exists())

    def test_a_body_that_is_not_a_zip_is_refused(self):
        path = self.root / 'r.zip'
        path.write_bytes(b'not a zip at all' * 100)
        with self.assertRaises(hostreports.Refused) as refused:
            hostreports.upload(self.target(), path, 'end')
        self.assertEqual(refused.exception.code, 'zip')
        self.assertFalse(list((self.run / 'reports').glob('*/*.zip')) if (self.run / 'reports').is_dir() else [])

    def test_an_oversized_record_is_refused_before_its_bytes(self):
        path = record_zip(self.root / 'r.zip', {'report.json': '{}'})
        with mock.patch.object(hostreports, 'UPLOAD_MAX', 10):
            with self.assertRaises(hostreports.Refused) as refused:
                hostreports.upload(self.target(), path, 'end')
        self.assertEqual(refused.exception.code, 'size')

    def test_a_forged_hello_and_a_replay_are_refused(self):
        path = record_zip(self.root / 'r.zip', {'report.json': '{}'})
        size, sha = path.stat().st_size, hostreports.sha256_file(path)
        hello = hostreports.hello_for(self.target(), 'desync', 5, size, sha)
        forged = dict(hello, slot=3)   # another slot under player 2's signature
        for message, code in ((forged, 'mac'), ({'v': 1}, 'mac'), ('text', 'request')):
            with socket.create_connection(('127.0.0.1', self.lobby.port), timeout=5) as sock:
                hostreports.send(sock, {'hostreport': message})
                answer = hostreports.read_answer(sock, 5)
            self.assertEqual((answer['ok'], answer['code']), (False, code), message)
        for expect in (True, False):   # the same hello twice: the second is a replay
            with socket.create_connection(('127.0.0.1', self.lobby.port), timeout=5) as sock:
                hostreports.send(sock, {'hostreport': hello})
                answer = hostreports.read_answer(sock, 5)
                if answer['ok']:
                    sock.sendall(path.read_bytes())
                    answer = hostreports.read_answer(sock, 5)
            self.assertEqual(answer['ok'], expect, answer)

    def test_a_player_has_a_cap_per_game(self):
        path = record_zip(self.root / 'r.zip', {'report.json': '{}'})
        with mock.patch.object(hostreports, 'PLAYER_MAX', path.stat().st_size + 10):
            hostreports.upload(self.target(), path, 'desync', 1)
            with self.assertRaises(hostreports.Refused) as refused:
                hostreports.upload(self.target(), path, 'desync', 2)
        self.assertEqual(refused.exception.code, 'full')

    def test_a_join_after_the_game_is_refused_a_record_taken(self):
        self.lobby.stop.set()
        self.lobby.thread.join(2)
        self.inbox.linger(self.lobby.host, seconds=30)
        with socket.create_connection(('127.0.0.1', self.lobby.port), timeout=5) as sock:
            _lines, answer = netlan.ask(sock, {'join': 1, 'release': RELEASE, 'kit': None, 'token': None}, 5)
        # 'over' and never the ended game's code (resync-1: L3a's joiners looked that code up and never came back;
        # tests/test_launcher_resync_rejoin.py replays it with a master game's lobby)
        self.assertEqual(answer, {'ok': False, 'why': 'the game is over', 'over': True})
        path = record_zip(self.root / 'r.zip', {'report.json': '{}'})
        self.assertTrue(hostreports.upload(self.target(), path, 'end').endswith('slot2-Mara.zip'))
        self.inbox.stop_linger()

    def test_the_host_knows_its_games_after_a_restart(self):
        again = hostreports.Inbox(self.root / 'host', log=self.logs.append)
        found = again.find(hostreports.hello_for(self.target(), 'end', None, 1, '0' * 64))
        self.assertIsNotNone(found)
        self.assertEqual(found.folder(), self.run / 'reports')

    def test_an_unreachable_host_waits_then_goes(self):
        local = self.root / 'player'
        outbox = hostreports.Outbox(local, log=self.logs.append)
        dead = hostreports.Target((('127.0.0.1', free_port()),), TOKEN, ARM, GAME, 3, 'Mara')
        made = record_zip(local / 'made.zip', {'report.json': '{}'})
        path = outbox.add(dead, made, 'desync', 9)
        with mock.patch.object(hostreports, 'RETRY_S', (0,)):
            self.assertEqual(outbox.send_due(), [])
            self.assertTrue(path.is_file())
            entry = json.loads(path.with_suffix('.json').read_text())
            entry['target'] = self.target(slot=3).as_json()
            hostreports.write_json(path.with_suffix('.json'), entry)
            sent = outbox.send_due()
        self.assertEqual(len(sent), 1)
        self.assertFalse(path.exists())


class Lines(unittest.TestCase):
    def test_the_hosts_page_line(self):
        self.assertEqual(netplay.host_record_line({'name': 'Bravo2Wing', 'slot': 3, 'kind': 'desync', 'tick': 16200,
                                                    'bytes': int(1.2 * (1 << 20))}),
                         'From Bravo2Wing: desync at step 16,200, 1.2 MB')
        self.assertEqual(netplay.host_record_line({'name': '', 'slot': 2, 'kind': 'stop', 'tick': None, 'bytes': 0}),
                         'From Player 2: its game stopped, 0.0 MB')

    def test_requests(self):
        self.assertEqual(netplay.request_text(netplay.parse_request('HOSTREPORT|0')), 'HOSTREPORT|0')
        self.assertEqual(netplay.parse_request('OPENHOSTREPORTS').kind, 'OPENHOSTREPORTS')
        self.assertIsNone(netplay.parse_request('HOSTREPORT|2'))


if __name__ == '__main__':
    unittest.main()
