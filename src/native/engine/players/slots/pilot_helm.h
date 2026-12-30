/* Pilot helm: the ship's NPC pilot gives a player 2..N the seat, and takes the ship back at the stand-up.
 * X4 does this for its own player only. In slot k's scope this module finds the NPC as X4's click does and
 * posts the same MD signals (leave the chair, return to it), outside every scope in the same pass.
 * Turn on: native_gate_pilot_helm = true (session default; needs native_gate_pilot_foot_slots; stop 225).
 * Limits: a critical order keeps the NPC and the slot stays on foot; the NPC's line is not spoken.
 * History: docs/native/history/pilot_helm.md */

#ifndef X4MP_RUST_PILOT_HELM /* the C module; Rust: src/native/rust/engine */
/* Entry points.
 *   phelm_arm()               pilot_helm_lua gate.pilot_helm: after gate.pilot_foot_slots, before the first
 * tick
 *   phelm_seat(k)             players/slots/pilot_slots.h, in slot k's scope: a seat at the controls just
 * made
 *   phelm_sit(k, told)        players/on_foot/pilot_foot_slots.h, in slot k's scope: 1 sit now, 0 stay on
 * foot (refused); told: the seat as the PC of the player who clicked had it, 0 each PC asks its own world
 *   phelm_ask(ship, room)     presentation/ui/menus/ui_compslot/c_kept_seat.h: the seat in this PC's world
 *   phelm_stand(k)            pilot_foot_slots, in slot k's scope: a stand-up, before the placement
 *   phelm_flush(k)            pilot_slots, after slot k's scope closed: its signals, outside every scope
 *   phelm_status(out, size)   pilot_foot_slots: helm= in the PILOT_INPUTS row
 *   phelm_hold, phelm_board   set by pilot_join (a rebuilt seat) and pilot_slots (a board) around seats */

/* Switches.
 *   native_gate_pilot_helm   default on; needs native_gate_pilot_foot_slots; stop reason PHELM_STOP_REASON */

#include "players/slots/pilot_helm/types.h" /* the X4 code, the function table, the records */

/* ---- State ---- */

static phelm_fns phelm_fn;
static phelm_slot phelms[PILOT_SLOTS + 1];
static int phelm_armed, phelm_pins_checked, phelm_hold,
        phelm_board; /* phelm_failed: players/input/pilot_inputs.h (the stop reason) */
static uint64_t phelm_digest = PHELM_DOMAIN;
static const char *phelm_stage = "off", *phelm_why = "-";
/* Sector loading on: the clicks carried out as told, and those where this PC's own world had it otherwise. */
static volatile LONG64 phelm_told, phelm_apart;
static const struct {
    unsigned rva, size;
    const char *sha;
} phelm_pin_table[] = {
        {0x456160u, 0xab,
         "b3546ccd2d616c37472b2710b839c4fb81a40db93045f27e16a84485b9cfe276"}, /* the seat's occupant */
        {0x771600u, 0xab,
         "df4aa4d26febdfb3316e1166d7f91732e2bff6436c8f39a16da8ae705a443874"}, /* ...in a room's seat */
        {0x44f380u, 0x7d,
         "5ea9558b071339b62bec0f93d264f363e9bbab72cb013009fab931a4ed9a544c"}, /* the aipilot post's entity */
        {0x44f2d0u, 0x35,
         "d457acca3eec27a63a31660f4a29eb61f96b27d506adc686d98b24d2fff3281d"}, /* an aipilot control entity at work */
        {0x44f710u, 0x2d,
         "b7804d502bbef42a0511896849f5cb764dca726ddc9381f42a7e69408477f13c"}, /* the click's other post */
        {0x622980u, 0xfa,
         "7bccde57356a15113e7f5f90b1607527f6cf58f453cc3e75c620ca1111427f85"}, /* a script parameter */
        {0xd199b0u, 0x80,
         "29096a0654e492e7f42cbd5feeb1487369cb25c6ec70bdcade5f32abf47e2992"}, /* a value's copy */
        {0x9cb6f0u, 0x163,
         "29f3c41b691dd93d4139994545cf6eb518ce9dbc910606334033b218c6792ea9"}, /* the signal event */
        {0x99a3f0u, 0x327,
         "5ca12a5d17041238645af6d6028c718bb3714cc53e9dd6963769d51827087c0d"}, /* PostEvent */
        {0x14b7140u, 0x160,
         "2f92bf1bda4f4f9e7bfa7bdd22e5f146ef38f9bca8caa7cabfba71a89939e38e"}, /* SMem::Allocate */
        {0x35b8a0u, 0x534,
         "21cf3cb1237650c26747101f4d94f94b8a13205850af9ec3d0bcae9da596d357"}, /* the click: its tests and its signal */
        {0x716e20u, 0x5c9,
         "010ba9e22844f7a03046316572ee102ea8e689ec94e42ec048be93428f1d0852"}, /* the stand-up: its signal */
        {0x8d3f60u, 0xa6,
         "6be169d571c8b043238d1fccd2b6854f18dc42f11ebddd3a7043568fbd8c70bd"}}; /* control position -> type */
#define PHELM_PIN_COUNT (sizeof(phelm_pin_table) / sizeof(*phelm_pin_table))
/* The parameters the two posts name, as X4 builds them (0x35bc8e, 0x7171b6; the category at 0x2ac2480). */
static const struct {
    unsigned at;
    const char *text;
} phelm_names[] = {{0x2ac2480u, "npcstatemachine"},
                   {0x2ac2468u, "signal_leavechair"},
                   {0x2b4a778u, "signal_pilotreturntochair"}};

/* ---- Lookups ---- */

static int phelm_fail(const char *why) {
    phelm_stage = "failed";
    if (!strcmp(phelm_why, "-")) {
        phelm_why = why;
    }
    phelm_failed = 1;
    pnat_async_fail(why);
    return 0; /* stop reason 225 */
}
static int phelm_is(void *component, int cls) {
    void **vtable = NULL;
    if (!component || !read_local(component, &vtable, 8) || !vtable) {
        return 0;
    }
    return ((unsigned char (*)(void *, int))vtable[0x11e8u / 8u])(component, cls) != 0;
}
/* The NPC in the pilot seat of a ship (the click's lookups with the pilot position's type: the ship's own
 * seat, 456160; else the seat of the room the player is seated in, 771600, when that room is a class 0x54
 * component: the click's two branches 0x35b92d and 0x35b9c4); an entity of class 0x48. Live 27 Nov, player 1
 * on the Argon destroyer's bridge: X4's click on con_commander with the returned pilot there sent it away and
 * did not seat the player; the ship's own lookup alone never finds a bridge's commander. */
static unsigned char *phelm_in_seat(unsigned char *ship, unsigned char *room) {
    void *out = NULL;
    phelm_fn.occupant(ship, &out, PHELM_PILOT_TYPE);
    if (!out && room && room != ship && phelm_is(room, PHELM_ROOM_CLASS)) {
        phelm_fn.room_occupant(room, &out, PHELM_PILOT_TYPE);
    }
    return out && phelm_is(out, PHELM_NPC_CLASS) ? (unsigned char *)out : NULL;
}
/* The aipilot post's entity at work (the teleport's test 44f2d0, then 716e20's lookup 44f380). */
static unsigned char *phelm_at_work(unsigned char *ship) {
    void *out = NULL;
    if (!phelm_fn.at_work(ship)) {
        return NULL;
    }
    phelm_fn.aipilot(ship, &out);
    return (unsigned char *)out;
}
/* The click's refusal (35b9d5..0x35ba3a): the ship's current order critical and not the player's to cancel,
 * or a control entity at the post 0x38f4df8. */
static int phelm_click_refused(unsigned char *ship) {
    unsigned char *begin = NULL, *end = NULL, *order = NULL, *definition = NULL, cancel = 1;
    uint64_t now = 0;
    int state = 0;
    if (read_local(ship + PHELM_ORDERS, &begin, 8) && read_local(ship + PHELM_ORDERS + 8, &end, 8) &&
        read_local(ship + PHELM_ORDER_NOW, &now, 8) && begin && end >= begin &&
        now < (uint64_t)(end - begin) / 8u && read_local(begin + 8u * now, &order, 8) && order &&
        read_local(order + 0x20, &state, 4) && state == PHELM_ORDER_CRITICAL &&
        read_local(order + 0x10, &definition, 8) && definition &&
        read_local(definition + 0x115, &cancel, 1) && !cancel) {
        return 1;
    }
    return phelm_fn.other_post(ship) != 0;
}
/* The pilot's seat of `ship` in this PC's world now, as X4's click would find it: PHELM_FREE, PHELM_TAKEN or
 * PHELM_REFUSES; 0 unarmed or unreadable. Reads only. */
static int phelm_ask(unsigned char *ship, unsigned char *room) {
    int seat = 0;
    if (!phelm_armed || !ship) {
        return 0;
    }
    __try {
        seat = !phelm_in_seat(ship, room)  ? PHELM_FREE
               : phelm_click_refused(ship) ? PHELM_REFUSES
                                           : PHELM_TAKEN;
    } __except (GetExceptionCode() == EXCEPTION_ACCESS_VIOLATION ? EXCEPTION_EXECUTE_HANDLER
                                                                 : EXCEPTION_CONTINUE_SEARCH) {
        seat = 0;
    }
    return seat;
}

/* ---- Signals ---- */

/* A signal for the NPC, posted at the flush (outside every scope, the same pass). */
static void phelm_queue(unsigned k, unsigned char *npc, int kind) {
    phelm_slot *h = &phelms[k];
    uint64_t id = 0;
    if (!read_local(npc + 8, &id, 8) || !id) {
        return;
    }
    if (h->dues >= 2) {
        phelm_fail("helm_queue");
        return;
    }
    h->due[h->dues++] = (phelm_due_entry){npc, id, kind};
}
/* X4's post of a npcstatemachine parameter as a signal to `npc` (0x35bc6a..0x35bdb0, 0x71718e..0x7172d5). */
static int phelm_post(unsigned char *npc, int kind, double now) {
    struct {
        union {
            char buf[16];
            const char *text;
        } u;
        uint64_t size, capacity;
    } category, name;
    const char *text = kind == PHELM_LEAVE ? phelm_names[1].text : phelm_names[2].text;
    memset(&category, 0, sizeof(category));
    memset(&name, 0, sizeof(name));
    memcpy(category.u.buf, phelm_names[0].text, 15);
    category.size = 15;
    category.capacity = 15;
    name.u.text = text;
    name.size = strlen(text);
    name.capacity = 0x1f;
    unsigned char *config = NULL;
    if (!read_local(X4B(pnat_base, PHELM_CONFIG), &config, 8) || !config) {
        return phelm_fail("helm_config");
    }
    void **found = phelm_fn.param(config + PHELM_PARAMS, &category, &name);
    if (!found || !*found) {
        return phelm_fail("helm_parameter");
    }
    void *event = phelm_fn.allocate(PHELM_EVENT_SIZE, 0, 0, 0, 0x10);
    if (!event) {
        return phelm_fail("helm_allocate");
    }
    void *value = NULL, *second = NULL, *third = NULL;
    phelm_fn.value(&value, *found);
    phelm_fn.signal(event, &value, &second, &third);
    phelm_fn.post(npc, event, now, 1);
    return 1;
}
/* After slot k's scope closed (pslot_replay, pslot_seat_ship): its signals of this pass, in the order they
 * came. */
static int phelm_flush(unsigned k) {
    if (!phelm_armed || k < 2 || k > PILOT_SLOTS) {
        return 1;
    }
    phelm_slot *h = &phelms[k];
    const unsigned n = h->dues;
    h->dues = 0;
    if (!n) {
        return 1;
    }
    if (phelm_failed) {
        return 0;
    }
    if (pstk_scope_slot) {
        return phelm_fail("helm_flush_scope");
    }
    double now = 0;
    if (!pnat_fn.time(&now)) {
        return phelm_fail("helm_time");
    }
    for (unsigned i = 0; i < n; i++) {
        phelm_due_entry *d = &h->due[i];
        uint64_t id = 0;
        int fault = 0, ok = 0;
        if (!read_local(d->npc + 8, &id, 8) || id != d->id) {
            InterlockedIncrement64(&h->kept);
            continue;
        } /* gone meanwhile */
        __try {
            ok = phelm_post(d->npc, d->kind, now);
        } __except (GetExceptionCode() == EXCEPTION_ACCESS_VIOLATION ? EXCEPTION_EXECUTE_HANDLER
                                                                     : EXCEPTION_CONTINUE_SEARCH) {
            fault = 1;
        }
        if (fault) {
            return phelm_fail("helm_fault");
        }
        if (!ok) {
            return 0;
        }
        InterlockedIncrement64(d->kind == PHELM_LEAVE ? &h->left : &h->returned);
        const uint64_t words[4] = {stats.issued, k, d->id, (uint64_t)d->kind};
        for (unsigned w = 0; w < 4; w++) {
            for (unsigned b = 0; b < 8; b++) {
                phelm_digest ^= (unsigned char)(words[w] >> (8 * b));
                phelm_digest *= 0x100000001b3ULL;
            }
        }
    }
    return 1;
}

/* ---- The three moments: seat, sit, stand ---- */

/* In slot k's scope, a seat at the controls just made (pslot_seat_ship): the NPC in the seat, else an aipilot
 * at work, leaves (MD's answer to a pilot beside X4's own seated player). */
static void phelm_seat(unsigned k) {
    if (!phelm_armed || k < 2 || k > PILOT_SLOTS) {
        return;
    }
    phelm_slot *h = &phelms[k];
    pslot_slot *s = &pslots[k];
    if (phelm_hold) {
        InterlockedIncrement64(&h->held);
        return;
    }
    if (phelm_board) {
        return; /* the board's seat: on foot at once, never at the controls (pilot_teleport.h) */
    }
    if (pstk_scope_slot != k || !s->ship) {
        phelm_fail("helm_scope");
        return;
    }
    unsigned char *npc = NULL;
    int fault = 0;
    __try {
        npc = phelm_in_seat(s->ship, s->room);
        if (!npc) {
            npc = phelm_at_work(s->ship);
        }
    } __except (GetExceptionCode() == EXCEPTION_ACCESS_VIOLATION ? EXCEPTION_EXECUTE_HANDLER
                                                                 : EXCEPTION_CONTINUE_SEARCH) {
        fault = 1;
    }
    if (fault) {
        phelm_fail("helm_fault");
        return;
    }
    if (!npc) {
        InterlockedIncrement64(&h->kept);
        return;
    }
    phelm_queue(k, npc, PHELM_LEAVE);
}
/* In slot k's scope, a sit-down due (pfslot_sit_down, its own seat's ship): 1 sit down now, 0 the slot stays
 * on foot (the NPC refuses). An NPC in the seat is told to leave and the player sits in the same step, as at X4's
 * own seat after a teleport; X4's click would only send it away and leave the seat to a second click.
 * With sector loading on the ship's NPC walks on each PC by itself, so two PCs can have it in its seat and on
 * its way: told is then the seat as the PC of the player who clicked had it, and every PC goes by that. An NPC
 * still there on another PC is told to leave, as at a seat just made (phelm_seat). told 0: this PC's own
 * world, the same on every PC with sector loading off. */
static int phelm_sit(unsigned k, int told) {
    if (!phelm_armed || k < 2 || k > PILOT_SLOTS) {
        return 1;
    }
    phelm_slot *h = &phelms[k];
    pslot_slot *s = &pslots[k];
    if (pstk_scope_slot != k || !s->ship) {
        return phelm_fail("helm_scope");
    }
    unsigned char *npc = NULL, *away = NULL;
    int fault = 0, refused = 0;
    __try {
        npc = phelm_in_seat(s->ship, s->room);
        if (npc) {
            refused = phelm_click_refused(s->ship);
        } else {
            away = phelm_at_work(s->ship);
        }
    } __except (GetExceptionCode() == EXCEPTION_ACCESS_VIOLATION ? EXCEPTION_EXECUTE_HANDLER
                                                                 : EXCEPTION_CONTINUE_SEARCH) {
        fault = 1;
    }
    if (fault) {
        return phelm_fail("helm_fault");
    }
    const int here = !npc ? PHELM_FREE : refused ? PHELM_REFUSES : PHELM_TAKEN;
    const int seat = told ? told : here;
    if (told) {
        InterlockedIncrement64(&phelm_told);
        if (told != here) {
            InterlockedIncrement64(&phelm_apart);
        }
    }
    if (seat == PHELM_REFUSES) {
        InterlockedIncrement64(&h->refused);
        return 0;
    }
    unsigned char *const leaves = npc ? npc : away;
    if (leaves) {
        phelm_queue(k, leaves, PHELM_LEAVE);
    }
    if (seat == PHELM_TAKEN) {
        InterlockedIncrement64(&h->first);
    } else if (!leaves) {
        InterlockedIncrement64(&h->kept);
    }
    return 1;
}
/* In slot k's scope, a stand-up from its seat (pfslot_get_up, the controls released, before the placement):
 * 716e20's signal to the aipilot entity of the ship (class 0x75) when the slot held the pilot position. */
static void phelm_stand(unsigned k) {
    if (!phelm_armed || k < 2 || k > PILOT_SLOTS) {
        return;
    }
    pslot_slot *s = &pslots[k];
    int position = 0, pilot = 0, fault = 0;
    void *npc = NULL;
    if (pstk_scope_slot != k || !s->ship || !s->player) {
        phelm_fail("helm_scope");
        return;
    }
    if (!read_local(s->player + PFSLOT_POSITION, &position, 4) ||
        !read_local(X4B(pnat_base, PSLOT_PILOT_POSITION), &pilot, 4) || !pilot || position != pilot) {
        return;
    }
    __try {
        if (phelm_is(s->ship, PHELM_SHIP_CLASS)) {
            phelm_fn.aipilot(s->ship, &npc);
        }
    } __except (GetExceptionCode() == EXCEPTION_ACCESS_VIOLATION ? EXCEPTION_EXECUTE_HANDLER
                                                                 : EXCEPTION_CONTINUE_SEARCH) {
        fault = 1;
    }
    if (fault) {
        phelm_fail("helm_fault");
        return;
    }
    if (npc) {
        phelm_queue(k, (unsigned char *)npc, PHELM_RETURN);
    }
}
/* ---- Pins, arming, status (gate.pilot_helm, after gate.pilot_foot_slots) ---- */

static int phelm_pins(void) {
    if (!phelm_pins_checked) {
        int ok = 1;
        for (unsigned i = 0; ok && i < PHELM_PIN_COUNT; i++) {
            if (!(ok = hash_ok(X4P(phelm_pin_table[i].rva), phelm_pin_table[i].size,
                               phelm_pin_table[i].sha))) {
                pin_failed_rva = phelm_pin_table[i].rva;
            }
        }
        for (unsigned i = 0; ok && i < sizeof(phelm_names) / sizeof(*phelm_names); i++) {
            if (!(ok = !memcmp(X4P(phelm_names[i].at), phelm_names[i].text,
                               strlen(phelm_names[i].text) + 1))) {
                pin_failed_rva = phelm_names[i].at;
            }
        }
        phelm_pins_checked = ok ? 1 : -1;
    }
    return phelm_pins_checked == 1;
}
static void phelm_use_image(void) {
    phelm_fn.occupant = (void **(*)(void *, void **, int))(X4P(PHELM_OCCUPANT));
    phelm_fn.room_occupant = (void **(*)(void *, void **, int))(X4P(PHELM_ROOM_OCCUPANT));
    phelm_fn.aipilot = (void **(*)(void *, void **))(X4P(PHELM_AIPILOT));
    phelm_fn.at_work = (unsigned char (*)(void *))(X4P(PHELM_AT_WORK));
    phelm_fn.other_post = (unsigned char (*)(void *))(X4P(PHELM_OTHER_POST));
    phelm_fn.param = (void **(*)(void *, const void *, const void *))(X4P(PHELM_PARAM));
    phelm_fn.value = (void **(*)(void **, const void *))(X4P(PHELM_VALUE));
    phelm_fn.signal = (void *(*)(void *, void **, void **, void **))(X4P(PHELM_SIGNAL));
    phelm_fn.allocate = (void *(*)(size_t, uintptr_t, uintptr_t, uintptr_t, unsigned))(X4P(PHELM_ALLOCATE));
    phelm_fn.post = (void (*)(void *, void *, double, unsigned char))(X4P(PHELM_POST));
}
static int phelm_arm_using(void) {
    if (phelm_armed) {
        return 1;
    }
    if (!pfslot_armed) {
        return pstk_arm_refuse("helm_without_foot_slots");
    }
    if (!phelm_fn.occupant || !phelm_fn.room_occupant || !phelm_fn.aipilot || !phelm_fn.at_work ||
        !phelm_fn.other_post || !phelm_fn.param || !phelm_fn.value || !phelm_fn.signal ||
        !phelm_fn.allocate || !phelm_fn.post) {
        return pstk_arm_refuse("helm_functions");
    }
    memset(phelms, 0, sizeof(phelms));
    InterlockedExchange64(&phelm_told, 0);
    InterlockedExchange64(&phelm_apart, 0);
    phelm_digest = PHELM_DOMAIN;
    phelm_hold = 0;
    phelm_board = 0;
    phelm_failed = 0;
    phelm_stage = "live";
    phelm_why = "-";
    phelm_armed = 1;
    return 1;
}
static int phelm_arm(void) {
    if (!phelm_armed) {
        if (stats.issued) {
            return pstk_arm_refuse("helm_after_first_tick");
        }
        if (GetCurrentThreadId() != ui_thread) {
            return pstk_arm_refuse("thread");
        }
        if (!phelm_pins()) {
            snprintf(pstk_arm_why, sizeof(pstk_arm_why), "pins_helm:%x", pin_failed_rva);
            return 0;
        }
        phelm_use_image();
    }
    return phelm_arm_using();
}
static int phelm_status(char *out, size_t capacity) {
    long long left = 0, returned = 0, first = 0, refused = 0;
    for (unsigned k = 2; k <= PILOT_SLOTS; k++) {
        left += phelms[k].left;
        returned += phelms[k].returned;
        first += phelms[k].first;
        refused += phelms[k].refused;
    }
    int n = snprintf(out, capacity, " helm=%s/%lld/%lld/%lld/%lld/%016llx helm_why=%s", phelm_stage, left,
                     returned, first, refused, (unsigned long long)phelm_digest, phelm_why);
    for (unsigned k = 2; n > 0 && (size_t)n < capacity && k <= PILOT_SLOTS; k++) {
        const phelm_slot *h = &phelms[k];
        if (!(pslot_mask >> (k - 1) & 1u)) {
            continue;
        }
        /* left/returned/first/refused/kept/held: the signals posted; the sit-downs that sent the NPC out of the
         * seat at the first click, or were refused; the seats and sit-downs with nobody to send away (or an NPC gone before the
         * flush); a joiner's rebuilds */
        int more = snprintf(out + n, capacity - (size_t)n, " helm%u=%lld/%lld/%lld/%lld/%lld/%lld", k,
                            (long long)h->left, (long long)h->returned, (long long)h->first,
                            (long long)h->refused, (long long)h->kept, (long long)h->held);
        if (more < 0) {
            return 0;
        }
        n += more;
    }
    if (n > 0 && (size_t)n < capacity) { /* first clicks that sent the NPC away and seated: player 1 / the others */
        const int more = snprintf(out + n, capacity - (size_t)n, " helm_first=%lld/%lld",
                                  (long long)phelms[1].first, first);
        if (more < 0) {
            return 0;
        }
        n += more;
    }
    if (n > 0 && (size_t)n < capacity && phelm_told) { /* sector loading on: clicks as told/otherwise here */
        const int more = snprintf(out + n, capacity - (size_t)n, " helm_told=%lld/%lld",
                                  (long long)phelm_told, (long long)phelm_apart);
        if (more < 0) {
            return 0;
        }
        n += more;
    }
    return n > 0 && (size_t)n < capacity ? n : 0;
}
#else
#include "players/slots/pilot_helm/rust.h"
#endif
