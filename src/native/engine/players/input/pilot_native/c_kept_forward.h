/* Pilot native, part: the other modules the pass schedule and the restore chain call, declared ahead.
 * Their definitions come later in the gate. */

/* ---- The slots and their ship's death ---- */

/* Slots 2..N (players/slots/pilot_slots.h, included after players/slots/virtual_players.h). */
static int pslot_pass(uint64_t tick);
static int pslot_replay(uint64_t tick);
static void pslot_restore(void);
/* A slot ship's death (players/slots/pilot_death.h, included after the presentation). */
static int pdeath_pass(uint64_t tick, unsigned char *controller);
static void pdeath_restore(void);

/* ---- Other modules' restores, called by the restore chain ---- */

static void ophud_restore(void); /* presentation/ui/own_predict_hud.h */
static void othr_restore(void); /* presentation/render/own_throttle.h */
static void paim_restore(void); /* players/input/pilot_aim.h */
static void areaj_restore(void); /* determinism/threads/area_jobs.h */
static void swseed_restore(void); /* determinism/random/swarm_seed.h */
static void zpend_restore(void); /* determinism/physics/zone_pending.h */
static void animl_restore(void); /* presentation/render/anim_listeners.h */
static void udscr_restore(void); /* presentation/ui/undock_screen.h */
static void fpres_restore(void); /* players/factions/faction_present.h */
static void cacc_restore(void); /* players/factions/company_accounts.h */
static void pown_restore(void); /* players/factions/price_owner.h */
static void esc_restore(void); /* presentation/render/escort_present.h */
static void odrag_restore(void); /* presentation/ui/menus/order_drag.h */
static void pcol_restore(void); /* players/player_colours.h */

/* ---- The slot modules' passes and stop stages ---- */

#ifndef X4MP_RUST_PILOT_DEATH
static const char *pdeath_why;
#else /* the Rust state as players/slots/pilot_death/rust.h declares it, needed before it */
const char **x4pdeath_state_pdeath_why(void);
#define pdeath_why (*x4pdeath_state_pdeath_why())
#endif
#ifndef X4MP_RUST_PILOT_FOOT_BODY
static int pfbody_armed;
static const char *pfbody_why;
#else /* the Rust state as players/on_foot/pilot_foot_body/rust.h declares it, needed before it */
int *x4pfbody_state_pfbody_armed(void);
#define pfbody_armed (*x4pfbody_state_pfbody_armed())
const char **x4pfbody_state_pfbody_why(void);
#define pfbody_why (*x4pfbody_state_pfbody_why())
#endif
static int pfbody_pass(uint64_t tick, int phase);
static void pfbody_restore(void); /* players/on_foot/pilot_foot_body.h */
static int pfbody_guard(uint64_t tick);
static int pfslot_armed;
static const char *pfslot_why;
static int pfslot_pass(uint64_t tick);
static void pfslot_frame(void);
#ifndef X4MP_RUST_PILOT_FOOT_SLOTS /* C only: pilot_foot_slots/owner.h */
static int pfslot_owner_pass(void);
#ifndef X4MP_RUST_PILOT_TELEPORT /* C only: pilot_teleport/story.h */
static int ptele_story_pass(void);
#endif
#endif
static void pfslot_restore(void); /* players/on_foot/pilot_foot_slots.h */
#ifndef X4MP_RUST_PILOT_TELEPORT
static int ptele_armed;
static const char *ptele_why;
#else /* the Rust state as players/slots/pilot_teleport/rust.h declares it, needed before it */
int *x4ptele_state_ptele_armed(void);
#define ptele_armed (*x4ptele_state_ptele_armed())
const char **x4ptele_state_ptele_why(void);
#define ptele_why (*x4ptele_state_ptele_why())
#endif
static int ptele_pass(uint64_t tick);
static void ptele_restore(void); /* players/slots/pilot_teleport.h */
static const char *pslot_why;
static int pres_pass(uint64_t tick);
static void pres_restore(void);
#ifndef X4MP_RUST_PILOT_PRESENT
static const char *pres_why;
#else /* the Rust state as players/slots/pilot_present/rust.h declares it, needed before it */
const char **x4pres_state_pres_why(void);
#define pres_why (*x4pres_state_pres_why())
#endif
static int vps_pins(void);
static int vpl_pins(void);
