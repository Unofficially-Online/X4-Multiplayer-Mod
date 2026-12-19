"""Peer-to-peer input paths (protocol 5 extension 3, docs/LOCKSTEP-NSLOT-WIRE.txt P2P): the relay's part.

Every client opens a second ordinary UDP socket (its relay socket is connected to the relay, so no other source reaches
it) and says NGP2PHELLO from it to the relay; the relay tells every client the others' address:port as it saw them (and
the LAN candidate each one names) in NGP2PADDR under the session token. The clients punch (NGP2PPING / NGP2PPONG from
that socket), send each proposal direct as well as to the relay (NGDIR: the NGFWD bytes) and report their direct round
trips (NGP2PRTT). The relay stays the one authority: order, permits, the desync check, the journal and late joins are
its; a direct path is only a faster delivery of the same bytes. It sizes the delay from each pair's BEST path
(P2pBook.best_ms: half the direct round trip where one is fresh, else the path through the relay).

Test only: PairProxy, an emulated direct link with a round trip of its own between two clients on one PC (relay
--p2p-pair-ms 2-3=80): the relay then hands out the proxy's addresses for those pairs and no other candidate.
"""
import collections
import heapq
import select
import socket
import struct
import threading
import time

VERSION = 5
FRESH_S = 3.0          # a pair counts as direct while its newest direct round trip is younger than this
SAMPLES_MIN = 3        # direct round trips a pair needs within the delay rule's window before its direct path counts
ROW_S = 30.0           # the P2P status row at least this often (and at every change of the direct pairs)
COUNTERS = ('direct_first', 'relay_first', 'mismatched', 'refused', 'sent')   # NGP2PRTT's counters, in order
PORT_MAX = 65535
IP_MAX = 0xffffffff


def ip_value(text):
    """A dotted IPv4 address as the host-order integer the wire carries."""
    return struct.unpack('>I', socket.inet_aton(text))[0]


def ip_text(value):
    return socket.inet_ntoa(struct.pack('>I', value))


def loopback(ip):
    return ip.startswith('127.')


def decimal(text, top):
    """A canonical decimal 0..top, else None."""
    if not text.isdigit() or (len(text) > 1 and text[0] == '0'):
        return None
    value = int(text)
    return value if value <= top else None


class P2pBook:
    """The relay's book of the direct paths: each client's candidates, the pairs' direct round trips, the counters."""

    def __init__(self, token, slots, percentile, pairs=None):
        self.token, self.slots, self.percentile = token, tuple(slots), percentile
        self.seen = {}                                      # slot -> ((ip, port) as the relay saw it, (ip, port) LAN or None)
        self.samples = collections.defaultdict(lambda: collections.deque(maxlen=512))   # (i, j) -> (at, low, high) ms
        self.stats = {}                                     # slot -> its newest NGP2PRTT counters
        self.pairs = dict(pairs or {})                      # test only: (i, j) -> emulated round trip ms (PairProxy)
        self.proxy = None                                   # test only: the PairProxy serving self.pairs
        self.hellos = self.refused = 0
        self.row_at, self.row_direct = None, None

    # ---- the wire ---------------------------------------------------------------------------------
    def hello(self, f, address, report_address):
        """NGP2PHELLO|5|<token>|<slot>|<LAN ip>|<LAN port> from the client's P2P socket: kept when it comes from the
        address of the slot's reports (same IP; its port is the P2P socket's). True when the slot's candidates changed."""
        slot = decimal(f[3], 64) if len(f) == 6 else None
        lan_ip, lan_port = (decimal(f[4], IP_MAX), decimal(f[5], PORT_MAX)) if len(f) == 6 else (None, None)
        if slot not in self.slots or lan_ip is None or lan_port is None or report_address is None or report_address[0] != address[0]:
            self.refused += 1
            return False
        self.hellos += 1
        lan = (ip_text(lan_ip), lan_port) if lan_ip and lan_port else None
        entry = ((address[0], address[1]), lan)
        changed = self.seen.get(slot) != entry
        self.seen[slot] = entry
        if self.proxy is not None:
            self.proxy.set_end(slot, entry[0])
        return changed

    def candidates(self, slot, to, to_address):
        """slot's candidates for client `to`: what the relay saw, then the LAN one; a loopback one only for a client
        whose own reports come over loopback (one PC). With test pairs only the proxy's address, for those pairs."""
        if self.pairs:
            pair = (min(slot, to), max(slot, to))
            address = self.proxy.address_of(pair, slot) if self.proxy is not None and pair in self.pairs else None
            return [address] if address else []
        seen, lan = self.seen.get(slot, (None, None))
        own_loop = loopback(to_address[0])
        out = [a for a in (seen, lan) if a and (own_loop or not loopback(a[0]))]
        return list(dict.fromkeys(out))[:2]

    def addresses(self, to, to_address, active, peers=None):
        """NGP2PADDR|5|<token>|<to>|<n>|<slot>,<ip>,<port>,<ip 2>,<port 2>|...: every other active slot with a
        candidate (ip as the host-order integer; 0,0 when there is no second candidate), only where the other side
        gets one of `to` too (peers: slot -> report address): a one-sided pair would only probe in vain."""
        entries = []
        for s in active:
            if s == to or s not in self.seen or to not in self.seen:
                continue
            found = self.candidates(s, to, to_address)
            back = self.candidates(to, s, peers[s]) if peers and s in peers else found
            if not found or not back:
                continue
            (a, b), (c, d) = found[0], (found[1] if len(found) > 1 else ('0.0.0.0', 0))
            entries.append(f'{s},{ip_value(a)},{b},{ip_value(c)},{d}')
        return '|'.join([f'NGP2PADDR|{VERSION}|{self.token}|{to}|{len(entries)}'] + entries).encode('ascii')

    def rtt_report(self, f, address, report_address, at):
        """NGP2PRTT|5|<token>|<slot>|<direct first>|<relay first>|<mismatched>|<refused>|<sent>|<n>|
        <peer>,<rtt us>,<held us>,<direct 0/1>|...: from the slot's report address. Each new round trip is a sample
        of the pair (the network part lies in [rtt-held, rtt], as for the relay's own pings)."""
        slot = decimal(f[3], 64) if len(f) >= 10 else None
        if slot not in self.slots or report_address != address:
            self.refused += 1
            return
        counts = [decimal(v, 1 << 62) for v in f[4:9]]
        n = decimal(f[9], 64)
        if None in counts or n is None or len(f) != 10+n:
            self.refused += 1
            return
        self.stats[slot] = dict(zip(COUNTERS, counts), at=at, direct=[])
        for item in f[10:]:
            parts = item.split(',')
            if len(parts) != 4:
                continue
            peer, rtt_us, held_us, direct = (decimal(p, 1 << 40) for p in parts)
            if peer not in self.slots or peer == slot or None in (rtt_us, held_us, direct):
                continue
            if direct == 1:
                self.stats[slot]['direct'].append(peer)
            if rtt_us > 0:
                held = min(held_us, rtt_us)/1000.0
                self.samples[(min(slot, peer), max(slot, peer))].append((at, rtt_us/1000.0-held, rtt_us/1000.0))

    # ---- the delay rule ---------------------------------------------------------------------------
    def direct_ms(self, i, j, since, which, fraction, now):
        """Half the pair's direct round trip (p-fraction over the samples since then), or None while the pair has no
        fresh direct path (its newest sample older than FRESH_S, or fewer than SAMPLES_MIN)."""
        rows = [r for r in self.samples.get((min(i, j), max(i, j)), ()) if since is None or r[0] >= since]
        if len(rows) < SAMPLES_MIN or now is None or now-rows[-1][0] > FRESH_S:
            return None
        if which == 'lower':
            values = [low for _, low, _ in rows]
        elif which == 'upper':
            values = [high for _, _, high in rows]
        else:
            values = [(low+high)/2 for _, low, high in rows]
        return self.percentile(values, fraction)/2

    def best_ms(self, i, j, relayed, since, which, fraction, now):
        """The pair's best one-way path: the direct one where it is fresh and shorter, else the one through the relay."""
        direct = self.direct_ms(i, j, since, which, fraction, now)
        return relayed if direct is None else min(relayed, direct)

    # ---- rows -------------------------------------------------------------------------------------
    def row(self, now, active, relayed):
        """NATIVE_GATE P2P pairs=<direct>/<all> <i>-<j>=<direct ms or ->/<relayed ms> ... first=<direct>/<relay>
        mismatched=<n> refused=<n> sent=<n> hellos=<n>: the clients' counters summed (relayed: (i, j) -> ms)."""
        parts, direct = [], 0
        for i in active:
            for j in active:
                if i < j:
                    d = self.direct_ms(i, j, None if now is None else now-10.0, 'mid', .9, now)
                    direct += d is not None
                    r = relayed.get((i, j))
                    parts.append(f'{i}-{j}=' + ('-' if d is None else f'{d:.1f}') + '/' + ('-' if r is None else f'{r:.1f}'))
        total = {c: sum(s.get(c, 0) for s in self.stats.values()) for c in COUNTERS}
        return (f'NATIVE_GATE P2P pairs={direct}/{len(parts)} ' + ' '.join(parts) +
                f' first={total["direct_first"]}/{total["relay_first"]} mismatched={total["mismatched"]} '
                f'refused={total["refused"]+self.refused} sent={total["sent"]} hellos={self.hellos}'), direct

    def due_row(self, now, active, relayed):
        """The row when the direct pairs changed or ROW_S passed, else None."""
        text, direct = self.row(now, active, relayed)
        if self.row_at is not None and direct == self.row_direct and now-self.row_at < ROW_S:
            return None
        self.row_at, self.row_direct = now, direct
        return text

    def summary(self, now, active, relayed):
        text, direct = self.row(now, active, relayed)
        return {'row': text, 'direct_pairs': direct, 'clients': {s: dict(v) for s, v in self.stats.items()},
                'candidates': sorted(self.seen), 'hellos': self.hellos, 'refused': self.refused,
                'test_pairs': {f'{i}-{j}': ms for (i, j), ms in self.pairs.items()} or None}


def parse_pairs(text, clients):
    """--p2p-pair-ms '2-3=80[,...]': (i, j) -> emulated direct round trip in ms (test only)."""
    out = {}
    for item in (i.strip() for i in text.split(',') if i.strip()):
        pair, _, ms = item.partition('=')
        a, _, b = pair.partition('-')
        i, j, value = int(a), int(b), float(ms)
        if not (1 <= i <= clients and 1 <= j <= clients and i != j and 0 <= value <= 2000):
            raise ValueError(item)
        out[(min(i, j), max(i, j))] = value
    return out


class PairProxy(threading.Thread):
    """Test only: per pair (i, j) two loopback sockets, one standing for i toward j and one for j toward i. A datagram
    from j's P2P address reaching i's stand-in leaves j's stand-in for i's P2P address half the pair's round trip later
    (and the other way), so each client sees its peer at the stand-in's address. cut(): every datagram dropped from
    then on (the direct path lost in the middle of a game)."""

    def __init__(self, pairs):
        super().__init__(daemon=True, name='p2p-proxy')
        self.pairs = dict(pairs)
        self.ends = {}                       # slot -> its P2P socket's address (the relay's NGP2PHELLO)
        self.stand = {}                      # (pair, slot) -> socket standing for slot
        for pair in self.pairs:
            for s in pair:
                sock = socket.socket(socket.AF_INET, socket.SOCK_DGRAM)
                sock.bind(('127.0.0.1', 0))
                sock.setblocking(False)
                self.stand[(pair, s)] = sock
        self.cut_at = None
        self.queue, self.seq, self.moved, self.dropped = [], 0, 0, 0
        self.lock = threading.Lock()
        self.running = True

    def address_of(self, pair, slot):
        return self.stand[(pair, slot)].getsockname() if (pair, slot) in self.stand else None

    def set_end(self, slot, address):
        with self.lock:
            self.ends[slot] = address

    def cut(self):
        self.cut_at = time.monotonic()

    def restore(self):
        self.cut_at = None

    def stop(self):
        self.running = False
        if self.is_alive():
            self.join(timeout=1.0)

    def run(self):
        by_socket = {sock: key for key, sock in self.stand.items()}
        try:
            while self.running:
                now = time.monotonic()
                wait = 0.05 if not self.queue else max(0.0, min(0.05, self.queue[0][0]-now))
                readable, _, _ = select.select(list(by_socket), [], [], wait)
                now = time.monotonic()
                for sock in readable:
                    try:
                        data, source = sock.recvfrom(2048)
                    except OSError:
                        continue
                    pair, slot = by_socket[sock]
                    other = pair[1] if slot == pair[0] else pair[0]
                    with self.lock:
                        from_end, to_end = self.ends.get(other), self.ends.get(slot)
                    if self.cut_at is not None or from_end is None or to_end is None or source != from_end:
                        self.dropped += 1
                        continue
                    self.seq += 1
                    heapq.heappush(self.queue, (now+self.pairs[pair]/2000.0, self.seq, self.stand[(pair, other)], data, to_end))
                while self.queue and self.queue[0][0] <= now:
                    _, _, sock, data, to = heapq.heappop(self.queue)
                    if self.cut_at is not None:
                        self.dropped += 1
                        continue
                    try:
                        sock.sendto(data, to)
                        self.moved += 1
                    except OSError:
                        self.dropped += 1
        finally:
            for sock in self.stand.values():
                try:
                    sock.close()
                except OSError:
                    pass
