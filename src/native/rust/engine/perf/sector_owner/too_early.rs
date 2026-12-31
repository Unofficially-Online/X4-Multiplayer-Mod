//! Builds a yard asked for a moment too early. A ship has come to be repaired, armed or loaded: the yard's script ties it to
//! a slot and gives the slot its build in the same breath. In an owned sector the others can begin that only when they know
//! of the tie and that the ship lies there, some steps later. Told to wait, X4's script went on to its end and came again
//! after one or two minutes, and every other such ship lay in its dock for as long (MEASURED, s73-busy: 119 noes for 92
//! builds in 3,900 steps; the games without sharing have none).
//! So the script hears yes, as for a build that is told and not begun yet, the wish is kept here, and its PC tells the build
//! as soon as the others can begin it. What is kept here is this PC's own business: nobody else does anything by it. A build
//! that never can be told is let go after some seconds. Then the script hears no, once, and does what it always did.
//! So waits a build of what every PC has made in this step: a station a mission's script founds. It gets the name it is told
//! by behind the step.
//! What a player still owes for such a build, or gets back, the script moves just before it begins it, in the same step, and
//! at every look again. So a payment waits for its build (`Owed`), goes with the wish, and is told when the build is.
use core::sync::atomic::{AtomicUsize, Ordering::Relaxed};

use x4::Cell;

use super::records::Numbers;

/// Wishes at one time, at most: more than one PC's yards have slots that wait.
const MOST: usize = 128;
/// So many steps one is kept: ten seconds.
const PATIENCE: u64 = 200;

/// A build a script asked for.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Wish {
    /// The slot's runtime ID, on this PC: it may have no name yet.
    pub(super) slot: u64,
    /// The task's number.
    pub(super) task: u64,
    /// It may begin before the build that is there is over.
    pub(super) soon: u8,
    /// The step it was asked for in.
    pub(super) since: u64,
    /// The record of what is paid for it.
    pub(super) owed: Option<Numbers>,
}

impl Wish {
    /// It has waited too long in step `tick`.
    pub(super) const fn is_old(&self, tick: u64) -> bool {
        tick >= self.since + PATIENCE
    }
}

/// Some of them, on the frame thread.
pub(super) struct Wishes {
    /// They.
    all: [Cell<Wish>; MOST],
    /// How many.
    count: AtomicUsize,
}

impl Wishes {
    /// None.
    pub(super) const fn new() -> Self {
        const NONE: Wish = Wish { slot: 0, task: 0, soon: 0, since: 0, owed: None };
        Self { all: [const { Cell::new(NONE) }; MOST], count: AtomicUsize::new(0) }
    }

    /// All of them.
    fn all(&self) -> &[Cell<Wish>] {
        &self.all[..self.count.load(Relaxed)]
    }

    /// Whether the build `task` is one of them; its script asks for it again, and pays `owed` now.
    pub(super) fn renew(&self, task: u64, owed: Option<Numbers>) -> bool {
        let Some(own) = self.all().iter().find(|own| own.get().task == task) else {
            return false;
        };
        own.set(Wish { owed, ..own.get() });
        true
    }

    /// One of them is for the slot with the runtime ID `slot`.
    pub(super) fn is_for(&self, slot: u64) -> bool {
        self.all().iter().any(|own| own.get().slot == slot)
    }

    /// One more. False: no room.
    pub(super) fn add(&self, wish: Wish) -> bool {
        let count = self.count.load(Relaxed);
        let Some(free) = self.all.get(count) else {
            return false;
        };
        free.set(wish);
        self.count.store(count + 1, Relaxed);
        true
    }

    /// Those `stays` says yes to stay, in the order they came in.
    pub(super) fn keep(&self, mut stays: impl FnMut(Wish) -> bool) {
        let mut count = 0;
        for i in 0..self.count.load(Relaxed) {
            let own = self.all[i].get();
            if stays(own) {
                self.all[count].set(own);
                count += 1;
            }
        }
        self.count.store(count, Relaxed);
    }

    /// None is left.
    pub(super) fn clear(&self) {
        self.count.store(0, Relaxed);
    }
}

/// The last payment of a yard's script whose build is not asked for yet: the station's key, the step, its record.
pub(super) struct Owed(Cell<Option<(u64, u64, Numbers)>>);

impl Owed {
    /// None.
    pub(super) const fn new() -> Self {
        Self(Cell::new(None))
    }

    /// The script of the station `station` pays `payment` in step `tick`.
    pub(super) fn keep(&self, station: u64, tick: u64, payment: Numbers) {
        self.0.set(Some((station, tick, payment)));
    }

    /// A build of the station `station` is asked for in step `tick`: what was paid for it. One nobody took in its step is
    /// none any longer: its build was not asked for, and the script comes by again.
    pub(super) fn take(&self, station: u64, tick: u64) -> Option<Numbers> {
        let own = self.0.get();
        self.clear();
        own.filter(|&(whose, when, _)| (whose, when) == (station, tick)).map(|(_, _, payment)| payment)
    }

    /// See `new`.
    pub(super) fn clear(&self) {
        self.0.set(None);
    }
}
