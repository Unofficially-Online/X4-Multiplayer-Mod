"""A game that reloads because a friend joins says Hotjoin on every screen, never Resync (the owner, 2 Jan 2027; joinwords.py,
native_gate_chat.lua M.is_join_line, native_gate_probe.lua X4LAN_JOIN_SAYS). Each text once for a join and once for a Resync."""
import re
import sys
import tempfile
import time
import unittest
from pathlib import Path
from types import SimpleNamespace
from unittest import mock

ROOT = Path(__file__).resolve().parents[1]
sys.path[:0] = [str(ROOT / 'src'), str(Path(__file__).resolve().parent)]
from lockstep.launcher import (discord_rpc, joinwords, letin, netjoin, netlobby, nethost, netplay, progress, rejoin,  # noqa: E402
                               resynchold, resyncline)

try:
    from test_native_gate_chat import FakeX4, LuaRuntime
    import test_native_gate_out_of_sync_notice as notice
    from test_native_gate_lobby_views import PROBE
except ImportError:   # pragma: no cover - lupa is not everywhere
    LuaRuntime = None

TOM = 'Hotjoin: Tom is joining, the game reloads for everybody.'
SAVED = '[X4LAN] NATIVE_GATE RESYNC_WORD slot=2 word={} at=4301{}'
# texts of a game that is out of sync, or parts again: there a Resync is what they need, and the button's name is right
OUT = {'not_back', 'look_apart', 'look_apart_over', 'look_out', 'look_out_over', 'look_gone', 'look_gone_over', 'split_host',
       'join_fallback'}   # (the players who differ sent back into the kept game: not while a friend waits, Watch.join_possible)


class Base(unittest.TestCase):
    def setUp(self):
        self.addCleanup(joinwords.RELOAD.__setitem__, 0, None)
        self.addCleanup(rejoin.RESYNC_T0.__setitem__, 0, None)
        joinwords.RELOAD[0] = rejoin.RESYNC_T0[0] = None


class Words(Base):
    def test_who(self):
        self.assertEqual([joinwords.who(names) for names in ((), ('Tom',), ('',), ('Tom', 'Ann'), ('a', 'b', 'c'))],
                         ['a friend is', 'Tom is', 'a friend is', 'Tom and Ann are', '3 friends are'])
        self.assertEqual(joinwords.line(['Tom']), TOM)

    def test_no_text_of_the_reload_says_resync_for_a_join_and_each_is_as_it_was_for_a_resync(self):
        texts = {**rejoin.TEXT, **resynchold.TEXT, 'page': netlobby.INPLACE_PAGE_STATE, 'leaving': netlobby.leaving_text(4),
                 'line': resyncline.line('w', seconds=7)}
        joinwords.begins(False)
        self.assertEqual({k: joinwords.of(text) for k, text in texts.items()}, texts)
        joinwords.begins(True, ['Tom'])
        said = {k: joinwords.of(text) for k, text in {**texts, 'line': resyncline.line('w', seconds=7)}.items()}
        self.assertEqual({k for k, text in said.items() if re.search('resync', text, re.I)}, OUT)
        self.assertEqual(said['saving'], TOM + ' Saving...')
        self.assertEqual((said['held'], said['back'], said['line']),
                         ('Hotjoin done: the game is in sync.', 'In sync.', 'Hotjoin: w (7 s so far).'))
        self.assertEqual(said['split_other'], 'Out of sync after the Hotjoin (step {tick}): the host decides what to do.')
        self.assertEqual(said['leaving'], 'Hotjoin: this X4 is leaving the game for its start menu (4 s so far). Then the continued '
                                          'game loads in this X4, which stays open. Nothing to press.')

    def test_a_friend_who_comes_in_with_a_resync_is_named_in_it(self):
        joinwords.begins(False, ['Tom'])
        self.assertEqual(joinwords.of(rejoin.TEXT['saving']), 'Resync: the game is saved and restarted for everyone. Tom is joining. Saving...')
        self.assertEqual(joinwords.of(rejoin.TEXT['back']), rejoin.TEXT['back'])
        joinwords.begins(False, [])
        self.assertIn('A friend is joining.', joinwords.of(rejoin.TEXT['saving']))


class Launcher(Base):
    def setUp(self):
        super().setUp()
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.run_dir, self.shown, self.lines, self.now = Path(folder.name), [], [], 1000.0

    def watch(self, role='host', names=('Tom',)):
        w = rejoin.Watch(role, self.run_dir, self.now - 600, self.lines.append, tell=lambda word: True, where=lambda: rejoin.where_word(),
                         show=self.shown.append, own_relay=True, clock=lambda: self.now)
        w.inplace = True
        w.room = SimpleNamespace(names=lambda: list(names) or None, waits=lambda: bool(names)) if names is not None else None
        return w

    def test_the_hosts_press_for_the_waiting_room_and_his_own(self):
        for joining, names, text in ((True, ['Tom'], TOM + ' Saving...'), (True, [], 'Hotjoin: a friend is joining, the game reloads for everybody. Saving...'),
                                     (False, [], rejoin.TEXT['saving']), (False, None, rejoin.TEXT['saving']),
                                     (False, ['Tom', 'Ann'], 'Resync: the game is saved and restarted for everyone. Tom and Ann are joining. Saving...')):
            with self.subTest(joining=joining, names=names):
                self.shown.clear()
                w = self.watch(names=names)
                w.request(True, joining=joining)
                w.poll()
                self.assertEqual(self.shown[-1]['text'], text)
                self.assertEqual(self.shown[-1].get('join', False), joining)
        self.assertNotIn('Tom', ' '.join(self.lines))   # (no name in the log)

    def test_a_game_out_of_sync_gets_a_resync_whoever_waits(self):
        w = self.watch()
        w.client_line(1, '[X4LAN] NATIVE_GATE SYNCVIEW_OUT first=4300 compared=4310 mismatches=3 diverged=true')
        w.client_line(1, '[X4LAN] NATIVE_GATE SYNCVIEW_SPLIT kind=apart start=4300 last=5000 steps=700 why=stays')
        w.poll()
        w.request(True, joining=True)
        self.assertEqual((joinwords.word(), joinwords.RELOAD[0]['who']), ('Resync', 'Tom is'))
        w = self.watch()
        w.client_line(1, '[X4LAN] NATIVE_GATE SYNCVIEW_OUT first=577 compared=580 mismatches=1 diverged=true')
        w.client_line(1, '[X4LAN] SYNCVIEW_SPLIT kind=healed start=577 last=577 steps=1')
        w.poll()
        w.request(True, joining=True)                                           # one that matched again is no reason
        self.assertEqual(joinwords.word(), 'Hotjoin')

    def test_one_that_does_not_happen(self):
        for joining, said in ((True, "The Hotjoin did not happen (X4 refused to save the game): the game goes on. It is tried again in about five "
                                     "minutes, or at once with 'Let them in now'."),
                              (False, 'The resync did not happen (X4 refused to save the game): the game goes on. Press Resync to try again.')):
            w = self.watch()
            w.request(True, joining=joining)
            w.poll()
            w.give_up('save_refused')
            self.assertEqual(self.shown[-1]['text'], said)

    def test_the_other_players_launcher_reads_it_in_its_x4s_row(self):
        for field, text in ((' join=hot', 'Hotjoin: a friend is joining, the game reloads for everybody. Saving...'), ('', rejoin.TEXT['saving']),
                            (' join=too', 'Resync: the game is saved and restarted for everyone. A friend is joining. Saving...')):
            with self.subTest(field=field):
                w = self.watch('join', None)
                w.client_line(2, SAVED.format(1, field))
                self.assertEqual(self.shown[-1]['text'], text)
                w.client_line(2, SAVED.format('2:-:-:-', ''))           # the end says nothing of it: the word before did
                self.assertEqual(joinwords.hot(), field == ' join=hot')
        w = self.watch('join', None)
        joinwords.begins(True)
        w.client_line(2, SAVED.format('2:-:-:-', ''))                   # the host's /restart: no word before it
        self.assertFalse(joinwords.hot())

    def test_an_end_nobody_announced_is_no_friends(self):
        joinwords.begins(True)                                          # the round before was a Hotjoin
        self.watch('join', None).client_line(2, '[X4LAN] NATIVE_GATE SESSION_ENDED slot=p2 cause=stop reason=8 tick=2123 text=x')
        self.assertFalse(joinwords.hot())

    def test_the_request_goes_to_the_watch(self):
        got = []
        flow = netplay.Flow.__new__(netplay.Flow)
        flow.session_info = {'rejoin_watch': SimpleNamespace(request=lambda on, **more: got.append((on, more)))}
        flow.log, flow.job = (lambda text: None), None
        for text in ('RESYNC|join', 'RESYNC'):
            self.assertEqual(netplay.request_text(netplay.parse_request(text)), text)
            flow.dispatch(netplay.parse_request(text))
        self.assertEqual([more['joining'] for _, more in got], [True, False])

    def test_the_loading_window(self):
        for hot, title, short, strip in ((True, TOM, progress.SHORT_JOIN, 'Hotjoin: Your game is loading (3 s so far).'),
                                         (False, progress.TITLE_AGAIN, progress.SHORT_AGAIN, 'Resync: Your game is loading (3 s since the Resync).')):
            with self.subTest(hot=hot), mock.patch.dict('os.environ', {'X4MP_DISCORD': '0'}):
                feed = progress.Feed(path=self.run_dir / 'progress.json', launch=False)
                joinwords.begins(hot, ['Tom'] if hot else None)
                text = joinwords.of('The game is saved: it restarts for everyone now, X4 stays open and loads the game again by itself.')
                feed.rejoin('host', {'phase': 'saving', 'text': ''}, {})
                feed.rejoin('host', {'phase': 'restarting', 'text': text}, {})
                snap = feed.tracker.snapshot()
                self.assertEqual((snap['title'], snap['short']), (title, short))
                line = resyncline.line(resyncline.LOADING, seconds=3)
                self.assertEqual(line, strip)
                self.assertEqual(progress.RESYNC_PAGE_LINE.match(line).group(1), resyncline.LOADING)

    def test_discord(self):
        for hot, state in ((True, 'Hotjoin · A friend is joining'), (False, 'Resyncing Session')):
            joinwords.begins(hot)
            self.assertEqual(discord_rpc.build_activity(joinwords.presence())['state'], state)

    def test_who_did_not_come_back(self):
        start = SimpleNamespace(stand_in=(2,), slot=1, clients=2)
        for hot, word in ((True, 'Hotjoin'), (False, 'Resync')):
            joinwords.begins(hot)
            job = nethost.HostJob.__new__(nethost.HostJob)
            job.flow = SimpleNamespace(config=SimpleNamespace(rejoin={'game_id': 'g'}), log=self.lines.append)
            game = {'names': {2: 'Ben'}}
            job.note_not_back(start, game)
            self.assertEqual(nethost.parked_lines(start, game)[0], f'player 2 (Ben) did not come back after the {word}: the game went on without them.')

    def test_who_joins(self):
        game = {'name': 'Our game', 'slot': 3}
        for says in (('wait', 15), ('wait', 0), ('wait', 240), ('now', 4), None):
            lines = netjoin.room_lines(game, [], says)
            self.assertIn('Hotjoin: you come in when the others have loaded.', ' '.join(lines))
            self.assertNotRegex(' '.join(lines), '(?i)resync')
        self.assertIn('Hotjoin: the game reloads for everybody in about 15 s.', netjoin.room_lines(game, [], ('wait', 15)))


@unittest.skipUnless(LuaRuntime, 'needs lupa (LuaJIT)')
class InTheGame(Base):
    def door_text(self, names=('Tom',)):
        """The line the host's launcher really gives its X4 (letin.Door)."""
        now, room = [1000.0], SimpleNamespace(friends=lambda: [{'slot': 3 + n, 'name': name, 'key': 'k', 'known': 0, 'ready': True}
                                                                for n, name in enumerate(names)],
                                              room_for=lambda: 5, take=lambda slots: None, say=lambda *a: None, send_away=lambda slot: None)
        door = letin.Door(room, clock=lambda: now[0], wall=time.time, log=lambda text: None)
        door.look('play', True)
        return door.text

    def chat(self, slot=2):
        x = FakeX4(self, slot=slot)
        x.run('X4LAN_RESYNC_UI = {state = function() return {slot = 1} end}; clock = 50')
        return x

    def test_every_player_reads_one_sentence_and_his_x4_knows_why(self):
        text = self.door_text()
        self.assertEqual(text, TOM[:-1] + ' in 15 s.')
        x = self.chat()
        x.lines_from(1, 'me', 'Host', text)
        x.update()
        lines = ' '.join(line.strip() for line in x.plain())
        self.assertTrue(lines.endswith(text) and 'Host' not in lines, lines)    # (the host's name is not before it)
        self.assertEqual(x.run('return X4LAN_CHAT.join_said()'), 'Tom is')
        x.run('clock = 651')
        self.assertIsNone(x.run('return X4LAN_CHAT.join_said()'))
        for names, who in ((('Tom', 'Ann'), 'Tom and Ann are'), (('a', 'b', 'c'), '3 friends are'), (('',), 'a friend is')):
            x = self.chat()
            x.lines_from(1, 'me', 'Host', self.door_text(names))
            self.assertEqual(x.run('return X4LAN_CHAT.join_said()'), who)

    def test_only_the_hosts_line_counts_and_one_called_off_is_gone(self):
        x = self.chat()
        x.lines_from(2, 'me', 'Bob', self.door_text())
        self.assertIsNone(x.run('return X4LAN_CHAT.join_said()'))
        x.lines_from(1, 'me', 'Host', self.door_text(), tick=20, message_id=2)
        x.lines_from(1, 'me', 'Host', 'Hotjoin: the game waits until player 1 is back in a ship from the spacesuit, 3 minutes at most.', tick=30, message_id=3)
        self.assertEqual(x.run('return X4LAN_CHAT.join_said()'), 'Tom is')      # it still comes
        x.lines_from(1, 'me', 'Host', 'Hotjoin: called off, the game goes on.', tick=40, message_id=4)
        self.assertIsNone(x.run('return X4LAN_CHAT.join_said()'))
        text = Path(letin.__file__).read_text(encoding='utf-8')
        self.assertIn("'Hotjoin: called off, the game goes on.'", text)

    def probe(self, slot, said=None, apart=False, flavour=None):
        case = notice.OutOfSyncNotice()
        case.setUp()
        case.slot(slot)
        lua = case.lua
        lua.execute("""logged = {}
          X4LAN_CHAT.notice = function(text, color, kind, show_s, plain) chat[#chat + 1] = {text = text}; logged[#logged + 1] = plain or text end""")
        lua.execute('X4LAN_CHAT.join_said = function() return ' + (repr(said) if said else 'nil') + ' end')
        case.g.mp_menu.split_now = lua.eval(f"function() return {repr('apart') if apart else 'nil'}, {{}} end")
        case.g.mp_menu.resync.flavour = flavour
        lua.execute("sync_text = sync_text .. '|ee:5e5c:1'")
        case.g.mp_menu.resync_watch(slot, 160)
        case.row = [row for row in case.g.logs.values() if 'RESYNC_WORD' in row][-1]
        return case

    def test_the_word_for_a_join_and_for_a_resync(self):
        plain, closes = 'Hotjoin: a friend is joining, the game reloads for everybody.', ' X4 closes and comes back by itself.'
        old = 'Resync: the game is saved and restarted for everyone.'
        for slot, said, apart, flavour, text, logged, field in (
                (2, 'Tom is', False, None, TOM, plain, ' join=hot'), (2, None, False, None, old, old, ''),
                (1, 'Tom is', False, 'join', TOM, plain, ' join=hot'), (1, 'Tom is', False, None, old, old, ''),   # his own press meanwhile
                (1, None, False, 'join', plain, plain, ' join=hot'),
                (2, 'Tom is', True, None, old + ' Tom is joining.', old + ' A friend is joining.', ' join=too')):
            with self.subTest(slot=slot, said=said, apart=apart, flavour=flavour):
                case = self.probe(slot, said, apart, flavour)
                self.assertEqual((case.chat()[-1], case.g.logged[len(case.g.logged)]), (text + closes, logged + closes))
                self.assertTrue(case.row.endswith('at=160' + field), case.row)
                self.assertNotIn('Tom', ' '.join(case.g.logs.values()))
                self.assertEqual('Hotjoin under way' in case.g.mp_menu.page_line(5), field == ' join=hot')

    def test_the_end_and_a_call_off(self):
        for said, title, first in (('Tom is', 'Hotjoin.', 'A friend is joining, the game reloads for everybody'),
                                   (None, 'Resync.', 'The game is saved and restarted for everyone')):
            case = self.probe(2, said)
            case.lua.execute("sync_text = sync_text:gsub('5e5c:1', '5e5c:2:-:-:-')")
            case.g.mp_menu.resync_watch(2, 200)
            self.assertEqual(case.g.mp_menu.ended.title, title)
            self.assertTrue(case.g.mp_menu.ended.text.startswith(first), case.g.mp_menu.ended.text)
            case = self.probe(2, said)
            case.lua.execute("sync_text = sync_text:gsub('|ee:5e5c:1', '')")
            case.g.mp_menu.resync_watch(2, 200)
            self.assertIn('called off: the game goes on.', case.chat()[-1])
            self.assertIsNone(case.g.X4LAN_RESYNC_JOIN)

    def test_the_page_drawn_anew_behind_x4s_menus_knows_it_from_the_launcher(self):
        for join, hot in (('join=true', True), ('', False)):
            case = notice.OutOfSyncNotice()
            case.setUp()
            self.assertIn('local ok,state=pcall(mp_menu_read_lobby)', PROBE)
            case.lua.execute("files['./extensions/x4_lan_lab/lobby/state.lua'] = \"return {phase='session',resync={phase='leaving'," + join + '}}"')
            self.assertEqual(bool(case.g.mp_menu.for_a_friend()), hot)
        joinwords.begins(True)
        self.assertIn('join', netlobby.leaving_state(4))

    def test_the_pages_own_words_in_x4(self):
        for said, line, tip, stop in (('Tom is', 'Hotjoin running...', 'The Hotjoin goes on', 'End the running Hotjoin'),
                                      (None, 'Resync running...', 'The resync goes on', 'End the running resync')):
            case = self.probe(1, said, flavour='join' if said else None)
            says = case.g.X4LAN_JOIN_SAYS
            self.assertEqual((says('Resync running...'), says('The resync goes on')), (line, tip))
            page = (ROOT / 'tools/dev/native_gate_lobby.lua').read_text(encoding='utf-8')
            for words in ("UI.says(text or 'Resync running...')", "UI.says('The resync goes on from this earlier save", stop):
                self.assertIn(words, page)

    def test_the_hosts_press_tells_his_launcher(self):
        chat = (ROOT / 'tools/dev/native_gate_chat.lua').read_text(encoding='utf-8')
        self.assertIn("rs.start('join')", chat)
        self.assertIn("flavour=='join' and 'RESYNC|join'", PROBE)


if __name__ == '__main__':
    unittest.main()
