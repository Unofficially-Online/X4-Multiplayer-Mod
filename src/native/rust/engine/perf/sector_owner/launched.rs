//! A DRONE THAT A SHIP SENDS OUT: to fight, to carry, to mine.
//! X4 makes a new ship for it, in the small bay of the one that sends it. In an owned sector the script that asks for it
//! runs on the owner's PC alone, so there alone the drone was. No turn makes a ship: when the sector was handed over one PC
//! had the drone and the others had none, and from its first shot on the worlds parted.
//! X4 does it at once where the script asks, and nothing waits, for the script's next lines are about the new drone. When
//! that has a name, which is at the end of the step, the owner tells the ship, the drone's name and code, its macro, whom
//! it follows and as what (`records::LAUNCHED`). In the record's step every other PC has X4 make the same drone in the same
//! ship: with the owner's name for it and for all its parts (`world_created::adopt`), the same random word, one more of the
//! ship's drones out, and the same leader. Nobody's scripts hear of that: the owner's have.
//! Where it flies, what it is told to do and what it has loaded the owner tells as of every ship. It comes home or dies by
//! the record of a death, which is behind this one: so it is there by then on every PC, and X4 itself takes one off the
//! drones that are out, or off all of them. Until a record has told a drone the others do not have it (`has_told`).
//! Its number is of each PC's own list, so where its sector changes hands, and in a ship that crosses, it goes by its key
//! (`leave::key_with_drones`), and its pilot begins anew like every other one: he flies home (`sown_tr_drones`).
//! A drone that is over before its owner could tell it was never there for the others. When its ship is about to die then
//! the drone ends at once: it can not come out of a ship that is gone.
//! A laser tower and the drone that calls for help come here, too, but every PC does those in the step of a record
//! (`laid_out`, `doings`), and what a script does that all PCs run is everybody's.
//! Not covered: whoever sits in the drone may have another name code on each PC. And a drone starts from the bay that is
//! free on each PC, until the sector's next turn says where it is.
use core::ffi::CStr;
use core::ptr;
use core::sync::atomic::{AtomicU64, AtomicUsize, Ordering::Relaxed};

use x4::c::Opaque;
use x4::data::assignment_table::proposed as table;
use x4::data::controllable::proposed::function as asks;
use x4::data::{component, ship, thread_state};
use x4::{Address, Cell, Row, gate, guard, image, lockstep, mem, registry, tls};

use super::commands::{Runs, tells};
use super::events::count;
use super::lacks::{self, Did};
use super::records::{self, Numbers};
use super::trade::sites::{Site, original};
use super::{Decides, ahead, decides, doings, hauls, known, leaders, leave, local, lone, stores, told};
use crate::determinism::attention::view_points;
use crate::determinism::creation::world_created;
use crate::players::factions::faction_present;

/// X4 makes a drone in a ship: the ship, where to put the drone, its macro. The second one; NULL in it: there is no bay.
pub(super) type LaunchFn = extern "C" fn(Address, Address, Address) -> Address;
/// X4 looks for the group of a leader for an assignment, and gives it a free one: the leader, the assignment, which may be
/// NULL. The group's number, -1: there is none.
type GroupFn = extern "C" fn(Address, Address) -> i32;
/// A ship follows a leader: the ship, the leader, the number of the group, whether both hear of it.
type JoinFn = extern "C" fn(Address, Address, i32, u8) -> u8;

/// See `GroupFn`, with the SHA-256 of its first 16 bytes.
const GROUP: (u32, &CStr) = (0x46_12c0, c"2de160289e5b15643147a30ceab7602875e5a8ad062d82309f6170d5db95d1b5");
/// Where a ship's functions have `JoinFn`.
const JOINS: usize = 0x21c8;

/// Drones sent out that are not told yet, at most.
const ROOM: usize = 256;
/// Drones told that no turn may have told yet.
const KNOWN: usize = 512;
/// Records that must have room left for others.
const SPARE: usize = 256;
/// Steps until a new object has its name: the next one's message comes behind it.
const NAMED_IN: u64 = 2;
/// Above these bits of its step: the how many-eth drone it was in that step.
const NTH: u32 = 32;
/// Letters of a ship's code,
const CODE: usize = 7;
/// where it says how many it has, and room for how many: up to `INLINE` they stand in it.
const CODE_LENGTH: usize = ship::proposed::OBJECT_CODE + 0x10;
/// See `CODE_LENGTH`.
const INLINE: usize = 0xf;
/// Why X4 ends what has been there long enough.
const TIME_UP: u64 = 0xe;
/// In the record of a death: only its owner may have had it.
const OWNERS: u64 = 2;
/// The random word's domain, "X4LDRONE".
const DOMAIN: u64 = 0x5834_4c44_524f_4e45;

/// A drone this PC's script has sent out.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Sent {
    /// Its runtime ID,
    drone: u64,
    /// and that of the ship it came from.
    ship: u64,
    /// The name of its macro.
    thing: u64,
    /// See `step_of`.
    step: u64,
}

/// Those that are not told yet: the first `COUNT`.
static SENT: [Cell<Sent>; ROOM] = [const { Cell::new(Sent { drone: 0, ship: 0, thing: 0, step: 0 }) }; ROOM];
/// See `SENT`.
static COUNT: AtomicUsize = AtomicUsize::new(0);
/// The names of those every PC has by a record, this PC's or another's, the latest ones.
static HAVE: Did<KNOWN> = Did::new();
/// What this PC has done.
static DID: Did<{ lacks::CHANGES }> = Did::new();
/// The last step a drone was sent out in, and how many.
static NOW: [AtomicU64; 2] = [const { AtomicU64::new(0) }; 2];

/// Drones this PC told.
static TOLD: AtomicU64 = AtomicU64::new(0);
/// Records done, the same on every PC;
static DONE: AtomicU64 = AtomicU64::new(0);
/// behind so many of them the drone is there, the same on every PC.
static THERE: AtomicU64 = AtomicU64::new(0);
/// Drones another PC told, which this PC takes for everybody's from then on.
static HEARD: AtomicU64 = AtomicU64::new(0);
/// Made of all records: the same on every PC.
static SUM: AtomicU64 = AtomicU64::new(0);
/// Records behind which the drone is not there: its ship is gone here, or X4 made none. None is expected.
static SHORT: AtomicU64 = AtomicU64::new(0);
/// Drones the owner itself had no more when its record came: the others lose them again. None is expected.
static GONE: AtomicU64 = AtomicU64::new(0);
/// Drones made here that another PC could not make. More than 0: out of step.
static MISSING: AtomicU64 = AtomicU64::new(0);
/// Drones made here that did not get the owner's name. None is expected.
static UNNAMED: AtomicU64 = AtomicU64::new(0);
/// Drones made here that do not follow whom the owner's follows. None is expected.
static UNLED: AtomicU64 = AtomicU64::new(0);
/// Ships that had none left here, and got one more.
static FILLED: AtomicU64 = AtomicU64::new(0);
/// Drones of this PC that were over before they were told,
static OVER: AtomicU64 = AtomicU64::new(0);
/// or whose ship was about to die: they ended.
static ORPHANS: AtomicU64 = AtomicU64::new(0);
/// Drones that stay this PC's alone: their ship or they have no name for the others, or there was no room. None is
/// expected.
static ALONE: AtomicU64 = AtomicU64::new(0);

/// Another session begins.
pub(super) fn forget() {
    COUNT.store(0, Relaxed);
    HAVE.clear();
    DID.clear();
    NOW.iter().chain([&SUM, &MISSING]).for_each(|own| own.store(0, Relaxed));
}

/// X4's functions are those we know.
pub(super) fn prepared() -> bool {
    image::mapped(GROUP.0) && mem::hash_ok_at(image::address(GROUP.0).as_c().cast_const(), 16, GROUP.1)
}

/// Drones another PC lacks.
pub(super) fn lost() -> u64 {
    MISSING.load(Relaxed)
}

/// The runtime ID of the live `object`.
fn runtime_of(object: Address) -> u64 {
    object.offset(component::RUNTIME_ID.offset).load_plain::<u64>()
}

/// The `nth` drone of step `tick`, from 0 on, as one number.
pub(super) fn step_of(tick: u64, nth: u64) -> u64 {
    nth << NTH | tick & ((1 << NTH) - 1)
}

/// The step in such a number.
pub(super) fn tick_of(step: u64) -> u64 {
    step & ((1 << NTH) - 1)
}

/// The random word a drone is made with, on every PC the same one: `step`, see `step_of`.
fn word_of(ship: u64, thing: u64, step: u64) -> u64 {
    lockstep::seed(DOMAIN, step, ship, thing, 0, 0)
}

/// `run` with the random word `word`; the one that was there is back afterwards.
pub(super) fn drawn(word: u64, run: impl FnOnce()) {
    let block = tls::x4_block();
    if block.is_null() {
        return run();
    }
    let at = block.offset(thread_state::RNG_STATE);
    let before = at.load_plain::<u64>();
    at.store_plain::<u64>(word);
    guard::finally(run, || at.store_plain::<u64>(before));
}

/// A script of this PC's sectors has `ship` send something out, which no other PC does.
fn is_owners(ship: Address) -> bool {
    super::requested()
        && gate::on_frame_thread()
        && gate::boot_phase() == 3
        && !doings::is_doing()
        && !leave::is_everybodys()
        && tells() == Runs::Here
        && decides(local::sector_key(ship.value())) == Decides::Here
}

/// X4 makes a drone for `ship`.
pub(super) extern "C" fn on_launch(ship: Address, to: Address, thing: Address) -> Address {
    let launch = original::<LaunchFn>(Site::Launch);
    if ship.is_null() || !is_owners(ship) {
        return launch(ship, to, thing);
    }
    let name = Some(thing).filter(|thing| !thing.is_null()).and_then(stores::name_of);
    let Some((own, name)) = leave::key_told(runtime_of(ship)).zip(name) else {
        count(&ALONE);
        return launch(ship, to, thing);
    };
    let step = next(gate::tick());
    drawn(word_of(own, name, step), || _ = launch(ship, to, thing));
    let drone = to.load_plain::<Address>();
    if !drone.is_null() {
        let at = COUNT.load(Relaxed);
        let Some(free) = SENT.get(at) else {
            count(&ALONE);
            return to;
        };
        free.set(Sent { drone: runtime_of(drone), ship: runtime_of(ship), thing: name, step });
        COUNT.store(at + 1, Relaxed);
    }
    to
}

/// One more in step `tick`: see `step_of`.
fn next(tick: u64) -> u64 {
    let [last, many] = &NOW;
    if last.swap(tick, Relaxed) != tick {
        many.store(0, Relaxed);
    }
    step_of(tick, many.fetch_add(1, Relaxed))
}

/// The object with the runtime ID `runtime` is a drone only this PC has until its record is done.
pub(super) fn is_new(runtime: u64) -> bool {
    SENT[..COUNT.load(Relaxed)].iter().any(|own| own.get().drone == runtime)
}

/// Every PC has the drone with the key `key`: this PC has told it, and what it tells now comes behind that, or it made the
/// drone in the step of another PC's record.
pub(super) fn has_told(key: u64) -> bool {
    HAVE.has(key, 0)
}

/// Every PC in the same step: a record has told the ship with the key `key`, so all PCs have it, whatever the next turn of its
/// sector says and when.
pub(super) fn all_have(key: u64) {
    if !HAVE.has(key, 0) {
        HAVE.add(key, 0);
    }
}

/// This PC tells the drones its scripts have sent out, as soon as they have names. It stands in front of all else it tells
/// in a step.
pub(super) fn tell(tick: u64) {
    let mut left = 0;
    for own in &SENT[..COUNT.load(Relaxed)] {
        let own = own.get();
        if !is_settled(&own, tick) {
            SENT[left].set(own);
            left += 1;
        }
    }
    COUNT.store(left, Relaxed);
}

/// The drone `own` is told, or nobody has to hear of it. False: once more in the next step.
fn is_settled(own: &Sent, tick: u64) -> bool {
    let Some(drone) = registry::find(own.drone).map(Address::of) else {
        count(&OVER);
        return true;
    };
    let Some((key, ship)) = leave::key_by_all(own.drone).zip(leave::key_told(own.ship)) else {
        let is_late = tick >= tick_of(own.step) + NAMED_IN;
        ALONE.fetch_add(is_late.into(), Relaxed);
        return is_late;
    };
    if leave::is_dying(key) {
        count(&OVER); // its death is told already, and nobody else will miss it
        return true;
    }
    if leave::is_dying(ship) {
        count(&ORPHANS);
        if let Some(now) = ahead::now() {
            lone::takes_away(drone, now);
        }
        return true;
    }
    if records::free() <= SPARE {
        return false;
    }
    let leader = leaders::leader_of(drone);
    let leader = if leader.is_null() { None } else { leave::key_told(runtime_of(leader)) };
    let role = asks::ASSIGNMENT_OF.as_c_fn::<leaders::RoleFn>()(drone);
    let (leader, role) = (leader.unwrap_or(0), leaders::name_of(role));
    let is_told =
        records::tell(records::LAUNCHED, &[ship, key, own.thing, leader, role, code_of(drone), 0, own.step]);
    if is_told {
        HAVE.add(key, 0);
        count(&TOLD);
    }
    is_told
}

/// The code of the live ship `drone` in one number; 0: it has none of `CODE` letters.
fn code_of(drone: Address) -> u64 {
    if !has_code(drone) {
        return 0;
    }
    let letters = drone.offset(ship::proposed::OBJECT_CODE).load_plain::<[u8; 8]>();
    u64::from_le_bytes(letters) & ((1 << (CODE * 8)) - 1)
}

/// The code of the live `drone`, or of another object, has `CODE` letters, which stand in it.
pub(super) fn has_code(drone: Address) -> bool {
    drone.offset(CODE_LENGTH).load_plain::<[usize; 2]>() == [CODE, INLINE]
}

/// Every PC: do the record of a drone that slot `slot` told.
pub(super) fn go(slot: u32, kind: u8, numbers: &Numbers) {
    let &[ship, key, thing, leader, role, code, _, step] = numbers;
    let what = lacks::what(slot, numbers);
    if lacks::is_lacking(numbers) {
        MISSING.fetch_add(u64::from(DID.has(what, step)), Relaxed);
        return;
    }
    count(&DONE);
    SUM.store(
        lockstep::seed(SUM.load(Relaxed) ^ DOMAIN, gate::tick(), ship ^ step, key, thing, leader),
        Relaxed,
    );
    let is_own = slot == view_points::local_slot_now();
    let there = leave::here(key);
    let drone = if is_own { there } else { there.or_else(|| make(numbers)) };
    let Some(drone) = drone else {
        if is_own {
            count(&GONE);
            records::tell(records::DEATH, &[key, 0, TIME_UP, gate::tick(), OWNERS, 0, 0, 0]);
        } else {
            count(&SHORT);
            lacks::tell(kind, (slot, numbers), false);
        }
        return;
    };
    DID.add(what, step);
    count(&THERE);
    // When the sector goes to this PC later, the drone is no stranger to it until its first turn there: MEASURED in
    // shipped50f-b, a drone of the step 4,021 was, 2,000 steps later: the first of six alarms that were told to nobody.
    if !HAVE.has(key, 0) {
        HAVE.add(key, 0);
        count(&HEARD);
    }
    if !is_own {
        if code != 0 && has_code(drone) {
            drone.offset(ship::proposed::OBJECT_CODE).store_plain::<[u8; 8]>(code.to_le_bytes());
        }
        let is_led = quietly(drone, || follow(drone, leader, role));
        UNLED.fetch_add(u64::from(!is_led), Relaxed);
    }
    told::lies_in(runtime_of(drone), ship);
    hauls::made(runtime_of(drone), local::sector_key(drone.value()), None);
}

/// `run` for the faction that has `whose`; the PC that owns the sector has done it already: no script here hears of it, and
/// what X4 makes has numbers of this PC's own.
pub(super) fn quietly<R: Default>(whose: Address, run: impl FnOnce() -> R) -> R {
    let is_players = faction_present::sim_enter(Opaque::of_value(whose.value()));
    let before = local::is_written();
    local::written(true);
    guard::finally(
        || known::by_itself(run),
        || {
            local::written(before);
            if is_players {
                faction_present::sim_leave();
            }
        },
    )
}

/// X4 makes the drone the record `numbers` tells, which gets its owner's names. None: the ship is not here, or has no bay.
fn make(numbers: &Numbers) -> Option<Address> {
    let &[own, key, thing, _, _, _, _, step] = numbers;
    let (ship, thing_here) = leave::here(own).zip(stores::macro_of(thing))?;
    let mut drone = Address::NULL;
    let to = Address::new(ptr::from_mut(&mut drone).expose_provenance());
    quietly(ship, || {
        drawn(word_of(own, thing, step), || _ = original::<LaunchFn>(Site::Launch)(ship, to, thing_here));
    });
    let drone = Some(to.load_plain::<Address>()).filter(|drone| !drone.is_null())?;
    if stores::goes_out(ship, thing_here) {
        count(&FILLED);
    }
    if !world_created::adopt(runtime_of(drone), key) {
        count(&UNNAMED);
    }
    Some(drone)
}

/// `drone` follows the ship with the key `leader`, 0: nobody, with the assignment of the name `role`, as X4 has it do when
/// it has made one. True: it does.
fn follow(drone: Address, leader: u64, role: u64) -> bool {
    if leader == 0 {
        return true;
    }
    let Some(leader) = leave::here(leader) else {
        return false;
    };
    let anchor = image::load_global(&table::global::INSTANCE).offset(table::TREE_ANCHOR as usize);
    let role = Some(role).filter(|&role| role != 0).and_then(|role| leaders::named(anchor, role));
    let group = image::address(GROUP.0).as_c_fn::<GroupFn>().expect("launched: X4's own function");
    let group = group(leader, role.unwrap_or(Address::NULL));
    let join = drone.load_plain::<Address>().offset(JOINS).load_plain::<Address>().as_c_fn::<JoinFn>();
    if let Some(join) = join.filter(|_| group >= 0) {
        join(drone, leader, group, 1);
    }
    leaders::leader_of(drone).value() == leader.value()
}

/// The part of the `PERF_NEAR` row.
pub(super) fn fields(row: &mut Row<'_>) {
    for (name, value) in [
        ("sown_sd_told", &TOLD),
        ("sown_sd_done", &DONE),
        ("sown_sd_there", &THERE),
        ("sown_sd_heard", &HEARD),
        ("sown_sd_short", &SHORT),
        ("sown_sd_gone", &GONE),
        ("sown_sd_missing", &MISSING),
        ("sown_sd_unnamed", &UNNAMED),
        ("sown_sd_unled", &UNLED),
        ("sown_sd_filled", &FILLED),
        ("sown_sd_over", &OVER),
        ("sown_sd_orphans", &ORPHANS),
        ("sown_sd_alone", &ALONE),
    ] {
        row.u64(name, value.load(Relaxed));
    }
    row.hex_u64("sown_sd_sum", SUM.load(Relaxed));
}
