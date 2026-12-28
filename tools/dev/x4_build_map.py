"""Map one X4.exe build onto another (offline, read-only): the per-build address table.

The gate is written against X4 9.00 (Steam build 23660954). A later Windows build that is
the same code relinked (a hotfix that changes a few functions) moves most addresses by a
constant per region. This tool derives that map from the two executables and proves it:

  1. .pdata functions are aligned by (size, unwind codes); equal pairs give the .text segments.
  2. Every instruction of every aligned pair whose bytes differ is decoded from both images;
     each rel32, RIP-relative disp32 and image-based disp32 (tables) field that differs
     gives a reference anchor (base target -> build target).
  3. Vtables are matched by their RTTI (type name, offset, cd offset), every entry checked
     against the .text map. .rdata constants and vtables are reordered between two links, so
     outside .text only exact references and vtables are mapped (x4_build_table.py maps the
     objects around the RVAs the gate names).
  4. .text is compared through the map: every byte of the base build equals its mapped byte,
     or sits in a decoded field whose two targets map onto each other, a relocated pointer or
     a 32-bit RVA field that maps, or lies in a function the alignment reports as changed.

Output rows hold addresses, lengths and hashes only, never engine bytes.

  python tools/dev/x4_build_map.py --base <X4 9.00 X4.exe> --build <new X4.exe> --report map.txt --json map.json
"""
import argparse
import bisect
import difflib
import hashlib
import json
import re
import struct
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]


class Image:
    def __init__(self, path):
        import pefile
        self.path = Path(path)
        raw = self.path.read_bytes()
        self.size = len(raw)
        self.sha256 = hashlib.sha256(raw).hexdigest()
        pe = pefile.PE(data=raw, fast_load=True)
        self.timestamp = pe.FILE_HEADER.TimeDateStamp
        self.image_size = pe.OPTIONAL_HEADER.SizeOfImage
        pdata = pe.OPTIONAL_HEADER.DATA_DIRECTORY[3]   # the exception directory (.pdata)
        self.pdata_rva, self.pdata_size = pdata.VirtualAddress, pdata.Size
        self.base = pe.OPTIONAL_HEADER.ImageBase
        self.img = pe.get_memory_mapped_image()
        self.sections = []
        for s in pe.sections:
            name = s.Name.rstrip(b'\0').decode()
            self.sections.append((name, s.VirtualAddress, s.VirtualAddress + s.Misc_VirtualSize,
                                  s.VirtualAddress + min(s.SizeOfRawData, s.Misc_VirtualSize)))
        ex = pe.OPTIONAL_HEADER.DATA_DIRECTORY[3]
        self.funcs = [struct.unpack_from('<III', self.img, ex.VirtualAddress + 12 * i) for i in range(ex.Size // 12)]
        self.relocs = []
        rd = pe.OPTIONAL_HEADER.DATA_DIRECTORY[5]
        at, end = rd.VirtualAddress, rd.VirtualAddress + rd.Size
        while at < end:
            page, block = struct.unpack_from('<II', self.img, at)
            if block < 8:
                break
            for k in range((block - 8) // 2):
                entry = struct.unpack_from('<H', self.img, at + 8 + 2 * k)[0]
                if entry >> 12 == 10:
                    self.relocs.append(page + (entry & 0xfff))
            at += block
        self.relocs.sort()
        self.reloc_set = set(self.relocs)
        self.exports = {}
        try:
            pe.parse_data_directories(directories=[0])
            for e in pe.DIRECTORY_ENTRY_EXPORT.symbols:
                if e.name:
                    self.exports[e.name.decode()] = (e.ordinal, e.address)
        except AttributeError:
            pass

    def text(self):
        return next((s, e) for n, s, e, _r in self.sections if n == '.text')

    def function_at(self, rva):
        i = bisect.bisect_right(self.funcs, (rva, 1 << 40, 0)) - 1
        if i >= 0 and self.funcs[i][0] <= rva < self.funcs[i][1]:
            return self.funcs[i]
        return None


def unwind_key(image, func):
    start, end, unwind = func
    if unwind & 1:
        return (end - start, b'chain')
    head = image.img[unwind:unwind + 4]
    codes = head[2] if len(head) == 4 else 0
    return (end - start, bytes(image.img[unwind:unwind + 4 + 2 * codes]))


def align_functions(old, new):
    """Pairs (old func, new func) of equal size and unwind codes, plus the non-equal opcodes."""
    ko = [unwind_key(old, f) for f in old.funcs]
    kn = [unwind_key(new, f) for f in new.funcs]
    sm = difflib.SequenceMatcher(None, ko, kn, autojunk=False)
    pairs, changed = [], []
    for tag, i1, i2, j1, j2 in sm.get_opcodes():
        if tag == 'equal':
            pairs.extend((old.funcs[i1 + k], new.funcs[j1 + k]) for k in range(i2 - i1))
        else:
            changed.append((tag, old.funcs[i1:i2], new.funcs[j1:j2]))
    return pairs, changed


class Anchors:
    """old RVA -> new RVA observations from decoded fields; a conflicting observation is kept for the report."""

    def __init__(self):
        self.seen = {}
        self.conflicts = []

    def add(self, a, b, why):
        prev = self.seen.get(a)
        if prev is None:
            self.seen[a] = (b, why)
        elif prev[0] != b:
            self.conflicts.append((a, prev, (b, why)))


TABLE_REF = re.compile(r'\[\w+ \+ \w+(?:\*\d)? \+ (0x[0-9a-f]+)\]')


def table_starts(lite, lo, hi):
    """RVAs inside [lo, hi) that the code reads as [base + index*n + disp32] (MSVC jump and index tables
    addressed from the image base): the function's instructions end before the first of them."""
    out = []
    for _a, _n, _mn, op in lite:
        m = TABLE_REF.search(op)
        if m:
            v = int(m.group(1), 16)
            if lo <= v < hi:
                out.append(v)
    return out


def instruction_fields(capstone, io, raw):
    """(offset, length, kind, signed value) of the relocatable 4-byte fields of one decoded instruction."""
    out = []
    if io.disp_offset and io.disp_offset + 4 <= len(raw):
        off = io.disp_offset
        v = struct.unpack_from('<i', raw, off)[0]
        for op in io.operands:
            if op.type != capstone.x86.X86_OP_MEM or op.mem.disp != v:
                continue
            if op.mem.base == capstone.x86.X86_REG_RIP:
                out.append((off, 4, 'rip', v))
            elif v >= 0x1000 and op.mem.index != capstone.x86.X86_REG_INVALID:
                # [image base + index*n + RVA]: a table addressed from the image base. A struct or TLS offset
                # (no index, or below the first section) is never taken for an RVA.
                out.append((off, 4, 'rva', v))
            break
    if io.imm_offset and io.imm_size == 4 and io.group(capstone.CS_GRP_BRANCH_RELATIVE):
        out.append((io.imm_offset, 4, 'branch', struct.unpack_from('<i', raw, io.imm_offset)[0]))
    return out


def decode_pairs(old, new, pairs):
    """Decode every aligned function pair whose bytes differ. Returns the anchors, the decoded fields
    {base field RVA: (length, old target, new target, kind)} and the tables found inside functions."""
    import capstone
    md = capstone.Cs(capstone.CS_ARCH_X86, capstone.CS_MODE_64)
    mdd = capstone.Cs(capstone.CS_ARCH_X86, capstone.CS_MODE_64)
    mdd.detail = True
    anchors = Anchors()
    fields = {}
    tables = []
    # The stretches between two aligned functions of one delta hold leaf functions (no .pdata entry),
    # thunks and padding: decoded the same way.
    spans = [(f[0], f[1], g[0] - f[0]) for f, g in pairs]
    gaps = []
    for (a0, a1, d0), (b0, _b1, d1) in zip(spans, spans[1:]):
        if d0 == d1 and a1 < b0:
            gaps.append((a1, b0, d0))
    for ob, oe, d in spans + gaps:
        nb = ob + d
        if old.img[ob:oe] == new.img[nb:nb + (oe - ob)]:
            continue
        lite = list(md.disasm_lite(old.img[ob:oe], ob))
        starts = table_starts(lite, ob, oe)
        code_end = min(starts) if starts else oe
        if code_end < oe:
            tables.append((code_end, oe))
        for oa, osz, _omn, _op in lite:
            if oa + osz > code_end:
                break
            ob_ = old.img[oa:oa + osz]
            nb_ = new.img[oa + d:oa + d + osz]
            if ob_ == nb_:
                continue
            io = next(mdd.disasm(ob_, oa), None)
            inn = next(mdd.disasm(nb_, oa + d), None)
            if io is None or inn is None or io.size != osz or inn.size != osz or io.mnemonic != inn.mnemonic:
                continue
            fo = instruction_fields(capstone, io, ob_)
            fn = instruction_fields(capstone, inn, nb_)
            if [f[:3] for f in fo] != [f[:3] for f in fn]:
                continue
            for (off, n, kind, vo), (_o2, _n2, _k2, vn) in zip(fo, fn):
                if vo == vn:
                    continue
                if kind == 'rva':
                    to, tn = vo, vn
                else:
                    to, tn = oa + osz + vo, oa + d + osz + vn
                anchors.add(to, tn, f'{kind} {oa:x}')
                fields[oa + off] = (n, to, tn, kind)
    return anchors, fields, tables


class Map:
    """Piecewise map: segments (old_start, old_end, delta), sorted, non-overlapping."""

    def __init__(self, segs):
        self.segs = sorted(segs)
        self.starts = [s[0] for s in self.segs]

    def find(self, rva):
        i = bisect.bisect_right(self.starts, rva) - 1
        if i >= 0 and self.segs[i][0] <= rva < self.segs[i][1]:
            return self.segs[i]
        return None

    def __call__(self, rva):
        s = self.find(rva)
        return None if s is None else rva + s[2]


def runs_of(points):
    """[(first, last, delta)] runs of constant delta over sorted (old, new) points."""
    runs = []
    for a, b in points:
        d = b - a
        if not runs or runs[-1][2] != d:
            runs.append([a, a, d])
        else:
            runs[-1][1] = a
    return runs


def same_string(old, new, to, tn):
    """A pointer to read-only text that no reference names: both targets hold the same printable NUL-terminated
    string of at least 4 characters (a name table's entries, reordered between links)."""
    if not (0x1000 <= to < old.image_size and 0x1000 <= tn < new.image_size):
        return False
    a = bytes(old.img[to:to + 256])
    end = a.find(b'\0')
    if end < 4 or not all(32 <= c < 127 for c in a[:end]):
        return False
    return bytes(new.img[tn:tn + end + 1]) == a[:end + 1]


class Matcher:
    """Byte equality of base RVA x with build RVA x + d, seeing through a relocated pointer or a 32-bit RVA
    field whose value maps through `m` (a provisional map; None compares plain bytes)."""

    def __init__(self, old, new, m=None):
        self.old, self.new, self.m = old, new, m

    def field_end(self, at, d):
        old, new, m = self.old, self.new, self.m
        if m is None:
            return 0
        for back in range(8):
            f = at - back
            if f in old.reloc_set and f + d in new.reloc_set:
                vo = struct.unpack_from('<Q', old.img, f)[0] - old.base
                vn = struct.unpack_from('<Q', new.img, f + d)[0] - new.base
                mapped = m(vo)
                if mapped == vn or (mapped is None and same_string(old, new, vo, vn)):
                    return f + 8
        for back in range(4):
            f = at - back
            if f < 0 or f + d + 4 > len(new.img):
                continue
            vo = struct.unpack_from('<I', old.img, f)[0]
            vn = struct.unpack_from('<I', new.img, f + d)[0]
            if 0x1000 <= vo < old.image_size and vo != vn and m(vo) == vn:
                return f + 4
        return 0

    def forward(self, lo, hi, d):
        """Largest x <= hi such that [lo, x) matches with delta d."""
        old, new = self.old.img, self.new.img
        x = lo
        while x < hi:
            if 0 <= x + d < len(new) and old[x] == new[x + d]:
                x += 1
                continue
            e = self.field_end(x, d)
            if e and e <= hi:
                x = e
                continue
            break
        return x

    def backward(self, lo, hi, d):
        """Smallest x >= lo such that [x, hi) matches with delta d."""
        old, new = self.old.img, self.new.img
        x = hi
        while x > lo:
            if 0 <= x - 1 + d < len(new) and old[x - 1] == new[x - 1 + d]:
                x -= 1
                continue
            e = 0
            for width in (8, 4):
                f = x - width
                if f >= lo and self.field_end(f, d) == x:
                    e = f
                    break
            if e:
                x = e
                continue
            break
        return x


def place(matcher, last, nfirst, d, nd):
    """The boundary between a run whose last point is base RVA `last` (delta d) and one starting at `nfirst`
    (delta nd): (cut, lo, hi). With lo < hi either any cut in [lo, hi] agrees with the bytes (an insertion),
    or [lo, hi) matches neither delta (changed bytes)."""
    fwd = matcher.forward(last, nfirst, d)
    bwd = matcher.backward(last, nfirst, nd)
    if bwd <= fwd:
        return bwd, bwd, fwd
    return fwd, fwd, bwd


def text_segments(old, new, pairs):
    """Segments of .text from the aligned functions; a changed base function keeps the delta before it."""
    ts, te = old.text()
    points = sorted((f[0], g[0]) for f, g in pairs)
    ends = {f[0]: f[1] for f, _g in pairs}
    runs = runs_of(points)
    matcher = Matcher(old, new)
    segs, notes = [], []
    cut = ts
    for k, (_first, last, d) in enumerate(runs):
        if k + 1 < len(runs):
            nfirst, _nl, nd = runs[k + 1]
            c, lo, hi = place(matcher, ends[last], nfirst, d, nd)
            if hi > lo:
                notes.append((lo, hi, '.text'))
        else:
            c = te
        segs.append((cut, c, d, '.text'))
        cut = c
    return segs, notes


def field_explained(at, fields, m):
    for back in range(4):
        f = at - back
        e = fields.get(f)
        if e and back < e[0]:
            n, to, tn, _kind = e
            return f + n if m(to) == tn else 0
    return 0


_REDECODE = []


def same_constant(old, new, to, tn):
    """A reference into read-only data that no decoded instruction names elsewhere: the two targets hold the
    same 8 bytes outside .text (a reordered string or floating-point constant)."""
    ts, te = old.text()
    if ts <= to < te or not (0x1000 <= to < old.image_size and 0x1000 <= tn < new.image_size):
        return False
    so = next((s[0] for s in old.sections if s[1] <= to < s[3]), None)
    sn = next((s[0] for s in new.sections if s[1] <= tn < s[3]), None)
    return so is not None and so == sn and so in ('.rdata', '_RDATA') and old.img[to:to + 8] == new.img[tn:tn + 8]


def redecoded(old, new, at, d, m):
    """A differing byte the linear sweep did not reach as an instruction (code after a table, a thunk): an
    instruction that starts up to 14 bytes before it, decodes alike in both images, covers it with a rel32 or
    RIP-relative field whose two targets map onto each other, and has no other difference. Returns the end of
    that field, else 0."""
    import capstone
    if not _REDECODE:
        md = capstone.Cs(capstone.CS_ARCH_X86, capstone.CS_MODE_64)
        md.detail = True
        _REDECODE.append(md)
    md = _REDECODE[0]
    for back in range(1, 15):
        s = at - back
        ob_ = old.img[s:s + 15]
        io = next(md.disasm(ob_, s), None)
        if io is None or s + io.size <= at:
            continue
        nb_ = new.img[s + d:s + d + io.size]
        inn = next(md.disasm(nb_, s + d), None)
        if inn is None or inn.size != io.size or inn.mnemonic != io.mnemonic:
            continue
        raw_o, raw_n = bytes(ob_[:io.size]), bytes(nb_)
        fo = instruction_fields(capstone, io, raw_o)
        fn = instruction_fields(capstone, inn, raw_n)
        if [f[:3] for f in fo] != [f[:3] for f in fn]:
            continue
        mask = bytearray(io.size)
        ok = True
        end = 0
        for (off, n, kind, vo), (_o2, _n2, _k2, vn) in zip(fo, fn):
            for q in range(n):
                mask[off + q] = 1
            if vo != vn:
                to, tn = (vo, vn) if kind == 'rva' else (s + io.size + vo, s + d + io.size + vn)
                if m(to) != tn and not same_constant(old, new, to, tn):
                    ok = False
            if s + off <= at < s + off + n:
                end = s + off + n
        if ok and end and all(raw_o[q] == raw_n[q] or mask[q] for q in range(io.size)):
            return end
    return 0


def compare_image(old, new, segments, fields, skip, m):
    """Every base .text byte equals its mapped byte (by `segments`) unless explained through `m`: a decoded
    field whose two targets `m` maps onto each other, a relocated pointer or an RVA field. Returns the
    unexplained runs outside `skip` (the changed functions)."""
    skip = sorted(skip)

    def skipped(rva):
        i = bisect.bisect_right(skip, (rva, 1 << 62)) - 1
        return i >= 0 and skip[i][0] <= rva < skip[i][1]
    matcher = Matcher(old, new, m)
    runs = []
    for name, start, _end, raw_end in old.sections:
        if name != '.text':
            continue
        pos = start
        while pos < raw_end:
            seg = segments.find(pos)
            if seg is None:
                if not skipped(pos):
                    runs.append((pos, pos + 1, name, 'unmapped'))
                pos += 1
                continue
            stop = min(seg[1], raw_end)
            d = seg[2]
            a = old.img[pos:stop]
            b = new.img[pos + d:stop + d]
            if a != b:
                k, n = 0, stop - pos
                while k < n:
                    if a[k] == b[k]:
                        k += 1
                        continue
                    at = pos + k
                    e = field_explained(at, fields, m) or redecoded(old, new, at, d, m) or matcher.field_end(at, d)
                    if e:
                        k = e - pos
                        continue
                    if not skipped(at):
                        if runs and runs[-1][1] >= at - 8 and runs[-1][2] == name:
                            runs[-1] = (runs[-1][0], at + 1, name, runs[-1][3])
                        else:
                            runs.append((at, at + 1, name, 'bytes'))
                    k += 1
            pos = stop
    return runs


def vtables(im):
    """{(type name, offset, cd offset): (vtable RVA, entries)} from every complete object locator."""
    out = {}
    ts, te = im.text()
    for r in im.relocs:
        v = struct.unpack_from('<Q', im.img, r)[0] - im.base
        if not (0 < v < im.image_size - 24):
            continue
        sig, off, cd, td, _chd, me = struct.unpack_from('<IIIIII', im.img, v)
        if sig != 1 or me != v:
            continue
        name = bytes(im.img[td + 16:td + 16 + 1024].split(b'\0')[0])
        vt, n = r + 8, 0
        while vt + 8 * n in im.reloc_set:
            t = struct.unpack_from('<Q', im.img, vt + 8 * n)[0] - im.base
            if not ts <= t < te:
                break
            n += 1
        key = (name, off, cd)
        if key in out:
            raise SystemExit(f'two vtables share the RTTI key {key}')
        out[key] = (vt, n)
    return out


def match_vtables(old, new, tmap):
    """[(base start, base end, delta, type)] for every vtable (its locator slot included), each entry checked."""
    vo, vn = vtables(old), vtables(new)
    rows, problems, locators = [], [], {}
    for key, (a, n) in vo.items():
        if key not in vn:
            problems.append(f'vtable {key[0][:80]!r} missing in the build')
            continue
        b, k = vn[key]
        if k != n:
            problems.append(f'vtable {key[0][:80]!r} has {k} entries, base {n}')
            continue
        for i in range(n):
            to = struct.unpack_from('<Q', old.img, a + 8 * i)[0] - old.base
            tn = struct.unpack_from('<Q', new.img, b + 8 * i)[0] - new.base
            if tmap(to) not in (tn, None):   # None: a changed function without rows (x4_build_moved.py)
                problems.append(f'vtable {key[0][:80]!r} entry {i}: {to:x} -> {tn:x}')
                break
        rows.append((a - 8, a + 8 * n, b - a, key[0].decode('ascii', 'replace')))
        # its RTTI complete object locator (the pointer before the vtable; 6 dwords), which code and tests name too
        co = struct.unpack_from('<Q', old.img, a - 8)[0] - old.base
        cn = struct.unpack_from('<Q', new.img, b - 8)[0] - new.base
        if 0 < co < old.image_size and 0 < cn < new.image_size:
            locators.setdefault(co, (co, co + 0x18, cn - co, 'locator ' + key[0].decode('ascii', 'replace')))
    rows.extend(r for r in locators.values() if not any(s <= r[0] < e or r[0] <= s < r[1] for s, e, _d, _n in rows))
    rows.sort()
    return rows, problems


class ExactMap:
    """.text by segment; elsewhere only what is known exactly: decoded references and RTTI-matched vtables.
    (.rdata constants and vtables are reordered between links, so no run map holds there.)"""

    def __init__(self, text_segs, anchors, vt_rows):
        self.tmap = Map([s[:3] for s in text_segs])
        self.exact = {a: b for a, (b, _w) in anchors.seen.items()}
        self.vt_rows = vt_rows
        self.vt_starts = [v[0] for v in vt_rows]

    def vtable(self, rva):
        i = bisect.bisect_right(self.vt_starts, rva) - 1
        if i >= 0 and self.vt_rows[i][0] <= rva < self.vt_rows[i][1]:
            return i
        return None

    def __call__(self, rva):
        v = self.tmap(rva)
        if v is not None:
            return v
        if rva in self.exact:
            return self.exact[rva]
        i = self.vtable(rva)
        return None if i is None else rva + self.vt_rows[i][2]

    def find(self, rva):
        v = self(rva)
        return None if v is None else (rva, rva + 1, v - rva)


def derive(old_path, new_path, refine=None):
    """The address map of two builds. `refine` (x4_build_moved.py) adds rows for code a later link keeps elsewhere:
    (old, new, pairs, changed, anchors, segments) -> (segments, the changed ranges without rows, notes)."""
    old, new = Image(old_path), Image(new_path)
    pairs, changed = align_functions(old, new)
    changed_ranges = [(f[0], f[1]) for _tag, fo, _fn in changed for f in fo]
    anchors, fields, tables = decode_pairs(old, new, pairs)
    tsegs, tnotes = text_segments(old, new, pairs)
    moved_notes = []
    if refine is not None:
        tsegs, changed_ranges, moved_notes = refine(old, new, pairs, changed, anchors, tsegs)
    tmap = Map([s[:3] for s in tsegs])
    vt_rows, vt_problems = match_vtables(old, new, tmap)
    m = ExactMap(tsegs, anchors, vt_rows)
    ts, te = old.text()
    # A reference into .text must agree with the segments (the code it names moved with its function).
    disagree = [(a, b, why) for a, (b, why) in anchors.seen.items() if ts <= a < te and tmap(a) != b
                and (refine is None or tmap(a) is not None)]
    runs = compare_image(old, new, tmap, fields, changed_ranges, m)
    return dict(old=old, new=new, pairs=pairs, changed=changed, anchors=anchors, segs=tsegs, map=m,
                fields=fields, tables=tables, runs=runs, changed_ranges=changed_ranges,
                ambiguous=tnotes, disagree=disagree, vt_rows=vt_rows, vt_problems=vt_problems, moved_notes=moved_notes)


def describe(r, rva, width=48):
    """One line of context for a base RVA: its section, its function and, in code, the instruction."""
    old = r['old']
    f = old.function_at(rva)
    where = f'fn {f[0]:x}+{rva - f[0]:x}' if f else ''
    text = ''
    if f:
        try:
            import capstone
            md = capstone.Cs(capstone.CS_ARCH_X86, capstone.CS_MODE_64)
            for a, n, mn, op in md.disasm_lite(old.img[f[0]:f[1]], f[0]):
                if a <= rva < a + n:
                    text = f'{mn} {op}'[:width]
                    break
                if a > rva:
                    break
        except ImportError:
            pass
    return f'{where} {text}'.strip()


def report(r, out):
    old, new = r['old'], r['new']
    p = lambda *a: print(*a, file=out)
    p(f'base  {old.path}  size {old.size}  sha256 {old.sha256}  timestamp 0x{old.timestamp:08x}')
    p(f'build {new.path}  size {new.size}  sha256 {new.sha256}  timestamp 0x{new.timestamp:08x}')
    p(f'functions {len(old.funcs)} -> {len(new.funcs)}; aligned {len(r["pairs"])}; reference anchors '
      f'{len(r["anchors"].seen)}; conflicting anchors {len(r["anchors"].conflicts)}')
    for tag, fo, fn in r['changed']:
        p(f'  {tag}: base ' + ', '.join(f'{a:x}..{b:x}' for a, b, _u in fo) +
          ' | build ' + ', '.join(f'{a:x}..{b:x}' for a, b, _u in fn))
    for c in r['anchors'].conflicts[:20]:
        p(f'  conflict {c[0]:x}: {c[1]} vs {c[2]}')
    p(f'anchors disagreeing with the map: {len(r["disagree"])}')
    for a, b, why in sorted(r['disagree'])[:40]:
        got = r['map'](a)
        p(f'  {a:08x} -> {b:08x} ({why}); map gives {got if got is None else hex(got)}')
    p(f'vtables matched by RTTI: {len(r["vt_rows"])}; problems {len(r["vt_problems"])}')
    for x in r['vt_problems'][:20]:
        p(f'  {x}')
    p(f'ambiguous or changed boundary intervals: {len(r["ambiguous"])}')
    for a, b, name in r['ambiguous'][:80]:
        p(f'  {a:08x}..{b:08x} {name}')
    p(f'segments: {len(r["segs"])} (base start, base end, delta, section)')
    for s, e, d, name in r['segs']:
        p(f'  {s:08x} {e:08x} {d:+#x} {name}')
    p(f'unexplained .text byte runs outside changed functions: {len(r["runs"])}')
    for a, b, name, why in r['runs'][:300]:
        p(f'  {a:08x}..{b:08x} {name} {why} {describe(r, a) if name == ".text" else ""}')
    oe, ne = old.exports, new.exports
    p('exports added: ' + ', '.join(f'{k} ({ne[k][1]:x})' for k in ne if k not in oe))
    p('exports removed: ' + ', '.join(k for k in oe if k not in ne))


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument('--base', required=True, type=Path)
    ap.add_argument('--build', required=True, type=Path)
    ap.add_argument('--report', type=Path)
    ap.add_argument('--json', type=Path, help='segments, identities and changed ranges as JSON')
    a = ap.parse_args()
    r = derive(a.base, a.build)
    out = a.report.open('w', encoding='utf-8') if a.report else sys.stdout
    report(r, out)
    if a.json:
        a.json.write_text(json.dumps({
            'base': {'size': r['old'].size, 'sha256': r['old'].sha256, 'timestamp': r['old'].timestamp,
                     'image_size': r['old'].image_size},
            'build': {'size': r['new'].size, 'sha256': r['new'].sha256, 'timestamp': r['new'].timestamp,
                      'image_size': r['new'].image_size},
            'segments': [list(s) for s in r['segs']],
            'changed': [list(c) for c in sorted(r['changed_ranges'])],
            'unexplained': [list(x) for x in r['runs']],
        }, indent=1))
    return 1 if r['runs'] or r['anchors'].conflicts or r['disagree'] or r['vt_problems'] else 0


if __name__ == '__main__':
    sys.exit(main())
