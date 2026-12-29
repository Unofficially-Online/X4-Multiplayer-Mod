#ifndef X4MP_RUST_JOIN_WORLD
/* Join world part: ATTN on the joiner: the direct write and the native attention change. Included by
 * session/join/join_world.h only. */

/* ---- ATTN on the joiner ---- */

/* ATTN writes the level and an Object's due where they differ, directly: SetAttention would post events the
 * session handled long before T. The switches below make the native change instead where the direct write
 * would leave the load's per-level state. */

/* The level fixes that involve level 7 or more (diagnostic): counted, the first JOIN_ATTN_HIGH_IDS kept.
 * Status: attn_high=count:id:joiner>session,... Written at the admission (main thread). */
#define JOIN_ATTN_HIGH 7u
#define JOIN_ATTN_HIGH_IDS 8u
/* in Rust: session/join/join_world/state.rs */
static uint64_t join_attn_high;
static unsigned join_attn_high_n;
static join_attn_high_id join_attn_high_ids[JOIN_ATTN_HIGH_IDS];
/* in Rust: admit/attention.rs */
static void join_attn_note(uint64_t portable, uint32_t from, uint32_t to) {
#ifdef JW_PLANT_ATHIGH
    if (from <= JOIN_ATTN_HIGH && to <= JOIN_ATTN_HIGH) {
#else
    if (from < JOIN_ATTN_HIGH && to < JOIN_ATTN_HIGH) {
#endif
        return;
    }
    ++join_attn_high;
    if (join_attn_high_n < JOIN_ATTN_HIGH_IDS) {
        join_attn_high_ids[join_attn_high_n].portable = portable;
        join_attn_high_ids[join_attn_high_n].from = from;
        join_attn_high_ids[join_attn_high_n].to = to;
        ++join_attn_high_n;
    }
}
/* in Rust: session/join/join_world/status_write.rs */
static void join_attn_high_text(char *out, size_t cap) {
    size_t at = 0;
    if (!join_attn_high_n) {
        snprintf(out, cap, "-");
        return;
    }
    out[0] = 0;
    for (unsigned i = 0; i < join_attn_high_n && at + 40 < cap; i++) {
        at += (size_t)snprintf(out + at, cap - at, "%s%016llx:%u>%u", i ? "," : "",
                               (unsigned long long)join_attn_high_ids[i].portable, join_attn_high_ids[i].from,
                               join_attn_high_ids[i].to);
    }
}

/* ---- ATTN set: the native change at the admission ---- */

/* SetAttention returns at once only when the level and the per-level state already agree; otherwise it runs
 * the class handler (bodies, children) and posts attention events. Where either side is at 6 or more and the
 * states then differ, SetAttention runs at the admission, before FLIGHT, STEER and BODY write over what it
 * built. Its two PostEvent sites are swapped to the boot event hold's thunk, which destroys the event; due
 * events the calls queued are dropped unless the session had their source and class due at T
 * (join_attn_events_drop).
 * Switch: native_gate_join_attn_set (a join default).
 * Status: attn_set=on:calls:posted:dropped:kept:due_before:due_after, attn_set_loaded=, attn_set_refused=. */
#define JOIN_SET_ATTENTION 0x3d5660u
#define JOIN_ATTN_NEED_SLOT (0x1580u / 8u)
#define JOIN_ATTN_STATE_SLOT (0x1588u / 8u)
#define JOIN_ATTN_VISIBLE 6u
/* in Rust: session/join/join_world/state.rs */
static int join_attn_set_on; /* the switch: Lua setter at arming */
/* Set while the PostEvent sites are swapped: join_boot_events then destroys the event (same thread,
 * Interlocked). */
static volatile LONG join_attn_post_on;
static volatile LONG64 join_attn_set_posted; /* events destroyed so (Interlocked) */
/* The admission's counters (main thread). */
static uint64_t join_attn_set_calls, join_attn_set_dropped, join_attn_set_kept, join_attn_set_due[2],
        join_attn_set_refused, join_attn_set_loaded;
/* in Rust: native_calls.rs */
static void join_event_destroy_native(unsigned char *ev) {
    ((void (*)(void *, int))(*(void ***)ev)[0])(ev, 1);
}
/* in Rust: session/join/join_world/state.rs */
static void (*join_event_destroy)(unsigned char *) = join_event_destroy_native; /* tests replace it */
/* in Rust: a hub in session/join/join_world/state.rs (None: the neighbour's call) */
/* session/join/join.h: SetAttention's PostEvent sites to the thunk and back */
static int join_attn_post_swap_native(int on);
static int (*join_attn_post_swap)(int) = join_attn_post_swap_native; /* tests replace it */
/* in Rust: native_calls.rs */
static unsigned char join_attn_flag_native(unsigned char *object, uint32_t level, int need) {
    void **vt = *(void ***)object;
#ifdef JW_PLANT_R10_FLAG
    need = !need;
#endif
    return ((unsigned char (*)(void *, uint32_t,
                               uint32_t))vt[need ? JOIN_ATTN_NEED_SLOT : JOIN_ATTN_STATE_SLOT])(object, level,
                                                                                                0);
}
static void join_set_attention_native(unsigned char *object, uint32_t level) {
    ((void (*)(void *, uint32_t))(void *)(X4P(JOIN_SET_ATTENTION)))(object, level);
    x4perf_dead_listeners(object); /* session/join/move_worker.h */
}
/* tests replace them */
typedef unsigned char (*join_attn_flag_fn)(unsigned char *, uint32_t, int);
#endif
#ifndef X4MP_RUST_JOIN_WORLD /* in Rust: session/join/join_world/state.rs */
static join_attn_flag_fn join_attn_flag = join_attn_flag_native;
#endif /* X4MP_RUST_JOIN_WORLD */
#ifndef X4MP_RUST_JOIN_WORLD
typedef void (*join_set_attention_fn)(unsigned char *, uint32_t);
/* in Rust: session/join/join_world/state.rs */
static join_set_attention_fn join_set_attention = join_set_attention_native;
static uint64_t join_attn_events_drop(int count_only, uint64_t *kept); /* session/join/join.h */

/* ---- ATTN states (off) ---- */

/* A Ship's per-level state is a byte the load sets for the load's level, so a later SetAttention can run the
 * handler on the joiner alone. The saver marks each record whose state agrees on the session
 * (JOIN_ATTN_SETTLED); the joiner makes the native change for every marked object whose state is apart, at
 * any level, with attn_set's care. Level 1 with the own-level byte set only where ComputeAttention answers 1
 * too, so the call never moves the level.
 * Switch: native_gate_join_attn_states (off; needs attn_set).
 * Counters: the admission (main thread). */
#define JOIN_ATTN_COMPUTE_SLOT (0x15f8u / 8u)
/* in Rust: session/join/join_world/state.rs */
static uint64_t join_attn_states_apart, join_attn_states_unsettled, join_attn_states_computed,
        join_attn_states_calls, join_attn_states_loaded, join_attn_states_drift;
/* in Rust: native_calls.rs */
static uint32_t join_attn_compute_native(unsigned char *object) {
    void **vt = *(void ***)object;
    return ((uint32_t (*)(void *))vt[JOIN_ATTN_COMPUTE_SLOT])(object);
}
typedef uint32_t (*join_attn_compute_fn)(unsigned char *);
/* in Rust: session/join/join_world/state.rs */
static join_attn_compute_fn join_attn_compute = join_attn_compute_native; /* tests replace it */
/* in Rust: admit/attention.rs */
static int join_attn_settled(unsigned char *object, uint32_t level) {
    return join_attn_flag(object, level, 0) == join_attn_flag(object, level, 1);
}

/* ---- ATTN leave and arrive: across level 9 ---- */

/* Level 9 is a level of its own for the class handlers (an interior nav helper, more owners of a Ship), but
 * the per-level state is the same at 8 and 9, so neither check above sees it. A level ATTN writes across 9 is
 * made by the native call from the load's level instead: leave on the way down (not to 1), arrive on the way
 * up.
 * Switches: native_gate_join_attn_leave, native_gate_join_attn_arrive (join defaults; need attn_set).
 * Status: attn_leave= and attn_arrive=on:calls:loaded:drift (loaded: the calls' shared allocations, on the
 * load list; drift: a call that left another level, written back).
 * Counters: the admission (main thread). */
#define JOIN_ATTN_NEAR 9u
/* in Rust: session/join/join_world/state.rs */
static int join_attn_leave_on;
static uint64_t join_attn_leave_calls, join_attn_leave_loaded, join_attn_leave_drift;
static int join_attn_arrive_on;
static uint64_t join_attn_arrive_calls, join_attn_arrive_loaded, join_attn_arrive_drift;

/* in Rust: admit/attention.rs */
/* Whether ATTN's change crosses level 9 in a direction whose switch is on: 0 no, 1 leave, 2 arrive. Beside
 * another player the way up over 7 counts too (x4/join/scenes.h). */
static int join_attn_crosses(uint32_t was, uint32_t level) {
    if (!join_attn_set_on) {
        return 0;
    }
    if (join_attn_arrive_on &&
        ((was < JOIN_ATTN_NEAR && level >= JOIN_ATTN_NEAR) || join_scenes_wakes(was, level))) {
        return 2;
    }
    /* level 1: SetAttention computes its own */
    return join_attn_leave_on && was >= JOIN_ATTN_NEAR && level < JOIN_ATTN_NEAR && level != 1u;
}

/* ---- The ATTN admission ---- */

/* in Rust: admit/attention.rs */
/* After ATTN wrote the session's level over the joiner's `was`: the native change where needed, its posts
 * destroyed. Returns 0 none, 1 attn_set's (a write at or over 6), 2 attn_states', 3 attn_leave's, 4
 * attn_arrive's. */
static int join_attn_reconcile(unsigned char *object, uint32_t was, uint32_t level, uint32_t flags) {
    if (!join_attn_set_on) {
        return 0;
    }
    const int leave = join_attn_crosses(was, level); /* either way across 9 */
    const int arrive = leave == 2;
    /* level 1: SetAttention computes its own */
    const int visible =
            was != level && level != 1u && (was >= JOIN_ATTN_VISIBLE || level >= JOIN_ATTN_VISIBLE);
    if (!leave && !visible && !join_attn_states_on) {
        return 0;
    }
    if (!leave && join_attn_settled(object, level)) {
        return 0;
    }
    if (!leave && !visible) {
        ++join_attn_states_apart;
#ifdef JW_PLANT_ATSETTLED
        if (flags & JOIN_ATTN_SETTLED) {
#else
        if (!(flags & JOIN_ATTN_SETTLED)) {
#endif
            ++join_attn_states_unsettled;
            return 0;
        } /* apart on the session too: left as it is */
        unsigned char own = 0;
        if (level == 1u &&
            (!join_read(object + JOIN_ATTN_OWN, &own, 1) || (own && join_attn_compute(object) != 1u))) {
            ++join_attn_states_computed;
            return 0;
        }
    }
    if (!InterlockedCompareExchange(&join_attn_post_on, 0, 0)) {
        if (!join_attn_post_swap(1)) {
#ifdef JW_PLANT_ATREFUSED
            join_attn_set_refused += 2;
#else
            ++join_attn_set_refused;
#endif
            return 0;
        }
        InterlockedExchange(&join_attn_post_on, 1);
    }
    const unsigned long long before = RID_JOIN_ALLOCS;
    if (leave) { /* the handler from the load's level: SetAttention reads the level it leaves from +0x1ec */
        memcpy(object + JOIN_ATTENTION, &was, 4);
        join_ids_admit_load = 1;
        join_set_attention(object, level);
        join_ids_admit_load = 0;
        *(arrive ? &join_attn_arrive_loaded : &join_attn_leave_loaded) += RID_JOIN_ALLOCS - before;
        uint32_t now = was;
        if (!join_read(object + JOIN_ATTENTION, &now, 4) || now != level) {
            memcpy(object + JOIN_ATTENTION, &level, 4);
            ++*(arrive ? &join_attn_arrive_drift : &join_attn_leave_drift);
        }
        ++*(arrive ? &join_attn_arrive_calls : &join_attn_leave_calls);
#ifdef JW_PLANT_ATCROSS
        return arrive ? 3 : 4;
#else
        return arrive ? 4 : 3;
#endif
    }
    if (visible) {
        /* the calls' shared allocations on the load list, so the session's next runtime ID stays
         * (attn_set_loaded=) */
        join_ids_admit_load = 1;
        join_set_attention(object, level);
        join_ids_admit_load = 0;
        join_attn_set_loaded += RID_JOIN_ALLOCS - before;
#ifdef JW_PLANT_ATCALLS
        join_attn_set_calls += 2;
#else
        ++join_attn_set_calls;
#endif
        return 1;
    }
    join_ids_admit_load = 1;
    join_set_attention(object, level);
    join_ids_admit_load = 0;
    join_attn_states_loaded += RID_JOIN_ALLOCS - before;
    uint32_t now = level;
    if (join_read(object + JOIN_ATTENTION, &now, 4) && now != level) {
        memcpy(object + JOIN_ATTENTION, &level, 4);
#ifdef JW_PLANT_ATDRIFT
        join_attn_states_drift += 2;
#else
        ++join_attn_states_drift;
#endif
    }
    ++join_attn_states_calls;
    return 2;
}
/* The level ATTN wrote, in both view caches' banks too: the direct write marks no view, so a bank kept the
 * load's level. The mass traffic's pass asked a bank whether a zone is awake (24 Dec 2026: a station's ships came one
 * step late at the joiner). */
static void join_attn_publish(unsigned char *object, uint32_t level) {
    for (unsigned bank = 0; bank < 2; bank++) {
#ifdef JW_PLANT_ATVIEW
        memcpy(object + JOIN_ATTN_VIEW, &level, 4);
#else
        memcpy(object + JOIN_ATTN_VIEW + bank * JOIN_ATTN_VIEW_STRIDE, &level, 4);
#endif
    }
}
/* A load can leave a bank unlike the object itself with nothing marked to publish, and ATTN finds the object's own level
 * right. Set the banks' levels right for every object of the package. A bank's parent that is not the object's own is
 * counted only: a change of the parent may be waiting to be published. Status attn_view=levels:parents, objects each. */
/* in Rust: session/join/join_world/state.rs */
static uint64_t join_attn_view_levels, join_attn_view_parents;
static void join_attn_banks(unsigned char *object, uint32_t level) {
    uint64_t parent = 0;
    int level_apart = 0, parent_apart = 0;
    const int known = join_read(object + JOIN_PARENT, &parent, 8);
    for (unsigned bank = 0; bank < 2; bank++) {
        uint32_t copy = 0;
        uint64_t above = 0;
        if (join_read(object + JOIN_ATTN_VIEW + bank * JOIN_ATTN_VIEW_STRIDE, &copy, 4) && copy != level) {
            level_apart = 1;
        }
        if (known && join_read(object + JOIN_VIEW_SLOTS + bank * JOIN_ATTN_VIEW_STRIDE, &above, 8) && above != parent) {
            parent_apart = 1;
        }
    }
    join_attn_view_parents += (unsigned)parent_apart;
    if (level_apart) {
        join_attn_publish(object, level);
        ++join_attn_view_levels;
    }
}
/* PKAT restores objects created after admission. Repair an Object's due even if the level agrees. */
static int join_attn_rebuilt(uint64_t runtime, uint64_t created) {
    if (!pjoin_pk_attn_on || !created || !join_rx.based) {
        return 1;
    }
    const join_tables *s = &join_rx.t;
    uint32_t lo = 0, hi = s->nattn;
    while (lo < hi) {
        uint32_t mid = lo + (hi - lo) / 2u;
        if (s->attn[mid].portable < created) {
            lo = mid + 1u;
        } else {
            hi = mid;
        }
    }
    unsigned char *object = join_object(runtime);
    uint32_t level = 0;
    if (lo >= s->nattn || s->attn[lo].portable != created || !object ||
        !join_read(object + JOIN_ATTENTION, &level, 4)) {
        ++pjoin_pk_attn_count[2];
        return 1;
    }
    const join_attn_rec *a = &s->attn[lo];
    if (a->flags & JOIN_ATTN_DUE) {
        uint64_t due = 0;
        if (join_read(object + JOIN_ATTENTION_DUE, &due, 8) && due != a->due) {
            memcpy(object + JOIN_ATTENTION_DUE, &a->due, 8);
        }
    }
    if (level == a->level) {
        ++pjoin_pk_attn_count[1];
    } else {
        memcpy(object + JOIN_ATTENTION, &a->level, 4);
        join_attn_publish(object, a->level);
        ++pjoin_pk_attn_count[0];
    }
    return 1;
}
/* The parents of `object` that cross level 9 too, changed before it, the highest first. Returns how many.
 * X4 writes a ship's level and only then runs its parts' handlers. A part that crosses 9 (a shield generator)
 * is taken out of the ship's second collision shape and added again, and what it adds there depends on the
 * ship's level as well as its own: a part changed before its ship (its portable ID sorts lower) was added for
 * a ship still at 9, and stayed. The ship's own handler takes its parts along, so their records find the level
 * done. */
#define JOIN_ATTN_PARENTS 16u
static unsigned join_attn_parents_first(const join_tables *s, unsigned char *object) {
    unsigned char *parent[JOIN_ATTN_PARENTS], *at = NULL;
    uint64_t key[JOIN_ATTN_PARENTS];
    uint32_t level[JOIN_ATTN_PARENTS], was = 0;
    unsigned n = 0, done = 0;
    if (!join_read(object + JOIN_PARENT, &at, 8)) {
        return 0;
    }
    for (unsigned depth = 0; at && depth < 64u && n < JOIN_ATTN_PARENTS; depth++) {
        unsigned char *next = NULL;
        uint64_t runtime = 0;
        unsigned klass = WORLD_KEY_NONE;
        if (!join_read(at + 8, &runtime, 8) || !join_read(at + JOIN_ATTENTION, &was, 4) ||
            !join_read(at + JOIN_PARENT, &next, 8)) {
            break;
        }
        key[n] = join_key(runtime, &klass);
        level[n] = klass == WORLD_KEY_NONE ? UINT32_MAX : join_gravp_live_attention(s, key[n]);
        if (level[n] != UINT32_MAX && join_attn_crosses(was, level[n])) {
            parent[n++] = at;
        }
        at = next;
    }
    while (n--) {
        /* a higher parent's handler may have taken this one along */
        if (!join_read(parent[n] + JOIN_ATTENTION, &was, 4) || !join_attn_crosses(was, level[n])) {
            continue;
        }
        join_attn_note(key[n], was, level[n]);
        memcpy(parent[n] + JOIN_ATTENTION, &level[n], 4);
        ++join_rx.attn_level_fixed;
        (void)join_attn_reconcile(parent[n], was, level[n], 0);
        join_attn_publish(parent[n], level[n]);
        ++done;
    }
    return done;
}
/* ATTN into the joiner's objects: level and due where they differ, then the native change where a switch
 * asks. An object that crosses level 9 waits for its parents that cross it too. */
static int join_admit_attn(const join_tables *s, const join_tables *mine) {
    unsigned rows = 0, samples = 0;
    join_attn_high = 0;
    join_attn_high_n = 0;
    join_attn_view_levels = join_attn_view_parents = 0;
    join_attn_set_calls = join_attn_set_dropped = join_attn_set_kept = join_attn_set_refused =
            join_attn_set_loaded = 0;
    join_attn_set_due[0] = join_attn_set_due[1] = 0;
    join_attn_states_apart = join_attn_states_unsettled = join_attn_states_computed = join_attn_states_calls =
            join_attn_states_loaded = 0;
    join_attn_states_drift = 0;
    unsigned state_rows = 0;
    join_attn_leave_calls = join_attn_leave_loaded = join_attn_leave_drift = 0;
    join_attn_arrive_calls = join_attn_arrive_loaded = join_attn_arrive_drift = 0;
    InterlockedExchange64(&join_attn_set_posted, 0);
    if (join_attn_set_on) {
        join_attn_set_due[0] = join_attn_events_drop(1, NULL);
    }
    for (uint32_t i = 0; i < s->nattn; i++) {
        const join_attn_rec *a = &s->attn[i];
        uint64_t runtime = join_runtime_of(mine, a->portable);
        unsigned char *object = join_object(runtime);
        uintptr_t vtable = 0;
        if (!object) {
            ++join_rx.attn_missing;
            join_world_row(&rows, "attn side=session id=%016llx why=missing runtime=%llx",
                           (unsigned long long)a->portable, (unsigned long long)runtime);
            continue;
        }
        unsigned classes = join_read(object, &vtable, 8) ? world_class_flags(vtable) : 0x80000000u;
        uint32_t level = 0;
        uint64_t due = 0;
        if ((classes & 0x80000000u) || !(classes & 4u) != !(a->flags & JOIN_ATTN_DUE) ||
            !join_read(object + JOIN_ATTENTION, &level, 4) ||
            ((classes & 4u) && !join_read(object + JOIN_ATTENTION_DUE, &due, 8))) {
            ++join_rx.attn_shape;
            join_world_row(&rows, "attn side=joiner id=%016llx why=shape classes=%x flags=%u vtable=%llx",
                           (unsigned long long)a->portable, classes, a->flags,
                           (unsigned long long)(vtable ? X4R(vtable) : 0));
            continue;
        }
        if (join_attn_crosses(level, a->level) && join_attn_parents_first(s, object)) {
            (void)join_read(object + JOIN_ATTENTION, &level, 4); /* as their handlers left it */
        }
        if (level != a->level) {
            join_attn_note(a->portable, level, a->level);
            memcpy(object + JOIN_ATTENTION, &a->level, 4);
            ++join_rx.attn_level_fixed;
            if (samples < JOIN_WORLD_ROWS && join_rx.nrows < JOIN_ROWS) {
                ++samples;
                snprintf(join_rx.rows[join_rx.nrows++], sizeof(join_rx.rows[0]),
                         "attn side=joiner id=%016llx level=%u/%u vtable=%llx",
                         (unsigned long long)a->portable, level, a->level, (unsigned long long)(X4R(vtable)));
            }
        }
        if ((a->flags & JOIN_ATTN_DUE) && due != a->due) {
            memcpy(object + JOIN_ATTENTION_DUE, &a->due, 8);
#ifdef JW_PLANT_ATDUE
            join_rx.attn_due_fixed += 2;
#else
            ++join_rx.attn_due_fixed;
#endif
        }
        if ((level != a->level || join_attn_states_on) &&
            join_attn_reconcile(object, level, a->level, a->flags) == 2 && state_rows < JOIN_WORLD_ROWS &&
            join_rx.nrows < JOIN_ROWS) {
            ++state_rows;
            snprintf(join_rx.rows[join_rx.nrows++], sizeof(join_rx.rows[0]),
                     "attn_state side=joiner id=%016llx level=%u/%u vtable=%llx",
                     (unsigned long long)a->portable, level, a->level, (unsigned long long)(X4R(vtable)));
        }
        join_attn_banks(object, a->level);
#ifdef JW_PLANT_ATAPPLY
        join_rx.attn_applied += 2;
#else
        ++join_rx.attn_applied;
#endif
    }
    if (join_attn_set_on) {
        if (InterlockedCompareExchange(&join_attn_post_on, 0, 0)) {
            (void)join_attn_post_swap(0);
            InterlockedExchange(&join_attn_post_on, 0);
        }
        if (join_attn_set_calls || join_attn_states_calls || join_attn_leave_calls ||
            join_attn_arrive_calls) {
            join_attn_set_dropped = join_attn_events_drop(0, &join_attn_set_kept);
        }
        join_attn_set_due[1] = join_attn_events_drop(1, NULL);
    }
    return 1;
}
#endif
