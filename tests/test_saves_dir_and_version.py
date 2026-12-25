"""Tests for custom saves folder selection/relocation and hosting-menu version display."""
import hashlib
import json
import sys
import tempfile
from pathlib import Path
import unittest
from unittest import mock

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / 'src'))
sys.path.insert(0, str(ROOT / 'tools'))

from lockstep.launcher import game, mods, netkit, netplay, savedgames, saves
import make_release_kit


def _write_fake_save(folder: Path, stem: str = 'c1-t60', game_id: str = 'a1b2c3d4e5f60708'):
    folder.mkdir(parents=True, exist_ok=True)
    save_path = folder / f'{stem}.xml.gz'
    payload = b'fake-save-bytes-' + stem.encode()
    save_path.write_bytes(payload)
    sha = hashlib.sha256(payload).hexdigest()
    sidecar = folder / f'{stem}.json'
    sidecar.write_text(json.dumps({
        'format': saves.SIDECAR_FORMAT,
        'kind': 'periodic',
        'file': save_path.name,
        'sha256': sha,
        'size': len(payload),
        'tick': 60,
        'collected': '2026-12-20 12:00:00',
        'game': {'id': game_id, 'name': 'Test Campaign', 'mode': 'coop', 'start': 'x4ep1_gamestart_discover'},
        'session': {'players': 2, 'mode': 'coop', 'start': 'x4ep1_gamestart_discover'},
        'recipe': {'tick_hz': 30},
        'slots': {'1': {'name': 'Host'}},
    }), encoding='utf-8')
    return save_path, sidecar


class CustomSavesFolderTests(unittest.TestCase):
    def test_settings_round_trip_and_default_runs(self):
        with tempfile.TemporaryDirectory() as tmp:
            local = Path(tmp) / 'local'
            default_root = Path(tmp) / 'repo'
            self.assertIsNone(game.chosen_saves_folder(local=local))
            self.assertEqual(game.default_runs(root=default_root, local=local), default_root / '.local/runs')

            target = Path(tmp) / 'D_drive_saves'
            saved = game.save_saves_folder(target, local=local)
            self.assertEqual(saved, target.resolve())
            self.assertEqual(game.chosen_saves_folder(local=local), target.resolve())
            self.assertEqual(game.default_runs(root=default_root, local=local), target.resolve())

            self.assertIsNone(game.save_saves_folder(None, local=local))
            self.assertIsNone(game.chosen_saves_folder(local=local))
            self.assertEqual(game.default_runs(root=default_root, local=local), default_root / '.local/runs')

    def test_savedgames_finds_both_run_folders_and_loose_moved_saves(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            _write_fake_save(root / '20261220-120000-lobby1' / 'saves', 'c1-t60', '1111111111111111')
            _write_fake_save(root, 'moved-c1-t120', '2222222222222222')
            _write_fake_save(root / 'saves', 'direct-c1-t180', '3333333333333333')
            (root / 'summary.json').write_text('{"not": "a save"}', encoding='utf-8')

            files = savedgames.save_files(root)
            names = {p.name for p in files}
            self.assertIn('c1-t60.json', names)
            self.assertIn('moved-c1-t120.json', names)
            self.assertIn('direct-c1-t180.json', names)

    def test_relocate_saves_moves_run_and_loose_saves(self):
        with tempfile.TemporaryDirectory() as tmp:
            old_dir = Path(tmp) / 'boot_c'
            new_dir = Path(tmp) / 'data_d'
            _write_fake_save(old_dir / '20261220-120000-lobby1' / 'saves', 'c1-t60', '1111111111111111')
            _write_fake_save(old_dir, 'loose-t120', '2222222222222222')

            moved = saves.relocate_saves(old_dir, new_dir)
            self.assertEqual(moved, 2)
            self.assertTrue((new_dir / '20261220-120000-lobby1' / 'saves' / 'c1-t60.xml.gz').is_file())
            self.assertTrue((new_dir / 'loose-t120.xml.gz').is_file())
            self.assertFalse((old_dir / '20261220-120000-lobby1' / 'saves' / 'c1-t60.xml.gz').exists())
            self.assertFalse((old_dir / 'loose-t120.xml.gz').exists())
            # Nested/same destination is a safe no-op
            self.assertEqual(saves.relocate_saves(new_dir, new_dir), 0)
            self.assertEqual(saves.relocate_saves(new_dir, new_dir / 'sub'), 0)

    def test_a_save_in_use_all_the_time_stays_behind_and_the_player_is_told_where(self):
        with tempfile.TemporaryDirectory() as tmp:
            old_runs, new_runs = Path(tmp) / 'old_runs', Path(tmp) / 'new_runs'
            for run in ('20261220-120000-lobby1', '20261221-120000-lobby1'):
                _write_fake_save(old_runs / run / 'saves', 'c1-t60')
            real, notes, current = saves._move_replace, [], {'dir': old_runs}

            def move(source, target):
                if '20261220' in str(source):
                    raise PermissionError(13, 'The process cannot access the file')
                return real(source, target)

            flow = mock.Mock(backend=mock.Mock(set_saves_folder=lambda folder: current.update(dir=folder)),
                             saved_games_folder=lambda: old_runs, note=notes.append)
            with mock.patch.object(saves, '_move_replace', move), mock.patch.object(saves.time, 'sleep'):
                netplay.Flow.change_saves_folder(flow, str(new_runs))
            self.assertEqual(current['dir'], new_runs.resolve())
            self.assertTrue((new_runs / '20261221-120000-lobby1' / 'saves' / 'c1-t60.xml.gz').is_file())
            self.assertTrue((old_runs / '20261220-120000-lobby1' / 'saves' / 'c1-t60.xml.gz').is_file())
            self.assertIn('moved 1 save folder(s)', notes[0])
            self.assertEqual(notes[1:], [f'Some saved games could not be moved and are still in {old_runs}.'])

    def test_netplay_parse_and_change_saves_dir(self):
        req = netplay.parse_request('CHANGESAVESDIR')
        self.assertIsNotNone(req)
        self.assertEqual(req.kind, 'CHANGESAVESDIR')
        self.assertEqual(req.text, '')
        req2 = netplay.parse_request('CHANGESAVESDIR|D:\\X4OnlineSaves')
        self.assertIsNotNone(req2)
        self.assertEqual(req2.kind, 'CHANGESAVESDIR')
        self.assertEqual(req2.text, 'D:\\X4OnlineSaves')
        req3 = netplay.parse_request('RESETSAVESDIR')
        self.assertIsNotNone(req3)
        self.assertEqual(req3.kind, 'RESETSAVESDIR')

        with tempfile.TemporaryDirectory() as tmp:
            old_runs = Path(tmp) / 'old_runs'
            new_runs = Path(tmp) / 'new_runs'
            _write_fake_save(old_runs / '20261220-120000-lobby1' / 'saves', 'c1-t60')
            current = {'dir': old_runs}

            class FakeBackend:
                def saved_games_folder(self):
                    return current['dir']
                def set_saves_folder(self, folder):
                    current['dir'] = Path(folder) if folder is not None else old_runs
                    return current['dir']
                def pick_saves_folder(self):
                    return str(new_runs)

            class FakeKit:
                release_info = {'release': 'abcdef123456-0123456789ab', 'version': '0.28.6'}
                release = 'abcdef123456-0123456789ab'
                root = None

            flow = netplay.Flow(netplay.FlowConfig(kit=FakeKit(), release=FakeKit.release), FakeBackend())
            # Wait for the initial background saved-games scan thread to finish before relocating files on Windows
            import time
            deadline = time.monotonic() + 2.0
            while time.monotonic() < deadline and flow.state.view()[3].get('saves_folder') is None:
                time.sleep(0.02)
            _, _, _, snap = flow.state.view()
            self.assertEqual(snap.get('mod_version'), 'X4 Online v0.28.6')
            self.assertEqual(snap.get('release'), FakeKit.release)

            flow.change_saves_folder(str(new_runs))
            self.assertEqual(current['dir'], new_runs.resolve())
            self.assertTrue((new_runs / '20261220-120000-lobby1' / 'saves' / 'c1-t60.xml.gz').is_file())
            _, _, _, snap2 = flow.state.view()
            self.assertEqual(snap2.get('saves_folder'), str(new_runs.resolve()))

            flow.reset_saves_folder()
            self.assertEqual(current['dir'], old_runs)


class VersionDisplayTests(unittest.TestCase):
    def test_release_of_and_kit_version_label(self):
        rel = make_release_kit.release_of('a' * 40, 'b' * 64, '2026-12-20T12:00:00Z', version='0.28.6')
        self.assertEqual(rel['version'], '0.28.6')

        class KitWithRelease:
            release_info = rel
            release = rel['release']
            root = None

        self.assertEqual(netkit.kit_version(KitWithRelease()), '0.28.6')
        self.assertEqual(netkit.version_label(KitWithRelease()), 'X4 Online v0.28.6')

        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp) / 'kit'
            root.mkdir()
            (root / 'VERSION').write_text('0.28.7\n', encoding='utf-8')

            class KitWithFile:
                release_info = None
                release = 'deadbeef1234-567890abcdef'
                root = Path(tmp) / 'kit'

            self.assertEqual(netkit.kit_version(KitWithFile()), '0.28.7')
            self.assertEqual(netkit.version_label(KitWithFile()), 'X4 Online v0.28.7')

    def test_mods_page_rows_includes_version(self):
        with tempfile.TemporaryDirectory() as tmp:
            install = Path(tmp) / 'X4'
            ext = install / 'extensions' / 'tatertrade'
            (ext / 'md').mkdir(parents=True)
            (ext / 'content.xml').write_text(
                '<?xml version="1.0" encoding="utf-8"?><content id="tatertrade" name="TaterTrade" version="140"/>',
                encoding='utf-8')
            (ext / 'md' / 'tater.xml').write_text('<mdscript name="Tater"/>', encoding='utf-8')
            rows = mods.page_rows(install, ['tatertrade'], workshop={})
            self.assertEqual(len(rows), 1)
            self.assertEqual(rows[0]['version'], '140')
            self.assertTrue(rows[0]['on'])


sys.path.insert(0, str(Path(__file__).resolve().parent))
import test_native_gate_lobby_views as views  # noqa: E402
import x4_widget_fake as fake  # noqa: E402


@unittest.skipUnless(views.LuaRuntime, 'needs lupa (LuaJIT)')
class NativeLobbySavesAndVersionUiTests(views.Views):
    def test_host_header_shows_mod_version_and_saves_folder_controls(self):
        lua, g = self.start()
        row = {
            'name': 'saves_and_version',
            'phase': 'idle',
            'lines': ['Ready.'],
            'mod_version': 'X4 Online v0.28.6',
            'saves_folder': r'D:\X4OnlineSaves',
            'saves_folder_custom': True,
            'host_mods': [
                {'folder': 'tatertrade', 'label': 'TaterTrade (version 140)', 'version': '140', 'on': True, 'workshop': ''},
                {'folder': 'baremod', 'label': 'BareMod', 'version': '2.1', 'on': True, 'workshop': ''},
            ],
        }
        drawn = self.show(lua, g, views.state_of(row, stamp=1))
        self.clean(g)
        texts = drawn.texts()
        buttons = drawn.buttons()
        self.assertIn('X4 Online v0.28.6', texts)
        self.assertIn('Change saves folder', buttons)
        self.assertIn('Reset', buttons)
        self.assertIn('Saves folder', texts)
        self.assertTrue(any('X4OnlineSaves' in t for t in texts))
        self.assertIn('Mod: TaterTrade (version 140)', texts)
        self.assertIn('Mod: BareMod (v2.1)', texts)
        drawn.press('Change saves folder')
        self.assertEqual(self.requests(g)[-1], 'CHANGESAVESDIR')
        drawn.press('Reset')
        self.assertEqual(self.requests(g)[-1], 'RESETSAVESDIR')

    def test_waiting_lobby_shows_your_start_dropdown_for_joiner(self):
        lua, g = self.start()
        row = {
            'name': 'waiting_joiner_start_pick',
            'phase': 'waiting',
            'host': False,
            'slot': 2,
            'lines': ['Waiting for the host to start.'],
            'players': [{'slot': 1, 'name': 'Host', 'host': True, 'ready': True},
                        {'slot': 2, 'name': 'Joiner', 'ready': True}],
            'game': {'name': 'AF Game', 'public': False, 'players_max': 3, 'start': 'eod_lostfish'},
            'my_cards': {'items': [], 'start': '', 'cards': False, 'rules': {}},
            'host_starts': [
                {'id': 'x4ep1_gamestart_discover', 'label': 'Discover', 'story': False},
                {'id': 'eod_lostfish', 'label': 'Lost Fish', 'story': False, 'galaxy': True, 'players': True},
            ],
        }
        drawn = self.show(lua, g, views.state_of(row, stamp=2))
        self.clean(g)
        self.assertIn('Your start', drawn.texts())
        dd = next(c for c in drawn.of_type('dropdown')
                  if any(o.text == 'Lost Fish (a copy for you)' for o in fake.lua_list(c.options)))
        opt = next(o for o in fake.lua_list(dd.options) if o.text == 'Lost Fish (a copy for you)')
        dd.handlers.onDropDownConfirmed(None, opt.id)
        self.assertEqual(self.requests(g)[-1], 'CARD|start:eod_lostfish')

    def test_host_lobby_partial_start_label_and_status(self):
        lua, g = self.start()
        row = {
            'name': 'partial_start_host',
            'phase': 'hosting',
            'host': True,
            'can_start': True,
            'code': 'ABCD-EFGH',
            'lines': ['Hosting.'],
            'players': [{'slot': 1, 'name': 'Host', 'host': True, 'ready': True},
                        {'slot': 2, 'name': 'Friend', 'ready': True}],
            'game': {'name': '4P Game', 'public': False, 'players_max': 4, 'open': []},
        }
        drawn = self.show(lua, g, views.state_of(row, stamp=3))
        self.clean(g)
        texts = drawn.texts()
        buttons = drawn.buttons()
        self.assertIn('Start (2 of 4)', buttons)
        self.assertTrue(any('2 of 4 players ready: Start now (2 slots parked)' in t for t in texts))
        self.assertTrue(any('2 empty slots stay parked' in t for t in texts))


for _name in [n for n in dir(views.Views) if n.startswith('test_')]:
    setattr(NativeLobbySavesAndVersionUiTests, _name, None)


class BugfixRegressionTests(unittest.TestCase):
    def test_pool_factions_matches_inactive_x4_faction_tags(self):
        import gzip
        from lockstep.launcher import milestone
        with tempfile.TemporaryDirectory() as tmp:
            save = Path(tmp) / 'save.xml.gz'
            xml = (
                b'<?xml version="1.0" encoding="utf-8"?><savegame><universe><factions>\n'
                b'<faction active="0" known="0" id="x4lan_player2"/>\n'
                b'<faction active="0" known="0" id="x4lan_player3"/>\n'
                b'<faction id="x4lan_player4"/>\n'
                b'</factions></universe></savegame>\n'
            )
            with gzip.open(save, 'wb') as f:
                f.write(xml)
            found = milestone.pool_factions(save)
            self.assertEqual(found, {2, 3, 4})
            self.assertIsNone(milestone.late_refusal(2, 3, 'factions', found))

    def test_host_own_cards_ignores_start_pick_no_card_error(self):
        import os
        from types import SimpleNamespace
        from unittest import mock
        from lockstep.launcher import customstarts, nethost
        with tempfile.TemporaryDirectory() as tmp, mock.patch.dict(os.environ, {
            customstarts.SWITCH_ENV: '1',
            customstarts.MY_CARD_ENV: 'start:eod_lostfish',
        }, clear=False):
            job = nethost.HostJob.__new__(nethost.HostJob)
            job.request = SimpleNamespace(kind='HOST', players=3)
            job.host_slot = 1
            job.flow = SimpleNamespace(log=lambda *a: None, backend=SimpleNamespace(work_folder=lambda: Path(tmp)))
            cards = job.host_own_cards(legacy=False)
            self.assertEqual(cards, {})

    def test_show_host_starts_ignores_stale_source(self):
        from lockstep.launcher import hoststarts
        flow = netplay.Flow.__new__(netplay.Flow)
        flow.state = netplay.State()
        flow.config = netplay.FlowConfig(kit=None, release='r')
        stale = hoststarts.Starts(lambda: ([], {}), lambda *a: None)
        fresh = hoststarts.Starts(lambda: ([], {}), lambda *a: None)
        flow.host_starts = fresh
        flow.show_host_starts([{'id': 'eod_lostfish', 'label': 'Lost Fish', 'story': False}], expected=fresh)
        flow.show_host_starts([{'id': 'x4ep1_gamestart_discover', 'label': 'Discover', 'story': False}], expected=stale)
        _, _, _, fields = flow.state.view()
        self.assertEqual([r['id'] for r in fields['host_starts']], ['eod_lostfish'])

    def test_continued_save_new_player_can_pick_start_in_card_round(self):
        from types import SimpleNamespace
        from lockstep.launcher import customstarts, nethost
        job = nethost.HostJob.__new__(nethost.HostJob)
        calls = []
        backend = SimpleNamespace(
            work_folder=lambda: Path('.'),
            continue_session=lambda saved, prog, canc, players=None, new_start=None, open_slots=(), slot_starts=None: (
                calls.append(('continue', players, new_start, slot_starts)), 'REMADE_FILES')[1],
            install_session=lambda files, *a, **k: calls.append(('install', files)),
        )
        rows = [
            {'id': 'eod_honest_businessman', 'label': 'Honest Businessman', 'story': False, 'galaxy': True, 'players': True},
            {'id': 'eod_lostfish', 'label': 'Lost Fish', 'story': False, 'galaxy': True, 'players': True},
        ]
        job.flow = SimpleNamespace(log=lambda *a: None, backend=backend, host_starts=SimpleNamespace(wait=lambda t=0: rows),
                                   config=SimpleNamespace(rejoin=None))   # no resync's round
        job.saved = {'players': 2, 'start': 'eod_honest_businessman'}
        job.base_start = 'eod_honest_businessman'
        job.host_slot = 1
        job.continue_players = 3
        job.continue_open = ()
        job.continue_starts = {3: None}
        job.continue_new_slots = (3,)
        job.show = lambda *a, **k: None
        job.check = job.wanted = lambda: None
        job.cancelled = lambda: False
        job.session_progress = lambda done: None
        job.fingerprint = lambda files: {'f': files}
        job.upload = lambda master, game, files: calls.append(('upload', files))
        game = {'continued': True, 'master': SimpleNamespace(lobby=lambda *a, **k: {'stamp': 7}), 'game_id': 'g', 'host_ticket': 't'}
        lobby_host = SimpleNamespace(prepared=None)
        answer = {'stamp': 5, 'players': [
            {'slot': 1, 'host': True},
            {'slot': 2, 'card': customstarts.pick_card('eod_lostfish')},   # returning player: another start than the saved one is a fresh start
            {'slot': 3, 'card': customstarts.pick_card('eod_lostfish')},   # new player: honored!
        ]}
        self.assertTrue(job.card_round(game, lobby_host, answer))
        self.assertEqual(calls[0], ('continue', 3, {3: 'eod_lostfish'}, {2: 'eod_lostfish'}))
        self.assertFalse(job.card_round(game, lobby_host, dict(answer, stamp=8)))

    def test_lobby_session_config_unlocks_kmax_24_for_120hz_dynamic_overlay(self):
        from lockstep.launcher import lobby
        with tempfile.TemporaryDirectory() as tmp:
            overlay = Path(tmp) / 'overlay'
            (overlay / 'ui').mkdir(parents=True)
            (overlay / 'ui/config.lua.append').write_text(
                'X4LAN_CONFIG.native_gate_test = true\n'
                'X4LAN_CONFIG.native_gate_hash = "battle"\n'
                'X4LAN_CONFIG.native_gate_clients = @X4LANE_CLIENTS@\n'
                'X4LAN_CONFIG.port = @X4LANE_PORT@\n'
                'X4LAN_CONFIG.token = "@X4LANE_TOKEN@"\n'
                'X4LAN_CONFIG.slot = "@X4LANE_SLOT@"\n'
                'X4LAN_CONFIG.native_gate_pilot_window = {40, 1000}\n',
                encoding='utf-8',
            )
            text = lobby.session_config(overlay, ['ui/native_gate_probe.lua'], 2, 47000, '0' * 32, 3,
                                        45850, 1797791000, '1.2.3.4', adaptive=True)
            self.assertIn("X4LAN_CONFIG.native_gate_lookahead = 'adaptive'", text)
            self.assertIn('X4LAN_CONFIG.native_gate_lookahead_max = 24', text)

    def test_session_window_helpers_noop_on_posix(self):
        import os
        from unittest import mock
        from lockstep.launcher import session
        with mock.patch.object(os, 'name', 'posix'):
            self.assertIsNone(session.display_rect(1))
            self.assertFalse(session.yield_focus({1234}))
            self.assertFalse(session.bring_to_front(1234))
            self.assertEqual(session.sink_windows({1234}), 0)
            self.assertEqual(session.tile([1234], 960, 540), 0)

    def test_resync_parks_dropped_slots_for_auto_start(self):
        from lockstep.launcher import rejoin
        with tempfile.TemporaryDirectory() as tmp:
            watch = rejoin.Watch('host', Path(tmp), 1000, log=lambda *a: None)
            watch.relay_line('NATIVE_GATE DROP slot=3 reason=stall')
            res = {'rejoin': watch.result()}
            self.assertEqual(res['rejoin']['dropped'], [3])
            info = rejoin.next_info(res, {'role': 'host', 'slot': 1, 'parked': []}, log=lambda *a: None)
            self.assertEqual(info['parked'], [3])
            # If slot 3 later rejoined via hotjoin, it is no longer dropped:
            watch.relay_line('NATIVE_GATE JOIN slot=3 joined')
            self.assertNotIn('dropped', watch.result())
            # Drops emitted during resync teardown (manual/saving/ending/relay_over) must NOT park active players:
            watch.manual = True
            watch.relay_line('NATIVE_GATE DROP slot=2 reason=left')
            self.assertNotIn('dropped', watch.result())
            watch.manual = False
            watch.phase = 'ending'
            watch.relay_line('NATIVE_GATE DROP slot=2 reason=left')
            self.assertNotIn('dropped', watch.result())
            # Host's own slot is never parked even if present in dropped:
            info_self = rejoin.next_info({'rejoin': {'role': 'host', 'dropped': [1, 2]}},
                                         {'role': 'host', 'slot': 1, 'parked': []}, log=lambda *a: None)
            self.assertEqual(info_self['parked'], [2])

    def test_in_session_does_not_park_on_direct_or_resync_teardown(self):
        import threading
        from types import SimpleNamespace
        from lockstep.launcher import nethost, netplay

        def run_one_tick(relay_plan, watch_obj):
            flow = SimpleNamespace(
                config=SimpleNamespace(rejoin=None, port=47000),
                session_over=threading.Event(),
                session_started=threading.Event(),
                session_info={'rejoin': {'role': 'host', 'slot': 1, 'parked': []}, 'rejoin_watch': watch_obj},
                lobby_news=lambda *a, **kw: None,
                check_local_desync=lambda: None,
                log=lambda *a, **kw: None,
                state=SimpleNamespace(set=lambda *a, **kw: None, stick=lambda *a, **kw: None),
                host_inbox=None,
            )
            flow.session_started.set()
            job = object.__new__(nethost.HostJob)
            job.flow = flow
            job.cancelled = threading.Event()
            job.command = lambda: None
            job.show = lambda *a, **kw: flow.session_over.set()
            job.sleep = lambda *a, **kw: None
            job.load_share = lambda g: SimpleNamespace(tick=lambda p: None)
            start = netplay.SessionStart(
                slot=1, clients=2, relay_host='127.0.0.1', port=47000, token='tok',
                arm_at=0, overlay=Path('.'), snapshot=Path('.'), mode='direct' if relay_plan else 'relay',
                relay=relay_plan, stand_in=(),
            )
            game = {
                'watch': SimpleNamespace(latest=lambda: {'players': [{'slot': 1, 'host': True, 'ready': True}]}),
                'players': [{'slot': 1, 'host': True, 'ready': True}, {'slot': 2, 'host': False, 'ready': True}],
                'open': [],
                'network': {'mode': start.mode},
            }
            lobby_host = SimpleNamespace(checkin_slots=set(), poll=lambda: None, rows=lambda: [])
            job.in_session(start, game, lobby_host)
            return flow.session_info['rejoin']['parked']

        # Direct mode (start.relay is not None): master player list never parks slot 2 (R-ZPBH/R-PKH8).
        plan = netplay.RelayPlan(port=47000, token='tok', allow_file=Path('allow.txt'))
        self.assertEqual(run_one_tick(plan, SimpleNamespace(phase='play', manual=False, restarting=False)), [])
        # Relay mode during active resync teardown: frozen, does NOT park slot 2.
        self.assertEqual(run_one_tick(None, SimpleNamespace(phase='play', manual=True, restarting=False)), [])
        self.assertEqual(run_one_tick(None, SimpleNamespace(phase='ending', manual=False, restarting=False)), [])
        # Relay mode during normal gameplay (no resync): genuinely absent slot 2 IS parked.
        self.assertEqual(run_one_tick(None, SimpleNamespace(phase='play', manual=False, restarting=False)), [2])

    def test_all_back_waits_for_knocked_or_away_slot(self):
        from types import SimpleNamespace
        from lockstep.launcher import nethost
        job = object.__new__(nethost.HostJob)
        job.flow = SimpleNamespace(config=SimpleNamespace(rejoin={'parked': [2]}), log=lambda *a, **kw: None, host_inbox=None)
        job.knocked_slots = lambda: {2}
        self.assertFalse(job.all_back([2], True))
        job.knocked_slots = lambda: set()
        self.assertFalse(job.all_back([2], True, away=[{'slot': 2, 'step': {'what': 'download'}}]))
        self.assertTrue(job.all_back([2], True, away=[]))


if __name__ == '__main__':
    unittest.main()
