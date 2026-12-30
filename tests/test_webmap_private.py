"""The browser map's rows in X4's log (each shown player's name, ship and place, every 60 steps) stay on this PC: no report,
no whole log, no record for the host and no error list has them, whatever the player agreed to and with or without a map."""
import os
from pathlib import Path
import sys
import tempfile
import time
from types import SimpleNamespace
import unittest
from unittest.mock import patch
import zipfile

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / 'src'))
sys.path.insert(0, str(Path(__file__).resolve().parent))
from lockstep.launcher import profile, report, session  # noqa: E402
from test_report_logs import scrubber, unpacked, x4_log  # noqa: E402

ROW = ('[=ERROR=] 47.59 [X4LAN] WEBMAP_PAYLOAD {"source_slot":1,"mode":"factions","tick":%d,"players":[{"slot":1,"name":"Mara",'
       '"sector":"Grand Exchange I","ship_name":"Secret Nest","ship_code":"QXR-412","x":12034.5,"z":-884.0}]}\n')
TELLTALES = ('WEBMAP', 'Secret Nest', 'QXR-412', 'Grand Exchange', '12034.5')


def with_map_rows(path, rows=3000):
    """x4_log with a map row behind every tenth line, one as its first and one as its last line."""
    lines = x4_log(path, rows).read_text('utf-8').splitlines(keepends=True)[:-1]
    out = [ROW % 1]
    for n, line in enumerate(lines):
        out.append(line)
        if n % 10 == 0:
            out.append(ROW % (n + 60))
    out.append(ROW % 99999)
    Path(path).write_bytes(''.join(out).encode('utf-8'))
    return Path(path), ''.join(lines)


class MapRows(unittest.TestCase):
    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.root = Path(folder.name)

    def clean(self, text):
        for word in TELLTALES:
            self.assertNotIn(word, text)

    def test_the_whole_log_is_the_log_without_them(self):
        log, plain = with_map_rows(self.root / 'x4ls-c1.log')
        for block in (4096, 1 << 20):
            info = report.pack_log(log, self.root / 'e.xz', scrubber(), block=block, pause=0)
            text = unpacked(self.root / 'e.xz')
            self.assertEqual(info['mode'], 'full')
            self.clean(text)
            self.assertEqual(text, scrubber().apply(plain))

    def test_a_player_who_lets_the_names_stand_still_sends_none_of_them(self):
        log, _ = with_map_rows(self.root / 'x4ls-c1.log', 200)
        for given in (dict(names=True), dict(keep_usernames=True), dict(names=True, keep_usernames=True), {}):
            cleaner = report.Scrubber(user_names=['Somebody'], **given)
            text = cleaner.apply(log.read_text('utf-8'))
            self.clean(text)
            self.assertIn('EVENT_RNG tick=196', text)
            self.assertEqual(cleaner.counts['map'], 22)

    def test_the_rows_around_a_desync_are_without_them(self):
        log, _ = with_map_rows(self.root / 'x4ls-c1.log')
        bundle = report.Bundle(self.root / 'r.zip', scrubber())
        bundle.add_window('x4ls-c1.log', log, 1500, budget=64 * 1024)
        bundle.add_file('whole.log', log)
        bundle.writer.close()
        self.assertGreater(bundle.scrubber.counts['map'], 5)
        with zipfile.ZipFile(self.root / 'r.zip') as packed:
            self.assertEqual(sorted(packed.namelist()), ['whole.log', 'x4ls-c1.log'])
            for name in packed.namelist():
                text = packed.read(name).decode('utf-8')
                self.assertIn('EVENT_RNG tick=', text)
                self.clean(text)

    def test_without_a_map_they_are_no_errors_whatever_a_ship_is_called(self):
        row = ROW.replace('Secret Nest', 'Secret Nest NATIVE_GATE REFUSED')
        docs = self.root / 'docs'
        log = docs / str(profile.PROFILES[0]) / 'x4ls-c1.log'
        log.parent.mkdir(parents=True)
        log.touch()
        proc = SimpleNamespace(pid=11, returncode=None, poll=lambda: proc.returncode)
        o = session.Options(clients=1, overlay=self.root, tick_hz=30, snapshot=self.root / 'none.xml.gz', play=True, focus=True,
                            alive_to=('127.0.0.1', 12345, '0' * 32, {1: 1}))
        steps = []

        def step(_):
            steps.append(1)
            if len(steps) == 1:
                log.write_text(row % 60 + '[=ERROR=] 48.00 [X4LAN] NATIVE_GATE ERROR a real one\n' + row % 120)
            if len(steps) == 4:
                proc.returncode = 0

        clock = SimpleNamespace(sleep=step, monotonic=time.monotonic, time=time.time, strftime=time.strftime)
        said = []
        with (patch.dict(os.environ, {'X4LS_WEBMAP': ''}), patch.object(profile, 'documents', lambda: docs),
              patch.object(session, 'time', clock), patch.object(session, 'alive_for', return_value=None)):
            session.monitor_play(o, self.root, None, [(1, profile.PROFILES[0], proc)], said.append)
        errors = (self.root / 'errors.log').read_text('utf-8')
        self.assertIn('a real one', errors)
        self.clean(errors + '\n'.join(map(str, said)))


if __name__ == '__main__':
    unittest.main()
