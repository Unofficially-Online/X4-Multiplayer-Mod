//! The modules of src/native/engine/players/slots.
//! A module of this folder is `pub mod <name>;` below, its files in `<name>/` (docs/NATIVE-RUST.md).

// Modules (one line each, sorted).
pub mod cover_slots;
pub(in crate::players) mod own_ship;
pub mod pilot_attack;
pub mod pilot_bomb;
pub mod pilot_collect;
pub mod pilot_death;
pub mod pilot_fire;
pub mod pilot_helm;
pub mod pilot_join;
pub mod pilot_join_modules;
pub mod pilot_places;
pub mod pilot_present;
pub mod pilot_room_attention;
pub mod pilot_slots;
pub mod pilot_start;
pub mod pilot_teleport;
pub mod pilot_transit;
pub mod pilot_travel;
pub mod ship_fittings;
pub mod ship_health;
pub mod ship_hold;
pub mod ship_lost;
pub(crate) mod ship_put;
pub mod turret_assist;
pub mod virtual_players;
