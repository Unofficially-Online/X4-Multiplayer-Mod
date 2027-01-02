"""The bulk lane, the relay's half (native_gate_relay.py --bulk-lane; the gate's half: src/native/engine/core/net/bulk_lane.h;
docs/LOCKSTEP-NSLOT-WIRE.txt, BULK LANE). Standard library only.

Big player data (first: a station plan's build batch, 4-20 KB) travels beside the 240-byte inputs: a record is named by the
first 16 bytes of its SHA-256 and crosses once, in datagrams of at most 1,200 bytes, on the protocol 5 relay socket. The relay
forwards every chunk to every other present client, keeps the record (for a client that comes later: a joiner, a restarted
client), counts who acknowledged it whole and checked, and tells the sender NGBLOK once every present client holds it. Only then
does the sender put the record's name into an input; every client applies it at that step from bytes it already holds.

Messages (ASCII, '|'; token = the session token):
  client -> relay   NGBLHI|1|<token>|<slot>|<nonce 16 hex>          until NGBLON; a new nonce = a new gate: it holds nothing
                    NGBL|1|<token>|<slot>|<id>|<length>|<index>|<hex>    a chunk of an own record (512 bytes, the last shorter)
                    NGBLO|1|<token>|<slot>|<id>|<length>            an offer: the record again (chunks only on NGBLNEED)
                    NGBLO|1|<token>|<slot>|<id>|<length>|<base>|<same>   a change of base: the base's chunks where the
                                                    hex bits (bit i%8 of byte i/8) are set; the others follow as chunks
                    NGBLACK|1|<token>|<slot>|<id>                   holds the record, checked
  relay -> client   NGBLON|1|<token>|<slot>                         the lane is on: every present slot said NGBLHI
                    NGBLF|1|<token>|<to>|<from>|<id>|<length>|<index>|<hex>
                    NGBLFO|1|<token>|<to>|<from>|<id>|<length>|<base>|<same>   another client's change of base
                    NGBLOK|1|<token>|<slot>|<id>                    every present client holds it
                    NGBLNEED|1|<token>|<slot>|<id>                  the relay does not hold the offered record

Bytes and burst (a gate that can says so, and hears it back; between any other two everything stays as above):
  both ways         NGBLRW|1|<token>|<slot>                         "I read bytes": from the gate beside its hello, and the answer
  client -> relay   NGBR|1|<token>|<slot>|<id>|<length>|<index>|<stamp>|<bytes>   one or two chunks of an own record as they are;
                                                    stamp: the gate's milliseconds, 0 = no answer wanted
  relay -> client   NGBRF|1|<token>|<to>|<from>|<id>|<length>|<index>|<bytes>
                    NGBLGO|1|<token>|<slot>|<queue>|<late>|<most>|<answer>   to a stamp: how long a player's input has to wait
                                                    now (ms: this datagram behind the client's others, or the way to another
                                                    player that got longer), records of this client whose answer was late so
                                                    far, datagrams a step it may send (all who send share SHARE), and how long
                                                    an NGBLOK takes now (ms: there, to the slowest other one, and back)
  both ways         NGBLGP|1|<token>|<slot>|<id>|<index>|<count>   these chunks of a record are missing here
The relay keeps bytes and writes to each client in the form that one reads, so old and new gates play in one session.
Between two that read bytes a repeat is the record's last datagram alone: who has the rest answers, who has not asks for it.
A present slot: one the barrier still has (active()) and whose report address it knows (peers). The lane is on once every present
slot said NGBLHI from its report address; a session with a client that never says it (an older gate) never turns it on, and its
batches go as in-input parts as before."""
import hashlib
import os
import struct

CHUNK = 512                    # record bytes a datagram carries (1,024 hex)
DATAGRAM_MAX = 1200            # no IP fragmentation on any path
RECORD_MAX = 520*1024          # the build batch cap (512 KB) and its check
STORE_MAX = 64 << 20           # bytes the relay keeps in all; the oldest records everybody holds go first
SWEEP_S = 0.5                  # how often slots missing a whole record get its chunks again
PIECE = b'X4PC'                # a sector owner's piece begins with this (src/native/engine/session/own_snap/piece_lane.h)
ANSWER_S = 0.7                 # a piece is not sent again while its answer can still come (two ways of 150 ms, and a step each)
PIECE_KEEP_S = 10.0            # it is used once: forgotten so long after everybody had it, so that a joiner does not get them all
AGAIN_MOST = 3                 # each time it waits twice as long, up to 8 times: on a full line repeats only make it fuller
FIRST_SWEEP_S = 0.1            # how often it is asked whether the record everything waits for goes again (standing)
WHOLE_AGAIN = 16               # chunks: from the second time on it goes whole when it is no longer than that, else its end alone
PLAN_SWEEPS = 4                # a player's plan goes so many times as soon as an answer could be here: there sooner with losses
GAP_S = 0.1                    # nothing more of a record for so long: its missing chunks are asked for, later each time
GAPS, GAP_CHUNKS = 4, 16       # gaps of a record asked for at once; chunks sent for one of them
SEND_MAX = 32                  # datagrams a sweep sends at once,
SEND_S = 0.002                 # ... and one more for every so many seconds: a player's input waits behind them
RUN = 2                        # chunks a datagram of bytes carries
SHARE, SHARE_MIN = 32, 8       # datagrams a step of all who send now, and what each may send in any case
SENDS_S = 1.0                  # who sent a chunk so long ago at most sends now
LINE_S = 15.0                  # a line's shortest way is the shortest of the last 15 to 30 s
TRIP_S = 0.5                   # no answer to a ping for so long: the way is at least as long as that is late
TRIPS_S = 1.0                  # the round trip of now: the middle one of so long
TRIP_MOST_MS = 5000.0          # longer than that is an X4 that stands still
TRIP_KEEP_S = 0.2              # ... worked out again no sooner than after this
WAIT_S = 3.0                   # a record its sender waits for longer than that is written down (BULK_WAIT), ...
WAIT_ROW_S = 1.0               # ... so often, of each sender its oldest one
COUNTS_ROW_S = 60.0            # how often the counts of this half are written down (BULK_COUNTS)
PIECE_HEAD = struct.Struct('<4sIQII')   # a piece's part: PIECE, whose, which, part, parts (piece_lane.h own_snap_part)
HEX = frozenset('0123456789abcdef')


def canonical(text):
    return text.isdigit() and (text == '0' or text[0] != '0') and len(text) <= 19


class Line:
    """How long a client's datagrams stand in line on their way: the way now against the shortest of the last LINE_S to
    2*LINE_S, without what it changes from one to the next anyway (twice the mean): a line that trembles is not a full one,
    and one that fills up changes little from step to step. The two clocks need not agree, only go at one speed for so long."""
    __slots__ = ('since', 'before', 'least', 'last', 'tremble')

    def __init__(self):
        self.since, self.before, self.least, self.last, self.tremble = None, float('inf'), float('inf'), None, 0.0

    def queue(self, way, now):
        if self.since is None or now-self.since >= LINE_S:
            self.before = self.least if self.since is not None and now-self.since < 2*LINE_S else float('inf')
            self.since, self.least = now, float('inf')
        self.least = min(self.least, way)
        self.tremble += (abs(way-self.last)-self.tremble)/16 if self.last is not None else 0.0
        self.last = way
        return max(0.0, way-min(self.least, self.before)-2*self.tremble)


class Record:
    __slots__ = ('length', 'chunks', 'parts', 'whole', 'order', 'sent', 'to', 'came', 'swept', 'came_last', 'asked',
                 'since', 'again', 'told')

    def __init__(self, length, order, now=0.0):
        self.length, self.order = length, order
        self.chunks = (length+CHUNK-1)//CHUNK
        self.parts, self.whole = {}, None
        self.sent = {}              # slot -> when a chunk of it last went there
        self.to = set()             # who was sent it as it came (not a later joiner): its answer can be late
        self.came = float('-inf')   # when it was whole here
        self.swept = 0              # sweeps of it since somebody new came
        self.came_last = float('-inf')   # when something of it came or was asked for, not yet whole
        self.asked = 0              # how often in a row it was asked for
        self.since = now            # when its first datagram came
        self.again = {}             # slot -> how often it went there again
        self.told = False           # a BULK_WAIT row names it


class BulkLane:
    def __init__(self, token):
        self.token = token
        self.hello = {}            # slot -> its gate's nonce
        self.on = False
        self.records = {}          # id (32 hex) -> Record
        self.holders = {}          # id -> slots holding it whole and checked (the senders too)
        self.askers = {}           # id -> slots waiting for NGBLOK
        self.queue = []            # (slot, id, index): chunks to send (sweeps)
        self.queued = set()
        self.bytes = 0
        self.order = 0
        self.next_sweep = 0.0
        self.now = 0.0
        self.raw = set()           # slots whose gate reads bytes
        self.lines = {}            # slot -> Line of its stamps
        self.late = {}             # slot -> its records whose answer from another client was late
        self.sends = {}            # slot -> when it last sent a chunk
        self.trips = {}            # slot -> (until when, ms): longer()'s last answer
        self.next_gaps = 0.0
        self.next_first = 0.0
        # X4MP_LANE_FIRST=0, the red game: the record everything waits for goes again later each time, as all others
        self.is_first = os.environ.get('X4MP_LANE_FIRST') != '0'
        self.next_wait = 0.0
        self.next_counts = 0.0
        self.pushed = float('-inf')   # until when the sweeps' datagrams have used their time (SEND_S)
        self.counts = dict.fromkeys(('hellos', 'chunks', 'forwards', 'offers', 'needs', 'acks', 'oks', 'pushes', 'bad',
                                     'evicted', 'refused', 'records', 'rebases', 'gaps', 'elsewhere', 'firsts'), 0)
        self.notices = []

    # ---- who ----------------------------------------------------------------------------------------------------------
    @staticmethod
    def present(barrier):
        peers = getattr(barrier, 'peers', {})
        return {s for s in barrier.active() if s in peers}

    def packet(self, *fields):
        return '|'.join(str(f) for f in fields).encode('ascii')

    def ok_out(self, barrier, rid):
        """NGBLOK to every slot waiting for rid when every present slot holds it."""
        if rid not in self.records or not self.present(barrier) <= self.holders.get(rid, set()):
            return []
        out = []
        for s in sorted(self.askers.get(rid, ())):
            if s in barrier.peers:
                out.append((barrier.peers[s], self.packet('NGBLOK', 1, self.token, s, rid)))
                self.counts['oks'] += 1
        return out

    def forward(self, barrier, rid, index, origin, slots=None, count=1):
        """`count` chunks from `index` on to each of the slots (all others): in one datagram of bytes, or each as hex."""
        r = self.records[rid]
        data = b''.join(r.parts.get(i, b'') for i in range(index, index+count)) if r.whole is None else \
            r.whole[index*CHUNK:(index+count)*CHUNK]
        if not data:
            return []
        out, hexed = [], None
        for t in sorted(self.present(barrier) if slots is None else slots):
            if t == origin or t in self.holders.get(rid, ()) or t not in barrier.peers:
                continue
            r.sent[t] = self.now
            if slots is None:
                r.to.add(t)
            if t in self.raw:
                out.append((barrier.peers[t], self.packet('NGBRF', 1, self.token, t, origin, rid, r.length, index, '')+data))
                self.counts['forwards'] += 1
                continue
            hexed = hexed or [data[i:i+CHUNK].hex() for i in range(0, len(data), CHUNK)]
            for i, text in enumerate(hexed):
                out.append((barrier.peers[t], self.packet('NGBLF', 1, self.token, t, origin, rid, r.length, index+i, text)))
                self.counts['forwards'] += 1
        return out

    def wait_row(self, barrier, rid, now):
        """BULK_WAIT: a record its sender waits for: whose, its name, the piece's number (-: no piece) and bytes, how long ago it
        came, how many of its chunks are missing here, who has not said it is there, and how often and how long ago it went to
        each of those again."""
        r = self.records[rid]
        head = (r.whole or r.parts.get(0) or b'')[:PIECE_HEAD.size]
        mark, _, number, part, _ = PIECE_HEAD.unpack(head) if len(head) == PIECE_HEAD.size else (b'',)+(0,)*4
        lacks = sorted(self.present(barrier)-self.holders.get(rid, set()))
        sent = ','.join(f'{t}:{r.again.get(t, 0)}:{int(1000*(now-r.sent[t])) if t in r.sent else "-"}' for t in lacks)
        return (f'NATIVE_GATE RELAY BULK_WAIT from={min(self.askers.get(rid) or {0})} id={rid[:8]} '
                f'piece={f"{number}.{part}" if mark == PIECE else "-"} bytes={r.length} age_ms={int(1000*(now-r.since))} '
                f'missing_here={0 if r.whole is not None else r.chunks-len(r.parts)} '
                f'lacks={",".join(map(str, lacks)) or "-"} again={sent or "-"}')

    def write_down(self, barrier, now):
        """The rows of this half: who waits (WAIT_S), and its counts. Nothing but the log hears of it."""
        if now >= self.next_wait:
            self.next_wait = now+WAIT_ROW_S
            present, oldest = self.present(barrier), {}
            for rid, r in self.records.items():
                for s in self.askers.get(rid, ()):
                    if s in present and not present <= self.holders.get(rid, set()) and \
                            (s not in oldest or r.order < self.records[oldest[s]].order):
                        oldest[s] = rid
            for rid in sorted(set(oldest.values())):
                if now-self.records[rid].since > WAIT_S:
                    self.records[rid].told = True
                    self.notices.append(self.wait_row(barrier, rid, now))
        if now >= self.next_counts:
            if self.next_counts:
                self.notices.append('NATIVE_GATE RELAY BULK_COUNTS '+' '.join(f'{k}={v}' for k, v in self.counts.items())
                                    + f' raw={",".join(map(str, sorted(self.raw))) or "-"} queue={len(self.queue)}')
            self.next_counts = now+COUNTS_ROW_S

    def room(self, barrier, length):
        """Evict the oldest whole records every present slot holds until length more bytes fit; False when they cannot."""
        present = self.present(barrier)
        while self.bytes+length > STORE_MAX:
            done = [(r.order, rid) for rid, r in self.records.items()
                    if r.whole is not None and present <= self.holders.get(rid, set())]
            if not done:
                return False
            self.forget(min(done)[1])
        return True

    def forget(self, rid):
        self.bytes -= self.records.pop(rid).length
        self.holders.pop(rid, None)
        self.askers.pop(rid, None)
        self.counts['evicted'] += 1

    # ---- datagrams ----------------------------------------------------------------------------------------------------
    def receive(self, data, address, barrier, now):
        """One NGBL* datagram from a client: the replies [(address, bytes)]."""
        self.now = now
        if len(data) > DATAGRAM_MAX:
            self.counts['bad'] += 1
            return []
        run = data.split(b'|', 8) if data[:5] == b'NGBR|' else None
        try:
            f = [field.decode('ascii') for field in run[:8]] if run else data.decode('ascii').split('|')
        except UnicodeError:
            return []
        if len(f) < 4 or f[1] != '1' or f[2] != self.token or not canonical(f[3]):
            return []
        slot = int(f[3])
        if slot not in barrier.active() or barrier.peers.get(slot) != address:
            self.counts['elsewhere'] += slot in barrier.active()
            return []   # only from the slot's report address
        kind = f[0]
        if kind == 'NGBLHI' and len(f) == 5 and len(f[4]) == 16 and set(f[4]) <= HEX:
            return self.hi(barrier, slot, f[4], now)
        if kind == 'NGBLRW' and len(f) == 4:
            self.raw.add(slot)
            return [(address, self.packet('NGBLRW', 1, self.token, slot))]
        if not self.on:
            return []
        if len(f) < 5 or len(f[4]) != 32 or not set(f[4]) <= HEX:
            self.counts['bad'] += 1
            return []
        rid = f[4]
        if run:
            if len(run) != 9 or not canonical(f[7]):
                self.counts['bad'] += 1
                return []
            return self.chunk(barrier, slot, rid, f[5], f[6], run[8], RUN)+self.go(barrier, slot, int(f[7]), now)
        if kind == 'NGBL' and len(f) == 8:
            if len(f[7]) % 2 or not set(f[7]) <= HEX:
                self.counts['bad'] += 1
                return []
            return self.chunk(barrier, slot, rid, f[5], f[6], bytes.fromhex(f[7]))
        if kind == 'NGBLO' and len(f) == 6 and canonical(f[5]):
            return self.offer(barrier, slot, rid, int(f[5]))
        if kind == 'NGBLO' and len(f) == 8 and canonical(f[5]) and len(f[6]) == 32 and set(f[6]) <= HEX:
            return self.rebase(barrier, slot, rid, int(f[5]), f[6], f[7])
        if kind == 'NGBLGP' and len(f) == 7:
            return self.gap(barrier, slot, rid, f[5], f[6])
        if kind == 'NGBLACK' and len(f) == 5:
            if rid in self.records and self.records[rid].whole is not None:
                self.counts['acks'] += 1
                self.holders.setdefault(rid, set()).add(slot)
                out = self.ok_out(barrier, rid)
                if out and self.records[rid].told:
                    self.records[rid].told = False
                    self.notices.append(f'{self.wait_row(barrier, rid, now)} over=1 last={slot}')
                return out
            return []
        self.counts['bad'] += 1
        return []

    def hi(self, barrier, slot, nonce, now):
        self.counts['hellos'] += 1
        if self.hello.get(slot) != nonce:   # a new gate on this slot: it holds nothing yet
            self.hello[slot] = nonce
            self.raw.discard(slot)          # it says itself what it reads
            for r in self.records.values():
                r.swept = 0
                r.sent.pop(slot, None)
            self.lines.pop(slot, None)
            for held in self.holders.values():
                held.discard(slot)
            self.next_sweep = 0.0
        present = self.present(barrier)
        if not self.on and len(present) >= 2 and present <= set(self.hello):
            self.on = True
            self.notices.append(f'NATIVE_GATE RELAY BULK_LANE on slots={",".join(map(str, sorted(present)))}')
        if not self.on:
            return []
        return [(barrier.peers[slot], self.packet('NGBLON', 1, self.token, slot))]

    def go(self, barrier, slot, stamp, now):
        """NGBLGO to a stamp: a player's input takes the same ways, so what stands in line there holds it up."""
        if not stamp or slot not in barrier.peers:
            return []
        queue = self.lines.setdefault(slot, Line()).queue(now*1000.0-stamp, now)
        queue = max([queue]+[self.longer(barrier, t, now) for t in self.present(barrier) if t != slot])
        senders = sum(1 for at in self.sends.values() if now-at <= SENDS_S)
        answer = self.trip(barrier, slot, now)+max((self.trip(barrier, t, now) for t in self.present(barrier) if t != slot),
                                                   default=0.0)
        return [(barrier.peers[slot], self.packet('NGBLGO', 1, self.token, slot, min(60000, max(0, int(queue))),
                                                  self.late.get(slot, 0), max(SHARE_MIN, SHARE//max(1, senders)), int(answer)))]

    def longer(self, barrier, slot, now):
        """ms the way to a client and back surely grew (the relay's own pings). An X4 reads its socket about once a step, so a
        ping says between which two numbers its way lies, as far apart as a step is long: the least of the last second (its
        middle one: a line that trembles is not a full one) against the most it can have been when it was shortest. The least
        against the least, as before, called every PC with long steps a full line: 30 to 110 ms at 90 ms a step, on a line that
        takes everything, and the others then sent a quarter of what it takes."""
        until, grown = self.trips.get(slot, (now, 0.0))
        if now < until:
            return grown
        trips = [(at, trip, most) for at, trip, most in getattr(getattr(barrier, 'rtt', None), 'samples', {}).get(slot) or ()
                 if now-at <= 2*LINE_S]
        grown = 0.0
        if len(trips) > 1:
            last = sorted(trip for at, trip, _ in trips if now-at <= TRIPS_S)
            least = last[(len(last)-1)//2] if last else self.trip(barrier, slot, now)
            grown = max(0.0, least-min(most for _, _, most in trips))
        self.trips[slot] = (now+TRIP_KEEP_S, grown)
        return grown

    def chunk(self, barrier, slot, rid, length, index, data, run=1):
        if not canonical(length) or not canonical(index) or not 0 < int(length) <= RECORD_MAX:
            self.counts['bad'] += 1
            return []
        length, index = int(length), int(index)
        r = self.records.get(rid)
        if r is not None and r.length != length:
            self.counts['bad'] += 1
            return []
        rest = length-index*CHUNK
        if rest <= 0 or len(data) not in {min(n*CHUNK, rest) for n in range(1, run+1)}:
            self.counts['bad'] += 1
            return []
        count = (len(data)+CHUNK-1)//CHUNK
        self.counts['chunks'] += count
        self.sends[slot] = self.now
        self.askers.setdefault(rid, set()).add(slot)
        self.holders.setdefault(rid, set()).add(slot)   # its own record: the sender holds it whole
        if r is None:
            if not self.room(barrier, length):
                self.counts['refused'] += 1
                return []
            self.order += 1
            r = self.records[rid] = Record(length, self.order, self.now)
            self.bytes += length
            self.counts['records'] += 1
        if r.whole is not None:     # the sender's answer is late: who lacks it gets it from here (due), not twice
            return self.ok_out(barrier, rid)
        r.came_last, r.asked = self.now, 0
        for i in range(count):
            r.parts[index+i] = data[i*CHUNK:(i+1)*CHUNK]
        out = self.forward(barrier, rid, index, slot, count=count)
        return out+self.finish(barrier, rid)

    def gap(self, barrier, slot, rid, index, count):
        """NGBLGP of a client: the chunks of a record it misses, those that are here, before all that waits to go (due)."""
        r = self.records.get(rid)
        if r is None or not canonical(index) or not canonical(count) or slot in self.holders.get(rid, ()):
            return []
        asked = range(int(index), min(r.chunks, int(index)+min(int(count), GAP_CHUNKS)))
        self.counts['gaps'] += self.put_first([(slot, rid, i) for i in asked if r.whole is not None or i in r.parts])
        return []

    def gaps(self, barrier, now):
        """Records that get nothing more though chunks are missing: their sender is asked for them."""
        out = []
        for rid, r in self.records.items():
            if r.whole is not None or now-r.came_last < GAP_S*2**min(r.asked, 5):
                continue
            r.came_last, r.asked = now, r.asked+1
            runs = []
            for i in (i for i in range(r.chunks) if i not in r.parts):
                if runs and runs[-1][0]+runs[-1][1] == i:
                    runs[-1][1] += 1
                elif len(runs) < GAPS:
                    runs.append([i, 1])
                else:
                    break
            for t in sorted(self.askers.get(rid, set()) & self.raw & self.present(barrier)):
                if t in barrier.peers:
                    out += [(barrier.peers[t], self.packet('NGBLGP', 1, self.token, t, rid, i, n)) for i, n in runs]
        return out

    def offer(self, barrier, slot, rid, length):
        self.counts['offers'] += 1
        r = self.records.get(rid)
        if r is None or r.whole is None or r.length != length:
            self.counts['needs'] += 1
            return [(barrier.peers[slot], self.packet('NGBLNEED', 1, self.token, slot, rid))]
        self.askers.setdefault(rid, set()).add(slot)
        self.holders.setdefault(rid, set()).add(slot)
        out = self.ok_out(barrier, rid)
        if not out:   # somebody lacks it: the relay's own copy goes to them now
            self.next_sweep, r.swept = 0.0, 0
        return out

    def rebase(self, barrier, slot, rid, length, base, bits):
        """NGBLO with a base: the sender's record is the base (a record of the same length) but for the chunks the bits do not
        name, which follow as chunks. The relay builds its copy from its base and forwards the offer (NGBLFO) to the others;
        without the base it asks for the whole record (NGBLNEED)."""
        self.counts['offers'] += 1
        b, r = self.records.get(base), self.records.get(rid)
        chunks = (length+CHUNK-1)//CHUNK
        if not 0 < length <= RECORD_MAX or len(bits) != 2*((chunks+7)//8) or not set(bits) <= HEX:
            self.counts['bad'] += 1
            return []
        if r is not None and r.whole is not None:
            return self.offer(barrier, slot, rid, length)
        if b is None or b.whole is None or b.length != length or (r is not None and r.length != length):
            self.counts['needs'] += 1
            return [(barrier.peers[slot], self.packet('NGBLNEED', 1, self.token, slot, rid))]
        if r is None:
            if not self.room(barrier, length):
                self.counts['refused'] += 1
                return []
            self.order += 1
            r = self.records[rid] = Record(length, self.order, self.now)
            self.bytes += length
            self.counts['records'] += 1
        self.counts['rebases'] += 1
        self.askers.setdefault(rid, set()).add(slot)
        self.holders.setdefault(rid, set()).add(slot)
        same = bytes.fromhex(bits)
        for i in range(chunks):
            if same[i//8] >> (i % 8) & 1:
                r.parts.setdefault(i, b.whole[i*CHUNK:(i+1)*CHUNK])
        r.came_last = self.now
        out = [(barrier.peers[t], self.packet('NGBLFO', 1, self.token, t, slot, rid, length, base, bits))
               for t in sorted(self.present(barrier)) if t != slot and t not in self.holders.get(rid, ()) and t in barrier.peers]
        self.counts['forwards'] += len(out)
        return out+self.finish(barrier, rid)

    def finish(self, barrier, rid):
        """A record whose chunks are all here becomes whole when its SHA-256 is its name (else dropped: sent again)."""
        r = self.records.get(rid)
        if r is None or r.whole is not None or len(r.parts) < r.chunks:
            return self.ok_out(barrier, rid)
        whole = b''.join(r.parts[i] for i in range(r.chunks))
        if hashlib.sha256(whole).hexdigest()[:32] != rid:
            self.counts['bad'] += 1
            self.bytes -= r.length
            del self.records[rid]
            self.holders.pop(rid, None)
            return []
        r.whole, r.parts, r.came = whole, {}, self.now
        return self.ok_out(barrier, rid)

    def standing(self, present):
        """The records everything waits for: of each sender the oldest one somebody lacks and the piece with the lowest number
        (a sector owner's words go in the order of its pieces, and a short piece overtakes a long one on its way here)."""
        first = {}
        for rid, r in self.records.items():
            if r.whole is None or present <= self.holders.get(rid, set()):
                continue
            number = PIECE_HEAD.unpack(r.whole[:PIECE_HEAD.size])[2] if r.whole[:len(PIECE)] == PIECE and \
                len(r.whole) >= PIECE_HEAD.size else None
            for s in self.askers.get(rid, ()):
                for key, at in (((s, 'came'), r.order), ((s, 'number'), number)):
                    if at is not None and (key not in first or at < first[key][0]):
                        first[key] = at, rid
        return {rid for _, rid in first.values()}

    def again_first(self, barrier, now):
        """The records everything waits for go again after one patience each time, before all that waits to go: the others' wait
        grows, so that a full line is not made fuller, but this one's is everybody's. MEASURED (the owner's game, 1 January): one
        piece stood 1,509 steps while 90 later ones went through."""
        present = self.present(barrier)
        for rid in sorted(self.standing(present), key=lambda i: self.records[i].order, reverse=True):
            r = self.records[rid]
            again = [t for t in present & set(self.hello)-self.holders.get(rid, set())
                     if t in r.sent and now-r.sent[t] >= self.patience(barrier, t, now)]
            self.count_late(barrier, rid, set(again), now)
            for t in sorted(again, reverse=True):
                is_whole = t not in self.raw or (r.again.get(t, 0) and r.chunks <= WHOLE_AGAIN)
                last = 0 if is_whole else (r.chunks-1)//RUN*RUN
                self.put_first([(t, rid, i) for i in range(last, r.chunks)])
                r.again[t] = r.again.get(t, 0)+1
                r.sent[t] = now
                self.counts['firsts'] += 1

    def count_late(self, barrier, rid, lack, now):
        """The answer of one of those who lack it and were sent it as it came is late: its sender hears that (NGBLGO)."""
        r = self.records[rid]
        if any(now-r.came >= self.patience(barrier, t, now) for t in lack & r.to):
            origin = min(self.askers.get(rid) or {0})
            self.late[origin] = self.late.get(origin, 0)+1

    def put_first(self, chunks):
        """These go before all that waits to go."""
        new = [c for c in chunks if c not in self.queued]
        self.queue[:0] = new
        self.queued.update(new)
        return len(new)

    def patience(self, barrier, slot, now):
        """s an answer of a client may take before it counts as lost: on a long or full line it is only late."""
        return max(ANSWER_S, 0.1+1.5*self.trip(barrier, slot, now)/1000.0)

    @staticmethod
    def trip(barrier, slot, now):
        """ms the round trip to a client takes now: the longest of the last second, or as long as its next answer is late."""
        trips = getattr(getattr(barrier, 'rtt', None), 'samples', {}).get(slot)
        if not trips:
            return 0.0
        last = list(trips)[-8:]
        late = (now-last[-1][0]-TRIP_S)*1000.0
        return min(TRIP_MOST_MS, max([late, last[-1][1]]+[trip for at, trip, _ in last if now-at <= 1.0]))

    # ---- the loop ---------------------------------------------------------------------------------------------------------
    def due(self, barrier, now):
        """Every relay loop turn: every SWEEP_S, each present slot that said NGBLHI and lacks a whole record gets its chunks
        (a joiner, a restarted gate, a lost forward), later each time; at most SEND_MAX datagrams at once, one per SEND_S."""
        if not self.on:
            return []
        self.now = now
        if self.is_first and now >= self.next_first:
            self.next_first = now+FIRST_SWEEP_S
            self.again_first(barrier, now)
        if now >= self.next_sweep:
            self.next_sweep = now+SWEEP_S
            present = self.present(barrier)
            for rid, r in sorted(self.records.items(), key=lambda item: item[1].order):
                piece = r.whole is not None and r.whole[:len(PIECE)] == PIECE
                tries = r.swept if piece else r.swept-PLAN_SWEEPS
                if r.whole is None:
                    continue
                if piece and now-max(r.sent.values(), default=r.came) > PIECE_KEEP_S and present <= self.holders.get(rid, set()):
                    self.forget(rid)
                    continue
                lack = present & set(self.hello)-self.holders.get(rid, set())
                lack = {t for t in lack if now-r.sent.get(t, float('-inf')) >= (self.trip(barrier, t, now)/1000.0 if tries < 0 else
                                                          self.patience(barrier, t, now)*2**min(tries, AGAIN_MOST))}
                self.count_late(barrier, rid, lack, now)
                r.swept += bool(lack)
                for t in sorted(lack):
                    r.again[t] = r.again.get(t, 0)+(t in r.sent)
                    last = (r.chunks-1)//RUN*RUN if t in self.raw and t in r.sent else 0
                    for index in range(last, r.chunks):
                        if (t, rid, index) not in self.queued:
                            self.queued.add((t, rid, index))
                            self.queue.append((t, rid, index))
        self.write_down(barrier, now)
        out = []
        if now >= self.next_gaps:
            self.next_gaps = now+GAP_S/2
            out = self.gaps(barrier, now)
        self.pushed = max(self.pushed, now-SEND_MAX*SEND_S)
        while self.queue and self.pushed+SEND_S <= now:
            t, rid, index = self.queue.pop(0)
            self.queued.discard((t, rid, index))
            if rid not in self.records or t in self.holders.get(rid, ()):
                continue
            count = 1
            while t in self.raw and count < RUN and self.queue and self.queue[0] == (t, rid, index+count):
                self.queued.discard(self.queue.pop(0))
                count += 1
            origin = min(self.askers.get(rid) or {0})
            sent = self.forward(barrier, rid, index, origin, slots=(t,), count=count)
            self.counts['pushes'] += len(sent)
            self.pushed += SEND_S*len(sent)
            out += sent
        return out

    def take_notices(self):
        out, self.notices = self.notices, []
        return out

    def report(self):
        return {'on': self.on, 'records': len(self.records), 'bytes': self.bytes, 'raw': sorted(self.raw), 'late': dict(self.late),
                **self.counts}
