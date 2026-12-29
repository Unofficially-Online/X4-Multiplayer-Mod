//! Sessions: boot, snapshots, joins (src/native/engine/session).
//! A module of this folder is `pub mod <name>;` below, its files in `<name>/` (docs/NATIVE-RUST.md).

// Subfolders.
pub mod join;

// Modules (one line each, sorted).
pub mod boot_hold;
pub mod cutscene_keep;
pub mod leave;
pub mod periodic_save;
pub mod quit_shapes;
pub mod save_question;
pub mod seta;
pub mod snapshot_fixture;
pub mod userdata;
pub mod world_hash;
pub mod world_nav;
