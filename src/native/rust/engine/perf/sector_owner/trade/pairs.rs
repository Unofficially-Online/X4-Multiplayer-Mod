//! One trade has two numbers: the owner's script makes it with a number of the owner's own part, and the other PCs,
//! some steps later, with one of theirs. Records name it by who made it and that PC's number; each PC keeps which of its
//! own trades that is. A trade that is older than the sectors' owners has one number on every PC and is not kept here.
use core::sync::atomic::{AtomicUsize, Ordering::Relaxed};

use x4::Cell;

/// The mark of a name: the slot that made the trade and its number there, not a number all PCs share.
pub(super) const MADE: u64 = 1 << 63;
/// Where the slot stands in a name,
const SLOT: u32 = 56;
/// and the round: the slot may have been somebody else's, who gave the same numbers.
const ROUND: u32 = 40;

/// The name of the trade that slot `slot` made in round `round` with the number `number`; None: X4 has never had such a
/// number.
pub(super) fn name_of(slot: u32, round: u16, number: u64) -> Option<u64> {
    let name = || MADE | u64::from(slot) << SLOT | u64::from(round) << ROUND | number;
    (number >> ROUND == 0 && slot < 0x80).then(name)
}

/// Trades with a name and their numbers here, at most `N`.
pub(super) struct Pairs<const N: usize> {
    /// The name, the number here.
    kept: [Cell<[u64; 2]>; N],
    /// How many.
    count: AtomicUsize,
}

impl<const N: usize> Pairs<N> {
    /// None.
    pub(super) const fn new() -> Self {
        Self { kept: [const { Cell::new([0; 2]) }; N], count: AtomicUsize::new(0) }
    }

    /// How many.
    pub(super) fn count(&self) -> usize {
        self.count.load(Relaxed)
    }

    /// The pair at `at`; None behind the last.
    pub(super) fn at(&self, at: usize) -> Option<[u64; 2]> {
        self.kept[..self.count()].get(at).map(Cell::get)
    }

    /// The first pair with `value` at `side`.
    fn find(&self, side: usize, value: u64) -> Option<usize> {
        self.kept[..self.count()].iter().position(|kept| kept.get()[side] == value)
    }

    /// Keep that the trade `name` has the number `number` here. When there is no room, those whose trade is no longer
    /// `alive` go first. False: still none.
    pub(super) fn add(&self, name: u64, number: u64, alive: impl Fn(u64) -> bool) -> bool {
        // X4 gives a number again with another count in it, but a table that says two things of one is worse than none.
        while let Some(old) = self.find(1, number) {
            self.remove_at(old);
        }
        if self.count() == N {
            for at in (0..N).rev().filter(|&at| !alive(self.kept[at].get()[1])) {
                self.remove_at(at);
            }
        }
        let count = self.count();
        let Some(room) = self.kept.get(count) else {
            return false;
        };
        room.set([name, number]);
        self.count.store(count + 1, Relaxed);
        true
    }

    /// This PC's number of the trade `name`.
    pub(super) fn number(&self, name: u64) -> Option<u64> {
        self.find(0, name).map(|at| self.kept[at].get()[1])
    }

    /// The name of this PC's trade `number`.
    pub(super) fn name(&self, number: u64) -> Option<u64> {
        self.find(1, number).map(|at| self.kept[at].get()[0])
    }

    /// This PC's trade `number` is over.
    pub(super) fn remove(&self, number: u64) {
        if let Some(at) = self.find(1, number) {
            self.remove_at(at);
        }
    }

    /// The last pair takes the place of the one at `at`.
    fn remove_at(&self, at: usize) {
        let last = self.count() - 1;
        self.kept[at].set(self.kept[last].get());
        self.count.store(last, Relaxed);
    }

    /// Nothing is kept any longer.
    pub(super) fn clear(&self) {
        self.count.store(0, Relaxed);
    }
}
