#ifndef X4MP_RUST_JOIN_WORLD
/* Join world part: the radar units (GRAV), GRAVN and GRAVQ (version 12). Included by
 * session/join/join_world.h only. */

/* ---- The radar units (GRAV) ---- */

/* in Rust: session/join/join_world/radar_units.rs */
static int join_grav_unit(join_tables *t, unsigned char *unit) {
    uintptr_t vtable = 0;
    uint64_t runtime = 0;
    unsigned klass;
    join_grav_rec r;
    memset(&r, 0, sizeof(r));
    if (!join_read(unit, &vtable, 8) || !join_read(unit + 8, &runtime, 8)) {
        ++join_cap.grav_fault;
        return 1;
    }
    const int active = vtable == (uintptr_t)X4P(JOIN_GRAV_ACTIVE_VT);
    if (!active && vtable != (uintptr_t)X4P(JOIN_GRAV_PASSIVE_VT)) {
        ++join_cap.grav_fault;
        return 1;
    }
    r.portable = runtime ? join_key(runtime, &klass) : 0;
    if (!r.portable) {
        ++join_cap.grav_unmapped;
        return 1;
    }
    join_gravp_note(join_object(runtime)); /* version 12: its published poses */
    r.kind = (uint32_t)(X4R(vtable));
    if (!active) {
        ++join_cap.grav_passive;
        if (!join_read(unit, r.unit, JOIN_GRAV_PASSIVE_BYTES)) {
            ++join_cap.grav_fault;
            return 1;
        }
        memset(r.unit, 0, 0x40);
        /* the player view's viewer, as for an active unit (below) */
        {
            uint64_t viewer = 0;
            unsigned vk;
            if (join_read(unit + 0x10, &viewer, 8) && viewer) {
                uint64_t key = join_key(viewer, &vk);
                memcpy(r.unit + 0x10, &key, 8);
            }
        }
    } else {
        unsigned char *second = NULL, *third = NULL;
        int ok;
        uint32_t before = t->ngravc;
        r.flags = JOIN_GRAV_ACTIVE;
        join_grav_lock(unit + 0x18, 1);
        ok = join_read(unit, r.unit, JOIN_GRAV_BYTES) && join_read(unit + 0x98, &second, 8) &&
             join_read(unit + 0xa0, &third, 8) && join_grav_list(t, &r, 0, unit + 0x68) &&
             join_grav_list(t, &r, 1, unit + 0x80) && join_grav_list(t, &r, 2, second) &&
             join_grav_list(t, &r, 3, third);
        join_grav_lock(unit + 0x18, 0);
        if (!ok) {
            /* a unit read in part: its contacts dropped, the record flagged; the joiner writes nothing of it
             */
            ++join_cap.grav_fault;
            r.flags |= JOIN_GRAV_UNCARRIED;
            t->ngravc = before;
            memset(r.count, 0, sizeof(r.count));
        }
        memset(r.unit, 0, 0x40);
        memset(r.unit + 0x68, 0, 0x40);
        /* the viewer whose player view last took the unit, as its portable ID: X4 posts
         * ObjectEnteredPlayerViewEvent when it changes */
        {
            uint64_t viewer = 0;
            unsigned vk;
            if (join_read(unit + 0x10, &viewer, 8) && viewer) {
                uint64_t key = join_key(viewer, &vk);
                memcpy(r.unit + 0x10, &key, 8);
            }
        }
    }
    if (!JOIN_PUSH(t->grav, t->ngrav, join_grav_cap_units, r)) {
        ++join_cap.grav_fault;
        return 0;
    }
    return 1;
}
/* In-order walk of one bucket's tree (as gdig_tree, through join_read). */
static int join_grav_tree(join_tables *t, const unsigned char *head) {
    const unsigned char *stack[64], *node = NULL;
    unsigned depth = 0, count = 0;
    if (!join_read(head + 8, &node, 8)) {
        return 0;
    }
    while (node || depth) {
        while (node) {
            if (depth == 64 || ++count > JOIN_GRAV_NODES) {
                return 0;
            }
            stack[depth++] = node;
            if (!join_read(node + 8, &node, 8)) {
                return 0;
            }
        }
        node = stack[--depth];
        unsigned char *unit = NULL;
        if (!join_read(node + 0x28, &unit, 8)) {
            return 0;
        }
        if (unit && !join_grav_unit(t, unit)) {
            return 0;
        }
        if (!join_read(node + 0x10, &node, 8)) {
            return 0;
        }
    }
    return 1;
}
/* gdl_seen without inserting (determinism/scripts/radar/gravidar_deadlines.h gdl_first_move's table). */
static int join_gdl_seen(uint64_t runtime) {
    if (!gdl_armed || !runtime) {
        return 0;
    }
    unsigned h = (unsigned)(lockstep_mix(runtime) & (GDL_TABLE - 1));
    for (unsigned n = 0; n < GDL_TABLE; n++, h = (h + 1) & (GDL_TABLE - 1)) {
        if (gdl_seen[h] == runtime) {
            return 1;
        }
        if (!gdl_seen[h]) {
            return 0;
        }
    }
    return 0;
}

/* ---- GRAVN: the zone groups' neighbour lists (version 12) ---- */

/* The worker's sector entries and their zone groups' neighbour indices, read under the list lock. Zones and
 * neighbours without a portable key are counted (grav_cap's first field) and left out. */
#define JOIN_GRAVN_GROUP 0x58u
/* in Rust: session/join/join_world/state.rs */
static uint32_t join_gravn_cap;
/* GRAVN extra (native_gate_join_gravn_extra): a group the joiner's load made and the session lacks keeps its
 * place in the lists GRAVN writes. Every group in the extra group's own neighbour list (built from the zone's
 * spatial query, as the session's later add will be) gets the extra group's index. Status
 * gravn_kept=on:indices added. */
static int join_gravn_extra_on;
static uint64_t join_gravn_kept;
#define JOIN_GRAVN_EXTRA_MAX 256u
/* in Rust: session/join/join_world/shapes_census.rs */
static int join_gravn_cmp(const void *a, const void *b) {
    const join_gravn_rec *x = a, *y = b;
    if (x->sector != y->sector) {
        return x->sector < y->sector ? -1 : 1;
    }
    if (x->zone != y->zone) {
        return x->zone < y->zone ? -1 : 1;
    }
    return x->neighbour < y->neighbour ? -1 : x->neighbour > y->neighbour;
}
/* in Rust: session/join/join_world/radar_units.rs */
/* A sector entry's group vector: begin and count. 0: implausible. */
static int join_gravn_groups(uintptr_t entry, unsigned char **sector, uintptr_t *begin, uint64_t *n) {
    uintptr_t g[2];
    if (!join_read((void *)entry, sector, 8) || !*sector || !join_read((void *)(entry + 8), g, 16) ||
        g[1] < g[0] || (g[1] - g[0]) % JOIN_GRAVN_GROUP || (g[1] - g[0]) / JOIN_GRAVN_GROUP > 65536u) {
        return 0;
    }
    *begin = g[0];
    *n = (g[1] - g[0]) / JOIN_GRAVN_GROUP;
    return 1;
}
static uint64_t join_gravn_key(const unsigned char *component) {
    uint64_t runtime = 0;
    unsigned klass;
    return component && join_read(component + 8, &runtime, 8) && runtime ? join_key(runtime, &klass) : 0;
}
static void join_capture_gravn(join_tables *t, unsigned char *w) {
    uintptr_t v[2];
    join_gravn_cap = 0;
    join_grav_lock(w + 0x6890, 1);
    if (join_read(w + 0x68b8, v, sizeof(v)) && v[1] >= v[0] && !((v[1] - v[0]) & 31u) &&
        (v[1] - v[0]) / 32u <= 65536u) {
        for (uintptr_t p = v[0]; p < v[1]; p += 32) {
            unsigned char *sector = NULL;
            uintptr_t begin = 0;
            uint64_t n = 0, skey;
            if (!join_gravn_groups(p, &sector, &begin, &n)) {
                ++join_cap.grav_fault;
                continue;
            }
            if (!(skey = join_gravn_key(sector))) {
                ++join_cap.grav_unmapped;
                continue;
            }
            for (uint64_t i = 0; i < n; i++) {
                unsigned char grp[JOIN_GRAVN_GROUP], *zone = NULL;
                uintptr_t nb[3];
                uint64_t zkey, pushed = 0;
                if (!join_read((void *)(begin + i * JOIN_GRAVN_GROUP), grp, JOIN_GRAVN_GROUP)) {
                    ++join_cap.grav_fault;
                    continue;
                }
                memcpy(&zone, grp, 8);
                memcpy(nb, grp + 0x38, 24);
                if (!(zkey = join_gravn_key(zone))) {
                    ++join_cap.grav_unmapped;
                    continue;
                }
                const uint64_t count =
                        nb[0] && nb[1] >= nb[0] && !((nb[1] - nb[0]) & 7u) ? (nb[1] - nb[0]) / 8u : 0;
                for (uint64_t k = 0; k < count && k < 4096u; k++) {
                    uint64_t idx = 0, nkey;
                    unsigned char *nz = NULL;
                    if (!join_read((void *)(nb[0] + k * 8u), &idx, 8) || idx >= n ||
                        !join_read((void *)(begin + idx * JOIN_GRAVN_GROUP), &nz, 8) ||
                        !(nkey = join_gravn_key(nz))) {
                        ++join_cap.grav_unmapped;
                        continue;
                    }
                    join_gravn_rec r = {skey, zkey, nkey, 0, 0};
                    if (!JOIN_PUSH(t->gravn, t->ngravn, join_gravn_cap, r)) {
                        ++join_cap.grav_fault;
                        break;
                    }
                    ++pushed;
                }
                if (!pushed) {
                    join_gravn_rec r = {skey, zkey, 0, JOIN_GRAVN_NONE, 0};
                    if (!JOIN_PUSH(t->gravn, t->ngravn, join_gravn_cap, r)) {
                        ++join_cap.grav_fault;
                    }
                }
            }
        }
    } else {
        ++join_cap.grav_fault;
    }
    join_grav_lock(w + 0x6890, 0);
    if (t->ngravn) {
        qsort(t->gravn, t->ngravn, sizeof(*t->gravn), join_gravn_cmp);
    }
    /* one record per (sector, zone, neighbour): two zones with one key would merge two groups, so both are
     * dropped (counted) */
    {
        uint32_t k = 0;
        for (uint32_t i = 0; i < t->ngravn; i++) {
            if (k && !join_gravn_cmp(&t->gravn[k - 1], &t->gravn[i])) {
                ++join_cap.grav_fault;
                continue;
            }
            t->gravn[k++] = t->gravn[i];
        }
        t->ngravn = k;
    }
}
/* in Rust: session/join/join_world/shapes_census.rs */
/* Sorted strictly by (sector, zone, neighbour), a sector and a zone, NONE alone for its zone with neighbour
 * 0, else a neighbour. */
static int join_gravn_shape(const join_gravn_rec *g, uint32_t n) {
    for (uint32_t i = 0; i < n; i++) {
        const join_gravn_rec *r = &g[i];
        if (!r->sector || !r->zone || r->reserved || (r->flags & ~JOIN_GRAVN_NONE) ||
            !r->neighbour != !!(r->flags & JOIN_GRAVN_NONE)) {
            return 0;
        }
        if (i && join_gravn_cmp(&g[i - 1], r) >= 0) {
            return 0;
        }
        if ((r->flags & JOIN_GRAVN_NONE) &&
            ((i && g[i - 1].sector == r->sector && g[i - 1].zone == r->zone) ||
             (i + 1 < n && g[i + 1].sector == r->sector && g[i + 1].zone == r->zone))) {
            return 0;
        }
    }
    return 1;
}

/* ---- GRAVQ: the worker's private command list at T (version 12) ---- */

/* A unit's scan posts GravidarHasScannedEvent into the worker's private list, and the next frame's publish
 * splices it into X4's event command queue. So the events of the pass of T sit in that list at the boundary,
 * and the session delivers them at T+1. The capture walks the list under the ready lock with the worker idle;
 * the admission appends rebuilt nodes to the joiner's list the same way. */
#define JOIN_GRAVQ_LIST 0x69b0u
#define JOIN_GRAVQ_EVENT_VT 0x2baf7d8u /* U::GravidarHasScannedEvent::vftable */
#define JOIN_GRAVQ_QUEUE 0x39943a8u /* U::g_EventCommandQueue (the sentinel pointer, the size +8) */
#define JOIN_GRAVQ_MAX 65536u
/* in Rust: native_calls.rs */
static void join_gravq_cs_native(void *cs, int enter) {
    if (enter) {
        EnterCriticalSection((CRITICAL_SECTION *)cs);
    } else {
        LeaveCriticalSection((CRITICAL_SECTION *)cs);
    }
}
typedef void (*join_gravq_cs_fn)(void *, int);
#endif
#ifndef X4MP_RUST_JOIN_WORLD /* in Rust: session/join/join_world/state.rs */
static join_gravq_cs_fn join_gravq_cs = join_gravq_cs_native; /* tests replace it */
static uint32_t join_gravq_cap;
#endif /* X4MP_RUST_JOIN_WORLD */
#ifndef X4MP_RUST_JOIN_WORLD /* in Rust: session/join/join_world/radar_units.rs */
static void join_capture_gravq(join_tables *t, unsigned char *w) {
    uint64_t global = 0;
    unsigned char *sentinel = NULL, *node;
    uint64_t size = 0;
    join_gravq_cap = 0;
    join_cap.gravq_busy = 0;
    if (join_read(X4P(JOIN_GRAVQ_QUEUE) + 8u, &global, 8)) {
        join_cap.gravq_global = (uint32_t)(global > 0xffffffffull ? 0xffffffffull : global);
    }
    if (!join_read(w + JOIN_GRAVQ_LIST, &sentinel, 8) || !sentinel) {
        return;
    }
    join_gravq_cs(w + AI_SCHED_W_READY_LOCK, 1);
    if (*(volatile unsigned char *)(w + AI_SCHED_W_READY) != 1 ||
        !join_read(w + JOIN_GRAVQ_LIST + 8u, &size, 8) || size > JOIN_GRAVQ_MAX ||
        !join_read(sentinel, &node, 8)) {
        ++join_cap.gravq_busy;
        join_gravq_cs(w + AI_SCHED_W_READY_LOCK, 0);
        return;
    }
    for (uint64_t i = 0; i < size && node && node != sentinel; i++) {
        uint64_t q[8], e[3] = {0};
        join_gravq_rec r;
        memset(&r, 0, sizeof(r));
        unsigned klass;
        if (!join_read(node, q, sizeof(q))) {
            ++join_cap.grav_fault;
            break;
        }
        r.index = (uint32_t)i;
        r.kind = (uint32_t)q[2];
        memcpy(&r.time, &q[5], 8);
        if (q[3] && !(r.portable = join_key(q[3], &klass))) {
            r.flags |= JOIN_GRAVQ_UNMAPPED;
        }
        if (q[4] && join_read((void *)(uintptr_t)q[4], e, sizeof(e)) && e[0] >= (uintptr_t)image &&
            X4R(e[0]) < JOIN_FLIGHT_IMAGE) {
            r.event = (uint32_t)(X4R(e[0]));
        }
        r.q[0] = e[1];
        r.q[1] = e[2];
        if (r.kind != 3u || (q[2] >> 32) || q[6] || q[7] || !q[3] || r.event != JOIN_GRAVQ_EVENT_VT || e[1] ||
            e[2]) {
            r.flags |= JOIN_GRAVQ_OTHER;
        }
        if (!JOIN_PUSH(t->gravq, t->ngravq, join_gravq_cap, r)) {
            ++join_cap.grav_fault;
            break;
        }
        node = (unsigned char *)(uintptr_t)q[0];
    }
    join_gravq_cs(w + AI_SCHED_W_READY_LOCK, 0);
}
#endif /* X4MP_RUST_JOIN_WORLD */
#ifndef X4MP_RUST_JOIN_WORLD /* in Rust: session/join/join_world/shapes_census.rs */
/* By index from 0, known flags, a source without a portable ID only with UNMAPPED. */
static int join_gravq_shape(const join_gravq_rec *g, uint32_t n) {
    for (uint32_t i = 0; i < n; i++) {
        const join_gravq_rec *r = &g[i];
        if (r->index != i || (r->flags & ~3u) || !r->portable != !!(r->flags & JOIN_GRAVQ_UNMAPPED)) {
            return 0;
        }
    }
    return 1;
}
#endif /* X4MP_RUST_JOIN_WORLD */
