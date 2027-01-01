//! WHERE SOMEBODY ON A CHAIR IS, BEHIND A SCRIPT'S WORD (rows 451 and 302 of sharing), in a sector with an owner.
//! Where a script every PC runs has put somebody, or from where it sends them off, counts for everybody until the owner tells
//! more (`persons::moved`, `sent::leaves`), and each PC took it from its own world. X4 works the place of somebody on a chair out
//! through the part of the chair that turns, as that stands just then (READING, 0xe36ec0). X4's people turn their chair, and
//! X4 does that only where somebody is near (`script_chairs`). So the chair stands otherwise on the one PC with a player there.
//! MEASURED (walk162-0591 and far3-0587, the logs of both PCs that differ): of 778 such puts in the first game four ended elsewhere
//! on each PC, in 3,471, 4,115, 11,427 and 12,578, and of 82 in the second one, in 12,696. Each was the second put of the same person
//! onto a chair, 59 to 106 steps behind one that ended alike, and each time the two looked opposite ways, half a turn apart. In the
//! first four the places were 4.5 cm apart as well, in the last 2 mm. What scripts heard of where people are was unlike from the
//! first one on (`sown_ps_ask_sum`). That the chair had turned is READING; no row of the log says how it stood.
//!
//! So such a place goes by the chair as X4's files have it, turned nowhere, on every PC, the one with the player too: X4's own
//! function says it when it is told to leave out what has moved. It is no more than what scripts hear until the owner's next word,
//! some steps: nobody is moved by it, and nobody sees it.
//!
//! In `PERF_NOW`. The same on every PC: `sown_ew_sat`, how often somebody on a chair was taken so, above 0 says that this stands,
//! and `sown_ew_sum`, made of who, where and which way. Each PC's own: `sown_ew_turned`, how often the chair stood otherwise
//! here, unlike says that this was needed; `sown_ew_last` names them, `step:person`. Must stay 0: `sown_ew_lost`, the chair is not
//! here or X4 gave no place: then it is this PC's own, as before.
//! `X4MP_SECTOR_SEATED=0` takes each PC's own again and counts all the same.
//! Not covered: a chair in a thing that itself rides on something that moves in its room (the thing's place there is as X4 had it at
//! the put), and a sector that is everybody's: there scripts see what X4 has.
use core::ffi::CStr;
use core::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};

use x4::call::vtable_entry_of_live;
use x4::data::component::proposed::function::CONNECTION_TRANSFORM;
use x4::data::{movement_controller, positional, thread_state};
use x4::{Address, Row, gate, image, lockstep, mem, net, registry, tls};

use super::attention::runtime_of;
use super::events::count;
use super::lasts::Lasts;
use super::leave;
use super::persons::{Person, has_turned, turn_of, turn_word};

/// `0`: each PC takes its own.
const SWITCH: &CStr = c"X4MP_SECTOR_SEATED";
/// What moves an object is of the class with this number: the controller, the number.
type IsClassFn = extern "C" fn(Address, i32) -> u8;
/// X4's number of what holds somebody to a place on another thing; no other kind of it answers to that (READING).
const ON_A_THING: i32 = 0x12;
/// In it: the runtime ID of that thing,
const THING: usize = 0x80;
/// the place on it, null: none,
const PLACE: usize = 0x88;
/// and where from there. Where the thing is in its room is `movement_controller::POSE`.
const FROM_THERE: usize = 0x90;
/// Where a place on a thing is: the thing, where that goes, the place, the time, whether its joints count, whether what has moved
/// does, the bones of somebody or null.
type PlaceFn = extern "C" fn(Address, Address, Address, f64, u8, u8, Address);

/// A place as X4 writes it: the point, then three rows of a turn, four numbers each.
#[repr(C, align(16))]
pub(super) struct Pose(pub(super) [f32; 16]);

/// See `sown_ew_sat`,
static SAT: AtomicU64 = AtomicU64::new(0);
/// `sown_ew_sum`,
static SUM: AtomicU64 = AtomicU64::new(0);
/// `sown_ew_turned`,
static TURNED: AtomicU64 = AtomicU64::new(0);
/// `sown_ew_last`
static LAST: Lasts<2, 6> = Lasts::new();
/// and `sown_ew_lost`.
static LOST: AtomicU64 = AtomicU64::new(0);
/// See `SWITCH`.
static IS_ON: AtomicBool = AtomicBool::new(true);

/// X4's function is the known one. Nothing is written into X4.
pub(super) fn prepared() -> bool {
    let place = &CONNECTION_TRANSFORM;
    image::mapped(place.rva) && mem::hash_ok_at(place.address().cast_const(), place.size, place.sha())
}

/// Another session begins.
pub(super) fn forget() {
    [&SAT, &SUM, &TURNED, &LOST].into_iter().for_each(|own| own.store(0, Relaxed));
    LAST.clear();
    let mut text = [0u8; 2];
    let length = net::environment_variable(SWITCH, &mut text) as usize;
    IS_ON.store(text.get(..length) != Some(b"0"), Relaxed);
}

/// What is at `own` in a thing that is at `thing`, in what that thing is in.
pub(super) fn within(own: &[f32; 16], thing: &[f32; 16]) -> [f32; 16] {
    core::array::from_fn(|at| {
        let (row, number) = (at / 4 * 4, at % 4);
        let turned: f32 = (0..3).map(|by| own[row + by] * thing[4 * (by + 1) + number]).sum();
        if row == 0 { turned + thing[number] } else { turned }
    })
}

/// `now`, but in this `pose`; None: that is no place.
pub(super) fn in_pose(now: Person, pose: &[f32; 16]) -> Option<Person> {
    let place = [pose[0], pose[1], pose[2]];
    let is_one = pose.iter().enumerate().all(|(at, own)| at % 4 == 3 || own.is_finite());
    is_one.then(|| Person { place, turn: turn_of(pose), ..now })
}

/// One number of the step `tick`, who has the key `key` and where they `stand`. Added up they are in no order.
pub(super) fn mark(tick: u64, key: u64, stand: Person) -> u64 {
    let place = stand.place.iter().fold(0, |all, own| lockstep::mix(all ^ u64::from(own.to_bits())));
    lockstep::seed(0, tick, key, place, turn_word(stand.turn).into(), 0)
}

/// The place `at` on the live `thing` as X4's files have it, whatever has turned there.
fn as_built(thing: Address, at: Address) -> Option<Pose> {
    let now = tls::block_load::<f64>(thread_state::GAME_TIME)?;
    let mut pose = Pose([0.0; 16]);
    let to = Address::new(core::ptr::from_mut(&mut pose).expose_provenance());
    CONNECTION_TRANSFORM.as_c_fn::<PlaceFn>()(thing, to, at, now, 0, 0, Address::NULL);
    Some(pose)
}

/// The live `person` is as `now` here, and that is to count for everybody: on a chair they are where that stands when nobody
/// has turned it.
pub(super) fn for_all(person: Address, now: Person) -> Person {
    let mover = person.offset(positional::MOVEMENT_CONTROLLER).load_plain::<Address>();
    if mover.is_null() {
        return now;
    }
    let is_class =
        vtable_entry_of_live::<IsClassFn>(mover.as_c().cast(), movement_controller::slot::IS_CLASS);
    // The class first: another kind of controller is shorter than `PLACE`, and may be the last thing of its memory.
    if is_class(mover, ON_A_THING) == 0 {
        return now;
    }
    let at = mover.offset(PLACE).load_plain::<Address>();
    if at.is_null() {
        return now;
    }
    let thing = registry::find(mover.offset(THING).load_plain::<u64>()).map(Address::of);
    let rest = thing.and_then(|thing| as_built(thing, at)).and_then(|chair| {
        let there = within(&mover.offset(FROM_THERE).load_plain::<[f32; 16]>(), &chair.0);
        in_pose(now, &within(&there, &mover.offset(movement_controller::POSE).load_plain::<[f32; 16]>()))
    });
    let Some(rest) = rest else {
        count(&LOST);
        return now;
    };
    let (tick, key) = (gate::tick(), leave::key_by_all(runtime_of(person)).unwrap_or(0));
    count(&SAT);
    SUM.fetch_add(mark(tick, key, rest), Relaxed);
    if has_turned(Some(now), rest) {
        count(&TURNED);
        LAST.add([tick, key]);
    }
    if IS_ON.load(Relaxed) { rest } else { now }
}

/// The part of the `PERF_NOW` row.
pub(super) fn fields(row: &mut Row<'_>) {
    row.u64("sown_ew_sat", SAT.load(Relaxed)).hex_u64("sown_ew_sum", SUM.load(Relaxed));
    row.u64("sown_ew_turned", TURNED.load(Relaxed));
    LAST.field(row, "sown_ew_last");
    row.u64("sown_ew_lost", LOST.load(Relaxed));
}
