//! WHEN THE LAUNCH OF A LASER TOWER, OR OF A SHIP ITS BAY PUSHES OUT, IS OVER. X4 lets a thing out of a bay some seconds after it
//! was made there, and it flies on by a formula until an event ends the launch: ten seconds later where it slows down, which
//! only a tower does, and five where it speeds up (READING, 0x5423c0, 0x4e77c0). Then it steers by itself, and a tower may turn
//! to its target (0x6d1740). In an owned sector every PC lets it out by itself, and not in the same step. How it flies a turn
//! tells, and since when (session/own_snap/drifts_of.h, glides_of.h); when the event comes nobody told. MEASURED
//! (s3-0553h-22-far): a tower was laid out in 4,616, on both PCs, its sector opened in 4,983 with every ship found equal, the
//! event came in 4,986 on player 2's PC alone, and in 4,996 the tower steered there and still flew by the formula here.
//!
//! So every PC sets the event anew in the step such a sector is handed over, and once more in the one it opens: so long after
//! the flight began, which is the same on every PC by then. One whose time is over comes in the next step. A ship that flies
//! otherwise has no such event any longer: at its owner the launch is over, or X4 has ended it another way. The ship a player is
//! in is each PC's own work, and the same on all of them.
//! What is told of whether a tower may turn: session/own_snap/stores_of.h.
//!
//! `sown_lu_set`: launches whose end was set so, `sown_lu_sum`: which, and for when: the same on every PC. Each PC's own:
//! `sown_lu_else`, those that would have ended at another time here, or never: the fault itself; `sown_lu_over`, launches that
//! were over at their owner's and not here; `sown_lu_inside`, towers that still lay in their bay.
//! Not covered: a tower that still lies in its bay then (`_inside`), for what lies in a bay stays there (`books`); one whose
//! launch is over here and not at its owner's (session/own_snap/glides_of.h counts it, OWN_SNAP_GLIDE_NONE).
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use x4::data::event_source::function::POST_EVENT;
use x4::data::{
    component, linear_acceleration_controller, linear_deceleration_controller, linear_velocity_controller,
    memory, positional, thread_state,
};
use x4::{Address, Cell, Row, image, lockstep, registry, tls};

use super::attention::runtime_of;
use super::events::count;
use super::{books, craft, equal, laid_out, leave, lone, pilot};
use crate::determinism::attention::view_points::PLAYERS_MAX;

/// X4 allocates: how many bytes, three it does not read, where they may begin.
type AllocateFn = extern "C" fn(usize, usize, usize, usize, u32) -> Address;
/// X4 puts an event into an object's queue: the object, the event, when it comes, whether at once if that is now.
type PostFn = extern "C" fn(Address, Address, f64, u8);

/// The functions of U::DeployableFinishedLaunchingEvent, a table,
const EVENT: u32 = 0x2ae_95e8;
/// its kind,
const KIND: i32 = 0x88;
/// and the whole function in the table that says so.
const SAYS_KIND: [u8; 6] = [0xb8, KIND as u8, 0, 0, 0, 0xc3];
/// The event is so many words, of which only the first one says anything.
const WORDS: usize = 3;

/// A launch is over so many seconds after a tower began to slow down,
const SLOWS: f64 = 10.0;
/// or a ship to speed up.
const SPEEDS_UP: f64 = 5.0;
/// One that should be over by now is over so many seconds from now: in the next step.
const SOON: f64 = 0.05;
/// In what it sums up, "X4LAUNCH".
const DOMAIN: u64 = 0x5834_4c41_554e_4348;

/// See the head.
static SET: AtomicU64 = AtomicU64::new(0);
static SUM: AtomicU64 = AtomicU64::new(0);
static ELSE: AtomicU64 = AtomicU64::new(0);
static OVER: AtomicU64 = AtomicU64::new(0);
static INSIDE: AtomicU64 = AtomicU64::new(0);

/// What moves a ship.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Moves {
    /// It slows down since the first time, for so many seconds; 0: until something else moves it.
    Slows(f64, f64),
    /// It speeds up since then.
    SpeedsUp(f64),
    /// Something else.
    Else,
}

/// X4's event is the known one. Nothing is written into X4.
pub(super) fn prepared() -> bool {
    let says = image::address(EVENT).offset(books::KIND.offset());
    image::mapped(EVENT)
        && says.read::<Address>().and_then(|own| own.read::<[u8; SAYS_KIND.len()]>()) == Some(SAYS_KIND)
}

/// Another session begins.
pub(super) fn forget() {
    [&SET, &SUM, &ELSE, &OVER, &INSIDE].into_iter().for_each(|own| own.store(0, Relaxed));
}

/// When the launch of a ship is over that something `moves` so; None: it is not being launched. A tower without a bay near a
/// wall slows down for some time and stays there for good, as in X4.
pub(super) fn end_of(moves: Moves, is_tower: bool) -> Option<f64> {
    match moves {
        Moves::Slows(begun, lasts) if is_tower && lasts == 0.0 => Some(begun + SLOWS),
        Moves::SpeedsUp(begun) => Some(begun + SPEEDS_UP),
        _ => None,
    }
}

/// The event for a launch that is over at `end` comes then, or in the next step after `now`.
pub(super) fn comes(end: f64, now: f64) -> f64 {
    end.max(now + SOON)
}

/// What moves the live `ship`.
fn moves(ship: Address) -> Moves {
    let controller = ship.offset(positional::MOVEMENT_CONTROLLER).load_plain::<Address>();
    if controller.is_null() {
        return Moves::Else;
    }
    let begun = || controller.offset(linear_velocity_controller::START_TIME).load_plain::<f64>();
    let table = controller.load_plain::<Address>();
    if table == image::address(linear_deceleration_controller::global::VTABLE.rva) {
        let lasts = controller.offset(linear_deceleration_controller::DURATION).load_plain::<f64>();
        Moves::Slows(begun(), lasts)
    } else if table == image::address(linear_acceleration_controller::global::VTABLE.rva) {
        Moves::SpeedsUp(begun())
    } else {
        Moves::Else
    }
}

/// The launch of `ship` is over at `time`, and at no other.
fn ends_at(ship: Address, time: f64) {
    let allocate = memory::function::ALLOCATE.as_c_fn::<AllocateFn>();
    let event = allocate(WORDS * size_of::<u64>(), 0, 0, 0, memory::proposed::ALLOCATE_ALIGNMENT);
    if event.is_null() {
        return;
    }
    (0..WORDS).for_each(|word| event.offset(word * size_of::<u64>()).store_plain(0u64));
    event.store_plain(image::address(EVENT));
    POST_EVENT.as_c_fn::<PostFn>()(ship, event, time, 0);
}

/// Every PC in the same step: the sector with these `objects` (their runtime IDs) is handed over, or opens.
pub(super) fn handed(objects: &[Cell<u64>]) {
    let Some(now) = tls::block_load(thread_state::GAME_TIME) else { return };
    let mut theirs = [Address::NULL; PLAYERS_MAX];
    theirs.iter_mut().zip(equal::with_players()).for_each(|(to, own)| *to = own);
    let ships = objects.iter().filter_map(|own| registry::find(own.get())).map(Address::of);
    for ship in ships.filter(|&own| pilot::is_ship(own) && !theirs.contains(&own)) {
        // A wreck, or one of the small traffic, which its owner alone has and which ends now.
        if ship.offset(component::CREATION_MODE).load_plain::<u32>() != 0 || craft::ends_here(ship) {
            continue;
        }
        let (moves, here) = (moves(ship), books::due(ship, KIND));
        if moves == Moves::Else && here.is_none() {
            if lone::is_tower(ship) && laid_out::dock_of_a_ship(ship).is_some() {
                count(&INSIDE);
            }
            continue;
        }
        let end = end_of(moves, lone::is_tower(ship));
        books::cancel(ship, &[KIND]);
        let Some(end) = end else {
            if here.is_some() {
                count(&OVER);
            }
            continue;
        };
        let time = comes(end, now);
        ends_at(ship, time);
        count(&SET);
        SUM.fetch_add(sum_of(leave::key_with_drones(runtime_of(ship)).unwrap_or(0), time), Relaxed);
        if here != Some(end) {
            count(&ELSE);
        }
    }
}

/// The part of one launch in the number, the same in whatever order they come.
pub(super) fn sum_of(key: u64, time: f64) -> u64 {
    lockstep::mix(lockstep::mix(DOMAIN ^ key) ^ time.to_bits())
}

/// The part of the `PERF_YOUNG` row.
pub(super) fn newest_fields(row: &mut Row<'_>) {
    row.u64("sown_lu_set", SET.load(Relaxed)).hex64("sown_lu_sum", SUM.load(Relaxed));
    row.u64("sown_lu_else", ELSE.load(Relaxed)).u64("sown_lu_over", OVER.load(Relaxed));
    row.u64("sown_lu_inside", INSIDE.load(Relaxed));
}
