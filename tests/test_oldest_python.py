"""Every Python file of this repository runs on the oldest Python we promise (tools/oldest_python.py)."""
import hashlib
import json
import shutil
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path
from unittest import mock

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / 'src'))
sys.path.insert(0, str(ROOT / 'tools'))
import oldest_python  # noqa: E402
from lockstep.launcher import linuxplat  # noqa: E402

GOOD = ("x = f'{a[\"b\"]}'\n", "x = f'\\n{a}'\n", "x = f'''{a\n}'''\n", "x = f'{f\"{a}\"}'\n", "x = f'''{a['b']}'''\n",
        "x = f'{a:%H}'\n", "x = f'{a!r}' f\"{b['c']}\"\n", 'match a:\n    case 1:\n        pass\n')
BAD = ("x = f'{a['b']}'\n", "x = f'{a or ''}'\n", "x = f'{\"\\n\".join(a)}'\n", "x = f'''{a  # why\n}'''\n", "x = f'{a\n}'\n",
       "x = f'{f'{a}'}'\n", 'try:\n    pass\nexcept* ValueError:\n    pass\n', 'type A = int\n', 'def f[T](a):\n    pass\n')

NEWER = ("import hashlib\nhashlib.file_digest(f, 'sha256')\n", 'from hashlib import file_digest\n', 'import hashlib as h\nh.file_digest\n',
         'import tomllib\n', 'from os import path\npath.isjunction(a)\n', 'import os\nos.path.isjunction(a)\n', 'import shutil\nshutil.rmtree(a, onexc=b)\n',
         'from datetime import UTC\n', 'import datetime\ndatetime.UTC\n', 'raise ExceptionGroup(a, b)\n', 'error.add_note(a)\n',
         'import hashlib\ntry:\n    hashlib.file_digest(f, a)\nexcept Exception:\n    pass\n')
NOT_NEWER = ('def file_digest(path):\n    return path\nfile_digest(a)\nmods.file_digest(a)\n', 'from .hashlib import file_digest\n',
             'import sys, shutil\nif sys.version_info >= (3, 12):\n    shutil.rmtree(a, onexc=b)\nelse:\n    shutil.rmtree(a, onerror=b)\n',
             'try:\n    import tomllib\n    tomllib.loads(a)\nexcept ImportError:\n    pass\n', 'datetime.UTC\n', 'import hashlib\nhashlib.sha256()\n')


def tracked():
    if not shutil.which('git'):
        return None                     # a PC without git: every file there is
    out = subprocess.run(['git', '-C', str(ROOT), 'ls-files', '-z', '*.py', '*.pyw'], capture_output=True, text=True)
    names = [name for name in out.stdout.split('\0') if name and (ROOT / name).is_file()]
    return names or None                # no checkout (a packed kit): every file there is


class OldestPython(unittest.TestCase):
    def test_the_promised_version(self):
        self.assertEqual(oldest_python.OLDEST, linuxplat.MIN_PYTHON)
        for name in ('install.sh', 'install-native.sh'):
            self.assertIn(f'sys.version_info >= {oldest_python.OLDEST}', (ROOT / 'tools/linux' / name).read_text(encoding='utf-8'))

    def test_every_file_of_this_repository(self):
        files = oldest_python.folder_files(ROOT, tracked())
        self.assertGreater(len(files), 300)
        bad, how = oldest_python.problems(files)
        self.assertEqual(bad, [], how)

    @unittest.skipUnless(sys.version_info >= (3, 12), "the reader needs Python 3.12's f-string tokens")
    def test_the_reader_alone(self):
        self.assertEqual(oldest_python.looked_at([(str(n), text) for n, text in enumerate(GOOD)]), [])
        for text in BAD:
            self.assertEqual(len(oldest_python.looked_at([('x.py', text)])), 1, text)

    @unittest.skipUnless(oldest_python.find(), 'no Python of the oldest version on this PC')
    def test_the_reader_says_what_the_old_python_says(self):
        cases = [(str(n), text) for n, text in enumerate(GOOD + BAD)]
        real = oldest_python.compiled(oldest_python.find(), cases)
        self.assertEqual([name for name, _, _ in real], [str(n) for n in range(len(GOOD), len(GOOD + BAD))])

    def test_newer_names_of_the_standard_library(self):
        for text in NEWER:
            self.assertEqual(len(list(oldest_python.newer_names(text))), 1, text)
            with self.assertRaisesRegex(SystemExit, r'kit: 1 Python file\(s\).*a\.py line \d+: '):
                oldest_python.refuse([('a.py', text.encode())], 'kit')
        for text in NOT_NEWER:
            self.assertEqual(list(oldest_python.newer_names(text)), [], text)

    @unittest.skipUnless(oldest_python.find() and sys.version_info[:2] == (3, 12), 'needs Python 3.12 and a real one of the oldest version')
    def test_the_list_of_newer_names_is_true(self):
        ask = ('import importlib, json, sys\nhere = {}\nfor module, names in json.load(sys.stdin).items():\n'
               '    there = importlib.import_module(module)\n    here[module] = [n for n in names if hasattr(there, n)]\nprint(json.dumps(here))')
        names = {module: sorted(names) for module, names in oldest_python.NEWER.items() if module}

        def has(python):
            out = subprocess.run([python, '-I', '-c', ask], input=json.dumps(names), capture_output=True, text=True, timeout=60)
            self.assertEqual(out.returncode, 0, out.stderr)
            return json.loads(out.stdout)
        self.assertEqual({module: there for module, there in has(oldest_python.find()).items() if there}, {})
        gone = {module: set(names[module]) - set(there) for module, there in has(sys.executable).items()}
        self.assertEqual({module: lost for module, lost in gone.items() if lost}, {} if sys.platform != 'win32' else
                         {'os': {'login_tty', 'setns', 'unshare', 'PIDFD_NONBLOCK'}, 'socket': {'SO_INCOMING_CPU'}})      # Linux's own

    def test_the_two_digests_of_the_session(self):
        sys.path.insert(0, str(ROOT / 'tools/dev'))
        import native_gate_lane
        import native_gate_scenarios
        with tempfile.TemporaryDirectory() as tmp:
            for data in (b'', b'x' * 5, bytes(range(256)) * 9000):          # the last is more than two pieces
                (Path(tmp) / 'a').write_bytes(data)
                for module in (native_gate_lane, native_gate_scenarios):
                    self.assertEqual(module.digest(Path(tmp) / 'a'), hashlib.sha256(data).hexdigest())

    def test_a_package_with_such_a_line_is_refused(self):
        for python in {None, oldest_python.find()}:
            if python is None and sys.version_info < (3, 12):
                continue
            with mock.patch.object(oldest_python, 'find', lambda python=python: python):
                with self.assertRaisesRegex(SystemExit, r'kit: 1 Python file\(s\).*a\.py line 1'):
                    oldest_python.refuse([('a.py', BAD[0].encode()), ('b.py', b'\xef\xbb\xbfx = 1\r\n')], 'kit')
                self.assertTrue(oldest_python.refuse([('b.py', b'\xef\xbb\xbfx = 1\r\n')], 'kit'))

    def test_command_line_reads_a_folder(self):
        with tempfile.TemporaryDirectory() as tmp:
            (Path(tmp) / 'a.py').write_text(GOOD[0], encoding='utf-8')
            with mock.patch('builtins.print') as said:
                self.assertEqual(oldest_python.main([tmp]), 0)
            self.assertIn('1 Python files', said.call_args[0][0])
            (Path(tmp) / 'b.pyw').write_text(BAD[0], encoding='utf-8')
            with self.assertRaises(SystemExit):
                oldest_python.main([tmp])


if __name__ == '__main__':
    unittest.main()
