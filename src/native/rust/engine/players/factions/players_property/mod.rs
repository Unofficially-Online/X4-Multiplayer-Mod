//! What belongs to a player stays theirs with dynamic sector loading (`X4MP_SPLIT_ATTENTION=2`). Each PC works out only
//! its own player's surroundings in full, so a bounty or a kill near player 2 can happen on player 2's PC alone; at the
//! next resync, save or late join everybody gets the host's world, and what player 2 had earned was gone.
//!
//! The cure, for a company's money and its standing with every faction, for what each player carries, and for a company's
//! blueprints and licences:
//! - Money and standings: X4 changes them in three functions; all tell us (`doors.rs`). Every change gets one player whose
//!   PC decides it (`decider.rs`): the player whose script runs or whose ship is paid, else the player in the sector where
//!   it happens, else the host. What two PCs work out differently is only the change near one player; that player's PC is
//!   right.
//! - What a player carries: X4 has many ways into an inventory, so each list is compared with itself once a step
//!   (`inventory.rs`). The player's own PC always decides.
//! - Blueprints and licences: what one PC sees learned, all get (`gains.rs`). X4 takes licences back with a rank, in a
//!   script that hears of the standing: every PC sets a standing as that company's own player (`world.rs`).
//! - Each PC tells the others what it decided, as an input of the game (kind `TOLD`, on the mission op); every PC sets it
//!   in the same step in place of what it had worked out itself (`book.rs`). Equal changes cancel out: a purchase by click
//!   is the same on every PC and nothing is corrected.
//! - Every 200 steps all PCs note their settled values; the host names the companies', each player's PC what that player
//!   carries (kind `LOOK`): whatever still differs, after a late join or by a way round our doors, is set to that.
//!
//! So the host's save holds every player's property, but for the last second before it. Several players in one company need
//! nothing more: the changes are sent, never the sum. Off with dynamic sector loading off: no door is taken and nothing is
//! sent. Not covered: a mission's progress, ships and stations won or lost, a licence taken away without a standing,
//! statistics, knowledge of the map; the wares in a player's ship are `slots/ship_hold`'s.
//! History: docs/native/history/players_property.md
mod book;
mod decider;
mod doors;
mod gains;
mod inventory;
mod items;
mod messages;
mod steps_run;
pub(in crate::players) mod tree;
pub(crate) mod wares;
mod world;

pub(crate) use doors::restore;
pub(super) use doors::{account_changed, thing_paid};
pub(crate) use messages::is_ours;
pub(crate) use steps_run::{apply, fields, forget, is_valid, step};
