"""The world files of the first unlike step (src/lockstep/launcher/firstworld.py): a game plays on for hours after it, X4
has written its eight world files anew many times, a player on each PC presses Report, and the two reports still name the
thing that is unlike. Made-up files only; the reader is the analyst's own (tools/dev/fetch_reports.py)."""
import json
import sys
import threading
import time
import unittest
from dataclasses import replace
from pathlib import Path
from unittest import mock

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / 'src'))
sys.path.insert(0, str(ROOT / 'tests'))
from lockstep.launcher import firstworld, report  # noqa: E402
from test_report import write  # noqa: E402
from test_report_desync import ROOTS, census_text, fetch, names  # noqa: E402
from test_report_flow import GAME, SPLIT_APART, SPLIT_HEALED, Backend, FlowCase, wait_for  # noqa: E402

STRIDE = 3600
SPLIT = 18000                       # the step of the real game: found by the count of the whole world itself
STILL = 0x9f1                       # the thing that is unlike: it moved before SPLIT and stands still from then on
RING = 8


class PC(Backend):
    """One player's PC: its .local, this round's game folder, and X4's profile with the ring of eight world files."""

    def __init__(self, root, slot, split=SPLIT):
        super().__init__(root / f'pc{slot}' / '.local')
        self.slot, self.split = slot, split
        self.profile = root / f'pc{slot}' / 'profile'
        self.runs, self.count, self.running = 0, 0, True
        self.new_round()

    def new_round(self):
        self.runs += 1
        self.count = 0
        self.run = self.local / 'runs' / f'20261231-0{self.runs}0000-lobby{self.slot}'
        write(self.run / 'launcher.log', f'lobby: player {self.slot} of 2, relay\n')
        for old in self.profile.glob('x4lan-census-*.txt'):
            old.unlink()

    def play_to(self, last):
        """X4 counts the world up to step `last`; the second PC's STILL stands elsewhere from the split on."""
        while (self.count + 1) * STRIDE <= last:
            tick = (self.count + 1) * STRIDE
            other = self.slot == 2 and tick >= self.split
            rows = [(tick, 0x729, ('5', '6', '7', '8'))]
            if tick == self.split:
                rows.append((STILL, 0x729, ('1', '2', '7' if other else '3', '4')))
            roots = (ROOTS[0], ROOTS[1], ('e' if other else 'c') * 64, ROOTS[3])
            write(self.profile / f'x4lan-census-{self.count % RING}.txt', census_text(tick, rows, roots).encode(), binary=True)
            self.count += 1

    def report_sources(self):
        census = ((f'client{self.slot}', self.profile, 0.0),) if self.running else ()
        return report.Sources(local=self.local, runs=self.local / 'runs', current=self.run if self.running else None, census=census)

    def game_ended(self):
        """profile.collect: X4's own last eight go into the game folder."""
        for path in self.profile.glob('x4lan-census-*.txt'):
            write(self.run / f'client{self.slot}' / path.name, path.read_bytes(), binary=True)
        self.running = False

    def kept(self, run=None):
        return sorted(p.name for p in (run or self.run).glob('client*/x4lan-census-first-*'))


class ReportsHoursLater(FlowCase):
    send_on = False                 # "Send logs automatically" is off on both PCs: the report is made by hand

    def setUp(self):
        super().setUp()
        self.lines = []

    def pc(self, slot, **more):
        pc = PC(self.root, slot, **more)
        flow = self.flow(pc)
        flow.game_seen(GAME, slot, 2, 'relay')
        flow.session_running(run_dir=pc.run, tick=lambda: 1)
        return pc, flow

    def parts(self, flow, step):
        flow.client_line(2, f'[=ERROR=] [X4LAN] SYNCVIEW_OUT first={step} compared={step} mismatches=1 diverged=true digests=1:aa,2:bb')

    def by_hand(self, pc):
        """The zip of a report by hand, unpacked as fetch_reports does."""
        folder = self.root / 'fetched' / f'R-S{pc.slot}'
        folder.mkdir(parents=True)
        manifest = report.collect(pc.report_sources(), folder / 'report.zip', {'kind': 'manual', 'slot': pc.slot, 'game': GAME},
                                  report.Scrubber())
        (folder / 'meta.json').write_text(json.dumps({'slot': pc.slot, 'kind': 'manual'}))
        fetch.unpack(folder)
        return folder, manifest

    def named(self, *pcs):
        folders = [self.by_hand(pc)[0] for pc in pcs]
        found = fetch.compare_sides(fetch.census_sides(folders, self.root / 'game'), self.lines.append)
        return found, '\n'.join(self.lines)

    def session(self, ended, keep=True):
        pcs = [self.pc(1), self.pc(2)]
        for pc, flow in pcs:
            pc.play_to(SPLIT)
            if keep:
                self.parts(flow, SPLIT)
                self.assertTrue(wait_for(lambda pc=pc: len(pc.kept()) == 2, 20), pc.kept())
            pc.play_to(SPLIT + 40000)
            self.assertFalse(any(tick <= SPLIT for tick, _p, _w in report.census_files(pc.profile)))   # the ring went round
            if ended:
                pc.game_ended()
        return self.named(pcs[0][0], pcs[1][0])

    def test_without_the_kept_files_nobody_can_name_it(self):      # the game this was made for
        found, text = self.session(ended=False, keep=False)
        self.assertGreater(found[2], SPLIT)
        self.assertNotIn(f'{STILL:016x}', text)
        self.assertIn('no equal capture before it in both', text)

    def test_a_report_in_the_running_game_names_the_thing(self):
        found, text = self.session(ended=False)
        self.assertEqual(found, {2: SPLIT})
        self.assertIn(f'first differing capture {SPLIT} (exact: the one before agreed), roots motion, 1 object(s)', text)
        self.assertIn(f'{STILL:016x}', text)

    def test_a_report_after_the_game_names_the_thing(self):
        found, text = self.session(ended=True)
        self.assertEqual(found, {2: SPLIT})
        self.assertIn(f'{STILL:016x}', text)

    def test_the_file_behind_a_step_between_two_counts_is_waited_for(self):
        pc, flow = self.pc(2)
        pc.play_to(14400)
        self.parts(flow, 17003)
        self.assertTrue(wait_for(lambda: pc.kept() == ['x4lan-census-first-t14400.txt'], 20), pc.kept())
        pc.play_to(21600)
        self.assertTrue(wait_for(lambda: len(pc.kept()) == 2, 20))
        self.assertEqual(pc.kept(), ['x4lan-census-first-t14400.txt', 'x4lan-census-first-t18000.txt'])

    def test_nothing_is_kept_of_a_game_in_step(self):
        pc, flow = self.pc(1)
        pc.play_to(60000)
        flow.client_line(1, '[=ERROR=] [X4LAN] SYNCVIEW_STATUS frames=10')
        self.assertEqual(pc.kept(), [])
        self.assertIsNone(getattr(flow, 'world_keeper', None))

    def test_the_flows_end_ends_the_wait(self):
        pc, flow = self.pc(1)
        pc.play_to(14400)
        self.parts(flow, SPLIT)
        self.assertTrue(wait_for(lambda: len(pc.kept()) == 1, 20))
        old = pc.run
        flow.end_session({'outcome': 'resync'})
        self.assertTrue(wait_for(lambda: not any(t.name == 'netplay-first-world' for t in threading.enumerate()), 5))
        pc.play_to(21600)
        self.assertEqual(len(pc.kept(old)), 1)

    def test_a_real_parting_behind_one_that_healed_is_kept_too(self):
        pc, flow = self.pc(2)
        pc.play_to(7200)
        self.parts(flow, 5000)
        self.assertTrue(wait_for(lambda: len(pc.kept()) == 2, 20))
        flow.client_line(2, SPLIT_HEALED)
        pc.play_to(SPLIT)
        flow.client_line(2, SPLIT_APART.replace('start=5000', f'start={SPLIT}'))
        self.assertTrue(wait_for(lambda: len(pc.kept()) == 4, 20), pc.kept())


class TheKeeper(unittest.TestCase):
    def setUp(self):
        import tempfile
        self.tmp = tempfile.TemporaryDirectory(ignore_cleanup_errors=True)
        self.addCleanup(self.tmp.cleanup)
        self.pc = PC(Path(self.tmp.name), 2)
        self.log = []
        self.over = threading.Event()
        self.keeper = firstworld.Keeper(self.pc.report_sources, self.log.append, 0.01, self.over)

    def unlike(self, tick, wait=True):
        thread = self.keeper.unlike(tick)
        if wait and thread is not None:
            thread.join(20)
            self.assertFalse(thread.is_alive())
        return thread

    def test_two_pairs_a_round_at_most(self):
        self.pc.play_to(3 * SPLIT)
        for tick in (37000, 45000, 53000):
            self.unlike(tick)
        self.assertEqual(self.pc.kept(), [f'x4lan-census-first-t{t}.txt' for t in (36000, 39600, 43200, 46800)])

    def test_the_next_world_of_the_same_x4_never_comes_into_the_old_folder(self):
        """share-audit, 31 Dec: Resync pressed before the count behind the parting is written; X4 stays open, and the next
        round's world counts from step 1 again into the same eight files. The old round's launcher part goes on naming the
        old folder and a living X4."""
        self.pc.play_to(14400)
        thread = self.unlike(SPLIT, wait=False)
        self.assertTrue(wait_for(lambda: len(self.pc.kept()) == 1, 20))
        old, sources = self.pc.run, self.pc.report_sources()
        self.keeper.sources = lambda: sources          # the old backend's word, for good
        self.over.set()
        thread.join(5)                                 # the next world loads for many seconds
        self.pc.new_round()
        self.pc.play_to(SPLIT + 7200)
        time.sleep(0.2)
        self.assertEqual(self.pc.kept(old), ['x4lan-census-first-t14400.txt'])
        self.assertFalse(thread.is_alive())
        self.assertIsNone(self.keeper.unlike(SPLIT + 1))          # nor by a late word of the old round

    def test_the_rounds_end_takes_one_last_look(self):
        self.pc.play_to(14400)
        self.keeper.poll = 30
        thread = self.unlike(SPLIT, wait=False)
        self.assertTrue(wait_for(lambda: len(self.pc.kept()) == 1, 20))
        self.pc.play_to(SPLIT)                         # the count behind the parting, a second before Resync is pressed
        self.over.set()
        thread.join(5)
        self.assertEqual(len(self.pc.kept()), 2)

    def test_the_same_parting_is_kept_once(self):
        self.pc.play_to(SPLIT)
        self.unlike(SPLIT)
        self.assertIsNone(self.unlike(SPLIT))

    def test_two_partings_between_the_same_counts_share_their_files(self):
        self.pc.play_to(SPLIT)
        for tick in (17001, 17002, 17003):
            self.unlike(tick)
        self.assertEqual(self.pc.kept(), ['x4lan-census-first-t14400.txt', 'x4lan-census-first-t18000.txt'])

    def test_a_file_over_the_limit_is_not_copied_and_said(self):
        self.pc.play_to(SPLIT)
        with mock.patch.object(firstworld, 'FILE_MAX', 100):
            self.unlike(SPLIT)
        self.assertEqual(self.pc.kept(), [])
        self.assertTrue(any('too large to keep' in line for line in self.log))

    def test_a_half_written_file_is_taken_when_it_is_whole(self):
        self.pc.play_to(14400)
        whole = census_text(SPLIT, [(STILL, 0x729, ('1', '2', '7', '4'))]).encode()
        path = write(self.pc.profile / 'x4lan-census-4.txt', whole[:-50], binary=True)
        thread = self.unlike(SPLIT, wait=False)
        time.sleep(0.1)
        self.assertEqual(self.pc.kept(), ['x4lan-census-first-t14400.txt'])
        path.write_bytes(whole)
        thread.join(20)
        self.assertEqual((self.pc.run / 'client2' / 'x4lan-census-first-t18000.txt').read_bytes(), whole)
        self.assertEqual(list(self.pc.run.rglob('*.part')), [])

    def test_the_wait_ends_with_the_round(self):
        self.pc.play_to(14400)
        thread = self.unlike(SPLIT, wait=False)
        self.pc.game_ended()
        thread.join(20)
        self.assertFalse(thread.is_alive())

    def test_no_game_here_keeps_nothing(self):
        self.pc.running = False
        self.assertIsNone(self.keeper.unlike(SPLIT))
        self.assertIsNone(firstworld.Keeper(lambda: None, self.log.append, 0.01, self.over).unlike(SPLIT))


class InTheReport(unittest.TestCase):
    """A big world file goes whole; a log is never pushed out by one; what the desync report sent is not sent again."""

    def setUp(self):
        import tempfile
        self.tmp = tempfile.TemporaryDirectory(ignore_cleanup_errors=True)
        self.addCleanup(self.tmp.cleanup)
        self.root = Path(self.tmp.name)
        self.pc = PC(self.root, 2)
        rows = [(n, 0x729, ('1', '2', '3', '4')) for n in range(1, 60000)]
        self.big = census_text(SPLIT, rows)
        write(self.pc.profile / 'x4lan-census-4.txt', self.big.encode(), binary=True)
        firstworld.Keeper(self.pc.report_sources, lambda _l: None, 0.01, threading.Event()).unlike(SPLIT).join(20)
        self.pc.game_ended()

    def collect(self, **more):
        out = self.root / 'r.zip'
        manifest = report.collect(replace(self.pc.report_sources(), current=self.pc.run, **more), out, {'kind': 'manual'},
                                  report.Scrubber())
        return manifest, names(out)

    def test_it_is_whole_and_behind_the_logs(self):
        self.assertGreater(len(self.big), report.FILE_MAX)
        manifest, _got = self.collect()
        order = [entry['name'].rsplit('/', 1)[-1] for entry in manifest.files]
        kept = next(entry for entry in manifest.files if 'first-t18000' in entry['name'])
        self.assertEqual((kept['size'], kept['cut']), (len(self.big), False))
        self.assertGreater(order.index('x4lan-census-first-t18000.txt'), order.index('launcher.log'))
        self.assertNotIn('x4lan-census-4.txt', order)          # the ring's copy of the same step: not twice

    def test_what_the_desync_report_sent_is_left_out(self):
        _manifest, got = self.collect(census_skip=frozenset({SPLIT}))
        self.assertFalse([name for name in got if 'census' in name])


if __name__ == '__main__':
    unittest.main()
