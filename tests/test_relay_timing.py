"""The relay's own timing rows (native_gate_relay.RelayTiming), the launcher's copy of the slow ones, and the priority
of the launcher and its relay (src/lockstep/launcher/priority.py), and the files it writes beside its loop (FileHelper: two tests
start the relay's own process). Synthetic: no X4."""
import contextlib
import io
import json
import os
from pathlib import Path
import socket
import struct
import subprocess
import sys
import tempfile
import threading
import time
import unittest

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT/'tools/dev'))
sys.path.insert(0, str(ROOT/'src'))
import native_gate_relay as relay  # noqa: E402
from lockstep.launcher import priority, session  # noqa: E402


def fields(row):
    return dict(word.split('=', 1) for word in row.split()[2:])


def stand(row):
    """A RELAY STAND row's fields (its name is two words)."""
    return dict(word.split('=', 1) for word in row.split()[3:])


class RelayTimingTests(unittest.TestCase):
    def window(self, timing, start_tick, ticks, step=1/30, gap_at=None, gap=0.0, wait=0.0):
        """Feed `ticks` released ticks: a loop round every step, one slow round at gap_at, each tick released `wait`
        after its last report."""
        now = 100.0 + start_tick*step
        for tick in range(start_tick, start_tick+ticks):
            now += gap if tick == gap_at else step
            timing.loop(now)
            timing.released(now, {1: now-wait-0.002, 2: now-wait})
        return now

    def test_quiet_window_is_not_slow(self):
        timing = relay.RelayTiming()
        self.window(timing, 1, 59)
        self.assertIsNone(timing.row(59, True))
        timing.loop(100.0 + 61/30)
        timing.released(100.0 + 61/30, {1: 100.0 + 61/30})
        row = timing.row(60, True)
        f = fields(row)
        self.assertTrue(row.startswith('NATIVE_GATE RELAY_TIMING tick=60 '))
        self.assertEqual(f['ticks'], '60')
        self.assertEqual(f['slow'], '0')
        self.assertEqual(f['loop_gaps_slow'], '0')
        self.assertLess(int(f['loop_gap_max_ms']), 40)
        self.assertEqual(f['release_wait_max_ms'], '0')

    def test_starved_loop_is_slow_and_window_restarts(self):
        timing = relay.RelayTiming()
        self.window(timing, 1, 60, gap_at=30, gap=1.4)
        f = fields(timing.row(60, False))
        self.assertEqual(f['slow'], '1')
        self.assertEqual(f['loop_gaps_slow'], '1')
        self.assertEqual(f['loop_gap_max_ms'], '1400')
        self.assertEqual(f['recv_late_max_ms'], '-')   # no emulated link
        self.assertEqual(f['send_late_max_ms'], '-')
        # the next window starts clean but keeps the round clock (its first gap counts)
        self.window(timing, 61, 60)
        f = fields(timing.row(120, False))
        self.assertEqual(f['slow'], '0')
        self.assertLess(int(f['loop_gap_max_ms']), 40)

    def test_late_delayed_datagrams_and_held_release(self):
        timing = relay.RelayTiming()
        self.window(timing, 1, 60)
        timing.received(10.0, 10.08)
        timing.sent(11.0, 11.01)
        f = fields(timing.row(60, True))
        self.assertEqual((f['recv_late_max_ms'], f['send_late_max_ms'], f['slow']), ('80', '10', '1'))
        timing = relay.RelayTiming()
        self.window(timing, 1, 60, wait=0.3)
        f = fields(timing.row(60, True))
        self.assertEqual((f['release_wait_max_ms'], f['slow']), ('300', '1'))

    def test_row_after_a_jump_names_the_next_multiple(self):
        timing = relay.RelayTiming()
        self.window(timing, 1, 70)
        self.assertIsNotNone(timing.row(70, True))
        self.assertIsNone(timing.row(119, True))
        self.assertIsNotNone(timing.row(120, True))

    def test_launcher_copies_only_slow_rows(self):
        head, tail = session.RELAY_TIMING_SLOW
        slow = 'NATIVE_GATE RELAY_TIMING tick=60 ticks=60 loop_gap_max_ms=1400 loop_gaps_slow=1 recv_late_max_ms=- ' \
               'send_late_max_ms=- release_wait_max_ms=0 slow=1'
        self.assertTrue(slow.startswith(head) and slow.endswith(tail))
        quiet = slow.replace('slow=1', 'slow=0')
        self.assertFalse(quiet.startswith(head) and quiet.endswith(tail))


class TrafficTests(unittest.TestCase):
    """How much goes over each player's line, by the slot whose address it is now."""
    def test_every_players_packets_and_bytes_both_ways(self):
        traffic = relay.Traffic(100.0, wall=lambda: 1e9)
        a, b, old = ('127.0.0.1', 1), ('127.0.0.1', 2), ('127.0.0.1', 9)
        for _ in range(3):
            traffic.note(a, 100, False)
            traffic.note(b, 50, True)
        traffic.note(old, 7, False)                            # player 2's port before it moved
        self.assertIsNone(traffic.row(1199, {1: a, 2: b}, 140.0))
        row = traffic.row(1200, {1: a, 2: b}, 140.0)
        self.assertTrue(row.startswith('NATIVE_GATE RELAY TRAFFIC tick=1200 s=40.0 -=1/7/0/0 1=3/300/0/0 2=0/0/3/150 at='), row)
        self.assertIsNone(traffic.row(1300, {1: a, 2: b}, 150.0))
        self.assertIn(' tick=1300 ', traffic.row(1300, {1: a, 2: b}, 150.0, last=True))

    def test_strangers_do_not_fill_the_memory(self):
        traffic = relay.Traffic(0.0)
        for port in range(1000):
            traffic.note(('127.0.0.1', port), 1, False)
        self.assertEqual(len(traffic.by), traffic.ADDRESSES+1)
        self.assertEqual(sum(row[0] for row in traffic.by.values()), 1000)


class StandWatchTests(unittest.TestCase):
    """What held a round of the relay's loop: its rows name the write, its own computing, or the PC. Synthetic: a made clock."""
    def watch(self, beat=None):
        self.cpu = 5.0
        watch = relay.StandWatch(beat, wall=lambda: 1e9, cpu=lambda: self.cpu)
        self.assertIsNone(watch.loop(100.0, 7))
        return watch

    def test_the_write_that_held_the_round_is_named(self):
        for kind in ('journal', 'log', 'status', 'report', 'look'):
            watch = self.watch()
            watch.took(kind, 1.4)
            row = watch.loop(101.45, 8)
            self.assertTrue(row.startswith(f'NATIVE_GATE RELAY STAND tick=8 ms=1450 by={kind} '), row)
            self.assertEqual(stand(row)[kind], '1400')
            self.assertEqual(stand(row)['beat'], '-')
            self.assertIsNone(watch.loop(101.46, 8))          # the next round starts clean

    def test_no_write_and_no_computing_is_the_pc(self):
        beat = relay.Beat()                                    # never started: its rounds are noted here
        beat.last = 100.0
        for k in range(11):                                    # silent for 1.9 s, then it runs again
            beat.note(101.9+k*0.01)
        watch = self.watch(beat)
        watch.took('journal', 0.001)
        f = stand(watch.loop(102.0, 9))
        self.assertEqual((f['by'], f['ms'], f['beat']), ('pc', '2000', '1900'))

    def test_a_write_the_disk_held_leaves_the_second_thread_running(self):
        beat = relay.Beat()
        beat.last = 100.0
        for k in range(1, 201):
            beat.note(100.0+k*0.01)
        watch = self.watch(beat)
        watch.took('status', 1.9)
        f = stand(watch.loop(102.0, 9))
        self.assertEqual((f['by'], f['beat']), ('status', '0'))
        self.assertAlmostEqual(beat.silence(101.0, 103.0), 1.0, delta=0.01)   # a silence that still lasts counts

    def test_its_own_computing_and_a_late_wake(self):
        watch = self.watch()
        self.cpu += 0.5
        self.assertEqual(stand(watch.loop(100.6, 9))['by'], 'work')
        watch.waited(1.0, 1.0)                                 # a wait as long as it was asked for is no stand
        self.assertIsNone(watch.loop(101.6, 9))
        watch.waited(0.005, 0.305)
        self.assertEqual(stand(watch.loop(101.91, 9))['by'], 'over')

    def test_its_own_row_on_a_slow_disk_does_not_bring_the_next(self):
        """Each printed row's flush takes 80 ms: until the rows were limited, every round stood for the row before it."""
        watch, now, rows = self.watch(), 100.0, 0
        watch.took('journal', 0.1)
        now += 0.1
        for _ in range(100):
            row = watch.loop(now, 9)
            now += 0.005
            watch.waited(0.005, 0.005)
            if row:
                rows += 1
                watch.took('log', 0.08)
                now += 0.08
        self.assertIn(rows, (1, 2))
        self.assertIn(' stands=2/180 ', watch.row(0, last=True))    # the row's own stand is counted all the same

    def test_a_long_stand_always_has_its_row(self):
        watch = self.watch()
        watch.took('status', 0.07)
        self.assertIsNotNone(watch.loop(100.07, 9))
        watch.took('status', 0.07)
        self.assertIsNone(watch.loop(100.14, 9))
        watch.took('status', 1.0)
        self.assertIn(' ms=1000 by=status ', watch.loop(101.14, 9))

    def test_the_sums_come_every_so_many_steps(self):
        watch = self.watch()
        watch.took('journal', 0.002)
        watch.took('journal', 0.4)
        watch.loop(100.45, 30)
        self.assertIsNone(watch.row(1199))
        row = watch.row(1200)
        self.assertIn(' tick=1200 stands=1/450 journal=2/402/400.0 log=0/0/0.0 ', row)
        self.assertTrue(row.endswith(' by=journal:1/450'), row)
        self.assertIsNone(watch.row(1201))
        self.assertIsNotNone(watch.row(1201, last=True))

    def test_a_printed_row_counts_as_the_log(self):
        out = relay.SafeOut(io.StringIO())
        noted = []
        out.took = lambda kind, seconds: noted.append(kind)
        print('a row', file=out, flush=True)
        self.assertEqual(noted, ['log'])


class FileHelperTests(unittest.TestCase):
    """The status file and the light report are written beside the relay's loop: a write the disk holds stands nobody still."""
    def test_a_held_write_does_not_hold_the_loop_and_only_the_newest_text_counts(self):
        go, texts, begun = threading.Event(), [], threading.Event()

        def write(path, text):
            begun.set()
            go.wait(10)
            texts.append((path, text))
        files = relay.FileHelper(write)
        files.start()
        files.hand('status', 'one')
        self.assertTrue(begun.wait(10))             # 'one' is held by the disk
        started = time.perf_counter()
        files.hand('status', 'two')
        files.hand('status', 'three')
        files.hand('report', 'light')
        self.assertLess(time.perf_counter()-started, 1)
        self.assertEqual(texts, [])
        go.set()
        files.close()
        self.assertFalse(files.is_alive())
        self.assertEqual(texts, [('status', 'one'), ('status', 'three'), ('report', 'light')])

    def test_the_last_text_of_a_game_waits_for_the_write_under_way_and_is_the_last_on_the_disk(self):
        with tempfile.TemporaryDirectory() as folder:
            path = Path(folder)/'desync-status.json'
            begun = threading.Event()

            def write(target, text):
                begun.set()
                time.sleep(0.3)
                return relay.write_checkpoint(target, text)
            files = relay.FileHelper(write)
            files.start()
            files.hand(path, 'old')
            self.assertTrue(begun.wait(10))
            files.hand(path, 'waits')
            self.assertTrue(files.now(path, 'the end'))
            self.assertEqual(path.read_text(encoding='utf-8'), 'the end')
            files.close()
            self.assertEqual(path.read_text(encoding='utf-8'), 'the end')   # 'waits' never lands on it
            self.assertEqual(files.calls[0], 2)
            self.assertGreaterEqual(files.calls[2], 0.25)
            self.assertTrue(files.now(path, 'after it closed'))             # the report at the relay's very end
            self.assertEqual(path.read_text(encoding='utf-8'), 'after it closed')

    def test_a_file_the_loop_writes_itself_does_not_wait_for_another_file(self):
        with tempfile.TemporaryDirectory() as folder:
            begun, go = threading.Event(), threading.Event()

            def write(target, text):
                if target.name == 'status':
                    begun.set()
                    go.wait(10)
                return relay.write_checkpoint(target, text)
            files = relay.FileHelper(write)
            files.start()
            files.hand(Path(folder)/'status', 'held')
            self.assertTrue(begun.wait(10))
            started = time.perf_counter()
            self.assertTrue(files.now(Path(folder)/'report', 'whole'))
            self.assertLess(time.perf_counter()-started, 1)
            go.set()
            files.close()
            self.assertEqual((Path(folder)/'status').read_text(encoding='utf-8'), 'held')

    def test_a_refused_swap_is_the_loops_row_and_ends_nothing(self):
        with tempfile.TemporaryDirectory() as folder:
            path = Path(folder)/'status.json'
            path.mkdir()                            # nothing can be swapped in here
            files = relay.FileHelper()
            files.start()
            with contextlib.redirect_stdout(io.StringIO()) as out:
                files.hand(path, 'one')
                self.assertFalse(files.now(path, 'two'))
                files.write = lambda *a: 1/0
                files.hand(path, 'three')
                files.close()
            self.assertEqual(out.getvalue(), '')    # the thread itself says nothing
            rows = files.take_errors()
            self.assertGreaterEqual(len(rows), 2)
            self.assertTrue(all(row.startswith('NATIVE_GATE checkpoint not written: ') for row in rows), rows)
            self.assertIn('division by zero', rows[-1])
            self.assertEqual(files.take_errors(), [])

    def test_the_sums_name_what_was_written_aside(self):
        files = relay.FileHelper(lambda *a: None)
        files.calls = [3, 3.5, 3.468]
        watch = relay.StandWatch(None, wall=lambda: 1e9, cpu=lambda: 0.0, files=files)
        watch.loop(100.0, 7)
        self.assertIn(' aside=3/3500/3468.0 by=-', watch.row(1200))

    def test_a_tests_held_write_comes_once_every_so_many_steps(self):
        with contextlib.redirect_stdout(io.StringIO()) as out:
            held = relay.HeldWrites('3000:500')
            self.assertEqual([held.due(t) for t in (-1, 499, 503, 504, 999, 1000)], [0, 0, 3.0, 0, 0, 3.0])
        self.assertEqual(out.getvalue().count('NATIVE_GATE RELAY FILE_HOLD test ms=3000 tick='), 2)
        self.assertEqual(relay.HeldWrites('').due(10**6), 0)
        with self.assertRaises(ValueError):
            relay.HeldWrites('60000:1')

    def play(self, **env):
        """The relay's own process, two players, 40 steps of 80 ms, each status write held for 1.5 s from step 3 on: the longest
        wait for a step, the step a reader found in the status file just before the last one, and the file at the end."""
        token = 'a'*32
        with tempfile.TemporaryDirectory() as folder, socket.socket(socket.AF_INET, socket.SOCK_DGRAM) as reservation:
            reservation.bind(('127.0.0.1', 0))
            port = reservation.getsockname()[1]
            reservation.close()
            status = Path(folder)/'desync-status.json'
            log = Path(folder)/'relay.log'          # as the launcher starts it
            with log.open('w', encoding='utf-8') as out:
                process = subprocess.Popen([sys.executable, str(ROOT/'tools/dev/native_gate_relay.py'), '--port', str(port), '--token', token,
                                            '--ticks', '40', '--hold-tick', '99', '--observe', '--report', str(Path(folder)/'report.json'),
                                            '--status-file', str(status)], stdout=out, stderr=subprocess.STDOUT,
                                           env={**os.environ, 'X4LS_TEST_FILE_HOLD': '1500:3', **env})
            peers, longest, seen, until = [], 0.0, -1, time.perf_counter()+20
            try:
                while 'RELAY READY' not in log.read_text(encoding='utf-8'):
                    self.assertLess(time.perf_counter(), until)
                    time.sleep(0.05)
                for _ in range(2):
                    peer = socket.socket(socket.AF_INET, socket.SOCK_DGRAM)
                    peer.bind(('127.0.0.1', 0))
                    peer.settimeout(10)
                    peers.append(peer)
                for tick in range(41):              # the last one ends the game: the relay may wait for its files then
                    bits = struct.pack('>d', 20+tick/60).hex()
                    started = time.perf_counter()
                    for slot, peer in enumerate(peers, 1):
                        peer.sendto(f'NGSTATE|1|{token}|{slot}|{tick}|{bits}|{bits}|{"b"*64}'.encode(), ('127.0.0.1', port))
                    for peer in peers:
                        self.assertTrue(peer.recv(8192).startswith(b'NG'))
                    if tick < 40:
                        longest = max(longest, time.perf_counter()-started)
                        seen = json.loads(status.read_text(encoding='utf-8'))['tick']   # as the launcher's page does
                    time.sleep(0.08)
                until = time.perf_counter()+10
                while time.perf_counter() < until:
                    said = json.loads(status.read_text(encoding='utf-8'))
                    if said['done']:
                        break
                    time.sleep(0.05)
            finally:
                for peer in peers:
                    peer.close()
                process.terminate()
                process.wait(timeout=15)
            rows = log.read_text(encoding='utf-8')
        return longest, seen, said, rows

    def test_the_relays_own_process_goes_on_while_its_status_write_is_held(self):
        longest, seen, said, rows = self.play()
        self.assertIn('RELAY FILE_HOLD test ms=1500', rows)
        self.assertNotIn(' by=status ', rows.split(' done=True')[0])      # at the end it waits: the last file must be whole
        self.assertLess(longest, 1.0)
        self.assertGreaterEqual(seen, 5)            # the file goes on too, late by no more than the held write
        self.assertTrue(said['done'])
        self.assertEqual(said['tick'], 39)

    def test_without_the_helper_everybody_waits_for_that_write(self):
        longest, _, said, rows = self.play(X4MP_FILE_HELPER='0')
        self.assertIn('RELAY FILE_HELPER off', rows)
        self.assertIn(' by=status ', rows)
        self.assertGreaterEqual(longest, 1.4)
        self.assertTrue(said['done'])


class PriorityTests(unittest.TestCase):
    def test_on_by_default_on_windows(self):
        self.assertTrue(priority.wanted({}))
        self.assertEqual(priority.relay_flags({}, nt=True), priority.ABOVE_NORMAL_PRIORITY_CLASS)
        self.assertEqual(getattr(subprocess, 'ABOVE_NORMAL_PRIORITY_CLASS', priority.ABOVE_NORMAL_PRIORITY_CLASS),
                         priority.ABOVE_NORMAL_PRIORITY_CLASS)

    def test_switch_off_keeps_the_old_behaviour(self):
        for value in ('normal', 'off', '0', 'false', 'NO', ' Normal '):
            env = {priority.ENV: value}
            self.assertFalse(priority.wanted(env), value)
            self.assertEqual(priority.relay_flags(env, nt=True), 0)
            self.assertFalse(priority.raise_own(env))

    def test_nothing_elsewhere(self):
        self.assertEqual(priority.relay_flags({}, nt=False), 0)

    def test_every_relay_start_uses_it(self):
        for name in ('session.py', 'serve.py', 'lobby.py', 'netlobby.py'):
            text = (ROOT/'src/lockstep/launcher'/name).read_text(encoding='utf-8')
            self.assertIn('creationflags=priority.relay_flags()', text, name)
            self.assertIn('priority.raise_own(log=log)', text, name)


if __name__ == '__main__':
    unittest.main()
