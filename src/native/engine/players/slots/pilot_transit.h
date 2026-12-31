/* Pilot transit: X4's cockpit gate effect for players 2..N, on their own screen.
 * X4 flashes the cockpit at a jump gate or accelerator only for its own player's ship, so on client k slot
 * k's ship passed every gate without it. The passing ship is noted at X4's player test, and in the next UI
 * frame X4's own effect steps run for it inside slot k's presentation scope.
 * The same for a field that damages the ship (radiation, the Tide's wave): pilot_transit/c_kept_field.h.
 * Turn on: native_gate_pilot_present_transit = true (session default; needs native_gate_pilot_present).
 * Limits: one pending pass per UI frame; a fault ends it on this client only.
 * History: docs/native/history/pilot_transit.md */

#ifndef X4MP_RUST_PILOT_TRANSIT /* the C module; Rust: src/native/rust/engine */
/* Entry points.
 *   ptran_pins(), ptran_reset()   pilot_transit_lua gate.pilot_present_transit(1): arming, before
 * gate.pilot_present
 *   ptran_install()               players/slots/pilot_present.h pres_start: the start of presenting; 0 fails
 * it
 *   ptran_uninstall()             pilot_present: the end of presenting
 *   ptran_check()                 core/gate.c every gate tick while installed; 0 stops with PTRAN_STOP_REASON
 *   ptran_gate_test(...)          called by X4 through the trampoline at the gate pass's player test (any
 * thread)
 *   ptran_scope_pass()            pilot_present pres_ui_move: every UI frame, in this client's presentation
 * scope
 *   ptran_field_hurt(...)         called by X4 through a stub behind the damage a field does to a ship
 *   ptran_field_pass()            pilot_present pres_ui_move, behind ptran_scope_pass: the noted field's effect
 *   ptran_row(out, size)          pilot_present: transit= and field= in the PILOT_INPUTS present row */

/* Switches.
 *   native_gate_pilot_present_transit   default on; needs native_gate_pilot_present; not on client 1 */

#include "players/slots/pilot_transit/types.h"

/* ---- State ---- */

#include "players/slots/pilot_transit/c_shared.h"
static volatile LONG64 ptran_pending; /* the noted ship's runtime ID, 0 none */
static volatile LONG64 ptran_notes, ptran_passes, ptran_effects, ptran_external, ptran_other, ptran_faults;
#include "players/slots/pilot_transit/c_shared_fn.h"

#include "players/slots/pilot_transit/c_kept_field.h"
#include "players/slots/pilot_transit/c_kept_pins.h"

/* ---- Noting a pass (any thread) ---- */

/* The trampoline's target: X4's answer unchanged, the passing ship noted when it is slot k's (any thread). */
static void **ptran_gate_test(void *unused, void **out, unsigned char *ship) {
    void **answer = ptran_fn.player_ship(unused, out);
    if (ptran_installed && ship && pres_slot >= 2 && pres_slot <= PILOT_SLOTS) {
        const pslot_slot *s = &pslots[pres_slot];
        unsigned char *own = s->seated && s->player ? (unsigned char *)s->ship : NULL;
        uint64_t id = 0;
        if (own && ship == own && read_local(ship + 8, &id, 8) && id) {
            InterlockedExchange64(&ptran_pending, (LONG64)id);
            InterlockedIncrement64(&ptran_notes);
        }
    }
    return answer;
}

#include "players/slots/pilot_transit/c_kept.h"

/* ---- The effect in the scope ---- */

/* Every UI frame in this client's own presentation scope (pres_ui_move): X4's player branch of the gate pass
 * for the noted ship, as the pass runs it for X4's own player. */
static void ptran_scope_pass(void) {
    if (!ptran_installed || !InterlockedCompareExchange(&pres_open, 0, 0)) {
        return;
    }
    const uint64_t noted = (uint64_t)InterlockedExchange64(&ptran_pending, 0);
    if (!noted) {
        return;
    }
    InterlockedIncrement64(&ptran_passes);
    unsigned char *universe = NULL, *player = NULL;
    if (!read_local(ptran_fn.universe_at, &universe, 8) || !universe ||
        !read_local(universe + PTRAN_PLAYER, &player, 8) || !player) {
        InterlockedIncrement64(&ptran_other);
        return;
    }
    void *ship = NULL, *controlled = NULL, *cockpit = NULL;
    uint64_t id = 0;
    int fault = 0, spawned = 0;
    uint64_t word = 0, *rng = pres_rng_hold(&word);
    __try {
        ptran_fn.player_ship(NULL, &ship);
        if (!ship || !read_local((unsigned char *)ship + 8, &id, 8) || id != noted) {
            InterlockedIncrement64(&ptran_other);
        } else if (ptran_fn.external()) {
            InterlockedIncrement64(&ptran_external);
        } else {
            ptran_fn.controlled(player, &controlled);
            if (controlled) {
                ptran_fn.cockpit(controlled, &cockpit);
            }
            if (cockpit) {
                ptran_fn.fx(cockpit);
                spawned = 1;
            } else {
                InterlockedIncrement64(&ptran_other);
            }
        }
    } __except (GetExceptionCode() == EXCEPTION_ACCESS_VIOLATION ? EXCEPTION_EXECUTE_HANDLER
                                                                 : EXCEPTION_CONTINUE_SEARCH) {
        fault = 1;
    }
    pres_rng_back(rng, word);
    if (fault) {
        InterlockedIncrement64(&ptran_faults);
        ptran_why = "gate_fault";
        ptran_uninstall();
        return;
    }
    if (spawned) {
        InterlockedIncrement64(&ptran_effects);
    }
}

/* ---- Status ---- */

static void ptran_reset(void) {
    ptran_notes = ptran_passes = ptran_effects = ptran_external = ptran_other = ptran_faults = 0;
    ptran_pending = 0;
    ptran_why = "-";
}
static int ptran_status(char *out, size_t capacity) {
    const int n =
            snprintf(out, capacity, " transit=%d/%d/%lld/%lld/%lld/%lld/%lld/%lld", ptran_on, ptran_installed,
                     (long long)ptran_notes, (long long)ptran_passes, (long long)ptran_effects,
                     (long long)ptran_external, (long long)ptran_other, (long long)ptran_faults);
    return n > 0 && (size_t)n < capacity ? n : 0;
}
#else
#include "players/slots/pilot_transit/rust.h"
#endif
