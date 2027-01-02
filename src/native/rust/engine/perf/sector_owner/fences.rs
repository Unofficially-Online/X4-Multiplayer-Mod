//! THE FENCE OF A BAY, THE COCKPIT OF THE SHIP IN IT AND THE DOORS OF A DOCK stand the same on every PC when the books of the
//! docks are closed (`books::close`).
//! X4 moves them as ships come and go: a bay's fence and the ship's cockpit open when it has landed and shut when it leaves, a
//! lift brings a ship up from the storage, a door opens for whoever flies through it. When such a motion is over X4 does
//! something: behind a fence and a cockpit it has the paths made anew by which people walk there, and a lift or a door goes on
//! to what comes next.
//! While a sector has an owner only his PC moves them. The others are told the ships and the docks, and no such motion. So at
//! the hand-over a fence stood open here and shut there, and a motion went on or somebody waited for one on one PC alone. X4
//! begins no motion to where a part stands already, and whoever waits for that one waits for good.
//! MEASURED (kits 0527 to 0533): in gate30-ap-c, gate27-ap-c and gate27-ep the paths at a station in a sector that was
//! everybody's were made anew on one PC alone, or in other steps, 513, 515 and 32 steps behind its opening. READING: X4 has
//! them made so behind the motion of a fence or of a cockpit. That one of these made a game part is not shown. So in the one
//! step in which every PC closes the books each motion there is over, and each part stands where X4's own motion ends for what
//! is in the dock then: the fence open around a ship, else shut, the lift up, a ship's cockpit open in such a bay, else shut
//! (as X4 says where it makes one, 0x7dd930), a door as X4 itself says (0x4154f0). What a motion ends in is done, but for the
//! paths: a PC on which a fence stood otherwise, or moved, asks for them once. It is asked before the opening, and the opening
//! waits for what only one PC has asked for (`plans`). A ship that crosses a border may come where nothing waits: there every
//! PC asks for the bays people walk in, needed or not. What that costs is not measured.
//! IN THE STEP OF THE OPENING ITSELF nobody waits either: the books are closed once more, for what moved since the hand-over.
//! MEASURED (kits 0545 and 0546, docks45-own1-ways and docks46-own1-ways): there one more part stood otherwise on the PC whose
//! player had been near, and this PC alone had the paths of a docked ship made anew. READING: its cockpit, which X4 makes only
//! near a player. X4 makes one plan at a time, so each plan behind it came 16 steps later here, and the scripts heard in another
//! step that a room's places are ready (event_npc_slots_validated). So in that step every PC asks for whatever stands open. In 26
//! games in step that number was the same on both PCs at every opening: mostly 0 to 8, 46 at most, of up to 1,588 bays.
//! Left out: a dock with a landing or a start that goes on (`granted`), one a ship is built in, the way into a storage, and the
//! fence around a ship in a bay where X4 opens none.
//! A LAUNCH TUBE has neither a fence nor a lift, but two leaves and a row of lights of its own, which X4's files give no mark of
//! a door, and it hangs on the ship itself, so it is in no container's tree of doors. READING: X4 opens it when it gives it to a
//! ship or drone (0x53d530), and says that it is to shut up to some seconds behind the moment that one lets go of it (0x53da90).
//! What is said of a bay for later is taken away here (`hush`), on the PC that had it, and with that the word that shuts a tube:
//! it stood open there for good, and a tube given on the owner's PC alone stood otherwise, too. MEASURED (crowd101-0562 and
//! crowd174-0564, kits 0562 and 0564, both logs): the two leaves of a tube of a large mining ship, 53754 on 53737, were the only
//! parts unlike of some 500 bodies around the opening of 4fa79: shut on player 1's PC and, by the number of its states, open on
//! the other from the hand-over on. How hard the ship is to turn was unlike with them (`sown_ie_sum`): a hit turns it otherwise.
//! So a tube stands open around whoever lies in it, else shut. A bay is one if nobody walks there and it has no lift, as X4 has it
//! where something docks (0x540530).
//! `sown_fc_bays`, `_ships` and `_doors`, those that were settled, and `_open`, those of all that stand open, are the same on
//! every PC.
//! Each PC's own: `_waited`, who waited here for a motion; `_moved`, parts that stood otherwise here; `_paths`, paths asked
//! for. Where one is above 0 on one PC alone this was needed. `_crossed`, paths every PC asked for at a border, is the same on
//! all, and so is `_opened`, those asked for in the step of an opening: above 0 it says that this stands. `_stuck` must be 0.
//! Not covered: a part that stands shut in the step of the opening and stood otherwise here. This PC asks for its paths alone
//! and nobody waits (`_alone`, 0 is wanted). And the paths in a ship that lies in no such bay and crosses a border, where its
//! cockpit stood open on some PCs. While a resync hands all sectors over at once nobody asks: a session whose host calls that off
//! goes on with the paths each PC has. And the lights of a bay that say whether it is given to somebody and whether they may come:
//! nothing strikes them.
//! A HATCH HAS TWO LEAVES. X4 begins the motion of all parts with a mark by one event, and looks up the first of them alone to know
//! where they are (0x755a90, READING). Only that one was settled here: the others stood as this PC had them, and with the event
//! gone for good. MEASURED (aim190-guns-0567, both logs, every part in every step): player 2 had let laser towers out of a small
//! freighter just before the hand-over in 2,119. The right leaf of its hatch was shut on both PCs from then on, the left one stood
//! open on that player's PC, and as the hatch opened anew in 2,320 the left one moved on the other PC alone. That made
//! `sown_po_shapes` unlike to the end. MEASURED (the 2,055 files of X4 that say what a thing is made of): 24 kinds of ships have
//! such a hatch with two solid leaves, 62 have two to five solid parts that open with the cockpit, and three bays a fence of two.
//! So all parts with those states go where the first one goes. `sown_fc_leaves`: how many more than the first that were, and
//! `sown_fc_leaves_moved`, in `PERF_SINCE`: those that stood otherwise here, above 0 says that this was needed. Each PC's own.
//! Not covered: the other parts of a lift, which have no mark in X4's files: whether they go with it is not known. And a hatch that
//! still moves when its sector is handed over ends its motion at once, also before the eyes of a player on that ship.
//! `sown_fc_tubes`: moving parts of tubes that were settled, as many as this PC has made, and `sown_fc_tubes_moved`: those that
//! stood otherwise here: above 0 on one PC alone says that this was needed. Both are each PC's own.
//! WHAT A PART WAS TO GO ON TO IS TAKEN BACK. A state that nothing has to call for names the one behind it: a motion its end, and an
//! open cockpit itself. X4 takes that name away before it puts a part into a state (slot 6 of a unit), and a state that waits for a
//! call, as all that are shut do, names none. Here a part went into its state by X4's inner call alone, so what was open or on its
//! way kept that name, and at its next look X4 opened it again. MEASURED (own1-0583 and rocks-0583, kit 0583, both logs): a
//! ship had left its dock with both players near, just before its sector was handed over or while that flew. From the
//! opening on its cockpit was open on the PC the sector was not of and shut on its owner's, in 6 of 6 and in 27 of 27 posings, to
//! the end of the game, and `sown_po_shapes` was unlike by it. In rocks-0583 that PC counted three ships' cockpits as standing
//! otherwise at each of three closings, always the same number: what was shut there had opened in between.
//! `sown_fc_nexts`, each PC's own: so often a part was to go on to something else than what it was put into. Above 0 on one PC
//! alone says that this was needed.
use core::ffi::CStr;
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use x4::data::{component, container, event_system, memory, thread_state};
use x4::facts::Slot;
use x4::{Address, Row, image, mem, registry, tls};

use super::berths::function;
use super::books::{self, of_class};
use super::{local, loops, pending};

/// What moves an object's part with a tag: the object, the tag. Null: it has no such part.
type FindFn = extern "C" fn(Address, Address) -> Address;
/// A part's unit goes into a state: the unit, the state, not 0: from its beginning and from now on.
type EnterFn = extern "C" fn(Address, Address, u8);
/// Somebody hears nothing of an object any longer: the object, who.
type DeafFn = extern "C" fn(Address, Address);
/// Who hears an event of a kind of an object: the object, the kind, not 0: make room for them. Null: nobody.
type HearersFn = extern "C" fn(Address, u32, u8) -> Address;
/// A door is to be open: nothing X4 reads, the door's docks.
type WantsFn = extern "C" fn(Address, Address) -> u8;
/// What a bay's kind has: its macro.
type KindFn = extern "C" fn(u64) -> Address;
/// X4's allocator: bytes, three words nobody reads, the alignment.
type AllocateFn = extern "C" fn(usize, u64, u64, u64, u32) -> Address;
/// Somebody who waits for a fence: where, the bay, not 0: until it is open.
type WaitFn = extern "C" fn(Address, Address, u8) -> Address;
/// The motion somebody waited for is over: who. X4 throws them away behind it.
type OverFn = extern "C" fn(Address);
/// Somebody goes: who, not 0: with their memory.
type GoFn = extern "C" fn(Address, u32) -> Address;

/// See `FindFn`,
const FIND: u32 = 0x75_5a90;
/// `EnterFn`,
const ENTER: u32 = 0x116_a1f0;
/// `DeafFn`,
const DEAF: u32 = 0x99_9ef0;
/// `HearersFn`,
const HEARERS: u32 = 0x99_9ae0;
/// `WantsFn`,
const WANTS: u32 = 0x41_54f0;
/// `KindFn`,
const KIND: u32 = 0x7a_e3b0;
/// `WaitFn`,
const WAIT: u32 = 0x116_e5e0;
/// and the same for a cockpit: where, the ship, not 0: until it is open.
const WAIT_SHIP: u32 = 0x116_e130;
/// They with the SHA-256 of their first 16 bytes, the same on 9.00 and 634655.
const CALLED: [(u32, &CStr); 8] = [
    (FIND, c"e83d15388f5f71ff5c0995d50c753902e03e272b3240210e2708dff37d120657"),
    (ENTER, c"fb2f18c18cd5362a3495ba68975b47d1c32f4513327b56ccea732eb93d736651"),
    (DEAF, c"4333fb791fa10e3175c8b54d7a123e0e583991884e6a03c85dcfe3daa652a56e"),
    (HEARERS, c"6959b162e68769abd556aa823a7192284a6e2331b82e02b21314de5dc8ca5cc4"),
    (WANTS, c"649969eb663547dc7e8b0daadf654b93086451e9c26c95dc1ab3f2b9360bfcb0"),
    (KIND, c"0d3b6ebcddbf4e7f253db52bef0537c042cc4bcc9183713a04e02b798b646730"),
    (WAIT, c"cc42c0bc351fedeea108f928801f827376f07b4839781d742e1666b043fdbed9"),
    (WAIT_SHIP, c"cc42c0bc351fedeea108f928801f827376f07b4839781d742e1666b043fdbed9"),
];
/// `GoFn` in the class of who waits for a motion,
const GO: Slot = Slot(0);
/// and `OverFn`.
pub(super) const OVER: Slot = Slot(569);

/// X4's instructions that name the tag of a door (0x395ca5c), of a bay's fence (0x395ca60) and of its lift (0x395ca64), and of a
/// ship's cockpit (0x395ca54). Its own code says where they are: our tables of the other builds do not have these places.
const TAGS: [u32; 4] = [0x41_a6cf, 0x53_d14d, 0x41_8762, 0x54_1af2];
/// The first bytes of each: rdx is the place so many bytes behind the instruction.
const NAMES: [u8; 3] = [0x48, 0x8d, 0x15];
/// Bytes of such an instruction, the last four are the distance.
const NAMES_SIZE: usize = 7;
/// Of `TAGS`: a door's,
const DOOR: usize = 0;
/// a fence's,
const FENCE: usize = 1;
/// a lift's
const LIFT: usize = 2;
/// and a cockpit's.
const COCKPIT: usize = 3;
/// The classes of those who wait for one of these motions: for a fence, a door, a ship that goes down, one that comes up and a
/// cockpit.
const WAITERS: [u32; 5] = [0x2c7_a628, 0x2c7_ca08, 0x2c7_dbe8, 0x2c7_edd0, 0x2c7_8290];
/// The class of a unit with states.
const UNIT_CLASS: u32 = 0x2c8_0090;

/// X4's number of a state: a hash of its name.
pub(super) const fn state(name: &[u8]) -> u64 {
    let (mut hash, mut at) = (0x811c_9dc5_u64, 0);
    while at < name.len() {
        hash = hash.wrapping_mul(0x100_0193) ^ name[at] as u64;
        at += 1;
    }
    hash
}
/// Where a fence stands around a ship,
const FENCE_OPEN: u64 = state(b"dockingbay_fence_open");
/// and without one.
const FENCE_SHUT: u64 = state(b"dockingbay_fence_closed");
/// A lift that is up and does nothing.
const LIFT_RESTS: u64 = state(b"dockingbay_idle");
/// A door that is open,
const DOOR_OPEN: u64 = state(b"dockingbay_open");
/// and one that is shut.
const DOOR_SHUT: u64 = state(b"dockingbay_closed");
/// A cockpit that is open,
const COCKPIT_OPEN: u64 = state(b"cockpit_open");
/// and one that is shut.
const COCKPIT_SHUT: u64 = state(b"cockpit_closed");

/// All parts of a kind of `TAGS` have this state, and no others: they move together. None: only the first one is known.
const ALL_HAVE: [Option<u64>; 4] = [Some(DOOR_SHUT), Some(FENCE_SHUT), None, Some(COCKPIT_SHUT)];

/// What moves a part: the time its first stage begins,
pub(super) const BEGINS: usize = 8;
/// its stages, or where they are (`IN_PLACE`),
pub(super) const STAGES: usize = 0x10;
/// for how many there is room,
pub(super) const ROOM: usize = 0x30;
/// and how many there are,
pub(super) const COUNT: usize = 0x38;
/// the time X4 looked at it last, -1: never,
pub(super) const LOOKED: usize = 0x68;
/// and its unit.
pub(super) const UNIT: usize = 0x50;
/// See `ROOM`.
pub(super) const IN_PLACE: u64 = 4;
/// A stage: how long it lasts, in seconds (f32).
pub(super) const LASTS: usize = 0xa0;
/// A unit: what it hears events as,
const EAR: usize = 0x10;
/// its state,
pub(super) const NOW: usize = 0x28;
/// the one it goes on to by itself,
pub(super) const NEXT: usize = 0x30;
/// where all its states are, from here to there,
pub(super) const STATES: usize = 0x38;
/// and who waits for one, from here
pub(super) const FIRST: usize = 0x40;
/// to there.
pub(super) const END: usize = 0x48;
/// States of a unit, stages of a motion and people who wait, at most.
const MOST: usize = 256;

/// Who hears a kind of event: from here
const HEARERS_FIRST: usize = 8;
/// to there.
const HEARERS_END: usize = 0x10;
/// A motion is over: X4's kind of the event,
const TICKS: u32 = 0x13;
/// and of the one that begins a motion.
pub(super) const MOVES: i32 = 0x1fc;
/// Bytes of somebody who waits for a fence or a cockpit.
const WAITER: usize = 0x28;

/// A bay: its macro,
const MACRO: usize = 0x60;
/// and in what it has (`KindFn`): people walk to the ship in it, so its fence opens (u8).
const WALKED: usize = 0x3e2;
/// A dock that is out of use (`books::STATE`): X4 has no cockpit open in one.
const NO_USE: u32 = 6;

/// In a container's tree of doors: the first one,
const DOORS_FIRST: usize = 0x20;
/// and how many there are.
const DOORS_COUNT: usize = 0x28;
/// A door in it: its runtime ID,
const DOOR_ID: usize = 0x20;
/// its docks,
const DOOR_DOCKS: usize = 0x28;
/// the time until which it stays open, -1: none,
const DOOR_UNTIL: usize = 0x58;
/// and what it does: 1 opens, 2 is open, 3 shuts, 4 is shut.
const DOOR_DOES: usize = 0x60;
/// See `DOOR_DOES`.
const IS_OPEN: u32 = 2;
/// See `DOOR_DOES`.
const IS_SHUT: u32 = 4;
/// Doors of one container, at most.
const DOORS_MOST: u64 = 1024;

/// Bays that were settled, on every PC the same,
static BAYS: AtomicU64 = AtomicU64::new(0);
/// ships with a cockpit that opens,
static SHIPS: AtomicU64 = AtomicU64::new(0);
/// doors, too,
static DOORS: AtomicU64 = AtomicU64::new(0);
/// and those of all that stand open.
static OPEN: AtomicU64 = AtomicU64::new(0);
/// Who waited for a motion here: each PC's own number, and so the next two.
static WAITED: AtomicU64 = AtomicU64::new(0);
/// Parts that stood otherwise here.
static MOVED: AtomicU64 = AtomicU64::new(0);
/// Paths asked for.
static PATHS: AtomicU64 = AtomicU64::new(0);
/// Paths every PC asked for at a border,
static CROSSED: AtomicU64 = AtomicU64::new(0);
/// and in the step of an opening.
static OPENED: AtomicU64 = AtomicU64::new(0);
/// Paths this PC alone asked for in the step of an opening.
static ALONE: AtomicU64 = AtomicU64::new(0);
/// Somebody was still there when they had gone: none is expected.
static STUCK: AtomicU64 = AtomicU64::new(0);
/// Moving parts of launch tubes that were settled here,
static TUBES: AtomicU64 = AtomicU64::new(0);
/// and those that stood otherwise.
static TUBES_MOVED: AtomicU64 = AtomicU64::new(0);
/// Parts that go with the first one of their kind and were settled with it here,
static LEAVES: AtomicU64 = AtomicU64::new(0);
/// and those that stood otherwise.
static LEAVES_MOVED: AtomicU64 = AtomicU64::new(0);
/// Parts that were to go on to something else.
static NEXTS: AtomicU64 = AtomicU64::new(0);

/// What the instruction at `code` names; None: it is not one of that kind.
pub(super) fn named_at(code: Address) -> Option<Address> {
    let its = code.read::<[u8; NAMES_SIZE]>().filter(|its| its.starts_with(&NAMES))?;
    let far = i32::from_le_bytes([its[3], its[4], its[5], its[6]]);
    Some(Address::new((code.value() + NAMES_SIZE).wrapping_add_signed(far as isize)))
}

/// X4's functions and instructions are the known ones. Nothing is written into X4.
pub(super) fn prepared() -> bool {
    let is_known = |&(rva, digest): &(u32, &CStr)| {
        image::mapped(rva) && mem::hash_ok_at(image::address(rva).as_c().cast_const(), 16, digest)
    };
    let names = |&rva: &u32| image::mapped(rva) && named_at(image::address(rva)).is_some();
    CALLED.iter().all(is_known) && TAGS.iter().all(names)
}

/// Another session begins.
pub(super) fn forget() {
    [&BAYS, &SHIPS, &DOORS, &OPEN, &WAITED, &MOVED, &PATHS, &CROSSED, &OPENED, &ALONE, &STUCK]
        .into_iter()
        .chain([&TUBES, &TUBES_MOVED, &LEAVES, &LEAVES_MOVED, &NEXTS])
        .for_each(|counter| counter.store(0, Relaxed));
}

/// The numbers at `from` and behind it, up to the one `to` names.
fn between(own: Address, from: usize, to: usize) -> impl Iterator<Item = Address> {
    let (from, to) = (own.offset(from).load_plain::<usize>(), own.offset(to).load_plain::<usize>());
    let count = (to.saturating_sub(from) / size_of::<usize>()).min(MOST);
    (0..count).map(move |at| Address::new(from + at * size_of::<usize>()).load_plain::<Address>())
}

/// The state of `unit` with the number `number`; None: it has no such one.
pub(super) fn state_of(unit: Address, number: u64) -> Option<Address> {
    let all = unit.offset(STATES).load_plain::<Address>();
    if all.is_null() {
        return None;
    }
    between(all, 0, size_of::<usize>()).find(|own| !own.is_null() && own.load_plain::<u64>() == number)
}

/// Everybody who waits for a state of `unit` goes by `go`. How many.
pub(super) fn all_go(unit: Address, mut go: impl FnMut(Address)) -> u64 {
    let mut count = 0;
    while count < MOST as u64 {
        let (first, end) = (unit.offset(FIRST).load_plain::<usize>(), unit.offset(END).load_plain::<usize>());
        if end <= first {
            break;
        }
        let last = end - size_of::<usize>();
        unit.offset(END).store_plain::<usize>(last);
        go(Address::new(last).load_plain::<Address>());
        count += 1;
    }
    count
}

/// Of those who wait for a state of `unit` the ones that are `meant` go by `go`, the last one first, and the others stay in their
/// order. How many.
pub(super) fn some_go(unit: Address, meant: impl Fn(Address) -> bool, mut go: impl FnMut(Address)) -> u64 {
    let word = size_of::<usize>();
    let place = |at: usize| Address::new(unit.offset(FIRST).load_plain::<usize>() + at * word);
    let room = [FIRST, END].map(|at| unit.offset(at).load_plain::<usize>());
    let mut count = 0;
    for at in (0..(room[1].saturating_sub(room[0]) / word).min(MOST)).rev() {
        let own = place(at).load_plain::<Address>();
        if own.is_null() || !meant(own) {
            continue;
        }
        let end = unit.offset(END).load_plain::<usize>();
        let behind = (end - place(at).value()) / word - 1;
        (at..at + behind).for_each(|at| place(at).store_plain(place(at + 1).load_plain::<Address>()));
        unit.offset(END).store_plain::<usize>(end - word);
        go(own);
        count += 1;
    }
    count
}

/// What `sequence` does is over at `now`: its stages began so long ago that all of them have passed.
pub(super) fn is_over(sequence: Address, now: f64) {
    let count = sequence.offset(COUNT).load_plain::<u64>().min(MOST as u64) as usize;
    let stages = sequence.offset(STAGES);
    let stages = if sequence.offset(ROOM).load_plain::<u64>() == IN_PLACE {
        stages
    } else {
        stages.load_plain::<Address>()
    };
    let lasts = |at: usize| {
        let stage = stages.offset(at * size_of::<usize>()).load_plain::<Address>();
        f64::from(stage.offset(LASTS).load_plain::<f32>())
    };
    let lasts = (0..count).map(lasts).sum::<f64>();
    if sequence.offset(BEGINS).load_plain::<f64>() + lasts > now {
        // A second more: what is taken away and added again need not be the same number.
        sequence.offset(BEGINS).store_plain::<f64>(now - lasts - 1.0);
        sequence.offset(LOOKED).store_plain::<f64>(-1.0);
    }
}

/// `unit` stands in `state` and goes nowhere from there by itself.
pub(super) fn stands(unit: Address, state: Address) -> bool {
    unit.offset(NOW).load_plain::<Address>() == state && unit.offset(NEXT).load_plain::<Address>().is_null()
}

/// Somebody who waited is thrown away, as X4 does it.
pub(super) fn goes(waiter: Address) {
    if !waiter.is_null() {
        of_class::<GoFn>(waiter, GO)(waiter, 1);
    }
}

/// Somebody who waited hears that the motion is over, as X4 tells it, and is thrown away behind it.
pub(super) fn ends(waiter: Address) {
    of_class::<OverFn>(waiter, OVER)(waiter);
}

/// `waiter` hears nothing of `object` any longer. False: it still does.
pub(super) fn is_deaf(object: Address, waiter: Address) -> bool {
    function::<DeafFn>(DEAF)(object, waiter);
    !hearers(object).any(|own| own == waiter)
}

/// If nobody waits for the end of a motion of `object`, none is told any more.
pub(super) fn hears_no_end(object: Address) {
    if hearers(object).next().is_none() {
        books::cancel(object, &[TICKS as i32]);
    }
}

/// Those who hear that a motion of `object` is over.
pub(super) fn hearers(object: Address) -> impl Iterator<Item = Address> {
    event_system::function::FLUSH_COMMAND_QUEUE.as_c_fn::<extern "C" fn()>()();
    let all = function::<HearersFn>(HEARERS)(object, TICKS, 0);
    let all = (!all.is_null()).then(|| between(all, HEARERS_FIRST, HEARERS_END));
    all.into_iter().flatten().filter(|own| !own.is_null())
}

/// No motion of `object` begins or ends any more, and who waited for the end of one goes. How many.
fn hush(object: Address) -> u64 {
    let waits = |own: &Address| {
        let class = own.load_plain::<Address>();
        WAITERS.iter().any(|&rva| class == image::address(rva))
    };
    let mut count = 0;
    while let Some(waiter) = hearers(object).find(waits) {
        function::<DeafFn>(DEAF)(object, waiter);
        if count == MOST as u64 || hearers(object).any(|own| own == waiter) {
            STUCK.fetch_add(1, Relaxed); // it is still heard of, so it stays
            break;
        }
        goes(waiter);
        count += 1;
    }
    let others = hearers(object).next().is_some();
    books::cancel(object, if others { &[MOVES] } else { &[MOVES, TICKS as i32] });
    count
}

/// What `object` had to do with one of its parts.
#[derive(Clone, Copy, Default)]
struct Part {
    /// Who waited for it.
    waited: u64,
    /// It stood otherwise.
    moved: bool,
}

/// What moves the part of `object` with the tag `TAGS[tag]`, and its unit. None: it has no such part.
fn part_of(object: Address, tag: usize) -> Option<(Address, Address)> {
    let sequence = function::<FindFn>(FIND)(object, named_at(image::address(TAGS[tag]))?);
    let unit = (!sequence.is_null()).then(|| sequence.offset(UNIT).load_plain::<Address>())?;
    let is_known = !unit.is_null() && unit.load_plain::<Address>() == image::address(UNIT_CLASS);
    is_known.then_some((sequence, unit))
}

/// The part of `object` with the tag `TAGS[tag]` moves no longer, and stands in the state `number` (None: where it stood); and so
/// do all that go with it. What it had to do is said of the first one, by which X4 knows where they are.
fn settle(object: Address, tag: usize, number: Option<u64>, now: f64) -> Part {
    let Some((first, unit)) = part_of(object, tag) else {
        return Part::default();
    };
    let to = |unit| number.and_then(|number| state_of(unit, number));
    let mut own = put(object, first, unit, to(unit), now);
    for [sequence, unit] in with_it(object, image::address(UNIT_CLASS), first, ALL_HAVE[tag]) {
        let part = put(object, sequence, unit, to(unit), now);
        own.waited += part.waited;
        LEAVES.fetch_add(1, Relaxed);
        LEAVES_MOVED.fetch_add(part.moved.into(), Relaxed);
    }
    own
}

/// The parts of `object` that go with the one `first` moves: all others with the state `all_have`. What moves each, and its unit.
pub(super) fn with_it(
    object: Address,
    class: Address,
    first: Address,
    all_have: Option<u64>,
) -> impl Iterator<Item = [Address; 2]> {
    let all = all_have.into_iter().flat_map(move |number| parts_with(object, class, number));
    all.filter(move |own| own[0] != first).map(|[sequence, unit, _]| [sequence, unit])
}

/// `unit`, about to be put into the state `to`, goes on to nothing from where it was, as X4 has it. True: it was to go
/// somewhere else.
pub(super) fn goes_nowhere(unit: Address, to: Address) -> bool {
    let next = unit.offset(NEXT).load_plain::<Address>();
    unit.offset(NEXT).store_plain(Address::NULL);
    !next.is_null() && next != to
}

/// What `sequence` moves of `object` moves no longer, and its `unit` stands in `state` (None: where it stood).
fn put(object: Address, sequence: Address, unit: Address, state: Option<Address>, now: f64) -> Part {
    let waited = all_go(unit, goes);
    let state = state.filter(|&state| !stands(unit, state));
    if let Some(state) = state {
        NEXTS.fetch_add(goes_nowhere(unit, state).into(), Relaxed);
        function::<DeafFn>(DEAF)(object, unit.offset(EAR));
        function::<EnterFn>(ENTER)(unit, state, 1);
    }
    is_over(sequence, now);
    Part { waited, moved: state.is_some() }
}

/// Each part of `object` with a state `number`: what moves it, its unit and that state. `class`: that of units with states.
pub(super) fn parts_with(object: Address, class: Address, number: u64) -> impl Iterator<Item = [Address; 3]> {
    let all = loops::units(object, class);
    all.filter_map(move |(_, unit, sequence)| Some([sequence, unit, state_of(unit, number)?]))
}

/// The launch tube `tube` moves no longer: it stands open around a ship or drone (`has_ship`), else it is shut.
fn settle_tube(tube: Address, has_ship: bool, now: f64) {
    let number = if has_ship { DOOR_OPEN } else { DOOR_SHUT };
    for [sequence, unit, state] in parts_with(tube, image::address(UNIT_CLASS), number) {
        let part = put(tube, sequence, unit, Some(state), now);
        WAITED.fetch_add(part.waited, Relaxed);
        TUBES.fetch_add(1, Relaxed);
        TUBES_MOVED.fetch_add(part.moved.into(), Relaxed);
    }
}

/// What the parts of an object had to do is counted.
fn note(waited: u64, parts: &[Part]) {
    WAITED.fetch_add(waited + parts.iter().map(|own| own.waited).sum::<u64>(), Relaxed);
    MOVED.fetch_add(parts.iter().filter(|own| own.moved).count() as u64, Relaxed);
}

/// X4 makes the paths around the fence of a bay `at` (`wait`: `WAIT`) or in a ship and its dock (`WAIT_SHIP`) anew, as it does
/// behind a motion of the fence or the cockpit.
fn ask_for_paths(wait: u32, at: Address, is_open: bool, asked: &AtomicU64) {
    let own = memory::function::ALLOCATE.as_c_fn::<AllocateFn>()(WAITER, 0, 0, 0, 16);
    if own.is_null() {
        return;
    }
    function::<WaitFn>(wait)(own, at, u8::from(is_open));
    of_class::<OverFn>(own, OVER)(own);
    asked.fetch_add(1, Relaxed);
}

/// The time of the game.
pub(super) fn now() -> f64 {
    tls::block_load(thread_state::GAME_TIME).unwrap_or(0.0)
}

/// People walk to the ship in `bay`.
pub(super) fn is_walked(bay: Address) -> bool {
    let its = function::<KindFn>(KIND)(bay.offset(MACRO).load_plain::<u64>());
    !its.is_null() && its.offset(WALKED).load_plain::<u8>() != 0
}

/// When the books are closed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum When {
    /// Before the opening, which waits for what one PC alone asks for (`plans`).
    Before,
    /// In the step of the opening: nobody waits any more.
    Opens,
    /// A ship is at a border: nobody waits there.
    Crosses,
    /// All sectors are handed over at once, for a resync, whose world is loaded anew. X4's plans have room for 256 that wait, and
    /// a docked ship asks for two: what finds no room would be made in an order of each PC's own.
    Hurries,
}

impl When {
    /// As it is while a resync `hurries`, which is the same on every PC.
    pub(super) fn or_hurries(self, hurries: bool) -> Self {
        if hurries && self != Self::Crosses { Self::Hurries } else { self }
    }
}

/// Who has X4 make paths anew.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Asks {
    Nobody,
    /// Every PC, in the same step: whoever waits has a number all PCs count.
    Everybody,
    /// This PC, for itself (`local::by_some`).
    Here,
}

/// `is_walked`: people walk there; `is_open`: and it stands open now, which is the same on every PC; `has_moved`: a part moved
/// or stood otherwise HERE, which says nothing of the other PCs.
pub(super) fn who_asks(when: When, is_walked: bool, is_open: bool, has_moved: bool) -> Asks {
    match when {
        When::Crosses if is_walked => Asks::Everybody,
        When::Opens if is_open => Asks::Everybody,
        When::Before | When::Opens if has_moved => Asks::Here,
        When::Before | When::Opens | When::Crosses | When::Hurries => Asks::Nobody,
    }
}

/// X4 makes the paths at `at` anew if `asks` says so (see `ask_for_paths`).
fn ask(asks: Asks, when: When, wait: u32, at: Address, is_open: bool) {
    match asks {
        Asks::Everybody => {
            let asked = if when == When::Opens { &OPENED } else { &CROSSED };
            ask_for_paths(wait, at, is_open, asked);
        }
        Asks::Here => {
            ALONE.fetch_add(u64::from(when == When::Opens), Relaxed);
            local::by_some(|| ask_for_paths(wait, at, is_open, &PATHS));
        }
        Asks::Nobody => {}
    }
}

/// Every PC, in one step: `bay`, a dock at rest, moves nothing any more. `has_ship`: a ship lies in it.
pub(super) fn bay(bay: Address, has_ship: bool, when: When) {
    let is_walked = is_walked(bay);
    let fence = match (has_ship, is_walked) {
        (false, _) => Some(FENCE_SHUT),
        (true, true) => Some(FENCE_OPEN),
        (true, false) => None,
    };
    let (now, waited) = (now(), hush(bay));
    let parts = [settle(bay, FENCE, fence, now), settle(bay, LIFT, Some(LIFT_RESTS), now)];
    BAYS.fetch_add(1, Relaxed);
    OPEN.fetch_add(u64::from(has_ship && is_walked), Relaxed);
    note(waited, &parts);
    if !is_walked && part_of(bay, LIFT).is_none() {
        settle_tube(bay, has_ship, now);
    }
    let has_moved = parts[0].moved || waited + parts[0].waited > 0;
    ask(who_asks(when, is_walked, has_ship && is_walked, has_moved), when, WAIT, bay, has_ship);
}

/// Every PC, in the same step: the cockpit of `ship`, which lies in `dock` (None: in none), moves no longer.
pub(super) fn cockpit(ship: Address, dock: Option<Address>, when: When) {
    let is_open =
        dock.is_some_and(|dock| is_walked(dock) && dock.offset(books::STATE).load_plain::<u32>() != NO_USE);
    SHIPS.fetch_add(1, Relaxed);
    OPEN.fetch_add(u64::from(is_open), Relaxed);
    // X4 makes this part only near a player, so it may be here on this PC alone: whether every PC asks must not hang on it.
    let waited = if part_of(ship, COCKPIT).is_some() { hush(ship) } else { 0 };
    let part = settle(ship, COCKPIT, Some(if is_open { COCKPIT_OPEN } else { COCKPIT_SHUT }), now());
    note(waited, &[part]);
    let has_moved = part.moved || waited + part.waited > 0;
    ask(who_asks(when, is_open, is_open, has_moved), when, WAIT_SHIP, ship, is_open);
}

/// Every door of the live `container`, a node of its tree.
pub(super) fn each_door(container: Address, mut found: impl FnMut(Address)) {
    if container.offset(container::DOCK_DOORS_READY).load_plain::<u8>() == 0 {
        return;
    }
    let all = container.offset(container::DOCK_DOORS);
    let count = all.offset(DOORS_COUNT).load_plain::<u64>().min(DOORS_MOST);
    let mut node = all.offset(DOORS_FIRST).load_plain::<Address>();
    for _ in 0..count {
        if node.is_null() || node == all {
            return;
        }
        let next = pending::after(node);
        found(node);
        node = next;
    }
}

/// Every PC, in the same step: no door of `container` moves any more, and each stands as X4 says.
pub(super) fn doors(container: Address) {
    each_door(container, |node| {
        node.offset(DOOR_UNTIL).store_plain::<f64>(-1.0);
        let is_open = function::<WantsFn>(WANTS)(Address::NULL, node.offset(DOOR_DOCKS)) != 0;
        let door = registry::find(node.offset(DOOR_ID).load_plain::<u64>()).map(Address::of);
        let does = node.offset(DOOR_DOES);
        let (now, state) = (now(), if is_open { DOOR_OPEN } else { DOOR_SHUT });
        let stood = does.load_plain::<u32>() == if is_open { IS_OPEN } else { IS_SHUT };
        if let Some(door) = door {
            let waited = hush(door);
            let part = settle(door, DOOR, Some(state), now);
            note(waited, &[Part { moved: part.moved || !stood, ..part }]);
        }
        does.store_plain::<u32>(if is_open { IS_OPEN } else { IS_SHUT });
        DOORS.fetch_add(1, Relaxed);
        OPEN.fetch_add(u64::from(is_open), Relaxed);
    });
}

/// The part of the row.
pub(super) fn fields(row: &mut Row<'_>) {
    row.u64("sown_fc_bays", BAYS.load(Relaxed));
    row.u64("sown_fc_ships", SHIPS.load(Relaxed));
    row.u64("sown_fc_doors", DOORS.load(Relaxed));
    row.u64("sown_fc_open", OPEN.load(Relaxed));
    row.u64("sown_fc_waited", WAITED.load(Relaxed));
    row.u64("sown_fc_moved", MOVED.load(Relaxed));
    row.u64("sown_fc_paths", PATHS.load(Relaxed));
    row.u64("sown_fc_crossed", CROSSED.load(Relaxed));
    row.u64("sown_fc_opened", OPENED.load(Relaxed));
    row.u64("sown_fc_alone", ALONE.load(Relaxed));
    row.u64("sown_fc_stuck", STUCK.load(Relaxed));
}

/// The part of the `PERF_FRESH` row.
pub(super) fn fresh_fields(row: &mut Row<'_>) {
    row.u64("sown_fc_tubes", TUBES.load(Relaxed));
    row.u64("sown_fc_tubes_moved", TUBES_MOVED.load(Relaxed));
}

/// The part of the `PERF_SINCE` row.
pub(super) fn since_fields(row: &mut Row<'_>) {
    row.u64("sown_fc_leaves", LEAVES.load(Relaxed)).u64("sown_fc_leaves_moved", LEAVES_MOVED.load(Relaxed));
    row.u64("sown_fc_nexts", NEXTS.load(Relaxed));
}
