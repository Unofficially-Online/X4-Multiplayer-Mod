"""A host whose lobby server does not answer, and the code that then works in the host's home alone (homecode.py).

1 Jan 2027: a host's first question got its answer too late, once. The game was hosted without the server, the page gave a
long code with the PC's own home address, and a friend elsewhere could never come in, while the server was up all day. Real
launcher flows, the real client and the real lobby server on 127.0.0.1, whose way can be shut; X4 and the made session are
fakes."""
import errno
import functools
import os
import socket
import ssl
import sys
import tempfile
import threading
import types
import unittest
import urllib.error
from pathlib import Path
from unittest import mock

ROOT = Path(__file__).resolve().parents[1]
for part in ('src', 'tests', 'tools/dev'):
    if str(ROOT / part) not in sys.path:
        sys.path.insert(0, str(ROOT / part))
from lockstep.launcher import homecode, lobby, masterclient, nethost, netjoin, netlan, netplay  # noqa: E402
from lockstep.master import server as master_server  # noqa: E402
import master_support  # noqa: E402
import netplay_fakes as fakes  # noqa: E402
from test_launcher_netplay import FlowCase  # noqa: E402

HOME = '192.168.10.5'   # the host's own address, on the fake network's ordinary adapter
TOKEN = 'ab' * 16
AT_HOME = 'This code only works in your home network: the lobby server could not be reached (no answer in time).'
REFUSED = 'This code only works in your home network: the lobby server answers but did not take this game (%s).'
ON_COPY = 'For players in your home network: press Copy.'
BY_ITSELF = ON_COPY + ' We keep trying: a code for friends elsewhere appears here by itself.'
TELLS = ON_COPY + ' We keep asking and tell you here when the server answers.'


def failed(reason):
    """A question that got no answer, as the client raises it: MasterError from urllib's error around the real one."""
    try:
        raise masterclient.MasterError('unreachable', str(reason), 0) from urllib.error.URLError(reason)
    except masterclient.MasterError as error:
        return error


def certificate(code, why):
    """A certificate that does not pass, with OpenSSL's number for why."""
    error = ssl.SSLCertVerificationError(1, 'certificate verify failed: ' + why)
    error.verify_code = code
    return failed(error)


ERRORS = {
    'name': lambda: failed(socket.gaierror(11001, 'getaddrinfo failed')),
    'offline': lambda: failed(OSError(errno.ENETUNREACH, 'no route')),
    'blocked': lambda: failed(PermissionError(errno.EACCES, 'forbidden by its access permissions')),
    'clock': lambda: certificate(9, 'certificate is not yet valid'),
    'portal': lambda: masterclient.MasterError('bad_answer', 'the answer is not JSON', 200),
    'refused': lambda: failed(ConnectionRefusedError(errno.ECONNREFUSED, 'refused')),
    'broken': lambda: failed(ConnectionResetError(errno.ECONNRESET, 'reset')),
    'silent': lambda: failed(TimeoutError('timed out')),
    'busy': lambda: masterclient.MasterError('rate_limited', 'too many requests from your address; slow down', 429),
    'error': lambda: masterclient.MasterError('http_502', 'Bad Gateway', 502),
}


class WhatWentWrong(unittest.TestCase):
    def test_every_kind_is_known_and_has_plain_words(self):
        self.assertEqual(set(ERRORS), set(homecode.WORDS))
        for kind, make in ERRORS.items():
            with self.subTest(kind=kind):
                self.assertEqual(homecode.kind_of(make()), kind)
                note = homecode.Silent(netplay.MASTER_SILENT, homecode.fault_of(make(), 2, 12.0))
                self.assertEqual(note, netplay.MASTER_SILENT)            # whoever compares it goes on doing so
                for where in homecode.LINES:
                    for waits in ('', *homecode.WAITS):
                        said = homecode.home_note(homecode.fault_in(note), where, waits)
                        self.assertIn(homecode.WORDS[kind], said['text'])
                        self.assertLessEqual(len(said['text']), netplay.LINE_MAX_CHARS)
                        self.assertNotRegex(said['text'] + said.get('hint', ''), r'(?i)\bmaster\b|\bnat\b')
        self.assertEqual(homecode.kind_of(failed(ssl.SSLEOFError(8, 'EOF occurred in violation of protocol'))), 'broken')
        self.assertEqual(homecode.kind_of(OSError(10065, 'no route to host')), 'offline')   # Windows' own numbers
        self.assertEqual(homecode.fault_in(netplay.MASTER_SILENT).words, homecode.WORDS['silent'])

    def test_the_clock_is_named_only_where_it_may_be_the_clock(self):
        """A hotel's sign-in page and a program that looks into connections show as a certificate of somebody else."""
        for error, kind in ((certificate(10, 'certificate has expired'), 'clock'), (certificate(20, 'no local issuer'), 'portal'),
                            (certificate(62, 'Hostname mismatch'), 'portal'), (failed(ssl.SSLError(1, 'wrong version number')), 'portal'),
                            (masterclient.MasterError('http_511', 'sign in', 511), 'portal'),
                            (masterclient.MasterError('http_403', 'Forbidden', 403), 'error')):
            with self.subTest(error=str(error)):
                self.assertEqual(homecode.kind_of(error), kind)

    def test_a_game_that_did_not_get_there_gives_the_servers_own_words(self):
        full = masterclient.MasterError('server_full', 'the server holds as many games as it can; try again later', 503)
        for said, refusal in ((full, full.why), (masterclient.MasterError('rate_limited', 'wait a minute', 429), 'wait a minute'),
                              (ERRORS['error'](), ''), (ERRORS['silent'](), '')):   # (a proxy's page is not its word)
            with self.subTest(said=str(said)):
                self.assertEqual(homecode.not_taken(netplay.JobFailed('x', said.why), said).refusal, refusal)
        self.assertIn(full.why, homecode.home_note(homecode.not_taken(full, full), 'home')['text'])
        self.assertEqual(homecode.not_taken(netplay.JobFailed('It said', 'nothing.'), None).refusal, 'It said nothing.')

    def first_start(self, *errors, rejoin=None):
        """Flow.master for a host whose questions end so (None: an answer): client, note, how often asked, page, log."""
        left, logs, state = list(errors), [], mock.Mock()

        def health(_client):
            error = left.pop(0)
            if error is not None:
                raise error
            return {'version': 1, 'lane_bytes': 1}   # (a server that carries owned sectors: nothing else to say)
        flow = types.SimpleNamespace(config=netplay.FlowConfig(kit=None, release='r', master_url='http://127.0.0.1', rejoin=rejoin),
                                     log=logs.append, net={'masterclient': masterclient}, state=state,
                                     while_busy=lambda seconds: False, refusals=netplay.Refusals(print), show_loading=lambda: None)
        flow.job = nethost.HostJob(flow, types.SimpleNamespace(kind='HOST', players=2))
        with mock.patch.object(masterclient.MasterClient, 'health', health), mock.patch.object(netplay, 'MASTER_ASK_GAP_S', 0):
            client, note = netplay.Flow.master(flow, flow.job.ask_master)
        return client, note, len(errors) - len(left), [call.args[1][0] for call in state.set.call_args_list], logs

    def test_a_first_start_asks_three_times_and_says_so(self):
        client, note, asked, page, logs = self.first_start(*(ERRORS['silent']() for _ in range(3)))
        self.assertEqual((client, note, asked), (None, netplay.MASTER_SILENT, 3))
        self.assertEqual(page, [f'The lobby server does not answer yet: asking again, {n} of 3.' for n in (2, 3)])
        self.assertEqual((note.fault.kind, note.fault.asked), ('silent', 3))
        self.assertTrue(any('does not answer: timed out (silent; asked 3 times in ' in line for line in logs), logs)

    def test_an_answer_that_comes_late_is_an_answer(self):
        client, note, asked, _page, logs = self.first_start(ERRORS['silent'](), None)
        self.assertEqual((client is not None, note, asked), (True, '', 2))
        self.assertTrue(any('answered the question no. 2' in line for line in logs), logs)

    def test_how_often_each_kind_is_asked(self):
        for kind, times in {'name': 2, 'offline': 2, 'blocked': 1, 'clock': 1, 'portal': 1, 'refused': 3, 'broken': 3, 'busy': 1,
                            'error': 3}.items():
            with self.subTest(kind=kind):
                self.assertEqual(self.first_start(*(ERRORS[kind]() for _ in range(3)))[2], times)
        refusal = masterclient.MasterError('forbidden', 'not for you', 403)
        self.assertEqual(self.first_start(refusal, refusal)[2], 1)

    def test_a_pc_without_internet_does_not_wait_for_a_slow_lookup_twice(self):
        with mock.patch.object(homecode, 'LOOKUP_QUICK_S', 0):   # this one took longer
            self.assertEqual(self.first_start(ERRORS['name'](), ERRORS['name']())[2], 1)

    def test_behind_a_resync_of_a_home_game_it_is_asked_once(self):
        self.assertEqual(self.first_start(ERRORS['silent'](), ERRORS['silent'](), rejoin={'game_id': '', 'token': TOKEN})[2], 1)


class TwoAddresses(unittest.TestCase):
    """The lobby server has an IPv4 and an IPv6 address. On a PC with IPv6 each question gave the IPv4 one 4 s and the other the
    rest, and the IPv6 one's error was the reason that was read: a slow IPv4 line with no way by IPv6 was 'not online', asked once."""
    NO_WAY = OSError(errno.ENETUNREACH, 'no route')

    def setUp(self):
        self.waits = []
        self.ends = {}

        class Sock:
            def __init__(sock, family, *_rest):
                sock.family = family

            def settimeout(sock, value):
                sock.wait = value

            def connect(sock, _address):
                self.waits.append(('v4' if sock.family == socket.AF_INET else 'v6', sock.wait))
                raise self.ends[self.waits[-1][0]]
            setsockopt = bind = close = lambda sock, *_args: None
        rows = [(socket.AF_INET6, socket.SOCK_STREAM, 6, '', ('2001:db8::1', 80, 0, 0)),
                (socket.AF_INET, socket.SOCK_STREAM, 6, '', ('192.0.2.1', 80))]
        for patch in (mock.patch.object(masterclient.socket, 'getaddrinfo', lambda *_args, **_more: list(rows)),
                      mock.patch.object(masterclient.socket, 'socket', Sock), mock.patch.object(netplay, 'MASTER_ASK_GAP_S', 0)):
            patch.start()
            self.addCleanup(patch.stop)

    def test_the_ipv4_address_has_the_whole_time(self):
        for v6, error in ((self.NO_WAY, 'timed out'), (TimeoutError('v6 timed out'), 'timed out')):
            self.ends, self.waits[:] = {'v4': TimeoutError('timed out'), 'v6': v6}, []
            with self.assertRaises(TimeoutError) as failed_:
                masterclient.connect(('lobby.example', 80), 10)
            self.assertEqual((str(failed_.exception), self.waits), (error, [('v4', 4.0), ('v6', 4.0), ('v4', 6.0)]))

    def test_offline_is_only_who_has_no_way_by_any_address(self):
        for v4, v6, kind in ((self.NO_WAY, self.NO_WAY, 'offline'), (self.NO_WAY, TimeoutError('timed out'), 'silent'),
                             (ConnectionRefusedError(errno.ECONNREFUSED, 'refused'), self.NO_WAY, 'refused')):
            self.ends = {'v4': v4, 'v6': v6}
            with self.assertRaises(OSError) as failed_:
                masterclient.connect(('lobby.example', 80), 10)
            self.assertEqual(homecode.kind_of(failed_.exception), kind)

    def test_a_silent_ipv4_address_and_no_ipv6_is_asked_three_times(self):
        self.ends = {'v4': TimeoutError('timed out'), 'v6': self.NO_WAY}
        logs = []
        flow = types.SimpleNamespace(config=netplay.FlowConfig(kit=None, release='r', master_url='http://lobby.example'), log=logs.append,
                                     net={'masterclient': masterclient}, state=mock.Mock(), while_busy=lambda seconds: False,
                                     refusals=netplay.Refusals(print))
        flow.job = nethost.HostJob(flow, types.SimpleNamespace(kind='HOST', players=2))
        with mock.patch.object(masterclient.urllib.request, 'getproxies', dict):
            note = netplay.Flow.master(flow, flow.job.ask_master)[1]
        self.assertEqual((note.fault.kind, note.fault.asked), ('silent', 3), logs)
        self.assertEqual(sum(wait for family, wait in self.waits if family == 'v4'), 8 + 10 + 14)


class TheRowOnThePage(unittest.TestCase):
    def test_it_is_never_cut_off(self):
        """The page has six rows, and a continued game's lobby fills them: what stood last was not shown."""
        note = homecode.home_note(homecode.Fault('name'), 'home', 'over')
        host = types.SimpleNamespace(port=47000, clients=3, players={}, rows=lambda: [{'slot': 1, 'ready': True, 'host': True}])
        for more in ({}, {'open': (3,)}, {'continued': True, 'names': {2: 'Ben', 3: 'Cleo'}},
                     {'continued': True, 'open': (3,), 'new_slots': {3: 'x'}}):
            with self.subTest(more=more):
                game = {'invite': lobby.invite(HOME, 47000, TOKEN), 'players_max': 3, 'note': '', 'code_note': note,
                        'network': {'mode': 'lan', 'mapping': 'none', 'offline_lan_only': True}, **more}
                lines = netplay.State.cut('hosting', nethost.lan_lines(game, host))
                self.assertEqual(lines[0], note['text'])
                self.assertNotIn('on the clipboard', ' '.join(lines))

    CLIENT = types.SimpleNamespace(last_health={'lobby_first': 1})

    def row(self, client=None, fault=None, where='home', was=homecode.Fault('silent'), watched=True, older=False, **lobby_now):
        """HostJob.note_of_code for a home lobby: who is there, and what the last question brought."""
        job = nethost.HostJob.__new__(nethost.HostJob)
        job.home = {'where': where, 'fault': was}
        here = types.SimpleNamespace(players=lobby_now.pop('players', {}), pending=lobby_now.pop('pending', []),
                                     away_rows=lambda away=lobby_now.pop('away', []): away)
        if older:
            client = types.SimpleNamespace(last_health={'version': 1})
        watch = types.SimpleNamespace(client=client, fault=fault, stop=lambda: None) if watched else None
        return job.note_of_code(watch, {'session_pending': True, 'joinable': False, **lobby_now}, here)

    def test_who_goes_over_by_itself_and_what_the_others_read(self):
        with self.assertRaises(homecode.ServerBack):
            self.row(self.CLIENT)
        again = homecode.again_note('home')
        self.assertEqual((again['text'], again['home'], again['hint']), (homecode.AGAIN_LINE, True, ON_COPY))
        for name, now in {'a friend in it': {'players': {2: 'x'}}, 'one at the door': {'pending': [1]}, 'one on his way back': {'away': [1]},
                          'started': {'start_asked': True}, 'made already': {'session_pending': False},
                          'joined while it runs': {'joinable': True}}.items():
            with self.subTest(name):
                self.assertEqual(self.row(self.CLIENT, **now), again)
                silent = self.row(**now)
                self.assertEqual((silent['text'], silent['hint']), (AT_HOME, TELLS))
        self.assertEqual(self.row(older=True), again)   # a server that does not take a game still to be made

    def test_the_row_follows_the_last_answer(self):
        self.assertEqual((self.row()['text'], self.row()['hint']), (AT_HOME, BY_ITSELF))
        self.assertIn(homecode.WORDS['name'], self.row(fault=homecode.Fault('name'))['text'])
        self.assertEqual(self.row(watched=False)['hint'], ON_COPY)   # behind a resync nobody asks, so nothing is promised

    def test_a_server_that_refused_this_game_is_not_called_the_way_out(self):
        """'Close this game and host it again' led straight into the same refusal, and out of a home lobby that worked."""
        was = homecode.Fault('error', refusal='no more games today')
        for now in ({}, {'players': {2: 'x'}}):
            said = self.row(was=was, **now) if not now else self.row(self.CLIENT, was=was, **now)
            self.assertEqual(said['text'], REFUSED % 'no more games today')
            self.assertEqual(said['hint'], ON_COPY if now else BY_ITSELF)

    def test_the_tries_behind_a_refusal_go_on_further_and_further_apart(self):
        self.assertEqual([homecode.first_ask_s(tries) for tries in range(6)], [None, 60, 180, 600, 600, 600])


class Way:
    """The way to the lobby server: shut, or open. refuses: what a new game hears, or None; cuts: whether no file gets through;
    asks_in: a new game waits there until let_in is set."""

    def __init__(self):
        self.open, self.refuses, self.cuts, self.asked = False, None, False, 0
        self.asks_in, self.let_in = threading.Event(), threading.Event()
        self.let_in.set()

    def module(self):
        way = self

        class Client(masterclient.MasterClient):
            def health(self):
                way.asked += 1
                return super().health()

            @functools.wraps(masterclient.MasterClient.create_game)
            def create_game(self, *args, **fields):
                way.asks_in.set()
                way.let_in.wait(20)
                if way.refuses:
                    raise masterclient.MasterError(*way.refuses)
                return super().create_game(*args, **fields)

            def upload(self, *args, **more):
                if way.cuts:
                    raise masterclient.MasterError('unreachable', 'the connection was aborted', 0)
                return super().upload(*args, **more)

            def _open_once(self, request, timeout=None):
                if not way.open:
                    raise masterclient.MasterError('unreachable', 'timed out', 0)
                return super()._open_once(request, timeout)
        return types.SimpleNamespace(MasterClient=Client, MasterError=masterclient.MasterError)


class HomeLobby(FlowCase):
    def setUp(self):
        super().setUp()
        for patch in (mock.patch.dict(os.environ, {nethost.LOBBY_FIRST_ENV: '1'}), mock.patch.object(homecode, 'AGAIN_S', (0.1, 0.2)),
                      mock.patch.object(homecode, 'GO_OVER_PAUSES_S', (0.1,)), mock.patch.object(lobby, 'local_address', lambda: HOME)):
            patch.start()
            self.addCleanup(patch.stop)
        tmp = tempfile.TemporaryDirectory(ignore_cleanup_errors=True)
        self.addCleanup(tmp.cleanup)
        self.master = master_server.Master(master_server.MasterOptions(
            bind='127.0.0.1', http_port=0, echo_port=0, relay_ports=master_support.free_relay_ports(),
            data=Path(tmp.name) / 'data', limits=master_support.MasterLimits()), log=lambda line: None).start()
        self.addCleanup(self.master.close)
        self.addCleanup(lambda: [flow.cancel() for flow in self.flows])
        self.way = Way()

    def player(self, name, nat=None, netifs=None, **more):
        net = fakes.network(nat=nat or fakes.FakeNat(map_ok=False, reachable=False), netifs=netifs)
        net.modules['masterclient'] = self.way.module()
        return self.flow(name, net, master_url=f'http://127.0.0.1:{self.master.http_port}', auto_start=False, **more)

    def hosting(self, name='host', **more):
        """A host whose game is open at home, and its code."""
        host = self.player(name, host_files=self.session_files(2), **more)
        host.request('HOST|0|2|')
        self.wait_phase(host, 'hosting')
        return host, self.page(host)[2]['code']

    def at_server(self):
        """How many games the server holds (an ended one stays in its list for a while)."""
        return sum(game.state != 'ended' for game in self.master.games.values())

    @staticmethod
    def page(flow):
        return flow.state.view()[1:]   # one moment's: phase, lines, fields

    def until(self, flow, wanted, seconds=30):
        """The page once it is a lobby for which wanted(lines, fields) holds."""
        seen = []

        def there():
            phase, lines, fields = self.page(flow)
            if phase == 'hosting' and wanted(lines, fields):
                seen.append((lines, fields))
            return bool(seen)
        self.assertTrue(fakes.wait_for(there, seconds), (self.page(flow)[:2], flow.logs[-8:]))
        return seen[0]

    def friend(self, home):
        """A friend in the same home with the home code (the test's host is this PC)."""
        friend = self.player('friend')
        friend.request('JOINCODE|' + home.replace(HOME, '127.0.0.1'))
        return friend

    def test_the_page_says_first_that_the_code_works_at_home_only(self):
        host, home = self.hosting()
        _phase, lines, fields = self.page(host)
        self.assertEqual(lobby.parse_invite(home)[0], HOME)
        self.assertEqual(lines[0], AT_HOME)
        self.assertEqual(fields['code_note'], {'text': AT_HOME, 'home': True, 'hint': BY_ITSELF})
        self.assertTrue(any('silent; asked 3 times' in line for line in host.logs), host.logs[-8:])
        self.assertEqual(host.backend.clipboard, '')   # nobody sends it unread: it goes there by Copy
        host.request('COPY')
        self.assertTrue(fakes.wait_for(lambda: host.backend.clipboard == home, 10), host.backend.clipboard)

    def test_the_page_draws_what_the_launcher_says(self):
        """The whole way: a real home lobby's state on the real page, and what its friend elsewhere reads."""
        import test_native_gate_lobby_views as page
        if not page.LuaRuntime:
            self.skipTest('needs lupa (LuaJIT)')
        host, _home = self.hosting()
        views = page.Views()
        lua, g = views.start()

        def drawn():
            return views.show(lua, g, '(function() ' + host.state.text() + ' end)()').texts()
        texts = drawn()
        self.assertLess(texts.index(AT_HOME), texts.index('Invite code'))
        self.assertIn(BY_ITSELF, texts)
        self.assertFalse([text for text in texts if 'on your clipboard' in text or HOME in text])
        self.way.open = True
        self.until(host, lambda lines, fields: fields.get('code_note', {}).get('copied'))
        texts = drawn()
        self.assertIn(homecode.BACK_LINE, texts)
        self.assertIn('The code is on your clipboard. Send it to the other players.', texts)
        friend = '(function() ' + lobby.state_text(99, 'error', netjoin.HOME_CODE) + ' end)()'
        texts = views.show(lua, g, friend).texts()
        for line in netjoin.HOME_CODE:
            self.assertIn(line, texts)
        self.assertLessEqual(len(netjoin.HOME_CODE[0]), 60)   # the page's title, which does not wrap
        views.clean(g)

    def test_a_router_that_lets_friends_in_gives_a_code_that_works(self):
        net = fakes.network(nat=fakes.FakeNat())   # the ports are open, at a public address
        net.modules['masterclient'] = self.way.module()
        host = self.flow('host', net, master_url='http://127.0.0.1:9', host_files=self.session_files(2), auto_start=False)
        host.request('HOST|0|2|')
        lines, fields = self.until(host, lambda lines, fields: True)
        self.assertEqual(lobby.parse_invite(fields['code'])[0], fakes.HOST_PUBLIC)
        said = 'The lobby server could not be reached (no answer in time). This long code works without it.'
        self.assertEqual(fields['code_note'], {'text': said, 'home': False})
        self.assertIn(said, lines)
        self.assertEqual(host.backend.clipboard, fields['code'])

    def test_a_port_behind_this_pcs_firewall_is_no_way_in(self):
        """The router opened it, and the page gave that code a green tick, while Windows let nobody through."""
        with mock.patch.object(netplay, 'firewall_allowed', lambda *_args, **_more: False):
            host, home = self.hosting(nat=fakes.FakeNat(reachable=False))
            _phase, lines, fields = self.page(host)
            self.assertEqual(lobby.parse_invite(home)[0], fakes.HOST_PUBLIC)
            self.assertEqual(lines[0], 'The lobby server could not be reached (no answer in time). Windows Firewall may keep other '
                                       'players out.')
            self.assertEqual((fields['code_note']['home'], fields['network']['firewall'], host.backend.clipboard), (True, 'blocked', ''))
            self.assertTrue(fields['code_note']['hint'].startswith('Press Allow below'), fields['code_note'])
            self.way.open = True
            _lines, fields = self.until(host, lambda lines, fields: fields['code'] != home)
        self.assertEqual((fields['network']['mode'], host.backend.clipboard), ('relay', fields['code']))   # through the server it works

    def test_an_address_of_a_virtual_lan_is_for_everybody_on_it(self):
        lan = '10.147.17.5'
        netifs = fakes.FakeNetifs([{'ip': lan, 'netmask': '255.255.255.0', 'name': 'ZeroTier One'}])
        with mock.patch.object(lobby, 'local_address', lambda: lan):
            host, code = self.hosting(netifs=netifs)
        note = self.page(host)[2]['code_note']
        self.assertEqual(note, {'text': 'The lobby server could not be reached (no answer in time). This code works for players who '
                                        'can reach this PC.', 'home': False})
        self.assertEqual(host.backend.clipboard, code)

    def test_the_empty_game_goes_over_to_the_server_once_it_answers(self):
        host, home = self.hosting()
        self.way.open = True
        lines, fields = self.until(host, lambda lines, fields: fields['code'] != home)
        self.assertEqual(len(self.master.games), 1)
        self.assertEqual(host.backend.clipboard, fields['code'])
        self.assertEqual(lines[0], 'The lobby server answers again: here is a code that works everywhere.')
        self.assertEqual(fields['code_note'], {'text': lines[0], 'home': False, 'copied': True})
        self.assertIn(f'Join code: {fields["code"]} (on the clipboard)', lines[1])
        self.friend(home)   # the code handed out before leads to the same game
        self.until(host, lambda lines, fields: len(fields['players']) == 2)
        self.assertEqual(len(self.master.games), 1)

    def test_what_the_host_copied_since_stays_on_the_clipboard(self):
        host, home = self.hosting()
        host.backend.clipboard = 'something else'
        self.way.open = True
        lines, fields = self.until(host, lambda lines, fields: fields['code'] != home)
        self.assertEqual(host.backend.clipboard, 'something else')
        self.assertEqual(lines[0], homecode.BACK_LINE)
        self.assertEqual((fields['code_note']['copied'], fields['code_note']['hint']), (False, homecode.COPY_HINT))
        self.assertNotIn('on the clipboard', ' '.join(lines))
        host.request('COPY')
        self.assertTrue(fakes.wait_for(lambda: host.backend.clipboard == fields['code'], 10), host.backend.clipboard)

    def test_a_session_made_already_stays_and_says_what_to_do(self):
        """Its save would have to go out first, minutes on a slow line, with the lobby shut meanwhile."""
        with mock.patch.dict(os.environ, {nethost.LOBBY_FIRST_ENV: '0'}):   # made before the lobby opens, as a continued game
            host, home = self.hosting()
            self.assertEqual(self.page(host)[2]['code_note']['hint'], TELLS)
            self.way.open = True
            _lines, fields = self.until(host, lambda lines, fields: lines[0] == homecode.AGAIN_LINE)
        self.assertEqual((fields['code'], fields['code_note'], len(self.master.games)), (home, homecode.again_note('home'), 0))

    def test_a_game_with_a_friend_in_it_stays_at_home_until_he_leaves(self):
        """Its host read for good that the server could not be reached, and one elsewhere waited for nothing."""
        host, home = self.hosting()
        friend = self.friend(home)
        self.until(host, lambda lines, fields: len(fields['players']) == 2)
        self.way.open = True
        _lines, fields = self.until(host, lambda lines, fields: lines[0] == homecode.AGAIN_LINE)
        self.assertEqual((fields['code'], len(fields['players']), len(self.master.games)), (home, 2, 0))
        self.way.open = False   # and the row is taken back when the server is gone again
        self.until(host, lambda lines, fields: lines[0] == AT_HOME)
        self.way.open = True
        friend.cancel()
        self.until(host, lambda lines, fields: fields['code'] != home)
        self.assertEqual(len(self.master.games), 1)

    def test_a_server_that_does_not_take_the_game_leaves_the_home_lobby_as_it_was(self):
        host, home = self.hosting()
        self.way.refuses, self.way.open = ('full', 'no more games today', 409), True
        refused = REFUSED % 'no more games today'
        _lines, fields = self.until(host, lambda lines, fields: lines[0] == refused)
        self.assertEqual((fields['code'], host.backend.clipboard, len(self.master.games)), (home, '', 0))
        self.assertTrue(fakes.wait_for(lambda: len([line for line in host.logs if 'did not take the game' in line]) > 3, 30), host.logs[-5:])
        with mock.patch.object(homecode, 'GO_OVER_PAUSES_S', (60,)):   # (else the game is on its way there nearly all the time)
            self.friend(home)   # and it takes him, at home; the page does not ask the host to close it
            _lines, fields = self.until(host, lambda lines, fields: len(fields['players']) == 2 and lines[0] == refused)
        self.assertEqual(fields['code_note']['hint'], ON_COPY)

    def test_a_server_that_takes_it_later_gets_it_then(self):
        host, home = self.hosting()
        self.way.refuses, self.way.open = ('rate_limited', 'too many new games from your address; wait a minute', 429), True
        self.until(host, lambda lines, fields: lines[0] == REFUSED % self.way.refuses[1])
        self.way.refuses = None
        _lines, fields = self.until(host, lambda lines, fields: fields['code'] != home)
        self.assertEqual((len(self.master.games), fields['code_note']['copied']), (1, True))

    def test_the_first_question_answered_and_the_game_not_taken(self):
        """The next question was asked once, and its failure was the end of hosting: no game at all, not even at home."""
        for refuses, says in ((('unreachable', 'timed out', 0), AT_HOME), (('http_502', 'Bad Gateway', 502), 'it answered with an error'),
                              (('rate_limited', 'too many new games from your address; wait a minute', 429), 'wait a minute')):
            with self.subTest(refuses=refuses):
                self.way.open, self.way.refuses = True, refuses
                host, _code = self.hosting(refuses[0])
                lines, fields = self.until(host, lambda lines, fields: says in lines[0])
                self.assertEqual(lobby.parse_invite(fields['code'])[0], HOME)
                self.assertTrue(any('hosted without it for now' in line for line in host.logs), host.logs[-8:])
                job = host.job
                host.cancel()
                job.thread.join(10)
                self.assertFalse(job.thread.is_alive())
        self.assertEqual(len(self.master.games), 0)

    def test_a_refusal_that_stands_and_a_host_without_a_person_end_as_before(self):
        self.way.open = True
        for refuses, more in ((('bad_request', 'not a name for a game', 400), {}), (('unreachable', 'timed out', 0), {'auto_start': True})):
            with self.subTest(refuses=refuses):
                self.way.refuses = refuses
                host = self.player(refuses[0], host_files=self.session_files(2))
                host.config.auto_start = more.get('auto_start', False)
                host.request('HOST|0|2|')
                self.wait_phase(host, 'error')
                self.assertEqual(host.state.lines[:2], ('The master server did not take the game:', refuses[1]))
                job = host.job
                host.cancel()
                if job is not None:
                    job.thread.join(10)

    def test_a_save_that_does_not_get_through_is_hosted_at_home(self):
        self.way.open = self.way.cuts = True
        with mock.patch.dict(os.environ, {nethost.LOBBY_FIRST_ENV: '0'}), mock.patch.object(nethost, 'UPLOAD_AGAIN_S', 0), \
                mock.patch.object(nethost, 'UPLOAD_PAUSE_S', 0.01):
            host, home = self.hosting()
            self.until(host, lambda lines, fields: lines[0] == homecode.AGAIN_LINE)   # the server answers; this game has a save to send
        self.assertEqual(lobby.parse_invite(home)[0], HOME)
        self.assertEqual((len(host.backend.hosted), self.at_server()), (1, 0))   # one session, and no game left at the server

    def test_the_lobbys_page_stays_while_the_game_goes_over(self):
        host, home = self.hosting()
        self.way.let_in.clear()
        self.way.open = True
        self.assertTrue(self.way.asks_in.wait(30), host.logs[-5:])
        phase, lines, fields = self.page(host)
        self.assertEqual((phase, lines[0], fields['code'], fields['can_start']), ('hosting', homecode.GOING_LINE, home, False))
        self.assertEqual(fields['code_note'], homecode.going_note())
        friend = self.friend(home)   # he hears to ask again, and is let in by the new code
        self.assertTrue(fakes.wait_for(lambda: 'just getting its join code' in ' '.join(friend.state.lines), 20), friend.state.lines)
        self.way.let_in.set()
        self.until(host, lambda lines, fields: fields['code'] != home and len(fields['players']) == 2)

    def test_cancel_while_the_game_goes_over_leaves_nothing_behind(self):
        host, _home = self.hosting()
        self.way.let_in.clear()
        self.way.open = True
        self.assertTrue(self.way.asks_in.wait(30), host.logs[-5:])
        job = host.job
        host.request('CANCEL')
        self.wait_phase(host, 'idle', 5)
        self.way.let_in.set()
        job.thread.join(20)
        self.assertEqual((job.thread.is_alive(), self.at_server(), host.state.phase), (False, 0, 'idle'))

    def test_cancel_works_while_the_server_is_asked(self):
        host = self.player('host', host_files=self.session_files(2))
        with mock.patch.object(netplay, 'MASTER_ASK_GAP_S', 60):
            host.request('HOST|0|2|')
            self.assertTrue(fakes.wait_for(lambda: 'asking again, 2 of 3' in ' '.join(host.state.lines), 20), host.state.lines)
            job = host.job
            host.request('CANCEL')
            self.wait_phase(host, 'idle', 5)
            job.thread.join(10)
        self.assertFalse(job.thread.is_alive())
        self.assertEqual(self.way.asked, 1)


class AtTheDoor(unittest.TestCase):
    """Who knocks with the home code while the game goes over to the server."""

    def test_he_hears_to_ask_again_and_then_the_new_code(self):
        folder = fakes.Folder()
        self.addCleanup(folder.cleanup)
        port, rows = fakes.free_port_pair(), []
        host = netlan.GameHost(port, 2, 'rel-1', 'kit-1', netlan.AllowList(folder.path / 'allow.txt'), log=rows.append,
                               bind='127.0.0.1', token=TOKEN)
        self.addCleanup(host.close)

        def knock(token=TOKEN):
            with socket.create_connection(('127.0.0.1', port), timeout=5) as sock:
                return netlan.ask(sock, {'join': 1, 'release': 'rel-1', 'token': token}, 5)[1]
        with homecode.Door(host, rows.append) as door:
            self.assertEqual(knock(), {'ok': False, 'why': netlan.MOVES})
            self.assertIn('invite code', knock('cd' * 16)['why'])   # somebody without the code hears what he always did
            door.close()
            self.assertEqual((host.moving, host.players), (False, {}))
            host.game_id, host.code, answers = 'g1', 'K7QX-3FNA', []
            asking = threading.Thread(target=lambda: answers.append(knock()), daemon=True)
            asking.start()
            self.assertTrue(fakes.wait_for(lambda: host.poll() or answers, 10), rows)
        self.assertEqual(answers[0].get('code'), 'K7QX-3FNA')


class FriendElsewhere(FlowCase):
    HOST_LINE = 'Could not reach the host.'

    def job(self, rows=None, token=TOKEN):
        job = netjoin.JoinJob.__new__(netjoin.JoinJob)
        netifs = fakes.FakeNetifs(rows or [{'ip': '192.168.1.7', 'netmask': '255.255.255.0', 'name': 'Ethernet'}])
        job.flow = self.flow(f'friend{len(self.flows)}', fakes.network(fakes.FakeMaster(reachable=False), netifs=netifs))
        job.shown = []
        job.show = lambda phase, *lines, **fields: job.shown.append(lines[0])
        job.sleep = lambda seconds: None
        job.invite_token = token
        return job

    def said(self, address, rows=None, token=TOKEN, error='timed out', **more):
        def connect(addresses, timeout, log):
            raise OSError(f'no address answered: {address}:47000: {error}')
        with mock.patch.object(netjoin.netlan, 'connect_first', connect), self.assertRaises(netplay.JobFailed) as ended:
            self.job(rows, token).reach_host([(address, 47000)], 1.0, **more)
        return ended.exception.lines

    def test_a_code_out_of_another_home_is_named_as_that(self):
        for address in ('192.168.1.20', '10.0.0.5', '172.20.1.1', '100.70.1.1'):
            with self.subTest(address=address):
                lines = self.said(address)
                # the host's game may have a code for everywhere by now: nobody is told to close it
                self.assertEqual(lines[:2], ("This code only works inside the host's home network.",
                                             "Ask the host for the code that is on the host's page now. If it still begins with "
                                             'X4MP, the host has to host again.'))
                self.assertNotIn(address, ' '.join(lines))
        # another PC of his own home has that address and refuses: the same words, once the wait for the host is over
        self.assertEqual(self.said('192.168.1.20', error='[WinError 10061] refused', wait_s=0), netjoin.HOME_CODE)

    def test_other_addresses_are_said_as_before(self):
        self.assertEqual(self.said('203.0.113.7')[0], self.HOST_LINE)
        self.assertEqual(self.said('192.168.1.20', token='')[0], self.HOST_LINE)   # an address typed in: no code
        lans = (('10.147.17.9', {'ip': '10.147.17.5', 'netmask': '255.255.255.0', 'name': 'ZeroTier One'}),
                ('100.70.1.1', {'ip': '100.101.1.2', 'netmask': '255.255.255.255', 'name': 'Tailscale'}))
        for address, row in lans:   # both are on one virtual LAN, wherever they live
            self.assertEqual(self.said(address, [row])[0], self.HOST_LINE)
            self.assertEqual(self.said('192.168.44.3', [row])[0], netjoin.HOME_CODE[0])

    def test_the_wait_for_a_host_who_refuses_names_it_too(self):
        job, tries = self.job(), []

        def connect(addresses, timeout, log):
            tries.append(1)
            if len(tries) < 3:
                raise OSError('no address answered: 192.168.1.20:47000: [WinError 10061] refused')
            return 'sock', '192.168.1.20', 47000
        with mock.patch.object(netjoin.netlan, 'connect_first', connect):
            self.assertEqual(job.reach_host([('192.168.1.20', 47000)], 1.0)[0], 'sock')
        self.assertEqual(job.shown, [netjoin.HOME_CODE_WAITS] * 2)

    def test_he_does_not_wait_five_minutes_for_a_device_of_his_own_home(self):
        clock = [0.0]
        job = self.job()
        job.sleep = lambda seconds: clock.__setitem__(0, clock[0] + seconds)

        def refuse(addresses, timeout, log):
            raise OSError('no address answered: 192.168.1.20:47000: [WinError 10061] refused')
        with mock.patch.object(netjoin.netlan, 'connect_first', refuse), self.assertRaises(netplay.JobFailed) as ended, \
                mock.patch.object(netjoin, 'time', types.SimpleNamespace(monotonic=lambda: clock[0])):
            job.reach_host([('192.168.1.20', 47000)], 1.0)
        self.assertEqual((ended.exception.lines, clock[0]), (netjoin.HOME_CODE, netjoin.HOME_WAIT_S))

    def test_he_asks_again_while_the_game_gets_its_join_code(self):
        job = self.job()
        job.lan_files = mock.Mock(side_effect=[netjoin.HostRefused('The host refused:', netlan.MOVES),
                                               netjoin.HostRefused('The host refused:', netlan.MOVES), None])
        job.join_lan_game(None)   # (None: joined by the new code)
        self.assertEqual(job.lan_files.call_count, 3)
        self.assertEqual(job.shown, ["The host's game is just getting its join code: asking again..."] * 2)


if __name__ == '__main__':
    unittest.main()
