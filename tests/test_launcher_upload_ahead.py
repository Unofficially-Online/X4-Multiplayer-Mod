"""The upload ahead of a resync (nethost.PreUpload: the continued game made and uploaded while the host's X4 still leaves the
round before) against the real master on 127.0.0.1 and the real client, 24 Dec 2026. The game made ahead has the old join
code at once, so the other players are in it long before the host comes to take it. When the host threw it away and made
another one, they were told "The game is gone", or the new game got another code and they never found it. No X4 runs."""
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
from lockstep.launcher import masterclient, nethost, netjoin, netkeep, netkit, netplay, rejoin  # noqa: E402
from lockstep.master.limits import MasterLimits  # noqa: E402
import netplay_fakes as fakes  # noqa: E402
import test_launcher_netplay as flows  # noqa: E402
from master_support import RELEASE, MasterCase  # noqa: E402

LIMITS = MasterLimits(requests_per_s=500, requests_burst=2000, creates_per_minute=600, joins_per_minute=600, codes_per_minute=6000)


class Client(masterclient.MasterClient):
    """The real client; hold['create' or 'upload'] keeps that call back until it is set, in the thread that makes it."""
    def __init__(self, url):
        super().__init__(url, timeout=10)
        self.hold, self.at = {}, {'create': threading.Event(), 'upload': threading.Event()}

    def wait(self, what):
        self.at[what].set()
        if what in self.hold:
            self.hold[what].wait(10)

    def create_game(self, name, public, release, players_max, session_sha256='', continues=None, **fields):
        self.wait('create')
        return super().create_game(name, public, release, players_max, session_sha256, continues=continues, **fields)

    def upload(self, *args, **fields):
        self.wait('upload')
        return super().upload(*args, **fields)


class HostSide(MasterCase):
    """What the host throws away is gone from the master before it makes the next game; what is still good is taken."""
    hook, limits = False, LIMITS

    def setUp(self):
        super().setUp()
        self.addCleanup(netkeep.drop_all)
        self.addCleanup(nethost.cancel_pre_upload)
        self.root, self.logs_here = Path(self.tmp.name), []
        self.client = masterclient.MasterClient(f'http://127.0.0.1:{self.port}', timeout=10)
        self.old = self.client.create_game('Friday', False, RELEASE, 2, 'c' * 64, want='relay')
        self.client.resync(self.old['game_id'], self.old['secret'], '2:-:-:-')
        self.client.delete(self.old['game_id'], self.old['secret'])
        self.files = fakes.make_session(self.root / 'session')
        netkeep.park(netkeep.Kept((47200, 47200), None, None, lambda m: None, reach={}, echo=(True, 12), pings={}))

    def ahead(self, **hold):
        client = Client(f'http://127.0.0.1:{self.port}')
        client.hold = hold
        kit = types.SimpleNamespace(gate_dll=None, release=RELEASE, kind='checkout')
        config = netplay.FlowConfig(kit=kit, release=RELEASE, master_url='http://127.0.0.1', port=47200, vlan_path=False)
        for name, value in (('milestone_session', self.files), ('session_unlimited', self.files)):
            patcher = mock.patch.object(netkit, name, return_value=value)
            patcher.start()
            self.addCleanup(patcher.stop)
        pre = nethost.start_pre_upload(
            config=config, net={'masterclient': masterclient}, master_fn=lambda: (client, ''), work_dir=self.root / 'work',
            saved={'save': self.files.snapshot, 'players': 2, 'game_name': 'Friday', 'names': {}}, chat_name='',
            request=netplay.parse_request('CONTINUE|0|0123456789abcdef|Friday|slot=1'),
            rejoin_info={'game_id': self.old['game_id'], 'secret': self.old['secret']}, log=self.logs_here.append)
        return client, pre

    def key(self, name='Friday'):
        return nethost.pre_upload_match_key(self.files, name, False, 2, (), False, 1, self.old['game_id'], False, None)

    def second(self):
        """The game the host makes after it threw the one made ahead away."""
        return self.client.create_game('Friday', False, RELEASE, 2, 'c' * 64, want='relay',
                                       continues={'game_id': self.old['game_id'], 'secret': self.old['secret']})

    def holds(self, code):
        try:
            return self.client.code(code)['game_id']
        except masterclient.MasterError as error:
            return error.status

    def test_thrown_away_while_its_upload_runs_the_next_game_keeps_the_code(self):
        go = threading.Event()
        client, pre = self.ahead(upload=go)
        self.assertTrue(client.at['upload'].wait(5), self.logs_here)
        self.assertEqual(self.holds(self.old['code']), pre.game['game_id'])   # the players find it by the old code already
        self.assertIsNone(nethost.take_pre_upload(self.key('Saturday'), log=self.logs_here.append))
        self.assertEqual(self.holds(self.old['code']), 404)
        new = self.second()
        self.assertEqual((new['code'], self.holds(self.old['code'])), (self.old['code'], new['game_id']))
        go.set()
        self.assertTrue(pre.done.wait(5))
        self.assertEqual(self.holds(self.old['code']), new['game_id'])
        self.assertIn('(name): thrown away', ' '.join(self.logs_here))
        self.assertFalse((self.root / 'work/pre-upload').exists())

    def test_thrown_away_while_the_master_makes_it(self):
        go = threading.Event()
        client, pre = self.ahead(create=go)
        self.assertTrue(client.at['create'].wait(5), self.logs_here)
        threading.Timer(0.3, go.set).start()
        nethost.cancel_pre_upload()
        self.assertEqual((pre.done.is_set(), self.holds(self.old['code'])), (True, 404))
        self.assertEqual(self.second()['code'], self.old['code'])

    def test_however_long_the_host_needed_a_game_that_is_there_is_taken(self):
        _, pre = self.ahead()
        self.assertTrue(pre.done.wait(5))
        real = time.monotonic
        with mock.patch.object(nethost.time, 'monotonic', lambda: real() + 3600):
            taken = nethost.take_pre_upload(self.key(), log=self.logs_here.append)
        self.assertIs(taken, pre, self.logs_here)
        self.assertEqual(self.holds(self.old['code']), pre.game['game_id'])
        pre.heartbeat.stop()

    def test_a_game_the_master_lost_is_not_taken(self):
        _, pre = self.ahead()
        self.assertTrue(pre.done.wait(5) and pre.ok, self.logs_here)
        self.client.delete(pre.game['game_id'], pre.game['secret'])
        self.assertIsNone(nethost.take_pre_upload(self.key(), log=self.logs_here.append))
        self.assertEqual(self.second()['code'], self.old['code'])

    def test_the_log_says_how_the_save_went(self):
        _, pre = self.ahead()
        self.assertTrue(pre.done.wait(5) and pre.ok, self.logs_here)
        size = self.files.snapshot.stat().st_size
        rows = [line for line in self.logs_here if line.startswith('resync: the save went ')]
        self.assertEqual(len(rows), 1, self.logs_here)
        self.assertRegex(rows[0], rf'^resync: the save went .+: {size} -> \d+ bytes, sent in \d+\.\d s \(\d+\.\d Mbit/s\)$')

    def test_the_log_says_why_nothing_went_ahead(self):
        netkeep.drop_all()
        _, pre = self.ahead()
        self.assertTrue(pre.done.wait(5))
        self.assertFalse(pre.ok)
        self.assertIn('resync: nothing is uploaded ahead (the ports of the round before are not kept): the continue uploads normally',
                      self.logs_here)

    def asked(self, rejoin, answers):
        """What Flow.master gives a host whose round begins while the server's health answers so: (a client or None, times asked)."""
        left, asked = list(answers), []

        def health(client):
            asked.append(client.timeout)
            if not left.pop(0):
                raise masterclient.MasterError('unreachable', 'timed out', 0)
        flow = types.SimpleNamespace(config=netplay.FlowConfig(kit=None, release=RELEASE, master_url='http://127.0.0.1', rejoin=rejoin),
                                     log=self.logs_here.append, net={'masterclient': masterclient}, state=mock.Mock(), job=None,
                                     while_busy=lambda seconds: False, refusals=netplay.Refusals(print))
        job = nethost.HostJob(flow, types.SimpleNamespace(kind='CONTINUE', players=2))
        with mock.patch.object(masterclient.MasterClient, 'health', health), mock.patch.object(netplay, 'MASTER_ASK_GAP_S', 0):
            return netplay.Flow.master(flow, job.ask_master)[0], len(asked)

    def test_a_server_slow_to_answer_does_not_part_the_players(self):
        """Without it the host of the round behind a resync played on the LAN, and nobody found him."""
        rejoin = {'game_id': self.old['game_id'], 'secret': self.old['secret'], 'mode': 'direct'}
        client, times = self.asked(rejoin, [False, False, True])
        self.assertEqual((client is not None, times), (True, 3))
        with mock.patch.object(nethost, 'SERVER_SILENT_S', 0):
            self.assertEqual(self.asked(rejoin, [False] * 3), (None, 3))    # it is really gone: the others come to this PC
            client, times = self.asked(dict(rejoin, mode='relay'), [False] * 20 + [True])
        self.assertEqual((client is not None, times), (True, 21))           # they come through the server alone: no other road
        self.assertEqual(self.asked(None, [False]), (None, 1))              # a first start: the LAN at once, as before
        self.assertEqual(self.asked({'game_id': 'lan', 'secret': ''}, [False]), (None, 1))   # a LAN game's resync too

    def test_too_many_questions_are_no_answer_and_a_refusal_is(self):
        job = nethost.HostJob(types.SimpleNamespace(config=netplay.FlowConfig(kit=None, release=RELEASE, rejoin={
            'game_id': self.old['game_id'], 'secret': self.old['secret'], 'mode': 'direct'}), log=self.logs_here.append,
            net={'masterclient': masterclient}, state=mock.Mock(), job=None), types.SimpleNamespace(kind='CONTINUE', players=2))
        with mock.patch.object(netplay, 'MASTER_ASK_GAP_S', 0):
            for status, answers in ((429, 2), (408, 2), (503, 2), (403, 1)):
                question = mock.Mock(side_effect=[masterclient.MasterError('no', 'not now', status), {'version': 1}])
                try:
                    job.ask_master(mock.Mock(), question)
                except masterclient.MasterError as error:
                    self.assertEqual(error.status, 403)
                self.assertEqual(question.call_count, answers, status)

    def test_it_is_not_asked_while_the_save_is_on_its_way(self):
        rejoin, go = {'game_id': self.old['game_id'], 'secret': self.old['secret']}, threading.Event()
        client, pre = self.ahead(upload=go)
        self.assertTrue(client.at['upload'].wait(5), self.logs_here)
        found, times = self.asked(rejoin, [])
        self.assertEqual((found is not None, times), (True, 0))
        go.set()
        self.assertTrue(pre.done.wait(5) and pre.ok, self.logs_here)
        self.assertEqual(self.asked(rejoin, [])[1], 0)
        nethost.cancel_pre_upload()                                          # thrown away: it says nothing about the server any more
        self.assertEqual(self.asked(rejoin, [True])[1], 1)

    def given_up(self):
        """The next round's host job, cancelled at its start; what it undoes at its end is still to be called."""
        flow = types.SimpleNamespace(config=netplay.FlowConfig(kit=None, release=RELEASE, rejoin={'game_id': self.old['game_id']}),
                                     log=self.logs_here.append, log_identity=lambda **_: None)
        job = nethost.HostJob(flow, types.SimpleNamespace(kind='CONTINUE', players=2))
        with mock.patch.object(nethost, 'lobby_only_check', lambda *_: None), \
                mock.patch.object(nethost.HostJob, 'own_slot', side_effect=netplay.Cancelled):
            with self.assertRaises(netplay.Cancelled):
                job.run()
        return lambda: [action() for action in reversed(job.cleanups)]

    def test_a_host_that_gives_up_leaves_no_game_behind(self):
        _, pre = self.ahead()
        self.assertTrue(pre.done.wait(5) and pre.ok, self.logs_here)
        self.given_up()()
        self.assertEqual(self.holds(self.old['code']), 404)

    def test_a_job_that_ends_late_leaves_the_next_resyncs_upload_alone(self):
        self.ahead()
        end = self.given_up()
        _, newer = self.ahead()
        end()
        self.assertTrue(newer.done.wait(5) and newer.ok, self.logs_here)
        self.assertEqual(self.holds(self.old['code']), newer.game['game_id'])

    def test_so_does_a_job_that_found_no_upload_at_its_start(self):
        end = self.given_up()
        _, newer = self.ahead()
        end()
        self.assertTrue(newer.done.wait(5) and newer.ok, self.logs_here)
        self.assertEqual(self.holds(self.old['code']), newer.game['game_id'])

    def test_the_two_offers_of_virtual_addresses_are_one(self):
        found = [('10.147.1.2', 'zerotier'), ('10.147.2.2', 'zerotier'), ('25.1.1.1', 'hamachi')]
        netifs = types.SimpleNamespace(addresses=lambda: [], virtual_addresses=lambda rows: list(found))
        flow = types.SimpleNamespace(log=lambda *_: None, net={'netifs': netifs}, config=netplay.FlowConfig(kit=None, release=RELEASE))
        job = nethost.HostJob.__new__(nethost.HostJob)
        job.flow = flow
        offer = nethost._vlan_offer_for(flow.config, flow.net, 1, 2, flow.log)
        self.assertEqual((offer, offer['kinds']), (job.vlan_offer(1, 2), ['zerotier', 'zerotier', 'hamachi']))


class JoinerSide(flows.FlowCase):
    """A player of the round after a resync, as a whole flow, in the game made ahead when the host throws it away."""
    RELEASE = RELEASE

    def setUp(self):
        super().setUp()
        self.server = MasterCase()
        self.server.hook, self.server.limits = False, LIMITS
        self.server.setUp()
        self.addCleanup(self.server.tearDown)
        self.url = f'http://127.0.0.1:{self.server.port}'
        self.client = masterclient.MasterClient(self.url, timeout=10)
        self.old = self.make()
        self.client.resync(self.old['game_id'], self.old['secret'], '2:-:-:-')
        self.client.delete(self.old['game_id'], self.old['secret'])
        self.files = self.session_files()

    def make(self, continues=None):
        return self.client.create_game('Friday', False, RELEASE, 2, 'c' * 64, want='relay',
                                       **({'continues': {'game_id': continues['game_id'], 'secret': continues['secret']}} if continues else {}))

    def send(self, game):
        for name, path in netkit.upload_files(self.files, self.root / 'up').items():
            self.client.upload(game['game_id'], game['secret'], name, path)

    def joiner(self, resync=True):
        net = netplay.Network(masterclient=masterclient, nat=fakes.FakeNat(), netifs=fakes.FakeNetifs([]), landisco=fakes.FakeLandisco())
        flow = self.flow('joiner', net, master_url=self.url)
        if resync:
            flow.config.rejoin = {'role': 'join', 'game_id': self.old['game_id'], 'slot': 2, 'save_sha256': 'e' * 64}
        return flow

    def ready_in(self, game):
        rows = self.client.lobby(game['game_id'], game['host_ticket'], since=0, wait=0)['players']
        return [row['slot'] for row in rows if row.get('ready') and not row.get('host')] == [2]

    def test_ready_in_the_game_made_ahead_it_goes_on_to_the_next_one(self):
        ahead = self.make(self.old)
        self.send(ahead)
        flow = self.joiner()
        flow.request('JOINCODE|' + self.old['code'])
        self.assertTrue(fakes.wait_for(lambda: self.ready_in(ahead), 15), flow.logs[-5:])
        self.client.delete(ahead['game_id'], ahead['secret'])
        time.sleep(1.5)   # the host makes the next one a moment later: until then the code leads nowhere
        new = self.make(self.old)
        self.send(new)
        self.assertEqual(new['code'], self.old['code'])
        self.assertTrue(fakes.wait_for(lambda: self.ready_in(new), 20), (flow.state.phase, flow.state.lines, flow.logs[-6:]))
        self.wait_phase(flow, 'waiting')
        self.assertTrue(any('made the continued game again' in line for line in flow.logs))

    def test_still_waiting_for_its_files(self):
        ahead = self.make(self.old)
        flow = self.joiner()
        flow.request('JOINCODE|' + self.old['code'])
        self.assertTrue(fakes.wait_for(lambda: any('not uploaded yet' in line for line in flow.logs), 15), flow.logs[-5:])
        self.client.delete(ahead['game_id'], ahead['secret'])
        new = self.make(self.old)
        self.send(new)
        self.assertTrue(fakes.wait_for(lambda: self.ready_in(new), 20), (flow.state.phase, flow.state.lines, flow.logs[-6:]))

    def test_a_game_that_is_not_a_resyncs_ends_as_before(self):
        game = self.make()
        self.send(game)
        flow = self.joiner(resync=False)
        flow.request('JOINCODE|' + game['code'])
        self.assertTrue(fakes.wait_for(lambda: self.ready_in(game), 15), flow.logs[-5:])
        with mock.patch.object(self.server.master.limits, 'ended_keep_s', 0):
            self.client.delete(game['game_id'], game['secret'])
            self.wait_phase(flow, 'error', 15)
        self.assertIn('The game is gone', flow.state.lines[0])

    def test_the_host_really_gave_up(self):
        ahead = self.make(self.old)
        self.send(ahead)
        flow = self.joiner()
        flow.request('JOINCODE|' + self.old['code'])
        self.assertTrue(fakes.wait_for(lambda: self.ready_in(ahead), 15), flow.logs[-5:])
        with mock.patch.object(rejoin, 'REJOIN_WAIT_S', time.monotonic() - flow.config.rejoin['began'] + 2):
            self.client.delete(ahead['game_id'], ahead['secret'])
            self.wait_phase(flow, 'error', 20)

    def test_a_full_minute_of_lookups_says_nothing_about_the_game(self):
        """The code lookups after a resync come every second, the master takes 30 a minute: refused is not gone."""
        job = types.SimpleNamespace(net=netplay.Network(masterclient=masterclient), slept=[], rejoining=lambda: ('old', 9e9), kept_slot=lambda: 0)
        job.sleep = job.slept.append
        answers = [masterclient.MasterError('rate_limited', 'wait a minute', 429)] * 3 + [{'game_id': 'b'}]

        def code(_):
            answer = answers.pop(0)
            if isinstance(answer, Exception):
                raise answer
            return answer
        job.joining = {'master': types.SimpleNamespace(code=code), 'game_id': 'a'}
        self.assertTrue(netjoin.JoinJob.game_replaced(job, 'ABCD-EFGH'))
        self.assertEqual(len(job.slept), 3)


if __name__ == '__main__':
    unittest.main()
