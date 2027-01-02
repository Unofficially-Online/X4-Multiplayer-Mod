/* Pilot foot slots, part: the walking update and questions other modules ask. */

/* ---- The walking update ---- */

#ifdef X4_RUST_BRIDGE
/* perf/sector_owner/afoot.rs: whether X4 moves this walking player here. 0: yes, 1: no, 2: if it has a body for them. */
extern int32_t x4sown_player_stays(uint32_t slot);
extern void x4sown_player_bodiless(void); /* counts a frame in which it had none */
/* The same: this player, if they sit, is at the seat here at once. */
extern int32_t x4sown_player_sits(uint32_t slot);
extern void x4sown_player_is_seated(void); /* counts one who was not */
/* The base of the controller `fpc` is its seat's own place; where players/camera/fpc_base finds none, it stays as it is. */
extern void x4sown_player_to_base(uintptr_t fpc);
#else
static int32_t x4sown_player_stays(uint32_t slot) {
    (void)slot;
    return 0;
}
static void x4sown_player_bodiless(void) {}
static int32_t x4sown_player_sits(uint32_t slot) {
    (void)slot;
    return 0;
}
static void x4sown_player_is_seated(void) {}
static void x4sown_player_to_base(uintptr_t fpc) {
    (void)fpc;
}
#endif
static void *rc_ancestor(void *object, int klass); /* determinism/attention/region_camera.h */
/* X4's update has a body to move, or makes one: only in a zone with physics. In one without it makes none and reads
 * through the missing one all the same (0xd7cf00, 0xd7f8d0). No zone: X4 sees to that itself. */
static int pfslot_can_walk(unsigned char *fpc) {
    unsigned char made = 0, *owner = NULL;
    if (!x4_first_person_controller_read_character_made_at(fpc, &made, 1) || made ||
        !x4_movement_controller_read_owner_at(fpc, &owner, 8) || !owner) {
        return 1;
    }
    void *const zone = rc_ancestor(owner, PFSLOT_ZONE_CLASS);
    return !zone || ((void *(*)(void *))((*(void ***)zone)[PFSLOT_ZONE_PHYSICS / 8u]))(zone) != NULL;
}
/* Player k is not moved in this frame: another PC does that, or there is nothing to stand on yet. Then the time alone
 * is noted, as X4 does where a room has no floor plan. X4's first update (d7cdb0) runs here all the same, on every PC in the
 * frame it runs on theirs: it lets go of every key that is held. X4 does it when the pose is asked. */
static int pfslot_stays(unsigned k, unsigned char *fpc) {
    const int32_t stays = x4sown_player_stays(k);
    double now = 0;
    if (!stays || (stays == 2 && pfslot_can_walk(fpc))) {
        return 0;
    }
    if (stays == 2) {
        x4sown_player_bodiless();
    }
    if (pnat_fn.time && pnat_fn.time(&now)) {
        __attribute__((aligned(16))) float pose[16];
        if (!fpc[PFSLOT_FPC_READY]) {
            pfslot_fn.pose(fpc, pose, now, 1);
        }
        memcpy(fpc + PFSLOT_FPC_UPDATED, &now, 8);
    }
    return 1;
}
/* The controller of the player at `player`, who sits: at the seat, as X4 has it a second after the sit-down. X4 makes the way
 * there in that controller's own step (0xd81340) and in its update, and on a PC with nothing near that player the step does
 * not run: MEASURED (docks10-alone, 0510), not once from 707 on; they got up, sat down in 1,230 and stayed 12.1 m off, where
 * they had stood last. Nothing takes players 2..N there: their controller keeps where the walk ended. Who does not sit is left
 * alone. */
static void pfslot_to_seat(unsigned char *player, unsigned char *fpc, double now) {
    static const float seat[16] = {[4] = 1, [9] = 1, [14] = 1};
    const double since = now - 1.0; /* as X4 says it itself, for who sits from the start (0xd81340) */
    int position = 0, none = 0;
    if (!read_local(player + PFSLOT_POSITION, &position, 4) ||
        !read_local(X4B(pnat_base, PFSLOT_POSITION_NONE), &none, 4) || position == none) {
        return;
    }
    if (fpc[PFSLOT_FPC_SEAT] != 1 || memcmp(fpc + PFSLOT_FPC_OWN, seat, 12)) {
        x4sown_player_is_seated();
    }
    fpc[PFSLOT_FPC_SEAT] = 1;
    x4sown_player_to_base((uintptr_t)fpc);
    memcpy(fpc + PFSLOT_FPC_SINCE, &since, 8);
    memcpy(fpc + PFSLOT_FPC_OWN, seat, sizeof(seat));
}
/* Before the updates of a frame: everybody whom this PC has at their seat at once. */
static void pfslot_seat_all(void) {
    double now = 0;
    if (!pnat_fn.time || !pnat_fn.time(&now)) {
        return;
    }
    for (unsigned k = 1; k <= PILOT_SLOTS; k++) {
        const pslot_slot *const s = &pslots[k];
        unsigned char *const player = k == 1 ? pslot_p1 : s->player;
        if (!player || (k != 1 && (!s->seated || s->walking || pfslots[k].walking)) || !x4sown_player_sits(k)) {
            continue;
        }
        unsigned char *const fpc = pfslot_fpc_of(player);
        if (fpc) {
            pfslot_to_seat(player, fpc, now);
        }
    }
}
/* Every walking slot's controller updated in its scope, after X4's own player's. */
static void pfslot_update_walkers(void) {
    for (unsigned k = 2; k <= PILOT_SLOTS; k++) {
        pfslot_slot *f = &pfslots[k];
        int fault = 0;
        if (!f->walking) {
            continue;
        }
        /* Its ship died earlier in this frame: its room, the walk's frame, is being killed. */
        if (pslot_ship_dying(&pslots[k])) {
            InterlockedIncrement64(&pfslot_dying_skips);
            continue;
        }
        if (!pslot_enter(k)) {
            pfslot_async("slot_update_scope");
            return;
        }
        __try {
            if (!pfslot_stays(k, f->fpc)) {
                vsc_fpc_rescene(f->fpc);
                pfslot_fn.update(f->fpc);
            }
        } __except (GetExceptionCode() == EXCEPTION_ACCESS_VIOLATION ? EXCEPTION_EXECUTE_HANDLER
                                                                     : EXCEPTION_CONTINUE_SEARCH) {
            fault = 1;
        }
        int left = pslot_leave(k);
        InterlockedIncrement64(&f->updates);
        if (fault) {
            pfslot_async("slot_update_fault");
            return;
        }
        if (!left) {
            pfslot_async("slot_update_leave");
            return;
        }
    }
}
/* The re-pointed call in X4's frame update: X4's update of the singleton's FPC, then every walking slot's. */
static void pfslot_update(void *fpc) {
    if (pslot_frame_thread() && !pstk_scope_slot) {
        vsc_fpc_rescene(fpc); /* X4's own FPC: its character in its zone's scene */
        /* A standing load has no replayed input before the window. Canonicalize FIRST_PERSON to 0 so stale
         * globals across in-place resyncs or pre-window focus asymmetry cannot diverge; client-local
         * CONTEXTS_REQUESTED and SEAT_COUNT stay untouched. */
        if (stats.issued < pilot_start) {
            pfslot_bank_start(0);
            InterlockedIncrement64(&pfslot_early);
        }
    }
    if (pfoot_armed && pfslot_armed && pslot_frame_thread() && !pstk_scope_slot) {
        pfslot_seat_all();
    }
    unsigned char seated = 1; /* X4's own player on foot: as every walking slot */
    if (!pfoot_armed || !pslot_frame_thread() || pstk_scope_slot || !fpc ||
        !x4_first_person_controller_read_seated_at(fpc, &seated, 1) || seated || !pfslot_stays(1, fpc)) {
        pfslot_fn.update(fpc);
    }
    InterlockedIncrement64(&pfslot_hook_calls);
    if (!pslot_frame_thread() || pstk_scope_slot) {
        pfslot_async("slot_update_outside_frame");
        return;
    }
    pfslot_update_tick = stats.issued;
    pfslot_update_walkers();
}

/* ---- Questions other modules ask ---- */

static int pfslot_any_walking(void) {
    for (unsigned k = 2; pfslot_armed && k <= PILOT_SLOTS; k++) {
        if (pfslots[k].walking) {
            return 1;
        }
    }
    return 0;
}
/* X4's own player holds a control position (it sits). X4's first-person count holds one for the pilot's seat alone
 * (players/on_foot/pilot_foot.h). */
static int pfslot_canon_seated(void) {
    int position = 0, none = 0;
    if (!pslot_p1 || !pnat_base || !read_local(pslot_p1 + PFSLOT_POSITION, &position, 4) ||
        !read_local(X4B(pnat_base, PFSLOT_POSITION_NONE), &none, 4)) {
        return 0;
    }
    return position != none;
}
/* This client's own slot walks (its first-person contexts, players/on_foot/pilot_foot.h). */
static int pfslot_own_walking(void) {
    unsigned k = pstk_capture_slot;
    return pfslot_armed && pstk_capturing && k >= 2 && k <= PILOT_SLOTS && pfslots[k].walking;
}
/* The docked menu's Get Up on client k (presentation/ui/replay/pilot_foot_guard.h): slot k sits in its
 * ship. */
static int pfslot_claim_ok(unsigned k) {
    return pfslot_armed && k >= 2 && k <= PILOT_SLOTS && pslots[k].seated &&
           (pslots[k].controller || pslots[k].docked) && !pfslots[k].walking && !pilot_slots[k - 1].dead;
}
/* A stand-up in this pass (pilot_foot_body.h parks the bodies before any): a seated slot's GET_UP key in this tick's
 * records (a seat click stands nobody up), or a ship that changed hands or a story's word (owner.h; C only):
 * pfslot_owner_pass runs behind the bodies' guard. */
static int pfslot_getup_due(uint64_t tick) {
    for (unsigned k = 2; pfslot_armed && k <= PILOT_SLOTS; k++) {
        const pstk_slot_frame *frame = &pstk_slot_frames[k - 1];
        if (pfslot_owner_due[k] || pfslot_story_due[k]) {
            return 1;
        }
        if (frame->tick != tick || pfslots[k].walking || !pslots[k].seated) {
            continue;
        }
        for (unsigned i = 0; i < frame->r.count; i++) {
            if (frame->r.events[i].kind == PSTK_ACTION && frame->r.events[i].id == PFOOT_GET_UP &&
                !frame->r.events[i].value) {
                return 1;
            }
        }
    }
    return 0;
}
/* Client k's eye (players/camera/pilot_eye.h): slot k's FPC while it walks. */
static unsigned char *pfslot_walking_fpc(unsigned k) {
    return pfslot_armed && k >= 2 && k <= PILOT_SLOTS && pfslots[k].walking ? pfslots[k].fpc : NULL;
}
