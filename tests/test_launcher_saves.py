"""Periodic saves: the play overlay's --save-every and x4ls play's collection (tools/build_play_overlay.py,
src/lockstep/launcher/saves.py). Synthetic: files and log rows made here, no X4."""
import errno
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

    def test_after_a_desync_the_last_before_it_the_first_after_it_and_the_newest_stay(self):
        ticks = [18000, 36000, 54000, 72000, 90000, 108000, 126000, 144000, 162000]
        self.assertEqual(saves.keep_ticks(ticks, 3, 88552), {36000, 54000, 72000, 90000, 126000, 144000, 162000})
        self.assertEqual(saves.keep_ticks(ticks, 2, 88552), {54000, 72000, 90000, 144000, 162000})
        self.assertEqual(saves.keep_ticks(ticks, 3, 90000), saves.keep_ticks(ticks, 3, 88552))   # a save at the tick itself is after
        self.assertEqual(saves.keep_ticks(ticks[:5], 3, 88552), {36000, 54000, 72000, 90000})

    def test_an_hour_after_a_short_difference_the_newest_autosaves_are_there(self):
        kept = set()
        for tick in range(9000, 9000 * 13, 9000):   # as prune() does: each look sees what the look before it left
            kept = saves.keep_ticks(kept | {tick}, 3, 577)
        self.assertEqual(kept, {9000, 90000, 99000, 108000})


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
        self.addCleanup(lambda: self.keeper.zipper.wait(30))   # before the folder goes: Windows deletes no file that is still being zipped

    def save(self, client, tick, body=None, ext='xml.gz'):
        body = body or f'world {tick} client {client}'.encode()
        (self.profiles[client] / f'mpsave/s{tick}.{ext}').write_bytes(body)
        self.assertTrue(self.keeper.line(client, row(tick, body, ext=ext), self.profiles[client]))
        return body

    def told(self):
        said = []
        self.keeper.notice = said.append
        return said

    def listed(self):
        """The autosaves the list of saved games would show: a file and its record that belong together."""
        out = []
        for path in sorted(self.keeper.folder.glob('*.json')) if self.keeper.folder.is_dir() else []:
            data = json.loads(path.read_text(encoding='utf-8'))
            file = path.with_name(data['file'])
            if hashlib.sha256(file.read_bytes()).hexdigest() == data['sha256']:
                out.append(data['tick'])
        return out

    def test_a_tests_saves_behind_opened_sectors_all_stay_and_are_in_no_list(self):
        for tick in range(1000, 1600, 100):
            for client in (1, 2):
                self.assertTrue(self.keeper.line(client, f'[X4LAN] NATIVE_GATE PERIODIC_SAVE armed tick={tick} at={tick - 2} for=opening opened=1a/1 nth=1',
                                                 self.profiles[client]))
                self.save(client, tick)
        self.save(1, 1700)   # an autosave beside them
        self.keeper.poll()
        self.assertEqual(sorted(p.name for p in (self.keeper.folder / 'openings').iterdir()),
                         sorted(f'c{k}-t{t}.xml.gz' for k in (1, 2) for t in range(1000, 1600, 100)))
        self.assertEqual(self.listed(), [1700])

    def test_a_full_disk_at_the_record_the_game_goes_on_and_the_save_is_listed_once_there_is_room(self):
        said = self.told()
        self.save(1, 18000)
        full = mock.Mock(side_effect=OSError(errno.ENOSPC, 'No space left on device'))
        with mock.patch.object(saves, 'write_record', full), mock.patch.object(saves, 'RETRY_S', 0):
            for _ in range(5):
                self.keeper.poll()
        self.assertEqual((len(said), self.listed(), self.keeper.trouble), (1, [], True))
        self.assertIn('Autosave failed: the disk is full', said[0])
        self.assertEqual(sum('No space left' in line for line in self.log), 1)
        self.keeper.owed_at = 0
        self.keeper.poll()
        self.assertEqual((said[1:], self.listed(), self.keeper.trouble, self.keeper.owed), ([None], [18000], False, {}))

    def test_a_full_disk_at_the_copy_the_save_stays_with_x4_until_there_is_room(self):
        said = self.told()
        self.save(1, 18000)
        source = self.profiles[1] / 'mpsave/s18000.xml.gz'
        with mock.patch.object(saves, '_move_replace', mock.Mock(side_effect=OSError(errno.ENOSPC, 'No space left on device'))), \
                mock.patch.object(saves, 'RETRY_S', 0):
            for _ in range(40):   # more looks than a file X4 holds gets
                self.keeper.poll()
        self.assertEqual((len(said), self.listed(), source.exists()), (1, [], True))
        self.keeper.pending[0]['again'] = 0
        self.keeper.poll()
        self.assertEqual((said[1:], self.listed(), source.exists()), ([None], [18000], False))

    def test_the_saves_drive_is_gone_and_comes_back(self):
        said = self.told()
        real = self.keeper.folder
        block = Path(self.dir.name) / 'no-drive'
        block.write_text('')   # a file where the folder should be: every way into it fails, as on a drive that is gone
        self.keeper.folder = block / 'saves'
        self.save(1, 18000)
        for _ in range(3):
            self.keeper.poll()
        self.keeper.finish(timeout=1, local_wait=0)
        self.assertEqual((len(said), len(self.keeper.pending)), (1, 1))
        self.assertIn('the saves folder cannot be written', said[0])
        self.keeper.folder = real
        self.keeper.pending[0]['again'] = 0
        self.keeper.poll()
        self.assertEqual((said[1:], self.listed()), ([None], [18000]))

    def test_no_disk_error_leaves_the_look_wherever_it_comes_up(self):
        said = self.told()
        self.save(1, 18000)
        with mock.patch.object(saves, 'sha256', mock.Mock(side_effect=OSError(errno.ENODEV, 'no such device'))), \
                mock.patch.object(saves, 'RETRY_S', 0):
            self.keeper.poll()
        self.assertEqual(len(said), 1)
        self.keeper.poll()
        self.assertEqual((said[1:], self.listed()), ([None], [18000]))   # its file had been moved already

    def test_an_error_at_one_waiting_save_never_takes_another_one_again(self):
        """A drive that comes back finds two autosaves waiting. The first is taken and renamed inside, the drive goes away in the
        second: at the next look the first was taken again, no longer the bytes X4 announced, and its record said 'not
        verified', which Continue refuses (by v3-apart, 24 Dec)."""
        for tick in (18000, 36000):
            self.save(1, tick)
        real = saves.sha256

        def gone(path):
            if 't36000' in Path(path).name:
                raise OSError(errno.ENODEV, 'no such device')
            return real(path)
        with mock.patch.object(saves, 'sha256', gone), mock.patch.object(saves, 'RETRY_S', 0):
            self.keeper.poll()
            self.assertEqual([item['tick'] for item in self.keeper.pending], [36000])
            for path in self.keeper.kept[18000].values():   # as the rename inside leaves it: other bytes than X4 announced
                path.write_bytes(path.read_bytes() + b'renamed')
            self.keeper.poll()
        self.keeper.poll()
        records = [json.loads(p.read_text(encoding='utf-8')) for p in sorted(self.keeper.folder.glob('c1-t*.json'))]
        self.assertEqual({r['tick']: r['verified'] for r in records}, {18000: True, 36000: True})
        self.assertEqual((self.keeper.pending, self.keeper.trouble), ([], False))

    def test_a_drive_that_goes_away_right_after_the_move_does_not_lose_the_save(self):
        """The file is in the run folder, its record is not, and the drive is still gone at the next look: the save was
        forgotten, a good file without a record that no list of saves shows (by v3-apart, 24 Dec)."""
        for suffix in ('.xml.gz', '.xml'):   # .xml: a profile that writes its saves uncompressed
            with self.subTest(suffix):
                tick = 18000 if suffix == '.xml.gz' else 36000
                self.save(1, tick)
                if suffix == '.xml':
                    file = self.profiles[1] / 'mpsave' / f's{tick}.xml.gz'
                    file.rename(file.with_suffix(''))
                gone = OSError(errno.ENODEV, 'no such device')
                with mock.patch.object(saves, 'RETRY_S', 0):
                    with mock.patch.object(saves, 'sha256', mock.Mock(side_effect=gone)):
                        self.keeper.poll()
                    with mock.patch.object(Path, 'mkdir', mock.Mock(side_effect=gone)), mock.patch.object(Path, 'is_dir', lambda path: False):
                        self.keeper.poll()
                    self.assertEqual([item['tick'] for item in self.keeper.pending], [tick])
                    self.keeper.poll()
                self.assertEqual(self.keeper.pending, [])
                self.assertIn(tick, self.keeper.kept)
        self.save(1, 54000)   # moved, and then somebody deleted it: not waited for
        with mock.patch.object(saves, 'RETRY_S', 0):
            with mock.patch.object(saves, 'sha256', mock.Mock(side_effect=OSError(errno.ENODEV, 'no such device'))):
                self.keeper.poll()
            self.keeper.pending[0]['moved'].unlink()
            self.keeper.poll()
        self.assertEqual(self.keeper.pending, [])

    def test_a_copy_to_another_drive_that_cannot_end_is_not_begun(self):
        source, target = Path(self.dir.name) / 'a.xml.gz', Path(self.dir.name) / 'other' / 'a.xml.gz'
        source.write_bytes(b'x' * 1000)
        with mock.patch.object(Path, 'replace', side_effect=OSError(errno.EXDEV, 'another drive')), \
                mock.patch.object(saves.shutil, 'disk_usage', return_value=mock.Mock(free=2000)), \
                mock.patch.object(saves.shutil, 'copy2') as copy, self.assertRaises(OSError) as raised:
            saves._move_replace(source, target)
        self.assertEqual((raised.exception.errno, copy.called, source.exists()), (errno.ENOSPC, False, True))

    def test_a_drive_gone_for_hours_does_not_fill_x4s_folder(self):
        with mock.patch.object(saves, '_move_replace', mock.Mock(side_effect=OSError(errno.ENODEV, 'no such device'))), \
                mock.patch.object(saves, 'RETRY_S', 0):
            for tick in range(18000, 18000 * 9, 18000):
                self.save(1, tick)
                self.keeper.poll()
        self.assertEqual(sorted(p.name for p in (self.profiles[1] / 'mpsave').iterdir()), ['s126000.xml.gz', 's144000.xml.gz'])

    def test_a_moved_autosave_that_makes_room_leaves_no_file_behind(self):
        with mock.patch.object(self.keeper, 'index', mock.Mock(side_effect=OSError(errno.ENOSPC, 'No space left on device'))), \
                mock.patch.object(saves, 'RETRY_S', 0):
            for tick in range(18000, 18000 * 6, 18000):   # each is moved, none gets its record
                self.save(1, tick)
                self.keeper.poll()
        folder = Path(self.dir.name) / 'run/saves'
        self.assertEqual(sorted(p.name for p in folder.glob('c*.xml*')), ['c1-t72000.xml.gz', 'c1-t90000.xml.gz'])

    def test_the_last_look_writes_what_was_owed(self):
        self.save(1, 18000)
        with mock.patch.object(saves, 'write_record', mock.Mock(side_effect=OSError(errno.ENOSPC, 'full'))):
            self.keeper.poll()
        self.assertEqual(self.listed(), [])
        self.keeper.finish(timeout=5, local_wait=0)
        self.assertEqual(self.listed(), [18000])

    def test_a_save_x4_could_not_write_is_told_once_until_one_is_written_again(self):
        said = self.told()
        failed = '[X4LAN] NATIVE_GATE ERROR PERIODIC_SAVE_FAILED tick=%d state=failed why=%s retry=0 at=1'
        with mock.patch.object(saves.shutil, 'disk_usage', return_value=mock.Mock(free=1000)):
            for tick in (18000, 36000):
                self.keeper.line(1, failed % (tick, 'save_file'), self.profiles[1])
            self.keeper.line(1, failed % (37000, 'is_saving_possible_9'), self.profiles[1])
        self.assertEqual(said, ['Autosave failed: the disk is full. The game goes on.'])
        self.save(1, 54000)
        self.assertEqual(said[1:], [None])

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
        self.assertEqual(json.loads(path.read_text(encoding='utf-8')), {'sha256': 'new'})
        self.assertGreaterEqual(len(tries), 4)   # a loaded PC refuses the real one, too, now and then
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
        self.assertEqual(self.names(), ['c1-t108000.xml.gz', 'c1-t36000.xml.gz', 'c1-t54000.xml.gz', 'c1-t72000.xml.gz',
                                        'c1-t90000.xml.gz'])
        self.save(1, 126000)
        self.keeper.poll(first_desync=60000)
        self.assertEqual(self.names(), ['c1-t108000.xml.gz', 'c1-t126000.xml.gz', 'c1-t36000.xml.gz', 'c1-t54000.xml.gz',
                                        'c1-t72000.xml.gz'])   # the first after it, and the newest two (keep=2)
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

    def test_a_play_overlay_saves_every_twenty_minutes_by_default(self):
        sets, recipe = self.build()
        self.assertIn('native_gate_save_every=36000', sets)
        self.assertIn('native_gate_save_keep=3', sets)
        self.assertEqual(recipe['save_every'], 20)
        self.assertIs(recipe['save_every_known'], True)

    def test_the_interval_is_set_in_minutes_and_zero_is_none(self):
        sets, recipe = self.build('--save-every', '2.5', '--save-keep', '5')
        self.assertIn('native_gate_save_every=4500', sets)
        self.assertIn('native_gate_save_keep=5', sets)
        self.assertEqual(recipe['save_every'], 2.5)
        sets, recipe = self.build('--save-every', '0')
        self.assertFalse(any(s.startswith('native_gate_save_') for s in sets))
        self.assertEqual(recipe['save_every'], 0)

    def test_a_game_with_open_slots_saves_like_any_other(self):
        # 27 Dec: off there from 16 Nov on, so a host who left places open had no autosave at all.
        sets, recipe = self.build('--players', '3', '--open', '3')
        self.assertIn('native_gate_save_every=36000', sets)
        self.assertIn('native_gate_save_keep=3', sets)
        self.assertEqual((recipe['open'], recipe['save_every']), ([3], 20))
        sets, recipe = self.build('--players', '3', '--open', '3', '--save-every', '0')     # off stays off
        self.assertFalse(any(s.startswith('native_gate_save_') for s in sets))
        self.assertEqual(recipe['save_every'], 0)

    def test_no_saves_by_default_with_linux_clients(self):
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
