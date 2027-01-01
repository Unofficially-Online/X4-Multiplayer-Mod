//! What a station buys and makes to have enough drones and missiles depends on how many it has (`stores`). X4 works
//! that out with each renewal of the station's offers, and after each change of the wares it keeps for this, on every
//! PC in the same step. In a sector one PC works out for all, the drones fly and die on that PC alone, and only there
//! a missile is fired. So the owner's station offered to buy other wares than on the other PCs, and kept others back.
//!
//! So every PC works it out with the numbers that were told last. It keeps them here, from the step on in which the
//! sector got an owner, for then the world is the same everywhere; X4 gets them for as long as it looks, and what it then
//! makes or takes away is added to what the station has. The owner tells the numbers anew (`records::STORES`) when it reads
//! the sector for its next record. The other PCs need them as well: a drone that flew home is taken away there by a
//! record, and X4 counts it off itself, while the owner still goes by what was told before.
//!
//! When it makes something matters as well, for that takes the wares it keeps for it. X4 has a station do so whenever
//! these wares change, which every PC sees in one step, but also whenever a drone comes home, and a drone it did not
//! expect it takes apart: those wares are kept, too. In a sector with an owner a drone comes home on the owner's PC
//! alone, and with each turn some may on the others alone (READING). One PC's station had made drones of wares the
//! others' still had (MEASURED, s82-busy and p82-land-seat: stations made supplies 44 times more on one PC, and a
//! factory's next offers were other ones; that the drones did it is INFERENCE). So in such a sector a station does
//! neither by itself: its owner tells (`SUPPLY`, `APART`), and in the record's step it does it on every PC. The wait is
//! that of any record, less than a second or two.
//!
//! A DRONE THAT COMES HOME UNEXPECTED is taken apart by any ship and any building place, too (READING, 0x4d9b50 and 0x42c720, which
//! every container has), and until row 591 they did so on each PC by themselves. MEASURED (r60on-dayAr-0595w17-1, world 2): the
//! building place SGP-366 had 50 energy cells more in its hold at 10,428, and at 15,143 1 drone component and 10 smart chips more
//! among its supplies, on the PC alone that did not work its sector out: together what one transport drone is made of. It had the same
//! drones at home on both. r60on-dayA-0595w14-1, 58,415: a transport ship with a drone component and 50 cells among its supplies on
//! one PC alone. So taking apart is told of whoever has a name for all (`leaves`): the owner tells, and every PC does it in the
//! record's step. `X4MP_DRONES_APART=0`, the host's: stations and supply ships alone, as before.
//! `sown_su_others`: what the others took apart so, and `sown_su_gone`: told of somebody who was not there any more, both the same
//! on every PC and part of this. NOT COVERED: what such ships and places MAKE of these wares, each PC by its own numbers of drones.
//! `sown_su_alone`, each PC's own, counts that in sectors with an owner: unlike numbers say that it parts their supplies.
//!
//! WHICH DRONES ARE OUT is told without those in traffic that one PC alone has (`traffic`), but X4 counts these as out, too.
//! And of a kind it has too many of X4 takes apart only what is at home (READING, 0x429ad0). MEASURED (near34-wheelred, between
//! 13,621 and 13,640; all else in step to the end): one PC had what one drone more is made of among its supplies, and 50 energy
//! cells more in stock, and its offers were other ones; nothing told was unlike. That one of the drones was in such traffic is
//! INFERENCE. So while X4 looks it finds no drone out but those that were told (`stores::counted`), and the others are out again
//! behind it. `sown_sp_air` counts them, each PC its own: above 0 this stands.
//!
//! `sown_sp_done`, `sown_sp_sum`, `sown_sp_begun` and `sown_su_apart` are equal on every PC, or this does not do what it
//! says. Not covered: what a player's menu takes out of a station's supplies.
//!
//! A SUPPLY SHIP does all that a station does here: it has offers, and with each renewal X4 takes the wares for the missiles and
//! drones it lacks out of its hold (READING, 0x4079e0). On its owner's PC alone such wares went, and its offers were others
//! until it left the sector (MEASURED, rs-F-0533, 84e05, from the renewal of 5,503 on: 24 energy cells and 7 missile
//! components, set right when it crossed in 17,738); that it had fired missiles there is INFERENCE. So the same is kept and
//! told of it, whosever it is, and it goes on with the missiles it has there. `sown_sp_ships`, above 0 and equal on every PC:
//! this stands.
//!
//! WHAT A SCRIPT EVERY PC RUNS IS TOLD OF IT. The missions to deliver a fleet, to board or to destroy a ship compare what a
//! ship carries with what was asked for (READING: `ammostorage`, one place of X4's own scripts, five missions). A player's
//! ship that fights far away uses missiles and flares up, and loses drones, on its owner's PC alone: it would be good enough
//! on one PC and not on the next. So the same is kept of the players' ships, and told anew with the owner's record about the
//! sector when it is otherwise since; such a script gets what was told, on the owner's PC too, one record old at most
//! (`answer`). A ship goes on with what it has there: the missiles it shot since do not come back. A condition asks the owner
//! as before (`truths`), which is quicker. The same goes for a station's drones that are at home: a trader without drones of
//! its own passes stations by that have none to unload it (READING, two places). And when a player lets a ship lay something
//! out in a menu, every PC does so from what was told (`from_the_told`): one that had none left would have had the thing
//! missing.
//! `sown_sq_told`, `_asked`, `_sum`, `_begun` and `_untold` are equal on every PC; `sown_sq_otherwise` is each PC's own:
//! answers X4 would have given otherwise.
//! Not covered: ships of other factions, whose missiles no script of X4's asks for; and what a script or a player's click
//! has just added or taken, until the next record, but for what a ship lays out.
use core::ffi::CStr;
use core::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};

use x4::c::Opaque;
use x4::data::component;
use x4::data::property_path::proposed as property_path;
use x4::data::ware_amounts::proposed::COUNT;
use x4::{Address, Cell, Row, gate, guard, lockstep, registry};

use super::events::count;
use super::stores::{self, THINGS, Thing, Things};
use super::trade::sites::{self, Site};
use super::wanted::x4s;
use super::{Decides, built, decides, hurt, leave, local, pilot, records, stock, trade, turns};
use crate::players::factions::faction_present;

/// X4 adds what the station `station` wants for its supplies to what it buys: the station, the list.
pub(super) type WishFn = extern "C" fn(Address, Address) -> usize;
/// X4 has the station make its supplies of the wares it keeps for them, and take apart what is too many.
pub(super) type MakeFn = extern "C" fn(Address) -> usize;
/// X4 takes things of the station apart and keeps their wares: the station, the macro, how many, whether they go from what
/// it has, and three more yes or no. How many it were.
pub(super) type ApartFn = extern "C" fn(Address, Address, u32, u8, u8, u8, u8) -> u32;

/// See `WishFn`.
pub(super) const WISH: u32 = 0x42_ae40;
/// Stations of all sectors with an owner, at most,
const STATIONS: usize = 1 << 12;
/// and so many places are looked at for one.
const PROBES: usize = 32;
/// Records that stay free for what cannot wait.
const SPARE: usize = 256;
/// Stations remembered as told (`ASKED`).
const TOLD_LATELY: usize = 256;

/// What the stations of the sectors with an owner have for everybody.
pub(super) struct Kept<const N: usize> {
    /// Whose place it is: the station's runtime ID, 0: nobody's; its sector, 0: the station's is free.
    whose: [Cell<(u64, u64)>; N],
    /// What it has.
    things: [Cell<[Thing; THINGS]>; N],
}

impl<const N: usize> Kept<N> {
    /// None.
    pub(super) const fn new() -> Self {
        Self {
            whose: [const { Cell::new((0, 0)) }; N],
            things: [const { Cell::new([Thing::NONE; THINGS]) }; N],
        }
    }

    /// The places the station `runtime` can have; 0 has none.
    fn places(runtime: u64) -> impl Iterator<Item = usize> {
        let first = lockstep::mix(runtime) as usize;
        (0..PROBES).filter(move |_| runtime != 0).map(move |i| first.wrapping_add(i) % N)
    }

    /// The station `runtime` in the sector `sector` has `things` for everybody. False: there is no room for it;
    /// `is_gone`: the station with this runtime ID is not there any longer.
    pub(super) fn keep(&self, own: (u64, u64), things: &[Thing], is_gone: impl Fn(u64) -> bool) -> bool {
        let place =
            |fits: &dyn Fn((u64, u64)) -> bool| Self::places(own.0).find(|&at| fits(self.whose[at].get()));
        let place = place(&|kept| kept.0 == own.0)
            .or_else(|| place(&|kept| kept.1 == 0))
            .or_else(|| place(&|kept| is_gone(kept.0)));
        if let Some(at) = place {
            self.whose[at].set(own);
            self.things[at].with_mut(|kept| {
                let own = things.iter().copied().chain(core::iter::repeat(Thing::NONE));
                kept.iter_mut().zip(own).for_each(|(to, own)| *to = own);
            });
        }
        place.is_some()
    }

    /// What the station `runtime` in the sector `sector` has for everybody, None: nothing is kept.
    pub(super) fn of(&self, runtime: u64, sector: u64) -> Option<Things> {
        let at =
            Self::places(runtime).find(|&at| self.whose[at].get() == (runtime, sector) && sector != 0)?;
        let mut all = Things::new();
        self.things[at].with_mut(|kept| {
            for own in kept.iter().filter(|own| !own.is_none()) {
                if let Some(to) = all.thing(own.name) {
                    *to = *own;
                }
            }
        });
        Some(all)
    }

    /// Nothing of the sector `sector` is kept any longer.
    pub(super) fn forget(&self, sector: u64) {
        self.whose.iter().filter(|own| own.get().1 == sector).for_each(|own| own.set((0, 0)));
    }
}

/// This session's.
static KEPT: Kept<STATIONS> = Kept::new();

/// Times X4 worked something out for a station of a sector with an owner: the same on every PC,
static DONE: AtomicU64 = AtomicU64::new(0);
/// of these those for a supply ship, the same on every PC, too,
static TRADERS: AtomicU64 = AtomicU64::new(0);
/// and those where this PC's station had other numbers than told.
static OTHERWISE: AtomicU64 = AtomicU64::new(0);
/// Drones X4 counted as out here and nobody was told of, left out while it looked: each PC has its own.
static AIR: AtomicU64 = AtomicU64::new(0);
/// Stations that nothing was kept of: they are new.
static NEW: AtomicU64 = AtomicU64::new(0);
/// Stations told anew by this PC,
static SENT: AtomicU64 = AtomicU64::new(0);
/// or by any owner: the same on every PC.
static TOLD: AtomicU64 = AtomicU64::new(0);
/// Stations there was no room for, or with things that have no name.
static LEFT: AtomicU64 = AtomicU64::new(0);
/// What the stations had after X4 worked, with the step, in no order: the same on every PC.
static SUM: AtomicU64 = AtomicU64::new(0);
/// What the stations of each sector had when it got an owner, in no order: the same on every PC.
static BEGUN: AtomicU64 = AtomicU64::new(0);

/// The owner's stations of which it is told that they make their supplies, each with the step, until that is done.
static ASKED: [Cell<[u64; 2]>; TOLD_LATELY] = [const { Cell::new([0; 2]) }; TOLD_LATELY];
/// Times this PC's X4 wanted to do one of the two by itself, in a sector with an owner: each PC has its own.
static WAITED: AtomicU64 = AtomicU64::new(0);
/// Things taken apart in the step of a record: the same on every PC.
static APART: AtomicU64 = AtomicU64::new(0);
/// Those of ships and places that are no stations and have no offers.
static OTHERS: AtomicU64 = AtomicU64::new(0);
/// Told of somebody who was gone by then: the same on every PC.
static GONE: AtomicU64 = AtomicU64::new(0);
/// What ships and places without offers made by themselves here, in sectors with an owner: each PC has its own.
static ALONE: AtomicU64 = AtomicU64::new(0);
/// The switch of `leaves` for whoever has no offers,
const SWITCH: &CStr = c"X4MP_DRONES_APART";
/// and whether it is on.
static IS_ON: AtomicBool = AtomicBool::new(true);
/// In a container: its list of the wares kept for supplies, null without any (READING, 0x428970).
const WARES: usize = 0xad0;

/// X4's numbers of what a script asks for: `ammostorage`, `units` and `availableunits`, which are those that are not out.
const ASKED_FOR: [u32; 3] = [0x29, 0x532, 0x48];
/// Players' ships told of by a record: the same on every PC, as are
static SHIPS: AtomicU64 = AtomicU64::new(0);
/// what they had when their sector got its owner, in no order,
static SHIPS_BEGUN: AtomicU64 = AtomicU64::new(0);
/// the questions of scripts that every PC runs,
static ASKS: AtomicU64 = AtomicU64::new(0);
/// what these were answered from,
static ASKS_SUM: AtomicU64 = AtomicU64::new(0);
/// and those about somebody nothing is kept of.
static UNTOLD: AtomicU64 = AtomicU64::new(0);
/// Answers X4 would have given otherwise on this PC.
static NOT_X4S: AtomicU64 = AtomicU64::new(0);

/// Another session begins.
pub(super) fn forget() {
    [&SHIPS, &SHIPS_BEGUN, &ASKS, &ASKS_SUM, &UNTOLD, &NOT_X4S]
        .into_iter()
        .for_each(|own| own.store(0, Relaxed));
    KEPT.whose.iter().for_each(|own| own.set((0, 0)));
    ASKED.iter().for_each(|own| own.set([0; 2]));
    [&APART, &OTHERS, &GONE].into_iter().for_each(|own| own.store(0, Relaxed));
    IS_ON.store(turns::number(SWITCH) != Some(0), Relaxed);
    SUM.store(0, Relaxed);
    BEGUN.store(0, Relaxed);
}

/// The runtime ID of the object at `object`.
fn runtime_of(object: Address) -> u64 {
    object.offset(component::RUNTIME_ID.offset).load_plain::<u64>()
}

/// What the live `object` has is kept for everybody: it is a station or a supply ship, or a ship of a player's faction.
pub(super) fn is_kept(object: Address) -> bool {
    stock::has_offers(object)
        || pilot::is_ship(object) && faction_present::is_a_players(Opaque::of_value(object.value()))
}

/// See `Kept::keep`.
fn keep(station: Address, sector: u64, things: &Things) {
    if !KEPT.keep((runtime_of(station), sector), things.all(), |runtime| registry::find(runtime).is_none()) {
        count(&LEFT);
    }
}

/// One number made of `things`, in whatever order they are.
fn mark(things: &[Thing]) -> u64 {
    let each = |own: &Thing| built::more(0, own.name, own.all.into(), own.out.into());
    things.iter().fold(0, |sum, own| sum.wrapping_add(each(own)))
}

/// What a station has that had `own`, when X4 made `now` of `told`: that comes on top. None: too many things.
pub(super) fn on_top(own: &[Thing], told: &[Thing], now: &[Thing]) -> Option<Things> {
    let of = |all: &[Thing], name| all.iter().find(|one| one.name == name).copied().unwrap_or(Thing::NONE);
    let mut all = Things::new();
    for name in own.iter().chain(told).chain(now).map(|one| one.name) {
        let [own, told, now] = [own, told, now].map(|all| of(all, name));
        let to = all.thing(name)?;
        to.all = (own.all + now.all).saturating_sub(told.all);
        to.out = (own.out + now.out).saturating_sub(told.out);
    }
    Some(all)
}

/// So many drones more are out by `own` than by `told`.
pub(super) fn more_out(own: &[Thing], told: &[Thing]) -> u64 {
    let mut many = 0;
    stores::each_apart(own, told, true, |own, told| many += u64::from(own.out.saturating_sub(told.out)));
    many
}

/// X4 finds `told` in the live `object`, where it counts `here`.
fn lay(object: Address, here: &Things, told: &Things) {
    AIR.fetch_add(more_out(here.all(), told.all()), Relaxed);
    stores::put_all(object, here.all(), told.all());
}

/// X4 does `work`, which only looks, while the live `object`, where it counts `here`, has `told`.
fn laid<R: Default>(object: Address, here: &Things, told: &Things, work: impl FnOnce() -> R) -> R {
    lay(object, here, told);
    guard::finally(work, || match stores::counted(object) {
        Some(now) => stores::put_all(object, now.all(), here.all()),
        None => count(&LEFT),
    })
}

/// Every PC in the same step: X4 does `work`, which looks at what the live `object` carries and takes nothing of it. It finds
/// what its owner has `told`, whatever is here; `otherwise` counts where that is something else.
pub(super) fn with<R: Default>(
    object: Address,
    told: &Things,
    otherwise: &AtomicU64,
    work: impl FnOnce() -> R,
) -> R {
    match stores::counted(object).filter(|here| are_apart(here.all(), told.all())) {
        Some(here) => {
            count(otherwise);
            laid(object, &here, told, work)
        }
        None => work(),
    }
}

/// The things at `own` are not those at `told`.
pub(super) fn are_apart(own: &[Thing], told: &[Thing]) -> bool {
    let mut is_apart = false;
    stores::each_apart(own, told, true, |_, _| is_apart = true);
    is_apart
}

/// What is kept for everybody of the live `station`, for the log of a test (`since`). None: nothing.
pub(super) fn kept_of(station: Address) -> Option<Things> {
    KEPT.of(runtime_of(station), local::sector_key(station.value()))
}

/// `work` is X4's, about how many the live `station` has: it finds what was told, on every PC.
fn as_told(station: Address, work: impl FnOnce() -> usize) -> usize {
    let sector = local::sector_key(station.value());
    if decides(sector) == Decides::Everyone || !stock::has_offers(station) {
        return work();
    }
    let Some(own) = stores::counted(station) else {
        count(&LEFT);
        return work();
    };
    let told = KEPT.of(runtime_of(station), sector).unwrap_or_else(|| {
        count(&NEW);
        stores::of(station).unwrap_or(own)
    });
    if are_apart(own.all(), told.all()) {
        count(&OTHERWISE);
        lay(station, &own, &told);
    }
    let answer = work();
    let Some(now) = stores::counted(station) else {
        count(&LEFT);
        return answer;
    };
    keep(station, sector, &now);
    match on_top(own.all(), told.all(), now.all()) {
        Some(own) => stores::put_all(station, now.all(), own.all()),
        None => count(&LEFT),
    }
    count(&DONE);
    if !stock::is_station(station) {
        count(&TRADERS);
    }
    let key = leave::key_of(runtime_of(station)).unwrap_or(0);
    SUM.fetch_add(built::more(0, key, mark(now.all()), gate::tick()), Relaxed);
    answer
}

/// X4 renews the offers of `station`, and asks what it wants for its supplies.
pub(super) extern "C" fn on_wish(station: Address, list: Address) -> usize {
    as_told(station, || x4s::<WishFn>(WISH)(station, list))
}

/// The key of `station` when it does nothing about its supplies by itself, 0 when its owner is another PC. None: it lies in
/// a sector of everybody's, or nobody else has it.
fn waits(station: Address) -> Option<u64> {
    if stock::has_offers(station) { told_of(station) } else { None }
}

/// See `waits`; this is asked where `object` is to take something apart, and holds for whoever has a name for all.
fn leaves(object: Address) -> Option<u64> {
    if IS_ON.load(Relaxed) { told_of(object) } else { waits(object) }
}

/// See `waits`, whatever `object` is.
fn told_of(object: Address) -> Option<u64> {
    let there = decides(local::sector_key(object.value()));
    if there == Decides::Everyone {
        return None;
    }
    let key = leave::key_told(runtime_of(object))?;
    count(&WAITED);
    Some(if there == Decides::Here { key } else { 0 })
}

/// X4 has the station make its supplies.
fn make(station: Address) -> usize {
    as_told(station, || sites::original::<MakeFn>(Site::Supplies)(station))
}

/// See `make`, for a `station` that does it on each PC by itself: what it has more of then is counted where its sector has an
/// owner. Most keep no such wares and are not looked at.
fn make_here(station: Address) -> usize {
    let wares = station.offset(WARES).load_plain::<Address>();
    let is_watched = !wares.is_null()
        && wares.offset(COUNT).load_plain::<usize>() != 0
        && !stock::has_offers(station)
        && decides(local::sector_key(station.value())) != Decides::Everyone;
    let before = is_watched.then(|| stores::counted(station)).flatten();
    let answer = make(station);
    if let Some((before, now)) = before.and_then(|before| Some((before, stores::counted(station)?))) {
        ALONE.fetch_add(more(now.all(), before.all()), Relaxed);
    }
    answer
}

/// So many things more there are by `own` than by `told`.
pub(super) fn more(own: &[Thing], told: &[Thing]) -> u64 {
    let mut many = 0;
    stores::each_apart(own, told, true, |own, told| many += u64::from(own.all.saturating_sub(told.all)));
    many
}

/// The wares `station` keeps for its supplies have changed, or one of its drones came home.
pub(super) extern "C" fn on_make(station: Address) -> usize {
    match waits(station) {
        None => return make_here(station),
        Some(key) if key != 0 && stock::is_due(&ASKED, key, gate::tick()) => {
            records::tell(trade::SUPPLY, &[key, 0, 0, 0, 0, 0, 0, 0]);
        }
        Some(_) => {}
    }
    0
}

/// Do `trade::SUPPLY`. X4 raises the event once more when it has made something: the owner tells that, too.
pub(super) fn go_make(numbers: &records::Numbers) -> Option<()> {
    let key = numbers[0];
    let asked = stock::place_of(&ASKED, key);
    if asked.get()[0] == key {
        asked.set([0; 2]);
    }
    make(leave::here(key)?);
    Some(())
}

/// Three yes or no as one number,
pub(super) fn packed(all: [u8; 3]) -> u64 {
    all.iter().enumerate().fold(0, |sum, (at, &one)| sum | u64::from(one != 0) << at)
}

/// and they again.
pub(super) fn unpacked(all: u64) -> [u8; 3] {
    [0, 1, 2].map(|at| (all >> at & 1) as u8)
}

/// `station` takes `number` of `thing` apart: a drone it did not expect home, or what has no room any longer.
pub(super) extern "C" fn on_apart(
    station: Address,
    thing: Address,
    number: u32,
    from_own: u8,
    a: u8,
    b: u8,
    c: u8,
) -> u32 {
    let own = || sites::original::<ApartFn>(Site::Apart)(station, thing, number, from_own, a, b, c);
    if thing.is_null() || number == 0 || from_own != 0 {
        return own();
    }
    let Some(name) = stores::name_of(thing) else {
        return own();
    };
    match leaves(station) {
        None => return own(),
        Some(0) => {}
        Some(key) => {
            records::tell(trade::APART, &[key, name, number.into(), packed([a, b, c]), 0, 0, 0, 0]);
        }
    }
    number
}

/// Do `trade::APART`.
pub(super) fn go_apart(numbers: &records::Numbers) -> Option<()> {
    let [key, name, number, marks, ..] = *numbers;
    let Some(station) = leave::here(key) else {
        count(&GONE);
        return Some(());
    };
    let thing = stores::macro_of(name)?;
    let [a, b, c] = unpacked(marks);
    sites::original::<ApartFn>(Site::Apart)(station, thing, number as u32, 0, a, b, c);
    APART.fetch_add(number, Relaxed);
    if !stock::has_offers(station) {
        OTHERS.fetch_add(number, Relaxed);
    }
    Some(())
}

/// The owner of the sector `sector`, right after a step: it has read the live `object` for a record.
pub(super) fn read(sector: u64, object: Address) {
    if !is_kept(object) || records::free() <= SPARE {
        return;
    }
    let runtime = runtime_of(object);
    let is_ship = !stock::is_station(object);
    let told = KEPT.of(runtime, sector);
    let is_apart =
        stores::of(object).is_some_and(|own| told.map_or(is_ship, |told| are_apart(own.all(), told.all())));
    if let Some(key) = leave::key_of(runtime).filter(|&key| is_apart && !records::are_about(key))
        && stores::tell(key, object, true)
    {
        count(&SENT);
    }
}

/// Every PC, in the step of a record: the live `object` has `told`, and nothing else when `is_all`. True: it is one of this
/// PC's, a station or a ship that `goes_on`, which keeps what it has; X4 gets this when it works something out, and a script
/// when it asks.
pub(super) fn tell(object: Address, told: &[Thing], is_all: bool, goes_on: bool) -> bool {
    if !is_kept(object) {
        return false;
    }
    let is_station = stock::is_station(object);
    if is_all {
        count(if is_station { &TOLD } else { &SHIPS });
    }
    let sector = local::sector_key(object.value());
    let decided = decides(sector);
    if decided == Decides::Everyone {
        return false;
    }
    let mut all = KEPT.of(runtime_of(object), sector).filter(|_| !is_all).unwrap_or(Things::new());
    for own in told {
        match all.thing(own.name) {
            Some(to) => *to = *own,
            None => count(&LEFT),
        }
    }
    keep(object, sector, &all);
    decided == Decides::Here && (is_station || goes_on)
}

/// Every PC in the same step: the live `object` has just got `told`. When its sector is handed over that is some steps
/// before it is nobody's, and its offers may be renewed between.
pub(super) fn has(object: Address, told: &Things) {
    let sector = local::sector_key(object.value());
    if decides(sector) != Decides::Everyone && is_kept(object) {
        keep(object, sector, told);
    }
}

/// Every PC in the same step: X4 does `work`, which may take some of what the live `object` carries. It finds what was told
/// last, so the thing is there on every PC or on none; what it took is gone from what is here, too.
pub(super) fn from_the_told<R>(object: Address, work: impl FnOnce() -> R) -> R {
    let sector = local::sector_key(object.value());
    let is_told = decides(sector) != Decides::Everyone && is_kept(object);
    let told = is_told.then(|| KEPT.of(runtime_of(object), sector)).flatten();
    let Some((told, here)) = told.zip(stores::counted(object)) else { return work() };
    lay(object, &here, &told);
    let answer = work();
    let Some(now) = stores::counted(object) else {
        count(&LEFT);
        return answer;
    };
    keep(object, sector, &now);
    let own = on_top(here.all(), told.all(), now.all());
    if own.is_none() {
        count(&LEFT); // too many kinds: what is here stays, and X4 never keeps what was told
    }
    stores::put_all(object, now.all(), own.as_ref().unwrap_or(&here).all());
    answer
}

/// Every PC in the same step: the live `ship` has laid out one `thing`.
pub(super) fn took(ship: Address, thing: Address) {
    let sector = local::sector_key(ship.value());
    if let Some((mut told, name)) = KEPT.of(runtime_of(ship), sector).zip(stores::name_of(thing)) {
        if let Some(own) = told.thing(name) {
            own.all = own.all.saturating_sub(1);
        }
        keep(ship, sector, &told);
    }
}

/// A script asks for the property with X4's number `number`: what somebody carries.
pub(super) fn covers(number: u32) -> bool {
    ASKED_FOR.contains(&number)
}

/// A script that every PC runs (`is_common`), or that of a ship outside, asks for what the live thing at `object` carries: for
/// `property`, and further along `way`. True: it has X4's answer from what was told; false: X4's own is right. None: nothing
/// is kept of it.
pub(super) fn answer(object: usize, property: Address, way: Address, is_common: bool) -> Option<bool> {
    /// The words of X4's way.
    const WORDS: usize = property_path::BYTES as usize / size_of::<u64>();
    let (own, sector) = (Address::new(object), local::sector_key(object));
    if decides(sector) == Decides::Everyone || !is_kept(own) {
        return None;
    }
    let runtime = runtime_of(own);
    let Some(told) = KEPT.of(runtime, sector) else {
        if is_common {
            count(&UNTOLD);
        }
        return None;
    };
    if is_common {
        count(&ASKS);
        let key = leave::key_by_all(runtime).unwrap_or(0);
        ASKS_SUM.fetch_add(built::more(0, key, mark(told.all()), gate::tick()), Relaxed);
    }
    let here = stores::counted(own).filter(|here| are_apart(here.all(), told.all()));
    let Some(here) = here else { return Some(false) };
    count(&NOT_X4S);
    let before = way.load_plain::<[u64; WORDS]>();
    let is_there = laid(own, &here, &told, || hurt::as_it_is(object, property, way));
    if !is_there {
        way.store_plain::<[u64; WORDS]>(before);
    }
    Some(is_there)
}

/// Every PC: from now on somebody decides for the sector `sector`; `begin` says what is in it.
pub(super) fn begins(sector: u64) {
    KEPT.forget(sector);
}

/// Every PC: the live `object`, with the portable key `key`, is in the sector `sector` that begins.
pub(super) fn begin(sector: u64, key: u64, object: Address) {
    if !is_kept(object) {
        return;
    }
    let Some(things) = stores::of(object) else {
        return count(&LEFT);
    };
    let begun = if stock::is_station(object) { &BEGUN } else { &SHIPS_BEGUN };
    begun.fetch_add(built::more(0, key, mark(things.all()), sector), Relaxed);
    keep(object, sector, &things);
}

/// The part of the `PERF_LAST` row.
pub(super) fn fields(row: &mut Row<'_>) {
    for (name, value) in [
        ("sown_sp_done", &DONE),
        ("sown_sp_otherwise", &OTHERWISE),
        ("sown_sp_air", &AIR),
        ("sown_sp_ships", &TRADERS),
        ("sown_sp_new", &NEW),
        ("sown_sp_sent", &SENT),
        ("sown_sp_told", &TOLD),
        ("sown_sp_left", &LEFT),
        ("sown_su_waited", &WAITED),
        ("sown_su_apart", &APART),
    ] {
        row.u64(name, value.load(Relaxed));
    }
    row.hex_u64("sown_sp_sum", SUM.load(Relaxed));
    row.hex_u64("sown_sp_begun", BEGUN.load(Relaxed));
}

/// The part of the row with the youngest counters.
pub(super) fn next_fields(row: &mut Row<'_>) {
    for (name, own) in [("sown_su_others", &OTHERS), ("sown_su_gone", &GONE), ("sown_su_alone", &ALONE)] {
        row.u64(name, own.load(Relaxed));
    }
}

/// The part of `PERF_FRESH`: what scripts are told of it. All but the last are the same on every PC.
pub(super) fn unlike_fields(row: &mut Row<'_>) {
    row.u64("sown_sq_told", SHIPS.load(Relaxed));
    row.u64("sown_sq_asked", ASKS.load(Relaxed));
    row.hex_u64("sown_sq_sum", ASKS_SUM.load(Relaxed));
    row.hex_u64("sown_sq_begun", SHIPS_BEGUN.load(Relaxed));
    row.u64("sown_sq_untold", UNTOLD.load(Relaxed));
    row.u64("sown_sq_otherwise", NOT_X4S.load(Relaxed));
}
