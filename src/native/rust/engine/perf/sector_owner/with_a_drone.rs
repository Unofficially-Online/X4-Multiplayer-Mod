//! WHAT A DRONE HAS TAKEN IN ENDS WITH IT ON EVERY PC.
//! A ship sends a cargo drone out for a loose crate, the drone takes the crate in, flies home and is put away, and the crate ends with
//! it, as all that is in something that ends: X4 asks for the end of the drone alone. In a sector with an owner all this is done on
//! the owner's PC alone. On the others the drone ends by its record, if they have it at all; the crate never was in it there,
//! for no record and no turn says that it went in. It lies in space still. A turn names as gone what an earlier turn had told, and a
//! crate that was let fall and taken between two turns no turn ever told. By itself X4 ends a crate 300 s after it fell, but in
//! an owned sector that end is the owner's to tell, and he has the crate no more: it stays for good.
//! MEASURED (row 572, r60on-dayB-0595w13-2, both logs and both saves): a ship was shot down in 26,648 in a sector of PC 2's and let
//! 18 containers fall, on both PCs under the same names. In 26,673 another ship there sent out a pick-up drone, in 27,149 the drone
//! ended, and so did the container 806818cd23ec4ed2, on PC 2 alone. PC 1 had it to the end of the game, 38,057, through three turns of that
//! sector. The same once in r60on-day-0595w7 (18,823); two of 25 long games. A rock in a mining drone is the same case
//! (`region_things`).
//! READING: a sector that opens so has a thing on one PC alone, and no look helps: it opens out of step.
//!
//! THE CURE. As X4 asks for the end of a ship, its owner's PC has it asked for the end of each crate in it, for the same moment, and that goes by a
//! record of its own as every end of a crate does (`leave::hold_death`): every PC ends it at one time, wherever it has it. A drone is
//! put away some seconds after X4 asks, and until then it keeps what it has. Nothing falls out of the crate.
//! This PC's own, in `PERF_SINCE`: `sown_xd_told`, crates told so, above 0 THE CASE CAME AND THIS STANDS; `sown_xd_last`, the last ones, the step,
//! the ship and the crate; `sown_xd_over`, ships with more in them than there is room to look through, must be 0.
//! `X4MP_DRONE_CRATES=0`: nothing is told, as before, for a counter-proof. `X4MP_TEST_DRONE_CRATES=n`, tests only, has the case come
//! without a drone: n times, `TEST_EVERY` steps apart, a loose crate in a sector of this PC's own ends as one that was in a drone
//! (`sown_xd_test`).
//! WHAT A DRONE HAS IN IT AS ITS SECTOR GOES TO ANOTHER OWNER OR TO EVERYBODY hangs in it on every PC: the turn that closes the sector
//! says it, and each put (session/own_snap/tows_of.h, where the fault is MEASURED). This PC's own: `sown_xd_held`, crates hung in
//! their drone here so, above 0 THAT CASE CAME AND THIS STANDS; `sown_xd_held_not`, those that could not be, goal 0. `X4MP_CRATE_HOLDS=0`:
//! as before, for a counter-proof. Such a crate ends by its own record, which its owner tells ahead of the drone's, and if the drone
//! took it along it is gone by then: no fault, for a crate (`leave::dies_later` counts a ship that is not here, and nothing else).
//! Not covered: until then, or until the drone is put away, the crate lies free on the other PCs: scripts of every PC find it there,
//! and not at the owner. A wrecked crate is none to X4's own question. A crate in a ship that leaves the sector goes with that ship's
//! record as it did. Any other thing that ends inside of a ship.
use core::ffi::CStr;
use core::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};

use x4::data::component;
use x4::{Address, Cell, Row, gate, net, registry};

use super::events::count;
use super::lasts::Lasts;
use super::{Decides, PLAN, ahead, decides, leave, lone, pieces, pilot, plan};

/// The switch: only 0 is off.
const SWITCH: &CStr = c"X4MP_DRONE_CRATES";
/// How often a test has the case come.
const TEST: &CStr = c"X4MP_TEST_DRONE_CRATES";
/// Things in a ship, or in a test in a sector, that are looked through at most.
const MOST: usize = 1 << 14;
/// A test has it come in every such step.
const TEST_EVERY: u64 = 120;
/// X4's reason for the end of crates that end so: nobody did it.
const TAKEN_IN: u32 = component::proposed::KILL_METHOD_REMOVED;

/// The switch says so.
static IS_ON: AtomicBool = AtomicBool::new(true);
/// So many times more a test has the case come.
static TO_COME: AtomicU64 = AtomicU64::new(0);
/// See the head: `sown_xd_told`,
static TOLD: AtomicU64 = AtomicU64::new(0);
/// `sown_xd_last`,
static LAST: Lasts<3, 4> = Lasts::new();
/// `sown_xd_over`
static OVER: AtomicU64 = AtomicU64::new(0);
/// `sown_xd_test`,
static TESTED: AtomicU64 = AtomicU64::new(0);
/// `sown_xd_held`
static HELD: AtomicU64 = AtomicU64::new(0);
/// and `sown_xd_held_not`.
static NOT_HELD: AtomicU64 = AtomicU64::new(0);
/// The runtime IDs of what is in a ship.
static FOUND: [Cell<u64>; MOST] = [const { Cell::new(0) }; MOST];

/// Another session begins.
pub(super) fn forget() {
    [&TOLD, &OVER, &TESTED, &HELD, &NOT_HELD].into_iter().for_each(|own| own.store(0, Relaxed));
    LAST.clear();
    let mut text = [0u8; 8];
    let length = net::environment_variable(SWITCH, &mut text) as usize;
    IS_ON.store(text.get(..length) != Some(b"0"), Relaxed);
    let length = net::environment_variable(TEST, &mut text) as usize;
    TO_COME.store(text.get(..length).and_then(plan::number).unwrap_or(0), Relaxed);
}

/// The crates among the things in `over`, by their runtime IDs.
fn crates_in(over: Address) -> impl Iterator<Item = Address> {
    let found = pieces::under(over, &FOUND);
    OVER.fetch_add(found.is_none().into(), Relaxed);
    let all = FOUND[..found.unwrap_or(0)].iter().map(Cell::get);
    all.filter_map(registry::find).map(Address::of).filter(|&own| lone::is_crate(own))
}

/// The owner of its sector, as X4 asks for the end of the live `ship` at the game time `time`: what it has taken in ends with it.
pub(super) fn ends(ship: Address, time: f64) {
    if IS_ON.load(Relaxed) && pilot::is_ship(ship) {
        let key = leave::key_by_all(runtime_of(ship)).unwrap_or(0);
        crates_in(ship).for_each(|own| tell(key, own, time));
    }
}

/// Before this PC's next message, in step `tick`: a test has the case come.
pub(super) fn by_test(tick: u64) {
    if TO_COME.load(Relaxed) == 0 || !tick.is_multiple_of(TEST_EVERY) {
        return;
    }
    let (many, first) = (PLAN.count(), (tick / TEST_EVERY) as usize);
    let own = (0..many).filter_map(|at| PLAN.named((first + at) % many)).map(|(key, _)| key);
    let mut own = own.filter(|&key| decides(key) == Decides::Here).filter_map(leave::here);
    let Some(own) = own.find_map(|sector| crates_in(sector).find(|&own| is_loose(own))) else { return };
    TO_COME.fetch_sub(1, Relaxed);
    count(&TESTED);
    let Some(now) = ahead::now() else { return };
    if IS_ON.load(Relaxed) { tell(0, own, now) } else { leave::ends_here(own, TAKEN_IN, now) }
}

/// The crate lies in space by itself, and every PC has it.
fn is_loose(own: Address) -> bool {
    !pilot::is_ship(own.offset(component::PARENT.offset).load_plain::<Address>())
        && leave::key_told(runtime_of(own)).is_some()
}

/// Every PC is to end the crate at `own`, which the ship with the key `ship` has taken in, at the game time `time`.
fn tell(ship: u64, own: Address, time: f64) {
    LAST.add([gate::tick(), ship, leave::key_by_all(runtime_of(own)).unwrap_or(0)]);
    count(&TOLD);
    leave::ends_for(own, TAKEN_IN, time);
}

/// The runtime ID of the object at `object`.
fn runtime_of(object: Address) -> u64 {
    object.offset(component::RUNTIME_ID.offset).load_plain::<u64>()
}

/// The part of the `PERF_SINCE` row.
pub(super) fn since_fields(row: &mut Row<'_>) {
    row.u64("sown_xd_told", TOLD.load(Relaxed));
    LAST.field(row, "sown_xd_last");
    row.u64("sown_xd_over", OVER.load(Relaxed)).u64("sown_xd_test", TESTED.load(Relaxed));
    row.u64("sown_xd_held", HELD.load(Relaxed)).u64("sown_xd_held_not", NOT_HELD.load(Relaxed));
}

/// For one crate that a turn or a put says is in a ship (session/own_snap/tows_of.h).
mod to_c {
    use super::{HELD, NOT_HELD, count};

    x4::c_api_function! {
        [] x4sown crate_held(is_held: i32) = count(if is_held != 0 { &HELD } else { &NOT_HELD })
    }
}
