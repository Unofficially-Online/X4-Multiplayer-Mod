//! Player timer: every U::Player Move runs through one wrapper, and the fleet rebuild deadline starts alike.
//! X4 draws a player's first deadline unkeyed while loading, so each client checked it at another tick. At
//! the first admitted call per player it is set to that frame's time + 15 s. In a session with slots the look for
//! fleets is not a Move's but the step's (fleet_pass.rs), and so is the look for what a player has remembered long enough
//! (memory_pass.rs). The wrapper also runs the slots'
//! parked Moves, their scopes and the hazard-check hooks. Turn on: native_gate_player_timer = true (session
//! default; stop 142). Limits: 9 player objects (X4's own and one per slot). The entry's pins stay C
//! (c_kept_pins.h); the Linux gate keeps its own C twin. History: docs/native/history/player_timer.md
mod c_api;
mod fleet_pass;
mod lua_export;
mod memory_pass;
mod move_run;
mod state;
mod status_write;
mod timer_arm;
mod types;

pub use fleet_pass::pass as fleet_pass;
pub use memory_pass::pass as memory_pass;
pub use state::STATE;
