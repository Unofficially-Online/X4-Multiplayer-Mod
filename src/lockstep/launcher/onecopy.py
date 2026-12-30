"""The one-player copy's fast form (milestone.one_player, X4MP_COPY_NATIVE): two streaming passes over the save.

The copy changes only a few places of a save (the players' ships, their movements, two MD scripts, the edited lines), but
its line loop needed a Python step per component line to know where it was (a busy save: a million components). Here the
first pass (Plan) finds those places at C speed and what encloses each; the second (Source) gives the line loop only the
lines of those places, each with the stack it would have had there, and every other line as blocks written as they are.
The line loop itself is one_player's own, so a place is written as before. The gunzip and the deflate run on threads of
their own (zlib frees the GIL); no more than some blocks of the text are in memory.

PlanError: the save is not in the shape this relies on (X4's: one tag per line, the class first on a component); the
caller copies as before."""
import queue
import re
import threading
import zlib

from . import areaevent

BLOCK = 4 << 20    # of the text
READ = 256 << 10   # of the gzip file
AHEAD = 3          # blocks waiting between two threads
GATHER = 1 << 20   # small writes gathered for the writer's thread

TOKENS = re.compile(rb'\n[ \t]*(</component>|<component\b[^\n]*(?<!/)>)')
OPEN = b'<component class="'
SHIP = b'<component class="ship_'
PLAYER = b'class="player"'
UNIVERSE_END = b'\n</universe>'
# a ship is in none of these: an open one ends the search for the ship a player is in
PLACES = {'station', 'zone', 'sector', 'cluster', 'galaxy'}
POOLS = b'\n<refs type="'   # the first pool: every line an edit can be on (the pools, the MD, the missions, the AI) is after it
EMPTY_CONNECTIONS = re.compile(rb'<connections>[^\S\n]*\n[^\S\n]*</connections>')


class PlanError(Exception):
    pass


class Inflated:
    """A gzip file's text in blocks, inflated ahead on a thread. Iterate it once; close() ends the thread early."""

    def __init__(self, path, block=None):
        self.path, self.block = path, block or BLOCK
        self.ready, self.stop = queue.Queue(AHEAD), threading.Event()
        self.thread = threading.Thread(target=self._run, name='save-inflate', daemon=True)
        self.thread.start()

    def _put(self, item):
        while not self.stop.is_set():
            try:
                self.ready.put(item, timeout=0.2)
                return True
            except queue.Full:
                pass
        return False

    def _text(self):
        with open(self.path, 'rb') as f:
            z, data, members, fresh = zlib.decompressobj(31), b'', 0, True   # 31: gzip, its CRC checked
            while True:
                data = data or f.read(READ)
                if not data:
                    if members and fresh:
                        return   # the end after a whole member
                    raise EOFError('Compressed file ended before the end-of-stream marker was reached')
                if fresh and members:
                    data = data.lstrip(b'\0')   # zero padding after a member, as gzip reads it
                    if not data:
                        continue
                fresh = False
                text = z.decompress(data)
                data = z.unused_data
                if text:
                    yield text
                if z.eof:
                    z, members, fresh = zlib.decompressobj(31), members + 1, True

    def _run(self):
        try:
            parts, size = [], 0
            for text in self._text():
                parts.append(text)
                size += len(text)
                if size >= self.block:
                    if not self._put(b''.join(parts)):
                        return
                    parts, size = [], 0
            if parts and not self._put(b''.join(parts)):
                return
            self._put(None)
        except BaseException as error:   # raised where the text is read
            self._put(error)

    def read(self, size=None):
        """The next block (of its own size); b'' at the end."""
        item = self.ready.get()
        if item is None or isinstance(item, BaseException):
            self.ready.put(item)
            if item is None:
                return b''
            raise item
        return item

    def close(self):
        self.stop.set()
        self.thread.join()

    def __enter__(self):
        return self

    def __exit__(self, *exc):
        self.close()


class Behind:
    """A writer whose target is written on a thread of its own, in order; an error there is raised at the next write or at
    close()."""

    def __init__(self, target):
        self.target, self.small, self.size, self.error = target, [], 0, None
        self.waiting = queue.Queue(AHEAD)
        self.thread = threading.Thread(target=self._run, name='save-deflate', daemon=True)
        self.thread.start()

    def _run(self):
        while True:
            data = self.waiting.get()
            if data is None:
                return
            if self.error is None:
                try:
                    self.target.write(data)
                except BaseException as error:
                    self.error = error

    def _flush(self):
        if self.small:
            self.waiting.put(self.small[0] if len(self.small) == 1 else b''.join(self.small))
            self.small, self.size = [], 0

    def write(self, data):
        self.small.append(data)
        self.size += len(data)
        if self.size >= GATHER:
            self._flush()
            if self.error is not None:
                raise self.error

    def close(self):
        if self.thread is None:
            return
        self._flush()
        self.waiting.put(None)
        self.thread.join()
        self.thread = None
        self.target.close()
        if self.error is not None:
            raise self.error

    def __enter__(self):
        return self

    def __exit__(self, *exc):
        self.close()


def _reduce(tokens, stack):
    """The open components after these component lines (the lines themselves, outermost first), on top of stack."""
    push, pop = stack.append, stack.pop
    for t in tokens:
        if t == b'</component>':
            if stack:
                pop()
        else:
            if not t.startswith(OPEN):
                raise PlanError(f'a component line of another shape: {t[:80]!r}')
            push(t)


class Plan:
    """The first pass. m: the milestone module (its line rules). found, ships, vessels, homes: as one_player's first pass
    gives them; starts(resting): where the line loop must begin, {offset in the text: stack there}."""

    def __init__(self, save, m, resting, block=None, rest_ids=None):
        self.save, self.m, self.block = save, m, block or BLOCK
        self.found, self.ships, self.vessels, self.homes = [], {}, {}, {}
        self.places, self.ship_at = {}, {}
        self.zones = {}   # {a ship its player steers: [the zone it hangs in]} (milestone.one_place asks for it)
        self.areas = set()   # with an answer X4 cannot load (areaevent.py), their own lines still to come
        self.pools = None   # the offset of the first pool's line
        self.names = [b' name="' + name + b'"' for name in (*m.FRESH_SCRIPTS, m.FOOT_SCRIPT.encode())]
        self.resting = resting   # ships rest: their lines are wanted
        self._rest_tokens = (
            [(sid, b' id="[0x%x]"' % int(sid, 16)) for sid in sorted({f'{int(s, 16):016x}' for s in rest_ids if s})]
            if (resting and rest_ids is not None) else None
        )
        self._in_universe = True
        try:
            with Inflated(save, self.block) as text:
                self._scan(text)
            if self.resting and self._rest_tokens is not None:
                missing = ({s for s in self.ships.values() if s} | set(self.homes.values())) - set(self.ship_at)
                if missing:
                    self._find_ships(save, missing)
        except (zlib.error, EOFError, OSError) as error:
            raise PlanError(f'{type(error).__name__}: {error}') from None

    def _find_ships(self, save, missing):
        """Rare fallback when a player's ship or spacesuit home was not listed in rest_ids."""
        tokens = [(sid, b' id="[0x%x]"' % int(sid, 16)) for sid in sorted(missing)]
        rest, at = b'\n', -1
        with Inflated(save, self.block) as text:
            while tokens:
                data = text.read()
                buf = rest + data
                if data:
                    cut = buf.rfind(b'\n')
                    if cut <= 0:
                        rest = buf
                        continue
                    buf, rest = buf[:cut], buf[cut:]
                elif buf == b'\n':
                    return
                for sid, tok in list(tokens):
                    p = buf.find(tok)
                    while p >= 0:
                        ls = buf.rfind(b'\n', 0, p)
                        if buf.startswith(SHIP, ls + 1):
                            self.ship_at[sid] = at + ls + 1
                            tokens = [(s, t) for s, t in tokens if s != sid]
                            break
                        p = buf.find(tok, p + 1)
                if UNIVERSE_END in buf:
                    return
                at += len(buf)
                if not data:
                    return

    def _scan(self, text):
        stack, rest, at = [], b'\n', -1   # at: the offset of rest's first byte (the line end before its first line)
        while True:
            data = text.read()
            buf = rest + data
            if data:
                cut = buf.rfind(b'\n')
                if cut <= 0:
                    rest = buf
                    continue
                buf, rest = buf[:cut], buf[cut:]
            elif buf == b'\n':
                return
            if b'\r' in buf:
                raise PlanError('CRLF line ends')
            self._block(buf, at, stack)
            at += len(buf)
            if not data:
                return

    def _block(self, buf, at, stack):
        if self.pools is None:
            p = buf.find(POOLS)
            self.pools = at + p + 1 if p >= 0 else None
        if self._in_universe:
            done = 0
            for p, kind in sorted(self._events(buf)):
                _reduce(TOKENS.findall(buf, done, p), stack)   # the lines before this one (p: its line end before)
                done = p
                self._event(kind, at + p + 1, stack)
            uni_end = buf.find(UNIVERSE_END)
            if uni_end >= 0:
                if uni_end > done:
                    _reduce(TOKENS.findall(buf, done, uni_end), stack)
                self._in_universe = False
                stack.clear()
            else:
                _reduce(TOKENS.findall(buf, done), stack)
            if self.resting:
                if self._rest_tokens is not None:
                    for sid, tok in self._rest_tokens:
                        p = buf.find(tok)
                        while p >= 0:
                            ls = buf.rfind(b'\n', 0, p)
                            if buf.startswith(SHIP, ls + 1):
                                self.ship_at[sid] = at + ls + 1
                                break
                            p = buf.find(tok, p + 1)
                else:
                    p = buf.find(SHIP)
                    while p >= 0:
                        end = buf.find(b'\n', p)
                        a = self.m._attrs(buf[p:end if end >= 0 else len(buf)])
                        self.ship_at[self.m._saved(a.get('id'))] = at + buf.rfind(b'\n', 0, p) + 1
                        p = buf.find(SHIP, p + 1)
        else:
            for p, kind in sorted(self._events(buf)):
                self._event(kind, at + p + 1, stack)

    def _events(self, buf):
        """(line end before the line, what it is) of every line of this block the copy may change outside a resting ship."""
        m, seen = self.m, set()
        for literal in (PLAYER, *self.names):
            p = buf.find(literal)
            while p >= 0:
                start = buf.rfind(b'\n', 0, p)
                end = buf.find(b'\n', p)
                line = buf[start + 1:end if end >= 0 else len(buf)]
                if start not in seen:
                    seen.add(start)
                    if literal is not PLAYER:
                        if m.MD_SCRIPT.match(line):
                            yield start, ('script',)
                    elif m.PLAYER_MOVEMENT.match(line):
                        yield start, ('movement',)
                    else:
                        c = m.COMPONENT.match(line)
                        a = m._attrs(c.group(1)) if c else {}
                        if a.get('class') == 'player':
                            yield start, ('player', m._saved(a.get('id')), 'name' in a, m._saved(a.get('lastcontrolled')) or '')
                p = buf.find(literal, p + 1)
        yield from self._area_lines(buf)

    def _area_lines(self, buf):
        """The lines areaevent.Areas changes: an area's waiting answer and, some lines or blocks behind it, the area's own."""
        p = buf.find(areaevent.ANSWER)
        while p >= 0:
            start, end = buf.rfind(b'\n', 0, p), buf.find(b'\n', p)
            area = areaevent.area_of(buf[start + 1:end if end >= 0 else len(buf)])
            if area is not None:
                self.areas.add(area)
                yield start, ('area',)
            p = buf.find(areaevent.ANSWER, p + 1)
        for area in sorted(self.areas):
            p = buf.find(areaevent.AREA + area + b'"')
            if p >= 0:
                self.areas.discard(area)
                yield buf.rfind(b'\n', 0, p), ('area',)

    def _event(self, kind, offset, stack):
        m = self.m
        if kind[0] in ('script', 'area'):
            self.places[offset] = []
            return
        if kind[0] == 'movement':
            around = [(a.get('class'), m._saved(a.get('id'))) for a in map(m._attrs, stack[-2:])]
            if len(around) == 2 and around[0][0] == 'zone':
                self.zones[around[1][1]] = around[:1]
            self.places[offset] = around[-1:]
            return
        _, ident, named, last = kind
        ship = vessel = None
        for line in reversed(stack):
            a = m._attrs(line)
            cls = a.get('class') or ''
            if vessel is None and m._vessel(cls):
                vessel = (cls, m._saved(a.get('id')))
            if cls.startswith('ship_'):
                ship = (cls, m._saved(a.get('id')))
                break
            if cls in PLACES:
                break
        self.found.append((ident, named))
        self.ships[ident] = ship[1] if ship else None
        self.vessels[ident] = vessel or (None, None)
        if vessel and vessel[0] == m.SUIT and last:
            self.homes[ident] = last
        self.places[offset] = [ship] if ship else []

    def starts(self, resting):
        places = dict(self.places)
        for ship in resting:
            if ship in self.ship_at:
                places[self.ship_at[ship]] = self.zones.get(ship, [])
        return places


class Source:
    """The second pass, as milestone._Source for one_player's line loop: line() and span(), with the places of a Plan.
    Outside a place span() gives whole blocks; at a place it sets the loop's stack to the place's and gives nothing, so the
    loop takes its lines (and the spans inside, milestone._Source's own) until the stack is back where it began. hold: an
    offset; the first span() at or past it gives (b'', None) once and takes nothing: the caller's edits begin there."""

    def __init__(self, text, starts, m, hold=None, block=None):
        self.inner = m._Source(text, block or BLOCK)
        self.starts, self.order, self.next = starts, sorted(starts), 0
        self.hold = hold
        self.base = None   # base: the stack's height where the place began; None: outside

    def _begin(self, stack):
        """At the next line: begin the place that starts there, or one of that line alone."""
        stack[:] = self.starts.get(self.inner.offset + self.inner.pos, ())
        self.base = len(stack)

    def _until(self):
        """The offset of the next place, or None."""
        here = self.inner.offset + self.inner.pos
        while self.next < len(self.order) and self.order[self.next] < here:
            self.next += 1   # inside a place already taken
        return self.order[self.next] if self.next < len(self.order) else None

    def line(self):
        return self.inner.line()

    def span(self, stack, resting, keep, lines_left=None):
        inner = self.inner
        if self.base is not None:
            if len(stack) > self.base:
                return inner.span(stack, resting, keep, lines_left, self.base)
            self.base = None
            stack.clear()
        if not inner._more():
            return b'', 0
        buf, pos, end = inner.buf, inner.pos, inner.whole()
        if self.hold is not None:
            if inner.offset + pos >= self.hold:
                self.hold = None
                return b'', None
            end = min(end, self.hold - inner.offset)
        until = self._until()
        if until is not None:
            end = min(end, until - inner.offset)
        if resting:
            m = EMPTY_CONNECTIONS.search(buf, pos, end)
            if m:
                end = buf.rfind(b'\n', pos, m.start()) + 1 or pos
            elif end > pos:   # nor after a <connections> line, whose pair may end in the next block
                last = buf.rfind(b'\n', pos, end - 1) + 1 or pos
                if buf[last:end].strip() == b'<connections>':
                    end = last
        lines = buf.count(b'\n', pos, end)
        if lines_left is not None and lines > lines_left:
            end, lines = pos, max(lines_left, 0)
            for _ in range(lines):
                end = buf.find(b'\n', end) + 1
        if end <= pos:
            self._begin(stack)
            return b'', 0
        inner.pos = end
        return buf[pos:end], lines
