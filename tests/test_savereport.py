"""The report at every autosave (src/lockstep/launcher/savereport.py, docs/NETPLAY.md "Problem reports"): the moment of each
slot's piece and the ten minutes between two, what holds a piece and what ends it, only new whole rows in each piece, the
same cleaning in every piece, a failed one again with the next, the game-end report and a desync's second part with the
rest only, a real master on 127.0.0.1 that takes the pieces, and tools/dev/fetch_reports.py making one report of them.
Made-up logs only."""
import importlib.util
import io
import json
import lzma
import os
import shutil
import subprocess
import sys
import tempfile
import threading
import time
import unittest
from pathlib import Path
from unittest import mock

from master_support import RELEASE as MASTER_RELEASE, MasterCase  # noqa: E402

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / 'src'))
sys.path.insert(0, str(ROOT / 'tests'))
from lockstep.launcher import masterclient, netplay, rejoin, report, savereport  # noqa: E402
from test_report_flow import GAME, Backend, FlowCase, wait_for  # noqa: E402
from test_report_hex import SAID, TYPED, WHERE, SHIP, found_in, row  # noqa: E402

spec = importlib.util.spec_from_file_location('fetch_reports', ROOT / 'tools/dev/fetch_reports.py')
fetch_reports = importlib.util.module_from_spec(spec)
spec.loader.exec_module(fetch_reports)

RUN = '20261227-150000-lobby1'
LOW_PRIORITY = report.low_priority
SAVED = '[=ERROR=] 9.00 [X4LAN] NATIVE_GATE PERIODIC_SAVE saved tick=%d file=mpsave/s1.xml bytes=5 sha256=' + 'a' * 64 + ' ms=900'


def rows(first, count):
    return ''.join(f'[=ERROR=] [X4LAN] NATIVE_GATE EVENT_RNG tick={n} seed={n * 7919 % 10007}\n' for n in range(first, first + count))


def grow(path, text):
    Path(path).parent.mkdir(parents=True, exist_ok=True)
    with Path(path).open('ab') as out:
        out.write(text.encode('utf-8'))
    return Path(path)


class Moments(unittest.TestCase):
    def test_every_slot_has_its_own_moment_behind_the_autosave(self):
        moments = [savereport.moment(slot) for slot in range(1, 9)]
        self.assertEqual((moments[0], moments[-1]), (30.0, 90.0))
        self.assertTrue(all(b - a > 8 for a, b in zip(moments, moments[1:])))
        self.assertEqual(savereport.moment(0), 30.0)          # a game without a slot yet

    def go(self, interval, minutes, slot=1):
        """The starts of the pieces of a game with an autosave every `interval` seconds."""
        pieces, starts = savereport.Pieces(run=RUN, client='client1', slot=slot), []
        for at in range(interval, minutes * 60 + 1, interval):
            wait = pieces.saved(float(at))
            if wait is not None:
                starts.append(at + wait)
                pieces.over()
        return starts

    def test_at_most_one_piece_in_ten_minutes(self):
        self.assertEqual(self.go(300, 30), [330.0, 930.0, 1530.0])          # an autosave every 5 minutes: every second one
        self.assertEqual(self.go(900, 60), [930.0, 1830.0, 2730.0, 3630.0])
        self.assertEqual(self.go(299, 30)[:3], [329.0, 929.0, 1529.0])      # a moment early: it waits, never less than ten
        for interval in (60, 120, 299, 300, 301, 420, 600):
            starts = self.go(interval, 120, slot=5)
            self.assertTrue(all(b - a >= savereport.GAP_S - 1e-6 for a, b in zip(starts, starts[1:])), interval)
            self.assertGreater(len(starts), 5, interval)

    def test_no_second_piece_beside_one_that_goes(self):
        pieces = savereport.Pieces(run=RUN, client='client1', slot=1)
        self.assertEqual(pieces.saved(0.0), 30.0)
        self.assertIsNone(pieces.saved(5000.0))
        pieces.over()
        pieces.stop(close=True)
        self.assertIsNone(pieces.saved(9000.0))                             # the round is over

    def test_what_holds_a_piece(self):
        pieces = savereport.Pieces(run=RUN, client='client1', slot=1)
        self.assertEqual(pieces.busy(100.0), '')
        pieces.saving_at = 100.0
        self.assertEqual(pieces.busy(119.0), 'autosave')
        self.assertEqual(pieces.busy(121.0), '')
        pieces.join_row(3, 'requested', 200.0)
        self.assertEqual(pieces.busy(400.0), 'join')
        pieces.join_row(3, 'catching_up', 410.0)
        pieces.join_row(3, 'joined', 420.0)
        self.assertEqual(pieces.busy(421.0), '')
        pieces.join_row(4, 'requested', 500.0)                              # its end never came
        self.assertEqual((pieces.busy(1099.0), pieces.busy(1101.0)), ('join', ''))
        pieces.join_row(0, 'row', 2000.0)                                   # this X4's rows of a join, the first counts
        pieces.join_row(0, 'row', 2080.0)
        self.assertEqual((pieces.busy(2089.0), pieces.busy(2091.0)), ('join', ''))
        with savereport.upload():
            self.assertEqual(pieces.busy(3000.0), 'upload')
        self.assertEqual(pieces.busy(3000.0), '')

    def test_the_rows_of_a_join(self):
        for row in ('NATIVE_GATE JOIN_START_APPLY slot=3 tick=5', 'NATIVE_GATE PILOT_JOIN_PARK armed T=9 k=3',
                    'NATIVE_GATE JOIN_SAVER_TIMES save_us=5'):
            self.assertTrue(savereport.JOIN_ROW.search(row), row)
        for row in ('NATIVE_GATE JOIN_ARMED slot=1', 'NATIVE_GATE JOIN_EARLY_WAIT ready=1', 'NATIVE_GATE SPLINE_JOIN_ALL requests=5'):
            self.assertFalse(savereport.JOIN_ROW.search(row), row)


class OwnEnd(unittest.TestCase):
    """This PC's X4 says that its game has ended: the rest goes ENDED_S later, once."""

    def pieces(self):
        return savereport.Pieces(run=RUN, client='client1', slot=1)

    def test_without_a_piece_on_its_way_one_goes(self):
        pieces = self.pieces()
        self.assertTrue(pieces.ended(100.0))
        self.assertEqual(pieces.due, 100.0 + savereport.ENDED_S)
        self.assertFalse(pieces.over())
        self.assertFalse(pieces.ended(900.0))                                # once a round, whatever X4 writes

    def test_the_ten_minutes_do_not_hold_it(self):
        pieces = self.pieces()
        pieces.last_due = 90.0
        self.assertTrue(pieces.ended(100.0))
        self.assertEqual(pieces.due, 100.0 + savereport.ENDED_S)

    def test_a_piece_that_waits_for_its_moment_is_that_one(self):
        pieces = self.pieces()
        pieces.last_due = 0.0
        self.assertIsNotNone(pieces.saved(550.0))
        self.assertGreaterEqual(pieces.due, 600.0)
        self.assertFalse(pieces.ended(551.0))                                # its thread waits already
        self.assertEqual(pieces.due, 551.0 + savereport.ENDED_S)
        self.assertFalse(pieces.over())

    def test_behind_a_piece_that_goes_the_rest_follows(self):
        pieces = self.pieces()
        pieces.saved(0.0)
        first = pieces.due
        pieces.idle.clear()                                                  # it is being sent
        self.assertFalse(pieces.ended(first + 5.0))
        self.assertEqual(pieces.due, first)
        self.assertTrue(pieces.over())
        self.assertEqual(pieces.due, first + 5.0 + savereport.ENDED_S)
        self.assertFalse(pieces.over())

    def test_nothing_after_the_round_or_to_a_server_that_takes_no_logs(self):
        for name in ('closed', 'refused'):
            pieces = self.pieces()
            setattr(pieces, name, True)
            self.assertFalse(pieces.ended(100.0))
            self.assertIsNone(pieces.due)


class Line(unittest.TestCase):
    def watch(self, answers):
        self.now, self.answers, self.asked = 0.0, list(answers), 0

        def ask():
            self.asked += 1
            return self.answers.pop(0) if self.answers else 40.0
        watch = savereport.LineWatch(ask, lambda: self.now)
        watch.begin()
        return watch

    def grown_at(self, watch, now):
        self.now = now
        return watch.grown()

    def test_a_growing_delay_holds_the_piece_and_a_quiet_line_lets_it_go(self):
        watch = self.watch([45.0, 40.0, 60.0, 44.0, 95.0, 41.0])
        self.assertEqual(watch.rest, 40.0)
        self.assertFalse(self.grown_at(watch, 10.0))
        self.assertTrue(self.grown_at(watch, 12.0))                          # 95 ms against 40
        self.assertTrue(self.grown_at(watch, 17.9))                          # asked again (41 ms): held to the end of the 6 s
        self.assertFalse(self.grown_at(watch, 20.0))
        self.assertEqual(watch.worst, 95.0)

    def test_it_asks_every_two_seconds_only(self):
        watch = self.watch([40.0] * 50)
        for step in range(100):                                              # every block of 10 s
            self.grown_at(watch, 5.0 + step / 10)
        self.assertLessEqual(self.asked, 3 + 6)

    def test_an_answer_that_does_not_come_counts_as_grown(self):
        watch = self.watch([40.0, 40.0, 40.0, None])
        self.assertTrue(self.grown_at(watch, 1.0))

    def test_a_far_line_is_not_grown_by_its_own_jitter(self):
        watch = self.watch([200.0, 205.0, 210.0, 255.0, 275.0])
        self.assertFalse(self.grown_at(watch, 1.0))                          # 55 ms more, not a third
        self.assertTrue(self.grown_at(watch, 4.0))

    def test_without_an_echo_nothing_holds(self):
        watch = self.watch([None, None, None])
        self.assertIsNone(watch.rest)
        self.assertFalse(self.grown_at(watch, 5.0))
        self.assertIsNone(savereport.LineWatch(None).begin())


class Packing(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.root = Path(self.tmp.name)
        self.log = grow(self.root / 'x4' / 'x4ls-c1.log', 'boot\n' + rows(0, 400))
        self.pieces = savereport.Pieces(run=RUN, client='client1', slot=1, game=GAME, code='R-AB01', token='k')
        self.addCleanup(self.tmp.cleanup)

    def piece(self, files=(), scrubber=None, server=True):
        out = self.root / 'piece.xz'
        scrubber = scrubber or report.seeded(report.Scrubber(user_names=['Mara']), self.pieces.ips)
        info = savereport.pack(self.pieces, self.log, files, out, scrubber)
        text = lzma.decompress(out.read_bytes()).decode() if info else None
        if info and server:
            savereport.done(self.pieces, info, scrubber)
        return info, text

    def test_each_piece_has_the_new_whole_rows_only(self):
        first, one = self.piece()
        grow(self.log, rows(400, 300) + '[X4LAN] half a ro')
        second, two = self.piece()
        self.assertEqual(second['start'], first['end'])
        self.assertTrue(two.endswith('\n'))
        self.assertNotIn('half a ro', two)                                   # X4 still writes that row
        self.assertIsNone(self.piece()[0])                                   # nothing new
        grow(self.log, 'w\nlast\n')
        _third, three = self.piece()
        self.assertEqual(three, '[X4LAN] half a row\nlast\n')
        self.assertEqual(one + two + three, self.log.read_text())
        self.assertRegex(first['name'], r'^runs/' + RUN + r'\.[0-9a-f]{6}\.0-\d+/client1/engine-output\.log\.xz$')

    def test_a_piece_the_server_did_not_take_is_in_the_next_one(self):
        self.piece()
        grow(self.log, rows(400, 100))
        lost, _text = self.piece(server=False)
        grow(self.log, rows(500, 100))
        again, text = self.piece()
        self.assertEqual(again['start'], lost['start'])
        self.assertEqual(text, rows(400, 200))
        self.assertNotEqual(again['name'], lost['name'])                     # the server keeps the first of a name

    def test_the_small_files_new_rows_go_behind_the_logs(self):
        launcher = grow(self.root / 'launcher.log', '15:00:01 relay 8.8.4.4 C:\\Users\\Mara\\x\n15:00:02 half')
        files = [('launcher.log', launcher), ('x4lan-crash.txt', self.root / 'none.txt')]
        _info, one = self.piece(files)
        self.assertIn('[@launcher.log] 15:00:01 relay ip-1 C:\\Users\\<user>\\x\n', one)
        self.assertNotIn('half', one)
        grow(self.log, rows(400, 1))
        grow(launcher, ' a row\n')
        crash = grow(self.root / 'none.txt', 'CRASH code=0xC0000005\n')
        _info, two = self.piece([('launcher.log', launcher), ('x4lan-crash.txt', crash)])
        self.assertEqual([line for line in two.splitlines() if line.startswith('[@')],
                         ['[@launcher.log] 15:00:02 half a row', '[@x4lan-crash.txt] CRASH code=0xC0000005'])

    def test_a_small_file_that_grew_a_lot_keeps_its_end(self):
        launcher = grow(self.root / 'launcher.log', ''.join(f'line {n:06d}\n' for n in range(1000)))
        with mock.patch.object(savereport, 'EXTRA_MAX', 1200):
            _info, text = self.piece([('launcher.log', launcher)])
        kept = [line for line in text.splitlines() if line.startswith('[@')]
        self.assertEqual((kept[0], kept[-1], len(kept)), ('[@launcher.log] line 000901', '[@launcher.log] line 000999', 99))
        self.assertIn('cut=10812', text)

    def test_every_piece_is_cleaned_with_what_the_earlier_ones_taught(self):
        grow(self.log, '[X4LAN] NATIVE_GATE CHAT_ARMED slot=2 name=Pilotka\nplayer Pilotka at 8.8.4.4\n')
        _info, one = self.piece()
        self.assertIn('player slot-2 at ip-1', one)
        grow(self.log, 'Pilotka again, now 9.9.9.9, before 8.8.4.4 and code ABCD-EF23\n'
                       '[X4LAN] NATIVE_GATE CHAT tick=9 slot=2 name=Pilotka text=secret%20words\n')
        _info, two = self.piece()
        self.assertIn('slot-2 again, now ip-2, before ip-1 and code <code>', two)
        for word in ('Pilotka', 'secret', '9.9.9.9', '8.8.4.4', 'ABCD-EF23'):
            self.assertNotIn(word, one + two)

    def test_a_name_the_small_files_alone_tell_is_out_of_the_logs_rows_too(self):
        """A piece goes while the game runs, by a launcher that may know nobody: a guest's name stands in X4's rows, and only
        the launcher's log says whose it is, behind them."""
        grow(self.log, 'ship of Zora Vex undocked\n')
        launcher = grow(self.root / 'launcher.log', 'hello Zora Vex\nlobby: the page asks NAME|Zora Vex\n')
        _info, one = self.piece([('launcher.log', launcher)])
        self.assertIn('ship of name-1 undocked\n', one)
        self.assertNotIn('Zora', one)
        grow(self.log, 'ship of Zora Vex docked\n')                         # and in every later piece
        _info, two = self.piece([('launcher.log', launcher)])
        self.assertIn('ship of name-1 docked\n', two)

    def test_no_piece_holds_a_name_a_line_or_a_code_in_hex(self):
        """The players' inputs and the Resync's word (tests/test_report_hex.py), wherever X4 stands in the row when the piece
        is made, and in the relay's rows behind the log."""
        relay = grow(self.root / 'relay.log', f'NATIVE_GATE RESYNC_ENDING tick=8 word={WHERE} at=1\n')
        whole = row(500, SAID, TYPED)
        for scrubber, may in ((lambda: report.Scrubber(), set()), (lambda: report.Scrubber(keep_usernames=True), {SHIP})):
            for cut in (40, whole.index('blobs=') + 3, whole.index('blobs=') + 40, len(whole) - 30, len(whole) - 1):
                self.pieces = savereport.Pieces(run=RUN, client='client1', slot=1, game=GAME, code='R-AB01', token='k')
                self.log.unlink()
                grow(self.log, 'boot\n' + row(499, SAID) + whole[:cut])
                _info, one = self.piece([('relay.log', relay)], scrubber())
                self.assertIn('INPUTS tick=499', one)
                self.assertNotIn('tick=500', one)
                grow(self.log, whole[cut:] + f'NATIVE_GATE RESYNC_WORD slot=1 word={WHERE}\n')
                _info, two = self.piece([('relay.log', relay)], scrubber())
                self.assertIn('INPUTS tick=500', two)
                self.assertIn('RESYNC_WORD slot=1 word=2:-:-:-\n', two)
                self.assertEqual((found_in(one) | found_in(two)) - may, set())

    def test_an_x4_that_started_again_writes_a_new_log(self):
        first, _text = self.piece()
        self.log.write_bytes(('boot\n' + rows(5000, 900)).encode())          # longer than before: not told by its size
        second, text = self.piece()
        self.assertEqual((second['start'], text), (0, 'boot\n' + rows(5000, 900)))
        self.assertNotEqual(first['name'].split('.')[1], second['name'].split('.')[1])

    def test_the_first_piece_of_a_kept_x4_starts_at_its_round(self):
        self.pieces.base = len(('boot\n' + rows(0, 200)).encode())
        _info, text = self.piece()
        self.assertEqual(text, rows(200, 200))

    def test_the_rest_for_the_games_end(self):
        first, _text = self.piece()
        grow(self.log, rows(400, 5))
        live = [('live/client1/engine-output.log', self.log, 0), ('live/client2/engine-output.log', self.log, 0)]
        rest = self.pieces.rest(live)
        self.assertEqual([(name, start) for name, _path, start in rest],
                         [('live/client1/engine-output.log', first['end']), ('live/client2/engine-output.log', 0)])
        # a resync started X4 again: the ended round's log is the game folder's copy, not the one that is written now
        run_dir = self.root / 'runs' / RUN
        (run_dir / 'client1').mkdir(parents=True)
        shutil.copyfile(self.log, run_dir / 'client1' / 'engine-output.log')
        self.log.write_bytes(('boot\n' + rows(9000, 900)).encode())
        self.assertEqual(self.pieces.rest(live[:1], run_dir),
                         [(f'runs/{RUN}/client1/engine-output.log', run_dir / 'client1' / 'engine-output.log', first['end'])])
        self.assertEqual(self.pieces.rest(live[:1]), live[:1])               # neither is here: all of what is


class SaveBackend(Backend):
    """The lobby's backend while a game runs: this X4's log, live."""

    def __init__(self, local, log):
        super().__init__(local)
        self.log_path = log

    def report_sources(self):
        return report.Sources(local=self.local, runs=self.local / 'runs', current=self.local / 'runs' / RUN,
                              live=(('client1/engine-output.log', self.log_path),))


class InTheFlow(FlowCase):
    def setUp(self):
        super().setUp()
        self.log = grow(self.root / 'x4' / 'x4ls-c1.log', 'boot\n' + rows(0, 400))
        (self.local / 'runs' / RUN).mkdir(parents=True)
        grow(self.local / 'runs' / RUN / 'launcher.log', '15:00:01 a game\n')
        for name, value in (('FIRST_S', 0.01), ('LAST_S', 0.01), ('GAP_S', 0.0), ('SAVE_QUIET_S', 0.0), ('HOLD_POLL_S', 0.01)):
            mock.patch.object(savereport, name, value).start()

    def game(self, **settings):
        flow = self.flow(SaveBackend(self.local, self.log))
        flow.game_seen(GAME, 2, 3, 'join')
        flow.session_running(run_dir=self.local / 'runs' / RUN)
        return flow

    def autosave(self, flow, tick=18000):
        before = sum('no piece now' in line or ' piece ' in line and ' of R-' in line for line in self.logs)
        flow.client_line(1, SAVED % tick)
        pieces = flow.save_reports.get(RUN)
        self.assertTrue(wait_for(lambda: pieces.due is None))
        return sum('no piece now' in line or ' piece ' in line and ' of R-' in line for line in self.logs) - before

    def pieces_text(self, code='R-AB01'):
        found = sorted((int(name.split('.')[2].split('-')[0]), name) for (at, name) in self.master.logs if at == code
                       and name.startswith(f'runs/{RUN}.'))
        return ''.join(line for _start, name in found for line in self.master.whole_log(code, name).splitlines(True)
                       if not line.startswith('[@') and not line.startswith('[X4 Online report piece]'))

    def test_every_autosave_one_piece_of_one_report(self):
        flow = self.game()
        self.assertEqual(self.autosave(flow), 1)
        grow(self.log, rows(400, 300))
        self.assertEqual(self.autosave(flow, 36000), 1)
        self.assertEqual(len(self.master.sent), 1)                           # the description once
        sent, more = self.master.sent[0], self.master.more[0]
        self.assertEqual((sent['kind'], sent['auto'], sent['slot'], sent['names']), ('session', True, 2, False))
        self.assertEqual(sent['game'], '')                                   # no word of it on the other players' pages
        self.assertEqual(sent['note'], f'pieces of game {GAME} run {RUN} slot 2')
        self.assertEqual((more['report']['game'], more['report']['pieces'], more['rate']), (GAME, True, savereport.RATE))
        self.assertFalse([name for name in more['files'] if name.endswith('.log') or 'census' in name or 'save' in name])
        self.assertEqual(self.pieces_text(), self.log.read_text())
        self.assertEqual([info['info']['rate'] for info in self.master.logs.values()], [savereport.RATE] * 2)
        self.assertEqual(list((self.local / 'reports').glob('piece-*')), [])

    def test_the_description_knows_every_name_the_round_told_so_far(self):
        """It is the first thing that goes: the X4 log and the small files are read for names before it is made."""
        flow = self.game()
        grow(self.log, '[X4LAN] NATIVE_GATE CHAT_ARMED slot=3 name=Zora%20Vex\n')
        grow(self.local / 'runs' / RUN / 'launcher.log', 'lobby: the page asks NAME|Quinn of Mars\n')
        known, made = [], savereport.collect_start
        with (mock.patch.object(flow, 'report_name_on', lambda: False),      # 'Include username in reports' off
              mock.patch.object(savereport, 'collect_start', lambda *a: known.append(dict(a[3].players)) or made(*a))):
            self.autosave(flow)
        self.assertEqual(len(known), 1)
        self.assertEqual(known[0].get('Zora Vex'), 'slot-3')
        self.assertIn('Quinn of Mars', known[0])

    def test_the_games_end_sends_the_rest_only(self):
        flow = self.game()
        self.autosave(flow)
        grow(self.log, rows(400, 50))
        flow.backend.busy = False
        flow.session_over.set()
        flow.game_over({'outcome': 'played'}, self.local / 'runs' / RUN)
        name = 'live/client1/engine-output.log.xz'
        self.assertTrue(wait_for(lambda: self.master.whole_log('R-AB02', name) is not None))
        self.assertEqual(self.master.whole_log('R-AB02', name), rows(400, 50))
        self.assertEqual(self.master.more[1]['report']['follows'], ['R-AB01'])
        self.assertEqual((self.master.sent[1]['kind'], self.master.sent[1]['game']), ('ended', GAME))
        grow(self.log, rows(500, 5))
        flow.client_line(1, SAVED % 54000)                                   # the round is over: no piece any more
        time.sleep(0.1)
        self.assertEqual(len(self.master.logs), 2)

    def own_end(self, flow, cause='stop reason=7', client=1):
        """The row as the launcher gets it: the flow and the resync's watch, whose mark 'stopped' opens its timetable."""
        row = f'[=ERROR=] 9.00 [X4LAN] NATIVE_GATE SESSION_ENDED slot=p1 cause={cause} tick=29946 paused=1'
        self.addCleanup(rejoin.RESYNC_SEEN.clear)
        self.addCleanup(rejoin.resync_close)
        with mock.patch.object(savereport, 'ENDED_S', 0.01, create=True):
            rejoin.Watch('join', self.local / 'runs' / RUN, 0, log=self.logs.append).client_line(client, row)
            flow.client_line(client, row)
            pieces = flow.save_reports.get(RUN)
            self.assertTrue(wait_for(lambda: pieces is None or pieces.due is None))

    def test_who_lost_the_line_and_switches_the_pc_off_has_sent_the_loss(self):
        """No game_over comes: X4 stands on its ended page until the power goes. Ten minutes since the last piece or not."""
        mock.patch.object(savereport, 'GAP_S', 600.0).start()
        flow = self.game()
        self.assertEqual(self.autosave(flow), 1)
        grow(self.log, rows(400, 60) + '[X4LAN] NATIVE_GATE STOP slot=p1 completed=29946 reason=7\n')
        self.own_end(flow)
        self.assertEqual(self.pieces_text(), self.log.read_text())
        self.assertIn('reason=7', self.pieces_text())
        self.assertEqual(len(self.master.sent), 1)                           # one report still

    def test_the_games_end_behind_it_has_the_rest_only(self):
        flow = self.game()
        self.autosave(flow)
        grow(self.log, rows(400, 60))
        self.own_end(flow, 'lost reason=0')
        grow(self.log, 'on the ended page\n')
        flow.backend.busy = False
        flow.session_over.set()
        flow.game_over({'outcome': 'played'}, self.local / 'runs' / RUN)
        name = 'live/client1/engine-output.log.xz'
        self.assertTrue(wait_for(lambda: self.master.whole_log('R-AB02', name) is not None))
        self.assertEqual(self.master.whole_log('R-AB02', name), 'on the ended page\n')

    def test_without_an_autosave_the_end_goes_too(self):
        flow = self.game()
        self.own_end(flow)
        self.assertEqual(self.pieces_text(), self.log.read_text())

    def test_a_resync_the_host_presses_behind_it_holds_it(self):
        flow = self.game()
        self.own_end(flow)
        self.assertTrue(rejoin.resync_running())                             # the mark of the end is there, and held nothing
        gate = savereport.Gate(flow, flow.save_reports[RUN], time.monotonic)
        self.assertEqual(gate(), '')
        rejoin.resync_step(self.logs.append, 'start_told')                   # the host continues the game: a resync now
        self.assertEqual(gate(), 'resync')

    def test_no_piece_for_a_resync_with_sending_off_or_twice(self):
        flow = self.game()
        self.own_end(flow, 'resync reason=0')
        rejoin.resync_close()                                                # the next round runs
        flow.report_settings['auto'] = False
        self.own_end(flow)
        self.assertEqual(self.master.sent, [])
        flow.report_settings['auto'] = True
        self.own_end(flow)
        grow(self.log, rows(400, 60))
        self.own_end(flow)
        self.assertEqual((len(self.master.sent), len(self.master.logs)), (1, 1))

    def test_the_games_end_leaves_the_callers_priority_alone(self):
        # the launcher's main thread makes the end's report and starts the next game's X4, which inherits it on Linux
        flow, lowered = self.game(), []
        flow.session_over.set()
        with mock.patch.object(report, 'low_priority', lambda: lowered.append(threading.current_thread())):
            flow.game_over({'outcome': 'played'}, self.local / 'runs' / RUN)
        self.assertTrue(lowered)
        self.assertNotIn(threading.current_thread(), lowered)
        self.assertTrue(list((self.local / 'reports').glob('*')) or self.master.sent)   # made before the caller goes on

    @unittest.skipUnless(sys.platform.startswith('linux'), 'a Linux thread keeps the priority it was given')
    def test_a_program_started_after_the_games_end_has_the_priority_of_before(self):
        def nice():
            return int(subprocess.run([sys.executable, '-c', 'import os; print(os.nice(0))'], capture_output=True, text=True).stdout)
        before, flow = nice(), self.game()
        flow.session_over.set()
        with mock.patch.object(report, 'low_priority', LOW_PRIORITY):       # the real one: FlowCase turns it off
            flow.game_over({'outcome': 'played'}, self.local / 'runs' / RUN)
        self.assertEqual(nice(), before)

    def test_a_game_without_an_autosave_ends_as_ever(self):
        flow = self.game()
        flow.session_over.set()
        flow.game_over({'outcome': 'played'}, self.local / 'runs' / RUN)
        name = 'live/client1/engine-output.log.xz'
        self.assertTrue(wait_for(lambda: self.master.whole_log('R-AB01', name) is not None))
        self.assertEqual(self.master.whole_log('R-AB01', name), self.log.read_text())
        self.assertNotIn('follows', self.master.more[0]['report'])

    def test_a_desyncs_second_part_goes_on_from_the_piece_and_the_next_piece_from_it(self):
        flow = self.game()
        self.autosave(flow)
        grow(self.log, rows(400, 50))
        job = netplay.DesyncJob(tick=410, source='client', game=dict(flow.game_now), row={}, seen_at=time.time())
        job.idle.set()
        flow.desync_job = job
        self.assertEqual(flow.desync_part(job, 2, logs=True)[0], 'sent')
        name = 'live/client1/engine-output.log.xz'
        self.assertEqual(self.master.whole_log('R-AB02', name), rows(400, 50))
        self.assertEqual(self.master.more[1]['report']['follows'], ['R-AB01'])
        grow(self.log, rows(450, 20))
        self.autosave(flow, 54000)
        self.assertTrue(self.pieces_text().endswith(rows(399, 1) + rows(450, 20)))

    def test_a_server_that_does_not_answer_is_not_asked_again_before_the_next_autosave(self):
        flow = self.game()
        self.autosave(flow)
        self.master.refuse = 'rate_limited'
        grow(self.log, rows(400, 50))
        self.assertEqual(self.autosave(flow), 1)
        self.assertIn("no piece now", self.logs[-1])
        self.assertEqual(len(self.master.logs), 1)
        time.sleep(0.2)
        self.assertEqual(len(self.master.logs), 1)                           # no loop
        self.master.refuse = ''
        grow(self.log, rows(450, 50))
        self.autosave(flow)
        self.assertEqual((len(self.master.logs), len(self.master.sent)), (2, 1))
        self.assertEqual(self.pieces_text(), self.log.read_text())

    def test_a_report_the_server_threw_away_gets_a_new_whole_one(self):
        flow = self.game()
        self.autosave(flow)
        self.master.refuse = 'not_found'
        grow(self.log, rows(400, 50))
        self.autosave(flow)
        self.master.refuse = ''
        self.autosave(flow)
        self.assertEqual(len(self.master.sent), 2)
        self.assertEqual(self.pieces_text('R-AB02'), self.log.read_text())   # what went before went with the first one
        name = next(name for code, name in self.master.logs if code == 'R-AB02')
        self.assertIn('[@launcher.log] 15:00:01 a game', self.master.whole_log('R-AB02', name))

    def test_a_desync_after_the_server_threw_the_report_away_has_the_whole_log(self):
        flow = self.game()
        self.autosave(flow)
        self.master.refuse = 'not_found'
        grow(self.log, rows(400, 50))
        self.autosave(flow)
        self.master.refuse = ''
        job = netplay.DesyncJob(tick=410, source='client', game=dict(flow.game_now), row={}, seen_at=time.time())
        job.idle.set()
        flow.desync_job = job
        self.assertEqual(flow.desync_part(job, 2, logs=True)[0], 'sent')
        self.assertEqual(self.master.whole_log('R-AB02', 'live/client1/engine-output.log.xz'), self.log.read_text())
        self.assertNotIn('follows', self.master.more[1]['report'])

    def test_switched_off_nothing_goes_and_a_running_piece_stops(self):
        flow = self.game()
        flow.set_auto_reports(False)
        flow.client_line(1, SAVED % 18000)
        time.sleep(0.1)
        self.assertEqual((self.master.sent, self.master.logs), ([], {}))
        flow.set_auto_reports(True)
        self.assertEqual(self.autosave(flow), 1)
        gate = savereport.Gate(flow, flow.save_reports[RUN], time.monotonic)
        self.assertEqual(gate(), '')
        flow.set_auto_reports(False)
        self.assertRaisesRegex(savereport.Stopped, 'switched off', gate)

    def test_only_a_written_autosave_starts_a_piece_and_only_while_it_is_on(self):
        flow = self.game()
        flow.client_line(1, '[X4LAN] NATIVE_GATE PERIODIC_SAVE armed tick=18000')
        self.assertIsNone(flow.save_reports[RUN].due)
        self.assertIsNotNone(flow.save_reports[RUN].saving_at)
        flow.set_auto_reports(False)
        flow.client_line(1, SAVED % 18000)
        self.assertIsNone(flow.save_reports[RUN].due)

    def test_the_piece_waits_for_its_moment(self):
        flow = self.game()
        with mock.patch.object(savereport, 'FIRST_S', 0.5), mock.patch.object(savereport, 'LAST_S', 0.5):
            flow.client_line(1, SAVED % 18000)
            time.sleep(0.2)
            self.assertEqual(self.master.sent, [])
            self.assertTrue(wait_for(lambda: self.master.logs))

    def test_what_the_gate_asks_before_every_block(self):
        flow = self.game()
        self.autosave(flow)
        pieces = flow.save_reports[RUN]
        gate = savereport.Gate(flow, pieces, time.monotonic)
        self.assertEqual(gate(), '')
        gate.watch = mock.Mock(grown=lambda: True)
        self.assertEqual(gate(), 'delay')
        gate.watch = None
        pieces.stop()
        self.assertRaisesRegex(savereport.Stopped, 'desync', gate)
        pieces.go_on()
        self.assertEqual(gate(), '')
        flow.end_now(self.local / 'runs' / RUN)                             # the round is over at once
        self.assertRaisesRegex(savereport.Stopped, 'over', gate)

    def test_an_address_keeps_its_name_from_piece_to_piece(self):
        flow = self.game()
        grow(self.log, 'from 8.8.4.4\n')
        self.autosave(flow)
        grow(self.log, 'from 9.9.9.9 and 8.8.4.4\n')
        self.autosave(flow)
        self.assertTrue(self.pieces_text().endswith('from ip-1\nfrom ip-2 and ip-1\n'), self.pieces_text()[-80:])

    def test_a_test_launcher_sends_none_to_the_players_server(self):
        flow = self.game()
        with mock.patch.object(netplay.Flow, 'auto_refused', lambda self: True):
            flow.client_line(1, SAVED % 18000)
            self.assertTrue(wait_for(lambda: flow.save_reports[RUN].due is None))
        self.assertEqual((self.master.sent, self.master.logs), ([], {}))

    def test_a_resync_holds_it_and_it_goes_on_afterwards(self):
        flow = self.game()
        rejoin.RESYNC_T0[0] = time.monotonic()
        flow.client_line(1, SAVED % 18000)
        time.sleep(0.8)
        self.assertEqual(self.master.sent, [])
        rejoin.resync_close()
        self.assertTrue(wait_for(lambda: self.master.logs))
        self.assertTrue(wait_for(lambda: any('held: resync' in line for line in self.logs)))

    def test_held_too_long_it_is_given_up(self):
        flow = self.game()
        with mock.patch.object(savereport, 'HOLD_MAX_S', 0.05):
            rejoin.RESYNC_T0[0] = time.monotonic()
            self.assertEqual(self.autosave(flow), 1)
        self.assertRegex(self.logs[-1], "held too long: (resync|no wait)")
        self.assertEqual(self.master.sent, [])
        rejoin.resync_close()
        self.assertEqual(self.autosave(flow), 1)
        self.assertEqual(self.pieces_text(), self.log.read_text())

    def test_the_relays_joins_reach_it(self):
        flow = self.game()
        self.autosave(flow)
        pieces = flow.save_reports[RUN]
        flow.relay_line('NATIVE_GATE JOIN slot=3 requested')
        self.assertEqual(pieces.busy(time.monotonic()), 'join')
        flow.relay_line('NATIVE_GATE JOIN slot=3 joined tick=5 catch_up_s=2.0')
        self.assertEqual(pieces.busy(time.monotonic()), '')
        flow.client_line(1, '[X4LAN] NATIVE_GATE JOIN_START_APPLY slot=3 tick=5')
        self.assertEqual(pieces.busy(time.monotonic()), 'join')

    def test_a_new_round_is_a_new_report(self):
        flow = self.game()
        self.autosave(flow)
        second = self.local / 'runs' / '20261227-160000-lobby1'
        second.mkdir()
        flow.end_now(self.local / 'runs' / RUN)
        flow.session_running(run_dir=second)
        grow(self.log, rows(400, 50))
        base = self.log.stat().st_size
        grow(self.log, rows(1000, 50))
        flow.backend.report_sources = lambda: report.Sources(
            local=self.local, runs=self.local / 'runs', current=second, live=(('client1/engine-output.log', self.log),),
            live_from=(('client1/engine-output.log', base),))
        flow.client_line(1, SAVED % 100)
        self.assertTrue(wait_for(lambda: len(self.master.logs) == 2))
        self.assertEqual(self.master.more[1]['report']['from'], base)
        name = next(name for code, name in self.master.logs if code == 'R-AB02')
        self.assertTrue(self.master.whole_log('R-AB02', name).startswith(rows(1000, 50)))


class Uploads(unittest.TestCase):
    """Every way a save leaves this PC holds the piece (savereport.upload)."""

    def test_the_masters_upload_and_both_servers_of_a_joins_files(self):
        launcher = ROOT / 'src/lockstep/launcher'
        for name, sends in (('masterclient.py', "'PUT', f'/games/"), ('joinfiles.py', 'conn.sendall(block)'),
                            ('netfiles.py', 'conn.sendall(block)'), ('netdropin.py', 'self.send(tick, slot)')):
            lines = (launcher / name).read_text(encoding='utf-8').splitlines()
            at = next(n for n, line in enumerate(lines) if sends in line)
            self.assertTrue(any('savereport.upload()' in line for line in lines[max(0, at - 10):at]), name)

    def test_an_upload_to_the_master_counts_while_it_runs(self):
        seen = []

        class Client(masterclient.MasterClient):
            def _open(self, request, *more, **named):
                seen.append(savereport.uploading())
                raise masterclient.MasterError('unreachable', 'no')
        with tempfile.TemporaryDirectory() as tmp:
            path = grow(Path(tmp) / 'save.xml.gz', 'x' * 100)
            with self.assertRaises(masterclient.MasterError):
                Client('http://127.0.0.1:1').upload(GAME, 's' * 32, path.name, path)
        self.assertEqual((seen, savereport.uploading()), ([True], False))


class RealMaster(MasterCase):
    """A real master on 127.0.0.1 takes the pieces, a held upload lives, a stopped one leaves nothing behind, and
    fetch_reports makes one report of what the server has."""

    def setUp(self):
        super().setUp()
        self.tmp = tempfile.TemporaryDirectory()
        self.root = Path(self.tmp.name)
        self.addCleanup(self.tmp.cleanup)
        self.log = grow(self.root / 'x4ls-c1.log', 'boot\n' + rows(0, 3000))
        self.client = masterclient.MasterClient(f'http://127.0.0.1:{self.port}')
        self.pieces = savereport.Pieces(run=RUN, client='client1', slot=2, game=GAME)
        self.scrubber = report.Scrubber(user_names=['Mara'])

    def start(self):
        sources = report.Sources(local=self.root, runs=self.root / 'runs')
        meta = {'release': MASTER_RELEASE, 'game': GAME, 'slot': 2, 'kind': 'session', 'run': RUN,
                'note': savereport.NOTE.format(game=GAME, run=RUN, slot=2), 'pieces': True, 'from': 0}
        savereport.collect_start(sources, self.root / 'start.zip', meta, self.scrubber)
        answer = report.send_with(self.client, self.root / 'start.zip', {**meta, 'game': ''}, auto=True, rate=1 << 20)
        self.pieces.code, self.pieces.token = answer['code'], answer['log_token']

    def piece(self, hold=None, answered=True, files=()):
        info = savereport.pack(self.pieces, self.log, files, self.root / 'p.xz', self.scrubber)
        self.assertTrue(savereport.send(self.pieces, self.root / 'p.xz', info, self.client, hold, rate=1 << 20))
        if answered:
            savereport.done(self.pieces, info, self.scrubber)
        return info

    def folder(self, code):
        """The server's folder of a report as fetch_reports.download leaves it."""
        target = self.root / 'fetched' / code
        shutil.copytree(next((self.data / 'reports').glob(f'*/{code}')), target)
        fetch_reports.unpack(target)
        return target

    def test_the_pieces_become_one_report(self):
        self.start()
        launcher = grow(self.root / 'launcher.log', 'started\n')
        self.piece(files=[('launcher.log', launcher)])
        grow(self.log, rows(3000, 500))
        self.piece(answered=False)                                           # the server has it, its answer was lost
        grow(self.log, rows(3500, 500))
        grow(launcher, 'more\n')
        self.piece(files=[('launcher.log', launcher)])                       # the same rows again and the new ones
        said = []
        found = fetch_reports.one_report(self.folder(self.pieces.code), (), said.append)['client1']
        self.assertEqual(found['path'].read_text(), self.log.read_text())
        self.assertEqual((found['from'], found['to'], found['holes']), (0, self.log.stat().st_size, []))
        self.assertEqual((found['path'].parent / 'launcher.log').read_text(), 'started\nmore\n')
        self.assertIn('no hole', said[0])
        self.assertIn(f'game {GAME}, slot 2, run {RUN}', said[0])

    def test_the_ends_report_completes_it_and_a_lost_piece_is_a_hole(self):
        self.start()
        self.piece()
        grow(self.log, rows(3000, 100))
        a, b = self.pieces.end, self.log.stat().st_size
        self.pieces.went(self.log, b)                                        # as if a piece in the middle was lost
        grow(self.log, rows(3100, 100))
        self.piece()
        grow(self.log, rows(3200, 7))
        rest = self.root / 'rest.xz'
        info = report.pack_log(self.log, rest, self.scrubber, start=self.pieces.end)
        meta = {'release': MASTER_RELEASE, 'game': GAME, 'slot': 2, 'kind': 'ended', 'follows': [self.pieces.code]}
        savereport.collect_start(report.Sources(local=self.root, runs=self.root / 'runs'), self.root / 'end.zip',
                                 {**meta, 'run': RUN}, self.scrubber)
        end = report.send_with(self.client, self.root / 'end.zip', meta, auto=True)
        self.client.send_log_part(end['code'], end['log_token'], 'live/client1/engine-output.log.xz', 0, 1, rest, 0,
                                  info['bytes'], info['bytes'], info['sha256'], info={key: info[key] for key in
                                                                                      ('mode', 'start', 'end', 'raw', 'lines')})
        first, last = self.folder(self.pieces.code), self.folder(end['code'])
        found = fetch_reports.one_report(first, [last], lambda _t: None)['client1']
        self.assertEqual((found['holes'], found['to']), ([(a, b)], self.log.stat().st_size))
        self.assertEqual(found['reports'], [self.pieces.code, end['code']])
        self.assertEqual(found['path'].read_text(), 'boot\n' + rows(0, 3000) + rows(3100, 107))
        # the index rows: found by the game although the server's own field is empty, its pieces counted
        index = [json.loads(line) for line in (self.data / 'reports' / 'index.jsonl').read_text().splitlines()]
        listed, logs = fetch_reports.split_logs(index)
        self.assertEqual([row['code'] for row in fetch_reports.matching(listed, game=GAME)], [self.pieces.code, end['code']])
        self.assertIn('2 pieces of the log', fetch_reports.row_line(listed[0], logs[self.pieces.code]))
        self.assertEqual([row['kind'] for row in self.master.reports.recent(GAME)], ['ended'])   # the others' pages hear of the end's only

    def test_a_held_block_is_a_few_bytes_after_a_rest(self):
        slept = []
        held = masterclient.Throttled(io.BytesIO(bytes(5000)), 1 << 20, sleep=slept.append, hold=lambda: 'join')
        self.assertEqual((len(held.read(4000)), slept), (64, [2.0]))
        self.assertEqual(len(held.read(10)), 10)

    def test_a_held_upload_lives_and_goes_on(self):
        self.start()
        asked = []

        def hold():
            asked.append(1)
            return 'delay' if len(asked) < 6 else ''
        with mock.patch.object(masterclient.Throttled, 'HOLD_GAP_S', 0.05):
            info = self.piece(hold=hold)
        folder = next((self.data / 'reports').glob(f'*/{self.pieces.code}'))
        self.assertEqual((folder / 'logs' / info['name']).stat().st_size, info['bytes'])

    def test_a_stopped_upload_ends_at_once_and_the_next_piece_has_its_rows(self):
        grow(self.log, ''.join(os.urandom(40).hex() + '\n' for _ in range(6000)))
        self.start()
        blocks = []

        def hold():
            blocks.append(1)
            if len(blocks) == 3:
                raise savereport.Stopped('the round is over')
            return ''
        with self.assertRaises(savereport.Stopped):
            self.piece(hold=hold)
        self.assertEqual((len(blocks), self.pieces.end), (3, 0))
        info = self.piece()
        self.assertEqual(info['start'], 0)
        found = fetch_reports.one_report(self.folder(self.pieces.code), (), lambda _t: None)['client1']
        self.assertEqual(found['path'].read_text(), self.log.read_text())


class Joined(unittest.TestCase):
    """fetch_reports.join_logs: the end report's whole log from its first byte out of the pieces."""

    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.root = Path(self.tmp.name)
        self.addCleanup(self.tmp.cleanup)

    def folder(self, code, stretches, follows=(), **inside):
        logs = {}
        for name, start, text in stretches:
            packed = lzma.compress(text.encode())
            path = self.root / code / 'logs' / name
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_bytes(packed)
            logs[name] = {'bytes': len(packed), 'mode': 'full', 'start': start, 'end': start + len(text), 'complete': True}
        (self.root / code / 'files').mkdir(parents=True)
        (self.root / code / 'files' / 'report.json').write_text(json.dumps({'follows': list(follows), **inside}))
        (self.root / code / 'meta.json').write_text(json.dumps({'code': code, 'logs': logs}))
        return self.root / code

    def name(self, start, end):
        return f'runs/{RUN}.abcdef.{start}-{end}/client1/engine-output.log.xz'

    def test_through_pieces_and_a_desync(self):
        self.folder('R-AAAA', [(self.name(0, 4), 0, 'aaa\n'), (self.name(4, 6), 4, 'b\n'), (self.name(4, 8), 4, 'b\nc\n'),
                               (self.name(12, 14), 12, 'e\n')])
        self.folder('R-BBBB', [('live/client1/engine-output.log.xz', 8, 'ddd\n')], ['R-AAAA'])
        end = self.folder('R-CCCC', [('live/client1/engine-output.log.xz', 14, 'f\n')], ['R-AAAA', 'R-BBBB'])
        logs = fetch_reports.join_logs(end, lambda code: self.root / code, out=lambda _t: None)
        info = logs['live/client1/engine-output.log.xz']
        self.assertEqual(info['path'].read_text(), 'aaa\nb\nc\nddd\ne\nf\n')
        self.assertEqual((info['start'], info['raw'], info['lines']), (0, 16, 6))

    def test_a_kept_x4s_round_starts_at_its_own_byte(self):
        self.folder('R-AAAA', [(self.name(100, 104), 100, 'aaa\n')], **{'from': 100})
        end = self.folder('R-CCCC', [('live/client1/engine-output.log.xz', 104, 'f\n')], ['R-AAAA'])
        said = []
        logs = fetch_reports.join_logs(end, lambda code: self.root / code, said.append)
        self.assertEqual(logs['live/client1/engine-output.log.xz']['path'].read_text(), 'aaa\nf\n')
        self.assertIn("this round's first", said[0])


if __name__ == '__main__':
    unittest.main()
