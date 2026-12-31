"""The host's press and its own save (src/lockstep/launcher/rejoin.py PRESSED; 19 Dec, the owner's game: two presses
stuck in 'saving' for 104 s). X4 saves at the press; the launcher's session loop that collects the save was held (about
70 s there), so the press's save was collected BEFORE the launcher entered 'saving', which then took it for the old one
and waited for a newer one that never came. Synthetic: no X4, no relay (the rows as the owner's host client wrote them)."""
import os
import sys
import tempfile
import unittest
from pathlib import Path
from unittest import mock

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / 'src'))
sys.path.insert(0, str(Path(__file__).resolve().parent))
from lockstep.launcher import rejoin  # noqa: E402
from test_launcher_rejoin import Clock, desync_save  # noqa: E402

ROW = '[=ERROR=] 1979.93 [X4LAN] NATIVE_GATE '
PRESS_1 = ROW + 'RESYNC_PRESSED slot=1 insync=false at=425'
ASKED_1 = ROW + 'DESYNC_SAVE asked slot=1 ok=true first=1 at=426'
SAVED_1 = ROW + 'PLAYER_SAVE saved name=desync-t549 tick=549 file=save_desync.xml.gz bytes=50142221 sha256=ad ms=2134'
PRESS_2 = ROW + 'RESYNC_PRESSED slot=1 insync=false at=1370'
ASKED_2 = ROW + 'DESYNC_SAVE asked slot=1 ok=true first=1 at=1371'
SAVED_2 = ROW + 'PLAYER_SAVE saved name=desync-t1483 tick=1483 file=save_desync.xml.gz bytes=50380880 sha256=94 ms=2'
# the rows of a save put off while player 1 is in the spacesuit, as the probe writes them (test_native_gate_milestones_probe
# feeds the probe's own ones to the launcher)
PUT_OFF = ROW + 'PLAYER_SAVE postponed name=desync-t564 tick=564 why=player1_in_suit retry=584 at=539'
PUT_OFF_STILL = ROW + 'WARN PLAYER_SAVE postponed name=desync-t3564 why=player1_in_suit retry=3584 waits=150 at=3539'
DROPPED_2 = ROW + 'PLAYER_SAVE dropped name=desync slot=1 why=one_on_its_way at=1372'
ARMED = ROW + 'PLAYER_SAVE armed name=desync-t12001 tick=12001 at=11976'
SAVED = ROW + 'PLAYER_SAVE saved name=desync-t12001 tick=12001 file=save_desync.xml.gz bytes=50380880 sha256=94 ms=2134'


# a slow game (25 Dec, 2.7 steps a second): its save is agreed at once and due 96 steps on
AGREED = ROW + ('PLAYER_SAVE reached name=desync slot=1 file=desync age=61.766666412353516 due=1888 save=1948 at=1852')
ARMED_SLOW = ROW + 'PLAYER_SAVE armed name=desync-t1948 tick=1948 at=1946'
SAVED_SLOW = ROW + 'PLAYER_SAVE saved name=desync-t1948 tick=1948 file=save_desync.xml.gz bytes=50380880 sha256=94 ms=2134'


class PressSaveTests(unittest.TestCase):
    def setUp(self):
        env = mock.patch.dict(os.environ)
        env.start()
        self.addCleanup(env.stop)
        for name in (rejoin.SWITCH, rejoin.RIG_SWITCH):
            os.environ.pop(name, None)
        self.saved_history = list(rejoin.HISTORY)
        rejoin.HISTORY[:] = []
        self.addCleanup(lambda: rejoin.HISTORY.__setitem__(slice(None), self.saved_history))
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.run = Path(tmp.name) / 'run'
        self.run.mkdir()
        self.words, self.shown, self.lines = [], [], []
        self.clock = Clock()
        kept = rejoin.RESYNC_T0[0]
        rejoin.RESYNC_T0[0] = None   # no resync left running by an earlier test
        self.addCleanup(rejoin.RESYNC_T0.__setitem__, 0, kept)

    def watch(self):
        def told(word):
            self.words.append(word)
            return True
        w = rejoin.Watch('host', self.run, self.clock() - 600, self.lines.append, tell=told,
                         where=lambda: rejoin.where_word('', 47861, ['192.0.2.21']), show=self.shown.append,
                         own_relay=True, clock=self.clock)
        w.client_line(1, ROW + 'SYNCVIEW_OUT first=1 compared=20 mismatches=19 diverged=true')
        w.poll()
        desync_save(self.run, tick=189)                                    # the split's own save, collected
        w.poll()
        self.assertEqual((w.phase, self.words), ('off', []))
        return w

    def test_the_press_save_collected_before_saving_is_the_press_own(self):
        """The owner's race: the request is seen at once (the page's thread), the session loop is held 23 s (it saw no
        line and polled nothing); when it runs again it reads the press's rows, collects the press's save, THEN enters
        'saving': the resync goes on with that save (unfixed: it waited for a newer one, then offered it as 'earlier')."""
        w = self.watch()
        w.request(True)                                                     # 17:08:08 the page asks RESYNC
        self.clock.now += 23                                                # the session loop held (no line, no poll)
        for line in (PRESS_1, ASKED_1, SAVED_1):
            w.client_line(1, line)
        desync_save(self.run, tick=549)                                     # collected in the same loop turn
        w.poll()                                                            # 17:08:31: 'saving' entered now
        w.poll()
        self.assertEqual(self.words[0], '1')
        self.assertEqual(self.words[-1][:1], '2', self.lines)               # the end word: the press's own save
        self.assertEqual(w.saved['tick'], 549)
        self.assertNotIn('earlier save', '\n'.join(self.lines))

    def test_two_presses_in_the_held_loop_take_the_newest_press_save(self):
        """Both of the owner's presses fell into the held loop: the newest press's save (t1483) is the resync's."""
        w = self.watch()
        w.request(True)
        self.clock.now += 23
        w.request(True)                                                     # 17:08:31 the second press, still 'play'
        for line in (PRESS_1, ASKED_1, SAVED_1, PRESS_2, ASKED_2, SAVED_2):
            w.client_line(1, line)
        desync_save(self.run, tick=549)
        desync_save(self.run, tick=1483)
        for _ in range(3):
            w.poll()
        self.assertEqual(self.words[0], '1')
        self.assertEqual(self.words[-1][:1], '2', self.lines)
        self.assertEqual(w.saved['tick'], 1483)

    def test_an_older_press_save_is_not_a_new_press_own(self):
        """A press cancelled, then a new press whose row is not read yet: the older press's save is not taken; the new
        press's save is, once its row and its save are here."""
        w = self.watch()
        w.client_line(1, PRESS_1)
        w.request(True)
        w.poll()
        self.assertEqual((w.phase, self.words), ('saving', ['1']))
        w.request(False)                                                    # the host's Cancel
        w.poll()
        self.assertEqual((w.phase, self.words[-1]), ('cancelled', '0'))
        for line in (ASKED_1, SAVED_1):
            w.client_line(1, line)
        desync_save(self.run, tick=549)                                     # the first press's save, after its cancel
        w.request(True)                                                     # the second press; its row not read yet
        w.poll()
        w.poll()
        self.assertEqual((w.phase, self.words[-1]), ('saving', '1'))        # t549 is not this press's
        for line in (PRESS_2, ASKED_2, SAVED_2):
            w.client_line(1, line)
        desync_save(self.run, tick=1483)
        w.poll()
        self.assertEqual(self.words[-1][:1], '2', self.lines)
        self.assertEqual(w.saved['tick'], 1483)

    def test_a_save_that_never_comes_lets_the_press_go_with_the_true_line(self):
        """The press's row was seen, X4 asked the save and never said a word of it: after SAVE_WORD_S the press is let
        go (the relay's '0': every player's page and chat), the host's line says what is true, and the next press works
        at once (unfixed: 'saving' for SAVE_WAIT_S, 180 s, and the joiners' /resync refused all that time)."""
        w = self.watch()
        w.client_line(1, PRESS_1)
        w.client_line(1, ASKED_1)
        w.request(True)
        w.poll()
        self.assertEqual((w.phase, self.words), ('saving', ['1']))
        self.clock.now += rejoin.SAVE_WORD_S - 1
        w.poll()
        self.assertEqual((w.phase, self.words), ('saving', ['1']))
        self.clock.now += 2
        w.poll()
        self.assertEqual((w.phase, self.words), ('failed', ['1', '0']))
        self.assertLessEqual(rejoin.SAVE_WORD_S, 45)                        # well before the owner's 104 s
        text = self.shown[-1]['text']
        self.assertIn("the host's game did not finish its save", text)
        self.assertIn('Press Resync', text)
        self.assertNotIn('refused', text)
        w.client_line(1, PRESS_2)                                           # the next press
        w.request(True)
        w.poll()
        self.assertEqual((w.phase, self.words[-1]), ('saving', '1'))
        for line in (ASKED_2, SAVED_2):
            w.client_line(1, line)
        desync_save(self.run, tick=1483)
        w.poll()
        self.assertEqual(self.words[-1][:1], '2')
        self.assertEqual(w.saved['tick'], 1483)

    def put_off_press(self):
        """A press whose save the game puts off: player 1 is out in the spacesuit."""
        w = self.watch()
        for line in (PRESS_1, ASKED_1, PUT_OFF):
            w.client_line(1, line)
        w.request(True)
        w.poll()
        self.assertEqual((w.phase, self.words), ('saving', ['1']))
        return w

    def wait(self, w, seconds):
        for _ in range(seconds // 2):
            self.clock.now += 2
            w.poll()

    def test_a_press_in_the_spacesuit_holds_until_player_1_is_back_in_a_ship(self):
        """24 Dec, a player's report: the host pressed Resync in their spacesuit; the game said 'the resync starts when you
        are back in a ship', the launcher let the press go 30 s later (unfixed: 'failed' here, and 180 s at the latest).
        It waits as long as the game puts the save off, says why, and goes on with the save made at last."""
        w = self.put_off_press()
        text = self.shown[-1]['text']
        self.assertIn('player 1 is out in the spacesuit', text)
        self.assertIn('back in a ship', text)
        self.assertIn('Cancel', text)
        self.wait(w, 400)                                                   # past every bound of a save under way
        self.assertGreater(400, max(rejoin.SAVE_WORD_S, rejoin.SAVE_FALLBACK_S, rejoin.SAVE_WAIT_S))
        w.client_line(1, PUT_OFF_STILL)
        self.wait(w, 20)
        self.assertEqual((w.phase, self.words), ('saving', ['1']), self.lines)
        self.assertEqual(sum('puts the resync' in line for line in self.lines), 1)   # said once
        w.client_line(1, ARMED)                                             # back in a ship: the save is made now
        self.wait(w, rejoin.SAVE_WORD_S - 4)                                # ...and has its own time from here
        self.assertEqual((w.phase, self.words), ('saving', ['1']), self.lines)
        w.client_line(1, SAVED)
        desync_save(self.run, tick=12001)
        w.poll()
        self.assertEqual(self.words[-1][:1], '2', self.lines)
        self.assertEqual(w.saved['tick'], 12001)

    def test_a_press_holds_while_the_owners_hand_their_sectors_over(self):
        """25 Dec, live: with sectors shared the save came 1,690 steps after the press, and this launcher had called the
        restart off after 30 s."""
        desync_save(self.run, tick=189)                                     # an earlier save: not offered, it costs play
        w = self.watch()
        for line in (PRESS_1, ASKED_1, PUT_OFF.replace('player1_in_suit', 'sectors')):
            w.client_line(1, line)
        w.request(True)
        w.poll()
        self.wait(w, 240)                                                   # 1,690 steps on a slow PC
        self.assertEqual((w.phase, self.words), ('saving', ['1']), self.lines)
        self.assertTrue([line for line in self.lines if 'parts of the world' in line], self.lines)
        self.assertFalse(w.offer, self.lines)
        w.client_line(1, ARMED)
        w.client_line(1, SAVED)
        desync_save(self.run, tick=12001)
        w.poll()
        self.assertEqual((self.words[-1][:1], w.saved['tick']), ('2', 12001), self.lines)

    def test_a_press_whose_sectors_do_not_come_together_is_let_go_at_once(self):
        """The game itself calls it off after a minute, on every PC (its save's row says so), and goes on as it was."""
        w = self.watch()
        for line in (PRESS_1, ASKED_1, PUT_OFF.replace('player1_in_suit', 'sectors')):
            w.client_line(1, line)
        w.request(True)
        w.poll()
        self.wait(w, 58)
        self.assertEqual((w.phase, self.words), ('saving', ['1']), self.lines)
        w.client_line(1, ROW + 'ERROR PLAYER_SAVE_FAILED name=desync-t12001 tick=12001 state=off why=sectors retry=0 tries=0 at=13200')
        w.poll()
        self.assertEqual((w.phase, self.words), ('failed', ['1', '0']), self.lines)
        self.assertIn('did not come together within a minute', self.shown[-1]['text'])
        self.assertIn('Press Resync', self.shown[-1]['text'])
        self.assertNotIn('refused', self.shown[-1]['text'])

    def slow_press(self, manual=True):
        w = self.watch()
        for line in (PRESS_2, ASKED_2) if manual else (ASKED_2,):
            w.client_line(1, line)
        if manual:
            w.request(True)
        else:
            w.desync = 1300
        w.poll()
        w.client_line(1, AGREED)
        self.assertEqual((w.phase, self.words), ('saving', ['1']), self.lines)
        return w

    def test_a_slow_game_has_the_time_its_steps_take(self):
        """A game at 2.7 steps a second: its save was due 35 s after the press, and the press was let go after 30."""
        w = self.slow_press()
        self.wait(w, 36)
        self.assertEqual((w.phase, self.words), ('saving', ['1']), self.lines)
        self.assertEqual(self.shown[-1]['text'], rejoin.TEXT['save_slow'])
        self.assertEqual(sum('runs slowly' in line for line in self.lines), 1)   # said once
        w.client_line(1, ARMED_SLOW)
        self.wait(w, rejoin.SAVE_WORD_S - 4)                                # the writing has its own time
        self.assertEqual((w.phase, self.words), ('saving', ['1']), self.lines)
        w.client_line(1, SAVED_SLOW)
        desync_save(self.run, tick=1948)
        w.poll()
        self.assertEqual((self.words[-1][:1], w.saved['tick']), ('2', 1948), self.lines)

    def test_a_split_in_a_slow_game_takes_no_older_save_while_its_own_is_on_the_way(self):
        """Without a press an older save was taken after SAVE_FALLBACK_S: at one step a second before the save was due."""
        desync_save(self.run, tick=189)
        w = self.watch()
        w.before = 189
        w.phase, w.desync, w.since = 'saving', 1300, self.clock()
        w.client_line(1, ASKED_2)
        w.client_line(1, AGREED)
        with mock.patch.object(rejoin, 'fallback_save') as older:
            for step in range(1862, 1942, 10):                              # a row every ten steps
                self.wait(w, 12)
                w.client_line(1, ROW + f'CENSUS tick={step} rows=2')
            older.assert_not_called()

    def test_a_game_that_stands_still_on_the_way_to_its_save_lets_the_press_go(self):
        """No row names a newer step for a minute: then the wait of any press."""
        w = self.slow_press()
        self.wait(w, 20)
        w.client_line(1, ROW + 'CENSUS tick=1853 rows=2')
        self.wait(w, rejoin.STEP_GAP_S)
        self.assertEqual(w.phase, 'saving', self.lines)
        self.wait(w, rejoin.SAVE_WORD_S + 4)
        self.assertEqual((w.phase, self.words), ('failed', ['1', '0']))

    def test_as_long_as_steps_come_the_save_is_waited_for(self):
        w = self.slow_press()
        for step in range(1862, 1948, 10):                                  # one step in four seconds
            self.wait(w, 40)
            w.client_line(1, ROW + f'CENSUS tick={step} rows=2')
        self.assertEqual((w.phase, self.words), ('saving', ['1']), self.lines)
        w.client_line(1, ROW + 'CENSUS tick=1948 rows=2')                   # there: now it has the time of any save
        self.wait(w, rejoin.SAVE_WORD_S + 4)
        self.assertEqual((w.phase, self.words), ('failed', ['1', '0']))

    def test_a_slow_game_with_shared_sectors_has_the_sectors_word_on_the_page(self):
        """The players' sectors are put together on the way there: Cancel is refused by then, so the page does not name it."""
        w = self.slow_press()
        w.client_line(1, ROW + 'SECTOR_SAVES shut at=1853 at_once=1 check=short')
        self.wait(w, 60)
        self.assertEqual((w.phase, self.words), ('saving', ['1']), self.lines)
        self.assertFalse([s for s in self.shown if s.get('text') == rejoin.TEXT['save_slow']])

    def test_a_game_at_full_speed_is_told_nothing_of_it(self):
        w = self.slow_press()
        self.wait(w, 4)
        for line in (ARMED_SLOW, SAVED_SLOW):
            w.client_line(1, line)
        desync_save(self.run, tick=1948)
        w.poll()
        self.assertEqual(self.words[-1][:1], '2', self.lines)
        self.assertFalse([s for s in self.shown if s.get('text') == rejoin.TEXT['save_slow']])

    def test_the_earlier_save_offered_in_the_spacesuit_does_not_hide_that_the_resync_goes_on_by_itself(self):
        """The report's host took the offered save after a minute in the suit and lost the play since: the offer says what
        to do instead (it said 'wait, it is tried again every second')."""
        desync_save(self.run, tick=189)                                     # the split's save, before the press
        w = self.put_off_press()
        self.wait(w, rejoin.SAVE_FALLBACK_S + 10)
        shown = self.shown[-1]
        self.assertEqual((w.phase, shown['offer']['tick']), ('saving', 189))
        for words in (shown['text'], shown['news']):
            self.assertIn('goes on by itself once player 1 is back in a ship', words)
            self.assertIn('no play is lost', words)
            self.assertNotIn('every second', words)
        w.client_line(1, SAVED)                                             # home after all: this save, not the offered one
        desync_save(self.run, tick=12001)
        w.poll()
        self.assertEqual(w.saved['tick'], 12001)

    def test_a_put_off_save_that_never_comes_after_all_lets_the_press_go(self):
        """Back in a ship, the save armed and then no word of it: let go as any press, SAVE_WORD_S from there."""
        w = self.put_off_press()
        self.wait(w, 100)
        w.client_line(1, ARMED)
        self.wait(w, rejoin.SAVE_WORD_S + 4)
        self.assertEqual((w.phase, self.words), ('failed', ['1', '0']))

    def test_a_host_who_leaves_the_game_while_the_save_is_put_off_can_restart_at_once(self):
        """24 Dec, the test game ssg1: the save waited for player 1 in the spacesuit, the host left by X4's own exit, and the
        page's Restart was refused ('running') until the launcher was closed: a save put off runs out by nothing."""
        host, game = 'the host left the game before it was saved', 'the game ended before it was saved'
        for row, why in ((ROW + 'MP_MENU_AT_START the game was left: the page offers Back to the Multiplayer page', host),
                         (ROW + 'SESSION_ENDED slot=p1 cause=leave reason=0 tick=700 text=You left the game.', host),
                         (ROW + 'SESSION_ENDED slot=p1 cause=stop reason=145 tick=700 text=The game stopped.', game)):
            with self.subTest(row=row):
                del self.words[:], self.shown[:], self.lines[:]
                desync_save(self.run, tick=189)                             # the game's last save, before the press
                w = self.put_off_press()
                self.wait(w, 30)
                self.assertEqual((w.phase, w.restart()), ('saving', False)) # still in the game: the resync goes on
                w.client_line(1, row)
                w.poll()
                self.assertEqual((w.phase, self.words), ('failed', ['1', '0']), self.lines)
                self.assertIn(why, self.shown[-1]['text'])
                self.assertIn('Restart brings everyone back in the last save', self.shown[-1]['text'])
                self.assertTrue(w.restart(), self.lines)

    def test_a_row_of_the_start_menu_from_before_the_press_ends_nothing(self):
        """X4 stood at its start menu before this round's game: its row there is not of this press."""
        w = self.watch()
        w.client_line(1, ROW + 'MP_MENU_AT_START the game was left: the page offers Back to the Multiplayer page')
        for line in (PRESS_1, ASKED_1, PUT_OFF):
            w.client_line(1, line)
        w.request(True)
        w.poll()
        self.wait(w, 60)
        self.assertEqual((w.phase, self.words), ('saving', ['1']), self.lines)

    def test_the_hosts_cancel_ends_the_wait_in_the_spacesuit_and_a_new_press_waits_again(self):
        """Cancel works while the save is put off. The save stays in the game's queue, so the game answers a new press
        'one_on_its_way' and does not say again for 100 s that it waits: the launcher still knows it."""
        w = self.put_off_press()
        self.wait(w, 50)
        w.request(False)
        w.poll()
        self.assertEqual((w.phase, self.words), ('cancelled', ['1', '0']))
        for line in (PRESS_2, ASKED_2, DROPPED_2):
            w.client_line(1, line)
        w.request(True)
        w.poll()
        self.assertEqual((w.phase, self.words[-1]), ('saving', '1'))
        self.assertIn('player 1 is out in the spacesuit', self.shown[-1]['text'])
        self.wait(w, 80)
        self.assertEqual((w.phase, self.words[-1]), ('saving', '1'), self.lines)
        for line in (ARMED, SAVED):
            w.client_line(1, line)
        desync_save(self.run, tick=12001)
        w.poll()
        self.assertEqual(self.words[-1][:1], '2', self.lines)
        self.assertEqual(w.saved['tick'], 12001)

    def test_a_press_let_go_closes_the_resync_for_the_report_work(self):
        """A press let go (its save never came) or cancelled: the game goes on, so the report work that waits while a
        resync runs (rejoin.resync_running) goes on now, not RESYNC_QUIET_MAX_S (600 s) after the press."""
        w = self.watch()
        w.client_line(1, PRESS_1)
        w.client_line(1, ASKED_1)
        w.request(True)
        w.poll()
        self.assertEqual(w.phase, 'saving')
        self.assertIsNotNone(rejoin.RESYNC_T0[0])
        self.clock.now += rejoin.SAVE_WORD_S + 1
        w.poll()
        self.assertEqual((w.phase, self.words), ('failed', ['1', '0']))
        self.assertIsNone(rejoin.RESYNC_T0[0])
        self.assertFalse(rejoin.resync_running())
        w.client_line(1, PRESS_2)                                           # the next press: a new timetable
        w.request(True)
        w.poll()
        self.assertEqual(w.phase, 'saving')
        self.assertIsNotNone(rejoin.RESYNC_T0[0])
        w.cancel = True                                                     # cancelled while saving: closed too
        w.poll()
        self.assertEqual((w.phase, self.words[-1]), ('cancelled', '0'))
        self.assertIsNone(rejoin.RESYNC_T0[0])

    def test_saving_not_possible_says_why_on_the_hosts_page_and_waits(self):
        """X4 refuses the press's save (its rows: is_saving_possible_<n>): the host's line says so at once with what to
        do; the press is not let go while X4 keeps trying; the offer of an earlier save names the reason and never the
        press's own save; X4 giving up lets the press go with the reason."""
        w = self.watch()
        w.client_line(1, PRESS_1)
        w.client_line(1, ASKED_1)
        w.request(True)
        w.poll()
        w.client_line(1, ROW + 'ERROR PLAYER_SAVE_FAILED name=desync-t549 tick=549 state=failed why=is_saving_possible_8 '
                              'retry=579 tries=1 at=549')
        w.poll()
        text = self.shown[-1]['text']
        self.assertEqual(self.shown[-1]['phase'], 'saving')
        self.assertIn('X4 cannot save the game right now', text)
        self.assertIn('its reason 8', text)
        self.assertIn('Get back into a ship', text)
        self.assertIn("rejoin: X4 refused the resync's save (is_saving_possible_8)", '\n'.join(self.lines))
        self.clock.now += rejoin.SAVE_WORD_S + 5
        w.client_line(1, ROW + 'WARN PLAYER_SAVE_RETRY name=desync-t549 tick=549 state=failed why=is_saving_possible_8 '
                              'retry=609 tries=2 at=579')
        w.poll()
        self.assertEqual((w.phase, self.words), ('saving', ['1']))         # X4 keeps trying: the press stands
        self.clock.now += rejoin.SAVE_FALLBACK_S
        w.poll()
        offer = self.shown[-1]
        self.assertEqual(offer['offer']['tick'], 189)                       # the split's save, never the press's own
        self.assertIn('its reason 8', offer['text'])
        self.assertNotIn('a call or cutscene keeps playing', offer['text'])
        w.client_line(1, ROW + 'ERROR PLAYER_SAVE_GAVE_UP name=desync-t549 tick=549 state=failed why=is_saving_possible_8 '
                              'retry=0 tries=40 at=1749')
        w.poll()
        self.assertEqual((w.phase, self.words), ('failed', ['1', '0']))
        self.assertIn('X4 refused to save the game: X4 says saving is not possible here, its reason 8',
                      self.shown[-1]['text'])

    def test_a_long_call_at_a_low_speed_is_waited_out(self):
        """25 Dec, a test game at 12 steps a second: a call of 2,200 steps refused the save 112 times; the launcher gave the
        press up after 180 s, 73 s before the save came, and nobody restarted. While X4 goes on trying, the press holds."""
        w = self.watch()
        for line in (PRESS_1, ASKED_1):
            w.client_line(1, line)
        w.request(True)
        w.poll()
        tick = 549
        for n in range(200):                                                # 400 s of refusals, one every 20 steps
            w.client_line(1, ROW + ('WARN PLAYER_SAVE_RETRY' if n else 'ERROR PLAYER_SAVE_FAILED') +
                          f' name=desync-t{tick} tick={tick} state=failed why=is_saving_possible_9 retry={tick + 20} tries={n + 1} at={tick}')
            tick += 20
            self.wait(w, 2)
        self.assertEqual((w.phase, self.words), ('saving', ['1']), self.lines)
        self.assertEqual(sum('X4 refused the resync' in line for line in self.lines), 1)   # said once
        w.client_line(1, ROW + f'PLAYER_SAVE saved name=desync-t{tick} tick={tick} file=save_desync.xml.gz bytes=5 sha256=94 ms=2134')
        desync_save(self.run, tick=tick)
        w.poll()
        self.assertEqual((self.words[-1][:1], w.saved['tick']), ('2', tick), self.lines)

    def test_an_x4_that_says_nothing_more_after_a_refusal_is_given_up(self):
        w = self.watch()
        for line in (PRESS_1, ASKED_1, ROW + 'ERROR PLAYER_SAVE_FAILED name=desync-t549 tick=549 state=failed '
                                             'why=is_saving_possible_9 retry=569 tries=1 at=549'):
            w.client_line(1, line)
        w.request(True)
        self.wait(w, rejoin.SAVE_WAIT_S - 4)
        self.assertEqual(w.phase, 'saving', self.lines)
        self.wait(w, 20)
        self.assertEqual((w.phase, self.words), ('failed', ['1', '0']), self.lines)

    def test_a_call_names_the_call(self):
        self.assertEqual(rejoin.save_refusal('is_saving_possible_9')[0], 'a call or cutscene is playing')
        self.assertEqual(rejoin.save_refusal('is_saving_possible_10')[0], 'a question is on the monitor')

    def test_a_conversation_names_who_is_in_it(self):
        """26 Dec, a test game: player 2 stood in a talk nobody answered, X4 refused the resync's save 79 times and the host,
        whose ship flew normally, was told to get back into a ship in normal flight."""
        refused = ROW + 'WARN PLAYER_SAVE_RETRY name=desync-t549 tick=549 state=failed why=is_saving_possible_6 retry=569 tries=2 at=549'
        for talk, said in ((' talk=2', 'Player 2 is in a conversation'), (' talk=own', 'you are in a conversation'),
                           ('', 'a player is in a conversation')):
            with self.subTest(talk=talk):
                self.words[:] = []
                w = self.watch()
                for line in (PRESS_1, ASKED_1, refused + talk):
                    w.client_line(1, line)
                w.request(True)
                w.poll()
                text = self.shown[-1]['text']
                self.assertIn(said, text)
                self.assertIn('goes on by itself once it saves', text)
                self.assertNotIn('normal flight', text)
        self.words[:], self.lines[:] = [], []
        w = self.watch()
        w.player_names = {2: 'Some Name'}
        for line in (PRESS_1, ASKED_1, refused + ' talk=2'):
            w.client_line(1, line)
        w.request(True)
        w.poll()
        self.assertIn('Some Name is in a conversation', self.shown[-1]['text'])
        self.assertNotIn('Some Name', '\n'.join(self.lines))                # the log goes along with a report
        self.assertIn('player 2 is in a conversation', '\n'.join(self.lines))

    def test_a_request_without_its_row_keeps_the_old_waits(self):
        """A request without the probe's row (a test rig's line): the save after the request's mark is the press's,
        and nothing is let go before SAVE_WAIT_S."""
        w = self.watch()
        w.request(True)
        w.poll()
        self.clock.now += rejoin.SAVE_WORD_S + 5
        w.poll()
        self.assertEqual((w.phase, self.words), ('saving', ['1']))
        desync_save(self.run, tick=2000)
        w.poll()
        self.assertEqual(self.words[-1][:1], '2')
        self.assertEqual(w.saved['tick'], 2000)


class JoinerUnderWayTests(unittest.TestCase):
    def test_the_joiners_page_names_the_phase_and_its_seconds_until_the_word_goes(self):
        """The joiner's chat refuses its own /resync while the host's runs ('A resync is under way already.' + the page's
        text): the text names the host's save and its seconds so far; the relay's '0' (the press let go) ends it."""
        clock, shown = Clock(), []
        with tempfile.TemporaryDirectory() as tmp:
            w = rejoin.Watch('join', tmp, clock() - 600, lambda text: None, show=shown.append, clock=clock)
            w.client_line(2, '[X4LAN] NATIVE_GATE RESYNC_WORD slot=2 word=1 at=1400')
            self.assertEqual(shown[-1]['phase'], 'saving')
            clock.now += 12
            w.poll()
            self.assertIn("the host's game saves: 12 s so far", shown[-1]['text'])
            self.assertNotIn('news', shown[-1])                             # the page only, no chat line each time
            clock.now += 2
            w.poll()
            self.assertIn('12 s so far', shown[-1]['text'])                 # every WORD_TELL_S, not each poll
            w.client_line(2, '[X4LAN] NATIVE_GATE RESYNC_WORD slot=2 word=- at=2300')
            self.assertEqual(shown[-1]['phase'], 'cancelled')
            clock.now += 30
            w.poll()
            self.assertEqual(shown[-1]['phase'], 'cancelled')


if __name__ == '__main__':
    unittest.main()
