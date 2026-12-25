#ifndef X4MP_RUST_JOIN_WORLD
/* Join world part: ANIT on the joiner and the JOIN_EVQT_DIFF rows. Included by session/join/join_world.h
 * only. */

/* ---- ANIT: pending animation ticks ---- */

/* Per keyed source, the joiner's pending animation ticks against the session's, by time. Where they differ
 * and every session tick has its listener record and a part in the state that listener waits for, the
 * joiner's ticks go with their listeners of the classes made here (fence, cockpit, dock door, cockpit
 * activation), and each session tick is made as X4 makes it: a listener registered on the source and an event
 * posted at the session's time. Otherwise the source stays as it is (other; crash note JOIN_ANIT_OTHER).
 * Switch: native_gate_join_anit (a join default).
 * Status: anit=on:sources:equal:removed:dropped:made:other. */
#define JOIN_ANIT_DEFAULT_NAME 0x31c0fb0u
#define JOIN_ANIT_STRING_COPY 0xd2310u
#define JOIN_ANIT_STATE_KEY 0x11b0u
/* in Rust: session/join/join_world/state.rs */
static int join_anit_on; /* the switch: Lua setter at arming */
/* The admission's counters (main thread). */
static uint64_t join_anit_sources, join_anit_equal, join_anit_removed, join_anit_dropped, join_anit_made,
        join_anit_other;
#endif
#ifndef JOIN_OWN_PLATFORM
#ifndef X4MP_RUST_JOIN_WORLD /* in Rust: native_calls.rs */
static unsigned char *join_anit_make_native(uint32_t cls, unsigned char *target, unsigned flag) {
    unsigned char *l = (unsigned char *)join_fobj_alloc_native(0x28);
    if (!l) {
        return NULL;
    }
    ((void *(*)(void *, void *, unsigned char))(void *)(X4P(join_anil_ctor(cls))))(l, target,
                                                                                    (unsigned char)flag);
    return l;
}
static void join_anit_delete_native(unsigned char *l) {
    void **vt = *(void ***)l;
    ((void (*)(void *, int))vt[0])(l, 1);
}
static uint64_t join_anit_key_native(unsigned char *l) {
    void **vt = *(void ***)l;
    const uint64_t *k = ((const uint64_t *(*)(void *))vt[JOIN_ANIT_STATE_KEY / 8u])(l);
    uint64_t key = 0;
    return k && join_read(k, &key, 8) ? key : 0;
}
static void join_anit_name_native(unsigned char *seq, unsigned char *event) {
    uintptr_t tmpl = 0, named = 0;
    const unsigned char *name = X4P(JOIN_ANIT_DEFAULT_NAME);
#ifndef JW_PLANT_R10_NAME
    if (join_read(seq + 0x48, &tmpl, 8) && tmpl && join_read((unsigned char *)tmpl + 0x140, &named, 8) &&
        named) {
        void **vt = *(void ***)named;
        name = ((const unsigned char *(*)(void *))vt[2])((void *)named);
    }
#endif
    memcpy(event + 0x20, name, 8);
    ((void (*)(void *, const void *))(void *)(X4P(JOIN_ANIT_STRING_COPY)))(event + 0x28, name + 8);
}
/* tests replace them */
typedef unsigned char *(*join_anit_make_fn)(uint32_t, unsigned char *, unsigned);
#endif
#ifndef X4MP_RUST_JOIN_WORLD /* in Rust: session/join/join_world/state.rs */
static join_anit_make_fn join_anit_make = join_anit_make_native;
#endif /* X4MP_RUST_JOIN_WORLD */
#ifndef X4MP_RUST_JOIN_WORLD
typedef void (*join_anit_delete_fn)(unsigned char *);
#endif
#ifndef X4MP_RUST_JOIN_WORLD /* in Rust: session/join/join_world/state.rs */
static join_anit_delete_fn join_anit_delete = join_anit_delete_native;
#endif /* X4MP_RUST_JOIN_WORLD */
#ifndef X4MP_RUST_JOIN_WORLD
typedef uint64_t (*join_anit_key_fn)(unsigned char *);
#endif
#ifndef X4MP_RUST_JOIN_WORLD /* in Rust: session/join/join_world/state.rs */
static join_anit_key_fn join_anit_key = join_anit_key_native;
#endif /* X4MP_RUST_JOIN_WORLD */
#ifndef X4MP_RUST_JOIN_WORLD
typedef void (*join_anit_name_fn)(unsigned char *, unsigned char *);
#endif
#ifndef X4MP_RUST_JOIN_WORLD /* in Rust: session/join/join_world/state.rs */
static join_anit_name_fn join_anit_name = join_anit_name_native;
#endif /* X4MP_RUST_JOIN_WORLD */
#ifndef X4MP_RUST_JOIN_WORLD /* in Rust: session/join/join_world/events_capture.rs */
/* The capture (events.h): the first tick of a source whose event key is its sole fence listener's
 * (native_gate_join_fence_ticks). */
static int join_anit_first_fence(unsigned char *event, unsigned char *listener, uint32_t cls, uint32_t ticks,
                                 uint32_t heard) {
    uint64_t key = 0;
    return join_fence_ticks_on && !ticks && heard == 1 && cls == JOIN_ANIT_FENCE_VT && event && listener &&
           join_read(event + 0x18, &key, 8) && key && join_anit_key(listener) == key;
}
static int join_anit_storage_class(uint32_t cls) {
    return cls == JOIN_ANIT_STORE_VT || cls == JOIN_ANIT_RETRIEVE_VT;
}
/* The capture: which of a source's `n` listeners a tick is for. X4 delivers a tick by its state key, so the first one not
 * named yet whose state has that key; a tick without a key by its place, as before; n: none of them. */
static uint32_t join_anit_heard(unsigned char *event, unsigned char **heard, uint32_t n, uint32_t tick,
                                uint32_t *named) {
    uint64_t key = 0;
    uint32_t i = 0;
    if (!join_read(event + 0x18, &key, 8) || !key) {
        return tick < n ? tick : n;
    }
    while (i < n && ((*named >> i & 1u) || join_anit_key(heard[i]) != key)) {
        ++i;
    }
    if (i < n) {
        *named |= 1u << i;
    }
    return i;
}
/* The class of a source's animation listener (X4's own delivery in its slot) that waits for this tick and is of no class
 * made here; 0: none. */
static uint32_t join_anit_stranger(unsigned char *source, unsigned char *event) {
    uintptr_t v[2], lv[2] = {0, 0};
    uint64_t key = 0;
    if (!join_read(event + 0x18, &key, 8) || !key || !join_lstn_table(source, v)) {
        return 0;
    }
    for (uintptr_t p = v[0]; p < v[1]; p += 0x28u) {
        uint32_t type = 0;
        if (!join_lstn_entry(p, &type, lv) || type != JOIN_ANIT_TYPE) {
            continue;
        }
        for (uintptr_t q = lv[0]; q < lv[1]; q += 8u) {
            unsigned char *l = NULL;
            uintptr_t vt = 0, deliver = 0;
            if (join_read((void *)q, &l, 8) && l && join_read(l, &vt, 8) && vt >= (uintptr_t)image &&
                X4R(vt) < JOIN_FLIGHT_IMAGE && !join_anit_class((uint32_t)X4R(vt)) &&
                !join_anit_storage_class((uint32_t)X4R(vt)) && join_read((void *)(vt + 332u * 8u), &deliver, 8) &&
                deliver == (uintptr_t)X4P(0x116ebc0u) && join_anit_key(l) == key) {
                return (uint32_t)X4R(vt);
            }
        }
        break;
    }
    return 0;
}
/* native_gate_join_storage_ticks: a storage animation and a fence can both wait on one bay, and the delivery
 * checks the state key, not the listener's place in the list. The inspection keeps the whole type-19 list,
 * unknown classes included, and reads the fields of the known listener layouts only. */
/* Both storage classes select the same state, take any part name and release different bay fields: their
 * slots are checked against the image at base on each build. */
static int join_anit_storage_layout(uint32_t cls, uintptr_t base) {
    if (!join_anit_storage_class(cls)) {
        return 0;
    }
    const unsigned char *vt = X4P(cls);
    uintptr_t destroy = 0, dispatch = 0, key = 0, name = 0, done = 0;
    return join_read(vt, &destroy, 8) &&
           destroy == X4B(base, cls == JOIN_ANIT_STORE_VT ? 0x116da30u : 0x7c7c50u) &&
           join_read(vt + 332u * 8u, &dispatch, 8) && dispatch == X4B(base, 0x116ebc0u) &&
           join_read(vt + 566u * 8u, &key, 8) && key == X4B(base, 0x116e820u) &&
           join_read(vt + 567u * 8u, &name, 8) && name == X4B(base, 0x387f10u) &&
           join_read(vt + 569u * 8u, &done, 8) &&
           done == X4B(base, cls == JOIN_ANIT_STORE_VT ? 0x116e8e0u : 0x116e930u);
}
/* One listener reference: its portable key, the runtime ID kept for the ship (bit 1) and the storage (bit 2). */
static uint64_t join_anit_target(unsigned char *l, uint32_t off, uint32_t bit, join_anit_listener *r) {
    uint64_t id = 0;
    if (!join_read(l + off, &id, 8)) {
        r->missing |= bit;
        return 0;
    }
    const uint64_t key = join_nav_key(id);
    if (id && !key) {
        r->missing |= bit;
    }
    if (bit == 1) {
        r->ship_id = id;
    }
    if (bit == 2) {
        r->storage_id = id;
    }
    return key;
}
/* A source's type-19 listeners in order (at most JOIN_ANIT_LIMIT, else partial) and a bay's state. */
static void join_anit_inspect(unsigned char *source, join_anit_list *list) {
    uintptr_t v[2], lv[2], table = 0, srcvt = 0;
    memset(list, 0, sizeof(*list));
    if (!source || !join_read(source, &srcvt, 8) || !join_read(source + JOIN_LSTN_TABLE, &table, 8)) {
        list->partial = 1;
        return;
    }
    if (srcvt == (uintptr_t)X4P(JOIN_BAYS_VT) && !join_read(source + 0x368, &list->bay_state, 4)) {
        list->partial = 1;
    }
    if (!table) {
        return;
    }
    if (!join_lstn_table(source, v)) {
        list->partial = 1;
        return;
    }
    for (uintptr_t p = v[0]; p < v[1]; p += 0x28u) {
        uint32_t type = 0;
        if (!join_lstn_entry(p, &type, lv)) {
            list->partial = 1;
            return;
        }
        if (type != JOIN_ANIT_TYPE) {
            continue;
        }
        for (uintptr_t q = lv[0]; q < lv[1]; q += 8u) {
            unsigned char *l = NULL;
            uintptr_t vt = 0;
            if (list->count == JOIN_ANIT_LIMIT || !join_read((void *)q, &l, 8) || !l ||
                !join_read(l, &vt, 8) || vt < (uintptr_t)image || X4R(vt) >= JOIN_FLIGHT_IMAGE) {
                list->partial = 1;
                return;
            }
            join_anit_listener *r = &list->item[list->count++];
            r->cls = (uint32_t)X4R(vt);
            if (!join_anit_class(r->cls) && !join_anit_storage_layout(r->cls, (uintptr_t)image)) {
                continue;
            }
            r->key = join_anit_key(l);
            if (r->cls == JOIN_ANIT_RETRIEVE_VT) {
                r->bay = join_anit_target(l, 0x18, 4, r);
            } else {
                r->target = join_anit_target(l, 0x18, 1, r);
                if (r->cls == JOIN_ANIT_STORE_VT) {
                    r->storage = join_anit_target(l, 0x20, 2, r);
                    r->bay = join_anit_target(l, 0x28, 4, r);
                }
            }
        }
        return;
    }
}
/* A runtime ID's 1-based position in the session's IDS table (sorted by runtime ID at the capture) when it
 * holds this portable key; 0 otherwise. */
static uint32_t join_anit_ref(const join_tables *s, uint64_t runtime, uint64_t portable) {
    uint32_t lo = 0, hi = s->nids;
    if (!runtime || !portable) {
        return 0;
    }
    while (lo < hi) {
        const uint32_t m = lo + (hi - lo) / 2u;
        if (s->ids[m].runtime < runtime) {
            lo = m + 1u;
        } else {
            hi = m;
        }
    }
    return lo < s->nids && s->ids[lo].runtime == runtime && s->ids[lo].portable == portable ? lo + 1u : 0;
}
/* The bay states a storage (5) or retrieval (3, 4) listener waits in. */
static int join_anit_bay_state(uint32_t cls, uint32_t state) {
    return cls == JOIN_ANIT_STORE_VT ? state == 5u
                                     : cls == JOIN_ANIT_RETRIEVE_VT && (state == 3u || state == 4u);
}
/* Storage listeners do not pair by ordinal with the fence and cockpit listeners. Carry at most one, on its own
 * bay, with exactly one matching key; a second tick also needs a verified earlier fence at the admission. A
 * storage PAYLOAD names the source and time as the other ANIT records; its type and index are 1-based ship and
 * storage positions in the session's IDS table, both 0 for a retrieval. The admission maps their portable
 * keys to its own runtime IDs. */
static int join_anit_storage_payload(const join_tables *s, const join_evqt_rec *tick, uint64_t key,
                                     uint32_t ordinal, const join_anit_list *ls, join_evqt_rec *out) {
    if (!join_storage_ticks_on || !(s->flags & JOIN_FLAG_STORAGE_TICKS) || !key ||
        tick->cls != JOIN_ANIT_EVENT || !tick->portable || tick->flags || ls->partial || ordinal > 1 ||
        ls->count != ordinal + 1 || (ordinal && !join_fence_ticks_on)) {
        return 0;
    }
    const join_anit_listener *found = NULL;
    for (uint32_t i = 0; i < ls->count; i++) {
        const join_anit_listener *l = &ls->item[i];
        if (!l->key || l->missing) {
            return 0;
        }
        if (l->key == key) {
            if (found || l->bay != tick->portable || !join_anit_bay_state(l->cls, ls->bay_state)) {
                return 0;
            }
            found = l;
        } else if (l->cls != JOIN_ANIT_FENCE_VT || l->target != tick->portable) {
            return 0;
        }
    }
    if (!found) {
        return 0;
    }
    join_evqt_rec p = *tick;
    p.cls = found->cls;
    p.flags = JOIN_EVQT_PAYLOAD;
    p.type = p.index = 0;
    if (found->cls == JOIN_ANIT_STORE_VT) {
        p.type = join_anit_ref(s, found->ship_id, found->target);
        p.index = join_anit_ref(s, found->storage_id, found->storage);
        if (!p.type || !p.index || p.type == p.index) {
            return 0;
        }
    }
    *out = p;
    return 1;
}
#endif /* X4MP_RUST_JOIN_WORLD */
#endif
#ifndef X4MP_RUST_JOIN_WORLD
/* in Rust: admit/anit.rs */
/* The session's ticks and the joiner's, both sorted by (portable, time): the portables whose times differ (at
 * most cap) and, in *equal, the count of those alike. */
static uint32_t join_anit_plan(const join_evqt_rec *s, uint32_t ns, const join_evqt_rec *j, uint32_t nj,
                               uint64_t *out, uint32_t cap, uint64_t *equal) {
    uint32_t a = 0, c = 0, n = 0;
    while (a < ns || c < nj) {
        const uint64_t p =
                a < ns && (c >= nj || s[a].portable <= j[c].portable) ? s[a].portable : j[c].portable;
        uint32_t a1 = a, c1 = c;
        while (a1 < ns && s[a1].portable == p) {
            ++a1;
        }
        while (c1 < nj && j[c1].portable == p) {
            ++c1;
        }
        int same = a1 - a == c1 - c;
        for (uint32_t k = 0; same && k < a1 - a; k++) {
#ifdef JW_PLANT_ANPLAN
            same = s[a + k].portable == j[c + k].portable;
#else
            same = s[a + k].time == j[c + k].time;
#endif
        }
        if (same) {
            ++*equal;
        } else if (n < cap) {
            out[n++] = p;
        }
        a = a1;
        c = c1;
    }
    return n;
}
/* The session's listener record of a tick (a keyed source's PAYLOAD record of type 19 at that time, a known
 * class); NULL: none. */
static const join_evqt_rec *join_anit_partner(const join_tables *s, uint64_t portable, uint64_t time) {
    uint32_t lo = 0, hi = s->nevqt;
    while (lo < hi) {
        uint32_t mid = lo + (hi - lo) / 2;
        if (s->evqt[mid].portable < portable) {
            lo = mid + 1;
        } else {
            hi = mid;
        }
    }
    for (uint32_t i = lo; i < s->nevqt && s->evqt[i].portable == portable; i++) {
        const join_evqt_rec *r = &s->evqt[i];
#ifdef JW_PLANT_ANPAYLOAD
        if ((r->flags & JOIN_EVQT_PAYLOAD) && r->type == JOIN_ANIT_TYPE && r->time == time &&
#else
        if (r->flags == JOIN_EVQT_PAYLOAD && r->type == JOIN_ANIT_TYPE && r->time == time &&
#endif
            join_anit_class(r->cls)) {
            return r;
        }
    }
    return NULL;
}
#ifndef JOIN_OWN_PLATFORM
/* native_gate_join_fence_ticks: a later tick with no listener used to cancel an earlier fence tick on the same
 * bay. Restore the first alone, only on an empty destination (no own ticks, no listeners) and only a marked one
 * of a package that marks them; a duplicate time or a second payload keeps the whole-source plan. The caller
 * also checks the listener's state on the restored unit. */
static int join_anit_fence_prefix(const join_tables *s, const join_evqt_rec *ticks, uint32_t n, uint32_t own,
                                  uint32_t listeners) {
    if (!join_fence_ticks_on || !(s->flags & JOIN_FLAG_FENCE_TICKS) || own || listeners || n < 2 || n > 8) {
        return 0;
    }
    const uint64_t id = ticks[0].portable, time = ticks[0].time;
    const join_evqt_rec *first = join_anit_partner(s, id, time);
    if (!first || first->cls != JOIN_ANIT_FENCE_VT || (first->index & ~255u) != JOIN_ANIT_MATCHED_FENCE) {
        return 0;
    }
    double prior;
    memcpy(&prior, &time, 8);
    if (!isfinite(prior)) {
        return 0;
    }
    for (uint32_t k = 1; k < n; k++) {
        double due;
        memcpy(&due, &ticks[k].time, 8);
        if (ticks[k].portable != id || !isfinite(due) || due <= prior ||
            join_anit_partner(s, id, ticks[k].time)) {
            return 0;
        }
        prior = due;
    }
    return 1;
}
/* native_gate_join_storage_ticks: the joiner may fill an empty bay's missing storage tick, alone or after the
 * verified fence. Never replace a tick or listener it already has, or guess between two consumers of one
 * event. */
static const join_evqt_rec *join_anit_storage_plan(const join_tables *s, const join_evqt_rec *ticks,
                                                   uint32_t n, uint32_t own, int prefix,
                                                   const join_anit_list *ls) {
    if (!join_storage_ticks_on || !(s->flags & JOIN_FLAG_STORAGE_TICKS) || own || ls->partial || ls->count ||
        (n != 1 && !(n == 2 && prefix))) {
        return NULL;
    }
    const join_evqt_rec *tick = &ticks[n - 1], *p = NULL;
    double due;
    memcpy(&due, &tick->time, 8);
    if (tick->cls != JOIN_ANIT_EVENT || !tick->portable || tick->flags || !isfinite(due) || due < 0 ||
        join_anit_partner(s, tick->portable, tick->time)) {
        return NULL;
    }
    uint32_t lo = 0, hi = s->nevqt;
    while (lo < hi) {
        uint32_t mid = lo + (hi - lo) / 2;
        if (s->evqt[mid].portable < tick->portable) {
            lo = mid + 1;
        } else {
            hi = mid;
        }
    }
    for (uint32_t i = lo; i < s->nevqt && s->evqt[i].portable == tick->portable; i++) {
        const join_evqt_rec *r = &s->evqt[i];
        if (!join_anit_storage_class(r->cls)) {
            continue;
        }
        if (p || r->flags != JOIN_EVQT_PAYLOAD || r->time != tick->time ||
            !join_anit_bay_state(r->cls, ls->bay_state)) {
            return NULL;
        }
        if (r->cls == JOIN_ANIT_STORE_VT) {
            if (!r->type || r->type > s->nids || !r->index || r->index > s->nids || r->type == r->index) {
                return NULL;
            }
        } else if (r->type || r->index) {
            return NULL;
        }
        p = r;
    }
    return p;
}
/* A storage payload's bay, ship and storage as the joiner's runtime IDs (a retrieval: the bay alone). */
static int join_anit_resolve(const join_tables *s, const join_tables *mine, const join_evqt_rec *p,
                             join_anit_refs *ids) {
    memset(ids, 0, sizeof(*ids));
    ids->bay = join_runtime_of(mine, p->portable);
    if (!ids->bay) {
        return 0;
    }
    if (p->cls == JOIN_ANIT_RETRIEVE_VT) {
        return !p->type && !p->index;
    }
    if (p->cls != JOIN_ANIT_STORE_VT || !p->type || p->type > s->nids || !p->index || p->index > s->nids) {
        return 0;
    }
    const uint64_t ship = s->ids[p->type - 1u].portable, storage = s->ids[p->index - 1u].portable;
    if (!ship || !storage || ship == storage || ship == p->portable || storage == p->portable) {
        return 0;
    }
    ids->ship = join_runtime_of(mine, ship);
    ids->storage = join_runtime_of(mine, storage);
    return ids->ship && ids->storage && ids->ship != ids->bay && ids->storage != ids->bay &&
           ids->ship != ids->storage;
}
/* A new storage (0x30 bytes) or retrieval (0x20) listener: vtable, a zero ID base, its references. */
static void join_anit_storage_init(unsigned char *l, uint32_t cls, const join_anit_refs *ids) {
    const uintptr_t vt = (uintptr_t)X4P(cls);
    memset(l, 0, 0x18);
    memcpy(l, &vt, 8);
    if (cls == JOIN_ANIT_STORE_VT) {
        memcpy(l + 0x18, &ids->ship, 8);
        memcpy(l + 0x20, &ids->storage, 8);
        memcpy(l + 0x28, &ids->bay, 8);
    } else {
        memcpy(l + 0x18, &ids->bay, 8);
    }
}
/* Only the joiner's private load list may give a new listener its ID. Unlike the fence and cockpit listeners
 * these two have no standalone constructor: their ID base and weak references are set before the
 * registration, and the normal event handler owns a registered one. */
static unsigned char *join_anit_storage_make(const join_tables *s, const join_tables *mine,
                                             const join_evqt_rec *p, unsigned char *source) {
    join_anit_refs ids;
    uintptr_t vt = 0;
    if (!join_anit_storage_layout(p->cls, (uintptr_t)image) || !join_anit_resolve(s, mine, p, &ids) ||
        join_object(ids.bay) != source || !join_read(source, &vt, 8) || vt != (uintptr_t)X4P(JOIN_BAYS_VT)) {
        return NULL;
    }
    if (p->cls == JOIN_ANIT_STORE_VT) {
        unsigned char *ship = join_object(ids.ship), *storage = join_object(ids.storage);
        if (!ship || !storage || !join_read(ship, &vt, 8) || !join_is_ship_vt(vt) ||
            !join_read(storage, &vt, 8) || vt != (uintptr_t)X4P(JOIN_BAYS_VT)) {
            return NULL;
        }
    }
    if (!join_ids_built || join_ids_list.free < RID_LOCAL_MIN || !rid_map()) {
        return NULL;
    }
    unsigned char *l = (unsigned char *)join_fobj_alloc(p->cls == JOIN_ANIT_STORE_VT ? 0x30u : 0x20u);
    if (!l) {
        return NULL;
    }
    join_anit_storage_init(l, p->cls, &ids);
    (void)rid_local_assign(&join_ids_list, l);
    uint64_t assigned = 0;
    memcpy(&assigned, l + 8, 8);
    if (!assigned) {
        join_anit_delete(l);
        return NULL;
    }
    return l;
}
/* A listener for a session's tick on `o`. A dock door's names its container too, by the door's state record. */
static unsigned char *join_anit_make_for(const join_tables *s, const join_tables *mine,
                                         const join_evqt_rec *p, unsigned char *o, unsigned flag) {
    unsigned char *made;
    if (p->cls != JOIN_ANIT_DOOR_VT && p->cls != JOIN_ANIT_ACTIVATION_VT) {
        return join_anit_make(p->cls, o, flag);
    }
    unsigned char *const container =
            p->cls == JOIN_ANIT_DOOR_VT ? join_doors_container(s, mine, p->portable) : NULL;
    if (p->cls == JOIN_ANIT_DOOR_VT && !container) {
        return NULL;
    }
    join_ids_admit_load = 1; /* its number from the load's own, as ANIL's */
    made = container ? join_doors_make(o, container, flag) : join_anit_make(p->cls, o, flag);
    join_ids_admit_load = 0;
    return made;
}
/* A session's tick the joiner does not get: the source, the time, the listener's class (0: none known) and why (1 no such
 * object, 2 no listener record, 3 no listener made or no part in its state, 4 not registered or no event). */
#define JOIN_ANIT_OTHER_ROWS 16u
static uint32_t join_anit_other_rows;
static void join_anit_refuse(const join_tables *s, const join_evqt_rec *tick, unsigned why) {
    char row[200];
    uint32_t cls = 0;
    double t;
    ++join_anit_other;
    if (!tick) {
        return;
    }
    for (uint32_t i = 0; i < s->nevqt && !cls; i++) {
        const join_evqt_rec *p = &s->evqt[i];
        if (p->portable == tick->portable && p->time == tick->time && (p->flags & JOIN_EVQT_PAYLOAD)) {
            cls = p->cls;
        }
    }
    join_doors_unheard(tick->portable, cls);
    if (join_anit_other_rows >= JOIN_ANIT_OTHER_ROWS) {
        return;
    }
    ++join_anit_other_rows;
    memcpy(&t, &tick->time, 8);
    const int n = snprintf(row, sizeof(row),
                           "[X4LAN] NATIVE_GATE JOIN_ANIT_OTHER id=%016llx time=%.6f listener=%x why=%u\r\n",
                           (unsigned long long)tick->portable, t, cls, why);
    join_evqt_diff_write(row, n);
}
/* The search for a part sequence whose unit is in the state with this key (the first one found). */
typedef struct {
    uint64_t key;
    unsigned char *seq;
} join_anit_find;
static void join_anit_find_one(void *ctx, uint32_t part, unsigned char *seq) {
    join_anit_find *f = (join_anit_find *)ctx;
    join_anis_rec r;
    unsigned char *unit = NULL, *now = NULL, *state;
    (void)part;
    if (f->seq || !join_anis_read_unit(seq, &r, &unit) || !unit) {
        return;
    }
    if ((state = join_anis_state_of(unit, f->key)) && join_read(unit + 0x28, &now, 8) && now == state) {
#ifdef JW_PLANT_ANSTATE
        f->seq = NULL;
#else
        f->seq = seq;
#endif
    }
}
/* ANIT into the joiner, after EVQT: per keyed source, the session's pending animation ticks where they
 * differ. */
static void join_admit_anit(const join_tables *s, const join_tables *mine) {
    join_anit_sources = join_anit_equal = join_anit_removed = join_anit_dropped = join_anit_made =
            join_anit_other = 0;
    join_anit_other_rows = 0;
    if (!join_anit_on) {
        return;
    }
    enum {
        CAP = 8192
    };
    static join_evqt_rec st[CAP], jt[CAP];
    static uint64_t diff[CAP];
    uint32_t ns = 0, nj = 0;
    for (uint32_t i = 0; i < s->nevqt && ns < CAP; i++) {
        if (s->evqt[i].cls == JOIN_ANIT_EVENT && !s->evqt[i].flags) {
            st[ns++] = s->evqt[i];
        }
    }
    uint64_t count = 0;
    unsigned char *node = NULL;
    if (join_read(join_evq_at(JOIN_EVQ_COUNT), &count, 8) && count &&
        join_read(join_evq_at(JOIN_EVQ_LEFT), &node, 8)) {
        for (uint64_t i = 0; i < count && i < 200000u && node && nj < CAP; i++, node = join_evq_next(node)) {
            unsigned char *src = NULL, *q = NULL, *e = NULL;
            uint64_t m = 0;
            if (!join_read(node + 0x28, &src, 8) || !src || !join_read(src + 0x20, &q, 8) || !q ||
                !join_read(q + 0x28, &m, 8) || !join_read(q + 0x20, &e, 8)) {
                continue;
            }
            const uint64_t portable = join_srcs_portable(src);
            for (uint32_t k = 0; k < m && k < 4096u && e && nj < CAP; k++, e = join_evq_next(e)) {
                unsigned char *ev = NULL;
                uintptr_t v = 0;
                join_evqt_rec r;
                memset(&r, 0, sizeof(r));
                if (!join_read(e + 0x28, &ev, 8) || !ev || !join_read(ev, &v, 8) ||
                    !join_read(e + 0x20, &r.time, 8)) {
                    break;
                }
                if (v != (uintptr_t)X4P(JOIN_ANIT_EVENT)) {
                    continue;
                }
                if (!portable) {
#ifdef JW_PLANT_ANKEYLESS
                    join_anit_other += 2;
                    continue;
#else
                    ++join_anit_other;
                    continue;
#endif
                }
                r.portable = portable;
                r.cls = JOIN_ANIT_EVENT;
                r.index = k;
                jt[nj++] = r;
            }
        }
    }
    if (nj > 1) {
        qsort(jt, nj, sizeof(*jt), join_evqt_cmp);
    }
    const uint32_t nd = join_anit_plan(st, ns, jt, nj, diff, CAP, &join_anit_equal);
    for (uint32_t d = 0; d < nd; d++) {
        const uint64_t portable = diff[d];
        unsigned char *o = join_object(join_runtime_of(mine, portable));
        ++join_anit_sources;
        uint32_t own = 0, first = 0, end;
        for (uint32_t k = 0; k < nj; k++) {
            own += jt[k].portable == portable;
        }
        while (first < ns && st[first].portable < portable) {
            ++first;
        }
        end = first;
        while (end < ns && st[end].portable == portable) {
            ++end;
        }
        const join_evqt_rec *const lost = first < end ? &st[first] : NULL;
        if (!o) {
            join_anit_refuse(s, lost, 1);
            continue;
        }
        unsigned char *ls[8];
        const uint32_t listeners =
                join_fence_ticks_on && end - first > 1 ? join_anit_listeners(o, ls, 8u) : 0;
        /* native_gate_join_fence_ticks: the first tick alone (join_anit_fence_prefix) */
        const int prefix = join_anit_fence_prefix(s, st + first, end - first, own, listeners);
        unsigned char *made[8], *seqs[8];
        uint64_t keys[8], times[8];
        uint32_t nm = 0;
        int ok = 1;
        unsigned why = 3;
        /* native_gate_join_storage_ticks: the last tick by a storage or retrieval listener on an empty bay */
        join_anit_list local = {0};
        const join_evqt_rec *storage = NULL;
        if (join_storage_ticks_on && end > first) {
            join_anit_inspect(o, &local);
            storage = join_anit_storage_plan(s, st + first, end - first, own, prefix, &local);
        }
        const uint32_t stop = prefix && !storage ? first + 1 : end;
        for (uint32_t i = first; i < stop && ok; i++) {
            const join_evqt_rec *pr = join_anit_partner(s, portable, st[i].time);
            const unsigned flag = pr ? pr->index & ~JOIN_ANIT_MATCHED_FENCE : 0;
            unsigned char *l = NULL;
            if (storage && i + 1u == end) {
                l = join_anit_storage_make(s, mine, storage, o);
            } else {
#ifdef JW_PLANT_ANLIMIT
                l = pr && nm < 7u ? join_anit_make_for(s, mine, pr, o, flag) : NULL;
#else
                l = pr && nm < 8u ? join_anit_make_for(s, mine, pr, o, flag) : NULL;
#endif
                why = pr ? 3 : 2;
            }
            if (!l) {
                ok = 0;
                break;
            }
            join_anit_find f = {join_anit_key(l), NULL};
            if (f.key) {
                (void)join_anis_walk(o, join_anit_find_one, &f);
            }
            made[nm] = l;
            keys[nm] = f.key;
            seqs[nm] = f.seq;
            times[nm] = st[i].time;
            ++nm;
            if (!f.key || !f.seq) {
                ok = 0;
            }
        }
        /* A missing storage target or state must not cost an already verified first fence: nothing is
         * registered yet. */
        if (!ok && prefix && storage && nm && seqs[0]) {
            if (nm == 2) {
                join_anit_delete(made[1]);
            }
            nm = 1;
            ok = 1;
        }
        if (!ok) {
#ifdef JW_PLANT_ANCLEAN
            for (uint32_t k = 1; k < nm; k++) {
                join_anit_delete(made[k]);
#else
            for (uint32_t k = 0; k < nm; k++) {
                join_anit_delete(made[k]);
#endif
            }
            join_anit_refuse(s, lost, why);
            continue;
        }
        if (own) {
            join_evqt_remove(o, (int)JOIN_ANIT_TYPE, -1.0);
            join_anit_removed += own;
        }
        {
            const uint32_t nl = join_anit_listeners(o, ls, 8u);
            for (uint32_t k = 0; k < nl; k++) {
#ifdef JW_PLANT_ANDROP
                (void)ls[k];
#else
                join_srcs_drop(o, ls[k]);
#endif
                join_anit_delete(ls[k]);
                ++join_anit_dropped;
            }
        }
        for (uint32_t k = 0; k < nm; k++) {
            if (!join_srcs_register(o, JOIN_ANIT_TYPE, made[k])) {
                join_anit_delete(made[k]);
                join_anit_refuse(s, lost, 4);
                continue;
            }
            unsigned char *ev = (unsigned char *)join_fobj_alloc(JOIN_ANIT_SIZE);
            if (!ev) {
#ifdef JW_PLANT_ANKEEP
                join_anit_delete(made[k]);
#endif
                join_anit_refuse(s, lost, 4);
                continue;
            } /* the listener stays registered, as one whose tick went */
            const uintptr_t vt = (uintptr_t)X4P(JOIN_ANIT_EVENT);
            double t;
            memset(ev, 0, JOIN_ANIT_SIZE);
            memcpy(ev, &vt, 8);
            memcpy(ev + 0x18, &keys[k], 8);
            join_anit_name(seqs[k], ev);
            memcpy(&t, &times[k], 8);
#ifdef JW_PLANT_ANPOST
            join_evqt_post(o, ev, t, 0);
#else
            join_evqt_post(o, ev, t, 1);
#endif
            ++join_anit_made;
        }
    }
}
#endif

/* ---- JOIN_EVQT_DIFF rows (diagnostic) ---- */

/* After EVQT at every version 13 admission: the joiner's pending events against the session's records by
 * source, class and time. One line to the crash note: per class (at most 24) the session's alone and the
 * joiner's alone. Then JOIN_EVQT_ODD lines for the first differences (s: the session's record the joiner
 * lacks, j: the joiner's event the session had not). */
#define JOIN_EVQT_ODD 48u
#endif
#ifndef JOIN_OWN_PLATFORM
#ifndef X4MP_RUST_JOIN_WORLD /* in Rust: a hub in session/join/join_world/state.rs (None: the neighbour's call) */
static void (*join_evqt_diff_write)(const char *, int) = crash_note_write; /* tests replace it */
#endif /* X4MP_RUST_JOIN_WORLD */
#ifndef X4MP_RUST_JOIN_WORLD /* in Rust: admit/anit.rs */
/* The JOIN_EVQT_DIFF line and its JOIN_EVQT_ODD lines, to the crash note. */
static void join_evqt_diff_note(const join_tables *s) {
    enum {
        CAP = 200000
    };
    join_evqt_rec *own = NULL;
    uint32_t n = 0, cap = 0;
    uint64_t count = 0;
    unsigned char *node = NULL;
    if (join_read(join_evq_at(JOIN_EVQ_COUNT), &count, 8) && count &&
        join_read(join_evq_at(JOIN_EVQ_LEFT), &node, 8)) {
        for (uint64_t i = 0; i < count && i < 200000u && node; i++, node = join_evq_next(node)) {
            unsigned char *src = NULL, *q = NULL, *e = NULL;
            uint64_t m = 0, runtime = 0;
            unsigned klass;
            if (!join_read(node + 0x28, &src, 8) || !src || !join_read(src + 8, &runtime, 8) ||
                !join_read(src + 0x20, &q, 8) || !q || !join_read(q + 0x28, &m, 8) ||
                !join_read(q + 0x20, &e, 8)) {
                continue;
            }
            const uint64_t key = runtime ? join_key(runtime, &klass) : 0;
            for (uint32_t k = 0; k < m && k < 4096u && e; k++, e = join_evq_next(e)) {
                unsigned char *ev = NULL;
                uintptr_t v = 0;
                join_evqt_rec r;
                memset(&r, 0, sizeof(r));
                if (!join_read(e + 0x28, &ev, 8) || !ev || !join_read(ev, &v, 8) ||
                    !join_read(e + 0x20, &r.time, 8)) {
                    break;
                }
                r.portable = key ? key : runtime;
#ifdef JW_PLANT_ANRAW
                r.flags = key ? 0u : JOIN_EVQT_UNMAPPED;
#else
                r.flags = key ? 0u : runtime ? JOIN_EVQT_RUNTIME : JOIN_EVQT_UNMAPPED;
#endif
                r.index = k;
                r.cls = v >= (uintptr_t)image && X4R(v) < JOIN_FLIGHT_IMAGE ? (uint32_t)(X4R(v)) : 0u;
                r.type = join_evqt_type(r.cls);
                if (n >= CAP || !JOIN_PUSH(own, n, cap, r)) {
                    break;
                }
            }
        }
    }
    if (n > 1) {
        qsort(own, n, sizeof(*own), join_evqt_cmp);
    }
    struct {
        uint32_t cls;
        uint64_t s, j;
    } by[24];
    unsigned nby = 0;
    uint64_t other_s = 0, other_j = 0, same = 0;
    char odd[JOIN_EVQT_ODD][160];
    unsigned nodd = 0;
    uint32_t a = 0, c = 0;
    while (a < s->nevqt || c < n) {
        const join_evqt_rec *x = a < s->nevqt ? &s->evqt[a] : NULL, *y = c < n ? &own[c] : NULL;
#ifdef JW_PLANT_ANSKIP
        if (x && x->flags == JOIN_EVQT_PAYLOAD) {
#else
        if (x && (x->flags & JOIN_EVQT_PAYLOAD)) {
#endif
            ++a;
            continue;
        }
        int d; /* <0 the session's alone, >0 the joiner's alone, 0 both */
        if (!x) {
            d = 1;
        } else if (!y) {
            d = -1;
        } else if (x->portable != y->portable) {
            d = x->portable < y->portable ? -1 : 1;
        } else if (x->cls != y->cls) {
            d = x->cls < y->cls ? -1 : 1;
        } else if (x->time != y->time) {
            double p, q;
            memcpy(&p, &x->time, 8);
            memcpy(&q, &y->time, 8);
            d = p < q ? -1 : p > q ? 1 : (x->time < y->time ? -1 : 1);
        } else {
#ifdef JW_PLANT_ANINDEX
            d = x->index == y->index ? 0 : 1;
#else
            d = 0;
#endif
        }
        if (!d) {
            ++same;
            ++a;
            ++c;
            continue;
        }
        const join_evqt_rec *r = d < 0 ? x : y;
        unsigned k = 0;
        while (k < nby && by[k].cls != r->cls) {
            ++k;
        }
#ifdef JW_PLANT_ANCLASS
        if (k == nby && nby < 23u) {
#else
        if (k == nby && nby < 24u) {
#endif
            by[nby].cls = r->cls;
            by[nby].s = by[nby].j = 0;
            ++nby;
        }
        if (k < nby) {
            if (d < 0) {
                ++by[k].s;
            } else {
                ++by[k].j;
            }
        } else if (d < 0) {
            ++other_s;
        } else {
            ++other_j;
        }
#ifdef JW_PLANT_ANODD
        if (nodd + 1 < JOIN_EVQT_ODD) {
#else
        if (nodd < JOIN_EVQT_ODD) {
#endif
            double t;
            memcpy(&t, &r->time, 8);
            snprintf(
                    odd[nodd++], sizeof(odd[0]),
                    "[X4LAN] NATIVE_GATE JOIN_EVQT_ODD side=%c id=%016llx flags=%x cls=%x type=%u index=%u time=%.6f\r\n",
                    d < 0 ? 's' : 'j', (unsigned long long)r->portable, r->flags, r->cls, r->type, r->index,
                    t);
        }
        if (d < 0) {
            ++a;
        } else {
            ++c;
        }
    }
    char out[2048];
    size_t at = (size_t)snprintf(
            out, sizeof(out),
            "[X4LAN] NATIVE_GATE JOIN_EVQT_DIFF session=%u joiner=%u same=%llu other=%llu:%llu", s->nevqt, n,
            (unsigned long long)same, (unsigned long long)other_s, (unsigned long long)other_j);
    for (unsigned k = 0; k < nby && at + 48 < sizeof(out); k++) {
        at += (size_t)snprintf(out + at, sizeof(out) - at, " %x:%llu:%llu", by[k].cls,
                               (unsigned long long)by[k].s, (unsigned long long)by[k].j);
    }
    at += (size_t)snprintf(out + at, sizeof(out) - at, "\r\n");
    join_evqt_diff_write(out, (int)at);
    for (unsigned k = 0; k < nodd; k++) {
        join_evqt_diff_write(odd[k], (int)strlen(odd[k]));
    }
    free(own);
}
#endif
#endif
