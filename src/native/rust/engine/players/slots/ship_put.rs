//! The step in which a player's ship was put anew on every PC, their own too, from one piece (`perf/sector_owner/level.rs`).
//! What that player's PC had told of the ship before is of a ship that is no more: put on top of the new one on the other
//! PCs, it would be theirs alone. So where it is, its hull and its holds are thrown away when they were noted in that step or
//! before, on every PC in the same step. That PC tells them again by itself. What the ship is fitted with is no part of a
//! piece: that goes on as told.
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

/// Players in a game, at most.
const PLAYERS: usize = 8;
/// The step each player's ship was put anew last; 0: never.
static PUT: [AtomicU64; PLAYERS] = [const { AtomicU64::new(0) }; PLAYERS];

/// The place of player `player`.
fn own(player: u32) -> Option<&'static AtomicU64> {
    PUT.get((player as usize).checked_sub(1)?)
}

/// Every PC, in step `step`: the ship of player `player` was put anew.
pub(crate) fn note(player: u32, step: u64) {
    if let Some(own) = own(player) {
        own.store(step, Relaxed);
    }
}

/// What the PC of player `player` noted of their ship in step `step` is of the time before it was put anew.
pub(crate) fn is_before(player: u32, step: u64) -> bool {
    own(player).is_some_and(|own| is_old(own.load(Relaxed), step))
}

/// See `is_before`; `put`: the step of the put, 0: none.
const fn is_old(put: u64, step: u64) -> bool {
    put != 0 && step <= put
}

/// A new world.
pub(crate) fn forget() {
    PUT.iter().for_each(|own| own.store(0, Relaxed));
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A message of the step of the put is of the time before it; without a put none is.
    #[test]
    fn what_was_noted_before_a_put_is_old() {
        assert!(is_old(90, 90) && is_old(90, 12) && !is_old(90, 91));
        assert!(!is_old(0, 0) && !is_old(0, 90));
        assert!(!is_before(0, 5) && !is_before(PLAYERS as u32 + 1, 5));
    }
}
