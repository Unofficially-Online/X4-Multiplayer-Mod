/* Mission owners, part: AI frames of a slot's own entities. */

/* ---- AI frames of a slot's own entities (native_gate_missions_per_player_ai_frames) ---- */

/* An AI frame whose entity is slot k's player, a child of it, or aboard the ship slot k is seated in
 * (k >= 2) runs in slot k's scope with slot k's faction. It is not an owned mission frame. A scope that
 * cannot open now is not asked for: the frame runs as before, counted. */
/* The switch (gate.mpp_ai_frames, before step 1); the counters are interlocked. */
static int mpp_ai_on;
static volatile LONG64 mpp_ai_frames, mpp_ai_entered, mpp_ai_inside, mpp_ai_conflicts, mpp_ai_refused,
        mpp_ai_aboard, mpp_ai_scrapped;
/* The slot (2..N) seated in `ship` (its player flies it), else 0. */
static unsigned mpp_ai_seat_of(uintptr_t ship) {
    for (unsigned i = 2; ship && i <= PILOT_SLOTS; i++) {
        if (pslots[i].player && pslots[i].seated && !pslots[i].walking && (uintptr_t)pslots[i].ship == ship) {
            return i;
        }
    }
    return 0;
}
/* ---- A company's own ships and stations (native_gate_company_ai_frames) ---- */

/* Own companies: an AI frame whose entity and the ship or station it serves (its first ancestor of X4's
 * controllables within MPP_AI_ABOARD_DEPTH parent steps, mpp_cmd_is_ship) are both owned by slot k's own
 * company runs in slot k's scope, as a frame aboard slot k's seated ship does: X4's player-owned branches
 * (blacklists, fight rules, restock, the player trader) answer for that company. Slot k's company is the
 * faction its scope puts in (mpp_faction_of) while that is a pool faction x4lan_player<k>: a shared
 * company is X4's player faction, never a pool one, so nothing changes there, nor for player 1's own ships
 * or an NPC's. Read from the simulation only (the owners and the slot table, once a step). The frame
 * thread alone: the table is plain memory, so a frame on another thread is an NPC's as before, counted
 * (mpp_ai_company_thread, wanted 0). */
static struct {
    int on, any;
    volatile LONG64 found, thread;
    uint64_t step; /* stats.issued + 1 when read; 0 not read */
    void *of[PILOT_SLOTS + 1];
} mpp_companies;
#define mpp_ai_company_on mpp_companies.on
#define mpp_ai_company mpp_companies.found
#define mpp_ai_company_thread mpp_companies.thread
static int fpres_pool_faction(const unsigned char *faction);
static int mpp_cmd_is_ship(const unsigned char *component);
/* 1 when some slot 2..N has a company of its own this step. */
static int mpp_ai_companies_read(void) {
    if (mpp_companies.step != stats.issued + 1u) {
        mpp_companies.step = stats.issued + 1u;
        mpp_companies.any = 0;
        for (unsigned k = 0; k <= PILOT_SLOTS; k++) {
            void *own = k >= 2 && pslots[k].player ? mpp_faction_of(k) : NULL;
            mpp_companies.of[k] = own && fpres_pool_faction((const unsigned char *)own) ? own : NULL;
            mpp_companies.any |= mpp_companies.of[k] != NULL;
        }
        void *volatile *const cell = mpp_faction_cell(); /* player 1's, also inside another slot's scope */
        mpp_companies.of[1] = mpp_faction_open ? mpp_faction_saved : cell ? *cell : NULL;
    }
    return mpp_companies.any;
}
/* The true owner's faction; 0 none. A ship or station and a person keep it at different places
 * (X4_OFF_OBJECT_TRUE_OWNER, X4_OFF_ENTITY_OWNER): the object's own getter says at which, any other getter gives
 * none. Read, not called. */
static uintptr_t mpp_true_owner(uintptr_t object) {
    uintptr_t vtable = 0, getter = 0, owner = 0;
    uint64_t code = 0;
    if (!script_rng_read((const void *)object, &vtable, 8) || !vtable ||
        !script_rng_read((const void *)(vtable + 8u * X4_SLOT_COMPONENT_OWNER), &getter, 8) ||
        !script_rng_read((const void *)getter, &code, 8)) {
        return 0;
    }
    const unsigned at = code == MPP_OWNER_GETTER(X4_OFF_OBJECT_TRUE_OWNER) ? X4_OFF_OBJECT_TRUE_OWNER
                        : code == MPP_OWNER_GETTER(X4_OFF_ENTITY_OWNER)    ? X4_OFF_ENTITY_OWNER
                                                                           : 0;
    return at && script_rng_read((const void *)(object + at), &owner, 8) ? owner : 0;
}
/* The ship or station this object is or is aboard: its first ancestor of that class; 0 none. */
static uintptr_t mpp_controllable_of(uintptr_t object) {
    for (unsigned depth = 0; object && depth <= MPP_AI_ABOARD_DEPTH; depth++) {
        if (mpp_cmd_is_ship((const unsigned char *)object)) {
            return object;
        }
        uintptr_t up = 0;
        if (!script_rng_read((const void *)(object + MPP_AI_PARENT), &up, 8) || up == object) {
            break;
        }
        object = up;
    }
    return 0;
}
/* The slot (2..N) whose own company owns this object and the ship or station it is or serves; 1 for player 1's
 * company while another slot has one of its own; 0 none. The frame thread. */
static unsigned mpp_company_whose(uintptr_t entity) {
    const uintptr_t owner = entity && mpp_ai_companies_read() ? mpp_true_owner(entity) : 0;
    if (!owner) {
        return 0;
    }
    unsigned k = 2;
    while (k <= PILOT_SLOTS && (uintptr_t)mpp_companies.of[k] != owner) {
        k++;
    }
    if (k > PILOT_SLOTS) {
        return (uintptr_t)mpp_companies.of[1] == owner; /* else an NPC's, or a shared company's */
    }
    /* not company k's crew aboard somebody else's ship or station */
    const uintptr_t object = mpp_controllable_of(entity);
    return object && mpp_true_owner(object) == owner ? k : 0;
}
/* The slot (2..N) whose own company owns this AI entity and the controllable it serves; 0 none. */
static unsigned mpp_ai_company_of(uintptr_t entity) {
    if (!mpp_ai_company_on || !entity) {
        return 0;
    }
    if (!pslot_frame_thread()) {
        InterlockedIncrement64(&mpp_ai_company_thread);
        return 0;
    }
    const unsigned k = mpp_company_whose(entity);
    if (k < 2) {
        return 0; /* an NPC's, player 1's, or a shared company's: as before */
    }
    InterlockedIncrement64(&mpp_ai_company);
    return k;
}
/* All three presentation paths check the same context before walking an AI entity's parents. */
static uintptr_t mpp_ai_entity(uintptr_t context) {
    uintptr_t vtable = 0, entity = 0;
    if (!context || !script_rng_read((const void *)context, &vtable, 8) ||
        vtable != (uintptr_t)(X4P(SCRIPT_RNG_AI_VT)) ||
        !script_rng_read((const void *)(context + MPP_AI_ENTITY), &entity, 8)) {
        return 0;
    }
    return entity;
}
/* X4's order that has a ship taken apart (a sold one, at the yard) waits while 'the player' is aboard and puts them off
 * after two minutes. It asks for one player, X4's own. So the order runs for the first slot 2..N on foot in that ship, one
 * after the other until none is left: without it the ship is taken apart with them inside. Any other script of a ship a
 * slot only walks in stays as it was. 0 none. */
#define MPP_AI_SCRAP_ORDER "order.build.recycle"
static unsigned mpp_ai_scrap_of(uintptr_t context, uintptr_t entity) {
    char name[96];
    unsigned k = 2;
    while (k <= PILOT_SLOTS && !(pslots[k].player && pslots[k].seated && pslots[k].walking)) {
        k++;
    }
    if (k > PILOT_SLOTS || !ai_script_with(script_rng_read, (void *)context, name) ||
        strcmp(name, MPP_AI_SCRAP_ORDER) != 0) {
        return 0;
    }
    const unsigned char *const ship = pveh_ship_from((unsigned char *)entity);
    for (; ship && k <= PILOT_SLOTS; k++) {
        if (pslots[k].player && pslots[k].seated && pslots[k].walking &&
            pveh_ship_from(pslot_at(&pslots[k])) == ship) {
            InterlockedIncrement64(&mpp_ai_scrapped);
            return k;
        }
    }
    return 0;
}
/* The slot (2..N) whose player is this AI script context's entity or that entity's parent, or whose seated
 * ship the entity is aboard, or who walks in the ship this order has taken apart, or (own companies) whose
 * company owns the entity and the controllable it serves; 0 none. */
static unsigned mpp_ai_slot_of(uintptr_t context) {
    uintptr_t parent = 0;
    unsigned k = 2;
    while (k <= PILOT_SLOTS && !pslots[k].player) {
        k++;
    }
    if (k > PILOT_SLOTS || !context) {
        return 0; /* no slot 2..N has a player: nothing is read */
    }
    const uintptr_t entity = mpp_ai_entity(context);
    if (!entity) {
        return 0;
    }
    for (unsigned i = k; i <= PILOT_SLOTS; i++) {
        if (pslots[i].player && (uintptr_t)pslots[i].player == entity) {
            return i;
        }
    }
    if (!script_rng_read((const void *)(entity + MPP_AI_PARENT), &parent, 8) || !parent) {
        return mpp_ai_company_of(entity);
    }
    for (unsigned i = k; i <= PILOT_SLOTS; i++) {
        if (pslots[i].player && (uintptr_t)pslots[i].player == parent) {
            return i;
        }
    }
    for (unsigned depth = 1; parent && depth <= MPP_AI_ABOARD_DEPTH; depth++) {
        const unsigned seat = mpp_ai_seat_of(parent);
        if (seat) {
            InterlockedIncrement64(&mpp_ai_aboard);
            return seat;
        }
        uintptr_t up = 0;
        if (!script_rng_read((const void *)(parent + MPP_AI_PARENT), &up, 8) || up == parent) {
            break;
        }
        parent = up;
    }
    const unsigned walks = mpp_ai_scrap_of(context, entity);
    return walks ? walks : mpp_ai_company_of(entity);
}
/* What a player's own AI scripts show is that player's: slot k's while its scope is open, slot 1's for X4's
 * own player and its children outside every scope. Presentation only; the frame thread. */
static volatile LONG64 mpp_ai_show_frames, mpp_ai_show1_frames;
static unsigned mpp_ai_show_enter(unsigned k) {
    if (k < 1 || k > PILOT_SLOTS || !pslot_frame_thread()) {
        return 0;
    }
    ++mpp_ai_show_depth[k];
    InterlockedIncrement64(k == 1 ? &mpp_ai_show1_frames : &mpp_ai_show_frames);
    return MPP_FRAME_AI_SHOW | (k << MPP_FRAME_AI_SHOW_SHIFT);
}
static void mpp_ai_show_leave(unsigned code) {
    const unsigned k = (code >> MPP_FRAME_AI_SHOW_SHIFT) & 0xfu;
    if (k >= 1 && k <= PILOT_SLOTS && mpp_ai_show_depth[k]) {
        --mpp_ai_show_depth[k];
    }
}
/* 1: this AI script context's entity is X4's own player, a child of it (its ship computer), or aboard player 1's
 * piloted ship. */
static int mpp_ai_slot1_of(uintptr_t context) {
    uintptr_t parent = 0;
    const uintptr_t entity = pslot_p1 ? mpp_ai_entity(context) : 0;
    if (!entity) {
        return 0;
    }
    if (entity == (uintptr_t)pslot_p1) {
        return 1;
    }
    if (!script_rng_read((const void *)(entity + MPP_AI_PARENT), &parent, 8) || !parent) {
        return 0;
    }
    if (parent == (uintptr_t)pslot_p1) {
        return 1;
    }
    const uintptr_t ship1 =
            pilot_slots[0].resolved ? (uintptr_t)mpp_cmd_component(pilot_slots[0].runtime) : 0;
    for (unsigned depth = 1; ship1 && parent && depth <= MPP_AI_ABOARD_DEPTH; depth++) {
        if (parent == ship1) {
            return 1;
        }
        uintptr_t up = 0;
        if (!script_rng_read((const void *)(parent + MPP_AI_PARENT), &up, 8) || up == parent) {
            break;
        }
        parent = up;
    }
    return 0;
}
/* Presentation-only company slot for an autonomous fleet ship/station in own-companies mode; 0 in coop or NPCs. */
static unsigned mpp_ai_company_present_of(uintptr_t context) {
    unsigned guest = 2;
    while (guest <= PILOT_SLOTS && !pslots[guest].player) {
        guest++;
    }
    if (guest > PILOT_SLOTS || !mpp_faction_of) {
        return 0;
    }
    uintptr_t cur = mpp_ai_entity(context), owner = 0;
    for (unsigned depth = 0; cur && depth <= MPP_AI_ABOARD_DEPTH; depth++) {
        if (mpp_cmd_is_ship((const unsigned char *)cur)) {
            if (!script_rng_read((const void *)(cur + X4_OFF_OBJECT_TRUE_OWNER), &owner, 8)) {
                owner = 0;
            }
            break;
        }
        uintptr_t up = 0;
        if (!script_rng_read((const void *)(cur + MPP_AI_PARENT), &up, 8) || up == cur) {
            break;
        }
        cur = up;
    }
    if (!owner) {
        return 0;
    }
    unsigned matched = 0, matches = 0, has_other = 0;
    for (unsigned s = 1; s <= PILOT_SLOTS; s++) {
        if (s == 1 ? !pslot_p1 : !pslots[s].player) {
            continue;
        }
        const uintptr_t f = (uintptr_t)mpp_faction_of(s);
        if (!f) {
            continue;
        }
        if (f == owner) {
            matched = s;
            matches++;
        } else {
            has_other = 1;
        }
    }
    return matches == 1 && has_other ? matched : 0u;
}
/* The AI entity can be a crew member several levels below a fleet ship. */
static unsigned mpp_ai_cmd_of(uintptr_t context) {
    uintptr_t entity = mpp_cmd_notes ? mpp_ai_entity(context) : 0;
    for (unsigned depth = 0; entity && depth <= MPP_AI_ABOARD_DEPTH; depth++) {
        const unsigned k = mpp_cmd_slot_of_object(entity);
        if (k) {
            return k;
        }
        uintptr_t up = 0;
        if (!script_rng_read((const void *)(entity + MPP_AI_PARENT), &up, 8) || up == entity) {
            break;
        }
        entity = up;
    }
    return 0;
}
/* An AI frame begins (script_rng_enter). Its code is passed to mpp_frame_leave. */
static unsigned mpp_ai_frame_enter_slot(uintptr_t context);
static unsigned mpp_ai_frame_enter(uintptr_t context) {
    const unsigned a1 = mpp_a1_enter(0);
    return mpp_ai_frame_enter_slot(context) | a1;
}
/* Slot k's scope and faction for a frame of its own entities, as it can be opened now. */
static unsigned mpp_ai_frame_enter_slot(uintptr_t context) {
    if (!mpp_armed || !mpp_ai_on) {
        return 0;
    }
    const unsigned k = mpp_ai_slot_of(context);
    /* Slot 1's own: only what it shows. */
    if (k < 2) {
        if (pstk_scope_slot) {
            return 0;
        }
        if (mpp_ai_slot1_of(context)) {
            return mpp_ai_show_enter(1);
        }
        unsigned c = pslot_frame_thread() ? mpp_ai_cmd_of(context) : 0;
        if (!c && pslot_frame_thread()) {
            c = mpp_ai_company_present_of(context);
        }
        if (!c) {
            return 0;
        }
        ++mpp_cmd_show_depth[c];
        InterlockedIncrement64(&mpp_cmd_frames);
        return MPP_FRAME_CMD_SHOW | (c << MPP_FRAME_AI_SHOW_SHIFT);
    }
    InterlockedIncrement64(&mpp_ai_frames);
    const unsigned scope = pstk_scope_slot;
    if (scope == k) {
        InterlockedIncrement64(&mpp_ai_inside);
        return (mpp_faction_enter(k) ? MPP_FRAME_FACTION : 0u) | mpp_ai_show_enter(k);
    }
    if (scope) {
        InterlockedIncrement64(&mpp_ai_conflicts);
        return 0;
    }
    if (!pslots[k].length || pres_open || !vpl_reentry_clear(pnat_base) ||
        !pslot_scope_begin(k, &pslots[k], "ai_frame")) {
        InterlockedIncrement64(&mpp_ai_refused);
        return 0;
    }
    InterlockedIncrement64(&mpp_ai_entered);
    return k | (mpp_faction_enter(k) ? MPP_FRAME_FACTION : 0u) | mpp_ai_show_enter(k);
}
