"""Each local X4 process may export a web map without overwriting its neighbour's observations."""
import os
from pathlib import Path
import sys
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / 'src'))
from lockstep.launcher import session  # noqa: E402


class ClientMaps(unittest.TestCase):
    def test_explicit_opt_in_and_separate_files(self):
        run = Path('a run')
        with patch.dict(os.environ, {'X4LS_CLIENT_MAPS': '1', 'X4MP_WEBMAP_FILE': 'shared.json'}):
            for slot in (1, 2, 8):
                env = session.client_environment_for_run(run, slot)
                self.assertEqual(Path(env['X4MP_WEBMAP_FILE']), run.absolute() / f'client{slot}' / 'live-map.json')
                self.assertIn('SteamAppId', env)
            self.assertEqual(os.environ['X4MP_WEBMAP_FILE'], 'shared.json')

    def test_game_log_export_only_by_explicit_option(self):
        key = 'X4LAN_CONFIG.native_gate_webmap_log = true'
        with patch.dict(os.environ, {'X4LS_CLIENT_MAPS': 'log', 'X4MP_WEBMAP_FILE': 'shared.json'}):
            self.assertEqual(session.client_tail().splitlines().count(key), 1)
            self.assertNotIn('X4MP_WEBMAP_FILE', session.client_environment_for_run(Path('a run'), 1))
            self.assertEqual(os.environ['X4MP_WEBMAP_FILE'], 'shared.json')
            for mode in ('0', '1', ''):
                os.environ['X4LS_CLIENT_MAPS'] = mode
                self.assertNotIn(key, session.client_tail())

    def test_existing_setting_unchanged_unless_enabled(self):
        with patch.dict(os.environ, {'X4LS_CLIENT_MAPS': '0', 'X4MP_WEBMAP_FILE': 'shared.json'}):
            self.assertEqual(session.client_environment_for_run(Path('a run'), 1)['X4MP_WEBMAP_FILE'], 'shared.json')
            os.environ.pop('X4MP_WEBMAP_FILE')
            os.environ.pop('X4LS_CLIENT_MAPS')
            self.assertNotIn('X4MP_WEBMAP_FILE', session.client_environment_for_run(Path('a run'), 2))


if __name__ == '__main__':
    unittest.main()
