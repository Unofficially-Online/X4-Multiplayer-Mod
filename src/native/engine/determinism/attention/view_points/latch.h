/* View points, part: the latch, which objects are view points this step.
 * In step slot 6 of every admitted step the view points are taken for the next steps, the same on every PC:
 *   - with pilot slots: each slot's ship in slot order; a dead slot seated in its spacesuit: that suit;
 *   - without: X4's local player object, or the ship it sits in (native_gate_view_points_source = 'ship').
 * A slot is left out when it is masked or when nobody is at it.
 * When the set or a view point's zone changed, the chains of the old and new view points are recomputed. */

/* ---- Without pilot slots: the player or its ship ---- */

/* native_gate_view_points_source: 'player' latches X4's local player object, 'ship' the ship or station it
 * occupies (x4_player_occupied_container). The player object's position follows the camera on some paths, so
 * a far camera changed levels on one PC; the ship's position is simulation state. Trade-off, the same on
 * every PC: the rules for the player's own interior and the ship it sits in no longer see it inside, so that
 * ship evaluates by distance (level 9 at distance 0). No container (on foot outside): the player object is
 * used and counted (ship_misses=). */
static struct view_points_source view_points_source = {.slot_mask = VIEW_MASK_ALL};
/* gate.view_points_source(name): before the first step, on the frame thread. */
static int view_source_arm(const char *name) {
    int mode = !name                     ? -1
               : !strcmp(name, "player") ? VIEW_SOURCE_PLAYER
               : !strcmp(name, "ship")   ? VIEW_SOURCE_SHIP
                                         : -1;
    if (mode < 0) {
        return 0;
    }
    /* After the first tick or from the reloaded UI, only an identical re-arm is accepted. */
    if (stats.issued || GetCurrentThreadId() != ui_thread) {
        return view_points_source.armed && view_points_source.mode == mode;
    }
    view_points_source.mode = mode;
    view_points_source.armed = 1;
    view_points_source.ship_misses = 0;
    return 1;
}

/* ---- Slots left out ---- */

/* native_gate_view_points_mask (measurement): which pilot slots count, bit k-1 = slot k; without pilot slots
 * bit 0 is the player. A masked slot is left out on every PC, so its surroundings fall to low attention, and
 * every module that follows the latched list follows the reduced list. Not a play mode: a masked player's
 * ship flies the low-attention model and cannot fire. Default: every slot. Status: mask= masked=. */
/* gate.view_points_mask(mask): before the first step, frame thread, after view_arm in 'players' mode. */
static int view_mask_arm(double mask) {
    if (!view_installed || view_mode != VIEW_PLAYERS || stats.issued || GetCurrentThreadId() != ui_thread ||
        !isfinite(mask) || mask < 0 || mask > VIEW_MASK_ALL || floor(mask) != mask) {
        return 0;
    }
    view_points_source.slot_mask = (unsigned)mask;
    view_points_source.masked = 0;
    return 1;
}

/* native_gate_view_present (default on): a slot nobody is at is no view point (the rule:
 * players/input/pilot_inputs.h pilot_slot_someone). The latch that first leaves it out recomputes its ship's chain
 * as a former view point's, and the latch that takes it in again (a handover) raises it as a new one's.
 * Modes: 1 'left' (dropped slots only), 2 'all' (open slots too). Status: present=<mode> nobody=<slots left
 * out at the last latch>/<sum over latches>. */
static unsigned char
        view_slots[VIEW_MAX]; /* the pilot slot of each latched view point (1: also the player object) */
/* gate.view_present(mode): before the first step, on the frame thread, after view_arm in 'players' mode. */
static int view_present_arm(double mode) {
    if (!view_installed || view_mode != VIEW_PLAYERS || stats.issued || GetCurrentThreadId() != ui_thread ||
        (mode != 0 && mode != 1 && mode != 2)) {
        return 0;
    }
    pilot_view_present = (int)mode;
    view_points_source.nobody = 0;
    view_points_source.nobody_mask = 0;
    return 1;
}
/* The index in the latched list of pilot slot `slot`'s view point; -1 none. A slot left out moves the later
 * ones up, so an index is not a slot. */
__attribute__((unused)) static int view_index_of_slot(unsigned slot) {
    for (unsigned i = 0; view_latched && i < view_count && i < VIEW_MAX; i++) {
        if (view_slots[i] == slot) {
            return (int)i;
        }
    }
    return -1;
}

/* ---- A dead slot's suit ---- */

/* A dead slot 2..N seated in its own spacesuit (players/slots/pilot_death.h pdeath_suit_pass) has that suit as its
 * view point, as a living slot has its ship. The death state and the seat change on every PC in the same
 * tick, and a hot join refuses a tick with a dead slot, so the set stays the same everywhere. Slot 1's suit
 * is X4's own player's. */
static x4_component view_dead_suit(unsigned k, uint64_t *runtime) {
    if (!pdeath_armed || k < 2 || k > PILOT_SLOTS) {
        return x4_component_none();
    }
    const pdeath_slot *d = &pdeath_slots[k - 1];
    const pslot_slot *x = &pslots[k];
    if (d->state != PDEATH_DEAD || !d->in_suit || !x->seated || !x->ship || !x->runtime) {
        return x4_component_none();
    }
    *runtime = x->runtime;
    return x4_component_from_pointer(x->ship);
}
/* Who walks without a ship keeps attention around the ship or station they stand in, never their own dying ship. */
static x4_component view_walk_container(unsigned k, uint64_t *runtime) {
    if (!view_walks_shipless(k)) {
        return x4_component_none();
    }
    const x4_component container = view_class_of(view_slot_parent(k), X4_CLASS_ID_CONTAINER);
    if (x4_is_null(container)) {
        return x4_component_none();
    }
    const x4_u64 there = x4_component_runtime_id(container);
    if (!there.ok || !there.value || (k == 1 && there.value == pilot_slots[0].runtime)) {
        return x4_component_none();
    }
    *runtime = there.value;
    return container;
}

/* `container` carries the ship `own`: it is docked there, below one of its docking bays. */
static int view_carries(x4_component container, x4_component own) {
    for (unsigned depth = 0; !x4_is_null(own) && depth < VIEW_CLASS_SEARCH_DEPTH; ++depth) {
        if (x4_same(own, container)) {
            return 1;
        }
        own = x4_component_parent(own);
    }
    return 0;
}

/* On foot, the station or ship a player stands in is their view point unless it carries their own ship. A ship that
 * flew off without them kept the point while it was still in the station's zone: a few km away the station fell
 * asleep, X4 took its inner rooms away and put the player who stood in one into space. */
static x4_component view_follow(unsigned slot, x4_component ship, uint64_t *id) {
    const x4_component container = view_class_of(view_slot_parent(slot), X4_CLASS_ID_CONTAINER);
    if (x4_is_null(container) || x4_same(container, ship)) {
        return x4_component_none();
    }
    const x4_component zone = view_zone_of(container);
    if (x4_is_null(zone) || (x4_same(zone, view_zone_of(ship)) && view_carries(container, ship))) {
        return x4_component_none();
    }
    const x4_u64 there = x4_component_runtime_id(container);
    if (!there.ok || !there.value) {
        return x4_component_none();
    }
    *id = there.value;
    return container;
}

#ifdef PTELE_ROOM_SUPPORT
static x4_component view_arrival_player(unsigned index, x4_component object) {
    if (!ptele_room_entry || !ptele_installed || ptele_failed || index >= view_count) {
        return x4_component_none();
    }
    const unsigned k = view_slots[index];
    if (k < 2 || k > PILOT_SLOTS || !ptele_slots[k].room || !pslots[k].walking) {
        return x4_component_none();
    }
    x4_component room = view_slot_parent(k);
    if (x4_is_null(room) || x4_component_pointer(room) != pslots[k].walk_room) {
        return x4_component_none();
    }
    const x4_u64 id = x4_component_runtime_id(room);
    if (!id.ok || id.value != ptele_slots[k].room) {
        return x4_component_none();
    }
    for (unsigned depth = 0; !x4_is_null(room) && depth < 17; ++depth) {
        if (x4_same(room, object)) {
            return x4_component_from_pointer(pslots[k].player);
        }
        if (!x4_component_read_parent(room, &room)) {
            break;
        }
    }
    return x4_component_none();
}

static int view_latch_arrivals(const view_latch_set *set) {
    int changed = 0;
    uint64_t arrivals[VIEW_MAX] = {0};
    if (ptele_room_entry && ptele_installed && !ptele_failed) {
        for (unsigned i = 0; i < set->count; ++i) {
            const unsigned k = set->slots[i];
            if (k > 1 && k <= PILOT_SLOTS && pslots[k].walking && pslots[k].walk_room &&
                ptele_slots[k].room) {
                const x4_u64 id = x4_component_runtime_id(x4_component_from_pointer(pslots[k].walk_room));
                if (id.ok && id.value == ptele_slots[k].room) {
                    arrivals[i] = id.value;
                }
            }
            changed |= arrivals[i] != view_arrival.ids[i];
        }
    }
    memcpy(view_arrival.ids, arrivals, sizeof(arrivals));
    return changed;
}
#endif

/* ---- The latch ---- */

/* With pilot slots: each slot's ship, or a dead slot's suit, in slot order, without the slots left out. */
static void view_latch_slots(uint64_t tick, view_latch_set *set) {
    set->source = 1;
    for (unsigned i = 0; i < pilot_slot_count && i < VIEW_MAX; i++) {
        const pilot_slot *slot = &pilot_slots[i];
        uint64_t want = slot->runtime;
        x4_component object = slot->resolved ? x4_component_from_pointer(slot->object) : x4_component_none();
        int suit = 0;
        if (!pilot_slot_someone(i + 1, tick)) { /* native_gate_view_present */
            ++view_points_source.nobody;
            set->nobody |= 1u << i;
            continue;
        }
        if (x4_is_null(object)) {
            object = view_dead_suit(i + 1, &want);
            suit = !x4_is_null(object);
            if (!suit) {
                object = view_walk_container(i + 1, &want);
                if (x4_is_null(object)) {
                    continue;
                }
            }
        }
        if (!((view_points_source.slot_mask >> i) & 1u)) {
            ++view_points_source.masked;
            continue;
        }
        const x4_u64 id = x4_component_runtime_id(object);
        if (!id.ok || id.value != want) {
            ++view_points_counts.unreadable;
            continue;
        }
        uint64_t runtime = id.value;
        if (!suit) {
            const x4_component container = view_follow(i + 1, object, &runtime);
            if (!x4_is_null(container)) {
                object = container;
                ++set->followed;
            }
        }
        set->points[set->count] = object;
        set->ids[set->count] = runtime;
        set->slots[set->count] = (unsigned char)(i + 1);
        ++set->count;
        set->suits += suit;
    }
}

/* Without pilot slots: X4's local player object, or the container it occupies. */
static void view_latch_player(view_latch_set *set) {
    set->source = 2;
    x4_component point = x4_universe_player(x4_universe_get());
    if (!x4_is_null(point) && view_points_source.mode == VIEW_SOURCE_SHIP) {
        const x4_component container = x4_player_occupied_container(point);
        if (!x4_is_null(container)) {
            point = container;
            set->source = 3;
        } else {
            ++view_points_source.ship_misses;
        }
    }
    if (!x4_is_null(point) && !(view_points_source.slot_mask & 1u)) {
        ++view_points_source.masked;
        point = x4_component_none();
    }
    if (x4_is_null(point)) {
        return;
    }
    const x4_u64 id = x4_component_runtime_id(point);
    if (id.ok) {
        set->points[0] = point;
        set->ids[0] = id.value;
        set->slots[0] = 1;
        set->count = 1;
    }
}

/* Each point's zone, and the zone it left when it is the same point in another sector than at the last latch
 * (and that zone still lives), and the zone it came into. 1 when a point or its zone differs from the last latch. */
static int view_latch_zones(view_latch_set *set) {
    int changed = 0;
    for (unsigned i = 0; i < set->count; i++) {
        set->zones[i] = view_zone_of(set->points[i]);
        if (!x4_is_null(set->zones[i])) {
            const x4_u64 zone_id = x4_component_runtime_id(set->zones[i]);
            set->zone_ids[i] = zone_id.ok ? zone_id.value : 0;
        }
        const x4_component old = view_points_latched.previous_zone[i];
        if (view_latched && i < view_count && x4_same(set->points[i], view_points[i]) &&
            set->ids[i] == view_ids[i] && !x4_is_null(set->zones[i]) && !x4_is_null(old) &&
            !x4_same(set->zones[i], old)) {
            const x4_u64 was = x4_component_runtime_id(old);
            if (was.ok && was.value && was.value == view_points_latched.previous_zone_id[i] &&
                !x4_same(view_class_of(old, X4_CLASS_SECTOR),
                         view_class_of(set->zones[i], X4_CLASS_SECTOR))) {
                set->left[i] = old;
            }
        }
        if (!x4_same(set->points[i], view_points[i]) ||
            !x4_same(set->zones[i], view_points_latched.previous_zone[i])) {
            set->entered[i] = set->zones[i];
            changed = 1;
        }
    }
    return changed;
}

/* The new set becomes the latched set; the old one is kept as the previous set when it changed. */
static void view_latch_store(const view_latch_set *set, int changed) {
    if (changed) {
        for (unsigned i = 0; i < view_count; i++) {
            view_points_latched.previous[i] = view_points[i];
            view_points_latched.previous_ids[i] = view_ids[i];
        }
        view_points_latched.previous_count = view_count;
    }
    memcpy(view_points, set->points, sizeof(view_points));
    memcpy(view_ids, set->ids, sizeof(view_ids));
    view_count = set->count;
    view_points_latched.source = set->source;
    view_points_latched.suits = set->suits;
    view_points_latched.followed = set->followed;
    view_points_latched.follow_latches += set->followed != 0;
    memcpy(view_slots, set->slots, sizeof(view_slots));
    view_points_source.nobody_mask = set->nobody;
    memcpy(view_points_latched.previous_zone, set->zones, sizeof(view_points_latched.previous_zone));
    memcpy(view_points_latched.previous_zone_id, set->zone_ids, sizeof(view_points_latched.previous_zone_id));
    view_latched = 1;
    ++view_points_counts.latches;
}

/* Recompute the chains a changed set touches: the sectors the points left (after the scenes' table), the live
 * player object at the first latch when slots are masked (it answered before), the former points that still
 * live, and the new points; then the neighbours of the zones points came into (of every point's zone when the
 * refresh was owed). */
static void view_latch_refresh(uint64_t tick, const view_latch_set *set, int first, unsigned owed) {
    if (view_before_refresh) {
        view_before_refresh(tick);
        for (unsigned i = 0; i < set->count; i++) {
            if (!x4_is_null(set->left[i])) {
                ++view_points_refresh.sector_moves;
                view_refresh_chain(set->left[i]);
            }
        }
    }
    if ((first || (owed & 2u)) && view_points_source.slot_mask != VIEW_MASK_ALL) {
        const x4_component live = x4_universe_player(x4_universe_get());
        if (!x4_is_null(live)) {
            view_refresh_chain(live);
        }
    }
    for (unsigned i = 0; i < view_points_latched.previous_count; i++) {
        const x4_u64 id = x4_component_runtime_id(view_points_latched.previous[i]);
        if (id.ok && id.value == view_points_latched.previous_ids[i]) {
            view_refresh_chain(view_points_latched.previous[i]);
        }
    }
    for (unsigned i = 0; i < set->count; i++) {
        view_refresh_chain(set->points[i]);
    }
#ifdef PTELE_ROOM_SUPPORT
    for (unsigned i = 0; ptele_room_entry && i < set->count; ++i) {
        if (view_arrival.ids[i]) {
            const x4_component room = x4_component_from_pointer(pslots[set->slots[i]].walk_room);
            if (!x4_is_null(view_arrival_player(i, room))) {
                view_refresh_chain(room);
            }
        }
    }
#endif
    view_refresh_neighbours(owed ? set->zones : set->entered, set->count);
}

/* The phantom players: latch their ships, then recompute the chains of the ships they left and are on now. */
static void view_latch_phantoms(uint64_t tick, int refresh) {
    x4_component former[VIEW_EXTRA_MAX];
    uint64_t former_ids[VIEW_EXTRA_MAX];
    unsigned former_count = 0;
    if (!view_extra_latch(tick, former, former_ids, &former_count) || !refresh || view_mode != VIEW_PLAYERS) {
        return;
    }
    for (unsigned i = 0; i < former_count; i++) {
        const x4_u64 id = x4_component_runtime_id(former[i]);
        if (id.ok && id.value == former_ids[i]) {
            view_refresh_chain(former[i]);
        }
    }
    for (unsigned i = 0; i < view_points_phantom_set.count; i++) {
        view_refresh_chain(view_points_phantom_set.points[i]);
    }
    view_refresh_neighbours(view_points_phantoms.zone, view_points_phantom_set.count);
}

/* Latch this tick's view points. refresh 0 (session/join/join_passes.h: a joiner's latch at its admission, main
 * thread, MoveWorker parked): no attention refresh, which the session made long before; the latch at T+1 then
 * finds the same view points as the session's does. */
static int view_frame_latch(uint64_t tick, int refresh) {
    view_latch_set set;
    /* The points and IDs past the count are not cleared, as before: the whole arrays are stored, and nothing
     * reads past view_count. */
    memset(set.slots, 0, sizeof(set.slots));
    memset(set.zones, 0, sizeof(set.zones));
    memset(set.zone_ids, 0, sizeof(set.zone_ids));
    memset(set.left, 0, sizeof(set.left));
    memset(set.entered, 0, sizeof(set.entered));
    set.count = 0;
    set.source = 0;
    set.suits = 0;
    set.followed = 0;
    set.nobody = 0;
    const int first = !view_latched;
    if (pilot_slot_count) {
        view_latch_slots(tick, &set);
    } else {
        view_latch_player(&set);
    }
    int changed = !view_latched || set.count != view_count;
#ifdef PTELE_ROOM_SUPPORT
    changed |= view_latch_arrivals(&set);
#endif
    if (view_latch_zones(&set)) {
        changed = 1;
    }
    view_latch_store(&set, changed);
    const unsigned owed = view_points_refresh.owed;
    const int refreshing = refresh && (changed || owed) && view_mode == VIEW_PLAYERS;
    if (refreshing && view_refresh_hold && view_refresh_hold()) {
        view_points_refresh.owed = 1u | (first ? 2u : owed & 2u);
        ++view_refresh_holds;
    } else if (refreshing) {
        view_points_refresh.owed = 0;
        view_latch_refresh(tick, &set, first, owed);
    }
    if (view_points_phantoms.players) {
        view_latch_phantoms(tick, refresh);
    }
    vcam_latch(); /* cutscene camera shots noted or ended since the last latch */
    return 1;
}
static int view_frame_locked(uint64_t tick) {
    return view_frame_latch(tick, 1);
}
/* gate.view_points_frame(tick): step slot 6 of every admitted step, frame thread. A failed guard counts as a
 * failure: the next check stops the gate. */
static int view_frame(uint64_t tick) {
    if (!view_installed || !view_lock_ready || !stats.active || GetCurrentThreadId() != ui_thread ||
        tick != stats.issued) {
        view_points_arming.stage = "frame_guard";
        InterlockedIncrement64(&view_failures);
        return 0;
    }
    int ok = 0;
    EnterCriticalSection(&view_lock);
    __try {
        ok = view_frame_locked(tick);
    } __finally {
        LeaveCriticalSection(&view_lock);
    }
    return ok;
}
