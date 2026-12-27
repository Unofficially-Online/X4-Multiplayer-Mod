/* Pilot foot slots, part: the walking update and questions other modules ask. */

/* ---- The walking update ---- */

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
            vsc_fpc_rescene(f->fpc);
            pfslot_fn.update(f->fpc);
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
    pfslot_fn.update(fpc);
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
/* X4's own player holds a control position (it sits): its seat counts in X4's first-person count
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
