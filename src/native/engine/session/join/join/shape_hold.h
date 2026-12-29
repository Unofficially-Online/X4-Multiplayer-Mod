/* Join part: shape refresh and hold around T. Included by session/join/join.h only. */

#define JOIN_SHAPE_UPDATE 0xbff80u /* both builds: the Rust's fact is checked against it */

/* X4's three scenes (A, B, Navigation), then ours for more sectors with players (view_scenes.h). */
#define JOIN_SCENES (3u + VSC_EXTRA)
static const uint32_t join_shape_scenes[3] = {0x38f0748u, 0x38f0740u, 0x38f0738u};
#ifndef X4MP_RUST_JOIN
static unsigned char *join_shape_scene_test[3]; /* tests */
#endif
/* One of the scenes, NULL when there is none. */
static unsigned char *join_shape_scene(unsigned s) {
    unsigned char *scene = s < 3u ? join_shape_scene_test[s] : vsc_extra[s - 3u];
    return scene || s >= 3u || join_read(X4P(join_shape_scenes[s]), &scene, 8) ? scene : NULL;
}

#ifndef X4MP_RUST_JOIN /* the part's C; Rust: src/native/rust/engine */
/* ---- Shape refresh: the fixture holders forgotten after T+1 ---- */

/* native_gate_join_shape_refresh: a body's compound holds its parts' poses as of its last shape refresh, due
 * per shape holder (determinism/physics/shape.h). The session's due times run on from long before T, the
 * joiner's start at its load. Every client forgets its fixture holders at the boundary after T+1, so at step
 * T+2 every holder refreshes from the same poses with the keyed draw. The session learns T from the SAVE_AT
 * record, the joiner from its package. The region camera's aligned objects are forgotten at the same boundary
 * (join_shape_reset). */
static uint64_t join_shape_at;
static int join_shape_joiner;
static uint32_t join_shape_resets;

/* ---- Shape hold: every compound from the poses of T through T+1 ---- */

/* native_gate_join_shape_hold: bullets are cast in the Move passes before the scene step refreshes any
 * compound, so the casts of T+1 see each body as the scene step of T left it. With the hold:
 *   session, after T-1   holders and aligned objects forgotten: the scene step of T refreshes every body
 *                        from the poses of T (join_shape_forget)
 *   session, after T     every body of the scenes refreshed as on the joiner, below; then every holder's due goes 1.5
 *                        ticks past T: nothing refreshes at T+1
 *   joiner, admission    every body of the scenes refreshed, with the thread's game time at T's
 *   both, after T+1      the reset below: every body refreshes in the scene step of T+2
 * X4's own refresh passes over a part whose hull is one with its ship's (0xc2e27 to 0xc2e74: many turrets) and over a
 * part that does not move: they keep the place they had when the body was made. A forced one passes over none. So with
 * the joiner's forced and the session's not, a turret stood in the joiner's shape as it aimed at T and in the session's
 * as it was built, for the rest of the game: both force.
 * A session client that learns T after the boundary of T-1 does what follows T alone.
 * Crash note JOIN_SHAPE_HOLD; status shape_hold=on:calls:forced:held. */
static int join_shape_hold_on;
static uint64_t join_shape_hold_calls, join_shape_hold_forced, join_shape_hold_held;
static void join_shape_update_native(unsigned char *record, unsigned char force) {
    ((void (*)(void *, unsigned char))(void *)(X4P(JOIN_SHAPE_UPDATE)))(record, force);
}
static void (*join_shape_update)(unsigned char *,
                                 unsigned char) = join_shape_update_native; /* tests replace them */
static unsigned char *(*join_shape_tls)(void) = join_tls_block;
static unsigned join_shape_forget(void) {
    unsigned held = 0;
    for (unsigned a = 0; a < ACTOR_CAPACITY; a++) {
        for (unsigned w = 0; w < SHAPE_RECORDS; w++) {
            if (shape_initialized[a][w].holder) {
                ++held;
            }
        }
    }
    memset(shape_initialized, 0, sizeof(shape_initialized));
    memset((void *)rc_shape_keys, 0, sizeof(rc_shape_keys)); /* every other body as well (join_shape_reset) */
    return held;
}
static void join_shape_hold(uint64_t completed, double now, int force) {
    const double due = now + 1.5 * gate_tick_dt();
    uint64_t bodies = 0, forced = 0, held = 0, plain = 0, seen = 0;
    unsigned char *tls = force ? join_shape_tls() : NULL;
    double saved = 0;
    if (tls) {
        memcpy(&saved, tls + 0x300, 8);
        memcpy(tls + 0x300, &now, 8);
    }
    for (unsigned s = 0; s < JOIN_SCENES; s++) {
        unsigned char *scene = join_shape_scene(s), *system = NULL, *frame = NULL, **list = NULL;
        uint64_t slots = 0;
        if (!scene || !join_read(scene + 0x20, &system, 8) || !system ||
            !join_read(system + 0x10, &slots, 8) || slots > 0x800000u ||
            !join_read(system + 0x20, &list, 8) || !list) {
            continue;
        }
        (void)join_read(scene + 0x40, &frame, 8);
        for (uint64_t i = 0; i < slots; i++) {
            unsigned char *body = NULL, *record = NULL, *owner = NULL, *holder = NULL;
            if (!join_read(list + i, &body, 8) || !body || ((uintptr_t)body & 1u)) {
                continue;
            }
            ++bodies;
            if (!join_read(body + 0x50, &record, 8) || !record || !join_read(record, &owner, 8) || !owner ||
                !join_read(record + 0x20, &holder, 8) || !holder) {
                ++plain;
                continue;
            }
            if (force &&
                frame) { /* as the scene step's loop: a scene with its frame, a record with its owner */
                uint64_t runtime = 0;
                unsigned klass = 0;
                join_shape_update(record, 1);
                ++forced;
                if (join_read(owner + 8, &runtime, 8) && runtime) {
                    const uint64_t key = world_identity_key(runtime, &klass);
                    if (key && rc_shape_key_first(key) > 0) {
                        ++seen;
                    }
                }
                if (!join_read(record + 0x20, &holder, 8) || !holder) {
                    continue;
                }
            }
            memcpy(holder + 0x28, &due, 8);
            ++held;
        }
    }
    uint64_t was = 0;
    if (tls) {
        memcpy(&was, &saved, 8);
        memcpy(tls + 0x300, &saved, 8);
    }
    ++join_shape_hold_calls;
    join_shape_hold_forced += forced;
    join_shape_hold_held += held;
    uint64_t bits;
    memcpy(&bits, &now, 8);
    char row[280];
    const int n = snprintf(
            row, sizeof(row),
            "[X4LAN] NATIVE_GATE JOIN_SHAPE_HOLD tick=%llu joiner=%d force=%d bodies=%llu forced=%llu "
            "held=%llu plain=%llu seen=%llu now=%016llx tls=%016llx\r\n",
            (unsigned long long)completed, join_shape_joiner, force, (unsigned long long)bodies,
            (unsigned long long)forced, (unsigned long long)held, (unsigned long long)plain,
            (unsigned long long)seen, (unsigned long long)bits, (unsigned long long)was);
    if (n > 0) {
        crash_note_write(row, n < (int)sizeof(row) ? n : (int)sizeof(row) - 1);
    }
}
/* The joiner's admission (session/join/join_world.h), before BODY writes the session's motion properties. */
static void join_shape_hold_admit(const join_tables *s) {
    if (!join_shape_hold_on) {
        return;
    }
    double now;
    memcpy(&now, &s->gate.game, 8);
    join_shape_hold(s->gate.tick, now, 1);
}
static void join_shape_reset(uint64_t completed) {
    const unsigned held = join_shape_forget();
    ++join_shape_resets;
    /* Every other body as well: the region camera's shape refresh lets an object's first refresh after its
     * client's start come at once, so with the seen objects forgotten on every client at the same boundary,
     * every body's next refresh is a first one again and all refresh at step T+2. */
    /* Every zone's mass traffic is made anew in the next step (determinism/attention/traffic_rows.h): its
     * members are in no save. */
    InterlockedExchange64(&tp_rebuild_tick, (LONG64)completed + 1);
    char row[160];
    const int n =
            snprintf(row, sizeof(row),
                     "[X4LAN] NATIVE_GATE JOIN_SHAPE_RESET tick=%llu forgotten=%u resets=%u joiner=%d\r\n",
                     (unsigned long long)completed, held, join_shape_resets, join_shape_joiner);
    if (n > 0) {
        crash_note_write(row, n < (int)sizeof(row) ? n : (int)sizeof(row) - 1);
    }
}
#endif /* X4MP_RUST_JOIN */
