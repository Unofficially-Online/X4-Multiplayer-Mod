//! A GUN ON ITS WAY HOME TURNS THROUGH THE MISSED STEPS, TOO. `missed` flies the ships of a sector through the steps its other
//! PCs missed, their autopilots alone. The turrets stood as they were told, and went on from there when all were level, on the
//! owner's PC from where they had come to meanwhile: X4 turns a joint by the length of the step it is in, whatever the joint's
//! own time says (0xe1f840, READING), so it never makes up for a step.
//! MEASURED (test-peek-fort47, kit 0547f, both games' memory read while they played): all 16 turrets of player 1's battleship
//! were on their way home at a hand-over, 58 steps behind on the other PC. When both went on, in 1,381, one stood at 0.346 and
//! at 1.527 rad, and its moving part stood up to 4.3 m elsewhere from 1,404 to 1,673: 32 of the ship's 262 parts.
//! So with each missed step that is flown here every gun of the sector that aims at nobody and is not in its place takes that
//! step by X4's own idle step of a gun (U::Weapon::StopAiming), with the time that step and the one before had. The owner's
//! guns are not touched: nothing jumps on that screen.
//! `sown_gh_guns`: the most guns that were turned at once on this PC, and `_steps`, the steps of all: each PC's own.
//! `sown_gh_level`: sectors that were level with a gun out of its place, `_all` such guns, and `_sum`, one number of all their
//! joints then: the same on every PC, the owner's too, or a gun is somewhere else. `_full`: guns there was no room for, and
//! `_no_time`, steps whose time is not known any more: goals 0.
//! A GUN IN ITS PLACE IS NOT COUNTED: X4 makes the joints of a gun where somebody sees it, so which guns have any is each PC's own.
//! MEASURED (names415-0592, 3,990, three PCs): 629 guns with joints on PC 2 and 339 on the other two, and the same two guns out of
//! their places on all three. Nor is one that aims at nobody with all joints at 0, whether X4 has said by then that it is at
//! rest or not (`AT_REST`); it takes the missed steps like any other.
//! Not covered: a gun that AIMED in those steps, or began or stopped to: `sown_gh_sum` shows it, and the look finds its ship.
//! MEASURED (five games of the scene 27-meet, kits 0552h, 0553h and 0555f): it was unlike in each of them, and nothing said by
//! which guns. So IN THE LOG OF A TEST (check=true) each gun that is not in its place when all are level is named, in 16 lines
//! of `asks`: `J` and a group, then the gun's key with what `word` says of it. One that is missing there is in its place.
//! THE GUNS OF A FAR SHIP STAND, on the owner's PC too: X4 moves no part of it, so they are left out by its model of flight, the
//! sign `missed` goes by as well. `sown_gh_far`: those, the same on every PC.
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use x4::data::thread_state;
use x4::{Address, Cell, Row, gate, guard, lockstep, registry, tls};

use super::onward::Pilot;
use super::{asks, built, leave, level, poses};
use crate::perf::fight_guns::guns;

/// Guns of all sectors that are behind, at most.
const GUNS: usize = 1 << 12;
/// The steps whose time is kept: as many as `missed` keeps.
const KEPT: usize = 256;
/// What the number is made of, "X4LHOMEW".
const DOMAIN: u64 = 0x5834_4c48_4f4d_4557;
/// What `poses::joints` says of a gun without joints, and of one whose joints are in their places.
pub(super) const NO_JOINTS: u64 = 0;
/// See `NO_JOINTS`.
pub(super) const IN_PLACE: u64 = 1;
/// And of one that aims at nobody and has all joints at 0, though X4 has not said yet that it is at rest.
pub(super) const AT_REST: u64 = 2;

/// The guns with joints: the place of their sector, and their runtime ID.
static NOTED: [Cell<(usize, u64)>; GUNS] = [const { Cell::new((usize::MAX, 0)) }; GUNS];
/// The game time of a step, behind its number.
static TIMES: [Cell<(u64, f64)>; KEPT] = [const { Cell::new((u64::MAX, 0.0)) }; KEPT];

/// See the head.
static TURNED: AtomicU64 = AtomicU64::new(0);
static STEPS: AtomicU64 = AtomicU64::new(0);
static LEVEL: AtomicU64 = AtomicU64::new(0);
static ALL: AtomicU64 = AtomicU64::new(0);
static SUM: AtomicU64 = AtomicU64::new(0);
static FULL: AtomicU64 = AtomicU64::new(0);
static NO_TIME: AtomicU64 = AtomicU64::new(0);
static FAR: AtomicU64 = AtomicU64::new(0);

/// Another session begins.
pub(super) fn forget() {
    NOTED.iter().for_each(|own| own.set((usize::MAX, 0)));
    TIMES.iter().for_each(|own| own.set((u64::MAX, 0.0)));
    [&TURNED, &STEPS, &LEVEL, &ALL, &SUM, &FULL, &NO_TIME, &FAR]
        .into_iter()
        .for_each(|own| own.store(0, Relaxed));
}

/// Between two steps, on every PC: keep the time the last one had.
pub(super) fn note() {
    let block = tls::x4_block();
    if !block.is_null() {
        let tick = gate::tick();
        TIMES[tick as usize % KEPT].set((tick, block.offset(thread_state::GAME_TIME).load_plain::<f64>()));
    }
}

/// The game time of step `tick` and of the one before; None: that is too long ago.
pub(super) fn times_of(times: &[Cell<(u64, f64)>], tick: u64) -> Option<[f64; 2]> {
    let of = |tick: u64| {
        let (is, time) = times[tick as usize % times.len()].get();
        (is == tick).then_some(time)
    };
    Some([of(tick)?, of(tick.checked_sub(1)?)?])
}

/// Every PC, in the step the sector at `place` is handed over with `things` in it, and its ships are behind.
pub(super) fn begins(place: usize, things: &[Cell<u64>]) {
    ends(place);
    let mut free = NOTED.iter().filter(|own| own.get().0 == usize::MAX);
    for runtime in things.iter().map(Cell::get) {
        let gun = registry::find(runtime).map(Address::of).filter(|&own| level::is_gun(own));
        let Some(gun) = gun.filter(|&own| poses::joints(own) != NO_JOINTS) else { continue };
        if built::ship_around(gun).and_then(Pilot::any).is_some_and(|(_, is_far)| is_far) {
            FAR.fetch_add(1, Relaxed);
            continue;
        }
        match free.next() {
            Some(own) => own.set((place, runtime)),
            None => {
                FULL.fetch_add(1, Relaxed);
            }
        }
    }
}

/// The sector at `place` is not behind any more.
pub(super) fn ends(place: usize) {
    NOTED.iter().filter(|own| own.get().0 == place).for_each(|own| own.set((usize::MAX, 0)));
}

/// The guns of the sector at `place` that are still there: their runtime IDs, and where they are.
fn of(place: usize) -> impl Iterator<Item = (u64, Address)> {
    let all = NOTED.iter().map(Cell::get).filter(move |own| own.0 == place);
    all.filter_map(|(_, runtime)| Some((runtime, registry::find(runtime).map(Address::of)?)))
}

/// A PC whose ships are behind has them fly from where they were after step `from` to where they were after step `to`: so do
/// the guns of the sector at `place`.
pub(super) fn turns(place: usize, [from, to]: [u64; 2]) {
    let block = tls::x4_block();
    if block.is_null() || of(place).next().is_none() {
        return;
    }
    let words = [thread_state::GAME_TIME, thread_state::PREVIOUS_TIME].map(|at| block.offset(at));
    let had = words.map(|own| own.load_plain::<f64>());
    let put = |times: [f64; 2]| words.iter().zip(times).for_each(|(own, time)| own.store_plain::<f64>(time));
    let run = || {
        for tick in from + 1..=to {
            let Some(times) = times_of(&TIMES, tick) else {
                NO_TIME.fetch_add(1, Relaxed);
                continue;
            };
            put(times);
            let turned =
                of(place).filter(|&(_, gun)| poses::joints(gun) > IN_PLACE && guns::turns_home(gun)).count();
            STEPS.fetch_add(turned as u64, Relaxed);
            if tick == from + 1 {
                TURNED.fetch_max(turned as u64, Relaxed);
            }
        }
    };
    guard::finally(run, || put(had));
}

/// A gun of which `poses::joints` says `joints` is out of its place.
pub(super) const fn is_out(joints: u64) -> bool {
    joints > AT_REST
}

/// `sum` with one gun more: its key and what `poses::joints` says of it. Whichever comes first.
pub(super) fn with(sum: u64, key: u64, joints: u64) -> u64 {
    sum.wrapping_add(lockstep::seed(DOMAIN, key, joints, 0, 0, 0))
}

/// What a test's line says of a gun: whether it aims at somebody, and 15 bits of what `poses::joints` says of it.
pub(super) fn word(aims: bool, joints: u64) -> u16 {
    u16::from(aims) << 15 | (lockstep::mix(joints) & 0x7fff) as u16
}

/// The line for the log of a test that names `gun`, which has this `key`. See the head.
fn name(gun: Address, key: u64, joints: u64) {
    let aims = asks::wanted() && !guns::is_idle(gun);
    if aims || asks::wanted() && is_out(joints) {
        asks::of_things(LETTER, lockstep::mix(key) % GROUPS, |write| write(key, word(aims, joints).into()));
    }
}
/// The lines' letter,
const LETTER: u8 = b'J';
/// and how many of them there are.
const GROUPS: u64 = 16;

/// All in the sector at `place` are level after step `tick`: note how its guns stand, on the owner's PC too.
pub(super) fn are_level(place: usize, tick: u64) {
    let (mut sum, mut all) = (0, 0);
    for (runtime, gun) in of(place) {
        let (key, joints) = (leave::key_by_all(runtime).unwrap_or(0), poses::joints(gun));
        name(gun, key, joints);
        if is_out(joints) {
            sum = with(sum, key, joints);
            all += 1;
        }
    }
    if all != 0 {
        LEVEL.fetch_add(1, Relaxed);
        ALL.fetch_add(all, Relaxed);
        SUM.store(lockstep::seed(SUM.load(Relaxed) ^ DOMAIN, tick, sum, all, 0, 0), Relaxed);
    }
    ends(place);
}

/// The part of the `PERF_HANDS` row.
pub(super) fn fields(row: &mut Row<'_>) {
    row.u64("sown_gh_guns", TURNED.load(Relaxed)).u64("sown_gh_steps", STEPS.load(Relaxed));
    row.u64("sown_gh_level", LEVEL.load(Relaxed)).u64("sown_gh_all", ALL.load(Relaxed));
    row.hex64("sown_gh_sum", SUM.load(Relaxed));
    row.u64("sown_gh_full", FULL.load(Relaxed)).u64("sown_gh_no_time", NO_TIME.load(Relaxed));
    row.u64("sown_gh_far", FAR.load(Relaxed));
}
