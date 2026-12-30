"""Who is not in this session at all (lockstep/launcher/nothere.py)."""
import pathlib
import sys
import types
import unittest

ROOT = pathlib.Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / 'src'))
from lockstep.launcher import nothere   # noqa: E402

ROW = '[=ERROR=] 9.0 [X4LAN] NATIVE_GATE '


def start(*here, slot=1, host_slot=1, clients=4, **parts):
    return types.SimpleNamespace(slot=slot, host_slot=host_slot, clients=clients, here=here, **parts)


class SlotsTests(unittest.TestCase):
    def test_the_host_and_a_friend_know_the_same(self):
        self.assertEqual(nothere.slots(start(1, 2, stand_in=(3, 4))), [3, 4])
        self.assertEqual(nothere.slots(start(1, 2, 3, gone_at_start=(4,), stand_in=())), [4])
        self.assertEqual(nothere.slots(start(1, 2, 3, open_slots=(3, 4), stand_in=())), [4])   # open while it runs
        self.assertEqual(nothere.slots(start(1, 2, slot=2)), [3, 4])
        self.assertEqual(nothere.slots(start(1, 2, 3, 4, slot=3)), [])

    def test_a_friend_without_the_lobbys_players_says_nothing(self):
        self.assertEqual(nothere.slots(start(slot=2)), [])
        self.assertEqual(nothere.slots(types.SimpleNamespace(slot=2, clients=4)), [])

    def test_a_game_hosted_by_player_3_and_a_servers_own_place(self):
        self.assertEqual(nothere.slots(start(3, 4, slot=3, host_slot=3, stand_in=(1, 2))), [1, 2])
        self.assertEqual(nothere.slots(start(2, 3, slot=2)), [4])   # the host's place is never empty: no row, no word

    def test_who_was_here_before_the_resync_is_named(self):
        self.assertEqual(nothere.slots(start(1, stand_in=(2, 3, 4)), {'here': [1, 2]}), [3, 4])
        self.assertEqual(nothere.slots(start(1, 2, slot=2), {'here': [1, 2, 3]}), [4])
        self.assertEqual(nothere.slots(start(1, 2, stand_in=(3, 4)), {'x': 1}), [3, 4])

    def test_the_lines(self):
        self.assertEqual(nothere.config_line([3, 4]), 'X4LAN_CONFIG.native_gate_not_here = {3, 4}\n')
        self.assertEqual(nothere.config_line([]), '')
        self.assertEqual([nothere.listed(names) for names in ([], ['Ana'], ['Ana', 'Kim'], ['Ana', 'Kim', 'player 4'])],
                         ['', 'Ana', 'Ana and Kim', 'Ana, Kim and player 4'])


class CountTests(unittest.TestCase):
    def test_a_friend_comes_for_place_3_and_leaves(self):
        info = {}
        count = nothere.Count(info, 4, [3, 4])

        def after(row):
            count.client_line(1, ROW + row)
            return info['here']
        self.assertEqual(info, {'here': [1, 2], 'not_here': [3, 4]})
        self.assertEqual(after('JOIN_ABORT tick=0 k=3 reason=dropped'), [1, 2])
        self.assertEqual(after('JOIN_HANDOVER tick=590 k=3 at=600'), [1, 2, 3])
        self.assertEqual(after('SESSION_WATCH host_seen slot=1 host=1 tick=1'), [1, 2, 3])
        self.assertEqual(after('JOIN_ABORT tick=900 k=3 reason=mismatch'), [1, 2, 3])
        self.assertEqual(after('JOIN_ABORT tick=900 k=3 reason=dropped'), [1, 2])

    def test_who_fell_out_is_not_here_in_the_next_round(self):
        info = {}
        count = nothere.Count(info, 4, [4])
        count.client_line(1, ROW + 'SESSION_WATCH slot=p1 active=1 dropped=10 poll=nil at=700')
        self.assertEqual(info, {'here': [1, 3], 'not_here': [2, 4]})
        count.client_line(1, ROW + 'SESSION_WATCH slot=p1 active=nil dropped=0 poll=nil at=nil')   # the session closes
        self.assertEqual(info, {'here': [1, 3], 'not_here': [2, 4]})


if __name__ == '__main__':
    unittest.main()
