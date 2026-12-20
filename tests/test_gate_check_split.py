"""Cut 4 (X4MP_CHECK_STRIDE, core/gate/check_split.h): a step whose checks are strided out runs only the working
rows of the frame hook's two check blocks. The rows it runs there must be exactly the full blocks' working rows, in
their order: every call row, every conditional call and the stop rows that do the per-step work (the step clock,
the FP environment, the area jobs' release). C's tick body and the Rust twin's tables (checks_tick.rs) alike."""
import re
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
TICK_BODY = ROOT / 'src/native/engine/core/gate/tick_body.h'
CHECKS_TICK = ROOT / 'src/native/rust/engine/core/gate/checks_tick.rs'
WORKING_STOPS = ('sclock_tick', 'fpenv_tick', 'areaj_release')


def strip_comments(text):
    return re.sub(r'/\*.*?\*/', '', text, flags=re.S)


def block_after(text, start):
    """The text inside the braces opened at or after start, and the index after its closing brace."""
    open_at = text.index('{', start)
    depth = 0
    for i in range(open_at, len(text)):
        depth += {'{': 1, '}': -1}.get(text[i], 0)
        if depth == 0:
            return text[open_at + 1:i], i + 1
    raise AssertionError('unbalanced braces')


def rows(block):
    """Top-level rows of a block: ('call', name) for a bare call, ('if', condition, body) for an if row."""
    out, i = [], 0
    while True:
        m = re.compile(r'\s*(if\s*\(|([A-Za-z_]\w*)\s*\([^;]*\)\s*;)').match(block, i)
        if not m:
            assert not block[i:].strip(), block[i:i + 80]
            return out
        if m.group(2):
            out.append(('call', m.group(2)))
            i = m.end()
            continue
        depth, j = 1, m.end()
        while depth:
            depth += {'(': 1, ')': -1}.get(block[j], 0)
            j += 1
        body, i = block_after(block, j)
        out.append(('if', block[m.end():j - 1], body))


def calls_in(text):
    return [n for n in re.findall(r'([A-Za-z_]\w*)\s*\(', text) if n not in ('if', 'finish', 'gate_original_once')]


def working(full):
    """The working rows of a full block, as the names of what each runs."""
    out = []
    for row in rows(full):
        if row[0] == 'call':
            if not row[1].startswith('pin_stride_'):
                out.append(row[1])
        elif 'finish(' not in row[2]:
            out.append('+'.join(calls_in(row[2])))
        else:
            out += [n for n in WORKING_STOPS if n + '(' in row[1]]
    return out


def ran(work):
    out = []
    for row in rows(work):
        out.append(row[1] if row[0] == 'call' else '+'.join(calls_in(row[2])) if 'finish(' not in row[2]
                   else next(n for n in WORKING_STOPS if n + '(' in row[1]))
    return out


class CheckSplitRows(unittest.TestCase):
    def c_blocks(self):
        text = strip_comments(TICK_BODY.read_text(encoding='utf-8'))
        blocks, at = [], text.index('const int checks_due = stride_due && split_full')
        for _ in range(2):
            at = text.index('if (checks_due) {', at)
            full, at = block_after(text, at)
            m = re.compile(r'\s*else if \(checks_work\)\s*').match(text, at)
            self.assertTrue(m, 'each full block is followed by its working rows')
            work, at = block_after(text, m.end())
            blocks.append((full, work))
        return blocks

    def test_c_work_branches_are_the_full_blocks_working_rows(self):
        names = []
        for full, work in self.c_blocks():
            self.assertTrue(working(full))
            self.assertEqual(ran(work), working(full))
            names += ran(work)
        for stop in WORKING_STOPS:
            self.assertIn(stop, names)

    def test_rust_work_only_runs_the_same_rows(self):
        text = CHECKS_TICK.read_text(encoding='utf-8')
        works = re.search(r'let rows: \[Due; 3\] = \[([^\]]*)\]', text).group(1)
        stops = [n.strip().removeprefix('c_api::') for n in works.split(',')]
        alias = {'sclock_stop_due_c': 'sclock_tick', 'fpenv_stop_due_c': 'fpenv_tick',
                 'areaj_stop_due_c': 'areaj_release', 'refresh_and_sweep': 'hown_judge_refresh+hown_sweep'}
        rust = []
        for table in ('FIRST', 'SECOND'):
            body = re.search(r'pub const %s: &\[Step\] = &\[(.*?)\n\];' % table, text, re.S).group(1)
            for kind, args in re.findall(r'Step::(\w+)\(([^)]*)\)', body):
                names = [a.strip().removeprefix('c_api::') for a in args.split(',')]
                if kind == 'Call':
                    rust.append(alias.get(names[0], names[0].removesuffix('_c')))
                elif kind == 'When':
                    rust.append(alias.get(names[1], names[1].removesuffix('_c')))
                elif kind == 'Stop' and names[0] in stops:
                    rust.append(alias[names[0]])
        c = [n for _, work in self.c_blocks() for n in ran(work)]
        self.assertEqual(rust, c)


if __name__ == '__main__':
    unittest.main()
