//! A PIECE OF A BROKEN ROCK that a record brings to the PCs that lack it (`region_things`).
//! When a rock breaks X4 makes its pieces, each of a small kind of its own (`fallen`), and they belong to the region the rock was
//! out of. In an owned sector the rock may have been there on the owner's PC alone, and its pieces are too, until a hand-over finds
//! them: they are told then as what else is out of a region. But the record named the field, and out of a field X4 makes the kind
//! that field is of: a whole rock.
//! MEASURED (row 182, row132-0563-red, kit 0563): player 1 shot a rock of crystal to pieces in 2,162, which player 2's PC did not
//! have. Told in 3,055, the four pieces were whole rocks of that kind there, by their weight and their shape, where player 1 saw
//! splinters. X4 gives a whole rock near a player places a miner shoots at, and a splinter none: three steps behind the opening
//! PC 2 made thirteen of them too many, with shared numbers, and the game parted. One had a crystal of its own there as well.
//! WHAT IS DONE. The record says the kind where it is not the field's: the upper half of X4's number for its name, beside the step.
//! X4's maker asks for the field's kind in one place (`strewn`) and gets the piece's there (`instead`). No crystal is rolled:
//! X4 does so for what it makes out of a field, never for a piece.
//! WHERE X4 KEEPS IT. What a field makes stands in the field's list. Out of that X4 takes back into the field's store what nobody
//! sees, and its scripts look there for rocks. A piece stands in the list of its region: there X4 ends it when nobody looks on and
//! nobody holds it (READING, 0x767410). So it goes from the one list into the other (`into_region`). When it ends by itself the
//! sector's turns say, as of all that has such an end (session/own_snap/tows_of.h).
//!
//! Rows in `PERF_FRESH`: `sown_bf_told`, records of things of another kind than their field's, and `sown_bf_sum`, made of them: the
//! same on every PC. `sown_bf_made`, those made here, each PC's own: above 0 the case has come and this stands. Must stay 0:
//! `sown_bf_nameless`, things told without their kind, for its name finds another one; `sown_bf_unknown`, kinds this PC does not
//! have, so the thing is not made; `sown_bf_astray`, things that were not in the field's list where X4 puts them, or for which the
//! region's list had no room (`MOST`).
//! Not covered: what is in a piece that is no rock; its record says it of rocks and wrecks only (`region_things::much_in`). And a
//! crate that falls out of anything but a rock on the owner's PC alone is out of no region: no record of this kind tells it.
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use x4::data::{component, macro_db, memory, region, x4_tree_node};
use x4::{Address, Cell, Row, gate, guard, image, lockstep};

use super::events::count;
use super::stores;

/// X4's memory: how much, three numbers that say nothing here, how it lies.
pub(super) type AllocateFn = extern "C" fn(usize, usize, usize, usize, u32) -> Address;
/// X4 gives memory back: where it is, and how much.
type FreesFn = extern "C" fn(Address, usize);

/// In a field: the kind of what it makes (0xedee30),
pub(super) const KIND: usize = 0x1118;
/// the list of what it has made, the place of its end,
pub(super) const LIST: usize = 0x90;
/// and how many stand there.
pub(super) const MANY: usize = 0x98;
/// In a place of that list: the one before,
pub(super) const BEFORE: usize = 8;
/// what stands there,
pub(super) const THING: usize = 0x10;
/// and its size.
pub(super) const PLACE: usize = 0x18;
/// Places one below the other in X4's tree of kinds, at most.
const DEPTH: usize = 128;
/// Numbers a region's list has room for when it gets some here first,
const FEW: usize = 8;
/// and those it can have here, at most: a longer list's memory X4 keeps in another way.
const MOST: usize = 511;
/// The domain of `SUM`, "X4LPIECE".
const DOMAIN: u64 = 0x5834_4c50_4945_4345;

/// The kind X4 makes now in the place of the field's. NULL: the field's.
static INSTEAD: Cell<Address> = Cell::new(Address::NULL);

/// Records of things of another kind than their field's: the same on every PC,
static TOLD: AtomicU64 = AtomicU64::new(0);
/// and made of all of them: the same on every PC.
static SUM: AtomicU64 = AtomicU64::new(0);
/// Those made here.
static MADE: AtomicU64 = AtomicU64::new(0);
/// Things told as of the field's kind, though they are not. MUST STAY 0.
static NAMELESS: AtomicU64 = AtomicU64::new(0);
/// Kinds this PC does not have. MUST STAY 0.
static UNKNOWN: AtomicU64 = AtomicU64::new(0);
/// Things that did not stand at the end of their field's list, or have no place in the region's. MUST STAY 0.
static ASTRAY: AtomicU64 = AtomicU64::new(0);

/// Another session begins.
pub(super) fn forget() {
    INSTEAD.set(Address::NULL);
    [&TOLD, &SUM, &MADE, &NAMELESS, &UNKNOWN, &ASTRAY].iter().for_each(|own| own.store(0, Relaxed));
}

/// The upper half of X4's number for a name.
pub(super) const fn half(name: u64) -> u32 {
    (name >> 32) as u32
}

/// The first place in the tree below `anchor` whose number has the upper half `half`.
pub(super) fn first_with(anchor: Address, half: u32) -> Option<Address> {
    let mut at = anchor.offset(x4_tree_node::LEFT).load_plain::<Address>();
    let mut first = None;
    for _ in 0..DEPTH {
        if at.is_null() {
            break;
        }
        let own = self::half(at.offset(x4_tree_node::KEY).load_plain::<u64>());
        if own == half {
            first = Some(at);
        }
        let next = if own < half { x4_tree_node::RIGHT } else { x4_tree_node::LEFT };
        at = at.offset(next).load_plain::<Address>();
    }
    first
}

/// This PC's kind whose number has the upper half `half`.
fn kind_with(half: u32) -> Option<Address> {
    let all = Some(image::load_global(&macro_db::global::INSTANCE)).filter(|all| !all.is_null())?;
    let place = first_with(all.offset(macro_db::DATABASE_MAP), half)?;
    Some(place.offset(x4_tree_node::VALUE).load_plain::<Address>()).filter(|own| !own.is_null())
}

/// What a record says of the kind of the live `thing`, which is out of `field`; 0: it is the field's own.
pub(super) fn told_as(thing: Address, field: Address) -> u32 {
    let [own, fields] =
        [thing.offset(component::MACRO), field.offset(KIND)].map(|at| at.load_plain::<Address>());
    if own == fields {
        return 0;
    }
    let half = stores::name_of(own).map_or(0, half);
    // Two names can have one half, and the others find the first of them.
    if half == 0 || kind_with(half) != Some(own) {
        count(&NAMELESS);
        return 0;
    }
    half
}

/// Every PC: the record of the thing with the key `key`, told in step `tick`, says `half` of its kind.
pub(super) fn notes(key: u64, half: u32, tick: u64) {
    if half != 0 {
        count(&TOLD);
        SUM.store(lockstep::seed(SUM.load(Relaxed) ^ DOMAIN, tick, key, half.into(), 0, 0), Relaxed);
    }
}

/// The kind a record says; NULL: the field's own. None: this PC does not have it.
pub(super) fn kind_of(half: u32) -> Option<Address> {
    if half == 0 {
        return Some(Address::NULL);
    }
    let kind = kind_with(half);
    UNKNOWN.fetch_add(kind.is_none().into(), Relaxed);
    kind
}

/// In `run` X4 makes `kind` out of a field, whatever that is of; NULL: what it is of.
pub(super) fn made_as<R: Default>(kind: Address, run: impl FnOnce() -> R) -> R {
    INSTEAD.set(kind);
    guard::finally(run, || INSTEAD.set(Address::NULL))
}

/// X4 makes a piece now (`made_as`).
pub(super) fn is_piece() -> bool {
    gate::on_frame_thread() && !INSTEAD.get().is_null()
}

/// What X4 makes where it asks for `kind`.
pub(super) fn instead(kind: Address) -> Address {
    if is_piece() { INSTEAD.get() } else { kind }
}

/// `thing` stands in the list of `field` no longer, where X4 has just put it at the end. The place it had, which goes back to X4.
/// None: something else stands there.
pub(super) fn leaves(field: Address, thing: Address) -> Option<Address> {
    let end = field.offset(LIST).load_plain::<Address>();
    let last = end.offset(BEFORE).load_plain::<Address>();
    if last == end || last.offset(THING).load_plain::<Address>() != thing {
        return None;
    }
    let before = last.offset(BEFORE).load_plain::<Address>();
    before.store_plain(end);
    end.offset(BEFORE).store_plain(before);
    let many = field.offset(MANY);
    many.store_plain(many.load_plain::<u64>() - 1);
    Some(last)
}

/// How many numbers a full list of `many` has room for next. None: it would be too long.
pub(super) fn room_after(many: usize) -> Option<usize> {
    let more = (2 * many).max(FEW).min(MOST);
    (more > many).then_some(more)
}

/// The full list of numbers at `list` gets more room, out of X4's memory. False: there is none.
fn grows(list: Address) -> bool {
    let [begin, end, room] = list.load_plain::<[usize; 3]>();
    let [many, bytes] = [(end - begin) / size_of::<u64>(), room - begin];
    let Some(more) = room_after(many) else { return false };
    let allocate = memory::function::ALLOCATE.as_c_fn::<AllocateFn>();
    let to = allocate(more * size_of::<u64>(), 0, 0, 0, memory::proposed::ALLOCATE_ALIGNMENT);
    if to.is_null() {
        return false;
    }
    let at = |from: Address, nth: usize| from.offset(nth * size_of::<u64>());
    (0..many).for_each(|nth| at(to, nth).store_plain(at(Address::new(begin), nth).load_plain::<u64>()));
    list.store_plain([to, at(to, many), at(to, more)]);
    if begin != 0 {
        frees(Address::new(begin), bytes);
    }
    true
}

/// X4 gets back the `bytes` at `at`.
pub(super) fn frees(at: Address, bytes: usize) {
    let own = image::address(memory::rva::OPERATOR_DELETE_SIZED).as_c_fn::<FreesFn>();
    own.expect("broken_off: X4's memory")(at, bytes);
}

/// `runtime` goes to the end of X4's list of numbers at `list`. False: that is full.
pub(super) fn goes_into(list: Address, runtime: u64) -> bool {
    let [_, end, room] = list.load_plain::<[usize; 3]>();
    let has_room = end < room;
    if has_room {
        Address::new(end).store_plain(runtime);
        list.offset(size_of::<usize>()).store_plain(end + size_of::<u64>());
    }
    has_room
}

/// X4 has made the live `thing`, a piece, out of `field` of `own`, a region: it stands in the region's list now, as X4's own do.
pub(super) fn into_region(thing: Address, field: Address, own: Address) {
    count(&MADE);
    let Some(place) = leaves(field, thing) else { return count(&ASTRAY) };
    // The list held it.
    thing.offset(component::REFERENCE_COUNT).decrement_i32();
    frees(place, PLACE);
    let runtime = thing.offset(component::RUNTIME_ID.offset).load_plain::<u64>();
    if !into_list(own.offset(region::OBJECTS), runtime) {
        count(&ASTRAY);
    }
}

/// `runtime` goes to the end of X4's list of numbers at `list`, which gets more room when it is full. False: it can not.
pub(super) fn into_list(list: Address, runtime: u64) -> bool {
    goes_into(list, runtime) || grows(list) && goes_into(list, runtime)
}

/// The part of the `PERF_FRESH` row.
pub(super) fn young_fields(row: &mut Row<'_>) {
    row.u64("sown_bf_told", TOLD.load(Relaxed)).hex_u64("sown_bf_sum", SUM.load(Relaxed));
    row.u64("sown_bf_made", MADE.load(Relaxed)).u64("sown_bf_nameless", NAMELESS.load(Relaxed));
    row.u64("sown_bf_unknown", UNKNOWN.load(Relaxed)).u64("sown_bf_astray", ASTRAY.load(Relaxed));
}
