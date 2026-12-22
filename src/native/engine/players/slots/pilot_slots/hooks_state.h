/* Pilot slots, part: the hooks' neighbours as the slots' C sees them (both builds): room attention's and the
 * passes' prototypes (their modules come later in the unit). The near page, the call sites in and out and
 * the take-1 seat pass: status.h (C twin, C build only; Rust: hooks.rs); their state: c_shared.h,
 * update_state.h, hud_state.h. */

/* pilot_room_attention (native_gate_pilot_slots_room_attention): its hooks go in and out with the slots'
 * hooks, its pass runs in the live pass. */
static void prat_install(void);
static int prat_restore(void);
static int prat_intact(void);
static void prat_reset(void);
static void prat_pass(void);
static void ppat_pass(void);
static void ppat_reset(void);
static void amw_pass(uint64_t tick); /* players/missions/mission_waypoint.h */
static void ofd_pass(uint64_t tick); /* players/missions/offer_discovery.h */
static void eev_pass(uint64_t tick, uint64_t take); /* determinism/scripts/engine_event.h */
static int prat_status(char *out, size_t capacity, int n);
static int ppat_status(char *out, size_t capacity, int n);

/* A mine's pilot test (players/slots/mine_pilot/mine_pilot.h): in and out with the slots' hooks. */
static void pmine_install(void);
static int pmine_uninstall(void);
static int pmine_status(char *out, size_t capacity, int n);

/* Walking slot FPC and ship lookup (players/on_foot/pilot_foot_slots.h), for pslot_cockpit_active. */
static unsigned char *pfslot_walking_fpc(unsigned k);
static unsigned char *pfslot_ship_of(unsigned char *c);
