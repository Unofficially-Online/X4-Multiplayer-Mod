//! Ships that wait in a yard with an owner. Every PC has them, each with a build task in the yard's list, until a slot takes
//! the task (`built`). The yard's own script, which runs on the owner alone, does two things with a ship that waits long:
//! after 20 minutes it is to have less equipment, so that fewer wares are enough to begin, and after 40 or 60 its task is
//! taken back, at once when its faction is no longer welcome there. Done on one PC only, the ship had other parts than on
//! the others, or was gone there when a mission's script looked for it.
//! So the owner tells both (`records`), and every PC does them in the step of that record. A task is taken back by one call
//! of X4's. The other takes three actions of the script: a loadout is made, the ship is given it, and its level is noted. The
//! owner keeps what the first was asked for, leaves the second out and tells at the third; then every PC lets X4 make that
//! loadout, with one random word for all, and gives it to the ship.
//! A yard that every PC works out has tasks for ships of owned sectors, too: such a ship has asked to be repaired, armed or
//! loaded there and is on its way. What that takes X4 reads off the ship, which only its owner knows, and it decides what
//! the yard buys and which task its script takes next. The same goes for a yard with an owner. So as long as the ship or
//! the yard is in an owned sector, such a task needs nothing on any PC. Its slot begins with it all the same when the ship
//! has docked: by then every PC has been told what the ship has (`stores`), and the slot itself asks for the wares.
//! What only this PC has, X4 does as it always did. Not covered: a script that ends the build of the slot its ship stands in.
use core::ffi::CStr;
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use x4::c::Opaque;
use x4::data::{component, faction_table, faction_tree_node};
use x4::{Address, Cell, Row, gate, guard, image, mem, registry};

use super::events::count;
use super::records::{self, Numbers};
use super::trade::sites::{self, Site};
use super::{Decides, built, decides, lacks, leave, local, missing, trade, values};
use crate::players::factions::faction_present;

/// A build task is taken back: the station, the task.
pub(super) type BackFn = extern "C" fn(Address, u64) -> u64;
/// A loadout is made: where to, the ship's macro, the macro of a thing instead, whose wares, whose besides, its level and
/// how far from it chance may go, the same for the other half of the equipment, for what kind of work, exactly, one that is
/// not looked at, and marks.
pub(super) type MakeFn = extern "C" fn(
    Address,
    Address,
    Address,
    Address,
    Address,
    Address,
    Address,
    Address,
    usize,
    usize,
    Address,
) -> usize;
/// A ship is given a loadout: the ship, the same if somebody steers it, the loadout, three of X4's own, and marks.
pub(super) type FitFn = extern "C" fn(Address, Address, Address, u32, usize, u8, Address);
/// The level of a ship's loadout is noted: the ship, the level, 0 to 1.
pub(super) type LevelFn = extern "C" fn(Address, f32);
/// A loadout begins to be one, or is given up.
type LoadoutFn = extern "C" fn(Address) -> Address;

/// The wares a task needs: the station, where they are added, the task, whether to look at them all.
pub(super) type NeedsFn = extern "C" fn(Address, Address, u64, u8);

/// See `BackFn`: a task that may have begun, with all that hangs on it,
pub(super) const ABORT: u32 = 0x43_a080;
/// and one that waits. X4's scripts call each at one place, where `trade::sites` stands.
pub(super) const REMOVE: u32 = 0x43_9ca0;
/// See `MakeFn`.
pub(super) const MAKE: u32 = 0x50_abb0;
/// See `FitFn`.
pub(super) const FIT: u32 = 0x4b_d3d0;
/// See `LevelFn`.
pub(super) const LEVEL: u32 = 0x50_bae0;
/// See `LoadoutFn`: it begins,
const FRESH: u32 = 0xf_16d0;
/// it is given up.
const GONE: u32 = 0xf_03c0;
/// They with the SHA-256 of their first 16 bytes, the same on 9.00 and 634655.
const CALLED: [(u32, &CStr); 7] = [
    (ABORT, c"e60bc0f195cdfb5bdceee7a57cba744caf60efcdbff835911fb66eb15946246c"),
    (REMOVE, c"9da14ae61e256488bd5332f13d3acc5bbcf1ec8314a39f591a6a932f18384eef"),
    (MAKE, c"442a19659fe9096de3a84e01a789d0005ab6710232eaa0a6a807ab732a813780"),
    (FIT, c"689cf0a28e6f524eba4eaa8687b774d831443d26317a6a14e4aa74254bc26a00"),
    (LEVEL, c"8d300a362f70fd8c083bc7e9223d1f983a234468cccbca06f3612cad9017fda1"),
    (FRESH, c"c59be3030d85f67485e961bf9ef8f525e86980dfaf98f8f0491cb427e50c67ef"),
    (GONE, c"d08684fbc68b74db35e6a110fc9088cc36ad0bbc2a8c984f1e0c5de66754a84c"),
];

/// A task: what it does to its ship.
const WORK: usize = 0x10;
/// `WORK`: the ship gets equipment, wares or repairs, by what it has now.
const ON_A_SHIP: [u32; 3] = [3, 5, 6];
/// This stands beside a number in a record that is no object's key.
pub(super) const NO_KEY: u64 = 1 << 63;
/// In a record beside the level: the ship is given a loadout, too,
pub(super) const WITH_PARTS: u64 = 1 << 32;
/// and it is a ship that somebody can steer, as X4's action asks.
pub(super) const STEERED: u64 = 1 << 33;

/// A loadout of X4's, empty.
#[repr(C, align(16))]
struct Loadout([u64; 0x1a0 / 8]);

/// What a script asked for when it had a loadout made.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) struct Asked {
    /// For a ship of this macro.
    pub(super) macro_: usize,
    /// The hash of the name of whose wares, 0: anybody's.
    pub(super) whose: u64,
    /// Its level and how far from it chance may go: two numbers as they lie there.
    pub(super) level: u64,
    /// The same for the other half of the equipment.
    pub(super) other: u64,
    /// The marks.
    pub(super) marks: u32,
}

/// What a script gives a ship.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) struct Fitted {
    /// The ship's key.
    pub(super) key: u64,
    /// The loadout.
    pub(super) asked: Asked,
    /// `STEERED` or 0.
    pub(super) steered: u64,
    /// The marks.
    pub(super) marks: u32,
}

/// What the script asked for last, None: something only it can make.
static ASKED: Cell<Option<Asked>> = Cell::new(None);
/// The ship it wanted to give that: it notes the ship's level next.
static FITTED: Cell<Option<Fitted>> = Cell::new(None);

/// Tasks the owner told to take back,
static TOLD_BACK: AtomicU64 = AtomicU64::new(0);
/// and ships to have a loadout of another level.
static TOLD_LEVEL: AtomicU64 = AtomicU64::new(0);
/// Tasks taken back, on every PC the same;
static BACK: AtomicU64 = AtomicU64::new(0);
/// ships given a loadout, on every PC the same.
static FITS: AtomicU64 = AtomicU64::new(0);
/// Tasks somebody else took back before that step, on every PC the same.
static VOID: AtomicU64 = AtomicU64::new(0);
/// What was done and what came of it, on every PC the same.
static SUM: AtomicU64 = AtomicU64::new(0);
/// The same with what only this PC has.
static STRANGERS: AtomicU64 = AtomicU64::new(0);
/// Loadouts for a ship every PC has that only this PC could make: the ship keeps its own.
static LEFT: AtomicU64 = AtomicU64::new(0);
/// Times a task needed nothing yet because its ship was not there.
static AWAY: AtomicU64 = AtomicU64::new(0);
/// Yards and ships that were gone by that step, on every PC the same.
static GONE_NOW: AtomicU64 = AtomicU64::new(0);
/// The records this PC has done last.
static DID: lacks::Did<{ lacks::CHANGES }> = lacks::Did::new();
/// A yard or a ship only this PC has, or another one alone lacks, a faction this PC does not have, or a task that is about another ship here. More than 0 stops the
/// session.
static MISSING: AtomicU64 = AtomicU64::new(0);

/// See `leave::lost`.
pub(super) fn lost() -> u64 {
    MISSING.load(Relaxed)
}

/// Another session begins: nothing is under way.
pub(super) fn forget() {
    ASKED.set(None);
    FITTED.set(None);
    DID.clear();
    MISSING.store(0, Relaxed);
}

/// X4's functions are those we know.
pub(super) fn prepared() -> bool {
    CALLED.iter().all(|&(rva, digest)| {
        image::mapped(rva) && mem::hash_ok_at(image::address(rva).as_c().cast_const(), 16, digest)
    })
}

/// X4's function at `rva`.
fn function<F: x4::facts::CFn>(rva: u32) -> F {
    image::address(rva).as_c_fn::<F>().expect("yards: X4's own function")
}

/// The portable key of the live object `object`; None: it has none, or only this PC has it.
fn key_of(object: Address) -> Option<u64> {
    object.offset(component::RUNTIME_ID.offset).read::<u64>().and_then(leave::key_of)
}

/// What `cell` held, once.
fn taken<T: Copy>(cell: &Cell<Option<T>>) -> Option<T> {
    let held = cell.get();
    cell.set(None);
    held
}

/// A script takes back a task that may have begun.
pub(super) extern "C" fn on_abort(station: Address, task: u64) -> u64 {
    back(station, task, ABORT)
}

/// A script takes back a task that waits.
pub(super) extern "C" fn on_remove(station: Address, task: u64) -> u64 {
    back(station, task, REMOVE)
}

/// Both.
fn back(station: Address, task: u64, how: u32) -> u64 {
    if trade::muted() {
        return 0;
    }
    if trade::script().is_none() {
        return function::<BackFn>(how)(station, task);
    }
    let Some((key, about)) = key_of(station).zip(built::about(task)) else {
        count(&STRANGERS);
        return function::<BackFn>(how)(station, task);
    };
    if records::are_about(task | NO_KEY) {
        return 0; // on its way
    }
    if records::tell(
        records::BACK_FROM_YARD,
        &[key, task | NO_KEY, about, u64::from(how), 0, 0, 0, gate::tick()],
    ) {
        count(&TOLD_BACK);
    }
    0
}

/// Every PC, in the record's step: the task is taken back.
pub(super) fn takes_back(slot: u32, kind: u8, numbers: &Numbers) {
    let [key, task, what, how, ..] = *numbers;
    let task = task & !NO_KEY;
    let Some(station) = lacks::object(&DID, (slot, kind, numbers), [&GONE_NOW, &MISSING]) else {
        return;
    };
    match built::about(task) {
        None => return count(&VOID),
        Some(about) if about != what => return count(&MISSING),
        Some(_) => {}
    }
    let how = if how == u64::from(ABORT) { ABORT } else { REMOVE };
    if let Some(now) = built::now().filter(|_| how == ABORT) {
        // It takes what the station lacks from its slots, as when X4 brings its wares up to date, but does not say so first.
        missing::slots(station, now, true);
    }
    // What stands in a player's own company is done as that player's, as its script does it.
    let is_players = faction_present::sim_enter(Opaque::of_value(station.value()));
    let was = guard::finally(
        || built::with_word(key, task, || function::<BackFn>(how)(station, task)),
        || {
            if is_players {
                faction_present::sim_leave();
            }
        },
    );
    count(&BACK);
    SUM.store(built::more(SUM.load(Relaxed), key, task, u64::from(was as u8 != 0)), Relaxed);
}

/// X4 asks what a task of `station` needs.
pub(super) extern "C" fn on_needs(station: Address, to: Address, task: u64, all: u8) {
    if is_away(station, task) {
        return count(&AWAY);
    }
    sites::original::<NeedsFn>(Site::Needs)(station, to, task, all);
}

/// The task `task` is about a ship in an owned sector, or its yard is.
fn is_away(station: Address, task: u64) -> bool {
    let has_owner = |object: Address| decides(local::sector_key(object.value())) != Decides::Everyone;
    ship_of(task).is_some_and(|ship| has_owner(ship) || has_owner(station))
}

/// The live ship the task `task` fits out, by what it has now; None: it does something else.
pub(super) fn ship_of(task: u64) -> Option<Address> {
    let task =
        built::task_of(task).filter(|task| ON_A_SHIP.contains(&task.offset(WORK).load_plain::<u32>()))?;
    registry::find(task.offset(built::ABOUT).load_plain::<u64>()).map(Address::of)
}

/// A script has a loadout made.
pub(super) extern "C" fn on_make(
    to: Address,
    macro_: Address,
    thing: Address,
    whose: Address,
    besides: Address,
    level: Address,
    other: Address,
    work: Address,
    exactly: usize,
    unread: usize,
    marks: Address,
) -> usize {
    if trade::script().is_some() {
        let is_plain = [thing, besides, work].iter().all(|given| given.is_null()) && exactly & 0xff == 0;
        let name = if whose.is_null() { Some(0) } else { values::name_hash(whose) };
        ASKED.set(name.filter(|_| is_plain && !macro_.is_null()).map(|whose| Asked {
            macro_: macro_.value(),
            whose,
            level: level.load_plain::<u64>(),
            other: other.load_plain::<u64>(),
            marks: marks.load_plain::<u32>(),
        }));
    }
    let make = function::<MakeFn>(MAKE);
    make(to, macro_, thing, whose, besides, level, other, work, exactly, unread, marks)
}

/// A script gives `ship` a loadout.
pub(super) extern "C" fn on_fit(
    ship: Address,
    steered: Address,
    loadout: Address,
    a: u32,
    b: usize,
    c: u8,
    marks: Address,
) {
    if trade::muted() {
        return;
    }
    let key = trade::script().and_then(|_| key_of(ship));
    let Some(key) = key else {
        if trade::script().is_some() {
            count(&STRANGERS);
        }
        return function::<FitFn>(FIT)(ship, steered, loadout, a, b, c, marks);
    };
    let of_ship = ship.offset(component::MACRO).load_plain::<usize>();
    let asked = taken(&ASKED).filter(|asked| asked.macro_ == of_ship);
    if asked.is_none() {
        count(&LEFT);
    }
    let steered = if steered.is_null() { 0 } else { STEERED };
    FITTED.set(asked.map(|asked| Fitted { key, asked, steered, marks: marks.load_plain::<u32>() }));
}

/// A script notes the level of `ship`'s loadout.
pub(super) extern "C" fn on_level(ship: Address, level: f32) {
    if trade::muted() {
        return;
    }
    let Some(key) = trade::script().and_then(|_| key_of(ship)) else {
        return function::<LevelFn>(LEVEL)(ship, level);
    };
    let fitted = taken(&FITTED).filter(|fitted| fitted.key == key);
    if records::are_about(key) {
        return; // the ship's last one is on its way
    }
    let mut numbers = told(key, fitted, level);
    numbers[lacks::STEP] = gate::tick();
    if records::tell(records::LEVEL, &numbers) {
        count(&TOLD_LEVEL);
    }
}

/// The record that the ship with the key `key` is to have a loadout of the level `level`.
pub(super) fn told(key: u64, fitted: Option<Fitted>, level: f32) -> Numbers {
    let level = u64::from(level.to_bits());
    fitted.map_or([key, level, 0, 0, 0, 0, 0, 0], |Fitted { asked, steered, marks, .. }| {
        let marks = u64::from(asked.marks) | u64::from(marks) << 32;
        [key, level | WITH_PARTS | steered, asked.whose, asked.level, asked.other, marks, 0, 0]
    })
}

/// Every PC, in the record's step: the ship has a loadout of that level.
pub(super) fn levels(slot: u32, kind: u8, numbers: &Numbers) {
    let [key, level, whose, ..] = *numbers;
    let Some(ship) = lacks::object(&DID, (slot, kind, numbers), [&GONE_NOW, &MISSING]) else {
        return;
    };
    let Some(whose) = (if whose == 0 { Some(Address::NULL) } else { faction_of(whose) }) else {
        return count(&MISSING);
    };
    built::with_word(key, level, || {
        if level & WITH_PARTS != 0 {
            fit(ship, whose, numbers);
        }
        function::<LevelFn>(LEVEL)(ship, f32::from_bits(level as u32));
        0
    });
    count(&FITS);
    let parts = built::children(ship).count() as u64;
    SUM.store(built::more(SUM.load(Relaxed), key, level, parts), Relaxed);
}

/// X4 makes the loadout `numbers` tell of from the wares of `whose` and gives it to `ship`.
fn fit(ship: Address, whose: Address, &[_, how, _, level, other, marks, ..]: &Numbers) {
    let mut room = Loadout([0; 0x1a0 / 8]);
    let loadout = Address::new(room.0.as_mut_ptr() as usize);
    let marks = [marks as u32, (marks >> 32) as u32];
    let [level, other] = [&level, &other].map(|pair| Address::new(core::ptr::from_ref(pair) as usize));
    let [makes, fits] = [&marks[0], &marks[1]].map(|mark| Address::new(core::ptr::from_ref(mark) as usize));
    let none = Address::NULL;
    let steered = if how & STEERED != 0 { ship } else { none };
    let macro_ = ship.offset(component::MACRO).load_plain::<Address>();
    function::<LoadoutFn>(FRESH)(loadout);
    guard::finally(
        || {
            function::<MakeFn>(MAKE)(loadout, macro_, none, whose, none, level, other, none, 0, 0, makes);
            function::<FitFn>(FIT)(ship, steered, loadout, 0, 0, 1, fits);
        },
        || {
            function::<LoadoutFn>(GONE)(loadout);
        },
    );
}

/// The faction whose name has the hash `name`.
fn faction_of(name: u64) -> Option<Address> {
    let all = image::load_global(&faction_table::global::INSTANCE);
    let anchor = Some(all).filter(|all| !all.is_null())?.offset(faction_table::proposed::TREE_ANCHOR);
    Some(values::entry(anchor, name)?.offset(faction_tree_node::proposed::FACTION))
}

/// The part of the BACKGROUND row.
pub(super) fn fields(row: &mut Row<'_>) {
    row.u64("sown_yd_told_back", TOLD_BACK.load(Relaxed));
    row.u64("sown_yd_told_level", TOLD_LEVEL.load(Relaxed));
    row.u64("sown_yd_back", BACK.load(Relaxed));
    row.u64("sown_yd_fits", FITS.load(Relaxed));
    row.u64("sown_yd_void", VOID.load(Relaxed));
    row.hex64("sown_yd_sum", SUM.load(Relaxed));
    row.u64("sown_yd_strangers", STRANGERS.load(Relaxed));
    row.u64("sown_yd_left", LEFT.load(Relaxed));
    row.u64("sown_yd_gone", GONE_NOW.load(Relaxed));
    row.u64("sown_yd_away", AWAY.load(Relaxed));
    row.u64("sown_yd_missing", MISSING.load(Relaxed));
}
