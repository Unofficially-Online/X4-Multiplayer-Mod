/* Pilot present's parts still in C in both builds (players/slots/pilot_present.h; its Rust twin under
 * src/native/rust/engine/players/slots/pilot_present). They call the own modules the umbrella includes in its
 * middle, so they stand after those includes, outside the Rust switch (this file sits beside the module's
 * folder for that reason). A part ported to Rust stays at its place here inside the module's switch, so the C
 * order of the whole unit stays the same and its C is compiled only in the C build. */

#include "players/slots/pilot_present/foot.h"
#include "players/slots/pilot_present/x4_needs.h"
#include "players/slots/pilot_present/ahead.h"
#ifndef X4MP_RUST_PILOT_PRESENT /* Rust: pilot_present/plan_find.rs, plan_set.rs */
#include "players/slots/pilot_present/game_plan.h"
#endif
#include "players/slots/pilot_present/game_plan_slot.h"
#ifndef X4MP_RUST_PILOT_PRESENT /* Rust: pilot_present/plan_restore.rs, plan_set.rs */
#include "players/slots/pilot_present/game_plan_home.h"
#endif
#include "players/slots/pilot_present/scope.h"
#ifndef X4MP_RUST_PILOT_PRESENT /* Rust: pilot_present/fault_*.rs */
#include "players/slots/pilot_present/faults.h"
#endif
#include "players/slots/pilot_present/census.h" /* the census probe around the render call (test switch) */
#include "players/slots/pilot_present/entries.h"
#include "players/slots/pilot_present/sound.h"
#include "players/slots/pilot_present/stub.h"
#include "players/slots/pilot_present/sound_source.h"
#include "players/slots/pilot_present/sound_play.h"
#include "players/slots/pilot_present/ship_sound.h"
#include "players/slots/pilot_present/anchor_placed.h"
#ifndef X4MP_RUST_PILOT_PRESENT /* Rust: pilot_present/anchor_apply.rs, anchor_restore.rs */
#include "players/slots/pilot_present/anchor.h"
#endif
#include "players/slots/pilot_present/ship_cockpit.h"
#include "players/slots/pilot_present/lifecycle.h"
#ifndef X4MP_RUST_PILOT_PRESENT /* Rust: pilot_present/status_write.rs */
#include "players/slots/pilot_present/status.h"
#endif
