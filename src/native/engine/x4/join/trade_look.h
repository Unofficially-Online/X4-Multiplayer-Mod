/* What every container offers and what is reserved with it, look after look behind a late join, for a test.
 * A join into a saved game held for 3,510 steps; then one trader's search found an offer at the joiner that
 * it did not find at the others. The two worlds' records were equal, but no row of ours holds what a search
 * reads: the containers' offers, and the amounts reserved with them. X4's own save leaves out a reservation
 * that has run out: at the others it stays in the list until a search comes by, which gives its amount back
 * to the offer (reserved.h). */

/* X4MP_JOIN_TRADE=n (1..2000; not set: off) looks after step T+1 and then every n steps, JOIN_TRADE_SPAN
 * steps long, on every client:
 *   JOIN_TRADE_ROW   container:next update:reservations:of them run out:offers:hash of the first:hash of the
 *                    second:the money its needs cost (below 0: not worked out);
 *                    every container that has either, at T+1; later one whose row is another than before
 *   JOIN_TRADE_RES   container:ware:who:flags:amount:until:in a deal, for the containers of those rows
 *   JOIN_TRADE_OFFER container:ware:list:two prices:five amounts:flags:seller, buyer, partner
 *   JOIN_TRADED      the sums of the look
 * The first look with unlike sums names the container and the ware. Compare a look's rows as a set.
 * Read only. A look walks all objects: never in a game that is timed.
 * Included by session/join/join_parts.h only. History: docs/native/history/join.md */

#define JOIN_TRADE_SPAN 8000u
#define JOIN_TRADE_SLOTS 0x10000u /* containers remembered; our bound */
#define JOIN_TRADE_LIST 0x8f8u    /* U::Container: the IDs of its offers; the second list behind it */
#define JOIN_TRADE_LISTS 2u
#define JOIN_TRADE_LIST_STRIDE 0x18u
#define JOIN_TRADE_NEXT 0x928u
#define JOIN_TRADE_MAX 4096u /* entries of one list; our bound */
#define JOIN_TRADE_REGISTRY 0x6cf1750u
#define JOIN_TRADE_NAME 24u
typedef struct {
    uint32_t flags, pad;
    uint64_t who, deal, ware;
    uint32_t amount, pad2;
    double until;
} join_trade_res; /* X4's layout */
_Static_assert(sizeof(join_trade_res) == JOIN_RESERVED_SIZE, "X4's reservation has 48 bytes");
typedef struct {
    uint64_t key, hash;
} join_trade_seen;
static struct {
    join_trade_seen *seen;
    uint64_t first, until; /* T+1; the last step with a look, 0: none */
    uint32_t every;
    unsigned char *registry; /* tests: the registry of X4's trades */
    struct {
        uint32_t containers, reserved, out, offers, changed, over;
        uint64_t sum[3]; /* of the rows, whatever their order: times and counts, reservations, offers */
    } now;
} join_trade;
/* One container in one look; lists[0]: what is reserved, 1 and 2: its offers. */
typedef struct {
    uint64_t tick, key;
    double clock;
    uintptr_t from[1 + JOIN_TRADE_LISTS], to[1 + JOIN_TRADE_LISTS];
    uint64_t next, hash[2];
    int64_t money;
    uint32_t reserved, out, offers;
} join_trade_box;

static uint32_t join_trade_steps(void) {
    char text[8], *end = NULL;
    const DWORD got = GetEnvironmentVariableA("X4MP_JOIN_TRADE", text, sizeof(text));
    if (!got || got >= sizeof(text) || text[0] < '0' || text[0] > '9') {
        return 0;
    }
    const unsigned long n = strtoul(text, &end, 10);
    return !*end && n <= JOIN_LOOK_STEPS ? (uint32_t)n : 0;
}
/* A ware's own name; "?" where there is none. */
static void join_trade_ware(uint64_t ware, char name[JOIN_TRADE_NAME + 1u]) {
    uint64_t size = 0, room = 0;
    const unsigned char *at = (const unsigned char *)(uintptr_t)(ware + 0x10);
    memcpy(name, "?", 2);
    if (!ware || !join_read((void *)(uintptr_t)(ware + 0x20), &size, 8) ||
        !join_read((void *)(uintptr_t)(ware + 0x28), &room, 8) || !size || size > room ||
        (room > 15u && !join_read(at, &at, 8))) {
        return;
    }
    size = size < JOIN_TRADE_NAME ? size : JOIN_TRADE_NAME;
    if (!join_read(at, name, (size_t)size)) {
        memcpy(name, "?", 2);
        return;
    }
    name[size] = 0;
}
/* The trade of an ID, NULL when X4 holds none. */
static unsigned char *join_trade_of(uint64_t id) {
    const uint64_t low = id & 0x3ffffu;
    unsigned char *reg = join_trade.registry, *bank = NULL, *group, *o = NULL;
    uint32_t flags = 0, slot;
    uint64_t own = 0;
    if (!low || (low - 1u) >> 15 >= 8u || (!reg && !join_read(X4P(JOIN_TRADE_REGISTRY), &reg, 8)) || !reg ||
        !join_read(reg + 0x58 + ((low - 1u) >> 15) * 8u, &bank, 8) || !bank) {
        return NULL;
    }
    slot = (uint32_t)((low - 1u) & 0x7fffu);
    group = bank + (size_t)(slot / 3u) * 32u;
    if (!join_read(group + 0x1c, &flags, 4) || !(flags >> (16u + slot % 3u * 4u) & 1u)) {
        return NULL;
    }
    return join_read(group + slot % 3u * 8u, &o, 8) && o && join_read(o + 8, &own, 8) && own == id ? o : NULL;
}
/* X4 takes this one off at the next search and gives its amount back: over, or its owner or deal is gone. */
static int join_trade_gone(const join_trade_res *r, double now) {
    return (r->until > -0.9999 && r->until < now) || !join_object(r->who) ||
           (r->deal && !join_trade_of(r->deal));
}
/* What holds reservations and offers: a station, a build storage or a ship. */
static int join_trade_holds(unsigned char *o) {
    static const uint32_t kinds[] = {0x2b764d8u, 0x2aaca18u, 0x2b7d738u, 0x2b7feb8u,
                                     0x2b82440u, 0x2b9bff8u, 0x2b99a88u};
    uintptr_t is = 0;
    if (!o || !join_read(o, &is, 8)) {
        return 0;
    }
    for (unsigned i = 0; i < sizeof(kinds) / sizeof(*kinds); i++) {
        if (is == (uintptr_t)X4P(kinds[i])) {
            return 1;
        }
    }
    return 0;
}
/* A row goes out, or into the hash of its kind (which of a look's two turns this is). */
static void join_trade_say(char *row, int n, uint64_t *hash) {
    if (!hash) {
        join_moved_write(row, n, 400);
        return;
    }
    const char *said = strstr(row, "joiner=") + 8;
    *hash = *hash * 31u + join_look_hash(said, strlen(said));
}
static void join_trade_reserved(join_trade_box *b, uint64_t *hash) {
    char row[400], ware[JOIN_TRADE_NAME + 1u];
    for (uint32_t i = 0; i < b->reserved; i++) {
        join_trade_res r;
        if (!join_read((void *)(b->from[0] + i * sizeof(r)), &r, sizeof(r))) {
            return;
        }
        b->out += hash && join_trade_gone(&r, b->clock);
        join_trade_ware(r.ware, ware);
        const int n = snprintf(row, sizeof(row),
                               "[X4LAN] NATIVE_GATE JOIN_TRADE_RES tick=%llu joiner=%d "
                               "%llx:%s:%llx:%x:%u:%.17g:%d",
                               (unsigned long long)b->tick, join_shape_joiner, (unsigned long long)b->key,
                               ware, (unsigned long long)join_look_name(r.who), r.flags, r.amount, r.until,
                               r.deal != 0);
        join_trade_say(row, n, hash);
    }
}
static void join_trade_offer(const join_trade_box *b, unsigned list, uint64_t id, uint64_t *hash) {
    char row[400], ware[JOIN_TRADE_NAME + 1u];
    uint64_t is[3], who[3]; /* the ware, two prices; seller, buyer, partner */
    uint32_t amount[6];     /* five and the flags */
    unsigned char *t = join_trade_of(id);
    if (!t || !join_read(t + 0x10, who, 24) || !join_read(t + 0x28, is, 24) ||
        !join_read(t + 0x40, amount, 24)) {
        return; /* X4 leaves a dead one in the list until the next update */
    }
    const uint32_t mask = (uint32_t)is[0] & 0x7fffffffu; /* X4 keeps the numbers hidden behind this */
    join_trade_ware(is[0] ^ (uint64_t)(uintptr_t)t, ware);
    const int n = snprintf(row, sizeof(row),
                           "[X4LAN] NATIVE_GATE JOIN_TRADE_OFFER tick=%llu joiner=%d "
                           "%llx:%s:%u:%lld:%lld:%u:%u:%u:%u:%u:%x:%llx:%llx:%llx",
                           (unsigned long long)b->tick, join_shape_joiner, (unsigned long long)b->key, ware,
                           list, (long long)(is[1] ^ is[0]), (long long)(is[2] ^ is[0]), amount[0] ^ mask,
                           amount[1] ^ mask, amount[2] ^ mask, amount[3] ^ mask, amount[4] ^ mask, amount[5],
                           (unsigned long long)join_look_name(who[0]),
                           (unsigned long long)join_look_name(who[1]),
                           (unsigned long long)join_look_name(who[2]));
    join_trade_say(row, n, hash);
}
static void join_trade_offers(const join_trade_box *b, uint64_t *hash) {
    for (unsigned k = 0; k < JOIN_TRADE_LISTS; k++) {
        for (uintptr_t at = b->from[1 + k]; at < b->to[1 + k]; at += 8) {
            uint64_t id = 0;
            if (join_read((void *)at, &id, 8)) {
                join_trade_offer(b, k, id, hash);
            }
        }
    }
}
/* 1: the container has either, and its lists are X4's. */
static int join_trade_lists(join_trade_box *b, unsigned char *o) {
    static const uint32_t size[1 + JOIN_TRADE_LISTS] = {JOIN_RESERVED_SIZE, 8u, 8u};
    if (!join_read(o + JOIN_TRADE_NEXT, &b->next, 8) ||
        !join_read(o + X4_OFF_CONTAINER_PRODUCTION_MONEY, &b->money, 8)) {
        return 0;
    }
    for (unsigned k = 0; k <= JOIN_TRADE_LISTS; k++) {
        const uint32_t where = k ? JOIN_TRADE_LIST + (k - 1u) * JOIN_TRADE_LIST_STRIDE : JOIN_RESERVED_LIST;
        unsigned char *list = o + where;
        if (!join_read(list, &b->from[k], 8) || !join_read(list + 8, &b->to[k], 8)) {
            return 0;
        }
        const uintptr_t n = (b->to[k] - b->from[k]) / size[k];
        if (b->to[k] < b->from[k] || n > JOIN_TRADE_MAX) {
            ++join_trade.now.over;
            return 0;
        }
        *(k ? &b->offers : &b->reserved) += (uint32_t)n;
    }
    return b->reserved || b->offers;
}
/* Into the look's sums; 1: another than at the look before. */
static int join_trade_news(const join_trade_box *b) {
    const uint64_t counts = (uint64_t)b->reserved << 32 | b->out;
    const uint64_t all[6] = {b->next, counts, b->offers, (uint64_t)b->money, b->hash[0], b->hash[1]};
    const uint64_t whole = join_look_hash(all, sizeof(all));
    uint32_t at = (uint32_t)((b->key * 0x9e3779b97f4a7c15ull) >> 48), tries = 0;
    ++join_trade.now.containers;
    join_trade.now.reserved += b->reserved;
    join_trade.now.out += b->out;
    join_trade.now.offers += b->offers;
    join_trade.now.sum[0] += join_look_hash(all, 32) ^ b->key;
    join_trade.now.sum[1] += b->hash[0] ^ b->key;
    join_trade.now.sum[2] += b->hash[1] ^ b->key;
    while (tries < JOIN_LOOK_TRIES && join_trade.seen[at].key && join_trade.seen[at].key != b->key) {
        at = (at + 1u) % JOIN_TRADE_SLOTS;
        ++tries;
    }
    if (tries == JOIN_LOOK_TRIES) {
        ++join_trade.now.over;
    } else if (join_trade.seen[at].key == b->key && join_trade.seen[at].hash == whole) {
        return 0;
    } else {
        join_trade.seen[at] = (join_trade_seen){b->key, whole};
    }
    ++join_trade.now.changed;
    return 1;
}
/* Its row, and with it the rows of its parts where it is another than before. */
static void join_trade_container(uint64_t tick, uint64_t key, unsigned char *o, double now) {
    join_trade_box b = {.tick = tick, .key = key, .clock = now};
    char row[320];
    if (!join_trade_lists(&b, o)) {
        return;
    }
    join_trade_reserved(&b, &b.hash[0]);
    join_trade_offers(&b, &b.hash[1]);
    if (!join_trade_news(&b)) {
        return;
    }
    const int n = snprintf(row, sizeof(row),
                           "[X4LAN] NATIVE_GATE JOIN_TRADE_ROW tick=%llu joiner=%d "
                           "%llx:%016llx:%u:%u:%u:%016llx:%016llx:%lld",
                           (unsigned long long)tick, join_shape_joiner, (unsigned long long)key,
                           (unsigned long long)b.next, b.reserved, b.out, b.offers,
                           (unsigned long long)b.hash[0], (unsigned long long)b.hash[1], (long long)b.money);
    join_moved_write(row, n, (int)sizeof(row));
    join_trade_reserved(&b, NULL);
    join_trade_offers(&b, NULL);
}
static void join_trade_end(void) {
    join_trade.until = 0;
    free(join_trade.seen);
    join_trade.seen = NULL;
}
/* After every step; `now`: the game's time. */
static void join_trade_rows(uint64_t tick, double now) {
    static join_tables all; /* the names of all objects alone */
    char row[320];
    if (join_trade.until && tick > join_trade.until) {
        join_trade_end();
    }
    if (!join_trade.until || tick < join_trade.first || (tick - join_trade.first) % join_trade.every) {
        return;
    }
    memset(&join_trade.now, 0, sizeof(join_trade.now));
    memset(&all, 0, sizeof(all));
    const int ok = join_capture_ids(&all);
    for (uint32_t i = 0; ok && i < all.nids; i++) {
        unsigned char *o = all.ids[i].portable ? join_object(all.ids[i].runtime) : NULL;
        if (join_trade_holds(o)) {
            join_trade_container(tick, all.ids[i].portable, o, now);
        }
    }
    free(all.ids);
    all.ids = NULL;
    const int n = snprintf(row, sizeof(row),
                           "[X4LAN] NATIVE_GATE JOIN_TRADED tick=%llu joiner=%d ok=%d containers=%u "
                           "reserved=%u out=%u offers=%u changed=%u over=%u sums=%016llx:%016llx:%016llx",
                           (unsigned long long)tick, join_shape_joiner, ok, join_trade.now.containers,
                           join_trade.now.reserved, join_trade.now.out, join_trade.now.offers,
                           join_trade.now.changed, join_trade.now.over,
                           (unsigned long long)join_trade.now.sum[0],
                           (unsigned long long)join_trade.now.sum[1],
                           (unsigned long long)join_trade.now.sum[2]);
    join_moved_write(row, n, (int)sizeof(row));
}
/* After step T+1 of a join, on the session's clients and on the joiner. */
static void join_trade_begin(uint64_t tick) {
    const size_t size = JOIN_TRADE_SLOTS * sizeof(*join_trade.seen);
    join_trade_end();
    join_trade.every = join_trade_steps();
    join_trade.first = tick;
    if (join_trade.every && (join_trade.seen = malloc(size)) != NULL) {
        memset(join_trade.seen, 0, size);
        join_trade.until = tick + JOIN_TRADE_SPAN;
    }
}
