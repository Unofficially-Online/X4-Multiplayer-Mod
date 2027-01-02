/* Region camera, part: shape refresh (shape_refresh) and sounds on their own RNG word (sound_rng). */
#ifndef X4MP_RUST_REGION_CAMERA /* this part's C; Rust: src/native/rust/engine */

/* Shape refresh: the view points rc_frame latched for the next frame's physics steps (-1: none yet). */
static void *volatile rc_shape_points[VIEW_MAX], *volatile rc_shape_sectors[VIEW_MAX],
                                                         *volatile rc_shape_clusters[VIEW_MAX];
static volatile LONG rc_shape_count = -1;
static volatile LONG64
        rc_shape_keys[RC_SHAPE_KEYS]; /* object keys whose due time was aligned (insert-only) */
static volatile LONG64 rc_shape_aligned, rc_shape_unmapped, rc_shape_near, rc_shape_far, rc_shape_native,
        rc_shape_unkeyed;
typedef char (*rc_shape_update_fn)(void *, void *, unsigned char);
typedef float (*rc_shape_interval_fn)(void *, void *);
typedef unsigned char *(*rc_shape_macro_fn)(void *);
typedef float (*rc_shape_rand_fn)(void *, float);
typedef float *(*rc_shape_bounds_fn)(void *, float *);
static rc_shape_update_fn rc_shape_update_native; /* tests only: replaces 0xc2c00 */
static rc_shape_interval_fn rc_shape_interval_native; /* tests only: replaces 0xc2810 */
static rc_shape_macro_fn rc_shape_macro_native; /* tests only: replaces 0x7ad890 */
static rc_shape_rand_fn rc_shape_rand_native; /* tests only: replaces Random::FloatState 0x14ddc90 */
/* A body record pointer of an object's +0x260/+0x268 pair: aligned and in the user address range. Not every
 * owner Body_UpdateShape passes has the pair there; a word that cannot be read never matched a holder. */
static int rc_shape_record_ok(const unsigned char *record) {
    const uintptr_t p = (uintptr_t)record;
    return p >= 0x10000u && p < (uintptr_t)0x7fffffff0000ULL && !(p & 7u);
}
/* The table key of one body record of an object: the object key and the record (0: the holder of the object's
 * +0x260 record, 1: of +0x268, 2: another), mixed; never 0 (an empty slot). */
static uint64_t rc_shape_record_key(uint64_t key, const unsigned char *owner, const void *holder) {
    unsigned which = 2;
    unsigned char *records[2] = {NULL, NULL};
    if (owner && read_local(owner + 0x260, records, 16)) {
        for (unsigned i = 0; i < 2 && which == 2; i++) {
            void *h = NULL;
            if (rc_shape_record_ok(records[i]) && read_local(records[i] + 0x20, &h, 8) && h == holder) {
                which = i;
            }
        }
    }
    const uint64_t k = lockstep_mix(key * 4u + which);
    return k ? k : 1;
}
/* 1 when the key is new (now recorded), 0 when seen, -1 when the table is full. A look first: a slot once filled
 * keeps its key, so only an empty one needs the locked exchange (each body asks in each of its steps). */
static int rc_shape_key_first(uint64_t key) {
    unsigned h = (unsigned)(lockstep_mix(key) & (RC_SHAPE_KEYS - 1));
    for (unsigned n = 0; n < RC_SHAPE_KEYS / 2; n++, h = (h + 1) & (RC_SHAPE_KEYS - 1)) {
        LONG64 seen = rc_shape_keys[h];
        if (!seen) {
            seen = InterlockedCompareExchange64(&rc_shape_keys[h], (LONG64)key, 0);
            if (!seen) {
                return 1;
            }
        }
        if ((uint64_t)seen == key) {
            return 0;
        }
    }
    return -1;
}
/* The first class-0x58 (Sector) object from p up the +0x70 parents; p is live in the native caller (hot path:
 * direct reads, as rc_object_two). */
static void *rc_shape_sector(unsigned char *p) {
    for (unsigned depth = 0; p && depth < 17; depth++) {
        void **vtable = *(void **volatile *)p;
        rc_is_class_fn is_class = vtable ? (rc_is_class_fn)vtable[0x11e8 / 8] : NULL;
        if (!is_class) {
            return NULL;
        }
        if (is_class(p, 0x58)) {
            return p;
        }
        p = *(unsigned char *volatile *)(p + 0x70);
    }
    return NULL;
}
/* What a walking player of place 2 to 8 is aboard of is due in every step, as X4 has it for player 1, so that an open
 * door lets the body through (perf/shape_aboard.rs). */
#ifdef X4_RUST_BRIDGE
extern void x4aboard_latch(void);
extern int32_t x4aboard_hurry(void *holder, void *owner);
#else
static void *test_rc_aboard; /* tests: what somebody walks in */
static void x4aboard_latch(void) {
}
static int32_t x4aboard_hurry(void *holder, void *owner) {
    const double now = rc_thread_time();
    return owner && owner == test_rc_aboard && (memcpy((unsigned char *)holder + 0x28, &now, 8), 1);
}
#endif
/* Body_UpdateShape's refresh call (0xbffb7): the first call per body record of an object key after the
 * install refreshes at once (the due time set to the thread's game time); then the native call. */
static char rc_shape_update(void *holder, void *owner, unsigned char force) {
    InterlockedIncrement64(&rc_stub_calls[RC_SHAPE_UPDATE_CALL]);
    const LONG count = holder && owner ? InterlockedCompareExchange(&rc_shape_count, 0, 0) : -1;
    if (count >= 0) {
        const uint64_t runtime = *(volatile uint64_t *)((unsigned char *)owner + 8);
        unsigned klass;
        const uint64_t key = runtime ? world_identity_key(runtime, &klass) : 0;
        if (!key) {
            InterlockedIncrement64(&rc_shape_unmapped);
        } else {
            const int first =
                    rc_shape_key_first(rc_shape_record_key(key, (const unsigned char *)owner, holder));
            if (first < 0) {
                rc_fail("shape_keys");
            } else if (first) {
                const double now = rc_thread_time();
                memcpy((unsigned char *)holder + 0x28, &now, 8);
                InterlockedIncrement64(&rc_shape_aligned);
            }
        }
        if (count && pflift_shape_count && pflift_shape_match(owner, runtime)) {
            if (force) {
                InterlockedIncrement64(&pflift_native);
            } else {
                const unsigned char *bytes = holder;
                double due;
                memcpy(&due, bytes + X4_OFF_SHAPE_HOLDER_DUE_TIME, sizeof(due));
                if (due > rc_thread_time()) {
                    InterlockedIncrement64(&pflift_future);
                }
                force = 1;
                InterlockedIncrement64(&pflift_forced);
            }
        }
        if (count && !force) {
            x4aboard_hurry(holder, owner);
        }
    }
    return (rc_shape_update_native
                    ? rc_shape_update_native
                    : (rc_shape_update_fn)(void *)(X4P(rc_calls[RC_SHAPE_UPDATE_CALL].target)))(holder, owner,
                                                                                                force);
}
/* The next refresh's interval (0xc2dac -> 0xc2810), from the simulation and the latched view points. */
static float rc_shape_interval(void *holder, void *owner) {
    InterlockedIncrement64(&rc_stub_calls[RC_SHAPE_INTERVAL_CALL]);
    const LONG count = InterlockedCompareExchange(&rc_shape_count, 0, 0);
    if (count < 0) {
        InterlockedIncrement64(&rc_shape_native);
        return (rc_shape_interval_native ? rc_shape_interval_native
                                         : (rc_shape_interval_fn)(void *)(X4P(
                                                   rc_calls[RC_SHAPE_INTERVAL_CALL].target)))(holder, owner);
    }
    if (!owner || !holder) {
        return 0.5f;
    }
    unsigned char *o = owner;
    const unsigned char *macro =
            (rc_shape_macro_native ? rc_shape_macro_native : (rc_shape_macro_fn)(void *)(X4P(0x7ad890u)))(
                    *(void *volatile *)(o + 0x60));
    if (macro && macro[0x278]) {
        return 0.0f;
    }
    void *sector = rc_shape_sector(*(unsigned char *volatile *)(o + 0x70));
    const double now = rc_thread_time();
    float best = -1.0f;
    for (LONG i = 0; sector && i < count && i < (LONG)VIEW_MAX; i++) {
        void *point = rc_shape_points[i];
        if (!point || rc_shape_sectors[i] != sector) {
            continue;
        }
        __declspec(align(16)) float a[16], b[16];
        rc_gtr(point, a, now, sector);
        rc_gtr(owner, b, now, sector);
        const float dx = a[0] - b[0], dy = a[1] - b[1], dz = a[2] - b[2],
                    d = sqrtf(dx * dx + dy * dy + dz * dz);
        if (best < 0 || d < best) {
            best = d;
        }
    }
    if (best < 0) {
        InterlockedIncrement64(&rc_shape_far);
        return 5.0f;
    }
    InterlockedIncrement64(&rc_shape_near);
    void *shape = *(void *volatile *)(*(unsigned char *volatile *)((unsigned char *)holder + 0x10) + 8);
    __declspec(align(16)) float box_buffer[16];
    const float *box = ((rc_shape_bounds_fn)(*(void ***)shape)[0x18 / 8])(shape, box_buffer);
    const float ex = box[4] - box[0], ey = box[5] - box[1], ez = box[6] - box[2],
                size = sqrtf(ex * ex + ey * ey + ez * ez);
    if (!(size >= 0.0001f)) {
        return 0.5f;
    }
    float v = (best - size) / size;
    if (v > 5.0f) {
        v = 5.0f;
    }
    if (!(v > 0.5f)) {
        v = 0.5f; /* maxss: 0.5 also for NaN */
    }
    /* Its own word: no frame-level draw, no due time depending on what drew before it. An object without a
     * key: the tick's. */
    const uint64_t runtime = *(volatile uint64_t *)(o + 8);
    unsigned klass;
    const uint64_t key = runtime ? world_identity_key(runtime, &klass) : 0;
    if (!key) {
        InterlockedIncrement64(&rc_shape_unkeyed);
    }
    uint64_t word = lockstep_seed(RC_SHAPE_RNG_DOMAIN, stats.issued, key, 0, 0, 0);
    return v - (rc_shape_rand_native ? rc_shape_rand_native
                                     : (rc_shape_rand_fn)(void *)(X4P(0x14ddc90u)))(&word, 0.1f);
}
/* sound_rng: both draws of a sound start on a word of their own. */
typedef uint64_t (*rc_sound_choice_fn)(void *, void *, void *, void *);
static rc_shape_rand_fn rc_sound_float_native; /* tests only: replaces 0x14ddc90 */
static rc_sound_choice_fn rc_sound_choice_native; /* tests only: replaces 0x14f2550 */
static volatile LONG64 rc_sound_seeds;
static uint64_t rc_sound_word(void) {
    return lockstep_mix(0x534f554e445f5247ULL ^ (uint64_t)InterlockedIncrement64(&rc_sound_seeds));
}
static float rc_sound_float(void *state, float range) {
    (void)state;
    InterlockedIncrement64(&rc_stub_calls[RC_SOUND_CALL]);
    uint64_t word = rc_sound_word();
    return (rc_sound_float_native ? rc_sound_float_native
                                  : (rc_shape_rand_fn)(void *)(X4P(0x14ddc90u)))(&word, range);
}
static uint64_t rc_sound_choice(void *a, void *b, void *c, void *d) {
    InterlockedIncrement64(&rc_stub_calls[RC_SOUND_CALL + 1u]);
    const rc_sound_choice_fn native =
            rc_sound_choice_native ? rc_sound_choice_native : (rc_sound_choice_fn)(void *)(X4P(0x14f2550u));
    void **tls = *(void ***)((unsigned char *)NtCurrentTeb() + 0x58);
    uint64_t *word = tls && tls[0] ? (uint64_t *)((unsigned char *)tls[0] + 0x318) : NULL;
    if (!word) {
        return native(a, b, c, d);
    }
    const uint64_t saved = *word;
    uint64_t result = 0;
    __try {
        *word = rc_sound_word();
        result = native(a, b, c, d);
    } __finally {
        *word = saved;
    }
    return result;
}
/* Slot 6 (rc_frame): the latched view points and their sectors for the next frame's intervals; without
 * view points the player object's class-0x49 ancestor (or the player object). */
static void rc_shape_latch(void) {
    InterlockedExchange(&rc_shape_count, 0);
    pflift_shape_latch(rc_thread_time());
    x4aboard_latch();
    LONG n = 0;
    for (unsigned i = 0; view_latched && i < view_count && i < VIEW_MAX; i++) {
        void *p = x4_component_pointer(view_points[i]);
        uint64_t id = 0;
        if (!p || !read_local((unsigned char *)p + 8, &id, 8) || id != view_ids[i]) {
            continue;
        }
        rc_shape_points[n] = p;
        rc_shape_sectors[n] = rc_ancestor(p, 0x58);
        rc_shape_clusters[n] = rc_ancestor(p, 0xf);
        ++n;
    }
    if (!n) {
        unsigned char *universe = *(unsigned char *volatile *)(X4P(RC_UNIVERSE));
        void *player = NULL, *parent = NULL;
        if (universe) {
            read_local(universe + 0x230, &player, 8);
        }
        if (player && read_local((unsigned char *)player + 0x70, &parent, 8)) {
            void *ship = parent ? rc_ancestor(parent, 0x49) : NULL;
            if (!ship) {
                ship = player;
            }
            rc_shape_points[0] = ship;
            rc_shape_sectors[0] = rc_ancestor(ship, 0x58);
            rc_shape_clusters[0] = rc_ancestor(ship, 0xf);
            n = 1;
        }
    }
    MemoryBarrier();
    InterlockedExchange(&rc_shape_count, n);
}
/* The thread class of a call: 0 MoveWorker (TLS+0x314 set), 1 the gate's thread, 2 any other. */
static unsigned rc_thread_class(void) {
    void **tls = *(void ***)((unsigned char *)NtCurrentTeb() + 0x58);
    return tls && tls[0] && *(volatile uint32_t *)((unsigned char *)tls[0] + 0x314) != 0 ? 0u
           : GetCurrentThreadId() == ui_thread                                           ? 1u
                                                                                         : 2u;
}
/* 1 when frame is ancestor itself or below it (+0x70 parents; live objects of the native caller). */
static int rc_is_below(unsigned char *frame, const void *ancestor) {
    for (unsigned depth = 0; frame && depth < 17; depth++) {
        if (frame == ancestor) {
            return 1;
        }
        frame = *(unsigned char *volatile *)(frame + 0x70);
    }
    return 0;
}
#endif
