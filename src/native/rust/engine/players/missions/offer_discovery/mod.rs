//! Offer discovery: every player discovers mission offers in lockstep, at the same tick on every PC. X4 discovers
//! an offer when a menu lists it: that changes the player's offer memory and raises an MD event on that client
//! only. X4's offer routine is hooked at its entry: outside the gate's pass it answers "listed" with X4's own
//! checks and changes nothing; once a second the slots' pass runs X4's own routine for every offer of slot k or of
//! nobody, inside slot k's scope (with sectors shared out one PC says for all what is new to a player:
//! perf/sector_owner/come_near). Turn on: native_gate_offer_discovery (on by default; needs
//! native_gate_missions_per_player). Kept C: X4's code facts and the entry's head, the whole state and the tests'
//! stand-ins (the tests read and write them by name). C twin: players/missions/offer_discovery.h.
//! History: docs/native/history/offer_discovery.md

pub mod c_api;

pub(crate) mod discovery_pass;
mod entry_install;
mod lua_export;
mod offer_listed;
mod status_write;
mod types;
