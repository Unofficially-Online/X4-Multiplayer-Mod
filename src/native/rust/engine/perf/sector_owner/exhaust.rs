//! WHAT HURTS BEHIND A BIG SHIP'S ENGINES. As soon as such an engine is near a player X4 makes a sensor for it that takes 200 a
//! second from whatever is within 57 m of a place 81 m behind it (MEASURED in saves), and puts it into the list of the
//! engine's zone. An event right behind that switches it on. When the zone gets far X4 switches its sensors off, for good, and
//! leaves them there: the next step of that zone drops them. The next time the engine gets near there is a new one. (READING:
//! 0x5230d0 makes them, 0x87ac00 switches them on, 0x83fdc0 off, 0x841720 drops those that are over.)
//! A SECTOR ANOTHER PC WORKS OUT STANDS STILL HERE: its zones have no step, and nobody drops anything. So with each meeting the
//! PCs that come in have one more for each engine. MEASURED (docks23-three, kit 0523, the three PCs' own saves of step 3,912):
//! in the sector that was handed over in 1,064 and opened in 1,237 the PC that had it near all the time has 21, one for each
//! engine, and the two that came in have 42, each twice. The old ones hurt nobody (READING, share-audit), but they are in
//! every save.
//! AND A PLAYER'S OWN BIG SHIP TAKES ITS SENSORS ALONG THROUGH A GATE (READING, seen in no game): it stays near that player, so
//! X4 makes no new ones. The old ones go into the list of the new zone (0x87b730), but their bodies stay in the physics of the
//! sector it left. Behind its engines nobody is hurt, on that player's PC alone: for all others it came near just now.
//!
//! So where a sector is handed over X4 drops there what it would have dropped (`handed`): the sensors of all that is far here, of
//! mines and of modules that take in scrap, too. And in the step behind the one in which X4 has looked at all of a sector that
//! opened, or of a ship that crossed into one that is everybody's, and about a second later (`poses::go`), EVERY PC MAKES THOSE
//! OF THE ENGINES THERE ANEW (`behind`): all have the same ones then, begun in the same step, in the same order, and none
//! remembers whom it has hurt. X4's own functions drop and make them. A blast has a time and is left alone.
//! Not in a resync: there all PCs load one PC's world.
//!
//! `sown_eh_times`: sectors and ships for which they were made anew, `sown_eh_sets`: how many engines had them then,
//! `sown_eh_sum`: whose: the same on every PC. Each PC's own: `sown_eh_had`: how many sensors there were before, and where that is
//! not the same this was needed; `sown_eh_gone`: zones in which X4 had something to drop at a hand-over, above 0 on a PC that
//! comes in; `sown_eh_us`: the longest time one took. `sown_eh_full`: engines there was no room for, which must stay 0.
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use x4::c::slice_mut;
use x4::data::area_damage_sensor::proposed as sensor;
use x4::data::destructible_defaults::proposed::{AREAS, HARM};
use x4::data::r#macro::function::GET_DESTRUCTIBLE_DEFAULTS;
use x4::data::{class_id, component, destructible, zone};
use x4::{Address, Cell, Component, Row, lockstep, os, registry};

use super::attention::{chain, here, runtime_of};
use super::events::count;
use super::pieces::{self, us_since};
use super::travel::MET;
use super::{leave, local, traffic};

/// From this level on X4 makes what is near (its slot 688).
const NEAR: i32 = 7;
/// X4's word for no time: at most this.
const NO_TIME: f64 = -0.9999;
/// So many engines with such sensors in a sector at most,
const ROOM: usize = 1 << 11;
/// and so many sensors in a zone's list.
const LISTED: usize = 1 << 12;
/// What the number is made of, "X4LEXHAU".
const DOMAIN: u64 = 0x5834_4c45_5848_4155;

/// X4 drops what is over in the list of this zone.
type DropFn = extern "C" fn(Address);
/// X4 makes the sensors of this thing, one for each area its macro has, and puts them into its zone's list.
type MakeFn = extern "C" fn(Address) -> u64;
/// What this macro says of its things, which can be destroyed.
type DefaultsFn = extern "C" fn(Address) -> Address;

/// An engine: the key all PCs have of the ship it is on, its place among all that is looked at, and its runtime ID.
pub(super) type Engine = (u64, u64, u64);

/// The engines of what is looked at.
static ENGINES: [Cell<Engine>; ROOM] = [const { Cell::new((0, 0, 0)) }; ROOM];

/// See the head.
static TIMES: AtomicU64 = AtomicU64::new(0);
static ALL: AtomicU64 = AtomicU64::new(0);
static SUM: AtomicU64 = AtomicU64::new(0);
static HAD: AtomicU64 = AtomicU64::new(0);
static GONE: AtomicU64 = AtomicU64::new(0);
static FULL: AtomicU64 = AtomicU64::new(0);
static MAX_US: AtomicU64 = AtomicU64::new(0);

/// Another session begins.
pub(super) fn forget() {
    let all = [&TIMES, &ALL, &SUM, &HAD, &GONE, &FULL, &MAX_US];
    all.into_iter().for_each(|own| own.store(0, Relaxed));
}

/// Every PC in the same step: the live `sector` is handed over or opens, and X4 has not looked at it yet. What is far here
/// loses its sensors, as in a step of its zone: only some PCs have any of these.
pub(super) fn handed(sector: Address) {
    let from = os::performance_counter();
    let is_far = |at| registry::find(whose(at)).is_none_or(|own| here(Address::of(own)) < NEAR);
    local::by_some(|| {
        for own in traffic::zones_under(sector).filter(|&own| listed(own).any(|at| lasts(at) && is_far(at))) {
            drop_over(own);
            count(&GONE);
        }
    });
    MAX_US.fetch_max(us_since(from), Relaxed);
}

/// Every PC in the same step, when X4 has looked at all of it: the live `own` is a sector that opened or a ship that crossed. The
/// sensors of the engines there are made anew.
pub(super) fn behind(own: Address) {
    let Some((sector, many)) = local::sector_of(own.value()).zip(pieces::under(own, &MET)) else { return };
    let from = os::performance_counter();
    local::by_some(|| {
        let is_in = |source: Address| chain(source).any(|at| at.value() == own.value());
        for zone in traffic::zones_under(sector) {
            let mut had = 0;
            for at in listed(zone).filter(|&at| lasts(at)) {
                let source = registry::find(whose(at)).map(Address::of);
                if source.is_some_and(|source| has_areas(source) && is_in(source)) {
                    is_over(at);
                    had += 1;
                }
            }
            if had != 0 {
                drop_over(zone);
                HAD.fetch_add(had, Relaxed);
            }
        }
        let engines = engines_of(&MET[..many]);
        engines.iter().filter_map(|&(.., runtime)| registry::find(runtime)).for_each(|own| {
            destructible::proposed::function::MAKE_SENSORS.as_c_fn::<MakeFn>()(Address::of(own));
        });
        ALL.fetch_add(engines.len() as u64, Relaxed);
        engines.iter().for_each(|&(ship, ..)| {
            SUM.fetch_add(lockstep::mix(DOMAIN ^ ship), Relaxed);
        });
    });
    count(&TIMES);
    MAX_US.fetch_max(us_since(from), Relaxed);
}

/// Those of `objects` (runtime IDs) that hurt what is behind them and are near, in the order of every PC.
fn engines_of(objects: &[Cell<u64>]) -> &'static mut [Engine] {
    let mut many = 0;
    for (at, runtime) in objects.iter().map(Cell::get).enumerate() {
        let near = registry::find(runtime).map(Address::of).filter(|&own| here(own) >= NEAR);
        let Some(own) = near.filter(|&own| has_areas(own)) else { continue };
        let ship = chain(own).find_map(|at| leave::key_by_all(runtime_of(at)));
        match ENGINES.get(many) {
            Some(room) => room.set((ship.unwrap_or(0), at as u64, runtime)),
            None => {
                count(&FULL);
                continue;
            }
        }
        many += 1;
    }
    let engines = slice_mut(ENGINES.as_ptr().cast::<Engine>().cast_mut(), many);
    in_order(engines);
    engines
}

/// The `engines` ship by ship, by the keys of these, and of one ship as they were: each PC lists the ships of a sector in the
/// order they came in there, and the engines of one as they were built.
pub(super) fn in_order(engines: &mut [Engine]) {
    engines.sort_unstable_by_key(|&(ship, at, _)| (ship, at));
}

/// X4 drops the sensors in the list of the live `zone` that are over, or whose source is far or gone.
fn drop_over(zone: Address) {
    zone::proposed::function::DROP_SENSORS.as_c_fn::<DropFn>()(zone);
}

/// The sensors in the list of the live zone `own`.
pub(super) fn listed(own: Address) -> impl Iterator<Item = Address> {
    let [first, end] = own.offset(zone::proposed::SENSORS).load_plain::<[usize; 2]>();
    let many = (end.saturating_sub(first) / size_of::<usize>()).min(LISTED);
    let all = (0..many).map(move |at| Address::new(first).offset(at * size_of::<usize>()));
    all.map(|at| at.load_plain::<Address>()).filter(|at| !at.is_null())
}

/// The live sensor `at` is somebody's and has no time after which it is over: a blast has one.
pub(super) fn lasts(at: Address) -> bool {
    at.offset(sensor::LASTS.offset).load_plain::<f64>() <= NO_TIME && whose(at) != 0
}

/// The runtime ID of what the live sensor `at` belongs to.
fn whose(at: Address) -> u64 {
    at.offset(sensor::SOURCE).load_plain::<u64>()
}

/// The live sensor `at` is over for X4 from now on: it began at the beginning of the game and lasted no time.
pub(super) fn is_over(at: Address) {
    at.offset(sensor::BEGAN.offset).store_plain::<[f64; 3]>([0.0; 3]);
}

/// X4 makes sensors for the live thing at `own` when it gets near: its macro has areas that hurt (X4's slot 935).
fn has_areas(own: Address) -> bool {
    let is_one = |own: Component| own.is_class(class_id::proposed::DESTRUCTIBLE as i32) == Some(true);
    if !own.component().is_some_and(is_one) {
        return false;
    }
    let of = own.offset(component::MACRO).load_plain::<Address>();
    let defaults = GET_DESTRUCTIBLE_DEFAULTS.as_c_fn::<DefaultsFn>()(of);
    let [first, end] = defaults.offset(AREAS).load_plain::<[usize; 2]>();
    first != end && defaults.offset(HARM.offset).load_plain::<f64>() > 0.0
}

/// The part of the `PERF_LATEST` row.
pub(super) fn latest_fields(row: &mut Row<'_>) {
    row.u64("sown_eh_times", TIMES.load(Relaxed)).u64("sown_eh_sets", ALL.load(Relaxed));
    row.hex64("sown_eh_sum", SUM.load(Relaxed)).u64("sown_eh_had", HAD.load(Relaxed));
    row.u64("sown_eh_gone", GONE.load(Relaxed)).u64("sown_eh_full", FULL.load(Relaxed));
    row.u64("sown_eh_us", MAX_US.load(Relaxed));
}
