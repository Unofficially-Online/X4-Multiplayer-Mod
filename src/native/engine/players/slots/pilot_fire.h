/* Pilot fire: the guns of every player's ship fire from that player's record, the same step on every PC.
 * Each gun of a slot ship's active group gets X4's Mindless shoot controller, whose trigger byte is written
 * from the record every step; X4's Weapon::Move then fires it as any AI gun. Missile launchers get the
 * controller X4's AI installs for a target.
 * Turn on: native_gate_pilot_fire = 'record' (default; 'script' fires on a schedule for runs without people).
 * Limits: a controller change on this PC alone stops the session (stop 112).
 * History: docs/native/history/pilot_fire.md */

#ifndef X4MP_RUST_PILOT_FIRE /* the C module; Rust: src/native/rust/engine */
/* How it works.
 * At the window's start the guns of each slot's active primary group are leased: each gets X4's Mindless
 * controller, the one the AI's <shoot> installs (no target, gimbals at rest). Every step, before the
 * component walk, the trigger is written from the record. A controller the simulation changed on every PC
 * is taken back; one that may differ on this PC alone (the local player's ship, a player controller class)
 * fails closed. The window's end and every stop clear the triggers that are still ours. A slot whose player
 * left the controls lets the guns go: they are the captain's, until the player sits down there again. */

/* Entry points (Lua methods in determinism/physics/hit_native/hit_native_lua.h; other callers named).
 *   pfire_arm(mode)                   gate.pilot_fire: UI thread, before the first tick; pilot_attack.h too
 *   pfire_script_mask, _stock_mask    gate.pilot_fire, gate.pilot_fire_stock (test): set at arming
 *   pfire_both_on                     gate.pilot_fire: set at arming
 *   pfire_before_release()            core/gate.c path_release: every admitted tick, MoveWorker, after the
 *                                     pilot frame table, before slot 3; 0 stops the session (112)
 *   pfire_frame_text(out, size)       gate.pilot_fire_frame, pilot_aim.h: slot 6 of every tick, the receipt
 *   pfire_guns_text(out, size)        gate.pilot_fire_guns: the leased guns, for diagnostics
 *   pfire_status(out, size)           gate.pilot_fire_status: the PILOT_FIRE_STATUS row
 *   pfire_check()                     core/gate.c: every gate tick; a failed receipt stops the session (112)
 *   pfire_restore()                   core/gate.c: at the stop, the triggers still ours cleared
 *   pfire_end(slot ...)               pilot_death.h: a dead slot's triggers cleared
 *   pfire_find, pfire_is, pfire_under pilot_aim.h, pilot_bomb.h, pilot_attack.h, pilot_join_modules.h
 *   pfire_pins(), pfire_slot_target   pilot_aim.h: the pins hold; the slot's soft target */

/* Switches (session defaults: tools/dev/native_gate_defaults.lua).
 *   native_gate_pilot_fire         'record' (default): the record's trigger | 'script': 30 of 120 ticks;
 *                                  needs native_gate_pilot_inputs, native_gate_actor_rng_all,
 *                                  native_gate_world_identities and native_gate_bullet_cadence = 'every'
 *   native_gate_pilot_fire_both    both triggers as in X4: guns in the active secondary group fire by the
 *                                  secondary trigger, launchers in either group by theirs, a missile that is
 *                                  not guided without a target (pfire_both)
 *   native_gate_pilot_fire_slots   test, 'script' only: the slots that fire
 *   native_gate_pilot_fire_stock   test: the slots whose guns keep X4's own controllers
 *   native_gate_ui_replay          its weapon family: the lease follows the active group; its missile
 *                                  family: the missiles
 * Stop reason PFIRE_STOP_REASON 112; stage= names the step that failed. */

/* Parts, in include order (each needs only the ones above it):
 *   pilot_fire/types.h     X4's code and data, the pins, the gun and slot records, the neighbours' functions
 *   pilot_fire/c_shared.h  the frame's game time, who left the controls (C in both builds)
 *   pilot_fire/guns.h      X4 lookups, which guns, the lease, who changed a leased gun
 *   pilot_fire/missiles.h  the missile launchers: at the slot's soft target, unguided ones straight ahead
 *   pilot_fire/step.h      the trigger a slot wants, and the step at path_release
 *   pilot_fire/receipt.h   the PFIRE_1 receipt and the guns' text
 *   pilot_fire/install.h   pins, the stop, the tick check, arming
 *   pilot_fire/c_kept_pins.h    the pins (kept C: the tables the tests read)
 *   pilot_fire/status.h    the status row */

#include "players/slots/pilot_fire/types.h"

static const struct {
    unsigned vtable;
    const char *name;
} pfire_classes[] = {{PFIRE_MINDLESS_VTABLE, "mindless"},
                     {PFIRE_PLAYER_VTABLE, "player"},
                     {PFIRE_PLAYER_BOMB_VTABLE, "player_bomb"},
                     {0x2b7fcc0u, "basic"},
                     {0x2b7d088u, "large_target"},
                     {0x2b7cdf8u, "multiple"}};

/* ---- State ---- */

#include "players/slots/pilot_fire/c_shared.h"
static uint64_t pfire_reload_skips;
static uint64_t pfire_filled, pfire_filled_tick; /* clips the receipt filled, the last one's step (UI thread) */
/* The lease per slot: written by the MoveWorker at path_release; read by the receipt and the stop. */
static pfire_missile_slot pfire_missiles[PILOT_SLOTS];
static uint64_t pfire_missile_starts, pfire_missile_stops, pfire_missile_empty, pfire_missile_no_target;
static pfire_shoot_at_fn pfire_shoot_at_override; /* tests */
static pfire_slot pfire_slots[PILOT_SLOTS];
static int pfire_mode, pfire_armed, pfire_pins_checked, pfire_released;
static int pfire_both_on; /* gate.pilot_fire's third argument: both triggers (pfire_both) */
static pfire_second_counts pfire_second[PILOT_SLOTS]; /* the step's, MoveWorker; read by the status */
static unsigned pfire_script_mask; /* PFIRE_SCRIPT: bit s-1 = slot s fires; 0 = every slot */
/* Test only (native_gate_pilot_fire_stock): bit s-1 = slot s is never leased, and its guns keep X4's own
 * controllers: a stock reference for a run with one client. Not for sessions: that trigger is no record's. */
static unsigned pfire_stock_mask;
/* The step's counters (MoveWorker); cleared= at the stop, the receipt's fields on the UI thread (slot 6). */
static uint64_t pfire_frames, pfire_tick, pfire_triggered, pfire_lease_waits, pfire_installs,
        pfire_replaced_at_lease, pfire_cleared, pfire_receipt_tick, pfire_receipt, pfire_replaced_by_sim,
        pfire_retaken, pfire_retake_waits, pfire_trigger_restored, pfire_guns_lost, pfire_let_go,
        pfire_relets, pfire_follow_taken, pfire_follow_left;
static pfire_yields pfire_yielded;
/* The last replacement seen: tick, slot (1-based), gun index, class, local. */
static uint64_t pfire_last_tick;
static unsigned pfire_last_slot, pfire_last_gun;
static int pfire_last_local;
static const char *pfire_last_class = "none";
static unsigned pfire_frame_firing;
static volatile LONG64 pfire_failures;
static const char *pfire_stage = "off";
static pilot_find_fn pfire_find_override; /* tests */

/* ---- Parts ---- */

#include "players/slots/pilot_fire/guns.h"
#include "players/slots/pilot_fire/missiles.h"
#include "players/slots/pilot_fire/step.h"
#include "players/slots/pilot_fire/receipt.h"
#include "players/slots/pilot_fire/install.h"
#include "players/slots/pilot_fire/status.h"
#ifdef X4MP_RUST_SHELL_CHECK
#include "players/slots/pilot_fire/rust_check.h"
#endif
#else
#include "players/slots/pilot_fire/rust.h"
#endif
