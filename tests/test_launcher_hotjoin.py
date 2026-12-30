"""x4ls hot join, offline: the join file service, the host's offer of a join's files, the joiner's NGJOIN poll, the play
recipe and the relay's join arguments (src/lockstep/launcher/joinfiles.py, hotjoin.py; tools/build_play_overlay.py)."""
import hashlib
import json
from pathlib import Path
import socket
import struct
import sys
import tempfile
import threading
import time
import types
import unittest
from unittest import mock

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / 'src'))
sys.path.insert(0, str(ROOT / 'tools'))
sys.path.insert(0, str(ROOT / 'tools/dev'))
from lockstep.launcher import hotjoin, joinfiles, profile, session  # noqa: E402
import build_play_overlay  # noqa: E402
import native_gate_join as join  # noqa: E402

TOKEN = '0123456789abcdef0123456789abcdef'


def bits(value):
    return struct.unpack('<I', struct.pack('<f', value))[0]


def package_for(save_bytes, tick=600, clients=3):
    """A version 1 package (the golden's shapes) naming a save of these bytes."""
    gate = {name: 0 for name in join.GATE_FIELDS}
    gate.update(tick=tick, game=bits(27.0), real=bits(120.0), wire_version=3, clients=clients, lookahead=2, tick_hz=30, slot=1,
                md_seq=4242, rid_next=0x7f0001, created_generation=5, created_live=1, identities=2, ctx_count=2, wake_count=1,
                vec_index=1, vec0=1, vec1=0, md_count=2, md_void=1, md_release=0, md_queued=0, unsupported=0, digest='c' * 64,
                save_us=1500000, capture_us=2500, ambiguous=0, flags=0, fixture='111111121111')
    sections = {
        join.SEC_IDS: [(0x1001, 0x2001, 0, 0), (0x1002, (1 << 63) | 0x55, 1, 0)],
        join.SEC_CTX: [(0x2001, 0xaaaa, 0, 3), ((1 << 63) | 0x55, 0xbbbb, 1, 1)],
        join.SEC_WAKE: [(0x2001, 0xaaaa, bits(27.5), 0, 3, 2, 0)],
        join.SEC_WAKEVEC: [((1 << 63) | 0x55, 0xbbbb, 1, 1, 0, 0, 4, 0)],
        join.SEC_MDHEAP: [(0xcccc, 0, bits(28.0), bits(20.0), 17, 2, 0, 2), (0xdddd, 0x1234, bits(27.75), bits(-1.0), 18, 1, 0, 1)],
        join.SEC_MODULES: ['ai_wait_rng=superseded', 'world_identities=serialized'],
        join.SEC_LUA: ['identity=1|ready|00112233'],
    }
    return join.write_package(gate, sections, save_sha=hashlib.sha256(save_bytes).digest(), save_bytes=len(save_bytes), version=1)


class FileServiceTests(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.dir = Path(self.tmp.name)
        self.data = bytes(range(256)) * 9000   # 2.3 MB: more than one chunk
        (self.dir / 'j600.x4join').write_bytes(self.data)
        self.sha = hashlib.sha256(self.data).hexdigest()
        self.service = joinfiles.FileService(TOKEN, '127.0.0.1', 0, slots=(3,)).start()
        self.service.offer('j600.x4join', self.dir / 'j600.x4join', self.sha)

    def tearDown(self):
        self.service.close()
        self.tmp.cleanup()

    def ask(self, line):
        with socket.create_connection(('127.0.0.1', self.service.port), timeout=5) as conn:
            conn.sendall(line)
            out = b''
            while True:
                data = conn.recv(65536)
                if not data:
                    return out
                out += data

    def test_fetch_verifies_and_resumes(self):
        dest = self.dir / 'got' / 'j600.x4join'
        self.assertEqual(joinfiles.fetch('127.0.0.1', self.service.port, TOKEN, 3, 'j600.x4join', dest, expect_sha=self.sha), self.sha)
        self.assertEqual(dest.read_bytes(), self.data)
        # A partial download resumes from its length: only the rest crosses the link.
        part = self.dir / 'again' / 'j600.x4join.part'
        part.parent.mkdir()
        part.write_bytes(self.data[:1000000])
        joinfiles.fetch('127.0.0.1', self.service.port, TOKEN, 3, 'j600.x4join', part.parent / 'j600.x4join', expect_sha=self.sha)
        self.assertEqual((part.parent / 'j600.x4join').read_bytes(), self.data)
        self.assertFalse(part.exists())
        self.assertEqual(self.service.served[-1][2:], (1000000, len(self.data)))
        # A corrupt partial file is dropped and fetched again whole.
        part.write_bytes(b'x' * 1000)
        joinfiles.fetch('127.0.0.1', self.service.port, TOKEN, 3, 'j600.x4join', part.parent / 'j600.x4join', expect_sha=self.sha)
        self.assertEqual((part.parent / 'j600.x4join').read_bytes(), self.data)
        # A partial file longer than the offered one (left from another file of this name): the host refuses its
        # offset before it names the size; the joiner drops it and fetches the file from byte 0.
        part.write_bytes(b'x' * (len(self.data) + 10))
        with mock.patch.object(joinfiles.time, 'sleep'):
            joinfiles.fetch('127.0.0.1', self.service.port, TOKEN, 3, 'j600.x4join', part.parent / 'j600.x4join', expect_sha=self.sha)
        self.assertEqual((part.parent / 'j600.x4join').read_bytes(), self.data)
        self.assertFalse(part.exists())
        self.assertEqual(self.service.served[-1][2:], (0, len(self.data)))

    def test_refusals(self):
        with self.assertRaisesRegex(joinfiles.FetchError, r'refused by the host \(mac\)'):
            joinfiles.fetch('127.0.0.1', self.service.port, 'f' * 32, 3, 'j600.x4join', self.dir / 'a', retries=0)
        with self.assertRaisesRegex(joinfiles.FetchError, 'not offered by the host'):
            joinfiles.fetch('127.0.0.1', self.service.port, TOKEN, 3, 'j601.x4join', self.dir / 'b', retries=0, offer_wait_s=0)
        with self.assertRaisesRegex(joinfiles.FetchError, r'\(slot\)'):
            joinfiles.fetch('127.0.0.1', self.service.port, TOKEN, 2, 'j600.x4join', self.dir / 'c', retries=0)
        with self.assertRaisesRegex(joinfiles.FetchError, 'not the announced'):
            joinfiles.fetch('127.0.0.1', self.service.port, TOKEN, 3, 'j600.x4join', self.dir / 'd', expect_sha='0' * 64, retries=0)
        with self.assertRaisesRegex(joinfiles.FetchError, 'not a join file name'):
            joinfiles.fetch('127.0.0.1', self.service.port, TOKEN, 3, '../x.x4join', self.dir / 'e', retries=0)
        line = joinfiles.request_line(TOKEN, 3, 'j600.x4join', 0, nonce='00000000000000aa')
        self.assertTrue(self.ask(line).startswith(b'OK|'))
        self.assertEqual(self.ask(line), b'NO|nonce\n')            # the same request again
        self.assertEqual(self.ask(joinfiles.request_line(TOKEN, 3, 'j600.x4join', len(self.data) + 1)), b'NO|offset\n')
        self.assertEqual(self.ask(b'GET / HTTP/1.0\r\n\r\n'), b'NO|request\n')
        self.assertEqual(self.ask(b'X' * 600), b'NO|request\n')
        with self.assertRaisesRegex(ValueError, 'not a join file name'):
            self.service.offer('notes.json', self.dir / 'j600.x4join')   # session.json is the session record
        with self.assertRaisesRegex(ValueError, 'not the announced'):
            self.service.offer('j600.x4join', self.dir / 'j600.x4join', '1' * 64)

    def test_waits_for_the_offer(self):
        """The relay says saved before the host offers the files (hj1): 'name' is retried until the offer, within the wait."""
        data = b'late' * 1000
        (self.dir / 'j700.x4join').write_bytes(data)
        timer = threading.Timer(1.5, self.service.offer, ('j700.x4join', self.dir / 'j700.x4join'))
        timer.start()
        try:
            got = joinfiles.fetch('127.0.0.1', self.service.port, TOKEN, 3, 'j700.x4join', self.dir / 'late' / 'j700.x4join',
                                  retries=0, offer_wait_s=20)
        finally:
            timer.cancel()
        self.assertEqual(got, hashlib.sha256(data).hexdigest())
        start = time.monotonic()
        with self.assertRaisesRegex(joinfiles.FetchError, 'not offered by the host within 1 s'):
            joinfiles.fetch('127.0.0.1', self.service.port, TOKEN, 3, 'j702.x4join', self.dir / 'never', retries=0, offer_wait_s=1)
        self.assertLess(time.monotonic() - start, 10)

    def test_a_join_that_failed_its_check_is_told_at_once(self):
        """24 Dec: the server refused the saver's package (attk_shape) and wrote it into its log; the joiner's X4 stood in
        its start menu for five minutes, waiting for an offer that never came."""
        port, long_wait = self.service.port, {'offer_wait_s': 60}
        for tick, wait in ((601, lambda dest: joinfiles.fetch_package('127.0.0.1', port, TOKEN, 3, 'j601.x4join', dest, self.sha, **long_wait)),
                           (602, lambda dest: joinfiles.fetch('127.0.0.1', port, TOKEN, 3, 'j602.xml.gz', dest, **long_wait))):
            timer = threading.Timer(0.7, self.service.refuse_join, (tick, 'attk_shape'))
            timer.start()
            start = time.monotonic()
            with self.assertRaisesRegex(joinfiles.JoinRefused, r'did not pass the check \(attk_shape\)'):
                wait(self.dir / 'waits' / ('j601.x4join' if tick == 601 else 'j602.xml.gz'))
            self.assertLess(time.monotonic() - start, 10)
        # the bytes on the line: a joiner of 0.29.0.3 takes every NO but offset, name and busy for the end
        self.assertEqual(self.ask(joinfiles.request_line(TOKEN, 3, 'j601.x4join.gz')), b'NO|refused|attk_shape\n')
        self.assertTrue(joinfiles.offered('127.0.0.1', port, TOKEN, 3, 'j600.x4join'))   # another join's files stay offered

    def test_a_download_under_way_ends_when_the_join_is_refused(self):
        """The compressed package is offered before the check is done: the joiner may be loading it when it fails."""
        big = self.dir / 'j603.x4join.gz'
        with open(big, 'wb') as f:
            f.truncate(64 << 20)
        self.service.offer(big.name, big)
        start = time.monotonic()
        with self.assertRaises(joinfiles.JoinRefused) as told:
            joinfiles.fetch('127.0.0.1', self.service.port, TOKEN, 3, big.name, self.dir / 'big' / big.name,
                            progress=lambda *_: self.service.refuse_join(603, 'bullet_shape'))
        self.assertEqual(told.exception.why, 'bullet_shape')
        self.assertLess(time.monotonic() - start, 10)
        self.assertFalse((self.dir / 'big' / big.name).exists())
        self.service.offer(big.name, big)   # offered after all: served again
        self.assertTrue(joinfiles.offered('127.0.0.1', self.service.port, TOKEN, 3, big.name))

    def test_the_word_a_refused_joiner_is_told(self):
        for error, word in ((join.JoinError('attk_shape'), 'attk_shape'), (join.JoinError('D:/some/player 1'), 'not_read'),
                            (ValueError('the package is 1234.., the relay announced 5678..'), 'other_file'),
                            (FileNotFoundError(2, 'no', 'C:/some/player'), 'no_file'), (PermissionError(13, 'no'), 'not_read'),
                            (struct.error('unpack requires 8 bytes'), 'not_read')):
            self.assertEqual(joinfiles.refusal_word(error), word)
        self.service.refuse_join(604, 'a|b\nc')   # never breaks the line
        self.assertEqual(self.ask(joinfiles.request_line(TOKEN, 3, 'j604.xml.gz')), b'NO|refused|not_read\n')

    def test_the_session_record_gives_a_joiner_the_hosts_window(self):
        # friendsaves, 5 Dec 2026: a hot join without the host's --window failed at the admission (session_shape). The host
        # offers its session record; a joiner without --window takes the window from it, a different one is refused before
        # X4 starts, and a host without the record (an older launcher) leaves the window as given.
        self.assertIsNone(joinfiles.fetch_session('127.0.0.1', self.service.port, TOKEN, 3, self.dir))   # not offered
        self.assertIsNone(hotjoin.session_window('127.0.0.1', self.service.port, TOKEN, 3, None, self.dir))
        self.assertEqual(hotjoin.session_window('127.0.0.1', self.service.port, TOKEN, 3, 4, self.dir), 4)
        record = joinfiles.write_session(self.dir / 'join-session.json', 6, 2, 30)
        self.service.offer(joinfiles.SESSION_NAME, record)
        self.assertEqual(joinfiles.fetch_session('127.0.0.1', self.service.port, TOKEN, 3, self.dir / 'f'),
                         {'window': 6, 'clients': 2, 'tick_hz': 30})
        said = []
        self.assertEqual(hotjoin.session_window('127.0.0.1', self.service.port, TOKEN, 3, None, self.dir, said.append), 6)
        self.assertIn('measured window of 6', said[0])
        self.assertEqual(hotjoin.session_window('127.0.0.1', self.service.port, TOKEN, 3, 6, self.dir), 6)
        with self.assertRaisesRegex(SystemExit, "--window 4 is not the host's window 6"):
            hotjoin.session_window('127.0.0.1', self.service.port, TOKEN, 3, 4, self.dir)
        # a host without the record (an older launcher): a fresh service with only the package
        other = joinfiles.FileService(TOKEN, '127.0.0.1', 0, slots=(3,)).start()
        try:
            self.assertEqual(hotjoin.session_window('127.0.0.1', other.port, TOKEN, 3, None, self.dir), None)
        finally:
            other.close()

    def test_address_filter(self):
        other = joinfiles.FileService(TOKEN, '127.0.0.1', 0)
        other.allow = frozenset({'192.0.2.1'})   # loopback removed: the test client is not allowed
        other.start()
        try:
            with self.assertRaisesRegex(joinfiles.FetchError, r'\(address\)'):
                joinfiles.fetch('127.0.0.1', other.port, TOKEN, 3, 'j600.x4join', self.dir / 'f', retries=0)
        finally:
            other.close()


class CompressedPackageTests(unittest.TestCase):
    def test_a_host_without_the_compressed_copy_is_served_raw(self):
        with tempfile.TemporaryDirectory() as tmp:
            raw = Path(tmp) / 'j600.x4join'
            raw.write_bytes(bytes(100000) + b'package')
            sha = hashlib.sha256(raw.read_bytes()).hexdigest()
            service = joinfiles.FileService(TOKEN, '127.0.0.1', 0, slots=(3,)).start()
            try:
                self.assertFalse(joinfiles.offered('127.0.0.1', service.port, TOKEN, 3, 'j600.x4join'))
                service.offer(raw.name, raw, sha)
                self.assertTrue(joinfiles.offered('127.0.0.1', service.port, TOKEN, 3, 'j600.x4join'))
                self.assertFalse(joinfiles.offered('127.0.0.1', service.port, TOKEN, 3, 'j600.x4join.gz'))
                how = joinfiles.fetch_package('127.0.0.1', service.port, TOKEN, 3, 'j600.x4join', Path(tmp) / 'got/j600.x4join', sha)
                self.assertEqual(how, 'raw')
                self.assertEqual((Path(tmp) / 'got/j600.x4join').read_bytes(), raw.read_bytes())
                # With the compressed copy offered: that one, unpacked to the same bytes; a wrong announcement is refused.
                packed = joinfiles.gzip_file(raw, raw.with_name('j600.x4join.gz'))
                self.assertLess(packed.stat().st_size, 2000)
                service.offer(packed.name, packed)
                how = joinfiles.fetch_package('127.0.0.1', service.port, TOKEN, 3, 'j600.x4join', Path(tmp) / 'gz/j600.x4join', sha)
                self.assertEqual(how, 'gz')
                self.assertEqual((Path(tmp) / 'gz/j600.x4join').read_bytes(), raw.read_bytes())
                with self.assertRaisesRegex(joinfiles.FetchError, 'does not match the announced'):
                    joinfiles.fetch_package('127.0.0.1', service.port, TOKEN, 3, 'j600.x4join', Path(tmp) / 'bad/j600.x4join', 'f' * 64)
                self.assertFalse((Path(tmp) / 'bad/j600.x4join').exists())
            finally:
                service.close()


class EarlyJoinTests(unittest.TestCase):
    """hotjoin.EarlyJoin's parts: the start menu seen in the client log, and the files staged for the waiting probe."""
    class Proc:
        def __init__(self, code=None):
            self.pid, self.returncode = 1234, code

        def poll(self):
            return self.returncode

    def early(self, tmp, menu_wait=2):
        o = hotjoin.HotJoinOptions(relay='127.0.0.1:47000', token=TOKEN, slot=2, overlay=Path(tmp) / 'ov', menu_wait=menu_wait)
        return hotjoin.EarlyJoin(o, 2, {'players': 2, 'join_mode': 'report'}, Path(tmp) / 'ov', Path(tmp) / 'run')

    def test_the_start_menu_is_seen_in_the_client_log(self):
        with tempfile.TemporaryDirectory() as tmp, mock.patch.object(profile, 'profile_dir', lambda p, root=None: Path(tmp) / str(p)):
            log = Path(tmp) / '45856' / 'x4ls-c2.log'
            log.parent.mkdir()
            e = self.early(tmp)
            def later():
                time.sleep(0.3)
                log.write_bytes(b'[General] boot\n[=ERROR=] 4.47 [X4LAN] NATIVE_GATE JOIN_EARLY_WAIT ready=./x\n')
            threading.Thread(target=later).start()
            self.assertLess(e.wait_menu(45856, self.Proc()), 2)
            with self.assertRaisesRegex(SystemExit, 'exited'):
                e.wait_menu(45856, self.Proc(1))
            log.write_bytes(b'[=ERROR=] NATIVE_GATE ERROR [string "native_gate_probe.lua"]:12: refused\n')
            with self.assertRaisesRegex(SystemExit, 'refused'):
                e.wait_menu(45856, self.Proc())
            log.write_bytes(b'nothing yet\n')
            with self.assertRaisesRegex(SystemExit, 'start menu within'):
                e.wait_menu(45856, self.Proc())

    def test_the_files_and_the_ready_file_for_the_probe(self):
        with tempfile.TemporaryDirectory() as tmp, mock.patch.object(profile, 'profile_dir', lambda p, root=None: Path(tmp) / str(p)):
            (Path(tmp) / '45856' / 'save').mkdir(parents=True)
            view = Path(tmp) / 'view'
            (view / 'extensions/x4_lan_lab/native').mkdir(parents=True)
            save, package = Path(tmp) / 'j600.xml.gz', Path(tmp) / 'j600.x4join'
            save.write_bytes(b'save'), package.write_bytes(b'package')
            early = self.early(tmp)
            early.stage(view, 45856, save, package, 'a' * 64, 'b' * 64)
            self.assertEqual(early.map_snapshot, save)
            self.assertEqual((Path(tmp) / '45856/save/save_009.xml.gz').read_bytes(), b'save')
            native = view / 'extensions/x4_lan_lab/native'
            self.assertEqual((native / 'join.x4join').read_bytes(), b'package')
            self.assertEqual((native / hotjoin.READY).read_text(), f"return {{save = '{'a' * 64}', package = '{'b' * 64}'}}\n")
            self.assertEqual(sorted(p.name for p in native.iterdir()), [hotjoin.READY, 'join.x4join'])   # no .part left
            # the overlay builder and the launcher name the same file
            sys.path.insert(0, str(Path(__file__).resolve().parents[1] / 'tools/dev'))
            import build_native_gate_overlay
            self.assertEqual(build_native_gate_overlay.JOIN_READY, hotjoin.READY)

    def test_the_ready_file_says_used_once_the_joined_game_plays(self):
        """A dropped-in player who leaves by X4's own exit has the left game's interface at the start menu: with the file as it
        was the probe took it for a new join and loaded that game again (24 Dec, read after ssg2's case of a normal round)."""
        with tempfile.TemporaryDirectory() as tmp:
            native = Path(tmp) / 'native'
            native.mkdir()
            e, heard = self.early(tmp), []
            hook = e.played(lambda client, line: heard.append((client, line)))
            second = "[Savegame] Loading saved game 'x', second pass"
            step = '[X4LAN] NATIVE_GATE DIGEST_PARTS tick=601 sample=00'
            hook(2, second), hook(2, step)   # nothing staged yet: another game's rows
            self.assertEqual(list(native.iterdir()), [])
            e.write_ready(native, 'a' * 64, 'b' * 64)
            e.staged = native, 'a' * 64, 'b' * 64
            plain = (native / hotjoin.READY).read_text()
            for line in (step, "[Savegame] Loading saved game 'x', first pass", second,
                         '[X4LAN] NATIVE_GATE BOOT tick=0 phase=2'):
                hook(2, line)
                self.assertEqual((native / hotjoin.READY).read_text(), plain, line)
            hook(2, step)
            self.assertEqual((native / hotjoin.READY).read_text(),
                             f"return {{save = '{'a' * 64}', package = '{'b' * 64}', used = true}}\n")
            self.assertEqual([p.name for p in native.iterdir()], [hotjoin.READY])
            (native / hotjoin.READY).write_text(plain)      # once: a later join's file is not its business
            hook(2, step)
            self.assertEqual((native / hotjoin.READY).read_text(), plain)
            self.assertEqual((len(heard), heard[0]), (8, (2, second)))   # the caller's own hook hears every line
            e.played()(2, step)                              # no hook of the caller's

    def test_a_second_join_of_the_same_x4_does_not_find_the_first_joins_file(self):
        """The probe looks for the ready file from its first frame, long before this join's files are there: the last join's
        file made it load the old save with the new session's token."""
        with tempfile.TemporaryDirectory() as tmp:
            view = Path(tmp) / 'view'
            ready = view / 'extensions/x4_lan_lab/native' / hotjoin.READY
            ready.parent.mkdir(parents=True)
            seen, lines = [], []

            def join(options, log):
                seen.append((ready.exists(), options.early.log_name, options.running))
                options.client_hook(1, 'a line')
                return {'outcome': 'played'}
            recipe = {'players': 2, 'session': {'seed': '7'}}
            for running in (types.SimpleNamespace(view=view, lane=1), None):
                ready.write_text('the last join')
                o = hotjoin.HotJoinOptions(relay='127.0.0.1:47000', token=TOKEN, slot=2, overlay=Path(tmp) / 'ov',
                                           runs=Path(tmp) / 'runs', running=running,
                                           client_hook=lambda client, line: lines.append((client, line)))
                with mock.patch.object(hotjoin, 'build_joiner_overlay', lambda *args: (Path(tmp) / 'ov', recipe)), \
                        mock.patch.object(session, 'join', join):
                    hotjoin.early_join(o, 2, recipe, lambda _line: None)
            self.assertEqual([(there, name) for there, name, _ in seen], [(False, 'x4ls-c1.log'), (True, 'x4ls-c2.log')])
            self.assertEqual(lines, [(1, 'a line')] * 2)


class PortTests(unittest.TestCase):
    def ports(self, refused, sample=None):
        """free_udp_port for an open session on a PC whose TCP refuses the numbers `refused` says; the numbers asked."""
        real, asked = socket.socket, []

        class Fake(real):
            def bind(self, address):
                asked.append((self.type, address[1]))
                if self.type == socket.SOCK_STREAM and refused(address[1]):
                    raise PermissionError(10013, 'reserved')
                super().bind(address)
        with mock.patch.object(session.socket, 'socket', Fake), \
                mock.patch.object(session.random, 'sample', sample or session.random.sample):
            return session.free_udp_port('127.0.0.1'), asked

    def test_the_relays_port_is_free_for_the_join_files_too(self):
        """Windows reserves blocks of TCP ports (24 Dec: 400 in a row, and Windows hands out UDP ports in a row too): the
        numbers are drawn from a range below its own, and one that TCP refuses is not taken."""
        port, asked = self.ports(lambda port: port >= 45000 or port % 2)   # Windows' own numbers refused, and every second one
        self.assertIn(port, session.OPEN_PORTS)
        self.assertEqual(port % 2, 0)
        self.assertNotIn(0, [number for _, number in asked])   # Windows was not asked for a number
        for named in (47000, 47001, 47100, 47101, 47102):
            self.assertNotIn(named, session.OPEN_PORTS)

    def test_a_reserved_block_is_left(self):
        """All picks but the last in one reserved block: the last one is the port."""
        good = self.ports(lambda port: 30000 <= port < 30400)[0]
        port, asked = self.ports(lambda port: 30000 <= port < 30400, lambda numbers, n: [*range(30000, 30000 + n - 1), good])
        self.assertEqual(port, good)
        self.assertGreater(len(asked), 64)

    def test_a_port_another_program_holds_is_left(self):
        good = self.ports(lambda _port: False)[0]
        for kind in (socket.SOCK_DGRAM, socket.SOCK_STREAM):
            with socket.socket(socket.AF_INET, kind) as taken:
                taken.bind(('127.0.0.1', 0))
                busy = taken.getsockname()[1]
                port, _ = self.ports(lambda _port: False, lambda numbers, n, busy=busy: [busy] * (n - 1) + [good])
                self.assertEqual(port, good)

    def test_windows_is_asked_when_the_whole_range_is_refused(self):
        port, asked = self.ports(lambda port: port in session.OPEN_PORTS)
        self.assertNotIn(port, session.OPEN_PORTS)
        self.assertIn(0, [number for _, number in asked])
        with self.assertRaises(SystemExit):
            self.ports(lambda _port: True)
        self.assertIsInstance(session.free_udp_port(), int)   # not an open session: as Windows says


class HostJoinsTests(unittest.TestCase):
    def test_saved_notice_offers_the_saver_files(self):
        with tempfile.TemporaryDirectory() as tmp:
            save_dir = Path(tmp) / 'p1' / 'save'
            (save_dir / 'mpjoin').mkdir(parents=True)
            save = b'<savegame/>' * 1000
            package = package_for(save)
            (save_dir / 'mpjoin/j600.xml.gz').write_bytes(save)
            (save_dir / 'mpjoin/j600.x4join').write_bytes(package)
            sha = hashlib.sha256(package).hexdigest()
            service = joinfiles.FileService(TOKEN, '127.0.0.1', 0, slots=(3,)).start()
            lines = []
            try:
                hosting = hotjoin.HostJoins(service, {1: save_dir}, lines.append, wait_s=2)
                hosting.line('NATIVE_GATE tick=601 failure=none done=False')        # not a join notice
                hosting.line(f'NATIVE_GATE JOIN slot=3 saved slot=1 tick=600 bytes=11000 package={sha} portable={"a" * 32}')
                hosting.line(f'NATIVE_GATE JOIN slot=3 saved slot=2 tick=600 bytes=11000 package={sha} portable={"a" * 32}')
                self.assertEqual(hosting.threads, [])   # SAVED rows alone: the relay has not chosen the package yet
                hosting.line(f'NATIVE_GATE JOIN slot=3 ready saver=1 package={sha}')
                for thread in hosting.threads:
                    thread.join(10)
                self.assertEqual(sorted(service.offered), ['j600.x4join', 'j600.x4join.gz', 'j600.xml.gz'])
                self.assertIn((3, 600, 1), hosting.offered)
                self.assertEqual(hosting.failed, {})   # saver 2's files are never wanted: the relay chose saver 1's
                self.assertTrue(any('serving j600 from saver 1' in l for l in lines))
                # The joiner side fetches and verifies both against the relay's announcement.
                state = {'tick': 600, 'package_sha': sha}
                got_save, got_package, loaded = hotjoin.fetch_files('127.0.0.1', service.port, TOKEN, 3, state, Path(tmp) / 'joiner',
                                                                    log=lines.append)
                self.assertEqual(got_save.read_bytes(), save)
                self.assertEqual(loaded['sha'], sha)
                self.assertEqual(got_package.read_bytes(), package)
                self.assertTrue(any('compressed copy' in l for l in lines), lines[-3:])   # the .gz, unpacked and checked
                # A saver whose package is not the announced one is not served.
                hosting.line(f'NATIVE_GATE JOIN slot=3 saved slot=1 tick=600 bytes=11000 package={"e" * 64} portable={"a" * 32}')
                hosting.line(f'NATIVE_GATE JOIN slot=3 ready saver=1 package={"e" * 64}')
                for thread in hosting.threads:
                    thread.join(10)
                self.assertIn('the saver announced eeeeeeeeeeeeeeee', hosting.failed[(3, 600, 1)])
                with self.assertRaisesRegex(joinfiles.JoinRefused, 'other_file'):   # and its joiner is told
                    hotjoin.fetch_files('127.0.0.1', service.port, TOKEN, 3, {'tick': 600, 'package_sha': 'e' * 64},
                                        Path(tmp) / 'refused', log=lines.append)
                hosting.offer(3, 2, 700, sha)   # a saver on another PC: its files never come from here
                with self.assertRaisesRegex(joinfiles.JoinRefused, 'saver_not_local'):
                    joinfiles.offered('127.0.0.1', service.port, TOKEN, 3, 'j700.x4join')
            finally:
                service.close()
            hotjoin.remove_join_files({1: save_dir})
            self.assertEqual(list((save_dir / 'mpjoin').iterdir()), [])


class RequestTests(unittest.TestCase):
    def fake_relay(self, answers):
        """A UDP relay that answers each NGJOIN with the next state of answers (the last one repeats)."""
        sock = socket.socket(socket.AF_INET, socket.SOCK_DGRAM)
        sock.bind(('127.0.0.1', 0))
        sock.settimeout(5)
        seen = []

        def serve():
            i = 0
            while i < 50:
                try:
                    data, address = sock.recvfrom(2048)
                except OSError:
                    return
                f = join.parse(data, TOKEN, 'NGJOIN', 2)
                if not f:
                    continue
                seen.append(f)
                state = answers[min(i, len(answers) - 1)]
                sock.sendto(join.message('NGJOINSTATE', TOKEN, f[0], f[1], *state), address)
                i += 1
        thread = threading.Thread(target=serve, daemon=True)
        thread.start()
        return sock, seen

    def test_the_relays_question_whether_this_pc_is_there_is_answered(self):
        """27 Dec: a relay that does not know the address the request came from asks first (native_gate_relay.Strangers)."""
        relay = socket.socket(socket.AF_INET, socket.SOCK_DGRAM)
        relay.bind(('127.0.0.1', 0))
        relay.settimeout(5)
        got = []

        def serve():
            _, address = relay.recvfrom(2048)
            for ping in (f'NGPING|5|{"b" * 32}|3|7', f'NGPING|5|{TOKEN}|2|7', f'NGPING|5|{TOKEN}|3|x', f'NGPING|5|{TOKEN}|3|77'):
                relay.sendto(ping.encode(), address)
            while not got or got[-1].startswith(b'NGJOIN|'):
                got.append(relay.recvfrom(2048)[0])
            f = join.parse(relay.recvfrom(2048)[0], TOKEN, 'NGJOIN', 2)
            relay.sendto(join.message('NGJOINSTATE', TOKEN, f[0], f[1], 'saved', 600, 1, 4096, 'b' * 64, '-'), address)
        thread = threading.Thread(target=serve, daemon=True)
        thread.start()
        try:
            state = hotjoin.request('127.0.0.1', relay.getsockname()[1], TOKEN, 3, wait_s=10, log=lambda *_: None, interval=0.05)
            thread.join(5)
        finally:
            relay.close()
        self.assertEqual((state['state'], got[-1]), ('saved', f'NGPONG|5|{TOKEN}|3|77|0'.encode()))

    def test_until_saved(self):
        relay, seen = self.fake_relay([('queued', 600, 0, 0, '-', '-'), ('saved', 600, 1, 4096, 'b' * 64, '-')])
        try:
            lines = []
            state = hotjoin.request('127.0.0.1', relay.getsockname()[1], TOKEN, 3, wait_s=10, log=lines.append, interval=0.05)
        finally:
            relay.close()
        self.assertEqual((state['state'], state['tick'], state['saver'], state['package_sha']), ('saved', 600, 1, 'b' * 64))
        self.assertEqual({f[1] for f in seen}, {state['nonce']})   # one nonce: a poll, not a second request
        self.assertEqual(lines, ['join: queued (save tick 600)', 'join: saved (save tick 600)'])

    def test_a_join_that_is_over_is_asked_for_anew(self):
        # 24 Dec, a game in a battle: the late join parted at its first step; 'Join' once more was answered with that old
        # refusal ('resuming the join of nonce ...', 'failed mismatch:digest_tick_1827'), and no new save was made
        old = '0d537d044f1f9b4a'
        saved = ('saved', 900, 1, 4096, 'b' * 64, '-')
        for over in (('failed', 600, 1, 4096, 'a' * 64, 'mismatch:digest_tick_1827'), ('joined', 600, 1, 4096, 'a' * 64, '700')):
            relay, seen = self.fake_relay([over, ('queued', 900, 0, 0, '-', '-'), saved])
            lines = []
            try:
                state = hotjoin.request('127.0.0.1', relay.getsockname()[1], TOKEN, 3, wait_s=10, log=lines.append,
                                        interval=0.05, nonce=old)
            finally:
                relay.close()
            self.assertEqual((state['state'], state['tick']), ('saved', 900), over)
            asked = [f[1] for f in seen]
            self.assertEqual((asked[0], asked.count(old), len(set(asked)), state['nonce']), (old, 1, 2, asked[-1]), over)
            self.assertIn(f'that join is over ({over[0]} {over[5]})', lines[0])
        # the new one refused as well: said, not asked for a third time; one that still runs is resumed
        relay, seen = self.fake_relay([('failed', 0, 0, 0, '-', 'joiner_lost:silent'), ('failed', 0, 0, 0, '-', 'saver_lost')])
        try:
            with self.assertRaisesRegex(SystemExit, 'refused the join: saver_lost'):
                hotjoin.request('127.0.0.1', relay.getsockname()[1], TOKEN, 3, wait_s=10, log=lambda *_: None,
                                interval=0.05, nonce=old)
        finally:
            relay.close()
        self.assertEqual(len(seen), 2)
        relay, seen = self.fake_relay([('queued', 900, 0, 0, '-', '-'), saved])
        try:
            state = hotjoin.request('127.0.0.1', relay.getsockname()[1], TOKEN, 3, wait_s=10, log=lambda *_: None,
                                    interval=0.05, nonce=old)
        finally:
            relay.close()
        self.assertEqual((state['nonce'], {f[1] for f in seen}), (old, {old}))

    def test_a_relay_that_takes_no_join_now_is_asked_again(self):
        busy, saved = ('failed', 0, 0, 0, '-', 'busy'), ('saved', 900, 1, 4096, 'b' * 64, '-')
        for nonce in (None, '0d537d044f1f9b4a'):   # a first join; the one of the round before
            relay, seen = self.fake_relay([busy, busy, busy, ('queued', 900, 0, 0, '-', '-'), saved])
            lines = []
            try:
                state = hotjoin.request('127.0.0.1', relay.getsockname()[1], TOKEN, 3, wait_s=10, log=lines.append,
                                        interval=0.05, nonce=nonce)
            finally:
                relay.close()
            self.assertEqual((state['state'], {f[1] for f in seen}), ('saved', {state['nonce']}))   # one name for one join
            self.assertEqual(state['nonce'], nonce or state['nonce'])
            self.assertEqual(sum('takes no join now' in line for line in lines), 1)
        relay, _ = self.fake_relay([busy])
        try:
            with self.assertRaisesRegex(SystemExit, r'no saved join after 0.4 s \(state busy\)'):
                hotjoin.request('127.0.0.1', relay.getsockname()[1], TOKEN, 3, wait_s=0.4, log=lines.append, interval=0.05)
        finally:
            relay.close()

    def timed_relay(self, *states):
        """A relay on the clock: (seconds since the first ask, state)..., the last one stays; None: silence. Returns (socket, cancelled nonces)."""
        sock, cancelled, began = socket.socket(socket.AF_INET, socket.SOCK_DGRAM), [], []
        sock.bind(('127.0.0.1', 0))
        sock.settimeout(5)

        def serve():
            while True:
                try:
                    data, address = sock.recvfrom(2048)
                except OSError:
                    return
                gone, f = join.parse(data, TOKEN, 'NGJOINCANCEL', 2), join.parse(data, TOKEN, 'NGJOIN', 2)
                if gone:
                    cancelled.append(gone[1])
                if f:
                    began.append(time.monotonic())
                    state = next((s for until, s in states if began[-1] - began[0] < until), states[-1][1])
                    time.sleep(.02)
                    if state:
                        sock.sendto(join.message('NGJOINSTATE', TOKEN, f[0], f[1], *state), address)
        threading.Thread(target=serve, daemon=True).start()
        return sock, cancelled

    BUSY, QUEUED = ('failed', 0, 0, 0, '-', 'busy'), ('queued', 900, 0, 0, '-', '-')

    def test_the_wait_begins_anew_once_the_relay_is_free(self):
        relay, cancelled = self.timed_relay((.7, self.BUSY), (1.3, self.QUEUED), (9, ('saved', 900, 1, 4096, 'b' * 64, '-')))
        try:
            state = hotjoin.request('127.0.0.1', relay.getsockname()[1], TOKEN, 3, wait_s=1.0, log=lambda *_: None, interval=.1)
        finally:
            relay.close()
        self.assertEqual((state['state'], cancelled), ('saved', []))

    def test_a_silent_relay_is_named_once_and_the_wait_begins_anew_behind_it(self):
        """The relay of 0296 answers nothing where an older one said 'busy' (srv-m14-1: a friend waited minutes, no word in his log)."""
        relay, cancelled = self.timed_relay((.7, None), (1.3, self.QUEUED), (9, ('saved', 900, 1, 4096, 'b' * 64, '-')))
        lines = []
        try:
            with mock.patch.object(hotjoin, 'RELAY_QUIET_S', .3):
                state = hotjoin.request('127.0.0.1', relay.getsockname()[1], TOKEN, 3, wait_s=1.0, log=lines.append, interval=.1)
        finally:
            relay.close()
        self.assertEqual((state['state'], cancelled), ('saved', []))
        self.assertEqual(sum('no word of the relay' in line for line in lines), 1, lines)

    def test_who_leaves_a_queued_join_tells_the_relay(self):
        """Else the next try waits behind its own ghost, 'busy' until the relay's joiner timeout (900 s)."""
        def leave():
            raise KeyboardInterrupt
        for how, over, error in (('its wait is over', None, SystemExit), ('the game ended', lambda: True, SystemExit),
                                 ('broken off', leave, KeyboardInterrupt)):
            with self.subTest(how), mock.patch.object(hotjoin, 'RELAY_QUIET_S', .2):
                relay, cancelled = self.timed_relay((.1, self.QUEUED), (9, None))
                try:
                    with self.assertRaises(error):
                        hotjoin.request('127.0.0.1', relay.getsockname()[1], TOKEN, 3, wait_s=1.0, log=lambda *_: None, interval=.1,
                                        nonce='0d537d044f1f9b4a', over=over)
                    until = time.monotonic() + 2
                    while not cancelled and time.monotonic() < until:
                        time.sleep(.02)
                finally:
                    relay.close()
                self.assertEqual(set(cancelled), {'0d537d044f1f9b4a'})

    def test_refused(self):
        relay, _ = self.fake_relay([('failed', 0, 0, 0, '-', 'slot_not_absent')])
        try:
            with self.assertRaisesRegex(SystemExit, 'slot_not_absent'):
                hotjoin.request('127.0.0.1', relay.getsockname()[1], TOKEN, 3, wait_s=10, log=lambda *_: None, interval=0.05)
        finally:
            relay.close()

    def test_no_relay(self):
        with socket.socket(socket.AF_INET, socket.SOCK_DGRAM) as quiet:
            quiet.bind(('127.0.0.1', 0))
            with self.assertRaisesRegex(SystemExit, 'no saved join after'):
                hotjoin.request('127.0.0.1', quiet.getsockname()[1], TOKEN, 3, wait_s=0.3, log=lambda *_: None, interval=0.05)

    def test_a_game_that_has_ended_is_not_waited_for(self):
        """25 Dec, live: 'Join' into a game that was just ending: its relay was gone, the joiner asked it for ten minutes."""
        def ask(port, over, wait_s=10):
            hotjoin.request('127.0.0.1', port, TOKEN, 3, wait_s=wait_s, log=lambda *_: None, interval=0.05, over=over)
        with mock.patch.object(hotjoin, 'RELAY_QUIET_S', 0.2), socket.socket(socket.AF_INET, socket.SOCK_DGRAM) as quiet:
            quiet.bind(('127.0.0.1', 0))
            port, began = quiet.getsockname()[1], time.monotonic()
            with self.assertRaisesRegex(SystemExit, 'the game ended while this PC was joining it'):
                ask(port, lambda: True)
            self.assertLess(time.monotonic() - began, 5)
            with self.assertRaisesRegex(SystemExit, 'no saved join after'):   # the game is there: a bad line, waited for
                ask(port, lambda: False, wait_s=0.6)
            # a relay that answers is believed, whatever the master server says (a host's own relay outlives its line there)
            relay, seen = self.fake_relay([('queued', 600, 0, 0, '-', '-')] * 12 + [('saved', 600, 1, 4096, 'b' * 64, '-')])
            asked = []
            try:
                ask(relay.getsockname()[1], lambda: asked.append(1) or True)
            finally:
                relay.close()
            self.assertEqual((asked, len(seen)), ([], 13))

    def test_nobody_listening_is_not_asked_without_a_pause(self):
        class Refused:   # Windows: the next receive says at once that the port is closed
            sent = 0

            def settimeout(self, _seconds):
                pass

            def sendto(self, _data, _address):
                self.sent += 1

            def recvfrom(self, _size):
                raise ConnectionResetError()
        sock = Refused()
        with self.assertRaisesRegex(SystemExit, 'no saved join after'):
            hotjoin.request('127.0.0.1', 9, TOKEN, 3, wait_s=0.5, log=lambda *_: None, interval=0.1, sock=sock)
        self.assertLessEqual(sock.sent, 6)


class ResumeTests(unittest.TestCase):
    def test_previous_nonce(self):
        """A rerun resumes this PC's last join of the slot at that relay (the relay answers another nonce busy)."""
        with tempfile.TemporaryDirectory() as d:
            runs = Path(d)
            self.assertIsNone(hotjoin.previous_nonce(runs, 2, '127.0.0.1:47010'))
            for name, nonce, relay in (('20261108-154334-hotjoin2', '0d537d044f1f9b4a', '127.0.0.1:47010'),
                                       ('20261108-154335-hotjoin3', '1111111111111111', '127.0.0.1:47010')):
                (runs / name / 'join').mkdir(parents=True)
                (runs / name / 'join/state.json').write_text(json.dumps({'nonce': nonce, 'relay': relay}))
            self.assertEqual(hotjoin.previous_nonce(runs, 2, '127.0.0.1:47010'), '0d537d044f1f9b4a')
            self.assertIsNone(hotjoin.previous_nonce(runs, 2, '192.0.2.1:47010'))   # another session's relay
            self.assertIsNone(hotjoin.previous_nonce(runs, 2, '127.0.0.1:47010', max_age_s=-1))   # past the joiner timeout


class GiveUpTests(unittest.TestCase):
    def test_give_up_cancels_at_the_relay_and_is_not_resumed(self):
        """A joiner that cannot load its join tells the relay at once (NGJOINCANCEL: the relay's ABORT ends the join's holds
        in the session, v0.26.5) and its next try asks for a new join instead of resuming the failed one."""
        with socket.socket(socket.AF_INET, socket.SOCK_DGRAM) as relay, tempfile.TemporaryDirectory() as d:
            relay.bind(('127.0.0.1', 0))
            relay.settimeout(5)
            runs = Path(d)
            state_file = runs / '20261210-211429-hotjoin3' / 'join' / 'state.json'
            state_file.parent.mkdir(parents=True)
            state = {'slot': 3, 'nonce': '0d537d044f1f9b4a', 'state': 'saved', 'tick': 7151, 'relay': '127.0.0.1:47200'}
            state_file.write_text(json.dumps(state))
            self.assertEqual(hotjoin.previous_nonce(runs, 3, '127.0.0.1:47200'), '0d537d044f1f9b4a')
            lines = []
            hotjoin.give_up('127.0.0.1', relay.getsockname()[1], TOKEN, 3, state, state_file, lines.append)
            data, _ = relay.recvfrom(2048)
            self.assertEqual(join.parse(data, TOKEN, 'NGJOINCANCEL', 2), ['3', '0d537d044f1f9b4a'])
            self.assertIsNone(hotjoin.previous_nonce(runs, 3, '127.0.0.1:47200'))
            self.assertTrue(json.loads(state_file.read_text())['cancelled'])
            self.assertIn('cancelled at the relay', lines[0])

    def test_a_refused_package_gives_up(self):
        """hot_join's path: the files of a saved join are refused (the live FetchError) -> the relay hears the cancel."""
        cancels = []
        state = {'slot': 3, 'nonce': 'aaaaaaaaaaaaaaaa', 'state': 'saved', 'tick': 600, 'saver': 1, 'package_sha': 'b' * 64}
        with tempfile.TemporaryDirectory() as d, \
                mock.patch.object(hotjoin, 'recipe_tools', return_value=mock.Mock(read_recipe=lambda _o: {'open': [3], 'session': {}})), \
                mock.patch.object(hotjoin, 'session_window', return_value=None), \
                mock.patch.object(hotjoin, 'request', return_value=dict(state)), \
                mock.patch.object(hotjoin, 'fetch_files', side_effect=joinfiles.FetchError('the unpacked package does not match')), \
                mock.patch.object(hotjoin, 'cancel', side_effect=lambda *a, **k: cancels.append(a)), \
                mock.patch.object(session, 'x4_running', return_value=False):
            o = hotjoin.HotJoinOptions(relay='127.0.0.1:47200', token=TOKEN, slot=3, overlay=Path(d), runs=Path(d) / 'runs',
                                       state=Path(d) / 'state', early=False)
            with self.assertRaises(joinfiles.FetchError):
                hotjoin.hot_join(o, log=lambda *_: None)
        self.assertEqual(cancels, [('127.0.0.1', 47200, TOKEN, 3, 'aaaaaaaaaaaaaaaa')])


class CollectTests(unittest.TestCase):
    def test_collect_copies_files_and_leaves_the_join_folder(self):
        """A hot join's save/mpjoin folder (hundreds of MB) must not end the collect (hj1's PermissionError)."""
        with tempfile.TemporaryDirectory() as d:
            root = Path(d)
            p = root / str(profile.PROFILES[0])
            (p / 'save/mpjoin').mkdir(parents=True)
            (p / 'save/mpjoin/j701.x4join').write_bytes(b'x')
            (p / 'save' / profile.SNAPSHOT_SLOT).write_bytes(b'staged')
            (p / 'save/save_001.xml.gz').write_bytes(b'checkpoint')
            (p / 'x4ls-c1.log').write_text('log')
            out = root / 'run/client1'
            profile.collect(profile.PROFILES[0], 'x4ls-c1.log', out, root=root)
            self.assertEqual(sorted(f.name for f in out.iterdir()), ['engine-output.log', 'save_001.xml.gz'])


class OpenRecipeTests(unittest.TestCase):
    def test_open_overlay_gets_the_join_keys(self):
        """--open gives the base the join stack and the players the join keys, native_gate_join_in_window among them."""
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
            build_play_overlay.main(['--snapshot', str(snap), '--gate-dll', str(snap), '--out', str(Path(d) / 'ov'), '--players', '3',
                                     '--open', '3', '--set', 'native_gate_render_motion=false'])
            base = dict(calls)['base']
            players = dict(calls)['players']
            self.assertEqual(base[base.index('--join-absent') + 1], '3')
            self.assertIn('--world-identities', base)
            self.assertEqual(base[base.index('--join') + 1], 'report')
            sets = [players[i + 1] for i, a in enumerate(players) if a == '--set']
            for key in ('native_gate_join_in_window=true', 'native_gate_world_hash_join=true', 'native_gate_join_ids=true', 'native_gate_join_precise=true',
                        'native_gate_join_lstn=true', 'native_gate_render_motion=false', 'native_gate_pilot_first_stores=true', 'native_gate_join_shoot_far=true'):
                self.assertIn(key, sets)
            recipe = build_play_overlay.read_recipe(Path(d) / 'ov')
            self.assertEqual((recipe['open'], recipe['players'], recipe['set']), ([3], 3, ['native_gate_render_motion=false']))
            manifest = json.loads((Path(d) / 'ov/x4lane-manifest.json').read_text())
            self.assertIn(build_play_overlay.RECIPE, manifest)   # x4ls verifies every overlay file (hj1's first refusal)
            # every play overlay logs its first 90 ticks' digest parts; not a recipe item (each PC's build adds it)
            self.assertEqual(sets.count(build_play_overlay.DIGEST_PARTS_SET), 1)
            self.assertEqual(build_play_overlay.DIGEST_PARTS_SET, 'native_gate_digest_parts={1,90}')

    def test_a_given_digest_parts_window_is_kept(self):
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
            build_play_overlay.main(['--snapshot', str(snap), '--gate-dll', str(snap), '--out', str(Path(d) / 'ov'), '--players', '2',
                                     '--set', 'native_gate_digest_parts={1,400000}'])
            players = dict(calls)['players']
            sets = [players[i + 1] for i, a in enumerate(players) if a == '--set']
            self.assertEqual([s for s in sets if s.startswith('native_gate_digest_parts=')], ['native_gate_digest_parts={1,400000}'])


class MixedPlatformTests(unittest.TestCase):
    def test_mixed_platform_adds_option_b_and_the_joiner_keeps_it(self):
        """--mixed-platform: fp_redirect, its solver and drones on every client, recorded for a hot joiner's rebuild."""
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
            build_play_overlay.main(['--snapshot', str(snap), '--gate-dll', str(snap), '--out', str(Path(d) / 'ov'),
                                     '--mixed-platform', '--set', 'native_gate_fp_redirect_ticks=5'])
            players = dict(calls)['players']
            sets = [players[i + 1] for i, a in enumerate(players) if a == '--set']
            for key in ("native_gate_fp_redirect='redirect'", "native_gate_fp_redirect_solver='redirect'",
                        "native_gate_fp_redirect_drones='redirect'", 'native_gate_fp_redirect_ticks=5', 'native_gate_nav_rng=true',
                        'native_gate_nav_initial_refresh=true', 'native_gate_attention_rng=true', 'native_gate_shape_initial_refresh=true',
                        'native_gate_radar_initial_refresh=true', 'native_gate_steer_roll=true', 'native_gate_avoid_angle=true', 'native_gate_pursuit_speed=true', 'native_gate_weave_phase=true', 'native_gate_island_order=true', 'native_gate_contact_mass=true', 'native_gate_path_budget=100', "native_gate_death_rng='all'", "native_gate_path_transforms='sim'", 'native_gate_contact_orient=true', "native_gate_ui_lazy='key'", "native_gate_bullet_cadence='every'"):
                self.assertIn(key, sets)
            self.assertNotIn('native_gate_fp_redirect_ticks=3', sets)   # the builder's own value wins
            self.assertNotIn('native_gate_contact_orient=false', sets)  # the Linux twin is there: on in mixed sessions too
            recipe = build_play_overlay.read_recipe(Path(d) / 'ov')
            self.assertTrue(recipe['mixed_platform'])
            self.assertIn('--mixed-platform', build_play_overlay.joiner_command(recipe, 's', 'g', 'o', 'p', 'b' * 64))


class SessionBindTests(unittest.TestCase):
    def test_a_session_without_a_fixture_says_so(self):
        """A session without a fixture (fixture_form 'none') sets the fixture key false: absent, the defaults table gives it
        snapshot 005's twelve and the gate stops at the load (rk5, 24 Nov: SNAPSHOT_BOUNDARY stage=bind_actor)."""
        with tempfile.TemporaryDirectory() as d:
            base = Path(d)
            (base / 'ui').mkdir()
            (base / 'ui/config.lua.append').write_text("X4LAN_CONFIG.native_gate_snapshot_fixture = {'0000000000176a13'}\n"
                                                       'X4LAN_CONFIG.native_gate_test = true\n', encoding='utf-8')
            build_play_overlay.bind_session_joiner(base, {'fixture': [], 'fixture_form': 'none', 'player_ship': '00000000000ae3f4'})
            config = (base / 'ui/config.lua.append').read_text(encoding='utf-8')
            self.assertIn('X4LAN_CONFIG.native_gate_snapshot_fixture = false', config)
            self.assertIn('X4LAN_CONFIG.native_gate_snapshot_no_fixture = true', config)   # the probe's own word
            self.assertIn("X4LAN_CONFIG.native_gate_world_hash_watch = {'00000000000ae3f4'}", config)
            self.assertNotIn('0000000000176a13', config)
            with self.assertRaises(SystemExit):   # a battle session names its twelve
                build_play_overlay.bind_session_joiner(base, {'fixture': [], 'fixture_form': 'battle', 'player_ship': '00000000000ae3f4'})

    def test_session_base_binds_the_session_saves_fixture(self):
        """--session: the battle base takes the session save's checksum, fixture and watch list (ns1: without them the gate
        bound snapshot 005's fixture and stopped at its first frame); a fixture other than the registered one is refused."""
        sys.path.insert(0, str(Path(build_play_overlay.__file__).resolve().parent / 'dev'))
        import native_gate_scenarios as scenarios
        ids = [f'{0x16e8e5 + 19 * i:016x}' for i in range(12)]
        lines = ['X4LAN_CONFIG.native_gate_snapshot_sha = "' + 'a' * 64 + '"',
                 'X4LAN_CONFIG.native_gate_snapshot_fixture = {' + ','.join(repr(i) for i in ids) + '}',
                 'X4LAN_CONFIG.native_gate_world_hash_watch = {' + ','.join(repr(i) for i in ids) + '}']
        def fake_step(name, cmd):
            cmd = [str(c) for c in cmd]
            if name == 'check':
                return 'ok'
            out = Path(cmd[cmd.index('--out') + 1])
            if name == 'base':
                (out / 'ui').mkdir(parents=True)
                (out / 'ui/config.lua.append').write_text(chr(10).join([
                    'X4LAN_CONFIG.native_gate_snapshot_sha = "' + 'b' * 64 + '"',
                    "X4LAN_CONFIG.native_gate_world_hash_watch = {'0000000000176b97'}",
                    'X4LAN_CONFIG.native_gate_test = true']) + chr(10))
            if name == 'players':
                (out / 'native').mkdir(parents=True)
                (out / 'native/x4lan_gate_64.dll').write_bytes(b'gate')
                (out / 'ui').mkdir()
                (out / 'ui/config.lua.append').write_text('X4LAN_CONFIG.enabled = true' + chr(10))
            return 'ok'
        with tempfile.TemporaryDirectory() as d, mock.patch.object(build_play_overlay, 'step', fake_step), \
                mock.patch.object(scenarios, 'snapshot_lines', lambda path, fixture=True: (lines, {'start': 'gs_x'})):
            snap = Path(d) / 'session-save.xml.gz'
            snap.write_bytes(b'save')
            session_file = Path(d) / 'session.json'
            data = {'players': 2, 'mode': 'coop', 'base_start': 'gs_x', 'fixture': ids,
                    'snapshot': {'sha256': hashlib.sha256(b'save').hexdigest()}}
            session_file.write_text(json.dumps(data))
            args = ['--snapshot', str(snap), '--gate-dll', str(snap), '--players', '2', '--mode', 'coop', '--session', str(session_file)]
            build_play_overlay.main(args + ['--out', str(Path(d) / 'ov')])
            text = (Path(d) / 'ov.base/ui/config.lua.append').read_text()
            for line in lines:
                self.assertIn(line, text)
            self.assertNotIn('b' * 64, text)
            self.assertNotIn("{'0000000000176b97'}", text)
            self.assertIn('native_gate_test = true', text)
            self.assertTrue((Path(d) / 'ov.base/x4lane-manifest.json').is_file())
            data['fixture'] = ids[::-1]
            session_file.write_text(json.dumps(data))
            with self.assertRaises(SystemExit):
                build_play_overlay.main(args + ['--out', str(Path(d) / 'ov2')])


    def test_a_session_joiners_base_takes_the_sessions_fixture_and_keeps_the_join_saves_checksum(self):
        """--session with --join-package: the joiner's base boots the join save, but its fixture and watch list are the
        session's own, not snapshot 005's (hjs1, 10 Nov: the joiner overlay was refused for the fixture's saved IDs)."""
        ids = [f'{0x16e8e5 + 19 * i:016x}' for i in range(12)]
        with tempfile.TemporaryDirectory() as d:
            base = Path(d) / 'ov.base'
            (base / 'ui').mkdir(parents=True)
            (base / 'ui/config.lua.append').write_text(chr(10).join([
                'X4LAN_CONFIG.native_gate_snapshot_sha = "' + 'b' * 64 + '"',
                "X4LAN_CONFIG.native_gate_snapshot_fixture = {'0000000000176a13','0000000000176a74'}",
                "X4LAN_CONFIG.native_gate_world_hash_watch = {'0000000000176b97'}",
                'X4LAN_CONFIG.native_gate_test = true']) + chr(10))
            build_play_overlay.bind_session_joiner(base, {'fixture': ids, 'player_ship': '00000000000ae8fa'})
            text = (base / 'ui/config.lua.append').read_text()
            self.assertIn('native_gate_snapshot_sha = "' + 'b' * 64 + '"', text)        # the join save's own
            self.assertIn('native_gate_snapshot_fixture = {' + ','.join(repr(i) for i in ids) + '}', text)
            self.assertIn('native_gate_world_hash_watch = {' + ','.join(repr(i) for i in ids + ['00000000000ae8fa']) + '}', text)
            self.assertNotIn('0000000000176a13', text)
            self.assertNotIn('0000000000176b97', text)
            self.assertIn('native_gate_test = true', text)
            self.assertTrue((base / 'x4lane-manifest.json').is_file())
            for bad in ({'fixture': [], 'player_ship': '00000000000ae8fa'}, {'fixture': ids}, {'fixture': ['x'], 'player_ship': 'y'}):
                with self.assertRaises(SystemExit):
                    build_play_overlay.bind_session_joiner(base, bad)


class StartChoiceTests(unittest.TestCase):
    """x4ls join --start: the open slot that plays the start the joiner names (the session's per-player starts)."""
    RECIPE = {'open': [2, 3, 4, 5], 'players': 5,
              'session': {'base_start': 'gs_base', 'player_sector': 'cluster_1_sector001_macro',
                          'slots': {'2': {'gamestart': 'gs_fight', 'sector': 'cluster_47_sector001_macro'},
                                    '4': {'gamestart': 'gs_split', 'sector': 'cluster_421_sector001_macro'},
                                    '5': {'gamestart': 'gs_fight', 'sector': 'cluster_47_sector001_macro'}}}}

    def test_open_slots_and_their_starts(self):
        rows = hotjoin.open_starts(self.RECIPE)
        self.assertEqual(rows, [(2, 'gs_fight', 'cluster_47_sector001_macro', True), (3, 'gs_base', 'cluster_1_sector001_macro', False),
                                (4, 'gs_split', 'cluster_421_sector001_macro', True), (5, 'gs_fight', 'cluster_47_sector001_macro', True)])
        text = hotjoin.starts_text(self.RECIPE)
        self.assertIn('slot 3: gs_base in cluster_1_sector001_macro (with the host)', text)
        self.assertIn('slot 4: gs_split in cluster_421_sector001_macro', text)
        self.assertEqual(hotjoin.slots_for_start(self.RECIPE, 'gs_fight'), [2, 5])
        self.assertEqual(hotjoin.slots_for_start(self.RECIPE, 'gs_base'), [3])
        with self.assertRaises(SystemExit) as caught:
            hotjoin.slots_for_start(self.RECIPE, 'gs_trade')
        self.assertIn('no open slot of this session plays gs_trade', str(caught.exception))
        self.assertIn('slot 2: gs_fight', str(caught.exception))
        plain = {'open': [2], 'players': 2, 'session': None}      # an overlay without a session: every slot with the host
        self.assertEqual(hotjoin.open_starts(plain), [(2, 'the session start', None, False)])
        self.assertIn('no open slots', hotjoin.starts_text({'open': [], 'players': 2}))

    def test_a_taken_slot_moves_on_to_the_next_one_with_the_same_start(self):
        asked = []
        def fake_request(host, port, token, slot, wait, log, nonce=None, over=None):
            asked.append(slot)
            if slot == 2:
                raise SystemExit('the relay refused the join: slot_not_absent')
            raise KeyboardInterrupt   # slot 5 answered: stop the test here, before any file is fetched
        with tempfile.TemporaryDirectory() as d, mock.patch.object(hotjoin, 'request', fake_request), \
                mock.patch.object(hotjoin, 'recipe_tools', lambda: mock.Mock(read_recipe=lambda overlay: self.RECIPE)), \
                mock.patch.object(session, 'x4_running', lambda: False):
            o = hotjoin.HotJoinOptions(relay='127.0.0.1:47010', token='0' * 32, slot=None, start='gs_fight', overlay=Path(d),
                                       runs=Path(d) / 'runs', state=Path(d) / 'state')
            with self.assertRaises(KeyboardInterrupt):
                hotjoin.hot_join(o, log=lambda *a: None)
            self.assertEqual(asked, [2, 5])
            asked.clear()
            def all_taken(host, port, token, slot, wait, log, nonce=None, over=None):
                asked.append(slot)
                raise SystemExit('the relay refused the join: slot_not_absent')
            with mock.patch.object(hotjoin, 'request', all_taken), self.assertRaises(SystemExit) as caught:
                hotjoin.hot_join(o, log=lambda *a: None)
            self.assertEqual(asked, [2, 5])
            self.assertIn('every open slot that plays gs_fight is taken', str(caught.exception))


class RecipeTests(unittest.TestCase):
    def test_open_slots(self):
        self.assertEqual(build_play_overlay.open_slots('', 4), [])
        self.assertEqual(build_play_overlay.open_slots('4, 3,3', 4), [3, 4])
        for bad in ('1', '5', '2,3,4,x', 'a'):
            with self.assertRaises(SystemExit):
                build_play_overlay.open_slots(bad, 4)
        self.assertEqual(build_play_overlay.open_slots('2,3', 3), [2, 3])   # the host plays alone until someone joins

    def test_recipe_and_joiner_command(self):
        with tempfile.TemporaryDirectory() as tmp:
            overlay = Path(tmp)
            self.assertIsNone(build_play_overlay.read_recipe(overlay))
            recipe = {'kind': build_play_overlay.RECIPE_KIND, 'version': 1, 'role': 'session', 'players': 3, 'mode': 'coop',
                      'minutes': 40, 'full_logs': False, 'lua_block': 'Pause,Unpause,SaveGame', 'set': ['native_gate_own_predict=false'],
                      'open': [3], 'join_mode': 'report', 'window': [40, 72040], 'gate_dll_sha': '0' * 64, 'snapshot_sha': '1' * 64}
            (overlay / build_play_overlay.RECIPE).write_text(json.dumps(recipe))
            self.assertEqual(build_play_overlay.read_recipe(overlay)['open'], [3])
            cmd = build_play_overlay.joiner_command(recipe, 'j600.xml.gz', 'gate.dll', 'out', 'j600.x4join', 'b' * 64)
            self.assertEqual(cmd[cmd.index('--open') + 1], '3')
            self.assertEqual(cmd[cmd.index('--join-package-sha') + 1], 'b' * 64)
            self.assertEqual(cmd[cmd.index('--snapshot') + 1], 'j600.xml.gz')
            self.assertEqual(cmd[cmd.index('--set') + 1], 'native_gate_own_predict=false')
            self.assertNotIn('--full-logs', cmd)
            early = build_play_overlay.joiner_command(recipe, 'standin.bin', 'gate.dll', 'out', None, None)   # an early joiner
            self.assertIn('--join-early', early)
            self.assertNotIn('--join-package', early)
            self.assertNotIn('--join-package-sha', early)
            recipe['open'] = [4]                                 # beyond the players
            (overlay / build_play_overlay.RECIPE).write_text(json.dumps(recipe))
            with self.assertRaises(SystemExit):
                build_play_overlay.read_recipe(overlay)


class RelayTests(unittest.TestCase):
    def test_join_early_stop_switch(self):
        self.assertTrue(hotjoin.join_early_stop({}))
        for off in ('0', 'off', 'False', ' no '):
            self.assertFalse(hotjoin.join_early_stop({'X4LS_JOIN_EARLY_STOP': off}), off)
        self.assertTrue(hotjoin.join_early_stop({'X4LS_JOIN_EARLY_STOP': '1'}))
        with mock.patch.dict('os.environ', {'X4LS_JOIN_EARLY_STOP': ''}):
            self.assertNotIn('--join-observe', hotjoin.relay_join_args([2], [1], observe=True))
        with mock.patch.dict('os.environ', {'X4LS_JOIN_EARLY_STOP': 'off'}):
            self.assertIn('--join-observe', hotjoin.relay_join_args([2], [1], observe=True))
    def test_open_slots_join_args(self):
        o = session.Options(clients=4, overlay=Path('ov'), snapshot=Path('s.xml.gz'), ticks=72043, tick_hz=30, lookahead=1, play=True,
                            stall_drop_ms=15000, open_slots=(4,), remote_slots=(3,), bind='192.0.2.5', allow_from=('192.0.2.7',), port=47000)
        cmd = ' '.join(session.relay_command(o, 47000, TOKEN, Path('run')))
        self.assertIn('--join --absent 4 --join-savers 1,2', cmd)    # the remote slot 3 does not save for this host
        self.assertIn('--bind 192.0.2.5 --allow-from 192.0.2.7,192.0.2.5', cmd)
        local = session.Options(clients=2, overlay=Path('ov'), snapshot=Path('s.xml.gz'), tick_hz=30, lookahead=1, play=True, open_slots=(2,))
        cmd = ' '.join(session.relay_command(local, 47000, TOKEN, Path('run')))
        self.assertIn('--join --absent 2 --join-savers 1 --join-catchup-limit 20 --join-max-pause 180', cmd)
        self.assertNotIn('--join-observe', cmd)   # the early stop: a play session's diverged join ends at its first mismatch
        with mock.patch.dict('os.environ', {'X4LS_JOIN_EARLY_STOP': '0'}):
            cmd = ' '.join(session.relay_command(local, 47000, TOKEN, Path('run')))
        self.assertIn('--join-max-pause 180 --join-observe', cmd)   # the switch off: the counted catch-up as before
        lane = session.Options(clients=2, overlay=Path('ov'), snapshot=Path('s.xml.gz'), tick_hz=30, lookahead=1, play=False, open_slots=(2,))
        self.assertNotIn('--join-observe', session.relay_command(lane, 47000, TOKEN, Path('run')))   # play only: its desyncs are logged
        own = session.Options(clients=2, overlay=Path('ov'), snapshot=Path('s.xml.gz'), tick_hz=30, lookahead=1, play=True, open_slots=(2,),
                              relay_args=['--join-max-pause', '30'])
        cmd2 = session.relay_command(own, 47000, TOKEN, Path('run'))
        self.assertEqual(cmd2.count('--join-max-pause'), 1)   # the host's own value wins
        self.assertNotIn('--bind', cmd)                              # a hot join on this PC only: loopback
        self.assertIn('--overlay <a copy of this overlay folder>', session.join_command(local, '127.0.0.1', 47000, TOKEN, 2, None))
        self.assertNotIn('--arm-at', session.join_command(local, '127.0.0.1', 47000, TOKEN, 2, None))


class JoinProfileTests(unittest.TestCase):
    """A player's drop-in join that its page X4 cannot take runs its own X4: in the page lane's profile, where the
    player's window, size and multiplayer settings live (a players' report, 0.27.2: "ignoring window settings again ie
    window size"); a test join without one keeps slot k's profile."""

    def options(self, slot, profile_id=None):
        return session.JoinOptions(relay='127.0.0.1:47000', token=TOKEN, slot=slot, clients=3, arm_at=None,
                                   overlay=Path('overlay'), snapshot=None, profile_id=profile_id)

    def test_the_lanes_profile_when_given_else_the_slots(self):
        self.assertEqual(session.join_profile(self.options(3)), profile.PROFILES[2])
        self.assertEqual(session.join_profile(self.options(3, profile.PROFILES[0])), profile.PROFILES[0])
        with self.assertRaises(SystemExit):
            session.join_profile(self.options(3, 12345))   # never a profile that is not the launcher's

    def test_hot_join_hands_the_profile_to_the_join(self):
        self.assertIn('profile_id', hotjoin.HotJoinOptions.__dataclass_fields__)
        self.assertIsNone(hotjoin.HotJoinOptions.__dataclass_fields__['profile_id'].default)


if __name__ == '__main__':
    unittest.main()
