/* Faction present: in factions mode a player's own faction is "the player faction" in its own menus and HUD.
 * X4's UI asks for the faction named "player" and for g_PlayerFaction: player 1's on every PC.
 * Here client k's presentation scope swaps the two factions' names and places in X4's faction tree.
 * Also: shared map knowledge, own property's info, people, builds and discoveries for a player's faction.
 * Turn on: native_gate_faction_present and native_gate_faction_discover (both on by default).
 * Limits: native_gate_faction_discover is off in mixed Windows/Linux games (no Linux twin).
 * History: docs/native/history/faction_present.md */

#ifndef X4MP_RUST_FACTION_PRESENT /* the C module; Rust: src/native/rust/engine */
/* How it works.
 * Entering client k's presentation scope, the player faction's node and slot k's faction's node change
 * places and keys in X4's faction tree, and the factions their hash and id; leaving, the same exchange puts
 * every byte back. Three X4 functions get entries through the slots' near page: "known to" (a slot's own
 * faction knows what the player faction knows), "info unlocked" (a player's own property is) and the
 * character lookup (a player's faction draws the player faction's people). A ship of a player's own faction
 * makes its zone, sector and cluster known to that faction when it moves. */

/* Entry points (Lua methods in players/factions/faction_present/faction_present_lua.h; other callers named).
 *   fpres_arm()                       gate.faction_present(1): the probe, at arming; asserts
 *   fpres_discover_on = 1             gate.faction_discover(1): after faction_present armed
 *   fpres_ui_owner_install(), fpres_hostile_install(), fpres_target_install()
 *                                     gate.faction_ui_owner(1): after faction_present armed
 *   fpres_restore()                   players/input/pilot_native.h: the restore at the session's end
 *   fpres_enter(slot), fpres_leave()  players/slots/pilot_present.h: last in pres_enter, first in pres_leave
 *   fpres_tick()                      core/gate/step.h: at every step's start, a moved field of the player
 *                                     character found there is counted and put back
 *   fpres_view_mark(slot)             a frame without a scope (pilot_present.h's UI move and render,
 *                                     own_predict_hud.h's UI move): the local slot, 0 after
 *   fpres_sim_enter(c), fpres_sim_leave()
 *                                     presentation/ui/replay/ui_lazy.h: around the simulation's build update
 *   fpres_pool_faction(faction)       players/factions/company_accounts.h: is it a player's own faction
 *   fpres_discover(object)            view points' view_after_connect, after a view point's ship re-parents
 *   fpres_status(out, capacity)       gate.faction_present_status(): the FACTION_PRESENT row
 *   fpres_vision_stamp(id, ids, n)    gravidar's unit apply: a radar source's contacts (company vision, Rust)
 *   fpres_vision_all()                view points' after-connect rule: every re-parented object (Rust)
 *   fpres_source, fpres_space, fpres_credit, fpres_live
 *                                     called by X4 through company vision's own near page (Rust only)
 *   fpres_pictured                    called by X4: "has a snapshot" of a station, the entry of X4's table for
 *                                     stations (company vision, Rust only)
 *   fpres_known_to, fpres_info, fpres_cast
 *                                     called by X4: the three function entries, through the near page
 *   fpres_ui_owner                    called by X4: the UI player faction's tail jump, through the near page
 *   fpres_hostile                     called by X4: the UI hostility test's entry, through the near page
 *   fpres_target                      called by X4: the relation answer of an object, through its own page
 * fpres_open and fpres_canonical are read by gate.faction_present_open(), research_owner.h, ui_faction.h and
 * presentation/ui/menus/player_settings.h. */

/* Switches and status (session defaults: tools/dev/native_gate_defaults.lua).
 *   native_gate_faction_present     on by default; needs native_gate_pilot_stock_slots and
 *                                   native_gate_pilot_present
 *   native_gate_faction_discover    on by default; needs native_gate_faction_present; off in mixed games
 *   native_gate_faction_ui_owner    on by default; needs native_gate_faction_present (presentation only)
 *   native_gate_company_vision      on by default; needs native_gate_faction_discover; off in mixed games;
 *                                   status gate.company_vision_status(): the COMPANY_VISION row;
 *                                   X4MP_VISION_PICTURES=0: fpres_pictured counts alone (view_unnamed)
 *   native_gate_company_known       on by default; needs native_gate_company_vision: a company's ship or
 *                                   station is known to its own company from its owner update on
 *   Stop reason: none of its own; the probe asserts on a refused arming, which stops the session.
 *   Status: fpres_status, one row: swaps, refused, changed and broken count the exchange; known, info, sim,
 *   cast and discovered count the answers of each part; ui_owner says the UI player faction's jump is ours,
 *   owner counts its answers as the slot's own faction, hostile the hostility tests (relation colours) asked
 *   with the slot's own faction as the player object's owner, hostile_scoped those that opened the scope for
 *   the call; ui_target says the relation answer's entry is ours, target counts the answers (the target
 *   monitor's value) asked with the slot's own faction as the player object's owner; left counts the scopes
 *   closed, moves those that moved the player character's owner or cover to the slot's own faction,
 *   restored the fields put back, kept those X4 changed inside the scope, tick_moved the moved fields
 *   found at a step's start (must stay 0: simulation state differs from X4's only inside a scope); why
 *   says the last refusal. */

/* Parts, in include order (each needs only the ones above it):
 *   players/factions/faction_present/answers.h   the entries' answers: knowledge, info, builds, people
 *   players/factions/faction_present/exchange.h  the faction tree exchange at a scope's entry and exit
 *   players/factions/faction_present/install.h   pins and the three entries' installs
 *   players/factions/faction_present/discover.h  discoveries of a player's own ships
 *   players/factions/faction_present/arming.h    arming, restore and the status row */

#include "players/factions/faction_present/types.h"
#include "players/factions/faction_present/c_shared.h" /* the pins' table, the heads (tests read them) */

/* ---- X4's six patches: each jump as written, ours or not (UI thread at arming and restore) ---- */

static struct {
    unsigned char known[5], info[5], cast[5], ui_owner[5], hostile[5], target[5];
    int known_on, info_on, cast_on, ui_owner_on, hostile_on, target_on;
    volatile LONG64 ui_owner_answers; /* the UI player faction answered as the slot's own (interlocked) */
    volatile LONG64 hostile_answers;  /* hostility tests asked with the slot's own owner (interlocked) */
    volatile LONG64 hostile_scoped;   /* hostility tests that opened the scope for the call (interlocked) */
    volatile LONG64 target_answers;   /* relation answers asked with the slot's own owner (interlocked) */
    unsigned char *page;              /* our own near page: the relation answer's stub and trampoline */
    fpres_target_fn target_test;      /* tests: X4's relation answer of an object */
    unsigned char *(*target_player_test)(void); /* tests: the universe's player object */
    /* The universe's player character while a scope holds it (frame thread): its owner (bit 0) and cover
     * (bit 1) fields that held the simulation's player faction hold the slot's own (presentation only: put
     * back at the scope's exit, checked at every step's start). Interlocked: scopes closed, scopes that
     * moved a field, fields put back, fields X4 changed inside the scope (left as X4 wrote them), moved
     * fields found at a step's start (put back there). */
    unsigned char *player_open;
    unsigned moved;
    volatile LONG64 left, moves, restored, kept, tick_moved;
} fpres_entries;
#define fpres_ui_owner_answers (fpres_entries.ui_owner_answers)
#define fpres_hostile_answers (fpres_entries.hostile_answers)
#define fpres_hostile_scoped (fpres_entries.hostile_scoped)
static fpres_hostile_fn fpres_hostile_test; /* tests: X4's hostility test */
#define fpres_target_answers (fpres_entries.target_answers)
#define fpres_page (fpres_entries.page)
#define fpres_target_test (fpres_entries.target_test)
#define fpres_target_player_test (fpres_entries.target_player_test)
#define fpres_player_open (fpres_entries.player_open)
#define fpres_moved (fpres_entries.moved)
#define fpres_left (fpres_entries.left)
#define fpres_moves (fpres_entries.moves)
#define fpres_restored (fpres_entries.restored)
#define fpres_kept (fpres_entries.kept)
#define fpres_tick_moved (fpres_entries.tick_moved)

/* ---- X4's "known to" entry ---- */

static volatile LONG64 fpres_known_shared;
static fpres_known_fn fpres_known_test; /* tests: X4's function */

/* ---- X4's "info unlocked" entry ---- */

static volatile LONG64 fpres_info_own;
static fpres_info_fn fpres_info_test; /* tests: X4's function */
static void *(*fpres_owner_test)(void *component); /* tests: a component's owner */

/* ---- X4's character lookup entry ---- */

static volatile LONG64 fpres_cast_player;
static fpres_cast_fn fpres_cast_test; /* tests: X4's function */

/* ---- State (frame thread; the counters are interlocked) ---- */

/* The exchange: armed, and while a scope holds it, the slot's own faction, the tree's anchor, the cell of
 * g_PlayerFaction. fpres_open and fpres_canonical are declared in players/slots/pilot_present.h. */
static int fpres_armed;
static unsigned char *fpres_own, *fpres_anchor_open;
static void *volatile *fpres_cell_open;
static const char *fpres_why = "-";
static volatile LONG64 fpres_swaps, fpres_refused, fpres_changed, fpres_broken, fpres_sim_scopes;
static unsigned fpres_slot_last;
/* Test hooks: the tree's anchor, g_PlayerFaction's cell, a slot's faction. */
static unsigned char *(*fpres_anchor_test)(void);
static void *(*fpres_slot_faction_test)(unsigned slot);

#include "players/factions/faction_present/answers.h"
#include "players/factions/faction_present/exchange.h"
#include "players/factions/faction_present/install.h"
#include "players/factions/faction_present/discover.h"
#include "players/factions/faction_present/arming.h"
/* Company vision is the Rust module's only: the C module answers "off" to its two callers. */
static int fpres_vision_all(void) {
    return 0;
}
static void fpres_vision_stamp(uint64_t observer_id, const uint64_t *contact_ids, size_t count) {
    (void)observer_id;
    (void)contact_ids;
    (void)count;
}
/* The rest of the Rust module's company vision names, so its shell's type checks (rust_check.h) compile
 * against the C module: never installed here (no page, no patch), all off, nothing counted. */
__attribute__((unused)) static struct {
    int on;
    int own_known;
    int installed;
    unsigned view_slot;
    volatile int64_t view_company;
    volatile int64_t view_shared;
    volatile int64_t view_unnamed;
    volatile int64_t credited_nobody;
    unsigned pictures;
    uint8_t (*source_test)(void *);
    uint8_t (*live_test)(void *);
    uint8_t (*pictured_test)(void *);
    uint8_t *(*component_test)(uint64_t);
} fpres_vision_c;
#define fpres_vision_on (fpres_vision_c.on)
#define fpres_own_known (fpres_vision_c.own_known)
#define fpres_vision_installed (fpres_vision_c.installed)
#define fpres_view_slot (fpres_vision_c.view_slot)
#define fpres_view_company (fpres_vision_c.view_company)
#define fpres_view_shared (fpres_vision_c.view_shared)
#define fpres_view_unnamed (fpres_vision_c.view_unnamed)
#define fpres_credited_nobody (fpres_vision_c.credited_nobody)
#define fpres_pictures (fpres_vision_c.pictures)
#define fpres_source_test (fpres_vision_c.source_test)
#define fpres_live_test (fpres_vision_c.live_test)
#define fpres_pictured_test (fpres_vision_c.pictured_test)
#define fpres_component_test (fpres_vision_c.component_test)
__attribute__((unused)) static uint8_t fpres_source(void *object) {
    (void)object;
    return 0;
}
__attribute__((unused)) static uint8_t fpres_space(void *object) {
    (void)object;
    return 0;
}
__attribute__((unused)) static void fpres_credit(void *object, void *faction, uint8_t flag) {
    (void)object;
    (void)faction;
    (void)flag;
}
__attribute__((unused)) static uint8_t fpres_live(void *object) {
    (void)object;
    return 0;
}
__attribute__((unused)) static uint8_t fpres_pictured(void *station) {
    (void)station;
    return 0;
}
__attribute__((unused)) static void fpres_vision_clear(void) {
}
/* A frame without a scope: the C module keeps no company view (pilot_present.h, own_predict_hud.h). */
static void fpres_view_mark(unsigned slot) {
    (void)slot;
}
__attribute__((unused)) static int64_t fpres_vision_seen(unsigned company) {
    (void)company;
    return 0;
}
__attribute__((unused)) static int64_t fpres_vision_credited(unsigned company) {
    (void)company;
    return 0;
}
__attribute__((unused)) static int64_t fpres_vision_own_known(unsigned company) {
    (void)company;
    return 0;
}
__attribute__((unused)) static int64_t fpres_vision_sources(unsigned company) {
    (void)company;
    return 0;
}
#else
#include "players/factions/faction_present/rust.h"
#endif
