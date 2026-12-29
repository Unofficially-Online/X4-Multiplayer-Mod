#ifndef X4MP_RUST_JOIN_WORLD
/* Join world part: the admission of version 11: GRAV and the radar, view, weapon and job sections in it.
 * Included by session/join/join_world.h only. */

/* ---- Version 11: GRAV, and the later radar, view, weapon and job sections ---- */

/* GRAV, GRAVC and GRAVS into the joiner, in boot phase 3 with the Gravidar thread idle. The joiner's load
 * built every active unit empty and passive units only as its scans reach their objects. A passive unit the
 * joiner lacks is made through X4's own call, as the session's scan made it (created). Under each unit's lock
 * its carried words, an active unit's times and its four contact lists (runtime IDs, sorted) are written.
 * Then the worker's active sources in the session's order and every field sector's deadline, the joiner's
 * deadline table too. Counted: applied, fixed, missing, kind, shape, contacts written, unmapped, buffers (a
 * list that needed a new one). join_admit_grav also admits the version 12 and 13 sections of the radar's
 * pass: see the comments inside. */
#define JOIN_GRAV_PASSIVE_NEW 0x10b2aa0u
/* in Rust: session/join/join_world/admit/grav.rs */
/* The session's Gravidar round-robin cursor into the joiner's thread slot
 * (determinism/scripts/radar/gravidar_round_robin.h), with ai_schedule's own expectation, so the frame and
 * the pass of T+1 start where the session's do. `listed`: the round's sectors by key; what this list has beside
 * them is left out of it. 1 set, -1 ai_schedule not armed or not admitted, 0 refused.
 */
static int join_ai_sched_set(uint64_t cursor, uint64_t count, const uint64_t *listed, unsigned nlisted) {
    unsigned char *w = ai_sched_worker;
    uint64_t now = 0, n = 0;
    int ok = 0;
    if (!ai_sched_armed || !ai_sched_admitted || !w || !ai_sched_slot) {
        return -1;
    }
    if (!ai_sched_leave_out(listed, nlisted)) {
        return 0;
    }
    EnterCriticalSection((CRITICAL_SECTION *)(w + AI_SCHED_W_READY_LOCK));
    if (*(volatile unsigned char *)(w + AI_SCHED_W_READY) == 1 && ai_sched_frame_ok() &&
        read_local((const void *)ai_sched_slot, &now, 8) && ai_sched_list(w, &n) && n == count &&
        cursor < count) {
        *ai_sched_slot = cursor;
        ok = 1;
    }
    LeaveCriticalSection((CRITICAL_SECTION *)(w + AI_SCHED_W_READY_LOCK));
    if (ok) {
        ai_sched_cursor = cursor;
        ai_sched_count = count;
#ifdef JW_PLANT_GA_CURSOR
        ai_sched_pending = 1;
#else
        ai_sched_pending = 0;
#endif
        ai_sched_latched = cursor != 0;
    }
    return ok;
}
/* in Rust: native_calls.rs */
static void *join_grav_passive_native(void *worker, void *object) {
    return ((void *(*)(void *, void *))(void *)(X4P(JOIN_GRAV_PASSIVE_NEW)))(worker, object);
}
typedef void *(*join_grav_passive_new_fn)(void *, void *);
#endif
#ifndef X4MP_RUST_JOIN_WORLD /* in Rust: session/join/join_world/state.rs */
static join_grav_passive_new_fn join_grav_passive_new = join_grav_passive_native; /* tests replace it */
static uint64_t join_grav_out[JOIN_GRAV_CONTACTS_MAX]; /* the admission's scratch (main thread) */
#endif /* X4MP_RUST_JOIN_WORLD */
#ifndef X4MP_RUST_JOIN_WORLD /* in Rust: session/join/join_world/admit/grav.rs */
/* n 8-byte entries into the vector at `at`: its own buffer when it has the room, else a new one of capacity
 * n. -1: no memory. */
static int join_grav_put(unsigned char *at, const uint64_t *data, uint32_t n, int *changed) {
    uintptr_t v[3];
    uint64_t have = 0, room = 0;
    int grew = 0;
    if (!join_flight_vector(at, 8u, v, &have, &room)) {
        return 0;
    }
    if (n > room) {
        unsigned char *p = join_flight_alloc((size_t)n * 8u);
        if (!p) {
            return -1;
        }
        v[0] = (uintptr_t)p;
        v[2] = v[0] + (uintptr_t)n * 8u;
        if (join_poke((uintptr_t)at, &v[0], 8)) {
            *changed = 1;
        }
        if (join_poke((uintptr_t)at + 16, &v[2], 8)) {
            *changed = 1;
        }
        grew = 1;
    }
    if (n && join_poke(v[0], data, (size_t)n * 8u)) {
        *changed = 1;
    }
    uintptr_t end = v[0] + (uintptr_t)n * 8u;
    if (join_poke((uintptr_t)at + 8, &end, 8)) {
        *changed = 1;
    }
    return grew ? 2 : 1;
}
/* The session's choice into the joiner's gun: the target its controller chose last, with a reference as X4 takes
 * one, or its aim point. */
static void join_admit_gun(const join_attk_rec *r, unsigned char *weapon, const join_tables *mine) {
    join_attk_rec own;
    unsigned char *slot = NULL, *target = NULL;
    const int chosen = r->pad == JOIN_ATTK_TARGET;
    if (!join_gun_read(weapon, &own, &slot) || own.pad != r->pad ||
        (chosen && r->attacker && !(target = join_object(join_runtime_of(mine, r->attacker))))) {
        join_gun_target_missing += (unsigned)chosen;
        join_gun_aim_missing += (unsigned)!chosen;
    } else if (chosen) {
        join_gun_target += (unsigned)join_view_parent_set(slot, target);
    } else {
        join_gun_aim += (unsigned)join_poke((uintptr_t)slot, r->times, 16);
    }
}
/* The joiner's own lists of who shot at a player lately start over: a time that is past counts as no entry (X4
 * takes such nodes out itself). */
static void join_noticed_forget(const join_tables *mine) {
    const double past = -1.0;
    for (uint32_t i = 0; i < mine->nids; i++) {
        uint64_t count;
        unsigned char *node = join_noticed_first(join_noticed_map(join_object(mine->ids[i].runtime)), &count);
        for (; count && node; count--, node = join_evq_next(node)) {
            (void)join_poke((uintptr_t)(node + JOIN_NOTICED_KEY + 8), &past, 8);
        }
    }
}
/* A shooter of the session's list into the same player's here. */
static void join_admit_noticed(const join_attk_rec *r, const join_tables *mine) {
    const uint64_t shooter = join_runtime_of(mine, r->portable);
    unsigned char *map = join_noticed_map(join_object(join_runtime_of(mine, r->attacker))), *node = NULL;
    uint64_t key = 0;
    if (!map || !shooter || !join_read(map + 8, &node, 8)) {
        ++join_noticed_missing;
        return;
    }
    for (unsigned guard = 0;
         guard < 64u && node && join_read(node + JOIN_NOTICED_KEY, &key, 8) && key != shooter; guard++) {
        if (!join_read(node + (shooter < key ? 8u : 0x10u), &node, 8)) {
            ++join_noticed_missing;
            return;
        }
    }
    if (node && key == shooter) {
        (void)join_poke((uintptr_t)(node + JOIN_NOTICED_KEY + 8), &r->times[0], 8);
    } else {
        join_noticed_add(map, shooter, r->times[0]);
    }
    /* A player on foot whose list was never cleaned loses it at its next Move (0x7113e0): past counts as cleaned. */
    double cleaned = 0.0;
    if (join_read(map + JOIN_NOTICED_CLEANED, &cleaned, 8) && cleaned < 0.0) {
        const double start = 0.0;
        (void)join_poke((uintptr_t)(map + JOIN_NOTICED_CLEANED), &start, 8);
    }
    ++join_noticed_written;
}
/* A gun here goes on from these barrels, says that it aims only if it has not yet, and turns its joints back if the
 * session's does. */
static void join_barrel_put(unsigned char *weapon, const uint64_t *times) {
    const unsigned char aims = (times[2] & JOIN_GUN_AIMS) != 0, there = !(times[2] & JOIN_GUN_TURNS);
    unsigned char *const in_place = join_gun_in_place(weapon);
    (void)join_poke((uintptr_t)(weapon + JOIN_GUN_BARREL), times, 16);
    (void)join_poke((uintptr_t)(weapon + JOIN_GUN_AIMING), &aims, 1);
    if (in_place) {
        (void)join_poke((uintptr_t)in_place, &there, 1);
    }
}
/* The joiner's guns start over: a row is there only for a gun that has fired, aims or turns back. */
static void join_barrel_forget(const join_tables *mine) {
    static const uint64_t none[3] = {0, 0, 0};
    for (uint32_t i = 0; i < mine->nids; i++) {
        unsigned char *weapon = join_object(mine->ids[i].runtime);
        join_attk_rec own;
        if (join_barrel_read(weapon, &own)) {
            join_barrel_put(weapon, none);
        }
    }
}
/* A gun the host has no row for is cold there and fires at nothing: one that began to fire while the joiner
 * loaded stops. Since when it is cold may stay as it is, X4 does not ask it of a cold gun. */
static void join_gun_heat_forget(const join_tables *s, const join_tables *mine) {
    static const uint32_t cold = 0;
    static const uint64_t never = JOIN_GUN_NEVER;
    static const unsigned char still = 0;
    for (uint32_t i = 0; i < mine->nids; i++) {
        unsigned char *weapon = join_object(mine->ids[i].runtime), *heat;
        join_attk_rec own;
        uint32_t low = 0, high = s->nattk;
        if (!join_gun_heat_read(weapon, &own, &heat) || (!own.times[2] && own.times[1] == JOIN_GUN_NEVER)) {
            continue;
        }
        own.portable = mine->ids[i].portable;
        while (low < high) { /* the rows rise by portable ID, kind and attacker (package_read.h) */
            const uint32_t mid = low + (high - low) / 2u;
            if (join_attk_cmp(&s->attk[mid], &own) < 0) {
                low = mid + 1u;
            } else {
                high = mid;
            }
        }
        if (low < s->nattk && !join_attk_cmp(&s->attk[low], &own)) {
            continue;
        }
        (void)join_poke((uintptr_t)(heat + X4_OFF_WEAPON_HEAT_VALUE), &cold, 4);
        (void)join_poke((uintptr_t)(heat + X4_OFF_WEAPON_HEAT_UNTIL), &never, 8);
        (void)join_poke((uintptr_t)(weapon + X4_OFF_WEAPON_FIRES), &still, 1);
        (void)join_poke((uintptr_t)(weapon + X4_OFF_WEAPON_FIRES_MARK), &still, 1);
        ++join_guns.heat.cooled;
    }
}
/* GRAV and the later sections of the radar's pass into the joiner, in the order the comments inside name. */
static int join_admit_grav(const join_tables *s, const join_tables *mine) {
    unsigned rows = 0;
    unsigned char *w = join_grav_worker();
    uint32_t at = 0;
    if (!w) {
        if (s->ngrav || s->ngravs) {
            ++join_rx.grav_shape;
            join_world_row(&rows, "grav side=joiner why=worker");
        }
        return 1;
    }
    for (uint32_t i = 0; i < s->ngrav; i++) {
        const join_grav_rec *r = &s->grav[i];
        const join_gravc_rec *c = s->gravc + at;
        uint32_t total = 0;
        for (unsigned l = 0; l < JOIN_GRAV_LISTS; l++) {
            total += r->count[l];
        }
        at += total;
        if (r->flags & JOIN_GRAV_UNCARRIED) {
            ++join_rx.grav_shape;
            join_world_row(&rows, "grav side=session id=%016llx why=uncarried",
                           (unsigned long long)r->portable);
            continue;
        }
        uint64_t runtime = join_runtime_of(mine, r->portable);
        unsigned char *object = join_object(runtime), *unit = NULL;
        uintptr_t vtable = 0;
        if (!object) {
            ++join_rx.grav_missing;
            join_world_row(&rows, "grav side=session id=%016llx why=missing",
                           (unsigned long long)r->portable);
            continue;
        }
        unsigned char *lock = w + 0x88 + (runtime & 255u) * 0x28;
        join_grav_lock(lock, 1);
        unit = join_grav_lookup(w, runtime);
        join_grav_lock(lock, 0);
        if (!unit && r->kind == JOIN_GRAV_PASSIVE_VT) {
            unit = join_grav_passive_new(w, object); /* takes the bucket lock itself */
            if (unit) {
                ++join_rx.grav_created;
            }
        }
        if (!unit) {
            ++join_rx.grav_missing;
            join_world_row(&rows, "grav side=joiner id=%016llx why=no_unit", (unsigned long long)r->portable);
            continue;
        }
        if (!join_read(unit, &vtable, 8) || vtable != (uintptr_t)X4P(r->kind)) {
            ++join_rx.grav_kind;
            join_world_row(&rows, "grav side=joiner id=%016llx why=kind kind=%x/%llx",
                           (unsigned long long)r->portable, r->kind,
                           (unsigned long long)(vtable >= (uintptr_t)image ? X4R(vtable) : 0));
            continue;
        }
        int changed = 0, bad = 0;
        join_grav_lock(unit + 0x18, 1);
        if (join_poke((uintptr_t)unit + 0x40, r->unit + 0x40, 0x10)) {
            changed = 1;
        }
        /* the live and player view states: the radar posts enter and leave events where they differ */
        if (join_poke((uintptr_t)unit + 0x50, r->unit + 0x50, 0x10)) {
            changed = 1;
        }
        if (join_poke((uintptr_t)unit + 0x60, r->unit + 0x60, 0x08)) {
            changed = 1;
        }
        { /* +0x10: the player view's viewer, by portable ID (0: none, or unmapped on the saver) */
            uint64_t key = 0, viewer = 0;
#ifdef JW_PLANT_GA_VIEWER
            key = 0;
#else
            memcpy(&key, r->unit + 0x10, 8);
#endif
            if (key && (viewer = join_runtime_of(mine, key)) != 0 &&
                join_poke((uintptr_t)unit + 0x10, &viewer, 8)) {
                changed = 1;
            }
        }
        if (r->flags & JOIN_GRAV_ACTIVE) {
            if (join_poke((uintptr_t)unit + 0xa8, r->unit + 0xa8, 0x20)) {
                changed = 1;
            }
            uint32_t k = 0;
            for (unsigned l = 0; l < JOIN_GRAV_LISTS && !bad; l++) {
                unsigned char *list = NULL;
                uint32_t n = 0;
                if (l < 2) {
                    list = unit + 0x68 + l * 0x18;
                } else if (!join_read(unit + 0x98 + (l - 2) * 8u, &list, 8)) {
                    list = NULL;
                }
                for (uint32_t q = 0; q < r->count[l]; q++, k++) {
                    uint64_t id;
                    /* a destroyed contact the next scan removes: its ID, no component here either */
                    if (c[k].flags & JOIN_GRAVC_DEAD) {
                        id = c[k].contact;
                        if (!join_grav_dead_on || join_object(id)) {
                            ++join_rx.grav_unmapped;
                            continue;
                        }
#ifdef JW_PLANT_GA_DEAD
                        join_rx.grav_dead += 2;
#else
                        ++join_rx.grav_dead;
#endif
                    } else {
                        id = c[k].contact ? join_runtime_of(mine, c[k].contact) : 0;
                        if (!id || !join_object(id)) {
                            ++join_rx.grav_unmapped;
                            continue;
                        }
                    }
                    join_grav_out[n++] = id;
                }
                if (!list) {
                    if (n) {
                        bad = 1;
                    }
                    continue;
                }
                if (n > 1) {
                    qsort(join_grav_out, n, 8u, join_u64_cmp);
                }
                int put = join_grav_put(list, join_grav_out, n, &changed);
                if (put <= 0) {
                    bad = 1;
                } else {
                    join_rx.grav_contacts += n;
                    if (put == 2) {
#ifdef JW_PLANT_GA_BUFFER
                        join_rx.grav_buffers += 2;
#else
                        ++join_rx.grav_buffers;
#endif
                    }
                }
            }
        }
        join_grav_lock(unit + 0x18, 0);
        if (bad) {
            ++join_rx.grav_shape;
            join_world_row(&rows, "grav side=joiner id=%016llx why=list", (unsigned long long)r->portable);
            continue;
        }
        ++join_rx.grav_applied;
        if (changed) {
            ++join_rx.grav_fixed;
        }
    }
    { /* the active sources, in the session's order (components of this process) */
        for (unsigned kind = 0; kind < 2; kind++) {
            uint32_t n = 0;
            for (uint32_t i = 0; i < s->ngravs; i++) {
                const join_gravs_rec *r = &s->gravs[i];
                if (r->kind != kind) {
                    continue;
                }
                unsigned char *object = r->portable ? join_object(join_runtime_of(mine, r->portable)) : NULL;
                if (!object) {
                    ++join_rx.gravs_missing;
                    continue;
                }
#ifdef JW_PLANT_GA_SOURCE
                join_grav_out[n++] = r->portable;
#else
                join_grav_out[n++] = (uint64_t)(uintptr_t)object;
#endif
                if (n == JOIN_GRAV_CONTACTS_MAX) {
                    break;
                }
            }
            int changed = 0, put = join_grav_put(w + 0x48 + kind * 0x18, join_grav_out, n, &changed);
            if (put <= 0) {
                ++join_rx.grav_shape;
                join_world_row(&rows, "gravs side=joiner kind=%u why=list", kind);
            } else {
                ++join_rx.gravs_lists;
            }
        }
    }
    for (uint32_t i = 0; i < s->ngravs; i++) { /* the field sectors */
        const join_gravs_rec *r = &s->gravs[i];
        if (r->kind != JOIN_GRAVS_SECTOR || !r->portable) {
            continue;
        }
        uint64_t runtime = join_runtime_of(mine, r->portable);
        unsigned char *sector = join_object(runtime);
        uintptr_t vtable = 0;
        if (!sector || !join_read(sector, &vtable, 8) || vtable != (uintptr_t)X4P(JOIN_GRAV_SECTOR_VT)) {
            ++join_rx.gravs_missing;
            join_world_row(&rows, "gravs side=joiner sector=%016llx why=missing",
                           (unsigned long long)r->portable);
            continue;
        }
#ifdef JW_PLANT_GA_SECTOR
        (void)sector;
#else
        (void)join_poke((uintptr_t)sector + 0x448, &r->value, 8);
#endif
        if ((r->flags & JOIN_GRAVS_SEEN) && gdl_armed && gdl_first_move(runtime) < 0) {
            ++join_rx.grav_shape;
            join_world_row(&rows, "gravs side=joiner sector=%016llx why=gdl_full",
                           (unsigned long long)r->portable);
            continue;
        }
        ++join_rx.gravs_sectors;
    }
    join_rx.gravs_cursor = 2;
    for (uint32_t i = 0; i < s->ngravs; i++) {
        const join_gravs_rec *r = &s->gravs[i];
        if (r->kind != JOIN_GRAVS_CURSOR) {
            continue;
        }
        uint32_t listed = 0; /* the sectors of its round stand behind it */
        while (i + 1u + listed < s->ngravs && listed < JOIN_GRAV_CONTACTS_MAX) {
            join_grav_out[listed] = r[1 + listed].portable;
            ++listed;
        }
        int set = join_ai_sched_set(r->value, r->index, join_grav_out, listed);
        join_rx.gravs_cursor = set > 0 ? 1u : set < 0 ? 2u : 3u;
        if (!set) {
            ++join_rx.grav_shape;
            join_world_row(&rows, "gravs side=joiner why=cursor value=%llu count=%u joiner_count=%llu",
                           (unsigned long long)r->value, r->index, (unsigned long long)ai_sched_count);
        }
    }
    join_gravn_kept = 0;
    /* version 12: every zone group's neighbour list as the session's, in this process's indices */
    if (s->version >= 12 && s->ngravn) {
        uintptr_t v[2];
        join_grav_lock(w + 0x6890, 1);
        if (join_read(w + 0x68b8, v, sizeof(v)) && v[1] >= v[0] && !((v[1] - v[0]) & 31u)) {
            for (uintptr_t p = v[0]; p < v[1]; p += 32) {
                unsigned char *sector = NULL;
                uintptr_t begin = 0;
                uint64_t n = 0, skey;
                if (!join_gravn_groups(p, &sector, &begin, &n) || !(skey = join_gravn_key(sector)) ||
                    n > JOIN_GRAV_CONTACTS_MAX) {
                    continue;
                }
                uint32_t lo = 0;
                while (lo < s->ngravn && s->gravn[lo].sector < skey) {
                    ++lo;
                }
                if (lo == s->ngravn || s->gravn[lo].sector != skey) {
                    continue;
                }
                uint32_t hi = lo;
                while (hi < s->ngravn && s->gravn[hi].sector == skey) {
                    ++hi;
                }
                /* GRAVN extra: the joiner's groups of this sector the session has no record of, with their
                 * own neighbour lists. A zone without a key is one of them: the session has it too, without a
                 * record (a region cell's zone, see created_session_unkeyed). */
                static uint64_t xidx[JOIN_GRAVN_EXTRA_MAX], xlist[JOIN_GRAVN_EXTRA_MAX][64];
                static uint32_t xn[JOIN_GRAVN_EXTRA_MAX];
                uint32_t nx = 0;
                for (uint64_t i = 0; join_gravn_extra_on && i < n && nx < JOIN_GRAVN_EXTRA_MAX; i++) {
                    unsigned char *zone = NULL;
                    uintptr_t nb[3];
                    if (!join_read((void *)(begin + i * JOIN_GRAVN_GROUP), &zone, 8) || !zone) {
                        continue;
                    }
                    const uint64_t zkey = join_gravn_key(zone);
                    uint32_t a = lo;
                    while (a < hi && s->gravn[a].zone < zkey) {
                        ++a;
                    }
                    if (zkey && a < hi && s->gravn[a].zone == zkey) {
                        continue;
                    }
                    if (!join_read((void *)(begin + i * JOIN_GRAVN_GROUP + 0x38), nb, 24) || nb[1] < nb[0] ||
                        ((nb[1] - nb[0]) & 7u) || (nb[1] - nb[0]) / 8u > 64u) {
                        continue;
                    }
                    xn[nx] = (uint32_t)((nb[1] - nb[0]) / 8u);
                    if (xn[nx] && !join_read((void *)nb[0], xlist[nx], (size_t)xn[nx] * 8u)) {
                        continue;
                    }
                    xidx[nx++] = i;
                }
                for (uint64_t i = 0; i < n; i++) {
                    unsigned char *zone = NULL;
                    uint64_t zkey;
                    if (!join_read((void *)(begin + i * JOIN_GRAVN_GROUP), &zone, 8) ||
                        !(zkey = join_gravn_key(zone))) {
                        continue;
                    }
                    uint32_t a = lo;
                    while (a < hi && s->gravn[a].zone < zkey) {
                        ++a;
                    }
                    if (a == hi || s->gravn[a].zone != zkey) {
                        ++join_rx.gravn_missing;
                        join_world_row(&rows, "gravn side=joiner sector=%016llx zone=%016llx why=extra",
                                       (unsigned long long)skey, (unsigned long long)zkey);
                        continue;
                    }
                    uint32_t m = 0;
                    for (; a < hi && s->gravn[a].zone == zkey; a++) {
                        if (s->gravn[a].flags & JOIN_GRAVN_NONE) {
                            continue;
                        }
                        uint64_t j = 0;
                        for (; j < n; j++) {
                            unsigned char *nz = NULL;
                            if (join_read((void *)(begin + j * JOIN_GRAVN_GROUP), &nz, 8) &&
                                join_gravn_key(nz) == s->gravn[a].neighbour) {
                                break;
                            }
                        }
                        if (j == n) {
                            ++join_rx.gravn_unfound;
                            continue;
                        }
                        join_grav_out[m++] = j;
                    }
                    for (uint32_t x = 0; x < nx; x++) {
                        /* GRAVN extra: this group is in an extra group's list */
                        for (uint32_t q = 0; q < xn[x]; q++) {
                            if (xlist[x][q] != i) {
                                continue;
                            }
                            int dup = 0;
                            for (uint32_t r = 0; r < m; r++) {
                                dup |= join_grav_out[r] == xidx[x];
                            }
                            if (!dup && m < 64u) {
                                join_grav_out[m++] = xidx[x];
#ifdef JW_PLANT_GA_EXTRA
                                join_gravn_kept += 2;
#else
                                ++join_gravn_kept;
#endif
                            }
                        }
                    }
                    if (m > 1) {
                        qsort(join_grav_out, m, 8u, join_u64_cmp);
                    }
                    { /* compare with the group's own list as a set before writing */
                        uintptr_t nb[3];
                        uint64_t own[64];
                        uint32_t on = 0;
                        int same = 0;
                        if (join_read((void *)(begin + i * JOIN_GRAVN_GROUP + 0x38), nb, 24) &&
                            nb[1] >= nb[0] && (nb[1] - nb[0]) / 8u == m && m <= 64) {
                            on = m;
                            if (!m || join_read((void *)nb[0], own, (size_t)m * 8u)) {
                                if (on > 1) {
                                    qsort(own, on, 8u, join_u64_cmp);
                                }
                                same = !memcmp(own, join_grav_out, (size_t)m * 8u);
                            }
                        }
                        ++join_rx.gravn_groups;
                        if (same) {
                            continue;
                        }
                    }
                    int changed = 0,
                        put = join_grav_put((unsigned char *)(begin + i * JOIN_GRAVN_GROUP + 0x38),
                                            join_grav_out, m, &changed);
                    if (put <= 0) {
                        ++join_rx.grav_shape;
                        join_world_row(&rows, "gravn side=joiner zone=%016llx why=list",
                                       (unsigned long long)zkey);
                    } else {
#ifdef JW_PLANT_GA_GROUP
                        join_rx.gravn_fixed += 2;
#else
                        ++join_rx.gravn_fixed;
#endif
                    }
                }
            }
        }
        join_grav_lock(w + 0x6890, 0);
    }
    if (s->version >= 13) {
        join_gravp_settled_build(s, mine); /* version 13: the settled poses to restore after T+1 and T+2 */
    }
    /* version 13: the zone-held objects' settled poses, both views */
    for (uint32_t i = 0; s->version >= 13 && i < s->nviewp; i++) {
        unsigned char *object = join_object(join_runtime_of(mine, s->viewp[i].portable));
        if (!object) {
            ++join_rx.viewp_missing;
            continue;
        }
        for (uint32_t v = 0; v < 2u; v++) {
            unsigned char *pose = NULL, own[0x40];
            if (!join_read(object + JOIN_VIEW_SLOTS + (size_t)v * 0x80u + JOIN_VIEW_POSE, &pose, 8) ||
                !pose || !join_read(pose, own, sizeof(own))) {
                ++join_rx.viewp_missing;
                continue;
            }
            if (!memcmp(own, s->viewp[i].pose, sizeof(own))) {
                ++join_rx.viewp_equal;
            } else if (join_poke((uintptr_t)pose, s->viewp[i].pose, 0x40)) {
#ifdef JW_PLANT_GA_VIEWP
                join_rx.viewp_written += 2;
#else
                ++join_rx.viewp_written;
#endif
            }
        }
    }
    if (s->version >= 13) {
        join_admit_viewm(s, mine); /* VIEWM: the published motion beside those poses */
    }
    join_shoot_far_written = 0;
    join_gun_target = join_gun_target_missing = join_gun_aim = join_gun_aim_missing = 0;
    join_noticed_written = join_noticed_missing = join_barrel_written = join_barrel_missing = 0;
    memset(&join_guns, 0, sizeof(join_guns));
    if (s->version >= 13) {
        join_noticed_forget(mine);
        join_barrel_forget(mine);
        join_gun_heat_forget(s, mine);
        join_missiles_count(mine);
    }
    /* version 13: the weapons' shot state and their controllers' */
    for (uint32_t i = 0; s->version >= 13 && i < s->nshoot; i++) {
        const join_shoot_rec *r = &s->shoot[i];
        join_shoot_rec own;
        const uint64_t runtime = join_runtime_of(mine, r->portable);
        unsigned char *weapon = join_object(runtime), *ctl = NULL;
        if (!weapon || !join_shoot_read(weapon, &own, &ctl)) {
            ++join_rx.shoot_missing;
            continue;
        }
        const int time_kind = join_shoot_time_kind(
                own.lastshot, r->lastshot); /* the same shot's time, the save's four decimals of it */
        if (time_kind == 1) {
            if (join_poke((uintptr_t)(weapon + JOIN_SHOOT_LASTSHOT), &r->lastshot, 8)) {
                ++join_rx.shoot_time;
            }
        } else if (time_kind == 2) {
            ++join_rx.shoot_far;
            if (join_shoot_far_on && join_poke((uintptr_t)(weapon + JOIN_SHOOT_LASTSHOT), &r->lastshot, 8)) {
                ++join_shoot_far_written;
            }
        }
        if (!r->has_ctl) {
            continue;
        }
        if (!ctl) {
            ++join_rx.shoot_missing;
            const __typeof__(*join_shoot_late) e = {runtime, r->ctl_vt};
            (void)JOIN_PUSH(join_shoot_late, join_shoot_nlate, join_shoot_latecap, e);
            continue;
        }
        if (own.ctl_vt != r->ctl_vt) {
            ++join_rx.shoot_class;
            continue;
        }
        own.portable = r->portable;
        own.lastshot = r->lastshot;
        if (!memcmp(&own, r, sizeof(own))) {
            ++join_rx.shoot_equal;
            continue;
        }
        int changed = join_poke((uintptr_t)(weapon + JOIN_SHOOT_WFLAGS), r->wflags,
                                3); /* each field on its own: join_poke is 0 when equal */
        changed |= join_poke((uintptr_t)(ctl + JOIN_SHOOT_AIM), r->aim, sizeof(r->aim));
        changed |= join_poke((uintptr_t)(ctl + JOIN_SHOOT_CFLAGS), r->cflags, 2);
        changed |= join_poke((uintptr_t)(ctl + JOIN_SHOOT_TOL), &r->tol, 4);
        for (unsigned k = 0; k < 5u; k++) {
            changed |= join_poke((uintptr_t)(ctl + join_shoot_ctl_off[k]), &r->ctl[k], 8);
        }
        if (changed) {
#ifdef JW_PLANT_GA_SHOOT
            join_rx.shoot_written += 2;
#else
            ++join_rx.shoot_written;
#endif
        } else {
            ++join_rx.shoot_equal;
        }
    }
    if (s->version >= 13) {
        join_admit_jobs(s); /* version 13: the jobs' state +0x48 */
    }
    if (s->version >= 13) {
        join_admit_jobg(s); /* the jobs' own generator words (opt-in) */
    }
    /* version 13: the navigation controllers' cached transform and velocity */
    for (uint32_t i = 0; s->version >= 13 && i < s->nnavc; i++) {
        const join_navc_rec *r = &s->navc[i];
        unsigned char *c = join_navc_controller(join_object(join_runtime_of(mine, r->portable)));
        if (!c) {
            ++join_rx.navc_missing;
            continue;
        }
        if (join_poke((uintptr_t)(c + JOIN_NAVC_CACHE), r->cache, sizeof(r->cache))) {
#ifdef JW_PLANT_GA_NAVC
            join_rx.navc_written += 2;
#else
            ++join_rx.navc_written;
#endif
        } else {
            ++join_rx.navc_equal;
        }
    }
    /* version 13: the view cache specification entries, per component */
    for (uint32_t i = 0; s->version >= 13 && i < s->nspec;) {
        const uint64_t portable = s->spec[i].portable;
        uint32_t end = i;
        while (end < s->nspec && s->spec[end].portable == portable) {
            ++end;
        }
        join_spec_entry e[JOIN_SPEC_MAX];
        unsigned char *at = NULL;
        int used[JOIN_SPEC_MAX] = {0};
        unsigned char *object = join_object(join_runtime_of(mine, portable));
        int n = join_spec_read(object, e, &at);
        /* an entry the joiner lacks: an attention handler the direct ATTN write skipped */
        if (n >= 0 && join_spec_engine(object)) {
            int added = 0;
            for (uint32_t k = i; k < end; k++) {
                const join_spec_rec *r = &s->spec[k];
                int m = 0;
                while (m < n && e[m].kind != r->kind) {
                    ++m;
                }
                if (m < n || r->interval || r->kind == 7u) {
                    continue; /* only without a random phase, never the one-shot kind 7 */
                }
                join_spec_add(object, r);
                ++join_rx.spec_added;
                added = 1;
            }
            if (added) {
                n = join_spec_read(object, e, &at); /* the list may have grown into the heap */
            }
        }
        for (uint32_t k = i; k < end; k++) {
            const join_spec_rec *r = &s->spec[k];
            int m = 0;
            while (m < n && e[m].kind != r->kind) {
                ++m;
            }
            if (n <= 0 || m >= n) {
                ++join_rx.spec_missing;
                continue;
            }
#ifdef JW_PLANT_GA_SPEC
            used[m] = 0;
#else
            used[m] = 1;
#endif
            const join_spec_entry want = {r->kind, r->flags, r->klass, r->trunc, r->interval, r->last};
            if (e[m].flags != r->flags || e[m].klass != r->klass || e[m].interval != r->interval) {
                ++join_rx.spec_conflict;
            }
            if (join_poke((uintptr_t)(at + (size_t)m * sizeof(join_spec_entry)), &want, sizeof(want))) {
                ++join_rx.spec_written;
            } else {
                ++join_rx.spec_equal;
            }
        }
        for (int m = 0; m < n; m++) {
            if (!used[m]) {
                ++join_rx.spec_extra;
            }
        }
        i = end;
    }
    /* version 13: the live flags the session holds from an earlier setup */
    for (uint32_t i = 0; s->version >= 13 && i < s->nlivef; i++) {
        const join_livef_rec *r = &s->livef[i];
        uint32_t fresh = 0, live = 0;
        unsigned char *object = join_object(join_runtime_of(mine, r->portable));
        if (!join_livef_read(object, &fresh, &live)) {
            ++join_rx.livef_missing;
            continue;
        }
#ifdef JW_PLANT_GA_LIVE
        const uint32_t want = live | r->set;
#else
        const uint32_t want = (live | r->set) & ~r->clear;
#endif
        if (want == live) {
            ++join_rx.livef_equal;
        } else if (join_poke((uintptr_t)(object + JOIN_LIVEF_FLAGS), &want, 4)) {
            ++join_rx.livef_written;
        }
    }
    /* version 13: the attack throttles at full precision */
    for (uint32_t i = 0; s->version >= 13 && i < s->nattk; i++) {
        const join_attk_rec *r = &s->attk[i];
        join_attk_rec own;
        if (r->pad == JOIN_ATTK_NOTICED) {
            join_admit_noticed(r, mine);
            continue;
        }
        unsigned char *object = join_object(join_runtime_of(mine, r->portable));
        if (r->pad == JOIN_ATTK_EVASION) { /* the guns' aim at a ship under fire follows it */
            const uint32_t value = (uint32_t)r->times[1];
            if (!join_evade_read(object, &own)) {
                ++join_rx.attk_missing;
            } else if (join_poke((uintptr_t)(object + JOIN_EVADE_AT), &r->times[0], 8) |
                       join_poke((uintptr_t)(object + JOIN_EVADE_VALUE), &value, 4)) {
                ++join_rx.attk_written;
            } else {
                ++join_rx.attk_equal;
            }
            continue;
        }
        if (r->pad == JOIN_ATTK_TARGET || r->pad == JOIN_ATTK_AIM) {
            join_admit_gun(r, object, mine);
            continue;
        }
        if (r->pad == JOIN_ATTK_MISSILES) {
            join_admit_missiles(r, object);
            continue;
        }
        if (r->pad == JOIN_ATTK_LOAD) {
            join_admit_gun_load(r, object);
            continue;
        }
        if (r->pad == JOIN_ATTK_HEAT) {
            join_admit_gun_heat(r, object);
            continue;
        }
        if (r->pad == JOIN_ATTK_BARREL) {
            if (join_barrel_read(object, &own)) {
                join_barrel_put(object, r->times);
                ++join_barrel_written;
            } else {
                ++join_barrel_missing;
            }
            continue;
        }
        if (!join_attk_read(object, &own)) {
            ++join_rx.attk_missing;
            continue;
        }
        if (own.attacker != r->attacker || own.method != r->method) {
            ++join_rx.attk_conflict;
            continue;
        }
        int changed = 0, beyond = 0;
        for (unsigned k = 0; k < 3u; k++) {
            if (own.times[k] == r->times[k]) {
                continue;
            }
            if (!join_save_rounded(own.times[k], r->times[k])) {
                beyond = 1;
                continue;
            }
            changed |= join_poke((uintptr_t)(object + JOIN_ATTK_TIMES + 8u * k), &r->times[k], 8);
        }
        if (beyond) {
#ifdef JW_PLANT_GA_ATTK
            join_rx.attk_far += 2;
#else
            ++join_rx.attk_far;
#endif
        }
        if (changed) {
            ++join_rx.attk_written;
        } else if (!beyond) {
            ++join_rx.attk_equal;
        }
    }
    /* version 12: the published poses, both views relative to this process's current one */
    if (s->version >= 12 && s->ngravp) {
        const uint32_t cur = join_view_index();
        for (uint32_t i = 0; i < s->ngravp; i++) {
            const join_gravp_rec *r = &s->gravp[i];
            unsigned char *object = join_object(join_runtime_of(mine, r->portable)), *pose = NULL;
            if (!object) {
                ++join_rx.gravp_missing;
                continue;
            }
            if (!join_read(object + JOIN_VIEW_SLOTS + (size_t)(cur ^ r->rel) * 0x80u + JOIN_VIEW_POSE, &pose,
                           8)) {
                ++join_rx.gravp_missing;
                continue;
            }
            if (!(r->flags & JOIN_GRAVP_PRESENT)) {
                if (pose) {
                    ++join_rx.gravp_extra;
                }
                continue;
            }
            if (!pose) {
                ++join_rx.gravp_absent;
                continue;
            }
            unsigned char own[0x40];
            if (join_read(pose, own, sizeof(own)) && !memcmp(own, r->pose, sizeof(own))) {
                ++join_rx.gravp_equal;
                continue;
            }
            if (join_poke((uintptr_t)pose, r->pose, sizeof(r->pose))) {
#ifdef JW_PLANT_GA_POSE
                join_rx.gravp_fixed += 2;
#else
                ++join_rx.gravp_fixed;
#endif
            }
        }
    }
    /* version 12: the session's pending has_scanned posts, appended to this worker's list in order */
    if (s->version >= 12 && s->ngravq) {
        unsigned char *sentinel = NULL;
        uint64_t size = 0;
        join_gravq_cs(w + AI_SCHED_W_READY_LOCK, 1);
        if (*(volatile unsigned char *)(w + AI_SCHED_W_READY) != 1 ||
            !join_read(w + JOIN_GRAVQ_LIST, &sentinel, 8) || !sentinel ||
            !join_read(w + JOIN_GRAVQ_LIST + 8u, &size, 8)) {
            ++join_rx.gravq_busy;
            join_world_row(&rows, "gravq side=joiner why=busy");
        } else {
            join_rx.gravq_had = size;
            for (uint32_t i = 0; i < s->ngravq; i++) {
                const join_gravq_rec *r = &s->gravq[i];
                if (r->flags & JOIN_GRAVQ_OTHER) {
                    ++join_rx.gravq_other;
                    continue;
                }
                const uint64_t runtime = join_runtime_of(mine, r->portable);
                if (!runtime || !join_object(runtime)) {
                    ++join_rx.gravq_unmapped;
                    continue;
                }
                uint64_t *event = (uint64_t *)join_flight_alloc(0x18),
                         *node = event ? (uint64_t *)join_flight_alloc(0x40) : NULL;
                if (!node) {
                    ++join_rx.gravq_alloc;
                    break;
                } /* an event without its node stays allocated (counted, strict refuses) */
                event[0] = (uintptr_t)X4P(JOIN_GRAVQ_EVENT_VT);
                event[1] = event[2] = 0;
                uint64_t *tail = *(uint64_t **)(sentinel + 8);
                memset(node, 0, 0x40);
                node[0] = (uintptr_t)sentinel;
                node[1] = (uintptr_t)tail;
                node[2] = 3u;
                node[3] = runtime;
                node[4] = (uintptr_t)event;
#ifdef JW_PLANT_GA_QUEUE
                node[5] = 0;
#else
                node[5] = r->time;
#endif
                *(uint64_t **)(sentinel + 8) = node;
                tail[0] = (uintptr_t)node;
                ++size;
                ++join_rx.gravq_posted;
            }
            *(uint64_t *)(w + JOIN_GRAVQ_LIST + 8u) = size;
        }
        join_gravq_cs(w + AI_SCHED_W_READY_LOCK, 0);
    }
    return 1;
}
#endif /* X4MP_RUST_JOIN_WORLD */
