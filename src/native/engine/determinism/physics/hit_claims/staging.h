/* Hit claims, part: admission. Each claim is staged for its apply tick; a resolved projectile is
 * consumed. */

/* Admission at tick r (the blob was sealed with report r-1-lookahead):
 * reconstruct the observe tick and stage every claim for its apply tick.
 * Returns the number staged; claims that can never apply are counted as
 * late/far. */
static unsigned hit_stage(unsigned slot, const hit_claim *claims, unsigned count, uint64_t r, unsigned delay,
                          unsigned lookahead) {
    unsigned staged = 0;
    if (!slot || slot > HIT_SLOTS || r < 2 + (uint64_t)lookahead || !delay || delay >= HIT_RING / 2 ||
        lookahead >= HIT_RING / 2) {
        return 0;
    }
    const uint64_t sealed = r - 1 - lookahead;
    for (unsigned i = 0; i < count; i++) {
        const hit_claim *c = &claims[i];
        uint64_t back = (uint16_t)((uint16_t)sealed - c->observe16);
        if (back > HIT_WINDOW || back > sealed) {
            ++hit_counts[HIT_REFUSED_FAR];
            continue;
        }
        uint64_t observe = sealed - back, apply = c->kind == HIT_INCOMING ? r : observe + delay;
        if (apply < r) {
            ++hit_counts[HIT_REFUSED_LATE];
            continue;
        }
        unsigned at = (unsigned)(apply % HIT_RING);
        if (hit_stage_tick[at] != apply) {
            hit_stage_tick[at] = apply;
            hit_stage_count[at] = 0;
        }
        if (hit_stage_count[at] >= HIT_STAGED_MAX) {
            ++hit_stage_overflow;
            continue;
        }
        hit_staged *s = &hit_stage_ring[at][hit_stage_count[at]++];
        s->claim = *c;
        s->observe = observe;
        s->apply = apply;
        s->slot = slot;
        s->index = i;
        ++staged;
    }
    return staged;
}
/* Ticks an incoming claim waited for room in its owner's input before it was sealed. */
static unsigned hit_waited(const hit_staged *s, unsigned lookahead) {
    const uint64_t behind = s->apply - s->observe, sent = 1 + (uint64_t)lookahead;
    return s->claim.kind == HIT_INCOMING && behind > sent ? (unsigned)(behind - sent) : 0;
}
static int hit_was_consumed(uint64_t key) {
    for (unsigned i = 0; i < hit_consumed_count; i++) {
        if (hit_consumed[i] == key) {
            return 1;
        }
    }
    return 0;
}
/* Consumed projectile keys, oldest half dropped when full. An applied claim
 * also ends the native projectile (it then fails the projectile lookup), so
 * this set only has to cover the same tick and the native removal lag. */
static void hit_consume(uint64_t key) {
    if (hit_consumed_count >= HIT_CONSUMED_CAP) {
        memmove(hit_consumed, hit_consumed + HIT_CONSUMED_CAP / 2, sizeof(hit_consumed) / 2);
        hit_consumed_count = HIT_CONSUMED_CAP / 2;
    }
    hit_consumed[hit_consumed_count++] = key;
}
