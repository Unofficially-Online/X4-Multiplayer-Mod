"""The places of a server's game (serverplaces, SETTINGS): whose each is, and one its owner lets go. Plain Python, no game."""
import json
import os
import sys
import tempfile
import unittest
from pathlib import Path
from unittest import mock

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / 'src'))
from lockstep.launcher import lobby, nethost, rejoin, serverkeep, serverplaces, serverstart  # noqa: E402

INFO = {'players': 4, 'names': {'2': 'Anna', '3': 'Ben'}, 'seated': {'2': 'Anna'}, 'sat': [2, 3], 'never': [4], 'parked': [3, 4]}


class Places(unittest.TestCase):
    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.at, self.said = Path(folder.name), []
        self.file = self.at / serverstart.PLACES
        env = mock.patch.dict(os.environ, {serverplaces.ENV: str(self.file)})
        env.start()
        self.addCleanup(env.stop)

    def go(self, slot, name):
        serverplaces.write(self.file, {slot: serverplaces.key_of(name)})

    def record(self, info=INFO):
        serverkeep.record_path(self.at, serverstart.LANE).parent.mkdir(parents=True, exist_ok=True)
        serverkeep.record_path(self.at, serverstart.LANE).write_text(json.dumps({'format': serverkeep.FORMAT, 'info': info}), encoding='utf-8')

    def ask(self, *texts):
        left = list(texts)
        return serverstart.place_question(self.at, self.settings, lambda q: left.pop(0), self.said.append)

    def test_nothing_let_go_changes_nothing(self):
        self.assertIs(serverplaces.info_left(INFO), INFO)
        self.assertEqual(serverplaces.names_left({2: 'Anna', 3: 'Ben'}), {2: 'Anna', 3: 'Ben'})

    def test_a_place_let_go_counts_as_never_played(self):
        self.go(3, 'Ben')
        info = serverplaces.info_left(INFO)
        self.assertEqual((info['names'], info['seated'], info['sat'], info['never']), ({'2': 'Anna'}, {'2': 'Anna'}, [2], [3, 4]))
        new = {'known': 0, 'name': 'Cleo', 'key': 'k'}
        self.assertEqual(rejoin.new_friends({'save_players': 4, 'never': info['never'], 'friends': [new]}), {3: new})

    def test_the_saves_forget_the_name_too(self):
        self.go(3, 'ben ')   # as savedgames.name_key: case and outer spaces do not count
        self.assertEqual(nethost.with_older_names({'names': {2: 'Anna', 3: 'Ben'}}, None)['names'], {2: 'Anna'})

    def test_a_new_name_there_stays(self):
        self.go(3, 'Ben')
        info = dict(INFO, names={'2': 'Anna', '3': 'Cleo'}, seated={'3': 'Cleo'})
        self.assertIs(serverplaces.info_left(info), info)
        self.assertEqual(serverplaces.names_left({3: 'Cleo'}), {3: 'Cleo'})

    def test_whoever_sits_there_ends_it(self):
        self.go(3, 'Ben')
        serverplaces.taken(INFO, self.said.append)          # nobody sits in 3
        self.assertEqual(list(serverplaces.let_go()), [3])
        serverplaces.taken(dict(INFO, seated={'3': 'Ben'}), self.said.append)   # he came back first: his again
        self.assertEqual(serverplaces.let_go(), {})
        self.assertIn('place(s) 3', self.said[0])

    def test_a_broken_file_lets_nothing_go(self):
        self.file.write_text('{', encoding='utf-8')
        self.assertEqual(serverplaces.let_go(), {})

    def test_settings_shows_the_holders_and_takes_one(self):
        self.record()
        self.settings = {}
        self.assertEqual(self.ask('4', '9', '3'), {3: serverplaces.key_of('Ben')})   # nobody's place, no place, Ben's
        self.assertEqual([line.split() for line in self.said if line.startswith('  ')][:3], [['2', 'Anna'], ['3', 'Ben'], ['4', 'free']])
        self.settings = {'let_go': {'3': serverplaces.key_of('Ben')}}   # (as read from its file)
        self.said.clear()
        self.assertEqual(self.ask(''), {3: serverplaces.key_of('Ben')})
        self.assertIn('  3  free', self.said)

    def test_start_hands_them_to_the_server_once(self):
        self.record()
        settings = {'game': 'x', 'friends': 3, 'name': 'My server', 'let_go': {'3': serverplaces.key_of('Ben')}}
        serverplaces.write(self.file, {2: 'of the start before'})
        with mock.patch.object(lobby, 'stamp_pid', side_effect=lambda data, pid: data):
            made = mock.Mock(return_value=mock.Mock(pid=1))
            serverstart.start(settings, self.at, popen=made)
            self.assertEqual(made.call_args.kwargs['env'][serverplaces.ENV], str(self.file))
            self.assertEqual(serverplaces.let_go(), {2: 'of the start before', 3: serverplaces.key_of('Ben')})
            serverstart.start(settings, self.at, new=True, popen=made)   # a new game has nobody's places
            self.assertEqual(serverplaces.let_go(), {})

    def test_no_game_or_no_friends_no_question(self):
        self.settings = {}
        self.assertEqual(self.ask(), {})
        self.record(dict(INFO, names={}, seated={}))
        self.assertEqual(self.ask(), {})


if __name__ == '__main__':
    unittest.main()
