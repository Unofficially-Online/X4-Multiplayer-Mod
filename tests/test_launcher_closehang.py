"""An X4 whose player has closed it ends, whatever stands still in it (launcher/closehang.py), and no other X4 does.

No X4 and no Windows: what Windows says of the window and the threads is a stand-in, and so is the clock.
"""
from pathlib import Path
import sys
import tempfile
import unittest

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT/'src'))
from lockstep.launcher import closehang, exitwhy  # noqa: E402
from lockstep.launcher.closehang import ANSWERS, GONE, HUNG, NEVER  # noqa: E402

ROW = '[X4LAN] NATIVE_GATE EXIT_NOTE what=window_closed tick=99184\r\n'


class Stand:
    """The eyes, and the clock: the window is as told, and X4 ends `ending` of its threads and writes `writing` bytes a second."""

    def __init__(self):
        self.now, self.many, self.ending, self.is_as = 1000.0, 600, 0, ANSWERS
        self.bytes, self.writing = 10 << 30, 1000   # a stream of small words goes on in an X4 that stands

    def window(self):
        return self.is_as

    def threads(self):
        return self.many

    def written(self):
        return self.bytes

    def clock(self):
        return self.now

    def goes(self, seconds):
        self.now += seconds
        self.many -= seconds * self.ending
        self.bytes += seconds * self.writing


class ClosingTests(unittest.TestCase):
    def setUp(self):
        self.folder = tempfile.TemporaryDirectory()
        self.note = Path(self.folder.name)/'x4lan-crash.txt'
        self.note.write_bytes(b'an older game\r\n' + ROW.encode())
        self.x4log = Path(self.folder.name)/'x4ls-c1.log'
        self.x4log.write_bytes(b'rows')
        self.x4 = Stand()
        self.closing = closehang.Closing(1, self.note, self.x4log, eyes=self.x4, clock=self.x4.clock)

    def tearDown(self):
        self.folder.cleanup()

    def says(self, text):
        with self.note.open('ab') as handle:
            handle.write(text.encode())

    def looks(self, seconds, stopped=False):
        """A look every two seconds for so long: the first answer that is not None, and when it came."""
        for step in range(int(seconds // 2)):
            self.x4.goes(2)
            waited = self.closing.look(stopped)
            if waited is not None:
                return step * 2 + 2, waited
        return None

    def test_the_fault_the_stop_stands_still(self):
        """31 Dec, 11:09 PM: the gate's stop began, and nothing came any more. The window is there and takes no message. That a
        thread goes round at a full core is no sign of work."""
        self.assertIsNone(self.looks(60))
        self.says(ROW)
        self.assertIsNone(self.looks(4))   # Windows says so only after 5 s
        self.x4.is_as = HUNG
        self.assertEqual(self.looks(300), (22, 20.0))

    def test_x4s_own_end_stands_still(self):
        """Its window is gone and the process stays, from a game or from the ended page: no word of the gate is needed."""
        self.x4.is_as = GONE
        self.assertEqual(self.looks(300, stopped=True), (22, 20.0))

    def test_an_end_that_works_is_waited_for(self):
        """A big world goes slowly on a slow PC: while its threads end it has longer, but not for ever."""
        self.x4.is_as, self.x4.ending = GONE, 1
        self.assertIsNone(self.looks(46))
        self.assertEqual(self.looks(300), (2, 46.0))

    def test_who_goes_to_the_start_menu_is_left_alone(self):
        """X4's own menu ends the game by the same stop. The gate does not say 'window_closed' then, and a big world may take longer
        to go than any limit here."""
        self.says('[X4LAN] NATIVE_GATE EXIT_NOTE what=left tick=99184 state=3 world=whole\r\n')
        self.x4.is_as = HUNG
        self.assertIsNone(self.looks(600))

    def test_a_save_is_never_cut_off(self):
        """The gate's stop makes the save first that was due, and a slow disk takes minutes for it: no row, no thread ends, and the
        window takes no message. Both times begin behind its last byte."""
        self.says(ROW)
        self.x4.is_as, self.x4.writing = HUNG, 3 << 20
        self.assertIsNone(self.looks(600))
        self.x4.writing = 1000
        self.assertEqual(self.looks(300), (20, 618.0))

    def test_a_row_is_a_sign_of_work(self):
        self.x4.is_as = GONE
        self.assertIsNone(self.looks(12))
        self.says('[X4LAN] NATIVE_GATE TEARDOWN_SAMPLE n=1 ms=250\r\n')
        self.assertIsNone(self.looks(12))
        self.x4log.write_bytes(b'rows, and one more')
        self.assertIsNone(self.looks(20))
        self.assertIsNotNone(self.looks(2))

    def test_a_game_that_plays_is_never_ended(self):
        """A load, a long step or a save holds the window for minutes; the row of an earlier game says nothing of this one."""
        self.x4.is_as = HUNG
        self.assertIsNone(self.looks(3600))
        self.x4.is_as = NEVER
        self.assertIsNone(self.looks(3600))

    def test_a_player_who_stayed_may_go_on(self):
        """The button was let go beside Close: X4 came out of the stop and waits on its page. What its player loads from there may
        hold the window as long as it likes."""
        self.says(ROW)
        self.assertIsNone(self.looks(4, stopped=True))
        self.x4.is_as = HUNG
        self.assertIsNone(self.looks(3600, stopped=True))

    def test_a_row_in_two_parts(self):
        self.says(ROW[:40])
        self.assertIsNone(self.looks(2))
        self.says(ROW[40:])
        self.x4.is_as = HUNG
        self.assertIsNotNone(self.looks(60))

    def test_the_limit_is_a_switch(self):
        self.assertEqual(closehang.limit({}), 20.0)
        self.assertEqual(closehang.limit({'X4LS_CLOSE_LIMIT_S': '5'}), 5.0)
        self.assertEqual(closehang.limit({'X4LS_CLOSE_LIMIT_S': 'soon'}), 20.0)
        self.assertIsNone(closehang.watch(1, self.note, self.x4log, {'X4LS_CLOSE_LIMIT_S': '0'}))


class EndTests(unittest.TestCase):
    def ended(self, take):
        with tempfile.TemporaryDirectory() as folder:
            note, said, killed = Path(folder)/'x4lan-crash.txt', [], []
            note.write_bytes(ROW.encode())
            closehang.end(2, 4711, note, 20.4, killed.append, said.append, take=take)
            self.assertEqual(killed, [4711])
            return note.read_bytes().decode(), ' '.join(said)

    def test_the_note_names_the_place(self):
        """The stacks are taken before X4 is ended, and behind them stands why: the next report names the thread."""
        note, said = self.ended(lambda pid, depth, note: f'HANG_STACKS pid={pid}\nTHREAD n=0 stack=X4.exe+1226a0a\nTHREAD n=1 stack=-\n')
        self.assertIn('stack=X4.exe+1226a0a\r\n', note)
        self.assertTrue(note.endswith('what=ended_by_launcher waited_s=20 threads=2\r\n'))
        self.assertIn('client 2: X4 was closed by its player 20 s ago', said)
        why = exitwhy.reason(9, note)
        self.assertIn('closed by its player', why)
        self.assertIn('20 s', why)

    def test_a_crash_keeps_its_name(self):
        """X4 fell as it closed, and its end stood: the crash is why it ended."""
        note, _ = self.ended(lambda pid, depth, note: 'THREAD n=0 stack=-\n')
        fell = '[X4LAN] NATIVE_GATE CRASH tick=5 code=c0000005 at=X4.exe+1234\r\n'
        self.assertIn('X4 crashed', exitwhy.reason(9, fell + note))

    def test_x4_ends_without_its_stacks_too(self):
        def take(pid, depth, note):
            raise OSError('OpenProcess failed')
        note, _ = self.ended(take)
        self.assertIn('HANG_STACKS none: OSError', note)
        self.assertIn('what=ended_by_launcher waited_s=20 threads=0', note)


if __name__ == '__main__':
    unittest.main()
