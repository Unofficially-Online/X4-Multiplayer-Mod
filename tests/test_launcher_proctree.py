"""Ending a launcher process with its own children and nothing else (src/lockstep/launcher/proctree.py, 9 Dec): only
a child of this process (or of the named launcher, or the process of a record) is ended; an orphan whose dead parent had
the same PID is not a child; a made-up or reused pid is refused. On Windows with real Python processes this test starts
itself (no X4, no compiler): the tree goes, a bystander stays, a process this one did not start is refused."""
import os
import subprocess
import sys
import time
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
PYTHON = getattr(sys, '_base_executable', sys.executable)   # in a virtual folder sys.executable only starts this one
sys.path.insert(0, str(ROOT / 'src'))
from lockstep.launcher import netkit, proctree, session  # noqa: E402

P = proctree.Proc


class TheTree(unittest.TestCase):
    def table(self):
        return {p.pid: p for p in (
            P(4, 1, 999.0, 'python.exe'),              # this process (own=4)
            P(100, 4, 1000.0, 'X4.exe'),               # the X4 it started (its PID once a WMI host's)
            P(101, 100, 1001.0, 'crashhandler.exe'),   # its real child
            P(102, 101, 1002.0, 'helper.exe'),         # ... and grandchild
            P(200, 100, 900.0, 'bash.exe'),            # started before 100 existed: an orphan of an older PID 100
            P(201, 200, 901.0, 'cargo.exe'),           # ... and its child
            P(300, 7, 950.0, 'python.exe'))}           # unrelated

    def test_an_orphan_of_an_older_process_of_that_pid_is_not_a_child(self):
        ended = []
        self.assertEqual(proctree.kill(100, table=self.table(), ending=ended.append, own=4), [102, 101, 100])
        self.assertEqual(ended, [102, 101, 100])                    # children first; 200, 201, 300 stay

    def test_a_process_this_one_did_not_start_is_refused(self):
        ended = []
        for pid in (300, 200, 101, 4242):                           # unrelated, an orphan, a grandchild, made up
            self.assertEqual(proctree.kill(pid, table=self.table(), ending=ended.append, own=4), [], pid)
        self.assertEqual(proctree.kill(100, table=self.table(), ending=ended.append, own=300), [])   # another's child
        self.assertEqual(ended, [])
        self.assertEqual(proctree.kill(101, under=100, table=self.table(), ending=ended.append), [102, 101])
        self.assertEqual(proctree.kill(200, under=100, table=self.table(), ending=[].append), [])

    def test_a_recorded_pid_that_is_another_program_now_stays(self):
        ended = []
        self.assertEqual(proctree.kill(100, recorded_at=950.0, table=self.table(), ending=ended.append), [])
        self.assertEqual(ended, [])
        self.assertEqual(proctree.kill(100, recorded_at=1005.0, table=self.table(), ending=ended.append), [102, 101, 100])

    def test_a_pid_that_is_gone_ends_nothing(self):
        ended = []
        self.assertEqual(proctree.kill(555, table=self.table(), ending=ended.append), [])
        self.assertEqual(proctree.kill(555, recorded_at=1.0, table={}, ending=ended.append), [])   # no list: no guess
        self.assertEqual(proctree.kill(555, table={}, ending=ended.append), [])
        self.assertEqual(ended, [])

    def test_the_launchers_kills_take_no_taskkill_tree(self):
        for module in (session, netkit):
            source = Path(module.__file__).read_text(encoding='utf-8')
            self.assertNotIn("'/T'", source, module.__name__)


@unittest.skipUnless(sys.platform == 'win32', 'Windows processes')
class RealProcesses(unittest.TestCase):
    SLEEP = 'import time; time.sleep(60)'

    def spawn(self, code):
        proc = subprocess.Popen([PYTHON, '-c', code], stdin=subprocess.DEVNULL, stdout=subprocess.PIPE, text=True,
                                creationflags=0x08000000)   # CREATE_NO_WINDOW
        self.addCleanup(lambda: proc.poll() is None and proc.kill())
        return proc

    def gone(self, pid, limit=10):
        from lockstep.launcher import lobby
        end = time.time() + limit
        while time.time() < end:
            if not lobby.pid_alive(pid):
                return True
            time.sleep(0.1)
        return False

    def test_the_tree_goes_and_a_bystander_stays(self):
        from lockstep.launcher import lobby
        bystander = self.spawn(self.SLEEP)
        parent = self.spawn('import subprocess, sys, time\n'
                            f'c = subprocess.Popen([{PYTHON!r}, "-c", {self.SLEEP!r}])\n'
                            'print(c.pid, flush=True)\n'
                            'time.sleep(60)')
        child = int(parent.stdout.readline())
        self.addCleanup(lambda: lobby.pid_alive(child) and proctree.end(child))
        ended = session.kill(parent.pid)
        self.assertIn(child, ended)
        self.assertTrue(self.gone(parent.pid) and self.gone(child))
        self.assertIsNone(bystander.poll())
        self.assertTrue(lobby.pid_alive(bystander.pid))

    def test_a_process_this_one_did_not_start_stays(self):
        """A grandchild (started by a child, not by this process) stands for any program of the PC: a pid handed in
        without a record is refused, through every kill path of the launcher."""
        from lockstep.launcher import lobby
        parent = self.spawn('import subprocess, sys, time\n'
                            f'c = subprocess.Popen([{PYTHON!r}, "-c", {self.SLEEP!r}])\n'
                            'print(c.pid, flush=True)\n'
                            'time.sleep(60)')
        foreign = int(parent.stdout.readline())
        self.addCleanup(lambda: lobby.pid_alive(foreign) and proctree.end(foreign))
        self.assertEqual(session.kill(foreign), [])
        netkit.kill_tree(type('P', (), {'pid': foreign, 'poll': lambda self: None, 'kill': lambda self: None})())
        time.sleep(0.3)
        self.assertTrue(lobby.pid_alive(foreign))
        self.assertEqual(proctree.kill(foreign, under=parent.pid), [foreign])   # ... but its launcher's own: yes
        self.assertTrue(self.gone(foreign))

    def test_a_stale_record_ends_no_newer_process(self):
        other = self.spawn(self.SLEEP)
        time.sleep(0.2)
        self.assertEqual(session.kill(other.pid, recorded_at=time.time() - 3600), [])   # recorded an hour ago
        time.sleep(0.3)
        self.assertIsNone(other.poll())


if __name__ == '__main__':
    unittest.main()
