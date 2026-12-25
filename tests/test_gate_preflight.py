from pathlib import Path
import sys
import tempfile
import unittest
from unittest import mock

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / 'tools/dev'))
import gate_preflight  # noqa: E402


def overlay(path, extra=''):
    (path / 'ui').mkdir(parents=True)
    (path / 'ui/native_gate_probe.lua').write_bytes((ROOT / 'tools/dev/native_gate_probe.lua').read_bytes())
    (path / 'ui.xml.files').write_text('ui/native_gate_probe.lua\n')
    (path / 'ui/config.lua.append').write_text(
        'X4LAN_CONFIG.native_gate_test = true\nX4LAN_CONFIG.native_gate_hash = "clock"\n'
        'X4LAN_CONFIG.test_profile = "45841"\nX4LAN_CONFIG.port = @X4LANE_PORT@\nX4LAN_CONFIG.token = "@X4LANE_TOKEN@"\n'
        'X4LAN_CONFIG.slot = "@X4LANE_SLOT@"\nX4LAN_CONFIG.native_gate_snapshot_sha = "' + 'a' * 64 + '"\n'
        'X4LAN_CONFIG.native_gate_defaults = false\n' + extra)   # the bare gate, as soak overlays are (no default stack)
    return path


class Preflight(unittest.TestCase):
    def test_clock_overlay_arms_and_requests_the_load(self):
        with tempfile.TemporaryDirectory() as tmp:
            self.assertEqual(self.said(overlay(Path(tmp) / 'o')), (0, 'load requested=True'))

    def said(self, folder):
        """(the exit code, what the last line ends with)."""
        with mock.patch('builtins.print') as out:
            code = gate_preflight.main([str(folder)])
        return code, out.call_args[0][0].split(', ')[-1]

    def test_a_probe_that_never_steps_is_no_pass(self):
        # 23 Dec: the probe began to ask gate.step_driver(-1), the fake gate said 1 and nothing was checked, green
        with tempfile.TemporaryDirectory() as tmp, \
                mock.patch.object(gate_preflight, 'FAKES', gate_preflight.FAKES.replace('step_driver=function() return 0 end,', '')):
            self.assertEqual(self.said(overlay(Path(tmp) / 'o'))[0], 1)

    def test_pilot_and_viewpoint_limits(self):
        # The soak profile uses two scripted ships and four stand-ins. Exercise
        # each limit separately so a failure in one cannot mask the other.
        for pilots, views, refusal in ((2, 4, ''), (8, 8, ''), (9, 4, 'pilot inputs refused'),
                                       (2, 9, 'viewpoint standins refused'), (2, 1, 'viewpoint standins refused')):
            with self.subTest(pilots=pilots, views=views), tempfile.TemporaryDirectory() as tmp:
                slots = ','.join(f"'{k+1:016x}'" for k in range(pilots))
                config = (
                    "X4LAN_CONFIG.native_gate_view_points = 'players'\n"
                    "X4LAN_CONFIG.native_gate_mass_traffic = true\n"
                    "X4LAN_CONFIG.native_gate_mass_traffic_camera = 'view'\n"
                    "X4LAN_CONFIG.native_gate_viewpoint_policy = 'sector'\n"
                    f"X4LAN_CONFIG.native_gate_viewpoint_standins = {views}\n"
                    "X4LAN_CONFIG.native_gate_serial_pathing = true\n"
                    "X4LAN_CONFIG.native_gate_world_identities = true\n"
                    "X4LAN_CONFIG.native_gate_pilot_inputs = true\n"
                    "X4LAN_CONFIG.native_gate_pilot_source = 'script'\n"
                    f"X4LAN_CONFIG.native_gate_pilot_slots = {{{slots}}}\n")
                with mock.patch('builtins.print') as out:
                    code = gate_preflight.main([str(overlay(Path(tmp) / 'o', config))])
                self.assertEqual(code, 1 if refusal else 0)
                self.assertTrue(out.call_args.args[-1].endswith(refusal or 'load requested=True'), out.call_args)

    def test_conflicting_keys_are_refused_before_a_launch(self):
        # script_rng 'key' replaces ai_rng: the probe refuses both together.
        with tempfile.TemporaryDirectory() as tmp:
            keys = ('X4LAN_CONFIG.native_gate_world_identities = true\n'
                    'X4LAN_CONFIG.native_gate_interrupt_diag = true\nX4LAN_CONFIG.native_gate_nested_actions = true\n'
                    "X4LAN_CONFIG.native_gate_script_rng = 'key'\n")
            self.assertEqual(self.said(overlay(Path(tmp) / 'one', keys))[0], 0)       # alone it is taken
            bad = overlay(Path(tmp) / 'both', keys + 'X4LAN_CONFIG.native_gate_ai_rng = true\n')
            self.assertEqual(gate_preflight.main([str(bad)]), 1)


if __name__ == '__main__':
    unittest.main()
