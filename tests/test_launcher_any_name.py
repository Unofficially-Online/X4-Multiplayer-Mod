"""A player, a save or a folder of any name (27 Dec: a player whose Steam name holds an emoji could not host: the
launcher printed the name to a console whose code page has no such letter, and UnicodeEncodeError ended the start).
Each case runs a process of its own whose console is cp1252, gbk or cp437, as Windows gives them. Made-up names only."""
import ast
import io
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest
from unittest import mock

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / 'src'))

from lockstep.launcher import console, landisco, lobby, netlobby, playername  # noqa: E402

LAUNCHER = ROOT / 'src' / 'lockstep' / 'launcher'
CODECS = ('cp1252', 'gbk', 'cp437')
NAME = 'Test\U0001f680\u0141\u6d4b\u0416'   # a rocket, and a letter each of the three code pages lacks
HEAD = f'import sys; sys.path.insert(0, {str(ROOT / "src")!r}); NAME = {ascii(NAME)}\n'


def child(code, codec, *args):
    """The code in a Python of its own whose console has the code page `codec`, strict as Windows gives it."""
    env = dict(os.environ, PYTHONIOENCODING=codec + ':strict', PYTHONUTF8='0', PYTHONDONTWRITEBYTECODE='1')
    return subprocess.run([sys.executable, '-c', HEAD + code, *map(str, args)], env=env, capture_output=True, timeout=120)


class Folder(unittest.TestCase):
    def setUp(self):
        box = tempfile.TemporaryDirectory()
        self.addCleanup(box.cleanup)
        self.dir = Path(box.name)


class AnyConsole(Folder):
    def ends_well(self, done, codec):
        self.assertEqual(done.returncode, 0, f'{codec}: {done.stderr.decode("ascii", "replace")[-600:]}')

    def test_the_hosts_and_the_joiners_first_line_with_their_name(self):
        """What HostJob.run and JoinJob.run write first (netplay log_identity), through the log they write it with."""
        code = ('from pathlib import Path\nfrom types import SimpleNamespace\n'
                'from lockstep.launcher import netlobby, netplay, progress\n'
                'log = progress.logger(netlobby.run_log(Path(sys.argv[1]), print))\n'
                'flow = SimpleNamespace(player_name=lambda: (NAME, "steam"), log=log)\n'
                'netplay.Flow.log_identity(flow, slot=1, role="host")\n'
                'netplay.Flow.log_identity(flow, role="join")\n'
                'log("the start goes on")\n')
        for codec in CODECS:
            run = self.dir / codec
            run.mkdir()
            self.ends_well(child(code, codec, run), codec)
            lines = (run / 'launcher.log').read_text(encoding='utf-8').splitlines()
            self.assertEqual(len(lines), 3, codec)
            self.assertIn(f'name={NAME} slot=1 role=host', lines[0])   # the file has the name whole
            self.assertIn(f'name={NAME} role=join', lines[1])
            self.assertIn('the start goes on', lines[2])

    def test_every_x4ls_command_prints_any_name(self):
        """x4ls itself (tools/x4ls.py, what the installed start and Steam's Play run): the letters the code page lacks
        come as their codes."""
        code = ('import runpy\nfrom lockstep.launcher import savedgames\n'
                'row = dict.fromkeys(("id", "date", "save", "names", "mode", "start", "played", "saves"), "-")\n'
                'savedgames.page_rows = lambda *a, **k: [dict(row, name=NAME, players=2, list=[], game="g")]\n'
                f'sys.argv = ["x4ls", "saved-games", "--runs", sys.argv[1]]\nrunpy.run_path({str(ROOT / "tools" / "x4ls.py")!r}, run_name="__main__")\n')
        for codec in CODECS:
            done = child(code, codec, self.dir)
            self.ends_well(done, codec)
            self.assertIn(b'Test\\U0001f680', done.stdout, codec)
        self.assertIn('\u6d4b'.encode('gbk'), child(code, 'gbk', self.dir).stdout)   # what it has stays a letter

    def test_the_guard_alone_and_a_second_time(self):
        code = ('from lockstep.launcher import console\nconsole.guard()\nfirst = sys.stdout\nconsole.guard()\n'
                'assert sys.stdout is first\nprint(NAME)\nprint(NAME, file=sys.stderr)\nsys.stdout.reconfigure(line_buffering=True)\n')
        for codec in CODECS:
            self.ends_well(child(code, codec), codec)

    def test_a_closed_pipe_ends_nothing(self):
        code = ('import os\nfrom lockstep.launcher import console\nconsole.guard()\nos.close(1)\n'
                'print(NAME, flush=True)\nprint("on")\nopen(sys.argv[1], "x").close()\n')
        self.ends_well(child(code, 'cp1252', self.dir / 'went on'), 'cp1252')
        self.assertTrue((self.dir / 'went on').is_file())


class Guard(Folder):
    def test_without_a_console_there_is_nothing_to_guard(self):   # pythonw: the helper and the icon
        with mock.patch.object(sys, 'stdout', None), mock.patch.object(sys, 'stderr', None):
            console.guard()
            self.assertIsNone(sys.stdout)

    def test_a_stand_in_keeps_its_own_ways(self):
        out = io.StringIO()
        with mock.patch.object(sys, 'stdout', out), mock.patch.object(sys, 'stderr', io.StringIO()):
            console.guard()
            print(NAME)
            self.assertFalse(hasattr(sys.stdout, 'reconfigure'))
            self.assertEqual(sys.stdout.getvalue(), NAME + '\n')

    def test_a_strict_stream_gets_the_codes(self):
        raw = io.BytesIO()
        out = console.Guarded(io.TextIOWrapper(raw, encoding='cp437', errors='strict'))
        out.write('a\U0001f680b')
        out.flush()
        self.assertEqual(raw.getvalue(), b'a\\U0001f680b')

    def test_the_file_has_the_line_when_the_printer_fails(self):
        for trouble in (OSError(28, 'no room'), ValueError('closed'), UnicodeEncodeError('gbk', NAME, 0, 1, 'x')):
            said = []

            def printer(text):
                said.append(text)
                raise trouble
            for make in (netlobby.run_log, lambda run, p: console.kept(run / 'launcher.log', p)):
                make(self.dir, printer)(f'player {NAME}')
            self.assertEqual(len(said), 2)
        lines = (self.dir / 'launcher.log').read_text(encoding='utf-8').splitlines()
        self.assertEqual(len(lines), 6)
        self.assertTrue(all(line.endswith(f'player {NAME}') for line in lines))

    def test_the_printer_has_the_line_when_the_file_fails(self):
        said = []
        netlobby.run_log(self.dir / 'gone', said.append)('still here')
        self.assertEqual(said, ['still here'])

    def test_half_a_character_of_a_files_name(self):   # a Windows file name may hold one; UTF-8 has none
        netlobby.run_log(self.dir, lambda text: None)('save \ud83d.xml')
        self.assertIn('save \\ud83d.xml', (self.dir / 'launcher.log').read_text(encoding='utf-8'))

    def test_every_program_of_the_launcher_guards_its_output(self):
        """The entries a player's PC starts, and none forgets it (source only)."""
        for path, name in ((LAUNCHER / '__main__.py', 'main'), (LAUNCHER / 'steamplay.py', 'main'),
                           (LAUNCHER / 'steamplay.py', 'second'), (LAUNCHER / 'linuxplat.py', 'main'),
                           (LAUNCHER / 'wineplat.py', 'main')):
            tree = ast.parse(path.read_text(encoding='utf-8'))
            entry = next(n for n in tree.body if isinstance(n, ast.FunctionDef) and n.name == name)
            self.assertIn('console.guard()', [ast.unparse(n) for n in ast.walk(entry) if isinstance(n, ast.Call)], (path.name, name))
        self.assertIn('console.guard()', (ROOT / 'tools' / 'build_play_overlay.py').read_text(encoding='utf-8'))


class TheNameOnItsWay(Folder):
    def test_to_x4_and_to_the_lan_list(self):
        name = playername.clean(NAME)
        self.assertEqual(name, NAME)
        lobby.write_atomic(self.dir / 'state.lua', lobby.state_text(1, 'lobby', (name,), player_name=name))
        self.assertIn(NAME.encode('utf-8'), (self.dir / 'state.lua').read_bytes())
        data = landisco.encode('0123456789ab-0123456789ab', None, name, 47001, 1, 2, ['192.168.0.2'])
        self.assertEqual(landisco.decode(data, '192.168.0.2')['name'], NAME)

class AnyFolder(Folder):
    def test_a_game_folder_of_any_name_gets_its_view(self):
        """A process whose own encoding is not UTF-8 (ASCII here, a code page on Windows): the view's marker file holds
        the game folder's path."""
        code = ('import os\nfrom pathlib import Path\nfrom lockstep.launcher import game\n'
                'folder = Path(sys.argv[1]) / os.fsdecode(NAME.encode("utf-8"))\nfolder.mkdir()\n'
                '(folder / "X4.exe").write_bytes(b"x")\nview = Path(sys.argv[1]) / "view"\n'
                'game.create_view(folder, view, log=lambda text: None)\n'
                'assert (view / game.MARKER).is_file() and (view / "X4.exe").is_file()\n')
        env = dict(os.environ, LC_ALL='C', PYTHONCOERCECLOCALE='0', PYTHONUTF8='0', PYTHONDONTWRITEBYTECODE='1')
        done = subprocess.run([sys.executable, '-c', HEAD + code, str(self.dir)], env=env, capture_output=True, timeout=120)
        self.assertEqual(done.returncode, 0, done.stderr.decode('ascii', 'replace')[-600:])

    def test_no_text_file_is_written_in_the_pcs_code_page(self):
        """Every write_text of the launcher names its encoding; json.dumps alone needs none (it is ASCII)."""
        found = []
        for path in sorted(LAUNCHER.glob('*.py')):
            for node in ast.walk(ast.parse(path.read_text(encoding='utf-8'))):
                if not (isinstance(node, ast.Call) and isinstance(node.func, ast.Attribute) and node.func.attr == 'write_text'):
                    continue
                if isinstance(node.func.value, ast.Name) and node.func.value.id == 'steamlib' or len(node.args) > 1:
                    continue
                text = ast.unparse(node.args[0]) if node.args else ''
                if any(k.arg == 'encoding' for k in node.keywords) or text.startswith('json.dumps(') and 'ensure_ascii' not in text:
                    continue
                found.append(f'{path.name}:{node.lineno}')
        self.assertEqual(found, [])


if __name__ == '__main__':
    unittest.main()
