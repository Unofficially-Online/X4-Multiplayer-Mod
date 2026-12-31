//! What a crossing does not carry comes out later. A ship that leaves a sector with an owner is put on every PC as its owner
//! has it, and the row SECTOR_OWNER_CROSSED says that it was the same in that step. MEASURED (t81-third4, 0481): a freighter
//! that was the same then had come one last bit further along a highway on one PC 183 steps later, and no row said since when,
//! or what else of it was otherwise.
//! So in the log of a test (check=true) every ship that has crossed is read again some steps later, on every PC in the same
//! step, in every part of the rows about sectors (`equal`): a line `>` and its key, the steps since it crossed, two bits of
//! each part, and one number of them all. The first such line that is not the same on two PCs names the ship, about when it
//! was, and in which part. Nothing is done about it. Three ships a step at most, some 0.6 ms each: with one a ship of a busy
//! save came to its first reading 232 steps behind its crossing (MEASURED, m82c-late: 330 ships in 1,800 steps).
//! Beside it are a line of its formation (`formed`) and one of what its people did since (`ran`).
//! Left out: a ship that is in a sector with an owner by then, for there each PC has it elsewhere.
use core::sync::atomic::{AtomicUsize, Ordering::Relaxed};

use x4::data::component;
use x4::{Address, Cell, gate};

use super::{asks, equal, formed, leave, local, owner_now, ran, whole_words};

/// Ships that are read at most: a new one takes the place of the oldest.
pub(super) const KEPT_MAX: usize = 256;
/// Ships that are read in one step at most.
const A_STEP: usize = 3;
/// So many steps after its crossing a ship is read, or as soon as those before it have been.
const READ_AFTER: [u64; 5] = [8, 40, 80, 130, 200];

/// A ship that has crossed.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Crossed {
    /// Its key,
    pub(super) key: u64,
    /// the step,
    pub(super) at: u64,
    /// and how often it was read since.
    pub(super) read: usize,
}

impl Crossed {
    /// The step it is to be read in next; None: it is no longer.
    pub(super) fn due(&self) -> Option<u64> {
        READ_AFTER.get(self.read).filter(|_| self.key != 0).map(|after| self.at + after)
    }
}

/// They.
static KEPT: [Cell<Crossed>; KEPT_MAX] = [const { Cell::new(Crossed { key: 0, at: 0, read: 0 }) }; KEPT_MAX];
/// How many there were.
static COUNT: AtomicUsize = AtomicUsize::new(0);

/// Another session begins.
pub(super) fn forget() {
    KEPT.iter().for_each(|own| own.set(Crossed::default()));
    COUNT.store(0, Relaxed);
}

/// Every PC in the same step: the ship `key` has crossed.
pub(super) fn crossed(key: u64) {
    whole_words::crossed(key);
    if !asks::wanted() {
        return;
    }
    KEPT.iter().filter(|own| own.get().key == key).for_each(|own| own.set(Crossed::default()));
    let place = COUNT.fetch_add(1, Relaxed) % KEPT_MAX;
    KEPT[place].set(Crossed { key, at: gate::tick(), read: 0 });
    ran::begin(place);
}

/// Some ship has crossed in this session, and the log wants to know of it.
pub(super) fn has_some() -> bool {
    COUNT.load(Relaxed) != 0
}

/// The place of the ship `key` among those that are to be read, and the steps since it crossed.
pub(super) fn place_of(key: u64) -> Option<(usize, u32)> {
    let place = KEPT.iter().position(|own| own.get().key == key && own.get().due().is_some())?;
    Some((place, steps_at(place)))
}

/// The steps since the ship at `place` crossed.
pub(super) fn steps_at(place: usize) -> u32 {
    (gate::tick() - KEPT[place].get().at) as u32
}

/// The runtime ID of the ship at `place`; 0: it is not to be read, or in a sector with an owner now.
pub(super) fn runtime_at(place: usize) -> u64 {
    let own = Some(KEPT[place].get()).filter(|own| own.due().is_some());
    own.and_then(|own| open(own.key)).map_or(0, runtime_of)
}

/// The ship `key`, when it is in a sector nobody owns.
fn open(key: u64) -> Option<Address> {
    leave::here(key).filter(|ship| owner_now(local::sector_key(ship.value())) == 0)
}

/// Its runtime ID.
fn runtime_of(ship: Address) -> u64 {
    ship.offset(component::RUNTIME_ID.offset).load_plain::<u64>()
}

/// Which of `all` is read in step `tick`: the one that is due longest, the same on every PC.
pub(super) fn next(all: &[Cell<Crossed>], tick: u64) -> Option<usize> {
    let due =
        all.iter().enumerate().filter_map(|(place, own)| Some((own.get().due()?, own.get().key, place)));
    due.filter(|&(due, ..)| due <= tick).min().map(|(.., place)| place)
}

/// Every PC after step `tick`.
pub(super) fn go(tick: u64) {
    if asks::wanted() {
        (0..A_STEP).map_while(|_| next(&KEPT, tick)).for_each(|place| read(place, tick));
    }
}

/// The ship at `place` of `KEPT` is read after step `tick`.
fn read(place: usize, tick: u64) {
    let own = KEPT[place].get();
    KEPT[place].set(Crossed { read: own.read + 1, ..own });
    let Some(runtime) = open(own.key).map(runtime_of) else { return };
    if let Some((sum, parts)) = equal::number_of(runtime, tick) {
        asks::of_ship(b'>', own.key, (tick - own.at) as u32, parts, sum.into());
    }
    formed::read(runtime, own.key, (tick - own.at) as u32);
    ran::read(place, own.key);
}
