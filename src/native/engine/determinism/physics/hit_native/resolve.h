/* Hit native, part: slot 6 of each tick. This client's proposal, every slot's admission, the world that
 * validates claims from simulated state only, and the resolution that applies them. */

/* ---- Proposal and admission ---- */

/* The bytes this tick's hits leave free for what this PC tells about its sectors, which goes in the message behind
 * them: 0 unless that has waited too long (perf/sector_owner/records.rs, room_wanted). */
#ifdef X4_RUST_BRIDGE
extern size_t x4sown_records_room(uint64_t tick);
#else
static size_t x4sown_records_room(uint64_t tick) {
    (void)tick;
    return 0;
}
#endif
static size_t (*hitn_room_override)(uint64_t tick); /* tests */
/* X4MP_HIT_HOLD=N (a test's, 1 to 200; default 0: nothing here acts; each client may have its own): a burst by force.
 * Nothing is told until N claims wait or the oldest has waited half its window; then the queue empties as ever. */
static volatile LONG hitn_hold = -1;
static int hitn_hold_lets;
static int hitn_held(uint64_t tick) {
    if (hitn_hold < 0) {
        char value[8];
        const DWORD got = GetEnvironmentVariableA("X4MP_HIT_HOLD", value, sizeof(value));
        const int most = got > 0 && got < sizeof(value) ? atoi(value) : 0;
        hitn_hold = most > 0 && most <= 200 ? most : 0;
    }
    if (!hitn_hold) {
        return 0;
    }
    if (!hitn_queue_count) {
        hitn_hold_lets = 0;
    } else if (hitn_queue_count >= (unsigned)hitn_hold || hitn_queue[0].observe + HIT_WINDOW / 2 <= tick) {
        hitn_hold_lets = 1;
    }
    return !hitn_hold_lets;
}

/* This tick's proposal: the queued claims whose shots have a name (names.h), then the oldest others that fit in budget
 * bytes (at most HIT_CLAIMS_MAX); claims whose observe tick would leave the window
 * before admission are dropped (counted). The rest stay queued. */
static int hitn_proposal(uint64_t tick, unsigned char *out, size_t capacity, size_t *length) {
    *length = 0;
    if (!hitn_armed) {
        return 1;
    }
    unsigned kept = 0;
    for (unsigned i = 0; i < hitn_queue_count; i++) {
        if (hitn_queue[i].observe + HIT_WINDOW < tick) {
            ++hitn_queue_expired;
            continue;
        }
        hitn_queue[kept++] = hitn_queue[i];
    }
    hitn_queue_count = kept;
    hitn_names_close(tick); /* also in a step that tells nothing */
    const size_t room = hitn_room_override ? hitn_room_override(tick) : x4sown_records_room(tick);
    capacity = capacity > room ? capacity - room : 0;
    if (hitn_held(tick)) {
        return 1;
    }
    const size_t named = hitn_names_tell(tick, out, capacity);
    *length = named;
    hitn_proposals += named != 0;
    const unsigned most = hitn_queue_count < HIT_CLAIMS_MAX ? hitn_queue_count : HIT_CLAIMS_MAX;
    hit_claim claims[HIT_CLAIMS_MAX];
    for (unsigned i = 0; i < most; i++) {
        claims[i] = hitn_queue[i].claim;
    }
    const unsigned n = hit_payload_fit(claims, most, capacity - named);
    if (!n) {
        return 1;
    }
    const size_t bytes = hit_payload_encode(claims, n, out + named, capacity - named);
    if (!bytes) {
        return named != 0;
    }
    *length = named + bytes;
    if (named) {
        out[1] |= 1; /* a lot of the others follows */
    }
    memmove(hitn_queue, hitn_queue + n, (hitn_queue_count - n) * sizeof(*hitn_queue));
    hitn_queue_count -= n;
    hitn_proposals += named == 0;
    return 1;
}
static int hitn_admit(unsigned slot, const unsigned char *payload, unsigned length, uint64_t tick) {
    hit_claim claims[HIT_NAMED_MAX + HIT_CLAIMS_MAX];
    unsigned count = 0, more = 0, lost = 0;
    int ok = hitn_armed && slot >= 1 && slot <= pilot_slot_count && slot <= HIT_SLOTS;
    if (ok && length >= 2 && payload[1] >> 4 == HITN_NAMES_VERSION) {
        const unsigned used = hitn_names_claims(slot, payload, length, tick, claims, &count, &lost);
        ok = used && (used == length || (length - used >= 2 && payload[used + 1] >> 4 == HIT_LOT_VERSION &&
                                         hit_payload_decode(payload + used, length - used, claims + count, &more)));
    } else {
        ok = ok && hit_payload_decode(payload, length, claims, &more);
    }
    if (!ok) {
        ++hitn_admit_refused;
        return 0;
    }
    hitn_names_lost += lost;
    hitn_names_read += count - lost;
    count += more;
    hitn_admitted += hit_stage(slot, claims, count, tick, pilot_delay, wire_lookahead);
    return 1;
}

/* ---- The world for validation ---- */

/* World view for determinism/physics/hit_claims.h validation, from simulated state only. */
typedef struct {
    unsigned char *bullet, *target;
    uint64_t zone, tick;
    float forward[3];
    double now;
} hitn_world_context;
static int hitn_world_projectile(void *context, uint64_t key, hit_projectile *out) {
    hitn_world_context *c = context;
    hitn_projectile *e = hitn_by_key(key);
    float position[3], velocity[3];
    unsigned char *zone = NULL, *weapon = NULL;
    int hits = 0;
    unsigned flags = 0, limit = 0;
    c->bullet = NULL;
    if (!e || !(e->flags & HITN_KEYED) || hitn_find(e->runtime) != e->object || hitn_place_shot(e->object) ||
        !hitn_vtable_is(e->object, HITN_BULLET_VTABLE) || !read_local(e->object + 0x280, &hits, 4) ||
        !hitn_bullet_flags(e->object, &flags, &limit) || (flags & (HITN_BEAM | HITN_PIERCE)) ||
        (limit && (unsigned)hits >= limit) || !hitn_bullet_motion(e->object, c->now, position, velocity) ||
        !read_local(e->object + 0x70, &zone, 8)) {
        return 0;
    }
    read_local(e->object + 0x2a0, &weapon, 8);
    unsigned slot = hitn_slot_of(weapon);
    out->shooter = slot ? hitn_slot_saved(slot) : e->shooter;
    double speed = sqrt((double)velocity[0] * velocity[0] + (double)velocity[1] * velocity[1] +
                        (double)velocity[2] * velocity[2]);
    for (unsigned i = 0; i < 3; i++) {
        out->position[i] = llround((double)position[i] * 1000.0);
        out->velocity[i] = llround((double)velocity[i] * 1000.0 * PREDICT_DT);
        c->forward[i] = speed > 0 ? (float)(velocity[i] / speed) : 0.0f;
    }
    c->bullet = e->object;
    c->zone = (uint64_t)(uintptr_t)zone;
    return 1;
}
static int hitn_world_target(void *context, uint64_t id, hit_target *out) {
    hitn_world_context *c = context;
    float bank[24];
    unsigned char *zone = NULL;
    c->target = NULL;
    unsigned char *object = hitn_find(hitn_runtime_of(id));
    if (!object || !hitn_bank(object, bank) || !read_local(object + 0x70, &zone, 8) ||
        (uint64_t)(uintptr_t)zone != c->zone) {
        return 0;
    }
    double speed = sqrt((double)bank[16] * bank[16] + (double)bank[17] * bank[17] +
                        (double)bank[18] * bank[18]); /* frame-free magnitude */
    if (!isfinite(speed)) {
        return 0;
    }
    for (unsigned i = 0; i < 3; i++) {
        if (!isfinite(bank[i])) {
            return 0;
        }
        out->position[i] = llround((double)bank[i] * 1000.0);
        out->velocity[i] = 0;
        for (unsigned j = 0; j < 3; j++) {
            float r = bank[4 * (i + 1) + j];
            if (!isfinite(r) || fabsf(r) > 1.01f) {
                return 0;
            }
            out->rows[3 * i + j] = (int32_t)lrint((double)r * 1073741824.0);
        }
    }
    out->velocity[0] = (int64_t)ceil(speed * 1000.0 * PREDICT_DT * 1.7320508075688772);
    out->radius = HITN_RADIUS_MM;
    c->target = object;
    return 1;
}
static uint64_t hitn_world_slot_ship(void *context, unsigned slot) {
    (void)context;
    return hitn_slot_saved(slot);
}
static int hitn_world_apply(void *context, const hit_staged *s, const int64_t world_mm[3]) {
    hitn_world_context *c = context;
    (void)world_mm;
    if (!c->bullet || !c->target) {
        return 0;
    }
    float bank[24];
    if (!hitn_bank(c->target, bank)) {
        return 0;
    }
    float info[16] = {0}, normal[4] = {0};
    for (unsigned i = 0; i < 3; i++) {
        info[i] = (float)s->claim.point[i] * 0.125f;
    }
    info[4] = info[9] = info[14] = 1.0f; /* identity rotation rows; w = 0 */
    for (unsigned j = 0; j < 3; j++) {
        normal[j] = -(c->forward[0] * bank[4 * (j + 1)] + c->forward[1] * bank[4 * (j + 1) + 1] +
                      c->forward[2] * bank[4 * (j + 1) + 2]);
    }
    void **tls = *(void ***)((unsigned char *)NtCurrentTeb() + 0x58);
    volatile uint64_t *word =
            hitn_word_override ? hitn_word_override
            : tls && tls[0] ? (volatile uint64_t *)((unsigned char *)tls[0] + X4_OFF_THREAD_STATE_RNG_STATE)
                            : NULL;
    if (!word) {
        return 0;
    }
    const uint64_t saved = *word;
    volatile int done = 0;
    int hits = 0;
    __try {
        *word = lockstep_seed(HIT_DOMAIN, c->tick, s->claim.projectile, s->claim.target, s->slot,
                              0x494e4a); /* "INJ" */
        ((hitn_onhit_fn)(X4P(HITN_ONHIT)))(c->bullet, c->target, info, normal, c->now);
        if (read_local(c->bullet + 0x280, &hits, 4)) {
            ++hits;
            hitn_write(c->bullet + 0x280, &hits, 4);
        }
        ((hitn_cancel_fn)(X4P(HITN_CANCEL)))(c->bullet, 0xeb);
        ((hitn_kill_fn)(X4P(HITN_KILL)))(c->bullet, 2, c->target, c->now);
        done = 1;
    } __finally {
        DWORD error = GetLastError();
        *word = saved; /* injected draws never reach the simulation stream */
        if (AbnormalTermination()) {
            InterlockedIncrement64(&hitn_failures);
            hitn_stage = "inject_unwound";
        }
        SetLastError(error);
    }
    if (done) {
        ++hitn_applied;
    }
    return done;
}

/* ---- Resolution ---- */

/* X4's two calls that give a shot another end (here and in kept.h) only write it down, in a list of its
 * own; the next one who posts an event or asks for one brings it to the shot. The hits of a step count
 * behind the world's step, so the last one's lay in that list when a late join's save and package were
 * taken: both name the shot's old end. READ in a package (25 Dec, a battle): of five hits counted in step T
 * four shots ended at T, the fifth in 44 steps; it was gone at the host one step later and flew on at the
 * joiner. So the list is emptied here, on every client in the same step, as X4 does it. The hits themselves
 * do not change by it. */
static struct {
    uint64_t steps, ends; /* the steps that did it; the ends there were by then */
} hitn_settled;
static void hitn_settle(void) {
    const uint64_t ends = hitn_applied + hitn_kept;
    if (ends != hitn_settled.ends) {
        hitn_settled.ends = ends;
        ++hitn_settled.steps;
        ((hitn_flush_fn)(X4P(HITN_FLUSH)))();
    }
}

_Static_assert(48 + 47 * HIT_STAGED_MAX < HITN_RECEIPT_BYTES, "a tick's hits fit their text");
/* Every client, slot 6: apply the claims due at tick; out gets the HITS_1 receipt. */
static int hitn_resolve(uint64_t tick, char *out, size_t capacity) {
    if (!hitn_armed) {
        return 0;
    }
    hitn_names_close(tick);
    hitn_world_context context = {.tick = tick, .now = hitn_now()};
    hit_world world = {&context, hitn_world_projectile, hitn_world_target, hitn_world_slot_ship,
                       hitn_world_apply};
    hit_outcome outcomes[HIT_STAGED_MAX];
    uint64_t receipt = 0;
    InterlockedIncrement(&hitn_apply_depth);
    unsigned n = 0;
    __try {
        n = hit_resolve(&world, tick, pilot_slot_count, pilot_delay, wire_lookahead, hitn_policy, outcomes,
                        HIT_STAGED_MAX, &receipt);
        hitn_settle();
    } __finally {
        InterlockedDecrement(&hitn_apply_depth);
    }
    hitn_resolved += n;
    hitn_receipt += receipt;
    hitn_last_tick = tick;
    ++hitn_frames;
    int length = snprintf(out, capacity, "HITS_1:%llu:%u:%016llx", (unsigned long long)tick, n,
                          (unsigned long long)receipt);
    for (unsigned i = 0; length > 0 && (size_t)length < capacity && i < n; i++) {
        length += snprintf(out + length, capacity - (size_t)length, ",%u/%016llx/%016llx/%s",
                           outcomes[i].slot, (unsigned long long)outcomes[i].projectile,
                           (unsigned long long)outcomes[i].target, hit_result_names[outcomes[i].result]);
    }
    return length > 0 && (size_t)length < capacity ? length : 0;
}
