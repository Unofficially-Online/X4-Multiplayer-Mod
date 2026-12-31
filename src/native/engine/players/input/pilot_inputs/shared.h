/* Pilot inputs, part: shared state, other modules' flags and the UI replay families. */

/* ---- State ---- */

/* The slots: written by the frame thread at the resolve; the pathing workers read them after the release. */
#ifndef X4MP_RUST_PILOT_INPUTS /* Rust: state.rs */
static pilot_slot pilot_slots[PILOT_SLOTS];
/* Staged records from the wire, and this client's own proposals: the UI thread writes both. */
static pilot_staged pilot_ring[PILOT_RING];
static pilot_local pilot_locals[PILOT_LOCAL_RING];
/* The config, set at arming. */
static unsigned pilot_slot_count, pilot_source, pilot_delay, pilot_suppress;
/* The delay that follows the step rate (players/input/pilot_early.h "follows"): pilot_delay is then that of
 * the record this step applies. A record captured now may have another (pilot_delay_for); a step may have
 * none (pilot_held). */
static unsigned (*pilot_delay_of)(uint64_t capture); /* NULL: pilot_delay for every record */
static int pilot_held;
static int (*pilot_quiet_of)(uint64_t capture); /* A shorter delay can leave a proposal tick empty. */
#endif
#ifndef X4MP_RUST_PILOT_INPUTS /* Rust: presence_resolve.rs */
static __attribute__((unused)) unsigned pilot_delay_for(uint64_t capture) {
    return pilot_delay_of ? pilot_delay_of(capture) : pilot_delay;
}
#endif
/* The window, the install and the parking (frame thread). */
#ifndef X4MP_RUST_PILOT_INPUTS /* Rust: state.rs */
static uint64_t pilot_start, pilot_stop, pilot_frames, pilot_frame_tick, pilot_original_word,
        pilot_patched_word;
static int pilot_armed, pilot_installed, pilot_restored, pilot_controls_owned, pilot_capture_checked,
        pilot_suppress_checked;
static uint32_t pilot_controls_base, pilot_controls_seen;
static unsigned pilot_controls_contexts, pilot_controls_flight, pilot_controls_authority = 2;
static LONG64 pilot_controls_retakes, pilot_controls_ui_passes, pilot_controls_refreshes, pilot_neutral;
static uint32_t *pilot_controls_counter_ptr;
static int pilot_controls_present;
static volatile LONG pilot_live;
/* Counters of the status row. */
static volatile LONG64 pilot_failures, pilot_open, pilot_restore_open, pilot_calls, pilot_frame_applied,
        pilot_frame_receipt, pilot_applied, pilot_receipt, pilot_missing, pilot_late, pilot_unresolved,
        pilot_no_solver, pilot_bad_limits, pilot_forced, pilot_staged_count, pilot_captures;
static const char *pilot_stage = "off";
/* Bit s-1: slot s is flown by stock piloting (players/input/pilot_stock.h). */
static unsigned pilot_stock_slots;
#endif

/* ---- What the pilot modules included later need here ---- */

#ifndef X4MP_RUST_PILOT_INPUTS /* Rust: state.rs */
static int pslot_failed; /* a slots 2..N invariant failed (players/slots/pilot_slots.h, stop reason 161) */
static int pres_failed; /* a presentation invariant failed (players/slots/pilot_present.h, stop reason 162) */
/* The pilot chair of slots 2..N (players/on_foot/pilot_foot_slots.h, stop reason 226). */
static int pchair_failed;
/* The NPC pilot at the seats of slots 2..N (players/slots/pilot_helm.h, stop reason 225). */
static int phelm_failed;
/* X4's move of a slot's player on foot, the fail-safe (players/slots/pilot_teleport.h, stop reason 222). */
static int ptele_failed;
#endif
#ifndef X4MP_RUST_PILOT_INPUTS /* determinism/creation/runtime_ids/c_shared.h declares it before, in every build */
static volatile LONG pres_opens[2]; /* its scope is open: a slot scope refuses (players/slots/pilot_slots.h) */
#ifndef pres_open
#define pres_open (pres_opens[hud_here()])
#endif
#endif
/* Ship death (players/slots/pilot_death.h, stop reason 163): armed, failed; then bit s-1 = slot s has no
 * ship, and this pass's lookup. */
#ifndef X4MP_RUST_PILOT_INPUTS /* Rust: state.rs */
static int pdeath_armed, pdeath_failed;
#endif
/* players/slots/pilot_death.h: slot 1's vehicle changes that are no death (spacesuit, then the seat). */
/* C users before players/slots/pilot_death.h: this module and players/on_foot/pilot_foot/state_check.h */
#if !defined(X4MP_RUST_PILOT_INPUTS) || !defined(X4MP_RUST_PILOT_FOOT)
static int pveh_adopt_ok(uint64_t tick, const unsigned char *ship_now);
static int pveh_thrown(const unsigned char *ship);
#endif
#ifndef X4MP_RUST_PILOT_FOOT /* C users before players/slots/pilot_death.h: pilot_foot/states.h & state_check.h */
static unsigned char *pveh_ship_around(const unsigned char *player);
static int pveh_ship_inside(const unsigned char *ship);
static int pveh_adopt_docked(unsigned char *ship);
#endif
#ifndef X4MP_RUST_PILOT_INPUTS /* only this module's C calls it before players/slots/pilot_death.h */
static void pveh_allow(uint64_t tick);
#endif
/* C users: this module and players/input/pilot_native/pass.h */
#if !defined(X4MP_RUST_PILOT_INPUTS) || !defined(X4MP_RUST_PILOT_NATIVE)
static int pveh_adopt(uint64_t tick, unsigned char *controller);
#ifndef X4MP_RUST_PILOT_DEATH
static const char *pveh_why;
#else /* the Rust state as players/slots/pilot_death/rust.h declares it, needed before it */
const char **x4pdeath_state_pveh_why(void);
#define pveh_why (*x4pdeath_state_pveh_why())
#endif
#endif
#ifndef X4MP_RUST_PILOT_INPUTS /* Rust: state.rs */
static unsigned pdeath_dead;
static pilot_find_fn pdeath_find;
static void *pdeath_map;
static const void *pdeath_player;
#endif
#define PDEATH_HULL 0x280u /* Destructible hull, double */
#define PDEATH_HULL_EPSILON 1e-07 /* 518210's test for a hull at zero */
/* UI replay (presentation/ui/replay/ui_replay.h, stop reason 164): what the piloting path needs of it. */
#ifndef X4MP_RUST_UI_REPLAY /* Rust: ui_replay's types.rs family, #[c_define_early] */
enum {
    UIREP_FAMILY_TRAVEL = 1,
    UIREP_FAMILY_TARGET = 2,
    UIREP_FAMILY_ORDERS = 4,
    UIREP_FAMILY_AUTOPILOT = 8,
    UIREP_FAMILY_DOCK = 16,
    UIREP_FAMILY_WEAPONS = 32,
    UIREP_FAMILY_MISSILES = 64,
    UIREP_FAMILY_QUEUE = 128,
    UIREP_FAMILY_EVENTS = 256,
    UIREP_FAMILY_FLIGHT = 512,
    UIREP_FAMILY_TRADE = 1024, /* presentation/ui/menus/ui_trade.h */
    UIREP_FAMILY_MISSIONS = 2048, /* players/missions/ui_missions.h */
    UIREP_FAMILY_BUILD = 4096,
    UIREP_FAMILY_ASSETS = 8192, /* presentation/ui/menus/ui_build.h */
    UIREP_FAMILY_CONVERSATION = 16384, /* players/missions/ui_missions.h */
    /* players/factions/ui_faction.h (the last bit the guard's 16-bit 'covered' holds) */
    UIREP_FAMILY_FACTION = 32768,
    /* native_gate_ui_inventory_core.lua: Lua-run, op UIINV_OP_CLICK (no 'covered' bit) */
    UIREP_FAMILY_INVENTORY = 524288,
    UIREP_FAMILIES = 1023 | 1024 | 2048 | 4096 | 8192 | 16384 | 32768 | 524288
}; /* the implemented ones (bits and ops: docs/LOCKSTEP-REGISTRY.txt) */
#else
#include "presentation/ui/replay/ui_replay/rust_early.h"
#endif
#ifndef X4MP_RUST_PILOT_INPUTS /* Rust: state.rs */
static int uirep_armed, uirep_failed;
static unsigned uirep_families;
#endif
/* Inside slot 6; inside the slot 4 dispatch of presentation ids. */
#ifndef X4MP_RUST_PILOT_INPUTS /* Rust: state.rs */
static volatile LONG uirep_ui_depths[2]; /* one per thread that may be inside: core/gate/hud_thread.h */
#define uirep_ui_depth (uirep_ui_depths[hud_here()])
#endif
#ifndef X4MP_RUST_PILOT_INPUTS /* determinism/creation/runtime_ids/c_shared.h declares it before, in every build */
static volatile LONG uirep_dispatch_depth;
#endif
#ifndef X4MP_RUST_RUNTIME_IDS /* Rust: runtime_ids/routes_resolve.rs in_ui_move */
static int rid_ui_move_here(void) {
    return InterlockedCompareExchange(&uirep_ui_depth, 0, 0) > 0 && GetCurrentThreadId() == ui_thread;
}
#endif
/* C users before presentation/ui/replay/ui_replay.h: this module and players/input/pilot_native/pass.h */
#if !defined(X4MP_RUST_PILOT_INPUTS) || !defined(X4MP_RUST_PILOT_NATIVE)
static int uirep_pass(uint64_t tick);
static int uirep_frame(uint64_t tick, const char **why);
static int uics_arrivals_go(const char **why); /* presentation/ui/menus/ui_compslot/decide.h */
static void uirep_restore(void);
#endif
#ifndef X4MP_RUST_UI_REPLAY
static const char *uirep_why;
#elif !defined(X4MP_RUST_PILOT_INPUTS) || !defined(X4MP_RUST_PILOT_NATIVE)
/* the Rust state as presentation/ui/replay/ui_replay/rust.h declares it, needed before it by the C users above */
const char **x4uirep_state_uirep_why(void);
#define uirep_why (*x4uirep_state_uirep_why())
#endif
