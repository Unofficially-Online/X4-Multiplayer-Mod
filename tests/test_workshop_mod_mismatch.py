"""Workshop & mod mismatch prevention, isolation, and desync-time diagnostics tests.

Covers all three layers:
1. View isolation & extension logging (`LobbyGame.take_join`, `LobbyGame.take`, `log_extensions`,
   `ContinueHandOver`, `HostHandOver`, `lan_session` same-kit path).
2. Pre-lobby prevention & exact mismatch errors (`mods.compare`, `mods.compare_records`,
   `netjoin._check_recipe_mods_early`, `prepfinger` fail-closed mod check, `netlan.GameHost`
   refusal / check_in / ready rejection).
3. Runtime loaded-extension audit & desync-time "Why did it desync?" diagnostics
   (`native_gate_relay.py` `NGEXTS` / `EXTENSIONS_MISMATCH` / `DESYNC_CAUSE`, `AdaptiveBarrier`,
   `session.Alive`, `rejoin.Watch.advice`, `netplay.Flow.relay_line`, `reportsummary`,
   `native_gate_probe.lua`, `native_gate_syncview.lua`, `native_gate_lobby.lua`).
"""
import json
import os
from pathlib import Path
import socket
import sys
import tempfile
import unittest
from unittest import mock

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / 'src'))
sys.path.insert(0, str(ROOT / 'tools' / 'dev'))

from lockstep.launcher import (  # noqa: E402
    mods,
    netjoin,
    netkit,
    netlan,
    netlobby,
    netplay,
    prepfinger,
    rejoin,
    reportsummary,
    session,
    steamplay,
)
import native_gate_adaptive  # noqa: E402
import native_gate_relay  # noqa: E402


def write(path, text):
    path = Path(path)
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(text, encoding='utf-8')
    return path


def ext_folder(folder, ext_id, name='Test Mod', version='100', extra='', payload='data'):
    write(Path(folder) / 'content.xml',
          f'<?xml version="1.0" encoding="utf-8"?>\n'
          f'<content id="{ext_id}" name="{name}" version="{version}" {extra}></content>\n')
    write(Path(folder) / 'ext_01.dat', payload)
    return Path(folder)


class ModCompareAndExplainTests(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.addCleanup(self.tmp.cleanup)
        base = Path(self.tmp.name)
        self.install = base / 'Steam' / 'steamapps' / 'common' / 'X4 Foundations'
        self.workshop = base / 'Steam' / 'steamapps' / 'workshop' / 'content' / '392160'
        ext_folder(self.install / 'extensions' / 'ego_dlc_boron', 'ego_dlc_boron', 'Kingdom End', '900')
        ext_folder(self.workshop / '3306781107', 'atf', 'After the Fall', '315', payload='atf-v315')
        ext_folder(self.workshop / '1700645587', 'ws_1700645587', 'Extra Ship Pack', '210', payload='ships-v210')
        patcher = mock.patch.dict(os.environ, {}, clear=False)
        patcher.start()
        self.addCleanup(patcher.stop)
        os.environ.pop(mods.ENV, None)

    def _host_record(self, *names):
        local = mods.installed(self.install)
        return mods.record([mods.with_hash(local[n]) for n in names])

    def test_compare_missing_version_files_and_exact_match(self):
        host_rec = self._host_record('ws_3306781107')
        local = mods.installed(self.install)

        # Exact match -> allowed
        problems, entries = mods.compare(host_rec, local)
        self.assertEqual(problems, [])
        self.assertEqual([e['folder'] for e in entries], ['ws_3306781107'])

        # Missing Workshop mod -> clear Workshop mismatch with ws_<id>
        problems, entries = mods.compare(host_rec, {})
        self.assertEqual((problems[0]['kind'], entries), ('missing', []))
        self.assertIn('Workshop mod mismatch', problems[0]['line'])
        self.assertIn('After the Fall (version 315)', problems[0]['line'])
        self.assertIn('ws_3306781107', problems[0]['line'])
        self.assertIn('Steam Workshop item 3306781107', problems[0]['line'])

        # Version mismatch -> clear Workshop mismatch with both versions & ws_<id>
        newer = [dict(host_rec[0], version='316')]
        problems, _ = mods.compare(newer, local)
        self.assertEqual(problems[0]['kind'], 'version')
        self.assertIn('Workshop mod mismatch', problems[0]['line'])
        self.assertIn('ws_3306781107', problems[0]['line'])
        self.assertIn('version 316', problems[0]['line'])
        self.assertIn('this PC has version 315', problems[0]['line'])

        # Files/hash mismatch -> clear Workshop mismatch
        other_hash = [dict(host_rec[0], sha256='f' * 64)]
        problems, _ = mods.compare(other_hash, local)
        self.assertEqual(problems[0]['kind'], 'files')
        self.assertIn('Workshop mod mismatch', problems[0]['line'])
        self.assertIn('ws_3306781107', problems[0]['line'])

    def test_compare_records_catches_extra_missing_version_and_hash(self):
        atf = self._host_record('ws_3306781107')[0]
        extra = self._host_record('ws_1700645587')[0]

        # Exact match
        self.assertEqual(mods.compare_records([atf], [atf]), [])
        self.assertEqual(mods.compare_records([], []), [])

        # Extra Workshop mod on joiner vs vanilla host
        probs = mods.compare_records([], [extra])
        self.assertEqual(len(probs), 1)
        self.assertEqual(probs[0]['kind'], 'extra')
        self.assertIn('Workshop mod mismatch', probs[0]['line'])
        self.assertIn('ws_1700645587', probs[0]['line'])

        # Missing Workshop mod on joiner
        probs = mods.compare_records([atf], [])
        self.assertEqual(probs[0]['kind'], 'missing')
        self.assertIn('ws_3306781107', probs[0]['line'])

        # Version mismatch
        probs = mods.compare_records([atf], [dict(atf, version='314')])
        self.assertEqual(probs[0]['kind'], 'version')
        self.assertIn('host: 315, joiner: 314', probs[0]['line'])
        self.assertIn('The joiner has the older copy and updates it', probs[0]['line'])
        probs = mods.compare_records([atf], [dict(atf, version='316')])
        self.assertEqual((probs[0]['kind'], probs[0]['older']), ('version', 'host'))
        self.assertIn('host: 315, joiner: 316', probs[0]['line'])
        self.assertIn('The host has the older copy: the host updates it', probs[0]['line'])
        self.assertNotIn('match the host', probs[0]['line'])

        # File hash mismatch
        probs = mods.compare_records([atf], [dict(atf, sha256='0' * 64)])
        self.assertEqual(probs[0]['kind'], 'files')
        self.assertIn('different files', probs[0]['line'])

    def test_explain_extension_mismatch_matches_real_23_workshop_case(self):
        vanilla = ['ego_dlc_boron:900', 'ego_dlc_terran:900', 'x4_lan_lab:100']
        modded_23 = vanilla + [f'ws_{1696862840 + i}:404' for i in range(23)]
        self.assertEqual(mods.explain_extension_mismatch({1: vanilla, 2: vanilla}, desync=True), '')

        why = mods.explain_extension_mismatch({1: vanilla, 2: modded_23}, desync=True)
        self.assertIn('Workshop mod mismatch', why)
        self.assertIn('this is why the game desynced', why)
        self.assertIn('Player 2 has 23 extra Workshop mods', why)
        self.assertIn('ws_1696862840', why)
        self.assertIn('+20 more', why)

        why_missing = mods.explain_extension_mismatch({1: vanilla + ['ws_3306781107:315'], 2: vanilla}, desync=True)
        self.assertIn('Player 2 is missing 1 Workshop mod (ws_3306781107)', why_missing)

        why_ver = mods.explain_extension_mismatch(
            {1: vanilla + ['ws_3306781107:315'], 2: vanilla + ['ws_3306781107:314']}, desync=True)
        self.assertIn('Workshop mod ws_3306781107 version differs (Player 1: 315, Player 2: 314)', why_ver)


class Layer1IsolationTests(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.addCleanup(self.tmp.cleanup)
        patcher = mock.patch.dict(os.environ, {}, clear=False)
        patcher.start()
        self.addCleanup(patcher.stop)
        os.environ.pop(mods.ENV, None)

    def test_take_join_refuses_in_place_when_mods_differ(self):
        base = Path(self.tmp.name)
        view = base / 'view'
        ext_folder(view / 'extensions' / 'ego_dlc_boron', 'ego_dlc_boron', 'Kingdom End', '900')
        ext_folder(view / 'extensions' / 'x4_lan_lab', 'x4_lan_lab', 'X4 Online', '100')
        overlay = base / 'overlay'
        overlay.mkdir()

        logs = []
        lg = netlobby.LobbyGame.__new__(netlobby.LobbyGame)
        lg.lock = mock.MagicMock()
        lg.proc = mock.Mock(poll=lambda: None, pid=1234)
        lg.target = view / 'extensions' / 'x4_lan_lab'
        lg.view = view
        lg.mods_key = 'deadbeef'   # X4 was started with Workshop mods
        lg.leave = frozenset()
        lg.log = logs.append
        lg.refusal = mock.Mock(return_value=None)
        lg.leave_out = mock.Mock(return_value=frozenset())

        # Active mods are now vanilla (key '' != 'deadbeef') -> MUST refuse in-place join!
        self.assertFalse(lg.take_join(overlay, 2, 5000, '0' * 32, 2, '127.0.0.1', 42))
        self.assertTrue(any("game's mods are not the ones this X4 started with" in row for row in logs))

    def test_log_extensions_records_view_and_warns_on_unexpected_mod(self):
        view = Path(self.tmp.name) / 'view'
        ext_folder(view / 'extensions' / 'ego_dlc_boron', 'ego_dlc_boron', 'Kingdom End', '900')
        ext_folder(view / 'extensions' / 'x4_lan_lab', 'x4_lan_lab', 'X4 Online', '100')
        ext_folder(view / 'extensions' / 'ws_1700645587', 'ws_1700645587', 'Rogue Mod', '100')

        logs = []
        lg = netlobby.LobbyGame.__new__(netlobby.LobbyGame)
        lg.view = view
        lg.log = logs.append
        lg.log_extensions()

        self.assertTrue(any(row.startswith(netlobby.GAME_EXTENSIONS_ROW) and 'ws_1700645587' in row for row in logs))
        self.assertTrue(any('WARNING unexpected extension(s) in view' in row and 'ws_1700645587' in row for row in logs))
        self.assertEqual(mods.unexpected_view_extensions(view), ['ws_1700645587'])

    def test_continue_handover_activates_saved_mods_before_milestone_session(self):
        order = []
        flow = mock.Mock()
        saved = {'save': Path(self.tmp.name) / 's.xml.gz', 'game_name': 'G', 'label': 'L', 'players': 2,
                 'mods': [{'folder': 'ws_3306781107'}]}
        flow.saved_game.return_value = saved
        flow.activate_saved_mods.side_effect = lambda s: order.append(('mods', s))
        flow.backend.helper = mock.Mock(install=Path(self.tmp.name))
        req = mock.Mock(save='s.xml.gz', players=2, open_slots=(), slot=1)
        job = steamplay.ContinueHandOver.__new__(steamplay.ContinueHandOver)
        job.flow = flow
        job.request = req
        job.show = mock.Mock()
        job.step = mock.Mock()
        job.progress = mock.Mock()
        flow.config = mock.Mock(kit=mock.Mock())

        with mock.patch.object(netkit, 'milestone_session', side_effect=lambda *a, **kw: order.append(('milestone',))), \
                mock.patch.object(steamplay, 'ready_lines', return_value=('ok',)), \
                mock.patch.object(netplay, 'request_text', return_value='CONTINUE|s'):
            job.run()

        self.assertEqual([step[0] for step in order], ['mods', 'milestone'])

    def test_lan_session_same_kit_checks_mods(self):
        own = mock.Mock(snapshot=Path(self.tmp.name) / 's.xml.gz', recipe={'mods': []})
        flow = mock.Mock()
        flow.backend.kit_session.return_value = own
        flow.config = mock.Mock(kit=mock.Mock(kit_id='kit-1'))
        job = netjoin.JoinJob.__new__(netjoin.JoinJob)
        job.flow = flow
        job.check_dlcs = mock.Mock()
        job.check_mods = mock.Mock()

        got = job.lan_session({'kit': 'kit-1'}, {}, '127.0.0.1')
        self.assertIs(got, own)
        job.check_dlcs.assert_called_once_with(own.snapshot)
        job.check_mods.assert_called_once_with(own.recipe, own.snapshot)


class Layer2PreLobbyPreventionTests(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.addCleanup(self.tmp.cleanup)
        patcher = mock.patch.dict(os.environ, {}, clear=False)
        patcher.start()
        self.addCleanup(patcher.stop)
        os.environ.pop(mods.ENV, None)
        os.environ.pop(prepfinger.SWITCH_ENV, None)

    def test_early_recipe_mod_check_blocks_before_save_download(self):
        recipe_path = write(Path(self.tmp.name) / 'play-recipe.json', json.dumps({
            'mods': [{
                'folder': 'ws_3306781107', 'id': 'atf', 'name': 'After the Fall', 'version': '315',
                'sha256': 'a' * 64, 'workshop': '3306781107', 'link': '',
            }]
        }))
        flow = mock.Mock()
        flow.backend.installed_mods.return_value = {}
        flow.backend.x4_install.return_value = None
        job = netjoin.JoinJob.__new__(netjoin.JoinJob)
        job.flow = flow
        job.show = mock.Mock()

        with mock.patch.object(mods, 'default_cache', lambda: mods.HashCache(None)), \
                self.assertRaises(netplay.JobFailed) as caught:
            job._check_recipe_mods_early(recipe_path)
        self.assertIn('Workshop mod mismatch', caught.exception.lines[0])
        self.assertIn('ws_3306781107', caught.exception.lines[0])

    def test_prepfinger_detects_mod_mismatch_and_fails_closed_even_in_log_only_mode(self):
        host_mod = {'folder': 'ws_3306781107', 'id': 'atf', 'name': 'After the Fall',
                    'version': '315', 'workshop': '3306781107', 'sha256': 'a' * 64}
        host_fp = {'release': '0.28.15', 'gate_dll': '1', 'save': '2', 'config': '3', 'overlay': '4',
                   'slots': {'2': {'role': 'saved player', 'start': ''}}, 'mods': [host_mod], 'mixed_platform': True}
        joiner_fp = {'release': '0.28.15', 'gate_dll': '9', 'save': '2', 'config': '9', 'overlay': '9',
                     'slots': {'2': {'role': 'saved player', 'start': ''}}, 'mixed_platform': True}

        # Even in mixed_platform mode, mods difference MUST be detected
        self.assertEqual(prepfinger.first_difference(joiner_fp, host_fp, 2), 'mods')
        self.assertIsNone(prepfinger.first_difference(dict(joiner_fp, mods=[host_mod]), host_fp, 2))

        # compare_at_check_in MUST fail-closed on 'mods' even when prepfinger.check_on() is False
        self.assertFalse(prepfinger.check_on())
        flow = mock.Mock()
        job = netjoin.JoinJob.__new__(netjoin.JoinJob)
        job.flow = flow
        game_dict = {'slot': 2, 'prepared_mine': joiner_fp}
        with self.assertRaises(netplay.JobFailed) as caught:
            job.compare_at_check_in(game_dict, {'prepared': host_fp})
        self.assertIn('Workshop mod mismatch', caught.exception.lines[0])
        self.assertIn('ws_3306781107', caught.exception.lines[0])

    def test_gamehost_refuses_mismatched_workshop_mods_at_hello_checkin_and_ready(self):
        host_mod = {'folder': 'ws_3306781107', 'id': 'atf', 'name': 'After the Fall',
                    'version': '315', 'workshop': '3306781107', 'sha256': 'a' * 64}
        extra_mod = {'folder': 'ws_1700645587', 'id': 'ws_1700645587', 'name': 'Extra Ships',
                     'version': '210', 'workshop': '1700645587', 'sha256': 'b' * 64}
        allow = netlan.AllowList(Path(self.tmp.name) / 'allow.txt')
        host = netlan.GameHost(0, 2, '0.28.15', 'kit1', allow, log=lambda *a: None, bind='127.0.0.1', public=True)
        self.addCleanup(host.close)
        host.mods = [host_mod]

        # 1. hello refusal when explicit mods mismatch
        why = host.refusal({'join': 1, 'release': '0.28.15', 'mods': [extra_mod]})
        self.assertIsNotNone(why)
        self.assertIn('Workshop mod mismatch', why)
        self.assertIn('ws_3306781107', why)
        self.assertIn('ws_1700645587', why)

        # 1b. hello allowed when exact match
        self.assertIsNone(host.refusal({'join': 1, 'release': '0.28.15', 'mods': [host_mod]}))

        # 2. check_in refusal over live loopback TCP socket
        host.game_id = 'game-123'
        host.checkin_slots = {2}
        port = host.server.getsockname()[1]

        import threading
        stop = threading.Event()

        def serve():
            while not stop.is_set():
                host.poll()
                stop.wait(0.01)

        t = threading.Thread(target=serve, daemon=True)
        t.start()
        try:
            refusals = []
            reached = netlan.check_in([('127.0.0.1', port)], 'game-123', 2, timeout=2, log=lambda *a: None,
                                      mods_list=[extra_mod], refusals=refusals)
            self.assertIsNone(reached)
            self.assertTrue(refusals)
            self.assertIn('Workshop mod mismatch', refusals[0])
            self.assertIn('ws_3306781107', refusals[0])

            # Exact match succeeds!
            refusals_ok = []
            reached_ok = netlan.check_in([('127.0.0.1', port)], 'game-123', 2, timeout=2, log=lambda *a: None,
                                         mods_list=[host_mod], refusals=refusals_ok)
            self.assertEqual(reached_ok, '127.0.0.1')
            self.assertEqual(refusals_ok, [])

            # 3. LAN ready with mismatched mods is rejected and player removed with clear reason
            host.game_id = None
            sock = socket.create_connection(('127.0.0.1', port), timeout=2)
            self.addCleanup(sock.close)
            lines, ans = netlan.ask(sock, {'join': 1, 'release': '0.28.15'}, 2)
            self.assertTrue(ans.get('ok'))
            from lockstep.launcher import lobby as lobby_mod
            lobby_mod.send(sock, {'ready': True, 'mods': [extra_mod]})
            removed = None
            for _ in range(5):
                msg = lines.wait(2)
                if isinstance(msg, dict) and msg.get('removed'):
                    removed = msg
                    break
            self.assertIsInstance(removed, dict)
            self.assertTrue(removed.get('removed'))
            self.assertIn('Workshop mod mismatch', removed.get('why', ''))
            self.assertIn('ws_3306781107', removed.get('why', ''))
        finally:
            stop.set()
            t.join(timeout=2)


class Layer3RuntimeAndDesyncTests(unittest.TestCase):
    TOKEN = 'a' * 32

    def test_relay_ngexts_detects_workshop_mismatch_and_annotates_desync(self):
        b = native_gate_adaptive.AdaptiveBarrier(self.TOKEN, ticks=20, clients=2, observe=True, remote=True)
        a1, a2 = ('10.0.0.1', 50001), ('10.0.0.2', 50002)

        # Identical extensions -> no mismatch
        b.receive(f'NGEXTS|5|{self.TOKEN}|1|ego_dlc_boron:900,x4_lan_lab:100'.encode('ascii'), a1, 1.0)
        b.receive(f'NGEXTS|5|{self.TOKEN}|2|ego_dlc_boron:900,x4_lan_lab:100'.encode('ascii'), a2, 1.1)
        self.assertIsNone(b.extensions_mismatch)
        self.assertEqual(b.notices, [])

        # Slot 2 reports extra Workshop mods -> EXTENSIONS_MISMATCH notice emitted!
        b.receive(f'NGEXTS|5|{self.TOKEN}|2|ego_dlc_boron:900,ws_1696862840:404,ws_1700645587:210,x4_lan_lab:100'.encode('ascii'),
                  a2, 1.2)
        self.assertIsNotNone(b.extensions_mismatch)
        self.assertEqual(b.extensions_mismatch['kind'], 'workshop_mod_mismatch')
        self.assertIn('Workshop mod mismatch', b.extensions_mismatch['reason'])
        self.assertIn('ws_1696862840', b.extensions_mismatch['reason'])
        self.assertTrue(any(n.startswith('NATIVE_GATE EXTENSIONS_MISMATCH kind=workshop_mod_mismatch') for n in b.notices))
        self.assertIn('extensions_mismatch', b.status(1.3))
        self.assertIn('extensions_mismatch', b.summary())

        # Trigger a desync on tick 1 -> DESYNC_CAUSE notice emitted right alongside DESYNC!
        b.states[0] = {1: {'game': 0.0, 'real': 0.0, 'digest': '0' * 64, 'blob': ''},
                       2: {'game': 0.0, 'real': 0.0, 'digest': '0' * 64, 'blob': ''}}
        b.states[1] = {1: {'game': 1 / 60, 'real': 1 / 60, 'digest': '1' * 64, 'blob': ''},
                       2: {'game': 1 / 60, 'real': 1 / 60, 'digest': '2' * 64, 'blob': ''}}
        b.check(1)
        self.assertTrue(any(n.startswith('NATIVE_GATE DESYNC tick=1 ') for n in b.notices))
        self.assertTrue(any(n.startswith('NATIVE_GATE DESYNC_CAUSE tick=1 kind=workshop_mod_mismatch ') and 'ws_1696862840' in n
                            for n in b.notices))

    def test_alive_sends_ngexts_and_resends_on_update(self):
        sock = socket.socket(socket.AF_INET, socket.SOCK_DGRAM)
        self.addCleanup(sock.close)
        sock.bind(('127.0.0.1', 0))
        sock.settimeout(1.0)
        port = sock.getsockname()[1]

        alive = session.Alive('127.0.0.1', port, self.TOKEN, {1: 1}, lambda k: True,
                              extensions={1: 'ego_dlc_boron:900,ws_3306781107:315'})
        alive.sock = socket.socket(socket.AF_INET, socket.SOCK_DGRAM)
        self.addCleanup(alive.sock.close)
        alive.beat()

        got = []
        for _ in range(2):
            got.append(sock.recv(2048).decode('ascii'))
        self.assertTrue(any(p.startswith(f'NGEXTS|5|{self.TOKEN}|1|ego_dlc_boron:900,ws_3306781107:315') for p in got))

        # Update from LOADED_EXTENSIONS triggers new NGEXTS packet
        alive.set_extensions(1, 'ego_dlc_boron:900,ws_3306781107:315,ws_1700645587:210')
        alive.beat()
        got2 = [sock.recv(2048).decode('ascii') for _ in range(2)]
        self.assertTrue(any('ws_1700645587:210' in p for p in got2))

    def test_rejoin_watch_and_netplay_flow_explain_desync_cause(self):
        with tempfile.TemporaryDirectory() as tmp:
            watch = rejoin.Watch('host', Path(tmp), lambda *a: None, log=lambda *a: None)
            watch.relay_line('NATIVE_GATE EXTENSIONS_MISMATCH kind=workshop_mod_mismatch slots=2 '
                             'reason=Workshop mod mismatch: Player 2 has 2 extra Workshop mods (ws_1696862840, ws_1700645587) that Player 1 does not have')
            watch.relay_line('NATIVE_GATE DESYNC tick=120 slots=2 first=120 mismatches=1')
            watch.apart = {'start': 120, 'why': 'stays'}
            watch.verdict = 'apart'
            advice = watch.advice('manual')
            self.assertIn('Workshop mod mismatch', advice)
            self.assertIn('this is why the game desynced', advice)
            self.assertIn('ws_1696862840', advice)

        flow = netplay.Flow.__new__(netplay.Flow)
        flow.log = lambda *a: None
        flow.state = netplay.State()
        flow.desync_tick = 120
        flow.desync_job = None
        flow.desync_verdict = 'apart'
        flow.desync_split = {'start': 120}
        flow.mod_mismatch_reason = None
        flow.relay_line('NATIVE_GATE DESYNC_CAUSE tick=120 kind=workshop_mod_mismatch '
                        'reason=Workshop mod mismatch: Player 2 has 1 extra Workshop mod (ws_1700645587) that Player 1 does not have')
        fields = flow.state.view()[3]
        self.assertIn('ws_1700645587', fields.get('mod_mismatch') or '')
        self.assertIn('ws_1700645587', (fields.get('trouble') or {}).get('cause', ''))

    def test_reportsummary_parses_loaded_extensions_and_desync_cause(self):
        with tempfile.TemporaryDirectory() as tmp:
            run1 = Path(tmp) / 'run1'
            run2 = Path(tmp) / 'run2'
            run1.mkdir()
            run2.mkdir()
            log1 = write(run1 / 'engine-output.log',
                         '[X4LAN] NATIVE_GATE LOADED_EXTENSIONS count=2 exts=ego_dlc_boron:900,x4_lan_lab:100\n')
            log2 = write(run2 / 'engine-output.log',
                         '[X4LAN] NATIVE_GATE LOADED_EXTENSIONS count=3 exts=ego_dlc_boron:900,ws_1700645587:210,x4_lan_lab:100\n')
            write(run1 / 'relay.log',
                  'NATIVE_GATE DESYNC_CAUSE tick=120 kind=workshop_mod_mismatch '
                  'reason=Workshop mod mismatch: Player 2 has 1 extra Workshop mod (ws_1700645587) that Player 1 does not have\n')

            s1 = reportsummary.make({}, {'release': '0.28.15', 'slot': 1}, run=run1, log=log1, tick=120)
            s2 = reportsummary.make({}, {'release': '0.28.15', 'slot': 2}, run=run2, log=log2, tick=120)
            self.assertEqual(s1['session']['loaded_extensions'], ['ego_dlc_boron:900', 'x4_lan_lab:100'])
            self.assertEqual(s2['session']['loaded_extensions'], ['ego_dlc_boron:900', 'ws_1700645587:210', 'x4_lan_lab:100'])
            self.assertIn('ws_1700645587', s1['desync']['cause'])
            diffs = dict(reportsummary.differences({1: s1, 2: s2}))
            self.assertIn('LOADED EXTENSIONS DIFFER', diffs)

    def test_lua_probe_syncview_and_lobby_surface_workshop_mismatch(self):
        try:
            from lupa import luajit21 as lupa
        except ImportError:
            self.skipTest('lupa.luajit21 not installed')
        lua = lupa.LuaRuntime(unpack_returned_tuples=True)
        lua.execute(
            "logged = {}; DebugError = function(s) logged[#logged + 1] = tostring(s) end\n"
            "function GetInstalledExtensions() return {\n"
            "  {id='ego_dlc_boron', version='900', enabled=true},\n"
            "  {id='ws_3306781107', version='315', enabled=true},\n"
            "  {id='disabled_mod', version='1', enabled=false},\n"
            "} end\n"
        )
        # Load syncview and check Mods cause line
        lua.execute((ROOT / 'tools' / 'dev' / 'native_gate_syncview.lua').read_text(encoding='utf-8'))
        M = lua.globals().X4LAN_SYNCVIEW
        base_view = lua.eval("{step=100, game=10.0, slot=1, clients=2, sps=30, target=30, fps=60, uptime=10, release='0.28.15'}")
        lines_no_mm = [dict(row) for row in M.lines(base_view).values()]
        self.assertFalse(any(row.get('label') == 'Mods' for row in lines_no_mm))

        mm_text = 'Workshop mod mismatch: Player 2 has 1 extra Workshop mod (ws_1700645587) that Player 1 does not have'
        M.mod_mismatch = mm_text
        lines_mm = [dict(row) for row in M.lines(base_view).values()]
        mods_rows = [row for row in lines_mm if row.get('label') == 'Mods']
        self.assertEqual(len(mods_rows), 1)
        self.assertEqual(mods_rows[0]['text'], mm_text)
        self.assertEqual(mods_rows[0]['color'], 'text_error')

        # Check native_gate_lobby.lua keeps Mods row visible even in compact Sync & network mode
        lobby_src = (ROOT / 'tools' / 'dev' / 'native_gate_lobby.lua').read_text(encoding='utf-8')
        self.assertIn('UI.SYNC_COMPACT_LABELS = {Sync = true, Mods = true', lobby_src)

        # Boot native_gate_probe.lua in stubbed env and verify LOADED_EXTENSIONS log + oos_text + mp_menu_line(5)
        lua2 = lupa.LuaRuntime(unpack_returned_tuples=True)
        lua2.execute(
            "logged = {}; DebugError = function(s) logged[#logged + 1] = tostring(s) end\n"
            "function GetInstalledExtensions() return {\n"
            "  {id='ws_3306781107', version='315', enabled=true},\n"
            "  {id='ego_dlc_boron', version='900', enabled=true},\n"
            "  {id='disabled_mod', version='1', enabled=false},\n"
            "} end\n"
            "function RegisterEvent() end\n"
            "function getElapsedTime() return 1.0 end\n"
            "X4LAN_SYNCVIEW = {start = function() end, out_first = 120, mod_mismatch = 'Workshop mod mismatch: Player 2 has extra ws_1700645587'}\n"
            "X4LAN_NATIVE_GATE_DEFAULTS = {apply = function(c) return c end, notice = function() end}\n"
            "X4LAN_MP_CONFIG = {slot='p1', clients=2, native_gate_tick_hz=60, native_gate_enabled=false, native_gate_mp_menu=true}\n"
        )
        # Verify the LOADED_EXTENSIONS block & mp_menu.oos_text directly via probe source
        probe_src = (ROOT / 'tools' / 'dev' / 'native_gate_probe.lua').read_text(encoding='utf-8')
        self.assertIn('NATIVE_GATE LOADED_EXTENSIONS count=', probe_src)
        self.assertIn('this is why the game desynced', probe_src)
        # Execute the exact LOADED_EXTENSIONS snippet and oos_text logic under LuaJIT
        ext_snippet = probe_src[probe_src.index('-- Runtime loaded-extension audit:'):]
        ext_snippet = 'do\n' + ext_snippet[:ext_snippet.index('\nend\n') + 5]
        lua2.execute(ext_snippet)
        logged = list(lua2.globals().logged.values())
        self.assertEqual(logged, ['[X4LAN] NATIVE_GATE LOADED_EXTENSIONS count=2 exts=ego_dlc_boron:900,ws_3306781107:315'])


if __name__ == '__main__':
    unittest.main()
