/* Pilot inputs, part: each pass, every slot's saved ship to its runtime object and flight chain. */

/* A saved ID's single runtime ID, 0 for none or several (determinism/creation/world_identity.h). */
#ifndef X4MP_RUST_PILOT_INPUTS /* Rust: slot_resolve.rs */
static uint64_t pilot_reverse(uint64_t saved) {
    return world_identity_reverse(saved);
}
#endif
/* A continued game can add or replace a slot whose manifest names a placeholder. MD creates its ship on
 * every client before the pilot window. Bind that ship once, through the renewed hull path. */
#ifndef X4MP_RUST_PILOT_INPUTS /* Rust: state.rs and slot_resolve.rs */
static volatile LONG64 pilot_slots_made;
static int pilot_slot_made(unsigned k, uint64_t runtime) {
    if (!pilot_armed || k < 1 || k > pilot_slot_count || !runtime || stats.issued >= pilot_start) {
        return 0;
    }
    pilot_slot *s = &pilot_slots[k - 1];
    if (s->renewed || s->seen || s->dead || s->resolved || pilot_reverse(s->saved)) {
        return 0;
    }
    s->runtime = runtime;
    s->reversed = 1;
    s->renewed = 1;
    s->why = "made";
    InterlockedIncrement64(&pilot_slots_made);
    return 1;
}
#endif
/* U::HighwayShipController (its kept controller at +0x80) */
#define HIGHWAY_SHIP_CONTROLLER_VTABLE 0x2c3f090u
/* Stock slots resolved without a controller: hulls without an NPC pilot. */
#ifndef X4MP_RUST_PILOT_INPUTS /* Rust: state.rs */
static volatile LONG64 pilot_bare;
#endif

/* ---- The resolve ---- */

/* Where a slot's resolve stopped, for the status (slots status: resolve=slot:why). */
#ifndef X4MP_RUST_PILOT_INPUTS /* Rust: slot_resolve.rs */
static int pilot_resolve_stop(pilot_slot *s, const char *why) {
    s->why = why;
    return 0;
}
static int pilot_resolve(pilot_slot *s, pilot_find_fn find, void *map, const void *player_object) {
    unsigned char *object, *controller = NULL, *agent = NULL, *solver = NULL;
    void *back = NULL;
    uint64_t id = 0;
    s->object = s->agent = s->solver = NULL;
    s->resolved = s->player = 0;
    s->found = NULL;
    s->why = "-";
    if (s->dead) {
        return pilot_resolve_stop(s, "dead"); /* the slot has no ship: its ID stays for the row */
    }
    /* Identities are complete after load: reversed once. */
    if (!s->reversed) {
        s->runtime = pilot_reverse(s->saved);
        s->reversed = 1;
    }
    if (!s->runtime) {
        return pilot_resolve_stop(s, "no_runtime");
    }
    if (!find || !map) {
        return pilot_resolve_stop(s, "no_registry");
    }
    object = find(map, s->runtime, 4);
    s->found = object;
    /* Built after a death: no saved identity and, until the seat, no controller. */
    if (object && s->renewed) {
        if (!read_local(object + 8, &id, 8) || id != s->runtime) {
            return pilot_resolve_stop(s, "renewed_id");
        }
        s->object = object;
        s->resolved = 1;
        s->seen = 1;
        s->player = player_object && object == player_object;
        return 1;
    }
    if (!object) {
        return pilot_resolve_stop(s, "not_found");
    }
    if (!read_local(object + 8, &id, 8) || id != s->runtime) {
        return pilot_resolve_stop(s, "id");
    }
    if (world_identity_lookup(id) != s->saved) {
        return pilot_resolve_stop(s, "identity");
    }
    /* The hull's own flight: its controller (+0x200), that controller's Agent and the Agent's solver. */
    const char *why = NULL;
    if (!read_local(object + 0x200, &controller, 8)) {
        why = "controller_unreadable";
    } else if (!controller) {
        why = "no_controller";
    } else if (!read_local(controller + 0x28, &back, 8) || back != object) {
        why = "controller_back";
    } else if (!read_local(controller + 0x40, &agent, 8) || !agent) {
        why = "no_agent";
    } else if (!read_local(agent + 0xef0, &back, 8) || back != object) {
        why = "agent_back";
    } else if (!read_local(agent + 0xf80, &solver, 8)) {
        why = "solver";
    }
    /* A hull without a pilot has no flight of its own until the slot's seat makes its PlayerController. A
     * stock slot whose hull has its saved identity but not that chain at its first resolve is resolved by the
     * identity alone, and stays so; a hull that had the chain and lost it stays unresolved. */
    if (s->bare || (why && !s->seen && s >= pilot_slots && s < pilot_slots + PILOT_SLOTS &&
                    (pilot_stock_slots >> (unsigned)(s - pilot_slots) & 1u))) {
        if (!s->bare) {
            s->bare = 1;
            s->bare_why = why;
            InterlockedIncrement64(&pilot_bare);
        }
        s->object = object;
        s->resolved = 1;
        s->seen = 1;
        s->player = player_object && object == player_object;
        return 1;
    }
    /* A stock slot's ship that docks or undocks: X4 moves it with its docking controller
     * (determinism/flight/dock.h), no flight chain of the hull's own. The ship stays the slot's meanwhile. */
    if (why && controller && s >= pilot_slots && s < pilot_slots + PILOT_SLOTS &&
        (pilot_stock_slots >> (unsigned)(s - pilot_slots) & 1u)) {
        void *vtable = NULL;
        if (read_local(controller, &vtable, 8) && (vtable == (void *)(X4P(DOCK_CONTROLLER_VTABLE)) ||
                                                   vtable == (void *)(X4P(UNDOCK_CONTROLLER_VTABLE)))) {
            s->object = object;
            s->resolved = 1;
            s->seen = 1;
            s->player = player_object && object == player_object;
            s->why = "docking";
            return 1;
        }
        /* ...and one that rides a highway as traffic: X4 puts a HighwayShipController over the ship's own
         * controller until the ship leaves (players/slots/pilot_slots.h pslot_call_begin). */
        if (vtable == (void *)(X4P(HIGHWAY_SHIP_CONTROLLER_VTABLE))) {
            s->object = object;
            s->resolved = 1;
            s->seen = 1;
            s->player = player_object && object == player_object;
            s->why = "highway";
            /* the stop row's slot_highway=first tick/slot/resolves */
            InterlockedIncrement64(&pilot_highway_ticks);
            if (!pilot_highway_first) {
                pilot_highway_first = stats.issued ? stats.issued : 1;
                pilot_highway_slot = (unsigned)(s - pilot_slots) + 1u;
            }
            return 1;
        }
    }
    if (why) {
        return pilot_resolve_stop(s, why);
    }
    s->object = object;
    s->agent = agent;
    s->solver = solver;
    s->resolved = 1;
    s->seen = 1;
    s->player = player_object && object == player_object;
    return 1;
}
#endif
