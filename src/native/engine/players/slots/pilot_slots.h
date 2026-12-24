/* Pilot slots: players 2..N fly their ships through X4's own player code, the same on every client.
 * X4 has one player. Each slot k gets its own player object P_k and PlayerController C_k, and X4's
 * player control path runs for it inside a slot scope: the player block and the universe's player are
 * slot k's, and every byte is back at the exit. Outside its scope C_k answers from slot k's last values.
 * Turn on: native_gate_pilot_stock_slots = 'all' (session default; needs native_gate_pilot_stock).
 * Limits: only the frame thread opens a scope, never nested. History: docs/native/history/pilot_slots.md */

#ifndef X4MP_RUST_PILOT_SLOTS /* the C module; Rust: src/native/rust/engine */
/* How it works.
 * Take-2: X4's factory makes P_k, never connected to the world tree. Take-1: in scope k the ship's own
 * take-control makes C_k as for X4's player; C_k gets a private copy of the PlayerController vtable.
 * Every frame slot k's records replay in scope k after slot 1's, and X4's re-pointed update call runs
 * C_k's update in scope k after the canonical one. The copy runs C_k's upkeep, docking and contact entries
 * in scope k and answers its getters outside from slot k's last values. Stop+1: C_k released in scope k. */

/* Entry points (frame thread unless named; callers in players/input/pilot_native.h unless named).
 *   pslot_pins, pslot_use_image, pslot_arm_using   arming, UI thread, before the first tick
 *   pslot_pass(tick)             every pass: construct at take-2, seat at take-1, then the live checks
 *                                and the per-player passes; the release at stop+1
 *   pslot_replay(tick)           every pass, after slot 1's replay: each seated slot's records in its scope
 *   pslot_restore()              the session's stop
 *   pslot_stop_deferred()        core/gate.c's tick gate: a stop found off the frame thread lets frames run
 *   pslot_update, pslot_lookup   X4: the re-pointed calls in UniverseFrameUpdate, every frame
 *   pslot_ctl_end(controller)    X4: the PlayerController destructor's entry, any thread
 *   phud_started, phud_stopped   X4: the dispatch of the two flight control events, the UI's delivery
 *   pslot_vf*, routes, thunks    X4: calls through C_k's vtable copy, any thread
 *   pslot_authority              pilot_native's authority patch, any thread
 *   pslot_enter, pslot_leave     about 20 modules: around X4 calls that must run as slot k
 *   pslot_call_begin/end, pslot_scope_begin   mission_owners, pilot_inputs: one call in slot k's scope
 *   pslot_can_enter, pslot_ship_dying   on_foot modules, pilot_teleport: may a scope open, is a ship dying
 *   pslot_construct, pslot_seat, pslot_seat_ship, pslot_release, pslot_retire
 *                                seat changes: pilot_death, pilot_foot_slots, pilot_teleport, pilot_join,
 *                                pilot_start, pilot_helm
 *   pslot_canonical_vtable, pslot_vtable_is_copy   about ten readers that must see X4's own vtable
 *   pslot_alloc_page()           about 20 modules at install: a page within rel32 of the call site
 *   phud_edge(slot, active, now)   pilot_stock: this client's own slot's replayed SPACE edge
 *   pslot_status, pslot_refusal_text, pslot_callers_text   pilot_stock's status row; gate.pilot_why and
 *                                gate.pilot_stock_callers (pilot_inputs_lua.h, pilot_slots_lua.h)
 *   pslot_post_name, pslot_post_index   pilot_slots_lua, pilot_join_modules, pilot_start: posts by name
 *   pslot_bank_u8, pslot_own_player   pilot_stock: a byte of slot k's stored bank, its player
 *   vpl_slot_*                   pilot_foot: slot k's player, ship and controller while seated */

/* Switches (session defaults: tools/dev/native_gate_defaults.lua).
 *   native_gate_pilot_stock_slots           'all' (default): every slot is a stock slot; needs pilot_stock
 *   native_gate_pilot_slots_post            true (default): ship k's pilot post holds P_k in scope k;
 *                                           2 'held' (an experiment, off): also while P_k is at its controls
 *   native_gate_pilot_slots_room_attention  true (default): players/slots/pilot_room_attention.h
 *   native_gate_pilot_first_stores          a diagnostic (off); tools/build_play_overlay.py sets it in games
 *                                           with join slots open: an absent slot's first store at the take
 *   native_gate_pilot_seat_live_pose        a diagnostic (off): a late seat reads its ship's pose live
 *   native_gate_pilot_slots_registry        a diagnostic (off): gate.pilot_slots_registry, pilot_slots_lua.h
 *   native_gate_runtime_ids                 true (default): its set mode gives each step its join range
 *   native_gate_pilot_foot_slots, native_gate_pilot_chair, native_gate_pilot_helm
 *                                           true (defaults): their own modules, called at the seats
 * Stop: PSLOT_STOP_REASON (161); the why names the failed step ("take_controller", "drive_leave:parent"). */

/* Parts, in include order; each needs only the ones above it. types.h, c_shared.h, vtable_copy.h and
 * c_kept_*.h stay C in both builds (the parts not ported yet; the Rust build's shell includes them in order).
 *   pilot_slots/types.h                  X4's player controller, the slot's record, X4's functions, the steps
 *   pilot_slots/c_shared.h               the whole state, in the C build's order of definition
 *   pilot_slots/join_ranges.h            the runtime ID ranges of the steps that build P_k, for a joiner
 *   pilot_slots/vtable_copy.h            the routes of slots 6/7/10, the PlayerController branches, the
 *                                        thunks (naked asm: stays C)
 *   pilot_slots/pins.h                   the pins' table and the update call's bytes (both builds)
 *   pilot_slots/x4_needs.h               the pins, and X4's functions the slots call
 *   pilot_slots/pilot_post.h             ship k's pilot post holds P_k inside scope k
 *   pilot_slots/scope_state.h            the slot scope's state, the other modules' entries (both builds)
 *   pilot_slots/scope_store.h            the scope's store, the answers at its exit, the routes, the
 *                                        failure names, enter and leave with the exit's checks
 *   pilot_slots/wrapped_calls_state.h    the first refusal, the switches' counters and hooks (both builds)
 *   pilot_slots/update_state.h           the updates' state, the flag's and the lookup's sites (both builds)
 *   pilot_slots/update.h                 X4's calls through C_k's vtable copy, one from another slot's scope,
 *                                        the authority test; the seated slots' updates, where X4 runs its
 *                                        own player's
 *   pilot_slots/construct_state.h        its state and the other modules' seat hooks (both builds)
 *   pilot_slots/seat_state.h             a seat's state: the untaken seat, saved starts (both builds)
 *   pilot_slots/construct.h              P_k's construction, its seat pointers and their end; a seat: the
 *                                        take of the controls, posts, saved starts, late seats
 *   pilot_slots/hud_state.h              the HUD events' and the controller end's state (both builds)
 *   pilot_slots/hud_events.h             the flight control events for this client's own slot's HUD
 *   pilot_slots/controller_end.h         X4 ends a slot's controller at a docking: in the slot's scope
 *   pilot_slots/hooks_state.h            room attention's and the passes' prototypes (both builds)
 *   pilot_slots/lifecycle_state.h        the stop's wait counter (both builds)
 *   pilot_slots/status.h                 the near page, the call sites in and out, the take-1 seat pass;
 *                                        release, the caller table, the pass's checks, the pass, replay, arm;
 *                                        the slots' part of the status row
 * Lua methods: pilot_slots/pilot_slots_lua.h (core/gate.c's method list). */

#include "players/slots/pilot_slots/types.h"
#include "players/slots/pilot_slots/c_shared.h"
#include "players/slots/pilot_slots/join_ranges.h"
#include "players/slots/pilot_slots/vtable_copy.h"
#include "players/slots/pilot_slots/pins.h"
#include "players/slots/pilot_slots/x4_needs.h"
#include "players/slots/pilot_slots/pilot_post.h"
#include "players/slots/pilot_slots/scope_state.h"
#include "players/slots/pilot_slots/scope_store.h"
#include "players/slots/pilot_slots/wrapped_calls_state.h"
#include "players/slots/pilot_slots/update_state.h"
#include "players/slots/pilot_slots/update.h"
#include "players/slots/pilot_slots/construct_state.h"
#include "players/slots/pilot_slots/seat_state.h"
#include "players/slots/pilot_slots/construct.h"
#include "players/slots/pilot_slots/hud_state.h"
#include "players/slots/pilot_slots/hud_events.h"
#include "players/slots/pilot_slots/controller_end.h"
#include "players/slots/pilot_slots/hooks_state.h"
#include "players/slots/pilot_slots/cockpit_active.h"
#include "players/slots/pilot_slots/lifecycle_state.h"
/* After teardown, put back the seated player's own fields without reading the old parent.
 * Release our reference. Another holder can keep the player alive. */
static int pslot_drop_player(pslot_slot *s) {
    unsigned char *p = s->player;
    if (!p) {
        return 0;
    }
    if (s->seated) {
        *(unsigned char *volatile *)(p + 0x70) = NULL;
        memcpy(p + 0x308, s->saved_vector, sizeof(s->saved_vector));
        s->seated = 0;
        s->released = 1;
    }
    s->player = NULL;
    s->controller = NULL;
    s->ship = NULL;
    s->room = NULL;
    s->walk_room = NULL;
    s->aboard = NULL;
    pslot_store_zero_pointers(s->store, s->length);
    pslot_store_zero_pointers(s->first, s->first_length);
    if (InterlockedDecrement((volatile LONG *)(p + 0x40)) != 0) {
        return 0;
    }
    if (InterlockedCompareExchange((volatile LONG *)(p + 0x44), 3, 2) != 2) {
        return 0;
    }
    void **vtable = *(void ***)(p + 0x38);
    ((void (*)(void *))vtable[0])(p + 0x38);
    return 1;
}
static int pslot_drop_players(void) {
    int n = 0;
    for (unsigned k = 2; k <= PILOT_SLOTS; k++) {
        n += pslot_drop_player(&pslots[k]);
    }
    return n;
}
#include "players/slots/pilot_slots/status.h"
#else
#include "players/slots/pilot_slots/rust.h"
#endif
