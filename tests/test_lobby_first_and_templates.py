"""Goal 2 (Option B + Option B+): Lobby-First single-build-on-Start + Reusable Base-Start Template Save
(X4LAN_LateHulls for slots 2..8).

Covers:
1. Master server: lobby_first advertisement, session_pending + manifest validation, 409 not_ready guard before
   uploads finish, 3-file upload transition (session_pending -> False, session_sha256 set, joiners unreadied,
   long polls woken), and strict backward compatibility for non-pending creates.
2. Host + Joiner lobby-first end-to-end against a real Master server and on LAN: instant lobby open (0 pre-build),
   fail-fast manifest DLC/mod validation, single build on Start, auto-start after joiners re-ready without a
   second Start click, graceful fallback when master lacks lobby_first, and X4MP_LOBBY_FIRST=0 kill-switch.
3. Joiner have_already() / netkit.local_save() reusing tpl-* and host-* saves by SHA-256 with 0 download.
4. Option B+ can_use_template(), session_from_template(), late_slots for k=2..8 without 'continue' / continued-game
   wording, build_from_template(), X4MP_BASE_TEMPLATE=0 kill-switch, and native_gate_probe.lua bounds (k>=2, again<=64).
"""
import hashlib
import http.client
import json
import os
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
sys.path.insert(0, str(ROOT / 'tools/dev'))
sys.path.insert(0, str(Path(__file__).resolve().parent))

from lockstep.launcher import linuxplat, lobby, masterclient, nethost, netjoin, netkit, netlan, netplay  # noqa: E402
from lockstep.master import games, server  # noqa: E402
import master_support  # noqa: E402
import native_gate_milestones as milestones  # noqa: E402
import native_gate_players as gate_players  # noqa: E402
import native_gate_session_start as session_start  # noqa: E402
import netplay_fakes as fakes  # noqa: E402

RELEASE = master_support.RELEASE
HOST_IP = '203.0.113.10'
PLAYER_IP = '198.51.100.20'


class MasterLobbyFirstTests(master_support.MasterCase):
    """Master server Option B: session_pending, manifest, 3-file transition, 409 guard, backward compatibility."""

    def test_health_and_create_advertise_lobby_first(self):
        health = self.call('GET', '/api/v1/health')
        self.assertEqual(health.status, 200)
        self.assertEqual(health.json.get('lobby_first'), 1)
        created = self.host_game()
        self.assertEqual(created.get('lobby_first'), 1)

    def test_backward_compat_non_pending_still_requires_64_hex_sha(self):
        bad = self.call('POST', '/api/v1/games', {
            'name': 'OldHost', 'public': True, 'release': RELEASE, 'players_max': 2,
            'session_sha256': '', 'open_slots': [], 'want': 'auto', 'direct': None, 'lan': None,
        }, ip=HOST_IP)
        self.assertError(bad, 400, 'bad_request')
        self.assertIn('session_sha256', bad.json['why'])

    def test_manifest_validation_bounds_and_type(self):
        base = {
            'name': 'Pending', 'public': True, 'release': RELEASE, 'players_max': 2,
            'session_pending': True, 'open_slots': [], 'want': 'auto', 'direct': None, 'lan': None,
        }
        not_dict = self.call('POST', '/api/v1/games', {**base, 'manifest': ['bad']}, ip=HOST_IP)
        self.assertError(not_dict, 400, 'bad_request')
        huge = self.call('POST', '/api/v1/games', {**base, 'manifest': {'blob': 'x' * 20000}}, ip=HOST_IP)
        self.assertError(huge, 400, 'bad_request')
        self.assertIn('manifest', huge.json['why'])

    def test_pending_lifecycle_upload_wakes_poll_and_guards_start(self):
        manifest = {'base_start': 'x4ep1_gamestart_discover', 'mode': 'coop', 'dlcs': {'ego_dlc_terran': '900'},
                    'mods': [], 'players_max': 2, 'open_slots': []}
        created = self.call('POST', '/api/v1/games', {
            'name': 'Instant Lobby', 'public': True, 'release': RELEASE, 'players_max': 2,
            'session_pending': True, 'manifest': manifest, 'host_starts': True,
            'open_slots': [], 'want': 'relay', 'direct': None, 'lan': None,
        }, ip=HOST_IP)
        self.assertEqual(created.status, 200, created.body)
        game = created.json
        self.assertEqual(game.get('lobby_first'), 1)

        # Joiner joins while session_pending is True -> gets session_pending + manifest + empty files
        joined = self.join(game).json
        self.assertTrue(joined.get('session_pending'))
        self.assertEqual(joined.get('manifest'), manifest)
        self.assertEqual(joined.get('files'), {})

        # Joiner readies with a start pick
        pick = {'card': 'start', 'name': 'x4ep1_gamestart_fight', 'start': 'x4ep1_gamestart_fight',
                'sha256': 'start:x4ep1_gamestart_fight'}
        self.assertEqual(self.call('POST', f'/api/v1/games/{game["game_id"]}/ready',
                                   {'ticket': joined['ticket'], 'ready': True, 'card': pick}, ip=PLAYER_IP).status, 200)

        # Lobby answer reports session_pending=True and manifest while pending
        lob = self.lobby(game, joined['ticket'], ip=PLAYER_IP).json
        self.assertTrue(lob.get('session_pending'))
        self.assertEqual(lob.get('manifest'), manifest)
        stamp_before = lob['stamp']

        # api_start must refuse with 409 not_ready while pending
        start_url = f'/api/v1/games/{game["game_id"]}/start'
        self.assertError(self.call('POST', start_url, {'secret': game['secret']}, ip=HOST_IP), 409, 'not_ready')

        # Upload 2 of 3 files -> still pending, api_start still 409 not_ready
        save_bytes = b'FAKE-SAVE-BYTES-123'
        save_sha = hashlib.sha256(save_bytes).hexdigest()
        self.assertEqual(self.upload(game, 'session.json', b'{"players":2}').status, 200)
        self.assertEqual(self.upload(game, 'session-save.xml.gz', save_bytes).status, 200)
        self.assertTrue(self.master.games[game['game_id']].session_pending)
        self.assertError(self.call('POST', start_url, {'secret': game['secret']}, ip=HOST_IP), 409, 'not_ready')

        # Start a long poll before uploading the 3rd file -> must wake immediately on 3rd file!
        polled = {}

        def wait_poll():
            t0 = time.monotonic()
            polled['ans'] = self.lobby(game, joined['ticket'], since=stamp_before, wait=15, ip=PLAYER_IP)
            polled['dt'] = time.monotonic() - t0

        thread = threading.Thread(target=wait_poll)
        thread.start()
        time.sleep(0.2)
        self.assertEqual(self.upload(game, 'play-recipe.json', master_support.recipe(players=2)).status, 200)
        thread.join(5)
        self.assertLess(polled['dt'], 4.0)
        ans = polled['ans'].json
        self.assertFalse(ans.get('session_pending'))
        self.assertEqual(set(ans.get('files', {})), {'session.json', 'session-save.xml.gz', 'play-recipe.json'})
        self.assertEqual(self.master.games[game['game_id']].session_sha256, save_sha)
        # Joiner was unreadied so it fetches & confirms readiness on the built session, while keeping its card!
        joiner_row = next(p for p in ans['players'] if not p['host'])
        self.assertFalse(joiner_row['ready'])
        host_view = next(p for p in self.lobby(game, game['host_ticket'], ip=HOST_IP).json['players'] if not p['host'])
        self.assertEqual(host_view['card'], pick)

        # Start still refuses until joiner re-readies
        self.assertError(self.call('POST', start_url, {'secret': game['secret']}, ip=HOST_IP), 409, 'not_ready')
        self.assertEqual(self.call('POST', f'/api/v1/games/{game["game_id"]}/ready',
                                   {'ticket': joined['ticket'], 'ready': True, 'page': True}, ip=PLAYER_IP).status, 200)
        started = self.call('POST', start_url, {'secret': game['secret'], 'page': True}, ip=HOST_IP)
        self.assertEqual(started.status, 200, started.body)
        self.assertEqual(started.json['mode'], 'relay')


class LobbyFirstFlowTests(unittest.TestCase):
    """End-to-end Host + Joiner lobby-first flows (real Master, older Master fallback, LAN, manifest fail-fast)."""

    RELEASE = '0123456789ab-ba9876543210'

    def setUp(self):
        self.folder = fakes.Folder()
        self.root = self.folder.path
        self.port = fakes.free_port_pair()
        self.flows = []
        self.builds = []
        self._build_patch = mock.patch.object(netkit.subprocess, 'run', fakes.fake_build(self.builds))
        self._build_patch.start()
        self._env_patch = mock.patch.dict(os.environ, {
            nethost.LOBBY_FIRST_ENV: '1',
            netkit.BASE_TEMPLATE_ENV: '1',
        }, clear=False)
        self._env_patch.start()

    def tearDown(self):
        for flow in self.flows:
            flow.end_session()
            flow.cancel()
        for flow in self.flows:
            job = flow.job
            if job is not None and job.thread is not None:
                job.thread.join(5)
        self._env_patch.stop()
        self._build_patch.stop()
        self.folder.cleanup()

    def flow(self, name, net, master_url=None, host_files=None, auto_start=False, dlcs=None):
        kit = netkit.Kit(fakes.release_kit(self.root / name / 'kit', release=self.RELEASE))
        backend = fakes.FakeBackend(self.root / name / 'work', host_files=host_files, starts=fakes.STARTS)
        if dlcs is not None:
            backend.installed_dlcs = lambda: dict(dlcs)
        config = netplay.FlowConfig(kit=kit, release=kit.release, master_url=master_url, port=self.port, load_wait=10,
                                    auto_start=auto_start)
        logs = []
        fl = netplay.Flow(config, backend, net=net, log=logs.append)
        fl.logs = logs
        self.flows.append(fl)
        return fl

    def wait_phase(self, fl, phase, seconds=15):
        ok = fakes.wait_for(lambda: fl.state.phase == phase, seconds)
        self.assertTrue(ok, f'phase {fl.state.phase} {fl.state.lines}, not {phase}; logs: {fl.logs[-8:]}')

    @staticmethod
    def both_here(host):
        """The host may start alone (the places still empty stay open), so 'can start' alone is true before the joiner is in
        the lobby: a Start then makes the session without that player, and once more when they come (make_room)."""
        page = host.state.view()[3]
        return len(page.get('players') or ()) == 2 and page.get('can_start') is True

    def test_master_lobby_first_zero_precapture_single_build_and_autostart(self):
        with tempfile.TemporaryDirectory() as tmp:
            master = server.Master(server.MasterOptions(
                bind='127.0.0.1', http_port=0, echo_port=0,
                relay_ports=master_support.free_relay_ports(), data=Path(tmp) / 'data',
                limits=master_support.MasterLimits(),
            ), log=lambda line: None).start()
            try:
                url = f'http://127.0.0.1:{master.http_port}'

                def real_net():
                    net = fakes.network(nat=fakes.FakeNat(reachable=False))
                    net.modules['masterclient'] = masterclient
                    return net

                files = fakes.make_session(self.root / 'host-session', 2)
                host = self.flow('host', real_net(), master_url=url, host_files=files, auto_start=False,
                                 dlcs={'ego_dlc_terran': '900'})
                host.request('HOST|0|2|Instant Master')
                self.wait_phase(host, 'hosting')
                # Lobby opened IMMEDIATELY with ZERO pre-lobby build and ZERO host X4 install!
                self.assertEqual(host.backend.hosted, [])
                self.assertEqual(host.backend.installed, [])
                code = host.state.view()[3]['code']
                self.assertTrue(code)

                joiner = self.flow('joiner', real_net(), master_url=url, dlcs={'ego_dlc_terran': '900'})
                joiner.request('JOINCODE|' + code)
                self.assertTrue(fakes.wait_for(lambda: self.both_here(host), 15),
                                (host.state.lines, joiner.state.lines, joiner.logs[-8:]))
                # Still ZERO session builds and ZERO downloads while in waiting room!
                self.assertEqual(host.backend.hosted, [])
                self.assertEqual(joiner.backend.installed, [])

                # Host clicks START ONCE -> builds ONCE, uploads ONCE, joiner fetches & re-readies, auto-starts!
                host.request('START')
                mine = host.take_start(timeout=20)
                theirs = joiner.take_start(timeout=20)
                self.assertIsNotNone(mine, (host.state.lines, host.logs[-10:]))
                self.assertIsNotNone(theirs, (joiner.state.lines, joiner.logs[-10:]))
                self.assertEqual(len(host.backend.hosted), 1)
                self.assertEqual(len(host.backend.installed), 1)
                self.assertEqual(len(joiner.backend.installed), 1)
            finally:
                for fl in self.flows:
                    fl.cancel()
                master.close()

    def test_manifest_dlc_mismatch_fails_fast_before_build(self):
        with tempfile.TemporaryDirectory() as tmp:
            master = server.Master(server.MasterOptions(
                bind='127.0.0.1', http_port=0, echo_port=0,
                relay_ports=master_support.free_relay_ports(), data=Path(tmp) / 'data',
                limits=master_support.MasterLimits(),
            ), log=lambda line: None).start()
            try:
                url = f'http://127.0.0.1:{master.http_port}'

                def real_net():
                    net = fakes.network(nat=fakes.FakeNat(reachable=False))
                    net.modules['masterclient'] = masterclient
                    return net

                files = fakes.make_session(self.root / 'host-session', 2)
                host = self.flow('host', real_net(), master_url=url, host_files=files, auto_start=False,
                                 dlcs={'ego_dlc_terran': '900'})
                host.request('HOST|0|2|DLC Check')
                self.wait_phase(host, 'hosting')
                code = host.state.view()[3]['code']

                # Joiner lacks ego_dlc_terran -> fails immediately on manifest check before any build!
                joiner = self.flow('joiner', real_net(), master_url=url, dlcs={})
                joiner.request('JOINCODE|' + code)
                self.wait_phase(joiner, 'error')
                self.assertIn('DLC', ' '.join(joiner.state.lines))
                self.assertEqual(host.backend.hosted, [])
            finally:
                for fl in self.flows:
                    fl.cancel()
                master.close()

    def test_manifest_mod_mismatch_fails_fast_before_build(self):
        job = netjoin.JoinJob.__new__(netjoin.JoinJob)
        logs = []
        backend = types.SimpleNamespace(installed_mods=lambda: {})
        job.flow = types.SimpleNamespace(log=logs.append, backend=backend)
        job.show = lambda *a, **k: None
        wanted = [{'folder': 'my_mod', 'id': 'my_mod', 'name': 'My Mod', 'version': '100', 'sha256': 'a' * 64}]
        with self.assertRaises(netplay.JobFailed) as ctx:
            job.check_mods_manifest(wanted)
        self.assertIn('My Mod', ' '.join(ctx.exception.lines))

    def test_fallback_when_master_lacks_lobby_first_or_kill_switch_off(self):
        # FakeMaster does not advertise lobby_first == 1 -> host falls back to legacy pre-build
        master = fakes.FakeMaster()
        files = fakes.make_session(self.root / 'host-session', 2)
        host = self.flow('host', fakes.network(master), master_url='http://master.example.org:47100',
                         host_files=files, auto_start=False)
        host.request('HOST|0|2|Legacy Master')
        self.wait_phase(host, 'hosting')
        self.assertEqual(len(host.backend.hosted), 1)
        self.assertEqual(len(host.backend.installed), 1)

        # Default ON on experimental; X4MP_LOBBY_FIRST=0 disables and =1 enables
        self.assertTrue(nethost.lobby_first_on({}))
        self.assertTrue(nethost.lobby_first_on({nethost.LOBBY_FIRST_ENV: '1'}))
        os.environ[nethost.LOBBY_FIRST_ENV] = '0'
        self.assertFalse(nethost.lobby_first_on())

    def test_lan_lobby_first_zero_precapture_and_single_build(self):
        files = fakes.make_session(self.root / 'host-lan-session', 2)
        host = self.flow('host-lan', fakes.network(fakes.FakeMaster(reachable=False)), master_url=None,
                         host_files=files, auto_start=False, dlcs={'ego_dlc_terran': '900'})
        host.request('HOST|0|2|Instant LAN')
        self.wait_phase(host, 'hosting')
        self.assertEqual(host.backend.hosted, [])
        self.assertEqual(host.backend.installed, [])
        invite = host.state.view()[3]['code']
        addr, _p, _t = lobby.parse_invite(invite)

        joiner = self.flow('joiner-lan', fakes.network(fakes.FakeMaster(reachable=False)), master_url=None,
                           dlcs={'ego_dlc_terran': '900'})
        joiner.backend.clipboard = invite.replace(addr, '127.0.0.1')
        joiner.request('JOIN')
        self.assertTrue(fakes.wait_for(
            lambda: len(host.state.view()[3].get('players') or ()) == 2 and host.state.view()[3].get('can_start') is True, 15),
                        (host.state.lines, joiner.state.lines, joiner.logs[-8:]))
        self.assertEqual(host.backend.hosted, [])
        self.assertEqual(joiner.backend.installed, [])

        host.request('START')
        mine = host.take_start(timeout=20)
        theirs = joiner.take_start(timeout=20)
        self.assertIsNotNone(mine, (host.state.lines, host.logs[-10:]))
        self.assertIsNotNone(theirs, (joiner.state.lines, joiner.logs[-10:]))
        self.assertEqual(len(host.backend.hosted), 1)
        self.assertEqual(len(joiner.backend.installed), 1)

    def test_master_lobby_first_builds_with_joiner_xml_card_and_never_reuses_uncarded_cache(self):
        from lockstep.launcher import customstarts
        p2_xml = (
            '<?xml version="1.0" encoding="utf-8"?><gamestarts>'
            '<gamestart id="custom_budgeted" name="P2 Fighter">'
            '<location galaxy="xu_ep2_universe_macro" sector="cluster_14_sector001_macro">'
            '<position x="1000" y="0" z="2000"/></location>'
            '<player money="77777"><ship macro="ship_arg_s_scout_01_a_macro"/></player>'
            '</gamestart></gamestarts>'
        )
        p2_card = customstarts.make_card(p2_xml, 'P2 Fighter')
        with tempfile.TemporaryDirectory() as tmp:
            master = server.Master(server.MasterOptions(
                bind='127.0.0.1', http_port=0, echo_port=0,
                relay_ports=master_support.free_relay_ports(), data=Path(tmp) / 'data',
                limits=master_support.MasterLimits(),
            ), log=lambda line: None).start()
            try:
                url = f'http://127.0.0.1:{master.http_port}'

                def real_net():
                    net = fakes.network(nat=fakes.FakeNat(reachable=False))
                    net.modules['masterclient'] = masterclient
                    return net

                files = fakes.make_session(self.root / 'host-card-session', 2)
                host = self.flow('host-cards', real_net(), master_url=url, host_files=files, auto_start=False,
                                 dlcs={'ego_dlc_terran': '900'})
                # Seed an UN-CARDED cached session on disk for the same base start: must NEVER be reused for P2's card!
                uncarded_key = netkit.host_session_key(host.config.kit, 2, 'coop', 'x4ep1_gamestart_discover')
                uncarded_dir = host.config.kit.sessions / uncarded_key
                (uncarded_dir / 'overlay').mkdir(parents=True, exist_ok=True)
                (uncarded_dir / netkit.SESSION_SAVE).write_bytes(files.snapshot.read_bytes())
                (uncarded_dir / netkit.SESSION_JSON).write_text(json.dumps({
                    'fixture_form': 'none', 'players': 2,
                }), encoding='utf-8')
                (uncarded_dir / 'overlay' / netkit.RECIPE).write_text(json.dumps({
                    'players': 2, 'gate_dll_sha': netkit.sha256_file(host.config.kit.gate_dll),
                    'open': [], 'snapshot_sha': files.sha256,
                }), encoding='utf-8')

                seen_cards = []
                orig_host_session = host.backend.host_session

                def record_host_session(*args, **kwargs):
                    seen_cards.append(dict(netkit.player_cards()))
                    return orig_host_session(*args, **kwargs)

                host.backend.host_session = record_host_session
                host.request('HOST|0|2|Card Lobby')
                self.wait_phase(host, 'hosting')
                code = host.state.view()[3]['code']

                p2_file = Path(tmp) / 'p2.json'
                p2_file.write_text(json.dumps(p2_card), encoding='utf-8')
                joiner = self.flow('joiner-cards', real_net(), master_url=url, dlcs={'ego_dlc_terran': '900'})
                # Only the joiner's own_card() returns p2_card (host has no own card)
                with mock.patch.object(netjoin.JoinJob, 'own_card', return_value=p2_card):
                    joiner.request('JOINCODE|' + code)
                    self.assertTrue(fakes.wait_for(lambda: self.both_here(host), 15),
                                    (host.state.lines, joiner.state.lines, joiner.logs[-8:]))
                    host.request('START')
                    mine = host.take_start(timeout=20)
                    theirs = joiner.take_start(timeout=20)
                self.assertIsNotNone(mine, (host.state.lines, host.logs[-10:]))
                self.assertIsNotNone(theirs, (joiner.state.lines, joiner.logs[-10:]))
                # Un-carded cache was bypassed and host_session ran WITH slot 2's XML card!
                self.assertEqual(len(seen_cards), 1)
                self.assertEqual(sorted(seen_cards[0]), [2])
                built_card = json.loads(seen_cards[0][2].read_text(encoding='utf-8'))
                self.assertEqual(built_card['sha256'], p2_card['sha256'])
            finally:
                netkit.set_player_cards({}, None)
                netkit.set_slot_starts({})
                for fl in self.flows:
                    fl.cancel()
                master.close()

    def test_lobby_first_build_preserves_joiner_start_pick_through_real_prepare_and_host_start(self):
        from lockstep.launcher import customstarts
        with tempfile.TemporaryDirectory() as tmp:
            master = server.Master(server.MasterOptions(
                bind='127.0.0.1', http_port=0, echo_port=0,
                relay_ports=master_support.free_relay_ports(), data=Path(tmp) / 'data',
                limits=master_support.MasterLimits(),
            ), log=lambda line: None).start()
            try:
                url = f'http://127.0.0.1:{master.http_port}'

                def real_net():
                    net = fakes.network(nat=fakes.FakeNat(reachable=False))
                    net.modules['masterclient'] = masterclient
                    return net

                files = fakes.make_session(self.root / 'host-pick-session', 2)
                host = self.flow('host-picks', real_net(), master_url=url, host_files=files, auto_start=False,
                                 dlcs={'ego_dlc_terran': '900'})
                seen_picks = []
                orig_host_session = host.backend.host_session

                def record_host_session(*args, **kwargs):
                    seen_picks.append(dict(netkit.slot_starts()))
                    return orig_host_session(*args, **kwargs)

                host.backend.host_session = record_host_session
                host.request('HOST|0|2|Pick Lobby')
                self.wait_phase(host, 'hosting')
                code = host.state.view()[3]['code']

                p2_pick = customstarts.pick_card('x4ep1_gamestart_terran1')
                joiner = self.flow('joiner-picks', real_net(), master_url=url, dlcs={'ego_dlc_terran': '900'})
                with mock.patch.object(netjoin.JoinJob, 'own_card', return_value=p2_pick):
                    joiner.request('JOINCODE|' + code)
                    self.assertTrue(fakes.wait_for(lambda: self.both_here(host), 15),
                                    (host.state.lines, joiner.state.lines, joiner.logs[-8:]))
                    host.request('START')
                    mine = host.take_start(timeout=20)
                    theirs = joiner.take_start(timeout=20)
                self.assertIsNotNone(mine, (host.state.lines, host.logs[-10:]))
                self.assertIsNotNone(theirs, (joiner.state.lines, joiner.logs[-10:]))
                # Real prepare() -> host_start() MUST NOT wipe slot 2's start pick before host_session()!
                self.assertEqual(seen_picks, [{2: 'x4ep1_gamestart_terran1'}])
            finally:
                netkit.set_player_cards({}, None)
                netkit.set_slot_starts({})
                for fl in self.flows:
                    fl.cancel()
                master.close()


class LocalSaveReuseTests(unittest.TestCase):
    """netjoin.have_already() / netkit.local_save() reuses tpl-* and host-* saves with 0 download."""

    def test_have_already_reuses_tpl_save_without_download(self):
        with tempfile.TemporaryDirectory() as tmp:
            kit = netkit.Kit(fakes.release_kit(Path(tmp) / 'kit'))
            save_bytes = fakes.session_save(1)
            save_sha = hashlib.sha256(save_bytes).hexdigest()
            tpl_dir = netkit.template_folder(kit, 'x4ep1_gamestart_discover', mods_key='')
            tpl_dir.mkdir(parents=True)
            (tpl_dir / netkit.SESSION_SAVE).write_bytes(save_bytes)
            (tpl_dir / netkit.SESSION_JSON).write_text(json.dumps({
                'format': session_start.SESSION_FORMAT, 'base_start': 'x4ep1_gamestart_discover',
                'fixture_form': 'none', 'snapshot': {'path': netkit.SESSION_SAVE, 'sha256': save_sha, 'bytes': len(save_bytes)},
            }), encoding='utf-8')

            found = netkit.local_save(kit, save_sha)
            self.assertEqual(found, tpl_dir / netkit.SESSION_SAVE)

            # Verify JoinJob.have_already() links/copies it to dest with 0 download
            job = netjoin.JoinJob.__new__(netjoin.JoinJob)
            logs = []
            job.flow = types.SimpleNamespace(log=logs.append, config=types.SimpleNamespace(kit=kit))
            job.show = lambda *a, **k: None
            dest = Path(tmp) / 'joined' / netkit.SESSION_SAVE
            dest.parent.mkdir(parents=True)
            reused = job.have_already(netkit.SESSION_SAVE, {'sha256': save_sha, 'size': len(save_bytes)}, dest)
            self.assertTrue(reused)
            self.assertTrue(dest.is_file())
            self.assertEqual(netkit.sha256_file(dest), save_sha)
            self.assertTrue(any('no download' in line for line in logs))


class OptionBPlusTemplateTests(unittest.TestCase):
    """Option B+: can_use_template(), session_from_template(), late_slots for k=2..8 without continued wording."""

    @staticmethod
    def sample_hull(near=False):
        hull = {
            'macro': 'ship_arg_s_scout_01_a_macro', 'zone': 'zone001_cluster_14_sector001_macro',
            'sector': 'cluster_14_sector001_macro', 'x': 1000, 'y': 0, 'z': 2000, 'yaw': 0, 'seed': 5102,
            'equipment': [], 'ammunition': {}, 'software': [], 'thrusters': [], 'mods': (), 'pilot': False,
        }
        if near:
            hull['near'] = True
        return hull

    def sample_spec(self, players=4, near_slot=None, copies_slot=None, story_slot=None, card_slot1=False):
        slots = {}
        for k in range(2, players + 1):
            slot = {
                'gamestart': 'x4ep1_gamestart_discover', 'class': 'a',
                'hull': self.sample_hull(near=(k == near_slot)),
                'kit': {'slot': k, 'money': 10000, 'omitted': []},
                'world_omitted': [],
                'story': {'extension': 'base', 'file': 'gs_fight.xml', 'script': 'GS_Fight', 'cue': 'Start'} if k == story_slot else None,
                'plots': [{
                    'id': 'story', 'slot': k, 'extension': 'base', 'file': 'gs_discover.xml',
                    'script': 'GS_Discover', 'cue': 'Start', 'copy': f'GS_Discover_P{k}',
                    'target': f'md/x4lan_plot_story_p{k}.xml', 'faction': f'x4lan_player{k}',
                    'module': 'x4ep1_gamestart_discover', 'sha256': 'a' * 64, 'sources': [['base', 'b' * 64]],
                }],
            }
            if k == copies_slot:
                slot['copies'] = {'stations': [{'id': 'st1'}], 'ships': []}
            slots[str(k)] = slot
        spec = {
            'format': session_start.SPEC_FORMAT, 'base_start': 'x4ep1_gamestart_discover', 'base_class': 'a',
            'mode': 'factions', 'players': players, 'fixture': 'none', 'slots': slots,
            'base_story': ['GS_Discover'],
        }
        if card_slot1:
            spec['cards'] = {'1': {'name': 'MyCustom', 'base': 'custom_budgeted', 'sha256': 'a' * 64}}
        return spec

    def test_can_use_template_rules(self):
        self.assertTrue(session_start.can_use_template(self.sample_spec(players=2)))
        self.assertTrue(session_start.can_use_template(self.sample_spec(players=8)))
        self.assertTrue(netkit.can_use_template(self.sample_spec(players=4)))
        # Slot 2 custom card is allowed (only slot 1 card disqualifies!)
        spec_card2 = self.sample_spec(players=3)
        spec_card2['cards'] = {'2': {'name': 'P2Card', 'base': 'custom_budgeted', 'sha256': 'b' * 64}}
        self.assertTrue(session_start.can_use_template(spec_card2, cards={2: Path('2.json')}))
        # Disqualifying conditions -> False
        self.assertFalse(session_start.can_use_template(self.sample_spec(players=3), cards={1: Path('1.json')}))
        self.assertFalse(session_start.can_use_template(self.sample_spec(players=3, card_slot1=True)))
        self.assertFalse(session_start.can_use_template(self.sample_spec(players=3, near_slot=2)))
        self.assertFalse(session_start.can_use_template(self.sample_spec(players=3, copies_slot=3)))
        self.assertFalse(session_start.can_use_template(self.sample_spec(players=3, story_slot=2)))

    def test_session_from_template_k2_to_8_has_late_slots_and_no_continue_wording(self):
        with tempfile.TemporaryDirectory() as tmp:
            save_path = Path(tmp) / 'session-save.xml.gz'
            save_bytes = fakes.session_save(1)
            save_path.write_bytes(save_bytes)
            save_sha = hashlib.sha256(save_bytes).hexdigest()
            tpl_session = {
                'format': session_start.SESSION_FORMAT, 'base_start': 'x4ep1_gamestart_discover', 'base_class': 'a',
                'mode': 'factions', 'players': 1, 'seed': '276944566', 'build': '611726',
                'player_ship': '00000000000ae79c', 'player_macro': 'ship_arg_s_scout_01_a_macro',
                'player_sector': 'cluster_14_sector001_macro', 'fixture': [], 'fixture_form': 'none',
                'hulls': {}, 'slots': {}, 'snapshot': {'path': 'session-save.xml.gz', 'sha256': save_sha, 'bytes': len(save_bytes)},
            }
            spec = self.sample_spec(players=8)
            built = session_start.session_from_template(tpl_session, spec, save_path)
            self.assertNotIn('continue', built)
            self.assertEqual(built['late_slots'], [2, 3, 4, 5, 6, 7, 8])
            for k in range(2, 9):
                self.assertEqual(built['hulls'][str(k)], session_start.late_hull(k))
                self.assertTrue(built['slots'][str(k)]['late'])
            # late_config_lines & late_hulls_md work for slots 2..8
            cfg_lines = session_start.late_config_lines(built)
            self.assertEqual(len(cfg_lines), 1)
            self.assertIn(f"[2]='{session_start.late_hull(2)}'", cfg_lines[0])
            self.assertIn(f"[8]='{session_start.late_hull(8)}'", cfg_lines[0])
            md_xml = session_start.late_hulls_md(built)
            self.assertIn('X4LAN_LateHulls', md_xml)
            self.assertIn('X4LAN_LateHulls.Ship2', md_xml)
            self.assertIn('X4LAN_LateHulls.Ship8', md_xml)
            self.assertNotIn('continued session', md_xml)
            # No continued-game UI/logic triggers!
            self.assertEqual(milestones.continue_lines(built), [])
            fake_files = types.SimpleNamespace(recipe={'session': built, 'open': []})
            self.assertEqual(nethost.new_slot_rows(fake_files), {})
            self.assertEqual(netjoin.place_plan(built, 2, None, 8), ([], None))
            # story_config treats fresh template session as starting all slot plots!
            story_lines, _stories, plots, _ready = gate_players.story_config(built)
            self.assertIn(2, plots)
            self.assertTrue(any('native_gate_story' in line and '[2]=' in line for line in story_lines))

    def test_build_from_template_and_kill_switch(self):
        with tempfile.TemporaryDirectory() as tmp:
            kit = netkit.Kit(fakes.release_kit(Path(tmp) / 'kit'))
            save_bytes = fakes.session_save(1)
            save_path = Path(tmp) / 'tpl-save.xml.gz'
            save_path.write_bytes(save_bytes)
            save_sha = hashlib.sha256(save_bytes).hexdigest()
            tpl_session = {
                'format': session_start.SESSION_FORMAT, 'base_start': 'x4ep1_gamestart_discover', 'base_class': 'a',
                'mode': 'factions', 'players': 1, 'seed': '276944566', 'build': '611726',
                'player_ship': '00000000000ae79c', 'player_macro': 'ship_arg_s_scout_01_a_macro',
                'player_sector': 'cluster_14_sector001_macro', 'fixture': [], 'fixture_form': 'none',
                'hulls': {}, 'slots': {}, 'snapshot': {'path': 'session-save.xml.gz', 'sha256': save_sha, 'bytes': len(save_bytes)},
            }
            tpl_save, tpl_data = netkit.save_template(kit, 'x4ep1_gamestart_discover', save_path, tpl_session, mods_key='',
                                                      log=lambda *a: None)
            self.assertEqual(tpl_save.parent.name, 'tpl-x4ep1_gamestart_discover')
            builds = []
            built = netkit.build_from_template(
                kit, tpl_save, tpl_data, self.sample_spec(players=3), 3, mode='factions',
                base_start='x4ep1_gamestart_discover', log=lambda *a: None, run=fakes.fake_build(builds),
            )
            self.assertEqual(len(builds), 1)
            self.assertEqual(built.players, 3)
            self.assertEqual(built.sha256, save_sha)
            self.assertEqual(built.recipe['session']['late_slots'], [2, 3])
            self.assertNotIn('continue', built.recipe['session'])
            # The autosave: every 20 minutes, with open places too (off there until 27 Dec); a native Linux host has none
            # (build_play_overlay refuses an interval there).
            (kit.root / 'native/libx4lan_gate_64.so').write_bytes(b'a native Linux gate')
            for opened, rejoin, linux, minutes in (((), False, False, 20), ((2, 3), False, False, 20), ((), True, False, 20),
                                                   ((3,), True, False, 20), ((2, 3), False, True, 0), ((), False, True, 0)):
                with self.subTest(opened=opened, rejoin=rejoin, linux=linux), \
                        mock.patch.object(linuxplat, 'is_native_linux', lambda environ=None: linux):
                    builds.clear()
                    netkit.build_from_template(
                        kit, tpl_save, tpl_data, self.sample_spec(players=3), 3, mode='factions', open_slots=opened,
                        rejoin=rejoin, base_start='x4ep1_gamestart_discover', log=lambda *a: None, run=fakes.fake_build(builds))
                    command = [str(a) for a in builds[-1]]
                    self.assertEqual('--open' in command, bool(opened))
                    self.assertEqual(float(command[command.index('--save-every') + 1]), minutes)
            # Default ON on experimental; X4MP_BASE_TEMPLATE=0 disables and =1 enables try_template_session
            self.assertTrue(netkit.base_template_on({}))
            self.assertTrue(netkit.base_template_on({netkit.BASE_TEMPLATE_ENV: '1'}))
            with mock.patch.dict(os.environ, {netkit.BASE_TEMPLATE_ENV: '0'}):
                self.assertFalse(netkit.base_template_on())
                self.assertIsNone(netkit.try_template_session(kit, 3, mode='factions', base_start='x4ep1_gamestart_discover'))

    def test_probe_lua_allows_k_ge_2_and_again_le_64(self):
        probe = (ROOT / 'tools/dev/native_gate_probe.lua').read_text(encoding='utf-8')
        self.assertIn("again>=1 and again<=64,'native_gate_again must be 1..64'", probe)
        self.assertIn("k>=1 and k<=PILOT_SLOTS_MAX", probe)


if __name__ == '__main__':
    unittest.main()
