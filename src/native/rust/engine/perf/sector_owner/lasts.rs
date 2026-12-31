//! The last things of one kind that every PC does, by name, for a row of the log: `step:one:two:..+step:..`, the numbers
//! behind the step in hexadecimal. A sum says that two PCs parted there; these say with what.
use core::sync::atomic::{AtomicUsize, Ordering::Relaxed};

use x4::{Cell, Row};

/// The last `N` things, `W` numbers each, the step first.
pub(super) struct Lasts<const W: usize, const N: usize> {
    /// How many there were.
    all: AtomicUsize,
    /// The last of them, in a ring.
    room: [Cell<[u64; W]>; N],
}

impl<const W: usize, const N: usize> Lasts<W, N> {
    /// None yet.
    pub(super) const fn new() -> Self {
        Self { all: AtomicUsize::new(0), room: [const { Cell::new([0; W]) }; N] }
    }

    /// One more.
    pub(super) fn add(&self, one: [u64; W]) {
        self.room[self.all.fetch_add(1, Relaxed) % N].set(one);
    }

    /// Another session begins.
    pub(super) fn clear(&self) {
        self.all.store(0, Relaxed);
    }

    /// The last ones, the oldest first.
    pub(super) fn all(&self) -> impl Iterator<Item = [u64; W]> + '_ {
        let all = self.all.load(Relaxed);
        (all.saturating_sub(N)..all).map(|at| self.room[at % N].get())
    }

    /// `name` in the row `row`.
    pub(super) fn field(&self, row: &mut Row<'_>, name: &str) {
        row.key(name);
        for (i, one) in self.all().enumerate() {
            if i > 0 {
                row.append_char(b'+');
            }
            row.append_u64(one[0]);
            for &number in &one[1..] {
                row.append_char(b':').append_hex_u64(number);
            }
        }
    }
}
