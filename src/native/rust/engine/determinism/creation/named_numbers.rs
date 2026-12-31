//! Has a new thing the same number on every PC? One sum over the names of all things made in play, each with the number
//! X4 gave it.
//!
//! `world_created` gives each new thing a name of its own at the end of its step, the same on every PC. X4's number for
//! it comes from the shared list in the order in which X4 makes things, and scripts find and sort by it. When two PCs
//! make the same things in another order, the names, the count and the world's sums are alike and only the numbers are
//! swapped. Such a game shows nothing until something asks: once it was 12,700 steps later, when loot vanished by its age
//! (docs/native/history/event_order.md, 2026-12-31). `named_sum` is unlike in the row behind the step that did it.
//!
//! Counted only, on in every session; what has a number of this PC's own is left out. History:
//! docs/native/history/own_numbers.md
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use x4::Row;

use super::dead_objects::{is_shared, mixed};

/// The things of a session that got a name and a shared number.
struct Named {
    /// How many.
    count: AtomicU64,
    /// Their names, each mixed with its number, whatever their order.
    sum: AtomicU64,
}

/// Those of this session.
static NAMED: Named = Named::new();

impl Named {
    /// Nobody.
    const fn new() -> Self {
        Self { count: AtomicU64::new(0), sum: AtomicU64::new(0) }
    }

    /// The thing with X4's `number` is called `name` on every PC.
    fn add(&self, name: u64, number: u64) {
        if is_shared(number) {
            self.count.fetch_add(1, Relaxed);
            self.sum.fetch_add(mixed(name ^ mixed(number)), Relaxed);
        }
    }
}

/// `world_created` calls the thing with X4's `number` by its `name` (frame thread, at the end of its step).
pub(super) fn named(name: u64, number: u64) {
    NAMED.add(name, number);
}

/// A session begins.
pub(super) fn forget() {
    NAMED.count.store(0, Relaxed);
    NAMED.sum.store(0, Relaxed);
}

/// `named`, `named_sum`: the same on every PC. `named_sum` alone unlike: the same things with other numbers.
pub(super) fn fields(row: &mut Row<'_>) {
    row.u64("named", NAMED.count.load(Relaxed)).hex64("named_sum", NAMED.sum.load(Relaxed));
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The sum of `things`, each a name and a number.
    fn sum_of(things: &[(u64, u64)]) -> u64 {
        let named = Named::new();
        things.iter().for_each(|&(name, number)| named.add(name, number));
        assert_eq!(named.count.load(Relaxed), things.len() as u64);
        named.sum.load(Relaxed)
    }

    /// The order in which they are named says nothing; two numbers swapped, or another one, do.
    #[test]
    fn the_sum_tells_a_swapped_number() {
        let (loot, cue, other) = (0x8000_2a9b_0000_0001, 0x8000_2ae6_0000_0002, 0x8000_2a27_0000_0003);
        let green = sum_of(&[(loot, 0x1df7e4), (cue, 0x1df7e7), (other, 0x1df7e8)]);
        assert_eq!(green, sum_of(&[(other, 0x1df7e8), (loot, 0x1df7e4), (cue, 0x1df7e7)]));
        assert_ne!(green, sum_of(&[(loot, 0x1df7e7), (cue, 0x1df7e4), (other, 0x1df7e8)]));
        assert_ne!(green, sum_of(&[(loot, 0x1df7e4), (cue, 0x1df7e7), (other, 0x1df7e9)]));
    }
}
