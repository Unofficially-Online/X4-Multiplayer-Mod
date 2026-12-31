//! A WRECK FOR A SHIP THAT ASKS FROM OUTSIDE.
//! A tug that is sent to another sector asks X4 for the wrecks there before it flies. When that sector has an owner every PC
//! runs the tug's script, and each has other wrecks there: X4 makes them for whoever looks on. So nobody's own answer may
//! count. That the tug finds none at all would be alike, but no tug would ever come to the sector a player is in, and its
//! player would read that there are no wrecks where many lie.
//! So the script hears of none the first time, on every PC, and the owner looks: X4's own search finds what lies there, and
//! where there is nothing X4 makes one, as it would for a tug of its own. That wreck is told as a whole (`region_things`),
//! with the ship it is for. From that record's step on every PC has it and offers it (`Offers`).
//! THAT IS LATER THAN IN X4. A tug with a list of places asks again after 17 to 71 seconds, and gets this one. But one that a
//! player sends to collect at one place, once, gives its order up when it hears of none (READING). So where scripts may wait
//! (`X4MP_SECTOR_WAITS=1`, `salvage::may_wait`) this one sleeps, on every PC, and asks again each half second, until the
//! owner's word is there: a wreck, or that there is none. Some 20 to 40 steps, `WAITS_FOR` at most.
//! An offer is for one ship and one sector, is taken once, and is over when the wreck is no longer held for it. A tug asks in
//! one sector of its list after the other, so it may have some at a time. When somebody joins all are over, for whoever joins
//! has no list of them. X4 takes away in the next step what nobody holds and nobody sees, so the owner holds the wreck until
//! its record is done, and from then on every PC does (`salvage::keeps`).
//! Only for a script that wants all wrecks there are. A miner's, which wants the nearest rock, hears that there is none and
//! looks for another place, as X4's does.
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use x4::data::{component, region};
use x4::{Address, Cell, Row, gate, lockstep, registry};

use super::events::count;
use super::gives::key_at;
use super::trade::{self, deal};
use super::{Decides, decides, leave, local, region_things, salvage, takers};

/// X4 looks for what a region has made: the region; the list that gets them; the place; what that is measured from; how far,
/// two angles, three marks, of which class and ware; and one that is off.
pub(super) type SearchFn = extern "C" fn(
    usize,
    Address,
    usize,
    usize,
    usize,
    usize,
    usize,
    usize,
    usize,
    usize,
    usize,
    usize,
    usize,
) -> usize;
/// In X4's list: how many places it has (`PLACES`: they are in the list itself, else it begins with where they are),
const ROOM: usize = 0x2000;
/// and how many of them are in use.
const COUNT: usize = 0x2008;
/// See `ROOM`.
const PLACES: usize = 0x400;
/// Offers at one time, at most.
const OPEN: usize = 128;
/// A promise is over after so many steps: its wreck waits 1,200 at most until it is told, and then its record is on its way.
const PROMISED_FOR: u64 = 1_800;
/// A script waits for the owner's word for so many steps at most;
const WAITS_FOR: u64 = 600;
/// and one that has not asked again so many steps later no longer does.
const FORGOTTEN: u64 = WAITS_FOR + 200;
/// The random word's domain of `SUM`, "X4LOFFER".
const DOMAIN: u64 = 0x5834_4c4f_4646_4552;

/// A wreck for a ship.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Offer {
    /// The ship and the sector it asked in, by their keys; the ship 0: a free place.
    pub(super) ship: u64,
    pub(super) sector: u64,
    /// The wreck: by its key in `OFFERS`, by its runtime ID in `PROMISED`; 0: there is none.
    pub(super) wreck: u64,
    /// Since which step.
    pub(super) since: u64,
}

/// Offers, one for a ship and a sector at most.
pub(super) struct Offers<const N: usize>([Cell<Offer>; N]);

impl<const N: usize> Offers<N> {
    /// None.
    pub(super) const fn new() -> Self {
        Self([const { Cell::new(Offer { ship: 0, sector: 0, wreck: 0, since: 0 }) }; N])
    }

    /// The place of the offer of `ship` in `sector`.
    fn at(&self, ship: u64, sector: u64) -> Option<&Cell<Offer>> {
        self.0.iter().find(|at| ship != 0 && (at.get().ship, at.get().sector) == (ship, sector))
    }

    /// `offer` takes the place of the last one like it, or a free one, or that of the oldest. What had to go for it.
    pub(super) fn put(&self, offer: Offer) -> Option<Offer> {
        let own = self.at(offer.ship, offer.sector);
        let at = own.or_else(|| self.0.iter().min_by_key(|at| at.get().since))?; // a free place has step 0
        let before = at.get();
        at.set(offer);
        (before.ship != 0).then_some(before)
    }

    /// The offer of `ship` in `sector`, which is over with that.
    pub(super) fn take(&self, ship: u64, sector: u64) -> Option<Offer> {
        let at = self.at(ship, sector)?;
        let offer = at.get();
        at.set(Offer::default());
        Some(offer)
    }

    /// So many are of `wreck`.
    pub(super) fn of(&self, wreck: u64) -> u32 {
        self.0.iter().map(|at| u32::from(at.get().ship != 0 && at.get().wreck == wreck)).sum()
    }

    /// All that are of `wreck` are over: each goes to `ends`.
    pub(super) fn end_of(&self, wreck: u64, mut ends: impl FnMut(Offer)) {
        for at in self.0.iter().filter(|at| at.get().ship != 0 && at.get().wreck == wreck) {
            let own = at.get();
            at.set(Offer::default());
            ends(own);
        }
    }

    /// In step `tick` those are over that are `lasts` steps old, or all of them: each goes to `ends`.
    pub(super) fn end(&self, tick: u64, are_all: bool, lasts: u64, mut ends: impl FnMut(Offer)) {
        for at in &self.0 {
            let own = at.get();
            if own.ship != 0 && (are_all || tick >= own.since + lasts) {
                at.set(Offer::default());
                ends(own);
            }
        }
    }
}

/// What a script asks for now, from outside.
#[derive(Clone, Copy)]
struct Ask {
    /// The ship and the sector, by their keys; 0: it has none.
    ship: u64,
    sector: u64,
    /// The sector is this PC's own, and the ship has nothing promised in it.
    looks: bool,
    /// The first wreck X4 found that nobody has.
    found: Address,
}

/// See `Ask`; None: X4's action is any other one.
static NOW: Cell<Option<Ask>> = Cell::new(None);
/// What the ships from outside get when they ask again: the same on every PC.
static OFFERS: Offers<OPEN> = Offers::new();
/// What this PC as the owner has found for them, until its record is done. It holds each.
static PROMISED: Offers<OPEN> = Offers::new();
/// The ships whose scripts sleep until they have an offer, since they asked first: the same on every PC.
static SLEEPS: Offers<OPEN> = Offers::new();
/// Times a script asked so,
static ASKED: AtomicU64 = AtomicU64::new(0);
/// so many of them got a wreck,
static GIVEN: AtomicU64 = AtomicU64::new(0);
/// or would have, but it was gone or somebody else had it by then,
static STALE: AtomicU64 = AtomicU64::new(0);
/// times it went to sleep for that,
static SLEPT: AtomicU64 = AtomicU64::new(0);
/// or had slept long enough,
static LATE: AtomicU64 = AtomicU64::new(0);
/// and made of all of them. All these are the same on every PC.
static SUM: AtomicU64 = AtomicU64::new(0);
/// This PC as the owner: wrecks X4 found for them,
static FOUND: AtomicU64 = AtomicU64::new(0);
/// wrecks X4 made for them,
static MADE: AtomicU64 = AtomicU64::new(0);
/// times there was neither,
static NONE: AtomicU64 = AtomicU64::new(0);
/// and wrecks whose record never came.
static UNTOLD: AtomicU64 = AtomicU64::new(0);
/// This PC: times X4 was about to look in the store for them, for a player is near on it.
static IN_STORE: AtomicU64 = AtomicU64::new(0);

/// Another session begins.
pub(super) fn forget() {
    NOW.set(None);
    OFFERS.end(0, true, 0, drop);
    PROMISED.end(0, true, 0, drop);
    SLEEPS.end(0, true, 0, drop);
    SUM.store(0, Relaxed);
}

/// Every PC after step `tick`; somebody joins now, or not.
pub(super) fn step(tick: u64, joins: bool) {
    OFFERS.end(tick, joins, salvage::HELD, drop);
    SLEEPS.end(tick, joins, FORGOTTEN, drop);
    PROMISED.end(tick, joins, PROMISED_FOR, |own| {
        count(&UNTOLD);
        lets_go(own);
    });
}

/// This PC holds what it promised no longer.
fn lets_go(own: Offer) {
    if let Some(wreck) = registry::find(own.wreck).map(Address::of) {
        salvage::hold(wreck, false);
    }
}

/// So often this PC holds the thing with the runtime ID `wreck` because it is promised.
pub(super) fn holds(wreck: u64) -> u32 {
    PROMISED.of(wreck)
}

/// The sector of the wreck with the runtime ID `wreck` is no longer this PC's own: nobody will hear of it.
pub(super) fn is_void(wreck: u64) {
    PROMISED.end_of(wreck, |own| {
        count(&UNTOLD);
        lets_go(own);
    });
}

/// Every PC in a record's step: that wreck, 0: none, is for that ship when it asks in that sector again. The one that told it
/// (`is_own`) holds it from now on as all do.
pub(super) fn is_told(ship: u64, wreck: u64, sector: u64, is_own: bool) {
    OFFERS.put(Offer { ship, sector, wreck, since: gate::tick() });
    if is_own {
        PROMISED.take(ship, sector).into_iter().for_each(lets_go);
    }
}

/// X4's action to look for wrecks begins: in `sector`, None: not from outside, X4 does as ever.
pub(super) fn begins(sector: Option<Address>) {
    NOW.set(sector.map(|sector| {
        let ship = trade::script().and_then(deal::ship_of).and_then(key_at).unwrap_or(0);
        let key = local::sector_key(sector.value());
        let looks = decides(key) == Decides::Here && ship != 0 && PROMISED.at(ship, key).is_none();
        Ask { ship, sector: key, looks, found: Address::NULL }
    }));
}

/// The places of X4's list at `list`, and how many are in use.
pub(super) fn places(list: Address) -> (Address, usize) {
    let [room, count] = list.offset(ROOM).load_plain::<[usize; 2]>();
    (if room == PLACES { list } else { list.load_plain::<Address>() }, count)
}

/// X4's search in a region.
#[allow(clippy::too_many_arguments)]
pub(super) extern "C" fn search(
    all: usize,
    list: Address,
    place: usize,
    space: usize,
    far: usize,
    up: usize,
    along: usize,
    first: usize,
    second: usize,
    third: usize,
    class: usize,
    ware: usize,
    off: usize,
) -> usize {
    let x4s = region::proposed::function::THINGS_THERE.as_c_fn::<SearchFn>();
    through(list, || x4s(all, list, place, space, far, up, along, first, second, third, class, ware, off))
}

/// `look`, one of X4's searches, puts what it finds into `list`. For a script from outside that stays as it was, on every PC;
/// the owner has X4 look all the same.
fn through<R: Default>(list: Address, look: impl FnOnce() -> R) -> R {
    let Some(ask) = NOW.get() else { return look() };
    if ask.looks && ask.found.is_null() {
        let (_, before) = places(list);
        local::by_some(look);
        let (at, count) = places(list);
        let mut all = (before..count).map(|i| at.offset(i * size_of::<usize>()).load_plain::<Address>());
        let found = all.find(|&wreck| !wreck.is_null() && is_free(wreck)).unwrap_or(Address::NULL);
        list.offset(COUNT).store_plain::<usize>(before);
        NOW.set(Some(Ask { found, ..ask }));
    }
    R::default()
}

/// This PC, the owner, looks for a ship that asks from outside: X4 makes all there is at the place, and the ship gets one of it.
pub(super) fn is_looking() -> bool {
    NOW.get().is_some_and(|ask| ask.looks)
}

/// There is something in the live `wreck`, and nobody has it or was offered it.
fn is_free(wreck: Address) -> bool {
    let runtime = wreck.offset(component::RUNTIME_ID.offset).load_plain::<u64>();
    region_things::much_in(wreck) != 0
        && !takers::is_taken(wreck)
        && PROMISED.of(runtime) == 0
        && leave::key_by_all(runtime).is_none_or(|key| OFFERS.of(key) == 0)
}

/// X4 has found nothing for its script and would `make` a wreck. None: it does as ever. Else the wreck every PC gives the
/// script, null: there is none yet. Then the owner has X4 make one for it, if it has found none.
pub(super) fn answer(make: impl FnOnce() -> Address) -> Option<Address> {
    let ask = NOW.get()?;
    NOW.set(None);
    count(&ASKED);
    let offer = OFFERS.take(ask.ship, ask.sector);
    let is_left = |wreck: &Address| !takers::is_known_taken(*wreck, ask.ship);
    let wreck = offer.and_then(|own| leave::here(own.wreck)).filter(is_left);
    let key = offer.map_or(0, |own| own.wreck);
    SUM.store(
        lockstep::seed(SUM.load(Relaxed) ^ DOMAIN, gate::tick(), ask.ship, ask.sector, key, 0),
        Relaxed,
    );
    if wreck.is_some() {
        count(&GIVEN);
        SLEEPS.take(ask.ship, ask.sector);
        return wreck;
    }
    STALE.fetch_add((key != 0).into(), Relaxed);
    let is_open = offer.is_none_or(|own| own.wreck != 0); // or its owner has said that there is none
    if ask.looks && is_open {
        promise(ask, make);
    }
    if is_open && ask.ship != 0 && salvage::may_wait() {
        sleep(ask);
    } else {
        SLEEPS.take(ask.ship, ask.sector);
    }
    Some(Address::NULL)
}

/// Every PC: the script that asks sleeps for a moment and asks again, but not for ever.
fn sleep(ask: Ask) {
    let tick = gate::tick();
    let own = Offer { ship: ask.ship, sector: ask.sector, wreck: 0, since: tick };
    let first = SLEEPS.take(ask.ship, ask.sector).unwrap_or(own);
    if tick >= first.since + WAITS_FOR {
        return count(&LATE);
    }
    if let Some(bed) = salvage::Bed::find() {
        SLEEPS.put(first);
        bed.sleep();
        count(&SLEPT);
    }
}

/// This PC, whose sector it is: a wreck for the ship that asks, told to all as soon as it can be. Where its script waits it is
/// told, too, that there is none.
fn promise(ask: Ask, make: impl FnOnce() -> Address) {
    let is_found = !ask.found.is_null();
    let wreck = if is_found { ask.found } else { local::by_some(make) };
    let own = Offer { ship: ask.ship, sector: ask.sector, wreck: 0, since: gate::tick() };
    if wreck.is_null() {
        if salvage::may_wait() && region_things::tells_none(ask.ship, ask.sector) {
            PROMISED.put(own).into_iter().for_each(lets_go);
        }
        return count(&NONE);
    }
    count(if is_found { &FOUND } else { &MADE });
    if !region_things::is_for(wreck, ask.ship) {
        return;
    }
    salvage::hold(wreck, true);
    let wreck = wreck.offset(component::RUNTIME_ID.offset).load_plain::<u64>();
    PROMISED.put(Offer { wreck, ..own }).into_iter().for_each(lets_go);
}

/// The part of the `PERF_MORE` row.
pub(super) fn fields(row: &mut Row<'_>) {
    for (name, value) in [
        ("sown_of_asked", &ASKED),
        ("sown_of_given", &GIVEN),
        ("sown_of_stale", &STALE),
        ("sown_of_slept", &SLEPT),
        ("sown_of_late", &LATE),
        ("sown_of_found", &FOUND),
        ("sown_of_made", &MADE),
        ("sown_of_none", &NONE),
        ("sown_of_untold", &UNTOLD),
        ("sown_of_in_store", &IN_STORE),
    ] {
        row.u64(name, value.load(Relaxed));
    }
    row.hex_u64("sown_of_sum", SUM.load(Relaxed));
}

/// What C asks (x4/scripts/region_spawn.h). X4 looks in the store of those beside a player as well, and that call is taken
/// there, for the order in which things are made. They are in the list only when that is through, so this goes around it.
mod to_c {
    use core::sync::atomic::Ordering::Relaxed;

    use x4::Address;

    /// X4's search with those arguments, and what it makes.
    type LookFn = extern "C" fn(Address);

    x4::c_api_function! { [] x4sown store_search(look: LookFn, arguments: Address, list: Address) = {
        super::IN_STORE.fetch_add(super::NOW.get().is_some().into(), Relaxed);
        super::through(list, || look(arguments));
    } }
}
