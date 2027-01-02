/* Bulk lane: big player data (first: a station plan's build batch) beside the 240-byte inputs.
 * A record crosses once, in datagrams of at most 1,200 bytes on the relay socket, named by its SHA-256;
 * an input carries only that name, and only once every present client holds the record.
 * Turn on: the relay's --bulk-lane (the launcher's default): NGBLON once every slot said NGBLHI.
 * Limits: protocol 5's relay socket; records only via the relay (the hub in direct and relay mode).
 * History: docs/native/history/bulk_lane.md */

#ifndef X4MP_BULK_LANE_H
#define X4MP_BULK_LANE_H
/* How it works (docs/LOCKSTEP-NSLOT-WIRE.txt, BULK LANE; the relay's half:
 * tools/dev/native_gate_bulk_lane.py). The sender puts a record (blane_put): its 512-byte chunks go out NGBL,
 * at most BLANE_BURST a pump, each round again after BLANE_RESEND_MS until the relay's NGBLOK; bytes every
 * client holds already go out as an offer (NGBLO). The relay forwards every chunk to the other present
 * clients (NGBLF); each receiver answers NGBLACK once the record is whole and its SHA-256 is its name; the
 * relay answers NGBLOK when every present client holds it. A loss is a delay: nothing is applied from the
 * lane before every client holds the bytes, and what is applied is named in the step's input, so the bytes
 * are the same everywhere. Without NGBLON nothing changes.
 * Bytes and burst: a relay that says NGBLRW takes chunks as they are, two in a datagram (NGBR), and tells how long the
 * first of each step stood in line (NGBLGO): it goes right behind the player's input, so the input waited as long. In
 * line past BLANE_QUEUE_MS in the best of the last answers (one alone is the line's jitter): fewer go in a step; else
 * more, BLANE_BURST_LEAST to BLANE_BURST_MOST. Each client reads and is sent the form it knows: an older relay or gate gets
 * hex, BLANE_BURST a step.
 * Of what a line takes each client has a share, for all send all the time. While a player waits for a sector this client hands
 * over (blane_hurry) it may send all of it. MEASURED (near14-meet, two players at 150 ms): from step 1,200 on the burst lay at
 * its share, 16 of 32, in every row to the end, and no input ever waited longer than 9 ms; of the 215 steps of a meeting 46 were
 * 670 KB on their way. MODEL (rigs, two players): 350 KB go in 17 steps for 28 at 60 ms, in 30 for 38 at 300; on a line of 4 to
 * 6 Mbit/s an input waits once, the first time, 50 to 190 ms, and the line's end is known from then on. */

/* Entry points (the main thread: X4's UI Lua and the gated frame).
 *   blane_put(bytes, n, id)          ui_build.h's flush (a long batch), gate.bulk_lane('put'): 1 sending,
 *                                    2 every client holds it already, 0 refused (off, too long, no room)
 *   blane_ok(id), blane_get(id, ..)  ui_replay.h's take (a reference waits for its OK), ui_build.h's apply
 *   blane_receive(reply, length)     adaptive.h's receive loop (C and Rust): 1 for the lane's datagrams
 *   blane_pump(now_ms)               gate.bulk_lane('pump'), every step (the UI replay core): hello, chunks
 *   blane_status(out, capacity)      gate.bulk_lane('status'): the BULK_LANE row */

/* Wire (ASCII, '|'; token = the session token, slot = this client's; id = 32 hex):
 *   NGBLHI|1|<token>|<slot>|<nonce>           every second until NGBLON (nonce: this gate's boot, 16 hex)
 *   NGBLON|1|<token>|<slot>                   relay: the lane is on for this session
 *   NGBL|1|<token>|<slot>|<id>|<length>|<index>|<hex>   one chunk of an own record
 *   NGBLO|1|<token>|<slot>|<id>|<length>      an offer: a record the relay may have everywhere already
 *   NGBLF|1|<token>|<to>|<from>|<id>|<length>|<index>|<hex>   relay: another client's chunk
 *   NGBLACK|1|<token>|<slot>|<id>             this client holds the record, checked
 *   NGBLOK|1|<token>|<slot>|<id>              relay: every present client holds this client's record
 *   NGBLNEED|1|<token>|<slot>|<id>            relay: the offer is not enough, send the chunks
 *   NGBLO|1|<token>|<slot>|<id>|<length>|<base>|<same>   an own record as a change of base (a record of the
 *                                             same length every client holds): same = a bit a chunk (hex,
 *                                             bit i%8 of byte i/8), set = the base's bytes; the others follow
 *   NGBLFO|1|<token>|<to>|<from>|<id>|<length>|<base>|<same>   relay: another client's change of base
 *   NGBLRW|1|<token>|<slot>                   this gate reads bytes (beside its hello); relay: so does it
 *   NGBR|1|<token>|<slot>|<id>|<length>|<index>|<stamp>|<bytes>   one or two chunks of an own record as they are;
 *                                             stamp: this gate's milliseconds, 0 = no answer wanted
 *   NGBRF|1|<token>|<to>|<from>|<id>|<length>|<index>|<bytes>   relay: another client's
 *   NGBLGO|1|<token>|<slot>|<queue>|<late>|<most>|<answer>   relay, to a stamp: ms its datagram stood in line, records
 *                                             of this client whose answer was late so far, datagrams a step it may send,
 *                                             ms an NGBLOK takes now
 *   NGBLGP|1|<token>|<slot>|<id>|<index>|<count>   both ways, between two that read bytes: these chunks of a record are
 *                                             missing here; so a lost datagram costs a way there and back, not a round */

#include <stdlib.h>
#include "core/ahead.h"
#include "core/sha256.h"
#include "core/v3_probe.h"

/* ---- Limits ---- */

#define BLANE_ID 16u /* bytes of a record's name: its SHA-256's first 16 */
#define BLANE_CHUNK 512u /* record bytes a datagram carries (1,024 hex): under 1,200 bytes on the wire */
#define BLANE_DATAGRAM_MAX 1200u
#define BLANE_RECORD_MAX (520u * 1024u) /* a build batch (512 KB) with its check */
#define BLANE_CHUNKS_MAX ((BLANE_RECORD_MAX + BLANE_CHUNK - 1u) / BLANE_CHUNK)
#define BLANE_RECORDS 1024u /* records held, own and received: every player's sector pieces, too */
#define BLANE_PLACES 33u /* the players' numbers, 0 is none */
#define BLANE_PASSES 128u /* so many later pieces of a PC may be read before one of its own that waits for its name */
#define BLANE_NAMED (1ull << 63) /* a piece no record names: one PC alone reads it (piece_lane.h OWN_SNAP_NAMED) */
#define BLANE_STORE_MAX (32u << 20) /* their bytes in all */
#define BLANE_BURST 8u /* datagrams a step at the begin and at most after a late answer (4 KB as hex, 8 KB as bytes) */
#define BLANE_BURST_LEAST 2u /* on a line that takes no more: 60 KB a second */
#define BLANE_BURST_MOST 32u /* on one that takes them, at 30 steps a second */
#define BLANE_STEP_MS 33u /* What a line takes it takes in a time. A step that is longer than this has room for as many times */
#define BLANE_STEP_MOST 4u /* as much, at most so many times: see blane_by_step */
#define BLANE_STALL_MS 250u /* what is longer counts as so long */
#define BLANE_RUN 2u /* chunks a datagram of bytes carries: 1,024 of them behind a head of at most 110 */
#define BLANE_PORTION_US 2000u /* a step's datagrams go in two portions or more, so far apart */
#define BLANE_QUEUE_MS 10u /* a player's input may stand so long behind the last step's: a third of a step at 30 Hz */
#define BLANE_LOOK 4u /* the best of so many answers counts */
#define BLANE_FULL_MS 20u /* in the best of them so long: the line is well over full */
#define BLANE_CALM 8u /* after the first sign of a full line one more a step only after so many good answers */
#define BLANE_OUT 128u /* datagrams of a portion that leave beside the step, at most; more leave from the step itself */
#define BLANE_GO_MS 1000u /* no NGBLGO for so long after a stamp: half as many */
#define BLANE_GAP_MS 100u /* nothing more of a record for so long: its missing chunks are asked for, later each time */
#define BLANE_GAPS 4u /* gaps of a record asked for at once */
#define BLANE_GAP_CHUNKS 16u /* chunks sent for one of them */
#define BLANE_RAW_ASKS 5u /* NGBLRW after NGBLON at most: an older relay never answers it */
/* A round again only when its OK is late: the OK takes two round trips through the relay (chunks out, the
 * others' ACKs back), ~600 ms at 150 ms each way; at 250 ms every first round went twice. */
#define BLANE_RESEND_MS 700u
#define BLANE_TOOK_MS 100u /* what the line took is counted in pieces of so long, */
#define BLANE_TOOK 10u /* and so many of them, the one now with them, are the last second */
#define BLANE_HELLO_MS 1000u

/* ---- State ---- */

typedef struct {
    int used, own, whole, ok, offer; /* own: put here; ok: the relay's NGBLOK; offer: NGBLO only */
    int behind; /* an own record that goes when no other waits (blane_put_behind) */
    int based; /* an own record sent as its chunks that differ from base (a record of the same length) */
    unsigned char id[BLANE_ID], base[BLANE_ID];
    unsigned char *same; /* based: a byte a chunk, 1 = the base's chunk (not sent) */
    unsigned length, chunks, have, next; /* next: an own record's next chunk of this round */
    unsigned char *bytes, *seen; /* seen: a byte a chunk */
    ULONGLONG sent_ms; /* an own record's last round (or offer); another's: when it last got or asked for something */
    unsigned tries; /* its rounds without an answer: each time the next one waits twice as long, four times at most */
    uint64_t order; /* age: the oldest whole record not waiting for an OK goes first when room is short; 0: read, and
                       * nobody needs it again */
    ULONGLONG put_ms; /* an own record's: when it was put here (BULK_LANE oldest_ms=) */
    uint64_t piece; /* a part of a sector owners' piece: its number (blane_piece), else 0, */
    unsigned from; /* and whose it is */
} blane_record;

/* The module's state: one record (blane_s), read and written under its lock. */
typedef struct {
    blane_record records[BLANE_RECORDS];
    SRWLOCK lock;
    int on; /* NGBLON heard for this session */
    char token[33]; /* the session the state belongs to */
    unsigned slot;
    uint64_t nonce, order;
    ULONGLONG hello_ms;
    size_t bytes;
    uint64_t puts, offers, sent, rounds, chunks_in, wholes, bad, oks, needs, acks, gets, missing, evicted,
            refused, gaps;
    uint64_t based, rebased; /* own records sent as a change of base; others' records built from a base */
    uint64_t read_to[BLANE_PLACES]; /* the highest number of a piece of each player's that was read here */
    uint64_t kept; /* pieces nobody had read yet that were the oldest when room was short: something else went */
    uint64_t firsts; /* rounds of the own record everything waits for (blane_first) */
    /* bytes (NGBLRW heard) and the burst */
    int raw, ask, met; /* ask: this step's first datagram gets a stamp; met: the line's end */
    int used, full; /* this step has sent all it might; full: the step before had */
    unsigned raw_asks, burst, left, queue, late, most; /* left: of this step's datagrams; the rest as NGBLGO said last */
    unsigned low, looks, good; /* the best of these BLANE_LOOK answers; good ones since a change */
    int hurry; /* a player waits for a sector of this client's (blane_hurry), */
    unsigned end; /* what a step may have in it since the line was full in one, 0: it never was */
    uint64_t hurries, rushed; /* times that began; steps in it with more than this client's share */
    ULONGLONG now_ms; /* the last pump's */
    unsigned step_ms8; /* eight times how long a step takes, the last ones on the average; 0: nobody knows yet */
    unsigned answer; /* ms an NGBLOK takes now, as NGBLGO said last. Half more of it is waited before a repeat */
    uint64_t portion_us, asked_us, goes; /* the last portion; the oldest stamp without its NGBLGO; NGBLGOs heard */
    struct {
        ULONGLONG at; /* which piece of time */
        uint64_t bytes; /* of own records every client has since then, those that went as chunks */
        uint64_t may; /* bytes the burst had room for in it, once the line had shown that it takes more than at the begin */
        unsigned pumps; /* steps begun in it */
    } took[BLANE_TOOK];
    /* ui_build.h's batches out as references and in from the lane; references the take held for their OK */
    uint64_t refs_out, refs_in, refs_held;
} blane_state;
static blane_state *blane_s(void) {
    static blane_state state; /* zero: SRWLOCK_INIT, off, nothing held */
    return &state;
}
#define blane (*blane_s())

/* ---- Records ---- */

static void blane_free(blane_record *r) {
    free(r->bytes);
    free(r->seen);
    free(r->same);
    blane.bytes -= r->used ? r->length : 0u;
    memset(r, 0, sizeof(*r));
}
/* The state of another session (token or slot changed) is dropped; caller holds the lock. */
static void blane_session(void) {
    if (blane.slot == stats.slot && !strcmp(blane.token, secret)) {
        return;
    }
    for (unsigned i = 0; i < BLANE_RECORDS; i++) {
        blane_free(&blane.records[i]);
    }
    blane.bytes = 0;
    blane.on = 0;
    blane.hello_ms = 0;
    blane.raw = blane.ask = blane.met = blane.used = blane.full = 0;
    blane.raw_asks = blane.left = blane.queue = blane.late = blane.looks = blane.good = 0;
    blane.hurry = 0;
    blane.end = 0;
    blane.low = UINT32_MAX;
    blane.burst = blane.most = BLANE_BURST;
    blane.step_ms8 = 0;
    blane.portion_us = blane.asked_us = 0;
    blane.answer = 0;
    memset(blane.read_to, 0, sizeof(blane.read_to));
    snprintf(blane.token, sizeof(blane.token), "%s", secret);
    blane.slot = stats.slot;
    LARGE_INTEGER now;
    QueryPerformanceCounter(&now);
    blane.nonce = ((uint64_t)now.QuadPart * 11400714819323198485ULL) ^ GetTickCount64() ^
                  ((uint64_t)stats.slot << 56);
}
/* Where a record of such a name was put last: the pieces on their way are asked for many times a step. A guess, written
 * under the lock and checked at each look. */
static unsigned short blane_hint[4096];
static unsigned short *blane_hint_of(const unsigned char id[BLANE_ID]) {
    return &blane_hint[id[0] | (id[1] & 15u) << 8];
}
static blane_record *blane_find(const unsigned char id[BLANE_ID]) {
    blane_record *likely = &blane.records[*blane_hint_of(id)];
    if (likely->used && !memcmp(likely->id, id, BLANE_ID)) {
        return likely;
    }
    for (unsigned i = 0; i < BLANE_RECORDS; i++) {
        if (blane.records[i].used && !memcmp(blane.records[i].id, id, BLANE_ID)) {
            return &blane.records[i];
        }
    }
    return NULL;
}
/* X4MP_LANE_UNREAD=0, the red game: a piece that came may be thrown out before its name did. */
static int blane_keeps_unread(void) {
    static int is_on = -1;
    if (is_on < 0) {
        char value[4];
        is_on = GetEnvironmentVariableA("X4MP_LANE_UNREAD", value, sizeof(value)) != 1 || value[0] != '0';
    }
    return is_on;
}
/* When room is short a record of class 0 goes first, one of class 3 not at all. A piece that came is not read before the record
 * that names it came, too, and that one waits for every older piece of its PC. MEASURED (the shipped lane over a line that is
 * gone for 0.7 s every 6 s): one piece stood 2,300 steps, and 36 behind it, which every PC had confirmed, were no longer there
 * when their names came: that is out of step for good. */
static unsigned blane_class(const blane_record *r) {
    if (!r->whole || (r->own && !r->ok)) {
        return 3; /* on its way */
    }
    if (!r->order || !blane_keeps_unread()) {
        return 0; /* read; or, as before, whatever is the oldest */
    }
    if (!r->piece || (r->piece & BLANE_NAMED)) {
        return r->piece && r->own ? 1 : 2; /* an own one that one other PC alone reads; a player's plan, or such a one of theirs */
    }
    /* an own one is read here as well, in the step its name comes; what so many later ones passed has no name to come */
    return r->piece + BLANE_PASSES > blane.read_to[r->from] ? 3 : 2;
}
/* A free entry for a record of length bytes, evicting records nobody waits for, of each class the oldest first; NULL: no room. */
static blane_record *blane_room(unsigned length) {
    for (;;) {
        blane_record *free_one = NULL, *out = NULL, *oldest = NULL;
        for (unsigned i = 0; i < BLANE_RECORDS; i++) {
            blane_record *r = &blane.records[i];
            if (!r->used) {
                free_one = free_one ? free_one : r;
                continue;
            }
            const unsigned class = blane_class(r);
            if ((!r->own || r->ok) && r->whole && (!oldest || r->order < oldest->order)) {
                oldest = r;
            }
            if (class < 3u && (!out || class < blane_class(out) || (class == blane_class(out) && r->order < out->order))) {
                out = r;
            }
        }
        if (free_one && blane.bytes + length <= BLANE_STORE_MAX) {
            return free_one;
        }
        blane.kept += oldest && blane_class(oldest) == 3u;
        if (!out) {
            return NULL;
        }
        blane_free(out);
        ++blane.evicted;
    }
}
/* A whole record: whether it is a part of a sector owners' piece (session/own_snap/piece_lane.h own_snap_part), whose, and its
 * number. */
static void blane_is_piece(blane_record *r) {
    uint32_t from = 0;
    if (r->length > 24u && !memcmp(r->bytes, "X4PC", 4)) {
        memcpy(&from, r->bytes + 4, sizeof(from));
        memcpy(&r->piece, r->bytes + 8, sizeof(r->piece));
    }
    r->from = from < BLANE_PLACES ? from : 0u;
}
/* The piece `number` of this player's was read. Caller holds the lock. */
__attribute__((unused)) static void blane_read_piece(unsigned from, uint64_t number) {
    if (from < BLANE_PLACES && !(number & BLANE_NAMED) && number > blane.read_to[from]) {
        blane.read_to[from] = number;
    }
}
static blane_record *blane_new(const unsigned char id[BLANE_ID], unsigned length) {
    if (!length || length > BLANE_RECORD_MAX) {
        return NULL;
    }
    blane_record *r = blane_room(length);
    if (!r) {
        return NULL;
    }
    r->bytes = malloc(length);
    r->chunks = (length + BLANE_CHUNK - 1u) / BLANE_CHUNK;
    r->seen = calloc(r->chunks, 1);
    if (!r->bytes || !r->seen) {
        free(r->bytes);
        free(r->seen);
        r->bytes = r->seen = NULL;
        return NULL;
    }
    r->used = 1;
    *blane_hint_of(id) = (unsigned short)(r - blane.records);
    memcpy(r->id, id, BLANE_ID);
    r->length = length;
    r->order = ++blane.order;
    blane.bytes += length;
    return r;
}

/* ---- Text ---- */

static void blane_hex(const unsigned char *b, unsigned n, char *out) {
    static const char digits[] = "0123456789abcdef";
    for (unsigned i = 0; i < n; i++) {
        out[2 * i] = digits[b[i] >> 4];
        out[2 * i + 1] = digits[b[i] & 15u];
    }
    out[2 * n] = 0;
}
static int blane_nibble(char c) {
    return c >= '0' && c <= '9' ? c - '0' : c >= 'a' && c <= 'f' ? c - 'a' + 10 : -1;
}
/* Exactly 2n lowercase hex characters into n bytes. */
static int blane_unhex(const char *s, size_t length, unsigned char *out, unsigned n) {
    if (length != 2u * (size_t)n) {
        return 0;
    }
    for (unsigned i = 0; i < n; i++) {
        int hi = blane_nibble(s[2 * i]), lo = blane_nibble(s[2 * i + 1]);
        if (hi < 0 || lo < 0) {
            return 0;
        }
        out[i] = (unsigned char)(hi << 4 | lo);
    }
    return 1;
}
/* A canonical decimal (no sign, no leading zero) of the whole field. */
static int blane_decimal(const char *s, size_t length, uint64_t *value) {
    if (!length || length > 19 || (length > 1 && s[0] == '0')) {
        return 0;
    }
    uint64_t v = 0;
    for (size_t i = 0; i < length; i++) {
        if (s[i] < '0' || s[i] > '9') {
            return 0;
        }
        v = v * 10u + (uint64_t)(s[i] - '0');
    }
    *value = v;
    return 1;
}

/* ---- Sending ---- */

/* X4MP_V3_PROBE part 32: a portion's datagrams are gathered and a lane (rust/x4/src/ahead.rs) sends them beside the step.
 * MEASURED (w3-prof-busy, two players, sharing on, Proton): five a step, and the frame thread stood 1.2 % of the step in
 * send(). Which step a record is taken in is one for all and told in an input, so when a datagram leaves changes nothing
 * of the world. The lane is joined before the next portion is gathered: by then it is through long ago. */
static struct {
    int is_open;     /* a portion is gathered now: the frame thread's, under the lane's lock */
    unsigned n;      /* its datagrams */
    uint64_t beside; /* of all portions, those handed over */
    int size[BLANE_OUT];
    char text[BLANE_OUT][BLANE_DATAGRAM_MAX];
} blane_out;
static int blane_beside_test; /* tests: gathered as with the part on */
/* The lane's job. The gate takes the socket away before it waits for this job and closes it (core/gate/owned.h). */
static void blane_out_job(void) {
    for (unsigned i = 0; i < blane_out.n; i++) {
        const SOCKET now = *(volatile SOCKET *)&connection;
        if (now != INVALID_SOCKET) {
            send(now, blane_out.text[i], blane_out.size[i], 0);
        }
    }
}
/* The next datagrams are gathered, if the part is on: 1. */
static int blane_out_open(void) {
    const int is_on = x4_v3_probe(V3_PROBE_SENDS) == 2 || blane_beside_test;
    if (is_on) {
        (void)x4_ahead_join(X4_AHEAD_SENDS);
        blane_out.n = 0;
        blane_out.is_open = 1;
    }
    return is_on;
}
/* What was gathered goes to the lane; without one it leaves here. */
static void blane_out_close(void) {
    blane_out.is_open = 0;
    if (!blane_out.n) {
        return;
    }
    if (x4_ahead_start(X4_AHEAD_SENDS, blane_out_job)) {
        blane_out.beside += blane_out.n;
        x4_v3_probe_count(V3_PROBE_SENDS, -1);
    } else {
        blane_out_job();
    }
}
static void blane_send(const char *text, int n) {
    if (n <= 0 || (unsigned)n > BLANE_DATAGRAM_MAX || connection == INVALID_SOCKET) {
        return;
    }
    if (blane_out.is_open && blane_out.n < BLANE_OUT) {
        memcpy(blane_out.text[blane_out.n], text, (size_t)n);
        blane_out.size[blane_out.n++] = n;
    } else {
        send(connection, text, n, 0);
    }
    ++blane.sent;
}
static uint64_t (*blane_us_test)(void); /* tests: the clock of the portions and stamps */
static uint64_t blane_us(void) {
    LARGE_INTEGER now, frequency;
    if (blane_us_test) {
        return blane_us_test();
    }
    QueryPerformanceCounter(&now);
    QueryPerformanceFrequency(&frequency);
    return (uint64_t)(now.QuadPart / frequency.QuadPart) * 1000000u +
           (uint64_t)(now.QuadPart % frequency.QuadPart) * 1000000u / (uint64_t)frequency.QuadPart;
}
/* The bytes of `count` chunks of a record of `length` bytes from chunk `index` on. */
static unsigned blane_span(unsigned length, unsigned index, unsigned count) {
    const unsigned at = index * BLANE_CHUNK, n = length - at;
    return n < count * BLANE_CHUNK ? n : count * BLANE_CHUNK;
}
/* One or two chunks as they are; with `ask` the relay answers how long the datagram stood in line. */
static void blane_send_run(const blane_record *r, unsigned index, unsigned count, int ask) {
    char text[BLANE_DATAGRAM_MAX + 1], id[2 * BLANE_ID + 1];
    const unsigned n = blane_span(r->length, index, count);
    const uint64_t now = ask ? blane_us() : 0;
    const unsigned stamp = ask ? (unsigned)(now / 1000u % 999999999u) + 1u : 0u;
    blane_hex(r->id, BLANE_ID, id);
    const int head = snprintf(text, sizeof(text), "NGBR|1|%s|%u|%s|%u|%u|%u|", secret, stats.slot, id, r->length, index, stamp);
    if (head <= 0 || (size_t)head + n >= sizeof(text)) {
        return;
    }
    memcpy(text + head, r->bytes + index * BLANE_CHUNK, n);
    blane_send(text, head + (int)n);
    if (ask && !blane.asked_us) {
        blane.asked_us = now;
    }
}
static void blane_send_chunk(const blane_record *r, unsigned index) {
    char text[BLANE_DATAGRAM_MAX + 1], id[2 * BLANE_ID + 1];
    blane_hex(r->id, BLANE_ID, id);
    const unsigned at = index * BLANE_CHUNK, n = r->length - at < BLANE_CHUNK ? r->length - at : BLANE_CHUNK;
    int head =
            snprintf(text, sizeof(text), "NGBL|1|%s|%u|%s|%u|%u|", secret, stats.slot, id, r->length, index);
    if (head <= 0 || (size_t)head + 2u * n >= sizeof(text)) {
        return;
    }
    blane_hex(r->bytes + at, n, text + head);
    blane_send(text, head + (int)(2u * n));
}
static void blane_send_word(const char *kind, const unsigned char id[BLANE_ID], unsigned length) {
    char text[160], hex[2 * BLANE_ID + 1];
    blane_hex(id, BLANE_ID, hex);
    int n = length ? snprintf(text, sizeof(text), "%s|1|%s|%u|%s|%u", kind, secret, stats.slot, hex, length)
                   : snprintf(text, sizeof(text), "%s|1|%s|%u|%s", kind, secret, stats.slot, hex);
    if (n > 0 && (size_t)n < sizeof(text)) {
        blane_send(text, n);
    }
}

/* ---- Entry points ---- */

static void blane_base(blane_record *r);
/* An own record: its name into id. 1: sending (or offered); 2: every present client holds it already (the
 * relay said so for these bytes); 0: refused (the lane is off, too long, no room). */
static int blane_put(const unsigned char *bytes, unsigned n, unsigned char id[BLANE_ID]) {
    unsigned char digest[32];
    int result = 0;
    if (!bytes || !n || n > BLANE_RECORD_MAX) {
        return 0;
    }
    lockstep_sha256(bytes, n, digest);
    memcpy(id, digest, BLANE_ID);
    AcquireSRWLockExclusive(&blane.lock);
    blane_session();
    if (blane.on) {
        blane_record *r = blane_find(id);
        if (r && r->whole && r->length == n) {
            if (r->own && r->ok) {
                result = 2;
            } else { /* the same bytes again, or another client's: an offer, chunks only if the relay asks */
                r->own = 1;
                r->ok = 0;
                r->offer = 1;
                r->sent_ms = 0;
                r->tries = 0;
                r->order = ++blane.order;
                ++blane.offers;
                result = 1;
            }
        } else {
            if (r) {
                blane_free(r);
            }
            r = blane_new(id, n);
            if (r) {
                memcpy(r->bytes, bytes, n);
                memset(r->seen, 1, r->chunks);
                r->have = r->chunks;
                r->whole = r->own = 1;
                r->put_ms = blane.now_ms;
                blane_is_piece(r);
                blane_base(r);
                result = 1;
            }
        }
    }
    if (result) {
        ++blane.puts;
    } else {
        ++blane.refused;
    }
    ReleaseSRWLockExclusive(&blane.lock);
    return result;
}
/* An own record of the sector owners (session/own_snap/piece_lane.h): as blane_put, but what a player does goes first. */
__attribute__((unused)) static int blane_put_behind(const unsigned char *bytes, unsigned n,
                                                    unsigned char id[BLANE_ID]) {
    const int result = blane_put(bytes, n, id);
    AcquireSRWLockExclusive(&blane.lock);
    blane_record *r = result ? blane_find(id) : NULL;
    if (r) {
        r->behind = 1;
    }
    ReleaseSRWLockExclusive(&blane.lock);
    return result;
}
/* Whether every present client holds this client's record (NGBLOK). */
static int blane_ok(const unsigned char id[BLANE_ID]) {
    AcquireSRWLockShared(&blane.lock);
    const blane_record *r = blane_find(id);
    int ok = r && r->own && r->ok;
    ReleaseSRWLockShared(&blane.lock);
    return ok;
}
/* Which of blane.took counts now. Caller holds the lock. */
static unsigned blane_took_now(void) {
    const ULONGLONG at = blane.now_ms / BLANE_TOOK_MS;
    const unsigned i = (unsigned)(at % BLANE_TOOK);
    if (blane.took[i].at != at) {
        memset(&blane.took[i], 0, sizeof(blane.took[i]));
        blane.took[i].at = at;
    }
    return i;
}
/* Every client has an own record now: its chunks that went count for what the line takes. One the relay knew already or that
 * went as a change of base says nothing about the line. Caller holds the lock. */
static void blane_took(const blane_record *r) {
    const unsigned went = r->next * BLANE_CHUNK;
    blane.took[blane_took_now()].bytes += r->based ? 0u : went < r->length ? went : r->length;
}
/* A step begins: the bytes its burst has room for count, too, but only when it is more than at the begin. Else no NGBLGO has
 * said yet that the line takes as much, or it takes less. Caller holds the lock. */
static void blane_may(void) {
    const int is_known = blane.raw && blane.burst > BLANE_BURST;
    const unsigned i = blane_took_now();
    blane.took[i].may += is_known ? blane.burst * BLANE_RUN * BLANE_CHUNK : 0u;
    ++blane.took[i].pumps;
}
/* Steps that begin while an answer is on its way, as the last second had them. Caller holds the lock. */
static unsigned blane_steps_away(void) {
    unsigned pumps = 0;
    const ULONGLONG at = blane.now_ms / BLANE_TOOK_MS;
    for (unsigned i = 0; i < BLANE_TOOK; i++) {
        pumps += at - blane.took[i].at < BLANE_TOOK ? blane.took[i].pumps : 0u;
    }
    return (unsigned)((uint64_t)pumps * blane.answer / 1000u);
}
/* Bytes on their way that just fill the line, for as long as an answer takes: what reached every client in the last second and a
 * quarter more, or what the bursts of that second had room for, whichever is more. The first never says more than was asked of
 * the line, and who asks goes by it; the burst grows only when a step used it whole and the player's input behind it still did
 * not wait. 0 while the relay has not said how long an answer takes. */
__attribute__((unused)) static uint64_t blane_fills(void) {
    uint64_t bytes = 0, may = 0;
    AcquireSRWLockShared(&blane.lock);
    const ULONGLONG at = blane.now_ms / BLANE_TOOK_MS;
    for (unsigned i = 0; i < BLANE_TOOK; i++) {
        const int is_now = at - blane.took[i].at < BLANE_TOOK;
        bytes += is_now ? blane.took[i].bytes : 0u;
        may += is_now ? blane.took[i].may : 0u;
    }
    bytes = bytes * blane.answer / 1000u * 5u / 4u;
    may = may * blane.answer / 1000u;
    ReleaseSRWLockShared(&blane.lock);
    return bytes > may ? bytes : may;
}
/* A whole record's bytes copied into out (capacity bytes): its length, 0 when not held (or too long). */
static unsigned blane_get(const unsigned char id[BLANE_ID], unsigned char *out, unsigned capacity) {
    unsigned n = 0;
    AcquireSRWLockExclusive(&blane.lock);
    const blane_record *r = blane_find(id);
    if (r && r->whole && r->length <= capacity) {
        memcpy(out, r->bytes, r->length);
        n = r->length;
    }
    if (n) {
        ++blane.gets;
    } else {
        ++blane.missing;
    }
    ReleaseSRWLockExclusive(&blane.lock);
    return n;
}
/* "ok", "sending", "whole" (held, not this client's own), or NULL. */
static const char *blane_held(const unsigned char id[BLANE_ID]) {
    AcquireSRWLockShared(&blane.lock);
    const blane_record *r = blane_find(id);
    const char *state = !r ? NULL : r->own ? (r->ok ? "ok" : "sending") : r->whole ? "whole" : "partial";
    ReleaseSRWLockShared(&blane.lock);
    return state;
}
/* An own record of the same length as one every client holds already (the newest own one with NGBLOK, e.g.
 * the same plan confirmed again with a new base fingerprint) goes as a change of it: only the chunks that
 * differ. */
static void blane_base(blane_record *r) {
    const blane_record *b = NULL;
    for (unsigned i = 0; i < BLANE_RECORDS; i++) {
        const blane_record *c = &blane.records[i];
        if (c != r && c->used && c->own && c->ok && c->whole && c->length == r->length &&
            (!b || c->order > b->order)) {
            b = c;
        }
    }
    unsigned char *same = b ? calloc(r->chunks, 1) : NULL;
    unsigned equal = 0;
    for (unsigned i = 0; same && i < r->chunks; i++) {
        const unsigned at = i * BLANE_CHUNK, n = r->length - at < BLANE_CHUNK ? r->length - at : BLANE_CHUNK;
        same[i] = !memcmp(r->bytes + at, b->bytes + at, n);
        equal += same[i];
    }
    if (!equal) {
        free(same);
        return;
    }
    r->based = 1;
    r->same = same;
    memcpy(r->base, b->id, BLANE_ID);
    ++blane.based;
}
/* The change-of-base offer: NGBLO with the base's name and the bits of the chunks taken from it. */
static void blane_send_base(const blane_record *r) {
    char text[BLANE_DATAGRAM_MAX + 1], id[2 * BLANE_ID + 1], base[2 * BLANE_ID + 1];
    unsigned char bits[(BLANE_CHUNKS_MAX + 7u) / 8u];
    const unsigned size = (r->chunks + 7u) / 8u;
    memset(bits, 0, size);
    for (unsigned i = 0; i < r->chunks; i++) {
        bits[i / 8u] |= (unsigned char)(r->same[i] << (i % 8u));
    }
    blane_hex(r->id, BLANE_ID, id);
    blane_hex(r->base, BLANE_ID, base);
    int n = snprintf(text, sizeof(text), "NGBLO|1|%s|%u|%s|%u|%s|", secret, stats.slot, id, r->length, base);
    if (n > 0 && (size_t)n + 2u * size < sizeof(text)) {
        blane_hex(bits, size, text + n);
        blane_send(text, n + (int)(2u * size));
    }
}
/* The chunks from `index` on, `count` at most, one or two a datagram; how many datagrams. */
static unsigned blane_send_runs(const blane_record *r, unsigned index, unsigned count) {
    unsigned sent = 0;
    for (const unsigned end = index + count; index < end; index += BLANE_RUN, ++sent) {
        blane_send_run(r, index, end - index < BLANE_RUN ? 1u : BLANE_RUN, 0);
    }
    return sent;
}
/* A step begins `gap` ms after the one before. A stall counts as BLANE_STALL_MS: in a game whose every step is that long all
 * waits would else be those of 30 steps a second. */
static void blane_step_took(ULONGLONG gap) {
    blane.step_ms8 += (gap < BLANE_STALL_MS ? (unsigned)gap : BLANE_STALL_MS) - blane.step_ms8 / 8u;
}
/* `n`, which is meant for a step of BLANE_STEP_MS, for a step as long as they are now; never less. MEASURED (m70q-host, four
 * games on one PC, 7.5 steps a second): 16 datagrams a step were 135 KB a second, and the line lay idle between the steps. */
static unsigned blane_by_step(unsigned n) {
    const unsigned least = 8u * BLANE_STEP_MS, most = BLANE_STEP_MOST * least;
    const unsigned now = blane.step_ms8 < least ? least : blane.step_ms8 > most ? most : blane.step_ms8;
    return n * now / least;
}
/* Another client's record that gets nothing more: what is missing is asked for. */
static void blane_gaps(ULONGLONG now) {
    char text[160], id[2 * BLANE_ID + 1];
    for (unsigned i = 0; i < BLANE_RECORDS; i++) {
        blane_record *r = &blane.records[i];
        const ULONGLONG wait = (ULONGLONG)blane_by_step(BLANE_GAP_MS) << (r->tries < 5u ? r->tries : 5u);
        if (!r->used || r->own || r->whole || now - r->sent_ms < wait) {
            continue;
        }
        blane_hex(r->id, BLANE_ID, id);
        for (unsigned index = 0, asked = 0; index < r->chunks && asked < BLANE_GAPS; index++) {
            const unsigned from = index;
            while (index < r->chunks && !r->seen[index]) {
                index++;
            }
            if (index > from) {
                const int n = snprintf(text, sizeof(text), "NGBLGP|1|%s|%u|%s|%u|%u", secret, stats.slot, id, from,
                                       index - from);
                blane_send(text, n);
                ++asked;
                ++blane.gaps;
            }
        }
        r->sent_ms = now;
        ++r->tries;
    }
}
/* The relay misses these chunks of an own record: again, if they went already; most of a long one as a round of its own. */
static void blane_missed(blane_record *r, uint64_t index, uint64_t count) {
    if (index >= r->next || !count || count > BLANE_CHUNKS_MAX) {
        return;
    }
    count = count < r->next - index ? count : r->next - index;
    if (count > BLANE_GAP_CHUNKS && r->next >= r->chunks) {
        r->next = (unsigned)index;
        r->based = 0;
        return;
    }
    const unsigned sent = blane_send_runs(r, (unsigned)index, count < BLANE_GAP_CHUNKS ? (unsigned)count : BLANE_GAP_CHUNKS);
    blane.left -= sent < blane.left ? sent : blane.left; /* they are of this step's */
}
/* What so many looks at the socket take longer than in a step of BLANE_STEP_MS: an X4 reads it about once a step. */
static ULONGLONG blane_longer(unsigned looks) {
    return (ULONGLONG)looks * (blane_by_step(BLANE_STEP_MS) - BLANE_STEP_MS);
}
/* The OK of a round is late after so many ms. Three looks lie on its way: the other's at the chunks, the relay's word of its
 * own, and ours. MEASURED (s71-busy, 6.7 steps a second): with 700 ms it was late every 20 to 70 steps on a line that took
 * all, and each time the burst fell from up to 16 to 8. */
static ULONGLONG blane_ok_ms(void) {
    const ULONGLONG slow = 100u + (ULONGLONG)blane.answer * 3u / 2u;
    return (slow > BLANE_RESEND_MS ? slow : BLANE_RESEND_MS) + blane_longer(3);
}
/* At most `burst` from now on: the line's end was met. What it does next is looked at anew. */
static void blane_fewer(unsigned burst) {
    burst = burst < BLANE_BURST_LEAST ? BLANE_BURST_LEAST : burst;
    blane.burst = blane.burst < burst ? blane.burst : burst;
    blane.met = 1;
    blane.good = blane.looks = 0;
    blane.low = UINT32_MAX;
}
/* X4MP_LANE_FIRST=0, the red game: the record everything waits for stands behind what came later and goes again later each
 * time, as all others. */
static int blane_has_first(void) {
    static int is_on = -1;
    if (is_on < 0) {
        char value[4];
        is_on = GetEnvironmentVariableA("X4MP_LANE_FIRST", value, sizeof(value)) != 1 || value[0] != '0';
    }
    return is_on;
}
/* The own record everything waits for, NULL: none is late. What this PC tells of its sectors goes in the order of its pieces, so
 * the oldest without its OK holds up all that came behind it, and it goes first once its OK is late. */
static const blane_record *blane_first(ULONGLONG now) {
    const blane_record *first = NULL;
    for (unsigned i = 0; blane_has_first() && i < BLANE_RECORDS; i++) {
        const blane_record *r = &blane.records[i];
        first = r->used && r->own && !r->ok && (!first || r->order < first->order) ? r : first;
    }
    return first && now - first->put_ms >= blane_ok_ms() ? first : NULL;
}
/* One own record's round: its chunks (a change of base: its offer first, then the chunks that differ), at
 * most *budget datagrams this portion, again every BLANE_RESEND_MS until NGBLOK. */
static void blane_round(blane_record *r, ULONGLONG now, unsigned *budget, int is_first) {
    if (r->next >= r->chunks) { /* a round is out: the next one after the resend time */
        if (now - r->sent_ms < blane_ok_ms() << (is_first ? 0u : r->tries < 2u ? r->tries : 2u)) {
            return;
        }
        ++r->tries;
        blane.firsts += is_first != 0;
        blane_fewer(blane_by_step(BLANE_BURST)); /* its answer is late: no more than that in this step, too */
        *budget = *budget < blane.burst ? *budget : blane.burst;
        blane.left = 0;
        if (blane.raw) { /* its end alone: who has the rest says so, who has not asks for it */
            const unsigned last = (r->chunks - 1u) / BLANE_RUN * BLANE_RUN;
            ++blane.rounds;
            *budget -= blane_send_runs(r, last, r->chunks - last);
            r->sent_ms = now;
            return;
        }
        r->next = 0;
    }
    if (!r->next) {
        ++blane.rounds;
        if (r->based) {
            blane_send_base(r);
            --*budget;
        }
    }
    while (*budget && r->next < r->chunks) {
        const unsigned i = r->next++;
        if (r->based && r->same[i]) {
            continue;
        }
        --*budget;
        if (!blane.raw) {
            blane_send_chunk(r, i);
            continue;
        }
        const unsigned two = r->next < r->chunks && !(r->based && r->same[r->next]);
        r->next += two;
        blane_send_run(r, i, 1u + two, blane.ask);
        blane.ask = 0;
    }
    if (r->next >= r->chunks) {
        r->sent_ms = now;
    }
}
/* The own record that goes after `last` (NULL: the first) of those not yet OK: the one everything waits for, then a player's
 * before the sector owners', each in the order they came. */
static int blane_before(const blane_record *a, const blane_record *b, const blane_record *first) {
    if (a == first || b == first) {
        return a == first && b != first;
    }
    return a->behind != b->behind ? !a->behind : a->order < b->order;
}
static blane_record *blane_next(const blane_record *last, const blane_record *first) {
    blane_record *next = NULL;
    for (unsigned i = 0; i < BLANE_RECORDS; i++) {
        blane_record *r = &blane.records[i];
        if (r->used && r->own && !r->ok && (!last || blane_before(last, r, first)) &&
            (!next || blane_before(r, next, first))) {
            next = r;
        }
    }
    return next;
}
/* A portion of this step's datagrams: each own record not yet OK, its chunks or its offer, again every BLANE_RESEND_MS.
 * Half of the step's burst, but at least BLANE_BURST: a slow line never has more, and a fast one has room for it. */
static void blane_portion(ULONGLONG now) {
    const unsigned half = (blane.burst + 1u) / 2u, most = half > BLANE_BURST ? half : BLANE_BURST;
    const unsigned portion = blane.left < most ? blane.left : most;
    unsigned budget = portion;
    const int is_beside = blane_out_open();
    const blane_record *first = blane_first(now);
    blane.left -= portion;
    for (blane_record *r = blane_next(NULL, first); r && budget; r = blane_next(r, first)) {
        if (r->offer) {
            if (!r->sent_ms || now - r->sent_ms >= BLANE_RESEND_MS) {
                blane_send_word("NGBLO", r->id, r->length);
                r->sent_ms = now;
                --budget;
            }
            continue;
        }
        blane_round(r, now, &budget, r == first);
    }
    if (is_beside) {
        blane_out_close();
    }
    blane.left = budget ? 0u : blane.left; /* budget left: nothing more to send */
    blane.used = !budget && !blane.left;
    blane.portion_us = blane_us();
}
/* Between two steps' pumps, whenever the relay's socket is read: the next portion when its time has come. */
static void blane_breathe(void) {
    if (!blane.left || connection == INVALID_SOCKET) {
        return; /* read without the lock: only the main thread writes it */
    }
    AcquireSRWLockExclusive(&blane.lock);
    if (blane.on && blane.left && blane_us() - blane.portion_us >= BLANE_PORTION_US) {
        blane_portion(blane.now_ms);
    }
    ReleaseSRWLockExclusive(&blane.lock);
}
/* The most a step may have now: this client's share, or all the line takes. Caller holds the lock. */
static unsigned blane_top(void) {
    const unsigned all = blane_by_step(BLANE_BURST_MOST), top = blane.end && blane.end < all ? blane.end : all;
    return blane.hurry && top > blane.most ? top : blane.most;
}
/* More from now on: one a step; half more for a player who waits, when it is all of its share that goes, so that nothing speaks
 * for a line that is nearly full. */
static void blane_more(void) {
    const int has_share = blane.hurry && blane.burst >= blane.most;
    blane.burst += has_share ? blane.burst / 2u : blane_by_step(1);
    blane.burst = blane.burst > blane_top() ? blane_top() : blane.burst;
    blane.good = 0;
}
/* The line is full. When it is more than a share that filled it, it goes on with the share, and never so far again. */
static void blane_is_full(void) {
    const unsigned less = blane.burst - (blane.burst + 3u) / 4u;
    if (blane.hurry && blane.burst > blane.most) {
        blane.end = less;
        blane_fewer(blane.most);
        return;
    }
    blane_fewer(blane.low > blane_by_step(BLANE_FULL_MS) ? (blane.burst + 1u) / 2u : less);
}
/* A player waits for a sector this client hands over, or (`on` 0) does not any more; asked in every step. */
__attribute__((unused)) static void blane_hurry(int on) {
    AcquireSRWLockExclusive(&blane.lock);
    if (on && !blane.hurry) {
        blane.hurry = 1;
        ++blane.hurries;
        if (blane.raw && blane.burst >= blane.most) {
            blane_more();
        }
    } else if (!on && blane.hurry) {
        blane.hurry = 0;
        blane.burst = blane.burst < blane.most ? blane.burst : blane.most;
        blane.good = 0;
    }
    ReleaseSRWLockExclusive(&blane.lock);
}
/* NGBLGO: how the line takes what this client sends. One more a step only once the answers to the last one more are in: they
 * come an answer's time later, and a burst that grew with every one of them had long passed the line's end when the first
 * said so; what stood in the line by then held up the player's own packets. */
static void blane_go(unsigned queue, unsigned late, unsigned most, unsigned answer) {
    ++blane.goes;
    blane.asked_us = 0;
    blane.queue = queue;
    blane.answer = answer;
    blane.most = blane_by_step(most < BLANE_BURST ? BLANE_BURST : most > BLANE_BURST_MOST ? BLANE_BURST_MOST : most);
    /* a player's input is read once a step, so in a longer one it may stand longer in the line */
    const unsigned waits = blane_by_step(BLANE_QUEUE_MS);
    blane.low = queue < blane.low ? queue : blane.low;
    blane.good += queue <= waits && blane.full;
    ++blane.looks;
    if (late != blane.late) {
        blane.late = late;
        blane_fewer(blane_by_step(BLANE_BURST));
    } else if (blane.looks >= BLANE_LOOK && blane.low > waits) {
        /* the line is full: every answer said so */
        blane_is_full();
    } else if (blane.good >= (blane.met ? BLANE_CALM : 1u) && blane.good >= blane_steps_away()) {
        blane_more();
    }
    if (blane.looks >= BLANE_LOOK) {
        blane.looks = 0;
        blane.low = UINT32_MAX;
    }
    blane.burst = blane.burst > blane_top() ? blane_top() : blane.burst;
}
static void blane_send_plain(const char *kind) {
    char text[64];
    const int n = snprintf(text, sizeof(text), "%s|1|%s|%u", kind, secret, stats.slot);
    if (n > 0 && (size_t)n < sizeof(text)) {
        blane_send(text, n);
    }
}
/* Every step: the hello until NGBLON, then this step's datagrams, blane.burst at most, the first portion now. */
static void blane_pump(ULONGLONG now) {
    if (connection == INVALID_SOCKET || !stats.slot) {
        return;
    }
    AcquireSRWLockExclusive(&blane.lock);
    blane_session();
    blane_step_took(now - blane.now_ms);
    blane.now_ms = now;
    if (!blane.on) {
        if (!blane.hello_ms || now - blane.hello_ms >= BLANE_HELLO_MS) {
            char text[128];
            int n = snprintf(text, sizeof(text), "NGBLHI|1|%s|%u|%016llx", secret, stats.slot,
                             (unsigned long long)blane.nonce);
            if (n > 0 && (size_t)n < sizeof(text)) {
                blane_send(text, n);
                blane_send_plain("NGBLRW");
            }
            blane.hello_ms = now;
        }
        ReleaseSRWLockExclusive(&blane.lock);
        return;
    }
    if (!blane.raw && blane.raw_asks < BLANE_RAW_ASKS && now - blane.hello_ms >= BLANE_HELLO_MS) {
        blane_send_plain("NGBLRW"); /* the answer to the one beside the hello was lost, or never comes */
        ++blane.raw_asks;
        blane.hello_ms = now;
    }
    if (blane.asked_us && blane_us() - blane.asked_us > (BLANE_GO_MS + blane_longer(2)) * 1000u) {
        blane_fewer(blane.burst / 2u);
        blane.asked_us = 0;
    }
    if (blane.raw) {
        blane_gaps(now);
    }
    blane.left = blane.raw ? blane.burst : BLANE_BURST;
    blane.rushed += blane.raw && blane.hurry && blane.burst > blane.most;
    blane_may();
    blane.ask = 1;
    blane.full = blane.used; /* asked between two steps: an answer may come between two portions of one */
    blane_portion(now);
    ReleaseSRWLockExclusive(&blane.lock);
}

/* ---- Receiving ---- */

/* The fields of text after `prefix`, split at '|' into at most max (pointers and lengths); their count. */
static unsigned blane_fields(const char *text, size_t length, const char *field[], size_t size[],
                             unsigned max) {
    unsigned count = 0;
    size_t start = 0;
    for (size_t i = 0; i <= length && count < max; i++) {
        if (i == length || text[i] == '|') {
            field[count] = text + start;
            size[count++] = i - start;
            start = i + 1;
        }
    }
    return count;
}
/* A record of another client with every chunk here: whole and acknowledged when its SHA-256 is its name, else
 * emptied (the next round brings the chunks again). */
static void blane_complete(blane_record *r) {
    if (r->have < r->chunks) {
        return;
    }
    unsigned char digest[32];
    lockstep_sha256(r->bytes, r->length, digest);
    if (memcmp(digest, r->id, BLANE_ID)) {
        ++blane.bad;
        memset(r->seen, 0, r->chunks);
        r->have = 0;
        return;
    }
    r->whole = 1;
    r->order = ++blane.order;
    blane_is_piece(r);
    ++blane.wholes;
    blane_send_word("NGBLACK", r->id, 0);
    ++blane.acks;
}
/* A chunk of another client's record (NGBLF, after "<to>|"), or one or two as they are (NGBRF: raw): kept; the ack once
 * the record is whole. */
static void blane_chunk(const char *field[], const size_t size[], int raw) {
    unsigned char id[BLANE_ID];
    uint64_t length = 0, index = 0, from = 0;
    if (!blane_decimal(field[0], size[0], &from) || !blane_unhex(field[1], size[1], id, BLANE_ID) ||
        !blane_decimal(field[2], size[2], &length) || !blane_decimal(field[3], size[3], &index) || !length ||
        length > BLANE_RECORD_MAX || index >= (length + BLANE_CHUNK - 1u) / BLANE_CHUNK) {
        ++blane.bad;
        return;
    }
    const unsigned at = (unsigned)index * BLANE_CHUNK, one = blane_span((unsigned)length, (unsigned)index, 1u);
    const unsigned count = raw && size[4] > one ? BLANE_RUN : 1u;
    if (raw && size[4] != blane_span((unsigned)length, (unsigned)index, count)) {
        ++blane.bad;
        return;
    }
    blane_record *r = blane_find(id);
    if (r && r->length != length) {
        ++blane.bad;
        return;
    }
    if (r && r->whole) { /* held already: the ack again (the first may be lost) */
        blane_send_word("NGBLACK", id, 0);
        ++blane.acks;
        return;
    }
    if (!r) {
        r = blane_new(id, (unsigned)length);
        if (!r) {
            ++blane.refused;
            return;
        }
    }
    if (raw) {
        memcpy(r->bytes + at, field[4], size[4]);
    } else if (!blane_unhex(field[4], size[4], r->bytes + at, one)) {
        ++blane.bad;
        return;
    }
    r->sent_ms = blane.now_ms;
    r->tries = 0;
    for (unsigned i = (unsigned)index; i < (unsigned)index + count; i++) {
        ++blane.chunks_in;
        if (!r->seen[i]) {
            r->seen[i] = 1;
            ++r->have;
        }
    }
    blane_complete(r);
}
/* Another client's record as a change of base (NGBLFO, after "<to>|"): the chunks the bits name come from the
 * base this client holds; the others arrive as chunks. Without the base: nothing here, the relay sends it
 * whole later. */
static void blane_rebase(const char *field[], const size_t size[]) {
    unsigned char id[BLANE_ID], base_id[BLANE_ID], bits[(BLANE_CHUNKS_MAX + 7u) / 8u];
    uint64_t length = 0, from = 0;
    if (!blane_decimal(field[0], size[0], &from) || !blane_unhex(field[1], size[1], id, BLANE_ID) ||
        !blane_decimal(field[2], size[2], &length) || !length || length > BLANE_RECORD_MAX ||
        !blane_unhex(field[3], size[3], base_id, BLANE_ID)) {
        ++blane.bad;
        return;
    }
    const unsigned chunks = ((unsigned)length + BLANE_CHUNK - 1u) / BLANE_CHUNK;
    const blane_record *base = blane_find(base_id);
    blane_record *r = blane_find(id);
    if (!blane_unhex(field[4], size[4], bits, (chunks + 7u) / 8u) || (r && r->length != length)) {
        ++blane.bad;
        return;
    }
    if (r && r->whole) {
        blane_send_word("NGBLACK", id, 0);
        ++blane.acks;
        return;
    }
    if (!base || !base->whole || base->length != length || (!r && !(r = blane_new(id, (unsigned)length)))) {
        return;
    }
    for (unsigned i = 0; i < chunks; i++) {
        if (bits[i / 8u] >> (i % 8u) & 1u && !r->seen[i]) {
            const unsigned at = i * BLANE_CHUNK,
                           n = r->length - at < BLANE_CHUNK ? r->length - at : BLANE_CHUNK;
            memcpy(r->bytes + at, base->bytes + at, n);
            r->seen[i] = 1;
            ++r->have;
        }
    }
    ++blane.rebased;
    r->sent_ms = blane.now_ms;
    blane_complete(r);
}
/* Whether a datagram carries bytes as they are (NGBRF): 0 and '|' may stand in them, so it is asked before a reader takes
 * a datagram for text. */
static int blane_is_raw(const char *reply, size_t length) {
    return length >= 6u && !memcmp(reply, "NGBRF|", 6);
}
/* One datagram of the relay socket: 1 when it was the lane's (taken or refused), 0 otherwise. */
static int blane_receive(const char *reply, size_t length) {
    blane_breathe();
    const int raw = reply && blane_is_raw(reply, length);
    if (!reply || length < 6 || (!raw && memcmp(reply, "NGBL", 4))) {
        return 0;
    }
    const char *field[10];
    size_t size[10];
    unsigned count = blane_fields(reply, length, field, size, raw ? 8u : 10u);
    uint64_t slot = 0;
    if (count < 4 || size[1] != 1 || field[1][0] != '1' || size[2] != strlen(secret) ||
        memcmp(field[2], secret, size[2]) || !blane_decimal(field[3], size[3], &slot) || slot != stats.slot) {
        return 1; /* another session's or another slot's: ignored */
    }
    AcquireSRWLockExclusive(&blane.lock);
    blane_session();
    uint64_t said[4] = {0};
    if (raw && count == 8 && field[7] + size[7] < reply + length) {
        const char *bytes = field[7] + size[7] + 1; /* behind the eighth '|' */
        field[8] = bytes;
        size[8] = (size_t)(reply + length - bytes);
        blane_chunk(field + 4, size + 4, 1);
    } else if (size[0] == 6 && !memcmp(field[0], "NGBLON", 6) && count == 4) {
        blane.on = 1;
    } else if (size[0] == 6 && !memcmp(field[0], "NGBLRW", 6) && count == 4) {
        blane.raw = 1;
    } else if (size[0] == 6 && !memcmp(field[0], "NGBLGO", 6) && count == 8 && blane_decimal(field[4], size[4], &said[0]) &&
               blane_decimal(field[5], size[5], &said[1]) && blane_decimal(field[6], size[6], &said[2]) &&
               blane_decimal(field[7], size[7], &said[3]) && said[0] <= 60000u && said[1] <= UINT32_MAX && said[2] <= 1000u &&
               said[3] <= 60000u) {
        blane_go((unsigned)said[0], (unsigned)said[1], (unsigned)said[2], (unsigned)said[3]);
    } else if (size[0] == 6 && !memcmp(field[0], "NGBLGP", 6) && count == 7 && blane_decimal(field[5], size[5], &said[0]) &&
               blane_decimal(field[6], size[6], &said[1])) {
        unsigned char id[BLANE_ID];
        blane_record *r = blane_unhex(field[4], size[4], id, BLANE_ID) ? blane_find(id) : NULL;
        if (r && r->own && !r->ok) {
            blane_missed(r, said[0], said[1]);
        }
    } else if (size[0] == 5 && !memcmp(field[0], "NGBLF", 5) && count == 9) {
        blane_chunk(field + 4, size + 4, 0);
    } else if (size[0] == 6 && !memcmp(field[0], "NGBLFO", 6) && count == 9) {
        blane_rebase(field + 4, size + 4);
    } else if (count == 5 && ((size[0] == 6 && !memcmp(field[0], "NGBLOK", 6)) ||
                              (size[0] == 8 && !memcmp(field[0], "NGBLNEED", 8)))) {
        unsigned char id[BLANE_ID];
        blane_record *r = blane_unhex(field[4], size[4], id, BLANE_ID) ? blane_find(id) : NULL;
        if (r && r->own && size[0] == 6) {
            if (!r->ok) {
                ++blane.oks;
                blane_took(r);
                r->order = ++blane.order; /* one that waited long must not go at once: that it is there is asked for once a step */
            }
            r->ok = 1;
        } else if (r && r->own && !r->ok) { /* the relay lacks it: the chunks, now */
            ++blane.needs;
            r->offer = 0;
            r->based = 0;
            r->next = 0;
            r->sent_ms = 0;
            r->tries = 0;
        }
    } else {
        ++blane.bad;
    }
    ReleaseSRWLockExclusive(&blane.lock);
    return 1;
}

/* ---- Status ---- */

/* The BULK_LANE row's fields; oldest: the own record that waits longest for its NGBLOK, 0: none waits. */
static int blane_status(char *out, size_t capacity) {
    AcquireSRWLockShared(&blane.lock);
    unsigned held = 0, own = 0, waiting = 0;
    const blane_record *oldest = NULL;
    for (unsigned i = 0; i < BLANE_RECORDS; i++) {
        const blane_record *r = &blane.records[i];
        held += r->used && r->whole;
        own += r->used && r->own;
        waiting += r->used && r->own && !r->ok;
        oldest = r->used && r->own && !r->ok && (!oldest || r->order < oldest->order) ? r : oldest;
    }
    int n = snprintf(
            out, capacity,
            "on=%d held=%u own=%u waiting=%u bytes=%llu puts=%llu offers=%llu oks=%llu needs=%llu "
            "rounds=%llu acks=%llu sent=%llu chunks_in=%llu wholes=%llu gets=%llu missing=%llu "
            "bad=%llu evicted=%llu refused=%llu based=%llu rebased=%llu "
            "refs_out=%llu refs_in=%llu refs_held=%llu raw=%d burst=%u queue=%u late=%u goes=%llu answer=%u gaps=%llu "
            "step_ms=%u most=%u hurries=%llu rushed=%llu end=%u beside=%llu oldest=%llu oldest_bytes=%u oldest_ms=%llu oldest_again=%u firsts=%llu kept=%llu",
            blane.on, held, own, waiting, (unsigned long long)blane.bytes, (unsigned long long)blane.puts,
            (unsigned long long)blane.offers, (unsigned long long)blane.oks, (unsigned long long)blane.needs,
            (unsigned long long)blane.rounds, (unsigned long long)blane.acks, (unsigned long long)blane.sent,
            (unsigned long long)blane.chunks_in, (unsigned long long)blane.wholes,
            (unsigned long long)blane.gets, (unsigned long long)blane.missing, (unsigned long long)blane.bad,
            (unsigned long long)blane.evicted, (unsigned long long)blane.refused,
            (unsigned long long)blane.based, (unsigned long long)blane.rebased,
            (unsigned long long)blane.refs_out, (unsigned long long)blane.refs_in,
            (unsigned long long)blane.refs_held, blane.raw, blane.burst, blane.queue, blane.late,
            (unsigned long long)blane.goes, blane.answer, (unsigned long long)blane.gaps, blane.step_ms8 / 8u, blane.most,
            (unsigned long long)blane.hurries, (unsigned long long)blane.rushed, blane.end,
            (unsigned long long)blane_out.beside, (unsigned long long)(oldest ? oldest->piece : 0u),
            oldest ? oldest->length : 0u, (unsigned long long)(oldest ? blane.now_ms - oldest->put_ms : 0u),
            oldest ? oldest->tries : 0u, (unsigned long long)blane.firsts, (unsigned long long)blane.kept);
    ReleaseSRWLockShared(&blane.lock);
    return n > 0 && (size_t)n < capacity ? n : 0;
}
/* Whether the lane is on for this session (NGBLON). */
static int blane_armed(void) {
    AcquireSRWLockShared(&blane.lock);
    int on = blane.on && blane.slot == stats.slot && !strcmp(blane.token, secret);
    ReleaseSRWLockShared(&blane.lock);
    return on;
}
#endif /* X4MP_BULK_LANE_H */
