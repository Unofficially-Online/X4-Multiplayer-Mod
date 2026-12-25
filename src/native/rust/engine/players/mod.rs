//! Players 2..N as X4 sees player 1: slots, input, camera, on foot (src/native/engine/players).
//! A module of this folder is `pub mod <name>;` below, its files in `<name>/` (docs/NATIVE-RUST.md).

// Subfolders.
pub mod camera;
pub mod factions;
pub mod input;
pub mod inventory;
pub mod missions;
pub mod on_foot;
pub mod slots;

/// Bytes of a fact that one PC tells the others on the mission op, at most. A step's message has 240: 47 are the stick's, 91
/// while its player fires. An event that finds no room then waits until they let go of the trigger, and every event behind
/// it, the clicks too: so a fact is no longer than what is left beside a held trigger (137).
pub(crate) const FACT_FIT: usize = 128;

// Modules (one line each, sorted).
pub mod player_colours;
pub mod player_gone;
pub mod player_timer;
pub mod ui_reload_hold;
