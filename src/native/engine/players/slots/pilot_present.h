/* Pilot present: client k shows slot k's ship as "the player": camera, HUD, UI and sound, on its screen.
 * X4's presentation asks about its one player, slot 1's. Around each presentation entry X4's player takes
 * slot k's identity for one scope, and every byte is back before simulation code runs. Client 1 is X4's own.
 * Turn on: native_gate_pilot_present = true (session default; 'camera' leaves the HUD's anchor alone).
 * The sound parts and the walking HUD have switches of their own, all session defaults (see Switches).
 * Limits: a fault inside a scope ends presenting and stops the session (162).
 * History: docs/native/history/pilot_present.md */

#ifndef X4MP_RUST_PILOT_PRESENT /* the C module; Rust: src/native/rust/engine */
/* How it works.
 * X4's own player keeps its object and takes slot k's identity for one scope: its parent is slot k's
 * cockpit room; its controlled ship, control position, view-cache parent and SIM fields are slot k's
 * player's; the image's SIM and DEVICE regions hold a copy of slot k's store. Only presentation runs
 * inside: the UI move, the render, the sound update, the camera's refill and pick. At the exit every byte
 * comes back, and a SIM write made in the scope is discarded and counted. */

/* Entry points (Lua methods in players/slots/pilot_present/pilot_present_lua.h; other callers named).
 *   pres_arm(hud)                       gate.pilot_present: UI thread, after gate.pilot_stock, before tick 1
 *   pres_pass(tick)                     pilot_native.h's pass: every tick, frame thread, before the slots'
 *   pres_restore()                      pilot_native.h's restore: at the session's stop, from any thread
 *   pres_ui_move(self)                  X4: the UI controller's VBI entry (slot 6), ours on client k
 *   pres_render_call(original, self)    render_rng.h: the render split's wrapper of VBI slot 10
 *   pres_sound_move(self)               X4: the sound update's VBI entry (slot 9), ours on client k
 *   pres_sound_listen(), _unlisten()    perf/pipe_sound: the listener's room around an update kept for slot 10
 *   pres_refill_call, pres_pick_call    X4: the camera's view-bank refill and pick in UniverseFrameUpdate
 *   pres_source_rule, pres_stop_own,    X4: the stubs at the sound start, the voice stop and the first play,
 *   pres_play_rule                        on any thread that starts or stops a sound
 *   pres_enter, pres_leave              presentation modules: a scope around their own call into X4
 *   pres_local_enter, pres_local_leave  pilot_stock.h, md_fullscreen.h: the same, counted as local=
 *   pres_pause, pres_resume             gate.pilot_present_pause / resume, pilot_aim.h: the probe's frame
 *   pres_plan_canon()                   pilot_foot.h, undock_screen.h: client 1's game plan, every live pass
 *   pres_plan_follow(slot)              undock_screen.h and the own pass: client k's game plan
 *   pres_anchor_home()                  pilot_death.h: the slot's ship died
 *   pres_rng_hold, pres_rng_back        presentation modules: around a call of this client's own into X4
 *   pres_site_install, _uninstall       about ten modules: a call in X4 re-pointed through the near page
 *   psnd_stub, psnd_site_install        pilot_death.h, md_fullscreen.h: a jump from inside X4 to a stub
 *   psctx_check(), psctx_armed_any()    core/gate.c: every gate tick (stop 223)
 *   pres_sound_intact, _source_intact   pilot_death.h's tick check (stop 221)
 *   pres_status(out, size)              pilot_stock.h's status: the present part of its row
 *   pres_diff_take()                    gate.pilot_present_diff: the PILOT_PRESENT_DIFF text, once */

/* Switches (session defaults: tools/dev/native_gate_defaults.lua; each set by its Lua method before
 * gate.pilot_present).
 *   native_gate_pilot_present             true (default) | 'camera': the HUD's anchor left alone
 *   native_gate_pilot_present_walk_hud    true (default): no cockpit HUD and no radar while the slot walks
 *   native_gate_pilot_present_sound       true (default): X4's sound update in the scope
 *   native_gate_sound_source              true (default): this slot's own sounds at X4's player
 *   native_gate_sound_play_scope          true (default): a voice started outside the scope plays first in it
 *   native_gate_ship_sound_context        true (default): the own ship's sound set
 *   native_gate_player_settings_per_slot  true (default): the scope holds the slot's settings too
 * Stop reasons: PRES_STOP_REASON 162 (a fault in a scope, a site lost), PSND_STOP_REASON 221 (a sound entry
 * lost), PSCTX_STOP_REASON 223 (the play site lost, the own ship's sound set faulted). */

/* Parts, in include order (each needs only the ones above it; the pilot_present/ parts through
 * players/slots/pilot_present_kept.h):
 *   players/camera/pilot_eye.h          slot k's eye at its own seat (own module)
 *   players/camera/pilot_walk_camera.h  a walking slot's camera (own module)
 *   players/camera/pilot_hud_zone.h     the HUD's objects around this client's slot (own module)
 *   players/slots/pilot_transit.h       a gate's cockpit effect for this client's slot (own module)
 *   pilot_present/foot.h                a walking slot's interactables, floor and inventory in the scope
 *   pilot_present/x4_needs.h            the pinned X4 code, and X4's functions taken from the image
 *   pilot_present/game_plan.h           the UI's game plan: cockpit or first person
 *   pilot_present/scope.h               the presentation scope: enter and leave
 *   pilot_present/faults.h              a fault inside a scope: what it was, everything back
 *   pilot_present/census.h              a test probe: which code reads the swapped bytes in the render call
 *   pilot_present/entries.h             X4's presentation calls that open the scope
 *   pilot_present/sound.h               X4's sound update in the scope
 *   pilot_present/stub.h                a stub entered by a jump from inside an X4 function (shared)
 *   pilot_present/sound_source.h        a sound's emitter, the voice stop, player 1's enemy warning
 *   pilot_present/sound_play.h          a sound's first play from this client's view
 *   pilot_present/ship_sound.h          the own ship's sound set, the tick check of stop 223
 *   pilot_present/anchor.h              the HUD's place
 *   pilot_present/lifecycle.h           sites, start, stop, the pass, arming, the restore
 *   pilot_present/status.h              the status rows */

#include "players/slots/pilot_present/types.h"

/* ---- State ---- */

/* The sound update: armed by gate.pilot_present_sound; X4's functions or a test's. */
static int pres_sound, pres_sound_installed;
static void (*pres_sound_original)(void *); /* X4's update (pres_use_image), or a test's */
static void (*pres_listener_fn)(void *, unsigned char); /* X4's 0x70bc10, or a test's */
static pres_fns pres_fn;
/* Arming (UI thread) and the frame thread's lifecycle. */
static int pres_armed, pres_active, pres_paused, pres_ui_installed, pres_refill_installed,
        pres_pick_installed, pres_pins_checked, pres_hud, pres_anchor_moved;
static int pres_room_attention_saved, pres_room_view_attention_saved, pres_diff_ready;
/* The other view bank, when the frame thread reads that one (pilot_eye.h peye_enter_main): the player's
 * published parent and the room's published attention there, as in the render bank. */
static unsigned char *pres_main_at, *pres_main_parent_saved;
static int pres_main_attention_saved;
static char pres_diff_text[3584];
static int pres_restored = 1;
static unsigned pres_slot;
static const char *pres_stage = "off", *pres_why = "-", *pres_refused_region = "-";
static char pres_fault_text[48], pres_fault_detail[640];
static unsigned char pres_saved[VPL_BLOCK_MAX], pres_player_saved[0x40], *pres_camera;
static unsigned char *pres_parent_saved, *pres_view_parent_saved, *pres_view_at, *pres_vector_saved[3];
static int pres_position_saved, pres_target_set;
/* Player settings per slot (player_settings.h): while armed, the scope also holds slot k's settings in X4's
 * player's fields (1 at the end of the enter, 0 at the start of the leave). */
static void (*pres_settings_hook)(int enter);
static uint64_t pres_local_target;
static volatile LONG64 pres_targets;
/* A walking slot shows no controlled ship in the scope: no cockpit HUD and no radar (walk_hud). */
static int pres_walk_hud;
static volatile LONG64 pres_walk_scopes;
/* Scopes in which slot k's cover was not slot 1's. */
static volatile LONG64 pres_covers;
static void (*pres_plan_fn[2])(void *); /* [0] sits, [1] on foot (tests replace them) */
static int pres_plan_state; /* 0 not set up, 1 usable, -1 left to X4 (pins or a fault) */
static int pres_plan_first = -1; /* the byte before this module's first change (put back at the stop) */
static volatile LONG64 pres_plan_changes, pres_plan_faults, pres_plan_unreadable, pres_plan_kicks;
static unsigned pres_plan_kicked;
static uint64_t pres_plan_kick_due;
static unsigned char pres_site_patched[5], pres_pick_patched[5];
static uint64_t pres_started_tick, pres_asked_ship, pres_asked_controlled, pres_asked_zone;
static volatile LONG64 pres_scopes, pres_ui, pres_render, pres_local, pres_refills, pres_picks, pres_clicks,
        pres_menu_clicks, pres_refused, pres_refused_player, pres_faults, pres_skipped, pres_anchor_moves, pres_rng_moved;

/* ---- The thread's simulation RNG word ---- */

/* This client's own calls must not move the thread's simulation stream. */
static uint64_t *pres_rng_hold(uint64_t *word) {
    uint64_t *rng = vps_rng_word ? vps_rng_word() : NULL;
    *word = rng ? *rng : 0;
    return rng;
}
static void pres_rng_back(uint64_t *rng, uint64_t word) {
    if (rng && *rng != word) {
        InterlockedIncrement64(&pres_rng_moved);
        *rng = word;
    }
}
#ifdef X4_RUST_BRIDGE
void x4pres_pres_before_sound(void);
static void pres_before_sound(void) {
    x4pres_pres_before_sound();
}
int x4pres_pres_sound_keep(void *manager);
static int pres_sound_keep(void *manager) {
    return x4pres_pres_sound_keep(manager);
}
#else
static void pres_before_sound(void) {}
static int pres_sound_keep(void *manager) {
    (void)manager;
    return 0;
}
#endif

/* ---- Modules that run inside the scope (own modules) ---- */
#else
#include "players/slots/pilot_present/rust.h"
#endif
#include "players/camera/pilot_eye.h"
#include "players/camera/pilot_walk_camera.h" /* a walking slot's camera without slot 1's seated chain */
#include "players/camera/pilot_hud_zone.h" /* the HUD's objects around this client's slot (its zone) */
#include "players/camera/pilot_hud_rooms.h"
#include "players/slots/pilot_transit.h" /* this client's slot through a gate: X4's cockpit effect */
/* the parts, after the own modules, which they call (those in Rust switched inside that file) */
#include "players/slots/pilot_present_kept.h"
#ifndef X4MP_RUST_PILOT_PRESENT

#endif
