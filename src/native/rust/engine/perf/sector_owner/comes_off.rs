//! WHERE A SHIP COMES ONTO A HIGHWAY AND OFF IT, in the sectors that have opened, for the log of a test. Nothing is done about it.
//! MEASURED why (row 122, lays66-near, 0566): two small ships came off a highway some millimetres apart on two PCs, 1,580 steps
//! behind the opening of its sector, all of it along the way they flew. Whether they were so on the highway already, since when,
//! and whether that was their place or the frame's stood in no row.
//! In the log of a test (check=true) every PC looks behind each step who is on the highways of the sectors that have opened, as long
//! as nobody owns them, and tells who was not there in the step before, and who no longer is.
//!
//! THE LINE `h` has the ship's key; then the highway's with `/1`, it came on or was there at the first look, or `/2`, it came off;
//! then where it lay in the last look on the highway, as the bits of four numbers, two and two: beside the middle and above it
//! (`/3`), and how far ahead of the highway's frame, with where on the way that frame lay (`/4`). For one that came off and is
//! still there, where it is in the sector now: x and y (`/5`), z (`/6`). All of it is the same on every PC, but for the order.
//! In `PERF_SINCE`: `sown_rs_on` and `sown_rs_off`, how often each was, and `sown_rs_sum`, made of all of it, are the same on every
//! PC with such a log. `sown_rs_full`, highways and ships there was no room for, must be 0.
use core::sync::atomic::{AtomicU64, AtomicUsize, Ordering::Relaxed};

use x4::data::highway;
use x4::{Address, Cell, Row, lockstep, registry};

use super::events::count;
use super::{Decides, asks, attention, built, decides, leave, local, opened, pilot, share};
use crate::perf::pipe_path;

/// The letter of the lines.
const LETTER: u8 = b'h';
/// Highways that are looked at, at most,
const ROADS: usize = 128;
/// and ships on them.
const SHIPS: usize = 512;

/// A ship on a highway.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Rider {
    /// This PC's number of the highway
    pub(super) road: u64,
    /// and of the ship;
    pub(super) ship: u64,
    /// beside the middle, above it, ahead of the frame, and where that lies: the bits of each.
    pub(super) at: [u32; 4],
}

/// The highways that are looked at: the key of the sector each is in, and this PC's number of it;
static WATCHED: [Cell<(u64, u64, usize)>; ROADS] = [const { Cell::new((0, 0, 0)) }; ROADS];
/// how many.
static MANY: AtomicUsize = AtomicUsize::new(0);
/// Who was on them in the last look, and who is now, by turns;
static THERE: [[Cell<Rider>; SHIPS]; 2] =
    [const { [const { Cell::new(Rider { road: 0, ship: 0, at: [0; 4] }) }; SHIPS] }; 2];
/// how many,
static USED: [AtomicUsize; 2] = [const { AtomicUsize::new(0) }; 2];
/// and which of the two is the last one.
static LAST: AtomicUsize = AtomicUsize::new(0);

/// Ships that came on,
static ON: AtomicU64 = AtomicU64::new(0);
/// and off,
static OFF: AtomicU64 = AtomicU64::new(0);
/// and one number of all of it.
static SUM: AtomicU64 = AtomicU64::new(0);
/// There was no room; must be none.
static FULL: AtomicU64 = AtomicU64::new(0);

/// Another session begins.
pub(super) fn forget() {
    MANY.store(0, Relaxed);
    USED.iter().for_each(|own| own.store(0, Relaxed));
    [&ON, &OFF, &SUM, &FULL].into_iter().for_each(|own| own.store(0, Relaxed));
}

/// The part of the `PERF_SINCE` row.
pub(super) fn fields(row: &mut Row<'_>) {
    row.u64("sown_rs_on", ON.load(Relaxed)).u64("sown_rs_off", OFF.load(Relaxed));
    row.hex_u64("sown_rs_sum", SUM.load(Relaxed)).u64("sown_rs_full", FULL.load(Relaxed));
}

/// The highways that are looked at.
fn watched() -> &'static [Cell<(u64, u64, usize)>] {
    &WATCHED[..MANY.load(Relaxed)]
}

/// Who was on them in one of the two looks.
fn there(which: usize) -> &'static [Cell<Rider>] {
    &THERE[which][..USED[which].load(Relaxed)]
}

/// Every PC in the same step: the sector `sector` is nobody's from now on, and `roads` are the live highways in it.
pub(super) fn opens(sector: u64, roads: impl Iterator<Item = Address>) {
    MANY.store(opened::drops(watched(), |own| own.0 == sector), Relaxed);
    for road in roads.filter(|_| asks::wanted()) {
        let used = MANY.load(Relaxed);
        match WATCHED.get(used) {
            Some(place) => {
                place.set((sector, attention::runtime_of(road), 0));
                MANY.store(used + 1, Relaxed);
            }
            None => count(&FULL),
        }
    }
}

/// The ships on the live highway `road`. X4 has them under its scene while a player rides there.
fn on(road: Address) -> impl Iterator<Item = Address> {
    let scene = road.offset(highway::SCENE).load_plain::<Address>();
    let ships = [road, scene].into_iter().filter(|own| !own.is_null()).flat_map(built::children);
    ships.filter(|&own| pilot::is_ship(own))
}

/// Those of `these` that are not among `those`: another ship, or on another highway.
pub(super) fn only_in<'a>(these: &'a [Cell<Rider>], those: &'a [Cell<Rider>]) -> impl Iterator<Item = Rider> + 'a {
    let is_there = |own: Rider| those.iter().any(|other| (other.get().road, other.get().ship) == (own.road, own.ship));
    these.iter().map(Cell::get).filter(move |&own| !is_there(own))
}

/// Two numbers of a line as one, the first in front.
pub(super) const fn pair(first: u32, second: u32) -> u64 {
    (first as u64) << 32 | second as u64
}

/// Every PC, behind each step.
pub(super) fn go() {
    if !asks::wanted() {
        forget();
        return;
    }
    // With an owner again each PC has them elsewhere.
    MANY.store(opened::drops(watched(), |own| decides(own.0) != Decides::Everyone), Relaxed);
    let last = LAST.load(Relaxed);
    let now = 1 - last;
    if watched().is_empty() && there(last).is_empty() {
        return;
    }
    pipe_path::before_lock(); // a pass at work goes over what ships hang on
    USED[now].store(0, Relaxed);
    for (_, number, _) in watched().iter().map(Cell::get) {
        let Some(road) = registry::find(number).map(Address::of) else { continue };
        let lies = road.offset(highway::SPLINE_PARAMETER).load_plain::<u32>();
        for ship in on(road) {
            let used = USED[now].load(Relaxed);
            let Some(place) = THERE[now].get(used) else {
                count(&FULL);
                break;
            };
            let [beside, above, ahead] = share::place_in(ship, road).unwrap_or([f32::MAX; 3]).map(f32::to_bits);
            place.set(Rider { road: number, ship: attention::runtime_of(ship), at: [beside, above, ahead, lies] });
            USED[now].store(used + 1, Relaxed);
        }
    }
    only_in(there(now), there(last)).for_each(|own| tell(own, true));
    let is_watched = |own: &Rider| watched().iter().any(|road| road.get().1 == own.road);
    only_in(there(last), there(now)).filter(is_watched).for_each(|own| tell(own, false));
    LAST.store(now, Relaxed);
}

/// The ship of `own` came on, or it came off. One without a key is this PC's own.
fn tell(own: Rider, is_on: bool) {
    let Some(ship) = leave::key_by_all(own.ship).filter(|&key| key != 0) else { return };
    let road = leave::key_by_all(own.road).unwrap_or(0);
    let [beside, above, ahead, lies] = own.at;
    let mut all = [(road, 1), (pair(beside, above), 3), (pair(ahead, lies), 4), (0, 0), (0, 0)];
    if !is_on {
        all[0].1 = 2;
        if let Some([x, y, z]) = in_sector(own.ship) {
            (all[3], all[4]) = ((pair(x, y), 5), (pair(z, 0), 6));
        }
    }
    let all = all.iter().filter(|own| own.1 != 0);
    count(if is_on { &ON } else { &OFF });
    let sum = all.clone().fold(lockstep::mix(ship), |sum, own| lockstep::mix(sum ^ own.0) ^ own.1);
    SUM.fetch_add(lockstep::mix(sum), Relaxed);
    asks::of_things(LETTER, ship, |give| all.for_each(|&(name, number)| give(name, number)));
}

/// Where the ship with this number is in its sector now, the bits of each. None: it is in none, or gone.
fn in_sector(ship: u64) -> Option<[u32; 3]> {
    let own = registry::find(ship).map(Address::of)?;
    let sector = leave::here(local::sector_key(own.value()))?;
    Some(share::place_in(own, sector)?.map(f32::to_bits))
}
