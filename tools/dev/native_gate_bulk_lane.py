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
A present slot: one the barrier still has (active()) and whose report address it knows (peers). The lane is on once every present
slot said NGBLHI from its report address; a session with a client that never says it (an older gate) never turns it on, and its
batches go as in-input parts as before."""
import hashlib

CHUNK = 512                    # record bytes a datagram carries (1,024 hex)
DATAGRAM_MAX = 1200            # no IP fragmentation on any path
RECORD_MAX = 520*1024          # the build batch cap (512 KB) and its check
STORE_MAX = 64 << 20           # bytes the relay keeps in all; the oldest records everybody holds go first
SWEEP_S = 0.5                  # how often slots missing a whole record get its chunks again
SEND_MAX = 64                  # datagrams one due() call sends (the rest the next loop turn)
HEX = frozenset('0123456789abcdef')


def canonical(text):
    return text.isdigit() and (text == '0' or text[0] != '0') and len(text) <= 19


class Record:
    __slots__ = ('length', 'chunks', 'parts', 'whole', 'order')

    def __init__(self, length, order):
        self.length, self.order = length, order
        self.chunks = (length+CHUNK-1)//CHUNK
        self.parts, self.whole = {}, None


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
        self.counts = dict.fromkeys(('hellos', 'chunks', 'forwards', 'offers', 'needs', 'acks', 'oks', 'pushes', 'bad',
                                     'evicted', 'refused', 'records', 'rebases'), 0)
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

    def forward(self, barrier, rid, index, origin, slots=None):
        r = self.records[rid]
        data = r.parts.get(index) if r.whole is None else r.whole[index*CHUNK:(index+1)*CHUNK]
        if data is None:
            return []
        hexed = data.hex()
        out = []
        for t in sorted(self.present(barrier) if slots is None else slots):
            if t == origin or t in self.holders.get(rid, ()) or t not in barrier.peers:
                continue
            out.append((barrier.peers[t], self.packet('NGBLF', 1, self.token, t, origin, rid, r.length, index, hexed)))
            self.counts['forwards'] += 1
        return out

    def room(self, barrier, length):
        """Evict the oldest whole records every present slot holds until length more bytes fit; False when they cannot."""
        present = self.present(barrier)
        while self.bytes+length > STORE_MAX:
            done = [(r.order, rid) for rid, r in self.records.items()
                    if r.whole is not None and present <= self.holders.get(rid, set())]
            if not done:
                return False
            _, rid = min(done)
            self.bytes -= self.records.pop(rid).length
            self.holders.pop(rid, None)
            self.askers.pop(rid, None)
            self.counts['evicted'] += 1
        return True

    # ---- datagrams ----------------------------------------------------------------------------------------------------
    def receive(self, data, address, barrier, now):
        """One NGBL* datagram from a client: the replies [(address, bytes)]."""
        if len(data) > DATAGRAM_MAX:
            self.counts['bad'] += 1
            return []
        try:
            f = data.decode('ascii').split('|')
        except UnicodeError:
            return []
        if len(f) < 5 or f[1] != '1' or f[2] != self.token or not canonical(f[3]):
            return []
        slot = int(f[3])
        if slot not in barrier.active() or barrier.peers.get(slot) != address:
            return []   # only from the slot's report address
        kind = f[0]
        if kind == 'NGBLHI' and len(f) == 5 and len(f[4]) == 16 and set(f[4]) <= HEX:
            return self.hi(barrier, slot, f[4], now)
        if not self.on:
            return []
        if len(f) < 5 or len(f[4]) != 32 or not set(f[4]) <= HEX:
            self.counts['bad'] += 1
            return []
        rid = f[4]
        if kind == 'NGBL' and len(f) == 8:
            return self.chunk(barrier, slot, rid, f[5], f[6], f[7])
        if kind == 'NGBLO' and len(f) == 6 and canonical(f[5]):
            return self.offer(barrier, slot, rid, int(f[5]))
        if kind == 'NGBLO' and len(f) == 8 and canonical(f[5]) and len(f[6]) == 32 and set(f[6]) <= HEX:
            return self.rebase(barrier, slot, rid, int(f[5]), f[6], f[7])
        if kind == 'NGBLACK' and len(f) == 5:
            if rid in self.records and self.records[rid].whole is not None:
                self.counts['acks'] += 1
                self.holders.setdefault(rid, set()).add(slot)
                return self.ok_out(barrier, rid)
            return []
        self.counts['bad'] += 1
        return []

    def hi(self, barrier, slot, nonce, now):
        self.counts['hellos'] += 1
        if self.hello.get(slot) != nonce:   # a new gate on this slot: it holds nothing yet
            self.hello[slot] = nonce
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

    def chunk(self, barrier, slot, rid, length, index, hexed):
        if not canonical(length) or not canonical(index) or not 0 < int(length) <= RECORD_MAX:
            self.counts['bad'] += 1
            return []
        length, index = int(length), int(index)
        r = self.records.get(rid)
        if r is not None and r.length != length:
            self.counts['bad'] += 1
            return []
        want = min(CHUNK, length-index*CHUNK)
        if want <= 0 or len(hexed) != 2*want or not set(hexed) <= HEX:
            self.counts['bad'] += 1
            return []
        self.counts['chunks'] += 1
        self.askers.setdefault(rid, set()).add(slot)
        self.holders.setdefault(rid, set()).add(slot)   # its own record: the sender holds it whole
        if r is None:
            if not self.room(barrier, length):
                self.counts['refused'] += 1
                return []
            self.order += 1
            r = self.records[rid] = Record(length, self.order)
            self.bytes += length
            self.counts['records'] += 1
        if r.whole is None:
            r.parts[index] = bytes.fromhex(hexed)
        out = self.forward(barrier, rid, index, slot)
        return out+self.finish(barrier, rid)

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
            self.next_sweep = 0.0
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
            r = self.records[rid] = Record(length, self.order)
            self.bytes += length
            self.counts['records'] += 1
        self.counts['rebases'] += 1
        self.askers.setdefault(rid, set()).add(slot)
        self.holders.setdefault(rid, set()).add(slot)
        same = bytes.fromhex(bits)
        for i in range(chunks):
            if same[i//8] >> (i % 8) & 1:
                r.parts.setdefault(i, b.whole[i*CHUNK:(i+1)*CHUNK])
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
        r.whole, r.parts = whole, {}
        return self.ok_out(barrier, rid)

    # ---- the loop ---------------------------------------------------------------------------------------------------------
    def due(self, barrier, now):
        """Every relay loop turn: every SWEEP_S, each present slot that said NGBLHI and lacks a whole record gets its chunks
        (a joiner, a restarted gate, a lost forward); at most SEND_MAX datagrams a turn."""
        if not self.on:
            return []
        if now >= self.next_sweep:
            self.next_sweep = now+SWEEP_S
            present = self.present(barrier)
            for rid, r in sorted(self.records.items(), key=lambda item: item[1].order):
                if r.whole is None:
                    continue
                for t in sorted(present & set(self.hello)-self.holders.get(rid, set())):
                    for index in range(r.chunks):
                        if (t, rid, index) not in self.queued:
                            self.queued.add((t, rid, index))
                            self.queue.append((t, rid, index))
        out = []
        while self.queue and len(out) < SEND_MAX:
            t, rid, index = self.queue.pop(0)
            self.queued.discard((t, rid, index))
            if rid not in self.records or t in self.holders.get(rid, ()):
                continue
            origin = min(self.askers.get(rid) or {0})
            sent = self.forward(barrier, rid, index, origin, slots=(t,))
            self.counts['pushes'] += len(sent)
            out += sent
        return out

    def take_notices(self):
        out, self.notices = self.notices, []
        return out

    def report(self):
        return {'on': self.on, 'records': len(self.records), 'bytes': self.bytes, **self.counts}
