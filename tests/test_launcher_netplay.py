"""lockstep.launcher.netplay (with nethost, netjoin, netlan): the page's requests and state table, and the host, join and
browse flows against fakes of the master server and of package 2's modules (tests/netplay_fakes.py). Real sockets on
this PC only (a host's lobby and file service on loopback); no X4 runs here, and no master, router or remote host is
contacted."""
import functools
import hashlib
import json
import socket
import sys
import time
import os
import unittest
from pathlib import Path
from unittest import mock

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / 'src'))
sys.path.insert(0, str(Path(__file__).resolve().parent))
from lockstep.launcher import lobby, netjoin, netkit, netlan, netplay  # noqa: E402
import netplay_fakes as fakes  # noqa: E402


class Requests(unittest.TestCase):
    def test_every_request_of_the_contract(self):
        parse = netplay.parse_request
        self.assertEqual(parse('HOST|1|4|Friday night'), netplay.Request('HOST', public=True, players=4, name='Friday night'))
        self.assertEqual(parse('HOST|0|2|'), netplay.Request('HOST', public=False, players=2, name=''))
        self.assertEqual(parse('HOST'), netplay.Request('HOST'))                     # the older page: the kit's session
        # the Company: every player its own (factions mode) or one shared (coop); without the field the launcher's default
        self.assertEqual(parse('HOST|0|2|Rivals|x4ep1_gamestart_fight|company=own'),
                         netplay.Request('HOST', players=2, name='Rivals', start='x4ep1_gamestart_fight', mode='factions'))
        self.assertEqual(parse('HOST|0|3|Team|company=shared'), netplay.Request('HOST', players=3, name='Team', mode='coop'))
        self.assertEqual(parse('HOST|0|2|Team|company=other').mode, '')               # not a Company field: the name's text
        self.assertEqual(parse('JOINCODE| k7qx3fna '), netplay.Request('JOINCODE', text='k7qx3fna'))
        self.assertEqual(parse('JOINGAME|g1'), netplay.Request('JOINGAME', game_id='g1'))
        self.assertEqual(parse('JOINLAN|2'), netplay.Request('JOINLAN', index=2))
        self.assertEqual(parse('JOIN3'), netplay.Request('JOINSLOT', slot=3))        # a kit server's start picker
        for simple in ('JOIN', 'BROWSE', 'START', 'READY', 'CANCEL', 'COPY', 'LEAVE'):
            self.assertEqual(parse(simple), netplay.Request(simple))
        for bad in ('', 'HOST|2|4|x', 'HOST|1|9|x', 'HOST|1|1|x', 'HOST|1|4', 'JOINGAME|../x', 'JOINLAN|0', 'JOINLAN|x',
                    'JOINCODE|', 'START|now', 'JOIN9', 'host', None, 'X' * 600):
            self.assertIsNone(parse(bad), bad)

    def test_a_game_name_is_cleaned(self):
        request = netplay.parse_request('HOST|1|2|' + 'Zoë|s game\x07 ' + 'x' * 60)
        self.assertNotIn('|', request.name)
        self.assertNotIn('\x07', request.name)
        self.assertLessEqual(len(request.name.encode('utf-8')), netplay.GAME_NAME_MAX_BYTES)
        self.assertTrue(request.name.startswith('Zoës game'))

    def test_request_text_is_the_inverse(self):
        for text in ('HOST|1|4|Friday night', 'HOST|0|2|', 'HOST|0|2|Rivals|x4ep1_gamestart_fight|company=own',
                     'HOST|1|2+1|Team|company=shared', 'JOINCODE|K7QX-3FNA', 'JOINGAME|g1', 'JOINLAN|3', 'JOIN5',
                     'BROWSE', 'JOIN', 'HOST', 'KICK|2', 'KICK|8', 'KICK|1',   # slot 1: a game hosted by its player K
                     'MOVE|2|3', 'MOVE|8|1',                                   # the host's Move (slotui-1)
                     'CONTINUE|0|0123456789abcdef|Friday', 'CONTINUE|1|0123456789abcdef|Friday|slot=2'):
            self.assertEqual(netplay.request_text(netplay.parse_request(text)), text)
        self.assertEqual(netplay.parse_request('CONTINUE|1|0123456789abcdef|Friday|slot=2').slot, 2)
        self.assertEqual(netplay.parse_request('CONTINUE|1|0123456789abcdef|Friday').slot, 0)
        self.assertEqual(netplay.parse_request('CONTINUE|1|0123456789abcdef|Fri|slot=9').name, 'Frislot=9')   # no slot 9
        self.assertEqual((netplay.parse_request('MOVE|2|3').slot, netplay.parse_request('MOVE|2|3').to), (2, 3))
        for bad in ('KICK|9', 'KICK|', 'KICK|2|3', 'KICK|0', 'MOVE|2', 'MOVE|2|9', 'MOVE|0|2', 'MOVE|2|3|4'):   # slots 1..8 (the host's own: its launcher refuses it)
            self.assertIsNone(netplay.parse_request(bad), bad)

    def test_a_spelled_request_is_the_hex_of_its_utf8(self):
        digits = netplay.request_hex('HOST|1|3|Zoë')
        self.assertEqual(digits, 'HOST|1|3|Zoë'.encode('utf-8').hex())
        self.assertEqual(digits, digits.lower())
        self.assertEqual(netplay.request_from_hex(digits), 'HOST|1|3|Zoë')
        self.assertEqual(netplay.request_from_hex('4a4f494e'), 'JOIN')
        for bad in ('', '4a4', 'ZZ', '4A4F494E', 'ff'):
            self.assertIsNone(netplay.request_from_hex(bad), bad)


class JoinTargets(unittest.TestCase):
    def target(self, text):
        return netplay.join_target(text, fakes.normalize_code)

    def test_invite_hand_over_preserves_the_host_lobby_port(self):
        token = 'ab' * 16
        for port in (47000, 47861):
            with self.subTest(port=port):
                invite = lobby.invite('192.0.2.21', port, token)
                plan = ('target', self.target(invite), None)
                request = netplay.parse_request(netplay.plan_text(plan))
                self.assertEqual(self.target(request.text),
                                 netplay.JoinTarget('invite', addresses=(('192.0.2.21', port),), token=token))

    def test_a_pasted_invite_handed_over_reaches_the_host_that_listens(self):
        # the Steam helper hands a pasted invite to x4ls lobby as text; a host really listens here on the invite's number
        with socket.create_server(('127.0.0.1', 0)) as host:
            port, token = host.getsockname()[1], 'ab' * 16
            pasted = self.target(lobby.invite('127.0.0.1', port, token))
            again = self.target(netplay.parse_request(netplay.plan_text(('target', pasted, None))).text)
            self.assertEqual((again.kind, again.token), ('invite', token))
            sock, address, reached = netlan.connect_first(again.addresses, 2.0, log=lambda line: None)
            sock.close()
            self.assertEqual((address, reached), ('127.0.0.1', port))

    def test_codes_invites_and_addresses(self):
        self.assertEqual(self.target('k7qx3fna'), netplay.JoinTarget('code', code='K7QX-3FNA'))
        token = 'ab' * 16
        self.assertEqual(self.target(f'here: X4MP-192.168.1.20-47000-{token} !'),
                         netplay.JoinTarget('invite', addresses=(('192.168.1.20', 47000),), token=token))
        self.assertEqual(self.target('10.20.0.5'), netplay.JoinTarget('address', addresses=(('10.20.0.5', 47000),)))
        self.assertEqual(self.target('10.20.0.5:47011, host.example.org;100.64.1.2'),
                         netplay.JoinTarget('address', addresses=(('10.20.0.5', 47011), ('host.example.org', 47000),
                                                                  ('100.64.1.2', 47000))))
        self.assertEqual(self.target('gamebox'), netplay.JoinTarget('address', addresses=(('gamebox', 47000),)))   # MagicDNS
        self.assertEqual(self.target('just words').kind, 'invalid')       # spaces: no address list

    def test_what_is_not_joinable_says_why(self):
        self.assertIn('not a join code', self.target('K7QX-3FN1').why)            # code-shaped, not of the alphabet
        self.assertIn('neither', self.target('10.20.0.5:99999').why)
        self.assertIn('neither', self.target('not an address!').why)
        self.assertEqual(self.target('   ').kind, 'invalid')
        self.assertIn('not a join code', netplay.join_target('K7QX-3FNA', None).why)   # no nat module: codes unknown


    def test_what_the_clipboard_holds_for_join_with_code(self):
        def kind(text):
            return netplay.clip_kind(text, fakes.normalize_code)
        self.assertEqual(kind(' k7qx3fna\n'), ('code', 'K7QX-3FNA'))
        self.assertEqual(kind('X4MP-192.168.1.20-47000-' + 'ab' * 16), ('invite', ''))      # named, never shown
        for text in ('10.20.0.5', '10.20.0.5:47011', 'gamebox:47001'):
            self.assertEqual(kind(text), ('address', ''), text)
        for text in ('', None, 'gamebox', 'hunter2', 'just words', 'K7QX-3FN1', 'x' * 5000):    # any word could be a host's name
            self.assertEqual(kind(text), ('none', ''), text)


class StateTable(unittest.TestCase):
    def test_the_lua_table_of_the_contract(self):
        state = netplay.State()
        state.set('hosting', ['a', 'b', None, 'c', 'd', 'e', 'f', 'g'], code='K7QX-3FNA', public=True, host=True,
                  can_start=False, network={'mode': 'direct', 'mapping': 'upnp', 'public_ip_known': True, 'ping_ms': 38},
                  players=[{'slot': 1, 'ready': True, 'host': True}], progress={'what': 'download', 'done': 0.4},
                  games=None)
        text = state.text()
        self.assertTrue(text.startswith("return {stamp = 1, phase = 'hosting', "), text)
        for part in ("code = 'K7QX-3FNA'", 'public = true', 'can_start = false', "network = {mode = 'direct', "
                     "mapping = 'upnp', public_ip_known = true, ping_ms = 38}", 'players = {{slot = 1, ready = true, host = true}}',
                     "progress = {what = 'download', done = 0.4}", "lines = {'a', 'b', 'c', 'd', 'e', 'f'}"):
            self.assertIn(part, text)
        self.assertNotIn('games', text)                                    # None is no field
        state.set('hosting', ['a', 'b', 'c', 'd', 'e', 'f'], code='K7QX-3FNA', public=True, host=True, can_start=False,
                  network={'mode': 'direct', 'mapping': 'upnp', 'public_ip_known': True, 'ping_ms': 38},
                  players=[{'slot': 1, 'ready': True, 'host': True}], progress={'what': 'download', 'done': 0.4})
        self.assertEqual(state.view()[0], 1)                               # the same table: no new stamp
        state.update(progress={'what': 'download', 'done': 0.5})
        state.update(code=None)
        stamp, phase, lines, fields = state.view()
        self.assertEqual((stamp, phase, fields['progress']['done'], 'code' in fields), (3, 'hosting', 0.5, False))

    def test_floats_reach_lua_as_numbers(self):
        self.assertEqual(lobby.lua_value(0.25), '0.25')
        self.assertEqual(lobby.lua_value(float('nan')), '0')
        self.assertEqual(lobby.lua_value(3), '3')
        self.assertEqual(lobby.lua_value(True), 'true')


class PlayerRows(unittest.TestCase):
    def test_the_hosts_own_row_is_ready(self):
        # MULTIPLAYER-PAGE.md's waiting room: "Player 1  Host · You  Ready" (29 Nov, #112: it said "Getting ready"); the
        # master's host ready (its Start) decides nothing on this side
        rows = netplay.player_rows({'players': [{'slot': 2, 'ready': False}, {'slot': 1, 'host': True, 'ready': False}]})
        self.assertEqual(rows, [{'slot': 1, 'ready': True, 'host': True}, {'slot': 2, 'ready': False, 'host': False}])
        self.assertEqual(netplay.player_rows(None, [{'slot': 1, 'ready': True, 'host': True}]),
                         [{'slot': 1, 'ready': True, 'host': True}])


class Beats(unittest.TestCase):
    def test_the_heartbeat_runs_on_its_own_through_long_steps(self):
        master = fakes.FakeMaster()
        game = master.api_create_game('x', False, 'rel-1', 2, 'a' * 64)
        client = master.module().MasterClient('http://master.example.org:47100')
        beat = netplay.Heartbeat(client, game['game_id'], game['secret'], (fakes.MasterError,), log=lambda text: None,
                                 state=lambda: ('session', 12), interval=0.05)
        self.assertTrue(fakes.wait_for(lambda: beat.beats >= 2, 5))
        beat.stop()
        name, args, kwargs = master.called('heartbeat')[0]
        self.assertEqual((args, kwargs), ((game['game_id'], game['secret']), {'tick': 12, 'state': 'session'}))
        master.reachable = False                                  # a failing beat is logged; the thread goes on
        logs = []
        beat = netplay.Heartbeat(client, game['game_id'], game['secret'], (fakes.MasterError,), log=logs.append, interval=0.05)
        self.assertTrue(fakes.wait_for(lambda: len(logs) >= 2, 5))
        beat.stop()

    class Server:
        """A lobby server that knows the game, or not."""
        def __init__(self, knows=True):
            self.knows = knows

        def heartbeat(self, game_id, auth, tick=0, state='lobby'):
            if not self.knows:
                raise fakes.MasterError('not_found', 'no such game (it may have ended)', 404)

    def test_a_server_that_was_started_again_is_told_of_once_and_asked_seldom(self):
        """26 Dec: the system's updates restarted the lobby server: the host's log said 'no such game' twice a minute to its end."""
        for state, words in (('session', 1), ('lobby', 0)):
            server, logs, told = self.Server(), [], []
            beat = netplay.Heartbeat(server, 'f' * 16, 's' * 32, (fakes.MasterError,), log=logs.append,
                                     state=lambda: (state, 5), interval=0.05, on_forgotten=lambda: told.append(1))
            self.assertTrue(fakes.wait_for(lambda: beat.beats >= 1, 5))
            self.assertFalse(beat.forgotten or told or logs)
            server.knows = False
            self.assertTrue(fakes.wait_for(lambda: told, 5))
            time.sleep(0.3)
            self.assertEqual((told, beat.forgotten), ([1], True))
            self.assertLess(beat.overdue(), 1)              # it is asked seldom, and it answered: nothing is late
            self.assertLess(time.monotonic() - beat.answered_at, 5)
            self.assertEqual(len([line for line in logs if 'heartbeat failed' in line]), 1, logs)
            self.assertEqual(len([line for line in logs if 'does not know this running game any more' in line]), words, logs)
            beat.stop()
            beat.thread.join(2)
            self.assertFalse(beat.thread.is_alive())   # the long wait ends at once too

    def test_a_game_the_server_never_knew_is_not_forgotten(self):
        logs, told = [], []
        beat = netplay.Heartbeat(self.Server(False), 'f' * 16, 's' * 32, (fakes.MasterError,), log=logs.append, interval=0.05,
                                 on_forgotten=lambda: told.append(1))
        self.assertTrue(fakes.wait_for(lambda: len(logs) >= 2, 5))
        beat.stop()
        self.assertFalse(told or beat.forgotten)

    def test_a_shorter_period_counts_for_the_wait_that_runs(self):
        master = fakes.FakeMaster()
        game = master.api_create_game('x', False, 'rel-1', 2, 'a' * 64)
        client = master.module().MasterClient('http://master.example.org:47100')
        beat = netplay.Heartbeat(client, game['game_id'], game['secret'], (fakes.MasterError,), log=lambda text: None, interval=60)
        beat.every(0.05)
        self.assertTrue(fakes.wait_for(lambda: beat.beats >= 2, 5))
        beat.every(60)
        time.sleep(0.2)
        beats = beat.beats
        time.sleep(0.3)
        self.assertEqual(beat.beats, beats)
        beat.stop()
        beat.thread.join(2)
        self.assertFalse(beat.thread.is_alive())

    def test_a_watched_game_is_over_when_it_ended_or_is_not_known(self):
        master = fakes.FakeMaster()
        client = master.module().MasterClient('http://master.example.org:47100')
        for end in (lambda game: game.update(state='ended'), lambda game: master.games.clear()):
            game = master.api_create_game('x', False, 'rel-1', 2, 'a' * 64)
            watch = netplay.LobbyWatch(client, game['game_id'], game['host_ticket'], (fakes.MasterError,), wait=0)
            self.assertTrue(fakes.wait_for(watch.latest, 5))
            self.assertFalse(watch.over())
            master.reachable = False                              # a bad line to the master says nothing about the game
            self.assertTrue(fakes.wait_for(lambda: watch.error, 5))
            self.assertFalse(watch.over())
            master.reachable = True
            end(master.games[game['game_id']])
            self.assertTrue(fakes.wait_for(watch.over, 15))
            watch.stop()


class FlowCase(unittest.TestCase):
    """A host and joiners as flows in this process, each with its own kit, backend and work folder."""
    RELEASE = '0123456789ab-ba9876543210'

    def setUp(self):
        self.folder = fakes.Folder()
        self.root = self.folder.path
        self.port = fakes.free_port_pair()
        self.flows = []
        fakes.FakeAnnouncer.made = []
        self.builds = []
        patcher = mock.patch.object(netkit.subprocess, 'run', fakes.fake_build(self.builds))
        patcher.start()
        self.addCleanup(patcher.stop)
        for patcher in (mock.patch.object(netplay, 'MASTER_ASK_GAP_S', 0.05),   # a host asks a silent server three times too
                        mock.patch.object(netplay, 'firewall_allowed', lambda *_args, **_more: None)):   # not this PC's own rules
            patcher.start()
            self.addCleanup(patcher.stop)

    def tearDown(self):
        for flow in self.flows:
            flow.end_session()
            flow.cancel()
        for flow in self.flows:
            job = flow.job
            if job is not None and job.thread is not None:
                job.thread.join(5)
        self.folder.cleanup()

    def flow(self, name, net, master_url='http://master.example.org:47100', host_files=None, own=None, release=None,
             starts=None, base_start='', auto_start=True):
        kit = netkit.Kit(fakes.release_kit(self.root / name / 'kit', release=release or self.RELEASE))
        backend = fakes.FakeBackend(self.root / name / 'work', host_files=host_files, own=own, starts=starts)
        config = netplay.FlowConfig(kit=kit, release=kit.release, master_url=master_url, port=self.port, load_wait=20,
                                    base_start=base_start, auto_start=auto_start)   # a rig's host: a full game starts
        logs = []
        flow = netplay.Flow(config, backend, net=net, log=logs.append)
        flow.logs = logs
        self.flows.append(flow)
        return flow

    def session_files(self, players=2):
        return fakes.make_session(self.root / 'host-session', players)

    WAIT_S = 90   # a wait ends with what it waits for; only a red one costs it whole, and a busy machine needs a part of it

    def wait_phase(self, flow, phase, seconds=WAIT_S):
        reached = fakes.wait_for(lambda: flow.state.phase == phase, seconds)
        self.assertTrue(reached, f'phase {flow.state.phase} {flow.state.lines}, not {phase}; log: {flow.logs[-5:]}')

    def fields(self, flow):
        return flow.state.view()[3]


class HostWithMaster(FlowCase):
    def test_direct_mode_runs_the_relay_here_and_allows_the_check_ins(self):
        master = fakes.FakeMaster()
        nat = fakes.FakeNat(reachable=True)
        host = self.flow('host', fakes.network(master, nat), host_files=self.session_files(2))
        host.request('HOST|1|2|Friday night')
        self.wait_phase(host, 'hosting')
        fields = self.fields(host)
        self.assertEqual(fields['code'], 'K7QX-3FNA')
        self.assertEqual(host.backend.clipboard, 'K7QX-3FNA')
        self.assertEqual(fields['network']['mode'], 'direct')
        self.assertEqual(fields['network']['mapping'], 'upnp')
        self.assertEqual(fields['network']['ping_ms'], 38)
        self.assertFalse(fields['can_start'])
        game = next(iter(master.games.values()))
        self.assertEqual(game['direct'], {'udp_port': self.port, 'tcp_port': self.port})
        self.assertEqual(game['lan'], {'candidates': ['192.168.10.5'], 'udp_port': self.port, 'tcp_port': self.port})
        self.assertEqual((game['name'], game['public'], game['release'], game['players_max']),
                         ('Friday night', True, self.RELEASE, 2))
        self.assertEqual(sorted(game['files']), ['play-recipe.json', 'session-save.xml.gz', 'session.json'])
        for name in ('play-recipe.json', 'session.json'):          # nothing of the host's PC is published: no paths
            self.assertNotIn(str(self.root), game['files'][name].decode())
            self.assertNotIn(':\\\\', game['files'][name].decode())
        announcer = fakes.FakeAnnouncer.made[0]
        self.assertEqual((announcer.fields['code'], announcer.fields['tcp_port'], announcer.started), ('K7QX-3FNA', self.port, True))
        slot = master.add_player(game['game_id'], ready=True)      # every slot ready: the host starts the game
        start = host.take_start(timeout=10)
        self.assertIsNotNone(start, host.logs[-5:])
        self.assertEqual((start.slot, start.clients, start.mode, start.relay_host), (1, 2, 'direct', '127.0.0.1'))
        self.assertEqual(start.relay.port, self.port)
        self.assertEqual(start.relay.token, game['start']['relay']['token'])
        self.assertEqual(start.overlay, host.backend.host_files.overlay)
        reached = netlan.check_in([('127.0.0.1', self.port)], game['game_id'], slot)   # the joiner's check-in
        self.assertEqual(reached, '127.0.0.1')
        self.assertIsNone(netlan.check_in([('127.0.0.1', self.port)], game['game_id'], 7))   # not a player: refused
        # another X4 build is refused at the check-in (bug-join-12, 15 Dec): the host thread is 9.00, this one the hotfix
        import threading
        def build():
            return 'x4-634655' if threading.current_thread() is threading.main_thread() else 'x4-611726'
        with mock.patch.object(netlan.game, 'local_build', build):
            self.assertIsNone(netlan.check_in([('127.0.0.1', self.port)], game['game_id'], slot))
        self.assertTrue(any('same X4 build' in line for line in host.logs), host.logs[-5:])
        self.assertEqual(start.relay.allow_file.read_text().split(), ['127.0.0.1'])
        self.wait_phase(host, 'loading')                           # config.lua is not written yet: not 'session'
        seconds = self.fields(host)['load_in']                     # the page counts these down after 'session' too
        self.assertTrue(0 < seconds <= 30, seconds)                # the master's second (an older master: 20-30 s)
        self.assertEqual(host.state.lines[0], 'Starting the game: you are player 1 of 2, the host.')   # no number
        host.request('CANCEL')                                     # too late to take the game away: a leave
        time.sleep(0.5)
        self.assertIn(game['game_id'], master.games)
        self.assertEqual(host.state.phase, 'loading')
        host.session_running(tick=lambda: 120)
        self.wait_phase(host, 'session')
        self.assertEqual(self.fields(host)['code'], 'K7QX-3FNA')   # the in-session page keeps the code
        host.end_session({'outcome': 'played'})
        self.assertTrue(fakes.wait_for(lambda: not master.games))  # the game is deleted at the end
        self.assertTrue(nat.mappings[0].released)                  # and the port mapping too
        self.assertTrue(nat.kept[0][1].is_set())
        self.assertTrue(announcer.stopped)

    def test_relay_only_asks_nothing_of_the_router(self):
        """10 Dec: a host who wanted no router change took a drop-in slot only to get the server's relay. The host's
        switch (x4ls lobby/host --relay-only, FlowConfig.relay_only, or X4MP_RELAY_ONLY=1): no port mapping, no
        reachability probe, the game asked for the relay, and the host's page says so."""
        from lockstep.launcher import nethost
        files = self.session_files(2)
        for how in ('config', 'env'):
            with self.subTest(how=how):
                master = fakes.FakeMaster()
                nat = fakes.FakeNat(reachable=True)
                probes = []
                nat.reachable = lambda *a, **k: probes.append(a) or {'tcp': True, 'udp': True}
                host = self.flow('host-' + how, fakes.network(master, nat), host_files=files)
                env = mock.patch.dict(os.environ, {netplay.RELAY_ONLY_ENV: '1'} if how == 'env' else {})
                env.start()
                self.addCleanup(env.stop)
                if how == 'config':
                    os.environ.pop(netplay.RELAY_ONLY_ENV, None)
                    host.config.relay_only = True
                host.request('HOST|0|2|')
                self.wait_phase(host, 'hosting')
                network = self.fields(host)['network']
                self.assertEqual((network['mode'], network['mapping'], network.get('relay_only')), ('relay', 'none', True))
                self.assertEqual((nat.mappings, probes), ([], []))
                game = next(iter(master.games.values()))
                self.assertEqual((game['want'], game['direct']), ('relay', None))
                self.assertIn('relay only: no port mapping', nethost.network_line(network))
                self.assertTrue(any('relay only' in line for line in host.logs), host.logs[-5:])
                host.request('CANCEL')
                env.stop()
        self.assertFalse(netplay.relay_only(netplay.FlowConfig(kit=None, release=''), environ={}))
        self.assertFalse(netplay.relay_only(None, environ={netplay.RELAY_ONLY_ENV: '0'}))

    def test_not_reachable_means_the_masters_relay(self):
        master = fakes.FakeMaster()
        host = self.flow('host', fakes.network(master, fakes.FakeNat(map_ok=False, reachable=False)),
                         host_files=self.session_files(2))
        host.request('HOST|0|2|')
        self.wait_phase(host, 'hosting')
        self.assertEqual(self.fields(host)['network']['mode'], 'relay')
        self.assertEqual(self.fields(host)['network']['mapping'], 'none')
        game = next(iter(master.games.values()))
        self.assertIsNone(game['direct'])
        self.assertEqual(game['name'], '2-player game')
        self.assertEqual(fakes.FakeAnnouncer.made, [])             # a private game is not announced
        master.add_player(game['game_id'])
        start = host.take_start(timeout=10)
        self.assertEqual((start.mode, start.relay, start.relay_host, start.port), ('relay', None, fakes.RELAY_HOST, 47200))

    def test_start_waits_for_every_slot(self):
        master = fakes.FakeMaster()
        host = self.flow('host', fakes.network(master), host_files=self.session_files(3))
        host.request('HOST|1|3|')
        self.wait_phase(host, 'hosting')
        game = next(iter(master.games.values()))
        # An unready joiner blocks START until ready
        master.add_player(game['game_id'], ready=False)
        host.request('START')
        self.assertEqual(master.called('start'), [])
        # Once the joined player is ready, host can start partially (2 of 3) with slot 3 parked via stand_in
        for p in game['players']:
            p['ready'] = True
        game['stamp'] += 1
        host.request('START')
        start = host.take_start(timeout=10)
        self.assertIsNotNone(start)
        self.assertEqual(len(master.called('start')), 1)
        self.assertEqual(tuple(start.stand_in), (3,))

    def test_cancel_deletes_the_game_and_frees_the_ports(self):
        master = fakes.FakeMaster()
        nat = fakes.FakeNat()
        host = self.flow('host', fakes.network(master, nat), host_files=self.session_files(2))
        host.request('HOST|1|2|x')
        self.wait_phase(host, 'hosting')
        job = host.job
        host.request('CANCEL')
        self.assertEqual(host.state.phase, 'idle')
        job.thread.join(5)
        self.assertEqual(master.games, {})
        self.assertTrue(nat.mappings[0].released)
        with socket.socket() as again:                              # the lobby's port is free again
            again.bind(('0.0.0.0', self.port))

    def test_a_kit_session_for_other_players_is_refused(self):
        own = self.session_files(2)
        host = self.flow('host', fakes.network(fakes.FakeMaster()), own=own)
        host.request('HOST|1|4|x')
        self.wait_phase(host, 'error')
        self.assertIn('made for 2 players', host.state.lines[0])


class ClipboardForThePage(FlowCase):
    """CLIP: Join with code was opened. The state says what the clipboard holds, each answer with its own number."""
    def test_a_code_is_told_an_invite_only_named_and_neither_stays(self):
        flow = self.flow('a', fakes.network(fakes.FakeMaster()))
        seen = []
        for number, (text, clip) in enumerate((('K7QX-3FNA', {'n': 1, 'kind': 'code', 'code': 'K7QX-3FNA'}),
                                               ('X4MP-192.168.1.20-47000-' + 'ab' * 16, {'n': 2, 'kind': 'invite'}),
                                               ('hunter2', {'n': 3, 'kind': 'none'})), 1):
            flow.backend.clipboard_get = lambda text=text: text
            flow.request('CLIP')
            self.assertTrue(fakes.wait_for(lambda: (self.fields(flow).get('clip') or {}).get('n') == number, 10))
            self.assertEqual(self.fields(flow)['clip'], clip)
            seen.append(flow.state.text())
        self.assertNotIn('192.168.1.20', ''.join(seen))
        self.assertNotIn('hunter2', ''.join(seen + flow.logs))
        self.assertFalse([line for line in flow.logs if 'K7QX' in line])

        def broken():
            raise OSError('held')
        flow.backend.clipboard_get = broken
        flow.request('CLIP')
        self.assertTrue(fakes.wait_for(lambda: self.fields(flow)['clip'] == {'n': 4, 'kind': 'none'}, 10))
        flow.backend.clipboard_get = lambda: ''
        flow.request('JOIN')                                   # a join begins: the code is not kept in the state
        self.assertNotIn('clip', self.fields(flow))


class ArmClock(FlowCase):
    """armclock (X4MP_ARM_CLOCK): a master game's load second is the master's; this PC's gate arms by its own clock at
    load_at - shift once the master's Date answers say this PC is behind (here: 1.147 s, fed as answers before the
    lobby). The host and the joiner both shift (the master is the clock source); the round keeps the master's second.
    Mocked flows (fake master in memory, its answers' Dates fed directly), no X4: not evidence of a live load."""
    URL = 'http://master.example.org:47100'

    def setUp(self):
        super().setUp()
        from lockstep.launcher import armclock
        self.armclock = armclock
        self.addCleanup(armclock.FITS.pop, armclock.key(self.URL), None)

    def feed(self, offset, count=24, rtt=0.06):
        """Answers of the master whose clock is this PC's + offset, sent over the last minute at spread phases."""
        import math
        fit = self.armclock.fit_for(self.URL)
        to_wall = time.time() - time.monotonic()
        first = time.monotonic() - 60
        for i in range(count):
            sent = first + i * 0.37
            fit.add(sent, sent + rtt, math.floor(sent + rtt / 2 + to_wall + offset))

    def pair(self):
        master = fakes.FakeMaster()
        host = self.flow('host', fakes.network(master, fakes.FakeNat(map_ok=False, reachable=False)),
                         host_files=self.session_files(2))
        host.request('HOST|0|2|')
        self.wait_phase(host, 'hosting')
        joiner = self.flow('joiner', fakes.network(master))
        joiner.request('JOINCODE|k7qx3fna')
        mine = host.take_start(timeout=20)
        self.assertIsNotNone(mine, (host.state.lines, host.logs[-6:]))
        theirs = joiner.take_start(timeout=20)
        self.assertIsNotNone(theirs, (joiner.state.lines, joiner.logs[-6:]))
        load_at = next(iter(master.games.values()))['start']['load_at']
        return host, joiner, mine, theirs, load_at

    def test_a_pc_behind_the_master_arms_one_second_earlier_by_its_clock(self):
        self.feed(1.147)
        with mock.patch.dict(os.environ):
            os.environ['X4MP_ARM_CLOCK'] = '1'   # on (off by default until its live pair)
            host, joiner, mine, theirs, load_at = self.pair()
        for flow, start in ((host, mine), (joiner, theirs)):
            self.assertEqual(start.arm_at, load_at)                       # the round's second: the master's
            self.assertEqual(start.arm_shift, 1)
            self.assertEqual(netplay.local_arm(start), load_at - 1)       # what its gate waits for
            rows = [line for line in flow.logs if 'netplay: arm clock:' in line]
            self.assertEqual(len(rows), 1, flow.logs[-8:])
            self.assertIn(f'this PC arms at {load_at - 1} by its own clock (shift +1 s)', rows[0])

    def test_the_switch_off_keeps_the_masters_second(self):
        self.feed(1.147)
        with mock.patch.dict(os.environ, {'X4MP_ARM_CLOCK': '0'}):
            host, joiner, mine, theirs, load_at = self.pair()
        for flow, start in ((host, mine), (joiner, theirs)):
            self.assertEqual((start.arm_at, start.arm_shift, netplay.local_arm(start)), (load_at, 0, load_at))
            self.assertTrue(any('off (X4MP_ARM_CLOCK not 1)' in line for line in flow.logs), flow.logs[-8:])

    def test_a_lan_game_is_never_shifted(self):
        self.feed(1.147)
        master = fakes.FakeMaster(reachable=False)
        host = self.flow('host', fakes.network(master), host_files=self.session_files(2))
        host.request('HOST|0|2|')
        self.wait_phase(host, 'hosting')
        invite = self.fields(host)['code']
        joiner = self.flow('joiner', fakes.network(fakes.FakeMaster(reachable=False)))
        joiner.backend.clipboard = invite.replace(lobby.parse_invite(invite)[0], '127.0.0.1')
        joiner.request('JOIN')
        theirs = joiner.take_start(timeout=20)
        mine = host.take_start(timeout=10)
        self.assertIsNotNone(theirs, joiner.logs[-6:])
        self.assertEqual((mine.arm_shift, theirs.arm_shift), (0, 0))
        self.assertFalse(any('arm clock' in line for line in host.logs + joiner.logs))


class ContinuedByAnyPlayer(FlowCase):
    """hostslot (7 Dec; the user: saves did not work for players other than the host): the PC that continues a save hosts
    it as the player it was. Player 1 is then a slot its player gets back by name in the lobby; a player missing at the
    start stays parked (stand-in) for that session."""

    def continuing(self, name, net, chat, own_slot, players=2, names=None):
        runs = self.root / name / 'runs'
        game = {'id': 'a' * 16, 'name': 'Friday', 'played_ticks': 9000, 'tick_hz': 30}
        if own_slot:
            game['slot'] = own_slot
        names = names or {'1': 'Ana', '2': 'Tobi'}
        save = runs / 'r1' / 'saves' / 'player'
        save.mkdir(parents=True)
        body = b'a saved game'
        (save / 'mine-t9000.xml.gz').write_bytes(body)
        sidecar = {'format': 'X4LAN_MILESTONE_SAVE_1', 'kind': 'player', 'name': 'mine-t9000', 'tick': 9000,
                   'file': 'mine-t9000.xml.gz', 'sha256': hashlib.sha256(body).hexdigest(), 'names': names,
                   'collected': '2026-12-07 10:00:00', 'session': {'players': players, 'mode': 'coop',
                                                                   'base_start': 'x4ep1_gamestart_discover'},
                   'recipe': {'open': []}, 'save_name': 'mine', 'game': game}
        (save / 'mine-t9000.json').write_text(json.dumps(sidecar))
        files = self.session_files(players)
        flow = self.flow(name, net, host_files=files, auto_start=False)
        flow.backend.saved_games_folder = lambda: runs
        flow.backend.continue_session = lambda saved, progress, cancelled: files
        flow.backend.chat_name = lambda: chat
        return flow, hashlib.sha256(body).hexdigest()[:16]

    def both_ready(self, host):
        """The friend stands in the lobby, ready. can_start alone is True before he comes, and a Start in the moment in which he
        appears is not taken: he is not ready yet."""
        fields = self.fields(host)
        return fields.get('can_start') is True and [row.get('ready') for row in fields.get('players') or ()] == [True, True]

    def test_player_2_continues_and_player_1_joins_its_own_slot(self):
        master = fakes.FakeMaster()
        host, save_id = self.continuing('tobi', fakes.network(master, fakes.FakeNat(reachable=False)), 'Tobi', 2)
        host.request(f'CONTINUE|0|{save_id}|')
        self.wait_phase(host, 'hosting')
        created = master.called('create_game')[-1][2]
        self.assertEqual(created['host_slot'], 2)
        from lockstep.launcher import savedgames
        self.assertEqual(created['slot_keys'], {'1': savedgames.name_key('Ana')})   # player 1 gets its own slot back by name
        self.assertEqual(self.fields(host)['players'], [{'slot': 2, 'ready': True, 'host': True, 'name': 'Tobi'}])
        lines = ' '.join(host.state.lines)
        self.assertIn('You play player 2 (Tobi): your own ship and missions, where you were.', lines)
        self.assertIn('Not here yet: player 1 (Ana).', lines)
        self.assertIn('Start plays it alone. They stay parked for this session and cannot join once it runs.', lines)
        joiner = self.flow('ana', fakes.network(master))
        joiner.backend.chat_name = lambda: 'Ana'
        joiner.request('JOINCODE|k7qx3fna')
        self.assertTrue(fakes.wait_for(lambda: self.both_ready(host), 20), host.state.lines)
        host.request('START')
        mine, theirs = host.take_start(timeout=10), joiner.take_start(timeout=10)
        self.assertEqual((mine.slot, mine.host_slot, mine.stand_in), (2, 2, ()))
        self.assertEqual((theirs.slot, theirs.host_slot), (1, 2))
        self.assertEqual(master.games[next(iter(master.games))].get('stand_in'), ())

    def with_older_saves(self, name, refused, rejoin=None):
        """A host whose game has three saves (a named one at tick 9000, autosaves at 8000 and 7000), one with other mods and one
        with another player; the ones at the ticks of refused cannot be continued."""
        from lockstep.launcher import netkit
        host, save_id = self.continuing(name, fakes.network(fakes.FakeMaster(), fakes.FakeNat(reachable=False)), 'Ana', 1)
        saves = self.root / name / 'runs/r1/saves'
        newest = json.loads((saves / 'player/mine-t9000.json').read_text())
        for tick, players, mods in ((8000, 2, []), (7800, 2, ['another evening']), (7500, 3, []), (7400, 3, []), (7000, 2, [])):
            body = f'the save at {tick}'.encode()
            (saves / f'c1-t{tick}.xml.gz').write_bytes(body)
            (saves / f'c1-t{tick}.json').write_text(json.dumps(dict(
                newest, kind='periodic', recipe={'open': [], 'mods': mods}, name=f'c1-t{tick}', tick=tick, file=f'c1-t{tick}.xml.gz', sha256=hashlib.sha256(body).hexdigest(),
                session=dict(newest['session'], players=players), game=dict(newest['game'], played_ticks=tick))))
        files, asked = host.backend.continue_session(None, None, None), []

        def made(saved, progress, cancelled):
            asked.append(saved['tick'])
            if saved['tick'] in refused:
                error = netkit.KitError(f"slot 2: ship 0000000000000abc is another slot's too (save: {saved['save'].name})")
                error.save = saved['save'].name
                raise error
            return files
        host.backend.continue_session = made
        if rejoin is not None:
            host.config.rejoin = rejoin
        return host, save_id, asked

    def test_a_save_that_cannot_be_continued_names_the_newest_one_that_can(self):
        # 25 Dec, two players: the refused save was offered first five times
        host, save_id, asked = self.with_older_saves('ana', (9000, 8000))
        host.request(f'CONTINUE|0|{save_id}|')
        self.wait_phase(host, 'error')
        self.assertEqual(asked, [9000, 8000, 7000])   # the save of another count of players or with other mods is not one of them
        lines = host.state.lines
        self.assertEqual(lines[0], 'The saved game cannot be continued:')
        self.assertIn("another slot's too", lines[1])
        self.assertRegex(lines[2], r"^An earlier save of this game can be continued: .+, 0:03 played\. Choose it in the list of this game's saves\.$")
        game = self.fields(host)['saved_games'][0]
        self.assertEqual([(row['played'], 'could not be continued' in row['note']) for row in game['list']],
                         [('0:04', False)] * 3 + [('0:03', False), ('0:05', True), ('0:04', True)])   # none tidied away

    def test_the_round_after_a_resync_goes_on_from_the_save_before_a_refused_one(self):
        host, save_id, asked = self.with_older_saves('ana', (9000,), rejoin={'role': 'host', 'slot': 1})
        host.request(f'CONTINUE|0|{save_id}||slot=1')
        self.wait_phase(host, 'hosting')
        self.assertEqual(asked, [9000, 8000])
        self.assertEqual(host.job.saved['tick'], 8000)
        self.assertIn('The newest save could not be continued. The game goes on from an earlier one: ', json.dumps(self.fields(host)))

    def test_no_save_can_be_continued_or_the_kit_is_the_cause(self):
        host, save_id, asked = self.with_older_saves('ana', (9000, 8000, 7000), rejoin={'role': 'host', 'slot': 1})
        host.request(f'CONTINUE|0|{save_id}||slot=1')
        self.wait_phase(host, 'error')
        self.assertEqual((asked, len(host.state.lines)), ([9000, 8000, 7000], 3))
        from lockstep.launcher import netkit
        tried = []

        def broken(saved, progress, cancelled):
            tried.append(saved['tick'])
            raise netkit.KitError('the gate library is missing')
        other, save_id, _ = self.with_older_saves('tobi', ())
        other.backend.continue_session = broken
        other.request(f'CONTINUE|0|{save_id}|')
        self.wait_phase(other, 'error')
        self.assertEqual((tried, other.state.lines[1]), ([9000], 'the gate library is missing'))
        third, save_id, asked = self.with_older_saves('mia', (9000,))   # a third player with a start of their own asked for
        made = third.backend.continue_session
        third.backend.continue_session = lambda saved, progress, cancelled, **more: made(saved, progress, cancelled)
        third.request(f'CONTINUE|0|{save_id}||players=3')
        self.wait_phase(third, 'error')
        self.assertEqual((asked, third.refused_saves), ([9000], set()))

    def test_player_2_continues_alone_on_its_own_relay(self):
        from lockstep.launcher import nethost
        master = fakes.FakeMaster()
        host, save_id = self.continuing('tobi', fakes.network(master, fakes.FakeNat(reachable=False)), 'Tobi', 2)
        host.request(f'CONTINUE|0|{save_id}|')
        self.wait_phase(host, 'hosting')
        self.assertTrue(fakes.wait_for(lambda: self.fields(host).get('can_start') is True, 10), host.state.lines)
        self.assertTrue(any(line.startswith('Start plays it alone. They stay parked') for line in host.state.lines), host.state.lines)
        host.request('START')
        start = host.take_start(timeout=10)
        self.assertEqual((start.slot, start.host_slot, start.stand_in, start.relay_host, start.mode), (2, 2, (1,), '127.0.0.1', 'lan'))
        self.assertIsNotNone(start.relay)
        self.assertEqual(master.called('start'), [])         # no relay of the master: nobody can join a running continued game
        self.assertEqual(master.games, {})                   # and the game is gone from its list
        # its page says so, and shows the ended game's code no more (27 Dec: a host waited for friends behind such a start)
        self.assertTrue(fakes.wait_for(lambda: nethost.ALONE_LINE in host.state.lines, 10), host.state.lines)
        self.assertFalse(self.fields(host).get('code'))
        self.assertTrue(self.fields(host)['network']['alone'])

    def test_an_older_master_keeps_the_host_in_slot_1_and_says_so(self):
        master = fakes.FakeMaster(older=True)
        host, save_id = self.continuing('tobi', fakes.network(master, fakes.FakeNat(reachable=True)), 'Tobi', 2)
        host.request(f'CONTINUE|0|{save_id}|')
        self.wait_phase(host, 'hosting')
        self.assertEqual(self.fields(host)['players'], [{'slot': 1, 'ready': True, 'host': True, 'name': 'Tobi'}])
        self.assertTrue(any('The master server is older: you play player 1 here, not your own player 2.' in line
                            for line in host.state.lines), host.state.lines)
        self.assertNotIn('host_slot', master.called('create_game')[-1][2])   # the second, older form
        self.assertEqual(len(master.games), 1)

    # norestart-12 (12 Dec, live E1c): the owner's 3-slot save played by two: after a resync the next round waited for the
    # host's Start (or START_AFTER_S) because slot 3 was missing. The round after a resync starts by itself once every
    # player of the ended round is back and ready; the slots that round played without (rejoin 'parked') stay parked.
    def resync_round(self, net, parked, players=3, name='ana'):
        host, save_id = self.continuing(name, net, 'Ana', 1, players=players,
                                        names={'1': 'Ana', '2': 'Tobi', '3': 'Lior'})
        host.config.rejoin = {'role': 'host', 'names': {'1': 'Ana', '2': 'Tobi', '3': 'Lior'}, 'open': [], 'parked': parked}
        host.request(f'CONTINUE|0|{save_id}|')
        self.wait_phase(host, 'hosting')
        return host

    def test_a_resync_round_starts_by_itself_when_the_ended_rounds_players_are_back(self):
        master = fakes.FakeMaster()
        host = self.resync_round(fakes.network(master, fakes.FakeNat(reachable=False)), [3])
        joiner = self.flow('tobi', fakes.network(master))
        joiner.backend.chat_name = lambda: 'Tobi'
        joiner.request('JOINCODE|k7qx3fna')
        mine = host.take_start(timeout=20)                     # no Start click
        self.assertIsNotNone(mine, (host.state.lines[-4:], host.logs[-6:]))
        self.assertEqual((mine.slot, mine.stand_in), (1, (3,)))
        theirs = joiner.take_start(timeout=10)
        self.assertEqual((theirs.slot, theirs.here, mine.here), (2, (1, 2), (1, 2)))   # player 2's PC knows as well that 3 is not here
        self.assertTrue(any('everyone of the ended round is back and ready' in line for line in host.logs), host.logs[-6:])
        # the next resync's round knows slot 3 was not played this round either
        self.assertTrue(fakes.wait_for(lambda: (host.session_info.get('rejoin') or {}).get('parked') == [3], 10),
                        host.session_info.get('rejoin'))

    def test_a_resync_round_waits_for_a_player_of_the_ended_round(self):
        master = fakes.FakeMaster()
        host = self.resync_round(fakes.network(master, fakes.FakeNat(reachable=False)), [])   # all three played it
        joiner = self.flow('tobi', fakes.network(master))
        joiner.backend.chat_name = lambda: 'Tobi'
        joiner.request('JOINCODE|k7qx3fna')
        self.assertTrue(fakes.wait_for(lambda: self.fields(host).get('can_start') is True, 20), host.state.lines)
        self.assertIsNone(host.take_start(timeout=3))           # Lior was in the game: the rule of before (Start / START_AFTER_S)
        self.assertTrue(any('waiting for Lior' in line for line in host.state.lines) or
                        'Lior' in str(self.fields(host).get('resync') or host.state.lines), host.state.lines[-6:])

    def lan_resync_round(self, parked):
        host = self.resync_round(fakes.network(fakes.FakeMaster(reachable=False)), parked)
        invite = self.fields(host)['code']
        address, _port, _token = lobby.parse_invite(invite)
        joiner = self.flow('tobi', fakes.network(fakes.FakeMaster(reachable=False)))
        joiner.backend.chat_name = lambda: 'Tobi'
        joiner.backend.clipboard = invite.replace(address, '127.0.0.1')   # the test's host is this PC
        joiner.request('JOIN')
        return host, joiner

    def test_a_lan_resync_round_starts_by_itself_when_the_ended_rounds_players_are_back(self):
        host, joiner = self.lan_resync_round([3])
        mine = host.take_start(timeout=20)                     # no Start click
        self.assertIsNotNone(mine, (host.state.lines[-4:], host.logs[-6:]))
        self.assertEqual((mine.slot, mine.stand_in, mine.mode), (1, (3,), 'lan'))
        self.assertEqual(joiner.take_start(timeout=10).slot, 2)

    def test_a_lan_resync_round_waits_for_a_player_of_the_ended_round(self):
        host, joiner = self.lan_resync_round([])
        self.assertTrue(fakes.wait_for(lambda: self.fields(host).get('can_start') is True, 20), host.state.lines)
        self.assertIsNone(host.take_start(timeout=3))

    def test_the_slot_can_be_asked_for_and_a_third_player_is_parked(self):
        master = fakes.FakeMaster()
        host, save_id = self.continuing('lior', fakes.network(master, fakes.FakeNat(reachable=False)), '', 0, players=3,
                                        names={'1': 'Ana', '2': 'Tobi', '3': 'Lior'})
        host.request(f'CONTINUE|0|{save_id}||slot=3')
        self.wait_phase(host, 'hosting')
        self.assertEqual(master.called('create_game')[-1][2]['host_slot'], 3)
        joiner = self.flow('ana', fakes.network(master))
        joiner.backend.chat_name = lambda: 'Ana'
        joiner.request('JOINCODE|k7qx3fna')
        self.assertTrue(fakes.wait_for(lambda: self.both_ready(host), 20), host.state.lines)
        host.request('START')
        mine = host.take_start(timeout=15)
        self.assertEqual((mine.slot, mine.stand_in, mine.mode), (3, (2,), 'relay'))   # Tobi did not come: parked by the master's relay
        self.assertEqual(master.called('start')[-1][2].get('stand_in'), (2,))
        self.assertEqual(joiner.take_start(timeout=10).slot, 1)


class CancelledPreparation(FlowCase):
    """lobbyfix-1 (11 Dec, the owner's 'crash'): a Continue cancelled 4 s after its press had its preparation run on for
    30 s; then the launcher installed the session anyway and closed X4 for its restart. A cancelled host, continue or join
    never installs a session, never closes or restarts X4, and the page stays idle; the session made meanwhile is kept
    for reuse, and a later Continue of the same save works."""

    def continuing(self, name, start='x4ep1_gamestart_terran1'):
        runs = self.root / name / 'runs'
        save = runs / 'r1' / 'saves' / 'player'
        save.mkdir(parents=True)
        body = b'a saved game'
        (save / 'mine-t9000.xml.gz').write_bytes(body)
        sidecar = {'format': 'X4LAN_MILESTONE_SAVE_1', 'kind': 'player', 'name': 'mine-t9000', 'tick': 9000,
                   'file': 'mine-t9000.xml.gz', 'sha256': hashlib.sha256(body).hexdigest(), 'names': {'1': 'Ana'},
                   'collected': '2026-12-07 10:00:00', 'session': {'players': 2, 'mode': 'coop', 'base_start': start},
                   'recipe': {'open': []}, 'save_name': 'mine',
                   'game': {'id': 'a' * 16, 'name': 'Friday', 'played_ticks': 9000, 'tick_hz': 30}}
        (save / 'mine-t9000.json').write_text(json.dumps(sidecar))
        files = self.session_files(2)
        flow = self.flow(name, fakes.network(None), master_url=None, host_files=files, auto_start=False,
                         starts=fakes.STARTS)
        flow.backend.saved_games_folder = lambda: runs
        flow.backend.chat_name = lambda: 'Ana'
        flow.restart_asks = []
        flow.backend.restart_why = lambda made: flow.restart_asks.append(made) or None
        return flow, files, hashlib.sha256(body).hexdigest()[:16]

    def test_a_continue_cancelled_while_it_is_prepared_never_installs_or_restarts(self):
        host, files, save_id = self.continuing('host')
        building, release = netplay.threading.Event(), netplay.threading.Event()

        def build(saved, progress, cancelled):   # the continue's build: it does not stop mid-way (netkit.milestone_session)
            building.set()
            release.wait(10)
            return files
        host.backend.continue_session = build
        host.request(f'CONTINUE|0|{save_id}|X4 game')
        self.assertTrue(building.wait(5))
        self.wait_phase(host, 'preparing')
        lines = ' '.join(host.state.lines)   # a story start: the page says before that X4 will close once for it
        self.assertIn('Preparing the saved game: about half a minute...', lines)
        self.assertIn('Then X4 closes once and comes back with the saved game', lines)
        job = host.job
        host.request('CANCEL')
        host.request('CANCEL')                # the second click of the owner's log: phase idle
        self.assertEqual(host.state.phase, 'idle')
        release.set()                         # the build runs out after the cancel
        job.thread.join(5)
        self.assertFalse(job.thread.is_alive())
        self.assertEqual(host.backend.installed, [])       # nothing installed: X4 not closed, not restarted
        self.assertEqual(host.restart_asks, [])            # the restart step was not reached
        self.assertEqual(host.state.phase, 'idle')
        self.assertEqual([r for r in host.logs if 'cancelled: X4 stays as it is' in r],
                         ['netplay: cancelled: X4 stays as it is (HostJob CONTINUE: nothing installed, no restart)'])
        # a later Continue of the same save works (its session kept: made at once)
        host.backend.continue_session = lambda saved, progress, cancelled: files
        host.request(f'CONTINUE|0|{save_id}|X4 game')
        self.wait_phase(host, 'hosting')
        self.assertEqual(host.backend.installed, [files])

    def test_the_next_continue_waits_for_the_cancelled_preparation(self):
        host, files, save_id = self.continuing('host')
        release = netplay.threading.Event()
        builds = []

        def build(saved, progress, cancelled):
            builds.append(time.monotonic())
            if len(builds) == 1:
                release.wait(10)
            return files
        host.backend.continue_session = build
        host.request(f'CONTINUE|0|{save_id}|X4 game')
        self.assertTrue(fakes.wait_for(lambda: len(builds) == 1, 5))
        host.request('CANCEL')
        host.request(f'CONTINUE|0|{save_id}|X4 game')   # at once again: it waits, it does not build beside the first
        self.assertTrue(fakes.wait_for(lambda: 'Finishing the cancelled preparation first...' in host.state.lines, 5))
        self.assertEqual(len(builds), 1)
        release.set()
        self.wait_phase(host, 'hosting')
        self.assertEqual(len(builds), 2)
        self.assertEqual(host.backend.installed, [files])

    def test_a_restart_for_the_session_is_said_first_and_a_cancel_then_keeps_x4(self):
        host, files, save_id = self.continuing('host', start='x4ep1_gamestart_discover')
        host.backend.continue_session = lambda saved, progress, cancelled: files
        host.backend.restart_why = lambda made: 'a story session needs X4 to load this extension after the DLCs'
        from lockstep.launcher import nethost
        with mock.patch.object(nethost, 'RESTART_SAY_S', 5):
            host.request(f'CONTINUE|0|{save_id}|X4 game')
            self.assertTrue(fakes.wait_for(lambda: nethost.restart_line('CONTINUE') in host.state.lines, 5),
                            host.state.lines)
            self.assertIn('X4 needs a fresh start for this game: this is not a crash.', host.state.lines)
            job = host.job
            host.request('CANCEL')
            job.thread.join(5)
        self.assertEqual(host.backend.installed, [])
        self.assertEqual(host.state.phase, 'idle')
        self.assertTrue([r for r in host.logs if 'X4 closes once for this game (a story session' in r])
        self.assertTrue([r for r in host.logs if 'cancelled: X4 stays as it is' in r])
        # not cancelled: the notice, then the session
        with mock.patch.object(nethost, 'RESTART_SAY_S', 0.2):
            host.request(f'CONTINUE|0|{save_id}|X4 game')
            self.wait_phase(host, 'hosting')
        self.assertEqual(host.backend.installed, [files])

    def test_a_cancelled_join_installs_nothing(self):
        joiner = self.flow('joiner', fakes.network(None), master_url=None)
        job = netjoin.JoinJob(joiner, netplay.Request('JOIN'))
        job.cancel()
        with self.assertRaises(netplay.Cancelled):
            job.install(self.session_files(2))
        self.assertEqual(joiner.backend.installed, [])
        self.assertTrue([r for r in joiner.logs if 'cancelled: X4 stays as it is (JoinJob JOIN' in r])

    def test_the_lobby_backend_checks_right_before_a_restart(self):
        """netlobby.LobbyBackend.install_session: the job's check right before X4 takes the session and again right before
        X4 is started again with it; a check that raises (a cancelled job) leaves X4 as it is."""
        from lockstep.launcher import netlobby
        backend = object.__new__(netlobby.LobbyBackend)
        calls = []
        backend.game = mock.Mock(runs=mock.Mock(return_value=False), take=mock.Mock(side_effect=lambda form: calls.append('take') or False),
                                 start=mock.Mock(side_effect=lambda form: calls.append('start')))
        backend.note_played = lambda made: calls.append('played')
        files = self.session_files(2)
        cancelled = []

        def check():
            calls.append('check')
            if cancelled:
                raise netplay.Cancelled()
        with mock.patch.object(netlobby.extension, 'verify_overlay', lambda overlay: None):
            backend.install_session(files, lambda done: None, check=check)
            self.assertEqual(calls, ['check', 'take', 'check', 'start', 'played'])
            calls.clear()
            backend.game.take.side_effect = lambda form: calls.append('take') or cancelled.append(True) or False
            with self.assertRaises(netplay.Cancelled):   # cancelled while take() looked: no restart
                backend.install_session(files, lambda done: None, check=check)
        self.assertEqual(calls, ['check', 'take', 'check'])


class SlotSelect(FlowCase):
    """9 Dec (slot select): the lobby lists every slot with the name of the player who last played it (a continued game's
    saved names), who sits there now (the chat names the joins say), new players' slots; a joiner gets its own slot by
    name and may take another free one before the start (first come, every page sees it). Mocked flows, no X4."""

    continuing = ContinuedByAnyPlayer.continuing   # a continued game of saved names (its sidecar and session)

    def info(self, flow):
        return {row['slot']: row for row in self.fields(flow).get('slot_info') or []}

    def wait_field(self, flow, test, seconds=10):
        self.assertTrue(fakes.wait_for(lambda: test(self.fields(flow)), seconds), (flow.state.phase, self.fields(flow)))

    def test_a_continued_master_game_names_every_slot_and_a_joiner_takes_another(self):
        master = fakes.FakeMaster()
        host, save_id = self.continuing('ana', fakes.network(master, fakes.FakeNat(reachable=False)), 'Ana', 1, players=3,
                                        names={'1': 'Ana', '2': 'Ben', '3': 'Cleo'})
        host.request(f'CONTINUE|0|{save_id}|')
        self.wait_phase(host, 'hosting')
        created = master.called('create_game')[-1][2]
        self.assertEqual((created['host_name'], created['slot_names']), ('Ana', {1: 'Ana', 2: 'Ben', 3: 'Cleo'}))
        self.assertNotIn('new_slots', created)
        self.assertEqual(self.info(host)[2], {'slot': 2, 'last': 'Ben', 'new': False})
        joiner = self.flow('cleo', fakes.network(master))
        joiner.backend.chat_name = lambda: 'Cleo'
        joiner.request('JOINCODE|k7qx3fna')
        self.wait_phase(joiner, 'waiting', 20)
        self.wait_field(joiner, lambda f: f.get('slot') == 3 and f.get('slot_choice') is True)   # Cleo's own slot by name
        self.assertEqual(self.info(joiner)[3]['last'], 'Cleo')
        self.assertIn((3, 'Cleo'), [(row['slot'], row.get('name')) for row in self.fields(joiner)['players']])
        joiner.request('SLOT|2')                                       # Cleo plays Ben's player this time
        self.wait_field(joiner, lambda f: f.get('slot') == 2)
        self.wait_field(host, lambda f: [row['slot'] for row in f['players']] == [1, 2])
        self.assertEqual(self.fields(host)['players'][1].get('name'), 'Cleo')
        self.assertTrue(fakes.wait_for(lambda: joiner.game_now['slot'] == 2, 10), joiner.game_now)   # her reports name the place she plays
        self.assertTrue(any('Joined' in line and 'as player 2' in line for line in joiner.state.lines), joiner.state.lines)
        self.assertTrue(fakes.wait_for(lambda: self.fields(host).get('can_start') is True, 20), host.state.lines)
        host.request('START')
        self.assertEqual(host.take_start(timeout=15).stand_in, (3,))   # nobody in Cleo's slot now: parked
        self.assertEqual(joiner.take_start(timeout=10).slot, 2)

    def test_behind_a_resync_a_friend_has_his_name_and_the_fourth_place_again(self):
        """28 Dec, a player's report: behind a Resync in place the launcher took itself for a test lane (its options say lane 1
        by then), so it did not ask Steam for the player's name, and the friend from place 4 was put into the empty place 2."""
        from lockstep.launcher import lobby, netlobby
        master = fakes.FakeMaster()
        host, save_id = self.continuing('ana', fakes.network(master, fakes.FakeNat(reachable=False)), 'Ana', 1, players=4,
                                        names={'1': 'Ana', '2': 'Ben', '3': 'Cleo', '4': 'Dora'})
        host.request(f'CONTINUE|0|{save_id}|')
        self.wait_phase(host, 'hosting')
        profile_id = netlobby.profile.PROFILES[0]
        for patch in (mock.patch.dict(os.environ, {'X4LS_STEAM_NAME': '', 'X4LS_PLAYER_FILE': str(self.root / 'nobody.json')}),
                      mock.patch('lockstep.launcher.playername.steam_persona_name', return_value='Dora'),
                      mock.patch('lockstep.launcher.savedgames.profile_chat_name', return_value=''),
                      mock.patch.object(netlobby.rejoin, 'ROUNDS', [0])):
            patch.start()
            self.addCleanup(patch.stop)
        o = fakes.round_begins(lobby.LobbyOptions(lane=0, runs=self.root / 'runs', player_closes=True))
        self.assertEqual((o.lane, netlobby.player_name(o, profile_id)), (1, ('Dora', 'steam')))
        ended = {'rejoin': {'role': 'join', 'where': {'code': 'K7QX-3FNA'}},
                 'rejoin_info': {'role': 'join', 'mode': 'master', 'code': 'K7QX-3FNA', 'slot': 4, 'game_id': 'a' * 16}}
        again = fakes.round_begins(netlobby.next_round_options(o, ended, lambda text: None), kept=mock.Mock())
        joiner = self.flow('dora', fakes.network(master))
        joiner.config.rejoin = again.rejoin
        joiner.backend.chat_name = lambda: netlobby.player_name(again, profile_id)[0]
        joiner.request('JOINCODE|k7qx3fna')
        self.wait_phase(joiner, 'waiting', 20)
        self.assertTrue(fakes.wait_for(lambda: self.fields(joiner).get('slot') == 4, 10), self.fields(joiner).get('slot'))
        self.wait_field(joiner, lambda f: (4, 'Dora') in [(row['slot'], row.get('name')) for row in f.get('players') or ()])
        self.assertEqual(joiner.game_now['slot'], 4)
        page = fakes.round_begins(netlobby.next_round_options(again, {'to_page': True}, lambda text: None))   # and back on the page
        self.assertEqual(netlobby.player_name(page, profile_id), ('Dora', 'steam'))
        lane = fakes.round_begins(lobby.LobbyOptions(lane=2, runs=self.root / 'runs', player_closes=True))    # a test lane stays one
        lane = fakes.round_begins(netlobby.next_round_options(lane, {'to_page': True}, lambda text: None))
        self.assertEqual(netlobby.player_name(lane, netlobby.profile.PROFILES[1]), ('', 'none'))

    def test_two_players_racing_for_one_slot_the_second_is_told(self):
        master = fakes.FakeMaster()
        host, save_id = self.continuing('ana', fakes.network(master, fakes.FakeNat(reachable=False)), 'Ana', 1, players=3,
                                        names={'1': 'Ana', '2': 'Ben', '3': 'Cleo'})
        host.request(f'CONTINUE|0|{save_id}|')
        self.wait_phase(host, 'hosting')
        game = next(iter(master.games.values()))
        joiner = self.flow('ben', fakes.network(master))
        joiner.backend.chat_name = lambda: 'Ben'
        joiner.request('JOINCODE|k7qx3fna')
        self.wait_field(joiner, lambda f: f.get('slot') == 2 and f.get('slot_choice') is True, 20)
        master.add_player(game['game_id'])                             # someone else came first into slot 3
        joiner.request('SLOT|3')
        self.wait_field(joiner, lambda f: isinstance(f.get('notice'), dict) and 'taken' in f['notice']['text'])
        self.assertEqual(self.fields(joiner)['slot'], 2)

    def test_an_older_master_names_the_slots_on_the_hosts_page_only(self):
        master = fakes.FakeMaster(slots=False)
        host, save_id = self.continuing('ana', fakes.network(master, fakes.FakeNat(reachable=False)), 'Ana', 1, players=3,
                                        names={'1': 'Ana', '2': 'Ben', '3': 'Cleo'})
        host.request(f'CONTINUE|0|{save_id}|')
        self.wait_phase(host, 'hosting')
        self.assertEqual(self.info(host)[3]['last'], 'Cleo')            # the host's own save: its page has the names
        self.assertEqual(self.fields(host)['players'][0].get('name'), 'Ana')
        joiner = self.flow('cleo', fakes.network(master))
        joiner.backend.chat_name = lambda: 'Cleo'
        joiner.request('JOINCODE|k7qx3fna')
        self.wait_phase(joiner, 'waiting', 20)
        time.sleep(0.5)
        self.assertNotIn('slot_info', self.fields(joiner))              # nothing new for the joiner, and no Take
        self.assertNotIn('slot_choice', self.fields(joiner))
        joiner.request('SLOT|2')                                       # an older page cannot send it; if it came:
        self.wait_field(joiner, lambda f: isinstance(f.get('notice'), dict) and 'cannot change slots' in f['notice']['text'])

    def test_a_continue_with_more_players_shows_new_slots(self):
        master = fakes.FakeMaster()
        host, save_id = self.continuing('ana', fakes.network(master, fakes.FakeNat(reachable=False)), 'Ana', 1, players=2,
                                        names={'1': 'Ana', '2': 'Ben'})
        three = fakes.make_session(self.root / 'host-session-3', 3)
        host.backend.continue_session = lambda saved, progress, cancelled: three   # one new player
        host.request(f'CONTINUE|0|{save_id}|')
        self.wait_phase(host, 'hosting')
        self.assertEqual(master.called('create_game')[-1][2].get('new_slots'), (3,))
        self.assertEqual(self.info(host)[3], {'slot': 3, 'last': '', 'new': True})

    def three_from_two(self, master):
        """The owner's game of 11 Dec: a 2-player save (Ana, Ben) continued by 3: slot 3 is a new player."""
        host, save_id = self.continuing('ana', fakes.network(master, fakes.FakeNat(reachable=False)), 'Ana', 1, players=2,
                                        names={'1': 'Ana', '2': 'Ben'})
        three = fakes.make_session(self.root / 'host-session-3', 3)
        host.backend.continue_session = lambda saved, progress, cancelled: three
        host.request(f'CONTINUE|0|{save_id}|')
        self.wait_phase(host, 'hosting')
        return host

    def joined(self, master, name, slot):
        joiner = self.flow(name.lower(), fakes.network(master))
        joiner.backend.chat_name = lambda: name
        joiner.request('JOINCODE|k7qx3fna')
        self.wait_field(joiner, lambda f: f.get('slot') == slot and f.get('slot_choice') is True, 20)
        return joiner

    def test_the_newcomer_joins_first_and_the_host_swaps_the_two(self):
        """slotui-1 (11 Dec): the newcomer joining first lands in the new slot 3, the saved player then gets slot 2 by
        name; the host's Move (MOVE|2|3) swaps them: each joiner's page names its new slot and says the host moved it;
        the host's log names each slot's seat (no names). Mocked flows, no X4."""
        master = fakes.FakeMaster()
        host = self.three_from_two(master)
        self.wait_field(host, lambda f: f.get('slot_move') is True)   # once the master's lobby answer says host_move
        zed = self.joined(master, 'Zed', 3)                             # a new player: the new slot, not Ben's
        ben = self.joined(master, 'Ben', 2)                             # by name: his own
        self.wait_field(host, lambda f: sorted(row['slot'] for row in f['players']) == [1, 2, 3])
        self.assertTrue(any("the lobby's slots: 1 host, 2 " in line and "(the save's player of this slot)" in line
                            and '3 ' in line and '(a new player)' in line for line in host.logs), host.logs[-8:])
        self.assertFalse(any('Zed' in line or 'Ben' in line for line in host.logs if 'lobby\'s slots' in line))
        host.request('MOVE|2|3')
        self.wait_field(zed, lambda f: f.get('slot') == 2 and 'The host moved you to player 2' in (f.get('notice') or {}).get('text', ''))
        self.wait_field(ben, lambda f: f.get('slot') == 3)
        self.wait_field(host, lambda f: {row['slot']: row.get('name') for row in f['players']} == {1: 'Ana', 2: 'Zed', 3: 'Ben'})
        self.assertEqual(master.called('move')[-1][1][2:], (2, 3))
        self.assertTrue(any('the host moved player 2 to slot 3' in line for line in host.logs), host.logs[-6:])
        host.request('MOVE|1|2')                                        # the host's own: refused, said on its page
        self.wait_field(host, lambda f: 'your own player' in (f.get('notice') or {}).get('text', ''))

    def test_an_older_master_has_no_host_move_and_the_page_says_take(self):
        master = fakes.FakeMaster()
        master.host_move = False
        host = self.three_from_two(master)
        self.assertIs(self.fields(host).get('slot_move'), False)
        self.joined(master, 'Zed', 3)
        host.request('MOVE|3|2')
        self.wait_field(host, lambda f: 'presses Take' in (f.get('notice') or {}).get('text', ''))
        self.assertFalse(master.called('move'))

    def test_a_lan_game_of_eight_a_joiner_takes_slot_8_and_the_host_slot_is_refused(self):
        host = self.flow('host', fakes.network(fakes.FakeMaster(reachable=False)), host_files=self.session_files(8))
        host.backend.chat_name = lambda: 'Ana'
        host.request('HOST|0|8|')
        self.wait_phase(host, 'hosting')
        invite = self.fields(host)['code']
        joiner = self.flow('joiner', fakes.network(fakes.FakeMaster(reachable=False)))
        joiner.backend.chat_name = lambda: 'Dan'
        joiner.backend.clipboard = invite.replace(lobby.parse_invite(invite)[0], '127.0.0.1')
        joiner.request('JOIN')
        self.wait_field(joiner, lambda f: f.get('slot') == 2 and f.get('slot_choice') is True, 20)
        self.assertEqual(self.fields(joiner)['players'][0].get('name'), 'Ana')
        joiner.request('SLOT|8')
        self.wait_field(joiner, lambda f: f.get('slot') == 8)
        self.wait_field(host, lambda f: [(row['slot'], row.get('name')) for row in f['players']] == [(1, 'Ana'), (8, 'Dan')])
        joiner.request('SLOT|1')                                       # the host's
        self.wait_field(joiner, lambda f: isinstance(f.get('notice'), dict) and "host's slot" in f['notice']['text'])
        self.assertEqual(self.fields(joiner)['slot'], 8)


class LanSlotTake(unittest.TestCase):
    """The LAN lobby's take (netlan.GameHost.take), without sockets: first come, the host's slot, a slot of the game."""

    class Lines:
        def __init__(self):
            self.sent = []
            self.closed = False
            self.sock = None

    def host(self):
        host = netlan.GameHost.__new__(netlan.GameHost)
        host.clients, host.host_slot, host.away, host.told, host.slot_info, host.host_name = 3, 1, {}, None, [], 'Ana'
        host.log = lambda line: None
        host.players = {}
        for slot in (2, 3):
            host.players[slot] = netlan.Player(self.Lines(), '10.0.0.%d' % slot, '10.0.0.1', ready=True, legacy=False,
                                               name=('Ben', 'Cleo')[slot - 2])
        host.answer = lambda lines, message: lines.sent.append(message) or True
        return host

    def test_first_come_and_the_rules(self):
        host = self.host()
        ben = host.players[2]
        self.assertEqual(host.take(2, 3), 2)                       # Cleo holds 3
        self.assertIn({'slot_refused': 'player 3 is taken', 'slot': 2}, ben.lines.sent)
        self.assertEqual(host.take(2, 1), 2)
        self.assertEqual(host.take(2, 4), 2)                       # a game of 3
        self.assertEqual(host.take(2, 'x'), 2)
        del host.players[3]                                        # Cleo left
        self.assertEqual(host.take(2, 3), 3)
        self.assertEqual(sorted(host.players), [3])
        self.assertIn({'moved': 3}, ben.lines.sent)
        here = [m for m in ben.lines.sent if 'here' in m][-1]
        self.assertTrue(here['slot_choice'])
        self.assertEqual([(row['slot'], row.get('name')) for row in here['players']], [(1, 'Ana'), (3, 'Ben')])

    def test_the_hosts_move_and_swap(self):
        """slotui-1: the host's Move on a LAN game: to a free slot, or a swap (each joiner hears moved, every page the
        new rows even though the same slots stay taken); never the host's slot."""
        host = self.host()
        ben, cleo = host.players[2], host.players[3]
        self.assertIsNone(host.move(2, 3))                         # Cleo sits there: the two swap
        self.assertEqual((host.players[3], host.players[2]), (ben, cleo))
        self.assertIn({'moved': 3}, ben.lines.sent)
        self.assertIn({'moved': 2}, cleo.lines.sent)
        here = [m for m in ben.lines.sent if 'here' in m][-1]
        self.assertEqual([(row['slot'], row.get('name')) for row in here['players']], [(1, 'Ana'), (2, 'Cleo'), (3, 'Ben')])
        self.assertEqual(host.move(2, 1), "that is the host's slot")
        self.assertEqual(host.move(1, 2), "that is the host's slot")
        self.assertEqual(host.move(2, 4), 'not a slot of this game')
        del host.players[3]
        self.assertEqual(host.move(3, 2), 'nobody sits in player 3')
        self.assertIsNone(host.move(2, 3))                         # to a free slot
        self.assertEqual(sorted(host.players), [3])


class HostOnTheLan(FlowCase):
    def test_no_master_means_the_lan_lobby_and_a_joiner_downloads_the_session(self):
        master = fakes.FakeMaster(reachable=False)
        host = self.flow('host', fakes.network(master), host_files=self.session_files(2))
        host.request('HOST|0|2|')
        self.wait_phase(host, 'hosting')
        invite = self.fields(host)['code']
        self.assertTrue(invite.startswith('X4MP-'), invite)
        self.assertEqual(host.backend.clipboard, invite)
        self.assertTrue(any('could not be reached' in line for line in host.state.lines), host.state.lines)
        self.assertEqual(self.fields(host)['network']['mode'], 'lan')
        address, port, token = lobby.parse_invite(invite)
        joiner = self.flow('joiner', fakes.network(fakes.FakeMaster(reachable=False)))
        joiner.backend.clipboard = invite.replace(address, '127.0.0.1')   # the test's host is this PC
        joiner.request('JOIN')
        start = joiner.take_start(timeout=20)
        self.assertIsNotNone(start, (joiner.state.lines, joiner.logs[-6:]))
        host_start = host.take_start(timeout=10)
        self.assertEqual((start.slot, start.clients, start.mode, start.relay_host, start.port, start.token),
                         (2, 2, 'lan', '127.0.0.1', self.port, token))
        self.assertEqual((host_start.slot, host_start.relay_host, host_start.token), (1, '127.0.0.1', token))
        self.assertEqual((start.here, host_start.here), ((1, 2), (1, 2)))
        self.assertEqual(host_start.relay.allow_from, ('127.0.0.1',))
        self.assertEqual(len(self.builds), 1)                       # the joiner built its overlay here
        command = self.builds[0]
        self.assertEqual(Path(command[command.index('--gate-dll') + 1]), joiner.config.kit.gate_dll.resolve())
        self.assertIn('--session', command)
        self.assertEqual(joiner.backend.installed[0].overlay, start.overlay)
        save = start.snapshot.read_bytes()
        self.assertEqual(save, host.backend.host_files.snapshot.read_bytes())
        self.wait_phase(joiner, 'loading')                         # the joiner's countdown has its seconds too
        seconds = self.fields(joiner)['load_in']
        self.assertTrue(0 < seconds <= 20, seconds)                # this test's joiner cannot tell its page: the long wait
        self.assertEqual(joiner.state.lines[0], 'Starting the game: you are player 2 of 2.')   # no number

    def test_a_private_lan_game_needs_the_invite_codes_token(self):
        host = self.flow('host', fakes.network(None), master_url=None, host_files=self.session_files(2))
        host.request('HOST|0|2|')
        self.wait_phase(host, 'hosting')
        joiner = self.flow('joiner', fakes.network(None), master_url=None)
        joiner.request(f'JOINCODE|127.0.0.1:{self.port}')       # an address: no token
        self.wait_phase(joiner, 'error')
        self.assertIn('The host refused', joiner.state.lines[0])
        self.assertIn('invite code', joiner.state.lines[1])

    def test_a_public_lan_game_takes_a_joiner_by_address_and_another_release_is_refused(self):
        host = self.flow('host', fakes.network(None), master_url=None, host_files=self.session_files(3))
        host.request('HOST|1|3|LAN party')
        self.wait_phase(host, 'hosting')
        self.assertEqual(fakes.FakeAnnouncer.made[0].fields['code'], '-')
        other = self.flow('other', fakes.network(None), master_url=None, release='fedcba987654-000000000000')
        other.request(f'JOINCODE|127.0.0.1:{self.port}')
        self.wait_phase(other, 'error')
        self.assertIn('release', other.state.lines[1])
        joiner = self.flow('joiner', fakes.network(None), master_url=None)
        joiner.request(f'JOINCODE|127.0.0.1:{self.port}')
        self.wait_phase(joiner, 'waiting', 20)
        self.assertTrue(fakes.wait_for(lambda: '2 of 3' in ' '.join(host.state.lines)), host.state.lines)
        self.assertIsNone(host.take_start(timeout=0.5))             # three slots: the third is not there


class CommonLoad(FlowCase):
    """9 Dec (no long countdown before the load, only 3, 2, 1): a player is ready once its X4 shows
    the page; with every page up the host's load second is netplay.LOAD_LEAD_S ahead (2-3 s), never a long number on
    the page. A player that did not say so (an older launcher, a page that never came) keeps the long wait; everyone
    gets the one second the host set. Mocked flows (fake master, fake backends), no X4."""

    def lan_game(self, host_page=True, joiner_page=True):
        master = fakes.FakeMaster(reachable=False)
        host = self.flow('host', fakes.network(master), host_files=self.session_files(2))
        host.backend.page = host_page
        host.request('HOST|0|2|')
        self.wait_phase(host, 'hosting')
        invite = self.fields(host)['code']
        address = lobby.parse_invite(invite)[0]
        joiner = self.flow('joiner', fakes.network(fakes.FakeMaster(reachable=False)))
        joiner.backend.page = joiner_page
        joiner.backend.clipboard = invite.replace(address, '127.0.0.1')
        joiner.request('JOIN')
        start = joiner.take_start(timeout=20)
        self.assertIsNotNone(start, (joiner.state.lines, joiner.logs[-6:]))
        host_start = host.take_start(timeout=10)
        self.assertIsNotNone(host_start, host.logs[-6:])
        return host, joiner, host_start, start

    def test_every_page_up_loads_a_few_seconds_after_the_start(self):
        before = time.time()
        host, joiner, host_start, start = self.lan_game()
        self.assertEqual(start.arm_at, host_start.arm_at)                  # one second for everyone
        self.assertLessEqual(host_start.arm_at - before, netplay.LOAD_LEAD_S + 10)   # not the 20 s load_wait of this rig
        self.assertGreaterEqual(host_start.arm_at - time.time(), netplay.LOAD_LEAD_S - 2)
        self.assertEqual(joiner.backend.page_waits, [netplay.PAGE_UP_WAIT_S])   # the joiner's ready waited for its page
        self.assertTrue(any('every player\'s page is up' in line for line in host.logs), host.logs[-6:])

    def test_a_joiner_without_its_page_keeps_the_long_wait_for_everyone(self):
        before = time.time()
        host, joiner, host_start, start = self.lan_game(joiner_page=False)
        self.assertEqual(start.arm_at, host_start.arm_at)
        self.assertGreaterEqual(host_start.arm_at - before, 19)            # load_wait (20 s here): its config before its page
        self.assertTrue(any('the long wait' in line for line in host.logs), host.logs[-6:])

    def test_a_host_without_its_page_keeps_the_long_wait(self):
        before = time.time()
        host, joiner, host_start, start = self.lan_game(host_page=False)
        self.assertEqual(start.arm_at, host_start.arm_at)
        self.assertGreaterEqual(host_start.arm_at - before, 19)

    def test_the_page_never_shows_a_long_number(self):
        host, joiner, host_start, start = self.lan_game(joiner_page=False)   # 20 s to the load
        for flow, line in ((joiner, 'Starting the game: you are player 2 of 2.'),
                           (host, 'Starting the game: you are player 1 of 2, the host.')):
            self.wait_phase(flow, 'loading')
            self.assertTrue(fakes.wait_for(lambda: flow.state.lines and flow.state.lines[0] == line), flow.state.lines)
            self.assertFalse([text for text in flow.state.lines if 'loads in' in text], flow.state.lines)
            left = self.fields(flow)['load_in']                             # the page counts the last 3 s from it
            self.assertAlmostEqual(left, start.arm_at - time.time(), delta=1.5)
            flow.session_running(tick=lambda: 0)
            self.wait_phase(flow, 'session')
            self.assertIn('load_in', self.fields(flow))                     # 'session' carries it too (read once)

    def test_an_older_joiner_says_no_page_and_the_lan_host_keeps_the_long_wait(self):
        host = netlan.GameHost.__new__(netlan.GameHost)
        host.players = {2: netlan.Player(None, '10.0.0.2', '10.0.0.1', ready=True, legacy=False, page=True),
                        3: netlan.Player(None, '10.0.0.3', '10.0.0.1', ready=True, legacy=True)}
        self.assertFalse(host.all_on_page())                                # slot 3: an older launcher
        host.players[3].page = True
        self.assertTrue(host.all_on_page())

    def test_a_master_joiner_and_host_say_their_page_is_up(self):
        master = fakes.FakeMaster()
        host = self.flow('host', fakes.network(master, fakes.FakeNat(reachable=False)), host_files=self.session_files(2))
        host.backend.page = True
        host.request('HOST|1|2|Friday')
        self.wait_phase(host, 'hosting')
        game = next(iter(master.games.values()))
        joiner = self.flow('joiner', fakes.network(master))
        joiner.backend.page = True
        joiner.request('JOINCODE|k7qx3fna')
        self.assertIsNotNone(host.take_start(timeout=15), host.logs[-6:])
        self.assertIsNotNone(joiner.take_start(timeout=15), joiner.logs[-6:])
        self.assertEqual(master.called('ready')[0][2].get('page'), True)
        self.assertEqual(master.called('start')[-1][2].get('page'), True)

    def test_an_unknown_page_sends_no_page_field(self):
        """A launcher that cannot tell (and an older one) sends no page: the master keeps its long wait."""
        master = fakes.FakeMaster()
        host = self.flow('host', fakes.network(master, fakes.FakeNat(reachable=False)), host_files=self.session_files(2))
        host.request('HOST|1|2|Friday')
        self.wait_phase(host, 'hosting')
        game = next(iter(master.games.values()))
        joiner = self.flow('joiner', fakes.network(master))
        joiner.request('JOINCODE|k7qx3fna')
        self.assertIsNotNone(joiner.take_start(timeout=15), joiner.logs[-6:])
        self.assertNotIn('page', master.called('ready')[0][2])
        self.assertNotIn('page', master.called('start')[-1][2])

    def test_the_load_second_and_the_seconds_left(self):
        self.assertEqual(netplay.load_second(4, clock=lambda: 100.0), 104)
        self.assertEqual(netplay.load_second(4, clock=lambda: 100.2), 105)   # at least 4 s: a whole second up
        self.assertEqual(netplay.load_in(104, clock=lambda: 101.25), 2.75)
        self.assertEqual(netplay.load_in(104, clock=lambda: 105.0), 0)
        self.assertNotRegex(netplay.loading_line(2, 3), r'\d+ s')


class PreparedGame(FlowCase):
    """The joiner's pre-load check (lobbyfix-1/-2, 12 Dec, the owner's order): before X4 loads a joined game, the joiner's
    prepared game (session files + overlay, fresh or kept) is compared with the host's recipe and the host's fingerprint
    (prepfinger); with X4MP_PREPARED_CHECK=enforce a difference is deleted, fetched and built again, compared again;
    still different: a refusal, no load. These tests run enforced; the release default (log only) is PreparedGameLogOnly.
    Mocked flows (fake builds, fake backends), no X4."""

    def setUp(self):
        super().setUp()
        self.tampered_builds = 0
        patcher = mock.patch.dict(os.environ, {'X4MP_PREPARED_CHECK': 'enforce'})
        patcher.start()
        self.addCleanup(patcher.stop)

    def builder(self, tamper=lambda out, number: None):
        """The fake build, with tamper(out, build number) after it (a file changed by hand after the build)."""
        inner = fakes.fake_build(self.builds)

        def run(command, cwd=None, capture_output=True, text=True, encoding=None, errors=None):
            result = inner(command, cwd=cwd, capture_output=capture_output, text=text)
            tamper(Path(command[command.index('--out') + 1]), len(self.builds))
            return result
        patcher = mock.patch.object(netkit.subprocess, 'run', run)
        patcher.start()
        self.addCleanup(patcher.stop)

    def host_fingerprint(self, change):
        """The host's fingerprint changed by change(found) (the host's PC prepared another game than it serves)."""
        from lockstep.launcher import prepfinger
        real = prepfinger.of_session

        def of_session(files, release):
            found = real(files, release)
            if 'host-session' in str(files.overlay):
                change(found)
                found['digest'] = prepfinger.digest(found)
            return found
        patcher = mock.patch.object(prepfinger, 'of_session', of_session)
        patcher.start()
        self.addCleanup(patcher.stop)

    def lan_join(self, host_files=None):
        host = self.flow('host', fakes.network(fakes.FakeMaster(reachable=False)), host_files=host_files or self.session_files(2))
        host.request('HOST|0|2|')
        self.wait_phase(host, 'hosting')
        invite = self.fields(host)['code']
        address = lobby.parse_invite(invite)[0]
        joiner = self.flow('joiner', fakes.network(fakes.FakeMaster(reachable=False)))
        joiner.backend.clipboard = invite.replace(address, '127.0.0.1')
        joiner.request('JOIN')
        return host, joiner

    def joined(self, host, joiner):
        start = joiner.take_start(timeout=20)
        self.assertIsNotNone(start, (joiner.state.lines, joiner.logs[-8:]))
        self.assertIsNotNone(host.take_start(timeout=10), host.logs[-6:])
        self.assertEqual(len(joiner.backend.installed), 1)
        installed = joiner.backend.installed[0]
        self.assertEqual(installed.snapshot.read_bytes(), host.backend.host_files.snapshot.read_bytes())
        return installed

    def refused(self, joiner, item):
        self.wait_phase(joiner, 'error', 20)
        self.assertIn(f'This PC could not prepare the same game as the host: {item}.', joiner.state.lines)
        self.assertEqual(joiner.backend.installed, [])                    # nothing was loaded
        lines = [r for r in joiner.logs if 'prepared games equal: no' in r]
        self.assertEqual(len(lines), 2, joiner.logs[-8:])
        self.assertIn(f'prepared games equal: no: {item}: deleted, fetched and built again', lines[0])
        self.assertIn(f'prepared games equal: no: {item} (after fetching and building again)', lines[1])

    def test_equal_games_take_the_quiet_path(self):
        host, joiner = self.lan_join()
        self.joined(host, joiner)
        self.assertEqual(len(self.builds), 1)
        self.assertFalse([r for r in joiner.logs if 'prepared games equal: no' in r])
        self.assertEqual(len([r for r in joiner.logs if 'prepared games equal: yes (this PC against the host\'s), fingerprint' in r]), 1)
        self.assertTrue(fakes.wait_for(lambda: [r for r in host.logs if 'player 2: prepared games equal: yes' in r]),
                        host.logs[-8:])
        self.assertEqual(len([r for r in host.logs if 'netplay: prepared game fingerprint' in r]), 1)

    def test_an_overlay_file_changed_by_hand_is_caught_and_built_again(self):
        """Changed after the build, its manifest not: the check against the recipe (the manifest) catches it."""
        def tamper(out, number):
            if number == 1:
                (out / 'md' / 'setup.xml').write_bytes(b'<mdscript name="Changed"/>\n')
        self.builder(tamper)
        host, joiner = self.lan_join()
        installed = self.joined(host, joiner)
        self.assertEqual(len(self.builds), 2)
        self.assertEqual((Path(installed.overlay) / 'md' / 'setup.xml').read_bytes(), fakes.SETUP_MD)
        self.assertEqual([r for r in joiner.logs if 'prepared games equal: no' in r],
                         ['netplay: prepared games equal: no: overlay: deleted, fetched and built again'])
        self.assertEqual(len([r for r in joiner.logs if 'prepared games equal: yes' in r]), 1)

    def test_an_overlay_file_changed_with_its_manifest_is_caught_by_the_hosts_fingerprint(self):
        def tamper(out, number):
            if number == 1:
                (out / 'aiscripts').mkdir()
                (out / 'aiscripts' / 'order.fight.xml').write_bytes(b'<diff/>\n')
                fakes.overlay_manifest(out)
        self.builder(tamper)
        host, joiner = self.lan_join()
        installed = self.joined(host, joiner)
        self.assertEqual(len(self.builds), 2)
        self.assertFalse((Path(installed.overlay) / 'aiscripts').exists())
        self.assertIn('netplay: prepared games equal: no: overlay: deleted, fetched and built again', joiner.logs)

    def test_an_overlay_apart_after_the_second_build_is_refused(self):
        self.builder(lambda out, number: (out / 'md' / 'setup.xml').write_bytes(b'<mdscript name="Changed"/>\n'))
        host, joiner = self.lan_join()
        self.refused(joiner, 'overlay')
        self.assertEqual(len(self.builds), 2)

    def test_a_config_line_apart_is_refused_after_the_second_try(self):
        files = self.session_files(2)
        with open(Path(files.overlay) / 'ui' / 'config.lua.append', 'a') as handle:   # the host's overlay, one line more
            handle.write('X4LAN_CONFIG.native_gate_extra = true\n')
        fakes.overlay_manifest(files.overlay)
        host, joiner = self.lan_join(files)
        self.refused(joiner, 'config')
        self.assertEqual(len(self.builds), 2)
        self.assertTrue(fakes.wait_for(lambda: not [r for r in host.logs if 'prepared games equal: yes' in r]))

    def test_a_save_changed_after_its_download_is_fetched_again(self):
        real = netjoin.JoinJob.lan_session
        calls = []

        def lan_session(job, answer, game, address):
            files = real(job, answer, game, address)
            calls.append(files)
            if len(calls) == 1:   # a stale save in the prepared copy (changed after its check)
                Path(files.snapshot).write_bytes(b'SAVE-stale')
            return files
        with mock.patch.object(netjoin.JoinJob, 'lan_session', lan_session):
            host, joiner = self.lan_join()
            self.joined(host, joiner)
        self.assertEqual(len(calls), 2)
        self.assertEqual(len(self.builds), 2)   # everything fetched and built again
        self.assertIn('netplay: prepared games equal: no: save: deleted, fetched and built again', joiner.logs)

    def test_a_save_apart_from_the_hosts_is_refused(self):
        self.host_fingerprint(lambda found: found.update(save='f' * 64))
        host, joiner = self.lan_join()
        self.refused(joiner, 'save')
        self.assertTrue(fakes.wait_for(lambda: not joiner.job or not joiner.job.alive(), 10))

    def test_a_wrong_slot_role_is_refused(self):
        self.host_fingerprint(lambda found: found['slots']['2'].update(role='new player', start='x4ep1_gamestart_tutorial'))
        host, joiner = self.lan_join()
        self.refused(joiner, 'slot 2 role')

    def test_a_host_without_a_fingerprint_joins_with_one_line(self):
        from lockstep.launcher import nethost
        with mock.patch.object(nethost.HostJob, 'fingerprint', lambda job, files: None):
            host, joiner = self.lan_join()
            self.joined(host, joiner)
        self.assertEqual(len([r for r in joiner.logs if 'the host sent no fingerprint' in r]), 1, joiner.logs[-8:])
        self.assertFalse([r for r in host.logs if 'prepared games equal' in r])

    def test_without_enforce_a_difference_is_logged_and_loaded(self):
        self.host_fingerprint(lambda found: found.update(save='f' * 64))
        for value in ('0', '', 'log'):
            with self.subTest(value=value), mock.patch.dict(os.environ, {'X4MP_PREPARED_CHECK': value}):
                from lockstep.launcher import prepfinger
                self.assertFalse(prepfinger.check_on())
        self.assertTrue(prepfinger.check_on({'X4MP_PREPARED_CHECK': ' Enforce '}))

    def test_a_direct_games_check_in_carries_both_fingerprints(self):
        """A master game in direct mode: the host's check-in answer carries its fingerprint, the joiner's check-in its
        own; the host's log says whether they are equal; the joiner refuses a difference before its load."""
        master = fakes.FakeMaster()
        host = self.flow('host', fakes.network(master, fakes.FakeNat(reachable=True)), host_files=self.session_files(2))
        host.request('HOST|1|2|Friday')
        self.wait_phase(host, 'hosting')
        game = next(iter(master.games.values()))
        slot = master.add_player(game['game_id'], ready=True)
        self.assertIsNotNone(host.take_start(timeout=10), host.logs[-5:])
        theirs = host.job.prepared
        answers = []
        reached = netlan.check_in([('127.0.0.1', self.port)], game['game_id'], slot, answers=answers,
                                  prepared=dict(theirs, save='f' * 64))
        self.assertEqual(reached, '127.0.0.1')
        self.assertEqual(answers[0]['prepared'], theirs)
        self.assertTrue(fakes.wait_for(lambda: [r for r in host.logs if f'player {slot}: prepared games equal: no: save' in r]),
                        host.logs[-6:])
        logs = []
        job = mock.Mock(flow=mock.Mock(log=logs.append))
        netjoin.JoinJob.compare_at_check_in(job, {'slot': slot, 'prepared_mine': theirs}, answers[0])
        self.assertIn('(check-in)', logs[-1])
        with self.assertRaises(netplay.JobFailed) as refused:
            netjoin.JoinJob.compare_at_check_in(job, {'slot': slot, 'prepared_mine': dict(theirs, release='other')},
                                                answers[0])
        self.assertIn('could not prepare the same game as the host: release', str(refused.exception.args[0]))
        with mock.patch.dict(os.environ, {'X4MP_PREPARED_CHECK': ''}):   # the release default: logged, not refused
            netjoin.JoinJob.compare_at_check_in(job, {'slot': slot, 'prepared_mine': dict(theirs, release='other')},
                                                answers[0])
        self.assertIn('prepared games equal: no: release (check-in;', logs[-2])
        self.assertEqual('netplay: the prepared-game check only logs: loaded all the same', logs[-1])
        netjoin.JoinJob.compare_at_check_in(job, {'slot': slot, 'prepared_mine': theirs}, {'ok': True})   # an older host
        self.assertIn('the host sent no fingerprint at the check-in', logs[-1])


class PreparedGameLogOnly(PreparedGame):
    """The release default (0.26.5.6): the pre-load check only LOGS. One compare, 'prepared games equal: yes' or
    'no: <item>' in the joiner's log (the host's says the same per player), and the game loads all the same: no deletion,
    no second fetch or build, never a refusal; a fault of the check itself is one line, not a stop. Mocked, no X4."""

    def setUp(self):
        super().setUp()
        patcher = mock.patch.dict(os.environ, {'X4MP_PREPARED_CHECK': ''})
        patcher.start()
        self.addCleanup(patcher.stop)

    def logged_and_loaded(self, joiner, item):
        lines = [r for r in joiner.logs if 'prepared games equal: no' in r]
        self.assertEqual(len(lines), 1, joiner.logs[-8:])
        self.assertTrue(lines[0].startswith(f'netplay: prepared games equal: no: {item} ('), lines[0])
        self.assertIn('netplay: the prepared-game check only logs: loaded all the same (X4MP_PREPARED_CHECK=enforce '
                      'would fetch again and refuse)', joiner.logs)
        self.assertEqual(len(self.builds), 1)                     # never built again

    def test_equal_games_take_the_quiet_path(self):
        super().test_equal_games_take_the_quiet_path()

    def test_a_save_apart_from_the_hosts_is_logged_and_loaded(self):
        self.host_fingerprint(lambda found: found.update(save='f' * 64))
        host, joiner = self.lan_join()
        self.joined(host, joiner)
        self.logged_and_loaded(joiner, 'save')
        self.assertTrue(fakes.wait_for(lambda: [r for r in host.logs if 'player 2: prepared games equal: no: save' in r]),
                        host.logs[-8:])

    def test_an_overlay_file_changed_by_hand_is_logged_and_loaded(self):
        def tamper(out, number):
            if number == 1:
                (out / 'md' / 'setup.xml').write_bytes(b'<mdscript name="Changed"/>\n')
        self.builder(tamper)
        host, joiner = self.lan_join()
        self.joined(host, joiner)
        self.logged_and_loaded(joiner, 'overlay')

    def test_a_wrong_slot_role_is_logged_and_loaded(self):
        self.host_fingerprint(lambda found: found['slots']['2'].update(role='new player', start='x4ep1_gamestart_tutorial'))
        host, joiner = self.lan_join()
        self.joined(host, joiner)
        self.logged_and_loaded(joiner, 'slot 2 role')

    def test_a_fault_of_the_check_itself_never_stops_the_join(self):
        from lockstep.launcher import prepfinger
        with mock.patch.object(prepfinger, 'self_check', side_effect=RuntimeError('broken')):
            host, joiner = self.lan_join()
            self.joined(host, joiner)
        self.assertIn('netplay: prepared games equal: not known (the check failed: RuntimeError: broken); loaded all the '
                      'same', joiner.logs)

    # the enforced refusals of PreparedGame do not apply here
    test_an_overlay_file_changed_by_hand_is_caught_and_built_again = None
    test_an_overlay_file_changed_with_its_manifest_is_caught_by_the_hosts_fingerprint = None
    test_an_overlay_apart_after_the_second_build_is_refused = None
    test_a_config_line_apart_is_refused_after_the_second_try = None
    test_a_save_changed_after_its_download_is_fetched_again = None
    test_a_save_apart_from_the_hosts_is_refused = None
    test_a_wrong_slot_role_is_refused = None
    test_without_enforce_a_difference_is_logged_and_loaded = None
    test_a_direct_games_check_in_carries_both_fingerprints = None
    test_a_host_without_a_fingerprint_joins_with_one_line = None


class SameDlcs(FlowCase):
    """A joiner's X4 runs the official DLCs of the host's world, else the join stops before X4 starts (netjoin.check_dlcs:
    the save's <patches> header against this PC's DLC folders)."""
    SAVE = ('<?xml version="1.0" encoding="UTF-8"?>\n<savegame>\n<info>\n<game id="X4" version="900"/>\n<patches>\n'
            '<patch extension="ego_dlc_split" version="900" name="Split Vendetta"/>\n'
            '<patch extension="ego_dlc_boron" version="900" name="Kingdom End"/>\n<history>\n</history>\n</patches>\n'
            '</info>\n<universe/>\n</savegame>\n')
    HOST_DLCS = {'ego_dlc_split': '900', 'ego_dlc_boron': '900'}

    def joined(self, installed):
        import gzip
        patcher = mock.patch.dict(os.environ, {'X4MP_LOBBY_FIRST': '0'})
        patcher.start()
        self.addCleanup(patcher.stop)
        files = fakes.make_session(self.root / 'host-session', 3, save=gzip.compress(self.SAVE.encode()))
        host = self.flow('host', fakes.network(None), master_url=None, host_files=files)
        host.request('HOST|1|3|LAN party')
        self.wait_phase(host, 'hosting')
        joiner = self.flow('joiner', fakes.network(None), master_url=None)
        joiner.backend.installed_dlcs = lambda: installed
        joiner.request(f'JOINCODE|127.0.0.1:{self.port}')
        return joiner

    def test_the_same_dlcs_join(self):
        joiner = self.joined(dict(self.HOST_DLCS))
        self.wait_phase(joiner, 'waiting', 20)
        self.assertEqual(len(self.builds), 1)

    def test_unknown_dlcs_are_not_checked(self):
        joiner = self.joined(None)          # a backend that cannot say (the fakes, a kit without an installation)
        self.wait_phase(joiner, 'waiting', 20)

    def test_a_missing_dlc_stops_the_join_before_the_overlay(self):
        joiner = self.joined({'ego_dlc_split': '900'})
        self.wait_phase(joiner, 'error', 20)
        self.assertIn('does not have: Kingdom End', joiner.state.lines[0])
        self.assertIn('install them in Steam', joiner.state.lines[1])
        self.assertEqual(self.builds, [])
        self.assertEqual(joiner.backend.installed, [])

    def test_a_dlc_switched_off_here_stops_the_join(self):
        # issue #10 (16 Dec): X4LS_DLC_OFF=ego_dlc_boron on the joiner; it has Kingdom End installed, runs it not, and joined
        from lockstep.launcher import game as x4game
        with mock.patch.object(x4game, 'NOT_IN_VIEWS', frozenset({'ego_dlc_ventures', 'ego_dlc_boron'})):
            joiner = self.joined({'ego_dlc_split': '900'})   # installed_dlcs less the switched-off ones
            self.wait_phase(joiner, 'error', 20)
        self.assertIn('this PC switches off: Kingdom End', joiner.state.lines[0])
        self.assertIn('X4LS_DLC_OFF', joiner.state.lines[1])
        self.assertEqual(self.builds, [])

    def test_an_extra_dlc_is_left_out_and_joins(self):
        # report of 25 Dec: a joiner with the Hyperion and Envoy packs was sent to Steam to switch them off
        joiner = self.joined({**self.HOST_DLCS, 'ego_dlc_mini_01': '900', 'ego_dlc_mini_02': '900'})
        self.wait_phase(joiner, 'waiting', 20)
        self.assertEqual(len(self.builds), 1)
        self.assertTrue(any('runs without Hyperion Pack, Envoy Pack' in line for line in joiner.logs), joiner.logs)
        self.assertTrue(any('prepared games equal: yes' in line for line in joiner.logs), joiner.logs)   # the DLCs among it

    def test_another_dlc_version_stops_the_join(self):
        joiner = self.joined({'ego_dlc_split': '900', 'ego_dlc_boron': '910'})
        self.wait_phase(joiner, 'error', 20)
        self.assertIn('Another version of Kingdom End', joiner.state.lines[0])


class Steps(unittest.TestCase):
    def test_a_step_sender_tells_the_latest_step_and_an_older_master_turns_it_off(self):
        sent, clock = [], [100.0]
        sender = netplay.StepSender(sent.append, inline=True, clock=lambda: clock[0], log=lambda line: None)
        sender.put('download', 0.1, (1, 10))
        sender.put('download', 0.2, (2, 10))                         # the same step moving on: held back a moment
        sender.put('overlay')                                         # another step: at once
        clock[0] += 2
        sender.put('overlay', 0.5)
        self.assertEqual(sent, [{'what': 'download', 'done': 0.1, 'bytes': [1, 10]}, {'what': 'overlay'},
                                {'what': 'overlay', 'done': 0.5}])
        sender.put('dance')                                           # not a step: nothing
        self.assertEqual(len(sent), 3)

        class Old(Exception):
            code, status = 'not_found', 404

        def refuse(step):
            raise Old()
        old = netplay.StepSender(refuse, errors=(Old,), inline=True, log=lambda line: None)
        old.put('download', 0.1)
        self.assertTrue(old.off)
        threaded = []
        sender = netplay.StepSender(threaded.append, every=0.05)
        sender.put('x4')
        sender.put('ready')
        sender.stop()
        self.assertEqual(threaded[-1], {'what': 'ready'})            # the last step goes out at the end

    def test_rows_take_the_step_and_the_away_players(self):
        answer = {'players': [{'slot': 1, 'ready': True, 'host': True, 'step': {'what': 'ready'}},
                              {'slot': 2, 'ready': False, 'step': {'what': 'download', 'done': 0.4, 'bytes': [4, 10], 'age_s': 7}},
                              {'slot': 3, 'ready': False, 'step': {'what': 'nonsense'}}],
                  'away': [{'slot': 4, 'step': {'what': 'error', 'why': 'x' * 200}}, {'slot': 'x'}]}
        rows = netplay.player_rows(answer)
        self.assertNotIn('step', rows[0])                              # the host has no step
        self.assertEqual(rows[1]['step'], {'what': 'download', 'done': 0.4, 'bytes': [4, 10], 'age_s': 7})
        self.assertNotIn('step', rows[2])                              # an unknown step: "Getting ready"
        away = netplay.away_rows(answer)
        self.assertEqual([(row['slot'], len(row['step']['why'])) for row in away], [(4, netplay.STEP_WHY_MAX)])


class HostStarts(FlowCase):
    """1 Dec: a full game waits for the host's Start (the page's Start the game); the joiners' steps on its page."""

    def test_a_full_game_waits_for_the_hosts_start(self):
        master = fakes.FakeMaster()
        host = self.flow('host', fakes.network(master, fakes.FakeNat(reachable=False)), host_files=self.session_files(2),
                         auto_start=False)
        host.request('HOST|1|2|Friday')
        self.wait_phase(host, 'hosting')
        joiner = self.flow('joiner', fakes.network(master))
        # each step told where it is taken: its own thread tells the latest one only, and these tiny files are here before it wakes
        inline = mock.patch.object(netplay, 'StepSender', functools.partial(netplay.StepSender, inline=True))
        inline.start()
        self.addCleanup(inline.stop)
        joiner.request('JOINCODE|k7qx3fna')
        self.assertTrue(fakes.wait_for(lambda: self.fields(host).get('can_start') is True, 20), host.state.lines)
        self.assertIn('Every player is ready: Start the game when you are.', host.state.lines)
        self.assertTrue(fakes.wait_for(lambda: 'Waiting for the host to start.' in joiner.state.lines, 10), joiner.state.lines)
        time.sleep(0.5)
        self.assertEqual(master.called('start'), [])                    # full and ready: nothing starts by itself
        self.assertIsNone(host.take_start(timeout=0.3))
        self.assertEqual(self.fields(host)['players'][1]['step']['what'], 'ready')   # the joiner's step, told to the master
        whats = [call[1][2]['what'] for call in master.called('step')]
        self.assertIn('download', whats)
        self.assertIn('overlay', whats)
        self.assertEqual(whats[-1], 'ready')
        host.request('START')                                           # the host's Start
        self.assertIsNotNone(host.take_start(timeout=10))
        self.assertIsNotNone(joiner.take_start(timeout=10))

    def test_a_lan_game_waits_for_the_hosts_start_too(self):
        master = fakes.FakeMaster(reachable=False)
        host = self.flow('host', fakes.network(master), host_files=self.session_files(2), auto_start=False)
        host.request('HOST|0|2|')
        self.wait_phase(host, 'hosting')
        invite = self.fields(host)['code']
        address, _port, _token = lobby.parse_invite(invite)
        joiner = self.flow('joiner', fakes.network(fakes.FakeMaster(reachable=False)))
        joiner.backend.clipboard = invite.replace(address, '127.0.0.1')
        joiner.request('JOIN')
        self.assertTrue(fakes.wait_for(lambda: len(self.fields(host).get('players') or []) == 2
                                       and self.fields(host).get('can_start') is True, 20), host.state.lines)
        rows = self.fields(host)['players']
        self.assertEqual(rows[1]['step']['what'], 'ready')               # the joiner's {'step': ...} lines
        self.assertIsNone(host.take_start(timeout=0.5))
        host.request('START')
        self.assertIsNotNone(host.take_start(timeout=10))
        self.assertIsNotNone(joiner.take_start(timeout=10))

    def test_a_failed_join_says_why_on_the_hosts_page(self):
        master = fakes.FakeMaster()
        host = self.flow('host', fakes.network(master, fakes.FakeNat(reachable=False)), host_files=self.session_files(2),
                         auto_start=False)
        host.request('HOST|1|2|Friday')
        self.wait_phase(host, 'hosting')
        joiner = self.flow('joiner', fakes.network(master))
        joiner.backend.install_session = mock.Mock(side_effect=netplay.JobFailed('X4 did not start with the session.'))
        joiner.request('JOINCODE|k7qx3fna')
        self.wait_phase(joiner, 'error', 20)
        self.assertTrue(fakes.wait_for(lambda: self.fields(host).get('away'), 10), self.fields(host))
        away = self.fields(host)['away'][0]
        self.assertEqual((away['slot'], away['step']['what'], away['step']['why']),
                         (2, 'error', 'X4 did not start with the session.'))

    def test_a_refusal_names_a_start_by_its_title(self):
        joiner = self.flow('joiner', fakes.network(fakes.FakeMaster()))
        joiner.host_starts = mock.Mock(rows=[{'id': 'x4ep1_gamestart_discover', 'label': 'The Untested Explorer'}],
                                       labels={'x4ep1_gamestart_custom_budgeted': 'Custom Budgeted'})
        joiner.job = job = mock.Mock(request=mock.Mock(kind='CONTINUE'))
        joiner.failed(job, ['new players cannot start with x4ep1_gamestart_custom_budgeted: it begins docked.',
                            'Try x4ep1_gamestart_discover, not mymod_gamestart_far (gamestart).'], report=False)
        self.assertEqual(list(joiner.state.lines), ['new players cannot start with Custom Budgeted: it begins docked.',
                         'Try The Untested Explorer, not mymod_gamestart_far (gamestart).', 'Cancel to go back.'])

    def test_a_wrong_code_is_said_on_the_page_and_no_problem_report_is_sent(self):
        joiner = self.flow('joiner', fakes.network(fakes.FakeMaster()))
        joiner.auto_report = mock.Mock()
        for text, says in (('', 'The clipboard is empty'), ('just words', 'neither a join code')):
            joiner.backend.clipboard = text
            joiner.request('JOIN')
            self.wait_phase(joiner, 'error', 20)
            self.assertTrue(fakes.wait_for(lambda says=says: says in ' '.join(joiner.state.lines), 10), joiner.state.lines)
            joiner.request('CANCEL')
        joiner.auto_report.assert_not_called()
        with mock.patch.object(netjoin, 'CODE_AGAIN_S', 0):
            joiner.request('JOINCODE|k7qx3fna')   # a code of no game: that one is told
            self.assertTrue(fakes.wait_for(lambda: joiner.auto_report.called, 20))
        joiner.auto_report.assert_called_with('error')


class JoinWithMaster(FlowCase):
    def hosted(self, players=2, reachable=False, public=True):
        master = fakes.FakeMaster()
        host = self.flow('host', fakes.network(master, fakes.FakeNat(reachable=reachable)), host_files=self.session_files(players))
        host.request(f'HOST|{1 if public else 0}|{players}|Friday')
        self.wait_phase(host, 'hosting')
        return master, host, next(iter(master.games.values()))

    def host_whose_upload_breaks(self, times, *codes, again=0):
        """A host whose session save's upload fails `times` times, with `codes` in turn (the last one on and on): (host, the
        files asked for in order). again: UPLOAD_AGAIN_S, 0 = one more try."""
        from lockstep.launcher import nethost
        codes = codes or ('unreachable',)
        master, asked = fakes.FakeMaster(), []
        for name, value in (('UPLOAD_AGAIN_S', again), ('UPLOAD_PAUSE_S', 0.01)):
            patcher = mock.patch.object(nethost, name, value)
            patcher.start()
            self.addCleanup(patcher.stop)
        real = master.api_upload

        def upload(game_id, secret, name, path):
            asked.append(name)
            if name == 'session-save.xml.gz' and asked.count(name) <= times:
                code = codes[min(asked.count(name), len(codes)) - 1]
                raise fakes.MasterError(code, f'{name} is being uploaded already' if code == 'busy' else 'the connection was aborted', 0)
            return real(game_id, secret, name, path)
        patched = mock.patch.object(master, 'api_upload', upload)
        patched.start()
        self.addCleanup(patched.stop)
        host = self.flow('host', fakes.network(master, fakes.FakeNat(reachable=True)), host_files=self.session_files(2))
        host.request('HOST|1|2|Friday')
        return host, asked

    def test_an_upload_that_breaks_off_is_sent_once_more(self):
        host, asked = self.host_whose_upload_breaks(1)
        self.wait_phase(host, 'hosting')
        self.assertEqual(asked.count('session-save.xml.gz'), 2)
        self.assertEqual(len([r for r in host.logs if 'session-save.xml.gz broke off' in r and 'sent once more' in r]), 1)

    def while_receiving(self, answers):
        """The server says for so many questions that it still receives the file (None: on and on). The list of questions."""
        questions = []

        def receiving(master, game_id, secret, name):
            questions.append(name)
            return answers is None or len(questions) <= answers
        patcher = mock.patch.object(fakes.FakeMaster, 'api_receiving', receiving)
        patcher.start()
        self.addCleanup(patcher.stop)
        return questions

    def test_nothing_is_sent_while_the_server_still_receives_the_first_try(self):
        """Its 'busy' lasts until the file is whole or its own time limit has passed."""
        questions = self.while_receiving(3)
        host, asked = self.host_whose_upload_breaks(1, again=30)
        self.wait_phase(host, 'hosting')
        self.assertEqual((asked.count('session-save.xml.gz'), len(questions)), (2, 4))
        self.assertEqual(len([r for r in host.logs if 'broke off' in r and 'sent once more' in r]), 1)
        self.assertEqual(len([r for r in host.logs if 'still receiving session-save.xml.gz' in r]), 1)

    def test_a_save_that_arrived_behind_the_break_is_not_sent_again(self):
        """Only the answer was lost."""
        questions, real = self.while_receiving(2), fakes.FakeMaster.api_upload
        sent = []

        def upload(master, game_id, secret, name, path):
            answer = real(master, game_id, secret, name, path)
            sent.append(name)
            if name == 'session-save.xml.gz':
                raise fakes.MasterError('unreachable', 'The read operation timed out', 0)
            return answer
        with mock.patch.object(fakes.FakeMaster, 'api_upload', upload), mock.patch('lockstep.launcher.nethost.UPLOAD_PAUSE_S', 0.01):
            _, host, _ = self.hosted(reachable=True)
        self.assertEqual((sent.count('session-save.xml.gz'), len([q for q in questions if q == 'session-save.xml.gz'])), (1, 3))
        self.assertTrue([r for r in host.logs if 'session-save.xml.gz stands at the server whole' in r])

    def test_cancel_is_heard_while_the_save_is_on_its_way(self):
        self.while_receiving(None)
        host, asked = self.host_whose_upload_breaks(1, again=30)
        self.assertTrue(fakes.wait_for(lambda: 'still on its way' in ' '.join(host.state.lines), 10), host.state.lines)
        host.cancel()
        self.assertTrue(fakes.wait_for(lambda: host.state.phase == 'idle', 10), host.state.phase)
        self.assertEqual(asked.count('session-save.xml.gz'), 1)

    def test_a_round_given_up_names_what_broke_the_upload(self):
        """Not the 'busy' behind it."""
        host, asked = self.host_whose_upload_breaks(9, 'unreachable', 'busy')
        self.wait_phase(host, 'error', 20)
        self.assertEqual(asked.count('session-save.xml.gz'), 2)
        self.assertIn('the connection was aborted', ' '.join(host.state.lines))

    def test_a_game_that_is_gone_behind_the_break_is_said_at_once(self):
        def gone(master, game_id, secret, name):
            raise fakes.MasterError('not_found', 'no such game (it may have ended)', 404)
        with mock.patch.object(fakes.FakeMaster, 'api_receiving', gone):
            host, asked = self.host_whose_upload_breaks(1, again=60)
            self.wait_phase(host, 'error', 5)
        self.assertEqual(asked.count('session-save.xml.gz'), 1)
        self.assertIn('no such game', ' '.join(host.state.lines))

    def upload_fails_after(self, code, tries):
        host, asked = self.host_whose_upload_breaks(9, code)
        self.wait_phase(host, 'error', 20)
        self.assertEqual(asked.count('session-save.xml.gz'), tries)
        self.assertIn('The upload of session-save.xml.gz failed', ' '.join(host.state.lines))

    def test_an_upload_that_breaks_off_twice_ends_the_job(self):
        self.upload_fails_after('unreachable', 2)

    def test_an_upload_the_server_refuses_is_not_sent_again(self):
        self.upload_fails_after('bad_name', 1)

    def test_by_code_download_build_ready_start(self):
        master, host, game = self.hosted()
        joiner = self.flow('joiner', fakes.network(master))
        joiner.request('JOINCODE|k7qx3fna')
        start = joiner.take_start(timeout=20)
        self.assertIsNotNone(start, (joiner.state.lines, joiner.logs[-6:]))
        self.assertEqual((start.slot, start.mode, start.relay_host, start.port), (2, 'relay', fakes.RELAY_HOST, 47200))
        self.assertEqual(start.token, game['start']['relay']['token'])
        self.assertEqual(len(master.called('ready')), 1)
        self.assertEqual(len(self.builds), 1)
        command = self.builds[0]
        self.assertIn("native_gate_render_motion='interpolate'", command)
        self.assertEqual(Path(command[command.index('--gate-dll') + 1]), joiner.config.kit.gate_dll.resolve())
        self.assertEqual(joiner.backend.installed[0].snapshot.read_bytes(), host.backend.host_files.snapshot.read_bytes())
        host_start = host.take_start(timeout=10)
        self.assertEqual(host_start.token, start.token)

    def test_a_second_join_of_the_same_game_says_that_it_reuses_its_files_and_overlay(self):
        """lobbyfix-1 (11 Dec): a joiner that left and joined the same game again takes the session files and overlay of its
        first join (keyed by the host's save and recipe SHA-256s, the overlay by the gate DLL and snapshot SHA-256s: nothing
        in them depends on the slot or on whose player it is); that quiet path now says so in the log."""
        master, host, game = self.hosted(players=3)
        joiner = self.flow('joiner', fakes.network(master))
        joiner.request('JOINCODE|k7qx3fna')
        self.wait_phase(joiner, 'waiting', 20)
        self.assertFalse([r for r in joiner.logs if 'reused, no' in r])
        joiner.request('CANCEL')
        self.assertTrue(fakes.wait_for(lambda: joiner.job is None or not joiner.job.alive(), 10))
        joiner.request('JOINCODE|k7qx3fna')
        self.wait_phase(joiner, 'waiting', 20)
        self.assertEqual(len(self.builds), 1)                     # built once
        files_line = [r for r in joiner.logs if 'the session files of this game are here already' in r]
        overlay_line = [r for r in joiner.logs if 'the overlay of this game is here already' in r]
        self.assertEqual((len(files_line), len(overlay_line)), (1, 1), joiner.logs[-10:])
        self.assertIn('reused, no download', files_line[0])
        self.assertIn('reused, no build', overlay_line[0])
        self.assertEqual(joiner.backend.installed[-1].snapshot.read_bytes(), host.backend.host_files.snapshot.read_bytes())
        self.assertEqual(len([r for r in joiner.logs if 'prepared games equal: yes' in r]), 0)   # relay
        self.assertEqual(len([r for r in joiner.logs if 'the host sent no fingerprint' in r]), 2)

    def test_a_rejoin_whose_kept_overlay_was_changed_by_hand_builds_it_again(self):
        """The quiet path of a re-join reuses the overlay of the first join: one changed by hand since is caught before the
        load (against the recipe: the master passes no fingerprint yet), deleted and built again; the game then starts.
        Enforced (X4MP_PREPARED_CHECK=enforce); the release default only logs (PreparedGameLogOnly)."""
        patcher = mock.patch.dict(os.environ, {'X4MP_PREPARED_CHECK': 'enforce'})
        patcher.start()
        self.addCleanup(patcher.stop)
        master, host, game = self.hosted(players=2)
        joiner = self.flow('joiner', fakes.network(master))
        with mock.patch.object(netjoin.JoinJob, 'ready', lambda job, game: None):   # the first join stays in its lobby
            joiner.request('JOINCODE|k7qx3fna')
            self.assertTrue(fakes.wait_for(lambda: joiner.backend.installed, 20), joiner.logs[-6:])
            joiner.request('CANCEL')
            self.assertTrue(fakes.wait_for(lambda: joiner.job is None or not joiner.job.alive(), 10))
        overlays = list(joiner.config.kit.sessions.glob('joined-*/overlay'))
        self.assertEqual(len(overlays), 1)
        (overlays[0] / 'md' / 'setup.xml').write_bytes(b'<mdscript name="Changed by hand"/>\n')
        joiner.request('JOINCODE|k7qx3fna')
        start = joiner.take_start(timeout=20)
        self.assertIsNotNone(start, (joiner.state.lines, joiner.logs[-8:]))
        self.assertEqual(len(self.builds), 2)
        self.assertIn('reused, no build', ' '.join(joiner.logs))
        self.assertIn('netplay: prepared games equal: no: overlay: deleted, fetched and built again', joiner.logs)
        self.assertEqual((Path(joiner.backend.installed[-1].overlay) / 'md' / 'setup.xml').read_bytes(), fakes.SETUP_MD)
        self.assertIn('netplay: the host\'s fingerprint did not reach this PC (relay mode): checked against the recipe only',
                      joiner.logs)

    def test_a_dead_first_attempt_never_locks_the_player_out_of_its_own_slot(self):
        """lobbyfix-3 (12 Dec, live): a joiner's first attempt died after its join (its slot held at the master, e.g. a
        stalled job's heartbeat); its next join from the same launcher retakes that slot. Another launcher is refused
        while the slot is truly taken."""
        master, host, game = self.hosted(players=2)
        joiner = self.flow('joiner', fakes.network(master))
        own = joiner.launcher_id()
        self.assertRegex(own, r'^[0-9a-f]{32}$')
        self.assertEqual(joiner.launcher_id(), own)                              # kept: the same id on the next start
        dead = master.api_join(game['game_id'], self.RELEASE, launcher=own)     # the first attempt, never left
        self.assertEqual(dead['slot'], 2)
        other = self.flow('other', fakes.network(master))
        with mock.patch.object(netjoin, 'CODE_AGAIN_S', 0, create=True):
            other.request('JOINCODE|k7qx3fna')
            self.wait_phase(other, 'error', 20)
        self.assertIn('Every place in this game is taken', ' '.join(other.state.lines))
        joiner.request('JOINCODE|k7qx3fna')
        start = joiner.take_start(timeout=20)
        self.assertIsNotNone(start, (joiner.state.lines, joiner.logs[-6:]))
        self.assertEqual(start.slot, 2)
        self.assertEqual(master.retaken, [2])
        joined = [c for c in master.called('join') if c[2].get('launcher') == own]
        self.assertEqual(joined[0][2].get('beat_s'), netjoin.JOIN_BEAT_S)

    def test_a_download_that_fails_on_this_pc_is_started_again_clean(self):
        master, host, game = self.hosted(players=2)
        joiner = self.flow('joiner', fakes.network(master))
        real, failures = master.api_download, []

        def download(game_id, ticket, name, dest, sha256, size, progress=None):
            if not failures:
                failures.append(name)
                Path(str(dest) + '.part').write_bytes(b'half')
                raise PermissionError(32, 'The process cannot access the file because it is being used by another process')
            return real(game_id, ticket, name, dest, sha256, size, progress)
        with mock.patch.object(master, 'api_download', download):
            joiner.request('JOINCODE|k7qx3fna')
            start = joiner.take_start(timeout=20)
        self.assertIsNotNone(start, (joiner.state.lines, joiner.logs[-6:]))
        line = [r for r in joiner.logs if 'failed (try 1 of 2)' in r]
        self.assertEqual(len(line), 1, joiner.logs[-8:])
        self.assertIn('its partial files deleted', line[0])
        self.assertFalse(list(joiner.config.kit.sessions.glob('joined-*/*.part')))

    def test_a_server_that_says_slow_down_has_not_refused_the_download(self):
        master, host, game = self.hosted(players=2)
        joiner = self.flow('joiner', fakes.network(master))
        real, failures = master.api_download, []

        class SlowDown(fakes.MasterError):
            slow_down = True

        def download(game_id, ticket, name, dest, sha256, size, progress=None):
            if not failures:
                failures.append(name)
                raise SlowDown('rate_limited', 'too many requests from your address; slow down', 429)
            return real(game_id, ticket, name, dest, sha256, size, progress)
        with mock.patch.object(master, 'api_download', download):
            joiner.request('JOINCODE|k7qx3fna')
            start = joiner.take_start(timeout=20)
        self.assertIsNotNone(start, (joiner.state.lines, joiner.logs[-6:]))

    def test_a_download_that_keeps_failing_says_what_failed(self):
        master, host, game = self.hosted(players=2)
        joiner = self.flow('joiner', fakes.network(master))

        def download(*args, **kwargs):
            raise PermissionError(32, 'The process cannot access the file because it is being used by another process')
        with mock.patch.object(master, 'api_download', download):
            joiner.request('JOINCODE|k7qx3fna')
            self.wait_phase(joiner, 'error', 20)
        text = ' '.join(joiner.state.lines)
        self.assertIn('failed on this PC: The process cannot access the file', text)
        self.assertIn('Another program may hold the file', text)
        self.assertTrue(fakes.wait_for(lambda: len(master.called('leave')) == 1))   # its slot given back

    def test_a_stalled_join_gives_its_slot_up_at_once(self):
        """A job the stall limit lets go may hang for good: its leave (slot and heartbeat) runs from the flow."""
        flow = self.flow('joiner', fakes.network(fakes.FakeMaster()))
        left = []
        job = netjoin.JoinJob(flow, netplay.parse_request('JOINCODE|k7qx3fna'))
        job.stall_limit = 1
        job.on_stall(lambda: left.append('left'))
        flow.job = job
        flow.stalled(job)
        self.assertTrue(fakes.wait_for(lambda: left == ['left'], 5))
        self.assertEqual(flow.state.phase, 'error')

    def test_a_join_waits_for_the_hosts_upload_then_offers_try_again(self):
        """Row 88 (9 Dec): the master named the host's game before its session files were uploaded; the join gave up after
        5 tries in 15 s. Now it waits (the page says so), and when the wait is over the error page's Try again sends the
        same request again, also one the launcher made by itself (the state's retry)."""
        master, host, game = self.hosted()
        uploaded, game['files'] = game['files'], {}                 # registered, nothing uploaded yet
        joiner = self.flow('joiner', fakes.network(master))
        with mock.patch.object(netjoin, 'UPLOAD_EVERY_S', 0.05), mock.patch.object(netjoin, 'UPLOAD_WAIT_S', 0.6):
            joiner.request('JOINCODE|K7QX-3FNA')
            self.wait_phase(joiner, 'error', 20)
        self.assertIn('did not arrive', joiner.state.lines[0])
        self.assertEqual(self.fields(joiner).get('retry'), 'JOINCODE|K7QX-3FNA')
        self.assertGreater(len(master.called('join')), 3)
        self.assertEqual(len(master.called('leave')), len(master.called('join')))   # no place kept while it waits
        game['files'] = {name: data for name, data in uploaded.items() if name != netkit.SESSION_SAVE}   # two of three
        with mock.patch.object(netjoin, 'UPLOAD_EVERY_S', 0.05):
            joiner.request(self.fields(joiner)['retry'])            # Try again
            self.assertTrue(fakes.wait_for(lambda: len(master.called('join')) > 12 and
                                           joiner.state.lines[:1] == ("Waiting for the host's save: the host is still "
                                                                      "uploading the game...",)), joiner.state.lines)
            game['files'] = uploaded                                # the upload ends
            start = joiner.take_start(timeout=20)
        self.assertIsNotNone(start, (joiner.state.lines, joiner.logs[-6:]))
        self.assertEqual(start.slot, 2)

    def test_another_release_is_refused_with_a_clear_line(self):
        master, host, game = self.hosted()
        joiner = self.flow('joiner', fakes.network(master), release='fedcba987654-000000000000')
        joiner.request('JOINCODE|K7QX-3FNA')
        self.wait_phase(joiner, 'error')
        self.assertIn('another release', joiner.state.lines[0])
        self.assertIn('same release', joiner.state.lines[1])
        self.assertEqual(master.called('join'), [])                 # refused before it took a slot
        for mine, theirs, says in (('0.29.3', '0.29.3.1', "install the host's"), ('0.29.3.1', '0.29.3', 'the host has the older one')):
            job = netjoin.JoinJob.__new__(netjoin.JoinJob)
            job.flow = mock.Mock(config=mock.Mock(release=mine))
            with self.subTest(mine), self.assertRaisesRegex(netplay.JobFailed, says):   # the older one updates, whoever it is
                job.check_release({'release': theirs})

    def test_a_host_built_with_another_gate_is_refused_after_the_download(self):
        master, host, game = self.hosted()
        kit_dll = self.root / 'joiner2' / 'kit'
        joiner = self.flow('joiner2', fakes.network(master))
        (kit_dll / 'native' / 'x4lan_gate_64.dll').write_bytes(b'MZ-another-gate')
        joiner.request('JOINCODE|K7QX-3FNA')
        self.wait_phase(joiner, 'error')
        self.assertIn('another release', ' '.join(joiner.state.lines))
        self.assertEqual(self.builds, [])                           # nothing was built from it
        self.assertTrue(fakes.wait_for(lambda: len(master.called('leave')) == 1))

    def test_direct_mode_checks_in_on_this_subnet_first(self):
        master, host, game = self.hosted(reachable=True)
        game['lan'] = {'candidates': ['10.1.2.3', '192.168.10.7'], 'udp_port': self.port, 'tcp_port': self.port}
        joiner = self.flow('joiner', fakes.network(master))
        tried = []

        def check_in(addresses, game_id, slot, timeout=1.5, log=print, answers=None, prepared=None):
            tried.extend(addresses)
            return '192.168.10.7'
        with mock.patch.object(netjoin.netlan, 'check_in', check_in), \
                mock.patch.object(netplay.lobby, 'local_address', lambda: '192.168.10.5'):
            joiner.request('JOINCODE|K7QX-3FNA')
            start = joiner.take_start(timeout=20)
        self.assertIsNotNone(start, joiner.state.lines)
        self.assertEqual(tried, [('192.168.10.7', self.port), ('10.1.2.3', self.port), (fakes.HOST_PUBLIC, self.port)])
        self.assertEqual((start.mode, start.relay_host), ('direct', '192.168.10.7'))

    def test_direct_mode_without_any_answering_address_fails_clearly(self):
        master, host, game = self.hosted(reachable=True)
        joiner = self.flow('joiner', fakes.network(master))
        asked = []
        with mock.patch.object(netjoin.netlan, 'check_in', lambda *args, **kwargs: asked.append(1)), \
                mock.patch.object(netjoin, 'CHECK_IN_WAIT_S', 1.2), mock.patch.object(netjoin, 'HOST_OPEN_EVERY_S', 0.5):
            joiner.request('JOINCODE|K7QX-3FNA')
            self.wait_phase(joiner, 'error', 20)
        self.assertIn('cannot reach the host directly', joiner.state.lines[0])
        self.assertGreater(len(asked), 1)                                    # asked again before it gave up

    def test_a_lan_join_waits_while_the_hosts_lobby_is_not_open_yet(self):
        """hs3 (7 Dec): the host was still making the continued session when its friend joined; the join gave up at once
        ("connection refused") and the host waited alone. Now a refusing host is asked again (Waiting for the host...), at
        most HOST_OPEN_WAIT_S; a host nobody answers for fails at once as before."""
        joiner = self.flow('joiner', fakes.network(fakes.FakeMaster(reachable=False)))
        job = netjoin.JoinJob.__new__(netjoin.JoinJob)
        job.flow, shown = joiner, []
        job.show = lambda phase, *lines, **fields: shown.append(lines[0])
        job.sleep = lambda seconds: None
        tries = []

        def connect(addresses, timeout, log):
            tries.append(1)
            if len(tries) < 3:
                raise OSError('no address answered: 127.0.0.1:47761: [WinError 10061] No connection could be made because the '
                              'target machine actively refused it')
            return 'sock', '127.0.0.1', 47761
        with mock.patch.object(netjoin.netlan, 'connect_first', connect):
            self.assertEqual(job.reach_host([('127.0.0.1', 47761)], 1.0), ('sock', '127.0.0.1', 47761))
        self.assertEqual(len(tries), 3)
        self.assertTrue(shown[0].startswith('Waiting for the host: its game is not open yet'), shown)
        def refuse(addresses, timeout, log):
            raise OSError('no address answered: 127.0.0.1:47761: [WinError 10061] refused')
        with mock.patch.object(netjoin.netlan, 'connect_first', refuse), self.assertRaises(netplay.JobFailed) as failed:
            job.reach_host([('127.0.0.1', 47761)], 1.0, wait_s=0)
        self.assertIn('did not open within', str(failed.exception.args[0]))
        def silent(addresses, timeout, log):
            raise OSError('no address answered: 10.9.9.9:47761: timed out')
        tries.clear()
        with mock.patch.object(netjoin.netlan, 'connect_first', silent), self.assertRaises(netplay.JobFailed) as failed:
            job.reach_host([('10.9.9.9', 47761)], 1.0)
        self.assertTrue(str(failed.exception.args[0]).startswith('Could not reach the host.'))   # nobody answers: at once

    def test_a_pc_name_that_does_not_resolve_is_said_plainly(self):
        """Report V (18 Dec): a host PC's name typed into the join box to rejoin; the page said 'getaddrinfo failed'."""
        def lookup(host, port, *args):
            if host[0].isdigit():
                return [(2, 1, 6, '', (host, port))]
            raise socket.gaierror(11001, 'getaddrinfo failed')

        def connect(address, timeout=None):
            raise ConnectionRefusedError(10061, 'refused')
        with mock.patch.object(netjoin.netlan.socket, 'getaddrinfo', lookup), \
                mock.patch.object(netjoin.netlan.socket, 'create_connection', connect):
            with self.assertRaises(netjoin.netlan.NameNotFound):
                netjoin.netlan.connect_first([('SOMEPC', 47001)], 1.0, log=lambda line: None)
            with self.assertRaises(OSError) as mixed:   # a name and an address that refused: not 'no such PC'
                netjoin.netlan.connect_first([('SOMEPC', 47001), ('10.9.9.9', 47001)], 1.0, log=lambda line: None)
            self.assertNotIsInstance(mixed.exception, netjoin.netlan.NameNotFound)
            joiner = self.flow('joiner', fakes.network(fakes.FakeMaster(reachable=False)))
            job = netjoin.JoinJob.__new__(netjoin.JoinJob)
            job.flow, job.show, job.sleep = joiner, lambda *a, **k: None, lambda seconds: None
            with self.assertRaises(netplay.JobFailed) as failed:
                job.reach_host([('SOMEPC', 47001)], 1.0)
        self.assertEqual(failed.exception.args[0], netjoin.NAME_NOT_FOUND)
        self.assertNotIn('getaddrinfo', ' '.join(map(str, failed.exception.args)))
        self.assertIn('join code', netjoin.NAME_NOT_FOUND)

    def test_browse_says_the_lobby_server_cannot_be_reached_never_zero_games(self):
        """18 Dec: a Steam-started X4's BROWSE logged '0 public game(s)' while the master did not answer."""
        master = fakes.FakeMaster(reachable=False)
        browser = self.flow('browser', fakes.network(master))
        with mock.patch.object(netplay, 'BROWSE_REFRESH_S', 0.2):
            browser.request('BROWSE')
            self.assertTrue(fakes.wait_for(lambda: netplay.UNREACHABLE_LINES[0] in browser.state.lines), browser.state.lines)
            self.assertFalse(any('public game(s)' in line or 'Nobody is hosting' in line for line in browser.state.lines))
            master.reachable = True   # it answers again: asked again at the next refresh
            self.assertTrue(fakes.wait_for(lambda: any(line.startswith('0 public game(s)') for line in browser.state.lines)),
                            browser.state.lines)
        browser.request('CANCEL')

    def test_from_the_public_list_and_from_the_lan_list(self):
        master, host, game = self.hosted()
        lan = fakes.FakeLandisco([{'ip': '192.168.10.9', 'candidates': ['192.168.10.9'], 'release': self.RELEASE,
                                   'code': 'K7QX-3FNA', 'name': 'Friday', 'tcp_port': self.port + 1, 'players': 1,
                                   'players_max': 2}])
        browser = self.flow('browser', fakes.network(master, landisco=lan))
        browser.request('BROWSE')
        self.assertTrue(fakes.wait_for(lambda: self.fields(browser).get('games')), browser.state.lines)
        fields = self.fields(browser)
        self.assertEqual(fields['games'][0], {'id': game['game_id'], 'name': 'Friday', 'players': 1, 'max': 2,
                                              'state': 'lobby', 'compatible': True, 'mode': 'relay', 'open': 0,
                                              'start': 'x4ep1_gamestart_discover'})   # the host's session's start
        self.assertEqual(fields['lan'][0], {'index': 1, 'name': 'Friday', 'players': 1, 'max': 2, 'compatible': True})
        plan = browser.join_plan(netplay.parse_request('JOINLAN|1'))
        self.assertEqual(plan[1], netplay.JoinTarget('code', code='K7QX-3FNA', addresses=(('192.168.10.9', self.port + 1),)))
        browser.request(f'JOINGAME|{game["game_id"]}')             # a browse gives way to a join
        start = browser.take_start(timeout=20)
        self.assertIsNotNone(start, browser.state.lines)
        self.assertEqual(start.slot, 2)

    def test_cancel_while_waiting_leaves_the_game(self):
        master, host, game = self.hosted(players=3)
        joiner = self.flow('joiner', fakes.network(master))
        joiner.request('JOINCODE|K7QX-3FNA')
        self.wait_phase(joiner, 'waiting', 20)
        self.assertTrue(fakes.wait_for(lambda: len(self.fields(joiner).get('players') or []) == 2), self.fields(joiner))
        self.assertEqual(self.fields(joiner)['players'][1], {'slot': 2, 'ready': True, 'host': False,
                                                            'step': {'what': 'ready', 'age_s': 0}})
        joiner.request('CANCEL')
        self.assertEqual(joiner.state.phase, 'idle')
        self.assertTrue(fakes.wait_for(lambda: len(master.called('leave')) == 1))
        self.assertEqual(len(game['players']), 1)

    def test_a_join_code_without_a_master(self):
        joiner = self.flow('joiner', fakes.network(None), master_url=None)
        joiner.request('JOINCODE|K7QX-3FNA')
        self.wait_phase(joiner, 'error')
        self.assertIn('need the master server', joiner.state.lines[0])


class SaveOverTheCap(FlowCase):
    """A session save larger than the master's cap for it (a long game: 67.5 MB, the cap 64 MiB, owner's game 11 Dec): the
    host packs it for the upload (savepack), the joiner unpacks the very same bytes; too large even packed: a clear line."""

    def big_session(self, name):
        from test_launcher_savepack import synthetic_xml
        from lockstep.launcher import milestone
        folder = self.root / name
        folder.mkdir(parents=True)
        plain = folder / 'plain.xml.gz'
        writer = milestone.gz_writer(plain, 1)
        writer.write(synthetic_xml(lines=8000))
        writer.close()
        return fakes.make_session(folder / 'session', 2, save=plain.read_bytes())

    def packed_size(self, files):
        from lockstep.launcher import savepack
        packed = self.root / 'measure.pack'
        savepack.pack(files.snapshot, packed)
        return packed.stat().st_size

    def test_a_save_over_the_cap_goes_packed_and_the_joiner_has_the_same_bytes(self):
        files = self.big_session('host-session')
        size = files.snapshot.stat().st_size
        cap = (size + self.packed_size(files)) // 2   # the save is over the cap, its pack under it
        master = fakes.FakeMaster(save_cap=cap)
        host = self.flow('host', fakes.network(master, fakes.FakeNat(reachable=False)), host_files=files)
        host.request('HOST|1|2|Long game')
        self.wait_phase(host, 'hosting')
        game = next(iter(master.games.values()))
        uploaded = game['files']['session-save.xml.gz']
        self.assertLess(len(uploaded), cap)
        self.assertTrue(uploaded.startswith(b'X4MP-SAVE-PACK\n'))
        self.assertTrue(any('packed to' in row and 'on its own thread' in row for row in host.logs), host.logs[-5:])
        self.assertEqual(files.snapshot.stat().st_size, size)   # the host's own save is as it was
        self.assertFalse(list((host.backend.work_folder() / 'upload').glob('*.pack')))
        joiner = self.flow('joiner', fakes.network(master))
        joiner.request('JOINCODE|k7qx3fna')
        start = joiner.take_start(timeout=20)
        self.assertIsNotNone(start, (joiner.state.lines, joiner.logs[-6:]))
        installed = joiner.backend.installed[0].snapshot
        self.assertEqual(installed.read_bytes(), files.snapshot.read_bytes())
        self.assertEqual(joiner.backend.installed[0].sha256, files.sha256)
        self.assertFalse(list(installed.parent.glob('*.pack')))
        self.assertTrue(any('came packed' in row for row in joiner.logs), joiner.logs[-6:])

    def test_a_save_packed_by_another_zlib_is_the_hosts_and_other_mods_are_still_refused(self):
        """28 Dec, a player's report: a Linux PC packs the same save into other bytes. Its log said 'save' differs in every
        round, and the check ended there: other mods than the host's, which it refuses, were not looked for."""
        import gzip
        from lockstep.launcher import prepfinger, savepack
        files = self.big_session('host-session')
        master = fakes.FakeMaster(save_cap=512 << 20)
        host, _game = self.host_with(files, master, pack_over=1024)
        unpack = savepack.unpack

        def elsewhere(pack, dest, **more):
            unpack(pack, dest, **more)
            xml = gzip.decompress(Path(dest).read_bytes())
            Path(dest).write_bytes(gzip.compress(xml, 9, mtime=1))
            return dest
        with mock.patch.object(savepack, 'unpack', elsewhere):
            joiner = self.flow('joiner', fakes.network(master))
            joiner.request('JOINCODE|k7qx3fna')
            start = joiner.take_start(timeout=20)
        self.assertIsNotNone(start, (joiner.state.lines, joiner.logs[-6:]))
        installed = joiner.backend.installed[0]
        self.assertNotEqual(installed.snapshot.read_bytes(), files.snapshot.read_bytes())
        self.assertFalse([row for row in joiner.logs if 'prepared games equal: no' in row])
        job, theirs = joiner.job, prepfinger.of_session(files, joiner.config.release)
        self.assertIsNone(prepfinger.first_difference(dict(prepfinger.of_session(installed, joiner.config.release),
                                                           overlay=theirs['overlay'], config=theirs['config']), theirs, 2))
        other = dict(theirs, mods=[{'id': 'ws_1', 'version': '100', 'folder': 'one', 'name': 'One'}])
        self.assertEqual(job.prepared_difference(installed, {'prepared': other, 'slot': 2})[0], 'mods')
        with gzip.open(installed.snapshot, 'wb') as handle:   # another save in the same place is another save
            handle.write(b'<savegame/>')
        self.assertEqual(job.prepared_difference(installed, {'slot': 2})[0], 'save')

    def host_with(self, files, master, environ=None, pack_over=None):
        from lockstep.launcher import nethost
        with mock.patch.dict('os.environ', environ or {}), \
                mock.patch.object(nethost, 'PACK_OVER', nethost.PACK_OVER if pack_over is None else pack_over):
            host = self.flow('host', fakes.network(master, fakes.FakeNat(reachable=False)), host_files=files)
            host.request('HOST|1|2|Long game')
            self.wait_phase(host, 'hosting')
        return host, next(iter(master.games.values()))

    def test_a_small_save_that_fits_goes_as_it_is(self):
        files = self.big_session('host-session')   # far below PACK_OVER (8 MiB)
        host, game = self.host_with(files, fakes.FakeMaster(save_cap=files.snapshot.stat().st_size))
        self.assertEqual(game['files']['session-save.xml.gz'], files.snapshot.read_bytes())

    def test_a_larger_save_goes_packed_even_when_it_fits_unless_turned_off(self):
        """Main, 11 Dec: every save above a small size goes packed (less than half to upload and to download)."""
        files = self.big_session('host-session')
        master = fakes.FakeMaster(save_cap=512 << 20)
        host, game = self.host_with(files, master, pack_over=1024)
        uploaded = game['files']['session-save.xml.gz']
        self.assertTrue(uploaded.startswith(b'X4MP-SAVE-PACK\n'))
        self.assertLess(len(uploaded), files.snapshot.stat().st_size * 0.7)
        self.assertTrue(any('on its own thread' in row for row in host.logs), host.logs[-5:])
        joiner = self.flow('joiner', fakes.network(master))
        joiner.request('JOINCODE|k7qx3fna')
        start = joiner.take_start(timeout=20)
        self.assertIsNotNone(start, (joiner.state.lines, joiner.logs[-6:]))
        self.assertEqual(joiner.backend.installed[0].snapshot.read_bytes(), files.snapshot.read_bytes())

    def test_a_session_uploaded_a_second_time_is_packed_again(self):
        """28 Dec: the first upload's pack was deleted behind it, and the second looked for the file."""
        from lockstep.launcher import nethost
        files = self.big_session('host-session')
        host, _game = self.host_with(files, fakes.FakeMaster(save_cap=512 << 20), pack_over=1024)
        folder = host.backend.work_folder() / 'upload'
        with mock.patch.object(nethost, 'PACK_OVER', 1024):
            again = host.job.save_for_upload(files.snapshot, files.snapshot.stat().st_size, 512 << 20, folder, files=files)
        self.assertTrue(again.is_file() and again.read_bytes().startswith(b'X4MP-SAVE-PACK\n'))

    def test_turned_off_a_save_that_fits_goes_as_it_is(self):
        files = self.big_session('host-session')
        _, game = self.host_with(files, fakes.FakeMaster(save_cap=512 << 20), environ={'X4MP_SAVE_PACK': '0'}, pack_over=1024)
        self.assertEqual(game['files']['session-save.xml.gz'], files.snapshot.read_bytes())

    def test_a_save_that_cannot_be_packed_exactly_goes_as_it_is_when_it_fits(self):
        import zlib
        from test_launcher_savepack import synthetic_xml
        xml = synthetic_xml(lines=8000)
        packer = zlib.compressobj(1, zlib.DEFLATED, -15, 9)   # another writer's deflate stream: no exact pack
        save = (b'\x1f\x8b\x08\x00\x00\x00\x00\x00\x04\xff' + packer.compress(xml) + packer.flush()
                + zlib.crc32(xml).to_bytes(4, 'little') + len(xml).to_bytes(4, 'little'))
        files = fakes.make_session(self.root / 'odd' / 'session', 2, save=save)
        host, game = self.host_with(files, fakes.FakeMaster(save_cap=512 << 20), pack_over=1024)
        self.assertEqual(game['files']['session-save.xml.gz'], save)
        self.assertTrue(any('is not packed' in row and 'uploaded as it is' in row for row in host.logs), host.logs[-5:])

    def test_too_large_even_packed_names_the_sizes_and_the_limit(self):
        files = self.big_session('host-session')
        master = fakes.FakeMaster(save_cap=self.packed_size(files) // 2)
        host = self.flow('host', fakes.network(master, fakes.FakeNat(reachable=False)), host_files=files)
        host.request('HOST|1|2|Long game')
        self.wait_phase(host, 'error')
        self.assertIn('The saved game is too large for the master server', host.state.lines[0])
        self.assertIn('as saved', host.state.lines[0])
        self.assertIn('packed', host.state.lines[0])
        self.assertIn('takes at most', host.state.lines[0])
        game = next(iter(master.games.values()), None)
        self.assertFalse(game and 'session-save.xml.gz' in game['files'])

    def test_an_older_master_refusing_the_size_gets_the_clear_line_too(self):
        """A master that does not say its caps (before 11 Dec) is taken as 64 MiB; one that still refuses: the sizes."""
        files = self.big_session('host-session')
        master = fakes.FakeMaster(save_cap=1024, says_caps=False)
        host = self.flow('host', fakes.network(master, fakes.FakeNat(reachable=False)), host_files=files)
        host.request('HOST|1|2|Long game')
        self.wait_phase(host, 'error')
        self.assertIn('The saved game is too large for the master server', host.state.lines[0])
        self.assertIn('may have at most', ' '.join(host.state.lines))

    def test_the_cap_from_the_create_answer(self):
        from lockstep.launcher import nethost
        self.assertEqual(nethost.save_cap(None), 64 << 20)
        self.assertEqual(nethost.save_cap({'session-save.xml.gz': 512 << 20}), 512 << 20)
        created = {'game_id': 'g' + '0' * 15, 'code': 'K7QX-3FNA', 'secret': 'a' * 32, 'host_ticket': 'b' * 32,
                   'file_caps': {'session-save.xml.gz': 512 << 20, 'session.json': True, 'play-recipe.json': -1}}
        game = nethost.checked_created(created)
        self.assertEqual(game['file_caps'], {'session-save.xml.gz': 512 << 20})


class DropIn(FlowCase):
    """Hosted games with drop-in slots (the session's last slots open): on the master's relay, started by the common
    load, and joined while they run (docs/NETPLAY.md "Drop-in games"). Off in 0.27.0 (netplay.DROP_IN_JOINS: lobby joins
    only); the paths stay and are tested switched on."""

    def setUp(self):
        super().setUp()
        drop_in = mock.patch.object(netplay, 'DROP_IN_JOINS', True)
        drop_in.start()
        self.addCleanup(drop_in.stop)

    def test_the_host_request_carries_the_drop_in_slots(self):
        parse = netplay.parse_request
        self.assertEqual(parse('HOST|1|2+1|x'), netplay.Request('HOST', public=True, players=2, open=1, name='x'))
        self.assertEqual(parse('HOST|0|1+3|'), netplay.Request('HOST', players=1, open=3))
        self.assertEqual(parse('HOST|0|2+0|'), netplay.Request('HOST', players=2))
        for bad in ('HOST|1|1|x', 'HOST|1|1+0|x', 'HOST|1|7+2|x', 'HOST|1|0+2|x', 'HOST|1|2+|x', 'HOST|1|2+a|x', 'HOST|1|+2|x'):
            self.assertIsNone(parse(bad), bad)
        for text in ('HOST|1|2+1|x', 'HOST|0|1+7|'):
            self.assertEqual(netplay.request_text(parse(text)), text)
        self.assertEqual(netplay.drop_in_slots(2, 2), (3, 4))

    def drop_in_host(self, master, request='HOST|1|1+1|Drop', players=2, open_slots=(2,)):
        """A host whose open places are at the master's relay (the switch at 0; tests/test_launcher_dropin_own_relay.py: the
        default, his own relay)."""
        at_the_master = mock.patch.dict(os.environ, {netplay.DROPIN_DIRECT_ENV: '0'})
        at_the_master.start()
        self.addCleanup(at_the_master.stop)
        nat = fakes.FakeNat(reachable=True)
        files = fakes.make_session(self.root / 'host-session', players, open_slots=open_slots)
        host = self.flow('host', fakes.network(master, nat), host_files=files)
        host.request(request)
        return host, nat

    def test_a_drop_in_game_plays_on_the_masters_relay_and_starts_with_the_common_load(self):
        master = fakes.FakeMaster()
        host, nat = self.drop_in_host(master, request='HOST|1|1+1|')
        start = host.take_start(timeout=10)    # the host is the whole common load: it starts at once
        self.assertIsNotNone(start, host.logs[-5:])
        self.assertEqual(host.backend.hosted, [(2, (2,))])
        game = next(iter(master.games.values()))
        self.assertEqual((game['want'], game['direct'], game['open_slots']), ('relay', None, (2,)))
        self.assertEqual(nat.mappings, [])     # nothing reaches the host from outside: no ports are opened
        self.assertEqual((start.mode, start.late, start.relay), ('relay', False, None))
        self.assertEqual(game['name'], '1+1-player game')

    def test_a_server_game_asks_for_the_window_of_its_ping_target(self):
        # x4ls server --ping-target 200: every site's ping is raised to the target (without it, measured pings stay as they are);
        # with Step 2 adaptive hot-join support, drop-in server games request protocol-5 adaptive=True in both cases.
        import os
        base = self.root
        for target, raised in (('200', True), ('', False)):
            self.root = base / f'srv{target or 0}'
            self.root.mkdir()
            master = fakes.FakeMaster()
            with mock.patch.dict(os.environ, {'X4LS_SERVER_PING_TARGET': target}), mock.patch.object(netplay, 'site_pings', return_value={'eu': 31.0}):
                host, _ = self.drop_in_host(master, request='HOST|0|1+1|Srv')
                self.assertIsNotNone(host.take_start(timeout=10), host.logs[-5:])
            game = next(iter(master.games.values()))
            self.assertTrue(game['adaptive'], target)
            self.assertEqual(game['pings'], {'eu': 200.0} if raised else {'eu': 31.0}, target)
            # the next host takes the same port: this one ends first (on Linux a port still held is refused)
            host.end_session()
            host.cancel()
            if host.job is not None and host.job.thread is not None:
                host.job.thread.join(5)

    def test_the_host_sends_a_join_it_saved_to_the_master_compressed(self):
        import gzip
        master = fakes.FakeMaster()
        host, _ = self.drop_in_host(master)
        self.assertIsNotNone(host.take_start(timeout=10))
        game = next(iter(master.games.values()))
        folder = host.backend.save_folder() / 'mpjoin'
        folder.mkdir(parents=True)
        package = b'PACKAGE' + bytes(100_000)
        (folder / 'j900.x4join').write_bytes(package)
        (folder / 'j900.xml.gz').write_bytes(b'the join save')
        host.session_running(tick=lambda: 900)
        game['send_join'] = [{'tick': 900, 'slot': 2}]   # the relay had slot 1 save a join of slot 2
        game['stamp'] += 1
        self.assertTrue(fakes.wait_for(lambda: 'j900.xml.gz' in game['files'], 10), host.logs[-5:])
        self.assertEqual(gzip.decompress(game['files']['j900.x4join.gz']), package)
        self.assertNotIn('j900.x4join', game['files'])
        self.assertLess(len(game['files']['j900.x4join.gz']), len(package) // 10)
        self.assertTrue(any("tick 900's files sent" in line for line in host.logs), host.logs[-5:])
        self.assertIn('Drop-in: 0 of 1 slot taken', ' '.join(host.state.lines))

    def test_a_master_that_refuses_the_compressed_package_gets_the_raw_one(self):
        master = fakes.FakeMaster()
        host, _ = self.drop_in_host(master)
        self.assertIsNotNone(host.take_start(timeout=10))
        game = next(iter(master.games.values()))
        game['refuse'] = ('j901.x4join.gz',)
        folder = host.backend.save_folder() / 'mpjoin'
        folder.mkdir(parents=True)
        (folder / 'j901.x4join').write_bytes(b'PACKAGE')
        (folder / 'j901.xml.gz').write_bytes(b'SAVE')
        host.session_running(tick=lambda: 901)
        game['send_join'] = [{'tick': 901, 'slot': 2}]
        game['stamp'] += 1
        self.assertTrue(fakes.wait_for(lambda: 'j901.xml.gz' in game['files'], 10), host.logs[-5:])
        self.assertEqual(game['files']['j901.x4join'], b'PACKAGE')

    def test_a_join_the_master_no_longer_waits_for_is_not_sent_raw(self):
        # live, 23 Nov: a retry after a timed-out answer met not_asked and then sent the 190 MB package raw
        master = fakes.FakeMaster()
        host, _ = self.drop_in_host(master)
        self.assertIsNotNone(host.take_start(timeout=10))
        game = next(iter(master.games.values()))
        game['refuse'] = ('j902.x4join.gz', 'j902.x4join')
        game['refuse_code'] = 'not_asked'
        folder = host.backend.save_folder() / 'mpjoin'
        folder.mkdir(parents=True)
        (folder / 'j902.x4join').write_bytes(b'PACKAGE')
        (folder / 'j902.xml.gz').write_bytes(b'SAVE')
        host.session_running(tick=lambda: 902)
        game['send_join'] = [{'tick': 902, 'slot': 2}]
        game['stamp'] += 1
        self.assertTrue(fakes.wait_for(lambda: any('no longer waits' in line for line in host.logs), 10), host.logs[-5:])
        time.sleep(1)
        uploads = [args[2] for name, args, kwargs in master.called('upload') if args[2].startswith('j902')]
        self.assertEqual(uploads, ['j902.x4join.gz'])   # once, and never the raw package

    def test_a_joiner_of_a_running_drop_in_game_joins_it_late(self):
        master = fakes.FakeMaster()
        host, _ = self.drop_in_host(master)
        self.assertIsNotNone(host.take_start(timeout=10))
        game = next(iter(master.games.values()))
        listed = master.api_games(self.RELEASE)[0]
        self.assertEqual(netplay.game_row(listed, self.RELEASE)['open'], 1)   # the public list shows the free slot
        joiner = self.flow('joiner', fakes.network(master))
        joiner.request('JOINCODE|K7QX-3FNA')
        start = joiner.take_start(timeout=20)
        self.assertIsNotNone(start, (joiner.state.lines, joiner.logs[-6:]))
        self.assertEqual((start.slot, start.late, start.mode, start.relay_host), (2, True, 'relay', fakes.RELAY_HOST))
        self.assertEqual(start.token, game['start']['relay']['token'])
        self.assertEqual(joiner.backend.installed, [])   # the hot join starts its own X4 with the join save
        command = self.builds[0]
        self.assertEqual(command[command.index('--open') + 1], '2')   # the joiner's overlay keeps the open slot

    def test_without_the_master_drop_in_slots_play_on_the_hosts_own_relay(self):
        # 11 Dec: no refusal any more (it said 'need the master server'): the LAN game's own relay takes them
        # (tests/test_launcher_dropin_own_relay.py: the late joiner, the join files through the lobby port)
        master = fakes.FakeMaster(reachable=False)
        host, _ = self.drop_in_host(master)
        start = host.take_start(timeout=10)
        self.assertIsNotNone(start, host.state.lines)
        self.assertEqual((start.mode, start.open_slots), ('lan', (2,)))
        self.assertIsNotNone(start.relay)


class HostStart(FlowCase):
    """The start of a hosted game (the Host form's Start, docs/NETPLAY.md "The start of a hosted game"): the request's
    last field, the table of this PC's hostable starts in every phase of the state, the start and its story form handed
    to the backend, a start that cannot be hosted said on the page, the start in the master's game record."""
    CADET = 'x4ep1_gamestart_terran1'

    def test_the_host_request_carries_the_start(self):
        parse = netplay.parse_request
        self.assertEqual(parse(f'HOST|0|2|Cadets|{self.CADET}'), netplay.Request('HOST', players=2, name='Cadets', start=self.CADET))
        self.assertEqual(parse(f'HOST|1|1+2||{self.CADET}'), netplay.Request('HOST', public=True, players=1, open=2, start=self.CADET))
        self.assertEqual(parse('HOST|0|2|Coop|Not a start!'), netplay.Request('HOST', players=2, name='CoopNot a start!'))
        self.assertEqual(parse('HOST|0|2|Coop|'), netplay.Request('HOST', players=2, name='Coop'))   # as before: a name
        for text in (f'HOST|0|2|Cadets|{self.CADET}', f'HOST|1|1+7||{self.CADET}', 'HOST|1|4|Friday night'):
            self.assertEqual(netplay.request_text(parse(text)), text)
        longest = netplay.request_text(netplay.Request('HOST', public=True, players=7, open=1, name='\u00e9' * 20, start='s' * 64))
        self.assertEqual(parse(longest).start, 's' * 64)
        self.assertLessEqual(len(longest.encode('utf-8')), 200)   # a spelled request's limit (the page's MAX_REQUEST_BYTES)
        self.assertIsNone(parse('HOST|0|9|x|' + self.CADET))

    def test_the_page_gets_the_starts_in_every_phase(self):
        host = self.flow('host', fakes.network(None), master_url=None, starts=fakes.STARTS)
        self.assertTrue(fakes.wait_for(lambda: self.fields(host).get('host_starts')), host.logs[-3:])
        starts = self.fields(host)['host_starts']
        self.assertEqual([(row['id'], row['story'], row.get('default')) for row in starts],
                         [('x4ep1_gamestart_discover', False, True), (self.CADET, True, None)])
        self.assertEqual((starts[1]['label'], starts[1]['page'], starts[1]['line']), ('Terran Cadet', 1021, 900))
        self.assertEqual((host.start_label(self.CADET), host.start_label('x4ep1_gamestart_fight')), ('Terran Cadet', 'fight'))
        host.state.set('browsing', ('Looking for games...',), games=[])
        self.assertEqual(self.fields(host)['host_starts'], starts)       # kept: the phase changes, the starts stay
        self.assertIn("host_starts = {{id = 'x4ep1_gamestart_discover'", host.state.text())
        host.state.set('error', ('x',), host_starts=[])
        self.assertEqual(self.fields(host)['host_starts'], [])            # a phase's own field wins
        # the launcher's default start (x4ls lobby --base-start) is the one marked
        other = self.flow('other', fakes.network(None), master_url=None, starts=fakes.STARTS, base_start=self.CADET)
        self.assertTrue(fakes.wait_for(lambda: self.fields(other).get('host_starts')))
        self.assertEqual([row.get('default') for row in self.fields(other)['host_starts']], [None, True])
        # no table (no game data here): no field, the page shows no Start
        bare = self.flow('bare', fakes.network(None), master_url=None)
        self.assertTrue(bare.host_starts.done.wait(5))
        self.assertNotIn('host_starts', self.fields(bare))

    def hosted_with(self, name, request, starts=fakes.STARTS, base='x4ep1_gamestart_discover'):
        master = fakes.FakeMaster()
        files = fakes.make_session(self.root / name / 'session', 2)
        files.recipe['session']['base_start'] = base
        host = self.flow(name, fakes.network(master, fakes.FakeNat(reachable=True)), host_files=files, starts=starts)
        host.request(request)
        return master, host

    def test_a_story_start_reaches_the_backend_and_the_masters_list(self):
        master, host = self.hosted_with('host', f'HOST|1|2|Cadets|{self.CADET}', base=self.CADET)
        self.wait_phase(host, 'hosting')
        self.assertEqual(host.backend.hosted_starts, [(self.CADET, True)])   # every player 2..N with its story
        game = next(iter(master.games.values()))
        self.assertEqual(game['gamestart'], self.CADET)
        self.assertTrue(any('the start x4ep1_gamestart_terran1 (every player has its own story)' in row for row in host.logs))

    def test_without_a_start_the_default_and_without_a_table_the_start_as_asked(self):
        master, host = self.hosted_with('host', 'HOST|0|2|x')
        self.wait_phase(host, 'hosting')
        self.assertEqual(host.backend.hosted_starts, [('x4ep1_gamestart_discover', False)])
        self.assertEqual(host.backend.hosted_modes, [''])                   # no Company field: the launcher's default
        self.assertEqual(next(iter(master.games.values()))['gamestart'], 'x4ep1_gamestart_discover')
        self.port = fakes.free_port_pair()   # its own ports: the first host still listens (Linux never shares a port)
        _, bare = self.hosted_with('bare', f'HOST|0|2|x|{self.CADET}', starts=None)
        self.wait_phase(bare, 'hosting')
        self.assertEqual(bare.backend.hosted_starts, [(self.CADET, None)])   # the session tool decides (netkit.start_story)

    def test_own_companies_reach_the_backend(self):
        _, host = self.hosted_with('own', 'HOST|0|2|Rivals|company=own')
        self.wait_phase(host, 'hosting')
        self.assertEqual(host.backend.hosted_modes, ['factions'])           # every player its own company

    def test_a_start_that_cannot_be_hosted_is_said_on_the_page(self):
        _, host = self.hosted_with('host', 'HOST|0|2|x|x4ep1_gamestart_trade')
        self.wait_phase(host, 'error')
        self.assertIn('A game cannot be hosted with the start x4ep1_gamestart_trade:', host.state.lines)
        self.assertTrue(any('on_foot' in line for line in host.state.lines), host.state.lines)
        self.assertEqual(host.backend.hosted, [])
        _, other = self.hosted_with('other', 'HOST|0|2|x|x4ep1_gamestart_boron1')
        self.wait_phase(other, 'error')
        self.assertTrue(any('no such start' in line for line in other.state.lines), other.state.lines)


class HandOver(FlowCase):
    """The Steam helper's flow: hosting and joining are handed to x4ls lobby (restart), resolved first."""

    class Restarting(fakes.FakeBackend):
        def restart_for(self, request):
            return request.kind == 'HOST' or request.joins

    def test_requests_become_the_lobbys_first_request(self):
        helper = self.flow('helper', fakes.network(fakes.FakeMaster()))
        helper.backend.__class__ = self.Restarting
        helper.request('HOST|1|4|Zoë')
        self.assertEqual(helper.state.phase, 'restart')
        self.assertEqual(helper.take_handover(), 'HOST|1|4|Zoë')
        helper.backend.clipboard = 'k7qx3fna'
        helper.request('JOIN')
        self.assertEqual(helper.take_handover(), 'JOINCODE|K7QX-3FNA')   # the clipboard is read here, not later
        helper.backend.clipboard = 'just words'
        helper.request('JOIN')
        self.assertEqual(helper.state.phase, 'error')
        self.assertIsNone(helper.take_handover())
        helper.backend.clipboard = ''   # empty; and not to be read on this PC: the page says which (25 Dec 2026)
        helper.request('JOIN')
        self.assertIn('The clipboard is empty', ' '.join(helper.state.lines))
        helper.backend.clipboard_missing = lambda: 'cannot read the clipboard on this PC'
        helper.request('JOIN')
        self.assertIn('cannot read the clipboard', ' '.join(helper.state.lines))
        helper.listing['lan'] = [{'ip': '192.168.10.9', 'candidates': ['192.168.10.9', '10.1.2.3'], 'code': '-',
                                  'tcp_port': 47001, 'release': self.RELEASE}]
        helper.request('JOINLAN|1')
        self.assertEqual(helper.take_handover(), 'JOINCODE|192.168.10.9:47001,10.1.2.3:47001')
        helper.request('JOINGAME|g7')
        self.assertEqual(helper.take_handover(), 'JOINGAME|g7')

    class ProfileRestarting(fakes.FakeBackend):
        def restart_for(self, request):
            return request.kind in ('HOST', 'MPPROFILE') or request.joins

    def test_the_multiplayer_profile_button_restarts_once_without_a_game(self):
        # host-norestart: MPPROFILE in the Steam helper: the restart notice ('profile'), the hand-over text MPPROFILE;
        # an X4 already in its multiplayer profile (no restart for it) only says so
        helper = self.flow('helper', fakes.network(fakes.FakeMaster()))
        helper.backend.__class__ = self.ProfileRestarting
        helper.request('MPPROFILE')
        self.assertEqual(helper.state.phase, 'restart')
        self.assertEqual(helper.state.view()[3]['restart_for'], 'profile')
        self.assertEqual(helper.take_handover(), 'MPPROFILE')
        page = self.flow('page', fakes.network(fakes.FakeMaster()))
        before = page.state.phase
        page.request('MPPROFILE')
        self.assertEqual(page.state.phase, before)
        self.assertIn('multiplayer profile already', page.state.view()[2][-1])
        self.assertIsNone(page.take_handover())



class StandingStill(FlowCase):
    """#130: a host or join that stops making progress ends with a plain message on the page and a row of the log,
    every request is a row of the log, and the page can open the log's folder. (A player's HOST on 0.22.0 left the
    Steam-started page waiting with nothing in helper.log.)"""

    class Hanging(netplay.Job):
        stall_limit = 0.4
        release = None

        def run(self):
            self.step('looking for a ready-made session')
            type(self).release.wait(10)   # a call that never comes back (PowerShell, a pipe, a download)

    class Backend(fakes.FakeBackend):
        log_file = Path('C:/Users/player/AppData/Local/X4 Online/repo/.local/helper.log')
        opened = 0

        def restart_for(self, request):
            return request.kind == 'HOST' or request.joins

        def handover_job(self, request):
            return StandingStill.Hanging

        def log_path(self):
            return self.log_file

        def open_log(self):
            type(self).opened += 1

    def setUp(self):
        super().setUp()
        StandingStill.Hanging.release = __import__('threading').Event()
        self.addCleanup(StandingStill.Hanging.release.set)

    def helper(self):
        flow = self.flow('helper', fakes.network(None), master_url='')
        flow.backend.__class__ = self.Backend
        return flow

    def test_a_step_without_progress_ends_with_what_to_try(self):
        flow = self.helper()
        flow.request('HOST|0|3|Spiel für alle')
        self.assertEqual(flow.state.phase, 'preparing')
        self.wait_phase(flow, 'error', 5)
        lines = flow.state.view()[2]
        self.assertIn('looking for a ready-made session made no progress', lines[0])
        self.assertIn('press Send report on this page', lines[1])   # row 328: never a log file to send, it holds names
        self.assertIn('shortcut', lines[1])
        self.assertFalse(any('.log' in line or 'send us' in line for line in lines), lines)
        rows = chr(10).join(flow.logs)
        self.assertIn("netplay: request HOST players=3 drop-in=0 public=0 start=(default) company=(default) name='Spiel für alle'", rows)
        self.assertIn('netplay: Hanging: looking for a ready-made session', rows)
        self.assertIn("made no progress for 0 s at 'looking for a ready-made session': stopped", rows)
        self.assertIsNone(flow.job)                      # the page is the player's again: Try again starts anew
        flow.request('HOST|0|3|Spiel für alle')
        self.assertEqual(flow.state.phase, 'preparing')
        self.assertIsNotNone(flow.job)

    def test_steps_that_move_on_are_not_stopped(self):
        flow = self.helper()

        class Moving(netplay.Job):
            stall_limit = 0.4

            def run(self):
                for index in range(8):
                    self.progress('session', index / 8)   # progress keeps it going past the limit
                    time.sleep(0.1)
                self.flow.state.set('restart', ('done',))
        flow.backend.handover_job = lambda request: Moving
        flow.request('HOST|0|2|x')
        self.wait_phase(flow, 'restart', 5)
        self.assertFalse(any('made no progress' in row for row in flow.logs))

    def test_a_failure_says_at_which_step(self):
        flow = self.helper()

        class Failing(netplay.Job):
            def run(self):
                self.step('asking the master server')
                raise ValueError('boom')
        flow.backend.handover_job = lambda request: Failing
        flow.request('JOINCODE|K7QX-3FNA')
        self.wait_phase(flow, 'error', 5)
        rows = chr(10).join(flow.logs)
        self.assertIn("netplay: request JOINCODE text='K7QX-3FNA'", rows)
        self.assertIn("Failing failed at 'asking the master server': ValueError: boom", rows)
        self.assertIn('Traceback', rows)

    def test_open_log_and_firewall_do_not_hold_the_answer(self):
        flow = self.helper()
        flow.request('OPENLOG')
        self.assertEqual(self.Backend.opened, 1)
        plain = self.flow('plain', fakes.network(None), master_url='')
        plain.request('OPENLOG')                        # a backend without a log folder says so
        self.assertIn('cannot open the log folder', plain.state.view()[2][-1])
        self.assertEqual(flow.log_path(), self.Backend.log_file)
        release = __import__('threading').Event()
        with mock.patch.object(netplay.Flow, 'allow_firewall', lambda self: release.wait(10)):
            started = time.time()
            flow.request('FIREWALL')                    # Windows' prompt waits for the player, the page does not
            self.assertLess(time.time() - started, 1)
            release.set()

    def test_describe_names_every_field_the_page_sent(self):
        self.assertEqual(netplay.describe(netplay.parse_request('HOST|1|2+3|Zoë|x4ep1_gamestart_terran1|company=own')),
                         "HOST players=2 drop-in=3 public=1 start=x4ep1_gamestart_terran1 company=factions name='Zoë'")
        self.assertEqual(netplay.describe(netplay.parse_request('JOINLAN|2')), 'JOINLAN row=2')
        self.assertEqual(netplay.describe(netplay.parse_request('JOIN4')), 'JOINSLOT slot=4')
        self.assertEqual(netplay.describe(netplay.parse_request('BROWSE')), 'BROWSE')


class RemoveBeforeTheStart(FlowCase):
    """The host's Remove of a joined player before the start (playtest 7 Dec item 17), the host's and the joiner's
    launcher jobs in this process: the page's KICK|2 into the host's job, the joiner's job ends with the line its page
    shows, slot 2 is free again and the next joiner takes it. Through the LAN lobby, and through the real master
    (src/lockstep/master on 127.0.0.1) with the real client (masterclient). No X4: the page's Remove button and the
    removed player's page are the views' tests (test_native_gate_lobby_views)."""
    REMOVED = 'The host removed you from this game.'

    def joiner_failed(self, joiner):
        reached = fakes.wait_for(lambda: joiner.state.phase == 'error', 20)
        self.assertTrue(reached, (joiner.state.phase, joiner.state.lines, joiner.logs[-6:]))
        self.assertIn(self.REMOVED, ' '.join(joiner.state.lines))

    def both_ready(self, host):
        """Player 2 is here and ready. The host's own 'can start' says less: it may start alone, others drop in later."""
        fields = self.fields(host)
        return fields.get('can_start') is True and [row.get('ready') for row in fields.get('players') or []] == [True, True]

    def test_on_the_lan(self):
        host = self.flow('host', fakes.network(fakes.FakeMaster(reachable=False)), host_files=self.session_files(2),
                         auto_start=False)
        host.request('HOST|0|2|')
        self.wait_phase(host, 'hosting')
        invite = self.fields(host)['code']
        address, _port, _token = lobby.parse_invite(invite)
        joiner = self.flow('joiner', fakes.network(fakes.FakeMaster(reachable=False)))
        joiner.backend.clipboard = invite.replace(address, '127.0.0.1')
        joiner.request('JOIN')
        self.assertTrue(fakes.wait_for(lambda: self.both_ready(host), 20), host.state.lines)
        host.request('KICK|1')                                   # the host's own slot: refused
        host.request('KICK|2')
        self.joiner_failed(joiner)
        self.assertTrue(fakes.wait_for(lambda: len(self.fields(host).get('players') or []) == 1, 10),
                        self.fields(host).get('players'))
        self.assertIsNone(host.take_start(timeout=0.3))
        again = self.flow('again', fakes.network(fakes.FakeMaster(reachable=False)))   # slot 2 is given out again
        again.backend.clipboard = invite.replace(address, '127.0.0.1')
        again.request('JOIN')
        self.assertTrue(fakes.wait_for(lambda: self.both_ready(host), 20), host.state.lines)
        host.request('START')
        start = again.take_start(timeout=10)
        self.assertIsNotNone(start, again.state.lines)
        self.assertEqual(start.slot, 2)
        self.assertIsNotNone(host.take_start(timeout=10))

    def test_through_the_real_master(self):
        from lockstep.launcher import masterclient
        from lockstep.master import server
        from master_support import MasterLimits, free_relay_ports
        with __import__('tempfile').TemporaryDirectory() as tmp:
            master = server.Master(server.MasterOptions(bind='127.0.0.1', http_port=0, echo_port=0,
                                                        relay_ports=free_relay_ports(), data=Path(tmp) / 'data',
                                                        limits=MasterLimits()), log=lambda line: None).start()
            try:
                url = f'http://127.0.0.1:{master.http_port}'

                def real():
                    net = fakes.network(nat=fakes.FakeNat(reachable=False))
                    net.modules['masterclient'] = masterclient   # the real client, to the real master
                    return net
                host = self.flow('host', real(), master_url=url, host_files=self.session_files(2), auto_start=False)
                host.request('HOST|0|2|Remove test')
                self.wait_phase(host, 'hosting', 20)
                code = self.fields(host)['code']
                joiner = self.flow('joiner', real(), master_url=url)
                joiner.request('JOINCODE|' + code)
                self.assertTrue(fakes.wait_for(lambda: self.both_ready(host), 30),
                                (host.state.lines, joiner.state.lines, joiner.logs[-6:]))
                host.request('KICK|2')
                self.joiner_failed(joiner)
                self.assertTrue(fakes.wait_for(lambda: len(self.fields(host).get('players') or []) == 1, 15),
                                self.fields(host).get('players'))
                again = self.flow('again', real(), master_url=url)
                again.request('JOINCODE|' + code)
                self.assertTrue(fakes.wait_for(lambda: self.both_ready(host), 30),
                                (host.state.lines, again.state.lines))
                self.assertEqual([row.get('slot') for row in self.fields(host)['players']], [1, 2])
                self.assertTrue(any('removed player 2 (master)' in line for line in host.logs), host.logs[-8:])
            finally:
                for flow in self.flows:
                    flow.cancel()
                master.close()


class LanLobby(unittest.TestCase):
    """netlan.GameHost directly: admissions, an older launcher, ready and the start."""

    def setUp(self):
        self.folder = fakes.Folder()
        self.port = fakes.free_port_pair()
        self.allow = netlan.AllowList(self.folder.path / 'allow.txt')
        self.host = netlan.GameHost(self.port, 3, 'rel-1', 'kit-1', self.allow, log=lambda text: None, token='ab' * 16)

    def tearDown(self):
        self.host.close()
        self.folder.cleanup()

    def hello(self, message):
        sock = socket.create_connection(('127.0.0.1', self.port), timeout=5)
        lines = lobby.Lines(sock)
        lobby.send(sock, message)
        for _ in range(200):
            self.host.poll()
            answer = lines.wait(0.02)
            if answer is not None:
                return sock, lines, answer
        self.fail('no answer')

    def test_who_gave_up_before_the_host_answered_takes_no_place(self):
        hello = {'join': 1, 'release': 'rel-1', 'kit': None, 'token': 'ab' * 16}
        for _ in range(3):   # more than the game has places
            sock = socket.create_connection(('127.0.0.1', self.port), timeout=5)
            lobby.send(sock, hello)
            sock.close()
        sock, _, answer = self.hello(hello)
        self.addCleanup(sock.close)
        self.assertEqual((answer['ok'], answer.get('slot'), sorted(self.host.players)), (True, 2, [2]))

    def test_private_public_releases_and_an_older_launcher(self):
        sock, _, answer = self.hello({'join': 1, 'release': 'rel-1', 'kit': None, 'token': None})
        self.assertEqual(answer, {'ok': False, 'why': "the invite code is not this game's"})
        sock.close()
        sock, _, answer = self.hello({'join': 1, 'release': 'rel-2', 'kit': None, 'token': 'ab' * 16})
        self.assertIn('release rel-1', answer['why'])
        sock.close()
        first, first_lines, answer = self.hello({'join': 1, 'release': 'rel-1', 'kit': None, 'token': 'ab' * 16})
        self.assertEqual((answer['ok'], answer['slot'], answer['clients'], answer['token']), (True, 2, 3, 'ab' * 16))
        self.assertEqual(self.host.ready_slots(), [])               # ready once its overlay is built
        old, old_lines, answer = self.hello({'token': 'ab' * 16, 'kit': 'kit-1'})   # x4ls lobby before netplay
        self.assertEqual(answer['slot'], 3)
        self.assertEqual(self.host.ready_slots(), [3])
        self.assertFalse(self.host.all_ready())
        lobby.send(first, {'ready': True})
        self.assertTrue(fakes.wait_for(lambda: self.host.poll() or self.host.all_ready(), 5))
        late, _, answer = self.hello({'join': 1, 'release': 'rel-1', 'token': 'ab' * 16})
        self.assertEqual(answer['why'], 'the game is full')
        late.close()
        self.assertEqual(self.host.start(1800000000, 'ab' * 16), ('127.0.0.1',))
        message = None
        for _ in range(10):
            message = first_lines.wait(2)
            if message and 'start' in message:
                break
        self.assertEqual(message, {'start': {'host': '127.0.0.1', 'port': self.port, 'arm_at': 1800000000, 'slot': 2,
                                             'token': 'ab' * 16}})
        self.assertEqual(self.allow.path.read_text().split(), ['127.0.0.1'])
        for sock in (first, old):
            sock.close()

    def test_the_host_removes_a_joined_player_before_the_start(self):
        """Item 17 (7 Dec): the host's Remove in a LAN game: the player is told and its slot is free again."""
        sock, lines, answer = self.hello({'join': 1, 'release': 'rel-1', 'kit': None, 'token': 'ab' * 16})
        self.assertEqual(answer['slot'], 2)
        self.assertFalse(self.host.kick(3))                      # nobody there
        self.assertTrue(self.host.kick(2))
        told = None
        for _ in range(10):
            told = lines.wait(1)
            if told and told.get('removed'):
                break
        self.assertEqual(told, {'removed': True})
        self.assertEqual(self.host.free_slots(), [2, 3])
        sock.close()
        again, _, answer = self.hello({'join': 1, 'release': 'rel-1', 'kit': None, 'token': 'ab' * 16})
        self.assertEqual(answer['slot'], 2)                       # given out again
        again.close()

    def test_a_master_game_sends_lan_joiners_to_its_code(self):
        self.host.game_id = 'g1'
        self.host.code = 'K7QX-3FNA'
        sock, _, answer = self.hello({'join': 1, 'release': 'rel-1', 'token': 'ab' * 16})
        self.assertEqual(answer, {'ok': False, 'why': 'this game is joined with its code', 'code': 'K7QX-3FNA'})
        sock.close()

    def test_the_allow_list_learns_addresses_once(self):
        self.assertFalse(self.allow.add('127.0.0.1'))
        self.assertTrue(self.allow.add('192.0.2.7'))
        self.assertFalse(self.allow.add('192.0.2.7'))
        self.assertFalse(self.allow.add('not-an-ip'))
        self.assertEqual(self.allow.path.read_text().split(), ['127.0.0.1', '192.0.2.7'])


class LanFiles(unittest.TestCase):
    def test_fetch_verifies_resumes_and_refuses(self):
        from lockstep.launcher import netfiles
        folder = fakes.Folder()
        try:
            data = bytes(range(256)) * 5000
            source = folder.path / 'session-save.xml.gz'
            source.write_bytes(data)
            sha = netfiles.sha256_file(source)
            allow = {'127.0.0.1'}
            token = 'cd' * 16
            files = netfiles.FileHost(token, 0, allow, (2,), bind='127.0.0.1').start()
            try:
                files.offer('session-save.xml.gz', source)
                with self.assertRaises(ValueError):
                    files.offer('j600.x4join', source)              # only the three session names
                dest = folder.path / 'got' / 'session-save.xml.gz'
                seen = []
                netfiles.fetch('127.0.0.1', files.port, token, 2, 'session-save.xml.gz', dest, sha,
                               progress=lambda done, total: seen.append(done))
                self.assertEqual(dest.read_bytes(), data)
                self.assertEqual(seen[-1], len(data))
                part = folder.path / 'again' / 'session-save.xml.gz.part'
                part.parent.mkdir()
                part.write_bytes(data[:100000])
                netfiles.fetch('127.0.0.1', files.port, token, 2, 'session-save.xml.gz', part.parent / 'session-save.xml.gz', sha)
                self.assertEqual(files.served[-1][2:], (100000, len(data)))
                # A partial file longer than the offered one (left from another file of this name): the host refuses
                # its offset, the joiner drops it and fetches the file from byte 0.
                stale = folder.path / 'stale' / 'session-save.xml.gz.part'
                stale.parent.mkdir()
                stale.write_bytes(b'x' * (len(data) + 10))
                with mock.patch.object(netfiles.time, 'sleep'):
                    netfiles.fetch('127.0.0.1', files.port, token, 2, 'session-save.xml.gz', stale.parent / 'session-save.xml.gz', sha)
                self.assertEqual((stale.parent / 'session-save.xml.gz').read_bytes(), data)
                self.assertFalse(stale.exists())
                self.assertEqual(files.served[-1][2:], (0, len(data)))
                with self.assertRaisesRegex(netfiles.FetchError, r'refused by the host \(mac\)'):
                    netfiles.fetch('127.0.0.1', files.port, 'ef' * 16, 2, 'session-save.xml.gz', folder.path / 'a', sha, retries=0)
                with self.assertRaisesRegex(netfiles.FetchError, r'\(slot\)'):
                    netfiles.fetch('127.0.0.1', files.port, token, 3, 'session-save.xml.gz', folder.path / 'b', sha, retries=0)
                with self.assertRaisesRegex(netfiles.FetchError, 'another file'):
                    netfiles.fetch('127.0.0.1', files.port, token, 2, 'session-save.xml.gz', folder.path / 'c', '0' * 64, retries=0)
                allow.discard('127.0.0.1')
                with self.assertRaisesRegex(netfiles.FetchError, r'\(address\)'):
                    netfiles.fetch('127.0.0.1', files.port, token, 2, 'session-save.xml.gz', folder.path / 'd', sha, retries=0)
            finally:
                files.close()
        finally:
            folder.cleanup()


class HostLines(unittest.TestCase):
    """The live run of 23 Nov: the router opened the ports (NAT-PMP) but Windows Firewall blocked the release's own
    python.exe, and the host's local relay said tick -1 before its first step, which the master refuses."""
    def test_mapped_but_unreachable_names_the_firewall(self):
        from lockstep.launcher import nethost
        line = nethost.network_line({'mode': 'relay', 'mapping': 'natpmp', 'ping_ms': 11})
        self.assertIn('firewall on this PC', line)
        self.assertIn('Ping to the server 11 ms', line)
        self.assertNotIn('firewall', nethost.network_line({'mode': 'relay', 'mapping': 'none'}))
        self.assertIn('NAT-PMP', nethost.network_line({'mode': 'direct', 'mapping': 'natpmp'}))

    def test_the_heartbeat_tick_is_never_negative(self):
        from lockstep.launcher import nethost
        host = nethost.HostJob.__new__(nethost.HostJob)
        host.flow = mock.Mock(session_info={'tick': lambda: -1})
        self.assertEqual(host.session_tick(), 0)
        host.flow.session_info = {'tick': lambda: 1234}
        self.assertEqual(host.session_tick(), 1234)


class Firewall(unittest.TestCase):
    """FIREWALL: an inbound rule for the launcher's own Python, asked of Windows through its elevation prompt."""
    def test_the_rule_names_python_exe_beside_pythonw(self):
        kit = Path('C:/Games/X4 Online')
        rule = netplay.firewall_rule(kit / 'python' / 'pythonw.exe')
        if rule is None:
            self.skipTest('the known folder is asked on Windows only')
        self.assertIn(r'program="C:\Games\X4 Online\python\python.exe"', rule)
        self.assertIn('dir=in action=allow', rule)
        self.assertTrue(rule.startswith(f'advfirewall firewall add rule name="{netplay.MOD_NAME} ({kit.name})"'))

    def test_the_request_asks_windows_and_notes_it(self):
        self.assertEqual(netplay.parse_request('FIREWALL').kind, 'FIREWALL')
        if netplay.firewall_rule() is None:
            self.skipTest('the known folder is asked on Windows only')
        flow = netplay.Flow.__new__(netplay.Flow)
        flow.state = netplay.State()
        flow.state.set('hosting', ('Join code: K7QX-3FNA',), code='K7QX-3FNA')
        flow.log = lambda *_: None
        import ctypes
        with mock.patch.object(ctypes.windll.shell32, 'ShellExecuteW', return_value=42) as shell:
            flow.allow_firewall()
        verb, program, arguments = shell.call_args[0][1:4]
        self.assertEqual((verb, program), ('runas', 'netsh.exe'))
        self.assertIn('advfirewall firewall add rule', arguments)
        _stamp, phase, lines, fields = flow.state.view()
        self.assertEqual(phase, 'hosting')
        self.assertEqual(fields.get('code'), 'K7QX-3FNA')
        self.assertTrue(lines[-1].startswith('Windows Firewall: once allowed'))


RULES = r"""Rule Name:                            python.exe
----------------------------------------------------------------------
Enabled:                              Yes
Direction:                            In
Profiles:                             Private,Public
Protocol:                             TCP
Action:                               Allow
Program:                              C:\users\player\appdata\local\x4 online\python\python.exe

Rule Name:                            other.exe
----------------------------------------------------------------------
Enabled:                              Yes
Direction:                            In
Action:                               Block
Program:                              C:\games\other\python.exe

Rule Name:                            off.exe
----------------------------------------------------------------------
Enabled:                              No
Direction:                            In
Action:                               Allow
Program:                              C:\games\off\python.exe
"""


class FirewallRules(unittest.TestCase):
    """firewall_allowed: Windows' own rules (its security alert's 'python.exe' rules) for the launcher's Python."""
    def test_an_enabled_allow_rule_for_this_python(self):
        allowed = netplay.firewall_allowed(r'C:\Users\Player\AppData\Local\X4 Online\python\pythonw.exe', rules_text=RULES)
        if sys.platform != 'win32':
            self.skipTest('the known folder is asked on Windows only')   # paths compare as Windows compares them
        self.assertTrue(allowed)                        # pythonw -> python.exe, case and separators as Windows
        self.assertFalse(netplay.firewall_allowed(r'C:\games\other\python.exe', rules_text=RULES))   # a Block rule
        self.assertFalse(netplay.firewall_allowed(r'C:\games\off\python.exe', rules_text=RULES))     # disabled
        self.assertFalse(netplay.firewall_allowed(r'C:\games\none\python.exe', rules_text=RULES))    # no rule


if __name__ == '__main__':
    unittest.main()


class OneHouse(unittest.TestCase):
    """Several players behind one address, whose questions the server counts together."""

    def test_an_upload_the_server_puts_off_is_sent_again(self):
        """'slow down' is no word about the save, and its end was the end of the round for every player."""
        from lockstep.launcher import masterclient, nethost
        asked, rows = [], []

        def upload(game_id, secret, name, path):
            asked.append(name)
            if len(asked) <= 3:
                raise masterclient.MasterError('rate_limited', 'too many requests from your address; slow down', 429)
        master = mock.Mock(upload=upload, receiving=lambda *a: False, stands=lambda *a: False)
        game = {'game_id': 'a' * 16, 'secret': 's', 'host_ticket': 't'}
        with mock.patch.object(nethost, 'UPLOAD_PAUSE_S', 0.01):
            nethost.send_again(master, game, 'session-save.xml.gz', 'x', (masterclient.MasterError,), rows.append, lambda: None)
        self.assertEqual((len(asked), len(rows)), (4, 3))
        master.upload = mock.Mock(side_effect=masterclient.MasterError('rate_limited', 'too many new games from your address', 429))
        with self.assertRaises(masterclient.MasterError):   # another limit stands, as before
            nethost.send_again(master, game, 'session-save.xml.gz', 'x', (masterclient.MasterError,), rows.append, lambda: None)

    def test_a_game_that_is_over_is_asked_about_now_and_then(self):
        """The server holds no poll of an ended game, it answers at once, for up to ten minutes. Asked again and again without a
        pause this used up what one address may ask, and the host in the same house could not send the next round's save."""
        asked = []

        def lobby(game_id, ticket, since=0, wait=25):
            asked.append(since)
            return {'stamp': 7, 'state': 'ended', 'players': []}
        watch = netplay.LobbyWatch(mock.Mock(lobby=lobby), 'a' * 16, 'b' * 32, (fakes.MasterError,), log=lambda row: None)
        self.addCleanup(watch.stop)
        self.assertTrue(fakes.wait_for(watch.over, 5))
        time.sleep(0.5)
        self.assertLessEqual(len(asked), 2)

    def test_the_polls_while_everybody_loads_are_counted_too(self):
        """Behind the Start each PC tells its load every STEP_EVERY_S, and each of these ended the poll of every PC in the house:
        three asked 8 times a second, 5 is what the server takes. The Start itself is heard at once."""
        asked, stamp = [], [3]

        def lobby(game_id, ticket, since=0, wait=25):
            asked.append(since)
            stamp[0] += 1   # (somebody's load moved on)
            return {'stamp': stamp[0], 'state': 'started' if len(asked) > 20 else 'lobby', 'players': []}
        watch = netplay.LobbyWatch(mock.Mock(lobby=lobby), 'a' * 16, 'b' * 32, (fakes.MasterError,), log=lambda row: None)
        self.addCleanup(watch.stop)
        self.assertTrue(fakes.wait_for(lambda: (watch.latest() or {}).get('state') == 'started', 5))
        time.sleep(0.5)
        self.assertEqual(len(asked), 21)


class ServerCommand(unittest.TestCase):
    """x4ls server (netcli.server_request): the HOST request and the environment of a headless server."""

    def args(self, **kw):
        import argparse
        base = dict(slots=4, draw=30, ping_target=0, name='Srv', public=False, mode='', base_start='', continue_save=None,
                    milestone=None)
        base.update(kw)
        return argparse.Namespace(**base)

    def test_slot_1_is_the_parked_server_and_every_other_slot_drops_in(self):
        from lockstep.launcher import joinchoice, netcli
        env = {'X4LS_SERVER_PING_TARGET': 'stale'}
        self.assertEqual(netcli.server_request(self.args(draw=0, public=True), env), 'HOST|1|1+3|Srv')
        self.assertEqual(env, {'X4LS_PARKED': '1:0', 'X4LS_SERVER_SLOT': '1', 'X4MP_DROP_IN': '1'})
        self.assertEqual(joinchoice.of_game(None, env), 'safe')   # late joins always, by the common reload
        env = {'X4MP_JOIN_WAY': 'second'}   # (set by hand it stays: its first friend comes in while the server plays on)
        self.assertEqual(netcli.server_request(self.args(slots=2, ping_target=200), env), 'HOST|0|1+1|Srv')
        self.assertEqual((env['X4LS_SERVER_PING_TARGET'], env['X4MP_JOIN_WAY']), ('200', 'second'))
        own = self.args(mode='factions'); netcli.server_request(own, {})   # (a company each: slots 2..N have their own)
        self.assertEqual((own.mode, own.players, own.drop_in), ('factions', 1, 3))
        each = self.args(mode='factions')   # a company each: slot 1 is the server's and no friend's
        netcli.server_request(each, {})
        self.assertEqual((each.mode, each.players, each.drop_in), ('factions', 1, each.slots - 1))
        for bad in (dict(slots=1), dict(slots=9), dict(draw=-1), dict(ping_target=401)):
            with self.assertRaises(SystemExit, msg=str(bad)):
                netcli.server_request(self.args(**bad), {})

    def test_the_ping_target_raises_every_site(self):
        self.assertIsNone(netplay.server_pings({'eu': 20}, {}))
        self.assertEqual(netplay.server_pings({'eu': 20, 'us': 250}, {'X4LS_SERVER_PING_TARGET': '200'}),
                         {'eu': 200.0, 'us': 250.0})
        self.assertEqual(netplay.server_pings({}, {'X4LS_SERVER_PING_TARGET': '150'}), {'local': 150})
        self.assertIsNone(netplay.server_pings({'eu': 20}, {'X4LS_SERVER_PING_TARGET': '900'}))

    def test_a_server_session_carries_its_slot_for_every_client(self):
        import os
        kit = mock.Mock(gate_dll=None)
        with mock.patch.dict(os.environ, {'X4LS_SERVER_SLOT': '1'}):
            self.assertIn('-srv1-', netkit.host_session_key(kit, 4, 'coop', 'x4ep1_gamestart_discover', (2, 3, 4)))
            command = netkit.new_session_command(kit, 4, 'coop', 'x4ep1_gamestart_discover', 'out', open_slots=(2, 3, 4),
                                                 gate_dll='g.dll')
        self.assertIn('native_gate_server_slot=1', command[command.index('--set') + 1])
        with mock.patch.dict(os.environ, {'X4LS_SERVER_SLOT': ''}):
            self.assertNotIn('-srv', netkit.host_session_key(kit, 4, 'coop', 'x4ep1_gamestart_discover', (2, 3, 4)))
            self.assertNotIn('--set', netkit.new_session_command(kit, 4, 'coop', 'x4ep1_gamestart_discover', 'out',
                                                                 gate_dll='g.dll'))

    def test_a_public_server_behind_the_relay_is_not_announced_on_its_own_network(self):
        from types import SimpleNamespace
        from lockstep.launcher import nethost
        job = SimpleNamespace(net={'landisco': SimpleNamespace(Announcer=fakes.FakeAnnouncer)}, on_end=lambda stop: None,
                              config=SimpleNamespace(lan_discovery=True, release='rk', port=47020, relay_only=False))
        for relay_only, announced in (('', True), ('1', False)):
            with mock.patch.dict(os.environ, {'X4LS_SERVER_SLOT': '1', netplay.RELAY_ONLY_ENV: relay_only}):
                self.assertEqual(nethost.HostJob.announce(job, True, 'K7QX-3FNA', 'A server', 8) is not None, announced)

    def test_a_server_gives_its_drop_in_slots_their_own_starts(self):
        import os
        kit = mock.Mock(gate_dll=None)
        env = {'X4LS_SERVER_SLOT': '1', 'X4LS_SERVER_STARTS': '3=x4ep1_gamestart_fight'}
        with mock.patch.dict(os.environ, env):
            command = netkit.new_session_command(kit, 3, 'coop', 'x4ep1_gamestart_discover', 'out', open_slots=(2, 3),
                                                 gate_dll='g.dll')
            key = netkit.host_session_key(kit, 3, 'coop', 'x4ep1_gamestart_discover', (2, 3))
        at = command.index('--start')
        self.assertEqual(command[at:at + 4], ['--start', '3=x4ep1_gamestart_fight', '--omit', '3=world'])
        with mock.patch.dict(os.environ, {'X4LS_SERVER_SLOT': '1', 'X4LS_SERVER_STARTS': ''}):
            self.assertNotEqual(key, netkit.host_session_key(kit, 3, 'coop', 'x4ep1_gamestart_discover', (2, 3)))
        for bad in ('1=x4ep1_gamestart_fight', '4=x4ep1_gamestart_fight', 'fight'):
            with self.subTest(bad=bad), self.assertRaises(SystemExit):
                netkit.server_starts_args(3, {'X4LS_SERVER_STARTS': bad})
        self.assertEqual(netkit.server_starts_args(3, {}), [])

    def test_a_server_session_takes_its_own_settings(self):
        import os
        kit = mock.Mock(gate_dll=None)
        env = {'X4LS_SERVER_SLOT': '1', 'X4LS_SERVER_SETS': 'native_gate_digest_parts={1,400000}; native_gate_join_mpp_admit=false'}
        with mock.patch.dict(os.environ, env):
            command = netkit.new_session_command(kit, 3, 'coop', 'x4ep1_gamestart_discover', 'out', open_slots=(2, 3),
                                                 gate_dll='g.dll')
            key = netkit.host_session_key(kit, 3, 'coop', 'x4ep1_gamestart_discover', (2, 3))
        sets = [command[i + 1] for i, a in enumerate(command) if a == '--set']
        self.assertEqual(sets, ['native_gate_server_slot=1', 'native_gate_digest_parts={1,400000}',
                                'native_gate_join_mpp_admit=false'])
        with mock.patch.dict(os.environ, {'X4LS_SERVER_SLOT': '1', 'X4LS_SERVER_SETS': ''}):
            self.assertNotEqual(key, netkit.host_session_key(kit, 3, 'coop', 'x4ep1_gamestart_discover', (2, 3)))
        for bad in ('digest_parts=1', 'native_gate_x', 'native_gate_X=1'):
            with self.subTest(bad=bad), self.assertRaises(SystemExit):
                netkit.server_sets_args({'X4LS_SERVER_SETS': bad})
        self.assertEqual(netkit.server_sets_args({}), [])


class VirtualLanPath(FlowCase):
    """docs/NETPLAY.md "The connection path" (16 Dec): a master game the probe does not reach runs on the host's relay
    when every joiner checked in at the host's virtual-LAN address before the start; else on the master's relay. The
    host's "virtual-LAN address" is 127.0.0.1 here (the test switch X4MP_VLAN_ADDRESSES), so the check-ins are real TCP."""

    def hosted(self, addresses, extra=None):
        master = fakes.FakeMaster()
        env = {netplay.VLAN_ADDRESSES_ENV: addresses, **(extra or {})}   # restored at the test's end, never leaked
        patcher = mock.patch.dict(os.environ, env)
        patcher.start()
        self.addCleanup(patcher.stop)
        host = self.flow('host', fakes.network(master, fakes.FakeNat(reachable=False)), host_files=self.session_files(2))
        host.request('HOST|1|2|Friday')
        self.wait_phase(host, 'hosting')
        return master, host, next(iter(master.games.values()))

    def test_every_joiner_reached_the_host_runs_on_its_relay(self):
        master, host, game = self.hosted('127.0.0.1')
        self.assertEqual(game['vlan']['candidates'], ['127.0.0.1'])
        self.assertEqual((game['want'], game['direct']), ('auto', None))
        self.assertTrue(self.fields(host)['network']['vlan'])
        self.assertIn('virtual LAN', nethost_line({'mode': 'relay', 'mapping': 'none', 'vlan': True}))
        joiner = self.flow('joiner', fakes.network(master))
        joiner.request('JOINCODE|K7QX-3FNA')
        start = joiner.take_start(timeout=30)
        self.assertIsNotNone(start, (joiner.state.lines, joiner.logs[-6:]))
        self.assertEqual((start.mode, start.path, start.relay_host), ('direct', 'vlan', '127.0.0.1'))
        self.assertEqual(len(game['reached']), 1)
        host_start = host.take_start(timeout=10)
        self.assertEqual((host_start.mode, host_start.path, host_start.relay_host), ('direct', 'vlan', '127.0.0.1'))
        self.assertEqual(host_start.relay.token, start.token)
        self.assertTrue(any('reaches this PC before the start' in line for line in host.logs), host.logs[-8:])
        self.assertEqual(netjoin.session_line(start), 'Over a virtual LAN to the host.')
        from lockstep.launcher import nethost
        self.assertTrue(nethost.session_network_line(host_start, {'network': {}}).startswith('Virtual LAN'))
        for line in (netjoin.session_line(start), nethost.network_line({'mode': 'direct', 'path': 'vlan'})):
            self.assertNotRegex(line, r'\d+\.\d+\.\d+\.\d+')   # never an address on the page

    def test_a_joiner_that_cannot_reach_the_host_puts_everyone_on_the_servers_relay(self):
        master, host, game = self.hosted('192.0.2.1')   # TEST-NET-1: nobody answers there
        joiner = self.flow('joiner', fakes.network(master))
        with mock.patch('lockstep.launcher.nethost.VLAN_HOLD_S', 1):
            joiner.request('JOINCODE|K7QX-3FNA')
            start = joiner.take_start(timeout=40)
        self.assertIsNotNone(start, (joiner.state.lines, joiner.logs[-6:]))
        self.assertEqual((start.mode, start.path, start.relay_host), ('relay', '', fakes.RELAY_HOST))
        self.assertEqual(game.get('reached'), [])
        self.assertTrue(any('not reachable over a virtual LAN' in line for line in joiner.logs), joiner.logs[-8:])

    def test_the_offer_goes_by_adapter_with_a_kind_per_address_and_a_cap(self):
        def row(name, ip, description=''):
            return {'ip': ip, 'netmask': '255.255.255.0', 'broadcast': None, 'name': name, 'description': description}
        rows = [row('Wi-Fi', '192.168.1.37', 'Intel(R) Wi-Fi 6E AX211'),
                row('vEthernet (WSL)', '172.20.16.1', 'Hyper-V Virtual Ethernet Adapter'),
                row('Ethernet 3', '10.147.17.5', 'ZeroTier Virtual Port'),
                row('Tailscale', '100.101.102.103', 'Tailscale Tunnel')]
        rows += [row(f'wg{n}', f'10.6.{n}.2') for n in range(5)]
        master = fakes.FakeMaster()
        patcher = mock.patch.dict(os.environ)
        patcher.start()
        self.addCleanup(patcher.stop)
        os.environ.pop(netplay.VLAN_ADDRESSES_ENV, None)
        os.environ.pop(netplay.VLAN_PATH_ENV, None)
        host = self.flow('host', fakes.network(master, fakes.FakeNat(reachable=False), netifs=fakes.FakeNetifs(rows)),
                         host_files=self.session_files(2))
        host.request('HOST|1|2|Friday')
        self.wait_phase(host, 'hosting')
        vlan = next(iter(master.games.values()))['vlan']
        self.assertEqual(vlan['candidates'], ['10.147.17.5', '100.101.102.103', '10.6.0.2', '10.6.1.2'])
        self.assertEqual(vlan['kinds'], ['zerotier', 'tailscale', 'wireguard', 'wireguard'])
        line = next(line for line in host.logs if 'virtual LAN offered' in line)
        self.assertNotRegex(line, r'\d+\.\d+\.\d+\.\d+')
        from lockstep.master import games
        self.assertEqual(games.parse_vlan(vlan)['candidates'], vlan['candidates'])   # the master keeps all four

    def test_the_test_switch_never_offers_a_site_range(self):
        master, host, game = self.hosted('10.147.17.5,192.0.2.1')
        self.assertEqual((game['vlan']['candidates'], game['vlan']['kinds']), (['192.0.2.1'], ['other']))

    def test_switched_off_offers_nothing(self):
        master, host, game = self.hosted('127.0.0.1', {netplay.VLAN_PATH_ENV: '0'})
        self.assertIsNone(game['vlan'])
        self.assertTrue(any('ports mapped' in line for line in host.logs), host.logs[-6:])   # hosted, offered nothing

    def test_a_late_joiner_off_the_virtual_lan_gets_a_clear_line(self):
        self.assertIn('virtual LAN', netjoin.VLAN_UNREACHED[0])
        self.assertIn('Hamachi', netjoin.VLAN_UNREACHED[0])
        self.assertIsNone(netjoin.vlan_of({'vlan': {'candidates': ['nope'], 'tcp_port': 1}}))
        self.assertEqual(netjoin.vlan_of({'vlan': {'candidates': ['25.1.2.3'], 'tcp_port': 47001, 'udp_port': 47000}}),
                         {'candidates': ['25.1.2.3'], 'tcp_port': 47001})
        self.assertIsNone(netjoin.vlan_of({}))

    def test_the_reach_key_is_the_masters(self):
        from lockstep.master import games
        self.assertEqual(netlan.reach_key('ab' * 16), games.reach_key('ab' * 16))
        self.assertRegex(netlan.reach_key('ab' * 16), r'^[0-9a-f]{32}$')


def nethost_line(network):
    from lockstep.launcher import nethost
    return nethost.network_line(network)
