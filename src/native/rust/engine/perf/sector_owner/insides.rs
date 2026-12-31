//! What a station's prices hang on beside what it has, for the log of a test. X4 makes a price of the wares a station has, of
//! what it is to have at most, and of how long a ware has been lacking (READING); it keeps the second it began to lack at the
//! module that makes something of it, at the slot of a build that waits, or at the station itself.
//!
//! MEASURED: in two games a station in an owned sector asked other prices on one PC than on the other, for the same wares and
//! the same amounts, and nothing else was unlike (test-meets-0517, step 3,118 of its fourth world; near17-long, 29,700 and
//! 32,623). None of the numbers there were says which of those it was. So the word of a renewal (`asks::renewed`) has a
//! fourth part: four short numbers in one, as `trade::offers` has them.
//! And a fifth: MEASURED (a recorded game on kit 0533, step 1,569): the last of the four alone was unlike, and nothing said whether
//! that was a slot's list or one of the station's own two sets, nor since when. So these stand there one by one, with the
//! latest second in any of them: the two PCs' say between which looks it was.
use x4::data::{component, container};
use x4::{Address, lockstep};

use super::drops::amounts;
use super::idles::Kind;
use super::trade::deal;
use super::{Decides, built, decides, leave, local};

/// A module that makes wares: what it does and which of its wares it is at,
const DOES: [usize; 2] = [0x3f0, 0x3a8];
/// when that is over and since when it stands still,
const TIMES: [usize; 2] = [0x390, 0x398];
/// and the first and the end of what it can make, each with three lists of seconds.
const ITEMS: usize = 0x3d8;
/// Bytes of one,
const ITEM: usize = 0x60;
/// where its lists are,
const ITEM_LISTS: [usize; 3] = [0x40, 0x48, 0x50];
/// and how many there are at most.
const ITEMS_MAX: usize = 64;
/// A station: its two sets of lists of seconds, null without any,
const SETS: [usize; 2] = [0xaa8, 0xab0];
/// and where the lists of one are.
const SET_LISTS: [usize; 3] = [0, 8, 0x10];
/// Whose a list of a set is, above its place in the set: by the sets' own places two lists of the one would be two of the other.
const SET_AT: u32 = 16;
/// What its people add to what a module makes, and a factor of its own,
const PEOPLE: [usize; 2] = [0xa48, 0xac8];
/// and until when the first holds.
const PEOPLE_UNTIL: usize = 0xa28;

/// One short number of the list at `list`, which hangs on `whose`, in any order of its wares; null: nothing is in it.
pub(super) fn list_sum(whose: u64, list: Address) -> u16 {
    let wares = (!list.is_null()).then(|| amounts(list)).into_iter().flatten();
    wares.fold(0, |sum, (ware, number)| {
        let ware = deal::ware_key(ware).unwrap_or(0);
        sum.wrapping_add(lockstep::seed(whose, ware, number.into(), 0, 0, 0) as u16)
    })
}

/// The lists whose addresses stand at `places` of `object`, as `list_sum` has each.
fn lists_sum(whose: u64, object: Address, places: &[usize]) -> u16 {
    let list = |&place: &usize| list_sum(whose ^ place as u64, object.offset(place).load_plain::<Address>());
    places.iter().map(list).fold(0, u16::wrapping_add)
}

/// The two sets of the station `station`: null without any.
fn sets(station: Address) -> [Address; 2] {
    SETS.map(|at| station.offset(at).load_plain::<Address>())
}

/// One short number of each of the two sets of the station `station`.
pub(super) fn set_sums(station: Address) -> [u16; 2] {
    let [first, second] = sets(station);
    [(1 << SET_AT, first), (2 << SET_AT, second)]
        .map(|(whose, set)| if set.is_null() { 0 } else { lists_sum(whose, set, &SET_LISTS) })
}

/// The latest second in the lists at `places` of `object`; 0: they are empty.
pub(super) fn latest(object: Address, places: &[usize]) -> u32 {
    let lists = places.iter().map(|&place| object.offset(place).load_plain::<Address>());
    let seconds = lists.filter(|list| !list.is_null()).flat_map(amounts).map(|(_, second)| second);
    seconds.max().unwrap_or(0)
}

/// What the people of the live `station` add.
fn people_sum(station: Address) -> u16 {
    let [share, factor] = PEOPLE.map(|at| u64::from(station.offset(at).load_plain::<u32>()));
    lockstep::seed(0, share, factor, station.offset(PEOPLE_UNTIL).load_plain::<u64>(), 0, 0) as u16
}

/// Of the live module `module`: what it is at, and the seconds it keeps.
fn module_sums(module: Address) -> [u16; 2] {
    let key = leave::key_of(module.offset(component::RUNTIME_ID.offset).load_plain::<u64>()).unwrap_or(0);
    let [does, item] = DOES.map(|at| u64::from(module.offset(at).load_plain::<u32>()));
    let [over, since] = TIMES.map(|at| module.offset(at).load_plain::<u64>());
    let [first, end] = module.offset(ITEMS).load_plain::<[usize; 2]>();
    let seconds = (first..end)
        .step_by(ITEM)
        .take(ITEMS_MAX)
        .map(|own| lists_sum(key ^ (own - first) as u64, Address::new(own), &ITEM_LISTS))
        .fold(0, u16::wrapping_add);
    [lockstep::seed(key, does, item, over, since, 0) as u16, seconds]
}

/// When the stages of what is built at the live `station` are over (`built::ends_sum`), where every PC works that out; 0 in a sector
/// with an owner. There the owner's time holds (`built::ends`) and is told with the hand-over (`yard_ends`), and on another PC
/// the slot may have another number of drones. MEASURED (row13-0558, in step): 26 of 11,132 renewals were unlike, at two yards, in
/// the short number this was in and in no other, with the same offers in all 26, and `sown_bu_ends_sum` was unlike from the same
/// steps on. That it was this and not what a module is at is an INFERENCE: with this left out the next game says.
fn builds_sum(station: Address) -> u16 {
    let is_everybodys = decides(local::sector_key(station.value())) == Decides::Everyone;
    if is_everybodys { built::ends_sum(station) } else { 0 }
}

/// Four short numbers of the live `station` in one, from the top: made of what it is to have at most, of what its modules and
/// the slots that build are at and its people add, of the seconds they keep, and of those of the station itself and of its
/// slots that wait. Then four more: the last of these by the station's first set, its second and its slots, and the end of the
/// latest second in them. The same on every PC.
pub(super) fn of(station: Address) -> [u64; 2] {
    let most = lists_sum(0, station, &[container::NEEDS, container::NEEDS_SECOND]);
    let modules = built::children(station).filter(|&own| Kind::of(own) == Some(Kind::Maker));
    let first = people_sum(station).wrapping_add(builds_sum(station));
    let [does, seconds] = modules
        .map(module_sums)
        .fold([first, 0], |all: [u16; 2], own| [all[0].wrapping_add(own[0]), all[1].wrapping_add(own[1])]);
    let all = own_seconds(station);
    let own = all[..3].iter().fold(0, |sum: u16, &own| sum.wrapping_add(own));
    [[most, does, seconds, own], all].map(in_one)
}

/// See `of`: the second four.
fn own_seconds(station: Address) -> [u16; 4] {
    let (mut slots, mut last) = (0u16, 0u32);
    for set in sets(station).into_iter().filter(|set| !set.is_null()) {
        last = last.max(latest(set, &SET_LISTS));
    }
    for (slot, key) in built::waiting_slots(station) {
        slots = lists_sum(key, slot, &[built::LACKED]).wrapping_add(slots);
        last = last.max(latest(slot, &[built::LACKED]));
    }
    let [first, second] = set_sums(station);
    [first, second, slots, last as u16]
}

/// The second word of `of` alone.
pub(super) fn seconds(station: Address) -> u64 {
    in_one(own_seconds(station))
}

/// All seconds the live `station` itself keeps: which of its lists (three of the first set, three of the second), the end of
/// the ware's key, and the second.
pub(super) fn noted(station: Address) -> impl Iterator<Item = (u32, u32, u32)> {
    let lists = sets(station).into_iter().zip([0, 3]).filter(|(set, _)| !set.is_null());
    let lists =
        lists.flat_map(|(set, first)| SET_LISTS.iter().zip(first..).map(move |(&at, list)| (set, at, list)));
    lists.flat_map(|(set, at, list)| {
        let own = set.offset(at).load_plain::<Address>();
        let wares = (!own.is_null()).then(|| amounts(own)).into_iter().flatten();
        wares.map(move |(ware, second)| (list, deal::ware_key(ware).unwrap_or(0) as u16 as u32, second))
    })
}

/// Four short numbers in one, from the top.
pub(super) fn in_one(all: [u16; 4]) -> u64 {
    all.into_iter().fold(0, |all, sum| all << 16 | u64::from(sum))
}
