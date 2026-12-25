"""tools/dev/build_report.py: the players' reports, one line a build. Synthetic reports: no X4."""
import contextlib
import io
import json
from pathlib import Path
import sys
import tempfile
import unittest

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / 'tools/dev'))
import build_report                                                          # noqa: E402

PACE = 'NATIVE_GATE PACE ticks={} from={} steps_per_s={} p50_ms=25.0 p90_ms=27.0 p99_ms=40.0 max_ms=90 slips=1/0 held={}\n'
RATE = 'NATIVE_GATE RATE epoch={} from={} hz={}->{} why={} slot=1 busy_ms=20.0 frame_ms=0.0\n'


class BuildReport(unittest.TestCase):
    def report(self, root, name, release, slot, relay, phases=(), cpu='AMD Ryzen 5 5600X 6-Core'):
        folder = root / name
        (folder / 'runs/1').mkdir(parents=True)
        (folder / 'summary.json').write_text(json.dumps(dict(release=release, game='g1', slot=slot, timing=dict(phases=list(phases)))))
        (folder / 'machine.json').write_text(json.dumps(dict(hardware=dict(cpu=cpu))))
        if relay:
            (folder / 'runs/1/relay.log').write_text(relay)

    def run_tool(self, root, *more):
        out = io.StringIO()
        with contextlib.redirect_stdout(out):
            build_report.main([str(root), *more])
        return out.getvalue().splitlines()

    def test_one_line_a_build_and_a_game_counts_once(self):
        root = Path(self.enterContext(tempfile.TemporaryDirectory()))
        relay = PACE.format(2400, 1, 40.0, '1:600/3,2:6000/40') + PACE.format(1200, 2401, 20.0, '2:12000/80')
        relay += RATE.format(1, 100, 40, 45, 'up') + RATE.format(2, 280, 45, 40, 'down') + 'NATIVE_GATE DESYNC tick=99 a\n'
        self.report(root, 'a', 'aaaa1111', 1, relay)
        self.report(root, 'b', 'aaaa1111', 1, relay)                       # the same game, reported twice
        self.report(root, 'c', 'aaaa1111', 2, '', ['tick=1800 n=1800 sampled=112 sps_x10=400 fps_x10=600 frame=20000/40000 sim=15000/30000'],
                    'Intel(R) Core(TM) i5-13500')
        names = root / 'names.json'
        names.write_text('{"aaaa": "0.1.2"}')
        lines = self.run_tool(root, '--release', str(names), '--runs')
        self.assertEqual(len(lines), 2, lines)
        for part in ('0.1.2', 'games   1', 'steps/s 30.0', 'waited for host  0.5% joiner 15.0%', 'up-down/h  30.0', 'desync 1/1',
                     'frame 20.0 sim 15.0'):
            self.assertIn(part, lines[0])
        self.assertIn('1: Ryzen 5 5600X, 2: i5-13500', lines[1])

    def test_a_step_up_that_held_is_no_flip(self):
        self.assertEqual(build_report.flips([(100, 40, 45), (100+45*21, 45, 40)]), 0)
        self.assertEqual(build_report.flips([(100, 40, 45), (100+45*4, 45, 40), (500, 40, 45), (600, 45, 50)]), 1)

    def test_nothing_to_read_is_said(self):
        with self.assertRaises(SystemExit):
            build_report.main([self.enterContext(tempfile.TemporaryDirectory())])


if __name__ == '__main__':
    unittest.main()
