//! How long the scripts of all PCs take for true of a ship what is so no longer: measured in a test. In a sector one PC works
//! out for all, that PC tells how its ships are with the sector's records, a minute or more apart. What a player waits for is
//! told at once (`promised`, `landed`), the docks of all others soon (`nearby`); this says how long everybody else's ships
//! are otherwise than told, for the list of what is later than in X4 itself. Only the owner's PC can know that, so the
//! numbers are each PC's own.
//! Each ship is looked at every 64 steps, so what it says is up to so many steps too little.
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use x4::{Cell, Row};

use super::delays::Delays;
use super::events::count;
use super::{leave, told};

/// Places of the table of all told ships that are looked at in one step: every one in 64 steps.
const EACH: usize = told::SHIPS / 64;
/// How many of so many steps there were: up to 20, 40, 80 .. 1,280, and more.
const PLACES: usize = 8;

/// One thing about ships that is told.
pub(super) struct Sampled {
    /// The ships of which another thing is so than everybody knows, and since which step; 0: a free place.
    late: [Cell<[u64; 2]>; 1 << 8],
    /// For how long that was so,
    later: Delays<u64>,
    /// and how many for up to 20, 40, 80 .. steps.
    by: [AtomicU64; PLACES],
}

impl Sampled {
    /// Nothing was seen yet.
    pub(super) const fn new() -> Self {
        Self {
            late: [const { Cell::new([0; 2]) }; 1 << 8],
            later: Delays::new(0),
            by: [const { AtomicU64::new(0) }; PLACES],
        }
    }

    /// Another session begins.
    pub(super) fn forget(&self) {
        self.by.iter().for_each(|own| own.store(0, Relaxed));
        self.late.iter().for_each(|own| own.set([0; 2]));
    }

    /// After step `tick`: `differs` says whether the ship with that runtime ID is otherwise than told; None: it is not one to
    /// be looked at, or not any longer.
    pub(super) fn look(&self, tick: u64, differs: impl Fn(u64) -> Option<bool>) {
        for place in self.late.iter().filter(|own| own.get()[0] != 0) {
            let [runtime, since] = place.get();
            let differs = differs(runtime);
            if differs == Some(false) {
                let steps = tick.saturating_sub(since);
                self.later.add(steps as u32, || leave::key_by_all(runtime).unwrap_or(0));
                count(&self.by[place_of(steps)]);
            }
            if differs != Some(true) {
                place.set([0; 2]);
            }
        }
        let is_new = |runtime: u64| self.late.iter().all(|own| own.get()[0] != runtime);
        for runtime in told::some(tick as usize * EACH, EACH) {
            if differs(runtime) == Some(true) && is_new(runtime) {
                let Some(place) = self.late.iter().find(|own| own.get()[0] == 0) else { return };
                place.set([runtime, tick]);
            }
        }
    }

    /// How many there were, their steps, the most of one, and how many of each length, by these names. Nothing: none was seen.
    pub(super) fn fields(&self, row: &mut Row<'_>, [all, sum, longest, by]: [&'static str; 4]) {
        let ([many, _, steps, most], _) = self.later.all();
        if many == 0 {
            return;
        }
        row.u64(all, many);
        row.u64(sum, steps);
        row.u64(longest, most);
        row.key(by);
        for (at, own) in self.by.iter().enumerate() {
            row.append_text(if at == 0 { "" } else { "," }).append_u64(own.load(Relaxed));
        }
    }
}

/// The place in `Sampled::by` of what took `steps`.
pub(super) fn place_of(steps: u64) -> usize {
    (0..PLACES - 1).find(|&at| steps <= 20 << at).unwrap_or(PLACES - 1)
}
