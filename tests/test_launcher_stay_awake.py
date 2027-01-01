"""While a server runs its PC does not go to sleep by itself (src/lockstep/launcher/stayawake.py): what is asked of Windows, the lock
of systemd, and that the server's whole run stands inside of it. No X4, no lobby server; nothing of this PC's settings is touched."""
import ctypes
import os
import shutil
import subprocess
import sys
import tempfile
import threading
import time
import unittest
from pathlib import Path
from types import SimpleNamespace
from unittest import mock

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / 'src'))
from lockstep.launcher import netcli, serverkeep, stayawake  # noqa: E402


class Kernel:
    """Windows' call: it answers with the thread's state of before, 0 when it refuses."""

    def __init__(self, refuses=False):
        self.asked, self.threads = [], []

        def ask(flags):
            self.asked.append(flags)
            self.threads.append(threading.get_ident())
            return 0 if refuses else stayawake.CONTINUOUS
        self.SetThreadExecutionState = ask


class HeldTests(unittest.TestCase):
    def setUp(self):
        self.lines = []

    def held(self, ask, **environ):
        return stayawake.held(self.lines.append, environ, ask)

    def test_windows_is_asked_for_the_block_and_told_when_it_ends(self):
        kernel = Kernel()
        with self.held(lambda: stayawake.windows(kernel)) as awake:
            self.assertTrue(awake)
            self.assertEqual(kernel.asked, [0x80000001])   # the system, for as long as it is not taken back; not the display (2)
        self.assertEqual(kernel.asked, [0x80000001, 0x80000000])
        self.assertEqual(len(set(kernel.threads)), 1)      # Windows keeps it for the thread that asked
        self.assertEqual(self.lines, [stayawake.AWAKE])

    def test_it_is_taken_back_when_the_server_falls(self):
        kernel = Kernel()
        with self.assertRaises(ValueError), self.held(lambda: stayawake.windows(kernel)):
            raise ValueError
        self.assertEqual(kernel.asked[-1], 0x80000000)

    def test_the_switch_leaves_it_out(self):
        with self.held(lambda: self.fail('asked'), X4MP_SERVER_AWAKE='0') as awake:
            self.assertFalse(awake)
        self.assertEqual(self.lines, [stayawake.LEFT])

    def test_what_server_mac_command_does_is_said_and_not_done_again(self):
        with self.held(lambda: self.fail('asked'), X4MP_SERVER_AWAKE='outside') as awake:
            self.assertTrue(awake)
        self.assertEqual(self.lines, [stayawake.OUTSIDE])

    def test_a_server_runs_also_where_nothing_keeps_the_pc_awake(self):
        def breaks():
            raise OSError('no such call')
        for ask in (lambda: stayawake.windows(Kernel(refuses=True)), breaks):
            self.lines.clear()
            with self.held(ask) as awake:
                self.assertFalse(awake)
            self.assertEqual(self.lines[-1], stayawake.NOTHING)   # and its log says so

    def test_which_system_has_what(self):
        self.assertIs(stayawake.way('win32', wine=False), stayawake.windows)
        self.assertIsNone(stayawake.way('win32', wine=True))   # Wine answers the call and does nothing: it must not be claimed
        self.assertIs(stayawake.way('linux', wine=False), stayawake.linux)
        self.assertIsNone(stayawake.way('darwin', wine=False))

    @unittest.skipUnless(os.name == 'nt', 'Windows itself')
    def test_windows_itself_knows_the_request(self):
        def state():
            flags = ctypes.c_uint32()
            self.assertEqual(ctypes.WinDLL('powrprof').CallNtPowerInformation(16, None, 0, ctypes.byref(flags), 4), 0)
            return flags.value   # SystemExecutionState: of all programs together, so only the block itself can be looked at
        with stayawake.held(self.lines.append, {}) as awake:
            self.assertTrue(awake)
            self.assertTrue(state() & stayawake.SYSTEM_REQUIRED)


class ServerTests(unittest.TestCase):
    def test_the_whole_run_of_a_server_stands_inside(self):
        kernel, seen = Kernel(), []

        def run(options, keep, first):
            seen.append((list(kernel.asked), threading.get_ident()))
            return {'outcome': 'played'}
        args = SimpleNamespace(stop=False, restart=False, lane=7, graphics_card=True, slots=2, public=False, name='', new=True)
        with tempfile.TemporaryDirectory() as folder, \
                mock.patch.object(netcli.session, 'ROOT', Path(folder)), \
                mock.patch.object(netcli, 'lobby_options', lambda *a: None), \
                mock.patch.object(serverkeep, 'run', run), \
                mock.patch.object(stayawake, 'way', lambda: lambda: stayawake.windows(kernel)), \
                mock.patch.dict(os.environ), mock.patch('builtins.print'):
            os.environ.pop(stayawake.ENV, None)
            self.assertEqual(netcli.run_server(args, 1, 1, None), 0)
        self.assertEqual(seen, [([0x80000001], kernel.threads[0])])
        self.assertEqual(kernel.asked, [0x80000001, 0x80000000])


@unittest.skipUnless(sys.platform.startswith('linux'), 'a lock of systemd')
class LinuxTests(unittest.TestCase):
    """A pretended systemd-inhibit that, like the true one, runs the program behind its own words."""

    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.root = Path(folder.name)
        self.said = self.root / 'said'

    def which(self, body):
        lock = self.root / 'systemd-inhibit'
        lock.write_text(f'#!/bin/sh\necho "$$ $*" > "{self.said}"\n{body}\n')
        lock.chmod(0o755)
        return lambda name: str(lock) if name == 'systemd-inhibit' else shutil.which(name)

    def gone(self, pid):
        for _ in range(60):
            try:
                if Path('/proc', str(pid), 'stat').read_text().rsplit(')', 1)[1].split()[0] == 'Z':
                    return True
            except OSError:
                return True
            time.sleep(0.1)
        return False

    def test_the_lock_is_for_idle_alone_and_let_go(self):
        let_go = stayawake.linux(self.which('while [ "${1#--}" != "$1" ]; do shift; done; exec "$@"'))
        self.assertTrue(callable(let_go))
        pid, words = self.said.read_text().split(' ', 1)
        self.assertIn('--what=idle ', words)
        self.assertIn(f'--pid={os.getpid()}', words)
        let_go()
        self.assertTrue(self.gone(pid))

    def test_it_ends_with_a_server_that_was_killed(self):
        self.which('while [ "${1#--}" != "$1" ]; do shift; done; exec "$@"')
        code = ('import os, shutil, sys\nfrom lockstep.launcher import stayawake\n'
                f'lock = {str(self.root / "systemd-inhibit")!r}\n'
                'assert stayawake.linux(lambda n: lock if n == "systemd-inhibit" else shutil.which(n))\nos._exit(9)\n')
        done = subprocess.run([sys.executable, '-c', code], env={**os.environ, 'PYTHONPATH': str(ROOT / 'src')}, timeout=60)
        self.assertEqual(done.returncode, 9)
        self.assertTrue(self.gone(self.said.read_text().split(' ', 1)[0]))

    def test_refused_or_without_systemd(self):
        self.assertIsNone(stayawake.linux(self.which('exit 1')))
        self.assertIsNone(stayawake.linux(lambda name: None))


if __name__ == '__main__':
    unittest.main()
