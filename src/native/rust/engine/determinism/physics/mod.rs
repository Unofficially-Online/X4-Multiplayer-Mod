//! The modules of src/native/engine/determinism/physics.
//! A module of this folder is `pub mod <name>;` below, its files in `<name>/` (docs/NATIVE-RUST.md).

// Modules (one line each, sorted).
pub mod body;
pub mod body_mass;
pub mod body_pose;
pub mod bullet;
pub mod bullet_cadence;
pub mod contact_orient;
pub mod hit_claims;
pub mod hit_native;
pub mod island_order;
pub mod mass_traffic;
pub mod physics_calls;
pub(crate) mod ray_ties;
pub mod shape;
pub mod shape_order;
pub mod shield_state;
pub mod weapon;
pub mod weapon_fire;
pub mod zone_pending;
