"""Protocol 5 (opt-in): the relay measures round trips and chooses the input lag (docs/LOCKSTEP-NSLOT-WIRE.txt, ADAPTIVE).

Protocol 4 fixes the permit window k for a session (--lookahead k, native_gate_lookahead = k) and the
input delays that must cover it (pilot >= k+2, orders >= k+1). Protocol 5 keeps that input wire and
lets the relay choose: it pings every client while they wait at tick 0, picks k from the slowest
measured round trip and the target step rate, and announces the plan (k and the pilot delay) in the
first permits, before the first gated step. During a session it can announce agreed changes
('from proposal tick c the input lag is L'), each ahead of every tick it affects, so the input
pipeline stays exact: every sealed proposal is carried by exactly one permit, in order, after it was
sealed and before the tick its input delay names. A client stalled past a bound is reported and,
opt-in, dropped (its later proposals are empty for everyone), instead of halting every client.

Everything here is used only with native_gate_relay.py --adaptive. Protocols 1-4 are unchanged.
"""
import collections
import hmac
import math
import os
import re
import secrets
import struct
import zlib

from native_gate_p2p import P2pBook
from native_gate_relay import Barrier, blob_valid, canonical, LOOKAHEAD_MAX, settled_count, STATE_MAX, step_mismatch, elapsed_real_equal, SYNC_KICKED
from native_gate_tick_rate import KMAX_60HZ, LOOKAHEAD_MAX_120HZ, compute_k_60hz, kmax_for_hz, rate_120hz_enabled, rate_60hz_enabled

VERSION = 5
PILOT_DELAY_MAX = 30     # PILOT_DELAY_MAX in src/native/engine/players/input/pilot_inputs.h
ENTRIES_MAX = 32         # ADAPT_ENTRIES in src/native/engine/core/net/adaptive.h: a schedule whose pilot delay stays
FOLLOW_MAX = 10**6       # ADAPT_EPOCH_MAX: one whose delay follows the step rate (--adaptive-delay)
LOOK = 8                 # ADAPT_LOOK: the entries looked at around a tick
NONCE_MAX = 10**12
# A permit carries every slot's inputs, so with 4 and more players it can pass the 1,472 bytes one packet holds. On a path that
# drops fragments it is then lost every time it is sent again, and the session stands still. Above PART_OVER bytes it goes in
# parts, to clients that said they can join them (NGPARTON); the others get it whole, as before.
PART_TEXT = 1024         # PART_TEXT in src/native/rust/engine/core/net/adaptive/types.rs, ADAPT_PART_TEXT in adaptive/types.h
PARTS_MAX = 4            # ADAPT_PARTS_MAX: 4,096 bytes; the largest permit (8 slots, 240 bytes each) has 3,938
PART_OVER = 1200         # bytes: a permit of at most this many goes whole (it also fits a 1,280-byte tunnel)
PARTS_ADDRESSES = 64     # client addresses remembered; at more, those no slot has now are forgotten (rejoins, joiners)
FORWARD_MAX = 32         # GATE_FORWARD_MAX in src/native/engine/core/net/wire.h: the widest forwarding window k+m
HAVE_RESEND_S = 0.5      # a drop's harvest (P2P): the question again to a client whose answer is not all in
HAVE_MAX = FORWARD_MAX+1+64   # the copies one answer holds at most (haves_answer.rs: the run ring + the copies ring)
PING_EXPIRY = 5.0        # seconds an unanswered ping is remembered
HELD_MAX_US = 10**9      # largest hold a pong may name
HEX = frozenset('0123456789abcdef')
# The delay rule (delay_policy). A pong that waited unread longer than HELD_CAP_MS (a save, a load: the client did not read its
# socket) counts at its lower end plus half of this: the stop is no part of the connection (9 Dec: a desync save stopped both
# clients 2.75 s at step 257; its pongs made a 370 ms path of a 100 ms one and the delay 9 steps for 13 s).
HELD_CAP_MS = 100.0
STILL_S = 0.5            # no delay change while the steps stand still this long: the round trips of a stop say nothing
DELAY_PACE_LOSS = 0.04   # one step less than the p90 path needs, when the median path still allows the rate within this share
# The common load: a slot that has not reached the first step (tick 0) this long after the first client did is dropped
# from tick 0, as a stand-in, and the others play on (the stall drop's 15 s would drop a PC that loads slowly: 9 Dec a
# friend's PC reached tick 0 33 s after the host's). Before, the first step had no drop at all: a joiner that left or
# crashed during its load (it never reports, so its NGLEAVE never counts) held every other player at tick 0 for good
# (row 79, 9 Dec). The host's Remove (kick) drops such a slot at once. It must end well before a waiting client's own
# wait for its first step does (the launcher's native_gate_arm_timeout_ms, 300 s): at 240 s against 240 s the host's
# gate stopped with "relay timeout" one second after this drop (live, 9 Dec); a test holds the two 60 s apart.
LOAD_DROP_S = 200.0
# A slot still loading whose launcher says its X4 lives (NGALIVE within ALIVE_QUIET_S: a slow PC, not a gone one) is
# waited for longer (11 Dec, the owner's game: a 2010 Xeon reached its first step 153 s after the host, 47 s short of
# the drop). The bound must end a minute before a waiting client gives up on its first permit (a test holds it):
# released DLLs before gate.first_wait give up after native_gate_arm_timeout_ms (300 s); a DLL with gate.first_wait
# after native_gate_first_wait_ms (900 s). THE DEFAULT IS 240 s, safe against EVERY released DLL: the lobby server's
# relay runs this file for games of every release, and a relay that waited longer than a client's own wait would end
# the game for everyone instead of dropping the slow one. A host's OWN relay (direct / LAN: every player of its game
# has its release, so its DLL) passes --load-alive-drop-ms (session.OWN_RELAY_LOAD_ALIVE_MS, 840 s). The slow PC itself
# stops at its gate's boot limit (600 s from its gate start). During the load a slot's reports have not named its
# address yet, so its launcher's word is taken by the token alone then.
LOAD_ALIVE_DROP_S = 240.0
# Busy is not gone (9 Dec jb1: the host's X4 held its main loop 22.7 s at step 2 reading 3.1 GB of a cold game folder, the
# 15 s stall drop dropped the HOST and the game ended). A client's pongs come from its main thread (lockstep_adaptive.h
# adapt_datagram), so a hung step and a crashed game are the same silence here. Its launcher knows the difference (its X4
# process lives, its gate has not stopped, its crash note names no crash) and says so every ALIVE_EVERY_S (session.Alive):
#   NGALIVE|5|<token>|<slot>|1   taken by the token (the launcher's own socket: another port, on some lines another address)
#   NGASK|5|<token>|<slot>|<nonce>|....   the same launcher asks whether this slot's reports come: NGSAID (reports_come)
# With busy_drop_ms (relay --stall-busy-ms) a slot whose launcher said so within ALIVE_QUIET_S is dropped only after that
# bound; one whose launcher went quiet (its X4 exited or crashed) after the stall drop's bound as before. With grace_ms
# (relay --stall-grace-ms) a stall that begins within that time after the plan (the first steps after a load touch a lot
# of data) gets the busy bound too for a slot that never said NGALIVE (a launcher of an older release, a blocked port).
# A slot's reports from a new port (move). A player's router can give X4's connection another port in the middle of a game (its
# entry was lost or replaced); in a game over Cloudflare that is another local port here (launcher/turn.py). The relay ties
# a slot to the address of its first report and read nothing from any other, so that player got no permit any more, waited
# and was dropped after the busy bound, without a row. Now the slot moves to the new port when all of this holds:
#   the packet is a report with the session's token from the same IP address, and it carries on the slot's own line: a step
#     the relay has from the slot, equal bit for bit (that PC's own clock is in it, which no other player is told), or a
#     later one (a running client has several on the way; behind Cloudflare the token and the two lines below are the guard);
#   the old port has been silent for MOVE_SILENT_S: a slot whose client is heard cannot be taken over;
#   a ping with a number of its own, sent to the new port alone, came back from there (every released client answers it).
MOVE_SILENT_S = 1.0
MOVE_ASK_S = 0.25        # the ping again while it is unanswered; the same number for MOVE_ASKS_S (a slow path's answer counts)
MOVE_ASKS_S = 5.0
MOVE_ROW_S = 10.0        # a refused port is named at most this often per slot
# A line that is dead on the way to a player only: his gate sends the same report again and again (it waits for the permit) and
# answers no ping. A busy X4 does neither. Said as why=deaf; how long he is waited for is the busy bound, as before.
DEAF_S = 3.0
ALIVE_QUIET_S = 10.0     # five of the launcher's beats missed: its PC is gone, or its connection is
# An X4 that ended is said by its launcher at once (NGALIVE ..|0), so a launcher that went quiet itself is a lost connection
# or a PC that is off. A router that comes back needs 20 s and more: such a slot is waited for twice the stall drop's bound.
SILENT_BOUNDS = 2
# The relay on the host's PC hears nobody but the host while that PC's own connection to the internet is down, and let every
# guest go after 30 s, though their X4s wait for 60 (26 Dec). The host's launcher asks the lobby server then; when that does
# not answer either it says so (--control-file 'ownline'), and this one wait lasts so long. Once somebody is heard again the
# others have the silent bound from there on.
OWN_LINE_S = 75.0


def percentile(values, fraction):
    """Nearest-rank percentile of a non-empty list (p90 of 8 samples is the 8th)."""
    ordered = sorted(values)
    return ordered[max(0, min(len(ordered)-1, math.ceil(fraction*len(ordered))-1))]


def _lead():
    from native_gate_tick_rate import LEAD
    return LEAD


def _start_steps():
    from native_gate_tick_rate import START_STEPS
    return START_STEPS



def permit_parts(packet):
    """NGPART|5|<token>|<slot>|<T>|<part>|<parts>|<bytes>|<crc32>|<text>: `packet` (one permit) cut every PART_TEXT bytes. The client
    joins the text and reads it as the permit it is; the checksum of the whole keeps parts of two texts apart."""
    kind, version, token, slot, tick, _ = packet.split(b'|', 5)
    count = -(-len(packet)//PART_TEXT)
    if kind != b'NGGO' or count > PARTS_MAX:
        raise ValueError(f'not a permit of at most {PARTS_MAX} parts: {len(packet)} bytes')
    check = zlib.crc32(packet)
    return tuple(b'NGPART|%s|%s|%s|%s|%d|%d|%d|%08x|' % (version, token, slot, tick, part, count, len(packet), check)
                 + packet[part*PART_TEXT:(part+1)*PART_TEXT] for part in range(count))

class Schedule:
    """The agreed input lag per proposal tick: entries (start, lag, pilot); entry 1 is the plan (start 0).

    A proposal sealed with tick c is applied at tick c+lag(c) on every client. An entry with a larger
    lag leaves the permits between the previous apply tick and start+lag without inputs (gap permits).
    One with a smaller lag by d makes the d ticks before start quiet: every client seals the empty
    proposal there and no permit carries them. Over the other ticks the apply tick rises by exactly one
    per tick, so nothing is lost, duplicated or applied before it was sealed; a gap only adds ticks.
    pilot is the pilot record delay (record captured at c applies at c+pilot, staged one tick before),
    so lag <= pilot-1 always; with early (every client applies records in the step they arrive in,
    src/native/engine/players/input/pilot_early.h) lag <= pilot. With follow (--adaptive-delay) pilot is the lag in every entry: the
    delay changes with it (the module's header, "follows").
    """
    def __init__(self, entries=(), early=False):
        self.early, self.follow = bool(early), False
        self.entries = []
        for entry in entries:
            self.add(*entry)

    def __len__(self):
        return len(self.entries)

    def valid(self, start, lag, pilot, kmax=LOOKAHEAD_MAX):
        """Whether (start, lag, pilot) may follow the current entries."""
        if not all(type(v) is int for v in (start, lag, pilot)) or not 1 <= lag <= kmax+1 or not lag+(0 if self.early else 1) <= pilot <= PILOT_DELAY_MAX:
            return False
        if not self.entries:
            return start == 0
        if self.follow:
            if len(self.entries) >= FOLLOW_MAX or pilot != lag:
                return False
        elif len(self.entries) >= ENTRIES_MAX or pilot != self.entries[0][2]:
            return False                      # the pilot delay is the plan's (core/net/adaptive.h: ADAPT_STOP_PILOT)
        previous = self.entries[-1]
        return lag != previous[1] and start-max(0, previous[1]-lag) > previous[0]

    def add(self, start, lag, pilot, kmax=LOOKAHEAD_MAX):
        if not self.valid(start, lag, pilot, kmax):
            raise ValueError(f'schedule entry refused: {(start, lag, pilot)} after {self.entries}')
        self.entries.append((start, lag, pilot))

    def first_affected(self, index):
        """Earliest proposal tick entry index (0-based) changes: its start, or its first quiet tick."""
        start, lag, _ = self.entries[index]
        return start-max(0, self.entries[index-1][1]-lag) if index else 0

    def entry_at(self, c):
        """Index of the entry governing proposal tick c (the last one starting at or before c)."""
        for i in range(len(self.entries)-1, 0, -1):
            if self.entries[i][0] <= c:
                return i
        return 0

    def lag(self, c):
        return self.entries[self.entry_at(c)][1]

    def quiet(self, c):
        at = self.entry_at(c) if self.entries else 0
        for i in range(at+1, min(at+1+LOOK, len(self.entries))):
            start, lag, _ = self.entries[i]
            if start-max(0, self.entries[i-1][1]-lag) <= c < start:
                return True
        return False

    def apply(self, c):
        return c+self.lag(c)

    def next_source(self, c):
        """The first non-quiet proposal tick after c."""
        c += 1
        while self.quiet(c):
            c += 1
        return c

    def text(self, index):
        start, lag, pilot = self.entries[index]
        return f'{start}:{lag}:{pilot}'


class RoundTrips:
    """Ping/pong round trips per slot (ms), time-stamped, for the plan and the session policy.

    A client answers a ping when it next reads its socket: at once while it waits for a permit, else
    after the frame it is running. Its pong names how long the ping can have been waiting (held: the
    time since it last found the socket empty, 0 when it was blocked in a receive), so the network round
    trip lies in [measured-held, measured]. Samples keep both ends; 'mid' is the middle of the range; 'net' is the middle
    too, except for a pong held longer than HELD_CAP_MS (a stop of the client, not of the connection): its lower end plus
    half of that cap.
    """
    WHICH = {'lower': 1, 'upper': 2}

    def __init__(self, slots):
        self.samples = {s: collections.deque(maxlen=512) for s in slots}

    def add(self, slot, at, measured, held=0.0):
        held = min(held, measured)
        self.samples[slot].append((at, measured-held, measured))

    def count(self, slot, since=None):
        return sum(1 for sample in self.samples[slot] if since is None or sample[0] >= since)

    def values(self, slot, since=None, which='mid'):
        rows = [sample for sample in self.samples[slot] if since is None or sample[0] >= since]
        if which == 'mid':
            return [(low+high)/2 for _, low, high in rows]
        if which == 'net':
            return [low+min(high-low, HELD_CAP_MS)/2 for _, low, high in rows]
        return [row[self.WHICH[which]] for row in rows]

    def summary(self, slot, since=None):
        values = self.values(slot, since)
        if not values:
            return {'n': 0}
        return {'n': len(values), 'min': round(min(values), 3), 'p50': round(percentile(values, .5), 3),
                'p90': round(percentile(values, .9), 3), 'max': round(max(values), 3),
                'p90_lower': round(percentile(self.values(slot, since, 'lower'), .9), 3),
                'p90_upper': round(percentile(self.values(slot, since, 'upper'), .9), 3)}


class LineLoss:
    """Which slot's line to the relay loses packets, and how many older reports a new one takes along on it.

    Every report takes the one before it along. When both packets are lost, everybody waits for the 100 ms repeat: a line that
    loses 10 % took 15 % of the steps a second (26 Dec, a game with that loss set). One group of players in seven has such a
    line, the others lose nothing (their relays' journals). So only while a line loses, its reports take CARRY older ones along,
    both ways: the client is told (NGCARRY, beside the pings), and the relay does the same with what it passes on to it.

    Two signs. reports: one that came behind the next one came as the copy the next one carries; when its own packet has not
    come JUDGE_S later either, it was lost (a line that only shuffles packets loses nothing: its own packet comes too).
    pings: one without an answer while a newer one has its answer (a PC that stands still answers them all late)."""
    CARRY = 3
    BUCKET_S = 5.0
    ON_S, OFF_S = 20.0, 60.0              # looked at: the last 20 s to begin, the last 60 s to end
    ON_UP, ON_PINGS = 0.01, 0.03          # begins at such a share lost ...
    LEAST_UP, LEAST_PINGS = 6, 4          # ... and at least so many: a hiccup in a game's first steps is no losing line
    OFF_UP, OFF_PINGS = 0.003, 0.01
    SAY_OFF_S = 10.0                      # how long an end is repeated beside the pings
    JUDGE_S = 0.15                        # how long a report's own packet may take longer than the copy of it

    def __init__(self):
        self.buckets, self.on, self.said_off = {}, set(), {}
        self.answered = {}                # slot -> its newest answered ping
        self.got = {}                     # slot -> {step: [how often its report came, behind the next one, when]}, the newest
        self.follows, self.carries = {}, set()   # the share of its reports that came CARRY times; the slots whose client so
                                          # shows that it follows the word (one of an older release does not)
        self.next_look = 0.0
        self.packets = self.bytes = 0     # what the relay itself sent more
        self.begun = 0

    def bucket(self, slot, now):
        rows, start = self.buckets.setdefault(slot, collections.deque()), now//self.BUCKET_S*self.BUCKET_S
        if not rows or rows[-1][0] != start:
            rows.append([start, 0, 0, 0, 0])   # its start, reports, those lost, pings, those lost
            while rows[0][0] < start-self.OFF_S:
                rows.popleft()
        return rows[-1]

    def report(self, slot, tick, first, newest, now):
        """Every report as it comes. first: the step's first; newest: the slot's newest step before it."""
        got = self.got.setdefault(slot, {})
        if first:
            got[tick] = [1, tick < newest, now]
        elif tick in got:
            got[tick][0] += 1
        while got:
            old = next(iter(got))
            times, behind, came = got[old]
            if now-came <= self.JUDGE_S or newest <= old+self.CARRY:   # its last copy comes CARRY steps later
                break
            del got[old]
            self.count(slot, now, behind and times < 2+(self.CARRY-1 if slot in self.carries else 0))
            if slot in self.on:            # a client that waits sends a report again too, so not by one report alone
                share = self.follows[slot] = .98*self.follows.get(slot, 0.0)+.02*(times >= self.CARRY)
                (self.carries.add if share > .6 else self.carries.discard)(slot)

    def only_a_copy(self, slot, tick):
        """This report is a copy that is sent only because the slot's line loses: the clients with a good line do without."""
        return slot in self.carries and 2 < self.got.get(slot, {}).get(tick, (0,))[0] <= 1+self.CARRY

    def count(self, slot, now, lost):
        row = self.bucket(slot, now)
        row[1] += 1
        row[2] += bool(lost)

    def pong(self, slot, nonce, now):
        self.answered[slot] = max(nonce, self.answered.get(slot, 0))
        self.bucket(slot, now)[3] += 1

    def expired(self, slot, nonce, now):
        if nonce < self.answered.get(slot, 0):
            row = self.bucket(slot, now)
            row[3] += 1
            row[4] += 1

    def shares(self, slot, now, seconds):
        rows = [r for r in self.buckets.get(slot, ()) if r[0] >= now-seconds]
        reports, lost, pings, gone = (sum(r[k] for r in rows) for k in range(1, 5))
        return reports, lost, pings, gone

    def look(self, now):
        """Once a second: the slots that change, each (slot, on, reports, lost, pings, lost)."""
        if now < self.next_look:
            return []
        self.next_look, out = now+1.0, []
        for slot in sorted(self.buckets):
            reports, lost, pings, gone = found = self.shares(slot, now, self.OFF_S if slot in self.on else self.ON_S)
            if slot not in self.on:
                if (lost >= self.LEAST_UP and lost >= self.ON_UP*reports) or (gone >= self.LEAST_PINGS and gone >= self.ON_PINGS*pings):
                    self.on.add(slot)
                    self.said_off.pop(slot, None)
                    self.begun += 1
                    out.append((slot, 1, *found))
            elif lost <= self.OFF_UP*reports and gone <= self.OFF_PINGS*pings:
                self.on.discard(slot)
                self.carries.discard(slot)
                self.follows.pop(slot, None)
                self.said_off[slot] = now+self.SAY_OFF_S
                out.append((slot, 0, *found))
        return out

    def told(self, slot, now):
        """What the slot's client hears beside this ping: a number, or None: a line that never lost anything hears nothing."""
        if slot in self.on:
            return self.CARRY
        return 1 if now < self.said_off.get(slot, 0.0) else None


class AdaptiveBarrier(Barrier):
    """Protocol 5 relay: the protocol 4 checks with a schedule-driven window, pings, plan and stall bound."""

    def __init__(self, token, ticks=120, hold_tick=10, hold_seconds=3, compare=True, relative_real=False, observe=False,
                 clients=2, remote=False, kmax=4, kmin=1, tick_hz=60, target_hz=None, samples=8, margin_ms=10.0,
                 measure_seconds=5.0, measure_ping_ms=20.0, session_ping_ms=200.0, changes=False, decrease=False,
                 headroom=0, interval_seconds=2.0, settle=3, stall_report_ms=1000.0, stall_drop_ms=0.0, slack=0,
                 pilot_max=PILOT_DELAY_MAX, raise_settle=1, forward=False, forward_max=FORWARD_MAX, early=False, delay=False,
                 stand_in=(), delay_pace_loss=None, busy_drop_ms=0.0, grace_ms=0.0,
                 load_alive_drop_ms=LOAD_ALIVE_DROP_S*1000.0, p2p=False, p2p_pairs=None, rate_60hz=None,
                 rate_120hz=None):
        self.rate_120hz = rate_120hz_enabled() if rate_120hz is None else bool(rate_120hz)
        self.rate_60hz = True if self.rate_120hz else (rate_60hz_enabled() if rate_60hz is None else bool(rate_60hz))
        kmax_limit = LOOKAHEAD_MAX_120HZ if self.rate_120hz else (KMAX_60HZ if self.rate_60hz else LOOKAHEAD_MAX)
        if type(kmax) is not int or not 1 <= kmax <= kmax_limit:
            raise ValueError(f'adaptive window maximum must be 1..{kmax_limit}')
        if type(kmin) is not int or not 1 <= kmin <= kmax:
            raise ValueError('adaptive window minimum must be 1..maximum')
        if type(headroom) is not int or headroom < 0 or kmax+2+headroom > PILOT_DELAY_MAX:
            raise ValueError('adaptive headroom must keep the pilot delay within 30')
        if type(slack) is not int or slack < 0 or type(pilot_max) is not int or not 3 <= pilot_max <= PILOT_DELAY_MAX:
            raise ValueError('adaptive slack must be >= 0 and the pilot maximum 3..30')
        if type(samples) is not int or not 2 <= samples <= 256:
            raise ValueError('adaptive samples must be 2..256')
        if decrease and not changes:
            raise ValueError('adaptive decreases need adaptive changes')
        for name, value in (('margin', margin_ms), ('measure', measure_seconds), ('ping', measure_ping_ms), ('ping', session_ping_ms),
                            ('interval', interval_seconds), ('stall report', stall_report_ms), ('stall drop', stall_drop_ms),
                            ('stall busy', busy_drop_ms), ('stall grace', grace_ms), ('load alive drop', load_alive_drop_ms)):
            if not isinstance(value, (int, float)) or not math.isfinite(value) or value < 0:
                raise ValueError(f'adaptive {name} must be a finite non-negative number')
        if min(measure_ping_ms, session_ping_ms) < 1 or interval_seconds <= 0 or measure_seconds <= 0:
            raise ValueError('adaptive ping intervals, measure time and policy interval must be positive')
        if stall_drop_ms and stall_drop_ms < stall_report_ms:
            raise ValueError('the stall drop bound must not be below the stall report bound')
        super().__init__(token, ticks, hold_tick, hold_seconds, compare=compare, relative_real=relative_real, observe=observe,
                         clients=clients, remote=remote, lookahead=kmax, tick_hz=tick_hz, lookahead_max=kmax_limit,
                         rate_120hz=self.rate_120hz)
        self.kmin, self.kmax = kmin, kmax
        self.report_latest_split = os.environ.get('X4LS_SYNC_NEWEST_SPLIT') != '0'
        self.frame_ms = 1000.0/tick_hz
        self.target_explicit = target_hz is not None   # without --adaptive-target-hz the target follows the step rate
        self.target_hz = target_hz or tick_hz
        if not isinstance(self.target_hz, (int, float)) or not 0 < self.target_hz <= tick_hz:
            raise ValueError('adaptive target rate must be 0 < target <= tick rate')
        self.samples_needed, self.margin_ms, self.measure_seconds = samples, float(margin_ms), float(measure_seconds)
        self.measure_ping, self.session_ping = measure_ping_ms/1000.0, session_ping_ms/1000.0
        self.changes, self.decrease, self.headroom = changes, decrease, headroom
        self.slack, self.pilot_max = slack, pilot_max
        # Forwarding (extension 2, docs/LOCKSTEP-NSLOT-WIRE.txt FORWARDING): every report's sealed proposal goes on at once to
        # the other clients (NGFWD); a client runs a tick on them up to forward_window() ticks past its newest permit, so its
        # input lag only covers the players' pair latency through the relay, not its own round trip.
        self.forward, self.forwarded = bool(forward), 0
        # The window W = k+m: 8, or at the plan the widest one every client said it can run (NGFWDON|5|<token>|<slot>|<W>, sent
        # beside the '1' of every release) up to forward_max; the clients hear it beside the pings (NGFWDW). A client waits
        # when it is W steps past the newest tick confirmed by every report, so W steps must cover the slowest round trip.
        # Peer-to-peer input paths (--adaptive-p2p, extension 3; native_gate_p2p.py): the clients also send each proposal
        # direct; the relay tells them each other's candidates and sizes the delay from each pair's best path. Only with
        # forwarding (the direct copies are copies of the same kind); the relay stays the one source of every permit.
        if (p2p or p2p_pairs) and not forward:
            raise ValueError('peer-to-peer paths need forwarding')
        self.p2p = P2pBook(token, self.slots, percentile, p2p_pairs) if p2p or p2p_pairs else None
        self.p2p_now = None                   # the newest relay time seen (the direct paths' freshness)
        self.harvests = {}                    # slot to drop -> its harvest of direct copies (harvest_step, P2P only)
        self.harvested = []                   # each finished harvest: slot, tick, copies, asked, answered, differ
        if type(forward_max) is not int or not LOOKAHEAD_MAX <= forward_max <= FORWARD_MAX:
            raise ValueError(f'the forwarding window must be {LOOKAHEAD_MAX}..{FORWARD_MAX}')
        self.forward_max, self.fwd_total, self.fwd_can = forward_max, LOOKAHEAD_MAX, {}
        self.part_over = PART_OVER            # 0: every permit goes whole (relay --permit-part-bytes)
        self.parts_on = set()                 # addresses whose client joins a permit sent in parts (NGPARTON|5|<token>|<slot>|1)
        self.parts_permits, self.parts_sent = 0, 0   # permits sent in parts, and those parts (PERMIT_PARTS, the report)
        self.whole_large = {}                 # address -> the largest permit it got whole although over the limit
        self.fwd_on = set()                   # slots whose client said it runs on forwarded copies (NGFWDON|5|<token>|<slot>|1 with its tick 0)
        # --adaptive-early: the pilot delay k+1 instead of k+2, when every client said before the plan that it applies records
        # in the step they arrive in (NGEARLY|5|<token>|<slot>|1 with its tick 0 report; players/input/pilot_early.h).
        self.early, self.early_on = bool(early), set()
        # --adaptive-delay: the delay follows the step rate (and the round trips): with --adaptive-early and once every client
        # said it can (NGDELAY, as NGEARLY), a change of the lag is a change of the pilot delay (delay_policy).
        self.delay, self.delay_on = bool(delay), set()
        self.delay_at, self.delay_runs, self.delay_hz, self.delay_from = 0.0, 0, None, None
        # The short delay (relay --adaptive-delay-pace-loss, on by default in the relay's options; None here: off): one step less
        # than the p90 path needs when the median path still lets the steps run at the rate within this share of it.
        if delay_pace_loss is not None and (not isinstance(delay_pace_loss, (int, float)) or not 0 <= delay_pace_loss < 0.2):
            raise ValueError('the delay pace loss must be 0 <= loss < 0.2')
        self.delay_pace_loss = delay_pace_loss
        self.delay_trip, self.delay_typical, self.delay_short = None, 0.0, False   # the newest look's (delay_steps)
        # Hysteresis for raises: k goes up only after raise_settle policy intervals in a row wanted it (one ping
        # wobble is no reason; lowering already waits `settle` intervals and is off with pilot records).
        if type(raise_settle) is not int or not 1 <= raise_settle <= 30:
            raise ValueError('adaptive raise settle must be 1..30 intervals')
        self.raise_settle, self.raise_runs = raise_settle, 0
        self.interval, self.settle = float(interval_seconds), settle
        self.stall_report, self.stall_drop = stall_report_ms/1000.0, stall_drop_ms/1000.0
        # Busy is not gone (ALIVE_QUIET_S): the long bound for a slot whose launcher says its X4 lives, and the first steps' grace.
        self.busy_drop, self.grace = busy_drop_ms/1000.0, grace_ms/1000.0
        self.load_alive_drop = max(LOAD_DROP_S, load_alive_drop_ms/1000.0)   # a live loader at the common load (load_bound)
        self.alive_at = {}                    # slot -> when its launcher last said NGALIVE
        self.busy_waits, self.busy_seen = [], set()  # the waits kept past the stall drop's bound (BUSY notices)
        self.schedule = Schedule()
        self.rtt = RoundTrips(self.slots)
        self.pings = {}                       # nonce -> (slot, sent)
        self.nonce = 0
        self.next_ping = {s: 0.0 for s in self.slots}
        self.heard = {}                       # slot -> when its report address was last heard (a report, a pong)
        self.own_line = None                  # the wait the host's own line is to blame for: {'tick', 'back'} (own_line_word)
        self.ears_from = float('-inf')        # when somebody was heard again after ALIVE_QUIET_S of nobody (mute)
        self.newest = {}                      # slot -> the newest step it reported
        self.moving = {}                      # slot -> the new port being asked: (address, nonce, first asked, last asked)
        self.moves, self.move_said = [], {}   # (slot, step, silent s) of every followed port; slot -> when a refusal was named
        self.repeated, self.answered = {}, {}   # slot -> when a report came again, from any port; when a ping was answered
        self.epochs = {s: 0 for s in self.slots}
        self.dropped = {}                     # slot -> first proposal tick whose blob is empty for everyone
        self.next_permit, self.cursor = 1, 0  # next permit to issue; next non-quiet proposal tick to carry
        self.meta = {}                        # permit T -> (source or None, epoch, mask): identical on every resend
        self.released_by = {}                 # report tick -> permits it released
        self.pruned_gaps = 0                  # permits without a source among those forget() dropped
        self.measure_from = None              # when every tick 0 report was in
        self.plan_at = None
        self.announced = []                   # (epoch, at, released tick, highest permit, start, lag, pilot, rtt)
        self.next_policy, self.lower_runs = None, 0
        self.stalls, self.stall_seen, self.stall_ended = [], set(), set()
        self.kicked = set()                   # slots the host removed (kick): told so with each NGDROP
        # Stand-ins from tick 0 (--stand-in; a continued game without some of its saved players, x4ls play --solo): nobody plays
        # them, so they are dropped from proposal tick 0 before any client reports. Not active: no tick 0 report, no round trip
        # and no load is waited for; every permit from the first one names them in its mask, so every client notes them dropped
        # at proposal tick 0 (core/net/adaptive.h adapt_take -> pilot_drop_note), before the pilot window: their players sit
        # seated and neutral in their parked ships. A report from one of them is answered NGDROP, as for any dropped slot.
        stand_in = sorted(set(stand_in))
        if stand_in and (not set(stand_in) <= set(self.slots) or len(stand_in) >= self.clients):
            raise ValueError('stand-in slots must be slots of the session and leave at least one slot that is played')
        self.stand_in = tuple(stand_in)
        self.dropped.update({s: 0 for s in stand_in})
        self.pongs = self.late_pongs = 0
        self.loss = LineLoss() if self.forward else None   # a line that loses packets (relay: X4MP_LOSS_COPIES=0: None)
        self.stop_sent = False

    # ---- wire -------------------------------------------------------------------------------------
    def active(self, tick=None):
        """Slots still in the session (for tick: those not dropped at or before it)."""
        return tuple(s for s in self.slots if s not in self.dropped or (tick is not None and tick < self.dropped[s]))

    def permitted(self):
        return min(self.limit, self.next_permit-1)

    def forward_window(self):
        """m: how far past its newest permit a forwarding client may run (and report): the rest of the window W (fwd_total)
        above the plan's k (the client's rings hold k+1+m <= W+1 reports). 0 without forwarding or before the plan."""
        if not self.forward or not self.schedule.entries or not set(self.active()) <= self.fwd_on:
            return 0
        return max(0, self.fwd_total-(max(lag for _, lag, _ in self.schedule.entries[-2:])-1))

    def report_window(self):
        """How far past the newest permit a report may come: the forwarding window; with a delay that follows the rate the whole
        of it, as a client may not have heard of the entry that shortens it."""
        m = self.forward_window()
        return self.fwd_total if m and self.schedule.follow else m

    def forward_out(self, slot, tick, blob):
        """NGFWD|5|<token>|<to>|<from>|<tick>|<blob>: slot's sealed proposal of tick for every other client still in the session
        (never a dropped slot's from its drop on: no client may hold what the permits will call empty)."""
        if not self.forward_window() or self.failed or self.done or (slot in self.dropped and tick >= self.dropped[slot]):
            return []
        out = [(self.peers[t], f'NGFWD|5|{self.token}|{t}|{slot}|{tick}|{blob}'.encode('ascii'))
               for t in self.active() if t != slot and t in self.peers]
        self.forwarded += len(out)
        return out

    def forward_older(self, slot, tick):
        """LineLoss: a new report's older ones once more, for the clients whose line loses packets (the one just before it goes
        on as the copy it carries)."""
        if not self.loss or not self.loss.on or slot in self.loss.carries:   # (its own copies go on, below)
            return []
        out = []
        for older in range(tick-2, max(-1, tick-self.loss.CARRY-1), -1):
            row = self.states.get(older, {}).get(slot)
            if row:
                out += self.to_losing(self.forward_out(slot, older, row['blob']))
        self.loss.packets += len(out)
        self.loss.bytes += sum(len(packet) for _, packet in out)
        return out

    def to_losing(self, forwards):
        peers = {self.peers.get(s) for s in self.loss.on}
        return [row for row in forwards if row[0] in peers]

    def receive(self, data, address, now):
        if len(data) > STATE_MAX[3] or (address[0] != '127.0.0.1' and not self.remote):
            return []
        try:
            f = data.decode('ascii').split('|')
            if len(f) < 5 or not hmac.compare_digest(f[2], self.token):
                return []
            if f[0] in ('NGP2PHELLO', 'NGP2PRTT', 'NGP2PHAD') and f[1] == '5':
                return self.p2p_receive(f, address, now)
            if f[0] == 'NGPONG':
                return self.pong(f, address, now)
            if f[0] == 'NGALIVE':
                return self.alive(f, address, now)
            if f[0] == 'NGASK':
                return self.reports_come(f, len(data), address)
            if f[0] == 'NGEXTS':
                return self.note_extensions(f, address)
            if f[0] == 'NGEARLY':
                # NGEARLY|5|<token>|<slot>|1: as NGFWDON.
                if len(f) == 5 and f[1] == '5' and f[4] == '1' and canonical(f[3]) and int(f[3]) in self.slots and self.peers.get(int(f[3])) == address:
                    if not self.schedule.entries:
                        self.early_on.add(int(f[3]))
                return []
            if f[0] == 'NGDELAY':
                if len(f) == 5 and f[1] == '5' and f[4] == '1' and canonical(f[3]) and int(f[3]) in self.slots and self.peers.get(int(f[3])) == address:
                    if not self.schedule.entries:
                        self.delay_on.add(int(f[3]))
                return []
            if f[0] == 'NGLOAD':
                return self.rate_load(data, address, now)
            if f[0] == 'NGLEAVE':
                return self.leave(data, address, now)
            if f[0] == 'NGBUSY':
                return self.busy_note(data, address, now)
            if f[0] == 'NGPARTON':
                # By address, not by slot: a slot's next client (a rejoin, a joiner) may be another version. It comes again with
                # every resend, so a lost one costs one resend.
                if len(f) == 5 and f[1] == '5' and f[4] == '1' and canonical(f[3]) and int(f[3]) in self.slots:
                    if len(self.parts_on) >= PARTS_ADDRESSES:
                        self.parts_on &= set(self.peers.values())
                    self.parts_on.add(address)
                return []
            if f[0] == 'NGFWDON':
                # NGFWDON|5|<token>|<slot>|1 (and |<W>: the widest window it can run): from the slot's report address, before the plan.
                if len(f) == 5 and f[1] == '5' and f[4] != '1' and canonical(f[3]) and canonical(f[4]):
                    if int(f[3]) in self.slots and self.peers.get(int(f[3])) == address and not self.schedule.entries:
                        self.fwd_can[int(f[3])] = int(f[4])
                    return []
                if len(f) == 5 and f[1] == '5' and f[4] == '1' and canonical(f[3]) and int(f[3]) in self.slots and self.peers.get(int(f[3])) == address:
                    if not self.schedule.entries:
                        self.fwd_on.add(int(f[3]))
                return []
            if f[0] != 'NGSTATE' or f[1] not in ('1', '2', '3', '4', '5'):
                return []
            version = int(f[1])
            if version != VERSION:
                # An authenticated, well-formed report of protocols 1-4 at an adaptive relay: old and new
                # transports never mix (as lookahead_mismatch in protocol 4). Stop the session.
                if len(f) != 7+version or not canonical(f[3]) or not canonical(f[4]) or int(f[3]) not in self.slots:
                    return []
                if version == 4 and not canonical(f[9]):
                    return []
                slot = int(f[3])
                if slot in self.peers and self.peers[slot] != address:
                    return []
                self.failed = self.failed or f'lookahead_mismatch_slot_{slot}'
                return [(address, f'NGSTOP|{version}|{self.token}|{slot}|{f[4]}'.encode('ascii'))]
            if len(f) != 11 or f[8] != str(self.clients) or not blob_valid(f[10]) or not all(canonical(v) for v in (f[3], f[4], f[9])):
                return []
            slot, tick, epoch = int(f[3]), int(f[4]), int(f[9])
            if slot not in self.slots or not self.kept_from <= tick <= self.limit or tick > self.permitted()+self.report_window() or epoch > (FOLLOW_MAX if self.schedule.follow else ENTRIES_MAX):
                return []
            if any(len(value) != size or any(c not in HEX for c in value) for value, size in ((f[5], 16), (f[6], 16), (f[7], 64))):
                return []
            game, real = (struct.unpack('>d', bytes.fromhex(value))[0] for value in f[5:7])
            if not math.isfinite(game) or not math.isfinite(real):
                return []
            row = {'game': game, 'real': real, 'digest': f[7], 'blob': f[10], 'epoch': epoch}
            if tick <= self.newest.get(slot, -1):
                self.repeated[slot] = now
            if slot in self.peers and self.peers[slot] != address:
                return self.move(slot, tick, row, address, now)
            self.peers[slot] = address
            self.hear(slot, now)
            self.version = VERSION
            if slot in self.dropped:
                said = [(address, self.sync_text(slot)+SYNC_KICKED)] if slot in self.kicked else []   # the host removed it
                return said+[(address, f'NGDROP|5|{self.token}|{slot}|{self.dropped[slot]}'.encode('ascii'))]
            self.agree(slot, tick, epoch, f[10])
            rows = self.states.setdefault(tick, {})
            first = slot not in rows
            if slot in rows and rows[slot] != row:
                self.failed = self.failed or f'changed_state_while_waiting_tick_{tick}'
            elif slot not in rows:
                rows[slot] = row
            if self.loss:
                self.loss.report(slot, tick, first, self.newest.get(slot, -1), now)
            if first:
                self.newest[slot] = max(self.newest.get(slot, -1), tick)
                self.epochs[slot] = max(self.epochs[slot], epoch)
            self.arrivals.setdefault(tick, now)
            self.slot_arrivals.setdefault(tick, {}).setdefault(slot, now)
            if (slot, tick) in self.stall_seen and (slot, tick) not in self.stall_ended:
                # the slot the others were reported waiting for is here (14 Dec, load99-1: the load's board and the
                # launcher's log could not say when each player finished loading, only who was late after 1 s)
                self.stall_ended.add((slot, tick))
                self.notices.append(f'NATIVE_GATE STALL_END slot={slot} tick={tick} at={self.wall_at()}')
            if self.failed or self.done:
                return [(address, self.packet('NGSTOP', slot, tick))]
            if tick == 0 and self.measure_from is None and len(rows) == len(self.active()):
                self.measure_from = now
            # Forwarding: the proposal goes on at once, again with every resend (the copy that reached a client may be lost).
            forwards = self.forward_out(slot, tick, rows[slot]['blob']) if rows.get(slot) == row else []
            if first:
                forwards += self.forward_older(slot, tick)
            elif self.loss and self.loss.only_a_copy(slot, tick):
                forwards = self.to_losing(forwards)
            if tick <= self.released:
                return forwards+[(address, self.packet('NGGO', slot, permit)) for permit in self.released_by.get(tick, ())]
            return forwards+self.advance(now)
        except (ValueError, UnicodeError, OverflowError, struct.error):
            return []

    def move(self, slot, tick, row, address, now):
        """A report of slot from another address than its reports so far (MOVE_SILENT_S): the ping that asks the new port, or
        nothing. moved() follows it when the answer comes; the client sends its report again until then."""
        old, rows = self.peers[slot], self.states.get(tick, {})
        silent = now-self.heard.get(slot, float('-inf'))
        why = None
        if address[0] != old[0]:
            why = 'other_address'
        elif rows[slot] != row if slot in rows else tick <= self.newest.get(slot, -1):
            why = 'other_report'
        elif silent < MOVE_SILENT_S:
            why = 'old_port_heard'
        if why or self.failed or self.done:
            if why and now-self.move_said.get(slot, float('-inf')) >= MOVE_ROW_S:
                self.move_said[slot] = now
                self.notices.append(f'NATIVE_GATE PORT_REFUSED slot={slot} tick={tick} why={why} at={self.wall_at()}')
            return []
        asked = self.moving.get(slot)
        if asked is None or now-asked[2] >= MOVE_ASKS_S or asked[0] != address and now-asked[3] >= MOVE_SILENT_S:
            asked = (address, secrets.randbelow(NONCE_MAX)+1, now, float('-inf'))
        if asked[0] != address or now-asked[3] < MOVE_ASK_S:
            return []
        self.moving[slot] = asked[:3]+(now,)
        return [(address, f'NGPING|5|{self.token}|{slot}|{asked[1]}'.encode('ascii'))]

    def moved(self, slot, address, now):
        """The new port answered: the slot's reports, permits and pings go by it from now on. No address in the row."""
        self.answered[slot] = now
        silent = now-self.heard.get(slot, now)
        del self.moving[slot]
        if silent < MOVE_SILENT_S or self.failed or self.done:   # the old port was heard again meanwhile
            return
        if self.peers[slot] in self.parts_on:
            self.parts_on.add(address)
        self.peers[slot] = address
        self.hear(slot, now)
        self.moves.append((slot, self.newest.get(slot, -1), round(silent, 3)))
        self.notices.append(f'NATIVE_GATE PORT_MOVED slot={slot} tick={self.newest.get(slot, -1)} silent_ms={silent*1000:.0f} '
                            f'moves={sum(1 for m in self.moves if m[0] == slot)} at={self.wall_at()}')

    def agree(self, slot, tick, epoch, blob):
        """The lockstep contract: a client knows every entry that changes a tick it sealed; quiet ticks are empty."""
        if epoch > len(self.schedule):
            self.failed = self.failed or f'adaptive_epoch_slot_{slot}_tick_{tick}'
            return
        for index in range(epoch, len(self.schedule)):
            if tick >= max(1, self.schedule.first_affected(index)):   # tick 0 is sealed before the plan
                self.failed = self.failed or f'adaptive_unannounced_slot_{slot}_tick_{tick}'
                return
        if blob and self.schedule.entries and self.schedule.quiet(tick):
            self.failed = self.failed or f'adaptive_quiet_input_slot_{slot}_tick_{tick}'

    def pong(self, f, address, now):
        """NGPONG|5|token|slot|nonce|held_us: a ping's answer and how long it may have waited unread (us)."""
        if len(f) != 6 or f[1] != '5' or not all(canonical(v) for v in f[3:6]) or int(f[5]) > HELD_MAX_US:
            return []
        slot, nonce, held = int(f[3]), int(f[4]), int(f[5])/1000.0
        asked = self.moving.get(slot)
        if asked and asked[0] == address and asked[1] == nonce:
            self.moved(slot, address, now)
            return []
        sent = self.pings.pop(nonce, None)
        if not sent or sent[0] != slot or self.peers.get(slot) != address:
            self.late_pongs += 1
            return []
        self.pongs += 1
        self.answered[slot] = now
        if self.loss:
            self.loss.pong(slot, nonce, now)
        self.hear(slot, now)
        self.rtt.add(slot, now, (now-sent[1])*1000.0, held)
        return []

    def alive(self, f, address, now):
        """NGALIVE|5|token|slot|1: the slot's launcher says its X4 lives and its gate has not stopped (ALIVE_QUIET_S).
        NGALIVE|5|token|slot|0: its X4 exited without its gate's stop row (End task, a crash: no NGLEAVE came), so the
        slot counts as left (reason 0) and is dropped as soon as the others wait for it, the host too (HOST_LEFT), not
        after the stall bound. The 1 counts by the token alone: on a line that gives every socket another address the
        launcher's word comes from one, the slot's reports from another. The 0 would drop the slot and every player knows the
        token: only from the IP address of its reports (during the load, before them, by the token). Never answered. A relay
        of an older release ignores the 0."""
        if len(f) != 5 or f[1] != '5' or f[4] not in ('0', '1') or not canonical(f[3]):
            return []
        slot = int(f[3])
        peer = self.peers.get(slot)
        loading = peer is None and self.released < 0 and not self.schedule.entries   # its X4 still loads: no reports yet
        if slot not in self.slots or slot in self.dropped or f[4] == '0' and not (loading or peer is not None and peer[0] == address[0]):
            return []
        if f[4] == '1':
            self.alive_at[slot] = now
        elif slot not in self.left and not self.failed and not self.done:
            self.left[slot] = 0
            self.alive_at.pop(slot, None)
            self.notices.append(f'NATIVE_GATE LEFT slot={slot} reason=0 why=process_gone released={self.released} '
                                f'at={self.wall_at()}')
        return []

    def reports_come(self, f, size, address):
        """NGASK|5|token|slot|nonce|padding: a player's launcher asks whether the slot's reports come here (relayask.py: X4's own
        packets do not leave every PC). NGSAID|5|token|slot|nonce|1 (0: not one yet), never longer than the question, to whom
        asked; nothing of the game hangs on it. An address nobody named gets nothing (Strangers)."""
        if len(f) != 6 or f[1] != '5' or not canonical(f[3]) or int(f[3]) not in self.slots or not canonical(f[4]) or len(f[4]) > 10:
            return []
        said = f'NGSAID|5|{self.token}|{f[3]}|{f[4]}|{int(int(f[3]) in self.peers)}'.encode('ascii')
        return [(address, said)] if len(said) <= size else []

    def packet(self, kind, slot, tick):
        if kind != 'NGGO':
            return f'{kind}|5|{self.token}|{slot}|{tick}'.encode('ascii')
        source, epoch, mask = self.meta[tick]
        if source is None:
            blobs = ['']*self.clients
        else:
            rows = self.states[source]
            blobs = [rows[s]['blob'] if s in rows and not (mask >> (s-1)) & 1 else '' for s in self.slots]
        return (f'NGGO|5|{self.token}|{slot}|{tick}|{"-" if source is None else source}|{epoch}|{self.schedule.text(epoch-1)}|'
                f'{mask:02x}{self.rate_field(tick)}|'+'|'.join(blobs)).encode('ascii')

    def datagrams(self, dest, packet):
        """What goes on the wire for `packet`: a permit too large for one packet in parts, anything else as it is."""
        if not self.part_over or len(packet) <= self.part_over or not packet.startswith(b'NGGO|5|'):
            return (packet,)
        if dest not in self.parts_on:
            if len(packet) > self.whole_large.get(dest, 0):
                if dest not in self.whole_large:
                    self.notices.append(f'NATIVE_GATE PERMIT_WHOLE slot={packet.split(b"|", 4)[3].decode()} bytes={len(packet)} '
                                        'why=client_joins_no_parts')
                self.whole_large[dest] = len(packet)
            return (packet,)
        parts = permit_parts(packet)
        if not self.parts_permits:
            self.notices.append(f'NATIVE_GATE PERMIT_PARTS first slot={packet.split(b"|", 4)[3].decode()} bytes={len(packet)} '
                                f'parts={len(parts)}')
        self.parts_permits += 1
        self.parts_sent += len(parts)
        return parts

    # ---- releases ---------------------------------------------------------------------------------
    def complete(self, tick):
        rows = self.states.get(tick, {})
        return all(s in rows for s in self.active(tick))

    def issue(self, tick, now):
        """Permits released by the reports of tick: up to the apply tick of the next non-quiet source, less one."""
        if self.schedule.quiet(tick):
            return []
        last = min(self.limit, self.schedule.apply(self.schedule.next_source(tick))-1)
        issued = []
        mask = self.meta[self.next_permit-1][2] if self.next_permit > 1 else 0
        while self.next_permit <= last:
            permit = self.next_permit
            if self.schedule.apply(self.cursor) == permit:
                source = self.cursor
                mask = sum(1 << (s-1) for s, d in self.dropped.items() if d <= source)
                self.cursor = self.schedule.next_source(self.cursor)
            else:
                assert self.schedule.apply(self.cursor) > permit, 'a proposal tick would be skipped'
                source = None
            self.meta[permit] = (source, len(self.schedule), mask)
            issued.append(permit)
            self.next_permit += 1
        self.released_by[tick] = issued
        return issued

    def advance(self, now):
        out = []
        while not self.failed and not self.done:
            tick = self.released+1
            if tick > self.limit or not self.complete(tick):
                break
            if tick == 0 and not self.schedule.entries:
                if not self.measured(now):
                    break
                self.plan(now)
                if self.failed:
                    break
            self.check(tick)
            if self.failed or tick == self.limit:
                self.done = not self.failed
                return out+[(self.peers[s], self.packet('NGSTOP', s, tick)) for s in self.active() if s in self.peers]
            if tick == self.hold_tick and now-self.arrivals[tick] < self.hold_seconds:
                break
            self.released = tick
            self.released_at[tick] = now
            out += [(self.peers[s], self.packet('NGGO', s, permit)) for permit in self.issue(tick, now) for s in self.active()]
        return out

    def check(self, tick):
        """Timestep, digest and clock checks of one complete tick among the slots still in the session."""
        # a dropped slot's harvested copies (harvest_finish) carry its proposal only: no state to compare
        slots = [s for s in self.active(tick) if not self.states[tick].get(s, {}).get('harvested')]
        rows, first = self.states[tick], slots[0]
        if self.rate and self.rate_at(tick) != self.tick_hz:   # the dynamic step rate: the window plans at the step's rate
            self.tick_hz = self.rate_at(tick)
            self.frame_ms = 1000.0/self.tick_hz
            if not self.target_explicit:
                self.target_hz = self.tick_hz
        if tick > 0:
            for s in slots:
                if step_mismatch(rows[s], self.states[tick-1][s], self.rate_at(tick), not self.relative_real):
                    self.failed = f'native_dt_mismatch_player_{s}_tick_{tick}'
        differing = [s for s in slots if rows[s]['digest'] != rows[first]['digest']]
        self.note_compared(tick, rows, slots)
        if self.compare and differing:
            self.mismatch_slots[tick] = differing
            if self.observe:
                if tick not in self.mismatches:
                    self.mismatches.append(tick)
                    if self.report_latest_split and not self.diverged:
                        # NGSYNC field 14 times this split. Field 6 still names the session's first difference.
                        self.split_start = tick
                    if not self.diverged or tick-self.last_notice >= 600:
                        extra = ''
                        if len(slots) >= 3:
                            extra = f' active={len(slots)}'
                            by_digest = {}
                            for s in slots:
                                by_digest.setdefault(rows[s]['digest'], []).append(s)
                            host_group = len(by_digest.get(rows[first]['digest'], ()))
                            best_other = max((len(g) for d, g in by_digest.items() if d != rows[first]['digest']), default=0)
                            if best_other > host_group:
                                extra += ' host_outlier=1'
                        self.notices.append(f'NATIVE_GATE DESYNC tick={tick} slots={",".join(map(str, differing))} '
                                            f'first={self.mismatches[0]} mismatches={len(self.mismatches)}{extra}')
                        if getattr(self, 'extensions_mismatch', None):
                            self.notices.append(
                                f"NATIVE_GATE DESYNC_CAUSE tick={tick} kind={self.extensions_mismatch['kind']} "
                                f"reason={self.extensions_mismatch['reason']}")
                        self.last_notice = tick
                    self.diverged = True
            else:
                self.failed = f'battle_state_mismatch_tick_{tick}'
        elif self.compare and self.observe and self.diverged:
            self.diverged = False
            self.notices.append(f'NATIVE_GATE RESYNC tick={tick} mismatches={len(self.mismatches)}')
        real_equal = all(rows[s]['real'] == rows[first]['real'] for s in slots)
        if self.relative_real:
            real_equal = elapsed_real_equal([rows[s]['real'] for s in slots], [self.states[0][s]['real'] for s in slots], tick,
                                            self.rate_at(tick), self.rate_elapsed(tick))
        if not self.failed and (any(rows[s]['game'] != rows[first]['game'] for s in slots) or not real_equal):
            self.failed = f'native_clock_mismatch_tick_{tick}'

    # ---- the dynamic step rate (native_gate_tick_rate.py) ----
    def rate_slots(self):
        return self.active()

    def effective_kmax(self, hz=None):
        """Maximum input-delay window k for step rate `hz`: strictly bounded by `self.lookahead` (`self.kmax`)
        so the relay can never announce `k > lookahead` and deadlock the client barrier."""
        cap = min(self.kmax, self.lookahead)
        if not self.rate_60hz:
            return cap
        return min(cap, kmax_for_hz(self.tick_hz if hz is None else hz, base_kmax=cap, rate_60hz=True, ceiling=cap))

    def rate_net_max(self):
        """The highest rate whose steps window k still covers: (rtt + margin) <= k steps, rtt the slowest p90 at the upper end
        of its samples (forwarding: the slowest pair's path). None before the plan or without samples."""
        if not self.schedule.entries:
            return None
        if self.rate_60hz:
            hi = self.rate_policy.hi if self.rate_policy else self.tick_hz
            k = self.effective_kmax(max(self.tick_hz, hi)) if self.schedule.follow else min(self.lookahead, self.schedule.entries[-1][1]-1)
        else:
            k = self.kmax if self.schedule.follow else self.schedule.entries[-1][1]-1
        pair = self.pair_trip() if self.forward_window() else None
        rtt = pair if pair is not None else self.round_trip(which='upper')
        if rtt is None or rtt+self.margin_ms <= 0:
            return None
        max_hz = 1000.0*k/(rtt+self.margin_ms)
        if self.rate_60hz and k > 1 and rtt > 0:
            # compute_k_60hz needs ceil(rtt_s * hz) + 1 <= k, i.e. hz <= 1000 * (k - 1) / rtt;
            # keep rate_net_max within what `k` (<= self.lookahead) can actually schedule.
            max_hz = min(max_hz, 1000.0*(k-1)/rtt+1e-6)
        return max_hz

    # ---- measurement and plan ---------------------------------------------------------------------
    def measured(self, now):
        if self.measure_from is None:
            return False
        if all(self.rtt.count(s) >= self.samples_needed for s in self.active()):
            return True
        if now-self.measure_from < self.measure_seconds:
            return False
        for s in self.active():
            if self.rtt.count(s) < 2:
                self.failed = self.failed or f'adaptive_unmeasured_slot_{s}'
        return not self.failed

    def round_trip(self, since=None, which='mid', fraction=.9):
        """The slowest client's p90 (fraction) round trip (ms) over the samples since then; None without samples."""
        values = [percentile(v, fraction) for v in (self.rtt.values(s, since, which) for s in self.active()) if v]
        return max(values) if values else None

    def wanted_k(self, rtt):
        if self.rate_60hz:
            cap = self.effective_kmax(self.target_hz)
            return compute_k_60hz(rtt, self.target_hz, kmin=self.kmin, base_kmax=cap, rate_60hz=True, ceiling=cap)
        # A target below the tick rate accepts a longer step: (r+f)/(k+1) <= 1/target.
        target_ms = 1000.0/self.target_hz
        need = max(0.0, (rtt+self.margin_ms+self.frame_ms)/target_ms-1)
        return max(self.kmin, min(self.kmax, math.ceil(need-1e-9)))

    def slack_needed(self, k, upper):
        """The slack only where a raise is likely: the slowest p90 round trip at the upper end of its samples' ranges within
        half a step of what window k covers (3 Dec: a 192 ms plan of k=7 covered 223 ms, every later round trip stayed under
        220, and the slack tick was 33 ms of input delay for nothing). Unknown: needed. Forwarding: never (no raises)."""
        if upper is None:
            return True
        covered = (k+1)*1000.0/self.target_hz-self.margin_ms-self.frame_ms
        return upper > covered-self.frame_ms/2

    def pair_trip(self, since=None, which='mid', fraction=.9):
        """Forwarding: the slowest pair's path, one client's proposal to the relay and on to the other (ms): half of each
        one's p90 (fraction) round trip; with peer-to-peer paths each pair's best path (pair_paths); None without two
        measured clients."""
        pairs = self.pair_paths(since, which, fraction)
        return max(pairs.values()) if pairs else None

    def pair_paths(self, since=None, which='mid', fraction=.9, relayed_only=False):
        """(i, j) -> the pair's one-way path in ms: through the relay half of each one's p90 (fraction) round trip; with
        peer-to-peer paths the direct one instead where it is fresh and shorter (P2pBook.best_ms)."""
        p90 = {s: percentile(v, fraction) for s in self.active() for v in (self.rtt.values(s, since, which),) if v}
        out = {}
        for i in p90:
            for j in p90:
                if i < j:
                    relayed = (p90[i]+p90[j])/2
                    out[(i, j)] = (relayed if self.p2p is None or relayed_only else
                                   self.p2p.best_ms(i, j, relayed, since, which, fraction, self.p2p_now))
        return out

    # ---- peer-to-peer paths (extension 3) ---------------------------------------------------------
    def p2p_receive(self, f, address, now):
        """NGP2PHELLO (a client's P2P socket: its candidates; answered with NGP2PADDR, and every other client hears
        of a change) and NGP2PRTT (its direct round trips and counters). Nothing without --adaptive-p2p, in a failed
        or finished session."""
        if self.p2p is None or self.failed or self.done:
            return []
        self.p2p_now = now
        if f[0] == 'NGP2PHAD':
            return self.p2p_had(f, address)
        slot = int(f[3]) if f[3].isdigit() else None
        if f[0] == 'NGP2PRTT':
            self.p2p.rtt_report(f, address, self.peers.get(slot), now)
            return []
        if slot in self.dropped:
            return []
        changed = self.p2p.hello(f, address, self.peers.get(slot))
        if slot not in self.p2p.seen:
            return []
        told = [s for s in self.active() if s in self.peers and (changed or s == slot)]
        return [(self.peers[s], self.p2p.addresses(s, self.peers[s], self.active(), self.peers)) for s in told]

    def p2p_row(self, now):
        """The P2P status row when it is due (P2pBook.due_row), into the notices; only while forwarding runs."""
        if self.p2p is None or not self.forward_window():
            return
        row = self.p2p.due_row(now, self.active(), self.pair_paths(now-10.0, 'mid', .9, relayed_only=True))
        if row:
            self.notices.append(row)

    def plan_k(self, rtt):
        """The plan's window. It lasts the session, so with the dynamic step rate it is also the highest rate the session can
        reach (rate_net_max): planned for rate_plan_hz (the start rate, at least 25) instead of the start rate; a short one
        (k <= 4) one step longer when the range's top needs it. Every step of it is input delay at every rate."""
        if not self.rate or self.target_explicit or self.schedule.follow:   # follow: the window moves with the rate
            return self.wanted_k(rtt)
        if self.rate_60hz:
            cap = self.effective_kmax(self.rate_policy.hi)
            return compute_k_60hz(rtt, self.rate_policy.hi, kmin=self.kmin, base_kmax=cap, rate_60hz=True, ceiling=cap)
        kept = self.frame_ms, self.target_hz

        def at(hz):
            self.frame_ms, self.target_hz = 1000.0/hz, hz
            return self.wanted_k(rtt)
        k, most = at(getattr(self, 'rate_plan_hz', None) or self.tick_hz), at(self.rate_policy.hi)
        self.frame_ms, self.target_hz = kept
        return min(most, k+1) if k <= 4 else k

    def plan(self, now):
        rtt = self.round_trip()
        # Forwarding only when every client runs on copies: one that does not needs its own round trip covered.
        pair = self.pair_trip() if self.forward and set(self.active()) <= self.fwd_on else None
        self.schedule.early = self.early and set(self.active()) <= self.early_on
        self.schedule.follow = bool(self.delay and self.schedule.early and not self.headroom and set(self.active()) <= self.delay_on)
        k = self.plan_k(rtt if pair is None else pair)
        if pair is not None:
            self.fwd_total = max(LOOKAHEAD_MAX, min([self.forward_max]+[self.fwd_can.get(s, LOOKAHEAD_MAX) for s in self.active()]))
        pilot = self.plan_pilot(k, self.round_trip(which='upper'))
        plan_cap = self.effective_kmax(max(self.tick_hz, self.rate_policy.hi) if self.rate_policy else self.tick_hz)
        self.schedule.add(0, k+1, pilot, plan_cap)
        self.plan_at = now
        self.next_policy = now+self.interval
        self.announced.append({'epoch': 1, 'at': round(now, 6), 'released': -1, 'permitted': 0, 'start': 0, 'lag': k+1,
                               'k': k, 'pilot': pilot, 'rtt_ms': round(rtt, 3), **({'pair_ms': round(pair, 3)} if pair is not None else {})})
        rows = ' '.join(f's{s}={self.rtt.summary(s)["p90"]}' for s in self.active())
        fwd = f' forward={self.forward_window()} window={self.fwd_total} pair_ms={pair:.3f}' if pair is not None else ''
        self.notices.append(f'NATIVE_GATE PLAN epoch=1 k={k} lag={k+1} pilot_delay={pilot} rtt_p90_ms={rtt:.3f} {rows} '
                            f'measure_ms={1000*(now-self.measure_from):.0f}'+fwd+(' early=1' if self.schedule.early else '')+(' follow=1' if self.schedule.follow else ''))

    def plan_pilot(self, k, upper=None):
        """The plan's pilot delay for window k: k+2+headroom, plus the slack when the link needs more than the smallest
        window (an internet game: room to raise k later without a lower pilot delay), within the pilot maximum (never
        below k+2). A LAN plan (k = kmin) has no slack: it keeps the fixed window's delay."""
        least = k+(1 if self.schedule.early else 2)   # early: records apply in the step they arrive in
        pilot = least+self.headroom+(self.slack if k > self.kmin and not self.forward and self.slack_needed(k, upper) else 0)
        return max(least, min(pilot, self.pilot_max))

    def policy(self, now):
        """Opt-in changes during the session: one entry in flight, acknowledged by every client first. Never while the
        clients run on forwarded copies: they may be m ticks past the permits that would announce it."""
        if self.schedule.follow:
            return self.delay_policy(now)
        if not self.changes or self.failed or self.done or self.plan_at is None or now < self.next_policy or self.forward_window():
            return
        since, self.next_policy = now-self.interval, now+self.interval
        epoch = len(self.schedule)
        if any(self.epochs[s] < epoch for s in self.active()):
            return
        low, high = self.round_trip(since, 'lower'), self.round_trip(since, 'upper')
        if low is None:
            return
        start, lag, pilot = self.schedule.entries[-1]
        current = lag-1
        top = pilot-(1 if self.schedule.early else 2)   # the largest window the plan's pilot delay covers
        # Raise on the low end of each sample's range, lower on the high end: a pong that waited for a frame
        # moves neither, and the two ends keep about a frame of hysteresis between raising and lowering.
        if min(self.wanted_k(low), top) > current:
            k, rtt = min(self.wanted_k(low), top), low
            self.lower_runs = 0
            self.raise_runs += 1
            if self.raise_runs < self.raise_settle:
                return
        elif min(self.wanted_k(high), top) < current and self.decrease:
            k, rtt = min(self.wanted_k(high), top), high
            self.lower_runs += 1
            if self.lower_runs < self.settle:
                return
        else:
            self.lower_runs = self.raise_runs = 0
            return
        self.lower_runs = self.raise_runs = 0
        # Ahead of every tick it changes: no client has sealed a tick after the highest permit issued.
        first = self.next_permit
        new_start = first+max(0, current-k)
        cap = self.effective_kmax(self.tick_hz)
        if not self.schedule.valid(new_start, k+1, pilot, cap):
            return
        self.schedule.add(new_start, k+1, pilot, cap)
        self.announced.append({'epoch': epoch+1, 'at': round(now, 6), 'released': self.released, 'permitted': self.next_permit-1,
                               'start': new_start, 'lag': k+1, 'k': k, 'pilot': pilot, 'rtt_ms': round(rtt, 3)})
        self.notices.append(f'NATIVE_GATE SCHEDULE epoch={epoch+1} from={new_start} k={current}->{k} lag={k+1} '
                            f'quiet={max(0, current-k)} gaps={max(0, k-current)} rtt_p90_ms={rtt:.3f} permitted={self.next_permit-1}')

    def delay_policy(self, now):
        """The delay follows the step rate: the fewest steps that cover the round trips (forwarding: the slowest pair's path) at the
        newest announced rate (delay_steps); at once after a rate change (a raise only as far as the rate change explains it),
        for a changed connection after three looks (one a second) in a row; never while the steps stand still. One entry in
        flight, known to every client before the first tick it changes: LEAD steps past the newest permit, more than a client
        runs ahead on forwarded copies."""
        if self.failed or self.done or self.plan_at is None or self.released < _start_steps():
            return
        if self.delay_from is None:           # the round trips while the game loaded say nothing (dr3, 6 Dec: 483 ms for 200)
            self.delay_from = now
        if now-self.delay_from < 3:
            return
        hz = self.rate.entries[-1][2] if self.rate and self.rate.entries else self.tick_hz
        fresh, due = hz != self.delay_hz, now >= self.delay_at
        if not fresh and not due:
            return
        self.delay_at = now+1.0
        start, lag, _ = self.schedule.entries[-1]
        if start > self.released or any(self.epochs[s] < len(self.schedule) for s in self.active()):
            return
        if now-self.released_at.get(self.released, now) > STILL_S:
            return                            # the steps stand still (a save, a load): decided once they run again
        k = self.delay_steps(now, hz, lag-1)
        if k is None:
            return
        current = lag-1
        if k == current:
            self.delay_hz, self.delay_runs = hz, 0
            return
        if fresh and self.delay_hz and k > current:
            # At once only what the rate change itself explains (the same milliseconds in more steps); a raise beyond it is a
            # changed connection and waits for the three looks (9 Dec: a stop's rate change raised 4 -> 9 steps at once).
            explained = max(current, math.ceil(current*hz/self.delay_hz-0.05))
            if explained < k:
                if explained > current:
                    k = explained
                else:
                    fresh, self.delay_hz = False, hz
                    if not due:               # a look counts once a second, not at every rate change
                        return
        self.delay_runs += 1
        if not fresh and self.delay_runs < 3:
            return
        self.delay_hz, self.delay_runs = hz, 0
        new_start = self.next_permit+_lead()+max(0, current-k)
        cap = self.effective_kmax(hz)
        if not self.schedule.valid(new_start, k+1, k+1, cap):
            return
        self.schedule.add(new_start, k+1, k+1, cap)
        self.announced.append({'epoch': len(self.schedule), 'at': round(now, 6), 'released': self.released, 'permitted': self.next_permit-1,
                               'start': new_start, 'lag': k+1, 'k': k, 'pilot': k+1, 'rtt_ms': round(self.delay_trip, 3), 'hz': hz})
        self.notices.append(f'NATIVE_GATE DELAY epoch={len(self.schedule)} from={new_start} steps={lag}->{k+1} hz={hz} '
                            f'ms={1000*(k+1)/hz:.0f} path_ms={self.delay_trip:.1f} released={self.released} permitted={self.next_permit-1}'
                            + (f' median_ms={self.delay_typical:.1f} short={int(self.delay_short)}' if self.delay_pace_loss is not None else ''))

    def delay_steps(self, now, hz, current):
        """The window k the delay rule wants at rate hz (the delay is k+1 steps), or None without samples. k*step covers the p90
        path plus the margin (forwarding: the slowest pair's path, half of each one's round trip: each side needs the other's
        proposal of step c before it starts c+k+1, and the two sides' waits add up to the round trip). With the short delay
        (delay_pace_loss) one step less when the median path still lets the steps run at the rate within that share: a later
        input costs a short wait, never a desync (9 Dec game: 3 steps instead of 4 at 20-22 Hz, about 40 ms less, pace -4 %)."""
        since = max(now-10, self.delay_from)
        far = self.forward_window()
        trip = self.pair_trip(since, 'net') if far else self.round_trip(since, 'net')
        self.delay_trip, self.delay_typical, self.delay_short = trip, 0.0, False
        if trip is None:
            return None
        cap = self.effective_kmax(hz)
        if self.rate_60hz:
            k = compute_k_60hz(trip, hz, kmin=self.kmin, base_kmax=cap, rate_60hz=True, ceiling=cap)
        else:
            steps = hz*(trip+self.margin_ms)/1000.0
            # About a tenth of a step apart: no change back and forth on a connection that lies between two windows.
            k = max(math.ceil(steps-0.05), min(current, math.ceil(steps+0.1)))
        if self.delay_pace_loss is not None:
            typical = self.pair_trip(since, 'net', .5) if far else self.round_trip(since, 'net', .5)
            self.delay_typical = typical or 0.0
            # A short delay already held stays until the loss is half a share more (no change back and forth).
            loss = self.delay_pace_loss+(self.delay_pace_loss/2 if current == k-1 else 0.0)
            if typical and k-1 >= self.kmin and 1000.0*(k-1)/typical >= hz*(1-loss):
                k, self.delay_short = k-1, True
        return max(self.kmin, min(cap, k))

    # ---- stalls -----------------------------------------------------------------------------------
    def stalled(self, now):
        """The slots the next tick waits for, with how long (s) the others have been waiting for them."""
        tick = self.released+1
        rows = self.states.get(tick, {})
        if tick > self.limit or not rows or self.complete(tick) or self.failed or self.done:
            return tick, 0.0, []
        since = max(self.arrivals[tick], self.released_at.get(tick-1, self.arrivals[tick]))
        return tick, now-since, [s for s in self.active(tick) if s not in rows]

    def stall(self, now):
        tick, waited, missing = self.stalled(now)
        if not missing:
            return []
        out = []
        for s in missing:
            if waited >= self.stall_report and (s, tick) not in self.stall_seen:
                self.stall_seen.add((s, tick))
                at = self.wall_at()   # UTC (native_gate_relay.Barrier.wall)
                self.stalls.append({'slot': s, 'tick': tick, 'reported_ms': round(1000*waited, 1), 'at': at})
                self.notices.append(f'NATIVE_GATE STALL slot={s} tick={tick} waited_ms={1000*waited:.0f} at={at}')
        loading = tick == 0 and not self.schedule.entries   # the common load: the plan comes once every slot is at tick 0
        gone, why = [], {}
        for s in (missing if self.stall_drop else ()):
            if loading:
                bound, alive = self.load_bound(s, now)
                if waited >= bound or s in self.left:   # (left during the load: its launcher said its X4 is gone)
                    gone.append(s)
                    why[s] = 'load'
                elif alive and waited >= max(self.stall_drop, LOAD_DROP_S) and (s, -1) not in self.busy_seen:
                    self.busy_seen.add((s, -1))   # past the silent bound, its launcher says it still loads: said once
                    self.notices.append(f'NATIVE_GATE BUSY slot={s} tick=0 waited_ms={1000*waited:.0f} why=loading '
                                        f'drop_after_s={bound:g} at={self.wall_at()}')
            elif s in self.left:   # NGLEAVE: no wait
                gone.append(s)
            elif self.mute(s, now):   # the others waited that long already, for another player whose line went with this one
                gone.append(s)
                why[s] = 'silent'
            elif waited >= self.stall_drop and not self.busy_holds(s, tick, now, waited):
                bound, why[s] = self.drop_bound(s, now-waited, now)
                if waited >= bound:
                    gone.append(s)
                elif (s, tick) not in self.busy_seen:   # busy, not gone: waited for, said once
                    self.busy_seen.add((s, tick))
                    at = self.wall_at()
                    self.busy_waits.append({'slot': s, 'tick': tick, 'waited_ms': round(1000*waited), 'why': why[s], 'at': at})
                    self.notices.append(f'NATIVE_GATE BUSY slot={s} tick={tick} waited_ms={1000*waited:.0f} why={why[s]} '
                                        f'drop_after_s={bound:g} at={at}')
        if self.p2p is not None and not loading and tick > 0 and self.schedule.entries:
            gone, asks = self.harvest_step(gone, missing, tick, now)
            out += asks
        if gone and (loading or (tick > 0 and self.schedule.entries)):
            for s in gone:
                at_tick, forwards = self.harvest_finish(s, tick, now) if s in self.harvests else (tick, [])
                out += forwards
                self.dropped[s] = at_tick
                self.notices.append(f'NATIVE_GATE DROP slot={s} tick={at_tick} waited_ms={1000*waited:.0f} '
                                    f'remaining={",".join(map(str, self.active())) or "none"} at={self.wall_at()}'
                                    + (f' why={why[s]}' if why.get(s) else '')
                                    + (f' harvested={at_tick-tick}' if at_tick != tick else ''))
            self.load_measure(now)
            if self.host_slot in gone:   # the host: with --end-with-host the others get their time to save, then the session ends
                self.host_left_note(tick, now, self.active())
            if not self.active():
                self.failed = f'resync_tick_{tick}' if self.resync_ending() else f'adaptive_all_dropped_tick_{tick}'
                return []
            out += self.advance(now)
        return out

    # ---- a drop's harvest of direct copies (P2P, extension 3) ---------------------------------------------
    def harvest_step(self, gone, missing, tick, now):
        """Before slot s is dropped at proposal tick `tick`, the others may have run ticks on s's DIRECT copies, which
        the relay never got: every other client that said hello is asked (NGP2PHAVE, again every HAVE_RESEND_S) for the
        copies of s it holds from `tick` on, for at most one drop bound. (the slots to drop now, the packets): a slot
        joins the first once every answer is in or the bound passed; one the relay hears again is not dropped."""
        for s in [s for s, h in self.harvests.items() if s not in missing or h['tick'] != tick]:
            del self.harvests[s]   # it came back (its report is here): no drop, no harvest
        now_gone, out = [], []
        for s in gone:
            h = self.harvests.get(s)
            if h is None:
                asked = {c for c in self.active() if c not in missing and c in self.p2p.seen and c in self.peers}
                if not asked:   # nobody can hold a direct copy of s: dropped at once, as without P2P
                    now_gone.append(s)
                    continue
                h = self.harvests[s] = {'tick': tick, 'asked': asked, 'count': {}, 'got': {}, 'since': now,
                                        'asked_at': -math.inf}
            open_ = [c for c in sorted(h['asked']) if not self.harvest_answered(h, c)]
            if not open_ or now-h['since'] >= self.stall_drop:
                now_gone.append(s)
            elif now-h['asked_at'] >= HAVE_RESEND_S:
                h['asked_at'] = now
                out += [(self.peers[c], f'NGP2PHAVE|5|{self.token}|{c}|{s}|{tick}'.encode('ascii')) for c in open_]
        return now_gone, out

    @staticmethod
    def harvest_answered(h, client):
        """Whether every row of client's answer is in (its count of copies, each index once)."""
        count = h['count'].get(client)
        return count is not None and all(i in h['got'].get(client, {}) for i in range(count))

    def p2p_had(self, f, address):
        """NGP2PHAD|5|<token>|<slot>|<s>|<from>|<count>|<index>|<blob>: copy number <index> of the <count> copies of s
        (from proposal tick <from> on) slot holds; count 0: none (index 0, no blob). Only from slot's report address,
        for an open harvest of s from that tick that asked slot; anything else is ignored."""
        if len(f) != 9 or not all(canonical(v) for v in f[3:8]):
            return []
        slot, s, start, count, index = (int(v) for v in f[3:8])
        h = self.harvests.get(s)
        if h is None or slot not in h['asked'] or self.peers.get(slot) != address or start != h['tick'] or count > HAVE_MAX:
            return []
        if count == 0:
            if index == 0 and f[8] == '':
                h['count'][slot] = 0
            return []
        if index >= count or not f[8] or not blob_valid(f[8]):
            return []
        h['count'][slot] = max(count, h['count'].get(slot, 0))   # a later answer may hold more (copies still came)
        h['got'].setdefault(slot, {})[index] = f[8]
        return []

    def harvest_finish(self, s, tick, now):
        """The union of the answers: the copies of s from `tick` on, one after another while every answer that has a tick
        agrees on it (two different copies of one tick: the harvest ends before it; a client that ran on either stops
        114 at its permit, as without the harvest). Each becomes s's report of its tick (no state: check() leaves it out)
        and is forwarded as the relay's own copy. (the drop tick = the first tick past them, the packets)."""
        h = self.harvests.pop(s)
        union = collections.defaultdict(set)
        for rows in h['got'].values():
            for index, blob in rows.items():
                union[index].add(blob)
        base = self.states.get(tick-1, {}).get(s)
        n = 0
        while base is not None and len(union.get(n, ())) == 1:
            n += 1
        out = []
        for index in range(n):
            t, blob = tick+index, next(iter(union[index]))
            rows = self.states.setdefault(t, {})
            if s not in rows:
                rows[s] = dict(base, blob=blob, harvested=True)
            self.arrivals.setdefault(t, now)
            out += self.forward_out(s, t, rows[s]['blob'])
        self.harvested.append({'slot': s, 'tick': tick, 'copies': n, 'asked': sorted(h['asked']),
                               'answered': sorted(c for c in h['asked'] if self.harvest_answered(h, c)),
                               'differ': int(len(union.get(n, ())) > 1)})
        self.notices.append(f'NATIVE_GATE P2P_HARVEST slot={s} tick={tick} copies={n} asked={len(h["asked"])} '
                            f'answered={len(self.harvested[-1]["answered"])} differ={self.harvested[-1]["differ"]} '
                            f'at={self.wall_at()}')
        return tick+n, out

    def load_bound(self, slot, now):
        """(seconds the others wait at the common load for slot, its launcher said lately that its X4 lives)."""
        heard = self.alive_at.get(slot)
        alive = heard is not None and now-heard < ALIVE_QUIET_S
        return max(self.stall_drop, self.load_alive_drop if alive else LOAD_DROP_S), alive

    def hear(self, slot, now):
        """slot was heard. After a time in which nobody at all was heard (the relay's own line was gone) every player's silence
        counts anew: the first one back must not cost the others their place (mute)."""
        if self.heard and now-max(self.heard.values()) > ALIVE_QUIET_S:
            self.ears_from = now
        if self.own_line_down() and slot != self.host_slot and now-self.heard.get(slot, now) > ALIVE_QUIET_S:
            self.own_line['back'] = self.ears_from = now   # the host's own line is there again
        self.heard[slot] = now

    def own_line_down(self):
        """The step waited for now waits for the host's own line, and nobody was heard over it yet."""
        return self.own_line is not None and self.own_line['tick'] == self.released+1 and self.own_line['back'] is None

    def own_line_word(self, now):
        """The host's launcher (--control-file 'ownline'): this PC's own connection is down, the lobby server does not answer
        either. The wait that runs lasts OWN_LINE_S. False when a guest is heard (then it is not this PC's line)."""
        tick, waited, missing = self.stalled(now)
        silent = [s for s in self.active() if s != self.host_slot and s not in self.left
                  and now-max(self.alive_at.get(s, now), self.heard.get(s, 0)) >= ALIVE_QUIET_S]
        others = [s for s in self.active() if s != self.host_slot and s not in self.left]
        if not self.busy_drop or not set(silent) & set(missing) or silent != others or self.own_line is not None and self.own_line['tick'] == tick:
            return False
        self.own_line = {'tick': tick, 'back': None}
        self.notices.append(f'NATIVE_GATE OWN_LINE slots={",".join(map(str, silent))} tick={tick} waited_ms={1000*waited:.0f} '
                            f'drop_after_s={max(self.stall_drop, min(self.busy_drop, OWN_LINE_S)):g} at={self.wall_at()}')
        return True

    def mute(self, slot, now):
        """Nothing was heard of slot for the silent bound, not from its gate nor from its launcher, which had spoken before. Two
        players whose lines go in one moment often have their last reports a step or two apart: without this the wait began anew
        for each of them (25 Dec: 15 s and 15 s in a game of three, 0.29.3)."""
        alive = self.alive_at.get(slot)
        if not self.busy_drop or alive is None or self.own_line is not None and self.own_line['tick'] == self.released+1:
            return False   # (the host's own line: drop_bound says how long)
        # a second more than the bound: a player alone out there is let go by the wait itself, after the bound as it is said
        return now-max(alive, self.heard.get(slot, alive), self.ears_from) > 1+min(max(self.stall_drop, self.busy_drop), SILENT_BOUNDS*self.stall_drop)

    def drop_bound(self, slot, since, now):
        """(seconds the others wait for slot, why) at a stall that began at `since`, after the stall drop's bound:
        'busy' its launcher said within ALIVE_QUIET_S that its X4 lives (a long step, a save, a cold disk: the busy bound);
        'silent' it had said so and went quiet (its connection or its PC is gone: SILENT_BOUNDS stall drops); 'grace' it never said so
        and the stall began within the grace after the plan (the busy bound); None otherwise (the stall drop's bound, as
        before). 'deaf' is 'busy' of a player whose X4 waits, too: his line is dead on the way to him (DEAF_S).
        The host's slot is no different: its bound is never shorter than a joiner's."""
        if not self.busy_drop:
            return self.stall_drop, None
        longer = max(self.stall_drop, self.busy_drop)
        heard = self.alive_at.get(slot)
        if heard is not None:
            if now-heard < ALIVE_QUIET_S:
                is_deaf = now-self.repeated.get(slot, -math.inf) < DEAF_S <= now-self.answered.get(slot, -math.inf)
                return longer, 'deaf' if is_deaf else 'busy'
            bound = SILENT_BOUNDS*self.stall_drop
            if self.own_line is not None and self.own_line['tick'] == self.released+1:   # the host's own line is or was down
                back = self.own_line['back']
                bound = max(bound, OWN_LINE_S if back is None else min(OWN_LINE_S, back-since+bound))
            return min(longer, bound), 'silent'
        if self.grace and self.plan_at is not None and since < self.plan_at+self.grace:
            return longer, 'grace'
        return self.stall_drop, None

    # ---- periodic ---------------------------------------------------------------------------------
    def poll(self, now):
        """Called by the relay loop between datagrams: pings, the plan once measured, policy and stalls."""
        if self.done:
            return []
        if self.failed:
            return self.stop_all()
        out = []
        for nonce in [n for n, (_, sent) in self.pings.items() if now-sent > PING_EXPIRY]:
            slot, _ = self.pings.pop(nonce)
            if self.loss:
                self.loss.expired(slot, nonce, now)
        if self.loss:
            self.line_loss(now)
        interval = self.measure_ping if self.plan_at is None else self.session_ping
        for s in self.active():
            if s in self.peers and now >= self.next_ping[s]:
                self.nonce = self.nonce % NONCE_MAX+1
                self.pings[self.nonce] = (s, now)
                self.next_ping[s] = now+interval
                out.append((self.peers[s], f'NGPING|5|{self.token}|{s}|{self.nonce}'.encode('ascii')))
                if self.fwd_total > LOOKAHEAD_MAX and self.forward_window():
                    out.append((self.peers[s], f'NGFWDW|5|{self.token}|{s}|{self.fwd_total}'.encode('ascii')))
                carry = self.loss.told(s, now) if self.loss else None
                if carry:   # a client of an older release passes over a word it does not know
                    out.append((self.peers[s], f'NGCARRY|5|{self.token}|{s}|{carry}'.encode('ascii')))
        self.policy(now)
        if self.p2p is not None:
            self.p2p_now = now
            self.p2p_row(now)
        out += self.stall(now)
        self.host_left_due(now)
        self.resync_due(now)   # the restart after a desync: every client left, or its time is over
        out += self.advance(now)
        return out+self.stop_all() if self.failed else out

    def line_loss(self, now):
        for slot, on, reports, lost, pings, gone in self.loss.look(now):
            if slot in self.active():
                self.notices.append(f'NATIVE_GATE LINE_LOSS slot={slot} on={on} reports={lost}/{reports} pings={gone}/{pings} '
                                    f'carry={self.loss.CARRY if on else 1} relay_more={self.loss.packets}/{self.loss.bytes} '
                                    f'released={self.released} at={self.wall_at()}')

    def kick(self, slot, now):
        """The host removes a player (relay --control-file 'kick K'; playtest 7 Dec item 17): slot K is dropped from the
        first tick it has not reported (its rows before it still count, as for a stall drop), the others go on without a
        wait, and it hears that the host removed it (an NGSYNC ending in SYNC_KICKED, which its page reads) and NGDROP.
        Never the host (its slot: --host-slot, 1 unless a continued game is hosted by another of its players), never one
        already dropped (a stand-in too). During the common load too (before the plan; row 79, 9 Dec): a joiner that has
        not reached tick 0 is dropped from it, as a stand-in, and the others no longer wait for it."""
        if slot == self.host_slot or slot not in self.slots or slot in self.dropped or self.failed or self.done:
            return []
        reported = [t for t, rows in self.states.items() if slot in rows]
        tick = max(self.released+1, max(reported)+1 if reported else 0)
        self.dropped[slot] = tick
        self.kicked.add(slot)
        self.notices.append(f'NATIVE_GATE KICK slot={slot} tick={tick} at={self.wall_at()}')
        self.notices.append(f'NATIVE_GATE DROP slot={slot} tick={tick} waited_ms=0 '
                            f'remaining={",".join(map(str, self.active())) or "none"} at={self.wall_at()}')
        self.load_measure(now)
        out = []
        if slot in self.peers:
            out += [(self.peers[slot], self.sync_text(slot)+SYNC_KICKED),
                    (self.peers[slot], f'NGDROP|5|{self.token}|{slot}|{tick}'.encode('ascii'))]
        return out+self.advance(now)

    def load_measure(self, now):
        """After a drop during the common load: every slot still in the session is at tick 0, so the round trips are
        measured from now (receive() starts that clock only when a report completes tick 0)."""
        if self.measure_from is None and not self.schedule.entries and self.states.get(0) and self.complete(0):
            self.measure_from = now

    def stop_all(self):
        """Once after a failure: every client still in the session gets the stop for its newest report."""
        if self.stop_sent:
            return []
        self.stop_sent = True
        out = []
        for s in self.active():
            reported = [t for t, rows in self.states.items() if s in rows]
            if s in self.peers and reported:
                out.append((self.peers[s], self.packet('NGSTOP', s, max(reported))))
        return out

    # ---- reports ----------------------------------------------------------------------------------
    def forget(self, tick, keep_rows):
        super().forget(tick, keep_rows)
        self.released_by.pop(tick, None)
        meta = self.meta.pop(tick, None)
        self.pruned_gaps += meta is not None and meta[0] is None

    def adaptive_summary(self, light=False):
        # light: counted once per settled tick (relay.settled_count), not over the whole game at each checkpoint
        gaps = (settled_count(self, '_gap_counted', self.meta, lambda m: m[0] is None, self.released) if light else
                self.pruned_gaps+sum(1 for source, _, _ in self.meta.values() if source is None))
        return {'protocol': VERSION, 'kmin': self.kmin, 'kmax': self.kmax, 'target_hz': self.target_hz, 'margin_ms': self.margin_ms,
                **({'rate_60hz': True, 'kmax_effective': self.effective_kmax(self.tick_hz)} if self.rate_60hz else {}),
                'headroom': self.headroom, 'slack': self.slack, 'pilot_max': self.pilot_max, 'changes': self.changes,
            'decrease': self.decrease,
                'schedule': [{'start': s, 'lag': l, 'k': l-1, 'pilot': p} for s, l, p in self.schedule.entries],
                'announced': self.announced, 'rtt_ms': {s: self.rtt.summary(s) for s in self.slots},
                'acknowledged': dict(self.epochs), 'stalls': self.stalls, 'dropped': dict(self.dropped),
                **({'stand_in': list(self.stand_in)} if self.stand_in else {}),
                **({'busy': self.busy_waits, 'alive': sorted(self.alive_at)} if self.busy_drop else {}),
                'pongs': self.pongs, 'late_pongs': self.late_pongs, **({'port_moves': list(self.moves)} if self.moves else {}),
                'gap_permits': gaps,
                'forward': self.forward_window() if self.forward else None, 'forward_window': self.fwd_total if self.forward else None,
                'forwarded': self.forwarded,
                **({'line_loss': {'begun': self.loss.begun, 'on': sorted(self.loss.on), 'packets': self.loss.packets,
                                  'bytes': self.loss.bytes}} if self.loss and self.loss.begun else {}),
                **({'p2p': dict(self.p2p.summary(self.p2p_now, self.active(), self.pair_paths(relayed_only=True)),
                                harvests=list(self.harvested))}
                   if self.p2p is not None else {})}

    def sync_extra(self):
        entry = self.schedule.entries[-1] if self.schedule.entries else None
        rtt = {s: self.rtt.summary(s).get('p90') for s in self.active()}
        return rtt, (entry[1]-1 if entry else None), (entry[2] if entry else None)

    NET_WINDOW_S = 30.0

    def sync_network(self):
        """{slot: ms} the network round trip alone: the median of the pongs' lower ends (the measured round trip less the
        time the ping may have waited for the client's frame: RoundTrips) over the newest NET_WINDOW_S. The p90 of the
        middle (sync_extra's rtt) holds half the PC's step and every hitch: a PC needing 54 ms a step read as a high ping."""
        out = {}
        for s in self.active():
            rows = self.rtt.samples.get(s) or ()
            if rows:
                newest = rows[-1][0]
                lows = [low for at, low, _high in rows if at >= newest-self.NET_WINDOW_S]
                out[s] = percentile(lows, .5) if lows else None
        return out

    def status(self, now):
        status = super().status(now)
        entry = self.schedule.entries[-1] if self.schedule.entries else None
        net = self.sync_network()
        loads = getattr(getattr(self, 'rate_policy', None), 'loads', None) or {} if self.rate else {}
        status.update({'adaptive': True, 'epoch': len(self.schedule), 'k': entry[1]-1 if entry else None,
                       'pilot_delay': entry[2] if entry else None, 'permitted': self.permitted(),
                       'dropped': dict(self.dropped), 'stalls': len(self.stalls),
                       'rtt_p90_ms': {s: self.rtt.summary(s).get('p90') for s in self.slots},
                       'net_ms': {s: round(ms, 1) for s, ms in net.items() if ms is not None},
                       'step_ms': {s: round(row['step_us']/1000.0, 1) for s, row in sorted(loads.items())
                                   if s in self.slots and row.get('step_us') is not None}})
        # whose X4 lives now: without a step the lobby waits longer for them than for an empty game (serve.idle_limit)
        # (not a slot whose gate said it stopped, NGLEAVE: its launcher's word can go on, its step never comes; nor a friend
        # who still catches up: he makes no step for the others, and with a dead host's game he would only wait for himself)
        status['alive'] = [s for s in self.active() if s not in self.left
                           and s in self.alive_at and now-self.alive_at[s] < ALIVE_QUIET_S]
        return status

    def summary(self, light=False):
        summary = super().summary(light)
        summary['adaptive'] = self.adaptive_summary(light)
        if not light:   # one row per permit: the journal's lines hold the same (epoch, source) per tick
            summary['permits'] = {t: {'source': m[0], 'epoch': m[1], 'mask': m[2]} for t, m in self.meta.items()}
        return summary


CHANGE = re.compile(r'NATIVE_GATE (RATE|DELAY) epoch=\d+ from=(\d+) (?:hz|steps)=\d+->(\d+) .*permitted=(\d+)')
PLAN = re.compile(r'NATIVE_GATE PLAN epoch=1 .* follow=1')


def recorded_changes(relay_log):
    """(changes, follow) of a game's relay log, for JournalReplayBarrier: its step rates and input delays, in order."""
    out, follow = [], False
    for line in relay_log.splitlines():
        follow = follow or bool(PLAN.search(line))
        m = CHANGE.search(line)
        if m:
            out.append((int(m.group(4)), m.group(1), int(m.group(2)), int(m.group(3))))
    return out, follow


RECORDED_STAND_IN = re.compile(r'NATIVE_GATE RELAY STAND_IN slots=([\d,]+) ')
RECORDED_DROP = re.compile(r'NATIVE_GATE DROP slot=(\d+) tick=(\d+) ')


def recorded_slots(relay_log):
    """(stand_in, drops) of a game's relay log, for JournalReplayBarrier: the slots its relay stood in for from tick 0 (a
    continued game without some of its saved players: 'RELAY STAND_IN slots=..'), and every later drop (a stall, a player
    who left, the host's kick) as (slot, proposal tick), in order."""
    stand_in, drops = [], []
    for line in relay_log.splitlines():
        m = RECORDED_STAND_IN.search(line)
        if m:
            stand_in = sorted(int(v) for v in m.group(1).split(',') if v)
        m = RECORDED_DROP.search(line)
        if m and (int(m.group(1)), int(m.group(2))) not in drops:
            drops.append((int(m.group(1)), int(m.group(2))))
    return stand_in, drops


def replay_with_live_ids(recorded, current):
    """Replay player inputs with the rerun's own offers to recycle shared runtime IDs.

    A change to load-time allocation shifts later slots. Using the old offers to
    decide which of today's pending slots to link can create a replay-only split.
    Cells have last priority here. The gate retries any unadmitted ones (RRC_RESEND).
    """
    from native_gate_inputs import decode, encode, Refused
    sections = decode(recorded)
    live = decode(current).get('ids')
    if sections.get('ids') == live:
        return recorded
    if live:
        sections['ids'] = live
        try:
            return encode(sections)
        except Refused as exc:
            if str(exc) != 'too_long':
                raise
    sections.pop('ids', None)
    return encode(sections)


class JournalReplayBarrier(AdaptiveBarrier):
    """Test only (native_gate_relay.py --adaptive --replay-journal FILE --replay-plan K:PILOT): rerun a recorded protocol 5
    session from its own start. Every permit carries the journal's proposals of its source tick for every slot (the recorded
    players' inputs), not the proposals of the clients that run now; the clients take them because X4 runs with
    X4LAN_REPLAY_INPUTS=1 (core/net/adaptive.h adapt_replay: the own-slot comparison is skipped). The plan is the recorded one
    (window k, pilot delay) instead of a measured one, so every input applies at its recorded tick. Each complete tick is also
    compared with the journal's digests of the same slots: REPLAY_DIFFERS names the first tick at which a client's digest is
    not the recorded one (the rerun left the recorded session), REPLAY_EQUAL_TO the last tick it still was, every 1800 ticks.
    Clients compare with each other as in any session (DESYNC).
    recorded (--replay-log, recorded_changes): a game whose step rate and input delay changed; each change is announced again
    in the permit it was announced in.
    stand_in (--stand-in; --replay-log's 'RELAY STAND_IN slots=..', recorded_slots): the slots the live relay stood in for
    from tick 0 (a continued game without some of its saved players: their ships stay parked). As live: no client, dropped
    at proposal tick 0, every permit names them in its mask, so every client notes them dropped (seated and neutral) and
    their pilot slots are silent; without that the clients take them for played slots whose records never come (stop 155
    stock_missing_slot at the first pilot tick) and their digests leave the journal's from the pilot delay on.
    drops (--replay-log's 'DROP slot=.. tick=..'): the live game's later drops (a stall, a player who left, a kick), each
    made again at its recorded proposal tick: from it the slot is in the mask and no longer awaited, and its client hears
    NGDROP."""

    def __init__(self, token, journal, plan, absent=(), recorded=(), follow=False, drops=(), live_ids=False, **kw):
        # never forwarding (extension 2): the permits carry the journal's proposals, and a forwarded copy would hold the live
        # one of its sender, so a client running on it would stop (114) at the permit
        super().__init__(token, **dict(kw, forward=False))
        # absent: slots no client plays in this replay (--replay-absent): their proposals still come from the journal and
        # every permit carries them as recorded (no drop mask), but no report of theirs is awaited or compared.
        self.absent = frozenset(absent)
        self.live_ids = live_ids
        if live_ids and self.absent:
            raise ValueError('--replay-live-ids needs a client for every played slot')
        if not self.absent < set(self.slots) or not self.absent | set(self.stand_in) < set(self.slots):
            raise ValueError('replay absent slots must be slots of the session and leave one played')
        self.drop_plan = sorted((int(t), int(s)) for s, t in drops)
        if any(s not in self.slots or t < 0 for t, s in self.drop_plan):
            raise ValueError('replay drops must be (slot, tick) of the session')
        for t, s in self.drop_plan:
            if t == 0 and s not in self.dropped:   # dropped at the common load: from tick 0, as a stand-in
                self.dropped[s] = 0
        self.drop_out = []                    # NGDROP of a recorded drop, sent with the next advance
        k, pilot = plan
        if type(k) is not int or type(pilot) is not int or not 1 <= k <= self.kmax or not k+1 <= pilot <= PILOT_DELAY_MAX:
            raise ValueError('replay plan must be K:PILOT with 1 <= K <= the window maximum and K+1 <= PILOT <= 30')
        self.schedule.early = pilot == k+1    # a session of native_gate_pilot_early
        self.schedule.follow = bool(follow)
        self.recorded = list(recorded)        # (permitted, 'RATE', start, hz) or (permitted, 'DELAY', start, lag), in order
        if any(kind == 'RATE' for _, kind, _, _ in self.recorded):   # the launcher gives a replay no --tick-dynamic
            rates = [hz for _, kind, _, hz in self.recorded if kind == 'RATE']+[self.tick_hz_base]
            self.enable_tick_dynamic(min(rates), max(rates))
        self.journal, self.replay_plan = journal, (k, pilot)
        self.replay_first = {}                # slot -> first tick whose digest is not the journal's
        self.replay_checked = -1
        self.replay_missing = 0               # permits whose source tick the journal does not hold (empty blobs)

    def active(self, tick=None):
        return tuple(s for s in super().active(tick) if s not in self.absent)

    def complete(self, tick):
        # A recorded drop is made before its tick is first looked at (the next tick to release), as the live relay's stall
        # drop made it at its first unreleased tick.
        while self.drop_plan and self.drop_plan[0][0] <= tick and tick == self.released+1:
            at, s = self.drop_plan.pop(0)
            if s in self.dropped:
                continue
            self.dropped[s] = at
            self.notices.append(f'NATIVE_GATE DROP slot={s} tick={at} waited_ms=0 '
                                f'remaining={",".join(map(str, self.active())) or "none"} replay=journal')
            if s in self.peers:
                self.drop_out.append((self.peers[s], f'NGDROP|5|{self.token}|{s}|{at}'.encode('ascii')))
        return super().complete(tick)

    def advance(self, now):
        out = super().advance(now)
        drops, self.drop_out = self.drop_out, []
        return drops+out

    def measured(self, now):
        return self.measure_from is not None  # no round trips: the plan is the recorded one

    def plan(self, now):
        k, pilot = self.replay_plan
        self.schedule.add(0, k+1, pilot, self.kmax)
        self.plan_at = now
        self.next_policy = now+self.interval
        self.announced.append({'epoch': 1, 'at': round(now, 6), 'released': -1, 'permitted': 0, 'start': 0, 'lag': k+1,
                               'k': k, 'pilot': pilot, 'rtt_ms': 0.0, 'replay': True})
        self.notices.append(f'NATIVE_GATE PLAN epoch=1 k={k} lag={k+1} pilot_delay={pilot} replay=journal')

    def policy(self, now):
        return                                # the recorded plan stays

    def rate_poll(self, now):
        return []                             # and the recorded step rates

    def issue(self, tick, now):
        while self.recorded and self.next_permit-1 >= self.recorded[0][0]:
            _, kind, start, value = self.recorded.pop(0)
            if kind == 'DELAY':
                self.schedule.add(start, value, value, self.kmax)
            else:
                self.rate.add(start, value)
            self.notices.append(f'NATIVE_GATE {kind} from={start} to={value} permitted={self.next_permit-1} replay=journal')
        return super().issue(tick, now)

    def packet(self, kind, slot, tick):
        if kind != 'NGGO':
            return super().packet(kind, slot, tick)
        source, epoch, mask = self.meta[tick]
        if source is None:
            blobs = ['']*self.clients
        else:
            recorded = self.journal.get(source)
            if recorded is None:
                self.replay_missing += 1
                recorded = {}
            blobs = [recorded[s].get('blob', '') if s in recorded and not (mask >> (s-1)) & 1 else '' for s in self.slots]
            if self.live_ids:
                rows = self.states[source]
                for i, s in enumerate(self.slots):
                    if s in recorded and not (mask >> (s-1)) & 1:
                        blobs[i] = replay_with_live_ids(blobs[i], rows[s]['blob'])
        return (f'NGGO|5|{self.token}|{slot}|{tick}|{"-" if source is None else source}|{epoch}|{self.schedule.text(epoch-1)}|'
                f'{mask:02x}{self.rate_field(tick)}|'+'|'.join(blobs)).encode('ascii')

    def check(self, tick):
        super().check(tick)
        rows, recorded = self.states[tick], self.journal.get(tick, {})
        for s in self.active(tick):
            if s in self.replay_first or s not in recorded or not tick:   # step 0: the gate's own boot digest (another DLL)
                continue
            if rows[s]['digest'] != recorded[s].get('digest'):
                self.replay_first[s] = tick
                self.notices.append(f'NATIVE_GATE REPLAY_DIFFERS tick={tick} slot={s} journal={recorded[s].get("digest", "")[:16]} '
                                    f'now={rows[s]["digest"][:16]}')
        self.replay_checked = tick
        if tick and tick % 1800 == 0:
            equal = ','.join(f'{s}:{self.replay_first.get(s, "-")}' for s in self.slots)
            self.notices.append(f'NATIVE_GATE REPLAY_STATUS tick={tick} first_differs={equal} missing={self.replay_missing}')

    def summary(self, light=False):
        out = super().summary(light)
        out['replay'] = {'plan': list(self.replay_plan), 'first_differs': {str(s): t for s, t in self.replay_first.items()},
                         **({'live_ids': True} if self.live_ids else {}),
                         'checked': self.replay_checked, 'missing': self.replay_missing,
                         **({'stand_in': list(self.stand_in)} if self.stand_in else {}),
                         **({'dropped': {str(s): t for s, t in sorted(self.dropped.items()) if s not in self.stand_in}}
                            if set(self.dropped) - set(self.stand_in) else {})}
        return out
