/* Pilot slots, part: the slot scope: which slot a controller is, the vtable copies, the block swapped with
 * X4's universe player, its hashes and first block, the global part and the answers taken at a scope's exit,
 * the routes; the failure names; enter and leave with every byte checked at the exit. C twin of the Rust
 * parts (scope_store.rs, scope.rs; C build only); the scope's state: scope_state.h. */

/* ---- Threads and vtables ---- */

static int pslot_frame_thread(void) {
    return GetCurrentThreadId() == ui_thread;
}
static uintptr_t pslot_canonical_vtable(uintptr_t vtable) {
    for (unsigned k = 2; k <= PILOT_SLOTS; k++) {
        if (vtable == (uintptr_t)&pslots[k].vt.slots[0]) {
            /* the running build's vtable */
            return (uintptr_t)X4B(pnat_base ? pnat_base : image, PSLOT_VTABLE);
        }
    }
    return vtable;
}
static int pslot_vtable_is_copy(uintptr_t vtable) {
    return pslot_canonical_vtable(vtable) != vtable;
}
static unsigned pslot_of(const void *controller) {
    for (unsigned k = 2; controller && k <= PILOT_SLOTS; k++) {
        if (pslots[k].controller == controller) {
            return k;
        }
    }
    return 0;
}
/* A controller left with its dying ship (pslot_retire): its scoped entries do nothing. */
static int pslot_is_retired(const void *controller) {
    for (unsigned k = 2; controller && k <= PILOT_SLOTS; k++) {
        for (unsigned i = 0; i < PSLOT_RETIRED; i++) {
            if (pslots[k].retired[i] == controller) {
                return 1;
            }
        }
    }
    return 0;
}

/* ---- The store ---- */

/* Live <-> store over the image regions of the scope classes (table order). */
static int pslot_exchange(unsigned char *store, unsigned length) {
    unsigned n = 0;
    for (unsigned i = 0; i < VPL_REGION_COUNT; i++) {
        const vpl_region *r = &vpl_regions[i];
        if (r->base != VPL_BASE_IMAGE || !(PSLOT_CLASSES >> r->cls & 1u)) {
            continue;
        }
        if (n + r->size > length) {
            return -1;
        }
        volatile unsigned char *at = X4B(pnat_base, r->offset);
        for (unsigned j = 0; j < r->size; j++) {
            unsigned char t = at[j];
            at[j] = store[n + j];
            store[n + j] = t;
        }
        n += r->size;
    }
    return n == length ? (int)n : -1;
}
/* Diagnostics: FNV of slot k's stored input bank 0x2f4b750..0x2f4b7a0 (floats only), comparable between
 * clients; 0 when the layout does not hold it in one region. */
static uint32_t pslot_bank_fnv(const pslot_slot *s) {
    unsigned n = 0;
    for (unsigned i = 0; i < VPL_REGION_COUNT; i++) {
        const vpl_region *r = &vpl_regions[i];
        if (r->base != VPL_BASE_IMAGE || !(PSLOT_CLASSES >> r->cls & 1u)) {
            continue;
        }
        if (r->offset <= 0x2f4b750u && r->offset + r->size >= 0x2f4b7a0u && n + r->size <= s->length) {
            uint32_t h = 2166136261u;
            const unsigned char *p = s->store + n + (0x2f4b750u - r->offset);
            for (unsigned j = 0; j < 0x50u; j++) {
                h = (h ^ p[j]) * 16777619u;
            }
            return h;
        }
        n += r->size;
    }
    return 0;
}
/* Where a slot's store keeps `bytes` of the image by their RVA, NULL when no region of the layout holds
 * them. */
static unsigned char *pslot_stored(pslot_slot *s, unsigned rva, unsigned bytes) {
    unsigned n = 0;
    for (unsigned i = 0; i < VPL_REGION_COUNT; i++) {
        const vpl_region *r = &vpl_regions[i];
        if (r->base != VPL_BASE_IMAGE || !(PSLOT_CLASSES >> r->cls & 1u)) {
            continue;
        }
        if (r->offset <= rva && rva + bytes <= r->offset + r->size && n + r->size <= s->length) {
            return s->store + n + (rva - r->offset);
        }
        n += r->size;
    }
    return NULL;
}
/* One byte of slot k's stored bank by its RVA, 0 when slot k has no seat or the layout does not hold it. */
static int pslot_bank_u8(unsigned slot, unsigned rva, unsigned char *out) {
    const unsigned char *at = slot >= 2 && slot <= PILOT_SLOTS && pslots[slot].seated
                                      ? pslot_stored(&pslots[slot], rva, 1)
                                      : NULL;
    if (!at) {
        return 0;
    }
    *out = *at;
    return 1;
}
/* How far slot k's throttle is open (its setpoint), 0 when no controller of its flies a ship. */
static int pslot_throttle(unsigned slot, float *out) {
    const unsigned char *at = NULL;
    if (slot >= 2 && slot <= PILOT_SLOTS && pslots[slot].seated && pslots[slot].controller) {
        at = pslot_stored(&pslots[slot], X4_RVA_PLAYER_INPUT_THROTTLE_SETPOINT, 4);
    }
    if (!at) {
        return 0;
    }
    memcpy(out, at, 4);
    return 1;
}
/* Slot k's throttle opened as far as it was at the save, as X4's constructor does for its own player at a
 * load (0xd83de0): the setpoint, and the bound byte 0, else the next update takes the setpoint from the
 * ship's speed. */
static int pslot_throttle_open(unsigned slot, float setpoint) {
    unsigned char *at = pslot_stored(&pslots[slot], X4_RVA_PLAYER_INPUT_THROTTLE_SETPOINT, 4),
                  *bound = pslot_stored(&pslots[slot], X4_RVA_PLAYER_CONTROLLER_BANK_BOUND, 1);
    if (!pslots[slot].controller || !at || !bound) {
        return 0;
    }
    memcpy(at, &setpoint, 4);
    *bound = 0;
    return 1;
}
static unsigned char *pslot_own_player(unsigned slot) {
    return slot >= 2 && slot <= PILOT_SLOTS ? pslots[slot].player : NULL;
}
static uint64_t pslot_hash(void) {
    uint64_t h = 0xcbf29ce484222325ULL;
    for (unsigned i = 0; i < VPL_REGION_COUNT; i++) {
        const vpl_region *r = &vpl_regions[i];
        if (r->base == VPL_BASE_IMAGE && (PSLOT_CLASSES >> r->cls & 1u)) {
            h = vpl_fnv((const unsigned char *)(X4B(pnat_base, r->offset)), r->size, h);
        }
    }
    return h;
}
/* Release one owned XLib::SharedPtr<U::Component> reference (matches X4's 0xd8e126 / 0xd84a08 sequence).
 * Guarded reads skip synthetic/unmapped addresses in unit tests. */
static void pslot_release_component_ref(unsigned char *object) {
    LONG refs = 0, state = 0;
    void **vtable = NULL;
    void (*release)(void *) = NULL;
    if (!object || !read_local(object + 0x40, &refs, 4) || !read_local(object + 0x44, &state, 4) ||
        refs <= 0 || state != 2) {
        return;
    }
    if (InterlockedDecrement((volatile LONG *)(object + 0x40)) != 0 ||
        InterlockedCompareExchange((volatile LONG *)(object + 0x44), 3, 2) != 2) {
        return;
    }
    if (read_local(object + 0x38, &vtable, 8) && vtable && read_local(vtable, &release, 8) && release) {
        release(object + 0x38);
    }
}
/* Release and zero every owned pointer region (environment_zone) in `store` before overwriting or ending a seat. */
static void pslot_store_release_pointers(unsigned char *store, unsigned length) {
    unsigned n = 0;
    if (!store || !length) {
        return;
    }
    for (unsigned i = 0; i < VPL_REGION_COUNT; i++) {
        const vpl_region *r = &vpl_regions[i];
        if (r->base != VPL_BASE_IMAGE || !(PSLOT_CLASSES >> r->cls & 1u)) {
            continue;
        }
        if (n + r->size > length) {
            return;
        }
        if (r->pointer && r->size == 8) {
            unsigned char *object = NULL;
            memcpy(&object, store + n, 8);
            memset(store + n, 0, 8);
            pslot_release_component_ref(object);
        }
        n += r->size;
    }
}
/* Zero every pointer region and its paired environment flags in `store` without dereferencing. */
static void pslot_store_zero_pointers(unsigned char *store, unsigned length) {
    unsigned n = 0;
    if (!store || !length) {
        return;
    }
    for (unsigned i = 0; i < VPL_REGION_COUNT; i++) {
        const vpl_region *r = &vpl_regions[i];
        if (r->base != VPL_BASE_IMAGE || !(PSLOT_CLASSES >> r->cls & 1u)) {
            continue;
        }
        if (n + r->size > length) {
            return;
        }
        if (r->pointer || r->offset == PNAT_HIGHWAY) {
            memset(store + n, 0, r->size);
        }
        n += r->size;
    }
}
/* Slot k's first block: SIM from the canonical block (except environment and its refcounted environment_zone
 * pointer, which start zeroed so UpdateEnvironment populates and addrefs slot k's own zone without aliasing
 * slot 1's SharedPtr), DEVICE zero, LOCAL fixed (controls started 0x2f4b7e0 = 1, no deactivation share,
 * PlayerController contexts requested 0x2f4b829 = 1). */
static unsigned pslot_store_init(unsigned char *store) {
    unsigned n = 0;
    for (unsigned i = 0; i < VPL_REGION_COUNT; i++) {
        const vpl_region *r = &vpl_regions[i];
        if (r->base != VPL_BASE_IMAGE || !(PSLOT_CLASSES >> r->cls & 1u)) {
            continue;
        }
        if (n + r->size > VPL_BLOCK_MAX) {
            return 0;
        }
        if (r->cls == VPL_SIM && !r->pointer && r->offset != PNAT_HIGHWAY) {
            memcpy(store + n, (const void *)(X4B(pnat_base, r->offset)), r->size);
        } else {
            memset(store + n, 0, r->size);
        }
        if (r->offset == 0x2f4b7e0u || r->offset == 0x2f4b829u) {
            store[n] = 1;
        }
        n += r->size;
    }
    return n;
}

/* ---- Answers at a scope's exit ---- */

static unsigned char pslot_assist(void *controller) {
    void **vtable = *(void ***)controller;
    return ((unsigned char (*)(void *, unsigned char))vtable[49])(controller, 0);
}
/* The global part of d8dd50 (the +0xd1 test stays live): autopilot, or no flight
 * control with assist outside a highway. Read in the scope that owns the globals. */
static unsigned char pslot_global_part(void *controller) {
    if (*(volatile uint64_t *)(X4B(pnat_base, PNAT_AUTOPILOT))) {
        return 1;
    }
    return !*PNAT_U8(PNAT_FLIGHT) && pslot_assist(controller) && !*PNAT_U8(PNAT_HIGHWAY);
}
/* The same parts as bits (status s<k>=): a slot whose answer differs between clients names its part. */
static unsigned pslot_global_parts(void *controller) {
    return (*(volatile uint64_t *)(X4B(pnat_base, PNAT_AUTOPILOT)) ? 1u : 0u) |
           (*PNAT_U8(PNAT_FLIGHT) ? 2u : 0u) | (pslot_assist(controller) ? 4u : 0u) |
           (*PNAT_U8(PNAT_HIGHWAY) ? 8u : 0u);
}

/* Slot k's answers for readers outside its scope: the stock getters run in the scope that
 * owns the state, at its exit; the state changes only inside it. */
static void pslot_take_answers(pslot_slot *s) {
    void **vtable = *(void ***)s->controller;
    s->assist[0] = ((unsigned char (*)(void *, unsigned char))vtable[49])(s->controller, 0);
    s->assist[1] = ((unsigned char (*)(void *, unsigned char))vtable[49])(s->controller, 1);
    s->agent_mode = ((unsigned char (*)(void *))vtable[50])(s->controller);
    s->no_highway = !*PNAT_U8(PNAT_HIGHWAY);
    memcpy(&s->throttle, (const void *)(X4B(pnat_base, 0x2f4b764u)), 4);
}
static void pslot_set_routes(pslot_slot *s, int live) {
    for (unsigned i = 0; i < 3; i++) {
        InterlockedExchangePointer(&s->vt.route[i], live           ? pslot_fn.original[i]
                                                    : s->authority ? pslot_fn.agent[i]
                                                                   : pslot_fn.player[i]);
    }
}

/* ---- Failures (C twin of scope.rs) ---- */

static const char *pslot_leave_named(const char *why) {
    const size_t n = why ? strlen(why) : 0;
    if (!pslot_leave_last || n < 6 || strcmp(why + n - 6, "_leave")) {
        return why;
    }
    for (unsigned i = 0; i < PSLOT_LEAVE_NAMES; i++) {
        if (pslot_leave_names[i].why == why && pslot_leave_names[i].check == pslot_leave_last) {
            return pslot_leave_names[i].text;
        }
        if (pslot_leave_names[i].why) {
            continue;
        }
        snprintf(pslot_leave_names[i].text, sizeof(pslot_leave_names[i].text), "%s:%s", why,
                 pslot_leave_last);
        pslot_leave_names[i].check = pslot_leave_last;
        pslot_leave_names[i].why = why;
        return pslot_leave_names[i].text;
    }
    return why;
}
static void pslot_async(const char *why) {
    why = pslot_leave_named(why);
    if (!strcmp(pslot_why, "-")) {
        pslot_why = why;
    }
    pslot_failed = 1;
    pnat_async_fail(why);
}
static int pslot_fail(const char *why) {
    why = pslot_leave_named(why);
    pslot_stage = "failed";
    if (!strcmp(pslot_why, "-")) {
        pslot_why = why;
    }
    pslot_failed = 1;
    return 0;
}

/* ---- Enter and leave (C twin of scope.rs) ---- */

static int pslot_enter(unsigned k) {
    pslot_slot *s = k >= 2 && k <= PILOT_SLOTS ? &pslots[k] : NULL;
    unsigned char *universe = NULL, *now = NULL;
    if (!pres_open) {
        hud_join(); /* a UI move on the helper holds the presentation scope over the same bytes */
    }
    if (!s || !s->player || !s->length || pstk_scope_slot || pres_open || !pslot_frame_thread() ||
        !vpl_reentry_clear(pnat_base) || !read_local(X4B(pnat_base, VPL_UNIVERSE), &universe, 8) ||
        !universe || !read_local(universe + VPS_SINGLETON, &now, 8) || !now || now != pslot_p1) {
        if (s) {
            InterlockedIncrement64(&s->refused);
        }
        return 0;
    }
    x4ppath_scope_begins(); /* a pathing pass beside the scripts reads what is swapped next */
    /* The canonical controller only while it is X4's live one (X4 deletes it at an eject, a stand-up). */
    {
        unsigned char *canonical = pnat_controller;
        if (canonical && (!pnat_fn.controller || (unsigned char *)pnat_fn.controller(
                                                         X4B(pnat_base, PNAT_CONTROLLER_KEY)) != canonical)) {
            canonical = NULL;
            InterlockedIncrement64(&pslot_canonical_gone);
        }
        pslot_g1 = canonical ? pslot_global_part(canonical) : 0;
    }
    pslot_scope_hash = pslot_hash();
    if (pslot_exchange(s->store, s->length) < 0) {
        InterlockedIncrement64(&s->refused);
        return 0;
    }
    if (pfslot_armed) {
        pslot_bank_hash = pfslot_bank_hash_live();
        pfslot_bank_exchange(k);
    }
    *(unsigned char *volatile *)(universe + VPS_SINGLETON) = s->player;
    pstk_scope_slot = k;
    InterlockedExchange(&pslot_in_scope, 1);
    pstk_fly_enter(k); /* slot k's own flight options (players/input/pilot_stock/c_kept_flight.h) */
    pslot_post_enter(k, s); /* ship k's pilot post answers P_k inside the scope */
    mpp_active_enter(k, 0); /* slot k's active mission (players/missions/mission_owners.h) */
    rsch_slot_enter(k); /* a slot of X4's player faction reads and adds to the one shared research list */
    if (s->controller) {
        pslot_set_routes(s, 1);
    }
    InterlockedIncrement64(&s->scopes);
    return 1;
}
static int pslot_leave(unsigned k) {
    pslot_slot *s = &pslots[k];
    unsigned char *universe = NULL, *now = NULL, *parent = NULL;
    void *vector[3];
    int ok = 1;
    const char *bad = NULL;
    if (k < 2 || k > PILOT_SLOTS || pstk_scope_slot != k || !pslot_frame_thread()) {
        pslot_leave_last = "scope";
        InterlockedIncrement64(&pslot_leave_fails);
        return 0;
    }
    if (!read_local(X4B(pnat_base, VPL_UNIVERSE), &universe, 8) || !universe ||
        !read_local(universe + VPS_SINGLETON, &now, 8) || now != s->player) {
        ok = 0;
        bad = "singleton";
    }
    memcpy(&parent, s->player + 0x70, 8);
    memcpy(vector, s->player + 0x308, sizeof(vector));
    /* No seat, no parent and its own vector (pslot_unseat_player: dead, or between two seats): as it should be. */
    const int seatless = !s->seated && !parent && vector[0] != (void *)&s->vector[0];
    if (seatless) {
        InterlockedIncrement64(&pslot_leave_seatless);
    } else if (parent != pslot_at(s)) {
        ok = 0;
        if (!bad) {
            bad = "parent";
        }
        pslot_leave_parent_id = pslot_leave_at_id = 0;
        if (parent) {
            (void)read_local(parent + 8, &pslot_leave_parent_id, 8);
        }
        if (pslot_at(s)) {
            (void)read_local(pslot_at(s) + 8, &pslot_leave_at_id, 8);
        }
    }
    const unsigned held = s->ship ? s->post + 1 : 0;
    if (!seatless && (vector[0] != (void *)&s->vector[0] || vector[1] != (void *)&s->vector[held])) {
        ok = 0;
        if (!bad) {
            bad = "vector";
        }
    }
    if (!vpl_reentry_clear(pnat_base)) {
        ok = 0;
        if (!bad) {
            bad = "reentry";
        }
    }
    if (s->controller) {
        s->authority = pslot_global_part(s->controller);
        s->auth_parts = pslot_global_parts(s->controller);
        pslot_take_answers(s);
        pslot_set_routes(s, 0);
    }
    pstk_fly_leave();
    pslot_post_leave(k, s);
    mpp_active_leave(k, 1);
    rsch_slot_leave(k);
    if (universe) {
        *(unsigned char *volatile *)(universe + VPS_SINGLETON) = pslot_p1;
    }
    if (pslot_exchange(s->store, s->length) < 0) {
        ok = 0;
        if (!bad) {
            bad = "store";
        }
    }
    if (pfslot_armed) {
        pfslot_bank_exchange(k);
        if (pfslot_bank_hash_live() != pslot_bank_hash) {
            ok = 0;
            if (!bad) {
                bad = "bank";
            }
        }
    } /* the canonical walking bank back */
    pstk_scope_slot = 0;
    InterlockedExchange(&pslot_in_scope, 0);
    if (pslot_hash() != pslot_scope_hash) {
        ok = 0;
        if (!bad) {
            bad = "hash";
        }
    } /* the canonical bytes came back unchanged */
    pslot_leave_last = ok ? NULL : bad;
    if (!ok) {
        InterlockedIncrement64(&pslot_leave_fails);
        pslot_leave_slot = k;
        if (bad && !strcmp(bad, "parent") && pslot_moved_note) {
            pslot_moved_note(k); /* X4 connected P_k? named there (stop 222) */
        }
    }
    return ok;
}
/* pslot_enter's conditions without entering (pilot_foot_body asks it from inside X4's KillRecursive). */
static int pslot_can_enter(unsigned k) {
    pslot_slot *s = k >= 2 && k <= PILOT_SLOTS ? &pslots[k] : NULL;
    unsigned char *universe = NULL, *now = NULL;
    return s && s->player && s->length && !pstk_scope_slot && !pres_open && pslot_frame_thread() &&
           pnat_base && vpl_reentry_clear(pnat_base) &&
           read_local(X4B(pnat_base, VPL_UNIVERSE), &universe, 8) && universe &&
           read_local(universe + VPS_SINGLETON, &now, 8) && now == pslot_p1;
}
