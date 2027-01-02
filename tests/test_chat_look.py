"""A player's own colour and the names over ships, set once on the settings page (src/lockstep/launcher/chatlook.py). No X4 runs here."""
import json
import os
import sys
import tempfile
import unittest
from pathlib import Path
from unittest import mock

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / 'src'))
from lockstep.launcher import chatlook, netplay  # noqa: E402


class Look(unittest.TestCase):
    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.player = Path(folder.name) / 'player.json'
        patch = mock.patch.dict(os.environ, {'X4LS_PLAYER_FILE': str(self.player)})
        patch.start()
        self.addCleanup(patch.stop)

    def test_nothing_chosen_changes_no_game(self):
        self.assertEqual((chatlook.page_view(), chatlook.config_lines()), ({'color': '', 'nametags': True}, ''))

    def test_both_are_kept_and_said_to_this_pcs_own_game(self):
        self.player.write_text(json.dumps({'name': 'Ana'}), encoding='utf-8')
        chatlook.choose_color('teal')
        chatlook.choose_nametags(False)
        self.assertEqual(chatlook.config_lines(), "X4LAN_CONFIG.native_gate_chat_color = 'teal'\nX4LAN_CONFIG.native_gate_nametags = false\n")
        chatlook.choose_color('')
        chatlook.choose_nametags(True)
        self.assertEqual(chatlook.config_lines(), '')
        self.assertEqual(json.loads(self.player.read_text(encoding='utf-8')), {'name': 'Ana', 'color': '', 'nametags': True})
        with self.assertRaises(ValueError):
            chatlook.choose_color('red')
        self.player.write_text(json.dumps({'color': "x'..os.exit()..'", 'nametags': 'no'}), encoding='utf-8')   # by hand
        self.assertEqual(chatlook.config_lines(), '')

    def test_the_requests(self):
        for text in ('COLOR|teal', 'COLOR|', 'NAMETAGS|0', 'NAMETAGS|1'):
            self.assertEqual(netplay.request_text(netplay.parse_request(text)), text)
        self.assertIsNone(netplay.parse_request('COLOR|red'))


if __name__ == '__main__':
    unittest.main()
