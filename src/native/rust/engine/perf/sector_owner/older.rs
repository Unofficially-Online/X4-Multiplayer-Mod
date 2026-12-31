//! BEFORE X4'S MOVE OF A SHIP THE OLDER OF ITS TWO PLACES SAYS WHAT THE NEWER SAYS (row 121). What a ship can fly X4 works out
//! into one of two places in turn. In the Move of a ship near a player it does so when that is due, every one to two seconds, and
//! also when the place it writes next has another mark than the engine for whether the ship travels (0xea77f0, READING). So when
//! a ship begins to travel or ends it both places are worked out, in two steps, and the next time counts from the second one.
//! But behind each step of the physics X4 tells the autopilot of a ship what pushes its body, and with that carries the newer
//! place over into the older (0xbfb00, 0xea9740, 0xea9800): then the mark is right already, there is one working-out, and the next
//! time counts from it. X4 does that for a body that moves, not for one that sleeps or is not there (0xba600), and which body
//! sleeps can be each PC's own. From there on the ship's values are worked out in other steps on each PC, and how far ahead on
//! its way a ship looks hangs on them (0xeb7230): it turns otherwise.
//! MEASURED (s3-0553h-08-gate-hand, red): PC 2 wrote about 60 places more in every 60 steps from 8,780 on, as one ship in each
//! step does; 51b76 began to travel in about 9,719, and up to 9,740 PC 1 had one working-out more in a Move than PC 2; in 9,753
//! the ship's pitch alone was another, with place, speed, axes and turning alike before. That the one was 51b76 is INFERENCE.
//!
//! So every PC carries the newer place over into the older before each Move, as X4 does for a body that moves, what pushes the
//! ship and its time with it: then both are the same, and which one a look takes for the newer makes no difference (share-roads).
//! The older place says nothing of its own, as the look at a sector has it (own_snap/sums.h, `own_snap_older_out`), and a ship
//! that begins to travel is worked out once, on every PC in the same step.
//! `sown_nv_took`: places carried over; `sown_nv_marks`: of these, those with another mark, which X4 would have worked out once
//! more. Both each PC's own; `sown_nv_marks` above 0 says that this was needed. THE SAME ON EVERY PC: `sown_nv_works`, how often
//! a ship in a place that is everybody's was worked out in its Move, and `sown_nv_sum`, a number of which ship and in which step.
//! Where that is unlike two PCs part soon, though all they compare is alike still. In the log of a test `V` names these ships in
//! each step, each with the 16 bits of what came out that `works` has.
//! NOT COVERED: that a body sleeps on one PC and not on the other. In a session without owners nothing is done.
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use x4::data::{component, navigation_controller, pathing_manager};
use x4::{Address, Row, gate, image, lockstep};

use super::events::count;
use super::{Decides, PLAN, asks, decides, equal, kept, leave, local, requested, works};

/// The letter of a test's line.
const LETTER: u8 = b'V';

/// See the head.
static TOOK: AtomicU64 = AtomicU64::new(0);
/// See the head.
static MARKS: AtomicU64 = AtomicU64::new(0);
/// See the head.
static WORKS: AtomicU64 = AtomicU64::new(0);
/// See the head.
static SUM: AtomicU64 = AtomicU64::new(0);

/// Another session begins.
pub(super) fn forget() {
    [&TOOK, &MARKS, &WORKS, &SUM].into_iter().for_each(|own| own.store(0, Relaxed));
}

/// The autopilot of the live `controller`; None: it has none, or sectors have no owners.
fn agent_of(controller: Address) -> Option<Address> {
    let agent = || controller.offset(navigation_controller::AGENT).load_plain::<Address>();
    (requested() && !controller.is_null()).then(agent).filter(|own| !own.is_null())
}

/// On the frame thread, before X4's Move of the ship of the live `controller`: see the head.
pub(crate) fn takes_newer(controller: Address) {
    let writes = pathing_manager::global::STATE_BUFFER_INDEX_WRITE.rva;
    let Some(agent) = agent_of(controller).filter(|_| image::mapped(writes)) else { return };
    let place = image::address(writes).load_plain::<u32>() as usize & 1;
    if let Some(had_another_mark) = kept::carries_over(agent, place) {
        count(&TOOK);
        MARKS.fetch_add(had_another_mark.into(), Relaxed);
    }
}

/// Behind that Move, when X4 worked out in it what the ship can fly.
pub(crate) fn worked_out(controller: Address) {
    let Some(agent) = agent_of(controller) else { return };
    let ship = controller.offset(navigation_controller::OWNER).load_plain::<Address>();
    if ship.is_null() {
        return;
    }
    let sector = local::sector_key(ship.value());
    if PLAN.place_of(sector).is_some_and(equal::is_standing) || decides(sector) != Decides::Everyone {
        return;
    }
    let runtime = ship.offset(component::RUNTIME_ID.offset).load_plain::<u64>();
    let Some(key) = leave::key_by_all(runtime) else { return };
    count(&WORKS);
    SUM.store(more(SUM.load(Relaxed), key, gate::tick()), Relaxed);
    if asks::wanted() {
        asks::listed(LETTER, key, works::number_of(kept::pieces(agent)));
    }
}

/// `before` with the ship with `key` in step `tick`, in whatever order they come.
pub(super) const fn more(before: u64, key: u64, tick: u64) -> u64 {
    before.wrapping_add(lockstep::mix(lockstep::mix(key) ^ tick))
}

/// The part of the `PERF_YOUNG` row.
pub(super) fn young_fields(row: &mut Row<'_>) {
    row.u64("sown_nv_took", TOOK.load(Relaxed)).u64("sown_nv_marks", MARKS.load(Relaxed));
    row.u64("sown_nv_works", WORKS.load(Relaxed)).hex64("sown_nv_sum", SUM.load(Relaxed));
}
