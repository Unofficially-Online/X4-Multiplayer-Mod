"""savepack: a session save packed for the master's upload and unpacked again to the very same bytes (synthetic saves)."""
import gzip
import hashlib
import json
import random
import sys
import tempfile
import unittest
import zlib
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / 'src'))
sys.path.insert(0, str(Path(__file__).resolve().parent))

from lockstep.launcher import milestone, savepack  # noqa: E402


def synthetic_xml(lines=40000, seed=7):
    """Save-like XML: many short elements, ids and numbers (a real save packs alike: xz about 40 % of gzip level 1)."""
    rng = random.Random(seed)
    rows = ['<?xml version="1.0" encoding="UTF-8"?>', '<savegame>', '<universe>']
    for k in range(lines):
        rows.append(f'<component class="{rng.choice(("ship_s", "ship_m", "station", "zone"))}" '
                    f'macro="{rng.choice(("arg", "par", "tel", "spl"))}_{rng.randrange(40)}_macro" '
                    f'id="[0x{rng.randrange(1 << 24):x}]" owner="{rng.choice(("argon", "paranid", "player"))}" '
                    f'x="{rng.randrange(-50, 50) * 1000}" y="{rng.randrange(10) * 100}" knownto="player">\n'
                    f'<connections>\n<connection connection="con_{rng.randrange(8)}"/>\n</connections>\n</component>')
    rows += ['</universe>', '</savegame>', '']
    return '\n'.join(rows).encode()


def sha(path):
    return hashlib.sha256(Path(path).read_bytes()).hexdigest()


class PackTests(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory()
        self.root = Path(self.temp.name)
        self.xml = synthetic_xml()

    def tearDown(self):
        self.temp.cleanup()

    def continue_save(self, level=1, name='session-save.xml.gz'):
        """A session save as a continue writes it: milestone.gz_writer, a write per line."""
        path = self.root / name
        writer = milestone.gz_writer(path, level)
        for line in self.xml.splitlines(keepends=True):
            writer.write(line)
        writer.close()
        return path

    def round_trip(self, save):
        packed, back = self.root / 'save.pack', self.root / 'back' / 'session-save.xml.gz'
        back.parent.mkdir(exist_ok=True)
        header = savepack.pack(save, packed)
        self.assertTrue(savepack.is_pack(packed))
        self.assertFalse(savepack.is_pack(save))
        savepack.unpack(packed, back, expect_sha=sha(save))
        self.assertEqual(back.read_bytes(), save.read_bytes())
        return header, packed

    def test_a_continue_save_comes_back_byte_for_byte_and_smaller(self):
        save = self.continue_save()
        header, packed = self.round_trip(save)
        self.assertEqual((header['level'], header['sha256'], header['xml_size']), (1, sha(save), len(self.xml)))
        self.assertLess(packed.stat().st_size, save.stat().st_size * 0.7)
        self.assertEqual(gzip.decompress(save.read_bytes()), self.xml)

    def test_other_levels_and_headers_are_found_and_kept(self):
        for level in (6, 9, 5):
            with self.subTest(level=level):
                header, _ = self.round_trip(self.continue_save(level, f'save-{level}.xml.gz'))
                self.assertEqual(header['level'], level)
        plain = self.root / 'plain.xml.gz'   # zlib's own gzip header (no file name, mtime 0), the XML deflated in one call
        plain.write_bytes(gzip.compress(self.xml, compresslevel=1, mtime=0))
        self.round_trip(plain)

    def test_a_save_another_writer_made_is_not_packed(self):
        packer = zlib.compressobj(1, zlib.DEFLATED, -15, 9)   # another memory level: another deflate stream
        body = packer.compress(self.xml) + packer.flush()
        other = self.root / 'other.xml.gz'
        other.write_bytes(b'\x1f\x8b\x08\x00\x00\x00\x00\x00\x04\xff' + body
                          + zlib.crc32(self.xml).to_bytes(4, 'little') + len(self.xml).to_bytes(4, 'little'))
        self.assertEqual(gzip.decompress(other.read_bytes()), self.xml)
        with self.assertRaises(savepack.PackError):
            savepack.pack(other, self.root / 'other.pack')
        self.assertFalse((self.root / 'other.pack').exists())
        flushed = zlib.compressobj(1, zlib.DEFLATED, -15)   # a flush in the middle (a writer's sync point)
        half = len(self.xml) // 2
        body = flushed.compress(self.xml[:half]) + flushed.flush(zlib.Z_FULL_FLUSH) + flushed.compress(self.xml[half:])
        other.write_bytes(b'\x1f\x8b\x08\x00\x00\x00\x00\x00\x04\xff' + body + flushed.flush()
                          + zlib.crc32(self.xml).to_bytes(4, 'little') + len(self.xml).to_bytes(4, 'little'))
        with self.assertRaises(savepack.PackError):
            savepack.pack(other, self.root / 'other.pack')

    def test_two_gzip_members_cut_saves_and_no_gzip_are_refused(self):
        save = self.continue_save()
        two = self.root / 'two.xml.gz'
        two.write_bytes(save.read_bytes() + gzip.compress(b'<more/>'))
        cut = self.root / 'cut.xml.gz'
        cut.write_bytes(save.read_bytes()[:-1000])
        text = self.root / 'text.xml.gz'
        text.write_bytes(self.xml)
        for path in (two, cut, text):
            with self.subTest(path=path.name), self.assertRaises(savepack.PackError):
                savepack.pack(path, self.root / 'x.pack')

    def test_a_damaged_or_foreign_pack_is_refused_and_leaves_no_save(self):
        save = self.continue_save()
        packed = self.root / 'save.pack'
        savepack.pack(save, packed)
        data = packed.read_bytes()
        back = self.root / 'back.xml.gz'
        with self.assertRaises(savepack.PackError):
            savepack.unpack(packed, back, expect_sha='0' * 64)   # not the session's save
        flipped = self.root / 'flipped.pack'
        flipped.write_bytes(data[:-5000] + bytes([data[-5000] ^ 0xff]) + data[-4999:])
        cut = self.root / 'cut.pack'
        cut.write_bytes(data[:-100])
        longer = self.root / 'longer.pack'
        longer.write_bytes(data + b'junk')
        length = int.from_bytes(data[len(savepack.MAGIC):len(savepack.MAGIC) + 4], 'big')
        start = len(savepack.MAGIC) + 4
        header = json.loads(data[start:start + length])
        for change in ({'format': 'x4mp-save-pack-9'}, {'chunk': 4096}, {'level': 0}):
            bad = dict(header, **change)
            text = json.dumps(bad).encode()
            (self.root / 'header.pack').write_bytes(savepack.MAGIC + len(text).to_bytes(4, 'big') + text + data[start + length:])
            with self.subTest(change=change), self.assertRaises(savepack.PackError):
                savepack.unpack(self.root / 'header.pack', back)
        for path in (flipped, cut, longer, save):
            with self.subTest(path=path.name), self.assertRaises(savepack.PackError):
                savepack.unpack(path, back)
        self.assertFalse(back.exists())
        self.assertFalse(back.with_name(back.name + '.part').exists())

    def test_another_zlib_on_the_joiner_is_named(self):
        save = self.continue_save()
        packed = self.root / 'save.pack'
        savepack.pack(save, packed)
        data = packed.read_bytes()
        start = len(savepack.MAGIC) + 4
        length = int.from_bytes(data[len(savepack.MAGIC):start], 'big')
        header = json.loads(data[start:start + length])
        header.update(zlib='0.9.9', level=9 if header['level'] != 9 else 1)   # the joiner then makes other bytes
        text = json.dumps(header).encode()
        packed.write_bytes(savepack.MAGIC + len(text).to_bytes(4, 'big') + text + data[start + length:])
        with self.assertRaises(savepack.PackError) as caught:
            savepack.unpack(packed, self.root / 'back.xml.gz')
        self.assertIn('zlib 0.9.9', str(caught.exception))

    def test_progress_and_cancel(self):
        save = self.continue_save()
        seen = []
        savepack.pack(save, self.root / 'save.pack', progress=seen.append)
        self.assertTrue(seen and seen[-1] == 1.0 and seen == sorted(seen))

        class Cancelled(Exception):
            pass

        def cancel():
            raise Cancelled()
        with self.assertRaises(Cancelled):
            savepack.pack(save, self.root / 'other.pack', check=cancel)
        self.assertEqual(sorted(p.name for p in self.root.iterdir()), ['save.pack', 'session-save.xml.gz'])


class PackJobTests(unittest.TestCase):
    setUp, tearDown, continue_save = PackTests.setUp, PackTests.tearDown, PackTests.continue_save

    def test_the_pack_on_its_own_thread_and_a_stop(self):
        save = self.continue_save()
        job = savepack.PackJob(save, self.root / 'save.pack')
        seen = []
        path, header = job.wait(progress=seen.append, every=0.01)
        self.assertEqual(header['sha256'], sha(save))
        self.assertTrue(savepack.is_pack(path))
        self.assertEqual(job.thread.name, 'save-pack')
        stopped = savepack.PackJob(save, self.root / 'stopped.pack')
        stopped.stop()
        self.assertFalse((self.root / 'stopped.pack').exists())

        class Gone(Exception):
            pass

        def gone():
            raise Gone()
        waited = savepack.PackJob(save, self.root / 'gone.pack')
        with self.assertRaises(Gone):
            waited.wait(check=gone, every=0.0001)
        self.assertTrue(waited.finished.is_set())
        self.assertFalse((self.root / 'gone.pack').exists())

    def test_a_failed_pack_is_the_waiters_error(self):
        text = self.root / 'text.xml.gz'
        text.write_bytes(self.xml)
        with self.assertRaises(savepack.PackError):
            savepack.PackJob(text, self.root / 'x.pack').wait(every=0.01)

    def test_other_zlib_runtime_unpacks_verified_xml(self):
        from unittest import mock
        save = self.root / 'cross.xml.gz'
        with gzip.open(save, 'wb', compresslevel=1) as f:
            f.write(self.xml)
        packed = self.root / 'cross.pack'
        header = savepack.pack(save, packed)
        self.assertEqual(header['xml_sha256'], hashlib.sha256(self.xml).hexdigest())
        # Simulate Linux zlib-ng producing different deflate bytes (level 6 vs level 1) for the exact same XML.
        orig_deflater = savepack.deflater
        with mock.patch.object(savepack.zlib, 'ZLIB_RUNTIME_VERSION', '1.3.1.zlib-ng'), \
                mock.patch.object(savepack, 'deflater', lambda _lvl: orig_deflater(6)):
            with self.assertRaises(savepack.PackError) as ctx:
                savepack.unpack(packed, self.root / 'strict.xml.gz', expect_sha=header['sha256'])
            self.assertIn('zlib-ng', str(ctx.exception))
            out = savepack.unpack(packed, self.root / 'cross-out.xml.gz', expect_sha=header['sha256'],
                                  allow_other_zlib=True)
        self.assertNotEqual(out.read_bytes(), save.read_bytes())
        with gzip.open(out, 'rb') as f:
            self.assertEqual(f.read(), self.xml)

    def test_parallel_gzip_save_packs_and_unpacks_byte_for_byte(self):
        """A save written by milestone._ParallelGzip (multi-threaded deflate with Z_SYNC_FLUSH pieces) packs
        with piece size in the header and unpacks byte-for-byte identically to the original .xml.gz."""
        from unittest import mock
        from lockstep.launcher import milestone
        piece = 64 * 1024
        big_xml = self.xml * 6   # ~300 KB -> spans multiple 64 KiB parallel pieces
        save = self.root / 'parallel.xml.gz'
        with mock.patch.object(milestone, 'GZ_PIECE', piece), \
             mock.patch.object(savepack, 'PARALLEL_PIECE', piece):
            with milestone.gz_writer(save, threads=4) as writer:
                self.assertIsInstance(writer.raw, milestone._ParallelGzip)
                writer.write(big_xml)
            packed = self.root / 'parallel.pack'
            header = savepack.pack(save, packed)
            self.assertEqual(header.get('piece'), piece)
            self.assertEqual(header['sha256'], hashlib.sha256(save.read_bytes()).hexdigest())
            self.assertEqual(header['xml_sha256'], hashlib.sha256(big_xml).hexdigest())
            out = savepack.unpack(packed, self.root / 'parallel-out.xml.gz', expect_sha=header['sha256'])
            self.assertEqual(out.read_bytes(), save.read_bytes())


if __name__ == '__main__':
    unittest.main()
