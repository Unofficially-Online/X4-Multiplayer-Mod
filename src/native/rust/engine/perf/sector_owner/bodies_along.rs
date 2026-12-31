//! THE BODY OF A SHIP GOES WHERE THE SHIP IS PUT. X4's physics gives a body only the speed of its ship before a step, and behind
//! the step it puts the body where the ship is. But a body that touched something has another speed then, and for such a one X4
//! does the opposite: the SHIP is put where its BODY is, and flies as fast as that (READING: 0xba600, 0xbfb00, the controller's
//! slot 22).
//! What we put is the ship, its autopilot. Its body stayed where the ship had been before, and if it touched something there, the
//! next step laid the ship back to that place. So no put of such a ship ever held.
//! MEASURED (s3-0553h-27-meet, s3-0553h-17-join3, meet53-guard; kits 0553h and 0553f): fighting drones that were launched in a
//! sector of player 1's PC while player 2 came. At the last turn both PCs had them in the same places. At the first look player
//! 1's PC had them 0.6 to 2.6 km away, and player 2's still where they had been. Each of up to eight rounds put them, and at the
//! next look they were back: place and turning went on there through all puts as if there had been none. The points where bodies
//! push (`sown_th_pushes`) rose there with every look, 51, 215, 260, and on player 1's PC they stayed 17. The sector opened loud,
//! and the games parted in that step. Drones that touched nothing were right behind the first put. That the others touch
//! something at the place of their launch is INFERENCE from those points.
//!
//! WHAT IS DONE. Right behind whatever moves a ship by hand X4 puts its body, and those of all that hangs on it, where they are
//! now (`put_back::again`), in the same step, ahead of the next one of the physics:
//! - behind the ships of a round, on every PC, the owner's too (`pieces`): `sown_bb_puts`, the same on every PC,
//! - behind the last turn of a sector that is handed over, where it was written (`turns`): `sown_bb_turns`,
//! - behind each time a PC makes up for steps it missed (`missed`): `sown_bb_steps`. There a ship that touches something would
//!   never get to where its owner has it.
//! WHAT IT TELLS NOBODY: X4 asks the ship where it is for that, and a ship's controller takes the chance to hear what its
//! autopilot has to say of a point or an arrival. Only a PC with a body would, and sooner than the others: so it hears nothing of
//! it here (`Pilot::hushed`), and all as ever in X4's own walk.
//! Each PC's own: `sown_bb_bodies`, so many bodies went along; `sown_bb_far`, those that stood more than a metre from their
//! place, the ones this is for; `sown_bb_most`, the furthest in centimetres; `sown_bb_us`, the longest it took.
//! NOT COVERED: a ship that is held (`paused`) and pushed there by something that flies into it; bodies behind the turns before
//! the last one, for nobody looks at the ships until then.
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use x4::{Address, Row, os};

use super::attention::chain;
use super::events::count;
use super::onward::Pilot;
use super::pieces::us_since;
use super::{hangs, poses, put_back};

/// A body this many centimetres from its place would have taken its ship back by that.
const FAR: u64 = 100;
/// Things above another whose controllers are asked where they are, at most: a gun, a ship in a dock of a ship, that ship.
const FLYING: usize = 4;

/// See the head.
static PUTS: AtomicU64 = AtomicU64::new(0);
/// See the head.
static TURNS: AtomicU64 = AtomicU64::new(0);
/// See the head.
static STEPS: AtomicU64 = AtomicU64::new(0);
/// See the head.
static BODIES: AtomicU64 = AtomicU64::new(0);
/// See the head.
static FAR_OFF: AtomicU64 = AtomicU64::new(0);
/// See the head.
static MOST: AtomicU64 = AtomicU64::new(0);
/// See the head.
static US: AtomicU64 = AtomicU64::new(0);

/// Another session begins.
pub(super) fn forget() {
    [&PUTS, &TURNS, &STEPS, &BODIES, &FAR_OFF, &MOST, &US].into_iter().for_each(|own| own.store(0, Relaxed));
}

/// Every PC in the same step, right behind a put: the live `ships` have been put.
pub(super) fn behind_a_put(ships: impl Iterator<Item = Address> + Clone) {
    count(&PUTS);
    if ships.clone().next().is_some() {
        go(|owner| chain(owner).any(|at| ships.clone().any(|ship| ship == at)));
    }
}

/// This PC, right behind the last turn of the live `sector`, which was written here.
pub(super) fn behind_a_turn(sector: Address) {
    count(&TURNS);
    go(|owner| is_ships(owner, sector));
}

/// This PC, right behind the steps its ships in the live `sector` have flown to make up for some they missed.
pub(super) fn behind_steps(sector: Address) {
    count(&STEPS);
    go(|owner| is_ships(owner, sector));
}

/// The live thing at `owner` is a ship in `sector`, or hangs on one there.
fn is_ships(owner: Address, sector: Address) -> bool {
    hangs::ship_over(owner).is_some() && chain(owner).any(|at| at == sector)
}

/// All bodies of what `is_one` stand where that is now.
fn go(is_one: impl Fn(Address) -> bool) {
    let from = os::performance_counter();
    poses::each_body(|record, body, owner| {
        if !is_one(owner) {
            return;
        }
        let mut all = [None; FLYING];
        let pilots = chain(owner).filter_map(|at| Pilot::any(at).map(|(pilot, _)| pilot));
        all.iter_mut().zip(pilots).for_each(|(to, pilot)| *to = Some((pilot, pilot.hushed())));
        let (before, now) = put_back::again(record, body);
        all.into_iter().flatten().for_each(|(pilot, heard)| pilot.hears(heard));
        let Some(now) = now else { return };
        let far = centimetres(&before, &now);
        count(&BODIES);
        FAR_OFF.fetch_add((far > FAR).into(), Relaxed);
        MOST.fetch_max(far, Relaxed);
    });
    US.fetch_max(us_since(from), Relaxed);
}

/// How far it is from one place of a body to the other.
pub(super) fn centimetres(one: &put_back::Place, other: &put_back::Place) -> u64 {
    let square = |at: usize| {
        let apart = f32::from_bits(one[at]) - f32::from_bits(other[at]);
        apart * apart
    };
    (x4::math::sqrtf((0..3).map(square).sum()) * 100.0) as u64
}

/// The part of the `PERF_YOUNG` row.
pub(super) fn young_fields(row: &mut Row<'_>) {
    row.u64("sown_bb_puts", PUTS.load(Relaxed)).u64("sown_bb_turns", TURNS.load(Relaxed));
    row.u64("sown_bb_steps", STEPS.load(Relaxed)).u64("sown_bb_bodies", BODIES.load(Relaxed));
    row.u64("sown_bb_far", FAR_OFF.load(Relaxed)).u64("sown_bb_most", MOST.load(Relaxed));
    row.u64("sown_bb_us", US.load(Relaxed));
}
