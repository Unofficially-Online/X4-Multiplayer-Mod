"""The restart after a desync (src/lockstep/launcher/rejoin.py; docs/NETPLAY.md "Restart after a desync"): synthetic
tests of the launcher's part (no X4, no relay process)."""
import json
import os
import socket
import sys
import tempfile
import threading
import time
import types
import unittest
from pathlib import Path
from unittest import mock

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / 'src'))
from lockstep.launcher import lobby, netjoin, netlan, netlobby, netplay, rejoin, savedgames  # noqa: E402
sys.path.insert(0, str(Path(__file__).resolve().parent))
import netplay_fakes as fakes  # noqa: E402
from master_support import RELEASE, MasterCase  # noqa: E402


def desync_save(run_dir, tick=4321, players=2, names=None):
    """A collected desync save as saves.Collector leaves it (RUN/saves/player/desync-t<T>.xml.gz and its sidecar)."""
    folder = Path(run_dir) / 'saves' / 'player'
    folder.mkdir(parents=True, exist_ok=True)
    (folder / f'desync-t{tick}.xml.gz').write_bytes(b'save')
    sidecar = {'format': savedgames.SIDECAR_FORMAT, 'kind': 'player', 'sha256': 'ab' * 32, 'file': f'desync-t{tick}.xml.gz',
               'session': {'players': players, 'mode': 'coop', 'base_start': 'x4ep1_gamestart_tutorial1'}, 'recipe': {},
               'slots': {}, 'names': names or {'1': 'Ana', '2': 'Tobi'}, 'tick': tick, 'save_name': 'desync',
               'game': {'id': 'g1', 'name': 'Friday', 'slot': 1}, 'collected': '2026-12-07 23:00:00'}
    (folder / f'desync-t{tick}.json').write_text(json.dumps(sidecar), encoding='utf-8')
    return folder


CLOCK = mock.patch.object(rejoin, 'RESYNC_T0', [None])


def setUpModule():
    CLOCK.start()


def tearDownModule():
    CLOCK.stop()   # the resyncs begun here end here: left running, the reports of the next file's tests waited for them


class Clock:
    def __init__(self, now=1000.0):
        self.now = now

    def __call__(self):
        return self.now


class WhereTests(unittest.TestCase):
    def test_where_word_round_trip_in_the_sync_views_characters(self):
        word = rejoin.where_word('ABCDEFGH', 47861, ['192.0.2.21', '127.0.0.1', '192.0.2.22', 'nope'])
        self.assertTrue(word.startswith('2:'))
        self.assertRegex(word, r'^[0-9a-f:,-]+$')            # what the gate's sync view takes (core/net/sync_view.h)
        self.assertRegex(word, r'^(0|1|2(?::[0-9a-f,-]{0,110}){0,3})$')   # the relay's RESYNC_WORD
        self.assertEqual(rejoin.parse_where(word[2:]), {'code': 'ABCDEFGH', 'port': 47861,
                                                        'addresses': ['192.0.2.21', '192.0.2.22']})
        self.assertEqual(rejoin.where_word(), '2:-:-:-')
        self.assertEqual(rejoin.parse_where('-:-:-'), {'code': '', 'port': 0, 'addresses': []})
        self.assertEqual(rejoin.parse_where('zz:12:'), {'code': '', 'port': 18, 'addresses': []})


AUTO = {rejoin.SWITCH: '1'}   # the automatic restart of 0.26.4, opt-in since 9 Dec


class GuardTests(unittest.TestCase):
    def test_manual_by_default_and_the_hosts_resync_always_without_any_guard(self):
        """9 Dec, the owner: restarts only when the host presses a button. No switch (or anything but '1'): no split
        restarts the game; the host's press does, whatever the loop guard says."""
        for environ in ({}, {rejoin.SWITCH: '0'}, {rejoin.SWITCH: 'yes'}, {rejoin.RECENT_SWITCH: '60'}):
            self.assertFalse(rejoin.auto_mode(environ))
            self.assertEqual(rejoin.allowed(1000, 994, environ=environ, history=[]), (False, 'manual'))
        self.assertTrue(rejoin.auto_mode({rejoin.SWITCH: '1'}))
        self.assertTrue(rejoin.auto_mode({rejoin.RIG_SWITCH: '1'}))   # rigs: laptop_run passes X4LS_ only
        for history in ([], [1000 - 30], [900, 950, 990]):            # just restarted, three times in 30 minutes
            self.assertEqual(rejoin.allowed(1000, 990, manual=True, environ={}, history=history), (True, ''))
            self.assertEqual(rejoin.allowed(1000, 990, manual=True, environ=AUTO, history=history), (True, ''))

    def test_automatic_mode_not_soon_after_a_restart_not_too_often(self):
        history = []
        # a game that splits at once is restarted (9 Dec: the game-age guard left a split game running in silence)
        self.assertEqual(rejoin.allowed(1000, 994, environ=AUTO, history=history), (True, ''))
        self.assertEqual(rejoin.allowed(1000, 800, environ=AUTO, history=history), (True, ''))
        history[:] = [1000 - 240]   # restarted 4 minutes ago: a split again now is a loop
        self.assertEqual(rejoin.allowed(1000, 994, environ=AUTO, history=history), (False, 'recent'))
        self.assertEqual(rejoin.allowed(1000, 994, environ={**AUTO, rejoin.RECENT_SWITCH: '60'}, history=history), (True, ''))
        self.assertEqual(rejoin.allowed(760 + rejoin.RECENT_S + 1, 994, environ=AUTO, history=history), (True, ''))
        history[:] = [100, 300]
        self.assertEqual(rejoin.allowed(1000, 800, environ=AUTO, history=history), (False, 'often'))
        self.assertEqual(rejoin.allowed(100 + rejoin.WINDOW_S + 1, 800, environ=AUTO, history=history), (True, ''))


class HostWatchTests(unittest.TestCase):
    """The opt-in automatic mode (X4MP_AUTO_RESTART=1): the 0.26.4 restart at the split, unchanged."""
    ENV = AUTO

    def setUp(self):
        env = mock.patch.dict(os.environ)   # restored as it was after the test
        env.start()
        self.addCleanup(env.stop)
        for name in (rejoin.SWITCH, rejoin.RIG_SWITCH):
            os.environ.pop(name, None)
        os.environ.update(self.ENV)
        self.saved_history = list(rejoin.HISTORY)
        rejoin.HISTORY[:] = []
        self.tmp = tempfile.TemporaryDirectory()
        self.run = Path(self.tmp.name) / 'run'
        self.run.mkdir()
        self.words, self.shown, self.lines = [], [], []
        self.clock = Clock()

    def tearDown(self):
        rejoin.HISTORY[:] = self.saved_history
        self.tmp.cleanup()

    def watch(self, own_relay=True, tell=True):
        def told(word):
            self.words.append(word)
            return True
        return rejoin.Watch('host', self.run, self.clock() - 600, self.lines.append, tell=told if tell else None,
                            where=lambda: rejoin.where_word('', 47861, ['192.0.2.21']), show=self.shown.append,
                            own_relay=own_relay, clock=self.clock)

    def test_desync_save_end_continue(self):
        w = self.watch()
        w.poll()
        self.assertEqual(self.words, [])                                    # in sync: nothing
        w.client_line(1, '[X4LAN] NATIVE_GATE SYNCVIEW_OUT first=4300 compared=4310 mismatches=3 diverged=true')
        w.poll()
        self.assertEqual(self.words, ['1'])                                 # every page: saved and restarted
        self.assertEqual(self.shown[-1]['phase'], 'saving')
        self.clock.now += 5
        w.poll()
        self.assertEqual(self.words, ['1'])                                 # the save is not collected yet
        desync_save(self.run, tick=4321)
        w.poll()
        self.assertEqual(self.words, ['1', '2:-:baf5:c0000215'])
        self.assertFalse(w.over())
        w.client_line(1, '[X4LAN] NATIVE_GATE RESYNC_END_SEEN slot=1 where=-:baf5:c0000215 at=4400')
        w.poll()
        self.assertFalse(w.over())                                          # its relay still serves the others
        w.relay_line('NATIVE_GATE RESYNC_END tick=4400 after_s=3 why=left at=2026-12-07T23:00:00Z')
        w.poll()
        self.assertTrue(w.over())
        r = w.result()
        self.assertEqual((r['role'], r['desync'], r['tick']), ('host', 4300, 4321))
        self.assertEqual(r['save_id'], 'ab' * 8)
        self.assertEqual(len(rejoin.HISTORY), 1)
        info = {'public': True, 'name': 'Friday', 'slot': 2}
        self.assertEqual(rejoin.next_round({'rejoin': r}, info), f"CONTINUE|1|{'ab' * 8}|Friday|slot=2")
        self.assertEqual(netplay.parse_request(rejoin.next_round({'rejoin': r}, info)).slot, 2)

    def test_no_desync_save_in_a_minute_restarts_from_the_newest_earlier_save(self):
        """9 Dec: X4 refused the desync save for 133 s (a story's comm video, line after line). After SAVE_FALLBACK_S the
        restart continues the newest other save of the run (here a milestone at 3600 over an autosave at 1800), the page
        says so; a desync save collected before that wins."""
        for name, tick, kind in (('autosave-t1800', 1800, 'periodic'), ('terran-M5', 3600, 'milestone')):
            folder = desync_save(self.run, tick=tick)
            (folder / f'desync-t{tick}.xml.gz').rename(folder.parent / 'player' / f'{name}.xml.gz')
            data = json.loads((folder / f'desync-t{tick}.json').read_text(encoding='utf-8'))
            (folder / f'desync-t{tick}.json').unlink()
            data.update(kind=kind, file=f'{name}.xml.gz', save_name=name, title=name)
            (folder / f'{name}.json').write_text(json.dumps(data), encoding='utf-8')
        w = self.watch()
        w.client_line(1, 'SYNCVIEW_OUT first=5051')
        w.poll()
        self.clock.now += rejoin.SAVE_FALLBACK_S - 1
        w.poll()
        self.assertEqual(self.words, ['1'])                                 # still waiting for the desync save
        self.clock.now += 2
        w.poll()
        self.assertEqual(self.words, ['1', '2:-:baf5:c0000215'])
        self.assertTrue(any('restarts for everyone from the last save (terran-M5, step 3600)' in s['text'] for s in self.shown))
        self.assertTrue(any('newest earlier save terran-M5.xml.gz (tick 3600)' in line for line in self.lines))
        self.assertEqual(w.result()['tick'], 3600)
        # a desync save that comes in time is the one continued
        self.words.clear()
        rejoin.HISTORY[:] = []
        w = self.watch()
        w.client_line(1, 'SYNCVIEW_OUT first=5051')
        w.poll()
        desync_save(self.run, tick=5100)
        self.clock.now += rejoin.SAVE_FALLBACK_S + 1
        w.poll()
        self.assertEqual(w.result()['tick'], 5100)

    def test_the_save_not_made_in_time_cancel_and_no_relay_keep_the_game(self):
        w = self.watch()
        w.client_line(1, 'SYNCVIEW_OUT first=10')
        w.poll()
        self.clock.now += rejoin.SAVE_WAIT_S + 1
        w.poll()
        self.assertEqual(self.words, ['1', '0'])
        self.assertEqual((w.phase, self.shown[-1]['phase']), ('failed', 'failed'))
        self.assertIn('Press Resync, or stop the game and host it again with Continue from', self.shown[-1]['text'])
        self.assertTrue(any(line.endswith('the game goes on out of sync, the desync save is kept') for line in self.lines))
        w.request(True)                                                     # the host's Resync tries again
        w.poll()
        self.assertEqual(self.words[-1], '1')
        w.request(False)                                                    # ... and its Cancel
        w.poll()
        self.assertEqual((self.words[-1], w.phase), ('0', 'cancelled'))
        self.assertFalse(w.over())
        # the master's relay before this release: nobody to tell, no restart, the game goes on
        self.words.clear()
        w = self.watch(tell=False)
        w.client_line(1, 'SYNCVIEW_OUT first=10')
        w.poll()
        self.assertEqual((w.phase, w.why), ('off', 'master'))
        # the first seconds of a fresh game: restarted all the same
        w = rejoin.Watch('host', self.run, self.clock() - 30, self.lines.append, tell=lambda word: True, clock=self.clock)
        w.relay_line('NATIVE_GATE DESYNC tick=40 slot=2 first=33 digests=1:aa,2:bb')
        w.poll()
        self.assertEqual((w.desync, w.phase), (33, 'saving'))

    def test_a_split_soon_after_a_restart_names_the_newest_save_from_before_a_split(self):
        """9 Dec: the continued game split at step 120, 4 minutes after its restart; nothing restarted it and the page
        named no way out. Now: no restart (a loop), and the page names the newest save of the game made in sync."""
        runs = self.run.parent
        def save(run, kind, name, tick, collected, sha):
            folder = runs / run / 'saves' / ('milestones' if kind == 'milestone' else 'player')
            folder.mkdir(parents=True, exist_ok=True)
            (folder / f'{name}.xml.gz').write_bytes(b'save')
            (folder / f'{name}.json').write_text(json.dumps({
                'format': savedgames.SIDECAR_FORMAT, 'kind': kind, 'sha256': sha * 32, 'file': f'{name}.xml.gz',
                'session': {'players': 2, 'mode': 'coop', 'base_start': 'x4ep1_gamestart_tutorial1'}, 'recipe': {},
                'slots': {}, 'names': {}, 'tick': tick, 'save_name': name.split('-t')[0], 'title': 'The patrol',
                'game': {'id': '9a' * 8, 'name': 'Friday', 'slot': 1}, 'collected': collected}), encoding='utf-8')
        # the game before: split at 5051 (its relay's status), a milestone at 3906 and its desync save at 7882
        save('a', 'milestone', 'story-M5-slot1', 3906, '2026-12-07 22:00:00', 'cd')
        save('a', 'player', 'desync-t7882', 7882, '2026-12-07 22:10:00', 'ef')
        (runs / 'a' / 'desync-status.json').write_text(json.dumps({'first_mismatch': 5051}), encoding='utf-8')
        # this game (continued from desync-t7882): split at step 120, its launcher.log says so
        (self.run / 'launcher.log').write_text('15:27:40 netplay: the desync at step 120 was seen (relay)\n', encoding='utf-8')
        rejoin.HISTORY[:] = [self.clock() - 240]
        w = self.watch()
        w.client_line(1, '[X4LAN] NATIVE_GATE SYNCVIEW_OUT first=120 compared=143 mismatches=20 diverged=false')
        w.poll()
        self.assertEqual((w.phase, w.why, self.words), ('off', 'recent', []))
        self.assertIn('Out of sync since step 120', self.shown[-1]['text'])
        self.assertEqual(self.shown[-1]['phase'], 'flagged')
        save(self.run.name, 'player', 'desync-t257', 257, '2026-12-07 22:20:00', '12')   # collected a few s later: named now
        self.clock.now += 8
        w.poll()
        text = self.shown[-1]['text']
        self.assertIn("Continue 'The patrol' (step 3906), the newest save from before the split", text)
        self.assertIn('Its desync save would split again', text)
        shown = len(self.shown)
        w.poll()
        self.assertEqual(len(self.shown), shown)   # said once; the page keeps it
        self.assertEqual(savedgames.run_first_desync(self.run), 120)
        self.assertEqual(savedgames.run_first_desync(runs / 'a'), 5051)
        self.assertIsNone(savedgames.run_first_desync(runs / 'none'))


class ManualWatchTests(HostWatchTests):
    """The default (9 Dec, the owner's choice): a split restarts nothing; the host's Resync does, at once, with a save
    made after the press; a joiner's press does nothing."""
    ENV = {}
    test_desync_save_end_continue = None
    test_no_desync_save_in_a_minute_restarts_from_the_newest_earlier_save = None
    test_the_save_not_made_in_time_cancel_and_no_relay_keep_the_game = None
    test_a_split_soon_after_a_restart_names_the_newest_save_from_before_a_split = None

    def test_a_split_restarts_nothing_the_page_says_press_resync(self):
        w = self.watch()
        w.client_line(1, '[X4LAN] NATIVE_GATE SYNCVIEW_OUT first=4300 compared=4310 mismatches=3 diverged=true')
        w.relay_line('NATIVE_GATE DESYNC tick=4301 slot=2 first=4300 digests=1:aa,2:bb')
        for _ in range(3):
            w.poll()
            self.clock.now += rejoin.SAVE_WAIT_S
        self.assertEqual(self.words, [])                                    # nothing told the relay: no '1', no end
        self.assertEqual((w.phase, w.why, w.over()), ('off', 'manual', False))
        self.assertEqual(self.shown[-1]['phase'], 'flagged')
        text = self.shown[-1]['text']
        self.assertIn('Out of sync since step 4300', text)
        self.assertIn('Nothing restarts by itself: press Resync when you are ready', text)
        self.assertIn('saved and restarted for everyone, everyone where they are (X4 closes and comes back by itself)', text)
        self.assertIn('no automatic restart (it restarts only when the host presses Resync)', ' '.join(self.lines))
        desync_save(self.run, tick=4321)                                    # the split's save comes: still nothing
        w.poll()
        self.assertEqual((self.words, w.phase), ([], 'off'))

    def test_the_hosts_press_restarts_from_a_save_made_after_it(self):
        rejoin.HISTORY[:] = [self.clock() - 30, self.clock() - 60]          # the loop guard would refuse an automatic one
        w = self.watch()
        w.client_line(1, 'SYNCVIEW_OUT first=4300')
        w.poll()
        desync_save(self.run, tick=4321)                                    # the split's save
        self.clock.now += 600                                               # ten minutes of play out of sync
        w.request(True)                                                     # the host presses Resync
        w.poll()
        self.assertEqual(self.words, ['1'])
        self.assertEqual(self.shown[-1]['phase'], 'saving')
        self.assertIn('the game is saved and restarted for everyone', self.shown[-1]['text'])
        self.clock.now += rejoin.SAVE_FALLBACK_S + 5
        w.poll()
        self.assertEqual(self.words, ['1'])                                 # not the split's save; no fall-back by itself
        desync_save(self.run, tick=40321)                                   # the save the press asked
        w.poll()
        self.assertEqual(self.words, ['1', '2:-:baf5:c0000215'])
        w.client_line(1, '[X4LAN] NATIVE_GATE RESYNC_END_SEEN slot=1 where=-:baf5:c0000215 at=40400')
        w.relay_line('NATIVE_GATE RESYNC_END tick=40400 after_s=3 why=left at=2026-12-09T16:00:00Z')
        w.poll()
        self.assertTrue(w.over())
        r = w.result()
        self.assertEqual((r['manual'], r['desync'], r['tick']), (True, 4300, 40321))
        self.assertEqual(rejoin.next_round({'rejoin': r}, {'name': 'Friday', 'slot': 1}), f"CONTINUE|0|{'ab' * 8}|Friday|slot=1")

    def join_watch(self, slots=(2,), on=True):
        self.slot_words = []
        def told_slot(k, word):
            self.slot_words.append((k, word))
            return True
        def told(word):
            self.words.append(word)
            return True
        return rejoin.Watch('host', self.run, self.clock() - 600, self.lines.append, tell=told,
                            where=lambda: rejoin.where_word('', 47861, ['192.0.2.21']), show=self.shown.append,
                            own_relay=True, clock=self.clock, join_slots=slots, tell_slot=told_slot, join_on=on)

    def test_the_join_resync_keeps_the_hosts_game_and_sends_the_others_back(self):
        # fastsync-2: the host's press in a join game with the switch on: no save, no session end; slot 2 alone leaves
        # and rejoins; back in sync once it joined and no split came within JOIN_CHECK_S
        w = self.join_watch()
        w.client_line(1, 'SYNCVIEW_OUT first=4300')
        w.relay_line('NATIVE_GATE DESYNC tick=4300 first=4300 mismatches=1')
        w.poll()
        self.assertEqual(self.slot_words, [])                               # manual: a split alone does nothing
        w.request(True)
        w.poll()
        self.assertEqual(self.words, [])                                    # no '1': nobody saves, nobody ends
        self.assertEqual(self.slot_words, [(2, '2:-:baf5:c0000215,0')])   # the kept mark (rejoin.kept_word)
        self.assertEqual(self.shown[-1]['phase'], 'joining')
        self.assertIn("host's game is kept", self.shown[-1]['text'])
        self.assertFalse(w.busy())                                          # the host's session goes on
        for line in ('NATIVE_GATE RESYNC_REJOIN slot=2 tick=4500 word=2:-:baf5:c0000215 at=x',
                     'NATIVE_GATE DROP slot=2 tick=4510 waited_ms=0 at=x',
                     'NATIVE_GATE JOIN slot=2 queued save_tick=4800', 'NATIVE_GATE JOIN slot=2 catching_up first_report=4801'):
            w.relay_line(line)
            self.clock.now += 10
            w.poll()
        self.assertEqual(w.phase, 'joining')
        self.assertEqual(self.shown[-1]['join'], {'2': 'catching_up'})
        w.relay_line('NATIVE_GATE JOIN slot=2 joined tick=5100 catch_up_s=12.0')
        w.poll()
        self.assertEqual(w.phase, 'joincheck')
        self.clock.now += rejoin.JOIN_CHECK_S + 1
        w.poll()
        self.assertEqual(w.phase, 'play')
        self.assertEqual(self.shown[-1]['phase'], 'back')
        self.assertFalse(w.over())
        self.assertEqual(self.words, [])
        self.assertEqual(w.result()['join_resync'], {'back': 1, 'fallback': None})
        w.request(True)                                                     # a new press: the join path again
        w.poll()
        self.assertEqual(len(self.slot_words), 2)

    def pressed(self, w, *lines, own=True):
        self.slot_words.clear()
        self.words.clear()
        for line in lines:
            w.relay_line(line) if own else w.client_line(1, '[=ERROR=] 4802.43 [X4LAN] ' + line)
        w.request(True)
        w.poll()
        return [k for k, _ in self.slot_words]

    def test_a_press_with_a_friend_in_the_waiting_room_reloads_everybody(self):
        # 28 Dec: the host had chosen the fast way, the second player had come into the running game; the press for the third one
        # sent the second through the running game once more, and the third stayed in the room
        from lockstep.launcher import letin
        room = types.SimpleNamespace(friends=lambda: [])
        for ready, alone, sent in ((True, False, []), (False, False, [2]), (True, True, [2])):
            with self.subTest(ready=ready, alone=alone):
                w = self.join_watch(slots=(2, 3, 4))
                w.room = letin.Door(room, clock=self.clock, log=self.lines.append)
                w.room.friends, w.room.alone = [{'slot': 3, 'name': 'Tom', 'ready': ready}], alone
                self.assertEqual(self.pressed(w, 'NATIVE_GATE DROP slot=3 step=1 why=empty', 'NATIVE_GATE DROP slot=4 step=1 why=empty'),
                                 sent)
                self.assertEqual(w.phase, 'joining' if sent else 'saving')
                self.assertEqual(self.words, [] if sent else ['1'])

    def test_a_press_with_nobody_in_the_free_slots_saves_at_once(self):
        # 24 Dec: a player's late join parted at its first step, their slot was free again; the host's Resync asked that
        # slot to come back and nobody was there: 300 s, then the full resync. A slot nobody ever had was asked as well.
        w = self.join_watch(slots=(2,))
        w.away = {2}                                                        # free since the start
        self.assertEqual(self.pressed(w, 'NATIVE_GATE JOIN slot=2 failed reason=mismatch:digest_tick_1660 state=handover'), [])
        self.assertEqual((w.phase, self.words), ('saving', ['1']))          # in the same moment
        self.assertTrue(any('player 2 came in late' in line for line in self.lines), self.lines)   # and is waited for (came)
        w = self.join_watch(slots=(2,))
        w.away = {2}
        self.assertEqual(self.pressed(w), [])
        self.assertTrue(any('nobody plays' in line for line in self.lines), self.lines)
        # slot 2 plays, 3 is free: only 2 is asked, whether the games differ or not
        for first in ((), ('NATIVE_GATE DESYNC tick=4300 first=4300 mismatches=1 slots=2,3 active=3',)):
            w = self.join_watch(slots=(2, 3))
            w.away = {3}
            self.assertEqual(self.pressed(w, *first), [2])
        # 3 dropped in: both; 3 left again: 2 alone
        w = self.join_watch(slots=(2, 3))
        w.away = {3}
        self.assertEqual(self.pressed(w, 'NATIVE_GATE JOIN slot=3 joined tick=5100'), [2, 3])
        w = self.join_watch(slots=(2, 3))
        self.assertEqual(self.pressed(w, 'NATIVE_GATE DROP slot=3 tick=5100 waited_ms=0 at=x'), [2])
        # both left: the full resync, and once again at the next press
        w = self.join_watch(slots=(2, 3))
        gone = [f'NATIVE_GATE DROP slot={k} tick=5100 waited_ms=0 at=x' for k in (2, 3)]
        self.assertEqual(self.pressed(w, *gone), [])
        self.assertEqual(w.phase, 'saving')

    def test_on_the_servers_relay_the_hosts_own_x4_says_that_the_game_plays(self):
        # 28 Dec, a test game over the server's relay: the waiting room took it for one that does not play yet and never reloaded it
        from lockstep.launcher import nethost
        step = '[=ERROR=] 4802.43 [X4LAN] NATIVE_GATE WORLD_HASH tick={} hash=x'
        for own_relay, plays in ((False, True), (True, False)):                # (its own relay says its step itself)
            w = self.join_watch(slots=(2,))
            w.own_relay = own_relay
            job = types.SimpleNamespace(flow=types.SimpleNamespace(session_info={'rejoin_watch': w}), session_tick=lambda: 0)
            for line, now in (('NATIVE_GATE CHAT_ARMED slot=1', False), (step.format(1), False), (step.format(2), plays),
                              (step.format(1), plays)):
                w.client_line(1, line)
                self.assertEqual((w.plays, nethost.HostJob.steps_run(job)), (now, now), (own_relay, line))
        job.session_tick = lambda: 5
        self.assertTrue(nethost.HostJob.steps_run(job))
        self.assertFalse(nethost.HostJob.steps_run(types.SimpleNamespace(flow=types.SimpleNamespace(session_info={}), session_tick=lambda: 0)))

    def test_on_the_servers_relay_the_hosts_own_x4_says_who_is_back(self):
        # 24 Dec: no relay rows reach the host there; a quick resync that had worked was followed by the full one after 300 s
        def watch(slots=(2,)):
            w = self.join_watch(slots=slots)
            w.own_relay = False
            return w
        step = 'NATIVE_GATE WORLD_HASH tick={} hash=x'
        w = watch()
        self.assertEqual(self.pressed(w), [2])
        for line, state in (('NATIVE_GATE JOIN_ABORT tick=4510 k=2 reason=dropped', 'dropped'),
                            ('NATIVE_GATE JOIN_SAVE_AT tick=4700 k=2 save_tick=4800 mask=1 nonce=ab mine=1', 'queued'),
                            ('NATIVE_GATE JOIN_SAVED tick=4900 from=1 k=2 save_tick=4800 bytes=9 package=ab portable=cd', 'saved'),
                            ('NATIVE_GATE JOIN_HANDOVER tick=5090 k=2 at=5100', 'handover'), (step.format(5100), 'handover')):
            self.clock.now += rejoin.JOIN_WAIT_S - 10                       # each step starts the wait again
            w.client_line(1, '[=ERROR=] 4802.43 [X4LAN] ' + line)
            self.assertEqual((w.joins[2], 2 in w.away), (state, state in ('dropped', 'queued', 'saved')), line)
            w.since = self.clock.now                                        # (not JOIN_WAIT_MAX_S here)
            w.poll()
            self.assertEqual(w.phase, 'joining', line)
        w.client_line(1, step.format(5101))                                 # this X4 went on with them
        w.poll()
        self.assertEqual(w.phase, 'joincheck')
        self.clock.now += rejoin.JOIN_CHECK_S + 1
        w.poll()
        self.assertEqual((self.shown[-1]['phase'], self.words), ('back', []))
        self.assertFalse(w.handover_at)
        # refused at its first step, before or after this X4 went on; another split after it: the full resync
        for after in (False, True):
            for bad in ('mismatch', 'split'):
                w = watch()
                self.pressed(w)
                w.server_desync({'tick': 4300, 'mismatches': 7})
                w.client_line(1, 'NATIVE_GATE JOIN_HANDOVER tick=5090 k=2 at=5100')
                if after or bad == 'split':
                    w.client_line(1, step.format(5101))
                    w.poll()
                    w.server_desync({'tick': 4300, 'mismatches': 7})        # the count of before
                    w.poll()
                    self.assertEqual(w.phase, 'joincheck')
                if bad == 'mismatch':
                    w.client_line(1, 'NATIVE_GATE JOIN_ABORT tick=5102 k=2 reason=mismatch')
                    self.assertIn(2, w.away)
                else:
                    w.server_desync({'tick': 4300, 'mismatches': 8})
                w.poll()
                self.assertIsNotNone(w.join_failed, (after, bad))
        # who came and went before the press counts there too; with a relay of its own the relay's rows alone do
        w = watch(slots=(2, 3))
        w.away = {3}
        self.assertEqual(self.pressed(w, 'NATIVE_GATE JOIN_HANDOVER tick=5090 k=3 at=5100',
                                      'NATIVE_GATE JOIN_ABORT tick=5102 k=2 reason=dropped', own=False), [3])
        w = self.join_watch(slots=(2, 3))
        self.assertEqual(self.pressed(w, 'NATIVE_GATE JOIN_ABORT tick=5102 k=2 reason=dropped', own=False), [2, 3])
        w.server_desync({'tick': 1, 'mismatches': 5})
        self.assertEqual(w.server_unequal, 0)

    def test_the_automatic_way_back_asks_nobody_who_left(self):
        for away, asked in (((), []), ((3,), [2])):   # 2 and 3 of three players: too many; 3 is gone: 2 alone
            w = self.join_watch(slots=(2, 3))
            w.hotjoin_auto_on, w.away = True, set(away)
            w.relay_line('NATIVE_GATE DESYNC tick=4300 first=4300 mismatches=1 slots=2,3 active=%d' % (3 - len(away)))
            self.clock.now += rejoin.CHECK_MAX_S + 1
            w.poll()
            self.assertEqual([k for k, _ in self.slot_words], asked)

    def test_a_failed_join_resync_runs_the_full_resync(self):
        for failure in ('failed', 'late', 'split'):
            self.words.clear()
            w = self.join_watch(slots=(2, 3))
            w.request(True)
            w.poll()
            self.assertEqual([k for k, _ in self.slot_words[-2:]], [2, 3])
            if failure == 'failed':
                w.relay_line('NATIVE_GATE JOIN slot=3 failed reason=mismatch:digest_tick_4802 state=catching_up')
            elif failure == 'late':
                w.relay_line('NATIVE_GATE JOIN slot=2 joined tick=5100')
                self.clock.now += rejoin.JOIN_WAIT_S + 1
            else:
                w.relay_line('NATIVE_GATE JOIN slot=2 joined tick=5100')
                w.relay_line('NATIVE_GATE JOIN slot=3 joined tick=5110')
                w.poll()
                self.assertEqual(w.phase, 'joincheck')
                w.relay_line('NATIVE_GATE DESYNC tick=5400 first=5400 mismatches=2')
            w.poll()
            self.assertIsNotNone(w.join_failed, failure)
            self.assertIn('full resync runs now', self.shown[-1]['text'])
            w.poll()                                                        # the full resync's first step
            self.assertEqual(self.words, ['1'], failure)
            self.assertEqual(w.phase, 'saving')

    def test_an_automatic_way_back_that_fails_reloads_nobody(self):
        # 28 Dec: a player who had parted was sent back by himself and closed X4; 300 s later everybody was reloaded,
        # and nobody had pressed Resync
        ways = {'closed': ('NATIVE_GATE DROP slot=2 tick=4510 waited_ms=0 at=x',),
                'failed': ('NATIVE_GATE DROP slot=2 tick=4510 waited_ms=0 at=x', 'NATIVE_GATE JOIN slot=2 queued save_tick=4800',
                           'NATIVE_GATE JOIN slot=2 failed reason=mismatch:digest_tick_4802 state=catching_up'),
                'split': ('NATIVE_GATE JOIN slot=2 joined tick=5100', 'NATIVE_GATE DESYNC tick=5400 first=5400 mismatches=2 slots=2 active=3'),
                'untold': ()}
        for failure, rows in ways.items():
            with self.subTest(failure=failure):
                self.words.clear()
                self.shown.clear()
                w = self.join_watch(slots=(2, 3))
                w.hotjoin_auto_on, w.player_names = True, {2: 'Bob', 3: 'Cara'}
                if failure == 'untold':
                    w.tell_slot = lambda k, word: self.slot_words.append((k, word))
                w.relay_line('NATIVE_GATE DESYNC tick=4300 first=4300 mismatches=1 slots=2 active=3')
                self.clock.now += rejoin.CHECK_MAX_S + 1
                w.poll()
                self.assertEqual([k for k, _ in self.slot_words], [2])
                for line in rows:
                    w.relay_line(line)
                    w.poll()
                for _ in range(40):                                         # twenty minutes on
                    self.clock.now += 30
                    w.poll()
                self.assertEqual(self.words, [])                            # nobody saves, nobody ends
                self.assertFalse(w.busy() or w.over() or w.phase in ('saving', 'joining', 'joincheck'), w.phase)
                said = [s['news'] for s in self.shown if 'could not come back' in s.get('news', '')]
                self.assertEqual(set(said), {'Bob could not come back into the game. Press Resync if everybody shall reload.'})
                self.assertEqual(self.shown[-1]['phase'], 'flagged')        # the page offers the Resync
                self.assertEqual(2 in w.away, failure in ('closed', 'failed'))
                self.slot_words.clear()
                w.request(True)                                             # the host presses: everybody, with a save of now
                w.poll()
                self.assertEqual((self.slot_words, self.words, w.phase), ([], ['1'], 'saving'))
                self.assertIsNone(w.saved)

    def test_who_came_back_after_all_is_an_ordinary_player_again(self):
        w = self.join_watch(slots=(2, 3))
        w.hotjoin_auto_on = True
        w.relay_line('NATIVE_GATE DESYNC tick=4300 first=4300 mismatches=1 slots=2 active=3')
        self.clock.now += rejoin.CHECK_MAX_S + 1
        w.poll()
        w.relay_line('NATIVE_GATE DROP slot=2 tick=4510 waited_ms=0 at=x')
        self.clock.now += rejoin.JOIN_WAIT_S + 1
        w.poll()
        self.assertEqual((w.phase, w.dropped_slots, w.came_now()), ('play', {2}, [2]))
        w.relay_line('NATIVE_GATE JOIN slot=2 joined tick=9100')
        self.assertEqual((w.dropped_slots, w.away), (set(), set()))
        self.assertEqual((self.shown[-1]['phase'], self.shown[-1]['text']), ('back', rejoin.TEXT['join_back']))
        self.assertEqual(self.pressed(w), [2, 3])                           # the quick way for both, as ever

    def test_who_came_back_on_the_servers_relay_counts_once_his_steps_match(self):
        for ending in ('JOIN_ABORT tick=9000 k=2 reason=mismatch', 'WORLD_HASH tick=9101 hash=x'):
            w = self.join_watch(slots=(2, 3))
            w.own_relay, w.hotjoin_auto_on = False, True
            w.client_line(1, 'SYNCVIEW_OUT first=4300 compared=4300 mismatches=1 diverged=true digests=1:aa,2:cc,3:aa')
            w.client_line(1, 'SYNCVIEW_SPLIT kind=apart start=4300 last=4360 steps=60 why=stays digests=1:aa,2:cc,3:aa')
            w.poll()
            w.client_line(1, 'NATIVE_GATE JOIN_ABORT tick=4400 k=2 reason=dropped')
            self.clock.now += rejoin.JOIN_WAIT_S + 1
            w.poll()
            self.assertEqual((w.phase, w.not_back, self.shown[-1]['phase']), ('play', (2,), 'flagged'))
            w.client_line(1, 'NATIVE_GATE JOIN_HANDOVER tick=8990 k=2 at=9100')
            w.client_line(1, 'NATIVE_GATE ' + ending)
            back = 'WORLD_HASH' in ending
            self.assertEqual((w.not_back, self.shown[-1]['phase']), (() if back else (2,), 'back' if back else 'flagged'))

    def test_two_were_sent_back_and_one_came(self):
        w = self.join_watch(slots=(2, 3, 4, 5))
        w.hotjoin_auto_on, w.player_names = True, {2: 'Bob', 3: 'Cara'}
        w.relay_line('NATIVE_GATE DESYNC tick=4300 first=4300 mismatches=1 slots=2,3 active=5')
        self.clock.now += rejoin.CHECK_MAX_S + 1
        w.poll()
        self.assertEqual([k for k, _ in self.slot_words], [2, 3])
        for line in ('DROP slot=2 tick=4510 waited_ms=0 at=x', 'DROP slot=3 tick=4510 waited_ms=0 at=x', 'JOIN slot=3 joined tick=5100'):
            w.relay_line('NATIVE_GATE ' + line)
        self.clock.now += rejoin.JOIN_WAIT_S + 1
        w.poll()
        w.poll()
        self.assertEqual((w.phase, w.desync, w.dropped_slots), ('play', None, {2}))
        self.assertEqual(self.shown[-1]['text'], rejoin.TEXT['not_back'].format(who='Bob'))

    def test_a_join_that_goes_on_step_by_step_is_waited_for(self):
        # sync-4, J2 13 Dec: X4 restarted, a 203 MB join save, a 2 min load, catch-up at 7.7 steps/s: handed over at 270 s
        # and given up at 300 s from the word. Each step of the join starts the wait again, JOIN_WAIT_MAX_S in all.
        w = self.join_watch()
        w.request(True)
        w.poll()
        for line in ('NATIVE_GATE JOIN slot=2 queued save_tick=2218', 'NATIVE_GATE JOIN slot=2 catching_up first_report=2252',
                     'NATIVE_GATE JOIN slot=2 handover tick=3740'):
            self.clock.now += rejoin.JOIN_WAIT_S - 10
            w.relay_line(line)
            w.poll()
            self.assertEqual(w.phase, 'joining', line)
        self.clock.now += rejoin.JOIN_WAIT_MAX_S - 3 * (rejoin.JOIN_WAIT_S - 10) + 1
        w.poll()
        self.assertIsNotNone(w.join_failed)                                 # never longer than JOIN_WAIT_MAX_S
        self.assertIn('handover', w.join_failed)

    def test_a_join_whose_digests_differed_is_no_join(self):
        # sync-4, J6 14 Dec: the relay's 'joined' of an observed join (join_observe) with 1321 unequal digests from T+1;
        # the host called it back in the game, then found the split 60 s later. Now the full resync runs at once.
        w = self.join_watch()
        w.request(True)
        w.poll()
        w.relay_line('NATIVE_GATE JOIN slot=2 joined tick=2738 catch_up_s=123.9 diagnostic=join_observe '
                     'digest_mismatches=1321 first_digest_mismatch=1417')
        w.poll()
        self.assertIsNotNone(w.join_failed)
        self.assertTrue(any('1321 digests unlike' in line for line in self.lines), self.lines[-3:])
        w = self.join_watch()
        w.request(True)
        w.poll()
        w.relay_line('NATIVE_GATE JOIN slot=2 joined tick=2738 catch_up_s=12.0 diagnostic=join_observe digest_mismatches=0')
        w.poll()
        self.assertEqual(w.phase, 'joincheck')

    def test_a_kept_x4_plays_the_drop_in_join_only_with_its_switch(self):
        from lockstep.launcher import netlobby
        self.assertTrue(netlobby.again_join_on({}))
        self.assertTrue(netlobby.again_join_on({'X4MP_INPLACE_JOIN': '1'}))
        self.assertTrue(netlobby.again_join_on({'X4MP_ZERO_RESTART': '1'}))
        self.assertFalse(netlobby.again_join_on({'X4MP_INPLACE_JOIN': '0'}))
        self.assertFalse(netlobby.again_join_on({'X4MP_ZERO_RESTART': '0'}))

    def test_a_full_resync_after_a_failed_join_takes_the_save_of_the_press(self):
        # sync-4, J1 13 Dec: X4 saves once, at the press; the full resync 300 s later waited for a newer save, which never
        # came ('no desync save after 60 s'). The split's save (before the press) is still not this restart's.
        desync_save(self.run, tick=913)
        w = self.join_watch()
        w.request(True)
        w.poll()
        self.assertEqual(w.phase, 'joining')
        desync_save(self.run, tick=1138)                                    # X4's save of the press, seconds later
        self.clock.now += rejoin.JOIN_WAIT_S + 1
        w.poll()                                                            # player 2 not back: the full resync
        self.assertIsNotNone(w.join_failed)
        w.poll()
        self.assertEqual(self.words[0], '1')
        self.clock.now += rejoin.SAVE_AGAIN_ROW_S + 1                       # (no save of now: X4 does not answer)
        w.poll()
        w.poll()
        self.assertEqual(self.words[-1][:1], '2')                          # the end word at once: the press's save
        self.assertEqual(w.saved['tick'], 1138)
        self.assertNotIn(rejoin.KEPT_MARK, rejoin.parse_where(self.words[-1][2:])['addresses'])
        self.assertNotIn('kept', rejoin.parse_where(self.words[-1][2:]))    # the full resync's word: a continued game

    def test_a_quick_resync_given_up_later_saves_the_game_of_now(self):
        # 24 Dec, a game in a battle: the full resync that came 301 s after the press went back to the save of the press:
        # the host had played on for 5,041 steps, all lost
        press = '[=ERROR=] 1.0 [X4LAN] NATIVE_GATE RESYNC_PRESSED slot=1 insync=true at={}'
        def given_up(after=rejoin.JOIN_WAIT_S + 1, row=True):
            for old in (self.run / 'saves/player').glob('*desync-t*'):
                old.unlink()
            self.words.clear()
            self.shown.clear()
            desync_save(self.run, tick=913)                                 # the split's
            w = self.join_watch()
            if row:
                w.client_line(1, press.format(1130))
            w.request(True)
            w.poll()
            desync_save(self.run, tick=1138)                                # the press's own
            if after < rejoin.JOIN_WAIT_S:
                self.clock.now += after
                w.relay_line('NATIVE_GATE JOIN slot=2 failed reason=mismatch:digest_tick_4802 state=catching_up')
            else:
                self.clock.now += after
            w.poll()
            self.assertIsNotNone(w.join_failed)
            w.poll()
            self.assertEqual((w.phase, self.words), ('saving', ['1']) if w.again_at else (w.phase, self.words))
            return w
        w = given_up()
        asked = [s.get('save_again') for s in self.shown if s['phase'] == 'saving']
        self.assertEqual(len(set(asked)), 1)                                # one number, in every state of this ask
        self.assertGreater(asked[0], 0)
        w.client_line(1, press.format(6200) + f' again={asked[0]}')
        self.clock.now += 5
        w.poll()
        self.assertEqual(self.words, ['1'])                                 # the press's save is there, but not taken
        desync_save(self.run, tick=6210)
        w.poll()
        self.assertEqual((w.saved['tick'], self.words[-1][:1]), (6210, '2'))
        self.assertNotIn('save_again', self.shown[-1])
        # X4 does not answer, refuses for good, or does not finish it: the save of the press, as before
        for trouble in ('silent', 'refused', 'late'):
            for row in (True, False):
                w = given_up(row=row)
                if trouble == 'silent':
                    self.clock.now += rejoin.SAVE_AGAIN_ROW_S - 1
                    w.poll()
                    self.assertEqual(self.words, ['1'], (trouble, row))
                    self.clock.now += 2
                else:
                    w.client_line(1, press.format(6200) + ' again=1')
                    w.poll()
                    self.assertEqual(self.words, ['1'], (trouble, row))
                    if trouble == 'refused':
                        w.client_line(1, 'NATIVE_GATE PLAYER_SAVE_GAVE_UP name=desync-t6210 slot=1 why=busy at=6230')
                    else:
                        w.client_line(1, 'NATIVE_GATE DESYNC_SAVE asked slot=1 ok=true first=6200 at=6200')
                        w.client_line(1, 'NATIVE_GATE PLAYER_SAVE_RETRY name=desync-t6210 slot=1 why=busy at=6230')
                        self.clock.now += rejoin.SAVE_FALLBACK_S + 1
                for _ in range(3):                                          # (a request without its row: at its second poll)
                    w.poll()
                self.assertEqual((w.saved and w.saved['tick'], self.words[-1][:1]), (1138, '2'), (trouble, row, self.lines[-3:]))
        # put off by the game (the host out in the suit): waited for
        w = given_up()
        w.client_line(1, press.format(6200) + ' again=1')
        w.client_line(1, 'NATIVE_GATE PLAYER_SAVE postponed name=desync-t6210 slot=1 why=suit at=6205')
        for _ in range(4):
            self.clock.now += rejoin.SAVE_FALLBACK_S
            w.poll()
        self.assertEqual((w.phase, self.words), ('saving', ['1']))
        # given up at once after the press: its own save is as good as new
        w = given_up(after=rejoin.SAVE_AGAIN_AFTER_S - 5)
        self.assertIsNone(w.again_at)
        self.assertFalse([s for s in self.shown if 'save_again' in s])
        self.assertEqual(w.saved['tick'], 1138)

    def test_the_kept_word_tells_the_joiner_to_join_the_same_running_game(self):
        # sync-4, J1 13 Dec: the joiner took the join resync's word for a full resync's and waited for a new game id
        word = rejoin.kept_word(rejoin.where_word('ABCD-EFGH', 47741, ['192.0.2.10', '198.51.100.20']))
        self.assertRegex(word, r'^2:414243442d45464748:ba7d:c000020a,c6336414,0$')
        where = rejoin.parse_where(word[2:])
        self.assertEqual((where['code'], where['port'], where['addresses'], where['kept']),
                         ('ABCD-EFGH', 47741, ['192.0.2.10', '198.51.100.20'], True))
        self.assertEqual(rejoin.kept_word('2'), '2:-:-:0')
        self.assertEqual(rejoin.kept_word(word), word)                      # marked once
        sys.path.insert(0, str(ROOT / 'tools' / 'dev'))
        import native_gate_relay
        for text in (word, rejoin.kept_word('2'), rejoin.kept_word(rejoin.where_word('ABCDEFGHIJKLMNOP', 65535,
                                                                                         ['192.0.2.11', '192.0.2.12', '192.0.2.13']))):
            self.assertTrue(native_gate_relay.RESYNC_WORD.fullmatch(text), text)   # the relay passes it on
        info = {'role': 'join', 'mode': 'direct', 'slot': 2, 'code': 'ABCD-EFGH', 'game_id': '0' * 15 + '1',
                'address': '192.0.2.10', 'tcp_port': 47741, 'save_sha256': 'a' * 64, 'save_listed_sha256': 'b' * 64}
        kept = rejoin.next_info({'rejoin': {'role': 'join', 'where': where}}, dict(info), lambda text: None)
        self.assertEqual((kept['game_id'], kept['save_sha256'], kept['save_listed_sha256'], kept['kept'], kept['kept_slot']),
                         ('', '', '', True, 2))
        # a full resync's word: the guards stay (a new game, a new session save)
        full = rejoin.parse_where(rejoin.where_word('ABCD-EFGH', 47741, ['192.0.2.10'])[2:])
        self.assertEqual(rejoin.next_info({'rejoin': {'role': 'join', 'where': full}}, dict(info), lambda text: None), info)
        self.assertEqual(rejoin.next_round({'rejoin': {'role': 'join', 'where': where}}, kept),
                         'JOINCODE|192.0.2.10:47741,198.51.100.20:47741')

    def test_the_join_resync_needs_its_switch_and_a_join_game(self):
        for kwargs in ({'on': False}, {'slots': ()}):
            self.words.clear()
            w = self.join_watch(**kwargs)
            w.request(True)
            w.poll()
            self.assertEqual(self.words, ['1'], kwargs)                     # today's full resync
        self.assertTrue(rejoin.join_resync_on({}))
        self.assertTrue(rejoin.join_resync_on({'X4MP_JOIN_RESYNC': '1'}))
        self.assertTrue(rejoin.join_resync_on({'X4LS_JOIN_RESYNC': '1'}))
        self.assertFalse(rejoin.join_resync_on({'X4MP_JOIN_RESYNC': '0'}))
        self.assertFalse(rejoin.join_resync_on({'X4MP_HOTJOIN_RESYNC': '0'}))
        w = self.join_watch()                                               # a /restart is never a join resync
        w.request(True, restart=True)
        self.words.clear()
        w.poll()
        self.assertEqual(self.words, ['1'])

    def test_a_press_without_a_save_in_time_keeps_the_game_and_may_be_pressed_again(self):
        w = self.watch()
        w.client_line(1, 'SYNCVIEW_OUT first=10')
        w.poll()
        w.request(True)
        w.poll()
        self.clock.now += rejoin.SAVE_WAIT_S + 1
        w.poll()
        self.assertEqual((self.words, w.phase), (['1', '0'], 'failed'))
        self.assertIn('Press Resync', self.shown[-1]['text'])
        w.request(True)
        w.poll()
        self.assertEqual((self.words[-1], w.phase), ('1', 'saving'))
        w.request(False)                                                    # the host's Cancel
        w.poll()
        self.assertEqual((self.words[-1], w.phase), ('0', 'cancelled'))

    def test_a_cancel_behind_the_first_sector_put_together_is_refused(self):
        """25 Dec: the worlds are the same again only behind the load, so the game would go on out of sync."""
        shut = 'WARN NATIVE_GATE SECTOR_SAVES shut at=1609 at_once=1'
        for row, after, refused in ((shut + ' check=short', None, True),
                                    (shut, None, False),          # (out of sync before it: a Cancel changes nothing)
                                    ('DESYNC_SAVE asked slot=1 ok=true first=2446 sectors=1 at=2446', None, True),
                                    ('DESYNC_SAVE asked slot=1 ok=true first=2446 at=2446', None, False),
                                    # nothing is touched yet while a call keeps X4 from saving
                                    ('PLAYER_SAVE postponed name=desync-t2446 slot=1 why=call at=2447', None, False),
                                    (None, None, False),
                                    (shut + ' check=short', 'SECTOR_SAVES whole=1 steps=390 at=1999', True),
                                    (shut + ' check=short', 'SECTOR_SAVES open at=2899', False),
                                    (shut + ' check=short', 'WARN SECTOR_SAVES called_off steps=1200 left=139 at=2809', False),
                                    (shut + ' check=short', 'PLAYER_SAVE_FAILED name=desync-t2024 slot=1 why=busy at=2024', False)):
            self.words.clear()
            w = self.watch()
            w.request(True)
            w.poll()
            for line in (row, after):
                if line:
                    w.client_line(1, 'NATIVE_GATE ' + line)
            w.request(False)
            w.poll()
            self.assertEqual((w.phase, self.words), ('saving', ['1']) if refused else ('cancelled', ['1', '0']), (row, after))
            if refused:
                self.assertIn('cannot be cancelled any more', self.shown[-1]['news'])

    def test_a_call_that_is_over_puts_no_save_off_any_longer(self):
        """The press waited for the end of a call and is asked for now. X4 does not make the save after all and says nothing
        more: the press runs out as any other, and does not wait for ever for a call that has ended."""
        pressed = 'RESYNC_PRESSED slot=1 insync=true at={}'
        call = 'PLAYER_SAVE postponed name=desync-t2446 slot=1 why=call at=2447'
        suit = 'PLAYER_SAVE postponed name=desync-t2446 slot=1 why=suit at=2447'
        for rows, ends in (((call,), False),                                # the call goes on
                           ((call, 'DESYNC_SAVE asked slot=1 ok=true first=2446 at=3100'), True),
                           ((call, pressed.format(3100)), True),
                           # put off because of the suit it is in the game's queue: asked for before, and still to come
                           ((suit, 'DESYNC_SAVE asked slot=1 ok=false why=one_on_its_way first=2446 at=3100'), False)):
            w = self.watch()
            w.request(True)
            w.poll()
            for row in (pressed.format(2446), *rows):
                w.client_line(1, 'NATIVE_GATE ' + row)
                w.poll()
            self.clock.now += rejoin.SAVE_WAIT_S + 1
            w.poll()
            self.assertEqual(w.phase, 'failed' if ends else 'saving', rows)

    def test_a_press_without_a_save_in_a_minute_offers_the_earlier_save_to_the_host(self):
        """After the host's press nothing falls back to an earlier save by itself (9 Dec): after SAVE_FALLBACK_S the page
        offers the newest earlier save (here the split's own desync save, newer than the autosave) and the host's chat
        hears of it once; the restart waits until the host takes it (RESYNC|offer)."""
        folder = desync_save(self.run, tick=1800)
        (folder / 'desync-t1800.xml.gz').rename(folder / 'autosave-t1800.xml.gz')
        data = json.loads((folder / 'desync-t1800.json').read_text(encoding='utf-8'))
        (folder / 'desync-t1800.json').unlink()
        data.update(kind='periodic', file='autosave-t1800.xml.gz', save_name='autosave', title='autosave-t1800')
        (folder / 'autosave-t1800.json').write_text(json.dumps(data), encoding='utf-8')
        w = self.watch()
        w.client_line(1, 'SYNCVIEW_OUT first=4300')
        w.poll()
        desync_save(self.run, tick=4321)                                    # the split's save
        self.assertFalse(w.take_offer())                                    # nothing offered: nothing taken
        w.request(True)
        w.poll()
        self.clock.now += rejoin.SAVE_FALLBACK_S + 1
        w.poll()
        self.assertEqual(self.words, ['1'])                                 # offered, not taken
        shown = self.shown[-1]
        self.assertEqual((shown['phase'], shown['running'], shown['offer']['tick']), ('saving', True, 4321))
        self.assertIn("press 'Restart from that save'", shown['text'])
        self.assertIn('/resync earlier', shown['news'])
        for _ in range(3):
            self.clock.now += 10
            w.poll()
        self.assertEqual(self.words, ['1'])
        self.assertTrue(w.take_offer())                                     # the host takes it
        self.assertFalse(w.take_offer())
        w.poll()
        self.assertEqual(self.words, ['1', '2:-:baf5:c0000215'])
        self.assertEqual(w.result()['tick'], 4321)

    def test_a_press_in_sync_cancelled_or_unsaved_says_the_game_goes_on(self):
        w = self.watch()
        w.request(True)
        w.poll()
        self.assertEqual((self.words, self.shown[-1]['phase']), (['1'], 'saving'))
        w.request(False)
        w.poll()
        self.assertEqual((self.words[-1], w.phase, self.shown[-1]['text']), ('0', 'cancelled', 'The restart was cancelled: the game goes on.'))
        w.request(True)
        w.poll()
        self.clock.now += rejoin.SAVE_WAIT_S + 1
        w.poll()
        self.assertEqual((self.words[-1], w.phase), ('0', 'failed'))
        self.assertEqual(self.shown[-1]['text'], 'The resync did not happen (the game was not saved in time): the game goes on. '
                                                 'Press Resync to try again.')
        # the launcher's own row says it too (soak 17 Dec: 'the game goes on out of sync' after a press made in sync)
        self.assertIn('rejoin: no restart (the game was not saved in time): the game goes on in sync, as it was', self.lines)

    def test_a_joiners_press_is_refused(self):
        w = rejoin.Watch('join', self.run, self.clock() - 600, self.lines.append, tell=lambda word: self.words.append(word) or True,
                         show=self.shown.append, clock=self.clock)
        w.client_line(2, 'SYNCVIEW_OUT first=10')
        w.request(True)
        w.poll()
        self.assertEqual((self.words, w.phase, w.manual), ([], 'play', False))
        self.assertFalse(w.take_offer())


    def test_a_split_that_comes_back_together_is_checked_then_told_in_sync(self):
        """10 Dec: a conversation ended 11 steps apart on two clients; the relay's digests differed for 12 steps and were
        equal again, yet the page said "will not come back together". Now the page checks first, by the relay's rows; a
        split that matched again is in sync (no Resync flagged), and a later one is checked on its own (11 Dec)."""
        w = self.watch()
        w.relay_line('NATIVE_GATE DESYNC tick=3528 slots=2 first=3528 mismatches=1')
        w.poll()
        self.assertEqual((w.phase, w.why, self.words), ('off', 'manual', []))
        self.assertEqual((self.shown[-1]['phase'], self.shown[-1]['text']),
                         ('checking', 'In sync so far: checking a difference at step 3528.'))
        self.clock.now += 0.5
        w.relay_line('NATIVE_GATE RESYNC tick=3540 mismatches=12')
        w.poll()
        self.assertIn('checking', self.shown[-1]['text'])                  # equal, but not for long enough yet
        self.clock.now += rejoin.HEAL_S
        w.poll()
        self.assertEqual((self.shown[-1]['phase'], self.shown[-1]['text']),
                         ('healed', '12 steps differed from step 3528 and matched again: the game is in sync.'))
        self.clock.now += 60
        w.poll()
        self.assertEqual(len([x for x in self.shown if 'matched again' in x['text']]), 1)   # told once
        # a new split after the heal: checked on its own; it matches again too
        w.relay_line('NATIVE_GATE DESYNC tick=9010 slots=2 first=3528 mismatches=13')
        w.poll()
        self.assertEqual(self.shown[-1]['text'], 'In sync so far: checking a difference at step 9010.')
        w.relay_line('NATIVE_GATE RESYNC tick=9011 mismatches=13')
        self.clock.now += rejoin.HEAL_S
        w.poll()
        self.assertEqual(self.shown[-1]['text'], 'One step differed at step 9010 and matched again: the game is in sync.')
        # a third one stays apart: out of sync, the Resync advice
        w.relay_line('NATIVE_GATE DESYNC tick=20000 slots=2 first=3528 mismatches=14')
        w.poll()
        self.clock.now += rejoin.CHECK_S
        w.poll()
        self.assertEqual(self.shown[-1]['phase'], 'flagged')
        self.assertIn('Out of sync since step 20000', self.shown[-1]['text'])
        self.assertIn('press Resync when you are ready', self.shown[-1]['text'])
        w.relay_line('NATIVE_GATE RESYNC tick=20100 mismatches=114')
        self.clock.now += 60
        w.poll()
        self.assertIn('Out of sync', self.shown[-1]['text'])               # apart stays apart
        self.assertEqual(self.words, [])

    def test_lobby_checks_the_session_census_not_the_spread_window(self):
        """Only a census digest is decisive at once. Neither the old default nor the scan length says when it runs."""
        cfg = self.run / 'ui' / 'config.lua.append'
        cfg.parent.mkdir()
        base = ("X4LAN_CONFIG.native_gate_test = true\nX4LAN_CONFIG.slot = 'p1'\n"
                "X4LAN_CONFIG.port = 5000\nX4LAN_CONFIG.token = '1234'\n")
        start = types.SimpleNamespace(slot=1, clients=2, overlay=self.run, arm_at=0)
        flow = types.SimpleNamespace(state=mock.Mock(), backend=None)
        for extra, tick, apart in (('', 1800, False), ('', 3600, True),
                                   ('X4LAN_CONFIG.native_gate_world_hash_stride = 180\n'
                                    'X4LAN_CONFIG.native_gate_world_hash_spread = false\n', 180, True)):
            with self.subTest(extra=extra, tick=tick):
                cfg.write_text(base + extra, encoding='utf-8')
                w = netlobby.rejoin_watch(flow, start, None, self.run, self.lines.append, {'players': 2})
                w.relay_line(f'NATIVE_GATE DESYNC tick={tick} slots=2 first={tick} mismatches=1')
                w.relay_line(f'NATIVE_GATE RESYNC tick={tick + 1} mismatches=1')
                w.poll()
                self.assertEqual(w.apart, {'start': tick, 'why': 'census'} if apart else None)

    def test_the_owners_one_step_splits_of_11_dec(self):
        """Rows of the owner's games: one step differed at 23392 (equal at 23393), again at 30561 (equal at 30562): in sync
        both times. A census step that differs (the census joins the digest at that one step only) is a real desync at
        once; three healed splits within 1800 steps too."""
        w = self.watch()
        for tick, count in ((23392, 1), (30561, 2)):
            w.relay_line(f'NATIVE_GATE DESYNC tick={tick} slots=2 first=23392 mismatches={count}')
            w.relay_line(f'NATIVE_GATE RESYNC tick={tick + 1} mismatches={count}')
            w.poll()
            self.clock.now += rejoin.HEAL_S
            w.poll()
            self.assertEqual(self.shown[-1]['text'], f'One step differed at step {tick} and matched again: the game is in sync.')
        self.assertFalse([x for x in self.shown if 'Out of sync' in x['text'] or x['phase'] == 'flagged'], self.shown)
        w.relay_line('NATIVE_GATE DESYNC tick=41400 slots=2 first=23392 mismatches=3')
        w.relay_line('NATIVE_GATE RESYNC tick=41401 mismatches=3')
        w.poll()
        self.assertEqual(self.shown[-1]['phase'], 'flagged')
        self.assertIn('Out of sync since step 41400', self.shown[-1]['text'])
        w = self.watch()
        for n, tick in enumerate((5000, 5600, 6200), 1):
            w.relay_line(f'NATIVE_GATE DESYNC tick={tick} slots=2 first=5000 mismatches={n}')
            w.relay_line(f'NATIVE_GATE RESYNC tick={tick + 1} mismatches={n}')
            w.poll()
            self.clock.now += rejoin.HEAL_S
            w.poll()
        self.assertIn('Out of sync since step 6200', self.shown[-1]['text'])

    def test_without_relay_rows_the_clients_verdict_tells_the_page(self):
        """A game on the master's relay: the host's launcher sees no relay rows, only its client's (SYNCVIEW_OUT, then the
        split rule's SYNCVIEW_SPLIT)."""
        w = self.watch()
        w.client_line(1, '[X4LAN] SYNCVIEW_OUT first=577 compared=585 mismatches=1 diverged=false digests=1:aa,2:aa')
        w.poll()
        self.assertEqual(self.shown[-1]['phase'], 'checking')
        w.client_line(1, '[X4LAN] SYNCVIEW_SPLIT kind=healed start=577 last=577 steps=1')
        w.poll()
        self.assertEqual(self.shown[-1]['text'], 'One step differed at step 577 and matched again: the game is in sync.')
        w.client_line(1, '[X4LAN] SYNCVIEW_SPLIT kind=apart start=9000 last=9060 steps=61 why=stays')
        w.poll()
        self.assertIn('Out of sync since step 9000', self.shown[-1]['text'])

    def test_a_split_told_as_out_of_sync_goes_from_the_page_when_x4_says_it_came_back(self):
        """31 Dec, the owner's round on a server (3,430 to 3,736): the page's 'Out of sync since step 3430' goes away on this
        PC's X4's word (kind=back), with the relay's rows here and without; the relay's own RESYNC row never does it."""
        for relayed in (True, False):
            with self.subTest(relayed=relayed):
                self.shown.clear()
                w = self.watch()
                if relayed:
                    w.relay_line('NATIVE_GATE DESYNC tick=3430 slots=2 first=3430 mismatches=1')
                    w.poll()
                    self.clock.now += rejoin.CHECK_S
                else:
                    w.client_line(1, '[X4LAN] SYNCVIEW_OUT first=3430 compared=3440 mismatches=11 diverged=true digests=1:aa,2:bb')
                    w.client_line(1, '[X4LAN] SYNCVIEW_SPLIT kind=apart start=3430 last=3491 steps=62 why=stays')
                w.poll()
                self.assertEqual(self.shown[-1]['phase'], 'flagged')
                self.assertIn('Out of sync since step 3430', self.shown[-1]['text'])
                if relayed:
                    w.relay_line('NATIVE_GATE RESYNC tick=3737 mismatches=240')
                    w.relay_line('NATIVE_GATE tick=3900 slots=2')
                self.clock.now += 30
                w.poll()
                self.assertEqual(self.shown[-1]['phase'], 'flagged')
                w.client_line(1, '[X4LAN] SYNCVIEW_SPLIT kind=back start=3430 last=3736 steps=240')
                w.poll()
                self.assertEqual((self.shown[-1]['phase'], self.shown[-1]['text']),
                                 ('healed', '240 steps differed from step 3430 and matched again: the game is in sync.'))
                told = len(self.shown)
                w.poll()
                self.assertEqual(len(self.shown), told)
                self.assertEqual(w.text('ending'), rejoin.TEXT['ending_in_sync'])
                # the next one is judged as ever
                if relayed:
                    w.relay_line('NATIVE_GATE DESYNC tick=16001 slots=2 first=3430 mismatches=241')
                    w.poll()
                    self.assertEqual(self.shown[-1]['phase'], 'checking')
                    self.clock.now += rejoin.CHECK_S
                else:
                    w.client_line(1, '[X4LAN] SYNCVIEW_SPLIT kind=apart start=16001 last=16070 steps=70 why=stays')
                w.poll()
                self.assertIn('Out of sync since step 16001', self.shown[-1]['text'])

    def test_ships_that_stay_apart_are_never_told_in_sync(self):
        """The rows of a player's game (25 Dec, 0.29.0.3): two ships apart from step 7127 on. A ship's place joins the digest
        at one step in 64, so the digests were equal for 63 steps between; the page said 'One step differed at step 7127
        and matched again: the game is in sync', and 'Out of sync' 23 s after the first difference only."""
        w = self.watch()
        w.relay_line('NATIVE_GATE DESYNC tick=7127 slots=2 first=7127 mismatches=1')
        w.relay_line('NATIVE_GATE RESYNC tick=7128 mismatches=1')
        for tick in range(7128, 7191, 9):                 # a slow PC: 8 s for one round of 64 steps
            w.relay_line(f'NATIVE_GATE tick={tick} failure=none done=False')
            self.clock.now += 1.2
            w.poll()
            self.assertEqual(self.shown[-1]['text'], 'In sync so far: checking a difference at step 7127.')
        w.relay_line('NATIVE_GATE DESYNC tick=7191 slots=2 first=7127 mismatches=2')
        w.relay_line('NATIVE_GATE RESYNC tick=7192 mismatches=2')
        w.poll()
        self.assertEqual(self.shown[-1]['phase'], 'flagged')
        self.assertIn('Out of sync since step 7127', self.shown[-1]['text'])
        self.assertFalse([x for x in self.shown if 'matched again' in x['text']])

    def test_a_split_heals_after_one_whole_round_of_equal_steps(self):
        w = self.watch()
        w.relay_line('NATIVE_GATE DESYNC tick=577 slots=2 first=577 mismatches=1')
        w.relay_line('NATIVE_GATE RESYNC tick=578 mismatches=1')
        w.relay_line('NATIVE_GATE tick=641 failure=none done=False')
        self.clock.now += 2 * rejoin.CHECK_MAX_S          # a game that waits is checked for longer, not told apart
        w.poll()
        self.assertEqual(self.shown[-1]['text'], 'In sync so far: checking a difference at step 577.')
        w.relay_line('NATIVE_GATE tick=642 failure=none done=False')
        w.poll()
        self.assertEqual(self.shown[-1]['text'], 'One step differed at step 577 and matched again: the game is in sync.')
        # two single steps far apart and no look between them (a held launcher): each is judged on its own
        w = self.watch()
        self.shown.clear()
        for n, tick in enumerate((2000, 2400), 1):
            w.relay_line(f'NATIVE_GATE DESYNC tick={tick} slots=2 first=2000 mismatches={n}')
            w.relay_line(f'NATIVE_GATE RESYNC tick={tick + 1} mismatches={n}')
        w.poll()
        self.assertEqual(self.shown[-1]['text'], 'In sync so far: checking a difference at step 2400.')

    def test_a_split_still_apart_or_flickering_is_told_out_of_sync(self):
        w = self.watch()
        w.relay_line('NATIVE_GATE DESYNC tick=500 slots=2 first=500 mismatches=1')
        w.poll()
        self.clock.now += rejoin.CHECK_S
        w.poll()
        self.assertIn('Out of sync since step 500', self.shown[-1]['text'])
        w = self.watch()
        self.shown.clear()
        tick = 700
        for _ in range(2):                                # equal at single steps only: apart 60 steps after its start
            w.relay_line('NATIVE_GATE DESYNC tick=%d slots=2 first=700 mismatches=1' % tick)
            w.relay_line('NATIVE_GATE RESYNC tick=%d mismatches=1' % (tick + 1))
            w.poll()
            self.assertIn('checking', self.shown[-1]['text'])
            self.clock.now += 1.0
            tick += 30
        w.relay_line('NATIVE_GATE DESYNC tick=%d slots=2 first=700 mismatches=1' % tick)
        w.relay_line('NATIVE_GATE RESYNC tick=%d mismatches=1' % (tick + 1))
        w.poll()
        self.assertIn('Out of sync since step 700', self.shown[-1]['text'])

class ByItselfTests(unittest.TestCase):
    """A game that stays out of sync for five minutes is resynced by itself (the owner, 1 Jan 2027)."""
    ENV = {}
    setUp, tearDown = HostWatchTests.setUp, HostWatchTests.tearDown

    def watch(self, own_relay=True, by_itself=True, role='host', **more):
        if not hasattr(self, 'patched'):
            self.patched = mock.patch.object(rejoin, 'UNASKED', [])
            self.patched.start()
            self.addCleanup(self.patched.stop)
        return rejoin.Watch(role, self.run, self.clock() - 600, self.lines.append, tell=lambda word: self.words.append(word) or True,
                            where=lambda: rejoin.where_word('', 47861, ['192.0.2.21']), show=self.shown.append,
                            own_relay=own_relay, clock=self.clock, by_itself=by_itself, **more)

    def parts(self, w, first=4300):
        """The game goes out of sync for good."""
        w.client_line(1, f'[X4LAN] SYNCVIEW_OUT first={first} compared={first + 10} mismatches=3 diverged=true')
        if w.own_relay:
            w.relay_line(f'NATIVE_GATE DESYNC tick={first + 1} slot=2 first={first} digests=1:aa,2:bb mismatches=1')
        else:
            w.client_line(1, f'[X4LAN] SYNCVIEW_SPLIT kind=apart start={first} last={first + 60} steps=61 why=stays')

    def after(self, w, seconds, each=None):
        """The seconds from now until the relay hears of a save, or None."""
        start = self.clock.now
        while self.clock.now - start <= seconds:
            w.poll()
            if '1' in self.words:
                return self.clock.now - start
            self.clock.now += 2
            if each:
                each(self.clock.now - start)
        return None

    def steps(self, w, first=4400, rate=30, unlike=True):
        """What the server and this PC's own X4 say while the game goes on."""
        answer = [{'tick': 4300, 'mismatches': 60}]

        def each(seconds):
            w.client_line(1, f'[X4LAN] NATIVE_GATE RNG tick={int(first + rate * seconds)} state=0')
            if seconds % 30 == 0:
                answer[0] = {'tick': 4300, 'mismatches': answer[0]['mismatches'] + (600 if unlike else 0)}
            w.server_desync(answer[0])                                      # the newest answer, read again at every look
        return each

    def test_after_five_minutes_as_by_the_button(self):
        for own_relay in (True, False):
            with self.subTest(own_relay=own_relay):
                self.words.clear()
                self.shown.clear()
                rejoin.HISTORY[:] = [self.clock() - 30]                     # (the old loop guard is not asked: this has its own)
                w = self.watch(own_relay)
                self.parts(w)
                self.assertEqual(self.after(w, 900, None if own_relay else self.steps(w)), rejoin.BY_ITSELF_S)
                self.assertEqual((w.phase, w.manual, self.shown[-1]['phase'], self.shown[-1]['running']), ('saving', True, 'saving', True))
                self.assertGreater(self.shown[-1]['save_again'], 0)         # X4 is asked for the save: nobody pressed there
                self.assertIn('the Resync starts by itself (1 of 3 within 30 minutes)', ' '.join(self.lines))
                self.assertNotIn('the host pressed Resync', ' '.join(self.lines))
                w.client_line(1, '[X4LAN] NATIVE_GATE RESYNC_PRESSED slot=1 insync=false at=14321 again=1')
                desync_save(self.run, tick=14321)
                w.poll()
                self.assertEqual(self.words, ['1', '2:-:baf5:c0000215'])
                rejoin.UNASKED[:] = []

    def test_the_page_says_so(self):
        w = self.watch()
        self.parts(w)
        self.after(w, 10)
        told = self.shown[-1]
        self.assertEqual((told['phase'], told['by_itself']), ('flagged', 5))
        self.assertIn('differ and are being compared. Some differences put themselves right within half a minute. The game resyncs by '
                      'itself after 5 minutes, or now when you press Resync. The game is then saved', told['text'])
        self.assertNotIn('will not come back', told['text'])
        said = ' '.join(self.lines)
        self.assertIn('the host can press Resync; out of sync for 5 minutes it resyncs by itself', said)
        self.assertNotIn('no automatic restart', said)
        self.assertNotRegex(said, r'about \d minutes')                      # nobody measured one that holds for every world

    def test_the_hard_word_comes_only_after_a_minute(self):
        """1 Jan 2027, the owner's game: 'will not come back together' for 13 s, then the games were equal again."""
        for own_relay in (True, False):
            with self.subTest(own_relay=own_relay):
                self.shown.clear()
                w = self.watch(own_relay)
                self.parts(w)
                began, says = self.clock.now, self.steps(w)
                each = None if own_relay else lambda _seconds: says(self.clock.now - began)
                self.after(w, rejoin.SURE_S - 10, each)
                self.assertFalse([told for told in self.shown if 'will not come back' in told['text']])
                self.after(w, 30, each)
                self.assertIn('differ and will not come back together. The game resyncs by itself after 5 minutes', self.shown[-1]['text'])
                self.assertEqual((self.shown[-1]['phase'], self.shown[-1]['by_itself']), ('flagged', 5))
                told = len(self.shown)
                self.after(w, 30, each)
                self.assertEqual(len(self.shown), told)                 # said once

    def test_the_fourth_split_within_half_an_hour_is_told_at_once(self):
        for gap in (60, 700):
            with self.subTest(gap=gap):
                w = self.watch(own_relay=False)
                for n in range(4):
                    start = 4300 + 10000 * n
                    self.shown.clear()
                    self.parts(w, start)
                    w.poll()
                    self.assertEqual('will not come back together' in self.shown[-1]['text'], n == 3 and gap == 60)
                    w.client_line(1, f'[X4LAN] SYNCVIEW_SPLIT kind=back start={start} last={start + 90} steps=91')
                    w.poll()
                    self.assertEqual((self.shown[-1]['phase'], w.unlike_at), ('healed', None))
                    self.clock.now += gap

    def test_an_unlike_world_is_told_at_once(self):
        w = self.watch()
        w.census_stride = 1800
        w.relay_line('NATIVE_GATE DESYNC tick=3600 slots=2 first=3600 mismatches=1')
        w.poll()
        self.assertIn('will not come back together', self.shown[-1]['text'])

    def test_the_log_says_what_the_page_says(self):
        for stays, words in ((True, 'X4 stays open and loads the game again by itself'), (False, 'X4 closes and comes back by itself')):
            with self.subTest(stays):
                w = self.watch()
                w.inplace = stays
                self.lines.clear()
                self.parts(w)
                self.after(w, 10)
                self.assertIn(words, self.shown[-1]['text'])
                self.assertIn('told the page: ' + self.shown[-1]['text'], ' '.join(self.lines))

    def test_the_button_works_before(self):
        w = self.watch()
        self.parts(w)
        self.after(w, 100)
        w.request(True)
        w.poll()
        self.assertEqual((self.words, rejoin.UNASKED), (['1'], []))         # and is not one of the three

    def test_in_sync_again_clears_the_clock(self):
        w = self.watch()
        self.parts(w)
        self.assertIsNone(self.after(w, 200))
        w.relay_line('NATIVE_GATE RESYNC tick=9000 mismatches=300')
        w.relay_line('NATIVE_GATE RELAY_STEP step=9020') if rejoin.RELAY_STEP.match('NATIVE_GATE RELAY_STEP step=9020') else setattr(w, 'relay_step', 9020)
        self.after(w, 4)
        w.relay_step = 9000 + rejoin.HEAL_STEPS
        self.after(w, 4)
        self.assertIsNotNone(w.unlike_at)                                   # a round of the ships' places, and no census step yet
        w.relay_step = 9000 + rejoin.HEAL_STEPS + rejoin.CENSUS_STRIDE
        self.assertIsNone(self.after(w, 900))
        w.relay_line('NATIVE_GATE DESYNC tick=40000 slot=2 first=4300 mismatches=301')
        self.assertEqual(self.after(w, 900), rejoin.BY_ITSELF_S)            # a new split has five minutes of its own

    def test_x4s_word_that_all_is_equal_again_clears_the_clock(self):
        for own_relay in (True, False):
            with self.subTest(own_relay=own_relay):
                w = self.watch(own_relay)
                self.parts(w)
                self.assertIsNone(self.after(w, 200))
                w.client_line(1, '[X4LAN] SYNCVIEW_SPLIT kind=back start=4300 last=4390 steps=91')
                self.assertIsNone(w.unlike_at)
                self.assertIsNone(self.after(w, 900))

    def test_equal_at_single_steps_only_is_no_break(self):
        w = self.watch()
        self.parts(w)
        self.assertIsNone(self.after(w, 200))
        w.relay_line('NATIVE_GATE RESYNC tick=9000 mismatches=300')
        w.relay_line('NATIVE_GATE DESYNC tick=9040 slot=2 first=4300 mismatches=301')
        self.assertEqual(self.after(w, 900), rejoin.BY_ITSELF_S - 202)     # (after() moved the clock 2 s further than it looked)

    def test_an_unlike_world_shows_at_its_census_steps_alone(self):
        """Every step between two of them is equal: no break."""
        stride = rejoin.CENSUS_STRIDE
        w = self.watch()
        w.relay_line(f'NATIVE_GATE DESYNC tick={stride} slot=2 first={stride} mismatches=1')
        w.relay_line(f'NATIVE_GATE RESYNC tick={stride + 1} mismatches=1')
        said = [1]

        def relay(seconds):
            w.relay_step = stride + int(30 * seconds)
            if w.relay_step // stride > said[0]:
                said[0] += 1
                w.relay_line(f'NATIVE_GATE DESYNC tick={said[0] * stride} slot=2 first={stride} mismatches={said[0]}')
                w.relay_line(f'NATIVE_GATE RESYNC tick={said[0] * stride + 1} mismatches={said[0]}')
        self.assertEqual(self.after(w, 900, relay), rejoin.BY_ITSELF_S)

        self.words.clear()
        w = self.watch(own_relay=False)
        w.client_line(1, f'[X4LAN] SYNCVIEW_OUT first={stride} compared={stride + 10} mismatches=1 diverged=false')
        w.client_line(1, f'[X4LAN] SYNCVIEW_SPLIT kind=apart start={stride} last={stride} steps=1 why=census')
        answer = [{'tick': stride, 'mismatches': 1}]

        def server(seconds):
            w.client_line(1, f'[X4LAN] NATIVE_GATE RNG tick={stride + int(30 * seconds)} state=0')
            if seconds % 30 == 0:
                answer[0] = {'tick': stride, 'mismatches': 1 + int(30 * seconds) // stride}
            w.server_desync(answer[0])
        self.assertEqual(self.after(w, 900, server), rejoin.BY_ITSELF_S)

    def test_a_short_split_of_a_slow_game_is_no_reason(self):
        """Ten steps a second and a census step every 3,600: six minutes until the world is known to be equal."""
        for own_relay in (True, False):
            with self.subTest(own_relay=own_relay):
                self.words.clear()
                w = self.watch(own_relay, census_stride=3600)
                w.client_line(1, '[X4LAN] NATIVE_GATE RNG tick=4300 state=0')
                self.parts(w)
                answer = [{'tick': 4300, 'mismatches': 306}]

                def each(seconds, w=w, answer=answer):
                    w.client_line(1, f'[X4LAN] NATIVE_GATE RNG tick={4300 + int(10 * seconds)} state=0')
                    if own_relay:
                        if seconds == 30:
                            w.relay_line('NATIVE_GATE RESYNC tick=4606 mismatches=306')
                        w.relay_step = 4300 + int(10 * seconds)
                    elif seconds % 30 == 0:
                        answer[0] = dict(answer[0])
                        w.server_desync(answer[0])
                self.assertIsNone(self.after(w, 330, each))
                self.assertIsNotNone(w.unlike_at)
                if own_relay:                                               # an unlike step more, late: the whole time counts
                    w.relay_line('NATIVE_GATE DESYNC tick=7600 slot=2 first=4300 mismatches=307')
                else:
                    w.server_desync({'tick': 4300, 'mismatches': 307})
                self.assertEqual(self.after(w, 900), 0)

    def test_over_the_servers_relay_its_count_tells(self):
        """This PC's X4 calls a split real once and for good. 31 Dec: a mark was unlike for 306 steps, and all was equal for the
        rest of the round."""
        w = self.watch(own_relay=False)
        self.parts(w)
        self.assertIsNone(self.after(w, 1800, self.steps(w, unlike=False)))
        self.assertIsNone(w.unlike_at)
        self.assertEqual(self.after(w, 900, self.steps(w, first=60000)), 30 + rejoin.BY_ITSELF_S)   # it parts again: known by the next answer

        self.words.clear()
        rejoin.UNASKED[:] = []
        w = self.watch(own_relay=False)                                     # a game that stands still is not in sync for that
        w.client_line(1, '[X4LAN] NATIVE_GATE RNG tick=4400 state=0')
        self.parts(w)
        w.server_desync({'tick': 4300, 'mismatches': 60})
        self.assertEqual(self.after(w, 900, self.steps(w, rate=0, unlike=False)), rejoin.BY_ITSELF_S)

        self.words.clear()
        w = self.watch(own_relay=False)
        self.parts(w)
        w.client_line(1, '[X4LAN] SYNCVIEW_SPLIT kind=healed start=4300 last=4302 steps=3')
        self.assertIsNone(self.after(w, 900))

    def test_three_in_half_an_hour(self):
        now = self.clock()
        w = self.watch()
        rejoin.UNASKED[:] = [now - 1700, now - 900, now - 400]
        self.parts(w)
        self.assertEqual(self.after(w, 900), rejoin.BY_ITSELF_S)            # the first of them is older than half an hour by then
        self.words.clear()
        w = self.watch()
        rejoin.UNASKED[:] = [self.clock() - 300, self.clock() - 200, self.clock() - 100]
        self.parts(w)
        self.assertIsNone(self.after(w, 1400))
        self.assertEqual(len([line for line in self.lines if 'no Resync by itself, there were 3 within 30 minutes' in line]), 1)
        self.assertIn('It was resynced 3 times within 30 minutes, so nothing happens by itself for a while: press Resync', self.shown[-1]['text'])
        self.assertNotIn('by_itself', self.shown[-1])
        w.request(True)                                                     # the button has no limit
        w.poll()
        self.assertEqual(self.words, ['1'])

    def test_it_waits_for_what_is_under_way(self):
        w = self.watch()
        self.parts(w)
        w.relay_line('NATIVE_GATE JOIN slot=3 queued save_tick=620')
        self.assertIsNone(self.after(w, 400))
        w.relay_line('NATIVE_GATE JOIN slot=3 joined tick=900 catch_up_s=9.0')
        self.assertEqual(self.after(w, 900), 0)
        for field, value in (('stopped', 'stop'), ('left_game', True), ('relay_over', True), ('restarting', True), ('ended', True),
                             ('off', 'dropin'), ('mod_mismatch', 'the mods differ')):
            with self.subTest(field):
                self.words.clear()
                w = self.watch()
                self.parts(w)
                w.poll()
                setattr(w, field, value)
                self.assertFalse(w.by_itself_due(self.clock() + 1000))

    def test_cancelled_or_not_saved_the_five_minutes_begin_anew(self):
        w = self.watch()
        self.parts(w)
        self.after(w, 900)
        w.request(False)                                                    # the host's Cancel
        w.poll()
        self.assertEqual((w.phase, self.words), ('cancelled', ['1', '0']))
        self.words.clear()
        self.assertEqual(self.after(w, 900), rejoin.BY_ITSELF_S)
        self.words.clear()
        while w.phase == 'saving':                                          # X4 never answers
            self.clock.now += 5
            w.poll()
        self.assertEqual(w.phase, 'failed')
        self.words.clear()
        self.assertEqual(self.after(w, 900), rejoin.BY_ITSELF_S)

    def test_the_switch_and_whose_it_is(self):
        self.assertTrue(rejoin.by_itself_on({}))
        self.assertFalse(rejoin.by_itself_on({'X4MP_RESYNC_BY_ITSELF': '0'}))
        for w in (self.watch(by_itself=False), self.watch(role='join')):
            self.parts(w)
            self.assertIsNone(self.after(w, 3600))
        w = self.watch(by_itself=False)
        self.parts(w)
        self.after(w, 10)
        self.assertIn('Nothing restarts by itself: press Resync when you are ready', self.shown[-1]['text'])
        text = Path(rejoin.__file__).with_name('netlobby.py').read_text(encoding='utf-8')
        self.assertIn('by_itself=rejoin.by_itself_on()', text)              # every game of the lobby: a player's and a server's

    def test_the_hosts_own_x4_knows_the_switch(self):
        from lockstep.launcher import lobby
        text = Path(lobby.__file__).read_text(encoding='utf-8')
        self.assertIn("""    if slot == (host_slot or 1) and not rejoin.by_itself_on():
        name += 'X4LAN_CONFIG.native_gate_resync_by_itself = false\\n'""", text)
        probe = (Path(__file__).resolve().parents[1] / 'tools/dev/native_gate_probe.lua').read_text(encoding='utf-8')
        self.assertEqual(f'mp_menu.BY_ITSELF_MIN={int(rejoin.BY_ITSELF_S / 60)}\n' in probe, True)


class JoinWatchTests(unittest.TestCase):
    def test_a_joiners_end_says_x4_stays_open_in_place(self):
        # live-30 R2c (12 Dec): a kept joiner's log said 'X4 closes' at the end of round 2 though its X4 stayed open
        for inplace, said in ((True, 'X4 stays open: this PC joins the continued game by itself'),
                              (False, 'X4 closes, then this PC joins the continued game by itself')):
            clock, lines, shown = Clock(), [], []
            with tempfile.TemporaryDirectory() as tmp:
                w = rejoin.Watch('join', tmp, clock() - 600, lines.append, show=shown.append, clock=clock)
                w.inplace = inplace
                w.client_line(2, '[X4LAN] NATIVE_GATE RESYNC_WORD slot=2 word=1 at=4301')
                where = rejoin.where_word('ABCDEFGH', 47861, ['192.0.2.21'])[2:]
                w.client_line(2, f'[X4LAN] NATIVE_GATE RESYNC_END_SEEN slot=2 where={where} at=4400')
                w.poll()
            self.assertTrue(any(said in line for line in lines), lines)
            texts = ' '.join(str(state.get('text')) for state in shown)
            self.assertEqual('X4 closes' in texts, not inplace, texts)

    LOST = ('[X4LAN] NATIVE_GATE SESSION_ENDED slot=p2 cause=stop reason=8 tick=2123 '
            'text=The connection to the other players was lost.')

    REFUSED = ('[X4LAN] NATIVE_GATE SESSION_ENDED slot=p2 cause=stop reason=1 tick=2840 '
               'text=The relay stopped the session.')

    def lost_watch(self, tmp, answers, ticks=(2123,), late=False, end=None):
        """A joiner whose game is gone while its X4 loads, and the looks the server answers one after the other."""
        clock, lines, asked = Clock(), [], []
        self.page = []

        def look():
            asked.append(clock())
            answer = answers.pop(0) if answers else False
            if isinstance(answer, Exception):
                raise answer
            return answer
        w = rejoin.Watch('join', tmp, clock() - 600, lines.append, clock=clock, look=look, share=self.page.append)
        w.late = late
        for tick in ticks:
            w.client_line(2, f'[X4LAN] NATIVE_GATE BREAKUP_RNG tick={tick} installed=0 keyed=0')
        w.client_line(2, end or self.LOST)

        def pass_s(seconds):
            for _ in range(seconds):
                clock.now += 1
                w.poll()
                if w.looking is not None:
                    w.looking.join(5)
            w.poll()
        return w, pass_s, lines, asked

    def test_a_joiner_still_loading_joins_the_game_its_host_continued(self):
        # 25 Dec, a test game: the host's Resync 60 s into a late join; the joiner sat on the ended page
        with tempfile.TemporaryDirectory() as tmp:
            w, pass_s, lines, asked = self.lost_watch(tmp, [False, OSError('no answer'), False, True])
            pass_s(11)
            self.assertFalse(w.ended or w.over() or w.busy(), lines)     # the ended page stays, the player may leave
            pass_s(10)
            self.assertTrue(w.over(), lines)
            self.assertEqual(len(asked), 4)                              # every LOOK_EVERY_S, none after the answer
            again = rejoin.next_round({'rejoin': w.result()}, {'role': 'join', 'mode': 'relay', 'code': 'ABCDEFGH'})
        self.assertEqual(again, 'JOINCODE|ABCDEFGH')

    def test_a_host_who_left_is_looked_for_no_longer_than_that(self):
        with tempfile.TemporaryDirectory() as tmp:
            w, pass_s, lines, asked = self.lost_watch(tmp, [])
            pass_s(rejoin.LOOK_S + 60)
        self.assertFalse(w.ended or w.over(), lines)
        self.assertLessEqual(len(asked), rejoin.LOOK_S // rejoin.LOOK_EVERY_S + 1)
        self.assertIn('no continued game', lines[-1])
        said = [rejoin.TEXT['look'].format(minutes=4), rejoin.TEXT['look_over']]
        self.assertEqual(self.page, [{'phase': 'restarting', 'text': text} for text in said])

    def test_the_server_says_that_the_game_has_ended_while_x4_still_loads_it(self):
        # 25 Dec, a test game: the files were here, the host's Resync ended the game, X4 found out five minutes later
        for after in ('continued', 'plays', 'left'):
            with self.subTest(after=after), tempfile.TemporaryDirectory() as tmp:
                clock, lines, page, asked = Clock(), [], [], []
                over, answers = [False, False, True], [False, True] if after == 'continued' else []

                def gone():
                    asked.append(clock())
                    return over.pop(0) if len(over) > 1 else over[0]
                w = rejoin.Watch('join', tmp, clock() - 600, lines.append, clock=clock, share=page.append,
                                 look=lambda: bool(answers and answers.pop(0)))
                w.gone = gone

                def pass_s(seconds):
                    for _ in range(seconds):
                        clock.now += 1
                        w.poll()
                        if w.looking is not None:
                            w.looking.join(5)
                w.client_line(2, '[X4LAN] NATIVE_GATE BREAKUP_RNG tick=2123 installed=0 keyed=0')   # the join's own step
                pass_s(4)
                self.assertFalse(w.lost_at or page or w.over(), lines)
                pass_s(2)
                self.assertEqual(page, [{'phase': 'restarting', 'text': rejoin.TEXT['look'].format(minutes=4)}])
                self.assertEqual(len(asked), 3)   # every GONE_EVERY_S, and never again
                if after == 'continued':
                    pass_s(2 * rejoin.LOOK_EVERY_S)
                    self.assertTrue(w.over(), lines)
                elif after == 'plays':            # a server that was wrong: the player stays in the game
                    w.client_line(2, '[X4LAN] NATIVE_GATE BREAKUP_RNG tick=2124 installed=0 keyed=0')
                    pass_s(rejoin.LOOK_S)
                    self.assertFalse(w.over() or w.lost_at, lines)
                    self.assertEqual(page[-1], {'phase': 'play'})
                else:                             # X4's own rows come later: looked for once more, from there
                    pass_s(rejoin.LOOK_S + 10)
                    self.assertIn('no continued game', lines[-1])
                    w.client_line(2, self.LOST)
                    w.client_line(2, '[X4LAN] NATIVE_GATE BREAKUP_RNG tick=2124 installed=0 keyed=0')   # a late row
                    pass_s(1)
                    answers.append(True)
                    pass_s(2 * rejoin.LOOK_EVERY_S)
                    self.assertTrue(w.over(), lines)
                self.assertEqual(len(asked), 3)

    def test_the_server_says_that_the_game_has_ended_while_x4_still_catches_up(self):
        # 27 Dec, a test game: the server's power line was cut while its player caught up; X4 made its steps and stood 6 minutes
        for after in ('continued', 'plays'):
            with self.subTest(after=after), tempfile.TemporaryDirectory() as tmp:
                clock, lines, page, over = Clock(), [], [], [False]
                answers = [False, True] if after == 'continued' else []
                w = rejoin.Watch('join', tmp, clock() - 600, lines.append, clock=clock, share=page.append,
                                 look=lambda: bool(answers and answers.pop(0)))
                w.gone, w.late = (lambda: over[0]), True

                def pass_s(seconds, step=None):
                    for n in range(seconds):
                        clock.now += 1
                        if step:
                            w.client_line(2, f'[X4LAN] NATIVE_GATE BREAKUP_RNG tick={step + n} installed=0 keyed=0')
                        w.poll()
                        if w.looking is not None:
                            w.looking.join(5)
                pass_s(60, step=2123)                                       # its steps end no question
                self.assertFalse(w.lost_at or page or w.over(), lines)
                over[0] = True
                pass_s(3, step=2183)                                        # and take nothing back
                self.assertEqual(page, [{'phase': 'restarting', 'text': rejoin.TEXT['look'].format(minutes=4)}])
                if after == 'continued':
                    pass_s(2 * rejoin.LOOK_EVERY_S, step=2186)
                    self.assertTrue(w.over(), lines)
                else:                                                       # a server that was wrong: it is handed over
                    w.client_line(2, '[X4LAN] NATIVE_GATE JOIN_HANDOVER tick=7302 k=2 at=7310')
                    pass_s(rejoin.LOOK_S)
                    self.assertFalse(w.over() or w.lost_at, lines)
                    self.assertEqual(page[-1], {'phase': 'play'})

    def test_a_game_that_stands_is_looked_for_under_its_code(self):
        # 27 Dec, a test game: launcher and X4 of the host were killed, he went on 46 s later; the lobby server's old game never
        # said 'ended', for its relay lived on with the player in it, who stood at step 4703
        for late in (True, False):
            with self.subTest(late=late), tempfile.TemporaryDirectory() as tmp:
                clock, lines, asked, moved = Clock(), [], [], [False]
                w = rejoin.Watch('join', tmp, clock() - 600, lines.append, clock=clock, share=lambda value: None,
                                 look=lambda: (asked.append(clock()), moved[0])[1])
                w.gone, w.late = (lambda: False), late

                def pass_s(seconds, step=None):
                    for n in range(seconds):
                        clock.now += 1
                        if step:
                            w.client_line(2, f'[X4LAN] NATIVE_GATE BREAKUP_RNG tick={step + n} installed=0 keyed=0')
                        w.poll()
                        if w.looking is not None:
                            w.looking.join(5)
                pass_s(60, step=4643)
                self.assertEqual(asked, [])                     # a game that goes on asks nothing
                pass_s(rejoin.STANDS_S + 4 * rejoin.LOOK_LATER_S)
                self.assertFalse(w.ended, lines)                # a long pause: the code still names this game
                self.assertLessEqual(len(asked), 5)
                pass_s(5, step=4703)
                moved[0] = True
                pass_s(rejoin.STANDS_S - 2)
                self.assertFalse(w.ended, lines)
                pass_s(4)
                self.assertTrue(w.over(), lines)
                self.assertIn('its host has continued it', ' '.join(lines))

    def test_an_answer_that_comes_when_the_game_goes_on_again_changes_nothing(self):
        with tempfile.TemporaryDirectory() as tmp:
            clock = Clock()
            w = rejoin.Watch('join', tmp, clock() - 600, lambda line: None, clock=clock, look=lambda: True)
            w.client_line(2, '[X4LAN] NATIVE_GATE BREAKUP_RNG tick=4703 installed=0 keyed=0')
            clock.now += rejoin.STANDS_S
            w.poll()
            w.looking.join(5)
            w.client_line(2, '[X4LAN] NATIVE_GATE BREAKUP_RNG tick=4704 installed=0 keyed=0')
            for _ in range(rejoin.STANDS_S - 1):
                clock.now += 1
                w.poll()
            self.assertFalse(w.ended or w.over())

    def test_a_player_handed_over_asks_the_server_no_more(self):
        with tempfile.TemporaryDirectory() as tmp:
            clock, asked = Clock(), []
            w = rejoin.Watch('join', tmp, clock() - 600, lambda line: None, clock=clock, look=lambda: False)
            w.gone, w.late = (lambda: asked.append(1)), True
            w.client_line(2, '[X4LAN] NATIVE_GATE JOIN_HANDOVER tick=7302 k=2 at=7310')
            for _ in range(20):
                clock.now += 1
                w.poll()
        self.assertEqual(asked, [])
        self.assertIsNone(w.lost_at)

    def test_a_player_who_leaves_the_ended_page_is_joined_to_nothing(self):
        for way in ('page', 'quit'):
            with tempfile.TemporaryDirectory() as tmp:
                w, pass_s, lines, asked = self.lost_watch(tmp, [False, True])
                pass_s(3)
                w.client_line(2, f'[X4LAN] NATIVE_GATE SESSION_LEAVE slot=2 to={way}')
                pass_s(20)
            self.assertFalse(w.ended or w.over() or len(asked) > 1, lines)

    ENDED = '[X4LAN] NATIVE_GATE SESSION_ENDED slot=p2 cause={} tick=18869 text=The connection was lost.'

    def test_a_player_who_lost_the_running_game_comes_back_with_the_hosts_resync(self):
        # 25 Dec, two players' games (3c9618, 619c9e): the relay silent for player 2, who then played on alone. The page keeps
        # its own words (the save), the way back beside them; the host's Resync may come many minutes later.
        for end, late, text in (('stop reason=7', False, 'look_gone'), ('stop reason=8', False, 'look_gone'),
                                ('stop reason=193', False, 'look_gone'), ('lost reason=0', False, 'look_gone'),
                                ('host_left reason=0', False, 'look_left')):
            for pressed in (True, False):
                with self.subTest(end=end, pressed=pressed), tempfile.TemporaryDirectory() as tmp:
                    looks = rejoin.LOOK_S // rejoin.LOOK_EVERY_S + 20   # past LOOK_S they come every LOOK_LATER_S
                    w, pass_s, lines, asked = self.lost_watch(tmp, [False] * looks + [True] * pressed, ticks=(2123, 2160), late=late,
                                                              end=self.ENDED.format(end))
                    pass_s(rejoin.LOOK_GONE_S + 20)
                self.assertIs(w.over(), pressed, lines)
                self.assertLess(len(asked), 48 + (rejoin.LOOK_GONE_S - rejoin.LOOK_S) // rejoin.LOOK_LATER_S + 3)
                said = [rejoin.TEXT[text].format(minutes=20)] + [rejoin.TEXT[text + '_over'].format(minutes=20)] * (not pressed)
                self.assertEqual(self.page, [{'phase': 'play', 'wait': line} for line in said])
        for back in (True, False):   # x4ls server --stop: no round follows by itself, but a server that is back soon is found
            with self.subTest(back=back), tempfile.TemporaryDirectory() as tmp:
                word = rejoin.marked_word(rejoin.where_word('ABCDEFGH', 47000, ['192.0.2.10']), rejoin.STOPPED_MARK)
                self.assertRegex(word, r'^2:[0-9a-f]+:b798:c000020a,1$')
                w, pass_s, lines, asked = self.lost_watch(tmp, [False] * 5 + [True] * back, ticks=(2123, 2160),
                                                          end=f'[X4LAN] RESYNC_END_SEEN slot=2 where={word[2:]} at=18869')
                w.client_line(2, self.ENDED.format('server_stop reason=0'))
                pass_s(20)
                self.assertFalse(w.over(), lines)
                pass_s(rejoin.LOOK_GONE_S if not back else 20)
            self.assertIs(w.over(), back, lines)
            self.assertEqual(self.page[0], {'phase': 'play', 'wait': rejoin.TEXT['look_left'].format(minutes=20)})
        for end in ('left reason=1', 'over reason=1', 'error reason=0', 'stop reason=155', 'stop reason=161'):
            with self.subTest(end=end), tempfile.TemporaryDirectory() as tmp:   # theirs to leave, or a fault: nothing to wait for
                w, pass_s, lines, asked = self.lost_watch(tmp, [True], ticks=(2123, 2160), end=self.ENDED.format(end))
                pass_s(30)
            self.assertFalse(w.ended or asked or self.page, lines)

    def test_the_host_waits_at_its_resync_for_a_player_whose_line_went(self):
        drop = 'NATIVE_GATE DROP slot={} tick=18870 waited_ms=30004 total=1 why={} at=2026-12-25T12:00:00.000Z'
        for line, own, waited in ((drop.format(2, 'silent'), True, True), (drop.format(2, 'busy'), True, True),
                                  (drop.format(2, 'left'), True, True),
                                  (drop.format(2, 'x').replace(' why=x', ''), True, True),   # their X4 crashed, or Leave
                                  ('[X4LAN] NATIVE_GATE PLAYER_LOST slot=2 why=dropped', False, True),
                                  ('[X4LAN] NATIVE_GATE JOIN_DROPPED tick=18870 k=2 mask=02', False, False)):
            with self.subTest(line=line), tempfile.TemporaryDirectory() as tmp:
                clock, lines = Clock(), []
                w = rejoin.Watch('host', tmp, clock() - 600, lines.append, clock=clock, own_relay=own)
                w.relay_line(line) if own else w.client_line(1, line)
                self.assertEqual(w.came_now(), [2] if waited else [], lines)
                clock.now += rejoin.LOOK_GONE_S + 1   # its launcher has stopped looking
                self.assertEqual(w.came_now(), [])

    def test_the_resyncs_lobby_waits_for_who_left_but_not_for_who_was_removed(self):
        # A game of two on the host's own relay: player 2's X4 crashes, the host presses Resync. The lobby of the continued game
        # took player 2 for gone for good and started at once ('everyone of the ended round is back').
        drop = 'NATIVE_GATE DROP slot={} tick=900 waited_ms=0 total=1 at=2026-12-25T12:00:00.000Z'
        kick = 'NATIVE_GATE KICK slot={} tick=900 at=2026-12-25T12:00:00.000Z'
        for name, rows, came, parked in (('their X4 crashed', [drop.format(2)], [2], []),
                                         ('removed by the host', [kick.format(2), drop.format(2)], [], [2]),
                                         ('three: one crashed, one removed', [drop.format(3), kick.format(2), drop.format(2)], [3], [2]),
                                         ('removed, let in again, crashed', [kick.format(2), drop.format(2), 'NATIVE_GATE JOIN slot=2 joined',
                                                                             drop.format(2)], [2], [])):
            with self.subTest(name), tempfile.TemporaryDirectory() as tmp:
                clock, lines = Clock(), []
                w = rejoin.Watch('host', tmp, clock() - 600, lines.append, clock=clock, own_relay=True)
                for row in rows:
                    w.relay_line(row)
                clock.now += 60
                info = rejoin.next_info({'rejoin': w.result()}, {'slot': 1}, lines.append)
                self.assertEqual((info.get('came') or [], info.get('parked') or []), (came, parked), lines)

    def test_a_late_joiner_who_catches_up_goes_along_with_the_resync(self):
        # 25 Dec, a test game: the host's save at step 7670, the joiner at 5844: its X4 lost the relay without a word of the
        # Resync, and it stayed on the ended page while the host played alone
        with tempfile.TemporaryDirectory() as tmp:
            w, pass_s, lines, asked = self.lost_watch(tmp, [False, True], ticks=(4224, 4284, 5840), late=True)
            pass_s(1)
            self.assertFalse(w.ended or w.over() or w.busy(), lines)
            pass_s(2 * rejoin.LOOK_EVERY_S)
            self.assertTrue(w.over(), lines)
            again = rejoin.next_round({'rejoin': w.result()}, {'role': 'join', 'mode': 'relay', 'code': 'ABCDEFGH'})
        self.assertEqual(again, 'JOINCODE|ABCDEFGH')
        self.assertEqual(self.page, [{'phase': 'restarting', 'text': rejoin.TEXT['look_on'].format(minutes=4)}])

    def test_a_late_joiner_whose_join_the_relay_ended_goes_along_with_the_resync(self):
        # 25 Dec, a test game: out of sync at the join's second step; the server says 'the host can press Resync', the
        # host did so minutes later, and the joiner had gone
        for pressed in (True, False):
            with self.subTest(pressed=pressed), tempfile.TemporaryDirectory() as tmp:
                answers = [False] * (rejoin.LOOK_S // rejoin.LOOK_EVERY_S + 10) + [True] * pressed   # later than LOOK_S
                w, pass_s, lines, asked = self.lost_watch(tmp, answers, ticks=(2838, 2840), late=True, end=self.REFUSED)
                pass_s(rejoin.LOOK_APART_S + 20)
            self.assertIs(w.over(), pressed, lines)
            texts = [rejoin.TEXT['look_apart'].format(minutes=10)] + [rejoin.TEXT['look_apart_over']] * (not pressed)
            self.assertEqual(self.page, [{'phase': 'restarting', 'text': text} for text in texts])
        with tempfile.TemporaryDirectory() as tmp:   # who was there at the start: the relay's stop is everybody's
            w, pass_s, lines, asked = self.lost_watch(tmp, [True], ticks=(2838, 2840), end=self.REFUSED)
            pass_s(30)
        self.assertFalse(w.ended or asked or self.page, lines)
        for at, looked in ((2841, True), (2840, False)):   # the same for one whose join was finished before that step
            with self.subTest(at=at), tempfile.TemporaryDirectory() as tmp:
                w, pass_s, lines, asked = self.lost_watch(
                    tmp, [False] * 9, ticks=(2838, 2839), late=True,
                    end=f'[X4LAN] NATIVE_GATE JOIN_HANDOVER tick=2839 k=2 at={at}')
                w.client_line(2, self.REFUSED)
                pass_s(30)
            self.assertEqual(bool(asked), looked, lines)

    def test_a_late_joiner_whose_own_x4_ended_the_join_goes_along_with_the_resync(self):
        # 25 Dec, a test game: the host's Resync sent player 2 back into the kept game, their X4 refused the join before its
        # first step (reason 91), and their launcher left; the full resync that followed found nobody
        ended = '[X4LAN] NATIVE_GATE SESSION_ENDED slot=p2 cause={} reason={} tick=13490 text=This game stopped taking part.'
        # 28 Dec: the relay ended the join while their X4 loaded, and says so to its first report (193, as to who is dropped)
        for cause, reason in (('stop', 91), ('error', 0), ('stop', 193)):
            for pressed in (True, False):
                with self.subTest(cause=cause, reason=reason, pressed=pressed), tempfile.TemporaryDirectory() as tmp:
                    answers = [False] * (rejoin.LOOK_S // rejoin.LOOK_EVERY_S + 10) + [True] * pressed   # later than LOOK_S
                    w, pass_s, lines, asked = self.lost_watch(tmp, answers, ticks=(), late=True, end=ended.format(cause, reason))
                    pass_s(rejoin.LOOK_APART_S + 20)
                self.assertIs(w.over(), pressed, lines)
                texts = [rejoin.TEXT['look_out'].format(minutes=10)] + [rejoin.TEXT['look_out_over']] * (not pressed)
                self.assertEqual(self.page, [{'phase': 'restarting', 'text': text} for text in texts])
        handover = '[X4LAN] NATIVE_GATE JOIN_HANDOVER tick=13600 k=2 at=13601'
        for late, before, cause in ((True, None, 'left'), (True, None, 'host_left'), (True, handover, 'stop'), (False, None, 'stop')):
            with self.subTest(late=late, before=before, cause=cause), tempfile.TemporaryDirectory() as tmp:
                w, pass_s, lines, asked = self.lost_watch(tmp, [True], ticks=(), late=late, end=before or ended.format(cause, 91))
                if before:   # they play: a stop is a stop, as for who was there from the start
                    w.client_line(2, ended.format(cause, 91))
                pass_s(30)
            self.assertFalse(w.ended or asked or self.page, lines)

    def test_the_look_asks_the_server_for_another_game_under_the_code(self):
        class Refused(Exception):
            pass
        found = {}

        class Server:
            def code(self, code):
                if code not in found:
                    raise Refused(code)
                return found[code]
        net = {'masterclient': mock.Mock(MasterError=Refused)}
        flow = mock.Mock(net=net, master=lambda: (Server(), ''))
        info = {'role': 'join', 'code': 'ABCDEFGH', 'game_id': 'g1'}
        look = netlobby.continued_look(flow, info)
        self.assertFalse(look())                        # the code is kept for the host, no game has it
        found['ABCDEFGH'] = {'game_id': 'g1'}
        self.assertFalse(look())                        # the old game, not gone yet
        found['ABCDEFGH'] = {'game_id': 'g2'}
        self.assertTrue(look())
        self.assertFalse(netlobby.continued_look(mock.Mock(net=net, master=lambda: (None, 'silent')), info)())
        for other in ({'role': 'host'}, {'code': ''}, {'game_id': ''}):   # a LAN game has no code
            self.assertIsNone(netlobby.continued_look(flow, dict(info, **other)))

    def test_the_look_asks_the_host_when_the_server_was_started_again(self):
        """26 Dec: the lobby server restarted; a player who had fallen out before looked for the continued game by the old code
        alone, and it had a new one. The real lobby of a host answers here; the server's half is a stand-in."""
        from lockstep.launcher import nat, netlan

        class Refused(Exception):
            status = 404
        found = {}

        class Server:
            def code(self, code):
                if code not in found:
                    raise Refused(code)
                return found[code]
        net = {'masterclient': mock.Mock(MasterError=Refused), 'nat': nat}
        flow = mock.Mock(net=net, master=lambda: (Server(), ''))
        with tempfile.TemporaryDirectory() as tmp:
            port = fakes.free_port_pair()
            host = netlan.GameHost(port, 3, 'rel-1', 'kit-1', netlan.AllowList(Path(tmp) / 'allow.txt'), log=lambda text: None,
                                   bind='127.0.0.1')
            old, new = (nat.normalize_code(code) for code in ('K7QX-3FNA', 'M8RT-5HJK'))
            info = {'role': 'join', 'mode': 'direct', 'code': old, 'game_id': '1' * 16, 'game_name': 'Our game', 'slot': 2,
                    'address': '127.0.0.1', 'tcp_port': host.port}
            stop = threading.Event()

            def serve():
                while not stop.is_set():
                    host.poll()
                    time.sleep(0.01)
            thread = threading.Thread(target=serve, daemon=True)
            thread.start()
            try:
                look = netlobby.continued_look(flow, info)
                host.game_id, host.code = '1' * 16, old        # the old game still runs at the host
                self.assertFalse(look())
                host.reports_only = True                        # it is over, the next one is not open
                self.assertFalse(look())
                host.reports_only = False
                host.game_id, host.code = '2' * 16, new        # the continued game's lobby
                self.assertFalse(look())                        # the server does not know that code (yet)
                found[new] = {'game_id': '2' * 16, 'name': 'Another game'}
                self.assertFalse(look())                        # the same PC hosts something else
                found[new] = {'game_id': '2' * 16, 'name': 'Our game'}
                self.assertTrue(look())
                self.assertFalse(host.players)                  # nobody was given a place for asking
                for other in ({'mode': 'relay', 'address': ''}, {'address': ''}, {'tcp_port': 0}):
                    self.assertFalse(netlobby.continued_look(flow, dict(info, **other))())
            finally:
                stop.set()
                thread.join(2)
                host.close()
            self.assertFalse(look())                            # nobody listens there: the server's word stands

    def test_lan_rejoin_without_a_new_address_keeps_the_previous_lobby_port(self):
        info = {'mode': 'lan', 'token': 'cd' * 16, 'address': '192.0.2.21', 'tcp_port': 47000}
        request = netplay.parse_request(rejoin.next_round({'rejoin': {'role': 'join'}}, info))
        target = netplay.join_target(request.text)
        self.assertEqual(target, netplay.JoinTarget('invite', addresses=(('192.0.2.21', 47000),), token=info['token']))

    def test_behind_a_resync_the_invites_friend_reaches_the_host_that_listens(self):
        # a home-network game: the friend's launcher makes its own invitation from the host's word (or, without one, from the
        # game it was in) and dials it. The host really listens here; until 0.29.6 the friend asked one number below
        with socket.create_server(('127.0.0.1', 0)) as host:
            port, token = host.getsockname()[1], 'cd' * 16
            info = {'mode': 'lan', 'token': token, 'address': '127.0.0.1', 'tcp_port': port}
            told = {'where': rejoin.parse_where(rejoin.where_word('', port, []).partition(':')[2]), 'role': 'join'}
            for r in ({'role': 'join'}, told):
                target = netplay.join_target(netplay.parse_request(rejoin.next_round({'rejoin': r}, info)).text)
                self.assertEqual((target.kind, target.token), ('invite', token))
                sock, _, reached = netlan.connect_first(target.addresses, 2.0, log=lambda line: None)
                sock.close()
                self.assertEqual(reached, port)

    def test_a_joiner_ends_with_the_session_and_joins_again(self):
        clock = Clock()
        shown = []
        with tempfile.TemporaryDirectory() as tmp:
            w = rejoin.Watch('join', tmp, clock() - 600, lambda text: None, show=shown.append, clock=clock)
            w.client_line(2, '[X4LAN] NATIVE_GATE RESYNC_WORD slot=2 word=1 at=4301')
            self.assertEqual(shown[-1]['phase'], 'saving')
            w.poll()
            self.assertFalse(w.over())
            where = rejoin.where_word('ABCDEFGH', 47861, ['192.0.2.21'])[2:]
            w.client_line(2, f'[X4LAN] NATIVE_GATE RESYNC_END_SEEN slot=2 where={where} at=4400')

            class Keeper:
                milestone_pending = ['its own desync save']

                def zipping(self):
                    return False
            keeper = Keeper()
            w.poll(keeper)
            self.assertFalse(w.over())                                      # its own save is still being collected
            keeper.milestone_pending = []
            w.poll(keeper)
            self.assertTrue(w.over())
            r = w.result()
        self.assertEqual(r['where'], {'code': 'ABCDEFGH', 'port': 47861, 'addresses': ['192.0.2.21']})
        # a LAN game: its invite (the host keeps the token); a direct master game: the host's address; relay: the code
        token = 'cd' * 16
        # The host announced 47861 for the next round. Prefer it to the previous lobby's 47000.
        lan = rejoin.next_round({'rejoin': r}, {'mode': 'lan', 'token': token, 'address': '192.0.2.21', 'tcp_port': 47000})
        target = netplay.join_target(netplay.parse_request(lan).text)
        self.assertEqual((target.kind, target.addresses, target.token), ('invite', (('192.0.2.21', 47861),), token))
        direct = rejoin.next_round({'rejoin': r}, {'mode': 'direct', 'code': 'ABCDEFGH', 'address': '203.0.113.9'})
        self.assertEqual(direct, 'JOINCODE|203.0.113.9:47861,192.0.2.21:47861')
        self.assertEqual(rejoin.next_round({'rejoin': r}, {'mode': 'relay', 'code': 'OLDCODE1'}), 'JOINCODE|ABCDEFGH')
        self.assertIsNone(rejoin.next_round({'rejoin': {'role': 'join'}}, {'mode': 'relay'}))
        self.assertIsNone(rejoin.next_round({'outcome': 'played'}, {}))


class PlayResyncTests(unittest.TestCase):
    """10 Dec, the owner after a hand-test desync (an x4ls play launch): "i don't see a resync button". x4ls play now plays
    the host's launcher itself: the chat's /resync (the probe's request row in the host's X4 log) saves the game, ends the
    session through its own relay's control file, and the save is continued and played again (rejoin.play_*)."""

    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.run = Path(self.tmp.name) / 'run'
        self.run.mkdir()
        self.control = self.run / 'relay-control.txt'
        self.control.write_text('', encoding='ascii')
        self.clock = Clock()
        self.said = []
        rejoin.HISTORY[:] = []

    def tearDown(self):
        self.tmp.cleanup()
        rejoin.HISTORY[:] = []

    def words(self):
        return [line.split(' ', 1)[1] for line in self.control.read_text(encoding='ascii').splitlines()]

    def test_play_checks_the_requested_census_step(self):
        w = rejoin.play_watch(self.run, self.control, 0, self.said.append, clock=self.clock, census_stride=120)
        w.relay_line('NATIVE_GATE DESYNC tick=120 slots=2 first=120 mismatches=1')
        w.relay_line('NATIVE_GATE RESYNC tick=121 mismatches=1')
        w.poll()
        self.assertEqual(w.apart, {'start': 120, 'why': 'census'})
        self.assertEqual(self.words(), [])

    def test_the_chats_resync_saves_ends_and_names_the_save_to_continue(self):
        w = rejoin.play_watch(self.run, self.control, 0, self.said.append, clock=self.clock)
        before = []
        hook = rejoin.play_hook(w, None, lambda k, line: before.append(k))
        hook(2, '[=ERROR=] 1.0 [X4LAN] NATIVE_GATE SYNCVIEW_OUT first=8362 compared=8370 mismatches=2 diverged=true')
        w.poll()
        desync_save(self.run, tick=8703)                                    # the split's own save
        w.poll()
        self.assertEqual((self.words(), w.phase, w.why), ([], 'off', 'manual'))   # nothing restarts by itself
        hook(1, '[=ERROR=] 9.1 [X4LAN] LOBBY REQUEST RESYNC')                 # the host's /resync
        w.poll()
        self.assertEqual(self.words(), ['1'])
        self.clock.now += 10
        w.poll()
        self.assertEqual(self.words(), ['1'])                                # the split's save is not this resync's
        desync_save(self.run, tick=9100)                                    # the save the press asked
        w.poll()
        self.assertEqual(self.words(), ['1', '2:-:-:-'])
        hook(1, '[X4LAN] NATIVE_GATE SESSION_ENDED slot=p1 cause=resync reason=0')
        relayed = []
        rejoin.play_relay_hook(w, relayed.append)('NATIVE_GATE RESYNC_END tick=9150 after_s=2 why=left at=x')
        w.poll()
        self.assertTrue(w.over())
        self.assertTrue(w.relay_over and relayed)
        self.assertEqual(before, [2, 1, 1])                                 # the hook before it hears every line
        made = []

        def prepare(o, log=None):
            made.append(o)
            return {'overlay': str(o.out / 'overlay'), 'save': str(o.out / 'session-save.xml.gz')}
        overlay, snapshot = rejoin.play_continue({'rejoin': w.result(), 'run_dir': str(self.run)}, 'C:/o/native/x4lan_gate_64.dll',
                                                 self.said.append, prepare=prepare)
        self.assertEqual((made[0].milestone.name, made[0].out, made[0].gate_dll.name),
                         ('desync-t9100.xml.gz', self.run / 'resync-t9100', 'x4lan_gate_64.dll'))
        self.assertEqual((overlay, snapshot), (self.run / 'resync-t9100/overlay', self.run / 'resync-t9100/session-save.xml.gz'))
        self.assertIsNone(rejoin.play_continue({'outcome': 'played'}, 'x.dll'))

    def test_the_chats_resync_in_sync_saves_ends_and_continues_as_after_a_split(self):
        """10 Dec, the owner (stuck by a view bug in a game in sync): the host's /resync works in sync too. No split known:
        the press saves (a save older than it is not its own), ends and continues the save; a second press while it runs
        changes nothing; the page and log say nothing of out of sync."""
        desync_save(self.run, tick=500)                                     # an older resync's save: not this one's
        w = rejoin.play_watch(self.run, self.control, 0, self.said.append, clock=self.clock)
        hook = rejoin.play_hook(w)
        w.poll()
        self.assertEqual((self.words(), w.phase), ([], 'play'))             # in sync: nothing by itself
        hook(1, '[=ERROR=] 9.1 [X4LAN] LOBBY REQUEST RESYNC')                 # the host's /resync
        w.poll()
        self.assertEqual((self.words(), w.phase), (['1'], 'saving'))
        hook(1, '[=ERROR=] 9.2 [X4LAN] LOBBY REQUEST RESYNC')                 # a second one meanwhile: ignored
        w.poll()
        self.assertEqual(self.words(), ['1'])
        desync_save(self.run, tick=1800)                                    # the save the press asked
        w.poll()
        self.assertEqual(self.words(), ['1', '2:-:-:-'])
        hook(1, '[X4LAN] NATIVE_GATE SESSION_ENDED slot=p1 cause=resync reason=0')
        rejoin.play_relay_hook(w)('NATIVE_GATE RESYNC_END tick=1830 after_s=2 why=left at=x')
        w.poll()
        self.assertTrue(w.over())
        r = w.result()
        self.assertEqual((r['manual'], r['desync'], r['tick']), (True, None, 1800))
        self.assertTrue(any('in sync, the host asked a resync' in line for line in self.said), self.said)
        self.assertFalse(any('out of sync' in line.lower() for line in self.said), self.said)

    def test_cancel_and_the_earlier_save_from_the_hosts_client(self):
        w = rejoin.play_watch(self.run, self.control, 0, self.said.append, clock=self.clock)
        hook = rejoin.play_hook(w)
        hook(1, 'SYNCVIEW_OUT first=10')
        hook(1, '[X4LAN] LOBBY REQUEST RESYNC')
        w.poll()
        hook(1, '[X4LAN] LOBBY REQUEST RESYNC|cancel')
        w.poll()
        self.assertEqual((self.words(), w.phase), (['1', '0'], 'cancelled'))
        desync_save(self.run, tick=5)                                       # the split's save
        hook(1, '[X4LAN] LOBBY REQUEST RESYNC')                             # pressed again
        w.poll()
        self.assertEqual(w.phase, 'saving')
        self.clock.now += rejoin.SAVE_FALLBACK_S + 1
        w.poll()                                                            # no save of the press: the earlier one offered
        self.assertTrue(w.offer)
        hook(1, '[X4LAN] LOBBY REQUEST RESYNC|offer')
        w.poll()
        self.assertEqual(self.words()[-1], '2:-:-:-')
        self.assertEqual(w.saved['tick'], 5)

    def test_only_a_game_with_every_player_here_and_its_relays_control(self):
        from lockstep.launcher import session
        o = session.Options(clients=2, overlay=Path('o'), snapshot=Path('s.xml.gz'), ticks=10, play=True)
        self.assertFalse(session.play_resync(o))                           # not asked (x4ls session, triage)
        o.resync = True
        self.assertFalse(session.play_resync(o))                           # no control file (not an adaptive game)
        o.control_file = self.control
        self.assertTrue(session.play_resync(o))
        self.assertFalse(session.play_resync(o, remote=(2,)))
        self.assertFalse(session.play_resync(o, opened=(2,)))
        with mock.patch.dict(os.environ, {'X4LS_PLAY_RESYNC': '0'}):
            self.assertFalse(session.play_resync(o))
        self.assertTrue(session.PLAY_RESYNC_LINE.startswith('X4LAN_CONFIG.native_gate_play_resync = true'))


class NotBackTests(unittest.TestCase):
    """The host's page behind a Resync names who did not come back and what brings them back."""
    def lines(self, stand_in, rejoined):
        import types
        from lockstep.launcher import nethost
        job, self.said = nethost.HostJob.__new__(nethost.HostJob), []
        job.flow = types.SimpleNamespace(log=self.said.append, config=netplay.FlowConfig(kit=None, release='r', rejoin=rejoined))
        start, game = types.SimpleNamespace(stand_in=stand_in), {'names': {2: 'Ana', 3: 'Kim'}}
        job.note_not_back(start, game)
        lines = nethost.parked_lines(start, game)
        self.assertLessEqual(max(map(len, lines), default=0), netplay.LINE_MAX_CHARS)
        return lines

    def test_who_was_in_the_round_before_and_is_not_back(self):
        lines = self.lines((2,), {'role': 'host', 'game_id': 'aaaa1111'})
        self.assertEqual(lines, ['player 2 (Ana) did not come back after the Resync: the game went on without them.',
                                 'To play together again, save and continue the game: they can join the lobby before it starts.'])
        self.assertEqual(self.said, ['netplay: player(s) 2 did not come back after the Resync: the game goes on without them'])

    def test_beside_one_who_was_away_before(self):
        lines = self.lines((2, 3), {'role': 'host', 'game_id': 'aaaa1111', 'parked': [3]})
        self.assertEqual((len(lines), lines[0][:14]), (3, 'player 2 (Ana)'))
        self.assertTrue(lines[2].startswith('Playing without Kim (their ships stay'), lines)

    def test_a_continued_game_and_a_whole_round_say_nothing_of_it(self):
        self.assertEqual([line[:27] for line in self.lines((2, 4), None)], ['Playing without Ana and pla'])
        self.assertEqual(self.said, [])
        self.assertEqual(self.lines((), {'role': 'host', 'game_id': 'aaaa1111'}), [])
        self.assertEqual(self.said, [])


class SlotKeyTests(unittest.TestCase):
    def test_a_nameless_player_gets_its_old_slot_back(self):
        from lockstep.launcher import nethost
        job = nethost.HostJob.__new__(nethost.HostJob)
        job.saved = {'players': 4, 'names': {1: 'Ana', 3: 'Kim'}}
        job.host_slot = 1

        class Flow:
            pass
        job.flow = Flow()
        job.flow.config = netplay.FlowConfig(kit=None, release='r', rejoin={'role': 'host'})
        keys = job.slot_keys()
        self.assertEqual(keys['3'], savedgames.name_key('Kim'))
        self.assertEqual((keys['2'], keys['4']), (rejoin.slot_key(2), rejoin.slot_key(4)))
        self.assertNotIn('1', keys)
        job.flow.config = netplay.FlowConfig(kit=None, release='r')     # not a restart: names only, as before
        self.assertEqual(sorted(job.slot_keys()), ['3'])
        flow = netplay.Flow.__new__(netplay.Flow)
        flow.backend = type('B', (), {'chat_name': lambda self: ''})()
        flow.config = netplay.FlowConfig(kit=None, release='r', rejoin={'role': 'join', 'slot': 4})
        self.assertEqual(flow.name_key(), rejoin.slot_key(4))
        flow.backend = type('B', (), {'chat_name': lambda self: 'Tobi'})()
        self.assertEqual(flow.name_key(), savedgames.name_key('Tobi'))


class RejoinThroughTheRealMaster(MasterCase):
    """The joiner's next round against the real master (src/lockstep/master on 127.0.0.1) and the real client: the old
    game ends after its host's '2' word, a lookup of its code finds nothing (or the old game) until the host registers
    the continued game with continues=, and then finds that one by the same code."""
    hook = False

    def test_the_joiner_waits_for_the_continued_game_by_the_old_code(self):
        from lockstep.launcher import masterclient, netjoin
        client = masterclient.MasterClient(f'http://127.0.0.1:{self.port}', timeout=10)
        old = client.create_game('Friday', False, RELEASE, 2, 'c' * 64, open_slots=(), want='auto')
        self.assertEqual(old.get('rejoin'), 1)
        client.resync(old['game_id'], old['secret'], '2:-:-:-')
        client.delete(old['game_id'], old['secret'])

        class Flow:
            net = netplay.Network()
            config = netplay.FlowConfig(kit=None, release=RELEASE, rejoin={'role': 'join', 'game_id': old['game_id'], 'slot': 2})
            log = staticmethod(lambda text: None)
        job = netjoin.JoinJob.__new__(netjoin.JoinJob)
        job.cancelled = threading.Event()
        job.flow = Flow()
        shown, made = [], []
        job.show = lambda *lines, **fields: shown.append(lines)

        def sleep(seconds):   # the host prepares the continued game meanwhile
            if len(shown) == 2:
                made.append(client.create_game('Friday', False, RELEASE, 2, 'c' * 64, open_slots=(), want='auto',
                                               continues={'game_id': old['game_id'], 'secret': old['secret']}))
        job.sleep = sleep
        info = job.look_up(client, old['code'], None, None)
        self.assertEqual(made[0]['code'], old['code'])               # the continued game has the old code
        self.assertEqual(info['game_id'], made[0]['game_id'])
        self.assertTrue(any('The game restarts' in line for lines in shown for line in lines))
        # a first round (no rejoin): an unknown code fails once it was asked for CODE_AGAIN_S
        Flow.config = netplay.FlowConfig(kit=None, release=RELEASE)
        with mock.patch.object(netjoin, 'CODE_AGAIN_S', 0), self.assertRaises(netplay.JobFailed):
            job.look_up(client, 'ABCD-EFGH', None, None)


    def test_the_joiner_is_told_when_the_host_could_not_open_it_and_joins_when_the_host_tries_again(self):
        from lockstep.launcher import masterclient, nethost
        client = masterclient.MasterClient(f'http://127.0.0.1:{self.port}', timeout=10)
        old = client.create_game('Friday', False, RELEASE, 2, 'c' * 64, open_slots=(), want='auto')
        gave_up, code, delete = [], client.code, client.delete

        def told(game_id, secret, over=False):   # the server's half, which this line's server does not have yet
            gave_up.extend([game_id] if over else [])
            return delete(game_id, secret, over=over)

        def asked(wanted):
            try:
                return code(wanted)
            except masterclient.MasterError as error:
                raise masterclient.MasterError('not_continued', str(error), 404) if gave_up else error
        client.code, client.delete = asked, told
        client.resync(old['game_id'], old['secret'], '2:-:-:-')
        client.delete(old['game_id'], old['secret'])
        back = {'game_id': old['game_id'], 'secret': old['secret']}

        def host_round(begun, rejoin):   # the host's round after the resync, ended as a job ends
            job = nethost.HostJob.__new__(nethost.HostJob)
            job.flow = mock.Mock(net=netplay.Network(), master=lambda: (client, ''),
                                 config=netplay.FlowConfig(kit=None, release=RELEASE, rejoin=rejoin))
            job.begun = begun
            job.tell_not_continued()
        shown = []

        def sleep(seconds):
            if len(shown) == 2:
                host_round(True, back)           # its session began: nothing is said
                host_round(False, None)          # no round after a resync: nothing either
            elif len(shown) == 3:
                host_round(False, back)
            elif len(shown) == 5:
                client.create_game('Friday', False, RELEASE, 2, 'c' * 64, open_slots=(), want='auto', continues=back)
        job = joiner_job(netplay.FlowConfig(kit=None, release=RELEASE, rejoin={'role': 'join', 'game_id': old['game_id'], 'slot': 2}),
                         sleep)
        job.show = lambda *lines, **fields: shown.append(' '.join(lines))
        self.assertNotEqual(job.look_up(client, old['code'], None, None)['game_id'], old['game_id'])
        self.assertEqual(['could not open the next game' in words for words in shown[1:]], [False, False, True, True])
        self.assertEqual(gave_up, [old['game_id']])   # once: not where its session began, nor where no resync was

    def test_a_server_that_does_not_know_the_word_keeps_the_code_for_the_hosts_next_try(self):
        from lockstep.launcher import masterclient, nethost
        client = masterclient.MasterClient(f'http://127.0.0.1:{self.port}', timeout=10)
        old = client.create_game('Friday', False, RELEASE, 2, 'c' * 64, open_slots=(), want='auto')
        client.resync(old['game_id'], old['secret'], '2:-:-:-')
        back, logs = {'game_id': old['game_id'], 'secret': old['secret']}, []
        for ended in (True, False):   # the ended game's own delete came first, or it is this one that ends it
            if ended:
                client.delete(old['game_id'], old['secret'])
            job = nethost.HostJob.__new__(nethost.HostJob)
            job.flow = mock.Mock(net=netplay.Network(), master=lambda: (client, ''), log=logs.append,
                                 config=netplay.FlowConfig(kit=None, release=RELEASE, rejoin=back))
            job.tell_not_continued()
            new = client.create_game('Friday', False, RELEASE, 2, 'c' * 64, open_slots=(), want='auto', continues=back)
            self.assertEqual(new['code'], old['code'])
            back = {'game_id': new['game_id'], 'secret': new['secret']}
            client.resync(new['game_id'], new['secret'], '2:-:-:-')
            old = {**new, 'code': old['code']}
        self.assertEqual(len(logs), 2)


class CloudflareGameOfAServerStartedAgain(MasterCase):
    """26 Dec: the lobby server restarted under a game over Cloudflare's relay. Its players find the round after a Resync by the
    code alone, the word carried the old code, and the server had given the next round a new one: they looked until the end.
    The real server and client here; no X4, no relay."""
    hook = False

    def setUp(self):
        super().setUp()
        import types
        from lockstep.launcher import masterclient, nethost
        self.client = masterclient.MasterClient(f'http://127.0.0.1:{self.port}', timeout=10)
        self.game = nethost.checked_created(self.client.create_game('Friday', True, RELEASE, 2, 'c' * 64, want='relay'))
        self.game.update(master=self.client, public=True, names={}, open=[], rejoin=1)
        self.old, self.said = dict(self.game), []
        job = self.job = nethost.HostJob.__new__(nethost.HostJob)
        job.host_slot = 1
        job.flow = types.SimpleNamespace(log=self.said.append, session_info={'game_name': 'Friday'}, net=netplay.Network(),
                                         config=types.SimpleNamespace(port=47000, release=RELEASE, rejoin=None))
        job.own_slot, job.lan_candidates = (lambda: 1), (lambda: ['192.0.2.10'])
        self.start = types.SimpleNamespace(mode='relay', path='turn', clients=2, token='', relay=object())
        self.game['heartbeat'] = self.beat = netplay.Heartbeat(self.client, self.game['game_id'], self.game['secret'],
                                                               (masterclient.MasterError,), log=self.said.append, interval=0.05,
                                                               state=lambda: ('session', 9), on_forgotten=job.server_forgot)
        self.addCleanup(self.beat.stop)
        self.info = job.rejoin_info(self.start, self.game)
        self.assertTrue(fakes.wait_for(lambda: self.beat.beats, 5))

    def started_again(self):
        with self.master.lock:
            self.master.games.clear()
            self.master.codes.clear()

    def word(self):
        return rejoin.parse_where(self.info['where']()[2:])

    def test_the_word_carries_a_living_code_and_the_next_round_takes_it(self):
        self.started_again()
        self.assertTrue(fakes.wait_for(lambda: self.game.get('new_code') == 'open', 5), self.said)
        beats = self.beat.beats
        self.assertTrue(fakes.wait_for(lambda: self.beat.beats > beats + 1, 5))     # the new entry is kept alive
        self.assertNotEqual(self.game['code'], self.old['code'])
        self.assertEqual((self.word()['code'], self.info['game_id']), (self.game['code'], self.game['game_id']))
        self.assertFalse(self.client.games(RELEASE))                                # nobody is shown it, a public game's neither
        self.assertTrue(self.info['master_tell']('1'))
        self.assertEqual(self.client.code(self.game['code'])['game_id'], self.game['game_id'])
        code = self.word()['code']
        self.assertTrue(self.info['master_tell'](self.info['where']()))
        # a guest of the old game looks now: nothing there yet, then the continued game, by the word's code
        made, guest = [], joiner_job(netplay.FlowConfig(kit=None, release=RELEASE, rejoin={'role': 'join', 'game_id': self.old['game_id'], 'slot': 2}))

        def sleep(seconds):
            if not made:
                made.append(self.client.create_game('Friday', True, RELEASE, 2, 'c' * 64, want='relay',
                                                    continues={'game_id': self.info['game_id'], 'secret': self.info['secret']}))
        guest.sleep = sleep
        self.assertEqual(rejoin.join_text({'mode': 'relay', 'code': self.old['code']}, self.word()), 'JOINCODE|' + code)
        found = guest.look_up(self.client, code, None, None)
        self.assertEqual((made[0]['code'], found['game_id']), (code, made[0]['game_id']))
        self.job.server_forgot()                                                     # its own end is no reason for another
        self.assertEqual(self.game['code'], code)

    def test_a_next_round_opened_before_the_word_was_sent_has_it_too(self):
        """The server's copy of the word goes on a thread of its own (netlobby.also_tell): it may come second."""
        self.started_again()
        self.assertTrue(fakes.wait_for(lambda: self.game.get('new_code') == 'open', 5), self.said)
        made = self.client.create_game('Friday', True, RELEASE, 2, 'c' * 64, want='relay',
                                       continues={'game_id': self.info['game_id'], 'secret': self.info['secret']})
        self.assertEqual(made['code'], self.word()['code'])
        self.assertTrue(self.info['master_tell'](self.info['where']()))
        self.assertEqual(self.client.code(made['code'])['game_id'], made['game_id'])

    def test_a_restart_just_before_the_press_is_seen_by_its_first_word(self):
        self.beat.every(60)
        time.sleep(0.2)
        self.started_again()
        self.assertFalse(self.info['master_tell']('1'))
        self.assertEqual(self.game.get('new_code'), 'open')
        self.assertEqual(self.client.code(self.word()['code'])['game_id'], self.game['game_id'])

    def test_a_direct_game_and_a_server_without_room_open_nothing(self):
        import types
        self.started_again()
        self.assertTrue(fakes.wait_for(lambda: self.game.get('new_code') == 'open', 5), self.said)
        other = type(self.job).__new__(type(self.job))
        other.__dict__.update({k: v for k, v in self.job.__dict__.items() if k != 'new_code_for'})
        direct = types.SimpleNamespace(mode='direct', path='', clients=2, token='', relay=object())
        self.assertFalse(other.rejoin_info(direct, self.game)['again'])
        with mock.patch.object(other.flow.config, 'rejoin', {'game_id': 'x'}):   # a restart's round says so (/restart -N)
            self.assertTrue(other.rejoin_info(direct, self.game)['again'])
        self.assertFalse(hasattr(other, 'new_code_for'))
        before, self.master.limits.games_max = dict(self.game), 0
        self.beat.every(60)
        time.sleep(0.2)
        self.started_again()
        self.job.server_forgot()
        self.assertEqual(self.game['code'], before['code'])
        self.assertTrue(any('no new code for this game' in line for line in self.said), self.said)


def joiner_job(config, sleep=None):
    """A JoinJob without its flow's thread: master_join and look_up as the round after a Resync runs them."""
    import threading
    from lockstep.launcher import netjoin

    class Flow:
        net = netplay.Network()
        log = staticmethod(lambda text: None)
        name_key = staticmethod(lambda: '')
        chat_name = staticmethod(lambda: '')
        launcher_id = staticmethod(lambda: '')
    Flow.config = config
    job = netjoin.JoinJob.__new__(netjoin.JoinJob)
    job.flow = Flow()
    job.cancelled = threading.Event()
    job.shown = []
    job.show = lambda phase, *lines, **fields: job.shown.append(lines)
    job.sleep = sleep or (lambda seconds: None)
    return job


class UploadWaitThroughTheRealMaster(MasterCase):
    """Row 88 (9 Dec): after the host's Resync the joiner's automatic join found the continued game registered at the master
    before its session was uploaded, asked 5 times in 15 s and gave up ('The host has not uploaded its session yet'); a
    manual join a minute later worked. The join now waits for the upload (the page says so), on its own clock."""
    hook = False

    def test_the_join_waits_while_the_host_still_uploads_its_save(self):
        from lockstep.launcher import masterclient, netkit
        client = masterclient.MasterClient(f'http://127.0.0.1:{self.port}', timeout=10)
        old = client.create_game('Friday', False, RELEASE, 2, 'c' * 64, open_slots=(), want='auto')
        client.resync(old['game_id'], old['secret'], '2:-:-:-')
        client.delete(old['game_id'], old['secret'])
        new = client.create_game('Friday', False, RELEASE, 2, 'd' * 64, open_slots=(), want='auto',
                                 continues={'game_id': old['game_id'], 'secret': old['secret']})
        folder = Path(self.tmp.name) / 'upload'
        folder.mkdir()
        sleeps = []

        def sleep(seconds):   # the host's upload ends after 12 asks (1 s each after a resync; the old join gave up after 5)
            sleeps.append(seconds)
            if len(sleeps) == 12:
                for name in netkit.SESSION_FILES:
                    path = folder / name
                    path.write_bytes(b'{}' if name.endswith('.json') else b'continued save')
                    client.upload(new['game_id'], new['secret'], name, path)
        job = joiner_job(netplay.FlowConfig(kit=None, release=RELEASE, rejoin={'role': 'join', 'game_id': old['game_id'],
                                                                              'slot': 2, 'save_sha256': 'e' * 64}), sleep)
        joined = job.master_join(client, new['game_id'], old['code'])
        self.assertEqual(set(joined['files']), set(netkit.SESSION_FILES))
        self.assertEqual(len(sleeps), 12)
        self.assertTrue(all(seconds == netjoin.RESYNC_EVERY_S for seconds in sleeps))   # a round after a resync: 1 s
        self.assertTrue(any("Waiting for the host's save" in line for lines in job.shown for line in lines), job.shown)
        players = [row['slot'] for row in client.lobby(new['game_id'], new['host_ticket'])['players']]
        self.assertEqual(sorted(players), [1, 2])   # each unanswered try left again: one place taken, the joiner's


class LongUploadThroughTheRealMaster(MasterCase):
    """24 Dec, a relay game on the lobby server: the host's upload after a Resync took 68 s, the joiner asked every second,
    and after 64 s the master said 'too many joins from your address; wait a minute'. The launcher took that as the end of
    the join: X4 closed and started again. Here the master's own limits run on the test's clock."""
    hook = False

    def setUp(self):
        super().setUp()
        self.clock = Clock()
        for limiter in (self.master.joins, self.master.lookups, self.master.requests):
            limiter.clock = self.clock
            limiter.everyone.stamp = self.clock()
            limiter.buckets.clear()
        patcher = mock.patch.object(netjoin, 'time', mock.Mock(monotonic=self.clock))
        patcher.start()
        self.addCleanup(patcher.stop)

    def resynced(self):
        """The host's continued game behind a Resync, without its files; (its client, the game, its files)."""
        from lockstep.launcher import masterclient, netkit
        client = masterclient.MasterClient(f'http://127.0.0.1:{self.port}', timeout=10)
        old = client.create_game('Friday', False, RELEASE, 2, 'c' * 64, open_slots=(), want='auto')
        client.resync(old['game_id'], old['secret'], '2:-:-:-')
        client.delete(old['game_id'], old['secret'])
        new = client.create_game('Friday', False, RELEASE, 2, 'd' * 64, open_slots=(), want='auto',
                                 continues={'game_id': old['game_id'], 'secret': old['secret']})
        folder = Path(self.tmp.name) / 'upload'
        folder.mkdir()
        files = []
        for name in netkit.SESSION_FILES:
            files.append((name, folder / name))
            files[-1][1].write_bytes(b'{}' if name.endswith('.json') else b'continued save')
        rejoined = {'role': 'join', 'game_id': old['game_id'], 'slot': 2, 'save_sha256': 'e' * 64, 'began': self.clock()}
        return client, old['code'], new, files, rejoined

    def joiner(self, rejoined, upload_s, upload, others=0):
        """A joiner whose waits move the clock; the upload ends after upload_s; `others`: more joins a second from the same
        address (players behind it), taken out of the master's limit as they would be."""
        began, sleeps, logs, done = self.clock(), [], [], []

        def sleep(seconds):
            sleeps.append(seconds)
            for _ in range(int(seconds * others)):
                self.master.joins.allow('127.0.0.1')
            self.clock.now += seconds
            if not done and self.clock() - began >= upload_s:
                done.append(self.clock())
                upload()
        job = joiner_job(netplay.FlowConfig(kit=None, release=RELEASE, rejoin=rejoined), sleep)
        job.flow.log = logs.append
        return job, sleeps, logs, done

    def test_an_upload_of_five_minutes_never_meets_the_limit(self):
        client, code, new, files, rejoined = self.resynced()
        job, sleeps, logs, done = self.joiner(rejoined, 300, lambda: [
            client.upload(new['game_id'], new['secret'], name, path) for name, path in files])
        joined = job.master_join(client, new['game_id'], code)
        self.assertEqual(joined['slot'], 2)
        self.assertEqual(self.clock(), done[0])   # joined at the first ask behind the upload
        self.assertFalse([line for line in logs if 'was not taken' in line], logs)
        self.assertEqual(sleeps[:netjoin.JOIN_FAST_S], [netjoin.RESYNC_EVERY_S] * netjoin.JOIN_FAST_S)
        self.assertEqual(set(sleeps[netjoin.JOIN_FAST_S:]), {netjoin.JOIN_EVERY_S, netjoin.UPLOAD_EVERY_S})

    def test_a_refusal_for_too_many_joins_is_waited_past(self):
        client, code, new, files, rejoined = self.resynced()
        job, sleeps, logs, done = self.joiner(rejoined, 120, lambda: [
            client.upload(new['game_id'], new['secret'], name, path) for name, path in files], others=2)
        joined = job.master_join(client, new['game_id'], code)
        self.assertEqual(joined['slot'], 2)
        refused = [line for line in logs if 'was not taken' in line]
        self.assertEqual(len(refused), 1, logs)   # said once, however often it was refused
        self.assertIn('too many joins', refused[0])
        self.assertTrue(any("Waiting for the host's save" in line for line in job.shown[-1]), job.shown[-1])
        players = [row['slot'] for row in client.lobby(new['game_id'], new['host_ticket'])['players']]
        self.assertEqual(sorted(players), [1, 2])


class JoinPaceTests(unittest.TestCase):
    """The master's limit of joins (master/limits.py) against the pace of the joiners behind one address."""

    def refused(self, joiners, every):
        """How many joins of so many joiners behind one address the master refuses in UPLOAD_WAIT_S."""
        from lockstep.master import limits
        clock = Clock()
        limiter = limits.per_minute(limits.MasterLimits().joins_per_minute, clock=clock)
        began, no = clock(), 0
        due = [began + 0.3 * k for k in range(joiners)]
        with mock.patch.object(netjoin, 'time', mock.Mock(monotonic=clock)):
            while min(due) - began < netjoin.UPLOAD_WAIT_S:
                k = due.index(min(due))
                clock.now = due[k]
                no += not limiter.allow('192.0.2.1')
                due[k] += every(began)
        return no

    def test_two_joiners_behind_one_address_stay_inside_the_limit(self):
        config = netplay.FlowConfig(kit=None, release='r', rejoin={'role': 'join', 'game_id': 'old', 'slot': 2, 'began': 1e9})
        job = joiner_job(config)
        for joiners in (1, 2):
            self.assertEqual(self.refused(joiners, job.join_every), 0, joiners)
            self.assertGreater(self.refused(joiners, lambda began: job.poll_every(began, netjoin.UPLOAD_EVERY_S)), 0)   # as it was


class UploadWaitTests(unittest.TestCase):
    """The join's wait for the host's upload and the guarantee that the round after a restart never takes the round
    before's session (a fake master: the files it names per join)."""

    class Master:
        def __init__(self, answers):
            self.answers = list(answers)
            self.joins = self.leaves = 0

        def join(self, game_id, release, code=None, **extra):
            self.joins += 1
            files = self.answers.pop(0) if len(self.answers) > 1 else self.answers[0]
            return {'ticket': 'a' * 32, 'slot': 2, 'files': files}

        def leave(self, game_id, ticket, step=None):
            self.leaves += 1

    @staticmethod
    def files(save_sha):
        from lockstep.launcher import netkit
        return {name: {'size': 1, 'sha256': save_sha if name == netkit.SESSION_SAVE else 'f' * 64}
                for name in netkit.SESSION_FILES}

    def test_the_session_of_the_round_before_is_never_joined_again(self):
        config = netplay.FlowConfig(kit=None, release='r', rejoin={'role': 'join', 'game_id': 'old', 'slot': 2,
                                                                   'save_sha256': 'a' * 64})
        master = self.Master([self.files('a' * 64), self.files('a' * 64), self.files('b' * 64)])
        job = joiner_job(config)
        joined = job.master_join(master, 'old', 'ABCD-EFGH')
        self.assertEqual(master.joins, 3)
        from lockstep.launcher import netkit
        self.assertEqual(joined['files'][netkit.SESSION_SAVE]['sha256'], 'b' * 64)
        # a first join (no restart) takes whatever the host offers
        master = self.Master([self.files('a' * 64)])
        self.assertEqual(joiner_job(netplay.FlowConfig(kit=None, release='r')).master_join(master, 'g', 'ABCD-EFGH')['slot'], 2)

    def test_the_hosts_next_round_from_the_same_save_is_joined_at_once(self):
        # 28 Dec, a test game: the host's X4 fell 1,600 steps behind a reload, and its launcher went on from the same save. The
        # new game had all three files; the friends waited for others until they were out
        from lockstep.launcher import netkit
        kept = {'role': 'join', 'game_id': 'old', 'slot': 2, 'save_sha256': 'c' * 64, 'save_listed_sha256': 'a' * 64}
        master = self.Master([{}, self.files('a' * 64)])
        joined = joiner_job(netplay.FlowConfig(kit=None, release='r', rejoin=kept)).master_join(master, 'new', 'ABCD-EFGH')
        self.assertEqual((master.joins, joined['files'][netkit.SESSION_SAVE]['sha256']), (2, 'a' * 64))   # (not before it is whole)
        # a round that does not know its game's id cannot tell the two apart: it waits, as before
        master = self.Master([self.files('a' * 64), self.files('b' * 64)])
        joiner_job(netplay.FlowConfig(kit=None, release='r', rejoin={**kept, 'game_id': ''})).master_join(master, 'new', 'ABCD-EFGH')
        self.assertEqual(master.joins, 2)

    def test_after_a_join_resync_the_same_game_is_joined_again_in_its_own_slot(self):
        # sync-4, J1 13 Dec: the round after a join resync takes the host's same game and session save, asks its slot
        # back and joins while the game runs (the master's late)
        seen = []

        class Master(self.Master):
            def join(self, game_id, release, code=None, **extra):
                seen.append(extra.get('slot'))
                return dict(super().join(game_id, release, code, **extra), late=True)

        class Code:
            def code(self, code):
                return {'game_id': 'samegame', 'name': 'Friday'}
        info = rejoin.next_info({'rejoin': {'role': 'join', 'where': {'kept': True}}},
                                {'role': 'join', 'game_id': 'samegame', 'slot': 2, 'save_sha256': 'a' * 64}, lambda t: None)
        job = joiner_job(netplay.FlowConfig(kit=None, release='r', rejoin=info))
        self.assertEqual(job.look_up(Code(), 'ABCD-EFGH', None, None)['game_id'], 'samegame')   # no wait for a new game
        master = Master([self.files('a' * 64)])
        joined = job.master_join(master, 'samegame', 'ABCD-EFGH')
        self.assertEqual((master.joins, seen, joined['late']), (1, [2], True))
        # without the join resync no slot is asked
        seen.clear()
        joiner_job(netplay.FlowConfig(kit=None, release='r')).master_join(Master([self.files('a' * 64)]), 'g', 'ABCD-EFGH')
        self.assertEqual(seen, [None])

    def test_which_refusals_end_the_join_behind_a_resync(self):
        """What the master (or a proxy, or no answer) says to a join while the host uploads: asked again when it says nothing
        about the game, else the end, in its own words. An ordinary join ends at each of them."""
        from lockstep.launcher.masterclient import MasterError
        waits = [MasterError('rate_limited', 'too many joins from your address; wait a minute', 429),
                 MasterError('rate_limited', 'too many requests from your address; slow down', 429),
                 MasterError('server_full', 'the server holds as many games as it can; try again later', 503),
                 MasterError('http_502', 'Bad Gateway', 502), MasterError('unreachable', 'timed out', 0),
                 ConnectionResetError('reset')]
        ends = [(MasterError('not_found', 'no such game (it may have ended)', 404), 'cannot be joined'),
                (MasterError('forbidden', 'a private game is joined with its code', 403), 'cannot be joined'),
                (MasterError('incompatible', 'the game runs release a, you have b', 409), 'cannot be joined'),
                (MasterError('bad_start', 'start x is not available in this game', 400), 'cannot be joined'),
                (MasterError('bad_answer', 'the answer is not JSON', 200), 'cannot be joined'),
                (MasterError('bad_code', 'That is not a join code', 0), 'cannot be joined'),
                (MasterError('full', 'every slot of the game is taken', 409), 'Every place in this game is taken'),
                (MasterError('started', 'the game has started and takes no more players', 409),
                 netjoin.started_lines()[0])]

        class Refusing(self.Master):
            def __init__(self, error, times, answers):
                super().__init__(answers)
                self.error, self.times = error, times

            def join(self, *args, **extra):
                if self.times:
                    self.times -= 1
                    self.joins += 1
                    raise self.error
                return super().join(*args, **extra)
        behind = lambda: netplay.FlowConfig(kit=None, release='r', rejoin={   # noqa: E731
            'role': 'join', 'game_id': 'old', 'slot': 2, 'save_sha256': 'a' * 64})
        for error in waits:
            with self.subTest(error=str(error)):
                sleeps = []
                master = Refusing(error, 3, [{}, self.files('b' * 64)])
                job = joiner_job(behind(), sleeps.append)
                self.assertEqual(job.master_join(master, 'new', 'ABCD-EFGH')['slot'], 2)
                self.assertEqual((master.joins, master.leaves), (5, 1))   # a refused join has nothing to leave
                self.assertEqual(sleeps, [netjoin.UPLOAD_EVERY_S] * 3 + [netjoin.RESYNC_EVERY_S])
                with self.assertRaises(netplay.JobFailed) as failed:   # an ordinary join: its first refusal, as before
                    joiner_job(netplay.FlowConfig(kit=None, release='r')).master_join(
                        Refusing(error, 1, [self.files('b' * 64)]), 'g', 'ABCD-EFGH')
                self.assertEqual(failed.exception.lines[0], 'The game cannot be joined:')
                with mock.patch.object(netjoin, 'UPLOAD_WAIT_S', 0), self.assertRaises(netplay.JobFailed) as failed:
                    joiner_job(behind()).master_join(Refusing(error, 9, [{}]), 'new', 'ABCD-EFGH')   # refused to the end
                self.assertIn(getattr(error, 'why', str(error)), failed.exception.lines[1])
        for error, words in ends:
            with self.subTest(error=str(error)):
                master = Refusing(error, 9, [{}])
                with self.assertRaises(netplay.JobFailed) as failed:
                    joiner_job(behind()).master_join(master, 'new', 'ABCD-EFGH')
                self.assertIn(words, failed.exception.lines[0])
                self.assertEqual(master.joins, 1)

    def test_after_the_wait_the_page_says_so_with_try_again(self):
        from lockstep.launcher import netjoin
        master = self.Master([{}])
        with mock.patch.object(netjoin, 'UPLOAD_WAIT_S', 0):
            with self.assertRaises(netplay.JobFailed) as failed:
                joiner_job(netplay.FlowConfig(kit=None, release='r')).master_join(master, 'g', 'ABCD-EFGH')
        self.assertIn('did not arrive', failed.exception.lines[0])
        self.assertIn('Try again', failed.exception.lines[1])
        self.assertEqual((master.joins, master.leaves), (1, 1))

    def test_a_code_that_still_names_the_old_game_after_the_wait_is_not_joined(self):
        """look_up after REJOIN_WAIT_S: the code still names the game before the resync (the host never continued it, or
        too late): the join stops with a clear line instead of joining that game."""
        class Master:
            def code(self, code):
                return {'game_id': 'oldgame', 'name': 'Friday'}
        config = netplay.FlowConfig(kit=None, release='r', rejoin={'role': 'join', 'game_id': 'oldgame', 'slot': 2,
                                                                   'began': -1e9})
        with self.assertRaises(netplay.JobFailed) as failed:
            joiner_job(config).look_up(Master(), 'ABCD-EFGH', None, None)
        self.assertIn('did not open in time', failed.exception.lines[0])
        # a first round: the same answer is the game to join
        self.assertEqual(joiner_job(netplay.FlowConfig(kit=None, release='r')).look_up(Master(), 'ABCD-EFGH', None, None)
                         ['game_id'], 'oldgame')

    def test_the_round_keeps_the_session_save_it_played(self):
        from lockstep.launcher import netjoin, netkit
        job = netjoin.JoinJob.__new__(netjoin.JoinJob)
        start = netplay.SessionStart(slot=2, clients=2, relay_host='203.0.113.5', port=47200, token='a' * 32, arm_at=1,
                                     overlay=Path('o'), snapshot=Path('s'), mode='relay')
        files = netkit.SessionFiles(overlay=Path('o'), snapshot=Path('s'), recipe={}, players=2, sha256='c' * 64)
        info = job.rejoin_info(start, {'code': 'ABCD-EFGH', 'game_id': 'g1'}, files)
        self.assertEqual(info['save_sha256'], 'c' * 64)
        self.assertEqual(info['game_id'], 'g1')


class RigTailTests(unittest.TestCase):
    def test_a_rigs_script_goes_into_the_config_and_only_a_one_line_table(self):
        from lockstep.launcher import session
        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp) / 'warp.lua'
            path.write_text("{{{300,'sector_warp',2,'cluster_01_sector001_macro',12000,2000,12000}},{}}", encoding='utf-8')
            self.assertEqual(session.test_script_tail(str(path)),
                             "X4LAN_CONFIG.native_gate_ui_replay_script = {{{300,'sector_warp',2,'cluster_01_sector001_macro',"
                             "12000,2000,12000}},{}}\n")
            path.write_text('os.exit()', encoding='utf-8')
            with self.assertRaises(SystemExit):
                session.test_script_tail(str(path))
        self.assertEqual(session.test_script_tail(''), '')


class KitSessionTests(unittest.TestCase):
    def test_a_joiner_plays_its_kits_session_only_when_the_host_offers_that_one(self):
        from lockstep.launcher import netjoin, netkit
        own = netkit.SessionFiles(overlay=Path('o'), snapshot=Path('s'), recipe={}, players=2, sha256='a' * 64)
        same = {'files': {netkit.SESSION_SAVE: {'sha256': 'a' * 64, 'size': 1}}}
        continued = {'files': {netkit.SESSION_SAVE: {'sha256': 'b' * 64, 'size': 1}}}
        self.assertTrue(netjoin.JoinJob.hosts_own(own, same))
        self.assertFalse(netjoin.JoinJob.hosts_own(own, continued))   # rj2a: the restart's continued game
        self.assertTrue(netjoin.JoinJob.hosts_own(own, {}))           # an older host offers no files


class NextRoundTests(unittest.TestCase):
    def test_the_lobby_starts_the_next_round_by_itself(self):
        """netlobby.run: a round that ended for the restart goes on with the next round's first request (the host's
        CONTINUE, auto start, 90 s, a shorter load wait; a joiner's JOINCODE), the rig's forced desync dropped; a round
        without it ends the lobby as before."""
        import os
        from unittest import mock
        from lockstep.launcher import netlobby
        token = 'cd' * 16
        rounds = [{'outcome': 'played', 'rejoin': {'role': 'host', 'save_id': 'ab' * 8},
                   'rejoin_info': {'role': 'host', 'mode': 'lan', 'public': False, 'name': 'Friday', 'slot': 1, 'token': token}},
                  {'outcome': 'played'}]
        seen = []

        def run_once(o, log):
            seen.append(o)
            return rounds[len(seen) - 1]
        o = lobby.LobbyOptions(request='HOST|0|2|Friday', load_wait=30)
        with mock.patch.object(netlobby, 'run_once', run_once),                 mock.patch.dict(os.environ, {'X4LS_TEST_DESYNC': '2:1500:world'}):
            netlobby.run(o, log=lambda text: None)
            self.assertNotIn('X4LS_TEST_DESYNC', os.environ)
        self.assertEqual(len(seen), 2)
        again = seen[1]
        self.assertEqual(again.request, f"CONTINUE|0|{'ab' * 8}|Friday|slot=1")
        self.assertEqual((again.auto_start, again.start_after, again.load_wait), (True, rejoin.START_AFTER_S, rejoin.LOAD_WAIT_S))
        self.assertEqual(again.rejoin['token'], token)


def any_save(run_dir, folder, name, tick, kind='periodic', collected='2026-12-10 16:12:00', sha='cd'):
    """A collected save of any kind (RUN/saves/<folder>/<name>.xml.gz and its sidecar)."""
    where = Path(run_dir) / 'saves' / folder
    where.mkdir(parents=True, exist_ok=True)
    (where / f'{name}.xml.gz').write_bytes(b'save')
    (where / f'{name}.json').write_text(json.dumps({
        'format': savedgames.SIDECAR_FORMAT, 'kind': kind, 'sha256': sha * 32, 'file': f'{name}.xml.gz',
        'session': {'players': 2, 'mode': 'coop', 'base_start': 'x4ep1_gamestart_tutorial1'}, 'recipe': {}, 'slots': {},
        'names': {}, 'tick': tick, 'save_name': name, 'game': {'id': 'g1', 'name': 'Friday', 'slot': 1},
        'collected': collected}), encoding='utf-8')
    return where / f'{name}.xml.gz'


class PlayRestartTests(PlayResyncTests):
    """10 Dec, the owner after a session that stopped itself (reason 155: both games on the ended page, nothing could be
    saved, /resync could not help): "can we have a similar /restart like command for situations like last time where the
    game breaks". The host's /restart (the probe's LOBBY REQUEST RESTART) brings every player back in the NEWEST save the
    session has, without a save of now: after a stop at once, in a live session through the relay's end word."""

    def state(self):
        text = (self.run / rejoin.PLAY_STATE).read_text(encoding='utf-8')
        self.assertTrue(text.startswith('return {') and text.endswith('}\n'))
        return text

    def test_after_a_stop_the_newest_save_of_any_kind_at_once(self):
        stamp = time.mktime(time.strptime('2026-12-10 16:12:00', '%Y-%m-%d %H:%M:%S'))
        self.clock.now = stamp + 10 * 60 + 5
        desync_save(self.run, tick=9100)
        any_save(self.run, '', 'c1-t18000', 18000)
        any_save(self.run, 'milestones', 'story-M2', 12000, kind='milestone')
        w = rejoin.play_watch(self.run, self.control, 0, self.said.append, clock=self.clock)
        w.tell_clients('play')
        self.assertIn('save={label="Autosave",tick=18000,hhmm="4:12 PM"', self.state())   # every page names it
        hook = rejoin.play_hook(w)
        hook(1, '[X4LAN] NATIVE_GATE SESSION_ENDED slot=p1 cause=stop reason=155 tick=19610 text=This game stopped')
        hook(2, '[X4LAN] NATIVE_GATE SESSION_ENDED slot=p2 cause=stop reason=155 tick=19610 text=This game stopped')
        hook(1, '[=ERROR=] 6800.1 [X4LAN] LOBBY REQUEST RESTART')
        # the session cannot save any more: the newest save there is, and the notice says so
        self.assertIn('phase="restarting",text="The game cannot be saved any more: the host restarts it from the save of '
                      '4:12 PM (step 18000, 10 minutes ago): X4 closes and comes back by itself."', self.state())
        w.poll()
        self.assertEqual((w.phase, self.words()), ('ending', ['2:-:-:-']))   # no wait for a relay that is gone
        hook(1, '[=ERROR=] 6801.1 [X4LAN] LOBBY REQUEST RESTART')            # a double trigger: ignored
        self.clock.now += rejoin.RESTART_TELL_S
        w.poll()
        self.assertTrue(w.over())
        r = w.result()
        self.assertEqual((Path(r['save']).name, r['tick'], r['restart']), ('c1-t18000.xml.gz', 18000, True))
        self.assertIn('ignored', ' '.join(self.said))
        made = []

        def prepare(o, log=None):
            made.append(o)
            return {'overlay': str(o.out / 'overlay'), 'save': str(o.out / 'session-save.xml.gz')}
        rejoin.play_continue({'rejoin': r, 'run_dir': str(self.run)}, 'C:/o/native/x4lan_gate_64.dll', self.said.append,
                             prepare=prepare)
        self.assertEqual((made[0].milestone.name, made[0].out.name), ('c1-t18000.xml.gz', 'resync-t18000'))

    def test_live_the_word_after_the_notice_no_save_asked(self):
        any_save(self.run, '', 'c1-t1800', 1800)
        w = rejoin.play_watch(self.run, self.control, 0, self.said.append, clock=self.clock)
        hook = rejoin.play_hook(w)
        hook(1, '[X4LAN] LOBBY REQUEST RESTART')
        w.poll()
        self.assertEqual((w.phase, self.words()), ('restart', []))   # every client's notice first
        self.clock.now += rejoin.RESTART_TELL_S
        w.poll()
        self.assertEqual((w.phase, self.words()), ('ending', ['2:-:-:-']))   # no '1': nothing is saved
        hook(1, '[X4LAN] NATIVE_GATE SESSION_ENDED slot=p1 cause=resync reason=0')
        rejoin.play_relay_hook(w)('NATIVE_GATE RESYNC_END tick=1900 after_s=2 why=left at=x')
        w.poll()
        self.assertTrue(w.over())
        self.assertEqual(w.result()['tick'], 1800)
        self.assertFalse(list((self.run / 'saves' / 'player').glob('*')) if (self.run / 'saves' / 'player').exists() else [])

    def test_no_save_yet_says_so_and_the_save_it_started_from(self):
        w = rejoin.play_watch(self.run, self.control, 0, self.said.append, clock=self.clock)
        self.assertFalse(w.restart())
        self.assertEqual((w.phase, self.words()), ('play', []))
        self.assertIn('phase="none",text="There is no save of this game to restart from yet."', self.state())
        # a continued round: the save it continued is the one to restart from while the run has none
        before = any_save(Path(self.tmp.name) / 'before', 'player', 'desync-t500', 500, kind='player')
        w = rejoin.play_watch(self.run, self.control, 0, self.said.append, clock=self.clock, origin=before)
        self.assertTrue(w.restart())
        self.assertEqual(Path(w.saved['save']), before)
        self.assertIsNone(rejoin.origin_entry(Path(self.tmp.name) / 'nothing.xml.gz'))

    STOP = '[X4LAN] NATIVE_GATE SESSION_ENDED slot=p1 cause=stop reason=7 tick=0'

    def stopped_with_its_save_under_way(self):
        w = rejoin.play_watch(self.run, self.control, 0, self.said.append, clock=self.clock)
        w.client_line(1, self.STOP)
        return w, types.SimpleNamespace(milestone_pending=[{'local': True, 'name': 'stop-t0'}], zipping=lambda: False)

    def test_a_press_before_the_save_of_the_stop_is_home_waits_for_it(self):
        """27 Dec: a game stopped at step 0, its host pressed Restart 4 s later, the stop's save came home after 9 s: the
        press was answered 'no save' and lost, and the page took no other one for 30 s."""
        w, keeper = self.stopped_with_its_save_under_way()
        self.assertTrue(w.restart())
        self.assertFalse(w.restart())   # one press is enough
        for _ in range(3):
            self.clock.now += 2
            w.poll(keeper)
        self.assertTrue(w.busy())       # the round is held for it
        self.assertFalse((self.run / 'restart-state.lua').exists())   # no 'no save' for the page: it shows the press
        any_save(self.run, 'player', 'stop-t0', 0, kind='player')
        keeper.milestone_pending = []
        self.clock.now += 2
        w.poll(keeper)
        self.assertEqual((w.phase, w.saved['tick'], w.result()['restart']), ('ending', 0, True))
        self.assertIn('phase="restarting"', self.state())

    def test_a_press_whose_save_never_comes_is_answered_and_may_be_made_again(self):
        w, keeper = self.stopped_with_its_save_under_way()
        self.assertTrue(w.restart())
        self.clock.now += rejoin.STOP_SAVE_WAIT_S
        w.poll(keeper)
        self.assertEqual((w.phase, w.busy(), w.restarting), ('play', False, False))
        self.assertIn('phase="none",text="There is no save of this game to restart from yet."', self.state())
        keeper.milestone_pending = []
        self.assertTrue(w.restart())    # nothing under way: answered at the next look
        w.poll(keeper)
        self.assertEqual(w.phase, 'play')

    def test_a_resync_under_way_is_not_restarted_and_a_joiner_never(self):
        any_save(self.run, '', 'c1-t1800', 1800)
        w = rejoin.play_watch(self.run, self.control, 0, self.said.append, clock=self.clock)
        w.request(True)
        w.poll()
        self.assertEqual(w.phase, 'saving')
        self.assertFalse(w.restart())
        join = rejoin.Watch('join', self.run, 0, self.said.append, clock=self.clock)
        self.assertFalse(join.restart())

    def test_the_relay_not_told_in_a_live_game_keeps_it(self):
        any_save(self.run, '', 'c1-t1800', 1800)
        shown = []
        w = rejoin.Watch('host', self.run, 0, self.said.append, tell=lambda word: False, show=shown.append, clock=self.clock)
        self.assertTrue(w.restart())
        self.clock.now += rejoin.RESTART_TELL_S
        w.poll()
        self.assertEqual(w.phase, 'failed')
        self.assertIn('The restart did not happen', shown[-1]['text'])
        self.assertTrue(w.restart())   # may be asked again

    def test_the_session_config_names_the_state_file(self):
        from lockstep.launcher import session
        line = session.play_restart_line(self.run)
        self.assertTrue(line.startswith('X4LAN_CONFIG.native_gate_play_restart = "') and line.endswith('restart-state.lua"\n'))
        self.assertNotIn('\\', line)


# The file names of a real x4ls play round of a continued game (10 Dec live a1b, S3 kit: names only, no content): the
# round's run folder and the continued session's folder its --snapshot names (x4ls continue, milestone.prepare).
REAL_RUN = ('chat.log', 'desync-status.json', 'desyncs.log', 'errors.log', 'native-barrier.json', 'native-inputs.jsonl',
            'relay.log', 'relay-control.txt', 'restart-state.lua', 'summary.json', 'client1/engine-output.log',
            'client1/x4lan-census-0.txt', 'client1/installed/x4_lan_lab-config.lua', 'client2/engine-output.log',
            'client2/x4lan-census-0.txt', 'client2/installed/x4_lan_lab-config.lua')
REAL_SAVES = (('c1-t369', 1, '2026-12-10 18:35:55'), ('c2-t369', 2, '2026-12-10 18:35:55'))
REAL_CONTINUED = ('session.json', 'player-refs.txt', 'session-save.xml.gz', 'overlay/play-recipe.json', 'overlay.base/x')


def real_save(folder, name, tick, client=None, collected='2026-12-10 18:35:55', kind='periodic', snapshot=None,
              data=b'save'):
    """A save and its sidecar as periodic.Collector writes them (the sidecar's fields the restart reads). snapshot: the
    session save the session started from, as the sidecar's session (the continue's session.json) names it."""
    folder.mkdir(parents=True, exist_ok=True)
    (folder / f'{name}.xml.gz').write_bytes(data)
    data = {'format': savedgames.SIDECAR_FORMAT, 'kind': kind, 'sha256': 'ef' * 32, 'file': f'{name}.xml.gz',
            'name': name, 'milestone': None, 'tick': tick, 'collected': collected, 'verified': True, 'prepared': True,
            'session': {'players': 2, 'mode': 'coop', 'base_start': 'x4ep1_gamestart_terran1'},
            'recipe': {'kind': 'x4ls-play-recipe', 'open': [], 'players': 2}, 'names': {},
            'game': {'id': '0' * 15 + '2', 'name': 'X4 game', 'tick_hz': 30},
            'slots': {'1': {'walking': True}, '2': {'walking': False}}}
    if client is not None:
        data['client'] = client
    if snapshot is not None:
        import hashlib
        data['session']['snapshot'] = {'path': str(snapshot), 'sha256': 'aa' * 32, 'bytes': 4}
        data['overlay'] = str(Path(snapshot).parent / 'overlay')
        data['sha256'] = hashlib.sha256((folder / f'{name}.xml.gz').read_bytes()).hexdigest()
    (folder / f'{name}.json').write_text(json.dumps(data), encoding='utf-8')
    return folder / f'{name}.xml.gz'


class RealLayoutRestartTests(PlayResyncTests):
    """10 Dec live (S3 kit, x4ls play of a continued game): the host's /restart said 'There is no save of this game to
    restart from yet' twice: (a1) before any periodic save: the save the round was continued from was not found (the
    round's --snapshot is the continued session's session-save.xml.gz, no sidecar beside it: its continued-from.json names
    the save); (a1b) after a periodic save: RUN/saves/c1-t369.json was never looked at (the restart globbed sub-folders
    only). These fixtures are those folders' real file names."""

    def setUp(self):
        super().setUp()
        for name in REAL_RUN:
            (self.run / name).parent.mkdir(parents=True, exist_ok=True)
            (self.run / name).write_text('', encoding='utf-8')
        self.continued = Path(self.tmp.name) / 'private' / 's3a1b'
        for name in REAL_CONTINUED:
            (self.continued / name).parent.mkdir(parents=True, exist_ok=True)
            (self.continued / name).write_bytes(b'x')
        self.kept = real_save(Path(self.tmp.name) / 'saves-keep', 'c1-t18901', 18901, client=1,
                              collected='2026-12-10 16:22:00')
        (self.continued / 'continued-from.json').write_text(json.dumps({
            'milestone': str(self.kept), 'sidecar': str(self.kept.with_name('c1-t18901.json')), 'name': 'c1-t18901',
            'sha256': 'ef' * 32, 'kept_player': True, 'removed_players': [], 'slots': {}, 'flight': 'kept'}),
            encoding='utf-8')
        self.snapshot = self.continued / 'session-save.xml.gz'

    def periodic(self):
        saves = self.run / 'saves'
        for name, client, collected in REAL_SAVES:
            real_save(saves, name, 369, client=client, collected=collected)
        (saves / 'saves.jsonl').write_text('', encoding='utf-8')

    def test_a1_no_periodic_save_yet_the_continued_save(self):
        w = rejoin.play_watch(self.run, self.control, 0, self.said.append, clock=self.clock, origin=self.snapshot)
        self.assertTrue(w.restart())
        self.assertEqual((Path(w.saved['save']), w.saved['tick']), (self.kept, 18901))
        self.assertIn('restarts the game from c1-t18901.xml.gz', ' '.join(self.said))

    def test_a1b_the_periodic_save_of_the_round_the_host_clients_file(self):
        self.periodic()
        (self.run / 'saves' / 'c2-t369.json').write_text((self.run / 'saves' / 'c2-t369.json').read_text(
            encoding='utf-8').replace('18:35:55', '18:35:57'), encoding='utf-8')   # client 2's collected later
        self.assertEqual(rejoin.newest_save(self.run)['save'].name, 'c1-t369.xml.gz')
        self.assertEqual(rejoin.fallback_save(self.run)['save'].name, 'c1-t369.xml.gz')   # the resync's fallback too
        w = rejoin.play_watch(self.run, self.control, 0, self.said.append, clock=self.clock, origin=self.snapshot)
        w.tell_clients('play')
        self.assertIn('save={label="Autosave",tick=369', (self.run / rejoin.PLAY_STATE).read_text(encoding='utf-8'))
        self.assertTrue(w.restart())
        self.assertEqual(Path(w.saved['save']).name, 'c1-t369.xml.gz')
        # a desync save and a milestone of the run count as well (RUN/saves/player, RUN/saves/milestones)
        real_save(self.run / 'saves' / 'player', 'desync-t900', 900, kind='player')
        real_save(self.run / 'saves' / 'milestones', 'story-M2', 600, kind='milestone')
        self.assertEqual(rejoin.newest_save(self.run)['save'].name, 'desync-t900.xml.gz')
        self.assertEqual(rejoin.fallback_save(self.run, upto=800)['save'].name, 'story-M2.xml.gz')

    def test_a1_the_continued_save_is_a_renamed_copy(self):
        """10 Dec, the owner's kept saves: owner-<date>-t18901.xml.gz + .json, the sidecar still saying
        file=c1-t18901.xml.gz. The copy with the sidecar's own stem (or the file continued-from.json names) is the save
        when its bytes have the sidecar's sha256; another file of that name is not."""
        import hashlib
        keep = Path(self.tmp.name) / 'saves-keep'
        copy = keep / 'owner-20261210-t18901.xml.gz'
        self.kept.rename(copy)
        data = json.loads(self.kept.with_name('c1-t18901.json').read_text(encoding='utf-8'))
        self.kept.with_name('c1-t18901.json').unlink()
        data['sha256'] = hashlib.sha256(b'save').hexdigest()
        (keep / 'owner-20261210-t18901.json').write_text(json.dumps(data), encoding='utf-8')
        (self.continued / 'continued-from.json').write_text(json.dumps({
            'milestone': str(copy), 'sidecar': str(keep / 'owner-20261210-t18901.json'), 'name': 'c1-t18901',
            'sha256': data['sha256']}), encoding='utf-8')
        w = rejoin.play_watch(self.run, self.control, 0, self.said.append, clock=self.clock, origin=self.snapshot)
        self.assertTrue(w.restart())
        self.assertEqual((Path(w.saved['save']), w.saved['tick']), (copy, 18901))
        self.assertEqual(savedgames.entry(keep / 'owner-20261210-t18901.json')['save'], copy)   # the list sees it too
        # the sidecar's file is the continued one when it has the hash, even under a third name
        third = keep / 'moved.xml.gz'
        copy.rename(third)
        self.assertIsNone(savedgames.entry(keep / 'owner-20261210-t18901.json'))
        self.assertEqual(savedgames.entry(keep / 'owner-20261210-t18901.json', save=third)['save'], third)
        # a file of the right name with other bytes is not that save
        third.rename(copy)
        copy.write_bytes(b'another save')
        self.assertIsNone(savedgames.entry(keep / 'owner-20261210-t18901.json'))
        self.assertIsNone(rejoin.origin_entry(self.snapshot))

    def test_a_resynced_rounds_origin_and_a_gone_continued_save(self):
        later = real_save(Path(self.tmp.name) / 'old-run' / 'saves', 'c1-t2000', 2000, client=1)
        self.assertEqual(rejoin.origin_entry(later)['tick'], 2000)               # restart_origin: a save with its sidecar
        self.kept.unlink()
        said = []
        self.assertIsNone(rejoin.origin_entry(self.snapshot, said.append))
        self.assertIn('c1-t18901.xml.gz', ' '.join(said))
        (self.continued / 'continued-from.json').unlink()
        (self.continued / 'resumed-from.json').write_text(json.dumps({'save': str(later)}), encoding='utf-8')
        self.assertEqual(rejoin.origin_entry(self.snapshot)['tick'], 2000)       # x4ls resume's marker


class HostedRestartListTests(unittest.TestCase):
    """28 Dec, a played game: behind the host's /restart, '/restart -2' was refused, 'Only 1 save of this game'. A game
    hosted from the page has a run folder for each round, and its continued sessions lie in sessions/continue-*; each was
    made in a folder ...new-<time>, which the sidecars of its saves still name."""

    def setUp(self):
        import hashlib
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.tmp = Path(tmp.name)

        def session(key, save, data):
            folder = self.tmp / 'sessions' / key
            (folder / 'overlay').mkdir(parents=True)
            (folder / 'session-save.xml.gz').write_bytes(b'x')
            (folder / 'continued-from.json').write_text(json.dumps({
                'milestone': str(save), 'sidecar': str(save.with_name(save.name.split('.')[0] + '.json')),
                'sha256': hashlib.sha256(data).hexdigest()}), encoding='utf-8')
            return folder / 'session-save.xml.gz'

        def save(run, name, tick, key, minute, **more):   # as the sidecar says: the session's folder before its rename
            data = f'{run}-{tick}'.encode()
            made = real_save(self.tmp / run / 'saves' / ('player' if 'desync' in name else ''), name, tick, data=data,
                             collected=f'2026-12-28 18:{minute}:00', snapshot=self.tmp / 'sessions' / f'{key}.new-17' / 'session-save.xml.gz', **more)
            side = made.with_name(f'{name}.json')
            told = json.loads(side.read_text(encoding='utf-8'))
            side.write_text(json.dumps(dict(told, overlay=str(self.tmp / 'sessions' / key / 'overlay'))), encoding='utf-8')
            return made, data
        old = save('old', 'c1-t5000', 5000, 'gone', 10)
        self.first = session('continue-r-1', *old)                       # the saved game the host continued
        save('round1', 'c1-t2653', 2653, 'continue-r-1', 30, client=1)   # its autosave
        self.second = session('continue-r-2', *save('round1', 'g-desync-t4054', 4054, 'continue-r-1', 40, kind='player'))

    def saves(self, run, snapshot, **info):
        flow = types.SimpleNamespace(state=mock.Mock(), backend=None)
        start = types.SimpleNamespace(slot=1, host_slot=1, snapshot=snapshot, arm_at=0, overlay=None, open_slots=())
        watch = netlobby.rejoin_watch(flow, start, None, self.tmp / run, lambda text: None, {'players': 2, **info})
        return [e['tick'] for e in watch.saves()]

    def test_behind_a_restart_the_older_saves_stay_in_the_list(self):
        self.assertEqual(self.saves('round1', self.first), [4054, 2653, 5000])
        self.assertEqual(self.saves('round2', self.second, again=True), [4054, 2653, 5000])
        self.assertEqual(self.saves('round2', self.second), [4054])   # continued as a saved game: that save alone, as before


class RestartNowAndBackTests(unittest.TestCase):
    """10 Dec, the owner: "for /restart it should take a save immediately", "for /restart -1 or -2 it should go back a
    save", "no confirm step". The fixture is the real folder layout of an x4ls play game continued from a renamed kept
    copy, resynced IN PLACE once (the no-restart line: the first game's saves moved to RUN/saves/earlier-1/, the
    continued game's session save in RUN/resync-t900/ with its continued-from.json naming the save at its old place)."""

    words = PlayResyncTests.words
    tearDown = PlayResyncTests.tearDown

    def setUp(self):
        PlayResyncTests.setUp(self)
        import hashlib
        tmp = Path(self.tmp.name)
        keep = tmp / 'saves-keep'   # the owner's kept copy: renamed, its sidecar still naming c1-t18901.xml.gz
        self.kept = real_save(keep, 'owner-20261210-t18901', 18901, client=1, collected='2026-12-10 16:22:00',
                              snapshot=tmp / 'old' / 'session-save.xml.gz', data=b'kept')
        side = json.loads(keep.joinpath('owner-20261210-t18901.json').read_text(encoding='utf-8'))
        side['file'] = 'c1-t18901.xml.gz'
        keep.joinpath('owner-20261210-t18901.json').write_text(json.dumps(side), encoding='utf-8')
        first = tmp / 'private' / 's3'   # x4ls continue of the kept copy: the first game's session save
        first.mkdir(parents=True)
        (first / 'session-save.xml.gz').write_bytes(b'x')
        (first / 'continued-from.json').write_text(json.dumps({
            'milestone': str(self.kept), 'sidecar': str(keep / 'owner-20261210-t18901.json'), 'name': 'c1-t18901',
            'sha256': hashlib.sha256(b'kept').hexdigest()}), encoding='utf-8')
        saves = self.run / 'saves'
        for tick, minute in ((369, 30), (738, 40), (1107, 50)):   # the first game: periodic saves of both clients
            for k in (1, 2):
                real_save(saves, f'c{k}-t{tick}', tick, client=k, collected=f'2026-12-10 18:{minute}:0{k}',
                          snapshot=first / 'session-save.xml.gz', data=f'g1-{tick}'.encode())
        resync = real_save(saves / 'player', 'desync-t900', 900, kind='player', collected='2026-12-10 18:45:00',
                           snapshot=first / 'session-save.xml.gz', data=b'g1-900')
        second = self.run / 'resync-t900'   # the resync in place: its continue, then the first game's saves moved aside
        second.mkdir()
        (second / 'session-save.xml.gz').write_bytes(b'y')
        (second / 'continued-from.json').write_text(json.dumps({
            'milestone': str(resync), 'sidecar': str(resync.with_suffix('').with_suffix('.json')), 'name': 'desync-t900',
            'sha256': hashlib.sha256(b'g1-900').hexdigest()}), encoding='utf-8')
        archive = saves / 'earlier-1'
        for f in sorted(saves.iterdir()):
            if f.is_file() and f.name != 'saves.jsonl':
                archive.mkdir(exist_ok=True)
                f.replace(archive / f.name)
        (archive / 'player').mkdir()
        for f in sorted((saves / 'player').iterdir()):
            f.replace(archive / 'player' / f.name)
        self.second = second / 'session-save.xml.gz'
        for tick, minute in ((300, 55), (600, 58)):   # the continued game's own saves (its steps from 0 again)
            for k in (1, 2):
                real_save(saves, f'c{k}-t{tick}', tick, client=k, collected=f'2026-12-10 18:{minute}:0{k}',
                          snapshot=self.second, data=f'g2-{tick}'.encode())

    def ticks(self, saves):
        return [(e['save'].parent.name, e['tick']) for e in saves]

    def test_the_list_newest_first_one_per_step_back_to_the_kept_copy(self):
        w = rejoin.play_watch(self.run, self.control, 0, self.said.append, clock=self.clock, origin=self.second)
        self.assertTrue(w.origin_walk)
        self.assertEqual(self.ticks(w.saves()), [('saves', 600), ('saves', 300), ('player', 900), ('earlier-1', 738),
                                                ('earlier-1', 369), ('saves-keep', 18901)])
        self.assertEqual([e['save'].name for e in w.saves()][:2], ['c1-t600.xml.gz', 'c1-t300.xml.gz'])   # the host's copy
        self.assertEqual(w.saves()[-1]['save'], self.kept)   # the save the game was first continued from: the last
        # the first game alone (no resync yet): its saves, then the kept copy; never the older session's saves
        first = rejoin.game_saves(self.tmp.name + '/nothing', rejoin.origin_entry(self.kept), walk=False)
        self.assertEqual(self.ticks(first), [('saves-keep', 18901)])
        # x4ls play's restart_origin (the save named directly) walks the same way
        named = rejoin.play_watch(self.run, self.control, 0, self.said.append, clock=self.clock,
                                  origin=self.run / 'saves' / 'earlier-1' / 'player' / 'desync-t900.xml.gz')
        self.assertEqual(self.ticks(named.saves()), self.ticks(w.saves()))
        w.tell_clients('play')
        state = (self.run / rejoin.PLAY_STATE).read_text(encoding='utf-8')
        self.assertIn('saves={{label="Autosave",tick=600,hhmm="6:58 PM"', state)
        self.assertIn('count=6}', state)

    def test_a_later_games_save_of_that_name_is_not_the_continued_one(self):
        """continued-from.json names the continued save by its place and its hash. Steps count from 0 in every game, so
        the continued game may write a save of that very name where the continued one was before the archive moved it:
        the marker's hash tells them apart (an outside reading, 16 Dec: a marker taken without its own hash)."""
        archived = self.run / 'saves' / 'earlier-1' / 'player' / 'desync-t900.xml.gz'
        real_save(self.run / 'saves' / 'player', 'desync-t900', 900, kind='player', collected='2026-12-10 18:59:00',
                  snapshot=self.second, data=b'g2-900')   # the continued game's own split at step 900
        self.assertEqual(rejoin.origin_entry(self.second)['save'], archived)
        w = rejoin.play_watch(self.run, self.control, 0, self.said.append, clock=self.clock, origin=self.second)
        listed = [e['save'] for e in w.saves()]
        self.assertIn(archived, listed)
        self.assertEqual(listed[-1], self.kept)   # the save the game was first continued from: still the last

    def test_back_two_and_beyond_the_list(self):
        w = rejoin.play_watch(self.run, self.control, 0, self.said.append, clock=self.clock, origin=self.second)
        hook = rejoin.play_hook(w)
        hook(1, '[=ERROR=] 9.1 [X4LAN] LOBBY REQUEST RESTART|back=9')   # only 6: nothing happens, the host is told
        self.assertEqual((w.phase, self.words(), w.restarting), ('play', [], False))
        self.assertIn('text="Only 6 saves of this game: /restart -1 .. -6 (-1: 6:58 PM (step 600, ', (self.run / rejoin.PLAY_STATE)
                      .read_text(encoding='utf-8'))
        self.assertFalse(rejoin.Watch('join', self.run, 0, self.said.append, clock=self.clock).restart(2))   # host only
        hook(1, '[=ERROR=] 9.2 [X4LAN] LOBBY REQUEST RESTART|back=3')   # back into the first game: its resync save
        self.assertEqual((w.saved['save'].name, w.saved['tick'], w.phase), ('desync-t900.xml.gz', 900, 'restart'))
        self.assertIn('text="The host restarts the game from the save of 6:45 PM (step 900, ', (self.run / rejoin.PLAY_STATE)
                      .read_text(encoding='utf-8'))
        self.clock.now += rejoin.RESTART_TELL_S
        w.poll()
        self.assertEqual(self.words(), ['2:-:-:-'])   # no '1': nothing saved now
        hook(1, '[X4LAN] NATIVE_GATE SESSION_ENDED slot=p1 cause=resync reason=0')
        rejoin.play_relay_hook(w)('NATIVE_GATE RESYNC_END tick=700 after_s=2 why=left at=x')
        w.poll()
        self.assertEqual((w.result()['tick'], Path(w.result()['save']).parent.name), (900, 'player'))
        self.assertIn('/restart -3 of 6 saves', ' '.join(self.said))

    def test_restart_in_a_running_game_saves_now_and_continues_that_save(self):
        w = rejoin.play_watch(self.run, self.control, 0, self.said.append, clock=self.clock, origin=self.second)
        hook = rejoin.play_hook(w)
        hook(1, '[=ERROR=] 9.1 [X4LAN] LOBBY REQUEST RESYNC|restart')   # the chat's bare /restart: the resync's steps
        w.poll()
        self.assertEqual((self.words(), w.restart_now, w.restarting), (['1'], True, False))
        self.assertIn('typed /restart: the game is saved now', ' '.join(self.said))
        real_save(self.run / 'saves' / 'player', 'desync-t777', 777, kind='player', snapshot=self.second, data=b'g2-777')
        w.poll()
        self.assertEqual(self.words(), ['1', '2:-:-:-'])
        hook(1, '[X4LAN] NATIVE_GATE SESSION_ENDED slot=p1 cause=resync reason=0')
        rejoin.play_relay_hook(w)('NATIVE_GATE RESYNC_END tick=780 after_s=2 why=left at=x')
        w.poll()
        self.assertTrue(w.over())
        self.assertEqual((Path(w.result()['save']).name, w.result()['tick']), ('desync-t777.xml.gz', 777))
        # and the next round counts that save as this game's newest of the round before
        self.assertEqual(rejoin.origin_entry(Path(w.result()['save']))['tick'], 777)


class StopRestartLoopTests(unittest.TestCase):
    """10 Dec live a2 (dd862b4ee, X4LS_TEST_RESTART_AFTER_STOP=900:20): the host's restart after the stop was taken ('the
    session had ended: this PC continues it now'), then the round ended 'session over' with no 'rejoin' in its result and
    no continued round started: monitor_play returned for the over session while the Watch still waited RESTART_TELL_S
    in 'ending'. Here the launcher's own loop (session.monitor_play, fake X4 logs and time) runs from the session's end
    (error, as the rig's stop ends it) through the restart request to a result that x4ls play continues."""

    def test_an_ended_session_waits_for_the_restart_and_hands_its_save_on(self):
        from lockstep.launcher import profile, session

        class Proc:
            pid, returncode = 11, None

            def poll(self):
                return self.returncode
        with tempfile.TemporaryDirectory() as tmp:
            run_dir, docs = Path(tmp) / 'run', Path(tmp) / 'docs'
            run_dir.mkdir()
            real_save(run_dir / 'saves', 'c1-t358', 358, client=1)
            real_save(run_dir / 'saves', 'c2-t358', 358, client=2)
            clients, logs = [], {}
            for k in (1, 2):
                pid = profile.PROFILES[k - 1]
                (docs / str(pid)).mkdir(parents=True)
                logs[k] = docs / str(pid) / f'x4ls-c{k}.log'
                logs[k].write_text('', encoding='utf-8')
                clients.append((k, pid, Proc()))
            control = run_dir / 'relay-control.txt'
            control.write_text('', encoding='ascii')
            clock, said = Clock(), []
            watch = rejoin.play_watch(run_dir, control, 0, said.append, clock=clock)
            watch.after_stop = rejoin.AfterStop(20, clock=clock)
            steps = [0]

            def end():
                for k in (1, 2):
                    with logs[k].open('a', encoding='utf-8') as f:
                        f.write(f'[X4LAN] NATIVE_GATE STOP_TEST tick=900 kind=stop slot={k}\n'
                                f'[X4LAN] NATIVE_GATE SESSION_ENDED slot=p{k} cause=error reason=0 tick=900\n')

            def sleep(_):
                steps[0] += 1
                self.assertLess(steps[0], 60, 'monitor_play never returned')
                if steps[0] == 2:
                    end()
                clock.now += 2
            keep = session.time.sleep, profile.documents
            session.time.sleep, profile.documents = sleep, (lambda: docs)
            try:
                o = session.Options(clients=2, overlay=Path(tmp), tick_hz=30, play=True, close_when_over=True)
                o.rejoin, o.client_hook, o.relay_hook = watch, rejoin.play_hook(watch), rejoin.play_relay_hook(watch)
                result = session.monitor_play(o, run_dir, None, clients, said.append)
            finally:
                session.time.sleep, profile.documents = keep
            self.assertEqual(result['ended'], 'restart after a desync', said)
            self.assertEqual((Path(result['rejoin']['save']).name, result['rejoin']['tick']), ('c1-t358.xml.gz', 358))
            self.assertIn('The game cannot be saved any more', (run_dir / rejoin.PLAY_STATE).read_text(encoding='utf-8'))
            made = []

            def prepare(opts, log=None):   # x4ls play's next round (launcher __main__: while result's rejoin has a save)
                made.append(opts)
                return {'overlay': str(opts.out / 'overlay'), 'save': str(opts.out / 'session-save.xml.gz')}
            rejoin.play_continue({**result, 'run_dir': str(run_dir)}, 'C:/o/native/x4lan_gate_64.dll', said.append,
                                 prepare=prepare)
            self.assertEqual((made[0].milestone.name, made[0].out.name), ('c1-t358.xml.gz', 'resync-t358'))


class StopRestartHookTests(unittest.TestCase):
    """The rig's restart after a stop (X4LS_TEST_RESTART_AFTER_STOP='T:S'): a scripted chat op does not run once the
    session stopped, so the launcher stops every gate at step T and asks the host's restart S s after the stop with
    the row the ended page's button writes."""

    def test_form_config_line_and_timing(self):
        from lockstep.launcher import session
        self.assertIsNone(rejoin.test_restart_after(''))
        self.assertEqual(rejoin.test_restart_after('600:20'), (600, 20.0))
        for bad in ('600', '0:5', 'x:5', '600:-1'):
            with self.assertRaises(SystemExit):
                rejoin.test_restart_after(bad)
        self.assertEqual(session.test_restart_tail('600:20'),
                         "X4LAN_CONFIG.native_gate_stop_test = {tick = 600, kind = 'stop'}\n")
        self.assertEqual(session.test_restart_tail(''), '')
        clock = Clock()
        hook = rejoin.AfterStop(20, clock)
        self.assertFalse(hook.due(False))
        self.assertTrue(hook.held())
        self.assertFalse(hook.due(True))          # the stop seen: 20 s from now
        clock.now += 19
        self.assertFalse(hook.due(True))
        clock.now += 1
        self.assertTrue(hook.due(True))
        self.assertFalse(hook.held())
        self.assertFalse(hook.due(True))          # once
        self.assertIsNone(rejoin.AfterStop.from_env(text=''))
        over = rejoin.AfterStop.session_over
        self.assertTrue(over({1: 'error', 2: 'error'}, {1: 'error', 2: 'error'}))   # nr7b1: the rig's stop ended as 'error'
        self.assertTrue(over({1: 'stop'}, {1: 1}))
        self.assertTrue(over({}, {2: 155}))
        self.assertFalse(over({1: 'resync'}, {}))
        self.assertFalse(over({}, {}))

    def test_its_row_restarts_through_the_play_hook(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        run = Path(tmp.name)
        control = run / 'relay-control.txt'
        control.write_text('', encoding='ascii')
        real_save(run / 'saves', 'c1-t369', 369, client=1)
        said = []
        w = rejoin.play_watch(run, control, 0, said.append, clock=Clock())
        hook = rejoin.play_hook(w)
        hook(1, '[X4LAN] NATIVE_GATE SESSION_ENDED slot=p1 cause=stop reason=1 tick=600 text=x')
        hook(1, rejoin.AfterStop.LINE)
        self.assertEqual(w.phase, 'restart')
        self.assertEqual(Path(w.saved['save']).name, 'c1-t369.xml.gz')


class RequestTests(unittest.TestCase):
    def test_restart_from_the_page_and_the_chat(self):
        request = netplay.parse_request('RESTART')
        self.assertEqual(request.kind, 'RESTART')
        self.assertEqual(netplay.request_text(request), 'RESTART')
        got = []

        class W:
            def restart(self, back=None):
                got.append(('restart', back))
                return True
        flow = netplay.Flow.__new__(netplay.Flow)
        flow.session_info = {'rejoin_watch': W()}
        flow.log = got.append
        flow.job = None
        flow.dispatch(request)
        back = netplay.parse_request('RESTART|back=2')   # /restart -2 (a field added to the row: RESTART alone as before)
        self.assertEqual((back.kind, back.index, netplay.request_text(back)), ('RESTART', 2, 'RESTART|back=2'))
        flow.dispatch(back)
        for bad in ('RESTART|back=0', 'RESTART|back=-1', 'RESTART|back=x', 'RESTART|2', 'RESTART|back=12345'):
            self.assertIsNone(netplay.parse_request(bad), bad)
        flow.session_info = {}
        flow.dispatch(request)
        self.assertEqual(got, [('restart', None), ('restart', 2), 'netplay: RESTART without a running session'])

    def test_resync_and_its_cancel(self):
        for text, on in (('RESYNC', True), ('RESYNC|cancel', False)):
            request = netplay.parse_request(text)
            self.assertEqual((request.kind, request.on), ('RESYNC', on))
            self.assertEqual(netplay.request_text(request), text)
        self.assertIsNone(netplay.parse_request('RESYNC|now'))
        request = netplay.parse_request('RESYNC|offer')   # the host's 'Restart from that save' (/resync earlier)
        self.assertEqual((request.kind, request.on, request.text), ('RESYNC', True, 'offer'))
        self.assertEqual(netplay.request_text(request), 'RESYNC|offer')

    def test_the_flow_hands_it_to_the_running_sessions_watch(self):
        got = []

        class W:
            def request(self, on, restart=False, joining=False):
                got.append(on if not restart else 'restart')

            def take_offer(self):
                got.append('offer')
                return True
        flow = netplay.Flow.__new__(netplay.Flow)
        flow.session_info = {'rejoin_watch': W()}
        flow.log = lambda text: None
        flow.job = None
        flow.dispatch(netplay.parse_request('RESYNC'))
        flow.dispatch(netplay.parse_request('RESYNC|cancel'))
        flow.dispatch(netplay.parse_request('RESYNC|offer'))
        flow.dispatch(netplay.parse_request('RESYNC|restart'))   # the host's bare /restart: the resync's steps
        self.assertEqual(got, [True, False, 'offer', 'restart'])
        self.assertEqual(netplay.request_text(netplay.parse_request('RESYNC|restart')), 'RESYNC|restart')



class ProgressLineTests(unittest.TestCase):
    def test_the_launchers_minute_line_says_whether_the_steps_differ_now(self):
        """11 Dec: 'desync since tick 577 (1 ticks)' every minute of a game that was in sync again from step 578."""
        from lockstep.launcher import session
        with tempfile.TemporaryDirectory() as tmp:
            run = Path(tmp)
            (run / 'relay.log').write_text('NATIVE_GATE tick=4000 failure=none done=False first_mismatch=577 mismatches=1\n')
            (run / 'desync-status.json').write_text(json.dumps({'diverged_now': False}))
            line = session.progress(run, 30, time.time() - 200)
            self.assertTrue(line.endswith(', 1 tick(s) differed since tick 577; equal now'), line)
            (run / 'desync-status.json').write_text(json.dumps({'diverged_now': True}))
            self.assertTrue(session.progress(run, 30, time.time() - 200).endswith('; they differ now'))
            (run / 'relay.log').write_text('NATIVE_GATE tick=4000 failure=none done=False\n')
            self.assertTrue(session.progress(run, 30, time.time() - 200).endswith(', in sync'))

class RetagAndStaleRejoinRegressionTests(unittest.TestCase):
    """20 Dec live regression tests:
    1) retag_periodic updates a save's sha256 after Watch picked the save; both Watch.result() and savedgames.find()
       must still resolve it so Restart never fails with 'This saved game is not on this PC any more'.
    2) Cancelling or returning to the Multiplayer page after a resync round clears stale rejoin/auto_start/start_after
       so a subsequent manual Continue waits in the lobby normally instead of auto-starting alone."""

    def test_retagged_save_id_resolves_in_watch_result_and_savedgames_find(self):
        from lockstep.launcher import savedgames
        with tempfile.TemporaryDirectory() as tmp:
            runs = Path(tmp) / 'runs'
            run = runs / '20261220-214839-lobby1'
            save_path = real_save(run / 'saves', 'c1-t39719', 39719, client=1)
            sidecar = save_path.with_name('c1-t39719.json')
            before = savedgames.entry(sidecar)
            self.assertIsNotNone(before)
            old_sha = before['sha256']
            old_id = before['id']

            control = run / 'relay-control.txt'
            control.write_text('', encoding='ascii')
            w = rejoin.play_watch(run, control, 0, lambda _: None, clock=Clock())
            w.saved = before

            # Simulate retag_periodic rewriting sidecar sha256 to the retagged .xml.gz hash while preserving xml_sha256
            new_sha = '5a606301674c80ddf9f9114095242578ca43c24900f321d44530e844c55547ae'
            data = json.loads(sidecar.read_text(encoding='utf-8'))
            data.update(xml_sha256=old_sha, sha256=new_sha)
            sidecar.write_text(json.dumps(data, indent=1, sort_keys=True) + '\n', encoding='utf-8')

            # Watch.result() re-reads the sidecar and emits the fresh post-retag save_id
            res = w.result()
            self.assertEqual(res['save_id'], new_sha[:16])

            # savedgames.find() and game_of() resolve BOTH the new id and the pre-retag xml_sha256 id
            self.assertEqual(savedgames.find(runs, new_sha[:16])['save'], save_path)
            self.assertEqual(savedgames.find(runs, old_id)['save'], save_path)
            self.assertIsNotNone(savedgames.game_of(runs, old_id))

    def test_cancel_and_to_page_clear_stale_resync_auto_start(self):
        import dataclasses
        from lockstep.launcher import netlobby
        cfg = netplay.FlowConfig(kit=None, release='test', auto_start=True, start_after=45, rejoin={'role': 'host', 'parked': [2]})
        flow = netplay.Flow.__new__(netplay.Flow)
        flow.config = cfg
        flow.job = None
        flow.mods_stop = threading.Event()
        flow.restarting = False
        flow.handover = None
        flow.handover_before = None
        flow.copy_text = ''
        flow.state = netplay.State()
        flow.state.set('error', ['it ended'])
        flow.state.stick(mods_ask={'key': 'k'})
        flow.idle = lambda *a: None
        flow.log = lambda _: None
        flow.cancel()
        self.assertNotIn('mods_ask', flow.state.fields)   # nobody asks about the mods of a game that was left
        self.assertIsNone(cfg.rejoin)
        self.assertFalse(cfg.auto_start)
        self.assertEqual(cfg.start_after, 0)

        # Back to the Multiplayer page (to_page) also resets auto_start/start_after when leaving a resync round
        @dataclasses.dataclass
        class Opts:
            request: str = ''
            auto: str = ''
            page_first: bool = False
            restarted: str = ''
            rejoin: dict | None = None
            auto_start: bool = False
            start_after: int = 0
            player_closes: bool = True

        o = Opts(rejoin={'role': 'host', 'parked': [2]}, auto_start=True, start_after=45)
        nxt = netlobby.next_round_options(o, {'to_page': True, 'inplace': True}, log=lambda _: None)
        self.assertIsNotNone(nxt)
        self.assertIsNone(nxt.rejoin)
        self.assertFalse(nxt.auto_start)
        self.assertEqual(nxt.start_after, 0)


if __name__ == '__main__':
    unittest.main()
