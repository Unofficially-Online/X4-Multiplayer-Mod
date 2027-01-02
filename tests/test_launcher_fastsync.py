"""Faster resyncs (fastsync-1, 13 Dec): the parts of a resync that waited for nothing it needs, each moved out of the
path from the host's Resync to the first common step. Synthetic: fakes for the flow, the master and the files; no X4."""
import sys
import threading
import time
import unittest
from pathlib import Path
from unittest import mock

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / 'src'))
import hashlib  # noqa: E402
import tempfile  # noqa: E402
from lockstep.launcher import milestone, netjoin, netkit, netlobby, rejoin, savepack  # noqa: E402
import json  # noqa: E402
import gzip  # noqa: E402
import random  # noqa: E402


class SlowFlow:
    """flow.game_over that takes `seconds` (the report's zip) and notes the thread it ran in."""

    def __init__(self, seconds=0.0, fail=False):
        self.seconds = seconds
        self.fail = fail
        self.calls = []
        self.done = threading.Event()

    def game_over(self, result, run_dir=None):
        self.calls.append((result, run_dir, threading.current_thread().name))
        time.sleep(self.seconds)
        self.done.set()
        if self.fail:
            raise OSError('disk full')


class GameOverTest(unittest.TestCase):
    """The thread's report itself: the hold for the next round's load (ReportHoldTest) is released at once here."""

    def setUp(self):
        patcher = mock.patch.dict('os.environ', {'X4MP_REPORT_AFTER_START': '0'})
        patcher.start()
        self.addCleanup(patcher.stop)
        kept = rejoin.RESYNC_T0[0]
        rejoin.RESYNC_T0[0] = None   # no resync left running by an earlier test: report work waits while one runs
        self.addCleanup(rejoin.RESYNC_T0.__setitem__, 0, kept)

    def test_handed_round_does_not_wait_for_the_report(self):
        flow, lines = SlowFlow(seconds=0.5), []
        began = time.monotonic()
        worker = netlobby.game_over(flow, {'outcome': 'desync'}, Path('run'), True, lines.append)
        self.assertLess(time.monotonic() - began, 0.3)   # the next round starts before the zip is made
        self.assertIsNotNone(worker)
        worker.join(5)
        self.assertTrue(flow.done.is_set())
        self.assertEqual(flow.calls, [({'outcome': 'desync'}, Path('run'), 'netlobby-game-over')])
        self.assertTrue(any('beside the next round' in line for line in lines))

    def test_a_round_that_ends_the_launcher_makes_it_before_going_on(self):
        flow = SlowFlow(seconds=0.2)
        began = time.monotonic()
        self.assertIsNone(netlobby.game_over(flow, {'outcome': 'played'}, Path('run'), False, print))
        self.assertGreaterEqual(time.monotonic() - began, 0.15)   # Windows' clock steps ~16 ms
        self.assertEqual(flow.calls[0][2], threading.current_thread().name)

    def test_a_failing_report_is_logged_and_never_raised(self):
        flow, lines = SlowFlow(fail=True), []
        worker = netlobby.game_over(flow, {'outcome': 'desync'}, Path('run'), True, lines.append)
        worker.join(5)
        self.assertTrue(any('OSError: disk full' in line for line in lines))

    def test_a_resync_with_x4_restarted_makes_it_beside_the_next_round(self):
        """resync-net: X4 restarts (not handed over) but a resync's next round follows: the report goes beside it too,
        with its timing row (g9: the continue waited 28 s for it)."""
        flow, lines = SlowFlow(seconds=0.5), []
        began = time.monotonic()
        worker = netlobby.game_over(flow, {'outcome': 'desync'}, Path('run'), False, lines.append, beside=True)
        self.assertLess(time.monotonic() - began, 0.3)
        worker.join(5)
        self.assertTrue(any('(resync, X4 restarted)' in line for line in lines), lines)
        self.assertTrue(any(line.startswith("resync net: the ended round's report ") for line in lines), lines)

    def test_resync_follows_only_for_a_resync_round_and_when_on(self):
        host = {'rejoin': {'role': 'host', 'save_id': 'abc'}, 'rejoin_info': {'name': 'G', 'slot': 1}}
        self.assertTrue(netlobby.resync_follows(host))
        self.assertFalse(netlobby.resync_follows({'outcome': 'played'}))
        self.assertFalse(netlobby.resync_follows({'rejoin': {'role': 'host'}, 'rejoin_info': {}}))   # no save: no round
        self.assertFalse(netlobby.resync_follows(None))
        with mock.patch.dict('os.environ', {'X4MP_RESYNC_NET': '0'}):
            self.assertFalse(netlobby.resync_follows(host))

    def test_the_thread_runs_at_the_lowest_priority(self):
        flow = SlowFlow()
        with mock.patch('lockstep.launcher.report.low_priority') as low:
            netlobby.game_over(flow, {}, Path('run'), True, print).join(5)
        low.assert_called_once_with()


class AheadKit:
    """A kit in a temporary folder; a fake continue (milestone.prepare) that takes `seconds` and writes the session."""
    kind = 'checkout'

    def __init__(self, root):
        self.root = Path(root)
        (self.root / 'gate.dll').write_bytes(b'dll')
        self.gate_dll = self.root / 'gate.dll'
        self.sessions = self.root / 'sessions'
        self.save = self.root / 'desync-t100.xml.gz'
        self.save.write_bytes(b'save')


class PrepareAheadTest(unittest.TestCase):
    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.kit = AheadKit(folder.name)
        self.made, self.lines, self.seconds, self.broken = [], [], 0.0, False
        dll_sha = hashlib.sha256(b'dll').hexdigest()

        def prepare(o, log):
            self.made.append((tuple(o.open), threading.current_thread().name))
            time.sleep(self.seconds)
            if self.broken:
                raise milestone.ContinueError('the save is broken')
            (o.out / 'overlay').mkdir(parents=True)
            (o.out / 'overlay' / netkit.RECIPE).write_text(json.dumps({'open': list(o.open), 'gate_dll_sha': dll_sha}))
            (o.out / netkit.SESSION_SAVE).write_bytes(b'prepared')

        def session_of_overlay(overlay, snapshot):
            return mock.Mock(recipe=json.loads((overlay / netkit.RECIPE).read_text()), players=2, overlay=overlay)
        for patch in (mock.patch.object(milestone, 'prepare', prepare),
                      mock.patch.dict(milestone.os.environ, {milestone.APART_SWITCH: '0'}),   # this stand-in is here only
                      mock.patch.object(netkit, 'milestone_players', lambda *a, **k: 2),
                      mock.patch.object(netkit, 'session_of_overlay', session_of_overlay),
                      mock.patch.dict(netkit.AHEAD_FORMS, clear=True)):
            patch.start()
            self.addCleanup(patch.stop)

    def continued(self, open_slots=()):
        return netkit.milestone_session(self.kit, self.kit.save, 2, open_slots, log=self.lines.append)

    def test_the_continue_waits_for_the_one_made_ahead_and_takes_it(self):
        self.seconds = 0.4
        worker = netkit.prepare_ahead(self.kit, self.kit.save, 2, self.lines.append)
        time.sleep(0.1)
        began = time.monotonic()
        files = self.continued()
        self.assertLess(time.monotonic() - began, 5)      # it does not hang; that no second one was made says self.made below
        worker.join(5)
        self.assertEqual(self.made, [((), 'netkit-prepare-ahead')])
        self.assertTrue(str(files.overlay).endswith('overlay'))
        self.assertTrue(any('being prepared already' in line for line in self.lines))
        self.assertTrue(any('made ahead at the save is taken' in line for line in self.lines))
        self.assertEqual(netkit.PREPARING, {})

    def test_a_continue_after_it_takes_it_at_once(self):
        netkit.prepare_ahead(self.kit, self.kit.save, 2, self.lines.append).join(5)
        self.continued()
        self.assertEqual(len(self.made), 1)
        self.assertTrue(any('prepared ahead in' in line for line in self.lines))

    def test_a_continue_of_another_form_makes_it_again(self):
        netkit.prepare_ahead(self.kit, self.kit.save, 2, self.lines.append).join(5)
        self.continued(open_slots=(2,))   # a drop-in slot: the key does not name it, the form does
        self.assertEqual([m[0] for m in self.made], [(), (2,)])

    def test_a_failed_one_is_logged_and_the_continue_makes_it(self):
        self.broken = True
        netkit.prepare_ahead(self.kit, self.kit.save, 2, self.lines.append).join(5)
        self.assertTrue(any('not prepared ahead' in line and 'the save is broken' in line for line in self.lines))
        self.broken = False
        self.continued()
        self.assertEqual(len(self.made), 2)
        self.assertEqual(netkit.PREPARING, {})

    def test_without_one_made_ahead_the_continue_is_as_before(self):
        self.continued()
        self.continued()   # the kept session: nothing new (as before)
        self.assertEqual(len(self.made), 1)
        self.assertFalse(any('ahead' in line for line in self.lines))

    def test_the_kept_session_is_taken_only_with_the_same_open_places(self):
        for opened in ((), (2,), (2,), ()):   # waited for player 2, then began without him; its key is the same
            self.assertEqual(self.continued(open_slots=opened).recipe['open'], list(opened))
        self.assertEqual([m[0] for m in self.made], [(), (2,), ()])


class AheadHookTest(unittest.TestCase):
    def test_the_host_watch_prepares_ahead_the_joiner_does_not(self):
        backend = mock.Mock()
        flow = mock.Mock(backend=backend)
        for slot, wanted in ((1, backend.prepare_ahead), (2, None)):
            start = mock.Mock(slot=slot, host_slot=1, arm_at=0, snapshot=None, open_slots=(),
                              overlay=None, clients=2)
            with mock.patch.object(netlobby.rejoin, 'origin_entry', return_value=None):
                watch = netlobby.rejoin_watch(flow, start, None, Path('run'), print, {'tell': None})
            self.assertIs(watch.on_saved, wanted)

    def test_the_switch_turns_it_off(self):
        backend = netlobby.LobbyBackend.__new__(netlobby.LobbyBackend)
        backend.log = print
        with mock.patch.dict('os.environ', {netkit.AHEAD_SWITCH: '0'}), mock.patch.object(netkit, 'prepare_ahead') as ahead:
            self.assertIsNone(backend.prepare_ahead({'save': 'x.xml.gz', 'players': 2}))
        ahead.assert_not_called()


def save_xml(lines=30000, seed=3):
    rng = random.Random(seed)
    rows = ['<?xml version="1.0" encoding="UTF-8"?>', '<savegame>']
    rows += [f'<component class="ship_{rng.choice("sml")}" id="[0x{rng.randrange(1 << 24):x}]" x="{rng.randrange(-9, 9) * 1000}"/>'
             for _ in range(lines)]
    return ('\n'.join(rows + ['</savegame>', ''])).encode()


class ThreadedPackTest(unittest.TestCase):
    """The pack's xz in several streams on several threads (format 2) gives back the very same save."""

    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.root = Path(folder.name)
        self.save = self.root / 'session-save.xml.gz'
        writer = milestone.gz_writer(self.save, 1)
        writer.write(save_xml())
        writer.close()

    def round_trip(self, segment):
        packed, back = self.root / 'save.pack', self.root / f'back-{segment}.xml.gz'
        with mock.patch.object(savepack, 'SEGMENT', segment):
            header = savepack.pack(self.save, packed)
        savepack.unpack(packed, back, expect_sha=header['sha256'])
        self.assertEqual(back.read_bytes(), self.save.read_bytes())
        return header, packed

    def test_many_streams_come_back_byte_for_byte(self):
        for segment in (1 << 30, 99_991, 7_919, 1_048_576):   # one stream; boundaries anywhere in the read blocks
            header, packed = self.round_trip(segment)
            self.assertEqual(header['format'], 'x4mp-save-pack-2')
            with open(packed, 'rb') as handle:
                self.assertEqual(savepack.read_header(handle)['format'], 'x4mp-save-pack-2')

    def test_the_streams_follow_in_order_on_several_threads(self):
        seen = set()
        real = savepack.lzma.compress

        def compress(data, *args):
            seen.add(threading.current_thread().name)
            time.sleep(0.01)   # later segments may finish first: the order is the submission's
            return real(data, *args)
        with mock.patch.object(savepack.lzma, 'compress', compress):
            out = open(self.root / 'x.xz', 'wb')
            with savepack.XzSegments(out, threads=4, segment=10_000) as xz:
                data = save_xml(5000)
                for start in range(0, len(data), 3333):
                    xz.add(data[start:start + 3333])
                xz.close()
            out.close()
        self.assertGreater(len(seen), 1)
        self.assertTrue(all(name.startswith('save-pack-xz') for name in seen))
        self.assertEqual(savepack.lzma.decompress((self.root / 'x.xz').read_bytes()), data)

    def test_an_empty_xml_is_one_empty_stream(self):
        out = open(self.root / 'e.xz', 'wb')
        with savepack.XzSegments(out, threads=2) as xz:
            xz.close()
        out.close()
        self.assertEqual(savepack.lzma.decompress((self.root / 'e.xz').read_bytes()), b'')

    def test_a_format_1_pack_still_unpacks_and_may_not_hold_two_streams(self):
        with mock.patch.object(savepack, 'HEADER_FORMAT', 'x4mp-save-pack-1'):
            header, packed = self.round_trip(1 << 30)   # one stream, as a pack of before
            self.assertEqual(header['format'], 'x4mp-save-pack-1')
            with mock.patch.object(savepack, 'SEGMENT', 50_000):
                savepack.pack(self.save, packed)
        with self.assertRaisesRegex(savepack.PackError, 'bytes after its end|cut short'):
            savepack.unpack(packed, self.root / 'two.xml.gz')
        self.assertTrue(gzip.decompress(self.save.read_bytes()).startswith(b'<?xml'))


class ThreadedUnpackTest(ThreadedPackTest):
    """The joiner decodes a format-2 pack's streams on threads (their lengths in the header), deflates in order."""

    def test_the_streams_are_decoded_on_threads(self):
        seen = set()
        real = savepack.decode_stream

        def decode(data, limit):
            seen.add(threading.current_thread().name)
            return real(data, limit)
        with mock.patch.object(savepack, 'decode_stream', decode):
            header, packed = self.round_trip(20_011)
        with open(packed, 'rb') as handle:
            lengths = savepack.read_header(handle)['streams']
        self.assertGreater(len(lengths), 3)
        self.assertTrue(seen and all(name.startswith('save-unpack-xz') for name in seen))

    def rewrite_header(self, packed, change):
        data = packed.read_bytes()
        at = len(savepack.MAGIC)
        length = int.from_bytes(data[at:at + 4], 'big')
        header = json.loads(data[at + 4:at + 4 + length])
        change(header)
        text = json.dumps(header, sort_keys=True).encode('ascii')
        packed.write_bytes(data[:at] + len(text).to_bytes(4, 'big') + text + data[at + 4 + length:])

    def test_wrong_stream_lengths_are_refused_and_leave_no_save(self):
        header, packed = self.round_trip(20_011)
        for change in (lambda h: h['streams'].__setitem__(0, h['streams'][0] + 1),
                       lambda h: h['streams'].pop(),
                       lambda h: h['streams'].__setitem__(1, h['streams'][1] - 1)):
            self.round_trip(20_011)
            self.rewrite_header(packed, change)
            back = self.root / 'bad.xml.gz'
            with self.assertRaises(savepack.PackError):
                savepack.unpack(packed, back)
            self.assertFalse(back.exists())

    def test_no_stream_lengths_read_in_one_pass(self):
        header, packed = self.round_trip(20_011)
        self.rewrite_header(packed, lambda h: h.pop('streams'))
        back = self.root / 'one-pass.xml.gz'
        savepack.unpack(packed, back, expect_sha=header['sha256'])
        self.assertEqual(back.read_bytes(), self.save.read_bytes())


class JoinerPollTest(unittest.TestCase):
    def test_fast_after_a_resync_then_the_slow_pace(self):
        job = netjoin.JoinJob.__new__(netjoin.JoinJob)
        now = time.monotonic()
        with mock.patch.object(job, 'rejoining', return_value=('old', now + 600), create=True):
            self.assertEqual(job.poll_every(now, 5), netjoin.RESYNC_EVERY_S)
            self.assertEqual(job.poll_every(now - netjoin.RESYNC_FAST_S - 1, 5), 5)
        with mock.patch.object(job, 'rejoining', return_value=None, create=True):
            self.assertEqual(job.poll_every(now, 5), 5)   # an ordinary join: as before


if __name__ == '__main__':
    unittest.main()
