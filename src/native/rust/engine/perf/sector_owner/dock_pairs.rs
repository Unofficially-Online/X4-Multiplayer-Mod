//! A SHIP THAT LIES IN A DOCK PASSES THROUGH WHAT THE DOCK BELONGS TO, ON EVERY PC (row 516; `passes` says what such a pair is).
//! READING: X4 puts the pair in where a ship docks (0x540530) and takes it out where it leaves (0x5423c0). One more takes it
//! out: the script by which a ship undocks (`move.undock`), when it is ended before it is through, and that one does not ask
//! whether the ship is out. At a hand-over every PC ends the scripts of its people. The owner's pilot may be at that script; on
//! the other PCs he stands where he was before the sector had its owner, and nothing takes the pair out there.
//! MEASURED (kit 0595v, rows SECTOR_OWNER_PASSES and SECTOR_OWNER_PEOPLE): in six openings of three test games nine ships lay in a
//! dock of a station or a building site on every PC, and the pair was missing at the owner alone. There such a ship could touch
//! the station it lies in, on one PC only. A docked ship that touched a dock area on one PC alone has parted a game before
//! (docs/native/history/join.md). That it was this script is INFERENCE: no row names it. MEASURED in X4's own saves of one
//! step, both PCs': of 831 ships in docks not one was without its pair.
//!
//! So in the step of a hand-over and in that of an opening, behind the end of the scripts, every PC, the owner too, puts the pair
//! in for each ship that lies in a dock of that sector, by X4's own answer to the event that is for it. Where the pair is there
//! X4 leaves it as it is, and it goes as ever when the ship leaves.
//! WHAT IS OTHERWISE THAN IN X4: a ship whose way out was broken off does not touch the station it lies in.
//! NOT COVERED: a ship in building; a pair of anything but a docked ship.
//!
//! `sown_dx_ships`: ships in docks at the openings, the same on every PC. `sown_dx_put`: pairs that were missing, at hand-overs
//! and openings: each PC's own, and above 0 this stands. `sown_dx_last`: the key of the last such ship. `sown_dx_full`: ships there
//! was no room for, or a list that was not read to its end; goal 0. `sown_dx_us`: the longest look in microseconds.
//! `X4MP_DOCK_PAIRS=0`, the same on every PC: nothing is put in, and `sown_dx_put` counts what is missing.
//!
//! A SHIP AND ITS OWN DOCK PASS THROUGH EACH OTHER AS WELL (rows 535, 539). X4 puts their pair in as it makes the dock's body, for the
//! ship the dock hangs in at that moment, and never again (READING, 0x51c8d0): a ship that is built where somebody is near gets
//! that body before it has its dock, so there is no pair, and whoever comes near later has one. MEASURED (yardwork539-0595w4-touch,
//! steps 19,516 to 19,699, both logs, share-sweep's find): three frigates from one wharf touched their own docks in every step on the
//! PC that had owned the sector, and not on the other, with all their bodies alike. So where a ship has a dock with a body of its own
//! that pair is put in, too, in the same steps and by the same answer of X4's. `sown_dx_own`: how many were missing, each PC's own.
//! That a game parted by it is not shown.
//!
//! A DRONE THAT COMES HOME PASSES THROUGH ITS SHIP AS WELL (row 575). X4's collecting script sends it back with an action that puts that
//! pair in before it docks (READING, 0x10a3c10), on the PC of the sector's owner alone. MEASURED (share-audit, by the sums of `passes`):
//! crates572-0595w20 had one such pair at its owner alone as 98fcb opened, r60on-dayC1-0595w21 three, each a drone with a crate and the
//! freighter it went back to. One of these, 8035610715076def, had its way to the dock planned otherwise nine steps behind the
//! opening, and the game parted by it in 14,720. It had its crate on one PC alone, too, so which of the two did it is not shown.
//! Behind a hand-over and behind an opening the pilot of each of these drones begins anew, and flies home, whatever he was about. So in
//! the same steps every PC puts the pair in for each drone that carries goods and follows somebody, and nothing has to be told.
//! WHAT IS OTHERWISE THAN IN X4: one that was on its way out passes through its ship, too; it turns back then.
//! `sown_dx_drones`: such drones at the openings, the same on every PC. `sown_dx_home`: pairs that were missing, each PC's own, and above
//! 0 this stands. `X4MP_DRONE_PAIRS=0`, the same on every PC: none is put in, and `sown_dx_home` counts what is missing.
use core::ffi::CStr;
use core::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};

use x4::data::{class_id, component, destructible, universe_id};
use x4::facts::Slot;
use x4::{Address, Cell, Row, net, os, registry};

use super::events::count;
use super::{attention, berths, books, leaders, leave, passes, pieces, pilot, stores};

/// An object hears that it and the one with this runtime ID pass through each other from now on: the object, the source of the
/// event, which is the same, the time, the other one.
type PassFn = extern "C" fn(Address, Address, f64, u64);
/// `PassFn` in the class of whoever hears events; the one behind it is `books::TOUCH`.
const PASS: Slot = Slot(452);
/// The switch.
const SWITCH: &CStr = c"X4MP_DOCK_PAIRS";
/// That of the drones.
const DRONES_SWITCH: &CStr = c"X4MP_DRONE_PAIRS";
/// Ships in the docks of one sector, at most. MEASURED: some 400 in all sectors together.
const MOST: usize = 1024;

/// Why two are to pass through each other.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum Why {
    /// The one lies in a dock of the other.
    #[default]
    Lies,
    /// It is the other's dock.
    Own,
    /// It is a drone and comes home to the other.
    Home,
}

/// A ship in a dock, the dock a ship has, or a drone (`why`): its runtime ID and that of what it is to pass through, and whether X4
/// lets the two pass.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct Docked {
    pub(super) ship: u64,
    pub(super) of: u64,
    pub(super) passes: bool,
    pub(super) why: Why,
}

impl Docked {
    /// The `pair` of X4's list is the one of these two.
    pub(super) fn is(&self, pair: [u32; 2]) -> bool {
        let number = |runtime: u64| runtime as u32 & universe_id::INDEX_MASK;
        let own = [number(self.ship), number(self.of)];
        pair == own || pair == [own[1], own[0]]
    }
}

/// Pairs are put in,
static IS_ON: AtomicBool = AtomicBool::new(true);
/// and those of the drones.
static DRONES_ON: AtomicBool = AtomicBool::new(true);
/// The ships of this look.
static ALL: [Cell<Docked>; MOST] =
    [const { Cell::new(Docked { ship: 0, of: 0, passes: false, why: Why::Lies }) }; MOST];

/// See the head.
static SHIPS: AtomicU64 = AtomicU64::new(0);
static PUT: AtomicU64 = AtomicU64::new(0);
static OWN: AtomicU64 = AtomicU64::new(0);
static DRONES: AtomicU64 = AtomicU64::new(0);
static HOME: AtomicU64 = AtomicU64::new(0);
static LAST: AtomicU64 = AtomicU64::new(0);
static FULL: AtomicU64 = AtomicU64::new(0);
static US: AtomicU64 = AtomicU64::new(0);

/// Another session begins.
pub(super) fn forget() {
    for (switch, is_on) in [(SWITCH, &IS_ON), (DRONES_SWITCH, &DRONES_ON)] {
        let mut text = [0; 4];
        let length = net::environment_variable(switch, &mut text);
        is_on.store(!(length == 1 && text[0] == b'0'), Relaxed);
    }
    [&SHIPS, &PUT, &OWN, &DRONES, &HOME, &LAST, &FULL, &US].into_iter().for_each(|own| own.store(0, Relaxed));
}

/// The part of the `PERF_NEXT` row.
pub(super) fn next_fields(row: &mut Row<'_>) {
    row.u64("sown_dx_ships", SHIPS.load(Relaxed)).u64("sown_dx_put", PUT.load(Relaxed));
    row.u64("sown_dx_own", OWN.load(Relaxed)).hex_u64("sown_dx_last", LAST.load(Relaxed));
    row.u64("sown_dx_full", FULL.load(Relaxed)).u64("sown_dx_us", US.load(Relaxed));
    row.u64("sown_dx_drones", DRONES.load(Relaxed)).u64("sown_dx_home", HOME.load(Relaxed));
}

/// Every PC in the same step, behind the end of the scripts in the sector with the objects `list` (their runtime IDs), which is
/// handed over or `opens`: see the head.
pub(super) fn go(list: &[Cell<u64>], opens: bool) {
    let from = os::performance_counter();
    let (mut many, mut ships, mut drones) = (0, 0, 0);
    let pair = |own: u64| docked(own).or_else(|| own_dock(own)).or_else(|| comes_home(own));
    for docked in list.iter().filter_map(|own| pair(own.get())) {
        let Some(place) = ALL.get(many) else {
            count(&FULL);
            break;
        };
        place.set(docked);
        many += 1;
        ships += u64::from(docked.why == Why::Lies);
        drones += u64::from(docked.why == Why::Home);
    }
    let all = &ALL[..many];
    if opens {
        SHIPS.fetch_add(ships, Relaxed);
        DRONES.fetch_add(drones, Relaxed);
    }
    if many != 0 && !passes::each(|pair| mark(all, pair)) {
        // Not read: every one of them is taken for missing, and X4 puts none in twice.
        count(&FULL);
    }
    for own in all.iter().map(Cell::get).filter(|own| !own.passes) {
        let (missing, is_on) = match own.why {
            Why::Lies => (&PUT, &IS_ON),
            Why::Own => (&OWN, &IS_ON),
            Why::Home => (&HOME, &DRONES_ON),
        };
        count(missing);
        LAST.store(leave::key_by_all(own.ship).unwrap_or(0), Relaxed);
        if let Some(one) = registry::find(own.ship).map(Address::of).filter(|_| is_on.load(Relaxed)) {
            books::of_class::<PassFn>(one, PASS)(one, one, 0.0, own.of);
        }
    }
    US.fetch_max(pieces::us_since(from), Relaxed);
}

/// X4 lets the two of this `pair` pass: whoever of `all` they are is marked so.
pub(super) fn mark(all: &[Cell<Docked>], pair: [u32; 2]) {
    for place in all.iter().filter(|own| own.get().is(pair)) {
        place.set(Docked { passes: true, ..place.get() });
    }
}

/// The object with the runtime ID `runtime`, if it is a ship that is whole and lies in a dock, with what the dock belongs to as X4
/// finds it (0x38b660): the first container above.
fn docked(runtime: u64) -> Option<Docked> {
    let ship = registry::find(runtime).map(Address::of).filter(|&own| pilot::is_ship(own))?;
    let dock = attention::parent_of(ship).filter(|&own| berths::is_dock(own) && !berths::is_built_in(own))?;
    let is_container = |own: &Address| {
        own.component().and_then(|own| own.is_class(class_id::proposed::CONTAINER as i32)) == Some(true)
    };
    let of = attention::chain(dock).find(is_container)?;
    let of = of.offset(component::RUNTIME_ID.offset).load_plain::<u64>();
    Some(Docked { ship: runtime, of, passes: false, why: Why::Lies })
}

/// The object with the runtime ID `runtime`, if it has a third body, as a dock area does, and hangs in a ship, with that ship.
fn own_dock(runtime: u64) -> Option<Docked> {
    let dock = registry::find(runtime).map(Address::of)?;
    let is_it = dock.component()?.is_class(class_id::proposed::DESTRUCTIBLE as i32) == Some(true);
    let third = || dock.offset(destructible::proposed::THIRD_BODY).load_plain::<Address>();
    if !is_it || third().is_null() {
        return None;
    }
    let ship = attention::chain(dock).skip(1).find(|&own| pilot::is_ship(own))?;
    Some(Docked { ship: runtime, of: attention::runtime_of(ship), passes: false, why: Why::Own })
}

/// The object with the runtime ID `runtime`, if it is a drone that carries goods, with the ship or station it follows.
fn comes_home(runtime: u64) -> Option<Docked> {
    let drone = registry::find(runtime).map(Address::of).filter(|&own| pilot::is_ship(own))?;
    if !stores::is_carrier(drone.offset(component::MACRO).load_plain::<Address>()) {
        return None;
    }
    let home = Some(leaders::leader_of(drone)).filter(|home| !home.is_null())?;
    Some(Docked { ship: runtime, of: attention::runtime_of(home), passes: false, why: Why::Home })
}
