"""Opt-out save & input journal replay transfer:
1. report-settings.json 'save' opt-out default True, persistence, X4MP_AUTO_REPORTS=0 override.
2. SAVEREPORT|0 / SAVEREPORT|1 round-trip in netplay.py + Lua UI switch rendering.
3. Master server keep_relay deduplicated save + native-inputs.jsonl.xz retention & report_save=False opt-out.
4. Master server GET/POST /api/v1/reports/<code>/save chunked upload, SHA-256 deduplication, gzip validation,
   token auth, and prune_auto() LRU / 30-day save cleanup.
5. Launcher send_entry / send_queue end-to-end against a real local Master server (upload, dedup skip,
   opt-out cancellation, pause/resume, 404 older-server fallback, save-free report.zip).
6. tools/dev/journal_replay.py from-report end-to-end reconstruction from R-XXXX / G-<game> + saves/ + .xz journal.
"""
import gzip
import hashlib
import io
import json
import lzma
import os
from pathlib import Path
import sys
import tempfile
import threading
import time
import unittest
from unittest import mock
import zipfile

sys.path.insert(0, str(Path(__file__).resolve().parent))
from master_support import HOST_IP, PLAYER_IP, RELEASE, MasterCase  # noqa: E402
import x4_widget_fake as fake  # noqa: E402

try:
    from lupa.luajit21 import LuaRuntime
except ImportError:   # pragma: no cover
    LuaRuntime = None

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / 'src'))
sys.path.insert(0, str(ROOT / 'tools/dev'))
from lockstep.launcher import extension, masterclient, netplay, report  # noqa: E402
from lockstep.master import reports  # noqa: E402
import journal_replay  # noqa: E402

GAME = '0123456789abcdef'
LOBBY_LUA = (ROOT / 'tools/dev/native_gate_lobby.lua').read_text(encoding='utf-8')


def make_gzip_save(payload=b'<savegame><info/></savegame>\n'):
    buf = io.BytesIO()
    with gzip.GzipFile(fileobj=buf, mode='wb', mtime=0) as gz:
        gz.write(payload)
    return buf.getvalue()


def make_zip(text='helper log\n'):
    buf = io.BytesIO()
    with zipfile.ZipFile(buf, 'w') as zf:
        zf.writestr('helper.log', text)
    return buf.getvalue()


def make_journal(ticks=6):
    rows = [{'tick': t, 'rows': {'1': {'blob': '', 'digest': 'a' * 64}, '2': {'blob': '', 'digest': 'a' * 64}}}
            for t in range(ticks)]
    return ''.join(json.dumps(r) + '\n' for r in rows)


class SaveSettingAndFlowTests(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.local = Path(self.tmp.name) / '.local'
        self.local.mkdir(parents=True)

    def tearDown(self):
        self.tmp.cleanup()

    def test_settings_save_defaults_true_and_persists_opt_out(self):
        self.assertEqual(report.load_settings(self.local)['save'], True)
        report.save_settings(self.local, {'auto': True, 'save': False})
        self.assertEqual(report.load_settings(self.local)['save'], False)
        raw = json.loads((self.local / report.SETTINGS).read_text(encoding='utf-8'))
        self.assertEqual(raw['save'], False)
        report.save_settings(self.local, {'auto': True, 'save': True})
        self.assertEqual(report.load_settings(self.local)['save'], True)

    def test_saved_auto_and_env_override_preserved(self):
        report.save_settings(self.local, {'auto': False, 'saved_auto': True, 'save': False})
        loaded = report.load_settings(self.local)
        self.assertTrue(loaded['auto'])
        self.assertFalse(loaded['save'])

    def test_savereport_request_parsing_and_formatting(self):
        self.assertEqual(netplay.parse_request('SAVEREPORT|0'), netplay.Request('SAVEREPORT', on=False))
        self.assertEqual(netplay.parse_request('SAVEREPORT|1'), netplay.Request('SAVEREPORT', on=True))
        self.assertIsNone(netplay.parse_request('SAVEREPORT|2'))
        self.assertIsNone(netplay.parse_request('SAVEREPORT|'))
        self.assertEqual(netplay.request_text(netplay.Request('SAVEREPORT', on=False)), 'SAVEREPORT|0')
        self.assertEqual(netplay.request_text(netplay.Request('SAVEREPORT', on=True)), 'SAVEREPORT|1')

    def _make_flow(self, env_auto='1'):
        class FakeBackend(netplay.Backend):
            def __init__(self, local):
                self.local = local

            def clipboard_set(self, text):
                pass

            def clipboard_get(self):
                return ''

            def work_folder(self):
                return self.local / 'work'

            def report_sources(self):
                return report.Sources(local=self.local, runs=self.local / 'runs')

        cfg = netplay.FlowConfig(kit=None, release=RELEASE, master_url='')
        backend = FakeBackend(self.local)
        with mock.patch.dict(os.environ, {'X4MP_AUTO_REPORTS': env_auto}, clear=False), \
                mock.patch.object(netplay, 'installed_launcher', return_value=True):
            flow = netplay.Flow(cfg, backend, netplay.Network(masterclient=None, nat=None, netifs=None, landisco=None),
                                log=lambda _t: None)
            flow.start_auto_reports()
        return flow

    def test_flow_savereport_toggle_publishes_and_persists(self):
        flow = self._make_flow(env_auto='1')
        self.assertEqual(flow.state.view()[3]['report_save'], {'on': True})
        self.assertTrue(flow.save_reports_on())

        flow.request('SAVEREPORT|0')
        self.assertEqual(flow.state.view()[3]['report_save'], {'on': False})
        self.assertFalse(flow.save_reports_on())
        self.assertFalse(report.load_settings(self.local)['save'])

        # Reloading picks up the persisted opt-out
        flow2 = self._make_flow(env_auto='1')
        self.assertEqual(flow2.state.view()[3]['report_save'], {'on': False})
        self.assertFalse(flow2.save_reports_on())

        flow2.request('SAVEREPORT|1')
        self.assertEqual(flow2.state.view()[3]['report_save'], {'on': True})
        self.assertTrue(flow2.save_reports_on())
        self.assertTrue(report.load_settings(self.local)['save'])

    def test_a_settings_file_that_opens_late_is_taken_over(self):
        report.save_settings(self.local, dict(report.load_settings(self.local), save=False))
        real, shut = Path.read_text, threading.Event()
        shut.set()

        def read(path, *args, **kwargs):
            if path.name == report.SETTINGS and shut.is_set():
                raise PermissionError(13, 'in use')
            return real(path, *args, **kwargs)

        with mock.patch.object(Path, 'read_text', read), mock.patch.object(report, 'READ_GAP_S', 0), \
                mock.patch.object(netplay.Flow, 'SETTINGS_POLL_S', 0.02):
            flow = self._make_flow(env_auto='1')
            shown = flow.state.view()[3]
            self.assertEqual((shown['report_auto']['on'], shown['report_host']['on']), (False, False))
            self.assertFalse(flow.save_reports_on())   # nothing is sent while the player's word is not known
            flow.request('REPORTNAME|0')
            shut.clear()
            end = time.monotonic() + 10
            while 'unread' in flow.report_settings and time.monotonic() < end:
                time.sleep(0.02)
            time.sleep(0.1)
        shown = flow.state.view()[3]
        self.assertEqual([shown[name]['on'] for name in ('report_auto', 'report_host', 'report_save', 'report_name')],
                         [True, True, False, False])
        kept = report.load_settings(self.local)
        self.assertEqual([kept[name] for name in ('auto', 'host', 'save', 'report_name')], [True, True, False, False])

    def test_env_auto_reports_zero_disables_save_transfer(self):
        flow = self._make_flow(env_auto='0')
        self.assertFalse(flow.report_settings['auto'])
        self.assertFalse(flow.save_reports_on())
        # Underlying file keeps player's preference intact (saved_auto)
        flow.request('SAVEREPORT|1')
        self.assertFalse(flow.save_reports_on())   # still off because auto is False

    def test_auto_off_disables_save_transfer(self):
        flow = self._make_flow(env_auto='1')
        self.assertTrue(flow.save_reports_on())
        flow.request('AUTOREPORT|0')
        self.assertFalse(flow.save_reports_on())


@unittest.skipUnless(LuaRuntime, 'needs lupa (LuaJIT)')
class LuaSaveSwitchViewTests(unittest.TestCase):
    def test_save_replay_switch_renders_and_sends_savereport(self):
        import test_native_gate_lobby_views as view_tests
        lua = LuaRuntime()
        lua.execute(view_tests.BASE + fake.WIDGETS + fake.MENU
                    + "\nX4LAN_CONFIG = {enabled = false, lobby = {netplay = true}}\n")
        lua.execute(LOBBY_LUA)
        lua.execute('X4LAN_LOBBY.SECOND_CLICK_S = 0; X4LAN_LOBBY.TAKEN_HOLD_S = 0')
        g = lua.globals()
        g.scripts.onUpdate()

        state = "{stamp = 1, phase = 'idle', lines = {}, report_save = {on = true}}"
        lua.execute('X4LAN_LOBBY.state = ' + state)
        g.menu.submenuHandler('x4lan_lobby')
        drawn = fake.Drawn(lua, g)
        self.assertEqual(fake.lua_list(g.widget_errors), [])
        self.assertIn('Send save & inputs for replay tests', drawn.texts())
        self.assertTrue(any("holds the players' names and the chat" in tip for tip in drawn.tips()))
        drawn.press('On')

        state_off = "{stamp = 2, phase = 'idle', lines = {}, report_save = {on = false}}"
        lua.execute('X4LAN_LOBBY.state = ' + state_off)
        g.menu.submenuHandler('x4lan_lobby')
        drawn = fake.Drawn(lua, g)
        drawn.press('Off')

        prefix = '[X4LAN] LOBBY REQUEST '
        reqs = [t[len(prefix):] for t in fake.lua_list(g.logs) if t.startswith(prefix)]
        self.assertEqual(reqs, ['SAVEREPORT|0', 'SAVEREPORT|1'])

        # AUTO_TIP must not contradict the separate save toggle
        auto_tip = str(lua.eval('X4LAN_MP_UI.AUTO_TIP'))
        save_tip = str(lua.eval('X4LAN_MP_UI.SAVE_TIP'))
        self.assertNotIn('(no saves,', auto_tip)
        self.assertIn('separately', auto_tip)
        self.assertIn('Off:', save_tip)


class MasterSaveStoreTests(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.root = Path(self.tmp.name)
        self.now = [1_700_000_000.0]
        self.store = reports.ReportStore(self.root / 'reports', 1 << 30, clock=lambda: self.now[0],
                                         log=lambda _t: None, auto_bytes_max=10 << 20, save_bytes_max=5000)

    def tearDown(self):
        self.tmp.cleanup()

    def _relay_and_game_dirs(self, name='g1', save_bytes=None, journal_text=None):
        relay = self.root / f'relay-{name}'
        relay.mkdir(parents=True, exist_ok=True)
        (relay / 'relay.log').write_text('NATIVE_GATE RELAY READY\nNATIVE_GATE PLAN epoch=1 k=4 lag=5 pilot_delay=5\n')
        (relay / 'desync-status.json').write_text(json.dumps({'desync': False, 'tick': 5}))
        (relay / 'native-inputs.jsonl').write_text(journal_text if journal_text is not None else make_journal(6))
        game_dir = self.root / f'game-{name}'
        game_dir.mkdir(parents=True, exist_ok=True)
        (game_dir / 'session-save.xml.gz').write_bytes(save_bytes if save_bytes is not None else make_gzip_save(b'save-A' * 100))
        (game_dir / 'play-recipe.json').write_text(json.dumps({'kind': 'x4ls-play-recipe', 'version': 1, 'players': 2,
                                                               'mode': 'coop', 'minutes': 40, 'set': [], 'open': [],
                                                               'join_mode': 'report', 'lua_block': '', 'full_logs': False,
                                                               'gate_dll_sha': '0' * 64}))
        (game_dir / 'session.json').write_text(json.dumps({'players': 2, 'mode': 'coop'}))
        return relay, game_dir

    def test_keep_relay_retains_journal_and_deduplicates_save(self):
        save_data = make_gzip_save(b'shared-universe-payload-' * 120)
        save_sha = hashlib.sha256(save_data).hexdigest()
        r1, g1 = self._relay_and_game_dirs('one', save_bytes=save_data)
        with mock.patch.object(reports, 'RELAY_PACK_OVER', 100):
            f1 = self.store.keep_relay('0123456789abcdef', RELEASE, r1, players=2, step=5,
                                       game_dir=g1, keep_replay=True)
        self.assertTrue((f1 / 'native-inputs.jsonl.xz').is_file())
        self.assertTrue((f1 / 'replay' / 'play-recipe.json').is_file())
        self.assertTrue((f1 / 'replay' / 'session.json').is_file())
        bundle1 = json.loads((f1 / 'replay-bundle.json').read_text(encoding='utf-8'))
        self.assertEqual(bundle1['save_sha256'], save_sha)
        self.assertEqual(bundle1['save_bytes'], len(save_data))
        self.assertEqual(bundle1['journal'], 'native-inputs.jsonl.xz')
        self.assertEqual(bundle1['recipe'], 'replay/play-recipe.json')
        self.assertEqual(bundle1['session'], 'replay/session.json')
        self.assertEqual((self.store.saves_dir / f'{save_sha}.xml.gz').read_bytes(), save_data)
        meta1 = json.loads((self.store.saves_dir / f'{save_sha}.json').read_text(encoding='utf-8'))
        self.assertEqual(meta1['games'], ['0123456789abcdef'])

        # Second game with identical save deduplicates cleanly and updates last_at
        self.now[0] += 500
        r2, g2 = self._relay_and_game_dirs('two', save_bytes=save_data)
        f2 = self.store.keep_relay('fedcba9876543210', RELEASE, r2, players=2, step=5,
                                   game_dir=g2, keep_replay=True)
        self.assertIsNotNone(f2)
        self.assertEqual(len(list(self.store.saves_dir.glob('*.xml.gz'))), 1)
        meta2 = json.loads((self.store.saves_dir / f'{save_sha}.json').read_text(encoding='utf-8'))
        self.assertEqual(meta2['first_at'], meta1['first_at'])
        self.assertGreater(meta2['last_at'], meta1['last_at'])
        self.assertEqual(meta2['games'], ['0123456789abcdef', 'fedcba9876543210'])

    def test_keep_relay_respects_keep_replay_false(self):
        r1, g1 = self._relay_and_game_dirs('optout')
        folder = self.store.keep_relay('1111222233334444', RELEASE, r1, players=2, step=5,
                                       game_dir=g1, keep_replay=False)
        self.assertIsNotNone(folder)
        self.assertTrue((folder / 'relay.log').is_file())
        self.assertFalse((folder / 'native-inputs.jsonl').exists())
        self.assertFalse((folder / 'native-inputs.jsonl.xz').exists())
        self.assertFalse((folder / 'replay').exists())
        self.assertFalse((folder / 'replay-bundle.json').exists())
        self.assertFalse(self.store.saves_dir.exists())

    def test_prune_auto_evicts_lru_and_expired_saves(self):
        # save_bytes_max = 5000. Store 3 saves (~2000 bytes each) -> LRU eviction drops oldest last_at
        s1 = make_gzip_save(os.urandom(1800))
        s2 = make_gzip_save(os.urandom(1800))
        s3 = make_gzip_save(os.urandom(1800))
        p1, p2, p3 = self.root / 's1.gz', self.root / 's2.gz', self.root / 's3.gz'
        p1.write_bytes(s1)
        p2.write_bytes(s2)
        p3.write_bytes(s3)
        # Allow temporarily storing all 3 before lowering cap to test LRU prune
        self.store.save_bytes_max = 20_000
        sha1, _, _ = self.store.store_save_file(p1, game_id='g1')
        self.now[0] += 10
        sha2, _, _ = self.store.store_save_file(p2, game_id='g2')
        self.now[0] += 10
        sha3, _, _ = self.store.store_save_file(p3, game_id='g3')
        # Touch s1 again so s2 becomes the LRU save!
        self.now[0] += 10
        self.store.store_save_file(p1, game_id='g4')

        self.store.save_bytes_max = len(s1) + len(s3) + 100
        pruned = self.store.prune_auto()
        self.assertEqual(pruned, 1)
        self.assertTrue(self.store.has_save(sha1))
        self.assertFalse(self.store.has_save(sha2))   # LRU evicted!
        self.assertTrue(self.store.has_save(sha3))
        self.assertFalse(self.store.save_meta_path(sha2).exists())

        # Advance past AUTO_KEEP_S (30 days): remaining saves expire
        self.now[0] += reports.AUTO_KEEP_S + 5
        pruned2 = self.store.prune_auto()
        self.assertEqual(pruned2, 2)
        self.assertFalse(self.store.has_save(sha1))
        self.assertFalse(self.store.has_save(sha3))


class MasterSaveApiAndEndToEndTests(MasterCase):
    def test_create_game_report_save_opt_out_stops_relay_retention(self):
        client = masterclient.MasterClient(f'http://127.0.0.1:{self.port}')
        save_data = make_gzip_save(b'host-save-content' * 20)
        save_sha = hashlib.sha256(save_data).hexdigest()
        game_opt_out = client.create_game('PrivateOptOut', False, RELEASE, 2, save_sha, report_save=False)
        game_default = client.create_game('DefaultOn', False, RELEASE, 2, save_sha)
        self.assertFalse(self.master.games[game_opt_out['game_id']].report_save)
        self.assertTrue(self.master.games[game_default['game_id']].report_save)

        with tempfile.TemporaryDirectory() as tmp:
            tmp = Path(tmp)
            save_file = tmp / 'session-save.xml.gz'
            save_file.write_bytes(save_data)
            recipe_file = tmp / 'play-recipe.json'
            recipe_file.write_text(json.dumps({'kind': 'x4ls-play-recipe', 'version': 1, 'players': 2, 'mode': 'coop'}))
            for g in (game_opt_out, game_default):
                client.upload(g['game_id'], g['secret'], 'session-save.xml.gz', save_file)
                client.upload(g['game_id'], g['secret'], 'play-recipe.json', recipe_file)

            class FakeRelay:
                def __init__(self, port, run_dir):
                    self.port = port
                    self.run_dir = run_dir
                    self.status_file = run_dir / 'desync-status.json'

                def step(self):
                    return 42

                def stop(self):
                    pass

            for idx, (g, expect_replay) in enumerate(((game_opt_out, False), (game_default, True))):
                rdir = tmp / f'r{idx}'
                rdir.mkdir()
                (rdir / 'relay.log').write_text('NATIVE_GATE RELAY READY\nNATIVE_GATE PLAN epoch=1 k=4 lag=5 pilot_delay=5\n')
                (rdir / 'desync-status.json').write_text(json.dumps({'desync': False, 'tick': 42}))
                (rdir / 'native-inputs.jsonl').write_text(make_journal(4))
                port = self.relay_ports[idx]
                self.master.pool.taken.add(port)
                self.master.games[g['game_id']].relay = FakeRelay(port, rdir)
                self.master.finish(self.master.games[g['game_id']], 'done')
                kept = next((self.data / 'reports').glob(f'*/G-{g["game_id"]}'))
                self.assertEqual((kept / 'replay-bundle.json').is_file(), expect_replay)
                self.assertEqual((kept / 'native-inputs.jsonl').is_file(), expect_replay)
                if expect_replay:
                    bundle = json.loads((kept / 'replay-bundle.json').read_text(encoding='utf-8'))
                    self.assertEqual(bundle['save_sha256'], save_sha)
                    self.assertTrue((self.data / 'reports' / 'saves' / f'{save_sha}.xml.gz').is_file())

    def test_save_endpoints_auth_gzip_chunking_and_dedup(self):
        client = masterclient.MasterClient(f'http://127.0.0.1:{self.port}')
        with tempfile.TemporaryDirectory() as tmp:
            tmp = Path(tmp)
            zpath = tmp / 'r.zip'
            zpath.write_bytes(make_zip())
            r1 = client.send_report(zpath, GAME, RELEASE, 1, 'ended', auto=True)
            code1, tok1 = r1['code'], r1['log_token']

            save_data = make_gzip_save(os.urandom(90_000))
            save_sha = hashlib.sha256(save_data).hexdigest()
            save_path = tmp / 'session-save.xml.gz'
            save_path.write_bytes(save_data)

            # Invalid token rejected on GET and POST
            with self.assertRaises(masterclient.MasterError) as err:
                client.has_report_save(code1, '0' * 32, save_sha)
            self.assertEqual(err.exception.code, 'forbidden')
            with self.assertRaises(masterclient.MasterError) as err:
                client.send_save_part(code1, '0' * 32, 'save', 0, 1, save_path, 0, len(save_data), len(save_data), save_sha)
            self.assertEqual(err.exception.code, 'forbidden')
            with self.assertRaises(masterclient.MasterError) as err:
                client.has_report_save('R-ZZZZ', tok1, save_sha)
            self.assertEqual(err.exception.code, 'not_found')

            # Not stored yet
            check = client.has_report_save(code1, tok1, save_sha)
            self.assertEqual(check['have'], False)

            # Non-gzip save is rejected
            bad_path = tmp / 'notgz.bin'
            bad_bytes = b'NOT A GZIP FILE' * 10
            bad_path.write_bytes(bad_bytes)
            with self.assertRaises(masterclient.MasterError) as err:
                client.send_save_part(code1, tok1, 'save', 0, 1, bad_path, 0, len(bad_bytes),
                                      len(bad_bytes), hashlib.sha256(bad_bytes).hexdigest())
            self.assertEqual(err.exception.code, 'not_gzip')

            # Multi-part chunked upload of valid gzip save
            step = 32 * 1024
            count = -(-len(save_data) // step)
            for idx in range(count):
                off = idx * step
                ans = client.send_save_part(code1, tok1, 'save', idx, count, save_path,
                                            off, min(step, len(save_data) - off), len(save_data), save_sha)
            self.assertTrue(ans['complete'])
            self.assertFalse(ans['already_have'])
            self.assertEqual((self.data / 'reports' / 'saves' / f'{save_sha}.xml.gz').read_bytes(), save_data)

            # Second report: GET with link=1 hits dedup and links replay-bundle.json in one tiny request
            r2 = client.send_report(zpath, GAME, RELEASE, 2, 'ended', auto=True)
            code2, tok2 = r2['code'], r2['log_token']
            check2 = client.has_report_save(code2, tok2, save_sha, link=True)
            self.assertTrue(check2['have'])
            self.assertTrue(check2['linked'])
            f2 = next((self.data / 'reports').glob(f'*/{code2}'))
            bundle2 = json.loads((f2 / 'replay-bundle.json').read_text(encoding='utf-8'))
            self.assertEqual(bundle2['save_sha256'], save_sha)
            self.assertEqual(bundle2['save_bytes'], len(save_data))

            # Third report: POST without GET immediately returns already_have=True and links
            r3 = client.send_report(zpath, GAME, RELEASE, 1, 'ended', auto=True)
            ans3 = client.send_save_part(r3['code'], r3['log_token'], 'save', 0, count, save_path,
                                         0, step, len(save_data), save_sha)
            self.assertTrue(ans3['already_have'])
            self.assertTrue(ans3['complete'])
            f3 = next((self.data / 'reports').glob(f'*/{r3["code"]}'))
            self.assertEqual(json.loads((f3 / 'replay-bundle.json').read_text())['save_sha256'], save_sha)

            # Save rows do NOT pollute GET /api/v1/reports/game/<id>
            listed = client.game_reports(GAME)
            self.assertEqual(len(listed), 3)
            self.assertTrue(all(row['kind'] == 'ended' for row in listed))

    def test_launcher_send_queue_end_to_end_upload_dedup_cancel_and_404(self):
        client = masterclient.MasterClient(f'http://127.0.0.1:{self.port}')
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            local = root / '.local'
            run = local / 'runs' / '20261221-120000-lobby1'
            run.mkdir(parents=True)
            (local / 'helper.log').write_text('helper started\n')
            (run / 'relay.log').write_text('NATIVE_GATE RELAY READY\nNATIVE_GATE PLAN epoch=1 k=4 lag=5 pilot_delay=5\n'
                                           'player from 8.8.8.8 C:\\Users\\Alice\\x\n')
            (run / 'native-inputs.jsonl').write_text(make_journal(8), encoding='ascii', newline='\n')
            sess = root / 'session'
            overlay = sess / 'overlay'
            overlay.mkdir(parents=True)
            save_data = make_gzip_save(os.urandom(70_000))
            save_sha = hashlib.sha256(save_data).hexdigest()
            (sess / 'session-save.xml.gz').write_bytes(save_data)
            (overlay / 'play-recipe.json').write_text(json.dumps({'kind': 'x4ls-play-recipe', 'version': 1, 'players': 2,
                                                                  'mode': 'coop', 'minutes': 40}))
            (sess / 'session.json').write_text(json.dumps({'players': 2, 'mode': 'coop', 'snapshot': {
                'path': 'C:\\Users\\Alice\\x\\session-save.xml.gz', 'sha256': save_sha}}))

            sources = report.Sources(local=local, runs=local / 'runs', current=run,
                                     session=(overlay, sess / 'session-save.xml.gz'))
            lines = []
            with mock.patch.object(report, 'SAVE_PART_MAX', 32 * 1024), \
                    mock.patch.object(report, 'LOG_PAUSE_S', 0):
                # 1) Queue with save_enabled=True; verify report.zip stays 100% save-free!
                q1 = report.queue_report(sources, {'game': GAME, 'release': RELEASE, 'slot': 1, 'kind': 'ended'},
                                         log=lines.append, logs=[], save_enabled=True)
                with zipfile.ZipFile(q1) as zf:
                    self.assertFalse(any(name.endswith('.xml.gz') for name in zf.namelist()))
                    self.assertFalse(any('native-inputs.jsonl' in name for name in zf.namelist()))

                # Send to real Master server -> multi-part upload of save + recipe + session + journal.xz + scrubbed relay_log.xz
                sent = report.send_queue(local, client, log=lines.append, errors=(OSError, masterclient.MasterError))
                self.assertEqual(len(sent), 1)
                code1 = sent[0][0]
                self.assertEqual(report.queued(local), [])
                folder1 = next((self.data / 'reports').glob(f'*/{code1}'))
                bundle1 = json.loads((folder1 / 'replay-bundle.json').read_text(encoding='utf-8'))
                self.assertEqual(bundle1['save_sha256'], save_sha)
                self.assertEqual(bundle1['recipe'], 'replay/play-recipe.json')
                self.assertEqual(bundle1['session'], 'replay/session.json')
                self.assertEqual(bundle1['journal'], 'replay/native-inputs.jsonl.xz')
                self.assertEqual(bundle1['relay_log'], 'replay/relay.log.xz')
                # Verify journal decompresses identically and relay_log was scrubbed of IP & username!
                self.assertEqual(lzma.decompress((folder1 / 'replay' / 'native-inputs.jsonl.xz').read_bytes()).decode(),
                                 make_journal(8))
                relay_txt = lzma.decompress((folder1 / 'replay' / 'relay.log.xz').read_bytes()).decode()
                self.assertNotIn('8.8.8.8', relay_txt)
                self.assertNotIn('Alice', relay_txt)
                self.assertIn('NATIVE_GATE PLAN', relay_txt)
                # the two small files went through the cleaner as well (27 Dec: the folder of the PC's user stood in them)
                self.assertEqual(json.loads((folder1 / 'replay' / 'session.json').read_text(encoding='utf-8')),
                                 {'players': 2, 'mode': 'coop', 'snapshot': {'path': 'session-save.xml.gz', 'sha256': save_sha}})
                self.assertEqual(json.loads((folder1 / 'replay' / 'play-recipe.json').read_text(encoding='utf-8')),
                                 json.loads((overlay / 'play-recipe.json').read_text(encoding='utf-8')))

                # 2) Second report with same save -> dedup hit skips save upload!
                report.queue_report(sources, {'game': GAME, 'release': RELEASE, 'slot': 1, 'kind': 'ended'},
                                    log=lines.append, logs=[], save_enabled=True)
                with mock.patch.object(client, 'send_save_part', wraps=client.send_save_part) as spy:
                    sent2 = report.send_queue(local, client, log=lines.append, errors=(OSError, masterclient.MasterError))
                self.assertEqual(len(sent2), 1)
                # send_save_part should NEVER be called with kind='save' on the dedup hit!
                save_calls = [call for call in spy.call_args_list if call.args[2] == 'save']
                self.assertEqual(save_calls, [])
                folder2 = next((self.data / 'reports').glob(f'*/{sent2[0][0]}'))
                self.assertEqual(json.loads((folder2 / 'replay-bundle.json').read_text())['save_sha256'], save_sha)

                # 3) Opt-out cancellation: saves_allowed returns False -> immediately cancels replay upload & completes
                report.queue_report(sources, {'game': GAME, 'release': RELEASE, 'slot': 1, 'kind': 'ended'},
                                    log=lines.append, logs=[], save_enabled=True)
                with mock.patch.object(client, 'send_save_part', wraps=client.send_save_part) as spy:
                    sent3 = report.send_queue(local, client, log=lines.append, errors=(OSError, masterclient.MasterError),
                                              saves_allowed=lambda: False)
                self.assertEqual(len(sent3), 1)
                self.assertEqual(spy.call_count, 0)
                self.assertEqual(report.queued(local), [])
                folder3 = next((self.data / 'reports').glob(f'*/{sent3[0][0]}'))
                self.assertFalse((folder3 / 'replay-bundle.json').exists())

                # 4) Older server returning 404 on /save -> marks gone and finishes cleanly without infinite retries
                class OlderMaster:
                    def send_report(self, path, *args, **kwargs):
                        return {'code': 'R-OLD1', 'size': Path(path).stat().st_size, 'log_token': 'a' * 32, 'others': []}

                    def has_report_save(self, *args, **kwargs):
                        raise masterclient.MasterError('not_found', 'no such endpoint', 404)

                    def send_save_part(self, *args, **kwargs):
                        raise AssertionError('should not be called after 404')

                report.queue_report(sources, {'game': GAME, 'release': RELEASE, 'slot': 1, 'kind': 'ended'},
                                    log=lines.append, logs=[], save_enabled=True)
                sent4 = report.send_queue(local, OlderMaster(), log=lines.append,
                                          errors=(OSError, masterclient.MasterError))
                self.assertEqual([c for c, _e in sent4], ['R-OLD1'])
                self.assertEqual(report.queued(local), [])
                self.assertTrue(any('404' in line for line in lines))

                # 5) Pause mid-upload when a game starts (may_go=False) and resume without re-sending part 0
                save_data2 = make_gzip_save(os.urandom(75_000))
                save_sha2 = hashlib.sha256(save_data2).hexdigest()
                (sess / 'session-save.xml.gz').write_bytes(save_data2)
                report.queue_report(sources, {'game': GAME, 'release': RELEASE, 'slot': 1, 'kind': 'ended'},
                                    log=lines.append, logs=[], save_enabled=True)
                allowed = [True]
                orig_send = client.send_save_part
                sent_save_indices = []

                def pause_after_part0(code, token, kind, index, *args, **kwargs):
                    ans = orig_send(code, token, kind, index, *args, **kwargs)
                    if kind == 'save':
                        sent_save_indices.append(index)
                        if index == 0:
                            allowed[0] = False   # simulate a game starting right after part 0
                    return ans

                with mock.patch.object(client, 'send_save_part', side_effect=pause_after_part0):
                    sent5 = report.send_queue(local, client, log=lines.append,
                                              errors=(OSError, masterclient.MasterError),
                                              may_send=lambda: allowed[0])
                    self.assertEqual(len(sent5), 1)
                    self.assertEqual(sent_save_indices, [0])
                    self.assertEqual(len(report.queued(local)), 1)   # paused cleanly in queue
                    allowed[0] = True
                    resumed = report.send_queue(local, client, log=lines.append,
                                                errors=(OSError, masterclient.MasterError))
                    self.assertEqual(resumed, [])   # zip was already sent; remaining parts finished
                self.assertEqual(report.queued(local), [])
                self.assertEqual(sent_save_indices[0], 0)
                self.assertEqual(sent_save_indices.count(0), 1)      # part 0 NOT re-sent!
                self.assertTrue((self.data / 'reports' / 'saves' / f'{save_sha2}.xml.gz').is_file())


class JournalReplayFromReportTests(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.root = Path(self.tmp.name)

    def tearDown(self):
        self.tmp.cleanup()

    def _make_report_tree(self):
        reports_root = self.root / 'reports'
        saves_dir = reports_root / 'saves'
        saves_dir.mkdir(parents=True)
        save_data = make_gzip_save(b'<savegame><info/></savegame>\n')
        save_sha = hashlib.sha256(save_data).hexdigest()
        (saves_dir / f'{save_sha}.xml.gz').write_bytes(save_data)

        day_dir = reports_root / '2026-12-21'
        r_dir = day_dir / 'R-7KQ2'
        g_dir = day_dir / f'G-{GAME}'
        (r_dir).mkdir(parents=True)
        (g_dir / 'replay').mkdir(parents=True)

        (r_dir / 'meta.json').write_text(json.dumps({'code': 'R-7KQ2', 'game': GAME}), encoding='utf-8')
        # Relay G-<game> holds compressed journal, compressed relay.log, play-recipe.json, session.json, replay-bundle.json
        (g_dir / 'native-inputs.jsonl.xz').write_bytes(lzma.compress(make_journal(5).encode('ascii')))
        (g_dir / 'relay.log.xz').write_bytes(lzma.compress(
            b'NATIVE_GATE RELAY READY\nNATIVE_GATE PLAN epoch=1 k=6 lag=7 pilot_delay=9 rtt_p90_ms=140\n'))
        recipe = {'kind': 'x4ls-play-recipe', 'version': 1, 'players': 2, 'mode': 'coop', 'minutes': 40,
                  'set': ['native_gate_play_mode=true'], 'open': [], 'join_mode': 'report', 'lua_block': 'Pause',
                  'full_logs': False, 'gate_dll_sha': '0' * 64, 'save_every': 15}
        (g_dir / 'replay' / 'play-recipe.json').write_text(json.dumps(recipe), encoding='utf-8')
        (g_dir / 'replay' / 'session.json').write_text(json.dumps({'players': 2, 'mode': 'coop'}), encoding='utf-8')
        (g_dir / 'replay-bundle.json').write_text(json.dumps({
            'save_sha256': save_sha, 'save_bytes': len(save_data),
            'recipe': 'replay/play-recipe.json', 'session': 'replay/session.json',
            'journal': 'native-inputs.jsonl.xz', 'relay_log': 'relay.log.xz',
        }), encoding='utf-8')
        return r_dir, g_dir, saves_dir, save_sha, save_data

    def test_from_report_rebuilds_overlay_and_prepares_runnable_out(self):
        r_dir, g_dir, _saves_dir, save_sha, save_data = self._make_report_tree()
        dll = self.root / 'x4lan_gate_64.dll'
        dll.write_bytes(b'fake-dll-bytes')
        out = self.root / 'replay-out'
        fake_game = self.root / 'X4Foundations'
        seen_calls = []

        def fake_rebuild(recipe_path, save_path, dll_path, out_overlay, session_path=None):
            seen_calls.append((recipe_path, save_path, dll_path, out_overlay, session_path))
            # Verify build_overlay_command builds valid args
            recipe = json.loads(Path(recipe_path).read_text(encoding='utf-8'))
            cmd = journal_replay.build_overlay_command(recipe, save_path, dll_path, out_overlay, session_path)
            self.assertIn('--players', cmd)
            self.assertIn('--session', cmd)
            self.assertIn('--set', cmd)
            # Create minimal valid overlay
            for name, text in (('ui/config.lua.append', 'X4LAN_CONFIG.port = @X4LANE_PORT@\n'),
                               ('ui.xml.files', 'ui/x.lua\n'),
                               ('play-recipe.json', Path(recipe_path).read_text(encoding='utf-8'))):
                p = Path(out_overlay) / name
                p.parent.mkdir(parents=True, exist_ok=True)
                p.write_text(text, encoding='utf-8')
            (Path(out_overlay) / 'native').mkdir(parents=True, exist_ok=True)
            (Path(out_overlay) / 'native' / 'x4lan_gate_64.dll').write_bytes(Path(dll_path).read_bytes())
            journal_replay.write_manifest(out_overlay)
            return Path(out_overlay)

        with mock.patch.object(journal_replay, 'rebuild_overlay', side_effect=fake_rebuild):
            rc = journal_replay.main(['from-report', str(r_dir), '--out', str(out),
                                      '--dll', str(dll), '--game', str(fake_game),
                                      '--set', 'X4LAN_CONFIG.native_gate_trace_window = {1,2}'])
        self.assertEqual(rc, 0)
        self.assertEqual(len(seen_calls), 1)
        self.assertEqual((out / 'session-save.xml.gz').read_bytes(), save_data)
        self.assertEqual((out / 'journal.jsonl').read_text(encoding='ascii'), make_journal(5))
        self.assertIn('NATIVE_GATE PLAN epoch=1 k=6', (out / 'recorded-relay.log').read_text(encoding='utf-8'))
        self.assertEqual((out / 'overlay' / 'native' / 'x4lan_gate_64.dll').read_bytes(), b'fake-dll-bytes')
        self.assertEqual(len(extension.verify_overlay(out / 'overlay')), 4)
        info = json.loads((out / 'replay.json').read_text(encoding='utf-8'))
        self.assertEqual((info['plan'], info['players'], info['last_tick'], info['save_sha256']), ('6:9', 2, 4, save_sha))
        self.assertEqual(info['relay_dir'], str(g_dir))
        line = journal_replay.play_line(out, info)
        self.assertIn(f'--game "{fake_game}"', line)
        self.assertIn('--replay-journal', line)
        self.assertIn('--replay-plan 6:9', line)

    def test_from_report_with_explicit_session_skips_rebuild(self):
        _r_dir, g_dir, _saves_dir, _save_sha, _save_data = self._make_report_tree()
        sess = self.root / 'explicit-session'
        overlay = sess / 'overlay'
        for name, text in (('ui/config.lua.append', 'X4LAN_CONFIG.port = @X4LANE_PORT@\n'),
                           ('ui.xml.files', 'ui/x.lua\n'),
                           ('native/x4lan_gate_64.dll', 'existing-dll')):
            p = overlay / name
            p.parent.mkdir(parents=True, exist_ok=True)
            p.write_text(text, encoding='utf-8')
        journal_replay.write_manifest(overlay)
        (sess / 'session-save.xml.gz').write_bytes(b'explicit-save')

        out = self.root / 'replay-explicit'
        with mock.patch.object(journal_replay, 'rebuild_overlay') as rebuild_spy:
            rc = journal_replay.main(['from-report', str(g_dir), '--out', str(out), '--session', str(sess)])
        self.assertEqual(rc, 0)
        rebuild_spy.assert_not_called()
        self.assertEqual((out / 'session-save.xml.gz').read_bytes(), b'explicit-save')
        self.assertEqual((out / 'overlay' / 'native' / 'x4lan_gate_64.dll').read_text(), 'existing-dll')


if __name__ == '__main__':
    unittest.main()
