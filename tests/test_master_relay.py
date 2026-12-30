"""The master's relay pool: the relay's settings from an uploaded play-recipe.json, its command line, and full games in
relay mode that really start tools/dev/native_gate_relay.py on 127.0.0.1 (protocol 4 datagrams are answered, a drop-in
game's join files go from the saver through the master to the joiner, a relay that ends or idles ends its game).
The join package reader is a stand-in (as in test_launcher_dropin.py); no X4 runs."""
import hashlib
import socket
import struct
import tempfile
import time
import unittest
from pathlib import Path
from unittest import mock

from master_support import (HOST_IP, OTHER_IP, PLAYER_IP, MasterCase, MasterLimits, recipe, sha256, udp_socket)
from lockstep.launcher import hotjoin, joinfiles, serve, session
from lockstep.master import relays


class FakeJoin:
    """Stands in for tools/dev/native_gate_join.py: a package is its own text, 'save=<sha of the save>=<tick>', up to its
    first zero byte (a real one is mostly zeros: the compressed copy's case). What comes after is the package's too: one
    that cannot be read is a refused join, and the joiner is told so at once."""
    class JoinError(Exception):
        pass

    @staticmethod
    def read_package(data):
        _, save_sha, tick = data.partition(b'\0')[0].decode().split('=')
        return {'sha': hashlib.sha256(data).hexdigest(), 'header': {'save_sha': save_sha},
                'sections': {'gate': {'tick': int(tick)}}}


def state_report(token, slot, tick, clients, lookahead=1):
    """A protocol 4 state report as a client's gate sends it (tests/test_native_gate_drop.py's layout)."""
    game = 20 + tick / 30
    real = 5 + slot * 0.25 + tick / 30
    fields = ['NGSTATE', '4', token, str(slot), str(tick), struct.pack('>d', game).hex(), struct.pack('>d', real).hex(),
              'b' * 64, str(clients), str(lookahead), '']
    return '|'.join(fields).encode('ascii')


class RecipeTests(unittest.TestCase):
    def test_the_settings_come_from_the_window_the_sets_and_the_defaults(self):
        settings = relays.recipe_settings(recipe(players=3, open_slots=[3], window=(40, 72040)), 3, (3,))
        self.assertEqual((settings.players, settings.open_slots, settings.present), (3, (3,), [1, 2]))
        self.assertEqual(settings.ticks, 72040 + session.PLAY_TAIL_TICKS)
        self.assertEqual((settings.tick_hz, settings.lookahead), (30, 1))   # tools/dev/native_gate_defaults.lua
        chosen = relays.recipe_settings(recipe(sets=['native_gate_tick_hz = 60', 'native_gate_lookahead=2']), 2, ())
        self.assertEqual((chosen.tick_hz, chosen.lookahead), (60, 2))

    def test_recipes_the_relay_cannot_serve(self):
        bad = [(b'not json', 2, ()), (b'[]', 2, ()), (recipe(players=3), 2, ()), (recipe(open_slots=[2]), 2, ()),
               (recipe(window=(40, 1 << 24)), 2, ()), (recipe(window=(50, 50)), 2, ()),
               (recipe(sets=['native_gate_tick_hz=121']), 2, ()),
               (recipe(sets=['native_gate_lookahead=0']), 2, ()), (recipe(sets=['native_gate_wire_crypto=true']), 2, ()),
               (recipe(sets=['native_gate_peer_window=2']), 2, ()), (recipe(sets=[7]), 2, ()),
               (recipe().replace(b'x4ls-play-recipe', b'something-else'), 2, ())]
        for data, players, opened in bad:
            with self.assertRaises(relays.RecipeError, msg=data[:80]):
                relays.recipe_settings(data, players, opened)

    def test_the_command_is_serves(self):
        with tempfile.TemporaryDirectory() as folder:
            run = Path(folder)
            settings = relays.recipe_settings(recipe(players=3, open_slots=[3]), 3, (3,))
            command = relays.relay_command(settings, 47210, 'a' * 32, run, '0.0.0.0', ['203.0.113.10', '198.51.100.20'],
                                           run / 'allow.txt')
        text = ' '.join(command)
        self.assertEqual(command[1], str(session.RELAY))
        for part in ('--port 47210', '--clients 3', '--ticks 72041', '--relative-real', '--observe', '--keep-going',
                     '--lookahead 1', '--stall-drop-ms 15000', '--bind 0.0.0.0', '--allow-from 203.0.113.10,198.51.100.20',
                     '--allow-file', '--join --absent 3 --join-savers 1,2',
                     f'--join-max-pause {serve.join_pause_limit(0)}', '--join-catchup-limit 120'):
            self.assertIn(part, text)
        self.assertIn('--tick-hz 30', text)   # relay_command names every rate but 60
        self.assertNotIn('--join-observe', text)   # the early stop: never added on its own


class AdaptiveRecipeTests(unittest.TestCase):
    """The adaptive window on the master's relay (1 Dec): run when the host asks and the game can have it."""
    def test_a_host_that_asks_gets_the_adaptive_relay(self):
        settings = relays.recipe_settings(recipe(), 2, (), adaptive=True)
        expected_kmax = session.adaptive_kmax(tick_dynamic=settings.tick_dynamic)
        expected_pilot = session.adaptive_pilot_max(tick_dynamic=settings.tick_dynamic)
        self.assertEqual((settings.adaptive, settings.lookahead, settings.tick_hz), (True, expected_kmax, 30))
        with tempfile.TemporaryDirectory() as folder:
            run = Path(folder)
            text = ' '.join(relays.relay_command(settings, 47210, 'a' * 32, run, '0.0.0.0', ['203.0.113.10'], run / 'allow.txt'))
        for part in (f'--lookahead {expected_kmax} --adaptive --adaptive-changes', '--adaptive-slack 1',
                     f'--adaptive-pilot-max {expected_pilot}', '--stall-drop-ms 15000', '--keep-going', '--observe'):
            self.assertIn(part, text)
        self.assertNotIn('--lookahead 1 ', text + ' ')

    def test_without_the_ask_or_with_fixed_window_stays_fixed(self):
        for data, players, opened, asked in ((recipe(), 2, (), False),
                                             (recipe(sets=['native_gate_lookahead=2']), 2, (), True)):
            settings = relays.recipe_settings(data, players, opened, adaptive=asked)
            self.assertFalse(settings.adaptive)
        # Drop-in games with adaptive=True now run protocol 5 adaptive with open_slots preserved!
        dropin = relays.recipe_settings(recipe(players=3, open_slots=[3]), 3, (3,), adaptive=True)
        self.assertTrue(dropin.adaptive)
        self.assertEqual(dropin.open_slots, (3,))
        mixed = recipe().replace(b'"mixed_platform": false', b'"mixed_platform": true')
        self.assertFalse(relays.recipe_settings(mixed, 2, (), adaptive=True).adaptive)
        # a recipe built adaptive runs it whether asked or not
        self.assertTrue(relays.recipe_settings(recipe(sets=["native_gate_lookahead='adaptive'"]), 2, ()).adaptive)


class SiteTests(unittest.TestCase):
    def test_the_site_nearest_to_the_slowest_player(self):
        from lockstep.master import sites
        self.assertEqual(sites.choose(['eu', 'us'], [{'eu': 30, 'us': 120}, {'eu': 160, 'us': 90}]), 'us')
        self.assertEqual(sites.choose(['eu', 'us'], [{'eu': 30, 'us': 30}]), 'eu')          # a tie: the first listed
        self.assertEqual(sites.choose(['eu', 'us'], [{'eu': 30}, {}]), 'eu')               # unmeasured players do not count
        self.assertIsNone(sites.choose(['eu'], [{}, {}]))
        self.assertIsNone(sites.choose(['eu', 'us'], [{'eu': 30}, {'us': 40}]))           # nobody reaches both
        self.assertEqual(sites.parse_site('EU-west=203.0.113.9'), ('eu-west', '203.0.113.9'))
        for bad in ('eu', 'eu=host.example', '=1.2.3.4', 'eu=1.2.3.400'):
            with self.assertRaises(ValueError):
                sites.parse_site(bad)
        for bad in ([], {'eu': 'x'}, {'eu': True}, {'EU!': 3}, {'eu': 99999}, {f'r{i}': 1 for i in range(9)}):
            with self.assertRaises(ValueError):
                sites.parse_pings(bad)


class RelayGameTests(MasterCase):
    def start_game(self, players=2, open_slots=(), present_ips=(PLAYER_IP,), **fields):
        game = self.host_game(players_max=players, open_slots=list(open_slots), **fields)
        self.assertEqual(self.upload(game, 'play-recipe.json', recipe(players=players, open_slots=open_slots)).status, 200)
        tickets = {}
        for ip in present_ips:
            joined = self.join(game, ip=ip).json
            tickets[joined['slot']] = joined['ticket']
            self.call('POST', f'/api/v1/games/{game["game_id"]}/ready', {'ticket': joined['ticket']}, ip=ip)
        answer = self.call('POST', f'/api/v1/games/{game["game_id"]}/start', {'secret': game['secret']}, ip=HOST_IP)
        self.assertEqual(answer.status, 200, answer.body)
        start = self.lobby(game, game['host_ticket'], ip=HOST_IP).json['start']
        return game, tickets, start

    def test_host_join_ready_start_and_the_relay_answers(self):
        game, tickets, start = self.start_game()
        self.assertEqual(start['mode'], 'relay')
        relay = start['relay']
        self.assertEqual(relay['host'], '127.0.0.1')
        self.assertNotIn('adaptive', relay)   # a host that did not ask (an older release) gets the fixed window
        self.assertTrue(self.relay_ports[0] <= relay['port'] <= self.relay_ports[1])
        self.assertEqual(self.call('GET', '/api/v1/health').json['relays'], 1)
        running = self.master.games[game['game_id']].relay
        self.assertEqual(running.allowed, {HOST_IP, PLAYER_IP})
        relay_output = (running.run_dir / 'relay.log').read_text()
        self.assertIn('NATIVE_GATE RELAY READY', relay_output)
        clients = [udp_socket(), udp_socket()]
        try:
            for slot, client in enumerate(clients, start=1):
                client.sendto(state_report(relay['token'], slot, 0, 2), ('127.0.0.1', relay['port']))
            for client in clients:
                answer, source = client.recvfrom(4096)
                self.assertEqual(source[1], relay['port'])
                self.assertTrue(answer.startswith(b'NG'), answer[:40])
                self.assertIn(relay['token'].encode(), answer)
        finally:
            for client in clients:
                client.close()

    def test_an_adaptive_game_says_so_in_its_start_and_runs_protocol_5(self):
        game, tickets, start = self.start_game(adaptive=True)
        self.assertIs(start['relay'].get('adaptive'), True)
        running = self.master.games[game['game_id']].relay
        self.assertTrue(running.settings.adaptive)
        self.assertIn('--adaptive', relays.relay_command(running.settings, 1, 'a' * 32, running.run_dir, '127.0.0.1', [], 'x'))

    def test_a_drop_in_game_of_a_host_that_asks_runs_protocol_5_adaptive_with_join(self):
        game, tickets, start = self.start_game(players=2, open_slots=(2,), present_ips=(), adaptive=True, pings={'local': 150})
        relay = start['relay']
        self.assertIs(relay.get('adaptive'), True)                # protocol 5 adaptive window + hot-join!
        running = self.master.games[game['game_id']].relay
        text = ' '.join(relays.relay_command(running.settings, 1, 'a' * 32, running.run_dir, '127.0.0.1', [], 'x'))
        self.assertIn('--adaptive', text)
        self.assertIn('--join', text)

    def test_the_relay_site_is_listed_measured_and_named_in_the_start(self):
        health = self.call('GET', '/api/v1/health').json
        self.assertEqual([site['region'] for site in health['relay_sites']], ['local'])
        game = self.host_game(players_max=2, pings={'local': 41})
        self.assertEqual(self.master.games[game['game_id']].players[1].pings, {'local': 41.0})
        joined = self.join(game).json
        bad = self.call('POST', f'/api/v1/games/{game["game_id"]}/ready', {'ticket': joined['ticket'], 'pings': {'local': -1}},
                        ip=PLAYER_IP)
        self.assertEqual(bad.status, 400)
        self.assertEqual(self.call('POST', f'/api/v1/games/{game["game_id"]}/ready',
                                   {'ticket': joined['ticket'], 'pings': {'local': 120, 'far-away': 30}}, ip=PLAYER_IP).status, 200)
        self.assertEqual(self.master.choose_site(self.master.games[game['game_id']]), ('local', None))

    def test_a_new_address_of_a_player_is_added_to_the_allow_file(self):
        game, tickets, start = self.start_game()
        self.lobby(game, tickets[2], ip='192.0.2.77')
        running = self.master.games[game['game_id']].relay
        self.assertIn('192.0.2.77', running.allow_file.read_text(encoding='ascii').split())

    def test_the_hosts_delete_waits_while_the_others_save_after_the_host_left(self):
        """Relay mode (7 Dec playtest): the host quit, its launcher deleted the game, and the master stopped the relay the
        others still played on. Now a relay whose status says host_left (--end-with-host) is stopped once it is done."""
        game, tickets, start = self.start_game(adaptive=True)
        running = self.master.games[game['game_id']].relay
        # A file of the test's own for the master to read: the relay really runs, and writes its first status only behind its
        # READY, on a busy machine over the text below.
        status = running.status_file = running.run_dir / 'status-of-this-test.json'
        self.assertIn('--end-with-host', ' '.join(relays.relay_command(running.settings, 1, 'a' * 32, running.run_dir,
                                                                        '127.0.0.1', [], 'x')))
        for text, serving in (('{"tick": 9, "failure": null, "done": false, "host_left": {"tick": 9, "seconds": 120}}', True),
                              ('{"tick": 9, "failure": "host_left_tick_9", "done": false, "host_left": {"tick": 9}}', False),
                              ('{"tick": 9, "failure": null, "done": false}', False), ('not json', False)):
            path = Path(self.data) / 'status-probe.json'
            path.write_text(text)
            self.assertEqual(relays.serves_after_host(path), serving, text)
        stopped = []
        keep = self.master.stop_relay
        self.master.stop_relay = lambda game_id, relay: stopped.append(game_id)
        # The game's folder holds the relay's status: deleted only after that relay stopped. (On Linux a running relay's
        # folder went at once, and the wait read no status and stopped the relay at its first look.)
        folder = self.master.games_dir / game['game_id']
        deleted = []
        keep_delete = self.master.delete_later
        self.master.delete_later = lambda path: (deleted.append((Path(path), list(stopped))), keep_delete(path))
        try:
            status.write_text('{"tick": 9, "failure": null, "done": false, "host_left": {"tick": 9, "seconds": 120}}')
            self.assertEqual(self.call('DELETE', f'/api/v1/games/{game["game_id"]}', {'secret': game['secret']}, ip=HOST_IP).status, 200)
            time.sleep(0.3)
            self.assertEqual(stopped, [])                            # the others still save
            self.assertEqual([path for path, _ in deleted if path == folder], [])
            self.assertTrue(status.is_file())
            self.assertTrue(any('the host left, its relay serves the others' in line for line in self.logs), self.logs)
            status.write_text('{"tick": 99, "failure": "host_left_tick_9", "done": false, "host_left": {"tick": 9}}')
            deadline = time.monotonic() + 5
            while time.monotonic() < deadline and not any(path == folder for path, _ in deleted):
                time.sleep(0.1)
            self.assertEqual(stopped, [game['game_id']])
            self.assertEqual([seen for path, seen in deleted if path == folder], [[game['game_id']]])   # after the stop
        finally:
            self.master.stop_relay = keep
            self.master.delete_later = keep_delete
            keep(game['game_id'], running)

    def test_the_relay_ending_ends_the_game_and_frees_its_port(self):
        game, tickets, start = self.start_game()
        running = self.master.games[game['game_id']].relay
        running.process.kill()
        deadline = time.monotonic() + 10   # the line is the last thing of the end: the port is free before it
        while time.monotonic() < deadline and not any('over (the relay ended' in line for line in self.logs):
            time.sleep(0.2)
        self.assertEqual(self.master.pool.running(), 0)
        self.assertEqual(self.lobby(game, tickets[2], ip=PLAYER_IP).json['state'], 'ended')
        self.assertTrue(any('over (the relay ended' in line for line in self.logs), self.logs)
        self.assertFalse((self.data / 'games' / game['game_id']).exists())

    def test_drop_in_join_files_from_the_saver_to_the_joiner(self):
        original = hotjoin.join_tools
        hotjoin.join_tools = lambda: FakeJoin
        self.addCleanup(setattr, hotjoin, 'join_tools', original)
        game, tickets, start = self.start_game(players=2, open_slots=(2,), present_ips=())
        relay = start['relay']
        running = self.master.games[game['game_id']].relay
        self.assertIn('--absent 2', ' '.join(relays.relay_command(running.settings, 1, 'a' * 32, running.run_dir, '127.0.0.1',
                                                                  [HOST_IP], running.allow_file)))
        late = self.join(game, ip=OTHER_IP).json   # an open slot of the running game
        self.assertEqual(late['slot'], 2)
        self.assertIn(OTHER_IP, running.allowed)
        save = b'the join save'
        package = f'save={sha256(save)}=900'.encode()
        self.assertError(self.upload(game, 'j900.x4join', package, auth=game['host_ticket']), 409, 'not_asked')
        # The relay's log is a stand-in from here: the line the relay writes when the saver (slot 1) saved tick 900.
        stand_in = running.run_dir / 'stand-in-relay.log'
        running.dropin.relay_log = serve.RelayLog(stand_in)
        stand_in.write_text(f'NATIVE_GATE JOIN slot=2 saved slot=1 tick=900 bytes={len(save)} package={sha256(package)} '
                            f'portable={"f" * 32}\nNATIVE_GATE JOIN slot=2 ready saver=1 package={sha256(package)}\n')
        deadline = time.monotonic() + 10
        host_view = {}
        while time.monotonic() < deadline and 'send_join' not in host_view:
            host_view = self.lobby(game, game['host_ticket'], ip=HOST_IP).json
            time.sleep(0.2)
        self.assertEqual(host_view['send_join'], [{'tick': 900, 'slot': 2}])
        self.assertNotIn('send_join', self.lobby(game, late['ticket'], ip=OTHER_IP).json)
        self.assertError(self.upload(game, 'j900.x4join', package, auth=late['ticket'], ip=OTHER_IP), 403, 'forbidden')
        self.assertError(self.upload(game, 'j900.x4join', b'other', auth=game['host_ticket']), 400, 'bad_sha256')
        self.assertEqual(self.upload(game, 'j900.x4join', package, auth=game['host_ticket']).status, 200)
        self.assertEqual(self.upload(game, 'j900.xml.gz', save, auth=game['host_ticket']).status, 200)
        self.wait_served(game)   # the upload is answered at once; the files are checked on a thread of their own
        self.assertNotIn('send_join', self.lobby(game, game['host_ticket'], ip=HOST_IP).json)
        downloaded = self.call('GET', f'/api/v1/games/{game["game_id"]}/files/j900.xml.gz',
                               headers={'X-X4MP-Auth': late['ticket']}, ip=OTHER_IP)
        self.assertEqual((downloaded.status, downloaded.body), (200, save))
        with tempfile.TemporaryDirectory() as folder:   # the hot joiner's own way: the join file service on the relay port
            target = Path(folder) / 'j900.x4join'
            digest = joinfiles.fetch('127.0.0.1', relay['port'], relay['token'], 2, 'j900.x4join', target,
                                     expect_sha=sha256(package), retries=1, offer_wait_s=5)
            self.assertEqual(digest, sha256(package))
            self.assertEqual(target.read_bytes(), package)
        self.call('DELETE', f'/api/v1/games/{game["game_id"]}', {'secret': game['secret']}, ip=HOST_IP)
        self.assertFalse((self.data / 'games' / game['game_id']).exists())
        self.assertEqual(self.master.budget.used, 0)

    def wait_served(self, game, seconds=10):
        """The join's files were checked and offered (the master's check thread), so its saver is asked no more."""
        service = self.master.games[game['game_id']].relay.dropin.service
        deadline = time.monotonic() + seconds
        while time.monotonic() < deadline:
            with service.lock:
                if any(name.endswith('.xml.gz') for name in service.offered):
                    return
            time.sleep(0.05)
        self.fail('the join files were not offered')

    def saved_join(self, game, tick, package, save):
        """A drop-in game whose relay (a stand-in log) announced that slot 1 saved a join of slot 2 at `tick`."""
        running = self.master.games[game['game_id']].relay
        stand_in = running.run_dir / 'stand-in-relay.log'
        running.dropin.relay_log = serve.RelayLog(stand_in)
        stand_in.write_text(f'NATIVE_GATE JOIN slot=2 saved slot=1 tick={tick} bytes={len(save)} package={sha256(package)} '
                            f'portable={"f" * 32}\nNATIVE_GATE JOIN slot=2 ready saver=1 package={sha256(package)}\n')
        deadline = time.monotonic() + 10
        while time.monotonic() < deadline:
            if 'send_join' in self.lobby(game, game['host_ticket'], ip=HOST_IP).json:
                return running
            time.sleep(0.2)
        self.fail('the saver was not asked for the join files')

    def test_a_compressed_package_is_unpacked_checked_and_offered_first(self):
        import gzip
        original = hotjoin.join_tools
        hotjoin.join_tools = lambda: FakeJoin
        self.addCleanup(setattr, hotjoin, 'join_tools', original)
        game, tickets, start = self.start_game(players=2, open_slots=(2,), present_ips=())
        relay = start['relay']
        late = self.join(game, ip=OTHER_IP).json
        save = b'the join save'
        package = f'save={sha256(save)}=900'.encode() + bytes(4096)   # a package is mostly zero bytes
        self.saved_join(game, 900, package, save)
        auth = game['host_ticket']
        self.assertError(self.upload(game, 'j900.x4join.gz', b'not gzip at all', auth=auth), 400, 'bad_gzip')
        self.assertError(self.upload(game, 'j900.x4join.gz', gzip.compress(b'another package'), auth=auth), 400, 'bad_sha256')
        packed = gzip.compress(package)
        self.assertLess(len(packed), len(package))
        self.assertEqual(self.upload(game, 'j900.x4join.gz', packed, auth=auth).status, 200)
        self.assertIn('send_join', self.lobby(game, auth, ip=HOST_IP).json)   # the save is still to come
        self.assertEqual(self.upload(game, 'j900.xml.gz', save, auth=auth).status, 200)
        self.wait_served(game)
        self.assertNotIn('send_join', self.lobby(game, auth, ip=HOST_IP).json)
        with tempfile.TemporaryDirectory() as folder:   # hotjoin.fetch_files' way: the compressed copy when offered
            target = Path(folder) / 'j900.x4join'
            how = joinfiles.fetch_package('127.0.0.1', relay['port'], relay['token'], late['slot'], target.name, target,
                                          sha256(package), offer_wait_s=5, log=lambda line: None)
            self.assertEqual(how, 'gz')
            self.assertEqual(target.read_bytes(), package)
        stored = self.master.games[game['game_id']].join_sizes
        self.assertEqual(stored['j900.x4join'].size, len(package))   # the unpacked package counts like an upload
        self.call('DELETE', f'/api/v1/games/{game["game_id"]}', {'secret': game['secret']}, ip=HOST_IP)
        self.assertEqual(self.master.budget.used, 0)

    def test_a_refused_join_leaves_nothing_behind_and_the_next_one_is_served(self):
        import gzip
        original = hotjoin.join_tools

        class Refuses(FakeJoin):
            @staticmethod
            def read_package(data):
                if b'=900' in data:
                    raise FakeJoin.JoinError('attk_shape')
                return FakeJoin.read_package(data)
        Refuses.JoinError = FakeJoin.JoinError
        hotjoin.join_tools = lambda: Refuses
        self.addCleanup(setattr, hotjoin, 'join_tools', original)
        game, tickets, start = self.start_game(players=2, open_slots=(2,), present_ips=())
        relay, late = start['relay'], self.join(game, ip=OTHER_IP).json
        own, auth, save = self.master.games[game['game_id']], game['host_ticket'], b'the join save'
        room = (self.master.budget.used, own.bytes_stored)
        for tick, taken in ((900, False), (950, True)):
            package = f'save={sha256(save)}={tick}'.encode() + bytes(4096)
            running = self.saved_join(game, tick, package, save)
            self.assertEqual(self.upload(game, f'j{tick}.x4join.gz', gzip.compress(package), auth=auth).status, 200)
            self.assertEqual(self.upload(game, f'j{tick}.xml.gz', save, auth=auth).status, 200)
            if taken:
                self.wait_served(game)
                self.assertEqual(sorted(own.join_sizes), ['j950.x4join', 'j950.x4join.gz', 'j950.xml.gz'])
                continue
            with tempfile.TemporaryDirectory() as folder, self.assertRaises(joinfiles.JoinRefused) as told:
                joinfiles.fetch('127.0.0.1', relay['port'], relay['token'], late['slot'], 'j900.xml.gz', Path(folder) / 'j900.xml.gz',
                                offer_wait_s=20)
            self.assertEqual(told.exception.why, 'attk_shape')
            deadline = time.monotonic() + 10
            while time.monotonic() < deadline and (own.join_sizes or list((running.run_dir / 'join').iterdir())):
                time.sleep(0.05)
            self.assertEqual((own.join_sizes, list((running.run_dir / 'join').iterdir())), ({}, []))
            self.assertEqual((self.master.budget.used, own.bytes_stored), room)
        self.call('DELETE', f'/api/v1/games/{game["game_id"]}', {'secret': game['secret']}, ip=HOST_IP)
        self.assertEqual(self.master.budget.used, 0)

    def test_a_join_whose_save_never_comes_leaves_nothing_behind(self):
        import gzip
        original, wait = hotjoin.join_tools, serve.FILES_QUIET_S
        hotjoin.join_tools = lambda: FakeJoin
        self.addCleanup(setattr, hotjoin, 'join_tools', original)
        self.addCleanup(setattr, serve, 'FILES_QUIET_S', wait)
        game, tickets, start = self.start_game(players=2, open_slots=(2,), present_ips=())
        relay, late = start['relay'], self.join(game, ip=OTHER_IP).json
        own, save = self.master.games[game['game_id']], b'the join save'
        room = (self.master.budget.used, own.bytes_stored)
        package = f'save={sha256(save)}=900'.encode() + bytes(4096)
        running = self.saved_join(game, 900, package, save)
        self.assertEqual(self.upload(game, 'j900.x4join.gz', gzip.compress(package), auth=game['host_ticket']).status, 200)
        self.assertEqual(sorted(own.join_sizes), ['j900.x4join', 'j900.x4join.gz'])
        serve.FILES_QUIET_S = 1
        with tempfile.TemporaryDirectory() as folder, self.assertRaises(joinfiles.JoinRefused) as told:
            joinfiles.fetch('127.0.0.1', relay['port'], relay['token'], late['slot'], 'j900.xml.gz', Path(folder) / 'j900.xml.gz',
                            offer_wait_s=30)
        self.assertEqual(told.exception.why, 'no_files')
        deadline = time.monotonic() + 10
        while time.monotonic() < deadline and (own.join_sizes or list((running.run_dir / 'join').iterdir())):
            time.sleep(0.05)
        self.assertEqual((own.join_sizes, list((running.run_dir / 'join').iterdir())), ({}, []))
        self.assertEqual((self.master.budget.used, own.bytes_stored), room)
        self.assertNotIn('send_join', self.lobby(game, game['host_ticket'], ip=HOST_IP).json)
        self.assertError(self.upload(game, 'j900.xml.gz', save, auth=game['host_ticket']), 409, 'not_asked')

    def test_a_drop_in_slot_whose_join_never_ran_is_free_again(self):
        game, tickets, start = self.start_game(players=3, open_slots=(3,), present_ips=(PLAYER_IP,))
        first = self.join(game, ip=OTHER_IP).json
        self.assertEqual(first['slot'], 3)
        self.call('POST', f'/api/v1/games/{game["game_id"]}/leave', {'ticket': first['ticket']}, ip=OTHER_IP)
        second = self.join(game, ip='192.0.2.50').json   # nobody played slot 3: the next player gets it
        self.assertEqual(second.get('slot'), 3, second)
        running = self.master.games[game['game_id']].relay
        stand_in = running.run_dir / 'stand-in-relay.log'
        running.dropin.relay_log = serve.RelayLog(stand_in)
        stand_in.write_text('NATIVE_GATE JOIN slot=3 requested\n')
        deadline = time.monotonic() + 10
        while time.monotonic() < deadline and not running.dropin.played(3):
            time.sleep(0.2)
        self.assertTrue(running.dropin.played(3))
        self.call('POST', f'/api/v1/games/{game["game_id"]}/leave', {'ticket': second['ticket']}, ip='192.0.2.50')
        self.assertError(self.join(game, ip='192.0.2.51'), 409, 'full')   # the relay took slot 3: it is gone

    def test_a_cancelled_drop_in_join_gives_its_slot_back_once_the_relay_says_failed(self):
        # bug-join-12, 15 Dec (issue #10's loopback finding): a joiner that cancels and leaves while the relay holds its
        # join lost the seat for good (gone_slots), or, leaving before the master read the relay's row, its slot went
        # to the next joiner while the relay still said busy. Now: held while the relay holds it, free once it failed.
        game, tickets, start = self.start_game(players=3, open_slots=(3,), present_ips=(PLAYER_IP,))
        running = self.master.games[game['game_id']].relay
        stand_in = running.run_dir / 'stand-in-relay.log'
        stand_in.write_text('')
        running.dropin.relay_log = serve.RelayLog(stand_in)
        first = self.join(game, ip=OTHER_IP).json
        self.assertEqual(first['slot'], 3)
        with stand_in.open('a') as f:
            f.write('NATIVE_GATE JOIN slot=3 queued\n')
        self.call('POST', f'/api/v1/games/{game["game_id"]}/leave', {'ticket': first['ticket']}, ip=OTHER_IP)
        self.assertError(self.join(game, ip='192.0.2.50'), 409, 'full')   # the relay holds slot 3: not given out
        with stand_in.open('a') as f:
            f.write('NATIVE_GATE JOIN slot=3 failed\n')
        deadline, answer = time.monotonic() + 10, None
        while time.monotonic() < deadline:
            answer = self.join(game, ip='192.0.2.51')
            if answer.status == 200:
                break
            time.sleep(0.3)
        self.assertEqual(answer.status, 200, answer.body)
        self.assertEqual(answer.json['slot'], 3)                          # the failed attempt's seat is back

    def test_a_drop_in_player_who_joined_and_left_keeps_the_seat_gone(self):
        game, tickets, start = self.start_game(players=3, open_slots=(3,), present_ips=(PLAYER_IP,))
        running = self.master.games[game['game_id']].relay
        stand_in = running.run_dir / 'stand-in-relay.log'
        stand_in.write_text('')
        running.dropin.relay_log = serve.RelayLog(stand_in)
        first = self.join(game, ip=OTHER_IP).json
        with stand_in.open('a') as f:
            f.write('NATIVE_GATE JOIN slot=3 queued\nNATIVE_GATE JOIN slot=3 joined\n')
        self.call('POST', f'/api/v1/games/{game["game_id"]}/leave', {'ticket': first['ticket']}, ip=OTHER_IP)
        time.sleep(1.5)   # a few sweeps
        self.assertError(self.join(game, ip='192.0.2.50'), 409, 'full')   # a played slot is never given out again

    def test_the_hosts_resync_reaches_the_relay_of_a_game_with_drop_in_slots(self):
        """10 Dec: a game with drop-in slots runs the join relay (protocol 4, JoinBarrier), which refused the host's
        'resync W' ('CONTROL refused'): the host's Resync did nothing for anyone. The relay now takes the word as protocol
        5's does (every NGSYNC carries it; '2' ends the session once the players left)."""
        game, tickets, start = self.start_game(players=3, open_slots=(3,), present_ips=(PLAYER_IP,))
        running = self.master.games[game['game_id']].relay
        for info in ('1', '2:-:-:-'):
            answer = self.call('POST', f'/api/v1/games/{game["game_id"]}/resync', {'secret': game['secret'], 'info': info},
                               ip=HOST_IP)
            self.assertEqual(answer.status, 200, answer.body)
            deadline = time.monotonic() + 10
            log = running.run_dir / 'relay.log'
            while time.monotonic() < deadline and f'CONTROL resync word={info}' not in log.read_text():
                time.sleep(0.2)
            text = log.read_text()
            self.assertIn(f'NATIVE_GATE RELAY CONTROL resync word={info}', text)
            self.assertNotIn('CONTROL refused', text)


class RelayPoolTests(MasterCase):
    limits = MasterLimits(relays_max=1)

    def test_the_pool_has_a_cap(self):
        first = self.host_game(ip=HOST_IP)
        second = self.host_game(ip=OTHER_IP)
        for game, ip in ((first, PLAYER_IP), (second, '192.0.2.40')):
            self.upload(game, 'play-recipe.json', recipe(), ip=ip)
            joined = self.join(game, ip=ip).json
            self.call('POST', f'/api/v1/games/{game["game_id"]}/ready', {'ticket': joined['ticket']}, ip=ip)
        self.assertEqual(self.call('POST', f'/api/v1/games/{first["game_id"]}/start', {'secret': first['secret']}).status, 200)
        answer = self.call('POST', f'/api/v1/games/{second["game_id"]}/start', {'secret': second['secret']})
        self.assertError(answer, 503, 'relays_full')

    def test_a_start_that_breaks_off_can_be_pressed_again(self):
        # the launcher's parts say no with SystemExit, which is no Exception; the free slot has a listener and a folder of
        # its own, and there is room for one relay only: nothing of the first press may be left
        said_no = SystemExit('one line only')
        for broken, error, status, code in (('recipe_settings', said_no, 500, 'internal'),
                                            ('relay_command', said_no, 500, 'internal'),
                                            ('RelayGame.wait_ready', relays.RelayError('no answer'), 503, 'relay_failed')):
            with self.subTest(broken=broken):
                game = self.host_game(ip=HOST_IP, players_max=3, open_slots=[3])
                self.upload(game, 'play-recipe.json', recipe(players=3, open_slots=[3]))
                joined = self.join(game).json
                self.call('POST', f'/api/v1/games/{game["game_id"]}/ready', {'ticket': joined['ticket']}, ip=PLAYER_IP)

                def start():
                    return self.call('POST', f'/api/v1/games/{game["game_id"]}/start', {'secret': game['secret']})
                with mock.patch('lockstep.master.relays.' + broken, side_effect=error):
                    self.assertError(start(), status, code)
                for port in range(self.relay_ports[0], self.relay_ports[1] + 1):
                    with socket.socket() as free:   # OSError: the first press left its listener there
                        free.bind(('127.0.0.1', port))
                again = start()
                self.assertEqual(again.status, 200, again.body)
                self.call('DELETE', f'/api/v1/games/{game["game_id"]}', {'secret': game['secret']})


class IdleRelayTests(MasterCase):
    limits = MasterLimits(idle_end=2)

    def test_a_relay_without_a_step_ends_its_game(self):
        game = self.host_game()
        self.upload(game, 'play-recipe.json', recipe())
        joined = self.join(game).json
        self.call('POST', f'/api/v1/games/{game["game_id"]}/ready', {'ticket': joined['ticket']}, ip=PLAYER_IP)
        self.call('POST', f'/api/v1/games/{game["game_id"]}/start', {'secret': game['secret']})
        deadline = time.monotonic() + 15   # as above: the line comes last
        while time.monotonic() < deadline and not any('over (no step for 2 s)' in line for line in self.logs):
            time.sleep(0.3)
        self.assertEqual(self.master.pool.running(), 0)
        self.assertTrue(any('over (no step for 2 s)' in line for line in self.logs), self.logs)


if __name__ == '__main__':
    unittest.main()
