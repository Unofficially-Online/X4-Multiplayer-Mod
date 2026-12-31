"""The launcher's readers of a growing X4 log read only what it gained (19 Dec, the owner's helper read its 129 MB X4 log
again and again): lobby.Request (the page's requests, polled every 0.2 s) while its first-line check fails, and the
bounded waits for a row (netlobby.LogScan: host_end_seen). A 100 MB synthetic log; every byte read through open() is
counted."""
import builtins
import io
import pathlib
import sys
import tempfile
import time
import unittest
from pathlib import Path
from unittest import mock

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / 'src'))
from lockstep.launcher import lobby, netlobby  # noqa: E402

SIZE = 100 << 20
HEAD = 4096   # the first line the check may read


class Counted:
    """Every byte read through open() / Path.open() while it is on."""
    def __init__(self):
        self.bytes, self.real = 0, io.open

    def open(self, *args, **kwargs):
        handle = self.real(*args, **kwargs)
        counter, read = self, handle.read

        def counted(*a):
            data = read(*a)
            counter.bytes += len(data)
            return data
        handle.read = counted
        return handle

    def __enter__(self):
        self.patches = [mock.patch.object(builtins, 'open', self.open), mock.patch.object(io, 'open', self.open)]
        accessor = getattr(pathlib, '_NormalAccessor', None)   # Python 3.10: Path.open keeps the io.open of its start there
        if hasattr(accessor, 'open'):
            self.patches.append(mock.patch.object(accessor, 'open', staticmethod(self.open)))
        for p in self.patches:
            p.start()
        return self

    def __exit__(self, *exc):
        for p in self.patches:
            p.stop()

    def take(self):
        n, self.bytes = self.bytes, 0
        return n


def big_log(path, started):
    """A 100 MB X4 log whose first line names an X4 start at `started` (epoch seconds)."""
    with open(path, 'wb') as f:
        f.write(b'Logfile started, time ' + time.strftime('%a %b %d %H:%M:%S %Y', time.localtime(started)).encode() + b'\n')
        f.truncate(SIZE)


def grow(path, data=b'[=ERROR=] 1.00 [X4LAN] NATIVE_GATE ROW x\n' * 25):
    with open(path, 'ab') as f:
        f.write(data)
    return len(data)


class RequestTests(unittest.TestCase):
    def test_a_log_of_an_earlier_x4_is_not_read_whole_at_every_poll(self):
        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp) / 'x4ls-c1.log'
            big_log(path, time.time() - 3600)                               # an X4 started an hour before this generation
            reader = lobby.Request(path, started_after=time.time())
            with Counted() as count:
                for _ in range(5):
                    self.assertIsNone(reader.poll())
                    self.assertLessEqual(count.take(), HEAD)   # its first line only (unfixed: 100 MB each)
                    grow(path)

    def test_a_fresh_log_is_read_once_then_only_what_it_gained(self):
        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp) / 'x4ls-c1.log'
            big_log(path, time.time())
            reader = lobby.Request(path, started_after=time.time() - 60)
            with Counted() as count:
                reader.poll()
                self.assertGreaterEqual(count.take(), SIZE)                 # its rows from the start, once
                for _ in range(5):
                    added = grow(path)
                    reader.poll()
                    self.assertLessEqual(count.take(), added + HEAD)
                grow(path, b'[X4LAN] LOBBY REQUEST RESYNC\n')
                self.assertEqual(reader.poll(), 'RESYNC')


class LogScanTests(unittest.TestCase):
    def test_a_wait_for_a_row_reads_each_byte_once_and_finds_a_row_split_across_reads(self):
        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp) / 'x4ls-c1.log'
            big_log(path, time.time())
            row = netlobby.SESSION_ENDED_ROW
            scan = netlobby.LogScan(path, row, 0)
            with Counted() as count:
                self.assertIsNone(scan.find())
                self.assertLessEqual(count.take(), SIZE + 4096)             # the round's rows once
                for _ in range(5):
                    added = grow(path)
                    self.assertIsNone(scan.find())
                    self.assertLessEqual(count.take(), added)               # unfixed (log_find): 100 MB a turn
                at = path.stat().st_size
                grow(path, row[:5].encode())                                # the row half written
                self.assertIsNone(scan.find())
                grow(path, row[5:].encode() + b' cause=resync\n')
                self.assertEqual(scan.find(), at + len(row))
                self.assertEqual(scan.find(), netlobby.log_find(path, row, 0))

    def test_host_end_seen_reads_the_rounds_rows_once(self):
        class Game:
            class proc:
                @staticmethod
                def poll():
                    return None
        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp) / 'x4ls-c1.log'
            big_log(path, time.time())
            game = Game()
            game.log_path = path
            with Counted() as count:
                self.assertFalse(netlobby.host_end_seen(game, 0, lambda text: None, wait_s=0.5, poll_s=0.05))
                self.assertLessEqual(count.take(), SIZE + 4096)             # unfixed: ~10 times the log


if __name__ == '__main__':
    unittest.main()
