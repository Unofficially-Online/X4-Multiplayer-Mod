"""The code a second build keeps elsewhere: what x4_build_map.py's aligned functions leave open.

The aligned map holds where a later link of the same program only shifted its functions. GOG's X4.exe of one version is
the same program without the Steam part: the linker put code that Steam's part had held first into other places, and
the functions that spoke to Steam were compiled anew. For such a build (tools/dev/x4_build_table.py --hand FILE) this
module gives the text segments two more kinds of rows:

  moved functions   a function (or a leaf without .pdata) that a decoded reference or a vtable entry names in both
                    builds and whose instructions are the same, every reference in it mapped: found by content, no hand
  paired functions  a changed function a person has read in both builds (`pair` lines of the hand file): one row for
                    each instruction that is the same in both, so a place inside it maps where its instruction went

Every other changed function has no rows: a place of the sources inside it is unmapped, and the tool fails.

The hand file holds addresses and our own words, one decision a line, nothing of X4's text:

  pair BASE BUILD WORDS       a changed function, read in both builds
  near BASE BUILD WORDS       a changed function without a place of the sources, lined up like a pair: the gate makes keys
                              of return addresses (x4_rva900), and one inside it has to be the same number on every build
  same BASE BUILD WORDS       a function in one piece whose differing instructions (constants no reference explains) a
                              person has read: a place of the sources in such a function needs the line
  pin BASE LENGTH WORDS       a pin over changed bytes: the build's own hash of the mapped range, read by hand
  window BASE LENGTH WORDS    an exact reciprocal window over changed bytes, likewise
  place BASE BUILD WORDS      one address the map cannot give
  number VALUE WORDS          a number of the sources that is no place of X4 (a test's stand-in, a size)
  gone CLASS WORDS            the vtables of a class (a prefix of its RTTI name) that the build has not
"""
import bisect
import difflib
import re
import struct

import x4_build_map as M


class Hand:
    KINDS = {'pair': 2, 'near': 2, 'same': 2, 'pin': 2, 'window': 2, 'place': 2, 'number': 1, 'gone': 1}

    def __init__(self, path=None):
        self.path = path
        self.pairs, self.near, self.same, self.pins, self.windows, self.places = {}, {}, {}, {}, {}, {}
        self.numbers, self.gone = {}, {}
        self.used = set()
        self.lines = {}
        if path is None:
            return
        into = {'pair': self.pairs, 'near': self.near, 'same': self.same, 'pin': self.pins, 'window': self.windows,
                'place': self.places}
        for k, line in enumerate(path.read_text(encoding='utf-8').splitlines(), 1):
            text = line.split('#')[0].strip()
            if not text:
                continue
            kind, *rest = text.split(None, 1)
            if kind not in self.KINDS or not rest:
                raise SystemExit(f'{path}:{k}: not a decision: {line}')
            parts = rest[0].split(None, self.KINDS[kind])
            if len(parts) <= self.KINDS[kind]:
                raise SystemExit(f'{path}:{k}: a decision needs its reason in words')
            if kind == 'gone':
                self.gone[parts[0]] = parts[1]
                self.lines['gone', parts[0]] = k
                continue
            a = int(parts[0], 16)
            if kind == 'number':
                self.numbers[a] = parts[1]
            elif kind in ('pin', 'window'):
                into[kind][a, int(parts[1])] = parts[2]
                a = a, int(parts[1])
            else:
                into[kind][a] = (int(parts[1], 16), parts[2])
            self.lines[kind, a] = k

    def use(self, kind, key):
        self.used.add((kind, key))

    def unused(self):
        def text(key):
            return key if isinstance(key, str) else f'{key[0]:x} {key[1]}' if isinstance(key, tuple) else f'{key:x}'
        return [f'hand line {k}: {kind} {text(key)} decides nothing (any more)'
                for (kind, key), k in sorted(self.lines.items(), key=lambda kv: kv[1]) if (kind, key) not in self.used]


class Decoder:
    def __init__(self):
        import capstone
        self.cs = capstone
        self.md = capstone.Cs(capstone.CS_ARCH_X86, capstone.CS_MODE_64)
        self.md.detail = True

    def at(self, image, rva, end=None):
        stop = rva + 15 if end is None else min(end, rva + 15)
        return next(self.md.disasm(image.img[rva:stop], rva), None)

    def fields(self, insn):
        return M.instruction_fields(self.cs, insn, bytes(insn.bytes))

    def leaf_end(self, image, rva, cap=0x400):
        """The end of a function without .pdata: past its first ret, jmp or trap that no branch before it jumps over."""
        reach, at = rva, rva
        while at < rva + cap:
            i = self.at(image, at)
            if i is None:
                return None
            at += i.size
            if i.group(self.cs.CS_GRP_JUMP) and i.operands and i.operands[0].type == self.cs.x86.X86_OP_IMM:
                target = i.operands[0].imm
                if rva <= target < rva + cap:
                    reach = max(reach, target)
            if at > reach and (i.group(self.cs.CS_GRP_RET) or i.mnemonic in ('jmp', 'int3', 'ud2')):
                return at
        return None


def overlay(segs, rows):
    """`segs` with `rows` laid over them, both [(start, end, delta, name)]."""
    out = []
    rows = sorted(rows)
    starts = [r[0] for r in rows]
    for s, e, d, name in segs:
        at = s
        k = max(0, bisect.bisect_right(starts, s) - 1)
        while k < len(rows) and rows[k][0] < e:
            if rows[k][1] > at:
                if rows[k][0] > at:
                    out.append((at, rows[k][0], d, name))
                at = rows[k][1]
            k += 1
        if at < e:
            out.append((at, e, d, name))
    return sorted(out + rows)


def without(segs, holes):
    return [s for s in overlay(segs, [(a, b, None, 'hole') for a, b in holes]) if s[2] is not None]


def union(ranges):
    out = []
    for a, b in sorted(ranges):
        if out and a <= out[-1][1]:
            out[-1][1] = max(out[-1][1], b)
        else:
            out.append([a, b])
    return [tuple(r) for r in out]


class Mover:
    def __init__(self, old, new, pairs, changed, anchors, segs, hand):
        self.old, self.new, self.anchors, self.hand = old, new, anchors, hand
        self.pairs = {f[0]: g[0] for f, g in pairs}
        self.old_changed = union((f[0], f[1]) for _t, fo, _fn in changed for f in fo)
        self.new_changed = union((f[0], f[1]) for _t, _fo, fn in changed for f in fn)
        self.ts, self.te = old.text()
        self.segs = segs
        self.tmap = M.Map([s[:3] for s in segs])
        self.dec = Decoder()
        self.moved = {}      # base start -> (base end, build start)
        self._sorted = []
        self.failed = {}     # (base start, build start) -> why
        self.notes = []

    def in_old_changed(self, rva):
        k = bisect.bisect_right(self.old_changed, (rva, 1 << 62)) - 1
        return k >= 0 and self.old_changed[k][0] <= rva < self.old_changed[k][1]

    def resolve(self, rva):
        """The build's address of a base one, or None while it is open."""
        if self.ts <= rva < self.te:
            k = bisect.bisect_right(self._keys(), rva) - 1
            if k >= 0:
                start = self._sorted[k]
                end, to = self.moved[start]
                if start <= rva < end:
                    return rva - start + to
            return None if self.in_old_changed(rva) else self.tmap(rva)
        hit = self.anchors.seen.get(rva)
        return None if hit is None else hit[0]

    def _keys(self):
        if len(self._sorted) != len(self.moved):
            self._sorted = sorted(self.moved)
        return self._sorted

    def same_place(self, to, tn):
        """Two targets of one field may be the same thing: mapped onto each other, open in both, or equal constants."""
        known = self.resolve(to)
        if known == tn:
            return 'known'
        if self.ts <= to < self.te:
            inside = self.old.function_at(to)
            if known is None or inside is None or inside[0] not in self.pairs:
                return 'open'
            return None
        if M.same_constant(self.old, self.new, to, tn) or M.same_string(self.old, self.new, to, tn):
            return 'known'
        return 'open' if known is None else None

    def compare(self, a, end, b):
        """The references [(base target, build target)] of base [a, end) and the build's code at b when both are the
        same code, else a text that says where they part."""
        old, new = self.old, self.new
        refs, at, d = [], a, b - a
        while at < end:
            io = self.dec.at(old, at, end)
            if io is None:
                break
            inn = self.dec.at(new, at + d)
            if inn is None or inn.size != io.size or inn.mnemonic != io.mnemonic:
                return f'{at:x}: another instruction'
            fo, fn = self.dec.fields(io), self.dec.fields(inn)
            if [f[:3] for f in fo] != [f[:3] for f in fn]:
                return f'{at:x}: other operands'
            mask = bytearray(io.size)
            for (off, n, kind, vo), (_o, _n, _k, vn) in zip(fo, fn):
                for q in range(n):
                    mask[off + q] = 1
                to, tn = (vo, vn) if kind == 'rva' else (at + io.size + vo, at + d + io.size + vn)
                if a <= to < end:
                    if tn != to + d:
                        return f'{at:x}: another branch'
                    continue
                if kind == 'rva' and to == tn:
                    continue
                if self.same_place(to, tn) is None:
                    return f'{at:x}: {to:x} is not {tn:x}'
                refs.append((to, tn))
            if any(x != y and not m for x, y, m in zip(io.bytes, inn.bytes, mask)):
                return f'{at:x}: other bytes'
            at += io.size
        while at < end:   # a table behind the code: the same bytes, or addresses inside the function
            if old.img[at] == new.img[at + d]:
                at += 1
                continue
            field = a + (at - a) // 4 * 4
            vo, vn = struct.unpack_from('<I', old.img, field)[0], struct.unpack_from('<I', new.img, field + d)[0]
            if not (a <= vo < end and vn == vo + d):
                return f'{at:x}: another table'
            at = field + 4
        return refs

    def extent(self, image, rva):
        f = image.function_at(rva)
        if f:
            return f[1] if f[0] == rva else None
        return self.dec.leaf_end(image, rva)

    def take(self, to, tn):
        """Try the base function at `to` as the build's at `tn`; its own references follow."""
        work = [(to, tn)]
        while work:
            to, tn = work.pop()
            if not (self.ts <= to < self.te) or to in self.moved or (to, tn) in self.failed or self.resolve(to) == tn:
                continue
            inside = self.old.function_at(to)
            if inside and (inside[0] != to or to in self.pairs):
                continue
            end = self.extent(self.old, to)
            stop = self.extent(self.new, tn)
            if end is None or stop is None or end - to != stop - tn:
                self.failed[to, tn] = 'another size'
                continue
            got = self.compare(to, end, tn)
            if isinstance(got, str):
                self.failed[to, tn] = got
                continue
            self.moved[to] = (end, tn)
            for x, y in got:
                if self.ts <= x < self.te:
                    work.append((x, y))
                elif x not in self.anchors.seen:
                    self.anchors.add(x, y, f'moved {to:x}')

    def seeds(self):
        for a, (b, _why) in sorted(self.anchors.seen.items()):
            if self.ts <= a < self.te:
                yield a, b
        for a, prev, (b, _w) in self.anchors.conflicts:
            if self.ts <= a < self.te:
                yield a, b
        vo, vn = M.vtables(self.old), M.vtables(self.new)
        for key, (a, n) in vo.items():
            if key in vn and vn[key][1] == n:
                b = vn[key][0]
                for i in range(n):
                    yield (struct.unpack_from('<Q', self.old.img, a + 8 * i)[0] - self.old.base,
                           struct.unpack_from('<Q', self.new.img, b + 8 * i)[0] - self.new.base)

    # ------------------------------------------------------------ changed functions read by hand

    def listing(self, image, start, end, resolve):
        out, at = [], start
        while at < end:
            i = self.dec.at(image, at, end)
            if i is None:
                break
            fields = self.dec.fields(i)
            raw = bytearray(i.bytes)
            keys, refs = [], []
            for off, n, kind, v in fields:
                target = v if kind == 'rva' else at + i.size + v
                raw[off:off + n] = bytes(n)
                if start <= target < end:
                    keys.append('inside')
                    continue
                refs.append(target)
                known = target if resolve is None else resolve(target)
                keys.append('?' if known is None else hex(known))
            text = i.mnemonic
            if i.group(self.dec.cs.CS_GRP_JUMP) and i.operands and i.operands[0].type == self.dec.cs.x86.X86_OP_IMM:
                # a short and a near form of one branch are the same instruction
                target = i.operands[0].imm
                if start <= target < end:
                    text, keys = text + ' inside', []
                elif not fields:
                    text += f' {target:x}'
            else:
                text += ' ' + bytes(raw).hex()
            out.append((at, i.size, text, tuple(keys), refs))
            at += i.size
        return out

    def pair_rows(self, start, to):
        """Rows for the equal instructions of the changed base function at `start` and the build's at `to`."""
        f, g = self.old.function_at(start), self.new.function_at(to)
        if not f or not g or f[0] != start or g[0] != to:
            raise SystemExit(f'pair {start:x} {to:x}: no function starts there')
        a = self.listing(self.old, f[0], f[1], self.resolve)
        b = self.listing(self.new, g[0], g[1], None)
        # Code that repeats itself aligns in more than one way: a `place` in the function is a fixed point of it.
        fixed = sorted((p, q) for p, (q, _why) in self.hand.places.items() if f[0] <= p < f[1])
        if [q for _p, q in fixed] != sorted({q for _p, q in fixed if g[0] <= q < g[1]}):
            raise SystemExit(f'pair {start:x} {to:x}: its places are not in one order')
        rows, same = [], 0

        def row(x, y):
            nonlocal same
            same += 1
            n = x[1] if x[1] == y[1] else 1
            rows.append((x[0], x[0] + n, y[0] - x[0], '.text'))
            for p, q in zip(x[4], y[4]):
                if not self.ts <= p < self.te and p not in self.anchors.seen:
                    self.anchors.add(p, q, f'pair {x[0]:x}')
        for (p0, q0), (p1, q1) in zip([(f[0] - 1, g[0] - 1), *fixed], [*fixed, (f[1], g[1])]):
            left, right = [x for x in a if p0 < x[0] < p1], [y for y in b if q0 < y[0] < q1]
            sm = difflib.SequenceMatcher(None, [(x[2], x[3]) for x in left], [(y[2], y[3]) for y in right], autojunk=False)
            for tag, i1, i2, j1, j2 in sm.get_opcodes():
                if tag == 'equal':
                    for k in range(i2 - i1):
                        row(left[i1 + k], right[j1 + k])
                elif tag == 'replace' and i2 - i1 == j2 - j1:
                    # one for one: the same instruction with a constant that no other place names
                    for k in range(i2 - i1):
                        x, y = left[i1 + k], right[j1 + k]
                        if x[1] == y[1] and x[2] == y[2] and len(x[4]) == len(y[4]) and x[4] and \
                                all(self.same_place(p, q) for p, q in zip(x[4], y[4])):
                            row(x, y)
        merged = []
        for s, e, d, name in rows:
            if merged and merged[-1][1] == s and merged[-1][2] == d:
                merged[-1] = (merged[-1][0], e, d, name)
            else:
                merged.append((s, e, d, name))
        self.notes.append(f'pair {f[0]:x}..{f[1]:x} -> {g[0]:x}..{g[1]:x}: {same} of {len(a)} instructions the same '
                          f'(the build has {len(b)}), {len(merged)} rows')
        return merged

    def one_each(self, segs):
        """(the segments without the base ranges that fall on build bytes another range has the better claim to, those
        ranges). Between two functions the aligned map also carries padding and code without .pdata that was moved."""
        old, new, lost = self.old.img, self.new.img, []

        def like(at, to, n):
            return sum(x == y for x, y in zip(old[at:at + n], new[to:to + n]))
        last = None
        for lo, hi, s in sorted((s + d, e + d, s) for s, e, d, name in segs if name == '.text'):
            if last and lo < last[1]:
                n = min(hi, last[1]) - lo
                p = last[2] + lo - last[0]
                mine, other = like(s, lo, n), like(p, lo, n)
                lost += [(s, s + n)] if mine <= other else []
                lost += [(p, p + n)] if other <= mine else []
            if last is None or hi > last[1]:
                last = (lo, hi, s)
        return without(segs, union(lost)), union(lost)

    def run(self):
        """(segments, the changed ranges that stay without rows)."""
        before = -1
        while len(self.moved) != before:   # a function that waited for another one's place
            before = len(self.moved)
            self.failed = {}
            for to, tn in self.seeds():
                self.take(to, tn)
        rows = [(a, end, to - a, '.text') for a, (end, to) in self.moved.items()]
        for a, (b, _why) in sorted(self.hand.places.items()):
            if self.ts <= a < self.te:
                self.hand.use('place', a)
                sizes = [i.size for i in (self.dec.at(self.old, a), self.dec.at(self.new, b)) if i is not None]
                rows.append((a, a + (min(sizes) if len(sizes) == 2 else 1), b - a, '.text'))
        paired = []
        for kind, lines in (('pair', self.hand.pairs), ('near', self.hand.near)):
            for a, (b, _why) in sorted(lines.items()):
                self.hand.use(kind, a)
                paired += self.pair_rows(a, b)
        rows += paired
        # The base ranges whose image the aligned map would put over these rows are not what it says.
        taken = union((s + d, e + d) for s, e, d, _n in rows)
        holes = list(self.old_changed)
        for s, e, d, _n in self.segs:
            for x, y in taken:
                lo, hi = max(s + d, x), min(e + d, y)
                if lo < hi:
                    holes.append((lo - d, hi - d))
        for x, y in union(holes):
            f = self.old.function_at(x)
            if f and f[0] in self.pairs and not self.in_old_changed(x) and f[0] not in self.moved:
                self.notes.append(f'the aligned function {f[0]:x} gives up {x:x}..{y:x}')
        there = sorted((s + d, e + d, s) for s, e, d, _n in rows)
        for (s0, e0, x), (s1, _e1, y) in zip(there, there[1:]):
            if s1 < e0:
                raise SystemExit(f'{x:x} and {y:x} are both put at {s1:x}: give one of them a `place`')
        segs = overlay(without(self.segs, union(holes)), rows)
        for (s0, e0, _d0, _a), (s1, _e1, _d1, _b) in zip(segs, segs[1:]):
            if s1 < e0:
                raise SystemExit(f'two rows hold {s1:x}: a `place` inside a mapped instruction?')
        segs, given_up = self.one_each(segs)
        covered = union([(s[0], s[1]) for s in rows])
        left = given_up
        for a, b in self.old_changed:
            at = a
            for s, e in covered:
                if e <= at or s >= b:
                    continue
                if s > at:
                    left.append((at, s))
                at = max(at, e)
            if at < b:
                left.append((at, b))
        self.notes.append(f'moved functions: {len(self.moved)} ({sum(e - a for a, (e, _t) in self.moved.items())} bytes)')
        return segs, left, self.notes
