/* Pilot foot body, part: a walking slot's controller step and its room. */

/* ---- A walking slot's controller step and its room ---- */

/* Before a parked walking slot's Move its controller's step runs in its scope, as X4's per-object driver
 * does; the step posts the room changes. The Player's room handler is wrapped: a walking, parked slot's
 * player changes rooms by its upward pointer and X4's own rebase of its controller. Without the wrapper (a
 * pin differs) the step does not run either: X4's handler would connect the player with no guard.
 * X4's player at the pilot's seat is not taken along by a transporter: whoever took the seat from afar is still
 *   where they stood, and the ship's pilot on his way out took them with him into another room.
 * Limits: the room notices to the rooms and other ancestors are not posted; a room change with an offset
 *   is dropped for a slot's player; the Universe's set at +0x240 is not asked. */
static pfbody_rebase_fn pfbody_rebase; /* the image's at the arming, a test's */
/* The wrapper installed; the attention of the last driven player (X4's driver wants 5 or more). */
static int pfbody_room_installed, pfbody_drive_attention = -1;
static volatile LONG64 pfbody_drives, pfbody_drive_skips, pfbody_rooms_held, pfbody_rooms_passed,
        pfbody_rooms_moved, pfbody_rooms_home, pfbody_rooms_sat;
static uint64_t pfbody_room_asked; /* the runtime ID of the room the last event for a slot's player named */
static unsigned char *pfslot_walking_fpc(unsigned k); /* players/on_foot/pilot_foot_slots.h */
static int pfbody_room_hushed; /* no word of a slot's room change to the scripts (told_place.h) */
#ifdef X4_RUST_BRIDGE
/* perf/sector_owner/afoot.rs Doors: what each does stands there */
typedef struct {
    int32_t (*walking)(uint32_t slot);
    uint64_t (*stance)(uint32_t slot, uintptr_t player);
    int32_t (*put)(uint32_t slot, uintptr_t player, uintptr_t room, const float *pose, uint64_t stance);
    int32_t (*has_ground)(uintptr_t controller);
} pfbody_told_doors;
extern void x4sown_afoot_by(const pfbody_told_doors *doors);
extern void x4sown_player_is_put(uintptr_t object); /* X4 or we took it into another room: a script may have done it */
#else
static void x4sown_player_is_put(uintptr_t object) {
    (void)object;
}
#endif
/* X4's own routine on a walking slot's controller: its pose from one parent's frame into another's. */
static int pfbody_rebase_call(unsigned char *fpc, unsigned char *from, unsigned char *to) {
    void **vt = NULL;
    void *entry = NULL;
    int fault = 0;
    if (!pfbody_rebase || !fpc || !read_local(fpc, &vt, 8) || !vt ||
        !read_local(vt + PFBODY_FPC_REBASE_SLOT, &entry, 8) || entry != (void *)pfbody_rebase) {
        return 0;
    }
    __try {
        pfbody_rebase(fpc, from, to);
    } __except (GetExceptionCode() == EXCEPTION_ACCESS_VIOLATION ? EXCEPTION_EXECUTE_HANDLER
                                                                 : EXCEPTION_CONTINUE_SEARCH) {
        fault = 1;
    }
    return !fault;
}
/* The ID of the nearest component of a class at or above one, by X4's own class test; 0: none. */
static uint64_t pfbody_up_id(unsigned char *c, int cls) {
    for (unsigned depth = 0; c && depth < 32; depth++) {
        void **vt = NULL;
        unsigned char is = 0;
        uint64_t id = 0;
        int fault = 0;
        if (!read_local(c, &vt, 8) || !vt) {
            return 0;
        }
        __try {
            is = ((unsigned char (*)(void *, int))vt[0x11e8 / 8])(c, cls);
        } __except (GetExceptionCode() == EXCEPTION_ACCESS_VIOLATION ? EXCEPTION_EXECUTE_HANDLER
                                                                     : EXCEPTION_CONTINUE_SEARCH) {
            fault = 1;
        }
        if (fault) {
            return 0;
        }
        if (is) {
            return x4_component_read_runtime_id_at(c, &id, 8) ? id : 0;
        }
        if (!x4_component_read_parent_at(c, &c, 8)) {
            return 0;
        }
    }
    return 0;
}
/* What MD hears of a slot's room change, as of X4's own ConnectTo: the object above the room when it changed,
 * then the room, posted on P_k by the death module's poster. */
static volatile LONG64 pfbody_room_notices;
static void pfbody_room_notice(unsigned k, unsigned char *old, unsigned char *room) {
    double now = 0;
    if (!pvehk_events_on || pfbody_room_hushed || !old || !room || !pnat_fn.time || !pnat_fn.time(&now)) {
        return;
    }
    pvehk_event_post(pslots[k].player, PVEHK_EVENT_OBJECT, pfbody_up_id(old, X4_CLASS_ID_OBJECT),
                     pfbody_up_id(room, X4_CLASS_ID_OBJECT), now);
    pvehk_event_post(pslots[k].player, PVEHK_EVENT_ROOM, pfbody_up_id(old, X4_CLASS_ID_ROOM),
                     pfbody_up_id(room, X4_CLASS_ID_ROOM), now);
    InterlockedIncrement64(&pfbody_room_notices);
}
/* A walking, parked slot's player into another room: 1 moved (or there already), 0 not: held. */
static int pfbody_walk_to(unsigned k, unsigned char *room) {
    pslot_slot *s = &pslots[k];
    unsigned char *fpc = pfslot_walking_fpc(k), *old = NULL, life = 1, in = 0;
    if (!pfbody_rebase || !fpc || !s->walking || (pfbody_mask >> (k - 1) & 1u) || pilot_slots[k - 1].dead ||
        pslot_ship_dying(s)) {
        return 0;
    }
    if (!x4_component_read_parent_at(s->player, &old, 8) || !old || old != pslot_at(s)) {
        return 0;
    }
    if (room == old) {
        return 1;
    }
    if (!read_local(room + PFBODY_LIFECYCLE, &life, 1) || life || !read_local(room + PFBODY_PLACED, &in, 1) ||
        !in) {
        return 0; /* dying, or out of the world */
    }
    const int own = pstk_scope_slot == k;
    if (!own && (pstk_scope_slot || !pslot_enter(k))) {
        return 0; /* X4 asks again next frame */
    }
    *(unsigned char *volatile *)(s->player + 0x70) = room;
    s->walk_room = room == s->room ? NULL : room;
    const int rebased = pfbody_rebase_call(fpc, old, room);
    if (!own && !pslot_leave(k)) {
        pslot_async("room_leave");
    }
    if (!rebased) {
        pslot_async("room_rebase");
    } else {
        pfbody_room_notice(k, old, room);
    }
    InterlockedIncrement64(&pfbody_rooms_moved);
    return 1;
}
/* Before a sit-down, in the slot's scope, and from the kill guard (rebase 0: the room is being killed): a
 * slot that stands in another room is under its seat's room again. */
static void pfbody_walk_home(unsigned k, int rebase) {
    pslot_slot *s = k >= 2 && k <= PILOT_SLOTS ? &pslots[k] : NULL;
    if (!s || !s->walk_room || !s->player) {
        return;
    }
    unsigned char *old = s->walk_room;
    *(unsigned char *volatile *)(s->player + 0x70) = s->room;
    s->walk_room = NULL;
    if (rebase && s->room) {
        (void)pfbody_rebase_call(pfslot_walking_fpc(k), old, s->room);
        pfbody_room_notice(k, old, s->room);
    }
    InterlockedIncrement64(&pfbody_rooms_home);
}
/* `player` holds X4's pilot position. */
static int pfbody_at_controls(const unsigned char *player) {
    int position = 0, pilot = 0;
    return x4_player_read_control_position_at(player, &position, 4) &&
           read_local(X4B(pnat_base, PSLOT_PILOT_POSITION), &pilot, 4) && pilot && position == pilot;
}
/* The Player's room handler: a seated slot's player is moved here or held; X4's player at the controls stays when
 * a transporter would take them along (a change with an offset); any other goes to X4's. */
static void pfbody_room(void *self, void *target, double time, void *room, void *extra, unsigned char a,
                        unsigned char b) {
    for (unsigned k = 2; self && k <= PILOT_SLOTS; k++) {
        if (pslots[k].player == self && pslots[k].seated) {
            if (room) {
                x4_component_read_runtime_id_at(room, &pfbody_room_asked, 8);
            }
            if (target == self && room && !extra) {
                unsigned char *at = NULL;
                if (x4_component_read_parent_at(pslots[k].player, &at, 8) && pflift_room_hold(k, at, room)) {
                    InterlockedIncrement64(&pfbody_rooms_held);
                    return;
                }
                if (pfbody_walk_to(k, room)) {
                    x4sown_player_is_put((uintptr_t)self);
                    return;
                }
            }
            InterlockedIncrement64(&pfbody_rooms_held);
            return;
        }
    }
    if (self && target == self && room && extra && pfbody_at_controls(self)) {
        InterlockedIncrement64(&pfbody_rooms_sat);
        return;
    }
    InterlockedIncrement64(&pfbody_rooms_passed);
    ((pfbody_room_fn)(X4P(PFBODY_ROOM_HANDLER)))(self, target, time, room, extra, a, b);
    x4sown_player_is_put((uintptr_t)self);
}
/* The floor can change while X4 keeps the player in the same room, or vice versa. */
static void pfground_note(unsigned k, unsigned char *fpc) {
    unsigned char *floor = NULL, *held = NULL;
    if (k < 2 || k > PILOT_SLOTS || !fpc || !x4_first_person_controller_read_floor_at(fpc, &floor, 8) ||
        !pslots[k].player || !x4_component_read_parent_at(pslots[k].player, &held, 8)) {
        return;
    }
    pfground_slot *g = &pfground[k];
    if (!floor) {
        ++g->none;
        g->floor = NULL;
        return;
    }
    if (floor != g->floor || held != g->held) {
        const uint64_t room = pfbody_up_id(floor, X4_CLASS_ID_ROOM);
        const uint64_t mine = pfbody_up_id(held, X4_CLASS_ID_ROOM);
        pfground_change(k, floor, held, room, mine);
        if (!g->same_room) {
            g->ship_id = pfbody_up_id(floor, X4_CLASS_ID_SHIP);
        }
    }
    if (g->same_room) {
        ++g->same;
    } else {
        ++g->other;
    }
}
/* Before a parked walking slot's Move: its controller's step in its scope, with the thread's game time. */
static void pfbody_move_drive(void *self, double now) {
    if (!pfbody_room_installed || pstk_scope_slot) {
        return;
    }
    for (unsigned k = 2; self && k <= PILOT_SLOTS; k++) {
        if (pslots[k].player == self) {
            unsigned char *fpc = pfslot_walking_fpc(k);
            void **vt = NULL;
            void *step = NULL;
            int fault = 0;
            if (!pslots[k].seated || !fpc) {
                return;
            }
            pflift_drive_before(k);
            if (!read_local(fpc, &vt, 8) || !vt || !read_local(vt + PFBODY_FPC_STEP_SLOT, &step, 8) ||
                step != (void *)(X4P(PFBODY_FPC_STEP)) || !pslot_enter(k)) {
                InterlockedIncrement64(&pfbody_drive_skips);
                return;
            }
            x4_component_read_attention_at(self, &pfbody_drive_attention, 4);
            __try {
                ((void (*)(void *, double))step)(fpc, now);
            } __except (GetExceptionCode() == EXCEPTION_ACCESS_VIOLATION ? EXCEPTION_EXECUTE_HANDLER
                                                                         : EXCEPTION_CONTINUE_SEARCH) {
                fault = 1;
            }
            if (!pslot_leave(k)) {
                pslot_async("drive_leave");
            }
            if (fault) {
                pslot_async("drive_fault");
            } else {
                pfground_note(k, fpc);
            }
            pflift_drive_after(k, fpc);
            InterlockedIncrement64(&pfbody_drives);
            return;
        }
    }
}
/* on: the Player's room handler swapped for the wrapper, the rebase taken when pinned. off: X4's back. */
static void pfbody_room_install(int on) {
    if (on && !pfbody_room_installed) {
        unsigned char *const handler = X4P(PFBODY_ROOM_HANDLER);
        if (hash_ok(handler, PFBODY_ROOM_SIZE, PFBODY_ROOM_SHA) &&
            hash_ok(X4P(PFBODY_FPC_STEP), 0x40, PFBODY_FPC_STEP_SHA) &&
            script_rng_slot_swap(PFBODY_ROOM_ENTRY, handler, (void *)pfbody_room)) {
            pfbody_room_installed = 1;
            /* The move needs X4's rebase routine as pinned; without it a slot's room changes stay held. */
            unsigned char *const rebase = X4P(PFBODY_FPC_REBASE);
            if (!pfbody_rebase && hash_ok(rebase, PFBODY_FPC_REBASE_SIZE, PFBODY_FPC_REBASE_SHA)) {
                pfbody_rebase = (pfbody_rebase_fn)rebase;
            }
        }
    } else if (!on && pfbody_room_installed) {
        if (script_rng_slot_swap(PFBODY_ROOM_ENTRY, (void *)pfbody_room, X4P(PFBODY_ROOM_HANDLER))) {
            pfbody_room_installed = 0;
        }
    }
}
