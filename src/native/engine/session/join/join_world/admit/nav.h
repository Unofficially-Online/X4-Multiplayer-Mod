#ifndef X4MP_RUST_JOIN_WORLD
/* Join world part: the admission of version 3: the shared writer and NAV. Included by
 * session/join/join_world.h only. */

/* ---- Version 3: the writer every section uses ---- */

/* the Rust reaches it through an import */
static int join_unmapped_has(uint64_t runtime); /* session/join/join.h: the import's unmapped set */
/* in Rust: session/join/join_world/admit/highways_navigation.rs */
static int join_u64_cmp(const void *a, const void *b) {
    uint64_t x = *(const uint64_t *)a, y = *(const uint64_t *)b;
    return x < y ? -1 : x > y;
}
/* in Rust: session/join/join_world/c_api.rs (poke_bytes) */
/* Write n bytes at a live address when they differ; 1 written. */
static int join_poke(uintptr_t at, const void *want, size_t n) {
    if (!memcmp((const void *)at, want, n)) {
        return 0;
    }
    memcpy((void *)at, want, n);
    return 1;
}

/* ---- NAV on the joiner ---- */

/* NAV's field groups, counted per record that needed them (JOIN_STATUS nav_fields, in this order). */
enum {
    JOIN_NAVF_CURSOR,
    JOIN_NAVF_REFRESH,
    JOIN_NAVF_PARAMS,
    JOIN_NAVF_PROBE,
    JOIN_NAVF_VECTORS,
    JOIN_NAVF_REFS,
    JOIN_NAVF_MODE,
    JOIN_NAVF_ETA,
    JOIN_NAVF_LAYER,
    JOIN_NAVF_PENDING,
    JOIN_NAVF_COUNT
};
/* in Rust: session/join/join_world/c_api.rs (NAV_FIELD_NAMES) */
static const char *const join_navf_names[JOIN_NAVF_COUNT] = {
        "cursor", "refresh", "params", "probe", "vectors", "refs", "mode", "eta", "layer", "pending"};
/* in Rust: session/join/join_world/status_write.rs */
static void join_nav_fields_text(char *out, size_t cap) {
    size_t used = 0;
    out[0] = 0;
    for (unsigned f = 0; f < JOIN_NAVF_COUNT; f++) {
        int n = snprintf(out + used, cap - used, "%s%llu", f ? ":" : "",
                         (unsigned long long)join_rx.nav_field[f]);
        if (n < 0 || (size_t)n >= cap - used) {
            return;
        }
        used += (size_t)n;
    }
}
/* in Rust: session/join/join_world/admit/highways_navigation.rs */
/* The joiner's runtime ID of a portable reference: 0 for none, *ok 0 when it has no object for it. */
static uint64_t join_nav_runtime(const join_tables *mine, uint64_t portable, int *ok) {
    if (!portable) {
        return 0;
    }
    uint64_t runtime = join_runtime_of(mine, portable);
    if (!runtime) {
        runtime = join_ref_find(portable);
    }
    if (!runtime) {
        *ok = 0;
    }
    return runtime;
}
/* One NAV record into the joiner's controller, relative to the joiner's own selectors. Returns the field
 * groups written. *problem: 1 missing, 2 shape (the census's links or the probe block), 3 a reference without
 * an object (written without it). */
static unsigned join_nav_admit(const join_nav_rec *r, const join_navt_rec *tail, const join_tables *mine,
                               int *problem, char *why_out, size_t why_cap) {
    uint64_t runtime = join_runtime_of(mine, r->portable);
    unsigned char *object = join_object(runtime), *controller = NULL;
    world_nav_snapshot n;
    const char *why = "controller";
    unsigned fixed = 0;
    *problem = 0;
    snprintf(why_out, why_cap, "-");
    if (!object) {
        *problem = 1;
        return 0;
    }
    if (!join_read(object + JOIN_CONTROLLER, &controller, 8) || !controller ||
        !world_nav_take(join_read, (uintptr_t)image, (uintptr_t)object, (uintptr_t)controller, runtime, &n,
                        &why)) {
        *problem = 2;
        snprintf(why_out, why_cap, "%s", why);
        return 0;
    }
    unsigned char probe_on = 0;
    uint64_t probe_due = 0;
    if (!join_read((void *)(n.links.commands + JOIN_NAV_PROBE_DUE), &probe_due, 8) ||
        !join_read((void *)(n.links.commands + JOIN_NAV_PROBE_ON), &probe_on, 1)) {
        *problem = 2;
        snprintf(why_out, why_cap, "probe");
        return 0;
    }
    /* The cursor as the session's relation to the read selector, in the joiner's selectors (join_nav_rec). */
    uint32_t cursor = r->relation == 2 ? 2u : r->relation == 0 ? n.links.read : n.links.write;
#ifdef JW_PLANT_HNCURSOR
    cursor ^= 1u;
#endif
    if (join_poke((uintptr_t)controller + JOIN_NAV_CURSOR, &cursor, 4)) {
        fixed |= 1u << JOIN_NAVF_CURSOR;
    }
    if (join_poke((uintptr_t)controller + JOIN_NAV_REFRESH, &r->refresh, 8)) {
        fixed |= 1u << JOIN_NAVF_REFRESH;
    }
    if (join_poke((uintptr_t)controller + JOIN_NAV_PARAMS_DUE, &r->params_due, 8) |
        join_poke((uintptr_t)controller + JOIN_NAV_PARAMS_ON, &r->params_on, 1)) {
        fixed |= 1u << JOIN_NAVF_PARAMS;
    }
    /* An off probe's due is not carried, nor one never asked yet: the joiner keeps its own, which nothing
     * reads. */
    if ((r->probe_on && r->probe_due &&
         join_poke(n.links.commands + JOIN_NAV_PROBE_DUE, &r->probe_due, 8)) |
        join_poke(n.links.commands + JOIN_NAV_PROBE_ON, &r->probe_on, 1)) {
        fixed |= 1u << JOIN_NAVF_PROBE;
    }
    for (unsigned role = 0; role < 2; role++) {
        const unsigned p = role ? n.links.write : n.links.read;
        const join_nav_bank *b = &r->bank[role];
        const uintptr_t bank = n.links.slots + (uintptr_t)p * WORLD_NAV_BANK_BYTES,
                        pending = n.links.pending + 16u * p;
        for (unsigned v = 0; v < 6; v++) {
            if (join_poke(bank + 16u * v, b->xyz + 3 * v, 12)) {
                fixed |= 1u << JOIN_NAVF_VECTORS;
            }
        }
        if (tail) { /* NAVT: the vectors after NAV's six */
            int changed = 0;
            for (unsigned v = 0; v < JOIN_NAVT_VECTORS; v++) {
                changed |= join_poke(bank + JOIN_NAVT_FROM + 16u * v, tail->xyz[role] + 3 * v, 12);
            }
            if (changed) {
                ++join_navt_written;
#ifdef JW_PLANT_HNTAIL
                ++join_navt_written;
#endif
            } else {
                ++join_navt_equal;
            }
        }
        for (unsigned j = 0; j < 2; j++) {
            int ok = !(r->flags >> (3 * role + j) & 1u);
            uint64_t want = ok ? join_nav_runtime(mine, b->ref[j], &ok) : 0;
            if (!ok) {
                *problem = 3;
                continue;
            }
            if (join_poke(bank + 0xb0 + 8u * j, &want, 8)) {
                fixed |= 1u << JOIN_NAVF_REFS;
            }
        }
        if (join_poke(bank + 0xcc, &b->mode, 4)) {
            fixed |= 1u << JOIN_NAVF_MODE;
        }
        if (join_poke(bank + 0x150, &b->eta, 8) | join_poke(bank + 0x159, &b->arrived, 1) |
            join_poke(bank + 0x15a, &b->notified, 1)) {
            fixed |= 1u << JOIN_NAVF_ETA;
        }
        if (join_poke(bank + 0x15b, &b->layer, 1)) {
            fixed |= 1u << JOIN_NAVF_LAYER;
        }
        {
            int ok = !(r->flags >> (3 * role + 2) & 1u);
            uint64_t want = ok && b->pending_state == WORLD_NAV_SAVED
                                    ? join_nav_runtime(mine, b->pending_ref, &ok)
                                    : 0;
            if (!ok) {
                *problem = 3;
            } else if (join_poke(pending, &want, 8) | join_poke(pending + 8, &b->pending_count, 8)) {
                fixed |= 1u << JOIN_NAVF_PENDING;
            }
        }
    }
    return fixed;
}
/* NAV and NAVT into the joiner's navigation controllers, counted per field group, the first fix sampled. */
static int join_admit_nav(const join_tables *s, const join_tables *mine) {
    unsigned rows = 0, samples = 0;
    for (uint32_t i = 0; i < s->nnav; i++) {
        const join_nav_rec *r = &s->nav[i];
        int problem = 0;
        char why[48];
        const join_navt_rec *tail = NULL;
        if (s->version >= 13) { /* NAVT by portable ID (one per NAV record on the saver) */
            join_navt_rec key;
            key.portable = r->portable;
            tail = s->nnavt ? bsearch(&key, s->navt, s->nnavt, sizeof(*s->navt), join_navt_cmp) : NULL;
            if (!tail) {
                ++join_navt_missing;
            }
        }
        unsigned fixed = join_nav_admit(r, tail, mine, &problem, why, sizeof(why));
        if (problem == 1) {
            ++join_rx.nav_missing;
            join_world_row(&rows, "nav side=session id=%016llx why=missing runtime=%llx",
                           (unsigned long long)r->portable,
                           (unsigned long long)join_runtime_of(mine, r->portable));
            continue;
        }
        if (problem == 2) {
            ++join_rx.nav_shape;
            join_world_row(&rows, "nav side=joiner id=%016llx why=shape check=%s",
                           (unsigned long long)r->portable, why);
            continue;
        }
        if (problem == 3) {
            ++join_rx.nav_unmapped;
#ifdef JW_PLANT_HNREF
            ++join_rx.nav_unmapped;
#endif
            join_world_row(&rows, "nav side=session id=%016llx why=unmapped flags=%x",
                           (unsigned long long)r->portable, r->flags);
        }
        ++join_rx.nav_applied;
#ifdef JW_PLANT_HNAPPLIED
        ++join_rx.nav_applied;
#endif
        if (!fixed) {
            continue;
        }
        ++join_rx.nav_fixed;
        for (unsigned f = 0; f < JOIN_NAVF_COUNT; f++) {
            if (fixed >> f & 1u) {
                ++join_rx.nav_field[f];
            }
        }
        if (!samples++) {
            char text[160];
            size_t used = 0;
            text[0] = 0;
            for (unsigned f = 0; f < JOIN_NAVF_COUNT; f++) {
                if (fixed >> f & 1u) {
                    int k = snprintf(text + used, sizeof(text) - used, "%s%s", used ? "," : "",
                                     join_navf_names[f]);
                    if (k > 0 && (size_t)k < sizeof(text) - used) {
                        used += (size_t)k;
                    }
                }
            }
            if (join_rx.nrows < JOIN_ROWS) {
                snprintf(join_rx.rows[join_rx.nrows++], sizeof(join_rx.rows[0]),
                         "nav side=joiner id=%016llx fixed=%s relation=%u", (unsigned long long)r->portable,
                         text, r->relation);
            }
        }
    }
    return 1;
}
#endif
