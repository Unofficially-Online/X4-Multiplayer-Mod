/* Foot: slot 1 gets up and walks with X4's own first-person path, the same on every PC.
 * Its walking input, context edge and Get Up are replayed inputs, run through X4's own handlers on every PC.
 * Each client's input contexts, key contexts and UI follow its own slot, whoever else stands up. Mouse look
 * no longer depends on the device state of one PC.
 * Turn on: native_gate_pilot_foot (on by default; needs stock piloting and the UI guard). Stop reason 185.
 * History: docs/native/history/pilot_foot.md */

#ifndef X4MP_RUST_PILOT_FOOT /* the C module; Rust: src/native/rust/engine */
#include "players/on_foot/pilot_foot/forward.h" /* what it declares of other modules (rust.h too) */
/* How it works.
 * Slot 1's walking ids, FP_RUN, GET_UP and mouse look are replay ids of the stock record: recorded on slot
 * 1's client and run through X4's own handlers on every PC at the apply tick. X4's FIRST_PERSON context
 * callback is swapped for ours: a client's own edge runs the input side only and is recorded, the replay
 * runs X4's callback. The pass follows slot 1 through seated, leaving, walking, docked and at a post.
 * K1: every live pass puts this client's contexts, its get-up and undock keys and the UI's walk flag back to
 * what its own slot wants. K3: the look step's device tests are jumped over. */

/* Entry points (callers in players/input/pilot_stock.h unless named).
 *   pfoot_arm()               players/on_foot/pilot_foot/pilot_foot_lua.h gate.pilot_foot: the probe, after
 *                             gate.pilot_stock, before the first tick, UI thread
 *   pfoot_pass()              players/input/pilot_native.h: every live pass in stock mode
 *   pfoot_check(tick, ...)    players/input/pilot_native.h, players/slots/pilot_slots.h: the pass's
 *                             controller check
 *   pfoot_post_start, pfoot_docked_start, pfoot_walking_start
 *                             players/input/pilot_native.h at take+1; players/slots/pilot_join.h and
 *                             pilot_join_modules.h for a joiner
 *   pfoot_uninstall()         players/input/pilot_native.h: at the stop
 *   pfoot_id, pfoot_handler_ok, pfoot_replay_skips, pfoot_replay_clock, pfoot_replay_state,
 *   pfoot_split_now, pfoot_look_record, pfoot_space_foreign, pfoot_refresh_answer,
 *   pfoot_context_replay, pfoot_note_replay, pfoot_frame, pfoot_frame_text, pfoot_status
 *                             the stock record's capture, replay, receipt and status row
 *   pfoot_walking()           the stock record and players/slots/pilot_slots.h: slot 1 off its seat
 *   pfoot_void_leave(tick)    players/slots/pilot_death.h; pfoot_flight_grace(tick): pilot_native.h
 *   pfoot_ship_undocks(ship)  players/on_foot/pilot_foot_slots.h
 *   pfoot_claim()             presentation/ui/replay/pilot_foot_guard.h: the docked menu's GetUp entry
 *   pfoot_context(...)        called by X4: each entry of the input object's context vector, frame thread */

/* Switches and status (session defaults: tools/dev/native_gate_defaults.lua).
 *   native_gate_pilot_foot   on by default; needs native_gate_pilot_stock, native_gate_ui_replay and
 *                            native_gate_ui_guard (the docked menu's GetUp is claimed there)
 *   native_gate_pilot_foot_slots, native_gate_ui_compslot   change what slots 2..N and the pick may do
 *   Stop reason 185 (PFOOT_STOP_REASON), why foot_*.
 *   Status: pfoot_status, a part of the stock row; the receipt part |W<state>.<on>:<bank hash>. */

/* Parts, in include order (each needs only the ones above it):
 *   players/on_foot/pilot_foot/types.h         the module's types and constants (no variable, no function)
 *   players/on_foot/pilot_foot/ids.h           replay ids and failing
 *   players/on_foot/pilot_foot/clock.h         the run's double-tap clock
 *   players/on_foot/pilot_foot/states.h        slot 1's states: walking, docked, at a post
 *   players/on_foot/pilot_foot/receipt.h       the bank and the receipt
 *   players/on_foot/pilot_foot/context.h       the FIRST_PERSON context edge
 *   players/on_foot/pilot_foot/own_contexts.h  K1: this client's input contexts follow its own slot
 *   players/on_foot/pilot_foot/ui_keys.h       K1: the walk flag, get-up and undock keys, message manager
 *   players/on_foot/pilot_foot/live_pass.h     K1: every live pass
 *   players/on_foot/pilot_foot/swap.h          the swap of the context vector entries
 *   players/on_foot/pilot_foot/mouse_look.h    K3: mouse look without this process's device state
 *   players/on_foot/pilot_foot/state_check.h   the pass's state check
 *   players/on_foot/pilot_foot/arming.h        pins and arming
 *   players/on_foot/pilot_foot/rows.h          diagnostic rows
 *   players/on_foot/pilot_foot/status.h        the status part */

#include "players/on_foot/pilot_foot/types.h"

/* ---- Needs from other modules, and the state (UI and frame thread; counters interlocked) ---- */

static int pfoot_armed, pfoot_failed, pfoot_installed, pfoot_restored = 1, pfoot_pins_checked;
static int pfoot_on; /* replayed: slot 1's FIRST_PERSON context (the last edge applied) */
static int pfoot_local_fp = -1; /* this client's own FIRST_PERSON context (input side), -1 unknown */
static int pfoot_load_enabled; /* Player::Load left controls-enabled (0x2f4b7e0) set at arming */
static unsigned pfoot_state; /* PFOOT_SEATED .. PFOOT_POST */
/* The tick of the replayed GET_UP, and of the last change of state. */
static uint64_t pfoot_leave_tick, pfoot_transition_tick;
static const char *pfoot_stage = "off", *pfoot_why = "-";
static pfoot_context_fn pfoot_context_original; /* the image's d7d6c0, or a test's */
static const void *pfoot_handler_ptrs[3]; /* d7d3b0, d7d5c0, d7d690 (image, or a test's) */
static volatile LONG64 pfoot_edges_local, pfoot_edges_recorded, pfoot_edges_replayed, pfoot_split_local,
        pfoot_split_recorded, pfoot_split_replayed, pfoot_getups_claimed, pfoot_getups_replayed,
        pfoot_walk_passes, pfoot_adopted, pfoot_kept_seated, pfoot_refused_pick, pfoot_aim_off_seat;
/* The tick's receipt part. */
static uint64_t pfoot_frame_hash;
static unsigned char pfoot_frame_flag;

#include "players/on_foot/pilot_foot/ids.h"
#include "players/on_foot/pilot_foot/clock.h"
#include "players/on_foot/pilot_foot/states.h"
#include "players/on_foot/pilot_foot/receipt.h"
#include "players/on_foot/pilot_foot/context.h"
#include "players/on_foot/pilot_foot/own_contexts.h"
#include "players/on_foot/pilot_foot/ui_keys.h"
#include "players/on_foot/pilot_foot/live_pass.h"
#include "players/on_foot/pilot_foot/swap.h"
#include "players/on_foot/pilot_foot/mouse_look.h"
#include "players/on_foot/pilot_foot/state_check.h"
#include "players/on_foot/pilot_foot/arming.h"
#include "players/on_foot/pilot_foot/rows.h"
#include "players/on_foot/pilot_foot/status.h"
#else
#include "players/on_foot/pilot_foot/rust.h"
#endif
