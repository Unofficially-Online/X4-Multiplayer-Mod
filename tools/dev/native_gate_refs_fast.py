"""The fast form of native_gate_player_refs.scan (X4MP_SCAN_FAST): the same answers from far fewer lines.

The scan read every line of a save's pools and nearly every one of its MD in Python (a busy save: two million lines, 9 s)
to find what reaches the few objects of the players. Here the save's text is read in blocks, its pools and its MD are kept
as text (a tenth of the save), and the scan's own line loop (refs.read_lines) is given only:
  - outside them, the lines it looks at; of the AI scripts only those that name one of the objects;
  - the string pool, the lists / tables / groups an object is reached from (found from the objects back to their holders)
    and the owner table's two lists;
  - the MD outside its scripts, and the scripts that hold an object or one of those lists.
The cues of the other scripts are read when somebody asks for one (Cues): a Scan of this module answers
mission_owners, judge, plan and the rest as the line scan's does, but its tables hold only what was read.

Other: the save is not in X4's line shape (one tag per line, no indent); scan() then reads it line by line."""
import bisect
import contextlib
import gzip
import re

BLOCK = 4 << 20
EDGE = re.compile(rb'type="(list|table|group)" value="(\d+)"')
REF_ID = re.compile(rb'\n<ref id="(\d+)"')
SCRIPTS = re.compile(rb'\n<(script |/script>)')
SECTION = re.compile(rb'\n[ \t]*<(refs type="|md>)')
# what a script outside the MD may hold that the line loop reads whatever script it is in
OTHERS = rb'\n[ \t]*<(?:refs type="|md>|operation |component\b|entity id="\[0x|script |mission |offer )'


class Other(Exception):
    pass


def texts(save):
    """The save's text in blocks, inflated ahead on a thread where the launcher's reader is at hand."""
    try:
        from lockstep.launcher.onecopy import Inflated
    except ImportError:
        Inflated = None
    if not str(save).endswith('.gz') or Inflated is None:
        with (gzip.open if str(save).endswith('.gz') else open)(save, 'rb') as source:
            while data := source.read(BLOCK):
                yield data
        return
    with Inflated(save) as source:
        while data := source.read():
            yield data


def lines_of(text, n, skip):
    """(line number, line with its end) as refs.numbered_lines gives them, of a text led by the line end before its first
    line; n: the number of lines before it."""
    pos, last = 0, len(text) - 1
    while pos < last:
        starts = skip()
        if starts is not None:
            m = starts.search(text, pos)
            if m is None:
                return
            n += text.count(b'\n', pos, m.start())
            pos = m.start()
        end = text.find(b'\n', pos + 1)
        end = len(text) if end < 0 else end + 1
        n += 1
        yield n, text[pos + 1:end]
        pos = end - 1


class Reader:
    """The save outside its pools and its MD, line by line for the loop; those are kept: pools [(type, text, lines before)],
    md (text, lines before) or None. Every text is led by the line end before its first line."""

    def __init__(self, save, objects, refs):
        self.blocks, self.refs = texts(save), refs
        self.pools, self.md = [], None
        self.buf, self.pos, self.n, self.eof = b'\n', 0, 0, False   # pos: the line end before the next line; n: lines before it
        self.wanted = re.compile(b'|'.join([rb'\[0x0*(?:' + b'|'.join(b'%x' % o for o in objects) + rb')\]'] * bool(objects) + [OTHERS]))

    def more(self):
        """More text behind the buffer; False at the end."""
        if self.eof:
            return False
        data = next(self.blocks, None)
        if data is None:
            self.eof = True
            return False
        if b'\r' in data:
            raise Other('CRLF line ends')
        self.buf, self.pos = self.buf[self.pos:] + data, 0
        return True

    def whole(self):
        """The end of the buffer's whole lines (its last line end; at the save's end the buffer's end)."""
        return len(self.buf) if self.eof else self.buf.rfind(b'\n')

    def hold(self, closing):
        """The text from here through the line `closing` ends, taken out of the buffer; (text, the lines before it)."""
        parts, seen = [], 0
        while True:
            end = self.buf.find(closing, self.pos)
            if end >= 0:
                end += len(closing)
                if end < len(self.buf) or self.eof:
                    break
            elif self.eof:
                raise Other(f'{closing[1:].decode()} is missing')
            keep = max(self.pos, len(self.buf) - len(closing))   # the rest may hold the closing line's start
            parts.append(self.buf[self.pos:keep])
            self.pos = keep
            self.more()
        parts.append(self.buf[self.pos:end])
        self.pos = end
        text, before = b''.join(parts), self.n
        self.n += text.count(b'\n')
        return text + b'\n', before   # (its closing line's end; the buffer keeps that byte as the next line's lead)

    def lines(self, skip):
        refs = self.refs
        while True:
            end = self.whole()
            if self.pos >= end - (1 if self.eof else 0):
                if not self.more():
                    return
                continue
            starts = skip()
            m = starts.search(self.buf, self.pos, end) if starts is not None else None
            if m is None and starts is not None:   # nothing up to the last whole line: its end leads the next
                last = end if not self.eof else len(self.buf)
                self.n += self.buf.count(b'\n', self.pos, last)
                self.pos = last
                if self.eof:
                    return
                continue
            if m is not None:
                self.n += self.buf.count(b'\n', self.pos, m.start())
                self.pos = m.start()
            section = SECTION.match(self.buf, self.pos)
            kind = refs.REFS.match(self.buf[self.pos + 1:self.pos + 99]) if section else None
            if section and (kind or section.group(1) == b'md>'):   # (a pool of one line, '<refs type="x"/>', is none)
                if self.buf[self.pos + 1:self.pos + 2] != b'<':
                    raise Other('an indented save')
                if section.group(1) == b'md>':
                    if self.md is not None:
                        raise Other('two md sections')
                    self.md = self.hold(b'\n</md>')
                else:
                    self.pools.append((kind.group(1), *self.hold(b'\n</refs>')))
                continue
            at = self.buf.find(b'\n', self.pos + 1)
            if at < 0 and not self.eof:
                self.more()
                continue
            line = self.buf[self.pos + 1:at + 1 if at >= 0 else len(self.buf)]
            if line.startswith(b'<script ') and starts is refs.IDLE_SPANS:
                head = refs.SCRIPT_LINE.match(line)
                if head and not head.group(2):
                    close = self.buf.find(b'\n</script>', at)
                    while close < 0 and len(self.buf) - self.pos < 4 * BLOCK and self.more():
                        at = self.buf.find(b'\n', self.pos + 1)
                        close = self.buf.find(b'\n</script>', at)
                    if close >= 0 and not self.wanted.search(self.buf, at, close):
                        self.n += self.buf.count(b'\n', self.pos, close + 1)   # nothing in it for the loop: passed
                        self.pos = close + 10
                        continue
            self.n += 1
            self.pos = at if at >= 0 else len(self.buf)
            yield self.n, line


class Cues(dict):
    """A table by cue of a Scan: asked for a cue whose script was not read, it has the script read first."""

    def __init__(self, load):
        super().__init__()
        self.load = load

    def get(self, key, default=None):
        self.load(key)
        return super().get(key, default)


class Md:
    """The MD's text: its scripts' places, and the reading of one."""

    def __init__(self, scan, held, objects, refs):
        self.scan, self.objects, self.refs = scan, objects, refs
        self.text, self.before = held if held else (b'\n', 0)
        self.scripts, self.ends, self.read = [], [], set()   # scripts: the line end before each one's first line
        start = None
        for m in SCRIPTS.finditer(self.text):
            if m.group(1) == b'script ':
                if start is not None:
                    raise Other('a script in a script')
                end = self.text.find(b'\n', m.start() + 1)
                start = None if self.text[m.start():end].endswith(b'/>') else m.start()
                if start is not None:
                    self.scripts.append(start)
            elif start is not None:
                self.ends.append(m.start() + 10)   # past its </script>: the line end after it
                start = None
        if start is not None:
            raise Other('a script does not end')
        self.counted = [0, 0]   # a place and the line ends before it

    def lines_before(self, at):
        place, count = self.counted
        count = count + self.text.count(b'\n', place, at) if at >= place else self.text.count(b'\n', 0, at)
        self.counted = [at, count]
        return self.before + count

    def script_at(self, pos):
        i = bisect.bisect_right(self.scripts, pos) - 1
        return i if i >= 0 and pos < self.ends[i] else None

    def take(self, i, into, children, hits):
        """Script i through the line loop."""
        self.read.add(i)
        start, end = self.scripts[i], self.ends[i]
        before = self.lines_before(start)
        text = self.text[start:end + 1]
        self.refs.read_lines(into, self.objects, lambda skip: lines_of(text, before, skip), hits, children, in_md=True)

    def outside(self, skip):
        """The MD's lines that are in no script."""
        at = 0
        for start, end in [*zip(self.scripts, self.ends), (len(self.text) - 1, None)]:
            yield from lines_of(self.text[at:start + 1], self.lines_before(at), skip)
            at = end

    def load(self, key):
        """Have the script of this cue (or library) read."""
        if key is None or dict.__contains__(self.scan.names, key) or key in self.missing:
            return
        self.missing.add(key)
        if not str(key).isdigit():
            return
        for tag in (b'\n<cue id="', b'\n<library id="'):
            pos = self.text.find(tag + str(key).encode() + b'"')
            i = self.script_at(pos) if pos >= 0 else None
            if i is not None and i not in self.read:
                self.take(i, self.aside, {}, {})
                return
    missing = aside = None


def scan(save, objects, refs):
    """refs.scan's answers (refs: the module native_gate_player_refs), or Other."""
    s = refs.Scan()
    s.objects = dict(objects)
    reader = Reader(save, objects, refs)
    with contextlib.closing(reader.blocks):
        refs.read_lines(s, objects, reader.lines, {}, {})
    pools = reader.pools
    tokens = re.compile(rb'\[0x0*(?:' + b'|'.join(b'%x' % o for o in objects) + rb')\]') if objects else None

    def holder(i, pos):
        """(type, ID) of the pool entry this place is in, its place."""
        kind, text, _ = pools[i]
        at = text.rfind(b'\n<ref id="', 0, pos)
        m = REF_ID.match(text, at) if at >= 0 else None
        return None if m is None else ((kind, m.group(1)), (i, at))
    holders, edges, todo = {}, {}, []   # the entries an object is reached from; where each entry is held
    for i, (kind, text, _) in enumerate(pools):
        s.max_ref = max([s.max_ref, *map(int, REF_ID.findall(text))])
        if kind.decode() in refs.POOLED:
            for m in EDGE.finditer(text):
                edges.setdefault(m.groups(), []).append((i, m.start()))
            todo += [holder(i, m.start()) for m in tokens.finditer(text)] if tokens else []
    while todo:
        found = todo.pop()
        if found is None or found[0] in holders:
            continue
        holders[found[0]] = found[1]
        todo += [holder(*place) for place in edges.get(found[0], ())]
    del edges

    md = Md(s, reader.md, objects, refs)
    md.missing, md.aside = set(), refs.Scan()   # aside: the loop's other findings of a script read for its cues alone
    for name in refs.CUE_TABLES:
        table = Cues(md.load)
        setattr(s, name, table)
        setattr(md.aside, name, table)
    hits, children = {}, {}
    if reader.md is not None:
        refs.read_lines(s, objects, md.outside, hits, children)
        wanted = {md.script_at(m.start()) for m in tokens.finditer(md.text)} if tokens else set()
        if holders:
            wanted |= {md.script_at(m.start()) for m in EDGE.finditer(md.text) if m.groups() in holders}
        for i in sorted(wanted - {None}):
            md.take(i, s, children, hits)

    for name in ('$X4LAN_Owners', '$X4LAN_OwnerSlots'):   # the owner table's lists
        ident = (s.md_vars.get(name) or (None, None))[1]
        for i, (kind, text, _) in enumerate(pools):
            at = text.find(b'\n<ref id="' + ident.encode() + b'"') if ident and kind == b'list' else -1
            if at >= 0:
                holders[(kind, ident.encode())] = (i, at)

    def pooled(skip):
        for i, (kind, text, before) in enumerate(pools):
            if kind == b'string':
                yield from lines_of(text, before, skip)
                continue
            spans = [(0, text.find(b'\n', 1))]
            for _, at in sorted(place for place in holders.values() if place[0] == i):
                end = text.find(b'\n', at + 1)
                if not text[at:end].endswith(b'/>'):
                    end = text.find(b'\n</ref>', end) + 7
                    if end < 7:
                        raise Other('a pool entry does not end')
                spans.append((at, end))
            spans.append((len(text) - len(b'\n</refs>\n'), len(text) - 1))
            n, counted = before, 0
            for start, end in spans:
                n += text.count(b'\n', counted, start)
                counted = start
                yield from lines_of(text[start:end + 1], n, skip)
    refs.read_lines(s, objects, pooled, hits, children)
    refs.reach(s, hits, children)
    return s
