"""Many players behind one internet address before the Start, against the real lobby server on 127.0.0.1 and the real client,
30 Dec 2026. The server takes so many requests a second from an address; eight launchers in one house asked more, one was
told 'slow down' for longer than his launcher waited, and that ended the start for everybody. No X4 runs."""
import sys
import threading
import time
import types
import unittest
from pathlib import Path
from unittest import mock

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / 'src'))
sys.path.insert(0, str(Path(__file__).resolve().parent))
from lockstep.launcher import masterclient, netjoin, netplay  # noqa: E402
from lockstep.master.limits import MasterLimits  # noqa: E402
from master_support import RELEASE, MasterCase, sha256  # noqa: E402

SAVE = b'save' * 5000
ERRORS = (masterclient.MasterError,)


class Asks(netjoin.JoinJob):
    """A joiner's job that does only what the test gives it, in the job's own thread."""
    def run(self):
        self.show('preparing', 'Downloading the session...', progress={'what': 'download', 'done': 0.0})
        self.got = self.what(self)
        self.page_after = self.flow.state.view()[2]


class Crowded(MasterCase):
    hook, limits = False, MasterLimits(requests_per_s=2, requests_burst=4)

    def setUp(self):
        super().setUp()
        for name, value in (('SLOW_DOWN_WAITS_S', (0.02,) * 3), ('BUSY_WAITS_S', (0.1, 0.2))):
            patcher = mock.patch.object(masterclient, name, value)
            patcher.start()
            self.addCleanup(patcher.stop)
        self.url, self.rows, self.pages = f'http://127.0.0.1:{self.port}', [], []
        host = masterclient.MasterClient(self.url)
        self.game = host.create_game('Friday', False, RELEASE, 2, 'c' * 64, want='relay')
        save = Path(self.tmp.name) / 'session-save.xml.gz'
        save.write_bytes(SAVE)
        host.upload(self.game['game_id'], self.game['secret'], save.name, save)
        flow = types.SimpleNamespace(config=netplay.FlowConfig(kit=None, release=RELEASE, master_url=self.url), job=None,
                                     net={'masterclient': masterclient}, state=netplay.State(), log=self.rows.append,
                                     ended=lambda job: None,
                                     failed=lambda job, lines, report=True: self.pages.append(('failed', *lines)),
                                     refusals=netplay.Refusals(self.rows.append))
        flow.while_busy = types.MethodType(netplay.Flow.while_busy, flow)
        real, say = flow.state.set, flow.state.say
        flow.state.set = lambda phase, lines, **fields: (self.pages.append(tuple(lines)), real(phase, lines, **fields))
        flow.state.say = lambda lines, only=None: (self.pages.append(tuple(lines)), say(lines, only=only))   # the wait's own words
        self.flow, self.quiet = flow, threading.Event()
        self.addCleanup(self.quiet.set)

    def crowd(self, seconds):
        """The others behind the address: they ask far more often than the server takes, for so long."""
        end, drained = time.monotonic() + seconds, threading.Event()

        def ask():
            while time.monotonic() < end and not self.quiet.is_set():
                if self.call('GET', '/api/v1/health').status == 429:
                    drained.set()
                time.sleep(0.005)
        threading.Thread(target=ask, daemon=True).start()
        self.assertTrue(drained.wait(5))

    def job(self, what):
        job = Asks(self.flow, types.SimpleNamespace(kind='JOINCODE'))
        job.what, job.got, self.flow.job = what, None, job
        return job.start()

    def fetched(self, job):
        master, _ = netplay.Flow.master(self.flow)
        dest = Path(self.tmp.name) / 'joined' / 'session-save.xml.gz'
        job.fetch_clean(dest.name, dest, lambda: master.download(
            self.game['game_id'], self.game['host_ticket'], dest.name, dest, sha256(SAVE), len(SAVE)), ERRORS)
        return dest.read_bytes()

    def test_a_download_begins_once_the_address_is_heard_again(self):
        self.crowd(1.5)
        job = self.job(self.fetched)
        job.thread.join(15)
        self.assertEqual(job.got, SAVE, (self.pages[-3:], self.rows))
        self.assertIn(netplay.BUSY_LINES, self.pages)                             # the page said why it stood still
        self.assertEqual(job.page_after, ('Downloading the session...',))         # and shows again what it showed
        self.assertEqual(sum('refuses this address' in row for row in self.rows), 1, self.rows)

    def test_the_wait_has_an_end_and_says_so(self):
        self.crowd(20)
        with mock.patch.object(netplay, 'BUSY_S', 0.5), mock.patch.object(netplay, 'BUSY_OVER_S', 60):
            job = self.job(lambda job: job.fetch_clean('session-save.xml.gz', Path(self.tmp.name) / 'x', self.asks_once(), ERRORS))
            job.thread.join(15)
        self.assertFalse(job.alive())
        self.assertEqual(self.pages[-1][0], 'failed', self.pages[-3:])
        self.assertIn('too busy for this address', self.pages[-1][1])

    def asks_once(self):
        client = masterclient.MasterClient(self.url)
        client.while_busy = self.flow.while_busy
        return client.health

    def test_a_cancel_ends_the_wait(self):
        self.crowd(20)
        job = self.job(lambda job: self.asks_once()())
        end = time.monotonic() + 5
        while netplay.BUSY_LINES not in self.pages and time.monotonic() < end:
            time.sleep(0.02)
        self.assertIn(netplay.BUSY_LINES, self.pages)
        job.cancel()
        job.thread.join(5)
        self.assertFalse(job.alive())
        self.assertNotIn('failed', [page[0] for page in self.pages])

    def test_a_job_that_failed_does_not_wait_to_say_goodbye(self):
        """Its place is given back in the cleanups; minutes of waiting there would cover the page's word on what failed."""
        self.crowd(20)

        def fails(job):
            job.on_end(self.asks_once())
            raise netplay.JobFailed('No place is free.')
        job = self.job(fails)
        job.thread.join(5)
        self.assertFalse(job.alive())
        self.assertEqual(self.pages[-1], ('failed', 'No place is free.'))

    def test_the_threads_beside_the_job_keep_their_own_clock(self):
        """The lobby's watch, the beats and the steps give up after the short waits, and none of them writes on the page."""
        self.crowd(20)
        go = threading.Event()
        self.job(lambda job: go.wait(10))
        with self.assertRaises(masterclient.MasterError) as refused:
            self.asks_once()()
        go.set()
        self.assertTrue(refused.exception.slow_down)
        self.assertNotIn(netplay.BUSY_LINES, self.pages)

    def test_the_log_has_a_row_at_the_first_refusal_and_the_number_at_the_start(self):
        """The short waits alone write nothing else: a game that came through did not say whether it had met a refusal."""
        def rows():
            return [row for row in self.rows if 'refused' in row]
        master, _ = netplay.Flow.master(self.flow)
        self.assertEqual(rows(), [])
        self.crowd(20)
        for _ in range(2):
            with self.assertRaises(masterclient.MasterError):   # no job asks
                master.health()
        self.assertEqual(len(rows()), 1, self.rows)
        self.flow.refusals.at_start()
        many = 2 * (len(masterclient.SLOW_DOWN_WAITS_S) + 1)     # each call gives up behind its last short wait
        self.assertTrue(rows()[-1].endswith(f': {many}'), rows())
        self.flow.refusals.at_start()                            # the next Start counts anew, and says 0 as well
        self.assertTrue(rows()[-1].endswith(': 0'), rows())


class AsksLess(unittest.TestCase):
    """Whoever only looks at the lobby or tells how far his download is asks less often while the server refuses the address."""
    def client(self, refused):
        client = masterclient.MasterClient('http://127.0.0.1:9')
        client.refused_at = time.monotonic() if refused else None
        return client

    def test_a_refusal_counts_for_a_minute(self):
        client = self.client(False)
        self.assertFalse(client.crowded())
        answers = [masterclient.MasterError('rate_limited', 'too many requests from your address; slow down', 429), {'ok': True}]

        def once(request, timeout=None):
            answer = answers.pop(0)
            if isinstance(answer, Exception):
                raise answer
            return answer
        client._open_once = once
        with mock.patch.object(masterclient.time, 'sleep'):
            client._open(client._request('GET', '/health'))
        self.assertTrue(client.crowded())
        client.refused_at -= masterclient.CROWDED_S
        self.assertFalse(client.crowded())

    def pause(self, refused, ready, state='lobby'):
        watch = types.SimpleNamespace(client=self.client(refused))
        return netplay.LobbyWatch.pause(watch, {'state': state, 'players': [{'slot': 1, 'host': True, 'ready': False}, *(
            {'slot': k, 'host': False, 'ready': is_ready} for k, is_ready in enumerate(ready, 2))]})

    def test_the_lobby_is_looked_at_after_a_pause(self):
        self.assertEqual(self.pause(False, [True, False]), 0)
        low, high = netplay.LOBBY_CROWDED_S
        self.assertTrue(low <= self.pause(True, [True, False]) <= high)

    def test_the_start_is_heard_at_once_when_everybody_is_ready(self):
        self.assertEqual(self.pause(True, [True, True]), 0)
        for state in ('started', 'ended'):   # as before
            self.assertEqual(self.pause(True, [False], state), netplay.LOBBY_PAUSE_S[state])

    def told(self, refused):
        now, sent = [0.0], []
        sender = netplay.StepSender(sent.append, inline=True, clock=lambda: now[0], client=self.client(refused))
        for second in range(13):
            now[0] = float(second)
            sender.put('download', done=second / 100)
        sender.put('overlay')          # a new kind of step goes at once, as before
        return [step.get('done') for step in sent if step['what'] == 'download'], sent[-1]['what']

    def test_the_steps_are_told_less_often(self):
        every = netplay.STEP_EVERY_S
        self.assertEqual(self.told(False), ([k / 100 for k in range(0, 13, 2)], 'overlay'))
        self.assertEqual((every, self.told(True)), (1.5, ([0.0, 0.06, 0.12], 'overlay')))


if __name__ == '__main__':
    unittest.main()
