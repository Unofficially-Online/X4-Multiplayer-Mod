//! WHO IS ON FOOT WHEN THEIR SECTOR GETS AN OWNER STAYS WHERE THEY ARE. From then on every PC goes by what the player's own PC
//! tells of them (`afoot`), and until its first word is there they counted as in the middle of the room they are in, for all scripts.
//! That is for who gets up in such a sector: each PC has them at another height in that step. But whoever was on foot before stood
//! in everybody's sector until then, at one place on every PC.
//! MEASURED (row 444, canopy427-0587, our script's own lines on both PCs): player 1 stood in 18653, which got its owner in 883. From
//! 884 to 889 scripts heard them at 0/0/0, and our script put the figure that stands for them on the other PCs there; in 890 it was
//! put back, 11.5 m away. canopy414-0585 the same in 856 and 862. Friends see that as a jump, and a click's piece that was read
//! between the two puts set the figure back to the first on one PC (row 427, `put_stays`).
//!
//! So in the step a sector gets an owner, before it has one, every PC notes where whoever is on foot in it stands
//! (`afoot::gets_owner`), and they begin there, if they are in the same room still (`place`). A script or a teleport that puts them
//! somewhere ends that.
//! `sown_wz_begun`: how often somebody began so, and `sown_wz_sum`, made of who, when and where: the same on every PC. The first
//! above 0 says that this stands; the second unlike says that somebody on foot did not stand alike in everybody's sector.
//! `sown_wz_refused`: a player's words could not be had, so this PC alone has them in the middle. Each PC's own; it should stay 0.
//! Not covered: who is on foot aboard a ship that flies out of everybody's sector into one with an owner is in the middle of the
//! room for those steps, as before.
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use x4::{Cell, Row, lockstep};

use super::events::count;
use crate::determinism::attention::view_points::PLAYERS_MAX;

/// Where somebody stands in their room, as X4 has it.
pub(super) type Pose = [f32; 16];

/// Somebody on foot in a sector that is about to get an owner: in which step, the runtime ID of the room, and where in it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Noted {
    pub(super) tick: u64,
    pub(super) room: u64,
    pub(super) pose: Pose,
}

/// The players, slot 1 first.
static ALL: [Cell<Option<Noted>>; PLAYERS_MAX] = [const { Cell::new(None) }; PLAYERS_MAX];
/// See the head.
static BEGUN: AtomicU64 = AtomicU64::new(0);
static SUM: AtomicU64 = AtomicU64::new(0);
static REFUSED: AtomicU64 = AtomicU64::new(0);

/// Another session begins.
pub(super) fn forget() {
    ALL.iter().for_each(|own| own.set(None));
    [&BEGUN, &SUM, &REFUSED].into_iter().for_each(|own| own.store(0, Relaxed));
}

/// The first two are the same on every PC.
pub(super) fn since_fields(row: &mut Row<'_>) {
    row.u64("sown_wz_begun", BEGUN.load(Relaxed)).hex64("sown_wz_sum", SUM.load(Relaxed));
    row.u64("sown_wz_refused", REFUSED.load(Relaxed));
}

/// This PC could not have a player's words.
pub(super) fn refused() {
    count(&REFUSED);
}

/// Somebody is noted.
pub(super) fn is_any() -> bool {
    ALL.iter().any(|own| own.get().is_some())
}

/// Every PC, between two steps: the player of `slot` stands so. None: that counts no more.
pub(super) fn note(slot: u32, now: Option<Noted>) {
    if let Some(own) = ALL.get((slot as usize).wrapping_sub(1)) {
        own.set(now);
    }
}

/// Where somebody in the room `room` begins in the step `tick`, who was `noted` in it or in the one before.
pub(super) fn place(noted: Option<Noted>, room: u64, tick: u64) -> Option<Pose> {
    noted.filter(|own| own.room == room && own.tick <= tick && tick <= own.tick + 1).map(|own| own.pose)
}

/// Every PC in the same step `tick`: the player of `slot` is told from now on, and is in the room `room`. Where they begin; None: in
/// the middle of it.
pub(super) fn begins(slot: u32, room: u64, tick: u64) -> Option<Pose> {
    let own = ALL.get((slot as usize).wrapping_sub(1))?;
    let pose = place(own.get(), room, tick)?;
    own.set(None);
    count(&BEGUN);
    let how = pose.iter().enumerate().filter(|(at, _)| at % 4 != 3);
    let how = how.fold(u64::from(slot), |all, (_, own)| lockstep::mix(all ^ u64::from(own.to_bits())));
    SUM.fetch_add(lockstep::mix(how ^ tick), Relaxed);
    Some(pose)
}
