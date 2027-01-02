"""The safe way to join, the host's side (letin.py, joinchoice.py): when the friends of the waiting room come in, and what the
Resync's next round makes of them."""
import hashlib
import json
import os
import sys
import time
import unittest
from pathlib import Path
from types import SimpleNamespace
from unittest import mock

HERE = Path(__file__).resolve().parent
sys.path[:0] = [str(HERE), str(HERE.parent / 'src'), str(HERE.parent)]

from lockstep.launcher import customstarts, hostswitches, joinchoice, letin, lobby, masterclient, nethost, netjoin, netkit, netlan, netlobby, netplay, rejoin, savedgames, serverkeep, waitroom  # noqa: E402
from lockstep.master import relays  # noqa: E402
import netplay_fakes as fakes  # noqa: E402
import test_launcher_drop_in_places as places  # noqa: E402
import test_launcher_netplay as flows  # noqa: E402

WAIT_S = flows.FlowCase.WAIT_S


def friend(slot, name='Tom', ready=True, known=0, start='', card=None):
    return {'slot': slot, 'name': name, 'key': name.lower(), 'known': known, 'ready': ready, 'since': 0.0, 'start': start, 'card': card}


class FakeRoom:
    """waitroom.WaitRoom without a server."""
    def __init__(self, players=2, never=()):
        self.players, self.never, self.here, self.words, self.away = players, never, [], [], []

    def friends(self):
        return [dict(one) for one in self.here if one['slot'] not in self.away]

    def say(self, what, seconds=0):
        if not self.words or self.words[-1] != (what, seconds):
            self.words.append((what, seconds))

    take = waitroom.WaitRoom.take
    room_for = waitroom.WaitRoom.room_for

    def send_away(self, slot):
        self.away.append(slot)

    def close(self):
        return [one for one in self.friends() if one['ready']]

    def holder(self):
        return {'game_id': 'r', 'secret': 's'}


class When(unittest.TestCase):
    def test_a_look_while_the_room_closes_leaves_nobody_behind(self):
        """28 Dec, one red run in seven: the session's loop looked once more while the room was being closed, saw nobody in it,
        and the friend who had been told that he comes in was not in the next round."""
        class Closing(FakeRoom):
            def close(room):
                ready = super().close()
                room.here = []
                door.look('saving', True)   # the session's loop, in its own thread
                return ready
        door = self.door(Closing())
        self.room.here = [{'slot': 3, 'name': 'Tom', 'key': 'k3', 'known': 0, 'ready': True, 'since': 0.0, 'start': '', 'card': None}]
        door.look('saving', True)
        self.assertEqual(door.taken, (3,))
        self.assertEqual([one['slot'] for one in door.close()], [3])

    def door(self, room=None, public=False, reloaded=None, held=None, before=(), now=1000.0, listed=True):
        self.now, self.logs, self.seen = now, [], set()
        self.room = room or FakeRoom()
        return letin.Door(self.room, public=public, listed=listed, reloaded=reloaded, held=held, before=before, clock=lambda: self.now,
                          wall=lambda: self.now + 1.8e9, log=self.logs.append)

    def ago(self, seconds, *keys, by_itself=True, new=True, got_in=()):
        """A reload for friends that ended its session so long before the door's (Door.history)."""
        return {'at': 1000.0 + 1.8e9 - seconds, 'by_itself': by_itself, 'new': new, 'keys': list(keys), 'got_in': list(got_in)}

    def run_for(self, door, seconds, phase='play', playing=True):
        """[(second, what)] of the lines and presses in that time."""
        out, seen = [], self.seen
        start = self.now
        while self.now < start + seconds:
            view = door.look(phase, playing)
            for what in ('say', 'press'):
                if view.get(what) and (what, door.line if what == 'say' else door.press) not in seen:
                    seen.add((what, door.line if what == 'say' else door.press))
                    out.append((round(self.now - start), what))
            self.now += 0.5
        return out

    def test_with_a_code_one_line_and_fifteen_seconds_later_the_save(self):
        door = self.door()
        self.assertEqual(self.run_for(door, 60), [])
        self.room.here = [friend(3)]
        done = self.run_for(door, 45)
        self.assertEqual([what for _, what in done], ['say', 'press'])
        self.assertEqual([at for at, _ in done], [0, 15])
        self.assertEqual(door.text, 'Hotjoin: Tom is joining, the game reloads for everybody in 15 s.')

    def test_at_a_server_with_nobody_in_it_three_seconds_are_enough(self):
        door = self.door()
        door.empty = True
        self.room.here = [friend(3)]
        self.assertEqual(self.run_for(door, 45), [(0, 'say'), (3, 'press')])
        door = self.door(reloaded=1000.0, held=lambda: True)
        door.empty = True
        self.room.here = [friend(3)]
        self.assertEqual(self.run_for(door, 45), [(0, 'say'), (3, 'press')])
        door = self.door()
        self.room.here = [friend(3)]
        self.run_for(door, 2)
        door.empty = True                                   # the last player goes meanwhile
        self.assertEqual(self.run_for(door, 45), [(1, 'press')])

    def test_who_is_in_the_game(self):
        rows = {n: [{'slot': k, 'ready': True, 'host': k == 1} for k in range(1, n + 1)] for n in (0, 1, 2)}
        for server, lobby_has_it, parked, here, nobody in (
                ('1', False, (2, 3), 1, True), ('1', False, (3,), 1, False),        # the round's start says it
                ('1', True, (3,), 1, True), ('1', True, (3,), 2, False),            # the lobby server: its last player went
                ('1', True, (2, 3), 0, False), ('1', True, (2, 3), 2, False),       # it did not answer yet; somebody came in
                ('', False, (2, 3), 1, False), ('', True, (2, 3), 1, False)):       # a person who hosts reads the line, alone too
            with self.subTest(server=server, lobby_has_it=lobby_has_it, parked=parked, here=here), \
                    mock.patch.dict(os.environ, {'X4LS_SERVER_SLOT': server}):
                start = SimpleNamespace(slot=1, clients=3, stand_in=parked)
                job = nethost.HostJob.__new__(nethost.HostJob)
                self.assertIs(job.nobody_reads(start, {'watch': object() if lobby_has_it else None}, rows[here]), nobody)

    def test_who_plays(self):
        rows = [{'slot': 1, 'host': True, 'name': 'Ana'}, {'slot': 2, 'host': False, 'name': 'Ben'}, {'slot': 3, 'host': False}]
        job, start = nethost.HostJob.__new__(nethost.HostJob), SimpleNamespace(slot=1, clients=4, stand_in=(4,))
        ben = savedgames.name_key('Ben')
        self.assertEqual(job.who_plays(start, {'watch': object(), 'seated': {4: 'Tom'}}, rows), [ben, nethost.savedgames_key('')])
        self.assertEqual(job.who_plays(start, {'watch': None, 'seated': {2: 'Ben', 4: 'Tom'}}, []), [ben])

    def test_a_server_is_not_asked_for_a_save_in_its_first_steps(self):
        """With nobody in it a friend who already waits is let in after 3 s, and X4 loses a save asked for that early."""
        job = nethost.HostJob.__new__(nethost.HostJob)
        for server, step, plays in ((object(), 0, False), (object(), serverkeep.BEGUN_STEPS - 1, False),
                                    (object(), serverkeep.BEGUN_STEPS, True), (None, 0, True)):
            watch = SimpleNamespace(server=server, own_step=step, plays=True)
            job.flow = SimpleNamespace(session_info={'rejoin_watch': watch, 'tick': lambda: 5})
            self.assertIs(job.steps_run(), plays, (bool(server), step))

    def test_a_game_that_does_not_play_yet_is_not_reloaded(self):
        door = self.door()
        self.room.here = [friend(3)]
        self.assertEqual(self.run_for(door, 200, playing=False), [])
        self.assertEqual([what for _, what in self.run_for(door, 10)], ['say', 'press'])
        text = Path(nethost.__file__).read_text(encoding='utf-8')
        self.assertIn('door.look(self.resync_phase(), self.steps_run())', text)   # (not session_tick alone: 0 on the server's relay)

    def test_one_reload_in_five_minutes(self):
        door = self.door(reloaded=1000.0)
        self.room.here = [friend(3)]
        self.assertEqual(self.run_for(door, 310), [(285, 'say'), (300, 'press')])
        waits = [seconds for what, seconds in self.room.words if what == 'wait']
        self.assertEqual((waits[0], waits[-1] <= 5, sorted(waits, reverse=True) == waits), (300, True, True))
        self.assertLess(len(waits), 40)     # each is a request to the server

    def test_a_resync_that_held_keeps_no_friend_waiting(self):
        """29 Dec: a friend who asked right after the host's own Resync waited the five minutes that keep joins together."""
        held = []
        door = self.door(reloaded=1000.0, held=lambda: bool(held))
        self.room.here = [friend(3)]
        self.assertEqual(self.run_for(door, 40, playing=False), [])     # the load
        self.assertEqual(self.run_for(door, 23), [])                    # the first 600 steps
        held.append(True)
        self.assertEqual(self.run_for(door, 40), [(0, 'say'), (15, 'press')])
        self.assertEqual(door.text, 'Hotjoin: Tom is joining, the game reloads for everybody in 15 s.')
        self.assertEqual(self.room.words[0], ('wait', letin.HELD_IN_S))  # (he read five minutes, and it was one: he might have given up)

        door = self.door(reloaded=1000.0, held=lambda: True)            # not before the game plays, whatever is said
        self.room.here = [friend(3)]
        self.assertEqual(self.run_for(door, 100, playing=False), [])
        self.assertEqual(self.run_for(door, 40), [(0, 'say'), (15, 'press')])

        door = self.door(reloaded=1000.0, held=lambda: False)           # it did not hold: the five minutes
        self.room.here = [friend(3)]
        self.assertEqual(self.run_for(door, 310), [(285, 'say'), (300, 'press')])

        door = self.door(reloaded=1000.0, held=lambda: self.now >= 1290.0)   # late: never later than the five minutes
        self.room.here = [friend(3)]
        self.assertEqual(self.run_for(door, 310), [(285, 'say'), (300, 'press')])

    def test_who_has_a_place_comes_in_as_soon_as_the_game_holds(self):
        """Whoever came in before him, and however often."""
        for before in ([self.ago(75, 'ann')], [self.ago(400, 'ann'), self.ago(75, 'ida', new=False)],
                       [self.ago(500, 'ann'), self.ago(300, 'ida'), self.ago(180, 'kim'), self.ago(75, 'eve')],
                       [self.ago(75, 'tom', new=False, got_in=['tom'])],                       # he was in it, and left
                       [self.ago(1201, 'tom'), self.ago(300, 'tom', got_in=['tom']), self.ago(75, 'tom', got_in=['tom'])]):
            with self.subTest(before):
                held = []
                door = self.door(reloaded=1000.0, held=lambda held=held: bool(held), before=before)
                self.room.here = [friend(3, known=2)]
                self.assertEqual(self.run_for(door, 60), [])            # the load and the first 600 steps
                held.append(True)
                self.assertEqual(self.run_for(door, 40), [(0, 'say'), (15, 'press')])

    def test_who_is_new_waits_behind_another_who_was(self):
        """A server takes strangers in by itself: under ever new names they made everybody load four times in ten minutes. Two come in
        at once (main, 1 Jan: the owner's 15 seconds are for who comes the first time, too), the third within 15 minutes waits."""
        ann = self.ago(200, 'ann')
        for before, at in (([self.ago(80, 'ida')], 15), ([ann, self.ago(80, 'ida')], 220), ([ann, self.ago(80, 'ida', got_in=['ida'])], 220),
                           ([ann, self.ago(301, 'ida')], 15), ([self.ago(880, 'ann'), self.ago(80, 'ida')], 20),
                           ([self.ago(901, 'ann'), self.ago(80, 'ida')], 15),
                           ([ann, self.ago(80, 'ida', new=False)], 15), ([ann, self.ago(80, 'ida', by_itself=False)], 15)):
            with self.subTest(before):
                door = self.door(reloaded=1000.0, held=lambda: True, before=before)
                self.room.here = [friend(3)]
                self.assertEqual(self.run_for(door, at + 1), [(at - 15, 'say'), (at, 'press')])
                waits = [seconds for what, seconds in self.room.words if what == 'wait']
                self.assertEqual((waits[-1], sorted(waits, reverse=True) == waits), (0, True))      # he reads his own wait
        door = self.door(reloaded=1000.0, held=lambda: True, before=[ann, self.ago(80, 'ida')])
        self.room.here = [friend(3)]
        self.run_for(door, 20)
        door.let_in()                                                   # the host's button goes at once
        self.assertEqual(self.run_for(door, 10), [(0, 'say'), (3, 'press')])
        self.room.here.append(friend(4, 'Ben', known=2))                # and a friend with a place takes him along
        door = self.door(self.room, reloaded=1000.0, held=lambda: True, before=[ann, self.ago(80, 'ida')])
        self.assertEqual(self.run_for(door, 40), [(0, 'say'), (15, 'press')])
        self.assertIn('Hotjoin: Tom and Ben are joining', door.text)

    def rounds(self, seconds, who, *, play=True, empty=False, load=43, known=0, listed=True):
        """A server's evening: behind each reload the next of `who` stands ready in the room at once. The seconds of the saves. load
        and the rest: the public server's own times of 31 Dec."""
        before, saves, begun, end = [], [], 1000.0, 1000.0 + seconds
        for name in who:
            door = self.door(reloaded=begun if before else None, held=lambda: True, before=before, now=begun, listed=listed)
            self.now += load + 20 if before else 0
            door.empty, self.room.here = empty, [friend(3, name, known=known)]
            while not door.pressed and self.now < end:
                door.look('play', True)
                self.now += 0.5
            if self.now >= end:
                break
            self.now += 13
            door.look('saving', True)
            before, begun = door.history(door.close()), self.now + 20
            if play:
                before[-1]['got_in'] = before[-1]['keys']
            saves.append(self.now - 1000.0)
        return saves

    def test_strangers_do_not_make_everybody_load_without_end(self):
        for load in (20, 43, 75):
            for play in (True, False):
                with self.subTest(load=load, play=play):
                    saves = self.rounds(3600, (f'n{k}' for k in range(99)), play=play, load=load)
                    self.assertLess(saves[1], load + 100)                      # the second one comes in at once, too
                    self.assertGreaterEqual(min(b - a for a, b in zip(saves[1:], saves[2:])), letin.PAUSE_S)
                    self.assertGreater(min(b - a for a, b in zip(saves, saves[3:])), 600)   # never four in ten minutes
                    self.assertGreaterEqual(len(saves), 10)             # and each of them comes in

    def test_with_the_code_alone_new_friends_were_invited(self):
        """Three who come one after the other are in within ten minutes; in the public list the third waits."""
        saves = self.rounds(3600, (f'n{k}' for k in range(99)), listed=False)
        self.assertLess(saves[2], 300)
        self.assertGreaterEqual(min(b - a for a, b in zip(saves, saves[3:])), letin.OFTEN_S)
        self.assertGreater(self.rounds(3600, (f'n{k}' for k in range(99)))[2], 350)
        text = Path(nethost.__file__).read_text(encoding='utf-8')
        self.assertIn("listed=bool(game.get('public'))", text)

    def test_one_friend_again_and_again(self):
        """He was in the game each time and left it (a bad line): three times at once, and from then on five minutes each time. At a
        server with nobody else in it three times in ten minutes."""
        saves = self.rounds(3600, ['Tom'] * 99, known=2)
        self.assertLess(saves[2], 300)
        apart = [b - a for a, b in zip(saves, saves[1:])]
        self.assertGreaterEqual(min(apart[2:]), letin.PAUSE_S)
        self.assertLess(max(apart[2:]), letin.PAUSE_S + 60)
        saves = self.rounds(3600, ['Tom'] * 99, known=2, empty=True)
        self.assertLess(saves[2], 300)
        self.assertGreaterEqual(min(b - a for a, b in zip(saves, saves[3:])), letin.OFTEN_S)
        saves = self.rounds(3600, ['Tom'] * 99, known=2, play=False)    # he never got in
        self.assertGreaterEqual(min(b - a for a, b in zip(saves, saves[1:])), letin.PAUSE_S)

    def test_the_fourth_time_of_one_place_in_twenty_minutes(self):
        def press(ago, *here):
            door = self.door(reloaded=900.0, held=lambda: True, before=[self.ago(at, 'tom', new=False, got_in=['tom']) for at in ago])
            self.room.here = [friend(3 + n, who, known=2) for n, who in enumerate(here)]
            return [at for at, what in self.run_for(door, 300) if what == 'press'][0]
        self.assertEqual(press((500, 300, 100), 'Tom'), 200)                    # five minutes behind the third
        self.assertEqual(press((300, 100), 'Tom'), 15)
        self.assertEqual(press((1100, 700, 50), 'Tom'), 100)                    # by then the first is 20 minutes ago
        self.assertEqual(press((1201, 700, 50), 'Tom'), 15)
        self.assertEqual(press((500, 300, 100), 'Ben'), 15)                     # another friend with a place
        self.assertEqual(press((500, 300, 100), 'Tom', 'Ben'), 15)              # is not held up by him, and he comes along

    def test_at_a_server_with_nobody_in_it(self):
        """Nobody is there to be protected but the server's own X4: it grows with each load."""
        for who, known in ((('Tom' for _ in range(99)), 0), ((f'n{k}' for k in range(99)), 0), (('Tom' for _ in range(99)), 2)):
            saves = self.rounds(3600, who, known=known, empty=True, play=False)
            self.assertLess(saves[2], 300)
            self.assertGreaterEqual(min(b - a for a, b in zip(saves, saves[3:])), letin.OFTEN_S)

    def test_the_clock_is_set_back(self):
        """A reload from the future was just now: it was forgotten, and everybody loaded once more."""
        door = self.door(reloaded=1000.0, held=lambda: True, before=[self.ago(-3000, 'ann'), self.ago(-3000, 'ida')])
        self.room.here = [friend(3)]
        self.assertEqual([at for at, what in self.run_for(door, 400) if what == 'press'], [300])

    def test_one_that_did_not_hold_keeps_the_five_minutes(self):
        door = self.door(reloaded=1000.0, held=lambda: False, before=[self.ago(75, 'ann')])
        self.room.here = [friend(3)]
        self.assertEqual(self.run_for(door, 310), [(285, 'say'), (300, 'press')])

    def test_who_came_in_a_moment_ago_waits_the_rest_of_his_five_minutes(self):
        """His X4 does not get into the game: he stands in the room again and again."""
        for known in (0, 2):
            with self.subTest(known=known):
                door = self.door(reloaded=1000.0, held=lambda: True, before=[self.ago(500, 'ann'), self.ago(80, 'tom', new=not known)])
                self.room.here = [friend(3, known=known)]
                self.assertEqual([at for at, what in self.run_for(door, 300) if what == 'press'], [220])
                waits = [seconds for what, seconds in self.room.words if what == 'wait']
                self.assertEqual((waits[0], waits[-1], sorted(waits, reverse=True) == waits), (210, 0, True))   # he reads his own wait
        door = self.door(before=[self.ago(301, 'tom')])
        self.room.here = [friend(3)]
        self.assertEqual(self.run_for(door, 40), [(0, 'say'), (15, 'press')])
        door = self.door(reloaded=None, held=lambda: True, before=[self.ago(80, 'tom')])
        door.empty, self.room.here = True, [friend(3)]                  # nobody else is at the server
        self.assertEqual(self.run_for(door, 40), [(0, 'say'), (3, 'press')])

    def test_who_is_seen_in_the_game_got_in(self):
        held = []
        door = self.door(reloaded=1000.0, held=lambda: bool(held), before=[self.ago(80, 'tom', 'ann', new=False)])
        door.look('play', True)
        door.plays_here(['tom', 'ann', ''])                             # his X4 may still fall: the game does not hold yet
        self.assertEqual(door.inside, set())
        held.append(True)
        door.look('play', True)
        door.plays_here(['tom', ''])
        self.room.here = [friend(3, known=2)]                           # then he leaves, and comes back at once
        self.assertEqual(self.run_for(door, 40), [(0, 'say'), (15, 'press')])
        self.run_for(door, 2, phase='saving')
        first, last = door.history(door.close())
        self.assertEqual((first['got_in'], last['keys'], last['got_in']), (['tom'], ['tom'], []))

    def test_who_leaves_in_the_last_moment(self):
        """The save was for him: under the same name he would make everybody load again at once."""
        for seconds in (16, 20):                                        # behind the press; once X4 saves
            door = self.door()
            self.room.here = [friend(3)]
            self.run_for(door, 16)
            if seconds == 20:
                self.run_for(door, 2, phase='saving')
            self.room.here = []
            self.run_for(door, 2, phase='saving')
            row = door.history(door.close())[-1]
            self.assertEqual((row['keys'], row['new'], row['by_itself']), (['tom'], True, True))

    def test_a_friend_who_rests_reads_his_own_wait(self):
        """Beside him stood one who was not ready: he read 15 s for minutes."""
        door = self.door(reloaded=1000.0, held=lambda: True, before=[self.ago(20, 'tom')])
        self.room.here = [friend(3), friend(4, 'Ann', ready=False, known=2)]
        self.run_for(door, 10)
        self.assertEqual(self.room.words[0], ('wait', 270))

    def test_he_makes_nobody_else_wait_and_comes_in_with_them(self):
        door = self.door(reloaded=1000.0, held=lambda: True, before=[self.ago(80, 'tom')])
        self.room.here = [friend(3)]
        self.assertEqual(self.run_for(door, 30), [])
        self.room.here.append(friend(4, 'Ann', known=4))
        self.assertEqual(self.run_for(door, 40), [(0, 'say'), (15, 'press')])
        self.assertIn('Hotjoin: Tom and Ann are joining', door.text)
        self.run_for(door, 2, phase='saving')
        self.assertEqual([one['name'] for one in door.close()], ['Tom', 'Ann'])
        door = self.door(reloaded=1000.0, held=lambda: True, before=[self.ago(80, 'tom')])
        self.room.here = [friend(3)]
        self.run_for(door, 2, phase='saving')                           # the host's own Resync: he comes in with it too
        self.assertEqual([one['name'] for one in door.close()], ['Tom'])

    def test_who_has_no_name_is_the_same_as_the_last_one_without(self):
        nobody = dict(friend(3, ''), key='')
        door = self.door(before=[self.ago(80, 'no name')])
        self.room.here = [nobody]
        self.assertEqual([at for at, what in self.run_for(door, 300) if what == 'press'], [220])

    def test_in_a_public_game_the_hosts_click_decides(self):
        door = self.door(public=True, reloaded=1000.0, held=lambda: True, before=[self.ago(80, 'tom')])
        self.room.here = [friend(3)]
        self.assertEqual(self.run_for(door, 30), [])
        self.assertEqual(self.room.words, [('ask', 0)])
        door.let_in(3)
        self.assertEqual(self.run_for(door, 40), [(0, 'say'), (15, 'press')])

    def test_what_a_reload_leaves_for_the_next_round(self):
        before = [self.ago(1300, 'old'), self.ago(80, 'ann', new=False)]
        for what, here, seconds, phase, more, row in (
                ('by itself', [friend(3), friend(4, '')], 20, 'play', {}, (True, True, ['no name', 'tom'])),
                ('his place is his', [friend(3, known=2)], 20, 'play', {}, (True, False, ['tom'])),
                ('one of them is new', [friend(3, known=2), friend(4, 'Ann')], 20, 'play', {}, (True, True, ['ann', 'tom'])),
                ('the button', [friend(3)], 20, 'play', {'now': True}, (False, True, ['tom'])),
                ('his click on a stranger', [friend(3)], 20, 'play', {'public': True}, (False, True, ['tom'])),
                ('the host\'s own Resync', [friend(3)], 0, 'play', {}, (False, True, ['tom'])),
                ('nobody was ready', [friend(3, ready=False)], 20, 'play', {}, None)):
            with self.subTest(what):
                door = self.door(public=more.get('public', False), before=before)
                self.room.here = here
                self.run_for(door, 1)
                if more:
                    door.let_in(3 if more.get('public') else 0)
                self.run_for(door, seconds)
                self.run_for(door, 2, phase='saving')
                info, result = {'role': 'host', 'let_in': before}, {'rejoin': {'role': 'host', 'save_players': 2}}
                netlobby.out_of_the_room(SimpleNamespace(session_info={'wait_room': door}), result, info)
                kept = rejoin.next_info(result, info, lambda *_: None)['let_in']
                self.assertEqual((kept[0], [(one['by_itself'], one['new'], one['keys']) for one in kept[1:]]), (before[1], [row] if row else []))

    def test_every_reload_that_held_is_enough(self):
        flow = SimpleNamespace(resync_hold=None)
        job = SimpleNamespace(flow=flow)
        for state, round_no, yes in ((None, 0, False), ('watching', 4, False), ('checking', 4, False), ('split', 4, False),
                                     ('held', 4, True), ('alone', 4, True), ('held', 3, False)):
            flow.resync_hold = state and SimpleNamespace(state=state, round_no=round_no)
            with mock.patch.object(rejoin, 'ROUNDS', [4]):
                self.assertIs(nethost.HostJob.resync_held(job), yes, (state, round_no))
        for here, seconds, phase, for_friends in (([], 5, 'saving', False), ([friend(3)], 5, 'saving', True),
                                                  ([friend(3)], 35, 'play', True), ([friend(3, ready=False)], 35, 'saving', False)):
            door = self.door()
            self.room.here = here
            self.run_for(door, seconds, phase=phase)
            self.room.here = []                                         # gone in the last moment: it was for him all the same
            self.assertEqual(len(door.history(door.close())), for_friends, (seconds, phase))

    def test_now(self):
        door = self.door(reloaded=1000.0)
        self.room.here = [friend(3), friend(4, 'Ann')]
        self.run_for(door, 10)
        door.let_in()
        done = self.run_for(door, 10)
        self.assertEqual([what for _, what in done], ['say', 'press'])
        self.assertLessEqual(done[1][0], letin.NOW_S + 1)
        self.assertEqual(door.text, 'Hotjoin: Tom and Ann are joining, the game reloads for everybody now.')

    def test_a_stranger_makes_nobody_reload(self):
        door = self.door(public=True)
        self.room.here = [friend(3, 'Stranger'), friend(4, 'Ann')]
        self.assertEqual(self.run_for(door, 700), [])
        self.assertEqual(self.room.words, [('ask', 0)])
        door.let_in()                                       # 'now' is not a yes to a stranger either
        self.assertEqual(self.run_for(door, 20), [])
        door.now = False
        door.let_in(4)
        self.assertEqual([what for _, what in self.run_for(door, 45)], ['say', 'press'])
        self.assertEqual(self.run_for(door, 5, phase='saving'), [])
        self.assertEqual(self.room.words[-1], ('now', 0b1000))
        self.assertEqual([one['name'] for one in door.close()], ['Ann'])

    def test_he_gives_up_before_the_save(self):
        door = self.door()
        self.room.here = [friend(3)]
        self.run_for(door, 10)
        self.room.here = []
        self.assertEqual([what for _, what in self.run_for(door, 60)], ['say'])
        self.assertEqual(door.text, 'Hotjoin: called off, the game goes on.')
        self.assertEqual(self.run_for(door, 60), [])

    def test_a_game_that_cannot_be_saved_says_so_once(self):
        door = self.door()
        self.room.here = [friend(3)]
        self.assertEqual([what for _, what in self.run_for(door, 40)], ['say', 'press'])
        for row, no in (('ok=true', False), ('ok=false why=host_only', False), ('ok=false why=no_save', True), ('ok=false why=no_resync', True)):
            self.assertIs(bool(rejoin.ROOM_NO.search(f'[X4LAN] NATIVE_GATE ROOM_PRESS {row}\n')), no, row)
        door.refused()
        door.refused()
        self.assertEqual(self.run_for(door, 1000), [(0, 'say')])
        self.assertIn('makes no saves', door.text)
        self.assertEqual((self.room.words[-1], door.look('play', True)['no']), (('no', 0), True))
        self.assertIn('nobody can come in', ' '.join(netjoin.room_lines({'name': 'Friday', 'slot': 3}, (), ('no', 0))))
        self.run_for(door, 2, phase='saving')                # the host restarts it from its last save: he comes in all the same
        self.assertEqual([one['slot'] for one in door.close()], [3])

    def test_who_takes_the_place_of_one_let_in_asks_too(self):
        door = self.door(public=True)
        self.room.here = [friend(3)]
        self.run_for(door, 1)
        door.let_in(3)
        self.run_for(door, 2, phase='saving')
        self.room.here = [friend(3, 'Stranger')]
        self.assertEqual((door.close(), door.coming()), ([], [friend(3)]))
        door.look('ending', True)
        self.assertEqual(door.coming(), [])

    def test_the_hosts_own_resync_takes_who_is_ready(self):
        door = self.door()
        self.room.here = [friend(3), friend(4, 'Ann', ready=False)]
        self.run_for(door, 2, phase='saving')
        self.assertEqual(self.room.words[-1], ('now', 0b100))
        self.room.here[1]['ready'] = True
        self.run_for(door, 2, phase='saving')
        self.assertEqual(self.room.words[-1], ('now', 0b1100))
        self.room.here.append(friend(5, 'Late'))            # the word to end is out: who comes now is next
        self.run_for(door, 2, phase='ending')
        self.assertEqual(self.room.words[-1], ('now', 0b1100))
        self.assertEqual([one['slot'] for one in door.close()], [3, 4])
        self.assertTrue(waitroom.comes_in(('now', 0b1100), 4))
        self.assertFalse(waitroom.comes_in(('now', 0b1100), 5))

    def test_a_resync_called_off_is_not_tried_again_at_once(self):
        door = self.door()
        self.room.here = [friend(3)]
        self.run_for(door, 32)
        self.run_for(door, 5, phase='saving')
        done = self.run_for(door, 340, phase='cancelled')
        self.assertEqual([what for _, what in done], ['say', 'press'])
        self.assertGreaterEqual(done[1][0], letin.PAUSE_S)

    def test_a_press_x4_did_not_take_comes_again(self):
        door = self.door()
        self.room.here = [friend(3)]
        done = self.run_for(door, 330)
        self.assertEqual([what for _, what in done], ['say', 'press', 'say', 'press'])
        self.assertTrue(any('did not begin the resync' in line for line in self.logs))

    def suit_over(self, door, seconds):
        """[(second, number of the press)] of the looks at which the wait for player 1 in the suit begins to be over."""
        out, start, was = [], self.now, False
        while self.now < start + seconds:
            view = door.look('play', True)
            if view.get('suit_over', False) != was:
                was = not was
                out.append((round(self.now - start), view.get('press')))
            self.now += 0.5
        return out

    def test_the_wait_for_player_1_in_the_suit_ends_by_this_pcs_clock(self):
        door = self.door()
        self.room.here = [friend(3)]
        with mock.patch.object(letin.time, 'time', lambda: self.now):   # (the number of a press)
            over = self.suit_over(door, 330)
            # 180 s after the press at 15; given up at 235.5; the press made anew at 295.5 has waited already
            self.assertEqual([at for at, _ in over], [195, 236, 296])
            self.assertEqual((over[0][1] < over[2][1], over[1][1]), (True, None))
            self.room.here = []
            self.assertEqual([at for at, _ in self.suit_over(door, 5)], [])
            self.assertNotIn('suit_over', door.look('play', True))
            self.room.here = [friend(4, 'Ann')]                         # another friend: the wait begins anew
            self.assertEqual([at for at, _ in self.suit_over(door, 230)], [195])

    def test_x4s_slow_clock_lets_the_friend_in_all_the_same(self):
        """31 Dec, a friend was never let in while the host was out in the suit: X4's clock went 140 s in the launcher's 210,
        X4 counted its 180 s by it and began again with every press, which the launcher made anew after 220 s."""
        from test_native_gate_chat import FakeX4
        x = FakeX4(self, slot=1, cfg={'native_gate_tick_hz': 30, 'lobby': {'session': True}, 'native_gate_chat': {'hint': False}})
        x.run('''presses = 0
          X4LAN_RESYNC_UI = {state = function() return {} end, suit = function() return true end,
            start = function() presses = presses + 1 return true end}''')
        door = self.door()
        self.room.here = [friend(3)]
        start = self.now
        with mock.patch.object(letin.time, 'time', lambda: self.now):
            while self.now < start + 1200 and not x.lua.eval('presses'):
                view = door.look('play', True)
                x.g.clock = 100 + (self.now - start) * 2 / 3
                room = ', '.join(f'{key}={str(view[key]).lower()}' for key in ('press', 'suit_over') if key in view)
                x.g.files['./extensions/x4_lan_lab/lobby/state.lua'] = f'return {{players={{{{slot=1}}}}, room={{{room}}}}}'
                x.run('X4LAN_CHAT.poll_lobby()')
                self.now += 2
        self.assertEqual((x.lua.eval('presses'), self.now - start <= 215), (1, True))

    def test_not_before_the_game_runs_here(self):
        door = self.door()
        self.room.here = [friend(3)]
        self.assertEqual(self.run_for(door, 60, playing=False), [])
        self.assertEqual([what for _, what in self.run_for(door, 60)], ['say', 'press'])

    def test_a_full_game_sends_the_last_one_away(self):
        door = self.door(FakeRoom(players=7))
        self.room.here = [friend(8), friend(3, 'Ann'), friend(2, 'Ben', known=2)]
        self.run_for(door, 1)
        self.assertEqual(self.room.away, [3])
        door = self.door(FakeRoom(players=8, never=(5, 6)))  # places nobody ever sat in
        self.room.here = [friend(5), friend(6, 'Ann')]
        self.run_for(door, 1)
        self.assertEqual(self.room.away, [])


    def test_alone_in_the_fast_way_the_first_one_goes_straight_in(self):
        door = self.door()
        door.alone = True
        self.room.here = [friend(3, ready=False), friend(4, 'Ann')]
        self.assertEqual(self.run_for(door, 400), [])
        self.assertEqual(self.room.words[-1], ('fast', 4))
        room = {'slot': 4, 'manifest': {'running': 'abc-1'}}
        self.assertEqual(waitroom.by_himself(waitroom.says_of('x4mp-room:fast:4'), room), 'abc-1')
        self.assertEqual(waitroom.by_himself(('fast', 3), room), '')
        self.assertEqual(waitroom.by_himself(('wait', 4), room), '')
        door.alone = False                                  # somebody else was quicker
        self.assertEqual([what for _, what in self.run_for(door, 45)], ['say', 'press'])

    def test_whom_the_host_removed_does_not_come_back_at_once(self):
        door = self.door()
        door.alone = True
        door.removed('tom')
        door.removed(None)
        self.room.here = [friend(3)]
        self.run_for(door, 1)
        self.assertEqual((self.room.away, door.friends), ([3], []))
        self.room.here = [friend(4)]
        self.now += letin.OUT_S
        self.run_for(door, 1)
        self.assertEqual(self.room.words[-1], ('fast', 4))

    def test_no_reload_while_somebody_is_on_his_way_in(self):
        door = self.door()
        door.busy = True
        self.room.here = [friend(3)]
        self.assertEqual(self.run_for(door, 120), [])
        door.busy = False
        self.assertEqual([what for _, what in self.run_for(door, 45)], ['say', 'press'])


class NextRound(unittest.TestCase):
    """What the session's end hands on: the request of the host's next round and its rejoin info."""
    INFO = {'role': 'host', 'mode': 'relay', 'slot': 1, 'public': False, 'name': 'Friday', 'players': 2, 'open': [], 'parked': [],
            'game_id': 'old', 'secret': 'x', 'names': {'2': 'Ben'}, 'join_way': 'safe'}

    def after(self, friends, save_players=2, never=(), **info):
        result = {'rejoin': {'role': 'host', 'save_id': 'a' * 16, 'save': 'x', 'tick': 9, 'save_players': save_players,
                             'friends': friends, 'never': list(never)}}
        info = dict(self.INFO, **info)
        request = netplay.parse_request(rejoin.next_round(result, info))
        return request, rejoin.next_info(result, dict(info), lambda *_: None)

    def test_two_friends_behind_the_saves_players(self):
        request, info = self.after([friend(5, start='x4ep1_gamestart_discover'), friend(3, 'Ann')])
        self.assertEqual((request.kind, request.players, request.open_slots), ('CONTINUE', 4, ()))
        self.assertEqual(dict(request.starts), {3: 'x4ep1_gamestart_discover'})
        self.assertEqual({k: one['name'] for k, one in info['friends'].items()}, {'3': 'Tom', '4': 'Ann'})
        self.assertEqual(nethost.friend_keys(info, 4), {'3': 'tom', '4': 'ann'})

    def test_one_who_played_here_before_gets_his_own_place(self):
        request, info = self.after([friend(2, 'Ben', known=2)], parked=[2])
        self.assertEqual(request.players, 0)
        self.assertEqual((info['came'], info['parked'], info['friends']), ([2], [], {}))

    def test_places_nobody_ever_sat_in_come_first(self):
        request, info = self.after([friend(5), friend(6, 'Ann')], save_players=3, never=(3,), players=3, parked=[2, 3])
        self.assertEqual(request.players, 4)
        self.assertEqual(sorted(info['friends']), ['3', '4'])
        self.assertEqual((info['came'], info['parked']), ([3], [2]))      # he is waited for, Ben is not

    def test_what_the_friends_bring(self):
        card = {'card': customstarts.CARD_FORM, 'name': 'Mine', 'sha256': 'ab' * 32}
        request, info = self.after([friend(5, start='x4ep1_gamestart_discover'), friend(6, 'Ann', card=card),
                                    friend(7, 'Ida', start='x4ep1_gamestart_terran1')], save_players=3, never=(3,), players=3)
        self.assertEqual((request.players, dict(request.starts)), (5, {5: 'x4ep1_gamestart_terran1'}))
        brought = nethost.friend_starts(info, 3)
        self.assertEqual((brought['slot_starts'], brought['slot_cards']), ({3: 'x4ep1_gamestart_discover'}, {4: card}))
        self.assertIn('card_rules', brought)
        self.assertEqual(nethost.friend_starts({'friends': {}}, 3), {})
        self.assertEqual(nethost.friend_starts(None, 3), {})

    def test_the_session_made_ahead_is_the_one_the_next_round_asks_for(self):
        friends = [friend(5, start='x4ep1_gamestart_discover'), friend(6, 'Ann', start='x4ep1_gamestart_terran1')]
        backend = netlobby.LobbyBackend.__new__(netlobby.LobbyBackend)
        backend.log, backend.kit, backend.game = print, 'kit', SimpleNamespace(install='x4')
        backend.flow = SimpleNamespace(session_info={'wait_room': SimpleNamespace(coming=lambda: friends, never=(3,))})
        with mock.patch.object(netkit, 'prepare_ahead') as ahead:
            backend.prepare_ahead({'save': 'x.xml.gz', 'players': 3})
        request, info = self.after(friends, save_players=3, never=(3,), players=3)
        plan = nethost.continue_plan({'players': 3}, request)
        self.assertEqual(ahead.call_args[0][2], plan['players'])
        asked = {k: v for k, v in ahead.call_args[1].items() if k != 'game'}
        self.assertEqual(asked, {'new_start': plan['new_start'], **nethost.friend_starts(info, 3)})
        self.assertEqual(asked['new_start'], {4: 'x4ep1_gamestart_terran1'})

    def test_made_ahead_behind_a_game_with_open_places(self):
        friends = [friend(3), friend(4, 'Ann')]
        backend = netlobby.LobbyBackend.__new__(netlobby.LobbyBackend)
        backend.log, backend.kit, backend.game = print, 'kit', SimpleNamespace(install='x4')
        backend.flow = SimpleNamespace(session_info={'wait_room': SimpleNamespace(coming=lambda: friends, never=()),
                                                     'rejoin': {'players': 8, 'slot': 1, 'open': [2, 3, 4, 5, 6, 7, 8]}})
        with mock.patch.object(netkit, 'prepare_ahead') as ahead:
            backend.prepare_ahead({'save': 'x.xml.gz', 'players': 2})
        self.assertEqual((ahead.call_args[0][2], 'open_slots' in ahead.call_args[1]), (4, False))
        request, _ = self.after(friends, players=8, open=[2, 3, 4, 5, 6, 7, 8], join_way='fast')
        self.assertEqual((request.players, request.open_slots), (4, ()))

    def test_without_friends_as_before(self):
        request, info = self.after([])
        self.assertEqual((request.players, request.open_slots), (0, ()))
        self.assertNotIn('friends', info)

    def behind_a_crash(self, save_players=2, save='a', friends=(), never=(), dropped=(), **info):
        """The host's X4 fell: the next round of a game Tom came into out of the waiting room, with what netlobby hands on."""
        info = {**self.INFO, 'players': 3, 'seated': {'2': 'Ben', '3': 'Tom'}, 'names': {'1': 'Ana', '2': 'Ben'},
                'brought': nethost.brought_of({'friends': {'3': {'start': 'x4ep1_gamestart_discover'}}}, {'id': 'a' * 16}, None), **info}
        result = {'rejoin': {'role': 'host', 'save_id': save * 16, 'save_players': save_players, 'dropped': list(dropped)}}
        door = SimpleNamespace(close=lambda: list(friends), holder=lambda: None, never=never, history=lambda friends: []) if friends else None
        netlobby.out_of_the_room(SimpleNamespace(session_info={'wait_room': door}), result, info)
        return netplay.parse_request(rejoin.next_round(result, info)), rejoin.next_info(result, dict(info), lambda *_: None), result

    def test_who_came_behind_the_save_plays_on_when_the_host_falls_before_the_next_one(self):
        """28 Dec, three X4: the round behind the crash had the save's two places, and no word of the third player."""
        request, info, _ = self.behind_a_crash()
        self.assertEqual((request.players, dict(request.starts), request.open_slots), (3, {3: 'x4ep1_gamestart_discover'}, ()))
        self.assertEqual(nethost.friend_keys(info, 3), {'3': savedgames.name_key('Tom')})
        request, info, _ = self.behind_a_crash(friends=[friend(4, 'Ann')])       # one more waits in the room: behind him
        self.assertEqual((request.players, {k: one['name'] for k, one in info['friends'].items()}), (4, {'3': 'Tom', '4': 'Ann'}))
        request, info, _ = self.behind_a_crash(seated={'2': 'Ben', '3': ''})     # without a name: his old place's key
        self.assertEqual(nethost.friend_keys(info, 3), {'3': rejoin.slot_key(3)})

    def test_a_save_that_has_him_is_asked_for_as_ever(self):
        request, info, result = self.behind_a_crash(save_players=3, save='b')
        self.assertEqual((request.players, 'friends' in info, 'friends' in result['rejoin']), (0, False, False))

    def test_who_had_left_is_not_waited_for(self):
        self.assertEqual(self.behind_a_crash(dropped=[3])[0].players, 0)
        request, info, _ = self.behind_a_crash(seated={'2': 'Ben', '3': 'Tom', '4': 'Ann'}, players=4, dropped=[3])
        self.assertEqual((request.players, {k: one['name'] for k, one in info['friends'].items()}, info['parked']), (3, {'3': 'Ann'}, []))
        tom = friend(5)
        tom['key'] = savedgames.name_key('Tom')
        request, info, _ = self.behind_a_crash(friends=[tom])                    # he left, and waits in the room again
        self.assertEqual((request.players, list(info['friends'])), (3, ['3']))

    def test_on_a_place_nobody_had_sat_in_he_keeps_what_he_brought(self):
        request, info, _ = self.behind_a_crash(save_players=3)
        self.assertEqual((request.players, info['came'], nethost.friend_starts(info, 3)),
                         (0, [3], {'slot_starts': {3: 'x4ep1_gamestart_discover'}}))
        request, info, _ = self.behind_a_crash(save_players=4, friends=[friend(5, 'Ann')], never=(4,), players=4, parked=[4])
        self.assertEqual({k: one['name'] for k, one in info['friends'].items()}, {'3': 'Tom', '4': 'Ann'})

    def test_open_places_are_kept_as_ever(self):
        request, _info, _ = self.behind_a_crash(open=[3, 4], players=4, join_way='fast')
        self.assertEqual((request.players, request.open_slots), (4, (3, 4)))

    def test_whose_place_it_is_where_the_save_names_nobody(self):
        """He came while the game ran: the save has his ship and not his name. Another player got both (28 Dec)."""
        saved = {'players': 3, 'names': {1: 'Ana'}}
        keys = nethost.kept_keys(saved, 1, {'seated': {'2': 'Ben', '3': ''}}, 0)
        self.assertEqual(keys, {'2': savedgames.name_key('Ben'), '3': rejoin.slot_key(3)})
        self.assertEqual(nethost.kept_keys({'players': 2, 'names': {1: 'Ana', 2: 'Ben'}}, 1, {'seated': {'2': 'Tom'}}, 0),
                         {'2': savedgames.name_key('Ben')})
        self.assertEqual(nethost.kept_keys(None, 1, {}, 0), {})

    def round_of(self, before, seated=(), stand_in=()):
        """One round of a server's game with three places, whose save names the server alone. (its host's job, its rejoin info as
        the server's record has it)"""
        job = nethost.HostJob.__new__(nethost.HostJob)
        job.saved, job.manifest = {'players': 3, 'names': {1: 'Ana'}}, {'dlcs': []}
        job.flow = SimpleNamespace(session_info={'game_name': 'Friday'}, config=SimpleNamespace(port=47000, rejoin=before, release='r'),
                                   log=lambda text: None, chat_name=lambda: 'Ana')
        job.on_end = lambda what: None
        start = SimpleNamespace(mode='lan', token='t', clients=3, relay=None, open_slots=(), stand_in=stand_in)
        info = job.rejoin_info(start, {'names': {1: 'Ana'}, 'seated': dict(seated)})
        job.flow.session_info['rejoin'] = info = json.loads(json.dumps({k: v for k, v in info.items() if not callable(v)}))
        return job, start, info

    def test_a_round_played_without_him_does_not_forget_whose_place_it_is(self):
        """31 Dec: the server played a round alone, and its friend of the round before was a new player to the waiting room."""
        _, _, info = self.round_of(None, seated={2: 'Ben', 3: ''})
        ended = {'role': 'host', 'save_id': 'a' * 16, 'save_players': 3, 'dropped': [2, 3]}
        for _alone in range(2):                             # however often
            job, start, info = self.round_of(rejoin.next_info({'rejoin': ended}, info, lambda *_: None), stand_in=(2, 3))
        door = job.open_the_room(start, {}, SimpleNamespace())
        places = [door.room.knock({'friend': who * 32, 'name': name, 'room_ready': True})['slot'] for who, name in (('a', 'Ben'), ('b', 'Ida'))]
        self.assertEqual(places, [2, 4])                    # (3 was played by one without a name: it is no new friend's)
        info = rejoin.next_info({'rejoin': dict(ended, dropped=[], never=door.never, friends=door.room.friends()[:1])}, info, lambda *_: None)
        self.assertEqual((info['came'], info['friends']), ([2], {}))
        self.assertEqual(nethost.kept_keys(job.saved, 1, info, 3), {'2': savedgames.name_key('Ben'), '3': rejoin.slot_key(3)})

    def test_behind_the_reload_that_brought_ben_ida_does_not_wait_five_minutes(self):
        job, start, info = self.round_of(None, stand_in=(2, 3))
        door = job.open_the_room(start, {}, SimpleNamespace())
        door.room.knock({'friend': 'a' * 32, 'name': 'Ben', 'room_ready': True})
        door.look('saving', True)
        result = {'rejoin': {'role': 'host', 'save_id': 'a' * 16, 'save_players': 3}}
        netlobby.out_of_the_room(job.flow, result, info)
        job, start, info = self.round_of(rejoin.next_info(result, info, lambda *_: None), seated={2: 'Ben'}, stand_in=(3,))
        job.flow.resync_hold = SimpleNamespace(round_no=rejoin.ROUNDS[0], state='held')
        door = job.open_the_room(start, {}, SimpleNamespace())
        door.room.knock({'friend': 'b' * 32, 'name': 'Ida', 'room_ready': True})
        door.look('play', True)
        self.assertAlmostEqual(door.due - time.monotonic(), 15, delta=2)

    def test_the_next_rounds_room_knows_the_reloads_before(self):
        """Over the rounds, over a round without one, and out of the record a server's crash leaves."""
        rows = [{'at': time.time() - 100, 'by_itself': True, 'new': True, 'keys': [savedgames.name_key('Ben')], 'got_in': []}]
        job, start, info = self.round_of({'let_in': rows}, stand_in=(2, 3))
        job, start, info = self.round_of(rejoin.next_info({'rejoin': {'role': 'host', 'save_players': 3}}, info, lambda *_: None), stand_in=(2, 3))
        door = job.open_the_room(start, {}, SimpleNamespace())
        self.assertEqual((door.before, door.held), (rows, job.resync_held))      # (a reload that brought friends holds as any other)
        door.room.knock({'friend': 'a' * 32, 'name': 'Ben', 'room_ready': True})
        self.assertTrue(190 - letin.SAY_S < door.rest(door.room.friends()[0], time.monotonic()) <= 201 - letin.SAY_S)
        self.assertEqual(self.round_of(None)[2]['let_in'], [])                   # a new game begins with none

    def test_a_place_without_a_name_has_no_key_at_the_lobby(self):
        """Nobody can find it for its friend, and the lobby would give him somebody else's."""
        keys = {'2': 'ben', '4': rejoin.slot_key(4), '5': 'ida'}
        info = {'friends': {'4': {'key': ''}, '5': {'key': 'ida'}}}
        self.assertEqual(nethost.given_keys(keys, info), {'2': 'ben', '5': 'ida'})
        self.assertEqual(nethost.given_keys(keys, None), keys)
        job, lan = nethost.HostJob.__new__(nethost.HostJob), SimpleNamespace()
        job.flow = SimpleNamespace(config=SimpleNamespace(rejoin=info))
        job.slot_keys = lambda: keys
        job.keys_to(lan)
        self.assertEqual((sorted(lan.slot_keys), sorted(lan.place_keys)), ([2, 5], [2, 4, 5]))

    def test_who_holds_a_place(self):
        held = nethost.names_held
        before = {'names': {'1': 'Ana', '2': 'Ben', '3': 'Tom'}, 'seated': {'2': 'Ida'}}
        self.assertEqual(held({1: 'Ana'}, {}, before, 3), {'1': 'Ana', '2': 'Ida', '3': 'Tom'})     # who sat there last
        self.assertEqual(held({1: 'Ana', 2: 'Kim'}, {}, before, 3), {'1': 'Ana', '2': 'Kim', '3': 'Tom'})   # the save's word counts more
        self.assertEqual(held({1: 'Ana'}, {2: 'Tom'}, before, 3), {'1': 'Ana'})                     # Tom sits in 2 now, and not in 3 too
        self.assertEqual(held({1: 'Ana'}, {}, dict(before, seated={'2': ''}), 2), {'1': 'Ana'})     # no name; no place 3
        self.assertEqual((held({1: 'Ana'}, {}, None, 3), held(None, None, {}, 3)), ({'1': 'Ana'}, {}))

    def test_what_he_brought_is_in_no_report(self):
        _request, _info, result = self.behind_a_crash()
        result['rejoin_info'] = {'players': 3, 'brought': {'3': {'start': 'x4ep1_gamestart_discover'}}}
        written = netlobby.written(result)
        self.assertNotIn('discover', written)
        self.assertNotIn('Tom', written)

    def test_the_session_made_ahead_has_him_too(self):
        backend = netlobby.LobbyBackend.__new__(netlobby.LobbyBackend)
        backend.log, backend.kit, backend.game = print, 'kit', SimpleNamespace(install='x4')
        request, _info, _ = self.behind_a_crash()
        backend.flow = SimpleNamespace(session_info={'rejoin': {
            **self.INFO, 'players': 3, 'seated': {'2': 'Ben', '3': 'Tom'}, 'brought': {'3': {'start': 'x4ep1_gamestart_discover', 'save': 'a' * 16}}}})
        with mock.patch.object(netkit, 'prepare_ahead') as ahead:
            backend.prepare_ahead({'save': 'x.xml.gz', 'players': 2, 'id': 'a' * 16})
        self.assertEqual((ahead.call_args[0][2], ahead.call_args[1]['new_start']), (request.players, dict(request.starts)))

    def test_the_round_continues_the_room(self):
        door = SimpleNamespace(close=lambda: [friend(3)], holder=lambda: {'game_id': 'room', 'secret': 's'}, never=(2,), history=lambda friends: [])
        flow, info, result = SimpleNamespace(session_info={'wait_room': door}), dict(self.INFO), {'rejoin': {}}
        netlobby.out_of_the_room(flow, result, info)
        self.assertEqual(nethost.code_holder(info), {'game_id': 'room', 'secret': 's'})
        self.assertEqual((result['rejoin']['never'], len(result['rejoin']['friends'])), ([2], 1))
        self.assertEqual(nethost.code_holder(self.INFO), {'game_id': 'old', 'secret': 'x'})
        self.assertIsNone(nethost.code_holder(None))
        self.assertEqual(result['rejoin']['friends'][0]['name'], 'Tom')
        written = netlobby.written(result)                  # summary.json goes into every report
        self.assertNotIn('Tom', written)
        self.assertNotIn('tom', written)
        self.assertEqual(json.loads(written)['rejoin']['friends'], [3])


class AtHome(unittest.TestCase):
    """Behind the room's reload, before the start: a friend in the place he had before, not in the one the host gave him (31 Dec)."""
    def job(self, friends, parked=(2, 3, 5, 6, 7, 8), players=8, names=None, mode='coop', knocked=()):
        self.logs = []
        job = nethost.HostJob.__new__(nethost.HostJob)
        job.saved, job.continue_players = {'players': players, 'names': names or {1: 'Ana'}, 'mode': mode}, 8
        job.flow = SimpleNamespace(log=self.logs.append, host_inbox=SimpleNamespace(knocked=lambda keys, _s: keys & set(knocked)),
                                   config=SimpleNamespace(start_after=90, rejoin={
            'role': 'host', 'game_id': 'old', 'parked': list(parked), 'seated': {}, 'friends': {
                str(k): {'key': savedgames.name_key(name) or '', 'name': name, 'start': 'x4ep1_gamestart_discover', 'card': None}
                for k, name in friends.items()}}))
        return job

    @staticmethod
    def row(slot, name='', ready=True):
        return {'slot': slot, 'ready': ready, 'host': False, **({'name': name} if name else {})}

    def begins(self, job, *rows, players=8):
        """One look of the lobby's loop: the round begins without waiting for anybody."""
        rows = [{'slot': 1, 'ready': True, 'host': True, 'name': 'Ana'}, *rows]
        job.friends_at_home(rows)
        return job.all_back(nethost.missing_slots(rows, players), all(row['ready'] for row in rows))

    def test_he_sits_in_his_own_place_and_nobody_waits_for_the_other(self):
        """The server alone, places 2 to 8 parked, its friend came out of the room as the new player 4 and sat ready in 2."""
        job = self.job({4: 'Ben'})
        self.assertFalse(self.begins(job))                                       # on his way
        self.assertFalse(self.begins(job, self.row(4, 'Ben', ready=False)))      # the server gave him 4
        self.assertFalse(self.begins(job, self.row(2, 'Ben', ready=False)))      # his launcher took 2 back, and loads
        self.assertTrue(self.begins(job, self.row(2, 'Ben')))
        self.assertEqual(len([line for line in self.logs if 'place 4' in line]), 1)
        self.assertNotIn('Ben', ' '.join(self.logs))
        game = {}
        job.note_not_back(SimpleNamespace(stand_in=(3, 4, 5, 6, 7, 8)), game)
        self.assertEqual(game['not_back'], ())
        self.assertEqual(job.slot_keys()['2'], savedgames.name_key('Ben'))       # should he come once more, it is kept for him
        self.assertEqual(nethost.friend_starts(job.config.rejoin, 8), {})        # his ship there is not made anew

    def test_another_friend_on_his_way_is_waited_for(self):
        job = self.job({4: 'Tom', 5: 'Ben'}, parked=(2, 3, 6, 7, 8))
        self.assertFalse(self.begins(job, self.row(2, 'Ben')))
        self.assertFalse(self.begins(job, self.row(2, 'Ben'), self.row(4, 'Tom', ready=False)))
        self.assertTrue(self.begins(job, self.row(2, 'Ben'), self.row(4, 'Tom')))

    def test_two_friends_of_one_name(self):
        job = self.job({4: 'Ben', 5: 'Ben'}, parked=(2, 3, 6, 7, 8))
        for _look in range(3):
            self.assertFalse(self.begins(job, self.row(2, 'Ben')))
        self.assertTrue(self.begins(job, self.row(2, 'Ben'), self.row(4, 'Ben (2)')))   # in whichever of the two places

    def test_who_it_is_counts_not_how_many_there_are(self):
        for what, rows in (('another player', [self.row(2, 'Tom')]), ('nobody knows who', [self.row(2)])):
            with self.subTest(what):
                self.assertFalse(self.begins(self.job({4: 'Ben'}), *rows))
        self.assertFalse(self.begins(self.job({4: ''}), self.row(2)))            # two without a name are not one
        self.assertFalse(self.begins(self.job({4: 'Ben'}, parked=(3, 5, 6, 7, 8)), self.row(2, 'Ben')))   # somebody else is expected in 2

    def test_his_own_launcher_knows_his_place_better_than_the_room(self):
        """He changed his place once: the host's names have him in 2, his own saves in 3, and everybody waited START_AFTER_S for 2."""
        result = {'rejoin': {'role': 'host', 'save_players': 8, 'friends': [friend(2, 'Ben', known=2), friend(4, '', known=0)], 'never': [5]}}
        info = rejoin.next_info(result, {'role': 'host', 'slot': 1, 'parked': [2, 3, 4, 5, 6, 7, 8], 'back': {'9': 'old'}}, lambda *_: None)
        self.assertEqual((info['back'], sorted(info['friends']), info['parked']), ({'2': 'ben'}, ['5'], [3, 4, 6, 7, 8]))
        self.assertNotIn('back', rejoin.next_info({'rejoin': {'role': 'host', 'save_players': 8}}, info, lambda *_: None))
        job = self.job({}, parked=(3, 4, 5, 6, 7, 8))
        job.config.rejoin['back'] = {'2': savedgames.name_key('Ben')}
        self.assertFalse(self.begins(job, self.row(3, 'Ben', ready=False)))
        self.assertTrue(self.begins(job, self.row(3, 'Ben')))
        job = self.job({}, parked=(3, 4, 5, 6, 7, 8))
        job.config.rejoin['back'] = {'2': savedgames.name_key('Ben')}
        self.assertFalse(self.begins(job, self.row(3, 'Tom')))                   # somebody else there: Ben is waited for

    def test_he_falls_out_of_the_lobby_again(self):
        job = self.job({4: 'Ben'})
        self.assertFalse(self.begins(job, self.row(2, 'Ben', ready=False)))
        self.assertFalse(self.begins(job))                                       # not the host alone: he is waited for as any player
        self.assertFalse(self.begins(job, self.row(4, 'Ben', ready=False)))      # the server gives him 4 once more
        self.assertTrue(self.begins(job, self.row(2, 'Ben')))

    def test_he_had_knocked_at_the_ended_games_lobby(self):
        job = self.job({4: 'Ben'}, knocked=[savedgames.name_key('Ben')])
        self.assertTrue(self.begins(job, self.row(2, 'Ben')))

    def test_a_place_made_for_him_behind_the_saves_players(self):
        job = self.job({4: 'Ben'}, parked=(2, 3), players=3)
        self.assertTrue(self.begins(job, self.row(2, 'Ben'), players=4))
        game = {'friends_since': time.monotonic() - nethost.FRIEND_COMES_S - 1}
        with mock.patch.object(nethost.HostJob, 'go_on_without') as again:       # nor is the game made once more without him
            job.friends_gone(game, [self.row(2, 'Ben')], ())
        again.assert_not_called()

    def test_the_place_he_gave_back_goes_to_the_next_friend(self):
        """The round made again without one who gave up: the friend who moves up into that place is waited for."""
        job = self.job({4: 'Ben', 5: 'Tom', 6: 'Ida'}, parked=(2, 3), players=3)
        self.assertFalse(self.begins(job, self.row(2, 'Ben'), players=6))
        job.request, job.flow.begin = netplay.Request('CONTINUE', save='a' * 16, players=6), lambda request: None
        friends = {int(k): one for k, one in job.config.rejoin['friends'].items() if int(k) > 3}
        with self.assertRaises(netplay.Cancelled):
            job.go_on_without({}, [6], job.config.rejoin, friends)
        self.assertEqual(sorted(job.config.rejoin['friends']), ['2', '4'])
        self.assertFalse(self.begins(job, self.row(2, 'Ben'), players=4))
        self.assertTrue(self.begins(job, self.row(2, 'Ben'), self.row(4, 'Tom'), players=4))

    def test_a_company_still_changes_hands_only_by_the_hosts_allow(self):
        job = self.job({4: 'Tom'}, names={1: 'Ana', 2: 'Ben'}, mode='factions')
        row = self.row(2, 'Tom')
        job.friends_at_home([row])
        self.assertEqual([one['slot'] for one in job.takeovers({}, [row])], [2])


class WhatTheyBring(unittest.TestCase):
    def test_a_lan_round_made_with_it_is_not_made_again(self):
        job = mock.Mock(saved={'players': 2}, resync_round=lambda: False,
                        config=SimpleNamespace(rejoin={'friends': {'3': {'card': {'name': 'Mine'}}}}))
        self.assertIs(nethost.HostJob.lan_card_round(job, {'continued': True}, None, 't'), False)
        job.collect_continue_picks.assert_not_called()


class WhosePlace(unittest.TestCase):
    """Behind a resync: who may stay on a place, at the server's lobby (netjoin.place_of_another) and at the host's own (netlan)."""
    BEN, TOM = savedgames.name_key('Ben'), savedgames.name_key('Tom')
    ROWS = (('a new friend on Ben\'s place', TOM, BEN, False),
            ('Ben, whose launcher was started anew', BEN, BEN, True),
            ('a new friend on a place without a name', TOM, rejoin.slot_key(2), False),
            ('a friend without a name on Ben\'s place', '', BEN, False),
            # out of the waiting room onto a place of the save nobody ever sat in, or its player of before
            ('a friend without a name on a place without one', '', rejoin.slot_key(2), True),
            ('a place that is nobody\'s', TOM, None, True))

    def test_at_the_server(self):
        for what, mine, whose, stays in self.ROWS:
            job = netjoin.JoinJob.__new__(netjoin.JoinJob)
            config = SimpleNamespace(rejoin=None)
            job.flow = SimpleNamespace(config=config, name_key=lambda key=mine: key)
            joined = {'slot': 2, 'manifest': {'places': {'2': whose[:netplay.KEY_PART]} if whose else {'3': 'f' * 8}}}
            with self.subTest(what):
                self.assertIs(job.place_of_another(joined), not stays)
                self.assertIs(job.place_of_another({'slot': 2, 'manifest': None}), False)     # an ordinary game
                self.assertIs(job.place_of_another(dict(joined, late=True)), False)           # it runs
                config.rejoin = {'role': 'join', 'slot': 2}
                self.assertIs(job.place_of_another(joined), False)                            # a player on his way back

    def test_at_the_hosts_own_lobby(self):
        for what, mine, whose, stays in self.ROWS:
            gate = SimpleNamespace(places_kept=True, free_slots=lambda: [2], slot_for=lambda hello: 2, place_keys={2: whose} if whose else {})
            hello = {'join': 1, 'friend': 'f' * 32, **({'name_key': mine} if mine else {})}
            with self.subTest(what):
                self.assertIs(netlan.GameHost.kept_from(gate, hello), not stays)
                self.assertIs(netlan.GameHost.kept_from(gate, dict(hello, back=True)), False)   # a player on his way back
                gate.places_kept = False
                self.assertIs(netlan.GameHost.kept_from(gate, hello), False)                    # an ordinary game


class NotOffered(unittest.TestCase):
    """The fast way is off for every player (joinchoice.FAST_OFFERED), wherever a 'fast' comes from."""
    def setUp(self):
        import tempfile
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.path = Path(folder.name) / 'player.json'
        self.path.write_text('{"name": "Ben", "join_way": "fast"}')
        for patch in (mock.patch.object(joinchoice.loadingchoice, '_file', lambda path=None: Path(path or self.path)),
                      mock.patch.dict(os.environ, {joinchoice.SWITCH: ''})):
            patch.start()
            self.addCleanup(patch.stop)

    def test_a_kept_choice_counts_as_safe_and_stays_kept(self):
        self.assertIsNone(joinchoice.page_view())           # the page has no such row
        self.assertEqual((joinchoice.chosen(), joinchoice.of_game(None)), ('safe', 'safe'))
        joinchoice.choose('safe')
        self.assertEqual(json.loads(self.path.read_text())['join_way'], 'fast')

    def test_a_page_cannot_choose_it(self):
        told, lines = [], []
        flow = SimpleNamespace(state=SimpleNamespace(stick=lambda **fields: told.append(fields)), log=lines.append,
                               show_join_way=lambda: told.append('shown'))
        self.path.write_text('{}')
        netplay.Flow.set_join_way(flow, 'fast')
        self.assertEqual((self.path.read_text(), told, len(lines)), ('{}', [], 1))
        netplay.Flow.show_join_way(flow)
        self.assertEqual(told, [{'join_way': None}])

    def test_a_game_that_began_fast_goes_on_safe(self):
        job = nethost.HostJob.__new__(nethost.HostJob)
        job.join_way = joinchoice.of_game({'role': 'host', 'join_way': 'fast', 'open': [3]})
        request = netplay.parse_request('CONTINUE|0|' + 'a' * 16 + '|Friday|slot=1|players=3|open=3')
        self.assertEqual(request.open_slots, (3,))
        self.assertEqual((job.safe_way(), job.in_this_way(request).players, job.in_this_way(request).open_slots), (True, 3, ()))
        self.assertFalse(nethost.HostJob.__new__(nethost.HostJob).opens_places())   # nothing says which way: safe

    def watch(self, **info):
        import tempfile
        start = SimpleNamespace(slot=1, host_slot=1, arm_at=0, snapshot=None, overlay=None, open_slots=(2, 3))
        flow = SimpleNamespace(state=SimpleNamespace(stick=lambda **fields: None), backend=None)
        self.lines = []
        return netlobby.rejoin_watch(flow, start, object(), Path(tempfile.gettempdir()), self.lines.append,
                                     {'role': 'host', 'join_ok': True, **info})

    def test_every_resync_is_everybodys(self):
        for info in ({'join_way': 'safe'}, {'join_way': 'fast'}, {}):
            with self.subTest(info):
                watch = self.watch(**info)
                self.assertEqual((watch.join_slots, watch.join_possible()), ((), False))
                self.assertIn('not used', self.lines[0])
                watch.desync, watch.diverged_slots, watch.active_slots = 900, (3,), 3   # one of three is apart: nobody goes alone
                with mock.patch.object(watch, 'heal_verdict', lambda now=None: 'apart'):
                    self.assertEqual(watch.single_slot_targets(0), ())

    def test_no_road_of_ours_sets_it(self):
        """The variable is a tester's own: no command, page or tool of ours sets it (x4ls server did, to 'second'). The two files
        that name it read it (joinchoice) and keep it from the friends' PCs (hostswitches.OWN)."""
        naming, files = set(), 0
        for folder in (HERE.parent / 'src' / 'lockstep', HERE.parent / 'tools'):
            for path in folder.rglob('*'):
                if path.suffix in ('.pyc', '.dds') or not path.is_file():
                    continue
                files, text = files + 1, path.read_bytes()
                if joinchoice.SWITCH.encode() in text or b'joinchoice.SWITCH' in text:
                    naming.add(path.name)
        self.assertGreater(files, 300)
        self.assertEqual(naming, {'joinchoice.py', 'hostswitches.py'})
        text = Path(joinchoice.__file__).read_text(encoding='utf-8')
        self.assertNotRegex(text, r'\[SWITCH\]|(setdefault|putenv|update)\([^)]*SWITCH')   # it reads it, no more
        self.assertIn(joinchoice.SWITCH, hostswitches.OWN)

    def test_set_by_hand_it_is_there_for_our_tests(self):
        for word in ('fast', 'second'):
            with self.subTest(word), mock.patch.dict(os.environ, {joinchoice.SWITCH: word}):
                self.assertEqual((joinchoice.of_game(None), joinchoice.of_game({'join_way': 'fast'})), ('fast', 'fast'))
                self.assertEqual(joinchoice.page_view()['way'], 'fast')
                watch = self.watch(join_way='fast')
                self.assertEqual((watch.join_slots, watch.join_possible(), self.lines), ((2, 3), True, []))
                self.assertEqual(self.watch(join_way='safe').join_slots, ())


class Choice(unittest.TestCase):
    """The choice on the page, for the day it is offered again."""
    def setUp(self):
        patch = mock.patch.object(joinchoice, 'FAST_OFFERED', True)
        patch.start()
        self.addCleanup(patch.stop)

    def test_kept_for_this_install_and_a_resync_keeps_its_games(self):
        import tempfile
        with tempfile.TemporaryDirectory() as folder:
            path = Path(folder) / 'player.json'
            path.write_text('{"name": "Ben"}')
            self.assertEqual(joinchoice.page_view({}, path), {'way': joinchoice.DEFAULT, 'fixed': ''})
            joinchoice.choose('fast', path)
            self.assertEqual(joinchoice.chosen(path), 'fast')
            self.assertIn('Ben', path.read_text())
            self.assertEqual(joinchoice.of_game({'join_way': 'safe'}, {}, path), 'safe')
            self.assertEqual(joinchoice.of_game(None, {'X4MP_JOIN_WAY': 'safe'}, path), 'safe')
            self.assertEqual(joinchoice.of_game(None, {'X4MP_JOIN_WAY': 'other'}, path), 'fast')

    def test_the_fast_way_is_for_the_second_player(self):
        self.assertTrue(joinchoice.second_only('fast', {}))
        self.assertFalse(joinchoice.second_only('safe', {}))
        self.assertFalse(joinchoice.second_only('fast', {'X4MP_JOIN_WAY': 'fast'}))   # tests
        server = {'X4MP_JOIN_WAY': 'second'}
        self.assertEqual(joinchoice.of_game(None, server), 'fast')
        self.assertTrue(joinchoice.second_only('fast', server))

    def test_no_open_place_in_the_safe_way(self):
        hosted = netplay.parse_request('HOST|0|1|Friday|open=3') or netplay.Request('HOST', players=1, open=3)
        self.assertEqual((joinchoice.request_for(hosted, 'safe').players, joinchoice.request_for(hosted, 'safe').open), (4, 0))
        self.assertIs(joinchoice.request_for(hosted, 'fast'), hosted)
        again = nethost.places_again({'players': 1, 'left_out': [2, 3]}, netplay.Request('CONTINUE', save='a' * 16), True)
        again = joinchoice.request_for(again, 'safe')
        self.assertEqual((again.players, again.open_slots), (3, ()))

    def test_the_pages_requests(self):
        for text in ('LETIN', 'LETIN|4', 'JOINWAY|safe', 'JOINWAY|fast'):
            self.assertEqual(netplay.request_text(netplay.parse_request(text)), text)
        self.assertIsNone(netplay.parse_request('JOINWAY|maybe'))


class Game(flows.FlowCase):
    """The real server and launchers, X4 and the sessions are fakes."""
    server, net = places.DropInPlaces.server, places.DropInPlaces.net
    WAY = 'safe'

    def all_ready(self, host, count):
        """`count` players stand in the lobby, each of them ready: a Start before that is not taken."""
        return [row.get('ready') for row in self.fields(host).get('players') or ()] == [True] * count

    def setUp(self):
        super().setUp()
        for patch in (mock.patch.dict(os.environ, {joinchoice.SWITCH: self.WAY}), mock.patch.object(letin, 'SAY_S', 1)):
            patch.start()
            self.addCleanup(patch.stop)
        self.url = self.line()

    def line(self):
        return self.server()

    def told(self, room):
        """The friends can read the host's newest word."""
        return room.word_sent and room.word_sent[1] == room.word

    def stands(self, host):
        return host.session_info.get('wait_room') and host.session_info['wait_room'].room.game

    def player(self, name, **kw):
        folder = name or 'no name'
        while (self.root / folder).exists():   # the same person's launcher in one more round
            folder += ' again'
        flow = self.flow(folder, self.net(), master_url=self.url, **kw)
        flow.backend.chat_name = lambda: name
        return flow

    def host(self, request, auto_start=False):
        host = self.player('Ana', auto_start=auto_start)
        host.backend.host_session = lambda players, progress, cancelled, open_slots=(), **_: fakes.make_session(
            self.root / f'made-{players}-{len(open_slots)}', players, open_slots=open_slots)
        host.request(request)
        if not auto_start:   # (by itself it may have begun before anybody looks)
            self.wait_phase(host, 'hosting')
        return host

    @staticmethod
    def why(*flows):
        """What each launcher shows and logged last, a line each: a red run's text names the reason."""
        return '\n'.join(['', *(f'{part}{n}: {line}' for n, flow in enumerate(flows, 1)
                                for part, lines in (('page', flow.state.lines), ('log', flow.logs[-14:])) for line in lines)])

    def comes(self, name, code):
        return self.asks(self.player(name), code)

    def asks(self, flow, code):
        flow.request('JOINCODE|' + code)
        return flow

    def runs(self, host):
        start = host.take_start(timeout=WAIT_S)
        self.assertIsNotNone(start, self.why(host))
        self.watch = SimpleNamespace(phase='play', manual=False, arrived=set(), dropped_slots=set())
        host.session_running(run_dir=None, tick=lambda: 500)
        host.session_info['rejoin_watch'] = self.watch
        self.wait_phase(host, 'session')
        return start

    def plays_alone_with_a_room(self, host):
        """The host's pages say that a friend can come, and not that nobody can."""
        self.assertTrue(fakes.wait_for(lambda: nethost.ALONE_WITH_A_ROOM in host.state.lines
                                       or 'waits until the game is saved' in ' '.join(host.state.lines), WAIT_S), self.why(host))
        self.assertNotIn(nethost.ALONE_LINE, host.state.lines)
        self.assertNotIn('cannot join it now', ' '.join(host.state.lines))
        if self.fields(host)['network'].get('alone'):       # (its game at the server is over: not so without the server)
            self.assertIn(nethost.ALONE_WITH_A_ROOM, host.state.lines)
            self.assertIs(self.fields(host)['network'].get('room'), True)

    def pressed(self, host):
        """The launcher asked the host's X4 for the Resync, and it began."""
        self.assertTrue(fakes.wait_for(lambda: (self.fields(host).get('room') or {}).get('press'), WAIT_S),
                        (self.fields(host).get('room'), host.logs[-10:]))
        self.watch.phase = 'saving'
        door = host.session_info['wait_room']
        self.assertTrue(fakes.wait_for(lambda: door.under_way and door.taken and self.told(door.room), WAIT_S), host.logs[-5:])

    mode = 'coop'

    def saved(self, players, names):
        runs = self.root / 'runs'
        folder = runs / 'r1' / 'saves' / 'player'
        folder.mkdir(parents=True, exist_ok=True)
        body = b'a saved game'
        (folder / 'one-t900.xml.gz').write_bytes(body)
        sha = hashlib.sha256(body).hexdigest()
        (folder / 'one-t900.json').write_text(json.dumps({
            'format': 'X4LAN_MILESTONE_SAVE_1', 'kind': 'player', 'name': 'one-t900', 'tick': 900, 'file': 'one-t900.xml.gz',
            'sha256': sha, 'names': names, 'collected': '2026-12-27 10:00:00', 'recipe': {'open': []}, 'save_name': 'one',
            'session': {'players': players, 'mode': self.mode, 'base_start': 'x4ep1_gamestart_discover'},
            'game': {'id': 'a' * 16, 'name': 'Friday', 'played_ticks': 900, 'tick_hz': 30, 'slot': 1}}))
        return runs, sha[:16]

    def next_round(self, host, players, names, between=None):
        """Behind the save: netlobby's hand-over and the launcher's next round. (its flow, its request, the asked sessions)
        between(): done once the old round is over and before the next one is made."""
        runs, save_id = self.saved(players, names)
        info, door = dict(host.session_info['rejoin']), host.session_info.get('wait_room')
        who = '' if door is None else door.room.rows() if hasattr(door.room, 'rows') else door.room.here   # a LAN room keeps them itself
        self.left = '' if door is None else f'taken {door.taken}, friends {door.friends}, rows {who}, word {door.room.word}'
        result = {'rejoin': {'role': 'host', 'save_id': save_id, 'save': '', 'tick': 900, 'save_players': players}, 'rejoin_info': info}
        netlobby.out_of_the_room(host, result, info)
        text, info = rejoin.next_round(result, info), rejoin.next_info(result, info, self.said.append)
        host.end_session()
        host.job.thread.join(10)
        again, asked = self.player('Ana again', auto_start=True), []
        again.backend.chat_name = lambda: 'Ana'
        again.backend.saved_games_folder = lambda: runs

        def continued(saved, progress, cancelled, players=None, **more):
            asked.append(players or saved['players'])
            return fakes.make_session(self.root / f'again-{len(asked)}', players or saved['players'])
        again.backend.continue_session = continued
        again.config.rejoin, again.config.start_after = info, rejoin.START_AFTER_S
        self.info = info
        if between is not None:
            waitroom.settled()
            between()
        again.request(text)
        return again, netplay.parse_request(text), asked

    said = []

    def waits(self, flow):
        self.assertTrue(fakes.wait_for(lambda: 'waiting room' in ' '.join(flow.state.lines), WAIT_S), self.why(flow))

    def comes_back(self, name, slot, old, code):
        """A player's launcher behind the Resync."""
        back = self.player(name + ' again')
        back.backend.chat_name = lambda: name
        back.config.rejoin = {'role': 'join', 'game_id': old, 'slot': slot, 'save_sha256': 'e' * 64}
        return self.asks(back, code)


class WholeGame(Game):
    """A game from its Start to the round with a friend more."""
    def test_a_host_begins_alone_and_his_friend_comes_in(self):
        host = self.host('HOST|0|3|Friday')
        code = self.fields(host)['code']
        self.assertTrue(fakes.wait_for(lambda: self.fields(host).get('can_start') is True, WAIT_S), host.state.lines)
        host.request('START')
        start = self.runs(host)
        self.assertEqual((start.relay_host, start.stand_in, start.open_slots), ('127.0.0.1', (2, 3), ()))
        self.assertTrue(fakes.wait_for(lambda: self.stands(host), WAIT_S))
        self.assertEqual(self.fields(host)['code'], code)
        self.plays_alone_with_a_room(host)
        tom = self.comes('Tom', code)
        self.assertTrue(fakes.wait_for(lambda: 'waiting room' in ' '.join(tom.state.lines), WAIT_S), (tom.state.lines, tom.logs[-5:]))
        self.pressed(host)
        again, request, asked = self.next_round(host, 3, {'1': 'Ana'})
        self.assertEqual(request.players, 0)                # he gets a place nobody ever sat in
        mine, his = again.take_start(timeout=WAIT_S), tom.take_start(timeout=WAIT_S)
        self.assertIsNotNone(mine, self.why(again, tom))
        self.assertEqual((his.slot, mine.stand_in, mine.open_slots), (2, (3,), ()))
        self.assertEqual(len(asked), 1)

    def ben_played_here(self, *friends):
        """A host alone with the places 2 to 8 parked, 2 and 3 played before by players no save names; the friends come into its room
        in this order, and the next round's lobby opens. Ben's own saves say that he is player 2. (its host, its lines)"""
        for patch in (mock.patch.object(rejoin, 'START_AFTER_S', 600),           # (else a red run begins by that, a little later)
                      mock.patch.object(netjoin, 'own_record_of', lambda flow, _session:
                                        {'slot': 2, 'how': 'saved', 'slots': []} if flow.backend.chat_name() == 'Ben' else None)):
            patch.start()
            self.addCleanup(patch.stop)
        host = self.host('HOST|0|8|Friday')
        code = self.fields(host)['code']
        self.assertTrue(fakes.wait_for(lambda: self.fields(host).get('can_start') is True, WAIT_S), self.why(host))
        host.request('START')
        self.assertEqual(self.runs(host).stand_in, (2, 3, 4, 5, 6, 7, 8))
        self.assertTrue(fakes.wait_for(lambda: self.stands(host), WAIT_S), self.why(host))
        door = host.session_info['wait_room']
        door.room.never = (4, 5, 6, 7, 8)
        with mock.patch.object(letin, 'SAY_S', 60):
            for n, name in enumerate(friends, 1):
                self.here.append(self.comes(name, code))
                self.assertTrue(fakes.wait_for(lambda n=n: len([one for one in door.friends if one['ready']]) == n, WAIT_S), self.why(host, *self.here))
        door.let_in()
        self.pressed(host)
        self.assertEqual(len(door.taken), len(friends))
        self.old, self.said = (host.session_info['rejoin']['game_id'], code), []
        host.session_info['rejoin']['names'].update(self.held)
        again, request, _asked = self.next_round(host, 8, {'1': 'Ana', **self.saves_name}, between=self.between)
        self.assertEqual(request.players, 0)
        return again

    held = {}        # whose the places are that the save names nobody in (nethost.names_held)
    saves_name = {}  # whom the save names besides the host

    def between(self):
        pass

    def test_a_friend_who_takes_his_own_place_back_is_not_waited_for_in_another(self):
        """31 Dec, the public server: both were ready, and the round began START_AFTER_S later, 'without player 4'."""
        self.here = []
        again = self.ben_played_here('Ben')
        self.assertIn('new player(s) 4', ' '.join(self.said))
        mine, his = again.take_start(timeout=WAIT_S), self.here[0].take_start(timeout=WAIT_S)
        self.assertNotIn(None, (mine, his), self.why(again, *self.here))
        self.assertEqual((his.slot, mine.stand_in), (2, (3, 4, 5, 6, 7, 8)))
        self.assertFalse([line for line in again.logs if 'did not come back' in line])

    def at_a_server_with_companies(self, **named):
        """The next round is a headless server's, in a world with a company for everybody; the save names these players."""
        self.here, self.mode, self.saves_name = [], 'factions', named
        env = mock.patch.dict(os.environ)
        env.start()
        self.addCleanup(env.stop)
        self.between = lambda: os.environ.update(X4LS_SERVER_SLOT='1')

    def test_a_changed_name_stops_no_server(self):
        """1 Jan, soak: Ben's own saves say place 2, the world has another name for it. The round waited for an Allow nobody could press,
        and with it everybody. Place 2 stays with its name; he plays in the place that was made for him."""
        self.at_a_server_with_companies(**{'2': 'Old Ben'})
        again = self.ben_played_here('Ben')
        self.assertIn('new player(s) 4', ' '.join(self.said))
        mine, his = again.take_start(timeout=WAIT_S), self.here[0].take_start(timeout=WAIT_S)
        self.assertNotIn(None, (mine, his), self.why(again, *self.here))
        self.assertEqual((his.slot, mine.stand_in), (4, (2, 3, 5, 6, 7, 8)))
        self.assertIn("player 2 is another name's: who sits there now gets place 4, as a new player", ' '.join(again.logs))

    def test_who_played_there_under_this_very_name_goes_on(self):
        """The save has him under another form of his name than the lobby: he is no newcomer at every visit."""
        self.at_a_server_with_companies(**{'2': 'Old Ben'})
        server, self.between = self.between, lambda: (server(), self.info['sat_as'].update({'2': savedgames.name_key('Ben')}))
        again = self.ben_played_here('Ben')
        mine, his = again.take_start(timeout=WAIT_S), self.here[0].take_start(timeout=WAIT_S)
        self.assertNotIn(None, (mine, his), self.why(again, *self.here))
        self.assertEqual((his.slot, mine.stand_in), (2, (3, 4, 5, 6, 7, 8)))

    def test_one_who_is_still_on_his_way_is_waited_for_beside_him(self):
        self.here = []
        self.between = lambda: self.here[0].cancel()                             # Tom's launcher stands still for a while
        again = self.ben_played_here('Tom', 'Ben')
        self.assertIn('new player(s) 4, 5', ' '.join(self.said))
        self.assertTrue(fakes.wait_for(lambda: [(row['slot'], row['ready']) for row in self.fields(again).get('players') or ()]
                                       == [(1, True), (2, True)], WAIT_S), self.why(again, *self.here))
        self.assertIsNone(again.take_start(timeout=5), self.why(again))
        tom = self.comes_back('Tom', 4, *self.old)
        starts = [flow.take_start(timeout=WAIT_S) for flow in (again, self.here[1], tom)]
        self.assertNotIn(None, starts, self.why(again, self.here[1], tom))
        self.assertEqual([start.slot for start in starts], [1, 2, 4])
        self.assertEqual(starts[0].stand_in, (3, 5, 6, 7, 8))

    def test_a_friend_without_a_name_gets_the_place_the_host_gave_him(self):
        """Place 2 is kept for Ben, who is not there. The lobby gave it to the friend it knew no key for, his launcher left it to Ben
        again and again, and everybody had loaded for nobody."""
        self.here, self.held = [], {'2': 'Ben'}
        again = self.ben_played_here('')
        self.assertIn('new player(s) 4', ' '.join(self.said))
        mine, his = again.take_start(timeout=WAIT_S), self.here[0].take_start(timeout=WAIT_S)
        self.assertNotIn(None, (mine, his), self.why(again, *self.here))
        self.assertEqual((his.slot, mine.stand_in), (4, (2, 3, 5, 6, 7, 8)))

    def test_a_friend_who_comes_to_an_empty_server(self):
        with mock.patch.dict(os.environ, {'X4LS_SERVER_SLOT': '1'}), mock.patch.object(letin, 'SAY_S', 600):
            host = self.host('HOST|0|1+2|Friday', auto_start=True)
            self.runs(host)
            self.assertTrue(fakes.wait_for(lambda: self.stands(host), WAIT_S), self.why(host))
            self.comes('Tom', self.fields(host)['code'])
            self.pressed(host)

    def test_a_host_nobody_sits_at_begins_without_those_who_come_later(self):
        host = self.host('HOST|0|1+2|Friday', auto_start=True)
        start = host.take_start(timeout=WAIT_S)
        self.assertIsNotNone(start, self.why(host))
        self.assertEqual((start.clients, start.stand_in, start.open_slots), (3, (2, 3), ()))

    def test_a_prepared_kit_starts_alone_only_for_explicit_later_places(self):
        host = self.player('Ana', own=self.session_files(2), auto_start=True)
        host.request('HOST|0|1+1|Friday')
        start = host.take_start(timeout=WAIT_S)
        self.assertIsNotNone(start, self.why(host))
        self.assertEqual((start.clients, start.stand_in, start.open_slots), (2, (2,), ()))

    def test_a_prepared_kit_waits_for_the_requested_first_players(self):
        host = self.player('Ana', own=self.session_files(3), auto_start=True)
        host.request('HOST|0|2+1|Friday')
        self.wait_phase(host, 'hosting')
        self.assertIsNone(host.take_start(timeout=0.25), self.why(host))
        tom = self.asks(self.player('Tom'), self.fields(host)['code'])
        start = host.take_start(timeout=WAIT_S)
        self.assertIsNotNone(start, self.why(host, tom))
        self.assertEqual((start.clients, start.stand_in, start.open_slots), (3, (3,), ()))

    def test_a_friend_more_beside_another_player(self):
        again, asked, tom, back = self.with_ben()
        mine, his, bens = again.take_start(timeout=WAIT_S), tom.take_start(timeout=WAIT_S), back.take_start(timeout=WAIT_S)
        self.assertIsNotNone(mine, self.why(again, tom, back))
        self.assertEqual((mine.clients, his.slot, bens.slot, mine.stand_in, asked), (3, 3, 2, (), [3]))

    def test_the_hosts_x4_falls_before_the_next_save(self):
        """Row 179: Tom has come in, and the game goes on from the save he was loaded with once more. He is back first."""
        again, _asked, tom, back = self.with_ben()
        self.runs(again)
        for flow in (tom, back):
            self.assertIsNotNone(flow.take_start(timeout=WAIT_S), self.why(again, tom, back))
        self.assertTrue(fakes.wait_for(lambda: self.stands(again), WAIT_S), self.why(again))
        old, code = again.session_info['rejoin']['game_id'], self.fields(again)['code']
        third, request, asked = self.next_round(again, 2, {'1': 'Ana', '2': 'Ben'})
        self.assertEqual(request.players, 3)
        tom, ben = self.comes_back('Tom', 3, old, code), None
        self.assertTrue(fakes.wait_for(lambda: len(self.fields(third).get('players') or ()) == 2, WAIT_S), self.why(third, tom))
        ben = self.comes_back('Ben', 2, old, code)
        mine, his, bens = third.take_start(timeout=WAIT_S), tom.take_start(timeout=WAIT_S), ben.take_start(timeout=WAIT_S)
        self.assertIsNotNone(mine, self.why(third, tom, ben))
        self.assertEqual((mine.clients, his.slot, bens.slot, mine.stand_in, asked), (3, 3, 2, (), [3]))

    def test_an_end_by_itself_is_not_called_leaving(self):
        host = self.host('HOST|0|2|Friday')
        code = self.fields(host)['code']
        ben = self.comes('Ben', code)
        self.assertTrue(fakes.wait_for(lambda: self.fields(host).get('can_start') is True
                                       and [row.get('ready') for row in self.fields(host)['players']] == [True, True], WAIT_S),
                        self.why(host, ben))
        host.request('START')
        self.runs(host)
        self.assertIsNotNone(ben.take_start(timeout=WAIT_S), self.why(host, ben))
        ben.session_running(run_dir=None, tick=lambda: 500)
        self.wait_phase(ben, 'session')
        row = '[X4LAN] NATIVE_GATE SESSION_ENDED slot=p1 cause=%s tick=4094 text=x'
        for flow in (host, ben):
            flow.request('LEAVE')   # X4's ended page asks it by itself, too
            for cause, says in (('left reason=1', 'You left the session'), ('stop reason=7', 'The game has ended on this PC')):
                flow.client_line(1, row % cause)
                self.assertTrue(fakes.wait_for(lambda says=says, flow=flow: flow.state.lines[0].startswith(says), WAIT_S), self.why(flow))

    def test_a_friend_who_asks_between_two_rounds(self):
        if self.url is None:
            self.skipTest('the code is the server\'s')
        host = self.host('HOST|0|2|Friday')
        code = self.fields(host)['code']
        ben = self.comes('Ben', code)
        self.assertTrue(fakes.wait_for(lambda: self.fields(host).get('can_start') is True
                                       and self.all_ready(host, 2), WAIT_S), self.why(host, ben))
        host.request('START')
        self.runs(host)
        self.assertEqual(ben.take_start(timeout=WAIT_S).slot, 2)
        self.assertTrue(fakes.wait_for(lambda: self.stands(host), WAIT_S), self.why(host))
        self.watch.phase = 'saving'   # the host's own Resync: nobody waits yet
        old, late = host.session_info['rejoin']['game_id'], []

        def asks():
            late.append(self.comes('Tom', code))
            self.assertTrue(fakes.wait_for(lambda: 'at the moment' in ' '.join(late[0].state.lines), WAIT_S), self.why(late[0]))
        again, _request, _asked = self.next_round(host, 2, {'1': 'Ana', '2': 'Ben'}, between=asks)
        back = self.comes_back('Ben', 2, old, code)
        self.assertNotEqual(late[0].state.phase, 'error', self.why(late[0]))
        self.assertIsNotNone(self.runs(again), self.why(again))
        his = back.take_start(timeout=WAIT_S)
        self.assertIsNotNone(his, self.why(back, again))
        self.assertEqual(his.slot, 2)
        self.waits(late[0])   # the game goes on, and he waits in its room

    def between_rounds(self, tom_first, request='HOST|0|2|Friday', asks=None):
        """Ana's and Ben's game is reloaded. Its new lobby is open, Ben is not back yet, and Tom has asked with the code: since the
        old round ended, or not before the new lobby is there. (its host, Tom, Ben's old game id, the code)"""
        host = self.host(request)
        code = self.fields(host)['code']
        ben = self.comes('Ben', code)
        self.assertTrue(fakes.wait_for(lambda: self.fields(host).get('can_start') is True
                                       and self.all_ready(host, 2), WAIT_S), self.why(host, ben))
        host.request('START')
        self.runs(host)
        self.assertEqual(ben.take_start(timeout=WAIT_S).slot, 2)
        self.assertTrue(fakes.wait_for(lambda: self.stands(host), WAIT_S), self.why(host))
        self.watch.phase = 'saving'   # the host's own Resync: nobody waits yet
        old, late = host.session_info['rejoin']['game_id'], []

        def before():
            if tom_first:
                late.append(self.comes('Tom', code))
                self.assertTrue(fakes.wait_for(lambda: 'at the moment' in ' '.join(late[0].state.lines), WAIT_S), self.why(late[0]))
        again, _request, _asked = self.next_round(host, 2, {'1': 'Ana', '2': 'Ben'}, between=before)
        self.wait_phase(again, 'hosting')
        if not tom_first:
            late.append(asks(self.player('Tom')) if asks else self.comes('Tom', code))
        # he met the new lobby: his launcher says that he has to wait, or (the fault) he sits there
        self.assertTrue(fakes.wait_for(lambda: any('player\'s place' in line for line in late[0].logs)
                                       or len(self.fields(again).get('players') or ()) > 1, WAIT_S), self.why(late[0], again))
        return again, late[0], old, code

    def the_place_is_bens(self, again, tom, old, code):
        self.assertNotIn(tom.state.phase, ('error', 'waiting'), self.why(tom, again))
        back = self.comes_back('Ben', 2, old, code)
        self.assertIsNotNone(self.runs(again), self.why(again))
        his = back.take_start(timeout=WAIT_S)
        self.assertIsNotNone(his, self.why(back, again))
        self.assertEqual(his.slot, 2)
        self.waits(tom)   # and he comes into the waiting room by himself

    def test_a_player_on_his_way_back_keeps_his_place(self):
        if self.url is None:
            self.skipTest('the code is the server\'s')
        with mock.patch.object(netjoin, 'PLACE_EVERY_S', 2):
            self.the_place_is_bens(*self.between_rounds(tom_first=True))

    def test_so_he_does_when_the_friend_asks_the_new_lobby_first(self):
        with mock.patch.object(netjoin, 'PLACE_EVERY_S', 2):
            self.the_place_is_bens(*self.between_rounds(tom_first=False))

    def out_of_the_list(self, flow):
        """Join on the one row that the public list shows while the game is being reloaded."""
        master, _note = flow.master()
        rows = []
        self.assertTrue(fakes.wait_for(lambda: rows.extend(row for row in master.games(flow.config.release) if row['state'] == 'lobby'
                                                           and not waitroom.is_room(row)) or rows, WAIT_S))
        flow.listing['games'] = rows[:1]
        flow.request('JOINGAME|' + rows[0]['game_id'])
        return flow

    def test_so_does_a_friend_out_of_the_public_list(self):
        """1 Jan 2027, the public server: somebody new pressed Join in the list during a Resync, and read 'takes no new players' the
        moment the round ran: without a code his launcher asked for the old entry until the end. Another host's game has the same
        name here, and its room stands before his in the list, and before that a lobby that calls itself a room in the list alone: he
        leaves both again."""
        if self.url is None:
            self.skipTest('the list is the server\'s')
        strangers, plain = [], masterclient.MasterClient.games   # both first in the list, whenever his own room comes into it
        with (mock.patch.object(netjoin, 'PLACE_EVERY_S', 4),    # (the server takes 30 joins a minute from one address)
              mock.patch.object(masterclient.MasterClient, 'games', lambda client, *asked: sorted(
                  plain(client, *asked), key=lambda row: strangers.index(row['game_id']) if row['game_id'] in strangers else 9))):
            again, tom, old, code = self.between_rounds(False, 'HOST|1|2|Friday', self.out_of_the_list)
            master, _note = tom.master()
            other = master.create_game('Friday', True, again.config.release, 2, 'c' * 64, want='relay')
            room = waitroom.WaitRoom(master=master, errors=(masterclient.MasterError, OSError), running=other, name='Friday', public=True,
                                     release=again.config.release, manifest={'mode': 'coop'}, keys={}, players=2, log=self.said.append)
            self.addCleanup(waitroom.settled)
            self.addCleanup(room.close)
            self.assertTrue(room.make(), self.said)
            room.start()
            master.delete(other['game_id'], other['secret'])   # (the server takes four games from one address)
            false = master.create_game('Friday', True, again.config.release, 2, 'c' * 64, want='relay', gamestart=waitroom.MARK)
            strangers += [false['game_id'], room.game['game_id']]
            self.the_place_is_bens(again, tom, old, code)
            mine = again.session_info['wait_room'].room
            self.assertTrue(fakes.wait_for(lambda: [one['name'] for one in mine.friends()] == ['Tom'], WAIT_S), self.why(tom, again))
            self.assertTrue(fakes.wait_for(lambda: room.friends() == [], WAIT_S))   # (its host reads that he left a moment later)
            rows = master.lobby(false['game_id'], false['host_ticket'], since=0, wait=0)['players']
            self.assertEqual([row['slot'] for row in rows], [1])
            self.assertEqual(sum('goes into its waiting room' in line for line in tom.logs), 3, self.why(tom))

    def test_a_player_whose_place_is_taken_for_a_moment_asks_again(self):
        """A friend's launcher holds the place until it knows whose it is."""
        if self.url is None:
            self.skipTest('the server gives the places')
        with mock.patch.object(netjoin, 'PLACE_EVERY_S', 60):
            again, tom, old, code = self.between_rounds(tom_first=False)
            master, _note = tom.master()
            game_id = master.code(code)['game_id']
            held = []

            def holds():   # (Tom's own launcher may hold it at this moment)
                try:
                    held.append(master.join(game_id, again.config.release, code=code))
                except masterclient.MasterError:
                    return False
                return True
            self.assertTrue(fakes.wait_for(holds, WAIT_S), self.why(tom, again))
            self.assertEqual(held[0]['slot'], 2)
            back = self.comes_back('Ben', 2, old, code)
            self.assertFalse(fakes.wait_for(lambda: back.state.phase == 'error', 4), self.why(back))
            master.leave(game_id, held[0]['ticket'])
            self.assertIsNotNone(self.runs(again), self.why(again))
            his = back.take_start(timeout=WAIT_S)
        self.assertIsNotNone(his, self.why(back, again))
        self.assertEqual(his.slot, 2)

    def test_the_friend_gives_up_while_it_loads(self):
        with mock.patch.object(nethost, 'GONE_WAIT_S', 1), mock.patch.object(nethost, 'FRIEND_COMES_S', 2):
            again, asked, tom, back = self.with_ben(leaves=True)
            mine, bens = again.take_start(timeout=WAIT_S), back.take_start(timeout=WAIT_S)
        self.assertIsNotNone(mine, self.why(back, again))
        self.assertIsNotNone(bens, self.why(back, again))
        self.assertEqual((mine.clients, bens.slot, mine.stand_in, asked), (2, 2, (), [3, 2]))
        self.assertTrue(any('is made again for those who are here' in line for line in again.logs))

    def with_ben(self, leaves=False):
        """Ana and Ben play, Tom comes into the waiting room, and the next round's lobby opens. (its host, the sizes of the
        sessions it made, Tom, Ben behind the Resync)"""
        host = self.host('HOST|0|2|Friday')
        code = self.fields(host)['code']
        ben = self.comes('Ben', code)
        self.assertTrue(fakes.wait_for(lambda: self.fields(host).get('can_start') is True
                                       and self.all_ready(host, 2), WAIT_S), (host.state.lines, ben.logs[-5:]))
        host.request('START')
        start = self.runs(host)
        self.assertEqual((start.stand_in, start.open_slots), ((), ()))
        bens = ben.take_start(timeout=WAIT_S)
        self.assertEqual(bens.slot, 2)
        tom = self.comes('Tom', code)
        self.pressed(host)
        old = host.session_info['rejoin']['game_id']
        again, request, asked = self.next_round(host, 2, {'1': 'Ana', '2': 'Ben'})
        self.assertEqual(request.players, 3)
        if leaves:
            tom.cancel()
        return again, asked, tom, self.comes_back('Ben', 2, old, code)


class NoServer:
    """The host's own lobby: an invite code, no server anywhere."""
    def line(self):
        for patch in (mock.patch.object(waitroom, 'LAN_KNOCK_S', 0.3), mock.patch.object(netjoin, 'OLD_ROOM_S', 5)):
            patch.start()
            self.addCleanup(patch.stop)
        return None

    def net(self):
        return fakes.network(None)

    def stands(self, host):
        return host.session_info.get('wait_room')

    def told(self, room):
        time.sleep(1.5)   # (each friend asks several times)
        return True

    def asks(self, flow, code):
        address, _port, _token = lobby.parse_invite(code)
        flow.request('JOINCODE|' + code.replace(address, '127.0.0.1'))   # the test's host is this PC
        return flow


class WithoutTheLobbyServer(NoServer, WholeGame):
    """The same games without the server."""
    def test_a_stranger_does_not_get_into_the_room(self):
        host = self.host('HOST|0|2|Friday')
        host.request('START')
        self.runs(host)
        address, port, token = lobby.parse_invite(self.fields(host)['code'])
        tom = self.player('Tom')
        tom.request(f'JOINCODE|127.0.0.1:{port}')   # no token
        self.wait_phase(tom, 'error')
        self.assertIn('invite code', ' '.join(tom.state.lines))
        self.assertEqual(host.session_info['wait_room'].room.friends(), [])

    def test_the_host_sends_a_friend_away(self):
        host = self.host('HOST|0|2|Friday')
        host.request('START')
        self.runs(host)
        with mock.patch.object(letin, 'SAY_S', 60):
            tom = self.comes('Tom', self.fields(host)['code'])
            room = host.session_info['wait_room'].room
            self.assertTrue(fakes.wait_for(lambda: room.friends() and room.friends()[0]['ready'], WAIT_S), tom.logs[-5:])
            room.send_away(room.friends()[0]['slot'])
            self.wait_phase(tom, 'error')
        self.assertIn('removed you', ' '.join(tom.state.lines))


class KeptFast(Game):
    """A host whose player.json says 'fast' from before: nobody comes into his running game, whichever way he comes."""
    WAY = ''

    def setUp(self):
        super().setUp()
        kept = self.root / 'kept-player.json'
        kept.write_text('{"join_way": "fast"}')
        patch = mock.patch.object(joinchoice.loadingchoice, '_file', lambda path=None: Path(path or kept))
        patch.start()
        self.addCleanup(patch.stop)

    def begins(self, request, friend=None):
        """The host's game runs, with `friend` in it. (its launcher, the friend's, the code)"""
        host = self.host(request)
        code, ben = self.fields(host)['code'], None
        if friend:
            ben = self.comes(friend, code)
            self.assertTrue(fakes.wait_for(lambda: self.all_ready(host, 2), WAIT_S), self.why(host, ben))
        self.assertTrue(fakes.wait_for(lambda: self.fields(host).get('can_start') is True, WAIT_S), self.why(host))
        host.request('START')
        start = self.runs(host)
        self.assertEqual((start.open_slots, start.stand_in), ((), (3,) if friend else (2, 3)))
        self.assertNotIn('join_way', self.fields(host))
        self.assertEqual((host.session_info['rejoin']['join_way'], host.session_info['rejoin']['open']), ('safe', []))
        self.assertTrue(fakes.wait_for(lambda: self.stands(host), WAIT_S), self.why(host))
        return host, ben, code

    def stays_out(self, flow, host):
        self.waits(flow)
        self.assertIsNone(flow.take_start(timeout=2), self.why(flow, host))

    def test_a_host_alone_with_places_for_later(self):
        host, _, code = self.begins('HOST|0|1+2|Friday')
        tom = self.comes('Tom', code)
        self.stays_out(tom, host)
        self.pressed(host)
        again, _request, asked = self.next_round(host, 3, {'1': 'Ana'})
        mine, his = again.take_start(timeout=WAIT_S), tom.take_start(timeout=WAIT_S)
        self.assertNotIn(None, (mine, his), self.why(again, tom))
        self.assertEqual((his.slot, his.late, mine.open_slots, len(asked)), (2, False, (), 1))

    def test_a_player_who_comes_back_beside_another(self):
        host, ben, code = self.begins('HOST|0|3|Friday', 'Ben')
        self.assertIsNotNone(ben.take_start(timeout=WAIT_S), self.why(ben))
        ben.cancel()
        back = self.player('Ben again')
        back.backend.chat_name = lambda: 'Ben'
        self.asks(back, code)
        self.stays_out(back, host)

    def test_a_public_game_asks_its_host_first(self):
        host, _, code = self.begins('HOST|1|3|Friday')
        tom = self.comes('Tom', code)
        self.stays_out(tom, host)
        self.assertIsNone((self.fields(host).get('room') or {}).get('press'))


class KeptFastWithoutTheServer(NoServer, KeptFast):
    pass


class FastGame(Game):
    """The host chose the fast way on the page."""
    WAY = 'second'

    def line(self):
        if not hasattr(relays, 'lane_bytes'):
            self.skipTest('this server brings no player of this version into a running game (OverAnOlderServer)')
        return self.server(late=True)

    def alone(self):
        """Ana plays alone, three places are open. (her launcher, the code)"""
        host = self.host('HOST|0|4|Friday')
        code = self.fields(host)['code']
        self.assertTrue(fakes.wait_for(lambda: self.fields(host).get('can_start') is True, WAIT_S), self.why(host))
        host.request('START')
        self.assertEqual(self.runs(host).open_slots, (2, 3, 4), self.why(host))
        return host, code

    def straight_in(self, flow, slot):
        start = flow.take_start(timeout=WAIT_S)
        self.assertIsNotNone(start, self.why(flow))
        self.assertEqual((start.slot, start.late), (slot, True))

    def press(self, host):
        return (self.fields(host).get('room') or {}).get('press')


class FromTheThirdOn(FastGame):
    """The second player loads by himself, who comes after him waits for the reload."""

    def test_two_three_and_four_players(self):
        host, code = self.alone()
        ben = self.comes('Ben', code)
        self.straight_in(ben, 2)
        self.assertTrue(fakes.wait_for(lambda: self.stands(host), WAIT_S), self.why(host))
        tom, ida = self.comes('Tom', code), self.comes('Ida', code)
        self.waits(tom)
        self.waits(ida)
        self.assertFalse(fakes.wait_for(lambda: self.press(host), 4))   # Ben is on his way in: nobody ends that
        self.watch.arrived.add(2)
        self.assertTrue(fakes.wait_for(lambda: len([one for one in host.session_info['wait_room'].friends if one['ready']]) == 2, WAIT_S),
                        self.why(host, tom, ida))
        self.assertIs(self.watch.room, host.session_info['wait_room'])   # the Resync knows of it (rejoin.Watch.join_possible)
        self.assertTrue(self.watch.room.waits())
        self.pressed(host)
        self.assertTrue(fakes.wait_for(lambda: len(host.session_info['wait_room'].taken) == 2, WAIT_S))
        old = host.session_info['rejoin']['game_id']
        again, request, asked = self.next_round(host, 2, {'1': 'Ana', '2': 'Ben'})
        self.assertEqual((request.players, request.open_slots), (4, ()))
        back = self.comes_back('Ben', 2, old, code)
        starts = [flow.take_start(timeout=WAIT_S) for flow in (again, back, tom, ida)]
        self.assertNotIn(None, starts, self.why(again, back, tom, ida))
        self.assertEqual((starts[0].clients, starts[0].open_slots, starts[1].slot, asked), (4, (), 2, [4]))
        self.assertEqual(sorted(start.slot for start in starts[2:]), [3, 4])
        self.assertFalse(any(getattr(start, 'late', False) for start in starts))

    def test_two_from_the_start(self):
        host = self.host('HOST|0|3|Friday')
        code = self.fields(host)['code']
        ben = self.comes('Ben', code)
        self.assertTrue(fakes.wait_for(lambda: self.fields(host).get('can_start') is True
                                       and self.all_ready(host, 2), WAIT_S), self.why(host, ben))
        host.request('START')
        self.assertEqual(self.runs(host).open_slots, (3,))
        self.assertTrue(fakes.wait_for(lambda: self.stands(host), WAIT_S), self.why(host))
        tom = self.comes('Tom', code)
        self.waits(tom)
        self.pressed(host)
        self.assertIn('Hotjoin: Tom is joining', host.session_info['wait_room'].text)

    def goes(self, host, flow, slot):
        """This player leaves the running game."""
        flow.cancel()
        self.watch.arrived.discard(slot)

    def test_the_second_player_comes_back_by_himself(self):
        host, code = self.alone()
        ben = self.comes('Ben', code)
        self.straight_in(ben, 2)
        self.watch.arrived.add(2)
        self.assertTrue(fakes.wait_for(lambda: self.stands(host), WAIT_S), self.why(host))
        self.goes(host, ben, 2)
        self.assertTrue(fakes.wait_for(lambda: host.session_info['wait_room'].alone, WAIT_S), self.why(host))
        back = self.player('Ben again')
        back.backend.chat_name = lambda: 'Ben'
        self.asks(back, code)
        start = back.take_start(timeout=WAIT_S)
        self.assertIsNotNone(start, self.why(back, host))
        self.assertIs(start.late, True)
        self.assertIsNone(self.press(host))

    def test_set_by_hand_it_is_for_everybody(self):
        with mock.patch.dict(os.environ, {joinchoice.SWITCH: 'fast'}):
            host, code = self.alone()
            for slot, name in ((2, 'Ben'), (3, 'Tom')):
                self.straight_in(self.comes(name, code), slot)
                self.watch.arrived.add(slot)
            self.assertFalse(self.stands(host))

    def test_the_stop_is_one_switch(self):
        with mock.patch.object(joinchoice, 'THIRD_BY_THE_ROOM', False):
            with mock.patch.object(joinchoice, 'FAST_OFFERED', True):
                self.assertIs(joinchoice.page_view({}, self.root / 'none.json')['every'], True)
            host, code = self.alone()
            for slot, name in ((2, 'Ben'), (3, 'Tom')):
                self.straight_in(self.comes(name, code), slot)
                self.watch.arrived.add(slot)
            self.assertFalse(self.stands(host))


class FromTheThirdOnWithoutTheServer(NoServer, FromTheThirdOn):
    def goes(self, host, flow, slot):
        super().goes(host, flow, slot)
        host.join_host(f'NATIVE_GATE DROP slot={slot} tick=700 waited_ms=0')


class AtTheServer(FastGame):
    def test_a_host_who_goes_on_alone_is_found_by_the_code(self):
        # behind a Resync, or a Continue, whose other player did not come: he had no way in until the host ended the game
        host = self.player('Ana')
        runs, save_id = self.saved(2, {'1': 'Ana', '2': 'Ben'})
        host.backend.saved_games_folder = lambda: runs
        host.backend.continue_session = lambda *_, **more: fakes.make_session(self.root / 'goes-on', 2)
        host.request(f'CONTINUE|0|{save_id}|')
        self.wait_phase(host, 'hosting')
        code = self.fields(host)['code']
        self.assertTrue(fakes.wait_for(lambda: self.fields(host).get('can_start') is True, WAIT_S), self.why(host))
        host.request('START')
        start = self.runs(host)
        self.assertEqual((start.relay_host, start.stand_in, start.open_slots), ('127.0.0.1', (2,), ()))
        self.assertTrue(fakes.wait_for(lambda: self.stands(host), WAIT_S), self.why(host))
        self.assertEqual(self.fields(host)['code'], code)
        self.plays_alone_with_a_room(host)
        self.waits(self.comes('Ben', code))
        self.pressed(host)

    def test_two_who_come_in_the_same_moment(self):
        host, code = self.alone()
        found = dict(masterclient.MasterClient(self.url, timeout=10).code(code))   # Tom's launcher has looked the running game up
        ben = self.comes('Ben', code)
        self.straight_in(ben, 2)
        self.assertTrue(fakes.wait_for(lambda: self.stands(host), WAIT_S), self.why(host))
        look, fetch, first = netjoin.JoinJob.look_up, netjoin.JoinJob.fetched_session, []

        def look_up(job, *args):
            if job.flow.backend.chat_name() == 'Tom' and not first:
                first.append(True)
                return dict(found)
            return look(job, *args)
        def slow(job, *args):   # a save's download takes some seconds
            files = fetch(job, *args)
            time.sleep(4)
            return files
        with mock.patch.object(netjoin.JoinJob, 'look_up', look_up), mock.patch.object(netjoin.JoinJob, 'fetched_session', slow):
            tom = self.comes('Tom', code)
            self.waits(tom)
        self.assertTrue(any('a third player waits' in line for line in host.logs), self.why(host, tom))
        self.assertIsNone(tom.take_start(timeout=0.1))
        game = self.master.games[host.session_info['rejoin']['game_id']]
        self.assertEqual(sorted(game.players), [1, 2])


class OverAnOlderServer(Game):
    """The fast way is chosen, and the lobby server's relay cannot take a player of this version into a running game: the
    second player waits for the reload like all others, and reads no refusal."""
    WAY = 'second'

    def test_the_second_player_too_comes_in_with_the_reload(self):
        host = self.host('HOST|0|4|Friday')
        code = self.fields(host)['code']
        self.assertTrue(fakes.wait_for(lambda: self.fields(host).get('can_start') is True, WAIT_S), self.why(host))
        self.assertIs(self.fields(host).get('late_joins'), True)
        host.request('START')
        self.runs(host)
        self.assertTrue(fakes.wait_for(lambda: self.stands(host), WAIT_S), self.why(host))
        ben = self.comes('Ben', code)
        self.waits(ben)
        self.pressed(host)
        again, request, asked = self.next_round(host, 1, {'1': 'Ana'})
        self.assertEqual((request.players, request.open_slots), (2, ()), self.left + self.why(host, ben))
        starts = [flow.take_start(timeout=WAIT_S) for flow in (again, ben)]
        self.assertNotIn(None, starts, self.why(again, ben))
        self.assertEqual((starts[0].clients, starts[1].slot, getattr(starts[1], 'late', False), asked), (2, 2, False, [2]))


class AtTheHostsOwnLobby(unittest.TestCase):
    """waitroom.LanRoom: who waits, in which place, and for how long he is here."""
    def setUp(self):
        self.now = 100.0
        self.room = waitroom.LanRoom(SimpleNamespace(), manifest={'mods': []}, keys={2: savedgames.name_key('Ben')}, players=3, never=(3,),
                                     allowed=lambda: {'x4ep1_gamestart_discover': 'Discover'}, log=lambda text: None,
                                     clock=lambda: self.now).start()

    def knock(self, number, name, ready=True, **more):
        return self.room.knock({'friend': number * 32, 'name': name, **({'room_ready': True} if ready else {}), **more})

    def test_places(self):
        self.assertEqual(self.room.gate.room, self.room)
        first = self.knock('a', 'Tom', ready=False)
        self.assertEqual((first['slot'], first['manifest']['waiting_room']), (4, True))
        self.assertNotIn('manifest', self.knock('a', 'Tom', card=customstarts.pick_card('x4ep1_gamestart_discover')))
        self.assertEqual(self.knock('b', 'Ben')['slot'], 2)          # his own place
        self.assertEqual(self.knock('c', 'Ben')['slot'], 5)          # another one with that name
        rows = {one['slot']: (one['known'], one['ready'], one['start']) for one in self.room.friends()}
        self.assertEqual(rows, {4: (0, True, 'x4ep1_gamestart_discover'), 2: (2, True, ''), 5: (0, True, '')})
        self.assertIsNone(self.room.knock({'name': 'Tom'}))          # no friend's launcher

    def test_who_is_not_heard_any_more_is_gone(self):
        self.knock('a', 'Tom')
        self.now += 15
        self.knock('b', 'Ina')
        self.now += 10
        self.assertEqual([one['name'] for one in self.room.friends()], ['Ina'])

    def test_the_last_word_stays_when_the_round_is_over(self):
        self.knock('a', 'Tom')
        self.room.take((4,))
        self.assertEqual([one['name'] for one in self.room.close()], ['Tom'])
        self.now += 60
        self.assertTrue(waitroom.comes_in(waitroom.says_of(self.knock('a', 'Tom')['says']), 4))
        late = self.knock('d', 'Ida')
        self.assertFalse(waitroom.comes_in(waitroom.says_of(late['says']), late['slot']))
        self.assertEqual([one['name'] for one in self.room.close()], ['Tom'])


if __name__ == '__main__':
    unittest.main()
