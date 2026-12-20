"""The installed version on the launcher's progress window (owner 19 Dec): small text beside the name, read from the value
the installer writes for its install folder (tools/make_playtest_msi.py KIT_VERSION_KEY). Synthetic: no install, no
registry write, no X4."""
import sys
import tempfile
import unittest
import unittest.mock
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / 'src'))
from lockstep.launcher import progresswin  # noqa: E402


class KitVersionTest(unittest.TestCase):
    def setUp(self):
        self.kit = Path(tempfile.mkdtemp()) / 'X4 Online'
        self.script = self.kit / 'repo' / 'src' / 'lockstep' / 'launcher' / 'progresswin.py'

    def test_the_installers_value_for_this_kit(self):
        values = [(str(self.kit) + '\\', '0.27.2.2')]   # [INSTALLDIR] ends with a backslash
        self.assertEqual(progresswin.kit_version(self.script, values), '0.27.2.2')
        self.assertEqual(progresswin.kit_version(self.script, [(str(self.kit), ' 0.27.3 ')]), '0.27.3')

    def test_none_without_one(self):
        other = str(self.kit.parent / 'X4 Multiplayer Playtest') + '\\'
        self.assertIsNone(progresswin.kit_version(self.script, []))
        self.assertIsNone(progresswin.kit_version(self.script, [(other, '0.27.2.2')]))   # another kit's
        self.assertIsNone(progresswin.kit_version(self.script, [(str(self.kit) + '\\', 'not a version')]))
        self.assertIsNone(progresswin.kit_version(self.script, [(str(self.kit) + '\\', '')]))
        # a dev tree (src/lockstep/launcher not under a kit's repo folder): nothing, whatever the registry holds
        dev = ROOT / 'src' / 'lockstep' / 'launcher' / 'progresswin.py'
        self.assertIsNone(progresswin.kit_version(dev, [(str(ROOT.parent) + '\\', '0.27.2.2')]))
        self.assertIsNone(progresswin.kit_version(dev))
        # no key (an older installer, or not Windows): nothing
        with unittest.mock.patch.object(progresswin, 'registry_values', side_effect=OSError(2, 'not found')):
            self.assertIsNone(progresswin.kit_version(self.script))
        with unittest.mock.patch.object(progresswin, 'registry_values', side_effect=ImportError('winreg')):
            self.assertIsNone(progresswin.kit_version(self.script))

    def test_the_key_is_the_installers(self):
        sys.path.insert(0, str(ROOT / 'tools'))
        try:
            import make_playtest_msi
        finally:
            sys.path.remove(str(ROOT / 'tools'))
        self.assertEqual(progresswin.VERSION_KEY, make_playtest_msi.KIT_VERSION_KEY)


class WindowDrawsTheVersionTest(unittest.TestCase):
    SNAP = {'state': 'active', 'kind': 'join', 'title': 'Joining the game', 'sub': 'Host: Silver',
            'step_label': 'Loading the game', 'detail': '', 'fraction': 0.4, 'started': 0, 'elapsed_s': 12}

    def test_both_sizes_draw_it_without_a_new_line(self):
        if not hasattr(progresswin, 'Surface') or sys.platform != 'win32':
            self.skipTest('the window draws with GDI (Windows)')
        for compact in (False, True):
            plain = progresswin.render(dict(self.SNAP), 1.0, compact)
            shown = progresswin.render(dict(self.SNAP, version='0.27.2.2'), 1.0, compact)
            self.assertEqual(shown[:2], plain[:2], compact)   # the same size: no line of its own
            self.assertNotEqual(shown[2], plain[2], compact)   # but drawn
            # a failure's window and a long title keep it too
            failed = dict(self.SNAP, state='failed', failure={'title': 'This did not work.', 'lines': ['x']})
            self.assertEqual(progresswin.render(dict(failed, version='0.27.2.2'), 1.0, compact)[:2],
                             progresswin.render(failed, 1.0, compact)[:2])

    def test_a_dev_tree_draws_none(self):
        self.assertIsNone(progresswin.kit_version())   # this checkout is no installed kit


if __name__ == '__main__':
    unittest.main()
