"""A join that fails at a server where nobody sits (failedjoin.py): the waiting room by itself, and ten minutes outside when that
fails too. The lobby server and the launchers are real, X4 and the sessions are fakes."""
import os
import types
import unittest
from unittest import mock

import netplay_fakes as fakes
import test_launcher_rejoin as rejoins
import test_launcher_safe_join as safe
from lockstep.launcher import failedjoin, letin, netjoin, netlobby, rejoin, savedgames, waitroom

BEN = savedgames.name_key('Ben')


class Clock:
    now = 5000.0

    def __call__(self):
        return self.now


class Count(unittest.TestCase):
    def setUp(self):
        self.clock, self.info, self.lines = Clock(), {}, []
        self.fails = failedjoin.Failures(self.info, clock=self.clock, log=self.lines.append)

    def join_fails(self, slot=2, rows=((2, 'ben'), (3, 'tom'))):
        self.fails.look(rows, types.SimpleNamespace(failed_joins=[slot]))

    def test_the_first_time_he_goes_to_the_room_the_second_time_he_stays_out(self):
        self.assertFalse(self.fails.closed())
        self.join_fails()
        self.assertEqual((self.fails.closed(), self.fails.out(), self.info['failed']), (True, {}, {'ben': [5000.0]}))
        self.clock.now += 200
        self.join_fails()
        self.assertEqual(self.fails.out(), {'ben': 600.0})
        self.clock.now += 599
        self.assertEqual(list(self.fails.out()), ['ben'])
        self.clock.now += 2
        self.assertEqual((self.fails.out(), self.fails.closed()), ({}, False))
        self.assertEqual(['by the waiting room' in line for line in self.lines], [True, False])

    def test_two_words_of_one_failure_count_once(self):
        self.join_fails()
        self.clock.now += 3
        self.join_fails()
        self.assertEqual(self.fails.out(), {})

    def test_before_the_lobby_named_anybody_the_word_waits(self):
        watch = types.SimpleNamespace(failed_joins=[2])
        self.fails.look([], watch)
        self.assertEqual((self.info['failed'], watch.failed_joins), ({}, [2]))
        self.fails.look([(2, 'ben')], watch)
        self.assertEqual((list(self.info['failed']), watch.failed_joins), (['ben'], []))

    def test_after_half_an_hour_it_is_the_first_time_again(self):
        self.join_fails()
        self.clock.now += failedjoin.WITHIN_S + 1
        self.join_fails()
        self.assertEqual((self.fails.out(), self.fails.closed()), ({}, True))

    def test_the_count_goes_on_in_the_next_round_and_each_player_has_his_own(self):
        self.join_fails()
        self.clock.now += 200
        self.fails = failedjoin.Failures({}, self.info['failed'], clock=self.clock, log=self.lines.append)
        self.join_fails(slot=3)
        self.assertEqual(self.fails.out(), {})
        self.join_fails(slot=2, rows=((2, 'ben'),))
        self.assertEqual(self.fails.out(), {'ben': 600.0})

    def test_his_name_is_known_when_he_is_gone_already(self):
        self.fails.look([(2, 'ben')], None)
        self.join_fails(rows=())
        self.assertEqual(self.info['failed'], {'ben': [5000.0]})

    def test_players_without_a_name_count_as_one_wherever_they_sit(self):
        self.join_fails(slot=2, rows=((2, ''), (3, 'tom')))
        self.clock.now += 200
        self.join_fails(slot=4, rows=((3, 'tom'), (4, '')))   # out of the waiting room he has another place
        self.assertEqual(list(self.fails.out().values()), [600.0])
        room = safe.FakeRoom()
        door = letin.Door(room, clock=self.clock, log=self.lines.append)
        door.keep_out(self.fails.out())
        room.here = [safe.friend(5, name=''), safe.friend(6, name='Tom')]
        door.look('play', True)
        self.assertEqual((room.away, room.words[-1], [one['name'] for one in door.friends]), ([], ('out', 5010), ['Tom']))   # he reads it first
        self.clock.now += letin.OUT_TOLD_S
        door.look('play', True)
        self.assertEqual((room.away, [one['name'] for one in door.friends]), ([5], ['Tom']))
        self.clock.now += 601
        room.away.clear()
        door.look('play', True)
        self.assertEqual((room.away, len(door.friends)), ([], 2))

    def test_the_players_own_line_stands_for_a_minute_all_the_same(self):
        now = [1000.0]
        door = letin.Door(safe.FakeRoom(), clock=lambda: now[0], log=self.lines.append)
        door.tell(now[0], 'lets Ben in')
        now[0] += 55
        self.assertEqual(door.view(now[0]).get('text'), 'lets Ben in')   # their X4 reads it every few seconds
        now[0] += 10
        self.assertNotIn('text', door.view(now[0]))

    def test_he_reads_from_when_on_he_may_come_again(self):
        room, now = safe.FakeRoom(), [1000.0]
        door = letin.Door(room, clock=lambda: now[0], wall=lambda: 1.8e9 + now[0], log=self.lines.append)
        door.keep_out({'ben': 600.0, 'ann': 1800.0})
        room.here = [dict(safe.friend(4, name='Ben'), key='ben'), dict(safe.friend(5, name='Ann'), key='ann')]
        for _ in range(60):
            door.keep_out({'ben': 1600.0 - now[0], 'ann': 2800.0 - now[0]})     # (at each look of the session)
            door.look('play', True)
            now[0] += 0.5
        self.assertEqual(([word for word in room.words if word[0] == 'out'], room.away), ([('out', 4010), ('out', 5030)], [4, 5]))
        said = [line for line in self.lines if 'come in again at' in line]
        self.assertEqual(len(said), 2)                                          # once for each
        for line in said:
            self.assertRegex(line, r'^waiting room: the friend in place [45] is told that he may come in again at [1-9]\d?:\d\d [AP]M$')
        line = netjoin.again_line(waitroom.says_of('x4mp-room:out:4010'), 4)
        self.assertRegex(line, r"^This server lets you in again at [1-9]\d?:\d\d [AP]M: everybody had waited for your PC, or your game did not "
                               r"match the others'\. Press Try again then\.$")
        self.assertFalse(netjoin.again_line(waitroom.says_of('x4mp-room:out:4010'), 5))     # it is another friend's
        self.assertFalse(netjoin.again_line(('wait', 4010), 4))

    def test_the_place_of_one_who_left_is_not_his_any_more(self):
        self.fails.look([(2, 'ben')], None)
        self.join_fails(slot=2, rows=((2, ''),))
        self.assertNotIn('ben', self.info['failed'])


class TheHostsWatch(rejoins.ManualWatchTests):
    """rejoin.Watch: which joins count, and who is told to leave. (only the tests below)"""
    def way_back(self, server, word):
        """Player 2 parted, was sent back by himself, and that ended with this row. (its watch, the words told since)"""
        w = self.join_watch(slots=(2, 3))
        w.server = object() if server else None
        w.away.discard(2)
        w.join_start(self.clock(), slots=(2,), auto=True)
        self.slot_words.clear()
        w.relay_line(word)
        w.poll()
        return w

    def test_a_join_whose_game_does_not_match_counts(self):
        w = self.join_watch(slots=(2, 3))
        w.relay_line('NATIVE_GATE JOIN slot=2 catching_up at=1')
        w.relay_line('NATIVE_GATE JOIN slot=2 failed reason=mismatch')
        w.relay_line('NATIVE_GATE JOIN slot=3 failed reason=timeout')
        self.assertEqual(w.failed_joins, [2])

    def test_at_a_server_who_still_parts_leaves_for_the_room(self):
        for server in (True, False):
            with self.subTest(server=server):
                w = self.way_back(server, 'NATIVE_GATE JOIN slot=2 joined digest_mismatches=3 first_digest_mismatch=900')
                self.assertEqual((w.phase, w.failed_joins), ('play', [2] if server else []))
                self.assertEqual([k for k, _ in self.slot_words], [2] if server else [])
                for _, word in self.slot_words:   # his launcher knows by it that the room under the code is there for him
                    his = self.told_to_leave(word)
                    self.assertEqual((his.get('kept'), his.get('out')), (None, True))

    @staticmethod
    def told_to_leave(word):
        return rejoin.parse_where(word[2:])


for name in dir(rejoins.ManualWatchTests):   # (the tests of the class whose helpers these are run in their own file)
    if name.startswith('test_'):
        setattr(TheHostsWatch, name, None)


class TheFriend(unittest.TestCase):
    def look(self, gamestart, look_text):
        master = types.SimpleNamespace(code=lambda code: {'game_id': 'b' * 16, 'gamestart': gamestart})
        flow = types.SimpleNamespace(master=lambda: (master, ''), net={}, session_info={
            'rejoin_watch': types.SimpleNamespace(look_text=look_text)})
        with mock.patch.object(netlobby, 'netplay', types.SimpleNamespace(master_error_types=lambda net: (OSError,)), create=True):
            return netlobby.continued_look(flow, {'role': 'join', 'code': 'K7QX3FNA', 'game_id': 'a' * 16})()

    def test_a_waiting_room_is_no_continued_game(self):
        for look_text in ('look_apart', 'look_gone'):
            self.assertFalse(self.look(waitroom.MARK, look_text))
            self.assertTrue(self.look('x4ep1_gamestart_discover', look_text))

    def test_the_servers_marks_do_not_change_what_a_player_reads(self):
        """0.29.7 knows neither mark: beside them the word must be the one it knows."""
        plain = rejoin.where_word('K7QX3FNA', 47310)
        for mark in (rejoin.STOPPED_MARK, rejoin.OUT_MARK):
            read = rejoin.parse_where(rejoin.marked_word(plain, mark)[2:])
            self.assertEqual({k: read[k] for k in ('code', 'port', 'addresses')}, rejoin.parse_where(plain[2:]))


class AtAServer(safe.FastGame):
    """x4ls server: its own X4 is player 1, nobody sits at it. The friends have the ordinary launcher of the release."""
    def setUp(self):
        super().setUp()
        patch = mock.patch.dict(os.environ, {'X4LS_SERVER_SLOT': '1'})
        patch.start()
        self.addCleanup(patch.stop)

    def refused(self, host, flow, slot):
        """The relay ends this player's join: his game does not match. (what his launcher finds under the code)"""
        self.watch.failed_joins = [slot]
        self.assertTrue(fakes.wait_for(lambda: self.stands(host), safe.WAIT_S), self.why(host))
        flow.session_info['rejoin_watch'] = types.SimpleNamespace(look_text='look_apart')
        info = {'role': 'join', 'code': self.code, 'game_id': host.session_info['rejoin']['game_id']}
        self.assertFalse(netlobby.continued_look(flow, info)())   # the room is no game that goes on without him
        return flow.master()[0].code(self.code)

    def back(self, old=None, launcher='Ben again'):
        """He presses Join once more; with `old` his launcher looks by itself, as behind a Resync."""
        flow = self.player(launcher)
        flow.backend.chat_name = lambda: 'Ben'
        if old:
            flow.config.rejoin = {'role': 'join', 'game_id': old, 'slot': 2, 'save_sha256': 'e' * 64}
        return self.asks(flow, self.code)

    def test_he_comes_in_by_the_room_and_after_the_second_time_stays_out(self):
        host, self.code = self.alone()
        ben = self.comes('Ben', self.code)
        self.straight_in(ben, 2)
        found = self.refused(host, ben, 2)
        self.assertEqual(found['gamestart'], 'x4mp_waiting_room')   # the word of the release: it compares nothing else
        ben.cancel()
        back = self.back()
        self.waits(back)   # the host is alone in the game, and still nobody goes straight into it
        self.pressed(host)
        self.assertIn('Hotjoin: Ben is joining', host.session_info['wait_room'].text)
        again, _request, asked = self.next_round(host, 1, {'1': 'Ana'})
        starts = [flow.take_start(timeout=safe.WAIT_S) for flow in (again, back)]
        self.assertNotIn(None, starts, self.why(again, back))
        self.assertEqual((starts[0].clients, starts[1].slot, getattr(starts[1], 'late', False), asked), (2, 2, False, [2]))
        self.assertEqual(list(again.config.rejoin['failed']), [BEN])

        with mock.patch.object(failedjoin, 'ONCE_S', 0):
            self.watch = types.SimpleNamespace(phase='play', manual=False, arrived=set(), dropped_slots=set(), failed_joins=[2])
            again.session_running(run_dir=None, tick=lambda: 500)
            again.session_info['rejoin_watch'] = self.watch
            self.assertTrue(fakes.wait_for(lambda: self.stands(again) and BEN in again.session_info['wait_room'].out, safe.WAIT_S),
                            self.why(again))
        old = again.session_info['rejoin']['game_id']
        back.cancel()
        with mock.patch.object(netjoin, 'OLD_ROOM_S', 1):
            third = self.back(old, 'Ben once more')
            self.wait_phase(third, 'error')
        self.assertRegex(' '.join(third.state.lines), r'^This server lets you in again at [1-9]\d?:\d\d [AP]M: ')

    def test_with_a_host_at_the_page_all_stays_as_it_was(self):
        with mock.patch.dict(os.environ, {'X4LS_SERVER_SLOT': ''}):
            host, self.code = self.alone()
            ben = self.comes('Ben', self.code)
            self.straight_in(ben, 2)
            self.watch.failed_joins = [2]
            self.assertTrue(fakes.wait_for(lambda: self.stands(host), safe.WAIT_S), self.why(host))
            ben.cancel()
            self.assertTrue(fakes.wait_for(lambda: host.session_info['wait_room'].alone, safe.WAIT_S), self.why(host))
            self.assertNotIn('failed', host.session_info['rejoin'])


if __name__ == '__main__':
    unittest.main()
