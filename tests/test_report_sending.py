"""A report sent by hand on a player's bad line (row 299: 'seems bug report sometimes gets stuck on sending'): what its page says
while it is made and goes out, and that it always has an end and arrives once. The launcher's flow and its own client, a real
server on 127.0.0.1 behind bad_line.Line."""
import dataclasses
import io
import json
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
from bad_line import Line  # noqa: E402
from lockstep.launcher import masterclient, netplay, rejoin, report  # noqa: E402
from master_support import MasterCase, RELEASE  # noqa: E402
from test_report import make_local  # noqa: E402
from test_report_flow import GAME, Backend, wait_for  # noqa: E402

SIZE = 1_250_000   # of the zip: 1.2 MB with the logs


class WordOnTheReport(unittest.TestCase):
    """The word on a report is a sticky field, written by the report's thread. Whoever changes the page's lines meanwhile must not
    put an earlier word back: 'sending' would stand on the page although the report has long been there."""
    SENT = {'state': 'sent', 'code': 'R-9XWZ'}

    def state(self):
        state = netplay.State()
        state.set('session', ['You are player 2 of 2.'], code='K7QX')
        state.stick(report={'state': 'sending'})
        return state

    def test_a_phase_set_while_the_report_arrives_carries_the_new_word(self):
        state, clean = self.state(), netplay.clean_value
        def slow(value):   # the report's thread comes through while the other one prepares its fields
            if isinstance(value, dict) and 'ping' in value and state.sticky['report'] != self.SENT:
                state.stick(report=self.SENT)
            return clean(value)
        with mock.patch.object(netplay, 'clean_value', slow):
            state.set('session', ['two'], ping=38)
        self.assertEqual(state.view()[3]['report'], self.SENT)

    def test_a_job_that_waits_for_a_busy_server_leaves_the_word_alone(self):
        state = self.state()
        job = netplay.Job.__new__(netplay.Job)
        job.flow = types.SimpleNamespace(state=state, job=job, log=lambda text: None)
        job.cancelled, job.busy, job.ending = threading.Event(), None, False
        seen = []
        def sleep(seconds):
            seen.append(state.view()[2])
            state.stick(report=self.SENT)   # the report arrives while the job waits
        job.sleep = sleep
        self.assertTrue(job.while_busy(1))
        _stamp, phase, lines, fields = state.view()
        self.assertEqual(seen, [netplay.BUSY_LINES])
        self.assertEqual((phase, lines, fields['report'], fields['code']), ('session', ('You are player 2 of 2.',), self.SENT, 'K7QX'))

    def test_one_more_line_under_the_page_leaves_the_word_alone(self):
        state = self.state()
        flow, view = types.SimpleNamespace(state=state), state.view
        def viewed():
            seen = view()
            state.stick(report=self.SENT)   # between the reading and the writing
            return seen
        with mock.patch.object(state, 'view', viewed):
            netplay.Flow.note(flow, 'Windows Firewall asks: allow it.')
        _stamp, _phase, lines, fields = view()
        self.assertEqual((lines, fields['report']), (('You are player 2 of 2.', 'Windows Firewall asks: allow it.'), self.SENT))


class BadLine(MasterCase):
    def setUp(self):
        super().setUp()
        folder = tempfile.TemporaryDirectory(ignore_cleanup_errors=True)
        self.addCleanup(folder.cleanup)
        self.root = Path(folder.name)
        self.local = make_local(self.root, runs=2)
        self.logs, collect = [], report.collect

        def padded(sources, out, *args, **kwargs):   # a zip of a player's size: what the line has to carry
            manifest = collect(sources, out, *args, **kwargs)
            with zipfile.ZipFile(out, 'a') as archive:
                archive.writestr('pad.bin', os.urandom(SIZE))
            return manifest
        for where, name, value in ((report, 'collect', padded), (report, 'desktop_folder', lambda: self.root),
                                   (report, 'show_in_explorer', lambda path: None), (report, 'low_priority', lambda: None),
                                   (netplay.Flow, 'AUTO_SEND_POLL_S', 600), (netplay.Flow, 'REPORT_POLL_S', 600),
                                   (netplay, 'installed_launcher', lambda root=None: True), (rejoin, 'RESYNC_T0', [None])):
            self.patch(where, name, value)
        environment = mock.patch.dict('os.environ')
        environment.start()
        self.addCleanup(environment.stop)
        os.environ.pop(netplay.AUTO_REPORTS_VARIABLE, None)

    def patch(self, where, name, value):
        patcher = mock.patch.object(where, name, value, create=True)   # create: the same test on a launcher without the cure
        patcher.start()
        self.addCleanup(patcher.stop)

    def flow(self, port):
        self.backend = Backend(self.local)
        net = netplay.Network(masterclient=masterclient, nat=None, netifs=None, landisco=None)
        config = netplay.FlowConfig(kit=None, release=RELEASE, master_url=f'http://127.0.0.1:{port}')
        with mock.patch.object(netplay.hoststarts, 'Starts') as starts:
            starts.return_value.start.return_value = types.SimpleNamespace(rows=[], wait=lambda _t: None, refused={})
            flow = netplay.Flow(config, self.backend, net=net, log=self.logs.append)
        flow.game_seen(GAME, 2, 3, 'join')
        return flow

    def shown(self, flow):
        return flow.state.view()[3].get('report') or {}

    def ends(self, flow, state, seconds):
        self.assertTrue(wait_for(lambda: self.shown(flow).get('state') == state, seconds), (self.shown(flow), self.logs[-4:]))
        return self.shown(flow)

    def there(self):
        return [row['kind'] for row in self.master.reports.rows if row['kind'] != 'log']   # without the whole logs behind them

    def queue(self):
        return [entry for _path, entry in report.queued(self.local) if entry and entry.get('manual') and not entry.get('code')]


class Page(BadLine):
    def test_a_slow_line_the_page_says_how_far_it_is(self):
        with Line(self.port, up=100_000, held=64 * 1024) as way:   # (Windows itself takes some 600 KB of the 1.2 MB at once)
            flow = self.flow(way.port)
            seen, ahead = [], []

            def look():
                shown = self.shown(flow)
                if shown and (not seen or seen[-1] != shown):
                    seen.append(shown)
                    if shown.get('step') == 'sending':
                        ahead.append(float(shown['sent']) * report.MIB - way.carried['up'])
                return shown.get('state') == 'sent'
            flow.request('REPORT|0|session|it froze')
            self.assertTrue(wait_for(look, 40), (seen, self.logs[-4:]))
        steps = [shown.get('step') for shown in seen]
        self.assertEqual([step for at, step in enumerate(steps) if step != (steps[at - 1] if at else '')],
                         ['making', 'sending', 'answer', None], steps)
        numbers = [float(shown['sent']) for shown in seen if shown.get('step') == 'sending']
        self.assertGreaterEqual(len(numbers), 3)
        self.assertEqual(numbers, sorted(numbers))
        self.assertEqual({shown['size'] for shown in seen if 'size' in shown}, {'1.2'})
        self.assertLess(max(ahead), 700_000)   # what the page calls out is out, but for a small rest in this PC's buffer
        self.assertEqual((self.there(), self.queue()), (['session'], []))

    def test_the_numbers_come_once_a_second_at_most(self):
        with Line(self.port, up=300_000, held=64 * 1024) as way:
            flow = self.flow(way.port)
            words, stick = [], flow.state.stick

            def counted(**fields):
                if 'report' in fields:
                    words.append(time.monotonic())
                stick(**fields)
            flow.state.stick = counted
            began = time.monotonic()
            flow.request('REPORT|0|manual|')
            self.ends(flow, 'sent', 40)
        self.assertLess(len(words), 6 + (time.monotonic() - began) / netplay.Flow.REPORT_TOLD_S)

    def test_a_second_press_is_answered_in_words(self):
        with Line(self.port, up=300_000, held=64 * 1024) as way:
            flow = self.flow(way.port)
            flow.request('REPORT|0|manual|')
            flow.request('REPORT|0|manual|')
            self.assertTrue(self.shown(flow).get('again'), self.shown(flow))
            self.ends(flow, 'sent', 40)
            self.assertNotIn('again', self.shown(flow))
        self.assertEqual(self.there(), ['manual'])

    def test_a_clipboard_that_stands_still_keeps_no_page_waiting(self):
        """Windows asks the program that filled the clipboard last before it takes something new; a hung one does not answer."""
        flow, free = self.flow(self.port), threading.Event()
        self.addCleanup(free.set)
        self.backend.clipboard_set = lambda text: free.wait(60)
        flow.request('REPORT|0|manual|')
        self.ends(flow, 'sent', 15)
        self.assertTrue(wait_for(lambda: not flow.report_busy, 5))


class End(BadLine):
    """Every report has an end on the page, none is lost, and none arrives twice."""

    def sent_later(self, flow):
        """The line is good again: the queue sends what it has, and the server has the report once."""
        flow.config = dataclasses.replace(flow.config, master_url=f'http://127.0.0.1:{self.port}')
        flow.send_auto_queue()
        self.assertEqual((len(self.there()), self.queue()), (1, []), self.logs[-4:])

    def test_a_line_that_stands_still(self):
        self.patch(masterclient, 'SEND_STALL_S', 1)
        with Line(self.port, up=300_000, held=64 * 1024) as way:
            flow = self.flow(way.port)
            flow.request('REPORT|0|manual|')
            self.assertTrue(wait_for(lambda: way.carried['up'] > 300_000))
            way.cut(3600, dead=True)
            self.ends(flow, 'kept', 15)
        self.assertEqual((self.there(), len(self.queue())), ([], 1))
        self.sent_later(flow)
        self.assertRegex(self.shown(flow)['code'], 'R-')

    def test_a_server_that_stands_still_behind_the_last_byte(self):
        """It has the report and says nothing: the page has its end, and the queue asks before it sends the report again."""
        self.patch(masterclient, 'HAND_ANSWER_S', 1)
        self.patch(masterclient, 'drain_s', lambda *_args: 0)
        store, free = self.master.reports.store, threading.Event()
        self.addCleanup(free.set)

        def silent(*args, **kwargs):
            meta = store(*args, **kwargs)
            free.wait(60)
            return meta
        self.patch(self.master.reports, 'store', silent)
        self.patch(masterclient, 'SEND_STALL_S', 1)
        flow = self.flow(self.port)
        flow.request('REPORT|0|manual|')
        self.ends(flow, 'kept', 15)
        self.assertTrue(wait_for(lambda: self.there() == ['manual']))
        self.sent_later(flow)
        self.assertTrue([row for row in self.logs if 'at the server already' in row])
        self.assertEqual(self.shown(flow), {'state': 'there'})   # no 'goes by itself' for good

    def test_a_server_that_never_answers(self):
        """All of it is out and lost on the way: nobody can know, the queue asks, the server has none of it: it goes again."""
        self.patch(masterclient, 'SEND_STALL_S', 1)
        self.patch(masterclient, 'drain_s', lambda *_args: 0)
        with Line(self.port, held=64 << 20) as way:
            flow = self.flow(way.port)
            ask = flow.master

            def then_cut(*args):
                answer = ask(*args)
                way.cut(3600)
                return answer
            flow.master = then_cut
            self.patch(masterclient, 'HAND_ANSWER_S', 1)
            flow.request('REPORT|0|manual|')
            self.ends(flow, 'kept', 20)
        self.assertEqual((self.there(), [bool(entry.get('unsure')) for entry in self.queue()]), ([], [True]))
        self.sent_later(flow)

    def test_a_line_that_would_need_too_long(self):
        self.patch(report, 'HAND_S', 1)
        self.patch(report, 'HAND_MORE_S', 0)
        with Line(self.port, up=100_000, held=64 * 1024) as way:
            flow = self.flow(way.port)
            flow.request('REPORT|0|manual|')
            shown = self.ends(flow, 'kept', 8)
        self.assertTrue(shown['slow'])
        self.assertRegex(shown['why'], r'^0\.\d of 1\.\d MB in 0 minutes$')
        self.assertEqual((self.there(), len(self.queue())), ([], 1))   # half a file is none there
        self.sent_later(flow)
        self.assertEqual(self.shown(flow)['state'], 'sent')            # the page has the code now

    def test_a_launcher_that_ends_in_the_middle_leaves_it_in_the_queue(self):
        with Line(self.port, up=200_000, held=64 * 1024) as way:
            flow = self.flow(way.port)
            flow.request('REPORT|0|manual|')
            self.assertTrue(wait_for(lambda: way.carried['up'] > 100_000))
            self.assertEqual(len(self.queue()), 1)
            client = masterclient.MasterClient(f'http://127.0.0.1:{self.port}')
            self.assertEqual(report.send_queue(self.local, client, log=self.logs.append), [])   # its own sender has it
            again = self.flow(self.port)                                                          # the next start
            self.assertEqual(self.shown(again), {'state': 'kept', 'waiting': True})
            self.ends(flow, 'sent', 40)
        self.assertEqual((self.there(), self.queue()), (['manual'], []))
        report.send_queue(self.local, client, log=self.logs.append, now=time.time() + 3 * report.HAND_HELD_S)
        self.assertEqual(self.there(), ['manual'])

    def test_a_report_the_server_never_takes_is_on_the_desktop(self):
        def no(*_args, **_kwargs):
            raise masterclient.MasterError('too_large', 'a report has at most 20 MB', 413)
        self.patch(masterclient.MasterClient, 'send_report', no)
        flow = self.flow(self.port)
        flow.request('REPORT|0|manual|')
        shown = self.ends(flow, 'saved', 15)
        self.assertTrue((self.root / shown['name']).is_file())
        self.assertEqual(self.queue(), [])


class Rules(unittest.TestCase):
    def test_how_long_it_may_go(self):
        mb = report.MIB
        for size, speed, through in ((10.6, 34, True), (12.4, 44, True), (6.7, 80, True), (10.0, 10, False), (20, 34, False)):
            total, ended = int(size * mb), ''
            for second in range(1, 1000):
                sent = min(total, second * speed * 1024)
                ended = report.Hand.limit(sent, total, second) if sent < total else ''
                if ended or sent == total:
                    break
            self.assertEqual(not ended, through, (size, speed, second, ended))
        self.assertTrue(report.Hand.limit(99, 100, report.HAND_END_S + 1))   # the last percent of a line that only drips
        self.assertLess(report.HAND_END_S, report.HAND_HELD_S)
        self.assertLess(masterclient.ZIP_END_S, report.CLAIM_STALE_S)        # no other launcher sends it meanwhile

    def test_the_launchers_own_pieces_stand_back(self):
        slept = []
        own = masterclient.Throttled(io.BytesIO(bytes(5000)), 1 << 20, sleep=slept.append)
        queued = masterclient.Counted(io.BytesIO(bytes(5000)), 5000, sleep=slept.append)
        hand = masterclient.Counted(io.BytesIO(bytes(5000)), 5000, report.Hand(env={}), sleep=slept.append)
        with report.BY_HAND:
            self.assertEqual([len(own.read(4096)), len(queued.read(4096)), len(hand.read(4096))], [64, 64, 4096])
            self.assertEqual(slept, [2.0, 2.0])
        self.assertEqual([len(own.read(4096)), len(queued.read(4096))], [4096, 4096])

    def test_a_tests_slow_line(self):
        now = [0.0]

        def sleep(seconds):
            now[0] += seconds
        slow = masterclient.Counted(io.BytesIO(bytes(9000)), 9000, report.Hand(env={report.RATE_VARIABLE: '3000'}),
                                    clock=lambda: now[0], sleep=sleep)
        blocks = []
        while not blocks or blocks[-1]:
            blocks.append(len(slow.read(1 << 18)))
        self.assertEqual((max(blocks), sum(blocks), round(now[0], 3)), (1024, 9000, 3.0))   # in small blocks: the server gives a silent line 30 s

    def test_a_zip_of_the_queue_has_an_end_too(self):
        now = [0.0]
        queued = masterclient.Counted(io.BytesIO(bytes(5000)), 5000, clock=lambda: now[0])
        queued.read(1000)
        now[0] = masterclient.ZIP_END_S + 1
        self.assertRaises(masterclient.SlowLine, queued.read, 1000)

    def test_asked_whether_it_arrived(self):
        now, rows = time.time(), []
        master = types.SimpleNamespace(game_reports=lambda game: rows)
        entry = {'unsure': [now - 100, now - 60], 'meta': {'game': GAME, 'slot': 2, 'kind': 'manual'}}
        for row, there in (({'slot': 2, 'kind': 'manual', 'age_s': 80}, True), ({'slot': 1, 'kind': 'manual', 'age_s': 80}, False),
                           ({'slot': 2, 'kind': 'ended', 'age_s': 80}, False), ({'slot': 2, 'kind': 'manual', 'age_s': 300}, False),
                           ({'slot': 2, 'kind': 'manual', 'age_s': 5}, False)):
            rows[:] = [row]
            self.assertEqual(report.arrived(master, entry, now), there, row)
        rows[:] = [{'slot': 2, 'kind': 'manual', 'age_s': 80}]
        self.assertFalse(report.arrived(master, {'meta': entry['meta']}, now))                        # no doubt, no question
        self.assertFalse(report.arrived(master, {**entry, 'meta': {'slot': 2, 'kind': 'manual'}}, now))   # no game

    def test_a_zip_somebody_has_open_is_not_sent_again(self):
        with tempfile.TemporaryDirectory() as folder:
            made = Path(folder) / 'made.zip'
            made.write_bytes(b'PK')
            kept = report.keep_manual(folder, made, {'game': GAME}, None, held=60)
            with mock.patch.object(report, 'drop', lambda path: None):
                report.let_go(kept, code='R-AB01')
            self.assertEqual(json.loads(kept.with_suffix('.json').read_text(encoding='utf-8'))['code'], 'R-AB01')
            master = types.SimpleNamespace(send_report=lambda *_a, **_k: self.fail('sent again'))
            report.send_queue(folder, master, log=lambda _t: None, now=time.time() + 3600)
            self.assertEqual(report.queued(folder), [])


if __name__ == '__main__':
    unittest.main()
