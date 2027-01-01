//! Where a player's ship, and what it aims at, are for its guns in the first steps behind a change of hands. X4's 0x3dde10
//! answers from the picture's copy of a place, which is written at the end of a step. A ship with a player in it that comes
//! out of a sector with an owner is put to the same place on every PC between two steps, behind that copy, and X4 writes the
//! copy anew in the next two. So the first aim behind it began where each PC had had the ship before (READING).
//! MEASURED in gate33-ep (0533), step 4,417, the first behind such a put: of everything that is compared the players' guns
//! alone were unlike (`PFIRE_1`), and alike again from the next step on; 17 steps before the put the ship was 44 m apart.
//! Five other crossings of that game were alike, and nobody knows why: the copy is written down here beside the live place.
//! So in the `STEPS` behind the last receipt that left a slot's guns out, on every PC in the same ones, the place comes from
//! the simulation, as for the scripts (region_camera's `script_place`, whose Rust half the library does not take). In all
//! others X4's answer stays: elsewhere it is alike on every PC, and another would move each shot by a step of the ship's way.
//! In the row PILOT_AIM_STATUS: ` hands=` aims asked, those whose copy was more than a centimetre elsewhere (each PC has its
//! own), those without a live place (0), then the last ones: step, slot, the copy, the live place (the same on every PC).
//! `X4MP_AIM_PLACE=0`: X4's answer in all steps, written down as before, for a counter-proof. The same on every PC.
//! A WRECK'S PLACE COMES FROM THE SIMULATION IN EVERY STEP (row 561): see `perf/sector_owner/just_put`, which has X4's own aim on a
//! locked target, too.
//! Not covered: X4's own aim on a locked target that lives, and where a shot begins, both from X4's copy; a player who joins a
//! running game within those steps.
use core::ffi::CStr;
use core::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};

use x4::data::{component, thread_state};
use x4::{Address, Cell, Row, net, tls};

use super::c_api;
use super::state::STATE;
use super::types::SLOTS;
use crate::determinism::attention::region_camera::relative;
use crate::perf::sector_owner::{just_put, shots};

/// The switch.
const SWITCH: &CStr = c"X4MP_AIM_PLACE";
/// So many steps behind the last receipt without a slot's guns: the put's own, the two in which X4 writes the copies, one more.
const STEPS: u64 = 4;
/// The last aims the row shows.
const KEPT: usize = 8;
/// The copy counts as elsewhere from here on, squared metres (1 cm).
const APART: f32 = 1.0e-4;
/// Parents looked at before the walk gives up.
const DEPTH: usize = 17;

/// A place as X4 writes it, with aligned stores: where, then the turned rows.
#[repr(C, align(16))]
struct Pose([f32; 16]);

/// A thing where it is itself: X4's transform composes into what it is given.
const HERE: [f32; 16] = [0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0];

/// X4's transform of a thing, up its parents to another, at a time.
type TransformFn = extern "C" fn(Address, *mut f32, f64, Address, u8);

/// An aim within those steps.
#[derive(Clone, Copy)]
struct Aim {
    /// Its step, 0: none,
    tick: u64,
    /// the player's slot,
    slot: u32,
    /// where the ship is by X4's copy,
    copy: [f32; 3],
    /// and in the simulation.
    live: [f32; 3],
}

impl Aim {
    /// None.
    const NONE: Self = Self { tick: 0, slot: 0, copy: [0.0; 3], live: [0.0; 3] };
}

/// The switch is on.
static IS_ON: AtomicBool = AtomicBool::new(true);
/// For each slot the last step whose receipt left its guns out; 0: none.
static LEFT_OUT: [Cell<u64>; SLOTS] = [const { Cell::new(0) }; SLOTS];
/// The last aims,
static LAST: [Cell<Aim>; KEPT] = [const { Cell::new(Aim::NONE) }; KEPT];
/// all of them,
static ASKED: AtomicU64 = AtomicU64::new(0);
/// those with the copy elsewhere,
static ELSEWHERE: AtomicU64 = AtomicU64::new(0);
/// and those that had no live place.
static NO_PLACE: AtomicU64 = AtomicU64::new(0);

/// The aim is armed for a session.
pub(super) fn begin() {
    let mut text = [0u8; 4];
    let length = net::environment_variable(SWITCH, &mut text);
    IS_ON.store(!(length == 1 && text[0] == b'0'), Relaxed);
    LEFT_OUT.iter().for_each(|own| own.set(0));
    LAST.iter().for_each(|own| own.set(Aim::NONE));
    [&ASKED, &ELSEWHERE, &NO_PLACE].into_iter().for_each(|own| own.store(0, Relaxed));
}

/// What `left` becomes with the receipt of step `tick`. A step before it is one of another session.
const fn noted(left: u64, tick: u64, is_compared: bool) -> u64 {
    if !is_compared {
        tick
    } else if left > tick {
        0
    } else {
        left
    }
}

/// Every PC in every step: the receipt of step `tick` compares the guns of the slot at `index` (0-based), or leaves them out.
pub(crate) fn note(index: usize, tick: u64, is_compared: bool) {
    if let Some(own) = LEFT_OUT.get(index) {
        own.set(noted(own.get(), tick, is_compared));
    }
}

/// Step `tick` is one of those behind `left`.
const fn is_behind(left: u64, tick: u64) -> bool {
    left != 0 && tick > left && tick - left <= STEPS
}

/// `a` is more than a centimetre from `b`.
fn is_elsewhere(a: [f32; 3], b: [f32; 3]) -> bool {
    let [x, y, z] = [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
    let apart = x * x + y * y + z * z;
    // One that is no number is elsewhere, too.
    apart.is_nan() || apart > APART
}

/// `start` and its parents, the nearest first; it ends behind the outermost, or with one that cannot be read.
fn chain(start: Address) -> impl Iterator<Item = Address> {
    let up = |thing: &Address| thing.offset(component::PARENT.offset).read::<Address>();
    let known = |thing: &Address| !thing.is_null();
    core::iter::successors(Some(start).filter(known), move |thing| up(thing).filter(known)).take(DEPTH)
}

/// Where `thing` is in `space` in the simulation, by way of the nearest parent both share; None: there is none, or the
/// thread has no time of X4's.
fn live_place(thing: Address, space: Address) -> Option<[f32; 16]> {
    let common = chain(thing).find(|&own| chain(space).any(|other| other == own))?;
    let now = tls::block_load::<f64>(thread_state::GAME_TIME)?;
    let transform = component::function::TRANSFORM_RELATIVE_TO.as_c_fn::<TransformFn>();
    let within = |thing: Address| {
        let mut pose = Pose(HERE);
        if thing != common {
            transform(thing, pose.0.as_mut_ptr(), now, common, 0);
        }
        pose.0
    };
    let mut place = within(thing);
    if space != common {
        place = relative(&place, &within(space));
    }
    place.iter().all(|part| part.is_finite()).then_some(place)
}

/// `thing` in `space` for the guns of `slot` (1-based), whose ship is `ship`: X4's answer, or behind a change of hands the
/// simulation's.
pub(super) fn frame(slot: u32, ship: Address, thing: Address, space: Address) -> [f32; 16] {
    let copy = c_api::frame_of(thing, space);
    // The picture's own questions (quiet) are about what it shows.
    if STATE.quiet.get() == 0
        && let Some(live) = just_put::of_a_wreck(thing, &copy, || live_place(thing, space))
    {
        return live;
    }
    let left = LEFT_OUT.get((slot as usize).wrapping_sub(1)).map_or(0, Cell::get);
    let tick = c_api::issued();
    // The picture's own questions (quiet) are about what it shows.
    if !is_behind(left, tick) || STATE.quiet.get() != 0 || !shots::guns_compared(ship) {
        return copy;
    }
    let live = live_place(thing, space);
    if thing == ship {
        written(tick, slot, &copy, live.as_ref());
    }
    live.filter(|_| IS_ON.load(Relaxed)).unwrap_or(copy)
}

/// Writes down an aim: one a step and slot.
fn written(tick: u64, slot: u32, copy: &[f32; 16], live: Option<&[f32; 16]>) {
    let count = ASKED.load(Relaxed);
    let last = LAST[(count as usize).wrapping_sub(1) % KEPT].get();
    if count != 0 && (last.tick, last.slot) == (tick, slot) {
        return;
    }
    let spot = |m: &[f32; 16]| [m[0], m[1], m[2]];
    let (copy, live) = (spot(copy), live.map(spot));
    ASKED.store(count + 1, Relaxed);
    NO_PLACE.fetch_add(live.is_none().into(), Relaxed);
    ELSEWHERE.fetch_add(live.is_some_and(|live| is_elsewhere(copy, live)).into(), Relaxed);
    LAST[count as usize % KEPT].set(Aim { tick, slot, copy, live: live.unwrap_or([0.0; 3]) });
}

/// The part of the row PILOT_AIM_STATUS, as long as `fits` says that there is room.
pub(super) fn fields(row: &mut Row<'_>, fits: impl Fn(&Row<'_>) -> bool) {
    let count = ASKED.load(Relaxed);
    row.append_text(" hands=").append_u64(count);
    row.append_text("/").append_u64(ELSEWHERE.load(Relaxed));
    row.append_text("/").append_u64(NO_PLACE.load(Relaxed));
    for n in count.saturating_sub(KEPT as u64)..count {
        if !fits(row) {
            return;
        }
        let own = LAST[n as usize % KEPT].get();
        row.append_text(";").append_u64(own.tick).append_text(":").append_uint(own.slot);
        for spot in [own.copy, own.live] {
            for (at, value) in spot.into_iter().enumerate() {
                row.append_text(if at == 0 { ":" } else { "," }).append_fixed(f64::from(value), 3);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The steps behind the last receipt that left the guns out, and no others.
    #[test]
    fn only_the_first_steps_behind_a_change_of_hands_count() {
        assert!(!is_behind(0, 3), "never left out");
        let steps = (4_410..4_430).filter(|&tick| is_behind(4_415, tick));
        assert!(steps.eq(4_416..=4_419));
    }

    /// Left out, compared again, and a new session that begins at step 1 with the old one's step still there.
    #[test]
    fn the_last_step_left_out_is_kept_and_never_one_of_another_session() {
        assert_eq!(noted(0, 100, false), 100);
        assert_eq!(noted(100, 101, false), 101);
        assert_eq!(noted(101, 102, true), 101);
        assert_eq!(noted(12_000, 1, true), 0);
        assert_eq!(noted(12_000, 1, false), 1);
    }

    /// A centimetre is the same place, two are not, and no number is no place.
    #[test]
    fn a_copy_is_elsewhere_from_a_centimetre_on() {
        assert!(!is_elsewhere([5.0, 0.0, 0.0], [5.0, 0.009, 0.0]));
        assert!(is_elsewhere([5.0, 0.0, 0.0], [5.0, 0.02, 0.0]));
        assert!(is_elsewhere([f32::NAN, 0.0, 0.0], [0.0; 3]));
    }
}
