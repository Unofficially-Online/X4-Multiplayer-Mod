"""tools/make_server_package.py: the server package made of a release kit. A dummy kit and dummy libraries, a pretended CrossOver
and a pretended Python for the two shell starters: no X4, no Wine, no Mac."""
import importlib.util
import json
import os
import re
import shutil
import subprocess
import tarfile
import tempfile
import time
import unittest
import zipfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]


def load(name):
    spec = importlib.util.spec_from_file_location(name, ROOT / 'tools' / (name + '.py'))
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


server_package = load('make_server_package')
release_kit = server_package.release_kit


class ServerPackage(unittest.TestCase):
    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.root = Path(folder.name)
        self.kit, self.cards = self.root / 'kit', self.root / 'cards'
        for name, data in (('native/x4lan_gate_64.dll', b'MZ gate'), ('python/python.exe', b'MZ'), ('helper.pyw', b'x'),
                           ('second.pyw', b'x'), ('steam-menu/content.xml', b'<c/>'), ('KIT.txt', b'k'), ('VERIFY.cmd', b'v'),
                           ('master.json', b'{"url": "https://master.example.org"}'), ('repo/tools/x4ls.py', b'the players\'')):
            (self.kit / name).parent.mkdir(parents=True, exist_ok=True)
            (self.kit / name).write_bytes(data)
        self.release = release_kit.release_of('c0ffee' * 6 + 'abcd', 'ab' * 32, '2026-12-30T12:00:00Z', '0.29.7')
        release_kit.write_json(self.kit / 'release.json', self.release)
        release_kit.write_json(self.kit / release_kit.MANIFEST, {'schema': release_kit.SCHEMA, **self.release,
                                                                 'files': release_kit.playtest_kit.tree(self.kit)})
        self.cards.mkdir()
        for name in server_package.NO_CARD:
            (self.cards / name).write_bytes(b'MZ ' + name.encode())

    def export(self, out, root=None, exclude=()):
        (out / 'tools').mkdir(parents=True)
        (out / 'tools' / 'x4ls.py').write_text('the server\'s')
        return 'beef' * 10

    def build(self, changes=()):
        return server_package.build(self.kit, self.cards, self.root / 'out', 'test 1', changes=lambda *a: list(changes),
                                    export=self.export)

    def test_the_library_and_the_release_id_are_the_players(self):
        package, manifest = self.build()
        app = package / 'app'
        release = json.loads((app / 'release.json').read_text(encoding='utf-8'))
        self.assertEqual({k: release[k] for k in self.release}, self.release)
        self.assertEqual(release['server'], {'label': 'test 1', 'commit': 'beef' * 10})
        for name in ('native/x4lan_gate_64.dll', 'master.json', 'python/python.exe'):
            self.assertEqual((app / name).read_bytes(), (self.kit / name).read_bytes())
        self.assertEqual((app / 'repo/tools/x4ls.py').read_text(), 'the server\'s')
        self.assertTrue((app / 'native/no-card/vulkan-1.dll').is_file())
        self.assertFalse(any((app / name).exists() for name in server_package.HELPER))
        self.assertEqual(release_kit.verify(app)[1], [])

    def test_the_starters_and_the_guide(self):
        package, _ = self.build()
        here = {p.name for p in package.iterdir()}
        self.assertEqual(here, {'app', 'GUIDE.txt', 'START SERVER.cmd', 'STOP SERVER.cmd', 'FRESH START.cmd', 'SETTINGS.cmd',
                                'NEW GAME.cmd', 'server.sh', 'server-mac.command'})
        for path in package.iterdir():
            if path.is_file():
                data = path.read_bytes()
                self.assertIsNone(re.search(rb'@[A-Z]+@', data), path.name)
                self.assertEqual(data.count(b'\r\n'), 0 if path.suffix in ('.sh', '.command') else data.count(b'\n'), path.name)
        self.assertIn('0.29.7', (package / 'GUIDE.txt').read_text(encoding='utf-8'))
        self.assertLessEqual(len((package / 'GUIDE.txt').read_text(encoding='utf-8').splitlines()), 60)   # one page

    def test_refused(self):
        with self.assertRaisesRegex(SystemExit, 'src/native/a.h'):
            self.build(changes=['src/native/a.h'])
        self.assertFalse((self.root / 'out').exists())
        (self.kit / 'native/x4lan_gate_64.dll').write_bytes(b'MZ another')
        with self.assertRaisesRegex(SystemExit, 'not a complete release kit'):
            self.build()

    def test_packed(self):
        package, _ = self.build()
        server_package.pack_zip(package, self.root / 'p.zip')
        server_package.pack_tar(package, self.root / 'p.tar.gz')
        with zipfile.ZipFile(self.root / 'p.zip') as z, tarfile.open(self.root / 'p.tar.gz') as t:
            names = set(z.namelist())
            self.assertIn('X4-Online-Server/GUIDE.txt', names)
            self.assertEqual(names, {m.name for m in t.getmembers() if m.isfile()})
            for member in t.getmembers():
                if member.name.endswith(('.sh', '.command')):
                    self.assertEqual(member.mode, 0o755)

    # ---- the two shell starters ----
    def program(self, path):
        """A program that writes down its words and what its environment tells Wine."""
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text('#!/bin/sh\nfor w in "$@"; do printf "%s\\n" "$w"; done > "$SAID"\n'
                        'echo "wine=${WINEDLLOVERRIDES:-} platform=${X4ONLINE_PLATFORM:-} home=${X4ONLINE_HOME:-}" >> "$SAID"\n')
        path.chmod(0o755)
        return path

    def run_script(self, package, name, *words, **environ):
        said = self.root / 'said.txt'
        said.unlink(missing_ok=True)
        env = {**{k: v for k, v in os.environ.items() if not k.startswith(('WINE', 'X4'))}, 'SAID': str(said), **environ}
        done = subprocess.run(['bash', str(package / name), *words], env=env, capture_output=True, text=True, timeout=60)
        return done, said.read_text().splitlines() if said.exists() else []

    @unittest.skipIf(os.name == 'nt', 'shell scripts of Linux and macOS')
    def test_the_linux_starter(self):
        package, _ = self.build()
        python = self.program(self.root / 'python')
        for word, last in ((), 'server-start'), (('stop',), '--stop'), (('fresh',), '--fresh'):
            done, said = self.run_script(package, 'server.sh', *word, X4ONLINE_PYTHON=str(python), DISPLAY=':5')
            self.assertEqual(done.returncode, 0, done.stderr)
            self.assertEqual((said[:2], said[-2]), (['-s', str(package / 'app/repo/tools/x4ls.py')], last))
            self.assertEqual(said[-1], f'wine= platform=linux-proton home={package / "home"}')
        self.assertEqual(self.run_script(package, 'server.sh', 'nonsense', X4ONLINE_PYTHON=str(python))[0].returncode, 2)

    @unittest.skipUnless(Path('/proc/self/comm').exists(), 'the screen in memory: Linux')
    def test_the_screen_in_memory_goes_with_the_server(self):
        package, _ = self.build()
        python, tools = self.program(self.root / 'python'), self.root / 'bin'
        tools.mkdir()
        (tools / 'Xvfb').write_text(f'#!{shutil.which("sh")}\necho "$1" >> "{self.root}/screens"\nwhile :; do sleep 0.2; done\n')
        (tools / 'Xvfb').chmod(0o755)
        there = {'X4ONLINE_PYTHON': str(python), 'DISPLAY': '', 'PATH': f'{tools}:{os.environ["PATH"]}'}
        kept = package / 'home/screen'
        for _ in range(2):   # the second start finds it
            self.assertEqual(self.run_script(package, 'server.sh', **there)[0].returncode, 0)
        number, process = kept.read_text().split()
        self.addCleanup(subprocess.run, ['kill', process], stderr=subprocess.DEVNULL)
        self.assertEqual((self.root / 'screens').read_text().split(), [':' + number])
        self.assertEqual(self.run_script(package, 'server.sh', 'stop', **there)[0].returncode, 0)
        self.assertFalse(kept.exists())
        for _ in range(50):
            if not Path('/proc', process).exists() or Path('/proc', process, 'stat').read_text().split()[2] == 'Z':
                break
            time.sleep(0.1)
        else:
            self.fail('the screen still runs')

    @unittest.skipIf(os.name == 'nt', 'shell scripts of Linux and macOS')
    def test_the_mac_starter(self):
        package, _ = self.build()
        app, bottles = self.root / 'CrossOver.app', self.root / 'Bottles'
        self.program(app / 'Contents/SharedSupport/CrossOver/bin/wine')
        there = {'X4ONLINE_CROSSOVER': str(app), 'X4ONLINE_BOTTLES': str(bottles)}
        (bottles / 'Empty/drive_c').mkdir(parents=True)
        self.assertEqual(self.run_script(package, 'server-mac.command', **there)[0].returncode, 12)
        steam = bottles / 'My Steam/drive_c/Program Files (x86)/Steam/steamapps/common/X4 Foundations'
        steam.mkdir(parents=True)
        (steam / 'X4.exe').write_bytes(b'MZ')
        done, said = self.run_script(package, 'server-mac.command', **there)
        self.assertEqual(done.returncode, 0, done.stderr)
        self.assertEqual(said, ['--bottle', 'My Steam', 'C:\\X4-Online-Server\\app\\python\\python.exe', '-s',
                                'C:\\X4-Online-Server\\app\\repo\\tools\\x4ls.py', 'server-start',
                                'wine=vulkan-1=n,b platform= home='])
        inside = bottles / 'My Steam/drive_c/X4-Online-Server/app'
        self.assertEqual(release_kit.verify(inside)[1], [])
        (inside / 'repo/.local').mkdir()   # the game it keeps: a second start leaves it alone
        (inside / 'repo/.local/kept').write_text('save')
        self.assertEqual(self.run_script(package, 'server-mac.command', 'stop', **there)[1][-2], '--stop')
        self.assertTrue((inside / 'repo/.local/kept').is_file())
        (bottles / 'Two/drive_c/GOG Games/X4').mkdir(parents=True)
        (bottles / 'Two/drive_c/GOG Games/X4/X4.exe').write_bytes(b'MZ')
        self.assertEqual(self.run_script(package, 'server-mac.command', **there)[0].returncode, 13)
        self.assertEqual(self.run_script(package, 'server-mac.command', '--bottle', 'Two', **there)[1][1], 'Two')

    @unittest.skipIf(os.name == 'nt', 'shell scripts of Linux and macOS')
    def test_a_mac_stays_awake_while_the_server_runs(self):
        package, _ = self.build()
        app, bottles, tools = self.root / 'CrossOver.app', self.root / 'Bottles', self.root / 'bin'
        self.program(app / 'Contents/SharedSupport/CrossOver/bin/wine')
        steam = bottles / 'One/drive_c/Program Files (x86)/Steam/steamapps/common/X4 Foundations'
        steam.mkdir(parents=True)
        (steam / 'X4.exe').write_bytes(b'MZ')
        tools.mkdir()
        (tools / 'caffeinate').write_text(f'#!/bin/sh\necho "$1,$X4MP_SERVER_AWAKE" >> "{self.root}/awake"\nshift\nexec "$@"\n')   # as the Mac's own
        (tools / 'caffeinate').chmod(0o755)
        there = {'X4ONLINE_CROSSOVER': str(app), 'X4ONLINE_BOTTLES': str(bottles), 'PATH': f'{tools}:{os.environ["PATH"]}'}
        for words, more, asked in (('start', {}, 1), ('fresh', {}, 2), ('stop', {}, 2), ('start', {'X4MP_SERVER_AWAKE': '0'}, 2)):
            with self.subTest(words=words, more=more):
                done, said = self.run_script(package, 'server-mac.command', words, **there, **more)
                self.assertEqual(done.returncode, 0, done.stderr)
                self.assertIn('server-start', said)
                self.assertEqual((self.root / 'awake').read_text().split(), ['-i,outside'] * asked)


if __name__ == '__main__':
    unittest.main()
