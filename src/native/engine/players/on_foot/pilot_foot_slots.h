/* Foot slots: players 2..N get up, walk and sit down as player 1 does, the same on every PC.
 * X4 runs a stand-up and a walk only for its own player. Here each step runs in the slot's own scope.
 * It also covers docked seats, posts, posts aboard another player's ship and the pilot chair.
 * Turn on: native_gate_pilot_foot_slots (on by default; needs native_gate_pilot_foot).
 * Parts, on by default: native_gate_pilot_chair, native_gate_pfslot_seed and _settle.
 * History: docs/native/history/pilot_foot_slots.md */

#ifndef X4MP_RUST_PILOT_FOOT_SLOTS /* the C module; Rust: src/native/rust/engine */
/* How it works.
 * Every step runs on every PC at the same tick, in slot k's scope, where X4's player singleton is slot k's
 * player with its walking bank swapped in. A stand-up releases the seat's controller, makes the player's
 * first-person controller, and places it as X4's own stand-up does. X4's per-frame walking update is called
 * for the singleton and then for every walking slot in its scope. A sit-down takes the ship's controls again,
 * or seats the slot at a docked ship, a post, or another ship of its own. Each tick's receipt holds every
 * walker's bank and pose. */

/* Entry points (callers in players/input/ and players/slots/ unless named).
 *   pfslot_arm(), pchair_arm(), pfslot_seed_arm(), pfslot_settle_arm(), pfslot_owner_arm()
 *                            pilot_foot_slots_lua.h: the probe at arming, UI thread, before the first tick
 *   pfslot_pass(tick)        pilot_native.h, stock mode: hook, reseats, undocked takes, walker checks
 *   pfslot_frame()           pilot_native.h, after this tick's replay: the receipt
 *   pfslot_frame_text(...)   pilot_stock.h: the receipt's text
 *   pfslot_get_up(k, now, value)   pilot_stock.h: slot k's replayed GET_UP, in scope k
 *   pfslot_owner_take(k), pfslot_rise(k, now)       pilot_stock.h, before slot k's record: its ship changed hands
 *   pfslot_sit_down(k)       pilot_helm.h, pilot_slots.h, presentation/ui/menus/ui_compslot.h
 *   pfslot_stand(k, ...)     pilot_start.h, pilot_teleport.h: a stand-up without X4's placement
 *   pfslot_lose(k)           pilot_death.h: a walker's ship is gone
 *   pfslot_bank_exchange(k), pfslot_chair_seat(k)   pilot_slots.h: scope entry and exit; a seat
 *   pfslot_status(out, size), pfslot_restore()      pilot_stock.h's status row; pilot_native.h at the stop
 *   pfslot_update(fpc)       called by X4: the re-pointed call of the walking update, frame thread
 *   Questions: pfslot_walking_fpc, pfslot_seat_lookup, pfslot_fpc_of, pfslot_seat_docked, pfslot_ship_docked,
 *   pfslot_sit_term, pfslot_may_post, pfslot_claim_ok, pfslot_any_walking, pfslot_getup_due,
 *   pfslot_canon_seated, pfslot_own_walking. */

/* Switches and status (session defaults: tools/dev/native_gate_defaults.lua).
 *   native_gate_pilot_foot_slots   on by default; needs native_gate_pilot_foot and the stock slots
 *   native_gate_pilot_chair        on by default: the chair's animation at a sit-down and a stand-up
 *   native_gate_pfslot_seed        on by default: a stand-up starts from the slot's own seat
 *   native_gate_pfslot_settle      on by default, a stopgap: a seated controller's pose reset to rest
 *   native_gate_pfslot_owner       on by default: the player of a ship that changes hands stands up, as player 1
 *   Stop reasons: PFOOT_STOP_REASON (players/on_foot/pilot_foot.h); PCHAIR_STOP_REASON for the chair.
 *   Status: pfslot_status, a fragment of the stock status row (with pchair_status); tools parse its keys. */

/* Parts, in include order (each needs only the ones above it):
 *   players/on_foot/pilot_foot_slots/types.h         types and constants (no variable, no function)
 *   players/on_foot/pilot_foot_slots/bank.h          failing and slot k's walking bank
 *   players/on_foot/pilot_foot_slots/lookup.h        looking up a seat
 *   players/on_foot/pilot_foot_slots/chair.h         the pilot chair of slots 2..N
 *   players/on_foot/pilot_foot_slots/docked.h        a docked ship's seat
 *   players/on_foot/pilot_foot_slots/take.h          the seat's take
 *   players/on_foot/pilot_foot_slots/posts.h         secondary posts
 *   players/on_foot/pilot_foot_slots/sit.h           sitting down
 *   players/on_foot/pilot_foot_slots/stand.h         standing up, its seed and settle poses, a lost ship
 *   players/on_foot/pilot_foot_slots/owner.h         a ship that changes hands under its seated player (C only)
 *   players/on_foot/pilot_foot_slots/update.h        the walking update and questions other modules ask
 *   players/on_foot/pilot_foot_slots/pass.h          the pass and the receipt
 *   players/on_foot/pilot_foot_slots/arming.h        pins and arming
 *   players/on_foot/pilot_foot_slots/chair_arming.h  the pilot chair's pins and arming
 *   players/on_foot/pilot_foot_slots/status.h        the status part */

#include "players/on_foot/pilot_foot_slots/types.h"

/* ---- State ---- */

static pfslot_fns pfslot_fn; /* set at arming (UI thread); tests set their own */
/* Per slot: the frame thread, in or around slot k's scope. */
static pfslot_slot pfslots[PILOT_SLOTS + 1];
/* Arming, the hook and the stage: UI thread at arming, frame thread in the pass. */
#include "players/on_foot/pilot_foot_slots/c_shared.h" /* pfslot_armed, pfslot_why (read before it) */
static int pfslot_failed, pfslot_pins_checked, pfslot_hook_installed;
static unsigned char pfslot_site_patched[5];
static uint64_t pfslot_update_tick;
static const char *pfslot_stage = "off";
/* Counters of the status (interlocked). */
static volatile LONG64 pfslot_hook_calls, pfslot_late, pfslot_getups_claimed;
static struct {
    volatile LONG64 dying, early, giveback_drops;
} pfslot_update_counts;
#define pfslot_dying_skips pfslot_update_counts.dying
#define pfslot_early pfslot_update_counts.early
#define pfslot_giveback_drops pfslot_update_counts.giveback_drops
static void vsc_fpc_rescene(
        unsigned char
                *fpc); /* determinism/attention/view_scenes.h: an FPC's character into its zone's scene */
static int rc_read_original(unsigned rva, unsigned char *copy,
                            unsigned size); /* determinism/attention/region_camera.h: its patches as X4's */

#include "players/on_foot/pilot_foot_slots/pins.h" /* the pin table (C only; Rust: pins_verify.rs) */

#include "players/on_foot/pilot_foot_slots/bank.h"
#include "players/on_foot/pilot_foot_slots/lookup.h"
#include "players/on_foot/pilot_foot_slots/chair.h"
#include "players/on_foot/pilot_foot_slots/docked.h"
#include "players/on_foot/pilot_foot_slots/take.h"
#include "players/on_foot/pilot_foot_slots/posts.h"
#include "players/on_foot/pilot_foot_slots/sit.h"
#include "players/on_foot/pilot_foot_slots/stand.h"
#include "players/on_foot/pilot_foot_slots/owner.h" /* C only */
#include "players/on_foot/pilot_foot_slots/update.h"
#include "players/on_foot/pilot_foot_slots/pass.h"
#include "players/on_foot/pilot_foot_slots/arming.h"
#include "players/on_foot/pilot_foot_slots/chair_arming.h"
#include "players/on_foot/pilot_foot_slots/status.h"
#else
#include "players/on_foot/pilot_foot_slots/rust.h"
#endif
