//! Where a ship lies in a yard with an owner: the dock a new one is made in, and its tie to the slot that works on it.
//!
//! X4 makes a new ship in the first free dock of the module it is built in. Ships come and go there by the owner's work
//! alone, so a dock that was free at the owner could be full elsewhere: X4 made the ship on one PC and not on the other, and
//! from then on the running numbers parted. So the owner looks for the dock, by X4's own question, before it tells the
//! build (`built`), and tells the dock with it. In the record's step every PC gives X4 that dock instead of a search. What
//! lies in it there, or was promised it, makes room first, by the two calls X4 itself uses for that: it is let go, not lost.
//!
//! A slot is tied to the ship it works on, and begins nothing for another one. The yard's script ties a ship that is to be
//! fitted out and cuts the tie when a build is over; a ship's order may end the build of the slot it is tied to. All three
//! run on the owner alone, so it tells them (`records`). A tie stands at the owner at once, for its script looks at it in the
//! next line, and elsewhere before the build begins; the other two every PC does in the record's step. X4 makes two things
//! for a tie. The owner's have numbers of its own list, for its script made them, so the others' do too: from the list all
//! PCs share, every tie put the running numbers apart (MEASURED, s59-long, step 1,317, the first tie of that game).
//! Not covered: the docks of ships that come to trade, to wait or to be fitted out: the others hear only that such a ship is
//! there. Who waits for one, and whom it was promised, every PC forgets when the sector is nobody's again (`books`). A dock
//! that holds many ships is only made room in for one.
use core::ffi::CStr;
use core::ptr;
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use x4::c::Opaque;
use x4::data::{component, thread_state};
use x4::{Address, Cell, Row, gate, guard, image, mem, registry, tls};

use super::events::count;
use super::records::{self, Numbers};
use super::travel::MET;
use super::yards::NO_KEY;
use super::{books, built, lacks, leave, local, pieces, trade};
use crate::players::factions::faction_present;

/// A slot is tied to a ship: the slot, the ship. Not 0: it is.
pub(super) type TieFn = extern "C" fn(Address, Address) -> u64;
/// The tie of a slot is cut.
pub(super) type CutFn = extern "C" fn(Address) -> u64;
/// A slot's build is ended: the slot, also when it is too late for that. Not 0: it was.
pub(super) type EndFn = extern "C" fn(Address, u8) -> u8;
/// The first dock of a module a filter lets through: the module, where it goes, the filter. That place.
pub(super) type LookFn = extern "C" fn(Address, Address, Address) -> Address;
/// Something of an object: the object, where it goes.
type OfFn = extern "C" fn(Address, Address) -> Address;
/// What X4 knows of all ships of a macro.
pub(super) type DefaultsFn = extern "C" fn(Address) -> Address;
/// The filter of the docks a ship can be made in: the module, the ship's size, whether it is a drone, whether they must be
/// free, one that is not looked at, and nine more marks.
type FilterFn =
    extern "C" fn(Address, Address, u8, u8, usize, u8, u8, u8, u8, u8, u8, u8, u8, u8, Address) -> Address;
/// The filter of the docks that fit a ship: its size, whether it is a drone, whether they must be free, whether they are
/// stores of many ships; whether they must let in, must let out, are open to the outside, and six more marks.
type FitsFn = extern "C" fn(u32, u8, u8, u8, u8, u8, u8, u8, u8, u8, u8, u8, u8, Address) -> Address;
/// A filter lets an object through.
type LetsFn = extern "C" fn(Address, Address) -> u8;
/// A dock is free.
pub(super) type FreeFn = extern "C" fn(Address) -> u8;
/// A ship is out of its dock: the dock, the ship, at once.
type OutFn = extern "C" fn(Address, Address, u8);
/// A dock is nobody's: the dock, nothing, for good.
type NobodysFn = extern "C" fn(Address, usize, u8);

/// See `TieFn`,
pub(super) const TIE: u32 = 0x38_bb30;
/// `CutFn`
pub(super) const CUT: u32 = 0x38_bc80;
/// and `EndFn`. X4's scripts call each at one place, where `trade::sites` stands.
pub(super) const END: u32 = 0x39_3c10;
/// See `LookFn`: `trade::sites` stands at the two places where a new ship is made.
pub(super) const LOOK: u32 = 0x6a_ef00;
/// The ship a slot is tied to,
const TIED: u32 = 0x38_b570;
/// the ship that lies in a dock,
pub(super) const LIES: u32 = 0x53_4cd0;
/// and the one a dock belongs to: it lies there, or was promised it (all three: `OfFn`).
pub(super) const BELONGS: u32 = 0x54_02d0;
/// The site a ship builds at (`OfFn`).
pub(super) const SITE: u32 = 0x7c_ee90;
/// See `DefaultsFn`,
pub(super) const DEFAULTS: u32 = 0x32_8f30;
/// `FilterFn`,
const FILTER: u32 = 0x6b_0410;
/// `FitsFn`,
const FITS: u32 = 0x53_35e0;
/// `FreeFn`,
pub(super) const FREE: u32 = 0x53_e4d0;
/// `OutFn`
const OUT: u32 = 0x54_23c0;
/// and `NobodysFn`.
const NOBODYS: u32 = 0x53_e000;
/// A slot has nothing left of the build before (`FreeFn`).
const CLEAR: u32 = 0x38_bfc0;
/// Small bays of one ship that are cleared, at most: X4 takes the first that is free.
const BAYS_MAX: usize = 32;
/// They with the SHA-256 of their first 16 bytes, the same on 9.00 and 634655.
const CALLED: [(u32, &CStr); 15] = [
    (TIE, c"39a157f6dfa4241916f000051c5b94b7d46ef1fe9fc99d5125a2928a1df05ff3"),
    (CUT, c"442a19659fe9096de3a84e01a789d0005ab6710232eaa0a6a807ab732a813780"),
    (END, c"1aaa71df4ae009bdbacafc63528477eed6f91d1b85696bdabe79eb5b14757ce7"),
    (LOOK, c"910387d611f5f9c79f433b80b3e779542995d6b5cc399da69b3b45f860bce871"),
    (TIED, c"0e2766cea121da3343097395b93ca39e0292a2f861ac8f621ed1554531e63a27"),
    (LIES, c"45e39264951c0fe19347e0490bbeed7584adf0f504c30fc012060de773c0d915"),
    (BELONGS, c"910387d611f5f9c79f433b80b3e779542995d6b5cc399da69b3b45f860bce871"),
    (SITE, c"0e2766cea121da3343097395b93ca39e0292a2f861ac8f621ed1554531e63a27"),
    (DEFAULTS, c"0d3b6ebcddbf4e7f253db52bef0537c042cc4bcc9183713a04e02b798b646730"),
    (FILTER, c"a05f11a61cc03bc66b730ecf0f7388ab709d3410f03f76f52afa1d0c7fbda60b"),
    (FITS, c"442a19659fe9096de3a84e01a789d0005ab6710232eaa0a6a807ab732a813780"),
    (FREE, c"7e30feb1d1e31de88e59f4e6db53e29e897c52358b68046cd6cd1c6ddc4bd4e1"),
    (OUT, c"05bbd1b387d84679a0a414ebc19f305f6e54ce187afa3d123859dcc35551c9c6"),
    (NOBODYS, c"0b1cee42771e553c5465d63c4374551c3a523b63c944d7eb33472d45cc5d9f8b"),
    (CLEAR, c"e8dc044d6ae50bd0dcd3a3112e906a7b22db70582f41697e89ac18706ca4218b"),
];

/// X4's class of a dock.
const DOCK: i32 = 0x28;
/// A filter's function for `LetsFn`.
const LETS: usize = 3 * 8;
/// A macro: its class.
const CLASS: usize = 0x44;
/// What X4 knows of a macro's ships: which docks they fit in,
pub(super) const SIZE: usize = 0x1380;
/// and whether they are drones.
const DRONE: usize = 0x8b0;
/// An object is in the world.
const IN_WORLD: usize = 0xd1;
/// `component::CREATION_MODE` of what is being built. 1 is a wreck.
const IN_WORK: u32 = 2;
/// A dock: it is shut,
const SHUT: usize = 0x2c5;
/// and until when it is kept for somebody.
const KEPT: usize = 0x370;
/// `KEPT`: for nobody.
const NOT_KEPT: f64 = -1.0;
/// A build task: the macro of the new ship.
const MACRO: usize = 0x30;
/// A build task: a new ship.
const NEW: u32 = 1;
/// The tasks whose ship is there already, and tied to the slot before they begin.
const ON_A_TIED_SHIP: core::ops::RangeInclusive<u32> = 2..=6;

/// The third number of a record: a tie,
const TIES: u64 = 1;
/// a cut
const CUTS: u64 = 2;
/// or an end.
const ENDS: u64 = 3;

/// The dock X4 is to find for the ship it makes now; null: it looks itself.
static NAMED: Cell<Address> = Cell::new(Address::NULL);

/// Ties, cuts and ends the owner told.
static TOLD: AtomicU64 = AtomicU64::new(0);
/// Ties made by a record, on every PC the same.
static TIES_DONE: AtomicU64 = AtomicU64::new(0);
/// Ties cut by a record, on every PC the same.
static CUTS_DONE: AtomicU64 = AtomicU64::new(0);
/// Builds ended by a record, on every PC the same.
static ENDS_DONE: AtomicU64 = AtomicU64::new(0);
/// Records whose ship or build was gone from the slot by then, on every PC the same.
static VOID: AtomicU64 = AtomicU64::new(0);
/// What the records did, as one number: the same on every PC.
static SUM: AtomicU64 = AtomicU64::new(0);
/// Slots whose tie was not the one the build needs, put right when it began.
static PUT_RIGHT: AtomicU64 = AtomicU64::new(0);
/// Ships X4 made in the dock the owner told; with `BUILT_IN` on every PC the same.
static MADE_IN: AtomicU64 = AtomicU64::new(0);
/// Docks that were not free on this PC: another ship made room,
static MADE_ROOM: AtomicU64 = AtomicU64::new(0);
/// the last of them,
static LAST_DOCK: AtomicU64 = AtomicU64::new(0);
/// and that ship, 0: only this PC has it.
static LAST_SHIP: AtomicU64 = AtomicU64::new(0);
/// Those that were not free then either.
static STILL_FULL: AtomicU64 = AtomicU64::new(0);
/// Small bays of ships that were not free on this PC when the next one was to come up through them.
static FULL_BAYS: AtomicU64 = AtomicU64::new(0);
/// Named docks in which another ship was being built on this PC: X4 looked for another one here.
static BUILT_IN: AtomicU64 = AtomicU64::new(0);
/// New ships whose macro is not known as one, so that no dock was told: X4 looked for it on every PC. None is expected.
static NO_SHIP: AtomicU64 = AtomicU64::new(0);
/// Tries of an owner's script to build a ship for which it has no free dock now.
static NO_DOCK: AtomicU64 = AtomicU64::new(0);
/// Tries to tie a ship to a slot that begins something else.
static WAITS: AtomicU64 = AtomicU64::new(0);
/// Ties of slots or ships only this PC has.
static STRANGERS: AtomicU64 = AtomicU64::new(0);
/// Slots that are gone, on every PC the same.
static GONE: AtomicU64 = AtomicU64::new(0);
/// Slots only one PC lacks. More than 0: out of step.
static MISSING: AtomicU64 = AtomicU64::new(0);
/// The records about a slot this PC has done last.
static DID: lacks::Did<{ lacks::CHANGES }> = lacks::Did::new();

/// See `leave::lost`.
pub(super) fn lost() -> u64 {
    MISSING.load(Relaxed)
}

/// Another session begins.
pub(super) fn forget() {
    NAMED.set(Address::NULL);
    MISSING.store(0, Relaxed);
    SUM.store(0, Relaxed);
    DID.clear();
}

/// X4's functions are the known ones. Nothing is written into X4.
pub(super) fn prepared() -> bool {
    CALLED.iter().all(|&(rva, digest)| {
        image::mapped(rva) && mem::hash_ok_at(image::address(rva).as_c().cast_const(), 16, digest)
    })
}

/// X4's function at the 9.00 address `rva`.
pub(super) fn function<F: x4::facts::CFn>(rva: u32) -> F {
    image::address(rva).as_c_fn::<F>().expect("berths: X4's own function")
}

/// What X4's `rva` finds for the live object `object`; null: nothing.
pub(super) fn of(rva: u32, object: Address) -> Address {
    let mut found = Address::NULL;
    function::<OfFn>(rva)(object, Address::new(ptr::from_mut(&mut found) as usize));
    found
}

/// The ship the live slot `slot` is tied to; null: none.
pub(super) fn tied_to(slot: Address) -> Address {
    of(TIED, slot)
}

/// The portable key of `object`; None: it has none, or only this PC has it.
fn key_of(object: Address) -> Option<u64> {
    if object.is_null() {
        return None;
    }
    object.offset(component::RUNTIME_ID.offset).read::<u64>().and_then(leave::key_of)
}

/// The key of `object` for a row; 0: there is none.
pub(super) fn named(object: Address) -> u64 {
    key_of(object).unwrap_or(0)
}

/// Run `run` with a random word made of `key` and the step, as the company `slot` stands in where a player has one: its
/// script does it so.
pub(super) fn as_its_script(slot: Address, key: u64, run: impl FnOnce() -> u64) -> u64 {
    let is_players = faction_present::sim_enter(Opaque::of_value(built::station_of(slot).value()));
    guard::finally(
        || built::with_word(key, NO_KEY, run),
        || {
            if is_players {
                faction_present::sim_leave();
            }
        },
    )
}

/// Tie `slot` to `ship` here, as its owner's script did before: with numbers of this PC's own.
fn tie_after(slot: Address, key: u64, ship: Address) {
    local::by_some(|| as_its_script(slot, key, || function::<TieFn>(TIE)(slot, ship)));
}

/// The owner tells what its script did or does with `slot`, an end also when it is too late for it (`by_force`).
fn tell(slot: u64, what: u64, how: u64, by_force: u8) {
    if records::tell(records::BERTH, &[slot, what, how, u64::from(by_force), 0, 0, 0, gate::tick()]) {
        count(&TOLD);
    }
}

/// A script ties `ship` to `slot`.
pub(super) extern "C" fn on_tie(slot: Address, ship: Address) -> u64 {
    if trade::muted() {
        return 0;
    }
    let tie = function::<TieFn>(TIE);
    if trade::script().is_none() {
        return tie(slot, ship);
    }
    let Some((key, other)) = key_of(slot).zip(key_of(ship)) else {
        count(&STRANGERS);
        return tie(slot, ship);
    };
    if records::are_about(key) {
        count(&WAITS); // it is about to begin something else
        return 0;
    }
    if tied_to(slot) == ship {
        return 1;
    }
    let tied = tie(slot, ship);
    if tied & 0xff != 0 {
        tell(key, other, TIES, 0);
    }
    tied
}

/// A script cuts the tie of `slot`.
pub(super) extern "C" fn on_cut(slot: Address) -> u64 {
    if trade::muted() {
        return 0;
    }
    if trade::script().is_none() {
        return function::<CutFn>(CUT)(slot);
    }
    let tied = tied_to(slot);
    let Some((key, ship)) = key_of(slot).zip(key_of(tied)) else {
        STRANGERS.fetch_add(u64::from(!tied.is_null()), Relaxed);
        return function::<CutFn>(CUT)(slot);
    };
    tell(key, ship, CUTS, 0);
    1
}

/// A script ends the build of `slot`.
pub(super) extern "C" fn on_end(slot: Address, by_force: u8) -> u8 {
    if trade::muted() {
        return 0;
    }
    let task = built::task_in(slot);
    let is_common = |&key: &u64| !built::is_own(key) && built::about(task).is_some();
    let Some(key) = trade::script().and_then(|_| key_of(slot)).filter(is_common) else {
        if trade::script().is_some() && task != 0 {
            count(&STRANGERS);
        }
        return function::<EndFn>(END)(slot, by_force);
    };
    tell(key, task | NO_KEY, ENDS, by_force);
    0
}

/// Every PC, in the record's step: the slot is tied to a ship, or no longer, or its build is ended.
pub(super) fn go(teller: u32, kind: u8, numbers: &Numbers) {
    let [key, what, how, by_force, ..] = *numbers;
    let Some(slot) = lacks::object(&DID, (teller, kind, numbers), [&GONE, &MISSING]) else {
        return;
    };
    let tied = tied_to(slot);
    let is_done = match how {
        TIES => match leave::here(what) {
            Some(ship) if tied.is_null() => {
                tie_after(slot, key, ship);
                tied_to(slot) == ship
            }
            Some(ship) => tied == ship, // the owner's own, since its script asked
            None => false,
        },
        CUTS if named(tied) == what => {
            as_its_script(slot, key, || function::<CutFn>(CUT)(slot));
            true
        }
        ENDS if built::task_in(slot) == what & !NO_KEY => {
            as_its_script(slot, key, || u64::from(function::<EndFn>(END)(slot, by_force as u8))) & 0xff != 0
        }
        _ => false,
    };
    count(match how {
        _ if !is_done => &VOID,
        TIES => &TIES_DONE,
        CUTS => &CUTS_DONE,
        _ => &ENDS_DONE,
    });
    SUM.store(built::more(SUM.load(Relaxed), key, what, how << 1 | u64::from(is_done)), Relaxed);
}

/// A task of the kind `work` makes a ship in a dock: a new one, or `waiting`, its state and whether it is in the world.
pub(super) fn needs_dock(work: u32, waiting: Option<(u32, bool)>) -> bool {
    work == NEW && waiting.is_none_or(|(state, is_there)| state != IN_WORK && !is_there)
}

/// `class` is a macro's of a ship: those that X4's table of classes derives from its class of ships, and that class.
pub(super) fn is_ship(class: u32) -> bool {
    matches!(class, 0x5a..=0x5e | 0x60 | 0x75)
}

/// What a build of an owner's script needs beside its slot.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Berth {
    /// No dock.
    None,
    /// The free dock with this key.
    Dock(u64),
    /// A dock, and none is free now.
    Wait,
}

/// The state of `ship` (`component::CREATION_MODE`), and whether it is in the world.
fn state_of(ship: Address) -> (u32, bool) {
    (ship.offset(component::CREATION_MODE).load_plain::<u32>(), ship.offset(IN_WORLD).load_plain::<u8>() != 0)
}

/// `state_of` the ship a build is about for a row: the state, 0x100 more when it is in the world; all bits: there is none.
pub(super) fn state_for_row(ship: Address) -> u64 {
    if ship.is_null() {
        return u64::MAX;
    }
    let (state, is_there) = state_of(ship);
    u64::from(is_there) << 8 | u64::from(state)
}

/// The owner: the dock for the ship the task `task` makes in `slot`. `ship`: the one it is about, null: a new one.
pub(super) fn dock_for(slot: Address, task: Address, ship: Address) -> Berth {
    let waiting = (!ship.is_null()).then(|| state_of(ship));
    if !needs_dock(built::work_of(task), waiting) {
        return Berth::None;
    }
    let macro_ = if ship.is_null() { task.offset(MACRO) } else { ship.offset(component::MACRO) };
    let macro_ = macro_.load_plain::<Address>();
    let module = built::module_of(slot);
    if module.is_null() || macro_.is_null() || !is_ship(macro_.offset(CLASS).load_plain::<u32>()) {
        count(&NO_SHIP);
        return Berth::None; // X4 says no by itself, on every PC
    }
    let defaults = function::<DefaultsFn>(DEFAULTS)(macro_);
    let drone = defaults.offset(DRONE).load_plain::<u8>();
    // The marks as X4 gives them where it makes a ship.
    let filter = function::<FilterFn>(FILTER)(
        module,
        defaults.offset(SIZE),
        drone,
        1,
        0,
        0,
        1,
        0,
        1,
        0,
        0,
        0,
        0,
        0,
        Address::NULL,
    );
    let lets = filter.load_plain::<Address>().offset(LETS).load_plain::<Address>().as_c_fn::<LetsFn>();
    let Some((lets, now)) = lets.zip(now()) else {
        return Berth::Wait;
    };
    let is_open = |dock: &Address| {
        dock.offset(SHUT).load_plain::<u8>() == 0 && dock.offset(KEPT).load_plain::<f64>() <= now
    };
    let dock = built::children(module)
        .filter(|&dock| is_dock(dock) && built::stands(dock) && lets(filter, dock) != 0)
        .filter(is_open)
        .find_map(|dock| key_of(dock).filter(|&key| !records::are_about(key)));
    dock.map_or_else(
        || {
            count(&NO_DOCK);
            Berth::Wait
        },
        Berth::Dock,
    )
}

/// `object` is a dock.
pub(super) fn is_dock(object: Address) -> bool {
    object.component().and_then(|own| own.is_class(DOCK)) == Some(true)
}

/// The time of the game.
fn now() -> Option<f64> {
    let block = tls::x4_block();
    (!block.is_null()).then(|| block.offset(thread_state::GAME_TIME).load_plain::<f64>())
}

/// Every PC, in the step of the record that gives `slot` a build of the kind `work` about `ship` (null: a new one), before
/// X4 does it: the slot is tied to that ship or to none, and the dock with the key `dock` (0: none is needed) is free. That
/// dock, null: X4 looks for one itself, for none is needed, or another ship is being built in this one here; None: it is
/// gone.
pub(super) fn make_ready(slot: Address, work: u32, ship: Address, dock: u64) -> Option<Address> {
    let key = named(slot);
    let tied = tied_to(slot);
    let needs_tie = ON_A_TIED_SHIP.contains(&work) && !ship.is_null();
    if !tied.is_null() && tied != ship {
        local::by_some(|| as_its_script(slot, key, || function::<CutFn>(CUT)(slot)));
        count(&PUT_RIGHT);
    }
    if needs_tie && tied != ship {
        tie_after(slot, key, ship);
        count(&PUT_RIGHT);
    }
    if dock == 0 {
        return Some(Address::NULL);
    }
    let found = leave::here(dock).filter(|&dock| is_dock(dock))?;
    if is_built_in(found) {
        // No reason to say no: this PC alone may have that ship there, and the dock a ship is made in takes no number.
        count(&BUILT_IN);
        return Some(Address::NULL);
    }
    as_its_script(slot, dock, || {
        make_room(found, dock);
        0
    });
    Some(found)
}

/// The ship that lies in `dock` is still being built, or a wreck: X4 has neither make room for another, so we do not.
pub(super) fn is_built_in(dock: Address) -> bool {
    let ship = of(LIES, dock);
    !ship.is_null() && !built::stands(ship)
}

/// `dock` is promised to nobody any longer.
pub(super) fn take_back(dock: Address) {
    function::<NobodysFn>(NOBODYS)(dock, 0, 1);
}

/// X4 has the live `dock` for free.
pub(super) fn is_free(dock: Address) -> bool {
    function::<FreeFn>(FREE)(dock) != 0
}

/// The live `dock` is kept for somebody now: X4 gives it to nobody.
pub(super) fn is_kept(dock: Address) -> bool {
    now().is_some_and(|now| dock.offset(KEPT).load_plain::<f64>() > now)
}

/// Whoever lies in `dock`, or was promised it, lets go of it, as where X4 has a ship make room for another. With numbers of
/// this PC's own: X4 gives a ship it lets out at once a new controller, and where the dock is free nobody is let out
/// (MEASURED, m79b-fly, step 1,562: one shared number more on the PC whose bay was full, and the PCs parted there).
fn make_room(dock: Address, key: u64) {
    let free = function::<FreeFn>(FREE);
    if free(dock) == 0 {
        let lies = of(LIES, dock);
        let who = if lies.is_null() { of(BELONGS, dock) } else { lies };
        LAST_DOCK.store(key, Relaxed);
        LAST_SHIP.store(named(who), Relaxed);
        local::by_some(|| {
            if !lies.is_null() {
                function::<OutFn>(OUT)(dock, lies, 1);
            }
            take_back(dock);
        });
        count(if free(dock) == 0 { &STILL_FULL } else { &MADE_ROOM });
    }
    let kept = dock.offset(KEPT);
    if now().is_some_and(|now| kept.load_plain::<f64>() > now) {
        kept.store_plain::<f64>(NOT_KEPT);
    }
}

/// Every PC, in the step in which X4 makes something of the macro `what` in the store of `ship`, before it does: every bay of
/// the ship that lets such a one out is free and at rest. X4 has the new one come up at once where a bay is free, else it
/// waits below, and what it hangs on is part of its name. What the one before it left at the bay goes on at the owner only.
pub(super) fn clear_bays(ship: Address, what: Address) {
    let Some(count) = pieces::under(ship, &MET) else {
        return;
    };
    let defaults = function::<DefaultsFn>(DEFAULTS)(what);
    let (size, drone) =
        (defaults.offset(SIZE).load_plain::<u32>(), defaults.offset(DRONE).load_plain::<u8>());
    let is_let_out = |dock: Address| {
        let kept = dock.offset(KEPT);
        let before = kept.load_plain::<f64>();
        kept.store_plain::<f64>(NOT_KEPT); // X4's filter asks for that, too
        // Whether a bay is open to the outside is no matter here: X4 takes one of the other sort when the ship has no such.
        let fits = [0, 1].into_iter().any(|open| {
            let marks = function::<FitsFn>(FITS);
            let filter = marks(size, drone, 0, 0, 0, 1, open, 0, 0, 1, 0, 0, 0, Address::NULL);
            let lets = filter.load_plain::<Address>().offset(LETS).load_plain::<Address>();
            lets.as_c_fn::<LetsFn>().is_some_and(|lets| lets(filter, dock) != 0)
        });
        kept.store_plain::<f64>(before);
        fits
    };
    // First all of them: what X4 does when somebody leaves may ask for all that is in a sector, too.
    let mut bays = [Address::NULL; BAYS_MAX];
    let all = MET[..count].iter().filter_map(|own| registry::find(own.get())).map(Address::of);
    // Not those of a ship that is docked at this one.
    let own = all.filter(|&dock| is_dock(dock) && built::station_of(dock) == ship);
    let all = own.filter(|&dock| !is_built_in(dock) && is_let_out(dock));
    bays.iter_mut().zip(all).for_each(|(bay, dock)| *bay = dock);
    built::with_word(named(ship), books::BAYS, || {
        for &dock in bays.iter().filter(|dock| !dock.is_null()) {
            FULL_BAYS.fetch_add(u64::from(function::<FreeFn>(FREE)(dock) == 0), Relaxed);
            make_room(dock, named(dock));
            books::rests(dock);
        }
        0
    });
}

/// Run `give`, in which X4 makes a ship: it finds the dock `dock` for it, null: whichever it finds itself.
pub(super) fn in_dock(dock: Address, give: impl FnOnce() -> u8) -> u8 {
    NAMED.set(dock);
    guard::finally(give, || NAMED.set(Address::NULL))
}

/// X4 looks for the dock of a ship it makes.
pub(super) extern "C" fn on_look(module: Address, to: Address, filter: Address) -> Address {
    let dock = if gate::on_frame_thread() { NAMED.get() } else { Address::NULL };
    if dock.is_null() {
        return function::<LookFn>(LOOK)(module, to, filter);
    }
    count(&MADE_IN);
    to.store_plain::<Address>(dock);
    to
}

/// `why`: what is wrong with the tie.
pub(super) const TIE_IS_WRONG: u64 = 1 | 2;

/// Why X4 may say no to a build of `slot` about `ship` in `dock`, one bit each: it is tied to another ship (1), or to none
/// where it must be (2); the dock is not here (4), or not free (8); something of the build before is left in the slot (16).
pub(super) fn why(slot: Address, work: u32, ship: Address, dock: u64) -> u64 {
    let tied = tied_to(slot);
    let found = if dock == 0 { None } else { leave::here(dock) };
    let bits = [
        !tied.is_null() && tied != ship,
        tied.is_null() && ON_A_TIED_SHIP.contains(&work),
        dock != 0 && found.is_none(),
        found.is_some_and(|dock| function::<FreeFn>(FREE)(dock) == 0),
        function::<FreeFn>(CLEAR)(slot) == 0,
    ];
    bits.iter().rev().fold(0, |all, &bit| all << 1 | u64::from(bit))
}

/// What a row says of a build X4 did not begin: the ship `slot` is tied to and the one in `dock` or promised it, by their
/// keys; 0: none, or only this PC has it.
pub(super) fn who_is_there(slot: Address, dock: u64) -> [u64; 2] {
    let in_dock = leave::here(dock).filter(|&dock| is_dock(dock)).map_or(0, |dock| {
        let lies = of(LIES, dock);
        named(if lies.is_null() { of(BELONGS, dock) } else { lies })
    });
    [named(tied_to(slot)), in_dock]
}

/// The part of the BACKGROUND row.
pub(super) fn fields(row: &mut Row<'_>) {
    row.u64("sown_be_told", TOLD.load(Relaxed));
    row.u64("sown_be_ties", TIES_DONE.load(Relaxed));
    row.u64("sown_be_cuts", CUTS_DONE.load(Relaxed));
    row.u64("sown_be_ends", ENDS_DONE.load(Relaxed));
    row.u64("sown_be_void", VOID.load(Relaxed));
    row.hex64("sown_be_sum", SUM.load(Relaxed));
    row.u64("sown_be_docked", MADE_IN.load(Relaxed));
    row.u64("sown_be_room", MADE_ROOM.load(Relaxed));
    row.hex64("sown_be_room_dock", LAST_DOCK.load(Relaxed));
    row.hex64("sown_be_room_ship", LAST_SHIP.load(Relaxed));
    row.u64("sown_be_full", STILL_FULL.load(Relaxed));
    row.u64("sown_be_built_in", BUILT_IN.load(Relaxed));
    row.u64("sown_be_bays", FULL_BAYS.load(Relaxed));
    row.u64("sown_be_put", PUT_RIGHT.load(Relaxed));
    row.u64("sown_be_no_ship", NO_SHIP.load(Relaxed));
    row.u64("sown_be_no_dock", NO_DOCK.load(Relaxed));
    row.u64("sown_be_waits", WAITS.load(Relaxed));
    row.u64("sown_be_strangers", STRANGERS.load(Relaxed));
    row.u64("sown_be_gone", GONE.load(Relaxed));
    row.u64("sown_be_missing", MISSING.load(Relaxed));
}
