"""The desync report's pieces in src/lockstep/launcher/report.py (docs/NETPLAY.md "Problem reports"): the census records of
a running X4 (complete ones only, this game's only), which of them a desync part takes, the X4 log's window around the
desync step, the two parts (collect_desync), the game-end report without what they sent, a report by hand during a
game with the census, the throttled upload, and the analyst's end: both players' census records out of their reports
into tools/dev/census_record_diff.py naming the split (tools/dev/fetch_reports.py census). Made-up files only."""
import importlib.util
import io
import json
import os
import sys
import tempfile
import time
import unittest
import zipfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / 'src'))
sys.path.insert(0, str(ROOT / 'tests'))
from lockstep.launcher import masterclient, report  # noqa: E402
from test_report import write  # noqa: E402

spec = importlib.util.spec_from_file_location('fetch_reports', ROOT / 'tools/dev/fetch_reports.py')
fetch = importlib.util.module_from_spec(spec)
spec.loader.exec_module(fetch)

ROOTS = ('a' * 64, 'b' * 64, 'c' * 64, 'd' * 64)


def census_text(tick, rows, state_roots=ROOTS):
    """A census record as the gate writes it (session/world_hash.h world_record_row): fixed-width rows."""
    head = (f'WORLD_RECORD_1 tick={tick} objects=1000 changed={len(rows)} rows={len(rows)} '
            f'state=WORLD_IMPORTED_2:{tick}:1000:{":".join(state_roots)}\n')
    body = ''.join(f'{saved:016x} 02b66080 00000005 {parent:016x} ' + ' '.join(h * 16 for h in hashes) + '\n'
                   for saved, parent, hashes in rows)
    return head + body


def write_census(folder, k, tick, rows, state_roots=ROOTS, mtime=None):
    path = write(Path(folder) / f'x4lan-census-{k}.txt', census_text(tick, rows, state_roots).encode('ascii'), binary=True)
    if mtime is not None:
        os.utime(path, (mtime, mtime))
    return path


def x4_log(path, ticks, per_tick=40):
    """An X4 log of a session: a boot block, then rows with tick= fields (several per step)."""
    Path(path).parent.mkdir(parents=True, exist_ok=True)
    with open(path, 'w', encoding='utf-8', newline='\n') as out:
        out.write('[General] boot\n[=ERROR=] [X4LAN] NATIVE_GATE ARMED slot=p2\n' + 'boot row\n' * 200)
        for tick in range(ticks):
            for n in range(per_tick):
                out.write(f'[=ERROR=] [X4LAN] FRAME_TIMING tick={tick} part={n} sim_us=1200 padding={"x" * 40}\n')
    return Path(path)


class Census(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.root = Path(self.tmp.name)

    def tearDown(self):
        self.tmp.cleanup()

    def test_complete_records_of_this_game_only(self):
        folder = self.root / 'profile'
        write_census(folder, 0, 1800, [(1, 0, '1111')])
        old = write_census(folder, 1, 99000, [(1, 0, '1111')], mtime=time.time() - 3600)   # an earlier game's
        partial = write(folder / 'x4lan-census-2.txt', census_text(3600, [(1, 0, '1111'), (2, 0, '2222')])[:-60].encode(),
                        binary=True)
        write(folder / 'x4lan-census-3.txt', 'not a record\n')
        self.assertEqual(report.census_record(old)[1], True)
        self.assertEqual(report.census_record(partial), (3600, False))       # the writer thread is not done with it
        found = report.census_files(folder, since=time.time() - 60)
        self.assertEqual([(tick, complete) for tick, _path, complete in found], [(1800, True), (3600, False)])

    def test_the_records_around_the_desync(self):
        records = [(tick, Path(f'c{tick}'), True) for tick in (1800, 3600, 5400, 7200, 9000)]
        records.append((10800, Path('partial'), False))
        pick = lambda tick, sent=(): [t for t, _p, _c in report.pick_census(records, tick, sent)]   # noqa: E731
        self.assertEqual(pick(5000), [1800, 3600, 5400, 7200])     # the two before, the two at or after it
        self.assertEqual(pick(5400), [1800, 3600, 5400, 7200])     # a census split: its capture is the desync step
        self.assertEqual(pick(9500), [7200, 9000])                 # nothing complete after it yet
        self.assertEqual(pick(5000, sent=(1800, 3600)), [5400, 7200])   # part 2: what part 1 did not have


class Window(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.root = Path(self.tmp.name)
        self.log = x4_log(self.root / 'x4ls-c2.log', 3000)

    def tearDown(self):
        self.tmp.cleanup()

    def test_the_rows_around_a_step_and_the_logs_start(self):
        size = self.log.stat().st_size
        self.assertGreater(size, 9 * report.MIB)
        text, info = report.log_window(self.log, 1500, budget=1 * report.MIB, head=4096, block=16 * 1024)
        self.assertLess(len(text), 1 * report.MIB + 8192)
        self.assertTrue(text.startswith('[General] boot\n'))                    # the boot rows
        self.assertIn('the rows around step 1500 follow', text)
        self.assertLess(info['first'], 1500)
        self.assertGreater(info['last'], 1500)
        self.assertLess(1500 - info['first'], info['last'] - 1500)               # 40 % before, 60 % after
        window = text.split('follow (steps')[1]
        self.assertTrue(window.split('\n', 2)[1].startswith('[=ERROR=] [X4LAN] FRAME_TIMING tick='))   # whole lines
        self.assertTrue(text.endswith('left out ...]\n'))

    def test_at_the_end_of_a_growing_log(self):
        text, info = report.log_window(self.log, 2995, budget=1 * report.MIB, head=4096, block=16 * 1024)
        self.assertEqual(info['last'], 2999)
        self.assertEqual(info['end'], self.log.stat().st_size)
        self.assertNotIn('after this left out', text)
        small = write(self.root / 'small.log', b'boot\nrow tick=1\nrow tick=2\n', binary=True)
        text, info = report.log_window(small, 1)
        self.assertEqual((text, info['whole']), ('boot\nrow tick=1\nrow tick=2\n', True))


def record_log(path, first=2000, steps=2200, dumps=30000):
    """An X4 log of a parting as the probe writes it (26 Dec 2026, a game of three hours): at the step its word came
    the record of the steps before it, then the rings with their old steps, then a few rows for each step behind it."""
    row = '[=ERROR=] 100.00 [X4LAN] NATIVE_GATE '
    with open(path, 'w', encoding='utf-8', newline='\n') as out:
        out.write('[General] boot\n' + 'boot row\n' * 200)
        for tick in range(0, first + 20, 20):
            out.write(f'{row}STATUS tick={tick} {"x" * 900}\n')
        out.write(f'{row}DESYNC_RECORD first={first} at={first + 23} parts=600 from={first - 577} to={first + 23}\n')
        for tick in range(first - 577, first + 24):
            out.write(f'[X4LAN] NATIVE_GATE DIGEST_PARTS tick={tick} motion={tick:016x}\n')
        out.write(f'{row}DESYNC_MOTION first={first} from={first - 2} to={first + 23}\n')
        for tick in range(first - 1, first + 3):
            for ship in range(240):
                out.write(f'[X4LAN] NATIVE_GATE MOTION_SHIP tick={tick} key={ship:x} {"0" * 200}\n')
        for n in range(dumps // 20):
            out.write(f'[X4LAN] NATIVE_GATE WARP_RNG_ROW index={n} tick={n % 900} {"w" * 60}\n')
        for n in range(dumps):
            out.write(f'[X4LAN] NATIVE_GATE UI_LAZY_ROW index={n} tick={n % 900} chain={"c" * 60}\n')
        for tick in range(first + 24, steps):
            out.write(f'{row}DESYNC_MOTION first={first} from={tick} to={tick}\n')
    return Path(path)


class PartingWindow(unittest.TestCase):
    """26 Dec 2026: both players' reports of one parting lacked the rows that name its ship: the search by steps walked
    past the old rows dumped behind them, to the log's end."""

    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.addCleanup(self.tmp.cleanup)
        self.log = record_log(Path(self.tmp.name) / 'x4ls-c1.log')

    def window(self, tick=2000, **changed):
        return report.log_window(self.log, tick, **{'budget': 2 * report.MIB, 'head': 4096, 'block': 16 * 1024, **changed})

    def test_the_partings_own_rows_are_in_the_window(self):
        text, info = self.window()
        self.assertEqual(text.count('MOTION_SHIP tick=2000 '), 240)
        self.assertEqual(text.count('DIGEST_PARTS '), 601)
        self.assertIn('DESYNC_MOTION first=2000 from=2199 to=2199', text)   # the last step behind it too
        self.assertEqual(info['left_out'], {'UI_LAZY_ROW': 30000})
        self.assertNotIn('UI_LAZY_ROW index=', text)
        self.assertIn('WARP_RNG_ROW index=', text)                            # a ring with room stays
        self.assertIn('without 30000 UI_LAZY_ROW ...]', text)
        self.assertEqual(info['end'], self.log.stat().st_size)
        self.assertLess(len(text), 2 * report.MIB + 8192)

    def test_the_search_by_steps_alone_loses_them(self):                      # the bug: what the record's line cures
        with self.log.open('rb') as handle:
            size = self.log.stat().st_size
            record = report.offset_of_record(handle, size, 2000)
            self.assertGreater(report.offset_of_tick(handle, size, 2000, 16 * 1024), record + 2 * report.MIB)

    def test_room_for_all_leaves_nothing_out(self):
        log = record_log(Path(self.tmp.name) / 'x4ls-c2.log', dumps=3000)
        text, info = report.log_window(log, 2000, budget=log.stat().st_size - 40 * 1024, head=4096, block=16 * 1024)
        self.assertNotIn('left_out', info)
        self.assertFalse(info.get('whole'))
        self.assertEqual(text.count('UI_LAZY_ROW index='), 3000)

    def test_a_window_too_small_for_the_rest_ends_early(self):
        text, info = self.window(budget=300 * 1024)
        self.assertLess(info['end'], self.log.stat().st_size)
        self.assertIn('MOTION_SHIP tick=2000 ', text)
        self.assertTrue(text.endswith('bytes after this left out ...]\n'))
        self.assertLess(len(text), 300 * 1024 + 8192)

    def test_only_this_partings_record_counts(self):
        size = self.log.stat().st_size
        line = self.log.read_bytes().index(b'[=ERROR=] 100.00 [X4LAN] NATIVE_GATE DESYNC_RECORD')
        with self.log.open('rb') as handle:
            self.assertEqual(report.offset_of_record(handle, size, 2000), line)
            self.assertIsNone(report.offset_of_record(handle, size, 1000))              # another step's
            self.assertIsNone(report.offset_of_record(handle, size, 2000, low=line + 200))   # an earlier session's
            for end in range(line + 64, line + 400, 7):                                  # on the edge of two blocks
                self.assertEqual(report.offset_of_record(handle, end, 2000, block=128), line)

    def test_a_step_cut_by_a_blocks_edge_is_not_another_step(self):   # 'first=20' of a later record's first=20000
        log = record_log(Path(self.tmp.name) / 'x4ls-c2.log', steps=2024, dumps=0)
        size = log.stat().st_size
        with log.open('ab') as out:
            out.write(b'[X4LAN] NATIVE_GATE DESYNC_RECORD first=20000 at=20023 parts=600\n' + b'row\n' * 100)
        line = log.read_bytes().index(b'[=ERROR=] 100.00 [X4LAN] NATIVE_GATE DESYNC_RECORD')
        with log.open('rb') as handle:
            for cut in range(size + 34, size + 50):   # the edge walks over the later record's number
                self.assertEqual(report.offset_of_record(handle, cut + 512, 2000, block=512), line)

    def test_the_search_ends_at_an_earlier_steps_record(self):   # part 2 asks for a step far behind the parting's
        with self.log.open('ab') as out:                          # no row tells of 9000: the record of 2000 ends it
            out.write(b'row\n' * 100)

        class Counted:
            def __init__(self, handle):
                self.handle, self.bytes = handle, 0

            def seek(self, at):
                self.handle.seek(at)

            def read(self, count):
                data = self.handle.read(count)
                self.bytes += len(data)
                return data

        size = self.log.stat().st_size
        line = self.log.read_bytes().index(b'DESYNC_RECORD')
        with self.log.open('rb') as handle:
            counted = Counted(handle)
            self.assertIsNone(report.offset_of_record(counted, size, 9000, block=16 * 1024))
        self.assertLess(counted.bytes, (size - line) * 1.1)       # the log in front of the record is not read


def names(zip_path):
    with zipfile.ZipFile(zip_path) as z:
        return set(z.namelist())


def inside(zip_path, name):
    with zipfile.ZipFile(zip_path) as z:
        return z.read(name).decode('utf-8')


class KeptX4Sessions(unittest.TestCase):
    """12 Dec (the owner's game on 0.26.5.6 rc1): an X4 kept open through resyncs in place writes every round into ONE log,
    each round counting from tick 0; the host's desync record of a later round carried the round before's rows (the
    window's head and its tick search started at byte 0). The window starts at this session's byte (Sources.live_from):
    a three-session log, the desync of round 3 at tick 307: round 3's rows only (a marker row per session)."""

    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.addCleanup(self.tmp.cleanup)
        self.root = Path(self.tmp.name)
        self.log = self.root / '45852' / 'x4ls-c2.log'
        self.log.parent.mkdir(parents=True)
        self.starts = []
        with open(self.log, 'w', encoding='utf-8', newline='\n') as out:
            for round_ in (1, 2, 3):
                out.flush()
                self.starts.append(self.log.stat().st_size)
                out.write(f'[General] SESSION_MARK round={round_}\n' + f'boot row round={round_}\n' * 50)
                for tick in range(600):
                    for n in range(30):
                        out.write(f'[=ERROR=] [X4LAN] FRAME_TIMING tick={tick} part={n} round={round_} {"x" * 30}\n')

    def rounds(self, text):
        import re
        return {int(r) for r in re.findall(r'round=(\d)', text)}

    def test_the_window_of_round_3_holds_round_3_only(self):
        text, info = report.log_window(self.log, 307, budget=256 * 1024, head=4096, block=16 * 1024,
                                       session=self.starts[2])
        self.assertEqual(self.rounds(text), {3})
        self.assertIn('SESSION_MARK round=3', text)                       # the head: this session's start
        self.assertIn("bytes of this X4's earlier sessions left out", text.split('\n', 2)[1])
        self.assertLessEqual(info['first'], 307)
        self.assertGreaterEqual(info['last'], 307)
        self.assertGreaterEqual(info['start'], self.starts[2])

    def test_without_the_sessions_start_the_window_is_round_1s(self):   # the bug of rc1
        text, _info = report.log_window(self.log, 307, budget=256 * 1024, head=4096, block=16 * 1024)
        self.assertIn(1, self.rounds(text))
        self.assertNotIn('SESSION_MARK round=3', text)

    def test_a_small_session_is_cut_to_this_session(self):
        text, info = report.log_window(self.log, 307, budget=64 * report.MIB, session=self.starts[2])
        self.assertTrue(info['whole'])
        self.assertEqual(self.rounds(text), {3})
        self.assertEqual(info['start'], self.starts[2])
        text, info = report.log_window(self.log, 307, budget=64 * report.MIB, session=self.starts[1])
        self.assertEqual(self.rounds(text), {2, 3})

    def test_the_desync_record_of_round_3_carries_round_3s_rows(self):
        local = self.root / '.local'
        run = local / 'runs' / '20261212-030000-lobby2'
        write(run / 'launcher.log', 'lobby: player 2 of 2\n')
        name = 'client2/engine-output.log'
        for live_from, wanted in (((name, self.starts[2]),), {3}), ((), None):
            sources = report.Sources(local=local, runs=local / 'runs', current=run, live=((name, self.log),),
                                     desync_tick=307, live_from=live_from)
            out = self.root / f'd{len(live_from)}.zip'
            report.collect_desync(sources, out, {'release': 'r1', 'game': 'g1', 'slot': 2, 'kind': 'desync'},
                                  report.Scrubber(), 307)
            text = inside(out, f'live/{name}')
            if wanted:
                self.assertEqual(self.rounds(text), wanted)
                self.assertIn('SESSION_MARK round=3', text)
                self.assertIn('tick=307 ', text)
            else:
                self.assertIn(1, self.rounds(text))                         # no live_from: the old reading


class Parts(unittest.TestCase):
    """Two players' launchers at a desync at step 5000: the census agreed at 1800 and 3600; at 5400 slot 2's X4 has one
    object's motion other than slot 1's."""

    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.root = Path(self.tmp.name)
        self.scrubber = report.Scrubber(user_names=['Mara'], home='C:\\Users\\Mara')
        self.clients = {}
        for slot in (1, 2):
            local = self.root / f'pc{slot}' / '.local'
            run = local / 'runs' / f'20261203-120000-lobby{slot}'
            write(run / 'launcher.log', f'lobby: player {slot} of 2, relay\n')
            write(run / 'chat.log', 'tick 5 Mara: hello\n')
            write(run / 'saves' / 'c1-t2700.json', '{}')
            if slot == 1:   # the host of a direct game: its relay's status
                write(run / 'desync-status.json', json.dumps({'tick': 5010, 'first_mismatch': 5000, 'mismatches': 3}))
                write(run / 'desyncs.log', '12:00:01 NATIVE_GATE DESYNC tick=5000 slots=2 first=5000 mismatches=1\n')
            profile = self.root / f'pc{slot}' / f'4585{slot}'
            log = x4_log(profile / f'x4ls-c{slot}.log', 600, per_tick=4)
            write(profile / 'x4lan-crash.txt', '')
            self.clients[slot] = {'local': local, 'run': run, 'profile': profile, 'log': log}
            self.census(slot, 1800, 0)
            self.census(slot, 3600, 1)

    def tearDown(self):
        self.tmp.cleanup()

    def census(self, slot, tick, k):
        motion = '7' if slot == 2 and tick >= 5400 else '3'   # each domain hash: one hex digit 16 times
        roots = ROOTS if tick < 5400 else (ROOTS[0], ROOTS[1], ('e' if slot == 2 else 'c') * 64, ROOTS[3])
        write_census(self.clients[slot]['profile'], k, tick, [(0x72b, 0x729, ('1', '2', motion, '4')),
                                                             (tick, 0x729, ('5', '6', '7', '8'))], roots)

    def sources(self, slot):
        c = self.clients[slot]
        return report.Sources(local=c['local'], runs=c['local'] / 'runs', current=c['run'],
                              live=((f'client{slot}/engine-output.log', c['log']),
                                    (f'client{slot}/x4lan-crash.txt', c['profile'] / 'x4lan-crash.txt')),
                              census=((f'client{slot}', c['profile'], 0.0),), desync_tick=5000)

    def part(self, slot, number, sent=(), window_at=None):
        out = self.root / f'p{slot}-{number}.zip'
        manifest, info = report.collect_desync(self.sources(slot), out, {'release': 'r1', 'game': 'g1', 'slot': slot,
                                                                         'kind': 'desync'},
                                               self.scrubber, 5000, number, sent, window_at)
        return out, manifest, info

    def test_part_one_at_the_desync(self):
        out, manifest, info = self.part(2, 1)
        inside_names = names(out)
        self.assertEqual(info['census'], {'client2': [1800, 3600]})
        self.assertIn('live/client2/x4lan-census-t1800.txt', inside_names)
        self.assertIn('live/client2/x4lan-census-t3600.txt', inside_names)
        self.assertIn('live/client2/engine-output.log', inside_names)                 # the window around the step
        self.assertIn('runs/20261203-120000-lobby2/launcher.log', inside_names)
        self.assertFalse(any('chat' in name or 'saves' in name for name in inside_names))   # never the chat, no save
        meta = json.loads(inside(out, 'report.json'))
        self.assertEqual((meta['part'], meta['desync_tick'], meta['kind']), (1, 5000, 'desync'))
        self.assertEqual(meta['desync']['census'], {'client2': [1800, 3600]})
        self.assertIn('client2/engine-output.log', meta['desync']['window'])
        self.assertEqual(inside(out, 'live/client2/x4lan-census-t3600.txt'),
                         (self.clients[2]['profile'] / 'x4lan-census-1.txt').read_text())   # whole, row for row
        self.assertIn('2 census records', manifest.summary())
        host, _manifest, _info = self.part(1, 1)
        self.assertIn('runs/20261203-120000-lobby1/desync-status.json', names(host))   # the host's relay status
        self.assertIn('runs/20261203-120000-lobby1/desyncs.log', names(host))

    def test_part_two_has_the_captures_after_it_and_both_sides_name_the_split(self):
        parts = {}
        for slot in (1, 2):
            first, _m, info = self.part(slot, 1)
            sent = info['census'][f'client{slot}']
            self.census(slot, 5400, 2)        # the captures after the desync are written later
            self.census(slot, 7200, 3)
            second, _m, info2 = self.part(slot, 2, sent, window_at=5400)
            self.assertEqual(info2['census'], {f'client{slot}': [5400, 7200]})
            self.assertFalse(any(name.endswith(('t1800.txt', 't3600.txt')) for name in names(second)))   # not again
            parts[slot] = (first, second)
        # the analyst: each slot's fetched folders (report.zip unpacked as fetch_reports does), then the census compared
        folders = []
        for slot, zips in parts.items():
            for number, path in enumerate(zips, 1):
                folder = self.root / 'fetched' / f'R-S{slot}P{number}'
                (folder).mkdir(parents=True)
                (folder / 'report.zip').write_bytes(path.read_bytes())
                (folder / 'meta.json').write_text(json.dumps({'slot': slot, 'kind': 'desync', 'part': number}))
                fetch.unpack(folder)
                folders.append(folder)
        lines = []
        sides = fetch.census_sides(folders, self.root / 'game')
        self.assertEqual(sorted(sides), [1, 2])
        self.assertEqual(sorted(p.name for p in sides[2].iterdir()),
                         [f'x4lan-census-t{t}.txt' for t in (1800, 3600, 5400, 7200)])
        found = fetch.compare_sides(sides, lines.append)
        self.assertEqual(found, {2: 5400})
        text = '\n'.join(lines)
        self.assertIn('first differing capture 5400 (exact: the one before agreed), roots motion, 1 object(s)', text)
        self.assertIn('000000000000072b', text)

    def test_the_game_end_report_leaves_out_what_the_parts_sent(self):
        c = self.clients[2]
        client = c['run'] / 'client2'
        self.census(2, 5400, 2)
        for k in range(3):   # profile.collect copied the records at the end
            write(client / f'x4lan-census-{k}.txt', (c['profile'] / f'x4lan-census-{k}.txt').read_bytes(), binary=True)
        big = x4_log(client / 'engine-output.log', 2000, per_tick=40)
        self.assertGreater(big.stat().st_size, report.FILE_MAX)
        base = report.Sources(local=c['local'], runs=c['local'] / 'runs', current=c['run'], desync_tick=1000)
        out = self.root / 'final.zip'
        manifest = report.collect(base, out, {'kind': 'desync'}, self.scrubber)
        got = names(out)
        self.assertIn('runs/20261203-120000-lobby2/client2/x4lan-census-0.txt', got)
        self.assertIn('runs/20261203-120000-lobby2/client2/engine-output-desync.log', got)   # no part sent: the window
        sent = report.Sources(local=c['local'], runs=c['local'] / 'runs', current=c['run'], desync_tick=1000,
                              census_skip=frozenset({1800, 3600}), window_sent=True)
        out = self.root / 'final2.zip'
        manifest = report.collect(sent, out, {'kind': 'desync'}, self.scrubber)
        got = names(out)
        self.assertNotIn('runs/20261203-120000-lobby2/client2/x4lan-census-0.txt', got)
        self.assertNotIn('runs/20261203-120000-lobby2/client2/x4lan-census-1.txt', got)
        self.assertIn('runs/20261203-120000-lobby2/client2/x4lan-census-2.txt', got)          # 5400: not sent yet
        self.assertNotIn('runs/20261203-120000-lobby2/client2/engine-output-desync.log', got)
        self.assertEqual(sum('sent with the desync report' in entry['why'] for entry in manifest.left_out), 2)

    def test_a_report_by_hand_during_the_game_has_the_census(self):
        out = self.root / 'manual.zip'
        sources = self.sources(2)
        self.census(2, 5400, 2)
        manifest = report.collect(sources, out, {'kind': 'session'}, self.scrubber)
        got = names(out)
        for tick in (1800, 3600, 5400):
            self.assertIn(f'live/client2/x4lan-census-t{tick}.txt', got)
        self.assertIn('live/client2/engine-output.log', got)
        self.assertIn('3 census records', manifest.summary())
        order = [entry['name'] for entry in manifest.files if 'census' in entry['name']]
        self.assertEqual(order, [f'live/client2/x4lan-census-t{t}.txt' for t in (1800, 3600, 5400)])

    def test_queued_part_is_sent_with_its_part_and_step(self):
        c = self.clients[2]
        path, entry, info = report.queue_desync(self.sources(2), {'release': 'r1', 'game': 'g1', 'slot': 2}, 5000,
                                                log=lambda _t: None)
        self.assertTrue(path.name.endswith('.zip') and '-desync-' in path.name)
        self.assertEqual((entry['meta']['part'], entry['meta']['desync_tick'], entry['live']), (1, 5000, True))
        sent = []

        class Client:
            def send_report(self, path, game_id, release, slot, kind, note='', names=False, auto=False, **more):
                sent.append({'kind': kind, 'auto': auto, **more})
                return {'code': 'R-DS01', 'size': Path(path).stat().st_size}
        self.assertEqual(report.send_entry(path, entry, Client(), log=lambda _t: None, rate=4096), ('sent', 'R-DS01'))
        self.assertEqual(sent, [{'kind': 'desync', 'auto': True, 'extra': {'part': 1, 'tick': 5000}, 'rate': 4096}])
        self.assertEqual(report.queued(c['local']), [])


class ForcedDesync(unittest.TestCase):
    """The live proof's forced desync (X4LS_TEST_DESYNC, test only): one config line for every client."""

    def test_the_config_line(self):
        from lockstep.launcher import session
        from unittest import mock
        with mock.patch.dict(os.environ, {'X4LS_TEST_DESYNC': ''}):
            self.assertNotIn('test_desync', session.client_tail(arm_at=5))
        with mock.patch.dict(os.environ, {'X4LS_TEST_DESYNC': '2:2500:world'}):
            self.assertIn('X4LAN_CONFIG.native_gate_test_desync = {slot = 2, tick = 2500, world = true}\n',
                          session.client_tail(arm_at=5))
        self.assertEqual(session.test_desync_tail('1:90'), 'X4LAN_CONFIG.native_gate_test_desync = {slot = 1, tick = 90}\n')
        self.assertEqual(session.test_desync_tail('1:90:once'),
                         'X4LAN_CONFIG.native_gate_test_desync = {slot = 1, tick = 90, once = true}\n')
        self.assertEqual(session.test_desync_tail('1:90:ship'),
                         'X4LAN_CONFIG.native_gate_test_desync = {slot = 1, tick = 90, ship = true}\n')
        for bad in ('9:90', '2', '2:x', '2:90:all', '2:90:once:world', '2:90; os.exit()'):
            with self.assertRaises(SystemExit):
                session.test_desync_tail(bad)

    def test_one_player_who_sends_nothing(self):
        from lockstep.launcher import report, session
        from unittest import mock
        for value, line in (('hear', report.sides_line({'auto': False})), ('', ''), ('1', '')):
            with mock.patch.dict(os.environ, {'X4LS_TEST_SIDES': value}):
                self.assertEqual(session.test_sides_tail(), line)
                self.assertEqual('split_sides' in session.client_tail(arm_at=5), bool(line))

    def test_the_world_split_makes_an_object(self):
        # A player-flown ship's own motion is not in the census (run ar2, 3 Dec: MtGoto's warp alone left every capture
        # equal); the negative distance makes MtGoto put an ownerless scout there too, which the census names.
        tools = Path(__file__).resolve().parents[1] / 'tools' / 'dev'
        probe = (tools / 'native_gate_probe.lua').read_text(encoding='utf-8')
        block = probe[probe.index('local forced=cfg.native_gate_test_desync'):]
        block = block[:block.index('\n end\n')]
        self.assertIn("'x4lan_goto',ConvertStringToLuaID(tostring(ship)),-300)", block)
        md = (tools / 'native_gate_ui_replay.xml').read_text(encoding='utf-8')
        cue = md[md.index('<cue name="MtGoto" '):md.index('<cue name="MtGoto_Watch">')]
        self.assertIn('event.param3 lt 0', cue)
        self.assertIn('<create_ship name="$Decoy"', cue)


class Throttle(unittest.TestCase):
    def test_reads_at_most_the_rate(self):
        clock = [100.0]
        waits = []

        def sleep(seconds):
            waits.append(seconds)
            clock[0] += seconds
        handle = masterclient.Throttled(io.BytesIO(b'x' * 100_000), 16_384, clock=lambda: clock[0], sleep=sleep)
        data = b''
        while True:
            block = handle.read(8192)
            if not block:
                break
            self.assertLessEqual(len(block), 2048)        # small blocks: the line stays smooth
            data += block
        self.assertEqual(len(data), 100_000)
        self.assertAlmostEqual(clock[0] - 100.0, 100_000 / 16_384, places=2)
        self.assertTrue(all(wait > 0 for wait in waits))


if __name__ == '__main__':
    unittest.main()
