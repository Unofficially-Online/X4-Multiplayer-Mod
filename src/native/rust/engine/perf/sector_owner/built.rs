//! What is built in a sector with an owner: ships in a yard, a station's modules stage by stage. X4 does it by an event of
//! the station, which every PC delivers, and each slot of the station goes on when its stage is due. A mission's script
//! finds a ship as soon as it is finished, on every PC in the same step, so the slots must go on together. The owner looks
//! which are due and tells it (`records`); in the record's step every PC, the owner too, lets X4 do that stage, with the
//! numbers all PCs share.
//! A build is begun by a script, all by one of its actions, which gives a slot the number of a build task. A mission's runs
//! on every PC, so all begin it at once. A pilot's or a manager's runs on the owner alone, which tells the slot and the task:
//! every PC begins it in the step of that record, and until then the script hears yes when it asks again. One the others
//! can not begin yet is told as soon as they can (`too_early`). When only this PC has the task or its ship (its scripts made
//! them), nobody else can: the owner builds it by itself. What every PC has made in this step has no name yet, so its build
//! waits, too. (MEASURED, test-s81b-long-slow: mission scripts founded two stations in owned sectors, their owners took the
//! build for their own, and it asked for wares there alone. READ: their building places begin it in the step they are made.)
//! X4 looks at the station's slots right behind the giving, and the new build goes on to its first stage at once. In a
//! record's step nothing came of that: records are done behind a call of the UI's scripts, where such a look is a menu's
//! question and left out (presentation/ui/replay/ui_lazy). A told build stood until the station's own event, up to 70 seconds
//! later, or until its owner's scripts looked. MEASURED, near26-save and plain20-load: from 504 and 299 such records to the
//! next stage that took wares at that station 199 and 177 steps in the middle, 542 and 475 and more in a quarter. So the
//! record itself lets that slot go on, on every PC (`give_and_begin`, `sown_bu_at_once`: the same everywhere).
//! One that its script gives with "not at once" begins on no PC then (`not_yet`).
//! While a sector stands for its hand-over its owner tells no stage: the record could be done when the sector is everybody's
//! already, where X4's own look lets the slot go on (MEASURED at a Resync's shut, pr85-old: three stages were done on one PC by
//! the record and on the other by X4). The stage stays due, and X4 comes to it behind the opening. That is in one step on
//! every PC: a station's next event is the same (MEASURED: 201 looks at six games' sectors that had had an owner), and
//! `settle` sees to it that no PC has looked already.
//! HOW LONG A STAGE TAKES hangs on the drones that work at its slot. When a build ends its slot gives them back, and X4 deals
//! them out to the station's other slots at random and works the end of their stages out anew (READING: 0x38ddb0, 0x3a2fd0,
//! 0x39cfe0). In a record's step the random word was each PC's own, for only what X4 does at a build's beginning had one made
//! of the step. MEASURED, near34-cont (0534), yard fd3a6, from about 11,040 on: three slots whose stage began in the same step
//! on both PCs ended at other times on each (after 32 and 42 seconds, 42 and 74, 53 and 62), with 59 drones in all on both. In
//! 12,001 the owner told that one was over. The other PC's X4 looked at its own time, which had not come, and did nothing: the
//! ship was finished on one PC alone, took four of the shared numbers there, and the PCs parted. (That the word did it is
//! INFERENCE.)
//! So a told stage has a word made of the step and the slot, too (`with_word`). And the time the owner told is the one that
//! holds (`ends`): `sown_bu_ends_else`, each PC's own, how often a stage here was to end later than that. The goal is 0.
//! `sown_bu_ends_sum` is made of the time every stage ends that a record or a beginning led to: mostly the same on every PC. MEASURED:
//! in six games of 0557b in step to their end it was, in row13-0558, in step too, it was not from 740 on, where a build began. A slot
//! had other drones there on one PC, then (READING); the owner's time holds all the same.
//! What the owner's scripts do with a ship that waits for a slot: `yards`; the dock it is made in and its tie to the slot:
//! `berths`; what a finished ship of X4's jobs does: `job_ships`.
use core::ffi::CStr;
use core::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering::Relaxed};

use x4::c::Opaque;
use x4::data::{build_processor, class_id, component, order_registry, thread_state};
use x4::{Address, Cell, Row, gate, guard, image, lockstep, mem, registry, tls};

use super::records::{self, Numbers};
use super::too_early::{Owed, Wish, Wishes};
use super::yards::{self, NO_KEY};
use super::{
    Decides, agents, berths, books, clips, computers, craft, decides, doings, drops, fences, gives, granted,
    job_ships, lacks, launch_ends, launch_over, launched, leave, local, loot, missing, not_yet, numbers,
    pilot, pressed, region_things, seated, shared_tables, spaces, stores, ties, told, trade, traffic, turns,
    yard_ends,
};
use crate::determinism::attention::view_points;
use crate::players::factions::faction_present;

/// When a slot goes on: the slot, the game time. Below 0: it waits for something else.
type DueFn = extern "C" fn(Address, f64) -> f64;
/// A slot goes on: the slot, the time it was due. Its state after.
type StepFn = extern "C" fn(Address, f64) -> u32;
/// A slot notes the wares it lacks: the slot, since when.
pub(super) type LacksFn = extern "C" fn(Address, f64);
/// A module is told whether it builds: the module, the game time.
type WorksFn = extern "C" fn(Address, f64);
/// Whether an object is whole enough to work.
pub(super) type WholeFn = extern "C" fn(Address) -> u8;

/// A script gives a slot a build: the slot, the task's number, whether it may begin before the one that is there is over.
/// Not 0: the slot takes it.
pub(super) type BeginFn = extern "C" fn(Address, u64, u8) -> u8;
/// X4's look-up of a number: the registry, the number, which kind of thing.
type FindFn = extern "C" fn(Address, u64, u32) -> Address;

/// See `BeginFn`. X4 calls it at one place, where `trade::sites` stands.
pub(super) const BEGIN: u32 = 0x39_3990;
/// See `DueFn`.
const DUE: u32 = 0x38_e1d0;
/// See `StepFn`.
const STEP: u32 = 0x38_eb90;
/// See `LacksFn`. X4 also calls it at two places in `DUE`, where `trade::sites` stands (`missing::on_look`).
pub(super) const LACKS: u32 = 0x39_f550;
/// See `WholeFn`.
pub(super) const WHOLE: u32 = 0x51_e8b0;
/// They with the SHA-256 of their first 16 bytes, the same on 9.00 and 634655.
const CALLED: [(u32, &CStr); 5] = [
    (BEGIN, c"5b191188e17b0b795dbe7d27f4c350ec4d45bf9c8b99d08158d1b55971758257"),
    (DUE, c"7df71b3fcc24580cadb07ebfd6d609ccd6cc5a5e4c4e59693121c237a125c065"),
    (STEP, c"7df71b3fcc24580cadb07ebfd6d609ccd6cc5a5e4c4e59693121c237a125c065"),
    (LACKS, c"a37bc314eac46e705d27cbdf932dafe32b3fc38289cc001d8dc72310aee19c71"),
    (WHOLE, c"79759daad0f4f82c9c4052434f5f4cf8a2f1f1fe1fc2dffb86b08ab2ff076f69"),
];

/// A module's functions for `WorksFn`: it builds, or no longer.
const WORKS: [usize; 2] = [0x2aa * 8, 0x2ab * 8];
/// A station: up to when its slots were looked at last.
const LOOKED: usize = 0xa58;
/// A slot: when its stage is over,
const DUE_AT: usize = 0x258;
/// since when it stands still; below 0: it does not,
const PAUSED: usize = 0x260;
/// the stage it is in and how many there are,
const STAGE: usize = 0x268;
/// since when it lacks wares; below 0: it does not,
const LACKING: usize = 0x310;
/// what is done with what lies in it (`MAKES`),
const KIND: usize = 0x318;
/// what it does,
const STATE: usize = 0x31c;
/// the task it was given,
const TASK: usize = 0x360;
/// and the build that comes after this one, 0: none.
const NEXT: usize = 0x520;
/// A task: the runtime ID of the ship or station it is about; 0: a new ship.
pub(super) const ABOUT: usize = 0x20;
/// A task: what is done.
const WORK: usize = 0x10;
/// `WORK`: a station is built, or changed.
const GROWS: u32 = 2;
/// `FindFn`: a task, as X4 asks there.
const FIND_TASK: u32 = 0;
/// `KIND`: it is built, not repaired or taken apart.
const MAKES: u32 = 1;
/// `STATE`: nothing, or a build that has just been given to it.
const IDLE: u32 = 1;
/// `STATE`: the same, looked at.
const BEGINS: u32 = 2;
/// `STATE`: it looks whether its wares are there, or waits for them. X4 notes what a slot lacks in these two only.
const LOOKS_FOR_WARES: [u32; 2] = [4, 6];
/// A slot: the wares it lacks, each with the second since when; null: none.
pub(super) const LACKED: usize = 0x300;
/// How many wares are in such a list.
const WARES: usize = 0x28;
/// `STATE`: a stage goes on until its time is over.
const BUILDS: u32 = 9;
/// Times above this are times; X4's "none" is -1.
const NONE: f64 = -0.9999;
/// `LOOKED` of a station X4 has not looked at yet, as it makes one.
pub(super) const NEVER: f64 = -1.0;

/// An object's children: blocks of `BLOCK` bytes, each with the first and the end of a list of pointers.
const BLOCKS: usize = 8;
/// See `BLOCKS`.
const BLOCK: usize = 0x20;
/// Blocks of one object and children of one block, at most.
const CHILDREN: usize = 4096;
/// `component::CREATION_MODE` of what stands and works.
const STANDS: u32 = 0;
/// Objects from a slot up to its station, at most.
const PARENTS: usize = 8;
/// X4's class of a build module.
pub(super) const MODULE: i32 = 9;
/// Stages done in one look at a station, at most: X4's own loop has no end, one of ours must.
const STAGES: usize = 256;
/// Slots that build what began under this PC, at most: more than a PC's yards have.
const ALONE: usize = 1024;
/// The random word's domain at the beginning of a build, "X4LBUILD".
const DOMAIN: u64 = 0x5834_4c42_5549_4c44;
/// What `with_word` gets instead of a build's progress where the books of docks are closed (`books`).
pub(super) const BOOKS: u64 = 1 << 62;

/// The slots with a build only this PC knows, by their keys.
static OWN: Slots = Slots::new();
/// A slot goes on now: what it calls does not look at the station again.
static GOING: AtomicBool = AtomicBool::new(false);

/// Stages the owner told.
static TOLD: AtomicU64 = AtomicU64::new(0);
/// Stages done, on every PC the same.
static DONE: AtomicU64 = AtomicU64::new(0);
/// Of these the last of a build, on every PC the same.
static ENDED: AtomicU64 = AtomicU64::new(0);
/// Builds of an owner's script told to begin,
static GIVEN: AtomicU64 = AtomicU64::new(0);
/// and begun, on every PC the same;
static TAKEN: AtomicU64 = AtomicU64::new(0);
/// those X4 did not begin then, on every PC the same.
static REFUSED: AtomicU64 = AtomicU64::new(0);
/// Builds X4 began here for a script every PC runs, in a sector that is everybody's: the same on every PC,
static BY_ALL: AtomicU64 = AtomicU64::new(0);
/// with their slots, what they are about and their steps as one number, the same on every PC. A build that began so on one
/// PC only is refused there later, when an owner's script begins it for all.
static BY_ALL_SUM: AtomicU64 = AtomicU64::new(0);
/// Stages at the beginning of a build that every PC did at once, on every PC the same.
static BEGUN: AtomicU64 = AtomicU64::new(0);
/// Those of them in the step of the record that gave the slot its build, on every PC the same.
static AT_ONCE: AtomicU64 = AtomicU64::new(0);
/// Those whose task was gone by then, on every PC the same.
static VOID: AtomicU64 = AtomicU64::new(0);
/// Builds an owner's script began of what only that PC has.
static STRANGERS: AtomicU64 = AtomicU64::new(0);
/// The builds X4 began here last, by their slots.
static TOOK: lacks::Did<{ lacks::CHANGES }> = lacks::Did::new();
/// Stages that were to end later here than their owner told.
static ENDS_ELSE: AtomicU64 = AtomicU64::new(0);
/// The time every stage ends that a record or a beginning led to, as one number, on every PC the same.
static ENDS_SUM: AtomicU64 = AtomicU64::new(0);
/// Builds X4 began here and not on another PC. More than 0: out of step.
static NOT_THERE: AtomicU64 = AtomicU64::new(0);
/// Stages this PC let a slot go on to by an owner's record, by the slot's key and the step it was told in.
static WENT: lacks::Did<{ lacks::CHANGES }> = lacks::Did::new();
/// Stages an owner told that something every PC does came before: a mission's script looked at the station in between. The
/// same on every PC.
static PASSED: AtomicU64 = AtomicU64::new(0);
/// What the last build X4 did not begin here was: the slot, the task, what the slot did (`progress`), why (`berths::why`),
/// the dock, the ship the slot was tied to, the one in the dock, the one it was about and how that was
/// (`berths::state_for_row`).
static REFUSAL: [AtomicU64; 9] = [const { AtomicU64::new(0) }; 9];
/// See `REFUSAL`.
const REFUSAL_FIELDS: [&str; 9] = [
    "sown_bu_no_slot",
    "sown_bu_no_task",
    "sown_bu_no_did",
    "sown_bu_no_why",
    "sown_bu_no_dock",
    "sown_bu_no_tied",
    "sown_bu_no_in_dock",
    "sown_bu_no_about",
    "sown_bu_no_state",
];
/// The task of this PC that was refused last: its script may ask X4 itself then, and hears no.
static REFUSED_TASK: AtomicU64 = AtomicU64::new(0);
/// Stages of builds that began under this PC, done here alone.
static BY_ITSELF: AtomicU64 = AtomicU64::new(0);
/// Looks at a station another PC decides for: nothing went on.
static LEFT: AtomicU64 = AtomicU64::new(0);
/// Told slots only this PC has, or another one alone lacks. More than 0: out of step, here and with the next two.
static MISSING: AtomicU64 = AtomicU64::new(0);
/// Told slots that are gone, on every PC the same.
static GONE: AtomicU64 = AtomicU64::new(0);
/// The records about a slot this PC has done last.
static DID: lacks::Did<{ lacks::CHANGES }> = lacks::Did::new();
/// Tries of an owner's script to have a ship fitted out of which the others do not know yet that it is docked.
static WAITS: AtomicU64 = AtomicU64::new(0);
/// Builds of what every PC had made in that step, which wait for its name.
static NAMELESS: AtomicU64 = AtomicU64::new(0);
/// So many records have room when a build is told that is paid for: neither goes without the other.
const PAID_ROOM: usize = stores::RECORDS + 8;
/// The builds of these tries, this PC's own;
static WISHES: Wishes = Wishes::new();
/// those it has told since,
static CAME_TRUE: AtomicU64 = AtomicU64::new(0);
/// how many steps they had waited, all together,
static WAITED: AtomicU64 = AtomicU64::new(0);
/// and those it let go: the ship, the slot or the sector is another's, or it took too long.
static LET_GO: AtomicU64 = AtomicU64::new(0);
/// What a script pays for the build it begins next;
static OWED: Owed = Owed::new();
/// and the payments told, each with its build.
static PAID: AtomicU64 = AtomicU64::new(0);
/// Told builds whose task is another one here, or whose slot has a build only this PC knows. The same on every PC, or one
/// that began it has lost it.
static APART: AtomicU64 = AtomicU64::new(0);
/// Builds of a mission's script for a slot in which this PC builds what no other knows.
static TAKEN_UP: AtomicU64 = AtomicU64::new(0);
/// Looks of this PC's at a station of a sector that stands for its hand-over, with a stage due that it did not tell.
static HELD_BACK: AtomicU64 = AtomicU64::new(0);
/// What X4 looks at anew behind an opening (`settle`), on every PC the same: without the ships of the mass traffic.
static ANEW: AtomicU64 = AtomicU64::new(0);
/// Told slots that had a next build waiting.
static NEXT_WAITS: AtomicU64 = AtomicU64::new(0);
/// Looks that did not come to an end, or slots there was no room for.
static FULL: AtomicU64 = AtomicU64::new(0);
/// Every stage done with what came of it, as one number: the same on every PC.
static SUM: AtomicU64 = AtomicU64::new(0);

/// Some slots, by their keys, on the frame thread.
pub(super) struct Slots {
    /// Their keys.
    keys: [Cell<u64>; ALONE],
    /// How many.
    count: AtomicUsize,
}

impl Slots {
    /// None.
    pub(super) const fn new() -> Self {
        Self { keys: [const { Cell::new(0) }; ALONE], count: AtomicUsize::new(0) }
    }

    /// Where `key` stands.
    fn place(&self, key: u64) -> Option<usize> {
        self.keys[..self.count.load(Relaxed)].iter().position(|own| own.get() == key)
    }

    /// `key` is one of them.
    pub(super) fn has(&self, key: u64) -> bool {
        self.place(key).is_some()
    }

    /// `key` is one of them from now on. False: no room.
    pub(super) fn add(&self, key: u64) -> bool {
        let count = self.count.load(Relaxed);
        if self.has(key) {
            return true;
        }
        let Some(free) = self.keys.get(count) else {
            return false;
        };
        free.set(key);
        self.count.store(count + 1, Relaxed);
        true
    }

    /// None is one of them any longer.
    pub(super) fn clear(&self) {
        self.count.store(0, Relaxed);
    }

    /// There is one.
    pub(super) fn is_any(&self) -> bool {
        self.count.load(Relaxed) != 0
    }

    /// `key` is none of them any longer.
    pub(super) fn remove(&self, key: u64) {
        if let Some(place) = self.place(key) {
            let last = self.count.load(Relaxed) - 1;
            self.keys[place].set(self.keys[last].get());
            self.count.store(last, Relaxed);
        }
    }
}

/// What must not be: something is built on one PC and not on another.
static LOST: [&AtomicU64; 4] = [&MISSING, &TAKEN_UP, &FULL, &NOT_THERE];

/// How often that was. More than 0: out of step.
pub(super) fn lost() -> u64 {
    LOST.iter().map(|count| count.load(Relaxed)).sum()
}

/// Another session begins.
pub(super) fn forget() {
    OWN.clear();
    not_yet::forget();
    GOING.store(false, Relaxed);
    REFUSED_TASK.store(0, Relaxed);
    WISHES.clear();
    OWED.clear();
    DID.clear();
    TOOK.clear();
    WENT.clear();
    REFUSAL.iter().for_each(|number| number.store(0, Relaxed));
    SUM.store(0, Relaxed);
    BY_ALL.store(0, Relaxed);
    BY_ALL_SUM.store(0, Relaxed);
    ENDS_SUM.store(0, Relaxed);
    LOST.iter()
        .chain(&[&APART, &PASSED, &HELD_BACK, &ANEW, &ENDS_ELSE])
        .for_each(|count| count.store(0, Relaxed));
}

/// X4's functions are the known ones. Nothing is written into X4.
pub(crate) fn prepared() -> bool {
    CALLED.iter().all(|&(rva, digest)| {
        image::mapped(rva) && mem::hash_ok_at(image::address(rva).as_c().cast_const(), 16, digest)
    }) && image::mapped(build_processor::global::VTABLE.rva)
        && yards::prepared()
        && yard_ends::prepared()
        && berths::prepared()
        && books::prepared()
        && fences::prepared()
        && granted::prepared()
        && ties::prepared()
        && seated::prepared()
        && spaces::prepared()
        && job_ships::prepared()
        && stores::prepared()
        && traffic::prepared()
        && launched::prepared()
        && super::home_hears::prepared()
        && launch_over::prepared()
        && launch_ends::prepared()
        && super::passes_end::prepared()
        && super::touched::prepared()
        && super::sign_bodies::prepared()
        && region_things::prepared()
        && drops::prepared()
        && super::chipped::prepared()
        && pressed::prepared()
        && clips::prepared()
        && agents::prepared()
        && computers::prepared()
        && loot::prepared()
        && shared_tables::prepared()
}

/// X4's function at the 9.00 address `rva`.
fn function<F: x4::facts::CFn>(rva: u32) -> F {
    image::address(rva).as_c_fn::<F>().expect("built: one of X4's functions")
}

/// Whether `time` is one, and over at `now`.
pub(super) fn is_over(time: f64, now: f64) -> bool {
    time > NONE && time <= now
}

/// What a slot does and in which stage of how many, as one number that is no object's key.
pub(super) fn progress(state: u32, stage: u32, stages: u32) -> u64 {
    NO_KEY | u64::from(state & 0xff) | u64::from(stage & 0xff_ffff) << 8 | u64::from(stages) << 32
}

/// By `progress`: the slot has nothing to do, its build is over.
pub(super) fn is_idle(progress: u64) -> bool {
    progress & 0xff == u64::from(IDLE)
}

/// By `progress`: a stage goes on until its time is over.
pub(super) fn builds(progress: u64) -> bool {
    progress & 0xff == u64::from(BUILDS)
}

/// `sum` with one more stage: the slot `key`, what it did before and what it does after it.
pub(super) fn more(sum: u64, key: u64, before: u64, after: u64) -> u64 {
    [key, before, after]
        .into_iter()
        .fold(sum, |sum, number| (sum ^ number).wrapping_mul(0x100_0000_01b3).rotate_left(23))
}

/// The slot whose time is over first, with that time, of those `due` gives a time for.
pub(super) fn first(
    slots: impl Iterator<Item = Address>,
    due: impl Fn(Address) -> Option<f64>,
) -> Option<(Address, f64)> {
    slots
        .filter_map(|slot| due(slot).map(|time| (slot, time)))
        .reduce(|first, other| if other.1 < first.1 { other } else { first })
}

/// The children of the live object `of` in its second list, where X4 looks for modules and slots.
pub(super) fn children(of: Address) -> impl Iterator<Item = Address> {
    let table = of.offset(component::CHILDREN).read::<Address>().filter(|table| !table.is_null());
    table.into_iter().flat_map(listed)
}

/// The same out of X4's table of them at `table`.
pub(super) fn listed(table: Address) -> impl Iterator<Item = Address> {
    let list = |from: Address, size: usize| {
        let [first, end] = from.read::<[usize; 2]>().unwrap_or([0; 2]);
        let count = end.checked_sub(first).map_or(0, |bytes| bytes / size).min(CHILDREN);
        (0..count).map(move |i| Address::new(first).offset(i * size))
    };
    list(table.offset(BLOCKS), BLOCK)
        .flat_map(move |block| list(block, size_of::<usize>()))
        .filter_map(|child| child.read::<Address>().filter(|child| !child.is_null()))
}

/// `object` stands and works: it is not being built itself, and no wreck.
pub(super) fn stands(object: Address) -> bool {
    object.offset(component::CREATION_MODE).read::<u32>() == Some(STANDS)
}

/// `object` is one of X4's slots.
fn is_slot(object: Address) -> bool {
    object.read::<usize>() == Some(image::address(build_processor::global::VTABLE.rva).value())
}

/// The slots of `module` that stand.
pub(super) fn slots_in(module: Address) -> impl Iterator<Item = Address> {
    children(module).filter(|&slot| is_slot(slot) && stands(slot))
}

/// The slots of the live `station` with a build every PC knows that `is_meant` by what they do, also in a module that is
/// broken, and their keys.
fn known_slots(station: Address, is_meant: fn(u32) -> bool) -> impl Iterator<Item = (Address, u64)> {
    children(station)
        .filter(|&module| {
            stands(module) && module.component().and_then(|own| own.is_class(MODULE)) == Some(true)
        })
        .flat_map(slots_in)
        .filter(move |&slot| is_meant(number(slot, STATE)))
        .filter_map(|slot| key_of(slot).filter(|&key| !OWN.has(key)).map(|key| (slot, key)))
}

/// All slots of the live `station` with a build every PC knows, or none, and their keys.
pub(super) fn common_slots(station: Address) -> impl Iterator<Item = (Address, u64)> {
    known_slots(station, |_| true)
}

/// The live slot with the key `key`.
pub(super) fn slot_of(key: u64) -> Option<Address> {
    leave::here(key).filter(|&slot| is_slot(slot))
}

/// Those that look for their wares: what they lack is part of what the station lacks.
pub(super) fn waiting_slots(station: Address) -> impl Iterator<Item = (Address, u64)> {
    known_slots(station, looks_for_wares)
}

/// One short number of the stages that go on in the live `station`, for the log of a test (`insides`): which, when each is
/// over, and since when it stands still. The same on every PC: a stage goes on in a record's step (`go`). But when building
/// drones come to a station X4 gives them to a slot and works its end out anew (READING: 0x4dccb0, 0x39cfe0), and no record
/// says that. In a sector with an owner the time told holds; one that is handed over gets its owner's (`yard_ends`).
pub(super) fn ends_sum(station: Address) -> u16 {
    known_slots(station, |state| state == BUILDS).fold(0, |sum, (slot, key)| {
        let [end, since] = [DUE_AT, PAUSED].map(|at| slot.offset(at).load_plain::<u64>());
        sum.wrapping_add(lockstep::seed(key, progress_of(slot), end, since, 0, 0) as u16)
    })
}

/// See `LOOKS_FOR_WARES`.
pub(super) fn looks_for_wares(state: u32) -> bool {
    LOOKS_FOR_WARES.contains(&state)
}

/// Every PC knows what the live `slot` builds.
pub(super) fn is_known(slot: Address) -> bool {
    key_of(slot).is_some_and(|key| !OWN.has(key))
}

/// X4 notes which wares the live `slot` lacks at `time`, those that are new with that second, and forgets those that have
/// come. How many it lacks.
pub(super) fn note_lacks(slot: Address, time: f64) -> u64 {
    function::<LacksFn>(LACKS)(slot, time);
    let list = slot.offset(LACKED).load_plain::<Address>();
    if list.is_null() { 0 } else { list.offset(WARES).load_plain::<u64>() }
}

/// The slots of the station `station` X4 looks at: those of its modules that work.
fn slots_of(station: Address) -> impl Iterator<Item = Address> {
    children(station)
        .filter(|&module| {
            stands(module)
                && module.component().and_then(|own| own.is_class(MODULE)) == Some(true)
                && function::<WholeFn>(WHOLE)(module) != 0
        })
        .flat_map(slots_in)
}

/// The station or building site `slot` belongs to; null: none.
pub(super) fn station_of(slot: Address) -> Address {
    above(slot, class_id::proposed::CONTAINER as i32)
}

/// The module `slot` belongs to; null: none.
pub(super) fn module_of(slot: Address) -> Address {
    above(slot, MODULE)
}

/// The ship `thing` is in, a person or a part of it.
pub(super) fn ship_around(thing: Address) -> Option<Address> {
    Some(above(thing, class_id::proposed::SHIP as i32)).filter(|ship| !ship.is_null())
}

/// What `slot` belongs to and is of X4's class `class`; null: nothing.
fn above(slot: Address, class: i32) -> Address {
    let above =
        |of: &Address| of.offset(component::PARENT.offset).read::<Address>().filter(|own| !own.is_null());
    core::iter::successors(above(&slot), above)
        .take(PARENTS)
        .find(|own| own.component().and_then(|own| own.is_class(class)) == Some(true))
        .unwrap_or(Address::NULL)
}

/// The number at `at` in the live slot `slot`.
fn number(slot: Address, at: usize) -> u32 {
    slot.offset(at).load_plain::<u32>()
}

/// The live slot `slot` stands still.
fn is_paused(slot: Address) -> bool {
    slot.offset(PAUSED).load_plain::<f64>() > NONE
}

/// See `progress`.
pub(super) fn progress_of(slot: Address) -> u64 {
    progress(number(slot, STATE), number(slot, STAGE), number(slot, STAGE + 4))
}

/// The portable key of `slot`; None: it has none, or only this PC has it.
fn key_of(slot: Address) -> Option<u64> {
    slot.offset(component::RUNTIME_ID.offset).read::<u64>().and_then(leave::key_of)
}

/// The time of the game.
pub(super) fn now() -> Option<f64> {
    let block = tls::x4_block();
    (!block.is_null()).then(|| block.offset(thread_state::GAME_TIME).load_plain::<f64>())
}

/// X4 lets `slot` go on, which was due at `time`, and tells its module whether something is built there. What it does
/// then.
fn go_on(slot: Address, time: f64) -> u64 {
    let outer = GOING.swap(true, Relaxed);
    // What stands in a player's own company is built as that player's, as X4's own way through ui_lazy does it.
    let is_players = faction_present::sim_enter(Opaque::of_value(station_of(slot).value()));
    guard::finally(
        || {
            function::<StepFn>(STEP)(slot, time);
            let since = slot.offset(LACKING).load_plain::<f64>();
            if since > NONE {
                function::<LacksFn>(LACKS)(slot, since);
            }
            let module = slot.offset(component::PARENT.offset).read::<Address>().filter(|own| !own.is_null());
            if let Some((module, now)) = module.zip(now()) {
                let builds = slots_in(module).any(|slot| number(slot, STATE) == BUILDS && !is_paused(slot));
                let works = module.load_plain::<Address>().offset(WORKS[usize::from(!builds)]);
                if let Some(works) = works.load_plain::<Address>().as_c_fn::<WorksFn>() {
                    works(module, now);
                }
            }
        },
        || {
            if is_players {
                faction_present::sim_leave();
            }
            GOING.store(outer, Relaxed);
        },
    );
    progress_of(slot)
}

/// A stage goes on that no other PC knows of.
static GOES_ALONE: AtomicBool = AtomicBool::new(false);

/// See `GOES_ALONE`.
pub(super) fn is_alone() -> bool {
    GOES_ALONE.load(Relaxed)
}

/// X4 looks at the slots of a station once for each time: at `time`, when it has `looked` at them before, or never (below 0).
pub(super) fn looks(looked: f64, time: f64, is_forced: bool) -> bool {
    is_forced || looked <= NONE || looked < time
}

/// Every PC, in the step the sector of `object` becomes everybody's: X4 has never looked at its slots. The owner's scripts
/// of other sectors ask a station in this one, too, and note the time on their PC alone; a look of all PCs at the same time
/// would pass it over there.
pub(super) fn settle(object: Address) {
    if pilot::has_posts(object) {
        object.offset(LOOKED).store_plain::<f64>(NEVER);
        ANEW.fetch_add((!craft::ends_here(object)).into(), Relaxed);
    }
}

/// X4 is about to let the slots of the station `station` go on up to the game time `time`; `is_forced`: also when it has
/// done that for this time. Some(true): it does not, their owner says when. None: no owner, X4 as it is.
pub(crate) fn hold(station: Address, time: f64, is_forced: bool) -> Option<bool> {
    if !super::requested() || !gate::on_frame_thread() || gate::boot_phase() != 3 {
        return None;
    }
    let who = decides(local::sector_key(station.value()));
    if who == Decides::Everyone {
        while let Some(slot) = opened(station) {
            advance(slot, time);
        }
        return None;
    }
    if GOING.load(Relaxed) {
        return Some(true);
    }
    // Not one PC's work: a mission's script, also one that hears what an owner told, or a record's step.
    let is_common = !local::here();
    let looked = station.offset(LOOKED);
    let is_new = looks(looked.load_plain::<f64>(), time, is_forced);
    if is_new {
        looked.store_plain::<f64>(time); // on every PC, for when the sector is everybody's again
    }
    if who == Decides::Here && !leave::is_as_is() {
        if is_new {
            look(station, time, !is_common);
        }
    } else {
        LEFT.fetch_add(1, Relaxed);
    }
    if is_common {
        begin(station, None, time);
    }
    Some(true)
}

/// When `slot` goes on, for the owner's own work (`is_own`): what X4 says, which may touch the station's offers. What all PCs
/// do in the same step, a mission's look, may touch nothing here alone, so it only asks for a stage that goes on.
fn due_of(slot: Address, time: f64, is_own: bool) -> Option<f64> {
    let due = if is_own {
        function::<DueFn>(DUE)(slot, time)
    } else if number(slot, STATE) == BUILDS && number(slot, KIND) == MAKES && !is_paused(slot) {
        slot.offset(DUE_AT).load_plain::<f64>()
    } else {
        return None;
    };
    Some(due).filter(|&due| is_over(due, time))
}

/// The owner: tell which slots of `station` are due at `time`, and let those go on that no other PC knows, but only as its
/// own work. Nothing goes on while the sector stands.
fn look(station: Address, time: f64, is_own: bool) {
    if turns::is_still(local::sector_key(station.value())) {
        let is_common = |slot: Address| key_of(slot).is_some_and(|key| !OWN.has(key));
        let due = |slot: Address| due_of(slot, time, false).filter(|_| is_common(slot));
        HELD_BACK.fetch_add(first(slots_of(station), due).is_some().into(), Relaxed);
        return;
    }
    let due = |slot: Address| {
        let key = key_of(slot);
        let is_ours = key.is_none_or(|key| OWN.has(key));
        if is_ours && !is_own || key.is_some_and(records::are_about) {
            return None;
        }
        due_of(slot, time, is_own)
    };
    for _ in 0..STAGES {
        let Some((slot, due)) = first(slots_of(station), due) else {
            return;
        };
        if let Some(key) = key_of(slot).filter(|&key| !OWN.has(key)) {
            // Its scripts may have moved the ship since it was begun, and no record of the sector says so (`told`).
            let holder = holder_of(slot);
            if !records::tell(
                records::BUILT,
                &[key, due.to_bits(), progress_of(slot), holder, 0, 0, 0, gate::tick()],
            ) {
                return; // counted there, and the session stops
            }
            TOLD.fetch_add(1, Relaxed);
            continue;
        }
        GOES_ALONE.store(true, Relaxed);
        let after = guard::finally(|| go_on(slot, due), || GOES_ALONE.store(false, Relaxed));
        BY_ITSELF.fetch_add(1, Relaxed);
        if let Some(key) = key_of(slot).filter(|_| is_idle(after)) {
            OWN.remove(key);
        }
    }
    FULL.fetch_add(1, Relaxed);
}

/// The build task with the number `task`.
pub(super) fn task_of(task: u64) -> Option<Address> {
    let all = image::load_global(&order_registry::global::INSTANCE);
    if task == 0 || all.is_null() {
        return None;
    }
    let find = order_registry::proposed::function::LOOKUP.as_c_fn::<FindFn>();
    Some(find(all, task, FIND_TASK)).filter(|found| !found.is_null())
}

/// What the live task `task` does.
pub(super) fn work_of(task: Address) -> u32 {
    task.offset(WORK).load_plain::<u32>()
}

/// The number of the task the live slot `slot` was given; 0: none.
pub(super) fn task_in(slot: Address) -> u64 {
    slot.offset(TASK).load_plain::<u64>()
}

/// The runtime ID of what the live slot `slot` works on; 0: nothing, or a new ship.
fn built_in(slot: Address) -> u64 {
    task_of(task_in(slot)).map_or(0, |task| task.offset(ABOUT).load_plain::<u64>())
}

/// The key of what the ship lies in that the live slot `slot` works on; 0: it is none, or nobody can say. While a ship is in
/// building it does not say itself what it hangs on, though its dock has it among its own: all stages of all new ships of
/// s79-first were told without a dock, and one of them lay in the store on one PC and in the dock on the other from step
/// 1,990 on (MEASURED). So the docks of its module are asked, too, and where the build names no ship, the tie of the slot.
fn holder_of(slot: Address) -> u64 {
    let tied = || Some(berths::tied_to(slot)).filter(|own| !own.is_null());
    let ship = told::ship_of(built_in(slot)).or_else(tied);
    ship.map_or(0, |ship| {
        told::holder_of(ship, children(module_of(slot)).filter(|&own| berths::is_dock(own)))
    })
}

/// The slot with the key `key` builds what only this PC knows.
pub(super) fn is_own(key: u64) -> bool {
    OWN.has(key)
}

/// The key of what the task `task` is about, 0: a new ship; None: only this PC has the task or that.
pub(super) fn about(task: u64) -> Option<u64> {
    let found = Some(task).filter(|&task| !numbers::is_own(task)).and_then(task_of)?;
    match found.offset(ABOUT).load_plain::<u64>() {
        0 => Some(0),
        runtime => leave::key_of(runtime),
    }
}

/// The runtime ID of the live object `object`.
fn runtime_of(object: Address) -> u64 {
    object.offset(component::RUNTIME_ID.offset).load_plain::<u64>()
}

/// Every PC has `slot`, the task `task` and what that is about, whether they have a name yet or not: their numbers are
/// from the lists all share.
fn all_have(slot: Address, task: u64) -> bool {
    let task = Some(task).filter(|&task| !numbers::is_own(task)).and_then(task_of);
    let shares = |runtime: u64| !leave::only_here(runtime) && registry::find(runtime).is_some();
    shares(runtime_of(slot))
        && task
            .map(|task| task.offset(ABOUT).load_plain::<u64>())
            .is_some_and(|about| about == 0 || shares(about))
}

/// A slot in the state `state`, which was given a build that does `has`, takes one that does `new`. None: it has none, or one that is
/// gone; X4 puts the new one in its place then, without a look (READING, 0x394b20). A slot that builds at a station keeps its last
/// task when that is done, and X4 puts the next one in its place, too.
/// MEASURED (the public server's world, 2 January 2027, 12:33 AM): 54 of the 74 build storages with plans that waited had such a
/// slot, 21 of them with a manager at work. In a sector with an owner each of their plans was refused here, one 130 times, and the
/// script does not ask again: the station stayed as it was.
pub(super) fn takes(state: u32, has: Option<u32>, new: u32) -> bool {
    state <= BEGINS && has.is_none_or(|has| has == GROWS && new == GROWS)
}

/// `slot` has no build that goes on, and can be given `task`. See `takes`.
fn is_free(slot: Address, task: u64) -> bool {
    takes(number(slot, STATE), task_of(task_in(slot)).map(work_of), task_of(task).map_or(0, work_of))
}

/// X4 gives `slot` the build `task`.
fn give(slot: Address, task: u64, soon: u8) -> u8 {
    function::<BeginFn>(BEGIN)(slot, task, soon)
}

/// A script gives `slot` the build `task`.
pub(super) extern "C" fn on_begin(slot: Address, task: u64, soon: u8) -> u8 {
    if trade::muted() {
        return 0;
    }
    let key = key_of(slot);
    if trade::script().is_none() {
        if key.is_some_and(|key| OWN.has(key)) && !local::here() {
            TAKEN_UP.fetch_add(1, Relaxed);
        }
        return by_all(slot, key, task, soon);
    }
    // Before any answer: behind a no the script goes on to the yard's next build in this step, which would pay it.
    let owed = key_of(station_of(slot)).and_then(|station| OWED.take(station, gate::tick()));
    if REFUSED_TASK.compare_exchange(task, 0, Relaxed, Relaxed).is_ok() {
        return 0; // the PCs' answer to the last try; the next one is told again
    }
    let named = key.zip(about(task));
    if key.is_some_and(|key| OWN.has(key)) || named.is_none() && !all_have(slot, task) {
        STRANGERS.fetch_add(1, Relaxed);
        owed.into_iter().for_each(pay);
        return by_itself(slot, key, task, soon);
    }
    if records::are_about(task | NO_KEY) || WISHES.renew(task, owed) {
        return 1; // on its way
    }
    let runtime = runtime_of(slot);
    if !is_free(slot, task) || key.is_some_and(records::are_about) || WISHES.is_for(runtime) {
        return 0;
    }
    let wish = Wish { slot: runtime, task, soon, since: gate::tick(), owed };
    let Some((key, about)) = named else {
        NAMELESS.fetch_add(1, Relaxed);
        return WISHES.add(wish).into();
    };
    let is_kept = tell_begin(slot, key, &wish, about).unwrap_or_else(|| {
        WAITS.fetch_add(1, Relaxed);
        // For a new ship no dock is free, which is no matter of some steps: the yard goes on with its next build.
        about != 0 && WISHES.add(wish)
    });
    u8::from(is_kept)
}

/// A yard's script moves money, the record `payment`, for the build that a slot of the station with the key `station` begins
/// next, in this step. X4's build is off the list a step later, and here it can take some more, or be let go: it is paid for
/// when it begins, once.
pub(super) fn owes(station: u64, payment: Numbers) {
    OWED.keep(station, gate::tick(), payment);
}

/// The build it belongs to begins: tell the payment `owed`.
fn pay(owed: Numbers) {
    PAID.fetch_add(doings::tell_kept(owed).into(), Relaxed);
}

/// The owner tells that `slot`, with the key `key`, begins the build of `wish`, about `about`. None: the others could not
/// begin it yet.
fn tell_begin(slot: Address, key: u64, wish: &Wish, about: u64) -> Option<bool> {
    let Wish { task, soon, owed, .. } = *wish;
    if owed.is_some() && records::free() <= PAID_ROOM {
        return None;
    }
    // Is there a dock for it? Every PC gets this one.
    let dock = dock_for(slot, task, about)?;
    if let Some(ship) = yards::ship_of(task) {
        // Every PC looks which ship lies in the slot, and what it lacks.
        if !told::hangs_as_told(ship)
            || records::free() <= stores::RECORDS
            || !stores::tell(about, ship, false)
        {
            return None;
        }
    }
    owed.into_iter().for_each(pay);
    let is_told = records::tell(
        records::BEGIN,
        &[key, task | NO_KEY, about, u64::from(soon), dock, 0, 0, gate::tick()],
    );
    GIVEN.fetch_add(u64::from(is_told), Relaxed);
    Some(is_told)
}

/// This PC after step `tick`: tell the builds its yards asked for too early that the others can begin now.
pub(super) fn try_again(tick: u64) {
    WISHES.keep(|wish| {
        let slot = registry::find(wish.slot).map(Address::of).filter(|&slot| is_slot(slot));
        let ours = slot.filter(|&slot| decides(local::sector_key(slot.value())) == Decides::Here);
        let Some(slot) = ours.filter(|&slot| is_free(slot, wish.task) && all_have(slot, wish.task)) else {
            LET_GO.fetch_add(1, Relaxed);
            return false;
        };
        if wish.is_old(tick) {
            LET_GO.fetch_add(1, Relaxed);
            REFUSED_TASK.store(wish.task, Relaxed); // its script hears no, once, and goes on
            return false;
        }
        let Some((key, about)) = key_of(slot).zip(about(wish.task)) else {
            return true; // no name yet
        };
        if records::are_about(key) || !turns::goes(local::sector_key(slot.value())) {
            return true;
        }
        let is_told = tell_begin(slot, key, &wish, about);
        if is_told == Some(true) {
            CAME_TRUE.fetch_add(1, Relaxed);
            WAITED.fetch_add(tick.saturating_sub(wish.since), Relaxed);
        }
        is_told.is_none()
    });
}

/// A script every PC runs gives `slot` the build `task`: X4 does it here, as on every other PC.
fn by_all(slot: Address, key: Option<u64>, task: u64, soon: u8) -> u8 {
    let what = about(task);
    let taken = give(slot, task, soon);
    if taken != 0 && super::requested() {
        BY_ALL.fetch_add(1, Relaxed);
        let sum = more(BY_ALL_SUM.load(Relaxed), key.unwrap_or(0), what.unwrap_or(0), gate::tick());
        BY_ALL_SUM.store(sum, Relaxed);
    }
    taken
}

/// Every PC, in the step of the record: X4 gives `slot` the build `task`, and it begins, as X4 has it. Not 0: the slot took it.
/// What the first stage takes from the station is noted like all that records move. One that is not to begin at once does not.
fn give_and_begin(slot: Address, key: u64, task: u64, soon: u8) -> u8 {
    let taken = give(slot, task, soon);
    if let Some(time) = now().filter(|_| taken != 0 && not_yet::given(key, soon != 0)) {
        let (before, state) = (BEGUN.load(Relaxed), number(slot, STATE));
        trade::holds::through(trade::holds::around(slot), || begin(station_of(slot), Some(slot), time));
        AT_ONCE.fetch_add(BEGUN.load(Relaxed) - before, Relaxed);
        offers_anew(slot, state);
    }
    taken
}

/// A slot that was in the state `before` and is in `now` has a new build, whose wares its station needs from then on, or is
/// done with one. X4 renews the station's offers for both.
pub(super) fn asks_anew(before: u32, now: u32) -> bool {
    before != now && (before <= BEGINS || now == IDLE)
}

/// Every PC, behind what a record let `slot` do from the state `before` on. In a record's step X4's own renewal is left out
/// (`trade::follows`), and the station asked for those wares up to 70 seconds later.
fn offers_anew(slot: Address, before: u32) {
    let station = station_of(slot);
    if !station.is_null() && asks_anew(before, number(slot, STATE)) {
        trade::follows::changes(station);
    }
}

/// The object the task about `what` (`about`) works on; null: a new ship, or it is gone.
fn thing(what: u64) -> Address {
    leave::here(what).unwrap_or(Address::NULL)
}

/// The owner: the key of the free dock for the ship the build `task` about `what` makes in `slot`, 0: it needs none. None:
/// there is none now, or the slot is still tied to another ship.
fn dock_for(slot: Address, task: u64, what: u64) -> Option<u64> {
    let (task, ship) = (task_of(task)?, thing(what));
    if berths::why(slot, work_of(task), ship, 0) & berths::TIE_IS_WRONG != 0 {
        return None;
    }
    match berths::dock_for(slot, task, ship) {
        berths::Berth::None => Some(0),
        berths::Berth::Dock(dock) => Some(dock),
        berths::Berth::Wait => None,
    }
}

/// The owner gives `slot` the build `task`, which only it has: it goes on with it alone until it is over. A build that is
/// there and that all know stays theirs.
fn by_itself(slot: Address, key: Option<u64>, task: u64, soon: u8) -> u8 {
    let new = key.filter(|&key| is_free(slot, task) && !OWN.has(key));
    if new.is_some_and(|key| !OWN.add(key)) {
        FULL.fetch_add(1, Relaxed);
    }
    let taken = give(slot, task, soon);
    if let Some(key) = new.filter(|_| taken == 0) {
        OWN.remove(key);
    }
    taken
}

/// Every PC, in the record's step: a slot is given the build an owner's script had for it. A PC whose X4 does not begin it
/// tells that, and one whose X4 did has lost it: what a ship is made of has its numbers from the lists all share.
pub(super) fn begins(teller: u32, kind: u8, numbers: &Numbers) {
    let [key, task, what, soon, dock, .., step] = *numbers;
    if is_answer(&TOOK, numbers) {
        return;
    }
    let task = task & !NO_KEY;
    let Some(slot) = slot_in(teller, kind, numbers) else {
        return;
    };
    let now_about = about(task);
    if now_about.is_none() {
        VOID.fetch_add(1, Relaxed); // taken back meanwhile; where only this PC lacks it, the next stage says so
        return;
    }
    if now_about != Some(what) || OWN.has(key) {
        APART.fetch_add(1, Relaxed);
        SUM.store(more(SUM.load(Relaxed), key, what, now_about.unwrap_or(0)), Relaxed);
        records::tell(kind, &lacks::refused(key, step));
        return;
    }
    let (before, ship) = (progress_of(slot), thing(what));
    let work = task_of(task).map_or(0, work_of);
    if gives::is_spared(station_of(slot), task, work, ship) {
        VOID.fetch_add(1, Relaxed); // somebody has claimed it since
        return;
    }
    let berth = berths::make_ready(slot, work, ship, dock);
    let (why, there) = (berths::why(slot, work, ship, dock), berths::who_is_there(slot, dock));
    let state = berths::state_for_row(ship);
    // What stands in a player's own company is built as that player's, as its script does it.
    let is_players = faction_present::sim_enter(Opaque::of_value(station_of(slot).value()));
    let taken = guard::finally(
        || berth.map_or(0, |dock| berths::in_dock(dock, || give_and_begin(slot, key, task, soon as u8))),
        || {
            if is_players {
                faction_present::sim_leave();
            }
        },
    );
    if taken == 0 {
        REFUSED.fetch_add(1, Relaxed);
        for (number, is) in
            REFUSAL.iter().zip([key, task, before, why, dock, there[0], there[1], what, state])
        {
            number.store(is, Relaxed);
        }
        records::tell(kind, &lacks::refused(key, step));
        if teller == view_points::local_slot_now() {
            REFUSED_TASK.store(task, Relaxed);
        }
    } else {
        TAKEN.fetch_add(1, Relaxed);
        TOOK.add(key, step);
        if !ship.is_null() {
            told::lies_in(ship.offset(component::RUNTIME_ID.offset).load_plain::<u64>(), dock);
        }
    }
    SUM.store(more(SUM.load(Relaxed), key, before, progress_of(slot)), Relaxed);
}

/// A stage in the state `state` that ends at `here` on this PC, and that its owner told to be over at `told`: when it ends, if
/// that is not `here`.
pub(super) fn ends(state: u32, here: f64, told: f64) -> Option<f64> {
    (state == BUILDS && here > told).then_some(told)
}

/// The live slot `slot`, whose key is `key`, has gone on: when the stage ends that it is in now, for `sown_bu_ends_sum`.
fn note_end(slot: Address, key: u64) {
    if number(slot, STATE) == BUILDS {
        let end = slot.offset(DUE_AT).load_plain::<u64>();
        ENDS_SUM.store(more(ENDS_SUM.load(Relaxed), key, gate::tick(), end), Relaxed);
    }
}

/// Run `run` with a random word made of the step and what is built, and put the one that was there back: X4 draws the time
/// of a station's next event only when none is on its way, and the owner has more of them than the others.
pub(super) fn with_word(key: u64, progress: u64, run: impl FnOnce() -> u64) -> u64 {
    let block = tls::x4_block();
    if block.is_null() {
        return run();
    }
    let word = block.offset(thread_state::RNG_STATE);
    let before = word.load_plain::<u64>();
    word.store_plain::<u64>(lockstep::seed(DOMAIN, gate::tick(), key, progress, 0, 0));
    guard::finally(run, || word.store_plain::<u64>(before))
}

/// Every PC, at X4's look at `station` in a sector that is everybody's: a slot whose build waited for its owner's word.
fn opened(station: Address) -> Option<Address> {
    let is_one = |slot: &Address| number(*slot, STATE) <= BEGINS && key_of(*slot).is_some_and(not_yet::opens);
    if not_yet::is_any() { slots_of(station).find(is_one) } else { None }
}

/// Every PC, in the same step: the build in `slot`, which was due at `due`, begins.
fn advance(slot: Address, due: f64) {
    let (key, before) = (key_of(slot).unwrap_or(0), progress_of(slot));
    let after = with_word(key, before, || go_on(slot, due));
    note_end(slot, key);
    BEGUN.fetch_add(1, Relaxed);
    SUM.store(more(SUM.load(Relaxed), key, before, after), Relaxed);
}

/// Every PC, in the same step: the slot `only` of `station` has been given a build, or a mission's script looks at the station,
/// None. The build begins.
fn begin(station: Address, only: Option<Address>, time: f64) {
    let due = |slot: Address| {
        let key = key_of(slot).filter(|&key| !OWN.has(key) && number(slot, STATE) <= BEGINS)?;
        let is_meant = only.map_or_else(|| !not_yet::waits(key), |only| only == slot);
        is_meant.then(|| function::<DueFn>(DUE)(slot, time)).filter(|&due| is_over(due, time))
    };
    for _ in 0..STAGES {
        let Some((slot, due)) = first(slots_of(station), due) else {
            return;
        };
        advance(slot, due);
    }
    FULL.fetch_add(1, Relaxed);
}

/// `numbers` only say that a PC did not do what they name. One of those that `did` it has lost it.
pub(super) fn is_answer(did: &lacks::Did<{ lacks::CHANGES }>, numbers: &Numbers) -> bool {
    let is_answer = lacks::is_refused(numbers);
    if is_answer && did.has(numbers[0], numbers[lacks::STEP]) {
        NOT_THERE.fetch_add(1, Relaxed);
    }
    is_answer
}

/// The slot a record is about; None: there is nothing to do (`lacks::object`).
fn slot_in(teller: u32, kind: u8, numbers: &Numbers) -> Option<Address> {
    let slot = lacks::object(&DID, (teller, kind, numbers), [&GONE, &MISSING])?;
    if !is_slot(slot) {
        MISSING.fetch_add(1, Relaxed);
        return None;
    }
    Some(slot)
}

/// Every PC, in the record's step: the slot goes on. Where it has done so since it was told, by something every PC does
/// (`begin`), there is nothing left to do: each PC tells that, and one that did let it go on now has lost it.
pub(super) fn go(teller: u32, kind: u8, numbers: &Numbers) {
    let [key, due, before, holder, .., step] = *numbers;
    if is_answer(&WENT, numbers) {
        return;
    }
    let Some(slot) = slot_in(teller, kind, numbers) else {
        return;
    };
    let now = progress_of(slot);
    if now != before {
        PASSED.fetch_add(1, Relaxed);
        SUM.store(more(SUM.load(Relaxed), key, before, now), Relaxed);
        records::tell(kind, &lacks::refused(key, step));
        return;
    }
    WENT.add(key, step);
    not_yet::goes(key);
    if slot.offset(NEXT).load_plain::<u64>() != 0 {
        NEXT_WAITS.fetch_add(1, Relaxed);
    }
    if looks_for_wares(number(slot, STATE)) {
        missing::note(slot, key); // its owner has looked since
    }
    let (about, state) = (built_in(slot), number(slot, STATE));
    let due = f64::from_bits(due);
    if let Some(end) = ends(state, slot.offset(DUE_AT).load_plain::<f64>(), due) {
        ENDS_ELSE.fetch_add(1, Relaxed);
        slot.offset(DUE_AT).store_plain::<f64>(end);
    }
    let after =
        trade::holds::through(trade::holds::around(slot), || with_word(key, before, || go_on(slot, due)));
    note_end(slot, key);
    offers_anew(slot, state);
    told::is_built(about, holder);
    job_ships::is_built(slot, about);
    DONE.fetch_add(1, Relaxed);
    if is_idle(after) {
        ENDED.fetch_add(1, Relaxed);
    }
    SUM.store(more(SUM.load(Relaxed), key, before, after), Relaxed);
}

/// See `REFUSAL`. Nothing where X4 began every build: the row has no room for zeros.
pub(super) fn refusal_fields(row: &mut Row<'_>) {
    if REFUSED.load(Relaxed) == 0 {
        return;
    }
    for (name, number) in REFUSAL_FIELDS.iter().zip(&REFUSAL) {
        row.hex64(name, number.load(Relaxed));
    }
}

/// Its part of the `PERF_LATEST` row.
pub(super) fn latest_fields(row: &mut Row<'_>) {
    row.u64("sown_bu_at_once", AT_ONCE.load(Relaxed));
    row.hex64("sown_bu_ends_sum", ENDS_SUM.load(Relaxed)).u64("sown_bu_ends_else", ENDS_ELSE.load(Relaxed));
}

/// The builds every PC's own script began, for the row that has room.
pub(super) fn by_all_fields(row: &mut Row<'_>) {
    row.u64("sown_bu_by_all", BY_ALL.load(Relaxed));
    row.u64("sown_bu_nameless", NAMELESS.load(Relaxed));
    row.hex64("sown_bu_by_all_sum", BY_ALL_SUM.load(Relaxed));
    row.u64("sown_bu_stands", HELD_BACK.load(Relaxed));
    row.u64("sown_bu_anew", ANEW.load(Relaxed));
}

/// The part of the BACKGROUND row.
pub(super) fn fields(row: &mut Row<'_>) {
    row.u64("sown_bu_told", TOLD.load(Relaxed));
    row.u64("sown_bu_done", DONE.load(Relaxed));
    row.u64("sown_bu_ended", ENDED.load(Relaxed));
    row.hex64("sown_bu_sum", SUM.load(Relaxed));
    row.u64("sown_bu_given", GIVEN.load(Relaxed));
    row.u64("sown_bu_taken", TAKEN.load(Relaxed));
    row.u64("sown_bu_refused", REFUSED.load(Relaxed));
    row.u64("sown_bu_not_there", NOT_THERE.load(Relaxed));
    row.u64("sown_bu_void", VOID.load(Relaxed));
    row.u64("sown_bu_begun", BEGUN.load(Relaxed));
    row.u64("sown_bu_strangers", STRANGERS.load(Relaxed));
    row.u64("sown_bu_alone", BY_ITSELF.load(Relaxed));
    row.u64("sown_bu_left", LEFT.load(Relaxed));
    row.u64("sown_bu_gone", GONE.load(Relaxed));
    row.u64("sown_bu_waits", WAITS.load(Relaxed));
    row.u64("sown_bu_came_true", CAME_TRUE.load(Relaxed));
    row.u64("sown_bu_waited", WAITED.load(Relaxed));
    row.u64("sown_bu_let_go", LET_GO.load(Relaxed));
    row.u64("sown_bu_paid", PAID.load(Relaxed));
    row.u64("sown_bu_missing", MISSING.load(Relaxed));
    row.u64("sown_bu_apart", APART.load(Relaxed));
    row.u64("sown_bu_passed", PASSED.load(Relaxed));
    row.u64("sown_bu_taken_up", TAKEN_UP.load(Relaxed));
    row.u64("sown_bu_next", NEXT_WAITS.load(Relaxed));
    row.u64("sown_bu_full", FULL.load(Relaxed));
}
