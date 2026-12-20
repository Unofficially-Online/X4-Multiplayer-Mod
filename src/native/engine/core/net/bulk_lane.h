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
 * are the same everywhere. Without NGBLON nothing changes. */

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
 *   NGBLFO|1|<token>|<to>|<from>|<id>|<length>|<base>|<same>   relay: another client's change of base */

#include <stdlib.h>
#include "core/sha256.h"

/* ---- Limits ---- */

#define BLANE_ID 16u /* bytes of a record's name: its SHA-256's first 16 */
#define BLANE_CHUNK 512u /* record bytes a datagram carries (1,024 hex): under 1,200 bytes on the wire */
#define BLANE_DATAGRAM_MAX 1200u
#define BLANE_RECORD_MAX (520u * 1024u) /* a build batch (512 KB) with its check */
#define BLANE_CHUNKS_MAX ((BLANE_RECORD_MAX + BLANE_CHUNK - 1u) / BLANE_CHUNK)
#define BLANE_RECORDS 64u /* records held, own and received */
#define BLANE_STORE_MAX (32u << 20) /* their bytes in all */
#define BLANE_BURST 8u /* chunks a pump sends (4 KB a step) */
/* A round again only when its OK is late: the OK takes two round trips through the relay (chunks out, the
 * others' ACKs back), ~600 ms at 150 ms each way; at 250 ms every first round went twice. */
#define BLANE_RESEND_MS 700u
#define BLANE_HELLO_MS 1000u

/* ---- State ---- */

typedef struct {
    int used, own, whole, ok, offer; /* own: put here; ok: the relay's NGBLOK; offer: NGBLO only */
    int based; /* an own record sent as its chunks that differ from base (a record of the same length) */
    unsigned char id[BLANE_ID], base[BLANE_ID];
    unsigned char *same; /* based: a byte a chunk, 1 = the base's chunk (not sent) */
    unsigned length, chunks, have, next; /* next: an own record's next chunk of this round */
    unsigned char *bytes, *seen; /* seen: a byte a chunk */
    ULONGLONG sent_ms; /* an own record's last round (or offer) */
    uint64_t order; /* age: the oldest whole record not waiting for an OK goes first when room is short */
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
            refused;
    uint64_t based, rebased; /* own records sent as a change of base; others' records built from a base */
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
    snprintf(blane.token, sizeof(blane.token), "%s", secret);
    blane.slot = stats.slot;
    LARGE_INTEGER now;
    QueryPerformanceCounter(&now);
    blane.nonce = ((uint64_t)now.QuadPart * 11400714819323198485ULL) ^ GetTickCount64() ^
                  ((uint64_t)stats.slot << 56);
}
static blane_record *blane_find(const unsigned char id[BLANE_ID]) {
    for (unsigned i = 0; i < BLANE_RECORDS; i++) {
        if (blane.records[i].used && !memcmp(blane.records[i].id, id, BLANE_ID)) {
            return &blane.records[i];
        }
    }
    return NULL;
}
/* A free entry for a record of length bytes, evicting the oldest records nobody waits for; NULL: no room. */
static blane_record *blane_room(unsigned length) {
    for (;;) {
        blane_record *free_one = NULL, *oldest = NULL;
        for (unsigned i = 0; i < BLANE_RECORDS; i++) {
            blane_record *r = &blane.records[i];
            if (!r->used) {
                free_one = free_one ? free_one : r;
            } else if ((!r->own || r->ok) && r->whole && (!oldest || r->order < oldest->order)) {
                oldest = r;
            }
        }
        if (free_one && blane.bytes + length <= BLANE_STORE_MAX) {
            return free_one;
        }
        if (!oldest) {
            return NULL;
        }
        blane_free(oldest);
        ++blane.evicted;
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

static void blane_send(const char *text, int n) {
    if (n > 0 && (unsigned)n <= BLANE_DATAGRAM_MAX && connection != INVALID_SOCKET) {
        send(connection, text, n, 0);
        ++blane.sent;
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
/* Whether every present client holds this client's record (NGBLOK). */
static int blane_ok(const unsigned char id[BLANE_ID]) {
    AcquireSRWLockShared(&blane.lock);
    const blane_record *r = blane_find(id);
    int ok = r && r->own && r->ok;
    ReleaseSRWLockShared(&blane.lock);
    return ok;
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
/* One own record's round: its chunks (a change of base: its offer first, then the chunks that differ), at
 * most *budget datagrams this pump, again every BLANE_RESEND_MS until NGBLOK. */
static void blane_round(blane_record *r, ULONGLONG now, unsigned *budget) {
    if (r->next >= r->chunks) { /* a round is out: the next one after the resend time */
        if (now - r->sent_ms < BLANE_RESEND_MS) {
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
        if (!r->based || !r->same[i]) {
            blane_send_chunk(r, i);
            --*budget;
        }
    }
    if (r->next >= r->chunks) {
        r->sent_ms = now;
    }
}
/* Every step: the hello until NGBLON, then each own record not yet OK: its chunks (at most BLANE_BURST in
 * all), or its offer, again every BLANE_RESEND_MS. */
static void blane_pump(ULONGLONG now) {
    if (connection == INVALID_SOCKET || !stats.slot) {
        return;
    }
    AcquireSRWLockExclusive(&blane.lock);
    blane_session();
    if (!blane.on) {
        if (!blane.hello_ms || now - blane.hello_ms >= BLANE_HELLO_MS) {
            char text[128];
            int n = snprintf(text, sizeof(text), "NGBLHI|1|%s|%u|%016llx", secret, stats.slot,
                             (unsigned long long)blane.nonce);
            if (n > 0 && (size_t)n < sizeof(text)) {
                blane_send(text, n);
            }
            blane.hello_ms = now;
        }
        ReleaseSRWLockExclusive(&blane.lock);
        return;
    }
    unsigned budget = BLANE_BURST;
    for (unsigned i = 0; i < BLANE_RECORDS && budget; i++) {
        blane_record *r = &blane.records[i];
        if (!r->used || !r->own || r->ok) {
            continue;
        }
        if (r->offer) {
            if (!r->sent_ms || now - r->sent_ms >= BLANE_RESEND_MS) {
                blane_send_word("NGBLO", r->id, r->length);
                r->sent_ms = now;
                --budget;
            }
            continue;
        }
        blane_round(r, now, &budget);
    }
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
    ++blane.wholes;
    blane_send_word("NGBLACK", r->id, 0);
    ++blane.acks;
}
/* A chunk of another client's record (NGBLF, after "<to>|"): kept; the ack once the record is whole. */
static void blane_chunk(const char *field[], const size_t size[]) {
    unsigned char id[BLANE_ID];
    uint64_t length = 0, index = 0, from = 0;
    if (!blane_decimal(field[0], size[0], &from) || !blane_unhex(field[1], size[1], id, BLANE_ID) ||
        !blane_decimal(field[2], size[2], &length) || !blane_decimal(field[3], size[3], &index) || !length ||
        length > BLANE_RECORD_MAX || index * BLANE_CHUNK >= length) {
        ++blane.bad;
        return;
    }
    const unsigned at = (unsigned)index * BLANE_CHUNK,
                   n = (unsigned)length - at < BLANE_CHUNK ? (unsigned)length - at : BLANE_CHUNK;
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
    if (!blane_unhex(field[4], size[4], r->bytes + at, n)) {
        ++blane.bad;
        return;
    }
    ++blane.chunks_in;
    if (!r->seen[index]) {
        r->seen[index] = 1;
        ++r->have;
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
    blane_complete(r);
}
/* One datagram of the relay socket: 1 when it was the lane's (taken or refused), 0 otherwise. */
static int blane_receive(const char *reply, size_t length) {
    if (!reply || length < 6 || memcmp(reply, "NGBL", 4)) {
        return 0;
    }
    const char *field[10];
    size_t size[10];
    unsigned count = blane_fields(reply, length, field, size, 10);
    uint64_t slot = 0;
    if (count < 4 || size[1] != 1 || field[1][0] != '1' || size[2] != strlen(secret) ||
        memcmp(field[2], secret, size[2]) || !blane_decimal(field[3], size[3], &slot) || slot != stats.slot) {
        return 1; /* another session's or another slot's: ignored */
    }
    AcquireSRWLockExclusive(&blane.lock);
    blane_session();
    if (size[0] == 6 && !memcmp(field[0], "NGBLON", 6) && count == 4) {
        blane.on = 1;
    } else if (size[0] == 5 && !memcmp(field[0], "NGBLF", 5) && count == 9) {
        blane_chunk(field + 4, size + 4);
    } else if (size[0] == 6 && !memcmp(field[0], "NGBLFO", 6) && count == 9) {
        blane_rebase(field + 4, size + 4);
    } else if (count == 5 && ((size[0] == 6 && !memcmp(field[0], "NGBLOK", 6)) ||
                              (size[0] == 8 && !memcmp(field[0], "NGBLNEED", 8)))) {
        unsigned char id[BLANE_ID];
        blane_record *r = blane_unhex(field[4], size[4], id, BLANE_ID) ? blane_find(id) : NULL;
        if (r && r->own && size[0] == 6) {
            if (!r->ok) {
                ++blane.oks;
            }
            r->ok = 1;
        } else if (r && r->own && !r->ok) { /* the relay lacks it: the chunks, now */
            ++blane.needs;
            r->offer = 0;
            r->based = 0;
            r->next = 0;
            r->sent_ms = 0;
        }
    } else {
        ++blane.bad;
    }
    ReleaseSRWLockExclusive(&blane.lock);
    return 1;
}

/* ---- Status ---- */

/* The BULK_LANE row's fields. */
static int blane_status(char *out, size_t capacity) {
    AcquireSRWLockShared(&blane.lock);
    unsigned held = 0, own = 0, waiting = 0;
    for (unsigned i = 0; i < BLANE_RECORDS; i++) {
        const blane_record *r = &blane.records[i];
        held += r->used && r->whole;
        own += r->used && r->own;
        waiting += r->used && r->own && !r->ok;
    }
    int n = snprintf(
            out, capacity,
            "on=%d held=%u own=%u waiting=%u bytes=%llu puts=%llu offers=%llu oks=%llu needs=%llu "
            "rounds=%llu acks=%llu sent=%llu chunks_in=%llu wholes=%llu gets=%llu missing=%llu "
            "bad=%llu evicted=%llu refused=%llu based=%llu rebased=%llu "
            "refs_out=%llu refs_in=%llu refs_held=%llu",
            blane.on, held, own, waiting, (unsigned long long)blane.bytes, (unsigned long long)blane.puts,
            (unsigned long long)blane.offers, (unsigned long long)blane.oks, (unsigned long long)blane.needs,
            (unsigned long long)blane.rounds, (unsigned long long)blane.acks, (unsigned long long)blane.sent,
            (unsigned long long)blane.chunks_in, (unsigned long long)blane.wholes,
            (unsigned long long)blane.gets, (unsigned long long)blane.missing, (unsigned long long)blane.bad,
            (unsigned long long)blane.evicted, (unsigned long long)blane.refused,
            (unsigned long long)blane.based, (unsigned long long)blane.rebased,
            (unsigned long long)blane.refs_out, (unsigned long long)blane.refs_in,
            (unsigned long long)blane.refs_held);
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
