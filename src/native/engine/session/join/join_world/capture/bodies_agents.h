#ifndef X4MP_RUST_JOIN_WORLD
/* Join world part: BODY's include, BUPD and LDC, and the admissions of PBNK, AGCB, ARES, AGTT and LDC.
 * Included by session/join/join_world.h only. */

/* ---- BODY: the destructible objects' physics bodies (a module of its own) ---- */
#endif

#include "session/join/join_body.h"
#include "session/join/join_body/place.h"

#ifndef X4MP_RUST_JOIN_WORLD
/* ---- BUPD: the build objects' last build update ---- */

/* A builder's free-processor test brings the processor's build object to the frame's time and advances its
 * builds over the interval since its last update. The save keeps no such time and a load sets it to the load
 * time on every object, so the first update after T advanced over another interval and a faction's builder
 * found other free capacity. The saver writes each object's last update; the joiner's admission sets it.
 * Counted in the JOIN status row (bupd=, bupd_cap=). */
#define JOIN_BUPD_CLASS 0x6fu
#define JOIN_BUPD_FIELD 0xa58u
/* in Rust: session/join/join_world/state.rs */
static uint64_t join_bupd_written, join_bupd_equal, join_bupd_missing, join_bupd_shape;
static int join_bupd_cmp(const void *a, const void *b) {
    const uint64_t x = ((const join_bupd_rec *)a)->portable, y = ((const join_bupd_rec *)b)->portable;
    return x < y ? -1 : x > y;
}
static int join_bupd_class(uintptr_t vtable) {
    uint32_t words[8];
#ifdef JW_PLANT_BUPDCLASS
    return !(world_class_words(vtable, words) && world_class_has(words, JOIN_BUPD_CLASS));
#else
    return world_class_words(vtable, words) && world_class_has(words, JOIN_BUPD_CLASS);
#endif
}

/* ---- LDC: the movement controllers that fly by a formula (drifting, towed, steady, accelerating) ---- */

/* A drifting object's controller computes its pose and velocities in closed form from the time asked, and the
 * scene sets the body from them every step. The save rounds them,
 * so a joiner's wreck drifted on another path. The saver writes each controller's fields; the joiner's
 * admission writes them into its loaded controller, before BODY. Pinned by GetVelocity's bytes: on a mismatch
 * nothing is written. Counted in the JOIN status row (ldc=, ldc_cap=).
 * A towed ship's controller (TowingMovementController) is one of these with a tug: the same fields at the same
 * places. While its tug is at attention 7 X4 flies the load on from them (pose, clock, velocity, spin); with an
 * older clock the joiner's load would begin anew behind the tug (determinism/flight/solver_init/tow_state.h).
 * A ship nobody steers can also fly on at a steady speed (LinearVelocityController) or with a steady acceleration
 * (LinearAccelerationController): start pose, start time, velocity and spin, the second also an acceleration. The save
 * leaves out each part of a velocity below 0.0001 and rounds the rest, so such a ship flew apart at the joiner until it
 * was steered again. Their fields end where X4's virtual base begins: nothing behind them is read or written. Pinned by
 * their pose getters (join/pins.h). The record names the kind; another kind at the joiner is left alone. */
#define JOIN_LDC_VTABLE 0x2c3f5f0u
#define JOIN_TOW_VTABLE 0x2b96cc8u
#define JOIN_ACCEL_VTABLE 0x2c3eb28u
#define JOIN_LDC_LAYOUT 0xe288e0u
#define JOIN_LDC_LAYOUT_SIZE 0x11eu
/* the C twin's only */
#define JOIN_LDC_LAYOUT_SHA "7c12a422d468ce634fde3a13a78827794a39608d4cea6b0b7daf48174f4af4e5"
/* in Rust: x4 facts (port_tail_join.facts), read by c_api.rs drift_fields */
static const struct {
    unsigned at, len;
} join_ldc_fields[5] = {{0x20u, 0x40u}, {0x60u, 8u}, {0x80u, 0x20u}, {0xa0u, 8u}, {0xa8u, 1u}},
  /* steady: the first seven; accelerating: all nine. Three floats of each vector: the fourth is never set */
        join_ldc_lanes[9] = {{0x20u, 12u}, {0x30u, 12u}, {0x40u, 12u}, {0x50u, 12u}, {0x60u, 8u},
                             {0x80u, 12u}, {0x90u, 12u}, {0xa0u, 12u}, {0xb0u, 12u}};
/* in Rust: session/join/join_world/state.rs */
static uint64_t join_ldc_written, join_ldc_equal, join_ldc_missing, join_ldc_shape;
static unsigned char *join_ldc_controller(unsigned char *object, unsigned char *kind) {
    unsigned char *c = NULL;
    uintptr_t vt = 0;
    if (!object || !join_read(object + JOIN_CONTROLLER, &c, 8) || !c || !join_read(c, &vt, 8)) {
        return NULL;
    }
    if (vt == (uintptr_t)X4P(JOIN_LDC_VTABLE) || vt == (uintptr_t)X4P(JOIN_TOW_VTABLE)) {
        *kind = JOIN_LDC_SLOWING;
    } else if (vt == (uintptr_t)X4P(JOIN_BULLET_LINEAR)) {
        *kind = JOIN_LDC_STEADY;
    } else if (vt == (uintptr_t)X4P(JOIN_ACCEL_VTABLE)) {
        *kind = JOIN_LDC_ACCEL;
    } else {
        return NULL;
    }
    return c;
}
/* The kind's k-th field, 0 behind its last. */
static unsigned join_ldc_field(unsigned char kind, unsigned k, unsigned *at) {
    const unsigned n = kind == JOIN_LDC_SLOWING ? 5u : kind == JOIN_LDC_STEADY ? 7u : 9u;
    if (k >= n) {
        return 0;
    }
    *at = kind == JOIN_LDC_SLOWING ? join_ldc_fields[k].at : join_ldc_lanes[k].at;
    return kind == JOIN_LDC_SLOWING ? join_ldc_fields[k].len : join_ldc_lanes[k].len;
}
/* The kind's fields from the front of the state; the rest stays as it is (zero). */
static int join_ldc_read(const unsigned char *c, unsigned char kind, unsigned char out[JOIN_LDC_STATE]) {
    unsigned o = 0, at = 0, len;
    for (unsigned k = 0; (len = join_ldc_field(kind, k, &at)) != 0; k++) {
        if (!join_read(c + at, out + o, len)) {
            return 0;
        }
        o += len;
    }
    return 1;
}
static int join_ldc_cmp(const void *a, const void *b) {
    const uint64_t x = ((const join_ldc_rec *)a)->portable, y = ((const join_ldc_rec *)b)->portable;
    return x < y ? -1 : x > y;
}
static void join_capture_ldc(join_tables *t) {
    uint32_t cap = 0, pickups = 0, turns = 0, fuses = 0, clips = 0;
    for (uint32_t i = 0; i < t->nids; i++) {
        join_ldc_rec r;
        memset(&r, 0, sizeof(r));
        unsigned char *const object = t->ids[i].portable ? join_object(t->ids[i].runtime) : NULL;
        unsigned char *c = join_ldc_controller(object, &r.kind);
        join_pickup_capture(t, &pickups, t->ids[i].portable, object);
        join_turn_capture(t, &turns, t->ids[i].portable, object);
        join_fuse_capture(t, &fuses, t->ids[i].portable, object);
        join_clip_capture(t, &clips, t->ids[i].portable, object);
        if (!c || !join_ldc_read(c, r.kind, r.state)) {
            continue;
        }
#ifdef JW_PLANT_LDCFIELD
        r.portable = t->ids[i].portable;
        r.state[0] ^= 1u;
#else
        r.portable = t->ids[i].portable;
#endif
        if (!JOIN_PUSH(t->ldc, t->nldc, cap, r)) {
            return;
        }
    }
    if (t->nldc > 1) {
        qsort(t->ldc, t->nldc, sizeof(*t->ldc), join_ldc_cmp);
    }
    join_rows_capture(t);
}

/* ---- The admissions of PBNK, AGCB, ARES, AGTT and LDC ---- */

/* the C twin's only */
static void join_capture_nmesh(join_tables *t); /* NMESH (session/join/join.h, at join_admit_rid) */
static void join_capture_hwcf(join_tables *t); /* HWCF (below, after join_runtime_of) */
static uint64_t join_nav_runtime(const join_tables *mine, uint64_t portable, int *ok); /* NAV's (below) */
/* PBNK: the pilot slot ships' pathing banks by role, written through the joiner's selectors. */
static void join_admit_pbnk(const join_tables *s, const join_tables *mine) {
    unsigned read = 0, write = 0;
    if (!s->npbnk) {
        return;
    }
    if (!join_param_selectors(&read, &write)) {
        join_pbnk_missing += s->npbnk;
        return;
    }
    for (uint32_t i = 0; i < s->npbnk; i++) {
        const join_pbnk_rec *r = &s->pbnk[i];
        unsigned char *object = join_object(join_runtime_of(mine, r->portable)),
                      *agent = object ? join_nav_agent(object) : NULL;
        if (!agent) {
            ++join_pbnk_missing;
            continue;
        }
        int changed = 0;
        for (unsigned role = 0; role < 2; role++) {
#ifdef JW_PLANT_PBNKROLE
            const unsigned bp = role ? read : write;
#else
            const unsigned bp = role ? write : read;
#endif
            const join_nav_bank *b = &r->bank[role];
            const uintptr_t bank = (uintptr_t)agent + 0xad0u + (uintptr_t)bp * WORLD_NAV_BANK_BYTES,
                            pend = (uintptr_t)agent + 0xed0u + 16u * bp;
            for (unsigned v = 0; v < 6; v++) {
                changed |= join_poke(bank + 16u * v, b->xyz + 3 * v, 12);
            }
            for (unsigned k = 0; k < 2; k++) {
                int ok = !(r->flags >> (3 * role + k) & 1u);
                uint64_t want = ok ? join_nav_runtime(mine, b->ref[k], &ok) : 0;
                if (!ok) {
                    ++join_pbnk_unmapped;
                    continue;
                }
                changed |= join_poke(bank + 0xb0 + 8u * k, &want, 8);
            }
            changed |= join_poke(bank + 0xcc, &b->mode, 4);
            changed |= join_poke(bank + 0x150, &b->eta, 8);
            changed |= join_poke(bank + 0x159, &b->arrived, 1);
            changed |= join_poke(bank + 0x15a, &b->notified, 1);
            changed |= join_poke(bank + 0x15b, &b->layer, 1);
            {
                int ok = !(r->flags >> (3 * role + 2) & 1u);
                uint64_t want = ok && b->pending_state == WORLD_NAV_SAVED
                                        ? join_nav_runtime(mine, b->pending_ref, &ok)
                                        : 0;
                if (!ok) {
                    ++join_pbnk_unmapped;
                } else {
                    changed |= join_poke(pend, &want, 8);
#ifdef JW_PLANT_PBNKPEND
                    (void)b->pending_count;
#else
                    changed |= join_poke(pend + 8, &b->pending_count, 8);
#endif
                }
            }
            for (unsigned v = 0; v < JOIN_NAVT_VECTORS; v++) {
                changed |= join_poke(bank + JOIN_NAVT_FROM + 16u * v, r->tail[role] + 3 * v, 12);
            }
        }
        if (changed) {
            ++join_pbnk_written;
        } else {
            ++join_pbnk_equal;
        }
    }
}
/* AGCB: the pilot slot ships' Agent command blocks; a navigation ship's only with
 * native_gate_join_agcb_nav. */
static void join_admit_agcb(const join_tables *s, const join_tables *mine) {
    /* native_gate_join_probe_roles: the probe banks by role, relative to the joiner's selectors */
    const int roles = !!(s->flags & JOIN_FLAG_PROBE_ROLES);
    unsigned read = 0, write = 0;
    if (!s->nagcb) {
        return;
    }
    if (roles && !join_param_selectors(&read, &write)) {
        join_agcb_missing += s->nagcb;
        return;
    }
    for (uint32_t i = 0; i < s->nagcb; i++) {
        unsigned char *object = join_object(join_runtime_of(mine, s->agcb[i].portable)),
                      *agent = object ? join_nav_agent(object) : NULL;
        if (!agent) {
            ++join_agcb_missing;
            continue;
        }
        unsigned char *controller = NULL;
        uintptr_t cvt = 0;
        const int nav = join_read(object + JOIN_CONTROLLER, &controller, 8) && controller &&
                        join_read(controller, &cvt, 8) &&
                        pslot_canonical_vtable(cvt) == (uintptr_t)X4P(JOIN_NAV_VTABLE);
        if (nav && !join_agcb_nav_on) {
#ifdef JW_PLANT_AGCBNAV
            ++join_agcb_missing;
            continue;
#else
            continue; /* a nav ship's block: only with native_gate_join_agcb_nav */
#endif
        }
        const unsigned char *src = s->agcb[i].block;
        unsigned char local[JOIN_PROBE_BYTES];
        if (roles) {
            memcpy(local, src, sizeof(local));
            join_probe_order(local, read);
            join_probe_targets(local, mine);
            src = local;
        }
        if (join_poke((uintptr_t)(agent + JOIN_AGCB_AT), src, roles ? sizeof(local) : JOIN_AGCB_BYTES)) {
            ++join_agcb_written;
        } else {
            ++join_agcb_equal;
        }
    }
}
/* One record into an Agent through the joiner's read selector: 1 written, 0 equal, -1 an ID it cannot map
 * (left). */
static int join_ares_write(unsigned char *agent, const join_ares_rec *r, const join_tables *mine,
                           uint32_t sel) {
    unsigned char want[2][JOIN_ARES_BANK];
    memcpy(want, r->bank, sizeof(want));
    for (unsigned role = 0; role < 2; role++) {
        uint64_t runtime = 0;
        if (r->flags >> role & 1u) {
            return -1;
        }
        if (r->ref[role] && !(runtime = join_runtime_of(mine, r->ref[role]))) {
            return -1;
        }
#ifdef JW_PLANT_ARESREF
        memset(want[role], 0, 8);
#else
        memcpy(want[role], &runtime, 8);
#endif
    }
    int changed = 0;
    for (unsigned role = 0; role < 2; role++) {
        changed |= join_poke((uintptr_t)(agent + JOIN_ARES_AT + JOIN_ARES_BANK * (role ? 1u - sel : sel)),
                             want[role], JOIN_ARES_BANK);
    }
    return changed;
}
/* ARES: the Agents' result banks, with native_gate_join_ares (a join default). */
static void join_admit_ares(const join_tables *s, const join_tables *mine) {
    join_ares_written = join_ares_equal = join_ares_missing = join_ares_unmapped = 0;
    if (!join_ares_on) {
        return;
    }
    const uint32_t sel = join_read_selector();
    if (sel > 1u) {
        join_ares_missing = s->nares;
        return;
    }
    for (uint32_t i = 0; i < s->nares; i++) {
        const join_ares_rec *r = &s->ares[i];
        unsigned char *object = join_object(join_runtime_of(mine, r->portable)),
                      *agent = object ? join_nav_agent(object) : NULL;
        if (!agent) {
            ++join_ares_missing;
            continue;
        }
        const int w = join_ares_write(agent, r, mine, sel);
        if (w < 0) {
            ++join_ares_unmapped;
        } else if (w) {
            ++join_ares_written;
        } else {
            ++join_ares_equal;
        }
    }
}
/* AGTT: the Agents' times the loader resets, and how a script told each to fly. */
static void join_admit_agtt(const join_tables *s, const join_tables *mine) {
    for (uint32_t i = 0; i < s->nagtt; i++) {
        unsigned char *object = join_object(join_runtime_of(mine, s->agtt[i].portable)),
                      *agent = object ? join_nav_agent(object) : NULL;
        if (!agent) {
            ++join_agtt_missing;
            continue;
        }
        int changed = 0;
        for (unsigned k = 0; k < JOIN_AGTT_FIELDS; k++) {
            if (join_agtt_at[k]) {
#ifdef JW_PLANT_AGTTFIELD
                changed |= 0;
#else
                changed |= join_poke((uintptr_t)(agent + join_agtt_at[k]), &s->agtt[i].v[k], 8);
#endif
            }
        }
        changed |= join_poke((uintptr_t)(agent + JOIN_AGTT_FLY_AT), &s->agtt[i].fly, 4);
        for (unsigned k = 0; k < JOIN_AGTT_WAY; k++) {
            changed |= join_poke((uintptr_t)(agent + join_agtt_flag_at[k]), &s->agtt[i].flag[k], 1);
        }
        if (changed) {
            ++join_agtt_written;
        } else {
            ++join_agtt_equal;
        }
    }
}
/* the C twin's only */
static void join_capture_noct(join_tables *t); /* NOCT (session/join/join.h, at join_admit_rid) */
static void join_admit_noct(const join_tables *s, const join_tables *mine);
/* LDC: the session's fields into the joiner's loaded controllers, while GetVelocity's bytes are the pinned
 * ones. */
static void join_admit_ldc(const join_tables *s, const join_tables *mine) {
    if (!s->nldc) {
        return;
    }
    if (!hash_ok(X4P(JOIN_LDC_LAYOUT), JOIN_LDC_LAYOUT_SIZE, JOIN_LDC_LAYOUT_SHA)) {
#ifdef JW_PLANT_LDCPIN
        join_ldc_shape += s->nldc + 1u;
#else
        join_ldc_shape += s->nldc;
#endif
        return;
    }
    for (uint32_t i = 0; i < s->nldc; i++) {
        unsigned char kind = 0;
        unsigned char *c = join_ldc_controller(join_object(join_runtime_of(mine, s->ldc[i].portable)), &kind);
        if (!c || kind != s->ldc[i].kind) {
            ++join_ldc_missing;
            continue;
        }
        int changed = 0;
        unsigned o = 0, at = 0, len;
        for (unsigned k = 0; (len = join_ldc_field(kind, k, &at)) != 0; k++) {
            changed |= join_poke((uintptr_t)(c + at), s->ldc[i].state + o, len);
            o += len;
        }
        if (changed) {
            ++join_ldc_written;
        } else {
            ++join_ldc_equal;
        }
    }
}
#endif
