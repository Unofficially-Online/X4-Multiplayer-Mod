//! What a ship or a station carries for its weapons, and its drones: missiles, flares, mines, satellites, drones. X4
//! keeps them beside the holds, by the macro of the thing. A ship that fights in an owned sector uses them up on its
//! owner's PC alone. So the owner tells how many there are when the ship leaves the sector (`pieces`), when the sector
//! is handed over (`travel`), and before a yard fits the ship out, which works out what is missing from what it has
//! (`built`). Every PC, the owner too, sets that. Between these the other PCs may have other numbers, and nobody
//! looks, but for a station that works out what it needs: `supplied`, and for a yard that is asked for more: `gives`.
//! Which of its missiles a launcher has loaded goes with it: `loaded`. Drones in traffic that this PC alone has, a script's or
//! that of a deal, are not counted as out here: they come back where it is (`traffic`). Nor are those on their way home from any
//! other work: where they have come home already nobody would take them off that number again (`returning`). Nor are those that
//! cut a wreck up: that ends on every PC before anybody goes on with the ship (`takers`).
use core::ffi::CStr;
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use x4::data::{defensible, r#macro, macro_db, x4_map, x4_tree_node};
use x4::facts::Global;
use x4::{Address, Row, image, mem, registry};

use super::records::{self, Numbers};
use super::trade::holds;
use super::values::{self, Reader};
use super::yards::NO_KEY;
use super::{gives, leave, loaded, returning, supplied, takers, traffic};

/// X4's look into one of these lists: the list, where the macro stands. Where the number of it stands; a new one is 0.
type NumberFn = extern "C" fn(Address, Address) -> Address;
/// X4 takes some away: the ship, the macro, how many, only look, look into another list. How many there were not.
type TakeFn = extern "C" fn(Address, Address, u32, u8, u8) -> u32;
/// What sort of unit X4 has a macro for: one it does not look at, its kinds of units, the macro. 0: for none.
type SortFn = extern "C" fn(Address, Address, Address) -> u32;
/// The kind a ship carries of a drone that flies as another one: X4's table of units, the macro that flies.
type CarriedFn = extern "C" fn(Address, Address) -> Address;

/// See `NumberFn`.
const NUMBER: u32 = 0x31_35a0;
/// See `TakeFn`.
const TAKE: u32 = 0x4e_1e30;
/// See `SortFn`.
const SORT: u32 = 0x87_3860;
/// See `CarriedFn`.
const CARRIED: u32 = 0x87_3cc0;
/// They with the SHA-256 of their first 16 bytes, the same on 9.00 and 634655.
const CALLED: [(u32, &CStr); 4] = [
    (NUMBER, c"d62dc2c0107189f63b278d376a001c65efa871ee02276f7804ebc155e377af47"),
    (TAKE, c"fe10ee34f28d42b08e4f1d6a57b294290d644ea9c16077eab9b042078d2d0f52"),
    (SORT, c"6cb42534bba8b700da7d53d88af97884473fd0a84dd2e95423d08bdb14704f83"),
    (CARRIED, c"5bc92db67be6c37d0e3df4fe51817b7420f7069850419c5ab1e5f2d7608150e9"),
];

/// X4's table of units,
const UNITS: Global = Global { rva: 0x6cf_1830 };
/// where its kinds of units stand in it,
const KINDS: usize = 0x60;
/// the sort of those that carry goods,
const CARRIERS: u32 = 0x40;
/// and of those that build, and cut wrecks up (READING, 0x57ef50).
const BUILDERS: u32 = 0x80;

/// All of it,
const ALL: usize = defensible::AMMUNITION_STORAGE;
/// and the drones of these that are out.
const OUT: usize = 0x550;
/// Different things in one ship or station, at most.
pub(super) const THINGS: usize = 128;
/// Nodes from the root of X4's list down, at most.
const LEVELS: usize = 64;
/// Things one record tells.
pub(super) const EACH: usize = 3;
/// In a record: the ship has nothing but what follows.
const FIRST: u64 = 1;
/// In a record: on its owner's PC the ship goes on with what it has.
const GOES_ON: u64 = 2;
/// or this: X4 is to look at it when a yard gets a task for the ship, and nothing is set (`gives`).
const FOR_A_TASK: u64 = 4;

/// How many there are of a thing.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Thing {
    /// The hash of its macro's name.
    pub(super) name: u64,
    /// All,
    pub(super) all: u32,
    /// and how many of these are out.
    pub(super) out: u32,
}

impl Thing {
    /// No thing at all.
    pub(super) const NONE: Self = Self { name: 0, all: 0, out: 0 };

    /// See `NONE`.
    pub(super) fn is_none(&self) -> bool {
        *self == Self::NONE
    }
}

/// What one ship or station has.
#[derive(Clone, Copy)]
pub(super) struct Things {
    /// The things.
    all: [Thing; THINGS],
    /// How many.
    count: usize,
}

impl Things {
    /// None.
    pub(super) const fn new() -> Self {
        Self { all: [Thing::NONE; THINGS], count: 0 }
    }

    /// They.
    pub(super) fn all(&self) -> &[Thing] {
        &self.all[..self.count]
    }

    /// The thing `name`, a new one when there is none; None: no room.
    pub(super) fn thing(&mut self, name: u64) -> Option<&mut Thing> {
        let at = self.all().iter().position(|own| own.name == name).unwrap_or(self.count);
        let own = self.all.get_mut(at)?;
        if at == self.count {
            *own = Thing { name, all: 0, out: 0 };
            self.count += 1;
        }
        Some(own)
    }
}

/// Ships and stations told of by this PC,
static SENT: AtomicU64 = AtomicU64::new(0);
/// or set to what an owner told, on every PC the same.
static SET: AtomicU64 = AtomicU64::new(0);
/// Things there were more or less of.
static CHANGED: AtomicU64 = AtomicU64::new(0);
/// Told ships or stations that are not here.
static GONE: AtomicU64 = AtomicU64::new(0);
/// Things without a macro of that name here, or for which there was no room. They stay as they are.
static LEFT: AtomicU64 = AtomicU64::new(0);
/// What was set, as one number: the same on every PC.
static SUM: AtomicU64 = AtomicU64::new(0);

/// One more.
fn count(counter: &AtomicU64) {
    counter.fetch_add(1, Relaxed);
}

/// Another session begins.
pub(super) fn forget() {
    SUM.store(0, Relaxed);
}

/// X4's functions are those we know.
pub(super) fn prepared() -> bool {
    CALLED.iter().all(|&(rva, digest)| {
        image::mapped(rva) && mem::hash_ok_at(image::address(rva).as_c().cast_const(), 16, digest)
    }) && image::mapped(macro_db::global::INSTANCE.rva)
        && image::mapped(UNITS.rva)
}

/// X4's function at `rva`.
fn function<F: x4::facts::CFn>(rva: u32) -> F {
    image::address(rva).as_c_fn::<F>().expect("stores: X4's own function")
}

/// `each` macro and number in X4's list at `list`. False: `each` says so, or it is no list.
pub(super) fn walk(list: Address, each: &mut impl FnMut(Address, u32) -> bool) -> bool {
    below(list.offset(x4_map::proposed::ROOT).load_plain::<Address>(), LEVELS, each)
}

/// See `walk`: of the node `at` and those below it.
fn below(at: Address, levels: usize, each: &mut impl FnMut(Address, u32) -> bool) -> bool {
    if at.is_null() {
        return true;
    }
    levels != 0
        && below(at.offset(x4_tree_node::LEFT).load_plain::<Address>(), levels - 1, each)
        && each(
            at.offset(x4_tree_node::KEY).load_plain::<Address>(),
            at.offset(x4_tree_node::VALUE).load_plain::<u32>(),
        )
        && below(at.offset(x4_tree_node::RIGHT).load_plain::<Address>(), levels - 1, each)
}

/// The hash of the name of the macro at `thing`, X4's own key for it.
pub(super) fn name_of(thing: Address) -> Option<u64> {
    values::letters(thing, r#macro::NAME).map(|name| values::hash(name.bytes()))
}

/// This PC's macro whose name has the hash `name`.
pub(super) fn macro_of(name: u64) -> Option<Address> {
    let all = Some(image::load_global(&macro_db::global::INSTANCE)).filter(|all| !all.is_null())?;
    let node = values::entry(all.offset(macro_db::DATABASE_MAP), name)?;
    let own = node.offset(x4_tree_node::VALUE).load_plain::<Address>();
    Some(own).filter(|&own| name_of(own) == Some(name))
}

/// What the live ship or station `object` has, into `things`. None: more than there is room for, or one without a
/// name.
fn read(object: Address, things: &mut Things) -> Option<()> {
    read_but(object, returning::since(), things)
}

/// See `read`. Who is on the way `home` from a build then is at home; None: he is out until X4 has him back.
fn read_but(object: Address, home: Option<f64>, things: &mut Things) -> Option<()> {
    read_counted(object, things)?;
    if things.all().iter().any(|own| own.out != 0) {
        let mut is_home = |drone: Address, many: u32| {
            if let Some(thing) = name_of(drone).and_then(|name| things.thing(name)) {
                thing.out = thing.out.saturating_sub(many);
            }
        };
        traffic::drones_of(object, home, &mut is_home);
        if home.is_some() {
            returning::posted(object, |drone| is_home(drone, 1));
        }
        takers::at_work(object, &mut is_home);
    }
    Some(())
}

/// See `counted`.
fn read_counted(object: Address, things: &mut Things) -> Option<()> {
    things.count = 0;
    let mut add = |list: usize, set: fn(&mut Thing, u32)| {
        walk(object.offset(list), &mut |own, number| {
            number == 0
                || name_of(own).and_then(|name| things.thing(name)).map(|thing| set(thing, number)).is_some()
        })
    };
    let is_whole =
        add(ALL, |thing, number| thing.all = number) && add(OUT, |thing, number| thing.out = number);
    is_whole.then_some(())
}

/// A drone of the macro `thing` carries goods.
pub(super) fn is_carrier(thing: Address) -> bool {
    is_of(thing, CARRIERS)
}

/// X4 has a drone of the macro `thing` among those of this `sort`.
fn is_of(thing: Address, sort: u32) -> bool {
    let units = image::load_global(&UNITS);
    !units.is_null()
        && !thing.is_null()
        && function::<SortFn>(SORT)(Address::NULL, units.offset(KINDS), thing) == sort
}

/// Of the live `ship`, whose own work has no drones now: whoever builds, is out and is in no traffic that builds is at home from
/// now on. How many that were.
pub(super) fn builders_come_home(ship: Address) -> u32 {
    let mut out = [(Address::NULL, 0); EACH];
    let mut count = 0;
    walk(ship.offset(OUT), &mut |thing, many| {
        if let Some(place) = out.get_mut(count).filter(|_| many != 0 && is_of(thing, BUILDERS)) {
            *place = (thing, many);
            count += 1;
        }
        true
    });
    let mut all = 0;
    for &(thing, many) in &out[..count] {
        let mut builds = 0;
        traffic::builders_of(ship, |own, some| builds += if own == thing { some } else { 0 });
        let lost = nobodys(many, builds);
        comes_home(ship, thing, lost);
        all += lost;
    }
    all
}

/// Of `out` drones that X4 counts as out, where so many of them `build`: how many nothing has.
pub(super) const fn nobodys(out: u32, build: u32) -> u32 {
    out.saturating_sub(build)
}

/// The kind a ship counts a drone of the macro `thing` in, at home and out. One that carries goods may fly in another: it is
/// carried as the empty one and fetches a crate as the one for that, and X4 looks for the kind at home when it sends it and when it
/// ends (READING, 0x4db590, 0x44ad50).
/// X4 finds some kind for every other drone, too, so it is asked for these alone, as X4 does.
pub(super) fn carried(thing: Address) -> Address {
    kind_at_home(is_carrier(thing), thing, || {
        function::<CarriedFn>(CARRIED)(image::load_global(&UNITS), thing)
    })
}

/// See `carried`.
pub(super) fn kind_at_home(is_carrier: bool, flies: Address, carried: impl FnOnce() -> Address) -> Address {
    let own = if is_carrier { carried() } else { flies };
    if own.is_null() { flies } else { own }
}

/// `each` kind of drones that bring goods of which X4 counts some as out for the live ship or station `object`, and how many.
pub(super) fn carriers_out(object: Address, mut each: impl FnMut(Address, u32)) {
    walk(object.offset(OUT), &mut |thing, many| {
        if many != 0 && is_carrier(thing) {
            each(thing, many);
        }
        true
    });
}

/// So many drones of the kind `thing` X4 counts as out for the live ship or station `object`. None: it is no list.
pub(super) fn out_of(object: Address, thing: Address) -> Option<u32> {
    let mut many = 0;
    let mut look = |own, number| {
        many += if own == thing { number } else { 0 };
        true
    };
    walk(object.offset(OUT), &mut look).then_some(many)
}

/// What the live ship or station `object` has, None: see `read`.
pub(super) fn of(object: Address) -> Option<Things> {
    let mut things = Things::new();
    read(object, &mut things).map(|()| things)
}

/// The same with every drone out that builds or has built and is not at home yet: `yard_ends` counts these by itself.
pub(super) fn with_builders(object: Address) -> Option<Things> {
    let mut things = Things::new();
    read_but(object, None, &mut things).map(|()| things)
}

/// The same as X4 counts it: drones in traffic that this PC alone has are out as well. What X4 is to find for a moment is put
/// in the place of this (`supplied`), or it goes by the drones of this PC's own.
pub(super) fn counted(object: Address) -> Option<Things> {
    let mut things = Things::new();
    read_counted(object, &mut things).map(|()| things)
}

/// The live `object`, which has `own`, has `wanted` and nothing else.
pub(super) fn put_all(object: Address, own: &[Thing], wanted: &[Thing]) {
    each_apart(own, wanted, true, |own, wanted| put(object, own, wanted));
}

/// Of the thing `wanted` names, `object` has as many as it says, and `own` before.
fn put(object: Address, own: Thing, wanted: Thing) {
    let Some(thing) = macro_of(wanted.name) else {
        return count(&LEFT);
    };
    if wanted.all < own.all {
        function::<TakeFn>(TAKE)(object, thing, own.all - wanted.all, 0, 0);
    } else if wanted.all > own.all {
        number_in(object, ALL, thing).store_plain::<u32>(wanted.all);
    }
    if wanted.out != own.out {
        let out = number_in(object, OUT, thing);
        out.store_plain::<u32>(out_then(out.load_plain::<u32>(), own.out, wanted.out));
    }
}

/// X4's number of drones that are out, which is `counted` now, when `wanted` of them are to be out and `own` are: those in
/// a script's traffic stay counted in it until X4 gives them back.
pub(super) fn out_then(counted: u32, own: u32, wanted: u32) -> u32 {
    counted.saturating_sub(own).saturating_add(wanted)
}

/// The live `ship` has one of `thing` at least.
pub(super) fn has(ship: Address, thing: Address) -> bool {
    function::<TakeFn>(TAKE)(ship, thing, 1, 1, 0) == 0
}

/// The live `ship` has one of `thing` from now on. True: it had none.
pub(super) fn fill(ship: Address, thing: Address) -> bool {
    let had_none = !has(ship, thing);
    if had_none {
        number_in(ship, ALL, thing).store_plain::<u32>(1);
    }
    had_none
}

/// One drone more of the kind `thing` of the live `ship` is out from now on. True: all it had here were out, and it has one
/// more.
pub(super) fn goes_out(ship: Address, thing: Address) -> bool {
    let out = number_in(ship, OUT, thing);
    let many = out.load_plain::<u32>() + 1;
    out.store_plain::<u32>(many);
    let all = number_in(ship, ALL, thing);
    let had_none = all.load_plain::<u32>() < many;
    if had_none {
        all.store_plain::<u32>(many);
    }
    had_none
}

/// `many` drones of the kind `thing` of the live ship or station `object` are out no longer: the traffic they are in ends, and X4
/// does not give them back with it.
pub(super) fn comes_home(object: Address, thing: Address, many: u32) {
    if out_of(object, thing).is_some_and(|out| out != 0) {
        let out = number_in(object, OUT, thing);
        out.store_plain::<u32>(out.load_plain::<u32>().saturating_sub(many));
    }
}

/// Where the number of `thing` stands in the list `list` of `object`.
fn number_in(object: Address, list: usize, thing: Address) -> Address {
    number_at(object.offset(list), thing)
}

/// Where the number of `thing` stands in X4's list at `list`; a new one is 0.
pub(super) fn number_at(list: Address, thing: Address) -> Address {
    let thing = [thing];
    function::<NumberFn>(NUMBER)(list, Address::new(thing.as_ptr() as usize))
}

/// The live `object` with the key `key` has what `told` says and, when `is_all`, nothing else.
fn set_one(object: Address, key: u64, told: &[Thing], is_all: bool) {
    let mut own = Things::new();
    if read(object, &mut own).is_none() {
        return count(&LEFT);
    }
    each_apart(own.all(), told, is_all, |own, wanted| {
        count(&CHANGED);
        put(object, own, wanted);
    });
    marked(key, told);
}

/// `told` is what the object with the key `key` has for everybody.
fn marked(key: u64, told: &[Thing]) {
    let mark = |sum: u64, thing: &Thing| {
        super::built::more(sum, thing.name, u64::from(thing.all), u64::from(thing.out))
    };
    SUM.store(told.iter().fold(SUM.load(Relaxed) ^ key, mark), Relaxed);
}

/// `each` thing that is not as `told`: how it is, and how it shall be. What `told` does not name goes when `is_all`; one
/// there is none of is gone already.
pub(super) fn each_apart(own: &[Thing], told: &[Thing], is_all: bool, mut each: impl FnMut(Thing, Thing)) {
    let is_there = |thing: &&Thing| (thing.all, thing.out) != (0, 0);
    let is_named = |thing: &Thing| told.iter().any(|wanted| wanted.name == thing.name);
    for &thing in own.iter().filter(is_there).filter(|thing| is_all && !is_named(thing)) {
        each(thing, Thing { name: thing.name, all: 0, out: 0 });
    }
    for &wanted in told {
        let nothing = Thing { name: wanted.name, all: 0, out: 0 };
        let thing = own.iter().find(|thing| thing.name == wanted.name).copied().unwrap_or(nothing);
        if thing != wanted {
            each(thing, wanted);
        }
    }
}

/// Write `things` of the ship or station `key` into `out`; the bytes, None: no room.
pub(super) fn write_one(key: u64, things: &[Thing], out: &mut [u8]) -> Option<usize> {
    let words = [key as u32, (key >> 32) as u32, things.len() as u32];
    let each = things.iter().flat_map(|own| [own.name as u32, (own.name >> 32) as u32, own.all, own.out]);
    let mut used = 0;
    for word in words.into_iter().chain(each) {
        let end = used + size_of::<u32>();
        out.get_mut(used..end)?.copy_from_slice(&word.to_le_bytes());
        used = end;
    }
    Some(used)
}

/// The next ship or station in `from`, its things into `things`; its key, None: the bytes are not whole.
pub(super) fn read_one(from: &mut Reader<'_>, things: &mut Things) -> Option<u64> {
    things.count = 0;
    let key = from.long()?;
    for _ in 0..from.word()? {
        let name = from.long()?;
        *things.thing(name)? = Thing { name, all: from.word()?, out: from.word()? };
    }
    Some(key)
}

/// The owner: what the objects `runtimes` have, the launchers among them last, into `out`; the bytes, None when `out` is too small.
pub(super) fn write(runtimes: &[u64], out: &mut [u8]) -> Option<usize> {
    let mut things = Things::new();
    let mut used = 0;
    for &runtime in runtimes.iter().filter(|&&runtime| holds::is_holder(runtime)) {
        let Some((key, own)) = leave::key_with_drones(runtime).zip(registry::find(runtime)) else {
            continue;
        };
        if read(Address::of(own), &mut things).is_none() {
            count(&LEFT);
            continue;
        }
        used += write_one(key, things.all(), out.get_mut(used..)?)?;
        count(&SENT);
    }
    Some(used + loaded::write(runtimes, out.get_mut(used..)?)?)
}

/// Every PC, the owner too: set what `bytes` of `write` say. False: they are not whole.
pub(super) fn set(bytes: &[u8]) -> bool {
    set_in(bytes, |_| true)
}

/// The same for the objects `is_in` says yes to.
pub(super) fn set_in(bytes: &[u8], is_in: impl Fn(Address) -> bool) -> bool {
    let mut from = Reader(bytes);
    let mut told = Things::new();
    while !from.0.is_empty() {
        let Some(key) = read_one(&mut from, &mut told) else {
            return false;
        };
        let Some(object) = leave::here(key) else {
            count(&GONE);
            continue;
        };
        if !is_in(object) || loaded::put(object, told.all(), true) {
            continue;
        }
        set_one(object, key, told.all(), true);
        supplied::has(object, &told);
        count(&SET);
    }
    true
}

/// A PC that does not work the sector out, for a save (`saves`): the objects `is_in` says yes to have what `bytes` of `write`
/// say, and nothing is counted. False: they are not whole.
pub(super) fn copy(bytes: &[u8], is_in: impl Fn(Address) -> bool) -> bool {
    let mut from = Reader(bytes);
    let [mut told, mut own] = [const { Things::new() }; 2];
    while !from.0.is_empty() {
        let Some(key) = read_one(&mut from, &mut told) else {
            return false;
        };
        let here = leave::here(key).filter(|&object| is_in(object));
        let here = here.filter(|&object| !loaded::put(object, told.all(), false));
        if let Some(object) = here.filter(|&object| read(object, &mut own).is_some()) {
            put_all(object, own.all(), told.all());
        }
    }
    true
}

/// The owner, before a yard fits the live ship `ship` out, or of a station or a player's ship of its own, which `goes_on` with
/// what it has (`supplied`): tell what it has. False: it could not be told.
pub(super) fn tell(key: u64, ship: Address, goes_on: bool) -> bool {
    let mut things = Things::new();
    if read(ship, &mut things).is_none() {
        count(&LEFT);
        return true;
    }
    count(&SENT);
    told(key, things.all(), goes_on).all(|numbers| records::tell(records::STORES, &numbers))
}

/// The owner, before it tells that a yard gets a task for the live ship `ship`: what the ship has now. False: it could not be told.
pub(super) fn tell_with_a_task(key: u64, ship: Address) -> bool {
    let Some(things) = of(ship) else { return false };
    told(key, things.all(), false).all(|mut numbers| {
        numbers[1] |= FOR_A_TASK;
        records::tell(records::STORES, &numbers)
    })
}

/// How many records `count` things take.
pub(super) const RECORDS: usize = THINGS.div_ceil(EACH);

/// The records that the ship `key` has `things` and nothing else; see `goes_on`.
pub(super) fn told(key: u64, things: &[Thing], goes_on: bool) -> impl Iterator<Item = Numbers> {
    let on = if goes_on { GOES_ON } else { 0 };
    (0..things.len().div_ceil(EACH).max(1)).map(move |part| {
        let mut numbers = [key, NO_KEY | on | if part == 0 { FIRST } else { 0 }, 0, 0, 0, 0, 0, 0];
        for (pair, own) in numbers[2..].chunks_exact_mut(2).zip(things.iter().skip(part * EACH)) {
            pair[0] = own.name;
            pair[1] = NO_KEY | u64::from(own.all & 0x7fff_ffff) << 32 | u64::from(own.out);
        }
        numbers
    })
}

/// The things in one record of `told`, into `things`: whether the ship has nothing else but what comes next.
pub(super) fn things_in(numbers: &Numbers, things: &mut Things) -> bool {
    things.count = 0;
    for pair in numbers[2..].chunks_exact(2).filter(|pair| pair[1] != 0) {
        if let Some(thing) = things.thing(pair[0]) {
            (thing.all, thing.out) = ((pair[1] >> 32) as u32 & 0x7fff_ffff, pair[1] as u32);
        }
    }
    numbers[1] & FIRST != 0
}

/// A record of `told` says that its ship goes on with what it has on its owner's PC.
pub(super) fn goes_on(numbers: &Numbers) -> bool {
    numbers[1] & GOES_ON != 0
}

/// Every PC, in the step of a record of `told`: the ship or station has it.
pub(super) fn go(slot: u32, _: u8, numbers: &Numbers) {
    if numbers[1] & FOR_A_TASK != 0 {
        return gives::carries(slot, numbers);
    }
    let Some(ship) = leave::here(numbers[0]) else {
        return count(&GONE);
    };
    let mut things = Things::new();
    let is_all = things_in(numbers, &mut things);
    if supplied::tell(ship, things.all(), is_all, goes_on(numbers)) {
        marked(numbers[0], things.all());
    } else {
        set_one(ship, numbers[0], things.all(), is_all);
    }
    count(&SET);
}

/// The part of the BACKGROUND row.
pub(super) fn fields(row: &mut Row<'_>) {
    row.u64("sown_ab_sent", SENT.load(Relaxed));
    row.u64("sown_ab_set", SET.load(Relaxed));
    row.u64("sown_ab_changed", CHANGED.load(Relaxed));
    row.u64("sown_ab_gone", GONE.load(Relaxed));
    row.u64("sown_ab_left", LEFT.load(Relaxed));
    row.hex64("sown_ab_sum", SUM.load(Relaxed));
}
