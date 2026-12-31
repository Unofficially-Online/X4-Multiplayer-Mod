//! WHERE X4'S SCRIPTS LOOK FOR A ROCK, the same on every PC when a sector opens.
//! X4 finds a rock that stands by one of two lists: that of the field it is out of, or, for a piece of a broken one, that of the
//! region (0x767aa0 for the nearest, 0x7680a0 for all, READING). What a field makes comes at the end of its list. When nobody sees
//! a region any longer, X4 empties the lists (0x769bf0, 0xedc490, 0x767410): what nobody holds goes back into the field's store,
//! and what somebody holds stays where it is, in no list, for good. No script finds that again.
//! While a sector has an owner each PC has the region seen by the players it knows there, and unseen at another moment. So the same
//! rock stood on two PCs, found on one and passed over on the other. And those that were told came at the end of the list, which
//! was another order: of all it finds a miner takes the first of the weakest, and whole rocks of a kind are all as strong.
//! MEASURED (row 109, crew68, kit 0568, both logs and saves): X4 made a rock in 3,647 and one in 6,677 while player 1 was in the
//! sector 9e573, and miners held both when he left it, in 4,060 and 6,900. Player 2 came there in 8,300 and was told of both; the
//! sector opened in 8,902. In 9,308 a miner asked for the nearest ice. The two stood 18 and 20 km away, alike on both PCs by their
//! place, what is in them and how many hold them, and the cells' records were alike. Player 2's PC gave the first of them, player
//! 1's a new one out of a record, further away than both, and the game parted in 9,309. INFERENCE: that the two were in no list on
//! player 1's PC; no log says it.
//!
//! WHAT IS DONE. In the step a sector opens every PC takes all that is out of a region there out of those lists, and puts it back in
//! the order of the names: into the list of its field, or, when it is not of the field's kind, into that of its region. So what
//! was lost to X4's scripts on one PC is found again on all. X4 does the same with what it loads (0x7685b0). What came with a save
//! and has no field stays in no list, as there.
//!
//! In `PERF_SINCE`. The same on every PC: `sown_il_many`, things put in order, above 0 this stands; `sown_il_sum`, made of their
//! names and lists; `sown_il_loose`, those without a field. Each PC's own: `sown_il_lost`, things that were in no list here, above 0
//! on one PC THIS WAS NEEDED; `sown_il_us`, the longest time it took, in microseconds. MUST STAY 0: `sown_il_full`, sectors with
//! more than there is room for, where nothing was done, and `sown_il_short`, things without a name, or X4 had no memory for their
//! place.
//! Not covered: what stands in another sector of the same region keeps its place in the list, ahead of these; it lies too far away
//! for a miner's look.
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use x4::c::slice_mut;
use x4::data::{component, memory, region, region_spawn_source};
use x4::{Address, Cell, Row, gate, lockstep, os, registry};

use super::broken_off::{AllocateFn, BEFORE, KIND, LIST, MANY, PLACE, THING, frees, into_list};
use super::events::count;
use super::pieces::us_since;
use super::{leave, region_things};

/// Things out of regions in one sector, at most.
const ROOM: usize = 1 << 13;
/// Regions these are out of, at most,
const REGIONS: usize = 1 << 6;
/// and fields.
const FIELDS: usize = 1 << 9;
/// The sum's domain, "X4LFIELD".
const DOMAIN: u64 = 0x5834_4c46_4945_4c44;

/// The list a thing belongs into.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Home {
    /// None: X4 does not know its field.
    Loose,
    /// That of its field.
    Field,
    /// That of its region.
    Region,
}

/// A thing out of a region.
#[derive(Clone, Copy, Debug)]
pub(super) struct Thing {
    /// Its key.
    pub(super) key: u64,
    /// Itself,
    pub(super) own: Address,
    /// its region,
    pub(super) region: Address,
    /// and its field. NULL: X4 does not know it.
    pub(super) field: Address,
    /// Where it belongs.
    pub(super) home: Home,
    /// The place it had in a field's list, which has no list now. NULL: it was in none.
    pub(super) place: Address,
    /// It was in its region's list.
    pub(super) was_regions: bool,
}

impl Thing {
    /// None.
    const NONE: Self = Self {
        key: 0,
        own: Address::NULL,
        region: Address::NULL,
        field: Address::NULL,
        home: Home::Loose,
        place: Address::NULL,
        was_regions: false,
    };
}

/// The things of the sector that opens now.
static THOSE: [Cell<Thing>; ROOM] = [const { Cell::new(Thing::NONE) }; ROOM];

/// See the module's head for all of these.
static PUT: AtomicU64 = AtomicU64::new(0);
/// See `PUT`.
static SUM: AtomicU64 = AtomicU64::new(0);
/// See `PUT`.
static LOOSE: AtomicU64 = AtomicU64::new(0);
/// See `PUT`.
static LOST: AtomicU64 = AtomicU64::new(0);
/// See `PUT`.
static LONGEST: AtomicU64 = AtomicU64::new(0);
/// See `PUT`.
static FULL: AtomicU64 = AtomicU64::new(0);
/// See `PUT`.
static SHORT: AtomicU64 = AtomicU64::new(0);

/// Another session begins.
pub(super) fn forget() {
    [&PUT, &SUM, &LOOSE, &LOST, &LONGEST, &FULL, &SHORT].into_iter().for_each(|own| own.store(0, Relaxed));
}

/// The list of a thing of the kind `kind` out of a field of the kind `fields`; None: X4 does not know its field.
pub(super) fn home_of(kind: Address, fields: Option<Address>) -> Home {
    match fields {
        None => Home::Loose,
        Some(fields) if fields == kind => Home::Field,
        Some(_) => Home::Region,
    }
}

/// The live object at `own`, when it is out of a region. None: it is not, or it has no key.
fn read(own: Address) -> Option<Thing> {
    let source = region_things::source_of(own)?;
    let [region, field] = source.offset(region_spawn_source::REGION).load_plain::<[Address; 2]>();
    if region.is_null() {
        return None;
    }
    let runtime = own.offset(component::RUNTIME_ID.offset).load_plain::<u64>();
    let Some(key) = leave::key_by_all(runtime) else {
        count(&SHORT);
        return None;
    };
    let kind_at = |at: Address, offset: usize| at.offset(offset).load_plain::<Address>();
    let fields = (!field.is_null()).then(|| kind_at(field, KIND));
    let home = home_of(kind_at(own, component::MACRO), fields);
    Some(Thing { key, own, region, field, home, ..Thing::NONE })
}

/// Which of `all`, in the order of their addresses, is the one at `own`.
fn nth_of(all: &[Thing], own: Address) -> Option<usize> {
    all.binary_search_by_key(&own.value(), |thing| thing.own.value()).ok()
}

/// What of `all`, in the order of their addresses, stands in the list of `field` leaves it, and keeps its place. A place too many
/// goes to `spare`.
pub(super) fn leave_field(field: Address, all: &mut [Thing], mut spare: impl FnMut(Address, Address)) {
    let end = field.offset(LIST).load_plain::<Address>();
    if end.is_null() {
        return;
    }
    let mut at = end.load_plain::<Address>();
    while at != end {
        let [next, before, thing] = at.load_plain::<[Address; 3]>();
        if let Some(nth) = nth_of(all, thing) {
            before.store_plain(next);
            next.offset(BEFORE).store_plain(before);
            let many = field.offset(MANY);
            many.store_plain(many.load_plain::<u64>() - 1);
            if all[nth].place.is_null() {
                all[nth].place = at;
            } else {
                spare(at, thing);
            }
        }
        at = next;
    }
}

/// What of `all`, in the order of their addresses, stands in the region's list of runtime IDs at `list` leaves it. `find`: the live
/// object with a runtime ID.
pub(super) fn leave_region(list: Address, all: &mut [Thing], find: impl Fn(u64) -> Option<Address>) {
    let [begin, end] = list.load_plain::<[usize; 2]>();
    let mut to = begin;
    for from in (begin..end).step_by(size_of::<u64>()) {
        let runtime = Address::new(from).load_plain::<u64>();
        match find(runtime).and_then(|own| nth_of(all, own)) {
            Some(nth) => all[nth].was_regions = true,
            None => {
                Address::new(to).store_plain(runtime);
                to += size_of::<u64>();
            }
        }
    }
    list.offset(size_of::<usize>()).store_plain(to);
}

/// The place `at` goes to the end of the list of `field`.
pub(super) fn join_field(field: Address, at: Address) {
    let end = field.offset(LIST).load_plain::<Address>();
    let last = end.offset(BEFORE).load_plain::<Address>();
    at.store_plain([end, last]);
    last.store_plain(at);
    end.offset(BEFORE).store_plain(at);
    let many = field.offset(MANY);
    many.store_plain(many.load_plain::<u64>() + 1);
}

/// A place for `own` in a field's list, out of X4's memory, and one that holds it. None: X4 has no memory.
fn place_for(own: Address) -> Option<Address> {
    let allocate = memory::function::ALLOCATE.as_c_fn::<AllocateFn>();
    let at = allocate(PLACE, 0, 0, 0, memory::proposed::ALLOCATE_ALIGNMENT);
    if at.is_null() {
        return None;
    }
    at.offset(THING).store_plain(own);
    own.offset(component::REFERENCE_STATE).compare_exchange_i32(1, 2);
    own.offset(component::REFERENCE_COUNT).increment_i32();
    Some(at)
}

/// The place `at` is given back to X4, and `own` has one less that holds it.
fn give_back(at: Address, own: Address) {
    // Never the last one: who has it in the world holds it as well.
    own.offset(component::REFERENCE_COUNT).decrement_i32();
    frees(at, PLACE);
}

/// `thing` goes to the end of the list it belongs into. False: X4 has no memory for that.
fn comes_home(thing: &Thing) -> bool {
    if thing.home != Home::Field && !thing.place.is_null() {
        give_back(thing.place, thing.own);
    }
    match thing.home {
        Home::Loose => true,
        Home::Region => {
            let runtime = thing.own.offset(component::RUNTIME_ID.offset).load_plain::<u64>();
            into_list(thing.region.offset(region::OBJECTS), runtime)
        }
        Home::Field => {
            let place = Some(thing.place).filter(|at| !at.is_null()).or_else(|| place_for(thing.own));
            place.map(|at| join_field(thing.field, at)).is_some()
        }
    }
}

/// `sum` with one more thing: its key, and where it belongs.
pub(super) fn more(sum: u64, thing: &Thing) -> u64 {
    lockstep::mix(lockstep::mix(sum ^ thing.key) ^ thing.home as u64)
}

/// What `of` says of `all`, each one once, but for NULL, and how many there are. None: more than there is room for.
pub(super) fn each_once<const N: usize>(
    all: &[Thing],
    of: impl Fn(&Thing) -> Address,
) -> Option<([Address; N], usize)> {
    let (mut found, mut used) = ([Address::NULL; N], 0);
    for own in all.iter().map(of).filter(|own| !own.is_null()) {
        if !found[..used].contains(&own) {
            *found.get_mut(used)? = own;
            used += 1;
        }
    }
    Some((found, used))
}

/// Every PC, in the step a sector opens, with the runtime IDs of all that is in it.
pub(super) fn opens(objects: &[Cell<u64>]) {
    let from = os::performance_counter();
    let mut used = 0;
    for own in objects.iter().filter_map(|own| registry::find(own.get())).map(Address::of).filter_map(read) {
        let Some(to) = THOSE.get(used) else { return count(&FULL) };
        to.set(own);
        used += 1;
    }
    if used == 0 {
        return;
    }
    let all = slice_mut(THOSE[..used].as_ptr().cast::<Thing>().cast_mut(), used);
    let its = (each_once::<REGIONS>(all, |own| own.region), each_once::<FIELDS>(all, |own| own.field));
    let (Some((regions, many)), Some((fields, many_fields))) = its else { return count(&FULL) };
    all.sort_unstable_by_key(|thing| thing.own.value());
    // Only fields that things are out of: other kinds of fields have no such list.
    fields[..many_fields].iter().for_each(|&field| leave_field(field, all, give_back));
    let find = |runtime| registry::find(runtime).map(Address::of);
    regions[..many].iter().for_each(|own| leave_region(own.offset(region::OBJECTS), all, find));
    all.sort_unstable_by_key(|thing| thing.key);
    let mut sum = lockstep::seed(SUM.load(Relaxed) ^ DOMAIN, gate::tick(), used as u64, 0, 0, 0);
    for thing in all.iter() {
        let is_loose = thing.home == Home::Loose;
        LOOSE.fetch_add(is_loose.into(), Relaxed);
        LOST.fetch_add((!is_loose && thing.place.is_null() && !thing.was_regions).into(), Relaxed);
        SHORT.fetch_add((!comes_home(thing)).into(), Relaxed);
        sum = more(sum, thing);
    }
    SUM.store(sum, Relaxed);
    PUT.fetch_add(used as u64, Relaxed);
    LONGEST.fetch_max(us_since(from), Relaxed);
}

/// The part of the `PERF_SINCE` row.
pub(super) fn fields(row: &mut Row<'_>) {
    row.u64("sown_il_many", PUT.load(Relaxed)).hex_u64("sown_il_sum", SUM.load(Relaxed));
    row.u64("sown_il_loose", LOOSE.load(Relaxed)).u64("sown_il_lost", LOST.load(Relaxed));
    row.u64("sown_il_us", LONGEST.load(Relaxed)).u64("sown_il_full", FULL.load(Relaxed));
    row.u64("sown_il_short", SHORT.load(Relaxed));
}
