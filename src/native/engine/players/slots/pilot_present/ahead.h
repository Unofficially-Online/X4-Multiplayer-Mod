/* Pilot present, part: what the parts after it need declared ahead (C in both builds: other modules'
 * variables and prototypes, used whether the parts are C or Rust). */

/* ---- Declared ahead: the scope (scope.h) and other modules' parts of it ---- */

static int pres_enter(void);
static void pres_leave(void);
static void scl_present_enter(unsigned char *p1, unsigned k, double now);
static void scl_present_leave(unsigned char *p1); /* presentation/ui/scan_long.h */
static void scm_present_enter(unsigned char *p1, unsigned k);
static void scm_present_leave(unsigned char *p1);
static void rsch_view_enter(unsigned k);
static void rsch_view_leave(unsigned k); /* players/factions/research_owner.h */
/* faction_present.h: the slot's own faction in the player faction's place for the length of the scope
 * (factions mode); while it is, fpres_canonical is X4's player faction as the simulation knows it. */
static int fpres_opens[2]; /* per thread, as pres_open */
#define fpres_open (fpres_opens[hud_here()])
static void *fpres_canonical;
static int fpres_enter(unsigned slot);
static void fpres_leave(void);
static void fpres_view_mark(unsigned slot);
/* The simulation's update of a container of slot k's own faction runs with that faction as X4's player
 * faction (fpres_sim_enter): while it does, fpres_sim_slot is k and fpres_sim_saved the simulation's own. */
static unsigned fpres_sim_slot;
static void *fpres_sim_saved;
