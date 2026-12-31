//! A player's ship is lost on every PC in the same step, with dynamic sector loading (`X4MP_SPLIT_ATTENTION=2`). Once
//! two players were in different sectors, the shots at a player's ship fly on that player's own PC alone: the ship was
//! destroyed there and flew on everywhere else, and the step check, which is right about that, ended the session.
//!
//! The cure:
//! - While two or more play, X4's own floor of a hull (what a script sets with `set_object_min_hull`) keeps the last
//!   point of every player's ship on every PC: no PC lets it go by itself.
//! - The player's own PC sees its ship on the floor and tells it, with who did it, as an input of the game (kind `LOST`,
//!   on the mission op): `message.rs`.
//! - In the step of that input every PC, the player's own too, takes the floor away and lets X4 take the last point
//!   (`world.rs`). What follows is X4's own: the ejection, the wreck, the chat's line, the same everywhere.
//! - X4 takes a thing with such a floor for one that can not be destroyed, and its fighters let go of it: where it asks, ours
//!   is not in the answer (`asked.rs`).
//! - A spacesuit has a floor of its own already (pilot_death). When its player's PC finds it at its end, that goes out
//!   the same way (kind `SUIT`), and the suit ends on every PC in the step the message names.
//!
//! No floor of ours reaches a save: it is lifted before X4 writes one and when the session ends. X4 saves between two
//! steps, and the next step puts the floors back before its world moves. Nothing at all with dynamic sector loading off.
//! Not covered: hull and shields above the last point (each PC's own until a resync), a ship a script removes outright on
//! one PC, and a player's other ships.
//! History: docs/native/history/ship_lost.md
mod asked;
mod message;
mod steps_run;
pub(super) mod world;

pub(crate) use message::is_ours;
pub(crate) use steps_run::{apply, fields, forget, is_valid, restore, step, suit_ends};
