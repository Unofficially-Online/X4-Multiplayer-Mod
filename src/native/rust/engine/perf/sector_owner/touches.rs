//! TWO SHIPS THAT TOUCH, behind the hand-over of their sector. X4 has a record of every two ships that touch: the place the one has
//! seen from the other, and a time, 5 seconds on, written anew when that place moves by more than 5 m and by more than a tenth of
//! the smaller ship. Past that time it looks for a free place for the smaller one of the two and puts it there, in every step,
//! until they touch no longer (READING, 0xb75a0 and 0xba600). And the physics keeps how hard each two bodies pushed in the last
//! step and how each two lay to each other, and the next step begins with both. The PC that worked the sector out has all that,
//! and no other one: there the two ships touch for the first time in the step behind the hand-over, or behind their put. So
//! X4 puts one of them in another step here than there, and each such put rounds the ship's axes once more.
//! MEASURED (test-meets-0519, world 1): player 2's ship leaned on player 1's. Both PCs had both ships the same to the last bit,
//! from the put in step 1,499 on, over the opening in 1,538 to 1,771; in 1,772 the place was the same and the last bit of pitch
//! and roll was not, and by 1,775 it was a centimetre. INFERENCE: that is this put. The line `T` below says so or not.
//!
//! So whenever all PCs do the same to a sector in one step, all forget the same: behind the hand-over, behind every put, and when
//! it opens (`begins_anew`). A late join does that already with all there is (session/join/join/contacts.h). Here X4's records of
//! other sectors stay: two ships that are stuck there would never be freed where sectors are handed over every few seconds.
//!
//! In a test each record that is forgotten has a line among the asks: `T` and the key of one ship; then the key of the other,
//! the seconds the record had still to go, bit by bit, and whether X4 has the first ship first. Right behind a hand-over
//! only its owner has such lines. Behind a put or at an opening all PCs have the same ones, or this file has not found everything.
//! `sown_th_times` (how often) is the same on every PC, and above 0 says that this stands; `sown_th_touches` (records) and
//! `sown_th_pushes` (points where two bodies pushed) are each PC's own; `sown_th_odd` must stay 0.
//! X4 has three physics scenes, and every sector with another player in it lies in one of ours (`view_scenes`). Until 28 Dec
//! only X4's three were walked: of a meeting where player 2 was before nothing was forgotten (READING). `sown_th_ours`: bodies
//! that touched in ours, each PC's own; above 0 says that they are walked.
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use x4::{Cell, Row, lockstep, os};

use super::asks::{self, NAMED};
use super::leave;
use super::pieces::us_since;

/// One of X4's records, as it was before it was forgotten.
#[derive(Clone, Copy)]
#[repr(C)]
struct Touch {
    /// The runtime IDs of the two ships, in X4's order,
    ships: [u64; 2],
    /// and the seconds it had still to go.
    left: f64,
}

/// What was forgotten.
#[derive(Default)]
#[repr(C)]
struct Forgot {
    /// Points where two bodies pushed, in every sector,
    pushes: u64,
    /// records of the ships that were named, those without room for a line too,
    touches: u64,
    /// what is not as we know it,
    odd: u64,
    /// and bodies that touched in the physics scenes that are ours.
    ours: u64,
}

/// What C does for this (session/own_snap/touches_of.h).
#[derive(Clone, Copy)]
#[repr(C)]
struct Doors {
    /// The physics forgets all pushes, and X4 its records of these objects, so many. How many records stand in the third.
    forget: extern "C" fn(*const u64, usize, *mut Touch, u32, *mut Forgot) -> u32,
}

/// See `Doors`; None: nothing is forgotten.
static DOORS: Cell<Option<Doors>> = Cell::new(None);

/// So many records have a line, at most.
const ROOM: usize = 8;

/// See the file's head.
static TIMES: AtomicU64 = AtomicU64::new(0);
static TOUCHES: AtomicU64 = AtomicU64::new(0);
static PUSHES: AtomicU64 = AtomicU64::new(0);
static ODD: AtomicU64 = AtomicU64::new(0);
static OURS: AtomicU64 = AtomicU64::new(0);
/// The longest took so many microseconds.
static MAX_US: AtomicU64 = AtomicU64::new(0);

/// Every PC, between the same two steps: what is kept of the `objects`, a sector's or some that were put, as they touch each other
/// or anything else, is forgotten. Their next touch is the first one, everywhere. All PCs have to call it, or none, whatever
/// one of them lacks: the pushes go in every sector.
pub(super) fn begins_anew(objects: &[Cell<u64>]) {
    let Some(doors) = DOORS.get() else { return };
    let from = os::performance_counter();
    let mut touches = [Touch { ships: [0; 2], left: 0.0 }; ROOM];
    let mut forgot = Forgot::default();
    let count = (doors.forget)(
        objects.as_ptr().cast::<u64>(),
        objects.len(),
        touches.as_mut_ptr(),
        ROOM as u32,
        &raw mut forgot,
    );
    TIMES.fetch_add(1, Relaxed);
    TOUCHES.fetch_add(forgot.touches, Relaxed);
    PUSHES.fetch_add(forgot.pushes, Relaxed);
    ODD.fetch_add(forgot.odd, Relaxed);
    OURS.fetch_add(forgot.ours, Relaxed);
    if asks::wanted() {
        for own in &touches[..(count as usize).min(ROOM)] {
            let (key, words) = line(own.ships.map(|ship| leave::key_by_all(ship).unwrap_or(1)), own.left);
            asks::of_words(
                b'T',
                key,
                0,
                words.iter().fold(1, |sum, &word| lockstep::mix(sum ^ word)),
                words,
                3,
            );
        }
    }
    MAX_US.fetch_max(us_since(from), Relaxed);
}

/// The line of a record of the ships with these `keys`, in X4's order, that had so many seconds `left`: the key it stands under,
/// and its words. Another PC has the same two ships in another order, maybe: then only the last word is another one.
pub(super) fn line(keys: [u64; 2], left: f64) -> (u64, [u64; NAMED]) {
    let [first, second] = keys;
    let mut words = [0; NAMED];
    words[..3].copy_from_slice(&[first.max(second), left.to_bits(), (first <= second).into()]);
    (first.min(second), words)
}

/// The part of the `PERF_HANDS` row.
pub(super) fn fields(row: &mut Row<'_>) {
    row.u64("sown_th_times", TIMES.load(Relaxed)).u64("sown_th_touches", TOUCHES.load(Relaxed));
    row.u64("sown_th_pushes", PUSHES.load(Relaxed)).u64("sown_th_odd", ODD.load(Relaxed));
    row.u64("sown_th_us", MAX_US.load(Relaxed)).u64("sown_th_ours", OURS.load(Relaxed));
}

/// What C calls (session/own_snap/sums.h).
mod to_c {
    x4::c_api_function! { [] x4sown touches_by(doors: *const super::Doors) =
    super::DOORS.set(x4::c::slice(doors, 1).first().copied()) }
}
