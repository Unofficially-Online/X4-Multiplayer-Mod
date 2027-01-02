//! Who waits for a dock, and who was promised one. A station keeps three lists: ships that want in, ships that want out,
//! ships that are to come up from its storage. A dock knows whom it was promised to, and whether it is about to let a ship
//! in, out or down. In an owned sector the scripts ask for all that on the owner's PC alone, and no turn tells it. When the
//! sector was everybody's again, one station let another ship in on one PC than on the next; and a carrier that flew out
//! took its waiting wing along on the owner's PC alone.
//! Whoever asked begins anew then, on every PC, and asks again. So the books are not told: every PC empties them in one
//! step, with X4's own calls (`close`). What lies in a dock stays there; a dock is neither about to do anything nor kept
//! for a ship that is on its way, and lets a ship down into the storage so long after this step on every PC.
//! A landing that is under way ends there and then, too. The ship hangs on its dock from the landing's beginning, and on
//! the others from the turn that told it. But for up to 19 seconds more X4's own events came on the old owner's PC alone:
//! the first sent the ship down into the storage there at once (READING). They are taken away on every PC (`has_landed`). The
//! ship's pilot sees by itself that it is docked.
//! A ship that leaves its dock, and what is dropped or let out, may pass through where it comes from for some seconds: X4
//! lets the two do so, and an event ends it. On the PCs that did not work the sector out neither was ever there. So every PC
//! ends it in that step (`may_touch`). Only taken away, the two would pass through each other for good. One a script lets pass
//! through everything pushes back again, too (`solid`).
//! A STORE OF MANY SHIPS BELONGS TO NOBODY (row 452). X4 ties a ship to the dock it was promised, and a ship that goes down into
//! a store gives back any other dock (0x540530, 0x545cf0, READING): in 48 saves of our tests no store belonged to a ship in it.
//! One that does keeps its ship down: X4 takes the store for the dock the ship is to come out at, and finds somebody lying there,
//! the ship itself (0x7d08e0, 0x4178d0, READING). It waits then, and the free pad goes to the next who asks. MEASURED
//! (loop3k-places-0591, three PCs, the saves of 9,959): a store belonged to the ship in it on the two PCs where that ship had
//! stayed down behind the opening of 9,013, and not on the third, the old owner's, where it came up in 9,014; the game parted in
//! 9,027, and the pilots had begun in one order (`sown_pl_sum`). That the store was the ship's in 9,013 already is INFERENCE, and
//! who made it so is not known. So every PC cuts such a tie where the books are closed, and nobody hears it.
//! `sown_bk_store_ties`, in `PERF_NOW`, each PC's own: ties cut so; above 0 there were such.
//! `X4MP_TEST_STORE_TIE` (test only, on one PC) makes such ties (`ties`).
//! A STORE RESTS, too, as every dock (`settle`). `sown_bk_stores`: stores that were busy; 0 in every game of the kits 0593 and
//! 0594 so far, and going in there does not make one busy (0x540530, READING).
//! That step is the one in which the last people of a sector are told: it has its owner still, so what X4 raises about it
//! is told by the owner. Whoever comes in after that is looked for when the sector goes (`travel`): then nobody hears it.
//! A ship that crosses a border takes back what it asked for, and closes its own books (`leaves`). X4 says that a dock was
//! taken from it in the call that takes it, so that is the old sector's word still, and none waits for the next step.
//! A player asks nobody anew: the dock they were promised is given to them again behind this, and their own landing or start
//! that is under way goes on (`granted`).
//! Not covered: a dock a ship is being built in is left as it is (`berths`). A mission's script that waits for one ship to
//! dock hears nothing of a landing that ends this way.
use core::ffi::CStr;
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use x4::data::{component, event_queue, event_source};
use x4::facts::Slot;
use x4::{Address, Cell, Row, image, mem, os, registry};

use super::berths::{self, function};
use super::events::uncounted;
use super::granted::{self, GoesOn};
use super::travel::{self, MET};
use super::{built, fences, pending, pieces, pilot, solid};

/// X4's kind of an event.
type KindFn = extern "C" fn(Address) -> i32;
/// An object hears that it and the one with this runtime ID do not pass through each other any longer: the object, the
/// source of the event, which is the same, the time, the other one.
type TouchFn = extern "C" fn(Address, Address, f64, u64);
/// A ship is in one of a station's lists no longer: the station, the ship. Of the ship X4 reads its runtime ID alone.
type RemoveFn = extern "C" fn(Address, Address);
/// The events of a kind an object waits for are gone: the object, the kind, those due after this time (`ALL`: all).
type CancelFn = extern "C" fn(Address, i32, f64);
/// A dock lets the ship in it down into the storage some seconds from now: the dock, the ship.
type LaterFn = extern "C" fn(Address, Address);
/// A dock is a store of many ships.
type IsStoreFn = extern "C" fn(Address) -> u8;

/// A station's lists, rings with one place that is no ship's, each with its `RemoveFn`: ships that want in,
pub(super) const LISTS: [(usize, u32); 3] = [
    (0x998, 0x41_4ca0),
    (0x9a8, 0x41_4fd0), // want out,
    (0x9b8, 0x41_5360), // or are to come up
];
/// See `CancelFn`
const CANCEL: u32 = 0x99_a870;
/// and `LaterFn`.
const LATER: u32 = 0x54_3a20;
/// The dock a ship was promised (`berths::of`).
const PROMISED: u32 = 0x7c_ed40;
/// They with the SHA-256 of their first 16 bytes, the same on 9.00 and 634655.
const CALLED: [(u32, &CStr); 6] = [
    (LISTS[0].1, c"38657b4ef5a3a7a76a5dc80fa955741229568caf427cc89b8c0a5793c2239721"),
    (LISTS[1].1, c"0fcd3d569815b20e887d76741915183d1ddcb82120b2636b6e6e2e0bb050be71"),
    (LISTS[2].1, c"900284a8aabb06339b7c6c33eac94ccd9ad66916845a349453463c88291fc4de"),
    (CANCEL, c"09f79a145b70d98348600dd2f478890e9071347f51f9e9733358b2853dfe452f"),
    (LATER, c"04d853b4f365c8e91fd74651013714141876e3cad9e7acf840b43d64ca11292e"),
    (PROMISED, c"0e2766cea121da3343097395b93ca39e0292a2f861ac8f621ed1554531e63a27"),
];
/// `IsStoreFn` in a dock's class.
const IS_STORE: Slot = Slot(628);
/// `KindFn` in an event's class,
pub(super) const KIND: Slot = Slot(1);
/// and `TouchFn` in that of whoever hears events.
pub(super) const TOUCH: Slot = Slot(453);
/// The event `TouchFn` is for: the runtime ID of the other one.
pub(super) const OTHER: usize = 0x18;

/// A place in a list: the next one, the one before, and here the ship's runtime ID.
const WHO: usize = 2 * 8;
/// Ships in one list, at most: more is no list we know.
const WAITING_MAX: usize = 4096;
/// A dock: what it is about to do,
pub(super) const STATE: usize = 0x368;
/// `STATE`: nothing.
pub(super) const RESTS: u32 = 1;
/// and that it may let its ship down into the storage.
pub(super) const MAY_STORE: usize = 0x36c;
/// What the random word of a ship's own bays is made of (`built::with_word`).
pub(super) const BAYS: u64 = built::BOOKS + 2;
/// A ship: the runtime ID of the station it asked last, 0: none.
const ASKED: usize = 0xaf0;

/// X4's kinds of events that go on with something a dock has begun: a ship goes in,
const GOES_IN: i32 = 0x1d;
/// or out,
const GOES_OUT: i32 = 0x8c;
/// the dock rests again,
const RESTS_AGAIN: i32 = 0x18b;
/// or may let its ship down.
const MAY_GO_DOWN: i32 = 0x1a6;
/// All four.
pub(super) const OF_A_DOCK: [i32; 4] = [GOES_IN, GOES_OUT, RESTS_AGAIN, MAY_GO_DOWN];
/// A ship is down in its dock: the ship hears it when the landing is over,
const DOCKED: i32 = 0x9c;
/// and so do the dock, all it is part of, and its zone.
const TOOK_ONE: i32 = 0x11a;
/// What moves at a dock and at the ship in it, one after the other.
const MOVES: i32 = 0x1fc;
/// An object and another one do not pass through each other any longer.
pub(super) const TOUCHES: i32 = 0x184;
/// A dock is free: its station gives it to the next in a list.
const IS_FREE: i32 = 0x9e;
/// A ship is about to come up from the storage.
const COMES_UP: i32 = 0x1d3;
/// A dock was taken from a ship: the ship hears it.
const DOCK_GONE: i32 = 0xa4;
/// Of a `CancelFn`.
const ALL: f64 = -1.0;

/// Sectors and ships whose books were closed, on every PC the same;
static CLOSED: AtomicU64 = AtomicU64::new(0);
/// so are the docks in them.
static DOCKS: AtomicU64 = AtomicU64::new(0);
/// Ships that waited in a list. The PCs count different ones: they knew different ones. So with the next three.
static WAITED: AtomicU64 = AtomicU64::new(0);
/// Promises taken back.
static TAKEN: AtomicU64 = AtomicU64::new(0);
/// Docks that were about to do something,
static BUSY: AtomicU64 = AtomicU64::new(0);
/// and stores of many ships that were.
static STORES: AtomicU64 = AtomicU64::new(0);
/// Stores that belonged to somebody.
static STORE_TIES: AtomicU64 = AtomicU64::new(0);
/// Events of landings that were taken away: the old owner's, or those of a ship that crosses.
static LANDINGS: AtomicU64 = AtomicU64::new(0);
/// Pairs that may touch again before their time.
static TOUCHING: AtomicU64 = AtomicU64::new(0);
/// Of `WAITED` and `TAKEN` those found when the sector went, after its last people.
static LATE: AtomicU64 = AtomicU64::new(0);
/// Microseconds of the longest time one took.
static LONGEST_US: AtomicU64 = AtomicU64::new(0);
/// Lists that did not get empty: they are none we know. None is expected.
static STUCK: AtomicU64 = AtomicU64::new(0);

/// X4's functions are the known ones. Nothing is written into X4.
pub(super) fn prepared() -> bool {
    CALLED.iter().all(|&(rva, digest)| {
        image::mapped(rva) && mem::hash_ok_at(image::address(rva).as_c().cast_const(), 16, digest)
    })
}

/// Another session begins.
pub(super) fn forget() {
    let sums = [&CLOSED, &DOCKS, &WAITED, &TAKEN, &BUSY, &STORES, &LANDINGS, &TOUCHING, &LATE];
    for counter in sums.into_iter().chain([&LONGEST_US, &STUCK, &STORE_TIES]) {
        counter.store(0, Relaxed);
    }
}

/// The first ship in the list at `list`; None: nobody waits.
pub(super) fn first(list: Address) -> Option<u64> {
    let ring = list.load_plain::<Address>();
    let place = ring.load_plain::<Address>();
    (place != ring).then(|| place.offset(WHO).load_plain::<u64>())
}

/// The runtime IDs of all who wait in the list at `list`, in their order.
pub(super) fn waiting(list: Address) -> impl Iterator<Item = u64> {
    let ring = list.load_plain::<Address>();
    let next = move |place: Address| Some(place.load_plain::<Address>()).filter(|&place| place != ring);
    let all = core::iter::successors(next(ring), move |&place| next(place));
    all.take(WAITING_MAX).map(|place| place.offset(WHO).load_plain::<u64>())
}

/// Nobody waits in the list at `list`: `remove` takes a ship out of it. How many waited, None: it does not get empty.
pub(super) fn empty(list: Address, mut remove: impl FnMut(u64)) -> Option<u64> {
    for count in 0..WAITING_MAX {
        let Some(ship) = first(list) else {
            return Some(count as u64);
        };
        remove(ship);
    }
    None
}

/// The ship with the runtime ID `ship` waits no longer in the list of `station` X4's `remove` is for.
fn take_out(station: Address, remove: u32, ship: u64) {
    // X4 reads the ID of the ship and nothing else: so one that is gone goes, too.
    let named = [0, ship];
    const { assert!(component::RUNTIME_ID.offset == size_of::<u64>()) };
    function::<RemoveFn>(remove)(station, Address::new(named.as_ptr() as usize));
}

/// Nobody waits for a dock of `station`.
fn empty_all(station: Address) {
    for (list, remove) in LISTS {
        match empty(station.offset(list), |ship| take_out(station, remove, ship)) {
            Some(waited) => WAITED.fetch_add(waited, Relaxed),
            None => STUCK.fetch_add(1, Relaxed),
        };
    }
}

/// The events of the kinds `kinds` that `object` waits for do not come.
pub(super) fn cancel(object: Address, kinds: &[i32]) {
    if object.is_null() {
        return;
    }
    kinds.iter().for_each(|&kind| function::<CancelFn>(CANCEL)(object, kind, ALL));
}

/// How many events the object at `object` waits for.
pub(super) fn events_of(object: Address) -> u64 {
    let queue = object.offset(event_source::QUEUE).load_plain::<Address>();
    if queue.is_null() { 0 } else { queue.offset(event_queue::COUNT).load_plain::<u64>() }
}

/// If a landing is under way at `object`, a dock, a ship or what a dock is part of, it is over.
fn has_landed(object: Address) {
    let before = events_of(object);
    if before == 0 {
        return;
    }
    cancel(object, &[DOCKED, TOOK_ONE]);
    if pilot::is_ship(object) || berths::is_dock(object) {
        cancel(object, &[MOVES]);
    }
    LANDINGS.fetch_add(before - events_of(object), Relaxed);
}

/// The function at `slot` in the class of the object or event at `own`.
pub(super) fn of_class<F: x4::facts::CFn>(own: Address, slot: Slot) -> F {
    let its = own.load_plain::<Address>().offset(slot.offset()).load_plain::<Address>();
    its.as_c_fn::<F>().expect("sector_owner: a function of a class")
}

/// Whom the object at `object` passes through for some more seconds, it touches from now on. How many.
pub(super) fn touch_all(object: Address) -> u64 {
    let mut count = 0;
    pending::events(object, |event, due| {
        if of_class::<KindFn>(event, KIND)(event) == TOUCHES {
            let other = event.offset(OTHER).load_plain::<u64>();
            of_class::<TouchFn>(object, TOUCH)(object, object, due, other);
            count += 1;
        }
    });
    count
}

/// The same, and X4 does not end it again later.
fn may_touch(object: Address) {
    let count = touch_all(object);
    if count > 0 {
        cancel(object, &[TOUCHES]);
        TOUCHING.fetch_add(count, Relaxed);
    }
}

/// X4's kind of the live `event`.
pub(super) fn kind_of(event: Address) -> i32 {
    of_class::<KindFn>(event, KIND)(event)
}

/// An event of the kind `kind` waits for the live `object`.
fn has_event(object: Address, kind: i32) -> bool {
    due(object, kind).is_some()
}

/// The game time the first event of the kind `kind` comes at that waits for the live `object`.
pub(super) fn due(object: Address, kind: i32) -> Option<f64> {
    let mut first = None;
    pending::events(object, |event, due| {
        if of_class::<KindFn>(event, KIND)(event) == kind {
            first = Some(first.map_or(due, |own: f64| own.min(due)));
        }
    });
    first
}

/// The live `ship` hangs on the live `dock`, and its landing or its start there is not over.
pub(super) fn is_under_way(dock: Address, ship: Address) -> bool {
    let is_busy = || dock.offset(STATE).load_plain::<u32>() != RESTS || has_event(dock, GOES_OUT);
    !is_store(dock) && (is_busy() || has_event(ship, DOCKED))
}

/// The live `ship` waits in a list of the station it asked last.
pub(super) fn waits(ship: Address) -> bool {
    let asked = Some(ship.offset(ASKED).load_plain::<u64>()).filter(|&station| station != 0);
    asked.and_then(registry::find).is_some()
}

/// When its books are closed a dock is let go that `belongs` to somebody while nobody `lies` in it, and a store in any case.
pub(super) const fn is_let_go(is_store: bool, lies: bool, belongs: bool) -> bool {
    belongs && (is_store || !lies)
}

/// `dock` is a store of many ships: it promises nothing and has nothing to do with doors.
pub(super) fn is_store(dock: Address) -> bool {
    of_class::<IsStoreFn>(dock, IS_STORE)(dock) != 0
}

/// `dock` is about to do nothing. True: it was. `later`: a ship lies in it, which goes down some seconds from now.
pub(super) fn rest(dock: Address, later: Option<impl FnOnce()>) -> bool {
    let (state, may_store) = (dock.offset(STATE), dock.offset(MAY_STORE));
    let was_busy = state.load_plain::<u32>() != RESTS;
    state.store_plain::<u32>(RESTS);
    may_store.store_plain::<u8>(u8::from(later.is_none()));
    if let Some(later) = later {
        later(); // X4 begins this only where the ship may not go down yet
    }
    was_busy
}

/// `dock`, in which nobody lies, is about to do nothing.
pub(super) fn rests(dock: Address) {
    cancel(dock, &OF_A_DOCK);
    rest(dock, None::<fn()>);
}

/// `dock` was promised to nobody but who lies in it, a store to nobody at all, and is about to do nothing. Nobody hears it of a
/// store, nor of a dock a player's ship had, which gets it back (`goes_on`).
fn close_dock(dock: Address, goes_on: &GoesOn) {
    if berths::is_built_in(dock) {
        return;
    }
    DOCKS.fetch_add(1, Relaxed);
    let is_store = is_store(dock);
    let lies = berths::of(berths::LIES, dock);
    let belongs = !berths::of(berths::BELONGS, dock).is_null();
    if is_let_go(is_store, !lies.is_null(), belongs) {
        let is_theirs = || goes_on.is_theirs(dock.offset(component::RUNTIME_ID.offset).load_plain::<u64>());
        if is_store || is_theirs() {
            granted::unheard(|| berths::take_back(dock));
        } else {
            berths::take_back(dock);
        }
        let counter = if is_store { &STORE_TIES } else { &TAKEN };
        counter.fetch_add(1, Relaxed);
    }
    cancel(dock, &OF_A_DOCK);
    settle(dock, is_store, (!lies.is_null()).then_some(|| function::<LaterFn>(LATER)(dock, lies)));
}

/// What `rest` does with a dock whose events are gone. A store of many ships lets nobody down, whoever lies in it.
pub(super) fn settle(dock: Address, is_store: bool, later: Option<impl FnOnce()>) {
    let was_busy = rest(dock, later.filter(|_| !is_store));
    let counter = if is_store { &STORES } else { &BUSY };
    counter.fetch_add(was_busy.into(), Relaxed);
}

/// Every PC, in one step: nobody waits for a dock of the objects `all`, their runtime IDs, and none is promised. What is under
/// way at one ends, but not at those that go on (`goes_on`).
pub(super) fn close(all: &[Cell<u64>], key: u64, goes_on: &GoesOn) {
    shut(all, key, goes_on, fences::When::Before);
}

/// See `close`. `Crosses`: they are a ship at a border, with what is in it.
fn shut(all: &[Cell<u64>], key: u64, goes_on: &GoesOn, when: fences::When) {
    let from = os::performance_counter();
    let when = when.or_hurries(travel::hurries());
    let each = || all.iter().filter_map(|own| registry::find(own.get())).map(Address::of);
    let ends = || {
        let ends = all.iter().map(Cell::get).filter(|&own| !goes_on.has(own));
        ends.filter_map(registry::find).map(Address::of)
    };
    // X4 draws a random number for a dock that is let go.
    built::with_word(key, built::BOOKS, || {
        ends().for_each(has_landed);
        ends().for_each(may_touch);
        ends().filter(|&object| pilot::is_ship(object)).for_each(solid::again);
        // First all lists: a dock that gets free is given to the next in them. Last what says so: here one may be on its
        // way that the others know nothing of, and in a step a ship waits again.
        for object in each().filter(|&object| pilot::has_posts(object)) {
            empty_all(object);
            if pilot::is_ship(object) {
                cancel(object, &[COMES_UP]);
                object.offset(ASKED).store_plain::<u64>(0);
            }
        }
        ends().filter(|&object| berths::is_dock(object)).for_each(|dock| close_dock(dock, goes_on));
        each().filter(|&object| pilot::has_posts(object)).for_each(|object| cancel(object, &[IS_FREE]));
        // Behind all docks: X4 may draw which way a part goes on, and does so only where it moves.
        let is_bay = |&dock: &Address| berths::is_dock(dock) && !berths::is_built_in(dock) && !is_store(dock);
        for bay in ends().filter(is_bay) {
            fences::bay(bay, !berths::of(berths::LIES, bay).is_null(), when);
        }
        for ship in ends().filter(|&object| pilot::is_ship(object)) {
            let above = ship.offset(component::PARENT.offset).load_plain::<Address>();
            let dock = Some(above).filter(|&above| !above.is_null() && berths::is_dock(above));
            let is_left = |dock: Address| {
                let runtime = dock.offset(component::RUNTIME_ID.offset).load_plain::<u64>();
                berths::is_built_in(dock) || goes_on.has(runtime)
            };
            if !dock.is_some_and(is_left) {
                fences::cockpit(ship, dock, when);
            }
        }
        each().filter(|&object| pilot::has_posts(object)).for_each(fences::doors);
        0
    });
    CLOSED.fetch_add(1, Relaxed);
    LONGEST_US.fetch_max(pieces::us_since(from), Relaxed);
}

/// A PC that does not work the sector `key` out, for a save (`saves`): in its copies nobody waits for a dock of the objects
/// `all`, and none is promised. What a dock is about to do stays, for nothing goes on here; and nothing is counted.
pub(super) fn copy(all: &[Cell<u64>], key: u64) {
    let each = || all.iter().filter_map(|own| registry::find(own.get())).map(Address::of);
    let open = |dock: Address| {
        let is_kept = !is_store(dock) && berths::of(berths::LIES, dock).is_null();
        is_kept && !berths::is_built_in(dock) && !berths::of(berths::BELONGS, dock).is_null()
    };
    let close = || {
        for object in each().filter(|&object| pilot::has_posts(object)) {
            empty_all(object);
            if pilot::is_ship(object) {
                cancel(object, &[COMES_UP]);
                object.offset(ASKED).store_plain::<u64>(0);
            }
        }
        each().filter(|&object| berths::is_dock(object) && open(object)).for_each(berths::take_back);
        each().filter(|&object| pilot::has_posts(object)).for_each(|object| cancel(object, &[IS_FREE]));
        0
    };
    uncounted([&WAITED, &STUCK], || {
        built::with_word(key, built::BOOKS, close);
    });
}

/// As `close` when the sector `key` goes (`opens`: and is everybody's from this step on): whatever is found came after its last
/// people were told.
pub(super) fn close_late(all: &[Cell<u64>], key: u64, goes_on: &GoesOn, opens: bool) {
    let found = || WAITED.load(Relaxed) + TAKEN.load(Relaxed);
    let before = found();
    shut(all, key, goes_on, if opens { fences::When::Opens } else { fences::When::Before });
    LATE.fetch_add(found() - before, Relaxed);
}

/// Every PC, in the step the ship `ship` with the key `key` crosses the border of a sector with an owner: it waits for no
/// dock out there, and nobody waits for one of its own. False: X4 keeps its objects otherwise.
pub(super) fn leaves(ship: Address, key: u64) -> bool {
    let promised = berths::of(PROMISED, ship);
    let lies_in = ship.offset(component::PARENT.offset).read::<Address>().unwrap_or(Address::NULL);
    if !promised.is_null() && promised != lies_in {
        built::with_word(key, built::BOOKS + 1, || {
            berths::take_back(promised);
            0
        });
        TAKEN.fetch_add(1, Relaxed);
    }
    // A ship alone asks; a player who crosses aboard one has the number of a ship near them there (row 636, `salvos`).
    let asked = pilot::is_ship(ship).then(|| ship.offset(ASKED).load_plain::<u64>());
    // The station may be gone since.
    let asked = asked.filter(|&station| station != 0);
    let asked = asked.and_then(registry::find).map(Address::of).filter(|&station| pilot::has_posts(station));
    if let (Some(asked), Some(runtime)) = (asked, ship.offset(component::RUNTIME_ID.offset).read::<u64>()) {
        LISTS.iter().for_each(|&(_, remove)| take_out(asked, remove, runtime));
    }
    let count = pieces::under(ship, &MET);
    if let Some(count) = count {
        shut(&MET[..count], key, &GoesOn::NOTHING, fences::When::Crosses);
    }
    cancel(ship, &[DOCK_GONE]); // of the dock above, and of the one it still lay in (session/own_snap/aboard_of.h)
    count.is_some()
}

/// The part of the `PERF_NOW` row.
pub(super) fn now_fields(row: &mut Row<'_>) {
    row.u64("sown_bk_stores", STORES.load(Relaxed)).u64("sown_bk_store_ties", STORE_TIES.load(Relaxed));
}

/// The part of the row.
pub(super) fn fields(row: &mut Row<'_>) {
    row.u64("sown_bk_closed", CLOSED.load(Relaxed));
    row.u64("sown_bk_docks", DOCKS.load(Relaxed));
    row.u64("sown_bk_waited", WAITED.load(Relaxed));
    row.u64("sown_bk_taken", TAKEN.load(Relaxed));
    row.u64("sown_bk_busy", BUSY.load(Relaxed));
    row.u64("sown_bk_landings", LANDINGS.load(Relaxed));
    row.u64("sown_bk_touching", TOUCHING.load(Relaxed));
    row.u64("sown_bk_late", LATE.load(Relaxed));
    row.u64("sown_bk_us_max", LONGEST_US.load(Relaxed));
    row.u64("sown_bk_stuck", STUCK.load(Relaxed));
}
