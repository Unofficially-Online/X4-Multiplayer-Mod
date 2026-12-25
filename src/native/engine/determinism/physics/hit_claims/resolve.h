/* Hit claims, part: integer geometry, validation, and resolution in rank order; the reset. */

/* ---- Integer geometry ---- */

/* Target-local point (1/8 m) to world millimetres: position + sum(local * row). */
static void hit_world_point(const hit_target *t, const int16_t point[3], int64_t out[3]) {
    for (unsigned k = 0; k < 3; k++) {
        int64_t sum = 0;
        for (unsigned j = 0; j < 3; j++) {
            sum += (int64_t)point[j] * HIT_POINT_UNIT_MM * (int64_t)t->rows[3 * j + k];
        }
        out[k] = t->position[k] + (sum >= 0 ? (sum + (1 << 29)) >> 30 : -((-sum + (1 << 29)) >> 30));
    }
}
static int64_t hit_norm1(const int64_t v[3]) {
    int64_t n = 0;
    for (unsigned i = 0; i < 3; i++) {
        n += v[i] < 0 ? -v[i] : v[i];
    }
    return n;
}
/* Squared distance bound in integers: |d|^2 <= bound^2 with bound from speeds
 * (L1 norms bound the Euclidean ones from above). Values stay below 2^62. */
static int hit_within(const int64_t a[3], const int64_t b[3], int64_t bound) {
    int64_t sum = 0;
    if (bound < 0 || bound > (INT64_C(1) << 30)) {
        return 0;
    }
    for (unsigned i = 0; i < 3; i++) {
        int64_t d = a[i] - b[i];
        if (d < 0) {
            d = -d;
        }
        if (d > bound) {
            return 0;
        }
        sum += d * d;
    }
    return sum <= bound * bound;
}

/* ---- Validation and resolution ---- */

/* The slot whose ship is id, else 0. */
static unsigned hit_side(const hit_world *w, uint64_t id, unsigned slots) {
    for (unsigned s = 1; s <= slots; s++) {
        if (w->slot_ship(w->context, s) == id) {
            return s;
        }
    }
    return 0;
}
static unsigned hit_validate(const hit_world *w, const hit_staged *s, unsigned slots, unsigned delay,
                             int policy, int64_t world_mm[3]) {
    /* delay is the slack in ticks: the wire delay, the lookahead window, and what the claim waited to be sent */
    hit_projectile p;
    hit_target t;
    const hit_claim *c = &s->claim;
    uint64_t own = w->slot_ship(w->context, s->slot);
    if (!own) {
        return HIT_REFUSED_OWNER;
    }
    if (hit_was_consumed(c->projectile)) {
        return HIT_REFUSED_CONSUMED;
    }
    if (!w->projectile(w->context, c->projectile, &p)) {
        return HIT_REFUSED_PROJECTILE;
    }
    if (!w->target(w->context, c->target, &t)) {
        return HIT_REFUSED_TARGET;
    }
    if (c->kind == HIT_INCOMING ? (c->target != own) : (p.shooter != own)) {
        return HIT_REFUSED_OWNER;
    }
    if (p.shooter == c->target) {
        return HIT_REFUSED_SELF;
    }
    /* Player versus player: both owners may claim the same projectile. */
    const int pvp = hit_side(w, p.shooter, slots) && hit_side(w, c->target, slots),
              deferred = (c->flags & HIT_STAGED_DEFERRED) != 0;
    if (pvp && policy == HIT_POLICY_SHOOTER && c->kind == HIT_INCOMING) {
        return HIT_REFUSED_PVP;
    }
    int64_t local[3];
    for (unsigned i = 0; i < 3; i++) {
        local[i] = (int64_t)c->point[i] * HIT_POINT_UNIT_MM;
    }
    if (!hit_within(local, (const int64_t[3]){0, 0, 0}, t.radius + HIT_POINT_MARGIN_MM)) {
        return HIT_REFUSED_POINT;
    }
    hit_world_point(&t, c->point, world_mm);
    if (deferred) {
        return HIT_ACCEPTED; /* the victim's policy: its distance was checked when it was deferred */
    }
    /* The simulated projectile at t versus the claimed impact: both sides may
     * have moved up to delay+2 ticks since what the claimant saw. */
    int64_t bound = (hit_norm1(p.velocity) + hit_norm1(t.velocity)) * (int64_t)(delay + 2) + HIT_TOLERANCE_MM;
    if (!hit_within(p.position, world_mm, bound)) {
        return HIT_REFUSED_DISTANCE;
    }
    if (pvp && policy == HIT_POLICY_VICTIM && c->kind == HIT_OUTGOING) {
        return HIT_DEFERRED; /* the victim's policy: wait for the victim's own claim */
    }
    return HIT_ACCEPTED;
}
/* The victim's policy: the wait D, and a valid shooter claim staged again for tick apply with the deferred
 * flag (0: that tick is full). */
static unsigned hit_defer_ticks(unsigned lookahead) {
    const unsigned d = HIT_DEFER_TICKS + lookahead;
    return d < HIT_RING / 2 ? d : HIT_RING / 2 - 1;
}
static int hit_defer(const hit_staged *s, uint64_t apply) {
    unsigned at = (unsigned)(apply % HIT_RING);
    if (hit_stage_tick[at] != apply) {
        hit_stage_tick[at] = apply;
        hit_stage_count[at] = 0;
    }
    if (hit_stage_count[at] >= HIT_STAGED_MAX) {
        ++hit_stage_overflow;
        return 0;
    }
    hit_staged *d = &hit_stage_ring[at][hit_stage_count[at]++];
    *d = *s;
    d->claim.flags |= HIT_STAGED_DEFERRED;
    d->apply = apply;
    return 1;
}
static unsigned hit_rank(const hit_world *w, const hit_staged *s, unsigned slots, int policy) {
    hit_projectile p;
    if (policy == HIT_POLICY_FIRST || !w->projectile(w->context, s->claim.projectile, &p)) {
        return 0;
    }
    if (!hit_side(w, p.shooter, slots) || !hit_side(w, s->claim.target, slots)) {
        return 0;
    }
    return (policy == HIT_POLICY_SHOOTER) == (s->claim.kind == HIT_OUTGOING) ? 0 : 1;
}
/* Every client at tick t, after admission: resolve and apply the claims of t.
 * delay = wire delay d, lookahead = protocol 4 window k (both widen the bound:
 * an incoming claim waits 1+k ticks for admission). Returns the number of
 * outcomes written; *receipt gets their fold. */
static unsigned hit_resolve(const hit_world *w, uint64_t t, unsigned slots, unsigned delay,
                            unsigned lookahead, int policy, hit_outcome *out, unsigned capacity,
                            uint64_t *receipt) {
    unsigned at = (unsigned)(t % HIT_RING), n = hit_stage_tick[at] == t ? hit_stage_count[at] : 0,
             order[HIT_STAGED_MAX], ranks[HIT_STAGED_MAX];
    *receipt = 0;
    for (unsigned i = 0; i < n; i++) {
        order[i] = i;
        ranks[i] = hit_rank(w, &hit_stage_ring[at][i], slots, policy);
    }
    for (unsigned i = 1; i < n; i++) { /* insertion sort: (rank, observe, slot, index) */
        unsigned v = order[i], j = i;
        const hit_staged *a = &hit_stage_ring[at][v];
        while (j) {
            const hit_staged *b = &hit_stage_ring[at][order[j - 1]];
            unsigned ra = ranks[v], rb = ranks[order[j - 1]];
            int before = ra != rb                   ? ra < rb
                         : a->observe != b->observe ? a->observe < b->observe
                         : a->slot != b->slot       ? a->slot < b->slot
                                                    : a->index < b->index;
            if (!before) {
                break;
            }
            order[j] = order[j - 1];
            --j;
        }
        order[j] = v;
    }
    unsigned written = 0;
    for (unsigned k = 0; k < n; k++) {
        const hit_staged *s = &hit_stage_ring[at][order[k]];
        int64_t world_mm[3] = {0, 0, 0};
        unsigned result = hit_validate(w, s, slots, delay + lookahead + hit_waited(s, lookahead), policy, world_mm);
        if (result == HIT_DEFERRED && !hit_defer(s, t + hit_defer_ticks(lookahead))) {
            result = HIT_REFUSED_PVP;
        }
        if (result == HIT_ACCEPTED) {
            if (w->apply && w->apply(w->context, s, world_mm)) {
                hit_consume(s->claim.projectile);
            } else {
                result = HIT_REFUSED_APPLY;
            }
        }
        uint64_t mix = lockstep_seed(HIT_DOMAIN, t, s->claim.projectile, s->claim.target, s->slot, result);
        *receipt += mix;
        hit_receipt_total += mix;
        ++hit_counts[result];
        if (written < capacity) {
            hit_outcome *o = &out[written++];
            o->projectile = s->claim.projectile;
            o->target = s->claim.target;
            o->receipt = mix;
            o->slot = s->slot;
            o->index = s->index;
            o->result = result;
        }
    }
    hit_stage_count[at] = 0;
    return written;
}
static void hit_reset(void) {
    memset(hit_consumed, 0, sizeof(hit_consumed));
    hit_consumed_count = 0;
    memset(hit_stage_tick, 0, sizeof(hit_stage_tick));
    memset(hit_stage_count, 0, sizeof(hit_stage_count));
    memset(hit_counts, 0, sizeof(hit_counts));
    hit_receipt_total = 0;
    hit_stage_overflow = 0;
}
