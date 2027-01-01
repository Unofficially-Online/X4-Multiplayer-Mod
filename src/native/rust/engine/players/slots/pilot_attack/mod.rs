//! Pilot attack: a slot ship's shot counts as its player's own attack, as X4 counts player 1's. X4's decision,
//! its posts and its relation and claim calls ask which slot's player controls the shooter, and the answer goes
//! to that player (and its own company). The page, its stubs and the site writes stay a kept C part.
//! Turn on: armed with the fire lease, native_gate_pilot_fire = 'record' (session default); stop reason 240.
//! Limits: missiles stay X4's; ApplyHit's statistics stay slot 1's.
//! History: docs/native/history/pilot_attack.md
mod attacker_resolve;
mod boost_resolve;
mod c_api;
mod claim_apply;
mod controller_find;
mod owner_resolve;
mod posts_apply;
mod relations_apply;
mod state;
mod status_write;
mod types;

pub(crate) use boost_resolve::is_by_hand;
