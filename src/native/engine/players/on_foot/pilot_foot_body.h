/* Foot bodies: the players of slots 2..N sit in X4's world tree at their seats and walk between its rooms.
 * A slot's player is X4's own Player held by upward pointers only, so nothing that walks the tree saw it.
 * It is connected to its seat's room while everyone sits and parked off the tree while anyone walks. It gets
 * X4's per-frame Move and room changes in its own scope, and is guarded from X4's kills.
 * Turn on: native_gate_pilot_foot_bodies (on by default; needs native_gate_pilot_foot). Stop reason 185.
 * History: docs/native/history/pilot_foot_body.md */

#ifndef X4MP_RUST_PILOT_FOOT_BODY /* the C module; Rust: src/native/rust/engine */
/* How it works.
 * Every connect and disconnect is X4's own ConnectTo, in the slot's scope. For the call the player holds one
 * more hold and a zeroed stand-in camera, so X4 neither kills it as removed nor gives it a camera.
 * KillRecursive's first call is re-pointed: a dying seat ship or cockpit room first takes its body off.
 * While anyone is off its seat every body is parked off the tree. A parked player keeps the scripts' "in the
 * universe" mark and its seat's attention, and X4's Move still runs for it in its scope. The Player's room
 * handler is wrapped, so a walking slot changes rooms by its upward pointer. */

/* Entry points.
 *   pfbody_arm()                 pilot_foot_body_lua.h gate.pilot_foot_bodies: the probe, after
 *                                gate.pilot_foot and the stock slots, before the first tick, UI thread
 *   pfbody_pass(tick, phase)     players/input/pilot_native.h, every admitted tick: phase 0 before the slots'
 *                                part (stop+1: off), phase 1 after it (take-1: on; then the live checks)
 *   pfbody_guard(tick)           players/input/pilot_native.h, after slot 1's replay and before slots 2..N's
 *                                and X4's event phase: park, unpark, a respawned seat's body
 *   pfbody_restore()             players/input/pilot_native.h: at the stop, before the seats' release
 *   pfbody_release_slot(k)       players/slots/pilot_death.h, pilot_start.h, pilot_foot_slots.h: before a
 *                                seat ends
 *   pfbody_place_seat(k)         players/slots/pilot_death.h, pilot_start.h: from the tick of a seat
 *   pfbody_walk_home(k, rebase)  pilot_foot_slots.h before a sit-down; the kill guard
 *   pfbody_room_notice(k, o, r)  pilot_foot_transport.h, players/slots/pilot_start.h, pilot_teleport.h
 *   pfbody_unplace(player)       players/slots/pilot_slots.h through pslot_unplace: at a seat's end
 *   pfbody_guarded, pfbody_park_in   players/slots/pilot_teleport.h: a walking slot's room entry
 *   pfbody_move_enter, _leave, _parked, _drive
 *                                players/player_timer.h hooks around X4's Moves, frame thread
 *   pfbody_kill_entry            called by X4: KillRecursive's first call, any thread X4 kills on
 *   pfbody_room(...)             called by X4: the Player's room handler, vtable slot 24
 *   pfbody_status(out, capacity) players/input/pilot_stock.h: appended to the stock status row
 * players/slots/pilot_join.h writes pfbody_mask, pfbody_parked, pfbody_seated_since and pfbody_back. */

/* Switches and status (session defaults: tools/dev/native_gate_defaults.lua).
 *   native_gate_pilot_foot_bodies   on by default; needs native_gate_pilot_foot and the stock slots 2..N
 *   Stop reason 185 (PFOOT_STOP_REASON), why body_*: X4 killed, moved or gave a camera to a body.
 *   Status: pfbody_status, a part of the stock row: bodies, the counters, then the parts' travel, doors,
 *   agent and people. */

/* Parts, in include order (each needs only the ones above it):
 *   players/on_foot/pilot_foot_body/types.h       types and constants (no variable, no function)
 *   players/on_foot/pilot_foot_body/connect.h     connect, disconnect, a parked body's attention, seats
 *   players/on_foot/pilot_foot_body/c_kept.h      the kill guard (the C module's only)
 *   players/on_foot/pilot_foot_body/pass.h        the pass and the park
 *   players/on_foot/pilot_foot_body/moves.h       X4's per-frame Move, in the slot's scope
 *   players/on_foot/pilot_foot_body/rooms.h       a walking slot's controller step and its room
 *   players/on_foot/pilot_foot_body/told_place.h  a player on foot whom one PC moves for all (C only)
 *   players/on_foot/pilot_foot_body/arming.h      the parts' state; install, restore and arming
 *   players/on_foot/pilot_foot_body/status.h      the status part */

#include "players/on_foot/pilot_foot_body/types.h"

/* ---- The connect: X4's facts and the state (UI thread; counters interlocked) ---- */

static __attribute__((aligned(
        16))) unsigned char pfbody_no_camera[PFBODY_CAMERA_SIZE]; /* the stand-in: zero, owned by nobody */
static volatile LONG64 pfbody_held; /* X4 calls made with P_k held and its stand-in camera */
/* X4's connect and the player slot's filter object, set at arming (a test may set its own). */
static pfbody_connect_fn pfbody_connect;
static const void *pfbody_filter;
static int pfbody_armed, pfbody_failed, pfbody_pins_checked;
static unsigned pfbody_mask; /* bit k-1: P_k is a child of its seat's room now */
static const char *pfbody_stage = "off", *pfbody_why = "-";
static volatile LONG64 pfbody_connects, pfbody_disconnects, pfbody_checks, pfbody_parks, pfbody_unparks;
static int pfbody_parked; /* every body off the tree while anyone is off its seat */
static uint64_t pfbody_seated_since; /* the tick since when everyone sits, while parked */
static uint64_t
        pfbody_back[PILOT_SLOTS +
                    1]; /* since when slot k's seat is a body seat again without its body (a respawn) */
static volatile LONG64 pfbody_returns, pfbody_roomless;
static int pfslot_any_walking(void);
static int pfslot_getup_due(uint64_t tick); /* players/on_foot/pilot_foot_slots.h */
/* The kill guard's state. */
static const unsigned char pfbody_kill_bytes[8] = {0xff, 0x90, 0x08, 0x14,
                                                   0x00, 0x00, 0x84, 0xc0}; /* the call, then test al,al */
static unsigned char pfbody_kill_patched[5];
static int pfbody_kill_installed;
/* Player::ChangeParent (vtable +0x1380, 0x702f40) camera guard: holds pfbody_no_camera in
 * P_k+0x4e8 around X4's parent change for synthetic slots 2..N so X4 skips 0x71a560 outside pfbody_guarded(). */
static pfbody_parent_change_fn pfbody_parent_native;
static pfbody_set_camera_fn pfbody_set_camera;
static int pfbody_parent_installed;
static volatile LONG64 pfbody_camera_guarded, pfbody_camera_reverted, pfbody_camera_caller,
        pfbody_camera_install_fails;

/* ---- The "in the universe" mark ---- */

/* MD's distance of a component asks X4's "in the universe" byte. X4 sets it at a connect and clears it for no
 * parent, so a parked player gets it again from X4's own setter; a seat's end takes it off. */
static pfbody_mark_fn pfbody_mark; /* the image's at the arming, a test's */
static volatile LONG64 pfbody_marks, pfbody_unmarks;
/* At a seat's end: the mark off. */
static void pfbody_unplace(unsigned char *player) {
    unsigned char in = 0;
    if (!pfbody_mark || !player || !read_local(player + PFBODY_PLACED, &in, 1) || !in) {
        return;
    }
    pfbody_mark(player, 0);
    InterlockedIncrement64(&pfbody_unmarks);
}
/* From the tick of a seat: the mark from the ship. A seat without a cockpit room never gets a body, and a
 * body comes only PFBODY_SETTLE ticks later; a script asking in between must find the player. */
static void pfbody_place_seat(unsigned k) {
    pslot_slot *s = k >= 2 && k <= PILOT_SLOTS ? &pslots[k] : NULL;
    const unsigned char *anchor = s ? (s->ship ? s->ship : pslot_at(s)) : NULL;
    unsigned char in = 0, has = 0;
    if (!s || !pfbody_mark || !s->seated || !s->player || !anchor ||
        !read_local(anchor + PFBODY_PLACED, &in, 1) || !in) {
        return;
    }
    if (read_local(s->player + PFBODY_PLACED, &has, 1) && has) {
        return;
    }
    pfbody_mark(s->player, 1);
    InterlockedIncrement64(&pfbody_marks);
}
static volatile LONG64 pfbody_kill_off, pfbody_kill_spared, pfbody_kill_late;

/* ---- Pins ---- */

static const struct {
    unsigned rva, size;
    const char *sha;
} pfbody_pin_table[] = {
        {0x3d8420u, 0x89,
         "46a8f865b44c4e326737a70cfdf828bd65324779303b13ecaf81990f6290f7af"}, /* ConnectTo by filter; no target: off */
        {PFBODY_KILL_RVA, 0x241,
         "ff09d24ee15551fb542937e99b6a8fe9fc502daa0fd98dfa0ed186279435b0fc"}, /* KillRecursive (the kill guard) */
        {0x3d8240u, 0x144,
         "f087638cc9205c49f677a4ecc81c01a6cd2921be07abe28a06933ebea8752e65"}, /* off the parent (0x15: no kill of its own) */
        {0x3d7010u, 0x9d2,
         "bab31fa2e3f80a0c1d887471c08552b31f8d2c71fdd54c9166a987fe04d520b2"}, /* parent change: unheld and parentless -> 'removed' */
        {0x702f40u, 0xaf2,
         "640162bec27d8b862203290b22a1738885db92be92bf6366752a3535f8a47045"}, /* Player::vfunc 0x1380: no camera -> 71a560 */
        {0x71a560u, 0x668,
         "d3c3b97836592d28fd8172139f60804933003eabc690025ca0b3447845674e41"}, /* the Player's camera, made X4's */
        {PFBODY_MARK, 0x1ae,
         "5754e5297dee0c7dfece3833ca2a26e2e592e2703831c0e3f3c2369c33961671"}}; /* 'in the universe', down the children */

#include "players/on_foot/pilot_foot_body/connect.h"
#include "players/on_foot/pilot_foot_body/c_kept.h"
#include "players/on_foot/pilot_foot_body/pass.h"
#include "players/on_foot/pilot_foot_body/moves.h"
#include "players/on_foot/pilot_foot_body/c_shared.h" /* the parts' state, declared for the status row */
#include "players/on_foot/pilot_foot_body/rooms.h"
#include "players/on_foot/pilot_foot_body/told_place.h" /* C only */
#include "players/on_foot/pilot_foot_body/arming.h"
#include "players/on_foot/pilot_foot_body/status.h"
#else
#include "players/on_foot/pilot_foot_body/rust.h"
#endif
