//! Is a sector the same on two PCs when it is handed over? Its owner and one of the others read all of it after its last
//! turn and compare. At once that took 165 to 170 ms of a step for the largest sector (22,437 objects, MEASURED in 0468's
//! games), on both, whenever a player came near. So they do it in portions.
//! The sector is not quite at rest meanwhile: nobody moves it, and X4's pathing pass leaves its ships alone (`paused`; before,
//! it wrote into what steers them, on every PC for itself), but an event may still reach it. So both PCs must read the same
//! object in the same step. Every PC notes each such turn, in the same step, with the number of the
//! sector's objects; from that alone follows what is read in which step, in one line for all sectors. Whoever it is about
//! does it, the others only count along.
//! A step does so many objects, more when many wait: when all sectors go at one time, for somebody who joins, the players
//! wait anyway.
//! When all is read the owner tells its numbers, and the other one answers with what it has otherwise (`checks`).
//! Not covered: with three or more players only one of the others is asked. And what X4 makes of the sector after an object
//! was read.
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use x4::{Cell, Row, os};

use super::awaited;
use super::checks::{self, PARTS};
use super::pieces::{self, us_since};
use super::records::{self, Numbers};
use super::turns::Doors;
use super::values::Reader;
use super::{PLAN, owner_now, travel};
use crate::determinism::attention::view_points::{self, PLAYERS_MAX};

/// `pieces::MORE` of a sector's last turn before a hand-over.
pub(super) const LAST: u64 = 4;
/// In `pieces::PART` of a record with the owner's numbers, above the slot that is to answer.
const ITS_NUMBERS: u64 = 1 << 8;
/// Objects read in a step,
pub(super) const EACH: u32 = 512;
/// or so many that what waits is read in about as many steps, when that is more.
const SOON: u32 = 64;
/// Objects listed at once: as long as reading an eighth of them.
pub(super) const LISTED: u32 = 4_096;
/// Sectors that wait at most: as many as all PCs hand over at one time.
const LOOKS: usize = PLAYERS_MAX * travel::SIDE_BY_SIDE;

/// A sector two PCs look at.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) struct Look {
    /// Its key,
    pub(super) key: u64,
    /// the slot of its owner,
    pub(super) owner: u32,
    /// that of the other one,
    pub(super) asked: u32,
    /// the turn it is about (`checks::name_of`),
    pub(super) name: u64,
    /// how many objects it has,
    pub(super) objects: u32,
    /// and that a player waits for it (`awaited`).
    pub(super) is_quick: bool,
}

/// What is done of one at once.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Work {
    /// Some of its objects are listed:
    List {
        /// the first ones,
        first: bool,
        /// or the last ones.
        last: bool,
    },
    /// Some of what is listed is read:
    Read {
        /// this portion
        part: u32,
        /// of so many.
        of: u32,
    },
    /// Both have read it.
    End,
}

/// The sectors that wait, the first one first: the same on every PC in every step.
pub(super) struct Line<const N: usize> {
    /// See `Line`.
    looks: [Cell<Option<Look>>; N],
    /// What was done of the first one,
    at: Cell<u32>,
    /// and in how many portions it is read.
    of: Cell<u32>,
}

impl<const N: usize> Line<N> {
    /// None waits.
    pub(super) const fn new() -> Self {
        Self { looks: [const { Cell::new(None) }; N], at: Cell::new(0), of: Cell::new(1) }
    }

    /// `look` waits from now on; an older one at the same sector is over. False: there is no room.
    pub(super) fn add(&self, look: Look) -> bool {
        self.keep(|old| old.key != look.key);
        let free = self.looks.iter().find(|own| own.get().is_none());
        free.inspect(|own| own.set(Some(look))).is_some()
    }

    /// Those that `stays` says no to are over.
    pub(super) fn keep(&self, stays: impl Fn(&Look) -> bool) {
        if self.looks[0].get().is_some_and(|first| !stays(&first)) {
            self.at.set(0);
        }
        let mut kept = 0;
        for own in &self.looks {
            if let Some(look) = own.get().filter(&stays) {
                own.set(None);
                self.looks[kept].set(Some(look));
                kept += 1;
            } else {
                own.set(None);
            }
        }
    }

    /// So many objects are read in a step now.
    pub(super) fn budget(&self) -> u32 {
        let looks = || self.looks.iter().map_while(Cell::get);
        let waiting: u32 = looks().map(|look| look.objects).sum();
        let each = if looks().any(|look| look.is_quick) { awaited::LOOKS } else { EACH };
        each.max(waiting / SOON)
    }

    /// The next thing to do in a step that reads `budget` objects, for which sector, and as how many objects it counts.
    pub(super) fn next(&self, budget: u32) -> Option<(Look, Work, u32)> {
        let look = self.looks[0].get()?;
        let (at, lists) = (self.at.get(), look.objects / LISTED + 1);
        if at == 0 {
            self.of.set(look.objects.div_ceil(budget.max(1)).max(1));
        }
        let of = self.of.get();
        self.at.set(at + 1);
        let (work, cost) = if at < lists {
            (Work::List { first: at == 0, last: at + 1 == lists }, look.objects / lists / 8)
        } else if at < lists + of {
            (Work::Read { part: at - lists, of }, look.objects / of)
        } else {
            self.keep(|own| own.key != look.key);
            (Work::End, look.objects / 16)
        };
        Some((look, work, cost + 1))
    }
}

/// See `Line`.
static LINE: Line<LOOKS> = Line::new();
/// Sectors this PC looked at,
static LOOKED: AtomicU64 = AtomicU64::new(0);
/// those of them it could not read,
static UNREAD: AtomicU64 = AtomicU64::new(0);
/// the most steps one took from its turn on, for its owner,
static STEPS_MAX: AtomicU64 = AtomicU64::new(0);
/// and the most microseconds of a step.
static MAX_US: AtomicU64 = AtomicU64::new(0);

/// Another session begins.
pub(super) fn forget() {
    LINE.keep(|_| false);
}

/// Every PC, in the step of a sector's last turn: two of them look at it. False: too many wait.
pub(super) fn add(look: Look) -> bool {
    LINE.add(look)
}

/// Every PC after step `tick`: what this step does of the line.
pub(super) fn go(doors: &Doors, tick: u64) {
    LINE.keep(|look| owner_now(look.key) == look.owner);
    let (from, slot, budget) = (os::performance_counter(), view_points::local_slot_now(), LINE.budget());
    let (mut spent, mut worked) = (0, false);
    while spent < budget
        && let Some((look, work, cost)) = LINE.next(budget)
    {
        spent += cost;
        if slot == look.owner || slot == look.asked {
            worked = true;
            work_on(doors, tick, &look, work, slot == look.owner);
        }
    }
    if worked {
        MAX_US.fetch_max(us_since(from), Relaxed);
    }
}

/// This PC, the sector's owner or the one that is asked, does `work` at `look`. When something fails all that follows does.
fn work_on(doors: &Doors, tick: u64, look: &Look, work: Work, is_owner: bool) {
    match work {
        Work::List { first, last } => {
            let most = if last { u32::MAX } else { LISTED };
            if first {
                (doors.look)(look.key, most)
            } else {
                (doors.look_list)(most)
            };
        }
        Work::Read { part, of } => {
            (doors.look_read)(tick, part, of);
        }
        Work::End => {
            let is_read = (doors.look_end)() >= 0;
            LOOKED.fetch_add(1, Relaxed);
            UNREAD.fetch_add((!is_read).into(), Relaxed);
            let place = PLAN.place_of(look.key).filter(|&place| checks::waits_for(place, look.name));
            if let Some(place) = place.filter(|_| is_owner) {
                STEPS_MAX.fetch_max(checks::steps_since(place), Relaxed);
                if is_read && tell(doors, tick, look) {
                    checks::is_here(place)
                } else {
                    checks::failed(place)
                }
            }
        }
    }
}

/// The owner tells the other one its numbers. False: it could not.
fn tell(doors: &Doors, tick: u64, look: &Look) -> bool {
    let about = [look.key, look.name, ITS_NUMBERS | u64::from(look.asked)];
    let bytes = pieces::post_part(records::SUMS, tick, about, |room| {
        let mut parts = [0u64; PARTS];
        if (doors.look_tell)(look.key, parts.as_mut_ptr()) < 0 {
            return None;
        }
        let room = room.get_mut(..size_of_val(&parts))?;
        for (bytes, part) in room.chunks_exact_mut(size_of::<u64>()).zip(parts) {
            bytes.copy_from_slice(&part.to_le_bytes());
        }
        Some(room.len())
    });
    bytes.is_some()
}

/// A record with sums has an owner's numbers.
pub(super) const fn is_told(numbers: &Numbers) -> bool {
    numbers[pieces::PART] & ITS_NUMBERS != 0
}

/// Every PC: `slot`, the owner of the sector `key`, told its numbers. The one that is asked answers.
pub(super) fn answer(doors: &Doors, slot: u32, key: u64, numbers: &Numbers) {
    if numbers[pieces::PART] != ITS_NUMBERS | u64::from(view_points::local_slot_now()) {
        return;
    }
    let mut parts = [0u64; PARTS];
    if let Some(told) = pieces::fetch(slot, numbers) {
        let mut from = Reader(told);
        parts.iter_mut().for_each(|part| *part = from.long().unwrap_or(0));
    }
    (doors.look_answer)(key, parts.as_ptr());
    checks::answer(doors, slot, key, checks::answers(numbers));
}

/// The part of the BACKGROUND row.
pub(super) fn fields(row: &mut Row<'_>) {
    row.u64("sown_pf_looks", LOOKED.load(Relaxed));
    row.u64("sown_pf_unread", UNREAD.load(Relaxed));
    row.u64("sown_pf_steps", STEPS_MAX.load(Relaxed));
    row.u64("sown_pf_us_max", MAX_US.load(Relaxed));
}
