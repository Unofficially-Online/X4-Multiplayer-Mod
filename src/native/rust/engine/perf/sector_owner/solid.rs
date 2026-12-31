//! WHETHER A SHIP PUSHES BACK WHAT IT TOUCHES. X4's scripts switch that off for a few seconds where a ship leaves by a launch tube,
//! lands, picks a thing up or claims a wreck: its body still feels the touch and flies on through the other. It is one bit of the
//! body, in no save, and the script switches it on again when it gets there. In a sector with an owner these scripts run on the
//! owner's PC alone, no turn tells the bit, and a hand-over ends them on every PC in one step. Of a landing that is ended X4
//! switches it on again; of a start by a launch tube it lets the two touch and forgets the bit (READING, move.undock). So on the old
//! owner's PC alone such a ship flew through everything from then on, for good.
//! MEASURED (s4-0557b-16-meet-resync, world 2): four fighting drones a station had sent out in 2,085 were still in that script when
//! the sector was handed over in 2,180, on their owner's PC alone. It opened in 2,265 with every ship found equal. In 2,605 one of
//! them struck something on the other PC and flew on smoothly on this one, in 2,699 a second one; a third struck on both. In
//! join42f-lacks the two drones that flew apart had been in that script, too, on their owner's PC alone. That it was this bit is
//! INFERENCE: no row of those games has it. The counter says it from now on.
//!
//! So where the books of the docks are closed (`books::close`: a hand-over, an opening, a ship that crosses), behind the end of
//! the scripts and before one begins anew, every ship there pushes back again, on every PC. A script that wants it otherwise
//! says so when it begins. What it costs: a ship that was just leaving its tube, or was about to land, may touch the walls.
//! Left as they are: a laser tower, for X4 itself switches it off with the tower, a suit, for only the stories' own scripts do it
//! there, which nobody ends, and whoever goes on (`GoesOn`).
//!
//! `sown_vs_again`: ships that push back again since; each PC's own, unlike on two PCs says that this was needed. In the log of a
//! test (check=true, `asks`) `=4015` names the ship. `sown_vs_left`: towers and suits that were left without it.
//! `sown_vs_seen` and `sown_vs_sum`: how many ships do not push, and which and when, each time every PC asks for the bodies of a
//! place that is everybody's (`bodied`: an opening, a crossing, another nearness): the same on every PC. Unlike, one of them is
//! about to fly through what stops it elsewhere.
//! A LOOK SEES IT (`of_all`, session/own_snap/sums.h, `OWN_SNAP_PART_SOLID`), and so does the step check behind an opening. It did not:
//! in 16-meet-resync every ship was the same in the last look, and one of them flew through its station. A ship that is otherwise
//! in this is put, which ends its scripts on every PC, and pushes again behind that (`books::leaves`). Towers and suits are in no
//! look, for no put mends them: `sown_vs_sum` has them.
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use x4::data::jolt_body;
use x4::data::space_suit::global::SPACESUIT_VTABLE;
use x4::{Address, Row, gate, image, lockstep, registry};

use super::events::count;
use super::{asks, leave, lone, pilot};
use crate::session::join::join_body::find_body;

/// In the flags of a body: it feels what it touches and does not push.
const FEELS_ONLY: u8 = 1;
/// The number the log has for this: see the head.
const PUSHES: u32 = 0x4015;
/// What the number is made of, "X4LSOLID".
const DOMAIN: u64 = 0x5834_4c53_4f4c_4944;

/// See the head.
static AGAIN: AtomicU64 = AtomicU64::new(0);
static LEFT: AtomicU64 = AtomicU64::new(0);
static SEEN: AtomicU64 = AtomicU64::new(0);
static SUM: AtomicU64 = AtomicU64::new(0);

/// Another session begins.
pub(super) fn forget() {
    [&AGAIN, &LEFT, &SEEN, &SUM].into_iter().for_each(|own| own.store(0, Relaxed));
}

/// The live `body` feels what it touches and does not push.
pub(super) fn feels_only(body: Address) -> bool {
    body.offset(jolt_body::proposed::FLAGS).load_plain::<u8>() & FEELS_ONLY != 0
}

/// The live `body` pushes back from now on. The other flags stay.
pub(super) fn pushes(body: Address) {
    let flags = body.offset(jolt_body::proposed::FLAGS);
    flags.store_plain::<u8>(flags.load_plain::<u8>() & !FEELS_ONLY);
}

/// The first body of the live `ship`, the only one X4's scripts switch, if it does not push.
fn body_that_feels(ship: Address) -> Option<Address> {
    find_body(ship, 0).map(|own| own.body).filter(|&body| feels_only(body))
}

/// The live `ship` is a tower or a suit: X4 itself switches a tower's body, and no script a suit's.
fn is_left(ship: Address) -> bool {
    ship.load_plain::<Address>() == image::address(SPACESUIT_VTABLE.rva) || lone::is_tower(ship)
}

/// Every PC, in one step: the live `ship`, whose scripts have ended, pushes back what it touches.
pub(super) fn again(ship: Address) {
    let Some(body) = body_that_feels(ship) else { return };
    if is_left(ship) {
        return count(&LEFT);
    }
    pushes(body);
    count(&AGAIN);
    if asks::wanted() {
        asks::answered(0, ship.value(), PUSHES, 1);
    }
}

/// Every PC, in one step: the live `ship` with this `key` is asked for in a place that is everybody's.
pub(super) fn seen(ship: Address, key: u64) {
    if body_that_feels(ship).is_some() {
        count(&SEEN);
        SUM.fetch_add(lockstep::seed(DOMAIN, key, gate::tick(), 0, 0, 0), Relaxed); // in whatever order they come
    }
}

/// One number for the ships with these `keys`, in whatever order they come; 0: none.
pub(super) fn of_keys(keys: impl Iterator<Item = u64>) -> u64 {
    keys.fold(0, |sum, key| sum.wrapping_add(lockstep::mix(key ^ DOMAIN)))
}

/// One number for those of the objects with these `runtimes` that are ships and do not push, for a look.
pub(super) fn of_all(runtimes: &[u64]) -> u64 {
    let feels = |own: Address| pilot::is_ship(own) && body_that_feels(own).is_some() && !is_left(own);
    let those = runtimes.iter().filter(|&&own| registry::find(own).map(Address::of).is_some_and(feels));
    of_keys(those.filter_map(|&own| leave::key_by_all(own)))
}

/// The part of the `PERF_HANDS` row.
pub(super) fn fields(row: &mut Row<'_>) {
    row.u64("sown_vs_again", AGAIN.load(Relaxed));
    row.u64("sown_vs_left", LEFT.load(Relaxed));
    row.u64("sown_vs_seen", SEEN.load(Relaxed)).hex_u64("sown_vs_sum", SUM.load(Relaxed));
}
