"""An X4 that never begins under Proton (src/lockstep/launcher/stuckstart.py, row 234): only one that does nothing at all for
90 s is started once more; a slow start that still works never is. With made-up readings and a made-up /proc; no X4."""
import os
import sys
import tempfile
import unittest
from pathlib import Path
from unittest import mock

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / 'src'))
from lockstep.launcher import linuxplat, menuwait, stuckstart  # noqa: E402
from lockstep.launcher.stuckstart import Work  # noqa: E402

QUIET = Work(20, 100.0, frozenset({10, 20, 30}), 0.4, 3.0, 5000, False)


class Looks(unittest.TestCase):
    """work(second) says what the start had used by then."""

    def ask(self, work, seconds, step=1):
        self.now, self.lines, said = 0.0, [], []
        watch = stuckstart.StuckStart(1, self.lines.append, lambda pid, profile: work(self.now), lambda: self.now)
        for second in range(0, seconds, step):
            self.now = float(second)
            why = watch.look(10)
            if why:
                said.append((second, why))
        return watch, said

    def test_a_start_that_does_nothing_is_said_once_after_90_quiet_seconds(self):
        watch, said = self.ask(lambda now: QUIET, 1000)
        self.assertEqual([second for second, _why in said], [90])
        self.assertRegex(said[0][1], r'no row in its log 90 s after its start, and in the last 90 s its process 20 used 0\.00 s of '
                                     r'processor time and moved 0 kB \(the 2 around it 0\.00 s\); never_began=1$')
        self.assertEqual((watch.last.x4, watch.last.created, self.lines), (20, 100.0, []))

    def test_the_second_x4_that_stands_is_only_told(self):
        watch, said = self.ask(lambda now: QUIET, 200)
        watch.begin()
        for second in range(200, 500):
            self.now = float(second)
            self.assertIsNone(watch.look(11))
        self.assertEqual((len(said), len(self.lines), watch.never_began), (1, 1, 2))
        self.assertIn('not started a third time', self.lines[0])

    def test_the_90_seconds_begin_when_the_start_falls_quiet(self):
        def work(now):   # Proton makes its folders for two minutes, then X4 comes and stands
            return None if now < 100 else Work(20, 100.0, QUIET.pids, min(now, 120.0), 0.0, 0, False)
        _watch, said = self.ask(work, 400, 5)
        self.assertEqual([second for second, _why in said], [210])

    def test_a_slow_start_that_still_works_is_never_ended(self):
        slow = {
            'the processor, 1.2 s in 90 s': lambda now: Work(20, 100.0, QUIET.pids, now * 1.2 / 90, 0.0, 0, False),
            'the disk, 1.5 MB in 90 s': lambda now: Work(20, 100.0, QUIET.pids, 0.0, 0.0, int(now * 1.5 * 2**20 / 90), False),
            'Wine works for it': lambda now: Work(20, 100.0, QUIET.pids, 0.0, now * 12 / 90, 0, False),
            'it waits for a disk at every tenth look': lambda now: Work(20, 100.0, QUIET.pids, 0.0, 0.0, 0, now % 50 == 0),
            'processes come and go': lambda now: Work(20, 100.0, frozenset({10, 20, int(now // 60)}), 0.0, 0.0, 0, False),
            'nothing can be read now and then': lambda now: None if now % 60 == 0 else QUIET,
            'nothing can be read': lambda now: None,
        }
        for name, work in slow.items():
            with self.subTest(name):
                watch, said = self.ask(work, 1800, 5)
                self.assertEqual((said, watch.never_began, self.lines), ([], 0, []))

    def test_what_wine_does_by_itself_does_not_hide_a_stand(self):
        _watch, said = self.ask(lambda now: Work(20, 100.0, QUIET.pids, 0.0, now * 2.5 / 90, int(now * 20), False), 300, 5)
        self.assertEqual(len(said), 1)      # measured beside running games: its look for controllers

    def test_an_x4_with_a_row_in_its_log_is_not_asked_about(self):
        asked = []
        watch = stuckstart.StuckStart(1, print, lambda pid, profile: asked.append(pid), lambda: 0.0)
        wait = menuwait.MenuWait(lambda line: None, box=lambda *a: None, stuck=watch)
        wait.look(10)
        wait.text('Logfile started\n')
        watch.next = -1.0
        wait.look(10)
        self.assertEqual(asked, [10])


class Rest(unittest.TestCase):
    """What Wine leaves behind an X4 that stood, and who may be ended: made-up processes, a made-up clock."""
    WORK = Work(20, 101.0, QUIET.pids, 0.0, 0.0, 0, False, 100.0, '/w/pfx')
    EXPLORER, SERVER = stuckstart.Beside(31, 102.0, 'explorer.exe', 'helper'), stuckstart.Beside(30, 101.0, 'wineserver', 'server')
    TABTIP, OLD = stuckstart.Beside(32, 103.0, 'tabtip.exe', 'wine'), stuckstart.Beside(33, 99.0, 'explorer.exe', 'helper')

    def clear(self, there, on_signal=lambda left, pid, number: None, ends_at=None, work=WORK):
        self.now, self.sent, self.lines, left = 0.0, [], [], list(there)

        def look(folder):
            self.assertEqual(folder, '/w/pfx')
            return [] if ends_at is not None and self.now >= ends_at else list(left)

        def send(pid, number):
            self.sent.append((round(self.now), pid, int(number)))
            on_signal(left, pid, int(number))

        def sleep(seconds):
            self.now += seconds
        stuckstart.clear_wine(work, self.lines.append, look, send, lambda: self.now, sleep)
        return self.sent

    @staticmethod
    def obeys(left, pid, number):
        left[:] = [own for own in left if own.pid != pid and not (pid == 30 and own.pid == 32)]   # with the server all goes

    def test_what_ends_by_itself_is_only_waited_for(self):
        self.assertEqual((self.clear([self.SERVER, self.EXPLORER], ends_at=6.0), self.now, self.lines), ([], 6.0, []))
        self.assertEqual((self.clear([]), self.now), ([], 0.0))

    def test_after_15_seconds_wines_own_are_asked_the_server_last(self):
        self.assertEqual(self.clear([self.SERVER, self.EXPLORER, self.TABTIP], self.obeys), [(15, 31, 15), (15, 30, 15)])
        self.assertEqual(len(self.lines), 2)
        self.assertIn('explorer.exe (31), left of the X4 that stood, is asked to end', self.lines[0])

    def test_who_does_not_answer_is_ended_five_seconds_later(self):
        def deaf(left, pid, number):
            if pid != 31 or number == 9:
                self.obeys(left, pid, number)
        self.assertEqual(self.clear([self.SERVER, self.EXPLORER], deaf), [(15, 31, 15), (15, 30, 15), (20, 31, 9)])
        self.assertIn('explorer.exe (31), left of the X4 that stood, is ended', self.lines[-1])

    def test_nothing_is_ended_beside_a_program_of_the_players(self):
        for created in (50.0, 104.0):   # there before X4, or begun meanwhile
            game = stuckstart.Beside(40, created, 'OtherGame.exe', 'other')
            self.assertEqual(self.clear([self.SERVER, self.EXPLORER, game], self.obeys), [])
            self.assertEqual(len(self.lines), 1)
            self.assertIn('OtherGame.exe (40)', self.lines[0])

    def test_a_program_that_comes_before_the_end_by_force_saves_all(self):
        def comes(left, pid, number):
            left.append(stuckstart.Beside(41, 120.0, 'winecfg.exe', 'other'))
        self.assertEqual(self.clear([self.EXPLORER], comes), [(15, 31, 15)])

    def test_what_was_there_before_the_start_is_not_waited_for_nor_ended(self):
        self.assertEqual((self.clear([self.OLD]), self.now), ([], 0.0))
        self.assertEqual(self.clear([self.OLD, self.EXPLORER], self.obeys), [(15, 31, 15)])

    def test_no_wine_folder_no_wait(self):
        for work in (None, QUIET):
            self.assertEqual((self.clear([self.EXPLORER], work=work), self.now), ([], 0.0))


class Reading(unittest.TestCase):
    """A made-up /proc: {pid: (parent, start in ticks, command line, cpu ticks, [thread states])}."""
    CHAIN = {
        10: (1, 1000, ['/usr/bin/srt-bwrap', '--', 'proton'], 3, 'S'),
        11: (10, 1100, ['pv-adverb', '--', 'proton', 'waitforexitandrun', '/g/X4.exe', '-personalfolderid', '45850'], 2, 'S'),
        12: (11, 1200, ['python3', '/p/proton', 'waitforexitandrun', '/g/X4.exe', '-personalfolderid', '45850'], 40, 'S'),
        13: (12, 1300, ['c:\\windows\\system32\\steam.exe', '/g/X4.exe', '-personalfolderid', '45850'], 5, 'S'),
        14: (11, 1300, ['/p/files/bin/wineserver'], 50, 'S'),
        15: (11, 1400, ['Z:\\g\\X4.exe', '-personalfolderid', '45850', '-skipintro'], 30, 'SSS'),
    }

    def read(self, table, pid=10, profile=45850, folders=None, ask=None):
        with tempfile.TemporaryDirectory() as folder:
            proc = Path(folder)
            (proc / 'stat').write_text('cpu 1 2 3\nbtime 1000000\n')
            for number, (parent, start, words, cpu, states) in table.items():
                here = proc / str(number)
                stat = f'{number} (a (b) c) %s {parent} ' + '0 ' * 9 + f'{cpu} 0 0 0 20 0 1 0 {start} 0 0'
                (here / 'task').mkdir(parents=True)
                (here / 'stat').write_text(stat % 'S')
                (here / 'cmdline').write_bytes(b'\0'.join(word.encode() for word in words) + b'\0')
                (here / 'environ').write_bytes(b'A=1\0WINEPREFIX=' + (folders or {}).get(number, '/w/pfx/').encode() + b'\0B=2\0')
                (here / 'io').write_text('rchar: 100\nwchar: 20\nsyscr: 7\nread_bytes: 4096\nwrite_bytes: 1\ncancelled_write_bytes: 9\n')
                for i, state in enumerate(states):
                    (here / 'task' / str(number + i)).mkdir()
                    (here / 'task' / str(number + i) / 'stat').write_text(stat % state)
            with mock.patch.object(os, 'sysconf', create=True, return_value=100), \
                    mock.patch.object(linuxplat, 'is_native_linux', return_value=False):
                return ask(proc) if ask else stuckstart.read_work(pid, profile, proc)

    def test_x4_inside_steams_container(self):
        work = self.read(self.CHAIN)
        self.assertEqual((work.x4, work.created, work.pids), (15, 1000014.0, frozenset(range(10, 16))))
        self.assertEqual((work.x4_cpu_s, round(work.rest_cpu_s, 6), work.moved, work.awake), (0.3, 1.0, 4217, False))
        self.assertEqual((work.began, work.wine), (1000010.0, '/w/pfx'))

    def test_who_runs_in_x4s_wine_folder(self):
        def one(*words):
            return (1, 1500, list(words), 0, 'S')
        table = {
            20: one('C:\\windows\\system32\\explorer.exe', '/desktop'),
            21: one('C:\\windows\\system32\\winedevice.exe'),
            22: one('/p/files/lib/wine/../../bin/wineserver'),
            23: one('C:\\windows\\system32\\tabtip.exe'),
            24: one('C:\\windows\\system32\\winecfg.exe'),
            25: one('D:\\tools\\explorer.exe'),
            26: one('python3', '/p/proton'),
            27: one('C:\\windows\\system32\\explorer.exe', '/desktop'),
            28: one('Z:\\g\\X4.exe', '-skipintro'),
            29: one('c:\\windows\\system32\\steam.exe', '/g/X4.exe'),
            30: one('C:\\windows\\system32\\start.exe', '/exec'),
            31: one('C:\\Program Files (x86)\\Steam\\steam.exe'),
        }
        found = self.read(table, folders={27: '/another/pfx'}, ask=lambda proc: stuckstart.beside('/w/pfx', proc))
        self.assertEqual({own.pid: own.kind for own in found},
                         {20: 'helper', 21: 'helper', 22: 'server', 23: 'wine', 24: 'other', 25: 'other', 28: 'other', 29: 'wine',
                          30: 'wine', 31: 'other'})
        self.assertEqual({own.created for own in found}, {1000015.0})

    def test_a_thread_that_runs_or_waits_for_a_disk(self):
        for states in ('SSR', 'SD'):
            self.assertTrue(self.read({**self.CHAIN, 15: (*self.CHAIN[15][:4], states)}).awake)

    def test_x4_without_the_container_is_nobodys_child(self):
        work = self.read({**self.CHAIN, 15: (1, *self.CHAIN[15][1:])})
        self.assertEqual((work.x4, 15 in work.pids), (15, True))

    def test_only_the_x4_of_this_start(self):
        self.assertIsNone(self.read(self.CHAIN, profile=45851))                        # another player's
        self.assertIsNone(self.read({**self.CHAIN, 15: (1, 900, *self.CHAIN[15][2:])}))   # began before this start
        self.assertIsNone(self.read({k: v for k, v in self.CHAIN.items() if k != 15}))    # X4 is not there yet
        self.assertIsNone(self.read(self.CHAIN, pid=99))
        self.assertIsNone(self.read({**self.CHAIN, 16: self.CHAIN[15]}))                  # two: nobody guesses


if __name__ == '__main__':
    unittest.main()
