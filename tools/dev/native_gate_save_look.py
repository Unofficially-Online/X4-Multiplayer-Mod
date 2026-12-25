"""A few components of a save looked up by their saved IDs, without a walk of its component tree (resync-prep-1, 19 Dec).

A continue needs of the save only a handful of components: each slot's ship, its home and the room it stands in, and where
X4's own player is. The passes that gave them (scenarios.snapshot_header, milestone.foot_places, session_start.components)
each took every component line, or every line, of the save to Python: 78 s on a player's save of 11.4 million lines. Here
the save is unpacked once and searched for the IDs themselves (bytes.find); only the text from the sector line before a
hit to the hit is walked, by the same expressions as those passes, for what encloses it.

The answer is exact or there is none: NotFoundHere for a save this reading does not cover (a hit outside every sector, a
save not written one tag per line); the caller then takes the passes of before. An ID the save does not hold has no entry,
as with session_start.components."""
import re

import native_gate_save_lines as save_lines

SECTOR = b'class="sector"'
UNIVERSE_END = b'\n</universe>'
CLOSE_SCRIPT = b'</script>'
SCRIPT_START = re.compile(rb'\n[ \t]*<script id=[^\n]*')


class NotFoundHere(Exception):
    """This reading does not cover the save: the caller reads it as before."""


def saved_number(text):
    """16 (or fewer) hex digits, or '[0x..]', as a number."""
    text = str(text).strip()
    return int(text[3:-1] if text.startswith('[0x') else text, 16)


def _component_at(text, at):
    """The component line around the byte `at`: (start of its line end, match), or None when it is no component's line."""
    start = text.rfind(b'\n', 0, at)
    m = save_lines.LINE.match(text, start) if start >= 0 else None
    return (start, m) if m is not None and not m.group(1) and m.start(2) <= at < m.end(2) else None


def _empty(m):
    return m.group(0).rstrip().endswith(b'/>')


def _walk(text, hits, out):
    """Every hit (the offset of its line's start) with the open components above it, TEXT starting at a sector's line."""
    stack, left, last = [], set(hits), max(hits)
    for m in save_lines.LINE.finditer(text):
        if m.start() > last:
            break
        if m.group(1):
            if not m.group(2):
                if not stack:
                    raise NotFoundHere('a component outside every sector')
                stack.pop()
            continue
        if m.start() in left:
            if not stack and SECTOR not in m.group(2):
                raise NotFoundHere('a component outside every sector')
            left.discard(m.start())
            a = save_lines.attributes(m.group(2))
            number = saved_number(a['id'])
            if number in out:
                raise NotFoundHere(f'component {number:x} is in the save twice')
            out[number] = [save_lines.attributes(raw) for raw in stack] + [a]
        if not _empty(m):
            stack.append(m.group(2))
    if left:
        raise NotFoundHere('a component line that the walk did not meet')


def look(path, ids, script=None):
    """(first, found, lines): the save's first block; {saved number: [attributes of each enclosing component from its sector
    down, its own last]} of the IDS (numbers) the save holds; the lines of the MD scripts named SCRIPT (None: not looked
    for). One read of the save."""
    tokens = [b' id="[0x%x]"' % n for n in sorted(set(ids))]
    name = b' name="%s"' % script.encode() if script else None
    first, found, lines = None, {}, []
    held, size, hits = None, 0, []   # the text from the last sector's line on (pieces), its length; the hits in it
    inside = False
    for block in save_lines.blocks(path):
        if first is None:
            first = block
            if not save_lines.shaped(block):
                raise NotFoundHere('a save not written one tag per line')
        if name is not None:
            inside = _script_lines(block, name, inside, lines)
        starts = set()
        for token in tokens:
            at = block.find(token)
            while at >= 0:
                got = _component_at(block, at)
                if got is not None:
                    starts.add(got[0])
                at = block.find(token, at + 1)
        ends = block.find(UNIVERSE_END)   # nothing after it stands in a sector: not held
        marks = {s: True for s in _sector_starts(block)}
        if ends >= 0:
            marks[ends] = False
        edges = sorted({0, len(block), *marks})
        for a, b in zip(edges, edges[1:]):
            if a in marks:
                if hits:
                    _walk(b''.join(held), hits, found)
                held, size, hits = [] if marks[a] else None, 0, []
            here = [size + s - a for s in starts if a <= s < b]
            if held is None:
                if here:
                    raise NotFoundHere('a component outside every sector')
                continue
            held.append(block[a:b])
            size += b - a
            hits += here
    if hits:
        _walk(b''.join(held), hits, found)
    if first is None:
        raise NotFoundHere('an empty save')
    return first, found, lines


def _sector_starts(block):
    out, at = [], block.find(SECTOR)
    while at >= 0:
        got = _component_at(block, at)
        if got is not None and not _empty(got[1]):
            out.append(got[0])
        at = block.find(SECTOR, at + 1)
    return out


def _script_lines(block, name, inside, lines):
    """The lines of the block that belong to an MD script of this name (its <script id=..> line through </script>)."""
    at = 0
    while True:
        if not inside:
            hit = block.find(name, at)
            while hit >= 0:
                start = block.rfind(b'\n', 0, hit)
                m = SCRIPT_START.match(block, start)
                if m is not None and not m.group(0).rstrip().endswith(b'/>'):
                    break
                hit = block.find(name, hit + 1)
            if hit < 0:
                return False
            at, inside = start, True
        end = block.find(CLOSE_SCRIPT, at)
        stop = len(block) if end < 0 else end + len(CLOSE_SCRIPT)
        lines.extend(line + b'\n' for line in block[at + 1:stop].split(b'\n'))
        if end < 0:
            return True
        at, inside = stop, False


def record(chain):
    """session_start.components' record of one component from its chain."""
    own, above = chain[-1], chain[:-1]
    place = {kind: next((c.get('macro') for c in reversed(above) if c.get('class') == kind), None) for kind in ('zone', 'sector')}
    return {'class': own.get('class'), 'macro': own.get('macro'), 'owner': own.get('owner'), **place,
            **({'wreck': True} if own.get('state') == 'wreck' else {}), **save_lines.holder(above)}
