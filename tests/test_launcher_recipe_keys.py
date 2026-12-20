"""Recipe: a joiner applies only the listed gate keys of a host's recipe (netkit.joiner_recipe_sets)."""
import sys
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / 'src'))
sys.path.insert(0, str(ROOT / 'tools/dev'))
from lockstep.launcher import netkit  # noqa: E402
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


class NamesAndLists(unittest.TestCase):
    def test_a_game_name_keeps_no_braces_backslash_or_double_quote(self):
        from lockstep.launcher import netplay
        self.assertEqual(netplay.clean_name('My {game} "one" \\ two'), 'My game one  two')

    def test_the_list_writer_keeps_no_line_breaks(self):
        from lockstep.launcher import lobby
        self.assertEqual(lobby.lua_list(['a\r\nb', 'c']), "{'ab','c'}")


if __name__ == '__main__':
    unittest.main()
