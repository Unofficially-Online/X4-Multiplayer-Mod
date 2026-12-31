//! The modules of src/native/engine/determinism/creation.
//! A module of this folder is `pub mod <name>;` below, its files in `<name>/` (docs/NATIVE-RUST.md).

// Modules (one line each, sorted).
pub(crate) mod dead_objects;
pub mod guidance_local;
pub mod id_maps;
pub mod macro_arena;
mod named_numbers;
pub(crate) mod own_numbers;
pub mod registry;
pub mod runtime_ids;
pub(crate) mod sign_order;
pub mod world_created;
pub mod world_identity;
