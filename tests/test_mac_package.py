"""tools/make_mac_package.py and tools/mac/*.command: the Mac (CrossOver) package (docs/MAC-CROSSOVER.md).

No Mac here: the scripts run under bash on Linux (WSL) against a FAKE CrossOver: a temporary HOME with
~/Applications/CrossOver.app whose `wine` records its arguments and acts out msiexec and the Wine check, and bottles
with a fake Steam and X4. On Windows only the package and `bash -n` run. Nothing here says CrossOver behaves so."""
import hashlib
import importlib.util
import os
from pathlib import Path
import shutil
import stat
import subprocess
import sys
import tempfile
import unittest
import zipfile

ROOT = Path(__file__).resolve().parents[1]
spec = importlib.util.spec_from_file_location('make_mac_package', ROOT / 'tools' / 'make_mac_package.py')
package = importlib.util.module_from_spec(spec)
spec.loader.exec_module(package)
package.msi_files = lambda msi: {'helper.pyw', 'wineplat.py'}   # a fake installer has no File table to read
package.build.__defaults__ = (None, package.msi_files)
sys.path.insert(0, str(ROOT / 'src'))
from lockstep.launcher import shop  # noqa: E402
from lockstep.launcher.x4_builds import BUILDS  # noqa: E402

POSIX = os.name == 'posix'
VERSION = '0.26.5.3'
FAKE_X4 = b'MZ fake X4.exe for the package tests'


def fake_msi(folder, name=f'X4-Online-{VERSION}-windows.msi', body=b'fake installer'):
    path = Path(folder) / name
    path.write_bytes(package.MSI_MAGIC + body)
    return path


def bash():
    """A bash for `bash -n`: the system's off Windows; Git's on Windows (never WSL's bash.exe from System32)."""
    if POSIX:
        return shutil.which('bash')
    git = Path(r'C:\Program Files\Git\bin\bash.exe')
    return str(git) if git.is_file() else None


class Package(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.root = Path(self.tmp.name)

    def tearDown(self):
        self.tmp.cleanup()

    def test_zip_holds_the_installer_unchanged_and_filled_executable_scripts(self):
        msi = fake_msi(self.root)
        target, values = package.build(msi, self.root / 'dist')
        self.assertEqual(target.name, f'X4-Online-{VERSION}-mac-crossover.zip')
        folder = f'X4-Online-{VERSION}-mac-crossover/'
        with zipfile.ZipFile(target) as z:
            names = z.namelist()
            self.assertEqual(sorted(names), sorted(folder + n for n in (
                'install-crossover.command', 'uninstall-crossover.command', 'MAC-CROSSOVER.md', f'X4-Online-{VERSION}-windows.msi')))
            self.assertEqual(z.read(folder + f'X4-Online-{VERSION}-windows.msi'), msi.read_bytes())
            script = z.read(folder + 'install-crossover.command').decode('utf-8')
            for info in z.infolist():
                mode = info.external_attr >> 16
                self.assertEqual(mode & 0o777, 0o755 if info.filename.endswith('.command') else 0o644, info.filename)
            self.assertNotIn('\r', script)
        self.assertIn(f"MSI_SHA256='{hashlib.sha256(msi.read_bytes()).hexdigest()}'", script)
        self.assertIn(f"MSI_NAME='X4-Online-{VERSION}-windows.msi'", script)
        self.assertIn(f"VERSION='{VERSION}'", script)
        for build in BUILDS:   # the script finds X4 in Steam's folders only: GOG's X4 is played on Windows
            (self.assertIn if shop.of_build(build) == shop.STEAM else self.assertNotIn)(build['sha256'], script)
        self.assertNotRegex(script, package.PLACEHOLDER)
        self.assertEqual(values['MSI_SHA256'], hashlib.sha256(msi.read_bytes()).hexdigest())

    def test_reproducible(self):
        msi = fake_msi(self.root)
        first = package.build(msi, self.root / 'a')[0].read_bytes()
        second = package.build(msi, self.root / 'b')[0].read_bytes()
        self.assertEqual(first, second)

    def test_the_version_out_of_the_installers_name(self):
        """The owner, 1 Jan: the installer's name says 'windows'. One of an older release is taken still, and gets the new name."""
        for version in (VERSION, '0.30.0', '0.26.6-pre1'):
            for name in (f'X4-Online-{version}-windows.msi', f'X4-Online-{version}.msi'):
                self.assertEqual(package.version_of(Path(name)), version, name)
        for name in ('X4-Online-0.30.0-linux.msi', 'X4-Online-windows.msi', 'X4-Online-0.30.0-windows-windows.msi'):
            with self.assertRaises(SystemExit, msg=name):
                package.version_of(Path(name))
        _, values = package.build(fake_msi(self.root, f'X4-Online-{VERSION}.msi'), self.root / 'dist')
        self.assertEqual(values['MSI_NAME'], f'X4-Online-{VERSION}-windows.msi')

    def test_refusals(self):
        bad = self.root / f'X4-Online-{VERSION}-windows.msi'
        bad.write_bytes(b'PK not an msi')
        with self.assertRaises(SystemExit):
            package.build(bad, self.root / 'dist')
        odd = fake_msi(self.root, 'setup.msi')
        with self.assertRaises(SystemExit):
            package.build(odd, self.root / 'dist')
        self.assertEqual(package.build(odd, self.root / 'dist', version='v0.26.6-pre1')[0].name,
                         'X4-Online-0.26.6-pre1-mac-crossover.zip')
        self.assertEqual(package.version_of(odd, 'v0.29.9.9-experimental'), '0.29.9.9-experimental')
        with self.assertRaises(SystemExit):
            package.version_of(odd, 'latest')
        with self.assertRaises(SystemExit):
            package.filled('a @UNKNOWN@ b', {})
        with self.assertRaises(SystemExit):   # an installer from before the Mac support
            package.build(fake_msi(self.root), self.root / 'dist', files=lambda msi: {'helper.pyw', 'steamplay.py'})

    @unittest.skipUnless(bash(), 'no bash')
    def test_scripts_parse(self):
        for script in package.SCRIPTS:
            text = (ROOT / 'tools' / 'mac' / script).read_bytes().replace(b'\r\n', b'\n')   # as the package has it
            done = subprocess.run([bash(), '-n'], input=text, capture_output=True)
            self.assertEqual(done.returncode, 0, done.stderr)

    @unittest.skipUnless(shutil.which('shellcheck'), 'no shellcheck')
    def test_shellcheck(self):
        for script in package.SCRIPTS:
            done = subprocess.run(['shellcheck', '-S', 'error', '-s', 'bash', str(ROOT / 'tools' / 'mac' / script)],
                                  capture_output=True, text=True)
            self.assertEqual(done.returncode, 0, done.stdout)


FAKE_WINE = r'''#!/bin/bash
# a fake CrossOver wine: records its arguments, acts out msiexec and the mod's Wine check
line=''
for a in "$@"; do line="$line|$a"; done
printf '%s\n' "${line#|}" >>"$HOME/wine-calls.log"
bottle=''
if [ "$1" = --bottle ]; then bottle=$2; shift 2; fi
dir="$HOME/Library/Application Support/CrossOver/Bottles/$bottle"
kit="$dir/drive_c/users/crossover/AppData/Local/X4 Online"
case "$1" in
    msiexec)
        case "$2" in
            /i) [ "${FAKE_MSI_CODE:-0}" = 0 ] || exit "$FAKE_MSI_CODE"
                mkdir -p "$kit/python"; : >"$kit/helper.pyw"; : >"$kit/python/python.exe"
                printf 'installed\n' >"$dir/drive_c/x4online-setup/install.log"; exit 0 ;;
            /x) rm -rf "$kit"; exit 0 ;;
        esac ;;
    *'\python\python.exe')
        if [ "${FAKE_SELFTEST:-ok}" = fail ]; then printf 'OK platform: wine 11.0\r\nFAIL view: no reparse points\r\n'; exit 1; fi
        printf 'OK platform: wine 11.0\r\nOK view: made\r\nOK processes: 9\r\n'; exit 0 ;;
esac
exit 0
'''


@unittest.skipUnless(POSIX and shutil.which('bash'), 'the Mac scripts run under bash (Linux / WSL here)')
class FakeCrossOver(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.home = Path(self.tmp.name) / 'home'
        self.home.mkdir()
        wine = self.home / 'Applications/CrossOver.app/Contents/SharedSupport/CrossOver/bin/wine'
        wine.parent.mkdir(parents=True)
        wine.write_text(FAKE_WINE)
        wine.chmod(0o755)
        self.wine = wine
        self.bottles = self.home / 'Library/Application Support/CrossOver/Bottles'
        msi = fake_msi(Path(self.tmp.name))
        target, self.values = package.build(msi, Path(self.tmp.name) / 'dist')
        with zipfile.ZipFile(target) as z:
            z.extractall(Path(self.tmp.name) / 'unpacked')
        self.folder = Path(self.tmp.name) / 'unpacked' / f'X4-Online-{VERSION}-mac-crossover'
        for script in package.SCRIPTS:
            (self.folder / script).chmod(0o755)

    def tearDown(self):
        self.tmp.cleanup()

    def bottle(self, name, library=None, x4=FAKE_X4):
        """A bottle with Steam; X4 in Steam's own library, or in `library` (a Windows path through a drive link)."""
        b = self.bottles / name
        steam = b / 'drive_c/Program Files (x86)/Steam'
        (steam / 'steamapps').mkdir(parents=True)
        (b / 'drive_c/users/crossover').mkdir(parents=True)
        (b / 'dosdevices').mkdir()
        os.symlink('../drive_c', b / 'dosdevices/c:')
        os.symlink('/', b / 'dosdevices/z:')
        rows = ['"libraryfolders"', '{', '\t"0"', '\t{', '\t\t"path"\t\t"C:\\\\Program Files (x86)\\\\Steam"', '\t}']
        if x4 is not None and library is None:
            game = steam / 'steamapps/common/X4 Foundations'
            game.mkdir(parents=True)
            (game / 'X4.exe').write_bytes(x4)
        elif x4 is not None:
            letter, unix = library
            os.symlink(str(unix), b / f'dosdevices/{letter.lower()}:')
            game = Path(unix) / 'SteamLibrary/steamapps/common/X4 Foundations'
            game.mkdir(parents=True)
            (game / 'X4.exe').write_bytes(x4)
            rows += ['\t"1"', '\t{', f'\t\t"path"\t\t"{letter}:\\\\SteamLibrary"', '\t}']
        (steam / 'steamapps/libraryfolders.vdf').write_text('\n'.join(rows + ['}']) + '\n')
        return b

    def run_script(self, script, *args, env=None):
        environ = {'HOME': str(self.home), 'PATH': os.environ['PATH'], 'X4ONLINE_STEAM_WAIT': '0', **(env or {})}
        return subprocess.run(['bash', str(self.folder / script), *args], capture_output=True, text=True,
                              env=environ, timeout=300)

    def calls(self):
        path = self.home / 'wine-calls.log'
        return [line.split('|') for line in path.read_text().splitlines()] if path.is_file() else []

    def test_install_play_uninstall(self):
        bottle = self.bottle('Steam')
        done = self.run_script('install-crossover.command')
        self.assertEqual(done.returncode, 0, done.stdout + done.stderr)
        self.assertIn('Bottle:     Steam', done.stdout)
        self.assertIn('X4.exe:     NOT a build', done.stdout)   # the fake X4.exe
        msi = f'X4-Online-{VERSION}-windows.msi'
        self.assertEqual((bottle / 'drive_c/x4online-setup' / msi).read_bytes(), (self.folder / msi).read_bytes())
        calls = self.calls()
        self.assertEqual(calls[0], ['--bottle', 'Steam', 'msiexec', '/i', f'C:\\x4online-setup\\{msi}', '/qn', '/l*v',
                                    'C:\\x4online-setup\\install.log'])
        kit_win = 'C:\\users\\crossover\\AppData\\Local\\X4 Online'
        self.assertEqual(calls[1][:4], ['--bottle', 'Steam', kit_win + '\\python\\python.exe', '-c'])
        self.assertEqual(calls[1][-1], 'selftest')
        self.assertIn('OK view: made', (self.home / 'Library/Logs/X4 Online/selftest.txt').read_text())
        launcher = self.home / "Desktop/Silver's Multiplayer Mod.command"
        self.assertTrue(launcher.stat().st_mode & stat.S_IXUSR)
        record = (self.home / 'Library/Application Support/X4 Online/installed.txt').read_text()
        self.assertIn('bottle=Steam\n', record)
        # the Desktop launcher: Steam started in the bottle (no steam.exe runs here), then the helper's --play
        played = subprocess.run(['bash', str(launcher)], capture_output=True, text=True, timeout=120,
                                env={'HOME': str(self.home), 'PATH': os.environ['PATH'], 'X4ONLINE_STEAM_WAIT': '0'})
        self.assertEqual(played.returncode, 0, played.stdout + played.stderr)
        calls = self.calls()
        self.assertEqual(calls[-2], ['--bottle', 'Steam', 'C:\\Program Files (x86)\\Steam\\steam.exe'])
        self.assertEqual(calls[-1], ['--bottle', 'Steam', kit_win + '\\python\\pythonw.exe', kit_win + '\\helper.pyw',
                                     '--play'])
        # an update stops the installed helper first
        again = self.run_script('install-crossover.command', '--no-selftest')
        self.assertEqual(again.returncode, 0, again.stdout + again.stderr)
        stops = [c for c in self.calls() if c[-1] == '--stop']
        self.assertEqual(stops, [['--bottle', 'Steam', kit_win + '\\python\\pythonw.exe', kit_win + '\\helper.pyw', '--stop']])
        # removal
        gone = self.run_script('uninstall-crossover.command')
        self.assertEqual(gone.returncode, 0, gone.stdout + gone.stderr)
        self.assertEqual(self.calls()[-1][2:4], ['msiexec', '/x'])
        self.assertFalse(launcher.exists())
        self.assertFalse((bottle / 'drive_c/x4online-setup').exists())
        self.assertFalse((self.home / 'Library/Application Support/X4 Online').exists())
        self.assertTrue((self.home / 'Library/Logs/X4 Online/selftest.txt').is_file())   # kept without --purge
        self.assertTrue((bottle / 'drive_c/Program Files (x86)/Steam/steamapps/common/X4 Foundations/X4.exe').is_file())
        self.assertEqual(self.run_script('uninstall-crossover.command').returncode, 20)

    def test_x4_build_known_and_library_on_another_drive(self):
        external = Path(self.tmp.name) / 'Volumes' / 'Games Disk'
        external.mkdir(parents=True)
        self.bottle('Steam', library=('D', external), x4=b'x')
        self.bottle('Other', x4=None)
        real = BUILDS[0]['sha256']
        script = self.folder / 'install-crossover.command'
        script.write_text(script.read_text().replace(real, hashlib.sha256(b'x').hexdigest()))
        done = self.run_script('install-crossover.command', '--no-selftest', '--no-launcher')
        self.assertEqual(done.returncode, 0, done.stdout + done.stderr)
        self.assertIn(str(external / 'SteamLibrary/steamapps/common/X4 Foundations'), done.stdout)
        self.assertIn('X4.exe:     a build the mod plays', done.stdout)
        self.assertFalse((self.home / "Desktop/Silver's Multiplayer Mod.command").exists())

    def test_choices_and_refusals(self):
        self.assertEqual(self.run_script('install-crossover.command').returncode, 11)   # no bottles folder
        self.bottle('Empty', x4=None)
        self.assertEqual(self.run_script('install-crossover.command').returncode, 12)
        self.bottle('Steam')
        self.bottle('Steam 2')
        two = self.run_script('install-crossover.command', '--no-selftest')
        self.assertEqual(two.returncode, 13, two.stdout)
        self.assertIn('Steam 2', two.stdout)
        self.assertEqual(self.run_script('install-crossover.command', '--bottle', 'Nope').returncode, 12)
        one = self.run_script('install-crossover.command', '--bottle', 'Steam 2', '--no-selftest')
        self.assertEqual(one.returncode, 0, one.stdout + one.stderr)
        self.assertTrue((self.bottles / 'Steam 2/drive_c/x4online-setup').is_dir())
        self.assertEqual(self.run_script('install-crossover.command', '--bottle', 'Steam', '--nope').returncode, 2)
        msi = self.folder / f'X4-Online-{VERSION}-windows.msi'
        msi.write_bytes(msi.read_bytes() + b'changed')
        self.assertEqual(self.run_script('install-crossover.command', '--bottle', 'Steam').returncode, 14)
        msi.unlink()
        self.assertEqual(self.run_script('install-crossover.command', '--bottle', 'Steam').returncode, 14)
        shutil.rmtree(self.home / 'Applications')
        self.assertEqual(self.run_script('install-crossover.command', '--bottle', 'Steam').returncode, 10)

    def test_installer_failure_and_failed_wine_check(self):
        self.bottle('Steam')
        failed = self.run_script('install-crossover.command', env={'FAKE_MSI_CODE': '1603'})
        self.assertEqual(failed.returncode, 15, failed.stdout)
        self.assertIn('the installer ended with code', failed.stdout)
        warned = self.run_script('install-crossover.command', env={'FAKE_SELFTEST': 'fail'})
        self.assertEqual(warned.returncode, 17, warned.stdout)
        self.assertIn('FAIL view', warned.stdout)
        self.assertTrue((self.home / "Desktop/Silver's Multiplayer Mod.command").exists())   # installed all the same


if __name__ == '__main__':
    unittest.main()
