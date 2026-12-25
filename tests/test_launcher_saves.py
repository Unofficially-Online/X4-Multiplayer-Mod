"""Periodic saves: the play overlay's --save-every and x4ls play's collection (tools/build_play_overlay.py,
src/lockstep/launcher/saves.py). Synthetic: files and log rows made here, no X4."""
import gzip
import hashlib
import json
from pathlib import Path
import sys
import tempfile
import threading
import unittest
from unittest import mock

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / 'src'))
sys.path.insert(0, str(ROOT / 'tools'))
import build_play_overlay  # noqa: E402
from lockstep.launcher import saves  # noqa: E402


def row(tick, body, ms=2800, ext='xml.gz'):
    return (f'[=ERROR=] 12.3 [X4LAN] NATIVE_GATE PERIODIC_SAVE saved tick={tick} file=mpsave/s{tick}.{ext} bytes={len(body)} '
            f'sha256={hashlib.sha256(body).hexdigest()} ms={ms} at={tick + 1}')


class KeepTests(unittest.TestCase):
    def test_in_sync_the_newest_ticks_stay(self):
        self.assertEqual(saves.keep_ticks([18000, 36000, 54000, 72000], 3), {36000, 54000, 72000})
        self.assertEqual(saves.keep_ticks([18000], 3), {18000})

    def test_after_a_desync_the_last_before_it_and_the_first_after_it_stay(self):
        ticks = [18000, 36000, 54000, 72000, 90000, 108000, 126000]
        self.assertEqual(saves.keep_ticks(ticks, 3, 88552), {36000, 54000, 72000, 90000})
        self.assertEqual(saves.keep_ticks(ticks, 2, 88552), {54000, 72000, 90000})
        self.assertEqual(saves.keep_ticks(ticks, 3, 90000), {36000, 54000, 72000, 90000})   # a save at the tick itself is after
        self.assertEqual(saves.keep_ticks(ticks, 3, 500), {18000})


class CollectorTests(unittest.TestCase):
    def setUp(self):
        self.dir = tempfile.TemporaryDirectory()
        self.addCleanup(self.dir.cleanup)
        root = Path(self.dir.name)
        self.profiles = {k: root / f'profile{k}/save' for k in (1, 2)}
        for folder in self.profiles.values():
            (folder / 'mpsave').mkdir(parents=True)
        self.log = []
        self.keeper = saves.Collector(root / 'run/saves', keep=2, tick_hz=30, log=self.log.append)

    def save(self, client, tick, body=None, ext='xml.gz'):
        body = body or f'world {tick} client {client}'.encode()
        (self.profiles[client] / f'mpsave/s{tick}.{ext}').write_bytes(body)
        self.assertTrue(self.keeper.line(client, row(tick, body, ext=ext), self.profiles[client]))
        return body

    def test_a_raw_save_is_gzipped_off_the_step_and_its_sidecar_names_the_gz(self):
        # native_gate_save_raw: the gate's row names s<T>.xml and the XML's hash; collected and checked as it is, then gzipped.
        body = b'<savegame>' + b'x' * 200000 + b'</savegame>'
        self.save(1, 18000, body, ext='xml')
        self.keeper.poll()
        self.keeper.finish(30)
        folder = Path(self.dir.name) / 'run/saves'
        self.assertEqual(self.names(), ['c1-t18000.xml.gz'])
        gz = folder / 'c1-t18000.xml.gz'
        self.assertEqual(gzip.decompress(gz.read_bytes()), body)
        data = json.loads((folder / 'c1-t18000.json').read_text())
        self.assertEqual((data['file'], data['sha256'], data['bytes']), (gz.name, hashlib.sha256(gz.read_bytes()).hexdigest(), gz.stat().st_size))
        self.assertEqual((data['xml_sha256'], data['xml_bytes'], data['verified']), (hashlib.sha256(body).hexdigest(), len(body), True))
        index = [json.loads(line) for line in (folder / 'saves.jsonl').read_text().splitlines()]
        self.assertEqual([r['file'] for r in index], ['c1-t18000.xml', 'c1-t18000.xml.gz'])
        self.assertEqual(index[1]['gzip_of'], 'c1-t18000.xml')
        self.assertEqual(self.keeper.summary()['files'], ['c1-t18000.xml.gz'])
        self.assertTrue(any('gzipped to c1-t18000.xml.gz' in line for line in self.log))
        self.assertEqual(self.keeper.zipping(), 0)

    def test_a_big_saves_new_name_reaches_its_sidecar_before_the_next_save(self):
        # Over RETAG_SYNC_BYTES the name inside the save is written on the zipper's thread: the file gets another hash. The session's loop polls only while the
        # collector says there is work; a rewrite that ended between two looks waited for the next save (15 minutes), and Continue refused the file until then.
        import random
        noise = random.Random(1).randbytes(saves.RETAG_SYNC_BYTES + 100000).hex().encode()
        xml = b'<?xml version="1.0" encoding="UTF-8"?>\n<savegame>\n<info>\n<save name="s18000"/>\n</info>\n' + noise + b'</savegame>\n'
        body = gzip.compress(xml, 1)
        self.assertGreater(len(body), saves.RETAG_SYNC_BYTES)
        self.save(1, 18000, body)
        self.keeper.poll()
        self.assertTrue(self.keeper.zipper.wait(30))          # the rewrite is over before the loop looks again
        for _ in range(3):                                    # the session's loop (session.py): it polls only while there is work
            if self.keeper.pending or self.keeper.zipping():
                self.keeper.poll()
        folder = Path(self.dir.name) / 'run/saves'
        name = [n for n in self.names() if n.endswith('.xml.gz')][0]
        data = json.loads((folder / name.replace('.xml.gz', '.json')).read_text())
        raw = (folder / name).read_bytes()
        self.assertNotEqual(raw, body)                        # it was rewritten
        self.assertEqual((data['sha256'], data['bytes']), (hashlib.sha256(raw).hexdigest(), len(raw)))
        self.assertEqual(data['xml_sha256'], hashlib.sha256(body).hexdigest())
        self.assertFalse(self.keeper.zipping())

    def test_a_record_is_whole_or_the_one_before(self):
        path = Path(self.dir.name) / 'c1-t18000.json'
        saves.write_record(path, {'sha256': 'old'})
        self.assertEqual(json.loads(path.read_text(encoding='utf-8')), {'sha256': 'old'})
        with mock.patch.object(saves.os, 'fsync', side_effect=OSError('the power goes')), self.assertRaises(OSError):
            saves.write_record(path, {'sha256': 'new'})
        self.assertEqual(json.loads(path.read_text(encoding='utf-8')), {'sha256': 'old'})
        real, tries = saves.os.replace, []

        def busy(source, target):                             # a reader holds the record for three looks (Windows)
            tries.append(target)
            if len(tries) < 4:
                raise PermissionError(5, 'in use')
            return real(source, target)
        with mock.patch.object(saves.os, 'replace', busy):
            saves.write_record(path, {'sha256': 'new'})
        self.assertEqual((json.loads(path.read_text(encoding='utf-8')), len(tries)), ({'sha256': 'new'}, 4))
        self.assertEqual([p.name for p in path.parent.glob('*.part')], [])

    def test_a_raw_save_pruned_while_it_is_gzipped_goes_with_its_gz(self):
        held = threading.Event()

        def work(path, level):
            held.wait(10)
            return saves.gzip_save(path, level)
        self.keeper.zipper = saves.Gzipper(work=work)
        for tick in (18000, 36000):
            self.save(1, tick, ext='xml')
        self.keeper.poll()
        self.assertEqual(self.keeper.zipping(), 2)
        self.save(1, 54000, ext='xml')
        self.keeper.poll()   # keep=2: tick 18000 pruned while its gzip waits (its .xml still open there or not yet)
        held.set()
        self.keeper.finish(30)
        self.assertEqual(self.names(), ['c1-t36000.xml.gz', 'c1-t54000.xml.gz'])

    def test_a_save_that_cannot_be_gzipped_stays_as_it_is(self):
        def work(path, level):
            raise OSError('disk full')
        self.keeper.zipper = saves.Gzipper(work=work)
        self.save(1, 18000, ext='xml')
        self.keeper.poll()
        self.keeper.finish(10)
        self.assertEqual(self.names(), ['c1-t18000.xml'])
        self.assertTrue(any('not gzipped (disk full)' in line for line in self.log))

    def test_the_gzip_runs_at_low_priority_on_its_own_thread(self):
        seen = {}

        def work(path, level):
            seen['thread'] = threading.current_thread().name
            return saves.gzip_save(path, level)
        self.keeper.zipper = saves.Gzipper(work=work)
        with mock.patch.object(saves, '_low_priority', side_effect=lambda: seen.setdefault('low', threading.current_thread().name)):
            self.save(1, 18000, ext='xml')
            self.keeper.poll()
            self.keeper.finish(30)
        self.assertEqual(seen, {'thread': 'x4ls-gzip', 'low': 'x4ls-gzip'})

    def names(self):
        """The kept saves; each has its sidecar beside it (x4ls continue --save), pruned with it."""
        folder = Path(self.dir.name) / 'run/saves'
        saves = sorted(p.name for p in folder.glob('c*.xml*'))
        self.assertEqual(sorted(p.name for p in folder.glob('c*.json')), sorted(n.split('.')[0] + '.json' for n in saves))
        return saves

    def test_saves_move_to_the_run_folder_and_the_oldest_go(self):
        self.assertFalse(self.keeper.line(1, '[X4LAN] NATIVE_GATE PERIODIC_SAVE armed tick=18000 at=17970', self.profiles[1]))
        for tick in (18000, 36000, 54000):
            for client in (1, 2):
                self.save(client, tick)
            self.keeper.poll()
        self.assertEqual(self.names(), ['c1-t36000.xml.gz', 'c1-t54000.xml.gz', 'c2-t36000.xml.gz', 'c2-t54000.xml.gz'])
        self.assertEqual(list((self.profiles[1] / 'mpsave').iterdir()), [])   # moved, not copied
        index = [json.loads(line) for line in (Path(self.dir.name) / 'run/saves/saves.jsonl').read_text().splitlines()]
        self.assertEqual(len(index), 6)
        self.assertEqual((index[0]['tick'], index[0]['client'], index[0]['minute'], index[0]['verified']), (18000, 1, 10.0, True))
        self.assertEqual(self.keeper.summary()['ticks'], [36000, 54000])

    def test_a_desync_freezes_the_saves_before_it(self):
        for tick in (18000, 36000, 54000):
            self.save(1, tick)
        self.keeper.poll()
        self.keeper.poll(first_desync=60000)
        for tick in (72000, 90000, 108000):
            self.save(1, tick)
            self.keeper.poll(first_desync=60000)
        self.assertEqual(self.names(), ['c1-t36000.xml.gz', 'c1-t54000.xml.gz', 'c1-t72000.xml.gz'])
        self.assertEqual(sum('first desync at tick 60000' in line for line in self.log), 1)

    def test_a_file_that_differs_from_the_gates_hash_is_said(self):
        (self.profiles[1] / 'mpsave/s18000.xml.gz').write_bytes(b'other bytes')
        self.keeper.line(1, row(18000, b'what the gate hashed'), self.profiles[1])
        self.keeper.poll()
        self.assertTrue(any('SHA-256 DIFFERS' in line for line in self.log))
        self.assertFalse(json.loads((Path(self.dir.name) / 'run/saves/saves.jsonl').read_text())['verified'])

    def test_a_missing_file_is_given_up_and_a_bad_name_ignored(self):
        self.keeper.line(1, row(18000, b'x'), self.profiles[1])   # no file
        self.keeper.poll()
        self.assertEqual((self.keeper.pending, self.names()), ([], []))
        self.assertTrue(any('not collected' in line for line in self.log))
        self.keeper.line(1, row(18000, b'x').replace('mpsave/s18000', '../../elsewhere'), self.profiles[1])
        self.assertEqual(self.keeper.pending, [])

    def test_a_save_only_some_clients_made_is_named_once(self):
        self.save(1, 18000)
        self.assertTrue(self.keeper.line(2, '[X4LAN] NATIVE_GATE ERROR PERIODIC_SAVE_FAILED tick=18000 state=failed '
                                            'why=is_saving_possible retry=18300 at=18001', self.profiles[2]))
        self.keeper.poll()
        self.assertEqual(sum('PERIODIC SAVE UNEVEN at tick 18000' in line for line in self.log), 1)
        self.assertEqual(self.keeper.summary()['uneven'], [18000])
        # refused by every client alike: no difference
        for client in (1, 2):
            self.keeper.line(client, '[X4LAN] NATIVE_GATE ERROR PERIODIC_SAVE_FAILED tick=36000 state=failed why=is_saving_possible '
                                     'retry=36300 at=36001', self.profiles[client])
        self.assertEqual(self.keeper.summary()['uneven'], [18000])


class OverlayTests(unittest.TestCase):
    def build(self, *extra):
        calls = []

        def fake_step(name, cmd):
            calls.append((name, [str(c) for c in cmd]))
            if name == 'players':
                out = Path(cmd[cmd.index('--out') + 1])
                (out / 'native').mkdir(parents=True)
                (out / 'native/x4lan_gate_64.dll').write_bytes(b'gate')
                (out / 'ui').mkdir()
                (out / 'ui/config.lua.append').write_text('X4LAN_CONFIG.enabled = true\n')
            return 'ok'
        with tempfile.TemporaryDirectory() as d, mock.patch.object(build_play_overlay, 'step', fake_step):
            snap = Path(d) / 'save_009.xml.gz'
            snap.write_bytes(b'save')
            build_play_overlay.main(['--snapshot', str(snap), '--gate-dll', str(snap), '--out', str(Path(d) / 'ov'), *extra])
            players = dict(calls)['players']
            return [players[i + 1] for i, a in enumerate(players) if a == '--set'], build_play_overlay.read_recipe(Path(d) / 'ov')

    def test_a_play_overlay_saves_every_fifteen_minutes_by_default(self):
        sets, recipe = self.build()
        self.assertIn('native_gate_save_every=27000', sets)
        self.assertIn('native_gate_save_keep=3', sets)
        self.assertEqual(recipe['save_every'], 15)

    def test_the_interval_is_set_in_minutes_and_zero_is_none(self):
        sets, recipe = self.build('--save-every', '2.5', '--save-keep', '5')
        self.assertIn('native_gate_save_every=4500', sets)
        self.assertIn('native_gate_save_keep=5', sets)
        self.assertEqual(recipe['save_every'], 2.5)
        sets, recipe = self.build('--save-every', '0')
        self.assertFalse(any(s.startswith('native_gate_save_') for s in sets))
        self.assertEqual(recipe['save_every'], 0)

    def test_no_saves_by_default_with_open_slots_or_linux_clients(self):
        sets, recipe = self.build('--players', '3', '--open', '3')
        self.assertFalse(any(s.startswith('native_gate_save_') for s in sets))
        sets, recipe = self.build('--mixed-platform')
        self.assertFalse(any(s.startswith('native_gate_save_') for s in sets))
        self.assertEqual(recipe['save_every'], 0)
        # Windows defaults without a Linux twin are off for a mixed session (tools/build_play_overlay.py MIXED_PLATFORM_WINDOWS_SETS).
        for off in ('native_gate_anim_clock=false', 'native_gate_anim_clock_present=false', 'native_gate_anim_load=false',
                    'native_gate_nav_search=false',
                    'native_gate_hazard_check=false', 'native_gate_seta=false', 'native_gate_path_parallel=false', 'native_gate_path_keyed=false', 'native_gate_gravidar_overlap=false'):
            self.assertIn(off, sets)
        sets, recipe = self.build('--players', '3', '--open', '3', '--save-every', '10')   # asked for: given
        self.assertIn('native_gate_save_every=18000', sets)
        with self.assertRaisesRegex(SystemExit, 'the Linux gate has no periodic save'):
            self.build('--mixed-platform', '--save-every', '10')
        with self.assertRaisesRegex(SystemExit, 'at least 10 seconds'):
            self.build('--save-every', '0.1')

    def test_a_joiner_overlay_takes_the_sessions_interval(self):
        recipe = {'players': 3, 'mode': 'coop', 'minutes': 40.0, 'lua_block': 'Pause', 'open': [3], 'join_mode': 'report',
                  'full_logs': False, 'set': [], 'save_every': 10.0}
        cmd = build_play_overlay.joiner_command(recipe, 'j.xml.gz', 'gate.dll', 'out', 'j.x4join', 'ab' * 32)
        self.assertEqual(cmd[cmd.index('--save-every') + 1], '10.0')
        del recipe['save_every']   # an overlay from before this option: no saves on either side
        cmd = build_play_overlay.joiner_command(recipe, 'j.xml.gz', 'gate.dll', 'out', 'j.x4join', 'ab' * 32)
        self.assertEqual(cmd[cmd.index('--save-every') + 1], '0')


class CrossDeviceMoveTest(unittest.TestCase):
    def test_move_replace_falls_back_to_copy_on_exdev(self):
        import errno
        from unittest import mock

        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            src = root / 's11040.xml.gz'
            dst = root / 'milestones' / 'terran_cadet-M2-slot3.xml.gz'
            dst.parent.mkdir(parents=True)
            src.write_bytes(b'save-bytes-cross-mount')
            real_replace = Path.replace

            def fake_replace(self_path, target):
                if self_path == src:
                    raise OSError(errno.EXDEV, 'Invalid cross-device link')
                return real_replace(self_path, target)

            with mock.patch.object(Path, 'replace', fake_replace):
                saves._move_replace(src, dst)
            self.assertFalse(src.exists())
            self.assertEqual(dst.read_bytes(), b'save-bytes-cross-mount')
            self.assertFalse((dst.parent / (dst.name + '.part')).exists())


class ParallelSingleMemberGzipTest(unittest.TestCase):
    def test_parallel_retag_produces_valid_single_member_rfc1952_gzip(self):
        import zlib
        with tempfile.TemporaryDirectory() as tmp:
            p = Path(tmp) / 'periodic.xml.gz'
            # > 4 MiB uncompressed so the multi-block parallel path + GF(2) crc32_combine are exercised.
            head = b'<?xml version="1.0" encoding="UTF-8"?>\n<savegame>\n<info>\n<save name="quicksave"/>\n</info>\n'
            body = b'<component class="ship_s" id="[0x00012345]" macro="ship_arg_s_fighter_01_a_macro"/>\n' * 65000
            tail = b'</savegame>\n'
            xml = head + body + tail
            self.assertGreater(len(xml), saves._PAR_GZIP_BLOCK)
            with gzip.open(p, 'wb', compresslevel=1) as f:
                f.write(xml)
            patched = saves.patch_save_xml_name(p, 'X4 game - ParallelTest', level=1)
            self.assertIsNotNone(patched)
            gz_path, sha, size = patched
            raw = gz_path.read_bytes()
            self.assertEqual(len(raw), size)
            self.assertEqual(hashlib.sha256(raw).hexdigest(), sha)
            # Strict single-member check: zlib.decompressobj(16+15) stops after the FIRST member.
            dec = zlib.decompressobj(16 + zlib.MAX_WBITS)
            plain = dec.decompress(raw) + dec.flush()
            self.assertTrue(dec.eof)
            self.assertEqual(dec.unused_data, b'')
            expected = xml.replace(b'name="quicksave"', b'name="X4 game - ParallelTest"', 1)
            self.assertEqual(plain, expected)
            # Second call is a <1 ms header-only no-op.
            self.assertIsNone(saves.patch_save_xml_name(p, 'X4 game - ParallelTest', level=1))


if __name__ == '__main__':
    unittest.main()
