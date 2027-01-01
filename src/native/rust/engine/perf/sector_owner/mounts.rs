//! THE MOUNTS A SHIP TURNS AS IT FLIES STAND ALIKE ON EVERY PC WHILE NOBODY IS NEAR (row 475). The two engines of a small fighter
//! hang on arms that turn about one axis with the way it flies, and six more kinds of small ships have wings, flaps or arms like
//! that, which are solid (MEASURED: the 324 files of X4 and its extensions that say what a ship is made of). X4 turns these joints
//! a little in each step, but only while somebody is near (a level of 9 or more; READING, 0x748120 with 0xe21110). When the ship
//! gets far they stay as they are in that step; where X4 builds the ship anew they stand straight. Which of the two, and in which
//! step, is each PC's own while its sector has an owner, and nobody told it: `poses` has guns alone rest.
//! MEASURED (crates2-0594, crates2-0595r-a, both logs): three fighters of one kind alone, of some 1,470 bodies behind the opening
//! of 98fcb, had parts elsewhere, in every posing. On player 2's PC, for which X4 had built them 120 steps before, their arms stood
//! as those of the seven others of that kind; on player 1's, where nobody had been near them for 3,000 steps, up to 17.5 degrees
//! away in the second game and 19 to 21 last digits in the first, with a turn too small to be told from none. Where a body has its
//! parts says how hard it is to turn, too. In the second game one of the three parted with a frigate, 'motion' alone; that the
//! arm touched it is INFERENCE.
//!
//! So where every PC poses a body (`poses`: an opening, a ship that crosses), the joints of a ship that is far there stand
//! straight, as X4 makes them, before its shape is refreshed. All PCs have the same level by then: MEASURED, `sown_fb_sum` was alike in all
//! rows of 13 games of kits 0594 and 0595r. And so already where a sector only `flies`: every PC flies its ships from there on, in
//! crates2-0595r-b for some 290 steps before the opening, and a blow in them would throw the ship as unlike as one behind it.
//! A SHIP SOMEBODY IS NEAR IS LET BE, and so is every player's own: nothing jumps where it is seen.
//! `sown_em_far`: far ships with such joints in a place that is everybody's, and `sown_em_sum`, one number of which and when: the
//! same on every PC. `sown_em_put`: those whose joints did not stand straight, in a place that flies, too, each PC's own: above 0
//! on one PC alone says that this was needed.
//! `sown_em_near`: the same ships with somebody near, and `sown_em_near_sum`, one number of how their joints stand then: a look.
//! X4 turns them on every PC from there on, to where the ship's flight says; unlike says that one begins from another place.
//! `X4MP_SHIP_MOUNTS=0`: they stay as they are and all is counted, for a counter-proof. The same on every PC.
//! Not covered: a ship somebody is near when its place becomes everybody's (`sown_em_near_sum` shows it, no game has yet), or on
//! one PC alone while the sector `flies`; and joints of what is no ship.
use core::ffi::CStr;
use core::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};

use x4::data::{component, physics_record};
use x4::{Address, Row, gate, lockstep, net};

use super::events::count;
use super::far_parts::NEAR;
use super::{inert, pilot, poses};

/// The switch.
const SWITCH: &CStr = c"X4MP_SHIP_MOUNTS";
/// What the numbers are made of, "X4LMOUNT".
const DOMAIN: u64 = 0x5834_4c4d_4f55_4e54;
/// What C says of a ship without such joints,
const NONE: u64 = 0;
/// and of one whose joints all stand straight; else it is a number of how they stand.
const STRAIGHT: u64 = 1;

/// See `SWITCH`.
static IS_ON: AtomicBool = AtomicBool::new(true);
/// See the head.
static FAR: AtomicU64 = AtomicU64::new(0);
static SUM: AtomicU64 = AtomicU64::new(0);
static PUT: AtomicU64 = AtomicU64::new(0);
static SEEN: AtomicU64 = AtomicU64::new(0);
static SEEN_SUM: AtomicU64 = AtomicU64::new(0);

/// Another session begins.
pub(super) fn forget() {
    let mut text = [0; 4];
    let length = net::environment_variable(SWITCH, &mut text);
    IS_ON.store(!(length == 1 && text[0] == b'0'), Relaxed);
    [&FAR, &SUM, &PUT, &SEEN, &SEEN_SUM].into_iter().for_each(|own| own.store(0, Relaxed));
}

/// Its part of the `PERF_NEXT` row.
pub(super) fn fields(row: &mut Row<'_>) {
    row.u64("sown_em_far", FAR.load(Relaxed)).hex64("sown_em_sum", SUM.load(Relaxed));
    row.u64("sown_em_put", PUT.load(Relaxed)).u64("sown_em_near", SEEN.load(Relaxed));
    row.hex64("sown_em_near_sum", SEEN_SUM.load(Relaxed));
}

/// What is done with a ship of this `level`, and what is counted of it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Does {
    /// Its joints are put straight,
    pub(super) puts: bool,
    /// and it counts as one that did not stand so.
    pub(super) was_off: bool,
    /// It counts as a far one, or as one somebody is near.
    pub(super) counts: Option<bool>,
}

/// See `Does`: `had` is what C says of its joints, `is_second` that this is the body a ship is counted by, and `is_open` that its
/// place is everybody's. The first of its two bodies to come puts them, and the other one finds them straight.
pub(super) const fn does(level: u32, had: u64, is_second: bool, is_open: bool, is_on: bool) -> Does {
    let (is_far, has_any) = (level < NEAR, had != NONE);
    let puts = is_far && is_on;
    Does {
        puts,
        was_off: is_far && has_any && had != STRAIGHT && (puts || is_second),
        counts: if has_any && is_second && is_open { Some(is_far) } else { None },
    }
}

/// Every PC between two steps, before the shape of the body with this `record` is refreshed: that of the thing with this `key`, in
/// a sector that is everybody's (`is_open`) or that `flies`.
pub(super) fn settle(record: Address, key: u64, is_open: bool) {
    let owner = record.offset(physics_record::proposed::OWNER).read::<Address>().filter(|own| !own.is_null());
    let Some(ship) = owner.filter(|&own| pilot::is_ship(own)) else { return };
    let level = ship.offset(component::ATTENTION.offset).load_plain::<u32>();
    let (is_on, is_second) = (IS_ON.load(Relaxed), inert::is_second(record));
    let had = poses::mounts(ship, does(level, STRAIGHT, is_second, is_open, is_on).puts);
    let does = does(level, had, is_second, is_open, is_on);
    if does.was_off {
        count(&PUT);
    }
    let Some(is_far) = does.counts.filter(|_| key != poses::NAMELESS) else { return };
    let (many, sum, word) = if is_far { (&FAR, &SUM, level.into()) } else { (&SEEN, &SEEN_SUM, had) };
    count(many);
    sum.fetch_add(lockstep::seed(DOMAIN, gate::tick(), key, word, 0, 0), Relaxed);
}
