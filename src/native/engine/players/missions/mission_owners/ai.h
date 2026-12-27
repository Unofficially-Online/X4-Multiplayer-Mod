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
/* The slot (2..N) whose player is this AI script context's entity or that entity's parent, or whose seated ship the
 * entity is aboard, or who walks in the ship this order has taken apart; 0 none. */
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
        return 0;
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
    return mpp_ai_scrap_of(context, entity);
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
    const uintptr_t ship1 = pilot_slots[0].resolved ? (uintptr_t)mpp_cmd_component(pilot_slots[0].runtime) : 0;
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
