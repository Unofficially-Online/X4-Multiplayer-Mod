//! What each player's ship is fitted with, who is aboard and what it carries for its weapons, told by that player's
//! own PC, with dynamic sector loading (`X4MP_SPLIT_ATTENTION=2`). Once two players were in different sectors, a ship
//! docked on its own player's PC alone, so a refit was done there alone: after a resync, which gives everybody the
//! host's world, player 2 had paid for weapons, shields, crew and drones they no longer had.
//!
//! The cure, by an input of the game on the mission op (`message.rs`): every 32 steps each PC looks at each player's
//! ship (`world.rs`) and notes three sets of what it has (`fittings.rs`):
//! - parts: engines, thrusters, weapons, turrets, shields, with each weapon's missile and mode; software;
//! - crew: everybody aboard, with role and skills;
//! - stock: missiles, flares, mines, satellites and drones.
//!
//! When a set of its own player's ship changed, and every 960 steps in any case, a PC tells it, one part a step. The
//! other PCs compare it with what they had in the step it is of (`book.rs`), and set right what differs with X4's own
//! function for whole loadouts, which leaves alone what is the same. A refit that is done on its player's PC, and that
//! this PC's copy still waits for, is taken off here: nothing is paid back.
//!
//! A part goes when no hit waits, and nothing this PC tells of its sectors that may go now; at the latest in every fourth
//! step, and in every one before it would come too late.
//!
//! A player's ship is the one they fly, or have left last (`own_ship.rs`). While the players are together every PC
//! works out the same, nothing differs and nothing is written. `X4MP_SHIP_FITTINGS`: 0 off, else (unset) on, the same
//! on every PC. Nothing at all with dynamic sector loading off. Not covered: the person in the pilot's seat, a paint
//! chosen at a refit, mods on a part that was new here, the groups a player gives a new weapon (it is in X4's own), how
//! damaged a part is, and every other ship of a company: they are the host's at a resync.
//! History: docs/native/history/ship_fittings.md
mod book;
mod fittings;
mod message;
mod steps_run;
mod world;

pub(crate) use message::is_ours;
pub(crate) use steps_run::{apply, fields, forget, is_valid, step};
