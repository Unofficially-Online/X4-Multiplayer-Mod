/* Hit claims, part: the claim codec. The hits payload, one claim's bytes in its first form, a projectile's key. */

static uint64_t hit_projectile_key(uint64_t tick, uint64_t shooter, unsigned weapon, unsigned ordinal) {
    return lockstep_seed(HIT_PROJECTILE_DOMAIN, tick, shooter, weapon, ordinal, 0) | 1u;
}
/* The first form: only the tests write it. */
__attribute__((unused)) static void hit_claim_encode(const hit_claim *c, unsigned char out[HIT_CLAIM_BYTES]) {
    memset(out, 0, HIT_CLAIM_BYTES);
    out[0] = (unsigned char)(HIT_CLAIM_VERSION << 4 | c->kind);
    out[1] = (unsigned char)c->flags;
    out[2] = (unsigned char)c->observe16;
    out[3] = (unsigned char)(c->observe16 >> 8);
    for (unsigned i = 0; i < 8; i++) {
        out[4 + i] = (unsigned char)(c->projectile >> (8 * i));
        out[12 + i] = (unsigned char)(c->target >> (8 * i));
    }
    for (unsigned i = 0; i < 3; i++) {
        uint16_t v = (uint16_t)c->point[i];
        out[20 + 2 * i] = (unsigned char)v;
        out[21 + 2 * i] = (unsigned char)(v >> 8);
    }
}
static int hit_claim_decode(const unsigned char in[HIT_CLAIM_BYTES], hit_claim *c) {
    memset(c, 0, sizeof(*c));
    if (in[0] >> 4 != HIT_CLAIM_VERSION || ((in[0] & 15) != HIT_INCOMING && (in[0] & 15) != HIT_OUTGOING) ||
        in[1]) {
        return 0;
    }
    c->kind = in[0] & 15u;
    c->observe16 = (uint16_t)(in[2] | in[3] << 8);
    for (unsigned i = 0; i < 8; i++) {
        c->projectile |= (uint64_t)in[4 + i] << (8 * i);
        c->target |= (uint64_t)in[12 + i] << (8 * i);
    }
    for (unsigned i = 0; i < 3; i++) {
        c->point[i] = (int16_t)(uint16_t)(in[20 + 2 * i] | in[21 + 2 * i] << 8);
        if (c->point[i] == INT16_MIN) {
            return 0;
        }
    }
    return c->projectile && c->target;
}
_Static_assert(HIT_STAGED_MAX == HIT_SLOTS * (HIT_CLAIMS_MAX + HIT_NAMED_MAX), "every slot's hits of one tick are staged");
_Static_assert(HIT_LOT_SPREAD > HIT_WINDOW && HIT_CLAIMS_MAX < 16, "a hit's age and its target fit their bits");
/* What the first `count` hits have in common as far as they go into one lot of `capacity` bytes. */
typedef struct {
    uint64_t targets[HIT_CLAIMS_MAX];
    unsigned named, count;    /* targets, hits */
    unsigned char which[HIT_CLAIMS_MAX];
    int oldest;               /* ticks after the first hit (0 or less) */
} hit_lot;
static void hit_lot_gather(const hit_claim *claims, unsigned count, size_t capacity, hit_lot *lot) {
    int newest = 0;
    memset(lot, 0, sizeof(*lot));
    for (unsigned i = 0; i < count && i < HIT_CLAIMS_MAX; i++) {
        const int at = (int16_t)(uint16_t)(claims[i].observe16 - claims[0].observe16);
        const int oldest = at < lot->oldest ? at : lot->oldest, last = at > newest ? at : newest;
        unsigned known = 0;
        while (known < lot->named && lot->targets[known] != claims[i].target) {
            known++;
        }
        const unsigned named = known < lot->named ? lot->named : known + 1;
        if (last - oldest > (int)HIT_LOT_SPREAD || HIT_LOT_BYTES(named, i + 1) > capacity) {
            return;
        }
        lot->targets[known] = claims[i].target;
        lot->which[i] = (unsigned char)known;
        lot->named = named;
        lot->oldest = oldest;
        newest = last;
        lot->count = i + 1;
    }
}
/* How many of the first `count` hits go into `capacity` bytes together. */
static unsigned hit_payload_fit(const hit_claim *claims, unsigned count, size_t capacity) {
    hit_lot lot;
    hit_lot_gather(claims, count, capacity, &lot);
    return lot.count;
}
static size_t hit_payload_encode(const hit_claim *claims, unsigned count, unsigned char *out,
                                 size_t capacity) {
    hit_lot lot;
    if (!count || count > HIT_CLAIMS_MAX) {
        return 0;
    }
    hit_lot_gather(claims, count, capacity, &lot);
    if (lot.count != count) {
        return 0;
    }
    const uint16_t first = (uint16_t)(claims[0].observe16 + lot.oldest);
    out[0] = (unsigned char)count;
    out[1] = (unsigned char)(HIT_LOT_VERSION << 4 | lot.named);
    out[2] = (unsigned char)first;
    out[3] = (unsigned char)(first >> 8);
    for (unsigned k = 0; k < lot.named; k++) {
        for (unsigned i = 0; i < 8; i++) {
            out[HIT_LOT_HEAD + HIT_LOT_TARGET * k + i] = (unsigned char)(lot.targets[k] >> (8 * i));
        }
    }
    for (unsigned n = 0; n < count; n++) {
        const hit_claim *c = &claims[n];
        unsigned char *p = out + HIT_LOT_BYTES(lot.named, n);
        const unsigned word = (unsigned)(uint16_t)(c->observe16 - first) | (unsigned)lot.which[n] << 5 |
                              (c->kind == HIT_OUTGOING ? 1u : 0u) << 9;
        p[0] = (unsigned char)word;
        p[1] = (unsigned char)(word >> 8);
        for (unsigned i = 0; i < 8; i++) {
            p[2 + i] = (unsigned char)(c->projectile >> (8 * i));
        }
        for (unsigned i = 0; i < 3; i++) {
            const uint16_t v = (uint16_t)c->point[i];
            p[10 + 2 * i] = (unsigned char)v;
            p[11 + 2 * i] = (unsigned char)(v >> 8);
        }
    }
    return HIT_LOT_BYTES(lot.named, count);
}
/* A projectile stands once in a payload. */
static int hit_payload_once(const hit_claim *claims, unsigned i) {
    for (unsigned j = 0; j < i; j++) {
        if (claims[j].projectile == claims[i].projectile) {
            return 0;
        }
    }
    return 1;
}
/* A lot has one encoding: its targets once each, in the order in which the hits name them, its oldest hit at 0 ticks. */
static int hit_lot_decode(const unsigned char *p, unsigned length, hit_claim *claims, unsigned *count) {
    const unsigned n = p[0], named = p[1] & 15u;
    uint64_t targets[HIT_CLAIMS_MAX];
    unsigned seen = 0, oldest = HIT_LOT_SPREAD;
    if (length < HIT_LOT_HEAD || n > HIT_CLAIMS_MAX || !named || named > n || length != HIT_LOT_BYTES(named, n)) {
        return 0;
    }
    const uint16_t first = (uint16_t)(p[2] | p[3] << 8);
    for (unsigned k = 0; k < named; k++) {
        targets[k] = 0;
        for (unsigned i = 0; i < 8; i++) {
            targets[k] |= (uint64_t)p[HIT_LOT_HEAD + HIT_LOT_TARGET * k + i] << (8 * i);
        }
        for (unsigned i = 0; i < k; i++) {
            if (targets[i] == targets[k]) {
                return 0;
            }
        }
        if (!targets[k]) {
            return 0;
        }
    }
    for (unsigned at = 0; at < n; at++) {
        const unsigned char *b = p + HIT_LOT_BYTES(named, at);
        const unsigned word = b[0] | (unsigned)b[1] << 8, after = word & 31u, which = word >> 5 & 15u;
        hit_claim *c = &claims[at];
        memset(c, 0, sizeof(*c));
        if (word >> 10 || which > seen || which >= named) {
            return 0;
        }
        seen += which == seen;
        oldest = after < oldest ? after : oldest;
        c->kind = word >> 9 ? HIT_OUTGOING : HIT_INCOMING;
        c->observe16 = (uint16_t)(first + after);
        c->target = targets[which];
        for (unsigned i = 0; i < 8; i++) {
            c->projectile |= (uint64_t)b[2 + i] << (8 * i);
        }
        for (unsigned i = 0; i < 3; i++) {
            c->point[i] = (int16_t)(uint16_t)(b[10 + 2 * i] | b[11 + 2 * i] << 8);
            if (c->point[i] == INT16_MIN) {
                return 0;
            }
        }
        if (!c->projectile || !hit_payload_once(claims, at)) {
            return 0;
        }
    }
    if (seen != named || oldest) {
        return 0;
    }
    *count = n;
    return 1;
}
static int hit_payload_decode(const unsigned char *p, unsigned length, hit_claim *claims, unsigned *count) {
    if (length < 2 || !p[0]) {
        return 0;
    }
    if (p[1] >> 4 == HIT_LOT_VERSION) {
        return hit_lot_decode(p, length, claims, count);
    }
    if (p[0] > HIT_CLAIMS_OLD_MAX || length != 1 + (unsigned)p[0] * HIT_CLAIM_BYTES) {
        return 0;
    }
    for (unsigned i = 0; i < p[0]; i++) {
        if (!hit_claim_decode(p + 1 + i * HIT_CLAIM_BYTES, &claims[i]) || !hit_payload_once(claims, i)) {
            return 0;
        }
    }
    *count = p[0];
    return 1;
}
