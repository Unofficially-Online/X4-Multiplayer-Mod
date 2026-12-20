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
        w.client_line(1, ROW + 'ERROR PLAYER_SAVE_FAILED name=desync-t549 tick=549 state=failed why=is_saving_possible_7 '
                              'retry=579 tries=1 at=549')
        w.poll()
        text = self.shown[-1]['text']
        self.assertEqual(self.shown[-1]['phase'], 'saving')
        self.assertIn('X4 cannot save the game right now', text)
        self.assertIn('its reason 7', text)
        self.assertIn('Get back into a ship', text)
        self.assertIn("rejoin: X4 refused the resync's save (is_saving_possible_7)", '\n'.join(self.lines))
        self.clock.now += rejoin.SAVE_WORD_S + 5
        w.client_line(1, ROW + 'WARN PLAYER_SAVE_RETRY name=desync-t549 tick=549 state=failed why=is_saving_possible_7 '
                              'retry=609 tries=2 at=579')
        w.poll()
        self.assertEqual((w.phase, self.words), ('saving', ['1']))         # X4 keeps trying: the press stands
        self.clock.now += rejoin.SAVE_FALLBACK_S
        w.poll()
        offer = self.shown[-1]
        self.assertEqual(offer['offer']['tick'], 189)                       # the split's save, never the press's own
        self.assertIn('its reason 7', offer['text'])
        self.assertNotIn('a call or cutscene keeps playing', offer['text'])
        w.client_line(1, ROW + 'ERROR PLAYER_SAVE_GAVE_UP name=desync-t549 tick=549 state=failed why=is_saving_possible_7 '
                              'retry=0 tries=40 at=1749')
        w.poll()
        self.assertEqual((w.phase, self.words), ('failed', ['1', '0']))
        self.assertIn('X4 refused to save the game: X4 says saving is not possible here, its reason 7',
                      self.shown[-1]['text'])

    def test_a_call_names_the_call(self):
        self.assertEqual(rejoin.save_refusal('is_saving_possible_9')[0], 'a call or cutscene is playing')
        self.assertEqual(rejoin.save_refusal('is_saving_possible_10')[0], 'a conversation is open')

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
