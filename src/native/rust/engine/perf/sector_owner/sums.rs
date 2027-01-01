//! Which sector the log of a test gets a row about after a step (session/own_snap/sums.h). A sector that was
//! handed over is worked out by every PC again, nobody mends what is apart, and the step check leaves it out. So every PC
//! writes down in the same steps what is in it: right after it became nobody's, when its radars have looked around for the
//! first time since, and then once in a round. A reader compares the rows. A sector that never had an owner has rows too:
//! is it apart as well, the owners are not why.
use core::ffi::CStr;
use core::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};

use x4::{Row, net};

use super::plan::{NAMED_MAX, Plan};
use super::trade::holds;
use super::{PLAN, from, pending, persons, requested, rock_sums, solid, staff, travel, works};
use crate::session::join::join_world::solver_capture;

/// After which step a sector that became nobody's has its next row, by its place in the plan; 0: with its round.
pub(super) type Soon = [AtomicU64; NAMED_MAX];
/// See `Soon`.
static SOON: Soon = [const { AtomicU64::new(0) }; NAMED_MAX];
/// See `Soon`: after this one, and then once more.
pub(super) const AT_ONCE: u64 = 1;
/// So many steps later its radars have looked around for the first time and its pilots have heard whom they see: 27 were
/// MEASURED (s74-fly), half a second to the look and the radars' turn around all sectors.
pub(super) const LOOKED: u64 = 40;

/// What C left out of its sums so far because it is each PC's own: the sign of a zero in the leg a ship flies,
static ZEROS: AtomicU64 = AtomicU64::new(0);
/// groups of a wreck's shields,
static WRECKS: AtomicU64 = AtomicU64::new(0);
/// and when the ramps of an engine were worked out, if its ship has no autopilot.
static RESTS: AtomicU64 = AtomicU64::new(0);
/// Ships whose number of things to give way to was left out: `near_fields`.
static YIELDS: AtomicU64 = AtomicU64::new(0);
/// People near a player whose place was left out (`clips`): `near_fields`.
static PEOPLE: AtomicU64 = AtomicU64::new(0);
/// Older values of what a ship can fly that held something else than the newer ones: `newest_fields`.
static OLDER: AtomicU64 = AtomicU64::new(0);

/// What the C half of the join met in the solvers it read, where that half is the one that runs, as in every game so far: strays, where
/// the last stood, curves and those that are gone, numbers (`solver_strays`, `solver_curves`, `solver_numbers`). Without it those numbers were 0 in every
/// log, whatever stood in the solvers.
static MET: [AtomicU64; 5] = [const { AtomicU64::new(0) }; 5];

/// So many ships of players C has read by the bank X4 takes them from (own_snap/sums.h, `own_snap_sum_helms`).
static HELMS: AtomicU64 = AtomicU64::new(0);

/// `X4MP_LOOK_TIMES=1`: they count in a look, and so do the times, as before 0553; the same on every PC. For a counter-proof:
/// does a ship fly otherwise behind an opening because the look left them out?
const SWITCH: &CStr = c"X4MP_LOOK_TIMES";
/// See `SWITCH`.
static TIMES: AtomicBool = AtomicBool::new(false);

/// Another session begins.
pub(super) fn forget() {
    let mut text = [0; 4];
    let length = net::environment_variable(SWITCH, &mut text);
    TIMES.store(length == 1 && text[0] == b'1', Relaxed);
    SOON.iter().for_each(|soon| soon.store(0, Relaxed));
}

/// Each PC's own.
pub(super) fn fields(row: &mut Row<'_>) {
    row.u64("sown_su_zeros", ZEROS.load(Relaxed));
    row.u64("sown_su_wrecks", WRECKS.load(Relaxed));
    row.u64("sown_su_rests", RESTS.load(Relaxed));
    let [lists, odd, pairs] = solver_capture::solver_counts();
    row.u64("sown_su_lists", lists);
    row.u64("sown_su_odd", odd);
    row.u64("sown_su_pairs", pairs);
    let ([strays, at], [curves, gone]) = (solver_capture::solver_strays(), solver_capture::solver_curves());
    let met = [strays, at, curves, gone];
    let [strays, at, curves, gone] = core::array::from_fn(|n| met[n] + MET[n].load(Relaxed));
    row.u64("sown_su_strays", strays).hex_u64("sown_su_stray_at", at);
    row.u64("sown_su_curves", curves).u64("sown_su_curves_gone", gone);
}

/// The part of the `PERF_NOW` row, each PC's own: numbers in a ship's autopilot that look like an address where this PC has memory.
/// Until 0594 they were told by nobody. Above 0 on one PC alone: such a ship was unlike there, and no put made it alike.
pub(super) fn now_fields(row: &mut Row<'_>) {
    row.u64("sown_su_numbers", solver_capture::solver_numbers() + MET[4].load(Relaxed));
}

/// The part of the `PERF_NEAR` row, each PC's own as well: above 0 says that a ship is not otherwise for what this PC's radar
/// saw around it (own_snap/sums.h, `own_snap_yields_out`), or for how the people near a player stand (`own_snap_people_out`).
pub(super) fn near_fields(row: &mut Row<'_>) {
    row.u64("sown_su_yields", YIELDS.load(Relaxed));
    row.u64("sown_su_people", PEOPLE.load(Relaxed));
}

/// The part of the `PERF_NEWEST` row, each PC's own: so many older values of what a ship can fly were not looked at
/// (own_snap/sums.h, `own_snap_older_out`); and 1 where they were (`SWITCH`), the same on every PC.
pub(super) fn newest_fields(row: &mut Row<'_>) {
    row.u64("sown_su_older", OLDER.load(Relaxed));
    row.u64("sown_su_times", TIMES.load(Relaxed).into());
}

/// See `HELMS`.
pub(super) fn helms() -> u64 {
    HELMS.load(Relaxed)
}

/// Every PC in the same step: the sector at `place` is nobody's from now on.
pub(super) fn soon(place: usize) {
    SOON[place].store(AT_ONCE, Relaxed);
}

/// The sector at `place` was handed over a short time ago: it has a row yet to come at a step of its own.
pub(super) fn is_watched(place: usize) -> bool {
    SOON[place].load(Relaxed) != 0
}

/// The sector with a row after step `tick`: the first of those whose row is due (`Soon`), else the one whose step it is in a
/// round of `every`. None: it has an owner, or the step is nobody's.
pub(super) fn due(plan: &Plan, soon: &Soon, tick: u64, every: u64) -> Option<u64> {
    let new = soon.iter().position(|at| (AT_ONCE..=tick).contains(&at.load(Relaxed)));
    if let Some(at) = new.map(|place| &soon[place]) {
        at.store(if at.load(Relaxed) == AT_ONCE { tick + LOOKED } else { 0 }, Relaxed);
    }
    let place = new.or_else(|| usize::try_from(tick.checked_rem(every)?).ok())?;
    plan.named(place).filter(|&(_, slot)| slot == 0).map(|(key, _)| key)
}

/// `due` in this session; 0: none.
fn sums_of(tick: u64, every: u64) -> u64 {
    let on = requested() && PLAN.is_far() && tick >= from();
    if on {
        works::tells(); // before the row that ends the watch
    }
    let sector = on.then(|| due(&PLAN, &SOON, tick, every)).flatten().unwrap_or(0);
    pending::begins(sector);
    sector
}

/// So much was left out of the sums until now.
fn left_out(zeros: u64, wrecks: u64, rests: u64) {
    ZEROS.store(zeros, Relaxed);
    WRECKS.store(wrecks, Relaxed);
    RESTS.store(rests, Relaxed);
}

/// So many ships gave way to something until now, and the place of so many people was left out.
fn also_left_out(ships: u64, people: u64) {
    YIELDS.store(ships, Relaxed);
    PEOPLE.store(people, Relaxed);
}

/// What is ordered and done at the objects of the sector, as one number; and what waits there (`pending`).
fn people_of(runtimes: &[u64]) -> u64 {
    pending::note(runtimes);
    travel::sum_people(runtimes)
}

/// What C asks (session/own_snap/sums.h).
mod to_c {
    use x4::c::{slice, slice_mut};

    x4::c_api_function! { [] x4sown sums_of(tick: u64, every: u64) -> u64 = super::sums_of(tick, every) }
    x4::c_api_function! { [] x4sown sums_held(runtimes: *const u64, count: usize) -> u64 =
    super::holds::sum(slice(runtimes, count).iter().copied()).0 }
    x4::c_api_function! { [] x4sown sums_people(runtimes: *const u64, count: usize) -> u64 =
    super::people_of(slice(runtimes, count)) }
    x4::c_api_function! { [] x4sown sums_solid(runtimes: *const u64, count: usize) -> u64 =
    super::solid::of_all(slice(runtimes, count)) }
    x4::c_api_function! { [] x4sown sums_rocks(runtimes: *const u64, count: usize, numbers: *mut u64) =
    slice_mut(numbers, super::rock_sums::NUMBERS).copy_from_slice(&super::rock_sums::of_all(slice(runtimes, count))) }
    x4::c_api_function! { [] x4sown sums_staff(runtimes: *const u64, count: usize, numbers: *mut u64) =
    slice_mut(numbers, 6).copy_from_slice(&super::staff::of_all(slice(runtimes, count)).numbers()) }
    x4::c_api_function! {
        [] x4sown sums_left(zeros: u64, wrecks: u64, rests: u64) = super::left_out(zeros, wrecks, rests)
    }
    x4::c_api_function! {
        [] x4sown sums_solvers(strays: u64, at: u64, curves: u64, gone: u64, numbers: u64) =
            super::MET.iter().zip([strays, at, curves, gone, numbers]).for_each(|(own, now)| own.store(now, super::Relaxed))
    }
    x4::c_api_function! { [] x4sown sums_yields(ships: u64, people: u64) = super::also_left_out(ships, people) }
    x4::c_api_function! { [] x4sown sums_older(slots: u64) = super::OLDER.store(slots, super::Relaxed) }
    x4::c_api_function! { [] x4sown sums_helms(ships: u64) = super::HELMS.store(ships, super::Relaxed) }
    x4::c_api_function! { [] x4sown sums_times() -> i32 = i32::from(super::TIMES.load(super::Relaxed)) }
    x4::c_api_function! { [] x4sown sums_told(runtimes: *mut u64, room: usize) -> usize =
    super::persons::told_of(slice_mut(runtimes, room)) }
    x4::c_api_function! { [] x4sown was_owned(sector: u64) -> i32 = i32::from(super::PLAN.was_owned(sector)) }
}
