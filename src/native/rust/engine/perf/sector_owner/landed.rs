//! WHICH SHIPS STAND ON A DOCK (`.docked`), AND WHICH ONE IT IS PROMISED TO (`.assignedship`), for a script from outside. In a
//! sector one PC works out for all, a ship lands on that PC, and on the others with the sector's next turn, up to half a minute
//! later. What a script asks of the SHIP was told and is the same everywhere (`hangs`, `promised`). But a script that asks the
//! DOCK got what stands on it here.
//! MEASURED (sr07-again, step 1,781): a player came near a station, and the script every PC runs then looked at its docks. Two
//! were promised to a ship on both PCs. On PC 2 the ship stood there, on PC 1 not yet, so on PC 1 alone somebody was sent out to
//! guide it in: three numbers all PCs count together, and from 1,782 on they were apart. The same in trade2-0507, step 9,078,
//! where nobody had a place to stand and nothing came of it.
//!
//! So a dock is asked from the ships' side: those that were told to hang on it, and the one that was told to be promised it, on
//! the owner's PC too, in the order of their keys. X4's own function makes the list, from a stand-in for the dock.
//!
//! A SEARCH FOR DOCKS THAT ARE FREE, OR THAT ARE NOT (`match_dock free=`), asked each PC's own dock. MEASURED (docks09-meet,
//! step 1,481): that same script looks at the docks of a station that are not free. One was promised to a ship on the owner's
//! PC, 151 steps before anybody else knew of it, so it was found there alone, and somebody was sent out to it on that PC only.
//! A dock is free by X4's own rule (`is_free`), but by the ships that were told to stand on it and the one it was told to be
//! promised to. `sown_db_free` counts these answers and `sown_db_free_sum` is made of them, in no order: the same on every PC.
//! `sown_db_free_otherwise`, each PC's own: docks that are free here and were not told to be, or the other way round.
//!
//! A SHIP EVERY PC WORKS OUT THAT ASKS A STATION OF AN OWNED SECTOR TO LET IT IN (`request_docking`) got a dock by each PC's own
//! world: there X4 looks for one that is free itself, and that a dock is promised only the owner's world knows. MEASURED (recorded
//! game K, 0534, from 8,178 on): ships that flee from a storm ask all 18 stations of the cluster in turn, just behind a border. The
//! first one let them in on PC 1 each time (16 of 16), on the owner's PC another dock or station did in 13. They flew on, each PC
//! by its own dock, for 114 to 158 steps, until the owner of that sector had them; the way was the same for all 18, so no more
//! than their route was unlike. READING: with no dock free at the owner such a ship leaves the cluster, on one PC only.
//! So X4's own search for a dock that suits a ship gets the same answers (`on_station_free`). A dock is taken, too, when X4 has
//! promised it to a ship every PC works out: that is in no turn, and the same everywhere (`is_a_guests`).
//! `sown_db_station` counts these answers, the same on every PC: above 0 this stands. They are in `sown_db_free` and its sum, too.
//! `sown_db_station_otherwise`, each PC's own: what X4 would have said otherwise here; above 0 on one PC: it was needed.
//! NOR IS A DOCK OF A SHIP THAT STANDS AT THE STATION ITSELF. X4 looks through all that hangs on a station, and a large ship at a
//! pier has docks of its own for small ones. Which ships stand there the others hear up to half a minute later. MEASURED (recorded
//! game K, 0540, step 9,881, one of 11 such searches): the owner's PC gave the ship a dock on the large ship 37a24, the other one a
//! dock on 36a3c, both ships and no stations. So for a ship every PC works out such a dock is taken (`is_on_a_guest`): it gets one
//! of the station's own, or asks the next station, as it does when all are full. `sown_db_guests` counts these answers, each PC's
//! own: above 0 this stands. But who asks a ship itself is looking for a dock on it, and every PC looks through that one's docks,
//! wherever it is: those stay (`WHOM`, what a script's ship asks to be let in by), as a fighter comes home to a carrier at a pier.
//! NOT COVERED: that a dock is shut, or kept for somebody until some time, X4 asks before, of each PC's own dock.
//!
//! A PLAYER'S SHIP, OR ONE A PLAYER SITS IN, is not to wait for its sector's next record: after each step the owner looks at
//! these few (`look`; the list is that of `promised`), and one that stands on another dock now, or on none any longer, is told
//! in that step's message, where it is and how it flies (`records::LANDED`, a record like that of a ship a player flies,
//! `flown`). There the ship goes in every PC's world, too, while a player is in it (`moors`). It stands in no line, but where
//! the others hear of the dock or the zone only by what waits before it. A turn that was read before such a record and is done
//! behind it does not put the ship back (`told::tell`). Nor does such a record that waited in the line while a later one went
//! by it (`is_passed`).
//! `sown_db_at_once` counts these records, `_max` is the most steps from the landing to the step every PC does it in, `_sum` is
//! made of them: all the same on every PC. `sown_db_nowhere`: ships on something this PC does not have, goal 0.
//! EVERYBODY ELSE'S SHIPS are told soon, too (`nearby`), those far from every player last, and do not wait for the sector's turn.
//! While the log asks for the scripts' looks that is measured (`sampled`): `sown_db_late` ships of this PC's sectors stood
//! somewhere else than the others knew, for `_steps` steps in all, `_max` at most, and `_by` has how many for up to 20, 40, 80
//! .. 1,280 steps and more.
//!
//! `sown_db_asked` counts such questions and `sown_db_sum` is made of the answers: the same on every PC. `sown_db_otherwise`:
//! answers that were not what stands here; each PC's own, and above 0 it says that this was needed. `sown_db_over`: ships that
//! had no room in a list, goal 0.
//! Not covered: a ship nothing was told of, as one X4 has made since, stands on no dock for these scripts, and a drone takes
//! no room in a store.
use core::ffi::CStr;
use core::sync::atomic::{AtomicU64, AtomicUsize, Ordering::Relaxed};

use x4::call::vtable_entry_of_live;
use x4::data::{child_table::proposed as table, component, docking_bay};
use x4::facts::Slot;
use x4::{Address, Cell, Row, gate, guard, image, lockstep, registry};

use super::attention::runtime_of;
use super::berths::{self, FREE, FreeFn};
use super::delays::Delays;
use super::events::count;
use super::promised::{self, Watched, is_fresh};
use super::records::{self, Numbers};
use super::sampled::Sampled;
use super::told::Flight;
use super::{
    Decides, answers, asks, decides, dock_watch, flown, hangs, laid_out, leave, local, looks, moors, nearby,
    pilot, told,
};

/// X4 lists the ships on a dock: the dock, the list, whether what is in that goes first.
pub(super) type StandFn = extern "C" fn(Address, Address, u8);
/// A ship asks to be let in: the ship, what it asks, and eleven more; what came of it.
pub(super) type LetInFn = extern "C" fn(
    Address,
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
/// See `LetInFn`: `request_docking` calls it.
pub(super) const LET_IN: u32 = 0x7d_03e0;
/// Whom a dock is promised to: the dock, where the answer goes; that place.
pub(super) type PromisedFn = extern "C" fn(Address, Address) -> Address;
/// `StandFn`
pub(super) const STAND: u32 = 0x53_5220;
/// and `PromisedFn` (9.00).
pub(super) const PROMISED: u32 = 0x53_5570;

/// What X4 knows of all docks of a kind: the kind.
pub(super) type KindFn = extern "C" fn(Address) -> Address;
/// See `KindFn`,
pub(super) const KIND: u32 = 0x5a_03b0;
/// with the SHA-256 of its first 16 bytes, the same on 9.00 and 634655.
pub(super) const CALLED: [(u32, &CStr); 1] =
    [(KIND, c"0d3b6ebcddbf4e7f253db52bef0537c042cc4bcc9183713a04e02b798b646730")];
/// In what `KIND` gives: how many ships such a dock takes, 0: any number,
const TAKES: usize = 0x618;
/// and whether a store of many is promised to one at a time all the same.
const ONE_BY_ONE: usize = 0x603;
/// A dock's function that says whether it is a store of many ships (`FreeFn`).
const IS_STORE: Slot = Slot(628);
/// The number of the log's line of what a station's search for a free dock was told of each: no property of X4's has it.
const DOCK_FREE: u32 = 0x4014;

/// Ships on one dock, at most: a dock that stores them has some dozens.
pub(super) const MOST: usize = 256;
/// Which of an object's lists of children has its ships.
const SHIPS: usize = 6;
/// Words of one such list: where it begins and ends, where its room ends, and how many there are.
const LIST: usize = table::BUCKET_SIZE as usize / 8;
/// Words of the table of the lists: the second and the third one say where they begin and end,
const TABLE: usize = 5;
/// and the last one how many children there are in all.
const ALL: usize = 4;
/// Words X4 reads of a dock.
const DOCK: usize = component::CHILDREN / 8 + 1;

/// The ships of the last answer,
static STANDING: [Cell<u64>; MOST] = [const { Cell::new(0) }; MOST];
/// in the last of these lists,
static LISTS: Cell<[u64; SHIPS * LIST]> = Cell::new([0; SHIPS * LIST]);
/// which stand in this table,
static CHILDREN: Cell<[u64; TABLE]> = Cell::new([0; TABLE]);
/// that hangs on this dock.
static STAND_IN: Cell<[u64; DOCK]> = Cell::new([0; DOCK]);

/// Those of the players' ships in this PC's sectors that stand on another dock than everybody knows: `dock` is that one, 0:
/// none.
static NEW: [Cell<Watched>; 1 << 6] = [const { Cell::new(Watched::NONE) }; 1 << 6];
/// How many of them are to be told.
static DUE: AtomicUsize = AtomicUsize::new(0);
/// The ships such a record was about last, by their keys: the key, the sector, the step, and the one it was read after. The
/// same on every PC.
static NEWEST: [Cell<([u64; 3], u64)>; promised::NEWEST_MAX] =
    [const { Cell::new(([0; 3], 0)) }; promised::NEWEST_MAX];
/// The random word's domain of `AT_ONCE_SUM`, "X4LLANDE".
const DOMAIN: u64 = 0x5834_4c4c_414e_4445;

/// Every PC: from the landing or the start to the step of its record; the key of the ship that waited longest.
static AT_ONCE: Delays<u64> = Delays::new(0);
/// One number made of these records,
static AT_ONCE_SUM: AtomicU64 = AtomicU64::new(0);
/// and those whose ship was on something this PC does not have.
static NOWHERE: AtomicU64 = AtomicU64::new(0);
/// A test: how long it is not known on which dock everybody else's ships stand.
static LATE: Sampled = Sampled::new();

/// Questions of the scripts all PCs run,
static ASKED: AtomicU64 = AtomicU64::new(0);
/// and one number made of their answers: both the same on every PC.
static SUM: AtomicU64 = AtomicU64::new(0);
/// Answers that are not what is so here.
static OTHERWISE: AtomicU64 = AtomicU64::new(0);
/// Ships without room.
static OVER: AtomicU64 = AtomicU64::new(0);
/// Docks such a script's search asked whether they are free,
static FREE_ASKED: AtomicU64 = AtomicU64::new(0);
/// and one number made of the answers, in no order: both the same on every PC.
static FREE_SUM: AtomicU64 = AtomicU64::new(0);
/// Those X4 would have answered otherwise here.
static FREE_OTHERWISE: AtomicU64 = AtomicU64::new(0);
/// Of `FREE_ASKED`: for a ship a station is to find a dock for,
static STATION: AtomicU64 = AtomicU64::new(0);
/// and of `FREE_OTHERWISE`.
static STATION_OTHERWISE: AtomicU64 = AtomicU64::new(0);
/// Docks on a ship that stands at the station itself, which were not given for that.
static GUESTS: AtomicU64 = AtomicU64::new(0);

/// The place of what a script's ship asks to be let in just now, on the frame thread; 0: none does.
static WHOM: Cell<usize> = Cell::new(0);

/// Another session begins.
pub(super) fn forget() {
    let counters = [&ASKED, &SUM, &OTHERWISE, &OVER, &AT_ONCE_SUM, &NOWHERE];
    counters.into_iter().for_each(|own| own.store(0, Relaxed));
    let free = [&FREE_ASKED, &FREE_SUM, &FREE_OTHERWISE, &STATION, &STATION_OTHERWISE, &GUESTS];
    free.into_iter().for_each(|own| own.store(0, Relaxed));
    DUE.store(0, Relaxed);
    NEW.iter().for_each(|own| own.set(Watched::NONE));
    NEWEST.iter().for_each(|own| own.set(([0; 3], 0)));
    LATE.forget();
}

/// The runtime ID of the dock at `space`; 0: it is none.
fn dock_at(space: Address) -> u64 {
    let is_dock = !space.is_null() && laid_out::is(space, docking_bay::proposed::CLASS_DOCKING_BAY as i32);
    if is_dock { runtime_of(space) } else { 0 }
}

/// The same of the object with the runtime ID `runtime`.
fn dock_in(runtime: u64) -> u64 {
    registry::find(runtime).map_or(0, |space| dock_at(Address::of(space)))
}

/// What the live `ship` hangs on here.
fn above(ship: Address) -> Address {
    ship.offset(component::PARENT.offset).load_plain::<Address>()
}

/// The dock the ship `runtime` of this PC's sectors stands on, and the one it stands on for everybody, 0: none, or here one
/// the other PCs have no name for yet. None: there is no such ship, or nothing is told of it.
pub(super) fn stands(runtime: u64) -> Option<[u64; 2]> {
    let ship = registry::find(runtime).map(Address::of).filter(|&ship| pilot::is_ship(ship))?;
    let (sector, _) = told::dock_of(runtime)?;
    let is_ours = decides(sector) == Decides::Here && local::sector_key(ship.value()) == sector;
    let here = || Some(dock_at(above(ship))).filter(|&dock| leave::key_told(dock).is_some()).unwrap_or(0);
    is_ours.then(|| [here(), told::parent_id(ship, sector).map_or(0, dock_in)])
}

/// Everybody else's: see `stands`; the two are not the same.
fn differs(runtime: u64) -> Option<bool> {
    let ship = registry::find(runtime).map(Address::of)?;
    let [here, told] = stands(runtime).filter(|_| !promised::is_theirs(ship))?;
    Some(here != told)
}

/// The owner, after step `tick` and before the message for its next input, behind `promised::look`: which of the players'
/// ships have landed or started.
pub(super) fn look(tick: u64) {
    if !super::is_shared() || !told::is_on() {
        return DUE.store(0, Relaxed);
    }
    for place in NEW.iter().filter(|own| own.get().runtime != 0) {
        let own = nearby::in_wait(place.get(), tick, records::LANDED);
        let next = stands(own.runtime).map_or(Watched::NONE, |[here, told]| own.after(tick, here, told));
        place.set(if next.since == 0 { Watched::NONE } else { in_line(next, tick) });
    }
    for runtime in promised::watched() {
        let is_new = || NEW.iter().all(|own| own.get().runtime != runtime);
        let both = stands(runtime).filter(|[here, told]| here != told && is_new());
        let Some([here, told]) = both else { continue };
        let Some(place) = NEW.iter().find(|own| own.get().runtime == 0) else {
            count(&OVER);
            break;
        };
        let own = Watched { runtime, ..Watched::NONE };
        place.set(in_line(own.after(tick, here, told), tick));
    }
    DUE.store(NEW.iter().filter(|own| own.get().waits()).count(), Relaxed);
    if asks::wanted() {
        LATE.look(tick, differs);
    }
}

/// The record about `own`: how it flies now, and since which step it stands there. None: the others have no name for it.
pub(super) fn numbers_of(own: &Watched) -> Option<Numbers> {
    flown::write(registry::find(own.runtime).map(Address::of)?, own.since)
}

/// The others may hear of what `own` hangs on now only by what waits in the line: so its record goes there, too.
pub(super) fn in_line(own: Watched, tick: u64) -> Watched {
    let parent = registry::find(own.runtime).map(Address::of).map(above).filter(|parent| !parent.is_null());
    let is_new = parent.is_some_and(|parent| leave::key_of(runtime_of(parent)).is_none());
    let numbers = if own.waits() && is_new && records::free() > 0 { numbers_of(&own) } else { None };
    let is_told = numbers.is_some_and(|numbers| records::tell(records::LANDED, &numbers));
    if is_told { Watched { said: tick, ..own } } else { own }
}

/// The next record a message is to say, and its ship's place for `went`.
pub(super) fn due() -> Option<(usize, Numbers)> {
    if DUE.load(Relaxed) == 0 {
        return None;
    }
    let all = NEW.iter().map(Cell::get).enumerate();
    all.filter(|(_, own)| own.waits()).find_map(|(at, own)| Some((at, numbers_of(&own)?)))
}

/// The message of step `tick` says that of the ship with the place `at`.
pub(super) fn went(at: usize, tick: u64) {
    NEW[at].set(Watched { said: tick, ..NEW[at].get() });
    DUE.fetch_sub(1, Relaxed);
}

/// The place of the ship with the key `key` in `NEWEST`.
fn newest(key: u64) -> &'static Cell<([u64; 3], u64)> {
    &NEWEST[lockstep::mix(key) as usize % NEWEST.len()]
}

/// A record about the ship with the key `key`, read after the step `read`, is older than the `last` one: that one named what
/// all PCs know and overtook it, for this one had to wait for a new name in the line. The same on every PC.
pub(super) fn is_passed(last: ([u64; 3], u64), key: u64, read: u64) -> bool {
    last.0[0] == key && read < last.1
}

/// Every PC in the same step: a player's ship stands on that dock now, or flies again.
pub(super) fn go(_: u32, _: u8, numbers: &Numbers) {
    let &[key, place, sector, ..] = numbers;
    let (last, read) = (newest(key), flown::read_after(numbers, gate::tick()));
    if is_passed(last.get(), key, read) {
        return count(&moors::PASSED);
    }
    let is_there = |own: &Address| pilot::is_ship(*own) && local::sector_key(own.value()) == sector;
    let own = leave::here(key).filter(is_there).filter(|_| decides(sector) != Decides::Everyone);
    let parent = leave::runtime_of(place);
    NOWHERE.fetch_add(u64::from(own.is_some() && registry::find(parent).is_none()), Relaxed);
    if let Some(own) = own {
        told::flies(own, sector, Flight { parent, ..flown::flight_in(numbers) });
        moors::goes(own, key, place, decides(sector));
    }
    last.set(([key, sector, gate::tick()], read));
    let all = numbers.iter().fold(u64::from(own.is_some()), |all, &own| lockstep::mix(all ^ own));
    let (sum, tick) = (AT_ONCE_SUM.load(Relaxed) ^ DOMAIN, gate::tick());
    AT_ONCE_SUM.store(lockstep::seed(sum, tick, key, all, 0, 0), Relaxed);
    let by =
        if own.is_none_or(promised::is_theirs) { &AT_ONCE } else { nearby::delays(records::LANDED, sector) };
    by.add((tick - read) as u32, || key);
}

/// A turn that is done now has the ship with the key `key`, in the sector `sector`, on `turns`, and it hangs on `told` for
/// everybody (two runtime IDs): it was read before the last such record about it. The same on every PC.
pub(super) fn is_older(key: u64, sector: u64, told: u64, turns: u64) -> bool {
    is_fresh(newest(key).get().0, key, sector, gate::tick()) && dock_in(told) != dock_in(turns)
}

/// The sector of the live `dock`, when a script from outside asks and the answer is what was told.
fn sector_of(dock: Address) -> Option<u64> {
    if dock.is_null() || !told::is_on() || !(told::is_outside() || looks::is_checking()) {
        return None;
    }
    let sector = local::sector_key(dock.value());
    (decides(sector) != Decides::Everyone).then_some(sector)
}

/// The ships `all`, each with its key, put into `to` in the order of the keys. How many are in there, and how many had no room.
pub(super) fn in_order(all: impl Iterator<Item = (u64, u64)>, to: &mut [(u64, u64)]) -> (usize, usize) {
    let (mut many, mut over) = (0, 0);
    for own in all {
        match to.get_mut(many) {
            Some(place) => (*place, many) = (own, many + 1),
            None => over += 1,
        }
    }
    to[..many].sort_unstable();
    (many, over)
}

/// The lists of a dock's children, when its ships are the `many` places from `first` on, and it has nothing else.
pub(super) fn lists(first: u64, many: usize) -> [u64; SHIPS * LIST] {
    let mut all = [0; SHIPS * LIST];
    let end = first + many as u64 * 8;
    all[(SHIPS - 1) * LIST..].copy_from_slice(&[first, end, end, many as u64]);
    all
}

/// Every PC has asked `what` of the live `dock` and heard this; `is_so`: it is so here.
fn note(what: u32, dock: Address, answer: impl Iterator<Item = u64>, is_so: bool) {
    OTHERWISE.fetch_add((!is_so).into(), Relaxed);
    if told::is_common() && !answers::asking() {
        count(&ASKED);
        let key = leave::key_by_all(runtime_of(dock)).unwrap_or(0);
        let all = answer.fold(key, |all, own| lockstep::mix(all ^ own));
        SUM.store(lockstep::seed(SUM.load(Relaxed), gate::tick(), what.into(), all, 0, 0), Relaxed);
    }
}

/// Where what `own` holds stands.
fn at<T: Copy>(own: &'static Cell<T>) -> u64 {
    core::ptr::from_ref(own).expose_provenance() as u64
}

/// A script asks for the ships on `dock`: `list` gets them; `anew`: it is empty before.
pub(super) extern "C" fn on_stand(dock: Address, list: Address, anew: u8) {
    let x4s = image::address(STAND).as_c_fn::<StandFn>().expect("landed: X4's list");
    let Some(sector) = sector_of(dock) else { return x4s(dock, list, anew) };
    let mut all = [(0, 0); MOST];
    let keyed = |ship: Address| (leave::key_by_all(runtime_of(ship)).unwrap_or(0), ship.value() as u64);
    let (many, over) = in_order(told::ships_on(dock, sector).map(keyed), &mut all);
    OVER.fetch_add(over as u64, Relaxed);
    let all = &all[..many];
    let is_here = |own: &(u64, u64)| {
        let ship = Address::new(own.1 as usize);
        above(ship) == dock
    };
    note(STAND, dock, all.iter().map(|own| own.0), all.iter().all(is_here) && many == standing(dock));
    STANDING.iter().zip(all).for_each(|(to, own)| to.set(own.1));
    LISTS.set(lists(STANDING.as_ptr().expose_provenance() as u64, many));
    let mut children = [0; TABLE];
    children[table::BUCKETS / 8] = at(&LISTS);
    children[table::BUCKETS / 8 + 1] = at(&LISTS) + (SHIPS * LIST * 8) as u64;
    children[ALL] = many as u64;
    CHILDREN.set(children);
    let mut own = [0; DOCK];
    own[DOCK - 1] = at(&CHILDREN);
    STAND_IN.set(own);
    x4s(Address::new(at(&STAND_IN) as usize), list, anew);
}

/// How many ships stand on the live `dock` here.
fn standing(dock: Address) -> usize {
    let children = dock.offset(component::CHILDREN).load_plain::<Address>();
    if children.is_null() {
        return 0;
    }
    let [first, end] = children.offset(table::BUCKETS).load_plain::<[usize; 2]>();
    let own = first + (SHIPS - 1) * LIST * 8;
    if own >= end {
        return 0;
    }
    let [first, end] = Address::new(own).load_plain::<[usize; 2]>();
    let ships = (first..end).step_by(8).map(|at| Address::new(at).load_plain::<usize>());
    ships.filter(|&ship| ship != 0).count()
}

/// A script asks whom `dock` is promised to: `answer` gets the ship, or nothing.
pub(super) extern "C" fn on_promised(dock: Address, answer: Address) -> Address {
    let x4s = image::address(PROMISED).as_c_fn::<PromisedFn>().expect("landed: X4's promise");
    x4s(dock, answer);
    let Some(sector) = sector_of(dock) else { return answer };
    let key = |ship: &Address| leave::key_by_all(runtime_of(*ship)).unwrap_or(0);
    let ship = told::promised_to(dock, sector).min_by_key(key);
    let own = ship.unwrap_or(Address::NULL);
    note(PROMISED, dock, ship.iter().map(key), answer.load_plain::<Address>() == own);
    answer.store_plain::<Address>(own);
    answer
}

/// X4's rule for a dock that takes one more ship: it takes `most`, 0: any number, and has `many`; it is `promised` to one, and
/// for that it is taken unless it is a store of `lots`.
pub(super) fn is_free(most: u64, many: u64, promised: bool, lots: bool) -> bool {
    (most == 0 || many < most) && (lots || !promised)
}

/// X4 has promised the live `dock` to a ship every PC works out: on all of them in the same step.
fn is_a_guests(dock: Address) -> bool {
    let ship = berths::of(PROMISED, dock);
    !ship.is_null() && decides(local::sector_key(ship.value())) == Decides::Everyone
}

/// A script's ship asks to be let in.
#[allow(clippy::too_many_arguments, reason = "X4's")]
pub(super) extern "C" fn on_let_in(
    ship: Address,
    whom: Address,
    third: usize,
    fourth: usize,
    fifth: usize,
    sixth: usize,
    seventh: usize,
    eighth: usize,
    ninth: usize,
    tenth: usize,
    eleventh: usize,
    twelfth: usize,
    last: usize,
) -> usize {
    let asks = || {
        berths::function::<LetInFn>(LET_IN)(
            ship, whom, third, fourth, fifth, sixth, seventh, eighth, ninth, tenth, eleventh, twelfth, last,
        )
    };
    if !gate::on_frame_thread() {
        return asks();
    }
    WHOM.set(whom.value());
    let answer = guard::finally(asks, || WHOM.set(0));
    dock_watch::asked(ship, whom, answer);
    answer
}

/// What a script is to hear whether a dock is free.
struct Free {
    /// It is: X4's yes or no.
    answer: u8,
    /// Every PC asked in this step,
    is_common: bool,
    /// and X4 would have said otherwise here.
    is_otherwise: bool,
    /// Why, for the log (`why`).
    why: u16,
}

/// A search looks for docks by whether they are free: is the live `dock`?
pub(super) extern "C" fn on_free(dock: Address) -> u8 {
    free(dock).answer
}

/// A station looks for a dock that suits a ship and is free: is the live `dock`?
pub(super) extern "C" fn on_station_free(dock: Address) -> u8 {
    if is_asked_by_all() && sector_of(dock).is_some_and(|sector| is_on_a_guest(dock, sector)) {
        count(&GUESTS);
        write_free(dock, why([false, false, false, false, true], 0));
        return 0;
    }
    let own = free(dock);
    if own.is_common {
        write_free(dock, own.why);
    }
    STATION.fetch_add(own.is_common.into(), Relaxed);
    STATION_OTHERWISE.fetch_add(own.is_otherwise.into(), Relaxed);
    own.answer
}

/// Why a dock is free or not, as one word for the log: bit by bit the answer, X4's own here, that its owner told of a promise,
/// that X4 has promised it here to a ship every PC works out, and that it is on a ship that stands at a pier; above these how
/// many ships stand on it.
pub(super) fn why(is: [bool; 5], many: u64) -> u16 {
    let bits = is.into_iter().enumerate().fold(0, |all, (at, own)| all | u16::from(own) << at);
    bits | (many.min(255) as u16) << 8
}

/// The log of a test gets why the live `dock` is free or not for a station's search every PC does: `=4014`. A dock that stands
/// there on one PC alone was left out before that by X4 on the other.
fn write_free(dock: Address, why: u16) {
    if asks::wanted() {
        asks::answered(0, dock.value(), DOCK_FREE, why.into());
    }
}

/// The script that asks runs on every PC, in the same step.
fn is_asked_by_all() -> bool {
    told::is_common() && !answers::asking()
}

/// The live `dock` of the sector `sector` is on a ship that stands on a dock itself, here or by what was told, and that ship is
/// not what is asked: which ships stand there is known on the owner's PC before the others.
fn is_on_a_guest(dock: Address, sector: u64) -> bool {
    hangs::ship_over(dock).is_some_and(|ship| {
        let told = told::parent_id(ship, sector).unwrap_or(0);
        is_a_guest(ship.value(), WHOM.get()) && is_at_a_pier(dock_at(hangs::parent_of(ship)), told, dock_in)
    })
}

/// The ship at `ship` can only be at `whom`, not be asked itself: something is asked, 0: nothing, and it is not that ship.
pub(super) const fn is_a_guest(ship: usize, whom: usize) -> bool {
    whom != 0 && ship != whom
}

/// A ship stands on a dock: `here`, the runtime ID of that dock or 0, or where it was told to hang, `told`, is one by `dock_in`.
pub(super) fn is_at_a_pier(here: u64, told: u64, dock_in: impl Fn(u64) -> u64) -> bool {
    here != 0 || told != 0 && dock_in(told) != 0
}

/// Is the live `dock` free, for whoever asks?
fn free(dock: Address) -> Free {
    let here = berths::function::<FreeFn>(FREE)(dock);
    let Some(sector) = sector_of(dock) else {
        return Free { answer: here, is_common: false, is_otherwise: false, why: 0 };
    };
    let kind = berths::function::<KindFn>(KIND)(dock.offset(component::MACRO).load_plain::<Address>());
    let store = vtable_entry_of_live::<FreeFn>(dock.as_c().cast(), IS_STORE)(dock) != 0;
    let lots = store && kind.offset(ONE_BY_ONE).load_plain::<u8>() == 0;
    let many = told::ships_on(dock, sector).count() as u64;
    let is_told = told::promised_to(dock, sector).next().is_some();
    let is_guests = !is_told && is_a_guests(dock);
    let answer = is_free(kind.offset(TAKES).load_plain::<u64>(), many, is_told || is_guests, lots);
    let is_otherwise = answer != (here != 0);
    FREE_OTHERWISE.fetch_add(is_otherwise.into(), Relaxed);
    let is_common = is_asked_by_all();
    if is_common {
        count(&FREE_ASKED);
        let key = leave::key_by_all(runtime_of(dock)).unwrap_or(0);
        FREE_SUM.fetch_add(lockstep::seed(0, gate::tick(), key, answer.into(), 0, 0), Relaxed);
    }
    let why = why([answer, here != 0, is_told, is_guests, false], many);
    Free { answer: answer.into(), is_common, is_otherwise, why }
}

/// The part of the `PERF_NEWER` row.
pub(super) fn fields(row: &mut Row<'_>) {
    row.u64("sown_db_asked", ASKED.load(Relaxed));
    row.hex_u64("sown_db_sum", SUM.load(Relaxed));
    row.u64("sown_db_otherwise", OTHERWISE.load(Relaxed));
    row.u64("sown_db_over", OVER.load(Relaxed));
    row.u64("sown_db_free", FREE_ASKED.load(Relaxed));
    row.hex_u64("sown_db_free_sum", FREE_SUM.load(Relaxed));
    row.u64("sown_db_free_otherwise", FREE_OTHERWISE.load(Relaxed));
    row.u64("sown_db_station", STATION.load(Relaxed));
    row.u64("sown_db_station_otherwise", STATION_OTHERWISE.load(Relaxed));
    let ([many, _, _, most], _) = AT_ONCE.all();
    row.u64("sown_db_at_once", many);
    row.u64("sown_db_at_once_max", most);
    row.hex_u64("sown_db_at_once_sum", AT_ONCE_SUM.load(Relaxed));
    row.u64("sown_db_nowhere", NOWHERE.load(Relaxed));
    LATE.fields(row, ["sown_db_late", "sown_db_late_steps", "sown_db_late_max", "sown_db_late_by"]);
}

/// The newest: `PERF_NEWEST`.
pub(super) fn newest_fields(row: &mut Row<'_>) {
    row.u64("sown_db_guests", GUESTS.load(Relaxed));
}
