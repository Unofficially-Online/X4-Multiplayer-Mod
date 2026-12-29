"""The waiting room of a running game (waitroom.py) against the real lobby server on 127.0.0.1 and the real client, 27 Dec
2026. While a game runs its code leads to a room where friends wait; the next round takes the code over. No X4 runs."""
import sys
import threading
import time
import unittest
from pathlib import Path
from unittest import mock

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / 'src'))
sys.path.insert(0, str(Path(__file__).resolve().parent))
from lockstep.launcher import customstarts, masterclient, netjoin, netkit, netlobby, netplay, savedgames, waitroom  # noqa: E402
from lockstep.master.limits import MasterLimits  # noqa: E402
import netplay_fakes as fakes  # noqa: E402
import test_launcher_netplay as flows  # noqa: E402
from master_support import RELEASE, MasterCase  # noqa: E402

FAST = dict(requests_per_s=500, requests_burst=2000, creates_per_minute=600, joins_per_minute=600, codes_per_minute=6000)
BEN, MIA = savedgames.name_key('Ben'), savedgames.name_key('Mia')


class Base(MasterCase):
    hook, limits = False, MasterLimits(**FAST)
    PLAYERS, KEYS = 2, {'2': BEN}

    def setUp(self):
        super().setUp()
        self.said, self.codes = [], []
        self.client = masterclient.MasterClient(f'http://127.0.0.1:{self.port}', timeout=10)
        self.running = self.client.create_game('Friday', False, RELEASE, self.PLAYERS, 'c' * 64, want='relay')

    def room(self, client=None, **fields):
        room = waitroom.WaitRoom(master=client or self.client, errors=(masterclient.MasterError, OSError), running=self.running, name='Friday',
                                 public=False, release=RELEASE, manifest={'mode': 'coop'}, keys=self.KEYS, players=self.PLAYERS,
                                 on_code=self.codes.append, log=self.said.append, **fields)
        self.addCleanup(waitroom.settled)
        self.addCleanup(room.close)
        return room

    def opened(self, **fields):
        room = self.room(**fields)
        self.assertTrue(room.make(), self.said)
        return room

    def until(self, what, seconds=8):
        end = time.monotonic() + seconds
        while not what():
            self.assertLess(time.monotonic(), end, self.said)
            time.sleep(0.02)

    def look(self, code=None):
        try:
            return self.client.code(code or self.running['code'])
        except masterclient.MasterError as error:
            return error.status

    def friend(self, name, ready=True, start=None):
        found = self.look()
        joined = self.client.join(found['game_id'], RELEASE, code=self.running['code'], name=name, name_key=savedgames.name_key(name))
        if ready:
            self.client.ready(found['game_id'], joined['ticket'], card=customstarts.pick_card(start) if start else None)
        return joined

    def next_round(self, continues, players=3):
        return self.client.create_game('Friday', False, RELEASE, players, 'd' * 64, want='relay', continues=continues)


class Waiting(Base):
    def test_a_friend_waits_under_the_games_own_code(self):
        self.assertFalse(waitroom.is_room(self.look()))
        room = self.opened()
        found = self.look()
        self.assertEqual((found['game_id'], waitroom.is_room(found), found['state']), (room.game['game_id'], True, 'lobby'))
        joined = self.friend('Tom')
        self.assertTrue(joined['session_pending'])
        self.assertTrue(joined['manifest']['waiting_room'])
        self.until(lambda: [one for one in room.friends() if one['ready']])
        self.assertEqual([(one['name'], one['slot'], one['known']) for one in room.friends()], [('Tom', 3, 0)])
        self.assertEqual(len(self.master.games[self.running['game_id']].players), 1)   # the running game has not noticed

    def test_who_played_here_before_is_known_by_his_name(self):
        room = self.opened()
        self.friend('Ben')
        self.friend('Mia', ready=False)
        self.until(lambda: len(room.friends()) == 2)
        self.assertEqual([(one['name'], one['slot'], one['known'], one['ready']) for one in room.friends()],
                         [('Ben', 2, 2, True), ('Mia', 3, 0, False)])

    def test_a_player_without_a_name_keeps_his_place(self):
        self.KEYS = {}
        room = self.opened()
        self.assertEqual(self.friend('Tom')['slot'], 3)
        self.until(lambda: room.friends())
        self.assertEqual(room.friends()[0]['known'], 0)

    def test_who_played_here_before_is_known_in_another_place(self):
        room = self.opened()
        self.KEYS = {}
        rows = [{'slot': 2, 'name': 'Tom', 'ready': True}, {'slot': 5, 'name': 'Ben', 'ready': True}, {'slot': 6, 'name': 'Ben'}]
        with mock.patch.object(room, 'rows', lambda: rows):     # a room of eight places: Tom got the first free one
            self.assertEqual([(one['slot'], one['known']) for one in room.friends()], [(2, 0), (5, 2), (6, 0)])
            rows.append({'slot': 2, 'name': 'Ben', 'ready': True})
            del rows[0]
            self.assertEqual({one['slot']: one['known'] for one in room.friends()}, {2: 2, 5: 0, 6: 0})
        room.keys['1'] = room.keys['2']                         # a friend with the host's own name is not the host
        with mock.patch.object(room, 'rows', lambda: rows[:2]):
            self.assertNotIn(1, [one['known'] for one in room.friends()])

    def test_the_last_word_is_said_again_when_the_server_did_not_take_it(self):
        room = self.opened()
        joined = self.friend('Tom')
        with mock.patch.object(room.master, 'ready', side_effect=OSError('away')):
            room.take([joined['slot']])
            room.send_word()
            room.send_word()
        self.assertEqual(sum('do not hear' in line for line in self.said), 1)
        room.step()
        said = waitroom.host_says(self.client.lobby(room.game['game_id'], joined['ticket'], wait=0))
        self.assertTrue(waitroom.comes_in(said, joined['slot']), said)

    def test_a_friends_own_start_comes_along(self):
        room = self.opened(allowed=lambda: {'x4ep1_gamestart_discover': 'Explorer'})
        self.friend('Tom', start='x4ep1_gamestart_discover')
        self.friend('Mia', start='some_other_start')
        self.until(lambda: len(room.friends()) == 2 and all(one['ready'] for one in room.friends()))
        self.assertEqual({one['name']: one['start'] for one in room.friends()}, {'Tom': 'x4ep1_gamestart_discover', 'Mia': ''})

    def test_a_friend_who_is_sent_away_is_gone(self):
        room = self.opened()
        joined = self.friend('Tom')
        self.until(lambda: room.friends())
        room.send_away(joined['slot'])
        self.until(lambda: not room.friends())
        with self.assertRaises(masterclient.MasterError) as refused:
            self.client.lobby(room.game['game_id'], joined['ticket'], wait=0)
        self.assertEqual(refused.exception.code, 'removed')

    def test_places_of_players_who_are_away_count(self):
        self.PLAYERS = 7
        self.assertEqual(self.room().room_for(), 1)


class TheCode(Base):
    """The code goes from the running game to the room and on to the next round."""
    limits = MasterLimits(**FAST, ended_keep_s=0.2)

    def forgotten(self, game):
        self.client.delete(game['game_id'], game['secret'])
        self.until(lambda: game['game_id'] not in self.master.games)

    def test_the_next_round_takes_the_code_over(self):
        room = self.opened()
        self.friend('Tom')
        self.until(lambda: any(one['ready'] for one in room.friends()))
        self.client.resync(self.running['game_id'], self.running['secret'], '2:-:-:-')
        self.client.delete(self.running['game_id'], self.running['secret'])
        self.assertEqual([one['name'] for one in room.close()], ['Tom'])
        waitroom.settled()
        self.assertEqual(self.look(), 404)
        time.sleep(0.5)                             # longer than the server keeps an ended game that was not told to wait
        new = self.next_round(room.holder())
        self.assertEqual((new['code'], self.look()['game_id']), (self.running['code'], new['game_id']))

    def test_a_host_who_plays_alone_whose_first_game_is_forgotten(self):
        self.client.resync(self.running['game_id'], self.running['secret'], '2:-:-:-')
        room = self.opened()
        self.client.delete(self.running['game_id'], self.running['secret'])
        self.assertEqual(self.look()['game_id'], room.game['game_id'])
        room.close()
        waitroom.settled()
        time.sleep(0.5)
        self.assertEqual(self.next_round(room.holder(), players=2)['code'], self.running['code'])

    def test_a_lost_room_is_made_again_under_the_same_code(self):
        room = self.opened()
        first = dict(room.game)
        self.client.delete(first['game_id'], first['secret'])
        self.until(lambda: room.watch.over())
        self.assertEqual(self.look(), 404)
        self.assertEqual(room.step(), waitroom.LOOK_S)
        self.assertNotEqual(room.game['game_id'], first['game_id'])
        self.assertEqual((self.look()['game_id'], room.game['code']), (room.game['game_id'], self.running['code']))
        self.assertEqual(self.codes, [])

    def test_a_room_with_another_code_is_thrown_away_until_the_game_is_back(self):
        self.forgotten(self.running)                # a server that was started again
        room = self.room()
        self.assertFalse(room.make())
        self.assertEqual([game for game in self.master.games.values() if game.state != 'ended'], [])
        self.assertIn('not free', ' '.join(self.said))
        self.running.update(self.client.create_game('Friday', False, RELEASE, 2, '0' * 64, want='relay'))   # HostJob.new_code
        self.assertTrue(room.make(), self.said)
        self.assertEqual(self.look()['game_id'], room.game['game_id'])

    def test_a_code_nobody_has_any_more_is_given_up_and_the_new_one_told(self):
        self.forgotten(self.running)
        room = self.room()
        tries = 0
        while not room.make():
            tries += 1
        self.assertEqual(tries, waitroom.OTHER_CODE_MAX)
        self.assertEqual(self.codes, [room.game['code']])
        self.assertEqual(self.look(room.game['code'])['game_id'], room.game['game_id'])


class NotTaken(Base):
    limits = MasterLimits(**FAST, games_per_ip=1)

    def test_a_server_that_takes_no_second_game_leaves_the_running_one_alone(self):
        room = self.room()
        self.assertEqual(room.step(), waitroom.AGAIN_S)
        self.assertEqual(room.step(), waitroom.AGAIN_S)
        self.assertEqual(sum('not open' in line for line in self.said), 1)
        self.assertEqual(self.look()['game_id'], self.running['game_id'])
        self.assertEqual((room.holder(), room.friends(), room.close()), (None, [], []))


class Closing(Base):
    def test_a_room_that_is_just_being_made_goes_too(self):
        held, asked = threading.Event(), threading.Event()

        class Slow(masterclient.MasterClient):
            def create_game(self, *args, **fields):
                made = super().create_game(*args, **fields)
                asked.set()
                held.wait(10)
                return made
        room = self.room(client=Slow(f'http://127.0.0.1:{self.port}', timeout=10)).start()
        self.assertTrue(asked.wait(5))
        room.close()
        self.assertFalse(room.gone.is_set())
        held.set()
        waitroom.settled()
        self.assertTrue(room.gone.is_set())
        self.assertEqual(self.look(), 404)
        self.assertEqual(self.next_round(room.holder())['code'], self.running['code'])


class FriendSide(flows.FlowCase):
    """A friend as a whole flow: into the room, out of it with everybody, into the next round."""
    RELEASE = RELEASE

    def setUp(self):
        super().setUp()
        self.server = MasterCase()
        self.server.hook, self.server.limits = False, MasterLimits(**FAST)
        self.server.setUp()
        self.addCleanup(self.server.tearDown)
        self.url = f'http://127.0.0.1:{self.server.port}'
        self.client = masterclient.MasterClient(self.url, timeout=10)
        self.running = self.client.create_game('Friday', False, RELEASE, 2, 'c' * 64, want='relay')
        self.said, self.rooms = [], []
        self.files = self.session_files(3)
        self.addCleanup(self.close_all)

    def close_all(self):
        for room in self.rooms:
            room.close()
        waitroom.settled()

    def room(self, running=None, players=2):
        room = waitroom.WaitRoom(master=self.client, errors=(masterclient.MasterError, OSError), running=running or self.running, name='Friday',
                                 public=False, release=RELEASE, manifest={'mode': 'coop'}, keys={'2': BEN}, players=players, log=self.said.append)
        self.rooms.append(room)
        self.assertTrue(room.make(), self.said)
        room.start()
        return room

    def comer(self, name='Tom', resync=False):
        net = netplay.Network(masterclient=masterclient, nat=fakes.FakeNat(), netifs=fakes.FakeNetifs([]), landisco=fakes.FakeLandisco())
        flow = self.flow(name, net, master_url=self.url)
        flow.chat_name = lambda: name
        flow.name_key = lambda: savedgames.name_key(name)
        if resync:
            flow.config.rejoin = {'role': 'join', 'game_id': self.running['game_id'], 'slot': 2, 'save_sha256': 'e' * 64}
        flow.request('JOINCODE|' + self.running['code'])
        return flow

    def words(self, flow):
        return ' '.join(flow.state.lines)

    def next_round(self, room, keys):
        """What the host does behind the session: the room closed, the next round's game made and its files sent."""
        room.take([one['slot'] for one in room.friends() if one['ready']])      # the save takes some seconds: the word is there long before the room goes
        self.assertTrue(fakes.wait_for(lambda: room.word_sent == (room.game['game_id'], room.word), 5))
        time.sleep(0.5)
        self.client.resync(self.running['game_id'], self.running['secret'], '2:-:-:-')
        self.client.delete(self.running['game_id'], self.running['secret'])
        taken = room.close()
        waitroom.settled()
        time.sleep(1.2)
        new = self.client.create_game('Friday', False, RELEASE, 3, 'c' * 64, want='relay', continues=room.holder(), slot_keys=keys)
        self.assertEqual(new['code'], self.running['code'])
        for name, path in netkit.upload_files(self.files, self.root / 'up').items():
            self.client.upload(new['game_id'], new['secret'], name, path)
        return new, taken

    def ready_in(self, game):
        rows = self.client.lobby(game['game_id'], game['host_ticket'], since=0, wait=0)['players']
        return [row['slot'] for row in rows if row.get('ready') and not row.get('host')]

    def test_he_waits_and_comes_into_the_next_round_by_himself(self):
        room = self.room()
        flow = self.comer()
        self.assertTrue(fakes.wait_for(lambda: [one for one in room.friends() if one['ready']], 15), flow.logs[-5:])
        self.assertTrue(fakes.wait_for(lambda: 'You are in its waiting room' in self.words(flow), 5), flow.state.lines)
        room.say('wait', 240)
        self.assertTrue(fakes.wait_for(lambda: 'in about 4 minutes' in self.words(flow), 10), flow.state.lines)
        new, taken = self.next_round(room, {'2': BEN, '3': savedgames.name_key('Tom')})
        self.assertEqual([one['name'] for one in taken], ['Tom'])
        self.assertTrue(fakes.wait_for(lambda: self.ready_in(new) == [3], 25), (flow.state.phase, flow.state.lines, flow.logs[-6:]))
        self.wait_phase(flow, 'waiting')
        self.assertNotIn('waiting room', self.words(flow))

    def test_one_who_was_not_ready_is_next_and_takes_no_place(self):
        room = self.room()
        ready = netjoin.JoinJob.ready
        with mock.patch.object(netjoin.JoinJob, 'ready', lambda job, game: None if game.get('room') else ready(job, game)):
            flow = self.comer()
            self.assertTrue(fakes.wait_for(lambda: room.friends(), 15), flow.logs[-5:])
            new, taken = self.next_round(room, {'2': BEN})
            self.assertEqual(taken, [])
            self.assertTrue(fakes.wait_for(lambda: 'You are next' in self.words(flow), 15), (flow.state.lines, flow.logs[-5:]))
            time.sleep(2)
            self.assertEqual(len(self.server.master.games[new['game_id']].players), 1)      # the others' round is left alone
            behind = self.room(running=new, players=3)
            self.assertTrue(fakes.wait_for(lambda: behind.friends(), 15), (flow.state.lines, flow.logs[-5:]))

    def test_a_host_who_leaves_is_not_waited_for_long(self):
        room = self.room()
        flow = self.comer()
        self.assertTrue(fakes.wait_for(lambda: [one for one in room.friends() if one['ready']], 15), flow.logs[-5:])
        with mock.patch.object(netjoin, 'ROOM_LOST_S', 3):
            self.client.delete(self.running['game_id'], self.running['secret'])
            room.close()
            self.assertTrue(fakes.wait_for(lambda: 'the host left, or the line broke' in self.words(flow), 10), flow.state.lines)
            self.wait_phase(flow, 'error', 15)
        self.assertIn('has ended', flow.state.lines[0])

    def test_one_who_is_not_let_in_is_told(self):
        room = self.room()
        flow = self.comer()
        self.assertTrue(fakes.wait_for(lambda: room.friends(), 15), flow.logs[-5:])
        room.send_away(room.friends()[0]['slot'])
        self.wait_phase(flow, 'error', 15)
        self.assertIn('did not let you in', flow.state.lines[0])

    def in_the_moment_he_gets_ready(self, end, there):
        room, ready, done = self.room(), netjoin.JoinJob.ready, []

        def late(job, game):
            if game.get('room') and not done and fakes.wait_for(lambda: room.friends(), 10):
                done.append(end(room))
            return ready(job, game)
        with mock.patch.object(netjoin.JoinJob, 'ready', late):
            flow = self.comer()
            self.assertTrue(fakes.wait_for(lambda: there(flow), 20), (flow.state.lines, flow.logs[-5:]))
        self.assertNotIn('did not take this player as ready', self.words(flow))

    def test_sent_away_in_the_moment_he_gets_ready(self):
        self.in_the_moment_he_gets_ready(lambda room: room.send_away(room.friends()[0]['slot']),
                                         lambda flow: 'did not let you in' in self.words(flow))

    def test_the_room_closes_in_the_moment_he_gets_ready(self):
        self.in_the_moment_he_gets_ready(lambda room: (room.close(), waitroom.settled()),
                                         lambda flow: any('the waiting room is closed' in line for line in flow.logs))

    def test_a_player_of_the_game_passes_the_room_by(self):
        room = self.room()
        flow = self.comer('Ben', resync=True)
        self.assertTrue(fakes.wait_for(lambda: any('leads to the waiting room' in line for line in flow.logs), 15), flow.logs[-5:])
        self.assertEqual(room.friends(), [])
        new, _ = self.next_round(room, {'2': BEN})
        self.assertTrue(fakes.wait_for(lambda: self.ready_in(new) == [2], 25), (flow.state.phase, flow.state.lines, flow.logs[-6:]))

    def test_a_player_whose_round_runs_without_him_goes_into_the_room(self):
        room = self.room()
        with mock.patch.object(netjoin, 'OLD_ROOM_S', 1):
            flow = self.comer('Ben', resync=True)
            self.assertTrue(fakes.wait_for(lambda: [one['known'] for one in room.friends() if one['ready']] == [2], 15), flow.logs[-5:])


class RunningGame(Base):
    """The players of the running game look at its code too, when they fell out of it."""
    def test_the_room_is_not_the_game_the_host_continued(self):
        flow = mock.Mock(net=netplay.Network(masterclient=masterclient), master=lambda: (self.client, ''))
        look = netlobby.continued_look(flow, {'role': 'join', 'code': self.running['code'], 'game_id': self.running['game_id']})
        room = self.opened()
        self.assertFalse(look())
        room.close()
        waitroom.settled()
        self.next_round(room.holder())
        self.assertTrue(look())


if __name__ == '__main__':
    unittest.main()
