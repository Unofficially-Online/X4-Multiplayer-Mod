//! Hull and shields of each player's ship, told by that player's own PC, with dynamic sector loading
//! (`X4MP_SPLIT_ATTENTION=2`). Once two players were in different sectors, the shots at a player's ship fly on that
//! player's own PC alone: of 959 hits on player 1's ship its own PC applied 891, the other one 44. So the ship was shot
//! to pieces there and whole elsewhere, and after a resync, which gives everybody the host's world, player 2 flew a
//! ship as good as new, or a wreck.
//!
//! The cure:
//! - When hull or shields of its player's ship changed, at most every 15 steps, and every 150 steps in any case, each
//!   PC tells their values, as an input of the game (kind `HEALTH`, on the mission op): `message.rs`. Not the hits: X4
//!   needs the shot for one, and the other PCs never had it.
//! - Every PC takes them in at the same step. The other PCs compare them with what they had in the step the values are
//!   of (`book.rs`) and set right what differs (`world.rs`). While the players are together every PC works out the
//!   same, nothing differs and nothing is written. A message that was held up on its way until nobody knows its step any
//!   more is thrown away on every PC (row word `late`): it would put an old shield back over newer hits.
//!
//! The last point of the hull is not taken here: the end of a ship is ship_lost's. `X4MP_SHIP_HEALTH`: 0 off, else (unset)
//! on, the same on every PC. Nothing at all with dynamic sector loading off. Not covered: the ship's turrets, engines and
//! shield generators, each with a hull of its own, the smoke of a damaged ship, and every other ship.
//! History: docs/native/history/ship_lost.md
mod book;
mod message;
mod steps_run;
mod world;

pub(crate) use message::is_ours;
pub(crate) use steps_run::{apply, fields, forget, is_valid, step};
