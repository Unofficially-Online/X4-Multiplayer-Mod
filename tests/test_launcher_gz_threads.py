"""The continued save deflated on several threads (milestone.gz_writer, X4MP_GZ_THREADS; resync-time-6, 18 Dec): one gzip
member whose text is the very text one thread writes, for any size and any way of writing; and a continue's save the same
text with the switch on and off (synthetic saves, tests.test_launcher_milestone's). OFF by default (savepack)."""
import gzip
import os
import tempfile
import unittest
import zlib
from pathlib import Path
from unittest import mock

import test_launcher_milestone as base
from lockstep.launcher import milestone  # noqa: E402 (tests.test_launcher_milestone puts src on the path)


def one_member(raw):
    z = zlib.decompressobj(31)
    text = z.decompress(raw) + z.flush()
    return text if z.eof and not z.unused_data else None


class ParallelGzipTests(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.addCleanup(self.tmp.cleanup)
        self.root = Path(self.tmp.name)

    def written(self, pieces, threads, level=1):
        path = self.root / f'out-{threads}.gz'
        with milestone.gz_writer(path, level, threads) as w:
            for piece in pieces:
                w.write(piece)
        return path.read_bytes()

    def test_the_text_is_the_one_thread_text_in_one_member(self):
        line = b'  <component class="ship_s" macro="ship_arg_s_scout_01_a_macro" id="[0x6a0e2]">\r\n'
        texts = [b'', b'x', line * 3, bytes(range(256)) * 5000, (line * 40000) + b'<end/>']
        with mock.patch.object(milestone, 'GZ_PIECE', 64 << 10):   # many pieces from a small text
            for text in texts:
                for threads in (2, 3, 8):
                    for pieces in ([text], [text[i:i + 777] for i in range(0, len(text), 777)],
                                   [memoryview(text)[i:i + (100 << 10)] for i in range(0, len(text), 100 << 10)]):
                        raw = self.written(pieces, threads)
                        self.assertEqual(one_member(raw), text)
                        self.assertEqual(gzip.decompress(raw), text)
                one = self.written([text], 1)
                self.assertEqual(gzip.decompress(one), text)

    def test_a_reference_reaches_back_across_pieces(self):   # the 32 KB before a piece prime its deflate
        text = os.urandom(20 << 10) * 12
        with mock.patch.object(milestone, 'GZ_PIECE', 48 << 10):
            raw = self.written([text], 4)
        self.assertEqual(one_member(raw), text)
        self.assertLess(len(raw), 2 * (20 << 10))   # a later piece references the text before it (within 32 KB)

    def test_the_switch(self):
        self.assertEqual(milestone.gz_threads({milestone.GZ_THREADS_SWITCH: '0'}), 1)
        self.assertEqual(milestone.gz_threads({milestone.GZ_THREADS_SWITCH: '1'}), 1)
        self.assertEqual(milestone.gz_threads({milestone.GZ_THREADS_SWITCH: '6'}), 6)
        with mock.patch.object(os, 'cpu_count', return_value=16):
            self.assertEqual(milestone.gz_threads({}), 4)   # on by default now that savepack supports parallel gzip
            self.assertEqual(milestone.gz_threads({milestone.GZ_THREADS_SWITCH: 'auto'}), 4)
        with mock.patch.object(os, 'cpu_count', return_value=1):
            self.assertEqual(milestone.gz_threads({}), 1)
            self.assertEqual(milestone.gz_threads({milestone.GZ_THREADS_SWITCH: 'auto'}), 1)


class ContinueGzThreadsTests(unittest.TestCase):
    setUp, milestone, prepare = base.ContinueTests.setUp, base.ContinueTests.milestone, base.ContinueTests.prepare

    def made(self, threads):
        new = self.root / 'new'
        if new.exists():
            import shutil
            shutil.rmtree(new)
        rows = []
        with mock.patch.dict(os.environ, {milestone.GZ_THREADS_SWITCH: threads}), \
                mock.patch.object(milestone, 'GZ_PIECE', 4 << 10):
            result, _ = self.prepare(self.milestone(), log=rows.append)
        self.assertEqual(result['outcome'], 'ready')
        raw = (new / milestone.SESSION_SAVE).read_bytes()
        return one_member(raw), rows

    def test_the_continued_save_is_the_same_text_on_one_thread_or_four(self):
        one, _ = self.made('1')
        four, rows = self.made('4')
        self.assertIsNotNone(one)
        self.assertEqual(one, four)
        self.assertTrue(any('stages after the copy' in r and 'deflate threads 4' in r for r in rows), rows[-5:])


if __name__ == '__main__':
    unittest.main()
