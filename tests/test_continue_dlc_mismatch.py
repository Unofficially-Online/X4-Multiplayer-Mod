"""Regression tests for the CONTINUE DLC-mismatch bug:
When Host's running X4 has 7 active DLCs (e.g. mini_01 Hyperion + mini_02 Envoy enabled) while an older continued
save's <patches> and play-recipe.json only list 5 DLCs, Joiner (5 DLCs) must NEVER slip past pre-join DLC checks and
desync on step 1; Host's LobbyGame/profile must also isolate left-out DLCs cleanly and refuse saves with missing DLCs.
"""
import gzip
import hashlib
import json
import os
from pathlib import Path
import sys
import tempfile
import unittest
from unittest import mock

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / 'src'))
sys.path.insert(0, str(ROOT / 'tests'))

import netplay_fakes as fakes
from lockstep.launcher import game as x4game, netjoin, netkit, netlobby, netplay, prepfinger, profile
from test_launcher_netplay import FlowCase

FIVE_DLCS = {
    'ego_dlc_split': '900',
    'ego_dlc_terran': '900',
    'ego_dlc_pirate': '900',
    'ego_dlc_boron': '900',
    'ego_dlc_timelines': '900',
}
SEVEN_DLCS = {
    **FIVE_DLCS,
    'ego_dlc_mini_01': '900',
    'ego_dlc_mini_02': '900',
}


def make_save_bytes(dlcs):
    rows = ''.join(f'<patch extension="{dlc}" version="{ver}" name="{dlc}"/>\n' for dlc, ver in sorted(dlcs.items()))
    xml = (
        '<?xml version="1.0" encoding="UTF-8"?>\n<savegame>\n<info>\n'
        '<game id="X4" version="900" build="634655" start="x4ep1_gamestart_discover" seed="42"/>\n'
        f'<patches>\n{rows}<history>\n</history>\n</patches>\n'
        '</info>\n<universe/>\n</savegame>\n'
    )
    return gzip.compress(xml.encode('utf-8'))


# The save of a host without any DLC: X4 writes no <patches> header at all
BARE_SAVE = gzip.compress(b'<?xml version="1.0" encoding="UTF-8"?>\n<savegame>\n<info>\n'
                          b'<game id="X4" version="900" build="634655" start="x4ep1_gamestart_discover" seed="42"/>\n'
                          b'</info>\n<universe/>\n</savegame>\n')


def make_fake_install(root, dlcs):
    install = Path(root) / 'X4 Foundations'
    (install / 'extensions').mkdir(parents=True, exist_ok=True)
    (install / 'X4.exe').write_bytes(b'MZ')
    for dlc, ver in sorted(dlcs.items()):
        folder = install / 'extensions' / dlc
        folder.mkdir(parents=True, exist_ok=True)
        (folder / 'content.xml').write_text(
            f'<?xml version="1.0"?><content id="{dlc}" version="{ver}" name="{dlc}" enabled="1" save="1"/>\n',
            encoding='utf-8',
        )
    return install


class ContinueDlcMismatchFlowTests(FlowCase):
    """End-to-end DLC mismatch tests across master relay and LAN CONTINUE flows."""

    def make_continue_setup(self, master, host_installed, host_active, save_dlcs, reachable=False):
        save_bytes = make_save_bytes(save_dlcs)
        runs = self.root / 'host-runs'
        save_dir = runs / 'run1/saves/player'
        save_dir.mkdir(parents=True, exist_ok=True)
        save_file = save_dir / 'mine-t9000.xml.gz'
        save_file.write_bytes(save_bytes)
        sidecar = {
            'format': 'X4LAN_MILESTONE_SAVE_1',
            'kind': 'player',
            'file': 'mine-t9000.xml.gz',
            'tick': 9000,
            'sha256': hashlib.sha256(save_bytes).hexdigest(),
            'names': {'1': 'PaperKite', '2': 'Lanterna'},
            'session': {'players': 2, 'mode': 'coop', 'base_start': 'x4ep1_gamestart_discover'},
            'recipe': {'open': [], 'dlcs': dict(save_dlcs)},
            'save_name': 'mine',
            'game': {'id': '0123456789abcdef', 'name': 'Coop Save', 'played_ticks': 9000, 'slot': 1},
        }
        (save_dir / 'mine-t9000.json').write_text(json.dumps(sidecar), encoding='utf-8')
        files = fakes.make_session(self.root / 'host-continue-session', 2, save=save_bytes)
        # Ensure play-recipe.json explicitly starts with ONLY the older save's 5 DLCs
        recipe_path = Path(files.overlay) / netkit.RECIPE
        recipe = json.loads(recipe_path.read_text(encoding='utf-8'))
        recipe['dlcs'] = dict(save_dlcs)
        recipe_path.write_text(json.dumps(recipe, sort_keys=True), encoding='utf-8')
        files.recipe['dlcs'] = dict(save_dlcs)

        net = fakes.network(master, fakes.FakeNat(reachable=reachable)) if master is not None else fakes.network(None)
        kw = {'host_files': files, 'auto_start': False}
        if master is None:
            kw['master_url'] = None
        host = self.flow('paperkite', net, **kw)
        host.backend.saved_games_folder = lambda: runs
        host.backend.continue_session = lambda saved, progress, cancelled: files
        host.backend.chat_name = lambda: 'PaperKite'
        host.backend.installed_dlcs = lambda: dict(host_installed)
        host.backend.active_dlcs = lambda _files=None: dict(host_active) if host_active is not None else None
        return host, hashlib.sha256(save_bytes).hexdigest()[:16], files

    def test_continue_7_active_vs_5_saved_blocks_5_dlc_joiner_over_master_relay(self):
        """DLC mismatch over master relay: older save has 5 DLCs, Host X4 has 7 active DLCs ->
        Host refreshes play-recipe.json with all 7 active DLCs and 5-DLC Joiner is cleanly blocked before X4 starts."""
        master = fakes.FakeMaster()
        host, save_id, _ = self.make_continue_setup(master, SEVEN_DLCS, SEVEN_DLCS, FIVE_DLCS, reachable=False)
        host.request(f'CONTINUE|0|{save_id}|Coop Save')
        self.wait_phase(host, 'hosting', 20)

        # Uploaded play-recipe.json on master must advertise Host's actual 7 active DLCs
        game_id = next(iter(master.games))
        uploaded_recipe = json.loads(master.games[game_id]['files'][netkit.RECIPE].decode('utf-8'))
        self.assertEqual(uploaded_recipe.get('dlcs'), SEVEN_DLCS)

        # Joiner (Lanterna) with only 5 DLCs MUST be blocked cleanly before building overlay or starting X4
        joiner = self.flow('lanterna', fakes.network(master))
        joiner.chat_name = lambda: 'Lanterna'
        joiner.backend.chat_name = lambda: 'Lanterna'
        joiner.backend.installed_dlcs = lambda: dict(FIVE_DLCS)
        joiner.request(f'JOINCODE|{master.games[game_id]["code"]}')
        self.wait_phase(joiner, 'error', 20)
        joined_error = ' '.join(joiner.state.lines)
        self.assertIn('Hyperion Pack', joined_error)
        self.assertIn('Envoy Pack', joined_error)
        self.assertIn('install them in Steam', joined_error)
        self.assertEqual(self.builds, [])
        self.assertEqual(joiner.backend.installed, [])

        # Joiner with all 7 DLCs passes cleanly
        joiner7 = self.flow('seven', fakes.network(master))
        joiner7.backend.chat_name = lambda: 'Seven'
        joiner7.backend.installed_dlcs = lambda: dict(SEVEN_DLCS)
        joiner7.request(f'JOINCODE|{master.games[game_id]["code"]}')
        self.wait_phase(joiner7, 'waiting', 20)
        self.assertEqual(len(self.builds), 1)

    def test_continue_x4_beside_syncs_active_dlcs_after_x4_ready(self):
        """When x4_beside finishes after initial upload and Host's running X4 reports 7 active DLCs while the saved
        recipe had 5, sync_active_dlcs re-uploads play-recipe.json with all 7 DLCs before the lobby accepts start."""
        master = fakes.FakeMaster()
        host, save_id, _ = self.make_continue_setup(master, SEVEN_DLCS, None, FIVE_DLCS, reachable=False)
        installed_ready = [False]
        orig_install = host.backend.install_session

        def slow_install(files, progress, check=None):
            orig_install(files, progress, check=check)
            installed_ready[0] = True

        host.backend.install_session = slow_install
        host.backend.active_dlcs = lambda _files=None: dict(SEVEN_DLCS) if installed_ready[0] else None
        host.request(f'CONTINUE|0|{save_id}|Coop Save')
        self.wait_phase(host, 'hosting', 20)

        game_id = next(iter(master.games))
        uploaded_recipe = json.loads(master.games[game_id]['files'][netkit.RECIPE].decode('utf-8'))
        self.assertEqual(uploaded_recipe.get('dlcs'), SEVEN_DLCS)

        joiner = self.flow('lanterna', fakes.network(master))
        joiner.backend.chat_name = lambda: 'Lanterna'
        joiner.backend.installed_dlcs = lambda: dict(FIVE_DLCS)
        joiner.request(f'JOINCODE|{master.games[game_id]["code"]}')
        self.wait_phase(joiner, 'error', 20)
        self.assertIn('Hyperion Pack', ' '.join(joiner.state.lines))

    def test_continue_7_active_vs_5_saved_blocks_5_dlc_joiner_over_lan(self):
        """DLC mismatch over LAN: Host has 7 active DLCs while continued save lists 5 -> 5-DLC Joiner blocked."""
        host, save_id, _ = self.make_continue_setup(None, SEVEN_DLCS, SEVEN_DLCS, FIVE_DLCS)
        host.request(f'CONTINUE|1|{save_id}|Coop Save')
        self.wait_phase(host, 'hosting', 20)

        joiner = self.flow('lanterna', fakes.network(None), master_url=None)
        joiner.backend.chat_name = lambda: 'Lanterna'
        joiner.backend.installed_dlcs = lambda: dict(FIVE_DLCS)
        joiner.request(f'JOINCODE|127.0.0.1:{self.port}')
        self.wait_phase(joiner, 'error', 20)
        joined_error = ' '.join(joiner.state.lines)
        self.assertIn('Hyperion Pack', joined_error)
        self.assertIn('Envoy Pack', joined_error)
        self.assertEqual(self.builds, [])
        self.assertEqual(joiner.backend.installed, [])

    def test_continue_5_active_left_out_allows_5_dlc_joiner(self):
        """When a 7-DLC Host's LobbyGame cleanly leaves out mini_01 & mini_02 (5 active DLCs matching the save),
        a 5-DLC Joiner passes cleanly and both run the same 5 DLCs."""
        master = fakes.FakeMaster()
        host, save_id, _ = self.make_continue_setup(master, SEVEN_DLCS, FIVE_DLCS, FIVE_DLCS, reachable=False)
        host.request(f'CONTINUE|0|{save_id}|Coop Save')
        self.wait_phase(host, 'hosting', 20)

        game_id = next(iter(master.games))
        uploaded_recipe = json.loads(master.games[game_id]['files'][netkit.RECIPE].decode('utf-8'))
        self.assertEqual(uploaded_recipe.get('dlcs'), FIVE_DLCS)

        joiner = self.flow('lanterna', fakes.network(master))
        joiner.backend.chat_name = lambda: 'Lanterna'
        joiner.backend.installed_dlcs = lambda: dict(FIVE_DLCS)
        joiner.request(f'JOINCODE|{master.games[game_id]["code"]}')
        self.wait_phase(joiner, 'waiting', 20)
        self.assertEqual(len(self.builds), 1)

    def test_joiner_with_the_updated_x4_gets_in_before_the_hosts_x4_is_up(self):
        """The game is listed while the host's X4 still starts (x4_beside): a save older than both PCs' X4 must not tell
        the joiner to update. The recipe names the versions the host's X4 will run, not the save's."""
        master = fakes.FakeMaster()
        updated = {name: '910' for name in FIVE_DLCS}
        host, save_id, _ = self.make_continue_setup(master, updated, None, FIVE_DLCS, reachable=False)
        host.request(f'CONTINUE|0|{save_id}|Coop Save')
        self.wait_phase(host, 'hosting', 20)
        game_id = next(iter(master.games))
        self.assertEqual(json.loads(master.games[game_id]['files'][netkit.RECIPE].decode('utf-8')).get('dlcs'), updated)

        joiner = self.flow('lanterna', fakes.network(master))
        joiner.backend.chat_name = lambda: 'Lanterna'
        joiner.backend.installed_dlcs = lambda: dict(updated)
        joiner.request(f'JOINCODE|{master.games[game_id]["code"]}')
        self.wait_phase(joiner, 'waiting', 20)

    def check_host_without_dlcs(self, active):
        """24 Dec, a player's game apart at step 1: the host had no DLC, so its save and recipe named none, the joiner's
        check was skipped and X4 loaded another world."""
        master = fakes.FakeMaster()
        with mock.patch(__name__ + '.make_save_bytes', lambda _dlcs: BARE_SAVE):
            host, save_id, files = self.make_continue_setup(master, {}, active, {}, reachable=False)
        recipe_path = Path(files.overlay) / netkit.RECIPE
        recipe = json.loads(recipe_path.read_text(encoding='utf-8'))
        del recipe['dlcs'], files.recipe['dlcs']
        recipe_path.write_text(json.dumps(recipe, sort_keys=True), encoding='utf-8')
        self.assertEqual(x4game.save_dlcs(files.snapshot), {})
        host.request(f'CONTINUE|0|{save_id}|Coop Save')
        self.wait_phase(host, 'hosting', 20)
        game = next(iter(master.games.values()))
        self.assertEqual(json.loads(game['files'][netkit.RECIPE].decode('utf-8')).get('dlcs'), {})
        joiner = self.flow('lanterna', fakes.network(master))
        joiner.backend.chat_name = lambda: 'Lanterna'
        joiner.backend.installed_dlcs = lambda: dict(SEVEN_DLCS)
        joiner.request(f'JOINCODE|{game["code"]}')
        self.wait_phase(joiner, 'waiting', 20)
        self.assertTrue(any('the host\'s game runs without' in line for line in joiner.logs), joiner.logs)

    def test_a_joiner_with_seven_leaves_them_out_for_a_host_without(self):
        self.check_host_without_dlcs({})

    def test_a_host_without_dlcs_refuses_that_joiner_while_its_x4_still_starts(self):
        self.check_host_without_dlcs(None)

    def test_continue_refuses_when_host_is_missing_required_save_dlc(self):
        """Host missing a DLC that the saved game requires is refused cleanly before building/launching."""
        master = fakes.FakeMaster()
        missing_boron = {k: v for k, v in FIVE_DLCS.items() if k != 'ego_dlc_boron'}
        host, save_id, _ = self.make_continue_setup(master, missing_boron, missing_boron, FIVE_DLCS, reachable=False)
        host.request(f'CONTINUE|0|{save_id}|Coop Save')
        self.wait_phase(host, 'error', 20)
        err = ' '.join(host.state.lines)
        self.assertIn('Kingdom End', err)
        self.assertEqual(host.backend.installed, [])


class ContinueDlcUnitTests(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.addCleanup(self.tmp.cleanup)
        self.root = Path(self.tmp.name)
        patcher = mock.patch.object(x4game, 'NOT_IN_VIEWS', frozenset({'ego_dlc_ventures'}))
        patcher.start()
        self.addCleanup(patcher.stop)

    def test_early_recipe_check_blocks_dlc_mismatch_before_save_download(self):
        recipe_path = self.root / 'play-recipe.json'
        recipe_path.write_text(json.dumps({'dlcs': SEVEN_DLCS, 'mods': []}), encoding='utf-8')
        flow = mock.Mock()
        flow.backend.installed_dlcs.return_value = dict(FIVE_DLCS)
        job = netjoin.JoinJob.__new__(netjoin.JoinJob)
        job.flow = flow
        with self.assertRaises(netplay.JobFailed) as caught:
            job._check_recipe_mods_early(recipe_path)
        msg = ' '.join(caught.exception.lines)
        self.assertIn('Hyperion Pack', msg)
        self.assertIn('Envoy Pack', msg)

    def test_check_dlcs_enforces_union_of_save_and_recipe_dlcs(self):
        save = self.root / 'session-save.xml.gz'
        save.write_bytes(make_save_bytes(FIVE_DLCS))
        flow = mock.Mock()
        flow.backend.installed_dlcs.return_value = dict(FIVE_DLCS)
        job = netjoin.JoinJob.__new__(netjoin.JoinJob)
        job.flow = flow
        # Save only has 5 DLCs, but host's play-recipe.json advertises 7 active DLCs -> MUST fail!
        with self.assertRaises(netplay.JobFailed) as caught:
            job.check_dlcs(save, recipe={'dlcs': SEVEN_DLCS})
        msg = ' '.join(caught.exception.lines)
        self.assertIn('Hyperion Pack', msg)
        self.assertIn('Envoy Pack', msg)

    def test_a_host_without_any_dlc_makes_a_joiner_leave_theirs_out(self):
        """Report bbf3eb (24 Dec): X4 writes no <patches> into a save of the base game only; read as 'unknown' the check
        was skipped and a joiner with seven DLCs entered: another world from step 1."""
        save = self.root / 'session-save.xml.gz'
        save.write_bytes(gzip.compress(b'<?xml version="1.0"?>\n<savegame>\n<info>\n<game id="X4"/>\n</info>\n<universe/>\n'))
        job = netjoin.JoinJob.__new__(netjoin.JoinJob)
        job.flow = mock.Mock()
        job.flow.backend.installed_dlcs.return_value = dict(SEVEN_DLCS)
        job.check_dlcs(save, recipe={})                       # the recipe came before the host's X4 was up: it names none
        self.assertIn('this PC\'s X4 leaves them out for it', job.flow.log.call_args.args[0])
        with self.assertRaises(netplay.JobFailed) as caught:   # the host's X4 runs more than its save says
            job.check_dlcs(save, recipe={'dlcs': FIVE_DLCS})
        self.assertIn('This PC has DLC the host\'s game does not use', caught.exception.lines[0])
        job.flow.backend.installed_dlcs.return_value = {}
        job.check_dlcs(save, recipe={})                       # one without DLCs enters

    def test_prepfinger_detects_dlc_mismatch_and_fails_closed_even_in_log_only_mode(self):
        host_fp = {'release': '0.30.0', 'gate_dll': '1', 'save': '2', 'config': '3', 'overlay': '4',
                   'slots': {'2': {'role': 'saved player', 'start': ''}}, 'dlcs': dict(SEVEN_DLCS), 'mixed_platform': True}
        joiner_fp = {'release': '0.30.0', 'gate_dll': '9', 'save': '2', 'config': '9', 'overlay': '9',
                     'slots': {'2': {'role': 'saved player', 'start': ''}}, 'dlcs': dict(FIVE_DLCS), 'mixed_platform': True}

        self.assertEqual(prepfinger.first_difference(joiner_fp, host_fp, 2), 'dlcs')
        self.assertIsNone(prepfinger.first_difference(dict(joiner_fp, dlcs=dict(SEVEN_DLCS)), host_fp, 2))
        # Backwards compatibility: if one side lacks 'dlcs', do not false-positive
        no_dlcs = {k: v for k, v in host_fp.items() if k != 'dlcs'}
        self.assertIsNone(prepfinger.first_difference(joiner_fp, no_dlcs, 2))

        with mock.patch.dict(os.environ, {}, clear=False):
            os.environ.pop(prepfinger.SWITCH_ENV, None)
            self.assertFalse(prepfinger.check_on())
            flow = mock.Mock()
            job = netjoin.JoinJob.__new__(netjoin.JoinJob)
            job.flow = flow
            with self.assertRaises(netplay.JobFailed) as caught:
                job.compare_at_check_in({'slot': 2, 'prepared_mine': joiner_fp}, {'prepared': host_fp})
            msg = ' '.join(caught.exception.lines)
            self.assertIn('Hyperion Pack', msg)
            self.assertIn('Envoy Pack', msg)

    def test_profile_content_xml_explicitly_disables_left_out_dlcs(self):
        content = profile.content_xml(['ego_dlc_boron', 'ego_dlc_split', 'x4_lan_lab'],
                                      disabled=('ego_dlc_mini_01', 'ego_dlc_mini_02'))
        self.assertIn('<extension id="ego_dlc_boron" enabled="true" />', content)
        self.assertIn('<extension id="ego_dlc_mini_01" enabled="false" />', content)
        self.assertIn('<extension id="ego_dlc_mini_02" enabled="false" />', content)
        self.assertNotIn('<extension id="ego_dlc_mini_01" enabled="true" />', content)
        self.assertNotIn('<extension id="ego_dlc_mini_02" enabled="true" />', content)

    def test_lobby_game_take_refusal_catches_view_with_extra_dlcs_even_if_leave_is_stale(self):
        install = make_fake_install(self.root, SEVEN_DLCS)
        view = self.root / 'view'
        x4game.create_view(install, view, junction=lambda src, dst: (dst.mkdir(parents=True),
                           (dst / 'content.xml').write_bytes((src / 'content.xml').read_bytes())
                           if (src / 'content.xml').is_file() else None))
        save = self.root / 'save5.xml.gz'
        save.write_bytes(make_save_bytes(FIVE_DLCS))
        overlay = self.root / 'overlay'
        overlay.mkdir()
        (overlay / 'play-recipe.json').write_text(json.dumps({'dlcs': FIVE_DLCS}), encoding='utf-8')

        lg = netlobby.LobbyGame(mock.Mock(), install, view, 1, self.root, {'pids': [], 'views': []}, lambda: None, lambda *a: None)
        lg.target = view / 'extensions' / 'x4_lan_lab'
        lg.target.mkdir(parents=True, exist_ok=True)
        # Simulate stale self.leave matching leave_out while the actual view directory still holds all 7 DLCs!
        lg.leave = ('ego_dlc_mini_01', 'ego_dlc_mini_02')
        lg.refusal = lambda _ov, _seed: None
        lg.mods_key = ''
        form = netlobby.Form(overlay, save, 2)
        with mock.patch.object(netlobby.mods, 'key', return_value=''):
            why = lg.take_refusal(form)
        self.assertIsNotNone(why)
        self.assertIn('DLC', why)

    def test_lobby_game_take_join_checks_recipe_dlcs_when_snapshot_is_none(self):
        install = make_fake_install(self.root, SEVEN_DLCS)
        view = self.root / 'view-early'
        overlay = self.root / 'overlay-early'
        overlay.mkdir()
        (overlay / 'play-recipe.json').write_text(json.dumps({'dlcs': FIVE_DLCS}), encoding='utf-8')

        logs = []
        lg = netlobby.LobbyGame(mock.Mock(), install, view, 1, self.root, {'pids': [], 'views': []}, lambda: None, logs.append)
        lg.proc = mock.Mock()
        lg.proc.poll.return_value = None
        lg.target = view / 'extensions' / 'x4_lan_lab'
        lg.target.mkdir(parents=True, exist_ok=True)
        lg.leave = ()   # running X4 has all 7 DLCs
        lg.refusal = lambda _ov, _seed: None
        lg.install_in_place = mock.Mock(return_value=[])
        lg.mods_key = ''
        with mock.patch.object(netlobby.mods, 'key', return_value=''):
            ok = lg.take_join(overlay, 2, 47000, '0' * 32, 2, '127.0.0.1', 12345, snapshot=None)
        self.assertFalse(ok)
        self.assertFalse(lg.install_in_place.called)
        self.assertTrue(any('other DLCs than this X4 runs' in row for row in logs), logs)


if __name__ == '__main__':
    unittest.main()
