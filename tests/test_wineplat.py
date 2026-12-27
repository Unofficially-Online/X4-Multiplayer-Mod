"""src/lockstep/launcher/wineplat.py: the launcher under Wine (a Mac's CrossOver bottle, docs/MAC-CROSSOVER.md).

There is no Wine here: these run on Windows (X4ONLINE_PLATFORM=wine forces the Wine versions in) and compare the
Windows API answers with PowerShell's. Whether Wine gives the same answers is checked on a Mac by `wineplat selftest`
(the install script runs it in the bottle). Off Windows only the parts without the Windows API run."""
import inspect
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import textwrap
import time
import unittest
from unittest import mock

ROOT = Path(__file__).resolve().parents[1]
PYTHON = getattr(sys, '_base_executable', sys.executable)   # in a virtual folder sys.executable only starts this one
sys.path.insert(0, str(ROOT / 'src'))
from lockstep.launcher import game, wineplat  # noqa: E402

WINDOWS = sys.platform == 'win32'


def run_python(code, *args, env=None):
    environ = dict(os.environ, PYTHONPATH=str(ROOT / 'src'), **(env or {}))
    return subprocess.run([sys.executable, '-c', textwrap.dedent(code), *args], capture_output=True, text=True,
                          env=environ, cwd=str(ROOT), timeout=300)


class Replaced(unittest.TestCase):
    def test_every_replaced_function_exists_with_its_parameters(self):
        """A rename on the Windows side must fail here, not silently on a Mac."""
        import importlib
        for (module_name, name), params in wineplat.REPLACED.items():
            module = importlib.import_module('lockstep.launcher.' + module_name)
            function = getattr(module, name)
            original = inspect.unwrap(function)
            have = tuple(inspect.signature(original).parameters)
            self.assertEqual(have, params, f'{module_name}.{name}')
            if name != 'is_link_or_reparse':   # the guard wraps the original and takes its one parameter
                self.assertEqual(tuple(inspect.signature(getattr(wineplat, name)).parameters), params, name)

    def test_platform_choice(self):
        self.assertFalse(wineplat.wanted({'X4ONLINE_PLATFORM': 'windows'}))
        if WINDOWS:
            self.assertTrue(wineplat.wanted({'X4ONLINE_PLATFORM': 'wine'}))
            self.assertIsNone(wineplat.wine_version(), 'this test PC is no Wine')
            self.assertFalse(wineplat.wanted({}))
        else:
            self.assertFalse(wineplat.wanted({'X4ONLINE_PLATFORM': 'wine'}))

    def test_wine_detected_by_ntdll(self):
        class Get:
            restype = argtypes = None

            def __call__(self):
                return b'11.0'
        class Ntdll:
            wine_get_version = Get()
        with mock.patch.object(wineplat.sys, 'platform', 'win32'):
            self.assertEqual(wineplat.wine_version(Ntdll()), '11.0')
            self.assertIsNone(wineplat.wine_version(object()))


class Answers(unittest.TestCase):
    """The replacements read the same rows the Windows versions read from PowerShell."""

    def rows(self, *rows):
        return mock.patch.object(wineplat, 'processes', lambda names=None, snapshot=None: [
            row for row in rows if names is None or row[1].lower() in names])

    def test_profiles_clients_and_lists(self):
        rows = [(11, 'X4.exe', r'C:\x4ls-lanes\c1\X4.exe', r'"C:\x4ls-lanes\c1\X4.exe" -personalfolderid 45850 -skipintro'),
                (12, 'X4.exe', r'C:\Steam\X4.exe', r'"C:\Steam\X4.exe"'),
                (13, 'X4.exe', r'C:\x\X4.exe', r'"C:\x\X4.exe" -personalfolderid 12345'),
                (14, 'pythonw.exe', r'C:\kit\python\pythonw.exe', r'"C:\kit\python\pythonw.exe" "C:\kit\helper.pyw"'),
                (15, 'python.exe', r'C:\kit\python\python.exe', r'"C:\kit\python\python.exe" "C:\kit\helper.pyw" --play'),
                (16, 'python.exe', r'C:\kit\python\python.exe', r'"C:\kit\python\python.exe" "C:\other\helper.pyw"')]
        with self.rows(*rows):
            self.assertEqual(wineplat.running_profiles(), {45850: 11, 12345: 13})
            self.assertEqual(wineplat.other_clients(), [(11, True), (12, False), (13, False)])
            self.assertEqual(wineplat.x4_executables(), [(11, rows[0][2]), (12, rows[1][2]), (13, rows[2][2])])
            self.assertEqual(wineplat.x4_list()[0], (11, rows[0][2], rows[0][3]))
            self.assertEqual(wineplat.running_commands()[1], rows[1][2] + ' ' + rows[1][3])
            self.assertEqual(wineplat.x4_command_lines()[13], rows[2][3])
            if WINDOWS:
                self.assertEqual(wineplat.helper_pids(r'C:\kit'), [14, 15])   # 16: another kit's helper
        with mock.patch.object(wineplat, '_snapshot', lambda: [(1, 'Steam.exe'), (2, 'X4.exe')]):
            self.assertEqual(wineplat.steam_pids(), [1])
            self.assertTrue(wineplat.steam_running())
            self.assertTrue(wineplat.x4_running())
        with mock.patch.object(wineplat, '_snapshot', lambda: [(1, 'explorer.exe')]):
            self.assertFalse(wineplat.steam_running())
            self.assertFalse(wineplat.x4_running())
        self.assertTrue(wineplat.steam_running('"steam.exe","4","Console"'))
        self.assertIsNone(wineplat.firewall_rule())


@unittest.skipUnless(WINDOWS, 'the Windows API')
class ProcessList(unittest.TestCase):
    def test_own_process_and_a_child_as_powershell_sees_them(self):
        marker = f'wineplat-marker-{os.getpid()}'
        child = subprocess.Popen([sys.executable, '-c', 'import time; time.sleep(60)', marker, 'two words'],
                                 creationflags=0x08000000)
        try:
            time.sleep(0.5)
            rows = {pid: (name, path, command) for pid, name, path, command in wineplat.processes()}
            own = rows[os.getpid()]
            self.assertEqual(os.path.normcase(own[1]), os.path.normcase(PYTHON))
            name, path, command = rows[child.pid]
            self.assertIn(marker, command)
            self.assertIn('"two words"', command)
            only = wineplat.processes({name.lower()})
            self.assertTrue(only and all(row[1].lower() == name.lower() for row in only))
            query = (f"Get-CimInstance Win32_Process -Filter \"ProcessId={child.pid}\" | ForEach-Object "
                     "{ $_.ExecutablePath + '|' + $_.CommandLine }")
            try:
                out = subprocess.run(['powershell', '-NoProfile', '-NonInteractive', '-Command', query],
                                     capture_output=True, text=True, timeout=120).stdout.strip()
            except (OSError, subprocess.SubprocessError):
                self.skipTest('no PowerShell to compare with')
            self.assertEqual(out, f'{path}|{command}')
        finally:
            child.kill()
            child.wait()

    def test_a_program_started_through_a_junction_keeps_that_path(self):
        """As WMI tells it: a game view is looked for by the path it was started from (game.view_holders)."""
        with tempfile.TemporaryDirectory() as folder:
            folder = Path(os.path.realpath(folder))
            (folder / 'real').mkdir()
            (folder / 'real' / 'X4.exe').write_bytes(b'')
            subprocess.run(['cmd', '/c', 'mklink', '/J', str(folder / 'link'), str(folder / 'real')], check=True, capture_output=True)
            real, link = str(folder / 'real' / 'X4.exe'), str(folder / 'link' / 'X4.exe')
            try:
                self.assertEqual(wineplat.as_started(real, f'"{link}" -skipintro'), link)
                self.assertEqual(wineplat.as_started(real, f'"{real}" -skipintro'), real)
                self.assertEqual(wineplat.as_started(real, r'"C:\elsewhere\X4.exe" -skipintro'), real)   # not that program
                self.assertEqual(wineplat.as_started(real, 'X4.exe'), real)
                self.assertEqual(wineplat.as_started('', ''), '')
            finally:
                os.rmdir(folder / 'link')

    def test_peb_reading_gives_the_same_command_line(self):
        """The fallback for a Wine without ProcessCommandLineInformation reads the PEB: the same text."""
        k32, nt = wineplat._api()
        handle = k32.OpenProcess(wineplat.PROCESS_QUERY_INFORMATION | wineplat.PROCESS_VM_READ, False, os.getpid())
        try:
            self.assertEqual(wineplat._command_line_peb(k32, nt, handle), wineplat._command_line_info(nt, handle))
        finally:
            k32.CloseHandle(handle)
        with mock.patch.object(wineplat, '_command_line_info', lambda nt, handle: None):
            own = next(row for row in wineplat.processes() if row[0] == os.getpid())
            self.assertTrue(own[3])

    def test_install_swaps_functions_and_defaults_only_when_asked(self):
        code = '''
            import sys
            from lockstep.launcher import game, session, steamplay, steamlib, netplay, wineplat
            on = game.x4_executables is wineplat.x4_executables
            helper = wineplat.x4_running in steamplay.Helper.__init__.__defaults__
            net = wineplat.x4_running in steamplay.NetHelper.__init__.__defaults__
            print(on, helper, net, session.other_clients is wineplat.other_clients,
                  getattr(game.is_link_or_reparse, 'wineplat', False), netplay.firewall_rule() is None)
        '''
        self.assertEqual(run_python(code, env={'X4ONLINE_PLATFORM': 'wine'}).stdout.split(), ['True'] * 6)
        done = run_python(code, env={'X4ONLINE_PLATFORM': ''})
        self.assertEqual(done.stdout.split(), ['False', 'False', 'False', 'False', 'False', 'False'], done.stderr)

    def test_selftest_passes_on_windows(self):
        code = 'from lockstep.launcher import wineplat; raise SystemExit(wineplat.main())'
        with tempfile.TemporaryDirectory() as folder:
            done = run_python(code, 'selftest', '--dir', folder, env={'X4ONLINE_PLATFORM': 'wine'})
            self.assertEqual(done.returncode, 0, done.stdout + done.stderr)
            self.assertEqual(os.listdir(folder), [])
        lines = done.stdout.splitlines()
        for name in ('platform', 'view', 'link', 'remove', 'target', 'processes'):
            self.assertTrue(any(line.startswith(f'OK {name}:') for line in lines), done.stdout)


@unittest.skipUnless(WINDOWS, 'real junctions')
class RemovalGuard(unittest.TestCase):
    """A Wine that reports a linked folder as a plain one: the guard still never enters it."""

    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        root = Path(self.tmp.name)
        self.game = root / 'game'
        (self.game / 'extensions/ego_dlc_split').mkdir(parents=True)
        (self.game / 'extensions/ego_dlc_split/content.xml').write_text('<content id="ego_dlc_split"/>')
        (self.game / 'aiscripts').mkdir()
        (self.game / 'aiscripts/keep.xml').write_text('k')
        (self.game / 'X4.exe').write_text('exe')
        self.view = root / 'lanes' / 'c1'
        game.create_view(self.game, self.view)

    def tearDown(self):
        self.tmp.cleanup()

    def test_blind_attributes_still_never_enter_the_game(self):
        blind = wineplat.guarded_is_link(lambda path: False, game.MARKER)
        self.assertTrue(blind(self.view / 'aiscripts'))
        self.assertTrue(blind(self.view / 'extensions' / 'ego_dlc_split'))
        self.assertFalse(blind(self.view / 'extensions'))          # the view's own folder
        self.assertFalse(blind(self.view / 'X4.exe'))              # a hard link is a file: unlinked as one anyway
        self.assertFalse(blind(self.view))
        with mock.patch.object(game, 'is_link_or_reparse', blind):
            game.remove_view(self.view)
        self.assertFalse(self.view.exists())
        self.assertEqual((self.game / 'aiscripts/keep.xml').read_text(), 'k')
        self.assertTrue((self.game / 'extensions/ego_dlc_split/content.xml').is_file())

    def test_without_the_guard_blind_attributes_would_delete_the_game(self):
        """Why the guard exists: the same blind attributes without it enter the junction."""
        with mock.patch.object(game, 'is_link_or_reparse', lambda path: False):
            try:   # it deletes keep.xml through the junction
                game.remove_view(self.view)
            except OSError:
                pass
        self.assertFalse((self.game / 'aiscripts/keep.xml').exists())


if __name__ == '__main__':
    unittest.main()
