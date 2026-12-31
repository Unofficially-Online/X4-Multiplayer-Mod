"""The whole X4 log of a report (docs/NETPLAY.md "Problem reports", "The whole log"): report.pack_log (scrubbed, xz,
the gate's rows only past the cap), the queue entry's logs sent in parts after the zip (report.send_entry), the
master putting the parts together (ReportStore.check_log_part/store_log_part, POST /api/v1/reports/<code>/log with
MasterClient.send_log_part against a real master on 127.0.0.1), the relay files kept xz-compressed, and
fetch_reports joining a game-end report's log with the desync report's part it goes on from. Synthetic logs only."""
import hashlib
import importlib.util
import io
import json
import lzma
import os
import sys
import tempfile
import time
import unittest
import zipfile
from pathlib import Path
from unittest import mock

from master_support import PLAYER_IP, RELEASE, MasterCase  # noqa: E402

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / 'src'))
from lockstep.launcher import masterclient, report  # noqa: E402
from lockstep.master import reports  # noqa: E402

spec = importlib.util.spec_from_file_location('fetch_reports', ROOT / 'tools/dev/fetch_reports.py')
fetch_reports = importlib.util.module_from_spec(spec)
spec.loader.exec_module(fetch_reports)

GAME = '0123456789abcdef'


def x4_log(path, rows=3000, noise=False, tail='last line without its end'):
    """An X4 log: plain rows with a user's path and a public address, the gate's rows, a chat row."""
    lines = []
    for n in range(rows):
        if n % 4 == 0:
            lines.append(f'[=ERROR=] [X4LAN] NATIVE_GATE EVENT_RNG tick={n} seed={n * 7919 % 10007}\n')
        elif n == 5:
            lines.append('[=ERROR=] NATIVE_GATE CHAT tick=5 slot=2 name=Mara text=hello%20there\n')
        else:
            extra = os.urandom(24).hex() if noise else 'x' * 20
            lines.append(f'row {n} C:\\Users\\Mara\\Documents\\x 8.8.4.{n % 50} {extra}\n')
    Path(path).parent.mkdir(parents=True, exist_ok=True)
    Path(path).write_bytes((''.join(lines) + tail).encode('utf-8'))
    return Path(path)


def unpacked(path):
    return lzma.decompress(Path(path).read_bytes()).decode('utf-8')


def scrubber():
    return report.Scrubber(user_names=['Mara'])


class Pack(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.root = Path(self.tmp.name)

    def tearDown(self):
        self.tmp.cleanup()

    def test_the_whole_log_scrubbed_and_compressed_up_to_its_last_line(self):
        log = x4_log(self.root / 'e.log')
        info = report.pack_log(log, self.root / 'e.xz', scrubber())
        text = unpacked(self.root / 'e.xz')
        self.assertEqual(info['mode'], 'full')
        self.assertEqual(info['lines'], 3000)
        self.assertEqual(info['end'], log.stat().st_size - len('last line without its end'))   # X4 still writes it
        self.assertEqual((info['start'], info['raw']), (0, info['end']))
        self.assertEqual(info['bytes'], (self.root / 'e.xz').stat().st_size)
        self.assertEqual(info['sha256'], hashlib.sha256((self.root / 'e.xz').read_bytes()).hexdigest())
        self.assertNotIn('Mara', text)
        self.assertNotIn('8.8.4.', text)
        self.assertIn('C:\\Users\\<user>\\Documents', text)
        self.assertIn('ip-1', text)
        self.assertEqual(text.count('EVENT_RNG'), 750)
        self.assertNotIn('hello', text)                     # no chat (names off)
        self.assertLess(info['bytes'], info['raw'] / 5)

    def test_a_part_goes_on_where_the_last_one_ended(self):
        log = x4_log(self.root / 'e.log')
        one = scrubber()
        first = report.pack_log(log, self.root / 'a.xz', one, end=40_000)
        with log.open('ab') as more:
            more.write(b'\nmore rows\n')
        again = report.seeded(scrubber(), report.scrubbed_ips(one))   # the next report goes on with the names given
        second = report.pack_log(log, self.root / 'b.xz', again, start=first['end'])
        report.pack_log(log, self.root / 'w.xz', scrubber())
        self.assertLessEqual(first['end'], 40_000)
        self.assertEqual(second['start'], first['end'])
        self.assertEqual(unpacked(self.root / 'a.xz') + unpacked(self.root / 'b.xz'), unpacked(self.root / 'w.xz'))
        self.assertTrue(unpacked(self.root / 'w.xz').endswith('last line without its end\nmore rows\n'))

    def test_past_the_cap_the_gates_rows_only(self):
        log = x4_log(self.root / 'e.log', rows=20_000, noise=True)
        info = report.pack_log(log, self.root / 'e.xz', scrubber(), cap=200_000, block=16 * 1024)
        text = unpacked(self.root / 'e.xz')
        self.assertEqual(info['mode'], 'rows')
        self.assertEqual(info['lines'], 5000)
        self.assertTrue(all('[X4LAN]' in line for line in text.splitlines()))
        self.assertEqual(text.count('EVENT_RNG'), 5000)
        self.assertEqual(info['end'], log.stat().st_size - len('last line without its end'))
        self.assertFalse((self.root / 'e.xz.rows').exists())
        # a log larger than LOG_RATIO_LOW times the cap is packed both ways in one read: the same rows
        with mock.patch.object(report, 'LOG_RATIO_LOW', 1):
            again = report.pack_log(log, self.root / 'f.xz', scrubber(), cap=200_000, block=16 * 1024)
        self.assertEqual((again['mode'], unpacked(self.root / 'f.xz')), ('rows', text))
        self.assertEqual(sorted(path.name for path in self.root.iterdir()), ['e.log', 'e.xz', 'f.xz'])

    def test_past_the_cap_even_with_the_rows_the_status_rows(self):
        log = x4_log(self.root / 'e.log', rows=40_000, noise=True)
        with log.open('ab') as more:   # gate rows that do not compress well (a lab log with every probe on)
            more.write(b'\n' + b''.join(f'[X4LAN] PROBE {os.urandom(32).hex()}\n'.encode() for _ in range(20_000)))
            more.write(b''.join(f'[X4LAN] NATIVE_GATE EVENT_RNG seed={os.urandom(16).hex()}\n'.encode()
                                for _ in range(20_000)))
        info = report.pack_log(log, self.root / 'e.xz', scrubber(), cap=900_000, block=16 * 1024)
        text = unpacked(self.root / 'e.xz')
        self.assertEqual(info['mode'], 'status')
        self.assertEqual(text.count('EVENT_RNG'), 30_000)                 # every one of them
        self.assertNotIn('PROBE', text)
        self.assertEqual(info['end'], log.stat().st_size)
        # and should even the status rows pass the cap, they stop there (a whole xz all the same)
        info = report.pack_log(log, self.root / 'f.xz', scrubber(), cap=100_000, block=16 * 1024)
        self.assertEqual(info['mode'], 'status-cut')
        self.assertLess(info['end'], log.stat().st_size - 100_000)
        self.assertLess(info['bytes'], 100_000 + 64 * 1024)
        self.assertTrue(all('EVENT_RNG' in line for line in unpacked(self.root / 'f.xz').splitlines()))

    def test_the_logs_a_report_takes(self):
        local = self.root / '.local'
        live = x4_log(self.root / '45852' / 'x4ls-c2.log', rows=10)
        run = local / 'runs' / '20261203-130000-lobby2'
        x4_log(run / 'client2' / 'engine-output.log', rows=10)
        x4_log(run / 'client1' / 'engine-output.log', rows=10)
        sources = report.Sources(local=local, runs=local / 'runs', current=run,
                                 live=(('client2/engine-output.log', live),))
        self.assertEqual(report.report_logs(sources, {'client1': 30}),
                         [('live/client2/engine-output.log', live, 0),
                          ('runs/20261203-130000-lobby2/client1/engine-output.log',
                           run / 'client1' / 'engine-output.log', 30)])
        ended = report.Sources(local=local, runs=local / 'runs')    # no game runs: the newest game folder's
        self.assertEqual([name for name, _path, _start in report.report_logs(ended)],
                         ['runs/20261203-130000-lobby2/client1/engine-output.log',
                          'runs/20261203-130000-lobby2/client2/engine-output.log'])
        self.assertEqual(report.report_logs(ended, {'client1': 10 ** 9, 'client2': 10 ** 9}), [])   # nothing new

    def test_the_log_of_an_x4_started_before_the_games_own_has_a_name_the_server_takes(self):
        """31 Dec 2026: client1-start1, the X4 that a lobby starts and ends before the game's own, was refused by its name
        in every report ('name is a client X4 log'): the server knows clientK and nothing longer."""
        run = self.root / 'runs' / '20261203-130000-lobby2'
        for folder in ('client1', 'client1-start1', 'client12-start10'):
            x4_log(run / folder / 'engine-output.log', rows=10)
        ended = report.Sources(local=self.root, runs=self.root / 'runs')
        logs = {path.parent.name: name for name, path, _start in report.report_logs(ended)}
        self.assertEqual(logs, {'client1': 'runs/20261203-130000-lobby2/client1/engine-output.log',
                                'client1-start1': 'runs/20261203-130000-lobby2-start1/client1/engine-output.log',
                                'client12-start10': 'runs/20261203-130000-lobby2-start10/client12/engine-output.log'})
        for folder, name in logs.items():
            self.assertTrue(reports.LOG_NAME.fullmatch(name + '.xz'), name)          # the server's own word for it
            self.assertEqual(fetch_reports.log_client(name + '.xz'), folder)          # and whose it is when it is read
        self.assertEqual(fetch_reports.log_client('live/client2/engine-output.log.xz'), 'client2')


class Part:
    def __init__(self, code, name, index, count, data, total, sha, info, rate):
        self.__dict__.update(code=code, name=name, index=index, count=count, data=data, total=total, sha=sha,
                             info=info, rate=rate)


class FakeMaster:
    """send_report and send_log_part as the queue uses them."""

    def __init__(self, token='t' * 32, fail_part=None):
        self.token = token
        self.zips = []
        self.parts = []
        self.fail_part = fail_part

    def send_report(self, path, game_id, release, slot, kind, note='', names=False, auto=False, **more):
        self.zips.append((Path(path).read_bytes(), kind, more))
        answer = {'code': f'R-AB{len(self.zips):02d}', 'size': Path(path).stat().st_size, 'others': []}
        if self.token:
            answer['log_token'] = self.token
        return answer

    def send_log_part(self, code, token, name, index, count, path, offset, length, total, sha256, info=None,
                      rate=None):
        if self.fail_part is not None:
            error = self.fail_part(index)
            if error is not None:
                raise error
        with Path(path).open('rb') as handle:
            handle.seek(offset)
            data = handle.read(length)
        assert token == self.token
        self.parts.append(Part(code, name, index, count, data, total, sha256, info, rate))
        return {'code': code, 'name': name, 'index': index}

    def log_bytes(self, name):
        return b''.join(part.data for part in sorted((p for p in self.parts if p.name == name),
                                                      key=lambda p: p.index))


class MasterError(Exception):
    def __init__(self, code, why=''):
        super().__init__(why)
        self.code = code
        self.why = why


class Sending(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.root = Path(self.tmp.name)
        self.local = self.root / '.local'
        self.log = x4_log(self.root / 'x4' / 'client2.log', rows=30_000, noise=True)
        self.lines = []
        patch = mock.patch.object(report, 'LOG_PART_MAX', 64 * 1024)
        patch.start()
        self.addCleanup(patch.stop)
        sleep = mock.patch.object(report, 'LOG_PAUSE_S', 0)
        sleep.start()
        self.addCleanup(sleep.stop)

    def tearDown(self):
        self.tmp.cleanup()

    def queue(self, start=0):
        sources = report.Sources(local=self.local, runs=self.local / 'runs')
        logs = [('live/client2/engine-output.log', self.log, start)]
        return report.queue_report(sources, {'game': GAME, 'release': RELEASE, 'slot': 2, 'kind': 'ended'},
                                   log=self.lines.append, logs=logs)

    def entry(self, path):
        return json.loads(path.with_suffix('.json').read_text(encoding='utf-8'))

    def test_the_zip_then_the_whole_log_in_parts(self):
        path = self.queue()
        master = FakeMaster()
        sent = report.send_queue(self.local, master, log=self.lines.append)
        self.assertEqual([code for code, _entry in sent], ['R-AB01'])
        self.assertEqual(len(master.zips), 1)
        packed = master.log_bytes('live/client2/engine-output.log.xz')
        self.assertGreater(len({part.index for part in master.parts}), 2)        # in parts of LOG_PART_MAX
        self.assertTrue(all(len(part.data) <= 64 * 1024 for part in master.parts))
        first = master.parts[0]
        self.assertEqual((first.code, first.total, first.sha, first.rate),
                         ('R-AB01', len(packed), hashlib.sha256(packed).hexdigest(), report.LOG_RATE))
        self.assertEqual((first.info['mode'], first.info['start']), ('full', 0))
        text = lzma.decompress(packed).decode('utf-8')
        self.assertEqual(text.count('EVENT_RNG'), 7500)
        self.assertNotIn('Mara', text)
        self.assertEqual(report.queued(self.local), [])                         # sent: the zip and its logs gone
        self.assertEqual(list(report.queue_folder(self.local).iterdir()), [])
        self.assertFalse(path.exists())

    def test_one_ip_keeps_its_name_in_the_zip_and_the_log(self):
        x4_log(self.local / 'runs' / '20261203-130000-lobby2' / 'client2' / 'engine-output.log', rows=20)
        self.queue()
        master = FakeMaster()
        report.send_queue(self.local, master, log=self.lines.append)
        with zipfile.ZipFile(io.BytesIO(master.zips[0][0])) as z:
            inside = z.read('runs/20261203-130000-lobby2/client2/engine-output.log').decode()
        text = lzma.decompress(master.log_bytes('live/client2/engine-output.log.xz')).decode()
        def name(text, row):
            return next(line for line in text.splitlines() if line.startswith(f'row {row} ')).split()[3]
        self.assertEqual([name(inside, row) for row in (1, 7, 19)], [name(text, row) for row in (1, 7, 19)])
        self.assertEqual(name(text, 7), 'ip-5')

    def test_a_game_starts_the_rest_waits_and_goes_on_later(self):
        path = self.queue()
        master = FakeMaster()
        allowed = [True]

        def may_send():
            return allowed[0]

        def stop_after_two(index):
            if index == 1:
                allowed[0] = False   # a game starts while the second part goes
            return None
        master.fail_part = stop_after_two
        sent = report.send_queue(self.local, master, log=self.lines.append, may_send=may_send)
        self.assertEqual([code for code, _entry in sent], ['R-AB01'])
        self.assertEqual(sorted(part.index for part in master.parts), [0, 1])
        entry = self.entry(path)
        self.assertEqual((entry['code'], entry['logs'][0]['sent']), ('R-AB01', [0, 1]))
        self.assertTrue(path.exists())
        allowed[0] = True
        master.fail_part = None
        self.assertEqual(report.send_queue(self.local, master, log=self.lines.append), [])   # no zip again
        self.assertEqual(len(master.zips), 1)
        indexes = sorted(part.index for part in master.parts)
        self.assertEqual(indexes, list(range(master.parts[0].count)))
        self.assertEqual(report.queued(self.local), [])

    def test_only_the_zips_now_the_logs_later(self):
        path = self.queue()
        master = FakeMaster()
        report.send_queue(self.local, master, log=self.lines.append, logs=False)
        self.assertEqual((len(master.zips), master.parts), (1, []))
        self.assertTrue(path.exists())
        self.assertNotIn('file', self.entry(path)['logs'][0])          # not even packed yet
        report.send_queue(self.local, master, log=self.lines.append, logs=False)
        self.assertEqual(len(master.zips), 1)
        report.send_queue(self.local, master, log=self.lines.append)
        self.assertTrue(master.parts)
        self.assertEqual(report.queued(self.local), [])

    def test_a_server_down_between_parts_tries_again_later(self):
        path = self.queue()
        master = FakeMaster(fail_part=lambda index: MasterError('unreachable', 'no answer') if index == 2 else None)
        sent = report.send_queue(self.local, master, log=self.lines.append, errors=(OSError, MasterError))
        self.assertEqual([code for code, _entry in sent], ['R-AB01'])
        entry = self.entry(path)
        self.assertEqual((entry['tries'], entry['logs'][0]['sent']), (1, [0, 1]))
        self.assertGreater(entry['next_at'], time.time())
        master.fail_part = None
        report.send_queue(self.local, master, log=self.lines.append, now=entry['next_at'] + 1)
        self.assertEqual(sorted({part.index for part in master.parts}), list(range(master.parts[0].count)))
        self.assertEqual(report.queued(self.local), [])

    def test_a_refused_log_is_left_out_an_old_server_takes_none(self):
        self.queue()
        master = FakeMaster(fail_part=lambda index: MasterError('too_large', 'no'))
        report.send_queue(self.local, master, log=self.lines.append, errors=(OSError, MasterError))
        self.assertEqual((len(master.zips), master.parts), (1, []))
        self.assertEqual(report.queued(self.local), [])
        self.queue()
        old = FakeMaster(token='')                                     # an older master: no log_token
        report.send_queue(self.local, old, log=self.lines.append)
        self.assertEqual((len(old.zips), old.parts), (1, []))
        self.assertEqual(report.queued(self.local), [])
        self.assertTrue(any('takes no whole logs' in line for line in self.lines))

    def test_a_log_written_again_before_it_was_packed_is_left_out(self):
        path = self.queue()
        x4_log(self.log, rows=50_000)                                  # X4 started again: a new log
        master = FakeMaster()
        report.send_queue(self.local, master, log=self.lines.append)
        self.assertEqual((len(master.zips), master.parts), (1, []))
        self.assertFalse(path.exists())
        self.assertTrue(any('written again' in line for line in self.lines))

    def test_the_log_of_a_report_sent_by_hand(self):
        path = report.queue_logs(self.local, 'R-HAND', 't' * 32, {'game': GAME, 'release': RELEASE, 'kind': 'manual'},
                                 [('live/client2/engine-output.log', self.log, 0)], names=True, log=self.lines.append)
        master = FakeMaster()
        outcome = report.send_entry(path, self.entry(path), master, self.lines.append)
        self.assertEqual(outcome, ('done', 'R-HAND'))
        self.assertEqual(master.zips, [])                              # the zip went before
        self.assertEqual({part.code for part in master.parts}, {'R-HAND'})
        text = lzma.decompress(master.log_bytes('live/client2/engine-output.log.xz')).decode()
        self.assertIn('hello', text)                                   # names on: the chat stays
        self.assertNotIn('C:\\Users\\Mara', text)                      # ... the user's folder never
        self.assertEqual(report.queued(self.local), [])
        # automatic reports off: the queue still sends what a player sent by hand, nothing automatic
        self.queue()
        report.queue_logs(self.local, 'R-HND2', 't' * 32, {'kind': 'manual'},
                          [('live/client2/engine-output.log', self.log, 0)], log=self.lines.append)
        later = FakeMaster()
        report.send_queue(self.local, later, log=self.lines.append, only=lambda entry: bool(entry.get('manual')))
        self.assertEqual((later.zips, {part.code for part in later.parts}), ([], {'R-HND2'}))
        self.assertEqual(len(report.queued(self.local)), 1)            # the automatic one waits

    def test_a_desync_part_packs_the_log_at_once(self):
        sources = report.Sources(local=self.local, runs=self.local / 'runs',
                                 live=(('client2/engine-output.log', self.log),))
        logs = report.report_logs(sources)
        path, entry, _info = report.queue_desync(sources, {'game': GAME, 'release': RELEASE, 'slot': 2}, 5000, part=2,
                                                 log=self.lines.append, logs=logs)
        item = entry['logs'][0]
        self.assertEqual((item['name'], item['mode'], item['start']), ('live/client2/engine-output.log.xz', 'full', 0))
        self.assertTrue((path.parent / item['file']).is_file())
        self.assertNotIn('src', item)
        self.assertEqual(self.entry(path)['logs'][0]['end'], item['end'])
        report.drop(path)
        self.assertEqual(list(report.queue_folder(self.local).iterdir()), [])


class Store(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.now = [time.time()]
        self.folder = Path(self.tmp.name) / 'reports'
        self.store = reports.ReportStore(self.folder, 1 << 30, clock=lambda: self.now[0], log=lambda _t: None,
                                         auto_bytes_max=10 ** 7)

    def tearDown(self):
        self.tmp.cleanup()

    def put(self, auto=True):
        data = b'PK\x03\x04' + b'x' * 996
        self.store.reserve(len(data))
        try:
            return self.store.store(io.BytesIO(data), len(data), hashlib.sha256(data).hexdigest(), GAME, RELEASE, 1,
                                    'ended', '', False, auto=auto)
        finally:
            self.store.release(len(data))

    def send(self, code, token, name, packed, size=4000, info=None):
        parts = [packed[at:at + size] for at in range(0, len(packed), size)]
        answers = []
        for index, data in enumerate(parts):
            query = {'name': [name], 'index': [str(index)], 'count': [str(len(parts))], 'bytes': [str(len(packed))],
                     'sha256': [hashlib.sha256(packed).hexdigest()]}
            query.update({key: [str(value)] for key, value in (info or {}).items()})
            part = self.store.check_log_part(code, token, len(data), query)
            answers.append(self.store.store_log_part(part, io.BytesIO(data), len(data),
                                                     hashlib.sha256(data).hexdigest()))
        return answers

    def test_the_parts_become_the_log(self):
        meta = self.put()
        packed = lzma.compress(b'[X4LAN] EVENT_RNG tick=1\n' * 5000 + os.urandom(20_000))
        name = 'live/client2/engine-output.log.xz'
        answers = self.send(meta.code, meta.log_token, name, packed, info={'mode': 'full', 'start': 0, 'end': 99})
        self.assertEqual([answer['complete'] for answer in answers], [False] * (len(answers) - 1) + [True])
        folder = self.folder / meta.date / meta.code
        self.assertEqual((folder / 'logs' / name).read_bytes(), packed)
        self.assertEqual(list((folder / 'logs').rglob('*.part*')), [])
        stored = json.loads((folder / 'meta.json').read_text())
        self.assertEqual(stored['logs'][name]['bytes'], len(packed))
        self.assertEqual((stored['logs'][name]['mode'], stored['logs'][name]['end']), ('full', 99))
        rows = [json.loads(line) for line in (self.folder / 'index.jsonl').read_text().splitlines()]
        self.assertEqual([(row['code'], row['kind']) for row in rows], [(meta.code, 'ended'), (meta.code, 'log')])
        self.assertNotIn('log_token', json.dumps(rows))                    # the key is in meta.json only
        self.assertEqual(self.store.used, 1000 + len(packed))
        self.assertEqual([row['kind'] for row in self.store.recent(GAME)], ['ended'])   # not a report of its own
        again = reports.ReportStore(self.folder, 1 << 30, log=lambda _t: None)    # after a restart (it loads)
        self.assertEqual(again.used, 1000 + len(packed))
        self.assertEqual(again.folder_of(meta.code), folder)

    def test_only_the_sender_and_sane_parts(self):
        meta = self.put()
        good = {'name': ['live/client2/engine-output.log.xz'], 'index': ['0'], 'count': ['1'], 'bytes': ['10'],
                'sha256': ['a' * 64]}

        def refused(code, token=meta.log_token, length=10, **changes):
            with self.assertRaises(reports.ReportError) as caught:
                self.store.check_log_part(code, token, length, {**good, **changes})
            return caught.exception.code
        self.assertEqual(refused(meta.code, token='b' * 32), 'forbidden')
        self.assertEqual(refused(meta.code, token=''), 'forbidden')
        self.assertEqual(refused('R-ZZZZ'), 'not_found')
        self.assertEqual(refused(meta.code, name=['../../etc/passwd']), 'bad_request')
        self.assertEqual(refused(meta.code, name=['live/client2/../x.xz']), 'bad_request')
        self.assertEqual(refused(meta.code, name=['helper.log']), 'bad_request')
        self.assertEqual(refused(meta.code, count=['17']), 'bad_request')
        self.assertEqual(refused(meta.code, index=['1']), 'bad_request')
        self.assertEqual(refused(meta.code, bytes=[str(reports.LOG_MAX + 1)]), 'bad_request')
        self.assertEqual(refused(meta.code, length=reports.LOG_PART_MAX + 1), 'too_large')
        self.assertEqual(self.store.uploading, 0)
        packed = b'not the log'
        part = self.store.check_log_part(meta.code, meta.log_token, len(packed), {**good, 'bytes': [str(len(packed))]})
        with self.assertRaises(reports.ReportError) as caught:              # the parts do not make the log named
            self.store.store_log_part(part, io.BytesIO(packed), len(packed), hashlib.sha256(packed).hexdigest())
        self.assertEqual(caught.exception.code, 'bad_log')
        self.assertEqual(self.store.uploading, 0)

    def test_a_reports_logs_have_a_cap_and_go_with_it(self):
        meta = self.put()
        with mock.patch.object(reports, 'LOGS_MAX', 30_000):
            self.send(meta.code, meta.log_token, 'live/client1/engine-output.log.xz', os.urandom(20_000))
            with self.assertRaises(reports.ReportError) as caught:
                self.send(meta.code, meta.log_token, 'live/client2/engine-output.log.xz', os.urandom(20_000))
        self.assertEqual(caught.exception.code, 'too_large')
        self.now[0] += reports.AUTO_KEEP_S + 1
        self.assertEqual(self.store.prune_auto(), 1)                         # the report and its log
        self.assertEqual(self.store.used, 0)
        self.assertIsNone(self.store.folder_of(meta.code))

    def test_large_relay_files_are_kept_compressed(self):
        source = Path(self.tmp.name) / 'relay'
        source.mkdir()
        barrier = json.dumps({'states': {str(n): {'1': {'digest': n}} for n in range(200_000)}})
        (source / 'native-barrier.json').write_text(barrier)
        (source / 'desync-status.json').write_text('{"tick": 5}')
        self.assertGreater(len(barrier), 4 << 20)
        dest = Path(self.tmp.name) / 'kept'
        with mock.patch.object(reports, 'RELAY_PACK_OVER', 1 << 20):
            reports.ReportStore.copy_relay(source, dest)
        self.assertEqual(sorted(path.name for path in dest.iterdir()), ['desync-status.json', 'native-barrier.json.xz'])
        self.assertEqual(lzma.decompress((dest / 'native-barrier.json.xz').read_bytes()).decode(), barrier)
        fetch_reports.unpack_relay(dest.parent / 'kept' / '..' / 'kept')
        folder = Path(self.tmp.name) / 'R-TEST'
        (folder / 'relay').mkdir(parents=True)
        os.replace(dest / 'native-barrier.json.xz', folder / 'relay' / 'native-barrier.json.xz')
        fetch_reports.unpack_relay(folder)
        self.assertEqual((folder / 'relay' / 'native-barrier.json').read_text(), barrier)


class Api(MasterCase):
    def test_the_client_sends_a_log_in_parts_to_a_real_master(self):
        with tempfile.TemporaryDirectory() as tmp:
            zipped = Path(tmp) / 'r.zip'
            with zipfile.ZipFile(zipped, 'w') as z:
                z.writestr('helper.log', 'a line\n')
            client = masterclient.MasterClient(f'http://127.0.0.1:{self.port}')
            answer = client.send_report(zipped, GAME, RELEASE, 2, 'ended', auto=True)
            self.assertRegex(answer['log_token'], r'^[0-9a-f]{32}$')
            packed = Path(tmp) / 'e.xz'
            packed.write_bytes(lzma.compress(b'[X4LAN] EVENT_RNG tick=1\n' * 1000 + os.urandom(150_000)))
            size, sha = packed.stat().st_size, hashlib.sha256(packed.read_bytes()).hexdigest()
            name = 'runs/20261203-130000-lobby2/client2/engine-output.log.xz'
            step = 64 * 1024
            count = -(-size // step)
            for index in range(count):
                done = client.send_log_part(answer['code'], answer['log_token'], name, index, count, packed,
                                            index * step, min(step, size - index * step), size, sha,
                                            info={'mode': 'full', 'start': 0, 'end': 12345, 'lines': 1000},
                                            rate=1 << 20)
            self.assertTrue(done['complete'])
            folder = next((self.data / 'reports').glob(f'*/{answer["code"]}'))
            self.assertEqual((folder / 'logs' / name).read_bytes(), packed.read_bytes())
            with self.assertRaises(masterclient.MasterError) as refused:
                client.send_log_part(answer['code'], 'f' * 32, name, 0, 1, packed, 0, 100, 100, sha)
            self.assertEqual(refused.exception.code, 'forbidden')
            with self.assertRaises(masterclient.MasterError) as refused:
                client.send_log_part('R-ZZZZ', answer['log_token'], name, 0, 1, packed, 0, 100, 100, sha)
            self.assertEqual(refused.exception.code, 'not_found')
        bad = self.call('POST', f'/api/v1/reports/{answer["code"]}/log?name=x', ip=PLAYER_IP,
                        headers={'X-X4MP-Sha256': 'a' * 64, 'X-X4MP-Log-Token': answer['log_token']}, raw=b'abc')
        self.assertError(bad, 400, 'bad_request')

    def test_the_parts_have_a_rate_limit_of_their_own(self):
        answer = self.call('POST', f'/api/v1/reports?release={RELEASE}', ip=PLAYER_IP,
                           headers={'X-X4MP-Sha256': hashlib.sha256(a_zip()).hexdigest()}, raw=a_zip()).json
        code, token = answer['code'], answer['log_token']
        statuses = []
        for _ in range(40):
            got = self.call('POST', f'/api/v1/reports/{code}/log?name=x', ip=PLAYER_IP,
                            headers={'X-X4MP-Sha256': 'a' * 64, 'X-X4MP-Log-Token': token}, raw=b'abc')
            statuses.append(got.status)
        self.assertIn(429, statuses)
        self.assertEqual(statuses[0], 400)
        again = self.call('POST', f'/api/v1/reports?release={RELEASE}', ip=PLAYER_IP,
                          headers={'X-X4MP-Sha256': hashlib.sha256(a_zip()).hexdigest()}, raw=a_zip())
        self.assertEqual(again.status, 200)                                  # reports are limited apart


def a_zip():
    buffer = io.BytesIO()
    with zipfile.ZipFile(buffer, 'w') as z:
        z.writestr('helper.log', 'line\n')
    return buffer.getvalue()


class Fetch(unittest.TestCase):
    """fetch_reports: the whole logs unpacked, a game-end report's log joined with the desync report's part 2."""

    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.root = Path(self.tmp.name)

    def tearDown(self):
        self.tmp.cleanup()

    def folder(self, code, name, text, start, follows=()):
        folder = self.root / code
        packed = lzma.compress(text.encode())
        (folder / 'logs' / name).parent.mkdir(parents=True, exist_ok=True)
        (folder / 'logs' / name).write_bytes(packed)
        meta = {'code': code, 'logs': {name: {'bytes': len(packed), 'mode': 'full', 'start': start,
                                              'end': start + len(text.encode()), 'raw': len(text.encode()),
                                              'lines': text.count('\n'), 'complete': True}}}
        (folder / 'meta.json').write_text(json.dumps(meta))
        (folder / 'files').mkdir()
        (folder / 'files' / 'report.json').write_text(json.dumps({'follows': list(follows)}))
        return folder

    def test_the_game_end_log_is_joined_with_the_part_before_it(self):
        head, tail = 'boot\n[X4LAN] EVENT_RNG tick=1\n' * 50, '[X4LAN] EVENT_RNG tick=30600\nend\n'
        self.folder('R-AAAA', 'live/client2/engine-output.log.xz', head, 0)
        self.folder('R-BBBB', 'live/client1/engine-output.log.xz', 'other\n', 0)
        end = self.folder('R-CCCC', 'runs/20261203-130000-lobby2/client2/engine-output.log.xz', tail,
                          len(head.encode()), follows=['R-AAAA', 'R-BBBB'])
        asked = []

        def fetch(code):
            asked.append(code)
            return self.root / code
        logs = fetch_reports.join_logs(end, fetch, out=lambda _t: None)
        info = logs['runs/20261203-130000-lobby2/client2/engine-output.log.xz']
        self.assertEqual(info['path'].read_text(), head + tail)
        self.assertEqual((info['joined'], info['start']), (['R-AAAA'], 0))
        self.assertEqual(asked, ['R-BBBB', 'R-AAAA'])
        lines = []
        fetch_reports.logs_summary(end, lines.append)
        self.assertIn('joined with R-AAAA (from byte 0)', lines[0])
        fetch_reports.join_logs(end, fetch, out=lambda _t: None)                 # once only
        self.assertEqual(info['path'].read_text(), head + tail)

    def test_a_missing_earlier_part_is_said(self):
        end = self.folder('R-CCCC', 'runs/x/client2/engine-output.log.xz', 'tail\n', 500, follows=['R-AAAA'])
        lines = []
        fetch_reports.join_logs(end, lambda code: None, out=lines.append)
        self.assertIn('starts at byte 500', lines[0])
        (end / 'logs' / 'live' / 'client1').mkdir(parents=True)
        (end / 'logs' / 'live' / 'client1' / 'engine-output.log.xz.part0').write_bytes(b'x')
        shown = []
        fetch_reports.logs_summary(end, shown.append)
        self.assertIn('only 1 part(s) arrived', shown[-1])

    def test_the_index_rows_of_logs_are_no_reports(self):
        rows = [{'code': 'R-AAAA', 'kind': 'desync', 'size': 100}, {'code': 'R-AAAA', 'kind': 'log', 'size': 3 << 20}]
        found, logs = fetch_reports.split_logs(rows)
        self.assertEqual(found, rows[:1])
        self.assertIn('+ whole log 3 MiB', fetch_reports.row_line(found[0], logs['R-AAAA']))


if __name__ == '__main__':
    unittest.main()
