//! HOW BIG A SHIP OR A STATION IS, for who goes round it, is the same on every PC behind an opening (rows 421, 503, 560).
//! A small thing is as big as its kind. A big ship is as big as the nav context that hangs in it, which holds its rooms and
//! docks; a station as its modules together, and a module that can be walked in as its rooms. X4 works that out when something
//! is hung in or taken out, from where all that hangs there stands AT THAT MOMENT, and keeps it until the next time (READING,
//! 0x6df940, 0x6b79d0, 0x8013f0, 0x810860). In a sector with an owner that moment is each PC's own.
//! MEASURED (r60on-dayCr-0595w16-1, parted at 14,144; the same sign in 11 of 12 older parted games): of 88 things a ship had to
//! go round two destroyers and one more were unlike, and one of them stood still at the same place to the last bit, so its size
//! was; 64 of 80 near ships had other lists of what they give way to. That this sent three drones another way is a GUESS.
//!
//! The boxes of a station go with its sector's last turn since rows 186 and 198 (session/own_snap/boxes_of.h, `boxes`). Those of
//! nav contexts and of modules go the same way now, and are put without a word to anybody: X4's own function tells what the thing
//! hangs in, but only where the size changed, and that is one PC alone.
//! NOT COVERED: a ship that crosses by itself; and what X4 works out anew behind the opening, where other things hang in it on
//! another PC. The sum says so: it is taken in both steps in which every PC poses such a sector or ship, some steps behind the
//! opening and a second behind it.
//!
//! In `PERF_NEXT`. The same on every PC: `sown_vz_all`, sizes of things all PCs know, those of the ships themselves among them,
//! and `sown_vz_sum`, one number of whose, when and how big. Each PC's own: `sown_vz_told`, boxes that came with the turns of
//! others, four for a thing; `sown_vz_unlike`, those that were another here, above 0 says that this was needed, with the last
//! one's key (`sown_vz_last`) and by how many millionths of a metre the worst was apart (`sown_vz_most_um`); `sown_vz_none`, told
//! of a thing that is not here; `sown_vz_left`, boxes of these and of stations that had no room in a turn of this PC: must stay 0.
//! `X4MP_SIZES_TOLD=0`: they are told and counted, and none is put, for a counter-proof. The same on every PC.
use core::ffi::CStr;
use core::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};

use x4::data::{class_id, component, destructible, nav_context, station, walkable_module};
use x4::{Address, Row, gate, lockstep, net, registry};

use super::box_sizes::{Raw, written};
use super::events::count;
use super::{Decides, decides, leave, local, pieces, pilot, travel};

/// X4's size of a thing.
type SizeFn = extern "C" fn(Address) -> Address;
/// A size without the bytes X4 never writes.
type Size = [u64; 5];

/// The switch.
const SWITCH: &CStr = c"X4MP_SIZES_TOLD";
/// What the number is made of, "X4LSIZES".
const DOMAIN: u64 = 0x5834_4c53_495a_4553;

/// See `SWITCH`.
static IS_ON: AtomicBool = AtomicBool::new(true);
/// See the head.
static ALL: AtomicU64 = AtomicU64::new(0);
static SUM: AtomicU64 = AtomicU64::new(0);
static TOLD: AtomicU64 = AtomicU64::new(0);
static UNLIKE: AtomicU64 = AtomicU64::new(0);
static NONE: AtomicU64 = AtomicU64::new(0);
static LAST: AtomicU64 = AtomicU64::new(0);
static MOST_UM: AtomicU64 = AtomicU64::new(0);
static LEFT: AtomicU64 = AtomicU64::new(0);

/// Another session begins.
pub(super) fn forget() {
    let mut text = [0; 4];
    let length = net::environment_variable(SWITCH, &mut text);
    IS_ON.store(!(length == 1 && text[0] == b'0'), Relaxed);
    let all = [&ALL, &SUM, &TOLD, &UNLIKE, &NONE, &LAST, &MOST_UM, &LEFT];
    all.into_iter().for_each(|own| own.store(0, Relaxed));
}

/// Its part of the `PERF_NEXT` row.
pub(super) fn fields(row: &mut Row<'_>) {
    row.u64("sown_vz_all", ALL.load(Relaxed)).hex64("sown_vz_sum", SUM.load(Relaxed));
    row.u64("sown_vz_told", TOLD.load(Relaxed)).u64("sown_vz_unlike", UNLIKE.load(Relaxed));
    row.u64("sown_vz_none", NONE.load(Relaxed)).hex_u64("sown_vz_last", LAST.load(Relaxed));
    row.u64("sown_vz_most_um", MOST_UM.load(Relaxed)).u64("sown_vz_left", LEFT.load(Relaxed));
}

/// Every PC in the step in which it poses the sectors and ships with these runtime IDs: see the head. Reads only.
pub(super) fn look(those: &[u64]) {
    for &own in those {
        let many = registry::find(own).and_then(|own| pieces::under(Address::of(own), &travel::MET));
        travel::MET[..many.unwrap_or(0)].iter().for_each(|own| one(own.get()));
    }
}

/// The thing with this runtime ID.
fn one(runtime: u64) {
    let Some(own) = registry::find(runtime) else { return };
    if own.is_class(class_id::proposed::DESTRUCTIBLE as i32) != Some(true) {
        return;
    }
    let own = Address::of(own);
    if !is_as_big_as_its_things(own) && !pilot::is_ship(own) {
        return;
    }
    let key = leave::key_by_all(runtime);
    if let Some(key) = key.filter(|_| decides(local::sector_key(own.value())) == Decides::Everyone) {
        count(&ALL);
        SUM.fetch_add(number(gate::tick(), key, size(own)), Relaxed);
    }
}

/// X4 works the size of the live thing `own`, which can be destroyed, out from what hangs in it.
fn is_as_big_as_its_things(own: Address) -> bool {
    let slot = destructible::proposed::slot::WORK_OUT_SIZE.offset();
    let run = own.load_plain::<Address>().offset(slot).load_plain::<Address>();
    let all = [
        nav_context::proposed::function::WORK_OUT_SIZE,
        station::proposed::function::WORK_OUT_SIZE,
        walkable_module::proposed::function::WORK_OUT_SIZE,
    ];
    all.iter().any(|one| one.entry() == run)
}

/// The size of the live thing `own`, as X4 gives it to who goes round it.
fn size(own: Address) -> Size {
    let slot = component::slot::GET_BOUNDS.offset();
    let ask = own.load_plain::<Address>().offset(slot).load_plain::<Address>().as_c_fn::<SizeFn>();
    let at = ask.map_or(Address::NULL, |ask| ask(own));
    if at.is_null() { [0; 5] } else { written(at.load_plain::<Raw>()) }
}

/// One number of whose size it is, when, and how big.
pub(super) fn number(tick: u64, key: u64, size: Size) -> u64 {
    let whole = size.iter().fold(DOMAIN, |all, &own| lockstep::mix(all ^ own));
    lockstep::seed(DOMAIN, tick, key, whole, 0, 0)
}

/// A turn is in: `told` boxes of such things came with it, `unlike` were others here, the last one that of the thing `last`, and
/// `none` had no such thing here; `most`: how far apart the worst was.
fn taken([told, unlike, none, last, most]: [u64; 5]) {
    for (own, more) in [(&TOLD, told), (&UNLIKE, unlike), (&NONE, none)] {
        own.fetch_add(more, Relaxed);
    }
    if unlike != 0 {
        LAST.store(last, Relaxed);
        MOST_UM.fetch_max(most, Relaxed);
    }
}

/// From a turn that is written, and behind one that was taken in (session/own_snap/turn.h, boxes_of.h).
mod to_c {
    x4::c_api_function! {
        [] x4sown sizes_put(told: u64, unlike: u64, none: u64, last: u64, most: u64) =
            super::taken([told, unlike, none, last, most])
    }
    x4::c_api_function! { [] x4sown sizes_on() -> i32 = super::IS_ON.load(super::Relaxed).into() }
    x4::c_api_function! {
        [] x4sown sizes_left(boxes: u64) = { super::LEFT.fetch_add(boxes, super::Relaxed); }
    }
}
