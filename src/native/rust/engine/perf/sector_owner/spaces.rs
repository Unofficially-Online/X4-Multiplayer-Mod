//! The places ships keep. A script has X4 keep a place for its ship in a zone, so the next ship is sent around it. The zone
//! has it with the ship, a number and the time it runs out; the ship has a list of zones, where the number is the place in
//! the list. In an owned sector the scripts ask for them on the owner's PC alone, and no turn tells it: when the sector was
//! everybody's again, its zones kept other places on each PC (MEASURED in m69q-host: 15 of 32 hand-overs). The next ship was
//! sent elsewhere there then (READING).
//! Whoever had one begins anew in that step, on every PC, and asks again. So nothing is told: every PC gives them all back,
//! with X4's own call (`handed`). A ship that crosses a border gives its own back for the same reason (`settle`): its list
//! was filled on one PC alone.
//! And when a sector gets an owner every PC gives back what ships from outside keep in it (`begin`). It would run out on the
//! owner's PC alone, for X4 looks at that when a script asks in the zone, and the ship would hear it there alone. No ship
//! can get such a place later (`commands`).
//! X4 itself forgets a place before its time when the script takes it back, and that says nothing to anybody. So it does
//! here: a script outside keeps the number of a place that is gone, and when it takes that back X4 finds none and goes on.
//! Not covered: a script that still has such a number when its ship has got another place under it would give back the wrong
//! one, on every PC alike.
use core::ffi::CStr;
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use x4::c::slice;
use x4::data::{class_id, component, zone};
use x4::{Address, Cell, Row, image, lockstep, mem, registry};

use super::berths::function;
use super::events::count;
use super::{leave, local};

/// X4 gives a place back: the zone, the runtime ID of the ship, the number. It has no answer, also when there is none.
type BackFn = extern "C" fn(Address, u64, u64);
/// See `BackFn`, with the SHA-256 of its first 16 bytes, the same on 9.00 and 634655.
const BACK: (u32, &CStr) = (0x83_54d0, c"c24ae1b8365fea642fc47ecb6897f939878a6f65745dad32d8a762f511d929f0");

/// The first place in the tree a zone keeps them in; the tree's own place when there is none.
pub(super) const FIRST: usize = 0x20;
/// How many there are.
pub(super) const COUNT: usize = 0x28;
/// A place in the tree: the one above it,
pub(super) const ABOVE: usize = 0;
/// those before it
pub(super) const BEFORE: usize = 8;
/// and behind it,
pub(super) const BEHIND: usize = 0x10;
/// whose it is
pub(super) const WHOSE: usize = 0x20;
/// and its number.
pub(super) const NUMBER: usize = 0x28;
/// An object's list of the zones it keeps places in: where it begins, where it ends. Null: it never had one.
const LIST: usize = 0x3f8;
/// Where the list ends.
const END: usize = 8;

/// Places given back: at a hand-over or a crossing. Each PC has its own number.
static BACK_COUNT: AtomicU64 = AtomicU64::new(0);
/// Those of ships from outside when a sector got its owner,
static OUTSIDE: AtomicU64 = AtomicU64::new(0);
/// and one number made of them: both the same on every PC.
static OUTSIDE_SUM: AtomicU64 = AtomicU64::new(0);
/// Zones that kept something still after everything was given back. None is expected.
static LEFT: AtomicU64 = AtomicU64::new(0);

/// X4's function is the known one. Nothing is written into X4.
pub(super) fn prepared() -> bool {
    let (rva, digest) = BACK;
    image::mapped(rva) && mem::hash_ok_at(image::address(rva).as_c().cast_const(), 16, digest)
}

/// Another session begins.
pub(super) fn forget() {
    [&BACK_COUNT, &OUTSIDE, &OUTSIDE_SUM, &LEFT].into_iter().for_each(|own| own.store(0, Relaxed));
}

/// The place behind the one at `place` in its tree.
fn next(place: Address) -> Address {
    let of = |place: Address, at: usize| place.offset(at).load_plain::<Address>();
    let mut own = of(place, BEHIND);
    if !own.is_null() {
        while !of(own, BEFORE).is_null() {
            own = of(own, BEFORE);
        }
        return own;
    }
    let mut from = place;
    own = of(place, ABOVE);
    while of(own, BEFORE) != from {
        from = own;
        own = of(own, ABOVE);
    }
    own
}

/// `back` gets every place in the tree at `tree`, whose it is and its number, in X4's order; it may take that one out.
pub(super) fn each(tree: Address, mut back: impl FnMut(u64, u64)) {
    let mut place = tree.offset(FIRST).load_plain::<Address>();
    for _ in 0..tree.offset(COUNT).load_plain::<u64>() {
        if place == tree {
            return;
        }
        let after = next(place);
        back(place.offset(WHOSE).load_plain(), place.offset(NUMBER).load_plain());
        place = after;
    }
}

/// The zones in the list at `list`, by number; 0: none.
fn zones(list: Address) -> &'static [Cell<u64>] {
    let first = list.load_plain::<Address>();
    let bytes = list.offset(END).load_plain::<Address>().value().saturating_sub(first.value());
    slice(first.as_c().cast_const().cast(), bytes / size_of::<u64>())
}

/// The list at `list` has no zone any longer; `back` got each, with its number.
pub(super) fn empty(list: Address, mut back: impl FnMut(u64, u64)) {
    for (zone, number) in zones(list).iter().map(Cell::get).zip(0..).filter(|&(zone, _)| zone != 0) {
        back(zone, number);
    }
    list.offset(END).store_plain(list.load_plain::<Address>());
}

/// The place `number` in the list at `list` is free, if it is in the zone `zone`.
pub(super) fn clear(list: Address, number: u64, zone: u64) {
    if let Some(own) = zones(list).get(number as usize).filter(|own| own.get() == zone) {
        own.set(0);
    }
}

/// The zone with this runtime ID.
fn zone_at(runtime: u64) -> Option<Address> {
    let own = registry::find(runtime)?;
    (own.is_class(zone::CLASS_ZONE as i32) == Some(true)).then(|| Address::of(own))
}

/// The list of the object at `object`, if it has one.
fn list_of(object: Address) -> Option<Address> {
    let is_object = object.component()?.is_class(class_id::proposed::OBJECT as i32) == Some(true);
    is_object.then(|| object.offset(LIST).load_plain::<Address>()).filter(|list| !list.is_null())
}

/// X4 gives back the place `number` of `ship` in the zone at `zone`.
fn give_back(zone: Address, ship: u64, number: u64) {
    function::<BackFn>(BACK.0)(zone, ship, number);
}

/// The zone at `zone` gives back the places of the ships `goes` says yes to, and their lists have them no longer. `said`
/// gets each.
fn free(zone: Address, goes: impl Fn(u64) -> bool, mut said: impl FnMut(u64, u64)) {
    let runtime = zone.offset(component::RUNTIME_ID.offset).load_plain::<u64>();
    each(zone.offset(zone::RESERVATIONS), |ship, number| {
        if !goes(ship) {
            return;
        }
        give_back(zone, ship, number);
        if let Some(list) = registry::find(ship).map(Address::of).and_then(list_of) {
            clear(list, number, runtime);
        }
        said(ship, number);
    });
}

/// Every PC, in the same step: the object at `object` keeps no place any longer, wherever it was.
pub(super) fn settle(object: Address) {
    let Some(list) = list_of(object) else { return };
    let runtime = object.offset(component::RUNTIME_ID.offset).load_plain::<u64>();
    empty(list, |zone, number| {
        if let Some(zone) = zone_at(zone) {
            give_back(zone, runtime, number);
            count(&BACK_COUNT);
        }
    });
}

/// Every PC, in the step a sector with the `objects` is nobody's again: nobody keeps a place in it, and nobody in it keeps
/// one elsewhere.
pub(super) fn handed(objects: &[Cell<u64>]) {
    for own in objects.iter().filter_map(|own| registry::find(own.get())).map(Address::of) {
        settle(own);
    }
    for zone in objects.iter().filter_map(|own| zone_at(own.get())) {
        free(zone, |_| true, |_, _| count(&BACK_COUNT));
        if zone.offset(zone::RESERVATIONS + COUNT).load_plain::<u64>() != 0 {
            count(&LEFT);
        }
    }
}

/// Every PC, in the step the sector `sector` with the `objects` gets an owner: who is not in it keeps no place there.
pub(super) fn begin(sector: u64, objects: &[Cell<u64>]) {
    let is_outside = |ship: u64| {
        registry::find(ship).is_none_or(|own| local::sector_key(Address::of(own).value()) != sector)
    };
    for zone in objects.iter().filter_map(|own| zone_at(own.get())) {
        free(zone, is_outside, |ship, number| {
            count(&OUTSIDE);
            let key = leave::key_of(ship).unwrap_or(0);
            OUTSIDE_SUM.fetch_add(lockstep::mix(lockstep::mix(key ^ sector) ^ number), Relaxed);
        });
    }
}

/// The part of the `PERF_MORE` row.
pub(super) fn fields(row: &mut Row<'_>) {
    row.u64("sown_pk_back", BACK_COUNT.load(Relaxed));
    row.u64("sown_pk_outside", OUTSIDE.load(Relaxed));
    row.hex_u64("sown_pk_outside_sum", OUTSIDE_SUM.load(Relaxed));
    row.u64("sown_pk_left", LEFT.load(Relaxed));
}
