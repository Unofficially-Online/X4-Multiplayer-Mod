//! X4MP_V3_CARRY: a step in which a ship came or went visits only the ships that came, are awake or are due.
//!
//! One ship more or less in any batch, and the tasks of the last pass are not this pass's: they are laid out anew, and
//! the key stage visited every ship for it, 13,000 of them. But of a sleeper it reads nothing new: its key, its links
//! and its empty command list are those of the last pass, at another place of the table. So a sleeper found in the last
//! pass's map gets its row from there, without a look at the ship.
//!
//! Visited as ever: a ship without a row, one that is awake or whose turn it is, one that is in another batch, and
//! every sleeper with a word of its formation place: the ship that came or went may have changed that place (`asks`).
//!
//! Exact, so no part of the simulation, and no client needs to have it as another has: a ship is carried only where the
//! register would have left it asleep. 0 off (unset); 1 every ship is visited and what would have been carried is
//! compared with its visit (`v3c_wrong`, by kind); 2 on, one such step of `COMPARED` compared. "0/2": client 1's,
//! client 2's.
use core::ffi::CStr;
use core::sync::atomic::{AtomicU32, AtomicU64, Ordering::Relaxed};

use x4::{Cell, Row};

use super::{ASLEEP, BATCHES, ON, ORDER, PASS, Pass, SHIPS, TABLES, UNREAD, VERIFY, place};
use crate::determinism::navigation::path_parallel::{MapView, Task};
use crate::perf::ab::{self, Change};
use crate::perf::pipe_far::lists::{Kept, Linker};

/// The switch.
const SWITCH: &CStr = c"X4MP_V3_CARRY";
/// With value 2 the steps whose number is a multiple of this are compared.
const COMPARED: u64 = 61;

/// What a carried row can have wrong: the key or its class; a leader; a dock's mark; the links; a command of the event
/// sync; the ship would be awake.
#[derive(Clone, Copy)]
pub(crate) enum Wrong {
    /// The key, its class, or none at all.
    Key,
    /// A leader, or a formation.
    Leader,
    /// It is about to dock, or steers.
    Dock,
    /// Its links.
    Links,
    /// Its event sync has something to post.
    Events,
    /// It does not sleep on.
    Awake,
}
/// How many kinds there are.
const KINDS: usize = Wrong::Awake as usize + 1;

/// The switch, read once.
static SWITCHED: AtomicU32 = AtomicU32::new(UNREAD);
/// Passes that carried, and those that compared.
static PASSES: [AtomicU64; 2] = [const { AtomicU64::new(0) }; 2];
/// Ships carried, visited in passes that carried, and compared.
static CARRIED: [AtomicU64; 3] = [const { AtomicU64::new(0) }; 3];
/// Of those compared, the wrong ones by kind.
static WRONG: [AtomicU64; KINDS] = [const { AtomicU64::new(0) }; KINDS];
/// Ships this pass carried.
static NOW: AtomicU32 = AtomicU32::new(0);
/// The ships the tail stage visits (`tail_opens`).
static TAIL: AtomicU32 = AtomicU32::new(0);

/// What this pass of step `tick` does: 0, `VERIFY` or `ON`. `may`: the last pass's rows are known and hold.
pub(super) fn pass_begins(tick: u64, may: bool) -> u32 {
    NOW.store(0, Relaxed);
    let mode = if may && ab::on(Change::V3Carry) { super::read(SWITCH, &SWITCHED) } else { 0 };
    let does = if mode == ON && tick.is_multiple_of(COMPARED) { VERIFY } else { mode };
    if does != 0 {
        PASSES[usize::from(does == VERIFY)].fetch_add(1, Relaxed);
    }
    does
}

/// A sleeper of a pass that carries or compares has its turn after all (the walk's end).
pub(super) fn late() {
    WRONG[Wrong::Awake as usize].fetch_add(1, Relaxed);
}

/// The ships this pass carried (its key stage over). `NOW` is an older pass's in one that the register is not in.
#[inline]
pub(super) fn carried() -> u32 {
    if PASS.get().carry == ON { NOW.load(Relaxed) } else { 0 }
}

/// One thread's view in the key stage.
pub(crate) struct Carrier {
    /// The pass.
    pass: Pass,
    /// The last pass's task of a ship.
    last: MapView,
    /// By batch: X4 may give its ships cheap updates.
    far: [bool; BATCHES],
    /// Ships carried, visited all the same, compared, in this piece of the key stage.
    ships: [u32; 3],
}

impl Carrier {
    /// For one thread; None: this pass carries nobody. `far`: by batch.
    pub(crate) fn capture(far: impl Iterator<Item = bool>) -> Option<Self> {
        let pass = PASS.get();
        if pass.carry == 0 {
            return None;
        }
        let mut by_batch = [false; BATCHES];
        for (slot, far) in by_batch.iter_mut().zip(far) {
            *slot = far;
        }
        Some(Self { pass, last: MapView::capture(), far: by_batch, ships: [0; 3] })
    }

    /// Every ship is visited, and compared.
    #[inline]
    pub(crate) fn compares(&self) -> bool {
        self.pass.carry == VERIFY
    }

    /// The line that says where `agent` was, asked for.
    #[inline]
    pub(crate) fn lines(&self, agent: usize) {
        self.last.prefetch(agent);
    }

    /// The row of task `i` when nobody needs to visit its ship. It is made of the last pass's rows alone: the same
    /// before and after the visits of this one.
    #[inline]
    pub(crate) fn known(&self, i: u32, task: &Task, links: &Linker) -> Option<Kept> {
        if !self.far.get(usize::from(task.batch)).is_some_and(|&far| far) {
            return None;
        }
        let was = self.last.get(task.agent)?;
        let table = &TABLES[usize::from(self.pass.tables[0])];
        let sleeps = place(&table.state, was).load_plain::<u8>() == ASLEEP
            && place(&table.turn, was).load_plain::<u8>() != self.pass.turn
            && place(&table.word, was).load_plain::<u64>() == 0;
        if sleeps { links.kept(i, task, was) } else { None }
    }

    /// Task `i`'s ship sleeps on.
    #[inline]
    pub(crate) fn sleeps_on(&mut self, i: u32) {
        let table = &TABLES[usize::from(self.pass.tables[1])];
        place(&table.state, i).store_plain::<u8>(ASLEEP);
        place(&table.word, i).store_plain::<u64>(0);
        self.ships[0] += 1;
    }

    /// `n` ships were visited.
    #[inline]
    pub(crate) fn visited(&mut self, n: u32) {
        self.ships[1] += n;
    }

    /// Task `i`, which would have been carried, was visited: what its visit found is its row's (`right`, by kind), and
    /// it sleeps on.
    pub(crate) fn compare(&mut self, i: u32, right: [(Wrong, bool); KINDS - 1]) {
        self.ships[2] += 1;
        let table = &TABLES[usize::from(self.pass.tables[1])];
        let sleeps = place(&table.state, i).load_plain::<u8>() == ASLEEP
            && place(&table.word, i).load_plain::<u64>() == 0;
        for (kind, right) in right.into_iter().chain([(Wrong::Awake, sleeps)]) {
            if !right {
                WRONG[kind as usize].fetch_add(1, Relaxed);
            }
        }
    }

    /// The counts of a piece of the key stage, before the piece counts as done: the frame thread reads them then.
    pub(crate) fn done(&mut self) {
        let ships = core::mem::take(&mut self.ships);
        NOW.fetch_add(ships[0], Relaxed);
        for (all, mine) in CARRIED.iter().zip(ships) {
            all.fetch_add(u64::from(mine), Relaxed);
        }
    }
}

/// The pathing thread, before the tail stage of a pass over `ships`: how many it visits. After a carried pass the
/// sleepers are left out, as after a quick one: none of them has another count of path points (`asks`).
pub(crate) fn tail_opens(ships: u32) -> u32 {
    let pass = PASS.get();
    let n = if pass.carry == ON { awake_in_order(pass.tables[1], ships) } else { super::visits(ships) };
    TAIL.store(n, Relaxed);
    n
}

/// The ships it visits (any thread, the stage open).
pub(crate) fn tail_visits() -> u32 {
    TAIL.load(Relaxed)
}

/// Its order, as `super::order`.
pub(crate) fn tail_order() -> Option<x4::Address> {
    let pass = PASS.get();
    (pass.quick || pass.carry == ON).then(|| place(&ORDER, 0))
}

/// The ships that are not asleep, of `ships` in `table`, into `ORDER`. How many.
fn awake_in_order(table: u8, ships: u32) -> u32 {
    let state: &Cell<[u8; SHIPS]> = &TABLES[usize::from(table)].state;
    let mut n = 0u32;
    for i in 0..ships {
        place(&ORDER, n).store_plain::<u32>(i);
        n += u32::from(place(state, i).load_plain::<u8>() != ASLEEP);
    }
    n
}

/// The status row's fields (none while the switch is off): the passes that carried and that compared, the ships
/// carried, visited beside them, compared, and wrong by kind (`Wrong`).
pub(super) fn fields(row: &mut Row<'_>) {
    let mode = super::read(SWITCH, &SWITCHED);
    if mode == 0 {
        return;
    }
    row.uint("v3c", mode);
    for (name, count) in ["v3c_passes", "v3c_compared_passes", "v3c_ships", "v3c_visited", "v3c_compared"]
        .into_iter()
        .zip(PASSES.iter().chain(&CARRIED))
    {
        row.u64(name, count.load(Relaxed));
    }
    row.u64("v3c_wrong", WRONG.iter().map(|n| n.load(Relaxed)).sum());
    row.key("v3c_wrong_by");
    for (i, n) in WRONG.iter().enumerate() {
        if i != 0 {
            row.append_text(":");
        }
        row.append_u64(n.load(Relaxed));
    }
}

#[cfg(test)]
mod tests {
    extern crate std;
    use std::vec::Vec;

    use super::super::AWAKE;
    use super::*;

    /// The tail visits whoever is not asleep, in the tasks' order.
    #[test]
    fn the_tail_visits_the_awake() {
        let at = |i: u32| place(&TABLES[1].state, i);
        let _alone = super::super::tests::lock();
        for i in 0..500 {
            at(i).store_plain::<u8>(if i % 7 == 3 { AWAKE } else { ASLEEP });
        }
        let n = awake_in_order(1, 500);
        let order: Vec<u32> = (0..n).map(|s| place(&ORDER, s).load_plain::<u32>()).collect();
        assert_eq!(order, (0..500).filter(|i| i % 7 == 3).collect::<Vec<u32>>());
    }
}
