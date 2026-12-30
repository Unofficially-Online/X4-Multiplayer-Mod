"""A drop-in join over a lobby server whose files are older than this version's join package: refused in words before
anybody saves for it. Mocked: no X4, no server."""
import sys
import types
import unittest
from pathlib import Path
from unittest import mock

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / 'src'))

from lockstep.launcher import netjoin, netplay  # noqa: E402

TOKEN = '0123456789abcdef' * 2


def told(mode='relay', path=None, **relay):
    start = {'load_at': 100, 'mode': mode, 'relay': {'host': '203.0.113.5', 'port': 47010, 'token': TOKEN, **relay}}
    return {**start, 'path': path} if path else start


class LateOverOldServer(unittest.TestCase):
    def test_only_a_late_joiner_of_a_game_on_an_older_server_is_refused(self):
        for start, late, refused in ((told(), True, True), (told(lane_bytes=True), True, False), (told(lane_bytes=1), True, True),
                                     (told(), False, False), (told('direct'), True, False), (told(path='turn'), True, False),
                                     (told('direct', path='vlan'), True, False)):
            with self.subTest(start=start, late=late):
                lines = netplay.late_over_old_server(netplay.checked_start(start), late)
                self.assertEqual(lines, netplay.LATE_OLD_SERVER if refused else None)

    def job(self, start, late):
        """The joiner's wait for the start, up to the first thing it does with it (relay_address)."""
        job = netjoin.JoinJob.__new__(netjoin.JoinJob)
        self.lines = []
        job.flow = types.SimpleNamespace(log=self.lines.append, master_ping=lambda master: (None, None), lobby_news=lambda answer: None,
                                         place_is=lambda slot: None, net=None, config=None, backend=None)
        job.on_end = job.show = lambda *a, **k: None
        job.check = lambda: None
        job.command = lambda: None
        job.rejoining = lambda: None
        job.lobby_cards_notice = lambda answer: None
        job.relay_address = mock.Mock(side_effect=InterruptedError)
        watch = types.SimpleNamespace(stop=lambda: None, gone=lambda: False, removed=lambda: False,
                                      latest=lambda: {'state': 'running', 'start': start, 'players': []})
        game = {'slot': 2, 'late': late, 'network': {}, 'master': None, 'game_id': 'g', 'ticket': 't', 'info': {}}
        with mock.patch.object(netplay, 'LobbyWatch', return_value=watch), \
                mock.patch.object(netplay, 'line_beside', return_value=mock.Mock(return_value=None, **{'silent.return_value': False})), \
                mock.patch.object(netplay, 'master_error_types', return_value=(OSError,)):
            job.wait_for_master_start(game, types.SimpleNamespace(players=2, recipe={}), [])

    def test_the_join_ends_in_words_before_the_relay_is_asked(self):
        with self.assertRaises(netplay.JobFailed) as failed:
            self.job(told(), True)
        self.assertEqual(failed.exception.lines, netplay.LATE_OLD_SERVER)
        self.assertTrue([line for line in self.lines if 'not tried' in line], self.lines)
        for start, late in ((told(lane_bytes=True), True), (told(), False)):
            with self.subTest(start=start, late=late), self.assertRaises(InterruptedError):
                self.job(start, late)


if __name__ == '__main__':
    unittest.main()
