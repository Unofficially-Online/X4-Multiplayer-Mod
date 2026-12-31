//! WHICH SHIP WORKED OUT WHAT IT CAN DO, IN WHICH STEP, AND WHAT CAME OUT, for the log of a test. A look says that a ship is
//! otherwise in these parameters, and no row says why: MEASURED (gate27-df), one that came out of travel was so in all eight
//! rounds, alike in all it flies by at each put, and its sector opened loud; in gate27-ap one was alike in the last look and
//! otherwise 50 steps later, when the sector opened, in these, in its engines and in its autopilot.
//! So while a sector that was handed over is not open, and for the 40 steps behind (`sums::is_watched`), a test's log has a
//! line for each step in which ships there worked it out: `M`, the sector's key, and each ship with 16 bits of what came out: 6 of
//! its speeds and turns, 5 of the rest of it, 5 of what stands behind (how far it takes to stop, whether it boosts or travels).
//! A ship that was spared (`able`) stands there with `SPARED`. Two PCs that work it out in the same steps and get another number
//! go by something nobody tells; a line on one PC alone says that a step is not the same.
//! In every 64th step the line has the ships of the sectors that are everybody's too: X4 writes these numbers for each ship whose
//! body moves (0xbfb00), so one that is there on one PC alone has a body that sleeps on the other, or none (`older`).
//! IT CHANGES NOTHING, and without the log it is one number that is read each time.
use core::sync::atomic::{AtomicU64, AtomicUsize, Ordering::Relaxed};

use x4::c::slice_mut;
use x4::data::{component, navigation_controller, sector};
use x4::{Address, Cell, gate, image, lockstep, registry};

use super::{Decides, PLAN, asks, decides, equal, kept, leave, paused, sums};

/// The letter of these lines.
const LETTER: u8 = b'M';
/// Ships of one step at most; what comes behind is not in the log.
const MAX: usize = 1 << 10;
/// Every so many steps the sectors that are everybody's are in the lines, too.
const ALL_EVERY: u64 = 64;
/// The number of a ship X4 was not asked to work out.
const SPARED: u16 = 0xffff;

/// The ships of this step by their runtime IDs, in the order they came: any thread of the step writes here,
static SHIPS: [AtomicU64; MAX] = [const { AtomicU64::new(0) }; MAX];
/// what came out for each,
static NUMBERS: [AtomicU64; MAX] = [const { AtomicU64::new(0) }; MAX];
/// and how many.
static COUNT: AtomicUsize = AtomicUsize::new(0);
/// A sector's key, a ship's in it, and its number.
type Found = (u64, u64, u64);
/// Those of the watched sectors, in rising order.
static FOUND: [Cell<Found>; MAX] = [const { Cell::new((0, 0, 0)) }; MAX];

/// Any thread of the step: X4 worked out what the ship of the live `controller` can do, or `is_spared`.
pub(crate) fn seen(controller: Address, is_spared: bool) {
    if !asks::wanted() {
        return;
    }
    let [ship, agent] = [navigation_controller::OWNER, navigation_controller::AGENT]
        .map(|at| controller.offset(at).load_plain::<Address>());
    if ship.is_null() || agent.is_null() {
        return;
    }
    let at = COUNT.fetch_add(1, Relaxed);
    if let Some((to, number)) = SHIPS.get(at).zip(NUMBERS.get(at)) {
        number.store(if is_spared { SPARED } else { number_of(kept::pieces(agent)) }.into(), Relaxed);
        to.store(ship.offset(component::RUNTIME_ID.offset).load_plain::<u64>(), Relaxed);
    }
}

/// 16 bits of the three `pieces`: 6 of the first, the highest, and 5 of each of the others.
pub(super) fn number_of(pieces: [u64; 3]) -> u16 {
    let [speeds, rest, behind] = pieces;
    let bits = |piece: u64, count: u32| (lockstep::mix(piece) >> (u64::BITS - count)) as u16;
    bits(speeds, 6) << 10 | bits(rest, 5) << 5 | bits(behind, 5)
}

/// Every PC after a step of a test, before its lines are taken: those of the ships in sectors that are watched.
pub(super) fn tells() {
    let count = COUNT.swap(0, Relaxed).min(MAX);
    let sectors = sector::global::VTABLE.rva;
    if count == 0 || !asks::wanted() || !image::mapped(sectors) {
        return;
    }
    let sectors = image::address(sectors).value();
    let id = |own: Address| own.offset(component::RUNTIME_ID.offset).load_plain::<u64>();
    let sector_of = |runtime: u64| {
        let sector = paused::sector_of(registry::find(runtime).map(Address::of)?, sectors);
        (sector != 0).then(|| leave::key_of(id(Address::new(sector)))).flatten()
    };
    let is_watched = |place: usize| equal::is_standing(place) || sums::is_watched(place);
    let has_all = gate::tick().is_multiple_of(ALL_EVERY);
    let is_in = |&key: &u64| {
        PLAN.place_of(key).is_some_and(is_watched) || has_all && decides(key) == Decides::Everyone
    };
    let mut found = 0;
    for (runtime, number) in
        SHIPS[..count].iter().zip(&NUMBERS).map(|own| (own.0.load(Relaxed), own.1.load(Relaxed)))
    {
        let sector = sector_of(runtime).filter(is_in);
        if let Some((sector, ship)) = sector.zip(leave::key_of(runtime)) {
            FOUND[found].set((sector, ship, number));
            found += 1;
        }
    }
    // By their keys: the threads of a step come in any order.
    let found = slice_mut(FOUND.as_ptr().cast::<Found>().cast_mut(), found);
    found.sort_unstable();
    for theirs in found.chunk_by(|one, next| one.0 == next.0) {
        asks::of_things(LETTER, theirs[0].0, |write| {
            theirs.iter().for_each(|&(_, ship, number)| write(ship, number))
        });
    }
}

/// Another session begins.
pub(super) fn forget() {
    COUNT.store(0, Relaxed);
}
