//! What a script has a ship throw out of its hold: a miner what nobody buys, a ship that flees or that was stopped some of
//! what it carries. In an owned sector that script runs on the owner's PC alone: there alone the crates floated, and there
//! alone the wares were gone from the hold.
//!
//! So the owner tells the ship, the ware and how much of it (`records`), and in the record's step every PC, the owner too,
//! has X4 throw it out, with the record's own random word and numbers all PCs share. What the hold has is the same on
//! every PC then (`trade`). The ship itself may be some metres apart there; where the crates float the owner tells with
//! its turn, as of all things.
//!
//! But a crate has its key from the zone it comes to float in, and X4 changes a ship's zone in the owner's sectors on the
//! owner's PC alone. MEASURED in four of six games, 22 of 3,600 turns: the owner had crates nobody else had, and the others
//! had some of the very same step that nobody could take away; who comes there then finds other loot than the others. So
//! with what is thrown out goes the ship's zone, or its dock, and with a death too (`leave`), and every PC, the owner too,
//! puts it there first (`into_place`).
//! That zone may be one X4 has made since the sector has its owner: no other PC knows it before a turn tells it, or before the
//! sector is handed over. MEASURED (hl12-loop, 0512): ship 76eed came into such a zone on its owner's PC in 2,162 and was a
//! wreck in 2,390; the record had no place for it, and what fell out, three crates, had other names on each PC. They stood
//! there twice, and the two meetings that sector had in 3,320 and 5,720 opened out of step. So the owner tells such a zone in
//! front of the death or the drop (`told_place`, `open_zones`). `sown_dr_zones` counts what came out in one, on this PC alone,
//! and `sown_dr_nameless` what hung in one the others will not know: goal 0.
//!
//! What the police finds in the pilot's own pockets goes the same way: the crates float there, in the zone the owner had the
//! ship in, and the pockets are emptied. What is put into somebody's pockets is told, too (`doings`, `loot`), so every PC
//! finds the same in them.
//!
//! The script hears which wares come out and how much of them, but not yet of a crate. What it keeps the crates under, for
//! another ship to pick them up, gets them when they are out (both: `exchange`).
//!
//! A cube of pressed scrap comes out by a record of this kind, too (`pressed`, `presses`), without a script.
//!
//! Not covered: a ship the police stopped looks whether a crate is there, and says another line of the pilot's; it only says
//! it where a player sees the ship, and such a sector has no owner. And what is laid out: mines, satellites, towers.
use core::ffi::CStr;
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use x4::data::ware_amounts::proposed::{COUNT, ENTRY_SIZE, ROOM, SIZE};
use x4::data::{component, value, zone};
use x4::{Address, Row, image, mem};

use super::attention::runtime_of;
use super::commands::Runs;
use super::doings::{self, Told};
use super::events::count;
use super::gives::key_at;
use super::records::{self, Numbers};
use super::wanted::{as_its, who, x4s};
use super::wishes::{Asks, SERIAL};
use super::{built, exchange, hands, lacks, leave, local, open_zones, pieces, pilot, pressed, trade, values};
use crate::determinism::attention::view_points;

/// X4 throws wares out of a ship: the ship, where the crates go, the wares with their amounts, whether a crate has what a
/// bundle of the ware is made of, and whether it is to be taken apart when somebody takes it aboard. Whether any came out.
/// X4's callers pass these five, and leave the places of two more free on their stack: X4 WRITES there (MEASURED in its code,
/// 0x3fe8e2 and 0x3fea10). Whoever calls it with five loses what lies there.
pub(super) type DropFn = extern "C" fn(Address, Address, Address, u8, u8, usize, usize) -> u64;
/// The same as X4's callers have it, for who stands in its place.
pub(super) type OnDropFn = extern "C" fn(Address, Address, Address, u8, u8) -> u64;
/// X4 throws things out of somebody's pockets: who, where the crates go, the wares with their amounts, and the kind of a
/// crate that takes them all, if there is to be one. Whether any came out.
pub(super) type PocketsFn = extern "C" fn(Address, Address, Address, Address) -> u64;
/// X4 lets an object go that a list holds: the place in the list.
type LetGoFn = extern "C" fn(Address);
/// X4 gives a list's memory back: nothing, where it is, for how many objects.
type FreeFn = extern "C" fn(usize, usize, usize);

/// See `DropFn`. X4's scripts call it at two places, where `trade::sites` stands.
pub(super) const DROP: u32 = 0x3f_e8b0;
/// See `PocketsFn`. X4's scripts reach it from two places: for named wares, and for what a faction forbids.
pub(super) const POCKETS: u32 = 0x55_9ba0;
/// See `LetGoFn`.
const LET_GO: u32 = 0x9_6940;
/// See `FreeFn`.
const FREE: u32 = 0x9_6d30;
/// The last two with the SHA-256 of their first 16 bytes, the same on 9.00 and 634655.
const CALLED: [(u32, &CStr); 2] = [
    (LET_GO, c"f6fc8215ab6a2f2d78a085f01498c066ad88afdae548face34e48ef8c3243520"),
    (FREE, c"2f53e913819bc68a84154114dd4d0c7c85701a640128e48fa67483aa473c7b19"),
];

/// The bits of a ware's hidden address that also hide its amount.
const HIDES: u32 = 0x7fff_ffff;
/// As many wares lie in a list of X4's itself.
const INSIDE: usize = 2;
/// Bytes of a place in a list of objects.
const PLACE: usize = size_of::<usize>();
/// Above the amount in a number of the record: `DropFn`'s two answers.
const ANSWERS_AT: u32 = 32;
/// And above these: it comes out of a person's pockets, and the key is that person's.
const FROM_POCKETS: u64 = 1 << 2;
/// Or X4 presses it into a cube (`pressed`).
const PRESSED: u64 = 1 << 3;

/// What scripts ask for.
static ASKS: Asks = Asks::new();
/// Told by this PC: out of pockets.
static POCKETS_TOLD: AtomicU64 = AtomicU64::new(0);
/// Crates that came out in a record's step: the same on every PC.
static CRATES: AtomicU64 = AtomicU64::new(0);
/// Those of them that came out of pockets.
static POCKETS_CRATES: AtomicU64 = AtomicU64::new(0);
/// Those crates and out of which ship: the same on every PC.
static SUM: AtomicU64 = AtomicU64::new(0);
/// Ships and things that were in another zone or dock here than at their owner when they died or threw something out,
static MOVED: AtomicU64 = AtomicU64::new(0);
/// and those that could not go there: what comes out of them has another key here.
static NOWHERE: AtomicU64 = AtomicU64::new(0);
/// They hung on a ship when that was told, a drone or a pod, and had left it here by the record's step: each PC's own
/// number, and no fault. They can not hang there again.
static LEFT: AtomicU64 = AtomicU64::new(0);
/// Ships and things of this PC that died or threw something out in a zone made under its owner: the others know it by then.
static IN_ZONES: AtomicU64 = AtomicU64::new(0);
/// The same in a zone they will not know.
static NAMELESS: AtomicU64 = AtomicU64::new(0);
/// They went into another sector between their owner's word and the record's step. What comes out of them does so where they are
/// now, on every PC: the same number everywhere, or one PC has them elsewhere.
static CROSSED: AtomicU64 = AtomicU64::new(0);
/// The last of `NOWHERE`, for the log: the object, the place it was told in, and why (`why_not`).
static NOWHERE_LAST: [AtomicU64; 3] = [const { AtomicU64::new(0) }; 3];

/// See `leave::lost`.
pub(super) fn lost() -> u64 {
    ASKS.apart.load(Relaxed)
}

/// Another session begins.
pub(super) fn forget() {
    ASKS.forget();
    SUM.store(0, Relaxed);
}

/// X4's functions are the known ones.
pub(super) fn prepared() -> bool {
    CALLED.iter().all(|&(rva, digest)| {
        image::mapped(rva) && mem::hash_ok_at(image::address(rva).as_c().cast_const(), 16, digest)
    })
}

/// The wares and amounts in X4's list at `list`.
pub(super) fn amounts(list: Address) -> impl Iterator<Item = (Address, u32)> {
    let [room, count] = [ROOM, COUNT].map(|at| list.offset(at).load_plain::<usize>());
    let first = if room == INSIDE { list } else { list.load_plain::<Address>() };
    (0..count).map(move |i| {
        let at = first.offset(i * ENTRY_SIZE as usize);
        let [hidden, amount] = at.load_plain::<[u64; 2]>();
        (Address::new(hidden as usize ^ at.value()), hidden as u32 & HIDES ^ amount as u32)
    })
}

/// X4's list of one ware.
#[repr(C, align(16))]
pub(super) struct One([u64; SIZE as usize / 8]);

impl One {
    /// None in it yet.
    pub(super) const fn new() -> Self {
        Self([0; SIZE as usize / 8])
    }

    /// Where it is, for X4 to write into.
    pub(super) fn at(&mut self) -> Address {
        Address::new(self.0.as_mut_ptr().expose_provenance())
    }

    /// Nothing is in it, and X4 may write into it: where it is, which stays so from now on.
    pub(super) fn empty(&mut self) -> Address {
        let at = self.at();
        at.offset(ROOM).store_plain::<[usize; 2]>([INSIDE, 0]);
        at
    }

    /// `amount` of the ware at `ware` is in it, which stays where it is from now on: X4 hides both by their place.
    pub(super) fn fill(&mut self, ware: Address, amount: u32) -> Address {
        let at = self.at();
        let hidden = (ware.value() ^ at.value()) as u64;
        at.store_plain::<[u64; 2]>([hidden, u64::from(hidden as u32 & HIDES ^ amount)]);
        at.offset(ROOM).store_plain::<usize>(INSIDE);
        at.offset(COUNT).store_plain::<usize>(1);
        at
    }
}

/// A script has `ship` throw `wares` out.
pub(super) extern "C" fn on_drop(
    ship: Address,
    crates: Address,
    wares: Address,
    bundle: u8,
    apart: u8,
) -> u64 {
    exchange::begin();
    match (who(), key_at(ship)) {
        (Runs::Elsewhere, _) => return 0,
        (Runs::Here, Some(key)) => {
            let how = u64::from(bundle != 0) | u64::from(apart != 0) << 1;
            tell((key, hands::whose(ship)), wares, how, told_place(ship, true));
            return 0;
        }
        (Runs::Here, None) => ASKS.ask(records::DROPPED, None), // only this PC has the ship
        (Runs::Everyone, _) => {}
    }
    x4s::<DropFn>(DROP)(ship, crates, wares, bundle, apart, 0, 0)
}

/// A script has a person throw `wares` out of the pockets.
pub(super) extern "C" fn on_pockets(person: Address, crates: Address, wares: Address, kind: Address) -> u64 {
    exchange::begin();
    match (who(), key_at(person)) {
        (Runs::Elsewhere, _) => return 0,
        (Runs::Here, Some(key)) if kind.is_null() => {
            count(&POCKETS_TOLD);
            let place = built::ship_around(person).map_or(0, |ship| told_place(ship, true));
            tell((key, 0), wares, FROM_POCKETS, place); // theirs, whoever has the ship
            return 0;
        }
        // Only this PC has the person, or it is to be one crate of a kind: no script of a ship asks for that.
        (Runs::Here, _) => ASKS.ask(records::DROPPED, None),
        (Runs::Everyone, _) => {}
    }
    x4s::<PocketsFn>(POCKETS)(person, crates, wares, kind)
}

/// Everybody has the live `ship`.
pub(super) fn is_common(ship: Address) -> bool {
    key_at(ship).is_some()
}

/// Tell every PC that a cube is pressed out of `amount` of the `ware` in the live `ship`. False: one of this ship is on its way,
/// or it can not be told now.
pub(super) fn presses(ship: Address, ware: Address, amount: u32) -> bool {
    let told = || ASKS.told.load(Relaxed);
    let before = told();
    let what = key_at(ship).zip(values::name_hash(ware));
    let what = what.map(|(key, name)| [key, name, packed(PRESSED, amount), told_place(ship, true)]);
    ASKS.ask_from(records::DROPPED, what, hands::whose(ship));
    told() > before
}

/// Tell every PC that `wares` come out of the one with this `key`, who is of `whose` (`hands`), a record for each; `how`:
/// see `ANSWERS_AT`, `place`: see `told_place`.
fn tell((key, whose): (u64, u64), wares: Address, how: u64, place: u64) {
    let told = || ASKS.told.load(Relaxed);
    let before = told();
    for (ware, amount) in amounts(wares) {
        let (last, name) = (told(), values::name_hash(ware));
        ASKS.ask_from(records::DROPPED, name.map(|name| [key, name, packed(how, amount), place]), whose);
        if told() > last {
            exchange::told(ware, amount);
        }
    }
    exchange::asked(before, told());
}

/// This PC's runtime ID of what `object` hangs on, its zone or its dock; None: on nothing.
fn hangs_on(object: Address) -> Option<u64> {
    let parent = object.offset(component::PARENT.offset).load_plain::<Address>();
    (!parent.is_null()).then(|| runtime_of(parent))
}

/// The key of what `object` hangs on: its zone or its dock. 0: it has none.
pub(super) fn place_of(object: Address) -> u64 {
    hangs_on(object).and_then(leave::key_by_all).unwrap_or(0)
}

/// The same for what this PC tells now: the others have it when they hear that. `tells`: something may fall out of `object`, so
/// a zone they do not know yet is told in front. 0: it hangs on nothing, or in a zone they will not have.
pub(super) fn told_place(object: Address, tells: bool) -> u64 {
    let Some(runtime) = hangs_on(object) else { return 0 };
    if let Some(place) = leave::key_of(runtime) {
        return place;
    }
    let is_known = || leave::key_told(runtime).is_some() || tells && open_zones::wants(runtime);
    let place = leave::key_by_all(runtime).filter(|_| is_known());
    if tells {
        count(if place.is_some() { &IN_ZONES } else { &NAMELESS });
    }
    place.unwrap_or(0)
}

/// Every PC, in a record's step, before something comes out of the object with the key `key`: it goes to where its owner had
/// it when it told that, the zone or dock with the key `place` (0: nobody knows).
pub(super) fn into_place(key: u64, place: u64) {
    match Some(place).filter(|&place| place != 0).and_then(|place| pieces::into_place(key, place)) {
        None | Some(0) => {}
        Some(1..) => count(&MOVED),
        Some(_) if leave::here(key).is_some() && leave::here(place).is_some_and(pilot::is_ship) => {
            count(&LEFT)
        }
        Some(_) => match why_not(key, place) {
            OTHER_SECTOR => count(&CROSSED),
            why => {
                count(&NOWHERE);
                for (to, own) in NOWHERE_LAST.iter().zip([key, place, why]) {
                    to.store(own, Relaxed);
                }
            }
        },
    }
}

/// See `why_not`.
const OTHER_SECTOR: u64 = 3;

/// Why the object with the key `key` is not in the zone or dock with the key `place` here. 1: this PC has not the object,
/// 2: not the place, `OTHER_SECTOR`: they are in two sectors, 4: the object hangs in no zone, 5: another reason.
fn why_not(key: u64, place: u64) -> u64 {
    let Some(object) = leave::here(key) else { return 1 };
    let Some(place) = leave::here(place) else { return 2 };
    let parent = object.offset(component::PARENT.offset).load_plain::<Address>();
    let is_in_zone = parent.component().and_then(|own| own.is_class(zone::CLASS_ID)) == Some(true);
    match [object, place].map(|own| local::sector_key(own.value())) {
        [own, other] if own != other => OTHER_SECTOR,
        _ if !is_in_zone => 4,
        _ => 5,
    }
}

/// `how` and the amount as one number of the record.
pub(super) const fn packed(how: u64, amount: u32) -> u64 {
    how << ANSWERS_AT | amount as u64
}

/// See `packed`: the amount, `DropFn`'s two answers, and whether it comes out of pockets.
pub(super) const fn unpacked(number: u64) -> (u32, [u8; 2], bool) {
    let how = number >> ANSWERS_AT;
    (number as u32, [how as u8 & 1, (how >> 1) as u8 & 1], how & FROM_POCKETS != 0)
}

/// See `packed`: X4 presses a cube of it.
pub(super) const fn is_pressed(number: u64) -> bool {
    number >> ANSWERS_AT & PRESSED != 0
}

/// Every PC, in the record's step: the ware falls out of the ship.
pub(super) fn go(slot: u32, kind: u8, numbers: &Numbers) {
    // The PC whose script asked has a group for the crates.
    let own = Some(numbers[SERIAL])
        .filter(|_| slot == view_points::local_slot_now() && !lacks::is_lacking(numbers));
    ASKS.go(slot, kind, numbers, |&[key, ware, how, place, was_of, ..]| {
        let ware = doings::here(Told { kind: value::SCRIPT_VALUE_TYPE_WARE, held: ware });
        let Some((whose, ware)) = leave::here(key).zip(ware) else {
            return false;
        };
        if hands::has_changed(hands::Takes::Wares, key, whose, was_of) {
            return false; // it keeps them, on every PC
        }
        let (amount, [bundle, apart], is_pockets) = unpacked(how);
        // What falls out of pockets floats where the ship is that they are in.
        let ship = || built::ship_around(whose).and_then(|ship| leave::key_by_all(runtime_of(ship)));
        let from = if is_pockets { ship() } else { Some(key) };
        from.into_iter().for_each(|from| into_place(from, place));
        let ware = Address::new(ware as usize);
        if is_pressed(how) {
            return pressed::out(whose, key, (ware, amount));
        }
        let mut list = One::new();
        let wares = list.fill(ware, amount);
        let mut crates = [0usize; 3];
        let crates = Address::new(crates.as_mut_ptr().expose_provenance());
        let falls = || {
            _ = if is_pockets {
                x4s::<PocketsFn>(POCKETS)(whose, crates, wares, Address::NULL)
            } else {
                x4s::<DropFn>(DROP)(whose, crates, wares, bundle, apart, 0, 0)
            };
        };
        trade::holds::through([key, 0, 0, 0], || as_its(whose, falls));
        let came = note(key, crates, own);
        if is_pockets {
            POCKETS_CRATES.fetch_add(came, Relaxed);
        }
        true
    });
    own.into_iter().for_each(exchange::done);
}

/// `crates`, X4's list, came out of the ship or person with the key `whose`, for this PC's ask `own` or another's: note
/// them and give the list back. How many.
fn note(whose: u64, crates: Address, own: Option<u64>) -> u64 {
    let [first, end, room] = crates.load_plain::<[usize; 3]>();
    let mut sum = built::more(SUM.load(Relaxed), whose, 0, 0);
    for at in (first..end).step_by(PLACE).map(Address::new) {
        count(&CRATES);
        let thing = at.load_plain::<Address>();
        sum = built::more(sum, key_at(thing).unwrap_or(0), 0, 0);
        own.into_iter().for_each(|serial| exchange::came(serial, thing));
        x4s::<LetGoFn>(LET_GO)(at);
    }
    SUM.store(sum, Relaxed);
    if first != 0 {
        x4s::<FreeFn>(FREE)(0, first, (room - first) / PLACE);
    }
    ((end - first) / PLACE) as u64
}

/// The part of the `PERF_MORE` row.
pub(super) fn fields(row: &mut Row<'_>) {
    for (name, value) in [
        ("sown_dr_told", &ASKS.told),
        ("sown_dr_late", &ASKS.late),
        ("sown_dr_strangers", &ASKS.strangers),
        ("sown_dr_unsent", &ASKS.unsent),
        ("sown_dr_done", &ASKS.done),
        ("sown_dr_void", &ASKS.void),
        ("sown_dr_crates", &CRATES),
        ("sown_dr_pockets", &POCKETS_TOLD),
        ("sown_dr_pcrates", &POCKETS_CRATES),
        ("sown_dr_apart", &ASKS.apart),
        ("sown_dr_moved", &MOVED),
        ("sown_dr_nowhere", &NOWHERE),
    ] {
        row.u64(name, value.load(Relaxed));
    }
    row.hex_u64("sown_dr_sum", SUM.load(Relaxed));
}

/// The part of the `PERF_NEWER` row: the same on every PC.
pub(super) fn newer_fields(row: &mut Row<'_>) {
    row.u64("sown_dr_crossed", CROSSED.load(Relaxed));
}

/// The part of the `PERF_HANDS` row: this PC's own numbers.
pub(super) fn hands_fields(row: &mut Row<'_>) {
    row.u64("sown_dr_zones", IN_ZONES.load(Relaxed));
    row.u64("sown_dr_nameless", NAMELESS.load(Relaxed));
}

/// The part of the `PERF_UNLIKE` row: this PC's own number.
pub(super) fn unlike_fields(row: &mut Row<'_>) {
    row.u64("sown_dr_left", LEFT.load(Relaxed));
}

/// The part of the `PERF_LAST` row: the last object that did not go where it was told to be, on this PC.
pub(super) fn last_fields(row: &mut Row<'_>) {
    let [key, place, why] = [0, 1, 2].map(|at: usize| NOWHERE_LAST[at].load(Relaxed));
    row.hex_u64("sown_dr_nowhere_key", key);
    row.hex_u64("sown_dr_nowhere_place", place);
    row.u64("sown_dr_nowhere_why", why);
}
