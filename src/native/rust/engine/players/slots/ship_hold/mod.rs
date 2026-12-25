//! The wares in the hold of each player's ship, told by that player's own PC, with dynamic sector loading
//! (`X4MP_SPLIT_ATTENTION=2`). Once two players were in different sectors, a ship docked on its own player's PC alone: on
//! the others it stood beside the station, and its order to buy never ended. So the wares a player had paid for were in
//! nobody else's world, and after a resync, which gives everybody the host's, player 2's money was gone and the wares too,
//! or they were bought a second time.
//!
//! The cure, by two inputs of the game on the mission op (`message.rs`):
//! - `HOLD`: when the wares in its player's ship changed, at most every 15 steps, and every 600 steps in any case, each PC
//!   tells them. The other PCs compare them with what they had in the step the message is of (`book.rs`) and set right
//!   what differs (`world.rs`).
//! - `DEAL`: when an order of that ship about a trade was done (`deals.rs`), each PC tells with whom, which ware and how much.
//!   A PC whose own copy of the ship did the same does nothing. On any other the copy's order is taken out of its queue, so
//!   that it is not done a second time, and the wares leave or reach the station (or ship) it was done with.
//!
//! The money is `factions/players_property`'s: what X4 pays back for an order taken out is put right there. A player's ship is
//! the one they fly, or have left last (`own_ship.rs`).
//!
//! While the players are together every PC works out the same, nothing differs and nothing is written. `X4MP_SHIP_HOLD`: 0
//! off, else (unset) on, the same on every PC. Nothing at all with dynamic sector loading off. Not covered: every other
//! ship of a company, whose wares and money are both the host's at a resync. Parts, crew and drones are `ship_fittings`'.
//! History: docs/native/history/ship_hold.md
mod book;
mod deals;
mod message;
mod steps_run;
mod world;

pub(crate) use message::is_ours;
pub(crate) use steps_run::{apply, fields, forget, is_valid, step};
