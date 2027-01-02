"""Send report in the launcher's flow (netplay.Flow, docs/NETPLAY.md "Problem reports"): the page's REPORT, COPYREPORT,
AUTOREPORT and REPORTNOTICE requests, the state the page draws (report, reports_others, trouble, report_auto,
report_last), the game a report links to, automatic reports after a game (on by default, opt-out, never during play,
offline retry). A fake master and a fake backend; the logs are made up in a temporary folder."""
import json
import lzma
import os
import sys
import tempfile
import threading
import time
import types
import unittest
import zipfile
from pathlib import Path
from unittest import mock

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / 'src'))
sys.path.insert(0, str(ROOT / 'tests'))
from lockstep.launcher import hostreports, lobby, netplay, rejoin, report, savereport, steamplay  # noqa: E402
from test_report import make_local, write  # noqa: E402
from test_report_desync import write_census, x4_log  # noqa: E402

RELEASE = 'aaaaaaaaaaaa-bbbbbbbbbbbb'
GAME = '0123456789abcdef'


class MasterError(Exception):
    def __init__(self, code, why='', status=0):
        super().__init__(why)
        self.code = code
        self.why = why
        self.status = status


class Master:
    """The master's report API as the flow uses it."""
    def __init__(self):
        self.up = True
        self.sent = []
        self.more = []          # per sent report: its extra (part, tick), rate, the zip's names and report.json
        self.reports = []
        self.logs = {}          # (code, name) -> {index: bytes}, and the log's info under 'info'
        self.refuse = ''        # the code every part of a log is refused with
        self.lock = threading.Lock()

    def whole_log(self, code, name):
        """The log a report's parts make, unpacked (None: not every part arrived)."""
        parts = self.logs.get((code, name)) or {}
        info = parts.get('info') or {}
        if len([key for key in parts if key != 'info']) != info.get('count'):
            return None
        return lzma.decompress(b''.join(parts[index] for index in range(info['count']))).decode('utf-8')

    def module(self):
        master = self

        class Client:
            def __init__(self, base_url, timeout=10):
                pass

            def health(self):
                if not master.up:
                    raise MasterError('unreachable', 'no answer')
                return {'version': 1}

            def send_report(self, path, game_id, release, slot, kind, note='', names=False, auto=False, extra=None,
                            rate=None, hold=None):
                if not master.up:
                    raise MasterError('unreachable', 'no answer')
                with zipfile.ZipFile(path) as z:
                    inside = sorted(z.namelist())
                    about = json.loads(z.read('report.json'))
                with master.lock:
                    master.sent.append({'game': game_id, 'slot': slot, 'kind': kind, 'note': note, 'names': names,
                                        'auto': auto, 'release': release})
                    master.more.append({'extra': extra, 'rate': rate, 'files': inside, 'report': about})
                    return {'code': f'R-AB{len(master.sent):02d}', 'size': Path(path).stat().st_size, 'others': [],
                            'log_token': 'k' * 32}

            def send_log_part(self, code, token, name, index, count, path, offset, length, total, sha256, info=None,
                              rate=None, hold=None):
                if not master.up:
                    raise MasterError('unreachable', 'no answer')
                if hold is not None:
                    hold()
                if master.refuse:
                    raise MasterError(master.refuse, 'no')
                with Path(path).open('rb') as handle:
                    handle.seek(offset)
                    data = handle.read(length)
                with master.lock:
                    parts = master.logs.setdefault((code, name), {})
                    parts[index] = data
                    parts['info'] = {**(info or {}), 'count': count, 'rate': rate, 'token': token}
                return {'code': code, 'name': name, 'index': index}

            def game_reports(self, game_id):
                return list(master.reports) if game_id == GAME else []
        return types.SimpleNamespace(MasterClient=Client, MasterError=MasterError)


class Backend(netplay.Backend):
    def __init__(self, local):
        self.local = local
        self.clipboard = None
        self.busy = False

    def clipboard_set(self, text):
        self.clipboard = text

    def report_sources(self):
        return report.Sources(local=self.local, runs=self.local / 'runs')

    def playing(self):
        return self.busy

    def work_folder(self):
        return self.local


def wait_for(predicate, timeout=60):   # a busy PC takes its time; whoever is ready goes on at once
    end = time.time() + timeout
    while time.time() < end:
        if predicate():
            return True
        time.sleep(0.02)
    return False


class FlowCase(unittest.TestCase):
    def setUp(self):
        # the flow's senders run in threads of their own: one may still write when a test ends
        self.tmp = tempfile.TemporaryDirectory(ignore_cleanup_errors=True)
        self.root = Path(self.tmp.name)
        self.local = make_local(self.root, runs=2)
        self.master = Master()
        self.logs = []
        patcher = mock.patch.object(report, 'desktop_folder', lambda: self.root)
        patcher.start()
        self.addCleanup(patcher.stop)
        shown = mock.patch.object(report, 'show_in_explorer', lambda path: None)
        shown.start()
        self.addCleanup(shown.stop)
        mock.patch.object(netplay.Flow, 'REPORT_POLL_S', 0.05).start()
        mock.patch.object(netplay.Flow, 'AUTO_SEND_POLL_S', 0.05).start()
        # the lowest thread priority of the senders (report.low_priority) starves them on a busy test PC
        mock.patch.object(report, 'low_priority', lambda: None).start()
        mock.patch.object(netplay.Flow, 'DESYNC_SETTLE_S', 0.05).start()
        mock.patch.object(netplay.Flow, 'DESYNC_POLL_S', 0.05).start()
        mock.patch.object(netplay.Flow, 'DESYNC_AFTER_WAIT_S', 1.0).start()
        mock.patch.object(netplay.Flow, 'DESYNC_PART2_IN_GAME', True).start()          # its way is tested; players have it off
        mock.patch.object(netplay.Flow, 'DESYNC_RETRY_S', 0.05).start()
        # these flows are the players' installed launcher (a release kit's code), whatever the caller's environment;
        # a test launcher's (a development checkout's): test_rig_noreports.py
        mock.patch.object(netplay, 'installed_launcher', lambda root=None: True).start()
        mock.patch.dict('os.environ').start()
        os.environ.pop(netplay.AUTO_REPORTS_VARIABLE, None)
        mock.patch.object(rejoin, 'RESYNC_T0', [None]).start()   # no resync left running by an earlier test: reports wait while one runs
        self.addCleanup(mock.patch.stopall)

    def tearDown(self):
        self.tmp.cleanup()

    # Automatic sending is on unless the player turns it off (0.27.0). Each player's settings file is written before the
    # launcher starts (when there is none): send_on True: on; False: the player's off; None: no file (the default).
    send_on = True

    def flow(self, backend=None):
        self.backend = backend or Backend(self.local)
        if self.send_on is not None and not (self.backend.local / report.SETTINGS).exists():
            report.save_settings(self.backend.local, {'auto': self.send_on})
        net = netplay.Network(masterclient=self.master.module(), nat=None, netifs=None, landisco=None)
        config = netplay.FlowConfig(kit=None, release=RELEASE, master_url='http://master.example.org:47100')
        with mock.patch.object(netplay.hoststarts, 'Starts') as starts:
            starts.return_value.start.return_value = types.SimpleNamespace(rows=[], wait=lambda _t: None, refused={})
            return netplay.Flow(config, self.backend, net=net, log=self.logs.append)

    def fields(self, flow):
        return flow.state.view()[3]


class FlowReports(FlowCase):
    def test_the_requests(self):
        self.assertEqual(netplay.parse_request('REPORT|1|ended|it froze | twice'),
                         netplay.Request('REPORT', on=True, about='ended', text='it froze | twice'))
        self.assertIsNone(netplay.parse_request('REPORT|2|ended|x'))
        self.assertIsNone(netplay.parse_request('REPORT|0|other|x'))
        self.assertEqual(netplay.parse_request('AUTOREPORT|0'), netplay.Request('AUTOREPORT', on=False))
        self.assertEqual(netplay.parse_request('REPORTNOTICE').kind, 'REPORTNOTICE')
        request = netplay.parse_request('REPORT|0|manual|note')
        self.assertEqual(netplay.parse_request(netplay.request_text(request)), request)
        self.assertEqual(netplay.request_hex('REPORT|0|manual|'), 'REPORT|0|manual|'.encode().hex())

    def test_send_report_gives_a_code_linked_to_the_game(self):
        flow = self.flow()
        flow.game_seen(GAME, 2, 3, 'join')
        flow.request('REPORT|0|session|it froze')
        self.assertEqual(self.fields(flow)['report']['state'], 'sending')
        self.assertTrue(wait_for(lambda: self.fields(flow)['report'].get('state') == 'sent'))
        shown = self.fields(flow)['report']
        self.assertEqual(shown['code'], 'R-AB01')
        self.assertTrue(shown['linked'])
        self.assertIn('2 game folders', shown['what'])
        self.assertEqual(self.master.sent[0], {'game': GAME, 'slot': 2, 'kind': 'session', 'note': 'it froze',
                                               'names': False, 'auto': False, 'release': RELEASE})
        self.assertEqual(self.backend.clipboard, 'R-AB01')
        self.backend.clipboard = None
        flow.request('COPYREPORT')
        self.assertEqual(self.backend.clipboard, 'R-AB01')

    def test_the_game_is_remembered_across_a_restart(self):
        self.flow().game_seen(GAME, 3)
        again = self.flow()
        self.assertEqual(again.game_now['game_id'], GAME)
        again.request('REPORT|0|manual|')
        self.assertTrue(wait_for(lambda: self.master.sent))
        self.assertEqual((self.master.sent[0]['game'], self.master.sent[0]['slot']), (GAME, 3))

    def test_a_master_that_does_not_answer_keeps_the_report_and_sends_it_when_it_answers(self):
        """18 Dec: a configured server that does not answer: the report is kept in the queue (no zip on the Desktop)
        and the queue's sender sends it once the server answers again."""
        self.master.up = False
        flow = self.flow()
        flow.request('REPORT|0|error|')
        self.assertTrue(wait_for(lambda: self.fields(flow)['report'].get('state') == 'kept'), self.fields(flow))
        self.assertEqual(list(self.root.glob('X4-Online-report-*.zip')), [])
        self.assertTrue(any(entry and entry.get('manual') for _path, entry in report.queued(self.local)))
        self.master.up = True
        self.assertTrue(wait_for(lambda: self.master.sent, 20))
        self.assertEqual(self.master.sent[0]['kind'], 'error')

    def test_the_others_reports_and_a_desync(self):
        flow = self.flow()
        flow.game_seen(GAME, 2)
        self.master.reports = [{'slot': 1, 'kind': 'desync'}, {'slot': 2, 'kind': 'manual'}]
        self.assertTrue(wait_for(lambda: self.fields(flow).get('reports_others')))
        self.assertEqual(self.fields(flow)['reports_others'], [{'slot': 1, 'kind': 'desync'}])   # not its own slot
        self.assertIn('Player 1 (host) sent a problem report for this game. Send yours too: Send report.',
                      flow.state.view()[2])
        flow.lobby_news({'desync': {'tick': 229, 'mismatches': 4}})
        self.assertEqual(self.fields(flow)['trouble'], {'kind': 'desync', 'tick': 229})
        flow.game_seen('fedcba9876543210', 1)                     # a new game: forgotten
        self.assertNotIn('trouble', self.fields(flow))
        self.assertNotIn('reports_others', self.fields(flow))

    def test_a_hosts_own_relay_desync(self):
        flow = self.flow()
        run = self.local / 'runs' / '20261202-120000-lobby1'
        flow.session_running(run_dir=run, tick=lambda: 0)
        flow.check_local_desync(every=0)
        self.assertEqual(self.fields(flow)['trouble'], {'kind': 'desync', 'tick': 229, 'report': 'sending'})
        self.assertTrue(wait_for(lambda: self.fields(flow)['trouble'].get('report') == 'sent'))
        flow.relay_line('NATIVE_GATE DESYNC tick=240 slots=2 first=229 mismatches=4')   # the same desync: no second
        self.assertTrue(flow.desync_job.idle.wait(5))
        self.assertEqual(len(self.master.sent), 1)

    # ---- automatic reports ----
    def test_no_notice_and_the_setting(self):
        flow = self.flow()
        self.assertEqual(self.fields(flow)['report_auto'], {'on': True, 'notice': False})   # no start-up line, ever
        flow.request('REPORTNOTICE')   # an older page's OK: harmless
        self.assertEqual(self.fields(flow)['report_auto'], {'on': True, 'notice': False})
        flow.request('AUTOREPORT|0')
        self.assertFalse(self.fields(flow)['report_auto']['on'])
        self.assertFalse(report.load_settings(self.local)['auto'])
        self.assertFalse(self.fields(self.flow())['report_auto']['on'])   # after a restart
        flow.request('AUTOREPORT|1')
        self.assertTrue(self.fields(self.flow())['report_auto']['on'])

    def test_on_by_default(self):
        self.send_on = None   # no settings file: a new install
        flow = self.flow()
        self.assertEqual(self.fields(flow)['report_auto'], {'on': True, 'notice': False})   # and no start-up line
        flow.game_over({'outcome': 'played'})
        self.assertTrue(wait_for(lambda: self.master.sent, timeout=15))

    def test_an_end_from_outside_is_sent_as_ended_with_its_why(self):
        # 18 Dec: the host's X4 ended by End task / taskkill /F (exit 1, no exit row, no crash row): no crash report; the
        # report is kind 'ended' with the why line, and the page says it in plain words until the next session runs
        run = self.local / 'runs' / '20261218-120000-lobby1'
        (run / 'client1').mkdir(parents=True)
        (run / 'client1' / 'x4lan-crash.txt').write_text('[X4LAN] NATIVE_GATE EXIT_NOTE what=left tick=9 state=3\r\n',
                                                         encoding='utf-8')
        flow = self.flow()
        flow.game_over({'outcome': 'played', 'exited': {'client1': 1}}, run)
        self.assertTrue(wait_for(lambda: self.master.sent, timeout=15))
        self.assertEqual(self.master.sent[0]['kind'], 'ended')
        self.assertIn('ended from outside', self.master.more[0]['report']['exit_why'])
        self.assertTrue(any('ended from outside' in line for line in self.logs))
        self.assertIn(report.OUTSIDE_END_LINES[0], flow.state.view()[2])
        flow.session_running(run_dir=run)
        self.assertEqual((flow.end_lines, flow.end_why), ((), ''))

    def test_an_end_in_x4s_own_frame_generation_is_a_crash_and_the_page_names_the_switch(self):
        # 29 Dec 2026 (gate row 235): X4 on Linux ended itself with code 3 out of AMD's frame generation, three games
        from lockstep.launcher import framegen
        from test_launcher_framegen import ROW
        run = self.local / 'runs' / '20261229-120000-lobby1'
        (run / 'client1').mkdir(parents=True)
        (run / 'client1' / 'x4lan-crash.txt').write_text(ROW, encoding='utf-8')
        flow = self.flow()
        flow.game_over({'outcome': 'played', 'exited': {'client1': 3}}, run)
        self.assertTrue(wait_for(lambda: self.master.sent, timeout=15))
        self.assertEqual(self.master.sent[0]['kind'], 'crash')
        self.assertIn(framegen.END_LINES[0], flow.state.view()[2])
        flow.session_running(run_dir=run)
        self.assertEqual(flow.end_lines, ())

    def test_after_such_an_end_it_is_off_before_the_report_is_made(self):
        # row 239: the next X4 may start before the ended round's report (netlobby.game_over beside a resync)
        from lockstep.launcher import framegen, netlobby
        from test_launcher_framegen import ROW
        kept = mock.patch.dict(os.environ, {'X4LS_PLAYER_FILE': str(self.root / 'kept' / 'player.json')})
        kept.start()
        self.addCleanup(kept.stop)
        run = self.local / 'runs' / '20261229-120000-lobby1'
        (run / 'client1').mkdir(parents=True)
        (run / 'client1' / 'x4lan-crash.txt').write_text(ROW, encoding='utf-8')
        flow, seen = self.flow(), []
        self.assertNotIn('framegen', self.fields(flow))
        with mock.patch.object(flow, 'game_over', lambda result, run_dir: seen.append(framegen.note())):
            netlobby.game_over(flow, {'outcome': 'played', 'exited': {'client1': 3}}, run, False, self.logs.append)
        self.assertTrue(seen[0].get('off'))
        flow.game_over({'outcome': 'played', 'exited': {'client1': 3}}, run)
        self.assertIn(framegen.OFF_LINES[1], flow.state.view()[2])
        flow.request('FRAMEGEN|1')
        self.assertTrue(wait_for(lambda: framegen.note() == {}))   # an older page's word
        self.assertNotIn('framegen', self.fields(flow))            # no page is told to draw a switch

    def test_turned_off_nothing_is_made_or_sent(self):
        self.send_on = False   # the player's off, from 0.27.0 on
        flow = self.flow()
        self.assertEqual(self.fields(flow)['report_auto'], {'on': False, 'notice': False})
        flow.game_over({'outcome': 'played', 'first_desync': 229}, self.local / 'runs' / '20261202-120000-lobby1')
        flow.failed(types.SimpleNamespace(cancelled=threading.Event()), ['The master server did not take the game:'])
        time.sleep(0.3)
        self.assertEqual((self.master.sent, report.queued(self.local)), ([], []))

    def test_an_updated_players_off_is_on_once_then_an_off_is_kept(self):
        # 0.26.5.x's file (send false: its default or the player's click, the file cannot tell): on at the update
        self.send_on = None
        (self.local / report.SETTINGS).write_text(
            json.dumps({'send': False, 'notice_release': 'old', 'last': None, 'host': True}), encoding='utf-8')
        flow = self.flow()
        self.assertTrue(self.fields(flow)['report_auto']['on'])
        stored = json.loads((self.local / report.SETTINGS).read_text(encoding='utf-8'))
        self.assertEqual((stored['version'], stored['send']), (report.SETTINGS_VERSION, True))   # written back at once
        flow.request('AUTOREPORT|0')   # the player's own off from now on: kept at every later start
        stored = json.loads((self.local / report.SETTINGS).read_text(encoding='utf-8'))
        self.assertEqual((stored['version'], stored['send']), (report.SETTINGS_VERSION, False))
        self.assertFalse(self.fields(self.flow())['report_auto']['on'])
        self.assertFalse(self.fields(self.flow())['report_auto']['on'])

    def test_the_rig_variable_wins_and_leaves_the_file_alone(self):
        # X4MP_AUTO_REPORTS=0 (every test rig): nothing automatic, whatever the setting; the file keeps the player's on
        with mock.patch.dict('os.environ', {netplay.AUTO_REPORTS_VARIABLE: '0'}):
            flow = self.flow()
            self.assertFalse(self.fields(flow)['report_auto']['on'])
            flow.game_over({'outcome': 'played', 'first_desync': 229}, self.local / 'runs' / '20261202-120000-lobby1')
            flow.request('REPORTNOTICE')   # a save of the settings in this launcher
            time.sleep(0.3)
            self.assertEqual((self.master.sent, report.queued(self.local)), ([], []))
            self.assertTrue(report.load_settings(self.local)['auto'])
        self.assertTrue(self.fields(self.flow())['report_auto']['on'])   # the same player without the rig

    def test_a_queue_from_before_waits_while_off(self):
        self.master.up = False
        old = self.flow()
        old.game_over({'outcome': 'played'})   # on, the master away: queued
        self.assertEqual(len(report.queued(self.local)), 1)
        old.report_settings['auto'] = False   # that launcher is gone (its sender thread stays in this test)
        report.save_settings(self.local, {'auto': False})   # the player turned it off
        self.master.up = True
        flow = self.flow()
        flow.auto_wake.set()
        time.sleep(0.4)
        self.assertEqual((self.master.sent, len(report.queued(self.local))), ([], 1))   # left on disk, not sent
        flow.request('AUTOREPORT|1')   # turned on: it goes
        self.assertTrue(wait_for(lambda: self.master.sent, timeout=15))

    def test_a_game_end_is_sent_automatically_with_its_code_shown(self):
        flow = self.flow()
        flow.game_seen(GAME, 1)
        flow.game_over({'outcome': 'played', 'first_desync': 229}, self.local / 'runs' / '20261202-120000-lobby1')
        self.assertTrue(wait_for(lambda: self.fields(flow).get('report_last')))
        self.assertEqual(self.master.sent[0]['kind'], 'crash')   # the made-up folder has a crash note
        self.assertTrue(self.master.sent[0]['auto'])
        self.assertEqual(self.fields(flow)['report_last'], {'code': 'R-AB01', 'kind': 'crash', 'auto': True})
        self.assertTrue(wait_for(lambda: report.queued(self.local) == []))   # its whole X4 log went after it
        self.assertEqual(self.fields(self.flow())['report_last']['code'], 'R-AB01')   # after X4 started again

    def test_turned_off_by_its_request_nothing_is_made_or_sent(self):
        flow = self.flow()
        flow.request('AUTOREPORT|0')
        flow.game_over({'outcome': 'played'})
        flow.request('START')   # (no job: ignored)
        time.sleep(0.3)
        self.assertEqual(self.master.sent, [])
        self.assertEqual(report.queued(self.local), [])

    def test_never_during_play_and_offline_it_waits(self):
        backend = Backend(self.local)
        backend.busy = True
        self.master.up = False
        flow = self.flow(backend)
        flow.game_over({'outcome': 'played'})
        self.assertEqual(len(report.queued(self.local)), 1)
        time.sleep(0.3)
        self.assertEqual(self.master.sent, [])
        backend.busy = False
        time.sleep(0.3)                                    # the game is over, but no master answers: it waits
        self.assertEqual((self.master.sent, len(report.queued(self.local))), ([], 1))
        self.master.up = True
        self.assertTrue(wait_for(lambda: self.master.sent, timeout=15))
        self.assertEqual(report.queued(self.local), [])

    def test_the_round_before_sends_nothing_while_the_next_one_runs(self):
        """1 Jan 2027, the owner's PC: each round in one X4 has a flow of its own, and the sender of the round before, whose
        session is over, sent its report and its save (84 MB) through the whole next round."""
        last = self.flow()
        last.session_running(run_dir=self.local / 'runs' / 'one', tick=lambda: 5000)
        last.end_session({'outcome': 'played'})
        now = self.flow(self.backend)
        now.session_running(run_dir=self.local / 'runs' / 'two', tick=lambda: 10)
        last.game_over({'outcome': 'played'})
        self.assertEqual(len(report.queued(self.local)), 1)
        time.sleep(0.3)                                    # both senders look at the queue every 0.05 s
        self.assertEqual((last.playing(), now.playing(), self.master.sent), (True, True, []))
        now.end_session({'outcome': 'played'})
        self.assertTrue(wait_for(lambda: self.master.sent, timeout=15))
        self.assertTrue(wait_for(lambda: report.queued(self.local) == []))

    def test_one_sender_in_a_launcher_not_one_more_with_every_round(self):
        """Three rounds: the threads of the two that are over end, and what they left goes with the last one's, once."""
        def senders():
            return sum(thread.name == 'netplay-auto-report' and thread.is_alive() for thread in threading.enumerate())
        before, flows = senders(), []
        for name in ('one', 'two', 'three'):
            flows.append(self.flow(*([self.backend] if flows else [])))
            flows[-1].session_running(run_dir=self.local / 'runs' / name, tick=lambda: 10)
            flows[-1].end_session({'outcome': 'played'})
        self.assertTrue(wait_for(lambda: senders() == before + 1))
        self.assertEqual([flow.replaced() for flow in flows], [True, True, False])
        flows[0].game_over({'outcome': 'played'})          # its report is made late, beside the next round
        self.assertTrue(wait_for(lambda: self.master.sent and not report.queued(self.local), timeout=15))
        self.assertEqual(len(self.master.sent), 1)

    def test_a_round_that_never_ended_does_not_keep_the_next_ones_reports(self):
        stuck = self.flow()
        stuck.session_running(run_dir=self.local / 'runs' / 'one', tick=lambda: 5000)
        now = self.flow(self.backend)
        self.assertEqual((stuck.playing(), now.playing()), (True, False))
        now.game_over({'outcome': 'played'})
        self.assertTrue(wait_for(lambda: self.master.sent, timeout=15))

    def test_the_helper_sends_nothing_while_a_launcher_beside_it_lives(self):
        """Who starts with the icon plays under a launcher of its own; the helper took that for 'nobody plays'."""
        records = self.root / 'repo' / '.local' / 'x4ls'
        helper = types.SimpleNamespace(mirrored=None, kit_dir=self.root)
        backend = steamplay.HelperBackend(helper)
        self.assertFalse(backend.playing())
        record = lobby.launcher_record(self.root / 'run')
        write(records / 'lobby-1.json', json.dumps(record))
        self.assertTrue(backend.playing())
        pid = str(os.getpid())
        write(records / 'lobby-1.json', json.dumps(dict(record, stamps={pid: dict(record['stamps'][pid], created=1)})))
        self.assertFalse(backend.playing())                # an ended launcher's record: its number has another program now
        helper.mirrored = ('return {}', 1)
        self.assertTrue(backend.playing())                 # the lobby the helper started itself

    def test_a_failed_host_or_join_is_reported_once_in_a_while(self):
        flow = self.flow()
        job = types.SimpleNamespace(cancelled=threading.Event())
        flow.failed(job, ['The master server did not take the game:', 'busy'])
        flow.failed(job, ['again'])
        self.assertTrue(wait_for(lambda: self.master.sent))
        time.sleep(0.3)
        self.assertEqual([sent['kind'] for sent in self.master.sent], ['error'])



class DesyncBackend(Backend):
    """A lobby's backend while its X4 runs: the game folder, the X4 log being written and the profile's census."""
    def __init__(self, local, slot):
        super().__init__(local)
        self.slot = slot
        self.run = local / 'runs' / f'20261203-130000-lobby{slot}'
        self.profile = local.parent / f'4585{slot}'
        write(self.run / 'launcher.log', f'lobby: player {slot} of 2\n')
        write(self.run / 'chat.log', 'tick 5 Mara: hello\n')
        self.log = x4_log(self.profile / f'x4ls-c{slot}.log', 400, per_tick=3)
        self.running = True

    def report_sources(self):
        live = census = ()
        if self.running:
            live = ((f'client{self.slot}/engine-output.log', self.log),)
            census = ((f'client{self.slot}', self.profile, 0.0),)
        return report.Sources(local=self.local, runs=self.local / 'runs', current=self.run, live=live, census=census)

    def census(self, tick, k, motion='3'):
        write_census(self.profile, k, tick, [(0x72b, 0x729, ('1', '2', motion, '4'))])

    def game_ended(self):
        """x4ls copies the profile's files into the game folder (profile.collect) once X4 is closed."""
        self.running = False
        client = self.run / f'client{self.slot}'
        for path in self.profile.glob('x4lan-census-*.txt'):
            write(client / path.name, path.read_bytes(), binary=True)
        write(client / 'engine-output.log', self.log.read_bytes(), binary=True)
        write(self.run / 'summary.json', json.dumps({'outcome': 'played', 'first_desync': 5000}))


SYNC_OUT = '[=ERROR=] [X4LAN] SYNCVIEW_OUT first=5000 compared=5002 mismatches=3 diverged=true digests=1:3fa9c1d2,2:77aa0011'
SPLIT_APART = '[=ERROR=] [X4LAN] SYNCVIEW_SPLIT kind=apart start=5000 last=5061 steps=62 why=stays'
SPLIT_HEALED = '[=ERROR=] [X4LAN] SYNCVIEW_SPLIT kind=healed start=5000 last=5000 steps=1'


class SettingsFile(unittest.TestCase):
    def test_a_click_while_the_sender_saves_is_kept(self):
        """The sender has its values and is about to write them when the player turns three switches off: the file keeps
        the player's word (it said "on" again at the next start)."""
        with tempfile.TemporaryDirectory() as folder:
            settings = report.load_settings(folder)
            writing, clicked, write_text = threading.Event(), threading.Event(), Path.write_text

            def slow(path, *args, **kwargs):
                if threading.current_thread() is sender:
                    writing.set()
                    clicked.wait(1)   # with the lock the click waits for this write instead
                return write_text(path, *args, **kwargs)

            sender = threading.Thread(target=report.save_settings, args=(folder, settings))
            with mock.patch.object(Path, 'write_text', slow):
                sender.start()
                self.assertTrue(writing.wait(10))
                settings.update(auto=False, report_name=False, save=False)
                report.save_settings(folder, settings)
                clicked.set()
                sender.join(10)
            kept = report.load_settings(folder)
            self.assertEqual((kept['auto'], kept['report_name'], kept['save']), (False, False, False))

    def test_a_click_while_somebody_has_the_file_open_is_kept(self):
        with tempfile.TemporaryDirectory() as folder:
            settings = report.load_settings(folder)
            report.save_settings(folder, settings)
            real, tries = os.replace, []

            def busy(source, target):
                tries.append(target)
                if len(tries) < 4:
                    raise PermissionError(5, 'in use')
                real(source, target)
            settings['report_name'] = False
            with mock.patch.object(report.os, 'replace', busy), mock.patch.object(report.time, 'sleep'):
                report.save_settings(folder, settings)
            self.assertFalse(report.load_settings(folder)['report_name'])

    @staticmethod
    def shut(times):
        """The settings file refuses to open `times` times, as while a scanner has it."""
        real, left = Path.read_text, [times]

        def read(path, *args, **kwargs):
            if path.name == report.SETTINGS and left[0]:
                left[0] -= 1
                raise PermissionError(13, 'in use')
            return real(path, *args, **kwargs)
        return mock.patch.object(Path, 'read_text', read)

    def test_a_file_shut_for_a_moment_is_read(self):
        with tempfile.TemporaryDirectory() as folder:
            report.save_settings(folder, dict(report.load_settings(folder), save=False))
            with self.shut(3), mock.patch.object(report.time, 'sleep'):
                settings = report.load_settings(folder)
            self.assertNotIn('unread', settings)
            self.assertEqual((settings['auto'], settings['save'], settings['host']), (True, False, True))

    def test_a_file_that_stays_shut_turns_nothing_on(self):
        """It said "everything on", as if there were no file, and the next click wrote that over the player's "off"."""
        with tempfile.TemporaryDirectory() as folder:
            report.save_settings(folder, dict(report.load_settings(folder), report_name=False, save=False))
            path = Path(folder) / report.SETTINGS
            before = path.read_bytes()
            with self.shut(1000), mock.patch.object(report.time, 'sleep'):
                settings = report.load_settings(folder)
                self.assertEqual([settings[name] for name in ('auto', 'host', 'report_name', 'save')], [False] * 4)
                report.choose(settings, 'host', True)
                report.choose(settings, 'host', False)   # the file says on: the player's last word stays
                report.save_settings(folder, settings)
                self.assertFalse(report.read_again(folder, settings))
            self.assertEqual(path.read_bytes(), before)   # nothing written while it was not read
            self.assertTrue(report.read_again(folder, settings))
            report.save_settings(folder, settings)
            for kept in (settings, report.load_settings(folder)):
                self.assertNotIn('unread', kept)
                self.assertEqual([kept[name] for name in ('auto', 'host', 'report_name', 'save')],
                                 [True, False, False, False])

    def test_a_damaged_file_turns_nothing_on(self):
        """Empty after a power cut, cut short, or no settings at all: every switch is off until the player sets it. No
        file at all is a first start."""
        names = ('auto', 'host', 'report_name', 'save')
        for text in ('', '\0' * 90, '{"version": 2, "send": fal', '[]', '\ud800'.encode('utf-8', 'surrogatepass')):
            with self.subTest(text=text), tempfile.TemporaryDirectory() as folder:
                path = Path(folder) / report.SETTINGS
                path.write_bytes(text if isinstance(text, bytes) else text.encode())
                settings = report.load_settings(folder)
                self.assertEqual([settings[name] for name in names], [False] * 4)
                report.choose(settings, 'auto', True)
                report.save_settings(folder, settings)
                kept = report.load_settings(folder)
                self.assertEqual([kept[name] for name in names], [True, False, False, False])
                self.assertNotIn('damaged', kept)
        with tempfile.TemporaryDirectory() as folder:
            self.assertEqual([report.load_settings(folder)[name] for name in names], [True] * 4)

    def test_a_test_rig_stays_off_when_the_file_opens(self):
        with tempfile.TemporaryDirectory() as folder:
            report.save_settings(folder, report.load_settings(folder))
            with self.shut(1000), mock.patch.object(report.time, 'sleep'):
                settings = report.load_settings(folder)
            self.assertTrue(report.read_again(folder, settings, rig_auto=False))
            self.assertFalse(settings['auto'])
            report.save_settings(folder, settings)
            self.assertTrue(report.load_settings(folder)['auto'])   # the file keeps the player's value


class DesyncReports(FlowCase):
    """The automatic desync report (docs/NETPLAY.md "Problem reports"): every player's launcher sends one at once, in
    two parts while the game runs, and the game-end report after them without what they sent."""

    def player(self, slot, root=None):
        local = make_local(root or self.root / f'pc{slot}', runs=0)
        backend = DesyncBackend(local, slot)
        flow = self.flow(backend)
        flow.game_seen(GAME, slot, 2, 'relay')
        flow.session_running(run_dir=backend.run, tick=lambda: 5002)
        backend.census(1800, 0)
        backend.census(3600, 1)
        return flow, backend

    def test_the_whole_log_waits_for_the_games_end(self):
        """As players have it (0.29.9.6): beside the running game part 1 alone, at 24 KB/s; the game-end report has the whole
        log and the census after the desync."""
        mock.patch.object(netplay.Flow, 'DESYNC_PART2_IN_GAME', False).start()
        self.assertEqual((netplay.Flow.DESYNC_RATE, savereport.RATE, hostreports.RATE_PROBLEM), (24 << 10,) * 3)
        flow, backend = self.player(2)
        flow.client_line(2, SYNC_OUT)
        self.assertTrue(wait_for(lambda: self.fields(flow)['trouble'].get('report') == 'sent'))
        backend.census(5400, 2, motion='7')
        backend.census(7200, 3, motion='7')
        flow.client_line(2, SPLIT_APART)
        self.assertTrue(wait_for(lambda: len(report.queued(backend.local)) == 1))      # part 2 is made, and waits
        time.sleep(0.5)
        self.assertEqual((len(self.master.sent), self.master.logs), (1, {}))
        flow.end_session({'outcome': 'played'})
        flow.game_over({'outcome': 'played'})
        self.assertTrue(wait_for(lambda: len(self.master.sent) == 3 and self.master.logs and not report.queued(backend.local), timeout=15))
        part2 = next(more for more in self.master.more if more['extra'] == {'part': 2, 'tick': 5000})
        self.assertEqual(part2['report']['follows'], ['R-AB01'])
        self.assertEqual([name[-9:-4] for name in part2['files'] if 'census' in name], ['t5400', 't7200'])
        self.assertEqual([info['info']['start'] for (_code, name), info in self.master.logs.items() if 'engine-output' in name], [0])

    def test_seen_by_this_client_it_is_sent_at_once_then_the_census_after_it(self):
        flow, backend = self.player(2)
        flow.client_line(2, '[=ERROR=] [X4LAN] SYNCVIEW_STATUS frames=10')            # not the row: nothing
        self.assertNotIn('trouble', self.fields(flow))
        flow.client_line(2, SYNC_OUT)
        self.assertEqual(self.fields(flow)['trouble'], {'kind': 'desync', 'tick': 5000, 'report': 'sending'})
        self.assertTrue(wait_for(lambda: self.fields(flow)['trouble'].get('report') == 'sent'))
        self.assertEqual(self.fields(flow)['trouble'], {'kind': 'desync', 'tick': 5000, 'report': 'sent', 'code': 'R-AB01'})
        self.assertEqual(self.fields(flow)['report_last'], {'code': 'R-AB01', 'kind': 'desync', 'auto': True})
        first, more = self.master.sent[0], self.master.more[0]
        self.assertEqual((first['game'], first['slot'], first['kind'], first['auto']), (GAME, 2, 'desync', True))
        self.assertEqual((more['extra'], more['rate']), ({'part': 1, 'tick': 5000}, netplay.Flow.DESYNC_RATE))
        self.assertIn('live/client2/x4lan-census-t1800.txt', more['files'])
        self.assertIn('live/client2/x4lan-census-t3600.txt', more['files'])
        self.assertIn('live/client2/engine-output.log', more['files'])
        self.assertNotIn('runs/20261203-130000-lobby2/chat.log', more['files'])        # never the chat
        self.assertEqual(more['report']['sync_view']['mismatches'], 3)
        self.assertEqual(more['report']['source'], 'client')
        flow.request('COPYREPORT')
        self.assertEqual(self.backend.clipboard, 'R-AB01')
        flow.lobby_news({'desync': {'tick': 5000, 'mismatches': 9}})                   # the master's word: the same one
        flow.client_line(2, SYNC_OUT.replace('5000', '5100'))
        backend.census(5400, 2, motion='7')                                            # the captures after the desync
        backend.census(7200, 3, motion='7')
        flow.client_line(2, SPLIT_APART)                                               # the split rule: a real desync
        self.assertTrue(wait_for(lambda: len(self.master.sent) == 2))
        self.assertEqual(self.fields(flow)['trouble']['verdict'], 'apart')
        second = self.master.more[1]
        self.assertEqual(second['extra'], {'part': 2, 'tick': 5000})
        self.assertEqual(second['report']['follows'], ['R-AB01'])
        census = [name for name in second['files'] if 'census' in name]
        self.assertEqual(census, ['live/client2/x4lan-census-t5400.txt', 'live/client2/x4lan-census-t7200.txt'])
        self.assertTrue(flow.desync_job.idle.wait(5))
        # the game's end: its report as before, without the census and the log window the parts sent
        flow.end_session({'outcome': 'played'})
        backend.game_ended()
        flow.game_over({'outcome': 'played', 'first_desync': 5000}, backend.run)
        self.assertTrue(wait_for(lambda: len(self.master.sent) == 3))
        final, more = self.master.sent[2], self.master.more[2]
        self.assertEqual((final['kind'], more['extra']), ('desync', {'tick': 5000}))
        self.assertEqual(more['report']['follows'], ['R-AB01', 'R-AB02'])
        self.assertFalse([name for name in more['files'] if 'census' in name])          # every one was sent before
        self.assertIn('runs/20261203-130000-lobby2/client2/engine-output.log', more['files'])
        self.assertTrue(wait_for(lambda: report.queued(backend.local) == []))   # its whole log went after it
        self.assertEqual(len(self.master.sent), 3)

    def test_the_verdict_while_part_1_is_made_keeps_the_report_sending(self):
        """12 Dec, the owner's game: the split rule's 'apart' came while part 1 was being made, the trouble lost its
        report='sending', and the page and the chat asked "Please send a report" for a report on its way already."""
        mock.patch.object(netplay.Flow, 'DESYNC_SETTLE_S', 5.0).start()
        flow, _backend = self.player(2)
        flow.client_line(2, SYNC_OUT)
        flow.client_line(2, SPLIT_APART)
        trouble = self.fields(flow)['trouble']
        self.assertEqual((trouble['report'], trouble['verdict']), ('sending', 'apart'))
        flow.desync_job.state = 'later'                                                # the master did not take it now
        self.assertEqual(flow.trouble_fields()['report'], 'later')
        flow.desync_job.state = 'off'                                                  # no report made: the page asks
        self.assertNotIn('report', flow.trouble_fields())
        flow.desync_job.cancel.set()

    def test_both_players_send_theirs_linked_to_the_game(self):
        one, _b1 = self.player(1)
        two, _b2 = self.player(2)
        one.relay_line('NATIVE_GATE DESYNC tick=5000 slots=2 first=5000 mismatches=1')   # the host's own relay
        two.client_line(2, SYNC_OUT)                                                      # the joiner's sync view
        self.assertTrue(wait_for(lambda: len(self.master.sent) >= 2))
        firsts = sorted((sent['slot'], sent['game'], sent['kind'], more['extra']['part'])
                        for sent, more in zip(self.master.sent, self.master.more))
        self.assertEqual(firsts[:2], [(1, GAME, 'desync', 1), (2, GAME, 'desync', 1)])
        for flow in (one, two):
            self.assertTrue(wait_for(lambda: flow.state.view()[3]['trouble'].get('report') == 'sent'))
            self.assertTrue(flow.desync_job.idle.wait(5))

    def test_turned_off_nothing_is_sent_and_the_page_asks(self):
        flow, _backend = self.player(2)
        flow.request('AUTOREPORT|0')
        flow.client_line(2, SYNC_OUT)
        self.assertEqual(self.fields(flow)['trouble'], {'kind': 'desync', 'tick': 5000})
        time.sleep(0.3)
        self.assertEqual(self.master.sent, [])
        self.assertIsNone(flow.desync_job)

    def test_turned_off_a_desync_sends_nothing_and_the_page_asks(self):
        self.send_on = False
        flow, backend = self.player(2)
        flow.client_line(2, SYNC_OUT)
        self.assertEqual(self.fields(flow)['trouble'], {'kind': 'desync', 'tick': 5000})   # no report state: the page asks
        flow.game_over({'outcome': 'desync', 'first_desync': 5000}, backend.run)
        time.sleep(0.3)
        self.assertEqual((self.master.sent, report.queued(backend.local)), ([], []))
        self.assertIsNone(flow.desync_job)

    def test_not_after_the_game(self):
        flow, _backend = self.player(2)
        flow.end_session({'outcome': 'played'})
        flow.lobby_news({'desync': {'tick': 5000, 'mismatches': 4}})                    # heard after the game
        self.assertEqual(self.fields(flow)['trouble'], {'kind': 'desync', 'tick': 5000})
        self.assertIsNone(flow.desync_job)

    def test_a_split_that_came_back_is_told_in_sync_and_its_whole_report_is_made(self):
        """31 Dec: told as out of sync, equal again later (kind=back): the page has it as a healed one; the report is that of
        any real desync, part 2 with it."""
        flow, backend = self.player(2)
        flow.client_line(2, SYNC_OUT)
        flow.client_line(2, SPLIT_APART)
        flow.client_line(2, '[=ERROR=] [X4LAN] SYNCVIEW_SPLIT kind=back start=5000 last=5300 steps=240')
        trouble = self.fields(flow)['trouble']
        self.assertEqual((trouble['verdict'], trouble['split']), ('healed', {'start': 5000, 'steps': 240, 'back': True}))
        backend.census(5400, 2, motion='7')
        backend.census(7200, 3, motion='7')
        self.assertTrue(wait_for(lambda: len(self.master.sent) == 2))
        self.assertEqual(self.master.more[1]['extra'], {'part': 2, 'tick': 5000})
        self.assertEqual(self.fields(flow)['trouble']['verdict'], 'healed')

    def test_a_split_that_matched_again_keeps_part_one_only_and_is_told_in_sync(self):
        """11 Dec, the owner's games: one step differed and the next was equal again; every PC still sent the whole X4 log
        and the census after it (and the host's a 54 MB desync save, the probe's side). Now part 1 only (the log window
        with the parts that differed, about 1 MB); the page and the chat read the verdict; a later real desync sends part 2."""
        flow, backend = self.player(2)
        flow.client_line(2, SYNC_OUT)
        flow.client_line(2, SPLIT_HEALED)
        self.assertTrue(wait_for(lambda: self.fields(flow)['trouble'].get('report') == 'sent'))
        self.assertEqual(self.fields(flow)['trouble'], {'kind': 'desync', 'tick': 5000, 'report': 'sent', 'code': 'R-AB01',
                                                        'verdict': 'healed', 'split': {'start': 5000, 'steps': 1}})
        backend.census(5400, 2, motion='7')
        backend.census(7200, 3, motion='7')
        time.sleep(1.5)                                                                # past DESYNC_AFTER_WAIT_S here
        self.assertEqual(len(self.master.sent), 1)                                     # no part 2
        flow.client_line(2, '[=ERROR=] [X4LAN] SYNCVIEW_SPLIT kind=checking start=9000 last=9000 steps=-')
        self.assertEqual(self.fields(flow)['trouble']['verdict'], 'healed')
        flow.client_line(2, SPLIT_APART.replace('5000', '9000'))                       # a later split stays apart
        self.assertTrue(wait_for(lambda: len(self.master.sent) == 2))
        self.assertEqual(self.master.more[1]['extra'], {'part': 2, 'tick': 5000})
        self.assertEqual(self.fields(flow)['trouble']['verdict'], 'apart')
        self.assertEqual(self.fields(flow)['trouble']['split'], {'start': 9000, 'steps': 62, 'why': 'stays'})
        self.assertTrue(any("matched again: the game is in sync" in line for line in self.logs), self.logs[-5:])

    def test_the_game_ends_before_part_one_the_game_end_report_has_it(self):
        mock.patch.object(netplay.Flow, 'DESYNC_SETTLE_S', 5.0).start()
        flow, backend = self.player(2)
        flow.client_line(2, SYNC_OUT)
        flow.end_session({'outcome': 'played'})
        backend.game_ended()
        flow.game_over({'outcome': 'played', 'first_desync': 5000}, backend.run)
        self.assertTrue(wait_for(lambda: self.master.sent))
        time.sleep(0.2)
        self.assertEqual(len(self.master.sent), 1)
        more = self.master.more[0]
        self.assertEqual((self.master.sent[0]['kind'], more['extra']), ('desync', {'tick': 5000}))
        self.assertIn('runs/20261203-130000-lobby2/client2/x4lan-census-0.txt', more['files'])
        self.assertEqual(flow.desync_job.state, 'final')

    def test_the_master_does_not_take_it_now_it_waits_in_the_queue(self):
        flow, backend = self.player(2)
        self.master.up = False
        flow.client_line(2, SYNC_OUT)
        self.assertTrue(wait_for(lambda: self.fields(flow)['trouble'].get('report') == 'later'))
        self.assertEqual(len(report.queued(backend.local)), 1)
        self.master.up = True
        flow.end_session({'outcome': 'played'})
        backend.game_ended()
        flow.game_over({'outcome': 'played', 'first_desync': 5000}, backend.run)
        self.assertTrue(wait_for(lambda: len(self.master.sent) == 2, timeout=15))   # part 1 from the queue, the end's
        parts = sorted((more['extra'] or {}).get('part', 0) for more in self.master.more)
        self.assertEqual(parts, [0, 1])

    def test_the_whole_x4_log_part_two_has_it_so_far_the_game_end_report_the_rest(self):
        flow, backend = self.player(2)
        flow.client_line(2, SYNC_OUT)
        flow.client_line(2, SPLIT_APART)
        self.assertTrue(wait_for(lambda: len(self.master.sent) == 1))
        backend.census(5400, 2, motion='7')
        backend.census(7200, 3, motion='7')
        self.assertTrue(wait_for(lambda: len(self.master.sent) == 2))
        self.assertTrue(flow.desync_job.idle.wait(10))
        live = self.master.whole_log('R-AB02', 'live/client2/engine-output.log.xz')
        self.assertIsNotNone(live)                                                       # part 2: the log so far
        self.assertIsNone(self.master.logs.get(('R-AB01', 'live/client2/engine-output.log.xz')))   # part 1: none
        info = self.master.logs[('R-AB02', 'live/client2/engine-output.log.xz')]['info']
        self.assertEqual((info['start'], info['rate'], info['token']), (0, netplay.Flow.DESYNC_RATE, 'k' * 32))
        with backend.log.open('a', encoding='utf-8', newline='') as more:                # X4 writes on
            more.write('[=ERROR=] [X4LAN] NATIVE_GATE EVENT_RNG tick=30600 seed=7\nlast row\n')
        flow.end_session({'outcome': 'played'})
        backend.game_ended()
        flow.game_over({'outcome': 'played', 'first_desync': 5000}, backend.run)
        name = 'runs/20261203-130000-lobby2/client2/engine-output.log.xz'
        self.assertTrue(wait_for(lambda: self.master.whole_log('R-AB03', name) is not None))
        rest = self.master.whole_log('R-AB03', name)
        self.assertEqual(self.master.logs[('R-AB03', name)]['info']['start'], info['end'])   # where part 2 stopped
        self.assertTrue(rest.endswith('EVENT_RNG tick=30600 seed=7\nlast row\n'))
        whole = report.Scrubber()
        self.assertEqual(live + rest, whole.apply(backend.log.read_bytes().decode('utf-8')))   # nothing lost, nothing twice
        self.assertTrue(wait_for(lambda: report.queued(backend.local) == []))

    def test_switched_off_between_the_parts_nothing_more_goes(self):
        for word in ('SENDALL|0', 'AUTOREPORT|0'):
            with self.subTest(word=word):
                self.tearDown()
                self.setUp()
                flow, backend = self.player(2)
                flow.client_line(2, SYNC_OUT)
                flow.client_line(2, SPLIT_APART)
                self.assertTrue(wait_for(lambda: len(self.master.sent) == 1))
                flow.request(word)
                backend.census(5400, 2, motion='7')
                backend.census(7200, 3, motion='7')
                self.assertTrue(wait_for(lambda: not flow.desync_job.thread.is_alive() if hasattr(flow.desync_job, 'thread') else flow.desync_job.idle.is_set()))
                time.sleep(0.5)
                self.assertEqual(len(self.master.sent), 1)
                self.assertEqual((self.master.logs, report.queued(backend.local)), ({}, []))   # nor does anything wait to go

    def test_switched_off_while_the_log_goes_it_stops_there(self):
        flow, backend = self.player(2)
        flow.client_line(2, SYNC_OUT)
        self.assertTrue(wait_for(lambda: len(self.master.sent) == 1))
        job, asked = flow.desync_job, []
        self.assertTrue(job.idle.wait(10))

        def send(path, entry, master, log, may_go=None, **_more):
            asked.append(may_go())
            flow.request('SENDALL|0')
            asked.append(may_go())
            return ('pending', 'R-1000')   # the zip went, its log did not
        with mock.patch.object(report, 'send_entry', send):
            self.assertEqual(flow.desync_part(job, 2, logs=True), ('sent', 'R-1000'))
            self.assertEqual(asked, [True, False])
            self.assertEqual(report.queued(backend.local), [])   # the rest is thrown away: nothing goes when it is switched on again
            self.assertIsNone(flow.desync_part(job, 2, logs=True))
        self.assertEqual(asked, [True, False])

    def test_turned_off_the_game_end_sends_nothing_a_report_by_hand_its_whole_log(self):
        flow, backend = self.player(2)
        flow.request('AUTOREPORT|0')
        flow.request('REPORT|0|session|it split')
        self.assertTrue(wait_for(lambda: self.fields(flow)['report'].get('state') == 'sent'))
        self.assertTrue(wait_for(lambda: self.master.whole_log('R-AB01', 'live/client2/engine-output.log.xz')))
        flow.end_session({'outcome': 'played'})
        backend.game_ended()
        flow.game_over({'outcome': 'played'}, backend.run)
        time.sleep(0.5)
        self.assertEqual(len(self.master.sent), 1)
        self.assertEqual(list(self.master.logs), [('R-AB01', 'live/client2/engine-output.log.xz')])
        self.assertEqual(report.queued(backend.local), [])

    def test_a_report_by_hand_during_the_game_has_the_census(self):
        flow, _backend = self.player(2)
        flow.request('AUTOREPORT|0')
        flow.request('REPORT|0|session|it split')
        self.assertTrue(wait_for(lambda: self.fields(flow)['report'].get('state') == 'sent'))
        files = self.master.more[0]['files']
        self.assertIn('live/client2/x4lan-census-t1800.txt', files)
        self.assertIn('live/client2/x4lan-census-t3600.txt', files)
        self.assertIn('2 census records', self.fields(flow)['report']['what'])

    def test_reporter_username_and_steam_user_sent_by_default_and_can_be_opted_out(self):
        self.assertEqual(netplay.parse_request('REPORTNAME|0'), netplay.Request('REPORTNAME', on=False))
        self.assertEqual(netplay.parse_request('REPORTNAME|1'), netplay.Request('REPORTNAME', on=True))
        self.assertEqual(netplay.request_text(netplay.Request('REPORTNAME', on=False)), 'REPORTNAME|0')
        flow, backend = self.player(2)
        backend.player_name = lambda: ('SteamPilot', 'steam')
        flow.publish_report_name()
        self.assertEqual(self.fields(flow)['report_name'], {'on': True, 'name': 'SteamPilot'})
        flow.log_identity(slot=2, role='join')
        self.assertTrue(any('netplay: identity steam=SteamPilot name=SteamPilot slot=2 role=join' in line for line in self.logs))
        # Default ON: live desync report includes username + steam_user in upload extra and report.json
        flow.client_line(2, SYNC_OUT)
        self.assertTrue(wait_for(lambda: len(self.master.sent) == 1))
        self.assertEqual((self.master.more[0]['extra'] or {}).get('player'), 'SteamPilot')
        self.assertEqual((self.master.more[0]['extra'] or {}).get('steam_user'), 'SteamPilot')
        self.assertEqual(self.master.more[0]['report'].get('player'), 'SteamPilot')
        self.assertEqual(self.master.more[0]['report'].get('steam_user'), 'SteamPilot')
        # Opt out: persisted in report-settings.json, omitted from subsequent reports
        flow.request('REPORTNAME|0')
        self.assertEqual(self.fields(flow)['report_name'], {'on': False, 'name': 'SteamPilot'})
        self.assertFalse(report.load_settings(backend.local)['report_name'])
        flow.request('REPORT|0|session|still broken')
        self.assertTrue(wait_for(lambda: len(self.master.sent) == 2))
        self.assertIsNone((self.master.more[1]['extra'] or {}).get('player'))
        self.assertIsNone((self.master.more[1]['extra'] or {}).get('steam_user'))
        self.assertNotIn('player', self.master.more[1]['report'])
        self.assertNotIn('steam_user', self.master.more[1]['report'])
        # Opt back in with distinct custom display name + Steam username: both are sent and logged. (The report before is through
        # for the flow a moment after the master has it: until then another press of Send report does nothing.)
        self.assertTrue(wait_for(lambda: self.fields(flow)['report'].get('state') == 'sent'))
        backend.player_name = lambda: ('CustomNick', 'page')
        backend.steam_username = lambda: 'SteamPilot'
        flow.log_identity(slot=2, role='host')
        self.assertTrue(any('netplay: identity steam=SteamPilot name=CustomNick slot=2 role=host' in line for line in self.logs))
        flow.request('REPORTNAME|1')
        self.assertTrue(report.load_settings(backend.local)['report_name'])
        flow.request('REPORT|0|session|re-enabled')
        self.assertTrue(wait_for(lambda: len(self.master.sent) == 3))
        self.assertEqual((self.master.more[2]['extra'] or {}).get('player'), 'CustomNick')
        self.assertEqual((self.master.more[2]['extra'] or {}).get('steam_user'), 'SteamPilot')
        self.assertEqual(self.master.more[2]['report'].get('player'), 'CustomNick')
        self.assertEqual(self.master.more[2]['report'].get('steam_user'), 'SteamPilot')


if __name__ == '__main__':
    unittest.main()
