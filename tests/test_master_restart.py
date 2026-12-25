"""The games over a restart of the server (keep.py; docs/NETPLAY.md "A restart of the server"). The server is stopped and
started again in this process, with the same data folder and the same port; no launcher and no X4 is started."""
import dataclasses
import json
import os
import stat
import threading
import time
import unittest

from master_support import HOST_IP, OTHER_IP, PLAYER_IP, RELEASE, MasterCase, recipe, sha256
from lockstep.master import games, keep, server
from lockstep.master.limits import MasterLimits

SAVE = b'the session save ' * 1000


class RestartCase(MasterCase):
    def restart(self, close=True, between=None, **limits):
        """The server stops (close=False: it is killed, nothing of its stop runs) and starts again."""
        options = dataclasses.replace(self.master.options, http_port=self.port)
        if limits:
            options = dataclasses.replace(options, limits=dataclasses.replace(options.limits, **limits))
        if close:
            self.master.close()
        else:
            self.master.stopping.set()
            self.master.http.shutdown()
            self.master.http.server_close()
            self.master.echo.close()
        if between:
            between()
        self.logs.clear()
        self.master = server.Master(options, log=self.logs.append).start()

    def session(self, game, players=2, open_slots=()):
        for name, data in (('session-save.xml.gz', SAVE), ('session.json', b'{}'),
                           ('play-recipe.json', recipe(players=players, open_slots=open_slots))):
            self.assertEqual(self.upload(game, name, data).status, 200)

    def direct_game(self, players=3, open_slots=(3,), **fields):
        """A running game on the host's own relay: the host and player 2, slot 3 open."""
        ports = {'udp_port': 47000, 'tcp_port': 47000}
        self.master.probes[HOST_IP] = {(47000, 47000): (('tcp', 'udp'), time.monotonic())}
        game = self.host_game(players_max=players, open_slots=list(open_slots), want='direct', direct=ports,
                              session_sha256=sha256(SAVE), **fields)
        self.session(game, players, open_slots)
        joined = self.join(game, code=game['code']).json
        self.call('POST', f'/api/v1/games/{game["game_id"]}/ready', {'ticket': joined['ticket']}, ip=PLAYER_IP)
        answer = self.call('POST', f'/api/v1/games/{game["game_id"]}/start', {'secret': game['secret']}, ip=HOST_IP)
        self.assertEqual((answer.status, answer.json.get('mode')), (200, 'direct'), answer.body)
        return game, joined

    def heartbeat(self, game, ticket=None, ip=HOST_IP, tick=9000):
        body = {'tick': tick, 'state': 'running', **({'ticket': ticket} if ticket else {'secret': game['secret']})}
        return self.call('POST', f'/api/v1/games/{game["game_id"]}/heartbeat', body, ip=ip)

    def file(self):
        return self.data / keep.NAME


class RunningGameTests(RestartCase):
    def test_a_direct_game_goes_on_over_a_restart(self):
        game, joined = self.direct_game()
        before = self.lobby(game, joined['ticket'], ip=PLAYER_IP).json
        self.restart()
        self.assertEqual(self.heartbeat(game).status, 200)
        self.assertEqual(self.heartbeat(game, joined['ticket'], PLAYER_IP).status, 200)
        after = self.lobby(game, joined['ticket'], ip=PLAYER_IP).json
        for key in ('state', 'start', 'slot', 'files'):
            self.assertEqual(after.get(key), before.get(key), key)
        self.assertEqual([p['slot'] for p in after['players']], [p['slot'] for p in before['players']])

    def test_a_friend_joins_with_the_code_after_the_restart_and_gets_the_session(self):
        game, _ = self.direct_game(public=False)
        self.restart()
        found = self.call('GET', f'/api/v1/codes/{game["code"]}?release={RELEASE}', ip=OTHER_IP).json
        self.assertEqual((found['game_id'], found['public']), (game['game_id'], False))
        self.assertEqual(self.call('GET', '/api/v1/games').json['games'], [])   # a private game stays private
        joined = self.join(game, ip=OTHER_IP, code=game['code'])
        self.assertEqual((joined.status, joined.json['slot']), (200, 3), joined.body)
        got = self.call('GET', f'/api/v1/games/{game["game_id"]}/files/session-save.xml.gz', ip=OTHER_IP,
                        headers={'X-X4MP-Auth': joined.json['ticket']})
        self.assertEqual((got.status, got.body), (200, SAVE))

    def test_a_private_games_code_is_still_needed(self):
        game, _ = self.direct_game(public=False)
        self.restart()
        self.assertGreaterEqual(self.join(game, ip=OTHER_IP).status, 400)

    def test_a_resync_after_the_restart_keeps_the_code(self):
        game, _ = self.direct_game()
        self.restart()
        answer = self.call('POST', f'/api/v1/games/{game["game_id"]}/resync', {'secret': game['secret'], 'info': '2,100,100,' + 'a' * 16},
                           ip=HOST_IP)
        self.assertEqual(answer.status, 200, answer.body)
        self.call('DELETE', f'/api/v1/games/{game["game_id"]}', {'secret': game['secret']}, ip=HOST_IP)
        again = self.host_game(continues={'game_id': game['game_id'], 'secret': game['secret']})
        self.assertEqual(again['code'], game['code'])

    def test_a_public_game_is_in_the_list_again(self):
        game, _ = self.direct_game(name='Friday')
        self.restart()
        self.assertEqual([(one['game_id'], one['name']) for one in self.call('GET', '/api/v1/games').json['games']],
                         [(game['game_id'], 'Friday')])

    def test_two_restarts_and_the_room_for_files_is_counted_once(self):
        game, _ = self.direct_game()
        used = self.master.budget.used
        self.restart()
        self.restart()
        self.assertEqual(self.master.budget.used, used)
        self.assertEqual(self.heartbeat(game).status, 200)
        self.call('DELETE', f'/api/v1/games/{game["game_id"]}', {'secret': game['secret']}, ip=HOST_IP)
        self.assertEqual(self.master.budget.used, 0)
        self.assertEqual(list(self.master.games_dir.iterdir()), [])

    def test_a_game_whose_host_is_gone_ends_as_ever(self):
        game, _ = self.direct_game()
        self.restart(heartbeat_s=0.5)
        time.sleep(2.2)
        self.assertError(self.heartbeat(game), 404, 'not_found')
        self.assertEqual(self.call('GET', '/api/v1/games').json['games'], [])

    def test_a_killed_server_knows_who_came_and_went_seconds_before(self):
        game, second = self.direct_game()
        third = self.join(game, ip=OTHER_IP).json
        time.sleep(2.5)                             # no write is asked for: the housekeeping sees that somebody came
        self.restart(close=False)
        self.assertEqual(self.heartbeat(game).status, 200)
        self.assertEqual(self.heartbeat(game, third['ticket'], OTHER_IP).status, 200)
        self.call('POST', f'/api/v1/games/{game["game_id"]}/leave', {'ticket': third['ticket']}, ip=OTHER_IP)
        time.sleep(2.5)
        self.restart(close=False)
        self.assertEqual(self.heartbeat(game, second['ticket'], PLAYER_IP).status, 200)
        self.assertError(self.heartbeat(game, third['ticket'], OTHER_IP), 403, 'forbidden')
        self.call('DELETE', f'/api/v1/games/{game["game_id"]}', {'secret': game['secret']}, ip=HOST_IP)
        time.sleep(2.5)
        self.restart(close=False)
        self.assertEqual(self.master.games, {})


class LobbyTests(RestartCase):
    def test_a_lobby_goes_on_and_starts(self):
        self.master.probes[HOST_IP] = {(47000, 47000): (('tcp', 'udp'), time.monotonic())}
        game = self.host_game(want='direct', direct={'udp_port': 47000, 'tcp_port': 47000}, session_sha256=sha256(SAVE))
        self.session(game)
        joined = self.join(game).json
        self.restart()   # the host's launcher does not probe again: its passed probe is kept
        self.call('POST', f'/api/v1/games/{game["game_id"]}/ready', {'ticket': joined['ticket']}, ip=PLAYER_IP)
        self.call('POST', f'/api/v1/games/{game["game_id"]}/start', {'secret': game['secret']}, ip=HOST_IP)
        answer = self.lobby(game, joined['ticket'], ip=PLAYER_IP).json
        self.assertEqual((answer['state'], answer['start']['mode']), ('started', 'direct'))

    def test_a_probe_grows_old_over_a_restart(self):
        self.host_game()
        self.master.probes = {HOST_IP: {(47000, 47001): (True, time.monotonic() - 100)}}
        self.restart(between=lambda: time.sleep(1))
        reached, at = self.master.probes[HOST_IP][(47000, 47001)]
        self.assertIs(reached, True)
        self.assertGreater(time.monotonic() - at, 101)
        self.assertEqual(keep.probes_back([None, [], ['a', [1], True, 0], ['b', [1, 2], True, 'x'], 7], 0, 0).get('b', {}), {})

    def test_a_poll_that_saw_more_than_the_file_has_is_answered_at_once(self):
        game = self.host_game()
        self.assertTrue(self.master.keep_games())
        self.join(game)                      # after the last write: a killed server's file does not have this player
        seen = self.lobby(game, game['host_ticket'], ip=HOST_IP).json['stamp']
        self.restart(close=False)
        began = time.monotonic()
        answer = self.lobby(game, game['host_ticket'], seen, 20, HOST_IP).json
        self.assertLess(time.monotonic() - began, 3)
        self.assertEqual([player['slot'] for player in answer['players']], [1])

    def test_a_waiting_poll_is_answered_as_the_server_stops(self):
        game = self.host_game()
        got = []
        stamp = self.lobby(game, game['host_ticket'], ip=HOST_IP).json['stamp']
        waiting = threading.Thread(target=lambda: got.append(self.lobby(game, game['host_ticket'], stamp, 20, HOST_IP).json))
        waiting.start()
        time.sleep(0.5)
        began = time.monotonic()
        self.restart()
        waiting.join(10)
        self.assertLess(time.monotonic() - began, 9)
        self.assertEqual(got[0]['state'], 'lobby')


class RelayedGameTests(RestartCase):
    def test_a_game_on_the_servers_relay_ends_and_its_code_waits_for_its_resync(self):
        game = self.host_game(session_sha256=sha256(SAVE))
        self.session(game)
        joined = self.join(game).json
        self.call('POST', f'/api/v1/games/{game["game_id"]}/ready', {'ticket': joined['ticket']}, ip=PLAYER_IP)
        self.call('POST', f'/api/v1/games/{game["game_id"]}/start', {'secret': game['secret']}, ip=HOST_IP)
        relay = self.master.games[game['game_id']].relay
        self.assertIsNotNone(relay)
        said = []
        self.restart(between=lambda: said.extend(self.logs))
        self.assertTrue(any('1 games ended with their relays here, their codes wait' in line for line in said), said[-3:])
        self.assertError(self.heartbeat(game), 404, 'not_found')
        self.assertEqual(self.lobby(game, joined['ticket'], ip=PLAYER_IP).json['state'], 'ended')
        self.assertError(self.call('GET', f'/api/v1/codes/{game["code"]}', ip=OTHER_IP), 404, 'not_found')
        again = self.host_game(continues={'game_id': game['game_id'], 'secret': game['secret']})
        self.assertEqual(again['code'], game['code'])
        self.assertFalse((self.master.games_dir / game['game_id']).exists())


class FileTests(RestartCase):
    def test_a_broken_file_never_stops_the_server(self):
        self.direct_game()
        whole = []

        def spoil(change):
            def run():
                if not whole:
                    whole.append(self.file().read_bytes())
                self.file().write_bytes(change(whole[0]))
            return run
        for change in (lambda b: b[:len(b) // 2], lambda b: b'', lambda b: b'\xff\x00' * 50, lambda b: b.replace(b'lobby', b'lobbx')
                       if b'lobby' in b else b.replace(b'started', b'startex'), lambda b: b.split(b'\n')[0], lambda b: b'[]\n[]'):
            self.restart(between=spoil(change))
            self.assertEqual(self.call('GET', '/api/v1/health').status, 200)
            self.assertEqual(self.master.games, {})
            self.assertEqual(list(self.master.games_dir.iterdir()), [])
            self.host_game()   # and it takes games
            self.master.games.clear()

    def test_one_bad_game_is_left_out_and_the_others_are_back(self):
        good, _ = self.direct_game()
        rows = [json.loads(keep.record(game, time.monotonic())) for game in self.master.games.values()]
        bad = [dict(rows[0], game=dict(rows[0]['game'], **change)) for change in
               ({'game_id': '../../etc'}, {'secret': 'x'}, {'code': 'nothing'}, {'state': 'odd'}, {'name': {'odd': 1}})]
        bad += [dict(rows[0], files=[['session.json', '../../../secret', 2, 'a' * 64]]), dict(rows[0], players=[{}]), {}, None, rows[0]]
        self.restart(between=lambda: keep.write(self.data, [json.dumps(one) for one in bad[:-1] + rows + [bad[-1]]] + ['{', 7],
                                                    time.time()))
        self.assertEqual(list(self.master.games), [good['game_id']])
        self.assertTrue(any(line.endswith(f'{len(bad) + 2} could not be read back') for line in self.logs), self.logs)

    def test_a_missing_or_shorter_file_of_the_session_leaves_the_game_out(self):
        game, _ = self.direct_game()

        def cut():
            for path in (self.master.games_dir / game['game_id'] / 'files').iterdir():
                path.write_bytes(b'')
        self.restart(between=cut)
        self.assertEqual(self.master.games, {})

    def test_old_games_are_not_read_back(self):
        self.direct_game()
        self.restart(between=lambda: time.sleep(0.3), keep_games_s=0.1)
        self.assertEqual(self.master.games, {})

    def test_the_file_is_the_services_alone_and_no_log_names_anybody(self):
        game, joined = self.direct_game(name='Friday')
        logs = []
        self.restart(between=lambda: logs.extend(self.logs[-1:]))   # its last words; a join's line names its address as ever
        if os.name == 'posix':
            self.assertEqual(stat.S_IMODE(self.file().stat().st_mode), 0o600)
        text = '\n'.join(logs + self.logs)
        self.assertIn('1 games go on and are kept for the next start', text)
        self.assertIn('1 games go on from before the restart', text)
        for secret in (game['secret'], game['code'], game['host_ticket'], joined['ticket'], HOST_IP, PLAYER_IP, 'Friday'):
            self.assertNotIn(secret, text)

    def test_a_folder_that_cannot_be_written_is_said_once_and_the_server_goes_on(self):
        self.host_game()
        write, keep.write = keep.write, lambda *_: (_ for _ in ()).throw(OSError('full'))
        try:
            self.assertFalse(self.master.keep_games())
            self.assertFalse(self.master.keep_games())
        finally:
            keep.write = write
        self.assertEqual(sum('could not be written' in line for line in self.logs), 1)
        self.assertTrue(self.master.keep_games())

    def test_one_game_that_cannot_be_written_keeps_nobody_else_out(self):
        first = self.host_game(ip='203.0.113.1')
        odd = self.host_game(ip='203.0.113.2')
        last = self.host_game(ip='203.0.113.3')
        deep = []
        for _ in range(100000):
            deep = [deep]
        self.master.games[odd['game_id']].manifest = {'deep': deep}   # (a launcher cannot send it: the next test)
        self.assertTrue(self.master.keep_games())
        self.assertTrue(self.master.keep_games())
        self.assertEqual(sum('cannot be written (RecursionError)' in line for line in self.logs), 1, self.logs)
        self.restart(close=False)
        self.assertEqual(set(self.master.games), {first['game_id'], last['game_id']})
        self.master.games[last['game_id']].manifest = {'odd': object()}
        said = []
        self.restart(between=lambda: said.extend(self.logs))         # the stop goes to its end, too
        self.assertIn('master: stopped; 1 games go on and are kept for the next start', said)
        self.assertEqual(set(self.master.games), {first['game_id']})
        while deep:
            deep = deep.pop()        # (taken apart from outside: Python's own clean-up of it would go as deep)

    def test_a_stop_goes_to_its_end_whatever_the_writing_does(self):
        self.host_game()
        write, keep.write = keep.write, lambda *_: (_ for _ in ()).throw(RuntimeError('odd'))
        try:
            self.master.close()
        finally:
            keep.write = write
        self.assertIn('COULD NOT BE KEPT', self.logs[-1])

    def test_data_thousands_of_levels_deep_is_refused(self):
        def nested(levels):
            value = 1
            for _ in range(levels):
                value = [value]
            return {'deep': value}
        self.assertTrue(games.flat(nested(games.JSON_LEVELS_MAX - 1)))
        self.assertFalse(games.flat(nested(games.JSON_LEVELS_MAX)))
        for parse in (games.parse_manifest, games.card_of):
            self.assertEqual(parse(nested(5)), nested(5))
            with self.assertRaises(games.BadRequest):
                parse(nested(900))
        body = {'name': 'Test game', 'public': True, 'release': RELEASE, 'players_max': 2, 'session_sha256': 'c' * 64,
                'open_slots': [], 'want': 'relay', 'direct': None, 'lan': None, 'manifest': nested(900)}
        self.assertError(self.call('POST', '/api/v1/games', body, ip=HOST_IP), 400, 'bad_request')

    def test_every_field_of_a_game_is_written_or_named(self):
        """A field added to games.Game or games.Player later is carried over by itself, when JSON can hold it."""
        self.direct_game()
        game = next(iter(self.master.games.values()))
        game.gone_slots, game.slot_names, game.new_slots = {4, 2}, {2: 'A', 3: 'B'}, (3,)
        game.vacated_slots, game.away = {2: time.monotonic() - 5}, {2: ({'what': 'load'}, time.monotonic() - 7)}
        now = time.monotonic()
        back = keep.restore(keep.record(game, now), now, lambda: threading.Condition(), self.master.games_dir)
        for field in dataclasses.fields(games.Game):
            if field.name not in keep.GAME_NOT:
                ahead = keep.STAMP_AHEAD if field.name == 'stamp' else 0
                self.assertEqual(getattr(back, field.name), getattr(game, field.name) + ahead if ahead else getattr(game, field.name),
                                 field.name)
        for field in dataclasses.fields(games.Player):
            if field.name not in keep.PLAYER_NOT:
                self.assertEqual([getattr(p, field.name) for p in back.players.values()],
                                 [getattr(p, field.name) for p in game.players.values()], field.name)
        self.assertAlmostEqual(back.vacated_slots[2], game.vacated_slots[2], places=3)
        self.assertEqual(back.away[2][0], {'what': 'load'})
        self.assertEqual({name: (one.path, one.size, one.sha256) for name, one in back.files.items()},
                         {name: (one.path, one.size, one.sha256) for name, one in game.files.items()})


if __name__ == '__main__':
    unittest.main()
