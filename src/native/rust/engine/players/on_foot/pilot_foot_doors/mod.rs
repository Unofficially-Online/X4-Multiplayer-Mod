//! Foot doors: X4's doors open for players 2..N on foot as they open for player 1. X4 opens a door when an entity of
//! the room stands at its trigger; a walking slot's player is in none of the room's lists, so the entry of X4's
//! presence test jumps to our wrapper, which also runs X4's own test for each walking slot's player. Simulation
//! state only, the same on every PC. Part of native_gate_pilot_foot_bodies.
//! History: docs/native/history/pilot_foot_doors.md
mod c_api;
mod cylinder_resolve;
pub(crate) mod door_locks;
mod doors_install;
mod presence_resolve;
mod state;
mod types;
mod walkers_find;
mod x4_needs;

pub(crate) use walkers_find::walker;
