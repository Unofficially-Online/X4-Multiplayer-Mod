//! THE PARTS OF A BODY STAND IN ONE ORDER ON EVERY PC. A big ship is two bodies for the physics, and each is a list of the solid
//! parts of all that hangs on it. When a hit touches several of them they are worked out in the order of their places in that list
//! (determinism/physics/shape_order), so another order is another push in the last digits.
//! X4 lists them as the ship's tree has them when it makes the body. But when somebody comes near a room of the ship, or leaves
//! it (a level of 9 or more, and below), it takes that room's parts out and puts them in again, at the end (READING, 0x753480,
//! 0xc2660, 0x747760). In a sector with an owner that happens on one PC alone, and nothing told of it.
//! MEASURED (suit64-first, kit 0564, both logs): in all five posings of player 1's battleship from 5,051 to 5,315 its second body
//! had the same 156 parts at the same places, and the ten of its bridge were number 1 to 10 on PC 1 and 95 to 104 on PC 2, where the
//! ship had fallen below that level and risen again. The number of all shapes was unlike from there to the end of the game,
//! and in seven other games the bridge was number 1 on both.
//!
//! So where every PC has the parts of a body posed in the same step (`poses`), they are put in one order first: what the body
//! is of comes first, then what hangs on it by the keys all PCs know, and last what has none; the parts of one thing stay as X4 has
//! them. The refresh behind it has X4 forget what the body touched, as it does when it changes the list itself.
//! `sown_po_sorted`: bodies whose parts stood otherwise here, each PC's own: another number on one PC says that this was needed.
//! `sown_po_order` (in `poses`): the parts' order behind it, the same on every PC. `sown_po_unsorted` must stay 0: too many parts,
//! or X4 has them otherwise, and nothing was changed.
//! A late join has an order of its own for it, on every PC in its step (session/join/join/parts.h): the next posing puts this one.
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use x4::data::jolt_mutable_compound_shape::proposed::{
    SUB_SHAPE_COUNT, SUB_SHAPE_SIZE, SUB_SHAPES, function::CALCULATE_SUB_SHAPE_BOUNDS,
};
use x4::data::x_phys_child_shape::proposed::PHYSICS_CHILD_SHAPE_PART;
use x4::data::{component, jolt_shape, physics_record};
use x4::{Address, Cell, Row};

use super::events::count;
use super::leave;

/// X4's own: the compound, the first of its parts whose bounds are worked out anew, and how many.
type BoundsFn = extern "C" fn(Address, u32, u32);
/// One place of the list, as it is.
type Place = [u8; SUB_SHAPE_SIZE as usize];
/// Where a part goes: what the body is of, what has a key, or what has none; that key; and its number before.
type Stands = (u8, u64, u32);

/// A body has at most so many parts.
const MOST: usize = 1 << 13;
/// The second kind of a shape that stands for a part of a thing of X4's (`JPH::EShapeSubType`, a byte behind the first).
const OF_A_THING: u8 = 0x10;

/// The parts of one body in their new order,
static NEW: [Cell<Stands>; MOST] = [const { Cell::new((0, 0, 0)) }; MOST];
/// and the list as it was.
static OLD: [Cell<Place>; MOST] = [const { Cell::new([0; SUB_SHAPE_SIZE as usize]) }; MOST];

/// See `sown_po_sorted`
static SORTED: AtomicU64 = AtomicU64::new(0);
/// and `sown_po_unsorted`.
static LEFT: AtomicU64 = AtomicU64::new(0);

/// Another session begins.
pub(super) fn forget() {
    [&SORTED, &LEFT].into_iter().for_each(|own| own.store(0, Relaxed));
}

/// Every PC between two steps, before the shape is refreshed: the parts in `compound`, the shape of the body with this `record`,
/// are put in order.
pub(super) fn settle(record: Address, compound: Address) {
    let Some(owner) = record.offset(physics_record::proposed::OWNER).read::<Address>() else { return };
    let owner = owner.offset(component::RUNTIME_ID.offset).read::<u64>().unwrap_or(0);
    let bounds = |many| CALCULATE_SUB_SHAPE_BOUNDS.as_c_fn::<BoundsFn>()(compound, 0, many);
    match in_order(compound, owner, leave::key_by_all, bounds) {
        Some(true) => count(&SORTED),
        Some(false) => {}
        None => count(&LEFT),
    }
}

/// See `settle`; `owner`: the runtime ID of what the body is of. Whether they stood otherwise, and then `bounds` was called with how
/// many they are. None: nothing was changed.
pub(super) fn in_order(
    compound: Address,
    owner: u64,
    key: impl Fn(u64) -> Option<u64>,
    bounds: impl FnOnce(u32),
) -> Option<bool> {
    let many = compound.offset(SUB_SHAPE_COUNT).read::<u64>()? as usize;
    if many < 2 {
        return Some(false);
    }
    let list = compound.offset(SUB_SHAPES).read::<Address>().filter(|list| !list.is_null())?;
    let new = NEW.get(..many)?;
    let place = |at: usize| list.offset(at * size_of::<Place>());
    let (mut last, mut is_sorted) = ((owner, (0, 0)), true);
    for (at, to) in new.iter().enumerate() {
        let of = thing(place(at).read::<Address>()?).unwrap_or(owner);
        if of != last.0 {
            let rank = if of == owner { (0, 0) } else { key(of).map_or((2, 0), |key| (1, key)) };
            is_sorted &= last.1 <= rank;
            last = (of, rank);
        }
        to.set((last.1.0, last.1.1, at as u32));
    }
    if is_sorted {
        return Some(false);
    }
    for (at, old) in OLD[..many].iter().enumerate() {
        old.set(place(at).read::<Place>()?);
    }
    x4::c::slice_mut(new.as_ptr().cast::<Stands>().cast_mut(), many).sort_unstable();
    for (at, own) in new.iter().enumerate() {
        place(at).store_plain(OLD[own.get().2 as usize].get());
    }
    bounds(many as u32);
    Some(true)
}

/// The runtime ID of the thing the part `shape` is of; None: it is no such part, and goes with what the body is of.
pub(super) fn thing(shape: Address) -> Option<u64> {
    let is_one = u32::from(shape.offset(jolt_shape::proposed::TYPE).read::<u8>()?)
        == jolt_shape::proposed::TYPE_DECORATED
        && shape.offset(jolt_shape::proposed::SUBTYPE.offset).read::<u8>()? == OF_A_THING;
    is_one.then(|| shape.offset(PHYSICS_CHILD_SHAPE_PART).read::<u64>()).flatten()
}

/// Its part of the `PERF_FRESH` row.
pub(super) fn fields(row: &mut Row<'_>) {
    row.u64("sown_po_sorted", SORTED.load(Relaxed)).u64("sown_po_unsorted", LEFT.load(Relaxed));
}
