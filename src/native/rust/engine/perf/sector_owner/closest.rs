//! What is closest to a ship, for the scripts every PC runs. X4 has an action for that: it goes through all that lies in the
//! ship's zone and takes the nearest. In a sector one PC works out for all, each PC has other ships there, and the ship
//! itself is elsewhere on each, maybe in another zone.
//! X4's own script asks so every 15 minutes, on every PC, for some ship of a player's: how far that is from the closest big
//! thing goes into the chance that it comes upon a lockbox (READING: the script and the action). Where the PCs find
//! something else there, one gets a lockbox the others have not, with a number all PCs count together. MEASURED that this
//! script runs in the test games; no game has parted by it yet.
//! So for such a ship X4 looks in the zone its owner has told it to be in, from the place it was told to be at, and only
//! what stands still there on every PC counts: stations and gates, as for a safe place (`safe`). X4 works the distances out
//! from the ship's place in the zone it hangs on, so it gets a stand-in that hangs on that one. A ship nothing is told of is
//! looked for where this PC has it. Nothing waits for it.
//! `sown_zc_asked`: how often that was, `sown_zc_found`: how often something was there, and `sown_zc_sum`, a number made of
//! what: the same on every PC, or this does not do what it says. Each PC's own: `sown_zc_otherwise`, how often its own X4
//! would have taken something else, and `sown_zc_untold`, ships nothing was told of.
//! Not covered: a station whose zone each PC has made for itself; and a ship this PC has in no zone, for which X4 looks for
//! nothing.
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use x4::data::{component, thread_state};
use x4::{Address, Cell, Row, gate, lockstep, tls};

use super::commands::runs;
use super::events::count;
use super::safe::{self, Way};
use super::wanted::x4s;
use super::{decides, hangs, leave, local, searched, stepped, told};

/// X4's question which object an action names: its words for it, where the answer goes, the frame.
pub(super) type ObjectFn = extern "C" fn(usize, Address, usize) -> usize;
/// X4 lists what is in a zone: the children of the zone, the list, the filter, what it does not go into, and whether the list
/// begins anew.
pub(super) type CollectFn = extern "C" fn(Address, Address, usize, usize, u8);
/// X4 puts the nearest first: the list, the object, the zone, the time, and which distance.
type SortFn = extern "C" fn(Address, Address, Address, f64, u32);
/// These (9.00).
pub(super) const OBJECT: u32 = 0xd1_c320;
/// `CollectFn`
pub(super) const COLLECT: u32 = 0x33_83e0;
/// and `SortFn`.
const SORT: u32 = 0xd1_d0a0;
/// The distance the action asks for.
const DISTANCE: u32 = 2;

/// The ship whose surroundings the action at work asks for, in a sector with an owner; null: X4 does as it always did.
static SHIP: Cell<Address> = Cell::new(Address::NULL);

/// Such questions,
static ASKED: AtomicU64 = AtomicU64::new(0);
/// those with an answer,
static FOUND: AtomicU64 = AtomicU64::new(0);
/// and one number made of the answers: the same on every PC.
static SUM: AtomicU64 = AtomicU64::new(0);
/// Times X4's own answer would have been another one here,
static OTHERWISE: AtomicU64 = AtomicU64::new(0);
/// and ships nothing was told of.
static UNTOLD: AtomicU64 = AtomicU64::new(0);

/// Another session begins.
pub(super) fn forget() {
    SHIP.set(Address::NULL);
    [&ASKED, &FOUND, &SUM, &OTHERWISE, &UNTOLD].iter().for_each(|own| own.store(0, Relaxed));
}

/// The action asks which object it is about.
pub(super) extern "C" fn on_object(words: usize, to: Address, frame: usize) -> usize {
    let answer = x4s::<ObjectFn>(OBJECT)(words, to, frame);
    let object = to.load_plain::<Address>();
    let is_common = !object.is_null()
        && safe::is_ours()
        && safe::way(runs(), decides(local::sector_key(object.value()))) == Way::Common;
    SHIP.set(if is_common { object } else { Address::NULL });
    answer
}

/// The action lists what is in the zone this PC has that object in.
pub(super) extern "C" fn on_collect(children: Address, list: Address, filter: usize, stops: usize, anew: u8) {
    let ship = SHIP.get();
    SHIP.set(Address::NULL);
    if ship.is_null() {
        return x4s::<CollectFn>(COLLECT)(children, list, filter, stops, anew);
    }
    let nearest = |zone: Address, counts: fn(Address) -> bool, from: fn(Address) -> Address| {
        list.offset(8).store_plain(list.load_plain::<Address>());
        let children = if zone.is_null() { zone } else { zone.offset(component::CHILDREN).load_plain() };
        if !children.is_null() {
            x4s::<CollectFn>(COLLECT)(children, list, filter, stops, 1);
        }
        first(list, counts, || {
            let time = tls::x4_block().offset(thread_state::GAME_TIME).load_plain::<f64>();
            x4s::<SortFn>(SORT)(list, from(ship), zone, time, DISTANCE);
        })
    };
    let here = stepped::zone_around(ship);
    let x4s_own = told::for_us(|| nearest(here, |_| true, |ship| ship));
    let own = nearest(zone_of(ship, here), safe::stands_for_all, as_told);
    if own != x4s_own {
        count(&OTHERWISE);
    }
    answered(ship, own);
}

/// The live `ship`, or a stand-in that hangs on what it was told to hang on: for the very next thing X4 does.
fn as_told(ship: Address) -> Address {
    hangs::in_search(ship.value()).map_or(ship, Address::new)
}

/// The zone the live `ship` lies in for everybody, null when this PC does not have it; `here`: where this PC has the ship.
fn zone_of(ship: Address, here: Address) -> Address {
    match told::parent_told(ship, local::sector_key(ship.value())) {
        Some(parent) => parent.map_or(Address::NULL, stepped::zone_around),
        None => {
            if told::is_or_was_ship(ship) {
                count(&UNTOLD);
            }
            here
        }
    }
}

/// X4's `list` keeps the first of those that count, once `sort` has put them in order: that one; null: there is none, and
/// the list is empty.
pub(super) fn first(list: Address, counts: impl Fn(Address) -> bool, sort: impl FnOnce()) -> Address {
    searched::keep(list, 0, counts);
    let [begin, end] = list.load_plain::<[usize; 2]>();
    if begin == end {
        return Address::NULL;
    }
    if end - begin > 8 {
        sort();
        list.offset(8).store_plain(begin + 8);
    }
    Address::new(begin).load_plain::<Address>()
}

/// Every PC gets this answer: what is closest to `ship`, null: nothing.
fn answered(ship: Address, own: Address) {
    let key = |object: Address| {
        leave::key_by_all(object.offset(component::RUNTIME_ID.offset).load_plain::<u64>()).unwrap_or(1)
    };
    count(&ASKED);
    let closest = if own.is_null() { 0 } else { key(own) };
    FOUND.fetch_add(u64::from(closest != 0), Relaxed);
    SUM.store(lockstep::seed(SUM.load(Relaxed), gate::tick(), key(ship), closest, 0, 0), Relaxed);
}

/// The part of the `PERF_HANDS` row.
pub(super) fn hands_fields(row: &mut Row<'_>) {
    row.u64("sown_zc_asked", ASKED.load(Relaxed));
    row.u64("sown_zc_found", FOUND.load(Relaxed));
    row.hex_u64("sown_zc_sum", SUM.load(Relaxed));
    row.u64("sown_zc_otherwise", OTHERWISE.load(Relaxed));
    row.u64("sown_zc_untold", UNTOLD.load(Relaxed));
}
