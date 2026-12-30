/* Pilot start: a continued session puts players 2..N back where they were saved: in their suit, on foot, or at
 * the helm in travel mode.
 * suit: the slot's hull is the saved suit, so it is marked out in its suit, with the ship it left as home.
 * foot: two ticks into the window the slot stands up and is put into the saved room at the saved place, as
 * the board does; at a saved post aboard another ship of its faction it sits there in the same step.
 * travel: two ticks into the window the slot goes into travel mode as by its own key, where its ship can.
 * Player 1's mode X4 reads from the save, without a drive: that starts in the same step (pilot_travel ptrv_first).
 * A slot whose player is not there rests.
 * Turn on: always, from the save (gate.pilot_slot_start_foot / _suit before the first seat, travel beside the
 * throttle: gate.pilot_slot_start_throttle). The saved room is
 * gone, is aboard a ship that is no player's, or the place lies outside it: the slot is in its own ship's
 * pilot seat, and an NPC pilot leaves the chair (event nostart, behind the reason).
 * The same seat for a player who is stuck on foot: pstart_seat_ask.
 * History: docs/native/history/pilot_start.md */

#ifndef X4MP_RUST_PILOT_START /* the C module; Rust: src/native/rust/engine */
/* Entry points.
 *   pstart_pass(k, tick)       players/slots/pilot_death.h, the slot pass: every admitted tick while
 * pstart[k]
 *                              is pending, k >= 2, outside every scope
 *   pstart_posrot(place, out)  also the teleport tests: a saved place as X4's PosRot
 *   pstart_seat_ask(k)         in the step on every client, outside every scope: slot k, on foot anywhere, into
 *                              the pilot seat of its own ship; 1 taken, 0 not (pstart_seat_why)
 * The pending starts pstart[] (pilot_slots.h) come from pilot_start_lua gate.pilot_slot_start_foot / _suit,
 * at the same tick on every client, and for a joiner from its package (pilot_join_modules.h m5). */

/* ---- Constants and test hook ---- */

#include "players/slots/pilot_start/types.h" /* PSTART_LAG */
static uint64_t (*pstart_reverse_test)(uint64_t saved); /* tests: in place of the world's identities */
static uint64_t pstart_runtime(uint64_t saved) {
    return !saved ? 0 : pstart_reverse_test ? pstart_reverse_test(saved) : pilot_reverse(saved);
}
#define PSTART_BOUNDS 661u      /* a component's vfunc: its own box (half sizes, centre at +0x10, radius +0x20) */
#define PSTART_BOX_MARGIN 25.0f /* metres a saved place may lie outside its room's box */
static struct {
    int (*ship)(const unsigned char *ship);          /* tests: 1 a player's ship */
    const float *(*box)(const unsigned char *room); /* tests: in place of the room's box */
} pstart_test;
static const char *pstart_seat_why = "-"; /* the last pstart_seat_ask */
/* players/factions/faction_present, presentation/ui/menus/ui_trade: included later */
static void *uitrade_owner(void *object);
static int uitrade_ship_given(unsigned slot, const unsigned char *ship);
static int fpres_named(const unsigned char *faction, const char *id);
static int fpres_pool_faction(const unsigned char *faction);
/* presentation/ui/replay/ui_replay, players/slots/pilot_travel: included later */
static void uirep_adapter_start(pslot_slot *s, int activity);
static int ptrv_activity(unsigned k);

/* ---- Helpers ---- */

static int pstart_drop(unsigned k) {
    memset(&pstart[k], 0, sizeof(pstart[k]));
    pdeath_event("nostart", k);
    return 1;
}
/* On foot at the save, but not there again: the seat it has is its place. That seat was made for somebody who
 * stands up at once, so the ship's NPC pilot was left in the chair: it leaves now. */
static int pstart_keep_seat(unsigned k, const char *why) {
    memset(&pstart[k], 0, sizeof(pstart[k]));
    pdeath_event(why, k);
    pdeath_event("nostart", k);
    if (!pslot_enter(k)) {
        pdeath_why = "start_scope";
        return 0;
    }
    phelm_seat(k);
    if (!pslot_leave(k)) {
        pdeath_why = pslot_leave_named("start_leave");
        return 0;
    }
    if (!phelm_flush(k)) {
        pdeath_why = "start_helm";
        return 0;
    }
    return 1;
}
/* A player's ship: X4's player faction or one of the players' companies owns it. */
static int pstart_players_ship(unsigned char *ship) {
    if (pstart_test.ship) {
        return pstart_test.ship(ship);
    }
    const unsigned char *const owner = uitrade_owner(ship);
    return owner && (fpres_named(owner, "player") || fpres_pool_faction(owner));
}
/* The place lies in the room, or this X4 does not say how large the room is. */
static int pstart_inside(unsigned char *room, const float place[5]) {
    const float *box = NULL;
    float b[12];
    void **vt = NULL;
    if (pstart_test.box) {
        box = pstart_test.box(room);
    } else if (!read_local(room, &vt, 8) || !vt) {
        return 1;
    } else {
        __try {
            box = ((const float *(*)(void *))vt[PSTART_BOUNDS])(room);
        } __except (GetExceptionCode() == EXCEPTION_ACCESS_VIOLATION ? EXCEPTION_EXECUTE_HANDLER
                                                                     : EXCEPTION_CONTINUE_SEARCH) {
            box = NULL;
        }
    }
    if (!box || !read_local(box, b, sizeof(b)) || !(b[8] > 0.0001f)) {
        return 1;
    }
    for (unsigned i = 0; i < 3; i++) {
        if (!(fabsf(place[i] - b[4 + i]) <= b[i] + PSTART_BOX_MARGIN)) {
            return 0;
        }
    }
    return 1;
}
/* Why a player does not start at that place of that room (NULL: it does). The ship that holds the room is
 * asked, not the station it is docked at: a stranger's ship flies off with whoever stands in it. A room of a
 * station is taken whoever owns it: pfslot_ship_of finds a station too, X4's class test there is for whatever
 * can be controlled. Ship, owner and box are the world's, so every client answers the same. */
static const char *pstart_room_term(unsigned char *room, const float place[5]) {
    unsigned char *const holder = pfslot_ship_of(room), life = 1;
    if (holder) {
        if (!read_local(holder + PFBODY_LIFECYCLE, &life, 1) || life) {
            return "shipgone";
        }
        if (pfbody_up_id(holder, X4_CLASS_ID_SHIP) && !pstart_players_ship(holder)) {
            return "stranger";
        }
    }
    return pstart_inside(room, place) ? NULL : "outside";
}

/* ---- A player who is stuck on foot, into its own ship's seat ---- */

static const char *pstart_seat_term(unsigned k) {
    pslot_slot *const x = &pslots[k];
    if (!pdeath_armed || !pfslot_armed || !x->seated || pstart[k].kind) {
        return "unseated";
    }
    if (pilot_slots[k - 1].dead || pdeath_slots[k - 1].lost) {
        return "dead";
    }
    if (pdeath_slots[k - 1].out) {
        return "suit";
    }
    if (!x->walking || !pfslots[k].walking) {
        return "seated";
    }
    if (!x->ship || uitrade_ship_given(k, x->ship)) {
        return "no_ship";
    }
    const char *const term = pfslot_sit_term(k, x->ship);
    if (!term) {
        return NULL;
    }
    return !strcmp(term, "p1_controls") || !strcmp(term, "slot_seat") ? "taken" : "no_ship";
}
/* The seat changes in the foot slots' pass (pfslot_reseat), as at a click on another ship's seat. */
static int pstart_seat_ask(unsigned k) {
    uint64_t id = 0;
    if (k < 2 || k > pilot_slot_count || k > PILOT_SLOTS) {
        pstart_seat_why = "slot";
        return 0;
    }
    const char *why = pstart_seat_term(k);
    if (!why && (!read_local(pslots[k].ship + 8, &id, 8) || !id)) {
        why = "no_ship";
    }
    pstart_seat_why = why ? why : "-";
    if (!why) {
        pfslots[k].reseat = pslots[k].ship;
        pfslots[k].reseat_id = id;
    }
    pdeath_event(why ? "noseat" : "seathome", k);
    return !why;
}
/* x, y, z and the forward axis' x and z as X4's PosRot: the position, then the rows right, up, forward. */
static void pstart_posrot(const float place[5], float out[16]) {
    const float s = place[3], c = place[4];
    memset(out, 0, 16 * sizeof(float));
    out[0] = place[0];
    out[1] = place[1];
    out[2] = place[2];
    out[4] = c;
    out[6] = -s;
    out[9] = 1.0f;
    out[12] = s;
    out[14] = c;
}

/* ---- In travel mode ---- */

/* The way of the slot's own key: X4's test whether the ship can, then X4's setter. */
static int pstart_travel(unsigned k) {
    pslot_slot *const x = &pslots[k];
    memset(&pstart[k], 0, sizeof(pstart[k]));
    if (x->walking || !x->controller || !x->player || !uirep_armed) {
        pdeath_event("notravel", k);
        return 1;
    }
    if (!pslot_enter(k)) {
        pdeath_why = "start_scope";
        return 0;
    }
    uirep_adapter_start(x, PSTART_ACTIVITY);
    if (!pslot_leave(k)) {
        pdeath_why = pslot_leave_named("start_leave");
        return 0;
    }
    pdeath_event(ptrv_activity(k) == PSTART_ACTIVITY ? "travel" : "notravel", k);
    return 1;
}

/* ---- The pass ---- */

/* From the death module's pass, outside every scope: 1 done or not yet, 0 failed (pdeath_why names it). */
static int pstart_pass(unsigned k, uint64_t tick) {
    const pstart_slot p = pstart[k];
    pslot_slot *x = &pslots[k];
    pdeath_slot *d = &pdeath_slots[k - 1];
    if (pilot_slots[k - 1].dead || d->lost) {
        memset(&pstart[k], 0, sizeof(pstart[k]));
        return 1;
    }
    if (!x->seated || !x->ship) {
        return 1;
    }
    if (p.kind == PSTART_SUIT) {
        void *vtable = NULL;
        if (d->out || !read_local(x->ship, &vtable, 8) ||
            vtable != (void *)(X4B(pnat_base, PVEH_SUIT_VTABLE))) {
            return pstart_drop(k);
        }
        memset(&pstart[k], 0, sizeof(pstart[k]));
        d->home = pstart_runtime(p.id);
        d->out = 2;
        d->suit = 0;
        d->suit_tick = 0;
        d->ask = d->ranged = 0;
        d->dock_tick = 0;
        d->arrive = 0;
        d->arrive_room = NULL;
        pvehk_watch_start(k, x->ship, tick);
        pdeath_event("suited", k);
        return 1;
    }
    if (p.kind != PSTART_FOOT && p.kind != PSTART_TRAVEL) {
        return pstart_drop(k);
    }
    if (tick < pilot_start + PSTART_LAG) {
        return 1;
    }
    if (p.kind == PSTART_TRAVEL) {
        return pstart_travel(k);
    }
    unsigned char *room = NULL, *const old = x->room, life = 1, in = 0;
    uint64_t at = 0;
    const uint64_t id = pstart_runtime(p.id);
    double now = 0;
    int fault = 0;
    if (!ptele_board_on() || x->walking || x->controller || !x->player || !id || !pdeath_find ||
        !(room = pdeath_find(pdeath_map, id, 4)) || !read_local(room + 8, &at, 8) || at != id ||
        !read_local(room + PFBODY_LIFECYCLE, &life, 1) || life || !read_local(room + PFBODY_PLACED, &in, 1) ||
        !in || pfbody_up_id(room, 0x54) != id || !pnat_fn.time(&now)) {
        return x->walking || x->controller || !x->player ? pstart_drop(k) : pstart_keep_seat(k, "roomgone");
    }
    {
        const char *const why = pstart_room_term(room, p.place);
        if (why) {
            return pstart_keep_seat(k, why);
        }
    }
    memset(&pstart[k], 0, sizeof(pstart[k]));
    __attribute__((aligned(16))) float place[16];
    pstart_posrot(p.place, place);
    if (!pfbody_release_slot(k)) {
        pdeath_why = pfbody_why;
        return 0;
    } /* none (pfbody_seat_ok); for the order */
    if (!pslot_enter(k)) {
        pdeath_why = "start_scope";
        return 0;
    }
    const int stood = pfslot_stand(k, now, 0, NULL);
    if (stood) {
        x->docked = 0;
        x->at_post = 0;
        x->aboard = NULL;
        /* in the universe for X4 and MD (its seat never had a body to say so), before the handler's events */
        pfbody_place_seat(k);
        *(unsigned char *volatile *)(x->player + 0x70) = room;
        x->walk_room = room == x->room ? NULL : room;
        __try {
            ptele_room_handler(x->player, x->player, now, room, place, 1, 1);
        } /* X4's own: P_k in that room, the place */
        __except (GetExceptionCode() == EXCEPTION_ACCESS_VIOLATION ? EXCEPTION_EXECUTE_HANDLER
                                                                   : EXCEPTION_CONTINUE_SEARCH) {
            fault = 1;
        }
        if (!fault && old != room) {
            pfbody_room_notice(k, old, room);
        }
        if (!fault && p.post[0]) {
            unsigned char *const ship = pfslot_ship_aboard(k); /* its own ship may be docked in it */
            const int position = pslot_post_index(p.post);
            int pilot = 0;
            if (ship && position && read_local(X4B(pnat_base, PSLOT_PILOT_POSITION), &pilot, 4) &&
                position != pilot && pfslot_may_post(k, ship)) {
                (void)pfslot_sit_post_aboard(k, position, ship);
            }
        }
    }
    const int left = pslot_leave(k);
    if (!stood) {
        pdeath_why = pfslot_why;
        return 0;
    }
    if (fault) {
        pdeath_why = "start_fault";
        return 0;
    }
    if (!left) {
        pdeath_why = pslot_leave_named("start_leave");
        return 0;
    }
    pdeath_event("stood", k);
    pdeath_event("board", k);
    return 1;
}
#else
#include "players/slots/pilot_start/rust.h"
#endif
