/* Foot doors: X4's doors open for players 2..N on foot as they open for player 1.
 * X4 opens a door when an entity of the room stands at its trigger. A walking player 2..N is in none of the
 * room's lists, so no door opened for them. Here X4's test also asks for each walking slot's player.
 * Turn on: part of native_gate_pilot_foot_bodies (on by default); installed with the bodies' room change.
 * Limits: no stop reason; when a pin differs the doors stay as X4 has them.
 * History: docs/native/history/pilot_foot_doors.md */

#ifndef X4MP_RUST_PILOT_FOOT_DOORS /* the C module; Rust: src/native/rust/engine */
/* How it works.
 * X4's presence test has four calls, all in the trigger walk of the player's update. Its entry jumps to
 * our wrapper. The wrapper runs X4's own answer through a trampoline. When that answer is no, it runs X4's
 * test for each walking slot's player: its flag, the trigger's filter, the room, and the cylinder round the
 * trigger with the player's place from GetTransformRelativeTo. One trigger's answer is kept for the rest of
 * that tick's walk of it. All of it runs where X4 runs it, from simulation state only. */

/* Entry points.
 *   pfdoor_install(on)    players/on_foot/pilot_foot_body.h pfbody_moves_install: at arming and restore;
 *                         needs the transporter part installed (pftr_relative, pftr_identity)
 *   pfdoor_present(...)   called by X4: the patched entry of its presence test, from the four calls of the
 *                         trigger walk; main thread, in each player's update, every PC alike
 *   pfdoor_walker_of(k)   players/on_foot/pilot_foot_people.h pfppl_walks: who walks; a test may swap it */

/* Switches and status (session defaults: tools/dev/native_gate_defaults.lua).
 *   native_gate_pilot_foot_bodies   on by default; this part is installed with its room change
 *   No stop reason: a door that cannot be asked about stays as X4 has it.
 *   Status: doors=installed/asks/slot_asks/opened/other_room/far/early in the bodies' row (pfbody_status); opened
 *   counts a trigger nobody else stood at, held by a slot's player. door_nobody= and door_place= stand in the
 *   why row. */

#include "players/on_foot/pilot_foot_doors/types.h"

/* ---- X4 code we call and patch ---- */

#include "players/on_foot/pilot_foot_doors/c_shared.h" /* pfdoor_head (tests read it) */

/* ---- State ---- */

/* Set at install (UI thread): the trampoline to X4's own test, or a test's; the entry's jump. The installed
 * flag and the counters are declared in pilot_foot_body.h: its status row prints them. */
static pfdoor_present_fn pfdoor_native;
static unsigned char pfdoor_patched[5];
/* Main thread: the last trigger's answer, kept for the rest of that tick's walk of it. */
static pfdoor_kept pfdoor_last;

/* ---- Who walks ---- */

/* The player of slot k when it walks, else NULL (a test may stand in its own). */
static unsigned char *pfdoor_walker(unsigned k) {
    return pfslot_walking_fpc(k) && pfslots[k].walking && !pilot_slots[k - 1].dead ? pslots[k].player : NULL;
}
static unsigned char *(*pfdoor_walker_of)(unsigned) = pfdoor_walker;

/* ---- X4's test for a slot's player ---- */

/* X4's room and filter functions, set at install (a test may set its own). */
static pfdoor_room_fn pfdoor_room;
static pfdoor_filter_fn pfdoor_filter;
/* X4's cylinder: the place's distance outside the box's half sizes on each axis, then within the radius
 * across and the height up and down. box: half sizes [0..2], centre [4..6], radius [12], height [13]. */
static void pfdoor_delta(const float place[3], const float box[14], float d[3]) {
    for (unsigned i = 0; i < 3; i++) {
        float x = place[i] - box[4 + i];
        if (x <= 0.0f) {
            x = box[i] + x;
            if (x >= 0.0f) {
                x = 0.0f;
            }
        } else {
            x = x - box[i];
            if (x <= 0.0f) {
                x = 0.0f;
            }
        }
        d[i] = x;
    }
}
static float pfdoor_excess(const float place[3], const float box[14]) {
    float d[3];
    pfdoor_delta(place, box, d);
    const float across = sqrtf(d[0] * d[0] + d[2] * d[2]) - box[12];
    const float up = fabsf(d[1]) - box[13];
    return across > up ? across : up;
}
static int pfdoor_in_cylinder(const float place[3], const float box[14]) {
    float d[3];
    pfdoor_delta(place, box, d);
    return d[0] * d[0] + d[2] * d[2] < box[12] * box[12] + 0.0001f && fabsf(d[1]) < box[13] + 0.0001f;
}
static int pfwhy_replace(int valid, uint64_t previous, uint64_t window, float best, float excess) {
    return !valid || previous != window || excess < best;
}
#include "players/on_foot/pilot_foot_doors/ahead.h"
#include "players/on_foot/pilot_foot_doors/c_kept_why.h"
/* X4's test for a walking slot's player: 1 when it stands at the trigger. */
static int pfdoor_slot_near(unsigned char *player, void *component, void *trigger) {
    uint32_t flags = 0;
    uint64_t filter = 0;
    float *box = NULL;
    float b[14];
    double now = 0;
    void *mine = NULL, *theirs = NULL;
    int fault = 0, in = 0, placed = 0;
    __attribute__((aligned(16))) float m[16];
    if (!pftr_relative || !pfdoor_room || !pfdoor_filter || !pnat_fn.time || !pnat_fn.time(&now)) {
        return 0;
    }
    if (!x4_entity_read_flags_at(player, &flags, 4) || (flags & X4_ENTITY_FLAG_NO_TRIGGER) ||
        !x4_trigger_read_filter_at(trigger, &filter, 8) || !x4_trigger_read_box_at(trigger, &box, 8) ||
        !box || !read_local(box, b, sizeof(b))) {
        return 0;
    }
    pftr_identity(m);
    __try {
        if (filter && !pfdoor_filter(player, (unsigned char *)trigger + 0x20)) {
            in = -1;
        } else {
            pfdoor_room(player, &mine, 1);
            pfdoor_room(component, &theirs, 1);
            pftr_relative(player, m, now, component, 0);
            placed = 1;
            in = !mine || mine != theirs ? -2 : pfdoor_in_cylinder(m, b);
        }
    } __except (GetExceptionCode() == EXCEPTION_ACCESS_VIOLATION ? EXCEPTION_EXECUTE_HANDLER
                                                                 : EXCEPTION_CONTINUE_SEARCH) {
        fault = 1;
    }
    if (!fault && placed) {
        pfwhy_guest(player, component, mine, theirs, in, pfdoor_excess(m, b));
    }
    if (fault || in < 0) {
        if (in == -2) {
            InterlockedIncrement64(&pfdoor_other_room);
        }
        return 0;
    }
    if (pfdoor_ahead.on && pfdoor_ahead.asking &&
        pfdoor_comes(pfdoor_ahead.tracks[pfdoor_ahead.asking], component, now, m, b) && !in) {
        InterlockedIncrement64(&pfdoor_early);
        in = 1;
    }
    if (!in) {
        InterlockedIncrement64(&pfdoor_far);
    }
    return in;
}
static int (*pfdoor_slot_at)(unsigned char *, void *, void *) = pfdoor_slot_near;

/* ---- The wrapper ---- */

/* Before Positional::InitPartAnimations runs (attention < 7, e.g. Xenon PE teleport arrival),
 * component->animations (+0x208) is NULL or holds an empty sequence vector ({begin == end}). X4's
 * GetPartInstance (0x7559b0) returns NULL then, so UpdateTriggers (0x73a0f0) still latches trigger->state = 2
 * (open) without playing an animation, sealing the doors once parts instantiate closed at attention >= 7. */
static int pfdoor_parts_unloaded(const void *component) {
    const void *parts = NULL;
    uintptr_t bounds[2] = {0, 0};
    if (!component || !x4_positional_read_animations_at(component, &parts, sizeof(parts))) {
        return 0;
    }
    if (!parts) {
        return 1;
    }
    return read_local(parts, bounds, sizeof(bounds)) && bounds[0] == bounds[1];
}

/* Whether a walking slot's player stands at that trigger; the answer is kept for the rest of the tick. */
static int pfdoor_slots_at(void *unused, void *component, void *trigger) {
    (void)unused;
    if (pfdoor_last.valid && pfdoor_last.component == component && pfdoor_last.trigger == trigger &&
        pfdoor_last.tick == stats.issued) {
        return pfdoor_last.present;
    }
    int present = 0;
    for (unsigned k = 1; k <= PILOT_SLOTS && !present; k++) {
        unsigned char *player = k == 1 ? pfdoor_first() : pfdoor_walker_of(k);
        if (!player) {
            continue;
        }
        InterlockedIncrement64(&pfdoor_slot_asks);
        pfdoor_ahead.asking = k;
        if (pfdoor_slot_at(player, component, trigger)) {
            present = 1;
        }
        pfdoor_ahead.asking = 0;
    }
    pfdoor_last.component = component;
    pfdoor_last.trigger = trigger;
    pfdoor_last.tick = stats.issued;
    pfdoor_last.present = present;
    pfdoor_last.valid = 1;
    if (present) {
        InterlockedIncrement64(&pfdoor_opened);
    }
    return present;
}
/* X4's four calls land here: X4's answer, else whether a walking slot stands there. No entity: the ask of
 * c_kept_nobody.h, where X4 found nobody. */
static uint64_t pfdoor_present(void *unused, void *entity, void *component, void *trigger) {
    const uint64_t answer = entity ? pfdoor_native(unused, entity, component, trigger) : 0;
    /* A booth a second player's press locked stays closed until its carry (pilot_foot_transport.h). */
    if (pfdoor_installed && pftr_door_held(component, trigger)) {
        int motion[3];
        InterlockedIncrement64(&pftr_door_hits);
        if (read_local((const unsigned char *)trigger + 0x10, motion, sizeof(motion)) && motion[0] == 3 &&
            motion[2] > 0) {
            InterlockedIncrement64(&pftr_door_closing);
        }
        return answer & ~(uint64_t)0xffu;
    }
    InterlockedIncrement64(&pfdoor_asks);
    if (pfdoor_installed && entity && entity == pslot_p1) {
        pfwhy_own_of(entity, component, trigger, (answer & UINT8_MAX) != 0);
    }
    /* X4's bool is the low byte of rax. */
    if (!pfdoor_installed) {
        return answer;
    }
    if (pfdoor_parts_unloaded(component)) {
        return answer & ~(uint64_t)0xffu;
    }
    uint64_t result = answer;
    if (!(answer & 0xffu) && pfdoor_slots_at(unused, component, trigger)) {
        result = (answer & ~(uint64_t)0xffu) | 1u;
    }
    if (pfentry_on && (result & 0xffu)) {
        pfentry_yes(trigger); /* X4LS_DOOR_TRACE (c_kept_why.h) */
    }
    return result;
}

#include "players/on_foot/pilot_foot_doors/locks.h"
#include "players/on_foot/pilot_foot_doors/c_kept_lock.h"
#include "players/on_foot/pilot_foot_doors/c_kept_nobody.h"
#include "players/on_foot/pilot_foot_doors/c_kept_place.h"

/* ---- Install and restore ---- */

/* on: pins checked, the jump and the trampoline on the slots' near page, then the entry's jump. off: X4's
 * first instruction back. */
static void pfdoor_install(int on) {
    if (!on) {
        pflock_install(0);
        pfnobody_install(0);
        pfplace_install(0);
    }
    if (on && !pfdoor_installed) {
        DWORD old, ignored;
        int32_t rel = 0;
        if (!pnat_base || (!pslot_page && !(pslot_page = pslot_alloc_page()))) {
            return;
        }
        if (!pftr_installed || !hash_ok(X4P(PFDOOR_PRESENT), PFDOOR_PRESENT_SIZE, PFDOOR_PRESENT_SHA) ||
            !hash_ok(X4P(PFDOOR_PASS), PFDOOR_PASS_SIZE, PFDOOR_PASS_SHA) ||
            !hash_ok(X4P(PFDOOR_ROOM), PFDOOR_ROOM_SIZE, PFDOOR_ROOM_SHA) ||
            !hash_ok(X4P(PFDOOR_FILTER), PFDOOR_FILTER_SIZE, PFDOOR_FILTER_SHA) ||
            memcmp(X4B(pnat_base, PFDOOR_PRESENT), pfdoor_head, sizeof(pfdoor_head))) {
            return;
        }
        pfdoor_room = (pfdoor_room_fn)(X4P(PFDOOR_ROOM));
        pfdoor_filter = (pfdoor_filter_fn)(X4P(PFDOOR_FILTER));
        pfdoor_slot_at = pfdoor_slot_near;
        if (!VirtualProtect(pslot_page, PVIEW_PAGE, PAGE_READWRITE, &old)) {
            return;
        }
        pview_abs_jump(pslot_page + PFDOOR_STUB, (void *)pfdoor_present);
        memcpy(pslot_page + PFDOOR_TRAMPOLINE, pfdoor_head, sizeof(pfdoor_head));
        pview_abs_jump(pslot_page + PFDOOR_TRAMPOLINE + sizeof(pfdoor_head),
                       X4B(pnat_base, PFDOOR_PRESENT) + sizeof(pfdoor_head));
        if (!VirtualProtect(pslot_page, PVIEW_PAGE, PAGE_EXECUTE_READ, &ignored)) {
            return;
        }
        FlushInstructionCache(GetCurrentProcess(), pslot_page, PVIEW_PAGE);
        pfdoor_native = (pfdoor_present_fn)(void *)(pslot_page + PFDOOR_TRAMPOLINE);
        pfdoor_walker_of = pfdoor_walker;
        memset(&pfdoor_last, 0, sizeof(pfdoor_last));
        pfdoor_asks = pfdoor_slot_asks = pfdoor_opened = pfdoor_other_room = pfdoor_far = 0;
        pfdoor_early = 0;
        pfdoor_ahead_arm();
        pfwhy_reset();
        pfentry_arm();
        rel = (int32_t)((intptr_t)(pslot_page + PFDOOR_STUB) -
                        (intptr_t)(X4B(pnat_base, PFDOOR_PRESENT) + 5));
        pfdoor_patched[0] = 0xe9;
        memcpy(pfdoor_patched + 1, &rel, 4);
        if (!pview_cas(PFDOOR_PRESENT, pfdoor_head, pfdoor_patched, 5)) {
            return;
        }
        pfdoor_installed = 1;
        pflock_install(1);
        pfnobody_install(1);
        pfplace_install(1);
    } else if (!on && pfdoor_installed) {
        if (pview_cas(PFDOOR_PRESENT, pfdoor_patched, pfdoor_head, 5)) {
            pfdoor_installed = 0;
        }
    }
}
#ifdef X4MP_RUST_SHELL_CHECK
#include "players/on_foot/pilot_foot_doors/rust_check.h"
#endif
#else
#include "players/on_foot/pilot_foot_doors/rust.h"
#endif
