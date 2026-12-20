"""Generate the gate's per-build table (src/native/engine/x4/build_table.h) for a second X4 build.

The gate's sources name X4 9.00 RVAs. For another build this tool
  1. derives the address map (tools/dev/x4_build_map.py: .text segments from the aligned
     functions, references decoded from every aligned pair, a whole-image comparison),
  2. matches every vtable by its RTTI (type name, offset, constructor displacement offset),
  3. maps every RVA the gate sources name in .rdata/.data/_RDATA: an exact reference, a
     vtable, or the object around a reference whose bytes agree through the map,
  4. finds every SHA-256 pin of the sources in the base image (the numbers near the hash),
     proves the pinned range equivalent in the build (the same bytes except decoded
     references, relocated pointers and RVA fields that map) and records the build's hash,
  5. writes the table: identities, segments (base start, base end, delta) sorted for both
     directions, the pin translations; and a JSON summary for the launcher and the report.

It fails (exit 1) on any gate RVA it cannot map, any pin range that is not equivalent, and any
unexplained difference inside a pinned range. Rows hold addresses, lengths and hashes only.

  python tools/dev/x4_build_table.py --base <9.00 X4.exe> --build <new X4.exe> \
      --name "9.00 hotfix 634655" --number 634655 --steam 27093066 --write
"""
import argparse
import bisect
import collections
import hashlib
import json
import re
import struct
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
sys.path.insert(0, str(HERE))
import x4_build_map as M  # noqa: E402
import lockstep_linux_map as L  # noqa: E402
import native_tree as T  # noqa: E402

ENGINE = ROOT / 'src/native/engine'
HEADER = ENGINE / 'x4/build_table.h'
SUMMARY = ROOT / 'src/lockstep/launcher/x4_builds.py'
# test files that are no module's test: shared helpers and the rotation library's XML fixtures
TEST_HELPERS = {'test_fp_attack_scenario.h', 'test_fp_redirect_vectors.h', 'test_wide_snprintf.h',
                'test_rotation_xml_input.c', 'test_rotation_xml_scope.c'}
BASE_BUILD = {'name': '9.00', 'number': 611726, 'steam': 23660954}


# ------------------------------------------------------------------ sources

COMMENT = re.compile(r'/\*.*?\*/|//[^\n]*', re.S)
STRING = re.compile(r'"(?:[^"\\\n]|\\.)*"')
NUMBER = re.compile(r'(?<![\w.])(0x[0-9a-fA-F]+|\d+)(?:[uU](?:ll|LL|l|L)?|(?:ll|LL|l|L)[uU]?)?(?![\w.])')
SHA = re.compile(r'"([0-9a-f]{64})"')
DEFINE_SHA = re.compile(r'#\s*define\s+([A-Za-z_]\w*)\s+"([0-9a-f]{64})"')
IDENT = re.compile(r'\b[A-Za-z_]\w*\b')


def source_files():
    files = T.gate_sources()
    tests = [f for f in T.test_sources(suffixes=('.h', '.c')) if f.name not in TEST_HELPERS]
    return [f for f in files if f != HEADER], tests


FACTS = ENGINE / 'x4/generated/facts.h'
FACT_LINE = re.compile(r'\s*(?:#define\s+([A-Za-z_]\w*)|static\s+const\s+[\w\s*]+?\b([A-Za-z_]\w*)\s*(?:\[[^\]]*\])?\s*=)')
_facts_texts = {}


def is_facts(path):
    path = Path(path)
    return path.name == 'facts.h' and path.parent.name == 'generated' and path.parent.parent.name == 'x4'


def source_text(path):
    """A source's text; the generated facts (<engine>/x4/generated/facts.h, of this tree or of another, as
    native_scan_check.py --tree reads a base revision) only as far as the other sources of its tree use them."""
    path = Path(path)
    if not is_facts(path):
        return path.read_text(encoding='utf-8', errors='replace')
    key = path.resolve()
    if key not in _facts_texts:
        engine = path.parents[2]
        others = T.gate_sources(engine) + [f for f in T.test_sources(engine, suffixes=('.h', '.c')) if f.name not in TEST_HELPERS]
        used = set()
        for f in others:
            if not is_facts(f):
                used.update(IDENT.findall(STRING.sub('""', COMMENT.sub(' ', f.read_text(encoding='utf-8', errors='replace')))))
        text = path.read_text(encoding='utf-8', errors='replace')
        used.update(rust_pinned_facts(text, engine.parent / 'rust'))
        _facts_texts[key] = used_facts(text, used)
    return _facts_texts[key]


RUST_SHA = re.compile(r'c"([0-9a-f]{64})"')


def rust_pinned_facts(facts_text, rust):
    """The facts of the generated header whose SHA-256 pin a Rust source of the tree checks by its digest (a Rust
    module's mem::hash_ok_at with the fact's bytes); without this a Rust-only pin gets no row and is refused on every
    later build. The generated bindings themselves do not count."""
    shas = set()
    if rust.is_dir():
        for f in rust.rglob('*.rs'):
            if 'target' in f.parts or f.name == 'generated.rs':
                continue
            shas.update(RUST_SHA.findall(f.read_text(encoding='utf-8', errors='replace')))
    names = set()
    for line in facts_text.split('\n'):
        m = FACT_LINE.match(line)
        if m and any(x in shas for x in SHA.findall(line)):
            names.add(m.group(1) or m.group(2))
    return names | rust_named_facts(facts_text, rust)


RUST_MOD = re.compile(r'^pub mod (\w+) \{', re.M)
RUST_CONST = re.compile(r'^\s*pub const ([A-Z][A-Z0-9_]*): (?:Global|Function|Site)\b', re.M)


def rust_named_facts(facts_text, rust):
    """The facts a Rust source names (its class or area and the constant, as x4::data::<area>::...::NAME): their C
    names X4_RVA_<AREA>_<NAME>, so a global or a function only Rust reads is mapped on the later builds too; and a
    pinned function a Rust source checks by name (pin_ok(&<area>::...::pin::NAME)): the fact whose digest the
    constant's definition carries, so its pin gets a row on the later builds too."""
    gen = rust / 'x4/src/generated.rs'
    if not gen.is_file():
        return set()
    text = gen.read_text(encoding='utf-8', errors='replace')
    defined = set(re.findall(r'#define\s+(X4_RVA_\w+)', facts_text))
    mods = [(mm.start(), mm.group(1)) for mm in RUST_MOD.finditer(text)]
    starts = [a for a, _ in mods]
    by_name = collections.defaultdict(set)   # NAME -> {area}
    digests = collections.defaultdict(set)   # (NAME, area) -> {digest of the constant's definition}
    for mm in RUST_CONST.finditer(text):
        i = bisect.bisect_right(starts, mm.start()) - 1
        if i >= 0:
            by_name[mm.group(1)].add(mods[i][1])
            end = text.find(';', mm.end())
            digests[(mm.group(1), mods[i][1])].update(RUST_SHA.findall(text[mm.end():end if end >= 0 else None]))
    shas = set()
    used = set()
    for f in rust.rglob('*.rs'):
        if 'target' in f.parts or f.name == 'generated.rs':
            continue
        idents = set(IDENT.findall(COMMENT.sub(' ', f.read_text(encoding='utf-8', errors='replace'))))
        for name in idents & by_name.keys():
            for area in by_name[name] & idents:
                c = f'X4_RVA_{area.upper()}_{name}'
                if c in defined:
                    used.add(c)
                shas.update(digests.get((name, area), ()))
    if shas:
        for line in facts_text.split('\n'):
            m = FACT_LINE.match(line)
            if m and any(x in shas for x in SHA.findall(line)):
                used.add(m.group(1) or m.group(2))
    return used


def used_facts(text, used):
    """The generated header with the lines of every fact no other source names blanked (their newlines kept). The
    header holds every fact the data files name, most of them unused; a fact enters the build table (a pin, a data
    row) when a module uses it, as when its number stood in the module. `used`: the names the other sources use."""
    lines = text.split('\n')
    code = STRING.sub('""', COMMENT.sub(lambda mm: re.sub(r'[^\n]', ' ', mm.group(0)), text)).split('\n')
    # Each line belongs to the fact its declaration (or the block it opens) defines; the facts a kept fact names are
    # kept too (a site list's function, a table's count).
    owner, current, depth = [], None, 0
    for line in code:
        m = FACT_LINE.match(line) if depth == 0 else None
        if m:
            current = m.group(1) or m.group(2)
        owner.append(current if depth or m else None)
        if not line.lstrip().startswith('#'):
            depth += line.count('{') - line.count('}')
        if depth <= 0:
            depth, current = 0, None
    names = {o for o in owner if o}
    keep = {n for n in names if n in used}
    while True:
        grown = set(keep)
        for line, o in zip(code, owner):
            if o in keep:
                grown.update(n for n in IDENT.findall(line) if n in names)
        if grown == keep:
            break
        keep = grown
    return '\n'.join(line if (o is None or o in keep) else '' for line, o in zip(lines, owner))


def stripped(path):
    text = COMMENT.sub(lambda mm: re.sub(r'[^\n]', ' ', mm.group(0)), source_text(path))
    return text


SOURCES_LINE = re.compile(r'\* sources (0x[0-9a-f]+-0x[0-9a-f]+(?:,0x[0-9a-f]+-0x[0-9a-f]+)*) sha256 ([0-9a-f]{64})')
PLACED_LINE = re.compile(r'\* placed in the base sha256 ([0-9a-f]{64})')


def data_ranges(image):
    """The 9.00 image's sections whose RVAs the table maps one by one (not code, not .pdata, .reloc or .rsrc)."""
    return [(a, b) for n, a, b, _r in image.sections if n not in ('.text', '.pdata', '.reloc', '.rsrc')]


def source_inputs(ranges):
    """The digest of what the table takes from the sources, however they are laid out: their pin hashes, the RVAs
    they name in X4's data (code RVAs are left out: the code segments map every one), their byte literals, the virtual
    players' regions and the exact reciprocal windows. tests/test_x4_build_table_sources.py compares it with the one
    the header records, so a change that needs `--write` cannot land unnoticed."""
    files, tests = source_files()
    texts = [stripped(f) for f in files + tests]
    macros = L.collect_macros(texts)
    lo, hi = min(a for a, _b in ranges), max(b for _a, b in ranges)
    data = sorted(v for v in all_constants(files + tests, macros, lo, hi) if any(a <= v < b for a, b in ranges))
    shas = sorted({mm.group(1) for t in texts for mm in SHA.finditer(t)})
    literals = set()
    for f in files + tests:
        text = source_text(f)
        for mm in ESC_BYTES.finditer(text):
            literals.add(''.join(re.findall(r'\\x([0-9a-fA-F]{2})', mm.group(1))).lower())
        for mm in ARR_BYTES.finditer(text):
            literals.add(''.join(f'{int(h, 16):02x}' for h in re.findall(r'0x([0-9a-fA-F]{1,2})', mm.group(1))))
    body = json.dumps([data, shas, sorted(x for x in literals if len(x) >= 8), byte_ranges(), xrcp_windows()])
    return hashlib.sha256(body.encode()).hexdigest()


def placed_inputs(pins, literals):
    """The digest of the sources' pins and byte literals as the base image places them (each pin's hash, RVA and
    length; each literal's RVA, bytes and strictness): numbers near a hash or a literal choose its place."""
    body = json.dumps([sorted([sha, a, n] for sha, (a, n, _w) in pins.items()),
                       sorted({(a, lit.hex(), bool(strict)) for a, lit, _w, strict in literals})])
    return hashlib.sha256(body.encode()).hexdigest()


def base_inputs(old):
    """placed_inputs of the sources as they are, on the base image `old` (an x4_build_map.Image)."""
    files, tests = source_files()
    macros = L.collect_macros([stripped(f) for f in files + tests])
    pins, _rest = find_pins(files + tests, old, macros)
    return placed_inputs(pins, find_byte_literals(files + tests, old, macros))


def gate_constants(files, macros, lo, hi):
    """Integer literals in [lo, hi) that the code (not comments or strings) names, and the values of image+EXPR."""
    found = collections.defaultdict(set)
    for f in files:
        text = STRING.sub('""', stripped(f))
        for mm in NUMBER.finditer(text):
            v = int(mm.group(1), 0) if mm.group(1).lower().startswith('0x') else int(mm.group(1))
            if lo <= v < hi:
                found[v].add(f.name)
        for mm in L.IMAGE_REF.finditer(text):
            v = L.evaluate(mm.group(1), macros)
            if v is not None and lo <= v < hi:
                found[v].add(f.name)
    return found


RUST = ROOT / 'src/native/rust'
RUST_HEX = re.compile(r'(?<![\w.])0x([0-9a-fA-F][0-9a-fA-F_]*)(?:u8|u16|u32|u64|usize|i8|i16|i32|i64|isize)?(?![\w.])')
NOT_AN_RVA = 'x4_build_table: not an RVA'


def rust_constants(lo, hi, rust=RUST):
    """Hex literals in [lo, hi) that the Rust sources' code names (x4_needs.rs consts and the like: a module's own
    9.00 RVAs written as numbers, not as x4::data facts): without them a global only Rust reads got no row and its
    9.00 RVA was used as it is on the later builds (the bank writer's .bss stacks on 634655, 18 Dec). The generated
    bindings count through rust_named_facts; a line marked NOT_AN_RVA (a float's bits) is skipped."""
    found = collections.defaultdict(set)
    if not rust.is_dir():
        return found
    for f in sorted(rust.rglob('*.rs')):
        if 'target' in f.parts or f.name == 'generated.rs':
            continue
        raw = f.read_text(encoding='utf-8', errors='replace').split('\n')
        code = STRING.sub('""', COMMENT.sub(lambda mm: re.sub(r'[^\n]', ' ', mm.group(0)), '\n'.join(raw))).split('\n')
        for line, text in zip(raw, code):
            if NOT_AN_RVA in line:
                continue
            for mm in RUST_HEX.finditer(text):
                v = int(mm.group(1).replace('_', ''), 16)
                if lo <= v < hi:
                    found[v].add(f.name)
    return found


def all_constants(files, macros, lo, hi):
    """gate_constants of the C sources and rust_constants, merged."""
    found = gate_constants(files, macros, lo, hi)
    for v, where in rust_constants(lo, hi).items():
        found[v] |= where
    return found


def numbers_in(text, macros):
    vals = []
    for mm in NUMBER.finditer(STRING.sub('""', text)):
        g = mm.group(1)
        vals.append(int(g, 16) if g.lower().startswith('0x') else int(g))
    for mm in IDENT.finditer(STRING.sub('""', text)):
        if mm.group(0) in macros:
            v = L.evaluate(mm.group(0), macros)
            if v is not None:
                vals.append(v)
    out = []
    for v in vals:
        if v not in out:
            out.append(v)
    return out


class Statements:
    """The statements around a place of one stripped source text, the same however the code is laid out in lines
    (tools/dev/native_format.py breaks long lines): STATEMENTS_BEFORE ';' before the place up to STATEMENTS_AFTER
    after it (a brace the formatter adds does not count)."""

    def __init__(self, text):
        self.text = text
        code = STRING.sub(lambda mm: '"' + ' ' * (len(mm.group(0)) - 2) + '"', text)
        self.ends = [mm.start() for mm in re.finditer(';', code)]
        self.starts = [0]
        for line in text.split('\n'):
            self.starts.append(self.starts[-1] + len(line) + 1)

    def bounds(self, pos):
        k = bisect.bisect_left(self.ends, pos)
        lo = self.ends[k - STATEMENTS_BEFORE - 1] + 1 if k - STATEMENTS_BEFORE - 1 >= 0 else 0
        hi = self.ends[k + STATEMENTS_AFTER] + 1 if k + STATEMENTS_AFTER < len(self.ends) else len(self.text)
        return lo, hi

    def around(self, pos):
        lo, hi = self.bounds(pos)
        return self.text[lo:hi]

    def around_line(self, i, column=0):
        return self.around(self.starts[i] + column)


STATEMENTS_BEFORE = 6
STATEMENTS_AFTER = 1


def find_pins(files, old, macros):
    """{sha: (rva, length, [file:line])} for every 64-hex string of the sources that hashes a base range
    named by numbers near it (on its lines or in its statements); the rest are returned as not image pins (file
    hashes, text hashes, ...)."""
    texts = {f: stripped(f) for f in files}
    lines_of = {f: t.split('\n') for f, t in texts.items()}
    statements_of = {f: Statements(t) for f, t in texts.items()}
    raw_lines = {f: source_text(f).split('\n') for f in files}
    uses = collections.defaultdict(list)   # macro name -> [(file, line index)]
    defined = {}
    for f, t in texts.items():
        for mm in DEFINE_SHA.finditer(t):
            defined[mm.group(1)] = mm.group(2)
    if defined:
        pat = re.compile(r'\b(' + '|'.join(map(re.escape, defined)) + r')\b')
        for f, t in texts.items():
            for i, line in enumerate(lines_of[f]):
                for mm in pat.finditer(line):
                    uses[mm.group(1)].append((f, i))
    cache = {}

    def sha_of(a, n):
        key = (a, n)
        if key not in cache:
            cache[key] = hashlib.sha256(old.img[a:a + n]).hexdigest()
        return cache[key]

    def attempt(sha, windows):
        for text in windows:
            vals = numbers_in(text, macros)
            rvas = [v for v in vals if 0x1000 <= v < old.image_size]
            for a in rvas:
                for b in vals:
                    for n in (b, b - a):
                        if 0 < n <= 0x400000 and a + n <= old.image_size and sha_of(a, n) == sha:
                            return a, n
        return None

    pins, other = {}, {}
    for f, t in texts.items():
        lines = lines_of[f]
        for i, line in enumerate(lines):
            for mm in SHA.finditer(line):
                sha = mm.group(1)
                where = f'{T.relative(f)}:{i + 1}'
                if sha in pins:
                    pins[sha][2].append(where)
                    continue
                windows = [line, '\n'.join(lines[max(0, i - 2):i + 1]), '\n'.join(lines[max(0, i - 8):i + 3])]
                dm = DEFINE_SHA.search(line)
                if dm:
                    for uf, ui in uses.get(dm.group(1), ()):
                        ul = lines_of[uf]
                        windows += [ul[ui], '\n'.join(ul[max(0, ui - 3):ui + 2]), '\n'.join(ul[max(0, ui - 12):ui + 4])]
                windows.append(statements_of[f].around_line(i, mm.start()))
                if dm:
                    windows += [statements_of[uf].around_line(ui) for uf, ui in uses.get(dm.group(1), ())]
                hit = attempt(sha, windows)
                if hit:
                    pins[sha] = (hit[0], hit[1], [where])
                else:
                    raw = raw_lines[f]
                    wide = '\n'.join(windows[2:]) + '\n' + '\n'.join(raw[max(0, i - 8):i + 3])
                    other.setdefault(sha, []).append((where, wide))
    # A hash over a window around a named site (site-k .. site+j, the tail after a call, ...): every start from 0x80
    # before to 0x10 after a number of its lines (comments included) with every length up to 0x100, or a length named
    # by another number less up to 0x10.
    rest = {}
    parsed = {}
    for row in L.extract_sites(files)[0]:
        if row['sha256'] and row['rva'] is not None and row['length']:
            parsed.setdefault(row['sha256'], (row['rva'], row['length']))
    for sha, places in other.items():
        hit = None
        a = parsed.get(sha)
        if a and 0 < a[1] <= 0x400000 and sha_of(a[0], a[1]) == sha:
            pins[sha] = (a[0], a[1], [w for w, _ in places])
            continue
        for _where, window in places:
            vals = numbers_in(window, macros)
            sizes = sorted({w - j for w in vals for j in range(0, 0x11) if 0x100 < w - j <= 0x4000})
            for v in vals:
                if not 0x1000 <= v < old.image_size:
                    continue
                for start in range(v - 0x80, v + 0x11):
                    data = old.img[start:start + 0x100]
                    for n in range(1, len(data) + 1):
                        if hashlib.sha256(data[:n]).hexdigest() == sha:
                            hit = (start, n)
                            break
                    for n in sizes if not hit else ():
                        if sha_of(start, n) == sha:
                            hit = (start, n)
                            break
                    if hit:
                        break
                if hit:
                    break
            if hit:
                break
        if hit:
            pins[sha] = (hit[0], hit[1], [w for w, _ in places])
        else:
            rest[sha] = [w for w, _ in places]
    return pins, rest


# ------------------------------------------------------------------ mapping

def map_data(r, vt_rows, value):
    """(delta, how) for a base RVA outside .text, or (None, why)."""
    old, new = r['old'], r['new']
    seen = r['anchors'].seen
    if value in seen:
        return seen[value][0] - value, 'reference'
    starts = r['vt_starts']
    i = bisect.bisect_right(starts, value) - 1
    if i >= 0 and vt_rows[i][0] <= value < vt_rows[i][1]:
        return vt_rows[i][2], 'vtable'
    keys = r['anchor_keys']
    j = bisect.bisect_right(keys, value) - 1
    if j < 0:
        return None, 'no reference below'
    a = keys[j]
    d = seen[a][0] - a
    b = keys[j + 1] if j + 1 < len(keys) else None
    raw_end = next(s[3] for s in old.sections if s[1] <= value < s[2])
    matcher = r['matcher']
    if value + 4 <= raw_end:
        # The object of the reference below reaches it: its bytes match through the value's 4 bytes, and the
        # reference above (if its delta differs) does not reach back over it.
        if matcher.forward(a, value + 4, d) >= value + 4:
            if b is None or seen[b][0] - b == d or matcher.backward(value, b, seen[b][0] - b) > value:
                return d, f'object at {a:x}'
        # An inner byte of the object a reference names, before the next reference (the globals of .data are
        # reordered one by one between links: a dword's last byte, its next neighbour moved elsewhere).
        if b is not None and value < b and matcher.forward(a, value + 1, d) >= value + 1 and value - a < 16:
            return d, f'inside the object at {a:x}'
        # Else a window of 32 bytes around it matches under exactly one delta of the references nearby.
        lo, hi = bisect.bisect_left(keys, value - 0x20000), bisect.bisect_right(keys, value + 0x20000)
        deltas = sorted({seen[k][0] - k for k in keys[lo:hi]})
        good = [dd for dd in deltas if matcher.forward(value - 16, value + 16, dd) >= value + 16]
        if len(good) == 1:
            return good[0], f'window ({len(deltas)} deltas nearby)'
        return None, f'bytes from the reference {a:x} (delta {d:+#x}) do not reach it; window deltas {good[:4]}'
    if b is not None and seen[b][0] - b == d:
        return d, f'between references {a:x} and {b:x}'
    return None, f'uninitialized, between {a:x} ({d:+#x}) and {b:x} ({seen[b][0] - b if b else 0:+#x})'


def extent(r, value, d, cap):
    """End of the run from `value` that matches with delta d, at most `cap`; at least value + 1."""
    old = r['old']
    raw_end = next((s[3] for s in old.sections if s[1] <= value < s[2]), value + 1)
    if value >= raw_end:
        # Uninitialized data has no bytes to match: up to the next reference when that one moved by the same delta
        # (the block between them moved as one; a member of an object the sources name, such as a queue's +8).
        seen, keys = r['anchors'].seen, r['anchor_keys']
        k, end = bisect.bisect_right(keys, value), value + 1
        while k < len(keys) and keys[k] < value + 0x1000 and seen[keys[k]][0] - keys[k] == d:   # references that moved alike
            end = keys[k] + 8
            k += 1
        if k < len(keys) and keys[k] < end:
            end = keys[k]
        # ... and short of a place in the build that another reference (moved by another delta) names there: the
        # hotfix put .bss globals of one neighbourhood in another order (634655: 0x6cf1d30 went between 0x6cf1d38's
        # and 0x6cf1d50's new places).
        for kk in keys[bisect.bisect_left(keys, value - 0x10000):bisect.bisect_right(keys, value + 0x10000)]:
            t = seen[kk][0]
            if value + d < t < end + d and seen[kk][0] - kk != d:
                end = t - d
        return max(value + 1, min(end, value + 0x1000))
    return max(value + 1, r['matcher'].forward(value, min(cap, raw_end), d))


def range_equivalent(r, a, n, d):
    """Base range [a, a+n) against build [a+d, a+d+n): offsets of unexplained differing bytes."""
    old, new, m = r['old'], r['new'], r['map']
    x, y = old.img[a:a + n], new.img[a + d:a + d + n]
    if x == y:
        return []
    bad, k = [], 0
    matcher = r['matcher']
    while k < n:
        if x[k] == y[k]:
            k += 1
            continue
        at = a + k
        e = M.field_explained(at, r['fields'], m) or (M.redecoded(old, new, at, d, m) if d == m.tmap(at) - at else 0) \
            or matcher.field_end(at, d) or build_number(r, at, d)
        if e:
            k = e - a
            continue
        bad.append(k)
        k += 1
    return bad


def build_number(r, at, d):
    """A field holding X4's own build number (the version stamp of saves and reports): base -> build."""
    for back in range(4):
        f = at - back
        if struct.unpack_from('<I', r['old'].img, f)[0] == BASE_BUILD['number'] and \
                struct.unpack_from('<I', r['new'].img, f + d)[0] == r['number']:
            return f + 4
    return 0


def build(base, build_exe, name, number, steam):
    r = M.derive(base, build_exe)
    r['number'] = number
    old, new = r['old'], r['new']
    problems = list(r['vt_problems'])
    for seg in r['segs']:
        if seg[2] % 16:
            problems.append(f'.text segment {seg[0]:x}..{seg[1]:x} moves by {seg[2]:#x}, not a multiple of 16 '
                            '(the gate aligns some 16-byte compare-and-swap blocks in 9.00 RVAs)')
    if r['anchors'].conflicts:
        problems.append(f'{len(r["anchors"].conflicts)} conflicting references')
    if r['disagree']:
        problems.append(f'{len(r["disagree"])} references into .text disagree with the segments')
    vt_rows = r['vt_rows']
    r['vt_starts'] = [v[0] for v in vt_rows]
    r['anchor_keys'] = sorted(r['anchors'].seen)
    text_segs = r['segs']
    m = r['map']
    r['matcher'] = M.Matcher(old, new, m)
    files, tests = source_files()
    texts = [stripped(f) for f in files + tests]
    macros = L.collect_macros(texts)
    ts, te = old.text()
    # 1. every gate RVA
    consts = all_constants(files + tests, macros, 0x1000, old.image_size)
    data_rows, text_notes, unmapped = [], [], []
    changed = sorted(r['changed_ranges'])
    for v, where in sorted(consts.items()):
        if ts <= v < te:
            for a, b in changed:
                if a <= v < b:
                    text_notes.append(f'{v:x} lies in the changed function {a:x}..{b:x} ({", ".join(sorted(where)[:3])})')
            continue
        sec = next((s[0] for s in old.sections if s[1] <= v < s[2]), None)
        if sec in (None, '.pdata', '.reloc', '.rsrc'):
            continue
        d, how = map_data(r, vt_rows, v)
        if d is None:
            unmapped.append((v, sec, how, sorted(where)))
        else:
            data_rows.append((v, d, how, sec))
    # A second pass for the rest: an object that holds a pointer to one mapped above (a table of {pointer, id}
    # entries) matches once that pointer's target is known.
    if unmapped:
        known = {v: v + d for v, d, _h, _s in data_rows}
        r['matcher'] = M.Matcher(old, new, lambda rva: m(rva) if m(rva) is not None else known.get(rva))
        again = []
        for v, sec, how, where in unmapped:
            d, how2 = map_data(r, vt_rows, v)
            if d is None:
                again.append((v, sec, how, where))
            else:
                data_rows.append((v, d, how2 + ' (second pass)', sec))
        unmapped = again
        r['matcher'] = M.Matcher(old, new, m)
    # 2. pins
    pins, other = find_pins(files + tests, old, macros)
    pin_rows, pin_problems, same, same_pins = [], [], 0, []
    for sha, (a, n, where) in sorted(pins.items(), key=lambda kv: kv[1][:2]):
        if ts <= a < te:
            seg = m.tmap.find(a)
            seg_end = m.tmap.find(a + n - 1)
            if seg is None or seg_end is None or seg[2] != seg_end[2]:
                pin_problems.append(f'{a:x}+{n} crosses a segment boundary ({where[0]})')
                continue
            d = seg[2]
            for c0, c1 in changed:
                if a < c1 and c0 < a + n:
                    pin_problems.append(f'{a:x}+{n} overlaps the changed function {c0:x}..{c1:x} ({where[0]})')
        else:
            dd, how = map_data(r, vt_rows, a)
            if dd is None:
                pin_problems.append(f'{a:x}+{n} (data) unmapped: {how} ({where[0]})')
                continue
            d = dd
        bad = range_equivalent(r, a, n, d)
        if bad:
            pin_problems.append(f'{a:x}+{n} differs at +{",+".join(f"{k:x}" for k in bad[:6])} ({where[0]}): '
                                f'{M.describe(r, a + bad[0]) if ts <= a < te else ""}')
            continue
        new_sha = hashlib.sha256(new.img[a + d:a + d + n]).hexdigest()
        if new_sha == sha:
            same += 1
            same_pins.append(sha)
        else:
            pin_rows.append((a + d, n, sha, new_sha, a))
    # 3. table segments: text segments, then one row per mapped data RVA (merged when adjacent with one delta),
    # and the vtables the sources touch.
    # Every vtable is a row (pointers read from objects are mapped back to 9.00 class RVAs); a data RVA of the
    # sources is a row from it to the end of its match, up to the next reference or vtable.
    rows = [(s_, e_, d_) for s_, e_, d_, _n in text_segs] + [v[:3] for v in vt_rows]
    keys = r['anchor_keys']
    for v, d, how, sec in data_rows:
        if how == 'vtable':
            continue
        k = bisect.bisect_right(keys, v)
        cap = min(keys[k] if k < len(keys) else v + 0x1000, v + 0x1000)
        q = bisect.bisect_right(r['vt_starts'], v)
        if q < len(vt_rows):
            cap = min(cap, vt_rows[q][0])
        rows.append((v, extent(r, v, d, cap), d))
    # 3b. byte ranges a module reads, swaps or guards byte by byte (players/slots/virtual_players.h: the per-player regions of
    # X4's globals and their neighbours). The hotfix reordered such globals one by one, so a region of several variables
    # does not move as one: every byte goes with the variable it belongs to, the nearest reference at or below it (its
    # bytes up to it equal when initialized), and these bytes override the rows above.
    seen, keys = r['anchors'].seen, r['anchor_keys']
    byte_rows, byte_range_problems = {}, []
    for a, n, name in byte_ranges():
        for b in range(a, a + n):
            k = bisect.bisect_right(keys, b) - 1
            if k < 0 or b - keys[k] >= 0x40:
                byte_range_problems.append(f'{name} {a:x}+{n:x}: byte {b:x} has no reference within 0x40 below it')
                continue
            base, d = keys[k], seen[keys[k]][0] - keys[k]
            raw_end = next((s[3] for s in old.sections if s[1] <= b < s[2]), b + 1)
            if b < raw_end and r['matcher'].forward(base, b + 1, d) < b + 1:
                byte_range_problems.append(f'{name} {a:x}+{n:x}: byte {b:x} differs from its variable at {base:x} ({d:+#x})')
                continue
            byte_rows[b] = d
    if byte_rows:
        cut = []
        for s_, e_, d_ in rows:   # the rows above, without the bytes mapped one by one
            s0 = s_
            for b in range(s_, e_) if e_ - s_ < 0x10000 else ():
                if b in byte_rows:
                    if s0 < b:
                        cut.append((s0, b, d_))
                    s0 = b + 1
            if e_ - s_ >= 0x10000 or s0 < e_:
                cut.append((s0 if e_ - s_ < 0x10000 else s_, e_, d_))
        rows = cut + [(b, b + 1, d) for b, d in byte_rows.items()]
    problems += byte_range_problems
    rows = merge(rows)
    # 4. byte literals the sources compare code against (prologues, calls, RIP-relative loads): the build's bytes where
    # they moved, once proven equivalent.
    byte_rows, byte_problems, byte_notes, bytes_same = [], [], [], 0
    literals = find_byte_literals(files + tests, old, macros)
    for a, lit, where, strict in literals:
        seg = m.tmap.find(a) if ts <= a < te else None
        if seg is None or m.tmap.find(a + len(lit) - 1) != seg:
            continue
        d = seg[2]
        got = bytes(new.img[a + d:a + d + len(lit)])
        if got == lit:
            bytes_same += 1
            continue
        bad = range_equivalent(r, a, len(lit), d)
        if bad:
            if strict:
                byte_problems.append(f'{a:x}+{len(lit)} differs at +{bad[0]:x} ({where}): {M.describe(r, a + bad[0])}')
            else:
                byte_notes.append(f'{a:x}+{len(lit)} differs at +{bad[0]:x} ({where}, one of its places): {M.describe(r, a + bad[0])}')
            continue
        byte_rows.append((a, lit, got, where))
    byte_rows = sorted({(a, lit): (a, lit, got, w) for a, lit, got, w in byte_rows}.values())
    # 5. the exact reciprocal windows (determinism/float/exact_reciprocal_sites.h), pinned by an FNV-1a 64 digest of their bytes:
    # the build's digest of each window once proven equivalent (the trampolines copy the running bytes and re-aim their
    # RIP fields from the window's live address); a window that is not stays 0, so the feature refuses on the build.
    xrcp_rows, xrcp_problems = [], []
    for a, n, digest in xrcp_windows():
        if fnv1a64(old.img[a:a + n]) != digest:
            raise SystemExit(f'exact reciprocal window {a:x}+{n}: its digest is not that of the base image')
        seg, seg_end = m.tmap.find(a), m.tmap.find(a + n - 1)
        if seg is None or seg_end is None or seg[2] != seg_end[2]:
            xrcp_problems.append(f'exact reciprocal window {a:x}+{n} crosses a segment boundary')
            xrcp_rows.append(0)
            continue
        d = seg[2]
        if any(a < c1 and c0 < a + n for c0, c1 in changed):
            xrcp_problems.append(f'exact reciprocal window {a:x}+{n} is in a changed function')
            xrcp_rows.append(0)
            continue
        bad = range_equivalent(r, a, n, d)
        if bad:
            xrcp_problems.append(f'exact reciprocal window {a:x}+{n} differs at +{bad[0]:x}: {M.describe(r, a + bad[0])}')
            xrcp_rows.append(0)
            continue
        xrcp_rows.append(fnv1a64(new.img[a + d:a + d + n]))
    ranges = data_ranges(old)
    return dict(inputs=(ranges, source_inputs(ranges), placed_inputs(pins, literals)),
                xrcp_rows=xrcp_rows, xrcp_problems=xrcp_problems, byte_notes=byte_notes, r=r, rows=rows, pins=pin_rows, same=same, same_pins=sorted(same_pins), other=other, unmapped=unmapped, problems=problems,
                pin_problems=pin_problems + byte_problems, text_notes=text_notes, data_rows=data_rows, consts=consts,
                name=name, number=number, steam=steam, vt_rows=vt_rows, pins_found=pins, byte_rows=byte_rows,
                bytes_same=bytes_same)


VPL_ROW = re.compile(r'\{\s*VPL_BASE_IMAGE\s*,\s*VPL_\w+\s*,\s*0x([0-9a-fA-F]+)u?\s*,\s*0x([0-9a-fA-F]+)u?\s*,\s*"(\w+)"')


def module_text(path, engine=None):
    """A module's text with its own parts in place, as it read whole: each #include of a file in its parts folder
    (<dir>/<stem>/ beside <dir>/<stem>.h, or the umbrella's own folder for <dir>/<stem>/<stem>.h) is replaced by
    that file's text, read the same way (docs/NATIVE-SOURCE-LAYOUT.md; tests/native_text.py module())."""
    engine = ENGINE if engine is None else engine
    path = Path(path)
    rel = path.relative_to(engine)
    folder = (rel.parent if rel.parent.name == rel.stem else rel.with_suffix('')).as_posix() + '/'
    out = []
    for line in path.read_text(encoding='utf-8', errors='replace').splitlines(keepends=True):
        m = re.match(r'\s*#\s*include\s+"([^"]+)"', line)
        if m and m.group(1).startswith(folder) and (engine / m.group(1)).exists():
            text = module_text(engine / m.group(1), engine)
            out.append(text if text.endswith('\n') else text + '\n')
        else:
            out.append(line)
    return ''.join(out)


def byte_ranges():
    """(9.00 RVA, size, name) of every image region of players/slots/virtual_players.h with its parts (gathered and
    swapped byte by byte; its neighbours only mask its diagnostic guard)."""
    text = module_text(ENGINE / 'players/slots/virtual_players.h')
    out = [(int(a, 16), int(n, 16), name) for a, n, name in VPL_ROW.findall(text)]
    if not out:
        raise SystemExit('players/slots/virtual_players.h: no regions read')
    return out


def fnv1a64(data):
    h = 0xcbf29ce484222325
    for c in bytes(data):
        h = ((h ^ c) * 0x100000001b3) & 0xffffffffffffffff
    return h


XRCP_ROW = re.compile(r'\{\s*0x([0-9a-fA-F]+)u\s*,\s*(\d+)\s*,\s*\d+\s*,\s*0x([0-9a-fA-F]+)ULL\s*,')


def xrcp_windows():
    """(9.00 RVA, length, FNV-1a 64) of every exact reciprocal window, in the order of the sites table."""
    text = (ENGINE / 'determinism/float/exact_reciprocal_sites.h').read_text(encoding='utf-8')
    body = text[text.index('xrcp_windows[XRCP_WINDOWS]={'):]
    body = body[:body.index('};')]
    rows = [(int(a, 16), int(n), int(h, 16)) for a, n, h in XRCP_ROW.findall(body)]
    count = int(re.search(r'#define XRCP_WINDOWS (\d+)u', text).group(1))
    if len(rows) != count:
        raise SystemExit(f'determinism/float/exact_reciprocal_sites.h: {len(rows)} windows read, {count} declared')
    return rows


ESC_BYTES = re.compile(r'"((?:\\x[0-9a-fA-F]{2})+)"')
ARR_BYTES = re.compile(r'\{((?:\s*0x[0-9a-fA-F]{1,2}\s*,){3,}\s*0x[0-9a-fA-F]{1,2}\s*,?\s*)\}')


def find_byte_literals(files, old, macros):
    """[(base RVA, bytes, file:line, strict)]: every escaped byte string or byte array (also over several lines) of at
    least 4 bytes that the base image holds at (a number of its lines) +-16 (strict); else, for one of at least 5 bytes,
    every place the base image holds it (at most 63; a use names its own place through X4EXPECT)."""
    out = []
    for f in files:
        text = source_text(f)
        lines = text.split('\n')
        lits = [(mm.start(), bytes(int(h, 16) for h in re.findall(r'\\x([0-9a-fA-F]{2})', mm.group(1)))) for mm in ESC_BYTES.finditer(text)]
        lits += [(mm.start(), bytes(int(h, 16) for h in re.findall(r'0x([0-9a-fA-F]{1,2})', mm.group(1)))) for mm in ARR_BYTES.finditer(text)]
        for pos, lit in lits:
            if len(lit) < 4:
                continue
            i = text.count('\n', 0, pos)
            window = '\n'.join(lines[max(0, i - 3):i + 2])
            hit = None
            for v in numbers_in(window, macros):
                if not 0x1000 <= v < old.image_size:
                    continue
                for k in range(-16, 17):
                    if old.img[v + k:v + k + len(lit)] == lit:
                        hit = v + k
                        break
                if hit is not None:
                    break
            if hit is not None:
                out.append((hit, lit, f'{T.relative(f)}:{i + 1}', True))
                continue
            if len(lit) < 5:
                continue
            places, at = [], old.img.find(lit, 0x1000)
            while at >= 0 and len(places) < 64:
                places.append(at)
                at = old.img.find(lit, at + 1)
            if 0 < len(places) < 64:
                out.extend((a, lit, f'{T.relative(f)}:{i + 1}', False) for a in places)
    return out


def merge(rows):
    rows = sorted(set(rows))
    out = []
    for s_, e_, d_ in rows:
        if out and s_ < out[-1][1]:
            if out[-1][2] != d_:
                raise SystemExit(f'overlapping rows {out[-1]} and {(s_, e_, d_)} with different deltas')
            out[-1] = (out[-1][0], max(out[-1][1], e_), d_)
        elif out and s_ == out[-1][1] and out[-1][2] == d_:
            out[-1] = (out[-1][0], e_, d_)
        else:
            out.append((s_, e_, d_))
    return out


def header(t, base):
    old, new = t['r']['old'], t['r']['new']
    rows = t['rows']
    back = sorted(((s + d, e + d, -d) for s, e, d in rows))
    for (s0, e0, _d0), (s1, _e1, _d1) in zip(back, back[1:]):
        if s1 < e0:
            raise SystemExit(f'build ranges overlap at {s1:x}')
    L_ = []
    p = L_.append
    p('/* GENERATED by tools/dev/x4_build_table.py; do not edit. The X4 builds the gate accepts and, for each build')
    p(' * after 9.00, the map of the 9.00 RVAs the gate names (x4/builds.h): segments (9.00 start, 9.00 end, delta)')
    p(' * sorted by 9.00 RVA, the same ranges sorted by the build\'s RVA, and the pins whose bytes moved (the build\'s RVA,')
    p(' * length, the 9.00 hash, the build\'s hash). Every pin row was proven equivalent: the same bytes except references')
    p(' * that the map carries (rel32, RIP-relative, image-relative tables, relocated pointers, RVA fields).')
    p(f' * base  {old.path.name} size {old.size} sha256 {old.sha256}')
    p(f' * build {new.path.name} size {new.size} sha256 {new.sha256}')
    ranges, sources, placed = t['inputs']
    p(' * What it took from the sources (tests/test_x4_build_table_sources.py fails when they change: run --write):')
    p(f' * sources {",".join(f"{a:#x}-{b:#x}" for a, b in ranges)} sha256 {sources}')
    p(f' * placed in the base sha256 {placed} */')
    p('#pragma once')
    p(f'#define X4B1_ROWS {len(rows)}u')
    p(f'#define X4B1_PINS {len(t["pins"])}u')
    p('static const x4_segment x4b1_forward[X4B1_ROWS]={')
    for i in range(0, len(rows), 4):
        p('    ' + ''.join(f'{{0x{s:x}u,0x{e:x}u,{d}}},' for s, e, d in rows[i:i + 4]))
    p('};')
    p('static const x4_segment x4b1_back[X4B1_ROWS]={')
    for i in range(0, len(back), 4):
        p('    ' + ''.join(f'{{0x{s:x}u,0x{e:x}u,{d}}},' for s, e, d in back[i:i + 4]))
    p('};')
    p('static const x4_pin x4b1_pins[X4B1_PINS]={')
    pins = sorted(t['pins'])
    for rva, n, sha, new_sha, _a in pins:
        p(f'    {{0x{rva:x}u,{n}u,"{sha}","{new_sha}"}},')
    p('};')
    p('/* The same pins in the order of (9.00 hash, length): hash_ok of a copy the module made (its own patches undone). */')
    p('static const unsigned short x4b1_pin_order[X4B1_PINS]={')
    order = sorted(range(len(pins)), key=lambda i: (pins[i][2], pins[i][1]))
    for i in range(0, len(order), 24):
        p('    ' + ''.join(f'{k},' for k in order[i:i + 24]))
    p('};')
    p('/* The pins whose bytes this build keeps unchanged at the mapped address (no row: hash_ok passes on the build\'s')
    p(' * own bytes), by 9.00 hash; the boot-pin test reads them.')
    for sha in t.get('same_pins', ()):
        p(f' * {sha}')
    p(' */')
    p(f'#define X4B1_BYTES {max(1, len(t["byte_rows"]))}u')
    p('/* Byte literals of the sources whose bytes moved (9.00 RVA, length, 9.00 bytes, the build\'s bytes; X4EXPECT). */')
    p('static const x4_bytes x4b1_bytes[X4B1_BYTES]={')
    for a, lit, got, where in t['byte_rows']:
        esc = lambda b: ''.join(f'\\x{c:02x}' for c in b)
        p(f'    {{0x{a:x}u,{len(lit)}u,"{esc(lit)}","{esc(got)}"}},   /* {where} */')
    if not t['byte_rows']:
        p('    {0u,0u,"",""},')
    p('};')
    p('/* The FNV-1a 64 digests of the exact reciprocal windows in this build, in the order of xrcp_windows (0: not proven). */')
    p(f'#define X4B1_XRCP {len(t["xrcp_rows"])}u')
    p('static const unsigned long long x4b1_xrcp[X4B1_XRCP]={')
    for i in range(0, len(t['xrcp_rows']), 4):
        p('    ' + ''.join(f'0x{h:016x}ULL,' for h in t['xrcp_rows'][i:i + 4]))
    p('};')
    p('static const x4_build_info x4_builds[]={')
    p(f'    {{"{base["name"]}",{base["number"]}u,{base["steam"]}u,{old.size}ull,"{old.sha256}",0x{old.timestamp:08x}u,'
      f'0x{old.image_size:x}u,NULL,NULL,0u,NULL,NULL,0u,NULL,0u,NULL,0u,0x{old.pdata_rva:x}u,0x{old.pdata_size:x}u}},')
    p(f'    {{"{t["name"]}",{t["number"]}u,{t["steam"]}u,{new.size}ull,"{new.sha256}",0x{new.timestamp:08x}u,'
      f'0x{new.image_size:x}u,x4b1_forward,x4b1_back,X4B1_ROWS,x4b1_pins,x4b1_pin_order,X4B1_PINS,x4b1_bytes,'
      f'{len(t["byte_rows"])}u,x4b1_xrcp,X4B1_XRCP,0x{new.pdata_rva:x}u,0x{new.pdata_size:x}u}},')
    p('};')
    p('#define X4_BUILDS ((unsigned)(sizeof(x4_builds)/sizeof(*x4_builds)))')
    return '\n'.join(L_) + '\n'


def summary(t, base):
    old, new = t['r']['old'], t['r']['new']
    return {'builds': [
        {'name': base['name'], 'number': base['number'], 'steam': base['steam'], 'size': old.size,
         'sha256': old.sha256, 'timestamp': old.timestamp},
        {'name': t['name'], 'number': t['number'], 'steam': t['steam'], 'size': new.size,
         'sha256': new.sha256, 'timestamp': new.timestamp}]}


def report(t, out):
    p = lambda *a: print(*a, file=out)
    M.report(t['r'], out)
    p(f'vtables matched by RTTI: {len(t["vt_rows"])}')
    p(f'gate RVAs: {len(t["consts"])}; outside .text mapped: {len(t["data_rows"])}; unmapped: {len(t["unmapped"])}')
    for v, sec, how, where in t['unmapped']:
        p(f'  UNMAPPED {v:x} {sec}: {how} ({", ".join(where[:4])})')
    for note in t['text_notes']:
        p(f'  NOTE {note}')
    hows = collections.Counter(h.split(' ')[0] for _v, _d, h, _s in t['data_rows'])
    p(f'  by kind: {dict(hows)}')
    p(f'pins found in the base image: {len(t["pins_found"])}; unchanged in the build: {t["same"]}; '
      f'moved or rehashed: {len(t["pins"])}; problems: {len(t["pin_problems"])}')
    for x in t['pin_problems']:
        p(f'  PIN {x}')
    p(f'hashes of the sources that are no base-image range: {len(t["other"])}')
    for sha, where in list(t['other'].items())[:60]:
        p(f'  other {sha[:16]} {", ".join(where[:3])}')
    p(f'byte literals unchanged in the build: {t["bytes_same"]}; moved: {len(t["byte_rows"])}')
    for a, lit, got, where in t['byte_rows']:
        p(f'  BYTES {a:x}+{len(lit)} {where}')
    for x in t['byte_notes']:
        p(f'  BYTES-NOTE {x}')
    p(f'exact reciprocal windows: {len(t["xrcp_rows"])}; proven: {sum(1 for h in t["xrcp_rows"] if h)}; '
      f'problems: {len(t["xrcp_problems"])}')
    for x in t['xrcp_problems']:
        p(f'  XRCP {x}')
    p(f'table rows: {len(t["rows"])}')
    for x in t['problems'][:40]:
        p(f'  PROBLEM {x}')


def recorded(text=None):
    """(data ranges, sources digest, placed digest, base sha256) as the header records them, or None."""
    text = HEADER.read_text(encoding='utf-8') if text is None else text
    sm, pm, bm = SOURCES_LINE.search(text), PLACED_LINE.search(text), re.search(r'\* base +\S+ size \d+ sha256 ([0-9a-f]{64})', text)
    if not (sm and pm and bm):
        return None
    ranges = [tuple(int(x, 16) for x in r.split('-')) for r in sm.group(1).split(',')]
    return ranges, sm.group(2), pm.group(1), bm.group(1)


def check(base):
    """What differs between what the sources give the table and what the header was made from (the base image only:
    the same images and the same inputs make the same table)."""
    rec = recorded()
    if rec is None:
        return ['the header records no sources digest: regenerate it with --write']
    ranges, sources, placed, base_sha = rec
    problems = []
    if source_inputs(ranges) != sources:
        problems.append('the sources name other pins, data RVAs, byte literals, byte ranges or reciprocal windows '
                        'than the table was made from')
    old = M.Image(base)
    if old.sha256 != base_sha:
        problems.append(f'{base} is not the base the table was made from ({base_sha[:16]})')
    elif base_inputs(old) != placed:
        problems.append('the base image places the sources\' pins or byte literals elsewhere than when the table was made '
                        '(numbers near a hash or a literal changed)')
    return problems


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument('--base', required=True, type=Path)
    ap.add_argument('--build', type=Path)
    ap.add_argument('--name')
    ap.add_argument('--number', type=int)
    ap.add_argument('--steam', type=int)
    ap.add_argument('--report', type=Path)
    ap.add_argument('--write', action='store_true', help='write the header and the launcher summary')
    ap.add_argument('--check', action='store_true',
                    help='only compare what the sources give the table with what the header was made from (needs only --base)')
    a = ap.parse_args()
    if a.check:
        problems = check(a.base)
        for x in problems:
            print(f'build table: {x}; regenerate it (--write) and prove it on both images')
        if not problems:
            print('build table: the sources give what the header was made from')
        return 1 if problems else 0
    if None in (a.build, a.name, a.number, a.steam):
        ap.error('--build, --name, --number and --steam are needed without --check')
    t = build(a.base, a.build, a.name, a.number, a.steam)
    out = a.report.open('w', encoding='utf-8') if a.report else sys.stdout
    report(t, out)
    failed = bool(t['unmapped'] or t['pin_problems'] or t['problems'] or t['text_notes'] or t['xrcp_problems'])
    if a.write:
        HEADER.write_text(header(t, BASE_BUILD), encoding='utf-8', newline='\n')
        rows = summary(t, BASE_BUILD)['builds']
        SUMMARY.write_text('"""GENERATED by tools/dev/x4_build_table.py; do not edit. The X4.exe builds the gate accepts\n'
                           '(src/native/engine/x4/build_table.h holds the same identities and the map of each later\n'
                           'build)."""\nBUILDS = (\n' + ''.join(f'    {r!r},\n' for r in rows) + ')\n',
                           encoding='utf-8', newline='\n')
    print(f'unmapped {len(t["unmapped"])}, pin problems {len(t["pin_problems"])}, problems {len(t["problems"])}, '
          f'notes {len(t["text_notes"])}, rows {len(t["rows"])}, pins {len(t["pins"])}, '
          f'exact reciprocal windows {sum(1 for h in t["xrcp_rows"] if h)}/{len(t["xrcp_rows"])}')
    return 1 if failed else 0


if __name__ == '__main__':
    sys.exit(main())
