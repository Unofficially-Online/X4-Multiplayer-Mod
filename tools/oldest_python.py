"""Does every Python file of a kit run on the oldest Python we promise (linuxplat.MIN_PYTHON, 3.10)?

  python tools/oldest_python.py FOLDER|PACKAGE.tar.gz [--need-real]

Our own PCs and the Windows kit have Python 3.12, a Linux player has the one of their system: 3.10 on Ubuntu 22.04, 3.11 on
Debian 12. One line of netlobby.py that only 3.12 can read (quotes of the same kind inside an f-string) left those players
without a lobby from 0.27.2 to 0.29.0.2, and no test here could see it. Behind it stood hashlib.file_digest, new in 3.11: no
game could be hosted (24 Dec, a real game on 3.10).

A Python of that version on this PC compiles the files (X4ONLINE_OLDEST_PYTHON names it, else python3.10 on PATH, else
Windows' py list). Without one, Python 3.12's own reader looks for what 3.12 allows and older versions refuse; it can miss
something, so the answer says which of the two it was, and --need-real refuses to do without the real one.

What the standard library got after 3.10 stands in NEWER, KEYWORDS and METHODS: a file that takes one of them is a fault
too, unless the lines ask sys.version_info first or catch its absence. A module or function reached another way (getattr, a
variable) is not seen."""
import argparse
import ast
import io
import json
import os
import re
import shutil
import subprocess
import sys
import tarfile
import tokenize
from pathlib import Path

OLDEST = (3, 10)                       # linuxplat.MIN_PYTHON (a test holds the two together)
WORD = '.'.join(map(str, OLDEST))
COMPILE = '''import json, sys
bad = []
for name, text in json.load(sys.stdin):
    try:
        compile(text, name, 'exec', dont_inherit=True)
    except (SyntaxError, ValueError) as error:
        bad.append([name, getattr(error, 'lineno', 0) or 0, getattr(error, 'msg', None) or str(error)])
print(json.dumps(bad))
'''


# What Python 3.11 and 3.12 added to the standard library (the names of 3.12.10 without those of 3.10.21, 24 Dec 2026), without
# the modules that serve Python's own tools (ast, dis, inspect, typing's helpers) and SQLite's error numbers.
NEWER = {
    '': 'tomllib wsgiref.types asyncio.taskgroups asyncio.timeouts importlib.resources.abc importlib.resources.readers',
    'asyncio': 'Barrier BrokenBarrierError Runner TaskGroup Timeout create_eager_task_factory eager_task_factory timeout timeout_at',
    'builtins': 'BaseExceptionGroup ExceptionGroup',
    'calendar': 'Day Month JANUARY FEBRUARY',
    'collections.abc': 'Buffer',
    'contextlib': 'chdir',
    'csv': 'QUOTE_NOTNULL QUOTE_STRINGS',
    'ctypes': 'BigEndianUnion LittleEndianUnion SIZEOF_TIME_T c_time_t',
    'datetime': 'UTC',
    'enum': 'CONFORM CONTINUOUS EJECT EnumCheck EnumType FlagBoundary KEEP NAMED_FLAGS ReprEnum STRICT StrEnum UNIQUE global_enum '
            'member nonmember property verify show_flag_values',
    'hashlib': 'file_digest',
    'http': 'HTTPMethod',
    'inspect': 'BufferFlags getasyncgenlocals getasyncgenstate getmembers_static markcoroutinefunction',
    'itertools': 'batched',
    'locale': 'getencoding',
    'logging': 'getHandlerByName getHandlerNames getLevelNamesMapping',
    'math': 'cbrt exp2 sumprod',
    'operator': 'call',
    'os': 'listdrives listmounts listvolumes login_tty setns unshare PIDFD_NONBLOCK',
    'os.path': 'isdevdrive isjunction splitroot',
    'random': 'binomialvariate',
    're': 'NOFLAG',
    'socket': 'SO_INCOMING_CPU',
    'sqlite3': 'Blob LEGACY_TRANSACTION_CONTROL',
    'sys': 'activate_stack_trampoline deactivate_stack_trampoline exception is_stack_trampoline_active monitoring',
    'threading': 'setprofile_all_threads settrace_all_threads',
    'types': 'get_original_bases',
    'typing': 'LiteralString Never NotRequired Required Self TypeAliasType TypeVarTuple Unpack assert_never assert_type '
              'clear_overloads dataclass_transform get_overloads override reveal_type',
}
NEWER = {module: frozenset(names.split()) for module, names in NEWER.items()}
KEYWORDS = {'process_group': '3.11', 'include_hidden': '3.11', 'all_errors': '3.11', 'metadata_encoding': '3.11', 'onexc': '3.12',
            'walk_up': '3.12', 'case_sensitive': '3.12', 'delete_on_close': '3.12'}   # each belongs to one function of the library
METHODS = {'is_junction', 'add_note', 'getLevelNamesMapping'}   # of objects, where no import names the class
CATCHES = {'ImportError', 'ModuleNotFoundError', 'AttributeError', 'TypeError'}   # not Exception: it hides the fault instead


def _asked_first(tree):
    """The nodes that run only where the name is there: under a question about sys.version_info, or where its absence is caught."""
    inside = set()
    for node in ast.walk(tree):
        guarded = ()
        if isinstance(node, (ast.If, ast.IfExp)) and any(isinstance(n, ast.Attribute) and n.attr == 'version_info' for n in ast.walk(node.test)):
            guarded = [node.body, node.orelse] if isinstance(node, ast.IfExp) else node.body + node.orelse
        elif isinstance(node, ast.Try) and any(isinstance(n, ast.Name) and n.id in CATCHES
                                               for handler in node.handlers if handler.type for n in ast.walk(handler.type)):
            guarded = node.body
        for part in guarded:
            inside.update(map(id, ast.walk(part)))
    return inside


def newer_names(text, name='x.py'):
    """(line, why) of each thing a file takes from the standard library that the oldest Python does not have."""
    tree = ast.parse(text, name)
    guarded, known = _asked_first(tree), {}     # known: a name of this file -> the library's path
    for node in ast.walk(tree):
        if isinstance(node, ast.Import):
            for a in node.names:
                known[a.asname or a.name.split('.')[0]] = a.name if a.asname else a.name.split('.')[0]
        elif isinstance(node, ast.ImportFrom) and node.module and not node.level:
            for a in node.names:
                known[a.asname or a.name] = f'{node.module}.{a.name}'

    def path(node):
        if isinstance(node, ast.Name):
            return known.get(node.id)
        if isinstance(node, ast.Attribute):
            start = path(node.value)
            return start and f'{start}.{node.attr}'
        return None

    for node in ast.walk(tree):
        if id(node) in guarded:
            continue
        taken = []
        if isinstance(node, ast.Import):
            taken = [('', a.name) for a in node.names]
        elif isinstance(node, ast.ImportFrom) and node.module and not node.level:
            taken = [('', node.module)] + [(node.module, a.name) for a in node.names]
        elif isinstance(node, ast.Attribute):
            taken = [(path(node.value), node.attr)]
            if node.attr in METHODS:
                yield node.lineno, f'.{node.attr} is newer'
        elif isinstance(node, ast.Name) and node.id in NEWER['builtins'] and node.id not in known:
            yield node.lineno, f'{node.id} is newer'
        elif isinstance(node, ast.Call):
            for word in node.keywords:
                if word.arg in KEYWORDS:
                    yield node.lineno, f'{word.arg}= came with Python {KEYWORDS[word.arg]}'
        for module, attribute in taken:
            if module is not None and attribute in NEWER.get(module, ()):
                yield node.lineno, f"{module + '.' if module else ''}{attribute} is newer"


def _is_oldest(python):
    try:
        out = subprocess.run([python, '-I', '-c', 'import sys; print(*sys.version_info[:2])'], capture_output=True, text=True, timeout=30)
    except (OSError, subprocess.SubprocessError):
        return False
    return out.returncode == 0 and out.stdout.split() == [str(n) for n in OLDEST]


def find():
    """The path of a real Python of the oldest version on this PC, or None."""
    names = [os.environ.get('X4ONLINE_OLDEST_PYTHON'), shutil.which(f'python{WORD}')]
    if shutil.which('py'):
        try:
            text = subprocess.run(['py', '-0p'], capture_output=True, text=True, timeout=30).stdout
        except (OSError, subprocess.SubprocessError):
            text = ''
        names += re.findall(rf'-V:\S*{re.escape(WORD)}\S*[ *]+(\S.*?)\s*$', text, re.M)
    return next((name for name in names if name and _is_oldest(name)), None)


def compiled(python, files):
    """[(name, line, why)] of the files that Python cannot read. files: [(name, text)]."""
    out = subprocess.run([python, '-I', '-c', COMPILE], input=json.dumps(files), capture_output=True, text=True, timeout=600)
    if out.returncode:
        raise SystemExit(f'{python}: {out.stderr.strip()[-300:]}')
    return [tuple(row) for row in json.loads(out.stdout)]


def _fstring_faults(text):
    """What only Python 3.12 reads inside an f-string's braces: the f-string's own quotes, a backslash, a comment, and in
    one with single quotes a new line."""
    start, middle, end = (getattr(tokenize, 'FSTRING_' + n, None) for n in ('START', 'MIDDLE', 'END'))
    if start is None:
        return
    around = []                         # the quotes of the f-strings around this token, the outermost first
    for token in tokenize.generate_tokens(io.StringIO(text).readline):
        # an f-string's own text is no expression: only those further out count for it, and for its quotes
        outer = around[:-1] if token.type in (middle, end) else around
        if token.type == end:
            around.pop()
        for quote in outer:
            if quote in token.string:
                yield token.start[0], 'quotes of the same kind inside an f-string'
            elif '\\' in token.string:
                yield token.start[0], 'a backslash inside the braces of an f-string'
            elif token.type == tokenize.COMMENT:
                yield token.start[0], 'a comment inside the braces of an f-string'
            elif token.type == tokenize.NL and len(quote) == 1:
                yield token.start[0], 'a new line inside the braces of an f-string'
            else:
                continue
            break
        if token.type == start:
            around.append(token.string.lstrip('fFrR'))


def looked_at(files):
    """compiled()'s answer without the old Python, by this one's reader."""
    bad = []
    for name, text in files:
        try:
            ast.parse(text, name, feature_version=OLDEST)
            first = next(_fstring_faults(text), None)
        except (SyntaxError, ValueError) as error:
            first = getattr(error, 'lineno', 0) or 0, getattr(error, 'msg', None) or str(error)
        if first:
            bad.append((name, *first))
    return bad


def problems(files, python=None):
    """(faults [(name, line, why)], how it was asked). files: [(name, bytes or text)], Python files only."""
    files = [(name, text if isinstance(text, str) else io.TextIOWrapper(io.BytesIO(text), 'utf-8-sig').read()) for name, text in files]
    python = python or find()
    if python:
        bad, how = compiled(python, files), f'Python {WORD} itself'
    else:
        bad, how = looked_at(files), f"this Python {sys.version_info[0]}.{sys.version_info[1]}'s reader (no Python {WORD} on this PC)"
    unread = {name for name, _, _ in bad}
    return bad + [(name, *fault) for name, text in files if name not in unread for fault in newer_names(text, name)], how


def is_python(name):
    return name.endswith(('.py', '.pyw'))


def folder_files(folder, names=None):
    folder = Path(folder)
    names = names if names is not None else [p.relative_to(folder).as_posix() for p in folder.rglob('*') if p.is_file()]
    return [(name, (folder / name).read_bytes()) for name in sorted(names) if is_python(name)]


def refuse(files, what):
    """SystemExit when a file cannot be read by the oldest Python; else how it was asked."""
    bad, how = problems(files)
    if bad:
        raise SystemExit(f'{what}: {len(bad)} Python file(s) do not run on Python {WORD} ({how}): '
                         + '; '.join(f'{name} line {line}: {why}' for name, line, why in bad[:5]))
    return how


def main(argv=None):
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument('what', type=Path)
    p.add_argument('--need-real', action='store_true', help=f'no answer without a real Python {WORD}')
    o = p.parse_args(argv)
    if o.need_real and not find():
        raise SystemExit(f'no Python {WORD} on this PC (X4ONLINE_OLDEST_PYTHON names one)')
    if o.what.is_dir():
        files = folder_files(o.what)
    else:
        with tarfile.open(o.what) as tar:
            files = [(m.name, tar.extractfile(m).read()) for m in tar.getmembers() if m.isfile() and is_python(m.name)]
    if not files:
        raise SystemExit(f'{o.what} holds no Python file')
    print(f'{o.what.name}: {len(files)} Python files, all of them read by {refuse(files, o.what.name)}, none takes a newer library name')
    return 0


if __name__ == '__main__':
    sys.exit(main())
