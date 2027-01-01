/* Pilot stock, part: this tick's record on the capturing client, and every slot's record staged from the
 * wire. */
#include "players/on_foot/foot_look.h"

/* ---- Capture ---- */

static int pilot_split_passed(uint64_t tick); /* core/gate/split_hold_pilot.h */
/* An own record that still waits for its step. The one of a step a held stop dropped does not: no pass takes it any more,
 * and after 60 such steps the ring was full of them, which ended the game the hold keeps (24 Dec). */
static int pstk_local_waits(const pstk_local *l) {
    return l->used && l->apply > pstk_frame_tick && !pilot_split_passed(l->apply);
}
static void pstk_menu_answer(pstk_record *r, unsigned slot); /* c_kept_space.h */
/* This tick's record (Lua, slot 6, after slot 4's dispatch of the frame). */
static int pstk_capture(uint64_t tick, unsigned char out[PSTK_BYTES_MAX], unsigned *length,
                        const char **why) {
    pstk_local *l = &pstk_locals[tick % PSTK_RING];
    if (!pstk_capturing || !tick) {
        *why = "not_capturing";
        return 0;
    }
    if (l->used && l->capture == tick) {
        memcpy(out, l->bytes, l->length);
        *length = l->length;
        return 1;
    }
    /* An absent slot's client (the joiner before its handover): its row is the relay's stand-in, so nothing
     * is proposed; what its dispatch recorded meanwhile is dropped, not carried into its first record. */
    if (!pilot_slot_present(pstk_capture_slot, tick)) {
        InterlockedExchangeAdd64(&pstk_dropped, (LONG64)pstk_build.count);
        memset(&pstk_build, 0, sizeof(pstk_build));
        pstk_cursor_live_set = 0;
        pflook_close();
        *why = "absent";
        return 0;
    }
    if (!pstk_capture_start || tick < pstk_capture_start) {
        *why = "not_live";
        return 0;
    }
    /* Past the window no pass applies a record, so none is built: a full local ring would stop the
     * session. */
    if (pilot_stop && tick + pilot_delay > pilot_stop) {
        *why = "not_live";
        return 0;
    }
    /* Quiet ticks have no record. Leave the events and cursor for the next proposal. */
    if (pilot_quiet_of && pilot_quiet_of(tick)) {
        InterlockedIncrement64(&pstk_quiet_kept);
        *why = "quiet";
        return 0;
    }
    /* Sector loading on: X4 ends this player's SETA in this PC's world; its record tells every PC. A full tick
     * keeps it for the next. */
    if (pstk_build.count < PSTK_EVENTS_MAX) {
        const unsigned reason = seta_take();
        if (reason) {
            pstk_record_event(PSTK_ACTION, PSTK_ACTION_SETA, reason);
        }
    }
    pstk_build.capture16 = (uint16_t)tick;
    pstk_build.flags = pstk_local_active == 1 ? PSTK_FLAG_ACTIVE : 0;
    if (pstk_cursor_scripted) {
        memcpy(pstk_cursor_live, pstk_cursor_script, sizeof(pstk_cursor_live));
        pstk_cursor_live_set = 1;
        pstk_cursor_scripted = 0;
    }
    if (pstk_cursor_live_set) {
        pstk_build.flags |= PSTK_FLAG_CURSOR;
        memcpy(pstk_build.cursor, pstk_cursor_live, sizeof(pstk_cursor_live));
    } else {
        memset(pstk_build.cursor, 0, sizeof(pstk_build.cursor));
    }
    /* The aim is slot 1's only (the local crosshair is the canonical player's) unless pilot_aim is armed:
     * then every slot's own client records its aim. A dead slot records neither aim nor view. */
    int own_dead = pstk_capture_slot >= 1 && pstk_capture_slot <= PILOT_SLOTS &&
                   pilot_slots[pstk_capture_slot - 1].dead;
    if (pfire_armed && (((pnat_fire_buttons() & 1) && pstk_focused()) || paim_script_fire)) {
        pstk_build.flags |= PSTK_FLAG_FIRE;
    }
    if (pstk_fire2_held()) {
        pstk_build.flags |= PSTK_FLAG_FIRE2;
    }
    /* With the trigger, the camera pick the capturing player's bomb launcher aims by (pilot_bomb); a tick
     * with too many events for it goes without (counted). */
    if ((pstk_build.flags & PSTK_FLAG_FIRE) && !own_dead && pbomb_installed) {
        if (pstk_build.count <= PSTK_PICK_EVENTS_MAX) {
            if (pbomb_capture_pick(&pstk_build)) {
                pstk_build.flags |= PSTK_FLAG_PICK;
            }
        } else {
            InterlockedIncrement64(&pbomb_pick_crowded);
        }
    }
    const int aims = (pstk_capture_slot == 1 || paim_armed) && !own_dead;
    const int aim = aims ? paim_take(pstk_capture_slot, pstk_build.aim, &pstk_build.steer) : 0;
    if (aim > 0) {
        pstk_build.flags |= PSTK_FLAG_AIM;
        InterlockedIncrement64(&pstk_aim_samples);
    } else {
        memset(pstk_build.aim, 0, sizeof(pstk_build.aim));
        pstk_build.steer = 0;
        if (!aim && aims) {
            InterlockedIncrement64(&pstk_aim_sample_failures);
        }
    }
    if (!own_dead && pview_sample(&pstk_build.view, &pstk_build.fov, &pstk_build.target)) {
        pstk_build.flags |= PSTK_FLAG_VIEW;
    } else {
        pstk_build.view = 0;
        pstk_build.fov = 0.0f;
        pstk_build.target = 0;
    }
    pstk_build.fly = pstk_own_options ? pstk_fly_own : 0u;
    pstk_build.flags |= pstk_hitch_mark(GetTickCount64());
    pstk_menu_answer(&pstk_build, pstk_capture_slot);
    pstk_build.has_ledger = (unsigned char)pearly_ledger_at(tick, &pstk_build.ledger);
    *length = pstk_encode(&pstk_build, out);
    memset(&pstk_build, 0, sizeof(pstk_build));
    pstk_cursor_live_set = 0;
    pflook_close();
    if (pstk_local_waits(l)) {
        *why = "local_ring_full";
        return 0;
    }
    itime_mark(ITIME_CAPTURE, tick);
    l->capture = tick;
    l->apply = tick + pilot_delay_for(tick);
    l->length = *length;
    l->used = 1;
    memcpy(l->bytes, out, *length);
    return 1;
}

/* ---- Staging ---- */

/* Staging from the wire (every client): the capture tick plus the agreed delay is the
 * one apply tick, still ahead of every pass, never before the capture window. */
static int adapt_replay; /* core/net/adaptive.h: a journal replay (test only) */
static int pilot_split_dropped(uint64_t tick); /* core/gate/split_hold_pilot.h */
static int pstk_stage(unsigned slot, const unsigned char *bytes, unsigned length, uint64_t now) {
    pstk_record r;
    if (!pstk_slot_mask || slot < 1 || slot > PILOT_SLOTS || !(pstk_slot_mask >> (slot - 1) & 1u) ||
        !pstk_decode(bytes, length, &r) || !pstk_slot_record_ok(&r, slot)) {
        return 0;
    }
    uint64_t back = (uint16_t)(now - r.capture16);
    if (back > now) {
        return 0;
    }
    uint64_t capture = now - back, apply = capture + pilot_delay;
    /* the gate staged (and replayed) it at this step's start: the same bytes, or refused */
    if (pilot_early && capture && apply == now) {
        const pstk_staged *done = &pstk_ring[slot - 1][apply % PSTK_RING];
        if (done->tick == apply && done->length == length && !memcmp(done->bytes, bytes, length)) {
            return 1;
        }
        /* Out of sync, a held stop dropped this step's pass before it staged: the record goes with it.
         * Refusing it ended the very game the hold keeps (20 and 21 Dec, three games). */
        return pilot_split_dropped(now);
    }
    if (!capture || capture < pstk_capture_start || apply <= now || apply >= now + PSTK_RING) {
        return 0;
    }
    if (!pilot_slot_present(slot, capture)) {
        return 0; /* an absent slot's row is a stand-in: never a record (hot join) */
    }
    if (pstk_capturing && slot == pstk_capture_slot && !adapt_replay) {
        for (unsigned i = 0; i < PSTK_RING; i++) { /* journal replay: the recorded player's */
            pstk_local *l = &pstk_locals[i];
            if (l->used && l->capture == capture &&
                (l->length != length || memcmp(l->bytes, bytes, length))) {
                return 0; /* echo mismatch */
            }
        }
    }
    pstk_staged *e = &pstk_ring[slot - 1][apply % PSTK_RING];
    if (e->present && e->tick == apply) {
        return e->length == length && !memcmp(e->bytes, bytes, length);
    }
    if (e->present && e->tick > now) {
        return 0;
    }
    memset(e, 0, sizeof(*e));
    e->tick = apply;
    e->length = length;
    memcpy(e->bytes, bytes, length);
    e->present = 1;
    InterlockedIncrement64(&pstk_staged_count);
    return 1;
}
