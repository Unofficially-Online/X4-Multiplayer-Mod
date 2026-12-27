"""A mining area's waiting answer X4 cannot load, written as an area that fills up again (milestone.one_player's copy).

An area that asks X4 for new content in the very step of a save has the answer among the save's waiting events (ANSWER).
X4 does not save what that event speaks of, so its handler reads an empty place at the load and X4 ends, on every PC and
every time (27 Dec: the autosave of a two-player game, 7805ec; our area_jobs answers at once in that step, since 6 Dec).
Leaving the event out alone would leave the area empty for good: no load asks anew, only a miner's last take does. So the
copy writes what X4 itself saves for an area whose answer has come: no 'yield' (it is the full one), 'starttime' the
moment it is full again and a waiting event of X4's own (READY) at that moment. X4 waits 20 minutes to some hours by the
area's kind, FILLS is the same for all; the place stays the old one. Line for line, so no line number changes."""
import gzip
import re
from decimal import Decimal

FILLS = 3600   # seconds of the game
ANSWER = b'<event event="resourcearearespawnjobfinished"'
READY = b'<event event="resourceareaactivated"'
AREA = b'<area id="'
STARTS = (ANSWER, AREA)   # the lines Areas.line looks at
OF = re.compile(rb'\s*' + re.escape(ANSWER) + rb'(?: [^>]*?)? area="(\[0x[0-9a-f]+\])"[^>]*/>\s*')
GAME_TIME = re.compile(rb'<game [^>]*\btime="(\d+(?:\.\d+)?)"')


def area_of(line):
    """The saved ID of the area this waiting answer is for ('[0x...]'), or None: another line or not X4's form."""
    m = OF.fullmatch(line)
    return m.group(1) if m else None


class Areas:
    """The answers of one save: line(line) gives each line of STARTS as it goes into the copy. count: the answers."""

    def __init__(self, save):
        self.save, self.full, self.empty, self.count = save, None, set(), 0

    def _full(self):
        """The moment these areas are full, as X4 writes a time; the save's own is in its first lines."""
        if self.full is None:
            with gzip.open(self.save, 'rb') as f:
                m = GAME_TIME.search(f.read(8192))
            self.full = b'%d' % FILLS if m is None else str(Decimal(m.group(1).decode()) + FILLS).encode()
        return self.full

    def line(self, line):
        area = area_of(line)
        if area is not None:
            self.empty.add(area)
            self.count += 1
            return line[:line.index(ANSWER)] + READY + b' time="' + self._full() + b'" area="' + area + b'"/>' + line[line.index(b'/>') + 2:]
        if self.empty and AREA in line:
            area = line.split(b'"', 2)[1]
            if area in self.empty:
                self.empty.discard(area)
                line = re.sub(rb' yield="[^"]*"', b'', line, count=1)
                return re.sub(rb' starttime="[^"]*"', b' starttime="' + self._full() + b'"', line, count=1)
        return line
