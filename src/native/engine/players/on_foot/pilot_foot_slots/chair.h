/* Pilot foot slots, part: the pilot chair of slots 2..N. */

/* ---- The pilot chair of slots 2..N ---- */

/* A small ship's pilot chair is ship state, moved by trigger events X4 posts to the ship at its own player's
 * sit-down (config, then activate) and stand-up (deactivate, already X4's own placement here). pfslot_chair
 * posts the sit-down's two events for slot k, in its scope, on every PC at the same tick. The first seat of a
 * session is instant, as at the game's start; later seats play. A joiner's rebuilt seats post nothing (its
 * save holds the chair's state). The instant flag comes from the replayed step only. The digest covers every
 * post. */
/* The chair's state: arming on the UI thread; per slot and the digest on the frame thread in slot k's
 * scope. */
static pchair_fns pchair_fn;
static pchair_slot pchairs[PILOT_SLOTS + 1];
static int pchair_armed, pchair_pins_checked,
        pchair_hold; /* pchair_failed: players/input/pilot_inputs.h (the stop reason) */
static uint64_t pchair_digest = PCHAIR_DOMAIN;
static const char *pchair_stage = "off", *pchair_why = "-";
#include "players/on_foot/pilot_foot_slots/chair_pins.h" /* C only; Rust: pins_verify.rs */
static int pchair_fail(const char *why) {
    pchair_stage = "failed";
    if (!strcmp(pchair_why, "-")) {
        pchair_why = why;
    }
    pchair_failed = 1;
    pnat_async_fail(why);
    return 0; /* PCHAIR_STOP_REASON */
}
/* X4's trigger for the chair `config` of a character (may be null): its own by its name, else chairconfig_default. */
static int pchair_trigger_of(const unsigned char *config) {
    int id = PCHAIR_CONFIG_DEFAULT;
    if (config) {
        const unsigned char *name = config + PCHAIR_CONFIG_NAME;
        uint64_t length = 0, capacity = 0;
        const char *text = (const char *)name;
        memcpy(&length, name + 0x10, 8);
        memcpy(&capacity, name + 0x18, 8);
        if (capacity >= 0x10) {
            memcpy(&text, name, 8);
        }
        __attribute__((aligned(16))) struct {
            const char *text;
            uint64_t length;
        } view = {text, length};
        const int got = pchair_fn.trigger_id((uintptr_t)length, &view);
        if (got) {
            id = got;
        }
    }
    return id;
}
/* X4's chair config of a player's character: the character's own trigger, else chairconfig_default. */
static int pchair_config(unsigned char *player) {
    void *macro = NULL;
    unsigned char *character = NULL, *config = NULL;
    memcpy(&macro, player + PCHAIR_MACRO, 8);
    character = pchair_fn.character(macro);
    if (character) {
        memcpy(&config, character + PCHAIR_CONFIG, 8);
    }
    return pchair_trigger_of(config);
}
/* X4's events with these two triggers go to the part `name` of `target`, one behind the other. 0: X4's allocator answered null
 * (they stopped there). */
static int pchair_tell(void *target, void *name, const int triggers[2], unsigned char instant, double now,
                       unsigned char at_once) {
    for (unsigned i = 0; i < 2; i++) {
        void *event = pchair_fn.allocate(PCHAIR_EVENT_SIZE, 0, 0, 0, 0x10);
        if (!event) {
            return 0;
        }
        pchair_fn.event(event, triggers[i], name, instant, instant);
        pchair_fn.post(target, event, now, at_once);
    }
    return 1;
}
/* X4's two chair events for the control position of `player`: 1 posted, *target the runtime ID of what has the
 * chair; 0 nothing, as stock: no tagged record, no name or no target; -1 the chairs stopped. `at_once`: X4
 * delivers them before this returns, not in its next step. */
static int pchair_events(unsigned char *player, unsigned char instant, double now, unsigned char at_once,
                         int *config, uint64_t *target) {
    void *out[2] = {NULL, NULL}, *name = NULL;
    unsigned char *record = NULL;
    int fault = 0, tagged = 0;
    *config = PCHAIR_CONFIG_DEFAULT;
    *target = 0;
    __try {
        record = pfslot_seat_lookup_player(player, out);
        /* X4's sit-down asks for a target, a connection and a tagged record, then a target class and a
         * name. */
        int tag = 0;
        memcpy(&tag, X4B(pnat_base, PFSLOT_GETUP_TAG), 4);
        if (out[0] && out[1] && record && pfslot_fn.tag_has(record + PFSLOT_RECORD_TAGS, &tag) &&
            pfslot_is(out[0], PFSLOT_TARGET_CLASS, PCHAIR_TARGET_SLOT)) {
            memcpy(&name, record + PFSLOT_RECORD_NAME, 8);
            if (name) {
                tagged = 1;
                *config = pchair_config(player);
                (void)read_local((unsigned char *)out[0] + 8, target, 8);
                const int triggers[2] = {*config, PCHAIR_ACTIVATE};
                fault = pchair_tell(out[0], name, triggers, instant, now, at_once) ? 0 : 2;
            }
        }
    } __except (GetExceptionCode() == EXCEPTION_ACCESS_VIOLATION ? EXCEPTION_EXECUTE_HANDLER
                                                                 : EXCEPTION_CONTINUE_SEARCH) {
        fault = 1;
    }
    if (fault) {
        (void)pchair_fail(fault == 2 ? "chair_allocate" : "chair_fault");
        return -1;
    }
    return tagged;
}
/* So many seconds ago the chair of pfslot_chair_stands was told, by X4's clock: longer than it takes. */
#define PCHAIR_AGO 1.0
/* Between two steps, on every PC alike, for a player in any slot, 1 too: where `player` sits, the chair stands
 * as X4 has it under somebody who sits, at once and without a movement. Nothing happens to one that stands so
 * already. Returns the runtime ID of the ship or room with the chair; 0: that player sits nowhere, or X4 has
 * the chairs to itself. Not in the digest, but in the sums of perf/sector_owner/poses.rs, which says why.
 * "At once" ends what the chair did and begins the state of one who sits, but that state has a way of its own
 * from its first place to its last: MEASURED (docks33-gun2, near40-shots), the chair stood a degree beside its
 * place in the step it was told in and in the next one, and was there in the third. X4 begins a state by the
 * thread's game time (0x116a1f0, READING), so that stands PCHAIR_AGO back while the events go out, theirs too,
 * and by now the way is behind it (INFERENCE). */
__attribute__((unused)) static uint64_t pfslot_chair_stands(unsigned char *player) {
    int config = 0, posted = 0;
    uint64_t target = 0;
    double *clock = pchair_armed && !pchair_failed && player ? pchair_clock() : NULL;
    if (!clock) {
        return 0;
    }
    const double now = *clock, then = now - PCHAIR_AGO;
    *clock = then;
    __try {
        posted = pchair_events(player, 1, then, 1, &config, &target);
    } __finally {
        *clock = now;
    }
    return posted > 0 ? target : 0;
}
/* X4's trigger for the kind of chair somebody with this `config` has (may be null: the plain one); 0: X4 has the chairs to
 * itself. */
__attribute__((unused)) static int pfslot_chair_kind(unsigned char *config) {
    return pchair_armed && !pchair_failed ? pchair_trigger_of(config) : 0;
}
/* Between two steps, on every PC alike: the chair whose part X4 names `name` in the live thing `on` stands at once as one of
 * this `kind` that faces its desk (`is_active`) or is turned away from it. X4 gives a chair a kind only while it is turned away,
 * so that event comes first or last. Nothing happens to one that stands so already. 0: X4 has the chairs to itself. Why this is
 * needed: perf/sector_owner/script_chairs.rs; the time: pfslot_chair_stands. */
__attribute__((unused)) static int pfslot_chair_turns(unsigned char *on, unsigned char *name, int kind,
                                                      int is_active) {
    const int triggers[2] = {is_active ? kind : PCHAIR_DEACTIVATE, is_active ? PCHAIR_ACTIVATE : kind};
    int fault = 0;
    double *clock = pchair_armed && !pchair_failed ? pchair_clock() : NULL;
    if (!clock) {
        return 0;
    }
    const double now = *clock, then = now - PCHAIR_AGO;
    *clock = then;
    __try {
        __try {
            fault = pchair_tell(on, name, triggers, 1, then, 1) ? 0 : 2;
        } __except (GetExceptionCode() == EXCEPTION_ACCESS_VIOLATION ? EXCEPTION_EXECUTE_HANDLER
                                                                     : EXCEPTION_CONTINUE_SEARCH) {
            fault = 1;
        }
    } __finally {
        *clock = now;
    }
    return fault ? pchair_fail(fault == 2 ? "chair_allocate" : "chair_fault") : 1;
}
/* In slot k's scope, at the replay of a sit-down or a seat: X4's chair events for P_k's control position. */
static int pfslot_chair(unsigned k, unsigned char instant) {
    pslot_slot *s = k >= 2 && k <= PILOT_SLOTS ? &pslots[k] : NULL;
    if (!pchair_armed) {
        return 1;
    }
    if (pchair_failed) {
        return 0;
    }
    if (!s || !s->player || pstk_scope_slot != k) {
        return pchair_fail("chair_scope");
    }
    pchair_slot *c = &pchairs[k];
    double now = 0;
    if (!pnat_fn.time(&now)) {
        return pchair_fail("chair_time");
    }
    int config = PCHAIR_CONFIG_DEFAULT;
    uint64_t target = 0;
    const int posted = pchair_events(s->player, instant, now, 0, &config, &target);
    if (posted < 0) {
        return 0;
    }
    if (!posted) {
        InterlockedIncrement64(&c->untagged);
        return 1;
    }
    InterlockedIncrement64(&c->posted);
    if (instant) {
        InterlockedIncrement64(&c->instant);
    }
    c->config = config;
    const uint64_t words[5] = {stats.issued, k, target, (uint64_t)(uint32_t)config, instant};
    for (unsigned i = 0; i < 5; i++) {
        for (unsigned b = 0; b < 8; b++) {
            pchair_digest ^= (unsigned char)(words[i] >> (8 * b));
            pchair_digest *= 0x100000001b3ULL;
        }
    }
    return 1;
}
/* pslot_seat_ship, in slot k's scope after the take: the slot's first seat of the session instant (the game's
 * start), every later one played (X4's teleports into a seat); a joiner's rebuilt seat posts nothing. */
static void pfslot_chair_seat(unsigned k) {
    if (!pchair_armed || k < 2 || k > PILOT_SLOTS) {
        return;
    }
    pchair_slot *c = &pchairs[k];
    const unsigned char instant = c->seats == 0;
    c->seats++;
    if (pchair_hold) {
        InterlockedIncrement64(&c->skipped);
        return;
    }
    (void)pfslot_chair(k, instant);
}
