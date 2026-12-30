/* Pilot foot slots, part: a ship that changes hands under its seated player (C only). */

/* ---- The change ---- */

/* X4 gives a ship to a new owner (boarded, sold by a script, given) and asks the ship first who has its controls: its own
 * player stands up and keeps their owner, unless the new one is their own faction; anybody else goes over to the new
 * owner with the ship. X4 has one player, so players 2..N were anybody else: they stayed seated in what was no longer
 * theirs, and their own player object changed its faction. A save of that could not be continued.
 *
 * native_gate_pfslot_owner (on by default): the five ship classes ask here first. A slot's player at the controls keeps
 * its owner, as X4's own does, and stands up at the head of the next step, in its scope: the same step on every client,
 * whether its PC is there or not (pfslot_owner_pass runs before the records, for slots without one too).
 * Docked with the controls off, X4 finds nobody at the controls and the player stands up all the same. A player at a
 * post, on foot or dead: X4's own answer alone. The slot's company is uitrade_slot_faction's.
 * Status owner=asked/stood/left: 0/0/0 in a game where no seated player's ship changes hands. A late joiner whose save
 * falls into the one step between the change and the stand-up would keep that player seated: not covered. The Linux gate
 * has none of this: a session with a native Linux PC sets the switch to false. */
#define PFSLOT_OWNER_ASK 0x44cb00u  /* U::Controllable, slot 719: (ship, new owner), 1: the pilot carries it out */
#define PFSLOT_OWNER_ASK_SIZE 115u
#define PFSLOT_OWNER_SLOT 719u
#define PFSLOT_PILOT_SLOT 1072u     /* +0x2180: (ship, out) the entity at its controls */
typedef uint64_t (*pfslot_owner_fn)(void *ship, void *owner);
typedef void *(*pfslot_pilot_fn)(void *ship, void **out);
/* The tables of X4's ships: XS, S, M, L, XL. A suit is nobody's prize. */
static const uint32_t pfslot_owner_tables[] = {0x2b7d738u, 0x2b7feb8u, 0x2b82440u, 0x2b9bff8u, 0x2b99a88u};
#define PFSLOT_OWNER_TABLES (sizeof(pfslot_owner_tables) / sizeof(*pfslot_owner_tables))
static int pfslot_owner_on, pfslot_owner_installed;
static pfslot_owner_fn pfslot_owner_original;
static void *volatile pfslot_owner_due[PILOT_SLOTS + 1]; /* the ship it is to stand up in, at the head of the next step */
static volatile LONG64 pfslot_owner_asked, pfslot_owner_stood, pfslot_owner_left;
static void *(*pfslot_owner_company_test)(unsigned k);

/* The slot whose player sits at this ship's controls, 0: none. */
static unsigned pfslot_owner_slot(const unsigned char *ship) {
    for (unsigned k = 2; ship && k <= PILOT_SLOTS; k++) {
        const pslot_slot *s = &pslots[k];
        if (s->player && s->seated && !s->walking && !s->aboard && s->ship == ship && !pilot_slots[k - 1].dead) {
            return k;
        }
    }
    return 0;
}
/* X4's question, asked by the owner's change of any of its ships, on whatever thread changes it. */
static uint64_t pfslot_owner_question(void *ship, void *owner) {
    const unsigned k = owner ? pfslot_owner_slot(ship) : 0;
    void *pilot = NULL;
    if (!k || owner == (pfslot_owner_company_test ? pfslot_owner_company_test(k) : uitrade_slot_faction(k))) {
        return pfslot_owner_original(ship, owner);
    }
    (*(pfslot_pilot_fn **)ship)[PFSLOT_PILOT_SLOT](ship, &pilot);
    InterlockedIncrement64(&pfslot_owner_asked);
    InterlockedExchangePointer(&pfslot_owner_due[k], ship);
    if (pilot && pilot != pslots[k].player) {
        return pfslot_owner_original(ship, owner); /* somebody else flies it: theirs as X4 has it */
    }
    return 0; /* the ship alone changes hands */
}
/* The slot's stand-up is due: 1 once. Not when it no longer sits in that ship: it stood up, died, or the ship was destroyed
 * in the same step. */
static int pfslot_owner_take(unsigned k) {
    const pslot_slot *s = &pslots[k];
    void *const ship = InterlockedExchangePointer(&pfslot_owner_due[k], NULL);
    if (!ship) {
        return 0;
    }
    if (s->ship != ship || !s->seated || s->walking || s->aboard || (!s->controller && !s->docked) ||
        pilot_slots[k - 1].dead || pslot_ship_dying(s)) {
        InterlockedIncrement64(&pfslot_owner_left);
        return 0;
    }
    return 1;
}
/* A story's word that slot k gets up (players/slots/pilot_teleport/story.h), taken in the same pass: the seat it was said
 * in, which may be a post of somebody else's ship. */
static void *volatile pfslot_story_due[PILOT_SLOTS + 1];
static volatile LONG64 pfslot_story_stood;
static int pfslot_story_take(unsigned k) {
    const pslot_slot *s = &pslots[k];
    void *const ship = InterlockedExchangePointer(&pfslot_story_due[k], NULL);
    return ship && s->ship == ship && s->seated && !s->walking && (s->controller || s->docked) &&
           !pilot_slots[k - 1].dead && !pslot_ship_dying(s);
}
/* Slot k up from where it sits, in its scope: 0 stops the game as a failed stand-up does. */
static int pfslot_rise_scoped(unsigned k) {
    double now = 0;
    int stood = 0, left = 0;
    pfslot_refused = 0;
    if (!pnat_fn.time(&now)) {
        return pfslot_refuse("owner_time");
    }
    if (!pslot_enter(k)) { /* asked after it: the enter waits for this PC's own drawing helper first */
        return !pres_open && !pslot_can_enter(k) ? pfslot_refuse("owner_scope") : pfslot_fail("owner_scope");
    }
    __try {
        stood = pfslot_rise(k, now);
    } __finally {
        left = pslot_leave(k);
    }
    if (!left) {
        pfslot_refused = 0;
        return pfslot_fail("owner_leave");
    }
    /* the NPC pilot's signals, outside the scope */
    if (!phelm_flush(k)) {
        pfslot_refused = 0;
        return pfslot_fail("owner_stand");
    }
    return stood ? 1 : pfslot_fail("owner_stand");
}
/* The death pass (pilot_death/wreck.rs), before the pass below: slot k sits at a post of another ship and its own ship is
 * lost. It gets up and walks on. Nothing is asked of the lost ship: a post has no controller.
 * 2: refused, it still sits there and nothing changed; the pass counts it dead, as before this cure. The clock, the scope's
 * conditions and X4's answer come from the world, so every PC is refused in the same step. 0, the game stops, only for what
 * one PC may have alone: a presentation of its own left open, a fault inside X4's stand-up, a scope that did not close. */
static volatile LONG64 pfslot_lost_refused;
static const char *pfslot_lost_why = "-"; /* the last refusal's reason */
__attribute__((unused)) static int pfslot_lost_rise(unsigned k) {
    if (k < 2 || k > PILOT_SLOTS || !pslots[k].aboard || !pslots[k].docked || pslots[k].controller) {
        return 1;
    }
    const char *const stage = pfslot_stage, *const why = pfslot_why, *const foot = pfoot_why;
    const int failed = pfslot_failed || pfoot_failed;
    if (pfslot_rise_scoped(k)) {
        return 1;
    }
    if (failed || !pfslot_refused) {
        return 0;
    }
    pfslot_lost_why = pfslot_why;
    pfslot_stage = stage;
    pfslot_why = why;
    pfoot_why = foot;
    pfslot_failed = pfoot_failed = 0;
    InterlockedIncrement64(&pfslot_lost_refused);
    return 2;
}
/* Every step before the slots' records (pilot_native/pass.h), each due slot in its scope. */
static int pfslot_owner_pass(void) {
    if (!pslot_armed) {
        return 1;
    }
    for (unsigned k = 2; k <= PILOT_SLOTS; k++) {
        const int owner = pfslot_owner_take(k), story = pfslot_story_take(k);
        if (!owner && !story) {
            continue;
        }
        if (!pfslot_rise_scoped(k)) {
            return 0;
        }
        InterlockedIncrement64(owner ? &pfslot_owner_stood : &pfslot_story_stood);
    }
    return 1;
}

/* ---- X4's tables ---- */

static void **pfslot_owner_entry(unsigned i) {
    return (void **)(X4B(pnat_base, pfslot_owner_tables[i]) + 8u * PFSLOT_OWNER_SLOT);
}
static int pfslot_owner_swap(void **at, void *expected, void *value) {
    DWORD old, ignored;
    if (!VirtualProtect(at, 8, PAGE_READWRITE, &old)) {
        return 0;
    }
    void *actual = InterlockedCompareExchangePointer((void *volatile *)at, value, expected);
    VirtualProtect(at, 8, old, &ignored);
    return actual == expected;
}
static int pfslot_owner_uninstall(void) {
    int ok = 1;
    if (!pfslot_owner_installed) {
        return 1;
    }
    for (unsigned i = 0; i < PFSLOT_OWNER_TABLES; i++) {
        ok &= pfslot_owner_swap(pfslot_owner_entry(i), (void *)pfslot_owner_question, (void *)pfslot_owner_original);
    }
    if (ok) {
        pfslot_owner_installed = 0;
    }
    return ok;
}
/* With the walking hook (pfslot_hook_install): all five or none. */
static int pfslot_owner_install(void) {
    void *const own = (void *)X4B(pnat_base, PFSLOT_OWNER_ASK);
    if (!pfslot_owner_on || pfslot_owner_installed) {
        return 1;
    }
    pfslot_owner_original = (pfslot_owner_fn)own;
    for (unsigned i = 0; i < PFSLOT_OWNER_TABLES; i++) {
        if (!pfslot_owner_swap(pfslot_owner_entry(i), own, (void *)pfslot_owner_question)) {
            while (i--) {
                (void)pfslot_owner_swap(pfslot_owner_entry(i), (void *)pfslot_owner_question, own);
            }
            return 0;
        }
    }
    pfslot_owner_installed = 1;
    return 1;
}
/* gate.pilot_foot_owner(), after gate.pilot_foot_slots, before the first tick. */
static int pfslot_owner_arm(void) {
    if (pfslot_owner_on) {
        return 1; /* an identical re-arm (the UI's reload) */
    }
    if (stats.issued || GetCurrentThreadId() != ui_thread) {
        return pstk_arm_refuse("late_or_thread");
    }
    if (!pfslot_armed) {
        return pstk_arm_refuse("foot_slots");
    }
    if (!hash_ok(X4P(PFSLOT_OWNER_ASK), PFSLOT_OWNER_ASK_SIZE,
                 "69f7d46ebd746d9e9c5a9e482d850a4cd16c7fd1500c1a6629449df2586385ba")) {
        return pstk_arm_refuse("foot_owner_pin");
    }
    for (unsigned i = 0; i < PFSLOT_OWNER_TABLES; i++) {
        void *is = NULL;
        if (!read_local(pfslot_owner_entry(i), &is, 8) || is != (void *)X4P(PFSLOT_OWNER_ASK)) {
            return pstk_arm_refuse("foot_owner_table");
        }
    }
    memset((void *)pfslot_owner_due, 0, sizeof(pfslot_owner_due));
    memset((void *)pfslot_story_due, 0, sizeof(pfslot_story_due)); /* a word of the session before */
    pfslot_owner_asked = pfslot_owner_stood = pfslot_owner_left = 0;
    pfslot_lost_refused = 0;
    pfslot_lost_why = "-";
    pfslot_owner_on = 1;
    return 1;
}
