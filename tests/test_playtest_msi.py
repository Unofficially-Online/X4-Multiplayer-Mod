"""tools/make_playtest_msi.py and the kit's bundled Python: a small fake kit becomes an installer whose tables are read
back. Nothing is installed here; a real install was run by hand (docs/PLAYTEST.md)."""
import importlib.util
import json
import os
import shutil
import struct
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
        """KeepSessions' own code, run as the installer runs it (properties filled in) on default, custom, and cross-drive folders."""
        with tempfile.TemporaryDirectory() as tmp:
            install = Path(tmp) / 'CustomX4Folder'
            for name in ('host-a-2p-coop-0123abcd-n', 'host-b-3p-coop-0123abcd-n.kept', 'joined-0123456789abcdef-0123456789ab'):
                (install / 'sessions' / name / 'overlay').mkdir(parents=True)
            (install / 'sessions' / 'host-file').write_text('not a folder')
            # Upgrade from v0.28.14 (SAVED_INSTALLDIR empty, INSTALLDIR set)
            code = (msi.KEEP_SESSIONS_CODE
                    .replace('[SAVED_INSTALLDIR]', '')
                    .replace('[INSTALLDIR]', str(install) + os.sep))
            subprocess.run([sys.executable, '-c', code], check=True)
            self.assertEqual(sorted(p.name for p in (install / 'sessions').iterdir()),
                             ['host-a-2p-coop-0123abcd-n.kept', 'host-b-3p-coop-0123abcd-n.kept', 'host-file',
                              'joined-0123456789abcdef-0123456789ab'])
            # Cross-folder upgrade: old sessions in SAVED_INSTALLDIR, new INSTALLDIR does not exist yet
            old_install = Path(tmp) / 'OldDriveX4'
            (old_install / 'sessions' / 'host-c-2p-coop-fedcba98-n' / 'overlay').mkdir(parents=True)
            code_move = (msi.KEEP_SESSIONS_CODE
                         .replace('[SAVED_INSTALLDIR]', str(old_install) + os.sep)
                         .replace('[INSTALLDIR]', str(Path(tmp) / 'NewDriveX4') + os.sep))
            subprocess.run([sys.executable, '-c', code_move], check=True)
            self.assertEqual([p.name for p in (old_install / 'sessions').iterdir()], ['host-c-2p-coop-fedcba98-n.kept'])
            # Missing folders: nothing happens
            code_none = (msi.KEEP_SESSIONS_CODE
                         .replace('[SAVED_INSTALLDIR]', '')
                         .replace('[INSTALLDIR]', str(Path(tmp) / 'none') + os.sep))
            subprocess.run([sys.executable, '-c', code_none], check=True)

    def test_keep_sessions_skips_existing_kept_and_stays_atomic(self):
        """A leftover host-*.kept from an interrupted upgrade must not raise FileExistsError or abort remaining renames."""
        with tempfile.TemporaryDirectory() as tmp:
            install = Path(tmp) / 'X4 Online'
            # Both host-a and host-a.kept exist (interrupted earlier upgrade), plus a fresh host-z with payload
            (install / 'sessions' / 'host-a-2p-coop-0123abcd-n' / 'overlay').mkdir(parents=True)
            (install / 'sessions' / 'host-a-2p-coop-0123abcd-n.kept' / 'overlay').mkdir(parents=True)
            (install / 'sessions' / 'host-z-4p-coop-0123abcd-n' / 'overlay').mkdir(parents=True)
            payload = install / 'sessions' / 'host-z-4p-coop-0123abcd-n' / 'session-save.xml.gz'
            payload.write_bytes(b'save-data')
            inode_before = payload.stat().st_ino
            # Pass same directory in both SAVED_INSTALLDIR and INSTALLDIR with mixed case to verify deduplication
            code = (msi.KEEP_SESSIONS_CODE
                    .replace('[SAVED_INSTALLDIR]', str(install).lower() + os.sep)
                    .replace('[INSTALLDIR]', str(install) + os.sep))
            subprocess.run([sys.executable, '-c', code], check=True)
            self.assertEqual(sorted(p.name for p in (install / 'sessions').iterdir()), [
                'host-a-2p-coop-0123abcd-n',
                'host-a-2p-coop-0123abcd-n.kept',
                'host-z-4p-coop-0123abcd-n.kept',
            ])
            # Atomic rename preserves inode (zero copy)
            renamed_payload = install / 'sessions' / 'host-z-4p-coop-0123abcd-n.kept' / 'session-save.xml.gz'
            self.assertEqual(renamed_payload.stat().st_ino, inode_before)
            self.assertEqual(renamed_payload.read_bytes(), b'save-data')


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


class Picture(unittest.TestCase):
    def test_the_icon_holds_every_size_windows_asks_for(self):
        data = msi.ICON_FILE.read_bytes()
        kind, count = struct.unpack_from('<2xHH', data)
        rows = [struct.unpack_from('<BBBBHHII', data, 6 + 16 * i) for i in range(count)]
        self.assertEqual((kind, [row[0] or 256 for row in rows]), (1, [16, 24, 32, 48, 64, 128, 256]))
        end = 6 + 16 * count
        for width, height, _colours, _zero, _planes, bits, size, start in rows:   # one behind the other, to the file's end
            self.assertEqual((width, bits, start), (height, 32, end))
            whole = data[start:start + 8] == b'\x89PNG\r\n\x1a\n' if not width else struct.unpack_from('<Iii', data, start) == (40, width, 2 * width)
            self.assertTrue(whole, width)
            end += size
        self.assertEqual(end, len(data))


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

    def assert_ui_tables_valid(self, db):
        """Verify all MSI UI tables have zero dangling dialog/control/style/property references and match MSI rules."""
        import re
        from msilib import sequence as msi_seq

        properties = dict(self.rows(db, 'SELECT `Property`, `Value` FROM `Property`'))
        self.assertNotIn('LIMITUI', properties)
        self.assertEqual(properties['ErrorDialog'], 'ErrorDlg')
        self.assertEqual(properties['_BrowseProperty'], 'INSTALLDIR')

        styles = {row[0] for row in self.rows(db, 'SELECT `TextStyle` FROM `TextStyle`')}
        self.assertIn(properties['DefaultUIFont'], styles)
        self.assertGreater(len(self.rows(db, 'SELECT `Key` FROM `UIText`')), 0)
        self.assertGreater(len(self.rows(db, 'SELECT `Action` FROM `ActionText`')), 0)
        self.assertGreater(len(self.rows(db, 'SELECT `Error` FROM `Error`')), 20)

        dialogs = {
            row[0]: {'attr': int(row[1]), 'first': row[2], 'default': row[3], 'cancel': row[4]}
            for row in self.rows(db, 'SELECT `Dialog`, `Attributes`, `Control_First`, `Control_Default`, `Control_Cancel` FROM `Dialog`')
        }
        required_dialogs = {'InstallDirDlg', 'BrowseDlg', 'ProgressDlg', 'CancelDlg', 'ErrorDlg',
                            'WaitForCostingDlg', 'FilesInUse', 'FatalError', 'UserExit'}
        self.assertTrue(required_dialogs.issubset(dialogs), required_dialogs - set(dialogs))
        self.assertEqual(dialogs['ProgressDlg']['attr'] & 2, 0)         # ProgressDlg MUST be modeless (no Modal bit)
        self.assertNotEqual(dialogs['ErrorDlg']['attr'] & 65536, 0)     # ErrorDlg MUST have Error bit (0x10000)
        self.assertEqual((dialogs['ErrorDlg']['default'], dialogs['ErrorDlg']['cancel']), ('', ''))

        controls_by_dlg = {}
        directories = {row[0] for row in self.rows(db, 'SELECT `Directory` FROM `Directory`')}
        for dlg, ctrl, ctype, attr, prop, text, nxt in self.rows(
                db, 'SELECT `Dialog_`, `Control`, `Type`, `Attributes`, `Property`, `Text`, `Control_Next` FROM `Control`'):
            self.assertIn(dlg, dialogs)
            controls_by_dlg.setdefault(dlg, {})[ctrl] = {
                'type': ctype, 'attr': int(attr), 'prop': prop, 'text': text, 'next': nxt,
            }
            for style_ref in re.findall(r'\{\\([^}]+)\}', text or ''):
                self.assertIn(style_ref, styles, f'{dlg}.{ctrl} references unknown TextStyle {style_ref}')
            if ctype in ('PathEdit', 'DirectoryCombo', 'DirectoryList'):
                self.assertTrue(prop in directories or prop in properties, f'{dlg}.{ctrl} unknown property {prop!r}')
            # Zero Binary icon/bitmap buttons so there are never missing Binary table errors
            if ctype == 'PushButton':
                self.assertEqual(int(attr) & (0x00100000 | 0x00080000), 0, f'{dlg}.{ctrl} uses Icon/Bitmap without Binary')

        for dlg, info in dialogs.items():
            ctrls = controls_by_dlg.get(dlg, {})
            self.assertIn(info['first'], ctrls, f'{dlg}.Control_First {info["first"]!r} missing')
            if info['default']:
                self.assertIn(info['default'], ctrls, f'{dlg}.Control_Default {info["default"]!r} missing')
                self.assertEqual(ctrls[info['default']]['type'], 'PushButton')
            if info['cancel']:
                self.assertIn(info['cancel'], ctrls, f'{dlg}.Control_Cancel {info["cancel"]!r} missing')
                self.assertEqual(ctrls[info['cancel']]['type'], 'PushButton')
            for cname, cinfo in ctrls.items():
                if cinfo['next']:
                    self.assertIn(cinfo['next'], ctrls, f'{dlg}.{cname}.Control_Next {cinfo["next"]!r} missing')
            # Non-ErrorDlg tab order must form a closed cycle starting at Control_First
            if dlg != 'ErrorDlg':
                seen = []
                cur = info['first']
                while cur and cur not in seen:
                    seen.append(cur)
                    cur = ctrls[cur]['next']
                self.assertEqual(cur, info['first'], f'{dlg} Control_Next does not cycle back to {info["first"]}')

        # ErrorDlg must have ErrorText and all 7 standard MSI response buttons
        self.assertTrue({'ErrorText', 'Y', 'A', 'C', 'I', 'N', 'O', 'R'}.issubset(controls_by_dlg['ErrorDlg']))

        # BrowseDlg drive/folder controls
        browse = controls_by_dlg['BrowseDlg']
        self.assertEqual(browse['DirectoryCombo']['type'], 'DirectoryCombo')
        self.assertEqual(browse['DirectoryCombo']['attr'] & (8 | 65536 | 262144 | 524288), 8 | 65536 | 262144 | 524288)
        self.assertEqual(browse['DirectoryList']['type'], 'DirectoryList')
        self.assertEqual(browse['PathEdit']['type'], 'PathEdit')

        # ControlEvent, ControlCondition, EventMapping integrity
        events = self.rows(db, 'SELECT `Dialog_`, `Control_`, `Event`, `Argument` FROM `ControlEvent`')
        for dlg, ctrl, ev, arg in events:
            self.assertIn(ctrl, controls_by_dlg.get(dlg, {}), f'ControlEvent {dlg}.{ctrl} missing')
            if ev in ('SpawnDialog', 'NewDialog'):
                self.assertIn(arg, dialogs, f'{dlg}.{ctrl} {ev}->{arg} missing dialog')
        self.assertIn(('InstallDirDlg', 'Browse', 'SpawnDialog', 'BrowseDlg'), events)
        self.assertIn(('InstallDirDlg', 'Install', 'SetTargetPath', 'INSTALLDIR'), events)
        self.assertIn(('InstallDirDlg', 'Install', 'EndDialog', 'Return'), events)
        self.assertIn(('BrowseDlg', 'Up', 'DirectoryListUp', '0'), events)
        self.assertIn(('BrowseDlg', 'NewFolder', 'DirectoryListNew', '0'), events)
        self.assertIn(('BrowseDlg', 'OK', 'SetTargetPath', '[_BrowseProperty]'), events)
        self.assertIn(('BrowseDlg', 'OK', 'EndDialog', 'Return'), events)
        self.assertIn(('BrowseDlg', 'Cancel', 'Reset', '0'), events)
        for dlg, ctrl, _act, _cond in self.rows(db, 'SELECT `Dialog_`, `Control_`, `Action`, `Condition` FROM `ControlCondition`'):
            self.assertIn(ctrl, controls_by_dlg.get(dlg, {}), f'ControlCondition {dlg}.{ctrl} missing')
        mappings = self.rows(db, 'SELECT `Dialog_`, `Control_`, `Event`, `Attribute` FROM `EventMapping`')
        for dlg, ctrl, _ev, _attr in mappings:
            self.assertIn(ctrl, controls_by_dlg.get(dlg, {}), f'EventMapping {dlg}.{ctrl} missing')
        self.assertIn(('ProgressDlg', 'ProgressBar', 'SetProgress', 'Progress'), mappings)
        self.assertIn(('ProgressDlg', 'ActionText', 'ActionText', 'Text'), mappings)

        # Every action in InstallUISequence / AdminUISequence / InstallExecuteSequence is valid (standard, CustomAction, or Dialog)
        custom_actions = {row[0] for row in self.rows(db, 'SELECT `Action` FROM `CustomAction`')}
        std_actions = {row[0] for tbl in msi_seq.tables for row in getattr(msi_seq, tbl) if row[0] not in ('ExitDialog', 'FatalError', 'UserExit')}
        for seq_tbl in ('InstallUISequence', 'AdminUISequence', 'InstallExecuteSequence'):
            seq_rows = self.rows(db, f'SELECT `Action`, `Condition`, `Sequence` FROM `{seq_tbl}`')
            names = [r[0] for r in seq_rows]
            self.assertNotIn('ExitDialog', names, seq_tbl)
            for act, _cond, _num in seq_rows:
                self.assertTrue(act in std_actions or act in custom_actions or act in dialogs,
                                f'{seq_tbl} references undefined action/dialog {act!r}')

        ui_seq = {row[0]: (row[1], int(row[2])) for row in self.rows(db, 'SELECT `Action`, `Condition`, `Sequence` FROM `InstallUISequence`')}
        self.assertLess(ui_seq['AppSearch'][1], ui_seq['RestoreInstallDir'][1])
        self.assertLess(ui_seq['RestoreInstallDir'][1], ui_seq['CostInitialize'][1])
        self.assertLess(ui_seq['CostFinalize'][1], ui_seq['InstallDirDlg'][1])
        self.assertLess(ui_seq['InstallDirDlg'][1], ui_seq['ProgressDlg'][1])
        self.assertLess(ui_seq['ProgressDlg'][1], ui_seq['ExecuteAction'][1])
        self.assertEqual(ui_seq['InstallDirDlg'][0], 'NOT Installed AND NOT REMOVE')
        self.assertEqual(ui_seq['RestoreInstallDir'][0], msi.RESTORE_INSTALLDIR_CONDITION)

    def test_the_kit_becomes_a_per_user_installer(self):
        with tempfile.TemporaryDirectory() as tmp:
            tmp = Path(tmp)
            fake_kit(tmp / 'kit')
            made = msi.build(tmp / 'kit', tmp / 'out' / 'kit.msi')
            self.assertEqual(made['files'], 5)                    # the run folder of the build PC is not installed
            db = msilib.OpenDatabase(made['msi'], msilib.MSIDBOPEN_READONLY)
            properties = dict(self.rows(db, 'SELECT `Property`, `Value` FROM `Property`'))
            self.assertEqual((properties['ALLUSERS'], properties['MSIINSTALLPERUSER']), ('2', '1'))
            self.assertNotIn('LIMITUI', properties)
            self.assertEqual((properties['ProductName'], properties['UpgradeCode']), (msi.NAME, msi.UPGRADE_CODE))
            self.assertEqual(properties['ProductCode'], made['product'])
            secure = properties['SecureCustomProperties'].split(';')
            self.assertIn('INSTALLDIR', secure)
            self.assertIn('SAVED_INSTALLDIR', secure)
            names = sorted(name.split('|')[-1] for (name,) in self.rows(db, 'SELECT `FileName` FROM `File`'))
            self.assertEqual(names, ['PLAY.cmd', 'kit-manifest.json', 'server.json', 'x4lan_gate_64.dll', 'x4ls.py'])
            directories = {row[0]: row[1:] for row in self.rows(db, 'SELECT `Directory`, `Directory_Parent`, `DefaultDir` FROM `Directory`')}
            self.assertEqual(directories['INSTALLDIR'], ('LocalAppDataFolder', 'X4MPPLAY|' + msi.NAME))
            self.assertEqual(self.rows(db, 'SELECT `Root`, `Key`, `Name`, `Value` FROM `Registry`'),
                             [('1', msi.INSTALL_DIR_KEY, 'X4MultiplayerPlaytest', '[INSTALLDIR]')])
            self.assertEqual(self.rows(db, 'SELECT `Signature_`, `Root`, `Key`, `Name`, `Type` FROM `RegLocator`'),
                             [('SavedInstallDir', '1', msi.INSTALL_DIR_KEY, 'X4MultiplayerPlaytest', '0')])
            shortcuts = self.rows(db, 'SELECT `Directory_`, `Target`, `WkDir`, `Component_` FROM `Shortcut`')
            self.assertEqual(sorted(shortcuts), [('DesktopFolder', '[INSTALLDIR]PLAY.cmd', 'INSTALLDIR', 'INSTALLDIR'),
                                                 ('ProgramMenuFolder', '[INSTALLDIR]PLAY.cmd', 'INSTALLDIR', 'INSTALLDIR'),
                                                 ('ProgramMenuFolder', '[SystemFolder]msiexec.exe', '', 'INSTALLDIR')])   # Remove ...
            # Non-release PlayDesktop stays in INSTALLDIR (non-permanent): no helper.pyw / UninstallHelper exists to remove it
            components = {row[0]: int(row[1]) for row in self.rows(db, 'SELECT `Component`, `Attributes` FROM `Component`')}
            self.assertNotIn(msi.DESKTOP_SHORTCUT_COMPONENT, components)
            self.assertEqual(components['INSTALLDIR'] & msi.COMPONENT_PERMANENT, 0)
            self.assert_ui_tables_valid(db)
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
            self.assertEqual(sorted(self.rows(db, 'SELECT `Root`, `Key`, `Name`, `Value` FROM `Registry`')),
                             [('1', RUN_KEY, 'X4MultiplayerPlaytest', run + ' --quiet'),
                              ('1', msi.INSTALL_DIR_KEY, 'X4MultiplayerPlaytest', '[INSTALLDIR]'),
                              ('1', 'Software\\X4 Online\\Kits', '[INSTALLDIR]', '[ProductVersion]')])
            perf_target = (run + ' --install-perf --version [ProductVersion] --upgrade "[OLDPRODUCTS]" '
                           f'--files {made["files"]} --t-start "[PERF_START]" --t-stop "[PERF_STOP]" '
                           '--t-keep "[PERF_KEEP]" --t-files "[PERF_FILES]"')
            self.assertEqual(sorted(self.rows(db, "SELECT `Action`, `Type`, `Source`, `Target` FROM `CustomAction` WHERE `Action` <> 'StopRunning' AND `Action` <> 'ConfirmUninstall'")),
                             [('PerfAfterFiles', '51', 'PERF_FILES', '[Time]'),
                              ('PerfAfterStop', '51', 'PERF_STOP', '[Time]'),
                              ('PerfStart', '51', 'PERF_START', '[Time]'),
                              ('RecordInstallPerf', '98', 'INSTALLDIR', perf_target),
                              ('RestoreInstallDir', '51', 'INSTALLDIR', '[SAVED_INSTALLDIR]'),
                              ('SetKitPythonDefault', '51', 'KITPYTHON', '[KITPYTHON_DEFAULT]'),
                              ('SetKitPythonSaved', '51', 'KITPYTHON', '[KITPYTHON_SAVED]'),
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
            self.assertLess(order['AppSearch'][1], order['SetKitPythonSaved'][1])
            self.assertLess(order['SetKitPythonSaved'][1], order['SetKitPythonDefault'][1])
            self.assertLess(order['SetKitPythonDefault'][1], order['RestoreInstallDir'][1])
            self.assertLess(order['RestoreInstallDir'][1], order['CostInitialize'][1])
            self.assertLess(order['AppSearch'][1], order['StopRunning'][1])
            self.assertLess(order['StopRunning'][1], order['InstallValidate'][1])
            self.assert_no_script_host(db)
            self.assert_ui_tables_valid(db)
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
            # redundant Python-2 per-file .pyc/.pyo RemoveFile rows (InstallMode=2) must be stripped
            self.assertFalse(any(mode == '2' for _, _, mode in removed), removed)
            caches = dict(self.rows(db, "SELECT `Directory`, `Directory_Parent` FROM `Directory` WHERE `DefaultDir` = 'PYCACHE|__pycache__'"))
            self.assertEqual(len(caches), 1)                                # repo\tools holds x4ls.py
            (cache, parent), = caches.items()
            self.assertIn(('*', cache, '3'), removed)
            self.assertIn(('', cache, '3'), removed)                         # the folder itself
            self.assertFalse(any(d.startswith('repo') and d.endswith('local') for _, d, _ in removed))
            del db

    def assert_no_script_host(self, db, release_kit=False):
        """No custom action starts PowerShell, a script host or an encoded / hidden / policy-bypassing command (an
        antivirus heuristic flagged exactly that shape in StopRunning before 0.27.0)."""
        for action, target in self.rows(db, 'SELECT `Action`, `Target` FROM `CustomAction`'):
            lowered = target.lower()
            for bad in ('powershell', 'pwsh', '-encodedcommand', '-enc ', '-windowstyle', 'hidden', '-executionpolicy',
                        'bypass', 'cmd.exe', 'cmd /c', 'wscript', 'cscript', 'mshta', 'base64', 'exec(', 'eval('):
                self.assertNotIn(bad, lowered, action)
        search = (sorted(self.rows(db, 'SELECT `Property`, `Signature_` FROM `AppSearch`')),
                  sorted(self.rows(db, 'SELECT `Signature`, `FileName` FROM `Signature`')),
                  sorted(self.rows(db, 'SELECT `Signature_`, `Parent`, `Path`, `Depth` FROM `DrLocator`')))
        name = dict(self.rows(db, 'SELECT `Property`, `Value` FROM `Property`'))['ProductName']
        folder = msi.RELEASE_FOLDER if release_kit else name     # a release is called one way and its folder another
        expected_appsearch = [('KITPYTHON_DEFAULT', 'KitPythonDefault'), ('KITPYTHON_SAVED', 'KitPythonSaved'), ('SAVED_INSTALLDIR', 'SavedInstallDir')]
        expected_sigs = [('KitPythonDefault', 'pythonw.exe'), ('KitPythonSaved', 'pythonw.exe')]
        expected_dr = [('KitPythonDefault', '', '[LocalAppDataFolder]' + folder + '\\python', '0'),
                       ('KitPythonSaved', 'SavedInstallDir', 'python', '0')]
        if release_kit:
            # the icon under today's name and under the old one, for the one property
            (old,) = msi.RELEASE_OLD_NAMES
            expected_appsearch = sorted(expected_appsearch + [(msi.DESKTOP_SHORTCUT_EXISTS, 'DesktopShortcutFile'),
                                                              (msi.DESKTOP_SHORTCUT_EXISTS, 'DesktopShortcutFileOld1')])
            expected_sigs = sorted(expected_sigs + [('DesktopShortcutFile', 'X4ONLINE.lnk|' + name + '.lnk'),
                                                    ('DesktopShortcutFileOld1', 'X4ONLINE.lnk|' + old + '.lnk')])
            expected_dr = sorted(expected_dr + [('DesktopShortcutFile', '', '[DesktopFolder]', '0'),
                                                ('DesktopShortcutFileOld1', '', '[DesktopFolder]', '0')])
        self.assertEqual(search, (expected_appsearch, expected_sigs, expected_dr))
        secure = dict(self.rows(db, 'SELECT `Property`, `Value` FROM `Property`'))['SecureCustomProperties'].split(';')
        for prop in ('KITPYTHON', 'KITPYTHON_SAVED', 'KITPYTHON_DEFAULT', 'INSTALLDIR', 'SAVED_INSTALLDIR',
                     msi.DESKTOP_SHORTCUT_EXISTS):
            self.assertIn(prop, secure)

    def test_the_stop_before_validation(self):
        """StopRunning's command: the installed kit's own pythonw (AppSearch, KITPYTHON) with readable Python (an MSI
        formatted string: no brackets, braces or double quotes), the helper's own --stop first, then a hard stop of
        the programs whose executable lies in the kit folder (verified by helper.pyw + kit-manifest.json on any drive)."""
        command = msi.stop_command()
        prefix = '"[KITPYTHON]" -c "'
        self.assertTrue(command.startswith(prefix) and command.endswith('"'))
        code = command[len(prefix):-1]
        self.assertNotRegex(code, r'[\[\]{}"\\]')
        compile(code.replace(';', '\n'), 'stop', 'exec')           # valid Python, statement by statement
        compile(code, 'stop', 'exec')
        self.assertIn("os.path.isfile(h) and os.path.isfile(os.path.join(d,'kit-manifest.json'))", code)
        self.assertLess(code.index("'--stop'"), code.index('TerminateProcess(p,1)'))
        self.assertIn('QueryFullProcessImageNameW', code)          # the executable's path ...
        self.assertNotIn('CommandLine', code)                      # ... never the command line
        self.assertIn('i!=os.getpid()', code)
        self.assertIn('range(90)', code)                           # --stop waited for 90 x 0.5 s at most
        self.assertTrue(code.endswith('time.sleep(0.5)'))
        for bad in ('A [Mod]', 'A "Mod"', 'A\\Mod', 'A {Mod}'):       # its own text holds no name; the question before an uninstall does
            with self.assertRaises(ValueError):
                msi.confirm_uninstall_code(bad)

    @unittest.skipUnless(sys.platform == 'win32', 'Windows processes')
    def test_the_stop_ends_only_programs_of_its_own_folder(self):
        """stop_code run for real in a custom-named folder (like D:\\Games\\MyX4): stops programs inside a valid kit
        folder (helper.pyw + kit-manifest.json), leaves external processes alone, and refuses non-kit folders."""
        import time
        base = Path(sys.base_prefix)
        dll = f'python{sys.version_info.major}{sys.version_info.minor}'
        if not (base / 'python.exe').is_file() or not (base / (dll + '.dll')).is_file():
            self.skipTest('needs a regular Windows Python install')
        with tempfile.TemporaryDirectory() as tmp:
            kit = Path(tmp) / 'MyCustomX4Dir'
            (kit / 'python').mkdir(parents=True)
            for name in ('python.exe', dll + '.dll', 'vcruntime140.dll', 'vcruntime140_1.dll'):
                if (base / name).is_file():
                    shutil.copy2(base / name, kit / 'python' / name)
            (kit / 'python' / (dll + '._pth')).write_text(f'{base / "Lib"}\n{base / "DLLs"}\n')
            python = kit / 'python' / 'python.exe'
            (kit / 'helper.pyw').write_text("import sys, pathlib\nif '--stop' in sys.argv:\n"
                                            "    pathlib.Path(__file__).with_name('stopped').write_text('1')\n")
            sleep = 'import time; time.sleep(120)'
            # Without kit-manifest.json: NOT a kit folder -> must refuse to stop anything
            non_kit_proc = subprocess.Popen([str(python), '-c', sleep])
            try:
                time.sleep(0.5)
                done = subprocess.run([str(python), '-c', msi.stop_code()], cwd=tmp, timeout=30)
                self.assertEqual(done.returncode, 0)
                self.assertFalse((kit / 'stopped').is_file())
                self.assertIsNone(non_kit_proc.poll())
            finally:
                if non_kit_proc.poll() is None:
                    non_kit_proc.kill()
                    non_kit_proc.wait(10)
            # With kit-manifest.json: valid kit folder even with custom folder name -> stops only processes inside it
            (kit / 'kit-manifest.json').write_text('{}')
            inside = subprocess.Popen([str(python), '-c', sleep])
            outside = subprocess.Popen([sys.executable, '-c', sleep, str(kit / 'helper.pyw')])
            try:
                time.sleep(1)
                done = subprocess.run([str(python), '-c', msi.stop_code()], cwd=tmp, timeout=90)
                self.assertEqual(done.returncode, 0)
                self.assertTrue((kit / 'stopped').is_file())       # the helper's own --stop ran first
                self.assertIsNotNone(inside.wait(10))
                self.assertIsNone(outside.poll())
            finally:
                for process in (inside, outside):
                    if process.poll() is None:
                        process.kill()
                        process.wait(10)

    def test_shortcuts_and_the_list_of_apps_show_our_own_picture(self):
        for make in (fake_release_kit, fake_kit):
            with self.subTest(make.__name__), tempfile.TemporaryDirectory() as tmp:
                make(Path(tmp) / 'kit')
                made = msi.build(Path(tmp) / 'kit', Path(tmp) / 'o.msi')
                db = msilib.OpenDatabase(made['msi'], msilib.MSIDBOPEN_READONLY)
                self.assertEqual(self.rows(db, 'SELECT `Name` FROM `Icon`'), [(msi.ICON,)])
                self.assertEqual(self.rows(db, "SELECT `Value` FROM `Property` WHERE `Property` = 'ARPPRODUCTICON'"), [(msi.ICON,)])
                shortcuts = self.rows(db, 'SELECT `Target`, `Icon_`, `IconIndex` FROM `Shortcut`')
                del db
                remove = [row for row in shortcuts if row[0].endswith('msiexec.exe')]
                self.assertEqual([row[1] for row in remove], [''])   # Windows Installer's own, which it starts
                ours = [row[1:] for row in shortcuts if row not in remove]
                self.assertTrue(ours)
                self.assertEqual(set(ours), {(msi.ICON, '0')}, shortcuts)

    def test_a_release_kit_becomes_x4_online(self):
        with tempfile.TemporaryDirectory() as tmp:
            tmp = Path(tmp)
            manifest = fake_release_kit(tmp / 'kit')
            made = msi.build(tmp / 'kit', tmp / 'x4-online.msi')
            self.assertEqual((made['name'], made['release'], made['helper']), ("Silver's Multiplayer Mod", manifest['release'], True))
            self.assertEqual(made['version'], '26.11.%d' % (22 * 1440 + 12 * 60 + 34))   # release.json's build time
            self.assertEqual(made['files'], len(manifest['files']) + 1)                     # every file of the kit and its manifest
            db = msilib.OpenDatabase(made['msi'], msilib.MSIDBOPEN_READONLY)
            properties = dict(self.rows(db, 'SELECT `Property`, `Value` FROM `Property`'))
            self.assertEqual((properties['ProductName'], properties['UpgradeCode'], properties['ProductVersion']),
                             ("Silver's Multiplayer Mod", msi.RELEASE_UPGRADE_CODE, made['version']))
            self.assertNotEqual(msi.RELEASE_UPGRADE_CODE, msi.UPGRADE_CODE)   # a release never replaces a playtest kit
            self.assertEqual((properties['ALLUSERS'], properties['MSIINSTALLPERUSER']), ('2', '1'))
            self.assertNotIn('LIMITUI', properties)
            self.assertEqual(properties['ARPCOMMENTS'], 'release ' + manifest['release'])
            self.assertEqual(self.rows(db, 'SELECT `UpgradeCode`, `ActionProperty` FROM `Upgrade`'),
                             [(msi.RELEASE_UPGRADE_CODE, 'OLDPRODUCTS')])
            directories = {row[0]: row[1:] for row in self.rows(db, 'SELECT `Directory`, `Directory_Parent`, `DefaultDir` FROM `Directory`')}
            # the folder keeps its name, whatever the mod is called: a player's saves and settings lie in it
            self.assertEqual(directories['INSTALLDIR'], ('LocalAppDataFolder', 'X4ONLINE|' + msi.RELEASE_FOLDER))
            run = '"[INSTALLDIR]python\\pythonw.exe" "[INSTALLDIR]helper.pyw"'
            self.assertEqual(sorted(self.rows(db, 'SELECT `Root`, `Key`, `Name`, `Value` FROM `Registry`')),
                             [('1', RUN_KEY, 'X4Online', run + ' --quiet'),
                              ('1', msi.DESKTOP_SHORTCUT_KEY, 'X4Online', '[INSTALLDIR]'),
                              ('1', msi.INSTALL_DIR_KEY, 'X4Online', '[INSTALLDIR]'),
                              # the version on the launcher's window (progresswin.kit_version): this install folder's
                              ('1', 'Software\\X4 Online\\Kits', '[INSTALLDIR]', '[ProductVersion]')])
            self.assertEqual(self.rows(db, 'SELECT `Signature_`, `Root`, `Key`, `Name`, `Type` FROM `RegLocator`'),
                             [('SavedInstallDir', '1', msi.INSTALL_DIR_KEY, 'X4Online', '0')])
            pythonw = '[INSTALLDIR]python\\pythonw.exe'
            self.assertEqual(sorted(self.rows(db, 'SELECT `Directory_`, `Name`, `Target`, `Arguments` FROM `Shortcut`')),
                             [('DesktopFolder', "X4ONLINE|Silver's Multiplayer Mod", pythonw, '"[INSTALLDIR]helper.pyw" --play'),   # zero restarts
                              ('INSTALLDIR', 'X4HELP|X4 Online (helper)', pythonw, '"[INSTALLDIR]helper.pyw" --quiet'),
                              ('INSTALLDIR', 'X4INST|X4 Online (installed)', pythonw,
                               '"[INSTALLDIR]helper.pyw" --installed [ProductVersion] --upgrade [OLDPRODUCTS]'),
                              ('ProgramMenuFolder', "X4ONFIX|Silver's Multiplayer Mod (repair Steam Play)", pythonw, '"[INSTALLDIR]helper.pyw" --fix-steam'),
                              # 31 Dec: this one started the helper alone, which runs already: a click on it did nothing
                              ('ProgramMenuFolder', "X4ONLINE|Silver's Multiplayer Mod", pythonw, '"[INSTALLDIR]helper.pyw" --play'),
                              ('ProgramMenuFolder', "X4ONPLAY|Silver's Multiplayer Mod (play)", pythonw, '"[INSTALLDIR]helper.pyw" --play'),
                              ('ProgramMenuFolder', "X4ONREM|Remove Silver's Multiplayer Mod", '[SystemFolder]msiexec.exe', '/x [ProductCode]'),
                              ('ProgramMenuFolder', "X4ONSEC|Silver's Multiplayer Mod (second window)", pythonw, '"[INSTALLDIR]second.pyw"')])
            keep = '"[KITPYTHON]" -c "' + msi.KEEP_SESSIONS_CODE + '"'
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
                              ('RestoreInstallDir', '[SAVED_INSTALLDIR]'),
                              ('SetKitPythonDefault', '[KITPYTHON_DEFAULT]'),
                              ('SetKitPythonSaved', '[KITPYTHON_SAVED]'),
                              ('ShowInstalled', '"[WindowsFolder]explorer.exe" "[INSTALLDIR]X4 Online (installed).lnk"'),
                              ('StartHelper', '"[WindowsFolder]explorer.exe" "[INSTALLDIR]X4 Online (helper).lnk"'),
                              ('StopHelper', run + ' --remove'),
                              ('UninstallHelper', run + ' --remove --uninstall --ui [UILevel]')])
            # RestoreInstallDir restores SAVED_INSTALLDIR unless CLI INSTALLDIR=... was explicitly passed
            for props, expected in (
                ({}, False),
                ({'SAVED_INSTALLDIR': 'D:\\X4 Online\\'}, True),
                ({'SAVED_INSTALLDIR': 'D:\\X4 Online\\', 'INSTALLDIR': 'E:\\Override\\'}, False),
            ):
                self.assertIs(msi_condition_holds(msi.RESTORE_INSTALLDIR_CONDITION, props), expected, props)
            # InstallDirDlg runs on fresh install and upgrade, never on uninstall or repair
            ui_conds = dict(self.rows(db, 'SELECT `Action`, `Condition` FROM `InstallUISequence`'))
            for props, expected in (
                ({}, True),
                ({'OLDPRODUCTS': '{OLD}'}, True),
                ({'Installed': '1', 'REMOVE': 'ALL'}, False),
                ({'Installed': '1', 'REINSTALL': 'ALL'}, False),
            ):
                self.assertIs(msi_condition_holds(ui_conds['InstallDirDlg'], props), expected, props)
            # Accidental uninstall guards:
            # 1) LaunchCondition blocks re-running the exact same already-installed MSI.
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
            asks = msi.confirm_uninstall_code(msi.RELEASE_NAME)
            self.assertIn('0x134', asks)
            self.assertFalse(set('[]"{}') & set(asks))
            compile(asks, 'confirm', 'exec')                       # the apostrophe of the name ends no text in it
            sequence = dict((action, condition) for action, condition in
                            self.rows(db, 'SELECT `Action`, `Condition` FROM `InstallExecuteSequence`'))
            self.assertEqual((sequence['StopHelper'], sequence['UninstallHelper'], sequence['ShowInstalled']),
                             ('REMOVE="ALL" AND UPGRADINGPRODUCTCODE', 'REMOVE="ALL" AND NOT UPGRADINGPRODUCTCODE', 'NOT REMOVE AND UILevel > 2'))
            # the installer's end: its window for every install with a UI (/qb basic UI is 3, full UI is 5), none for silent (/qn: 2)
            self.assertNotIn('StartPlay', sequence)
            self.assertGreater(int(numbers_of(db)['ShowInstalled']), int(numbers_of(db)['StartHelper']))
            self.assertGreater(int(numbers_of(db)['ShowInstalled']), int(numbers_of(db)['InstallFinalize']))
            types = dict(self.rows(db, "SELECT `Action`, `Type` FROM `CustomAction`"))
            self.assertEqual(int(types['ShowInstalled']), 34 | 0xC0)   # started and not waited for: the install ends
            shown = sequence['ShowInstalled']
            for word in ('Installed', 'OLDPRODUCTS', 'UPGRADINGPRODUCTCODE', 'WIX_UPGRADE_DETECTED', 'PREVIOUSVERSIONSINSTALLED'):
                self.assertNotIn(word, shown)   # nothing that differs between a first install and an upgrade
            for properties, expected in (({'UILevel': 3}, True),                          # basic UI (/qb)
                                         ({'UILevel': 5}, True),                          # full UI (double-clicked)
                                         ({'UILevel': 5, 'OLDPRODUCTS': '{OLD}'}, True),  # an upgrade over an older release
                                         ({'UILevel': 3, 'REMOVE': 'ALL'}, False),        # an uninstall
                                         ({'UILevel': 3, 'REMOVE': 'ALL', 'UPGRADINGPRODUCTCODE': '{NEW}'}, False),   # the old one's removal
                                         ({'UILevel': 2}, False),                         # silent (/qn)
                                         ({'UILevel': 2, 'OLDPRODUCTS': '{OLD}'}, False)):  # a silent upgrade
                self.assertIs(msi_condition_holds(shown, properties), expected, properties)
            self.assertEqual(sequence['RemoveExistingProducts'], '')   # an upgrade replaces the old release in this install
            # an upgrade sets the installed release's kept host sessions aside right after StopRunning and BEFORE
            # InstallValidate / RemoveExistingProducts so KeepSessions timing never includes MSI file validation
            numbers = dict(self.rows(db, 'SELECT `Action`, `Sequence` FROM `InstallExecuteSequence`'))
            self.assertEqual(sequence['KeepSessions'], 'OLDPRODUCTS AND NOT REMOVE AND KITPYTHON')
            self.assertLess(int(numbers['FindRelatedProducts']), int(numbers['KeepSessions']))
            self.assertLess(int(numbers['PerfAfterStop']), int(numbers['KeepSessions']))
            self.assertLess(int(numbers['KeepSessions']), int(numbers['PerfAfterKeep']))
            self.assertLess(int(numbers['PerfAfterKeep']), int(numbers['InstallValidate']))
            self.assertLess(int(numbers['KeepSessions']), int(numbers['RemoveExistingProducts']))
            self.assertEqual(self.rows(db, "SELECT `Source` FROM `CustomAction` WHERE `Action` = 'KeepSessions'"),
                             [('LocalAppDataFolder',)])
            stripped_keep = msi.KEEP_SESSIONS_CODE.replace('[SAVED_INSTALLDIR]', '').replace('[INSTALLDIR]', '')
            self.assertFalse(set('[]{}') & set(stripped_keep))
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
                             [('98', 'LocalAppDataFolder', msi.stop_command())])   # 98: waits, result ignored
            self.assert_no_script_host(db, release_kit=True)
            self.assert_ui_tables_valid(db)
            names = sorted(name.split('|')[-1] for (name,) in self.rows(db, 'SELECT `FileName` FROM `File`'))
            self.assertIn('release.json', names)
            self.assertIn('master.json', names)
            self.assertIn('x4lan_gate_64.dll', names)
            del db

    def test_release_desktop_shortcut_is_permanent_and_preserves_position_on_upgrade(self):
        """PlayOnlineDesktop lives in its own Permanent component with a stable ComponentId and HKCU Registry KeyPath
        in DesktopFolder, conditioned on NOT OLDPRODUCTS OR DESKTOP_SHORTCUT_EXISTS. Upgrades update Desktop\\X4 Online.lnk
        in place (preserving Explorer's icon position and refreshing the target on custom INSTALLDIR changes) without
        resurrecting a shortcut the player deleted, while non-upgrade uninstalls clean it up via UninstallHelper."""
        with tempfile.TemporaryDirectory() as tmp:
            tmp = Path(tmp)
            fake_release_kit(tmp / 'kit')
            v1 = msi.build(tmp / 'kit', tmp / 'v1.msi', version='0.29.5.6')
            v2 = msi.build(tmp / 'kit', tmp / 'v2.msi', version='0.29.5.7')
            self.assertNotEqual(v1['product'], v2['product'])
            seen_guids = []
            for built in (v1, v2):
                db = msilib.OpenDatabase(built['msi'], msilib.MSIDBOPEN_READONLY)
                try:
                    comp_rows = self.rows(
                        db,
                        "SELECT `Component`, `ComponentId`, `Directory_`, `Attributes`, `Condition`, `KeyPath` "
                        f"FROM `Component` WHERE `Component` = '{msi.DESKTOP_SHORTCUT_COMPONENT}'",
                    )
                    self.assertEqual(len(comp_rows), 1)
                    comp, guid, directory, attrs_s, cond, keypath = comp_rows[0]
                    attrs = int(attrs_s)
                    seen_guids.append(guid)
                    self.assertEqual(comp, msi.DESKTOP_SHORTCUT_COMPONENT)
                    self.assertEqual(guid, msi.DESKTOP_SHORTCUT_COMPONENT_ID)
                    self.assertEqual(guid, guid.upper())
                    self.assertEqual(directory, 'DesktopFolder')
                    self.assertTrue(attrs & msi.COMPONENT_PERMANENT)           # 0x0010: survives RemoveExistingProducts
                    self.assertTrue(attrs & msi.COMPONENT_REGISTRY_KEYPATH)    # 0x0004: HKCU Registry KeyPath
                    self.assertEqual(attrs & 0x0080, 0)                        # NOT NeverOverwrite: updates target on INSTALLDIR move
                    self.assertEqual(bool(attrs & msi.COMPONENT_64BIT), bool(msilib.AMD64))
                    self.assertEqual(cond, msi.DESKTOP_SHORTCUT_CONDITION)
                    self.assertEqual(keypath, msi.DESKTOP_SHORTCUT_KEY_ID)

                    # FeatureComponents links the component to Kit
                    self.assertIn(
                        ('Kit', msi.DESKTOP_SHORTCUT_COMPONENT),
                        self.rows(db, 'SELECT `Feature_`, `Component_` FROM `FeatureComponents`'),
                    )
                    # KeyPath Registry row is owned by PlayOnlineDesktop
                    self.assertEqual(
                        self.rows(
                            db,
                            "SELECT `Root`, `Key`, `Name`, `Value`, `Component_` FROM `Registry` "
                            f"WHERE `Registry` = '{msi.DESKTOP_SHORTCUT_KEY_ID}'",
                        ),
                        [('1', msi.DESKTOP_SHORTCUT_KEY, 'X4Online', '[INSTALLDIR]', msi.DESKTOP_SHORTCUT_COMPONENT)],
                    )
                    # PlayOnlineDesktop shortcut uses the Permanent component; Start menu shortcuts stay in INSTALLDIR
                    shortcut_comps = dict(self.rows(db, 'SELECT `Shortcut`, `Component_` FROM `Shortcut`'))
                    self.assertEqual(shortcut_comps['PlayOnlineDesktop'], msi.DESKTOP_SHORTCUT_COMPONENT)
                    for other_key in ('PlayProfileMenu', 'HelperMenu', 'HelperOnly', 'RemoveMenu', 'FixSteamMenu', 'InstalledWindow'):
                        self.assertEqual(shortcut_comps[other_key], 'INSTALLDIR', other_key)
                    # AppSearch runs before CostFinalize and RemoveExistingProducts so DESKTOP_SHORTCUT_EXISTS is known first
                    seq = numbers_of(db)
                    self.assertLess(seq['FindRelatedProducts'], seq['CostFinalize'])
                    self.assertLess(seq['AppSearch'], seq['CostFinalize'])
                    self.assertLess(seq['AppSearch'], seq['RemoveExistingProducts'])
                    self.assertLess(seq['RemoveExistingProducts'], seq['CreateShortcuts'])
                finally:
                    db.Close()
                    del db
            self.assertEqual(seen_guids, [msi.DESKTOP_SHORTCUT_COMPONENT_ID, msi.DESKTOP_SHORTCUT_COMPONENT_ID])

            # Component condition truth table:
            for props, expected in (
                ({}, True),                                                                       # fresh install
                ({'OLDPRODUCTS': '{OLD}', msi.DESKTOP_SHORTCUT_EXISTS: r"C:\Desktop\Silver's Multiplayer Mod.lnk"}, True),  # upgrade with icon
                ({'OLDPRODUCTS': '{OLD}'}, False),                                                # upgrade after user deleted icon
                ({msi.DESKTOP_SHORTCUT_EXISTS: r"C:\Desktop\Silver's Multiplayer Mod.lnk"}, True),               # fresh install with leftover icon
            ):
                self.assertIs(msi_condition_holds(msi.DESKTOP_SHORTCUT_CONDITION, props), expected, props)

    def test_windows_installer_accepts_schema_and_admin_extract(self):
        """Real Windows Installer validation: _Validation rules across all populated tables + silent msiexec /a extract
        into a temp folder (zero system registration, never touches %LOCALAPPDATA%\\X4 Online)."""
        with tempfile.TemporaryDirectory() as tmp:
            tmp = Path(tmp)
            fake_release_kit(tmp / 'kit')
            made = msi.build(tmp / 'kit', tmp / 'x4-online.msi', version='0.28.15')
            db = msilib.OpenDatabase(made['msi'], msilib.MSIDBOPEN_READONLY)
            try:
                val_map = {}
                for tbl, col, nullable, mn, mx in self.rows(
                        db, 'SELECT `Table`, `Column`, `Nullable`, `MinValue`, `MaxValue` FROM `_Validation`'):
                    val_map[(tbl, col)] = (nullable, int(mn) if mn else None, int(mx) if mx else None)
                for tbl in ('Dialog', 'Control', 'ControlEvent', 'ControlCondition', 'EventMapping',
                            'TextStyle', 'UIText', 'ActionText', 'Error', 'Property', 'CustomAction',
                            'RegLocator', 'DrLocator', 'AppSearch', 'Signature', 'Directory', 'Registry',
                            'Shortcut', 'RemoveFile', 'Feature', 'Component', 'File', 'Upgrade', 'LaunchCondition',
                            'InstallUISequence', 'InstallExecuteSequence', 'AdminUISequence'):
                    view = db.OpenView(f'SELECT * FROM `{tbl}`')
                    view.Execute(None)
                    ci = view.GetColumnInfo(msilib.MSICOLINFO_NAMES)
                    cols = [ci.GetString(i) for i in range(1, ci.GetFieldCount() + 1)]
                    while True:
                        rec = view.Fetch()
                        if rec is None:
                            break
                        for idx, col in enumerate(cols, 1):
                            rule = val_map.get((tbl, col))
                            if not rule:
                                continue
                            nullable, mn, mx = rule
                            sval = rec.GetString(idx)
                            if sval == '':
                                self.assertEqual(nullable, 'Y', f'{tbl}.{col} is NULL/empty')
                            elif mn is not None:
                                ival = rec.GetInteger(idx)
                                self.assertTrue(mn <= ival <= mx, f'{tbl}.{col}={ival} outside [{mn},{mx}]')
                    view.Close()
            finally:
                view = ci = rec = None
                db.Close()
                del db
            admin_dir = tmp / 'admin'
            done = subprocess.run(
                ['msiexec.exe', '/a', made['msi'], f'TARGETDIR={admin_dir}', '/qn'],
                capture_output=True, text=True, timeout=60,
            )
            self.assertEqual(done.returncode, 0, done.stdout + done.stderr)
            extracted = {p.name for p in admin_dir.rglob('*') if p.is_file()}
            self.assertIn('helper.pyw', extracted)
            self.assertIn('pythonw.exe', extracted)
            self.assertIn('release.json', extracted)

    def test_a_release_takes_its_version_number(self):
        with tempfile.TemporaryDirectory() as tmp:
            tmp = Path(tmp)
            manifest = fake_release_kit(tmp / 'kit')
            made = msi.build(tmp / 'kit', tmp / 'x4-online.msi', version='v0.23.0')
            self.assertEqual(made['version'], '0.23.0')
            db = msilib.OpenDatabase(made['msi'], msilib.MSIDBOPEN_READONLY)
            properties = dict(self.rows(db, 'SELECT `Property`, `Value` FROM `Property`'))
            self.assertEqual((properties['ProductVersion'], properties['UpgradeCode']), ('0.23.0', msi.RELEASE_UPGRADE_CODE))
            self.assertEqual(properties['ARPCOMMENTS'], "Silver's Multiplayer Mod 0.23.0, release " + manifest['release'])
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
                self.assertEqual(properties['ARPCOMMENTS'], f"Silver's Multiplayer Mod {version}, release " + manifest['release'])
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

    def test_an_experimental_release_gives_windows_numbers_alone(self):
        """0.29.9.9-experimental: Windows Installer refuses a ProductVersion with letters; the full name stands in the comments."""
        with tempfile.TemporaryDirectory() as tmp:
            tmp = Path(tmp)
            manifest = fake_release_kit(tmp / 'kit')
            made = msi.build(tmp / 'kit', tmp / 'x4-online.msi', version='0.29.9.9-experimental')
            db = msilib.OpenDatabase(made['msi'], msilib.MSIDBOPEN_READONLY)
            properties = dict(self.rows(db, 'SELECT `Property`, `Value` FROM `Property`'))
            self.assertEqual((made['version'], properties['ProductVersion']), ('0.29.9.9', '0.29.9.9'))
            self.assertEqual(properties['ARPCOMMENTS'], "Silver's Multiplayer Mod 0.29.9.9-experimental, release " + manifest['release'])
            del db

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
        self.assertIn('Software\\X4 Online\\InstallDir', script)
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
        self.assertEqual(msi.release_version('v0.29.9.9-experimental'), '0.29.9.9-experimental')
        self.assertEqual(msi.release_version('0.29.10-experimental2'), '0.29.10-experimental2')
        for bad in ('0.23', 'rk23', '0.23.0-beta', '256.0.0', '0.256.0', '0.0.65536', '', 'v',
                    '0.26.5.65536', '0.26.5.1.0', '0.26.5.', '0.26.5.1-pre1',
                    '0.29.9.9-', '0.29.9.9-Experimental', '0.29.9.9-experimental-2', '-experimental'):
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
