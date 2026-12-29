"""Format the native C sources with the pinned clang-format, or check that they are formatted.

    python tools/dev/native_format.py [PATH ...]            format (default: every .c/.h under src/native)
    python tools/dev/native_format.py --check [PATH ...]    list the files the formatter would change; exit 1 if any
    python tools/dev/native_format.py --install             put the pinned clang-format into .local/clang-format
    python tools/dev/native_format.py --verify REV [PATH ...]   each file's C tokens equal those at REV but for braces

The formatter is clang-format 23.1.5, the PyPI wheel 'clang-format' (a dev tool only, never shipped), installed by
--install into .local/clang-format with pinned hashes; X4MP_CLANG_FORMAT names another binary of that version. The
style is src/native/.clang-format; the files src/native/.clang-format-ignore lists (generated headers, musl) are
left alone. Formatting checks its own output: a file's C tokens before and after must be the same apart from braces
it added (anything else is refused and the file is not written), so formatter output is text only and the gate DLL's
stamp-free digest stays the same (docs/NATIVE-SOURCE-LAYOUT.md, proofs). Exit codes: 0 done or formatted, 1 files
not formatted or a refused change, 2 no usable clang-format.
"""
import argparse
import fnmatch
import os
import re
import subprocess
import sys
import tempfile
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
NATIVE = ROOT / 'src/native'
IGNORE_FILE = NATIVE / '.clang-format-ignore'
VERSION = '23.1.5'
# sha256 of the wheels pip may pick for the pinned version (Windows x64, glibc and musl Linux x86-64).
WHEEL_HASHES = (
    '18a4a1a698dd52ed4e288c97d99e93910f8f9d0128b266f65021ecf39c85d034',   # win_amd64
    'd97ce49911ba8c89ef3f3c0735a9c7818e4780ab4812c67d1c5fcd829d16ae52',   # manylinux_2_27 / 2_28 x86_64
    '1f3589ec54a5ce9baf73c0c4f7b6e3f9201635c8585b5812bfb71d5fa8782a12',   # musllinux_1_2 x86_64
)
INSTALL_DIR = ROOT / '.local/clang-format'
BINARY_NAME = 'clang-format.exe' if os.name == 'nt' else 'clang-format'
INSTALLED_BINARY = INSTALL_DIR / 'clang_format/data/bin' / BINARY_NAME
SUFFIXES = ('.c', '.h')
BRACES = ('{', '}')
PASSES = 3
# A file-level macro that stands for a whole definition, with more code after it on its line: clang-format reads a
# run of them as one statement unless the macro is in the style's StatementMacros.
MACRO_RUN = re.compile(r'^([A-Z_][A-Z0-9_]*)\([^;{}\n]*\)[ \t]+(?:static\b|[A-Z_][A-Z0-9_]*\()', re.M)


# The C tokens of a file -----------------------------------------------------------------------------------------

# As clang lexes with -fms-extensions (the gate's flags): a hex number ends before 'e+'/'e-' (0x1e+2 is three tokens).
PUNCTUATORS = sorted(['%:%:', '...', '<<=', '>>=', '->', '++', '--', '<<', '>>', '<=', '>=', '==', '!=', '&&', '||',
                      '*=', '/=', '%=', '+=', '-=', '&=', '^=', '|=', '##', '<:', ':>', '<%', '%>', '%:'],
                     key=len, reverse=True)
SPLICE = '\0'     # a backslash-newline, kept as one character so line numbers stay right
LEXEME = re.compile(r'''
      (?P<space>[ \t\f\v\r\0]+)
    | (?P<newline>\n)
    | (?P<block>/\*.*?\*/)
    | (?P<line>//[^\n]*)
    | (?P<string>(?:u8|[uUL])?"(?:[^"\\\n]|\\.)*")
    | (?P<char>(?:u8|[uUL])?'(?:[^'\\\n]|\\.)*')
    | (?P<number>0[xX](?:[pP][+-]|[0-9A-Za-z_.])*|\.?[0-9](?:[eEpP][+-]|[0-9A-Za-z_.])*)
    | (?P<name>[A-Za-z_][0-9A-Za-z_]*)
    | (?P<punct>''' + '|'.join(re.escape(p) for p in PUNCTUATORS) + r'''|[^\s])
''', re.S | re.X)


def tokens(text):
    """The file's tokens as (kind, text, line): comments without the blanks that start and end their lines (so a
    comment may be indented, never rewrapped), a directive's '#' as ('directive', '#', line) and its end as ('eod',
    '', line), a function-like macro's '(' as ('punct', '(fn', line) (a blank between the name and '(' makes it
    object-like). Line splices join lines first, as the compiler does."""
    spliced = re.sub(r'\\\r?\n', SPLICE, text)
    out = []
    line = 1
    at_line_start = True
    in_directive = False
    after_define = 0     # 1: '#define' seen, the macro name comes next; 2: the name was the last token
    for match in LEXEME.finditer(spliced):
        kind = match.lastgroup
        value = match.group()
        start = line
        line += value.count(SPLICE) + value.count('\n')
        value = value.replace(SPLICE, '')
        if kind == 'space':
            if value and after_define == 2:
                after_define = 0
            continue
        if kind == 'newline':
            if in_directive:
                out.append(('eod', '', start))
            in_directive = False
            at_line_start = True
            after_define = 0
            continue
        if kind in ('block', 'line'):
            out.append(('comment', '\n'.join(part.strip() for part in value.split('\n')), start))
            continue
        if at_line_start and value in ('#', '%:'):
            in_directive = True
            kind = 'directive'
        at_line_start = False
        if kind == 'punct' and value == '(' and after_define == 2:
            value = '(fn'
        if in_directive and kind == 'name' and value == 'define' and out and out[-1][0] == 'directive':
            after_define = 1
        elif after_define == 1 and kind == 'name':
            after_define = 2
        else:
            after_define = 0
        out.append((kind, value, start))
    return out


# A #define stays on one line (tools/dev/x4_build_table.py and lockstep_linux_map.py read macros line by line): when
# the formatter would continue one on a second line, its trailing comment goes above it first.

DEFINE = re.compile(r'^[ \t]*#[ \t]*define[ \t]+([A-Za-z_][0-9A-Za-z_]*)', re.M)
INDENT = re.compile(r'[ \t]*')


def defines(source):
    """[(name, line start, trailing comment start or None, directive end or None)] for every #define; the ends are
    None for one continued on more lines."""
    out = []
    for match in DEFINE.finditer(source):
        at = match.end()
        code_end = at
        comment = None
        end = None
        while at < len(source):
            if source.startswith('\\\n', at) or source.startswith('\\\r\n', at):
                break
            lexeme = LEXEME.match(source, at)
            if lexeme is None:
                break
            kind = lexeme.lastgroup
            if kind == 'newline':
                end = at
                break
            if kind in ('block', 'line'):
                comment = at if comment is None else comment
            elif kind != 'space':
                comment = None
                code_end = lexeme.end()
            at = lexeme.end()
        else:
            end = len(source)
        if end is not None and source[end - 1:end] == '\r':
            end -= 1
        out.append((match.group(1), match.start(), comment if end is not None else None, end, code_end))
    return out


def continued_defines(source, out):
    """The #defines of one line with a trailing comment in source that out continues on a second line, as
    (name, n-th #define of that name)."""
    seen = {}
    single = set()
    for name, _, comment, end, _ in defines(source):
        n = seen[name] = seen.get(name, -1) + 1
        if comment is not None and end is not None:
            single.add((name, n))
    seen = {}
    found = []
    for name, _, _, end, _ in defines(out):
        n = seen[name] = seen.get(name, -1) + 1
        if end is None and (name, n) in single:
            found.append((name, n))
    return found


def moved_define_comments(source, which):
    """source with the trailing comment of each named #define on a line of its own above it, as indented."""
    newline = '\r\n' if '\r\n' in source else '\n'
    seen = {}
    edits = []
    for name, start, comment, end, code_end in defines(source):
        n = seen[name] = seen.get(name, -1) + 1
        if (name, n) in which and comment is not None:
            indent = INDENT.match(source, start).group()
            edits.append((start, end, indent + source[comment:end].rstrip() + newline + source[start:code_end]))
    for start, end, replacement in reversed(edits):
        source = source[:start] + replacement + source[end:]
    return source


def comments_before_directives(found):
    """The tokens with each directive's trailing comments put before its '#' (where moved_define_comments puts
    them), so a comment moved above its #define compares equal."""
    out = []
    start = None     # index in out of the directive's '#'
    for token in found:
        kind = token[0]
        if kind == 'directive':
            start = len(out)
        if kind == 'eod' and start is not None:
            tail = len(out)
            while tail > start and out[tail - 1][0] == 'comment':
                tail -= 1
            out[start:] = out[tail:] + out[start:tail]
            start = None
        out.append(token)
    return out


def compare(old_text, new_text):
    """(added braces as [(line in the new text, brace)], None) when new_text is old_text with only whitespace,
    comment re-indentation, a #define's trailing comment moved above it and braces added; else ([], why) naming the
    first difference."""
    old = comments_before_directives(tokens(old_text))
    new = comments_before_directives(tokens(new_text))
    added = []
    i = 0
    for kind, value, line in new:
        if i < len(old) and (old[i][0], old[i][1]) == (kind, value):
            i += 1
        elif kind == 'punct' and value in BRACES:
            added.append((line, value))
        else:
            seen = old[i] if i < len(old) else ('end', '', 0)
            return [], f'line {line}: {value!r} where line {seen[2]} had {seen[1]!r}'
    if i < len(old):
        return [], f'line {old[i][2]}: {old[i][1]!r} is missing'
    if sum(1 for _, b in added if b == '{') != sum(1 for _, b in added if b == '}'):
        return [], 'unbalanced braces added'
    return added, None


# Files ------------------------------------------------------------------------------------------------------------

def ignore_patterns():
    if not IGNORE_FILE.exists():
        return []
    lines = IGNORE_FILE.read_text(encoding='utf-8').splitlines()
    return [line.strip() for line in lines if line.strip() and not line.lstrip().startswith('#')]


def ignored(path, patterns):
    try:
        relative = path.resolve().relative_to(NATIVE.resolve()).as_posix()
    except ValueError:
        return False
    return any(fnmatch.fnmatchcase(relative, pattern) for pattern in patterns)


def native_files(paths):
    """The .c/.h files to format: those named (folders searched), else every one under src/native that git tracks or
    would track; without the ignored ones."""
    if paths:
        found = []
        for path in paths:
            path = Path(path)
            found += sorted(p for p in path.rglob('*') if p.suffix in SUFFIXES) if path.is_dir() else [path]
    else:
        listed = subprocess.run(['git', 'ls-files', '--cached', '--others', '--exclude-standard', '--', 'src/native'],
                                cwd=ROOT, capture_output=True, text=True, errors='replace')
        if listed.returncode:
            found = sorted(p for p in NATIVE.rglob('*') if p.suffix in SUFFIXES)
        else:
            found = [ROOT / name for name in listed.stdout.splitlines() if name.endswith(SUFFIXES)]
            found = [path for path in found if path.exists()]
    patterns = ignore_patterns()
    return [path.resolve() for path in found if not ignored(path, patterns)]


# The pinned clang-format ------------------------------------------------------------------------------------------

def install():
    with tempfile.TemporaryDirectory() as folder:
        requirements = Path(folder) / 'requirements.txt'
        hashes = ' '.join(f'--hash=sha256:{h}' for h in WHEEL_HASHES)
        requirements.write_text(f'clang-format=={VERSION} {hashes}\n', encoding='utf-8')
        command = [sys.executable, '-m', 'pip', 'install', '--disable-pip-version-check', '--no-deps',
                   '--only-binary=:all:', '--require-hashes', '--upgrade', '--target', str(INSTALL_DIR),
                   '-r', str(requirements)]
        result = subprocess.run(command)
    if result.returncode:
        raise SystemExit(f'pip exited {result.returncode}: clang-format {VERSION} not installed')
    print(f'clang-format {VERSION}: {INSTALLED_BINARY}')


def clang_format():
    """The pinned binary; SystemExit(2) when there is none of the pinned version."""
    binary = Path(os.environ.get('X4MP_CLANG_FORMAT') or INSTALLED_BINARY)
    if not binary.exists():
        print(f'no clang-format at {binary}: run python tools/dev/native_format.py --install', file=sys.stderr)
        raise SystemExit(2)
    result = subprocess.run([str(binary), '--version'], capture_output=True, text=True, errors='replace')
    if result.returncode or f'version {VERSION}' not in result.stdout:
        print(f'{binary}: {result.stdout.strip() or result.stderr.strip()}; the pinned version is {VERSION}',
              file=sys.stderr)
        raise SystemExit(2)
    return binary


def formatted(binary, path, data):
    """clang-format's output for one file's bytes, with the style of src/native/.clang-format."""
    result = subprocess.run([str(binary), '--style=file', f'--assume-filename={path}'], input=data,
                            capture_output=True, cwd=ROOT)
    if result.returncode:
        raise RuntimeError(f'clang-format exited {result.returncode}: '
                           f'{result.stderr.decode("utf-8", "replace").strip()}')
    return result.stdout


def text(data):
    return data.decode('utf-8', 'surrogateescape')


def layout(binary, path, data):
    """The formatted bytes of one file: clang-format's output, after moving the trailing comment of each #define it
    would continue on a second line above that #define, run again until it changes nothing (a line's second trailing
    comment that clang-format puts on a line of its own is indented right only by its second run). RuntimeError when
    that takes more than PASSES runs."""
    out = formatted(binary, path, data)
    which = continued_defines(text(data), text(out))
    if which:
        moved = moved_define_comments(text(data), set(which)).encode('utf-8', 'surrogateescape')
        out = formatted(binary, path, moved)
    for _ in range(PASSES):
        again = formatted(binary, path, out)
        if again == out:
            break
        out = again
    else:
        raise RuntimeError(f'the formatter does not settle in {PASSES} runs')
    joined = MACRO_RUN.search(text(out))
    if joined:
        raise RuntimeError(f'{joined.group(1)}(...) is followed by more code on its line: add {joined.group(1)} to '
                           f'StatementMacros in src/native/.clang-format')
    return out


# Commands ---------------------------------------------------------------------------------------------------------

def run_format(binary, files, check, jobs):
    def one(path):
        data = path.read_bytes()
        try:
            out = layout(binary, path, data)
        except RuntimeError as error:
            return path, 'error', str(error), 0
        if out == data:
            return path, 'same', None, 0
        added, why = compare(text(data), text(out))
        if why:
            return path, 'refused', why, 0
        if not check:
            path.write_bytes(out)
        return path, 'changed', None, len(added) // 2

    with ThreadPoolExecutor(max_workers=jobs) as pool:
        results = list(pool.map(one, files))
    changed = [r for r in results if r[1] == 'changed']
    bad = [r for r in results if r[1] in ('refused', 'error')]
    for path, state, why, _ in bad:
        print(f'{path.relative_to(ROOT).as_posix()}: {state}: {why}', file=sys.stderr)
    if check:
        for path, _, _, _ in changed:
            print(f'{path.relative_to(ROOT).as_posix()}: not formatted')
        if changed:
            print(f'{len(changed)} of {len(files)} files not formatted: python tools/dev/native_format.py')
        return 1 if changed or bad else 0
    pairs = sum(r[3] for r in changed)
    print(f'{len(changed)} of {len(files)} files formatted ({pairs} brace pairs added), {len(bad)} refused')
    return 1 if bad else 0


def run_verify(revision, files):
    """Each file's tokens against the same path at revision (a file new since then is skipped); OLD..NEW compares
    two revisions (the files that git lists at NEW)."""
    old_revision, _, new_revision = revision.partition('..')
    if new_revision:
        listed = subprocess.run(['git', 'ls-tree', '-r', '--name-only', new_revision, '--', 'src/native'], cwd=ROOT,
                                capture_output=True, text=True, errors='replace', check=True)
        patterns = ignore_patterns()
        files = [ROOT / name for name in listed.stdout.splitlines()
                 if name.endswith(SUFFIXES) and not ignored(ROOT / name, patterns)]
    failed = pairs = 0
    for path in files:
        name = path.resolve().relative_to(ROOT).as_posix()
        old = subprocess.run(['git', 'show', f'{old_revision}:{name}'], cwd=ROOT, capture_output=True)
        if old.returncode:
            continue
        if new_revision:
            new = subprocess.run(['git', 'show', f'{new_revision}:{name}'], cwd=ROOT, capture_output=True,
                                 check=True).stdout
        else:
            new = path.read_bytes()
        added, why = compare(text(old.stdout), text(new))
        if why:
            failed += 1
            print(f'{name}: {why}')
        pairs += len(added) // 2
    print(f'{len(files)} files against {revision}: {failed} with other changes than whitespace and braces, '
          f'{pairs} brace pairs added')
    return 1 if failed else 0


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__.split('\n', 1)[0],
                                     formatter_class=argparse.RawDescriptionHelpFormatter, epilog=__doc__)
    parser.add_argument('paths', nargs='*', type=Path, help='files or folders (default: src/native)')
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument('--check', action='store_true', help='change nothing; exit 1 if a file is not formatted')
    mode.add_argument('--install', action='store_true', help=f'install clang-format {VERSION} into {INSTALL_DIR}')
    mode.add_argument('--verify', metavar='REV', help='compare tokens with the files at a git revision')
    parser.add_argument('--jobs', type=int, default=min(8, os.cpu_count() or 1))
    args = parser.parse_args(argv)
    if args.install:
        install()
        return 0
    files = native_files(args.paths)
    if args.verify:
        return run_verify(args.verify, files)
    return run_format(clang_format(), files, args.check, args.jobs)


if __name__ == '__main__':
    sys.exit(main())
