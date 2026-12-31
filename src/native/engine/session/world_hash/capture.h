/* World census part: the capture's finds and order, the full capture and the spread census. Included by
 * session/world_hash.h only. */

/* A dead object is gone for the census: X4's kill ends it the same tick on every client, but it leaves the ID
 * map only when its last handle goes, and a client's own UI holds handles. So a mapped object whose lifecycle
 * is 2 reads absent. IDs are never recycled (determinism/creation/runtime_ids.h). */
static world_hash_find_fn world_hash_find_raw;
static uint64_t world_hash_dead_skipped;
static unsigned char *world_view_anchor; /* the capture part's camera anchor; NULL: none */
static uint64_t world_view_left;
static void world_view_anchor_read(void) {
    unsigned char *universe = NULL, *anchor = NULL;
    world_view_anchor = image && world_hash_reader(X4P(WORLD_UNIVERSE), &universe, 8) && universe &&
                                        world_hash_reader(universe + WORLD_CAMERA_ANCHOR, &anchor, 8)
                                ? anchor
                                : NULL;
}
static int world_view_local(unsigned char *object) {
    unsigned char *at = object;
    for (unsigned depth = 0; at && depth < WORLD_VIEW_DEPTH; depth++) {
        if (at == world_view_anchor) {
            return 1;
        }
        if (depth + 1 < WORLD_VIEW_DEPTH && !world_hash_reader(at + 0x70, &at, 8)) {
            return 0;
        }
    }
    return 0;
}
/* The anchor X4 hangs the HUD on (ui_screen_positions_macro, and one more for cutscenes). Every X4 hangs it where its
 * own player looks from, takes it off again and makes a new one: its parent is that PC's alone, and so is a wreck
 * mark it got there (31 Dec 2026, step 180,000: one of 643,790 things, marked on one PC and not on the other, all
 * else of it alike; both players were told that they are out of step). Known by its controller, not by
 * Universe+0x470/+0x478: X4 lets go of one that still exists. Linux: linux/gate_world.h. */
static int world_ui_anchor(unsigned char *object) {
    void *vtable = NULL, *kind = NULL;
    unsigned char *controller = NULL;
    return world_hash_reader(object, &vtable, 8) && vtable == (void *)(X4P(X4_RVA_POSITIONAL_VTABLE)) &&
           world_hash_reader(object + X4_OFF_POSITIONAL_MOVEMENT_CONTROLLER, &controller, 8) && controller &&
           world_hash_reader(controller, &kind, 8) && kind == (void *)(X4P(X4_RVA_UI_ANCHOR_CONTROLLER_VTABLE));
}
static void *world_hash_find_live(void *map, uint64_t id, unsigned mode) {
    unsigned char *object = world_hash_find_raw ? world_hash_find_raw(map, id, mode) : NULL, life = 0;
    if (object && world_hash_reader(object + 0xd3, &life, 1) && life == 2) {
        ++world_hash_dead_skipped;
        return NULL;
    }
    if (object && ((world_view_anchor && world_view_local(object)) || world_ui_anchor(object))) {
        ++world_view_left;
        return NULL;
    }
    return object;
}
/* A capture runs in three phases: world_capture_open (checks, created rows taken up, counters),
 * world_capture_run (items [next, end) at one tick) and world_capture_close (watches, bank phase, roots,
 * state). A full capture runs the three at one tick; the spread census reads parts of the items over several
 * ticks into the same roots in the same order. */
/* The open capture's find (world_hash_find_live over world_hash_find_raw). */
static world_hash_find_fn world_capture_find;
static unsigned world_capture_total, world_capture_next, world_capture_watch;
static uint64_t world_capture_last; /* the tick of the open capture's latest part */
static int world_capture_is_open;
static int world_capture_shield_time(void) {
    if (!shield_canonical) {
        return 1;
    }
    world_hash_stage = "shield_time";
    void **tls = *(void ***)((unsigned char *)NtCurrentTeb() + 0x58);
    return tls && tls[0] && read_local((unsigned char *)tls[0] + 0x300, &shield_canonical_now, 8) &&
           isfinite(shield_canonical_now);
}
/* In session/world_hash/roots.h: the root hashes of a capture. */
static void world_capture_discard(void);
static int world_capture_run(uint64_t tick, unsigned end);
static int world_capture_close(uint64_t tick);
/* Below: the census record's writer reads the published capture until it is done. */
static void world_record_join(void);
static int world_capture_open(uint64_t tick, unsigned schema, world_hash_find_fn find, int spread) {
    world_record_join();
    world_capture_discard();
    world_hash_find_raw = find;
    world_capture_find = world_hash_find_live;
    world_hash_stage = "schema";
    if ((schema != 1 && schema != 2) || (world_hash_scans && schema != world_hash_schema)) {
        return 0;
    }
    world_static_now = 0;
    world_static_used = 0;
    world_static_tick = tick;
    for (unsigned i = 0; i < world_static_nticks; i++) {
        if (world_static_ticks[i] == tick) {
            world_static_now = 1;
        }
    }
    /* The observer and WORLD_STATIC rows describe one tick: no
     * spread with them. */
    if (spread && (world_static_nticks || world_hash_member_note)) {
        world_hash_stage = "spread_observers";
        return 0;
    }
    world_hash_schema = schema;
    if (!world_capture_shield_time()) {
        return 0;
    }
    world_hash_stage = "nav_layout_pins";
    if (schema == 2 && !world_nav_layout_pins()) {
        return 0;
    }
    world_hash_stage = "initialization";
    if (!world_hash_items && !world_hash_init()) {
        return 0;
    }
    void *map = *(void **)(X4P(0x6cf1500));
    if (!map || world_hash_failures || (world_hash_scans && tick <= world_hash_tick)) {
        return 0;
    }
    world_view_anchor_read();
    if (world_hash_created) {
        world_hash_stage = "created_rows";
        if (!created_capture_rows(world_capture_find, map, world_hash_created, &world_hash_created_count,
                                  WORLD_HASH_CREATED_MAX)) {
            return 0;
        }
    }
    world_capture_total = world_hash_count + world_hash_created_count;
    world_capture_next = world_capture_watch = 0;
    world_capture_last = tick;
    world_hash_changes = world_hash_alive = world_hash_class_unknown = world_hash_motion_unknown =
            world_hash_parent_unknown = 0;
    if (schema == 2) {
        world_nav_build_open(world_capture_total);
    }
    world_capture_is_open = 1;
    return 1;
}
/* Spread cycles dropped by a full capture or a new cycle (none in a session). */
static uint64_t world_spread_cancels;
static int world_hash_capture_with(uint64_t tick, unsigned schema, world_hash_find_fn find) {
    if (world_capture_is_open) {
        ++world_spread_cancels;
    }
    const int ok = world_capture_open(tick, schema, find, 0) &&
                   world_capture_run(tick, world_capture_total) && world_capture_close(tick);
    if (!ok) {
        world_capture_discard();
    }
    return ok;
}
static int world_hash_capture(uint64_t tick, unsigned schema) {
    return world_hash_capture_with(tick, schema, (world_hash_find_fn)(X4P(0xced70)));
}
/* Spread census (native_gate_world_hash_spread = K ticks, on): the capture published at stride tick P is read
 * in parts over the ticks max(2, P-K+1) .. P, in the capture's order, into the same four roots, so no client
 * stalls for a whole capture in one step. Each object is read at its part's tick, the same on every client:
 * not a snapshot of P. finish (a hot join's save tick) reads the rest at once and publishes at T. A spread
 * cycle refuses the per-item observers and WORLD_STATIC. */
static uint64_t world_spread_first, world_spread_publish, world_spread_cycles, world_spread_early,
        world_spread_parts;
static uint64_t world_spread_part_us, world_spread_part_max_us, world_spread_cycle_max_us,
        world_spread_sum_us, world_spread_cycle_us;
static int world_spread_step(uint64_t tick, uint64_t first, uint64_t publish, int finish, unsigned schema,
                             world_hash_find_fn find, int *published) {
    *published = 0;
    LARGE_INTEGER start;
    QueryPerformanceCounter(&start);
    world_hash_stage = "spread_cycle";
    if (first < 2 || publish < first || tick < first || tick > publish) {
        return 0;
    }
    if (tick == first) {
        if (world_capture_is_open) {
            ++world_spread_cancels;
        }
        if (!world_capture_open(tick, schema, find, 1)) {
            world_capture_discard();
            return 0;
        }
        world_spread_first = first;
        world_spread_publish = publish;
        world_spread_sum_us = 0;
    } else if (!world_capture_is_open || world_spread_first != first || world_spread_publish != publish ||
               schema != world_hash_schema) {
        return 0;
    }
    const uint64_t total = world_capture_total, span = publish - first + 1;
    const unsigned end =
            finish || tick == publish ? (unsigned)total : (unsigned)(total * (tick - first + 1) / span);
    if (!world_capture_run(tick, end)) {
        world_capture_discard();
        return 0;
    }
    if (end == total) {
        if (!world_capture_close(tick)) {
            return 0;
        }
        *published = 1;
        ++world_spread_cycles;
        if (tick != publish) {
            ++world_spread_early;
        }
    }
    LARGE_INTEGER stop, frequency;
    QueryPerformanceCounter(&stop);
    QueryPerformanceFrequency(&frequency);
    const uint64_t us = frequency.QuadPart
                                ? (uint64_t)((stop.QuadPart - start.QuadPart) * 1000000 / frequency.QuadPart)
                                : 0;
    ++world_spread_parts;
    world_spread_part_us = us;
    if (us > world_spread_part_max_us) {
        world_spread_part_max_us = us;
    }
    world_spread_sum_us += us;
    if (*published) {
        world_spread_cycle_us = world_spread_sum_us;
        if (world_spread_sum_us > world_spread_cycle_max_us) {
            world_spread_cycle_max_us = world_spread_sum_us;
        }
    }
    return 1;
}
/* WORLD_HASH_SPREAD: cycles published (early: at a join's save tick), parts read, part and cycle times (a
 * cycle's sum is what one full capture costs this PC), the open cycle, and the rows read absent as the camera
 * anchor's. */
static int world_spread_status(char *out, size_t capacity) {
    return snprintf(
            out, capacity,
            "cycles=%llu early=%llu cancels=%llu parts=%llu part_us=%llu max_part_us=%llu cycle_us=%llu max_cycle_us=%llu "
            "open=%d first=%llu publish=%llu next=%u/%u view_left=%llu",
            (unsigned long long)world_spread_cycles, (unsigned long long)world_spread_early,
            (unsigned long long)world_spread_cancels, (unsigned long long)world_spread_parts,
            (unsigned long long)world_spread_part_us, (unsigned long long)world_spread_part_max_us,
            (unsigned long long)world_spread_cycle_us, (unsigned long long)world_spread_cycle_max_us,
            world_capture_is_open, (unsigned long long)world_spread_first,
            (unsigned long long)world_spread_publish, world_capture_next, world_capture_total,
            (unsigned long long)world_view_left);
}
