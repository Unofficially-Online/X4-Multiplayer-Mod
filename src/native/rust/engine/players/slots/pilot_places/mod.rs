//! Where each player's ship is, told by that player's own PC. With dynamic sector loading (`X4MP_SPLIT_ATTENTION=2`)
//! a PC works out only its own player's surroundings in full. Another player's ship flies there without its fights, its
//! bumps and its exact steering, so its place drifts, by kilometres within minutes, and two players who fly to each
//! other never meet: each sees the other's ship somewhere else.
//!
//! The cure:
//! - Every 15 steps, and at once at another sector, ship or dock, each PC tells where its player's ship is, how it is
//!   turned and how fast it is, as an input of the game (kind `PLACE`, on the mission op): `message.rs`.
//! - Every PC takes it in at the same step. The other PCs compare it with where they had that ship in the step it was
//!   told in (`book.rs`) and set right what differs (`place.rs`, `world.rs`). While the players are together both PCs
//!   work out the same, nothing differs and nothing is written.
//! - Who is near whom, and so who shares one world, comes from the told places alone (view_points): all PCs join and
//!   part the players in the same step.
//!
//! On autopilot a copy that had to be set flies a fresh plan beside its pilot's older one. With the switch at 3 every
//! PC plans that ship's way anew in one step then (`anew.rs`).
//!
//! A copy that is free while its pilot's ship lies in a dock is put into the same docking bay, by X4's own call for a ship
//! that is made in a dock (`berth.rs`): it cannot dock by itself, for it is set right on its way in. `X4MP_PILOT_DOCKS`: 1
//! on, else (unset) off; only where the places are set right.
//!
//! A ship on a highway is not kept in metres there: `road.rs`.
//!
//! A ship that stays elsewhere for twenty seconds all the same is one chat line on this PC (`drift.rs`).
//!
//! `X4MP_PILOT_PLACES`: 0 off, 1 (unset) told and compared, nothing written, 2 on, 3 on with one fresh plan for all.
//! Nothing at all with dynamic sector loading off. Not covered: every other ship (hull and
//! shields: ship_health; cargo: ship_hold; what it is fitted with: ship_fittings).
//! History: docs/native/history/pilot_places.md
mod anew;
mod berth;
mod book;
pub(crate) mod carry;
mod drift;
mod message;
mod place;
mod road;
mod steps_run;
mod world;

pub(crate) use message::is_ours;
pub(crate) use road::newest_fields;
pub(crate) use steps_run::{apply, fields, forget, is_valid, step, told};
