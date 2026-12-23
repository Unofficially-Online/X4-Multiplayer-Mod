"""Unit & integration tests for v0.29.0 resync delta-pack, fast end_session, HTTP/TCP buffers, and concurrent probes."""
import gzip
import hashlib
import json
import os
import random
import socket
import struct
import sys
import tempfile
import threading
import time
import types
import unittest
from pathlib import Path
from unittest import mock

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / 'src'))
sys.path.insert(0, str(ROOT / 'tests'))
sys.path.insert(0, str(ROOT / 'tools/dev'))

from lockstep.launcher import masterclient, milestone, nat, nethost, netjoin, netkit, netplay, perflog, rejoin, savepack, session  # noqa: E402
from master_support import MasterCase, RELEASE  # noqa: E402
import nat_fake_gateway  # noqa: E402
import native_gate_adaptive as adaptive  # noqa: E402
import native_gate_relay as relay  # noqa: E402
from netplay_fake_master import FakeMaster  # noqa: E402


TOKEN = '0123456789abcdef' * 2


def _make_xml_parts(n_components=4000, seed=11):
    rng = random.Random(seed)
    parts = [b'<?xml version="1.0" encoding="UTF-8"?>\n<savegame>\n<universe>\n']
    classes = ('ship_s', 'ship_m', 'ship_l', 'station', 'zone')
    factions = ('argon', 'paranid', 'teladi', 'split', 'player')
    for k in range(n_components):
        cls = classes[k % 5]
        fac = factions[k % 5]
        x = rng.randrange(-50000, 50000)
        y = rng.randrange(-5000, 5000)
        z = rng.randrange(-50000, 50000)
        parts.append(
            f'<component class="{cls}" macro="{fac}_{k % 40}_macro" id="[0x{k + 1000:x}]" owner="{fac}">\n'
            f'<offset><position x="{x}.123" y="{y}.456" z="{z}.789"/></offset>\n'
            f'<connections><connection connection="con_{k % 8}"><component class="npc" id="[0x{k + 500000:x}]"/></connection></connections>\n'
            f'</component>\n'.encode()
        )
    parts.append(b'</universe>\n</savegame>\n')
    return parts


def _mutate_xml_parts(parts, seed=77, mutate_rate=0.04, insert_big=False):
    rng = random.Random(seed)
    out = list(parts)
    for i in range(1, len(out) - 1):
        r = rng.random()
        if r < mutate_rate:
            x = rng.randrange(-50000, 50000)
            y = rng.randrange(-5000, 5000)
            z = rng.randrange(-50000, 50000)
            p = out[i]
            idx = p.find(b'<position ')
            end = p.find(b'/>', idx)
            out[i] = p[:idx] + f'<position x="{x}.987" y="{y}.654" z="{z}.321"'.encode() + p[end:]
        elif r < mutate_rate + 0.005:
            out[i] = b''
        elif r < mutate_rate + 0.01:
            out[i] = out[i] + f'<component class="ship_s" macro="new_{i}" id="[0x{i + 9000000:x}]" owner="player"/>\n'.encode()
    if insert_big and len(out) > 100:
        # Insert a >100 KiB block in the middle to exercise the lazy global anchor index resync!
        big_insert = b''.join(
            f'<logbook entry="{j}" text="sector_trade_update_{j:06d}" credits="{j * 123}"/>\n'.encode()
            for j in range(1800)
        )
        out.insert(len(out) // 2, big_insert)
    return out


def _write_gz(path, xml_bytes, level=1):
    writer = milestone.gz_writer(path, level)
    for line in xml_bytes.splitlines(keepends=True):
        writer.write(line)
    writer.close()
    return Path(path)


def _sha(path):
    return hashlib.sha256(Path(path).read_bytes()).hexdigest()


def _addr(slot):
    return ('127.0.0.1', 51000 + slot)


def _state5(slot, tick, clients=2, epoch=1):
    clock = struct.pack('>d', tick / 30.0).hex()
    return f'NGSTATE|5|{TOKEN}|{slot}|{tick}|{clock}|{clock}|{"a" * 64}|{clients}|{epoch}|'.encode('ascii')


class FastEndSessionTests(unittest.TestCase):
    """Tests for cutting resync.end_session_ms from flat 2.04 s to ~0.1 s while keeping slow-peer fallback."""

    def test_monitor_poll_interval_accelerates_only_during_resync(self):
        self.assertEqual(session.monitor_poll_interval(None), session.MONITOR_POLL_S)
        play_host = types.SimpleNamespace(role='host', phase='play', seen_word=None)
        self.assertEqual(session.monitor_poll_interval(play_host), session.MONITOR_POLL_S)
        for phase in ('saving', 'ending', 'restart'):
            w = types.SimpleNamespace(role='host', phase=phase, seen_word=None)
            self.assertEqual(session.monitor_poll_interval(w), session.MONITOR_RESYNC_POLL_S)
        join_saving = types.SimpleNamespace(role='join', phase='play', seen_word='1')
        self.assertEqual(session.monitor_poll_interval(join_saving), session.MONITOR_RESYNC_POLL_S)
        join_play = types.SimpleNamespace(role='join', phase='play', seen_word=None)
        self.assertEqual(session.monitor_poll_interval(join_play), session.MONITOR_POLL_S)

    def test_monitor_play_real_wall_clock_fast_end_under_half_second(self):
        """Real time.sleep in monitor_play: once told_end fires and client/relay end, end_session_ms is ~0.1s, not 2.04s."""
        from lockstep.launcher import profile

        class LiveProc:
            pid, returncode = 99, None

            def poll(self):
                return self.returncode

        with tempfile.TemporaryDirectory() as tmp:
            run_dir = Path(tmp) / 'run'
            docs = Path(tmp) / 'docs'
            run_dir.mkdir()
            pid = profile.PROFILES[0]
            (docs / str(pid)).mkdir(parents=True)
            client_log = docs / str(pid) / 'x4ls-c1.log'
            client_log.write_text('', encoding='utf-8')
            relay_log = run_dir / 'relay.log'
            relay_log.write_text('', encoding='utf-8')
            # Create a ready desync save in run_dir/saves/player so Watch transitions saving -> ending immediately.
            from lockstep.launcher import savedgames
            saves_dir = run_dir / 'saves' / 'player'
            saves_dir.mkdir(parents=True)
            save_file = saves_dir / 'desync-t500.xml.gz'
            save_file.write_bytes(gzip.compress(b'<savegame/>', compresslevel=1))
            (saves_dir / 'desync-t500.json').write_text(json.dumps({
                'format': savedgames.SIDECAR_FORMAT, 'kind': 'player', 'sha256': _sha(save_file),
                'file': save_file.name, 'name': 'desync-t500', 'milestone': None, 'tick': 500,
                'collected': '2026-12-23 00:00:00', 'verified': True, 'prepared': True,
                'session': {'players': 2, 'mode': 'coop', 'base_start': 'x4ep1_gamestart_terran1'},
                'recipe': {'kind': 'x4ls-play-recipe', 'open': [], 'players': 2},
                'names': {'2': 'Bea'}, 'save_name': 'desync',
                'game': {'id': 'cfefc0bc21689f00', 'name': 'PerfTest', 'tick_hz': 30, 'slot': 1},
                'slots': {'1': {'player': '0000000000015416', 'ship': '000000000001540e', 'walking': False},
                          '2': {'player': '000000000016f8f6', 'ship': '0000000000044871', 'walking': False}},
            }), encoding='utf-8')

            def tell(word):
                if word.startswith('2'):
                    # Simulate X4 + relay reacting in 40 ms after told_end.
                    def _finish():
                        time.sleep(0.04)
                        with client_log.open('a', encoding='utf-8') as f:
                            f.write('[X4LAN] RESYNC_END_SEEN slot=1 where=- at=500\n'
                                    '[X4LAN] NATIVE_GATE SESSION_ENDED slot=p1 cause=resync reason=0 tick=500\n')
                        with relay_log.open('a', encoding='utf-8') as f:
                            f.write('NATIVE_GATE RESYNC_END tick=500 after_s=0 why=left at=2026-12-23T00:00:00Z\n')
                    threading.Thread(target=_finish, daemon=True).start()
                return True

            logs = []
            watch = rejoin.Watch('host', run_dir, 0, logs.append, tell=tell, where=lambda: '2:-', own_relay=True)
            watch.phase = 'saving'
            watch.since = time.time()
            watch.before = 100
            watch.manual = False

            o = session.Options(clients=1, overlay=Path(tmp), tick_hz=30, play=True, close_when_over=True, timeout=10)
            o.rejoin = watch
            o.client_hook = watch.client_line
            o.relay_hook = watch.relay_line

            perf_records = []
            orig_record = perflog.record

            def capture(stage, name, ms, **extra):
                perf_records.append((stage, name, ms, extra))
                return orig_record(stage, name, ms, **extra)

            with mock.patch.object(profile, 'documents', lambda: docs), \
                    mock.patch.object(perflog, 'record', capture):
                t0 = time.monotonic()
                result = session.monitor_play(o, run_dir, None, [(1, pid, LiveProc())], logs.append)
                wall_s = time.monotonic() - t0

            self.assertEqual(result['ended'], 'restart after a desync')
            end_rows = [r for r in perf_records if r[0] == 'resync' and r[1] == 'end_session_ms']
            self.assertEqual(len(end_rows), 1)
            # Previously a flat 2.04 s; now finishes in ~0.1–0.3 s!
            self.assertLess(end_rows[0][2], 600.0, f'end_session_ms stayed slow: {end_rows[0][2]:.1f} ms')
            self.assertLess(wall_s, 1.0, f'monitor_play wall time was {wall_s:.2f} s')

    def test_relay_ends_immediately_on_last_ngleave_and_falls_back_on_stalled_peer(self):
        """Relay emits RESYNC_END immediately on the last NGLEAVE (no poll wait), and still enforces timeout on stall."""
        self.assertLessEqual(relay.CONTROL_POLL_S, 0.15)
        self.assertLessEqual(relay.RESYNC_SYNC_EVERY_S, 0.25)

        b = adaptive.AdaptiveBarrier(TOKEN, clients=2, hold_tick=10**6, tick_hz=30, stall_drop_ms=15000)
        b.peers = {1: _addr(1), 2: _addr(2)}
        b.compared = 5
        b.released = 5

        out = b.resync_word('2:-', 100.0)
        self.assertEqual(len(out), 2)
        self.assertIsNone(b.failed)

        # Slot 1 leaves: slot 2 still active -> not ended yet.
        b.receive(f'NGLEAVE|1|{TOKEN}|1|1'.encode('ascii'), _addr(1), 100.05)
        self.assertIsNone(b.failed)

        # While ending, sync_packets resends at RESYNC_SYNC_EVERY_S ONLY to slot 2 (slot 1 already left).
        b.sync_at = 100.0
        self.assertEqual(b.sync_packets(100.1), [])
        resends = b.sync_packets(100.25)
        self.assertEqual([dest for dest, _ in resends], [_addr(2)])

        # Slot 2 leaves: RESYNC_END emitted IMMEDIATELY inside receive() without waiting for poll()!
        b.receive(f'NGLEAVE|1|{TOKEN}|2|1'.encode('ascii'), _addr(2), 100.30)
        self.assertEqual(b.failed, 'resync_tick_5')
        notices = b.take_notices()
        self.assertTrue(any(n.startswith('NATIVE_GATE RESYNC_END ') and ' why=left ' in n for n in notices), notices)

        # If all slots already left before resync_word('2:...'), resync_word ends immediately too.
        b_done = adaptive.AdaptiveBarrier(TOKEN, clients=2, hold_tick=10**6, tick_hz=30, stall_drop_ms=15000)
        b_done.peers = {1: _addr(1), 2: _addr(2)}
        b_done.left = {1: 1, 2: 1}
        b_done.released = 10
        b_done.resync_word('2:-', 200.0)
        self.assertEqual(b_done.failed, 'resync_tick_10')

        # Fallback ceiling when slot 2 stalls and never leaves.
        b_stall = adaptive.AdaptiveBarrier(TOKEN, clients=2, hold_tick=10**6, tick_hz=30, stall_drop_ms=15000)
        b_stall.peers = {1: _addr(1), 2: _addr(2)}
        b_stall.released = 7
        b_stall.resync_word('2:-', 300.0)
        b_stall.receive(f'NGLEAVE|1|{TOKEN}|1|1'.encode('ascii'), _addr(1), 300.1)
        self.assertFalse(b_stall.resync_due(300.0 + relay.RESYNC_END_S - 0.5))
        self.assertTrue(b_stall.resync_due(300.0 + relay.RESYNC_END_S + 0.1))
        self.assertTrue(any(' why=time ' in n for n in b_stall.take_notices() if n.startswith('NATIVE_GATE RESYNC_END ')))


class SaveDeltaPackTests(unittest.TestCase):
    """Tests for x4mp-save-delta-1 byte-for-byte identity, compression ratio, cross-zlib, and error handling."""

    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.root = Path(self.tmp.name)
        self.parts_a = _make_xml_parts(4000, seed=11)
        self.xml_a = b''.join(self.parts_a)
        self.parts_b = _mutate_xml_parts(self.parts_a, seed=77, mutate_rate=0.04, insert_big=True)
        self.xml_b = b''.join(self.parts_b)
        self.base_save = _write_gz(self.root / 'base.xml.gz', self.xml_a, level=1)
        self.new_save = _write_gz(self.root / 'new.xml.gz', self.xml_b, level=1)

    def tearDown(self):
        self.tmp.cleanup()

    def test_delta_roundtrip_byte_for_byte_identity_and_size_win(self):
        # 1. Typical resync mutations (4% edited + 0.5% deleted + 0.5% inserted): dramatic size win (<20% of full pack!)
        parts_small = _mutate_xml_parts(self.parts_a, seed=77, mutate_rate=0.04, insert_big=False)
        small_new = _write_gz(self.root / 'small-new.xml.gz', b''.join(parts_small), level=1)
        full_small = self.root / 'full-small.pack'
        delta_small = self.root / 'delta-small.pack'
        out_small = self.root / 'reconstructed-small.xml.gz'

        savepack.pack(small_new, full_small)
        hdr_small = savepack.pack_delta(small_new, self.base_save, delta_small)
        self.assertEqual(hdr_small['format'], savepack.DELTA_FORMAT)
        self.assertTrue(savepack.is_pack(delta_small))
        self.assertTrue(savepack.is_delta(delta_small))
        self.assertFalse(savepack.is_delta(full_small))
        self.assertEqual(hdr_small['base_sha256'], _sha(self.base_save))
        self.assertEqual(hdr_small['sha256'], _sha(small_new))
        self.assertLess(delta_small.stat().st_size, full_small.stat().st_size * 0.25)

        seen_progress = []
        savepack.unpack_delta(delta_small, self.base_save, out_small, expect_sha=_sha(small_new),
                              progress=seen_progress.append)
        self.assertEqual(_sha(out_small), _sha(small_new))
        self.assertEqual(out_small.read_bytes(), small_new.read_bytes())
        self.assertTrue(seen_progress and seen_progress[-1] == 1.0)

        # 2. Large >100 KiB mid-file insertion (exercises lazy global anchor index resync!) still beats full pack!
        full_big = self.root / 'full-big.pack'
        delta_big = self.root / 'delta-big.pack'
        out_big = self.root / 'reconstructed-big.xml.gz'
        savepack.pack(self.new_save, full_big)
        savepack.pack_delta(self.new_save, self.base_save, delta_big)
        self.assertLess(delta_big.stat().st_size, full_big.stat().st_size * 0.65)
        savepack.unpack_delta(delta_big, self.base_save, out_big, expect_sha=_sha(self.new_save))
        self.assertEqual(_sha(out_big), _sha(self.new_save))

    def test_packjob_uses_delta_when_similar_and_falls_back_to_full_when_unrelated(self):
        # Similar base -> produces delta pack
        parts_small = _mutate_xml_parts(self.parts_a, seed=77, mutate_rate=0.04, insert_big=False)
        small_new = _write_gz(self.root / 'job-small-new.xml.gz', b''.join(parts_small), level=1)
        job_delta = savepack.PackJob(small_new, self.root / 'job-delta.pack', base=self.base_save)
        path, hdr = job_delta.wait(every=0.01)
        self.assertEqual(hdr['format'], savepack.DELTA_FORMAT)
        self.assertTrue(savepack.is_delta(path))

        # Completely unrelated base (different universe structure & IDs) -> aborts delta & falls back to full pack!
        rng = random.Random(9999)
        unrelated_xml = b''.join(
            f'<station_record uid="{k:08x}" sector="s{rng.randrange(1000)}" ware="w{rng.randrange(999999)}" '
            f'qty="{rng.randrange(1 << 20)}" hash="{rng.randrange(1 << 48):012x}"/>\n'.encode()
            for k in range(12000)
        )
        unrelated_save = _write_gz(self.root / 'unrelated.xml.gz', unrelated_xml, level=1)
        job_full = savepack.PackJob(self.new_save, self.root / 'job-full.pack', base=unrelated_save)
        path2, hdr2 = job_full.wait(every=0.01)
        self.assertEqual(hdr2['format'], savepack.HEADER_FORMAT)
        self.assertFalse(savepack.is_delta(path2))
        out = self.root / 'job-full-out.xml.gz'
        savepack.unpack(path2, out, expect_sha=_sha(self.new_save))
        self.assertEqual(_sha(out), _sha(self.new_save))

        # Corrupt/non-gzip base -> falls back cleanly to full pack without failing the job!
        bad_base = self.root / 'bad-base.xml.gz'
        bad_base.write_bytes(b'not a gzip save at all')
        job_bad = savepack.PackJob(self.new_save, self.root / 'job-badbase.pack', base=bad_base)
        path3, hdr3 = job_bad.wait(every=0.01)
        self.assertEqual(hdr3['format'], savepack.HEADER_FORMAT)

    def test_delta_unpack_cross_platform_zlib_and_wrong_base_refusal(self):
        delta_pack = self.root / 'delta.pack'
        savepack.pack_delta(self.new_save, self.base_save, delta_pack)

        # Base save compressed at a different gzip level (same XML!) still reconstructs cleanly!
        alt_base = _write_gz(self.root / 'alt-base.xml.gz', self.xml_a, level=6)
        self.assertNotEqual(_sha(alt_base), _sha(self.base_save))
        out = self.root / 'cross-base-out.xml.gz'
        savepack.unpack_delta(delta_pack, alt_base, out, expect_sha=_sha(self.new_save))
        self.assertEqual(_sha(out), _sha(self.new_save))

        # Simulated different zlib runtime on joiner with allow_other_zlib=True verifies XML identity.
        orig_deflater = savepack.deflater
        out_other = self.root / 'other-zlib-out.xml.gz'
        with mock.patch.object(savepack.zlib, 'ZLIB_RUNTIME_VERSION', '1.3.1.zlib-ng'), \
                mock.patch.object(savepack, 'deflater', lambda _lvl: orig_deflater(6)):
            with self.assertRaises(savepack.PackError):
                savepack.unpack_delta(delta_pack, alt_base, out_other, expect_sha=_sha(self.new_save))
            savepack.unpack_delta(delta_pack, alt_base, out_other, expect_sha=_sha(self.new_save), allow_other_zlib=True)
        self.assertEqual(gzip.decompress(out_other.read_bytes()), self.xml_b)

        # Wrong base save raises DeltaBaseError cleanly and leaves no output file.
        wrong_base = _write_gz(self.root / 'wrong.xml.gz', b'<savegame><other/></savegame>\n', level=1)
        bad_out = self.root / 'should-not-exist.xml.gz'
        with self.assertRaises(savepack.DeltaBaseError):
            savepack.unpack_delta(delta_pack, wrong_base, bad_out, expect_sha=_sha(self.new_save))
        self.assertFalse(bad_out.exists())

        # Plain unpack() refuses delta pack with clear PackError.
        with self.assertRaises(savepack.PackError):
            savepack.unpack(delta_pack, bad_out)
        self.assertFalse(bad_out.exists())


class HostJoinerDeltaFallbackIntegrationTests(MasterCase):
    """End-to-end MasterClient + REAL MasterServer test: delta happy path AND cold-joiner automatic full-save fallback!"""

    def setUp(self):
        super().setUp()
        self.work_tmp = tempfile.TemporaryDirectory()
        self.addCleanup(self.work_tmp.cleanup)
        self.root = Path(self.work_tmp.name)
        self.client = masterclient.MasterClient(f'http://127.0.0.1:{self.port}', timeout=5)
        self.parts_a = _make_xml_parts(2500, seed=21)
        self.xml_a = b''.join(self.parts_a)
        self.parts_b = _mutate_xml_parts(self.parts_a, seed=88, mutate_rate=0.03)
        self.xml_b = b''.join(self.parts_b)
        self.base_save = _write_gz(self.root / 'base.xml.gz', self.xml_a, level=1)
        self.new_save = _write_gz(self.root / 'new.xml.gz', self.xml_b, level=1)
        self.base_sha = _sha(self.base_save)
        self.new_sha = _sha(self.new_save)

    def _make_kit(self, name, with_base=False):
        sessions_dir = self.root / name / 'sessions'
        sessions_dir.mkdir(parents=True, exist_ok=True)
        if with_base:
            prev = sessions_dir / 'joined-prev'
            prev.mkdir()
            (prev / netkit.SESSION_SAVE).write_bytes(self.base_save.read_bytes())
            (prev / netkit.RECIPE).write_text(json.dumps({'snapshot_sha': self.base_sha}), encoding='utf-8')
        return types.SimpleNamespace(sessions=sessions_dir)

    def _make_join_job(self, kit):
        logs = []
        j = netjoin.JoinJob.__new__(netjoin.JoinJob)
        j.flow = types.SimpleNamespace(
            log=logs.append,
            config=types.SimpleNamespace(kit=kit, rejoin=None),
            net={'masterclient': masterclient},
        )
        j.show = lambda *a, **kw: None
        j.progress = lambda *a, **kw: None
        j.check = lambda: None
        j.sleep = lambda s: time.sleep(min(s, 0.02))
        j.logs = logs
        return j

    def test_returning_joiner_reconstructs_delta_and_cold_joiner_auto_falls_back_to_full(self):
        # Host creates game on the REAL MasterServer and uploads a delta pack under session-save.xml.gz!
        game = self.client.create_game('Resync Test', False, RELEASE, 3, self.new_sha)
        delta_path = self.root / 'upload-delta.pack'
        savepack.pack_delta(self.new_save, self.base_save, delta_path)
        delta_ans = self.client.upload(game['game_id'], game['secret'], netkit.SESSION_SAVE, delta_path)

        # 1. Returning joiner HAS base save in kit.sessions -> unpacks delta directly, exact SHA-256!
        j1_joined = self.client.join(game['game_id'], RELEASE, code=game['code'])
        j1 = self._make_join_job(self._make_kit('joiner1', with_base=True))
        j1_folder = self.root / 'j1-dest'
        j1_folder.mkdir()
        j1_game = {'game_id': game['game_id'], 'ticket': j1_joined['ticket']}
        own1 = {'sha256': self.new_sha, 'size': 0}
        dl_bytes = j1.packed_save(self.client, j1_game, j1_folder, dict(delta_ans), own1, lambda *a: None)
        self.assertEqual(dl_bytes, delta_ans['size'])
        self.assertTrue(j1_game.get('used_delta'))
        self.assertEqual(_sha(j1_folder / netkit.SESSION_SAVE), self.new_sha)

        # 2. Cold joiner LACKS base save -> sends need_full step -> host uploads full pack -> cold joiner finishes!
        j2_joined = self.client.join(game['game_id'], RELEASE, code=game['code'])
        j2 = self._make_join_job(self._make_kit('joiner2', with_base=False))
        j2.DELTA_FALLBACK_WAIT_S = 10
        j2_folder = self.root / 'j2-dest'
        j2_folder.mkdir()
        j2_game = {'game_id': game['game_id'], 'ticket': j2_joined['ticket']}
        own2 = {'sha256': self.new_sha, 'size': 0}

        # Background host thread polls real master lobby, sees need_full step, and runs HostJob.upload_full_fallback!
        host_logs = []
        host_job = nethost.HostJob.__new__(nethost.HostJob)
        host_job.flow = types.SimpleNamespace(
            log=host_logs.append,
            config=types.SimpleNamespace(kit=self._make_kit('host', with_base=True)),
            net={'masterclient': masterclient},
            backend=types.SimpleNamespace(work_folder=lambda: self.root / 'host-work'),
        )
        host_job.cleanups = []
        host_job.check = lambda: None
        host_files = types.SimpleNamespace(snapshot=self.new_save, sha256=self.new_sha)
        host_game = {'game_id': game['game_id'], 'secret': game['secret'], 'delta_pack': True, 'full_uploaded': False}
        host_done = threading.Event()

        def _host_watch():
            deadline = time.monotonic() + 10
            while time.monotonic() < deadline and not host_done.is_set():
                ans = self.client.lobby(game['game_id'], game['host_ticket'], since=0, wait=0)
                need = [row for row in ans.get('players') or ()
                        if not row.get('host') and str(((row.get('step') or {}).get('why') or '')).startswith(nethost.NEED_FULL_PREFIX)]
                if need:
                    with mock.patch.object(nethost, 'PACK_OVER', 1024):
                        host_job.upload_full_fallback(self.client, host_game, host_files)
                    host_done.set()
                    return
                time.sleep(0.05)

        t = threading.Thread(target=_host_watch, daemon=True)
        t.start()
        try:
            dl_bytes2 = j2.packed_save(self.client, j2_game, j2_folder, dict(delta_ans), own2, lambda *a: None)
        finally:
            t.join(10)

        self.assertTrue(host_done.is_set(), host_logs)
        self.assertTrue(host_game['full_uploaded'])
        self.assertFalse(j2_game.get('used_delta', False))
        self.assertGreater(dl_bytes2, delta_ans['size'])
        self.assertEqual(_sha(j2_folder / netkit.SESSION_SAVE), self.new_sha)

    def test_delta_base_respects_resync_flag_env_switch_and_open_slots(self):
        j = nethost.HostJob.__new__(nethost.HostJob)
        kit = self._make_kit('host-gate', with_base=True)
        j.flow = types.SimpleNamespace(
            config=types.SimpleNamespace(
                kit=kit,
                rejoin={'game_id': 'a' * 16, 'base_save': str(self.base_save), 'base_save_sha256': self.base_sha},
            )
        )
        files_closed = types.SimpleNamespace(snapshot=self.new_save, recipe={'open': []})
        files_open = types.SimpleNamespace(snapshot=self.new_save, recipe={'open': [3]})

        self.assertEqual(j.delta_base(files_closed), self.base_save)
        self.assertIsNone(j.delta_base(files_open))   # drop-in games stay full-pack
        with mock.patch.dict(os.environ, {'X4MP_SAVE_DELTA': '0'}):
            self.assertIsNone(j.delta_base(files_closed))
        j.flow.config.rejoin = None
        self.assertIsNone(j.delta_base(files_closed))  # first start (non-resync) stays full-pack


class TransportAndProbePerfTests(unittest.TestCase):
    """Tests for HTTP/TCP buffer tuning, single-pass download SHA-256, fast NAT/probe, and concurrent site pings."""

    def test_masterclient_single_pass_download_sha256_and_large_blocksize(self):
        self.assertGreaterEqual(masterclient.UPLOAD_BLOCKSIZE, 256 * 1024)
        self.assertGreaterEqual(masterclient.RECV_BUFFER, 4 * 1024 * 1024)
        self.assertGreaterEqual(masterclient.CHUNK, 256 * 1024)

        master = FakeMaster()
        self.addCleanup(master.close)
        client = masterclient.MasterClient(master.base_url, timeout=5)
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            data = os.urandom(350_000)
            sha_hex = hashlib.sha256(data).hexdigest()
            src = root / 'payload.bin'
            src.write_bytes(data)
            game = client.create_game('Buf Test', False, '0.29.0-test', 2, sha_hex)
            # Precomputed sha256 skips _file_sha256 on upload.
            with mock.patch.object(masterclient, '_file_sha256', side_effect=AssertionError('should not rehash upload')):
                ans = client.upload(game['game_id'], game['secret'], 'session-save.xml.gz', src, sha256=sha_hex)
            self.assertEqual(ans['sha256'], sha_hex)

            joined = client.join(game['game_id'], '0.29.0-test', code=game['code'])
            dest = root / 'dl.bin'
            # Fresh download computes SHA-256 inline in _copy without calling _file_sha256(part)!
            with mock.patch.object(masterclient, '_file_sha256', side_effect=AssertionError('should not rehash fresh download')):
                client.download(game['game_id'], joined['ticket'], 'session-save.xml.gz', dest, sha_hex, len(data))
            self.assertEqual(dest.read_bytes(), data)

    def test_nat_closed_router_probe_drains_immediately_and_pcp_short_circuits_with_upnp(self):
        # 1. After a slow TCP failure (>= 0.4 s), reachable() drains UDP immediately (0 ms extra sleep).
        class SlowFailClient:
            def probe(self, udp_port, tcp_port, nonce):
                time.sleep(0.42)
                return {'tcp': False, 'ip': '203.0.113.5'}

        t0 = time.perf_counter()
        with socket.socket(socket.AF_INET, socket.SOCK_DGRAM) as u, socket.socket(socket.AF_INET, socket.SOCK_STREAM) as s:
            u.bind(('127.0.0.1', 0))
            s.bind(('127.0.0.1', 0))
            up, tp = u.getsockname()[1], s.getsockname()[1]
        res = nat.reachable(SlowFailClient(), up, tp, timeout=4.0, bind='127.0.0.1')
        elapsed = time.perf_counter() - t0
        self.assertEqual(res, {'tcp': False, 'udp': False, 'ip': '203.0.113.5'})
        self.assertLess(elapsed, 0.55)

        # 2. Silent PCP + responsive UPnP IGD short-circuits PCP to ~0.45 s instead of full 1.5 s timeout.
        pcp_silent = nat_fake_gateway.FakePcp('silent')
        self.addCleanup(pcp_silent.close)
        igd = nat_fake_gateway.FakeIgd('grant')
        self.addCleanup(igd.close)
        reasons = []
        t0 = time.perf_counter()
        mapping = nat.map_ports(47000, 47001, lease=600, timeout=1.5,
                                gateway=pcp_silent.address, ssdp=igd.ssdp_address,
                                interfaces=('127.0.0.1',), state_file=None, reasons=reasons)
        elapsed = time.perf_counter() - t0
        self.assertIsNotNone(mapping)
        self.assertEqual(mapping.method, 'upnp')
        self.assertLess(elapsed, 1.0)
        self.assertEqual(reasons[0], 'pcp: no_reply')
        mapping.release()

    def test_site_pings_runs_concurrently(self):
        class FakeClient:
            def health_seen(self):
                return {'relay_sites': [
                    {'region': 'eu', 'host': '127.0.0.1', 'echo_port': 47101},
                    {'region': 'us', 'host': '127.0.0.1', 'echo_port': 47102},
                    {'region': 'ap', 'host': '127.0.0.1', 'echo_port': 47103},
                    {'region': 'sa', 'host': '127.0.0.1', 'echo_port': 47104},
                ]}

            def health(self):
                return self.health_seen()

            def echo_address(self):
                return ('127.0.0.1', 47101)

        class SlowNat:
            def public_endpoint(self, host, echo_port=47101):
                time.sleep(0.25)
                return ('127.0.0.1', echo_port, float(echo_port - 47080))

        t0 = time.perf_counter()
        pings = netplay.site_pings(FakeClient(), {'nat': SlowNat()})
        elapsed = time.perf_counter() - t0
        self.assertEqual(pings, {'eu': 21, 'us': 22, 'ap': 23, 'sa': 24})
        # 4 sites x 0.25 s sequentially would be >= 1.0 s; concurrent finishes in ~0.25–0.45 s!
        self.assertLess(elapsed, 0.70)


if __name__ == '__main__':
    unittest.main()
