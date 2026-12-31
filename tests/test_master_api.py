"""The master's HTTP API v1 (docs/NETPLAY.md): every endpoint, its answers and its errors, against a real server on
127.0.0.1 (tests/master_support.py). The public IPs of the players are simulated with the X-Test-Client-IP hook."""
import contextlib
import hashlib
import io
import math
import os
import socket
import tempfile
import threading
import time
import unittest
import unittest.mock
from pathlib import Path

from master_support import (HOST_IP, OTHER_IP, PLAYER_IP, RELEASE, MasterCase, MasterLimits)
from lockstep.master import games


class HealthAndListTests(MasterCase):
    def test_health(self):
        answer = self.call('GET', '/api/v1/health')
        self.assertEqual(answer.status, 200)
        payload = answer.json
        self.assertTrue(payload['ok'])
        self.assertEqual((payload['version'], payload['games'], payload['relays']), (1, 0, 0))
        self.assertIsInstance(payload['uptime_s'], int)
        self.assertEqual(payload['echo_port'], self.master.echo_port)
        self.assertEqual(payload['file_caps'], {'session-save.xml.gz': 512 << 20, 'session.json': 1 << 20,
                                                'play-recipe.json': 1 << 20})
        self.assertEqual(payload['game_bytes_max'], 4 << 30)
        self.assertEqual((payload['lane_bytes'], payload['sector_bytes']), (1, 1))   # its relays carry a game's shared sectors
        with unittest.mock.patch.dict(os.environ, {'X4LS_BULK_LANE': '0'}):
            self.assertFalse({'lane_bytes', 'sector_bytes'} & set(self.call('GET', '/api/v1/health').json))
        self.assertEqual(answer.headers['Content-Type'], 'application/json; charset=utf-8')
        self.assertEqual(answer.headers['Cache-Control'], 'no-store')

    def test_the_list_has_public_games_only_newest_first_with_compatibility(self):
        first = self.host_game(name='First', ip='203.0.113.1')
        self.host_game(name='Hidden', public=False, ip='203.0.113.2')
        time.sleep(0.05)   # the list is ordered by the registration's wall time
        second = self.host_game(name='Second', release='ffffffffffff-111111111111', ip='203.0.113.3')
        listed = self.call('GET', f'/api/v1/games?release={RELEASE}').json['games']
        self.assertEqual([game['game_id'] for game in listed], [second['game_id'], first['game_id']])
        self.assertEqual([game['compatible'] for game in listed], [False, True])
        row = listed[1]
        self.assertEqual(set(row), {'game_id', 'name', 'release', 'compatible', 'players', 'players_max', 'state', 'mode',
                                    'open_slots_free', 'age_s'})
        self.assertEqual((row['players'], row['players_max'], row['state'], row['mode'], row['open_slots_free']),
                         (1, 2, 'lobby', None, 1))
        self.assertNotIn('secret', str(listed))
        self.assertNotIn(first['code'], str(listed))

    def test_a_games_start_is_in_the_list(self):
        self.host_game(name='Cadets', gamestart='x4ep1_gamestart_terran1', ip='203.0.113.1')
        listed = self.call('GET', f'/api/v1/games?release={RELEASE}').json['games']
        self.assertEqual((listed[0]['name'], listed[0]['gamestart']), ('Cadets', 'x4ep1_gamestart_terran1'))
        self.assertTrue(any('start x4ep1_gamestart_terran1' in line for line in self.logs))
        for number, bad in enumerate(('Terran Cadet', 'x' * 65, 7, '../x')):
            body = {'name': 'Game', 'public': True, 'release': RELEASE, 'players_max': 2, 'session_sha256': 'c' * 64,
                    'gamestart': bad}
            self.assertError(self.call('POST', '/api/v1/games', body, ip=f'192.0.2.{100 + number}'), 400, 'bad_request')

    def test_a_bad_release_in_the_list_query(self):
        self.assertError(self.call('GET', '/api/v1/games?release=%3Cscript%3E'), 400, 'bad_request')

    def test_unknown_paths_and_wrong_methods(self):
        self.assertError(self.call('GET', '/api/v2/health'), 404, 'not_found')
        self.assertError(self.call('POST', '/api/v1/health', {}), 400, 'bad_method')
        self.assertError(self.call('GET', '/api/v1/games/0123456789abcdef/join'), 400, 'bad_method')


class CreateTests(MasterCase):
    def test_a_new_game(self):
        game = self.host_game(players_max=4, open_slots=[3, 4])
        self.assertRegex(game['game_id'], r'^[0-9a-f]{16}$')
        self.assertRegex(game['code'], r'^[2-9A-HJ-NP-Z]{4}-[2-9A-HJ-NP-Z]{4}$')
        self.assertRegex(game['secret'], r'^[0-9a-f]{32}$')
        self.assertRegex(game['host_ticket'], r'^[0-9a-f]{32}$')
        self.assertNotEqual(game['secret'], game['host_ticket'])
        self.assertEqual(game['slot'], 1)
        joined = '\n'.join(self.logs)
        self.assertNotIn(game['secret'], joined)
        self.assertNotIn(game['host_ticket'], joined)
        self.assertNotIn(game['code'], joined)

    def test_every_field_is_checked(self):
        good = {'name': 'Game', 'public': True, 'release': RELEASE, 'players_max': 2, 'session_sha256': 'c' * 64,
                'open_slots': [], 'want': 'auto', 'direct': None, 'lan': None}
        bad = [('name', ''), ('name', 'x' * 41), ('name', 'tab\there'), ('name', 7), ('public', 'yes'), ('release', ''),
               ('release', 'Has Spaces'), ('players_max', 1), ('players_max', 9), ('players_max', True),
               ('session_sha256', 'C' * 64), ('open_slots', [1]), ('open_slots', [3]), ('open_slots', [2, 2]),
               ('want', 'peer'), ('direct', {'udp_port': 80, 'tcp_port': 47001}), ('direct', {'udp_port': 47000}),
               ('lan', {'candidates': ['127.0.0.1'], 'udp_port': 47000, 'tcp_port': 47001}),
               ('lan', {'candidates': [], 'udp_port': 47000, 'tcp_port': 47001}),
               ('lan', {'candidates': ['10.0.0.300'], 'udp_port': 47000, 'tcp_port': 47001})]
        bad.append(('want', 'direct'))   # without direct ports
        for number, (key, value) in enumerate(bad):
            body = dict(good, **{key: value})
            ip = f'192.0.2.{number + 1}'   # new games are rate limited per IP, failed ones too
            self.assertError(self.call('POST', '/api/v1/games', body, ip=ip), 400, 'bad_request')

    def test_bodies_that_are_not_json_objects(self):
        headers = {'Content-Type': 'application/json'}
        self.assertError(self.call('POST', '/api/v1/games', raw=b'{nope', headers=headers), 400, 'bad_json')
        self.assertError(self.call('POST', '/api/v1/games', raw=b'[1, 2]', headers=headers), 400, 'bad_json')
        self.assertError(self.call('POST', '/api/v1/games', raw=b'[' * 30000 + b']' * 30000, headers=headers), 400,
                         'bad_json')

    def test_a_request_over_64_kib(self):
        body = {'name': 'x', 'padding': 'p' * (65 << 10)}
        self.assertError(self.call('POST', '/api/v1/games', body), 413, 'too_large')


class CapTests(MasterCase):
    limits = MasterLimits(games_max=3, games_per_ip=2)

    def test_games_per_ip_and_games_in_all(self):
        self.host_game(ip='203.0.113.1')
        self.host_game(ip='203.0.113.1')
        body = {'name': 'Third', 'public': True, 'release': RELEASE, 'players_max': 2, 'session_sha256': 'c' * 64}
        self.assertError(self.call('POST', '/api/v1/games', body, ip='203.0.113.1'), 429, 'too_many_games')
        self.host_game(ip='203.0.113.2')
        answer = self.call('POST', '/api/v1/games', body, ip='203.0.113.3')
        self.assertError(answer, 503, 'server_full')
        self.assertIn('Retry-After', answer.headers)


class RateTests(MasterCase):
    limits = MasterLimits(requests_per_s=0.001, requests_burst=3)

    def test_requests_per_ip_are_rate_limited(self):
        for _ in range(3):
            self.assertEqual(self.call('GET', '/api/v1/health', ip=OTHER_IP).status, 200)
        self.assertError(self.call('GET', '/api/v1/health', ip=OTHER_IP), 429, 'rate_limited')
        self.assertEqual(self.call('GET', '/api/v1/health', ip=PLAYER_IP).status, 200)   # another address


class OneAddressTests(MasterCase):
    """Eight players behind one address (a house, a provider's shared address): when the host's save is ready every joiner
    asks for all of its files and tells its steps in the same second. A small bucket stands for the server's 60: it is
    empty long before they are through. Nobody may lose the game over it (24 Dec: five of eight launchers left)."""
    limits = MasterLimits(requests_per_s=20, requests_burst=10)

    def test_eight_players_get_their_files_and_are_ready(self):
        from lockstep.launcher import masterclient
        files = {'session.json': b'{}', 'play-recipe.json': b'{"a": 1}', 'session-save.xml.gz': b'save' * 9000}
        clients = [masterclient.MasterClient(f'http://127.0.0.1:{self.port}', timeout=10) for _ in range(8)]
        folder = Path(self.enterContext(tempfile.TemporaryDirectory()))
        game = clients[0].create_game('Eight', True, RELEASE, 8, 'c' * 64, open_slots=(), want='auto')
        tickets = [client.join(game['game_id'], RELEASE)['ticket'] for client in clients[1:]]
        for name, data in files.items():
            (folder / name).write_bytes(data)
            clients[0].upload(game['game_id'], game['secret'], name, folder / name)
        errors, together = [], threading.Barrier(len(tickets))

        def joiner(client, ticket, place):
            try:
                together.wait(30)
                for name, data in files.items():
                    client.step(game['game_id'], ticket, {'what': 'download', 'done': 0.5})
                    client.download(game['game_id'], ticket, name, folder / place / name,
                                    hashlib.sha256(data).hexdigest(), len(data))
                client.ready(game['game_id'], ticket)
            except Exception as error:   # noqa: BLE001 - told by the main thread
                errors.append(f'{place}: {error}')
        threads = [threading.Thread(target=joiner, args=(client, ticket, f'P{k}'))
                   for k, (client, ticket) in enumerate(zip(clients[1:], tickets), 2)]
        for thread in threads:
            thread.start()
        for thread in threads:
            thread.join(60)
        self.assertEqual(errors, [])
        rows = clients[0].lobby(game['game_id'], game['host_ticket'], wait=0)['players']
        self.assertEqual([p['ready'] for p in rows if not p['host']], [True] * 7)


class CodeLookupTests(MasterCase):
    limits = MasterLimits(codes_per_minute=4)

    def test_a_code_finds_public_and_private_games_however_it_is_typed(self):
        game = self.host_game(public=False)
        for typed in (game['code'], game['code'].lower(), game['code'].replace('-', '')):
            answer = self.call('GET', f'/api/v1/codes/{typed}', ip=PLAYER_IP)
            self.assertEqual(answer.status, 200, answer.body)
            self.assertEqual(answer.json['game_id'], game['game_id'])
            self.assertFalse(answer.json['public'])
        self.assertError(self.call('GET', '/api/v1/codes/NOPE', ip=PLAYER_IP), 400, 'bad_code')
        self.assertError(self.call('GET', '/api/v1/codes/rate', ip=PLAYER_IP), 429, 'rate_limited')

    def test_an_unknown_code(self):
        self.assertError(self.call('GET', '/api/v1/codes/2222-2222', ip=PLAYER_IP), 404, 'not_found')


class LanTests(MasterCase):
    def test_lan_candidates_only_for_askers_with_the_hosts_public_ip(self):
        lan = {'candidates': ['10.20.0.5', '192.168.1.5'], 'udp_port': 47000, 'tcp_port': 47001}
        game = self.host_game(lan=lan)
        same_site = self.call('GET', f'/api/v1/codes/{game["code"]}', ip=HOST_IP).json
        self.assertEqual(same_site['lan'], lan)
        elsewhere = self.call('GET', f'/api/v1/codes/{game["code"]}', ip=PLAYER_IP).json
        self.assertNotIn('lan', elsewhere)
        listed = self.call('GET', '/api/v1/games', ip=HOST_IP).json['games']
        self.assertNotIn('10.20.0.5', str(listed))


class JoinTests(MasterCase):
    def test_a_join_gets_a_ticket_a_slot_and_the_files(self):
        game = self.host_game(players_max=3)
        self.assertEqual(self.upload(game, 'session.json', b'{"x": 1}').status, 200)
        answer = self.join(game)
        self.assertEqual(answer.status, 200, answer.body)
        payload = answer.json
        self.assertRegex(payload['ticket'], r'^[0-9a-f]{32}$')
        self.assertEqual(payload['slot'], 2)
        self.assertEqual(payload['files']['session.json']['size'], 8)
        self.assertEqual(self.join(game, ip=OTHER_IP).json['slot'], 3)
        self.assertError(self.join(game, ip='192.0.2.99'), 409, 'full')

    def test_another_release_cannot_join(self):
        game = self.host_game()
        answer = self.call('POST', f'/api/v1/games/{game["game_id"]}/join', {'release': 'ffffffffffff-111111111111'})
        self.assertError(answer, 409, 'incompatible')
        self.assertError(self.call('POST', f'/api/v1/games/{game["game_id"]}/join', {}), 400, 'bad_request')

    def test_another_x4_build_cannot_join(self):
        # bug-join-12, 15 Dec: release-only admission gave 9.00 (611726) and hotfix (634655) players one game
        game = self.host_game(players_max=4, x4='x4-611726')
        url = f'/api/v1/games/{game["game_id"]}/join'
        answer = self.call('POST', url, {'release': RELEASE, 'x4': 'x4-634655'})
        self.assertError(answer, 409, 'incompatible')
        self.assertIn('same X4 build', answer.body.decode() if isinstance(answer.body, bytes) else str(answer.body))
        self.assertEqual(self.call('POST', url, {'release': RELEASE, 'x4': 'x4-611726'}).status, 200)
        # a joiner that says no build is refused too (the release check keeps older launchers out already)
        self.assertError(self.call('POST', url, {'release': RELEASE}, ip=OTHER_IP), 409, 'incompatible')
        # a host from before 15 Dec: no build to compare
        older = self.host_game(ip=OTHER_IP)
        self.assertEqual(self.call('POST', f'/api/v1/games/{older["game_id"]}/join',
                                   {'release': RELEASE, 'x4': 'x4-634655'}).status, 200)
        self.assertError(self.call('POST', '/api/v1/games', {'name': 'Bad', 'public': True, 'release': RELEASE,
                                   'players_max': 2, 'session_sha256': '0' * 64, 'x4': '611726'}), 400, 'bad_request')

    def test_a_private_game_needs_its_code(self):
        game = self.host_game(public=False)
        self.assertError(self.join(game), 403, 'forbidden')
        self.assertError(self.join(game, code='2222-2222'), 403, 'forbidden')
        self.assertEqual(self.join(game, code=game['code'].lower()).status, 200)

    def test_an_unknown_game(self):
        self.assertError(self.join({'game_id': '0123456789abcdef'}), 404, 'not_found')
        self.assertError(self.join({'game_id': 'not-an-id'}), 404, 'not_found')


class ContinuedGameTests(MasterCase):
    """A continued game (savedgames.py): slots by the key of each saved player's chat name, and a start without some."""

    def test_a_returning_player_joins_its_own_slot(self):
        lior = 'b' * 32
        game = self.host_game(players_max=3, slot_keys={'2': 'a' * 32, '3': lior})
        body = {'release': RELEASE, 'name_key': lior}
        answer = self.call('POST', f'/api/v1/games/{game["game_id"]}/join', body, ip=PLAYER_IP)
        self.assertEqual(answer.json['slot'], 3, answer.body)
        self.assertEqual(self.join(game, ip=OTHER_IP).json['slot'], 2)   # a newcomer: the free one
        bad = self.call('POST', '/api/v1/games', {'name': 'x', 'public': True, 'release': RELEASE, 'players_max': 2,
                                                  'session_sha256': 'a' * 64, 'slot_keys': {'2': 'Tobi'}}, ip=HOST_IP)
        self.assertError(bad, 400, 'bad_request')

    def test_a_new_player_of_a_saved_game_gets_a_new_place_first(self):
        """add-player (9 Dec): a save of 2 continued by 3. A player whose name is no saved player's gets the place no
        saved player's name holds, also when it joins before the returning player; then, with no such place left, the
        first free one as before."""
        saved_key = 'a' * 32
        game = self.host_game(players_max=3, slot_keys={'2': saved_key})
        self.assertEqual(self.join(game, ip=OTHER_IP).json['slot'], 3)            # the newcomer first: the new place
        body = {'release': RELEASE, 'name_key': saved_key}
        self.assertEqual(self.call('POST', f'/api/v1/games/{game["game_id"]}/join', body, ip=PLAYER_IP).json['slot'], 2)
        four = self.host_game(players_max=4, slot_keys={'2': saved_key})
        self.assertEqual([self.join(four, ip=ip).json['slot'] for ip in (OTHER_IP, PLAYER_IP)], [3, 4])
        third = self.call('POST', f'/api/v1/games/{four["game_id"]}/join', {'release': RELEASE, 'name_key': 'c' * 32}, ip=HOST_IP)
        self.assertEqual(third.json['slot'], 2)   # no new place left: the returning player's, as before (its launcher leaves)

    def test_a_start_without_a_saved_player(self):
        # Since 7 Dec (hostslot) the server's relay stands in too: a relay-mode start goes on to the relay (here: no recipe
        # was uploaded); before, a game without some of its players needed a direct start (409 stand_in).
        game = self.host_game(players_max=3)
        second = self.join(game).json
        self.call('POST', f'/api/v1/games/{game["game_id"]}/ready', {'ticket': second['ticket']}, ip=PLAYER_IP)
        start = f'/api/v1/games/{game["game_id"]}/start'
        self.assertError(self.call('POST', start, {'secret': game['secret']}, ip=HOST_IP), 409, 'not_ready')
        self.assertError(self.call('POST', start, {'secret': game['secret'], 'stand_in': [2]}, ip=HOST_IP), 400, 'bad_request')
        self.assertError(self.call('POST', start, {'secret': game['secret'], 'stand_in': [1]}, ip=HOST_IP), 400, 'bad_request')
        self.assertError(self.call('POST', start, {'secret': game['secret'], 'stand_in': [3]}, ip=HOST_IP), 409, 'no_recipe')
        self.assertEqual(self.master.games[game["game_id"]].stand_in, (3,))

    def test_a_game_continued_by_its_player_2(self):
        """hostslot (7 Dec): whoever continues a save hosts it as its own player. The host is slot 2, slot 1's saved
        player gets slot 1 back by its name key, a newcomer the next free one; the host's slot is never removed or stood in."""
        ana, lior = 'a' * 32, 'b' * 32
        created = self.call('POST', '/api/v1/games', {'name': 'g', 'public': True, 'release': RELEASE, 'players_max': 3,
                                                      'session_sha256': 'a' * 64, 'host_slot': 2,
                                                      'slot_keys': {'1': ana, '3': lior}}, ip=HOST_IP)
        game = created.json
        self.assertEqual((game['slot'], game['host_slot']), (2, 2), created.body)
        self.assertEqual([(p['slot'], p['host']) for p in self.lobby(game, game['host_ticket']).json['players']], [(2, True)])
        first = self.call('POST', f'/api/v1/games/{game["game_id"]}/join', {'release': RELEASE, 'name_key': ana}, ip=PLAYER_IP)
        self.assertEqual(first.json['slot'], 1, first.body)
        self.assertEqual(self.join(game, ip=OTHER_IP).json['slot'], 3)   # a newcomer: Lior's slot was the only one left
        path = f'/api/v1/games/{game["game_id"]}/kick'
        self.assertError(self.call('POST', path, {'secret': game['secret'], 'slot': 2}), 400, 'bad_request')   # the host
        self.assertEqual(self.call('POST', path, {'secret': game['secret'], 'slot': 1}).json, {'ok': True})     # player 1
        # the host's own slot is never stood in; slot 1 may be
        start = f'/api/v1/games/{game["game_id"]}/start'
        self.assertError(self.call('POST', start, {'secret': game['secret'], 'stand_in': [2]}, ip=HOST_IP), 400, 'bad_request')
        # wrong forms
        for body in ({'host_slot': 4}, {'host_slot': 0}, {'host_slot': 2, 'slot_keys': {'2': ana}},
                     {'host_slot': 1, 'slot_keys': {'1': ana}}, {'host_slot': 2, 'open_slots': [3]}):
            bad = self.call('POST', '/api/v1/games', dict({'name': 'x', 'public': True, 'release': RELEASE, 'players_max': 3,
                                                           'session_sha256': 'a' * 64}, **body), ip=OTHER_IP)
            self.assertError(bad, 400, 'bad_request')
        # an ordinary game's answer: slot 1, host_slot 1
        plain = self.host_game(players_max=2)
        self.assertEqual((plain['slot'], plain.get('host_slot')), (1, 1))


    def test_the_sweep_keeps_a_lobby_hosted_by_player_2(self):
        """The once-a-second sweep looked for the host in slot 1: a game hosted as slot 2 ended at once ('the host sent
        nothing for 90 s') while slot 1 was empty, and with slot 1 taken it followed that joiner instead of the host."""
        created = self.call('POST', '/api/v1/games', {'name': 'g', 'public': True, 'release': RELEASE, 'players_max': 3,
                                                      'session_sha256': 'a' * 64, 'host_slot': 2}, ip=HOST_IP).json
        self.master.sweep()
        self.assertEqual(self.master.games[created['game_id']].state, 'lobby')
        host = self.master.games[created['game_id']].players[2]
        host.seen -= self.master.limits.player_idle_s + 1               # the host itself goes silent: the game ends
        self.master.sweep()
        self.assertEqual(self.master.games[created['game_id']].state, 'ended')


class HostStartsAndSteps(MasterCase):
    """1 Dec: a host that says host_starts starts a full game itself; a joiner's step for the host's page."""

    def ready(self, game, ticket, ip=PLAYER_IP):
        return self.call('POST', f'/api/v1/games/{game["game_id"]}/ready', {'ticket': ticket}, ip=ip)

    def test_a_full_game_of_a_host_that_starts_it_waits_for_its_start(self):
        game = self.host_game(host_starts=True)
        from master_support import recipe
        self.upload(game, 'play-recipe.json', recipe())
        second = self.join(game).json
        self.ready(game, game['host_ticket'], ip=HOST_IP)
        self.ready(game, second['ticket'])
        time.sleep(0.5)
        self.assertEqual(self.lobby(game, game['host_ticket']).json['state'], 'lobby')   # full and ready: no start
        self.assertTrue(self.lobby(game, game['host_ticket']).json['host_starts'])
        answer = self.call('POST', f'/api/v1/games/{game["game_id"]}/start', {'secret': game['secret']}, ip=HOST_IP)
        self.assertEqual(answer.status, 200, answer.body)                               # the host's Start
        self.assertEqual(self.lobby(game, game['host_ticket']).json['state'], 'started')

    def test_an_older_host_still_gets_the_automatic_start(self):
        game = self.host_game()                                                         # no host_starts: as before
        from master_support import recipe
        self.upload(game, 'play-recipe.json', recipe())
        second = self.join(game).json
        self.ready(game, game['host_ticket'], ip=HOST_IP)                               # a host that said ready too
        self.ready(game, second['ticket'])
        end = time.time() + 10
        while time.time() < end and self.lobby(game, game['host_ticket']).json['state'] == 'lobby':
            time.sleep(0.1)
        self.assertEqual(self.lobby(game, game['host_ticket']).json['state'], 'started')
        self.assertFalse(self.lobby(game, game['host_ticket']).json['host_starts'])

    def test_a_joiners_step_reaches_the_hosts_lobby(self):
        game = self.host_game(players_max=3, host_starts=True)
        second = self.join(game).json
        step = f'/api/v1/games/{game["game_id"]}/step'
        body = {'ticket': second['ticket'], 'step': {'what': 'download', 'done': 0.45, 'bytes': [12 << 20, 25 << 20]}}
        self.assertEqual(self.call('POST', step, body, ip=PLAYER_IP).status, 200)
        rows = {row['slot']: row for row in self.lobby(game, game['host_ticket']).json['players']}
        self.assertEqual(rows[2]['step'], {'what': 'download', 'done': 0.45, 'bytes': [12 << 20, 25 << 20], 'age_s': 0})
        self.assertNotIn('step', rows[1])
        for bad in ({'what': 'dance'}, {'what': 'download', 'done': 2}, {'what': 'download', 'bytes': [5, 1]}, 'x'):
            self.assertError(self.call('POST', step, {'ticket': second['ticket'], 'step': bad}, ip=PLAYER_IP), 400, 'bad_request')
        self.assertError(self.call('POST', step, {'ticket': game['host_ticket'], 'step': {'what': 'ready'}}, ip=HOST_IP),
                         403, 'forbidden')
        # a joiner that leaves for X4's restart, and one whose join failed: shown in 'away' until the slot is taken
        third = self.join(game, ip=OTHER_IP).json
        leave = f'/api/v1/games/{game["game_id"]}/leave'
        self.call('POST', leave, {'ticket': second['ticket'], 'step': {'what': 'restart'}}, ip=PLAYER_IP)
        self.call('POST', leave, {'ticket': third['ticket'], 'step': {'what': 'error', 'why': 'Other DLCs' + chr(10) + 'than the host'}},
                  ip=OTHER_IP)
        away = self.lobby(game, game['host_ticket']).json['away']
        self.assertEqual([(row['slot'], row['step']['what']) for row in away], [(2, 'restart'), (3, 'error')])
        self.assertEqual(away[1]['step']['why'], 'Other DLCsthan the host')             # printable text only
        self.join(game)                                                                 # back after the restart: slot 2
        away = self.lobby(game, game['host_ticket']).json['away']
        self.assertEqual([row['slot'] for row in away], [3])


    def test_the_hosts_load_step_after_the_start(self):
        """loadui-1: once the game has started the host's step (its load) is taken and every player's answer has it."""
        game = self.host_game(host_starts=True)
        from master_support import recipe
        self.upload(game, 'play-recipe.json', recipe())
        second = self.join(game).json
        step = f'/api/v1/games/{game["game_id"]}/step'
        load = {'what': 'load', 'done': 0.25, 'why': 'lv1 read 12 30'}
        self.assertError(self.call('POST', step, {'ticket': game['host_ticket'], 'step': load}, ip=HOST_IP), 403, 'forbidden')
        self.ready(game, game['host_ticket'], ip=HOST_IP)
        self.ready(game, second['ticket'])
        self.assertEqual(self.call('POST', f'/api/v1/games/{game["game_id"]}/start', {'secret': game['secret']},
                                   ip=HOST_IP).status, 200)
        self.assertEqual(self.call('POST', step, {'ticket': game['host_ticket'], 'step': load}, ip=HOST_IP).status, 200)
        self.assertEqual(self.call('POST', step, {'ticket': second['ticket'], 'step': dict(load, why='lv1 build 3 30')},
                                   ip=PLAYER_IP).status, 200)
        answer = self.lobby(game, second['ticket']).json
        rows = {row['slot']: row for row in answer['players']}
        self.assertTrue(answer['load_steps'])
        self.assertEqual(rows[1]['step'], dict(load, age_s=0))
        self.assertEqual(rows[2]['step']['why'], 'lv1 build 3 30')


class LobbyTests(MasterCase):
    def test_the_lobby_answer_and_wrong_tickets(self):
        game = self.host_game()
        answer = self.lobby(game, game['host_ticket'])
        self.assertEqual(answer.status, 200)
        payload = answer.json
        self.assertEqual(payload['state'], 'lobby')
        self.assertEqual(payload['players'], [{'slot': 1, 'ready': False, 'host': True}])
        self.assertIsNone(payload['start'])
        self.assertIsInstance(payload['stamp'], int)
        self.assertError(self.lobby(game, 'f' * 32), 403, 'forbidden')
        self.assertError(self.lobby(game, 'short'), 403, 'forbidden')
        headers = {'X-X4MP-Auth': game['host_ticket']}
        by_header = self.call('GET', f'/api/v1/games/{game["game_id"]}/lobby?since=0&wait=0', headers=headers)
        self.assertEqual(by_header.status, 200)
        self.assertError(self.call('GET', f'/api/v1/games/{game["game_id"]}/lobby?ticket={game["host_ticket"]}&since=x'),
                         400, 'bad_request')

    def test_a_long_poll_wakes_up_when_a_player_joins(self):
        game = self.host_game()
        stamp = self.lobby(game, game['host_ticket']).json['stamp']
        result = {}

        def poll():
            started = time.monotonic()
            result['answer'] = self.lobby(game, game['host_ticket'], since=stamp, wait=20)
            result['seconds'] = time.monotonic() - started
        waiter = threading.Thread(target=poll)
        waiter.start()
        time.sleep(0.5)
        self.assertEqual(self.join(game).status, 200)
        waiter.join(10)
        self.assertLess(result['seconds'], 5)
        payload = result['answer'].json
        self.assertGreater(payload['stamp'], stamp)
        self.assertEqual([row['slot'] for row in payload['players']], [1, 2])

    def test_a_long_poll_without_news_returns_after_its_wait(self):
        game = self.host_game()
        stamp = self.lobby(game, game['host_ticket']).json['stamp']
        started = time.monotonic()
        payload = self.lobby(game, game['host_ticket'], since=stamp, wait=1).json
        self.assertGreaterEqual(time.monotonic() - started, 0.9)
        self.assertEqual(payload['stamp'], stamp)


class ReadyStartTests(MasterCase):
    def test_ready_then_start_in_relay_mode(self):
        # Slot 4 is open (joined while the game runs): the host starts once slots 1 to 3 are ready.
        game = self.host_game(players_max=4, open_slots=[4])
        from master_support import recipe
        self.assertEqual(self.upload(game, 'play-recipe.json', recipe(players=4, open_slots=[4])).status, 200)
        second = self.join(game).json
        third = self.join(game, ip=OTHER_IP).json
        start = f'/api/v1/games/{game["game_id"]}/start'
        ready = f'/api/v1/games/{game["game_id"]}/ready'
        self.assertError(self.call('POST', start, {'secret': 'f' * 32}), 403, 'forbidden')
        self.assertError(self.call('POST', start, {'secret': game['secret']}, ip=HOST_IP), 409, 'not_ready')
        self.assertError(self.call('POST', ready, {'ticket': 'f' * 32}), 403, 'forbidden')
        self.assertError(self.call('POST', ready, {'ticket': second['ticket'], 'ready': 'yes'}), 400, 'bad_request')
        self.assertEqual(self.call('POST', ready, {'ticket': second['ticket'], 'ready': True}, ip=PLAYER_IP).json, {'ok': True})
        self.assertError(self.call('POST', start, {'secret': game['secret']}, ip=HOST_IP), 409, 'not_ready')
        self.assertEqual(self.call('POST', ready, {'ticket': third['ticket']}, ip=OTHER_IP).status, 200)
        answer = self.call('POST', start, {'secret': game['secret']}, ip=HOST_IP)
        self.assertEqual(answer.status, 200, answer.body)
        self.assertEqual(answer.json['mode'], 'relay')
        self.assertError(self.call('POST', start, {'secret': game['secret']}, ip=HOST_IP), 409, 'state')
        payload = self.lobby(game, third['ticket'], ip=OTHER_IP).json
        self.assertEqual(payload['state'], 'started')
        self.assertEqual(payload['start']['mode'], 'relay')
        self.assertEqual(set(payload['start']['relay']), {'host', 'port', 'token', 'region', 'lane_bytes', 'sector_bytes'})   # master/sites.py
        self.assertIs(payload['start']['relay']['lane_bytes'], True)
        self.assertIs(payload['start']['relay']['sector_bytes'], True)
        self.assertRegex(payload['start']['relay']['token'], r'^[0-9a-f]{32}$')
        self.assertGreaterEqual(payload['start']['load_at'], time.time() + 25)   # 30 s after the last ready player
        self.assertNotIn('ip', str(payload['players']))
        self.assertEqual(self.join(game, ip='192.0.2.98').json['slot'], 4)   # the open slot, while the game runs
        self.assertError(self.join(game, ip='192.0.2.99'), 409, 'full')

    def test_a_started_game_without_open_slots_takes_nobody(self):
        game = self.host_game(want='relay')
        from master_support import recipe
        self.upload(game, 'play-recipe.json', recipe())
        second = self.join(game).json
        self.call('POST', f'/api/v1/games/{game["game_id"]}/leave', {'ticket': second['ticket']})
        third = self.join(game, ip=OTHER_IP).json
        self.assertEqual(third['slot'], 2)   # the slot a player left before the start is free again
        self.call('POST', f'/api/v1/games/{game["game_id"]}/ready', {'ticket': third['ticket']}, ip=OTHER_IP)
        answer = self.call('POST', f'/api/v1/games/{game["game_id"]}/start', {'secret': game['secret']}, ip=HOST_IP)
        self.assertEqual(answer.status, 200, answer.body)
        self.assertError(self.join(game, ip='192.0.2.99'), 409, 'started')

    def test_every_slot_ready_starts_the_game_without_the_click(self):
        game = self.host_game()
        from master_support import recipe
        self.upload(game, 'play-recipe.json', recipe())
        second = self.join(game).json
        ready = f'/api/v1/games/{game["game_id"]}/ready'
        self.call('POST', ready, {'ticket': game['host_ticket']}, ip=HOST_IP)
        self.call('POST', ready, {'ticket': second['ticket']}, ip=PLAYER_IP)
        deadline = time.monotonic() + 15
        state = None
        while time.monotonic() < deadline:
            state = self.lobby(game, second['ticket'], ip=PLAYER_IP).json['state']
            if state == 'started':
                break
            time.sleep(0.2)
        self.assertEqual(state, 'started')

    def test_relay_mode_without_a_recipe(self):
        game = self.host_game()
        second = self.join(game).json
        self.call('POST', f'/api/v1/games/{game["game_id"]}/ready', {'ticket': second['ticket']}, ip=PLAYER_IP)
        answer = self.call('POST', f'/api/v1/games/{game["game_id"]}/start', {'secret': game['secret']}, ip=HOST_IP)
        self.assertError(answer, 409, 'no_recipe')
        self.assertEqual(self.lobby(game, second['ticket']).json['state'], 'lobby')


class LoadSecondTests(MasterCase):
    """9 Dec (no long countdown before the load): a player of a launcher since then says page: true in its ready (the host in its
    start) once its X4 shows the Multiplayer page; with every player so, the load second is page_lead_s (3 s) after the
    start, not 20-30 s. A player without it (an older launcher) keeps the long margin for the whole game."""

    def started(self, joiner_page=True, host_page=True):
        game = self.host_game(want='relay')
        from master_support import recipe
        self.upload(game, 'play-recipe.json', recipe())
        second = self.join(game).json
        body = {'ticket': second['ticket'], 'ready': True}
        if joiner_page:
            body['page'] = True
        self.assertEqual(self.call('POST', f'/api/v1/games/{game["game_id"]}/ready', body, ip=PLAYER_IP).status, 200)
        body = {'secret': game['secret']}
        if host_page:
            body['page'] = True
        before = self.before = time.time()
        answer = self.call('POST', f'/api/v1/games/{game["game_id"]}/start', body, ip=HOST_IP)
        self.after = time.time()   # the server's now lies between before and after
        self.assertEqual(answer.status, 200, answer.body)
        load_at = self.lobby(game, second['ticket'], ip=PLAYER_IP).json['start']['load_at']
        self.assertEqual(answer.json['load_at'], load_at)   # one second for everyone
        self.load_at = load_at
        return load_at - before

    def test_every_page_up_loads_a_few_seconds_after_the_start(self):
        # bounded by the start call's own before / after, not a wall-clock margin: a loaded full suite took the call
        # past 1 s (lead 5.07 against a fixed 5) while the server's answer was right
        self.started()
        load_at = self.load_at
        self.assertGreaterEqual(load_at, math.ceil(self.before + MasterLimits().page_lead_s))
        self.assertLessEqual(load_at, math.ceil(self.after + MasterLimits().page_lead_s))

    def test_a_joiner_of_an_older_launcher_keeps_the_long_margin(self):
        self.assertGreaterEqual(self.started(joiner_page=False), 25)   # 30 s after the last ready player

    def test_a_host_of_an_older_launcher_keeps_the_long_margin(self):
        self.assertGreaterEqual(self.started(host_page=False), 25)

    def test_the_rule(self):
        from lockstep.master import games, server
        limits = MasterLimits()

        def player(ready_at, page):
            return games.Player(slot=1, ticket='t', host=False, ip='', joined=0, seen=0, ready=True, ready_at=ready_at, page=page)
        self.assertEqual(server.load_second([player(90, True), player(99, True)], 100.2, limits), 104)   # page_lead_s 3 (13 Dec; 5 before)
        self.assertEqual(server.load_second([player(90, True), player(99, False)], 100.2, limits), 129)
        self.assertEqual(server.load_second([player(10, False)], 100.0, limits), 120)
        not_ready = player(99, True)
        not_ready.ready = False
        self.assertEqual(server.load_second([player(90, True), not_ready], 100.0, limits), 129)


class SlotSelectTests(MasterCase):
    """9 Dec (slot select): the lobby names each slot's last player (a continued game's slot_names, given by the host)
    and the players by the chat names their joins said; a joiner moves to a free slot of the common load before the
    start (POST .../slot), first come; the host's slot stays the one it hosted as."""

    def continued(self, players_max=3, **fields):
        return self.host_game(players_max=players_max, host_name='Ana', slot_names={'1': 'Ana', '2': 'Ben', '3': 'Cleo'},
                              **fields)

    def take(self, game, ticket, slot, ip=PLAYER_IP):
        return self.call('POST', f'/api/v1/games/{game["game_id"]}/slot', {'ticket': ticket, 'slot': slot}, ip=ip)

    def test_the_lobby_names_the_slots_and_the_players(self):
        game = self.continued()
        joined = self.call('POST', f'/api/v1/games/{game["game_id"]}/join', {'release': RELEASE, 'name': 'Cleo'},
                           ip=PLAYER_IP).json
        older = self.join(game, ip=OTHER_IP).json                         # an older launcher: no name
        payload = self.lobby(game, joined['ticket'], ip=PLAYER_IP).json
        self.assertEqual(payload['slot_names'], {'1': 'Ana', '2': 'Ben', '3': 'Cleo'})
        self.assertTrue(payload['slot_choice'])
        rows = {row['slot']: row for row in payload['players']}
        self.assertEqual((rows[1].get('name'), rows[joined['slot']].get('name')), ('Ana', 'Cleo'))
        self.assertNotIn('name', rows[older['slot']])
        plain = self.host_game(ip=OTHER_IP)                                 # a new game: no saved names
        self.assertNotIn('slot_names', self.lobby(plain, plain['host_ticket'], ip=OTHER_IP).json)

    def test_a_joiner_takes_another_free_slot_and_every_page_sees_it(self):
        game = self.continued(players_max=8)
        joined = self.join(game).json
        self.assertEqual(joined['slot'], 2)
        stamp = self.lobby(game, game['host_ticket'], ip=HOST_IP).json['stamp']
        answer = self.take(game, joined['ticket'], 8)
        self.assertEqual(answer.status, 200, answer.body)
        self.assertEqual(answer.json['slot'], 8)
        host_view = self.lobby(game, game['host_ticket'], since=stamp, wait=1, ip=HOST_IP).json
        self.assertGreater(host_view['stamp'], stamp)
        self.assertEqual([row['slot'] for row in host_view['players']], [1, 8])
        mine = self.lobby(game, joined['ticket'], ip=PLAYER_IP).json
        self.assertEqual(mine['slot'], 8)                                 # the joiner's own slot, from its polls too
        self.assertEqual(self.take(game, joined['ticket'], 3).json['slot'], 3)   # again, and back to the same is fine
        self.assertEqual(self.take(game, joined['ticket'], 3).json['slot'], 3)
        self.assertEqual(self.join(game, ip=OTHER_IP).json['slot'], 2)    # slot 2 is free again

    def test_two_players_racing_for_one_slot_first_come(self):
        game = self.continued()
        first = self.join(game).json
        second = self.join(game, ip=OTHER_IP).json
        self.assertEqual((first['slot'], second['slot']), (2, 3))
        self.call('POST', f'/api/v1/games/{game["game_id"]}/leave', {'ticket': second['ticket']}, ip=OTHER_IP)
        third = self.join(game, ip='192.0.2.77').json
        self.assertEqual(third['slot'], 3)
        self.assertError(self.take(game, first['ticket'], 3), 409, 'taken')   # Cleo's place is held by whoever came first
        self.assertError(self.take(game, third['ticket'], 1, ip='192.0.2.77'), 409, 'taken')   # the host's

    def test_the_host_open_slots_and_the_start_fix_the_slots(self):
        game = self.host_game(players_max=3, open_slots=[3])
        joined = self.join(game).json
        self.assertError(self.take(game, game['host_ticket'], 2, ip=HOST_IP), 409, 'host')
        self.assertError(self.take(game, joined['ticket'], 3), 400, 'bad_request')   # a drop-in slot joins later
        self.assertError(self.take(game, joined['ticket'], 9), 400, 'bad_request')
        self.assertError(self.take(game, 'f' * 32, 2), 403, 'forbidden')
        from master_support import recipe
        self.upload(game, 'play-recipe.json', recipe(players=3, open_slots=[3]))
        self.call('POST', f'/api/v1/games/{game["game_id"]}/ready', {'ticket': joined['ticket']}, ip=PLAYER_IP)
        self.assertEqual(self.call('POST', f'/api/v1/games/{game["game_id"]}/start', {'secret': game['secret']},
                                   ip=HOST_IP).status, 200)
        self.assertError(self.take(game, joined['ticket'], 2), 409, 'started')

    def move(self, game, slot, to, secret=None):
        return self.call('POST', f'/api/v1/games/{game["game_id"]}/move',
                         {'secret': game['secret'] if secret is None else secret, 'slot': slot, 'to': to}, ip=HOST_IP)

    def test_the_host_moves_and_swaps_joiners_before_the_start(self):
        """slotui-1 (11 Dec): POST .../move with the host's secret: a joiner to a free slot, or two joiners swap; each
        player's lobby answer names its new slot; the lobby answer says host_move. Never the host's slot, never a
        drop-in slot, never after the start, never with a ticket."""
        game = self.continued(players_max=4, open_slots=[4])
        first = self.join(game).json
        second = self.join(game, ip=OTHER_IP).json
        self.assertEqual((first['slot'], second['slot']), (2, 3))
        self.assertTrue(self.lobby(game, game['host_ticket'], ip=HOST_IP).json['host_move'])
        stamp = self.lobby(game, game['host_ticket'], ip=HOST_IP).json['stamp']
        answer = self.move(game, 2, 3)                                    # taken: the two swap
        self.assertEqual(answer.status, 200, answer.body)
        self.assertEqual(answer.json['moved'], {'2': 3, '3': 2})
        self.assertEqual(self.lobby(game, first['ticket'], ip=PLAYER_IP).json['slot'], 3)
        self.assertEqual(self.lobby(game, second['ticket'], ip=OTHER_IP).json['slot'], 2)
        self.assertGreater(self.lobby(game, game['host_ticket'], since=stamp, wait=1, ip=HOST_IP).json['stamp'], stamp)
        self.assertEqual(self.move(game, 2, 2).json['moved'], {})                     # where it sits: nothing
        self.assertError(self.move(game, 2, 1), 409, 'host')
        self.assertError(self.move(game, 1, 2), 409, 'host')
        self.assertError(self.move(game, 2, 4), 400, 'bad_request')                  # a drop-in slot joins later
        self.assertError(self.move(game, 2, 9), 400, 'bad_request')
        self.assertError(self.move(game, 2, 3, secret='f' * 32), 403, 'forbidden')
        self.call('POST', f'/api/v1/games/{game["game_id"]}/leave', {'ticket': second['ticket']}, ip=OTHER_IP)
        self.assertError(self.move(game, 2, 3), 404, 'not_found')                    # nobody in slot 2 now
        self.assertEqual(self.move(game, 3, 2).json['moved'], {'3': 2})                # to a free slot
        self.assertEqual(self.lobby(game, first['ticket'], ip=PLAYER_IP).json['slot'], 2)
        from master_support import recipe
        self.upload(game, 'play-recipe.json', recipe(players=4, open_slots=[4]))
        third = self.join(game, ip='192.0.2.77').json
        self.assertEqual(third['slot'], 3)
        self.call('POST', f'/api/v1/games/{game["game_id"]}/ready', {'ticket': first['ticket']}, ip=PLAYER_IP)
        self.call('POST', f'/api/v1/games/{game["game_id"]}/ready', {'ticket': third['ticket']}, ip='192.0.2.77')
        self.assertEqual(self.call('POST', f'/api/v1/games/{game["game_id"]}/start', {'secret': game['secret']},
                                   ip=HOST_IP).status, 200)
        self.assertError(self.move(game, 2, 3), 409, 'started')

    def test_bad_names_are_refused_at_create_and_left_out_at_join(self):
        answer = self.call('POST', '/api/v1/games', {'name': 'x', 'public': True, 'release': RELEASE, 'players_max': 2,
                                                     'session_sha256': '0' * 64, 'slot_names': {'3': 'Zed'}}, ip=HOST_IP)
        self.assertError(answer, 400, 'bad_request')
        game = self.continued(new_slots=[3])
        joined = self.call('POST', f'/api/v1/games/{game["game_id"]}/join', {'release': RELEASE, 'name': 'x' * 300},
                           ip=PLAYER_IP).json
        payload = self.lobby(game, joined['ticket'], ip=PLAYER_IP).json
        self.assertEqual(payload['new_slots'], [3])
        self.assertNotIn('name', next(row for row in payload['players'] if row['slot'] == joined['slot']))


class HeartbeatLeaveDeleteTests(MasterCase):
    def test_heartbeat_with_secret_or_ticket(self):
        game = self.host_game()
        path = f'/api/v1/games/{game["game_id"]}/heartbeat'
        self.assertEqual(self.call('POST', path, {'secret': game['secret'], 'tick': 0, 'state': 'lobby'}).json, {'ok': True})
        self.assertEqual(self.call('POST', path, {'ticket': game['host_ticket'], 'tick': 5, 'state': 'session'}).status, 200)
        self.assertError(self.call('POST', path, {'ticket': 'f' * 32, 'tick': 0, 'state': 'lobby'}), 403, 'forbidden')
        self.assertError(self.call('POST', path, {'secret': game['secret'], 'tick': -1}), 400, 'bad_request')
        self.assertError(self.call('POST', path, {'secret': game['secret'], 'state': 'Loading!'}), 400, 'bad_request')

    def test_leave_frees_the_slot_before_the_start(self):
        game = self.host_game()
        second = self.join(game).json
        path = f'/api/v1/games/{game["game_id"]}/leave'
        self.assertError(self.call('POST', path, {'ticket': 'f' * 32}), 403, 'forbidden')
        self.assertEqual(self.call('POST', path, {'ticket': second['ticket']}).json, {'ok': True})
        self.assertError(self.lobby(game, second['ticket']), 403, 'forbidden')
        self.assertEqual(self.join(game, ip=OTHER_IP).json['slot'], 2)

    def test_the_host_removes_a_player(self):
        """Item 17 (7 Dec): the host's Remove. Before the start the slot is free again; the removed player hears so."""
        game = self.host_game()
        second = self.join(game).json
        path = f'/api/v1/games/{game["game_id"]}/kick'
        self.assertError(self.call('POST', path, {'secret': second['ticket'], 'slot': 2}), 403, 'forbidden')   # only the host
        self.assertError(self.call('POST', path, {'secret': game['secret'], 'slot': 1}), 400, 'bad_request')   # never the host
        self.assertError(self.call('POST', path, {'secret': game['secret'], 'slot': 3}), 404, 'not_found')
        self.assertEqual(self.call('POST', path, {'secret': game['secret'], 'slot': 2}).json, {'ok': True})
        self.assertError(self.lobby(game, second['ticket']), 403, 'removed')
        self.assertEqual([p['slot'] for p in self.lobby(game, game['host_ticket']).json['players']], [1])
        self.assertEqual(self.join(game, ip=OTHER_IP).json['slot'], 2)
        self.assertTrue(any('the host removed slot 2' in line for line in self.logs), self.logs)

    def test_the_host_leaving_the_lobby_ends_the_game(self):
        game = self.host_game()
        self.call('POST', f'/api/v1/games/{game["game_id"]}/leave', {'ticket': game['host_ticket']})
        self.assertError(self.call('GET', f'/api/v1/codes/{game["code"]}'), 404, 'not_found')

    def test_delete_ends_the_game_and_frees_its_code(self):
        game = self.host_game()
        self.upload(game, 'session.json', b'{}')
        path = f'/api/v1/games/{game["game_id"]}'
        self.assertError(self.call('DELETE', path, {'secret': game['host_ticket']}), 403, 'forbidden')
        self.assertEqual(self.call('DELETE', path, {'secret': game['secret']}).json, {'ok': True})
        self.assertError(self.call('GET', f'/api/v1/codes/{game["code"]}'), 404, 'not_found')
        self.assertError(self.join(game), 404, 'not_found')
        self.assertEqual(self.lobby(game, game['host_ticket']).json['state'], 'ended')   # its polls learn why
        self.assertFalse((self.data / 'games' / game['game_id']).exists())
        self.assertEqual(self.call('GET', '/api/v1/health').json['games'], 0)


class RestartAfterDesyncTests(MasterCase):
    """0.26.3 (rejoin): after a desync the host restarts the game for everyone (docs/NETPLAY.md "Restart after a desync
    (master)"): POST .../resync for its relay, and the restarted game continues the old one's code."""

    def create(self, ip, **fields):
        body = {'name': 'Again', 'public': False, 'release': RELEASE, 'players_max': 2, 'session_sha256': 'c' * 64}
        return self.call('POST', '/api/v1/games', dict(body, **fields), ip=ip)

    def test_resync_is_the_hosts_only(self):
        game = self.host_game()
        second = self.join(game).json
        path = f'/api/v1/games/{game["game_id"]}/resync'
        self.assertError(self.call('POST', path, {'secret': second['ticket'], 'info': '1f40'}), 403, 'forbidden')
        self.assertError(self.call('POST', path, {'secret': 'f' * 32, 'info': '1f40'}), 403, 'forbidden')
        for info in ('resync now', 'A0', 7, '1' * 121, '1\nkick 2'):
            self.assertError(self.call('POST', path, {'secret': game['secret'], 'info': info}), 400, 'bad_request')
        self.assertError(self.call('POST', '/api/v1/games/0123456789abcdef/resync', {'secret': game['secret']}), 404,
                         'not_found')
        # a lobby game has no relay yet: the answer is the same, nothing is written (tests/test_netplay_integration.py
        # has a relay-mode game's control line)
        self.assertEqual(self.call('POST', path, {'secret': game['secret'], 'info': '1f40:2,3-5'}).json, {'ok': True})
        self.assertEqual(self.call('POST', path, {'secret': game['secret']}).json, {'ok': True})
        self.assertTrue(any('the host restarts it after a desync (1f40:2,3-5); no relay here' in line
                            for line in self.logs), self.logs)
        self.call('DELETE', f'/api/v1/games/{game["game_id"]}', {'secret': game['secret']})
        self.assertError(self.call('POST', path, {'secret': game['secret']}), 404, 'not_found')   # an ended game

    def test_a_restarted_game_keeps_its_code(self):
        old = self.host_game(ip='203.0.113.1')
        self.assertEqual(old['rejoin'], 1)   # the capability the launcher checks
        self.call('DELETE', f'/api/v1/games/{old["game_id"]}', {'secret': old['secret']})
        self.assertError(self.call('GET', f'/api/v1/codes/{old["code"]}'), 404, 'not_found')
        continues = {'game_id': old['game_id'], 'secret': old['secret']}
        # a wrong secret is refused, and makes no game
        refused = self.create('203.0.113.2', continues=dict(continues, secret='e' * 32))
        self.assertError(refused, 403, 'forbidden')
        self.assertEqual(self.call('GET', '/api/v1/health').json['games'], 0)
        for bad in ({'game_id': old['game_id']}, {'game_id': 'x', 'secret': old['secret']}, 'yes', [old['game_id']]):
            self.assertError(self.create('203.0.113.2', continues=bad), 400, 'bad_request')
        # the ended game's host (from anywhere) gets its code back
        again = self.create('203.0.113.3', continues=continues)
        self.assertEqual(again.status, 200, again.body)
        again = again.json
        self.assertEqual((again['code'], again['rejoin']), (old['code'], 1))
        self.assertNotEqual(again['game_id'], old['game_id'])
        self.assertEqual(self.call('GET', f'/api/v1/codes/{old["code"]}').json['game_id'], again['game_id'])
        # a second restart of the same old game: its code is the live restart's now, so this one gets a new code
        third = self.create('203.0.113.4', continues=continues).json
        self.assertNotEqual(third['code'], old['code'])
        self.assertEqual(self.call('GET', f'/api/v1/codes/{old["code"]}').json['game_id'], again['game_id'])
        joined = '\n'.join(self.logs)
        self.assertIn(f'continues game {old["game_id"]} (its code)', joined)
        self.assertIn(f'continues game {old["game_id"]} (a new code)', joined)
        self.assertNotIn(old['code'], joined)
        self.assertNotIn(old['secret'], joined)

    def test_a_live_game_hands_its_code_to_its_restart(self):
        old = self.host_game(ip='203.0.113.1')
        again = self.create('203.0.113.1', continues={'game_id': old['game_id'], 'secret': old['secret']}).json
        self.assertEqual(again['code'], old['code'])
        self.assertEqual(self.call('GET', f'/api/v1/codes/{old["code"]}').json['game_id'], again['game_id'])
        # the old game's end leaves the code with its restart
        self.call('DELETE', f'/api/v1/games/{old["game_id"]}', {'secret': old['secret']})
        self.assertEqual(self.call('GET', f'/api/v1/codes/{old["code"]}').json['game_id'], again['game_id'])
        self.assertEqual(self.join(again, code=old['code']).json['slot'], 2)

    def test_a_game_no_longer_kept_gets_a_new_code_and_old_creates_work(self):
        gone = self.create('203.0.113.1', continues={'game_id': '0123456789abcdef', 'secret': 'a' * 32})
        self.assertEqual(gone.status, 200, gone.body)
        self.assertRegex(gone.json['code'], r'^[2-9A-HJ-NP-Z]{4}-[2-9A-HJ-NP-Z]{4}$')
        # a 0.26.2 client's create (no continues) is answered as before, with rejoin: 1 besides
        plain = self.host_game(ip='203.0.113.2')
        self.assertEqual(set(plain), {'ok', 'game_id', 'code', 'secret', 'host_ticket', 'slot', 'host_slot', 'rejoin',
                                       'rejoin_slots', 'lobby_first', 'token_address', 'file_caps', 'game_bytes_max'})
        self.assertEqual(self.join(plain, code=plain['code']).json['slot'], 2)

    # A restart after a saved desync (resync '2...'): the old round's end, ~45 s of preparing, X4's restart, then the
    # create: 60..150 s after the end, so the game and its code wait limits.restart_keep_s (10 min) for it.
    def ended_ago(self, game, seconds):
        """The master's clock for this ended game moves on `seconds` (its ended_at, which the sweep reads); a sweep."""
        with self.master.lock:
            self.master.games[game['game_id']].ended_at -= seconds
        self.master.sweep()

    def forced_codes(self, *shown):
        """The next new codes are these (codes.new_code's letters), as if chance drew them."""
        from lockstep.master import codes
        letters = iter(''.join(code.replace('-', '') for code in shown))
        original = codes.secrets
        codes.secrets = type('Drawn', (), {'choice': staticmethod(lambda alphabet: next(letters))})
        self.addCleanup(setattr, codes, 'secrets', original)
        return lambda: setattr(codes, 'secrets', original)

    def resync(self, game, info):
        path = f'/api/v1/games/{game["game_id"]}/resync'
        self.assertEqual(self.call('POST', path, {'secret': game['secret'], 'info': info}).json, {'ok': True})

    def test_a_saved_restart_keeps_its_code_ten_minutes(self):
        marked = self.host_game(ip='203.0.113.1')
        plain = self.host_game(ip='203.0.113.2')
        self.resync(marked, '1f40')   # a tick, not the word '2': no mark yet
        self.assertFalse(self.master.games[marked['game_id']].restarting)
        self.resync(marked, '2:1f40')
        self.resync(plain, '1:1f40')
        self.assertEqual((self.master.games[marked['game_id']].restarting,
                          self.master.games[plain['game_id']].restarting), (True, False))
        for game in (marked, plain):
            self.call('DELETE', f'/api/v1/games/{game["game_id"]}', {'secret': game['secret']})
            self.ended_ago(game, 180)
        # 3 minutes later: the marked code is reserved (a lookup answers not_found, the joiner retries; no other create
        # gets it, even when chance draws it), the unmarked game is forgotten
        self.assertError(self.call('GET', f'/api/v1/codes/{marked["code"]}'), 404, 'not_found')
        other_code = 'ZZZZ-ZZZZ' if marked['code'] != 'ZZZZ-ZZZZ' else 'YYYY-YYYY'
        restore = self.forced_codes(marked['code'], other_code)
        self.assertEqual(self.create('203.0.113.3').json['code'], other_code)
        restore()
        again = self.create('203.0.113.4', continues={'game_id': marked['game_id'], 'secret': marked['secret']}).json
        self.assertEqual(again['code'], marked['code'])
        self.assertEqual(self.call('GET', f'/api/v1/codes/{marked["code"]}').json['game_id'], again['game_id'])
        self.assertNotIn(marked['code'], self.master.reserved)   # the restart holds it now
        fresh = self.create('203.0.113.5', continues={'game_id': plain['game_id'], 'secret': plain['secret']}).json
        self.assertNotEqual(fresh['code'], plain['code'])
        self.assertNotIn(plain['game_id'], self.master.games)

    def test_a_saved_restart_is_forgotten_after_ten_minutes(self):
        marked = self.host_game(ip='203.0.113.1')
        self.resync(marked, '2')
        with self.master.lock:   # its end by heartbeat loss this time
            self.master.games[marked['game_id']].heartbeat -= self.master.limits.heartbeat_s + 1
        self.master.sweep()
        self.assertEqual(self.master.games[marked['game_id']].state, 'ended')
        self.assertEqual(self.master.reserved, {marked['code']: marked['game_id']})
        self.ended_ago(marked, self.master.limits.restart_keep_s + 1)
        self.assertNotIn(marked['game_id'], self.master.games)
        self.assertEqual(self.master.reserved, {})
        late = self.create('203.0.113.2', continues={'game_id': marked['game_id'], 'secret': marked['secret']}).json
        self.assertNotEqual(late['code'], marked['code'])
        restore = self.forced_codes(marked['code'])   # the code is free for anyone again
        self.assertEqual(self.create('203.0.113.3').json['code'], marked['code'])
        restore()


class HeaderAuthTests(MasterCase):
    """The package 2 client sends the secret or ticket in X-X4MP-Auth only; it wins over a body's."""
    def test_every_authenticated_call_takes_the_header(self):
        from master_support import recipe
        game = self.host_game()
        base = f'/api/v1/games/{game["game_id"]}'
        host = {'X-X4MP-Auth': game['secret']}
        self.assertEqual(self.call('POST', base + '/heartbeat', {'tick': 3, 'state': 'lobby'}, headers=host).status, 200)
        self.upload(game, 'play-recipe.json', recipe())
        second = self.join(game).json
        player = {'X-X4MP-Auth': second['ticket']}
        self.assertEqual(self.call('POST', base + '/heartbeat', {'tick': 0, 'state': 'lobby'}, headers=player).status, 200)
        self.assertEqual(self.call('POST', base + '/ready', {'ready': True}, headers=player, ip=PLAYER_IP).status, 200)
        lobby = self.call('GET', base + '/lobby?since=0&wait=0', headers=player)
        self.assertEqual(lobby.json['slot'], 2)
        self.assertEqual(self.call('POST', base + '/start', {}, headers=host, ip=HOST_IP).status, 200)
        self.assertEqual(self.call('POST', base + '/leave', {}, headers=player).status, 200)
        self.assertEqual(self.call('DELETE', base, None, headers=host).status, 200)

    def test_the_header_wins_over_the_body(self):
        game = self.host_game()
        second = self.join(game).json
        base = f'/api/v1/games/{game["game_id"]}'
        wrong = {'X-X4MP-Auth': 'f' * 32}
        self.assertError(self.call('POST', base + '/heartbeat', {'secret': game['secret']}, headers=wrong), 403, 'forbidden')
        answer = self.call('GET', base + f'/lobby?ticket={game["host_ticket"]}&since=0&wait=0',
                           headers={'X-X4MP-Auth': second['ticket']})
        self.assertEqual(answer.json['slot'], 2)


class ExpiryTests(MasterCase):
    limits = MasterLimits(heartbeat_s=1.5, player_idle_s=60, ended_keep_s=0.5)

    def test_a_game_without_heartbeats_is_gone(self):
        game = self.host_game()
        kept = self.host_game(ip=OTHER_IP)
        deadline = time.monotonic() + 8
        while time.monotonic() < deadline:
            self.call('POST', f'/api/v1/games/{kept["game_id"]}/heartbeat', {'secret': kept['secret']}, ip=OTHER_IP)
            if self.call('GET', f'/api/v1/codes/{game["code"]}').status == 404:
                break
            time.sleep(0.3)
        self.assertError(self.call('GET', f'/api/v1/codes/{game["code"]}'), 404, 'not_found')
        self.assertEqual(self.call('GET', f'/api/v1/codes/{kept["code"]}').status, 200)
        self.assertTrue(any('no heartbeat' in line for line in self.logs))


class IdlePlayerTests(MasterCase):
    limits = MasterLimits(player_idle_s=1.5)

    def test_a_joined_player_who_sends_nothing_leaves_the_lobby(self):
        game = self.host_game()
        self.join(game)
        deadline = time.monotonic() + 8
        players = None
        while time.monotonic() < deadline:
            players = self.lobby(game, game['host_ticket'], ip=HOST_IP).json['players']
            if len(players) == 1:
                break
            time.sleep(0.3)
        self.assertEqual([row['slot'] for row in players], [1])


class JoiningSlotTests(MasterCase):
    """lobbyfix-3 (12 Dec, live): a joiner's first attempt died after its join (a failed download, a stalled job); its
    dead attempt held the slot and every retry of the same player was refused 'every slot of the game is taken'. A join
    from the same launcher (its id) retakes that slot; another player is still refused while the slot is truly taken;
    a joiner gone silent before its ready is freed after 3 missed beats of the period its join announced."""
    LAUNCHER = 'a' * 32

    def join_as(self, game, launcher='', beat_s=None, ip=PLAYER_IP):
        body = {'release': RELEASE}
        if launcher:
            body['launcher'] = launcher
        if beat_s is not None:
            body['beat_s'] = beat_s
        return self.call('POST', f'/api/v1/games/{game["game_id"]}/join', body, ip=ip)

    def test_the_same_launcher_retakes_its_own_joining_slot(self):
        game = self.host_game(players_max=2)
        first = self.join_as(game, self.LAUNCHER)
        self.assertEqual(first.json['slot'], 2)
        again = self.join_as(game, self.LAUNCHER)                     # the first attempt died half-way
        self.assertEqual(again.status, 200, again.body)
        self.assertEqual(again.json['slot'], 2)
        self.assertNotEqual(again.json['ticket'], first.json['ticket'])
        self.assertError(self.lobby(game, first.json['ticket'], ip=PLAYER_IP), 403, 'forbidden')   # the old one is gone
        self.assertEqual(self.lobby(game, again.json['ticket'], ip=PLAYER_IP).status, 200)
        self.assertTrue(any('slot 2 retaken by its own launcher' in line for line in self.logs), self.logs[-5:])

    def test_another_player_is_refused_while_the_slot_is_taken(self):
        game = self.host_game(players_max=2)
        self.assertEqual(self.join_as(game, self.LAUNCHER).json['slot'], 2)
        self.assertError(self.join_as(game, 'b' * 32, ip=OTHER_IP), 409, 'full')
        self.assertError(self.join_as(game, ip=OTHER_IP), 409, 'full')   # an older launcher (no id) too

    def test_a_silent_joining_slot_is_freed_after_three_missed_beats(self):
        from lockstep.master import server
        game = self.host_game(players_max=3)
        with unittest.mock.patch.object(server, 'JOINING_IDLE_MIN_S', 0.5):
            self.assertEqual(self.join_as(game, self.LAUNCHER, beat_s=1).json['slot'], 2)
            self.assertEqual(self.join_as(game, ip=OTHER_IP).json['slot'], 3)   # an older launcher: the lobby's 90 s
            deadline = time.monotonic() + 10
            slots = None
            while time.monotonic() < deadline:
                slots = [row['slot'] for row in self.lobby(game, game['host_ticket'], ip=HOST_IP).json['players']]
                if 2 not in slots:
                    break
                time.sleep(0.3)
        self.assertEqual(slots, [1, 3])
        self.assertTrue(any('slot 2 left (no request for 3 s)' in line for line in self.logs), self.logs[-5:])


class ConnectionCapTests(MasterCase):
    limits = MasterLimits(connections_per_ip=1)

    def test_connections_over_the_cap_are_answered_busy(self):
        idle = socket.create_connection(('127.0.0.1', self.port))
        try:
            time.sleep(0.3)
            self.assertError(self.call('GET', '/api/v1/health'), 503, 'server_full')
        finally:
            idle.close()
        deadline = time.monotonic() + 5
        status = None
        while time.monotonic() < deadline:
            status = self.call('GET', '/api/v1/health').status
            if status == 200:
                break
            time.sleep(0.2)
        self.assertEqual(status, 200)


class ProxyTests(MasterCase):
    hook = False
    options = {'trust_proxy': True, 'public_host': '127.0.0.1', 'http_bind': '127.0.0.1'}

    def test_behind_a_trusted_proxy_the_last_forwarded_address_is_the_client(self):
        lan = {'candidates': ['10.20.0.5'], 'udp_port': 47000, 'tcp_port': 47001}
        body = {'name': 'Proxied', 'public': True, 'release': RELEASE, 'players_max': 2, 'session_sha256': 'c' * 64,
                'lan': lan}
        forwarded = {'X-Forwarded-For': '192.0.2.250, 203.0.113.77'}   # the first one is the client's own claim
        game = self.call('POST', '/api/v1/games', body, headers=forwarded).json
        self.assertTrue(any('created by 203.0.113.77' in line for line in self.logs), self.logs)
        same = self.call('GET', f'/api/v1/codes/{game["code"]}', headers={'X-Forwarded-For': '203.0.113.77'}).json
        self.assertIn('lan', same)
        claimed = self.call('GET', f'/api/v1/codes/{game["code"]}', headers={'X-Forwarded-For': '203.0.113.77, 192.0.2.1'})
        self.assertNotIn('lan', claimed.json)
        self.assertError(self.call('GET', '/api/v1/health', headers={'X-Forwarded-For': 'not-an-ip'}), 400, 'bad_proxy')


class NoProxyTests(MasterCase):
    hook = False

    def test_without_trust_proxy_a_forwarded_header_is_ignored(self):
        body = {'name': 'Direct', 'public': True, 'release': RELEASE, 'players_max': 2, 'session_sha256': 'c' * 64}
        self.call('POST', '/api/v1/games', body, headers={'X-Forwarded-For': '203.0.113.77'})
        self.assertTrue(any('created by 127.0.0.1' in line for line in self.logs), self.logs)


class OptionTests(unittest.TestCase):
    def test_a_proxy_setup_needs_the_public_udp_address(self):
        from master_support import server
        with self.assertRaises(SystemExit):
            server.check_options(server.MasterOptions(trust_proxy=True))
        with self.assertRaises(SystemExit):
            server.check_options(server.MasterOptions(http_bind='127.0.0.1', bind='0.0.0.0'))
        with self.assertRaises(SystemExit):
            server.check_options(server.MasterOptions(public_host='master.example.org'))
        with self.assertRaises(SystemExit):
            server.check_options(server.MasterOptions(public_prefix='/x4mp/"><script>'))
        with self.assertRaises(SystemExit):
            server.check_options(server.MasterOptions(relay_ports=(47263, 47200)))
        server.check_options(server.MasterOptions(trust_proxy=True, http_bind='127.0.0.1', public_host='203.0.113.10',
                                                  public_prefix='/x4mp'))

    def test_the_master_subcommand(self):
        from unittest import mock
        from lockstep.launcher import __main__ as cli
        from lockstep.master import server
        with mock.patch.object(server, 'run', return_value=0) as run:
            self.assertEqual(cli.main(['master', '--data', 'somewhere', '--relay-ports', '47200-47231', '--trust-proxy',
                                       '--http-bind', '127.0.0.1', '--public-host', '203.0.113.10',
                                       '--public-prefix', '/x4mp', '--relay-release', RELEASE]), 0)
        options = run.call_args[0][0]
        self.assertEqual((options.bind, options.http_bind, options.http_port, options.echo_port),
                         ('0.0.0.0', '127.0.0.1', 47100, 47101))
        self.assertEqual(options.relay_ports, (47200, 47231))
        self.assertTrue(options.trust_proxy)
        self.assertEqual(options.relay_releases, (RELEASE,))
        self.assertEqual(options.limits.games_max, 200)
        with self.assertRaises(SystemExit):
            cli.main(['master', '--data', 'somewhere', '--relay-ports', '47200'])
        with self.assertRaises(SystemExit), contextlib.redirect_stderr(io.StringIO()):
            cli.main(['master'])   # --data is required


if __name__ == '__main__':
    unittest.main()


class JoinGameRejoinSlotTests(MasterCase):
    """A join game (a slot is a slot: the recipe's rejoin slots, sync-4): its slots are joined again while it runs, a
    player that left included (the host's join resync sends its players back into the running game, J1 13 Dec)."""

    def started(self, game):
        with self.master.lock:
            self.master.games[game['game_id']].state = 'started'

    def leave(self, game, ticket):
        self.assertEqual(self.call('POST', f'/api/v1/games/{game["game_id"]}/leave', {'ticket': ticket}).json, {'ok': True})

    def join_slot(self, game, slot, ip=PLAYER_IP):
        return self.call('POST', f'/api/v1/games/{game["game_id"]}/join', {'release': RELEASE, 'slot': slot}, ip=ip)

    def test_a_player_comes_back_into_its_slot_of_the_running_game(self):
        created = self.call('POST', '/api/v1/games', {'name': 'J', 'public': True, 'release': RELEASE, 'players_max': 3,
                                                      'session_sha256': 'c' * 64, 'open_slots': [], 'want': 'relay',
                                                      'direct': None, 'lan': None, 'rejoin_slots': [2, 3]}, ip=HOST_IP)
        self.assertEqual(created.status, 200, created.body)
        game = created.json
        self.assertEqual(game['rejoin_slots'], 1)                     # the host's launcher learns the master can
        two, three = self.join(game).json, self.join(game, ip=OTHER_IP).json
        self.assertEqual((two['slot'], three['slot']), (2, 3))
        self.assertNotIn('late', two)                                 # before the start: the common load
        self.started(game)
        self.leave(game, two['ticket'])                               # player 2 leaves for the join resync
        self.leave(game, three['ticket'])
        back = self.join_slot(game, 3, ip=OTHER_IP)                   # player 3 first: still its own slot
        self.assertEqual(back.status, 200, back.body)
        self.assertEqual((back.json['slot'], back.json.get('late')), (3, True))
        back = self.join_slot(game, 2)
        self.assertEqual((back.json['slot'], back.json.get('late')), (2, True))
        self.assertError(self.join_slot(game, 2, ip='192.0.2.99'), 409, 'full')   # held again

    def test_a_late_friend_comes_back_into_an_open_place_of_a_direct_game(self):
        """28 Dec: a friend who came into an open place while the game ran left it for the host's Resync and was refused his own
        place for five minutes. This server has no relay there that says who left: the host names the open places too."""
        def game_of(rejoin):
            created = self.call('POST', '/api/v1/games', {'name': 'J', 'public': True, 'release': RELEASE, 'players_max': 3,
                                                          'session_sha256': 'c' * 64, 'open_slots': [2, 3], 'want': 'direct',
                                                          'direct': {'udp_port': 47000, 'tcp_port': 47001}, 'lan': None,
                                                          **({'rejoin_slots': rejoin} if rejoin else {})}, ip=HOST_IP)
            self.assertEqual(created.status, 200, created.body)
            self.started(created.json)
            return created.json

        def come(game, key, ip=PLAYER_IP, **more):
            return self.call('POST', f'/api/v1/games/{game["game_id"]}/join',
                             {'release': RELEASE, 'name_key': key * 32, 'code': game['code'], **more}, ip=ip)
        game = game_of([2, 3])
        first = come(game, 'a')
        self.assertEqual((first.json['slot'], first.json.get('late')), (2, True))
        self.leave(game, first.json['ticket'])
        other = come(game, 'b', ip=OTHER_IP)
        self.assertEqual(other.json['slot'], 3)                       # a stranger gets the place nobody had
        back = come(game, 'a', slot=2)
        self.assertEqual((back.status, back.json.get('slot'), back.json.get('late')), (200, 2, True), back.body)
        self.assertError(come(game, 'c', ip='192.0.2.99'), 409, 'full')      # both are played: full
        self.leave(game, back.json['ticket'])
        self.assertEqual(come(game, 'a').json.get('slot'), 2)         # known by his key without naming the place
        # what a host sent before: his place stays taken for good
        game = game_of(None)
        first = come(game, 'a')
        self.leave(game, first.json['ticket'])
        self.assertEqual(come(game, 'b', ip=OTHER_IP).json['slot'], 3)
        self.assertError(come(game, 'a', slot=2), 409, 'full')

    def test_an_ordinary_game_still_takes_nobody_after_its_start(self):
        game = self.host_game(players_max=2)
        self.assertEqual(game['rejoin_slots'], 1)
        two = self.join(game).json
        self.started(game)
        self.leave(game, two['ticket'])
        self.assertError(self.join_slot(game, 2), 409, 'started')

    def test_bad_rejoin_slots_are_refused(self):
        for slots in ([1], [2, 2], [4], ['2']):
            answer = self.call('POST', '/api/v1/games', {'name': 'J', 'public': True, 'release': RELEASE, 'players_max': 3,
                                                         'session_sha256': 'c' * 64, 'open_slots': [], 'want': 'relay',
                                                         'direct': None, 'lan': None, 'rejoin_slots': slots}, ip=HOST_IP)
            self.assertError(answer, 400, 'bad_request')


class VirtualLanPathTests(MasterCase):
    """docs/NETPLAY.md "The connection path": direct, else the host's relay over a virtual LAN when every joiner proved
    it reaches the host there before the start, else this server's relay."""
    VLAN = {'candidates': ['25.10.20.30', '100.101.102.103'], 'udp_port': 47000, 'tcp_port': 47001, 'kinds': ['hamachi']}

    def started(self, game, reached, players=2, ips=(PLAYER_IP, OTHER_IP)):
        from master_support import recipe
        self.upload(game, 'play-recipe.json', recipe(players=players))
        tickets = []
        for ip in ips[:players - 1]:
            joined = self.join(game, ip=ip).json
            tickets.append(joined)
            self.call('POST', f'/api/v1/games/{game["game_id"]}/ready', {'ticket': joined['ticket']}, ip=ip)
        keys = [games.reach_key(joined['ticket']) for joined in tickets[:reached]]
        answer = self.call('POST', f'/api/v1/games/{game["game_id"]}/start', {'secret': game['secret'], 'reached': keys},
                           ip=HOST_IP)
        self.assertEqual(answer.status, 200, answer.body)
        return answer.json, self.lobby(game, tickets[0]['ticket'], ip=PLAYER_IP).json['start'], tickets

    def test_the_join_answer_carries_the_hosts_virtual_lan_never_the_lookup(self):
        game = self.host_game(want='auto', vlan=dict(self.VLAN, candidates=['25.10.20.30', '10.147.17.5']))
        joined = self.join(game).json
        self.assertEqual(joined['vlan']['candidates'], ['25.10.20.30'])   # a site range never leaves the site
        self.assertEqual((joined['vlan']['udp_port'], joined['vlan']['tcp_port']), (47000, 47001))
        looked = self.call('GET', f'/api/v1/codes/{game["code"]}', ip=PLAYER_IP).json
        self.assertNotIn('25.10.20.30', str(looked))
        self.assertNotIn('25.10.20.30', str(self.call('GET', '/api/v1/games', ip=PLAYER_IP).json))

    def test_a_site_range_address_of_a_virtual_lan_adapter_is_kept(self):
        # one kind per candidate (a host since 16 Dec): a site-range address beside a named adapter kind is a virtual
        # LAN's (ZeroTier on 10.147/16); beside 'other' (the test switch) or without paired kinds it is never kept
        vlan = dict(self.VLAN, candidates=['25.10.20.30', '10.147.17.5', '192.168.1.20'],
                    kinds=['hamachi', 'zerotier', 'other'])
        self.assertEqual(self.join(self.host_game(want='auto', vlan=vlan)).json['vlan']['candidates'],
                         ['25.10.20.30', '10.147.17.5'])
        self.assertEqual(games.parse_vlan(dict(vlan, kinds=['zerotier', 'zerotier']))['candidates'], ['25.10.20.30'])
        self.assertEqual(games.parse_vlan(dict(vlan, kinds=['hamachi', 'bogus', 'zerotier']))['candidates'],
                         ['25.10.20.30', '192.168.1.20'])
        self.assertIsNone(games.parse_vlan(dict(vlan, candidates=['10.147.17.5'], kinds=['other'])))
        self.assertIsNone(games.parse_vlan(dict(vlan, candidates=['127.0.0.1'], kinds=['zerotier'])))

    def test_every_joiner_proved_runs_on_the_hosts_relay(self):
        game = self.host_game(want='auto', players_max=3, vlan=self.VLAN)
        answer, start, _ = self.started(game, reached=2, players=3)
        self.assertEqual((answer['mode'], start['mode'], start['path']), ('direct', 'direct', 'vlan'))
        self.assertEqual(start['relay']['port'], 47000)
        self.assertTrue(any('started: direct (vlan)' in line for line in self.logs))

    def test_one_joiner_without_proof_runs_everyone_on_the_servers_relay(self):
        game = self.host_game(want='auto', players_max=3, vlan=self.VLAN)
        answer, start, _ = self.started(game, reached=1, players=3)
        self.assertEqual((answer['mode'], start['mode']), ('relay', 'relay'))
        self.assertNotIn('path', start)

    def test_a_key_of_nobody_or_bad_fields_change_nothing(self):
        game = self.host_game(want='auto', vlan=self.VLAN)
        from master_support import recipe
        self.upload(game, 'play-recipe.json', recipe())
        joined = self.join(game).json
        self.call('POST', f'/api/v1/games/{game["game_id"]}/ready', {'ticket': joined['ticket']}, ip=PLAYER_IP)
        answer = self.call('POST', f'/api/v1/games/{game["game_id"]}/start',
                           {'secret': game['secret'], 'reached': ['0' * 32, 'not hex', 7]}, ip=HOST_IP)
        self.assertEqual(answer.json['mode'], 'relay')

    def test_want_relay_and_a_host_without_vlan_keep_the_servers_relay(self):
        for fields in ({'want': 'relay', 'vlan': self.VLAN}, {'want': 'auto'}, {'want': 'auto', 'vlan': {'candidates': 'x'}}):
            with self.subTest(fields=fields):
                game = self.host_game(**fields)
                answer, start, _ = self.started(game, reached=1)
                self.assertEqual(answer['mode'], 'relay')

    def test_the_probe_passed_stays_plain_direct(self):
        game = self.host_game(want='auto', vlan=self.VLAN, direct={'udp_port': 47000, 'tcp_port': 47001})
        with unittest.mock.patch.object(self.master, 'probe_passed', return_value=True):
            answer, start, _ = self.started(game, reached=1)
        self.assertEqual(answer['mode'], 'direct')
        self.assertNotIn('path', start)


class VirtualLanPathOffTests(MasterCase):
    options = {'vlan_path': False}

    def test_off_switch_gives_no_addresses_and_keeps_the_relay(self):
        game = self.host_game(want='auto', vlan=VirtualLanPathTests.VLAN)
        from master_support import recipe
        self.upload(game, 'play-recipe.json', recipe())
        joined = self.join(game).json
        self.assertNotIn('vlan', joined)
        self.call('POST', f'/api/v1/games/{game["game_id"]}/ready', {'ticket': joined['ticket']}, ip=PLAYER_IP)
        answer = self.call('POST', f'/api/v1/games/{game["game_id"]}/start',
                           {'secret': game['secret'], 'reached': [games.reach_key(joined['ticket'])]}, ip=HOST_IP)
        self.assertEqual(answer.json['mode'], 'relay')


class CustomStartCardTest(MasterCase):
    """17 Dec (custom starts): a joiner's ready carries its custom start card; the host's lobby rows give it whole, the
    other players' rows its name only; an older launcher's ready (no field) changes nothing; too big or not an object: 400."""

    CARD = {'card': 1, 'name': 'Paranid fighter', 'base': 'custom_creative', 'xml': '<gamestart/>', 'sha256': '0' * 64,
            'dropped': []}

    def ready(self, game, ticket, **fields):
        return self.call('POST', f'/api/v1/games/{game["game_id"]}/ready', {'ticket': ticket, **fields}, ip=PLAYER_IP)

    def test_the_host_gets_the_card_the_others_its_name(self):
        game = self.host_game(players_max=3)
        second = self.join(game).json
        third = self.join(game, ip=OTHER_IP).json
        self.assertEqual(self.ready(game, second['ticket'], card=self.CARD).status, 200)
        host = self.lobby(game, game['host_ticket']).json
        self.assertTrue(host['cards'])
        row = next(p for p in host['players'] if p['slot'] == second['slot'])
        self.assertEqual(row['card'], self.CARD)
        self.assertEqual(row['card_name'], 'Paranid fighter')
        other = self.lobby(game, third['ticket'], ip=OTHER_IP).json
        row = next(p for p in other['players'] if p['slot'] == second['slot'])
        self.assertEqual(row['card_name'], 'Paranid fighter')
        self.assertNotIn('card', row)
        self.assertTrue(all('card_name' not in p for p in other['players'] if p['slot'] != second['slot']))

    def test_a_ready_without_the_field_keeps_the_card_and_null_drops_it(self):
        game = self.host_game()
        second = self.join(game).json
        self.ready(game, second['ticket'], card=self.CARD)
        self.ready(game, second['ticket'], ready=False)   # an older launcher's unready / ready: no 'card' field
        rows = self.lobby(game, game['host_ticket']).json['players']
        self.assertEqual(next(p for p in rows if p['slot'] == second['slot'])['card'], self.CARD)
        self.ready(game, second['ticket'], card=None)
        rows = self.lobby(game, game['host_ticket']).json['players']
        self.assertTrue(all('card' not in p and 'card_name' not in p for p in rows))

    def test_a_card_too_big_or_not_an_object_is_refused(self):
        game = self.host_game()
        second = self.join(game).json
        self.assertError(self.ready(game, second['ticket'], card='<gamestart/>'), 400, 'bad_request')
        big = dict(self.CARD, xml='x' * games.CARD_MAX_BYTES)
        self.assertError(self.ready(game, second['ticket'], card=big), 400, 'bad_request')
        self.assertEqual(self.ready(game, second['ticket'], card=dict(self.CARD, xml='x' * 60000)).status, 200)

    def test_an_older_launcher_ready_still_works(self):
        game = self.host_game()
        second = self.join(game).json
        self.assertEqual(self.ready(game, second['ticket']).status, 200)
        rows = self.lobby(game, game['host_ticket']).json['players']
        self.assertTrue(all('card' not in p for p in rows))

    def test_a_session_made_again_before_the_start_unreadies_the_joiners_and_lists_its_files(self):
        game = self.host_game(players_max=3)
        second = self.join(game).json
        third = self.join(game, ip=OTHER_IP).json
        self.upload(game, 'session.json', b'{"x": 1}')
        files = self.lobby(game, second['ticket']).json['files']
        self.assertEqual(files['session.json']['sha256'], hashlib.sha256(b'{"x": 1}').hexdigest())
        self.ready(game, second['ticket'], card=self.CARD)
        self.call('POST', f'/api/v1/games/{game["game_id"]}/ready', {'ticket': third['ticket']}, ip=OTHER_IP)
        self.upload(game, 'session.json', b'{"x": 1}')   # the same bytes again: nobody is made unready
        rows = self.lobby(game, game['host_ticket']).json['players']
        self.assertTrue(all(p['ready'] for p in rows if not p['host']))
        self.upload(game, 'session.json', b'{"x": 2}')   # made again (the players' own starts): every joiner unready
        answer = self.lobby(game, second['ticket']).json
        self.assertTrue(all(not p['ready'] for p in answer['players'] if not p['host']))
        self.assertEqual(answer['files']['session.json']['sha256'], hashlib.sha256(b'{"x": 2}').hexdigest())
        host = next(p for p in self.lobby(game, game['host_ticket']).json['players'] if p['slot'] == second['slot'])
        self.assertEqual(host['card'], self.CARD)   # the card stays: the ready again needs no new card

    def test_a_ready_joiners_silence_counts_from_the_new_session_on(self):
        game = self.host_game(players_max=3)
        body = {'release': RELEASE, 'beat_s': 6}
        second = self.call('POST', f'/api/v1/games/{game["game_id"]}/join', body).json
        third = self.call('POST', f'/api/v1/games/{game["game_id"]}/join', body, ip=OTHER_IP).json
        self.upload(game, 'session.json', b'{"x": 1}')
        self.assertEqual(self.ready(game, second['ticket']).status, 200)
        players = self.master.games[game['game_id']].players
        for player in (players[second['slot']], players[third['slot']]):
            player.seen -= 16   # allowed: a ready one asks the lobby every 25 s, the other has 18 s
        self.upload(game, 'session.json', b'{"x": 2}')
        now = time.monotonic()
        self.assertLess(now - players[second['slot']].seen, 5)      # was ready: its 18 s begin with the new session
        self.assertGreater(now - players[third['slot']].seen, 15)   # was not: nothing new for it
        self.assertFalse(players[second['slot']].ready)

    def test_the_real_client_sends_its_card_and_an_old_master_answer_gives_the_notice(self):
        from lockstep.launcher import customstarts, masterclient, netjoin
        client = masterclient.MasterClient(f'http://127.0.0.1:{self.port}', timeout=10)
        game = client.create_game('Cards', True, RELEASE, 2, 'c' * 64, open_slots=(), want='auto')
        joined = client.join(game['game_id'], RELEASE)
        client.ready(game['game_id'], joined['ticket'], card=self.CARD)
        answer = client.lobby(game['game_id'], game['host_ticket'], wait=0)
        self.assertTrue(answer['cards'])
        self.assertEqual(next(p for p in answer['players'] if p['slot'] == joined['slot'])['card'], self.CARD)
        logged = []
        job = netjoin.JoinJob.__new__(netjoin.JoinJob)
        job.flow = type('Flow', (), {'log': staticmethod(logged.append)})()
        self.assertIsNone(job.lobby_cards_notice(answer))   # no card sent: nothing to say
        job.card_sent = self.CARD['sha256']
        self.assertIsNone(job.lobby_cards_notice(answer))   # a master since 17 Dec
        old = {k: v for k, v in answer.items() if k != 'cards'}
        self.assertEqual(job.lobby_cards_notice(old), customstarts.OLD_MASTER_NOTICE)
        self.assertIsNone(job.lobby_cards_notice(old))      # once