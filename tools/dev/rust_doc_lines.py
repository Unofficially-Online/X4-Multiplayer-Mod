"""Every function of the Rust engine has a short doc comment (owner's rule, RESHAPE\\PORT.md 2.1 item 12).

One `///` line above every fn, private ones and methods included, saying what it does; a second line only for
something a caller must know. The compiler finds a missing one (missing_docs, missing_docs_in_private_items in
src/native/rust/engine and src/native/rust/perf_engine); this tool finds one that runs past two lines.

  python tools/dev/rust_doc_lines.py [paths...]   (default: engine and perf_engine; c_api.rs is the macro's)
Exit 1 and one line per function when any is missing or longer than two lines.
"""
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
FN = re.compile(r'^\s*(?:pub(?:\([^)]*\))?\s+)?(?:const\s+)?(?:unsafe\s+)?(?:extern\s+"[^"]+"\s+)?fn\s+(\w+)')
MAX_LINES = 2


def problems(path):
    lines = path.read_text(encoding='utf-8').splitlines()
    found = []
    for number, line in enumerate(lines):
        match = FN.match(line)
        if not match:
            continue
        above = number - 1
        while above >= 0 and lines[above].strip().startswith('#['):
            above -= 1
        docs = 0
        while above >= 0 and lines[above].strip().startswith('///'):
            docs += 1
            above -= 1
        if docs == 0:
            found.append(f'{path}:{number + 1}: fn {match.group(1)}: no doc line')
        elif docs > MAX_LINES:
            found.append(f'{path}:{number + 1}: fn {match.group(1)}: {docs} doc lines (at most {MAX_LINES})')
    return found


def main(argv):
    roots = [Path(a) for a in argv] or [ROOT / 'src/native/rust/engine', ROOT / 'src/native/rust/perf_engine']
    found = []
    for root in roots:
        files = [root] if root.is_file() else sorted(root.rglob('*.rs'))
        for path in files:
            if path.name == 'c_api.rs' or 'target' in path.parts:
                continue
            found += problems(path)
    for line in found:
        print(line)
    return 1 if found else 0


if __name__ == '__main__':
    sys.exit(main(sys.argv[1:]))
