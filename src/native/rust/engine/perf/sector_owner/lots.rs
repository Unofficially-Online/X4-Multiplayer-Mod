//! Records that wait go together. What a player tells in a step has some 240 bytes, for his own input and for all his
//! records; with a fight beside him two records a step were left of it, 372 waited, the last of them for 163 steps
//! (measured 25 Dec, two PCs), and nobody had a turn while the line held who owns what. So once more wait than a few
//! messages take, the next of them go as one piece beside the messages (`pieces`), a lot, and a message only names it when
//! every PC has it. They keep their places in the line: every PC does them there, one after the other, as if the message
//! had held them. Each PC has its own measure, for it only says in which step a record comes, and that is one for all.
//! A lot is of no use while nothing can name it: a player under fire tells seven hits a step, they fill the message, and
//! none of his 374 records went for 140 steps (measured 25 Dec). So once the oldest has waited a while the hits leave it
//! its room (`records::room_wanted`): that is one hit less in that step, which goes in the next, and a whole lot more.
//! Goal: no record waits longer than a piece takes, however much an owner tells.
use core::ffi::CStr;
use core::sync::atomic::{AtomicU64, AtomicUsize, Ordering::Relaxed};

use x4::{Cell, Row};

use super::records::{
    AGAIN, EQUAL, HANDED, LISTS, MEND, NEWS, NUMBERS, PEOPLE, PIECE, QUICK, Record, SAVED, SUMS, TAKEN, TURN,
};
use super::turns;

/// So many records wait before a lot is made; more go in it, when they are there (`load`). Unset: 32; 0: none is made.
const SWITCH: &CStr = c"X4MP_SECTOR_LOT";
/// So many steps the oldest record waits before the player's own hits leave it room in the message, when a lot waits with it:
/// one hit less in that step lets some forty records go. `ALONE` times as many when there are only single ones, for a record
/// is not worth a hit. Unset: 10; 0: never.
const ROOM_SWITCH: &CStr = c"X4MP_SECTOR_ROOM";
/// See there.
const ALONE: u64 = 3;
/// The most that go in one, whatever they weigh. MEASURED in q89-first: 82 of 100 records are parts of news before the last,
/// and with a fight in two of its sectors a PC told 45 records a step; with 64 of any kind in a lot 1,586 waited, 28 steps in
/// the middle.
pub(super) const MOST: usize = 192;
/// So many times as many as wait before one is made. With one lot of 32 a step nothing would be left for a busy PC: MEASURED
/// in jump-88, an owner told 31 records a step until 2,000 waited, and what happened far away found no room in 1,324 of
/// 1,900 steps.
const DEEP: usize = 2;
/// Fewer are not worth a piece.
pub(super) const FEWEST: usize = 8;
/// Lots of this PC on their way at most. A lot is made in each step and one is done in each, so there must be as many as the
/// steps one takes to every PC and back. With 4 of them 32 went in 60 steps, some 15 records a step, while an owner told 14:
/// up to 2,000 waited, 154 steps at most, and what happened far away was heard after 66 steps in the middle (MEASURED,
/// q88-first).
const OPEN: usize = 16;
/// Bytes of a lot at most.
pub(super) const BYTES: usize = 1 + MOST * (2 + NUMBERS * 10);

/// What a record of `kind` counts for in a lot, by how long it takes a PC to do it; None: it goes in none, for it is a
/// step's work alone. A part of news before the last is only laid aside: that costs nothing. The last one hands the event to
/// its scripts, 0.5 ms in the middle (MEASURED in q89-first).
pub(super) const fn weight(kind: u8) -> Option<usize> {
    match kind {
        TURN | PEOPLE | HANDED | SAVED => None,
        PIECE | AGAIN => Some(24),
        SUMS | TAKEN | EQUAL | MEND | QUICK | LISTS => Some(8),
        part if part == NEWS[0] => Some(0),
        last if last == NEWS[1] => Some(4),
        _ => Some(1),
    }
}

/// The `weight` of one lot, at most, when `wait` records wait before one is made.
pub(super) const fn load(wait: usize) -> usize {
    wait * DEEP
}

/// A lot, in its place in the line.
#[derive(Clone, Copy)]
pub(super) struct Lot {
    /// The record that names its piece.
    pub(super) name: Record,
    /// Records before it, after the lot before, that go one by one.
    pub(super) ahead: usize,
    /// Its records.
    pub(super) many: usize,
}

/// The lots of a line, in their order.
pub(super) struct Lots {
    /// They.
    all: [Cell<Option<Lot>>; OPEN],
    /// How many.
    count: AtomicUsize,
}

impl Lots {
    /// None.
    pub(super) const fn new() -> Self {
        Self { all: [const { Cell::new(None) }; OPEN], count: AtomicUsize::new(0) }
    }

    /// The next one.
    pub(super) fn first(&self) -> Option<Lot> {
        self.all[0].get()
    }

    /// No other may go now.
    pub(super) fn is_full(&self) -> bool {
        self.count.load(Relaxed) == OPEN
    }

    /// The places they take in the line, with all before the last of them.
    pub(super) fn records(&self) -> usize {
        self.all.iter().filter_map(Cell::get).map(|lot| lot.ahead + lot.many).sum()
    }

    /// Another one behind them, if there is room.
    pub(super) fn add(&self, lot: Lot) {
        let count = self.count.load(Relaxed);
        if let Some(place) = self.all.get(count) {
            place.set(Some(lot));
            self.count.store(count + 1, Relaxed);
        }
    }

    /// One of the records before the first has gone.
    pub(super) fn one_went(&self) {
        if let Some(lot) = self.first() {
            self.all[0].set(Some(Lot { ahead: lot.ahead.saturating_sub(1), ..lot }));
        }
    }

    /// The first has gone.
    pub(super) fn went(&self) {
        for (place, next) in self.all.iter().zip(self.all.iter().skip(1)) {
            place.set(next.get());
        }
        self.all[OPEN - 1].set(None);
        self.count.store(self.count.load(Relaxed).saturating_sub(1), Relaxed);
    }

    /// None any longer.
    pub(super) fn clear(&self) {
        self.all.iter().for_each(|place| place.set(None));
        self.count.store(0, Relaxed);
    }
}

/// See `SWITCH`.
static SIZE: AtomicUsize = AtomicUsize::new(0);
/// See `ROOM_SWITCH`.
static PATIENCE: AtomicU64 = AtomicU64::new(0);
/// Steps the hits had to leave it room.
static MADE_ROOM: AtomicU64 = AtomicU64::new(0);
/// Lots of this PC,
static SENT: AtomicU64 = AtomicU64::new(0);
/// the records in them,
static RECORDS: AtomicU64 = AtomicU64::new(0);
/// and the lots of all PCs that were done.
static DONE: AtomicU64 = AtomicU64::new(0);

/// How many go together, 0: none.
pub(super) fn size() -> usize {
    SIZE.load(Relaxed)
}

/// Another session begins.
pub(super) fn forget() {
    SIZE.store(turns::number(SWITCH).map_or(32, |own| (MOST / DEEP).min(own as usize)), Relaxed);
    PATIENCE.store(turns::number(ROOM_SWITCH).unwrap_or(10), Relaxed);
}

/// A record that waits `steps` steps has waited long enough: the hits leave it room.
pub(super) fn is_too_long(steps: u64, with_lot: bool) -> bool {
    let is = waits_too_long(PATIENCE.load(Relaxed), steps, with_lot);
    MADE_ROOM.fetch_add(u64::from(is), Relaxed);
    is
}

/// `steps` are too long for the oldest record where a lot waits `most` at most (`with_lot`); 0: none are.
pub(super) const fn waits_too_long(most: u64, steps: u64, with_lot: bool) -> bool {
    most > 0 && steps >= if with_lot { most } else { ALONE * most }
}

/// A lot of `many` records goes, 0: none does.
pub(super) fn count_sent(many: usize) {
    SENT.fetch_add(u64::from(many > 0), Relaxed);
    RECORDS.fetch_add(many as u64, Relaxed);
}

/// Somebody's lot is done.
pub(super) fn count_done() {
    DONE.fetch_add(1, Relaxed);
}

/// The part of the BACKGROUND row.
pub(super) fn fields(row: &mut Row<'_>) {
    row.u64("sown_lot_sent", SENT.load(Relaxed));
    row.u64("sown_lot_records", RECORDS.load(Relaxed));
    row.u64("sown_lot_done", DONE.load(Relaxed));
    row.u64("sown_lot_room", MADE_ROOM.load(Relaxed));
}
