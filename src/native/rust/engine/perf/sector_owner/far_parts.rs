//! THE SECOND BODY OF A SHIP NOBODY IS NEAR HAS THE SAME PARTS ON EVERY PC (row 449).
//! A ship is two bodies for the physics, and the second is the one a bullet meets: its hull and, while somebody is near (a level
//! of 9 or more), the solid parts of all that hangs on it (`bare`). X4 makes that body so for the level the ship has then. Later it
//! takes a part out and puts it in again when the part's level goes over 9 in either direction, but only while the part is in
//! the world (READING, 0x753480, 0x747760). A ship that changes its zone is out of it for a moment, at level 1. So one that is
//! near before and far behind it goes from 9 to 1 out of the world and from 1 to 8 in it: neither takes anything out, and it keeps
//! all its parts for as long as it stays far. What a far ship has hangs on its past, and in a sector with an owner that is
//! each PC's own.
//! MEASURED (floors420-0591, kit 0591, both logs and both damage rings): 9e573 opened in 6,215, and of its 877 ships seven had the
//! hull alone on PC 1 and all parts on PC 2. Until 6,297 nobody shot at one of them. Then a corvette was hit, twice and alike on
//! both PCs, for the first time, and of 606 ships it was the only one to move otherwise in 6,298: its turning by one last digit.
//! The body was made at level 8 on PC 1 and at 9 on PC 2.
//!
//! So where every PC has the parts of a body posed in the same step (`poses`), X4 first puts in what a far ship's second body gets
//! when it makes one, and then takes out all that was in it: what is there goes by the level the ship has now. In this order, for
//! the shape of a body that lives must not be empty for a moment (asked for by share-audit), and the parts of some ships are all
//! the ship's own. X4 finds a part by the thing it is of; so the old ones are of none meanwhile, and that is what it is asked to
//! take out. A body with one part alone is as X4 makes it and is left.
//! `sown_fb_far`: second bodies of ships that were far, and `sown_fb_sum`, one number of which ships, their levels and how many
//! parts they have behind it: the same on every PC; unlike says that a level is, or that a part is still there on one PC alone.
//! `sown_fb_ships`: those that had parts too many here, and `sown_fb_parts`, how many: each PC's own, above 0 on one PC alone says
//! that this was needed. `sown_fb_full` must stay 0: there was no room, or X4 put nothing in, and all was left as it was.
//! `sown_fb_us`: the longest for one ship. In the log of a test (check=true) `f`, the ship's key and the step: four letters each
//! for the parts it had, those it has, its level and the things they were of.
//! A ship somebody is near has all of them, see `near_parts`.
//! Not covered: other things with a second body than ships, a station's halls among them; and a far ship in a sector that never
//! had an owner may have more than its hull as well, but it has it on every PC.
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use x4::data::jolt_mutable_compound_shape::proposed::{SUB_SHAPE_COUNT, SUB_SHAPE_SIZE, SUB_SHAPES};
use x4::data::x_phys_child_shape::proposed::PHYSICS_CHILD_SHAPE_PART;
use x4::data::x_phys_child_shape::proposed::function::TAKE_OUT;
use x4::data::{component, physics_record, positional};
use x4::{Address, Cell, Row, gate, lockstep, os, registry};

use super::events::count;
use super::pieces::us_since;
use super::{asks, guided, hangs, inert, part_order, pilot, poses};

/// X4's own: every part of a thing goes out of a shape, or every part that is of none.
pub(super) type TakeFn = extern "C" fn(Address, Address);
/// X4's own: the parts a thing has go into the shape of what it hangs on: the thing, that, the shape, 0, and 1 for a second body.
pub(super) type PutFn = extern "C" fn(Address, Address, Address, u8, u8);

/// From this level on somebody is near, and all parts are in.
pub(super) const NEAR: u32 = 9;
/// The things that have parts in one body, at most,
const MOST: usize = 1 << 9;
/// and the parts.
const MOST_PARTS: usize = 1 << 12;
/// The letter of the lines.
const LETTER: u8 = b'f';
/// What the number is made of, "X4LFARPT".
const DOMAIN: u64 = 0x5834_4c46_4152_5054;

/// The things in the body at work, by runtime ID,
static THINGS: [Cell<u64>; MOST] = [const { Cell::new(0) }; MOST];
/// and which of them each of its parts is of.
static PARTS: [Cell<u64>; MOST_PARTS] = [const { Cell::new(0) }; MOST_PARTS];

/// See the head.
static FAR: AtomicU64 = AtomicU64::new(0);
static SUM: AtomicU64 = AtomicU64::new(0);
static SHIPS: AtomicU64 = AtomicU64::new(0);
static OUT: AtomicU64 = AtomicU64::new(0);
static FULL: AtomicU64 = AtomicU64::new(0);
static US: AtomicU64 = AtomicU64::new(0);

/// Another session begins.
pub(super) fn forget() {
    [&FAR, &SUM, &SHIPS, &OUT, &FULL, &US].into_iter().for_each(|own| own.store(0, Relaxed));
}

/// Its part of the `PERF_NOW` row.
pub(super) fn since_fields(row: &mut Row<'_>) {
    row.u64("sown_fb_far", FAR.load(Relaxed)).hex64("sown_fb_sum", SUM.load(Relaxed));
    row.u64("sown_fb_ships", SHIPS.load(Relaxed)).u64("sown_fb_parts", OUT.load(Relaxed));
    row.u64("sown_fb_full", FULL.load(Relaxed)).u64("sown_fb_us", US.load(Relaxed));
}

/// Every PC between two steps, before the shape in `holder` is refreshed: that of the body with this `record`, which is of the
/// thing with this `key`, in a sector that is everybody's.
pub(super) fn settle(record: Address, holder: Address, key: u64) {
    let owner = record.offset(physics_record::proposed::OWNER).read::<Address>().filter(|own| !own.is_null());
    let Some(ship) = owner.filter(|&own| inert::is_second(record) && pilot::is_ship(own)) else { return };
    let level = ship.offset(component::ATTENTION.offset).load_plain::<u32>();
    let Some(compound) = poses::shape_in(holder).filter(|_| level < NEAR) else { return };
    let from = os::performance_counter();
    let had = parts_in(compound);
    let mut many = 0;
    if had > 1 {
        many = loosen(compound, hangs::runtime_of(ship), &PARTS, &THINGS).unwrap_or(0);
        if many == 0 || !anew(compound, holder, ship, &THINGS[..many], had) {
            count(&FULL);
        }
    }
    let has = parts_in(compound);
    if has < had {
        count(&SHIPS);
        OUT.fetch_add(had - has, Relaxed);
        let words = guided::packed([had, has, level.into(), many as u64].map(|own| own.min(0xffff)));
        asks::of_ship(LETTER, key, gate::tick() as u32, words, 0);
    }
    US.fetch_max(us_since(from), Relaxed);
    if key != poses::NAMELESS {
        count(&FAR);
        SUM.fetch_add(lockstep::seed(DOMAIN, gate::tick(), key, level.into(), has, 0), Relaxed);
    }
}

/// The parts that are in the shape in `holder`, `had` of them in `compound`, go, and those of `things` come as X4 has them for a
/// second body of `ship` now. The new ones first: at no time is the shape of a body that lives empty. False: X4 put nothing in,
/// and all is as it was.
fn anew(compound: Address, holder: Address, ship: Address, things: &[Cell<u64>], had: u64) -> bool {
    for own in things.iter().filter_map(|own| registry::find(own.get())).map(Address::of) {
        let put = own.load_plain::<Address>().offset(positional::proposed::slot::PUT_IN_SHAPE.offset());
        if let Some(put) = put.load_plain::<Address>().as_c_fn::<PutFn>() {
            put(own, ship, holder, 0, 1);
        }
    }
    if parts_in(compound) <= had {
        tie(compound, &PARTS[..had as usize]);
        return false;
    }
    TAKE_OUT.as_c_fn::<TakeFn>()(holder, Address::NULL);
    true
}

/// How many parts there are in `compound`.
pub(super) fn parts_in(compound: Address) -> u64 {
    compound.offset(SUB_SHAPE_COUNT).read::<u64>().unwrap_or(0)
}

/// Where the part number `at` of `compound` says what thing it is of.
pub(super) fn says(compound: Address, at: usize) -> Option<Address> {
    let list = compound.offset(SUB_SHAPES).read::<Address>().filter(|list| !list.is_null())?;
    let part = list.offset(at * SUB_SHAPE_SIZE as usize).read::<Address>()?;
    part_order::thing(part).map(|_| part.offset(PHYSICS_CHILD_SHAPE_PART))
}

/// No part of `compound` is of a thing any more: `parts` has what each was of, and `things` each of these once, `ship` first. How
/// many things; None: there is no room, or a part is of nothing X4 could put in again, and nothing was changed.
pub(super) fn loosen(
    compound: Address,
    ship: u64,
    parts: &[Cell<u64>],
    things: &[Cell<u64>],
) -> Option<usize> {
    let parts = parts.get(..parts_in(compound) as usize)?;
    things.first()?.set(ship);
    let mut many = 1;
    for (at, part) in parts.iter().enumerate() {
        let own = says(compound, at)?.read::<u64>().filter(|&own| own != 0)?;
        part.set(own);
        if !things[..many].iter().any(|other| other.get() == own) {
            things.get(many)?.set(own);
            many += 1;
        }
    }
    (0..parts.len()).filter_map(|at| says(compound, at)).for_each(|own| own.store_plain(0_u64));
    Some(many)
}

/// The first parts of `compound` are of those things again.
pub(super) fn tie(compound: Address, parts: &[Cell<u64>]) {
    for (at, own) in parts.iter().enumerate() {
        if let Some(to) = says(compound, at) {
            to.store_plain(own.get());
        }
    }
}
