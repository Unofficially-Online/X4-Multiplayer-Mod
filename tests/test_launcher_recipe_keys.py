"""Recipe: a joiner applies only the listed gate keys of a host's recipe (netkit.joiner_recipe_sets)."""
import json
import os
import sys
import tempfile
import unittest
from pathlib import Path
from unittest import mock

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / 'src'))
sys.path.insert(0, str(ROOT / 'tools/dev'))
sys.path.insert(0, str(ROOT / 'tests'))
import netplay_fakes as fakes  # noqa: E402
from lockstep.launcher import netkit, session  # noqa: E402
import native_gate_defaults as defaults  # noqa: E402


class RecipeKeys(unittest.TestCase):
    def run_sets(self, sets, environ=None):
        rows = []
        kept = netkit.joiner_recipe_sets(sets, rows.append, environ or {})
        return kept, rows

    def test_a_listed_key_is_applied(self):
        kept, rows = self.run_sets(['native_gate_p2p=true', 'native_gate_server_slot=3'])
        self.assertEqual(kept, ['native_gate_p2p=true', 'native_gate_server_slot=3'])
        self.assertEqual(rows, [])

    def test_the_session_milestones_table_is_applied(self):
        kept, _ = self.run_sets(['native_gate_milestones={save=true,watch={}}'])
        self.assertEqual(len(kept), 1)

    def test_a_key_that_is_not_on_the_list_is_refused_and_the_rest_goes_on(self):
        kept, rows = self.run_sets(['native_gate_made_up_option=1', 'native_gate_p2p=true'])
        self.assertEqual(kept, ['native_gate_p2p=true'])
        self.assertEqual(len(rows), 1)
        self.assertIn('native_gate_made_up_option', rows[0])
        self.assertNotIn('=1', rows[0])

    def test_test_only_and_excluded_keys_are_off_the_list(self):
        keys = netkit.recipe_keys()
        for key in set(defaults.DIAGNOSTIC_KEYS) | set(defaults.EXCLUDED_KEYS):
            self.assertNotIn(key, keys, key)
        for key in keys:
            self.assertIsNone(netkit.RECIPE_NAME_OFF.search(key[len('native_gate_'):]), key)
        self.assertNotIn('native_gate_test', keys)
        self.assertNotIn('native_gate_relay_host', keys)

    def test_a_plain_only_name_takes_true_false_or_a_number(self):
        keys = frozenset({'native_gate_made_up_path_option'})
        self.assertTrue(netkit.recipe_item_allowed('native_gate_made_up_path_option', 'true', keys))
        self.assertTrue(netkit.recipe_item_allowed('native_gate_made_up_path_option', '12', keys))
        self.assertFalse(netkit.recipe_item_allowed('native_gate_made_up_path_option', "'word'", keys))

    def test_the_defaults_feature_keys_are_on_the_list(self):
        keys = netkit.recipe_keys()
        for key in ('native_gate_transfer', 'native_gate_seta', 'native_gate_tick_dynamic'):
            self.assertIn(key, keys)

    def test_the_local_switch_keeps_every_item(self):
        sets = ['native_gate_made_up_option=1', 'native_gate_p2p=true']
        kept, rows = self.run_sets(sets, {netkit.RECIPE_TEST_KEYS_ENV: '1'})
        self.assertEqual(kept, sets)
        self.assertEqual(rows, [])

    def test_the_switch_is_read_from_the_environment_only(self):
        kept, _ = self.run_sets(['native_gate_made_up_option=1'], {netkit.RECIPE_TEST_KEYS_ENV: ''})
        self.assertEqual(kept, [])

    def test_the_joiner_build_passes_only_listed_keys_and_the_host_build_keeps_its_own(self):
        recipe = {'players': 2, 'mode': 'coop', 'minutes': 60, 'lua_block': 'x', 'join_mode': 'hot', 'full_logs': False, 'open': [], 'rejoin': [],
                  'set': ['native_gate_made_up_option=1', 'native_gate_p2p=true']}
        seen = {}

        class Done(Exception):
            pass

        def run(command, **_):
            seen['sets'] = [command[i + 1] for i, a in enumerate(command[:-1]) if a == '--set']
            raise Done

        out = Path(ROOT / '.local' / 'recipe-keys-test' / 'overlay')
        for joiner, want in ((True, ['native_gate_p2p=true']), (False, recipe['set'])):
            with self.assertRaises(Done):
                netkit.build_overlay(recipe, out / 'save.xml.gz', out / 'gate.dll', out, log=lambda _: None, run=run,
                                     joiner=joiner)
            self.assertEqual(seen['sets'], want)


class TheHostsOwn(unittest.TestCase):
    """What a joiner leaves out the host leaves out too (netkit.session_shared_keys): a continued test game's settings on
    one PC alone parted the two (sl-gone-0292k-c, 25 Dec). The builder is a stand-in, no X4."""

    def setUp(self):
        self.enterContext(mock.patch.dict(os.environ))
        os.environ.pop(netkit.RECIPE_TEST_KEYS_ENV, None)
        os.environ.pop('X4LS_SERVER_SLOT', None)

    def host(self, sets, code=0, **more):
        folder = Path(self.enterContext(tempfile.TemporaryDirectory()))
        overlay, save = folder / 'overlay', folder / 'session-save.xml.gz'
        overlay.mkdir()
        save.write_bytes(b'save')
        first = dict(fakes.recipe_for(2, 'a' * 64, 'b' * 64), minutes=session.NO_LIMIT_MINUTES, set=sets, **more)
        (overlay / netkit.RECIPE).write_text(json.dumps(first))
        built, log = [], []

        def run(command, **kw):
            built.append([command[i + 1] for i, word in enumerate(command) if word == '--set'])
            if not code:
                out = Path(command[command.index('--out') + 1])
                out.mkdir()
                (out / netkit.RECIPE).write_text(json.dumps(dict(first, set=built[-1],
                                                                 save_every=float(command[command.index('--save-every') + 1]))))
            return mock.Mock(returncode=code, stdout='', stderr='')
        files = netkit.session_of_overlay(overlay, save)
        return files, lambda: netkit.session_unlimited(mock.Mock(gate_dll=folder / 'gate.dll'), files, log.append, run), built, log

    def test_a_test_games_autosave_step_goes_and_the_rest_stays(self):
        files, again, built, log = self.host(['native_gate_save_every=2000', 'native_gate_p2p=true'])
        hosted = again()
        self.assertEqual((built, hosted.recipe['set'], hosted.overlay), ([['native_gate_p2p=true']], ['native_gate_p2p=true'], files.overlay))
        self.assertEqual(netkit.joiner_recipe_sets(hosted.recipe['set'], log.append, {}), hosted.recipe['set'])   # nothing left to part on
        self.assertIn('native_gate_save_every', log[0])
        self.assertNotIn('2000', log[0])

    def test_a_players_own_game_is_not_built_again(self):
        for sets in ([], ['native_gate_p2p=true'], ['native_gate_milestones={save=true,watch={}}']):
            files, again, built, log = self.host(sets)
            self.assertIs(again(), files)
            self.assertEqual((built, log), ([], []))

    def test_a_test_launcher_keeps_every_setting_as_its_joiners_do(self):
        files, again, built, _ = self.host(['native_gate_save_every=2000'])
        with mock.patch.dict(os.environ, {netkit.RECIPE_TEST_KEYS_ENV: '1'}):
            self.assertIs(again(), files)
        self.assertFalse(built)

    def test_a_players_save_on_a_server_names_the_slot_nobody_plays(self):
        files, again, built, log = self.host(['native_gate_p2p=true'], save_every=0)
        with mock.patch.dict(os.environ, {'X4LS_SERVER_SLOT': '1'}):
            hosted = again()
            want = ['native_gate_p2p=true', 'native_gate_server_slot=1']
            self.assertEqual((built, hosted.recipe['set'], hosted.recipe['save_every']), ([want], want, netkit.SERVER_SAVE_EVERY))
            self.assertEqual(netkit.joiner_recipe_sets(want, log.append, {}), want)   # every joiner's copy has the line
            self.assertIs(netkit.session_unlimited(mock.Mock(), hosted, log.append), hosted)   # its next round: as it is
        self.assertIn('for a server: slot 1', log[0])

    def test_a_servers_save_at_home_names_none(self):
        files, again, built, log = self.host(['native_gate_server_slot=1', 'native_gate_p2p=true'], save_every=15)
        hosted = again()
        self.assertEqual((built, hosted.recipe['save_every']), ([['native_gate_p2p=true']], 15))
        self.assertIn('for a host who plays', log[0])

    def test_one_that_can_not_be_built_again_is_not_hosted(self):
        files, again, _, _ = self.host(['native_gate_save_every=2000'], code=1)
        with self.assertRaises(netkit.KitError):
            again()
        self.assertTrue((files.overlay / netkit.RECIPE).is_file())


class NamesAndLists(unittest.TestCase):
    def test_a_game_name_keeps_no_braces_backslash_or_double_quote(self):
        from lockstep.launcher import netplay
        self.assertEqual(netplay.clean_name('My {game} "one" \\ two'), 'My game one  two')

    def test_the_list_writer_keeps_no_line_breaks(self):
        from lockstep.launcher import lobby
        self.assertEqual(lobby.lua_list(['a\r\nb', 'c']), "{'ab','c'}")


if __name__ == '__main__':
    unittest.main()
