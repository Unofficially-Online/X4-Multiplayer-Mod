#ifndef X4MP_RUST_JOIN_WORLD
/* Join world part: RCNT, ECOS, TRDN, NPCA, CODE, ENGR, TURT, BAYF: per-object state a load resets. Included
 * by session/join/join_world.h only. */

/* ---- RCNT: the reference counts of created objects ---- */

/* in Rust: session/join/join_world/state.rs */
/* A ship the session created and docked held two more references on the joiner from its load on and never
 * dropped them: once destroyed, it was never deleted there. They were its bay's two views', which VIEWK cuts and
 * gives back since 24 Dec. The capture takes the count of every object the session created. With
 * native_gate_join_rcnt (a join default) the admission compares: rcnt= in the JOIN status row counts the objects
 * with more here than there (a holder of this PC's own, or a reference that no part gave back), equal, less or not
 * comparable, and missing. */
static int join_rcnt_on;
static uint64_t join_rcnt_higher, join_rcnt_equal, join_rcnt_kept, join_rcnt_missing;
/* in Rust: session/join/join_world/objects_reset.rs */
/* Every object the session created: any object whose vtable lies in the image (ships and bays were not
 * enough). */
static int join_rcnt_type(unsigned char *o) {
    uintptr_t vt = 0;
    return o && join_read(o, &vt, 8) && vt >= (uintptr_t)image && X4R(vt) < JOIN_FLIGHT_IMAGE;
}
static int join_rcnt_cmp(const void *a, const void *b) {
    uint64_t x = ((const join_rcnt_rec *)a)->portable, y = ((const join_rcnt_rec *)b)->portable;
    return x < y ? -1 : x > y;
}
static void join_capture_rcnt(join_tables *t) {
    uint32_t cap = 0;
    for (uint32_t i = 0; i < t->nids; i++) {
        if (!(t->ids[i].portable >> 63)) {
            continue;
        }
        unsigned char *o = join_object(t->ids[i].runtime);
        join_rcnt_rec r;
        if (!join_rcnt_type(o)) {
            continue;
        }
        memset(&r, 0, sizeof(r));
        r.portable = t->ids[i].portable;
        if (!join_read(o + 0x40, &r.count, 4) || !r.count) {
            continue;
        }
        if (!JOIN_PUSH(t->rcnt, t->nrcnt, cap, r)) {
            return;
        }
    }
    if (t->nrcnt > 1) {
        qsort(t->rcnt, t->nrcnt, sizeof(*t->rcnt), join_rcnt_cmp);
    }
}

/* ---- ECOS: the containers' economy schedules ---- */

/* in Rust: session/join/join_world/state.rs */
/* A load sets a container's next economy run from its saved last one plus a keyed draw
 * (determinism/random/economy_load.h); the session's came from its own update's draw. A container whose
 * economy ran during the session ran it at another time on the joiner, and its trade offers with it. The
 * capture takes the next and last run of every station, build storage and ship. With native_gate_join_ecos (a
 * join default) the admission writes the session's where they differ. Counted in the JOIN status row
 * (ecos=). */
static int join_ecos_on;
static uint64_t join_ecos_written, join_ecos_equal, join_ecos_missing;
/* in Rust: session/join/join_world/objects_reset.rs */
static const uint32_t join_ecos_vtables[] = {
        0x2b764d8u, 0x2aaca18u, 0x2b7d738u, 0x2b7feb8u,
        0x2b82440u, 0x2b9bff8u, 0x2b99a88u}; /* Station, BuildStorage, ShipXS..XL */
static int join_ecos_type(unsigned char *o) {
    uintptr_t vt = 0;
    if (!o || !join_read(o, &vt, 8) || vt < (uintptr_t)image) {
        return 0;
    }
    for (unsigned i = 0; i < sizeof(join_ecos_vtables) / sizeof(*join_ecos_vtables); i++) {
        if (vt == (uintptr_t)X4P(join_ecos_vtables[i])) {
            return 1;
        }
    }
    return 0;
}
static int join_ecos_cmp(const void *a, const void *b) {
    uint64_t x = ((const join_ecos_rec *)a)->portable, y = ((const join_ecos_rec *)b)->portable;
    return x < y ? -1 : x > y;
}
static void join_capture_ecos(join_tables *t) {
    uint32_t cap = 0;
    for (uint32_t i = 0; i < t->nids; i++) {
        if (!t->ids[i].portable) {
            continue;
        }
        unsigned char *o = join_object(t->ids[i].runtime);
        join_ecos_rec r;
        if (!join_ecos_type(o)) {
            continue;
        }
        memset(&r, 0, sizeof(r));
        r.portable = t->ids[i].portable;
        if (!join_read(o + 0xa38, &r.next, 8) || !join_read(o + 0xa40, &r.last, 8)) {
            continue;
        }
        if (!JOIN_PUSH(t->ecos, t->necos, cap, r)) {
            return;
        }
    }
    if (t->necos > 1) {
        qsort(t->ecos, t->necos, sizeof(*t->ecos), join_ecos_cmp);
    }
    {
        uint32_t k = 0;
        for (uint32_t i = 0; i < t->necos; i++) {
            if (k && t->ecos[k - 1].portable == t->ecos[i].portable) {
                continue;
            }
            t->ecos[k++] = t->ecos[i];
        }
        t->necos = k;
    }
}
static void join_admit_ecos(const join_tables *s, const join_tables *mine) {
    join_ecos_written = join_ecos_equal = join_ecos_missing = 0;
    if (!join_ecos_on) {
        return;
    }
    for (uint32_t i = 0; i < s->necos; i++) {
        const join_ecos_rec *r = &s->ecos[i];
        unsigned char *o = join_object(join_runtime_of(mine, r->portable));
        if (!join_ecos_type(o)) {
            ++join_ecos_missing;
            continue;
        }
        int changed = join_poke((uintptr_t)(o + 0xa38), &r->next, 8);
        changed |= join_poke((uintptr_t)(o + 0xa40), &r->last, 8);
        if (changed) {
            ++join_ecos_written;
        } else {
            ++join_ecos_equal;
        }
    }
}

/* ---- TRDN: the containers' next trade offer update ---- */

/* in Rust: session/join/join_world/state.rs */
/* X4 rebuilds a container's trade offers only when their next update is due. The save does not hold that time
 * and a load leaves it at -1, so the first trade query on the joiner rebuilt offers the session would not
 * touch for a while. The capture takes the time from ECOS's classes; with native_gate_join_trdn (a join
 * default) the admission writes the session's where it differs. Counted in the JOIN status row (trdn=). */
static int join_trdn_on;
static uint64_t join_trdn_written, join_trdn_equal, join_trdn_missing;
/* in Rust: session/join/join_world/objects_reset.rs */
static int join_trdn_cmp(const void *a, const void *b) {
    uint64_t x = ((const join_trdn_rec *)a)->portable, y = ((const join_trdn_rec *)b)->portable;
    return x < y ? -1 : x > y;
}
static void join_capture_trdn(join_tables *t) {
    uint32_t cap = 0;
    for (uint32_t i = 0; i < t->nids; i++) {
        if (!t->ids[i].portable) {
            continue;
        }
        unsigned char *o = join_object(t->ids[i].runtime);
        join_trdn_rec r;
        if (!join_ecos_type(o)) {
            continue;
        }
        memset(&r, 0, sizeof(r));
        r.portable = t->ids[i].portable;
        if (!join_read(o + 0x928, &r.next, 8)) {
            continue;
        }
        if (!JOIN_PUSH(t->trdn, t->ntrdn, cap, r)) {
            return;
        }
    }
    if (t->ntrdn > 1) {
        qsort(t->trdn, t->ntrdn, sizeof(*t->trdn), join_trdn_cmp);
    }
    {
        uint32_t k = 0;
        for (uint32_t i = 0; i < t->ntrdn; i++) {
            if (k && t->trdn[k - 1].portable == t->trdn[i].portable) {
                continue;
            }
            t->trdn[k++] = t->trdn[i];
        }
        t->ntrdn = k;
    }
}
static void join_admit_trdn(const join_tables *s, const join_tables *mine) {
    join_trdn_written = join_trdn_equal = join_trdn_missing = 0;
    if (!join_trdn_on) {
        return;
    }
    for (uint32_t i = 0; i < s->ntrdn; i++) {
        const join_trdn_rec *r = &s->trdn[i];
        unsigned char *o = join_object(join_runtime_of(mine, r->portable));
        if (!join_ecos_type(o)) {
            ++join_trdn_missing;
            continue;
        }
        if (join_poke((uintptr_t)(o + 0x928), &r->next, 8)) {
            ++join_trdn_written;
        } else {
            ++join_trdn_equal;
        }
    }
}

/* ---- NPCA: the NPCs' activation ---- */

/* An NPC's active flag is evaluated only when its attention changes; on the rising edge X4 makes its
 * animation state and stamps its idle timing. The session activated the slot pilots at its own load, but the
 * joiner's load evaluates them at too low an attention: they stayed inactive and NPC Move skipped their
 * behaviour block. The capture takes every NPC whose flag or animation state is set. With
 * native_gate_join_npca (a join default) the admission makes a missing animation state with X4's own call,
 * which draws nothing, then writes the flag and the stamps. Counted in the JOIN status row (npca=).
 *
 * A script's person that the script has ended (lifecycle 2) stays in the script's list of people until the
 * script lets go of it, and X4 saves that list: at the joiner's load the person came back alive, and its world
 * had one object too many. The capture names such a person with the flag JOIN_NPCA_DEAD alone; the admission
 * gives it the session's lifecycle and nothing else. */
#define JOIN_NPCA_DEAD 4u
#define JOIN_NPCA_LIFE 0xd3u /* U::Component: 0 alive, 1 dying, 2 dead */
#define JOIN_NPCA_ACTIVE 0x370u
#define JOIN_NPCA_STAMPS 0x5b0u
#define JOIN_NPCA_INDEX 0x1f0u
/* X4's call that makes an NPC's animation state from its character. */
#define JOIN_NPCA_START 0x6bd160u
typedef void (*join_npca_start_fn)(void *npc);
/* in Rust: native_calls.rs */
static void join_npca_start_native(void *npc) {
    ((void (*)(void *))(void *)(X4P(JOIN_NPCA_START)))(npc);
}
/* in Rust: session/join/join_world/state.rs */
static join_npca_start_fn join_npca_start = join_npca_start_native; /* tests replace it */
static int join_npca_on;
static uint64_t join_npca_started, join_npca_written, join_npca_equal, join_npca_missing, join_npca_failed,
        join_npca_index_differs;
/* in Rust: session/join/join_world/objects_reset.rs */
static int join_npca_cmp(const void *a, const void *b) {
    uint64_t x = ((const join_npca_rec *)a)->portable, y = ((const join_npca_rec *)b)->portable;
    return x < y ? -1 : x > y;
}
static unsigned char *join_npca_object(uint64_t runtime) { /* an NPC (the exact class), else NULL */
    unsigned char *o = join_object(runtime);
    uintptr_t vt = 0;
    return o && join_read(o, &vt, 8) && vt == (uintptr_t)X4P(JOIN_NPC_VT) ? o : NULL;
}
static void join_capture_npca(join_tables *t) {
    uint32_t cap = 0;
    for (uint32_t i = 0; i < t->nids; i++) {
        if (!t->ids[i].portable) {
            continue;
        }
        unsigned char *o = join_npca_object(t->ids[i].runtime), *anim = NULL, active = 0, life = 0;
        join_npca_rec r;
        uint64_t index = 0;
        if (o && join_read(o + JOIN_NPCA_LIFE, &life, 1) && life == 2) {
            memset(&r, 0, sizeof(r));
            r.portable = t->ids[i].portable;
            r.flags = JOIN_NPCA_DEAD;
            if (!JOIN_PUSH(t->npca, t->nnpca, cap, r)) {
                return;
            }
            continue;
        }
        if (!o || !join_read(o + JOIN_NPCA_ACTIVE, &active, 1) || !join_read(o + JOIN_NPC_SLOT, &anim, 8) ||
            (!active && !anim)) {
            continue;
        }
        memset(&r, 0, sizeof(r));
        r.portable = t->ids[i].portable;
        r.flags = (active ? 1u : 0u) | (anim ? 2u : 0u);
        if (anim && join_read(anim + JOIN_NPCA_INDEX, &index, 8)) {
            r.index = (uint32_t)index;
        }
        if (!join_read(o + JOIN_NPCA_STAMPS, r.stamps, JOIN_NPCA_BYTES)) {
            continue;
        }
        if (!JOIN_PUSH(t->npca, t->nnpca, cap, r)) {
            return;
        }
    }
    if (t->nnpca > 1) {
        qsort(t->npca, t->nnpca, sizeof(*t->npca), join_npca_cmp);
    }
    {
        uint32_t k = 0;
        for (uint32_t i = 0; i < t->nnpca; i++) {
            if (k && t->npca[k - 1].portable == t->npca[i].portable) {
                continue;
            }
            t->npca[k++] = t->npca[i];
        }
        t->nnpca = k;
    }
}
static void join_admit_npca(const join_tables *s, const join_tables *mine) {
    join_npca_started = join_npca_written = join_npca_equal = join_npca_missing = join_npca_failed =
            join_npca_index_differs = 0;
    if (!join_npca_on) {
        return;
    }
    for (uint32_t i = 0; i < s->nnpca; i++) {
        const join_npca_rec *r = &s->npca[i];
        unsigned char *o = join_npca_object(join_runtime_of(mine, r->portable)), *anim = NULL;
        if (!o) {
            join_npca_missing += !(r->flags & JOIN_NPCA_DEAD); /* a dead one no script holds is not saved */
            continue;
        }
        if (r->flags & JOIN_NPCA_DEAD) {
            const unsigned char dead = 2;
            if (join_poke((uintptr_t)(o + JOIN_NPCA_LIFE), &dead, 1)) {
                ++join_npca_written;
            } else {
                ++join_npca_equal;
            }
            continue;
        }
        (void)join_read(o + JOIN_NPC_SLOT, &anim, 8);
        if ((r->flags & 2u) && !anim) {
            join_npca_start(o);
            ++join_npca_started;
            if (!join_read(o + JOIN_NPC_SLOT, &anim, 8) || !anim) {
                ++join_npca_failed;
                continue;
            }
        }
        const unsigned char active = (r->flags & 1u) ? 1u : 0u;
        int changed = join_poke((uintptr_t)(o + JOIN_NPCA_ACTIVE), &active, 1);
        changed |= join_poke((uintptr_t)(o + JOIN_NPCA_STAMPS), r->stamps, JOIN_NPCA_BYTES);
        if (changed) {
            ++join_npca_written;
        } else {
            ++join_npca_equal;
        }
        uint64_t index = 0;
        if (anim && join_read(anim + JOIN_NPCA_INDEX, &index, 8) && (uint32_t)index != r->index) {
            ++join_npca_index_differs;
        }
    }
}

/* ---- CODE: the object code counter ---- */

/* X4's object codes come from a global counter, wrapped at 2^24, mixed with the game's code seed. A ship's
 * code also seeds the job quota draw, and the load starts the counter at 0: linked jobs drew other quotas on
 * the joiner. The capture takes the counter and the seed; with native_gate_join_code (a join default) the
 * admission writes the session's counter. Counted in the JOIN status row (code=). */
#define JOIN_CODE_COUNTER 0x38f0ae8u
#define JOIN_CODE_SEED 0x3d19860u
/* in Rust: session/join/join_world/state.rs */
static int join_code_on;
static uint32_t join_code_written, join_code_session_counter, join_code_own_counter, join_code_session_seed,
        join_code_own_seed;
/* in Rust: session/join/join_world/objects_reset.rs */
static void join_capture_code(join_tables *t) {
    uint32_t counter = 0, seed = 0;
    uint32_t cap = 0;
    if (!join_read(X4P(JOIN_CODE_COUNTER), &counter, 4) || !join_read(X4P(JOIN_CODE_SEED), &seed, 4)) {
        return;
    }
    join_code_rec r = {counter > 0x1000000u ? 0x1000000u : counter, seed & 0xffffffu};
    (void)JOIN_PUSH(t->code, t->ncode, cap, r);
}
static void join_admit_code(const join_tables *s) {
    join_code_written = 0;
    join_code_own_counter = join_code_own_seed = 0;
    if (!s->ncode) {
        return;
    }
    join_code_session_counter = s->code[0].counter;
    join_code_session_seed = s->code[0].seed;
    (void)join_read(X4P(JOIN_CODE_COUNTER), &join_code_own_counter, 4);
    (void)join_read(X4P(JOIN_CODE_SEED), &join_code_own_seed, 4);
    join_code_own_seed &= 0xffffffu;
    if (join_code_on && join_poke((uintptr_t)(X4P(JOIN_CODE_COUNTER)), &s->code[0].counter, 4)) {
        join_code_written = 1;
        uicode_canon_set();
    }
}
/* The in-window resume (players/slots/pilot_join.h) rebuilds the slots' players before T on the joiner,
 * drawing codes the session drew before T. With CODE on, the counter is held over the resume: begin reads it,
 * end puts it back. Counted in the JOIN status row (code_resume=: the codes the resume drew). */
static uint32_t join_code_resume_draws, join_code_resume_held;
static int join_code_resume_open;
/* in Rust: session/join/join_world/objects_reset.rs */
static void join_code_hold(int begin) {
    uint32_t c = 0;
    if (!join_code_on || !join_read(X4P(JOIN_CODE_COUNTER), &c, 4)) {
        return;
    }
    if (begin) {
        join_code_resume_held = c;
        join_code_resume_open = 1;
        return;
    }
    if (!join_code_resume_open) {
        return;
    }
    join_code_resume_open = 0;
    join_code_resume_draws = (c - join_code_resume_held) & 0xffffffu;
    if (c != join_code_resume_held) {
        (void)join_poke((uintptr_t)(X4P(JOIN_CODE_COUNTER)), &join_code_resume_held, 4);
    }
    uicode_canon_set();
}

/* ---- ENGR: the engines' boost and travel ramps ---- */

/* in Rust: session/join/join_world/state.rs */
/* An engine's boost factor ramps toward its target over now minus a stamp, and the load restamps it with its
 * own time, so braking distances parted. The travel drive's factor ramps the same way over a stamp of its
 * own. A stamp belongs to the unintegrated value, so both stamps and factors are carried. The capture takes
 * them from every U::Engine; with native_gate_join_engr (a join default) the admission writes the session's
 * where they differ. Counted in the JOIN status row (engr=). */
static int join_engr_on;
static uint64_t join_engr_written, join_engr_equal, join_engr_missing;
#define JOIN_ENGR_VTABLE 0x2ad58f8u /* U::Engine */
/* in Rust: session/join/join_world/objects_reset.rs */
static int join_engr_type(unsigned char *o) {
    uintptr_t vt = 0;
    return o && join_read(o, &vt, 8) && vt == (uintptr_t)X4P(JOIN_ENGR_VTABLE);
}
static int join_engr_cmp(const void *a, const void *b) {
    uint64_t x = ((const join_engr_rec *)a)->portable, y = ((const join_engr_rec *)b)->portable;
    return x < y ? -1 : x > y;
}
static void join_capture_engr(join_tables *t) {
    uint32_t cap = 0;
    for (uint32_t i = 0; i < t->nids; i++) {
        if (!t->ids[i].portable) {
            continue;
        }
        unsigned char *o = join_object(t->ids[i].runtime);
        join_engr_rec r;
        if (!join_engr_type(o)) {
            continue;
        }
        memset(&r, 0, sizeof(r));
        r.portable = t->ids[i].portable;
        if (!join_read(o + 0x2f0, &r.ramp_time, 8) || !join_read(o + 0x2f8, &r.ramp_word, 8) ||
            !join_read(o + 0x338, &r.travel_time, 8) || !join_read(o + 0x330, &r.travel_factor, 4)) {
            continue;
        }
        if (!JOIN_PUSH(t->engr, t->nengr, cap, r)) {
            return;
        }
    }
    if (t->nengr > 1) {
        qsort(t->engr, t->nengr, sizeof(*t->engr), join_engr_cmp);
    }
    {
        uint32_t k = 0;
        for (uint32_t i = 0; i < t->nengr; i++) {
            if (k && t->engr[k - 1].portable == t->engr[i].portable) {
                continue;
            }
            t->engr[k++] = t->engr[i];
        }
        t->nengr = k;
    }
}
static void join_admit_engr(const join_tables *s, const join_tables *mine) {
    join_engr_written = join_engr_equal = join_engr_missing = 0;
    if (!join_engr_on) {
        return;
    }
    for (uint32_t i = 0; i < s->nengr; i++) {
        const join_engr_rec *r = &s->engr[i];
        unsigned char *o = join_object(join_runtime_of(mine, r->portable));
        if (!join_engr_type(o)) {
            ++join_engr_missing;
            continue;
        }
        int changed = join_poke((uintptr_t)(o + 0x2f0), &r->ramp_time, 8);
        changed |= join_poke((uintptr_t)(o + 0x2f8), &r->ramp_word, 8);
        changed |= join_poke((uintptr_t)(o + 0x338), &r->travel_time, 8);
        changed |= join_poke((uintptr_t)(o + 0x330), &r->travel_factor, 4);
        if (changed) {
            ++join_engr_written;
        } else {
            ++join_engr_equal;
        }
    }
}

/* ---- TURT: the weapons' next weapon-mode update ---- */

/* A ship's update sets a weapon's next weapon-mode update to now + 1 + a draw once it is due. The save keeps
 * no such time, so a joiner's weapons fell due on other ticks (determinism/random/turret_boot.h holds the
 * boot's). The capture takes it from every turret; the admission writes the session's where it differs.
 * Only the two turret classes have it (0x370 bytes): a U::Weapon, a missile launcher and a bomb launcher end
 * at 0x360, and what lies there is the unwritten rest of their block, another value on each PC.
 * Counted in the JOIN status row (turt=). */
#define JOIN_TURT_NEXT 0x360u
/* U::Turret or U::MissileTurret: the second and the third of the weapon classes. */
static int join_turt_is(unsigned char *o) {
    return o && join_shoot_rva(o, join_shoot_weapon_vt + 1, 2u);
}
/* in Rust: session/join/join_world/state.rs */
static uint64_t join_turt_written, join_turt_equal, join_turt_missing;
/* in Rust: session/join/join_world/objects_reset.rs */
static int join_turt_cmp(const void *a, const void *b) {
    uint64_t x = ((const join_turt_rec *)a)->portable, y = ((const join_turt_rec *)b)->portable;
    return x < y ? -1 : x > y;
}
static void join_capture_turt(join_tables *t) {
    uint32_t cap = 0;
    for (uint32_t i = 0; i < t->nids; i++) {
        if (!t->ids[i].portable) {
            continue;
        }
        unsigned char *o = join_object(t->ids[i].runtime);
        join_turt_rec r;
        if (!join_turt_is(o)) {
            continue;
        }
        memset(&r, 0, sizeof(r));
        r.portable = t->ids[i].portable;
        if (!join_read(o + JOIN_TURT_NEXT, &r.next, 8)) {
            continue;
        }
        if (!JOIN_PUSH(t->turt, t->nturt, cap, r)) {
            return;
        }
    }
    if (t->nturt > 1) {
        qsort(t->turt, t->nturt, sizeof(*t->turt), join_turt_cmp);
    }
    {
        uint32_t k = 0;
        for (uint32_t i = 0; i < t->nturt; i++) {
            if (k && t->turt[k - 1].portable == t->turt[i].portable) {
                continue;
            }
            t->turt[k++] = t->turt[i];
        }
        t->nturt = k;
    }
}
static void join_admit_turt(const join_tables *s, const join_tables *mine) {
    join_turt_written = join_turt_equal = join_turt_missing = 0;
    for (uint32_t i = 0; i < s->nturt; i++) {
        const join_turt_rec *r = &s->turt[i];
        unsigned char *o = join_object(join_runtime_of(mine, r->portable));
        if (!join_turt_is(o)) {
            ++join_turt_missing;
            continue;
        }
        if (join_poke((uintptr_t)(o + JOIN_TURT_NEXT), &r->next, 8)) {
            ++join_turt_written;
        } else {
            ++join_turt_equal;
        }
    }
}

/* ---- BAYF: the docking bays' undock flag ---- */

/* A docking bay's flag is set where an undock is granted, and the undock queue asks for it before it serves a
 * ship. The save has no such field and a load leaves every bay at 1, so the joiner's undock queue parted. The
 * capture lists every docking bay whose flag is not 1; the admission writes the session's flag there. Counted
 * in the JOIN status row (bayf=). */
#define JOIN_BAYF_FLAG 0x36cu
/* in Rust: session/join/join_world/state.rs */
static uint64_t join_bayf_written, join_bayf_equal, join_bayf_missing;
/* in Rust: session/join/join_world/objects_reset.rs */
static void join_capture_bayf(join_tables *t) {
    uint32_t cap = 0;
    for (uint32_t i = 0; i < t->nids; i++) {
        if (!t->ids[i].portable) {
            continue;
        }
        unsigned char *o = join_object(t->ids[i].runtime);
        uintptr_t vt = 0;
        unsigned char flag = 1;
        if (!o || !join_read(o, &vt, 8) || vt != (uintptr_t)X4P(JOIN_BAYS_VT) ||
            !join_read(o + JOIN_BAYF_FLAG, &flag, 1) || flag == 1u) {
            continue;
        }
        join_bayf_rec r = {t->ids[i].portable, flag, 0};
        if (!JOIN_PUSH(t->bayf, t->nbayf, cap, r)) {
            return;
        }
    }
    if (t->nbayf > 1) {
        qsort(t->bayf, t->nbayf, sizeof(*t->bayf), join_turt_cmp); /* the portable ID leads both records */
    }
    {
        uint32_t k = 0;
        for (uint32_t i = 0; i < t->nbayf; i++) {
            if (k && t->bayf[k - 1].portable == t->bayf[i].portable) {
                continue;
            }
            t->bayf[k++] = t->bayf[i];
        }
        t->nbayf = k;
    }
}
static void join_admit_bayf(const join_tables *s, const join_tables *mine) {
    join_bayf_written = join_bayf_equal = join_bayf_missing = 0;
    for (uint32_t i = 0; i < s->nbayf; i++) {
        const join_bayf_rec *r = &s->bayf[i];
        unsigned char *o = join_object(join_runtime_of(mine, r->portable));
        uintptr_t vt = 0;
        if (!o || !join_read(o, &vt, 8) || vt != (uintptr_t)X4P(JOIN_BAYS_VT)) {
            ++join_bayf_missing;
            continue;
        }
        const unsigned char flag = (unsigned char)r->flag;
        if (join_poke((uintptr_t)(o + JOIN_BAYF_FLAG), &flag, 1)) {
            ++join_bayf_written;
        } else {
            ++join_bayf_equal;
        }
    }
}
#endif
