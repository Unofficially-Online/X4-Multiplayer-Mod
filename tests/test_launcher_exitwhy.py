"""exitwhy.reason: who ended a client's X4 and why, from its exit code and its crash note (synthetic notes shaped
like the 18 Dec reports' and a normal window close's; no X4 runs)."""
from pathlib import Path
import sys
import tempfile
import unittest

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT/'src'))
from lockstep.launcher import exitwhy  # noqa: E402

FILTER = '[X4LAN] NATIVE_GATE CRASH_FILTER tick=0 replaced_by=x4 teardown=0\r\n'
HANG = ('[X4LAN] NATIVE_GATE STEP_HANG tick=1031 ms=2175 sample=1 at=2026-12-18T16:15:50.935Z where=gate loading=0 '
        'teardown=0 held=2 ws_mb=8128\r\n')
SAMPLE = ('[X4LAN] NATIVE_GATE TEARDOWN_SAMPLE n={n} ms={ms} at=2026-12-18T16:05:08.566Z flag=1 active=1 '
          'main=ntdll.dll+166474>KERNELBASE.dll+1427f>x4lan_gate_64.dll+2284df>1226a10>12adb30 frame=-\r\n')
EXIT = ('[X4LAN] NATIVE_GATE EXIT_NOTE what=process_exit exit_code={code} teardown={teardown} filter=none '
        'tick=115639 code=00000000 at=x4lan_gate_64.dll+3b15c6 thread=main\r\n')


class ReasonTest(unittest.TestCase):
    def test_ended_from_outside_after_the_quit_began(self):
        """Reports N and AI: X4's quit had begun (one teardown sample), then code 1 with no fault and no exit row."""
        why = exitwhy.reason(1, FILTER + SAMPLE.format(n=1, ms=0))
        self.assertTrue(why.startswith('X4 was ended from outside without a fault: TerminateProcess with code 1'))
        self.assertIn('End task', why)
        self.assertIn('taskkill /F', why)
        self.assertIn("X4's own quit had begun", why)
        self.assertIn('within 250 ms', why)

    def test_ended_long_after_the_world_was_taken_down(self):
        """29 Dec: the game had ended, X4 stood at its start menu and was ended two minutes later. The step watch had written
        its 80 samples (20 s) by then: no word of a quit that had begun, none of when the end came."""
        note = FILTER + ''.join(SAMPLE.format(n=n, ms=258 * n - 258) for n in range(1, 81))
        why = exitwhy.reason(1, note)
        self.assertIn('ended from outside without a fault', why)
        self.assertIn('the way back to its start menu when the game had ended', why)
        self.assertIn('later than the 20 s that are watched', why)
        self.assertNotIn('quit had begun', why)
        why = exitwhy.reason(1, FILTER + ''.join(SAMPLE.format(n=n, ms=250 * n) for n in range(1, 80)))
        self.assertIn("X4's own quit had begun", why)

    def test_ended_from_outside_mid_step(self):
        """Reports Q and W: code 1 in the middle of a step (a save's hang sample), no quit begun."""
        why = exitwhy.reason(1, FILTER + HANG)
        self.assertIn('ended from outside without a fault', why)
        self.assertNotIn('quit had begun', why)

    def test_normal_quit(self):
        """A window close: many teardown samples, then the gate's exit row with code 0."""
        note = FILTER + ''.join(SAMPLE.format(n=n, ms=250 * n) for n in range(1, 30)) + EXIT.format(code=0, teardown=1)
        self.assertEqual(exitwhy.reason(0, note),
                         'X4 ended itself after its own quit (its window was closed, Alt+F4 or Quit), exit code 0')
        left = FILTER + '[X4LAN] NATIVE_GATE EXIT_NOTE what=left tick=41987 state=3 world=whole\r\n'
        self.assertIn('after the player quit', exitwhy.reason(0, left + EXIT.format(code=0, teardown=1)))
        self.assertIn('X4 ended itself, exit code 3', exitwhy.reason(3, FILTER + EXIT.format(code=3, teardown=0)))

    def test_crash_row(self):
        note = FILTER + '[X4LAN] NATIVE_GATE CRASH tick=7004 code=c0000005 at=X4.exe+719f77 thread=main\r\n'
        why = exitwhy.reason(0xC0000005, note)
        self.assertEqual(why, 'X4 crashed (exit code 0xc0000005): an access violation at X4.exe+719f77; '
                              'the crash note has its CRASH row')
        self.assertIn('an access violation', exitwhy.reason(1, '[X4LAN] NATIVE_GATE CRASH code=0xc0000005\r\n'))

    def test_first_chance_rows_are_no_crash_row(self):
        note = FILTER + ('[X4LAN] NATIVE_GATE CRASH_FIRST_CHANCE_GATE tick=6856 code=c0000005 '
                         'at=x4lan_gate_64.dll+48de8c access=0\r\n')
        self.assertIn('ended from outside', exitwhy.reason(1, note))

    def test_a_fault_whose_crash_reporter_hung(self):
        """24 Dec: a fault while a save was written, X4's crash reporter hung, the player ended X4: a crash."""
        fault = ('[X4LAN] NATIVE_GATE CRASH_FIRST_CHANCE tick=209548 code=c0000005 at=8aaa3b access=0 '
                 'data=ffffffffffffffff thread=main\r\n')
        stood = ('[X4LAN] NATIVE_GATE STEP_HANG tick={tick} ms={ms} sample=5 at=2026-12-22T17:40:01.679Z where=gate '
                 'loading=0 main=ntdll.dll+166f44>KERNELBASE.dll+1aa21>crashrpt.dll+1be3>8aaa3b>830c6b frame=-\r\n')
        note = FILTER + fault + stood.format(tick=209548, ms=2143) + stood.format(tick=209548, ms=32239)
        for code in (1, 9):
            self.assertEqual(exitwhy.reason(code, note),
                             'X4 crashed: an access violation at 8aaa3b in step 209548; its own crash reporter then '
                             f'hung for at least 32 s, and X4 was ended from outside (code {code})')
        # the parts alone are none: a handled fault, a held step elsewhere, a fault of an earlier step, a step that ended
        ended = '[X4LAN] NATIVE_GATE STEP_HANG_END tick=209548 ms=33000 samples=5 ended=loop\r\n'
        for other in (FILTER + fault, FILTER + fault + HANG, FILTER + stood.format(tick=209548, ms=9000),
                      FILTER + fault + stood.format(tick=209600, ms=9000), note + ended):
            self.assertIsNone(exitwhy.hung_reporter(other))
            self.assertIn('ended from outside without a fault', exitwhy.reason(1, other))
        self.assertIn('X4 ended itself', exitwhy.reason(1, note + EXIT.format(code=1, teardown=0)))

    def test_the_crash_reporter_in_the_frame_s_thread(self):
        """25 Dec: the fault was in the frame's thread, so the reporter ran there and the main thread waited; X4 ended with
        code 5. The launcher said 'ended from outside without a fault'."""
        note = FILTER + ('[X4LAN] NATIVE_GATE CRASH_FIRST_CHANCE tick=27561 code=c0000005 at=3dbb36 access=0 data=71 '
                         'thread=frame\r\n'
                         '[X4LAN] NATIVE_GATE STEP_HANG tick=27561 ms=32057 sample=5 at=2026-12-25T17:01:43.457Z where=loop '
                         'main=ntdll.dll+ea94>kernelbase.dll+7433f>12ae89b frame=ntdll.dll+f574>crashrpt.dll+1be3>3dbb36\r\n')
        crashed = 'X4 crashed: an access violation at 3dbb36 in step 27561; its own crash reporter '
        self.assertEqual(exitwhy.reason(5, note), crashed + 'was at work for at least 32 s, then X4 ended (exit code 5)')
        self.assertEqual(exitwhy.reason(0xC0000005, note),
                         crashed + 'was at work for at least 32 s, then X4 ended (exit code 0xc0000005)')
        self.assertEqual(exitwhy.reason(1, note),
                         crashed + 'then hung for at least 32 s, and X4 was ended from outside (code 1)')
        self.assertIn('ended from outside without a fault', exitwhy.reason(5, note.replace('crashrpt', 'other')))

    def test_an_exception_code_names_its_last_fault(self):
        rows = ('[X4LAN] NATIVE_GATE CRASH_FIRST_CHANCE tick=7 code=c0000005 at=1234 access=0\r\n'
                '[X4LAN] NATIVE_GATE CRASH_FIRST_CHANCE tick=27561 code=c0000005 at=3dbb36 access=0\r\n')
        self.assertTrue(exitwhy.reason(0xC0000005, FILTER + rows).endswith('; its last fault row: at 3dbb36 in step 27561'))
        self.assertNotIn('fault row', exitwhy.reason(0xC0000409, FILTER + rows))   # another fault ended it

    def test_windows_own_number_for_an_unhandled_exception(self):
        """1 Jan 2027: both X4s of a game fell at one place and ended with code 574; the launcher said 'ended from outside
        without a fault'. With a row or without one it is a crash, also on the way to the start menu."""
        row = '[X4LAN] NATIVE_GATE CRASH_FIRST_CHANCE tick=45751 code=c0000005 at=13c4e70 access=1 data=80 thread=frame\r\n'
        self.assertEqual(exitwhy.reason(574, FILTER + row), 'X4 crashed with an access violation nobody handled (exit code 574); '
                                                            'its last fault row: at 13c4e70 in step 45751')
        self.assertEqual(exitwhy.reason(574, FILTER), 'X4 crashed with an exception nobody handled (exit code 574); the crash '
                                                      'note has no row of it')
        self.assertIn('exception cce17002 nobody handled', exitwhy.reason(574, FILTER + row.replace('c0000005', 'cce17002')))
        self.assertIn('X4 crashed', exitwhy.reason(574, FILTER + SAMPLE.format(n=1, ms=0) + row))
        self.assertIn('inside its own frame generation', exitwhy.reason(574, FILTER + row.replace(
            ' thread=', ' chain=1a>1771cfc>1773c4a thread=')))
        self.assertIn('ended from outside without a fault', exitwhy.reason(575, FILTER + row))

    def test_exception_codes_without_a_row(self):
        """A fail-fast ends with its code and runs no filter; Python gives a negative returncode on some builds."""
        self.assertIn('a fail-fast', exitwhy.reason(0xC0000409, FILTER))
        self.assertIn('an access violation', exitwhy.reason(0xC0000005 - (1 << 32), FILTER))

    def test_a_fault_in_windows_own_code(self):
        """28 Dec: a fault in USER32 while X4 took its window messages. Windows ends such a program with a code of its own."""
        fault = ('[X4LAN] NATIVE_GATE CRASH_FIRST_CHANCE_OUTSIDE tick=2096 code=c0000005 at=USER32.dll+fc0b access=0 '
                 'data=1d6112ea0 thread=main\r\n')
        held = ('[X4LAN] NATIVE_GATE STEP_HANG tick=2096 ms=2084 sample=1 at=2026-12-28T15:57:44.315Z where=loop loading=0 '
                'main=ntdll.dll+166f44>crashrpt.dll+1be3>USER32.dll+fc0b>12ae8d6 frame=ntdll.dll+166474\r\n')
        why = exitwhy.reason(0xC000041D, FILTER + fault + held)
        self.assertEqual(why, 'X4 crashed: an access violation at USER32.dll+fc0b in step 2096; its own crash reporter was at '
                              'work for at least 2 s, then X4 ended (exit code 0xc000041d)')
        why = exitwhy.reason(0xC000041D, FILTER + fault)   # gone before a sample
        self.assertIn('X4 crashed with a fault inside a call Windows made into it (exit code 0xc000041d)', why)
        self.assertIn('its last fault row: at USER32.dll+fc0b in step 2096', why)
        self.assertIn('ended from outside', exitwhy.reason(1, FILTER + fault))   # such a row alone is none: programs handle them

    def test_the_crash_reporter_s_own_faults_are_not_named(self):
        """A crash reporter reads memory for its dump and handles the faults that gives: X4's own place is named."""
        x4 = '[X4LAN] NATIVE_GATE CRASH_FIRST_CHANCE tick=77 code=c0000005 at=3dbb36 access=0\r\n'
        windows = '[X4LAN] NATIVE_GATE CRASH_FIRST_CHANCE_OUTSIDE tick=77 code=c0000005 at=USER32.dll+fc0b access=0\r\n'
        its_own = '[X4LAN] NATIVE_GATE CRASH_FIRST_CHANCE_OUTSIDE tick=77 code=c0000005 at=dbghelp.dll+1234 access=0\r\n'
        held = '[X4LAN] NATIVE_GATE STEP_HANG tick=77 ms=2084 sample=1 where=loop main=ntdll.dll+1>crashrpt.dll+1be3 frame=-\r\n'
        for fault, place in ((x4, '3dbb36'), (windows, 'USER32.dll+fc0b')):
            for note in (FILTER + fault + its_own + held, FILTER + fault + its_own):
                why = exitwhy.reason(0xC000041D, note)
                self.assertIn(f'at {place} in step 77', why)
                self.assertNotIn('dbghelp', why)

    def test_our_own_end_and_other_codes(self):
        self.assertIn('this launcher ends a process so', exitwhy.reason(9, FILTER))
        self.assertIn('TerminateProcess with code 15', exitwhy.reason(15, FILTER))
        self.assertIn('wrote no crash note', exitwhy.reason(1, ''))
        self.assertIn('no exit row', exitwhy.reason(0, FILTER))
        self.assertEqual(exitwhy.reason(None, FILTER), 'X4 ended; its exit code is not known')

    def test_note_text(self):
        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp) / 'x4lan-crash.txt'
            self.assertEqual(exitwhy.note_text(path), '')
            path.write_bytes(b'x' * (exitwhy.NOTE_TAIL + 10) + FILTER.encode())
            text = exitwhy.note_text(path)
            self.assertEqual(len(text), exitwhy.NOTE_TAIL)
            self.assertTrue(text.endswith(FILTER))


if __name__ == '__main__':
    unittest.main()
