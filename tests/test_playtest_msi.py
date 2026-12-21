"""tools/make_playtest_msi.py and the kit's bundled Python: a small fake kit becomes an installer whose tables are read
back. Nothing is installed here; a real install was run by hand (docs/PLAYTEST.md)."""
import importlib.util
import json
import os
import shutil
import subprocess
import sys
import tempfile
import unittest
import warnings
import zipfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]


def load(name):
    spec = importlib.util.spec_from_file_location(name, ROOT / 'tools' / (name + '.py'))
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


kit, msi = load('make_playtest_kit'), load('make_playtest_msi')
release_tools = load('make_release_kit')
BUILT = '2026-11-23T12:34:56Z'
RUN_KEY = 'Software\\Microsoft\\Windows\\CurrentVersion\\Run'
try:
    with warnings.catch_warnings():
        warnings.simplefilter('ignore', DeprecationWarning)
        import msilib
except ImportError:   # Python 3.13 or not Windows
    msilib = None


def fake_kit(folder):
    (folder / 'repo' / 'tools').mkdir(parents=True)
    (folder / 'repo' / 'tools' / 'x4ls.py').write_text('print(1)\n')
    (folder / 'repo' / '.local' / 'runs').mkdir(parents=True)
    (folder / 'repo' / '.local' / 'runs' / 'old.log').write_text('a run made on the build PC')
    (folder / 'overlay' / 'native').mkdir(parents=True)
    (folder / 'overlay' / 'native' / 'x4lan_gate_64.dll').write_bytes(b'MZ fake gate')
    (folder / 'PLAY.cmd').write_text('@echo off\n')
    (folder / 'server.json').write_text('{}')
    (folder / 'kit-manifest.json').write_text(json.dumps({'commit': 'c0ffee' * 6 + 'abcd'}))


def fake_release_kit(folder, python=True):
    """A release kit by make_release_kit.build, with a small stand-in for the repository export and the menu."""
    folder.parent.mkdir(parents=True, exist_ok=True)
    gate = folder.parent / 'gate.dll'
    gate.write_bytes(b'MZ fake gate')
    embed = folder.parent / 'embed.zip'
    with zipfile.ZipFile(embed, 'w') as archive:
        for name in ('python.exe', 'pythonw.exe', 'python312.zip'):
            archive.writestr(name, b'MZ')
        archive.writestr('python312._pth', 'python312.zip\n.\n')

    def export(out, root=None):
        (out / 'tools').mkdir(parents=True)
        (out / 'tools' / 'x4ls.py').write_text('print(1)\n')
        return 'c0ffee' * 6 + 'abcd'

    def menu(kit_folder):
        (kit_folder / 'steam-menu').mkdir()
        (kit_folder / 'steam-menu' / 'content.xml').write_text('<content id="x4mp_playtest_menu" />\n')

    saved_export = release_tools.playtest_kit.export_repo
    saved_menu = release_tools.write_steam_menu
    release_tools.playtest_kit.export_repo = export
    release_tools.write_steam_menu = menu
    try:
        return release_tools.build(gate, folder, master='https://master.example.org/x4mp', python_embed=embed if python else None,
                                   built=BUILT)
    finally:
        release_tools.playtest_kit.export_repo = saved_export
        release_tools.write_steam_menu = saved_menu


def msi_condition_holds(condition, properties):
    """A sequence condition of the plain kind this tool writes (NOT, AND, OR, =, >, <, property names, "strings",
    integers) evaluated as Windows Installer does for these properties; an unset property is empty (false)."""
    import re
    expression = re.sub(r'\bNOT\b', ' not ', re.sub(r'\bAND\b', ' and ', re.sub(r'\bOR\b', ' or ', condition)))
    expression = re.sub(r'(?<![<>!=])=(?!=)', '==', expression)

    class Unset(dict):
        def __missing__(self, name):
            return ''
    return bool(eval(expression, {'__builtins__': {}}, Unset(properties)))   # noqa: S307 - the test's own table text


def numbers_of(db):
    view = db.OpenView('SELECT `Action`, `Sequence` FROM `InstallExecuteSequence`')
    view.Execute(None)
    out = {}
    while True:
        record = view.Fetch()
        if record is None:
            break
        out[record.GetString(1)] = record.GetInteger(2)
    view.Close()
    return out


class KeepSessions(unittest.TestCase):
    def test_the_upgrades_python_sets_the_host_sessions_aside(self):
        """KeepSessions' own code, run as the installer runs it (the property filled in) on a folder of sessions."""
        with tempfile.TemporaryDirectory() as tmp:
            install = Path(tmp) / 'X4 Online'
            for name in ('host-a-2p-coop-0123abcd-n', 'host-b-3p-coop-0123abcd-n.kept', 'joined-0123456789abcdef-0123456789ab'):
                (install / 'sessions' / name / 'overlay').mkdir(parents=True)
            (install / 'sessions' / 'host-file').write_text('not a folder')
            code = msi.KEEP_SESSIONS_CODE.replace('[INSTALLDIR]', str(install) + os.sep)   # INSTALLDIR ends with the separator
            subprocess.run([sys.executable, '-c', code], check=True)
            self.assertEqual(sorted(p.name for p in (install / 'sessions').iterdir()),
                             ['host-a-2p-coop-0123abcd-n.kept', 'host-b-3p-coop-0123abcd-n.kept', 'host-file',
                              'joined-0123456789abcdef-0123456789ab'])
            subprocess.run([sys.executable, '-c', msi.KEEP_SESSIONS_CODE.replace('[INSTALLDIR]', str(Path(tmp) / 'none') + os.sep)],
                           check=True)   # no install there: nothing happens


class BundledPython(unittest.TestCase):
    def test_the_embeddable_package_is_told_where_the_launcher_is(self):
        with tempfile.TemporaryDirectory() as tmp:
            tmp = Path(tmp)
            with zipfile.ZipFile(tmp / 'embed.zip', 'w') as z:
                z.writestr('python.exe', b'MZ')
                z.writestr('python312.zip', b'PK')
                z.writestr('python312._pth', 'python312.zip\n.\n')
            kit.add_python(tmp / 'embed.zip', tmp / 'kit' / 'python')
            lines = (tmp / 'kit' / 'python' / 'python312._pth').read_text().split()
            self.assertEqual(lines, ['python312.zip', '.', '..\\repo\\src', '..\\repo\\tools', '..\\repo\\tools\\dev'])
            with zipfile.ZipFile(tmp / 'other.zip', 'w') as z:
                z.writestr('readme.txt', 'not a Python')
            with self.assertRaises(SystemExit):
                kit.add_python(tmp / 'other.zip', tmp / 'kit2' / 'python')

    def test_every_command_file_prefers_the_kits_python(self):
        for server in (False, True):
            for name, text in kit.cmd_files(2, 47000, [], 'save_009.xml.gz', server).items():
                self.assertIn('if exist "%~dp0python\\python.exe" set PY="%~dp0python\\python.exe"', text, name)
                self.assertNotIn('\r\npython repo', text, name)
                self.assertIn('%PY% repo\\tools\\', text, name)


@unittest.skipUnless(msilib and sys.platform == 'win32', 'needs msilib (Windows, Python 3.12 or older)')
class Installer(unittest.TestCase):
    def rows(self, db, query):
        view = db.OpenView(query)
        view.Execute(None)
        out = []
        while True:
            try:
                record = view.Fetch()
            except msilib.MSIError:
                break
            if record is None:
                break
            out.append(tuple(record.GetString(i) for i in range(1, record.GetFieldCount() + 1)))
        view.Close()
        return out

    def test_the_kit_becomes_a_per_user_installer(self):
        with tempfile.TemporaryDirectory() as tmp:
            tmp = Path(tmp)
            fake_kit(tmp / 'kit')
            made = msi.build(tmp / 'kit', tmp / 'out' / 'kit.msi')
            self.assertEqual(made['files'], 5)                    # the run folder of the build PC is not installed
            db = msilib.OpenDatabase(made['msi'], msilib.MSIDBOPEN_READONLY)
            properties = dict(self.rows(db, 'SELECT `Property`, `Value` FROM `Property`'))
            self.assertEqual((properties['ALLUSERS'], properties['MSIINSTALLPERUSER'], properties['LIMITUI']), ('2', '1', '1'))
            self.assertEqual((properties['ProductName'], properties['UpgradeCode']), (msi.NAME, msi.UPGRADE_CODE))
            self.assertEqual(properties['ProductCode'], made['product'])
            names = sorted(name.split('|')[-1] for (name,) in self.rows(db, 'SELECT `FileName` FROM `File`'))
            self.assertEqual(names, ['PLAY.cmd', 'kit-manifest.json', 'server.json', 'x4lan_gate_64.dll', 'x4ls.py'])
            directories = {row[0]: row[1:] for row in self.rows(db, 'SELECT `Directory`, `Directory_Parent`, `DefaultDir` FROM `Directory`')}
            self.assertEqual(directories['INSTALLDIR'], ('LocalAppDataFolder', 'X4MPPLAY|' + msi.NAME))
            shortcuts = self.rows(db, 'SELECT `Directory_`, `Target`, `WkDir` FROM `Shortcut`')
            self.assertEqual(sorted(shortcuts), [('DesktopFolder', '[INSTALLDIR]PLAY.cmd', 'INSTALLDIR'),
                                                 ('ProgramMenuFolder', '[INSTALLDIR]PLAY.cmd', 'INSTALLDIR'),
                                                 ('ProgramMenuFolder', '[SystemFolder]msiexec.exe', '')])   # Remove ...
            actions = [row[0] for row in self.rows(db, 'SELECT `Action` FROM `InstallUISequence`')]
            self.assertNotIn('ExitDialog', actions)               # no dialog is named that the installer does not have
            self.assertEqual(self.rows(db, 'SELECT `UpgradeCode`, `ActionProperty` FROM `Upgrade`'), [(msi.UPGRADE_CODE, 'OLDPRODUCTS')])
            del db
            other = msi.build(tmp / 'kit', tmp / 'out' / 'kit2.msi')
            self.assertNotEqual(other['product'], made['product'])   # every installer is its own product; the upgrade code joins them

    def test_a_kit_with_a_helper_is_installed_for_play_in_steam(self):
        with tempfile.TemporaryDirectory() as tmp:
            tmp = Path(tmp)
            fake_kit(tmp / 'kit')
            (tmp / 'kit' / 'helper.pyw').write_text('print(1)\n')
            (tmp / 'kit' / 'python').mkdir()
            (tmp / 'kit' / 'python' / 'pythonw.exe').write_bytes(b'MZ')
            made = msi.build(tmp / 'kit', tmp / 'kit.msi')
            self.assertTrue(made['helper'])
            db = msilib.OpenDatabase(made['msi'], msilib.MSIDBOPEN_READONLY)
            run = '"[INSTALLDIR]python\\pythonw.exe" "[INSTALLDIR]helper.pyw"'
            self.assertEqual(self.rows(db, 'SELECT `Root`, `Key`, `Name`, `Value` FROM `Registry`'),
                             [('1', 'Software\\Microsoft\\Windows\\CurrentVersion\\Run', 'X4MultiplayerPlaytest', run + ' --quiet'),
                              ('1', 'Software\\X4 Online\\Kits', '[INSTALLDIR]', '[ProductVersion]')])
            perf_target = (run + ' --install-perf --version [ProductVersion] --upgrade "[OLDPRODUCTS]" '
                           f'--files {made["files"]} --t-start "[PERF_START]" --t-stop "[PERF_STOP]" '
                           '--t-keep "[PERF_KEEP]" --t-files "[PERF_FILES]"')
            self.assertEqual(sorted(self.rows(db, "SELECT `Action`, `Type`, `Source`, `Target` FROM `CustomAction` WHERE `Action` <> 'StopRunning' AND `Action` <> 'ConfirmUninstall'")),
                             [('PerfAfterFiles', '51', 'PERF_FILES', '[Time]'),
                              ('PerfAfterStop', '51', 'PERF_STOP', '[Time]'),
                              ('PerfStart', '51', 'PERF_START', '[Time]'),
                              ('RecordInstallPerf', '98', 'INSTALLDIR', perf_target),
                              ('StartHelper', '226', 'INSTALLDIR', '"[WindowsFolder]explorer.exe" "[ProgramMenuFolder]' + msi.NAME + '.lnk"'),
                              ('StopHelper', '98', 'INSTALLDIR', run + ' --remove')])
            self.assertEqual(self.rows(db, "SELECT `Type`, `Source` FROM `CustomAction` WHERE `Action` = 'ConfirmUninstall'"),
                             [('34', 'LocalAppDataFolder')])
            # the stop before Windows looks for files in use (its long command line: test_the_stop_before_validation)
            self.assertEqual(self.rows(db, "SELECT `Type`, `Source` FROM `CustomAction` WHERE `Action` = 'StopRunning'"),
                             [('98', 'LocalAppDataFolder')])
            order = {row[0]: (row[1], int(row[2])) for row in
                     self.rows(db, 'SELECT `Action`, `Condition`, `Sequence` FROM `InstallExecuteSequence`')}
            self.assertEqual(order['StopHelper'], ('REMOVE="ALL"', 1600))
            self.assertEqual(order['StartHelper'], ('NOT REMOVE', 6650))
            self.assertEqual(order['StopRunning'][0], 'KITPYTHON')        # install, upgrade and uninstall: when a kit Python is there
            self.assertLess(order['AppSearch'][1], order['StopRunning'][1])
            self.assertLess(order['StopRunning'][1], order['InstallValidate'][1])
            self.assert_no_script_host(db)
            # an older kit is removed inside the new install's transaction: a failed install puts it back
            self.assertLess(order['InstallInitialize'][1], order['RemoveExistingProducts'][1])
            self.assertLess(order['RemoveExistingProducts'][1], order['RemoveFiles'][1])
            self.assertLess(order['StopHelper'][1], order['RemoveFiles'][1])
            self.assertLess(order['InstallFinalize'][1], order['StartHelper'][1])
            properties = dict(self.rows(db, 'SELECT `Property`, `Value` FROM `Property`'))
            self.assertEqual(properties['MSIRESTARTMANAGERCONTROL'], 'Disable')
            shortcuts = self.rows(db, 'SELECT `Directory_`, `Target`, `Arguments` FROM `Shortcut`')
            self.assertEqual(sorted(shortcuts), [('ProgramMenuFolder', '[INSTALLDIR]python\\pythonw.exe', '"[INSTALLDIR]helper.pyw"'),
                                                 ('ProgramMenuFolder', '[SystemFolder]msiexec.exe', '/x [ProductCode]')])
            # every installed folder is emptied before the install writes and at the removal; __pycache__ goes too
            removed = self.rows(db, 'SELECT `FileName`, `DirProperty`, `InstallMode` FROM `RemoveFile`')
            self.assertIn(('*', 'INSTALLDIR', '3'), removed)
            caches = dict(self.rows(db, "SELECT `Directory`, `Directory_Parent` FROM `Directory` WHERE `DefaultDir` = 'PYCACHE|__pycache__'"))
            self.assertEqual(len(caches), 1)                                # repo\tools holds x4ls.py
            (cache, parent), = caches.items()
            self.assertIn(('*', cache, '3'), removed)
            self.assertIn(('', cache, '3'), removed)                         # the folder itself
            self.assertFalse(any(d.startswith('repo') and d.endswith('local') for _, d, _ in removed))
            del db

    def assert_no_script_host(self, db):
        """No custom action starts PowerShell, a script host or an encoded / hidden / policy-bypassing command (an
        antivirus heuristic flagged exactly that shape in StopRunning before 0.27.0)."""
        for action, target in self.rows(db, 'SELECT `Action`, `Target` FROM `CustomAction`'):
            lowered = target.lower()
            for bad in ('powershell', 'pwsh', '-encodedcommand', '-enc ', '-windowstyle', 'hidden', '-executionpolicy',
                        'bypass', 'cmd.exe', 'cmd /c', 'wscript', 'cscript', 'mshta', 'base64', 'exec(', 'eval('):
                self.assertNotIn(bad, lowered, action)
        search = (self.rows(db, 'SELECT `Property`, `Signature_` FROM `AppSearch`'),
                  self.rows(db, 'SELECT `Signature`, `FileName` FROM `Signature`'),
                  self.rows(db, 'SELECT `Signature_`, `Parent`, `Path`, `Depth` FROM `DrLocator`'))
        name = dict(self.rows(db, 'SELECT `Property`, `Value` FROM `Property`'))['ProductName']
        self.assertEqual(search, ([('KITPYTHON', 'KitPython')], [('KitPython', 'pythonw.exe')],
                                  [('KitPython', '', '[LocalAppDataFolder]' + name + '\\python', '0')]))
        self.assertIn('KITPYTHON', dict(self.rows(db, 'SELECT `Property`, `Value` FROM `Property`'))['SecureCustomProperties'].split(';'))

    def test_the_stop_before_validation(self):
        """StopRunning's command: the installed kit's own pythonw (AppSearch, KITPYTHON) with readable Python (an MSI
        formatted string: no brackets, braces or double quotes), the helper's own --stop first, then a hard stop of
        the programs whose executable lies in the kit folder (never by name or command line)."""
        command = msi.stop_command('X4 Online')
        prefix = '"[KITPYTHON]" -c "'
        self.assertTrue(command.startswith(prefix) and command.endswith('"'))
        code = command[len(prefix):-1]
        self.assertNotRegex(code, r'[\[\]{}"\\]')
        compile(code.replace(';', '\n'), 'stop', 'exec')           # valid Python, statement by statement
        compile(code, 'stop', 'exec')
        self.assertIn("=='x4 online' and os.path.join(d,'helper.pyw')", code)
        self.assertLess(code.index("'--stop'"), code.index('TerminateProcess(p,1)'))
        self.assertIn('QueryFullProcessImageNameW', code)          # the executable's path ...
        self.assertNotIn('CommandLine', code)                      # ... never the command line
        self.assertIn('i!=os.getpid()', code)
        self.assertIn('range(90)', code)                           # --stop waited for 90 x 0.5 s at most
        self.assertTrue(code.endswith('time.sleep(0.5)'))
        self.assertIn("'x4 multiplayer playtest'", msi.stop_command('X4 Multiplayer Playtest'))
        for bad in ("X4 'Online", 'X4 [Online]', 'X4 "Online"', 'X4\\Online'):
            with self.assertRaises(ValueError):
                msi.stop_code(bad)

    @unittest.skipUnless(sys.platform == 'win32', 'Windows processes')
    def test_the_stop_ends_only_programs_of_its_own_folder(self):
        """stop_code run for real, by a Python whose executable lies in <folder>\\python, as a kit's does: a copy of this
        Python's python.exe and DLL there, its standard library named by a ._pth file (one process, no launcher). Only
        programs started from that folder's executable end; one outside it that names the folder in its command line
        lives."""
        import time
        base = Path(sys.base_prefix)
        dll = f'python{sys.version_info.major}{sys.version_info.minor}'
        if not (base / 'python.exe').is_file() or not (base / (dll + '.dll')).is_file():
            self.skipTest('needs a regular Windows Python install')
        with tempfile.TemporaryDirectory() as tmp:
            kit = Path(tmp) / 'X4 Test Kit'
            (kit / 'python').mkdir(parents=True)
            for name in ('python.exe', dll + '.dll', 'vcruntime140.dll', 'vcruntime140_1.dll'):
                if (base / name).is_file():
                    shutil.copy2(base / name, kit / 'python' / name)
            (kit / 'python' / (dll + '._pth')).write_text(f'{base / "Lib"}\n{base / "DLLs"}\n')
            python = kit / 'python' / 'python.exe'
            (kit / 'helper.pyw').write_text("import sys, pathlib\nif '--stop' in sys.argv:\n"
                                            "    pathlib.Path(__file__).with_name('stopped').write_text('1')\n")
            sleep = 'import time; time.sleep(120)'
            inside = subprocess.Popen([str(python), '-c', sleep])
            outside = subprocess.Popen([sys.executable, '-c', sleep, str(kit / 'helper.pyw')])
            try:
                time.sleep(1)
                done = subprocess.run([str(python), '-c', msi.stop_code('X4 Test Kit')], cwd=tmp, timeout=90)
                self.assertEqual(done.returncode, 0)
                self.assertTrue((kit / 'stopped').is_file())       # the helper's own --stop ran first
                self.assertIsNotNone(inside.wait(10))
                self.assertIsNone(outside.poll())
            finally:
                for process in (inside, outside):
                    if process.poll() is None:
                        process.kill()
                        process.wait(10)

    def test_a_release_kit_becomes_x4_online(self):
        with tempfile.TemporaryDirectory() as tmp:
            tmp = Path(tmp)
            manifest = fake_release_kit(tmp / 'kit')
            made = msi.build(tmp / 'kit', tmp / 'x4-online.msi')
            self.assertEqual((made['name'], made['release'], made['helper']), ('X4 Online', manifest['release'], True))
            self.assertEqual(made['version'], '26.11.%d' % (22 * 1440 + 12 * 60 + 34))   # release.json's build time
            self.assertEqual(made['files'], len(manifest['files']) + 1)                     # every file of the kit and its manifest
            db = msilib.OpenDatabase(made['msi'], msilib.MSIDBOPEN_READONLY)
            properties = dict(self.rows(db, 'SELECT `Property`, `Value` FROM `Property`'))
            self.assertEqual((properties['ProductName'], properties['UpgradeCode'], properties['ProductVersion']),
                             ('X4 Online', msi.RELEASE_UPGRADE_CODE, made['version']))
            self.assertNotEqual(msi.RELEASE_UPGRADE_CODE, msi.UPGRADE_CODE)   # a release never replaces a playtest kit
            self.assertEqual((properties['ALLUSERS'], properties['MSIINSTALLPERUSER'], properties['LIMITUI']), ('2', '1', '1'))
            self.assertEqual(properties['ARPCOMMENTS'], 'release ' + manifest['release'])
            self.assertEqual(self.rows(db, 'SELECT `UpgradeCode`, `ActionProperty` FROM `Upgrade`'),
                             [(msi.RELEASE_UPGRADE_CODE, 'OLDPRODUCTS')])
            directories = {row[0]: row[1:] for row in self.rows(db, 'SELECT `Directory`, `Directory_Parent`, `DefaultDir` FROM `Directory`')}
            self.assertEqual(directories['INSTALLDIR'], ('LocalAppDataFolder', 'X4ONLINE|X4 Online'))
            run = '"[INSTALLDIR]python\\pythonw.exe" "[INSTALLDIR]helper.pyw"'
            self.assertEqual(self.rows(db, 'SELECT `Root`, `Key`, `Name`, `Value` FROM `Registry`'),
                             [('1', RUN_KEY, 'X4Online', run + ' --quiet'),
                              # the version on the launcher's window (progresswin.kit_version): this install folder's
                              ('1', 'Software\\X4 Online\\Kits', '[INSTALLDIR]', '[ProductVersion]')])
            pythonw = '[INSTALLDIR]python\\pythonw.exe'
            self.assertEqual(sorted(self.rows(db, 'SELECT `Directory_`, `Name`, `Target`, `Arguments` FROM `Shortcut`')),
                             [('DesktopFolder', 'X4ONLINE|X4 Online', pythonw, '"[INSTALLDIR]helper.pyw" --play'),   # zero restarts
                              ('INSTALLDIR', 'X4INST|X4 Online (installed)', pythonw,
                               '"[INSTALLDIR]helper.pyw" --installed [ProductVersion] --upgrade [OLDPRODUCTS]'),
                              ('ProgramMenuFolder', 'X4ONFIX|X4 Online (repair Steam Play)', pythonw, '"[INSTALLDIR]helper.pyw" --fix-steam'),
                              ('ProgramMenuFolder', 'X4ONLINE|X4 Online', pythonw, '"[INSTALLDIR]helper.pyw"'),
                              ('ProgramMenuFolder', 'X4ONPLAY|X4 Online (play)', pythonw, '"[INSTALLDIR]helper.pyw" --play'),
                              ('ProgramMenuFolder', 'X4ONREM|Remove X4 Online', '[SystemFolder]msiexec.exe', '/x [ProductCode]'),
                              ('ProgramMenuFolder', 'X4ONSEC|X4 Online (second window)', pythonw, '"[INSTALLDIR]second.pyw"')])
            keep = '"[INSTALLDIR]python\\pythonw.exe" -c "' + msi.KEEP_SESSIONS_CODE + '"'
            perf_target = (run + ' --install-perf --version [ProductVersion] --upgrade "[OLDPRODUCTS]" '
                           f'--files {made["files"]} --t-start "[PERF_START]" --t-stop "[PERF_STOP]" '
                           '--t-keep "[PERF_KEEP]" --t-files "[PERF_FILES]"')
            self.assertEqual(sorted(self.rows(db, "SELECT `Action`, `Target` FROM `CustomAction` WHERE `Action` <> 'StopRunning' AND `Action` <> 'ConfirmUninstall'")),
                             [('KeepSessions', keep),
                              ('PerfAfterFiles', '[Time]'),
                              ('PerfAfterKeep', '[Time]'),
                              ('PerfAfterStop', '[Time]'),
                              ('PerfStart', '[Time]'),
                              ('RecordInstallPerf', perf_target),
                              ('ShowInstalled', '"[WindowsFolder]explorer.exe" "[INSTALLDIR]X4 Online (installed).lnk"'),
                              ('StartHelper', '"[WindowsFolder]explorer.exe" "[ProgramMenuFolder]X4 Online.lnk"'),
                              ('StopHelper', run + ' --remove'),
                              ('UninstallHelper', run + ' --remove --uninstall --ui [UILevel]')])
            # Accidental uninstall guards:
            # 1) LaunchCondition blocks re-running the exact same already-installed MSI (LIMITUI maintenance trap).
            lc = self.rows(db, 'SELECT `Condition`, `Description` FROM `LaunchCondition`')
            self.assertEqual(len(lc), 1)
            self.assertEqual(lc[0][0], msi.ALREADY_INSTALLED_CONDITION)
            self.assertIn('already installed', lc[0][1])
            for props, ok in (({}, True),                                          # fresh install
                              ({'Installed': '1'}, False),                         # double-clicked same MSI again: blocked!
                              ({'Installed': '1', 'REMOVE': 'ALL'}, True),         # intentional uninstall
                              ({'Installed': '1', 'REINSTALL': 'ALL'}, True),      # explicit repair
                              ({'Installed': '1', 'UPGRADINGPRODUCTCODE': '{NEW}'}, True)):  # upgrade removal
                self.assertIs(msi_condition_holds(lc[0][0], props), ok, props)
            # 2) ConfirmUninstall prompts with No as default (0x134) before StopRunning on interactive uninstalls only.
            self.assertEqual(self.rows(db, "SELECT `Type`, `Source` FROM `CustomAction` WHERE `Action` = 'ConfirmUninstall'"),
                             [('34', 'LocalAppDataFolder')])
            self.assertIn('0x134', msi.confirm_uninstall_code('X4 Online'))
            self.assertFalse(set('[]"') & set(msi.confirm_uninstall_code('X4 Online')))
            self.assertFalse(set('{}') & set(msi.confirm_uninstall_code('X4 Online')))
            sequence = dict((action, condition) for action, condition in
                            self.rows(db, 'SELECT `Action`, `Condition` FROM `InstallExecuteSequence`'))
            self.assertEqual((sequence['StopHelper'], sequence['UninstallHelper'], sequence['ShowInstalled']),
                             ('REMOVE="ALL" AND UPGRADINGPRODUCTCODE', 'REMOVE="ALL" AND NOT UPGRADINGPRODUCTCODE', 'NOT REMOVE AND UILevel > 2'))
            # the installer's end: its window for every install with a UI (a double-clicked install is the basic UI,
            # UILevel 3, as LIMITUI makes it: the old "UILevel > 3" never held), none for a silent one (/qn: 2); the
            # older last step that opened X4 by itself is gone
            self.assertNotIn('StartPlay', sequence)
            self.assertGreater(int(numbers_of(db)['ShowInstalled']), int(numbers_of(db)['StartHelper']))
            self.assertGreater(int(numbers_of(db)['ShowInstalled']), int(numbers_of(db)['InstallFinalize']))
            types = dict(self.rows(db, "SELECT `Action`, `Type` FROM `CustomAction`"))
            self.assertEqual(int(types['ShowInstalled']), 34 | 0xC0)   # started and not waited for: the install ends
            # owner 19 Dec: the window after EVERY install, an upgrade over an older release (0.27.2.1 -> 0.27.2.2) as
            # much as a first install; never for an uninstall, the older release's removal inside an upgrade or a silent
            # install. (0.27.0..0.27.2.2 shipped the old StartPlay "UILevel > 3": nothing showed, upgrade or not.)
            shown = sequence['ShowInstalled']
            for word in ('Installed', 'OLDPRODUCTS', 'UPGRADINGPRODUCTCODE', 'WIX_UPGRADE_DETECTED', 'PREVIOUSVERSIONSINSTALLED'):
                self.assertNotIn(word, shown)   # nothing that differs between a first install and an upgrade
            for properties, expected in (({'UILevel': 3}, True),                          # double-clicked: basic UI (LIMITUI)
                                         ({'UILevel': 5}, True),                          # full UI
                                         ({'UILevel': 3, 'OLDPRODUCTS': '{OLD}'}, True),  # an upgrade over an older release
                                         ({'UILevel': 3, 'REMOVE': 'ALL'}, False),        # an uninstall
                                         ({'UILevel': 3, 'REMOVE': 'ALL', 'UPGRADINGPRODUCTCODE': '{NEW}'}, False),   # the old one's removal
                                         ({'UILevel': 2}, False),                         # silent (/qn)
                                         ({'UILevel': 2, 'OLDPRODUCTS': '{OLD}'}, False)):  # a silent upgrade
                self.assertIs(msi_condition_holds(shown, properties), expected, properties)
            self.assertEqual(sequence['RemoveExistingProducts'], '')   # an upgrade replaces the old release in this install
            # a failed install rolls back inside InstallFinalize and ends there: nothing after it (the window) runs
            # an upgrade sets the installed release's kept host sessions aside before its removal deletes them
            numbers = dict(self.rows(db, 'SELECT `Action`, `Sequence` FROM `InstallExecuteSequence`'))
            self.assertEqual(sequence['KeepSessions'], 'OLDPRODUCTS AND NOT REMOVE')
            self.assertLess(int(numbers['FindRelatedProducts']), int(numbers['KeepSessions']))
            self.assertLess(int(numbers['KeepSessions']), int(numbers['RemoveExistingProducts']))
            self.assertFalse(set('[]{}') & set(msi.KEEP_SESSIONS_CODE.replace('[INSTALLDIR]', '')))   # one property, nothing else
            # the stop before Windows looks for files in use, in an install, an upgrade and an uninstall; no script host
            self.assertEqual(sequence['ConfirmUninstall'], msi.CONFIRM_UNINSTALL_CONDITION)
            self.assertLess(int(numbers['AppSearch']), int(numbers['ConfirmUninstall']))
            self.assertLess(int(numbers['ConfirmUninstall']), int(numbers['StopRunning']))
            for props, run_confirm in (({'KITPYTHON': 'p', 'REMOVE': 'ALL', 'UILevel': 3}, True),   # interactive uninstall
                                       ({'KITPYTHON': 'p', 'REMOVE': 'ALL', 'UILevel': 2}, False),  # silent uninstall
                                       ({'KITPYTHON': 'p', 'REMOVE': 'ALL', 'UPGRADINGPRODUCTCODE': '{N}', 'UILevel': 3}, False),  # upgrade
                                       ({'KITPYTHON': 'p', 'UILevel': 3}, False)):                  # install
                self.assertIs(msi_condition_holds(sequence['ConfirmUninstall'], props), run_confirm, props)
            self.assertEqual(sequence['StopRunning'], 'KITPYTHON')
            self.assertLess(int(numbers['AppSearch']), int(numbers['StopRunning']))
            self.assertLess(int(numbers['StopRunning']), int(numbers['InstallValidate']))
            self.assertEqual(self.rows(db, "SELECT `Type`, `Source`, `Target` FROM `CustomAction` WHERE `Action` = 'StopRunning'"),
                             [('98', 'LocalAppDataFolder', msi.stop_command('X4 Online'))])   # 98: waits, result ignored
            self.assert_no_script_host(db)
            names = sorted(name.split('|')[-1] for (name,) in self.rows(db, 'SELECT `FileName` FROM `File`'))
            self.assertIn('release.json', names)
            self.assertIn('master.json', names)
            self.assertIn('x4lan_gate_64.dll', names)
            del db

    def test_a_release_takes_its_version_number(self):
        with tempfile.TemporaryDirectory() as tmp:
            tmp = Path(tmp)
            manifest = fake_release_kit(tmp / 'kit')
            made = msi.build(tmp / 'kit', tmp / 'x4-online.msi', version='v0.23.0')
            self.assertEqual(made['version'], '0.23.0')
            db = msilib.OpenDatabase(made['msi'], msilib.MSIDBOPEN_READONLY)
            properties = dict(self.rows(db, 'SELECT `Property`, `Value` FROM `Property`'))
            self.assertEqual((properties['ProductVersion'], properties['UpgradeCode']), ('0.23.0', msi.RELEASE_UPGRADE_CODE))
            self.assertEqual(properties['ARPCOMMENTS'], 'X4 Online 0.23.0, release ' + manifest['release'])
            # a numbered release still replaces every older X4 Online, also one with a build-time version (26.11.x)
            self.assertEqual(self.rows(db, 'SELECT `UpgradeCode`, `VersionMin`, `VersionMax`, `Attributes` FROM `Upgrade`'),
                             [(msi.RELEASE_UPGRADE_CODE, '0.0.0', '', '256')])
            del db

    def test_a_hotfix_replaces_its_release_and_the_next_release_replaces_the_hotfix(self):
        """0.26.5.1 over 0.26.5 and 0.26.6 over 0.26.5.1. Windows Installer compares the first three fields only (0.26.5.1
        is 0.26.5 to it), so the hotfix must not rely on a higher version: the Upgrade row finds any installed X4 Online
        (VersionMin 0.0.0 inclusive, no VersionMax) and each build is a new product (a new ProductCode: a replacement,
        never a repair or 'another version is installed'). What only an install on a PC shows: that Windows did remove
        the old product (one entry in Apps, the version 0.26.5.1 there)."""
        def three(version):   # what Windows Installer compares: the first three fields
            return tuple(int(part) for part in version.split('.')[:3])

        with tempfile.TemporaryDirectory() as tmp:
            tmp = Path(tmp)
            manifest = fake_release_kit(tmp / 'kit')
            made = {v: msi.build(tmp / 'kit', tmp / f'x4-online-{v}.msi', version=v) for v in ('0.26.5', '0.26.5.1', '0.26.6')}
            self.assertEqual(len({m['product'] for m in made.values()}), 3)   # three products, one upgrade code
            for version, m in made.items():
                db = msilib.OpenDatabase(m['msi'], msilib.MSIDBOPEN_READONLY)
                properties = dict(self.rows(db, 'SELECT `Property`, `Value` FROM `Property`'))
                self.assertEqual((properties['ProductVersion'], properties['ProductCode'], properties['UpgradeCode']),
                                 (version, m['product'], msi.RELEASE_UPGRADE_CODE))
                self.assertEqual(properties['ARPCOMMENTS'], f'X4 Online {version}, release ' + manifest['release'])
                ((code, low, high, attributes, prop),) = self.rows(
                    db, 'SELECT `UpgradeCode`, `VersionMin`, `VersionMax`, `Attributes`, `ActionProperty` FROM `Upgrade`')
                self.assertEqual((code, low, high, prop), (msi.RELEASE_UPGRADE_CODE, '0.0.0', '', 'OLDPRODUCTS'))
                self.assertTrue(int(attributes) & 256)          # VersionMin inclusive
                self.assertFalse(int(attributes) & 2)           # not OnlyDetect: what it finds is removed
                numbers = dict(self.rows(db, 'SELECT `Action`, `Sequence` FROM `InstallExecuteSequence`'))
                self.assertLess(int(numbers['FindRelatedProducts']), int(numbers['RemoveExistingProducts']))
                del db
            # the hotfix is the same three fields as its release: only an unbounded row finds it
            self.assertEqual(three('0.26.5.1'), three('0.26.5'))
            for installed in ('0.26.5', '0.26.5.1'):   # what 0.26.5.1's and 0.26.6's rows must find: at or above 0.0.0, no top
                self.assertGreaterEqual(three(installed), three(low))

    def test_a_release_kit_is_refused_unless_whole_unchanged_and_private_free(self):
        with tempfile.TemporaryDirectory() as tmp:
            tmp = Path(tmp)
            fake_release_kit(tmp / 'no-python' / 'kit', python=False)
            with self.assertRaises(SystemExit) as refused:
                msi.build(tmp / 'no-python' / 'kit', tmp / 'a.msi')     # a release is always Play in Steam: it needs its Python
            self.assertIn('--python-embed', str(refused.exception))
            fake_release_kit(tmp / 'kit')
            # what a PC makes while playing is neither checked nor installed
            (tmp / 'kit' / 'sessions' / 's1').mkdir(parents=True)
            (tmp / 'kit' / 'sessions' / 's1' / 'session-save.xml.gz').write_bytes(b'\x1f\x8b a save')
            (tmp / 'kit' / 'repo' / '.local').mkdir()
            (tmp / 'kit' / 'repo' / '.local' / 'helper.log').write_text('started')
            made = msi.build(tmp / 'kit', tmp / 'b.msi')
            db = msilib.OpenDatabase(made['msi'], msilib.MSIDBOPEN_READONLY)
            names = [name.split('|')[-1] for (name,) in self.rows(db, 'SELECT `FileName` FROM `File`')]
            self.assertNotIn('session-save.xml.gz', names)
            self.assertNotIn('helper.log', names)
            del db
            (tmp / 'kit' / 'KIT.txt').write_text('changed')
            with self.assertRaises(SystemExit) as refused:
                msi.build(tmp / 'kit', tmp / 'c.msi')                   # not the kit its manifest describes
            self.assertIn('changed KIT.txt', str(refused.exception))
            # a private file the manifest was made to list is still refused
            shutil.rmtree(tmp / 'kit' / 'sessions')
            shutil.rmtree(tmp / 'kit' / 'repo' / '.local')
            (tmp / 'kit' / 'server.json').write_text(json.dumps({'host': '203.0.113.7', 'port': 47000, 'key': 'ab' * 32}))
            manifest = json.loads((tmp / 'kit' / 'kit-manifest.json').read_text())
            manifest['files'] = kit.tree(tmp / 'kit')
            (tmp / 'kit' / 'kit-manifest.json').write_text(json.dumps(manifest))
            with self.assertRaises(SystemExit) as refused:
                msi.build(tmp / 'kit', tmp / 'd.msi')
            self.assertIn('server.json', str(refused.exception))
            self.assertFalse((tmp / 'd.msi').exists())
            release = json.loads((tmp / 'kit' / 'release.json').read_text())
            (tmp / 'kit' / 'release.json').write_text(json.dumps({**release, 'built': 'yesterday'}))
            with self.assertRaises(SystemExit) as refused:
                msi.build(tmp / 'kit', tmp / 'e.msi')                   # the version comes from the build time
            self.assertIn('build time', str(refused.exception))

    def test_versions_rise_with_time_and_a_folder_without_a_kit_is_refused(self):
        import time
        a = msi.version_now(time.gmtime(1794261900))
        b = msi.version_now(time.gmtime(1794261900 + 3600))
        self.assertLess([int(x) for x in a.split('.')], [int(x) for x in b.split('.')])
        self.assertLessEqual(int(a.split('.')[2]), 65535)
        with tempfile.TemporaryDirectory() as tmp:
            with self.assertRaises(SystemExit):
                msi.build(tmp, Path(tmp) / 'x.msi')



class RepairScript(unittest.TestCase):
    """tools/X4-Online-repair.ps1, the release asset for a broken install: a plain PowerShell script the player runs
    knowingly ("Run with PowerShell"; no Python, no kit file needed). Run live on the Windows laptop (docs/NETPLAY.md,
    as the .cmd it was until 0.26.5.9); here its shape only."""

    def test_the_repair_script(self):
        self.assertFalse((ROOT / 'tools' / 'X4-Online-repair.cmd').exists())
        script = (ROOT / 'tools' / 'X4-Online-repair.ps1').read_bytes().decode('ascii')   # ASCII: no BOM question
        for bad in ('iex ', 'iex(', 'Invoke-Expression', 'ExecutionPolicy', 'Bypass', 'EncodedCommand', 'FromBase64',
                    'ScriptBlock]::Create', 'WindowStyle', 'DownloadString', 'Net.WebClient', 'Invoke-WebRequest'):
            self.assertNotIn(bad.lower(), script.lower())
        self.assertIn("Read-Host 'Press Enter to close this window'", script.rpartition('finally {')[2])   # window stays
        self.assertIn('--steam-play', script)                            # only X4 Online's launch options
        self.assertIn("'{8D3B6E2A-41C7-4F95-A0E8-6B19C2D74F31}'", script)   # the release's upgrade code
        self.assertIn(msi.RELEASE_UPGRADE_CODE, script)
        self.assertIn('x4online_menu', script)
        self.assertIn('Copy-Item tools\\X4-Online-repair.ps1', (ROOT / '.github' / 'workflows' / 'release.yml').read_text(encoding='utf-8'))


class ReleaseVersions(unittest.TestCase):
    def test_version_numbers(self):
        self.assertEqual(msi.release_version('0.23.0'), '0.23.0')
        self.assertEqual(msi.release_version('v0.22.0'), '0.22.0')
        self.assertEqual(msi.release_version('1.0.07'), '1.0.7')
        self.assertEqual(msi.release_version('255.255.65535'), '255.255.65535')
        # a hotfix: four fields, the fourth shown (Apps) though Windows Installer compares only three
        self.assertEqual(msi.release_version('0.26.5.1'), '0.26.5.1')
        self.assertEqual(msi.release_version('v0.26.5.01'), '0.26.5.1')
        self.assertEqual(msi.release_version('255.255.65535.65535'), '255.255.65535.65535')
        for bad in ('0.23', 'rk23', '0.23.0-beta', '256.0.0', '0.256.0', '0.0.65536', '', 'v',
                    '0.26.5.65536', '0.26.5.1.0', '0.26.5.', '0.26.5.1-pre1'):
            with self.assertRaises(SystemExit, msg=bad):
                msi.release_version(bad)

    def test_the_command_line_passes_the_version(self):
        seen = {}
        real = msi.build
        msi.build = lambda kit, out, name=None, version=None: seen.update(version=version) or {
            'msi': out, 'files': 0, 'size': 0, 'version': version, 'product': '{X}'}
        try:
            msi.main(['--kit', 'k', '--out', 'o.msi', '--version', '0.23.0'])
        finally:
            msi.build = real
        self.assertEqual(seen['version'], '0.23.0')


if __name__ == '__main__':
    unittest.main()
