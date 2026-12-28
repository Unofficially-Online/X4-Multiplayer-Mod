"""Audit the Windows gate sources for addresses computed as a base plus a 9.00 distance (no X4 needed).

The gate names X4 9.00 RVAs; X4P/X4B map each one to the running build through its rows in
src/native/engine/x4/build_table.h (x4/builds.h). A later build moves each data object, and each of a few
.text segments, by its own delta. An address computed from a mapped base plus a 9.00 distance (or a distance between
two 9.00 RVAs) is right only while both ends move alike. Two such bugs reached play: path_det_admits took the
PlayerController's vtable as the NavigationController's plus their 9.00 distance (4064 bytes off on the hotfix: no
player's controller was ever walked, a desync at 6235), and cov_in_text bounded .text with 9.00's size.

For every build in the table other than 9.00 this reports, with file:line:
  tail      X4P(A) +- B / X4B(b,A) +- B, B constant: A and A+-B in different rows (or A+-B in none)
  sum       X4P(A + ...): the sum in another row than A
  index     X4P(A)[k], k constant: A+k in another row
  sized     memcpy/memset/memcmp/hash_ok/read_local/... of a data RVA with a constant size: a byte in a row of another delta
  distance  A - B, both 9.00 RVAs: different deltas (a code offset across a .text segment, two data objects)
  minus     x - R, R a data RVA and x not a constant: a pointer turned into a base by a 9.00 RVA (path_det_admits' form)
  range     X4P(LO) and X4P(HI) of .text compared on one line: in different segments
  image     image + R without X4P (R constant, past the headers)

    python tools/dev/x4_map_audit.py            exit 1 on any finding not in ALLOWED
"""
import bisect
import re
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
sys.path.insert(0, str(HERE))
import lockstep_linux_map as L  # noqa: E402
import native_tree as T  # noqa: E402

ENGINE = ROOT / 'src/native/engine'
TABLE = ENGINE / 'x4/build_table.h'
SKIP = {'x4/build_table.h', 'x4/builds.h', 'x4/builds_linux.h'}
TEXT_END = 0x1bc1000      # .rdata's start in every accepted build: below it .text
IMAGE_SPAN = 0x6fa9000
# (file, check, code fragment): reviewed, not the bug class
ALLOWED = {
    ('session/join/join_world/events.h', 'minus', 'at-JOIN_EVQ_ROOT'): "the test fixture's head (join_evq_head_test); the game's path maps at itself",
    ('x4/talk_look/test_site.h', 'tail', 'X4B(m,TLOOK_SITE)+0x2000'): "the test's jump target: any address in reach of the hook, no place of X4",
}
STRING = re.compile(r'"(?:[^"\\\n]|\\.)*"')
CAST = r'(?:\(\s*(?:const\s+)?(?:uintptr_t|intptr_t|size_t|uint32_t|int32_t|int64_t|uint64_t|unsigned(?:\s+char)?(?:\s*\*)?|char\s*\*)\s*\)\s*)'
TERM = r'(0x[0-9a-fA-F]+[uUlL]*|[A-Za-z_]\w*)'
MINUS = re.compile(TERM + r'\s*\)?\s*-\s*' + CAST + r'?\(?\s*' + CAST + r'?' + TERM + r'(?!\s*\()')
TAIL = re.compile(r'\s*([+-])\s*(\(?\s*(?:0x[0-9a-fA-F]+|\d+)[uUlL]*(?:\s*\*\s*(?:0x[0-9a-fA-F]+|\d+)[uUlL]*)*\s*\)?|[A-Z_][A-Z0-9_]*)(?![\w(\[])')
SIZED = {'memcpy': (2, (0, 1)), 'memcmp': (2, (0, 1)), 'memset': (2, (0,)), 'hash_ok': (1, (0,)), 'read_local': (2, (0,)),
         'sample_read': (2, (0,)), 'world_hash_reader': (2, (0,)), 'join_read': (2, (0,)), 'wpr_read': (2, (0,))}
NOT_RVA = {'INT32_MAX', 'INT32_MIN', 'UINT32_MAX', 'SIZE_MAX'}


def builds(table_text):
    """[(name, rows)] for every build after 9.00: rows (start, end, delta) of its forward map."""
    out = []
    for m in re.finditer(r'static const x4_segment (x4b\d+)_forward\[[^\]]*\]=\{(.*?)\};', table_text, re.S):
        rows = [(int(a, 16), int(b, 16), int(d)) for a, b, d in re.findall(r'\{0x([0-9a-f]+)u,0x([0-9a-f]+)u,(-?\d+)\}', m.group(2))]
        out.append((m.group(1), rows))
    return out


class Map:
    def __init__(self, rows):
        self.rows, self.starts = rows, [r[0] for r in rows]

    def delta(self, rva):
        """The row's delta, 0 below the first section, None outside every row."""
        if rva < 0x1000:
            return 0
        i = bisect.bisect_right(self.starts, rva) - 1
        return self.rows[i][2] if i >= 0 and self.rows[i][0] <= rva < self.rows[i][1] else None


def group_end(text, open_at):
    depth = 0
    for j in range(open_at, len(text)):
        depth += {'(': 1, ')': -1}.get(text[j], 0)
        if depth == 0:
            return j + 1
    return None


def split_args(inner):
    out, depth, cur = [], 0, ''
    for c in inner:
        if c == ',' and depth == 0:
            out.append(cur)
            cur = ''
            continue
        depth += {'(': 1, ')': -1}.get(c, 0)
        cur += c
    return out + [cur]


def mapped(text):
    """(start, end, rva expression) of every X4P(...) and X4B(base, ...)"""
    for m in re.finditer(r'\bX4([PB])\(', text):
        end = group_end(text, m.end() - 1)
        if end is None:
            continue
        inner = text[m.end():end - 1]
        if m.group(1) == 'B':
            parts = split_args(inner)
            if len(parts) != 2:
                continue
            inner = parts[1]
        yield m.start(), end, inner


def audit(sources, rows, macros=None):
    """[(file, line, check, fragment, detail)] over {file name: text} for one build's rows."""
    macros = macros if macros is not None else L.collect_macros(sources.values())
    mp, found = Map(rows), []

    def ev(expr):
        return L.evaluate(expr, macros)

    for name, raw in sources.items():
        text = STRING.sub('""', L.COMMENT.sub(lambda mm: re.sub(r'[^\n]', ' ', mm.group(0)), raw))

        def add(pos, check, fragment, detail):
            frag = re.sub(r'\s+', '', fragment)[:80]
            if (name, check, frag) not in ALLOWED:
                found.append((name, text.count('\n', 0, pos) + 1, check, frag, detail))

        for start, end, inner in mapped(text):
            a = ev(inner)
            if a is None or not 0x1000 <= a < IMAGE_SPAN:
                continue
            da = mp.delta(a)
            t = TAIL.match(text, end)
            if t:
                b = ev(t.group(2))
                if b is not None:
                    at = a + b if t.group(1) == '+' else a - b
                    if mp.delta(at) != da:
                        add(start, 'tail', text[start:t.end()], '%x (%s) and %x (%s)' % (a, da, at, mp.delta(at)))
            k = re.match(r'\s*\[([^\]]+)\]', text[end:])
            if k:
                idx = ev(k.group(1))
                if idx and mp.delta(a + idx) not in (da, None):
                    add(start, 'index', text[start:end + k.end()], '%x (%s) and %x (%s)' % (a, da, a + idx, mp.delta(a + idx)))
            body = re.sub(r'^\s*\((.*)\)\s*$', r'\1', inner.strip())
            parts = re.split(r'(?<=[\w)])\s*\+\s*', body)
            if len(parts) > 1:
                first = ev(parts[0])
                if first is not None and first >= 0x1000 and mp.delta(first) != da:
                    add(start, 'sum', text[start:end], '%x (%s) and %x (%s)' % (first, mp.delta(first), a, da))
        for m in re.finditer(r'\b(' + '|'.join(SIZED) + r')\s*\(', text):
            end = group_end(text, m.end() - 1)
            if end is None:
                continue
            args = split_args(text[m.end():end - 1])
            size_at, candidates = SIZED[m.group(1)]
            if len(args) <= size_at:
                continue
            size = ev(args[size_at])
            if size is None or size <= 0 or size > 0x100000:
                continue
            for ci in candidates:
                found_x = list(mapped(args[ci]))
                if not found_x:
                    continue
                s0, e0, inner = found_x[0]
                a = ev(inner)
                if a is None or a < TEXT_END or a >= IMAGE_SPAN:
                    continue
                rest = args[ci][e0:].strip().rstrip(')').strip()
                off = ev(rest[1:]) if rest[:1] == '+' else (-ev(rest[1:]) if rest[:1] == '-' and ev(rest[1:]) is not None else 0)
                if off is None:
                    continue
                da = mp.delta(a)
                bad = [a + off + j for j in range(size) if mp.delta(a + off + j) not in (da, None)]
                if bad:
                    add(m.start(), 'sized', text[m.start():end], '%x+%d: %x has %s, the base %s' % (a + off, size, bad[0], mp.delta(bad[0]), da))
        for m in MINUS.finditer(text):
            if m.group(1) in NOT_RVA:
                continue
            x, y = ev(m.group(1)), ev(m.group(2))
            line = text[text.rfind('\n', 0, m.start()) + 1:text.find('\n', m.start())].strip()
            if y is None or not 0x1000 <= y < IMAGE_SPAN or line.startswith('#'):
                continue
            if x is None:
                if y >= TEXT_END:
                    add(m.start(), 'minus', m.group(0), 'a pointer less the 9.00 RVA %x' % y)
            elif 0x1000 <= x < IMAGE_SPAN and mp.delta(x) != mp.delta(y):
                add(m.start(), 'distance', m.group(0), '%x (%s) - %x (%s)' % (x, mp.delta(x), y, mp.delta(y)))
        for ln, line in enumerate(text.splitlines(), 1):
            if not re.search(r'[<>]', line):
                continue
            vals = [ev(inner) for _, _, inner in mapped(line)]
            vals = [v for v in vals if v is not None and 0x1000 <= v < TEXT_END]
            if len(vals) >= 2 and len({mp.delta(v) for v in vals}) > 1:
                frag = re.sub(r'\s+', '', line)[:80]
                if (name, 'range', frag) not in ALLOWED:
                    found.append((name, ln, 'range', frag, ' '.join('%x (%s)' % (v, mp.delta(v)) for v in vals)))
        for m in re.finditer(r'(?<![\w.>])image\s*\+\s*', text):
            t = re.match(r'\(?\s*' + TERM, text[m.end():])
            v = ev(t.group(1)) if t else None
            if v is not None and 0x1000 <= v < IMAGE_SPAN:
                add(m.start(), 'image', text[m.start():m.end() + t.end()], 'image + %x without X4P' % v)
    return found


def gate_sources():
    return {T.relative(f): f.read_text(encoding='utf-8', errors='replace') for f in T.gate_sources()
            if T.relative(f) not in SKIP}


def main():
    sources = gate_sources()
    macros = L.collect_macros(sources.values())
    total = 0
    for name, rows in builds(TABLE.read_text()):
        found = audit(sources, rows, macros)
        total += len(found)
        print('%s: %d rows, %d finding(s)' % (name, len(rows), len(found)))
        for f in found:
            print('  %s:%d %s %s  %s' % f)
    return 1 if total else 0


if __name__ == '__main__':
    sys.exit(main())
