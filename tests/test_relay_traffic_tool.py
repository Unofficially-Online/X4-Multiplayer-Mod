"""Read actual Traffic rows in memory, without a network or a game."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / 'tools/dev'))
from native_gate_relay import Traffic  # noqa: E402
from relay_traffic import intervals  # noqa: E402


class TrafficReport(unittest.TestCase):
    def test_rates_from_differences_including_the_final_short_interval(self):
        traffic = Traffic(0)
        peers = {1: ('localhost', 100)}
        traffic.note(peers[1], 120, False)
        traffic.note(peers[1], 400, True)
        first = traffic.row(1200, peers, 40)
        traffic.note(peers[1], 300, True)
        last = traffic.row(1230, peers, 41, last=True)
        a, b = intervals(['unrelated', first, last, last])
        self.assertEqual(a['total']['in_bytes_per_s'], 3)
        self.assertEqual(b['slots']['1']['out_bytes_per_step'], 10)
        self.assertEqual(b['total']['out_bytes_per_s'], 300)
        self.assertEqual(b['total']['in_packets'], 0)
        self.assertNotIn('localhost', str(a))

    def test_port_change_preserves_totals_without_negative_slot_rates(self):
        traffic = Traffic(0)
        peers = {1: ('localhost', 100)}
        traffic.note(peers[1], 100, True)
        a = traffic.row(1200, peers, 40)
        peers[1] = ('localhost', 101)
        traffic.note(peers[1], 41, True)
        b = traffic.row(1200, peers, 40, last=True)
        _, end = intervals([a, b])
        self.assertTrue(end['attribution_uncertain'])
        self.assertIsNone(end['slots'])
        self.assertEqual(end['total']['out_bytes'], 41)
        self.assertIsNone(end['total']['out_bytes_per_step'])
        self.assertIsNone(end['total']['out_bytes_per_s'])
        with self.assertRaises(ValueError):
            list(intervals([b, a]))

    def test_port_change_can_hide_behind_a_larger_new_counter(self):
        traffic = Traffic(0)
        peers = {1: ('localhost', 100)}
        traffic.note(peers[1], 100, True)
        a = traffic.row(1200, peers, 40)
        peers[1] = ('localhost', 101)
        traffic.note(peers[1], 200, True)
        b = traffic.row(2400, peers, 80)
        traffic.note(peers[1], 25, True)
        c = traffic.row(3600, peers, 120)
        _, changed, stable = intervals([a, b, c])
        self.assertEqual(changed['total']['out_bytes'], 200)
        self.assertTrue(changed['attribution_uncertain'])
        self.assertIsNone(changed['slots'])
        self.assertFalse(stable['attribution_uncertain'])
        self.assertEqual(stable['slots']['1']['out_bytes'], 25)

    def test_unassigned_heartbeat_does_not_remove_slot_estimates(self):
        traffic = Traffic(0)
        peers = {1: ('localhost', 100)}
        for size in (400, 200):
            traffic.note(peers[1], size, True)
        traffic.note(('localhost', 101), 46, False)
        a = traffic.row(1200, peers, 40)
        traffic.note(peers[1], 500, True)
        traffic.note(('localhost', 101), 46, False)
        b = traffic.row(2400, peers, 80)
        first, next_interval = intervals([a, b])
        self.assertEqual(first['slots']['1']['out_bytes'], 600)
        self.assertEqual(next_interval['slots']['1']['out_bytes'], 500)
        self.assertEqual(next_interval['slots']['-']['in_bytes'], 46)
