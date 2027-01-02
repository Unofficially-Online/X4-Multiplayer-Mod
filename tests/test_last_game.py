"""Back into the game one was in (src/lockstep/launcher/lastgame.py). No X4 and no network here."""
import json
import os
import sys
import tempfile
import unittest
from pathlib import Path
from unittest import mock

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / 'src'))
from lockstep.launcher import lastgame, netplay  # noqa: E402


class Gone(Exception):
    def __init__(self, status):
        super().__init__('x')
        self.status = status


class Master:
    def __init__(self, answer):
        self.answer, self.asked = answer, []

    def code(self, code):
        self.asked.append(code)
        if isinstance(self.answer, Exception):
            raise self.answer
        return self.answer


JOINED = {'role': 'join', 'mode': 'relay', 'code': 'K7QX-3FNA', 'game_name': 'Friday coop'}


class LastGame(unittest.TestCase):
    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.player = Path(folder.name) / 'player.json'
        patch = mock.patch.dict(os.environ, {'X4LS_PLAYER_FILE': str(self.player)})
        patch.start()
        self.addCleanup(patch.stop)

    def ask(self, answer, now=1000.0):
        master = Master(answer)
        return lastgame.ask(master, (Gone,), now=now), master.asked

    def test_offered_while_it_runs_and_forgotten_when_it_is_gone(self):
        self.assertEqual(self.ask({'name': 'x'}), (None, []))   # no game yet: nothing is asked
        lastgame.remember(JOINED, now=900.0)
        self.assertEqual(self.ask({'name': 'Friday coop', 'compatible': True}), ({'name': 'Friday coop', 'code': 'K7QX-3FNA'}, ['K7QX-3FNA']))
        self.assertIsNone(self.ask({'name': 'Friday coop', 'compatible': False})[0])   # another version by now
        self.assertIsNone(self.ask(Gone(503))[0])
        self.assertIsNotNone(lastgame.kept(now=1000.0))   # a silent server: asked again later
        self.assertIsNone(self.ask(Gone(404))[0])
        self.assertEqual(self.ask({'name': 'x'}), (None, []))

    def test_half_a_day_at_the_most(self):
        lastgame.remember(JOINED, now=900.0)
        self.assertEqual(self.ask({'name': 'x'}, now=901.0 + lastgame.HOLD_S), (None, []))
        self.assertNotIn('K7QX', self.player.read_text(encoding='utf-8'))   # nor does it stay in the file

    def test_only_a_game_joined_by_the_lobby_server(self):
        for joined in (None, {'role': 'host', 'code': 'K7QX-3FNA'}, {**JOINED, 'code': ''}):
            lastgame.remember(joined)
        self.assertFalse(self.player.exists())
        self.player.write_text(json.dumps({'last_game': 'x', 'name': 'Ana'}), encoding='utf-8')
        self.assertIsNone(lastgame.kept())

    def test_the_page_is_told_at_most_once_a_minute(self):
        lastgame.remember(JOINED)
        flow = netplay.Flow.__new__(netplay.Flow)
        flow.state, flow.net, flow.log = netplay.State(), netplay.Network(masterclient=None, nat=None, netifs=None, landisco=None), lambda _t: None
        master = Master({'name': 'Friday coop'})
        for _ in range(3):
            flow.show_last_game(master)
        self.assertEqual(master.asked, ['K7QX-3FNA'])
        self.assertEqual(flow.state.view()[3]['last_game'], {'name': 'Friday coop', 'code': 'K7QX-3FNA'})


if __name__ == '__main__':
    unittest.main()
