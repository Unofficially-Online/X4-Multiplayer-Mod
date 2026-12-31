"""Generate the gate's per-build table (src/native/engine/x4/build_table.h) for a second X4 build.

The gate's sources name X4 9.00 RVAs. For another build this tool
  1. derives the address map (tools/dev/x4_build_map.py: .text segments from the aligned
     functions, references decoded from every aligned pair, a whole-image comparison),
  2. matches every vtable by its RTTI (type name, offset, constructor displacement offset),
  3. maps every RVA the gate sources name in .rdata/.data/_RDATA: an exact reference, a
     vtable, or the object around a reference whose bytes agree through the map,
  4. finds every SHA-256 pin of the sources, C and Rust, in the base image (the numbers near the hash),
     proves the pinned range equivalent in the build (the same bytes except decoded
     references, relocated pointers and RVA fields that map) and records the build's hash,
  5. writes the table: identities, segments (base start, base end, delta) sorted for both
     directions, the pin translations; and a JSON summary for the launcher and the report.

It fails (exit 1) on any gate RVA it cannot map, any pin range that is not equivalent, and any
unexplained difference inside a pinned range. Rows hold addresses, lengths and hashes only.

  python tools/dev/x4_build_table.py --base <9.00 X4.exe> --build <new X4.exe> \
      --name "9.00 hotfix 634655" --number 634655 --steam 27093066 --write

One table holds every later build: name --build, --name, --number and --steam once for each, in the order of the table.
A build of another shop is linked anew (GOG's X4.exe has no Steam part), so some code lies elsewhere and some functions
differ: --hand FILE for that build (x4_build_moved.py; '-' for a build that needs none) holds what a person decided.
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
import x4_build_moved as V  # noqa: E402
import lockstep_linux_map as L  # noqa: E402
import native_tree as T  # noqa: E402

ENGINE = ROOT / 'src/native/engine'
HEADER = ENGINE / 'x4/build_table.h'
LINUX_HEADER = ENGINE / 'x4/build_table_linux.h'
LINUX_DIR = ENGINE / 'linux'
LINUX_XRCP_H = ROOT / 'src/native/portable_math/preload/exact_reciprocal_linux_sites.h'
SUMMARY = ROOT / 'src/lockstep/launcher/x4_builds.py'
# test files that are no module's test: shared helpers and the rotation library's XML fixtures
TEST_HELPERS = {'test_fp_attack_scenario.h', 'test_fp_redirect_vectors.h', 'test_wide_snprintf.h',
                'test_rotation_xml_input.c', 'test_rotation_xml_scope.c'}
BASE_BUILD = {'name': '9.00', 'number': 611726, 'steam': 23660954}
# Numbers of the sources that are no place of X4 on any build (tests' stand-ins, sizes, Linux addresses).
NUMBERS = HERE / 'x4_build_numbers.txt'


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
    return [f for f in files if f not in (HEADER, LINUX_HEADER)], tests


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
    shas = sorted({mm.group(1) for t in texts for mm in SHA.finditer(t)} | set(rust_digests()))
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
    pins, _other, _rest = all_pins(files + tests, old, macros)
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


RUST_DIGEST = re.compile(r'"([0-9a-f]{64})"')
# Digests of the Rust tree that are no check of X4's bytes: test vectors, the network's own hashes, tests.
RUST_NO_PINS = ('x4/src/crypto/', 'engine/core/net/')
# On the line of a digest over a copy whose distances the module zeroes first: the same on every build, no range.
MASKED = 'x4_build_table: a masked copy'


def rust_digests(rust=RUST):
    """{digest: [(file, line index)]} of the SHA-256 digests the Rust sources carry themselves."""
    found = collections.defaultdict(list)
    for f in sorted(rust.rglob('*.rs')) if rust.is_dir() else ():
        name = f.relative_to(rust).as_posix()
        if 'target' in f.parts or f.name in ('generated.rs', 'tests.rs') or '/tests/' in name or name.startswith(RUST_NO_PINS):
            continue
        for i, line in enumerate(f.read_text(encoding='utf-8', errors='replace').split('\n')):
            for mm in RUST_DIGEST.finditer(line if MASKED not in line else ''):
                found[mm.group(1)].append((f, i))
    return found


# A fact's name and its number in the generated facts of the Rust crate.
RUST_FACT = re.compile(r'\bconst ([A-Z][A-Z0-9_]*): \w+ =\s*\w+::new\(\s*0x([0-9a-f_]+)')
# A constant of a module, and one counted from another (`LEARN + 0x11`).
RUST_NUMBER = re.compile(r'\bconst ([A-Z][A-Z0-9_]*): u32 = 0x([0-9a-f_]+);')
RUST_COUNTED = re.compile(r'\b([A-Z][A-Z0-9_]*) \+ 0x([0-9a-f_]+)')


def rust_facts(rust=RUST):
    """{name: [rva]} of the generated facts: a module names one by its name and never writes its number."""
    found = collections.defaultdict(list)
    path = rust / 'x4/src/generated.rs'
    for mm in RUST_FACT.finditer(path.read_text(encoding='utf-8') if path.is_file() else ''):
        found[mm.group(1)].append(int(mm.group(2).replace('_', ''), 16))
    return found


def rust_pins(old, known, rust=RUST):
    """({digest: (rva, length, [file:line])}, {digest: [file:line]}): the digests a Rust module carries itself (a hook's
    own check of X4's bytes, no fact and in no C source), each at the place of the base image it hashes: from a number
    its file names, comments too, or that number's 16-byte block, up to 64 bytes or as long as another number says; and
    from a generated fact it names or a number counted from its own (`LEARN + 0x11`), for what is left. The second part
    hashes nothing there: a later build's own digest, a masked copy, a text. Without these rows such a check
    knew only the builds whose digest the module itself names, and refused on every other one (GOG, 27 Dec)."""
    pins = {}
    todo = collections.defaultdict(list)   # file -> digests to place
    places = {}
    facts = rust_facts(rust)
    for sha, where in rust_digests(rust).items():
        if sha not in known:
            places[sha] = [f'{f.relative_to(rust).as_posix()}:{i + 1}' for f, i in where]
            for f in {f for f, _i in where}:
                todo[f].append(sha)
    for f, shas in sorted(todo.items()):   # of two files with one digest the first by name places it
        text = RUST_DIGEST.sub('""', f.read_text(encoding='utf-8', errors='replace'))
        numbers = {int(mm.group(1).replace('_', ''), 16) for mm in RUST_HEX.finditer(text)}
        starts = {v for v in numbers if 0x1000 <= v < old.image_size}
        starts |= {v & ~15 for v in starts}
        lengths = sorted({n for n in numbers if 64 < n <= 0x4000})
        own = {mm.group(1): int(mm.group(2).replace('_', ''), 16) for mm in RUST_NUMBER.finditer(text)}
        named = {own[mm.group(1)] + int(mm.group(2).replace('_', ''), 16)
                 for mm in RUST_COUNTED.finditer(text) if mm.group(1) in own}
        named |= {v for name in set(re.findall(r'\b[A-Z][A-Z0-9_]*\b', text)) for v in facts.get(name, ())}
        for a in [*sorted(starts), *sorted(named - starts)]:
            left = {sha for sha in shas if sha not in pins}
            if not left:
                break
            for n in [*range(1, 65), *lengths]:
                if a + n <= old.image_size:
                    sha = hashlib.sha256(old.img[a:a + n]).hexdigest()
                    if sha in left:
                        pins[sha] = (a, n, places[sha])
    return pins, {sha: where for sha, where in places.items() if sha not in pins}


def rust_strays(tables):
    """The Rust modules' own digests that fit no build of the table: neither a range of the base image nor what a later
    build holds at a mapped one. Such a check can pass on no X4 we know, or hashes something this tool cannot see."""
    held = {sha for t in tables for _a, _n, _sha900, sha, _base in t['pins']}
    return {sha: where for sha, where in tables[0]['rust_rest'].items() if sha not in held} if tables else {}


def all_pins(files, old, macros):
    """find_pins of the C sources and rust_pins: (pins, the C hashes that are no base range, the Rust digests that are
    none and stand in no C source)."""
    pins, other = find_pins(files, old, macros)
    own, rest = rust_pins(old, set(pins))
    pins.update(own)
    return (pins, {sha: where for sha, where in other.items() if sha not in own},
            {sha: where for sha, where in rest.items() if sha not in other})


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


def build(base, build_exe, name, number, steam, hand=None):
    # What a person decided for this build, and the numbers that are no places (of any build).
    numbers = V.Hand(NUMBERS).numbers
    decided = V.Hand(hand)

    def refine(old, new, pairs, changed, anchors, segs):
        return V.Mover(old, new, pairs, changed, anchors, segs, decided).run()
    r = M.derive(base, build_exe, refine if hand else None)
    r['number'] = number
    old, new = r['old'], r['new']
    problems = []
    for problem in r['vt_problems']:
        gone = next((c for c in decided.gone if problem.startswith(f"vtable b'{c}") and problem.endswith('missing in the build')), None)
        if gone is None:
            problems.append(problem)
        else:
            decided.use('gone', gone)
    for seg in r['segs'] if not hand else ():   # a build with a hand file: text_notes names each place of the sources
        if seg[2] % 16:
            problems.append(f'.text segment {seg[0]:x}..{seg[1]:x} moves by {seg[2]:#x}, not a multiple of 16 '
                            '(the gate aligns some 16-byte compare-and-swap blocks in 9.00 RVAs)')
    if r['anchors'].conflicts and not hand:
        problems.append(f'{len(r["anchors"].conflicts)} conflicting references')
    if r['disagree'] and not hand:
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
    if hand:
        text_notes += unsure_places(r, {v: w for v, w in consts.items() if v not in numbers}, decided)
    for v, where in sorted(consts.items()):
        if v in decided.places and not ts <= v < te:
            decided.use('place', v)
            data_rows.append((v, decided.places[v][0] - v, 'hand', next(s[0] for s in old.sections if s[1] <= v < s[2])))
            continue
        if v in numbers:
            continue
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
    pins, other, rust_rest = all_pins(files + tests, old, macros)
    pin_rows, pin_problems, same, same_pins = [], [], 0, []
    for sha, (a, n, where) in sorted(pins.items(), key=lambda kv: kv[1][:2]):
        if ts <= a < te:
            seg = m.tmap.find(a)
            seg_end = m.tmap.find(a + n - 1)
            if (a, n) in decided.pins and seg is not None:
                decided.use('pin', (a, n))
                d = seg[2]
                pin_rows.append((a + d, n, sha, hashlib.sha256(new.img[a + d:a + d + n]).hexdigest(), a))
                continue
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
    for a, n, region in byte_ranges():
        for b in range(a, a + n):
            k = bisect.bisect_right(keys, b) - 1
            if k < 0 or b - keys[k] >= 0x40:
                byte_range_problems.append(f'{region} {a:x}+{n:x}: byte {b:x} has no reference within 0x40 below it')
                continue
            base, d = keys[k], seen[keys[k]][0] - keys[k]
            raw_end = next((s[3] for s in old.sections if s[1] <= b < s[2]), b + 1)
            if b < raw_end and r['matcher'].forward(base, b + 1, d) < b + 1:
                byte_range_problems.append(f'{region} {a:x}+{n:x}: byte {b:x} differs from its variable at {base:x} ({d:+#x})')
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
            if hand and ts <= a < te:
                byte_notes.append(f'{a:x}+{len(lit)} is not in one piece ({where})')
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
        if (a, n) in decided.windows and seg is not None:
            decided.use('window', (a, n))
            xrcp_rows.append(fnv1a64(new.img[a + seg[2]:a + seg[2] + n]))
            continue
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
    problems += decided.unused()
    return dict(hand=decided, inputs=(ranges, source_inputs(ranges), placed_inputs(pins, literals)),
                xrcp_rows=xrcp_rows, xrcp_problems=xrcp_problems, byte_notes=byte_notes, r=r, rows=rows, pins=pin_rows, same=same, same_pins=sorted(same_pins), other=other, unmapped=unmapped, problems=problems,
                pin_problems=pin_problems + byte_problems, text_notes=text_notes, data_rows=data_rows, consts=consts,
                name=name, number=number, steam=steam, vt_rows=vt_rows, pins_found=pins, rust_rest=rust_rest, byte_rows=byte_rows,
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


def unsure_places(r, consts, decided):
    """The places of the sources in a function that holds bytes no reference explains, which a build with a hand file
    maps by its size and frame alone: the hand file has to say that the function was read (`same`, `pair`)."""
    old, notes, decode = r['old'], [], V.Decoder()
    runs = sorted((a, b) for a, b, _name, _why in r['runs'])
    starts = [a for a, _b in runs]
    ts, te = old.text()
    for v, where in sorted(consts.items()):
        if not ts <= v < te or v in decided.places:
            continue
        f = old.function_at(v)
        lo, hi = f[:2] if f else (v, decode.leaf_end(old, v) or v + 1)
        if lo in decided.pairs:
            continue
        if lo in decided.near:
            notes.append(f'{v:x} lies in {lo:x}..{hi:x}, which was only lined up (`near`): read it and make it a `pair`')
            continue
        mine = [x for x in runs[max(0, bisect.bisect_left(starts, lo) - 1):bisect.bisect_left(starts, hi)] if x[1] > lo]
        if mine and lo in decided.same and r['map'](v) == v - lo + decided.same[lo][0]:
            decided.use('same', lo)
        elif mine:
            notes.append(f'{v:x} lies in {lo:x}..{hi:x} with {len(mine)} places no reference explains '
                         f'({", ".join(f"{a:x}" for a, _b in mine[:6])}; {", ".join(sorted(where)[:3])})')
    return notes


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


def header(tables, base):
    """The header of the later builds' tables, in the order of the list (their arrays: x4b1_, x4b2_, ...)."""
    first = tables[0]
    old = first['r']['old']
    L_ = []
    p = L_.append
    p('/* GENERATED by tools/dev/x4_build_table.py; do not edit. The X4 builds the gate accepts and, for each build')
    p(' * after 9.00, the map of the 9.00 RVAs the gate names (x4/builds.h): segments (9.00 start, 9.00 end, delta)')
    p(' * sorted by 9.00 RVA, the same ranges sorted by the build\'s RVA, and the pins whose bytes moved (the build\'s RVA,')
    p(' * length, the 9.00 hash, the build\'s hash). Every pin row was proven equivalent: the same bytes except references')
    p(' * that the map carries (rel32, RIP-relative, image-relative tables, relocated pointers, RVA fields).')
    p(f' * base  {old.path.name} size {old.size} sha256 {old.sha256}')
    for t in tables:
        p(f' * build {t["r"]["new"].path.name} size {t["r"]["new"].size} sha256 {t["r"]["new"].sha256}')
    for t in tables:
        if t['hand'].path:
            p(f' * by hand for {t["name"]} (tools/dev/{t["hand"].path.name}): {len(t["hand"].pairs) + len(t["hand"].same)} changed functions read, '
              f'{len(t["hand"].pins)} pins, {len(t["hand"].windows)} windows, {len(t["hand"].places)} places')
    ranges, sources, placed = first['inputs']
    p(' * What it took from the sources (tests/test_x4_build_table_sources.py fails when they change: run --write):')
    p(f' * sources {",".join(f"{a:#x}-{b:#x}" for a, b in ranges)} sha256 {sources}')
    p(f' * placed in the base sha256 {placed} */')
    p('#pragma once')
    for k, t in enumerate(tables, 1):
        header_build(p, t, k)
    p('static const x4_build_info x4_builds[]={')
    p(f'    {{"{base["name"]}",{base["number"]}u,{base["steam"]}u,{old.size}ull,"{old.sha256}",0x{old.timestamp:08x}u,'
      f'0x{old.image_size:x}u,NULL,NULL,0u,NULL,NULL,0u,NULL,0u,NULL,0u,0x{old.pdata_rva:x}u,0x{old.pdata_size:x}u}},')
    for k, t in enumerate(tables, 1):
        new = t['r']['new']
        p(f'    {{"{t["name"]}",{t["number"]}u,{t["steam"]}u,{new.size}ull,"{new.sha256}",0x{new.timestamp:08x}u,'
          f'0x{new.image_size:x}u,x4b{k}_forward,x4b{k}_back,X4B{k}_ROWS,x4b{k}_pins,x4b{k}_pin_order,X4B{k}_PINS,x4b{k}_bytes,'
          f'{len(t["byte_rows"])}u,x4b{k}_xrcp,X4B{k}_XRCP,0x{new.pdata_rva:x}u,0x{new.pdata_size:x}u}},')
    p('};')
    p('#define X4_BUILDS ((unsigned)(sizeof(x4_builds)/sizeof(*x4_builds)))')
    return '\n'.join(L_) + '\n'


def header_build(p, t, k):
    """One build's arrays, their names with its place k in the table."""
    rows = t['rows']
    back = sorted(((s + d, e + d, -d) for s, e, d in rows))
    for (s0, e0, _d0), (s1, _e1, _d1) in zip(back, back[1:]):
        if s1 < e0:
            raise SystemExit(f'build ranges overlap at {s1:x}')
    p(f'#define X4B{k}_ROWS {len(rows)}u')
    p(f'#define X4B{k}_PINS {len(t["pins"])}u')
    p(f'static const x4_segment x4b{k}_forward[X4B{k}_ROWS]={{')
    for i in range(0, len(rows), 4):
        p('    ' + ''.join(f'{{0x{s:x}u,0x{e:x}u,{d}}},' for s, e, d in rows[i:i + 4]))
    p('};')
    p(f'static const x4_segment x4b{k}_back[X4B{k}_ROWS]={{')
    for i in range(0, len(back), 4):
        p('    ' + ''.join(f'{{0x{s:x}u,0x{e:x}u,{d}}},' for s, e, d in back[i:i + 4]))
    p('};')
    p(f'static const x4_pin x4b{k}_pins[X4B{k}_PINS]={{')
    pins = sorted(t['pins'])
    for rva, n, sha, new_sha, _a in pins:
        p(f'    {{0x{rva:x}u,{n}u,"{sha}","{new_sha}"}},')
    p('};')
    p('/* The same pins in the order of (9.00 hash, length): hash_ok of a copy the module made (its own patches undone). */')
    p(f'static const unsigned short x4b{k}_pin_order[X4B{k}_PINS]={{')
    order = sorted(range(len(pins)), key=lambda i: (pins[i][2], pins[i][1]))
    for i in range(0, len(order), 24):
        p('    ' + ''.join(f'{k_},' for k_ in order[i:i + 24]))
    p('};')
    p('/* The pins whose bytes this build keeps unchanged at the mapped address (no row: hash_ok passes on the build\'s')
    p(' * own bytes), by 9.00 hash; the boot-pin test reads them.')
    for sha in t.get('same_pins', ()):
        p(f' * {sha}')
    p(' */')
    p(f'#define X4B{k}_BYTES {max(1, len(t["byte_rows"]))}u')
    p('/* Byte literals of the sources whose bytes moved (9.00 RVA, length, 9.00 bytes, the build\'s bytes; X4EXPECT). */')
    p(f'static const x4_bytes x4b{k}_bytes[X4B{k}_BYTES]={{')
    for a, lit, got, where in t['byte_rows']:
        esc = lambda b: ''.join(f'\\x{c:02x}' for c in b)
        p(f'    {{0x{a:x}u,{len(lit)}u,"{esc(lit)}","{esc(got)}"}},   /* {where} */')
    if not t['byte_rows']:
        p('    {0u,0u,"",""},')
    p('};')
    p('/* The FNV-1a 64 digests of the exact reciprocal windows in this build, in the order of xrcp_windows (0: not proven). */')
    p(f'#define X4B{k}_XRCP {len(t["xrcp_rows"])}u')
    p(f'static const unsigned long long x4b{k}_xrcp[X4B{k}_XRCP]={{')
    for i in range(0, len(t['xrcp_rows']), 4):
        p('    ' + ''.join(f'0x{h:016x}ULL,' for h in t['xrcp_rows'][i:i + 4]))
    p('};')


def summary(tables, base):
    """The launcher's list of the same builds: `shop` is where X4 of this link is sold ('steam' 0: not Steam's)."""
    old = tables[0]['r']['old']
    rows = [{'name': base['name'], 'number': base['number'], 'steam': base['steam'], 'size': old.size,
             'sha256': old.sha256, 'timestamp': old.timestamp, 'shop': 'steam'}]
    for t in tables:
        new = t['r']['new']
        rows.append({'name': t['name'], 'number': t['number'], 'steam': t['steam'], 'size': new.size,
                     'sha256': new.sha256, 'timestamp': new.timestamp, 'shop': 'steam' if t['steam'] else 'gog'})
    return {'builds': rows}


def by_hand(t):
    """A line for every place of the sources in a function a person read: ours, the build's, how many bytes around it
    are one row, and the instruction where the two are not the same one."""
    r, hand, decode = t['r'], t['hand'], V.Decoder()
    old, new = r['old'], r['new']
    ts, te = old.text()

    def words(image, at, resolve):
        x = decode.at(image, at)
        if x is None:
            return '-', '-'
        raw, targets = bytearray(x.bytes), []
        for off, n, kind, v in decode.fields(x):
            raw[off:off + n] = bytes(n)
            targets.append(resolve(v if kind == 'rva' else at + x.size + v))
        return f'{x.mnemonic} {x.op_str}', (bytes(raw), targets)
    for v, where in sorted(t['consts'].items()):
        f = old.function_at(v) if ts <= v < te else None
        if v not in hand.places and not (f and f[0] in hand.pairs):
            continue
        to = r['map'](v) if ts <= v < te else hand.places[v][0]
        where = ', '.join(sorted(where)[:4])
        if to is None or not ts <= v < te:
            yield f'{v:x} -> {"nowhere" if to is None else f"{to:x} (data)"} ({where})'
            continue
        (a, ka), (b, kb) = words(old, v, r['map']), words(new, to, lambda x: x)
        seg = r['map'].tmap.find(v)
        yield f'{v:x} -> {to:x} {a if ka == kb else f"{a} | {b}"} (row of {seg[1] - seg[0]}; {where})'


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
    p(f'digests Rust modules carry themselves that are no base-image range: {len(t["rust_rest"])}')
    for sha, where in t['rust_rest'].items():
        p(f'  RUST {sha[:16]} {", ".join(where[:3])}')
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
    if t['hand'].path:
        for x in by_hand(t):
            p(f'  HAND {x}')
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


# ------------------------------------------------------------------ ELF64 (--elf)

LINUX_BASE_BUILD = {'name': '9.00', 'number': 611726, 'steam': 23660954}
LINUX_IMAGE_BASE = 0x400000
LINUX_DECIMAL_READERS = (
    ('read64', 0x1a3b1a0, 0x39f, 0x352c9de754c3579d),
    ('read32', 0x1a3ac40, 0x3bf, 0x2f7e4e35aa7fc74f),
)
LX_SITE_ROW = re.compile(
    r'\{\s*"(\w+)"\s*,\s*(0x[0-9a-fA-F]+|\d+)u?\s*,\s*(0x[0-9a-fA-F]+|\d+)u?\s*,\s*"([0-9a-f]{64})"\s*\}')
LX_XRCP_ROW = re.compile(r'\{\s*0x([0-9a-fA-F]+)u\s*,\s*(\d+)\s*,\s*\d+\s*,\s*0x([0-9a-fA-F]+)ULL\s*,')


class ElfBuildImage:
    """Read-only ELF64 x86-64 ET_EXEC view for x4_build_table --elf."""

    def __init__(self, path):
        self.path = Path(path)
        self.raw = self.path.read_bytes()
        self.size = len(self.raw)
        self.sha256 = hashlib.sha256(self.raw).hexdigest()
        self.elf = L.ElfImage(self.raw)
        if self.elf.type != 2:
            raise SystemExit(f'{path}: expected ET_EXEC (2), got {self.elf.type}')
        self.base = LINUX_IMAGE_BASE
        phoff, = struct.unpack_from('<Q', self.raw, 32)
        phentsize, phnum = struct.unpack_from('<HH', self.raw, 54)
        self.phdrs = []
        self.text_va = self.text_end_va = 0
        self.tls_vaddr = self.tls_memsz = self.tls_align = 0
        self.build_id_note_va = self.build_id_note_len = 0
        self.build_id_desc_va = 0
        self.build_id = self.elf.build_id() or ''
        max_va = self.base
        for i in range(phnum):
            kind, flags, offset, vaddr, _paddr, filesz, memsz, align = struct.unpack_from(
                '<IIQQQQQQ', self.raw, phoff + i * phentsize)
            self.phdrs.append(dict(type=kind, flags=flags, offset=offset, vaddr=vaddr,
                                   filesz=filesz, memsz=memsz, align=align))
            if kind == 1:
                if vaddr + memsz > max_va:
                    max_va = vaddr + memsz
                if flags & 1:
                    self.text_va = vaddr
                    self.text_end_va = vaddr + filesz
            elif kind == 7:
                self.tls_vaddr, self.tls_memsz, self.tls_align = vaddr, memsz, align
            elif kind == 4:
                note = self.raw[offset:offset + filesz]
                pos = 0
                while pos + 12 <= len(note):
                    nsz, dsz, ntype = struct.unpack_from('<III', note, pos)
                    name = note[pos + 12:pos + 12 + nsz]
                    desc_off = pos + 12 + ((nsz + 3) & ~3)
                    desc = note[desc_off:desc_off + dsz]
                    if name == b'GNU\x00' and ntype == 3:
                        self.build_id = desc.hex()
                        self.build_id_note_va = vaddr + pos
                        self.build_id_note_len = (desc_off + ((dsz + 3) & ~3)) - pos
                        self.build_id_desc_va = vaddr + desc_off
                        break
                    pos = desc_off + ((dsz + 3) & ~3)
        self.image_size = max_va - self.base
        self.funcs = self.elf.functions
        self.sections = []
        for name, s in sorted(self.elf.sections.items(), key=lambda kv: kv[1]['addr']):
            if s['addr'] and s['size']:
                raw_end = s['addr'] if s['type'] == 8 else s['addr'] + s['size']
                self.sections.append((name, s['addr'], s['addr'] + s['size'], raw_end))

    def read_va(self, va, length):
        return self.elf.read(va, length)

    def read_rva(self, rva, length):
        return self.elf.read(self.base + rva, length)

    def section_of(self, va):
        for name, a, b, _r in self.sections:
            if a <= va < b:
                return name
        return None


def align_elf_functions(old, new):
    import difflib
    ko = [e - b for b, e in old.funcs]
    kn = [e - b for b, e in new.funcs]
    sm = difflib.SequenceMatcher(None, ko, kn, autojunk=False)
    pairs, changed = [], []
    for tag, i1, i2, j1, j2 in sm.get_opcodes():
        if tag == 'equal':
            pairs.extend((old.funcs[i1 + k], new.funcs[j1 + k]) for k in range(i2 - i1))
        else:
            changed.append((tag, old.funcs[i1:i2], new.funcs[j1:j2]))
    return pairs, changed


def text_segments_elf(old, new, pairs, changed_ranges):
    """Piecewise VA segments covering aligned .text functions and unchanged gaps; changed functions are excluded
    so both forward (base -> build) and back (build -> base) maps are strictly non-overlapping."""
    ts, te = old.text_va, old.text_end_va
    points = sorted((f[0], g[0]) for f, g in pairs)
    ends = {f[0]: f[1] for f, _g in pairs}
    runs = M.runs_of(points)
    segs, notes = [], []
    cut = ts
    for k, (_first, last, d) in enumerate(runs):
        if k + 1 < len(runs):
            nfirst, _nl, nd = runs[k + 1]
            lo = ends[last]
            # Any changed function inside [lo, nfirst) must not be covered by either aligned segment.
            ch = [(a, b) for a, b in changed_ranges if a < nfirst and b > lo]
            if ch:
                c_end = min(a for a, _b in ch)
                c_next = max(b for _a, b in ch)
                # Ensure non-overlap in build coordinates: c_end + d <= c_next + nd
                if c_end + d > c_next + nd:
                    c_end = max(lo, c_next + nd - d)
                segs.append((cut, c_end, d, '.text'))
                cut = c_next
                notes.append((c_end, c_next, '.text'))
                continue
            fwd = lo
            while fwd < nfirst:
                bo, bn = old.read_va(fwd, 1), new.read_va(fwd + d, 1)
                if bo is None or bn is None or bo != bn:
                    break
                fwd += 1
            bwd = nfirst
            while bwd > lo:
                bo, bn = old.read_va(bwd - 1, 1), new.read_va(bwd - 1 + nd, 1)
                if bo is None or bn is None or bo != bn:
                    break
                bwd -= 1
            if nd >= d:
                c = bwd if bwd <= fwd else fwd
                segs.append((cut, c, d, '.text'))
                cut = c
            else:
                # Delta decreases across an unchanged gap (e.g. padding absorbing +0x100 -> 0):
                # keep a clean gap so forward [cut, c_end)+d and [c_next, ...)+nd never overlap in build coords.
                c_end = min(fwd, nfirst + nd - d)
                c_next = max(bwd, c_end + d - nd)
                segs.append((cut, c_end, d, '.text'))
                cut = c_next
                if c_end < c_next:
                    notes.append((c_end, c_next, '.text'))
            if fwd != bwd and nd >= d:
                notes.append((min(fwd, bwd), max(fwd, bwd), '.text'))
        else:
            segs.append((cut, te, d, '.text'))
    return segs, notes


def decode_pairs_elf(old, new, pairs):
    """Decode aligned ELF .text spans whose bytes differ; extract RIP-relative and rel32 branch anchors."""
    import capstone
    md = capstone.Cs(capstone.CS_ARCH_X86, capstone.CS_MODE_64)
    mdd = capstone.Cs(capstone.CS_ARCH_X86, capstone.CS_MODE_64)
    mdd.detail = True
    anchors = M.Anchors()
    fields = {}
    spans = [(f[0], f[1], g[0] - f[0]) for f, g in pairs]
    gaps = []
    for (a0, a1, d0), (b0, _b1, d1) in zip(spans, spans[1:]):
        if d0 == d1 and a1 < b0 and b0 - a1 <= 0x4000:
            gaps.append((a1, b0, d0))
    for ob, oe, d in spans + gaps:
        raw_o = old.read_va(ob, oe - ob)
        raw_n = new.read_va(ob + d, oe - ob)
        if raw_o is None or raw_n is None or raw_o == raw_n:
            continue
        for oa, osz, _omn, _op in md.disasm_lite(raw_o, ob):
            off0 = oa - ob
            ob_ = raw_o[off0:off0 + osz]
            nb_ = raw_n[off0:off0 + osz]
            if ob_ == nb_:
                continue
            io = next(mdd.disasm(ob_, oa), None)
            inn = next(mdd.disasm(nb_, oa + d), None)
            if io is None or inn is None or io.size != osz or inn.size != osz or io.mnemonic != inn.mnemonic:
                continue
            fo = M.instruction_fields(capstone, io, ob_)
            fn = M.instruction_fields(capstone, inn, nb_)
            if [f[:3] for f in fo] != [f[:3] for f in fn]:
                continue
            for (off, n, kind, vo), (_o2, _n2, _k2, vn) in zip(fo, fn):
                if kind == 'rva' or vo == vn:
                    continue
                to, tn = oa + osz + vo, oa + d + osz + vn
                anchors.add(to, tn, f'{kind} {oa:x}')
                fields[oa + off] = (n, to, tn, kind)
    return anchors, fields


def elf_vtables(im):
    """Scan .data.rel.ro for Itanium C++ ABI vtables: [(vt_va, count, offset_to_top, mangled_name)]."""
    relro = im.elf.sections.get('.data.rel.ro')
    rodata = im.elf.sections.get('.rodata')
    if not relro or not rodata:
        return []
    r_lo, r_hi = relro['addr'], relro['addr'] + relro['size']
    ro_lo, ro_hi = rodata['addr'], rodata['addr'] + rodata['size']
    ts, te = im.text_va, im.text_end_va
    blob = im.elf.section_bytes('.data.rel.ro')
    ro_blob = im.elf.section_bytes('.rodata')

    def read_typeinfo_name(ti_va):
        if not (r_lo <= ti_va <= r_hi - 16):
            return None
        name_va = struct.unpack_from('<Q', blob, ti_va - r_lo + 8)[0]
        if not (ro_lo <= name_va < ro_hi):
            return None
        off = name_va - ro_lo
        end = ro_blob.find(b'\0', off, min(ro_hi - ro_lo, off + 512))
        if end < 0 or end - off < 3:
            return None
        raw = ro_blob[off:end]
        if not all(33 <= c < 127 for c in raw):
            return None
        # Basic Itanium mangled type name check: N...E, St..., or <len><ident>
        if not (raw.startswith((b'N', b'St', b'Z', b'P', b'K')) or (48 <= raw[0] <= 57)):
            return None
        return raw

    out = []
    i, nbytes = 16, len(blob)
    while i <= nbytes - 8:
        ti_va = struct.unpack_from('<Q', blob, i - 8)[0]
        name = read_typeinfo_name(ti_va)
        if name is not None:
            off_top = struct.unpack_from('<q', blob, i - 16)[0]
            if -0x100000 <= off_top <= 0:
                vt_va = r_lo + i
                slots = 0
                while i + 8 * slots <= nbytes - 8:
                    fn_va = struct.unpack_from('<Q', blob, i + 8 * slots)[0]
                    if ts <= fn_va < te or fn_va == 0:
                        slots += 1
                    else:
                        break
                if slots > 0:
                    out.append((vt_va, slots, off_top, name))
                    i += 8 * slots
                    continue
        i += 8
    return out


def match_vtables_elf(old, new, tmap, changed_fn_map):
    """Match Itanium C++ ABI vtables by (mangled_name, offset_to_top), verifying every .text slot via tmap."""
    vo = elf_vtables(old)
    vn = elf_vtables(new)
    by_key_o = collections.defaultdict(list)
    by_key_n = collections.defaultdict(list)
    for row in vo:
        by_key_o[(row[3], row[2])].append(row)
    for row in vn:
        by_key_n[(row[3], row[2])].append(row)
    rows, problems = [], []
    for key, lo_list in sorted(by_key_o.items()):
        ln_list = by_key_n.get(key, [])
        if len(lo_list) != len(ln_list):
            problems.append(f'vtable {key[0][:60]!r} off {key[1]}: count {len(lo_list)} -> {len(ln_list)}')
            continue
        for (oa, oc, _ot, name), (na, nc, _nt, _nn) in zip(lo_list, ln_list):
            if oc != nc:
                problems.append(f'vtable {name[:60]!r} at {oa:#x}: {oc} slots -> {nc}')
                continue
            bad_slot = False
            for s in range(oc):
                fo = struct.unpack('<Q', old.read_va(oa + 8 * s, 8))[0]
                fn = struct.unpack('<Q', new.read_va(na + 8 * s, 8))[0]
                if fo == 0 and fn == 0:
                    continue
                if tmap(fo) != fn and changed_fn_map.get(fo) != fn:
                    problems.append(f'vtable {name[:60]!r} at {oa:#x} slot {s}: {fo:#x} -> {fn:#x}')
                    bad_slot = True
                    break
            if not bad_slot:
                rows.append((oa - 16, oa + 8 * oc, na - oa, name.decode('ascii', 'replace')))
    rows.sort()
    return rows, problems


def linux_source_files():
    return sorted(LINUX_DIR.glob('gate_*.h')) + [LINUX_DIR / 'gate_linux.c']


def elf_same_rodata(old, new, to, tn):
    """Both targets sit in .rodata and hold the same 8 bytes (or NUL-terminated string)."""
    so, sn = old.section_of(to), new.section_of(tn)
    if so != '.rodata' or sn != '.rodata':
        return False
    bo, bn = old.read_va(to, 8), new.read_va(tn, 8)
    return bo is not None and bn is not None and bo == bn


def elf_redecoded(old, new, at, d, m):
    import capstone
    if not M._REDECODE:
        md = capstone.Cs(capstone.CS_ARCH_X86, capstone.CS_MODE_64)
        md.detail = True
        M._REDECODE.append(md)
    md = M._REDECODE[0]
    for back in range(1, 15):
        s = at - back
        ob_ = old.read_va(s, 15)
        if ob_ is None:
            continue
        io = next(md.disasm(ob_, s), None)
        if io is None or s + io.size <= at:
            continue
        nb_ = new.read_va(s + d, io.size)
        if nb_ is None:
            continue
        inn = next(md.disasm(nb_, s + d), None)
        if inn is None or inn.size != io.size or inn.mnemonic != io.mnemonic:
            continue
        raw_o, raw_n = bytes(ob_[:io.size]), bytes(nb_)
        fo = M.instruction_fields(capstone, io, raw_o)
        fn = M.instruction_fields(capstone, inn, raw_n)
        if [f[:3] for f in fo] != [f[:3] for f in fn]:
            continue
        mask = bytearray(io.size)
        ok = True
        end = 0
        for (off, n, kind, vo), (_o2, _n2, _k2, vn) in zip(fo, fn):
            if kind == 'rva':
                continue
            for q in range(n):
                mask[off + q] = 1
            if vo != vn:
                to, tn = s + io.size + vo, s + d + io.size + vn
                if m(to) != tn and not elf_same_rodata(old, new, to, tn):
                    ok = False
            if s + off <= at < s + off + n:
                end = s + off + n
        if ok and end and all(raw_o[q] == raw_n[q] or mask[q] for q in range(io.size)):
            return end
    return 0


def elf_range_equivalent(old, new, va, n, d, fields, m, number):
    """Compare old [va, va+n) vs new [va+d, va+d+n); return list of unexplained offsets."""
    x = old.read_va(va, n)
    y = new.read_va(va + d, n)
    if x is None or y is None:
        return list(range(n))
    if x == y:
        return []
    bad, k = [], 0
    while k < n:
        if x[k] == y[k]:
            k += 1
            continue
        at = va + k
        # 1. GNU Build ID descriptor inside .note.gnu.build-id
        if old.build_id_desc_va <= at < old.build_id_desc_va + 20 and d == 0:
            k = (old.build_id_desc_va + 20) - va
            continue
        # 2. Decoded instruction reference field
        e = M.field_explained(at, fields, m)
        if not e and old.text_va <= at < old.text_end_va:
            e = elf_redecoded(old, new, at, d, m)
        # 3. Build number literal (611726 -> number)
        if not e:
            for back in range(4):
                f = at - back
                bo = old.read_va(f, 4)
                bn = new.read_va(f + d, 4)
                if bo and bn and struct.unpack('<I', bo)[0] == LINUX_BASE_BUILD['number'] and \
                        struct.unpack('<I', bn)[0] == number:
                    e = f + 4
                    break
        if e:
            k = e - va
            continue
        bad.append(k)
        k += 1
    return bad


def find_elf_pins(files, old, macros):
    """{sha: (va, length, [where])} for every image SHA-256 pin in src/native/engine/linux/."""
    pins, other = {}, {}
    cache = {}

    def sha_of(va, n):
        key = (va, n)
        if key not in cache:
            b = old.read_va(va, n)
            cache[key] = hashlib.sha256(b).hexdigest() if b is not None else None
        return cache[key]

    # 1. Explicit lx_sites[] rows in gate_sites.h (handles hex and decimal lengths like 32).
    sites_h = LINUX_DIR / 'gate_sites.h'
    stext = sites_h.read_text(encoding='utf-8', errors='replace')
    for mm in LX_SITE_ROW.finditer(stext):
        _name, va_s, len_s, sha = mm.groups()
        va, ln = int(va_s, 0), int(len_s, 0)
        line = stext.count('\n', 0, mm.start()) + 1
        where = f'{T.relative(sites_h)}:{line}'
        if sha_of(va, ln) == sha:
            if sha in pins:
                pins[sha][2].append(where)
            else:
                pins[sha] = (va, ln, [where])

    # 2. All other SHA-256 literals in src/native/engine/linux/*.{h,c}.
    texts = {f: stripped(f) for f in files}
    lines_of = {f: t.split('\n') for f, t in texts.items()}
    statements_of = {f: Statements(t) for f, t in texts.items()}
    uses = collections.defaultdict(list)
    defined = {}
    for f, t in texts.items():
        for mm in DEFINE_SHA.finditer(t):
            defined[mm.group(1)] = mm.group(2)
        for mm in re.finditer(r'static\s+const\s+char\s+([A-Za-z_]\w*)\s*\[\s*\]\s*=\s*"([0-9a-f]{64})"', t):
            defined[mm.group(1)] = mm.group(2)
    if defined:
        pat = re.compile(r'\b(' + '|'.join(map(re.escape, defined)) + r')\b')
        for f, t in texts.items():
            for i, line in enumerate(lines_of[f]):
                for mm in pat.finditer(line):
                    uses[mm.group(1)].append((f, i))

    lo_va, hi_va = old.base, old.base + old.image_size

    def attempt(sha, windows):
        for text in windows:
            vals = numbers_in(text, macros)
            vas = [v for v in vals if lo_va <= v < hi_va]
            for a in vas:
                for b in vals:
                    for n in (b, b - a):
                        if 0 < n <= 0x400000 and a + n <= hi_va and sha_of(a, n) == sha:
                            return a, n
        return None

    for f, t in texts.items():
        lines = lines_of[f]
        for i, line in enumerate(lines):
            for mm in SHA.finditer(line):
                sha = mm.group(1)
                where = f'{T.relative(f)}:{i + 1}'
                if sha in pins:
                    if where not in pins[sha][2]:
                        pins[sha][2].append(where)
                    continue
                if sha == old.sha256:
                    other.setdefault(sha, []).append(where)
                    continue
                windows = [line, '\n'.join(lines[max(0, i - 4):i + 2]),
                           '\n'.join(lines[max(0, i - 16):i + 4]),
                           statements_of[f].around_line(i, mm.start())]
                dm = DEFINE_SHA.search(line) or re.search(r'static\s+const\s+char\s+([A-Za-z_]\w*)\s*\[\s*\]\s*=\s*"', line)
                if dm:
                    for uf, ui in uses.get(dm.group(1), ()):
                        ul = lines_of[uf]
                        windows += [ul[ui], '\n'.join(ul[max(0, ui - 12):ui + 4]),
                                    statements_of[uf].around_line(ui)]
                hit = attempt(sha, windows)
                if hit:
                    pins[sha] = (hit[0], hit[1], [where])
                else:
                    other.setdefault(sha, []).append(where)
    return pins, other


def elf_data_segments(old, new, anchors, vt_rows):
    """Derive VA segments for ELF headers, .rodata, .data.rel.ro, .data, .bss."""
    segs = []
    problems = []
    # 1. ELF headers / PT_NOTE [0x400000, text_va): delta 0.
    segs.append((old.base, old.text_va, 0, '.headers'))

    # 2. .rodata: find constant-delta runs from decoded anchors into .rodata, refine boundaries.
    ro_old = old.elf.sections['.rodata']
    ro_new = new.elf.sections['.rodata']
    ro_lo, ro_hi = ro_old['addr'], ro_old['addr'] + ro_old['size']
    ro_points = sorted((a, b) for a, (b, _w) in anchors.seen.items() if ro_lo <= a < ro_hi)
    if ro_points:
        ro_runs = M.runs_of(ro_points)
        cut = ro_lo
        for k, (_first, last, d) in enumerate(ro_runs):
            if k + 1 < len(ro_runs):
                nfirst, _nl, nd = ro_runs[k + 1]
                fwd = last
                while fwd < nfirst:
                    bo, bn = old.read_va(fwd, 1), new.read_va(fwd + d, 1)
                    if bo is None or bn is None or bo != bn:
                        break
                    fwd += 1
                bwd = nfirst
                while bwd > last:
                    bo, bn = old.read_va(bwd - 1, 1), new.read_va(bwd - 1 + nd, 1)
                    if bo is None or bn is None or bo != bn:
                        break
                    bwd -= 1
                if nd >= d:
                    c = bwd if bwd <= fwd else fwd
                    segs.append((cut, c, d, '.rodata'))
                    cut = c
                else:
                    c_end = min(fwd, nfirst + nd - d)
                    c_next = max(bwd, c_end + d - nd)
                    segs.append((cut, c_end, d, '.rodata'))
                    cut = c_next
            else:
                segs.append((cut, ro_hi, d, '.rodata'))
    elif ro_old['size'] == ro_new['size']:
        segs.append((ro_lo, ro_hi, ro_new['addr'] - ro_lo, '.rodata'))
    else:
        problems.append('.rodata has no reference anchors and changed size')

    # 3. .data.rel.ro, .data, .bss (and .tdata/.tbss/.got): check section layout & anchor agreement.
    for sname in ('.tdata', '.tbss', '.init_array', '.fini_array', '.data.rel.ro', '.dynamic', '.got', '.got.plt', '.data', '.bss'):
        so = old.elf.sections.get(sname)
        sn = new.elf.sections.get(sname)
        if not so or not sn or not so['size']:
            continue
        a0, a1 = so['addr'], so['addr'] + so['size']
        d_sec = sn['addr'] - so['addr']
        sec_anchors = [(a, b) for a, (b, _w) in anchors.seen.items() if a0 <= a < a1]
        if so['size'] == sn['size'] and all(b - a == d_sec for a, b in sec_anchors):
            segs.append((a0, a1, d_sec, sname))
        else:
            # Fall back to anchor-derived runs if globals shifted within the section.
            if not sec_anchors:
                problems.append(f'{sname} changed size ({so["size"]:#x} -> {sn["size"]:#x}) with no anchors')
                continue
            pts = sorted(sec_anchors)
            for first, last, d in M.runs_of(pts):
                segs.append((first, last + 8, d, sname))
    # Verify all RTTI-matched vtables agree with the derived data segments.
    dmap = M.Map([s[:3] for s in segs])
    for va0, va1, vd, vname in vt_rows:
        if dmap(va0) != va0 + vd:
            problems.append(f'vtable {vname[:60]} at {va0:#x} delta {vd:+#x} disagrees with section segment')
    return segs, problems


def build_elf(base_path, build_path, name, number, steam):
    old, new = ElfBuildImage(base_path), ElfBuildImage(build_path)
    problems = []
    if (old.tls_vaddr, old.tls_memsz, old.tls_align) != (new.tls_vaddr, new.tls_memsz, new.tls_align):
        problems.append(f'PT_TLS changed: ({old.tls_vaddr:#x},{old.tls_memsz:#x},{old.tls_align:#x}) -> '
                        f'({new.tls_vaddr:#x},{new.tls_memsz:#x},{new.tls_align:#x})')
    pairs, changed = align_elf_functions(old, new)
    changed_ranges = [(f[0], f[1]) for _tag, fo, _fn in changed for f in fo]
    changed_fn_map = {}
    for tag, fo, fn in changed:
        if tag == 'replace' and len(fo) == len(fn):
            for (oa, _ob), (na, _nb) in zip(fo, fn):
                changed_fn_map[oa] = na
    tsegs, tnotes = text_segments_elf(old, new, pairs, changed_ranges)
    for seg in tsegs:
        if seg[2] % 16:
            problems.append(f'.text segment {seg[0]:x}..{seg[1]:x} moves by {seg[2]:+#x}, not a multiple of 16')
    anchors, fields = decode_pairs_elf(old, new, pairs)
    if anchors.conflicts:
        problems.append(f'{len(anchors.conflicts)} conflicting references')
    tmap = M.Map([s[:3] for s in tsegs])
    disagree = [(a, b, why) for a, (b, why) in anchors.seen.items()
                if old.text_va <= a < old.text_end_va and tmap(a) != b and changed_fn_map.get(a) != b]
    if disagree:
        problems.append(f'{len(disagree)} references into .text disagree with the segments')
    vt_rows, vt_problems = match_vtables_elf(old, new, tmap, changed_fn_map)
    problems.extend(vt_problems)
    dsegs, dproblems = elf_data_segments(old, new, anchors, vt_rows)
    problems.extend(dproblems)

    # Full VA map (merged .headers, .text, .rodata, .data.rel.ro, .data, .bss).
    all_va_segs = merge([(s, e, d) for s, e, d, _n in tsegs + dsegs])
    vmap = M.Map(all_va_segs)
    vmap_with_changed = lambda va: vmap(va) if vmap(va) is not None else changed_fn_map.get(va)

    # 1. Check every constant VA in src/native/engine/linux/ is mapped.
    files = linux_source_files()
    texts = [stripped(f) for f in files]
    macros = L.collect_macros(texts)
    consts = gate_constants(files, macros, old.base, old.base + old.image_size)
    unmapped, text_notes = [], []
    for va, where in sorted(consts.items()):
        if old.text_va <= va < old.text_end_va:
            for c0, c1 in changed_ranges:
                if c0 <= va < c1:
                    text_notes.append(f'{va:x} lies in changed function {c0:x}..{c1:x} ({", ".join(sorted(where)[:3])})')
        sec = old.section_of(va)
        if sec is None or sec.startswith(('.eh_frame', '.gcc_except', '.rela', '.dyn', '.gnu')):
            continue
        if vmap(va) is None:
            unmapped.append((va, sec, 'unmapped', sorted(where)))

    # 2. Prove and rehash every pin in src/native/engine/linux/.
    pins, other = find_elf_pins(files, old, macros)
    pin_rows, pin_problems, same, same_pins = [], [], 0, []
    for sha, (va, n, where) in sorted(pins.items(), key=lambda kv: kv[1][:2]):
        seg = vmap.find(va)
        seg_end = vmap.find(va + n - 1)
        if seg is None or seg_end is None or seg[2] != seg_end[2]:
            pin_problems.append(f'{va:x}+{n} crosses or misses a segment ({where[0]})')
            continue
        d = seg[2]
        if old.text_va <= va < old.text_end_va:
            for c0, c1 in changed_ranges:
                if va < c1 and c0 < va + n:
                    pin_problems.append(f'{va:x}+{n} overlaps changed function {c0:x}..{c1:x} ({where[0]})')
        bad = elf_range_equivalent(old, new, va, n, d, fields, vmap_with_changed, number)
        if bad:
            pin_problems.append(f'{va:x}+{n} differs at +{",+".join(f"{k:x}" for k in bad[:6])} ({where[0]})')
            continue
        new_sha = hashlib.sha256(new.read_va(va + d, n)).hexdigest()
        if new_sha == sha:
            same += 1
            same_pins.append(sha)
        else:
            pin_rows.append((va + d - old.base, n, sha, new_sha, va - old.base))

    # 3. Check byte literals and LX_*_ORIGINAL 8-byte words in src/native/engine/linux/.
    byte_rows, byte_problems, bytes_same = [], [], 0
    # 3a. LX_*_ORIGINAL qwords paired with their VA macro.
    sites_consts = {}
    sites_text = (LINUX_DIR / 'gate_sites.h').read_text(encoding='utf-8', errors='replace')
    for cname, cval in re.findall(r'^#define (LX_\w+) (0x[0-9a-fA-F]+(?:u|ull)?|\d+(?:u|ull)?)', sites_text, re.M):
        sites_consts[cname] = int(cval.rstrip('ul'), 0)
    orig_qwords = [
        ('LX_DT_LOAD_ORIGINAL', sites_consts['LX_DT_LOAD_VA']),
        ('LX_DT_MIN_ORIGINAL', sites_consts['LX_DT_MIN_VA']),
        ('LX_IMPORT_ENTRY_ORIGINAL', sites_consts['LX_IMPORT_INSERT_VA']),
        ('LX_IMPORT_CLEAR_ORIGINAL', sites_consts['LX_IMPORT_CLEAR_VA']),
        ('LX_PATH_RELEASE_ORIGINAL', sites_consts['LX_PATH_RELEASE_SITE'] & ~7),
        ('LX_ERNG_SITE_ORIGINAL', sites_consts['LX_ERNG_SITE_VA']),
        ('LX_BOOT_HOLD_ENTRY_ORIGINAL', sites_consts['LX_BOOT_HOLD_MOVE_VA']),
        ('LX_EVENT_CALL_WORD_ORIGINAL', sites_consts['LX_EVENT_CALL_WORD_VA']),
        ('LX_ID_REMOVE_ENTRY_ORIGINAL', sites_consts['LX_ID_REMOVE_VA']),
        ('LX_ID_ASSIGN_ENTRY_ORIGINAL', sites_consts['LX_ID_ASSIGN_VA']),
        ('LX_EXEC_RUN_ENTRY_ORIGINAL', sites_consts['LX_EXEC_RUN_VA']),
        ('LX_EXEC_RANGE_ENTRY_ORIGINAL', sites_consts['LX_EXEC_RANGE_VA']),
        ('LX_GENERATE_ENTRY_ORIGINAL', sites_consts['LX_GENERATE_VA']),
        ('LX_ATTENTION_ENTRY_ORIGINAL', sites_consts['LX_ATTENTION_VA']),
        ('LX_FR_ENTRY_ORIGINAL', sites_consts['LX_FR_REFRESH_VA']),
    ]
    for oname, ova in orig_qwords:
        lit = struct.pack('<Q', sites_consts[oname])
        if old.read_va(ova, 8) != lit:
            byte_problems.append(f'{oname} at {ova:#x} does not match base ELF')
            continue
        seg = vmap.find(ova)
        if seg is None:
            byte_problems.append(f'{oname} at {ova:#x} unmapped')
            continue
        d = seg[2]
        got = new.read_va(ova + d, 8)
        if got == lit:
            bytes_same += 1
        else:
            bad = elf_range_equivalent(old, new, ova, 8, d, fields, vmap_with_changed, number)
            if bad:
                byte_problems.append(f'{oname} at {ova:#x} differs at +{bad[0]:x}')
            else:
                byte_rows.append((ova - old.base, lit, got, f'linux/gate_sites.h:{oname}'))
    # 3b. Byte-array literals in gate_*.h that sit at a VA named nearby.
    for f in files:
        if f.name == 'gate_sites.h':
            continue
        raw_t = f.read_text(encoding='utf-8', errors='replace')
        lines = raw_t.split('\n')
        for mm in ARR_BYTES.finditer(raw_t):
            lit = bytes(int(h, 16) for h in re.findall(r'0x([0-9a-fA-F]{1,2})', mm.group(1)))
            if len(lit) < 4:
                continue
            i = raw_t.count('\n', 0, mm.start())
            win = '\n'.join(lines[max(0, i - 6):i + 3])
            hit = None
            for v in numbers_in(win, macros):
                if not (old.base <= v < old.base + old.image_size):
                    continue
                for k in range(-16, 17):
                    b = old.read_va(v + k, len(lit))
                    if b == lit:
                        hit = v + k
                        break
                if hit is not None:
                    break
            if hit is None:
                continue
            seg = vmap.find(hit)
            if seg is None or vmap.find(hit + len(lit) - 1) != seg:
                continue
            d = seg[2]
            got = new.read_va(hit + d, len(lit))
            if got == lit:
                bytes_same += 1
            else:
                bad = elf_range_equivalent(old, new, hit, len(lit), d, fields, vmap_with_changed, number)
                if bad:
                    byte_problems.append(f'{hit:#x}+{len(lit)} differs at +{bad[0]:x} ({T.relative(f)}:{i + 1})')
                else:
                    byte_rows.append((hit - old.base, lit, got, f'{T.relative(f)}:{i + 1}'))
    byte_rows = sorted({(a, lit): (a, lit, got, w) for a, lit, got, w in byte_rows}.values())

    # 4. Exact reciprocal windows (src/native/portable_math/preload/exact_reciprocal_linux_sites.h).
    xrcp_text = LINUX_XRCP_H.read_text(encoding='utf-8')
    xrcp_base = [(int(a, 16), int(n), int(h, 16)) for a, n, h in LX_XRCP_ROW.findall(xrcp_text)]
    xrcp_decl = int(re.search(r'#define XRCP_LINUX_WINDOWS (\d+)u', xrcp_text).group(1))
    if len(xrcp_base) != xrcp_decl:
        raise SystemExit(f'{LINUX_XRCP_H}: {len(xrcp_base)} windows read, {xrcp_decl} declared')
    xrcp_rows, xrcp_problems = [], []
    for idx, (va, n, digest) in enumerate(xrcp_base):
        if fnv1a64(old.read_va(va, n)) != digest:
            raise SystemExit(f'Linux xrcp window {idx} {va:#x}+{n}: digest mismatch on base ELF')
        seg, seg_end = vmap.find(va), vmap.find(va + n - 1)
        if seg is None or seg_end is None or seg[2] != seg_end[2]:
            xrcp_problems.append(f'xrcp window {va:#x}+{n} crosses segment boundary')
            xrcp_rows.append((va, 0))
            continue
        d = seg[2]
        if any(va < c1 and c0 < va + n for c0, c1 in changed_ranges):
            xrcp_problems.append(f'xrcp window {va:#x}+{n} in changed function')
            xrcp_rows.append((va + d, 0))
            continue
        bad = elf_range_equivalent(old, new, va, n, d, fields, vmap_with_changed, number)
        if bad:
            xrcp_problems.append(f'xrcp window {va:#x}+{n} differs at +{bad[0]:x}')
            xrcp_rows.append((va + d, 0))
            continue
        xrcp_rows.append((va + d, fnv1a64(new.read_va(va + d, n))))

    # 5. Portable decimal readers (read64, read32).
    dec_rows, dec_problems = [], []
    for dname, dva, dsz, ddig in LINUX_DECIMAL_READERS:
        if fnv1a64(old.read_va(dva, dsz)) != ddig:
            raise SystemExit(f'Linux decimal {dname} {dva:#x}+{dsz}: digest mismatch on base ELF')
        seg, seg_end = vmap.find(dva), vmap.find(dva + dsz - 1)
        if seg is None or seg_end is None or seg[2] != seg_end[2]:
            dec_problems.append(f'decimal {dname} {dva:#x}+{dsz} crosses segment boundary')
            dec_rows.append((dname, dva, dsz, 0))
            continue
        d = seg[2]
        bad = elf_range_equivalent(old, new, dva, dsz, d, fields, vmap_with_changed, number)
        if bad:
            dec_problems.append(f'decimal {dname} {dva:#x}+{dsz} differs at +{bad[0]:x}')
            dec_rows.append((dname, dva + d, dsz, 0))
            continue
        dec_rows.append((dname, dva + d, dsz, fnv1a64(new.read_va(dva + d, dsz))))

    # Convert VA segments to RVA segments (relative to LINUX_IMAGE_BASE = 0x400000).
    rva_rows = [(s - old.base, e - old.base, d) for s, e, d in all_va_segs]
    return dict(
        old=old, new=new, pairs=pairs, changed=changed, changed_ranges=changed_ranges,
        anchors=anchors, tsegs=tsegs, tnotes=tnotes, disagree=disagree, vt_rows=vt_rows,
        rows=rva_rows, pins=pin_rows, pins_found=pins, same=same, same_pins=sorted(same_pins),
        other=other, unmapped=unmapped, problems=problems + dec_problems,
        pin_problems=pin_problems + byte_problems, text_notes=text_notes, consts=consts,
        byte_rows=byte_rows, bytes_same=bytes_same, xrcp_rows=xrcp_rows, xrcp_base=xrcp_base,
        xrcp_problems=xrcp_problems, dec_rows=dec_rows, name=name, number=number, steam=steam,
    )


def header_linux(t, base):
    old, new = t['old'], t['new']
    rows = t['rows']
    back = sorted(((s + d, e + d, -d) for s, e, d in rows))
    for (s0, e0, _d0), (s1, _e1, _d1) in zip(back, back[1:]):
        if s1 < e0:
            raise SystemExit(f'Linux build RVA ranges overlap at {s1:#x}')
    L_ = []
    p = L_.append

    def bid_bytes(hexstr):
        bs = bytes.fromhex(hexstr)
        return '{' + ','.join(f'0x{b:02x}' for b in bs) + '}'

    p('/* GENERATED by tools/dev/x4_build_table.py --elf; do not edit. The Linux ELF64 X4 builds the gate')
    p(' * and portable-math preload accept, and the RVA/pin/literal map from base 611726 to each later build.')
    p(' * Every segment row is relative to LX_IMAGE_BASE (0x400000); every pin, byte literal, reciprocal')
    p(' * window and decimal reader was proven instruction-equivalent across both executables.')
    p(f' * base  {old.path.name} size {old.size} sha256 {old.sha256} build_id {old.build_id}')
    p(f' * build {new.path.name} size {new.size} sha256 {new.sha256} build_id {new.build_id} */')
    p('#pragma once')
    p('#include <stdint.h>')
    p('')
    p('typedef struct {')
    p('    uint32_t start, end;')
    p('    int32_t delta;')
    p('} x4_linux_segment;')
    p('typedef struct {')
    p('    uint32_t rva, length;')
    p('    const char *sha900, *sha;')
    p('} x4_linux_pin;')
    p('typedef struct {')
    p('    uint32_t rva, length;')
    p('    const char *bytes900, *bytes;')
    p('} x4_linux_bytes;')
    p('typedef struct {')
    p('    uint16_t index;')
    p('    uint64_t digest;')
    p('} x4_linux_xrcp_override;')
    p('typedef struct {')
    p('    const char *name;')
    p('    uint32_t number, steam;')
    p('    unsigned long long size;')
    p('    const char *sha256;')
    p('    const char *build_id_hex;')
    p('    unsigned char build_id[20];')
    p('    uint32_t text_va, text_end_va, tls_vaddr, tls_memsz, tls_align, image_size;')
    p('    const x4_linux_segment *forward, *back;')
    p('    unsigned rows;')
    p('    const x4_linux_pin *pins;')
    p('    const unsigned short *pin_order;')
    p('    unsigned npins;')
    p('    const x4_linux_bytes *bytes;')
    p('    unsigned nbytes;')
    p('    const x4_linux_xrcp_override *xrcp_overrides;')
    p('    unsigned nxrcp_overrides;')
    p('    uint32_t dec64_va, dec64_size;')
    p('    uint64_t dec64_digest;')
    p('    uint32_t dec32_va, dec32_size;')
    p('    uint64_t dec32_digest;')
    p('} x4_linux_build_info;')
    p('')
    p(f'#define X4LB1_ROWS {len(rows)}u')
    p(f'#define X4LB1_PINS {len(t["pins"])}u')
    p('static const x4_linux_segment x4lb1_forward[X4LB1_ROWS] = {')
    for i in range(0, len(rows), 4):
        p('    ' + ''.join(f'{{0x{s:x}u,0x{e:x}u,{d}}},' for s, e, d in rows[i:i + 4]))
    p('};')
    p('#ifndef X4_LINUX_TABLE_PRELOAD_ONLY')
    p('static const x4_linux_segment x4lb1_back[X4LB1_ROWS] = {')
    for i in range(0, len(back), 4):
        p('    ' + ''.join(f'{{0x{s:x}u,0x{e:x}u,{d}}},' for s, e, d in back[i:i + 4]))
    p('};')
    p('static const x4_linux_pin x4lb1_pins[X4LB1_PINS] = {')
    pins = sorted(t['pins'])
    for rva, n, sha, new_sha, _a in pins:
        p(f'    {{0x{rva:x}u,{n}u,"{sha}","{new_sha}"}},')
    p('};')
    p('static const unsigned short x4lb1_pin_order[X4LB1_PINS] = {')
    order = sorted(range(len(pins)), key=lambda i: (pins[i][2], pins[i][1]))
    for i in range(0, len(order), 24):
        p('    ' + ''.join(f'{k},' for k in order[i:i + 24]))
    p('};')
    p(f'#define X4LB1_BYTES {max(1, len(t["byte_rows"]))}u')
    p('static const x4_linux_bytes x4lb1_bytes[X4LB1_BYTES] = {')
    for a, lit, got, where in t['byte_rows']:
        esc = lambda b: ''.join(f'\\x{c:02x}' for c in b)
        p(f'    {{0x{a:x}u,{len(lit)}u,"{esc(lit)}","{esc(got)}"}}, /* {where} */')
    if not t['byte_rows']:
        p('    {0u,0u,"",""},')
    p('};')
    p('#endif')
    overrides = [(i, new_dig) for i, ((_va, _n, old_dig), (_nva, new_dig)) in enumerate(zip(t['xrcp_base'], t['xrcp_rows']))
                 if new_dig != old_dig]
    p(f'#define X4LB1_XRCP_OVERRIDES {max(1, len(overrides))}u')
    p('static const x4_linux_xrcp_override x4lb1_xrcp_overrides[X4LB1_XRCP_OVERRIDES] = {')
    for idx, dig in overrides:
        p(f'    {{{idx}u,0x{dig:016x}ULL}},')
    if not overrides:
        p('    {0u,0ULL},')
    p('};')
    dec64_old, dec32_old = LINUX_DECIMAL_READERS
    dec64_new, dec32_new = t['dec_rows']
    p('static const x4_linux_build_info x4_linux_builds[] = {')
    p(f'    {{"{base["name"]}",{base["number"]}u,{base["steam"]}u,{old.size}ull,"{old.sha256}",')
    p(f'     "{old.build_id}",{bid_bytes(old.build_id)},')
    p(f'     0x{old.text_va:x}u,0x{old.text_end_va:x}u,0x{old.tls_vaddr:x}u,0x{old.tls_memsz:x}u,0x{old.tls_align:x}u,0x{old.image_size:x}u,')
    p('     NULL,NULL,0u,NULL,NULL,0u,NULL,0u,NULL,0u,')
    p(f'     0x{dec64_old[1]:x}u,0x{dec64_old[2]:x}u,0x{dec64_old[3]:016x}ULL,')
    p(f'     0x{dec32_old[1]:x}u,0x{dec32_old[2]:x}u,0x{dec32_old[3]:016x}ULL}},')
    p(f'    {{"{t["name"]}",{t["number"]}u,{t["steam"]}u,{new.size}ull,"{new.sha256}",')
    p(f'     "{new.build_id}",{bid_bytes(new.build_id)},')
    p(f'     0x{new.text_va:x}u,0x{new.text_end_va:x}u,0x{new.tls_vaddr:x}u,0x{new.tls_memsz:x}u,0x{new.tls_align:x}u,0x{new.image_size:x}u,')
    p('#ifndef X4_LINUX_TABLE_PRELOAD_ONLY')
    p(f'     x4lb1_forward,x4lb1_back,X4LB1_ROWS,x4lb1_pins,x4lb1_pin_order,X4LB1_PINS,x4lb1_bytes,{len(t["byte_rows"])}u,')
    p('#else')
    p('     x4lb1_forward,NULL,X4LB1_ROWS,NULL,NULL,0u,NULL,0u,')
    p('#endif')
    p(f'     x4lb1_xrcp_overrides,{len(overrides)}u,')
    p(f'     0x{dec64_new[1]:x}u,0x{dec64_new[2]:x}u,0x{dec64_new[3]:016x}ULL,')
    p(f'     0x{dec32_new[1]:x}u,0x{dec32_new[2]:x}u,0x{dec32_new[3]:016x}ULL}},')
    p('};')
    p('#define X4_LINUX_BUILDS ((unsigned)(sizeof(x4_linux_builds) / sizeof(*x4_linux_builds)))')
    return '\n'.join(L_) + '\n'


def report_elf(t, out):
    p = lambda *a: print(*a, file=out)
    old, new = t['old'], t['new']
    p(f'base  {old.path}  size {old.size}  sha256 {old.sha256}  build_id {old.build_id}')
    p(f'build {new.path}  size {new.size}  sha256 {new.sha256}  build_id {new.build_id}')
    p(f'FDE functions {len(old.funcs)} -> {len(new.funcs)}; aligned {len(t["pairs"])}; '
      f'anchors {len(t["anchors"].seen)}; conflicts {len(t["anchors"].conflicts)}; '
      f'disagree {len(t["disagree"])}')
    for tag, fo, fn in t['changed']:
        p(f'  {tag}: base ' + ', '.join(f'{a:x}..{b:x}' for a, b in fo) +
          ' | build ' + ', '.join(f'{a:x}..{b:x}' for a, b in fn))
    p(f'Itanium RTTI vtables matched: {len(t["vt_rows"])}')
    p(f'table RVA segments: {len(t["rows"])}')
    for s, e, d in t['rows']:
        p(f'  rva {s:08x}..{e:08x} (va {s + old.base:08x}..{e + old.base:08x}) delta {d:+#x}')
    p(f'Linux gate constants: {len(t["consts"])}; unmapped: {len(t["unmapped"])}; text_notes: {len(t["text_notes"])}')
    for v, sec, how, where in t['unmapped']:
        p(f'  UNMAPPED {v:x} {sec}: {how} ({", ".join(where[:4])})')
    for x in t['text_notes']:
        p(f'  NOTE {x}')
    p(f'pins found: {len(t["pins_found"])}; unchanged: {t["same"]}; rehashed: {len(t["pins"])}; problems: {len(t["pin_problems"])}')
    for x in t['pin_problems']:
        p(f'  PIN {x}')
    p(f'byte literals unchanged: {t["bytes_same"]}; moved: {len(t["byte_rows"])}')
    for a, lit, got, where in t['byte_rows']:
        p(f'  BYTES rva {a:x} (va {a + old.base:x})+{len(lit)} {lit.hex()} -> {got.hex()} ({where})')
    proven_xrcp = sum(1 for _va, h in t['xrcp_rows'] if h)
    changed_xrcp = sum(1 for (_v, _n, oh), (_nv, nh) in zip(t['xrcp_base'], t['xrcp_rows']) if nh and nh != oh)
    p(f'exact reciprocal windows: {len(t["xrcp_rows"])}; proven: {proven_xrcp}; rehashed: {changed_xrcp}; '
      f'problems: {len(t["xrcp_problems"])}')
    for x in t['xrcp_problems']:
        p(f'  XRCP {x}')
    for dname, dva, dsz, ddig in t['dec_rows']:
        p(f'decimal {dname}: va {dva:#x}+{dsz:#x} fnv1a64=0x{ddig:016x}')
    for x in t['problems'][:40]:
        p(f'  PROBLEM {x}')


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument('--base', required=True, type=Path)
    ap.add_argument('--build', type=Path, action='append', help='a later build; once for each, with its three below')
    ap.add_argument('--name', action='append')
    ap.add_argument('--number', type=int, action='append')
    ap.add_argument('--steam', type=int, action='append', help="Steam's build number (0: another shop's)")
    ap.add_argument('--hand', action='append', help="what a person decided for that build (x4_build_moved.py), '-' for none")
    ap.add_argument('--report', type=Path)
    ap.add_argument('--elf', action='store_true',
                    help='ELF64 Linux mode: generate src/native/engine/x4/build_table_linux.h')
    ap.add_argument('--write', action='store_true', help='write the header and the launcher summary')
    ap.add_argument('--check', action='store_true',
                    help='only compare what the sources give the table with what the header was made from (needs only --base)')
    a = ap.parse_args()
    if a.elf:
        if None in (a.build, a.name, a.number, a.steam):
            ap.error('--elf requires --base, --build, --name, --number and --steam')
        t = build_elf(a.base, a.build[0], a.name[0], a.number[0], a.steam[0])
        out = a.report.open('w', encoding='utf-8') if a.report else sys.stdout
        report_elf(t, out)
        failed = bool(t['unmapped'] or t['pin_problems'] or t['problems'] or t['text_notes'] or t['xrcp_problems'])
        if a.write:
            LINUX_HEADER.write_text(header_linux(t, LINUX_BASE_BUILD), encoding='utf-8', newline='\n')
        print(f'elf unmapped {len(t["unmapped"])}, pin problems {len(t["pin_problems"])}, problems {len(t["problems"])}, '
              f'notes {len(t["text_notes"])}, rows {len(t["rows"])}, pins {len(t["pins"])}, '
              f'vtables {len(t["vt_rows"])}, xrcp {sum(1 for _v, h in t["xrcp_rows"] if h)}/{len(t["xrcp_rows"])}')
        return 1 if failed else 0
    if a.check:
        problems = check(a.base)
        for x in problems:
            print(f'build table: {x}; regenerate it (--write) and prove it on both images')
        if not problems:
            print('build table: the sources give what the header was made from')
        return 1 if problems else 0
    lists = [a.build, a.name, a.number, a.steam]
    if None in lists or len({len(x) for x in lists}) != 1:
        ap.error('--build, --name, --number and --steam are needed without --check, once for each later build')
    hands = [None if h == '-' else Path(h) for h in a.hand or []] + [None] * (len(a.build) - len(a.hand or []))
    out = a.report.open('w', encoding='utf-8') if a.report else sys.stdout
    tables, failed = [], False
    for exe, name, number, steam, hand in zip(*lists, hands):
        t = build(a.base, exe, name, number, steam, hand)
        report(t, out)
        failed |= bool(t['unmapped'] or t['pin_problems'] or t['problems'] or t['text_notes'] or t['xrcp_problems'])
        print(f'{name}: unmapped {len(t["unmapped"])}, pin problems {len(t["pin_problems"])}, problems {len(t["problems"])}, '
              f'notes {len(t["text_notes"])}, rows {len(t["rows"])}, pins {len(t["pins"])}, '
              f'exact reciprocal windows {sum(1 for h in t["xrcp_rows"] if h)}/{len(t["xrcp_rows"])}')
        tables.append(t)
    for sha, where in rust_strays(tables).items():
        failed = True
        print(f'RUST digest {sha[:16]} fits no build ({MASKED}?): {", ".join(where[:3])}')
    if a.write:
        HEADER.write_text(header(tables, BASE_BUILD), encoding='utf-8', newline='\n')
        rows = summary(tables, BASE_BUILD)['builds']
        SUMMARY.write_text('"""GENERATED by tools/dev/x4_build_table.py; do not edit. The X4.exe builds the gate accepts\n'
                           '(src/native/engine/x4/build_table.h holds the same identities and the map of each later\n'
                           'build)."""\nBUILDS = (\n' + ''.join(f'    {r!r},\n' for r in rows) + ')\n',
                           encoding='utf-8', newline='\n')
    return 1 if failed else 0


if __name__ == '__main__':
    sys.exit(main())
