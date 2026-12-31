//! WHERE A MISSILE FLIES THAT NOBODY GUIDES, AND WHAT STANDS NEAREST TO IT, for the log of a test (check=true). Nothing is done
//! about it.
//! MEASURED (floors420-0586, kit 0586, both logs and both rings of damages) why: a big ship shot four pairs of such missiles at
//! another ship, all of them made in the same steps under the same keys. One of the fourth pair burst at that ship in 6,271 on
//! PC 1 and took 780 of its shield; on PC 2 it flew past, until its time was up in 6,788. All that had hit the ship before was
//! alike to the time of each hit, and 32 steps later the step check found the ship turning otherwise. So the missile grazed it,
//! and something was otherwise that no line has: `guided` is about those with a pilot, and the step check has no missile.
//! READING: a missile looks along the way of its next quarter of a second (0x606940) by a ray that meets the first body of a ship,
//! never the second one with its doors and rooms (0xb52c0). So it was the missile's way, or that body, where it stands or
//! where its parts are.
//!
//! So every `EVERY` steps each such missile that has a body in a sector all PCs work out has a line: `m`, its key, the step,
//! and four letters each for its way (`way`: from where, when and how fast it was shot: the same for all its life), for where
//! its body is, for the parts of the first body of the ship that is nearest to it, and for where that one is; and behind them
//! that ship's key. The first line that is otherwise on a PC says which of the four it was, and the one before when it was
//! not yet. Right behind the shot the nearest ship is the one that shot it.
//! ONE THAT MET SOMETHING FLIES NO MORE: X4 holds it there with another, shorter mover (0x608020, READING), and its way is
//! `STANDS` from then on. MEASURED (floors449-0592, kit 0592): while the word was made of the memory behind that mover, the last
//! lines of five of 17 missiles were unlike, all five in the steps between the hit and the end, and nothing else about them was.
//! `sown_gz_lines`: the lines, and `sown_gz_sum`: one number of them all: both the same on every PC, or a missile is not.
//! `sown_gz_full`: missiles or ships there was no room for, goal 0. All three are 0 without check=true.
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use x4::data::{
    destructible, jolt_body, linear_velocity_controller, physics_record, positional,
    static_movement_controller,
};
use x4::{Address, Cell, Row, image, lockstep};

use super::events::count;
use super::onward::Pilot;
use super::put_back::{self, Place};
use super::{asks, guided, hangs, leave, local, missiles, pilot, poses, stepped};
use crate::perf::pipe_path;

/// The letter of the lines.
const LETTER: u8 = b'm';
/// From one look to the next, in steps: a missile that hits a ship flies some 50 to 60.
const EVERY: u64 = 4;
/// So many missiles have a line,
const MOST: usize = 64;
/// and so many ships are looked at.
const SHIPS: usize = 2048;
/// What moves a missile without a pilot, as far as the speed it gains, in numbers of four bytes (session/own_snap/drifts_of.h).
pub(super) const HALVES: usize = 0xb0 / size_of::<u32>();
/// Where that has what the missile gains, which is not there when it keeps its speed,
const GAINS: usize = 0xa0;
/// and what it was shot with, three numbers each: its place, its three axes, its speed, how it turns, and that. What stands
/// behind the three is nothing.
const THREES: [usize; 7] = [0x20, 0x30, 0x40, 0x50, 0x80, 0x90, GAINS];
/// The time of the shot, eight bytes.
const BEGUN: usize = linear_velocity_controller::START_TIME;
/// The word of the way of one that X4 holds where it met something.
const STANDS: u16 = 0;
/// How a body's place is written when there is none.
const NOWHERE: Place = [0; 8];

/// A body: whose, its key, the word of its parts or of its way, that of its place, and the place.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Stands {
    pub(super) key: u64,
    pub(super) what: u16,
    pub(super) stands: u16,
    pub(super) place: Place,
}

/// Nothing.
pub(super) const NONE: Stands = Stands { key: 0, what: 0, stands: 0, place: NOWHERE };
/// The missiles of this look,
static MISSILES: [Cell<Stands>; MOST] = [const { Cell::new(NONE) }; MOST];
/// and the ships.
static THOSE: [Cell<Stands>; SHIPS] = [const { Cell::new(NONE) }; SHIPS];

/// See the head.
static LINES: AtomicU64 = AtomicU64::new(0);
static SUM: AtomicU64 = AtomicU64::new(0);
static FULL: AtomicU64 = AtomicU64::new(0);

/// Another session begins.
pub(super) fn forget() {
    [&LINES, &SUM, &FULL].into_iter().for_each(|own| own.store(0, Relaxed));
}

/// The first two the same on every PC.
pub(super) fn since_fields(row: &mut Row<'_>) {
    row.u64("sown_gz_lines", LINES.load(Relaxed));
    row.hex_u64("sown_gz_sum", SUM.load(Relaxed));
    row.u64("sown_gz_full", FULL.load(Relaxed));
}

/// Every PC after step `tick`.
pub(super) fn go(tick: u64) {
    if !tick.is_multiple_of(EVERY) || !asks::wanted() {
        return;
    }
    pipe_path::before_lock(); // a pass at work writes what is read here
    let mut many = 0;
    poses::each_body(|record, body, owner| {
        if missiles::is_one(owner) && first(owner) == record {
            many += usize::from(keep(&MISSILES, many, [record, body, owner], || way_of(owner)));
        }
    });
    if many == 0 {
        return;
    }
    let mut ships = 0;
    poses::each_body(|record, body, owner| {
        if first(owner) == record && pilot::is_ship(owner) {
            ships += usize::from(keep(&THOSE, ships, [record, body, owner], || parts_of(record)));
        }
    });
    for own in MISSILES[..many].iter().map(Cell::get) {
        let near = nearest(&own.place, THOSE[..ships].iter().map(Cell::get));
        let parts = guided::packed([own.what, own.stands, near.what, near.stands].map(u64::from));
        asks::of_ship(LETTER, own.key, tick as u32, parts, near.key);
        count(&LINES);
        // In no order: a PC walks its bodies in its own.
        SUM.fetch_add(
            [own.key, tick, parts, near.key].into_iter().fold(1, |sum, own| lockstep::mix(sum ^ own)),
            Relaxed,
        );
    }
}

/// The record of the first of the two bodies of the live `thing`.
fn first(thing: Address) -> Address {
    thing.offset(destructible::PHYSICS_RECORDS).read().unwrap_or(Address::NULL)
}

/// The live `body` with this `record` of a missile or a ship goes to `at` of `list`; whether it did: only what has a key in a
/// sector all PCs work out, and of the missiles only those nobody guides.
fn keep(
    list: &[Cell<Stands>],
    at: usize,
    [record, body, owner]: [Address; 3],
    what: impl FnOnce() -> Option<u16>,
) -> bool {
    if !stepped::is_everybodys(local::sector_key(owner.value())) {
        return false;
    }
    let Some((key, what)) = leave::key_by_all(hangs::runtime_of(owner)).zip(what()) else { return false };
    let Some(room) = list.get(at) else {
        count(&FULL);
        return false;
    };
    let stands = put_back::word_of(record, body, owner, key);
    room.set(Stands { key, what, stands, place: body.offset(jolt_body::proposed::POSITION).load_plain() });
    true
}

/// The word of the parts of the body with this `record`.
fn parts_of(record: Address) -> Option<u16> {
    let holder = record.offset(physics_record::proposed::SHAPE_HOLDER).read::<Address>();
    holder.filter(|holder| !holder.is_null()).map(poses::word)
}

/// The word of the way the missile at `own` flies by; None: a pilot flies it, or nothing does.
fn way_of(own: Address) -> Option<u16> {
    let mover = own.offset(positional::MOVEMENT_CONTROLLER).read::<Address>().filter(|own| !own.is_null())?;
    let classes = [static_movement_controller::global::VTABLE, linear_velocity_controller::global::VTABLE];
    let Some(gains) = gains(mover.read()?, classes.map(|class| image::address(class.rva))) else {
        return Some(STANDS);
    };
    let own = mover.read::<[u32; HALVES]>().filter(|_| Pilot::of(own).is_none())?;
    Some(way(&own, gains))
}

/// Whether a missile gains speed whose mover is of the class at `class`; None: X4 holds it where it met something. `stands`,
/// `keeps`: the classes that do that and that keep a missile's speed.
pub(super) fn gains(class: Address, [stands, keeps]: [Address; 2]) -> Option<bool> {
    (class != stands).then_some(class != keeps)
}

/// One word of all that decides the way of what is moved by `own`, which `gains` speed or keeps it.
pub(super) fn way(own: &[u32; HALVES], gains: bool) -> u16 {
    let threes =
        THREES.iter().filter(|&&from| gains || from != GAINS).flat_map(|&from| [from, from + 4, from + 8]);
    let sum = [BEGUN, BEGUN + 4].into_iter().chain(threes).fold(1, |sum, from| {
        // 0 and -0 are one place.
        let half = Some(own[from / size_of::<u32>()]).filter(|&half| half != 1 << 31).unwrap_or(0);
        lockstep::mix(sum ^ u64::from(half))
    });
    (sum & 0xffff) as u16
}

/// Which of `all` stands nearest to `place`: of two that are as near the one with the lower key, for each PC has its own order.
pub(super) fn nearest(place: &Place, all: impl Iterator<Item = Stands>) -> Stands {
    let way = |own: &Stands| -> f32 {
        (0..3).map(|at| f32::from_bits(own.place[at]) - f32::from_bits(place[at])).map(|way| way * way).sum()
    };
    let closer = |one: Stands, other: Stands| {
        let [a, b] = [way(&one), way(&other)];
        if b < a || b == a && other.key < one.key { other } else { one }
    };
    all.reduce(closer).unwrap_or(NONE)
}
