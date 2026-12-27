/* What player 1's hands hold at the first steps of a start, a Continue or a resync: the same on every PC.
 * Every PC loads the save, and X4 takes the throttle from it. From then on X4 reads the PC's own devices: a stick or a
 * throttle lever tells its place when X4 first asks, and that place becomes the throttle of player 1's ship, on player
 * 2's PC as on the host's. Our pass takes the controls away in step 1 only, behind the input and the controller's update
 * of that step, so the ship flew off with another throttle on the PC that has such a device.
 * So the throttle is noted as X4 makes the controller. Until the controls are taken every frame puts what a device can
 * write back to X4's own defaults and to the noted throttle, behind X4's reading of the devices and before the update.
 * The flight keys themselves: X4 switches them on behind the load, before the first step, and step 1 switches them off
 * again for the pass. Each switch gives player 1's ship a new way. On a PC with a menu open in the load X4 asks for no
 * flight keys, so neither happened there. The one look of the probe before step 1 (gate.start_stand) makes up for it.
 * Not on a late joiner: its hands come from the host with the package (players/slots/pilot_join_modules/hands.h).
 * 'observe' (native_gate_ctl_setpoint) counts and leaves X4's values.
 * The log's row START_HANDS: the save's throttle, the one found at step 1, the bytes a device had changed; stand=1: the
 * look before step 1 was there, on=1: a menu had kept the flight keys off and we switched them on, shut: another player's
 * hands were in the bank; again: the share was lost and retaken; off=1: step 1 switched them off. On every PC stand=1 off=1.
 * History: docs/native/history/start_hands.md */
#include "x4/input/controller_made.h"
#define SHANDS_BANK 0x2f4b720u     /* the bank of controls, 0x278 bytes (players/slots/virtual_players) */
#define SHANDS_THROTTLE 0x3cu      /* in it: the setpoint */
/* the throttle wanted and smoothed: worked out by the steps, so only before the first */
#define SHANDS_SMOOTHED 0x40u
#define SHANDS_HOLD 0x31c1fd8u     /* since when the yaw is held; -1: not */
#define SHANDS_TRIGGERS 0x38f0728u /* four held triggers */
typedef struct {
    uint16_t at, size;
} shands_part;
/* What devices write. Left out: the throttle's limits, the steering mode and the state behind the flight flag, which the
 * ship's own numbers and the steps make; the share of the menus, which is this PC's own. */
static const shands_part shands_parts[] = {
        {0x00u, 0x3cu},  /* turns: mouse, keys, stick, and what the update made of them */
        {0x50u, 0x14u},  /* the throttle axis' last place, its hold, the key's ramp */
        {0x65u, 0x02u},  /* the throttle axis turned round, match speed */
        {0x68u, 0x48u},  /* strafing: as the turns */
        {0xb0u, 0x02u},  /* full stop */
        {0xc8u, 0x40u}}; /* held keys, since when each axis is held */
#define SHANDS_PARTS (sizeof(shands_parts) / sizeof(*shands_parts))
/* X4's defaults (0xd85100) are zero but for these times, which are -1: not held. */
static const uint16_t shands_times[] = {0x58u, 0x90u, 0xa0u, 0xa8u, 0xe0u, 0xe8u, 0xf0u, 0xf8u, 0x100u};
#define SHANDS_TIMES (sizeof(shands_times) / sizeof(*shands_times))
#define SHANDS_COVERED 0x108u
#define SHANDS_ENABLED 0xc0u  /* the player's controls are allowed at all: the save's */
#define SHANDS_FLIGHT 0x108u  /* the flight keys are on */
#define SHANDS_MAPPING 0x10u  /* X4's input object: its contexts */

static uint64_t join_tick_base(void); /* session/join/join.h: a late joiner's save step, else 0 */
static int join_import_active(void);  /* session/join/join/joiner_import.h: a late joiner's load */
static struct {
    int installed;
    unsigned char *page, patched[CMADE_HEAD];
    cmade_fn original_test;
    unsigned made, differed, later;
    unsigned stand, on, shut; /* the look before step 1 */
    unsigned again, off;      /* step 1: the controls off */
    pilot_refresh_fn refresh_test;
    void (*off_test)(int context, char active);
    void (*on_test)(void *mapping, int context);
    unsigned char *(*controller_test)(void);
    float loaded, seen;
    uint64_t row;     /* the step of the last row */
    unsigned test_slot; /* X4MP_TEST_START_AXIS */
    float test_place;
} shands;

static void shands_defaults(unsigned char *bank) {
    const double none = -1.0;
    memset(bank, 0, SHANDS_COVERED);
    for (unsigned i = 0; i < SHANDS_TIMES; i++) {
        memcpy(bank + shands_times[i], &none, 8);
    }
}
/* `size` bytes at `to`: how many are not as in `from`; with `write` they are then. */
static unsigned shands_set(unsigned char *to, const void *from, unsigned size, int write) {
    unsigned apart = 0;
    for (unsigned i = 0; i < size; i++) {
        apart += to[i] != ((const unsigned char *)from)[i];
    }
    if (apart && write) {
        memcpy(to, from, size);
    }
    return apart;
}
/* The bytes that a device had changed; with `write` they are put back. */
static unsigned shands_put(int write, int before_first) {
    unsigned char bank[SHANDS_COVERED], *const live = X4P(SHANDS_BANK);
    const double none = -1.0;
    const uint32_t released = 0;
    unsigned apart = 0;
    shands_defaults(bank);
    memcpy(bank + SHANDS_THROTTLE, &shands.loaded, 4);
    for (unsigned i = 0; i < SHANDS_PARTS; i++) {
        apart +=
                shands_set(live + shands_parts[i].at, bank + shands_parts[i].at, shands_parts[i].size, write);
    }
    apart += shands_set(live + SHANDS_THROTTLE, bank + SHANDS_THROTTLE, 4, write);
    if (before_first) {
        apart += shands_set(live + SHANDS_SMOOTHED, bank + SHANDS_SMOOTHED, 8, write);
    }
    apart += shands_set(X4P(SHANDS_HOLD), &none, 8, write);
    return apart + shands_set(X4P(SHANDS_TRIGGERS), &released, 4, write);
}
/* What the first step finds beside them, equal on every PC by itself: the limits, the bound flag, the state behind the
 * flight flag. The flag itself is not: shands_park. */
static uint32_t shands_rest(void) {
    static const shands_part rest[] = {{0x40u, 0x10u}, {0x64u, 0x01u}, {0x10au, 0x16eu}};
    uint32_t hash = 2166136261u;
    for (unsigned i = 0; i < sizeof(rest) / sizeof(*rest); i++) {
        for (unsigned b = 0; b < rest[i].size; b++) {
            hash = (hash ^ X4P(SHANDS_BANK)[rest[i].at + b]) * 16777619u;
        }
    }
    return hash;
}
static void shands_row(int write, uint32_t rest) {
    char row[320];
    const int n = snprintf(row, sizeof(row),
                           "[X4LAN] NATIVE_GATE START_HANDS tick=%llu mode=%s made=%u loaded=%.6f seen=%.6f "
                           "differed=%u later=%u flight=%u rest=%08x stand=%u on=%u shut=%u again=%u off=%u\r\n",
                           (unsigned long long)stats.issued, write ? "on" : "observe", shands.made,
                           (double)shands.loaded, (double)shands.seen, shands.differed, shands.later,
                           (unsigned)X4P(SHANDS_BANK)[SHANDS_FLIGHT], (unsigned)rest, shands.stand, shands.on,
                           shands.shut, shands.again, shands.off);
    if (n > 0 && n < (int)sizeof(row)) {
        crash_note_write(row, n);
    }
    shands.row = stats.issued;
}

/* Around X4's constructor: the throttle as this load leaves it. A seat taken in play makes one too: not noted. */
static void *shands_made(void *controller, void *owner, void *save, void *unused) {
    const cmade_fn original = shands.original_test ? shands.original_test : cmade_original(shands.page);
    void *const result = original(controller, owner, save, unused);
    if (stats.active && !stats.issued) {
        memcpy(&shands.loaded, X4P(CTLS_SETPOINT), 4);
        shands.seen = shands.loaded;
        shands.differed = shands.later = 0;
        shands.stand = shands.on = shands.shut = shands.again = shands.off = 0;
        shands.row = 0;
        ++shands.made;
    }
    return result;
}
/* The step in which our pass takes the controls (players/input/pilot_native/pass.h). */
static uint64_t shands_until(void) {
    return pilot_armed ? pilot_start - PILOT_SUPPRESS_LEAD : 1u;
}
/* A joiner whose save is of a later step; one of an earlier step goes through the start with everyone (pilot_inputs/pass.h). */
static int shands_joins_late(void) {
    const uint64_t base = join_tick_base();
    return base && base + 1 + 5 > pilot_start;
}
/* A session of several players whose controls the pass takes. */
static int shands_ours(void) {
    return pilot_armed && pilot_suppress && pnat_armed && pnat_mode == PNAT_MODE_STOCK &&
           (pstk_slot_mask & ~1u);
}
/* The one look between the load and step 1, behind X4's keys of the load's own frame (its input update, 0x1250170, runs
 * behind the ship's move and before the UI). Where no menu was open X4 has switched the flight keys on there. Where one was
 * they are off, and X4's own switch does the same here: the same frame, the same time, the same world. It keeps the three
 * requests as active, so X4 switches them off among the keys of step 1, as on the other PCs. 1: they are on. */
static int shands_stand(void) {
    static const int asked[] = {8, 0xf, 0x10}; /* SPACE, SHIP, FLIGHT: what 0xd8d9d0 asks for, in X4's order */
    unsigned char *const bank = X4P(SHANDS_BANK), *input = NULL;
    void (*const on)(void *, int) =
            shands.on_test ? shands.on_test
                           : (void (*)(void *, int))X4P(X4_RVA_INPUT_PROCESS_EVENTS_A_WHOLE);
    if (!stats.active || !image || stats.issued || !shands.made || !shands_ours() || join_import_active() ||
        join_tick_base()) {
        return 0;
    }
    ++shands.stand;
    if (pres_open || pstk_scope_slot) {
        ++shands.shut;
        return 0;
    }
    if (!bank[SHANDS_FLIGHT] && bank[SHANDS_ENABLED] &&
        (shands.controller_test ? shands.controller_test() : pilot_player_controller()) &&
        read_local(X4P(CTLS_INPUT), &input, 8) && input) {
        for (unsigned i = 0; i < sizeof(asked) / sizeof(*asked); i++) {
            on(input + SHANDS_MAPPING, asked[i]);
        }
        shands.on += bank[SHANDS_FLIGHT];
    }
    return bank[SHANDS_FLIGHT];
}
/* Our share of X4's controls (pilot_inputs/controls.h), which the pass of step 1 takes: here, before the ship's move of
 * that step. X4 stops the ship as the flight keys go off, travel mode too, where 'stop ship in menus' is on. That is each
 * PC's own choice, so the options are player 1's before it, as in the pass. */
static void shands_park(void) {
    uint32_t *const counter = (uint32_t *)X4P(X4_RVA_PLAYER_CONTROLLER_CONTROLS_DEACTIVATION_COUNT);
    unsigned char *const contexts = X4P(X4_RVA_PLAYER_CONTROLLER_INPUT_CONTEXTS_REQUESTED);
    const pilot_refresh_fn refresh =
            shands.refresh_test ? shands.refresh_test : (pilot_refresh_fn)X4P(0xd9cc30);
    uint32_t count = 0;
    if (!shands_ours() || !read_local(counter, &count, 4)) {
        return;
    }
    pstk_fly_step();
    pstk_settings_hold(pnat_base);
    if (pilot_controls_owned && !count) { /* X4 set its count back to none */
        pilot_controls_owned = 0;
        ++shands.again;
    }
    if (!pilot_controls_owned) {
        pilot_controls_take(refresh, counter, contexts, 1);
    }
    if (pilot_controls_owned && X4P(SHANDS_BANK)[SHANDS_FLIGHT]) {
        void (*const off)(int, char) =
                shands.off_test ? shands.off_test : (void (*)(int, char))X4P(PNAT_SPACE_RVA);
        off(8, 0);
        ++shands.off;
    }
}
/* Every step, behind X4's look at its devices and before the controller's update; `write` 0: observe. */
static void shands_frame(int write) {
    const uint64_t step = stats.issued;
    if (!stats.active || !image) {
        return;
    }
    const int others = pres_open || pstk_scope_slot; /* the bank holds another player's hands */
    if (!shands.made) {
        /* No controller made in the load (a start on foot): said once, never silent. */
        if (!step) {
            shands.row = 0;
        } else if (step == 1 && !shands.row && !others && !shands_joins_late()) {
            shands.loaded = shands.seen = 0;
            shands.differed = shands.later = 0;
            shands_row(write, shands_rest());
        }
        return;
    }
    if (step > shands_until() || shands_joins_late()) {
        shands.made = 0; /* the start is over, or it is a late joiner's */
        return;
    }
    if (others) {
        return;
    }
    if (step == 1 && shands.test_slot && shands.test_slot == stats.slot) {
        cmade_axis(shands.test_place);
    }
    if (step <= 1) {
        if (write && step) {
            shands_park();
        }
        const uint32_t rest = shands_rest();
        memcpy(&shands.seen, X4P(CTLS_SETPOINT), 4);
        shands.differed += shands_put(write, 1);
        if (step == 1) {
            shands_row(write, rest);
        }
    } else {
        shands.later += shands_put(write, 0);
        if (step == shands_until() && shands.row != step) {
            shands_row(write, shands_rest());
        }
    }
}

/* Test only, X4MP_TEST_START_AXIS=<slot>:<thousandths>: on that player's PC X4's own handler hears in step 1 that the
 * throttle lever stands there, as from a stick. */
static void shands_test_read(void) {
    char text[24], *end = text;
    const DWORD got = GetEnvironmentVariableA("X4MP_TEST_START_AXIS", text, sizeof(text));
    shands.test_slot = 0;
    if (got && got < sizeof(text)) {
        const unsigned long slot = strtoul(text, &end, 10);
        if (slot && slot <= PILOT_SLOTS && *end == ':') {
            shands.test_slot = (unsigned)slot;
            shands.test_place = (float)strtoul(end + 1, NULL, 10) / 1000.0f;
        }
    }
}
static int shands_restore(void) {
    if (shands.installed && view_cas_bytes(CMADE_ENTRY, shands.patched, cmade_pin, CMADE_HEAD)) {
        shands.installed = 0;
    }
    return !shands.installed;
}
/* Before every load, a resync's too: no controller is in the making. A round given up within its start leaves its note,
 * and only in an X4 that goes on: a load that makes no controller must not find it. */
static int shands_arm(void) {
    shands.made = 0;
    shands_test_read();
    if (shands.installed) {
        return 1;
    }
    if (!cmade_pins() || !(shands.page || (shands.page = ctls_alloc_page()))) {
        return 0;
    }
    DWORD old;
    if (!VirtualProtect(shands.page, 0x1000, PAGE_READWRITE, &old) ||
        !cmade_prepare(shands.page, shands.patched, shands_made) ||
        !view_cas_bytes(CMADE_ENTRY, cmade_pin, shands.patched, CMADE_HEAD)) {
        return 0;
    }
    shands.installed = 1;
    return 1;
}
