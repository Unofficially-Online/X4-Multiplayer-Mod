"""A player's Windows in Japanese, Chinese or Korean (28 Dec, 0.29.3.1 to 0.29.5.4: nobody there could host a new game or
join one: check_gate_options.py read our probe in the PC's code page, and a long dash in it is no letter there). The files of
all five roads are made for real, X4's own part (the first save) aside: a new game, a friend before the start, Continue, a
Resync with its friend, a friend while the game runs. Each code page must give the very bytes utf-8 gives. They are made by
a copy of our sources whose every Lua text holds such a dash: ours are free of it since 27 Dec, the next one may not be."""
import ast
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
import unittest
import venv
from concurrent.futures import ThreadPoolExecutor

ROOT = Path(__file__).resolve().parents[1]
TESTS = Path(__file__).resolve().parent
CODE_PAGES = ('cp932', 'cp936', 'cp949', 'cp950', 'cp1252')
ROADS = ('new', 'friend', 'continue', 'continue_here', 'resync', 'resync_friend', 'late')
DASH = '\u2014'   # the four code pages cannot read its utf-8 bytes


def make_roads(folder):
    """The files of every road in folder; {road: 'made' or its error}. Runs in a Python of its own (roads_in)."""
    import contextlib
    import gzip
    import hashlib
    import io
    import traceback
    from unittest import mock
    sys.path[:0] = [str(ROOT / 'src'), str(ROOT / 'tools'), str(ROOT / 'tools/dev'), str(TESTS)]
    import test_launcher_milestone as kept
    import test_launcher_newsession as stock_game
    from lockstep.launcher import hotjoin, netkit, newsession, session
    folder = Path(folder)
    dll = folder / 'kit/native/x4lan_gate_64.dll'
    dll.parent.mkdir(parents=True)
    dll.write_bytes(b'gate')

    class Kit(netkit.Kit):
        sessions = folder / 'sessions'
    kit = Kit(folder / 'kit')
    save = folder / f'{kept.NAME}.xml.gz'
    save.write_bytes(gzip.compress(kept.save_text(2).encode(), mtime=0))
    first = dict(json.loads(json.dumps(kept.FIRST)), snapshot={'path': str(folder / 'new/session-save.xml.gz'),
                                                               'sha256': hashlib.sha256(save.read_bytes()).hexdigest(),
                                                               'bytes': save.stat().st_size})
    first['slots']['2']['plots'] = []   # its own copies of a story need X4's own scripts
    slot = {'walking': False, 'inventory': [], 'research': []}
    save.with_name(f'{kept.NAME}.json').write_text(json.dumps({
        'format': 'X4LAN_MILESTONE_SAVE_1', 'name': kept.NAME, 'kind': 'milestone', 'tick': 540, 'file': save.name,
        'bytes': save.stat().st_size, 'sha256': hashlib.sha256(save.read_bytes()).hexdigest(), 'prepared': True,
        'session': first, 'recipe': kept.RECIPE,
        'slots': {'1': dict(slot, player='0000000000069539', ship='0000000000069534', inventory=None),
                  '2': dict(slot, player='0000000000160455', ship='000000000003ce11')}}), encoding='utf-8')
    said, quiet = [], io.StringIO()

    def recipe(overlay):
        return json.loads((overlay / 'play-recipe.json').read_text(encoding='utf-8'))

    def new():
        def capture(path, *args, **kwargs):   # X4's own part: the first save
            shutil.copyfile(save, path)
            return 'saved'
        import native_gate_session_start
        options = newsession.NewSessionOptions(base_start='war_start', players=2, mode='coop', out=folder / 'new', gate_dll=dll,
                                               game=stock_game.fake_game(folder / 'game'), cache=folder / 'cache', open='2')
        with mock.patch.object(session, 'capture_snapshot', capture), \
                mock.patch.object(native_gate_session_start, 'register', lambda spec, path: dict(first)):
            newsession.new_session(options, log=said.append)

    def friend_of(overlay, out):
        out.mkdir()
        netkit.build_overlay(recipe(overlay), overlay.parent / 'session-save.xml.gz', dll, out / 'overlay', log=said.append)

    def go_on(name, **options):
        Kit.sessions = folder / name
        netkit.milestone_session(kit, save, 2, log=said.append, **options)

    def continue_here():   # its fallback: in the caller's own process
        with mock.patch.dict(os.environ, {'X4MP_CONTINUE_APART': '0'}):
            go_on('continue_here')

    def late():
        (folder / 'late').mkdir()
        (folder / 'late/standin.bin').write_bytes(hotjoin.EARLY_STANDIN)
        hotjoin.build_joiner_overlay(folder / 'new/overlay', folder / 'late/standin.bin', None, None, folder / 'late/overlay',
                                     log=said.append)
    roads = {'new': new, 'friend': lambda: friend_of(folder / 'new/overlay', folder / 'friend'),
             'continue': lambda: go_on('continue'), 'continue_here': continue_here,
             'resync': lambda: go_on('resync', open_slots=(2,), keep_flight=True),
             'resync_friend': lambda: friend_of(next((folder / 'resync').glob('*/overlay')), folder / 'resync_friend'), 'late': late}
    result = {}
    for name in ROADS:
        del said[:]
        try:
            with contextlib.redirect_stdout(quiet), contextlib.redirect_stderr(quiet):
                roads[name]()
            fell_back = [line for line in said if 'its own process gave no session' in line]
            result[name] = fell_back[0] if fell_back else 'made'
        except (Exception, SystemExit) as error:   # noqa: BLE001 - the test's answer
            lines = [*said, *quiet.getvalue().splitlines(), *traceback.format_exc().splitlines()]
            why = [line for line in lines if 'codec' in line] or [line for line in lines if 'rror: ' in line]
            result[name] = f'{type(error).__name__}: {error} ({why[-1][-300:]})'
    result['loaded'] = sorted({Path(m.__file__).resolve().relative_to(ROOT).as_posix() for m in list(sys.modules.values())
                               if getattr(m, '__file__', None) and Path(m.__file__).resolve().is_relative_to(ROOT / 'tools')})
    return result


def bare(source):
    """[(line, call)] of the text reads, text writes and programs with text output that name no encoding: each of them is in
    the code page of the player's PC. A program that is not ours may answer in that page: errors= is enough there."""
    rows = []
    for node in ast.walk(ast.parse(source)):
        if not isinstance(node, ast.Call):
            continue
        named = {k.arg: k.value for k in node.keywords}
        method = isinstance(node.func, ast.Attribute)
        name = node.func.attr if method else getattr(node.func, 'id', '')
        if 'encoding' in named or None in named:
            continue
        if name == 'read_text' and method and not node.args or name == 'write_text' and method and len(node.args) == 1:
            rows.append((node.lineno, name))
        elif name in ('run', 'Popen', 'check_output') and {'text', 'universal_newlines'} & set(named) and 'errors' not in named:
            rows.append((node.lineno, name))
        elif name == 'open':
            packed = method and getattr(node.func.value, 'id', '') in ('gzip', 'bz2', 'lzma')
            mode = named.get('mode', (node.args[0:1] if method and not packed else node.args[1:2] or [None])[0] if node.args else None)
            if mode is None:   # open(path) reads a text; .open() is any object's own, gzip.open's is bytes
                rows += [(node.lineno, name)] if not method else []
            elif isinstance(mode, ast.Constant) and isinstance(mode.value, str) and set(mode.value) <= set('rwaxbt+') and \
                    ('t' in mode.value if packed else 'b' not in mode.value):
                rows.append((node.lineno, name))
    return rows


def files_of(folder):
    """{road/overlay file: its bytes} of what goes to the players, the paths and the time of the making left out."""
    import re
    rows = {}
    for overlay in sorted(folder.glob('**/overlay')):
        road = overlay.relative_to(folder).parts[0]
        for path in sorted(p for p in overlay.rglob('*') if p.is_file()):
            text = path.read_bytes().replace(json.dumps(str(folder))[1:-1].encode(), b'@FOLDER@')
            text = re.sub(rb'\.new-\d+', b'.new-@TIME@', text)
            if path.name == 'x4lane-manifest.json':   # the sums of the two files that name the folder
                text = re.sub(rb'("(?:play-recipe|session)\.json": ")[0-9a-f]{64}', rb'\1@SUM@', text)
            rows[f'{road}/{path.relative_to(overlay).as_posix()}'] = text
    return rows


class CodePages(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.box = tempfile.TemporaryDirectory(ignore_cleanup_errors=True)
        cls.addClassCleanup(cls.box.cleanup)
        cls.dir = Path(cls.box.name).resolve()
        home = cls.dir / 'python'
        venv.EnvBuilder(with_pip=False).create(home)
        site = next(home.glob('Lib/site-packages' if os.name == 'nt' else 'lib/python*/site-packages'))
        (site / 'code_page_site.py').write_bytes((TESTS / 'code_page_site.py').read_bytes())
        (site / 'code_page.pth').write_text('import code_page_site\n', encoding='ascii')   # read at every start, with -I too
        cls.repo = cls.dir / 'repo'
        no_cache = shutil.ignore_patterns('__pycache__')
        for part in ('src/lockstep', 'tools'):
            shutil.copytree(ROOT / part, cls.repo / part, ignore=no_cache)
        (cls.repo / 'tests').mkdir()
        for path in TESTS.glob('*.py'):
            shutil.copyfile(path, cls.repo / 'tests' / path.name)
        for path in (cls.repo / 'tools/dev').glob('*.lua'):
            with path.open('a', encoding='utf-8') as text:
                text.write(f'-- {DASH}\n')
        cls.python = home / ('Scripts/python.exe' if os.name == 'nt' else 'bin/python')
        with ThreadPoolExecutor(3) as pool:
            cls.roads = dict(zip(('', *CODE_PAGES), pool.map(cls.roads_in, ('', *CODE_PAGES))))

    @classmethod
    def python_in(cls, page, *args):
        """Our Python on a Windows of this code page ('': one whose files are utf-8)."""
        env = {k: v for k, v in os.environ.items() if k not in ('PYTHONUTF8', 'PYTHONIOENCODING')}
        env.update({'X4MP_TEST_CODE_PAGE': page or 'utf-8', 'PYTHONDONTWRITEBYTECODE': '1',
                    'PYTHONPATH': os.pathsep.join(p for p in sys.path if p and not Path(p).is_relative_to(ROOT))})   # lupa
        return subprocess.run([str(cls.python), *map(str, args)], env=env, stdin=subprocess.DEVNULL, capture_output=True, timeout=600)

    @classmethod
    def roads_in(cls, page):
        folder = cls.dir / (page or 'plain')
        code = 'import json, sys; sys.path.insert(0, sys.argv[1]); import test_code_pages as t; r = t.make_roads(sys.argv[2]); print(json.dumps(r))'
        done = cls.python_in(page, '-c', code, cls.repo / 'tests', folder)
        if done.returncode:
            return {'started': done.stderr.decode('ascii', 'replace')[-300:]}, {}
        return json.loads(done.stdout.decode('ascii').splitlines()[-1]), files_of(folder)

    def test_the_code_page_is_really_the_players(self):
        """A file without a named encoding, a child's output and a child's child have the code page, -I or not; -X utf8 has not."""
        code = ('import subprocess, sys\nfrom pathlib import Path\n'
                'def read(*flags):\n'
                '    look = "from pathlib import Path; import sys; Path(sys.argv[1]).read_text()"\n'
                '    return subprocess.run([sys.executable, *flags, "-c", look, sys.argv[1]], capture_output=True, text=True).stderr\n'
                'for flags in ((), ("-I",), ("-X", "utf8"), ("-I", "-X", "utf8")):\n'
                '    print("codec" in read(*flags))\n'
                'say = "import sys; sys.stdout.buffer.write(bytes([0xe2, 0x80, 0x94]))"\n'
                'try:\n    print(subprocess.run([sys.executable, "-c", say], capture_output=True, text=True).stdout is None)\n'
                'except (UnicodeDecodeError, IndexError):\n    print(True)\n')   # Windows: a thread reads, dies of it, and leaves nothing
        text = self.dir / 'dash.txt'
        text.write_text(DASH + '\n', encoding='utf-8')
        for page in CODE_PAGES[:4]:
            with self.subTest(page=page):
                done = self.python_in(page, '-c', code, text)
                self.assertEqual(done.stdout.split(), [b'True', b'True', b'False', b'False', b'True'], done.stderr[-600:])

    def test_every_road_is_made(self):
        for page, (roads, _) in self.roads.items():
            for road in ROADS:
                with self.subTest(page=page or 'utf-8', road=road):
                    self.assertEqual(roads.get(road, roads.get('started')), 'made')

    def test_the_files_are_those_of_a_pc_in_utf_8(self):
        plain = self.roads[''][1]
        self.assertEqual({name.split('/')[0] for name in plain}, set(ROADS))
        for road in ROADS:
            self.assertIn(f'{road}/ui/config.lua.append', plain)
        for page in CODE_PAGES:
            with self.subTest(page=page):
                made = self.roads[page][1]
                self.assertEqual(sorted(name for name in {*plain, *made} if plain.get(name) != made.get(name)), [])

    def test_no_text_of_ours_is_read_or_written_in_the_pcs_code_page(self):
        """The whole launcher, and every script that worked on the roads above."""
        loaded = self.roads[''][0]['loaded']
        self.assertIn('tools/dev/check_gate_options.py', loaded)
        self.assertIn('tools/dev/build_native_gate_overlay.py', loaded)
        ours = [*loaded, *(p.relative_to(ROOT).as_posix() for p in sorted((ROOT / 'src/lockstep/launcher').glob('*.py')))]
        self.assertEqual([f'{name}:{line} {call}' for name in ours
                          for line, call in bare((ROOT / name).read_text(encoding='utf-8'))], [])

    def test_what_counts_as_bare(self):
        for line, wrong in (("p.read_text()", 1), ("p.read_text(errors='replace')", 1), ("p.read_text(encoding='utf-8')", 0),
                            ("p.write_text(x)", 1), ("p.write_text(x, 'utf-8')", 0), ("open(p)", 1), ("open(p, 'w')", 1),
                            ("open(p, 'rb')", 0), ("open(p, mode)", 0), ("p.open('a')", 1), ("p.open('ab')", 0), ("game.open()", 0),
                            ("gzip.open(p)", 0), ("gzip.open(p, 'rt')", 1), ("gzip.open(p, 'rt', encoding='utf-8')", 0),
                            ("subprocess.run(c, text=True)", 1), ("subprocess.run(c, text=True, errors='replace')", 0),
                            ("subprocess.run(c, capture_output=True)", 0)):
            with self.subTest(line=line):
                self.assertEqual(len(bare(line)), wrong)

    def test_a_session_an_older_version_kept_is_still_read(self):
        """0.29.5.4 and before wrote the session's config in the PC's code page."""
        code = ('import sys; sys.path.insert(0, sys.argv[1])\nfrom lockstep.launcher import extension, session\n'
                'for kept in sys.argv[2:]:\n    print(ascii(extension.overlay_config(kept)), session.overlay_tick_hz(kept))\n')
        for page, word in (('cp932', '\u65e5\u672c'), ('cp936', '\u4e2d\u56fd'), ('cp1252', 'Zo\xeb')):
            text = f"X4LAN_CONFIG.native_gate_tick_hz = 30\nX4LAN_CONFIG.native_gate_x = '{word}'\n"
            folders = []
            for name, codec in (('old', page), ('new', 'utf-8')):
                folders.append(self.dir / f'kept-{page}-{name}')
                (folders[-1] / 'ui').mkdir(parents=True)
                (folders[-1] / 'ui/config.lua.append').write_bytes(text.replace('\n', os.linesep).encode(codec))
            with self.subTest(page=page):
                done = self.python_in(page, '-c', code, ROOT / 'src', *folders)
                self.assertEqual(done.stdout.decode('ascii').splitlines(), [f'{ascii(text)} 30'] * 2, done.stderr[-600:])

    def test_our_own_programs_answer_in_utf_8(self):
        """Into a pipe or a file; a console keeps its code page."""
        code = ('import sys; sys.path.insert(0, sys.argv[1])\nfrom lockstep.launcher import console\nconsole.guard()\n'
                'print("Zo\\xeb \\u65e5\\u672c \\u2014")\nprint("\\u65e5", file=sys.stderr)\n')   # ASCII on the command line
        for page in CODE_PAGES:
            with self.subTest(page=page):
                done = self.python_in(page, '-c', code, ROOT / 'src')
                self.assertEqual([part.decode('utf-8').strip() for part in (done.stdout, done.stderr)],
                                 ['Zo\xeb \u65e5\u672c \u2014', '\u65e5'])


if __name__ == '__main__':
    unittest.main()
