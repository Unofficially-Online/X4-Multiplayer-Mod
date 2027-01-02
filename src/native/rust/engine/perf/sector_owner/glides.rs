//! A SHIP THAT NOBODY STEERS FLIES THE SAME EVERYWHERE. A drone that was thrown out of its tube flies on by a formula; on
//! the PCs that let it go because its owner said so, the dock's controller still held it. The work is done in
//! session/own_snap/glides_of.h, which has the measurements; here is how often it was needed.
//! AND ITS WRECK COMES TO REST THE SAME EVERYWHERE: X4 lets only the wreck of a ship slow down that moved when it died, and on
//! the other PCs it often hung. Also that of one that died in the dock of a ship that died (row 635): `sown_gl_in_dock`.
//! AND WHAT SOMEBODY PICKS UP WHILE ITS SECTOR IS HANDED OVER HOLDS STILL EVERYWHERE. The scripts of the sector end on every PC
//! and begin anew when it is everybody's, so nobody came any more for a rock that was gliding to its miner on the owner's PC
//! alone. The owner calls that off as soon as the scripts have ended (`call_off`; session/own_snap/rests_of.h has the
//! measurements), and the sector's last turn tells where the rock lies.
//! AND A POD THAT STICKS TO A HULL DOES SO EVERYWHERE (session/own_snap/hulls_of.h).
//! AND A SHIP THAT IS OUT OF ITS DOCK AND HAS HAD NO ORDER YET hangs in the zone by the controller of its way out everywhere.
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use x4::{Row, gate, os};

use super::lasts::Lasts;
use super::leave;
use super::pieces::{self, us_since};
use super::travel::MET;

/// Ships that something else moved here than at their owner, and that got its controller: each PC's own number, and what the
/// fault was made of.
static MADE: AtomicU64 = AtomicU64::new(0);
/// Ships that flew here at another speed, or since another moment: each PC's own number.
static TAKEN: AtomicU64 = AtomicU64::new(0);
/// Ships that something else moves here, and that could not get its controller: each PC's own number, few are expected.
static NONE: AtomicU64 = AtomicU64::new(0);
/// Wrecks that something else moved here than at their owner, and that got what moves them at their owner: each PC's own number.
static WRECKS: AtomicU64 = AtomicU64::new(0);
/// Things on their way to somebody who picked them up, in a sector this PC handed over, and that hold still since: its own number.
static OFF: AtomicU64 = AtomicU64::new(0);
/// Those of them that got a body again, as X4 would have it: its own number, too.
static BODIES: AtomicU64 = AtomicU64::new(0);
/// Things that drifted here, or were being picked up, and hold still as at their owner: each PC's own number, on the other PCs
/// about as many as `OFF` at the owner.
static STILL: AtomicU64 = AtomicU64::new(0);
/// Things of both kinds that did not: each PC's own number, few are expected.
static NOT: AtomicU64 = AtomicU64::new(0);
/// Pods that hung beside a hull here and stick to it as at their owner: each PC's own number, 0 at the owner's.
static ON_HULL: AtomicU64 = AtomicU64::new(0);
/// Pods that could not: the goal is 0.
static NOT_ON_HULL: AtomicU64 = AtomicU64::new(0);
/// Ships out of their dock that something else held here than at their owner, and that got the controller of their way out: each
/// PC's own number, 0 at the owner's.
static OUTS: AtomicU64 = AtomicU64::new(0);
/// Those that did not: the goal is 0.
static NOT_OUTS: AtomicU64 = AtomicU64::new(0);
/// The last of these: the step, the ship, X4's class of what moves it here, and why (`OWN_SNAP_OUT_STIFF` and those behind it).
static LAST_NOT: Lasts<4, 3> = Lasts::new();
/// Things a turn told inside of a ship and that hang in a zone here by now: they go on as they do. Each PC's own number, 0 at the
/// owner's; above 0 this stands.
static INSIDE: AtomicU64 = AtomicU64::new(0);
/// Wrecks that lie in a dock and got there what moves them at their owner: each PC's own number, 0 at the owner's; above 0 it was
/// needed.
static IN_DOCK: AtomicU64 = AtomicU64::new(0);
/// The longest `call_off` took, in microseconds.
static US_MOST: AtomicU64 = AtomicU64::new(0);

/// All of them.
static ALL: [&AtomicU64; 15] = [
    &MADE,
    &TAKEN,
    &NONE,
    &WRECKS,
    &OFF,
    &BODIES,
    &STILL,
    &NOT,
    &ON_HULL,
    &NOT_ON_HULL,
    &OUTS,
    &NOT_OUTS,
    &INSIDE,
    &IN_DOCK,
    &US_MOST,
];

/// Another session begins.
pub(super) fn forget() {
    ALL.iter().for_each(|own| own.store(0, Relaxed));
    LAST_NOT.clear();
}

/// This PC hands its sector `key` over, and the scripts there have ended in this step on every PC: nobody takes in what was
/// being picked up, and it holds still from now on.
pub(super) fn call_off(key: u64) {
    let from = os::performance_counter();
    let count = leave::here(key).and_then(|sector| pieces::under(sector, &MET)).unwrap_or(0);
    pieces::rests(&MET[..count]);
    US_MOST.fetch_max(us_since(from), Relaxed);
}

/// The counter for `what` C says was done (`OWN_SNAP_GLIDE_MADE` and those behind it); None: there is no such thing.
pub(super) const fn counter(what: i32) -> Option<&'static AtomicU64> {
    match what {
        0 => Some(&MADE),
        1 => Some(&TAKEN),
        2 => Some(&NONE),
        3 => Some(&WRECKS),
        4 => Some(&OFF),
        5 => Some(&BODIES),
        6 => Some(&STILL),
        7 => Some(&NOT),
        8 => Some(&ON_HULL),
        9 => Some(&NOT_ON_HULL),
        10 => Some(&OUTS),
        11 => Some(&NOT_OUTS),
        12 => Some(&INSIDE),
        13 => Some(&IN_DOCK),
        _ => None,
    }
}

/// The part of the `PERF_LATEST` row.
pub(super) fn fields(row: &mut Row<'_>) {
    row.u64("sown_gl_made", MADE.load(Relaxed));
    row.u64("sown_gl_taken", TAKEN.load(Relaxed));
    row.u64("sown_gl_none", NONE.load(Relaxed));
    row.u64("sown_gl_wrecks", WRECKS.load(Relaxed));
    row.u64("sown_gl_off", OFF.load(Relaxed));
    row.u64("sown_gl_bodies", BODIES.load(Relaxed));
    row.u64("sown_gl_still", STILL.load(Relaxed));
    row.u64("sown_gl_not", NOT.load(Relaxed));
    row.u64("sown_gl_off_us", US_MOST.load(Relaxed));
}

/// The part of the `PERF_FRESH` row.
pub(super) fn young_fields(row: &mut Row<'_>) {
    row.u64("sown_gl_on_hull", ON_HULL.load(Relaxed));
    row.u64("sown_gl_not_on_hull", NOT_ON_HULL.load(Relaxed));
}

/// The part of the `PERF_SINCE` row.
pub(super) fn since_fields(row: &mut Row<'_>) {
    row.u64("sown_gl_outs", OUTS.load(Relaxed));
    row.u64("sown_gl_outs_not", NOT_OUTS.load(Relaxed));
    row.u64("sown_gl_in_dock", IN_DOCK.load(Relaxed));
    LAST_NOT.field(row, "sown_gl_outs_last");
}

/// The part of the `PERF_NEXT` row.
pub(super) fn next_fields(row: &mut Row<'_>) {
    row.u64("sown_gl_inside", INSIDE.load(Relaxed));
}

/// The ship with the key `key` did not get the controller of its way out: `here` moves it, and `why`.
pub(super) fn is_not_out(key: u64, here: u32, why: u32) {
    LAST_NOT.add([gate::tick(), key, here.into(), why.into()]);
}

/// For one ship whose state was taken in (session/own_snap/glides_of.h), one thing (rests_of.h), and one pod (hulls_of.h).
mod to_c {
    use super::{Relaxed, counter};

    x4::c_api_function! {
        [] x4sown glides_did(what: i32) = {
            if let Some(own) = counter(what) {
                own.fetch_add(1, Relaxed);
            }
        }
    }
    x4::c_api_function! {
        [] x4sown glides_out_not(key: u64, here: u32, why: u32) = super::is_not_out(key, here, why)
    }
}
