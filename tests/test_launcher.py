import hashlib
import json
import os
from pathlib import Path
import re
import sys
import tempfile
import unittest
from native_text import code, module  # noqa: E402
from unittest import mock

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / 'src'))
from lockstep.launcher import extension, game, profile, report, session  # noqa: E402


def symlink_junction(target, link):
    if os.name == 'nt':
        game._junction(target, link)  # real junction: symlinks need a privilege on Windows
    else:
        os.symlink(target, link, target_is_directory=True)


def write_overlay(path, config='X4LAN_CONFIG.port = @X4LANE_PORT@\nX4LAN_CONFIG.token = "@X4LANE_TOKEN@"\n'
                                'X4LAN_CONFIG.slot = "@X4LANE_SLOT@"\nX4LAN_CONFIG.native_gate_clients = @X4LANE_CLIENTS@\n'):
    files = {'ui/native_gate_probe.lua': 'print(1)\n', 'native/x4lan_gate_64.dll': 'MZ', 'md/battle.xml': '<mdscript/>',
             'ui.xml.files': 'ui/native_gate_probe.lua\n', 'ui/config.lua.append': config}
    for name, text in files.items():
        (path / name).parent.mkdir(parents=True, exist_ok=True)
        (path / name).write_text(text)
    manifest = {name: hashlib.sha256((path / name).read_bytes()).hexdigest() for name in files}
    (path / 'x4lane-manifest.json').write_text(json.dumps(manifest))


class Extension(unittest.TestCase):
    def test_compose_substitutes_slot_port_token_clients_and_generates_base(self):
        with tempfile.TemporaryDirectory() as tmp:
            tmp = Path(tmp)
            write_overlay(tmp / 'overlay')
            target = extension.compose(tmp / 'overlay', tmp / 'ext', 2, 50123, 'a' * 32, 3)
            config = (target / 'ui/config.lua').read_text()
            self.assertTrue(config.startswith('X4LAN_CONFIG = {enabled = false}\n'))
            for expected in ('port = 50123', 'token = "' + 'a' * 32 + '"', 'slot = "p2"', 'native_gate_clients = 3'):
                self.assertIn(expected, config)
            ui = (target / 'ui.xml').read_text()
            self.assertLess(ui.index('ui/config.lua'), ui.index('ui/native_gate_probe.lua'))
            self.assertIn('id="x4_lan_lab"', (target / 'content.xml').read_text())
            self.assertTrue((target / 'native/x4lan_gate_64.dll').is_file())
            self.assertTrue((target / 'ui/sha256.lua').is_file())
            self.assertTrue((target / 'libraries/factions.xml').is_file())
            self.assertLess(ui.index('ui/sha256.lua'), ui.index('ui/native_gate_probe.lua'))
            for leftover in ('x4lane-manifest.json', 'ui.xml.files', 'ui/config.lua.append'):
                self.assertFalse((target / leftover).exists())

    def test_an_overlay_with_start_stories_loads_after_the_stock_extensions(self):
        # A session's start stories (x4ls new-session --story K) patch stock extensions' start scripts: X4 applies a patch
        # of an extension that is loaded before ours. Any other overlay keeps the plain header (no loading order changes).
        with tempfile.TemporaryDirectory() as tmp:
            tmp = Path(tmp)
            write_overlay(tmp / 'plain')
            # X4MP_HOST_ONE_ORDER=0 (host-fast): the plain header; the default (one order) loads every overlay after them
            with mock.patch.dict(os.environ, {extension.ONE_ORDER_ENV: '0'}):
                plain = extension.compose(tmp / 'plain', tmp / 'a', 1, 50123, 'a' * 32, 2)
            self.assertNotIn('ego_dlc_', (plain / 'content.xml').read_text())
            with mock.patch.dict(os.environ, {extension.ONE_ORDER_ENV: '1'}):
                ordered = extension.compose(tmp / 'plain', tmp / 'a2', 1, 50123, 'a' * 32, 2)
            self.assertIn('<dependency id="ego_dlc_split" version="100" optional="true" />',
                          (ordered / 'content.xml').read_text())
            write_overlay(tmp / 'story')
            files = {'md/x4lan_story.xml': '<mdscript name="X4LAN_Story"/>', 'extensions/ego_dlc_terran/md/gs_terran1.xml': '<diff/>'}
            manifest = json.loads((tmp / 'story/x4lane-manifest.json').read_text())
            for name, text in files.items():
                (tmp / 'story' / name).parent.mkdir(parents=True, exist_ok=True)
                (tmp / 'story' / name).write_text(text)
                manifest[name] = hashlib.sha256(text.encode()).hexdigest()
            (tmp / 'story/x4lane-manifest.json').write_text(json.dumps(manifest))
            story = extension.compose(tmp / 'story', tmp / 'b', 1, 50123, 'a' * 32, 2)
            content = (story / 'content.xml').read_text()
            for name in ('ego_dlc_split', 'ego_dlc_terran', 'ego_dlc_pirate', 'ego_dlc_boron', 'ego_dlc_timelines', 'ego_dlc_mini_01',
                         'ego_dlc_mini_02'):
                self.assertIn(f'<dependency id="{name}" version="100" optional="true" />', content)
            self.assertEqual((story / 'extensions/ego_dlc_terran/md/gs_terran1.xml').read_text(), '<diff/>')   # the patch travels

    def test_capture_overlay_without_fixedtick_gets_autostart_first(self):
        sys.path.insert(0, str(ROOT / 'tools/dev'))
        from native_gate_scenarios import build_capture_overlay
        with tempfile.TemporaryDirectory() as tmp:
            tmp = Path(tmp)
            overlay = build_capture_overlay('custom_creative', None, tmp / 'cap')
            self.assertFalse((overlay / 'native').exists() and any((overlay / 'native').iterdir()))
            autostart = ROOT / 'src/lockstep/launcher/autostart.lua'
            target = extension.compose(overlay, tmp / 'ext', 1, 0, '0' * 32, 1, extra={'ui/x4ls_autostart.lua': autostart},
                                       config_tail='X4LAN_CONFIG.x4ls_autostart = "custom_creative"\n')
            config = (target / 'ui/config.lua').read_text()
            self.assertIn('native_gate_snapshot_fixed = false', config)
            self.assertIn('x4ls_autostart = "custom_creative"', config)
            ui = (target / 'ui.xml').read_text()
            self.assertLess(ui.index('ui/x4ls_autostart.lua'), ui.index('ui/native_gate_snapshot.lua'))

    def test_tampered_overlay_and_unknown_placeholder_are_refused(self):
        with tempfile.TemporaryDirectory() as tmp:
            tmp = Path(tmp)
            write_overlay(tmp / 'o1')
            (tmp / 'o1/ui/native_gate_probe.lua').write_text('changed')
            with self.assertRaisesRegex(SystemExit, 'differs from its manifest'):
                extension.compose(tmp / 'o1', tmp / 'e1', 1, 1, 'a' * 32, 2)
            write_overlay(tmp / 'o2', config='x = "@X4LANE_OTHER@"\n')
            with self.assertRaisesRegex(SystemExit, 'unknown @X4LANE_'):
                extension.compose(tmp / 'o2', tmp / 'e2', 1, 1, 'a' * 32, 2)


class Profiles(unittest.TestCase):
    def test_only_disposable_ids_and_fresh_windowed_config(self):
        with tempfile.TemporaryDirectory() as tmp:
            with self.assertRaisesRegex(SystemExit, 'not a disposable'):
                profile.prepare(63389028, [], root=tmp)
            stale = Path(tmp) / '45850/save/autosave_01.xml.gz'
            stale.parent.mkdir(parents=True)
            stale.write_text('old world')
            snap = Path(tmp) / 'snap.xml.gz'
            snap.write_bytes(b'snapshot')
            path = profile.prepare(45850, ['ego_dlc_split', 'x4_lan_lab'], 800, 600, snap, root=tmp)
            self.assertFalse(stale.exists())
            config = (path / 'config.xml').read_text()
            for key in ('<autosave>false', '<uisafemode>false', '<fullscreen>false', '<res_width>800'):
                self.assertIn(key, config)
            self.assertEqual((path / 'save' / profile.SNAPSHOT_SLOT).read_bytes(), b'snapshot')
            self.assertIn('id="x4_lan_lab" enabled="true"', (path / 'content.xml').read_text())
            self.assertIn('<borderless>false', config)
            # x4ls play --borderless: X4's borderless window (a resize of a sizable one reloads X4's UI in the session)
            path = profile.prepare(45850, ['x4_lan_lab'], 2560, 1440, snap, root=tmp, borderless=True)
            config = (path / 'config.xml').read_text()
            for key in ('<fullscreen>false', '<borderless>true', '<res_width>2560', '<res_height>1440'):
                self.assertIn(key, config)

    def test_read_only_folders_are_wiped_too(self):
        # A Documents that OneDrive backs up: its folders are read-only, and Windows refuses to remove a read-only folder
        # (the laptop's profile 45857 of 23 Nov). The wipe makes them writable and goes on.
        import stat
        with tempfile.TemporaryDirectory() as tmp:
            old = Path(tmp) / '45850'
            (old / 'save').mkdir(parents=True)
            (old / 'save' / 'autosave_01.xml.gz').write_text('old world')
            (old / 'uidata.xml').write_text('old')
            for folder in (old / 'save', old):
                os.chmod(folder, stat.S_IREAD | stat.S_IEXEC)
            try:
                path = profile.prepare(45850, ['x4_lan_lab'], root=tmp)
            finally:
                for folder in (old / 'save', old):
                    if folder.exists():
                        os.chmod(folder, stat.S_IREAD | stat.S_IWRITE | stat.S_IEXEC)
            self.assertFalse((path / 'save' / 'autosave_01.xml.gz').exists())
            self.assertFalse((path / 'uidata.xml').exists())
            self.assertTrue((path / 'config.xml').is_file())


class Unstage(unittest.TestCase):
    def test_the_staged_snapshot_is_removed_after_a_session_and_saves_stay(self):
        with tempfile.TemporaryDirectory() as tmp:
            snapshot = Path(tmp) / 'snap.xml.gz'
            snapshot.write_bytes(b'snapshot')
            pid = profile.PROFILES[0]
            path = profile.prepare(pid, ['ego_dlc_boron'], snapshot=snapshot, root=tmp)
            (path / 'save' / 'save_001.xml.gz').write_bytes(b'checkpoint')
            self.assertTrue(profile.unstage(pid, root=tmp))
            self.assertFalse((path / 'save' / profile.SNAPSHOT_SLOT).exists())
            self.assertTrue((path / 'save' / 'save_001.xml.gz').exists())
            self.assertFalse(profile.unstage(pid, root=tmp))


class UnstageEveryClient(unittest.TestCase):
    def test_run_unstages_each_client_in_its_collect_loop(self):
        """A merge once moved the call into the hot join branch: plain sessions left save_009 in b1/b2 (8 Nov)."""
        import inspect
        src = inspect.getsource(session.run)
        lines = src.splitlines()
        start = next(i for i, l in enumerate(lines) if l.strip() == 'for k, profile_id, _ in clients:'
                     and 'profile.collect(' in lines[i + 1])
        indent = len(lines[start]) - len(lines[start].lstrip())
        body = []
        for l in lines[start + 1:]:
            if l.strip() and len(l) - len(l.lstrip()) <= indent:
                break
            body.append(l)
        self.assertTrue(any('profile.unstage(profile_id)' in l for l in body), body)


class Views(unittest.TestCase):
    def test_view_links_game_and_removal_never_enters_links(self):
        with tempfile.TemporaryDirectory() as tmp:
            tmp = Path(tmp)
            install = tmp / 'game'
            (install / 'extensions/ego_dlc_split').mkdir(parents=True)
            (install / 'extensions/thirdparty_mod').mkdir()
            (install / 'aiscripts').mkdir()
            (install / 'aiscripts/keep.xml').write_text('k')
            (install / 'X4.exe').write_text('exe')
            view = game.create_view(install, tmp / 'lanes/c1', junction=symlink_junction)
            self.assertTrue(os.path.samefile(view / 'X4.exe', install / 'X4.exe'))
            self.assertEqual(game.dlc_ids(view), ['ego_dlc_split'])
            self.assertFalse((view / 'extensions/thirdparty_mod').exists())
            (view / 'extensions/x4_lan_lab').mkdir()
            game.remove_view(view)
            self.assertFalse(view.exists())
            self.assertEqual((install / 'aiscripts/keep.xml').read_text(), 'k')
            self.assertTrue((install / 'X4.exe').is_file())
            self.assertTrue((install / 'extensions/ego_dlc_split').is_dir())

    def test_removal_refuses_foreign_directory(self):
        with tempfile.TemporaryDirectory() as tmp:
            with self.assertRaisesRegex(SystemExit, 'not an x4ls view'):
                game.remove_view(tmp)

    def test_library_paths_parse_escaped_vdf(self):
        vdf = '"libraryfolders"\n{\n "0" { "path" "C:\\\\Program Files (x86)\\\\Steam" }\n "1" { "path" "F:\\\\SteamLibrary" } }'
        self.assertEqual([str(p) for p in game.library_paths(vdf)], ['C:\\Program Files (x86)\\Steam', 'F:\\SteamLibrary'])

    def test_pin_matches_gate_source(self):
        # Every build the launcher accepts is one the gate's generated table accepts, with the same size, SHA-256 and
        # numbers (both are written by tools/dev/x4_build_table.py), and X4 9.00 comes first (the build the sources name).
        table = (ROOT / 'src/native/engine/x4/build_table.h').read_text()
        gate = module(ROOT / 'src/native/engine/core/gate.c')
        self.assertIn('#define EXE_SHA (x4_builds[x4_build].sha256)', gate)
        self.assertIn(code('size.QuadPart!=x4_builds[x4_build].size'), code(gate))
        rows = re.findall(r'\{"([^"]+)",(\d+)u,(\d+)u,(\d+)ull,"([0-9a-f]{64})",0x([0-9a-f]{8})u,', table)
        self.assertEqual([(n, int(num), int(st), int(sz), sha, int(ts, 16)) for n, num, st, sz, sha, ts in rows],
                         [(b['name'], b['number'], b['steam'], b['size'], b['sha256'], b['timestamp']) for b in game.BUILDS])
        self.assertEqual((game.EXE_SIZE, game.EXE_SHA256), (55412768, '19750a6563889a970f434b5566eb396c6b2dc29ff814bd3e336f838176ad6891'))

    def test_exe_build_and_refusal(self):
        with tempfile.TemporaryDirectory() as tmp:
            exe = Path(tmp) / 'X4.exe'
            exe.write_bytes(b'\0' * 64)
            self.assertIsNone(game.exe_build(exe))
            with self.assertRaisesRegex(SystemExit, 'not the X4 build that is played'):
                game.verify_exe(tmp)
        old, new = (game.build_name(b) for b in game.BUILDS[:2])
        self.assertIsNone(game.build_refusal(new, new))
        self.assertIsNone(game.build_refusal(old, None))          # a launcher from before 2 Dec ran 9.00 only
        self.assertIsNone(game.build_refusal(None, new))          # a host that has no X4 of its own refuses nobody here
        self.assertIn('every player needs the same X4 build', game.build_refusal(new, None))
        self.assertIn('Steam build 23660954', game.build_refusal(new, old))


class Session(unittest.TestCase):
    def test_relay_command_and_log_patterns(self):
        o = session.Options(clients=3, overlay=Path('o'), snapshot=Path('s.xml.gz'), ticks=600, tick_hz=30, observe=True)
        cmd = session.relay_command(o, 5000, 'b' * 32, Path('run'))
        self.assertEqual(cmd[1], str(session.RELAY))
        for expected in (['--clients', '3'], ['--ticks', '600'], ['--tick-hz', '30']):
            self.assertIn(' '.join(expected), ' '.join(cmd))
        for flag in ('--relative-real', '--observe', '--input-journal'):
            self.assertIn(flag, cmd)
        with mock.patch.dict(os.environ, {'X4LS_NET_LOSS_SLOTS': '3=10'}):   # a test's bad line: never on a real network
            self.assertNotIn('--latency-loss-slot', session.relay_command(o, 5000, 'b' * 32, Path('run')))
            o.net_delay_ms = 150
            bad = session.relay_command(o, 5000, 'b' * 32, Path('run'))
            o.net_delay_ms = 0
        self.assertEqual(bad[bad.index('--latency-loss-slot') + 1], '3=10')
        self.assertTrue(session.RELAY.is_file())
        self.assertTrue(session.STOP_OK.search('[X4LAN] NATIVE_GATE STOP tick=600 reason=1 restored=1'))
        self.assertIsNone(session.FAIL.search('[X4LAN] NATIVE_GATE STOP tick=600 reason=1 restored=1'))
        self.assertTrue(session.FAIL.search('[X4LAN] NATIVE_GATE STOP tick=20 reason=91 restored=1'))
        self.assertTrue(session.FAIL.search('[X4LAN] NATIVE_GATE REFUSED exe'))
        # The defaults' loud warnings do not end a session; every other ERROR row does.
        self.assertIsNone(session.FAIL.search('[X4LAN] NATIVE_GATE ERROR DEGRADED status=FIND_ORDER unmapped=12 (+12) tick=1'))
        self.assertIsNone(session.FAIL.search('[X4LAN] NATIVE_GATE ERROR DEFAULT_SKIPPED key=native_gate_render_fps'))
        self.assertTrue(session.FAIL.search('[X4LAN] NATIVE_GATE ERROR CONFIG_REFUSED native_gate_x'))
        self.assertTrue(session.FAIL.search('[X4LAN] NATIVE_GATE ERROR frame: attempt to index nil'))
        with mock.patch.dict(os.environ, {'X4LS_GPU_MEMORY_MB': ''}):
            args = session.client_command(Path('v'), 45851, 2)
        self.assertEqual(args[1:3], ['-personalfolderid', '45851'])
        self.assertIn(f'-seed:{session.SESSION_SEED}', args)
        self.assertTrue(re.fullmatch(r'x4ls-c2\.log', args[-1]))
        self.assertNotIn('-gpumemorybudget', args)

    def test_gpu_memory_budget(self):
        # X4LS_GPU_MEMORY_MB (test only): -gpumemorybudget MB for every client, or per client
        with mock.patch.dict(os.environ, {'X4LS_GPU_MEMORY_MB': '1536'}):
            args = session.client_command(Path('v'), 45851, 2)
        self.assertEqual(args[args.index('-gpumemorybudget') + 1], '1536')
        self.assertEqual(args[-2:], ['-logfile', 'x4ls-c2.log'])
        self.assertEqual([session.gpu_memory_mb('2:1536,3:2048', k) for k in (1, 2, 3)], [None, 1536, 2048])
        self.assertIsNone(session.gpu_memory_mb('0', 1))
        self.assertIsNone(session.gpu_memory_mb(None, 1))
        with self.assertRaises(SystemExit):
            session.gpu_memory_mb('lots', 1)

    def test_full_speed_opts_a_client_out_of_power_throttling(self):
        import subprocess
        self.assertFalse(session.full_speed(None))
        child = subprocess.Popen([sys.executable, '-c', 'import time; time.sleep(5)'])
        try:
            if os.name == 'nt':
                self.assertTrue(session.full_speed(child))
                import ctypes
                from ctypes import wintypes

                class State(ctypes.Structure):
                    _fields_ = [('Version', wintypes.ULONG), ('ControlMask', wintypes.ULONG), ('StateMask', wintypes.ULONG)]
                got = State(1, 0, 0)
                getter = ctypes.WinDLL('kernel32').GetProcessInformation
                getter.argtypes = [wintypes.HANDLE, ctypes.c_int, ctypes.c_void_p, wintypes.DWORD]
                if getter(wintypes.HANDLE(int(child._handle)), 4, ctypes.byref(got), ctypes.sizeof(got)):
                    self.assertTrue(got.ControlMask & 1)        # execution speed controlled ...
                    self.assertFalse(got.StateMask & 1)         # ... and never throttled
            else:
                self.assertFalse(session.full_speed(child))
        finally:
            child.kill()
            child.wait()


class Play(unittest.TestCase):
    def test_relay_command_settings_and_log_tail(self):
        with tempfile.TemporaryDirectory() as tmp:
            overlay = Path(tmp) / 'o'
            write_overlay(overlay, 'X4LAN_CONFIG.native_gate_tick_hz = 30\nX4LAN_CONFIG.native_gate_lookahead = 1\n'
                                   'X4LAN_CONFIG.native_gate_pilot_window = {40,81040}\nX4LAN_CONFIG.port = @X4LANE_PORT@\n')
            self.assertEqual(session.play_settings(overlay), (1, 30, 81040))
            o = session.Options(clients=2, overlay=overlay, snapshot=Path('s.xml.gz'), ticks=81043, tick_hz=30, lookahead=1,
                                play=True, stall_drop_ms=15000)
            cmd = ' '.join(session.relay_command(o, 5000, 'b' * 32, Path('run')))
            for expected in ('--observe', '--keep-going', '--lookahead 1', '--stall-drop-ms 15000', '--ticks 81043', '--status-file'):
                self.assertIn(expected, cmd)
            self.assertNotIn('--keep-going', ' '.join(session.relay_command(session.Options(clients=2, overlay=overlay), 1, 'b' * 32,
                                                                            Path('run'))))
            log = Path(tmp) / 'x.log'
            tail = session.LogTail(log)
            self.assertEqual(tail.lines(), [])                   # not there yet
            log.write_bytes(b'one\r\ntw')
            self.assertEqual(tail.lines(), ['one'])
            with log.open('ab') as f:
                f.write(b'o\nthree\n')
            self.assertEqual(tail.lines(), ['two', 'three'])
            self.assertEqual(tail.lines(), [])

    def test_two_pcs_relay_tail_and_join_line(self):
        o = session.Options(clients=2, overlay=Path('o'), snapshot=Path('s.xml.gz'), ticks=900, tick_hz=30, lookahead=1, play=True,
                            stall_drop_ms=15000, remote_slots=(2,), bind='192.168.1.5', allow_from=('192.168.1.7',), port=47000)
        cmd = ' '.join(session.relay_command(o, 47000, 'b' * 32, Path('run')))
        self.assertIn('--bind 192.168.1.5 --allow-from 192.168.1.7,192.168.1.5', cmd)   # the host's own clients too
        tail = session.client_tail(1700000000, relay_host='192.168.1.5')
        self.assertIn('native_gate_arm_at = 1700000000', tail)
        self.assertIn("native_gate_relay_host = '192.168.1.5'", tail)
        self.assertNotIn('relay_host', session.client_tail(1700000000))
        with self.assertRaises(SystemExit):
            session.client_tail(relay_host='relay.example')
        remote = session.remote_config('203.0.113.9', 47000, 'b' * 32, 2, 2, 1700000000)
        self.assertEqual({k: remote[k] for k in ('relay_host', 'port', 'slot', 'clients', 'arm_at')},
                         {'relay_host': '203.0.113.9', 'port': 47000, 'slot': 'p2', 'clients': 2, 'arm_at': 1700000000})
        for expected in ('X4LAN_CONFIG.port = 47000\n', 'X4LAN_CONFIG.token = "' + 'b' * 32 + '"\n', 'X4LAN_CONFIG.slot = "p2"\n',
                         'X4LAN_CONFIG.native_gate_clients = 2\n', 'native_gate_arm_at = 1700000000\n',
                         "native_gate_relay_host = '203.0.113.9'\n"):
            self.assertIn(expected, remote['config'])
        line = session.join_command(o, '203.0.113.9', 47000, 'b' * 32, 2, 1700000000)
        self.assertIn('join --relay 203.0.113.9:47000 --token ' + 'b' * 32 + ' --slot 2 --clients 2 --arm-at 1700000000', line)
        for bad in (dict(port=0), dict(bind='127.0.0.1'), dict(allow_from=()), dict(remote_slots=(1,)), dict(public_host='x')):
            with self.subTest(bad=bad), self.assertRaises(SystemExit):
                session.run(session.Options(**{**o.__dict__, **bad, 'state': Path(tempfile.gettempdir()) / 'x4ls-none'}),
                            log=lambda *_: None)
        with self.assertRaises(SystemExit):   # a join checks its arguments before anything else
            session.join(session.JoinOptions(relay='relay.example:47000', token='b' * 32, slot=2, clients=2, arm_at=0,
                                             overlay=Path('o'), snapshot=Path('s')))

    def test_the_hosts_launcher_keeps_its_relay_while_the_others_save_after_the_host_left(self):
        """A netplay host (direct or LAN: the relay on this PC) whose X4 closed: the relay said HOST_LEFT, so the launcher
        waits for it (the others save and leave) until it stopped them; without HOST_LEFT, or after the relay is done, it
        returns as before."""
        class Proc:
            def __init__(self, pid):
                self.pid, self.returncode, self.alive = pid, None, True

            def poll(self):
                return None if self.alive else self.returncode

        for host_left_s, expect_waits in ((120.0, True), (0.0, False)):
            with self.subTest(host_left_s=host_left_s), tempfile.TemporaryDirectory() as tmp:
                run_dir, docs = Path(tmp) / 'run', Path(tmp) / 'docs'
                run_dir.mkdir()
                pid = profile.PROFILES[0]
                (docs / str(pid)).mkdir(parents=True)
                host, relay = Proc(11), Proc(99)
                (docs / str(pid) / 'x4ls-c1.log').write_text('')
                relay_log = run_dir / 'relay.log'
                relay_log.write_text('NATIVE_GATE tick=0 failure=none done=False\n')
                steps = {'n': 0}
                lines = ['NATIVE_GATE DROP slot=1 tick=500 waited_ms=0 remaining=2 at=x\n'
                         'NATIVE_GATE HOST_LEFT tick=500 remaining=2 ends_in_s=120 at=x\n']

                def sleep(_):
                    steps['n'] += 1
                    if steps['n'] == 1:
                        relay_log.write_text(relay_log.read_text() + lines[0])
                        host.alive, host.returncode = False, 0
                    elif steps['n'] == 4:   # the others saved and left: the relay stopped the session
                        relay_log.write_text(relay_log.read_text() + 'NATIVE_GATE tick=620 failure=adaptive_all_dropped_tick_620 done=False\n')
                    self.assertLess(steps['n'], 8, 'monitor_play ran past the end')
                said = []
                keep = session.time.sleep, profile.documents, session.tile
                session.time.sleep, profile.documents, session.tile = sleep, (lambda: docs), (lambda *a: 2)
                try:
                    o = session.Options(clients=1, overlay=Path(tmp), tick_hz=30, play=True, host_left_s=host_left_s)
                    result = session.monitor_play(o, run_dir, relay, [(1, pid, host)], said.append)
                finally:
                    session.time.sleep, profile.documents, session.tile = keep
                self.assertEqual(result['ended'], 'every X4 window closed')
                self.assertEqual(steps["n"], 4 if expect_waits else 1, said)
                self.assertEqual(any('the host left: this PC\'s relay serves the other players' in s for s in said), expect_waits)
                self.assertIn('NATIVE_GATE HOST_LEFT tick=500', (run_dir / 'desyncs.log').read_text())

    def test_a_hosts_ended_x4_that_nobody_waits_for_does_not_take_the_relay_with_it(self):
        """25 Dec (p65-apart1, --close-when-over alone, as the test rigs start it): the host's session ended in an X4 that
        still ran, the launcher called that 'session over' at once, and its relay went before the guest had saved."""
        class Proc:
            def __init__(self, pid):
                self.pid, self.returncode = pid, None

            def poll(self):
                return None

        for host_left_s, rounds in ((120.0, 4), (0.0, 1)):
            with self.subTest(host_left_s=host_left_s), tempfile.TemporaryDirectory() as tmp:
                run_dir, docs = Path(tmp) / 'run', Path(tmp) / 'docs'
                run_dir.mkdir()
                pid = profile.PROFILES[0]
                (docs / str(pid)).mkdir(parents=True)
                client_log, relay_log = docs / str(pid) / 'x4ls-c1.log', run_dir / 'relay.log'
                client_log.write_text('')
                relay_log.write_text('NATIVE_GATE tick=0 failure=none done=False\n')
                steps = {'n': 0}

                def sleep(_):
                    steps['n'] += 1
                    if steps['n'] == 1:
                        relay_log.write_text(relay_log.read_text() + 'NATIVE_GATE HOST_LEFT tick=500 remaining=2 ends_in_s=120 at=x\n')
                        client_log.write_text('[=ERROR=] 1.0 [X4LAN] NATIVE_GATE SESSION_ENDED slot=p1 cause=error reason=0 tick=499 text=x\n')
                    elif steps['n'] == 4:   # the others saved and left
                        relay_log.write_text(relay_log.read_text() + 'NATIVE_GATE tick=620 failure=adaptive_all_dropped_tick_620 done=False\n')
                    self.assertLess(steps['n'], 8, 'monitor_play ran past the end')
                keep = session.time.sleep, profile.documents, session.tile
                session.time.sleep, profile.documents, session.tile = sleep, (lambda: docs), (lambda *a: 2)
                try:
                    o = session.Options(clients=1, overlay=Path(tmp), tick_hz=30, play=True, host_left_s=host_left_s,
                                        close_when_over=True)
                    result = session.monitor_play(o, run_dir, Proc(99), [(1, pid, Proc(11))], lambda _: None)
                finally:
                    session.time.sleep, profile.documents, session.tile = keep
                self.assertEqual((result['ended'], steps['n']), ('session over', rounds))

    def test_errors_and_exits_are_logged_and_the_session_runs_until_every_window_closed(self):
        class Proc:
            def __init__(self, pid):
                self.pid, self.returncode, self.alive = pid, None, True

            def poll(self):
                return None if self.alive else self.returncode

        with tempfile.TemporaryDirectory() as tmp:
            run_dir, docs = Path(tmp) / 'run', Path(tmp) / 'docs'
            run_dir.mkdir()
            ids = profile.PROFILES[:2]
            for i in ids:
                (docs / str(i)).mkdir(parents=True)
            clients = [(1, ids[0], Proc(11)), (2, ids[1], Proc(12))]
            logs = {k: docs / str(i) / f'x4ls-c{k}.log' for k, i, _ in clients}
            for path in logs.values():
                path.write_text('')
            relay_log = run_dir / 'relay.log'
            relay_log.write_text('')
            script = [
                lambda: relay_log.write_text('NATIVE_GATE tick=0 failure=none done=False\n'),
                lambda: logs[1].write_text('[X4LAN] NATIVE_GATE ERROR frame: attempt to index nil\n'
                                           '[X4LAN] NATIVE_GATE ERROR frame: attempt to index nil\n'),
                lambda: relay_log.write_text('NATIVE_GATE tick=0 failure=none done=False\n'
                                             'NATIVE_GATE DESYNC tick=90 slots=2 first=90 mismatches=1\n'),
                lambda: logs[2].write_text('[X4LAN] NATIVE_GATE STOP tick=120 reason=91 restored=1\n'),
                lambda: setattr(clients[1][2], 'alive', False) or setattr(clients[1][2], 'returncode', 3),
                lambda: logs[1].write_text(logs[1].read_text() + '[X4LAN] NATIVE_GATE STOP tick=900 reason=1 restored=1\n'),
                lambda: setattr(clients[0][2], 'alive', False) or setattr(clients[0][2], 'returncode', 0),
            ]
            said = []

            def sleep(_):
                self.assertTrue(script, 'monitor_play ran past the end')
                script.pop(0)()
            keep = session.time.sleep, profile.documents, session.tile
            session.time.sleep, profile.documents, session.tile = sleep, (lambda: docs), (lambda *a: 2)
            hooked, relayed = [], []

            def client_hook(k, line):   # the launcher's watcher (netplay.Flow.client_line); one that fails is logged
                hooked.append((k, line))
                if len(hooked) == 1:
                    raise ValueError('a watcher bug')
            try:
                o = session.Options(clients=2, overlay=Path(tmp), tick_hz=30, play=True, client_hook=client_hook,
                                    relay_hook=relayed.append)
                result = session.monitor_play(o, run_dir, None, clients, said.append)
            finally:
                session.time.sleep, profile.documents, session.tile = keep
            self.assertEqual(result['outcome'], 'played')
            self.assertEqual(result['ended'], 'every X4 window closed')
            self.assertIn((2, '[X4LAN] NATIVE_GATE STOP tick=120 reason=91 restored=1'), hooked)
            self.assertEqual(len([line for k, line in hooked if k == 1]), 3)     # every line of each client
            self.assertIn('NATIVE_GATE DESYNC tick=90 slots=2 first=90 mismatches=1', relayed)
            self.assertTrue(any('the line watcher failed: ValueError: a watcher bug' in s for s in said))
            self.assertEqual((result['errors'], result['stopped'], result['exited']),
                             (3, {"client1": 1, "client2": 91}, {'client1': 0, 'client2': 3}))
            text = (run_dir / 'errors.log').read_text()
            self.assertEqual(text.count('client1 [X4LAN] NATIVE_GATE ERROR frame'), 2)
            self.assertIn('client2 [X4LAN] NATIVE_GATE STOP tick=120 reason=91', text)
            self.assertIn('client2 X4 exited with 3', text)
            # Who ended each X4 and why: one plain row per exit (exitwhy.reason; no crash note in this test's profiles).
            self.assertIn('wrote no crash note', result['exit_why']['client2'])
            self.assertTrue(any(s.startswith('client 2: why: X4 ended with exit code 3') for s in said))
            self.assertIn('NATIVE_GATE DESYNC tick=90', (run_dir / 'desyncs.log').read_text())
            # The console: one line per kind and client, the drop explained, the end of the session.
            self.assertEqual(len([s for s in said if 'ERROR frame:' in s]), 1)
            self.assertTrue(any('its gate stopped (reason 91)' in s for s in said))
            self.assertTrue(any('the session is over' in s for s in said))


class SessionEndTests(unittest.TestCase):
    """The probe's session end (SESSION_ENDED): a client stopped by a probe error counts as stopped; with ended_waits
    (x4ls lobby --player-closes, the release's helper) --close-when-over waits for each player's choice on the page."""
    class Proc:
        def __init__(self, pid):
            self.pid, self.alive, self.returncode = pid, True, None

        def poll(self):
            return None if self.alive else self.returncode

    def test_a_joiner_that_looks_for_the_continued_game_is_not_closed_meanwhile(self):
        """25 Dec: the relay goes while the only X4 here still loads the running game. The page stays open while the launcher
        looks (without ended_waits, too), and the session ends for the next round once the host's game is there."""
        from lockstep.launcher import rejoin
        for answers, ended, again in (([False, True], 'restart after a desync', True), ([], 'session over', False)):
            with tempfile.TemporaryDirectory() as tmp:
                run_dir, docs = Path(tmp) / 'run', Path(tmp) / 'docs'
                run_dir.mkdir()
                me = profile.PROFILES[0]
                (docs / str(me)).mkdir(parents=True)
                clients = [(2, me, self.Proc(11))]
                path = docs / str(me) / 'x4ls-c2.log'
                path.write_text('')
                (run_dir / 'relay.log').write_text('')
                now, said = [1000.0], []
                watch = rejoin.Watch('join', run_dir, 0, said.append, clock=lambda now=now: now[0],
                                     look=lambda answers=answers: bool(answers and answers.pop(0)))
                rows = ['[X4LAN] NATIVE_GATE BREAKUP_RNG tick=2123 installed=0\n',
                        '[X4LAN] NATIVE_GATE STOP slot=p2 completed=2123 reason=8\n'
                        '[X4LAN] NATIVE_GATE SESSION_ENDED slot=p2 cause=stop reason=8 tick=2123 text=The connection was lost.\n']

                def sleep(_, rows=rows, now=now, watch=watch, path=path):
                    if rows:
                        path.write_text(path.read_text() + rows.pop(0))
                    now[0] += 1
                    self.assertLess(now[0], 1000 + rejoin.LOOK_S + 60, 'the session never ends')
                    if watch.looking is not None:
                        watch.looking.join(5)
                keep = session.time.sleep, profile.documents, session.tile
                session.time.sleep, profile.documents, session.tile = sleep, (lambda docs=docs: docs), (lambda *a: 2)
                try:
                    o = session.Options(clients=2, overlay=Path(tmp), tick_hz=30, play=True, close_when_over=True)
                    o.rejoin, o.client_hook = watch, watch.client_line
                    result = session.monitor_play(o, run_dir, None, clients, said.append)
                finally:
                    session.time.sleep, profile.documents, session.tile = keep
                self.assertEqual((result['ended'], 'rejoin' in result), (ended, again), said)
                self.assertGreaterEqual(now[0] - 1000, rejoin.LOOK_EVERY_S if again else rejoin.LOOK_S)

    def stopped_client(self, looks, ended_waits=True):
        """One client; before each look of monitor_play one of `looks` happens: a text for its log, or seconds that pass."""
        with tempfile.TemporaryDirectory() as tmp:
            run_dir, docs = Path(tmp) / 'run', Path(tmp) / 'docs'
            run_dir.mkdir()
            me, proc = profile.PROFILES[0], self.Proc(11)
            (docs / str(me)).mkdir(parents=True)
            path = docs / str(me) / 'x4ls-c2.log'
            path.write_text('')
            (run_dir / 'relay.log').write_text('')
            looks, said, now = list(looks), [], [1000.0]

            def sleep(_):
                self.assertTrue(looks, 'monitor_play ran past the end')
                what = looks.pop(0)
                if what in ('quit', 'crash'):
                    proc.alive, proc.returncode = False, 0 if what == 'quit' else 0xC0000005
                elif isinstance(what, bytes):
                    for note in (path.with_name('x4lan-crash.txt'), run_dir / 'client2' / 'x4lan-crash.txt'):
                        note.parent.mkdir(exist_ok=True)
                        note.write_bytes(what)
                elif isinstance(what, str):
                    path.write_text(path.read_text() + what)
                else:
                    now[0] += what
            o = session.Options(clients=2, overlay=Path(tmp), tick_hz=30, play=True, close_when_over=True,
                                ended_waits=ended_waits)
            with mock.patch.object(session.time, 'sleep', sleep), mock.patch.object(session.time, 'monotonic', lambda: now[0]), \
                    mock.patch.object(profile, 'documents', lambda: docs), mock.patch.object(session, 'tile', lambda *a: 1):
                result = session.monitor_play(o, run_dir, None, [(2, me, proc)], said.append)
            result['kind'] = report.game_end_kind(result, run_dir)
            return result, said, len(looks)

    STOP = '[X4LAN] NATIVE_GATE STOP slot=p2 completed=1744 reason=7 restored=1\n'
    PAGE = '[X4LAN] NATIVE_GATE SESSION_ENDED slot=p2 cause=stop reason=7 tick=1744 text=The connection was lost.\n'

    def test_a_stop_whose_page_is_still_to_come_does_not_close_x4(self):
        """28 Dec, r6-back: the launcher looked between X4's STOP row and the SESSION_ENDED row behind its save, and
        closed that X4 (another time in the middle of the save)."""
        result, said, left = self.stopped_client([self.STOP, 5.0, 60.0, self.PAGE, 5.0, 600.0, 'quit'])
        self.assertEqual((result['ended'], left), ('session over', 0), said)
        self.assertEqual((result['session_ended'], result['exited']), ({'client2': 'stop'}, {'client2': 0}))
        self.assertEqual(len([s for s in said if 'each X4 waits on its ended page' in s]), 1, said)

    def test_rows_are_read_from_the_lines_start(self):
        """What ends a session is a row of ours that begins its line (rejoin.own_row), however X4 marks the line."""
        rows = (self.STOP, self.PAGE, '[X4LAN] NATIVE_GATE SESSION_LEAVE slot=p2 to=page\n',
                '[X4LAN] NATIVE_GATE ERROR [string "native_gate_probe.lua"]:12: refused\n')
        inside = [f'[=ERROR=] 9.10 Another line of X4. {row}' for row in rows] + [f'[X4LAN] NATIVE_GATE NOTICE_LOG text={row}' for row in rows]
        result, said, left = self.stopped_client([*inside, 5.0, 600.0, 'quit'])
        self.assertEqual((result['stopped'], result['session_ended'], result['to_page'], result['refused_why'], left), ({}, {}, False, {}, 0), said)
        for mark in ('', '[=ERROR=] 9.10 '):
            result, said, _ = self.stopped_client([mark + self.STOP, mark + self.PAGE, mark + rows[2], 5.0, 'quit'])
            self.assertEqual((result['stopped'], result['session_ended'], result['to_page']), ({'client2': 7}, {'client2': 'stop'}, True), said)

    def test_a_stop_and_its_page_in_one_look_are_as_before(self):
        result, said, left = self.stopped_client([self.STOP + self.PAGE, 5.0, 'quit'])
        self.assertEqual((result['ended'], left), ('session over', 0), said)
        self.assertEqual(len([s for s in said if 'each X4 waits on its ended page' in s]), 1, said)

    def test_a_page_that_never_comes_is_waited_for_so_long_and_no_longer(self):
        result, said, left = self.stopped_client([self.STOP, session.PAGE_WAIT_S - 1, 2.0, 'quit'])
        self.assertEqual((result['ended'], result['exited'], left), ('session over', {}, 1), said)

    NOTE = b'[X4LAN] NATIVE_GATE STEP_HANG_RELAY tick=1744 ms=59794 ended=stopped skipped=0\r\n'
    FELL = b'[X4LAN] NATIVE_GATE CRASH tick=1744 code=c0000005 at=ea75e1 access=0 data=200\r\n'

    def test_an_x4_that_crashed_at_its_stop_is_not_waited_for(self):
        """Its process ended: seen at the next look, as before. It stands in its own crash window: its note says so."""
        for looks, exited in (([self.NOTE, self.STOP, 'crash', 2.0], {'client2': 0xC0000005}),
                              ([self.STOP, self.NOTE + self.FELL, 2.0], {})):
            result, said, left = self.stopped_client(looks)
            self.assertEqual((result['ended'], result['kind'], left), ('session over', 'crash', 1), said)
            self.assertEqual((result['exited'], result['session_ended']), (exited, {}), said)

    def test_a_note_without_a_fault_does_not_end_the_wait(self):
        result, said, left = self.stopped_client([self.STOP, self.NOTE, 30.0, self.PAGE, 'quit'])
        self.assertEqual((result['ended'], result['kind'], left), ('session over', 'stop', 0), said)

    def test_without_ended_waits_a_stop_closes_at_once(self):
        result, said, left = self.stopped_client([self.STOP, 5.0], ended_waits=False)
        self.assertEqual((result['ended'], left), ('session over', 1), said)

    def run_monitor(self, ended_waits):
        with tempfile.TemporaryDirectory() as tmp:
            run_dir, docs = Path(tmp) / 'run', Path(tmp) / 'docs'
            run_dir.mkdir()
            ids = profile.PROFILES[:2]
            for i in ids:
                (docs / str(i)).mkdir(parents=True)
            clients = [(1, ids[0], self.Proc(11)), (2, ids[1], self.Proc(12))]
            logs = {k: docs / str(i) / f'x4ls-c{k}.log' for k, i, _ in clients}
            for path in logs.values():
                path.write_text('')
            (run_dir / 'relay.log').write_text('')
            error = ('[X4LAN] NATIVE_GATE ERROR [string "extensions/x4_lan_lab/ui/native_gate_probe.lua"]:5199: native dock '
                     'controller requires docking state capture\n')
            ended = '[X4LAN] NATIVE_GATE SESSION_ENDED slot=p{} cause=error reason=0 tick=2602 text=This game ran into ...\n'

            def add(k, text):
                return lambda: logs[k].write_text(logs[k].read_text() + text)

            def quit_(k):
                return lambda: setattr(clients[k - 1][2], 'alive', False) or setattr(clients[k - 1][2], 'returncode', 0)
            script = [add(1, '[X4LAN] NATIVE_GATE ARMED slot=p1\n'), add(2, '[X4LAN] NATIVE_GATE ARMED slot=p2\n'),
                      add(1, error + ended.format(1)), add(2, error + ended.format(2)),
                      lambda: None, lambda: None,   # both paused on their pages: nothing closes them
                      add(1, '[X4LAN] NATIVE_GATE SESSION_LEAVE slot=p1 to=quit\n'), quit_(1),
                      add(2, '[X4LAN] NATIVE_GATE SESSION_LEAVE slot=p2 to=page\n'), quit_(2)]
            said, steps = [], []

            def sleep(_):
                self.assertTrue(script, 'monitor_play ran past the end')
                steps.append(1)
                script.pop(0)()
            keep = session.time.sleep, profile.documents, session.tile
            session.time.sleep, profile.documents, session.tile = sleep, (lambda: docs), (lambda *a: 2)
            try:
                o = session.Options(clients=2, overlay=Path(tmp), tick_hz=30, play=True, close_when_over=True,
                                    ended_waits=ended_waits)
                result = session.monitor_play(o, run_dir, None, clients, said.append)
            finally:
                session.time.sleep, profile.documents, session.tile = keep
            return result, said, len(steps)

    def test_a_probe_error_is_a_stop_and_close_when_over_closes_at_once(self):
        result, said, steps = self.run_monitor(ended_waits=False)
        self.assertEqual((result['ended'], steps), ('session over', 4))
        self.assertEqual(result['stopped'], {'client1': 'error', 'client2': 'error'})
        self.assertEqual(result['session_ended'], {'client1': 'error', 'client2': 'error'})
        self.assertTrue(any('client 1: the session ended for it (error)' in s for s in said), said)

    def test_with_ended_waits_each_player_closes_the_ended_page(self):
        result, said, steps = self.run_monitor(ended_waits=True)
        self.assertEqual((result['ended'], steps), ('session over', 10))
        self.assertEqual(result['exited'], {'client1': 0, 'client2': 0})
        self.assertTrue(result['to_page'])   # player 2 asked for the Multiplayer page: the lobby starts X4 again there
        self.assertTrue(any('each X4 waits on its ended page' in s for s in said), said)
        self.assertTrue(any('client 2: its player chose Back to the Multiplayer page' in s for s in said), said)


class ProbeRefusedTests(unittest.TestCase):
    def test_a_probe_refusal_before_arming_ends_the_session(self):
        """hj11: a key the probe refuses at boot; the session ends (close_when_over) instead of waiting out --timeout."""
        class Proc:
            pid, returncode = 1, None

            def poll(self):
                return None

        with tempfile.TemporaryDirectory() as tmp:
            run_dir, docs = Path(tmp) / 'run', Path(tmp) / 'docs'
            run_dir.mkdir()
            ids = profile.PROFILES[:2]
            for i in ids:
                (docs / str(i)).mkdir(parents=True)
            clients = [(1, ids[0], Proc()), (2, ids[1], Proc())]
            logs = {k: docs / str(i) / f'x4ls-c{k}.log' for k, i, _ in clients}
            for path in logs.values():
                path.write_text('')
            (run_dir / 'relay.log').write_text('')
            refusal = '[X4LAN] NATIVE_GATE ERROR [string "extensions/x4_lan_lab/ui/native_gate_probe.lua"]:5439: runtime ids callers refused mode=set'
            script = [
                lambda: logs[1].write_text(refusal + chr(10)),
                # After its gate armed the same form is a frame error: logged, the client plays on.
                lambda: logs[2].write_text('[X4LAN] NATIVE_GATE ARMED slot=p2' + chr(10) + refusal + chr(10)),
                lambda: logs[2].write_text(logs[2].read_text() + '[X4LAN] NATIVE_GATE STOP tick=40 reason=1 restored=1' + chr(10)),
            ]
            said = []

            def sleep(_):
                self.assertTrue(script, 'monitor_play ran past the end')
                script.pop(0)()
            keep = session.time.sleep, profile.documents, session.tile
            session.time.sleep, profile.documents, session.tile = sleep, (lambda: docs), (lambda *a: 2)
            try:
                o = session.Options(clients=2, overlay=Path(tmp), tick_hz=30, play=True, close_when_over=True)
                result = session.monitor_play(o, run_dir, None, clients, said.append)
            finally:
                session.time.sleep, profile.documents, session.tile = keep
            self.assertEqual(result['ended'], 'session over')
            self.assertEqual(result['stopped'], {'client1': 'refused', 'client2': 1})
            self.assertEqual(len([s for s in said if 'refused the overlay' in s]), 1)
            self.assertTrue(any('runtime ids callers refused' in s for s in said))


class Checkpoint(unittest.TestCase):
    class Done:  # a client process that has already exited
        def poll(self):
            return 0

    class Running:
        def poll(self):
            return None

    def test_every_request_is_answered_before_collection(self):
        with tempfile.TemporaryDirectory() as tmp:
            log = Path(tmp) / 'x4ls-c1.log'
            log.write_text('x' * 3000 + '\n[X4LAN] NATIVE_GATE CHECKPOINT_REQUEST slot=save_001 tick=900\n'
                           '[X4LAN] NATIVE_GATE CHECKPOINT saved slot=save_001 tick=900\n'
                           '[X4LAN] NATIVE_GATE CHECKPOINT refused slot=save_002 tick=1500\n')
            self.assertEqual(session.checkpoint_results(log, self.Running(), timeout=5), {900: 'saved', 1500: 'refused'})
            self.assertNotIn('xxxx' * 300, session.log_tail(log, size=200))
            with log.open('a') as f:
                f.write('[X4LAN] NATIVE_GATE CHECKPOINT_REQUEST slot=save_003 tick=2100\n')
            self.assertIsNone(session.checkpoint_results(log, self.Done(), timeout=5))  # exited with a save pending
            self.assertEqual(session.checkpoint_results(Path(tmp) / 'missing.log', self.Done(), timeout=5), {})


class Seed(unittest.TestCase):
    def test_session_seed_comes_from_the_save_header(self):
        import gzip
        with tempfile.TemporaryDirectory() as tmp:
            save = Path(tmp) / 's.xml.gz'
            with gzip.open(save, 'wb') as f:
                f.write(b'<?xml version="1.0"?><savegame><info><save name="x"/><game id="X4" version="900" '
                        b'start="custom_creative" seed="276944566" guid="g"/></info><universe/></savegame>')
            self.assertEqual(session.snapshot_seed(save), 276944566)


class Sha256(unittest.TestCase):
    def test_lua_digest_matches_hashlib_across_padding_boundaries(self):
        from lupa.luajit21 import LuaRuntime
        lua = LuaRuntime(encoding=None)
        lua.execute((ROOT / 'src/lockstep/base/ui/sha256.lua').read_bytes())
        digest = lua.eval('X4LAN_SHA256.digest')
        for data in (b'', b'abc', b'a' * 55, b'a' * 56, b'a' * 64, b'a' * 119, bytes(range(256)) * 5):
            self.assertEqual(digest(data).decode(), hashlib.sha256(data).hexdigest())


if __name__ == '__main__':
    unittest.main()
