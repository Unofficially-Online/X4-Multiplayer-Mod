"""Hang stacks (hang-2, 10 Dec: a test client's X4 stopped at step 4915 and left nothing): a BUSY client's stacks from outside.

No game: the stack walk runs on a hidden Python child of this test (one thread spinning, the main thread asleep), the
launcher's hook on fake clients with a stand-in for the walk.
"""
from pathlib import Path
import os
import subprocess
import sys
import tempfile
import time
import unittest
from unittest import mock

ROOT = Path(__file__).resolve().parents[1]
PYTHON = getattr(sys, '_base_executable', sys.executable)   # in a virtual folder sys.executable only starts this one
sys.path.insert(0, str(ROOT/'src'))
from lockstep.launcher import hangstacks, profile, session  # noqa: E402


class OptionTests(unittest.TestCase):
    def test_off_unless_asked(self):
        self.assertEqual(hangstacks.option({}), '')
        self.assertEqual(hangstacks.option({'X4LS_HANG_STACKS': '0'}), '')
        self.assertEqual(hangstacks.option({'X4LS_HANG_STACKS': '1'}), 'stacks')
        self.assertEqual(hangstacks.option({'X4LS_HANG_STACKS': 'Dump'}), 'dump')

    def test_profile_of_a_command_line(self):
        self.assertEqual(hangstacks.profile_of('"C:\\x\\X4.exe" -skipintro -personalfolderid 45856 -logfile x.log'), 45856)
        self.assertIsNone(hangstacks.profile_of('"C:\\x\\X4.exe" -skipintro'))
        self.assertEqual(hangstacks.find(45856, {7: 'X4.exe -personalfolderid 45855', 9: 'X4.exe -personalfolderid 45856'}), 9)
        self.assertIsNone(hangstacks.find(45857, {7: 'X4.exe -personalfolderid 45855'}))

    def test_the_command_refuses_a_normal_game(self):
        with mock.patch.object(hangstacks, 'x4_command_lines', return_value={4242: 'X4.exe -skipintro'}), \
                mock.patch.object(hangstacks, 'take') as take:
            with self.assertRaises(SystemExit) as stop:
                hangstacks.main(['--pid', '4242'])
            self.assertIn('refused', str(stop.exception))
            take.assert_not_called()


@unittest.skipUnless(sys.platform == 'win32', 'Windows only')
class TakeTests(unittest.TestCase):
    def test_every_thread_with_a_stack_and_the_spinning_one_twice(self):
        child = subprocess.Popen([PYTHON, '-c', 'import threading, time\n'
                                  'def spin():\n    while True: pass\n'
                                  'threading.Thread(target=spin, daemon=True).start()\ntime.sleep(60)'],
                                 creationflags=getattr(subprocess, 'CREATE_NO_WINDOW', 0))
        try:
            time.sleep(1.0)
            with tempfile.TemporaryDirectory() as folder:
                out, dump = os.path.join(folder, 's.txt'), os.path.join(folder, 'h.dmp')
                text = hangstacks.take(child.pid, out=out, dump=dump, window_s=0.4, note='slot=2')
                self.assertEqual(Path(out).read_text(encoding='utf-8'), text)
                self.assertTrue(text.startswith(f'HANG_STACKS pid={child.pid} '))
                self.assertIn('slot=2', text.splitlines()[0])
                threads = [line for line in text.splitlines() if line.startswith('THREAD ')]
                self.assertGreaterEqual(len(threads), 2)
                self.assertTrue(all(' stack=' in t and 'ntdll.dll+' in t for t in threads), text)
                self.assertIn('python', threads[0].lower())   # the oldest thread first: the main thread, in the interpreter
                again = [line for line in text.splitlines() if line.startswith('AGAIN ')]
                self.assertGreaterEqual(len(again), 1, text)  # the spinner used CPU in the window
                self.assertIn('MINIDUMP', text)
                self.assertIn(' written', text)
                self.assertGreater(os.path.getsize(dump), 1000)
            self.assertIsNone(child.poll())                   # resumed: it still runs
        finally:
            child.kill()
            child.wait()


class LauncherHookTests(unittest.TestCase):
    def test_busy_client_crash_note_copied_and_stacks_taken(self):
        with tempfile.TemporaryDirectory() as root:
            prof, run = Path(root)/'45856', Path(root)/'run'
            prof.mkdir()
            (prof/'x4lan-crash.txt').write_text('[X4LAN] NATIVE_GATE STEP_HANG tick=4915\n', encoding='utf-8')
            calls, lines = [], []
            proc = mock.Mock(pid=4321)
            with mock.patch.object(profile, 'profile_dir', side_effect=lambda pid: prof if pid == 45856 else Path(root)/'x'):
                thread = session.hang_evidence(run, [(1, 45855, mock.Mock(pid=1)), (2, 45856, proc)], 2, '4915', 'dump', lines.append,
                                               take=lambda pid, **kw: calls.append((pid, kw)))
                thread.join(10)
            self.assertEqual((run/'client2'/'x4lan-crash-busy-4915.txt').read_text(encoding='utf-8'),
                             '[X4LAN] NATIVE_GATE STEP_HANG tick=4915\n')
            self.assertEqual(calls[0][0], 4321)
            self.assertEqual(calls[0][1]['out'], str(run/'client2'/'hang-stacks-4915.txt'))
            self.assertEqual(calls[0][1]['dump'], str(run/'client2'/'hang-4915.dmp'))
            self.assertIn('client 2: busy at tick 4915', lines[0])

    def test_no_such_client_and_a_failing_walk(self):
        self.assertIsNone(session.hang_evidence('run', [(1, 45855, mock.Mock(pid=1))], 2, '9', 'stacks', print))
        with tempfile.TemporaryDirectory() as root:
            lines = []

            def broken(pid, **kw):
                raise OSError('OpenProcess(1) failed: 5')
            with mock.patch.object(profile, 'profile_dir', return_value=Path(root)/'none'):
                session.hang_evidence(Path(root)/'run', [(1, 45855, mock.Mock(pid=1))], 1, '9', 'stacks', lines.append,
                                      take=broken).join(10)
            self.assertIn('stacks not taken', lines[0])

    def test_the_busy_tick_is_read_from_the_relay_line(self):
        line = 'NATIVE_GATE BUSY slot=2 tick=4915 waited_ms=15001 why=busy drop_after_s=120 at=2026-12-10T05:57:50.724Z'
        self.assertEqual(session.BUSY_NOTICE.search(line).group(1), '2')
        self.assertEqual(session.BUSY_TICK.search(line).group(1), '4915')


if __name__ == '__main__':
    unittest.main()
