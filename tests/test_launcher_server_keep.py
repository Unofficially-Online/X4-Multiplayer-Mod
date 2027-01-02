"""x4ls server keeps its game (src/lockstep/launcher/serverkeep.py): synthetic tests of the launcher's part (no X4, no relay
process, no lobby server)."""
import dataclasses
import hashlib
import json
import os
import sys
import tempfile
import unittest
from pathlib import Path
from types import SimpleNamespace
from unittest import mock
from urllib.parse import quote

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / 'src'))
sys.path.insert(0, str(Path(__file__).resolve().parent))
from lockstep.launcher import lobby, masterclient, nethost, netlobby, rejoin, saves, serverfiles, serverkeep, serverstart, session  # noqa: E402
from test_launcher_rejoin import Clock, desync_save as collected  # noqa: E402

INFO = {'role': 'host', 'mode': 'relay', 'slot': 1, 'public': False, 'name': 'Friday', 'players': 2, 'open': [2],
        'code': 'ABCDEFGH', 'game_id': 'g1', 'secret': 's1', 'tcp_port': 47000, 'addresses': [], 'parked': [2]}


def desync_save(run_dir, tick=4321, **more):
    """A collected save whose record tells the sum of its file, as a real one's does."""
    folder = collected(run_dir, tick=tick, **more)
    save, sidecar = folder / f'desync-t{tick}.xml.gz', folder / f'desync-t{tick}.json'
    save.write_bytes(f'save of step {tick}'.encode())
    data = dict(json.loads(sidecar.read_text(encoding='utf-8')), sha256=hashlib.sha256(save.read_bytes()).hexdigest())
    sidecar.write_text(json.dumps(data), encoding='utf-8')
    return save


class KeepCase(unittest.TestCase):
    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.folder = Path(folder.name)
        self.state, self.run_dir = self.folder / 'state', self.folder / 'run'
        self.run_dir.mkdir()
        for patch in (mock.patch.object(rejoin, 'RESYNC_T0', [None]), mock.patch.object(rejoin, 'HISTORY', []),
                      mock.patch.object(rejoin, 'UNASKED', []),
                      mock.patch.object(serverkeep.progress, 'event', lambda name, **_: self.windows.append(name))):
            patch.start()
            self.addCleanup(patch.stop)
        self.clock, self.lines, self.told, self.pages, self.windows = Clock(1_000_000.0), [], [], [], []
        self.keep = self.new_keep()

    def new_keep(self, **shape):
        return serverkeep.ServerKeep(self.state, 1, log=self.lines.append, clock=self.clock, shape=shape)

    def session(self, keep=None, pid=7, step=serverkeep.BEGUN_STEPS):
        """A session that runs: its Watch (the host's, on the lobby server's relay) and its info."""
        info = dict(INFO, tell=lambda word: True)
        watch = rejoin.Watch('host', self.run_dir, self.clock() - 600, log=self.lines.append, clock=self.clock,
                             tell=lambda word: self.told.append(word) or True, echo=True,
                             where=lambda: rejoin.where_word('ABCDEFGH', 47000, []), show=self.pages.append,
                             on_saved=lambda e: self.fail('prepared ahead'), join_slots=(2,), tell_slot=lambda *a: True)
        self.log_path = self.run_dir / 'x4ls-c1.log'
        self.log_path.write_text('row\n', encoding='utf-8')
        (keep or self.keep).began(watch, info, self.run_dir, '', self.log_path, pid)
        watch.client_line(1, f'[X4LAN] NATIVE_GATE RNG tick={step} state=0')
        return watch, info

    def saves(self, watch, tick=4321):
        """X4 answers the launcher's ask in the page's state (the probe's mp_menu.save_again) with its row, then the save."""
        self.assertTrue(self.pages[-1].get('save_again'), self.pages[-1])
        watch.client_line(1, f'NATIVE_GATE RESYNC_PRESSED slot=1 insync=true at={tick} again=1')
        desync_save(self.run_dir, tick=tick)

    def turn(self, watch, exited=None, stopped=None, ended=None, kill=None, seconds=2, keep=None, saves=None):
        self.clock.now += seconds
        (keep or self.keep).poll(watch, stopped or {}, ended or {}, exited or {}, kill)
        watch.poll(saves)


class WordTests(KeepCase):
    def test_only_a_stop_tells_the_players_that_nothing_goes_on(self):
        for word, stopped in (('STOP', True), ('RESTART', False)):
            with self.subTest(word=word):
                self.told.clear()
                watch, _info = self.session()
                serverkeep.ask(self.state, 1, word)
                self.turn(watch)
                self.saves(watch, tick=4321 if stopped else 4322)
                self.turn(watch)
                end = next(w for w in self.told if w.startswith('2'))
                where = rejoin.parse_where(end[2:])
                self.assertEqual((where['code'], where.get('stopped', False)), ('ABCDEFGH', stopped))

    def test_a_stop_saves_the_game_and_has_no_next_round(self):
        watch, info = self.session()
        self.turn(watch)
        self.assertEqual(watch.phase, 'play')
        asked = self.clock()
        serverkeep.ask(self.state, 1, 'STOP')
        self.turn(watch)
        self.assertEqual((watch.phase, self.told), ('saving', ['1']))       # everyone saves; nobody is sent back into the game
        self.assertFalse(serverkeep.request_path(self.state, 1).exists())
        desync_save(self.run_dir, tick=4000)                                 # an older one is not this stop's
        self.turn(watch)
        self.assertEqual(watch.phase, 'saving')
        self.saves(watch)
        self.turn(watch)
        self.assertEqual(watch.phase, 'ending')
        watch.ended = True
        self.turn(watch)
        self.assertTrue(watch.over())
        result = self.keep.over({'outcome': 'played', 'rejoin': watch.result()})
        self.assertIsNone(rejoin.next_round(result, info))
        self.assertTrue(self.keep.done)
        answer = serverkeep.wait_answer(self.state, 1, asked, limit=1, clock=self.clock, sleep=lambda s: self.fail('waited'))
        self.assertEqual((answer['what'], answer['save']), ('stopped', 'desync-t4321.xml.gz'))
        self.assertEqual(self.windows, ['stopped'])                         # the progress window goes: no game comes back
        self.assertEqual(serverkeep.read_record(self.state, 1)['ended'], 'stopped')

    def test_a_stop_while_a_round_waits_for_its_players(self):
        """1 Jan: asked at 4:22:41, heard at 4:26:42, when the friend everybody waited for had given up."""
        from lockstep.launcher import netlobby
        game = SimpleNamespace(again=False, started_once=True, busy=False, open=lambda: False, exited=lambda: False, start=lambda form: None)
        flow = mock.Mock(**{'take_start.return_value': None})
        options = SimpleNamespace(request='CONTINUE|0|0123456789abcdef|Friday', auto=None, page_first=False, lobby_timeout=0, server=self.keep)
        serverkeep.ask(self.state, 1, 'RESTART')
        looks = []

        def sleep(_):
            looks.append(serverkeep.request_path(self.state, 1).exists())
            if len(looks) == 3:
                serverkeep.ask(self.state, 1, 'STOP')
            self.assertLess(len(looks), 9)
        with mock.patch.object(netlobby, 'hold_for_page_picks'), mock.patch.object(netlobby.time, 'sleep', sleep):
            result, start = netlobby.wait_for_start(options, flow, game, SimpleNamespace(single=False), self.lines.append)
        self.assertEqual((result['outcome'], start, self.keep.done, looks), ('closed', None, True, [True] * 3))   # (a RESTART is kept for the game)
        self.assertIn('server: stopped as asked', ' '.join(self.lines))

    def test_its_x4_that_hangs_in_the_load_waits_for_no_button(self):
        from lockstep.launcher import loadguard, netlobby
        flow = SimpleNamespace(session_info={'rejoin': {'role': 'host'}})
        for server, pressed in ((self.keep, True), (None, False)):
            guard = netlobby.load_guard(SimpleNamespace(rejoin={'role': 'host'}, server=server), flow, SimpleNamespace(), 1000, self.lines.append)
            with mock.patch.object(netlobby.progress, '_call', return_value=None):
                self.assertEqual(bool(guard.guard.asked()), pressed)
        self.assertEqual(loadguard.HANG_S, 300)

    def test_a_restart_waits_for_who_played(self):
        watch, info = self.session()
        serverkeep.ask(self.state, 1, 'RESTART')
        self.turn(watch)
        self.saves(watch)
        self.turn(watch)
        watch.ended = True
        self.turn(watch)
        result = self.keep.over({'rejoin': dict(watch.result(), came=[2])})
        self.assertFalse(self.keep.done)
        self.assertRegex(rejoin.next_round(result, info), r'^CONTINUE\|0\|.+\|Friday\|slot=1\|players=2$')
        after = rejoin.next_info(result, info, self.lines.append)
        self.assertEqual((after['came'], 'parked' in after), ([2], False))

    def test_a_game_that_cannot_be_saved_runs_on(self):
        watch, _info = self.session()
        asked = self.clock()
        serverkeep.ask(self.state, 1, 'STOP')
        self.turn(watch)
        self.turn(watch, seconds=rejoin.SAVE_WAIT_S + 60)
        self.assertEqual(watch.phase, 'failed')
        self.turn(watch)
        self.assertFalse(self.keep.done)
        self.assertEqual(serverkeep.wait_answer(self.state, 1, asked, limit=1, clock=self.clock)['what'], 'not saved')
        serverkeep.ask(self.state, 1, 'STOP')   # asked again: it is tried again
        self.turn(watch)
        self.assertEqual(watch.phase, 'saving')

    def test_a_stop_waits_for_a_player_who_is_just_joining(self):
        # 27 Dec, two real X4: the stop came while player 2 caught up; it stood at its step and its launcher said it played
        watch, _info = self.session()
        watch.relay_line('NATIVE_GATE JOIN slot=2 queued save_tick=600')
        watch.relay_line('NATIVE_GATE JOIN slot=2 catching_up first_report=600')
        asked = self.clock()
        serverkeep.ask(self.state, 1, 'STOP')
        self.turn(watch)
        self.assertEqual((watch.phase, self.keep.record['answer']['what']), ('play', 'waits'))
        self.turn(watch, seconds=60)
        self.assertEqual((watch.phase, self.told), ('play', []))
        watch.relay_line('NATIVE_GATE JOIN slot=2 joined tick=900 catch_up_s=9.0')
        self.turn(watch)
        self.assertEqual(watch.phase, 'saving')
        self.saves(watch)
        self.turn(watch)
        watch.ended = True
        self.turn(watch)
        self.keep.over({'outcome': 'played', 'rejoin': watch.result()})
        answer = serverkeep.wait_answer(self.state, 1, asked, limit=1, clock=self.clock, sleep=lambda s: self.fail('waited'))
        self.assertEqual(answer['what'], 'stopped')

    def test_on_the_lobby_servers_relay_the_servers_own_x4_says_who_comes(self):
        watch, _info = self.session()
        for row, coming in (('NATIVE_GATE JOIN_SAVE_AT tick=2339 k=2 save_tick=2369 mask=1 nonce=5 mine=1', {2}),
                            ('NATIVE_GATE JOIN_SAVED tick=2742 from=1 k=2 save_tick=2369 bytes=115 package=ab portable=cd', {2}),
                            ('NATIVE_GATE JOIN_HANDOVER tick=9894 k=2 at=9902', {2}),
                            ('NATIVE_GATE TICK tick=9900 x=1', {2}), ('NATIVE_GATE TICK tick=9910 x=1', set())):
            watch.client_line(1, '[=ERROR=] 60.90 [X4LAN] ' + row)
            self.assertEqual(set(watch.on_way), coming, row)

    def test_a_word_waits_until_the_servers_own_game_runs(self):
        # 27 Dec: X4 took the ask in its first step ('RESYNC_PRESSED at=0') and never saved
        watch, _info = self.session(step=0)
        serverkeep.ask(self.state, 1, 'STOP')
        self.turn(watch)
        self.assertEqual((watch.phase, self.keep.record['answer']['what']), ('play', 'waits'))
        self.assertIn('it waits for its own game to begin', self.lines[-1])
        watch.client_line(1, f'[X4LAN] NATIVE_GATE RNG tick={serverkeep.BEGUN_STEPS} state=0')
        self.turn(watch)
        self.assertEqual((watch.phase, self.keep.asked), ('saving', 'STOP'))

    def test_a_join_that_never_ends_holds_a_word_for_ten_minutes_only(self):
        watch, _info = self.session()
        watch.relay_line('NATIVE_GATE JOIN slot=2 queued save_tick=600')
        serverkeep.ask(self.state, 1, 'RESTART')
        self.turn(watch)
        self.turn(watch, seconds=serverkeep.JOIN_PATIENCE_S - 60)
        self.assertEqual(watch.phase, 'play')
        self.turn(watch, seconds=120)
        self.assertEqual((watch.phase, self.keep.asked), ('saving', 'RESTART'))

    def round_ends(self, watch, tick=4321):
        """The save comes, every client ends, the launcher goes on (netlobby.play_session)."""
        self.saves(watch, tick=tick)
        self.turn(watch)
        watch.ended = True
        self.turn(watch)
        self.assertTrue(watch.over())
        return self.keep.over({'outcome': 'played', 'rejoin': watch.result()})

    def answered(self, word, asked):
        return serverkeep.wait_answer(self.state, 1, asked, limit=1, clock=self.clock, word=word,
                                      sleep=lambda s: setattr(self.clock, 'now', self.clock.now + s))

    def player_asks(self, watch):
        """A player's resync in the chat, which the server does (ChatTests)."""
        watch.client_line(1, f'[X4LAN] NATIVE_GATE RNG tick={serverkeep.resynchold.HOLD_STEPS} state=0')
        self.turn(watch)
        self.clock.now += serverkeep.CHAT_CAME_S
        watch.client_line(1, '[=ERROR=] 14.45 [X4LAN] NATIVE_GATE CHAT tick=5000 slot=2 kind=say name=Ann text=resync')
        self.turn(watch)
        self.assertEqual((watch.phase, self.keep.asked), ('saving', 'RESTART'))

    def test_a_stop_while_a_players_resync_is_saved_takes_that_save(self):
        watch, info = self.session()
        self.player_asks(watch)
        asked = self.clock()
        serverkeep.ask(self.state, 1, 'STOP')
        self.turn(watch)
        self.assertFalse(serverkeep.request_path(self.state, 1).exists())
        result = self.round_ends(watch)
        self.assertTrue(rejoin.parse_where(next(w for w in self.told if w.startswith('2'))[2:]).get('stopped'))
        self.assertIsNone(rejoin.next_round(result, info))
        self.assertEqual((self.keep.done, self.told.count('1')), (True, 1))
        self.assertEqual(self.answered('STOP', asked)['what'], 'stopped')
        self.assertEqual(serverkeep.read_record(self.state, 1)['ended'], 'stopped')

    def test_a_stop_while_a_players_resync_cannot_be_saved_is_told_so(self):
        watch, _info = self.session()
        self.player_asks(watch)
        asked = self.clock()
        serverkeep.ask(self.state, 1, 'STOP')
        self.turn(watch)
        self.turn(watch, seconds=rejoin.SAVE_WAIT_S + 60)
        self.assertEqual(watch.phase, 'failed')
        self.turn(watch)
        self.assertEqual((self.answered('STOP', asked)['what'], self.keep.asked, self.keep.done), ('not saved', None, False))
        self.turn(watch)
        self.assertEqual((watch.phase, self.keep.asked), ('failed', None))   # the word is used up: no stop an hour later

    def test_a_stop_behind_the_end_word_of_a_players_resync_stops_the_next_round(self):
        watch, info = self.session()
        self.player_asks(watch)
        self.saves(watch)
        self.turn(watch)
        self.assertEqual(watch.phase, 'ending')                             # the players know where the game goes on
        asked = self.clock()
        serverkeep.ask(self.state, 1, 'STOP')
        watch.ended = True
        self.turn(watch)
        result = self.keep.over({'rejoin': dict(watch.result(), came=[2])})
        self.assertIsNotNone(rejoin.next_round(result, info))
        self.assertIsNone(self.answered('STOP', asked))                     # 'restarts' is no answer to a stop
        watch, info = self.session(step=0)
        self.turn(watch)
        self.assertEqual(self.keep.record['answer']['what'], 'waits')
        watch.client_line(1, f'[X4LAN] NATIVE_GATE RNG tick={serverkeep.BEGUN_STEPS} state=0')
        self.turn(watch)
        self.assertIsNone(rejoin.next_round(self.round_ends(watch, tick=4400), info))
        self.assertEqual(self.answered('STOP', asked)['what'], 'stopped')

    def test_a_restart_asked_during_a_players_resync_is_that_one(self):
        for when in ('saving', 'ending', 'between'):
            with self.subTest(when=when):
                self.told.clear()
                self.keep = self.new_keep()
                self.clock.now += serverkeep.CHAT_AGAIN_S
                watch, _info = self.session()
                self.player_asks(watch)
                asked = self.clock()
                if when == 'saving':
                    serverkeep.ask(self.state, 1, 'RESTART')
                self.turn(watch)
                tick = {'saving': 4501, 'ending': 4502, 'between': 4503}[when]
                self.saves(watch, tick=tick)
                self.turn(watch)
                if when == 'ending':
                    serverkeep.ask(self.state, 1, 'RESTART')
                watch.ended = True
                self.turn(watch)
                self.keep.over({'rejoin': watch.result()})
                if when == 'between':
                    self.clock.now += 20
                    asked = self.clock()
                    serverkeep.ask(self.state, 1, 'RESTART')
                    self.assertIsNone(self.answered('RESTART', asked))
                else:
                    self.assertEqual(self.answered('RESTART', asked)['what'], 'restarts')
                watch, _info = self.session()
                if when == 'between':
                    self.assertEqual(self.answered('RESTART', asked)['what'], 'restarts')
                self.assertFalse(serverkeep.request_path(self.state, 1).exists())
                self.turn(watch)
                self.turn(watch)
                self.assertEqual((watch.phase, self.keep.asked, self.told.count('1')), ('play', None, 1))

    def test_a_restart_asked_in_a_later_round_is_a_new_one(self):
        watch, _info = self.session()
        self.player_asks(watch)
        self.round_ends(watch)
        self.session()
        watch, _info = self.session()                                        # (a crash later: its start is not that restart)
        serverkeep.ask(self.state, 1, 'RESTART')
        self.turn(watch)
        self.assertEqual((watch.phase, self.keep.asked), ('saving', 'RESTART'))

    def test_an_answer_to_another_word_is_none(self):
        self.keep.record = {'format': serverkeep.FORMAT, 'info': {}}
        for said, what, word, mine in (('RESTART', 'restarts', 'STOP', False), ('RESTART', 'not saved', 'STOP', False),
                                       ('STOP', 'not saved', 'RESTART', False), ('RESTART', 'restarts', 'RESTART', True),
                                       ('STOP', 'stopped', 'STOP', True), ('STOP', 'stopped', 'RESTART', True),   # nothing comes after it
                                       ('RESTART', 'restarts', None, True)):
            with self.subTest(said=said, what=what, word=word):
                self.keep.asked = said
                self.keep.answer(what)
                self.assertEqual(self.answered(word, self.clock()) is not None, mine)

    def test_a_word_that_waits_outlives_a_crash(self):
        watch, _info = self.session()
        watch.relay_line('NATIVE_GATE JOIN slot=2 queued save_tick=600')
        serverkeep.ask(self.state, 1, 'STOP')
        self.turn(watch)
        again, _info = self.session()
        self.turn(again)
        self.assertEqual((again.phase, self.keep.asked), ('saving', 'STOP'))

    def test_the_command_waits_longer_for_a_server_that_waits(self):
        begun = self.clock()
        self.keep.record = {'format': serverkeep.FORMAT, 'info': {}}
        self.keep.asked = 'STOP'
        self.keep.answer('waits')
        answer = serverkeep.wait_answer(self.state, 1, begun, limit=5, clock=self.clock,
                                        sleep=lambda s: setattr(self.clock, 'now', self.clock.now + s))
        self.assertIsNone(answer)
        self.assertGreaterEqual(self.clock() - begun, serverkeep.JOIN_PATIENCE_S)

    def test_a_word_left_from_before_and_an_unknown_one_do_nothing(self):
        serverkeep.ask(self.state, 1, 'STOP')
        keep = self.new_keep()
        watch, _info = self.session(keep)
        self.turn(watch, keep=keep)
        serverkeep.request_path(self.state, 1).write_text('format c:', encoding='ascii')
        self.turn(watch, keep=keep)
        self.assertEqual((watch.phase, self.told), ('play', []))
        self.assertRaises(ValueError, serverkeep.ask, self.state, 1, 'DELETE')


class ChatTests(KeepCase):
    """A player of a server's game writes resync in the chat (owner, 31 Dec 2026: nobody sits at a server to press it)."""
    LATER = serverkeep.CHAT_CAME_S + 1

    def session(self, keep=None, pid=7, step=601):
        """A round past its first steps whose players have been there for two minutes."""
        watch, info = super().session(keep, pid, step)
        self.turn(watch)
        self.clock.now += self.LATER
        self.watch = watch
        return watch, info

    def says(self, watch, slot, text, tick=5000, kind='say'):
        """The row the server's own X4 writes for a line of the chat (a log of 30 Dec: '[=ERROR=] 14.45 [X4LAN] ...')."""
        watch.client_line(1, f'[=ERROR=] 14.45 [X4LAN] NATIVE_GATE CHAT tick={tick} slot={slot} kind={kind} '
                             f'name=Ann text={quote(text, safe="._~-")}')
        self.turn(watch)

    def apart(self, watch, start=700):
        """The sync view's rows as the logs have them: without NATIVE_GATE."""
        watch.client_line(1, f'[=ERROR=] 8002.92 [X4LAN] SYNCVIEW_OUT first={start} compared=900 mismatches=1 diverged=true')
        watch.client_line(1, f'[=ERROR=] 8002.92 [X4LAN] SYNCVIEW_SPLIT kind=apart start={start} last=760 steps=61 why=stays')

    def shows(self, watch, text):
        """A line of X4's own that has other words in it."""
        watch.client_line(1, '[=ERROR=] 74.86 Widget system warning. Changing the alpha to 0 of a fontstring element with a text. '
                             f"Text '{text}' will not be visible. To prevent this warning call SetText(fontstring, \"\") prior to "
                             'SetTextColor()')

    def saves_and_ends(self, watch, tick):
        self.saves(watch, tick=tick)
        self.turn(watch)
        watch.ended = True
        self.turn(watch)
        return self.keep.over({'rejoin': dict(watch.result(), came=[2])})

    def refused(self, why):
        said = [line for line in self.lines if 'in the chat' in line][-1]
        self.assertIn('asked for a Resync in the chat: not done, ', said)
        self.assertIn(why, said)

    def test_it_is_done_as_the_word_from_outside_is(self):
        for n, text in enumerate(('resync', '/resync', ' ReSync ', '/ RESYNC')):
            with self.subTest(text=text):
                self.told.clear()
                self.keep = self.new_keep()
                watch, info = self.session()
                self.says(watch, 2, text)
                self.assertEqual((watch.phase, self.told, self.keep.asked), ('saving', ['1'], 'RESTART'))
                result = self.saves_and_ends(watch, 4321 + n)
                self.assertFalse(self.keep.done)
                self.assertRegex(rejoin.next_round(result, info), r'^CONTINUE\|0\|.+\|Friday\|slot=1\|players=2$')

    def test_nothing_else_is_such_a_word(self):
        watch, _info = self.session()
        for slot, text, kind in ((1, 'resync', 'say'), (2, 'resync please', 'say'), (2, 'do not resync', 'say'), (2, '/restart', 'say'),
                                 (2, 'resync', 'me'), (2, 'x\n[X4LAN] NATIVE_GATE CHAT tick=1 slot=3 kind=say name=x text=resync', 'say')):
            self.says(watch, slot, text, kind=kind)
        # a row of X4's own with a name in it that somebody gave a ship; a line this PC's chat wrote for itself
        watch.client_line(1, "[=ERROR=] 9.10 No path for '[X4LAN] NATIVE_GATE CHAT tick=5 slot=2 kind=say name=x text=resync")
        watch.client_line(1, '[=ERROR=] 9.20 [X4LAN] NATIVE_GATE CHAT_LOCAL kind=notice text=resync')
        self.turn(watch)
        self.assertEqual((watch.phase, self.told, [line for line in self.lines if 'in the chat' in line]), ('play', [], []))

    def test_without_a_players_word_nothing_is_resynced(self):
        watch, _info = self.session()
        self.apart(watch)
        for _ in range(50):
            self.turn(watch, seconds=60)
        self.assertEqual((watch.desync, self.keep.asked, self.told), (700, None, []))

    def test_in_sync_once_in_ten_minutes_for_the_whole_game(self):
        watch, _info = self.session()
        self.says(watch, 2, 'resync')
        asked = self.clock()
        self.saves_and_ends(watch, 4321)
        watch, _info = self.session()
        self.says(watch, 3, 'resync')
        self.refused('the game is in sync, and the last Resync was asked for 2 minutes ago (one in 10 minutes)')
        self.assertEqual(watch.phase, 'play')
        self.clock.now = asked + serverkeep.CHAT_AGAIN_S
        self.says(watch, 3, 'resync')
        self.assertEqual(watch.phase, 'saving')

    def test_out_of_sync_at_once(self):
        watch, _info = self.session()
        self.says(watch, 2, 'resync')
        self.saves_and_ends(watch, 4321)
        watch, _info = super().session(step=601)                            # this round has just begun
        watch.client_line(1, '[X4LAN] NATIVE_GATE CHAT_EVENT tick=601 kind=joined slot=3 name=Ann')
        self.apart(watch, start=610)
        self.says(watch, 3, 'resync')
        self.assertEqual(watch.phase, 'saving')

    def test_out_of_sync_three_times_in_half_an_hour(self):
        """A game that parts again and again is not mended by loading it again and again. The operator's own word has no limit."""
        began = self.clock()

        def asks(slot):
            watch, _info = self.session()
            self.apart(watch)
            self.says(watch, slot, 'resync')
            return watch
        for n in range(rejoin.BY_ITSELF_MAX):
            self.assertEqual(asks(2 + n).phase, 'saving')                   # whoever asks: they count together
            self.saves_and_ends(self.watch, 4321 + n)
        watch = asks(6)
        self.assertNotEqual(watch.phase, 'saving')
        self.refused('the game is out of sync, and it was resynced 3 times within 30 minutes: again in')
        for n in range(2):
            serverkeep.ask(self.state, 1, 'RESTART')
            self.turn(watch)
            self.assertEqual((watch.phase, self.keep.asked), ('saving', 'RESTART'))
            self.saves_and_ends(watch, 5000 + n)
            watch, _info = self.session()
        self.clock.now = began + rejoin.BY_ITSELF_WITHIN_S + 2 * self.LATER    # the first of the three is that old
        self.assertEqual(asks(2).phase, 'saving')

    def test_without_a_word_after_five_minutes(self):
        """Nobody says anything: the server does it by itself, and it is one of the three."""
        for n in range(rejoin.BY_ITSELF_MAX + 1):
            watch, info = self.session()
            watch.by_itself = True
            self.apart(watch)
            began = self.clock()
            while self.clock() - began < 700 and watch.phase != 'saving':
                self.turn(watch)
            if n == rejoin.BY_ITSELF_MAX:
                break
            self.assertEqual((watch.phase, self.keep.asked, self.clock() - began), ('saving', 'RESTART', rejoin.BY_ITSELF_S))
            self.assertIn('server: out of sync for 5 minutes: the game is saved and started again', self.lines)
            result = self.saves_and_ends(watch, 4321 + n)
            self.assertRegex(rejoin.next_round(result, info), r'^CONTINUE')
        self.assertNotEqual(watch.phase, 'saving')
        self.says(watch, 2, 'resync')                                       # a player's word counts with them
        self.refused('it was resynced 3 times within 30 minutes: again in')
        serverkeep.ask(self.state, 1, 'RESTART')                            # the operator's does not
        self.turn(watch)
        self.assertEqual(watch.phase, 'saving')

    def test_a_split_that_matched_again_is_in_sync(self):
        watch, _info = self.session()
        self.keep.resynced = self.clock()
        watch.client_line(1, '[=ERROR=] 8002.92 [X4LAN] SYNCVIEW_OUT first=700 compared=900 mismatches=1 diverged=true')
        watch.client_line(1, '[=ERROR=] 8005.53 [X4LAN] SYNCVIEW_SPLIT kind=healed start=700 last=700 steps=1')
        self.says(watch, 2, 'resync')
        self.refused('the game is in sync')

    def test_the_limits_rest_on_rows_that_begin_their_line(self):
        split = ('SYNCVIEW_OUT first=1 compared=900 mismatches=1 diverged=true', 'SYNCVIEW_SPLIT kind=apart start=1 last=1 steps=1')
        for mark in ('', '[X4LAN] ', '[=ERROR=] 9.10 [X4LAN] ', 'NATIVE_GATE ', "' [X4LAN] NATIVE_GATE "):
            with self.subTest(mark=mark):
                self.keep = self.new_keep()
                watch, _info = self.session()
                self.keep.resynced = self.clock()
                for text in split:
                    self.shows(watch, mark + text)
                    watch.client_line(1, '[=ERROR=] 9.10 [X4LAN] NATIVE_GATE NOTICE_LOG text=' + mark + text)
                self.says(watch, 2, 'resync')
                self.refused('the game is in sync, and the last Resync was asked for 0 minutes ago')
                self.assertEqual((watch.desync, watch.client_split), (None, None))
        watch, _info = super().session(step=10)                             # nor does a round get older by one
        self.shows(watch, '[X4LAN] NATIVE_GATE A tick=99999')
        watch.client_line(1, '[X4LAN] NATIVE_GATE NOTICE_LOG text=NATIVE_GATE A tick=99999')
        self.says(watch, 2, 'resync', tick=10)
        self.refused('this round is at step 10: not before step 600')

    def test_so_does_what_a_word_waits_for(self):
        watch, _info = self.session()
        for text in ('NATIVE_GATE JOIN_SAVE_AT tick=900 k=3 save_tick=930 mask=1', 'NATIVE_GATE SESSION_ENDED slot=p1 cause=stop reason=8 ',
                     'PLAYER_SAVE postponed name=desync-t1 why=call', 'NATIVE_GATE MP_MENU_AT_START'):
            self.shows(watch, text)
        self.assertEqual((watch.on_way, watch.stopped, watch.put_off, watch.left_game), ({}, None, None, False))
        self.says(watch, 2, 'resync')
        self.shows(watch, 'PLAYER_SAVE_GAVE_UP name=desync-t99999 why=x')
        self.turn(watch)
        self.assertEqual((watch.phase, self.keep.asked), ('saving', 'RESTART'))

    def test_in_sync_not_for_one_who_just_came_in(self):
        watch, _info = self.session()
        watch.client_line(1, '[=ERROR=] 14.45 [X4LAN] NATIVE_GATE CHAT_EVENT tick=4900 kind=joined slot=3 name=Ann')
        self.says(watch, 3, 'resync')
        self.refused('player 3 asked for a Resync in the chat: not done, the game is in sync, and they are in it for less than 2 minutes')
        self.clock.now += self.LATER
        self.says(watch, 3, 'resync')
        self.assertEqual(watch.phase, 'saving')
        self.saves_and_ends(watch, 4321)
        self.clock.now += serverkeep.CHAT_AGAIN_S
        watch, _info = super().session(step=601)                            # everybody came in with this round
        self.says(watch, 2, 'resync')
        self.refused('less than 2 minutes')

    def test_never_while_something_is_under_way(self):
        watch, _info = super().session(step=599)
        self.apart(watch, start=500)
        self.says(watch, 2, 'resync', tick=599)
        self.refused('this round is at step 599: not before step 600')
        watch.relay_line('NATIVE_GATE JOIN slot=3 queued save_tick=620')
        self.says(watch, 2, 'resync', tick=610)
        self.refused('player 3 is just joining')
        serverkeep.ask(self.state, 1, 'STOP')                               # it waits for that player
        self.turn(watch)
        self.says(watch, 2, 'resync')
        self.refused('a Resync or a stop is under way already')
        self.assertEqual((self.told, self.keep.asked), ([], None))
        watch.relay_line('NATIVE_GATE JOIN slot=3 joined tick=900 catch_up_s=9.0')
        self.turn(watch)
        self.assertEqual((watch.phase, self.keep.asked), ('saving', 'STOP'))
        self.says(watch, 2, 'resync')
        self.refused('a Resync or a stop is under way already')
        self.assertEqual(self.keep.asked, 'STOP')

    def test_two_players_at_once_are_one_resync(self):
        watch, _info = self.session()
        row = '[=ERROR=] 14.45 [X4LAN] NATIVE_GATE CHAT tick=5000 slot={} kind=say name=Ann text=resync'
        for slot in (2, 3):
            watch.client_line(1, row.format(slot))
        self.turn(watch)
        self.assertEqual([line for line in self.lines if 'in the chat' in line],
                         ['server: player 2 asked for a Resync in the chat: the game is saved and started again',
                          'server: player 3 asked for a Resync in the chat: not done, a Resync or a stop is under way already'])

    def test_a_game_of_a_person_hears_no_such_word(self):
        watch, _info = self.session()
        watch.server = None                                                  # (rejoin.Watch of every other host)
        watch.client_line(1, '[=ERROR=] 14.45 [X4LAN] NATIVE_GATE CHAT tick=5000 slot=2 kind=say name=Ann text=resync')
        self.turn(watch)
        self.assertEqual((watch.phase, self.told), ('play', []))


class CrashTests(KeepCase):
    def test_x4_gone_goes_on_from_the_newest_save_and_the_players_hear_it(self):
        desync_save(self.run_dir)
        watch, info = self.session()
        self.turn(watch, exited={1: 3221225477})
        self.assertEqual(watch.phase, 'ending')
        self.assertTrue(self.told[-1].startswith('2:'))
        self.turn(watch, exited={1: 3221225477}, seconds=rejoin.RESTART_TELL_S + 1)
        self.assertTrue(watch.over())
        result = self.keep.over({'rejoin': watch.result()})
        self.assertIn('|open=2', rejoin.next_round(result, info))
        self.assertEqual(len(self.keep.again), 1)

    def test_a_lost_line_goes_on_from_the_save_x4_makes_at_the_stop(self):
        """X4 writes its gate's STOP row, saves the game and says then that the session ended. Until 31 Dec 2026 the server took
        the newest save at the STOP row: the one its round had begun with, two minutes older."""
        desync_save(self.run_dir, tick=100)
        watch, _info = self.session()
        lost = {1: 193}
        for _ in range(4):                                             # X4 saves
            self.turn(watch, stopped=lost)
            self.assertEqual((watch.busy(), self.told), (False, []))
        keeper = SimpleNamespace(milestone_pending=[{'local': True}], zipping=lambda: False)
        watch.client_line(1, 'NATIVE_GATE SESSION_ENDED slot=1 cause=stop reason=193')
        self.turn(watch, stopped=lost, ended={1: 'stop'}, saves=keeper)   # the save is made, its copy is on the way
        self.assertEqual(watch.phase, 'restart')
        desync_save(self.run_dir, tick=3841)
        keeper.milestone_pending.clear()
        self.turn(watch, stopped=lost, ended={1: 'stop'}, saves=keeper)
        self.turn(watch, stopped=lost, ended={1: 'stop'}, saves=keeper, seconds=rejoin.RESTART_TELL_S + 1)
        self.assertEqual((watch.over(), watch.result()['tick']), (True, 3841))
        self.assertTrue(any('restart from desync-t3841' in line for line in self.lines), self.lines)

    def slow_writer(self, seconds, tick=1234):
        """A round continued from step 4262 of the round before loses its line at its own step 1234. X4 says in one second that it
        saves and that the session ended; the file has its name `seconds` later (31 Dec 2026: 10 s). The watch, once it is over."""
        before = desync_save(self.folder / 'before', tick=4262)
        watch, _info = self.session()
        watch.origin = rejoin.origin_entry(before)
        profile = self.folder / 'profile'
        profile.mkdir()
        context = {'session': {'players': 2, 'mode': 'coop', 'base_start': 'x4ep1_gamestart_tutorial1'}, 'recipe': {}}
        keeper = saves.Collector(self.run_dir / 'saves', keep=2, tick_hz=30, log=self.lines.append, context=context)
        wall = mock.Mock(time=self.clock, monotonic=self.clock, strftime=saves.time.strftime)
        writing, body = profile / 'other-name', b'the world at the stop'
        with mock.patch.object(saves, 'time', wall):
            keeper.line(1, f'[X4LAN] NATIVE_GATE LOCAL_SAVE written name=connection-lost-t{tick} tick={tick} file=x4online_lost.xml.gz '
                           f'slot=1 save=x4online_lost ok=true at={tick}', profile)
            watch.client_line(1, 'NATIVE_GATE SESSION_ENDED slot=1 cause=stop reason=193')
            began = self.clock()
            while not watch.over() and self.clock() - began < 400:
                for _ in range(20):                                     # the launcher looks ten times a second
                    self.clock.now += 0.1
                    if self.clock() - began >= seconds and not writing.exists() and keeper.milestone_pending:
                        writing.write_bytes(body)
                        os.utime(writing, (self.clock(), self.clock()))
                        writing.replace(profile / 'x4online_lost.xml.gz')
                        seconds = 1e9
                    keeper.poll()
                self.turn(watch, stopped={1: 193}, ended={1: 'stop'}, saves=keeper, seconds=0)
        self.waited = self.clock() - began
        return watch

    def test_a_slow_writers_save_is_the_one_the_game_goes_on_from(self):
        watch = self.slow_writer(10)
        self.assertEqual((watch.over(), watch.result()['tick']), (True, 1234), self.lines)
        self.assertLess(self.waited, 30)
        self.assertEqual(sum('X4 still writes the save made at the stop' in line for line in self.lines), 1, self.lines)
        self.assertTrue(any('restart from connection-lost-t1234' in line for line in self.lines), self.lines)

    def test_a_writer_that_never_ends_costs_its_limit_and_the_save_before_is_taken(self):
        watch = self.slow_writer(1000)
        self.assertEqual((watch.over(), watch.result()['tick']), (True, 4262), self.lines)
        self.assertLess(self.waited, rejoin.STOP_SAVE_WAIT_S + 10)
        self.assertTrue(any('connection-lost-t1234 not found' in line for line in self.lines), self.lines)

    def test_a_stop_without_a_save_is_waited_for_a_minute_only(self):
        desync_save(self.run_dir, tick=100)
        watch, _info = self.session()
        self.turn(watch, stopped={1: 193})
        self.turn(watch, stopped={1: 193}, seconds=serverkeep.SAVE_AT_STOP_S - 1)
        self.assertFalse(watch.busy())
        self.turn(watch, stopped={1: 193})
        self.turn(watch, stopped={1: 193}, seconds=rejoin.RESTART_TELL_S + 1)
        self.assertEqual((watch.over(), watch.result()['tick']), (True, 100))
        self.assertTrue(any('goes on from the newest save there is' in line for line in self.lines), self.lines)

    def test_x4_that_falls_while_it_saves_is_not_waited_for(self):
        desync_save(self.run_dir, tick=100)
        watch, _info = self.session()
        self.turn(watch, stopped={1: 193})
        self.assertFalse(watch.busy())
        self.turn(watch, stopped={1: 193}, exited={1: 3221225477})
        self.assertTrue(watch.busy())

    def test_x4_gone_without_a_save_ends_the_round(self):
        watch, _info = self.session()
        self.turn(watch, exited={1: 1})
        self.turn(watch, exited={1: 1})
        self.assertFalse(watch.busy() or watch.over())
        self.assertEqual(self.told, [])
        self.assertEqual(len(self.keep.again), 1)
        self.assertIsNotNone(self.keep.once_more(lobby.LobbyOptions(), 'the round ended'))
        self.assertEqual(len(self.keep.again), 1)   # one event is one start
        self.assertIsNotNone(self.keep.once_more(lobby.LobbyOptions(), 'the round failed'))
        self.assertEqual(len(self.keep.again), 2)   # the next one is its own

    def test_x4_gone_with_its_line_uses_no_start(self):
        watch, _info = self.session()
        self.turn(watch, exited={1: 1})
        self.assertEqual(len(self.keep.again), 1)
        self.assertIsNotNone(self.keep.once_more(lobby.LobbyOptions(), 'the round ended', counted=False))
        self.assertEqual(self.keep.again, [])

    def test_x4_gone_while_it_saves_takes_the_save_before(self):
        desync_save(self.run_dir, tick=100)
        watch, _info = self.session()
        serverkeep.ask(self.state, 1, 'RESTART')
        self.turn(watch)
        self.assertEqual(watch.phase, 'saving')
        self.turn(watch, exited={1: 1})
        self.turn(watch, exited={1: 1}, seconds=rejoin.RESTART_TELL_S + 1)
        self.assertEqual((watch.over(), watch.result()['tick']), (True, 100))

    def test_the_fourth_crash_within_half_an_hour_ends_the_server(self):
        desync_save(self.run_dir)
        for n in range(serverkeep.AGAIN_MAX + 1):
            watch, _info = self.session()
            self.turn(watch, exited={1: 1})
            self.assertEqual(watch.busy(), n < serverkeep.AGAIN_MAX)
        self.assertIsNone(self.keep.once_more(lobby.LobbyOptions(), 'the round ended'))
        self.clock.now += serverkeep.AGAIN_WITHIN_S
        self.assertIsNotNone(self.keep.once_more(lobby.LobbyOptions(), 'the round ended'))

    def test_an_x4_whose_log_stands_still_is_closed(self):
        watch, _info = self.session(pid=77)
        killed, looks = [], int(serverkeep.HUNG_S / 50)
        for _ in range(3):
            self.log_path.write_text(self.log_path.read_text() + 'row\n')
            for _look in range(looks):
                self.turn(watch, kill=killed.append, seconds=50)
        self.assertEqual(killed, [])
        for _look in range(3):
            self.turn(watch, kill=killed.append, seconds=50)
        self.assertEqual(killed, [77])

    def test_a_pc_that_slept_closes_no_healthy_x4(self):
        watch, _info = self.session(pid=77)
        killed = []
        self.turn(watch, kill=killed.append)
        self.turn(watch, kill=killed.append, seconds=8 * 3600)   # the first look after waking: X4 has not written yet
        self.turn(watch, kill=killed.append)
        self.assertEqual(killed, [])


class NextStartTests(KeepCase):
    def options(self, **kw):
        return dataclasses.replace(lobby.LobbyOptions(), request='HOST|0|1+1|Friday', auto_start=True,
                                   master_url='https://lobby.example', **kw)

    def test_a_save_the_cut_line_left_damaged_is_passed_over(self):
        self.session()
        desync_save(self.run_dir, tick=1000)
        desync_save(self.run_dir, tick=2000).write_bytes(bytes(17))   # as long as before, all zeros
        self.assertIsNotNone(self.new_keep().options(self.options()))
        said = '\n'.join(self.lines)
        self.assertIn('desync-t2000.xml.gz is damaged', said)
        self.assertIn('goes on with the last game from desync-t1000.xml.gz', said)

    def test_the_next_start_knows_the_reload_that_ended_the_session(self):
        """The next round may fall before its session begins: then it is this record that goes on, and the waiting room counted
        nothing (letin.Door)."""
        _watch, info = self.session()
        desync_save(self.run_dir)
        self.keep.room_closed(dict(info, let_in=[{'at': 1.0, 'by_itself': True, 'new': True, 'keys': ['tom'], 'got_in': []}]))
        self.assertEqual(self.new_keep().options(self.options()).rejoin['let_in'][0]['keys'], ['tom'])
        self.keep.room_closed(dict(info))
        self.assertEqual(self.new_keep().options(self.options()).rejoin['let_in'], [])

    def test_the_next_start_goes_on_with_the_last_game(self):
        desync_save(self.run_dir)
        self.session()
        o = self.new_keep(slots=4, public=True).options(self.options())
        self.assertRegex(o.request, r'^CONTINUE\|1\|.+\|Friday\|slot=1\|players=2\|open=2$')
        self.assertIn('server: this game has 2 places and keeps them; a game with 4 begins with --new', self.lines)
        self.assertEqual((o.rejoin['game_id'], o.rejoin['secret'], o.auto_start), ('g1', 's1', True))
        json.dumps(o.rejoin)   # nothing of the old process in it

    def safe_session(self, **more):
        """A running server's game with the common reload: player 2 played in its save, 3 was let in behind it."""
        self.session()
        self.keep.record['info'].update({'players': 3, 'open': [], 'parked': [], 'never': [3], 'join_way': 'safe',
                                         'seated': {'2': 'Tobi', '3': 'Kim'}}, **more)
        self.keep.write()

    def test_with_the_common_reload_everybody_loads_with_it_in_his_own_place(self):
        desync_save(self.run_dir, players=3)
        came_with = next(iter(rejoin.game_saves(self.run_dir)))['id']
        self.safe_session(brought={'3': {'start': 'x4ep1_gamestart_fight', 'card': None, 'save': came_with}})
        o = self.new_keep().options(self.options())
        self.assertNotIn('open=', o.request)
        self.assertEqual((o.rejoin['came'], o.rejoin['parked'], o.start_after), ([3], [], rejoin.START_AFTER_S))
        self.assertEqual((o.rejoin['friends']['3']['name'], o.rejoin['friends']['3']['start']), ('Kim', 'x4ep1_gamestart_fight'))
        json.dumps(o.rejoin)

    def test_with_the_common_reload_a_place_nobody_had_is_not_waited_for(self):
        desync_save(self.run_dir, players=3)
        self.safe_session(seated={'2': 'Tobi'}, parked=[3])
        o = self.new_keep().options(self.options())
        self.assertNotIn('open=', o.request)
        self.assertEqual((o.rejoin.get('came') or [], o.rejoin['parked']), ([], [3]))

    def test_with_the_common_reload_the_save_is_prepared_ahead_as_any_hosts(self):
        for way, ahead in (('safe', True), ('fast', False)):
            watch = SimpleNamespace(where=None, on_saved=print)
            self.keep.began(watch, dict(INFO, join_way=way), self.run_dir, '')
            self.assertEqual(watch.on_saved is print, ahead)

    def test_a_start_behind_a_cut_line_takes_the_code_from_the_waiting_room(self):
        """While the game runs its room holds the code: the lobby server gives the game that continues the ended one a new one."""
        desync_save(self.run_dir)
        watch, _info = self.session()
        held = []
        self.keep.room = lambda: held[-1] if held else None
        self.turn(watch)
        self.assertEqual(nethost.code_holder(self.new_keep().options(self.options()).rejoin), {'game_id': 'g1', 'secret': 's1'})
        for room in ('r1', 'r2'):   # (the server forgot the first room: another one was opened)
            held.append({'game_id': room, 'secret': 's' + room})
            self.turn(watch)
            o = self.new_keep().options(self.options())
            self.assertEqual(nethost.code_holder(o.rejoin), held[-1])
            self.assertEqual((o.rejoin['game_id'], o.rejoin['secret']), ('g1', 's1'))   # its players are told by the game itself

    def test_no_game_or_no_save_is_a_new_game(self):
        self.assertIsNone(self.keep.options(self.options()))
        self.session()
        self.assertIsNone(self.new_keep().options(self.options()))

    def test_the_rounds_go_on_until_it_is_stopped(self):
        desync_save(self.run_dir)
        seen, told, pauses = [], [], []

        def lobby_run(o):
            seen.append(o.request.split('|')[0])
            if len(seen) == 1:
                self.session(o.server)
                return {'outcome': 'played', 'ended': 'session over'}
            if len(seen) == 2:
                raise SystemExit('the lobby server did not answer')
            o.server.done = True
            return {'outcome': 'played', 'ended': 'restart after a desync'}
        result = serverkeep.run(self.options(), self.keep, lobby_run=lobby_run, tell=lambda o, log: told.append(o.request),
                                sleep=pauses.append, line=lambda *a, **k: False)
        self.assertEqual((seen, result['outcome']), (['HOST', 'CONTINUE', 'CONTINUE'], 'played'))
        self.assertEqual((len(told), pauses), (2, [serverkeep.AGAIN_PAUSE_S] * 2))

    def line(self, answers):
        """A lobby server whose /health answers so, one after the other: None = no line."""
        def health():
            answer = answers.pop(0)
            if isinstance(answer, str):
                raise masterclient.MasterError(answer)
            return answer
        return SimpleNamespace(health=health)

    def test_a_line_that_is_gone_uses_up_no_start(self):
        desync_save(self.run_dir)
        rounds, waits = [], []
        answers = [{}] + ['unreachable'] * 10 + [{}]   # there at first; then five minutes, and a router that is back

        def lobby_run(o):
            rounds.append(o.request.split('|')[0])
            if len(rounds) == 1:
                self.session(o.server)
            if len(rounds) == 6:
                o.server.done = True
            if len(rounds) > 1 and len(rounds) < 6:
                answers.extend(['unreachable', {}])
                raise SystemExit('the lobby server did not answer')
            return {'outcome': 'played', 'ended': 'session over'}
        with mock.patch.object(masterclient, 'MasterClient', return_value=self.line(answers)):
            result = serverkeep.run(self.options(), self.keep, lobby_run=lobby_run, tell=lambda o, log: None, sleep=waits.append)
        self.assertEqual((len(rounds), result['outcome'], self.keep.again), (6, 'played', []))
        self.assertEqual(waits.count(serverkeep.LINE_LOOK_S), 14)
        self.assertEqual(sum('cannot be reached' in s for s in self.lines), 5)   # once each time, not at every look

    def test_the_first_round_waits_for_the_line_too(self):
        """Begun without the lobby server its game has no join code to its end, and nobody is there to read that."""
        rounds, waits = [], []

        def lobby_run(o):
            rounds.append(len(waits))
            return {'outcome': 'played', 'ended': 'Ctrl+C'}
        with mock.patch.object(masterclient, 'MasterClient', return_value=self.line(['unreachable'] * 3 + [{}])):
            serverkeep.run(self.options(), self.keep, lobby_run=lobby_run, sleep=waits.append)
        self.assertEqual((rounds, waits), ([3], [serverkeep.LINE_LOOK_S] * 3))

        def stop(_s):
            serverkeep.ask(self.state, 1, 'STOP')
        with mock.patch.object(masterclient, 'MasterClient', return_value=self.line(['unreachable'] * 3)):
            result = serverkeep.run(self.options(), self.new_keep(), lobby_run=self.fail, sleep=stop)
        self.assertEqual((result['outcome'], result['ended']), ('closed', 'stopped'))

    def test_an_answer_of_any_kind_is_a_line(self):
        self.assertFalse(serverkeep.wait_for_line(self.keep, self.line(['rate_limited']), sleep=self.fail))

    def test_a_stop_is_heard_while_the_server_waits_for_its_line(self):
        self.session()
        asked = self.clock()

        def sleep(_s):
            serverkeep.ask(self.state, 1, 'STOP')
        self.assertTrue(serverkeep.wait_for_line(self.keep, self.line(['unreachable'] * 2), sleep=sleep))
        answer = serverkeep.wait_answer(self.state, 1, asked, clock=self.clock, sleep=self.fail)
        self.assertEqual((self.keep.done, answer['what']), (True, 'stopped'))

    def test_ctrl_c_and_new_are_the_persons(self):
        desync_save(self.run_dir)
        self.session()
        seen = []
        result = serverkeep.run(self.options(), self.new_keep(), first=False, tell=None, line=lambda *a, **k: False,
                                lobby_run=lambda o: seen.append(o.request) or {'outcome': 'played', 'ended': 'Ctrl+C'})
        self.assertEqual((seen, result['ended']), (['HOST|0|1+1|Friday'], 'Ctrl+C'))

    def test_the_players_of_a_server_that_went_without_a_word_are_told(self):
        client = mock.Mock()
        o = self.options(rejoin=dict(INFO))
        self.assertTrue(serverkeep.tell_players(o, self.lines.append, client))
        game_id, secret, word = client.resync.call_args.args
        self.assertEqual((game_id, secret, rejoin.parse_where(word[2:])['code']), ('g1', 's1', 'ABCDEFGH'))
        client.resync.side_effect = OSError('gone')
        self.assertFalse(serverkeep.tell_players(o, self.lines.append, client))
        self.assertFalse(serverkeep.tell_players(self.options(), self.lines.append, client))


class DiskTests(KeepCase):
    """A server that runs for days: what its rounds leave on the disk (serverfiles)."""

    def round(self, n, saves=0, game='g1', **more):
        """The folder of round n with its large files, small ones, and `saves` autosaves of a game."""
        run = self.folder / f'round-{n:02d}'
        (run / 'client1').mkdir(parents=True)
        for name in ('client1/engine-output.log', 'native-inputs.jsonl', 'native-barrier.json', 'relay.log', 'summary.json'):
            (run / name).write_text('row\n', encoding='utf-8')
        for i in range(saves):
            self.save(run, f'c1-t{n}{i:03d}', n * 1000 + i, game, **more)
        return run

    def save(self, run, name, at, game='g1', kind='periodic', **more):
        folder = run / 'saves' / ('player' if kind == 'player' else '')
        folder.mkdir(parents=True, exist_ok=True)
        path = folder / f'{name}.xml.gz'
        path.write_bytes(b'save')
        os.utime(path, (at, at))
        path.with_name(f'{name}.json').write_text(json.dumps(
            {'kind': kind, 'file': path.name, 'game': {'id': game}, **more}), encoding='utf-8')
        return path

    def test_only_the_newest_rounds_keep_their_large_files(self):
        runs = [self.round(n) for n in range(5)]
        serverfiles.tidy(runs, self.lines.append)
        for n, run in enumerate(runs):
            for name in ('client1/engine-output.log', 'native-inputs.jsonl', 'native-barrier.json'):
                self.assertEqual((run / name).exists(), n >= 2, (n, name))
            self.assertTrue((run / 'relay.log').exists() and (run / 'summary.json').exists())
        self.assertIn('6 files of older rounds deleted', self.lines[-1])

    def test_the_newest_rounds_that_went_wrong_keep_theirs_too(self):
        runs = [self.round(n) for n in range(9)]
        for n in (0, 1, 2):
            serverfiles.note_fault(runs[n], 'X4 is gone')
        (runs[3] / 'desyncs.log').write_text('step 7\n', encoding='utf-8')
        (runs[4] / 'desyncs.log').write_text('', encoding='utf-8')   # as every round has one
        serverfiles.tidy(runs, self.lines.append)
        self.assertEqual([n for n, run in enumerate(runs) if (run / 'client1/engine-output.log').exists()], [1, 2, 3, 6, 7, 8])

    def test_a_round_whose_games_parted_keeps_its_logs_over_the_lobby_servers_relay_too(self):
        """1 Jan: a real desync at step 5,886, and the log of it was deleted three rounds later: desyncs.log is this PC's own relay's."""
        watch, _info = self.session()
        watch.client_line(1, '[X4LAN] SYNCVIEW_SPLIT kind=checking start=5886 last=5886 steps=1')
        watch.client_line(1, '[X4LAN] SYNCVIEW_OUT first=5886 compared=5890 mismatches=3 diverged=true')
        self.turn(watch)
        self.assertFalse(serverfiles.faulty(self.run_dir))                  # most splits are equal again within a second
        watch.client_line(1, '[X4LAN] SYNCVIEW_SPLIT kind=apart start=5886 last=5950 steps=61 why=stays')
        for _ in range(3):
            self.turn(watch)
        self.assertTrue(serverfiles.faulty(self.run_dir))
        self.assertEqual((self.run_dir / serverfiles.FAULT).read_text(encoding='utf-8'), 'the games parted at step 5886\n')   # once

    def test_a_round_whose_x4_is_gone_is_noted_as_one_that_went_wrong(self):
        watch, _info = self.session()
        self.assertFalse(serverfiles.faulty(self.run_dir))
        desync_save(self.run_dir)
        self.turn(watch, exited={1: 1})
        self.assertTrue(serverfiles.faulty(self.run_dir))

    def test_each_game_keeps_its_newest_saves_and_every_one_a_player_asked_for(self):
        old, new = self.round(1, saves=8), self.round(2, saves=8)
        other = self.round(3, saves=2, game='g2')
        asked = self.save(old, 'mine-t7', 1, kind='player', save_file='named')
        restart = self.save(old, 'desync-t9', 2, kind='player', save_file='desync')
        serverfiles.tidy([old, new, other], self.lines.append)
        self.assertEqual(len(list(new.glob('saves/*.xml.gz'))), 8)
        self.assertEqual(sorted(p.name for p in old.glob('saves/*.xml.gz')), [f'c1-t1{i:03d}.xml.gz' for i in range(4, 8)])
        self.assertEqual(len(list(old.glob('saves/*.json'))), 4)
        self.assertEqual(len(list(other.glob('saves/*.xml.gz'))), 2)
        self.assertTrue(asked.exists())
        self.assertFalse(restart.exists())

    def test_the_save_the_running_game_goes_on_from_stays(self):
        """30 Dec, share-audit: the round names a copy in a session's folder; the save itself, older than the newest twelve, was
        deleted, and X4's fall before the first new save would have begun a new game."""
        old = self.run_dir
        watch, _info = self.session()   # (this server's first round)
        begun = desync_save(old, tick=70)
        sidecar = begun.with_name('desync-t70.json')
        sidecar.write_text(json.dumps(dict(json.loads(sidecar.read_text(encoding='utf-8')), save_file='desync')), encoding='utf-8')
        os.utime(begun, (5, 5))
        for i in range(14):
            self.save(old, f'c1-t{i:03d}', 100 + i)
        session = self.folder / 'continue-1'
        session.mkdir()
        (session / 'session-save.xml.gz').write_bytes(b'made of it')
        (session / 'continued-from.json').write_text(json.dumps(
            {'milestone': str(begun), 'sidecar': str(sidecar), 'sha256': hashlib.sha256(begun.read_bytes()).hexdigest()}), encoding='utf-8')
        self.keep.began(watch, dict(INFO), self.round(2), session / 'session-save.xml.gz', self.log_path, 7)
        self.assertTrue(begun.exists() and sidecar.exists())
        self.assertEqual(sorted(p.name for p in old.glob('saves/*.xml.gz')), [f'c1-t{i:03d}.xml.gz' for i in range(2, 14)])
        self.assertIsNotNone(self.new_keep().options(NextStartTests.options(self)))

    def test_one_save_an_hour_stays_for_a_day_and_one_a_day_for_a_week(self):
        run, now = self.round(1), 100 * 86400.0
        for minutes in range(0, 10 * 24 * 60, 15):
            self.save(run, f'c1-t{minutes:05d}', now - 60 * (minutes + 1))
        serverfiles.tidy([run], self.lines.append, now=now)
        ages = sorted(int(p.name[4:9]) for p in run.glob('saves/*.xml.gz'))
        self.assertEqual(ages, [*range(0, 180, 15), *range(180, 1440, 60), *range(1440, 7 * 1440, 1440)])

    def test_a_save_that_is_open_elsewhere_keeps_its_record(self):
        run, unlink = self.round(1, saves=13), Path.unlink
        with mock.patch.object(Path, 'unlink', autospec=True,
                               side_effect=lambda p, *a, **k: unlink(p, *a, **k) if p.suffix == '.json' else (_ for _ in ()).throw(OSError())):
            serverfiles.tidy([run], self.lines.append)
        self.assertEqual((len(list(run.glob('saves/*.xml.gz'))), len(list(run.glob('saves/*.json')))), (13, 13))
        serverfiles.tidy([run], self.lines.append)
        self.assertEqual((len(list(run.glob('saves/*.xml.gz'))), len(list(run.glob('saves/*.json')))), (12, 12))

    def test_a_server_looks_at_its_own_rounds_only_and_knows_them_at_the_next_start(self):
        stranger = self.round(9)
        runs = [self.round(n) for n in range(4)]
        for n, run in enumerate(runs):
            self.run_dir = run
            self.session(self.new_keep())   # each a launcher of its own: the record has the ones before
        self.assertFalse((runs[0] / 'native-inputs.jsonl').exists())
        self.assertTrue((runs[1] / 'native-inputs.jsonl').exists() and (stranger / 'native-inputs.jsonl').exists())
        self.assertEqual(serverkeep.read_record(self.state, 1)['runs'], [str(r) for r in runs[1:]])

    def test_a_rounds_log_is_its_own_part_of_x4s(self):
        log, out, parts = self.folder / 'x4.log', self.folder / 'out.log', serverfiles.LogParts()
        head = b''.join(b'head %05d\n' % i for i in range(9000))
        log.write_bytes(head + b'first round\n')
        parts.began(log, 7)
        parts.copy_log(log, out)
        self.assertEqual(out.read_bytes(), log.read_bytes())
        with open(log, 'ab') as f:
            f.write(b'second round\n')
        parts.began(log, 7)     # the same X4 goes on
        parts.copy_log(log, out)
        text = out.read_bytes()
        self.assertTrue(text.startswith(b'head 00000\n') and text.endswith(b'left out here: the rounds before have them\nsecond round\n'))
        self.assertNotIn(b'first round', text)
        self.assertLess(len(text), serverfiles.HEAD + 200)
        log.write_bytes(head + b'another X4\n')
        parts.began(log, 8)
        parts.copy_log(log, out)
        self.assertEqual(out.read_bytes(), log.read_bytes())

    def test_a_round_that_ends_copies_by_the_servers_rule_and_a_players_as_ever(self):
        for server, wanted in ((None, b'whole'), (self.keep, b'part')):
            log, run = self.folder / 'live.log', self.folder / f'end-{wanted.decode()}'
            log.write_bytes(b'whole')
            game = SimpleNamespace(log_path=log, form=None, proc=SimpleNamespace(pid=7))
            options = SimpleNamespace(lane=1, steam_fix=False, state=self.state, runs=self.folder, server=server)
            with mock.patch.object(self.keep.parts, 'copy_log', side_effect=lambda _a, b: Path(b).write_bytes(b'part')):
                netlobby.finish(options, game, run, None, {'outcome': 'ended'}, self.lines.append, keep=True)
            self.assertEqual((run / 'client1/engine-output.log').read_bytes(), wanted)


class WhatIsPrintedTests(unittest.TestCase):
    def test_of_the_result_nothing_that_opens_the_game(self):
        """The server package keeps what is printed in window.log: nobody is asked for that file, and somebody may post it."""
        import contextlib
        import io
        from lockstep.launcher import netcli, stayawake
        result = {'outcome': 'failed', 'ended': 'why it ended', 'error': None, 'to_page': True, 'run_dir': 'somewhere',
                  'rejoin_info': {'code': 'K7QX3FNA', 'secret': 'c' * 32, 'addresses': ['203.0.113.7'], 'game_id': 'a' * 16}}
        args = SimpleNamespace(stop=False, restart=False, graphics_card=True, slots=3, public=False, name='', lane=7, new=False)
        said = io.StringIO()
        with tempfile.TemporaryDirectory() as folder, mock.patch.object(netcli.session, 'ROOT', Path(folder)), \
                mock.patch.object(serverkeep, 'run', return_value=result), mock.patch.object(netcli, 'lobby_options'), \
                mock.patch.object(serverkeep, 'ServerKeep'), mock.patch.object(stayawake, 'way', return_value=None), \
                mock.patch.dict(os.environ), contextlib.redirect_stdout(said):
            os.environ.pop(stayawake.ENV, None)
            self.assertEqual(netcli.run_server(args, 1, 1, None), 1)
        awake, printed = said.getvalue().split('\n', 1)
        self.assertEqual(awake, stayawake.NOTHING)
        self.assertEqual(json.loads(printed), {'outcome': 'failed', 'ended': 'why it ended'})


class WiringTests(unittest.TestCase):
    def test_nothing_is_uploaded_ahead_for_a_server(self):
        result = {'rejoin': {'role': 'host', 'save_id': 'x'}, 'rejoin_info': dict(INFO, server=True)}
        with mock.patch.object(nethost, 'start_pre_upload', side_effect=AssertionError), \
                mock.patch.object(nethost, 'pre_upload_on', return_value=True):
            flow = SimpleNamespace(config=SimpleNamespace(kit=SimpleNamespace(gate_dll='x')))
            o = SimpleNamespace(master_url='https://lobby.example')
            self.assertIsNone(netlobby.resync_pre_upload(o, flow, None, result, print))

    def test_only_a_servers_round_opens_the_places_of_players_who_were_in(self):
        saved, request = {'players': 2}, SimpleNamespace(players=2, start='', starts=(), open_slots=(2,))
        self.assertEqual(nethost.continue_plan(saved, request, returning=True)['open'], (2,))
        self.assertEqual(nethost.continue_plan(saved, request, returning=False)['open'], ())
        text = (ROOT / 'src/lockstep/launcher/nethost.py').read_text(encoding='utf-8')
        self.assertIn("returning=not again or bool(again.get('server'))", text)

    def shape(self, info, **said):
        """What the server's next round asks for behind a round that said this: its places, and whom it waits for."""
        result = {'rejoin': dict({'role': 'host', 'save_id': 'x', 'save_players': 1}, **said)}
        info = {**INFO, 'server': True, 'parked': [], **info}
        after = rejoin.next_info(result, info, lambda line: None)
        self.assertNotIn('parked', after)
        return rejoin.next_round(result, info).split('|slot=1')[1], after.get('came')

    def test_a_reload_waits_for_who_played_and_leaves_the_other_places_open(self):
        four = {'players': 4, 'open': [2, 3, 4]}
        self.assertEqual(self.shape(four), ('|players=4|open=2,3,4', None))                    # nobody was there
        self.assertEqual(self.shape(four, came=[2]), ('|players=4|open=3,4', [2]))
        self.assertEqual(self.shape({'players': 4, 'open': [3, 4]}, came=[3]), ('|players=4|open=4', [2, 3]))   # 2 loaded with it
        self.assertEqual(self.shape({'players': 4, 'open': [4]}, dropped=[2]), ('|players=4|open=2,4', [3]))    # 2 left
        self.assertEqual(self.shape({'players': 4, 'open': [4], 'parked': [3]}), ('|players=4|open=3,4', [2]))
        self.assertEqual(self.shape({'players': 2, 'open': [2]}, came=[2]), ('|players=2', [2]))

    def test_the_waiting_rooms_friends_load_with_who_played(self):
        def friend(k, known=0, start=''):
            return {'key': f'{k:040x}', 'name': f'p{k}', 'known': known, 'start': start, 'card': None}
        four = {'players': 4, 'open': [2, 3, 4]}
        self.assertEqual(self.shape(four, came=[2], save_players=2, friends=[friend(3, start='x4ep1_gamestart_terran1')]),
                         ('|players=4|starts=3:x4ep1_gamestart_terran1|open=4', [2, 3]))
        self.assertEqual(self.shape(four, came=[2], save_players=4, never=[3, 4], friends=[friend(3)]), ('|players=4|open=4', [2, 3]))
        self.assertEqual(self.shape(four, came=[2], save_players=3, friends=[friend(3, known=3)]), ('|players=4|open=4', [2, 3]))

    def test_a_place_whose_player_does_not_come_back_is_open(self):
        def job(server):
            return SimpleNamespace(config=SimpleNamespace(rejoin=dict(INFO, server=server)), own_slot=lambda: 1, saved={'players': 2},
                                   server_round=lambda: server)
        game = {'continued': True, 'open': ()}
        self.assertEqual(nethost.HostJob.places_to_open(job(True), game, (2,), True), (2,))
        self.assertEqual(nethost.HostJob.places_to_open(job(False), game, (2,), True), ())      # a player's game parks him
        self.assertTrue(nethost.HostJob.server_round(job(True)))
        self.assertFalse(nethost.HostJob.server_round(job(False)))

    def test_with_the_common_reload_a_servers_next_round_is_any_hosts(self):
        """28 Dec, srv-179-kill: no place of such a game is open while it runs, and the server's round opened them all the same."""
        ended = {'role': 'host', 'save_id': 'x', 'save_players': 3, 'came': [2], 'dropped': []}
        info = {**INFO, 'players': 3, 'open': [], 'parked': [3], 'join_way': 'safe'}
        for more in ({}, {'server': True}):
            with self.subTest(more=more):
                request = rejoin.next_round({'rejoin': ended}, {**info, **more})
                self.assertEqual(request, 'CONTINUE|0|x|Friday|slot=1')
                after = rejoin.next_info({'rejoin': ended}, {**info, **more}, lambda line: None)
                self.assertEqual((after['came'], after['parked']), ([2], [3]))   # it begins as soon as 2 is back
        for way, opens in (('safe', False), ('fast', True), (None, True)):
            job = SimpleNamespace(config=SimpleNamespace(rejoin=dict(INFO, server=True, join_way=way)), own_slot=lambda: 1, saved={'players': 3})
            job.server_round = lambda job=job: nethost.HostJob.server_round(job)
            self.assertEqual(nethost.HostJob.places_to_open(job, {'continued': True, 'open': ()}, (3,), True), (3,) if opens else ())

    def test_nobody_waits_for_the_pause_between_two_reloads_at_an_empty_server(self):
        job = SimpleNamespace(config=SimpleNamespace(rejoin=dict(INFO)))
        for slot, parked, again, pause in (('1', (2, 3), INFO, False), ('1', (3,), INFO, True), ('', (2, 3), INFO, True),
                                           ('1', (3,), None, False)):
            with self.subTest(slot=slot, parked=parked), mock.patch.dict('os.environ', {'X4LS_SERVER_SLOT': slot}):
                job.config.rejoin = again
                at = nethost.HostJob.reloaded_at(job, SimpleNamespace(clients=3, stand_in=parked))
                self.assertEqual(at is not None, pause)

    def test_a_players_restart_still_waits_for_who_came_in(self):
        result = {'rejoin': {'role': 'host', 'save_id': 'x', 'came': [2]}}
        self.assertNotIn('open=', rejoin.next_round(result, dict(INFO)))

    def test_the_monitor_asks_the_server_before_the_watch(self):
        text = (ROOT / 'src/lockstep/launcher/session.py').read_text(encoding='utf-8')
        self.assertLess(text.index('server.poll(o.rejoin, stopped, ended, exited, kill)'), text.index('o.rejoin.poll(keeper)'))
        self.assertTrue(callable(session.kill))

    def test_each_command_takes_the_answer_to_its_own_word(self):
        root = ROOT / 'src/lockstep/launcher'
        self.assertIn('serverkeep.wait_answer(state, args.lane, asked_at, word=word)', (root / 'netcli.py').read_text(encoding='utf-8'))
        asked = []
        with tempfile.TemporaryDirectory() as folder, mock.patch.object(serverstart, 'running', return_value=5), \
                mock.patch.object(serverkeep, 'wait_answer', side_effect=lambda *a, **k: asked.append(k) or {'what': 'not saved'}):
            serverstart.stop(Path(folder), lambda text: None, ask=lambda *a: None)
        self.assertEqual(asked, [{'word': 'STOP'}])


if __name__ == '__main__':
    unittest.main()
