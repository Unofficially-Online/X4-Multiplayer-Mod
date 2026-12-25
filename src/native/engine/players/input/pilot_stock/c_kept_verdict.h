/* Pilot stock, part: the two modules its later parts read (the view's samples; slot 1 on foot: its ids and
 * the FIRST_PERSON edge), included at this place in both builds; the id lists and the names of other modules
 * the verdict reads (kept C in both builds: the tests and the neighbours read the lists). */

#include "players/input/pilot_stock_view.h"
#include "players/on_foot/pilot_foot.h" /* slot 1 on foot: its ids and the FIRST_PERSON edge */

/* ---- Declared here, defined in modules included later ---- */

/* Slots 2..N on foot (players/on_foot/pilot_foot_slots.h, native_gate_pilot_foot_slots). */
static int pfslot_get_up(unsigned k, double now, uint32_t value);
static int pfslot_frame_text(char *out, size_t capacity);
static int pfslot_status(char *out, size_t capacity);
static void phud_edge(unsigned slot, unsigned char active, double now); /* players/slots/pilot_slots.h */
/* players/slots/pilot_death.h: in its suit GET_UP is void (1), the dock keys are X4's (0) */
static int pvehk_home_key(unsigned k, unsigned id);
/* presentation/ui/scan_mode.h (native_gate_scan_mode): the scan mode for every slot; scm_ship: the ship a
 * slot's mode was started in (its runtime ID); scm_scan_on: the gate steps X4's per-frame scan progress. */
static int scm_armed, scm_scan_on;
static uint64_t scm_starts, scm_stops, scm_unavailable, scm_left, scm_ship[PILOT_SLOTS + 1];
static int scm_frame_slot(unsigned k, double now);
static int scm_scan_step(unsigned char *player, double now);
/* presentation/ui/replay/ui_replay.h: a soft target that left the world */
static void uirep_target_sweep(const unsigned char *player);
/* session/seta.h: md/modes.xml's test for slots 2..N; the receipt's SETA part (nothing unarmed). */
static int seta_may_start(const unsigned char *player);
static int seta_frame_text(char *out, size_t capacity);
/* Sector loading on: this player's start X4 refuses in this PC's world is not sent; the interruption this PC's
 * record carries (0 none), or its vote; one that slot k's record brought; the votes that ended, once a step on every
 * PC. */
static int seta_start_kept(void);
static unsigned seta_take(void);
static void seta_told(unsigned k, int reason);
static void seta_end_votes(void);

/* ---- The id lists ---- */

/* The ids that ride the record, by kind (X4's input ids: actions, states, ranges). */
static const uint16_t pstk_replay_actions[] = {0x7b, 0x12f, 0x131, 0xdd, 0x105, 0x148};
static const uint16_t pstk_replay_states[] = {2,    3,    4,    5,    6,    7,    8,    9,    0xd,
                                              0xe,  0xf,  0x10, 0x11, 0x12, 0x13, 0x5a, 0x70, 0x71,
                                              0x72, 0x73, 0x74, 0x75, 0x76, 0x77, 0x50, 0x85};
static const uint16_t pstk_replay_ranges[] = {1, 2, 3, 4, 5, 6, 0xa};
/* Refused while the session is live: 0x75 PAUSE, 0x82 QUICKSAVE, 0x83 QUICKLOAD, 0xa0 SAVEGAMEMENU and 0xa1
 * LOADGAMEMENU first (one client's pause, save or load is no part of a session), then the rest (history). */
static const uint16_t pstk_refuse_actions[] = {
        0x75,  0x82,  0x83,  0xa0,  0xa1,  0xe1,  0x130, 0xb3,  0x13f, 0xaf,  0xd3,  0x115, 0x133,
        0x149, 0x157, 0x158, 0x159, 0x15a, 0x15b, 0x15c, 0x15d, 0x15e, 0x15f, 0x160, 0x179, 0x17d,
        0x122, 0x123, 0x8,   0x9,   0xa,   0xb,   0x8b,  0x8c,  0x8d,  0x8e,  0x8f,  0x90,  0x91,
        0x92,  0x93,  0x94,  0x95,  0x96,  0x97,  0x98,  0x99,  0x9a,  0x9b,  0x9c,  0x9d,  0x9e,
        0x141, 0x14a, 0x14b, 0x176, 0x147, 0x81,  0x16c, 0x16d, 0xd0,  0x142, 0x143, 0x107};
/* Refused no longer with the UI replay's flight family: flares 0x133, drones 0x149, the deploy keys 0x159 to 0x15d;
 * the keys that put out the last item again. */
static int pstk_item_key(unsigned kind, int id) {
    return kind == PSTK_ACTION && (id == 0x133 || id == 0x149 || (id >= 0x159 && id <= 0x15d));
}
#define PSTK_REPEAT_FIRST 0x15e
static int pstk_repeat_key(unsigned kind, int id) {
    return kind == PSTK_ACTION && id >= PSTK_REPEAT_FIRST && id <= 0x160;
}
static const uint16_t pstk_refuse_states[] = {0x5b, 0x18, 0x19, 0x30, 0x31};
static const uint16_t pstk_refuse_ranges[] = {0x11, 0x12, 0x13, 0x14};
_Static_assert(PSTK_COUNT(pstk_replay_states) == PSTK_REPLAY_STATES, "PSTK_REPLAY_STATES: the list");
_Static_assert(PSTK_COUNT(pstk_replay_ranges) == PSTK_REPLAY_RANGES, "PSTK_REPLAY_RANGES: the list");

/* presentation/ui/menus/md_fullscreen.h: the cutscene's keys ride the record; this client's dispatch runs the
 * id's other handlers and records the cutscene handler's part; the replay runs that handler alone. */
static int mfs_key_replayed(unsigned kind, int id);
static int mfs_key_local(unsigned char *map, int id, int scripted);
static void mfs_key_apply(int id);
/* players/slots/cover_slots.h: TOGGLE_COVER and TOGGLE_STANCE ride the record; the replay runs X4's two cases
 * of the player handler for the slot's player, its notice on that slot's own client only. */
static int pcov_key_replayed(unsigned kind, int id);
/* pilot_inputs_lua: the container magnet's key, replayed for another slot, without this client's notice. */
static int pmag_key_walk(void *handler, unsigned kind, int id, uint32_t value);
static void pcov_key_walk(unsigned char *header, unsigned kind, int id, uint32_t value);
/* Slots 2..N run in a scope whose X4 player is the slot's own: every handler acts on the slot's ship, except
 * the MD activities (travel, long-range scan, SETA): md/modes.xml listens on player.entity, slot 1's for
 * MD. */
static const uint16_t pstk_slot_refused_actions[] = {0x12f, 0x131, 0xe1};
/* presentation/ui/scan_long.h (native_gate_scan_long): the long-range scan mode and charge for every slot. */
static int scl_armed;
static int scl_frame_slot(unsigned k, double now);
static int scl_mode_on(unsigned slot);
static int scl_may_start(unsigned char *player);
