/* Shared slots return to the free list only after every playing client has freed them.
 * A round freezes pending keys into small tables, exchanges the cells over the IDs input
 * section and decodes differences by group. Undecodable groups wait for a later round.
 * Each client prepends the intersection in slot order on the same tick. During a hot join
 * the package carries the round and blocks new freezes until the handover.
 * With the players apart no slot is free on all clients: each takes its own back (recycle_apart.h). */
#define RID_SLOT_MASK ((1u << 25) - 1u)
static CRITICAL_SECTION *rid_map_lock(unsigned char *map) {
    return (CRITICAL_SECTION *)(map + 0x10);
}
#define RRC_ROUND 600u
#define RRC_GROUPS 16u
#define RRC_SUB 32u /* cells in each third of a group: a group peels about 65 differing keys */
#define RRC_CELLS (3u * RRC_SUB) /* per group */
#define RRC_TOTAL (RRC_GROUPS * RRC_CELLS) /* a client's table */
#define RRC_CELL_BYTES 14u /* count u16, key 48 bits, check 48 bits; little endian */
#define RRC_HEAD_BYTES 8u /* version, round u32, first cell u16, cells u8 */
#define RRC_VERSION 1u
#define RRC_PER_STEP 8u /* cells in one step's section at most */
#define RRC_LINK_DELAY 2u
#define RRC_RESEND 32u /* steps after the last proposal before a cell not admitted is sent again */
#define RRC_CLIENTS 8u
#define RRC_UNION_MAX (RRC_CLIENTS * RRC_TOTAL)
#define RRC_POOL_MAX (1u << 22)
/* Slow generation wrap for slots linked at the head. Each client starts the delay at its own free. */
#define RRC_WAIT 4u
/* rounds a key stays pending before this client forgets it (a backstop: disputes do it) */
#define RRC_FORGET 64u
#define RRC_AGE 4u /* rounds a disputed key is not offered; twice as long after its second difference */
#define RRC_STRIKES 3u /* differences after which a key is set aside for good */
#define RRC_DISPUTE_KEEP 16u /* rounds a dispute is remembered after its age ran out */
#define RRC_DISPUTE_MAX (1u << 20)
#define RRC_BANNED UINT32_MAX
#define RRC_LEVEL_MAX 4u /* the most a load level divides the offered keys: by 16 */
#define RRC_OFFERED 1u
#define RRC_MASK48 ((UINT64_C(1) << 48) - 1)
enum {
    RRC_IDLE,
    RRC_SENDING,
    RRC_DECIDED
};
typedef struct {
    uint16_t count;
    uint64_t key, check;
} rrc_cell;
typedef struct {
    uint32_t slot, round;
    uint16_t gen, flags;
} rrc_item; /* round: the first round whose freeze may hold it; flags: RRC_OFFERED */
typedef struct {
    uint64_t key;
    uint32_t until;
    uint16_t strikes, pad;
} rrc_dispute; /* until: the first round it is offered again (RRC_BANNED: never) */
typedef struct {
    int on;
    unsigned own_slot; /* this client's wire slot, 1-based */
    uint32_t round, phase, cursor, last_first, last_count, ok_mask, uni_n, pool_n, pool_cap, take_cap, forget,
            wait;
    uint64_t frozen_tick, sent_tick, last_tick, decided_tick, link_at, hold_until;
    uint64_t join_t, join_end;
    uint32_t join_open; /* hot joins under way, a bit a slot: no freeze after join_t (rrc_join_open) */
    rrc_cell own[RRC_TOTAL], recv[RRC_CLIENTS][RRC_TOTAL];
    unsigned char have[RRC_CLIENTS][RRC_TOTAL];
    uint32_t got[RRC_CLIENTS];
    uint64_t uni[RRC_UNION_MAX];
    rrc_item *pool, *take;
    uint64_t frees, released, kept, overflow, late, rounds, decisions, groups_ok, groups_failed, pool_peak,
            forgotten;
    rrc_dispute *disp;
    uint32_t disp_n, disp_cap, banned,
            level; /* the dispute list (by key) and the load level: the same on every client */
    uint32_t offered,
            /* keys in this client's table of the round frozen last; agreed groups of the last
             * decision */
            last_ok;
    uint32_t link_round, link_offered, linked,
            held; /* the round linked last: its keys offered, linked back, held (offered, not linked) */
    uint64_t disputes, dropped; /* keys set aside so far; pool keys dropped for good */
    const char *stage;
    /* players apart (recycle_apart.h): the last wave's slots, the list's length and blocks right after it, its
     * generation; waves made and missed, times one was used up too early, fresh slots taken, the longest */
    uint32_t apart, run, run_free, run_blocks, generation;
    uint64_t waves, waves_missed, run_out, fresh;
    int64_t wave_count;
} rrc_t;
static rrc_t rrc_main;
static rrc_t *rrc = &rrc_main; /* tests point it at a simulated client's */
#ifndef X4MP_RUST_RUNTIME_IDS
static uint32_t rid_high; /* the highest shared slot the head has stood on at a boundary */
static uint64_t rrc_key(uint32_t slot, uint32_t gen) {
    return ((uint64_t)(gen & (uint32_t)UINT16_MAX) << 25) | (slot & RID_SLOT_MASK);
}
static uint64_t rrc_check(uint64_t key) {
    return lockstep_mix(key ^ 0x5249445343484bULL) & RRC_MASK48;
}
static unsigned rrc_group(uint64_t key, uint32_t round) {
    return (unsigned)(lockstep_mix(key * 0x9e3779b97f4a7c15ULL ^ 0x52494447ULL ^
                                   (uint64_t)round * 0xc2b2ae3d27d4eb4fULL) %
                      RRC_GROUPS);
}
/* Offered in round under the load level: every key at level 0, else the keys of this round's residue
 * of 2^level. */
static int rrc_mature(uint32_t first, uint32_t wait, uint32_t round) {
    return first + wait <= round;
}
static int rrc_share(uint64_t key, uint32_t round, uint32_t level) {
    const uint32_t mask = (1u << (level < RRC_LEVEL_MAX ? level : RRC_LEVEL_MAX)) - 1u;
    return ((uint32_t)lockstep_mix(key ^ 0x5249444c564cULL) & mask) == (round & mask);
}
#endif
/* The dispute of key, or NULL (the list is sorted by key). */
static rrc_dispute *rrc_dispute_of(const rrc_t *r, uint64_t key) {
    uint32_t lo = 0, hi = r->disp_n;
    while (lo < hi) {
        const uint32_t mid = lo + (hi - lo) / 2u;
        if (r->disp[mid].key < key) {
            lo = mid + 1u;
        } else {
            hi = mid;
        }
    }
    return lo < r->disp_n && r->disp[lo].key == key ? &r->disp[lo] : NULL;
}
#ifndef X4MP_RUST_RUNTIME_IDS
static unsigned rrc_cell_of(uint64_t key, unsigned third) {
    return third * RRC_SUB + (unsigned)(lockstep_mix(key ^ (0x5249444300ULL + third)) % RRC_SUB);
}
#endif
/* A key into (sign 1) or out of (-1) one group's cells. */
static void rrc_toggle(rrc_cell *cells, uint64_t key, int sign) {
    const uint64_t check = rrc_check(key);
    for (unsigned i = 0; i < 3u; i++) {
        rrc_cell *c = &cells[rrc_cell_of(key, i)];
        c->count = (uint16_t)(c->count + sign);
        c->key ^= key;
        c->check ^= check;
    }
}
/* Group g of table a minus table b, peeled: every key in one and not the other appended to out (at
 * most cap). 1 when the difference peels to empty (agreed); 0 when it does not or out is full. The
 * same cells give the same answer on every client. */
static int rrc_decode(const rrc_cell *a, const rrc_cell *b, unsigned g, uint32_t round, uint64_t *out,
                      uint32_t *n, uint32_t cap) {
    rrc_cell d[RRC_CELLS];
    for (unsigned i = 0; i < RRC_CELLS; i++) {
        d[i].count = (uint16_t)(a[i].count - b[i].count);
        d[i].key = a[i].key ^ b[i].key;
        d[i].check = a[i].check ^ b[i].check;
    }
    for (int progress = 1; progress;) {
        progress = 0;
        for (unsigned i = 0; i < RRC_CELLS; i++) {
            const int16_t count = (int16_t)d[i].count;
            const uint64_t key = d[i].key;
            if ((count != 1 && count != -1) || !key || key >> 41 || !(key & RID_SLOT_MASK) ||
                d[i].check != rrc_check(key) || rrc_group(key, round) != g) {
                continue;
            }
            unsigned third = 0;
            while (third < 3u && rrc_cell_of(key, third) != i) {
                ++third;
            }
            if (third == 3u) {
                continue; /* not one of its own cells: a mixed cell that only looks pure */
            }
            if (*n >= cap) {
                return 0;
            }
            out[(*n)++] = key;
            rrc_toggle(d, key, -count);
            progress = 1;
        }
    }
    for (unsigned i = 0; i < RRC_CELLS; i++) {
        if (d[i].count || d[i].key || d[i].check) {
            return 0;
        }
    }
    return 1;
}
static int rrc_u64_order(const void *a, const void *b) {
    const uint64_t *left = a, *right = b;
    const uint64_t x = *left, y = *right;
    return x < y ? -1 : x > y;
}
static int rrc_slot_order(const void *a, const void *b) {
    const rrc_item *left = a, *right = b;
    const uint32_t x = left->slot, y = right->slot;
    return x < y ? -1 : x > y;
}
/* Under the map's critical section (Remove's wrapper): a dropped shared slot into the pending pool. */
static void rrc_note(rrc_t *r, unsigned char *map, uint32_t slot) {
    if (!r->on || slot < rid_base) {
        return;
    }
    ++r->frees;
    if (r->pool_n == r->pool_cap) {
        uint32_t cap = r->pool_cap ? r->pool_cap * 2u : 65536u;
        if (cap > RRC_POOL_MAX) {
            cap = RRC_POOL_MAX;
        }
        rrc_item *grown = cap > r->pool_cap ? realloc(r->pool, (size_t)cap * sizeof(*grown)) : NULL;
        if (!grown) {
            ++r->overflow;
            return;
        }
        r->pool = grown;
        r->pool_cap = cap;
    }
    r->pool[r->pool_n].slot = slot;
    r->pool[r->pool_n].round = r->round + 1u;
    r->pool[r->pool_n].gen = (uint16_t)(rid_slot_generation(map, slot) & (uint32_t)UINT16_MAX);
    r->pool[r->pool_n].flags = 0;
    if (++r->pool_n > r->pool_peak) {
        r->pool_peak = r->pool_n;
    }
}
/* At a boundary, no round open: every pending key offered this round into this client's table (not
 * one set aside, and of the load level's share); a key set aside for good leaves the pool. */
static void rrc_freeze(rrc_t *r, uint64_t tick) {
    ++r->round;
    ++r->rounds;
    memset(r->own, 0, sizeof(r->own));
    /* Forget what has waited RRC_FORGET rounds: a removal from one client's set keeps the release the
     * intersection, so this needs no agreement. A backstop only: a key that differs is set aside by
     * its dispute long before. */
    uint32_t keep = 0, offered = 0;
    for (uint32_t i = 0; i < r->pool_n; i++) {
        rrc_item it = r->pool[i];
        const uint64_t key = rrc_key(it.slot, it.gen);
        if (r->forget && it.round + r->forget <= r->round) {
            ++r->forgotten;
            continue;
        }
        const rrc_dispute *d = r->disp_n ? rrc_dispute_of(r, key) : NULL;
        if (d && d->until == RRC_BANNED) {
            ++r->dropped;
            continue;
        }
        it.flags = 0;
        if (rrc_mature(it.round, r->wait, r->round) && (!d || d->until <= r->round) &&
            rrc_share(key, r->round, r->level)) {
            rrc_toggle(r->own + rrc_group(key, r->round) * RRC_CELLS, key, 1);
            it.flags = RRC_OFFERED;
            ++offered;
        }
        r->pool[keep++] = it;
    }
    r->pool_n = keep;
    r->offered = offered;
    memset(r->recv, 0, sizeof(r->recv));
    memset(r->have, 0, sizeof(r->have));
    memset(r->got, 0, sizeof(r->got));
    r->cursor = r->last_first = r->last_count = 0;
    r->sent_tick = r->last_tick = 0;
    r->ok_mask = 0;
    r->uni_n = 0;
    r->frozen_tick = tick;
    r->phase = RRC_SENDING;
}

static int rrc_prepend(rrc_t *r, unsigned char *map, uint32_t take) {
    /* In front of the head, in slot order: the next allocations take slots linked back before any
     * fresh slot, so the highest slot the head stands on (high=, the limit's measure) stays near what
     * the session really holds instead of running to the end of its block first (the tail, behind
     * every fresh slot, did that: 0.5-0.7 M slots past a 1.5 M load). */
    const uint32_t head = *(volatile uint32_t *)(map + RID_F_HEAD);
    volatile uint64_t *h = head ? rid_slot(map, head) : NULL;
    if (take && head && !h) {
        r->stage = "recycle_slot";
        return 0;
    }
    for (uint32_t i = 0; i < take; i++) {
        const uint32_t slot = r->take[i].slot;
        volatile uint64_t *p = rid_slot(map, slot);
        /* Off every list since its free: unused, of its generation. Anything else is a broken model:
         * stop, never guess. */
        if (!p || rid_slot_used(map, slot) || rid_slot_generation(map, slot) != r->take[i].gen) {
            r->stage = "recycle_slot";
            return 0;
        }
    }
    for (uint32_t i = 0; i < take; i++) {
        const uint32_t slot = r->take[i].slot, prev = i ? r->take[i - 1].slot : 0u,
                       next = i + 1u < take ? r->take[i + 1].slot : head;
        *rid_slot(map, slot) = (uint64_t)prev | ((uint64_t)next << 32);
        ++r->released;
    }
    if (take) {
        const uint32_t first = r->take[0].slot, last = r->take[take - 1].slot;
        if (h) {
            *h = (*h & ((uint64_t)UINT32_MAX << 32)) | last;
        } else {
            *(volatile uint32_t *)(map + RID_F_TAIL) = last; /* an empty list: the run is all of it */
        }
        *(volatile uint32_t *)(map + RID_F_HEAD) = first;
        *(volatile uint32_t *)(map + RID_F_FREE) += take;
    }
    return 1;
}
/* At the boundary link_at: the decided round's agreed keys onto the shared list in front of the head,
 * in slot order; the rest stays pending. */
static int rrc_link(rrc_t *r, unsigned char *map) {
    uint32_t keep = 0, take = 0;
    if (r->take_cap < r->pool_n) {
        rrc_item *grown = realloc(r->take, (size_t)(r->pool_n ? r->pool_n : 1u) * sizeof(*grown));
        if (!grown) {
            r->stage = "recycle_memory";
            return 0;
        }
        r->take = grown;
        r->take_cap = r->pool_n;
    }
    for (uint32_t i = 0; i < r->pool_n; i++) {
        rrc_item it = r->pool[i];
        const uint64_t key = rrc_key(it.slot, it.gen);
        const int offered = (it.flags & RRC_OFFERED) != 0,
                  agreed = offered && (r->ok_mask >> rrc_group(key, r->round) & 1u);
        it.flags = 0;
        if (agreed && !(r->uni_n && bsearch(&key, r->uni, r->uni_n, sizeof(*r->uni), rrc_u64_order))) {
            r->take[take++] = it;
        } else {
            if (agreed) {
                ++r->kept;
            }
            r->pool[keep++] = it;
        }
    }
    r->pool_n = keep;
    r->link_round = r->round;
    r->link_offered = r->offered;
    r->linked = take;
    r->held = r->offered > take ? r->offered - take : 0u;
    qsort(r->take, take, sizeof(*r->take), rrc_slot_order);
    return rrc_prepend(r, map, take);
}
#ifndef X4MP_RUST_RUNTIME_IDS
static int rrc_due(uint64_t tick, uint64_t hold, int joining) {
    return tick && !(tick % RRC_ROUND) && tick >= hold && !joining;
}
#endif
__attribute__((unused)) static void rid_slot_set_generation(unsigned char *map, uint32_t slot, uint32_t gen) {
    unsigned entry;
    unsigned char *b = rid_bucket(map, slot, &entry);
    if (!b) {
        return;
    }
    volatile uint32_t *w = (volatile uint32_t *)(b + 0x18 + (entry >> 1) * 4u);
    const unsigned shift = (entry & 1u) * 16u;
    *w = (*w & ~((uint32_t)UINT16_MAX << shift)) | ((gen & (uint32_t)UINT16_MAX) << shift);
}
/* The shared blocks: one past the highest block index the shared list uses (below the join, view and
 * ui blocks). */
__attribute__((unused)) static uint32_t rrc_blocks(unsigned char *map) {
    uint32_t blocks = 0;
    for (uint32_t b = 0; b < RID_BLOCK_LIMIT; b++) {
        if (*(void *volatile *)(map + RID_F_BLOCKS + b * 8u)) {
            blocks = b + 1u;
        }
    }
    return blocks;
}
#include "determinism/creation/runtime_ids/recycle_apart.h"
/* Under the map's critical section at the gate boundary of tick (rid_frame): link a decided round,
 * then freeze the next; with the players apart this client's own wave. */
static int rrc_frame(rrc_t *r, unsigned char *map, uint64_t tick) {
    if (!r->on) {
        return 1;
    }
    if (r->phase == RRC_DECIDED && tick >= r->link_at) {
        if (!rrc_link(r, map)) {
            return 0;
        }
        r->phase = RRC_IDLE;
    }
    if (r->apart && r->phase == RRC_IDLE) {
        return rrc_apart_frame(r, map, tick);
    }
    const int joining = r->join_open && tick > r->join_t && tick < r->join_end;
    if (r->phase == RRC_IDLE && rrc_due(tick, r->hold_until, joining)) {
        rrc_freeze(r, tick);
    }
    return 1;
}
__attribute__((unused)) static int rrc_hex(const char *h, size_t bytes, unsigned char *out) {
    for (size_t i = 0; i < bytes; i++) {
        unsigned v = 0;
        for (unsigned k = 0; k < 2u; k++) {
            const char c = h[2 * i + k];
            const unsigned d = c >= '0' && c <= '9'   ? (unsigned)(c - '0')
                               : c >= 'a' && c <= 'f' ? (unsigned)(c - 'a' + 10)
                                                      : 16u;
            if (d > 15u) {
                return 0;
            }
            v = v << 4 | d;
        }
        out[i] = (unsigned char)v;
    }
    return 1;
}
__attribute__((unused)) static void rrc_cell_put(unsigned char *b, const rrc_cell *c) {
    b[0] = (unsigned char)c->count;
    b[1] = (unsigned char)(c->count >> 8);
    for (unsigned i = 0; i < 6u; i++) {
        b[2 + i] = (unsigned char)(c->key >> (8 * i));
        b[8 + i] = (unsigned char)(c->check >> (8 * i));
    }
}
__attribute__((unused)) static void rrc_cell_get(const unsigned char *b, rrc_cell *c) {
    c->count = (uint16_t)(b[0] | b[1] << 8);
    c->key = c->check = 0;
    for (unsigned i = 0; i < 6u; i++) {
        c->key |= (uint64_t)b[2 + i] << (8 * i);
        c->check |= (uint64_t)b[8 + i] << (8 * i);
    }
}
/* This client's section for the proposal of tick, within budget hex characters: the next cells of its
 * frozen table (after the last one sent; once all are sent, the first one not yet admitted, every
 * RRC_RESEND steps). 0: nothing to send. */
__attribute__((unused)) static int rrc_report_text(rrc_t *r, unsigned char *map, uint64_t tick, size_t budget,
                                                   char *out, size_t cap) {
    if (!r->on || !r->own_slot || r->own_slot > RRC_CLIENTS || !map) {
        return 0;
    }
    CRITICAL_SECTION *lock = rid_map_lock(map);
    EnterCriticalSection(lock);
    int n = 0;
    if (r->phase == RRC_SENDING) {
        const unsigned own = r->own_slot - 1u;
        uint32_t first = r->cursor;
        int go = 1;
        if (first >= RRC_TOTAL) {
            first = 0;
            while (first < RRC_TOTAL && r->have[own][first]) {
                ++first;
            }
            go = first < RRC_TOTAL && tick >= r->sent_tick + RRC_RESEND;
        }
        const size_t room =
                budget / 2u > RRC_HEAD_BYTES ? (budget / 2u - RRC_HEAD_BYTES) / RRC_CELL_BYTES : 0u;
        uint32_t count = RRC_TOTAL - first < RRC_PER_STEP ? RRC_TOTAL - first : RRC_PER_STEP;
        if (count > room) {
            count = (uint32_t)room;
        }
        if (go && count && cap > 2u * (RRC_HEAD_BYTES + count * RRC_CELL_BYTES)) {
            unsigned char b[RRC_HEAD_BYTES + RRC_PER_STEP * RRC_CELL_BYTES];
            b[0] = RRC_VERSION;
            for (unsigned i = 0; i < 4u; i++) {
                b[1 + i] = (unsigned char)(r->round >> (8 * i));
            }
            b[5] = (unsigned char)first;
            b[6] = (unsigned char)(first >> 8);
            b[7] = (unsigned char)count;
            for (uint32_t i = 0; i < count; i++) {
                rrc_cell_put(b + RRC_HEAD_BYTES + i * RRC_CELL_BYTES, &r->own[first + i]);
            }
            const size_t bytes = RRC_HEAD_BYTES + count * RRC_CELL_BYTES;
            for (size_t i = 0; i < bytes; i++) {
                snprintf(out + 2 * i, 3, "%02x", b[i]);
            }
            n = (int)(2u * bytes);
            r->last_first = first;
            r->last_count = count;
            r->last_tick = tick;
            r->sent_tick = tick;
            if (first + count > r->cursor) {
                r->cursor = first + count;
            }
        }
    }
    LeaveCriticalSection(lock);
    return n;
}
/* The multiplexer dropped the proposal of tick (the blob was full): its cells go again. */
__attribute__((unused)) static void rrc_refused(rrc_t *r, uint64_t tick) {
    if (r->on && tick == r->last_tick && r->last_count && r->last_first < r->cursor) {
        r->cursor = r->last_first;
    }
}
/* After a decision, from U (the same on every client): each key that differed set aside for RRC_AGE
 * rounds, twice that after its second difference, for good after RRC_STRIKES; a dispute whose age ran
 * out RRC_DISPUTE_KEEP rounds ago is forgotten (it went through, or its slot is gone). Out of memory
 * or full: the keys stay offered (only slower). */
static void rrc_disputes(rrc_t *r) {
    if (!r->uni_n && !r->disp_n) {
        return;
    }
    const uint32_t want = r->disp_n + r->uni_n;
    rrc_dispute *out = want ? malloc((size_t)want * sizeof(*out)) : NULL;
    if (!out) {
        return;
    }
    uint32_t n = 0, i = 0, j = 0, banned = 0;
    while (i < r->disp_n || j < r->uni_n) {
        rrc_dispute d;
        if (j >= r->uni_n || (i < r->disp_n && r->disp[i].key < r->uni[j])) {
            d = r->disp[i++];
            if (d.until != RRC_BANNED && d.until + RRC_DISPUTE_KEEP < r->round) {
                continue;
            }
        } else {
            if (i < r->disp_n && r->disp[i].key == r->uni[j]) {
                d = r->disp[i++];
            } else {
                if (n >= RRC_DISPUTE_MAX) {
                    ++j;
                    continue;
                }
                d.key = r->uni[j];
                d.strikes = 0;
                d.pad = 0;
            }
            ++j;
            ++d.strikes;
            ++r->disputes;
            d.until = d.strikes >= RRC_STRIKES ? RRC_BANNED : r->round + (RRC_AGE << (d.strikes - 1u));
        }
        banned += d.until == RRC_BANNED;
        out[n++] = d;
    }
    free(r->disp);
    r->disp = out;
    r->disp_n = n;
    r->disp_cap = want;
    r->banned = banned;
}
/* Every client decides the same from the same cells: the union of what differs, the agreed groups. */
__attribute__((unused)) static void rrc_decide(rrc_t *r, unsigned playing, uint64_t tick) {
    unsigned ref = 0;
    while (!(playing >> ref & 1u)) {
        ++ref;
    }
    r->uni_n = 0;
    r->ok_mask = 0;
    for (unsigned g = 0; g < RRC_GROUPS; g++) {
        const uint32_t start = r->uni_n;
        int ok = 1;
        for (unsigned j = 0; j < RRC_CLIENTS && ok; j++) {
            if (j != ref && (playing >> j & 1u)) {
                ok = rrc_decode(r->recv[ref] + g * RRC_CELLS, r->recv[j] + g * RRC_CELLS, g, r->round, r->uni,
                                &r->uni_n, RRC_UNION_MAX);
            }
        }
        if (ok) {
            r->ok_mask |= 1u << g;
            ++r->groups_ok;
        } else {
            r->uni_n = start;
            ++r->groups_failed;
        }
    }
    qsort(r->uni, r->uni_n, sizeof(*r->uni), rrc_u64_order);
    uint32_t w = 0;
    for (uint32_t i = 0; i < r->uni_n; i++) {
        if (!w || r->uni[w - 1] != r->uni[i]) {
            r->uni[w++] = r->uni[i];
        }
    }
    r->uni_n = w;
    r->decided_tick = tick;
    r->link_at = tick + RRC_LINK_DELAY;
    r->phase = RRC_DECIDED;
    ++r->decisions;
    unsigned ok = 0;
    for (unsigned g = 0; g < RRC_GROUPS; g++) {
        ok += r->ok_mask >> g & 1u;
    }
    r->last_ok = ok;
    if ((RRC_GROUPS - ok) * 4u > RRC_GROUPS) {
        if (r->level < RRC_LEVEL_MAX) {
            ++r->level;
        }
    } else if (ok == RRC_GROUPS && r->level) {
        --r->level;
    }
    rrc_disputes(r);
}

static int rrc_read_sections(rrc_t *r, unsigned clients, const char *payloads) {
    const char *at = payloads;
    int ok = 1;
    for (unsigned k = 0; k < clients && ok; k++) {
        const size_t n = strcspn(at, ",");
        if (n) {
            unsigned char b[RRC_HEAD_BYTES + 255u];
            ok = !(n % 2u) && n / 2u >= RRC_HEAD_BYTES && n / 2u <= sizeof(b) && rrc_hex(at, n / 2u, b) &&
                 b[0] == RRC_VERSION;
            const uint32_t round = ok ? (uint32_t)b[1] | (uint32_t)b[2] << 8 | (uint32_t)b[3] << 16 |
                                                   (uint32_t)b[4] << 24
                                      : 0u,
                           first = ok ? (uint32_t)(b[5] | b[6] << 8) : 0u, count = ok ? b[7] : 0u;
            ok = ok && count && n / 2u == RRC_HEAD_BYTES + count * RRC_CELL_BYTES &&
                 first + count <= RRC_TOTAL;
            if (ok && (round != r->round || r->phase != RRC_SENDING)) {
                ++r->late; /* a round already decided: nothing to add */
            } else if (ok) {
                for (uint32_t i = 0; i < count; i++) {
                    if (!r->have[k][first + i]) {
                        rrc_cell_get(b + RRC_HEAD_BYTES + i * RRC_CELL_BYTES, &r->recv[k][first + i]);
                        r->have[k][first + i] = 1;
                        ++r->got[k];
                    }
                }
            }
        }
        at += n;
        if (ok && k + 1 < clients) {
            if (*at != ',') {
                ok = 0;
            } else {
                ++at;
            }
        }
    }
    if (ok && *at) {
        ok = 0;
    }
    return ok;
}
/* The admission of tick (every client the identical blobs): payloads are the slots' 'ids' sections,
 * comma separated ('' none); silent: bit k-1 for a slot that does not play (noct_silent_slots). The
 * receipt joins the declared state; 0 refuses a payload that is not one (the same on every client). */
__attribute__((unused)) static int rrc_agree_text(rrc_t *r, unsigned char *map, uint64_t tick,
                                                  unsigned clients, const char *payloads, unsigned silent,
                                                  char *out, size_t cap) {
    if (!r->on || !map || !payloads || clients < 1 || clients > RRC_CLIENTS) {
        return 0;
    }
    CRITICAL_SECTION *lock = rid_map_lock(map);
    EnterCriticalSection(lock);
    int ok = rrc_read_sections(r, clients, payloads);
    if (ok && r->phase == RRC_SENDING) {
        const unsigned playing = ~silent & ((1u << clients) - 1u);
        int all = playing != 0;
        for (unsigned k = 0; k < clients && all; k++) {
            if (playing >> k & 1u) {
                all = r->got[k] == RRC_TOTAL;
            }
        }
        if (all) {
            rrc_decide(r, playing, tick);
        }
    }
    int n = 0;
    if (ok) {
        uint64_t h = 0;
        for (uint32_t i = 0; i < r->uni_n; i++) {
            h = lockstep_mix(h ^ r->uni[i]);
        }
        n = snprintf(out, cap, "RIDS_1|%u|%u|%x|%u|%llu|%016llx", r->round, r->phase, r->ok_mask, r->uni_n,
                     (unsigned long long)r->decided_tick, (unsigned long long)h);
    }
    LeaveCriticalSection(lock);
    return n > 0 && (size_t)n < cap ? n : 0;
}
/* gate.runtime_ids_recycle(slot): set mode, before the seal. */
__attribute__((unused)) static int rrc_arm(rrc_t *r, unsigned own_slot) {
    if (r->on) {
        return r->own_slot == own_slot;
    }
    if (rid_mode != RID_SET || rid_sealed || !own_slot || own_slot > RRC_CLIENTS) {
        r->stage = "recycle_phase";
        return 0;
    }
    r->own_slot = own_slot;
    r->forget = RRC_FORGET;
    r->wait = RRC_WAIT;
    r->stage = "on";
    r->on = 1;
    return 1;
}
/* A new session in this process (a second load): nothing pending carries over. */
__attribute__((unused)) static void rrc_reset(rrc_t *r) {
    free(r->pool);
    free(r->take);
    free(r->disp);
    memset(r, 0, sizeof(*r));
    r->stage = "off";
}
/* Hot join. A joiner must come out of its admission with the session's shared list (the same slots in
 * the same order, with their generations), a pending pool and the round's state, or its next IDs and
 * its later releases part. rrc_join_export, on a session client right after the boundary of the
 * join's step T (join_boundary runs after rid_frame): the round's state (its own frozen table, every
 * slot's admitted cells, a decision not yet linked), this client's pending pool, and the list from
 * head to tail with every slot's generation. rrc_join_import, on the joiner at its admission (its
 * saved objects already at their slots, every block up to `blocks` appended): the pool and the list
 * rebuilt in that order on slots its load left unused, the generations written, the state taken over;
 * its own slot's table is the saver's (the same frozen set), sent again from cell 0 if the round is
 * still open. A round frozen between T and the joiner's handover would hold frees the joiner has not
 * seen (an object the save leaves out, which the session frees and the joiner never had; a straggler
 * of the joiner's): while its slot does not play, its table is not compared, and it would link other
 * slots than the session. So no round freezes after T until the handover H (rrc_join_open at the
 * SAVE_AT, rrc_join_close at the HANDOVER with H+1 or at the ABORT: records every client applies at
 * the same tick, the joiner too in its catch-up; the joiner takes the open hold over with this
 * state). A round open at T may still decide while the joiner is silent: its frozen set is the
 * saver's, imported here, so it links the same slots. A hold not closed within RRC_JOIN_HOLD steps of
 * T (a join that died without its ABORT) ends by itself on every client. The dispute list and the
 * load level come along (the joiner offers what the others offer). With the players apart the last wave comes
 * along too: the joiner hands out the saver's next IDs until their worlds differ. Format, little endian: "RRC3" |
 * round, phase, ok_mask, uni_n u32 | frozen, decided, link_at, hold_until, join_t, join_end u64 |
 * join_open u32 | released, rounds, decisions, groups agreed, groups failed u64 (the same on every
 * client) | high, blocks u32 | level, offered u32 | apart, slots left of the last wave, generation u32 |
 * own table | per slot: got u32, have bits
 * (RRC_TOTAL/8 bytes), table | uni_n keys u64 | dispute count u32, (key u64, until u32, strikes u16)
 * each | pool count u32, (slot u32, round u32, gen u16, flags u16) each | list count u32, (slot u32,
 * gen u16) each. A table is RRC_TOTAL cells of RRC_CELL_BYTES. */
typedef struct {
    unsigned char *b;
    size_t n, cap;
    int failed;
} rrc_buf;
__attribute__((unused)) static void rrc_put(rrc_buf *o, const void *p, size_t n) {
    if (o->failed) {
        return;
    }
    if (o->n + n > o->cap) {
        size_t cap = o->cap ? o->cap : 4096u;
        while (cap < o->n + n) {
            cap *= 2u;
        }
        unsigned char *grown = realloc(o->b, cap);
        if (!grown) {
            o->failed = 1;
            return;
        }
        o->b = grown;
        o->cap = cap;
    }
    memcpy(o->b + o->n, p, n);
    o->n += n;
}
__attribute__((unused)) static void rrc_put32(rrc_buf *o, uint32_t v) {
    unsigned char b[4] = {(unsigned char)v, (unsigned char)(v >> 8), (unsigned char)(v >> 16),
                          (unsigned char)(v >> 24)};
    rrc_put(o, b, 4);
}
__attribute__((unused)) static void rrc_put64(rrc_buf *o, uint64_t v) {
    rrc_put32(o, (uint32_t)v);
    rrc_put32(o, (uint32_t)(v >> 32));
}
__attribute__((unused)) static void rrc_put16(rrc_buf *o, uint32_t v) {
    unsigned char b[2] = {(unsigned char)v, (unsigned char)(v >> 8)};
    rrc_put(o, b, 2);
}
__attribute__((unused)) static void rrc_put_table(rrc_buf *o, const rrc_cell *t) {
    unsigned char b[RRC_CELL_BYTES];
    for (unsigned i = 0; i < RRC_TOTAL; i++) {
        rrc_cell_put(b, &t[i]);
        rrc_put(o, b, sizeof(b));
    }
}
typedef struct {
    const unsigned char *b;
    size_t n, at;
    int bad;
} rrc_in;
__attribute__((unused)) static const unsigned char *rrc_get(rrc_in *in, size_t n) {
    if (in->bad || in->n - in->at < n) {
        in->bad = 1;
        return NULL;
    }
    const unsigned char *p = in->b + in->at;
    in->at += n;
    return p;
}
__attribute__((unused)) static uint32_t rrc_get32(rrc_in *in) {
    const unsigned char *p = rrc_get(in, 4);
    return p ? (uint32_t)p[0] | (uint32_t)p[1] << 8 | (uint32_t)p[2] << 16 | (uint32_t)p[3] << 24 : 0u;
}
__attribute__((unused)) static uint64_t rrc_get64(rrc_in *in) {
    const uint64_t lo = rrc_get32(in);
    return lo | (uint64_t)rrc_get32(in) << 32;
}
__attribute__((unused)) static uint32_t rrc_get16(rrc_in *in) {
    const unsigned char *p = rrc_get(in, 2);
    return p ? (uint32_t)(p[0] | p[1] << 8) : 0u;
}
__attribute__((unused)) static void rrc_get_table(rrc_in *in, rrc_cell *t) {
    for (unsigned i = 0; i < RRC_TOTAL; i++) {
        const unsigned char *p = rrc_get(in, RRC_CELL_BYTES);
        if (!p) {
            return;
        }
        rrc_cell_get(p, &t[i]);
    }
}

static void rrc_write_round(const rrc_t *r, unsigned char *map, rrc_buf *out) {
    rrc_put(out, "RRC3", 4);
    rrc_put32(out, r->round);
    rrc_put32(out, r->phase);
    rrc_put32(out, r->ok_mask);
    rrc_put32(out, r->uni_n);
    rrc_put64(out, r->frozen_tick);
    rrc_put64(out, r->decided_tick);
    rrc_put64(out, r->link_at);
    rrc_put64(out, r->hold_until);
    rrc_put64(out, r->join_t);
    rrc_put64(out, r->join_end);
    rrc_put32(out, r->join_open);
    rrc_put64(out, r->released);
    rrc_put64(out, r->rounds);
    rrc_put64(out, r->decisions);
    rrc_put64(out, r->groups_ok);
    rrc_put64(out, r->groups_failed);
    rrc_put32(out, rid_high);
    rrc_put32(out, rrc_blocks(map));
    rrc_put32(out, r->level);
    rrc_put32(out, r->offered);
    rrc_put32(out, r->apart);
    rrc_put32(out, r->run ? rrc_run_left(r, map) : 0u);
    rrc_put32(out, r->generation);
}

/* Under the map's critical section, at the join's boundary. The caller frees out->b. 0: out of memory
 * or a list that does not end. */
__attribute__((unused)) static int rrc_join_export(const rrc_t *r, unsigned char *map, rrc_buf *out) {
    memset(out, 0, sizeof(*out));
    rrc_write_round(r, map, out);
    rrc_put_table(out, r->own);
    for (unsigned k = 0; k < RRC_CLIENTS; k++) {
        unsigned char bits[RRC_TOTAL / 8u];
        memset(bits, 0, sizeof(bits));
        for (unsigned i = 0; i < RRC_TOTAL; i++) {
            if (r->have[k][i]) {
                bits[i / 8u] |= (unsigned char)(1u << (i % 8u));
            }
        }
        rrc_put32(out, r->got[k]);
        rrc_put(out, bits, sizeof(bits));
        rrc_put_table(out, r->recv[k]);
    }
    for (uint32_t i = 0; i < r->uni_n; i++) {
        rrc_put64(out, r->uni[i]);
    }
    rrc_put32(out, r->disp_n);
    for (uint32_t i = 0; i < r->disp_n; i++) {
        rrc_put64(out, r->disp[i].key);
        rrc_put32(out, r->disp[i].until);
        rrc_put16(out, r->disp[i].strikes);
    }
    rrc_put32(out, r->pool_n);
    for (uint32_t i = 0; i < r->pool_n; i++) {
        rrc_put32(out, r->pool[i].slot);
        rrc_put32(out, r->pool[i].round);
        rrc_put16(out, r->pool[i].gen);
        rrc_put16(out, r->pool[i].flags);
    }
    const uint32_t free_count = *(volatile uint32_t *)(map + RID_F_FREE);
    uint32_t seen = 0;
    rrc_put32(out, free_count);
    for (uint32_t at = *(volatile uint32_t *)(map + RID_F_HEAD); at && seen <= free_count; seen++) {
        const volatile uint64_t *p = rid_slot(map, at);
        if (!p) {
            out->failed = 1;
            break;
        }
        rrc_put32(out, at);
        rrc_put16(out, rid_slot_generation(map, at));
        at = (uint32_t)(*p >> 32);
    }
    return !out->failed && seen == free_count;
}

static void rrc_read_round(rrc_in *input, rrc_t *t, uint32_t *high, uint32_t *blocks) {
    t->round = rrc_get32(input);
    t->phase = rrc_get32(input);
    t->ok_mask = rrc_get32(input);
    t->uni_n = rrc_get32(input);
    t->frozen_tick = rrc_get64(input);
    t->decided_tick = rrc_get64(input);
    t->link_at = rrc_get64(input);
    t->hold_until = rrc_get64(input);
    t->join_t = rrc_get64(input);
    t->join_end = rrc_get64(input);
    t->join_open = rrc_get32(input);
    t->released = rrc_get64(input);
    t->rounds = rrc_get64(input);
    t->decisions = rrc_get64(input);
    t->groups_ok = rrc_get64(input);
    t->groups_failed = rrc_get64(input);
    *high = rrc_get32(input);
    *blocks = rrc_get32(input);
    t->level = rrc_get32(input);
    t->offered = rrc_get32(input);
    t->apart = rrc_get32(input);
    t->run = rrc_get32(input);
    t->generation = rrc_get32(input);
    rrc_get_table(input, t->own);
    for (unsigned k = 0; k < RRC_CLIENTS && !input->bad; k++) {
        t->got[k] = rrc_get32(input);
        const unsigned char *bits = rrc_get(input, RRC_TOTAL / 8u);
        for (unsigned i = 0; bits && i < RRC_TOTAL; i++) {
            t->have[k][i] = (unsigned char)(bits[i / 8u] >> (i % 8u) & 1u);
        }
        rrc_get_table(input, t->recv[k]);
    }
}

static const char *rrc_read_disputes(rrc_in *input, rrc_t *t, size_t length) {
    const char *why = NULL;
    const uint32_t disp_n = why ? 0u : rrc_get32(input);
    if (!why && (disp_n > RRC_DISPUTE_MAX || length - input->at < (size_t)disp_n * 14u)) {
        why = "join_format";
    }
    if (!why && disp_n) {
        t->disp = malloc((size_t)disp_n * sizeof(*t->disp));
        if (!t->disp) {
            why = "join_memory";
        } else {
            t->disp_cap = disp_n;
        }
    }
    for (uint32_t i = 0; !why && i < disp_n; i++) {
        rrc_dispute d;
        d.key = rrc_get64(input);
        d.until = rrc_get32(input);
        d.strikes = (uint16_t)rrc_get16(input);
        d.pad = 0;
        if (input->bad || (i && d.key <= t->disp[i - 1].key)) {
            why = "join_format";
            break;
        } /* sorted, each once */
        t->disp[t->disp_n++] = d;
        t->banned += d.until == RRC_BANNED;
    }
    return why;
}

static const char *rrc_read_pool(rrc_in *input, rrc_t *t, size_t length, uint32_t blocks,
                                 unsigned char *map) {
    const char *why = NULL;
    const uint32_t pool_n = why ? 0u : rrc_get32(input);
    if (!why && (pool_n > RRC_POOL_MAX || length - input->at < (size_t)pool_n * 12u)) {
        why = "join_format";
    }
    if (!why && pool_n) {
        t->pool = malloc((size_t)pool_n * sizeof(*t->pool));
        if (!t->pool) {
            why = "join_memory";
        } else {
            t->pool_cap = pool_n;
        }
    }
    for (uint32_t i = 0; !why && i < pool_n; i++) {
        rrc_item it;
        it.slot = rrc_get32(input);
        it.round = rrc_get32(input);
        it.gen = (uint16_t)rrc_get16(input);
        it.flags = (uint16_t)rrc_get16(input);
        if (input->bad || it.flags > RRC_OFFERED || !it.slot || it.slot < rid_base ||
            it.slot > blocks * RID_BLOCK_LAST || rid_slot_used(map, it.slot)) {
            why = "join_pool";
            break;
        }
        t->pool[t->pool_n++] = it;
    }
    return why;
}

static void rrc_restore_list(rrc_t *t, unsigned char *map, const unsigned char *bytes, size_t start,
                             size_t length, uint32_t count) {
    for (uint32_t i = 0; i < t->pool_n; i++) {
        rid_slot_set_generation(map, t->pool[i].slot, t->pool[i].gen);
    }
    uint32_t prev = 0;
    for (size_t at = start; at < length; at += 6u) {
        const uint32_t slot = (uint32_t)bytes[at] | (uint32_t)bytes[at + 1] << 8 |
                              (uint32_t)bytes[at + 2] << 16 | (uint32_t)bytes[at + 3] << 24,
                       gen = (uint32_t)(bytes[at + 4] | bytes[at + 5] << 8);
        rid_slot_set_generation(map, slot, gen);
        *rid_slot(map, slot) = (uint64_t)prev; /* previous; its next follows with the next slot */
        if (prev) {
            volatile uint64_t *q = rid_slot(map, prev);
            *q = (*q & (uint64_t)UINT32_MAX) | ((uint64_t)slot << 32);
        } else {
            *(volatile uint32_t *)(map + RID_F_HEAD) = slot;
        }
        prev = slot;
    }
    *(volatile uint32_t *)(map + RID_F_TAIL) = prev;
    *(volatile uint32_t *)(map + RID_F_FREE) = count;
}

static void rrc_adopt_round(rrc_t *r, rrc_t *t, unsigned own_slot, uint32_t high) {
    rrc_reset(r);
    memcpy(r, t, sizeof(*r));
    free(t);
    r->on = 1;
    r->own_slot = own_slot;
    r->forget = RRC_FORGET;
    r->wait = RRC_WAIT;
    r->stage = "joined";
    r->cursor = 0;
    r->sent_tick = r->last_tick = 0;
    r->last_first = r->last_count = 0;
    if (r->pool_n > r->pool_peak) {
        r->pool_peak = r->pool_n;
    }
    if (high > rid_high) {
        rid_high = high;
    }
}

/* Under the map's critical section, at the joiner's admission. 0 with r->stage: the joiner's map
 * refused, nothing taken over (the list may be half rebuilt: the join fails, as a refused ID skip
 * does). */
__attribute__((unused)) static int rrc_join_import(rrc_t *r, unsigned char *map, const unsigned char *bytes,
                                                   size_t length, unsigned own_slot) {
    rrc_in in = {bytes, length, 0, 0};
    rrc_t *t = calloc(1, sizeof(rrc_t));
    if (!t) {
        r->stage = "join_memory";
        return 0;
    }
    const unsigned char *magic = rrc_get(&in, 4);
    if (!magic || memcmp(magic, "RRC3", 4) || !own_slot || own_slot > RRC_CLIENTS) {
        free(t);
        r->stage = "join_format";
        return 0;
    }
    uint32_t high, blocks;
    rrc_read_round(&in, t, &high, &blocks);
    const char *why = NULL;
    if (in.bad || t->phase > RRC_DECIDED || (t->join_open >> RRC_CLIENTS) || t->apart > 1u ||
        t->generation > RRC_GENERATIONS || t->uni_n > RRC_UNION_MAX ||
        blocks > RID_BLOCK_LIMIT || rrc_blocks(map) < blocks || t->level > RRC_LEVEL_MAX) {
        why = "join_format";
    }
    for (uint32_t i = 0; !why && i < t->uni_n; i++) {
        t->uni[i] = rrc_get64(&in);
    }
    if (!why) {
        why = rrc_read_disputes(&in, t, length);
    }
    if (!why) {
        why = rrc_read_pool(&in, t, length, blocks, map);
    }
    const uint32_t count = why ? 0u : rrc_get32(&in);
    if (!why && (!count || length - in.at != (size_t)count * 6u)) {
        why = "join_list";
    }
    /* Every list slot unused here (the load left it so), then linked in the session's order with its
     * generation. */
    for (size_t at = in.at; !why && at < length; at += 6u) {
        const uint32_t slot = (uint32_t)bytes[at] | (uint32_t)bytes[at + 1] << 8 |
                              (uint32_t)bytes[at + 2] << 16 | (uint32_t)bytes[at + 3] << 24;
        if (!slot || slot > blocks * RID_BLOCK_LAST || !rid_slot(map, slot) || rid_slot_used(map, slot)) {
            why = "join_list";
        }
    }
    if (why) {
        free(t->pool);
        free(t->disp);
        free(t);
        r->stage = why;
        return 0;
    }
    rrc_restore_list(t, map, bytes, in.at, length, count);
    t->run_free = count;
    t->run_blocks = rrc_blocks(map);
    rrc_adopt_round(r, t, own_slot, high);
    return 1;
}
/* No round freezes before tick (a join under way: from its save's step until its handover, on every
 * client alike). */
__attribute__((unused)) static void rrc_hold(rrc_t *r, uint64_t until) {
    if (until > r->hold_until) {
        r->hold_until = until;
    }
}
/* A hot join's SAVE_AT (save step T) applied on every session client at the same tick: no round
 * freezes after T until the join's HANDOVER or ABORT (or RRC_JOIN_HOLD steps after T). A second
 * SAVE_AT while one is open widens the window. Each joining slot holds for itself: when another one
 * leaves the session (its own ABORT), the joiner is still silent and the rounds stay held. */
#define RRC_JOIN_HOLD 18000u /* steps: 10 minutes at 30 a second; a join takes about one */
static uint32_t rrc_join_bit(unsigned slot) {
    return slot >= 1u && slot <= RRC_CLIENTS ? 1u << (slot - 1u) : 0u;
}
__attribute__((unused)) static void rrc_join_open(rrc_t *r, unsigned slot, uint64_t t) {
    if (!r->on || !t || !rrc_join_bit(slot)) {
        return;
    }
    if (!r->join_open || t < r->join_t) {
        r->join_t = t;
    }
    if (!r->join_open || t + RRC_JOIN_HOLD > r->join_end) {
        r->join_end = t + RRC_JOIN_HOLD;
    }
    r->join_open |= rrc_join_bit(slot);
}
/* The join's HANDOVER at H (until = H+1: the first freeze may be after H, when the joiner's slot
 * plays) or its ABORT (until 0). */
__attribute__((unused)) static void rrc_join_close(rrc_t *r, unsigned slot, uint64_t until) {
    if (!r->on) {
        return;
    }
    if (r->join_open && until) {
        rrc_hold(r, until);
    }
    r->join_open &= ~rrc_join_bit(slot);
}
/* The gate's join records (SAVE_AT: open at T; HANDOVER: close until H+1; ABORT: close, until 0), on
 * the UI thread under the map's critical section: the boundary's rrc_frame reads the hold there. */
__attribute__((unused)) static void rrc_join_signal(int open, unsigned slot, uint64_t tick) {
    unsigned char *map = rid_map();
    if (!rrc->on || !map) {
        return;
    }
    CRITICAL_SECTION *lock = rid_map_lock(map);
    EnterCriticalSection(lock);
    if (open) {
        rrc_join_open(rrc, slot, tick);
    } else {
        rrc_join_close(rrc, slot, tick);
    }
    LeaveCriticalSection(lock);
}
/* A join package's recycling state: its blocks and highest slot without taking it over (the joiner
 * before its load). */
__attribute__((unused)) static int rrc_join_peek(const unsigned char *bytes, size_t length, uint32_t *blocks,
                                                 uint32_t *high) {
    rrc_in in = {bytes, length, 0, 0};
    const unsigned char *magic = rrc_get(&in, 4);
    if (!magic || memcmp(magic, "RRC3", 4)) {
        return 0;
    }
    rrc_get(&in, 4u * 4u + 6u * 8u + 4u + 5u * 8u);
    *high = rrc_get32(&in);
    *blocks = rrc_get32(&in);
    return !in.bad && *blocks >= 1u && *blocks <= RID_BLOCK_LIMIT;
}
static const char *rrc_phase_name(uint32_t phase) {
    return phase == RRC_SENDING ? "sending" : phase == RRC_DECIDED ? "decided" : "idle";
}
__attribute__((unused)) static int rrc_status_text(const rrc_t *r, char *out, size_t cap) {
    LARGE_INTEGER f = {0};
    QueryPerformanceFrequency(&f);
    int n = snprintf(out, cap,
                     "on=%d slot=%u stage=%s round=%u phase=%s frozen=%llu decided=%llu link=%llu hold=%llu "
                     "join=%llu cursor=%u agreed=%x differ=%u "
                     "released=%llu pending=%u peak=%llu kept=%llu forgotten=%llu frees=%llu overflow=%llu "
                     "late=%llu rounds=%llu decisions=%llu groups=%llu/%llu high=%u "
                     "last=%u:%u:%u:%u ok=%u/%u offer=%u disputed=%u banned=%u disputes=%llu dropped=%llu "
                     "level=%u apart=%u waves=%llu/%llu run=%u gen=%u fresh=%llu run_out=%llu wave_us=%llu got=",
                     r->on, r->own_slot, r->stage ? r->stage : "off", r->round, rrc_phase_name(r->phase),
                     (unsigned long long)r->frozen_tick, (unsigned long long)r->decided_tick,
                     (unsigned long long)r->link_at, (unsigned long long)r->hold_until,
                     (unsigned long long)(r->join_open ? r->join_t : 0u), r->cursor, r->ok_mask, r->uni_n,
                     (unsigned long long)r->released, r->pool_n, (unsigned long long)r->pool_peak,
                     (unsigned long long)r->kept, (unsigned long long)r->forgotten,
                     (unsigned long long)r->frees, (unsigned long long)r->overflow,
                     (unsigned long long)r->late, (unsigned long long)r->rounds,
                     (unsigned long long)r->decisions, (unsigned long long)r->groups_ok,
                     (unsigned long long)r->groups_failed, rid_high, r->link_round, r->link_offered,
                     r->linked, r->held, r->last_ok, RRC_GROUPS, r->offered, r->disp_n - r->banned, r->banned,
                     (unsigned long long)r->disputes, (unsigned long long)r->dropped, r->level, r->apart,
                     (unsigned long long)r->waves, (unsigned long long)r->waves_missed, r->run, r->generation,
                     (unsigned long long)r->fresh, (unsigned long long)r->run_out,
                     (unsigned long long)(f.QuadPart ? r->wave_count * 1000000 / f.QuadPart : 0));
    for (unsigned k = 0; n > 0 && (size_t)n < cap && k < RRC_CLIENTS; k++) {
        n += snprintf(out + n, cap - (size_t)n, "%s%u", k ? "," : "", r->got[k]);
    }
    return n > 0 && (size_t)n < cap ? n : 0;
}
