//! What a station of an owned sector has, makes and offers is the same on every PC at every step, not only at a turn. A
//! ship outside looks for a deal on every PC, and X4 answers with the offers the stations have on that PC.
//!
//! X4 makes a station's offers anew every 60 to 69 seconds, by an event that is planned on every PC and comes on every PC
//! in the same step, and after a deal, which is a record. Before that it makes the wares that are due since it looked
//! last; nothing else does. A module that waited for something begins when X4 looks: so when it looks matters. Therefore a
//! station's stock moves only in steps all PCs share: in that event, in a record, and when a script looks that every PC
//! runs. The owner's own work moves nothing, not even in its own sector: it sees what the last such step left, as X4's own
//! search for offers does. Offers its work asks for are told (`trade`), and so is a look at stock X4 has not renewed for
//! longer than it ever waits (`OLD_AFTER`).
//! How much of each ware a station is to have at most (`TARGETS`) X4 works out when somebody asks, and keeps until it knows
//! that something has changed. Of a worn module it does not know that: a station had other targets on the PC that asked
//! after the damage than on the one that had asked before (MEASURED, s62-fight, step 1,266). So every PC forgets them in
//! the step in which what is told of a module changes (`works_out_anew`), and whoever asks then gets the same.
//! It hears of other changes too, some of them on the PC alone where a hit or a drone makes them, and what it worked out
//! before such a one holds on until the next. One station had other targets on each PC for 2,700 steps, and bought and asked
//! other prices by them, with everything they are made of alike (MEASURED, near27-save, 3eea2, from step 23,300). So every PC
//! forgets them where it renews the station's offers, in the same step, too: no difference outlives the next renewal.
//! `sown_rn_kept`, each PC's own, counts those X4 would have gone on with.
//! The log of a test has a line for every renewal (`asks::renewed`): the first that differs names the station.
//! A place where a station is built (X4's build storage) makes nothing, but keeps since when it lacks a ware its building
//! needs. A look that finds enough of it forgets that second, and a faction's economy, a script every PC runs, reads how
//! long ago it was. The owner's work looks all the time, the other PCs at the next renewal: five such places had
//! forgotten a ware on their owner's PC alone, and one PC sent a freighter which the other did not (MEASURED, s74-long,
//! step 5,333). So it stays as every PC has it, like a station; X4 takes it from the building's slots, see `missing`.
//! THE STATION AROUND A PLAYER. When what is around a player changes, X4 renews the offers of the station there at once,
//! whatever the time (READING: `U::Player`'s ear for that event, 0x704c60), and draws when it is renewed next. On the PC that
//! did not fly the player's ship the event came in an owner's record or with every turn about the ship, where X4's functions
//! run as they are: that PC alone renewed the station (MEASURED: docks15-land1 2 | 22 times, docks15-walk 72 | 0; in
//! docks17-foot a station had other prices from then on, and was renewed next in another step). So the player's own PC tells
//! that renewal, wherever the station is, and every PC makes it in the record's step (`on_around`); the others leave theirs
//! out. `sown_rn_around` is above 0 on the PC whose player it is, `sown_rn_theirs` on the others, `sown_rn_nobodys` stays 0,
//! and `sown_rn_sum` is equal. Not covered: X4 notes in the same place how long the player hears of that station's trades, on
//! each PC in a step of its own (READING: only the scripts of players' own trades and messages ask for that).
//! WHOSE PLAYER IT IS says X4 itself, one call before (`on_hears`), and not the event that is delivered: the player of a ship
//! under way raises this one in their own Move, and X4 delivers it on the spot (READING, 0x71cf10). MEASURED (18-far-resync,
//! 0550h): it was nobody's each time, `sown_rn_nobodys` 8 | 4. So player 2's PC told the renewal, as the owner of the sector,
//! and player 1's PC made it once more, at once and alone: station b41e9 in 3,496, and eight times in the second world.
//! X4 draws when it is renewed next each time, so in 6,905 it was renewed on one PC alone.
//! What a worn module makes: `worn`; one that a fight breaks: `idles`; what a station needs for its drones and missiles:
//! `supplied`.
use core::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering::Relaxed};

use x4::data::{build_storage, class_id, component, container, update_trade_offers_event};
use x4::facts::Slot;
use x4::{Address, Cell, Row, gate, image, lockstep, registry};

use super::books::of_class;
use super::events::count;
use super::travel::MET;
use super::wanted::x4s;
use super::{Decides, afoot, asks, insides, leave, local, pieces, pilot, scans, since, trade};
use crate::determinism::attention::view_points;

/// Seconds of game time after which stock is told to be brought up to date: X4 renews offers every 60 to 69.
const OLD_AFTER: f64 = 75.0;
/// Steps in which that is told once for a station.
const AGAIN: u64 = 300;
/// The two for a condition of a script that this PC tries for all (`truths`): X4 alone would look at the station as it is
/// now. Seconds, for its first try and for one made again: what the rounds before brought up to date passes then, and each
/// round has room for others,
const TRIED_AFTER: [f64; 2] = [0.5, 2.5];
/// steps after it was told or done,
pub(super) const TRIED_AGAIN: u64 = 10;
/// and stations told in one step, at most: a condition may go over all there are.
const TRIED_MAX: u64 = 8;
/// Stations remembered for that.
const STATIONS: usize = 1024;

/// The money a station wants, which X4 keeps like its targets; below 0: to be worked out.
const MONEY: usize = 0x938;
/// Parts of a station one in the other, at most.
const LEVELS: usize = 16;

/// The station whose own renewal X4 delivers now; 0: none.
static RENEWS: AtomicUsize = AtomicUsize::new(0);
/// The stations whose stock was told to be brought up to date last, each with the step.
static ASKED: [Cell<[u64; 2]>; STATIONS] = [const { Cell::new([0; 2]) }; STATIONS];

/// The stations a condition found old,
static TRIED: [Cell<Tried>; STATIONS] = [const { Cell::new(Tried::NONE) }; STATIONS];
/// the step of the last one told, and how many in it.
static TOLD_IN: Cell<(u64, u64)> = Cell::new((0, 0));
/// The condition tried now is tried again.
static IS_AGAIN: AtomicBool = AtomicBool::new(false);
/// The one tried last found one that is brought up to date now.
static IS_OLD: AtomicBool = AtomicBool::new(false);

/// Stations told for a condition, by this PC,
static TRIED_TOLD: AtomicU64 = AtomicU64::new(0);
/// looks that had no room for theirs,
static TRIED_LEFT: AtomicU64 = AtomicU64::new(0);
/// and the most steps from the first try that found one old until every PC brought it up to date.
static TRIED_STEPS: AtomicU64 = AtomicU64::new(0);
/// Renewals of stations in owned sectors, on every PC the same.
static RENEWED: AtomicU64 = AtomicU64::new(0);
/// Every renewal with its step and what the station has and offers then, as one number: the same on every PC. Which of two
/// stations comes first in a step may differ (a module brings the renewal forward by less than a step), so they add up.
static SUM: AtomicU64 = AtomicU64::new(0);
/// Stations whose targets every PC has forgotten.
static ANEW: AtomicU64 = AtomicU64::new(0);
/// Renewals that found targets X4 had kept: each PC's own.
static TARGETS_KEPT: AtomicU64 = AtomicU64::new(0);
/// Ships that had asked here what they need when their sector was handed over: each PC's own.
static SHIPS: AtomicU64 = AtomicU64::new(0);
/// Looks of this PC's own work at its own stations, which moved nothing.
static LOOKS: AtomicU64 = AtomicU64::new(0);
/// Renewals of the station around a player: told by this PC, whose player it is,
static AROUND: AtomicU64 = AtomicU64::new(0);
/// left to the player's PC,
static THEIRS: AtomicU64 = AtomicU64::new(0);
/// and made by X4 here as ever, for no player was known, or the station has no name.
static NOBODYS: AtomicU64 = AtomicU64::new(0);
/// The player X4 has just said hears of a station's trades, whose offers it renews next; 0: none.
static HEARER: AtomicUsize = AtomicUsize::new(0);

/// X4 delivers `event` of `source` from now on.
pub(super) fn begins(event: usize, source: usize) {
    let table = image::address(update_trade_offers_event::global::VTABLE.rva).value();
    let is_renewal = source != 0 && Address::new(event).read::<usize>() == Some(table);
    let is_owned = is_renewal && local::owned(source);
    if is_owned {
        renews_now(Address::new(source));
    }
    RENEWS.store(if is_owned { source } else { 0 }, Relaxed);
}

/// The delivery is over.
pub(super) fn over() {
    let station = RENEWS.load(Relaxed);
    if station != 0 {
        renewed(Address::new(station));
        RENEWS.store(0, Relaxed);
    }
}

/// X4 renews the offers of a station of an owned sector, as every PC does in this step.
pub(super) fn renews() -> bool {
    RENEWS.load(Relaxed) != 0 && !local::works()
}

/// X4 is about to renew the offers of the live `station` of an owned sector, on every PC in this step.
pub(super) fn renews_now(station: Address) {
    let is_known = station.offset(container::NEEDS_CURRENT).load_plain::<u8>() != 0;
    TARGETS_KEPT.fetch_add(is_known.into(), Relaxed);
    forgets_targets(station);
}

/// X4 works out what the live `station` is to have, and the money it wants, when somebody asks next.
pub(super) fn forgets_targets(station: Address) {
    station.offset(container::NEEDS_CURRENT).store_plain::<u8>(0);
    station.offset(MONEY).store_plain::<i64>(-1);
}

/// X4 has renewed the offers of `station`, on every PC in this step.
pub(super) fn renewed(station: Address) {
    count(&RENEWED);
    let key = leave::key_of(station_of(station.value())).unwrap_or(0);
    let kept = &TRIED[lockstep::mix(key) as usize % STATIONS];
    if let Some((steps, now)) = kept.get().done(key, gate::tick()) {
        TRIED_STEPS.fetch_max(steps, Relaxed);
        kept.set(now);
    }
    if !asks::wanted() {
        return;
    }
    let (offers, mark) = trade::offers(station);
    SUM.fetch_add(lockstep::seed(0, gate::tick(), key, mark, 0, 0), Relaxed);
    let [first, second] = insides::of(station);
    asks::renewed(key, offers, mark, [first, second, trade::booked(station)]);
    since::renewed(key, station);
}

/// X4 renews a station's offers: the station, now, and two that stay 0.
pub(super) type RenewFn = extern "C" fn(Address, u64, u64, u64) -> u64;
/// X4 has a player hear of a station's trades: the player, the station's runtime ID, for how many seconds.
pub(super) type HearsFn = extern "C" fn(Address, u64, f64) -> u64;

/// See `HearsFn`.
pub(super) const HEARS: u32 = 0x72_6bb0;

/// Who renews the station around a player.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Around {
    /// X4 here, as ever.
    X4s,
    /// Every PC, for this one tells it.
    Told,
    /// Every PC, for the player's tells it.
    Theirs,
}

/// Who renews the station around the player of `slot`, None: it is no player's, on the PC of the slot `own`; `is_named`: every
/// PC has the station.
pub(super) fn around(slot: Option<u32>, own: u32, is_named: bool) -> Around {
    match slot.filter(|_| is_named) {
        None => Around::X4s,
        Some(slot) if slot == own => Around::Told,
        Some(_) => Around::Theirs,
    }
}

/// What is around `player` has changed: X4 has them hear of the trades of the station there, and renews its offers next.
pub(super) extern "C" fn on_hears(player: Address, station: u64, seconds: f64) -> u64 {
    HEARER.store(player.value(), Relaxed);
    x4s::<HearsFn>(HEARS)(player, station, seconds)
}

/// The player at `hearer`, whom X4 named a moment ago, for one renewal.
pub(super) fn heard(hearer: &AtomicUsize) -> Option<Address> {
    Some(Address::new(hearer.swap(0, Relaxed))).filter(|own| !own.is_null())
}

/// What is around the player `on_hears` was told of has changed, and X4 is to renew the offers of the `station` there.
pub(super) extern "C" fn on_around(station: Address, now: u64, _: u64, _: u64) -> u64 {
    let player = heard(&HEARER);
    if super::requested() && gate::active() && gate::on_frame_thread() && gate::boot_phase() == 3 {
        let slot = player.and_then(|own| afoot::slot_among(u32::MAX, own, scans::player_in));
        let is_named = leave::key_of(station_of(station.value())).is_some();
        let who = around(slot, view_points::local_slot_now(), is_named);
        match who {
            Around::X4s => count(&NOBODYS),
            Around::Theirs => count(&THEIRS),
            Around::Told => {
                count(&AROUND);
                trade::tell_renewal(station, true);
            }
        }
        if who != Around::X4s {
            return 0;
        }
    }
    trade::sites::renew(station, now & 0xff != 0);
    0
}

/// The live `object` is a station.
pub(super) fn is_station(object: Address) -> bool {
    object.component().and_then(|own| own.is_class(class_id::proposed::STATION as i32)) == Some(true)
}

/// X4: whether the container has offers at all.
type TradesFn = extern "C" fn(Address) -> u8;
/// `TradesFn` in a container's class. A ship answers by its macro: it stays as it is for good, on every PC.
const TRADES: Slot = Slot(1123);

/// The live `object` is a station, or a ship that has offers as one does and makes its drones and missiles: a supply ship.
pub(super) fn has_offers(object: Address) -> bool {
    is_station(object) || pilot::is_ship(object) && of_class::<TradesFn>(object, TRADES)(object) != 0
}

/// `part` and what it is in, one in the other. The next one is asked for before the present one is handed out, so the walk
/// must end at the last one itself: behind it there is nothing to read.
pub(super) fn upwards(part: Address) -> impl Iterator<Item = Address> {
    let known = |own: Address| Some(own).filter(|own| !own.is_null());
    let parent = move |own: &Address| known(own.offset(component::PARENT.offset).load_plain::<Address>());
    core::iter::successors(known(part), parent).take(LEVELS)
}

/// Every PC in the same step: what the live `part` of a station makes, or the station itself, counts otherwise from now on.
/// X4 works its targets out when somebody asks next, as after any change of its own.
pub(super) fn works_out_anew(part: Address) {
    if let Some(station) = upwards(part).find(|&own| is_station(own)) {
        forgets_targets(station);
        count(&ANEW);
    }
}

/// Every PC in the same step: the sector of the live `object` gets an owner, or has none any longer. What its worn modules
/// count changes with that (`worn`).
/// A ship has such targets, too, once its pilot has asked for them, and that one asked on the owner's PC alone. No turn tells
/// them. (MEASURED in m82-late: two sectors were handed over, and three ships were otherwise in nothing else.) So every PC
/// forgets them, and whoever asks next gets the same.
pub(super) fn settle(object: Address) {
    if is_station(object) {
        works_out_anew(object);
    } else if pilot::is_ship(object) {
        let is_known = object.offset(container::NEEDS_CURRENT);
        SHIPS.fetch_add((is_known.load_plain::<u8>() != 0).into(), Relaxed);
        is_known.store_plain::<u8>(0);
    }
}

/// Every PC, in the step `ship` crosses the border of a sector with an owner, when the scripts of all aboard have ended: the
/// same for it and for those in its docks. Else it would keep in a sector of nobody's what its owner's PC alone had asked.
pub(super) fn crosses(ship: Address) {
    let count = pieces::under(ship, &MET).unwrap_or(0);
    let all = MET[..count].iter().filter_map(|own| registry::find(own.get())).map(Address::of);
    all.filter(|&own| pilot::is_ship(own)).for_each(settle);
}

/// The live `object` is where a station is built.
fn is_build_storage(object: Address) -> bool {
    object.read::<usize>() == Some(image::address(build_storage::global::VTABLE.rva).value())
}

/// `container` is a station or where one is built, and every PC has it. Nothing else makes wares or keeps what it lacks.
pub(super) fn is_common(container: Address) -> bool {
    (is_station(container) || is_build_storage(container))
        && !leave::only_here(container.offset(component::RUNTIME_ID.offset).load_plain::<u64>())
}

/// The live `container` is a supply ship every PC has. It makes nothing, but like a station it notes since when it lacks what its
/// drones and missiles are made of, and its price goes by that.
pub(super) fn is_common_supplier(container: Address) -> bool {
    pilot::is_ship(container)
        && has_offers(container)
        && !leave::only_here(container.offset(component::RUNTIME_ID.offset).load_plain::<u64>())
}

/// Work of one PC alone looks at a container `there`: whether that moves nothing. In a sector this PC decides for it is so
/// for a station every PC has (`is_common`), and never while every PC renews its offers (`renews`).
pub(super) fn waits(renews: bool, there: Decides, is_common: impl Fn() -> bool) -> bool {
    !renews && (there != Decides::Here || is_common())
}

/// See `waits`.
pub(super) fn stays(container: usize, there: Decides) -> bool {
    waits(renews(), there, || is_common(Address::new(container)))
}

/// This PC's own work looked at the station at `container`, whose stock is `age` seconds old; None: X4 never looked.
pub(super) fn looked(container: usize, age: Option<f64>) {
    count(&LOOKS);
    if age.is_none_or(|age| age > OLD_AFTER) {
        let key = leave::key_of(station_of(container));
        if let Some(key) = key.filter(|&key| is_due(&ASKED, key, gate::tick())) {
            trade::restock(key);
        }
    }
}

/// The runtime ID of the station at `container`.
fn station_of(container: usize) -> u64 {
    Address::new(container).offset(component::RUNTIME_ID.offset).load_plain::<u64>()
}

/// The same for a condition this PC tries for all, wherever the station is: this PC alone tries it. What is old is told at
/// once, and the condition is tried again behind that (`found_old`).
pub(super) fn tried(container: usize, age: Option<f64>) {
    if age.is_some_and(|age| age <= TRIED_AFTER[usize::from(IS_AGAIN.load(Relaxed))]) {
        return;
    }
    let Some(key) = leave::key_of(station_of(container)) else { return };
    let tick = gate::tick();
    let kept = &TRIED[lockstep::mix(key) as usize % STATIONS];
    let before = kept.get();
    if before.is_on_its_way(key, tick) {
        return IS_OLD.store(true, Relaxed);
    }
    if !before.is_due(key, tick) {
        return; // that was done just now, and it is old all the same: X4 has nothing to bring up to date there
    }
    let (last, many) = TOLD_IN.get();
    let many = if last == tick { many } else { 0 };
    let has_room = many < TRIED_MAX;
    kept.set(before.next(key, tick, has_room));
    IS_OLD.store(true, Relaxed);
    if has_room {
        TOLD_IN.set((tick, many + 1));
        count(&TRIED_TOLD);
        trade::restock(key);
    } else {
        count(&TRIED_LEFT);
    }
}

/// This PC tries a condition for all now, or `is_again`.
pub(super) fn begin_try(is_again: bool) {
    IS_AGAIN.store(is_again, Relaxed);
    IS_OLD.store(false, Relaxed);
}

/// The condition tried last looked at a station that is only now brought up to date, on every PC.
pub(super) fn found_old() -> bool {
    IS_OLD.load(Relaxed)
}

/// A station a condition found old.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Tried {
    /// Its key; 0: none.
    key: u64,
    /// The step in which it was told, or done.
    told: u64,
    /// That of the first try that found it so; 0: it is done.
    first: u64,
}

impl Tried {
    /// None.
    pub(super) const NONE: Self = Self { key: 0, told: 0, first: 0 };

    /// The station `key` was told a moment ago, and that is not done.
    pub(super) const fn is_on_its_way(self, key: u64, tick: u64) -> bool {
        !self.is_due(key, tick) && self.first != 0
    }

    /// The station `key` may be told in the step `tick`.
    pub(super) const fn is_due(self, key: u64, tick: u64) -> bool {
        self.key != key || tick.wrapping_sub(self.told) >= TRIED_AGAIN
    }

    /// It is told now, or next time when nothing `has_room`.
    pub(super) const fn next(self, key: u64, tick: u64, has_room: bool) -> Self {
        let first = if self.key == key && self.first != 0 { self.first } else { tick };
        Self { key, told: if has_room { tick } else { tick.wrapping_sub(TRIED_AGAIN) }, first }
    }

    /// Every PC brought the station `key` up to date in the step `tick`: how long that took, if it was to be.
    pub(super) const fn done(self, key: u64, tick: u64) -> Option<(u64, Self)> {
        if self.key != key || self.first == 0 {
            return None;
        }
        Some((tick.wrapping_sub(self.first), Self { told: tick, first: 0, ..self }))
    }
}

/// Where in `asked` the station `key` stands.
pub(super) fn place_of(asked: &[Cell<[u64; 2]>], key: u64) -> &Cell<[u64; 2]> {
    &asked[lockstep::mix(key) as usize % asked.len()]
}

/// Nothing was told for `key` in the `AGAIN` steps before `tick`; now it is.
pub(super) fn is_due(asked: &[Cell<[u64; 2]>], key: u64, tick: u64) -> bool {
    let kept = place_of(asked, key);
    let [last, at] = kept.get();
    let is_due = last != key || tick.wrapping_sub(at) >= AGAIN;
    if is_due {
        kept.set([key, tick]);
    }
    is_due
}

/// Another session begins.
pub(super) fn forget() {
    RENEWS.store(0, Relaxed);
    ASKED.iter().for_each(|kept| kept.set([0; 2]));
    TRIED.iter().for_each(|kept| kept.set(Tried::NONE));
    IS_OLD.store(false, Relaxed);
}

/// The part of the `PERF_UNLIKE` row: this PC's own tries.
pub(super) fn unlike_fields(row: &mut Row<'_>) {
    row.u64("sown_fr_told", TRIED_TOLD.load(Relaxed));
    row.u64("sown_fr_left", TRIED_LEFT.load(Relaxed));
    row.u64("sown_fr_steps_max", TRIED_STEPS.load(Relaxed));
    row.u64("sown_rn_around", AROUND.load(Relaxed));
    row.u64("sown_rn_theirs", THEIRS.load(Relaxed));
    row.u64("sown_rn_nobodys", NOBODYS.load(Relaxed));
}

/// The part of the `PERF_MORE` row.
pub(super) fn more_fields(row: &mut Row<'_>) {
    row.u64("sown_rn_anew", ANEW.load(Relaxed));
    row.u64("sown_rn_ships", SHIPS.load(Relaxed));
}

/// The part of the `PERF_LATEST` row.
pub(super) fn latest_fields(row: &mut Row<'_>) {
    row.u64("sown_rn_kept", TARGETS_KEPT.load(Relaxed));
}

/// The part of the BACKGROUND row.
pub(super) fn fields(row: &mut Row<'_>) {
    row.u64("sown_rn_done", RENEWED.load(Relaxed));
    row.u64("sown_rn_looks", LOOKS.load(Relaxed));
    row.hex_u64("sown_rn_sum", SUM.load(Relaxed));
}
