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
//! A ship somebody is near is not put straight, for that could be seen; what is done with it stands below.
//! `sown_em_far`: far ships with such joints in a place that is everybody's, and `sown_em_sum`, one number of which and when: the
//! same on every PC. `sown_em_put`: those whose joints did not stand straight, in a place that flies, too, each PC's own: above 0
//! on one PC alone says that this was needed.
//! `X4MP_SHIP_MOUNTS=0`: they stay as they are and all is counted, for a counter-proof. The same on every PC.
//! A SHIP SOMEBODY IS NEAR (row 533). X4 turns its joints on every PC from there on, to where the ship's flight says, but each
//! from where they stood there, and as the ship goes on turning they never meet to the last digit. MEASURED
//! (yardwork522-0595w2-site, both logs): the fighter bb19c was near as its sector opened in 4,988, and all parts of its two
//! bodies, and how hard it is to turn, were unlike for 340 steps, until it was far. In fight503-0595w1-a `sown_em_near_sum` was
//! unlike as well. Neither game parted by it. So the joints of a near ship are where they turn to, on every PC, in the posing
//! behind an opening and in the one `poses::SECOND` steps later: by then X4 has worked that out on every PC from the same
//! flight (READING, 0x748120, 0xe21110). They move by what they lag behind, no more. `sown_em_led`: near ships with joints that
//! were not there yet, `sown_em_way` and `sown_em_way_own`: how far the most, in millionths of a radian, the second of ships a
//! player flies: each PC's own. `sown_em_near`: near ships with such joints, and `sown_em_near_sum`, one number of how their
//! joints stand behind it: a look, for at the first of the two posings they may stand elsewhere on each PC. `sown_em_near_late`
//! and `sown_em_near_late_sum`, the same of the last posing alone: alike on every PC. `X4MP_NEAR_MOUNTS=0`: as before, for a
//! counter-proof. The same on every PC.
//! A SHIP THAT FLIES STRAIGHT ON, AND WHOLE TURNS (row 554). Where a joint turns to says X4 only in a step in which its ship
//! turns (READING, 0x748120: three speeds of turning, each below 0.001 is none, and with none 0xe21110 does nothing). So behind an opening
//! the joints of a ship that flies straight on stood where that PC had turned them last, and that is another place on each, or
//! straight on one that had it far. And X4 works the place out from where the joint stands, the shorter way round, so two
//! PCs have it apart by last digits or a whole turn for as long as the joint does not stand alike. MEASURED (yard551-0595w11-2, both
//! logs): of three small ships of one kind, near in 4,571, one turned and had its two bodies alike in all later posings; one flew
//! straight on and had other parts on each PC, the same ones for 110 steps, until it was far; the third was unlike in all six
//! posings to 4,876, and in 5,835 it hit something on both PCs in the same step and flew off otherwise by last digits. That the
//! third parted by these joints is INFERENCE.
//! So in the first of the two posings the joints of a near ship are told to turn home, to straight, and where X4 says otherwise in the
//! steps between, as the ship turns, that counts; else they go there bit by bit (`glide`), for a jump could be seen. In the last
//! posing they stand where they turn to, next to it on a grid of 1,024 places to a turn. And in the first one the shape has
//! them straight, for they are not alike yet; what is seen is not touched by that (`kept`).
//! THE SHIP A PLAYER SITS IN IS TOLD SO IN EVERY STEP BETWEEN THE TWO, for it is posed in each of them (`chairs`), and that keeps its
//! joints gliding while it turns. MEASURED (arms554own, both logs each): told once alone, an arm jumped by 2.0 degrees in the last
//! posing (0595w15), for X4 had it turn elsewhere; told in every step, by 0.07 (0595w13, with other turning).
//! `sown_em_home`: near ships whose joints did not stand straight when they were told to turn home, each PC's own: above 0 this was
//! needed. `sown_em_kept`, ships whose shape had them straight, and `sown_em_near_late_sum`: the same on every PC. `sown_em_over`
//! must stay 0: no room for one that glides, it goes home in one go. `X4MP_MOUNTS_HOME=0`: as before, for a counter-proof. The same on
//! every PC.
//! Not covered: a ship that is near on one PC alone while the sector `flies`; the steps between the two posings, if X4 itself poses a
//! near ship in one; a ship whose joints hang on one another, if one still turns in the last posing; and joints of what is no ship.
use core::ffi::CStr;
use core::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};

use x4::c::Opaque;
use x4::data::{component, physics_record};
use x4::{Address, Cell, Row, gate, lockstep, net, registry};

use super::events::count;
use super::far_parts::NEAR;
use super::{inert, pilot, poses};
use crate::players::factions::faction_present;

/// The switches, of far ships, of near ones, and of what is done with these where they fly straight on.
const SWITCH: &CStr = c"X4MP_SHIP_MOUNTS";
const NEAR_SWITCH: &CStr = c"X4MP_NEAR_MOUNTS";
const HOME_SWITCH: &CStr = c"X4MP_MOUNTS_HOME";
/// Ships that glide at a time, at most.
const GLIDES: usize = 64;
/// What the numbers are made of, "X4LMOUNT".
const DOMAIN: u64 = 0x5834_4c4d_4f55_4e54;
/// What C says of a ship without such joints,
const NONE: u64 = 0;
/// and of one whose joints all stand straight; else it is a number of how they stand.
const STRAIGHT: u64 = 1;

/// What is done with the joints of a ship (session/own_snap/aims_of.h, OWN_SNAP_MOUNTS_LOOK and behind it).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Puts {
    /// They are only looked at.
    Nothing = 0,
    /// They stand straight.
    Straight = 1,
    /// They are where they turn to.
    Arrive = 2,
    /// It says how far the most is from there instead.
    Way = 3,
    /// They turn home from now on.
    Home = 4,
    /// Those that do go a part of their way: one of as many as stand above the lowest byte.
    Glide = 5,
    /// They are where they turn to, on a grid.
    Grid = 6,
    /// They stand straight until `Back`, which puts them as they were. It says how many.
    Keep = 7,
    /// See `Keep`.
    Back = 8,
}

/// What is done with the joints of a ship somebody is near in a posing.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Near {
    /// They are only looked at.
    Looked,
    /// As before row 554: they are where they turn to.
    Arrives,
    /// The first posing: they turn home, and the shape has them straight.
    TurnsHome,
    /// The last one: they are where they turn to, on the grid.
    Stands,
}

/// See `SWITCH`.
static IS_ON: AtomicBool = AtomicBool::new(true);
/// See `NEAR_SWITCH`.
static LEADS: AtomicBool = AtomicBool::new(true);
/// See the head.
static FAR: AtomicU64 = AtomicU64::new(0);
static SUM: AtomicU64 = AtomicU64::new(0);
static PUT: AtomicU64 = AtomicU64::new(0);
static SEEN: AtomicU64 = AtomicU64::new(0);
static SEEN_SUM: AtomicU64 = AtomicU64::new(0);
static LATE: AtomicU64 = AtomicU64::new(0);
static LATE_SUM: AtomicU64 = AtomicU64::new(0);
static LED: AtomicU64 = AtomicU64::new(0);
static WAY: AtomicU64 = AtomicU64::new(0);
static WAY_OWN: AtomicU64 = AtomicU64::new(0);
static HOME: AtomicU64 = AtomicU64::new(0);
static KEPT: AtomicU64 = AtomicU64::new(0);
static OVER: AtomicU64 = AtomicU64::new(0);
/// See `HOME_SWITCH`.
static GOES_HOME: AtomicBool = AtomicBool::new(true);
/// The ships that turn home, by runtime ID, and the step in which they stand; 0: a free place.
static GLIDING: [Cell<(u64, u64)>; GLIDES] = [const { Cell::new((0, 0)) }; GLIDES];

/// Another session begins.
pub(super) fn forget() {
    for (name, is_on) in [(SWITCH, &IS_ON), (NEAR_SWITCH, &LEADS), (HOME_SWITCH, &GOES_HOME)] {
        let mut text = [0; 4];
        let length = net::environment_variable(name, &mut text);
        is_on.store(!(length == 1 && text[0] == b'0'), Relaxed);
    }
    let all =
        [&FAR, &SUM, &PUT, &SEEN, &SEEN_SUM, &LATE, &LATE_SUM, &LED, &WAY, &WAY_OWN, &HOME, &KEPT, &OVER];
    all.into_iter().for_each(|own| own.store(0, Relaxed));
    GLIDING.iter().for_each(|own| own.set((0, 0)));
}

/// Its part of the `PERF_NEXT` row.
pub(super) fn fields(row: &mut Row<'_>) {
    row.u64("sown_em_far", FAR.load(Relaxed)).hex64("sown_em_sum", SUM.load(Relaxed));
    row.u64("sown_em_put", PUT.load(Relaxed)).u64("sown_em_near", SEEN.load(Relaxed));
    row.hex64("sown_em_near_sum", SEEN_SUM.load(Relaxed)).u64("sown_em_led", LED.load(Relaxed));
    row.u64("sown_em_near_late", LATE.load(Relaxed)).hex64("sown_em_near_late_sum", LATE_SUM.load(Relaxed));
    row.u64("sown_em_way", WAY.load(Relaxed)).u64("sown_em_way_own", WAY_OWN.load(Relaxed));
    row.u64("sown_em_home", HOME.load(Relaxed)).u64("sown_em_kept", KEPT.load(Relaxed));
    row.u64("sown_em_over", OVER.load(Relaxed));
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
/// a sector that is everybody's (`is_open`) or that `flies`. A ship: its joints stand straight for the shape alone, and `back` puts
/// them as they were.
pub(super) fn settle(record: Address, key: u64, is_open: bool) -> Option<Address> {
    let owner = record.offset(physics_record::proposed::OWNER).read::<Address>().filter(|own| !own.is_null());
    let ship = owner.filter(|&own| pilot::is_ship(own))?;
    let level = ship.offset(component::ATTENTION.offset).load_plain::<u32>();
    let (is_on, is_second) = (IS_ON.load(Relaxed), inert::is_second(record));
    let puts =
        if does(level, STRAIGHT, is_second, is_open, is_on).puts { Puts::Straight } else { Puts::Nothing };
    let mut had = poses::mounts(ship, puts);
    let near = if leads(level, had, is_open, LEADS.load(Relaxed)) {
        near(poses::comes_again(ship), GOES_HOME.load(Relaxed))
    } else {
        Near::Looked
    };
    match near {
        Near::Looked => {}
        Near::Arrives => had = arrives(ship, had, Puts::Arrive),
        Near::Stands => had = arrives(ship, had, Puts::Grid),
        Near::TurnsHome => had = turns_home(ship, had),
    }
    counts(ship, key, does(level, had, is_second, is_open, is_on), (level, had));
    let keeps = near == Near::TurnsHome && poses::mounts(ship, Puts::Keep) != 0;
    if keeps && is_second {
        count(&KEPT);
    }
    keeps.then_some(ship)
}

/// The joints of the live `ship` are as they were before `settle`.
pub(super) fn back(ship: Address) {
    poses::mounts(ship, Puts::Back);
}

/// What is done with a near ship that `leads` names: `comes_again`, it is posed once more in a step to come.
pub(super) const fn near(comes_again: bool, goes_home: bool) -> Near {
    match (goes_home, comes_again) {
        (false, _) => Near::Arrives,
        (true, true) => Near::TurnsHome,
        (true, false) => Near::Stands,
    }
}

/// The joints of the live `ship`, which stand as `had` says, turn home from now on, until its last posing. How they stand.
fn turns_home(ship: Address, had: u64) -> u64 {
    let now = poses::mounts(ship, Puts::Home);
    if now == STRAIGHT {
        return now;
    }
    if had != now {
        count(&HOME); // the first of its bodies to come
    }
    let own = (poses::runtime(ship), gate::tick() + poses::BETWEEN);
    if !waits(&GLIDING, own) {
        count(&OVER);
    }
    now
}

/// `own`, a ship and the step in which it stands, has a place in `all`: the one it has, with the step it has, for a ship with a player's
/// chair is posed in every step between, or a free one. False: there is none.
pub(super) fn waits(all: &[Cell<(u64, u64)>], own: (u64, u64)) -> bool {
    all.iter().any(|at| at.get().0 == own.0)
        || all.iter().find(|at| at.get().0 == 0).map(|at| at.set(own)).is_some()
}

/// Every PC between two steps, before anything is posed in step `tick`: near ships that turn home go a part of their way. One that
/// is gone, or far, or that stands in this step, is let go.
pub(super) fn glide(tick: u64) {
    for at in GLIDING.iter().filter(|at| at.get().0 != 0) {
        let (runtime, until) = at.get();
        let ship = registry::find(runtime).map(Address::of).filter(|_| until > tick);
        let is_near = |own: &Address| own.offset(component::ATTENTION.offset).load_plain::<u32>() >= NEAR;
        match ship.filter(is_near) {
            Some(ship) => _ = poses::glide(ship, until - tick),
            None => at.set((0, 0)),
        }
    }
}

/// The ship with this `key`, of this `level` and with joints as `had` says, is counted as `does` says.
fn counts(ship: Address, key: u64, does: Does, (level, had): (u32, u64)) {
    if does.was_off {
        count(&PUT);
    }
    let Some(is_far) = does.counts.filter(|_| key != poses::NAMELESS) else { return };
    let (many, sum, word) = if is_far { (&FAR, &SUM, level.into()) } else { (&SEEN, &SEEN_SUM, had) };
    count(many);
    let number = lockstep::seed(DOMAIN, gate::tick(), key, word, 0, 0);
    sum.fetch_add(number, Relaxed);
    if !is_far && !poses::comes_again(ship) {
        count(&LATE);
        LATE_SUM.fetch_add(number, Relaxed);
    }
}

/// The joints of a ship of this `level` go where they turn to: somebody is near it, its place is everybody's, and it `had` some.
pub(super) const fn leads(level: u32, had: u64, is_open: bool, is_on: bool) -> bool {
    level >= NEAR && had != NONE && is_open && is_on
}

/// The joints of the live `ship`, which stood as `had` says, are where they turn to, as `puts` says. How they stand then.
fn arrives(ship: Address, had: u64, puts: Puts) -> u64 {
    let way = poses::mounts(ship, Puts::Way);
    let now = poses::mounts(ship, puts);
    if now != had {
        count(&LED);
        WAY.fetch_max(way, Relaxed);
        if faction_present::is_a_players(Opaque::of_value(ship.value())) {
            WAY_OWN.fetch_max(way, Relaxed);
        }
    }
    now
}
