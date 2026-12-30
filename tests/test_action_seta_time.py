"""An agreed tick rate is an input to the SETA check, not inferred from the game's elapsed time."""
from pathlib import Path
import sys
import tempfile
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parents[1]/'tools/dev'))
import action_seta_time as clock  # noqa: E402

ARMED = 'NATIVE_GATE TICK_RATE_ARMED hz=30 pace=true'
CHANGE = 'NATIVE_GATE TICK_RATE tick=185 hz=30->20 dynamic=1'
START = 'NATIVE_GATE RELAY TICK_DYNAMIC min=20 max=120 start=30'
RELAY = 'NATIVE_GATE RATE epoch=1 from=185 hz=30->20 why=down'


class SetATime(unittest.TestCase):
    def test_change_step_belongs_to_the_new_rate(self):
        rates = clock.timeline([ARMED, ARMED, CHANGE, 'NATIVE_GATE TICK_RATE tick=189 hz=20->60'], 200)
        self.assertAlmostEqual(clock.seconds(rates, 180, 190), 4/30 + 4/20 + 2/60)
        self.assertAlmostEqual(clock.seconds(rates, 184, 185), 1/20)
        self.assertAlmostEqual(clock.seconds(rates, 185, 189), 3/20 + 1/60)
        self.assertEqual(clock.seconds(rates, 185, 185), 0)

    def test_invalid_rates_missing_start_and_ambiguous_switches(self):
        for log in ([CHANGE], [ARMED, CHANGE, CHANGE], [ARMED, CHANGE.replace('30->', '45->')],
                    [ARMED, CHANGE.replace('20 ', '0 ')], [ARMED, CHANGE.replace('185', 'later')],
                    [ARMED, ARMED.replace('30', '60')], [ARMED, CHANGE, ARMED]):
            with self.subTest(log=log), self.assertRaises(ValueError):
                clock.timeline(log, 1000)

    def test_announcement_is_independent_of_both_clients(self):
        clients = {k: {'seta_rates': [ARMED, CHANGE]} for k in (1, 2)}
        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp)/'relay.log'
            path.write_text(START+'\n'+RELAY, encoding='utf-8')
            self.assertEqual(clock.schedule(clients, (1, 2), tmp, 184), [(0, 30)])
            self.assertEqual(clock.schedule(clients, (1, 2), tmp, 185), [(0, 30), (185, 20)])
            for text in (START, RELAY, START+'\n'+RELAY.replace('185', '184')):
                path.write_text(text, encoding='utf-8')
                with self.assertRaises(ValueError):
                    clock.schedule(clients, (1, 2), tmp, 190)
